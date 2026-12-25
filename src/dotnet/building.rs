// SPDX-License-Identifier: BSL-1.0
//! Adding of types and members to an assembly.
//!
//! Members are stored in the order of their types, so all members of a type have to be added
//! before the next type is.

use super::DotNetError;
use super::metadata::Metadata;
use super::method_body::{MethodBody, Operand};
use super::opcode::OpCode;
use super::signature::{MethodSignature, Primitive, TypeSignature};
use super::tables::{TYPE_DEF_OR_REF, TableId, Token};

/// The name of the assembly which every other one refers to.
pub const CORE_LIBRARY: &str = "mscorlib";

const PUBLIC: u32 = 0x1;
const NESTED_PUBLIC: u32 = 0x2;
const ABSTRACT: u32 = 0x80;
pub const SEALED: u32 = 0x100;
pub const BEFORE_FIELD_INIT: u32 = 0x10_0000;
/// The flags of a class which only has static members.
pub const STATIC_CLASS: u32 = PUBLIC | ABSTRACT | SEALED | BEFORE_FIELD_INIT;

pub const FIELD_PUBLIC_STATIC: u32 = 0x16;

const METHOD_PRIVATE: u32 = 0x1;
const METHOD_PUBLIC: u32 = 0x6;
const METHOD_STATIC: u32 = 0x10;
const METHOD_VIRTUAL: u32 = 0x40;
pub const METHOD_HIDE_BY_SIG: u32 = 0x80;
const METHOD_NEW_SLOT: u32 = 0x100;
const METHOD_SPECIAL_NAME: u32 = 0x800 | 0x1000;
pub const CONSTRUCTOR: u32 = METHOD_PUBLIC | METHOD_HIDE_BY_SIG | METHOD_SPECIAL_NAME;
pub const STATIC_CONSTRUCTOR: u32 =
	METHOD_PRIVATE | METHOD_STATIC | METHOD_HIDE_BY_SIG | METHOD_SPECIAL_NAME;
pub const METHOD_PUBLIC_STATIC: u32 = METHOD_PUBLIC | METHOD_STATIC;
const DELEGATE_METHOD: u32 = METHOD_PUBLIC | METHOD_VIRTUAL | METHOD_HIDE_BY_SIG | METHOD_NEW_SLOT;

/// How the code of a method is provided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Implementation {
	Code = 0,
	Runtime = 3,
}

pub const VOID: TypeSignature = TypeSignature::Primitive(Primitive::Void);
pub const BOOLEAN: TypeSignature = TypeSignature::Primitive(Primitive::Boolean);
pub const BYTE: TypeSignature = TypeSignature::Primitive(Primitive::Byte);
pub const INT32: TypeSignature = TypeSignature::Primitive(Primitive::Int32);
pub const UINT32: TypeSignature = TypeSignature::Primitive(Primitive::UInt32);
pub const SINGLE: TypeSignature = TypeSignature::Primitive(Primitive::Single);
pub const OBJECT: TypeSignature = TypeSignature::Primitive(Primitive::Object);
const INT_PTR: TypeSignature = TypeSignature::Primitive(Primitive::IntPtr);

/// A parameter's type and name, which may be empty.
pub type Parameter<'a> = (TypeSignature, &'a str);

/// A type whose instances are functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delegate {
	pub class: Token,
	pub constructor: Token,
	pub invoke: Token,
}

/// Instructions with their operands.
pub type Code = Vec<(OpCode, Operand)>;

/// An instruction without an operand.
#[must_use]
pub fn plain(opcode: OpCode) -> (OpCode, Operand) {
	(opcode, Operand::None)
}

/// An instruction about a type or member.
#[must_use]
pub fn about(opcode: OpCode, token: Token) -> (OpCode, Operand) {
	(opcode, Operand::Token(token))
}

/// An instruction about a parameter or local variable.
#[must_use]
pub fn of_variable(opcode: OpCode, number: u16) -> (OpCode, Operand) {
	(opcode, Operand::Variable(number))
}

/// Serialises the signature of a method which is not generic.
///
/// # Errors
/// Fails if a token cannot be used in a signature.
pub fn method_signature(
	is_static: bool,
	return_type: TypeSignature,
	parameters: Vec<TypeSignature>,
) -> Result<Vec<u8>, DotNetError> {
	MethodSignature {
		flags: if is_static {
			0
		} else {
			MethodSignature::HAS_THIS
		},
		generic_parameter_count: 0,
		return_type,
		parameters,
		sentinel: None,
	}
	.to_bytes()
}

impl Metadata {
	fn next_row(&self, table: TableId) -> u32 {
		self.tables.table(table).len() as u32 + 1
	}

	/// The token which the type that is added after so many others will have.
	#[must_use]
	pub fn future_type(&self, types_before: u32) -> Token {
		Token::new(
			TableId::TYPE_DEF,
			self.next_row(TableId::TYPE_DEF) + types_before,
		)
	}

	/// Finds the reference to the assembly which every other one refers to.
	///
	/// # Errors
	/// Fails if there is none.
	pub fn core_library(&self) -> Result<Token, DotNetError> {
		self.find_assembly_reference(CORE_LIBRARY)?
			.ok_or(DotNetError::Unsupported(
				"the assembly does not use mscorlib",
			))
	}

	/// Gets the string of a namespace, which has to be the one that its other types use.
	///
	/// Mono looks types up by the position of that string, so a copy would hide the other types.
	fn namespace(&mut self, name: &str) -> Result<u32, DotNetError> {
		if name.is_empty() {
			return Ok(0);
		}
		for row in self.tables.table(TableId::TYPE_DEF).rows() {
			if self.string(row[2])? == name {
				return Ok(row[2]);
			}
		}
		self.add_string(name)
	}

	/// Adds a type.
	///
	/// # Errors
	/// Fails if the base cannot be one, or the assembly would be too large.
	pub fn add_type(
		&mut self,
		flags: u32,
		namespace: &str,
		name: &str,
		base: Token,
	) -> Result<Token, DotNetError> {
		let row = [
			flags,
			self.add_string(name)?,
			self.namespace(namespace)?,
			TYPE_DEF_OR_REF.encode(base)?,
			self.next_row(TableId::FIELD),
			self.next_row(TableId::METHOD_DEF),
		];
		self.tables.add_row(TableId::TYPE_DEF, &row)
	}

	/// Adds a type which is a member of another.
	///
	/// # Errors
	/// Fails if the base cannot be one, or the assembly would be too large.
	pub fn add_nested_type(
		&mut self,
		enclosing: Token,
		flags: u32,
		name: &str,
		base: Token,
	) -> Result<Token, DotNetError> {
		let nested = self.add_type(flags, "", name, base)?;
		self.tables
			.add_row(TableId::NESTED_CLASS, &[nested.row, enclosing.row])?;
		Ok(nested)
	}

	/// Adds a field to the type which was added last.
	///
	/// # Errors
	/// Fails if the type of the field is invalid, or the assembly would be too large.
	pub fn add_field(
		&mut self,
		flags: u32,
		name: &str,
		class: &TypeSignature,
	) -> Result<Token, DotNetError> {
		let signature = class.to_field_bytes()?;
		let row = [flags, self.add_string(name)?, self.add_blob(&signature)?];
		self.tables.add_row(TableId::FIELD, &row)
	}

	/// Adds a method to the type which was added last. Its code still has to be set.
	///
	/// # Errors
	/// Fails if the signature is invalid, or the assembly would be too large.
	pub fn add_method(
		&mut self,
		flags: u32,
		name: &str,
		return_type: TypeSignature,
		parameters: &[Parameter<'_>],
	) -> Result<Token, DotNetError> {
		self.add_method_row(flags, Implementation::Code, name, return_type, parameters)
	}

	fn add_method_row(
		&mut self,
		flags: u32,
		implementation: Implementation,
		name: &str,
		return_type: TypeSignature,
		parameters: &[Parameter<'_>],
	) -> Result<Token, DotNetError> {
		let signature = method_signature(
			flags & METHOD_STATIC != 0,
			return_type,
			parameters.iter().map(|(kind, _)| kind.clone()).collect(),
		)?;
		let row = [
			0,
			implementation as u32,
			flags,
			self.add_string(name)?,
			self.add_blob(&signature)?,
			self.next_row(TableId::PARAM),
		];
		for (sequence, (_, name)) in (1..).zip(parameters) {
			let name = self.add_string(name)?;
			self.tables.add_row(TableId::PARAM, &[0, sequence, name])?;
		}
		self.tables.add_row(TableId::METHOD_DEF, &row)
	}

	/// Adds a public delegate which is a member of another type.
	///
	/// # Errors
	/// Fails if the assembly does not use the core library, or would be too large.
	pub fn add_delegate(
		&mut self,
		enclosing: Token,
		name: &str,
		return_type: &TypeSignature,
		parameters: &[Parameter<'_>],
	) -> Result<Delegate, DotNetError> {
		let core_library = self.core_library()?;
		let base = self.reference_type(core_library, "System", "MulticastDelegate")?;
		let callback = self.reference_type(core_library, "System", "AsyncCallback")?;
		let result =
			TypeSignature::Class(self.reference_type(core_library, "System", "IAsyncResult")?);
		let class = self.add_nested_type(enclosing, NESTED_PUBLIC | SEALED, name, base)?;
		let mut add = |flags, name, return_type, parameters: &[Parameter<'_>]| {
			self.add_method_row(
				flags,
				Implementation::Runtime,
				name,
				return_type,
				parameters,
			)
		};
		let constructor = add(
			CONSTRUCTOR,
			".ctor",
			VOID,
			&[(OBJECT, "object"), (INT_PTR, "method")],
		)?;
		let invoke = add(DELEGATE_METHOD, "Invoke", return_type.clone(), parameters)?;
		let mut begin = parameters.to_vec();
		begin.extend([
			(TypeSignature::Class(callback), "callback"),
			(OBJECT, "object"),
		]);
		add(DELEGATE_METHOD, "BeginInvoke", result.clone(), &begin)?;
		add(
			DELEGATE_METHOD,
			"EndInvoke",
			return_type.clone(),
			&[(result, "result")],
		)?;
		Ok(Delegate {
			class,
			constructor,
			invoke,
		})
	}
}

impl MethodBody {
	/// Makes a body from code without branches.
	///
	/// # Errors
	/// Fails if the code is invalid.
	pub fn from_code(
		metadata: &Metadata,
		code: impl IntoIterator<Item = (OpCode, Operand)>,
	) -> Result<Self, DotNetError> {
		let mut body = Self::new(0);
		body.append(code);
		body.max_stack = body.required_stack(metadata)?;
		Ok(body)
	}

	/// Adds code to the end.
	pub fn append(&mut self, code: impl IntoIterator<Item = (OpCode, Operand)>) {
		self.insert(self.instructions.len(), code);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::definitions::Definitions;
	use crate::dotnet::module::Module;

	#[test]
	fn types_of_one_namespace_share_its_string() {
		let bytes = include_bytes!("../../assets/TinyUIFixForTS3CoreBridge.dll").to_vec();
		let metadata = &mut Module::read(bytes).unwrap().metadata;
		let row = |metadata: &Metadata, row| {
			metadata.tables.table(TableId::TYPE_DEF).row(row).unwrap()[2]
		};
		let existing = row(metadata, 2);
		let namespace = metadata.string(existing).unwrap().to_owned();
		assert_ne!(namespace, "");
		let object = metadata.core_library().unwrap();
		let object = metadata.reference_type(object, "System", "Object").unwrap();

		let mut add = |namespace: &str| {
			let class = metadata
				.add_type(STATIC_CLASS, namespace, "New", object)
				.unwrap();
			row(metadata, class.row)
		};

		assert_eq!(add(&namespace), existing);
		assert_eq!(add("Another"), add("Another"));
		assert_eq!(add(""), 0);
	}

	#[test]
	fn begin_invoke_takes_the_parameters_before_the_callback() {
		let bytes = include_bytes!("../../assets/TinyUIFixForTS3CoreBridge.dll").to_vec();
		let mut module = Module::read(bytes).unwrap();
		let metadata = &mut module.metadata;
		let object = metadata.core_library().unwrap();
		let object = metadata.reference_type(object, "System", "Object").unwrap();
		let nested = metadata.future_type(1);
		let class = metadata
			.add_type(STATIC_CLASS, "Some", "Where", object)
			.unwrap();
		let parameters = [
			(UINT32, "id"),
			(TypeSignature::ByReference(Box::new(OBJECT)), ""),
		];

		let delegate = metadata
			.add_delegate(class, "Hook", &SINGLE, &parameters)
			.unwrap();

		assert_eq!(delegate.class, nested);
		let module = Module::read(module.write().unwrap()).unwrap();
		let definitions = Definitions::new(&module.metadata).unwrap();
		for method in [
			"System.Single Some.Where/Hook::Invoke(System.UInt32,System.Object&)",
			"System.IAsyncResult Some.Where/Hook::BeginInvoke(System.UInt32,System.Object&,System.AsyncCallback,System.Object)",
			"System.Single Some.Where/Hook::EndInvoke(System.IAsyncResult)",
		] {
			assert!(
				definitions.find_method(method).unwrap().is_some(),
				"{method}"
			);
		}
	}
}
