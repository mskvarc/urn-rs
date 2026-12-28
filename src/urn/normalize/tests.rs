//! The normal form, its flags, and equivalence.

use proptest::{
    prelude::{Just, Strategy, prop, prop_oneof, proptest},
    sample::select,
};
#[cfg(feature = "alloc")]
use std::borrow::Cow;
#[cfg(feature = "alloc")]
use std::string::String;
use std::{vec, vec::Vec};

use crate::{Urn, urn::normalize::equal_names};

#[cfg(feature = "alloc")]
#[test]
fn normalized_changes_only_case_where_rfc_8141_allows() {
    let cases = [
        ("URN:EXAMPLE:a%7e", "urn:example:a%7E"),
        ("uRn:eXaMpLe:%3d%3a?=aoiwnfuafo", "urn:example:%3D%3A?=aoiwnfuafo"),
        ("urn:example:a?+%2a?=%2b#%2c", "urn:example:a?+%2A?=%2B#%2C"),
        ("urn:example:a/../b", "urn:example:a/../b"),
        ("urn:example:a~b", "urn:example:a~b"),
        ("urn:example:a?+R?=Q#F", "urn:example:a?+R?=Q#F"),
        ("urn:ex:%c3%a9", "urn:ex:%C3%A9"),
    ];
    for (input, expected) in cases {
        let urn = Urn::parse(input).unwrap();
        let normal = urn.normalized();
        assert_eq!(normal.as_str(), expected, "{input:?}");
        assert!(normal.is_normalized(), "{input:?}");
        assert_eq!(normal, Urn::parse(expected).unwrap(), "{input:?}");
        assert_eq!(normal.layout, Urn::parse(expected).unwrap().layout, "{input:?}");
        let owned: Urn = input.parse().unwrap();
        assert_eq!(owned.into_normalized().as_str(), expected, "{input:?}");
        assert_eq!(Urn::parse_normalized(input).unwrap().as_str(), expected, "{input:?}");
        assert_eq!(Urn::parse_normalized(String::from(input)).unwrap().as_str(), expected, "{input:?}");
    }
}

#[cfg(feature = "alloc")]
#[test]
fn normal_text_is_borrowed_and_owned_text_keeps_its_buffer() {
    let urn = Urn::parse("urn:ex:a%2F").unwrap();
    assert!(matches!(urn.normalized().into_inner(), Cow::Borrowed(_)));
    assert!(matches!(Urn::parse_normalized("urn:ex:a").unwrap().into_inner(), Cow::Borrowed(_)));
    let owned: Urn = "URN:EX:a%2f".parse().unwrap();
    let pointer = owned.as_str().as_ptr();
    let normal = owned.into_normalized();
    assert_eq!(normal.as_str().as_ptr(), pointer);
    let text = String::from("URN:EX:a%2f");
    let pointer = text.as_ptr();
    let parsed = Urn::parse_normalized(text).unwrap();
    assert!(matches!(parsed.into_inner(), Cow::Owned(text) if text.as_ptr() == pointer));
}

#[test]
fn equivalent_pairs() {
    let same = [
        ("urn:example:a123,z456", "URN:example:a123,z456"),
        ("urn:example:a123,z456", "urn:EXAMPLE:a123,z456"),
        ("urn:example:a123,z456", "urn:example:a123,z456?+abc"),
        ("urn:example:a123,z456", "urn:example:a123,z456?=xyz"),
        ("urn:example:a123,z456", "urn:example:a123,z456#789"),
        ("urn:example:a%2c", "urn:example:a%2C"),
        ("urn:example:0123456789abcde%2fxyz%c3%a9", "URN:example:0123456789abcde%2Fxyz%C3%A9"),
        ("urn:example:%aB0123456789abcdef0123456789%Cd", "urn:example:%Ab0123456789abcdef0123456789%cD"),
    ];
    let different = [
        ("urn:example:a123,z456", "urn:example:a123,z456/foo"),
        ("urn:example:a123,z456", "urn:example:a123%2Cz456"),
        ("urn:example:A123,z456", "urn:example:a123,z456"),
        ("urn:example:a~b", "urn:example:a%7Eb"),
        ("urn:ex:a", "urn:exa:a"),
        ("URN:ex:ab", "urn:exa:b"),
        ("urn:ex:%2a", "urn:ex:%2b"),
        ("urn:ex:a%2a", "URN:ex:b%2A"),
        ("urn:example:0123456789abcde%2fAyz", "urn:example:0123456789abcde%2Fayz"),
        ("urn:example:0123456789abcdef%2f", "urn:example:0123456789abcdef%2e"),
        ("urn:example:%2f0123456789abcdefA", "urn:example:%2F0123456789abcdefa"),
    ];
    for (a, b, expected) in same.iter().map(|&(a, b)| (a, b, true)).chain(different.iter().map(|&(a, b)| (a, b, false))) {
        let (left, right) = (Urn::parse(a).unwrap(), Urn::parse(b).unwrap());
        assert_eq!(left.equivalent(&right), expected, "{a:?} {b:?}");
        assert_eq!(right.equivalent(&left), expected, "{b:?} {a:?}");
        #[cfg(feature = "alloc")]
        assert_eq!(left.assigned_name().normalized() == right.assigned_name().normalized(), expected, "{a:?} {b:?}");
    }
}

/// The normal form of `text`, an NSS: the two hex digits after every `%` in upper case. It is the reference of
/// `equal_names`.
fn normal(text: &[u8]) -> Vec<u8> {
    let mut normal = text.to_vec();
    let mut at = 0;
    while at < normal.len() {
        if normal[at] == b'%' {
            normal.iter_mut().skip(at + 1).take(2).for_each(u8::make_ascii_uppercase);
            at += 3;
        } else {
            at += 1;
        }
    }
    normal
}

#[cfg(feature = "alloc")]
#[test]
fn an_escape_at_every_place_gets_upper_case_around_the_length_where_pct_takes_over() {
    // Each head comes with the start of its NSS. The bytes around the escapes are hex digits in lower case too, and
    // stay.
    for (head, nss) in [("URN:eX:", 7), ("urn:ex:", 7), ("uRn:e-X:a?+b?=c#", 8)] {
        for escapes in ["%af", "%aF%c3", "%9f%0A"] {
            for len in 120..=140 {
                for at in head.len()..=len - escapes.len() {
                    let (before, after) = ("f".repeat(at - head.len()), "a".repeat(len - at - escapes.len()));
                    let text = std::format!("{head}{before}{escapes}{after}");
                    let (name, rest) = text.split_at(nss);
                    let expected = [name.to_ascii_lowercase().into_bytes(), normal(rest.as_bytes())].concat();
                    let urn = Urn::parse(text.as_str()).unwrap();
                    assert_eq!(urn.normalized().as_str().as_bytes(), expected, "{text}");
                    assert!(urn.normalized().is_normalized(), "{text}");
                    let owned: Urn = text.parse().unwrap();
                    assert_eq!(owned.into_normalized().as_str().as_bytes(), expected, "{text}");
                    assert_eq!(Urn::parse_normalized(text.as_str()).unwrap().as_str().as_bytes(), expected, "{text}");
                }
            }
        }
    }
}

/// Checks `equal_names` on the names with two NSSs of equal length after the same NID in two cases, in both orders,
/// against their normal forms, and returns what it gives.
fn escapes_equal(left: &[u8], right: &[u8]) -> bool {
    let expected = normal(left) == normal(right);
    for (one, other) in [("urn:ex:", "urn:ex:"), ("urn:ex:", "URN:eX:"), ("urn:e-x-a-m-p-l-e:", "uRn:e-X-a-m-P-l-E:")] {
        let (left, right) = ([one.as_bytes(), left].concat(), [other.as_bytes(), right].concat());
        let (left_text, right_text) = (left.escape_ascii(), right.escape_ascii());
        assert_eq!(equal_names(&left, &right, one.len()), expected, "{left_text} {right_text}");
        assert_eq!(equal_names(&right, &left, one.len()), expected, "{right_text} {left_text}");
    }
    expected
}

#[test]
fn only_the_hex_digits_of_an_escape_ignore_case_at_every_place() {
    // Each length and place puts the escape, and each other byte, in every position of a window, across the windows
    // and in the bytes after the last one.
    for len in 3..=50 {
        for at in 0..=len - 3 {
            let with = |escape: &[u8; 3]| {
                let mut text = vec![b'a'; len];
                text[at..at + 3].copy_from_slice(escape);
                text
            };
            let left = with(b"%af");
            assert!(escapes_equal(&left, &left));
            for same in [b"%Af", b"%aF", b"%AF"] {
                assert!(escapes_equal(&left, &with(same)), "{len} {at}");
            }
            for different in [b"%ae", b"%bf", b"%Bf", b"%a7"] {
                assert!(!escapes_equal(&left, &with(different)), "{len} {at}");
            }
            for place in (0..len).filter(|place| !(at..at + 3).contains(place)) {
                for (escape, byte) in [(b"%af", b'A'), (b"%AF", b'A'), (b"%af", b'b')] {
                    let mut right = with(escape);
                    right[place] = byte;
                    assert!(!escapes_equal(&left, &right), "{len} {at} {place}");
                }
            }
        }
    }
    assert!(escapes_equal(b"%c3%a9", b"%C3%A9"));
    assert!(!escapes_equal(b"G", b"g"));
}

/// Two NSSs of equal length: pieces of text and escapes, and the same pieces with some letters in the other case or
/// replaced by `b`, and some digits replaced by `7`, which keeps every escape valid.
fn nss_pair() -> impl Strategy<Value = (Vec<u8>, Vec<u8>)> {
    let piece = select(["a", "F", "f", "A", "9", ":", "zz", "%af", "%AF", "%Af", "%aF", "%2f", "%2F", "%e9"].as_slice());
    let change = prop_oneof![8 => Just(0u8), 2 => Just(1), 1 => Just(2)];
    (prop::collection::vec(piece, 1..=16), prop::collection::vec(change, 64)).prop_map(|(pieces, changes)| {
        let left = pieces.concat().into_bytes();
        let right = left
            .iter()
            .zip(changes)
            .map(|(&byte, change)| match change {
                1 if byte.is_ascii_alphabetic() => byte ^ 0x20,
                2 if byte.is_ascii_alphabetic() => b'b',
                2 if byte.is_ascii_digit() => b'7',
                _ => byte,
            })
            .collect();
        (left, right)
    })
}

proptest! {
    #[test]
    fn equal_names_follows_the_normal_forms((left, right) in nss_pair()) {
        escapes_equal(&left, &right);
    }
}

#[cfg(feature = "alloc")]
#[test]
fn normalising_is_idempotent_and_keeps_equivalence() {
    for input in ["URN:EX:a%2f?+%2a#%2b", "urn:ex:a", "uRn:Ab:%aa%Bb%cC"] {
        let urn = Urn::parse(input).unwrap();
        let once = urn.normalized();
        assert_eq!(once.normalized().as_str(), once.as_str());
        assert!(urn.equivalent(&once));
        assert_eq!(
            urn.assigned_name().is_normalized(),
            urn.normalized().assigned_name().as_str() == urn.assigned_name().as_str()
        );
    }
}
