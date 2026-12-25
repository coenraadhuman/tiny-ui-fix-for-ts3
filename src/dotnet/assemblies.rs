// SPDX-License-Identifier: BSL-1.0
//! A set of assemblies which refer to each other.

use std::cell::OnceCell;

use super::DotNetError;
use super::definitions::Definitions;
use super::metadata::Metadata;
use super::module::Module;
use super::names::Context;
use super::references::Importer;
use super::signature::TypeSignature;
use super::tables::{MEMBER_REF_PARENT, RESOLUTION_SCOPE, TableId, Token};
use crate::resource_key::ResourceKey;

const FIELD_FLAGS: usize = 0;
const FIELD_NAME: usize = 1;
const FIELD_SIGNATURE: usize = 2;
const STATIC: u32 = 0x10;

/// An assembly, and the resource it comes from.
#[derive(Debug, Clone)]
pub struct Assembly {
	pub key: ResourceKey,
	pub module: Module,
}

/// The assemblies which the game loads.
#[derive(Debug, Clone, Default)]
pub struct Assemblies(Vec<Assembly>);

impl Assemblies {
	/// Adds an assembly, replacing the one from the same resource.
	pub fn insert(&mut self, key: ResourceKey, module: Module) {
		match self.position(key) {
			Some(position) => self.0[position].module = module,
			None => self.0.push(Assembly { key, module }),
		}
	}

	#[must_use]
	pub fn as_slice(&self) -> &[Assembly] {
		&self.0
	}

	#[must_use]
	pub fn position(&self, key: ResourceKey) -> Option<usize> {
		self.0.iter().position(|assembly| assembly.key == key)
	}

	#[must_use]
	pub fn module(&self, key: ResourceKey) -> Option<&Module> {
		self.position(key).map(|position| &self.0[position].module)
	}

	pub fn module_mut(&mut self, key: ResourceKey) -> Option<&mut Module> {
		self.position(key)
			.map(|position| &mut self.0[position].module)
	}
}

/// Something defined by one of a set of assemblies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Defined {
	/// The position of the assembly.
	pub assembly: usize,
	pub token: Token,
}

struct Lookup<'a> {
	metadata: &'a Metadata,
	name: Option<&'a str>,
	definitions: OnceCell<Definitions<'a>>,
	importer: OnceCell<Importer<'a>>,
}

/// Follows references from one assembly to another.
pub struct Resolver<'a>(Vec<Lookup<'a>>);

fn get_or_try_init<T>(
	cell: &OnceCell<T>,
	make: impl FnOnce() -> Result<T, DotNetError>,
) -> Result<&T, DotNetError> {
	if let Some(value) = cell.get() {
		return Ok(value);
	}
	let value = make()?;
	Ok(cell.get_or_init(|| value))
}

impl<'a> Resolver<'a> {
	/// # Errors
	/// Fails if an assembly has an invalid name.
	pub fn new(assemblies: &'a Assemblies) -> Result<Self, DotNetError> {
		assemblies
			.0
			.iter()
			.map(|assembly| {
				let metadata = &assembly.module.metadata;
				Ok(Lookup {
					metadata,
					name: metadata.assembly_name()?,
					definitions: OnceCell::new(),
					importer: OnceCell::new(),
				})
			})
			.collect::<Result<_, _>>()
			.map(Self)
	}

	/// # Errors
	/// Fails if the assembly is malformed.
	pub fn definitions(&self, assembly: usize) -> Result<&Definitions<'a>, DotNetError> {
		let lookup = &self.0[assembly];
		get_or_try_init(&lookup.definitions, || Definitions::new(lookup.metadata))
	}

	/// Makes things which one assembly knows usable in another.
	///
	/// # Errors
	/// Fails if the assembly is malformed.
	pub fn importer(&self, assembly: usize) -> Result<&Importer<'a>, DotNetError> {
		let lookup = &self.0[assembly];
		get_or_try_init(&lookup.importer, || Importer::new(lookup.metadata))
	}

	/// Finds the definition of a type, or `None` if no assembly of the set has it.
	///
	/// # Errors
	/// Fails if the token is not that of a type.
	pub fn resolve_type(
		&self,
		assembly: usize,
		token: Token,
	) -> Result<Option<Defined>, DotNetError> {
		let metadata = self.0[assembly].metadata;
		match token.table {
			TableId::TYPE_DEF => Ok(Some(Defined { assembly, token })),
			TableId::TYPE_REF => {
				let mut scope = RESOLUTION_SCOPE.decode(metadata.row(token)?[0])?;
				while let Some(enclosing) = scope.filter(|scope| scope.table == TableId::TYPE_REF) {
					scope = RESOLUTION_SCOPE.decode(metadata.row(enclosing)?[0])?;
				}
				let Some(scope) = scope.filter(|scope| scope.table == TableId::ASSEMBLY_REF) else {
					return Ok(None);
				};
				let name = metadata.string(metadata.row(scope)?[6])?;
				let Some(target) = self.0.iter().position(|lookup| lookup.name == Some(name))
				else {
					return Ok(None);
				};
				let name = self
					.definitions(assembly)?
					.names()
					.type_name(token, Context::default())?;
				Ok(self
					.definitions(target)?
					.find_type(&name)
					.map(|token| Defined {
						assembly: target,
						token,
					}))
			}
			TableId::TYPE_SPEC => {
				let signature = TypeSignature::parse(metadata.blob(metadata.row(token)?[0])?)?;
				self.resolve_signature(assembly, &signature)
			}
			_ => Err(DotNetError::Invalid("a token does not refer to a type")),
		}
	}

	/// Finds the definition of the type which a signature is about.
	///
	/// # Errors
	/// Fails if the signature is invalid.
	pub fn resolve_signature(
		&self,
		assembly: usize,
		signature: &TypeSignature,
	) -> Result<Option<Defined>, DotNetError> {
		match signature {
			TypeSignature::Class(token)
			| TypeSignature::ValueType(token)
			| TypeSignature::GenericInstance {
				definition: token, ..
			} => self.resolve_type(assembly, *token),
			TypeSignature::Modified { inner, .. } => self.resolve_signature(assembly, inner),
			_ => Ok(None),
		}
	}

	/// Finds the definition of a field, or `None` if no assembly of the set has it.
	///
	/// # Errors
	/// Fails if an assembly is malformed.
	pub fn resolve_field(
		&self,
		assembly: usize,
		token: Token,
	) -> Result<Option<Defined>, DotNetError> {
		if token.table == TableId::FIELD {
			return Ok(Some(Defined { assembly, token }));
		}
		let metadata = self.0[assembly].metadata;
		// A patch may have added this reference since the assemblies were put together.
		let Some(row) = metadata.tables.table(token.table).row(token.row) else {
			return Ok(None);
		};
		if token.table != TableId::MEMBER_REF {
			return Err(DotNetError::Invalid("a token does not refer to a field"));
		}
		let Some(parent) = MEMBER_REF_PARENT.decode(row[0])? else {
			return Ok(None);
		};
		let name = metadata.string(row[1])?;
		let mut class = self.resolve_type(assembly, parent)?;
		while let Some(current) = class {
			for field in self.fields_of(current)? {
				if self.field_name(field)? == name {
					return Ok(Some(field));
				}
			}
			class = match self.definitions(current.assembly)?.base_of(current.token)? {
				Some(base) => self.resolve_type(current.assembly, base)?,
				None => None,
			};
		}
		Ok(None)
	}

	/// # Errors
	/// Fails if there is no such type.
	pub fn fields_of(
		&self,
		class: Defined,
	) -> Result<impl Iterator<Item = Defined> + use<>, DotNetError> {
		let assembly = class.assembly;
		Ok(self
			.definitions(assembly)?
			.fields_of(class.token)?
			.map(move |token| Defined { assembly, token }))
	}

	/// # Errors
	/// Fails if there is no such field.
	pub fn field_name(&self, field: Defined) -> Result<&'a str, DotNetError> {
		let metadata = self.0[field.assembly].metadata;
		metadata.string(metadata.row(field.token)?[FIELD_NAME])
	}

	/// # Errors
	/// Fails if there is no such field.
	pub fn is_static_field(&self, field: Defined) -> Result<bool, DotNetError> {
		let row = self.0[field.assembly].metadata.row(field.token)?;
		Ok(row[FIELD_FLAGS] & STATIC != 0)
	}

	/// The type of a field, in terms of the assembly which defines it.
	///
	/// # Errors
	/// Fails if there is no such field.
	pub fn field_type(&self, field: Defined) -> Result<TypeSignature, DotNetError> {
		let metadata = self.0[field.assembly].metadata;
		TypeSignature::parse_field(metadata.blob(metadata.row(field.token)?[FIELD_SIGNATURE])?)
	}
}
