// SPDX-License-Identifier: BSL-1.0
//! The type, group and instance triple that identifies a resource.

use std::fmt;

/// Identifies a resource within a package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ResourceKey {
	pub resource_type: u32,
	pub group: u32,
	pub instance: u64,
}

impl ResourceKey {
	#[must_use]
	pub const fn new(resource_type: u32, group: u32, instance: u64) -> Self {
		Self {
			resource_type,
			group,
			instance,
		}
	}
}

impl fmt::Display for ResourceKey {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(
			f,
			"0x{:08X}-0x{:08X}-0x{:016X}",
			self.resource_type, self.group, self.instance
		)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn displays_as_padded_upper_case_hexadecimal() {
		let key = ResourceKey::new(0x073f_aa07, 0, 0x03d6_c8d9_03ce_868c);

		assert_eq!(key.to_string(), "0x073FAA07-0x00000000-0x03D6C8D903CE868C");
	}
}
