// SPDX-License-Identifier: BSL-1.0
//! An assembly which can be edited.

use std::collections::BTreeMap;

use super::DotNetError;
use super::bytes::{Cursor, pad, size_u32};
use super::metadata::Metadata;
use super::method_body::MethodBody;
use super::pe::PeFile;
use super::tables::{TableId, Token};

const METADATA_DIRECTORY_OFFSET: usize = 8;
const METHOD_ADDRESS: usize = 0;
const METHOD_IMPLEMENTATION: usize = 1;
const CODE_TYPE_MASK: u32 = 3;

/// An assembly, and the edits made to it.
#[derive(Debug, Clone)]
pub struct Module {
	pe: PeFile,
	metadata_directory: usize,
	metadata_range: (usize, usize),
	pub metadata: Metadata,
	bodies: BTreeMap<u32, MethodBody>,
}

impl Module {
	/// Reads an assembly.
	///
	/// # Errors
	/// Fails if it is not a valid assembly.
	pub fn read(bytes: Vec<u8>) -> Result<Self, DotNetError> {
		let pe = PeFile::parse(bytes)?;
		let metadata_directory = pe.cli_header_offset()? + METADATA_DIRECTORY_OFFSET;
		let mut directory = Cursor::at(pe.bytes(), metadata_directory);
		let start = pe.offset_of(directory.u32()?)?;
		let size = directory.u32()? as usize;
		let metadata = Metadata::parse(Cursor::at(pe.bytes(), start).take(size)?)?;
		Ok(Self {
			metadata_directory,
			metadata_range: (start, size),
			metadata,
			bodies: BTreeMap::new(),
			pe,
		})
	}

	/// Gets the body of a method, or `None` if it is abstract or implemented by the runtime.
	///
	/// # Errors
	/// Fails if the method does not exist, or its body is malformed.
	pub fn method_body(&self, method: Token) -> Result<Option<MethodBody>, DotNetError> {
		if let Some(body) = self.bodies.get(&method.row) {
			return Ok(Some(body.clone()));
		}
		let row = self
			.metadata
			.tables
			.table(TableId::METHOD_DEF)
			.row(method.row)
			.filter(|_| method.table == TableId::METHOD_DEF)
			.ok_or(DotNetError::Invalid("there is no such method"))?;
		if row[METHOD_ADDRESS] == 0 || row[METHOD_IMPLEMENTATION] & CODE_TYPE_MASK != 0 {
			return Ok(None);
		}
		let offset = self.pe.offset_of(row[METHOD_ADDRESS])?;
		let bytes = self
			.pe
			.bytes()
			.get(offset..)
			.ok_or(DotNetError::Truncated)?;
		MethodBody::parse(bytes).map(|(body, _)| Some(body))
	}

	/// Whether the code of any method was changed or added.
	#[must_use]
	pub fn is_edited(&self) -> bool {
		!self.bodies.is_empty()
	}

	/// Replaces the body of a method.
	pub fn set_method_body(&mut self, method: Token, body: MethodBody) {
		self.bodies.insert(method.row, body);
	}

	/// Edits the code of a method while its instructions have their general forms.
	///
	/// # Errors
	/// Fails if the method has no code, or the edit fails or leaves invalid code.
	pub fn edit_method<T>(
		&mut self,
		method: Token,
		edit: impl FnOnce(&mut Metadata, &mut MethodBody) -> Result<T, DotNetError>,
	) -> Result<T, DotNetError> {
		let mut body = self
			.method_body(method)?
			.ok_or(DotNetError::Invalid("a method has no code"))?;
		body.simplify();
		let result = edit(&mut self.metadata, &mut body)?;
		body.optimise();
		// Code which can no longer be reached is not counted, but the game's runtime may still look at it.
		body.max_stack = body.max_stack.max(body.required_stack(&self.metadata)?);
		self.set_method_body(method, body);
		Ok(result)
	}

	/// Sets the code of a method which was added.
	///
	/// # Errors
	/// Fails if making the code does, or it is invalid.
	pub fn define_method(
		&mut self,
		method: Token,
		write: impl FnOnce(&mut Metadata, &mut MethodBody) -> Result<(), DotNetError>,
	) -> Result<(), DotNetError> {
		let mut body = MethodBody::new(0);
		write(&mut self.metadata, &mut body)?;
		body.optimise();
		body.init_locals = body.locals.is_some();
		body.max_stack = body.required_stack(&self.metadata)?;
		self.set_method_body(method, body);
		Ok(())
	}

	/// Serialises the assembly with its edits, which are put in a section of their own.
	///
	/// # Errors
	/// Fails if an edit is invalid, or the assembly would be too large.
	pub fn write(&self) -> Result<Vec<u8>, DotNetError> {
		let address = self.pe.next_section_address()?;
		let address_after = |content: &[u8]| {
			size_u32(content.len())
				.and_then(|size| address.checked_add(size).ok_or(DotNetError::TooLarge))
		};
		let mut metadata = self.metadata.clone();
		let mut content = Vec::new();
		for (&row, body) in &self.bodies {
			pad(&mut content, 4);
			let method = metadata
				.tables
				.table_mut(TableId::METHOD_DEF)
				.row_mut(row)
				.ok_or(DotNetError::Invalid("there is no such method"))?;
			method[METHOD_ADDRESS] = address_after(&content)?;
			content.extend(body.to_bytes()?);
		}
		pad(&mut content, 4);
		let metadata_address = address_after(&content)?;
		let metadata = metadata.to_bytes()?;
		content.extend_from_slice(&metadata);

		let mut pe = self.pe.clone();
		let (start, size) = self.metadata_range;
		pe.overwrite(start, &vec![0; size])?;
		pe.overwrite(self.metadata_directory, &metadata_address.to_le_bytes())?;
		pe.overwrite(
			self.metadata_directory + 4,
			&size_u32(metadata.len())?.to_le_bytes(),
		)?;
		pe.append_section(&content)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::method_body::Operand;
	use crate::dotnet::opcode::OpCode;

	const FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/Fixture.dll");

	fn fixture() -> Module {
		Module::read(FIXTURE.to_vec()).unwrap()
	}

	fn methods(module: &Module) -> Vec<Token> {
		let count = module.metadata.tables.table(TableId::METHOD_DEF).len() as u32;
		(1..=count)
			.map(|row| Token::new(TableId::METHOD_DEF, row))
			.collect()
	}

	fn method(module: &Module, name: &str) -> Token {
		methods(module)
			.into_iter()
			.find(|token| {
				let row = module
					.metadata
					.tables
					.table(TableId::METHOD_DEF)
					.row(token.row)
					.unwrap();
				module.metadata.string(row[3]).unwrap() == name
			})
			.unwrap()
	}

	#[test]
	fn method_bodies_round_trip_byte_for_byte() {
		let module = fixture();
		let mut count = 0;
		for method in methods(&module) {
			if let Some(body) = module.method_body(method).unwrap() {
				let address = module
					.metadata
					.tables
					.table(TableId::METHOD_DEF)
					.row(method.row)
					.unwrap()[0];
				let bytes = &module.pe.bytes()[module.pe.offset_of(address).unwrap()..];
				let (_, size) = MethodBody::parse(bytes).unwrap();

				assert_eq!(body.to_bytes().unwrap(), bytes[..size]);
				count += 1;
			}
		}
		assert!(count > 10);
	}

	#[test]
	fn rewriting_everything_changes_nothing_but_addresses() {
		let mut module = fixture();
		for _ in 0..3 {
			let original = module.clone();
			for method in methods(&module) {
				if let Some(body) = module.method_body(method).unwrap() {
					module.set_method_body(method, body);
				}
			}

			module = Module::read(module.write().unwrap()).unwrap();

			for method in methods(&original) {
				assert_eq!(module.method_body(method), original.method_body(method));
			}
			for id in (0..).map(TableId).take(crate::dotnet::tables::TABLE_COUNT) {
				if id != TableId::METHOD_DEF {
					assert_eq!(
						module.metadata.tables.table(id),
						original.metadata.tables.table(id)
					);
				}
			}
		}
	}

	#[test]
	fn edits_and_additions_are_written() {
		let mut module = fixture();
		let loop_method = method(&module, "Loop");
		let mut body = MethodBody::new(8);
		let text = module.metadata.add_user_string("h\u{e9}llo").unwrap();
		for (opcode, operand) in [
			(
				OpCode::LDSTR,
				Operand::Token(Token::from_value(0x7000_0000 | text)),
			),
			(OpCode::POP, Operand::None),
			(OpCode::LDC_I8, Operand::I64(-5)),
			(OpCode::RET, Operand::None),
		] {
			let instruction = body.instruction(opcode, operand);
			body.instructions.push(instruction);
		}
		module.set_method_body(loop_method, body.clone());
		let name = module.metadata.add_string("Added").unwrap();
		let blob = module.metadata.add_blob(&[6, 8]).unwrap();
		let field = module
			.metadata
			.tables
			.add_row(TableId::FIELD, &[0x16, name, blob])
			.unwrap();

		let written = Module::read(module.write().unwrap()).unwrap();

		assert_eq!(written.method_body(loop_method).unwrap(), Some(body));
		assert_eq!(written.metadata.user_string(text).unwrap(), "h\u{e9}llo");
		let row = written
			.metadata
			.tables
			.table(TableId::FIELD)
			.row(field.row)
			.unwrap();
		assert_eq!(written.metadata.string(row[1]).unwrap(), "Added");
		assert_eq!(written.metadata.blob(row[2]).unwrap(), [6, 8]);
	}

	#[test]
	fn methods_without_a_body_have_none() {
		let module = fixture();

		assert_eq!(module.method_body(method(&module, "BeginInvoke")), Ok(None));
		assert!(
			module
				.method_body(Token::new(TableId::METHOD_DEF, 9999))
				.is_err()
		);
		assert!(module.method_body(Token::new(TableId::FIELD, 1)).is_err());
	}

	#[test]
	fn damaged_assemblies_never_cause_a_panic() {
		for length in (0..FIXTURE.len()).step_by(37) {
			let _ = Module::read(FIXTURE[..length].to_vec());
		}
		let mut state = 1_u32;
		for _ in 0..4000 {
			let mut bytes = FIXTURE.to_vec();
			for _ in 0..4 {
				state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
				bytes[state as usize % FIXTURE.len()] = (state >> 24) as u8;
			}
			if let Ok(module) = Module::read(bytes) {
				for method in methods(&module) {
					let _ = module
						.method_body(method)
						.map(|body| body.map(|body| body.to_bytes()));
				}
				let _ = module.write();
			}
		}
	}
}
