// SPDX-License-Identifier: BSL-1.0
//! Makes the game's own assemblies and layouts compatible with a scaled UI.

mod tables;

use crate::dotnet::DotNetError;
use crate::dotnet::assemblies::Assemblies;
use crate::dotnet::definitions::Definitions;
use crate::dotnet::method_body::{MethodBody, Operand};
use crate::dotnet::module::Module;
use crate::dotnet::opcode::{Flow, OpCode};
use crate::dotnet::tables::Token;
use crate::layout::{LayoutError, format_value, format_values, parse_value, parse_values};
use crate::patching::scaling::{AssemblyPatches, ScaleKind, apply};
use crate::resource_key::ResourceKey;
use crate::resource_keys::{
	CAS_TATTOO_LAYOUT, GAMEPLAY_OBJECTS, GAMEPLAY_SYSTEMS, OPTIONS_DIALOG_LAYOUT, STORE_OBJECTS, UI,
};
use crate::xml::{Document, Element, Node};

const UI_NAMESPACE: &str = "Sims3.UI";
const UPDATE_GRID_SIZE: &str = "System.Void Sims3.UI.TableContainer::UpdateGridSize()";
const ADD_STORE_NOTIFICATIONS: &str =
	"System.Void Sims3.Gameplay.UI.BuildBuyModel::AddStoreTNSMessages()";

const CHECKBOX: u32 = 2;
const RADIO_BUTTON: u32 = 3;
const CHECKBOX_SIZE: f32 = 28.0;
const RADIO_BUTTON_SIZE: f32 = 22.0;

const PATCHES: [AssemblyPatches; 4] = [
	AssemblyPatches {
		assembly: UI,
		namespace: UI_NAMESPACE,
		patches: tables::UI,
	},
	AssemblyPatches {
		assembly: GAMEPLAY_SYSTEMS,
		// The space is in the original as well, so that mods which use this type keep working.
		namespace: "Sims3.Gameplay.Objects ",
		patches: tables::GAMEPLAY_SYSTEMS,
	},
	AssemblyPatches {
		assembly: GAMEPLAY_OBJECTS,
		namespace: "Sims3.Gameplay",
		patches: tables::GAMEPLAY_OBJECTS,
	},
	AssemblyPatches {
		assembly: STORE_OBJECTS,
		namespace: "Sims3.Store.Objects",
		patches: tables::STORE_OBJECTS,
	},
];

const CURSOR_PATCHES: [AssemblyPatches; 1] = [AssemblyPatches {
	assembly: UI,
	namespace: UI_NAMESPACE,
	patches: tables::UI_CURSORS,
}];

/// Patches the game's assemblies, and returns warnings about what could not be patched.
///
/// # Errors
/// Fails if one of the assemblies is missing, malformed or not the game's.
pub fn patch_assemblies(assemblies: &mut Assemblies) -> Result<Vec<String>, DotNetError> {
	let mut warnings = apply(assemblies, &PATCHES, ScaleKind::Ui)?;
	warnings.extend(apply(assemblies, &CURSOR_PATCHES, ScaleKind::Cursor)?);
	let missing = DotNetError::Invalid("an assembly to patch is missing");
	scale_column_dividers(assemblies.module_mut(UI).ok_or(missing)?)?;
	let missing = DotNetError::Invalid("an assembly to patch is missing");
	disable_store_notifications(assemblies.module_mut(GAMEPLAY_SYSTEMS).ok_or(missing)?)?;
	Ok(warnings)
}

fn find_method(module: &Module, name: &str) -> Result<Token, DotNetError> {
	Definitions::new(&module.metadata)?
		.find_method(name)?
		.ok_or(DotNetError::Invalid("the game lacks a method to patch"))
}

/// Finds where the width of a column divider, which is 0 or 1, is on the stack as a float.
fn find_column_divider(
	body: &MethodBody,
	from: usize,
	adds_divider: impl Fn(Token) -> bool,
) -> Option<usize> {
	let instructions = &body.instructions;
	(from..instructions.len()).find_map(|position| {
		let [load, branch, integer, jump] = instructions.get(position..position + 4)? else {
			return None;
		};
		let is_width = load.opcode == OpCode::LDFLD
			&& matches!(load.operand, Operand::Token(field) if adds_divider(field))
			&& branch.opcode.info().flow == Flow::ConditionalBranch
			&& matches!(integer.operand, Operand::I32(0 | 1))
			&& jump.opcode.info().flow == Flow::Branch;
		let Operand::Branch(target) = jump.operand else {
			return None;
		};
		let target = instructions
			.iter()
			.position(|instruction| instruction.label == target)?;
		(is_width && instructions[target].opcode == OpCode::CONV_R4).then_some(target)
	})
}

fn scale_column_dividers(ui: &mut Module) -> Result<(), DotNetError> {
	let integration = ui.integration_type(UI_NAMESPACE)?;
	let method = find_method(ui, UPDATE_GRID_SIZE)?;
	let adds_divider = Definitions::new(&ui.metadata)?
		.find_field("Sims3.UI.TableContainer", "mbAddColumnDivider")?
		.ok_or(DotNetError::Invalid("the game lacks a field to patch"))?;
	ui.edit_method(method, |_, body| {
		let mut position = 0;
		while let Some(divider) = find_column_divider(body, position, |field| field == adds_divider)
		{
			position = body.insert(
				divider + 1,
				[
					(OpCode::LDSFLD, Operand::Token(integration.get_ui_scale)),
					(OpCode::CALLVIRT, Operand::Token(integration.invoke)),
					(OpCode::MUL, Operand::None),
				],
			);
		}
		Ok(())
	})
}

/// Dismissing the store's notifications, which are adverts, makes the game unable to go back to live
/// mode. The cause is unknown, so they are not added at all.
fn disable_store_notifications(gameplay_systems: &mut Module) -> Result<(), DotNetError> {
	let method = find_method(gameplay_systems, ADD_STORE_NOTIFICATIONS)?;
	gameplay_systems.edit_method(method, |_, body| {
		body.insert(0, [(OpCode::RET, Operand::None)]);
		Ok(())
	})
}

/// Prepares a layout which would not look right if it were only scaled.
///
/// # Errors
/// Fails if the layout is invalid, in which case it may have been partially changed.
pub fn prepare_layout(key: ResourceKey, layout: &mut Document) -> Result<(), LayoutError> {
	let is = |other: ResourceKey| key.group == other.group && key.instance == other.instance;
	if (is(OPTIONS_DIALOG_LAYOUT) || is(CAS_TATTOO_LAYOUT))
		&& let Some(root) = layout.root_mut()
	{
		unstretch_buttons(root)?;
	}
	Ok(())
}

/// Undoes the stretching of checkboxes and radio buttons over the length of their captions.
fn unstretch_buttons(element: &mut Element) -> Result<(), LayoutError> {
	if element.name == "object"
		&& element.attribute("cls") == Some("Button")
		&& let Some(kind) = child_mut(element, "prop", "name", "ButtonType")
	{
		let kind = kind.attribute("value").unwrap_or_default();
		match kind.trim().parse() {
			Ok(CHECKBOX) => unstretch_button(element, CHECKBOX_SIZE)?,
			Ok(RADIO_BUTTON) => unstretch_button(element, RADIO_BUTTON_SIZE)?,
			Ok(_) => {}
			Err(_) => return Err(LayoutError::InvalidValue(kind.to_owned())),
		}
	}
	element.elements_mut().try_for_each(unstretch_buttons)
}

fn unstretch_button(button: &mut Element, size: f32) -> Result<(), LayoutError> {
	if let Some(area) = child_mut(button, "prop", "name", "Area") {
		let [left, top, ..] = parse_values::<4>(area.attribute("value").unwrap_or_default())?;
		area.set_attribute(
			"value",
			format_values(&[left, top, left + size, top + size]),
		);
	}
	for name in ["CaptionWrap", "CaptionOverflow"] {
		if let Some(property) = child_mut(button, "prop", "name", name) {
			property.set_attribute("value", "0".to_owned());
		}
	}
	let border = child_or_new(
		button,
		"prop",
		&[
			("name", "CaptionBorder"),
			("propid", "0xeec1d006"),
			("type", "struct"),
		],
	);
	let borders = child_or_new(
		border,
		"struct",
		&[("cls", "Borders"), ("clsid", "Borders")],
	);
	let left = child_or_new(
		borders,
		"prop",
		&[
			("name", "Left"),
			("propid", "1"),
			("type", "float"),
			("value", "0"),
		],
	);
	let width = parse_value(left.attribute("value").unwrap_or_default())?;
	left.set_attribute("value", format_value(width + size));
	Ok(())
}

fn child_position(parent: &Element, tag: &str, key: &str, value: &str) -> Option<usize> {
	parent.children.iter().position(|node| {
		node.as_element()
			.is_some_and(|element| element.name == tag && element.attribute(key) == Some(value))
	})
}

fn child_mut<'a>(
	parent: &'a mut Element,
	tag: &str,
	key: &str,
	value: &str,
) -> Option<&'a mut Element> {
	let position = child_position(parent, tag, key, value)?;
	parent.children[position].as_element_mut()
}

/// Gets the child which has the first of the attributes, or adds one which has all of them.
fn child_or_new<'a>(
	parent: &'a mut Element,
	tag: &str,
	attributes: &[(&str, &str)],
) -> &'a mut Element {
	let (key, value) = attributes[0];
	let position = child_position(parent, tag, key, value).unwrap_or_else(|| {
		parent.children.push(Node::Element(Element {
			name: tag.to_owned(),
			attributes: attributes
				.iter()
				.map(|&(key, value)| (key.to_owned(), value.to_owned()))
				.collect(),
			children: Vec::new(),
			self_closing: true,
		}));
		parent.children.len() - 1
	});
	parent.children[position]
		.as_element_mut()
		.expect("the position is that of an element")
}

#[cfg(test)]
mod tests {
	use super::*;

	const LAYOUT: &str = r#"<layout><object cls="Window">
		<object cls="Button"><prop name="ButtonType" value="2"/><prop name="Area" value="10,20,300,60"/>
			<prop name="CaptionWrap" value="1"/><prop name="CaptionOverflow" value="3"/>
			<prop name="CaptionBorder"><struct cls="Borders"><prop name="Left" value="4"/></struct></prop>
			<children><object cls="Button"><prop name="ButtonType" value="3"/></object></children></object>
		<object cls="Button"><prop name="ButtonType" value="1"/><prop name="Area" value="1,2,3,4"/></object>
	</object></layout>"#;

	fn prepared(key: ResourceKey) -> String {
		let mut layout = Document::parse(LAYOUT.as_bytes()).unwrap();
		prepare_layout(key, &mut layout).unwrap();
		layout.to_xml()
	}

	#[test]
	fn checkboxes_get_their_natural_size_and_their_captions_make_way() {
		let layout = prepared(OPTIONS_DIALOG_LAYOUT);

		for expected in [
			r#"name="Area" value="10.000000000,20.000000000,38.000000000,48.000000000""#,
			r#"name="CaptionWrap" value="0""#,
			r#"name="CaptionOverflow" value="0""#,
			r#"name="Left" value="32.000000000""#,
			r#"name="Area" value="1,2,3,4""#,
		] {
			assert!(layout.contains(expected), "{expected} is not in {layout}");
		}
	}

	#[test]
	fn a_missing_caption_border_is_added() {
		let layout = prepared(CAS_TATTOO_LAYOUT);

		for expected in [
			r#"<prop name="CaptionBorder" propid="0xeec1d006" type="struct">"#,
			r#"<struct cls="Borders" clsid="Borders">"#,
			r#"<prop name="Left" propid="1" type="float" value="22.000000000""#,
		] {
			assert!(layout.contains(expected), "{expected} is not in {layout}");
		}
	}

	#[test]
	fn other_layouts_are_left_alone() {
		let layout = Document::parse(LAYOUT.as_bytes()).unwrap().to_xml();

		assert_eq!(
			prepared(ResourceKey::new(OPTIONS_DIALOG_LAYOUT.resource_type, 0, 1)),
			layout
		);
	}
}
