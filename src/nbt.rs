use crate::{error::Error, nbt::utils::slice_cursor::BinarySliceCursor};
use crab_nbt::nbt::compound::NbtCompound;
use crab_nbt::nbt::utils::*;
use std::fmt::{self, Display, Formatter};
use std::io::{Cursor, Write};
use std::ops::Deref;

pub mod compound;
pub mod tag;
pub mod utils;

/// Represents the main NBT structure.
/// It contains the root compound tag of the NBT structure and its associated name
#[derive(Clone, Debug, Default, PartialEq, PartialOrd)]
pub struct Nbt {
    pub name: String,
    pub root_tag: NbtCompound,
}

impl Nbt {
    pub fn new(name: String, tag: NbtCompound) -> Self {
        Nbt {
            name,
            root_tag: tag,
        }
    }

    pub fn read(bytes: &[u8]) -> Result<Nbt, Error> {
        Self::read_internal(&mut BinarySliceCursor::new(bytes))
    }

    pub fn read_from_cursor(cursor: &mut Cursor<&[u8]>) -> Result<Nbt, Error> {
        BinarySliceCursor::wrap_io_cursor(cursor, Self::read_internal).flatten()
    }

    pub(crate) fn read_internal(bytes: &mut BinarySliceCursor) -> Result<Nbt, Error> {
        let tag_type_id = bytes.read_u8()?;

        if tag_type_id != COMPOUND_ID {
            return Err(Error::NoRootCompound(tag_type_id));
        }

        Ok(Nbt {
            name: get_nbt_string(bytes)?.to_string(),
            root_tag: NbtCompound::deserialize_content_internal(bytes)?,
        })
    }

    /// Reads an NBT tag that doesn't contain the name of the root compound.
    /// Used in [Network NBT](https://wiki.vg/NBT#Network_NBT_(Java_Edition)).
    pub fn read_unnamed(bytes: &[u8]) -> Result<Nbt, Error> {
        Self::read_unnamed_internal(&mut BinarySliceCursor::new(bytes))
    }

    pub fn read_unnamed_from_cursor(cursor: &mut Cursor<&[u8]>) -> Result<Nbt, Error> {
        BinarySliceCursor::wrap_io_cursor(cursor, Self::read_unnamed_internal).flatten()
    }

    pub(crate) fn read_unnamed_internal(bytes: &mut BinarySliceCursor) -> Result<Nbt, Error> {
        let tag_type_id = bytes.read_u8()?;

        if tag_type_id != COMPOUND_ID {
            return Err(Error::NoRootCompound(tag_type_id));
        }

        Ok(Nbt {
            name: String::new(),
            root_tag: NbtCompound::deserialize_content_internal(bytes)?,
        })
    }

    pub fn write(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write_into(&mut bytes);
        bytes
    }

    pub fn write_into(&self, bytes: &mut Vec<u8>) {
        bytes.reserve(
            TAG_TYPE_ID_SIZE
                + STRING_LENGTH_PREFIX_SIZE
                + self.name.len()
                + self.root_tag.size_hint().0,
        );
        bytes.push(COMPOUND_ID);
        serialize_str_into(&self.name, bytes);
        self.root_tag.serialize_content_into(bytes);
    }

    pub fn write_to_writer<W: Write>(&self, mut writer: W) -> Result<(), Error> {
        writer.write_all(&self.write())?;
        Ok(())
    }

    /// Writes NBT tag, without name of root compound.
    /// Used in [Network NBT](https://wiki.vg/NBT#Network_NBT_(Java_Edition)).
    pub fn write_unnamed(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write_unnamed_into(&mut bytes);
        bytes
    }

    pub fn write_unnamed_into(&self, bytes: &mut Vec<u8>) {
        bytes.reserve(TAG_TYPE_ID_SIZE + self.root_tag.size_hint().0);
        bytes.push(COMPOUND_ID);
        self.root_tag.serialize_content_into(bytes);
    }

    pub fn write_unnamed_to_writer<W: Write>(&self, mut writer: W) -> Result<(), Error> {
        writer.write_all(&self.write_unnamed())?;
        Ok(())
    }
}

impl Deref for Nbt {
    type Target = NbtCompound;

    fn deref(&self) -> &Self::Target {
        &self.root_tag
    }
}

impl From<NbtCompound> for Nbt {
    fn from(value: NbtCompound) -> Self {
        Nbt::new(String::new(), value)
    }
}

impl<T> AsRef<T> for Nbt
where
    T: ?Sized,
    <Nbt as Deref>::Target: AsRef<T>,
{
    fn as_ref(&self) -> &T {
        self.deref().as_ref()
    }
}

impl AsMut<NbtCompound> for Nbt {
    fn as_mut(&mut self) -> &mut NbtCompound {
        &mut self.root_tag
    }
}

impl Display for Nbt {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{{\"{}\": {}}}", self.name, self.root_tag)
    }
}
