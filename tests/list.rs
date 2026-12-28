use crab_nbt::{NbtCompound, NbtTag};

#[track_caller]
fn assert_round_trip(tag: &NbtTag) {
    let serialized = tag.serialize();
    let deserialized = NbtTag::deserialize(&serialized).expect("list did not survive round trip");
    assert_eq!(&deserialized, tag);
}

#[test]
fn empty_list() {
    assert_round_trip(&NbtTag::List(vec![]));
}

#[test]
fn homogeneous_list() {
    assert_round_trip(&NbtTag::List(vec![1.into(), 2.into(), 3.into()]));
}

#[test]
fn heterogeneous_list() {
    assert_round_trip(&NbtTag::List(vec![
        1.into(),
        2.into(),
        3.into(),
        "four".into(),
        vec![5].into(),
        NbtCompound {
            child_tags: vec![("six".into(), 7.into())],
        }
        .into(),
    ]));
}

#[test]
fn compound_wrapper_in_list() {
    let wrapped_compound = NbtTag::Compound(NbtCompound::wrap(NbtTag::Int(1)));
    let plain_compound = NbtTag::Compound(NbtCompound {
        child_tags: vec![("six".into(), 7.into())],
    });

    assert_round_trip(&NbtTag::List(vec![
        wrapped_compound.clone(),
        plain_compound,
    ]));
    assert_round_trip(&NbtTag::List(vec![wrapped_compound]));
}
