// SPDX-License-Identifier: BSL-1.0
//! The metadata of an assembly: its tables, and the heaps they refer to.

use std::collections::HashMap;

use super::DotNetError;
use super::bytes::{Cursor, pad, size_u32};
use super::tables::{HeapSizes, Tables};

const SIGNATURE: u32 = 0x424A_5342;
const TABLES: &str = "#~";
const STRINGS: &str = "#Strings";
const USER_STRINGS: &str = "#US";
const GUIDS: &str = "#GUID";
const BLOBS: &str = "#Blob";

/// A heap which only grows, so that offsets into it remain valid.
#[derive(Debug, Clone, Default)]
struct Heap {
	bytes: Vec<u8>,
	added: HashMap<Vec<u8>, u32>,
}

impl Heap {
	fn new(bytes: &[u8]) -> Self {
		Self {
			bytes: bytes.to_vec(),
			added: HashMap::new(),
		}
	}

	fn add(&mut self, item: Vec<u8>) -> Result<u32, DotNetError> {
		if let Some(&offset) = self.added.get(&item) {
			return Ok(offset);
		}
		// Offset zero is reserved for the empty item.
		if self.bytes.is_empty() {
			self.bytes.push(0);
		}
		let offset = size_u32(self.bytes.len())?;
		self.bytes.extend_from_slice(&item);
		self.added.insert(item, offset);
		Ok(offset)
	}

	fn sized_item(&self, offset: u32) -> Result<&[u8], DotNetError> {
		let mut cursor = Cursor::at(&self.bytes, offset as usize);
		let size = read_compressed(&mut cursor)?;
		cursor.take(size as usize)
	}
}

/// Reads an integer of one, two or four bytes, as laid out in ECMA-335 II.23.2.
///
/// # Errors
/// Fails if it is truncated or invalid.
pub fn read_compressed(cursor: &mut Cursor<'_>) -> Result<u32, DotNetError> {
	let first = u32::from(cursor.u8()?);
	match first {
		0x00..=0x7F => Ok(first),
		0x80..=0xBF => Ok((first & 0x3F) << 8 | u32::from(cursor.u8()?)),
		0xC0..=0xDF => {
			let [a, b, c] = cursor.array()?;
			Ok((first & 0x1F) << 24 | u32::from_be_bytes([0, a, b, c]))
		}
		_ => Err(DotNetError::Invalid("a compressed integer is malformed")),
	}
}

/// Writes an integer in the form that [`read_compressed`] reads.
///
/// # Errors
/// Fails if it is too large for the format.
pub fn write_compressed(output: &mut Vec<u8>, value: u32) -> Result<(), DotNetError> {
	match value {
		0..=0x7F => output.push(value as u8),
		0x80..=0x3FFF => output.extend_from_slice(&(value as u16 | 0x8000).to_be_bytes()),
		0x4000..=0x1FFF_FFFF => output.extend_from_slice(&(value | 0xC000_0000).to_be_bytes()),
		_ => return Err(DotNetError::TooLarge),
	}
	Ok(())
}

/// The metadata of an assembly.
#[derive(Debug, Clone)]
pub struct Metadata {
	version: Vec<u8>,
	pub tables: Tables,
	strings: Heap,
	user_strings: Heap,
	guids: Vec<u8>,
	blobs: Heap,
	other_streams: Vec<(String, Vec<u8>)>,
}

impl Metadata {
	/// Parses metadata, starting at its root.
	///
	/// # Errors
	/// Fails if it is malformed.
	pub fn parse(bytes: &[u8]) -> Result<Self, DotNetError> {
		let mut cursor = Cursor::at(bytes, 0);
		if cursor.u32()? != SIGNATURE {
			return Err(DotNetError::NotAnAssembly("it has no metadata"));
		}
		cursor.take(8)?;
		let version_size = cursor.u32()? as usize;
		let version = cursor.take(version_size)?.to_vec();
		cursor.u16()?;

		let mut tables = None;
		let mut strings = Heap::default();
		let mut user_strings = Heap::default();
		let mut guids = Vec::new();
		let mut blobs = Heap::default();
		let mut other_streams = Vec::new();
		for _ in 0..cursor.u16()? {
			let offset = cursor.u32()? as usize;
			let size = cursor.u32()? as usize;
			let mut name = String::new();
			loop {
				match cursor.u8()? {
					0 => break,
					character => name.push(character.into()),
				}
			}
			cursor.align(4);
			let content = Cursor::at(bytes, offset).take(size)?;
			match name.as_str() {
				TABLES => tables = Some(Tables::parse(content)?),
				STRINGS => strings = Heap::new(content),
				USER_STRINGS => user_strings = Heap::new(content),
				GUIDS => guids = content.to_vec(),
				BLOBS => blobs = Heap::new(content),
				_ => other_streams.push((name, content.to_vec())),
			}
		}
		let tables = tables.ok_or(DotNetError::Unsupported("its tables are not optimised"))?;
		Ok(Self {
			version,
			tables,
			strings,
			user_strings,
			guids,
			blobs,
			other_streams,
		})
	}

	/// Serialises the metadata.
	///
	/// # Errors
	/// Fails if it is too large for the format.
	pub fn to_bytes(&self) -> Result<Vec<u8>, DotNetError> {
		let tables = self.tables.to_bytes(HeapSizes {
			strings: self.strings.bytes.len(),
			guids: self.guids.len(),
			blobs: self.blobs.bytes.len(),
		});
		let mut streams: Vec<(&str, &[u8])> = vec![(TABLES, &tables)];
		for (name, content) in [
			(STRINGS, &self.strings.bytes),
			(USER_STRINGS, &self.user_strings.bytes),
			(GUIDS, &self.guids),
			(BLOBS, &self.blobs.bytes),
		] {
			if !content.is_empty() {
				streams.push((name, content));
			}
		}
		streams.extend(
			self.other_streams
				.iter()
				.map(|(name, content)| (name.as_str(), content.as_slice())),
		);

		let mut output = SIGNATURE.to_le_bytes().to_vec();
		output.extend_from_slice(&[1, 0, 1, 0, 0, 0, 0, 0]);
		output.extend_from_slice(&size_u32(self.version.len())?.to_le_bytes());
		output.extend_from_slice(&self.version);
		output.extend_from_slice(&[0, 0]);
		output.extend_from_slice(&(streams.len() as u16).to_le_bytes());

		let headers_size: usize = streams
			.iter()
			.map(|(name, _)| 8 + (name.len() + 1).next_multiple_of(4))
			.sum();
		let mut offset = output.len() + headers_size;
		for (name, content) in &streams {
			let size = content.len().next_multiple_of(4);
			output.extend_from_slice(&size_u32(offset)?.to_le_bytes());
			output.extend_from_slice(&size_u32(size)?.to_le_bytes());
			output.extend_from_slice(name.as_bytes());
			output.push(0);
			pad(&mut output, 4);
			offset += size;
		}
		for (_, content) in &streams {
			output.extend_from_slice(content);
			pad(&mut output, 4);
		}
		Ok(output)
	}

	/// # Errors
	/// Fails if there is no valid string at the offset.
	pub fn string(&self, offset: u32) -> Result<&str, DotNetError> {
		let bytes = self
			.strings
			.bytes
			.get(offset as usize..)
			.ok_or(DotNetError::Truncated)?;
		let end = bytes
			.iter()
			.position(|&byte| byte == 0)
			.ok_or(DotNetError::Truncated)?;
		std::str::from_utf8(&bytes[..end])
			.map_err(|_| DotNetError::Invalid("a name is not valid UTF-8"))
	}

	/// # Errors
	/// Fails if the heap would be too large.
	pub fn add_string(&mut self, text: &str) -> Result<u32, DotNetError> {
		if text.is_empty() {
			return Ok(0);
		}
		let mut item = text.as_bytes().to_vec();
		item.push(0);
		self.strings.add(item)
	}

	/// # Errors
	/// Fails if there is no valid blob at the offset.
	pub fn blob(&self, offset: u32) -> Result<&[u8], DotNetError> {
		self.blobs.sized_item(offset)
	}

	/// # Errors
	/// Fails if the heap would be too large.
	pub fn add_blob(&mut self, content: &[u8]) -> Result<u32, DotNetError> {
		let mut item = Vec::with_capacity(content.len() + 4);
		write_compressed(&mut item, size_u32(content.len())?)?;
		item.extend_from_slice(content);
		self.blobs.add(item)
	}

	/// Gets the text loaded by an `ldstr` instruction, from the row part of its token.
	///
	/// # Errors
	/// Fails if there is no valid text at the offset.
	pub fn user_string(&self, offset: u32) -> Result<String, DotNetError> {
		let (units, _) = self.user_strings.sized_item(offset)?.as_chunks::<2>();
		Ok(String::from_utf16_lossy(
			&units
				.iter()
				.map(|unit| u16::from_le_bytes(*unit))
				.collect::<Vec<_>>(),
		))
	}

	/// # Errors
	/// Fails if the heap would be too large.
	pub fn add_user_string(&mut self, text: &str) -> Result<u32, DotNetError> {
		let units: Vec<u16> = text.encode_utf16().collect();
		let mut item = Vec::with_capacity(units.len() * 2 + 5);
		write_compressed(&mut item, size_u32(units.len() * 2 + 1)?)?;
		item.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
		item.push(
			units
				.iter()
				.any(|&unit| needs_special_handling(unit))
				.into(),
		);
		match self.user_strings.add(item)? {
			offset if offset < 1 << 24 => Ok(offset),
			_ => Err(DotNetError::TooLarge),
		}
	}
}

/// Whether a character sets the flag which ends a user string, as listed in ECMA-335 II.24.2.4.
fn needs_special_handling(unit: u16) -> bool {
	matches!(unit, 0x01..=0x08 | 0x0E..=0x1F | 0x27 | 0x2D | 0x7F | 0x100..)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn compressed_integers_round_trip() {
		for (value, size) in [
			(0, 1),
			(0x7F, 1),
			(0x80, 2),
			(0x3FFF, 2),
			(0x4000, 4),
			(0x1FFF_FFFF, 4),
		] {
			let mut bytes = Vec::new();
			write_compressed(&mut bytes, value).unwrap();

			assert_eq!(bytes.len(), size);
			assert_eq!(read_compressed(&mut Cursor::at(&bytes, 0)), Ok(value));
		}
		assert!(write_compressed(&mut Vec::new(), 0x2000_0000).is_err());
		assert!(read_compressed(&mut Cursor::at(&[0xFF], 0)).is_err());
	}

	#[test]
	fn heaps_reuse_what_was_added() {
		let mut heap = Heap::default();

		assert_eq!(heap.add(vec![1, 2]), Ok(1));
		assert_eq!(heap.add(vec![3]), Ok(3));
		assert_eq!(heap.add(vec![1, 2]), Ok(1));
	}
}
