// SPDX-License-Identifier: BSL-1.0
//! The types of fields, methods and variables, as laid out in ECMA-335 II.23.2.

use super::DotNetError;
use super::bytes::{Cursor, size_u32};
use super::metadata::{read_compressed, write_compressed};
use super::tables::{TYPE_DEF_OR_REF, Token};

const FIELD: u8 = 0x06;
const LOCALS: u8 = 0x07;
const METHOD_SPEC: u8 = 0x0A;
const GENERIC: u8 = 0x10;
const SENTINEL: u8 = 0x41;
const MAX_DEPTH: usize = 100;

const POINTER: u8 = 0x0F;
const BY_REFERENCE: u8 = 0x10;
const VALUE_TYPE: u8 = 0x11;
const CLASS: u8 = 0x12;
const TYPE_PARAMETER: u8 = 0x13;
const ARRAY: u8 = 0x14;
const GENERIC_INSTANCE: u8 = 0x15;
const FUNCTION_POINTER: u8 = 0x1B;
const VECTOR: u8 = 0x1D;
const METHOD_PARAMETER: u8 = 0x1E;
const REQUIRED_MODIFIER: u8 = 0x1F;
const OPTIONAL_MODIFIER: u8 = 0x20;
const PINNED: u8 = 0x45;

/// A type which is built into the format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Primitive {
	Void = 0x01,
	Boolean = 0x02,
	Char = 0x03,
	SByte = 0x04,
	Byte = 0x05,
	Int16 = 0x06,
	UInt16 = 0x07,
	Int32 = 0x08,
	UInt32 = 0x09,
	Int64 = 0x0A,
	UInt64 = 0x0B,
	Single = 0x0C,
	Double = 0x0D,
	String = 0x0E,
	TypedReference = 0x16,
	IntPtr = 0x18,
	UIntPtr = 0x19,
	Object = 0x1C,
}

impl Primitive {
	const ALL: [Self; 18] = [
		Self::Void,
		Self::Boolean,
		Self::Char,
		Self::SByte,
		Self::Byte,
		Self::Int16,
		Self::UInt16,
		Self::Int32,
		Self::UInt32,
		Self::Int64,
		Self::UInt64,
		Self::Single,
		Self::Double,
		Self::String,
		Self::TypedReference,
		Self::IntPtr,
		Self::UIntPtr,
		Self::Object,
	];

	fn from_code(code: u8) -> Option<Self> {
		Self::ALL
			.into_iter()
			.find(|primitive| *primitive as u8 == code)
	}
}

/// The type of a field, parameter, variable or return value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TypeSignature {
	Primitive(Primitive),
	Class(Token),
	ValueType(Token),
	Pointer(Box<Self>),
	ByReference(Box<Self>),
	Pinned(Box<Self>),
	Vector(Box<Self>),
	Array {
		element: Box<Self>,
		rank: u32,
		sizes: Vec<u32>,
		lower_bounds: Vec<u32>,
	},
	GenericInstance {
		is_value_type: bool,
		definition: Token,
		arguments: Vec<Self>,
	},
	TypeParameter(u32),
	MethodParameter(u32),
	FunctionPointer(Box<MethodSignature>),
	Modified {
		is_required: bool,
		modifier: Token,
		inner: Box<Self>,
	},
}

/// The calling convention, return type and parameters of a method.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MethodSignature {
	pub flags: u8,
	pub generic_parameter_count: u32,
	pub return_type: TypeSignature,
	pub parameters: Vec<TypeSignature>,
	/// How many parameters are fixed, when variable arguments follow.
	pub sentinel: Option<usize>,
}

impl MethodSignature {
	pub const HAS_THIS: u8 = 0x20;
	const EXPLICIT_THIS: u8 = 0x40;

	#[must_use]
	pub fn has_implicit_this(&self) -> bool {
		self.flags & (Self::HAS_THIS | Self::EXPLICIT_THIS) == Self::HAS_THIS
	}

	/// # Errors
	/// Fails if the signature is malformed.
	pub fn parse(bytes: &[u8]) -> Result<Self, DotNetError> {
		Self::read(&mut Cursor::at(bytes, 0), 0)
	}

	fn read(cursor: &mut Cursor<'_>, depth: usize) -> Result<Self, DotNetError> {
		let flags = cursor.u8()?;
		if matches!(flags & 0x0F, FIELD | LOCALS | METHOD_SPEC) {
			return Err(DotNetError::Invalid("a signature is not that of a method"));
		}
		let generic_parameter_count = if flags & GENERIC != 0 {
			read_compressed(cursor)?
		} else {
			0
		};
		let count = read_compressed(cursor)?;
		let return_type = TypeSignature::read(cursor, depth)?;
		let mut parameters = Vec::new();
		let mut sentinel = None;
		for index in 0..count as usize {
			if cursor.clone().u8()? == SENTINEL {
				cursor.u8()?;
				sentinel = Some(index);
			}
			parameters.push(TypeSignature::read(cursor, depth)?);
		}
		Ok(Self {
			flags,
			generic_parameter_count,
			return_type,
			parameters,
			sentinel,
		})
	}

	/// Replaces every token, such as to use the signature in another assembly.
	///
	/// # Errors
	/// Fails if the replacement of a token does.
	pub fn map_tokens<F>(&mut self, replace: &mut F) -> Result<(), DotNetError>
	where
		F: FnMut(Token) -> Result<Token, DotNetError>,
	{
		self.return_type.map_tokens(replace)?;
		self.parameters
			.iter_mut()
			.try_for_each(|parameter| parameter.map_tokens(replace))
	}

	/// # Errors
	/// Fails if a token cannot be used in a signature.
	pub fn to_bytes(&self) -> Result<Vec<u8>, DotNetError> {
		let mut output = Vec::new();
		self.write(&mut output)?;
		Ok(output)
	}

	fn write(&self, output: &mut Vec<u8>) -> Result<(), DotNetError> {
		output.push(self.flags);
		if self.flags & GENERIC != 0 {
			write_compressed(output, self.generic_parameter_count)?;
		}
		write_compressed(output, size_u32(self.parameters.len())?)?;
		self.return_type.write(output)?;
		for (index, parameter) in self.parameters.iter().enumerate() {
			if self.sentinel == Some(index) {
				output.push(SENTINEL);
			}
			parameter.write(output)?;
		}
		Ok(())
	}
}

fn read_token(cursor: &mut Cursor<'_>) -> Result<Token, DotNetError> {
	TYPE_DEF_OR_REF
		.decode(read_compressed(cursor)?)?
		.ok_or(DotNetError::Invalid("a signature refers to no type"))
}

fn read_list<T>(
	cursor: &mut Cursor<'_>,
	mut read: impl FnMut(&mut Cursor<'_>) -> Result<T, DotNetError>,
) -> Result<Vec<T>, DotNetError> {
	(0..read_compressed(cursor)?)
		.map(|_| read(cursor))
		.collect()
}

fn write_list(output: &mut Vec<u8>, types: &[TypeSignature]) -> Result<(), DotNetError> {
	write_compressed(output, size_u32(types.len())?)?;
	types.iter().try_for_each(|argument| argument.write(output))
}

impl TypeSignature {
	/// Replaces every token, such as to use the signature in another assembly.
	///
	/// # Errors
	/// Fails if the replacement of a token does.
	pub fn map_tokens<F>(&mut self, replace: &mut F) -> Result<(), DotNetError>
	where
		F: FnMut(Token) -> Result<Token, DotNetError>,
	{
		match self {
			Self::Primitive(_) | Self::TypeParameter(_) | Self::MethodParameter(_) => Ok(()),
			Self::Class(token) | Self::ValueType(token) => {
				*token = replace(*token)?;
				Ok(())
			}
			Self::Pointer(inner)
			| Self::ByReference(inner)
			| Self::Pinned(inner)
			| Self::Vector(inner)
			| Self::Array { element: inner, .. } => inner.map_tokens(replace),
			Self::GenericInstance {
				definition,
				arguments,
				..
			} => {
				*definition = replace(*definition)?;
				arguments
					.iter_mut()
					.try_for_each(|argument| argument.map_tokens(replace))
			}
			Self::FunctionPointer(method) => method.map_tokens(replace),
			Self::Modified {
				modifier, inner, ..
			} => {
				*modifier = replace(*modifier)?;
				inner.map_tokens(replace)
			}
		}
	}

	/// Parses a bare type, as used by the type specification table.
	///
	/// # Errors
	/// Fails if the signature is malformed.
	pub fn parse(bytes: &[u8]) -> Result<Self, DotNetError> {
		Self::read(&mut Cursor::at(bytes, 0), 0)
	}

	/// # Errors
	/// Fails if the signature is malformed, or is not that of a field.
	pub fn parse_field(bytes: &[u8]) -> Result<Self, DotNetError> {
		let mut cursor = Cursor::at(bytes, 0);
		if cursor.u8()? != FIELD {
			return Err(DotNetError::Invalid("a signature is not that of a field"));
		}
		Self::read(&mut cursor, 0)
	}

	/// # Errors
	/// Fails if the signature is malformed, or is not that of variables.
	pub fn parse_locals(bytes: &[u8]) -> Result<Vec<Self>, DotNetError> {
		Self::parse_list(bytes, LOCALS)
	}

	/// Parses the arguments given to a generic method.
	///
	/// # Errors
	/// Fails if the signature is malformed, or is not that of a method specification.
	pub fn parse_method_spec(bytes: &[u8]) -> Result<Vec<Self>, DotNetError> {
		Self::parse_list(bytes, METHOD_SPEC)
	}

	fn parse_list(bytes: &[u8], kind: u8) -> Result<Vec<Self>, DotNetError> {
		let mut cursor = Cursor::at(bytes, 0);
		if cursor.u8()? != kind {
			return Err(DotNetError::Invalid("a signature is of the wrong kind"));
		}
		read_list(&mut cursor, |cursor| Self::read(cursor, 0))
	}

	fn read(cursor: &mut Cursor<'_>, depth: usize) -> Result<Self, DotNetError> {
		if depth > MAX_DEPTH {
			return Err(DotNetError::Unsupported("a signature is nested too deeply"));
		}
		let boxed = |cursor: &mut Cursor<'_>| Self::read(cursor, depth + 1).map(Box::new);
		let code = cursor.u8()?;
		if let Some(primitive) = Primitive::from_code(code) {
			return Ok(Self::Primitive(primitive));
		}
		Ok(match code {
			POINTER => Self::Pointer(boxed(cursor)?),
			BY_REFERENCE => Self::ByReference(boxed(cursor)?),
			PINNED => Self::Pinned(boxed(cursor)?),
			VECTOR => Self::Vector(boxed(cursor)?),
			VALUE_TYPE => Self::ValueType(read_token(cursor)?),
			CLASS => Self::Class(read_token(cursor)?),
			TYPE_PARAMETER => Self::TypeParameter(read_compressed(cursor)?),
			METHOD_PARAMETER => Self::MethodParameter(read_compressed(cursor)?),
			ARRAY => Self::Array {
				element: boxed(cursor)?,
				rank: read_compressed(cursor)?,
				sizes: read_list(cursor, read_compressed)?,
				lower_bounds: read_list(cursor, read_compressed)?,
			},
			GENERIC_INSTANCE => Self::GenericInstance {
				is_value_type: match cursor.u8()? {
					VALUE_TYPE => true,
					CLASS => false,
					_ => return Err(DotNetError::Invalid("a generic type is of an unknown kind")),
				},
				definition: read_token(cursor)?,
				arguments: read_list(cursor, |cursor| Self::read(cursor, depth + 1))?,
			},
			FUNCTION_POINTER => {
				Self::FunctionPointer(Box::new(MethodSignature::read(cursor, depth + 1)?))
			}
			REQUIRED_MODIFIER | OPTIONAL_MODIFIER => Self::Modified {
				is_required: code == REQUIRED_MODIFIER,
				modifier: read_token(cursor)?,
				inner: boxed(cursor)?,
			},
			_ => return Err(DotNetError::Invalid("a signature has an unknown type")),
		})
	}

	/// Serialises a bare type.
	///
	/// # Errors
	/// Fails if a token cannot be used in a signature.
	pub fn to_bytes(&self) -> Result<Vec<u8>, DotNetError> {
		let mut output = Vec::new();
		self.write(&mut output)?;
		Ok(output)
	}

	/// Serialises the signature of a field of this type.
	///
	/// # Errors
	/// Fails if a token cannot be used in a signature.
	pub fn to_field_bytes(&self) -> Result<Vec<u8>, DotNetError> {
		let mut output = vec![FIELD];
		self.write(&mut output)?;
		Ok(output)
	}

	/// Serialises the signature of variables of the given types.
	///
	/// # Errors
	/// Fails if a token cannot be used in a signature.
	pub fn locals_to_bytes(types: &[Self]) -> Result<Vec<u8>, DotNetError> {
		let mut output = vec![LOCALS];
		write_list(&mut output, types)?;
		Ok(output)
	}

	/// Serialises the arguments given to a generic method.
	///
	/// # Errors
	/// Fails if a token cannot be used in a signature.
	pub fn method_spec_to_bytes(arguments: &[Self]) -> Result<Vec<u8>, DotNetError> {
		let mut output = vec![METHOD_SPEC];
		write_list(&mut output, arguments)?;
		Ok(output)
	}

	fn write(&self, output: &mut Vec<u8>) -> Result<(), DotNetError> {
		let write_token = |output: &mut Vec<u8>, token: Token| {
			write_compressed(output, TYPE_DEF_OR_REF.encode(token)?)
		};
		let (code, inner) = match self {
			Self::Primitive(primitive) => {
				output.push(*primitive as u8);
				return Ok(());
			}
			Self::Pointer(inner) => (POINTER, inner),
			Self::ByReference(inner) => (BY_REFERENCE, inner),
			Self::Pinned(inner) => (PINNED, inner),
			Self::Vector(inner) => (VECTOR, inner),
			Self::Class(token) => {
				output.push(CLASS);
				return write_token(output, *token);
			}
			Self::ValueType(token) => {
				output.push(VALUE_TYPE);
				return write_token(output, *token);
			}
			Self::TypeParameter(index) => {
				output.push(TYPE_PARAMETER);
				return write_compressed(output, *index);
			}
			Self::MethodParameter(index) => {
				output.push(METHOD_PARAMETER);
				return write_compressed(output, *index);
			}
			Self::Array {
				element,
				rank,
				sizes,
				lower_bounds,
			} => {
				output.push(ARRAY);
				element.write(output)?;
				write_compressed(output, *rank)?;
				for values in [sizes, lower_bounds] {
					write_compressed(output, size_u32(values.len())?)?;
					values
						.iter()
						.try_for_each(|value| write_compressed(output, *value))?;
				}
				return Ok(());
			}
			Self::GenericInstance {
				is_value_type,
				definition,
				arguments,
			} => {
				output.extend_from_slice(&[
					GENERIC_INSTANCE,
					if *is_value_type { VALUE_TYPE } else { CLASS },
				]);
				write_token(output, *definition)?;
				return write_list(output, arguments);
			}
			Self::FunctionPointer(signature) => {
				output.push(FUNCTION_POINTER);
				return signature.write(output);
			}
			Self::Modified {
				is_required,
				modifier,
				inner,
			} => {
				output.push(if *is_required {
					REQUIRED_MODIFIER
				} else {
					OPTIONAL_MODIFIER
				});
				write_token(output, *modifier)?;
				return inner.write(output);
			}
		};
		output.push(code);
		inner.write(output)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::tables::TableId;

	#[test]
	fn method_signatures_round_trip() {
		let list = TypeSignature::GenericInstance {
			is_value_type: false,
			definition: Token::new(TableId::TYPE_REF, 300),
			arguments: vec![
				TypeSignature::MethodParameter(0),
				TypeSignature::TypeParameter(1),
			],
		};
		let grid = TypeSignature::Array {
			element: Box::new(TypeSignature::Primitive(Primitive::Single)),
			rank: 2,
			sizes: vec![4],
			lower_bounds: vec![0, 0],
		};
		let mut signature = MethodSignature {
			flags: MethodSignature::HAS_THIS | GENERIC | 5,
			generic_parameter_count: 1,
			return_type: TypeSignature::Vector(Box::new(list)),
			parameters: vec![
				TypeSignature::ByReference(Box::new(grid)),
				TypeSignature::Pointer(Box::new(TypeSignature::ValueType(Token::new(
					TableId::TYPE_DEF,
					2,
				)))),
				TypeSignature::Modified {
					is_required: true,
					modifier: Token::new(TableId::TYPE_REF, 1),
					inner: Box::new(TypeSignature::Class(Token::new(TableId::TYPE_SPEC, 9))),
				},
			],
			sentinel: Some(2),
		};
		signature
			.parameters
			.push(TypeSignature::FunctionPointer(Box::new(signature.clone())));

		assert_eq!(
			MethodSignature::parse(&signature.to_bytes().unwrap()),
			Ok(signature)
		);
	}

	#[test]
	fn other_signatures_round_trip() {
		let types = Primitive::ALL.map(TypeSignature::Primitive).to_vec();
		let pinned = vec![TypeSignature::Pinned(Box::new(types[0].clone()))];

		assert_eq!(
			TypeSignature::parse_locals(&TypeSignature::locals_to_bytes(&pinned).unwrap()),
			Ok(pinned)
		);
		assert_eq!(
			TypeSignature::parse_method_spec(&TypeSignature::method_spec_to_bytes(&types).unwrap()),
			Ok(types.clone())
		);
		assert_eq!(
			TypeSignature::parse_field(&types[7].to_field_bytes().unwrap()),
			Ok(types[7].clone())
		);
		assert_eq!(
			TypeSignature::parse(&types[7].to_bytes().unwrap()),
			Ok(types[7].clone())
		);
	}

	#[test]
	fn rejects_malformed_signatures() {
		assert!(TypeSignature::parse(&[0x7E]).is_err());
		assert!(TypeSignature::parse(&[CLASS, 0]).is_err());
		assert!(TypeSignature::parse(&[GENERIC_INSTANCE, 1, 4, 0]).is_err());
		assert!(TypeSignature::parse(&vec![POINTER; 100_000]).is_err());
		assert!(TypeSignature::parse_field(&[LOCALS, 8]).is_err());
		assert!(TypeSignature::parse_locals(&[FIELD, 8]).is_err());
		assert!(MethodSignature::parse(&[FIELD, 8]).is_err());
		assert!(MethodSignature::parse(&[0, 0xDF, 0xFF, 0xFF, 0xFF, 1]).is_err());
	}
}
