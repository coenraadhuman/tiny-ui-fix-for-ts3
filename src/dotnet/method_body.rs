// SPDX-License-Identifier: BSL-1.0
//! The code of a method.

use std::collections::HashMap;

use super::DotNetError;
use super::bytes::{Cursor, pad, size_u32};
use super::metadata::Metadata;
use super::opcode::{OpCode, OperandKind};
use super::signature::TypeSignature;
use super::tables::{TableId, Token};

const FORMAT_MASK: u8 = 3;
const TINY_FORMAT: u8 = 2;
const FAT_FORMAT: u16 = 3;
const TINY_CODE_LIMIT: usize = 64;
const TINY_MAX_STACK: u16 = 8;
const MORE_SECTIONS: u16 = 8;
const INIT_LOCALS: u16 = 0x10;
const FAT_HEADER_WORDS: u16 = 3;
const FAT_HEADER_SIZE: usize = 12;
const EXCEPTION_SECTION: u8 = 1;
const FAT_SECTION: u8 = 0x40;
const MORE_SECTIONS_FOLLOW: u8 = 0x80;
const SMALL_CLAUSE_SIZE: usize = 12;
const FAT_CLAUSE_SIZE: usize = 24;
const TWO_BYTE_LEAD: u8 = 0xFE;

/// Identifies an instruction of a body, for as long as the body exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Label(u32);

#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
	None,
	I8(i8),
	I32(i32),
	I64(i64),
	F32(f32),
	F64(f64),
	Variable(u16),
	Branch(Label),
	Switch(Vec<Label>),
	Token(Token),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Instruction {
	pub label: Label,
	pub opcode: OpCode,
	pub operand: Operand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerKind {
	Catch(Token),
	Filter(Label),
	Finally,
	Fault,
}

/// A protected region and its handler. An end of `None` is the end of the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExceptionHandler {
	pub kind: HandlerKind,
	pub try_start: Label,
	pub try_end: Option<Label>,
	pub handler_start: Label,
	pub handler_end: Option<Label>,
}

/// The code of a method.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MethodBody {
	pub max_stack: u16,
	pub init_locals: bool,
	pub locals: Option<Token>,
	pub instructions: Vec<Instruction>,
	pub exception_handlers: Vec<ExceptionHandler>,
	next_label: u32,
}

struct RawHandler {
	flags: u32,
	try_offset: u32,
	try_size: u32,
	handler_offset: u32,
	handler_size: u32,
	class_or_filter: u32,
}

fn read_handlers(cursor: &mut Cursor<'_>) -> Result<Vec<RawHandler>, DotNetError> {
	let mut handlers = Vec::new();
	loop {
		cursor.align(4);
		let kind = cursor.u8()?;
		if kind & !(FAT_SECTION | MORE_SECTIONS_FOLLOW) != EXCEPTION_SECTION {
			return Err(DotNetError::Unsupported("a method has an unknown section"));
		}
		let is_fat = kind & FAT_SECTION != 0;
		let [a, b, c] = cursor.array()?;
		let count = if is_fat {
			(u32::from_le_bytes([a, b, c, 0]) as usize).saturating_sub(4) / FAT_CLAUSE_SIZE
		} else {
			usize::from(a).saturating_sub(4) / SMALL_CLAUSE_SIZE
		};
		for _ in 0..count {
			handlers.push(if is_fat {
				RawHandler {
					flags: cursor.u32()?,
					try_offset: cursor.u32()?,
					try_size: cursor.u32()?,
					handler_offset: cursor.u32()?,
					handler_size: cursor.u32()?,
					class_or_filter: cursor.u32()?,
				}
			} else {
				RawHandler {
					flags: cursor.u16()?.into(),
					try_offset: cursor.u16()?.into(),
					try_size: cursor.u8()?.into(),
					handler_offset: cursor.u16()?.into(),
					handler_size: cursor.u8()?.into(),
					class_or_filter: cursor.u32()?,
				}
			});
		}
		if kind & MORE_SECTIONS_FOLLOW == 0 {
			return Ok(handlers);
		}
	}
}

/// Finds the labels of the instructions at offsets into the code.
struct Offsets {
	labels: HashMap<u32, Label>,
	code_size: u32,
}

impl Offsets {
	fn label(&self, offset: u32) -> Result<Label, DotNetError> {
		self.labels
			.get(&offset)
			.copied()
			.ok_or(DotNetError::Invalid(
				"a method refers to the middle of an instruction",
			))
	}

	fn end(&self, start: u32, size: u32) -> Result<Option<Label>, DotNetError> {
		match start.checked_add(size) {
			Some(end) if end == self.code_size => Ok(None),
			Some(end) => self.label(end).map(Some),
			None => Err(DotNetError::Invalid(
				"an exception handler is out of bounds",
			)),
		}
	}
}

/// An instruction whose branches are still offsets.
enum RawOperand {
	Resolved(Operand),
	Branch(u32),
	Switch(Vec<u32>),
}

fn read_opcode(cursor: &mut Cursor<'_>) -> Result<OpCode, DotNetError> {
	let first = cursor.u8()?;
	let value = if first == TWO_BYTE_LEAD {
		u16::from_be_bytes([first, cursor.u8()?])
	} else {
		first.into()
	};
	OpCode::from_value(value).ok_or(DotNetError::Invalid("a method has an unknown instruction"))
}

fn read_operand(cursor: &mut Cursor<'_>, kind: OperandKind) -> Result<RawOperand, DotNetError> {
	let relative =
		|cursor: &Cursor<'_>, offset: i32| (cursor.position() as u32).wrapping_add_signed(offset);
	Ok(RawOperand::Resolved(match kind {
		OperandKind::None => Operand::None,
		OperandKind::I8 => Operand::I8(cursor.u8()? as i8),
		OperandKind::I32 => Operand::I32(cursor.u32()? as i32),
		OperandKind::I64 => Operand::I64(i64::from_le_bytes(cursor.array()?)),
		OperandKind::F32 => Operand::F32(f32::from_le_bytes(cursor.array()?)),
		OperandKind::F64 => Operand::F64(f64::from_le_bytes(cursor.array()?)),
		OperandKind::ShortVariable => Operand::Variable(cursor.u8()?.into()),
		OperandKind::Variable => Operand::Variable(cursor.u16()?),
		OperandKind::Token => Operand::Token(Token::from_value(cursor.u32()?)),
		OperandKind::ShortBranch => {
			let offset = i32::from(cursor.u8()? as i8);
			return Ok(RawOperand::Branch(relative(cursor, offset)));
		}
		OperandKind::Branch => {
			let offset = cursor.u32()? as i32;
			return Ok(RawOperand::Branch(relative(cursor, offset)));
		}
		OperandKind::Switch => {
			let count = cursor.u32()? as usize;
			let mut targets = Cursor::at(
				cursor.take(count.checked_mul(4).ok_or(DotNetError::Truncated)?)?,
				0,
			);
			let targets = (0..count).map(|_| Ok(relative(cursor, targets.u32()? as i32)));
			return Ok(RawOperand::Switch(
				targets.collect::<Result<_, DotNetError>>()?,
			));
		}
	}))
}

fn operand_size(opcode: OpCode, operand: &Operand) -> usize {
	match opcode.info().operand {
		OperandKind::None => 0,
		OperandKind::I8 | OperandKind::ShortVariable | OperandKind::ShortBranch => 1,
		OperandKind::Variable => 2,
		OperandKind::I32 | OperandKind::F32 | OperandKind::Branch | OperandKind::Token => 4,
		OperandKind::I64 | OperandKind::F64 => 8,
		OperandKind::Switch => match operand {
			Operand::Switch(targets) => 4 + targets.len() * 4,
			_ => 4,
		},
	}
}

impl MethodBody {
	/// Makes a body without any instructions.
	#[must_use]
	pub fn new(max_stack: u16) -> Self {
		Self {
			max_stack,
			..Self::default()
		}
	}

	/// Parses the body at the start of the given bytes, and returns it with its size.
	///
	/// # Errors
	/// Fails if the body is malformed.
	pub fn parse(bytes: &[u8]) -> Result<(Self, usize), DotNetError> {
		let mut cursor = Cursor::at(bytes, 0);
		let first = cursor.u8()?;
		let mut body = Self::default();
		let mut has_sections = false;
		let code_size = if first & FORMAT_MASK == TINY_FORMAT {
			body.max_stack = TINY_MAX_STACK;
			usize::from(first >> 2)
		} else {
			let flags = u16::from_le_bytes([first, cursor.u8()?]);
			if flags & u16::from(FORMAT_MASK) != FAT_FORMAT || flags >> 12 != FAT_HEADER_WORDS {
				return Err(DotNetError::Invalid("a method has an unknown header"));
			}
			has_sections = flags & MORE_SECTIONS != 0;
			body.init_locals = flags & INIT_LOCALS != 0;
			body.max_stack = cursor.u16()?;
			let code_size = cursor.u32()? as usize;
			body.locals = Some(Token::from_value(cursor.u32()?)).filter(|token| token.row != 0);
			code_size
		};

		let offsets = body.read_code(cursor.take(code_size)?)?;
		if has_sections {
			for handler in read_handlers(&mut cursor)? {
				body.exception_handlers.push(ExceptionHandler {
					kind: match handler.flags {
						0 => HandlerKind::Catch(Token::from_value(handler.class_or_filter)),
						1 => HandlerKind::Filter(offsets.label(handler.class_or_filter)?),
						2 => HandlerKind::Finally,
						4 => HandlerKind::Fault,
						_ => {
							return Err(DotNetError::Invalid(
								"a method has an unknown exception handler",
							));
						}
					},
					try_start: offsets.label(handler.try_offset)?,
					try_end: offsets.end(handler.try_offset, handler.try_size)?,
					handler_start: offsets.label(handler.handler_offset)?,
					handler_end: offsets.end(handler.handler_offset, handler.handler_size)?,
				});
			}
		}
		Ok((body, cursor.position()))
	}

	fn read_code(&mut self, code: &[u8]) -> Result<Offsets, DotNetError> {
		let mut cursor = Cursor::at(code, 0);
		let mut labels = HashMap::new();
		let mut raw = Vec::new();
		while cursor.position() < code.len() {
			let label = self.new_label();
			labels.insert(cursor.position() as u32, label);
			let opcode = read_opcode(&mut cursor)?;
			raw.push((
				label,
				opcode,
				read_operand(&mut cursor, opcode.info().operand)?,
			));
		}

		let offsets = Offsets {
			labels,
			code_size: size_u32(code.len())?,
		};
		self.instructions = raw
			.into_iter()
			.map(|(label, opcode, operand)| {
				let operand = match operand {
					RawOperand::Resolved(operand) => operand,
					RawOperand::Branch(target) => Operand::Branch(offsets.label(target)?),
					RawOperand::Switch(targets) => Operand::Switch(
						targets
							.into_iter()
							.map(|target| offsets.label(target))
							.collect::<Result<_, _>>()?,
					),
				};
				Ok(Instruction {
					label,
					opcode,
					operand,
				})
			})
			.collect::<Result<_, DotNetError>>()?;
		Ok(offsets)
	}

	fn new_label(&mut self) -> Label {
		self.next_label += 1;
		Label(self.next_label)
	}

	/// Makes an instruction which can be inserted into this body.
	pub fn instruction(&mut self, opcode: OpCode, operand: Operand) -> Instruction {
		Instruction {
			label: self.new_label(),
			opcode,
			operand,
		}
	}

	/// Inserts code before the instruction at a position, and returns the position after that code.
	pub fn insert(
		&mut self,
		position: usize,
		code: impl IntoIterator<Item = (OpCode, Operand)>,
	) -> usize {
		let code: Vec<_> = code
			.into_iter()
			.map(|(opcode, operand)| self.instruction(opcode, operand))
			.collect();
		let end = position + code.len();
		self.instructions.splice(position..position, code);
		end
	}

	/// Adds a local variable, and returns its number.
	///
	/// # Errors
	/// Fails if the present variables are invalid, or there would be too many.
	pub fn add_local(
		&mut self,
		metadata: &mut Metadata,
		signature: TypeSignature,
	) -> Result<u16, DotNetError> {
		let mut locals = match self.locals {
			Some(locals) => TypeSignature::parse_locals(metadata.blob(metadata.row(locals)?[0])?)?,
			None => Vec::new(),
		};
		let number = u16::try_from(locals.len()).map_err(|_| DotNetError::TooLarge)?;
		locals.push(signature);
		let signature = metadata.add_blob(&TypeSignature::locals_to_bytes(&locals)?)?;
		self.locals = Some(
			metadata
				.tables
				.add_row(TableId::STANDALONE_SIG, &[signature])?,
		);
		Ok(number)
	}

	/// Serialises the body. Short branches whose targets are too far away are lengthened.
	///
	/// # Errors
	/// Fails if an instruction has the wrong operand, or refers to an instruction which is not in the body.
	pub fn to_bytes(&self) -> Result<Vec<u8>, DotNetError> {
		let mut layout = Layout::of(&self.instructions);
		while layout.lengthen_branches(&self.instructions)? {}
		let code = layout.write_code(&self.instructions)?;

		let is_tiny = code.len() < TINY_CODE_LIMIT
			&& self.max_stack <= TINY_MAX_STACK
			&& !self.init_locals
			&& self.locals.is_none()
			&& self.exception_handlers.is_empty();
		if is_tiny {
			let mut output = vec![(code.len() as u8) << 2 | TINY_FORMAT];
			output.extend_from_slice(&code);
			return Ok(output);
		}

		let mut flags = FAT_FORMAT | FAT_HEADER_WORDS << 12;
		if self.init_locals {
			flags |= INIT_LOCALS;
		}
		if !self.exception_handlers.is_empty() {
			flags |= MORE_SECTIONS;
		}
		let mut output = Vec::with_capacity(FAT_HEADER_SIZE + code.len());
		output.extend_from_slice(&flags.to_le_bytes());
		output.extend_from_slice(&self.max_stack.to_le_bytes());
		output.extend_from_slice(&size_u32(code.len())?.to_le_bytes());
		output.extend_from_slice(&self.locals.map_or(0, Token::value).to_le_bytes());
		output.extend_from_slice(&code);
		if !self.exception_handlers.is_empty() {
			pad(&mut output, 4);
			self.write_handlers(&mut output, &layout)?;
		}
		Ok(output)
	}

	fn write_handlers(&self, output: &mut Vec<u8>, layout: &Layout) -> Result<(), DotNetError> {
		let handlers = self
			.exception_handlers
			.iter()
			.map(|handler| {
				let (flags, class_or_filter) = match handler.kind {
					HandlerKind::Catch(class) => (0, class.value()),
					HandlerKind::Filter(start) => (1, layout.offset(start)?),
					HandlerKind::Finally => (2, 0),
					HandlerKind::Fault => (4, 0),
				};
				let range = |start, end: Option<Label>| {
					let start = layout.offset(start)?;
					let end = end.map_or(Ok(layout.code_size), |end| layout.offset(end))?;
					let size = end
						.checked_sub(start)
						.ok_or(DotNetError::Invalid("an exception handler ends early"))?;
					Ok::<_, DotNetError>((start, size))
				};
				let (try_offset, try_size) = range(handler.try_start, handler.try_end)?;
				let (handler_offset, handler_size) =
					range(handler.handler_start, handler.handler_end)?;
				Ok(RawHandler {
					flags,
					try_offset,
					try_size,
					handler_offset,
					handler_size,
					class_or_filter,
				})
			})
			.collect::<Result<Vec<_>, DotNetError>>()?;

		let small_size = handlers.len() * SMALL_CLAUSE_SIZE + 4;
		let is_small = small_size <= usize::from(u8::MAX)
			&& handlers.iter().all(|handler| {
				handler.try_offset.max(handler.handler_offset) <= u16::MAX.into()
					&& handler.try_size.max(handler.handler_size) <= u8::MAX.into()
			});
		if is_small {
			output.extend_from_slice(&[EXCEPTION_SECTION, small_size as u8, 0, 0]);
			for handler in handlers {
				output.extend_from_slice(&(handler.flags as u16).to_le_bytes());
				output.extend_from_slice(&(handler.try_offset as u16).to_le_bytes());
				output.push(handler.try_size as u8);
				output.extend_from_slice(&(handler.handler_offset as u16).to_le_bytes());
				output.push(handler.handler_size as u8);
				output.extend_from_slice(&handler.class_or_filter.to_le_bytes());
			}
			return Ok(());
		}

		let size = size_u32(handlers.len() * FAT_CLAUSE_SIZE + 4)?;
		if size >> 24 != 0 {
			return Err(DotNetError::TooLarge);
		}
		output.extend_from_slice(
			&(size << 8 | u32::from(EXCEPTION_SECTION | FAT_SECTION)).to_le_bytes(),
		);
		for handler in handlers {
			for field in [
				handler.flags,
				handler.try_offset,
				handler.try_size,
				handler.handler_offset,
				handler.handler_size,
				handler.class_or_filter,
			] {
				output.extend_from_slice(&field.to_le_bytes());
			}
		}
		Ok(())
	}
}

/// The code each instruction is written with, and where.
struct Layout {
	opcodes: Vec<OpCode>,
	ends: Vec<u32>,
	offsets: HashMap<Label, u32>,
	code_size: u32,
}

impl Layout {
	fn of(instructions: &[Instruction]) -> Self {
		let mut layout = Self {
			opcodes: instructions
				.iter()
				.map(|instruction| instruction.opcode)
				.collect(),
			ends: Vec::new(),
			offsets: HashMap::new(),
			code_size: 0,
		};
		layout.place(instructions);
		layout
	}

	fn place(&mut self, instructions: &[Instruction]) {
		self.ends.clear();
		self.code_size = 0;
		for (instruction, opcode) in instructions.iter().zip(&self.opcodes) {
			self.offsets.insert(instruction.label, self.code_size);
			self.code_size += (opcode.size() + operand_size(*opcode, &instruction.operand)) as u32;
			self.ends.push(self.code_size);
		}
	}

	fn offset(&self, label: Label) -> Result<u32, DotNetError> {
		self.offsets
			.get(&label)
			.copied()
			.ok_or(DotNetError::Invalid(
				"a method refers to a removed instruction",
			))
	}

	fn distance(&self, end: u32, target: Label) -> Result<i32, DotNetError> {
		Ok(self.offset(target)?.wrapping_sub(end) as i32)
	}

	/// Returns whether any branch was lengthened, which might put other branches out of range.
	fn lengthen_branches(&mut self, instructions: &[Instruction]) -> Result<bool, DotNetError> {
		let mut changed = false;
		for (index, instruction) in instructions.iter().enumerate() {
			if let Operand::Branch(target) = instruction.operand
				&& self.opcodes[index].info().operand == OperandKind::ShortBranch
				&& i8::try_from(self.distance(self.ends[index], target)?).is_err()
			{
				self.opcodes[index] = self.opcodes[index].to_long_branch();
				changed = true;
			}
		}
		if changed {
			self.place(instructions);
		}
		Ok(changed)
	}

	fn write_code(&self, instructions: &[Instruction]) -> Result<Vec<u8>, DotNetError> {
		let mut output = Vec::with_capacity(self.code_size as usize);
		for ((instruction, opcode), &end) in instructions.iter().zip(&self.opcodes).zip(&self.ends)
		{
			let value = opcode.value().to_be_bytes();
			output.extend_from_slice(&value[2 - opcode.size()..]);
			match (opcode.info().operand, &instruction.operand) {
				(OperandKind::None, Operand::None) => {}
				(OperandKind::I8, Operand::I8(value)) => {
					output.extend_from_slice(&value.to_le_bytes())
				}
				(OperandKind::I32, Operand::I32(value)) => {
					output.extend_from_slice(&value.to_le_bytes())
				}
				(OperandKind::I64, Operand::I64(value)) => {
					output.extend_from_slice(&value.to_le_bytes())
				}
				(OperandKind::F32, Operand::F32(value)) => {
					output.extend_from_slice(&value.to_le_bytes())
				}
				(OperandKind::F64, Operand::F64(value)) => {
					output.extend_from_slice(&value.to_le_bytes())
				}
				(OperandKind::ShortVariable, Operand::Variable(index)) => {
					output.push(
						u8::try_from(*index)
							.map_err(|_| DotNetError::Invalid("a variable is out of range"))?,
					);
				}
				(OperandKind::Variable, Operand::Variable(index)) => {
					output.extend_from_slice(&index.to_le_bytes())
				}
				(OperandKind::Token, Operand::Token(token)) => {
					output.extend_from_slice(&token.value().to_le_bytes())
				}
				(OperandKind::ShortBranch, Operand::Branch(target)) => {
					output.push(self.distance(end, *target)? as u8)
				}
				(OperandKind::Branch, Operand::Branch(target)) => {
					output.extend_from_slice(&self.distance(end, *target)?.to_le_bytes());
				}
				(OperandKind::Switch, Operand::Switch(targets)) => {
					output.extend_from_slice(&size_u32(targets.len())?.to_le_bytes());
					for target in targets {
						output.extend_from_slice(&self.distance(end, *target)?.to_le_bytes());
					}
				}
				_ => return Err(DotNetError::Invalid("an instruction has the wrong operand")),
			}
		}
		Ok(output)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn body(code: &[u8]) -> MethodBody {
		let mut bytes = vec![(code.len() as u8) << 2 | TINY_FORMAT];
		bytes.extend_from_slice(code);
		MethodBody::parse(&bytes).unwrap().0
	}

	#[test]
	fn lengthens_branches_only_when_needed() {
		let mut body = body(&[0x2B, 0x00, 0x2A]);
		let target = body.instructions[1].label;
		for count in [126, 1] {
			for _ in 0..count {
				let nop = body.instruction(OpCode::NOP, Operand::None);
				body.instructions.insert(1, nop);
			}
			body.instructions[0].operand = Operand::Branch(target);
		}
		assert_eq!(
			body.to_bytes().unwrap()[FAT_HEADER_SIZE..][..2],
			[0x2B, 127]
		);

		let nop = body.instruction(OpCode::NOP, Operand::None);
		body.instructions.insert(1, nop);
		assert_eq!(
			body.to_bytes().unwrap()[FAT_HEADER_SIZE..][..5],
			[0x38, 128, 0, 0, 0]
		);
	}

	#[test]
	fn moves_exception_handlers_with_their_instructions() {
		let mut body = body(&[0x00, 0xDE, 0x01, 0xDC, 0x2A]);
		let labels: Vec<_> = body
			.instructions
			.iter()
			.map(|instruction| instruction.label)
			.collect();
		body.exception_handlers.push(ExceptionHandler {
			kind: HandlerKind::Finally,
			try_start: labels[0],
			try_end: Some(labels[2]),
			handler_start: labels[2],
			handler_end: Some(labels[3]),
		});
		for size in [5, 300, 70_000] {
			while body.instructions.len() < size {
				let nop = body.instruction(OpCode::NOP, Operand::None);
				body.instructions.insert(1, nop);
			}

			let (parsed, _) = MethodBody::parse(&body.to_bytes().unwrap()).unwrap();

			let handler = parsed.exception_handlers[0];
			let position = |label| {
				parsed
					.instructions
					.iter()
					.position(|instruction| instruction.label == label)
			};
			assert_eq!(position(handler.try_start), Some(0));
			assert_eq!(handler.try_end, Some(handler.handler_start));
			assert_eq!(
				position(handler.handler_start),
				Some(parsed.instructions.len() - 2)
			);
			assert_eq!(
				handler.handler_end.and_then(position),
				Some(parsed.instructions.len() - 1)
			);
		}
	}

	#[test]
	fn rejects_malformed_bodies() {
		for bytes in [
			&[][..],
			&[2 << 2 | 2, 0x2A],
			&[1 << 2 | 2, 0x24],
			&[2 << 2 | 2, 0x2B, 0x05],
			&[1 << 2 | 2, 0x20],
			&[0x03, 0x10],
			&[0x00],
		] {
			assert!(MethodBody::parse(bytes).is_err(), "{bytes:?} was accepted");
		}
	}

	#[test]
	fn rejects_bodies_which_cannot_be_written() {
		let mut dangling = body(&[0x2B, 0x00, 0x2A]);
		dangling.instructions.pop();
		assert!(dangling.to_bytes().is_err());

		let mut mismatched = body(&[0x2A]);
		mismatched.instructions[0].operand = Operand::I32(1);
		assert!(mismatched.to_bytes().is_err());

		let mut out_of_range = body(&[0x0E, 0x04, 0x2A]);
		out_of_range.instructions[0].operand = Operand::Variable(256);
		assert!(out_of_range.to_bytes().is_err());
	}
}
