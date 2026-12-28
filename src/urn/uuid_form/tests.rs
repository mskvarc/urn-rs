//! The words that read a UUID agree with a check of one byte after the other.

use crate::urn::uuid_form::is_lowercase;
#[cfg(feature = "uuid1")]
use crate::urn::uuid_form::value;

/// A UUID in both cases.
const TEXTS: [&[u8; 36]; 2] = [b"f81d4fae-7dec-11d0-a765-00a0c91e6bf6", b"F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6"];

/// Whether `text` is a UUID, and in lower case, one byte after the other.
fn expected(text: &[u8; 36]) -> Option<bool> {
    let valid = text.iter().enumerate().all(|(at, byte)| {
        if matches!(at, 8 | 13 | 18 | 23) {
            *byte == b'-'
        } else {
            byte.is_ascii_hexdigit()
        }
    });
    valid.then(|| !text.iter().any(u8::is_ascii_uppercase))
}

#[test]
fn every_byte_at_every_place_is_judged() {
    for text in TEXTS {
        assert_eq!(is_lowercase(text), expected(text));
        for at in 0..36 {
            // No URN holds a byte below 0x21.
            for byte in 0x21..=255u8 {
                let mut text = *text;
                text[at] = byte;
                assert_eq!(is_lowercase(&text), expected(&text), "{}", text.escape_ascii());
                #[cfg(feature = "uuid1")]
                assert_eq!(value(&text).is_some(), expected(&text).is_some(), "{}", text.escape_ascii());
            }
        }
    }
}

#[cfg(feature = "uuid1")]
#[test]
fn every_digit_at_every_place_has_its_value() {
    for at in (0..36).filter(|at| !matches!(at, 8 | 13 | 18 | 23)) {
        for digit in *b"0123456789abcdefABCDEF" {
            let mut text = *b"01234567-89ab-cdef-FEDC-BA9876543210";
            text[at] = digit;
            let expected = uuid::Uuid::try_parse_ascii(&text).unwrap();
            assert_eq!(value(&text), Some(expected.into_bytes()), "{}", text.escape_ascii());
        }
    }
}
