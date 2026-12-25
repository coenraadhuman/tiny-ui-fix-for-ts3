// SPDX-License-Identifier: BSL-1.0
//! Functions which the mod can replace, and which the game's UI calls at certain moments.

use super::NAMESPACE;
use crate::dotnet::DotNetError;
use crate::dotnet::building::{
	Delegate, FIELD_PUBLIC_STATIC, METHOD_PUBLIC_STATIC, STATIC_CLASS, STATIC_CONSTRUCTOR, VOID,
	about, of_variable, plain,
};
use crate::dotnet::definitions::Definitions;
use crate::dotnet::metadata::Metadata;
use crate::dotnet::method_body::{MethodBody, Operand};
use crate::dotnet::module::Module;
use crate::dotnet::opcode::{Flow, OpCode};
use crate::dotnet::signature::TypeSignature;
use crate::dotnet::stack::depth_change;
use crate::dotnet::tables::Token;

const TYPE_NAME: &str = "TinyUIFixForTS3Hooks";
const WINDOW_BASE: &str = "Sims3.UI.WindowBase";
const RETRIEVE_WINDOW: &str =
	"Sims3.UI.WindowBase Sims3.UI.UIManager::RetrieveWindowInstance(System.UInt32,System.Type)";
const ADD_DETACH: &str =
	"System.Void Sims3.UI.WindowBase::add_Detach(Sims3.UI.UIEventHandler`1<Sims3.UI.UIEventArgs>)";
const INITIALISE_MAIN_MENU: &str = "System.Void Sims3.UI.GameEntry.MainMenu::Init()";

/// A static field with a function, which can be called.
#[derive(Clone, Copy)]
struct Hook {
	field: Token,
	delegate: Delegate,
}

/// Adds the hooks, and makes the game call them.
pub(super) fn add(ui: &mut Module) -> Result<Vec<String>, DotNetError> {
	let definitions = Definitions::new(&ui.metadata)?;
	let window = definitions
		.find_type(WINDOW_BASE)
		.ok_or(DotNetError::Invalid("a type to patch is missing"))?;
	let retrieve_window = definitions.require_method(RETRIEVE_WINDOW)?;
	let add_detach = definitions.require_method(ADD_DETACH)?;
	let initialise_main_menu = definitions.require_method(INITIALISE_MAIN_MENU)?;

	let [window_hook, main_menu_hook] = add_hooks(ui, window)?;
	let reports_windows = ui.edit_method(retrieve_window, |metadata, body| {
		report_new_windows(metadata, body, add_detach, window, window_hook)
	})?;
	ui.edit_method(initialise_main_menu, |_, body| {
		report_return(body, main_menu_hook);
		Ok(())
	})?;
	Ok(if reports_windows {
		Vec::new()
	} else {
		vec![format!(
			"could not find the windows in {RETRIEVE_WINDOW}, so scrollbars and sliders will not be scaled"
		)]
	})
}

fn add_hooks(ui: &mut Module, window: Token) -> Result<[Hook; 2], DotNetError> {
	let metadata = &mut ui.metadata;
	let core_library = metadata.core_library()?;
	let object = metadata.reference_type(core_library, "System", "Object")?;
	let window = [(TypeSignature::Class(window), "window")];

	let class = metadata.add_type(STATIC_CLASS, NAMESPACE, TYPE_NAME, object)?;
	let window_type = TypeSignature::Class(metadata.future_type(0));
	let main_menu_type = TypeSignature::Class(metadata.future_type(1));
	let mut field = |name, class| metadata.add_field(FIELD_PUBLIC_STATIC, name, class);
	let window_field = field("reactToRetrievedWindowInstanceAddedToCache", &window_type)?;
	let main_menu_field = field("reactToInitialisationOfMainMenu", &main_menu_type)?;
	let mut stub =
		|name, parameters| metadata.add_method(METHOD_PUBLIC_STATIC, name, VOID, parameters);
	let window_stub = stub("StubForWindowTakingHook", &window)?;
	let main_menu_stub = stub("StubForHookWithoutParameters", &[])?;
	let initialiser = metadata.add_method(STATIC_CONSTRUCTOR, ".cctor", VOID, &[])?;
	let mut delegate = |name, parameters| metadata.add_delegate(class, name, &VOID, parameters);
	let window_hook = Hook {
		field: window_field,
		delegate: delegate("ReactToRetrievedWindowInstanceAddedToCache", &window)?,
	};
	let main_menu_hook = Hook {
		field: main_menu_field,
		delegate: delegate("ReactToInitialisationOfMainMenu", &[])?,
	};

	define_stubs(
		ui,
		initialiser,
		&[
			(window_stub, window_hook.field, window_hook.delegate),
			(
				main_menu_stub,
				main_menu_hook.field,
				main_menu_hook.delegate,
			),
		],
	)?;
	Ok([window_hook, main_menu_hook])
}

/// Makes functions do nothing, and fields refer to them until the mod sets the fields.
pub(super) fn define_stubs(
	ui: &mut Module,
	initialiser: Token,
	stubs: &[(Token, Token, Delegate)],
) -> Result<(), DotNetError> {
	for (stub, ..) in stubs {
		ui.define_method(*stub, |_, body| {
			body.append([plain(OpCode::RET)]);
			Ok(())
		})?;
	}
	ui.define_method(initialiser, |_, body| {
		for (stub, field, delegate) in stubs {
			body.append([
				plain(OpCode::LDNULL),
				about(OpCode::LDFTN, *stub),
				about(OpCode::NEWOBJ, delegate.constructor),
				about(OpCode::STSFLD, *field),
			]);
		}
		body.append([plain(OpCode::RET)]);
		Ok(())
	})
}

/// Finds the instruction which loads the object that a method with one parameter is called on.
fn find_object_load(
	metadata: &Metadata,
	body: &MethodBody,
	call: usize,
) -> Result<Option<usize>, DotNetError> {
	let mut depth = 0;
	for position in (0..call).rev() {
		let instruction = &body.instructions[position];
		let is_branch = matches!(
			instruction.opcode.info().flow,
			Flow::Branch | Flow::ConditionalBranch
		);
		let change = depth_change(instruction, metadata)?.filter(|_| !is_branch);
		let Some(change) = change else {
			return Ok(None);
		};
		depth += change;
		if depth == 1 {
			return Ok(Some(position));
		}
	}
	Ok(None)
}

/// Calls a hook with each window which the game starts to wait for the end of.
///
/// Returns whether every such window could be found.
fn report_new_windows(
	metadata: &mut Metadata,
	body: &mut MethodBody,
	add_detach: Token,
	window: Token,
	hook: Hook,
) -> Result<bool, DotNetError> {
	let mut local = None;
	let mut position = 0;
	while position < body.instructions.len() {
		let instruction = &body.instructions[position];
		position += 1;
		if !matches!(instruction.opcode, OpCode::CALL | OpCode::CALLVIRT)
			|| instruction.operand != Operand::Token(add_detach)
		{
			continue;
		}
		let Some(load) = find_object_load(metadata, body, position - 1)? else {
			return Ok(false);
		};
		let local = match local {
			Some(local) => local,
			None => *local.insert(body.add_local(metadata, TypeSignature::Class(window))?),
		};
		position = body.insert(
			position,
			[
				about(OpCode::LDSFLD, hook.field),
				of_variable(OpCode::LDLOC, local),
				about(OpCode::CALLVIRT, hook.delegate.invoke),
			],
		);
		let keep_window = [plain(OpCode::DUP), of_variable(OpCode::STLOC, local)];
		position += keep_window.len();
		body.insert(load + 1, keep_window);
	}
	Ok(local.is_some())
}

/// Calls a hook without parameters wherever a method returns.
fn report_return(body: &mut MethodBody, hook: Hook) {
	let mut position = 0;
	while position < body.instructions.len() {
		let instruction = &mut body.instructions[position];
		position += 1;
		if instruction.opcode == OpCode::RET {
			// It keeps its label, so whatever led to the return leads to the hook.
			instruction.opcode = OpCode::LDSFLD;
			instruction.operand = Operand::Token(hook.field);
			position = body.insert(
				position,
				[
					about(OpCode::CALLVIRT, hook.delegate.invoke),
					plain(OpCode::RET),
				],
			);
		}
	}
}
