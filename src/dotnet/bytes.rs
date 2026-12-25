// SPDX-License-Identifier: BSL-1.0
//! Bounds-checked access to little-endian values.

use super::DotNetError;

/// Reads values from consecutive positions.
#[derive(Debug, Clone)]
pub struct Cursor<'a> {
	data: &'a [u8],
	position: usize,
}

impl<'a> Cursor<'a> {
	#[must_use]
	pub fn at(data: &'a [u8], position: usize) -> Self {
		Self { data, position }
	}

	#[must_use]
	pub fn position(&self) -> usize {
		self.position
	}

	/// # Errors
	/// Fails if there are fewer bytes left.
	pub fn take(&mut self, count: usize) -> Result<&'a [u8], DotNetError> {
		let end = self
			.position
			.checked_add(count)
			.ok_or(DotNetError::Truncated)?;
		let bytes = self
			.data
			.get(self.position..end)
			.ok_or(DotNetError::Truncated)?;
		self.position = end;
		Ok(bytes)
	}

	/// # Errors
	/// Fails if there are fewer bytes left.
	pub fn array<const N: usize>(&mut self) -> Result<[u8; N], DotNetError> {
		let mut array = [0; N];
		array.copy_from_slice(self.take(N)?);
		Ok(array)
	}

	/// # Errors
	/// Fails if there are no bytes left.
	pub fn u8(&mut self) -> Result<u8, DotNetError> {
		self.array().map(u8::from_le_bytes)
	}

	/// # Errors
	/// Fails if there are fewer bytes left.
	pub fn u16(&mut self) -> Result<u16, DotNetError> {
		self.array().map(u16::from_le_bytes)
	}

	/// # Errors
	/// Fails if there are fewer bytes left.
	pub fn u32(&mut self) -> Result<u32, DotNetError> {
		self.array().map(u32::from_le_bytes)
	}

	/// Moves to the next multiple of `alignment`.
	pub fn align(&mut self, alignment: usize) {
		self.position = self.position.next_multiple_of(alignment);
	}
}

/// Pads with zeroes up to a multiple of `alignment`.
pub fn pad(bytes: &mut Vec<u8>, alignment: usize) {
	bytes.resize(bytes.len().next_multiple_of(alignment), 0);
}

/// Overwrites the bytes at `offset`.
///
/// # Errors
/// Fails if they would not fit.
pub fn overwrite(bytes: &mut [u8], offset: usize, value: &[u8]) -> Result<(), DotNetError> {
	bytes
		.get_mut(offset..offset.saturating_add(value.len()))
		.ok_or(DotNetError::Truncated)?
		.copy_from_slice(value);
	Ok(())
}

/// Converts a size to the format's width.
///
/// # Errors
/// Fails if it does not fit.
pub fn size_u32(size: usize) -> Result<u32, DotNetError> {
	u32::try_from(size).map_err(|_| DotNetError::TooLarge)
}
