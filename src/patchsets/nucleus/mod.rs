// SPDX-License-Identifier: BSL-1.0
//! The patches which everything else depends on: the mod's own resources, and its hooks in the UI.

mod events;
mod fingerprints;
mod hooks;
mod win_procs;

pub use fingerprints::FingerprintedMod;

use thiserror::Error;

use crate::dotnet::DotNetError;
use crate::dotnet::assemblies::Assemblies;
use crate::in_game::{CORE_BRIDGE, SLIDER_TRIGGERS_FILE, Settings, assembly_for};
use crate::layout::{LayoutError, LocatedWinProc, scale_layout};
use crate::resource_key::ResourceKey;
use crate::resource_keys::{
	HORIZONTAL_SCROLLBAR, HORIZONTAL_SLIDER, MOD_FINGERPRINTS, OWN_ASSEMBLY, OWN_CORE_BRIDGE,
	OWN_TUNING, SLIDER_TRIGGERS, UI, VERTICAL_SCROLLBAR, VERTICAL_SLIDER,
};
use crate::script_resource::{ScriptMetadata, ScriptResource, ScriptResourceError};
use crate::xml::{Document, XmlError};

const NAMESPACE: &str = "Sims3.UI";

const TUNING: &[u8] = include_bytes!("../../../TinyUIFixForTS3/Patch/TinyUIFixForTS3.xml");
/// The layouts of the scrollbars and sliders which take the place of the game's own.
const LAYOUTS: [(ResourceKey, &[u8]); 4] = [
	(
		VERTICAL_SCROLLBAR,
		include_bytes!("../../../TinyUIFixForTS3/Patch/ScaledVerticalScrollbarMimic.xml"),
	),
	(
		HORIZONTAL_SCROLLBAR,
		include_bytes!("../../../TinyUIFixForTS3/Patch/ScaledHorizontalScrollbarMimic.xml"),
	),
	(
		VERTICAL_SLIDER,
		include_bytes!("../../../TinyUIFixForTS3/Patch/ScaledVerticalSliderMimic.xml"),
	),
	(
		HORIZONTAL_SLIDER,
		include_bytes!("../../../TinyUIFixForTS3/Patch/ScaledHorizontalSliderMimic.xml"),
	),
];

/// Why the mod's own resources could not be made.
#[derive(Debug, Error)]
pub enum NucleusError {
	#[error("the mod's own assembly could not be prepared")]
	Assembly(#[from] DotNetError),
	#[error("the mod's own assembly could not be stored")]
	Script(#[from] ScriptResourceError),
	#[error("a layout of the mod could not be read")]
	Xml(#[from] XmlError),
	#[error("a layout of the mod could not be scaled")]
	Layout(#[from] LayoutError),
	#[error("there are too many mods to keep track of")]
	TooManyMods,
}

/// Makes the resources which the mod adds to the game.
///
/// The metadata should be that of one of the game's own assemblies.
///
/// # Errors
/// Fails if there are more mods than can be kept track of.
pub fn own_resources(
	settings: Settings,
	metadata: &ScriptMetadata,
	mods: &[FingerprintedMod],
) -> Result<Vec<(ResourceKey, Vec<u8>)>, NucleusError> {
	let script = |assembly| {
		ScriptResource {
			metadata: metadata.clone(),
			assembly,
		}
		.to_bytes()
	};
	let mut resources = vec![
		(OWN_ASSEMBLY, script(assembly_for(settings)?)?),
		(OWN_CORE_BRIDGE, script(CORE_BRIDGE.to_vec())?),
		(OWN_TUNING, TUNING.to_vec()),
	];
	for (key, layout) in LAYOUTS {
		let mut layout = Document::parse(layout)?;
		scale_layout(&mut layout, settings.ui_scale)?;
		resources.push((key, layout.to_xml().into_bytes()));
	}
	let mut own_keys: Vec<_> = resources.iter().map(|(key, _)| *key).collect();
	own_keys.push(MOD_FINGERPRINTS);
	let fingerprints = fingerprints::serialise(&own_keys, mods).ok_or(NucleusError::TooManyMods)?;
	resources.push((MOD_FINGERPRINTS, fingerprints));
	if settings.enhances_sliders {
		resources.push((SLIDER_TRIGGERS, SLIDER_TRIGGERS_FILE.to_vec()));
	}
	Ok(resources)
}

/// Adds the mod's hooks to the game's UI, and returns warnings about what could not be done.
///
/// The win-procs are those of every layout, in the order in which the layouts are loaded.
///
/// # Errors
/// Fails if the UI's assembly is missing, malformed or not the game's.
pub fn patch_assemblies(
	assemblies: &mut Assemblies,
	win_procs: impl IntoIterator<Item = LocatedWinProc>,
) -> Result<Vec<String>, DotNetError> {
	let ui = assemblies
		.module_mut(UI)
		.ok_or(DotNetError::Invalid("an assembly to patch is missing"))?;
	let mut warnings = events::add(ui)?;
	warnings.extend(hooks::add(ui)?);
	warnings.extend(win_procs::add(ui, win_procs)?);
	Ok(warnings)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::definitions::Definitions;
	use crate::dotnet::method_body::{Instruction, Operand};
	use crate::dotnet::module::Module;
	use crate::dotnet::names::Context;
	use crate::dotnet::opcode::OpCode;
	use crate::dotnet::tables::{TableId, Token};
	use crate::layout::LayoutWinProc;

	const EVENTS: &str = "Sims3.UI.TinyUIFixForTS3UIEventRegistrationEvents";
	const HOOKS: &str = "Sims3.UI.TinyUIFixForTS3Hooks";
	const INITIALISATION: &str = "Sims3.UI.TinyUIFixForTS3Initialisation";
	const SETTINGS: Settings = Settings {
		ui_scale: 2.0,
		cursor_scale: 1.0,
		checks_for_mismatched_mods: true,
		enhances_sliders: false,
	};

	#[test]
	fn makes_every_own_resource() {
		let metadata = ScriptMetadata {
			version: 2,
			game_version: "0.0.0.32".to_owned(),
			unknown2: 5,
		};

		let resources = own_resources(SETTINGS, &metadata, &[]).unwrap();

		let keys: Vec<_> = resources.iter().map(|(key, _)| *key).collect();
		assert_eq!(
			keys,
			[
				OWN_ASSEMBLY,
				OWN_CORE_BRIDGE,
				OWN_TUNING,
				VERTICAL_SCROLLBAR,
				HORIZONTAL_SCROLLBAR,
				VERTICAL_SLIDER,
				HORIZONTAL_SLIDER,
				MOD_FINGERPRINTS,
			]
		);
		for (_, script) in &resources[..2] {
			let script = ScriptResource::parse(script).unwrap();
			assert_eq!(script.metadata, metadata);
			assert!(Module::read(script.assembly).is_ok());
		}
		for ((_, original), (_, scaled)) in LAYOUTS.iter().zip(&resources[3..7]) {
			let original = Document::parse(original).unwrap();
			assert_ne!(Document::parse(scaled).unwrap().to_xml(), original.to_xml());
		}
	}

	#[test]
	fn the_keys_for_sliders_are_only_added_with_the_enhancements() {
		for enhances_sliders in [false, true] {
			let settings = Settings {
				enhances_sliders,
				..SETTINGS
			};

			let resources = own_resources(settings, &ScriptMetadata::default(), &[]).unwrap();

			let triggers = resources.iter().find(|(key, _)| *key == SLIDER_TRIGGERS);
			assert_eq!(triggers.is_some(), enhances_sliders);
		}
	}

	fn patched(win_procs: Vec<LocatedWinProc>) -> (Module, Vec<String>) {
		let interface = include_bytes!("../../../tests/fixtures/Interface.dll").to_vec();
		let mut assemblies = Assemblies::default();
		assemblies.insert(UI, Module::read(interface).unwrap());
		let warnings = patch_assemblies(&mut assemblies, win_procs).unwrap();
		let patched = assemblies.module(UI).unwrap().write().unwrap();
		(Module::read(patched).unwrap(), warnings)
	}

	/// The code of a method, where members are given by name only.
	fn code_of(module: &Module, method: &str) -> Vec<String> {
		let definitions = Definitions::new(&module.metadata).unwrap();
		let method = definitions.require_method(method).unwrap();
		let body = module.method_body(method).unwrap().unwrap();
		let describe = |operand: &Operand| match operand {
			Operand::Token(token) => {
				let name = definitions.names().member_name(*token, Context::default());
				let name = name.unwrap_or_default();
				name.rsplit("::").next().unwrap().to_owned()
			}
			Operand::None => String::new(),
			Operand::Branch(target) => {
				let mut instructions = body.instructions.iter();
				let target = instructions.position(|other| other.label == *target);
				format!("to {}", target.unwrap())
			}
			other => format!("{other:?}"),
		};
		body.instructions
			.iter()
			.map(|instruction| {
				let name = instruction.opcode.info().name;
				format!("{name} {}", describe(&instruction.operand))
					.trim_end()
					.to_owned()
			})
			.collect()
	}

	fn position_of(code: &[String], instruction: &str) -> usize {
		code.iter().position(|other| other == instruction).unwrap()
	}

	#[test]
	fn everything_added_has_a_consistent_stack() {
		let (module, warnings) = patched(Vec::new());

		assert_eq!(warnings, [""; 0]);
		for row in 1..=module.metadata.tables.table(TableId::METHOD_DEF).len() as u32 {
			let method = Token::new(TableId::METHOD_DEF, row);
			if let Some(body) = module.method_body(method).unwrap() {
				assert!(body.required_stack(&module.metadata).unwrap() <= body.max_stack);
			}
		}
	}

	#[test]
	fn changes_of_events_are_reported_right_after_they_are_made() {
		let (module, _) = patched(Vec::new());

		for (method, callee, event_type, change, count) in [
			(
				"RegisterEvent(Sims3.UI.WindowBase,System.UInt32,Sims3.UI.UIEventHandler`1<ArgsType>)",
				"callvirt RegisterEvent(System.UInt32,System.UInt32)",
				"ldarg.1",
				"ldc.i4.0",
				2,
			),
			(
				"DeRegisterEvent(Sims3.UI.WindowBase,System.UInt32,Sims3.UI.UIEventHandler`1<ArgsType>)",
				"callvirt Remove(!0)",
				"ldarg.1",
				"ldc.i4.1",
				1,
			),
			(
				"DeRegisterAllEvents(Sims3.UI.WindowBase)",
				"callvirt Remove(!0)",
				"ldc.i4.0",
				"ldc.i4.2",
				1,
			),
		] {
			let code = code_of(
				&module,
				&format!("System.Void Sims3.UI.UIManager::{method}"),
			);
			let report = [
				callee,
				"ldarg.0",
				"callvirt get_WinHandle()",
				event_type,
				change,
				"call TriggerEventRegistrationChangeEventHandlers(System.UInt32,System.UInt32,System.UInt32)",
			];
			let reports = code.windows(report.len()).filter(|code| *code == report);
			assert_eq!(reports.count(), count, "{method}: {code:#?}");
		}
	}

	#[test]
	fn a_broken_listener_does_not_affect_the_others() {
		let (module, _) = patched(Vec::new());
		let definitions = Definitions::new(&module.metadata).unwrap();
		let trigger = definitions
			.require_method(&format!(
				"System.Void {EVENTS}::TriggerEventRegistrationChangeEventHandlers(System.UInt32,System.UInt32,System.UInt32)"
			))
			.unwrap();

		let body = module.method_body(trigger).unwrap().unwrap();

		assert_eq!(body.exception_handlers.len(), 1);
		assert!(body.init_locals);
	}

	#[test]
	fn a_retrieved_window_is_given_to_the_hook() {
		let (module, _) = patched(Vec::new());

		let code = code_of(
			&module,
			"Sims3.UI.WindowBase Sims3.UI.UIManager::RetrieveWindowInstance(System.UInt32,System.Type)",
		);

		let call = code
			.iter()
			.position(|line| line.contains("add_Detach"))
			.unwrap();
		assert_eq!(
			code[call + 1..call + 4],
			[
				"ldsfld reactToRetrievedWindowInstanceAddedToCache",
				"ldloc.1",
				"callvirt Invoke(Sims3.UI.WindowBase)",
			]
		);
		let kept = position_of(&code, "dup");
		assert_eq!(code[kept - 1..=kept + 1], ["ldloc.0", "dup", "stloc.1"]);
		assert!(kept < call);
	}

	#[test]
	fn warns_when_it_is_unclear_which_window_is_retrieved() {
		let interface = include_bytes!("../../../tests/fixtures/Interface.dll").to_vec();
		let mut module = Module::read(interface).unwrap();
		let method = Definitions::new(&module.metadata)
			.unwrap()
			.require_method(
				"Sims3.UI.WindowBase Sims3.UI.UIManager::RetrieveWindowInstance(System.UInt32,System.Type)",
			)
			.unwrap();
		module
			.edit_method(method, |_, body| {
				let is_handler = |instruction: &Instruction| instruction.opcode == OpCode::NEWOBJ;
				let call = body.instructions.iter().rposition(is_handler).unwrap() + 1;
				let target = Operand::Branch(body.instructions[call].label);
				body.insert(call, [(OpCode::BR, target)]);
				Ok(())
			})
			.unwrap();
		let mut assemblies = Assemblies::default();
		assemblies.insert(UI, module);

		let warnings = patch_assemblies(&mut assemblies, []).unwrap();

		assert_eq!(warnings.len(), 1);
		assert!(warnings[0].contains("will not be scaled"), "{warnings:?}");
	}

	#[test]
	fn every_way_out_of_the_main_menus_initialisation_calls_the_hook() {
		let (module, _) = patched(Vec::new());

		let code = code_of(&module, "System.Void Sims3.UI.GameEntry.MainMenu::Init()");

		let hook = "ldsfld reactToInitialisationOfMainMenu";
		let returns = code.iter().filter(|line| *line == "ret").count();
		let hooked = code
			.windows(3)
			.filter(|code| *code == [hook, "callvirt Invoke()", "ret"]);
		assert_eq!(hooked.count(), returns);
		let leave = code.iter().find(|line| line.starts_with("leave")).unwrap();
		let target: usize = leave.rsplit(' ').next().unwrap().parse().unwrap();
		assert_eq!(code[target], hook);
	}

	#[test]
	fn the_fields_of_hooks_start_with_functions_which_do_nothing() {
		let (module, _) = patched(Vec::new());

		assert_eq!(
			code_of(&module, &format!("System.Void {HOOKS}::.cctor()")),
			[
				"ldnull",
				"ldftn StubForWindowTakingHook(Sims3.UI.WindowBase)",
				"newobj .ctor(System.Object,System.IntPtr)",
				"stsfld reactToRetrievedWindowInstanceAddedToCache",
				"ldnull",
				"ldftn StubForHookWithoutParameters()",
				"newobj .ctor(System.Object,System.IntPtr)",
				"stsfld reactToInitialisationOfMainMenu",
				"ret",
			]
		);
	}

	#[test]
	fn win_procs_are_registered_from_the_inside_out() {
		let simple = |anchor, control_ids: &[u32]| LocatedWinProc {
			win_proc: LayoutWinProc::Simple { anchor },
			control_ids: control_ids.to_vec(),
		};
		let hud = LocatedWinProc {
			win_proc: LayoutWinProc::Hud {
				anchor: 7,
				dimensions: [1.5, 2.5],
			},
			control_ids: vec![1, 0xFFFF_FFFF],
		};

		let (module, warnings) = patched(vec![simple(5, &[1, u32::MAX]), hud, simple(9, &[3])]);

		assert_eq!(warnings.len(), 1);
		assert!(
			warnings[0].contains("0x00000001, 0xffffffff"),
			"{warnings:?}"
		);
		let register =
			"callvirt Invoke(System.Object&,System.UInt32,System.Byte,System.Single,System.Single)";
		let field = "ldsfld registerLayoutWinProcByControlIDChain";
		assert_eq!(
			code_of(
				&module,
				&format!("System.Void {INITIALISATION}::RegisterLayoutWinProcs()")
			),
			[
				"ldc.r4 F32(inf)",
				"stloc.1",
				"ldnull",
				"stloc.0",
				field,
				"ldloca.s Variable(0)",
				"ldc.i4.m1",
				"ldc.i4.0",
				"ldloc.1",
				"ldloc.1",
				register,
				field,
				"ldloca.s Variable(0)",
				"ldc.i4.1",
				"ldc.i4.7",
				"ldc.r4 F32(1.5)",
				"ldc.r4 F32(2.5)",
				register,
				"ldnull",
				"stloc.0",
				field,
				"ldloca.s Variable(0)",
				"ldc.i4.3",
				"ldc.i4.s I8(9)",
				"ldloc.1",
				"ldloc.1",
				register,
				"ret",
			]
		);
	}

	#[test]
	fn needs_the_ui() {
		assert!(patch_assemblies(&mut Assemblies::default(), []).is_err());
	}
}
