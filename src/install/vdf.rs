// SPDX-License-Identifier: BSL-1.0
//! Reads Valve's text format for data, in which Steam keeps where games are installed.

use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Value {
	Text(String),
	Table(Table),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Table(Vec<(String, Value)>);

impl Table {
	/// Parses as much as is valid, as Steam itself keeps the files in order.
	pub(super) fn parse(text: &str) -> Self {
		Self::parse_entries(&mut text.chars().peekable())
	}

	fn parse_entries(characters: &mut Peekable<Chars<'_>>) -> Self {
		let mut entries = Vec::new();
		while let Some(Lexeme::Text(key)) = next_lexeme(characters) {
			let value = match next_lexeme(characters) {
				Some(Lexeme::Text(text)) => Value::Text(text),
				Some(Lexeme::Open) => Value::Table(Self::parse_entries(characters)),
				Some(Lexeme::Close) | None => break,
			};
			entries.push((key, value));
		}
		Self(entries)
	}

	fn get(&self, key: &str) -> Option<&Value> {
		self.0
			.iter()
			.find(|(name, _)| name.eq_ignore_ascii_case(key))
			.map(|(_, value)| value)
	}

	pub(super) fn text(&self, key: &str) -> Option<&str> {
		match self.get(key)? {
			Value::Text(text) => Some(text),
			Value::Table(_) => None,
		}
	}

	pub(super) fn table(&self, key: &str) -> Option<&Self> {
		match self.get(key)? {
			Value::Table(table) => Some(table),
			Value::Text(_) => None,
		}
	}

	pub(super) fn tables(&self) -> impl Iterator<Item = &Self> {
		self.0.iter().filter_map(|(_, value)| match value {
			Value::Table(table) => Some(table),
			Value::Text(_) => None,
		})
	}
}

enum Lexeme {
	Text(String),
	Open,
	Close,
}

fn next_lexeme(characters: &mut Peekable<Chars<'_>>) -> Option<Lexeme> {
	loop {
		match characters.next()? {
			'{' => return Some(Lexeme::Open),
			'}' => return Some(Lexeme::Close),
			'"' => return Some(Lexeme::Text(quoted_text(characters))),
			'/' if characters.peek() == Some(&'/') => {
				characters.by_ref().find(|&character| character == '\n');
			}
			character if character.is_whitespace() => {}
			character => {
				let mut text = String::from(character);
				while let Some(next) = characters
					.next_if(|next| !next.is_whitespace() && !matches!(next, '"' | '{' | '}'))
				{
					text.push(next);
				}
				return Some(Lexeme::Text(text));
			}
		}
	}
}

fn quoted_text(characters: &mut Peekable<Chars<'_>>) -> String {
	let mut text = String::new();
	while let Some(character) = characters.next() {
		match character {
			'"' => break,
			'\\' => match characters.next() {
				Some('n') => text.push('\n'),
				Some('t') => text.push('\t'),
				Some(escaped) => text.push(escaped),
				None => break,
			},
			_ => text.push(character),
		}
	}
	text
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn reads_nested_tables_and_escapes() {
		let table = Table::parse(
			"// comment\n\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files\\\\Steam\"\n\t}\n\t\"1\" { path /games \"say\" \"\\\"a\\n\\t\" }\n}",
		);

		let folders = table.table("LibraryFolders").unwrap();
		let paths: Vec<_> = folders.tables().map(|folder| folder.text("path")).collect();

		assert_eq!(paths, [Some("C:\\Program Files\\Steam"), Some("/games")]);
		assert_eq!(folders.table("1").unwrap().text("say"), Some("\"a\n\t"));
		assert_eq!(folders.text("0"), None);
		assert!(folders.table("1").unwrap().table("path").is_none());
	}

	#[test]
	fn keeps_what_precedes_malformed_data() {
		for text in ["a b c", "a b }", "a b \"c", "a b c }", "a b c \"\\"] {
			assert_eq!(Table::parse(text).text("a"), Some("b"), "{text}");
		}
	}
}
