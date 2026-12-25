// SPDX-License-Identifier: BSL-1.0
//! The type which is added to patched assemblies, through which they ask for the scales.
//!
//! It is equivalent to this, so that a patched assembly works without the mod's own assembly:
//!
//! ```csharp
//! public static class TinyUIFixForTS3Integration
//! {
//!     public delegate float FloatGetter ();
//!     public static FloatGetter getUIScale = () => 1f;
//!     public static FloatGetter getCursorScale = () => 1f;
//! }
//! ```

use super::DotNetError;
use super::definitions::Definitions;
use super::metadata::Metadata;
use super::method_body::{MethodBody, Operand};
use super::module::Module;
use super::opcode::OpCode;
use super::signature::{MethodSignature, Primitive, TypeSignature};
use super::tables::{CUSTOM_ATTRIBUTE_TYPE, HAS_CUSTOM_ATTRIBUTE, TYPE_DEF_OR_REF, TableId, Token};

const CORE_LIBRARY: &str = "mscorlib";
const TYPE_NAME: &str = "TinyUIFixForTS3Integration";
const EMPTY_ATTRIBUTE: [u8; 4] = [1, 0, 0, 0];

const PUBLIC: u32 = 0x1;
const NESTED_PUBLIC: u32 = 0x2;
const NESTED_PRIVATE: u32 = 0x3;
const ABSTRACT: u32 = 0x80;
const SEALED: u32 = 0x100;
const SERIALIZABLE: u32 = 0x2000;
const BEFORE_FIELD_INIT: u32 = 0x10_0000;

const FIELD_PUBLIC_STATIC: u32 = 0x16;
const FIELD_INIT_ONLY: u32 = 0x20;

const METHOD_ASSEMBLY: u32 = 0x3;
const METHOD_PRIVATE: u32 = 0x1;
const METHOD_PUBLIC: u32 = 0x6;
const METHOD_STATIC: u32 = 0x10;
const METHOD_VIRTUAL: u32 = 0x40;
const METHOD_HIDE_BY_SIG: u32 = 0x80;
const METHOD_NEW_SLOT: u32 = 0x100;
const METHOD_SPECIAL_NAME: u32 = 0x800 | 0x1000;
const CONSTRUCTOR: u32 = METHOD_PUBLIC | METHOD_HIDE_BY_SIG | METHOD_SPECIAL_NAME;
const STATIC_CONSTRUCTOR: u32 =
	METHOD_PRIVATE | METHOD_STATIC | METHOD_HIDE_BY_SIG | METHOD_SPECIAL_NAME;
const DELEGATE_METHOD: u32 = METHOD_PUBLIC | METHOD_VIRTUAL | METHOD_HIDE_BY_SIG | METHOD_NEW_SLOT;

const IMPLEMENTED_IN_IL: u32 = 0;
const IMPLEMENTED_BY_RUNTIME: u32 = 3;

const VOID: TypeSignature = TypeSignature::Primitive(Primitive::Void);
const SINGLE: TypeSignature = TypeSignature::Primitive(Primitive::Single);
const OBJECT: TypeSignature = TypeSignature::Primitive(Primitive::Object);
const INT_PTR: TypeSignature = TypeSignature::Primitive(Primitive::IntPtr);

/// The parts of the added type which patches use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntegrationType {
	pub get_ui_scale: Token,
	pub get_cursor_scale: Token,
	/// The method which calls the function in either of the fields.
	pub invoke: Token,
}

fn next_row(metadata: &Metadata, table: TableId) -> u32 {
	metadata.tables.table(table).len() as u32 + 1
}

fn add_type(
	metadata: &mut Metadata,
	flags: u32,
	namespace: &str,
	name: &str,
	base: Token,
) -> Result<Token, DotNetError> {
	let row = [
		flags,
		metadata.add_string(name)?,
		metadata.add_string(namespace)?,
		TYPE_DEF_OR_REF.encode(base)?,
		next_row(metadata, TableId::FIELD),
		next_row(metadata, TableId::METHOD_DEF),
	];
	metadata.tables.add_row(TableId::TYPE_DEF, &row)
}

fn add_nested_type(
	metadata: &mut Metadata,
	enclosing: Token,
	flags: u32,
	name: &str,
	base: Token,
) -> Result<Token, DotNetError> {
	let nested = add_type(metadata, flags, "", name, base)?;
	metadata
		.tables
		.add_row(TableId::NESTED_CLASS, &[nested.row, enclosing.row])?;
	Ok(nested)
}

fn add_field(
	metadata: &mut Metadata,
	flags: u32,
	name: &str,
	class: Token,
) -> Result<Token, DotNetError> {
	let signature = TypeSignature::Class(class).to_field_bytes()?;
	let row = [
		flags,
		metadata.add_string(name)?,
		metadata.add_blob(&signature)?,
	];
	metadata.tables.add_row(TableId::FIELD, &row)
}

fn signature_of(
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

/// Adds a method to the type which was added last.
fn add_method(
	metadata: &mut Metadata,
	flags: u32,
	implementation: u32,
	name: &str,
	return_type: TypeSignature,
	parameters: &[(TypeSignature, &str)],
) -> Result<Token, DotNetError> {
	let signature = signature_of(
		flags & METHOD_STATIC != 0,
		return_type,
		parameters.iter().map(|(kind, _)| kind.clone()).collect(),
	)?;
	let row = [
		0,
		implementation,
		flags,
		metadata.add_string(name)?,
		metadata.add_blob(&signature)?,
		next_row(metadata, TableId::PARAM),
	];
	for (sequence, (_, name)) in (1..).zip(parameters) {
		let name = metadata.add_string(name)?;
		metadata
			.tables
			.add_row(TableId::PARAM, &[0, sequence, name])?;
	}
	metadata.tables.add_row(TableId::METHOD_DEF, &row)
}

fn assemble(metadata: &Metadata, code: &[(OpCode, Operand)]) -> Result<MethodBody, DotNetError> {
	let mut body = MethodBody::new(0);
	for (opcode, operand) in code {
		let instruction = body.instruction(*opcode, operand.clone());
		body.instructions.push(instruction);
	}
	body.max_stack = body.required_stack(metadata)?;
	Ok(body)
}

struct Delegate {
	class: Token,
	constructor: Token,
	invoke: Token,
}

fn add_float_getter(
	metadata: &mut Metadata,
	enclosing: Token,
	core_library: Token,
) -> Result<Delegate, DotNetError> {
	let base = metadata.reference_type(core_library, "System", "MulticastDelegate")?;
	let callback = metadata.reference_type(core_library, "System", "AsyncCallback")?;
	let result = metadata.reference_type(core_library, "System", "IAsyncResult")?;
	let class = add_nested_type(
		metadata,
		enclosing,
		NESTED_PUBLIC | SEALED,
		"FloatGetter",
		base,
	)?;
	let constructor = add_method(
		metadata,
		CONSTRUCTOR,
		IMPLEMENTED_BY_RUNTIME,
		".ctor",
		VOID,
		&[(OBJECT, "object"), (INT_PTR, "method")],
	)?;
	let invoke = add_method(
		metadata,
		DELEGATE_METHOD,
		IMPLEMENTED_BY_RUNTIME,
		"Invoke",
		SINGLE,
		&[],
	)?;
	add_method(
		metadata,
		DELEGATE_METHOD,
		IMPLEMENTED_BY_RUNTIME,
		"BeginInvoke",
		TypeSignature::Class(result),
		&[
			(TypeSignature::Class(callback), "callback"),
			(OBJECT, "object"),
		],
	)?;
	add_method(
		metadata,
		DELEGATE_METHOD,
		IMPLEMENTED_BY_RUNTIME,
		"EndInvoke",
		SINGLE,
		&[(TypeSignature::Class(result), "result")],
	)?;
	Ok(Delegate {
		class,
		constructor,
		invoke,
	})
}

impl Module {
	/// Gets the type through which patched code asks for the scales, which is added if there is none.
	///
	/// # Errors
	/// Fails if the assembly does not use the core library, or would be too large.
	pub fn integration_type(&mut self, namespace: &str) -> Result<IntegrationType, DotNetError> {
		let definitions = Definitions::new(&self.metadata)?;
		let name = format!("{namespace}.{TYPE_NAME}");
		if let (Some(get_ui_scale), Some(get_cursor_scale), Some(invoke)) = (
			definitions.find_field(&name, "getUIScale")?,
			definitions.find_field(&name, "getCursorScale")?,
			definitions.find_method(&format!("System.Single {name}/FloatGetter::Invoke()"))?,
		) {
			return Ok(IntegrationType {
				get_ui_scale,
				get_cursor_scale,
				invoke,
			});
		}
		self.add_integration_type(namespace)
	}

	/// Adds the type through which patched code asks for the scales.
	///
	/// # Errors
	/// Fails if the assembly does not use the core library, or would be too large.
	pub fn add_integration_type(
		&mut self,
		namespace: &str,
	) -> Result<IntegrationType, DotNetError> {
		let metadata = &mut self.metadata;
		let core_library =
			metadata
				.find_assembly_reference(CORE_LIBRARY)?
				.ok_or(DotNetError::Unsupported(
					"the assembly does not use mscorlib",
				))?;
		let object = metadata.reference_type(core_library, "System", "Object")?;
		let default_constructor = signature_of(false, VOID, Vec::new())?;
		let object_constructor =
			metadata.reference_member(object, ".ctor", &default_constructor)?;
		let attribute = metadata.reference_type(
			core_library,
			"System.Runtime.CompilerServices",
			"CompilerGeneratedAttribute",
		)?;
		let attribute_constructor =
			metadata.reference_member(attribute, ".ctor", &default_constructor)?;

		let class = add_type(
			metadata,
			PUBLIC | ABSTRACT | SEALED | BEFORE_FIELD_INIT,
			namespace,
			TYPE_NAME,
			object,
		)?;
		// Members are stored in the order of their types, so these fields come before the type of their values.
		let getter_class = Token::new(TableId::TYPE_DEF, class.row + 1);
		let get_ui_scale = add_field(metadata, FIELD_PUBLIC_STATIC, "getUIScale", getter_class)?;
		let get_cursor_scale = add_field(
			metadata,
			FIELD_PUBLIC_STATIC,
			"getCursorScale",
			getter_class,
		)?;
		let initialiser = add_method(
			metadata,
			STATIC_CONSTRUCTOR,
			IMPLEMENTED_IN_IL,
			".cctor",
			VOID,
			&[],
		)?;

		let getter = add_float_getter(metadata, class, core_library)?;
		debug_assert_eq!(getter.class, getter_class);

		let closure = add_nested_type(
			metadata,
			class,
			NESTED_PRIVATE | SEALED | SERIALIZABLE | BEFORE_FIELD_INIT,
			"<>c",
			object,
		)?;
		let attribute_row = [
			HAS_CUSTOM_ATTRIBUTE.encode(closure)?,
			CUSTOM_ATTRIBUTE_TYPE.encode(attribute_constructor)?,
			metadata.add_blob(&EMPTY_ATTRIBUTE)?,
		];
		metadata
			.tables
			.add_row(TableId::CUSTOM_ATTRIBUTE, &attribute_row)?;
		let instance = add_field(
			metadata,
			FIELD_PUBLIC_STATIC | FIELD_INIT_ONLY,
			"<>9",
			closure,
		)?;
		let mut closure_method = |flags, name, return_type| {
			add_method(metadata, flags, IMPLEMENTED_IN_IL, name, return_type, &[])
		};
		let constructor = closure_method(CONSTRUCTOR, ".ctor", VOID)?;
		let closure_initialiser = closure_method(STATIC_CONSTRUCTOR, ".cctor", VOID)?;
		let default_flags = METHOD_ASSEMBLY | METHOD_HIDE_BY_SIG;
		let default_ui_scale = closure_method(default_flags, "<.cctor>b__3_0", SINGLE)?;
		let default_cursor_scale = closure_method(default_flags, "<.cctor>b__3_1", SINGLE)?;

		let token = Operand::Token;
		let ret = (OpCode::RET, Operand::None);
		let set_getter = |method, field| {
			[
				(OpCode::LDSFLD, token(instance)),
				(OpCode::LDFTN, token(method)),
				(OpCode::NEWOBJ, token(getter.constructor)),
				(OpCode::STSFLD, token(field)),
			]
		};
		let mut set_getters = set_getter(default_ui_scale, get_ui_scale).to_vec();
		set_getters.extend(set_getter(default_cursor_scale, get_cursor_scale));
		set_getters.push(ret.clone());
		let one = [(OpCode::LDC_R4, Operand::F32(1.0)), ret.clone()];

		for (method, code) in [
			(initialiser, set_getters.as_slice()),
			(
				constructor,
				&[
					(OpCode::LDARG_0, Operand::None),
					(OpCode::CALL, token(object_constructor)),
					ret.clone(),
				],
			),
			(
				closure_initialiser,
				&[
					(OpCode::NEWOBJ, token(constructor)),
					(OpCode::STSFLD, token(instance)),
					ret.clone(),
				],
			),
			(default_ui_scale, &one),
			(default_cursor_scale, &one),
		] {
			let body = assemble(&self.metadata, code)?;
			self.set_method_body(method, body);
		}
		Ok(IntegrationType {
			get_ui_scale,
			get_cursor_scale,
			invoke: getter.invoke,
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::names::Context;

	/// An assembly of the mod itself, which like the game's uses mscorlib.
	fn module() -> Module {
		Module::read(include_bytes!("../../assets/TinyUIFixForTS3CoreBridge.dll").to_vec()).unwrap()
	}

	#[test]
	fn adds_a_type_which_can_be_found_after_writing() {
		let mut module = module();
		let types = module.metadata.tables.table(TableId::TYPE_DEF).len();

		let added = module.add_integration_type("Some.Where").unwrap();

		let module = Module::read(module.write().unwrap()).unwrap();
		let metadata = &module.metadata;
		assert_eq!(metadata.tables.table(TableId::TYPE_DEF).len(), types + 3);
		let definitions = Definitions::new(metadata).unwrap();
		let class = "Some.Where.TinyUIFixForTS3Integration";
		assert_eq!(
			definitions.find_field(class, "getUIScale").unwrap(),
			Some(added.get_ui_scale)
		);
		assert_eq!(
			definitions.find_field(class, "getCursorScale").unwrap(),
			Some(added.get_cursor_scale)
		);
		assert_eq!(
			definitions
				.find_method(&format!("System.Single {class}/FloatGetter::Invoke()"))
				.unwrap(),
			Some(added.invoke)
		);
		let names = definitions.names();
		assert_eq!(
			names
				.member_name(added.get_ui_scale, Context::default())
				.unwrap(),
			format!("{class}/FloatGetter {class}::getUIScale")
		);
		for row in 1..=metadata.tables.table(TableId::METHOD_DEF).len() as u32 {
			let method = Token::new(TableId::METHOD_DEF, row);
			if let Some(body) = module.method_body(method).unwrap() {
				assert!(body.required_stack(metadata).unwrap() <= body.max_stack);
			}
		}
	}

	#[test]
	fn an_assembly_gets_one_integration_type_for_each_namespace() {
		let mut module = module();
		let first = module.integration_type("Some.Where").unwrap();

		assert_eq!(module.integration_type("Some.Where").unwrap(), first);
		assert_ne!(module.integration_type("Else.Where").unwrap(), first);
	}

	#[test]
	fn needs_the_core_library() {
		let fixture = include_bytes!("../../tests/fixtures/Fixture.dll").to_vec();
		let mut module = Module::read(fixture).unwrap();

		assert!(module.add_integration_type("").is_err());
	}
}
