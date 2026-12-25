// SPDX-License-Identifier: BSL-1.0
//! References from one assembly to the types and members of another.

use super::DotNetError;
use super::metadata::Metadata;
use super::names::Names;
use super::signature::{MethodSignature, TypeSignature};
use super::tables::{MEMBER_REF_PARENT, METHOD_DEF_OR_REF, RESOLUTION_SCOPE, TableId, Token};

const HAS_PUBLIC_KEY: u32 = 1;
const ASSEMBLY_NAME: usize = 7;
const ASSEMBLY_REF_NAME: usize = 6;

fn missing() -> DotNetError {
	DotNetError::Invalid("a token refers to nothing")
}

impl Metadata {
	pub(super) fn row(&self, token: Token) -> Result<&[u32], DotNetError> {
		self.tables
			.table(token.table)
			.row(token.row)
			.ok_or_else(missing)
	}

	/// The name of a method, without its type and parameters.
	///
	/// # Errors
	/// Fails if there is no such method.
	pub fn method_name(&self, method: Token) -> Result<&str, DotNetError> {
		let row = self.row(method)?;
		match method.table {
			TableId::METHOD_DEF => self.string(row[3]),
			TableId::MEMBER_REF => self.string(row[1]),
			TableId::METHOD_SPEC => {
				self.method_name(METHOD_DEF_OR_REF.decode(row[0])?.ok_or_else(missing)?)
			}
			_ => Err(missing()),
		}
	}

	/// Finds the first row for which a test holds.
	fn find_row(
		&self,
		table: TableId,
		matches: impl Fn(&[u32]) -> Result<bool, DotNetError>,
	) -> Result<Option<Token>, DotNetError> {
		for (index, row) in self.tables.table(table).rows().enumerate() {
			if matches(row)? {
				return Ok(Some(Token::new(table, index as u32 + 1)));
			}
		}
		Ok(None)
	}

	/// The name of this assembly, if it is not a mere module.
	///
	/// # Errors
	/// Fails if the name is malformed.
	pub fn assembly_name(&self) -> Result<Option<&str>, DotNetError> {
		self.tables
			.table(TableId::ASSEMBLY)
			.row(1)
			.map(|row| self.string(row[ASSEMBLY_NAME]))
			.transpose()
	}

	/// Finds the reference to an assembly by its name.
	///
	/// # Errors
	/// Fails if the name of an assembly is malformed.
	pub fn find_assembly_reference(&self, name: &str) -> Result<Option<Token>, DotNetError> {
		self.find_row(TableId::ASSEMBLY_REF, |row| {
			Ok(self.string(row[ASSEMBLY_REF_NAME])? == name)
		})
	}

	/// Gets a reference to a type, which is added if there is none yet.
	///
	/// The scope is an assembly, or the enclosing type of a nested type.
	///
	/// # Errors
	/// Fails if the scope is invalid, or the assembly would be too large.
	pub fn reference_type(
		&mut self,
		scope: Token,
		namespace: &str,
		name: &str,
	) -> Result<Token, DotNetError> {
		let scope = RESOLUTION_SCOPE.encode(scope)?;
		let existing =
			self.find_row(TableId::TYPE_REF, |row| {
				Ok(row[0] == scope
					&& self.string(row[1])? == name
					&& self.string(row[2])? == namespace)
			})?;
		if let Some(existing) = existing {
			return Ok(existing);
		}
		let row = [scope, self.add_string(name)?, self.add_string(namespace)?];
		self.tables.add_row(TableId::TYPE_REF, &row)
	}

	/// Gets a reference to a member of a type, which is added if there is none yet.
	///
	/// # Errors
	/// Fails if the type is invalid, or the assembly would be too large.
	pub fn reference_member(
		&mut self,
		declaring_type: Token,
		name: &str,
		signature: &[u8],
	) -> Result<Token, DotNetError> {
		let parent = MEMBER_REF_PARENT.encode(declaring_type)?;
		let existing = self.find_row(TableId::MEMBER_REF, |row| {
			Ok(row[0] == parent && self.string(row[1])? == name && self.blob(row[2])? == signature)
		})?;
		if let Some(existing) = existing {
			return Ok(existing);
		}
		let row = [parent, self.add_string(name)?, self.add_blob(signature)?];
		self.tables.add_row(TableId::MEMBER_REF, &row)
	}

	/// Gets a token for a constructed type, which is added if there is none yet.
	///
	/// # Errors
	/// Fails if the type is invalid, or the assembly would be too large.
	pub fn specify_type(&mut self, signature: &TypeSignature) -> Result<Token, DotNetError> {
		let signature = signature.to_bytes()?;
		let existing =
			self.find_row(
				TableId::TYPE_SPEC,
				|row| Ok(self.blob(row[0])? == signature),
			)?;
		if let Some(existing) = existing {
			return Ok(existing);
		}
		let signature = self.add_blob(&signature)?;
		self.tables.add_row(TableId::TYPE_SPEC, &[signature])
	}

	fn enclosing_type(&self, definition: u32) -> Option<u32> {
		self.tables
			.table(TableId::NESTED_CLASS)
			.rows()
			.find(|row| row[0] == definition)
			.map(|row| row[1])
	}

	fn find_definition(
		&self,
		enclosing: Option<Token>,
		namespace: &str,
		name: &str,
	) -> Result<Token, DotNetError> {
		for (index, row) in self.tables.table(TableId::TYPE_DEF).rows().enumerate() {
			let index = index as u32 + 1;
			if self.string(row[1])? == name
				&& self.string(row[2])? == namespace
				&& self.enclosing_type(index) == enclosing.map(|enclosing| enclosing.row)
			{
				return Ok(Token::new(TableId::TYPE_DEF, index));
			}
		}
		Err(DotNetError::Invalid(
			"another assembly refers to a type which does not exist",
		))
	}
}

/// Makes things which are known to one assembly usable in another.
#[derive(Debug)]
pub struct Importer<'a> {
	source: &'a Metadata,
	names: Names<'a>,
}

impl<'a> Importer<'a> {
	/// # Errors
	/// Fails if the metadata is malformed.
	pub fn new(source: &'a Metadata) -> Result<Self, DotNetError> {
		Ok(Self {
			source,
			names: Names::new(source)?,
		})
	}

	/// Gets a token for a type of the source which is valid in the target.
	///
	/// # Errors
	/// Fails if there is no such type, or the target cannot refer to it.
	pub fn import_type(&self, target: &mut Metadata, token: Token) -> Result<Token, DotNetError> {
		let row = self.source.row(token)?;
		let enclosing = match token.table {
			TableId::TYPE_DEF => self
				.source
				.enclosing_type(token.row)
				.map(|enclosing| Token::new(TableId::TYPE_DEF, enclosing)),
			TableId::TYPE_REF => {
				let scope = RESOLUTION_SCOPE.decode(row[0])?;
				match scope.map(|scope| scope.table) {
					Some(TableId::TYPE_REF) => scope,
					Some(TableId::ASSEMBLY_REF | TableId::MODULE) => None,
					_ => {
						return Err(DotNetError::Unsupported(
							"a type is defined in another module",
						));
					}
				}
			}
			TableId::TYPE_SPEC => {
				let mut signature = TypeSignature::parse(self.source.blob(row[0])?)?;
				signature.map_tokens(&mut |token| self.import_type(target, token))?;
				return target.specify_type(&signature);
			}
			_ => return Err(missing()),
		};
		let name = self.source.string(row[1])?;
		let namespace = self.source.string(row[2])?;
		let scope = match enclosing {
			Some(enclosing) => Some(self.import_type(target, enclosing)?),
			None => self.import_assembly(target, token)?,
		};
		match scope {
			Some(scope) if scope.table != TableId::TYPE_DEF => {
				target.reference_type(scope, namespace, name)
			}
			enclosing => target.find_definition(enclosing, namespace, name),
		}
	}

	/// Gets a token for a field or method of the source which is valid in the target.
	///
	/// # Errors
	/// Fails if there is no such member, or the target cannot refer to it.
	pub fn import_member(&self, target: &mut Metadata, token: Token) -> Result<Token, DotNetError> {
		let row = self.source.row(token)?;
		let (declaring_type, name, signature) = match token.table {
			TableId::FIELD => (self.names.declaring_type(token)?, row[1], row[2]),
			TableId::METHOD_DEF => (self.names.declaring_type(token)?, row[3], row[4]),
			TableId::MEMBER_REF => (
				MEMBER_REF_PARENT.decode(row[0])?.ok_or_else(missing)?,
				row[1],
				row[2],
			),
			TableId::METHOD_SPEC => {
				let method = METHOD_DEF_OR_REF.decode(row[0])?.ok_or_else(missing)?;
				let method = self.import_member(target, method)?;
				let mut arguments = TypeSignature::parse_method_spec(self.source.blob(row[1])?)?;
				for argument in &mut arguments {
					argument.map_tokens(&mut |token| self.import_type(target, token))?;
				}
				let arguments = TypeSignature::method_spec_to_bytes(&arguments)?;
				let row = [
					METHOD_DEF_OR_REF.encode(method)?,
					target.add_blob(&arguments)?,
				];
				return target.tables.add_row(TableId::METHOD_SPEC, &row);
			}
			_ => return Err(missing()),
		};
		let declaring_type = self.import_type(target, declaring_type)?;
		let signature = self.source.blob(signature)?;
		let mut replace = |token| self.import_type(target, token);
		let signature = if token.table != TableId::METHOD_DEF
			&& let Ok(mut field) = TypeSignature::parse_field(signature)
		{
			field.map_tokens(&mut replace)?;
			field.to_field_bytes()?
		} else {
			let mut method = MethodSignature::parse(signature)?;
			method.map_tokens(&mut replace)?;
			method.to_bytes()?
		};
		target.reference_member(declaring_type, self.source.string(name)?, &signature)
	}

	/// Gets a reference to the assembly which defines a type, or `None` if that is the target itself.
	fn import_assembly(
		&self,
		target: &mut Metadata,
		defined_type: Token,
	) -> Result<Option<Token>, DotNetError> {
		let scope = match defined_type.table {
			TableId::TYPE_REF => RESOLUTION_SCOPE.decode(self.source.row(defined_type)?[0])?,
			_ => None,
		}
		.filter(|scope| scope.table == TableId::ASSEMBLY_REF)
		.unwrap_or(Token::new(TableId::ASSEMBLY, 1));

		let row = self.source.row(scope)?;
		let (version, flags, key, name, culture) = if scope.table == TableId::ASSEMBLY {
			(&row[1..5], row[5], row[6], row[7], row[8])
		} else {
			(&row[..4], row[4], row[5], row[6], row[7])
		};
		let name = self.source.string(name)?;
		if target.assembly_name()? == Some(name) {
			return Ok(None);
		}
		if let Some(existing) = target.find_assembly_reference(name)? {
			return Ok(Some(existing));
		}

		let key = self.source.blob(key)?;
		let flags = match scope.table {
			TableId::ASSEMBLY if key.is_empty() => 0,
			TableId::ASSEMBLY => HAS_PUBLIC_KEY,
			_ => flags,
		};
		let row = [
			version[0],
			version[1],
			version[2],
			version[3],
			flags,
			if key.is_empty() {
				0
			} else {
				target.add_blob(key)?
			},
			target.add_string(name)?,
			target.add_string(self.source.string(culture)?)?,
			0,
		];
		target.tables.add_row(TableId::ASSEMBLY_REF, &row).map(Some)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::definitions::Definitions;
	use crate::dotnet::module::Module;
	use crate::dotnet::names::Context;

	const FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/Fixture.dll");

	fn metadata() -> Metadata {
		Module::read(FIXTURE.to_vec()).unwrap().metadata
	}

	/// The same assembly under another name, so that it can refer to the fixture.
	fn other_assembly() -> Metadata {
		let mut metadata = metadata();
		let name = metadata.add_string("Other").unwrap();
		metadata
			.tables
			.table_mut(TableId::ASSEMBLY)
			.row_mut(1)
			.unwrap()[ASSEMBLY_NAME] = name;
		metadata
	}

	fn tokens(metadata: &Metadata, table: TableId) -> impl Iterator<Item = Token> + use<> {
		(1..=metadata.tables.table(table).len() as u32).map(move |row| Token::new(table, row))
	}

	#[test]
	fn imports_keep_the_names_of_everything() {
		let source = metadata();
		let mut target = other_assembly();
		let importer = Importer::new(&source).unwrap();
		let source_names = Names::new(&source).unwrap();

		for table in [TableId::TYPE_DEF, TableId::TYPE_REF, TableId::TYPE_SPEC] {
			for token in tokens(&source, table) {
				let imported = importer.import_type(&mut target, token).unwrap();

				assert_eq!(
					Names::new(&target)
						.unwrap()
						.type_name(imported, Context::default())
						.unwrap(),
					source_names.type_name(token, Context::default()).unwrap()
				);
				assert_ne!(imported.table, TableId::TYPE_DEF);
			}
		}
		for table in [TableId::MEMBER_REF, TableId::METHOD_SPEC] {
			for token in tokens(&source, table) {
				let imported = importer.import_member(&mut target, token).unwrap();
				let name = source_names.member_name(token, Context::default()).unwrap();
				// Only its own assembly knows what the parameters of a generic type are called.
				if name.contains("Fixture.Shape/Nested`1") {
					continue;
				}

				assert_eq!(
					Names::new(&target)
						.unwrap()
						.member_name(imported, Context::default())
						.unwrap(),
					name
				);
			}
		}
		assert!(target.find_assembly_reference("Fixture").unwrap().is_some());
		Metadata::parse(&target.to_bytes().unwrap()).unwrap();
	}

	#[test]
	fn definitions_become_references() {
		let source = metadata();
		let mut target = other_assembly();
		let importer = Importer::new(&source).unwrap();
		let definitions = Definitions::new(&source).unwrap();
		let method = definitions
			.find_method("System.String Fixture.Flow::Name(System.Int32)")
			.unwrap()
			.unwrap();
		let field = definitions
			.find_field("Fixture.Shape", "getScale")
			.unwrap()
			.unwrap();

		let method = importer.import_member(&mut target, method).unwrap();
		let field = importer.import_member(&mut target, field).unwrap();

		let names = Names::new(&target).unwrap();
		assert_eq!(
			names.member_name(method, Context::default()).unwrap(),
			"System.String Fixture.Flow::Name(System.Int32)"
		);
		assert_eq!(
			names.member_name(field, Context::default()).unwrap(),
			"Fixture.Getter Fixture.Shape::getScale"
		);
		assert_eq!(method.table, TableId::MEMBER_REF);
	}

	#[test]
	fn importing_again_adds_nothing() {
		let source = metadata();
		let mut target = other_assembly();
		let importer = Importer::new(&source).unwrap();
		let import = |target: &mut Metadata| {
			let members = tokens(&source, TableId::METHOD_DEF)
				.chain(tokens(&source, TableId::FIELD))
				.map(|token| importer.import_member(target, token).unwrap())
				.collect::<Vec<_>>();
			(members, target.to_bytes().unwrap())
		};

		assert_eq!(import(&mut target), import(&mut target));
	}

	#[test]
	fn a_reference_back_to_the_target_becomes_its_definition() {
		let original = metadata();
		let mut referrer = other_assembly();
		let own_type = Definitions::new(&original)
			.unwrap()
			.find_type("Fixture.Shape/Nested`1")
			.unwrap();
		let reference = Importer::new(&original)
			.unwrap()
			.import_type(&mut referrer, own_type)
			.unwrap();
		assert_eq!(reference.table, TableId::TYPE_REF);

		let mut target = original.clone();
		let returned = Importer::new(&referrer)
			.unwrap()
			.import_type(&mut target, reference)
			.unwrap();

		assert_eq!(returned, own_type);
	}

	#[test]
	fn rejects_tokens_which_refer_to_nothing() {
		let source = metadata();
		let mut target = other_assembly();
		let importer = Importer::new(&source).unwrap();
		for table in (0..=0x2C).map(TableId) {
			let token = Token::new(table, 0xFF_FFFF);
			assert!(importer.import_type(&mut target, token).is_err());
			assert!(importer.import_member(&mut target, token).is_err());
		}
	}
}
