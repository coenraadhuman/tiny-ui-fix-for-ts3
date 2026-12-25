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
use super::building::{
	BEFORE_FIELD_INIT, CONSTRUCTOR, FIELD_PUBLIC_STATIC, METHOD_HIDE_BY_SIG, SEALED, SINGLE,
	STATIC_CLASS, STATIC_CONSTRUCTOR, VOID, method_signature,
};
use super::definitions::Definitions;
use super::method_body::{MethodBody, Operand};
use super::module::Module;
use super::opcode::OpCode;
use super::signature::TypeSignature;
use super::tables::{CUSTOM_ATTRIBUTE_TYPE, HAS_CUSTOM_ATTRIBUTE, TableId, Token};

const TYPE_NAME: &str = "TinyUIFixForTS3Integration";
const EMPTY_ATTRIBUTE: [u8; 4] = [1, 0, 0, 0];

const NESTED_PRIVATE: u32 = 0x3;
const SERIALIZABLE: u32 = 0x2000;
const FIELD_INIT_ONLY: u32 = 0x20;
const METHOD_ASSEMBLY: u32 = 0x3;

/// The parts of the added type which patches use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntegrationType {
	pub get_ui_scale: Token,
	pub get_cursor_scale: Token,
	/// The method which calls the function in either of the fields.
	pub invoke: Token,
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
		let core_library = metadata.core_library()?;
		let object = metadata.reference_type(core_library, "System", "Object")?;
		let default_constructor = method_signature(false, VOID, Vec::new())?;
		let object_constructor =
			metadata.reference_member(object, ".ctor", &default_constructor)?;
		let attribute = metadata.reference_type(
			core_library,
			"System.Runtime.CompilerServices",
			"CompilerGeneratedAttribute",
		)?;
		let attribute_constructor =
			metadata.reference_member(attribute, ".ctor", &default_constructor)?;

		let class = metadata.add_type(STATIC_CLASS, namespace, TYPE_NAME, object)?;
		// Members are stored in the order of their types, so these fields come before the type of their values.
		let getter_class = metadata.future_type(0);
		let getter_type = TypeSignature::Class(getter_class);
		let get_ui_scale = metadata.add_field(FIELD_PUBLIC_STATIC, "getUIScale", &getter_type)?;
		let get_cursor_scale =
			metadata.add_field(FIELD_PUBLIC_STATIC, "getCursorScale", &getter_type)?;
		let initialiser = metadata.add_method(STATIC_CONSTRUCTOR, ".cctor", VOID, &[])?;

		let getter = metadata.add_delegate(class, "FloatGetter", &SINGLE, &[])?;
		debug_assert_eq!(getter.class, getter_class);

		let closure = metadata.add_nested_type(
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
		let instance = metadata.add_field(
			FIELD_PUBLIC_STATIC | FIELD_INIT_ONLY,
			"<>9",
			&TypeSignature::Class(closure),
		)?;
		let mut closure_method =
			|flags, name, return_type| metadata.add_method(flags, name, return_type, &[]);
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
			let body = MethodBody::from_code(&self.metadata, code.iter().cloned())?;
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
