// SPDX-License-Identifier: BSL-1.0
//! The tables which describe the contents of an assembly, as laid out in ECMA-335 II.22.

use super::DotNetError;
use super::bytes::Cursor;

pub const TABLE_COUNT: usize = 0x2D;
const WIDE_STRINGS: u8 = 1;
const WIDE_GUIDS: u8 = 1 << 1;
const WIDE_BLOBS: u8 = 1 << 2;
const HAS_EXTRA_DATA: u8 = 1 << 6;
const NARROW_LIMIT: usize = 0x1_0000;

/// The number of a table, as used in tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TableId(pub u8);

macro_rules! table_ids {
	($($name:ident = $value:literal,)*) => {
		impl TableId { $(pub const $name: Self = Self($value);)* }
	};
}

table_ids! {
	MODULE = 0x00, TYPE_REF = 0x01, TYPE_DEF = 0x02, FIELD_PTR = 0x03, FIELD = 0x04, METHOD_PTR = 0x05,
	METHOD_DEF = 0x06, PARAM_PTR = 0x07, PARAM = 0x08, INTERFACE_IMPL = 0x09, MEMBER_REF = 0x0A,
	CONSTANT = 0x0B, CUSTOM_ATTRIBUTE = 0x0C, FIELD_MARSHAL = 0x0D, DECL_SECURITY = 0x0E,
	CLASS_LAYOUT = 0x0F, FIELD_LAYOUT = 0x10, STANDALONE_SIG = 0x11, EVENT_MAP = 0x12, EVENT_PTR = 0x13,
	EVENT = 0x14, PROPERTY_MAP = 0x15, PROPERTY_PTR = 0x16, PROPERTY = 0x17, METHOD_SEMANTICS = 0x18,
	METHOD_IMPL = 0x19, MODULE_REF = 0x1A, TYPE_SPEC = 0x1B, IMPL_MAP = 0x1C, FIELD_RVA = 0x1D,
	ENC_LOG = 0x1E, ENC_MAP = 0x1F, ASSEMBLY = 0x20, ASSEMBLY_PROCESSOR = 0x21, ASSEMBLY_OS = 0x22,
	ASSEMBLY_REF = 0x23, ASSEMBLY_REF_PROCESSOR = 0x24, ASSEMBLY_REF_OS = 0x25, FILE = 0x26,
	EXPORTED_TYPE = 0x27, MANIFEST_RESOURCE = 0x28, NESTED_CLASS = 0x29, GENERIC_PARAM = 0x2A,
	METHOD_SPEC = 0x2B, GENERIC_PARAM_CONSTRAINT = 0x2C,
}

/// The tables a coded index can refer to, by tag.
#[derive(Debug, PartialEq, Eq)]
pub struct CodedIndex {
	tag_bits: u32,
	tables: &'static [Option<TableId>],
}

macro_rules! coded_indices {
	($($name:ident($bits:literal) = [$($table:tt)*];)*) => {
		$(pub const $name: CodedIndex = CodedIndex { tag_bits: $bits, tables: &coded_indices!(@tables [] $($table)*) };)*
	};
	(@tables [$($done:tt)*]) => { [$($done)*] };
	(@tables [$($done:tt)*] _ $($rest:tt)*) => { coded_indices!(@tables [$($done)* None,] $($rest)*) };
	(@tables [$($done:tt)*] $table:ident $($rest:tt)*) => {
		coded_indices!(@tables [$($done)* Some(TableId::$table),] $($rest)*)
	};
}

coded_indices! {
	TYPE_DEF_OR_REF(2) = [TYPE_DEF TYPE_REF TYPE_SPEC];
	HAS_CONSTANT(2) = [FIELD PARAM PROPERTY];
	HAS_CUSTOM_ATTRIBUTE(5) = [
		METHOD_DEF FIELD TYPE_REF TYPE_DEF PARAM INTERFACE_IMPL MEMBER_REF MODULE DECL_SECURITY PROPERTY EVENT
		STANDALONE_SIG MODULE_REF TYPE_SPEC ASSEMBLY ASSEMBLY_REF FILE EXPORTED_TYPE MANIFEST_RESOURCE GENERIC_PARAM
		GENERIC_PARAM_CONSTRAINT METHOD_SPEC
	];
	HAS_FIELD_MARSHAL(1) = [FIELD PARAM];
	HAS_DECL_SECURITY(2) = [TYPE_DEF METHOD_DEF ASSEMBLY];
	MEMBER_REF_PARENT(3) = [TYPE_DEF TYPE_REF MODULE_REF METHOD_DEF TYPE_SPEC];
	HAS_SEMANTICS(1) = [EVENT PROPERTY];
	METHOD_DEF_OR_REF(1) = [METHOD_DEF MEMBER_REF];
	MEMBER_FORWARDED(1) = [FIELD METHOD_DEF];
	IMPLEMENTATION(2) = [FILE ASSEMBLY_REF EXPORTED_TYPE];
	CUSTOM_ATTRIBUTE_TYPE(3) = [_ _ METHOD_DEF MEMBER_REF];
	RESOLUTION_SCOPE(2) = [MODULE MODULE_REF ASSEMBLY_REF TYPE_REF];
	TYPE_OR_METHOD_DEF(1) = [TYPE_DEF METHOD_DEF];
}

/// Refers to a row of a table, where the first row is 1 and 0 is null.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Token {
	pub table: TableId,
	pub row: u32,
}

impl Token {
	#[must_use]
	pub const fn new(table: TableId, row: u32) -> Self {
		Self { table, row }
	}

	#[must_use]
	pub const fn from_value(value: u32) -> Self {
		Self::new(TableId((value >> 24) as u8), value & 0x00FF_FFFF)
	}

	#[must_use]
	pub const fn value(self) -> u32 {
		(self.table.0 as u32) << 24 | self.row
	}
}

impl CodedIndex {
	/// Decodes a coded index, where `None` is null.
	///
	/// # Errors
	/// Fails if the tag is not in use.
	pub fn decode(&self, value: u32) -> Result<Option<Token>, DotNetError> {
		let tag = value & ((1 << self.tag_bits) - 1);
		let table = self
			.tables
			.get(tag as usize)
			.copied()
			.flatten()
			.ok_or(DotNetError::Invalid("a coded index has an unknown tag"))?;
		let row = value >> self.tag_bits;
		Ok((row != 0).then_some(Token::new(table, row)))
	}

	/// Encodes a token.
	///
	/// # Errors
	/// Fails if this kind of index cannot refer to the token's table.
	pub fn encode(&self, token: Token) -> Result<u32, DotNetError> {
		self.tables
			.iter()
			.position(|table| *table == Some(token.table))
			.map(|tag| token.row << self.tag_bits | tag as u32)
			.ok_or(DotNetError::Invalid(
				"a coded index cannot refer to that table",
			))
	}
}

#[derive(Debug, Clone, Copy)]
enum Column {
	U16,
	U32,
	String,
	Guid,
	Blob,
	Index(TableId),
	Coded(&'static CodedIndex),
}

fn columns_of(table: TableId) -> &'static [Column] {
	use Column::{Blob, Coded, Guid, Index, String, U16, U32};
	use TableId as T;

	match table {
		T::MODULE => &[U16, String, Guid, Guid, Guid],
		T::TYPE_REF => &[Coded(&RESOLUTION_SCOPE), String, String],
		T::TYPE_DEF => &[
			U32,
			String,
			String,
			Coded(&TYPE_DEF_OR_REF),
			Index(T::FIELD),
			Index(T::METHOD_DEF),
		],
		T::FIELD_PTR => &[Index(T::FIELD)],
		T::FIELD | T::PROPERTY => &[U16, String, Blob],
		T::METHOD_PTR => &[Index(T::METHOD_DEF)],
		T::METHOD_DEF => &[U32, U16, U16, String, Blob, Index(T::PARAM)],
		T::PARAM_PTR => &[Index(T::PARAM)],
		T::PARAM => &[U16, U16, String],
		T::INTERFACE_IMPL => &[Index(T::TYPE_DEF), Coded(&TYPE_DEF_OR_REF)],
		T::MEMBER_REF => &[Coded(&MEMBER_REF_PARENT), String, Blob],
		T::CONSTANT => &[U16, Coded(&HAS_CONSTANT), Blob],
		T::CUSTOM_ATTRIBUTE => &[
			Coded(&HAS_CUSTOM_ATTRIBUTE),
			Coded(&CUSTOM_ATTRIBUTE_TYPE),
			Blob,
		],
		T::FIELD_MARSHAL => &[Coded(&HAS_FIELD_MARSHAL), Blob],
		T::DECL_SECURITY => &[U16, Coded(&HAS_DECL_SECURITY), Blob],
		T::CLASS_LAYOUT => &[U16, U32, Index(T::TYPE_DEF)],
		T::FIELD_LAYOUT | T::FIELD_RVA => &[U32, Index(T::FIELD)],
		T::STANDALONE_SIG | T::TYPE_SPEC => &[Blob],
		T::EVENT_MAP => &[Index(T::TYPE_DEF), Index(T::EVENT)],
		T::EVENT_PTR => &[Index(T::EVENT)],
		T::EVENT => &[U16, String, Coded(&TYPE_DEF_OR_REF)],
		T::PROPERTY_MAP => &[Index(T::TYPE_DEF), Index(T::PROPERTY)],
		T::PROPERTY_PTR => &[Index(T::PROPERTY)],
		T::METHOD_SEMANTICS => &[U16, Index(T::METHOD_DEF), Coded(&HAS_SEMANTICS)],
		T::METHOD_IMPL => &[
			Index(T::TYPE_DEF),
			Coded(&METHOD_DEF_OR_REF),
			Coded(&METHOD_DEF_OR_REF),
		],
		T::MODULE_REF => &[String],
		T::IMPL_MAP => &[U16, Coded(&MEMBER_FORWARDED), String, Index(T::MODULE_REF)],
		T::ENC_LOG => &[U32, U32],
		T::ENC_MAP | T::ASSEMBLY_PROCESSOR => &[U32],
		T::ASSEMBLY => &[U32, U16, U16, U16, U16, U32, Blob, String, String],
		T::ASSEMBLY_OS => &[U32, U32, U32],
		T::ASSEMBLY_REF => &[U16, U16, U16, U16, U32, Blob, String, String, Blob],
		T::ASSEMBLY_REF_PROCESSOR => &[U32, Index(T::ASSEMBLY_REF)],
		T::ASSEMBLY_REF_OS => &[U32, U32, U32, Index(T::ASSEMBLY_REF)],
		T::FILE => &[U32, String, Blob],
		T::EXPORTED_TYPE => &[U32, U32, String, String, Coded(&IMPLEMENTATION)],
		T::MANIFEST_RESOURCE => &[U32, U32, String, Coded(&IMPLEMENTATION)],
		T::NESTED_CLASS => &[Index(T::TYPE_DEF), Index(T::TYPE_DEF)],
		T::GENERIC_PARAM => &[U16, U16, Coded(&TYPE_OR_METHOD_DEF), String],
		T::METHOD_SPEC => &[Coded(&METHOD_DEF_OR_REF), Blob],
		T::GENERIC_PARAM_CONSTRAINT => &[Index(T::GENERIC_PARAM), Coded(&TYPE_DEF_OR_REF)],
		_ => &[],
	}
}

/// The column that a table must be sorted by, for tables whose rows are not referred to by tokens in code.
fn sort_column_of(table: TableId) -> Option<usize> {
	match table {
		TableId::INTERFACE_IMPL
		| TableId::CUSTOM_ATTRIBUTE
		| TableId::FIELD_MARSHAL
		| TableId::METHOD_IMPL
		| TableId::NESTED_CLASS => Some(0),
		TableId::CONSTANT | TableId::IMPL_MAP | TableId::FIELD_LAYOUT | TableId::FIELD_RVA => {
			Some(1)
		}
		TableId::CLASS_LAYOUT | TableId::METHOD_SEMANTICS => Some(2),
		_ => None,
	}
}

/// The rows of a table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
	width: usize,
	values: Vec<u32>,
}

impl Table {
	#[must_use]
	pub fn len(&self) -> usize {
		self.values.len().checked_div(self.width).unwrap_or(0)
	}

	#[must_use]
	pub fn is_empty(&self) -> bool {
		self.values.is_empty()
	}

	/// The columns of a row, where the first row is 1.
	#[must_use]
	pub fn row(&self, row: u32) -> Option<&[u32]> {
		let start = (row as usize).checked_sub(1)? * self.width;
		self.values.get(start..start + self.width)
	}

	pub fn row_mut(&mut self, row: u32) -> Option<&mut [u32]> {
		let start = (row as usize).checked_sub(1)? * self.width;
		self.values.get_mut(start..start + self.width)
	}

	pub fn rows(&self) -> impl ExactSizeIterator<Item = &[u32]> {
		self.values.chunks_exact(self.width.max(1))
	}

	fn sort_by_column(&mut self, column: usize) {
		if self.rows().is_sorted_by_key(|row| row[column]) {
			return;
		}
		let mut rows: Vec<Vec<u32>> = self.rows().map(<[u32]>::to_vec).collect();
		rows.sort_by_key(|row| row[column]);
		self.values = rows.concat();
	}
}

/// The sizes of the heaps, which decide how wide indices into them are.
#[derive(Debug, Clone, Copy)]
pub struct HeapSizes {
	pub strings: usize,
	pub guids: usize,
	pub blobs: usize,
}

struct Widths {
	strings: bool,
	guids: bool,
	blobs: bool,
	row_counts: [usize; TABLE_COUNT],
}

impl Widths {
	fn is_wide(&self, column: Column) -> bool {
		match column {
			Column::U16 => false,
			Column::U32 => true,
			Column::String => self.strings,
			Column::Guid => self.guids,
			Column::Blob => self.blobs,
			Column::Index(table) => self.row_counts[usize::from(table.0)] >= NARROW_LIMIT,
			Column::Coded(index) => index.tables.iter().flatten().any(|table| {
				self.row_counts[usize::from(table.0)] >= NARROW_LIMIT >> index.tag_bits
			}),
		}
	}
}

/// All tables of an assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tables {
	version: [u8; 2],
	sorted: u64,
	tables: Vec<Table>,
}

impl Tables {
	/// Parses the content of a `#~` stream.
	///
	/// # Errors
	/// Fails if it is truncated, or has unknown tables.
	pub fn parse(stream: &[u8]) -> Result<Self, DotNetError> {
		let mut cursor = Cursor::at(stream, 4);
		let version = cursor.array()?;
		let heap_flags = cursor.u8()?;
		cursor.u8()?;
		let present = u64::from_le_bytes(cursor.array()?);
		let sorted = u64::from_le_bytes(cursor.array()?);
		if present >> TABLE_COUNT != 0 {
			return Err(DotNetError::Unsupported("it has unknown tables"));
		}

		let mut row_counts = [0; TABLE_COUNT];
		for (table, count) in row_counts.iter_mut().enumerate() {
			if present & 1 << table != 0 {
				*count = cursor.u32()? as usize;
			}
		}
		if heap_flags & HAS_EXTRA_DATA != 0 {
			cursor.u32()?;
		}
		let widths = Widths {
			strings: heap_flags & WIDE_STRINGS != 0,
			guids: heap_flags & WIDE_GUIDS != 0,
			blobs: heap_flags & WIDE_BLOBS != 0,
			row_counts,
		};

		let tables = (0_u8..)
			.zip(row_counts)
			.map(|(table, count)| {
				let columns = columns_of(TableId(table));
				let wide: Vec<bool> = columns
					.iter()
					.map(|column| widths.is_wide(*column))
					.collect();
				let row_size: usize = wide.iter().map(|&wide| if wide { 4 } else { 2 }).sum();
				let mut rows = Cursor::at(
					cursor.take(count.checked_mul(row_size).ok_or(DotNetError::Truncated)?)?,
					0,
				);
				let mut values = Vec::with_capacity(count * columns.len());
				for _ in 0..count {
					for &wide in &wide {
						values.push(if wide {
							rows.u32()?
						} else {
							rows.u16()?.into()
						});
					}
				}
				Ok(Table {
					width: columns.len(),
					values,
				})
			})
			.collect::<Result<_, DotNetError>>()?;
		Ok(Self {
			version,
			sorted,
			tables,
		})
	}

	#[must_use]
	pub fn table(&self, table: TableId) -> &Table {
		&self.tables[usize::from(table.0)]
	}

	pub fn table_mut(&mut self, table: TableId) -> &mut Table {
		&mut self.tables[usize::from(table.0)]
	}

	/// Appends a row, and returns a token for it.
	///
	/// # Errors
	/// Fails if the table is full, or the number of columns is wrong.
	pub fn add_row(&mut self, table: TableId, columns: &[u32]) -> Result<Token, DotNetError> {
		let rows = self.table_mut(table);
		if columns.len() != rows.width {
			return Err(DotNetError::Invalid(
				"a row has the wrong number of columns",
			));
		}
		rows.values.extend_from_slice(columns);
		match u32::try_from(rows.len()) {
			Ok(row) if row < 1 << 24 => Ok(Token::new(table, row)),
			_ => Err(DotNetError::TooLarge),
		}
	}

	/// Serialises the tables to the content of a `#~` stream.
	#[must_use]
	pub fn to_bytes(&self, heaps: HeapSizes) -> Vec<u8> {
		let mut tables = self.tables.clone();
		for (id, table) in (0_u8..).zip(&mut tables) {
			if let Some(column) = sort_column_of(TableId(id)) {
				table.sort_by_column(column);
			}
		}

		let mut row_counts = [0; TABLE_COUNT];
		for (count, table) in row_counts.iter_mut().zip(&tables) {
			*count = table.len();
		}
		let widths = Widths {
			strings: heaps.strings >= NARROW_LIMIT,
			guids: heaps.guids / 16 >= NARROW_LIMIT,
			blobs: heaps.blobs >= NARROW_LIMIT,
			row_counts,
		};
		let flag = |wide, flag| if wide { flag } else { 0 };
		let present = (0..TABLE_COUNT)
			.filter(|&table| row_counts[table] > 0)
			.fold(0_u64, |bits, table| bits | 1 << table);

		let mut output = vec![0; 4];
		output.extend_from_slice(&self.version);
		output.push(
			flag(widths.strings, WIDE_STRINGS)
				| flag(widths.guids, WIDE_GUIDS)
				| flag(widths.blobs, WIDE_BLOBS),
		);
		output.push(1);
		output.extend_from_slice(&present.to_le_bytes());
		output.extend_from_slice(&self.sorted.to_le_bytes());
		for count in row_counts.into_iter().filter(|&count| count > 0) {
			output.extend_from_slice(&(count as u32).to_le_bytes());
		}
		for (id, table) in (0_u8..).zip(&tables) {
			let wide: Vec<bool> = columns_of(TableId(id))
				.iter()
				.map(|column| widths.is_wide(*column))
				.collect();
			for row in table.rows() {
				for (value, &wide) in row.iter().zip(&wide) {
					let size = if wide { 4 } else { 2 };
					output.extend_from_slice(&value.to_le_bytes()[..size]);
				}
			}
		}
		output
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const SMALL_HEAPS: HeapSizes = HeapSizes {
		strings: 1,
		guids: 16,
		blobs: 1,
	};

	fn empty() -> Tables {
		let mut header = vec![0; 24];
		header[4] = 2;
		Tables::parse(&header).unwrap()
	}

	#[test]
	fn coded_indices_round_trip() {
		let token = Token::new(TableId::MEMBER_REF, 77);

		assert_eq!(CUSTOM_ATTRIBUTE_TYPE.encode(token), Ok(77 << 3 | 3));
		assert_eq!(CUSTOM_ATTRIBUTE_TYPE.decode(77 << 3 | 3), Ok(Some(token)));
		assert_eq!(TYPE_DEF_OR_REF.decode(0), Ok(None));
		assert!(CUSTOM_ATTRIBUTE_TYPE.decode(8).is_err());
		assert!(TYPE_DEF_OR_REF.encode(token).is_err());
	}

	#[test]
	fn tokens_round_trip() {
		let token = Token::from_value(0x0600_0123);

		assert_eq!(token, Token::new(TableId::METHOD_DEF, 0x123));
		assert_eq!(token.value(), 0x0600_0123);
	}

	#[test]
	fn indices_widen_when_their_table_outgrows_two_bytes() {
		for count in [0x3FFF, 0x4000, 0xFFFF, 0x1_0000] {
			let mut tables = empty();
			for row in 1..=count {
				tables.add_row(TableId::TYPE_REF, &[0, row, 0]).unwrap();
			}
			let base = TYPE_DEF_OR_REF
				.encode(Token::new(TableId::TYPE_REF, count))
				.unwrap();
			tables
				.add_row(TableId::TYPE_DEF, &[1, 2, 3, base, 1, 1])
				.unwrap();
			let heaps = HeapSizes {
				strings: 0x2_0000,
				..SMALL_HEAPS
			};

			assert_eq!(
				Tables::parse(&tables.to_bytes(heaps)).unwrap(),
				tables,
				"{count}"
			);
		}
	}

	#[test]
	fn sorts_tables_which_are_searched_by_the_runtime() {
		let mut tables = empty();
		tables.add_row(TableId::NESTED_CLASS, &[5, 1]).unwrap();
		tables.add_row(TableId::NESTED_CLASS, &[3, 2]).unwrap();

		let written = Tables::parse(&tables.to_bytes(SMALL_HEAPS)).unwrap();

		assert_eq!(
			written
				.table(TableId::NESTED_CLASS)
				.rows()
				.collect::<Vec<_>>(),
			[[3, 2], [5, 1]]
		);
	}

	#[test]
	fn rejects_invalid_rows_and_streams() {
		assert!(empty().add_row(TableId::MODULE, &[1]).is_err());
		assert!(Tables::parse(&[0; 10]).is_err());
		let mut unknown = vec![0; 24];
		unknown[15] = 0x80;
		assert!(Tables::parse(&unknown).is_err());
		let mut truncated = vec![0; 28];
		truncated[8] = 1;
		truncated[24] = 9;
		assert_eq!(Tables::parse(&truncated), Err(DotNetError::Truncated));
	}
}
