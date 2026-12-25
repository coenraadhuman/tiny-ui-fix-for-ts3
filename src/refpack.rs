// SPDX-License-Identifier: BSL-1.0
//! The RefPack (QFS) compression used for resources in packages.

use thiserror::Error;

const MAGIC: u8 = 0xFB;
const SHORT_SIZE_FLAGS: u8 = 0x10;
const LONG_SIZE_FLAG: u8 = 0x80;
const LONG_SIZE_FLAGS: u8 = SHORT_SIZE_FLAGS | LONG_SIZE_FLAG;
const MAX_SHORT_SIZE: usize = 0x00FF_FFFF;
const MAX_OFFSET: usize = 0x2_0000;
const MAX_COPY: usize = 1028;
const MAX_LITERAL_RUN: usize = 112;
const HASH_BITS: u32 = 16;
const MAX_CHAIN: usize = 48;
const NIL: u32 = u32::MAX;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RefPackError {
	#[error("compressed data ended unexpectedly")]
	Truncated,
	#[error("compressed data does not have a RefPack header")]
	InvalidHeader,
	#[error("a back-reference points before the start of the data")]
	InvalidOffset,
	#[error("expected {expected} decompressed bytes but got {actual}")]
	SizeMismatch { expected: usize, actual: usize },
}

struct Input<'a> {
	data: &'a [u8],
	position: usize,
}

impl<'a> Input<'a> {
	fn byte(&mut self) -> Result<usize, RefPackError> {
		self.take(1).map(|bytes| usize::from(bytes[0]))
	}

	fn take(&mut self, count: usize) -> Result<&'a [u8], RefPackError> {
		let end = self.position + count;
		let bytes = self
			.data
			.get(self.position..end)
			.ok_or(RefPackError::Truncated)?;
		self.position = end;
		Ok(bytes)
	}
}

/// Decompresses a RefPack stream, header included.
///
/// # Errors
/// Fails if the stream is malformed or does not decompress to its declared size.
pub fn decompress(data: &[u8]) -> Result<Vec<u8>, RefPackError> {
	let mut input = Input { data, position: 0 };
	let flags = input.byte()?;
	if input.byte()? != usize::from(MAGIC) {
		return Err(RefPackError::InvalidHeader);
	}
	let size_width = if flags & usize::from(LONG_SIZE_FLAG) != 0 {
		4
	} else {
		3
	};
	let expected = input
		.take(size_width)?
		.iter()
		.fold(0, |size, &byte| (size << 8) | usize::from(byte));

	// The declared size is untrusted, so it only bounds the initial allocation.
	let mut output = Vec::with_capacity(expected.min(data.len().saturating_mul(8)));

	loop {
		let b0 = input.byte()?;
		let (literals, copy, offset) = match b0 {
			0x00..=0x7F => {
				let b1 = input.byte()?;
				(b0 & 3, ((b0 & 0x1C) >> 2) + 3, ((b0 & 0x60) << 3) + b1 + 1)
			}
			0x80..=0xBF => {
				let b1 = input.byte()?;
				let b2 = input.byte()?;
				(b1 >> 6, (b0 & 0x3F) + 4, ((b1 & 0x3F) << 8) + b2 + 1)
			}
			0xC0..=0xDF => {
				let b1 = input.byte()?;
				let b2 = input.byte()?;
				let b3 = input.byte()?;
				(
					b0 & 3,
					((b0 & 0x0C) << 6) + b3 + 5,
					((b0 & 0x10) << 12) + (b1 << 8) + b2 + 1,
				)
			}
			0xE0..=0xFB => (((b0 & 0x1F) + 1) << 2, 0, 0),
			_ => (b0 & 3, 0, 0),
		};

		output.extend_from_slice(input.take(literals)?);

		if copy > 0 {
			let start = output
				.len()
				.checked_sub(offset)
				.ok_or(RefPackError::InvalidOffset)?;
			for index in start..start + copy {
				output.push(output[index]);
			}
		}
		if output.len() > expected || b0 >= 0xFC {
			break;
		}
	}

	if output.len() == expected {
		Ok(output)
	} else {
		Err(RefPackError::SizeMismatch {
			expected,
			actual: output.len(),
		})
	}
}

struct Match {
	length: usize,
	offset: usize,
}

struct MatchFinder<'a> {
	data: &'a [u8],
	heads: Vec<u32>,
	previous: Vec<u32>,
}

impl<'a> MatchFinder<'a> {
	fn new(data: &'a [u8]) -> Self {
		Self {
			data,
			heads: vec![NIL; 1 << HASH_BITS],
			previous: vec![NIL; data.len()],
		}
	}

	fn hash(&self, position: usize) -> Option<usize> {
		let bytes = self.data.get(position..position + 3)?;
		let word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0]);
		Some((word.wrapping_mul(0x9E37_79B1) >> (32 - HASH_BITS)) as usize)
	}

	fn insert(&mut self, position: usize) {
		if let Some(hash) = self.hash(position) {
			self.previous[position] = self.heads[hash];
			self.heads[hash] = position as u32;
		}
	}

	fn longest(&self, position: usize) -> Option<Match> {
		let mut candidate = self.heads[self.hash(position)?];
		let limit = (self.data.len() - position).min(MAX_COPY);
		let mut best: Option<Match> = None;

		for _ in 0..MAX_CHAIN {
			if candidate == NIL {
				break;
			}
			let start = candidate as usize;
			let offset = position - start;
			if offset > MAX_OFFSET {
				break;
			}
			let length = self.data[start..]
				.iter()
				.zip(&self.data[position..position + limit])
				.take_while(|(a, b)| a == b)
				.count();
			if length >= minimum_copy(offset) && best.as_ref().is_none_or(|b| length > b.length) {
				best = Some(Match { length, offset });
				if length == limit {
					break;
				}
			}
			candidate = self.previous[start];
		}
		best
	}
}

fn minimum_copy(offset: usize) -> usize {
	match offset {
		0..=0x400 => 3,
		0x401..=0x4000 => 4,
		_ => 5,
	}
}

fn write_literal_runs(output: &mut Vec<u8>, mut literals: &[u8]) -> usize {
	while literals.len() > 3 {
		let run = (literals.len() & !3).min(MAX_LITERAL_RUN);
		output.push(0xE0 | ((run >> 2) - 1) as u8);
		output.extend_from_slice(&literals[..run]);
		literals = &literals[run..];
	}
	literals.len()
}

fn write_copy(output: &mut Vec<u8>, literals: &[u8], found: &Match) {
	let count = literals.len();
	let offset = found.offset - 1;
	let length = found.length;
	if length <= 10 && offset < 0x400 {
		output.push((((offset >> 3) & 0x60) | ((length - 3) << 2) | count) as u8);
		output.push(offset as u8);
	} else if length <= 67 && offset < 0x4000 {
		output.push((0x80 | (length - 4)) as u8);
		output.push(((count << 6) | (offset >> 8)) as u8);
		output.push(offset as u8);
	} else {
		let extra = length - 5;
		output.push((0xC0 | ((offset >> 12) & 0x10) | ((extra >> 6) & 0x0C) | count) as u8);
		output.push((offset >> 8) as u8);
		output.push(offset as u8);
		output.push(extra as u8);
	}
	output.extend_from_slice(literals);
}

/// Compresses data to a RefPack stream, or returns `None` when that would not make it smaller.
#[must_use]
pub fn compress(data: &[u8]) -> Option<Vec<u8>> {
	let size = u32::try_from(data.len()).ok()?;
	let mut output = Vec::with_capacity(data.len() / 2);
	if data.len() > MAX_SHORT_SIZE {
		output.extend_from_slice(&[LONG_SIZE_FLAGS, MAGIC]);
		output.extend_from_slice(&size.to_be_bytes());
	} else {
		output.extend_from_slice(&[SHORT_SIZE_FLAGS, MAGIC]);
		output.extend_from_slice(&size.to_be_bytes()[1..]);
	}

	let mut finder = MatchFinder::new(data);
	let mut literal_start = 0;
	let mut position = 0;
	while position < data.len() {
		let Some(found) = finder.longest(position) else {
			finder.insert(position);
			position += 1;
			continue;
		};
		let remaining = write_literal_runs(&mut output, &data[literal_start..position]);
		write_copy(&mut output, &data[position - remaining..position], &found);
		let end = position + found.length;
		for covered in position..end {
			finder.insert(covered);
		}
		position = end;
		literal_start = end;
	}
	let remaining = write_literal_runs(&mut output, &data[literal_start..]);
	output.push(0xFC | remaining as u8);
	output.extend_from_slice(&data[data.len() - remaining..]);

	(output.len() < data.len()).then_some(output)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn noise(length: usize, mut state: u32) -> Vec<u8> {
		(0..length)
			.map(|_| {
				state ^= state << 13;
				state ^= state >> 17;
				state ^= state << 5;
				state as u8
			})
			.collect()
	}

	fn assert_round_trips(data: &[u8]) {
		let compressed = compress(data).expect("the data is compressible");
		assert!(decompress(&compressed).expect("the stream is valid") == data);
	}

	#[test]
	fn decompresses_each_kind_of_command() {
		let stream = [
			0x10, 0xFB, 0, 0, 18, // 18 bytes
			0xE0, b'a', b'b', b'c', b'd', // four literals
			0x01, 0x03, b'e', // one literal, then copy 3 from 4 back
			0x80, 0x00, 0x01, // copy 4 from 2 back
			0xC0, 0x00, 0x00, 0x00, // copy 5 from 1 back
			0xFD, b'z', // one literal, stop
		];

		assert_eq!(
			decompress(&stream).unwrap(),
			b"abcdebcdcdcdddddd"
				.iter()
				.copied()
				.chain(*b"z")
				.collect::<Vec<_>>()
		);
	}

	#[test]
	fn round_trips_repetitive_text() {
		assert_round_trips(
			"<prop name=\"Area\" value=\"0,0,10,10\"/>\r\n"
				.repeat(500)
				.as_bytes(),
		);
	}

	#[test]
	fn round_trips_matches_at_every_offset_class() {
		for gap in [10, 0x3FF, 0x400, 0x401, 0x3FFF, 0x4000, 0x4001, 0x1_FF00] {
			for length in [3, 4, 5, 10, 11, 67, 68, 1028, 1029, 3000] {
				let phrase = noise(length, 7);
				let mut data = phrase.clone();
				data.extend(noise(gap, 99));
				data.extend(&phrase);
				data.extend(vec![0; 4096]);
				assert_round_trips(&data);
			}
		}
	}

	#[test]
	fn round_trips_data_that_needs_a_four_byte_size() {
		assert_round_trips(&vec![42; MAX_SHORT_SIZE + 1]);
	}

	#[test]
	fn declines_to_compress_incompressible_data() {
		assert_eq!(compress(&noise(1000, 1)), None);
		assert_eq!(compress(&[]), None);
	}

	#[test]
	fn rejects_malformed_streams() {
		assert_eq!(decompress(&[]), Err(RefPackError::Truncated));
		assert_eq!(
			decompress(&[0x10, 0, 0, 0, 0]),
			Err(RefPackError::InvalidHeader)
		);
		assert_eq!(
			decompress(&[0x10, 0xFB, 0, 0, 9, 0x00, 0x00]),
			Err(RefPackError::InvalidOffset)
		);
		assert_eq!(
			decompress(&[0x10, 0xFB, 0, 0, 9, 0xE0, 1]),
			Err(RefPackError::Truncated)
		);
		assert_eq!(
			decompress(&[0x10, 0xFB, 0, 0, 9, 0xFC]),
			Err(RefPackError::SizeMismatch {
				expected: 9,
				actual: 0
			})
		);
	}
}
