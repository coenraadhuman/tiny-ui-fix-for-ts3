// SPDX-License-Identifier: BSL-1.0
//! What is statically known about each instruction.

use std::fmt;

use super::opcodes::INFOS;

const TWO_BYTE_PREFIX: u16 = 0xFE00;
const UNKNOWN: u8 = u8::MAX;
const INDEX_SIZE: usize = 0x200;
const SHORT_TO_LONG_BRANCH: u16 = OpCode::BR.0 - OpCode::BR_S.0;

/// The kind of operand that follows an instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperandKind {
	None,
	I8,
	I32,
	I64,
	F32,
	F64,
	ShortVariable,
	Variable,
	ShortBranch,
	Branch,
	Switch,
	Token,
}

/// Where control goes after an instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
	Next,
	Branch,
	ConditionalBranch,
	Call,
	Return,
	Throw,
	Prefix,
}

/// What is known about an instruction. Pops and pushes are `None` when they depend on the operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
	pub value: u16,
	pub name: &'static str,
	pub operand: OperandKind,
	pub flow: Flow,
	pub pops: Option<u8>,
	pub pushes: Option<u8>,
}

impl Info {
	pub(super) const fn new(
		value: u16,
		name: &'static str,
		operand: OperandKind,
		flow: Flow,
		pops: Option<u8>,
		pushes: Option<u8>,
	) -> Self {
		Self {
			value,
			name,
			operand,
			flow,
			pops,
			pushes,
		}
	}
}

static INDEX: [u8; INDEX_SIZE] = {
	let mut index = [UNKNOWN; INDEX_SIZE];
	let mut position = 0;
	while position < INFOS.len() {
		index[INFOS[position].value as usize & (INDEX_SIZE - 1)
			| is_two_bytes(INFOS[position].value) << 8] = position as u8;
		position += 1;
	}
	index
};

const fn is_two_bytes(value: u16) -> usize {
	(value >= TWO_BYTE_PREFIX) as usize
}

/// An instruction's code.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct OpCode(pub(super) u16);

impl OpCode {
	/// Looks up a code, where the codes of two bytes start with `0xFE`.
	#[must_use]
	pub fn from_value(value: u16) -> Option<Self> {
		if value > u16::from(u8::MAX) && value & 0xFF00 != TWO_BYTE_PREFIX {
			return None;
		}
		let slot = usize::from(value & 0xFF) | is_two_bytes(value) << 8;
		(INDEX[slot] != UNKNOWN).then_some(Self(value))
	}

	#[must_use]
	pub const fn value(self) -> u16 {
		self.0
	}

	#[must_use]
	pub fn info(self) -> &'static Info {
		let slot = usize::from(self.0 & 0xFF) | is_two_bytes(self.0) << 8;
		&INFOS[usize::from(INDEX[slot])]
	}

	/// The size of the code itself, without its operand.
	#[must_use]
	pub const fn size(self) -> usize {
		1 + is_two_bytes(self.0)
	}

	/// The equivalent with a four-byte offset, if this is a branch with a one-byte offset.
	#[must_use]
	pub fn to_long_branch(self) -> Self {
		match self {
			Self::LEAVE_S => Self::LEAVE,
			_ if self.info().operand == OperandKind::ShortBranch => {
				Self(self.0 + SHORT_TO_LONG_BRANCH)
			}
			_ => self,
		}
	}

	/// The equivalent with a one-byte offset, if this is a branch with a four-byte offset.
	#[must_use]
	pub fn to_short_branch(self) -> Self {
		match self {
			Self::LEAVE => Self::LEAVE_S,
			_ if self.info().operand == OperandKind::Branch => Self(self.0 - SHORT_TO_LONG_BRANCH),
			_ => self,
		}
	}
}

impl fmt::Debug for OpCode {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.info().name)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn finds_every_instruction_by_its_value() {
		for info in &INFOS {
			assert_eq!(OpCode::from_value(info.value).unwrap().info(), info);
		}
		for value in [0x24, 0xFF, 0x0100, 0xFE08, 0xFEFF, 0xFD00] {
			assert_eq!(OpCode::from_value(value), None, "{value:#x}");
		}
	}

	#[test]
	fn lengthens_every_short_branch() {
		for info in INFOS
			.iter()
			.filter(|info| info.operand == OperandKind::ShortBranch)
		{
			let long = OpCode(info.value).to_long_branch().info();

			assert_eq!(long.operand, OperandKind::Branch);
			assert_eq!(Some(long.name), info.name.strip_suffix(".s"));
		}
		assert_eq!(OpCode::ADD.to_long_branch(), OpCode::ADD);
	}
}
