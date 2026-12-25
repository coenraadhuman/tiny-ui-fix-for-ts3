// SPDX-License-Identifier: BSL-1.0
//! Scaling of the constants and fields which methods use.

use std::collections::{BTreeMap, HashMap};

use crate::dotnet::DotNetError;
use crate::dotnet::assemblies::{Assemblies, Defined, Resolver};
use crate::dotnet::metadata::Metadata;
use crate::dotnet::method_body::{MethodBody, Operand};
use crate::dotnet::opcode::{Flow, OpCode};
use crate::dotnet::signature::{Primitive, TypeSignature};
use crate::dotnet::stack::depth_change;
use crate::dotnet::tables::Token;
use crate::resource_key::ResourceKey;

type Code = Vec<(OpCode, Operand)>;

/// Something to scale wherever a method loads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scale {
	Float(f32),
	/// A float which must remain a whole number.
	TruncatedFloat(f32),
	/// A float, but only in the float-loading instruction with the given index. See [`Patch::scales`].
	FloatAt {
		value: f32,
		index: u32,
	},
	/// Every occurrence of one float, and the first of another after each of those.
	FloatThenNext {
		value: f32,
		next: f32,
	},
	Double(f64),
	Integer(i32),
	UnsignedInteger(u32),
	/// A static field of the method's own type, or of the type before `::`. Dots lead to fields within it.
	StaticField(&'static str),
	/// A static field of a type of another assembly.
	ForeignStaticField {
		assembly: ResourceKey,
		field: &'static str,
	},
	/// A field of the method's own type. Dots lead to fields within it.
	InstanceField(&'static str),
}

/// What to scale in a method.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
	/// The full name of the method, such as `System.Void Some.Type::Method(System.Int32)`.
	pub method: &'static str,
	/// Only the first which applies to an instruction has an effect. Indices count the instructions
	/// which the ones before left alone.
	pub scales: &'static [Scale],
	/// Whether it is expected that the method may not exist.
	pub is_optional: bool,
}

/// The patches for an assembly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AssemblyPatches {
	pub assembly: ResourceKey,
	/// Where the type through which the code asks for the scales is put.
	pub namespace: &'static str,
	pub patches: &'static [Patch],
}

/// Which of the player's scales is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleKind {
	Ui,
	Cursor,
}

/// Applies patches, and returns warnings about what could not be scaled.
///
/// # Errors
/// Fails if an assembly is missing or malformed, in which case none of its methods is changed.
pub fn apply(
	assemblies: &mut Assemblies,
	patches: &[AssemblyPatches],
	kind: ScaleKind,
) -> Result<Vec<String>, DotNetError> {
	let mut scalers = Vec::with_capacity(patches.len());
	for patches in patches {
		let integration = assemblies
			.module_mut(patches.assembly)
			.ok_or(DotNetError::Invalid("an assembly to patch is missing"))?
			.integration_type(patches.namespace)?;
		scalers.push(Scaler {
			get_scale: match kind {
				ScaleKind::Ui => integration.get_ui_scale,
				ScaleKind::Cursor => integration.get_cursor_scale,
			},
			invoke: integration.invoke,
		});
	}

	let mut warnings = Vec::new();
	let mut patched = Vec::with_capacity(patches.len());
	{
		let assemblies = &*assemblies;
		let resolver = Resolver::new(assemblies)?;
		for (patches, scaler) in patches.iter().zip(scalers) {
			let Some(assembly) = assemblies.position(patches.assembly) else {
				continue;
			};
			let definitions = resolver.definitions(assembly)?;
			let mut module = assemblies.as_slice()[assembly].module.clone();
			for patch in patches.patches {
				let Some(method) = definitions.find_method(patch.method)? else {
					if !patch.is_optional {
						warnings.push(format!("could not find the method {}", patch.method));
					}
					continue;
				};
				let class = Defined {
					assembly,
					token: definitions.names().declaring_type(method)?,
				};
				let fields =
					ScaledFields::find(patch, class, assemblies, &resolver, &mut warnings)?;
				module.edit_method(method, |metadata, body| {
					MethodPatcher {
						patch,
						scaler,
						assembly,
						resolver: &resolver,
						fields,
						metadata,
						body,
						states: vec![0; patch.scales.len()],
						arrays: Vec::new(),
						locals: HashMap::new(),
						warnings: &mut warnings,
					}
					.run()
				})?;
			}
			patched.push((patches.assembly, module));
		}
	}
	for (key, module) in patched {
		assemblies.insert(key, module);
	}
	Ok(warnings)
}

/// Makes code which scales the value on the top of the stack.
#[derive(Clone, Copy)]
struct Scaler {
	get_scale: Token,
	invoke: Token,
}

fn plain(opcode: OpCode) -> (OpCode, Operand) {
	(opcode, Operand::None)
}

impl Scaler {
	fn load_scale(self) -> [(OpCode, Operand); 2] {
		[
			(OpCode::LDSFLD, Operand::Token(self.get_scale)),
			(OpCode::CALLVIRT, Operand::Token(self.invoke)),
		]
	}

	fn float(self) -> Code {
		let mut code = self.load_scale().to_vec();
		code.push(plain(OpCode::MUL));
		code
	}

	fn double(self) -> Code {
		let mut code = self.load_scale().to_vec();
		code.extend([plain(OpCode::CONV_R8), plain(OpCode::MUL)]);
		code
	}

	fn integer(self, is_unsigned: bool, conversions: &[OpCode]) -> Code {
		let mut code = Vec::new();
		if is_unsigned {
			code.push(plain(OpCode::CONV_R_UN));
		}
		code.push(plain(OpCode::CONV_R4));
		code.extend(self.float());
		code.extend(conversions.iter().copied().map(plain));
		code
	}

	/// Code for a value of the given type, or `None` if it is not a number that can be scaled.
	fn primitive(self, primitive: Primitive) -> Option<Code> {
		Some(match primitive {
			Primitive::Single => self.float(),
			Primitive::Double => self.double(),
			Primitive::Int32 => self.integer(false, &[OpCode::CONV_I4]),
			Primitive::UInt32 => self.integer(true, &[OpCode::CONV_U4]),
			Primitive::Int16 => self.integer(false, &[OpCode::CONV_I2]),
			Primitive::UInt16 => self.integer(true, &[OpCode::CONV_U2]),
			Primitive::SByte => self.integer(false, &[OpCode::CONV_I1]),
			Primitive::Byte => self.integer(true, &[OpCode::CONV_U1]),
			_ => return None,
		})
	}

	/// Code which replaces the value at the address on the top of the stack, and removes the address.
	fn in_place(self, primitive: Primitive) -> Option<Code> {
		let (load, store) = match primitive {
			Primitive::Single => (OpCode::LDIND_R4, OpCode::STIND_R4),
			Primitive::Double => (OpCode::LDIND_R8, OpCode::STIND_R8),
			Primitive::Int32 => (OpCode::LDIND_I4, OpCode::STIND_I4),
			Primitive::UInt32 => (OpCode::LDIND_U4, OpCode::STIND_I4),
			Primitive::Int16 => (OpCode::LDIND_I2, OpCode::STIND_I2),
			Primitive::UInt16 => (OpCode::LDIND_U2, OpCode::STIND_I2),
			Primitive::SByte => (OpCode::LDIND_I1, OpCode::STIND_I1),
			Primitive::Byte => (OpCode::LDIND_U1, OpCode::STIND_I1),
			_ => return None,
		};
		let mut code = vec![plain(OpCode::DUP), plain(load)];
		code.extend(self.primitive(primitive)?);
		code.push(plain(store));
		Some(code)
	}
}

/// The type of an array element which an instruction loads.
fn loaded_element(opcode: OpCode) -> Option<Primitive> {
	Some(match opcode {
		OpCode::LDELEM_R4 => Primitive::Single,
		OpCode::LDELEM_R8 => Primitive::Double,
		OpCode::LDELEM_I4 => Primitive::Int32,
		OpCode::LDELEM_U4 => Primitive::UInt32,
		OpCode::LDELEM_I2 => Primitive::Int16,
		OpCode::LDELEM_U2 => Primitive::UInt16,
		OpCode::LDELEM_I1 => Primitive::SByte,
		OpCode::LDELEM_U1 => Primitive::Byte,
		_ => return None,
	})
}

/// Field names, by the name of the field which they are within.
#[derive(Debug, Default)]
struct Paths(BTreeMap<&'static str, Paths>);

impl Paths {
	fn add(&mut self, path: &'static str) {
		let mut paths = self;
		for name in path.split('.') {
			paths = paths.0.entry(name).or_default();
		}
	}
}

/// The fields to scale within a value, which is itself scaled if there are none.
#[derive(Debug, Clone, Default)]
struct FieldTree(Vec<(Defined, FieldTree)>);

impl FieldTree {
	fn find(
		class: Option<Defined>,
		paths: &Paths,
		resolver: &Resolver<'_>,
	) -> Result<Self, DotNetError> {
		let mut fields = Vec::new();
		let Some(class) = class.filter(|_| !paths.0.is_empty()) else {
			return Ok(Self(fields));
		};
		for field in resolver.fields_of(class)? {
			if resolver.is_static_field(field)? {
				continue;
			}
			if let Some(paths) = paths.0.get(resolver.field_name(field)?) {
				let class =
					resolver.resolve_signature(field.assembly, &resolver.field_type(field)?)?;
				fields.push((field, Self::find(class, paths, resolver)?));
			}
		}
		Ok(Self(fields))
	}

	fn get(&self, field: Defined) -> Option<&Self> {
		self.0
			.iter()
			.find(|(candidate, _)| *candidate == field)
			.map(|(_, tree)| tree)
	}
}

/// The fields which a patch scales.
#[derive(Default)]
struct ScaledFields {
	of_statics: HashMap<Defined, FieldTree>,
	of_instances: FieldTree,
	has_statics: bool,
	has_instances: bool,
}

impl ScaledFields {
	fn find(
		patch: &Patch,
		class: Defined,
		assemblies: &Assemblies,
		resolver: &Resolver<'_>,
		warnings: &mut Vec<String>,
	) -> Result<Self, DotNetError> {
		let mut static_paths: HashMap<Defined, Paths> = HashMap::new();
		let mut instance_paths = Paths::default();
		let mut result = Self::default();
		for scale in patch.scales {
			let (assembly, field) = match *scale {
				Scale::InstanceField(path) => {
					result.has_instances = true;
					instance_paths.add(path);
					continue;
				}
				Scale::StaticField(field) => (Some(class.assembly), field),
				Scale::ForeignStaticField { assembly, field } => {
					(assemblies.position(assembly), field)
				}
				_ => continue,
			};
			result.has_statics = true;
			let (owner, path) = match field.split_once("::") {
				Some((name, path)) => {
					let token = match assembly {
						Some(assembly) => resolver.definitions(assembly)?.find_type(name),
						None => None,
					};
					(
						assembly
							.zip(token)
							.map(|(assembly, token)| Defined { assembly, token }),
						path,
					)
				}
				None => (Some(class), field),
			};
			let (root, path) = match path.split_once('.') {
				Some((root, path)) => (root, Some(path)),
				None => (path, None),
			};
			let Some(root) = find_static_field(owner, root, resolver)? else {
				warnings.push(format!(
					"could not find the static field {field} for {}",
					patch.method
				));
				continue;
			};
			let paths = static_paths.entry(root).or_default();
			if let Some(path) = path {
				paths.add(path);
			}
		}
		for (field, paths) in static_paths {
			let class = resolver.resolve_signature(field.assembly, &resolver.field_type(field)?)?;
			result
				.of_statics
				.insert(field, FieldTree::find(class, &paths, resolver)?);
		}
		result.of_instances = FieldTree::find(Some(class), &instance_paths, resolver)?;
		Ok(result)
	}
}

fn find_static_field(
	class: Option<Defined>,
	name: &str,
	resolver: &Resolver<'_>,
) -> Result<Option<Defined>, DotNetError> {
	let Some(class) = class else {
		return Ok(None);
	};
	for field in resolver.fields_of(class)? {
		if resolver.is_static_field(field)? && resolver.field_name(field)? == name {
			return Ok(Some(field));
		}
	}
	Ok(None)
}

/// An array on the stack whose elements are to be scaled.
#[derive(Clone, Copy)]
struct TrackedArray {
	field: Defined,
	is_static: bool,
	/// How many values are on top of it.
	depth: i32,
}

struct MethodPatcher<'a, 'm> {
	patch: &'a Patch,
	scaler: Scaler,
	assembly: usize,
	resolver: &'a Resolver<'m>,
	fields: ScaledFields,
	metadata: &'a mut Metadata,
	body: &'a mut MethodBody,
	/// What each of the patch's scales has to remember between instructions.
	states: Vec<u32>,
	arrays: Vec<TrackedArray>,
	locals: HashMap<(usize, TypeSignature), u16>,
	warnings: &'a mut Vec<String>,
}

impl MethodPatcher<'_, '_> {
	fn run(mut self) -> Result<(), DotNetError> {
		let mut position = 0;
		while position < self.body.instructions.len() {
			position = self.patch_instruction(position)?;
		}
		Ok(())
	}

	/// Patches an instruction, and returns the position of the next one to patch.
	fn patch_instruction(&mut self, position: usize) -> Result<usize, DotNetError> {
		let after = position + 1;
		let instruction = &self.body.instructions[position];
		let opcode = instruction.opcode;
		if matches!(
			opcode.info().flow,
			Flow::ConditionalBranch | Flow::Return | Flow::Throw
		) {
			self.forget_arrays("a branch or the end of the method")?;
			return Ok(after);
		}
		match depth_change(instruction, self.metadata)? {
			Some(change) => {
				for array in &mut self.arrays {
					array.depth += change;
				}
				self.arrays.retain(|array| array.depth >= 0);
			}
			None => self.forget_arrays("an instruction with an unknown effect")?,
		}

		let code = match self.body.instructions[position].operand {
			Operand::F32(value) => self.scale_float(value),
			Operand::F64(value) => self
				.has_scale(|scale| matches!(scale, Scale::Double(double) if *double == value))
				.then(|| self.scaler.double()),
			Operand::I32(value) if opcode == OpCode::LDC_I4 => self.scale_integer(value),
			Operand::Token(field) => return self.patch_field(position, opcode, field),
			_ if opcode == OpCode::DUP => {
				if let Some(&array) = self.arrays.last()
					&& array.depth == 1
				{
					self.arrays.push(TrackedArray { depth: 0, ..array });
				}
				None
			}
			_ => match loaded_element(opcode) {
				Some(element) if self.take_array().is_some() => self.scaler.primitive(element),
				_ => None,
			},
		};
		Ok(self.body.insert(after, code.unwrap_or_default()))
	}

	fn has_scale(&self, matches: impl Fn(&Scale) -> bool) -> bool {
		self.patch.scales.iter().any(matches)
	}

	fn scale_float(&mut self, loaded: f32) -> Option<Code> {
		for (scale, state) in self.patch.scales.iter().zip(&mut self.states) {
			let is_scaled = match *scale {
				Scale::Float(value) | Scale::TruncatedFloat(value) => loaded == value,
				Scale::FloatAt { value, index } => {
					*state += 1;
					loaded == value && *state == index + 1
				}
				Scale::FloatThenNext { value, next } => {
					if loaded == value {
						*state = 1;
						true
					} else {
						loaded == next && std::mem::take(state) == 1
					}
				}
				_ => false,
			};
			if is_scaled {
				let mut code = self.scaler.float();
				if matches!(scale, Scale::TruncatedFloat(_)) {
					code.extend([plain(OpCode::CONV_I4), plain(OpCode::CONV_R4)]);
				}
				return Some(code);
			}
		}
		None
	}

	fn scale_integer(&self, loaded: i32) -> Option<Code> {
		self.patch.scales.iter().find_map(|scale| match *scale {
			Scale::Integer(value) if value == loaded => {
				Some(self.scaler.integer(false, &[OpCode::CONV_I4]))
			}
			Scale::UnsignedInteger(value) if value.cast_signed() == loaded => Some(
				self.scaler
					.integer(true, &[OpCode::CONV_U4, OpCode::CONV_I4]),
			),
			_ => None,
		})
	}

	fn forget_arrays(&mut self, reason: &str) -> Result<(), DotNetError> {
		for array in std::mem::take(&mut self.arrays) {
			self.warnings.push(format!(
				"could not scale the array {} in {} because of {reason}",
				self.resolver.field_name(array.field)?,
				self.patch.method
			));
		}
		Ok(())
	}

	/// Stops tracking the array which is on the top of the stack, if there is one.
	fn take_array(&mut self) -> Option<TrackedArray> {
		self.arrays.pop_if(|array| array.depth == 0)
	}

	fn patch_field(
		&mut self,
		position: usize,
		opcode: OpCode,
		token: Token,
	) -> Result<usize, DotNetError> {
		let after = position + 1;
		let (field, is_static) = match opcode {
			OpCode::LDSFLD | OpCode::LDSFLDA if self.fields.has_statics => {
				(self.resolver.resolve_field(self.assembly, token)?, true)
			}
			OpCode::LDFLD | OpCode::LDFLDA if self.fields.has_instances => {
				(self.resolver.resolve_field(self.assembly, token)?, false)
			}
			OpCode::LDELEM => match self.take_array() {
				Some(array) => (Some(array.field), array.is_static),
				None => return Ok(after),
			},
			_ => return Ok(after),
		};
		let Some(field) = field else {
			return Ok(after);
		};
		let tree = if is_static {
			self.fields.of_statics.get(&field)
		} else {
			self.fields.of_instances.get(field)
		};
		let Some(tree) = tree.cloned() else {
			return Ok(after);
		};
		let is_reference = matches!(opcode, OpCode::LDSFLDA | OpCode::LDFLDA);
		let class = self.resolver.field_type(field)?;
		if matches!(
			class,
			TypeSignature::Vector(_) | TypeSignature::Array { .. }
		) {
			if !is_reference {
				self.arrays.push(TrackedArray {
					field,
					is_static,
					depth: 0,
				});
			}
			Ok(after)
		} else if is_reference {
			if !tree.0.is_empty() {
				self.scale_through_reference(position, &tree)?;
			}
			Ok(after)
		} else {
			self.scale_value(after, field.assembly, class, &tree)
		}
	}

	/// Scales a value which has just been loaded, and returns the position after that.
	fn scale_value(
		&mut self,
		position: usize,
		assembly: usize,
		class: TypeSignature,
		tree: &FieldTree,
	) -> Result<usize, DotNetError> {
		if tree.0.is_empty() {
			let code = match class {
				TypeSignature::Primitive(primitive) => self.scaler.primitive(primitive),
				_ => None,
			};
			return Ok(self.body.insert(position, code.unwrap_or_default()));
		}
		let key = (assembly, class);
		let local = if let Some(&local) = self.locals.get(&key) {
			local
		} else {
			let mut class = key.1.clone();
			if assembly != self.assembly {
				let importer = self.resolver.importer(assembly)?;
				class.map_tokens(&mut |token| importer.import_type(self.metadata, token))?;
			}
			let local = self.body.add_local(self.metadata, class)?;
			self.locals.insert(key, local);
			local
		};
		let mut code = vec![
			(OpCode::STLOC, Operand::Variable(local)),
			(OpCode::LDLOCA, Operand::Variable(local)),
		];
		self.scale_fields(tree, &mut code)?;
		code.push((OpCode::LDLOC, Operand::Variable(local)));
		Ok(self.body.insert(position, code))
	}

	/// Appends code which scales fields of the value whose address is on the top of the stack.
	fn scale_fields(&mut self, tree: &FieldTree, code: &mut Code) -> Result<(), DotNetError> {
		code.extend((1..tree.0.len()).map(|_| plain(OpCode::DUP)));
		for (field, tree) in &tree.0 {
			let token = if field.assembly == self.assembly {
				field.token
			} else {
				self.resolver
					.importer(field.assembly)?
					.import_member(self.metadata, field.token)?
			};
			code.push((OpCode::LDFLDA, Operand::Token(token)));
			if !tree.0.is_empty() {
				self.scale_fields(tree, code)?;
				continue;
			}
			let scaling = match self.resolver.field_type(*field)? {
				TypeSignature::Primitive(primitive) => self.scaler.in_place(primitive),
				_ => None,
			};
			code.extend(scaling.unwrap_or_else(|| vec![plain(OpCode::POP)]));
		}
		Ok(())
	}

	/// Scales the fields which are loaded through the reference that an instruction puts on the stack.
	///
	/// Returns the position of the instruction which uses the reference, if there is a known one.
	fn scale_through_reference(
		&mut self,
		from: usize,
		tree: &FieldTree,
	) -> Result<Option<usize>, DotNetError> {
		let mut depth = 0;
		let mut position = from + 1;
		while let Some(instruction) = self.body.instructions.get(position) {
			let opcode = instruction.opcode;
			let operand = instruction.operand.clone();
			let Some(change) = depth_change(instruction, self.metadata)? else {
				self.warnings.push(format!(
					"could not scale some fields in {} because of an instruction with an unknown effect",
					self.patch.method
				));
				return Ok(None);
			};
			depth += change;
			match (depth, opcode, operand) {
				(..0, _, _) => return Ok(None),
				(1, OpCode::DUP, _) => {
					let Some(user) = self.scale_through_reference(position, tree)? else {
						return Ok(None);
					};
					position = user;
				}
				(0, OpCode::LDFLDA | OpCode::LDFLD, Operand::Token(token)) => {
					let field = self.resolver.resolve_field(self.assembly, token)?;
					if let Some((field, tree)) =
						field.and_then(|field| Some((field, tree.get(field)?)))
					{
						if opcode == OpCode::LDFLDA {
							self.scale_through_reference(position, tree)?;
						} else {
							let class = self.resolver.field_type(field)?;
							self.scale_value(position + 1, field.assembly, class, tree)?;
						}
					}
					return Ok(Some(position));
				}
				_ => {}
			}
			position += 1;
		}
		Ok(None)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dotnet::definitions::Definitions;
	use crate::dotnet::method_body::Operand;
	use crate::dotnet::module::Module;
	use crate::dotnet::names::Context;
	use crate::dotnet::tables::TableId;

	const GAME: ResourceKey = ResourceKey::new(1, 0, 1);
	const LIBRARY: ResourceKey = ResourceKey::new(1, 0, 2);

	const SCALE: [&str; 3] = ["ldsfld getUIScale", "callvirt Invoke", "mul"];

	fn assemblies() -> Assemblies {
		let mut assemblies = Assemblies::default();
		for (key, bytes) in [
			(
				GAME,
				&include_bytes!("../../tests/fixtures/Scaling.dll")[..],
			),
			(
				LIBRARY,
				&include_bytes!("../../tests/fixtures/ScalingLibrary.dll")[..],
			),
		] {
			assemblies.insert(key, Module::read(bytes.to_vec()).unwrap());
		}
		assemblies
	}

	/// The code of a method, with the names of the members it uses.
	fn code_of(module: &Module, method: &str) -> Vec<String> {
		let definitions = Definitions::new(&module.metadata).unwrap();
		let method = definitions.find_method(method).unwrap().unwrap();
		let mut body = module.method_body(method).unwrap().unwrap();
		body.simplify();
		body.instructions
			.iter()
			.map(|instruction| {
				let name = instruction.opcode.info().name;
				match &instruction.operand {
					Operand::Token(token) if token.table != TableId::TYPE_REF => {
						let member = definitions
							.names()
							.member_name(*token, Context::default())
							.unwrap();
						let member = member.split("::").last().unwrap();
						format!("{name} {}", member.split('(').next().unwrap())
					}
					Operand::F32(value) => format!("{name} {value}"),
					Operand::F64(value) => format!("{name} {value}"),
					Operand::I32(value) => format!("{name} {value}"),
					Operand::Variable(number) => format!("{name} {number}"),
					_ => name.to_owned(),
				}
			})
			.collect()
	}

	struct Patched {
		before: Vec<String>,
		after: Vec<String>,
		warnings: Vec<String>,
	}

	impl Patched {
		/// The code after the patch, given that this code was inserted after the instructions at these positions.
		fn assert_inserted(&self, inserted: &[(usize, &[&str])]) {
			let mut expected = Vec::new();
			for (position, instruction) in self.before.iter().enumerate() {
				expected.push(instruction.as_str());
				for (after, code) in inserted {
					if *after == position {
						expected.extend_from_slice(code);
					}
				}
			}
			assert_eq!(self.after, expected);
		}
	}

	fn patch(method: &'static str, scales: &'static [Scale]) -> Patched {
		let mut assemblies = assemblies();
		let before = code_of(assemblies.module(GAME).unwrap(), method);
		let patches = AssemblyPatches {
			assembly: GAME,
			namespace: "Game",
			patches: Vec::leak(vec![Patch {
				method,
				scales,
				is_optional: false,
			}]),
		};

		let warnings = apply(&mut assemblies, &[patches], ScaleKind::Ui).unwrap();

		let written = assemblies.module(GAME).unwrap().write().unwrap();
		let after = code_of(&Module::read(written).unwrap(), method);
		Patched {
			before,
			after,
			warnings,
		}
	}

	#[test]
	fn scales_every_occurrence_of_a_float() {
		let patched = patch(
			"System.Single Game.Panel::Constants(System.Single)",
			&[Scale::Float(5.0)],
		);

		assert_eq!(patched.before[1], "ldc.r4 5");
		assert_eq!(patched.before[7], "ldc.r4 5");
		patched.assert_inserted(&[(1, &SCALE), (7, &SCALE)]);
	}

	#[test]
	fn a_scaled_float_can_be_truncated() {
		let patched = patch(
			"System.Single Game.Panel::Constants(System.Single)",
			&[Scale::TruncatedFloat(7.0)],
		);

		patched.assert_inserted(&[(3, &[SCALE[0], SCALE[1], SCALE[2], "conv.i4", "conv.r4"])]);
	}

	#[test]
	fn an_index_counts_every_float() {
		let method = "System.Single Game.Panel::Constants(System.Single)";

		let patched = patch(
			method,
			&[Scale::FloatAt {
				value: 5.0,
				index: 2,
			}],
		);
		patched.assert_inserted(&[(7, &SCALE)]);

		let patched = patch(
			method,
			&[Scale::FloatAt {
				value: 5.0,
				index: 1,
			}],
		);
		patched.assert_inserted(&[]);
	}

	#[test]
	fn a_float_can_be_scaled_once_after_another() {
		let patched = patch(
			"System.Single Game.Panel::Alternating(System.Single)",
			&[Scale::FloatThenNext {
				value: 8.0,
				next: 2.0,
			}],
		);

		assert_eq!(patched.before[3], "ldc.r4 8");
		assert_eq!(patched.before[6], "ldc.r4 2");
		patched.assert_inserted(&[(3, &SCALE), (6, &SCALE)]);
	}

	#[test]
	fn scales_doubles_and_integers_in_their_own_type() {
		patch(
			"System.Double Game.Panel::Doubles(System.Double)",
			&[Scale::Float(5.0), Scale::Double(5.0)],
		)
		.assert_inserted(&[(1, &[SCALE[0], SCALE[1], "conv.r8", "mul"])]);
		patch(
			"System.Int32 Game.Panel::Integers(System.Int32)",
			&[Scale::Integer(100), Scale::Integer(3)],
		)
		.assert_inserted(&[
			(1, &["conv.r4", SCALE[0], SCALE[1], "mul", "conv.i4"]),
			(3, &["conv.r4", SCALE[0], SCALE[1], "mul", "conv.i4"]),
		]);
		patch(
			"System.UInt32 Game.Panel::Unsigned(System.UInt32)",
			&[Scale::UnsignedInteger(100)],
		)
		.assert_inserted(&[(
			1,
			&[
				"conv.r.un",
				"conv.r4",
				SCALE[0],
				SCALE[1],
				"mul",
				"conv.u4",
				"conv.i4",
			],
		)]);
	}

	#[test]
	fn scales_simple_fields() {
		patch(
			"System.Single Game.Panel::Height()",
			&[Scale::StaticField("kHeight")],
		)
		.assert_inserted(&[(0, &SCALE)]);
		patch(
			"System.Double Game.Panel::Rate()",
			&[Scale::StaticField("Game.Panel::kRate")],
		)
		.assert_inserted(&[(0, &[SCALE[0], SCALE[1], "conv.r8", "mul"])]);
		patch(
			"System.UInt32 Game.Panel::Count()",
			&[Scale::InstanceField("count")],
		)
		.assert_inserted(&[(
			1,
			&["conv.r.un", "conv.r4", SCALE[0], SCALE[1], "mul", "conv.u4"],
		)]);
	}

	#[test]
	fn scales_only_the_given_fields_of_a_loaded_value() {
		patch(
			"Library.Point Game.Panel::WholePosition()",
			&[
				Scale::StaticField("kPosition.y"),
				Scale::StaticField("kPosition.x"),
			],
		)
		.assert_inserted(&[(
			0,
			&[
				"stloc 0", "ldloca 0", "dup", "ldflda x", "dup", "ldind.r4", SCALE[0], SCALE[1],
				"mul", "stind.r4", "ldflda y", "dup", "ldind.r4", SCALE[0], SCALE[1], "mul",
				"stind.r4", "ldloc 0",
			],
		)]);
		patch(
			"Library.Box Game.Panel::WholeBox()",
			&[
				Scale::InstanceField("box.origin.y"),
				Scale::InstanceField("box.width"),
			],
		)
		.assert_inserted(&[(
			1,
			&[
				"stloc 0",
				"ldloca 0",
				"dup",
				"ldflda origin",
				"ldflda y",
				"dup",
				"ldind.r4",
				SCALE[0],
				SCALE[1],
				"mul",
				"stind.r4",
				"ldflda width",
				"dup",
				"ldind.u2",
				"conv.r.un",
				"conv.r4",
				SCALE[0],
				SCALE[1],
				"mul",
				"conv.u2",
				"stind.i2",
				"ldloc 0",
			],
		)]);
	}

	#[test]
	fn a_field_which_cannot_be_scaled_is_left_alone() {
		patch(
			"Library.Point Game.Panel::WholePosition()",
			&[Scale::StaticField("kPosition.name")],
		)
		.assert_inserted(&[(0, &["stloc 0", "ldloca 0", "ldflda name", "pop", "ldloc 0"])]);
		patch(
			"Library.Point Game.Panel::WholePosition()",
			&[Scale::StaticField("kPosition")],
		)
		.assert_inserted(&[]);
	}

	#[test]
	fn scales_a_part_of_a_field_where_it_is_loaded() {
		let patched = patch(
			"System.Single Game.Panel::PartOfPosition()",
			&[Scale::StaticField("kPosition.y")],
		);
		assert_eq!(patched.before[3], "ldfld y");
		patched.assert_inserted(&[(3, &SCALE)]);
		patch(
			"System.Single Game.Panel::PartOfBox()",
			&[Scale::InstanceField("box.origin.x")],
		)
		.assert_inserted(&[(3, &SCALE)]);
	}

	#[test]
	fn a_static_field_is_only_searched_in_the_given_assembly() {
		let patched = patch(
			"System.Single Game.Panel::OtherAssembly()",
			&[Scale::ForeignStaticField {
				assembly: LIBRARY,
				field: "Library.Defaults::Offset.x",
			}],
		);
		assert_eq!(patched.before[1], "ldfld x");
		patched.assert_inserted(&[(1, &SCALE)]);
		let patched = patch(
			"System.Single Game.Panel::Inherited()",
			&[Scale::StaticField("Library.Defaults::Margin")],
		);

		assert_eq!(patched.warnings.len(), 1, "{:?}", patched.warnings);
		patched.assert_inserted(&[]);
	}

	#[test]
	fn scales_elements_of_arrays() {
		let patched = patch(
			"System.Single Game.Panel::Width(System.Int32)",
			&[Scale::StaticField("kWidths")],
		);
		assert_eq!(patched.before[2], "ldelem.r4");
		patched.assert_inserted(&[(2, &SCALE)]);
		patch(
			"System.Single Game.Panel::Size(System.Int32)",
			&[Scale::InstanceField("sizes")],
		)
		.assert_inserted(&[(3, &SCALE)]);
	}

	#[test]
	fn warns_when_a_branch_hides_how_an_array_is_used() {
		let patched = patch(
			"System.Single Game.Panel::ConditionalWidth(System.Boolean)",
			&[Scale::StaticField("kWidths")],
		);

		patched.assert_inserted(&[]);
		assert_eq!(patched.warnings.len(), 1);
		assert!(
			patched.warnings[0].contains("kWidths"),
			"{:?}",
			patched.warnings
		);
	}

	#[test]
	fn warns_about_missing_methods_unless_they_are_optional() {
		for (is_optional, warnings) in [(false, 1), (true, 0)] {
			let patches: &[Patch] = Vec::leak(vec![Patch {
				method: "System.Void Game.Panel::Missing()",
				scales: &[Scale::Float(1.0)],
				is_optional,
			}]);
			let patches = AssemblyPatches {
				assembly: GAME,
				namespace: "Game",
				patches,
			};

			let result = apply(&mut assemblies(), &[patches], ScaleKind::Ui).unwrap();

			assert_eq!(result.len(), warnings);
		}
	}

	#[test]
	fn cursor_patches_use_the_scale_of_the_cursor() {
		let mut assemblies = assemblies();
		let method = "System.Single Game.Panel::Height()";
		let patches = AssemblyPatches {
			assembly: GAME,
			namespace: "Game",
			patches: &[Patch {
				method: "System.Single Game.Panel::Height()",
				scales: &[Scale::StaticField("kHeight")],
				is_optional: false,
			}],
		};

		apply(&mut assemblies, &[patches], ScaleKind::Cursor).unwrap();

		let code = code_of(assemblies.module(GAME).unwrap(), method);
		assert_eq!(code[1], "ldsfld getCursorScale");
	}

	#[test]
	fn a_missing_assembly_is_an_error() {
		let patches = AssemblyPatches {
			assembly: GAME,
			namespace: "Game",
			patches: &[],
		};

		assert!(apply(&mut Assemblies::default(), &[patches], ScaleKind::Ui).is_err());
	}
}
