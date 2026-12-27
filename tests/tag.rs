use crab_nbt::{nbt, Nbt, NbtTag};

#[test]
fn serialize_data_string() {
    let test_string = b"\0\x0cHow are you?"; // Length (12) + String
    let serialized = NbtTag::String("How are you?".to_string()).serialize_data();
    assert_eq!(serialized.to_vec(), test_string)
}

#[test]
fn serialize_data() {
    let serialized = NbtTag::Long(2137).serialize_data();
    assert_eq!(serialized.to_vec(), 2137_i64.to_be_bytes().to_vec())
}

#[test]
fn deserialize_bigtest() {
    let bytes = Vec::from(include_bytes!("data/bigtest.nbt") as &[u8]);
    let nbt = Nbt::read(&bytes[..]).unwrap();
    let egg_name = nbt
        .get_compound("nested compound test")
        .and_then(|compound| compound.get_compound("egg"))
        .and_then(|compound| compound.get_string("name"))
        .unwrap();

    assert_eq!(egg_name, "Eggbert");
}

#[test]
fn network_nbt() {
    let expected_nbt = nbt!("", {
        "int": 1_i32,
        "nested": {
            "key": "value"
        }
    });

    let bytes = expected_nbt.write_unnamed();

    let nbt = Nbt::read_unnamed(&bytes[..]).unwrap();

    assert_eq!(nbt, expected_nbt);
}

#[test]
fn correct_end_tags() {
    let heightmap = nbt!("", {
        "WORLD_SURFACE": [L;],
    });

    let expected: &[u8] = b"\n\x0c\0\rWORLD_SURFACE\0\0\0\0\0";
    assert_eq!(&heightmap.write_unnamed()[..], expected)
}

#[test]
fn nested_tag_compounds() {
    let original_nbt = nbt!("", {
        "level1": {
            "nested": {
                "key": "value"
            }
        },
        "list": [
            {
                "key": "value"
            }
        ]
    });

    let bytes = original_nbt.write_unnamed();

    let deserialized_nbt = Nbt::read_unnamed(&bytes[..]).unwrap();

    assert_eq!(deserialized_nbt, original_nbt);
}

#[test]
fn deserialize_empty() {
    assert!(NbtTag::deserialize(&[]).is_err());
}

fn tag_with_len(tag_id: u8, len: i32) -> Vec<u8> {
    let mut bytes = vec![tag_id];
    bytes.extend_from_slice(&len.to_be_bytes());
    bytes
}

#[test]
fn deserialize_negative_byte_array_len() {
    // Byte array tag (7) with length -1 must error, not panic
    assert!(NbtTag::deserialize(&tag_with_len(7, -1)).is_err());
}

#[test]
fn deserialize_negative_int_array_len() {
    // Int array tag (11) with length -1 must error, not panic
    assert!(NbtTag::deserialize(&tag_with_len(11, -1)).is_err());
}

#[test]
fn deserialize_negative_long_array_len() {
    // Long array tag (12) with length -1 must error, not panic
    assert!(NbtTag::deserialize(&tag_with_len(12, -1)).is_err());
}

#[test]
fn deserialize_negative_list_len() {
    // List tag (9) of bytes (1) with length -1 must error, not panic
    let mut bytes = vec![9, 1];
    bytes.extend_from_slice(&(-1_i32).to_be_bytes());
    assert!(NbtTag::deserialize(&bytes).is_err());
}

#[test]
fn deserialize_oversized_array_len() {
    // Declared lengths far beyond the remaining input must error, not panic
    assert!(NbtTag::deserialize(&tag_with_len(7, i32::MAX)).is_err());
    assert!(NbtTag::deserialize(&tag_with_len(11, i32::MAX)).is_err());
    assert!(NbtTag::deserialize(&tag_with_len(12, i32::MAX)).is_err());
}

#[test]
fn deserialize_oversized_list_len() {
    // A huge declared list length with no elements behind it must error
    // quickly instead of preallocating for the claimed length
    let mut bytes = vec![9, 1];
    bytes.extend_from_slice(&i32::MAX.to_be_bytes());
    assert!(NbtTag::deserialize(&bytes).is_err());
}
