// SPDX-License-Identifier: BSL-1.0
//! A record of the mods which were installed, with which the game can tell whether that has changed.
//!
//! It consists of an unused number, the offset of a table, the keys of resources, and the table,
//! which has the path of each mod and where its keys are.

use crate::resource_key::ResourceKey;
use crate::resource_keys::{PNG, XML};

const OWN_PATH: &str = "TinyUIFix/tiny-ui-fix.package";
const HEADER_SIZE: usize = 8;

/// An installed mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintedMod {
	/// The path of the package within the `Mods` folder, with forward slashes.
	pub path: String,
	/// The keys of the resources in the package, in their order.
	pub keys: Vec<ResourceKey>,
	pub has_assemblies: bool,
}

struct TableEntry<'a> {
	path: &'a str,
	offset: usize,
	length: usize,
	has_assemblies: bool,
}

fn write_keys(output: &mut Vec<u8>, keys: impl IntoIterator<Item = ResourceKey>) {
	for key in keys {
		output.extend_from_slice(&key.instance.to_le_bytes());
		output.extend_from_slice(&key.resource_type.to_le_bytes());
		output.extend_from_slice(&key.group.to_le_bytes());
	}
}

fn write_size(output: &mut Vec<u8>, size: usize) -> Option<()> {
	output.extend_from_slice(&i32::try_from(size).ok()?.to_le_bytes());
	Some(())
}

/// Serialises the record, or returns `None` if it would be too large.
pub(super) fn serialise(own_keys: &[ResourceKey], mods: &[FingerprintedMod]) -> Option<Vec<u8>> {
	let mut output = vec![0; HEADER_SIZE];
	write_keys(&mut output, own_keys.iter().copied());
	let mut table = vec![TableEntry {
		path: OWN_PATH,
		offset: HEADER_SIZE,
		length: output.len() - HEADER_SIZE,
		has_assemblies: true,
	}];
	for installed in mods {
		let offset = output.len();
		// Not every kind of resource is reachable from the game's scripts.
		let reachable = |key: &ResourceKey| matches!(key.resource_type, XML | PNG);
		write_keys(
			&mut output,
			installed.keys.iter().copied().filter(reachable),
		);
		table.push(TableEntry {
			path: &installed.path,
			offset,
			length: output.len() - offset,
			has_assemblies: installed.has_assemblies,
		});
	}

	let table_offset = i32::try_from(output.len()).ok()?;
	output[4..HEADER_SIZE].copy_from_slice(&table_offset.to_le_bytes());
	for entry in table {
		write_size(&mut output, entry.path.encode_utf16().count())?;
		output.extend(entry.path.encode_utf16().flat_map(u16::to_le_bytes));
		write_size(&mut output, entry.offset)?;
		write_size(&mut output, entry.length)?;
		output.push(entry.has_assemblies.into());
	}
	write_size(&mut output, 0)?;
	Some(output)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn records_the_reachable_resources_of_each_mod() {
		let own = ResourceKey::new(1, 2, 3);
		let png = ResourceKey::new(PNG, 5, 6);
		let installed = FingerprintedMod {
			path: "A/é.package".to_owned(),
			keys: vec![ResourceKey::new(4, 4, 4), png],
			has_assemblies: false,
		};

		let bytes = serialise(&[own], &[installed]).unwrap();

		let mut expected = vec![0, 0, 0, 0, 40, 0, 0, 0];
		expected.extend([3, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0]);
		expected.extend([6, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0x7D, 0x2F, 5, 0, 0, 0]);
		expected.extend([29, 0, 0, 0]);
		expected.extend(OWN_PATH.bytes().flat_map(|byte| [byte, 0]));
		expected.extend([8, 0, 0, 0, 16, 0, 0, 0, 1]);
		expected.extend([11, 0, 0, 0, b'A', 0, b'/', 0, 0xE9, 0]);
		expected.extend(".package".bytes().flat_map(|byte| [byte, 0]));
		expected.extend([24, 0, 0, 0, 16, 0, 0, 0, 0]);
		expected.extend([0, 0, 0, 0]);
		assert_eq!(bytes, expected);
	}
}
