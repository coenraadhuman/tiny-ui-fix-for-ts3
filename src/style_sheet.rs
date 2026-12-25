// SPDX-License-Identifier: BSL-1.0
//! Scaling of the game's CSS-like text style sheets (`_CSS` resources).
//!
//! Everything that is not a font size or line spacing is passed through untouched.

use crate::layout::format_value;

const FONT_SIZE: &str = "font-size";
const LINE_SPACING: &str = "line-spacing";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
	Outside,
	Property,
	BeforeValue,
	Value,
}

fn is_whitespace(byte: u8) -> bool {
	matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0C)
}

/// The end of a comment or string starting at `start`, or `None` when it is never closed.
fn end_of_comment(css: &[u8], start: usize) -> Option<usize> {
	let mut index = start + 1;
	match css.get(index)? {
		b'/' => css[index + 1..]
			.iter()
			.position(|byte| matches!(byte, b'\n' | b'\r' | 0x0C))
			.map(|length| index + length + 2),
		b'*' => loop {
			index += 1;
			if *css.get(index)? == b'*' {
				index += 1;
				if *css.get(index)? == b'/' {
					return Some(index + 1);
				}
			}
		},
		_ => Some(index),
	}
}

fn end_of_string(css: &[u8], start: usize) -> Option<usize> {
	let mut index = start + 1;
	loop {
		match css.get(index)? {
			b'\\' => index += 2,
			b'"' => return Some(index + 1),
			_ => index += 1,
		}
	}
}

/// Splits a value into its leading number, its unit, and what follows on the same line.
fn split_value(value: &str) -> Option<(&str, &str, &str)> {
	let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
	let whole = digits(value);
	let fraction = value[whole..].strip_prefix('.').map_or(0, digits);
	let number = match (whole, fraction) {
		(0, 0) => return None,
		(_, 0) => whole,
		_ => whole + 1 + fraction,
	};
	let (number, rest) = value.split_at(number);
	let unit = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
	let (unit, rest) = rest.split_at(unit);
	Some((number, unit, rest.split('\n').next().unwrap_or_default()))
}

fn scale_declaration(property: &str, value: &str, multiplier: f32) -> Option<String> {
	// The original compares only as many characters as the property has, so prefixes match too.
	let is_font_size = FONT_SIZE.starts_with(property);
	if !is_font_size && !LINE_SPACING.starts_with(property) {
		return None;
	}
	let (number, unit, rest) = split_value(value)?;
	let scaled = format_value(number.parse::<f32>().ok()? * multiplier);
	let rest = if is_font_size { rest } else { "" };
	Some(format!("{scaled}{unit}{rest}"))
}

/// Scales the font sizes and line spacings of a style sheet.
#[must_use]
pub fn scale_style_sheet(css: &str, multiplier: f32) -> String {
	let bytes = css.as_bytes();
	let mut output = String::with_capacity(css.len() + 1024);
	let mut copied = 0;
	let mut index = 0;
	let mut depth = 0_usize;
	let mut stage = Stage::Outside;
	let mut property = 0..0;
	let mut value = 0..0;

	while let Some(&byte) = bytes.get(index) {
		let end = match byte {
			b'/' => end_of_comment(bytes, index),
			b'"' => end_of_string(bytes, index),
			b'\\' => None,
			_ => Some(index + 1),
		};
		let Some(end) = end else { break };

		match byte {
			b'/' | b'"' => {}
			_ if is_whitespace(byte) => {}
			b'{' => depth += 1,
			b'}' | b';' if byte == b'}' || depth > 0 => {
				if byte == b'}' {
					depth = depth.saturating_sub(1);
				}
				if stage == Stage::Value
					&& let Some(scaled) =
						scale_declaration(&css[property.clone()], &css[value.clone()], multiplier)
				{
					output.push_str(&css[copied..value.start]);
					output.push_str(&scaled);
					copied = value.end;
				}
				stage = Stage::Outside;
			}
			_ if depth == 0 => {}
			b':' => stage = Stage::BeforeValue,
			_ => match stage {
				Stage::Outside => {
					stage = Stage::Property;
					property = index..end;
				}
				Stage::Property => property.end = end,
				Stage::BeforeValue => {
					stage = Stage::Value;
					value = index..end;
				}
				Stage::Value => value.end = end,
			},
		}
		index = end;
	}
	output.push_str(&css[copied..]);
	output
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn scales_only_font_sizes_and_line_spacings() {
		assert_eq!(
			scale_style_sheet(
				"a { font-size: 12px; line-spacing : .5; color: 7 }\nb{font-size:2 pt}",
				1.5
			),
			"a { font-size: 18.000000000px; line-spacing : 0.750000000; color: 7 }\nb{font-size:3.000000000 pt}"
		);
	}

	#[test]
	fn passes_through_comments_strings_and_escapes() {
		for css in [
			"a { /* font-size: 1; */ b: \"font-size: 1; \\\" }\"; }",
			"a { // font-size: 1;\n }",
			"font-size: 1;",
			"a { font-size: large; }",
			"a { \\ font-size: 1; }",
			"a { font-size: 1 /* unclosed ; }",
			"a { font-size: 1",
		] {
			assert_eq!(scale_style_sheet(css, 2.0), css);
		}
	}

	#[test]
	fn keeps_what_follows_a_font_size_but_not_a_line_spacing() {
		assert_eq!(
			scale_style_sheet("a{font-size:1px é;line-spacing:1px b;}", 2.0),
			"a{font-size:2.000000000px é;line-spacing:2.000000000px;}"
		);
	}
}
