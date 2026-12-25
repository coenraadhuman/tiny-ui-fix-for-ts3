// SPDX-License-Identifier: BSL-1.0
//! The Portable Executable container around an assembly.

use super::DotNetError;
use super::bytes::{Cursor, overwrite, pad, size_u32};

const PE_POINTER_OFFSET: usize = 0x3C;
const PE_SIGNATURE: &[u8; 4] = b"PE\0\0";
const PE32: u16 = 0x10B;
const PE32_PLUS: u16 = 0x20B;
const SECTION_HEADER_SIZE: usize = 40;
const DIRECTORY_SIZE: usize = 8;
const CERTIFICATE_DIRECTORY: usize = 4;
const DEBUG_DIRECTORY: usize = 6;
const CLI_DIRECTORY: usize = 14;
const DEBUG_ENTRY_SIZE: usize = 28;
const SECTION_NAME: &[u8; 8] = b".tinyui\0";
const READABLE_CODE: u32 = 0x6000_0020;

const SECTION_COUNT_OFFSET: usize = 6;
const SYMBOL_TABLE_OFFSET: usize = 12;
const OPTIONAL_SIZE_OFFSET: usize = 20;
const OPTIONAL_HEADER_OFFSET: usize = 24;
const CODE_SIZE_OFFSET: usize = OPTIONAL_HEADER_OFFSET + 4;
const SECTION_ALIGNMENT_OFFSET: usize = OPTIONAL_HEADER_OFFSET + 32;
const FILE_ALIGNMENT_OFFSET: usize = OPTIONAL_HEADER_OFFSET + 36;
const IMAGE_SIZE_OFFSET: usize = OPTIONAL_HEADER_OFFSET + 56;
const HEADERS_SIZE_OFFSET: usize = OPTIONAL_HEADER_OFFSET + 60;
const CHECKSUM_OFFSET: usize = OPTIONAL_HEADER_OFFSET + 64;

#[derive(Debug, Clone, Copy)]
struct Section {
	virtual_address: u32,
	virtual_size: u32,
	raw_size: u32,
	raw_offset: u32,
}

/// A parsed executable, and its bytes.
#[derive(Debug, Clone)]
pub struct PeFile {
	bytes: Vec<u8>,
	pe_offset: usize,
	directories_offset: usize,
	sections_offset: usize,
	sections: Vec<Section>,
	section_alignment: u32,
	file_alignment: u32,
}

fn is_alignment(value: u32) -> bool {
	value.is_power_of_two() && value <= 0x10_0000
}

impl PeFile {
	/// Parses an executable.
	///
	/// # Errors
	/// Fails if the headers are invalid.
	pub fn parse(bytes: Vec<u8>) -> Result<Self, DotNetError> {
		if !bytes.starts_with(b"MZ") {
			return Err(DotNetError::NotAnAssembly("it has no DOS header"));
		}
		let u16_at = |offset| Cursor::at(&bytes, offset).u16();
		let u32_at = |offset| Cursor::at(&bytes, offset).u32();

		let pe_offset = u32_at(PE_POINTER_OFFSET)? as usize;
		if Cursor::at(&bytes, pe_offset).take(4)? != PE_SIGNATURE {
			return Err(DotNetError::NotAnAssembly("it has no PE header"));
		}
		let optional_offset = pe_offset + OPTIONAL_HEADER_OFFSET;
		let directories_offset = match u16_at(optional_offset)? {
			PE32 => optional_offset + 96,
			PE32_PLUS => optional_offset + 112,
			_ => return Err(DotNetError::NotAnAssembly("it has no optional header")),
		};
		if u32_at(directories_offset - 4)? as usize <= CLI_DIRECTORY {
			return Err(DotNetError::NotAnAssembly("it has no CLI header"));
		}
		let section_alignment = u32_at(pe_offset + SECTION_ALIGNMENT_OFFSET)?;
		let file_alignment = u32_at(pe_offset + FILE_ALIGNMENT_OFFSET)?;
		if !is_alignment(section_alignment) || !is_alignment(file_alignment) {
			return Err(DotNetError::Invalid("its sections are misaligned"));
		}

		let sections_offset =
			optional_offset + usize::from(u16_at(pe_offset + OPTIONAL_SIZE_OFFSET)?);
		let sections = (0..usize::from(u16_at(pe_offset + SECTION_COUNT_OFFSET)?))
			.map(|index| {
				let mut header =
					Cursor::at(&bytes, sections_offset + index * SECTION_HEADER_SIZE + 8);
				Ok(Section {
					virtual_size: header.u32()?,
					virtual_address: header.u32()?,
					raw_size: header.u32()?,
					raw_offset: header.u32()?,
				})
			})
			.collect::<Result<_, DotNetError>>()?;
		Ok(Self {
			pe_offset,
			directories_offset,
			sections_offset,
			sections,
			section_alignment,
			file_alignment,
			bytes,
		})
	}

	#[must_use]
	pub fn bytes(&self) -> &[u8] {
		&self.bytes
	}

	fn u32_at(&self, offset: usize) -> Result<u32, DotNetError> {
		Cursor::at(&self.bytes, offset).u32()
	}

	/// Finds where in the file a relative virtual address is.
	///
	/// # Errors
	/// Fails if no section holds the address.
	pub fn offset_of(&self, address: u32) -> Result<usize, DotNetError> {
		self.sections
			.iter()
			.find_map(|section| {
				let offset = address.checked_sub(section.virtual_address)?;
				(offset < section.raw_size).then(|| section.raw_offset as usize + offset as usize)
			})
			.ok_or(DotNetError::Invalid(
				"an address is outside of its sections",
			))
	}

	/// Finds where in the file the CLI header is.
	///
	/// # Errors
	/// Fails if there is none.
	pub fn cli_header_offset(&self) -> Result<usize, DotNetError> {
		match self.u32_at(self.directory_offset(CLI_DIRECTORY))? {
			0 => Err(DotNetError::NotAnAssembly("it has no CLI header")),
			address => self.offset_of(address),
		}
	}

	fn directory_offset(&self, directory: usize) -> usize {
		self.directories_offset + directory * DIRECTORY_SIZE
	}

	/// The address that a section added by [`Self::append_section`] will have.
	///
	/// # Errors
	/// Fails if there is no room for another section.
	pub fn next_section_address(&self) -> Result<u32, DotNetError> {
		self.sections
			.iter()
			.map(|section| {
				section
					.virtual_address
					.checked_add(section.virtual_size.max(section.raw_size))
			})
			.try_fold(0, |end, section_end| {
				section_end.map(|section_end| end.max(section_end))
			})
			.and_then(|end| end.checked_next_multiple_of(self.section_alignment))
			.ok_or(DotNetError::TooLarge)
	}

	/// Overwrites bytes of the file.
	///
	/// # Errors
	/// Fails if they are out of bounds.
	pub fn overwrite(&mut self, offset: usize, value: &[u8]) -> Result<(), DotNetError> {
		overwrite(&mut self.bytes, offset, value)
	}

	/// Adds a section with the given content, and returns the resulting file.
	///
	/// # Errors
	/// Fails if there is no room for another section.
	pub fn append_section(mut self, content: &[u8]) -> Result<Vec<u8>, DotNetError> {
		let address = self.next_section_address()?;
		let alignment = self.file_alignment as usize;
		let headers_end = self.sections_offset + self.sections.len() * SECTION_HEADER_SIZE;
		let old_body_start = self
			.sections
			.iter()
			.filter(|section| section.raw_size > 0)
			.map(|section| section.raw_offset as usize)
			.min()
			.ok_or(DotNetError::Invalid("it has no sections"))?;
		if old_body_start < headers_end || old_body_start > self.bytes.len() {
			return Err(DotNetError::Invalid("its headers overlap its sections"));
		}

		let headers_size = (headers_end + SECTION_HEADER_SIZE)
			.next_multiple_of(alignment)
			.max(old_body_start);
		if self
			.sections
			.iter()
			.any(|section| (section.virtual_address as usize) < headers_size)
		{
			return Err(DotNetError::Unsupported(
				"its headers have no room for another section",
			));
		}
		self.shift_file_offsets(size_u32(headers_size - old_body_start)?)?;

		let mut content = content.to_vec();
		let virtual_size = size_u32(content.len())?;
		pad(&mut content, alignment);
		let content_size = size_u32(content.len())?;

		let mut output = self.bytes[..headers_end].to_vec();
		output.extend_from_slice(SECTION_NAME);
		let content_offset =
			(headers_size + self.bytes.len() - old_body_start).next_multiple_of(alignment);
		for field in [
			virtual_size,
			address,
			content_size,
			size_u32(content_offset)?,
			0,
			0,
			0,
			READABLE_CODE,
		] {
			output.extend_from_slice(&field.to_le_bytes());
		}
		output.resize(headers_size, 0);
		output.extend_from_slice(&self.bytes[old_body_start..]);
		pad(&mut output, alignment);
		output.extend_from_slice(&content);

		let section_count =
			u16::try_from(self.sections.len() + 1).map_err(|_| DotNetError::TooLarge)?;
		let code_size = self
			.u32_at(self.pe_offset + CODE_SIZE_OFFSET)?
			.wrapping_add(content_size);
		let image_size = address
			.checked_add(virtual_size)
			.and_then(|end| end.checked_next_multiple_of(self.section_alignment))
			.ok_or(DotNetError::TooLarge)?;
		overwrite(
			&mut output,
			self.pe_offset + SECTION_COUNT_OFFSET,
			&section_count.to_le_bytes(),
		)?;
		for (offset, value) in [
			(CODE_SIZE_OFFSET, code_size),
			(IMAGE_SIZE_OFFSET, image_size),
			(HEADERS_SIZE_OFFSET, size_u32(headers_size)?),
			(CHECKSUM_OFFSET, 0),
		] {
			overwrite(&mut output, self.pe_offset + offset, &value.to_le_bytes())?;
		}
		Ok(output)
	}

	fn shift_file_offsets(&mut self, by: u32) -> Result<(), DotNetError> {
		let mut fields = vec![self.pe_offset + SYMBOL_TABLE_OFFSET];
		fields.extend(
			(0..self.sections.len())
				.map(|index| self.sections_offset + index * SECTION_HEADER_SIZE + 20),
		);
		let debug_directory = self.directory_offset(DEBUG_DIRECTORY);
		let debug_address = self.u32_at(debug_directory)?;
		if debug_address != 0 {
			let entries = self.offset_of(debug_address)?;
			let count = self.u32_at(debug_directory + 4)? as usize / DEBUG_ENTRY_SIZE;
			fields.extend((0..count).map(|index| entries + index * DEBUG_ENTRY_SIZE + 24));
		}
		for field in fields {
			let offset = self.u32_at(field)?;
			if offset != 0 {
				let shifted = offset.checked_add(by).ok_or(DotNetError::TooLarge)?;
				self.overwrite(field, &shifted.to_le_bytes())?;
			}
		}
		// An edited file's signature is invalid.
		self.overwrite(
			self.directory_offset(CERTIFICATE_DIRECTORY),
			&[0; DIRECTORY_SIZE],
		)
	}
}
