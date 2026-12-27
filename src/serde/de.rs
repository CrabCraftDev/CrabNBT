use crate::error::{Error, Result};
use crate::nbt::utils::get_nbt_string;
use crate::nbt::utils::{slice_cursor::BinarySliceCursor, BYTE_ID, COMPOUND_ID, END_ID, LIST_ID};
use crate::NbtTag;
use serde::de::value::SeqDeserializer;
use serde::de::{self, DeserializeSeed, IntoDeserializer, MapAccess, SeqAccess, Visitor};
use serde::{forward_to_deserialize_any, Deserialize};
use std::borrow::Cow;
use std::hint::cold_path;
use std::io::Cursor;
use std::io::Seek;
use std::vec::IntoIter;

#[derive(Debug)]
pub struct Deserializer<'de> {
    input: BinarySliceCursor<'de>,
    tag_to_deserialize: Option<u8>,
    is_named: bool,
    // Average serde experience, sometimes when you deserialize a struct in a struct
    // It doesn't call `deserialize_identifier` but `deserialize_string`
    // So we need to know if we are currently deserializing a key or not
    is_deserializing_key: bool,
}

impl<'de> Deserializer<'de> {
    pub fn new(input: &'de [u8], is_named: bool) -> Self {
        Self::from_slice_cursor(BinarySliceCursor::new(input), is_named)
    }

    fn from_slice_cursor(slice_cursor: BinarySliceCursor<'de>, is_named: bool) -> Self {
        Deserializer {
            input: slice_cursor,
            tag_to_deserialize: None,
            is_named,
            is_deserializing_key: true,
        }
    }
}

/// Deserializes struct using Serde Deserializer from unnamed (network) NBT
pub fn from_bytes<'a, T>(s: &'a [u8]) -> Result<T>
where
    T: Deserialize<'a>,
{
    let mut deserializer = Deserializer::new(s, true);
    T::deserialize(&mut deserializer)
}

pub fn from_cursor<'a, T>(cursor: &'a mut Cursor<&[u8]>) -> Result<T>
where
    T: Deserialize<'a>,
{
    let start = usize::try_from(cursor.position()).unwrap_or(usize::MAX);
    let slice = cursor.get_ref().get(start..).unwrap_or(&[]);
    let mut deserializer = Deserializer::from_slice_cursor(BinarySliceCursor::new(slice), true);
    let result = T::deserialize(&mut deserializer);
    cursor.seek_relative(deserializer.input.position() as i64)?;
    result
}

/// Deserializes struct using Serde Deserializer from normal NBT
pub fn from_bytes_unnamed<'a, T>(s: &'a [u8]) -> Result<T>
where
    T: Deserialize<'a>,
{
    let mut deserializer = Deserializer::new(s, false);
    T::deserialize(&mut deserializer)
}

pub fn from_cursor_unnamed<'a, T>(cursor: &'a mut Cursor<&[u8]>) -> Result<T>
where
    T: Deserialize<'a>,
{
    let start = usize::try_from(cursor.position()).unwrap_or(usize::MAX);
    let slice = cursor.get_ref().get(start..).unwrap_or(&[]);
    let mut deserializer = Deserializer::from_slice_cursor(BinarySliceCursor::new(slice), false);
    let result = T::deserialize(&mut deserializer);
    cursor.seek_relative(deserializer.input.position() as i64)?;
    result
}

impl<'de> de::Deserializer<'de> for &mut Deserializer<'de> {
    type Error = Error;

    forward_to_deserialize_any!(i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 seq char str string bytes byte_buf tuple tuple_struct enum ignored_any unit unit_struct newtype_struct);

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        // Sometimes `deserialize_string` is called instead of `deserialize_identifier`
        if self.is_deserializing_key {
            return self.deserialize_identifier(visitor);
        }

        let tag_to_deserialize = self.tag_to_deserialize.unwrap();
        match tag_to_deserialize {
            LIST_ID => {
                let list_type = self.input.read_u8()?;
                let remaining_values = self.input.read_i32_be()?;
                if remaining_values < 0 {
                    return Err(Error::InvalidLength(remaining_values));
                }
                return visitor.visit_seq(ListAccess {
                    de: self,
                    list_type,
                    remaining_values,
                });
            }
            COMPOUND_ID => return self.deserialize_map(visitor),
            _ => {}
        };

        let result: Result<V::Value> = Ok(
            match NbtTag::deserialize_data_internal(&mut self.input, tag_to_deserialize)? {
                NbtTag::Byte(value) => visitor.visit_i8::<Error>(value)?,
                NbtTag::Short(value) => visitor.visit_i16::<Error>(value)?,
                NbtTag::Int(value) => visitor.visit_i32::<Error>(value)?,
                NbtTag::Long(value) => visitor.visit_i64::<Error>(value)?,
                NbtTag::Float(value) => visitor.visit_f32::<Error>(value)?,
                NbtTag::Double(value) => visitor.visit_f64::<Error>(value)?,
                NbtTag::String(value) => visitor.visit_string::<Error>(value)?,
                NbtTag::LongArray(value) => visitor
                    .visit_seq::<SeqDeserializer<IntoIter<i64>, Error>>(
                        value.into_deserializer(),
                    )?,
                NbtTag::IntArray(value) => visitor
                    .visit_seq::<SeqDeserializer<IntoIter<i32>, Error>>(
                        value.into_deserializer(),
                    )?,
                NbtTag::ByteArray(value) => {
                    // For compatibility, we serialize byte arrays as Vec<i8>
                    // It could be probably changed in the future
                    let array: Vec<_> = value.iter().map(|&byte| byte as i8).collect();
                    visitor.visit_seq::<SeqDeserializer<IntoIter<i8>, Error>>(
                        array.into_deserializer(),
                    )?
                }
                tag => unreachable!("{:?} should be handled differently", tag),
            },
        );
        self.tag_to_deserialize = None;
        result
    }

    fn deserialize_bool<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        if self.tag_to_deserialize.unwrap() == BYTE_ID {
            let value = self.input.read_u8()?;
            if value != 0 {
                return visitor.visit_bool(true);
            }
        }
        visitor.visit_bool(false)
    }

    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        visitor.visit_some(self)
    }

    fn deserialize_map<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        if self.tag_to_deserialize.is_none() {
            let next_byte = self.input.read_u8()?;
            if next_byte != COMPOUND_ID {
                return Err(Error::NoRootCompound(next_byte));
            }

            if self.is_named {
                // Compound name is never used, so we can skip it
                let length = self.input.read_u16_be()? as usize;
                self.input.skip(length)?;
            }
        }

        let value = visitor.visit_map(CompoundAccess { de: self })?;
        Ok(value)
    }

    fn deserialize_struct<V>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        self.deserialize_map(visitor)
    }

    fn deserialize_identifier<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        let str = get_nbt_string(&mut self.input)?;
        match str {
            Cow::Borrowed(str) => visitor.visit_str(str),
            Cow::Owned(str) => {
                cold_path();
                visitor.visit_string(str)
            }
        }
    }

    fn is_human_readable(&self) -> bool {
        false
    }
}

#[derive(Debug)]
struct CompoundAccess<'a, 'de: 'a> {
    de: &'a mut Deserializer<'de>,
}

impl<'de> MapAccess<'de> for CompoundAccess<'_, 'de> {
    type Error = Error;

    fn next_key_seed<K>(&mut self, seed: K) -> Result<Option<K::Value>>
    where
        K: DeserializeSeed<'de>,
    {
        let tag = self.de.input.read_u8()?;
        self.de.tag_to_deserialize = Some(tag);

        if tag == END_ID {
            return Ok(None);
        }

        self.de.is_deserializing_key = true;
        seed.deserialize(&mut *self.de).map(Some)
    }

    fn next_value_seed<V>(&mut self, seed: V) -> Result<V::Value>
    where
        V: DeserializeSeed<'de>,
    {
        self.de.is_deserializing_key = false;
        seed.deserialize(&mut *self.de)
    }
}

struct ListAccess<'a, 'de: 'a> {
    de: &'a mut Deserializer<'de>,
    remaining_values: i32,
    list_type: u8,
}

impl<'de> SeqAccess<'de> for ListAccess<'_, 'de> {
    type Error = Error;

    fn next_element_seed<E>(&mut self, seed: E) -> Result<Option<E::Value>>
    where
        E: DeserializeSeed<'de>,
    {
        if self.remaining_values == 0 {
            return Ok(None);
        }

        self.remaining_values -= 1;
        self.de.tag_to_deserialize = Some(self.list_type);
        seed.deserialize(&mut *self.de).map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        // Clamp to bytes actually remaining so a bogus declared length can't
        // make visitors preallocate huge buffers; it is only a hint.
        Some((self.remaining_values.max(0) as usize).min(self.de.input.remaining()))
    }
}
