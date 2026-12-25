// SPDX-License-Identifier: BSL-1.0
//! The full names of types and members, in the same form as Mono.Cecil's.

use std::collections::HashMap;

use super::DotNetError;
use super::metadata::Metadata;
use super::signature::{MethodSignature, TypeSignature};
use super::tables::{
	MEMBER_REF_PARENT, METHOD_DEF_OR_REF, RESOLUTION_SCOPE, TYPE_OR_METHOD_DEF, TableId, Token,
};

const MAX_NESTING: usize = 100;
const TYPE_DEF_FIELDS: usize = 4;
const TYPE_DEF_METHODS: usize = 5;

/// What the generic parameters in a signature are called.
#[derive(Debug, Clone, Copy, Default)]
pub struct Context<'a> {
	type_parameters: &'a [&'a str],
	method_parameters: &'a [&'a str],
}

/// Looks up names in the metadata it was made from.
#[derive(Debug)]
pub struct Names<'a> {
	metadata: &'a Metadata,
	enclosing_types: HashMap<u32, u32>,
	generic_parameters: HashMap<Token, Vec<&'a str>>,
}

fn missing() -> DotNetError {
	DotNetError::Invalid("a token refers to nothing")
}

impl<'a> Names<'a> {
	/// # Errors
	/// Fails if the metadata is malformed.
	pub fn new(metadata: &'a Metadata) -> Result<Self, DotNetError> {
		let enclosing_types = metadata
			.tables
			.table(TableId::NESTED_CLASS)
			.rows()
			.map(|row| (row[0], row[1]))
			.collect();
		let mut generic_parameters: HashMap<Token, Vec<&str>> = HashMap::new();
		for row in metadata.tables.table(TableId::GENERIC_PARAM).rows() {
			let owner = TYPE_OR_METHOD_DEF.decode(row[2])?.ok_or_else(missing)?;
			generic_parameters
				.entry(owner)
				.or_default()
				.push(metadata.string(row[3])?);
		}
		Ok(Self {
			metadata,
			enclosing_types,
			generic_parameters,
		})
	}

	fn row(&self, token: Token) -> Result<&'a [u32], DotNetError> {
		self.metadata
			.tables
			.table(token.table)
			.row(token.row)
			.ok_or_else(missing)
	}

	fn parameters_of(&self, owner: Token) -> &[&'a str] {
		self.generic_parameters
			.get(&owner)
			.map_or(&[], Vec::as_slice)
	}

	/// The type that declares a method or field of this assembly.
	///
	/// # Errors
	/// Fails if there is no such member.
	pub fn declaring_type(&self, member: Token) -> Result<Token, DotNetError> {
		let column = match member.table {
			TableId::FIELD => TYPE_DEF_FIELDS,
			TableId::METHOD_DEF => TYPE_DEF_METHODS,
			_ => return Err(missing()),
		};
		self.row(member)?;
		let types = self.metadata.tables.table(TableId::TYPE_DEF);
		let (mut start, mut end) = (0, types.len() as u32);
		while start < end {
			let middle = start.midpoint(end) + 1;
			if types
				.row(middle)
				.is_some_and(|row| row[column] <= member.row)
			{
				start = middle;
			} else {
				end = middle - 1;
			}
		}
		if start == 0 {
			Err(missing())
		} else {
			Ok(Token::new(TableId::TYPE_DEF, start))
		}
	}

	/// The full name of a type.
	///
	/// # Errors
	/// Fails if there is no such type, or its signature is malformed.
	pub fn type_name(&self, token: Token, context: Context<'_>) -> Result<String, DotNetError> {
		self.nested_type_name(token, context, 0)
	}

	fn nested_type_name(
		&self,
		token: Token,
		context: Context<'_>,
		depth: usize,
	) -> Result<String, DotNetError> {
		if depth > MAX_NESTING {
			return Err(DotNetError::Invalid("a type contains itself"));
		}
		let row = self.row(token)?;
		let enclosing = match token.table {
			TableId::TYPE_DEF => self
				.enclosing_types
				.get(&token.row)
				.map(|&enclosing| Token::new(TableId::TYPE_DEF, enclosing)),
			TableId::TYPE_REF => RESOLUTION_SCOPE
				.decode(row[0])?
				.filter(|scope| scope.table == TableId::TYPE_REF),
			TableId::TYPE_SPEC => {
				let signature = TypeSignature::parse(self.metadata.blob(row[0])?)?;
				return self.signature_name(&signature, context, depth + 1);
			}
			_ => return Err(missing()),
		};
		let name = self.metadata.string(row[1])?;
		let namespace = self.metadata.string(row[2])?;
		let name = if namespace.is_empty() {
			name.to_owned()
		} else {
			format!("{namespace}.{name}")
		};
		match enclosing {
			Some(enclosing) => Ok(format!(
				"{}/{name}",
				self.nested_type_name(enclosing, context, depth + 1)?
			)),
			None => Ok(name),
		}
	}

	/// The full name of the type in a signature.
	///
	/// # Errors
	/// Fails if it refers to a type which does not exist.
	pub fn signature_type_name(
		&self,
		signature: &TypeSignature,
		context: Context<'_>,
	) -> Result<String, DotNetError> {
		self.signature_name(signature, context, 0)
	}

	fn signature_name(
		&self,
		signature: &TypeSignature,
		context: Context<'_>,
		depth: usize,
	) -> Result<String, DotNetError> {
		let name = |inner: &TypeSignature| self.signature_name(inner, context, depth);
		let parameter = |names: &[&str], index: u32, prefix| {
			names
				.get(index as usize)
				.map_or_else(|| format!("{prefix}{index}"), |&name| name.to_owned())
		};
		Ok(match signature {
			TypeSignature::Primitive(primitive) => format!("System.{primitive:?}"),
			TypeSignature::Class(token) | TypeSignature::ValueType(token) => {
				self.nested_type_name(*token, context, depth)?
			}
			TypeSignature::Pointer(inner) => name(inner)? + "*",
			TypeSignature::ByReference(inner) => name(inner)? + "&",
			TypeSignature::Pinned(inner) => name(inner)?,
			TypeSignature::Vector(inner) => name(inner)? + "[]",
			TypeSignature::Array {
				element,
				rank,
				sizes,
				lower_bounds,
			} => {
				format!(
					"{}[{}]",
					name(element)?,
					array_dimensions(*rank, sizes, lower_bounds)?
				)
			}
			TypeSignature::GenericInstance {
				definition,
				arguments,
				..
			} => {
				let arguments = arguments.iter().map(name).collect::<Result<Vec<_>, _>>()?;
				format!(
					"{}<{}>",
					self.nested_type_name(*definition, context, depth)?,
					arguments.join(",")
				)
			}
			TypeSignature::TypeParameter(index) => parameter(context.type_parameters, *index, "!"),
			TypeSignature::MethodParameter(index) => {
				parameter(context.method_parameters, *index, "!!")
			}
			TypeSignature::FunctionPointer(method) => {
				format!(
					"method {} *{}",
					name(&method.return_type)?,
					self.parameter_list(method, context, depth)?
				)
			}
			TypeSignature::Modified {
				is_required,
				modifier,
				inner,
			} => format!(
				"{} {}({})",
				name(inner)?,
				if *is_required { "modreq" } else { "modopt" },
				self.nested_type_name(*modifier, context, depth)?
			),
		})
	}

	fn parameter_list(
		&self,
		signature: &MethodSignature,
		context: Context<'_>,
		depth: usize,
	) -> Result<String, DotNetError> {
		let mut list = String::from("(");
		for (index, parameter) in signature.parameters.iter().enumerate() {
			if index > 0 {
				list.push(',');
			}
			if signature.sentinel == Some(index) {
				list.push_str("...,");
			}
			list.push_str(&self.signature_name(parameter, context, depth)?);
		}
		list.push(')');
		Ok(list)
	}

	/// The names to use for generic parameters in the code of a method or type of this assembly.
	///
	/// # Errors
	/// Fails if there is no such method or type.
	pub fn context_of(&self, definition: Token) -> Result<Context<'_>, DotNetError> {
		if definition.table == TableId::TYPE_DEF {
			return Ok(Context {
				type_parameters: self.parameters_of(definition),
				method_parameters: &[],
			});
		}
		Ok(Context {
			type_parameters: self.parameters_of(self.declaring_type(definition)?),
			method_parameters: self.parameters_of(definition),
		})
	}

	/// The names to use for generic parameters in the signature of a member.
	///
	/// Arrays have no generic definition: the parameters are those of the code around them.
	fn context_of_member<'b>(
		&'b self,
		member: Token,
		declaring_type: Token,
		context: Context<'b>,
	) -> Result<Context<'b>, DotNetError> {
		let definition = if declaring_type.table == TableId::TYPE_SPEC {
			match TypeSignature::parse(self.metadata.blob(self.row(declaring_type)?[0])?)? {
				TypeSignature::GenericInstance { definition, .. } => definition,
				_ => return Ok(context),
			}
		} else {
			declaring_type
		};
		Ok(Context {
			type_parameters: self.parameters_of(definition),
			method_parameters: self.parameters_of(member),
		})
	}

	/// The full name of a field or method, including its types.
	///
	/// The context is that of the code which refers to the member.
	///
	/// # Errors
	/// Fails if there is no such member, or its signature is malformed.
	pub fn member_name(&self, member: Token, context: Context<'_>) -> Result<String, DotNetError> {
		if member.table == TableId::METHOD_SPEC {
			let row = self.row(member)?;
			let method = METHOD_DEF_OR_REF.decode(row[0])?.ok_or_else(missing)?;
			let arguments = TypeSignature::parse_method_spec(self.metadata.blob(row[1])?)?
				.iter()
				.map(|argument| self.signature_type_name(argument, context))
				.collect::<Result<Vec<_>, _>>()?;
			return self.plain_member_name(method, context, &format!("<{}>", arguments.join(",")));
		}
		self.plain_member_name(member, context, "")
	}

	fn plain_member_name(
		&self,
		member: Token,
		context: Context<'_>,
		arguments: &str,
	) -> Result<String, DotNetError> {
		let row = self.row(member)?;
		let (declaring_type, name, signature) = match member.table {
			TableId::FIELD => (self.declaring_type(member)?, row[1], row[2]),
			TableId::METHOD_DEF => (self.declaring_type(member)?, row[3], row[4]),
			TableId::MEMBER_REF => (
				MEMBER_REF_PARENT.decode(row[0])?.ok_or_else(missing)?,
				row[1],
				row[2],
			),
			_ => return Err(missing()),
		};
		let name = self.metadata.string(name)?;
		let signature = self.metadata.blob(signature)?;
		let own_context = self.context_of_member(member, declaring_type, context)?;
		let declaring_type = match declaring_type.table {
			TableId::MODULE_REF => "<Module>".to_owned(),
			TableId::METHOD_DEF => self.type_name(self.declaring_type(declaring_type)?, context)?,
			_ => self.type_name(declaring_type, context)?,
		};

		if member.table != TableId::METHOD_DEF
			&& let Ok(field) = TypeSignature::parse_field(signature)
		{
			return Ok(format!(
				"{} {declaring_type}::{name}",
				self.signature_type_name(&field, own_context)?
			));
		}
		let signature = MethodSignature::parse(signature)?;
		Ok(format!(
			"{} {declaring_type}::{name}{arguments}{}",
			self.signature_type_name(&signature.return_type, own_context)?,
			self.parameter_list(&signature, own_context, 0)?
		))
	}
}

fn array_dimensions(rank: u32, sizes: &[u32], lower_bounds: &[u32]) -> Result<String, DotNetError> {
	if rank > 1000 {
		return Err(DotNetError::Unsupported("an array has too many dimensions"));
	}
	let dimensions: Vec<String> = (0..rank as usize)
		.map(|index| {
			let lower = lower_bounds.get(index).map(|&bound| decode_signed(bound));
			let upper = sizes
				.get(index)
				.map(|&size| lower.unwrap_or(0) + i64::from(size) - 1);
			match (lower, upper) {
				(None, None) => String::new(),
				_ => format!(
					"{}...{}",
					lower.map(|bound| bound.to_string()).unwrap_or_default(),
					upper.map(|bound| bound.to_string()).unwrap_or_default()
				),
			}
		})
		.collect();
	Ok(dimensions.join(","))
}

/// Undoes the rotation which puts the sign of a compressed integer in its lowest bit.
fn decode_signed(value: u32) -> i64 {
	let magnitude = i64::from(value >> 1);
	if value & 1 == 0 {
		return magnitude;
	}
	match value {
		0..=0x7F => magnitude - 0x40,
		0x80..=0x3FFF => magnitude - 0x2000,
		_ => magnitude - 0x1000_0000,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::module::Module;

	fn module() -> Module {
		Module::read(include_bytes!("../../tests/fixtures/Fixture.dll").to_vec()).unwrap()
	}

	fn names_of(module: &Module, table: TableId) -> Vec<String> {
		let names = Names::new(&module.metadata).unwrap();
		(1..=module.metadata.tables.table(table).len() as u32)
			.map(|row| Token::new(table, row))
			.map(|token| match table {
				TableId::TYPE_DEF | TableId::TYPE_REF | TableId::TYPE_SPEC => {
					names.type_name(token, Context::default()).unwrap()
				}
				_ => names.member_name(token, Context::default()).unwrap(),
			})
			.collect()
	}

	#[test]
	fn names_match_the_form_used_by_cecil() {
		let module = module();
		for (table, name) in [
			(TableId::TYPE_DEF, "Fixture.Shape/Nested`1"),
			(TableId::TYPE_REF, "System.Object"),
			(TableId::FIELD, "Fixture.Getter Fixture.Shape::getScale"),
			(
				TableId::FIELD,
				"System.Collections.Generic.Dictionary`2<System.String,System.Collections.Generic.List`1<T>> \
				Fixture.Shape/Nested`1::map",
			),
			(
				TableId::METHOD_DEF,
				"U Fixture.Shape/Nested`1::Convert(System.Func`2<T,U>)",
			),
			(
				TableId::METHOD_DEF,
				"System.Double Fixture.Flow::Mixed(System.Int32&,System.Double&,System.Int32[0...,0...],System.Object[])",
			),
			(TableId::MEMBER_REF, "!1 System.Func`2<T,U>::Invoke(!0)"),
		] {
			let names = names_of(&module, table);
			let expected = name.replace("<T,U>::", "<!0,!!0>::");
			assert!(
				names.contains(&expected),
				"{expected} is not among {names:#?}"
			);
		}
	}

	#[test]
	fn code_is_named_in_the_context_of_its_method() {
		let module = module();
		let names = Names::new(&module.metadata).unwrap();
		let methods = names_of(&module, TableId::METHOD_DEF);
		let convert = methods
			.iter()
			.position(|name| name.contains("::Convert("))
			.unwrap() as u32
			+ 1;
		let context = names
			.context_of(Token::new(TableId::METHOD_DEF, convert))
			.unwrap();

		let references = (1..=module.metadata.tables.table(TableId::MEMBER_REF).len() as u32)
			.map(|row| {
				names
					.member_name(Token::new(TableId::MEMBER_REF, row), context)
					.unwrap()
			})
			.collect::<Vec<_>>();

		assert!(
			references.contains(&"!1 System.Func`2<T,U>::Invoke(!0)".to_owned()),
			"{references:#?}"
		);
	}

	#[test]
	fn members_of_arrays_use_the_names_of_the_code_around_them() {
		let mut module = module();
		let metadata = &mut module.metadata;
		// !!0[,] and `void (int, int, !!0)`
		let array = metadata.add_blob(&[0x14, 0x1E, 0, 2, 0, 0]).unwrap();
		let signature = metadata.add_blob(&[0x20, 3, 1, 8, 8, 0x1E, 0]).unwrap();
		let name = metadata.add_string("Set").unwrap();
		let array = metadata
			.tables
			.add_row(TableId::TYPE_SPEC, &[array])
			.unwrap();
		let parent = MEMBER_REF_PARENT.encode(array).unwrap();
		let setter = metadata
			.tables
			.add_row(TableId::MEMBER_REF, &[parent, name, signature])
			.unwrap();
		let names = Names::new(&module.metadata).unwrap();
		let context = Context {
			type_parameters: &[],
			method_parameters: &["T"],
		};

		assert_eq!(
			names.member_name(setter, context).unwrap(),
			"System.Void T[,]::Set(System.Int32,System.Int32,T)"
		);
	}

	#[test]
	fn rejects_tokens_which_refer_to_nothing() {
		let module = module();
		let names = Names::new(&module.metadata).unwrap();
		for table in (0..=0x2C).map(TableId) {
			let token = Token::new(table, 0xFF_FFFF);
			assert!(names.type_name(token, Context::default()).is_err());
			assert!(names.member_name(token, Context::default()).is_err());
			assert!(names.declaring_type(token).is_err());
		}
	}

	#[test]
	fn formats_the_bounds_of_arrays() {
		assert_eq!(array_dimensions(2, &[], &[]).unwrap(), ",");
		assert_eq!(
			array_dimensions(2, &[3], &[2, 0x7F]).unwrap(),
			"1...3,-1..."
		);
	}
}
