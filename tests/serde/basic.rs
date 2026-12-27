use crab_nbt::error::Error;
use crab_nbt::serde::arrays::IntArray;
use crab_nbt::serde::bool::deserialize_option_bool;
use crab_nbt::serde::de::{from_bytes_unnamed, from_cursor, from_cursor_unnamed};
use crab_nbt::serde::ser::to_bytes_unnamed;
use crab_nbt::{nbt, Nbt, NbtCompound};
use serde::{Deserialize, Serialize};
use std::io::Cursor;

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Test {
    str: String,
    boolean: bool,
    #[serde(with = "IntArray")]
    array: Vec<i32>,
    list: Vec<i16>,
    sub: Inner,
    sub_vec: Vec<Inner>,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Inner {
    int: i32,
}

#[test]
fn test_serialize() {
    let test = Test {
        str: "hi ❤️".to_string(),
        boolean: false,
        array: vec![5, 6, 7],
        list: vec![1, 2, 3],
        sub: Inner { int: 5 },
        sub_vec: vec![Inner { int: 5 }],
    };
    let expected = nbt!("", {
        "str": "hi ❤️",
        "boolean": false,
        "array": [I; 5, 6, 7],
        "list": [1i16, 2i16, 3i16],
        "sub": {
            "int": 5
        },
        "sub_vec": [
            {
                "int": 5
            }
        ]
    });

    let bytes = to_bytes_unnamed(&test).unwrap();
    let nbt = Nbt::read_unnamed(&bytes).unwrap();
    assert_eq!(nbt, expected);
}

#[test]
fn test_deserialize() {
    let test = Vec::from(
        &nbt!("", {
            "str": "hi ❤️",
            "boolean": false,
            "array": [I; 5, 6, 7],
            "list": [1i16, 2i16, 3i16],
            "sub": {
                "int": 5
            },
            "sub_vec": []
        })
        .write_unnamed()[..],
    );
    let expected = Test {
        str: "hi ❤️".to_string(),
        boolean: false,
        array: vec![5, 6, 7],
        list: vec![1, 2, 3],
        sub: Inner { int: 5 },
        sub_vec: Vec::new(),
    };

    let parsed: Test = from_bytes_unnamed(&test).unwrap();
    assert_eq!(expected, parsed);
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Outer {
    #[serde(flatten)]
    pub content: InnerBool,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct InnerBool {
    #[serde(default, deserialize_with = "deserialize_option_bool")]
    pub bold: Option<bool>,
}

#[test]
fn boolean_flatten() {
    let nbt = Nbt::new(
        "root".to_owned(),
        NbtCompound::from_iter([("bold".to_owned(), false.into())]),
    );

    let parsed: Outer = from_bytes_unnamed(&nbt.write_unnamed()).unwrap();

    assert_eq!(
        parsed,
        Outer {
            content: InnerBool { bold: Some(false) },
        }
    )
}

#[test]
fn from_cursor_error_advances_position() {
    // Root compound with an empty name and an "int" field containing a string instead of an int
    let bytes: &[u8] = b"\x0a\x00\x00\x08\x00\x03int\x00\x01x\x00";
    let mut cursor = Cursor::new(bytes);
    assert!(from_cursor::<Inner>(&mut cursor).is_err());
    assert_eq!(cursor.position() as usize, bytes.len() - 1);
}

#[test]
fn deserialize_negative_list_len() {
    #[derive(Deserialize, Debug)]
    struct WithList {
        #[allow(dead_code)]
        list: Vec<i32>,
    }

    // Unnamed root compound with a "list" field: int (3) list of length -1
    let mut bytes = vec![0x0a, 0x09, 0x00, 0x04];
    bytes.extend_from_slice(b"list");
    bytes.push(0x03);
    bytes.extend_from_slice(&(-1_i32).to_be_bytes());
    bytes.push(0x00);
    assert!(from_bytes_unnamed::<WithList>(&bytes).is_err());
}

#[test]
fn from_cursor_past_end_returns_error() {
    let mut cursor = Cursor::new(&b"\x0a\x00\x00"[..]);
    cursor.set_position(10);
    assert!(matches!(
        from_cursor::<Inner>(&mut cursor),
        Err(Error::NoDataRemaining {
            requested: 1,
            available: 0
        })
    ));
    assert!(matches!(
        from_cursor_unnamed::<Inner>(&mut cursor),
        Err(Error::NoDataRemaining {
            requested: 1,
            available: 0
        })
    ));
}
