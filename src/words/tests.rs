//! Every step on a word agrees with a step on one byte after the other.

#[cfg(feature = "alloc")]
use crate::words::normalize;
use crate::words::{before, equal, marks, word};

#[test]
fn a_byte_is_found_at_every_place_beside_every_byte() {
    for wanted in *b"%&=" {
        for byte in 0..0x80u8 {
            for at in 0..8 {
                let mut bytes = [byte; 8];
                bytes[at] = wanted;
                let expected = bytes.map(|byte| if byte == wanted { 0x80 } else { 0 });
                assert_eq!(equal(u64::from_le_bytes(bytes), wanted), u64::from_le_bytes(expected), "{bytes:?}");
            }
        }
    }
}

#[test]
fn the_marks_of_a_text_are_those_of_its_first_64_bytes() {
    for len in 0..=80usize {
        for at in 0..=len {
            for other in 0..=len.min(20) {
                let mut text = std::vec![b'a'; len];
                if let Some(byte) = text.get_mut(other) {
                    *byte = b'=';
                }
                if let Some(byte) = text.get_mut(at) {
                    *byte = b'&';
                }
                let mask = |wanted: u8| (0..64).zip(&text).fold(0u64, |mask, (at, &byte)| mask | u64::from(byte == wanted) << at);
                assert_eq!(marks(&text, b'&', b'='), (mask(b'&'), mask(b'=')), "{len} {at} {other}");
            }
        }
    }
}

#[test]
fn a_word_holds_eight_bytes_or_none() {
    assert_eq!(word(b"abcdefghi", 1), u64::from_le_bytes(*b"bcdefghi"));
    assert_eq!(word(b"abcdefghi", 2), 0);
    assert_eq!(word(b"abcdefghi", 10), 0);
}

#[test]
fn the_bytes_before_an_end_are_marked() {
    assert_eq!(before(7, 0), 0x00FF_FFFF_FFFF_FFFF);
    assert_eq!(before(8, 0), u64::MAX);
    assert_eq!(before(9, 8), 0xFF);
    assert_eq!(before(8, 8), 0);
    assert_eq!(before(3, 8), 0);
}

#[cfg(feature = "alloc")]
#[test]
fn a_normal_form_changes_the_case_of_the_same_bytes_at_every_place() {
    let expected = |text: &[u8], lower_end: usize| {
        let mut text = text.to_vec();
        text[..lower_end].make_ascii_lowercase();
        for at in 0..text.len() {
            if text[at] == b'%' {
                text.iter_mut().skip(at + 1).take(2).for_each(u8::make_ascii_uppercase);
            }
        }
        text
    };
    for escape in ["%af", "%Af%fA", "%9f%e0%0a%fF", "a%0Af"] {
        for before in 0..=20 {
            for after in 0..=20 {
                let text = std::format!("URN:eX-1:{}{escape}{}", "zA9".repeat(before), "aF".repeat(after));
                let mut found = text.clone().into_bytes();
                normalize(&mut found, 9);
                assert_eq!(found, expected(text.as_bytes(), 9), "{text}");
            }
        }
    }
    let mut shortest = *b"URN:EX:A";
    normalize(&mut shortest, 7);
    assert_eq!(shortest, *b"urn:ex:A");
}
