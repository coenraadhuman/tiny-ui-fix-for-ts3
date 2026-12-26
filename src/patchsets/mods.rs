// SPDX-License-Identifier: BSL-1.0
//! Makes the mods of other people compatible with a scaled UI, if they are installed.

use crate::dotnet::DotNetError;
use crate::dotnet::assemblies::Assemblies;
use crate::dotnet::definitions::Definitions;
use crate::dotnet::module::Module;
use crate::patching::scaling::{AssemblyPatches, Patch, Scale, ScaleKind, apply};
use crate::patchsets::scaling_of;
use crate::resource_key::ResourceKey;
use crate::resource_keys::UI;

const NRAAS_NAMESPACE: &str = "NRaas";
/// Every mod of NRaas has this type.
const NRAAS_TYPE: &str = "NRaas.VersionStamp";

const DISTANCE_X: Scale = of_ui("Sims3.UI.FamilyTreeDialog::X_DIST_BETWEEN_THUMBS");
const DISTANCE_Y: Scale = of_ui("Sims3.UI.FamilyTreeDialog::Y_DIST_BETWEEN_THUMBS");
const THUMB_WIDTH: Scale = of_ui("Sims3.UI.FamilyTreeThumb::kRegularArea.x");
const THUMB_HEIGHT: Scale = of_ui("Sims3.UI.FamilyTreeThumb::kRegularArea.y");

/// Code which is shared by the mods of NRaas, but which not all of them contain.
const NRAAS_COMMON: &[Patch] = &[
	Patch {
		method: "System.Void NRaas.CommonSpace.Dialogs.ObjectPickerDialogEx::.ctor(System.String,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>,System.Int32,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/RowInfo>)",
		scales: &[Scale::Float(200.0)],
		is_optional: true,
	},
	Patch {
		method: "System.Void NRaas.CommonSpace.Dialogs.ObjectPickerDialogEx::ResizeWindow(System.Boolean)",
		scales: &[Scale::Float(20.0), Scale::Float(50.0)],
		is_optional: true,
	},
];

const NRAAS_MASTER_CONTROLLER: &[Patch] = &[
	scaling_of(
		"System.Void NRaas.MasterControllerSpace.CAS.CAPUnicornEx::PopulateHornColors()",
		&[Scale::Float(21.0)],
	),
	scaling_of(
		"System.Void NRaas.MasterControllerSpace.CAS.CASHairEx::SetHairTypeCategory(Sims3.UI.CAS.CASHair,Sims3.UI.CAS.CASHair/HairType)",
		&[Scale::Float(395.0), Scale::Float(421.0)],
	),
	scaling_of(
		"System.Void NRaas.MasterControllerSpace.CAS.CASHairEx::HideUnusedIcons(Sims3.UI.CAS.CASHair)",
		&[
			Scale::Float(-2.0),
			Scale::Float(40.0),
			Scale::Float(42.0),
			Scale::Float(210.0),
		],
	),
	scaling_of(
		"System.Void NRaas.MasterControllerSpace.CAS.CASMakeupEx::SetCategory(Sims3.SimIFace.CAS.BodyTypes)",
		&[Scale::Float(570.0)],
	),
	scaling_of(
		"System.Void NRaas.MasterControllerSpace.Dialogs.FamilyTreeDialog::Layout(System.Int32,System.Int32)",
		&[
			Scale::Float(1.0),
			Scale::Float(10.0),
			DISTANCE_X,
			THUMB_WIDTH,
		],
	),
	scaling_of(
		"Sims3.SimIFace.Rect NRaas.MasterControllerSpace.Dialogs.FamilyTreeDialog::GenericLayoutParents(System.Int32,System.Int32,Sims3.UI.SimTreeInfo,Sims3.UI.SimTreeInfo,System.Boolean,System.Boolean)",
		&[DISTANCE_X],
	),
	scaling_of(
		"Sims3.SimIFace.Rect NRaas.MasterControllerSpace.Dialogs.FamilyTreeDialog::RecurseLayoutParents(System.Int32,System.Int32,Sims3.UI.SimTreeInfo,System.Collections.Generic.Dictionary`2<Sims3.UI.CAS.IMiniSimDescription,Sims3.UI.SimTreeInfo>,System.Int32)",
		&[DISTANCE_X, DISTANCE_Y, THUMB_WIDTH, THUMB_HEIGHT],
	),
	scaling_of(
		"Sims3.SimIFace.Rect NRaas.MasterControllerSpace.Dialogs.FamilyTreeDialog::RecurseLayoutChildren(System.Int32,System.Int32,Sims3.UI.SimTreeInfo,Sims3.UI.SimTreeInfo,System.Int32,System.Boolean,System.Boolean)",
		&[DISTANCE_X, DISTANCE_Y, THUMB_WIDTH],
	),
	scaling_of(
		"System.Void NRaas.MasterControllerSpace.Dialogs.FamilyTreeDialog::RefreshTree(Sims3.UI.CAS.IMiniSimDescription)",
		&[
			Scale::Float(15.0),
			Scale::Integer(5),
			of_ui("Sims3.UI.FamilyTreeDialog::BUFFER"),
			of_ui("Sims3.UI.FamilyTreeDialog::SCROLL_BUFFER"),
			of_ui("Sims3.UI.FamilyTreeDialog::MIN_WIDTH"),
			of_ui("Sims3.UI.FamilyTreeDialog::MIN_HEIGHT"),
		],
	),
	scaling_of(
		"System.Void NRaas.MasterControllerSpace.Sims.CASBase::OnShowUI(System.Boolean)",
		&[
			Scale::Float(2.0),
			Scale::Float(58.0),
			Scale::Float(109.0),
			Scale::Float(341.0),
			Scale::Float(352.0),
			Scale::Float(387.0),
			Scale::Float(397.0),
		],
	),
];

const NRAAS_PORTRAIT_PANEL: &[Patch] = &[scaling_of(
	"System.Void NRaas.PortraitPanelSpace.Dialogs.SkewerEx::PopulateSkewers(System.Boolean)",
	&[Scale::Float(60.0), Scale::Float(118.0)],
)];

const SMOOTH_PATCH_NAMESPACE: &str = "LazyDuchess.SmoothPatch";
/// Only some versions of Smooth Patch have this.
const SMOOTH_PATCH_TYPE: &str = "LazyDuchess.SmoothPatch.ClothingPerformance";
const SMOOTH_PATCH: &[Patch] = &[scaling_of(
	"System.Void LazyDuchess.SmoothPatch.ClothingPerformance::ItemGrid_Tick(Sims3.UI.WindowBase,Sims3.UI.UIEventArgs)",
	&[Scale::Double(135.0)],
)];

const fn of_ui(field: &'static str) -> Scale {
	Scale::ForeignStaticField {
		assembly: UI,
		field,
	}
}

/// Patches the mods which need it, and returns warnings about what could not be patched.
///
/// A mod which cannot be patched is left as it is.
pub fn patch_assemblies(assemblies: &mut Assemblies) -> Vec<String> {
	let patches: Vec<_> = assemblies
		.as_slice()
		.iter()
		.flat_map(|assembly| {
			let patches = patches_for(&assembly.module);
			patches.into_iter().map(|patches| (assembly.key, patches))
		})
		.collect();
	patches
		.into_iter()
		.flat_map(|(key, (namespace, patches))| patch_mod(assemblies, key, namespace, patches))
		.collect()
}

/// The patches for an assembly if it is of a known mod, and the namespace for what they add.
fn patches_for(module: &Module) -> Vec<(&'static str, &'static [Patch])> {
	// Nothing is known about a mod whose metadata is malformed.
	let Ok(definitions) = Definitions::new(&module.metadata) else {
		return Vec::new();
	};
	let name = module.metadata.assembly_name().ok().flatten();
	let mut patches = Vec::new();
	if definitions.find_type(NRAAS_TYPE).is_some() {
		match name {
			Some("NRaasMasterController") => {
				patches.push((NRAAS_NAMESPACE, NRAAS_MASTER_CONTROLLER));
			}
			Some("NRaasPortraitPanel") => patches.push((NRAAS_NAMESPACE, NRAAS_PORTRAIT_PANEL)),
			_ => {}
		}
		patches.push((NRAAS_NAMESPACE, NRAAS_COMMON));
	}
	if name == Some(SMOOTH_PATCH_NAMESPACE) && definitions.find_type(SMOOTH_PATCH_TYPE).is_some() {
		patches.push((SMOOTH_PATCH_NAMESPACE, SMOOTH_PATCH));
	}
	patches
}

/// Whether any of the methods exists, or should.
fn has_something_to_patch(module: &Module, patches: &[Patch]) -> Result<bool, DotNetError> {
	let definitions = Definitions::new(&module.metadata)?;
	for patch in patches {
		if !patch.is_optional || definitions.find_method(patch.method)?.is_some() {
			return Ok(true);
		}
	}
	Ok(false)
}

fn patch_mod(
	assemblies: &mut Assemblies,
	key: ResourceKey,
	namespace: &'static str,
	patches: &'static [Patch],
) -> Vec<String> {
	let Some(original) = assemblies.module(key).cloned() else {
		return Vec::new();
	};
	let patches = AssemblyPatches {
		assembly: key,
		namespace,
		patches,
	};
	let result = has_something_to_patch(&original, patches.patches).and_then(|has_something| {
		if has_something {
			apply(assemblies, &[patches], ScaleKind::Ui)
		} else {
			Ok(Vec::new())
		}
	});
	result.unwrap_or_else(|error| {
		assemblies.insert(key, original);
		vec![format!("a mod of {namespace} was left as it is: {error}")]
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::method_body::Operand;
	use crate::dotnet::opcode::OpCode;

	const MOD: ResourceKey = ResourceKey::new(1, 0, 1);
	const PORTRAIT_PANEL: &[u8] = include_bytes!("../../tests/fixtures/NRaasPortraitPanel.dll");
	const SMOOTH_PATCH_MOD: &[u8] =
		include_bytes!("../../tests/fixtures/LazyDuchess.SmoothPatch.dll");

	fn patched(assembly: &[u8]) -> (Module, Vec<String>) {
		let mut assemblies = Assemblies::default();
		assemblies.insert(MOD, Module::read(assembly.to_vec()).unwrap());
		let warnings = patch_assemblies(&mut assemblies);
		(assemblies.module(MOD).unwrap().clone(), warnings)
	}

	/// The numbers which are multiplied by the scale in a method.
	fn scaled_numbers(module: &Module, method: &str) -> Vec<f64> {
		let definitions = Definitions::new(&module.metadata).unwrap();
		let method = definitions.require_method(method).unwrap();
		let body = module.method_body(method).unwrap().unwrap();
		body.instructions
			.windows(2)
			.filter(|pair| pair[1].opcode == OpCode::LDSFLD)
			.filter_map(|pair| match pair[0].operand {
				Operand::F32(value) => Some(value.into()),
				Operand::F64(value) => Some(value),
				_ => None,
			})
			.collect()
	}

	#[test]
	fn patches_the_mods_of_nraas_for_what_each_of_them_contains() {
		let (module, warnings) = patched(PORTRAIT_PANEL);

		assert_eq!(warnings, [""; 0]);
		assert_eq!(
			scaled_numbers(&module, NRAAS_PORTRAIT_PANEL[0].method),
			[60.0, 118.0]
		);
		assert_eq!(
			scaled_numbers(&module, NRAAS_COMMON[1].method),
			[20.0, 50.0]
		);
	}

	#[test]
	fn patches_smooth_patch() {
		let (module, warnings) = patched(SMOOTH_PATCH_MOD);

		assert_eq!(warnings, [""; 0]);
		assert_eq!(scaled_numbers(&module, SMOOTH_PATCH[0].method), [135.0]);
	}

	#[test]
	fn other_assemblies_are_left_alone() {
		let (module, warnings) = patched(include_bytes!("../../tests/fixtures/Interface.dll"));

		assert!(!module.is_edited());
		assert_eq!(warnings, [""; 0]);
	}

	#[test]
	fn a_mod_without_anything_to_patch_is_not_replaced() {
		let mut assemblies = Assemblies::default();
		assemblies.insert(MOD, Module::read(PORTRAIT_PANEL.to_vec()).unwrap());
		let missing = [Patch {
			method: "System.Void NRaas.VersionStamp::Missing()",
			scales: &[],
			is_optional: true,
		}];

		let warnings = patch_mod(&mut assemblies, MOD, "NRaas", Vec::leak(missing.to_vec()));

		assert_eq!(warnings, [""; 0]);
		assert!(!assemblies.module(MOD).unwrap().is_edited());
	}
}
