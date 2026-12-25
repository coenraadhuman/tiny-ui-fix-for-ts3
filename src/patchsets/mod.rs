// SPDX-License-Identifier: BSL-1.0
//! The sets of patches which a player can choose from.

pub mod nucleus;
pub mod vanilla_core;

use crate::patching::scaling::{Patch, Scale};

/// A patch of a method which must exist.
const fn scaling_of(method: &'static str, scales: &'static [Scale]) -> Patch {
	Patch {
		method,
		scales,
		is_optional: false,
	}
}
