// SPDX-License-Identifier: BSL-1.0
//! Calculation of how many values a method puts on the evaluation stack.

use std::collections::HashMap;

use super::DotNetError;
use super::metadata::Metadata;
use super::method_body::{HandlerKind, Instruction, Label, MethodBody, Operand};
use super::opcode::{Flow, OpCode};
use super::signature::{MethodSignature, Primitive, TypeSignature};
use super::tables::{METHOD_DEF_OR_REF, TableId, Token};

impl Metadata {
	/// The signature of a method, wherever it is defined, or of an indirect call.
	///
	/// # Errors
	/// Fails if the token is not that of a method.
	pub fn method_signature(&self, method: Token) -> Result<MethodSignature, DotNetError> {
		let invalid = DotNetError::Invalid("a token does not refer to a method");
		let Some(row) = self.tables.table(method.table).row(method.row) else {
			return Err(invalid);
		};
		let signature = match method.table {
			TableId::METHOD_DEF => row[4],
			TableId::MEMBER_REF => row[2],
			TableId::STANDALONE_SIG => row[0],
			TableId::METHOD_SPEC => {
				let method = METHOD_DEF_OR_REF.decode(row[0])?.ok_or(invalid)?;
				return self.method_signature(method);
			}
			_ => return Err(invalid),
		};
		MethodSignature::parse(self.blob(signature)?)
	}
}

fn is_void(signature: &TypeSignature) -> bool {
	match signature {
		TypeSignature::Primitive(primitive) => *primitive == Primitive::Void,
		TypeSignature::Modified { inner, .. } => is_void(inner),
		_ => false,
	}
}

/// How many values an instruction takes off the stack, and how many it then puts on it.
fn effect_of(instruction: &Instruction, metadata: &Metadata) -> Result<(u32, u32), DotNetError> {
	let info = instruction.opcode.info();
	if let (Some(pops), Some(pushes)) = (info.pops, info.pushes) {
		return Ok((pops.into(), pushes.into()));
	}
	let Operand::Token(method) = instruction.operand else {
		return Ok((0, 0));
	};
	let signature = metadata.method_signature(method)?;
	let parameters = signature.parameters.len() as u32;
	if instruction.opcode == OpCode::NEWOBJ {
		return Ok((parameters, 1));
	}
	let extra =
		u32::from(signature.has_implicit_this()) + u32::from(instruction.opcode == OpCode::CALLI);
	Ok((
		parameters + extra,
		u32::from(!is_void(&signature.return_type)),
	))
}

/// How much deeper an instruction leaves the stack, or `None` if that takes more than its operand to know.
///
/// The object which `newobj` creates is counted as if it were taken off the stack as well. The
/// patches were made with an inspection which does so, and thus depend on it.
///
/// # Errors
/// Fails if the instruction calls something which is not a method.
pub fn depth_change(
	instruction: &Instruction,
	metadata: &Metadata,
) -> Result<Option<i32>, DotNetError> {
	if matches!(
		instruction.opcode,
		OpCode::CALLI | OpCode::RET | OpCode::LEAVE | OpCode::LEAVE_S
	) {
		return Ok(None);
	}
	let (pops, pushes) = effect_of(instruction, metadata)?;
	let quirk = i32::from(instruction.opcode == OpCode::NEWOBJ);
	Ok(Some(pushes as i32 - pops as i32 - quirk))
}

/// The greatest depth, and the places which are still to be followed.
struct Walk {
	positions: HashMap<Label, usize>,
	depths: Vec<Option<u32>>,
	pending: Vec<usize>,
}

impl Walk {
	fn visit(&mut self, position: usize, depth: u32) -> Result<(), DotNetError> {
		let known = self
			.depths
			.get_mut(position)
			.ok_or(DotNetError::Invalid("a method runs past its end"))?;
		match known {
			Some(known) if *known == depth => {}
			Some(_) => {
				return Err(DotNetError::Invalid(
					"the stack of a method has two depths in one place",
				));
			}
			None => {
				*known = Some(depth);
				self.pending.push(position);
			}
		}
		Ok(())
	}

	fn visit_label(&mut self, label: Label, depth: u32) -> Result<(), DotNetError> {
		let position = *self.positions.get(&label).ok_or(DotNetError::Invalid(
			"a method refers to a removed instruction",
		))?;
		self.visit(position, depth)
	}
}

impl MethodBody {
	/// Calculates how much of the stack the code needs.
	///
	/// # Errors
	/// Fails if the code takes more off the stack than is on it, or its depth is inconsistent.
	pub fn required_stack(&self, metadata: &Metadata) -> Result<u16, DotNetError> {
		let mut walk = Walk {
			positions: self
				.instructions
				.iter()
				.enumerate()
				.map(|(position, instruction)| (instruction.label, position))
				.collect(),
			depths: vec![None; self.instructions.len()],
			pending: Vec::new(),
		};
		walk.visit(0, 0)?;
		for handler in &self.exception_handlers {
			let depth = match handler.kind {
				HandlerKind::Catch(_) => 1,
				HandlerKind::Filter(start) => {
					walk.visit_label(start, 1)?;
					1
				}
				HandlerKind::Finally | HandlerKind::Fault => 0,
			};
			walk.visit_label(handler.handler_start, depth)?;
		}

		let mut greatest = u32::from(!self.exception_handlers.is_empty());
		while let Some(position) = walk.pending.pop() {
			let instruction = &self.instructions[position];
			let (pops, pushes) = effect_of(instruction, metadata)?;
			let depth = walk.depths[position]
				.unwrap_or_default()
				.checked_sub(pops)
				.ok_or(DotNetError::Invalid(
					"a method takes more off the stack than is on it",
				))?
				+ pushes;
			greatest = greatest.max(depth);

			let is_leaving = matches!(instruction.opcode, OpCode::LEAVE | OpCode::LEAVE_S);
			match &instruction.operand {
				Operand::Branch(target) => {
					walk.visit_label(*target, if is_leaving { 0 } else { depth })?;
				}
				Operand::Switch(targets) => {
					for &target in targets {
						walk.visit_label(target, depth)?;
					}
				}
				_ => {}
			}
			let continues = !matches!(
				instruction.opcode.info().flow,
				Flow::Branch | Flow::Return | Flow::Throw
			) && instruction.opcode != OpCode::JMP;
			if continues {
				walk.visit(position + 1, depth)?;
			}
		}
		u16::try_from(greatest).map_err(|_| DotNetError::TooLarge)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::module::Module;

	fn fixture() -> Module {
		Module::read(include_bytes!("../../tests/fixtures/Fixture.dll").to_vec()).unwrap()
	}

	fn body(instructions: &[(OpCode, Operand)]) -> MethodBody {
		let mut body = MethodBody::new(0);
		for (opcode, operand) in instructions {
			let instruction = body.instruction(*opcode, operand.clone());
			body.instructions.push(instruction);
		}
		body
	}

	fn required(instructions: &[(OpCode, Operand)]) -> Result<u16, DotNetError> {
		body(instructions).required_stack(&fixture().metadata)
	}

	#[test]
	fn compiled_methods_need_no_more_than_they_reserve() {
		let module = fixture();
		let mut exact = 0;
		for row in 1..=module.metadata.tables.table(TableId::METHOD_DEF).len() as u32 {
			let method = Token::new(TableId::METHOD_DEF, row);
			if let Some(body) = module.method_body(method).unwrap() {
				let required = body.required_stack(&module.metadata).unwrap();

				assert!(required <= body.max_stack, "method {row}: {required}");
				exact += usize::from(required == body.max_stack);
			}
		}
		assert!(exact > 3, "{exact}");
	}

	#[test]
	fn follows_code_until_it_ends() {
		let one = (OpCode::LDC_I4_1, Operand::None);
		let ret = (OpCode::RET, Operand::None);
		assert_eq!(
			required(&[
				one.clone(),
				one.clone(),
				(OpCode::ADD, Operand::None),
				ret.clone()
			]),
			Ok(2)
		);
		assert_eq!(required(&[ret, one.clone(), one.clone()]), Ok(0));
		assert!(required(&[one]).is_err());
		assert!(required(&[]).is_err());
		assert!(required(&[(OpCode::POP, Operand::None)]).is_err());
	}

	#[test]
	fn rejects_a_loop_which_keeps_growing_the_stack() {
		let mut body = body(&[(OpCode::LDC_I4_1, Operand::None)]);
		let start = body.instructions[0].label;
		let branch = body.instruction(OpCode::BR, Operand::Branch(start));
		body.instructions.push(branch);

		assert!(body.required_stack(&fixture().metadata).is_err());
	}

	#[test]
	fn only_methods_have_a_method_signature() {
		let metadata = fixture().metadata;
		for table in [
			TableId::METHOD_DEF,
			TableId::MEMBER_REF,
			TableId::METHOD_SPEC,
			TableId::STANDALONE_SIG,
			TableId::TYPE_DEF,
		] {
			let token = Token::new(table, 0xFF_FFFF);
			assert!(metadata.method_signature(token).is_err());
		}
		let some_type = Token::new(TableId::TYPE_DEF, 1);
		assert!(metadata.method_signature(some_type).is_err());
	}
}
