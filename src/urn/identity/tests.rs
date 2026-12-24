//! `==`, `Hash` and `Ord` follow the text, across storages, and `Borrow<str>` finds a URN by its text.

use core::{cmp::Ordering, fmt::Debug, hash::BuildHasher, ops::Deref};
use std::{
    borrow::Cow,
    boxed::Box,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, hash_map::RandomState},
    string::String,
    sync::Arc,
    vec::Vec,
};

use crate::Urn;

/// Inputs that differ only where `==` sees a difference and `equivalent()` does not.
const INPUTS: &[&str] = &[
    "urn:ex:a",
    "URN:ex:a",
    "urn:ex:a#f",
    "urn:ex:%2a",
    "urn:ex:%2A",
    "urn:EX:a",
    "urn:ex:b?+r",
    "urn:ex:a?=q",
];

#[test]
fn equality_hash_and_order_follow_the_text_across_storages() {
    let state = RandomState::new();
    for &a in INPUTS {
        for &b in INPUTS {
            let borrowed = Urn::parse(a).unwrap();
            let owned: Urn<String> = Urn::parse(String::from(b)).unwrap();
            let cow = Urn::parse(Cow::Borrowed(b)).unwrap();
            let shared = Urn::parse(Arc::<str>::from(b)).unwrap();
            assert_eq!(borrowed == owned, a == b);
            assert_eq!(borrowed == cow, a == b);
            assert_eq!(borrowed == shared, a == b);
            assert_eq!(borrowed.partial_cmp(&owned), Some(a.cmp(b)));
            assert_eq!(Urn::parse(a).unwrap().cmp(&Urn::parse(b).unwrap()), a.cmp(b));
            assert_eq!(state.hash_one(&owned), state.hash_one(b));
            assert_eq!(state.hash_one(&shared), state.hash_one(b));
            assert_eq!(borrowed == *b, a == b);
            assert_eq!(*b == borrowed, a == b);
            assert_eq!(borrowed == b, a == b);
            assert_eq!(b == borrowed, a == b);
            #[cfg(feature = "alloc")]
            {
                let text = String::from(b);
                assert_eq!(borrowed == text, a == b);
                assert_eq!(text == borrowed, a == b);
                let text = Cow::Borrowed(b);
                assert_eq!(borrowed == text, a == b);
                assert_eq!(text == borrowed, a == b);
            }
        }
    }
}

/// Checks that `urn` equals `same` and differs from `other`, with the string on either side of `==`.
fn compares<S, T>(urn: &Urn<S>, same: &T, other: &T)
where
    S: Deref<Target = str>,
    Urn<S>: PartialEq<T>,
    T: ?Sized + PartialEq<Urn<S>> + Debug,
{
    assert!(urn == same, "{urn:?} == {same:?}");
    assert!(same == urn, "{same:?} == {urn:?}");
    assert!(urn != other, "{urn:?} != {other:?}");
    assert!(other != urn, "{other:?} != {urn:?}");
}

#[test]
fn a_string_compares_with_every_storage_on_either_side() {
    let borrowed = Urn::parse("urn:ex:a").unwrap();
    let owned: Urn<String> = borrowed.into_storage();
    let shared: Urn<Arc<str>> = borrowed.into_storage();
    let boxed: Urn<Box<str>> = borrowed.into_storage();
    let (same, other) = ("urn:ex:a", "urn:ex:A");
    compares(&borrowed, same, other);
    compares(&owned, same, other);
    compares(&shared, &same, &other);
    compares(&boxed, &same, &other);
    #[cfg(feature = "alloc")]
    {
        compares(&borrowed, &String::from(same), &String::from(other));
        compares(&shared, &String::from(same), &String::from(other));
        compares(&owned, &Cow::Borrowed(same), &Cow::<str>::Owned(String::from(other)));
        compares(&boxed, &Cow::Borrowed(same), &Cow::<str>::Owned(String::from(other)));
    }
}

#[test]
fn equal_text_is_the_only_equality() {
    let pairs = [("urn:ex:a", "URN:ex:a"), ("urn:ex:a", "urn:ex:a#f"), ("urn:ex:%2a", "urn:ex:%2A")];
    for (a, b) in pairs {
        let (a, b) = (Urn::parse(a).unwrap(), Urn::parse(b).unwrap());
        assert_ne!(a, b);
        assert!(a.equivalent(&b));
        assert_ne!(a.cmp(&b), Ordering::Equal);
    }
}

#[test]
fn maps_find_a_urn_by_its_text() {
    let urns: Vec<Urn<String>> = INPUTS.iter().map(|&text| Urn::parse(String::from(text)).unwrap()).collect();
    let hash_set: HashSet<Urn<String>> = urns.iter().cloned().collect();
    let hash_map: HashMap<Urn<String>, usize> = urns.iter().cloned().zip(0..).collect();
    let tree_set: BTreeSet<Urn<String>> = urns.iter().cloned().collect();
    let tree_map: BTreeMap<Urn<String>, usize> = urns.iter().cloned().zip(0..).collect();
    for (index, &text) in INPUTS.iter().enumerate() {
        assert!(hash_set.contains(text));
        assert_eq!(hash_map.get(text), Some(&index));
        assert!(tree_set.contains(text));
        assert_eq!(tree_map.get(text), Some(&index));
    }
    assert!(!hash_set.contains("urn:ex:zzz"));
}

/// Takes every storage through one conversion.
fn borrowed<'a>(urn: impl Into<Urn<&'a str>>) -> &'a str {
    urn.into().into_inner()
}

#[test]
fn borrowed_conversion_accepts_every_storage() {
    let owned: Urn<String> = Urn::parse(String::from("urn:ex:a")).unwrap();
    let shared: Urn<Arc<str>> = Urn::parse(Arc::from("urn:ex:b")).unwrap();
    let boxed: Urn<Box<str>> = Urn::parse(Box::from("urn:ex:c")).unwrap();
    let slice = Urn::parse("urn:ex:d").unwrap();
    assert_eq!(borrowed(&owned), "urn:ex:a");
    assert_eq!(borrowed(&shared), "urn:ex:b");
    assert_eq!(borrowed(&boxed), "urn:ex:c");
    let by_reference: &Urn<&str> = &slice;
    assert_eq!(Urn::from(by_reference).into_inner(), "urn:ex:d");
    assert_eq!(borrowed(slice), "urn:ex:d");
}

#[cfg(feature = "alloc")]
#[test]
fn conversions_keep_the_layout() {
    let slice = Urn::parse("urn:ex:a?+r?=q#f").unwrap();
    let owned: Urn = Urn::from(slice);
    assert_eq!(owned.layout, slice.layout);
    assert_eq!(owned.clone().into_storage::<Arc<str>>().layout, slice.layout);
    assert_eq!(String::from(owned.clone()), "urn:ex:a?+r?=q#f");
    assert_eq!(std::format!("{owned:?} {owned}"), "\"urn:ex:a?+r?=q#f\" urn:ex:a?+r?=q#f");
    assert_eq!(owned.as_borrowed().into_owned(), owned);
    let as_ref: &str = owned.as_ref();
    assert_eq!(as_ref, owned.as_str());
}

#[test]
fn a_urn_pads_like_its_text() {
    let urn = Urn::parse("urn:ex:a").unwrap();
    assert_eq!(
        std::format!("{urn:>10}|{urn:<10}|{urn:-^10}|{urn:?}"),
        "  urn:ex:a|urn:ex:a  |-urn:ex:a-|\"urn:ex:a\""
    );
}
