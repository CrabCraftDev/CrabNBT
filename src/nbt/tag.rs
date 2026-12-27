use crab_nbt::error::Error;
use crab_nbt::nbt::compound::NbtCompound;
use crab_nbt::nbt::utils::*;
use derive_more::From;
use std::cmp::Ordering;
use std::fmt::{self, Display, Formatter};
use std::io::Cursor;

use crate::nbt::slice_cursor::BinarySliceCursor;

/// Enum representing the different types of NBT tags.
/// Each variant corresponds to a different type of data that can be stored in an NBT tag.
#[repr(u8)]
#[derive(Clone, Debug, From)]
pub enum NbtTag {
    End = END_ID,
    Byte(i8) = BYTE_ID,
    Short(i16) = SHORT_ID,
    Int(i32) = INT_ID,
    Long(i64) = LONG_ID,
    Float(f32) = FLOAT_ID,
    Double(f64) = DOUBLE_ID,
    ByteArray(Vec<u8>) = BYTE_ARRAY_ID,
    String(String) = STRING_ID,
    List(Vec<NbtTag>) = LIST_ID,
    Compound(NbtCompound) = COMPOUND_ID,
    IntArray(Vec<i32>) = INT_ARRAY_ID,
    LongArray(Vec<i64>) = LONG_ARRAY_ID,
}

impl PartialEq for NbtTag {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Byte(a), Self::Byte(b)) => a == b,
            (Self::Short(a), Self::Short(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Long(a), Self::Long(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a.total_cmp(b) == Ordering::Equal,
            (Self::Double(a), Self::Double(b)) => a.total_cmp(b) == Ordering::Equal,
            (Self::ByteArray(a), Self::ByteArray(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            (Self::List(a), Self::List(b)) => a == b,
            (Self::Compound(a), Self::Compound(b)) => a == b,
            (Self::IntArray(a), Self::IntArray(b)) => a == b,
            (Self::LongArray(a), Self::LongArray(b)) => a == b,
            _ => self.get_type_id() == other.get_type_id(),
        }
    }
}

impl Eq for NbtTag {}

impl PartialOrd for NbtTag {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for NbtTag {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Byte(a), Self::Byte(b)) => a.cmp(b),
            (Self::Short(a), Self::Short(b)) => a.cmp(b),
            (Self::Int(a), Self::Int(b)) => a.cmp(b),
            (Self::Long(a), Self::Long(b)) => a.cmp(b),
            (Self::Float(a), Self::Float(b)) => a.total_cmp(b),
            (Self::Double(a), Self::Double(b)) => a.total_cmp(b),
            (Self::ByteArray(a), Self::ByteArray(b)) => a.cmp(b),
            (Self::String(a), Self::String(b)) => a.cmp(b),
            (Self::List(a), Self::List(b)) => a.cmp(b),
            (Self::Compound(a), Self::Compound(b)) => a.cmp(b),
            (Self::IntArray(a), Self::IntArray(b)) => a.cmp(b),
            (Self::LongArray(a), Self::LongArray(b)) => a.cmp(b),
            _ => self.get_type_id().cmp(&other.get_type_id()),
        }
    }
}

impl NbtTag {
    /// Returns the numeric id associated with the data type.
    pub const fn get_type_id(&self) -> u8 {
        // See https://doc.rust-lang.org/reference/items/enumerations.html#pointer-casting
        unsafe { *(self as *const Self as *const u8) }
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.serialize_into(&mut bytes);
        bytes
    }

    pub fn serialize_into(&self, bytes: &mut Vec<u8>) {
        bytes.push(self.get_type_id());
        self.serialize_data_into(bytes);
    }

    pub fn serialize_data(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.serialize_data_into(&mut bytes);
        bytes
    }

    pub fn serialize_data_into(&self, bytes: &mut Vec<u8>) {
        match self {
            NbtTag::End => {}
            NbtTag::Byte(byte) => bytes.extend_from_slice(&byte.to_be_bytes()),
            NbtTag::Short(short) => bytes.extend_from_slice(&short.to_be_bytes()),
            NbtTag::Int(int) => bytes.extend_from_slice(&int.to_be_bytes()),
            NbtTag::Long(long) => bytes.extend_from_slice(&long.to_be_bytes()),
            NbtTag::Float(float) => bytes.extend_from_slice(&float.to_be_bytes()),
            NbtTag::Double(double) => bytes.extend_from_slice(&double.to_be_bytes()),
            NbtTag::ByteArray(byte_array) => {
                bytes.extend_from_slice(&(byte_array.len() as i32).to_be_bytes());
                bytes.extend_from_slice(byte_array);
            }
            NbtTag::String(string) => serialize_str_into(string, bytes),
            NbtTag::List(list) => {
                let ty = list.first().map_or(END_ID, NbtTag::get_type_id);

                // Wrapper-shaped compounds are indistinguishable from the empty-key
                // wrappers used for heterogeneous lists, so they must be escaped too.
                let needs_wrappers = list.iter().any(|tag| {
                    tag.get_type_id() != ty || matches!(tag, NbtTag::Compound(c) if c.is_wrapper())
                });

                if !needs_wrappers {
                    bytes.extend_from_slice(&(ty).to_be_bytes());
                    bytes.extend_from_slice(&(list.len() as i32).to_be_bytes());
                    for tag in list {
                        tag.serialize_data_into(bytes);
                    }
                } else {
                    bytes.extend_from_slice(&(COMPOUND_ID).to_be_bytes());
                    bytes.extend_from_slice(&(list.len() as i32).to_be_bytes());
                    for tag in list {
                        match tag {
                            NbtTag::Compound(compound) if !compound.is_wrapper() => {
                                compound.serialize_content_into(bytes);
                            }
                            value => {
                                // Manually serialize value as a Compound, to avoid a Clone
                                bytes.extend_from_slice(&(value.get_type_id()).to_be_bytes());
                                bytes.extend_from_slice(&(0_u16).to_be_bytes()); // Empty string key
                                value.serialize_data_into(bytes);
                                bytes.extend_from_slice(&(END_ID).to_be_bytes());
                            }
                        }
                    }
                }
            }
            NbtTag::Compound(compound) => compound.serialize_content_into(bytes),
            NbtTag::IntArray(int_array) => {
                bytes.extend_from_slice(&(int_array.len() as i32).to_be_bytes());
                for int in int_array {
                    bytes.extend_from_slice(&int.to_be_bytes())
                }
            }
            NbtTag::LongArray(long_array) => {
                bytes.extend_from_slice(&(long_array.len() as i32).to_be_bytes());
                for long in long_array {
                    bytes.extend_from_slice(&long.to_be_bytes())
                }
            }
        }
    }

    pub fn size_hint(&self) -> (usize, usize) {
        fn same(v: usize) -> (usize, usize) {
            (v, v)
        }

        match self {
            NbtTag::End => same(1),
            NbtTag::Byte(_) => same(1),
            NbtTag::Short(_) => same(2),
            NbtTag::Int(_) => same(4),
            NbtTag::Long(_) => same(8),
            NbtTag::Float(_) => same(4),
            NbtTag::Double(_) => same(8),
            NbtTag::ByteArray(bytes) => same(ARRAY_LENGTH_PREFIX_SIZE + bytes.len()),
            NbtTag::IntArray(items) => {
                same(ARRAY_LENGTH_PREFIX_SIZE + items.len() * size_of::<i32>())
            }
            NbtTag::LongArray(items) => {
                same(ARRAY_LENGTH_PREFIX_SIZE + items.len() * size_of::<i64>())
            }
            NbtTag::List(nbt_tags) => nbt_tags
                .iter()
                .map(NbtTag::size_hint)
                .fold(same(LIST_HEADER_SIZE), |a, b| (a.0 + b.0, a.1 + b.1)),
            NbtTag::String(s) => (
                STRING_LENGTH_PREFIX_SIZE + s.len(),
                STRING_LENGTH_PREFIX_SIZE + s.len() * 2,
            ),
            NbtTag::Compound(compound) => compound.size_hint(),
        }
    }

    pub fn deserialize(bytes: &[u8]) -> Result<NbtTag, Error> {
        Self::deserialize_internal(&mut BinarySliceCursor::new(bytes))
    }

    pub fn deserialize_from_cursor(cursor: &mut Cursor<&[u8]>) -> Result<NbtTag, Error> {
        BinarySliceCursor::wrap_io_cursor(cursor, Self::deserialize_internal).flatten()
    }

    pub(crate) fn deserialize_internal(bytes: &mut BinarySliceCursor) -> Result<NbtTag, Error> {
        let tag_id = bytes.read_u8()?;
        Self::deserialize_data_internal(bytes, tag_id)
    }

    pub fn deserialize_data(bytes: &[u8], tag_id: u8) -> Result<NbtTag, Error> {
        Self::deserialize_data_internal(&mut BinarySliceCursor::new(bytes), tag_id)
    }

    pub fn deserialize_data_from_cursor(
        bytes: &mut Cursor<&[u8]>,
        tag_id: u8,
    ) -> Result<NbtTag, Error> {
        BinarySliceCursor::wrap_io_cursor(bytes, |cursor| {
            Self::deserialize_data_internal(cursor, tag_id)
        })
        .flatten()
    }

    pub(crate) fn deserialize_data_internal(
        bytes: &mut BinarySliceCursor,
        tag_id: u8,
    ) -> Result<NbtTag, Error> {
        match tag_id {
            END_ID => Ok(NbtTag::End),
            BYTE_ID => {
                let byte = bytes.read_i8()?;
                Ok(NbtTag::Byte(byte))
            }
            SHORT_ID => {
                let short = bytes.read_i16_be()?;
                Ok(NbtTag::Short(short))
            }
            INT_ID => {
                let int = bytes.read_i32_be()?;
                Ok(NbtTag::Int(int))
            }
            LONG_ID => {
                let long = bytes.read_i64_be()?;
                Ok(NbtTag::Long(long))
            }
            FLOAT_ID => {
                let float = bytes.read_f32_be()?;
                Ok(NbtTag::Float(float))
            }
            DOUBLE_ID => {
                let double = bytes.read_f64_be()?;
                Ok(NbtTag::Double(double))
            }
            BYTE_ARRAY_ID => {
                let raw_len = bytes.read_i32_be()?;
                let len = usize::try_from(raw_len).map_err(|_| Error::InvalidLength(raw_len))?;
                let byte_array = bytes.read(len)?.to_vec();
                Ok(NbtTag::ByteArray(byte_array))
            }
            STRING_ID => Ok(NbtTag::String(get_nbt_string(bytes)?.to_string())),
            LIST_ID => {
                let tag_type_id = bytes.read_u8()?;
                let len = bytes.read_i32_be()?;
                if len < 0 {
                    return Err(Error::InvalidLength(len));
                }
                // Don't trust the declared length for preallocation: cap the
                // capacity at what's actually left in the input so a bogus
                // header can't force a huge allocation. The Vec grows as
                // elements are really read.
                let mut list = Vec::with_capacity((len as usize).min(bytes.remaining()));
                let mut all_compounds = len != 0;
                let mut any_singletons = false;

                for _ in 0..len {
                    let tag = NbtTag::deserialize_data_internal(bytes, tag_type_id)?;

                    if let NbtTag::Compound(compound) = &tag {
                        if !any_singletons && compound.is_wrapper() {
                            any_singletons = true;
                        }
                    } else {
                        all_compounds = false;
                    }

                    list.push(tag);
                }

                if all_compounds && any_singletons {
                    for tag in &mut list {
                        match tag {
                            NbtTag::Compound(ref mut compound) if compound.is_wrapper() => {
                                *tag = compound.child_tags.remove(0).1;
                            }
                            _ => (),
                        }
                    }
                }

                Ok(NbtTag::List(list))
            }
            COMPOUND_ID => Ok(NbtTag::Compound(NbtCompound::deserialize_content_internal(
                bytes,
            )?)),
            INT_ARRAY_ID => {
                const BYTES: usize = size_of::<i32>();

                let raw_len = bytes.read_i32_be()?;
                let len = usize::try_from(raw_len).map_err(|_| Error::InvalidLength(raw_len))?;
                let numbers = read_array::<i32, BYTES, _>(bytes, len, i32::from_be_bytes)?;
                Ok(NbtTag::IntArray(numbers))
            }
            LONG_ARRAY_ID => {
                const BYTES: usize = size_of::<i64>();

                let raw_len = bytes.read_i32_be()?;
                let len = usize::try_from(raw_len).map_err(|_| Error::InvalidLength(raw_len))?;
                let numbers = read_array::<i64, BYTES, _>(bytes, len, i64::from_be_bytes)?;
                Ok(NbtTag::LongArray(numbers))
            }
            _ => Err(Error::UnknownTagId(tag_id)),
        }
    }

    pub fn extract_byte(&self) -> Option<i8> {
        match self {
            NbtTag::Byte(byte) => Some(*byte),
            _ => None,
        }
    }

    pub fn extract_short(&self) -> Option<i16> {
        match self {
            NbtTag::Short(short) => Some(*short),
            _ => None,
        }
    }

    pub fn extract_int(&self) -> Option<i32> {
        match self {
            NbtTag::Int(int) => Some(*int),
            _ => None,
        }
    }

    pub fn extract_long(&self) -> Option<i64> {
        match self {
            NbtTag::Long(long) => Some(*long),
            _ => None,
        }
    }

    pub fn extract_float(&self) -> Option<f32> {
        match self {
            NbtTag::Float(float) => Some(*float),
            _ => None,
        }
    }

    pub fn extract_double(&self) -> Option<f64> {
        match self {
            NbtTag::Double(double) => Some(*double),
            _ => None,
        }
    }

    pub fn extract_bool(&self) -> Option<bool> {
        match self {
            NbtTag::Byte(byte) => Some(*byte != 0),
            _ => None,
        }
    }

    pub fn extract_byte_array(&self) -> Option<&Vec<u8>> {
        match self {
            NbtTag::ByteArray(byte_array) => Some(byte_array),
            _ => None,
        }
    }

    pub fn extract_string(&self) -> Option<&String> {
        match self {
            NbtTag::String(string) => Some(string),
            _ => None,
        }
    }

    pub fn extract_list(&self) -> Option<&Vec<NbtTag>> {
        match self {
            NbtTag::List(list) => Some(list),
            _ => None,
        }
    }

    pub fn extract_compound(&self) -> Option<&NbtCompound> {
        match self {
            NbtTag::Compound(compound) => Some(compound),
            _ => None,
        }
    }

    pub fn extract_int_array(&self) -> Option<&Vec<i32>> {
        match self {
            NbtTag::IntArray(int_array) => Some(int_array),
            _ => None,
        }
    }

    pub fn extract_long_array(&self) -> Option<&Vec<i64>> {
        match self {
            NbtTag::LongArray(long_array) => Some(long_array),
            _ => None,
        }
    }
}

impl From<&str> for NbtTag {
    fn from(value: &str) -> Self {
        NbtTag::String(value.to_string())
    }
}

impl From<&[u8]> for NbtTag {
    fn from(value: &[u8]) -> Self {
        NbtTag::ByteArray(value.to_vec())
    }
}

impl From<bool> for NbtTag {
    fn from(value: bool) -> Self {
        NbtTag::Byte(value as i8)
    }
}

impl Display for NbtTag {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::End => Ok(()),
            Self::Byte(x) => write!(f, "{x}b"),
            Self::Short(x) => write!(f, "{x}s"),
            Self::Int(x) => write!(f, "{x}"),
            Self::Long(x) => write!(f, "{x}L"),
            // using debug here matches Minecraft on whole numbers (3.0 instead of 3)
            Self::Float(x) => write!(f, "{x:?}f"),
            Self::Double(x) => write!(f, "{x:?}d"),
            Self::ByteArray(arr) => write_listlike(f, "B; ", "B", arr.iter().map(|b| *b as i8)),
            Self::String(s) => write!(f, "{}", escape_string_value(s)),
            Self::List(list) => write_listlike(f, "", "", list),
            Self::Compound(compound) => write!(f, "{compound}"),
            Self::IntArray(arr) => write_listlike(f, "I; ", "", arr),
            Self::LongArray(arr) => write_listlike(f, "L; ", "L", arr),
        }
    }
}

fn write_listlike<T: Display, I: IntoIterator<Item = T>>(
    f: &mut Formatter<'_>,
    prefix: &'static str,
    affix: &'static str,
    arr: I,
) -> fmt::Result {
    write!(f, "[{prefix}")?;
    join_formatted(
        f,
        ", ",
        arr.into_iter()
            .map(|x| move |f: &mut Formatter<'_>| write!(f, "{x}{affix}")),
    )?;
    write!(f, "]")
}
