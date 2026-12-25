// SPDX-License-Identifier: BSL-1.0
//! Tells the mod how layouts position their scrollbars and sliders, as the game itself does not say.

use std::collections::BTreeMap;

use super::NAMESPACE;
use super::hooks::define_stubs;
use crate::dotnet::DotNetError;
use crate::dotnet::building::{
	BYTE, FIELD_PUBLIC_STATIC, METHOD_PUBLIC_STATIC, OBJECT, SINGLE, STATIC_CLASS,
	STATIC_CONSTRUCTOR, UINT32, VOID, about, of_variable, plain,
};
use crate::dotnet::metadata::Metadata;
use crate::dotnet::method_body::{MethodBody, Operand};
use crate::dotnet::module::Module;
use crate::dotnet::opcode::OpCode;
use crate::dotnet::signature::TypeSignature;
use crate::dotnet::tables::Token;
use crate::layout::{LayoutWinProc, LocatedWinProc};

const TYPE_NAME: &str = "TinyUIFixForTS3Initialisation";
const REGISTER: &str = "registerLayoutWinProcByControlIDChain";

/// The positioning of each control, by the control IDs which lead to it.
type WinProcs = BTreeMap<Vec<u32>, LayoutWinProc>;

/// The game can only tell controls apart by their control IDs, so the last one wins if there are more.
fn by_control_ids(win_procs: impl IntoIterator<Item = LocatedWinProc>) -> (WinProcs, Vec<String>) {
	let mut unique = WinProcs::new();
	let mut warnings = Vec::new();
	for located in win_procs {
		if located.control_ids.is_empty() {
			continue;
		}
		let previous = unique.insert(located.control_ids.clone(), located.win_proc);
		if previous.is_some_and(|previous| previous != located.win_proc) {
			let ids: Vec<_> = located
				.control_ids
				.iter()
				.map(|id| format!("0x{id:08x}"))
				.collect();
			warnings.push(format!(
				"more than one scrollbar or slider has the control IDs {}, so some may be incorrectly positioned",
				ids.join(", ")
			));
		}
	}
	(unique, warnings)
}

/// Adds the type which registers the positioning of every scrollbar and slider.
pub(super) fn add(
	ui: &mut Module,
	win_procs: impl IntoIterator<Item = LocatedWinProc>,
) -> Result<Vec<String>, DotNetError> {
	let (win_procs, warnings) = by_control_ids(win_procs);
	let metadata = &mut ui.metadata;
	let core_library = metadata.core_library()?;
	let object = metadata.reference_type(core_library, "System", "Object")?;
	let parameters = [
		(TypeSignature::ByReference(Box::new(OBJECT)), "node"),
		(UINT32, "controlID"),
		(BYTE, "anchor"),
		(SINGLE, "dimensionX"),
		(SINGLE, "dimensionY"),
	];

	let class = metadata.add_type(STATIC_CLASS, NAMESPACE, TYPE_NAME, object)?;
	let field = metadata.add_field(
		FIELD_PUBLIC_STATIC,
		REGISTER,
		&TypeSignature::Class(metadata.future_type(0)),
	)?;
	let initialiser = metadata.add_method(STATIC_CONSTRUCTOR, ".cctor", VOID, &[])?;
	let stub = metadata.add_method(
		METHOD_PUBLIC_STATIC,
		"StubForRegisterLayoutWinProcByControlIDChain",
		VOID,
		&parameters,
	)?;
	let register_all =
		metadata.add_method(METHOD_PUBLIC_STATIC, "RegisterLayoutWinProcs", VOID, &[])?;
	let delegate = metadata.add_delegate(class, REGISTER, &VOID, &parameters)?;

	define_stubs(ui, initialiser, &[(stub, field, delegate)])?;
	ui.define_method(register_all, |metadata, body| {
		if !win_procs.is_empty() {
			write_registrations(metadata, body, &win_procs, field, delegate.invoke)?;
		}
		body.append([plain(OpCode::RET)]);
		Ok(())
	})?;
	Ok(warnings)
}

/// Registers controls from the innermost outwards, as that is how the mod looks them up.
fn write_registrations(
	metadata: &mut Metadata,
	body: &mut MethodBody,
	win_procs: &WinProcs,
	field: Token,
	invoke: Token,
) -> Result<(), DotNetError> {
	let node = body.add_local(metadata, OBJECT)?;
	let infinity = body.add_local(metadata, SINGLE)?;
	let float = |value| (OpCode::LDC_R4, Operand::F32(value));
	let integer = |value: u32| (OpCode::LDC_I4, Operand::I32(value.cast_signed()));
	let no_dimensions = [
		of_variable(OpCode::LDLOC, infinity),
		of_variable(OpCode::LDLOC, infinity),
	];
	body.append([float(f32::INFINITY), of_variable(OpCode::STLOC, infinity)]);
	for (control_ids, win_proc) in win_procs {
		body.append([plain(OpCode::LDNULL), of_variable(OpCode::STLOC, node)]);
		for (position, &control_id) in control_ids.iter().enumerate().rev() {
			let (anchor, dimensions) = match *win_proc {
				_ if position > 0 => (0, no_dimensions.clone()),
				LayoutWinProc::Simple { anchor } => (anchor, no_dimensions.clone()),
				LayoutWinProc::Hud {
					anchor,
					dimensions: [x, y],
				} => (anchor, [float(x), float(y)]),
			};
			body.append([
				about(OpCode::LDSFLD, field),
				of_variable(OpCode::LDLOCA, node),
				integer(control_id),
				integer(anchor.into()),
			]);
			body.append(dimensions);
			body.append([about(OpCode::CALLVIRT, invoke)]);
		}
	}
	Ok(())
}
