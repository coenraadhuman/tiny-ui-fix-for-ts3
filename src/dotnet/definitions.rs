// SPDX-License-Identifier: BSL-1.0
//! Finding the types, fields and methods which an assembly defines.

use std::collections::HashMap;

use super::DotNetError;
use super::metadata::Metadata;
use super::names::Names;
use super::tables::{TYPE_DEF_OR_REF, TableId, Token};

const TYPE_BASE: usize = 3;
const TYPE_FIELDS: usize = 4;
const TYPE_METHODS: usize = 5;
const FIELD_NAME: usize = 1;

/// Finds definitions by their names, which have the same form as Mono.Cecil's.
#[derive(Debug)]
pub struct Definitions<'a> {
	metadata: &'a Metadata,
	names: Names<'a>,
	types: HashMap<String, Token>,
}

impl<'a> Definitions<'a> {
	/// # Errors
	/// Fails if the metadata is malformed.
	pub fn new(metadata: &'a Metadata) -> Result<Self, DotNetError> {
		let names = Names::new(metadata)?;
		let mut types = HashMap::new();
		for row in 1..=metadata.tables.table(TableId::TYPE_DEF).len() as u32 {
			let token = Token::new(TableId::TYPE_DEF, row);
			let name = names.type_name(token, names.context_of(token)?)?;
			types.entry(name).or_insert(token);
		}
		Ok(Self {
			metadata,
			names,
			types,
		})
	}

	#[must_use]
	pub fn names(&self) -> &Names<'a> {
		&self.names
	}

	/// Finds a type by its full name, where a nested type follows its enclosing type and a slash.
	#[must_use]
	pub fn find_type(&self, name: &str) -> Option<Token> {
		self.types.get(name).copied()
	}

	/// The type which a type extends, unless it is an interface or `System.Object`.
	///
	/// # Errors
	/// Fails if there is no such type.
	pub fn base_of(&self, definition: Token) -> Result<Option<Token>, DotNetError> {
		TYPE_DEF_OR_REF.decode(self.type_row(definition)?[TYPE_BASE])
	}

	/// # Errors
	/// Fails if there is no such type.
	pub fn fields_of(
		&self,
		definition: Token,
	) -> Result<impl Iterator<Item = Token> + use<>, DotNetError> {
		self.members_of(definition, TYPE_FIELDS, TableId::FIELD)
	}

	/// # Errors
	/// Fails if there is no such type.
	pub fn methods_of(
		&self,
		definition: Token,
	) -> Result<impl Iterator<Item = Token> + use<>, DotNetError> {
		self.members_of(definition, TYPE_METHODS, TableId::METHOD_DEF)
	}

	/// Finds a field by the full name of its type and its own name.
	///
	/// # Errors
	/// Fails if the metadata is malformed.
	pub fn find_field(&self, type_name: &str, name: &str) -> Result<Option<Token>, DotNetError> {
		let Some(definition) = self.find_type(type_name) else {
			return Ok(None);
		};
		let fields = self.metadata.tables.table(TableId::FIELD);
		for field in self.fields_of(definition)? {
			let row = fields.row(field.row).ok_or(DotNetError::Truncated)?;
			if self.metadata.string(row[FIELD_NAME])? == name {
				return Ok(Some(field));
			}
		}
		Ok(None)
	}

	/// Finds a method by its full name, such as `System.Void Some.Type::Method(System.Int32)`.
	///
	/// # Errors
	/// Fails if the metadata is malformed.
	pub fn find_method(&self, full_name: &str) -> Result<Option<Token>, DotNetError> {
		let Some((return_type, member)) = full_name.trim().split_once(char::is_whitespace) else {
			return Ok(None);
		};
		let member = member.trim_start();
		let Some(definition) = member
			.split_once("::")
			.and_then(|(type_name, _)| self.find_type(type_name))
		else {
			return Ok(None);
		};
		let expected = format!("{return_type} {member}");
		for method in self.methods_of(definition)? {
			let context = self.names.context_of(method)?;
			if self.names.member_name(method, context)? == expected {
				return Ok(Some(method));
			}
		}
		Ok(None)
	}

	/// Finds a method which an assembly cannot be patched without.
	///
	/// # Errors
	/// Fails if there is no such method, or the metadata is malformed.
	pub fn require_method(&self, full_name: &str) -> Result<Token, DotNetError> {
		self.find_method(full_name)?
			.ok_or(DotNetError::Invalid("a method to patch is missing"))
	}

	/// Finds a field which an assembly cannot be patched without.
	///
	/// # Errors
	/// Fails if there is no such field, or the metadata is malformed.
	pub fn require_field(&self, type_name: &str, name: &str) -> Result<Token, DotNetError> {
		self.find_field(type_name, name)?
			.ok_or(DotNetError::Invalid("a field to patch is missing"))
	}

	fn type_row(&self, definition: Token) -> Result<&'a [u32], DotNetError> {
		self.metadata
			.tables
			.table(definition.table)
			.row(definition.row)
			.filter(|_| definition.table == TableId::TYPE_DEF)
			.ok_or(DotNetError::Invalid("there is no such type"))
	}

	/// The members of a type run from its first one to the first one of the next type.
	fn members_of(
		&self,
		definition: Token,
		column: usize,
		table: TableId,
	) -> Result<impl Iterator<Item = Token> + use<>, DotNetError> {
		let start = self.type_row(definition)?[column];
		let tables = &self.metadata.tables;
		let past_last = tables.table(table).len() as u32 + 1;
		let end = tables
			.table(TableId::TYPE_DEF)
			.row(definition.row + 1)
			.map_or(past_last, |next| next[column].min(past_last));
		Ok((start..end).map(move |row| Token::new(table, row)))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::module::Module;

	fn module() -> Module {
		Module::read(include_bytes!("../../tests/fixtures/Fixture.dll").to_vec()).unwrap()
	}

	#[test]
	fn finds_methods_by_their_full_names() {
		let module = module();
		let definitions = Definitions::new(&module.metadata).unwrap();
		for name in [
			"System.String Fixture.Flow::Name(System.Int32)",
			"System.Int32 Fixture.Flow::Guarded(System.Int32,System.Int32)",
			"System.Single Fixture.Shape::get_Area()",
			"U Fixture.Shape/Nested`1::Convert(System.Func`2<T,U>)",
		] {
			let method = definitions.find_method(name).unwrap().unwrap();
			let context = definitions.names().context_of(method).unwrap();

			assert_eq!(
				definitions.names().member_name(method, context).unwrap(),
				name
			);
		}
		assert_eq!(
			definitions
				.find_method("  System.String \t Fixture.Flow::Name(System.Int32) ")
				.unwrap(),
			definitions
				.find_method("System.String Fixture.Flow::Name(System.Int32)")
				.unwrap(),
		);
	}

	#[test]
	fn finds_nothing_for_names_which_do_not_match_exactly() {
		let module = module();
		let definitions = Definitions::new(&module.metadata).unwrap();
		for name in [
			"",
			"Name",
			"System.String Name",
			"System.Void Fixture.Flow::Name(System.Int32)",
			"System.String Fixture.Flow::Name(System.Int64)",
			"System.String Fixture.Flow::name(System.Int32)",
			"System.String Fixture.Missing::Name(System.Int32)",
		] {
			assert_eq!(definitions.find_method(name).unwrap(), None, "{name}");
		}
		assert_eq!(
			definitions.find_field("Fixture.Shape", "Width").unwrap(),
			None
		);
		assert_eq!(
			definitions.find_field("Fixture.Shapes", "width").unwrap(),
			None
		);
	}

	#[test]
	fn finds_the_members_of_every_type() {
		let module = module();
		let definitions = Definitions::new(&module.metadata).unwrap();
		let names = definitions.names();
		let count = module.metadata.tables.table(TableId::TYPE_DEF).len() as u32;
		let mut fields = 0;
		let mut methods = 0;
		for definition in (1..=count).map(|row| Token::new(TableId::TYPE_DEF, row)) {
			for member in definitions.fields_of(definition).unwrap() {
				assert_eq!(names.declaring_type(member).unwrap(), definition);
				fields += 1;
			}
			for member in definitions.methods_of(definition).unwrap() {
				assert_eq!(names.declaring_type(member).unwrap(), definition);
				methods += 1;
			}
		}
		assert_eq!(fields, module.metadata.tables.table(TableId::FIELD).len());
		assert_eq!(
			methods,
			module.metadata.tables.table(TableId::METHOD_DEF).len()
		);
	}

	#[test]
	fn finds_fields_and_base_types() {
		let module = module();
		let definitions = Definitions::new(&module.metadata).unwrap();
		let names = definitions.names();

		let field = definitions
			.find_field("Fixture.Shape", "width")
			.unwrap()
			.unwrap();
		let context = names
			.context_of(definitions.find_type("Fixture.Shape").unwrap())
			.unwrap();
		assert_eq!(
			names.member_name(field, context).unwrap(),
			"System.Single Fixture.Shape::width"
		);

		let base = |name| {
			definitions
				.base_of(definitions.find_type(name).unwrap())
				.unwrap()
				.map(|base| names.type_name(base, context).unwrap())
		};
		assert_eq!(base("Fixture.Shape").as_deref(), Some("System.Object"));
		assert_eq!(
			base("Fixture.Getter").as_deref(),
			Some("System.MulticastDelegate")
		);
		assert_eq!(base("Fixture.IShape"), None);
		assert!(
			definitions
				.base_of(Token::new(TableId::TYPE_REF, 1))
				.is_err()
		);
	}
}
