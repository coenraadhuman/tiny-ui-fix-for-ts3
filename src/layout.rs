// SPDX-License-Identifier: BSL-1.0
//! Scaling of UI layouts (`LAYO` resources) and cursor sets.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::xml::{Document, Element, Node};

const VALUE: &str = "value";
// Bits 1 and 2 inhibit horizontal and vertical scaling of a button.
const BUTTON_SCALING_FLAGS: u32 = 0xFFFF_FFF9;
const NO_LIMIT: f32 = -1.0;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LayoutError {
	#[error("the element `{element}` has no `{attribute}` attribute")]
	MissingAttribute {
		element: String,
		attribute: &'static str,
	},
	#[error("the class `{class}` has no `{property}` property")]
	MissingProperty {
		class: String,
		property: &'static str,
	},
	#[error("`{0}` is not a valid value")]
	InvalidValue(String),
}

fn invalid(text: &str) -> LayoutError {
	LayoutError::InvalidValue(text.to_owned())
}

/// Parses a scalar.
///
/// # Errors
/// Fails if the text is not a number.
pub fn parse_value(text: &str) -> Result<f32, LayoutError> {
	let number = text.trim();
	let whole = number.find(['.', 'e', 'E']).unwrap_or(number.len());
	let (whole, rest) = number.split_at(whole);
	if !whole.contains(',') {
		return number.parse().map_err(|_| invalid(text));
	}
	// .NET takes commas after the first digit to be thousands separators, wherever they are.
	if !whole
		.trim_start_matches(['+', '-'])
		.starts_with(|c: char| c.is_ascii_digit())
	{
		return Err(invalid(text));
	}
	format!("{}{rest}", whole.replace(',', ""))
		.parse()
		.map_err(|_| invalid(text))
}

#[must_use]
pub fn format_value(value: f32) -> String {
	format!("{value:.9}")
}

/// Parses at least `N` comma-separated scalars, ignoring any after those.
///
/// # Errors
/// Fails if there are too few scalars, or one is not a number.
pub fn parse_values<const N: usize>(text: &str) -> Result<[f32; N], LayoutError> {
	let mut parts = text.split(',');
	let mut values = [0.0; N];
	for value in &mut values {
		*value = parse_value(parts.next().ok_or_else(|| invalid(text))?)?;
	}
	Ok(values)
}

#[must_use]
pub fn format_values(values: &[f32]) -> String {
	values
		.iter()
		.copied()
		.map(format_value)
		.collect::<Vec<_>>()
		.join(",")
}

fn parse_hexadecimal(text: &str) -> Result<u32, LayoutError> {
	let digits = text
		.strip_prefix("0x")
		.or_else(|| text.strip_prefix("0X"))
		.unwrap_or(text);
	u32::from_str_radix(digits, 16).map_err(|_| invalid(text))
}

/// How a layout positions a scrollbar or slider within its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LayoutWinProc {
	Simple { anchor: u8 },
	Hud { anchor: u8, dimensions: [f32; 2] },
}

/// A [`LayoutWinProc`] and the control IDs leading to the control it belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct LocatedWinProc {
	pub win_proc: LayoutWinProc,
	pub control_ids: Vec<u32>,
}

pub type WinProcsByControlId = BTreeMap<u32, Vec<LocatedWinProc>>;

/// What was learned about a layout while scaling it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScaledLayout {
	pub scrollbars: WinProcsByControlId,
	pub sliders: WinProcsByControlId,
}

#[derive(Clone, Copy)]
enum Scaling {
	/// A list of numbers of the given length.
	Numbers(usize),
	TruncatedNumbers(usize),
	NumberUnlessUnlimited,
	Integer,
	UnsignedInteger,
	ButtonFlags,
	Nodes,
	NodesWithTruncatedBorders,
}

use Scaling::{
	ButtonFlags, Integer, Nodes, NodesWithTruncatedBorders, NumberUnlessUnlimited, Numbers,
	TruncatedNumbers, UnsignedInteger,
};

const VALUE_SCALING: Scaling = Numbers(1);
const POINT: Scaling = Numbers(2);
const AREA: Scaling = Numbers(4);

const HAS_AREA: u8 = 1;
const HAS_CONTROL_ID: u8 = 1 << 1;
const HAS_CHILDREN: u8 = 1 << 2;
const HAS_WIN_PROCS: u8 = 1 << 3;
const PLACED: u8 = HAS_AREA | HAS_CONTROL_ID;
const PARENT: u8 = PLACED | HAS_CHILDREN;
const CONTROL: u8 = PLACED | HAS_WIN_PROCS;
const WINDOW: u8 = PARENT | HAS_WIN_PROCS;

type ClassRules = (u8, &'static [(&'static str, Scaling)]);

fn rules_for(class: &str) -> Option<ClassRules> {
	Some(match class {
		"Window" | "Sims3CustomWindow" => (WINDOW, &[("FillDrawable", Nodes)]),
		"StdDrawable" => (0, &[("ScaleFactor", POINT)]),
		"Button" | "IconButton" | "Sims3CustomButton" | "Sims3IconButton" | "Sims3Checkbox"
		| "Sims3RadioButton" => (
			WINDOW,
			&[
				("ButtonFlags", ButtonFlags),
				("CaptionOffset", POINT),
				("ButtonDrawable", Nodes),
				("CaptionBorder", Nodes),
			],
		),
		"ImageDrawable" | "IconDrawable" => (0, &[("Scale", VALUE_SCALING)]),
		"Text" => (WINDOW, &[("FillDrawable", Nodes), ("TextBorder", Nodes)]),
		"Glide" => (0, &[("Offset", POINT)]),
		"Grow" => (0, &[("Boundary Change Rect", Nodes)]),
		"IconButtonMultiDrawable"
		| "ScrollbarMultiDrawable"
		| "SliderMultiDrawable"
		| "ComboBoxMultiDrawable"
		| "SpinnerMultiDrawable" => (0, &[("Drawables", Nodes)]),
		"TextEdit" => (
			CONTROL,
			&[
				("BorderWidth", Nodes),
				("ClipBorders", Nodes),
				("HScrollbarDrawable", Nodes),
				("VScrollbarDrawable", Nodes),
			],
		),
		"ComboBox" | "Sims3ComboBox" => (
			WINDOW,
			&[
				("PulldownVerticalOffset", VALUE_SCALING),
				("CaptionGutters", Nodes),
				("ComboBoxDrawable", Nodes),
				("Gutters", Nodes),
				("ScrollbarDrawable", Nodes),
				("ScrollbarOffset", Nodes),
				("PullDownBackgroundDrawable", Nodes),
			],
		),
		"Dialog" | "Sims3CustomDialog" => (
			WINDOW,
			&[
				("MaxHeight", VALUE_SCALING),
				("MaxWidth", VALUE_SCALING),
				("MinHeight", VALUE_SCALING),
				("MinWidth", VALUE_SCALING),
				("ClientAreaBorder", Nodes),
				("CloseButtonBorder", Nodes),
				("CloseButtonDrawable", Nodes),
				("DialogDrawable", Nodes),
				("TitleTextBorder", Nodes),
			],
		),
		"FillBarController" => (WINDOW, &[]),
		"ItemGrid" => (
			WINDOW,
			&[
				("CellArea", TruncatedNumbers(2)),
				("CellPadding", TruncatedNumbers(4)),
				("GridPadding", AREA),
				("GridClipPadding", AREA),
				("HoverEffectsClip", AREA),
			],
		),
		// The game itself misspells one of its future-themed classes.
		"ColumnControl"
		| "TabControl"
		| "SkewerTabControl"
		| "ColorPicker"
		| "ObjectPicker"
		| "BubbleMeter"
		| "CompetitionPanelColumnControl"
		| "BotCompetitionPanelColumnControl"
		| "FutreThemeTabControl"
		| "FutureThemeTabControl"
		| "BrownFilterTabControl"
		| "BrowserWin"
		| "FilterTabControl"
		| "StoreTabControl"
		| "VerticalTabControl" => (PLACED, &[]),
		"ScrollWindow" | "TabContainer" => (PARENT, &[]),
		"CustomContentIcon"
		| "ExpandableCatalogGrid"
		| "DifficultyMeter"
		| "WindowPointer"
		| "RelationshipBar" => (CONTROL, &[]),
		"AutosizeControl" => (
			HAS_CONTROL_ID,
			&[
				("Subtract Height Buffer", VALUE_SCALING),
				("Horizontal-MaxWidth", NumberUnlessUnlimited),
				("Vertical-MaxHeight", NumberUnlessUnlimited),
			],
		),
		"FrameDrawable" => (0, &[("BorderWidth", Nodes)]),
		"Slider" => (WINDOW, &[("SliderDrawable", Nodes)]),
		"SceneMgrWindow" => (PLACED, &[("FillDrawable", Nodes)]),
		"VerticalScrollbar" | "HorizontalScrollbar" | "Scrollbar" => (
			CONTROL,
			&[("MinThumbSize", Integer), ("ScrollbarDrawable", Nodes)],
		),
		"TableContainer" | "AnimationTableContainer" => (
			PARENT,
			&[
				("RowHeight", UnsignedInteger),
				("ScrollBarPadding", VALUE_SCALING),
			],
		),
		"Grid" => (
			CONTROL,
			&[
				("DefaultColumnWidth", TruncatedNumbers(1)),
				("DefaultRowHeight", TruncatedNumbers(1)),
				("CellGutters", NodesWithTruncatedBorders),
				("ClipGutters", Nodes),
				("Gutters", Nodes),
			],
		),
		"Spinner" => (PLACED, &[("SpinnerDrawable", Nodes)]),
		_ => return None,
	})
}

#[derive(Clone, Copy)]
enum WinProcOwner {
	Scrollbar,
	Slider,
}

impl WinProcOwner {
	fn of(class: &str) -> Option<Self> {
		match class {
			"VerticalScrollbar" | "HorizontalScrollbar" | "Scrollbar" => Some(Self::Scrollbar),
			"Slider" => Some(Self::Slider),
			_ => None,
		}
	}
}

struct LayoutScaler {
	multiplier: f32,
	truncate_borders: bool,
	win_proc_owner: Option<WinProcOwner>,
	control_ids: Vec<u32>,
	result: ScaledLayout,
}

/// Finds a named property, where the last of any duplicates is used.
///
/// Like the original, properties after an unnamed one are ignored.
#[must_use]
pub fn property<'a>(object: &'a Element, name: &str) -> Option<&'a Element> {
	let index = property_index(object, name)?;
	object.children[index].as_element()
}

/// The mutable counterpart of [`property`].
pub fn property_mut<'a>(object: &'a mut Element, name: &str) -> Option<&'a mut Element> {
	let index = property_index(object, name)?;
	object.children[index].as_element_mut()
}

fn property_index(object: &Element, name: &str) -> Option<usize> {
	object
		.children
		.iter()
		.enumerate()
		.filter_map(|(index, node)| Some((index, node.as_element()?.attribute("name"))))
		.map_while(|(index, property)| Some((index, property?)))
		.filter(|(_, property)| *property == name)
		.last()
		.map(|(index, _)| index)
}

fn attribute_of<'a>(
	element: &'a mut Element,
	attribute: &'static str,
) -> Result<&'a mut String, LayoutError> {
	let name = element.name.clone();
	element
		.attribute_mut(attribute)
		.ok_or(LayoutError::MissingAttribute {
			element: name,
			attribute,
		})
}

fn scale_numbers(
	text: &str,
	count: usize,
	scale: impl Fn(f32) -> f32,
) -> Result<String, LayoutError> {
	let mut parts = text.split(',');
	let mut values = Vec::with_capacity(count);
	for _ in 0..count {
		// A lone value is parsed whole, so that stray commas are an error.
		let part = if count == 1 { Some(text) } else { parts.next() };
		values.push(scale(parse_value(part.ok_or_else(|| invalid(text))?)?));
	}
	Ok(format_values(&values))
}

impl LayoutScaler {
	fn scale_nodes(&mut self, nodes: &mut [Node]) -> Result<(), LayoutError> {
		nodes
			.iter_mut()
			.filter_map(Node::as_element_mut)
			.try_for_each(|element| self.scale_element(element))
	}

	fn scale_element(&mut self, element: &mut Element) -> Result<(), LayoutError> {
		match element.name.as_str() {
			"object" | "struct" => self.scale_object(element),
			"graph" => self.scale_nodes(&mut element.children),
			_ => Ok(()),
		}
	}

	fn scale_object(&mut self, object: &mut Element) -> Result<(), LayoutError> {
		let class = attribute_of(object, "cls")?.clone();
		match class.as_str() {
			"Borders" => return self.scale_borders(object),
			"HudLayout" => return self.scale_hud_layout(object),
			"SimpleLayout" => return self.record_simple_layout(object),
			_ => {}
		}
		let Some((common, scalings)) = rules_for(&class) else {
			return Ok(());
		};

		for (name, scaling) in scalings {
			if let Some(property) = property_mut(object, name) {
				self.scale_property(property, *scaling)?;
			}
		}
		self.scale_common_properties(object, &class, common)
	}

	fn scale_common_properties(
		&mut self,
		object: &mut Element,
		class: &str,
		common: u8,
	) -> Result<(), LayoutError> {
		let control_id = if common & HAS_CONTROL_ID == 0 {
			None
		} else {
			property_mut(object, "ControlID")
				.map(|property| parse_hexadecimal(attribute_of(property, VALUE)?))
				.transpose()?
		};

		if common & HAS_AREA != 0
			&& let Some(area) = property_mut(object, "Area")
		{
			self.scale_property(area, AREA)?;
		}
		if common & HAS_WIN_PROCS != 0
			&& let Some(win_procs) = property_mut(object, "WinProcs")
		{
			match WinProcOwner::of(class) {
				Some(owner) => {
					let control_id =
						control_id.ok_or_else(|| missing_property(class, "ControlID"))?;
					self.record_win_procs(win_procs, control_id, owner)?;
				}
				None => self.scale_nodes(&mut win_procs.children)?,
			}
		}
		if common & HAS_CHILDREN != 0
			&& let Some(children) = property_mut(object, "Children")
		{
			self.control_ids.extend(control_id);
			self.scale_nodes(&mut children.children)?;
			if control_id.is_some() {
				self.control_ids.pop();
			}
		}
		Ok(())
	}

	fn scale_property(
		&mut self,
		property: &mut Element,
		scaling: Scaling,
	) -> Result<(), LayoutError> {
		let multiplier = self.multiplier;
		match scaling {
			Nodes => return self.scale_nodes(&mut property.children),
			NodesWithTruncatedBorders => {
				self.truncate_borders = true;
				let result = self.scale_nodes(&mut property.children);
				self.truncate_borders = false;
				return result;
			}
			_ => {}
		}

		let value = attribute_of(property, VALUE)?;
		*value = match scaling {
			Numbers(count) => scale_numbers(value, count, |number| number * multiplier)?,
			TruncatedNumbers(count) => {
				scale_numbers(value, count, |number| (number * multiplier).trunc())?
			}
			NumberUnlessUnlimited => {
				if parse_value(value)? == NO_LIMIT {
					return Ok(());
				}
				scale_numbers(value, 1, |number| number * multiplier)?
			}
			Integer => {
				let number: i32 = value.trim().parse().map_err(|_| invalid(value))?;
				((number as f32 * multiplier).floor() as i32).to_string()
			}
			UnsignedInteger => {
				let number: u32 = value.trim().parse().map_err(|_| invalid(value))?;
				((number as f32 * multiplier).floor() as u32).to_string()
			}
			ButtonFlags => format!("0x{:08x}", parse_hexadecimal(value)? & BUTTON_SCALING_FLAGS),
			Nodes | NodesWithTruncatedBorders => return Ok(()),
		};
		Ok(())
	}

	fn scale_borders(&mut self, borders: &mut Element) -> Result<(), LayoutError> {
		let scaling = if self.truncate_borders {
			TruncatedNumbers(1)
		} else {
			VALUE_SCALING
		};
		for side in ["Left", "Top", "Right", "Bottom"] {
			if let Some(property) = property_mut(borders, side) {
				self.scale_property(property, scaling)?;
			}
		}
		Ok(())
	}

	fn scale_hud_layout(&mut self, layout: &mut Element) -> Result<(), LayoutError> {
		let dimensions = property_mut(layout, "Dimensions")
			.ok_or_else(|| missing_property("HudLayout", "Dimensions"))?;
		let value = attribute_of(dimensions, VALUE)?;
		let scaled = parse_values::<2>(value)?.map(|number| number * self.multiplier);
		*value = format_values(&scaled);

		if self.win_proc_owner.is_some() {
			let anchor = anchor_of(layout, "HudLayout")?;
			self.record(LayoutWinProc::Hud {
				anchor,
				dimensions: scaled,
			});
		}
		Ok(())
	}

	fn record_simple_layout(&mut self, layout: &mut Element) -> Result<(), LayoutError> {
		if self.win_proc_owner.is_some() {
			let anchor = anchor_of(layout, "SimpleLayout")?;
			self.record(LayoutWinProc::Simple { anchor });
		}
		Ok(())
	}

	fn win_procs_of(&mut self, owner: WinProcOwner) -> &mut WinProcsByControlId {
		match owner {
			WinProcOwner::Scrollbar => &mut self.result.scrollbars,
			WinProcOwner::Slider => &mut self.result.sliders,
		}
	}

	fn record(&mut self, win_proc: LayoutWinProc) {
		if let (Some(owner), Some(&control_id)) = (self.win_proc_owner, self.control_ids.last()) {
			let control_ids = self.control_ids.clone();
			self.win_procs_of(owner)
				.entry(control_id)
				.or_default()
				.push(LocatedWinProc {
					win_proc,
					control_ids,
				});
		}
	}

	fn record_win_procs(
		&mut self,
		win_procs: &mut Element,
		control_id: u32,
		owner: WinProcOwner,
	) -> Result<(), LayoutError> {
		self.control_ids.push(control_id);
		self.win_proc_owner = Some(owner);
		self.win_procs_of(owner).entry(control_id).or_default();
		self.scale_nodes(&mut win_procs.children)?;
		self.win_proc_owner = None;
		self.control_ids.pop();
		Ok(())
	}
}

fn missing_property(class: &str, property: &'static str) -> LayoutError {
	LayoutError::MissingProperty {
		class: class.to_owned(),
		property,
	}
}

fn anchor_of(layout: &mut Element, class: &str) -> Result<u8, LayoutError> {
	let anchor = property_mut(layout, "Anchor").ok_or_else(|| missing_property(class, "Anchor"))?;
	let value = attribute_of(anchor, VALUE)?;
	value.trim().parse().map_err(|_| invalid(value))
}

/// Scales a layout in place.
///
/// # Errors
/// Fails if the layout is invalid, in which case it may have been partially scaled.
pub fn scale_layout(layout: &mut Document, multiplier: f32) -> Result<ScaledLayout, LayoutError> {
	let mut scaler = LayoutScaler {
		multiplier,
		truncate_borders: false,
		win_proc_owner: None,
		control_ids: Vec::new(),
		result: ScaledLayout::default(),
	};
	scaler.scale_nodes(&mut layout.nodes)?;
	Ok(scaler.result)
}

/// Scales the hot-spots of a cursor set in place, and returns the names of the cursors' images.
///
/// # Errors
/// Fails if a cursor is invalid.
pub fn scale_cursor_set(
	cursor_set: &mut Document,
	multiplier: f32,
) -> Result<Vec<String>, LayoutError> {
	let mut images = Vec::new();
	let Some(root) = cursor_set
		.root_mut()
		.filter(|root| root.name == "CursorSet")
	else {
		return Ok(images);
	};
	for cursor in root
		.elements_mut()
		.filter(|element| element.name == "Cursor")
	{
		let (Some(id), Some(image)) = (cursor.attribute("id"), cursor.attribute("image")) else {
			continue;
		};
		parse_hexadecimal(id)?;
		images.push(image.to_owned());
		for axis in ["hotx", "hoty"] {
			if let Some(value) = cursor.attribute_mut(axis) {
				*value = scale_numbers(value, 1, |number| number * multiplier)?;
			}
		}
	}
	Ok(images)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn document(xml: &str) -> Document {
		Document::parse(xml.as_bytes()).unwrap()
	}

	fn scale(class: &str, properties: &str) -> Result<(Document, ScaledLayout), LayoutError> {
		let mut layout = document(&format!(
			"<graph><object cls=\"{class}\">{properties}</object></graph>"
		));
		let result = scale_layout(&mut layout, 1.5)?;
		Ok((layout, result))
	}

	fn scaled_value(class: &str, property_name: &str, value: &str) -> String {
		let xml = format!("<prop name=\"{property_name}\" value=\"{value}\"/>");
		let (layout, _) = scale(class, &xml).unwrap();
		let object = layout.root().unwrap().elements().next().unwrap();
		property(object, property_name)
			.unwrap()
			.attribute(VALUE)
			.unwrap()
			.to_owned()
	}

	#[test]
	fn scales_each_kind_of_value() {
		for (class, name, value, expected) in [
			(
				"Window",
				"Area",
				"1,2,3,5",
				"1.500000000,3.000000000,4.500000000,7.500000000",
			),
			(
				"StdDrawable",
				"ScaleFactor",
				"1,2",
				"1.500000000,3.000000000",
			),
			("ImageDrawable", "Scale", "1", "1.500000000"),
			("Grid", "DefaultRowHeight", "3", "4.000000000"),
			("ItemGrid", "CellArea", "3,-3", "4.000000000,-4.000000000"),
			("Scrollbar", "MinThumbSize", "5", "7"),
			("TableContainer", "RowHeight", "5", "7"),
			("Button", "ButtonFlags", "0x0000000F", "0x00000009"),
			("AutosizeControl", "Vertical-MaxHeight", "-1", "-1"),
			("AutosizeControl", "Vertical-MaxHeight", "2", "3.000000000"),
			("MysteryControl", "Area", "1,2,3,4", "1,2,3,4"),
			("Window", "Unrelated", "1", "1"),
		] {
			assert_eq!(scaled_value(class, name, value), expected, "{class} {name}");
		}
	}

	#[test]
	fn parses_values_like_dotnet() {
		for (text, expected) in [
			(" 7 ", 7.0),
			("+3", 3.0),
			("1,5", 15.0),
			("-1,000.5", -1000.5),
			("1e2", 100.0),
		] {
			assert_eq!(parse_value(text), Ok(expected), "{text}");
		}
		for text in ["", ",1", "1.0,5", "x"] {
			assert!(parse_value(text).is_err(), "{text} was accepted");
		}
	}

	#[test]
	fn truncates_borders_only_within_cell_gutters() {
		let borders = "<struct cls=\"Borders\"><prop name=\"Left\" value=\"3\"/></struct>";
		let (layout, _) = scale(
			"Grid",
			&format!(
				"<prop name=\"CellGutters\">{borders}</prop><prop name=\"Gutters\">{borders}</prop>"
			),
		)
		.unwrap();

		let xml = layout.to_xml();
		let positions =
			[xml.find("\"4.000000000\""), xml.find("\"4.500000000\"")].map(Option::unwrap);
		assert!(positions[0] < positions[1]);
	}

	#[test]
	fn ignores_properties_after_an_unnamed_one() {
		let (layout, _) = scale("Window", "<x/><prop name=\"Area\" value=\"1,2,3,4\"/>").unwrap();

		assert!(layout.to_xml().contains("\"1,2,3,4\""));
	}

	#[test]
	fn records_how_scrollbars_and_sliders_are_laid_out() {
		let win_procs = "<prop name=\"WinProcs\">\
			<object cls=\"SimpleLayout\"><prop name=\"Anchor\" value=\"3\"/></object>\
			<object cls=\"HudLayout\"><prop name=\"Anchor\" value=\"4\"/><prop name=\"Dimensions\" value=\"2,4\"/></object>\
			</prop>";
		let control = |class: &str, id: &str| {
			format!(
				"<object cls=\"{class}\"><prop name=\"ControlID\" value=\"{id}\"/>{win_procs}</object>"
			)
		};
		let (_, result) = scale(
			"Window",
			&format!(
				"<prop name=\"ControlID\" value=\"0x0000000a\"/>{win_procs}<prop name=\"Children\">{}{}</prop>",
				control("Slider", "0x1"),
				control("VerticalScrollbar", "0x2")
			),
		)
		.unwrap();

		let expected = |id| {
			let control_ids = vec![10, id];
			BTreeMap::from([(
				id,
				vec![
					LocatedWinProc {
						win_proc: LayoutWinProc::Simple { anchor: 3 },
						control_ids: control_ids.clone(),
					},
					LocatedWinProc {
						win_proc: LayoutWinProc::Hud {
							anchor: 4,
							dimensions: [3.0, 6.0],
						},
						control_ids,
					},
				],
			)])
		};
		assert_eq!(
			result,
			ScaledLayout {
				scrollbars: expected(2),
				sliders: expected(1)
			}
		);
	}

	#[test]
	fn rejects_invalid_layouts() {
		for (class, properties) in [
			("Window", "<prop name=\"Area\"/>"),
			("Window", "<prop name=\"Area\" value=\"1,2,3\"/>"),
			("Window", "<prop name=\"Area\" value=\"1,2,3,x\"/>"),
			("Window", "<prop name=\"ControlID\" value=\"z\"/>"),
			("Slider", "<prop name=\"WinProcs\"/>"),
			("HudLayout", ""),
			("Scrollbar", "<prop name=\"MinThumbSize\" value=\"1.5\"/>"),
			("TableContainer", "<prop name=\"RowHeight\" value=\"-1\"/>"),
			(
				"Scrollbar",
				"<prop name=\"ControlID\" value=\"1\"/><prop name=\"WinProcs\"><object cls=\"SimpleLayout\"/></prop>",
			),
		] {
			assert!(
				scale(class, properties).is_err(),
				"{class} {properties} was accepted"
			);
		}
		assert!(scale_layout(&mut document("<object/>"), 1.5).is_err());
	}

	#[test]
	fn scales_the_hot_spots_of_cursors() {
		let mut cursors = document(
			"<CursorSet><Cursor id=\"0x1\" image=\"hand\" hotx=\"2\" hoty=\"3\"/><Cursor id=\"0x2\"/><Other/></CursorSet>",
		);

		assert_eq!(scale_cursor_set(&mut cursors, 2.0).unwrap(), ["hand"]);
		assert!(
			cursors
				.to_xml()
				.contains("hotx=\"4.000000000\" hoty=\"6.000000000\"")
		);
		assert!(
			scale_cursor_set(&mut document("<Other/>"), 2.0)
				.unwrap()
				.is_empty()
		);
	}
}
