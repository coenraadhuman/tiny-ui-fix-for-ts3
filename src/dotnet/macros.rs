// SPDX-License-Identifier: BSL-1.0
//! Conversion between the compact forms of instructions and their general equivalents.
//!
//! Code is simplified before it is edited, so that a patch only has to know one form of each instruction.

use super::method_body::{Instruction, MethodBody, Operand};
use super::opcode::OpCode;

const COMPACT_VARIABLES: u16 = 4;
const LAST_COMPACT_INTEGER: i32 = 8;

/// The general, short and most compact forms of the instructions which use a variable.
const VARIABLES: [(OpCode, OpCode, Option<OpCode>); 6] = [
	(OpCode::LDARG, OpCode::LDARG_S, Some(OpCode::LDARG_0)),
	(OpCode::LDARGA, OpCode::LDARGA_S, None),
	(OpCode::STARG, OpCode::STARG_S, None),
	(OpCode::LDLOC, OpCode::LDLOC_S, Some(OpCode::LDLOC_0)),
	(OpCode::LDLOCA, OpCode::LDLOCA_S, None),
	(OpCode::STLOC, OpCode::STLOC_S, Some(OpCode::STLOC_0)),
];

fn simplify(instruction: &mut Instruction) {
	let value = instruction.opcode.value();
	for (general, short, compact) in VARIABLES {
		if instruction.opcode == short {
			instruction.opcode = general;
		} else if let Some(first) = compact
			&& (first.value()..first.value() + COMPACT_VARIABLES).contains(&value)
		{
			instruction.opcode = general;
			instruction.operand = Operand::Variable(value - first.value());
		}
	}
	if (OpCode::LDC_I4_M1.value()..=OpCode::LDC_I4_8.value()).contains(&value) {
		instruction.opcode = OpCode::LDC_I4;
		instruction.operand = Operand::I32(i32::from(value) - i32::from(OpCode::LDC_I4_0.value()));
	} else if let (OpCode::LDC_I4_S, Operand::I8(value)) =
		(instruction.opcode, &instruction.operand)
	{
		instruction.opcode = OpCode::LDC_I4;
		instruction.operand = Operand::I32(i32::from(*value));
	}
	instruction.opcode = instruction.opcode.to_long_branch();
}

fn compact_integer(value: i32) -> Option<OpCode> {
	if !(-1..=LAST_COMPACT_INTEGER).contains(&value) {
		return None;
	}
	u16::try_from(i32::from(OpCode::LDC_I4_0.value()) + value)
		.ok()
		.and_then(OpCode::from_value)
}

fn optimise(instruction: &mut Instruction) {
	match instruction.operand {
		Operand::Variable(index) => {
			for (general, short, compact) in VARIABLES {
				if instruction.opcode != general {
					continue;
				}
				if let Some(first) = compact.filter(|_| index < COMPACT_VARIABLES)
					&& let Some(opcode) = OpCode::from_value(first.value() + index)
				{
					instruction.opcode = opcode;
					instruction.operand = Operand::None;
				} else if index <= u8::MAX.into() {
					instruction.opcode = short;
				}
				break;
			}
		}
		Operand::I32(value) if instruction.opcode == OpCode::LDC_I4 => {
			if let Some(opcode) = compact_integer(value) {
				instruction.opcode = opcode;
				instruction.operand = Operand::None;
			} else if let Ok(value) = i8::try_from(value) {
				instruction.opcode = OpCode::LDC_I4_S;
				instruction.operand = Operand::I8(value);
			}
		}
		Operand::Branch(_) => instruction.opcode = instruction.opcode.to_short_branch(),
		_ => {}
	}
}

impl MethodBody {
	/// Replaces every compact form of an instruction by its general equivalent.
	pub fn simplify(&mut self) {
		self.instructions.iter_mut().for_each(simplify);
	}

	/// Replaces instructions by their most compact equivalents.
	///
	/// Branches which turn out to be too far for their short form are lengthened on writing.
	pub fn optimise(&mut self) {
		self.instructions.iter_mut().for_each(optimise);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn body(instructions: &[(OpCode, Operand)]) -> MethodBody {
		let mut body = MethodBody::new(8);
		for (opcode, operand) in instructions {
			let instruction = body.instruction(*opcode, operand.clone());
			body.instructions.push(instruction);
		}
		body
	}

	#[test]
	fn converts_between_compact_and_general_forms() {
		for (compact, general) in [
			(
				(OpCode::LDARG_0, Operand::None),
				(OpCode::LDARG, Operand::Variable(0)),
			),
			(
				(OpCode::LDLOC_3, Operand::None),
				(OpCode::LDLOC, Operand::Variable(3)),
			),
			(
				(OpCode::STLOC_2, Operand::None),
				(OpCode::STLOC, Operand::Variable(2)),
			),
			(
				(OpCode::STLOC_S, Operand::Variable(4)),
				(OpCode::STLOC, Operand::Variable(4)),
			),
			(
				(OpCode::LDARG_S, Operand::Variable(255)),
				(OpCode::LDARG, Operand::Variable(255)),
			),
			(
				(OpCode::LDARGA_S, Operand::Variable(0)),
				(OpCode::LDARGA, Operand::Variable(0)),
			),
			(
				(OpCode::STARG_S, Operand::Variable(1)),
				(OpCode::STARG, Operand::Variable(1)),
			),
			(
				(OpCode::LDLOCA_S, Operand::Variable(9)),
				(OpCode::LDLOCA, Operand::Variable(9)),
			),
			(
				(OpCode::LDLOC, Operand::Variable(256)),
				(OpCode::LDLOC, Operand::Variable(256)),
			),
			(
				(OpCode::LDC_I4_M1, Operand::None),
				(OpCode::LDC_I4, Operand::I32(-1)),
			),
			(
				(OpCode::LDC_I4_0, Operand::None),
				(OpCode::LDC_I4, Operand::I32(0)),
			),
			(
				(OpCode::LDC_I4_8, Operand::None),
				(OpCode::LDC_I4, Operand::I32(8)),
			),
			(
				(OpCode::LDC_I4_S, Operand::I8(9)),
				(OpCode::LDC_I4, Operand::I32(9)),
			),
			(
				(OpCode::LDC_I4_S, Operand::I8(-128)),
				(OpCode::LDC_I4, Operand::I32(-128)),
			),
			(
				(OpCode::LDC_I4, Operand::I32(128)),
				(OpCode::LDC_I4, Operand::I32(128)),
			),
			(
				(OpCode::LDNULL, Operand::None),
				(OpCode::LDNULL, Operand::None),
			),
		] {
			let (compact, general) = (body(&[compact]), body(&[general]));

			let mut simplified = compact.clone();
			simplified.simplify();
			let mut optimised = general.clone();
			optimised.optimise();

			assert_eq!(simplified, general);
			assert_eq!(optimised, compact);
		}
	}

	#[test]
	fn converts_branches_and_keeps_their_targets() {
		for (short, long) in [
			(OpCode::BR_S, OpCode::BR),
			(OpCode::BLT_UN_S, OpCode::BLT_UN),
			(OpCode::LEAVE_S, OpCode::LEAVE),
		] {
			let mut body = body(&[(OpCode::RET, Operand::None)]);
			let target = body.instructions[0].label;
			let branch = body.instruction(short, Operand::Branch(target));
			body.instructions.push(branch);
			let original = body.clone();

			body.simplify();
			assert_eq!(body.instructions[1].opcode, long);
			assert_eq!(body.instructions[1].operand, Operand::Branch(target));

			body.optimise();
			assert_eq!(body, original);
		}
	}
}
