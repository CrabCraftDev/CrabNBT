use std::borrow::Cow;

use std::fmt::{self, Display, Formatter};

use crate::{error::Error, nbt::utils::slice_cursor::BinarySliceCursor};
use simd_cesu8::decode;

pub(crate) mod slice_cursor;

pub const END_ID: u8 = 0;
pub const BYTE_ID: u8 = 1;
pub const SHORT_ID: u8 = 2;
pub const INT_ID: u8 = 3;
pub const LONG_ID: u8 = 4;
pub const FLOAT_ID: u8 = 5;
pub const DOUBLE_ID: u8 = 6;
pub const BYTE_ARRAY_ID: u8 = 7;
pub const STRING_ID: u8 = 8;
pub const LIST_ID: u8 = 9;
pub const COMPOUND_ID: u8 = 10;
pub const INT_ARRAY_ID: u8 = 11;
pub const LONG_ARRAY_ID: u8 = 12;

/// Size of the type-id byte preceding a tag (e.g. the root compound tag,
/// or a named child tag inside a compound).
pub(crate) const TAG_TYPE_ID_SIZE: usize = size_of::<u8>();
/// Size of the `End` tag id byte that terminates a compound's contents.
pub(crate) const END_TAG_SIZE: usize = TAG_TYPE_ID_SIZE;
/// Size of the length prefix preceding a string payload or a tag name.
pub(crate) const STRING_LENGTH_PREFIX_SIZE: usize = size_of::<u16>();
/// Size of the length prefix preceding an array or list payload: the
/// element/byte count stored as an `i32`.
pub(crate) const ARRAY_LENGTH_PREFIX_SIZE: usize = size_of::<i32>();
/// Size of a list header: its element type-id byte followed by its
/// [`ARRAY_LENGTH_PREFIX_SIZE`].
pub(crate) const LIST_HEADER_SIZE: usize = TAG_TYPE_ID_SIZE + ARRAY_LENGTH_PREFIX_SIZE;

pub fn get_nbt_string<'a>(bytes: &'a mut BinarySliceCursor) -> Result<Cow<'a, str>, Error> {
    let len = bytes.read_u16_be()? as usize;
    let string_bytes = bytes.read(len)?;
    decode(string_bytes).map_err(|_| Error::InvalidJavaString)
}

pub fn serialize_str_into(s: &str, bytes: &mut Vec<u8>) {
    bytes.extend_from_slice(&[0, 0]);
    let len_before = bytes.len();
    simd_cesu8::encode_into(s, bytes);
    let len_after = bytes.len();
    let len_written = &((len_after - len_before) as u16).to_be_bytes();
    bytes[len_before - 2] = len_written[0];
    bytes[len_before - 1] = len_written[1];
}

// This can be improved once rust-lang/rust#132980 is resolved:
// Instead of passing `BYTES` manually, we could use const generics, e.g. `size_of::<T>()`.
pub(crate) fn read_array<T, const N: usize, F>(
    bytes: &mut BinarySliceCursor,
    len: usize,
    from_be: F,
) -> Result<Vec<T>, Error>
where
    F: Fn([u8; N]) -> T,
{
    // Saturating so an overflowing length errors in `read` instead of wrapping
    let chunks: &[[u8; N]] = bytes.read(len.saturating_mul(N))?.as_chunks::<N>().0;
    if chunks.len() != len {
        core::hint::cold_path();
        panic!(
            "Unexpectedly got {} chunks instead of {} chunks",
            chunks.len(),
            len
        );
    }

    let mut out = Vec::with_capacity(len);
    for chunk in chunks {
        out.push(from_be(*chunk));
    }

    Ok(out)
}

/// like [T]::join, but allowing for formatting
/// Runs a sequence of formatting functions, interspersed with instances of `separator`
pub(crate) fn join_formatted<Separator, I, F>(
    f: &mut Formatter<'_>,
    separator: Separator,
    iterator: I,
) -> fmt::Result
where
    Separator: Clone + Display,
    I: IntoIterator<Item = F>,
    F: FnOnce(&mut Formatter<'_>) -> fmt::Result,
{
    let mut peekable = iterator.into_iter().peekable();
    while let Some(function) = peekable.next() {
        function(f)?;
        if peekable.peek().is_some() {
            write!(f, "{}", separator)?;
        }
    }
    Ok(())
}

pub(crate) fn escape_name(s: &str) -> String {
    let may_be_unquoted = !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == '.' || c == '_' || c == '+' || c == '-');
    if may_be_unquoted {
        s.to_owned()
    } else {
        escape_string_value(s)
    }
}

pub(crate) fn escape_string_value(s: &str) -> String {
    let mut output = String::with_capacity(s.len() + 2); // +2 because ""
    let mut chosen_quote = None;
    output.push('"'); // placeholder character until we know what quote to use
    for c in s.chars() {
        if c == '\\' {
            output.push('\\');
        } else if c == '"' || c == '\'' {
            if chosen_quote.is_none() {
                chosen_quote = Some(if c == '"' { '\'' } else { '"' });
            }
            if chosen_quote.map(|q| q == c).unwrap_or(false) {
                output.push('\\');
            }
        }
        output.push(c);
    }

    let escape_char = chosen_quote.unwrap_or('\"');
    output.replace_range(0..1, &escape_char.to_string());
    output.push(escape_char);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_name_no_quotes() {
        assert_eq!(escape_name("hello1234"), "hello1234");
        assert_eq!(escape_name("1234_hello__..WORLD"), "1234_hello__..WORLD");
        assert_eq!(escape_name("...boo"), "...boo");
    }

    #[test]
    fn escape_name_normal_quotes() {
        assert_eq!(escape_name("minecraft:damage"), "\"minecraft:damage\"");
        assert_eq!(escape_name("i haveaspace"), "\"i haveaspace\"");
        assert_eq!(escape_name("i have many spaces"), "\"i have many spaces\"");
        assert_eq!(escape_name("single'double\""), "\"single'double\\\"\"");
    }

    #[test]
    fn escape_name_single_quotes() {
        assert_eq!(
            escape_name("ineed\"special\"handling"),
            "'ineed\"special\"handling'"
        );
        assert_eq!(escape_name("double\"single'"), "'double\"single\\''")
    }
}
