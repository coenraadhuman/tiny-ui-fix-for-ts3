// SPDX-License-Identifier: BSL-1.0
//! The `S3SA` resource, which wraps a .NET assembly.

use thiserror::Error;

const BLOCK_SIZE: usize = 512;
const SEED_SIZE: usize = 8;
const CHECKSUM_SIZE: usize = 64;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ScriptResourceError {
	#[error("the script resource is truncated")]
	Truncated,
	#[error("the assembly is too large for a script resource")]
	TooLarge,
}

/// The metadata stored alongside an assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptMetadata {
	pub version: u8,
	pub game_version: String,
	pub unknown2: u32,
}

impl Default for ScriptMetadata {
	fn default() -> Self {
		Self {
			version: 1,
			game_version: String::new(),
			unknown2: 0x2BC4_F79F,
		}
	}
}

/// A decrypted script resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptResource {
	pub metadata: ScriptMetadata,
	pub assembly: Vec<u8>,
}

fn split<'a>(data: &mut &'a [u8], count: usize) -> Result<&'a [u8], ScriptResourceError> {
	let (taken, rest) = data
		.split_at_checked(count)
		.ok_or(ScriptResourceError::Truncated)?;
	*data = rest;
	Ok(taken)
}

fn split_u32(data: &mut &[u8]) -> Result<u32, ScriptResourceError> {
	let bytes = split(data, 4)?;
	Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn decrypt(table: &[u8], mut blocks: &[u8]) -> Result<Vec<u8>, ScriptResourceError> {
	let mut assembly = Vec::with_capacity(table.len() / SEED_SIZE * BLOCK_SIZE);
	let (seeds, _) = table.as_chunks::<SEED_SIZE>();
	let sum = seeds.iter().fold(0_u64, |sum, seed| {
		sum.wrapping_add(u64::from_le_bytes(*seed))
	});
	let mut seed = sum as usize & table.len().wrapping_sub(1);

	for entry in seeds {
		if entry[0] & 1 != 0 {
			assembly.resize(assembly.len() + BLOCK_SIZE, 0);
			continue;
		}
		for &value in split(&mut blocks, BLOCK_SIZE)? {
			assembly.push(value ^ table[seed]);
			seed = (seed + usize::from(value)) % table.len();
		}
	}
	Ok(assembly)
}

impl ScriptResource {
	/// Parses and decrypts a script resource.
	///
	/// # Errors
	/// Fails if the resource is truncated.
	pub fn parse(mut data: &[u8]) -> Result<Self, ScriptResourceError> {
		let data = &mut data;
		let version = split(data, 1)?[0];
		let game_version = if version > 1 {
			let length = split_u32(data)? as usize;
			let units: Vec<u16> = split(data, length.saturating_mul(2))?
				.as_chunks::<2>()
				.0
				.iter()
				.map(|unit| u16::from_le_bytes(*unit))
				.collect();
			String::from_utf16_lossy(&units)
		} else {
			String::new()
		};
		let unknown2 = split_u32(data)?;
		split(data, CHECKSUM_SIZE)?;
		let count = split(data, 2)?;
		let count = usize::from(u16::from_le_bytes([count[0], count[1]]));
		let table = split(data, count * SEED_SIZE)?;

		Ok(Self {
			metadata: ScriptMetadata {
				version,
				game_version,
				unknown2,
			},
			assembly: decrypt(table, data)?,
		})
	}

	/// Serialises the resource, with a zeroed table so that the assembly is stored as-is.
	///
	/// # Errors
	/// Fails if the assembly needs more blocks than the format can count.
	pub fn to_bytes(&self) -> Result<Vec<u8>, ScriptResourceError> {
		let count = self.assembly.len().div_ceil(BLOCK_SIZE);
		let stored_count = u16::try_from(count).map_err(|_| ScriptResourceError::TooLarge)?;
		let mut bytes = Vec::with_capacity(count * (BLOCK_SIZE + SEED_SIZE) + 128);
		bytes.push(self.metadata.version);
		if self.metadata.version > 1 {
			let units: Vec<u16> = self.metadata.game_version.encode_utf16().collect();
			bytes.extend_from_slice(&(units.len() as u32).to_le_bytes());
			bytes.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
		}
		bytes.extend_from_slice(&self.metadata.unknown2.to_le_bytes());
		bytes.resize(bytes.len() + CHECKSUM_SIZE, 0);
		bytes.extend_from_slice(&stored_count.to_le_bytes());
		bytes.resize(bytes.len() + count * SEED_SIZE, 0);
		bytes.extend_from_slice(&self.assembly);
		bytes.resize(bytes.len() + count * BLOCK_SIZE - self.assembly.len(), 0);
		Ok(bytes)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn resource(version: u8, game_version: &str) -> ScriptResource {
		ScriptResource {
			metadata: ScriptMetadata {
				version,
				game_version: game_version.into(),
				unknown2: 5,
			},
			assembly: (0..BLOCK_SIZE * 2).map(|index| index as u8).collect(),
		}
	}

	#[test]
	fn round_trips_both_versions() {
		for original in [resource(1, ""), resource(2, "1.67.2.0240")] {
			assert_eq!(
				ScriptResource::parse(&original.to_bytes().unwrap()).unwrap(),
				original
			);
		}
	}

	#[test]
	fn pads_the_assembly_to_whole_blocks() {
		let mut original = resource(1, "");
		original.assembly.truncate(BLOCK_SIZE + 1);

		let parsed = ScriptResource::parse(&original.to_bytes().unwrap()).unwrap();

		assert_eq!(parsed.assembly.len(), BLOCK_SIZE * 2);
		assert!(parsed.assembly.starts_with(&original.assembly));
	}

	#[test]
	fn blocks_flagged_in_the_table_are_zeroes_without_stored_data() {
		let table = [2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];

		let assembly = decrypt(&table, &[0; BLOCK_SIZE]).unwrap();

		assert_eq!(assembly.len(), BLOCK_SIZE * 2);
		assert!(assembly[BLOCK_SIZE..].iter().all(|&byte| byte == 0));
	}

	#[test]
	fn rejects_truncated_resources() {
		let bytes = resource(2, "1").to_bytes().unwrap();
		for length in [0, 3, 20, 80, bytes.len() - 1] {
			assert_eq!(
				ScriptResource::parse(&bytes[..length]),
				Err(ScriptResourceError::Truncated)
			);
		}
	}

	#[test]
	fn rejects_assemblies_with_too_many_blocks() {
		let mut original = resource(1, "");
		original.assembly = vec![0; BLOCK_SIZE * usize::from(u16::MAX) + 1];

		assert_eq!(original.to_bytes(), Err(ScriptResourceError::TooLarge));
	}
}
