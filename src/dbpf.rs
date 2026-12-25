// SPDX-License-Identifier: BSL-1.0
//! Reading and writing of DBPF 2.0 packages, as used by The Sims 3.

use std::io::{self, Read, Seek, SeekFrom, Write};

use thiserror::Error;

use crate::refpack::{self, RefPackError};
use crate::resource_key::ResourceKey;

const HEADER_SIZE: usize = 96;
const MAGIC: &[u8; 4] = b"DBPF";
const MAJOR_VERSION: u32 = 2;
const INDEX_VERSION: u32 = 3;
const INDEX_FIELDS: usize = 8;
const FILE_SIZE_FLAG: u32 = 0x8000_0000;
const COMPRESSED: u16 = 0xFFFF;
const COMMITTED: u16 = 1;

const MAJOR_VERSION_OFFSET: usize = 4;
const INDEX_COUNT_OFFSET: usize = 36;
const LEGACY_INDEX_POSITION_OFFSET: usize = 40;
const INDEX_SIZE_OFFSET: usize = 44;
const INDEX_VERSION_OFFSET: usize = 60;
const INDEX_POSITION_OFFSET: usize = 64;

#[derive(Debug, Error)]
pub enum PackageError {
	#[error("could not read or write the package")]
	Io(#[from] io::Error),
	#[error("the file is not a DBPF 2.0 package")]
	NotAPackage,
	#[error("the package's index is truncated")]
	TruncatedIndex,
	#[error("resource {key} could not be decompressed")]
	Compression {
		key: ResourceKey,
		#[source]
		source: RefPackError,
	},
	#[error("the package would be larger than the format allows")]
	TooLarge,
}

/// Where a resource lives in a package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexEntry {
	pub key: ResourceKey,
	offset: u32,
	file_size: u32,
	memory_size: u32,
}

impl IndexEntry {
	/// A placeholder that hides a resource in a lower-priority package, and holds no data.
	#[must_use]
	pub fn is_deletion_marker(&self) -> bool {
		self.file_size == 1 && self.memory_size == u32::MAX
	}
}

/// A package opened for reading.
#[derive(Debug)]
pub struct PackageReader<R> {
	source: R,
	entries: Vec<IndexEntry>,
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
	let mut word = [0; 4];
	word.copy_from_slice(&bytes[offset..offset + 4]);
	u32::from_le_bytes(word)
}

fn parse_index(index: &[u8], count: usize) -> Result<Vec<IndexEntry>, PackageError> {
	let mut words = index
		.as_chunks::<4>()
		.0
		.iter()
		.map(|word| u32::from_le_bytes(*word));
	let mut next = || words.next().ok_or(PackageError::TruncatedIndex);

	let shared_fields = next()?;
	let is_shared = |field: usize| shared_fields & (1 << field) != 0;
	let mut fields = [0; INDEX_FIELDS];
	for (field, value) in fields.iter_mut().enumerate() {
		if is_shared(field) {
			*value = next()?;
		}
	}

	let mut entries = Vec::with_capacity(count.min(index.len() / 4));
	for _ in 0..count {
		for (field, value) in fields.iter_mut().enumerate() {
			if !is_shared(field) {
				*value = next()?;
			}
		}
		let [
			resource_type,
			group,
			instance_high,
			instance_low,
			offset,
			file_size,
			memory_size,
			_,
		] = fields;
		entries.push(IndexEntry {
			key: ResourceKey::new(
				resource_type,
				group,
				(u64::from(instance_high) << 32) | u64::from(instance_low),
			),
			offset,
			file_size: file_size & !FILE_SIZE_FLAG,
			memory_size,
		});
	}
	Ok(entries)
}

impl<R: Read + Seek> PackageReader<R> {
	/// Opens a package and reads its index.
	///
	/// # Errors
	/// Fails if the source cannot be read, or is not a valid package.
	pub fn open(mut source: R) -> Result<Self, PackageError> {
		let mut header = [0; HEADER_SIZE];
		source
			.read_exact(&mut header)
			.map_err(|error| match error.kind() {
				io::ErrorKind::UnexpectedEof => PackageError::NotAPackage,
				_ => PackageError::Io(error),
			})?;
		if &header[..4] != MAGIC || u32_at(&header, MAJOR_VERSION_OFFSET) != MAJOR_VERSION {
			return Err(PackageError::NotAPackage);
		}

		let count = u32_at(&header, INDEX_COUNT_OFFSET) as usize;
		if count == 0 {
			return Ok(Self {
				source,
				entries: Vec::new(),
			});
		}
		let position = match u32_at(&header, INDEX_POSITION_OFFSET) {
			0 => u32_at(&header, LEGACY_INDEX_POSITION_OFFSET),
			position => position,
		};
		let mut index = Vec::new();
		source.seek(SeekFrom::Start(u64::from(position)))?;
		source
			.by_ref()
			.take(u64::from(u32_at(&header, INDEX_SIZE_OFFSET)))
			.read_to_end(&mut index)?;

		let entries = parse_index(&index, count)?;
		Ok(Self { source, entries })
	}

	#[must_use]
	pub fn entries(&self) -> &[IndexEntry] {
		&self.entries
	}

	/// Reads and decompresses a resource.
	///
	/// # Errors
	/// Fails if the resource cannot be read or decompressed.
	pub fn read(&mut self, entry: &IndexEntry) -> Result<Vec<u8>, PackageError> {
		if entry.is_deletion_marker() {
			return Ok(Vec::new());
		}
		self.source.seek(SeekFrom::Start(u64::from(entry.offset)))?;
		let mut data = Vec::new();
		self.source
			.by_ref()
			.take(u64::from(entry.file_size))
			.read_to_end(&mut data)?;
		if data.len() != entry.file_size as usize {
			return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
		}
		if entry.file_size == entry.memory_size {
			return Ok(data);
		}
		refpack::decompress(&data).map_err(|source| PackageError::Compression {
			key: entry.key,
			source,
		})
	}
}

/// Whether resources are compressed when a package is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
	None,
	RefPack,
}

/// Writes a package with the given resources, in order.
///
/// # Errors
/// Fails if the destination cannot be written, or the package would exceed 4 GiB.
pub fn write_package<'a, W: Write>(
	mut destination: W,
	resources: impl IntoIterator<Item = (ResourceKey, &'a [u8])>,
	compression: Compression,
) -> Result<(), PackageError> {
	let size_of = |bytes: &[u8]| u32::try_from(bytes.len()).map_err(|_| PackageError::TooLarge);

	let mut body = Vec::new();
	let mut index = vec![0; 4];
	let mut count = 0_u32;
	for (key, data) in resources {
		let compressed = match compression {
			Compression::RefPack => refpack::compress(data),
			Compression::None => None,
		};
		let stored = compressed.as_deref().unwrap_or(data);
		let offset = u32::try_from(HEADER_SIZE + body.len()).map_err(|_| PackageError::TooLarge)?;
		for field in [
			key.resource_type,
			key.group,
			(key.instance >> 32) as u32,
			key.instance as u32,
			offset,
			size_of(stored)? | FILE_SIZE_FLAG,
			size_of(data)?,
		] {
			index.extend_from_slice(&field.to_le_bytes());
		}
		let flag = if compressed.is_some() { COMPRESSED } else { 0 };
		index.extend_from_slice(&flag.to_le_bytes());
		index.extend_from_slice(&COMMITTED.to_le_bytes());
		body.extend_from_slice(stored);
		count += 1;
	}

	let index_position =
		u32::try_from(HEADER_SIZE + body.len()).map_err(|_| PackageError::TooLarge)?;
	let mut header = [0; HEADER_SIZE];
	header[..4].copy_from_slice(MAGIC);
	for (offset, value) in [
		(MAJOR_VERSION_OFFSET, MAJOR_VERSION),
		(INDEX_COUNT_OFFSET, count),
		(INDEX_SIZE_OFFSET, size_of(&index)?),
		(INDEX_VERSION_OFFSET, INDEX_VERSION),
		(INDEX_POSITION_OFFSET, index_position),
	] {
		header[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
	}
	destination.write_all(&header)?;
	destination.write_all(&body)?;
	destination.write_all(&index)?;
	destination.flush()?;
	Ok(())
}

#[cfg(test)]
mod tests {
	use std::io::Cursor;

	use super::*;

	const LAYOUT: ResourceKey = ResourceKey::new(0x025c_95b6, 0, 0xf2d6_61e4_0c4a_404b);
	const SCRIPT: ResourceKey = ResourceKey::new(0x073f_aa07, 1, 0xf7c3_ade8_96d4_e765);

	fn package(resources: &[(ResourceKey, &[u8])], compression: Compression) -> Vec<u8> {
		let mut bytes = Vec::new();
		write_package(&mut bytes, resources.iter().copied(), compression).unwrap();
		bytes
	}

	#[test]
	fn reads_back_what_was_written() {
		let text = "layout ".repeat(100);
		let resources: [(_, &[u8]); 3] = [
			(LAYOUT, text.as_bytes()),
			(SCRIPT, b"xyz"),
			(ResourceKey::new(1, 2, 3), b""),
		];
		for compression in [Compression::None, Compression::RefPack] {
			let mut reader =
				PackageReader::open(Cursor::new(package(&resources, compression))).unwrap();
			let entries = reader.entries().to_vec();

			assert_eq!(entries.len(), resources.len());
			for (entry, (key, data)) in entries.iter().zip(&resources) {
				assert_eq!(entry.key, *key);
				assert_eq!(reader.read(entry).unwrap(), *data);
			}
		}
	}

	#[test]
	fn compression_shrinks_the_package() {
		let text = "layout ".repeat(100);
		let resources: [(_, &[u8]); 1] = [(LAYOUT, text.as_bytes())];

		assert!(
			package(&resources, Compression::RefPack).len()
				< package(&resources, Compression::None).len()
		);
	}

	#[test]
	fn reads_index_fields_shared_by_all_entries() {
		let words = [0b111_u32, 7, 8, 9, 10, 96, 5 | FILE_SIZE_FLAG, 5, 1 << 16];
		let index: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();

		let entries = parse_index(&index, 1).unwrap();

		assert_eq!(entries[0].key, ResourceKey::new(7, 8, (9 << 32) | 10));
		assert_eq!((entries[0].offset, entries[0].file_size), (96, 5));
	}

	#[test]
	fn deletion_markers_read_as_empty() {
		let mut bytes = package(&[(LAYOUT, b"x")], Compression::None);
		let memory_size = bytes.len() - 8;
		bytes[memory_size..memory_size + 4].copy_from_slice(&u32::MAX.to_le_bytes());
		let mut reader = PackageReader::open(Cursor::new(bytes)).unwrap();
		let entry = reader.entries()[0];

		assert!(entry.is_deletion_marker());
		assert!(reader.read(&entry).unwrap().is_empty());
	}

	#[test]
	fn rejects_files_that_are_not_packages() {
		for bytes in [&b"short"[..], &[0; HEADER_SIZE]] {
			assert!(matches!(
				PackageReader::open(Cursor::new(bytes)),
				Err(PackageError::NotAPackage)
			));
		}
	}

	#[test]
	fn rejects_a_truncated_index() {
		let mut bytes = package(&[(LAYOUT, b"x")], Compression::None);
		bytes.truncate(bytes.len() - 4);

		assert!(matches!(
			PackageReader::open(Cursor::new(bytes)),
			Err(PackageError::TruncatedIndex)
		));
	}
}
