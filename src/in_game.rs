// SPDX-License-Identifier: BSL-1.0
//! The mod's own assemblies, which run inside the game.

use crate::dotnet::DotNetError;
use crate::dotnet::definitions::Definitions;
use crate::dotnet::method_body::{MethodBody, Operand};
use crate::dotnet::module::Module;
use crate::dotnet::opcode::OpCode;
use crate::dotnet::tables::Token;

const ASSEMBLY: &[u8] = include_bytes!("../assets/TinyUIFixForTS3.dll");

/// Lets the game's core assemblies reach the main assembly. It is used as it is.
pub const CORE_BRIDGE: &[u8] = include_bytes!("../assets/TinyUIFixForTS3CoreBridge.dll");

const GET_UI_SCALE: &str = "System.Single TinyUIFixForTS3.UIScaling::GetUIScale()";
const GET_CURSOR_SCALE: &str = "System.Single TinyUIFixForTS3.UIScaling::GetCursorScale()";
const MISMATCH_CHECKS: [&str; 2] = [
	"System.Void TinyUIFixForTS3.PatchingState::DetectAndShowRuntimeModMismatchFromMainMenu()",
	"System.Void TinyUIFixForTS3.PatchingState::ShowRuntimeModMismatch(System.Object)",
];

/// What the player chose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
	pub ui_scale: f32,
	pub cursor_scale: f32,
	/// Whether to warn in the game when the installed mods are not those which were patched.
	pub checks_for_mismatched_mods: bool,
}

fn find(module: &Module, name: &str) -> Result<Token, DotNetError> {
	Definitions::new(&module.metadata)?
		.find_method(name)?
		.ok_or(DotNetError::Invalid("the mod's assembly lacks a method"))
}

fn set_constant(module: &mut Module, method: &str, value: f32) -> Result<(), DotNetError> {
	let method = find(module, method)?;
	let mut body = module
		.method_body(method)?
		.ok_or(DotNetError::Invalid("a method has no code"))?;
	for instruction in &mut body.instructions {
		if instruction.opcode == OpCode::LDC_R4 {
			instruction.operand = Operand::F32(value);
		}
	}
	module.set_method_body(method, body);
	Ok(())
}

/// Makes the main assembly for the given settings.
///
/// # Errors
/// Only fails if the assembly this was built with is not the expected one.
pub fn assembly_for(settings: Settings) -> Result<Vec<u8>, DotNetError> {
	let mut module = Module::read(ASSEMBLY.to_vec())?;
	set_constant(&mut module, GET_UI_SCALE, settings.ui_scale)?;
	set_constant(&mut module, GET_CURSOR_SCALE, settings.cursor_scale)?;
	if !settings.checks_for_mismatched_mods {
		for name in MISMATCH_CHECKS {
			let method = find(&module, name)?;
			let mut body = MethodBody::new(0);
			let ret = body.instruction(OpCode::RET, Operand::None);
			body.instructions.push(ret);
			module.set_method_body(method, body);
		}
	}
	module.write()
}

#[cfg(test)]
mod tests {
	use super::*;

	fn made_with(checks_for_mismatched_mods: bool) -> Module {
		let settings = Settings {
			ui_scale: 1.75,
			cursor_scale: 2.5,
			checks_for_mismatched_mods,
		};
		Module::read(assembly_for(settings).unwrap()).unwrap()
	}

	fn body(module: &Module, name: &str) -> MethodBody {
		module
			.method_body(find(module, name).unwrap())
			.unwrap()
			.unwrap()
	}

	#[test]
	fn the_scales_are_those_which_were_chosen() {
		let module = made_with(true);
		for (method, scale) in [(GET_UI_SCALE, 1.75), (GET_CURSOR_SCALE, 2.5)] {
			let constants = body(&module, method)
				.instructions
				.into_iter()
				.filter(|instruction| instruction.opcode == OpCode::LDC_R4)
				.map(|instruction| instruction.operand)
				.collect::<Vec<_>>();

			assert_eq!(constants, [Operand::F32(scale)]);
		}
	}

	#[test]
	fn the_check_for_mismatched_mods_can_be_disabled() {
		for name in MISMATCH_CHECKS {
			assert!(body(&made_with(true), name).instructions.len() > 1);

			let disabled = body(&made_with(false), name);
			assert_eq!(disabled.instructions.len(), 1);
			assert_eq!(disabled.instructions[0].opcode, OpCode::RET);
		}
	}

	#[test]
	fn the_core_bridge_is_an_assembly() {
		Module::read(CORE_BRIDGE.to_vec()).unwrap();
	}
}
