// SPDX-License-Identifier: BSL-1.0
//! Tells the mod which events the game's windows start and stop listening to.

use super::NAMESPACE;
use crate::dotnet::DotNetError;
use crate::dotnet::building::{
	BOOLEAN, FIELD_PUBLIC_STATIC, INT32, METHOD_PUBLIC_STATIC, STATIC_CLASS, STATIC_CONSTRUCTOR,
	UINT32, VOID, about, method_signature, of_variable, plain,
};
use crate::dotnet::definitions::Definitions;
use crate::dotnet::metadata::Metadata;
use crate::dotnet::method_body::{ExceptionHandler, HandlerKind, MethodBody, Operand};
use crate::dotnet::module::Module;
use crate::dotnet::opcode::{Flow, OpCode};
use crate::dotnet::references::Importer;
use crate::dotnet::signature::TypeSignature;
use crate::dotnet::stack::depth_change;
use crate::dotnet::tables::Token;
use crate::in_game::CORE_BRIDGE;

const TYPE_NAME: &str = "TinyUIFixForTS3UIEventRegistrationEvents";
const HANDLER: &str = "TinyUIFixForTS3CoreBridge.UIEventRegistrationChangeEventHandler";
const COLLECTIONS: &str = "System.Collections.Generic";
const UI_MANAGER: &str = "Sims3.UI.UIManager";
const GET_WIN_HANDLE: &str = "System.UInt32 Sims3.UI.WindowBase::get_WinHandle()";

/// How the listeners are told what happened.
#[derive(Clone, Copy)]
enum Change {
	Registered = 0,
	Deregistered = 1,
	DeregisteredAll = 2,
}

/// A method of the game which changes what a window listens to.
struct ChangeSite {
	method: &'static str,
	/// The change is made by calling a method of the object in this field.
	field: &'static str,
	callee: &'static str,
	parameters: i32,
	change: Change,
}

const SITES: [ChangeSite; 3] = [
	ChangeSite {
		method: "System.Void Sims3.UI.UIManager::DeRegisterAllEvents(Sims3.UI.WindowBase)",
		field: "mEventRegistry",
		callee: "Remove",
		parameters: 1,
		change: Change::DeregisteredAll,
	},
	ChangeSite {
		method: "System.Void Sims3.UI.UIManager::DeRegisterEvent(Sims3.UI.WindowBase,System.UInt32,Sims3.UI.UIEventHandler`1<ArgsType>)",
		field: "mEventRegistry",
		callee: "Remove",
		parameters: 1,
		change: Change::Deregistered,
	},
	ChangeSite {
		method: "System.Void Sims3.UI.UIManager::RegisterEvent(Sims3.UI.WindowBase,System.UInt32,Sims3.UI.UIEventHandler`1<ArgsType>)",
		field: "gUIMgr",
		callee: "RegisterEvent",
		parameters: 2,
		change: Change::Registered,
	},
];

/// Adds the type with the listeners, and makes the game tell them about changes.
pub(super) fn add(ui: &mut Module) -> Result<Vec<String>, DotNetError> {
	let trigger = add_listeners(ui)?;
	let mut warnings = Vec::new();
	for site in &SITES {
		if !report_changes(ui, site, trigger)? {
			warnings.push(format!(
				"could not find where {} changes what a window listens to, so some scrollbars and sliders may not work",
				site.method
			));
		}
	}
	Ok(warnings)
}

/// The members of a list of listeners, and of a dictionary of such lists by window.
struct Collections {
	list: TypeSignature,
	new_list: Token,
	list_count: Token,
	list_item: Token,
	list_contains: Token,
	list_add: Token,
	list_remove: Token,
	dictionary: TypeSignature,
	new_dictionary: Token,
	dictionary_try_get: Token,
	dictionary_set: Token,
	dictionary_remove: Token,
}

impl Collections {
	fn of(listener: Token, metadata: &mut Metadata) -> Result<Self, DotNetError> {
		let core_library = metadata.core_library()?;
		let mut generic = |name, arguments| {
			Ok::<_, DotNetError>(TypeSignature::GenericInstance {
				is_value_type: false,
				definition: metadata.reference_type(core_library, COLLECTIONS, name)?,
				arguments,
			})
		};
		let list = generic("List`1", vec![TypeSignature::Class(listener)])?;
		let dictionary = generic("Dictionary`2", vec![UINT32, list.clone()])?;
		let list_class = metadata.specify_type(&list)?;
		let dictionary_class = metadata.specify_type(&dictionary)?;

		let item = || TypeSignature::TypeParameter(0);
		let key = item;
		let value = || TypeSignature::TypeParameter(1);
		let mut member = |class, name, return_type, parameters| {
			let signature = method_signature(false, return_type, parameters)?;
			metadata.reference_member(class, name, &signature)
		};
		Ok(Self {
			new_list: member(list_class, ".ctor", VOID, vec![INT32])?,
			list_count: member(list_class, "get_Count", INT32, vec![])?,
			list_item: member(list_class, "get_Item", item(), vec![INT32])?,
			list_contains: member(list_class, "Contains", BOOLEAN, vec![item()])?,
			list_add: member(list_class, "Add", VOID, vec![item()])?,
			list_remove: member(list_class, "Remove", BOOLEAN, vec![item()])?,
			new_dictionary: member(dictionary_class, ".ctor", VOID, vec![])?,
			dictionary_try_get: member(
				dictionary_class,
				"TryGetValue",
				BOOLEAN,
				vec![key(), TypeSignature::ByReference(Box::new(value()))],
			)?,
			dictionary_set: member(dictionary_class, "set_Item", VOID, vec![key(), value()])?,
			dictionary_remove: member(dictionary_class, "Remove", BOOLEAN, vec![key()])?,
			list,
			dictionary,
		})
	}
}

/// Adds the type with the listeners, and returns the method which tells them about a change.
fn add_listeners(ui: &mut Module) -> Result<Token, DotNetError> {
	let bridge = Module::read(CORE_BRIDGE.to_vec())?.metadata;
	let importer = Importer::new(&bridge)?;
	let definitions = Definitions::new(&bridge)?;
	let listener = definitions
		.find_type(HANDLER)
		.ok_or(DotNetError::Invalid("the core bridge lacks a type"))?;
	let invoke = definitions.require_method(&format!(
		"System.Void {HANDLER}::Invoke(System.UInt32,System.UInt32,System.UInt32)"
	))?;

	let metadata = &mut ui.metadata;
	let listener = importer.import_type(metadata, listener)?;
	let invoke = importer.import_member(metadata, invoke)?;
	let collections = Collections::of(listener, metadata)?;
	let core_library = metadata.core_library()?;
	let object = metadata.reference_type(core_library, "System", "Object")?;
	let exception = metadata.reference_type(core_library, "System", "Exception")?;

	metadata.add_type(STATIC_CLASS, NAMESPACE, TYPE_NAME, object)?;
	let registry = metadata.add_field(
		FIELD_PUBLIC_STATIC,
		"eventRegistrationEventRegistry",
		&collections.dictionary,
	)?;
	let initialiser = metadata.add_method(STATIC_CONSTRUCTOR, ".cctor", VOID, &[])?;
	let trigger = metadata.add_method(
		METHOD_PUBLIC_STATIC,
		"TriggerEventRegistrationChangeEventHandlers",
		VOID,
		&[
			(UINT32, "window"),
			(UINT32, "eventType"),
			(UINT32, "change"),
		],
	)?;
	let parameters = [
		(UINT32, "window"),
		(TypeSignature::Class(listener), "handler"),
	];
	let register = metadata.add_method(
		METHOD_PUBLIC_STATIC,
		"RegisterEventRegistrationChangeEventHandler",
		VOID,
		&parameters,
	)?;
	let deregister = metadata.add_method(
		METHOD_PUBLIC_STATIC,
		"DeregisterEventRegistrationChangeEventHandler",
		VOID,
		&parameters,
	)?;

	ui.define_method(initialiser, |_, body| {
		body.append([
			about(OpCode::NEWOBJ, collections.new_dictionary),
			about(OpCode::STSFLD, registry),
			plain(OpCode::RET),
		]);
		Ok(())
	})?;
	ui.define_method(trigger, |metadata, body| {
		write_trigger(metadata, body, &collections, registry, invoke, exception)
	})?;
	ui.define_method(register, |metadata, body| {
		write_register(metadata, body, &collections, registry)
	})?;
	ui.define_method(deregister, |metadata, body| {
		write_deregister(metadata, body, &collections, registry)
	})?;
	Ok(trigger)
}

/// Calls every listener of a window, whatever goes wrong in the others.
///
/// ```csharp
/// if (!registry.TryGetValue(window, out var list)) {return;}
/// int index = 0, count = list.Count;
/// while (index < count)
/// {
///     try {list[index](window, eventType, change);} catch (Exception) {}
///     ++index;
/// }
/// ```
fn write_trigger(
	metadata: &mut Metadata,
	body: &mut MethodBody,
	collections: &Collections,
	registry: Token,
	invoke: Token,
	exception: Token,
) -> Result<(), DotNetError> {
	let list = body.add_local(metadata, collections.list.clone())?;
	let count = body.add_local(metadata, INT32)?;
	let index = body.add_local(metadata, INT32)?;

	let ret = body.instruction(OpCode::RET, Operand::None);
	let condition = body.instruction(OpCode::LDLOC, Operand::Variable(index));
	let try_start = body.instruction(OpCode::LDLOC, Operand::Variable(list));
	let handler_start = body.instruction(OpCode::POP, Operand::None);
	let handler_end = body.instruction(OpCode::LDLOC, Operand::Variable(index));
	let leave = (OpCode::LEAVE, Operand::Branch(handler_end.label));
	body.exception_handlers.push(ExceptionHandler {
		kind: HandlerKind::Catch(exception),
		try_start: try_start.label,
		try_end: Some(handler_start.label),
		handler_start: handler_start.label,
		handler_end: Some(handler_end.label),
	});

	body.append([
		about(OpCode::LDSFLD, registry),
		plain(OpCode::LDARG_0),
		of_variable(OpCode::LDLOCA, list),
		about(OpCode::CALLVIRT, collections.dictionary_try_get),
		(OpCode::BRFALSE, Operand::Branch(ret.label)),
		plain(OpCode::LDC_I4_0),
		of_variable(OpCode::STLOC, index),
		of_variable(OpCode::LDLOC, list),
		about(OpCode::CALLVIRT, collections.list_count),
		of_variable(OpCode::STLOC, count),
	]);
	let to_condition = (OpCode::BR, Operand::Branch(condition.label));
	body.instructions.push(condition);
	body.append([
		of_variable(OpCode::LDLOC, count),
		(OpCode::BGE, Operand::Branch(ret.label)),
	]);
	body.instructions.push(try_start);
	body.append([
		of_variable(OpCode::LDLOC, index),
		about(OpCode::CALLVIRT, collections.list_item),
		plain(OpCode::LDARG_0),
		plain(OpCode::LDARG_1),
		plain(OpCode::LDARG_2),
		about(OpCode::CALLVIRT, invoke),
		leave.clone(),
	]);
	body.instructions.push(handler_start);
	body.append([leave]);
	body.instructions.push(handler_end);
	body.append([
		plain(OpCode::LDC_I4_1),
		plain(OpCode::ADD),
		of_variable(OpCode::STLOC, index),
		to_condition,
	]);
	body.instructions.push(ret);
	Ok(())
}

/// Adds a listener to those of a window, unless it is one already.
fn write_register(
	metadata: &mut Metadata,
	body: &mut MethodBody,
	collections: &Collections,
	registry: Token,
) -> Result<(), DotNetError> {
	let list = body.add_local(metadata, collections.list.clone())?;
	let add_list = body.instruction(OpCode::LDSFLD, Operand::Token(registry));
	let ret = body.instruction(OpCode::RET, Operand::None);
	body.append([
		about(OpCode::LDSFLD, registry),
		plain(OpCode::LDARG_0),
		of_variable(OpCode::LDLOCA, list),
		about(OpCode::CALLVIRT, collections.dictionary_try_get),
		(OpCode::BRFALSE, Operand::Branch(add_list.label)),
		of_variable(OpCode::LDLOC, list),
		plain(OpCode::LDARG_1),
		about(OpCode::CALLVIRT, collections.list_contains),
		(OpCode::BRTRUE, Operand::Branch(ret.label)),
		of_variable(OpCode::LDLOC, list),
		plain(OpCode::LDARG_1),
		about(OpCode::CALLVIRT, collections.list_add),
	]);
	body.instructions.push(ret);
	body.instructions.push(add_list);
	body.append([
		plain(OpCode::LDARG_0),
		plain(OpCode::LDC_I4_1),
		about(OpCode::NEWOBJ, collections.new_list),
		of_variable(OpCode::STLOC, list),
		of_variable(OpCode::LDLOC, list),
		about(OpCode::CALLVIRT, collections.dictionary_set),
		of_variable(OpCode::LDLOC, list),
		plain(OpCode::LDARG_1),
		about(OpCode::CALLVIRT, collections.list_add),
		plain(OpCode::RET),
	]);
	Ok(())
}

/// Removes a listener from those of a window, and forgets the window if it was the last one.
fn write_deregister(
	metadata: &mut Metadata,
	body: &mut MethodBody,
	collections: &Collections,
	registry: Token,
) -> Result<(), DotNetError> {
	let list = body.add_local(metadata, collections.list.clone())?;
	let ret = body.instruction(OpCode::RET, Operand::None);
	body.append([
		about(OpCode::LDSFLD, registry),
		plain(OpCode::LDARG_0),
		of_variable(OpCode::LDLOCA, list),
		about(OpCode::CALLVIRT, collections.dictionary_try_get),
		(OpCode::BRFALSE, Operand::Branch(ret.label)),
		of_variable(OpCode::LDLOC, list),
		plain(OpCode::DUP),
		plain(OpCode::LDARG_1),
		about(OpCode::CALLVIRT, collections.list_remove),
		plain(OpCode::POP),
		about(OpCode::CALLVIRT, collections.list_count),
		plain(OpCode::LDC_I4_0),
		(OpCode::BNE_UN, Operand::Branch(ret.label)),
		about(OpCode::LDSFLD, registry),
		plain(OpCode::LDARG_0),
		about(OpCode::CALLVIRT, collections.dictionary_remove),
		plain(OpCode::POP),
	]);
	body.instructions.push(ret);
	Ok(())
}

/// Finds the next call which a site makes its change with, and returns the position after it.
fn find_change(
	metadata: &Metadata,
	body: &MethodBody,
	from: usize,
	field: Token,
	site: &ChangeSite,
) -> Result<Option<usize>, DotNetError> {
	// How many values are on top of that of the field, once it is loaded.
	let mut depth = None;
	for (position, instruction) in body.instructions.iter().enumerate().skip(from) {
		let Some(before) = depth else {
			if instruction.opcode == OpCode::LDSFLD && instruction.operand == Operand::Token(field)
			{
				depth = Some(0);
			}
			continue;
		};
		if before == site.parameters
			&& instruction.opcode.info().flow == Flow::Call
			&& let Operand::Token(callee) = instruction.operand
			&& instruction.opcode != OpCode::CALLI
			&& metadata.method_name(callee)? == site.callee
		{
			return Ok(Some(position + 1));
		}
		depth = depth_change(instruction, metadata)?
			.map(|change| before + change)
			.filter(|depth| *depth >= 0);
	}
	Ok(None)
}

/// Returns whether there was any place to report changes from.
fn report_changes(ui: &mut Module, site: &ChangeSite, trigger: Token) -> Result<bool, DotNetError> {
	let definitions = Definitions::new(&ui.metadata)?;
	let method = definitions.require_method(site.method)?;
	let field = definitions.require_field(UI_MANAGER, site.field)?;
	let get_win_handle = definitions.require_method(GET_WIN_HANDLE)?;
	let event_type = match site.change {
		Change::DeregisteredAll => OpCode::LDC_I4_0,
		Change::Registered | Change::Deregistered => OpCode::LDARG_1,
	};
	ui.edit_method(method, |metadata, body| {
		let mut position = 0;
		while let Some(after) = find_change(metadata, body, position, field, site)? {
			position = body.insert(
				after,
				[
					plain(OpCode::LDARG_0),
					about(OpCode::CALLVIRT, get_win_handle),
					plain(event_type),
					(OpCode::LDC_I4, Operand::I32(site.change as i32)),
					about(OpCode::CALL, trigger),
				],
			);
		}
		Ok(position > 0)
	})
}
