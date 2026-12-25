// SPDX-License-Identifier: BSL-1.0
//! Reading and editing of .NET assemblies.
//!
//! Edits only ever append: everything in an assembly keeps its token and address, so whatever is
//! not understood is kept as it was.

pub mod assemblies;
pub mod building;
pub mod bytes;
pub mod definitions;
pub mod integration;
mod macros;
pub mod metadata;
pub mod method_body;
pub mod module;
pub mod names;
pub mod opcode;
mod opcodes;
pub mod pe;
pub mod references;
pub mod signature;
pub mod stack;
pub mod tables;

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DotNetError {
	#[error("the assembly is truncated")]
	Truncated,
	#[error("the file is not a .NET assembly: {0}")]
	NotAnAssembly(&'static str),
	#[error("the assembly uses an unsupported feature: {0}")]
	Unsupported(&'static str),
	#[error("the assembly is invalid: {0}")]
	Invalid(&'static str),
	#[error("the assembly would be too large")]
	TooLarge,
}
