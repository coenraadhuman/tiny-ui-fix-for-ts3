// SPDX-License-Identifier: BSL-1.0
//! Turns on the extra ways to change the value of a slider, which the main assembly has the code for.

use crate::dotnet::DotNetError;
use crate::dotnet::building::{about, of_variable, plain};
use crate::dotnet::definitions::Definitions;
use crate::dotnet::metadata::Metadata;
use crate::dotnet::method_body::Operand;
use crate::dotnet::module::Module;
use crate::dotnet::opcode::OpCode;
use crate::dotnet::tables::{TableId, Token};

/// Tells the game which keys change the value of a slider.
pub const TRIGGERS: &[u8] =
	include_bytes!("../../TinyUIFixForTS3/Patch/SliderEnhancementTriggers.triggers");

/// The game's `Sims3.UI.MouseKeys::kMouseRight`.
const RIGHT_MOUSE_BUTTON: i32 = 1002;

const SLIDER: &str = "TinyUIFixForTS3.UI.ScaledSliderMimic";
/// Methods which have to call another one before they return.
const EVENTS: [(&str, &str); 4] = [
	("AttachEventsToThumb", "AttachEnhancedEventsToThumb"),
	("DetachEventsFromThumb", "DetachEnhancedEventsFromThumb"),
	(
		"AttachEventsToThumbContainer",
		"AttachEnhancedEventsToThumbContainer",
	),
	(
		"DetachEventsFromThumbContainer",
		"DetachEnhancedEventsFromThumbContainer",
	),
];
/// Methods which have to leave the right mouse button alone, or to another method.
const MOUSE_HANDLERS: [(&str, Option<&str>); 4] = [
	("HandleThumbMouseDown", None),
	("HandleThumbContainerMouseDown", None),
	("HandleThumbMouseUp", Some("HandleEnhancedThumbMouseUp")),
	(
		"HandleThumbContainerMouseUp",
		Some("HandleEnhancedThumbContainerMouseUp"),
	),
];

/// Turns on the enhancements in the main assembly.
pub fn enhance(module: &mut Module) -> Result<(), DotNetError> {
	let get_mouse_key = find_get_mouse_key(&module.metadata)?;
	for (name, enhanced) in EVENTS {
		let definitions = Definitions::new(&module.metadata)?;
		let method = definitions.require_method(&format!("System.Void {SLIDER}::{name}()"))?;
		let enhanced =
			definitions.require_method(&format!("System.Void {SLIDER}::{enhanced}()"))?;
		module.edit_method(method, |_, body| {
			let end = body
				.instructions
				.iter()
				.position(|instruction| instruction.opcode == OpCode::RET)
				.ok_or(DotNetError::Invalid("a method never returns"))?;
			body.insert(
				end,
				[
					of_variable(OpCode::LDARG, 0),
					about(OpCode::CALLVIRT, enhanced),
				],
			);
			Ok(())
		})?;
	}
	for (name, enhanced) in MOUSE_HANDLERS {
		let definitions = Definitions::new(&module.metadata)?;
		let method = definitions.require_method(&mouse_handler(name))?;
		let enhanced = enhanced
			.map(|name| definitions.require_method(&mouse_handler(name)))
			.transpose()?;
		module.edit_method(method, |_, body| {
			let start = body
				.instructions
				.first()
				.ok_or(DotNetError::Invalid("a method has no code"))?
				.label;
			let mut code = vec![
				of_variable(OpCode::LDARG, 2),
				about(OpCode::CALLVIRT, get_mouse_key),
				(OpCode::LDC_I4, Operand::I32(RIGHT_MOUSE_BUTTON)),
				(OpCode::BNE_UN, Operand::Branch(start)),
			];
			if let Some(enhanced) = enhanced {
				code.extend((0..=2).map(|number| of_variable(OpCode::LDARG, number)));
				code.push(about(OpCode::CALLVIRT, enhanced));
			}
			code.push(plain(OpCode::RET));
			body.insert(0, code);
			Ok(())
		})?;
	}
	Ok(())
}

/// Finds the reference to the game's method which tells which mouse button an event is about.
fn find_get_mouse_key(metadata: &Metadata) -> Result<Token, DotNetError> {
	let members = metadata.tables.table(TableId::MEMBER_REF).len() as u32;
	for row in 1..=members {
		let member = Token::new(TableId::MEMBER_REF, row);
		if metadata.method_name(member)? == "get_MouseKey" {
			return Ok(member);
		}
	}
	Err(DotNetError::Invalid("a method to call is missing"))
}

/// The full name of a method which handles an event of the mouse.
fn mouse_handler(name: &str) -> String {
	format!("System.Void {SLIDER}::{name}(Sims3.UI.WindowBase,Sims3.UI.UIMouseEventArgs)")
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::names::Context;
	use crate::in_game::ASSEMBLY;

	fn code_of(module: &Module, method: &str) -> Vec<String> {
		let definitions = Definitions::new(&module.metadata).unwrap();
		let method = definitions.require_method(method).unwrap();
		let mut body = module.method_body(method).unwrap().unwrap();
		body.simplify();
		assert!(body.required_stack(&module.metadata).unwrap() <= body.max_stack);
		let describe = |operand: &Operand| match operand {
			Operand::Token(token) => {
				let name = definitions.names().member_name(*token, Context::default());
				let name = name.unwrap_or_default();
				let name = name.rsplit("::").next().unwrap();
				format!(" {}", name.split('(').next().unwrap())
			}
			Operand::I32(value) => format!(" {value}"),
			Operand::Variable(number) => format!(" {number}"),
			_ => String::new(),
		};
		body.instructions
			.iter()
			.map(|instruction| {
				let name = instruction.opcode.info().name;
				format!("{name}{}", describe(&instruction.operand))
			})
			.collect()
	}

	/// The code of a method before and after turning on the enhancements.
	fn changes_of(method: &str) -> (Vec<String>, Vec<String>) {
		let mut module = Module::read(ASSEMBLY.to_vec()).unwrap();
		let before = code_of(&module, method);
		enhance(&mut module).unwrap();
		let written = Module::read(module.write().unwrap()).unwrap();
		(before, code_of(&written, method))
	}

	#[test]
	fn enhanced_events_are_attached_and_detached_along_with_the_others() {
		for (method, enhanced) in EVENTS {
			let (mut expected, after) = changes_of(&format!("System.Void {SLIDER}::{method}()"));

			let end = expected.len() - 1;
			assert_eq!(expected[end], "ret");
			expected.splice(
				end..end,
				["ldarg 0".to_owned(), format!("callvirt {enhanced}")],
			);
			assert_eq!(after, expected);
		}
	}

	#[test]
	fn the_right_mouse_button_does_not_move_the_slider() {
		for (method, enhanced) in MOUSE_HANDLERS {
			let (before, after) = changes_of(&mouse_handler(method));

			let mut expected = vec![
				"ldarg 2".to_owned(),
				"callvirt get_MouseKey".to_owned(),
				"ldc.i4 1002".to_owned(),
				"bne.un".to_owned(),
			];
			if let Some(enhanced) = enhanced {
				expected.extend(["ldarg 0", "ldarg 1", "ldarg 2"].map(str::to_owned));
				expected.push(format!("callvirt {enhanced}"));
			}
			expected.push("ret".to_owned());
			expected.extend(before);
			assert_eq!(after, expected);
		}
	}
}
