//! The UUID that a URN of the namespace `uuid` names, in the `8-4-4-4-12` hex form of 36 bytes, read 8 bytes at a time.
//!
//! RFC 4122 section 3 registers the namespace and gives the form. [`Urn::normalized_for_namespace`] and
//! `Urn::to_uuid` read it.

use core::ops::Deref;

use crate::{
    Urn,
    words::{CASE, HIGH, all, word},
};

/// The high bit of each byte of `word` set where the byte is a hex digit in any case. A byte from 0x10 to 0x19, which
/// no URN holds, counts as the digit 0x20 above it.
const fn hex_digits(word: u64) -> u64 {
    let lower = (word | CASE) & !HIGH;
    // No sum passes 0xFF, since each byte is below 0x80 and each addend at most 0x80, so no byte carries into the next.
    let decimal = (lower + all(0x80 - b'0')) & !(lower + all(0x80 - b':'));
    let letter = (lower + all(0x80 - b'a')) & !(lower + all(0x80 - b'g'));
    (decimal | letter) & !word & HIGH
}

/// Whether `text` is a UUID in any case, and if so whether it is in lower case.
pub(super) fn is_lowercase(text: &[u8; 36]) -> Option<bool> {
    /// Where the five words that cover the text start, each with ones in the bytes of its hyphens, at 8, 13, 18 and 23.
    const WORDS: [(usize, u64); 5] = [
        (0, 0),
        (8, u64::from_le_bytes([0xFF, 0, 0, 0, 0, 0xFF, 0, 0])),
        (16, u64::from_le_bytes([0, 0, 0xFF, 0, 0, 0, 0, 0xFF])),
        (24, 0),
        (28, 0),
    ];
    let (mut wrong, mut cased) = (0, CASE);
    for (at, hyphens) in WORDS {
        let word = word(text, at);
        wrong |= (word ^ all(b'-')) & hyphens | (hex_digits(word) ^ HIGH) & !hyphens;
        cased &= word;
    }
    (wrong == 0).then_some(cased == CASE)
}

/// The 16 bytes of the UUID in `text`, or `None` when it is none.
#[cfg(feature = "uuid1")]
pub(super) fn value(text: &[u8; 36]) -> Option<[u8; 16]> {
    /// The 4 bytes that the 8 hex digits of `digits` stand for, in the lower half of a word.
    const fn bytes(digits: u64) -> u64 {
        // The value of a digit is its low nibble, plus 9 for a letter, which has the bit 0x40.
        let values = (digits & all(0x0F)) + (digits >> 6 & all(1)) * 9;
        let pairs = (values << 4 | values >> 8) & 0x00FF_00FF_00FF_00FF;
        let fours = (pairs | pairs >> 8) & 0x0000_FFFF_0000_FFFF;
        (fours | fours >> 16) & 0xFFFF_FFFF
    }
    is_lowercase(text)?;
    // The digits are at 0, 9, 14, 19 and 24, and the hyphens fall out where two groups of four join.
    let low = u64::from(u32::MAX);
    let first = bytes(word(text, 0)) | bytes(word(text, 9) & low | word(text, 14) << 32) << 32;
    let last = bytes(word(text, 19) & low | word(text, 24) << 32) | bytes(word(text, 28)) << 32;
    let value = u128::from(first) | u128::from(last) << 64;
    Some(value.to_le_bytes())
}

impl<S: Deref<Target = str>> Urn<S> {
    /// The NSS of a URN whose NID is `uuid` in any case and whose NSS is as long as the hex form.
    pub(super) fn uuid_text(&self) -> Option<&[u8; 36]> {
        /// The length of the NID, and of the assigned name, `urn:uuid:` and the hex form.
        const LENGTHS: (usize, usize) = (4, 45);

        // One test of both, since the length of the NID alone changes from URN to URN with no pattern.
        let (nid, name) = (self.layout.nid_len(), self.layout.assigned_name_len());
        if nid ^ LENGTHS.0 | name ^ LENGTHS.1 != 0 {
            return None;
        }
        let (_, rest) = self.as_str().as_bytes().split_first_chunk::<4>()?;
        let (nid, rest) = rest.split_first_chunk::<4>()?;
        if u32::from_le_bytes(*nid) | 0x2020_2020 != u32::from_le_bytes(*b"uuid") {
            return None;
        }
        let (_, rest) = rest.split_first_chunk::<1>()?;
        rest.first_chunk()
    }
}

#[cfg(test)]
mod tests;
