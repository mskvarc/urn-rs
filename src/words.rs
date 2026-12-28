//! Steps on the text of a URN 8 bytes at a time, in a word whose lowest byte is the first one.
//!
//! A URN is ASCII, so the high bit of every byte is free, and a test of 8 bytes gives its answers there: set where it
//! holds and clear elsewhere.

/// `byte` in every byte of a word.
pub(crate) const fn all(byte: u8) -> u64 {
    u64::from_le_bytes([byte; 8])
}

/// The bit that differs between the cases of a letter, in every byte of a word.
pub(crate) const CASE: u64 = all(0x20);

/// The high bit of every byte of a word.
pub(crate) const HIGH: u64 = all(0x80);

/// The 8 bytes of `text` from `at` as a word, or zero where the text does not hold them all.
pub(crate) fn word(text: &[u8], at: usize) -> u64 {
    let bytes = text.get(at..).and_then(<[u8]>::first_chunk);
    bytes.map_or(0, |bytes| u64::from_le_bytes(*bytes))
}

/// All ones in the bytes of the word at `at` that are before `end` in the text.
pub(crate) const fn before(end: usize, at: usize) -> u64 {
    match end.saturating_sub(at) {
        bytes @ 0..8 => !(u64::MAX << (8 * bytes)),
        _ => u64::MAX,
    }
}

/// The high bits of the bytes of `word` that are `byte`, an ASCII character.
#[inline]
pub(crate) const fn equal(word: u64, byte: u8) -> u64 {
    // A byte that is not zero keeps its high bit when 1 is taken from it, and one that is loses it.
    let others = ((word ^ all(byte)) | HIGH) - all(1);
    !others & HIGH
}

/// Masks of the first 64 bytes of `text`, which is ASCII, or of all of them where it has fewer: one bit for each byte
/// that is `first`, and one for each that is `second`, the first byte lowest.
#[inline]
pub(crate) fn marks(text: &[u8], first: u8, second: u8) -> (u64, u64) {
    /// The high bits of the bytes of `found`, which has no other bits, next to each other, that of the first byte
    /// lowest. The factor moves the bit of byte `k` to bit `56 + k`, and no two products meet.
    const fn gather(found: u64) -> u64 {
        found.wrapping_mul(0x0002_0408_1020_4081) >> 56
    }
    let (words, rest) = text.as_chunks::<8>();
    let (mut firsts, mut seconds, mut at) = (0, 0, 0);
    for bytes in words.iter().take(8) {
        let word = u64::from_le_bytes(*bytes);
        firsts |= gather(equal(word, first)) << at;
        seconds |= gather(equal(word, second)) << at;
        at += 8;
    }
    if at < 64 && !rest.is_empty() {
        // The last bytes, with those before them shifted out. The zeros that move in are neither of the two.
        let word = match text.last_chunk() {
            Some(bytes) => u64::from_le_bytes(*bytes) >> (64 - 8 * rest.len()),
            None => rest.iter().rev().fold(0, |word, &byte| word << 8 | u64::from(byte)),
        };
        firsts |= gather(equal(word, first)) << at;
        seconds |= gather(equal(word, second)) << at;
    }
    (firsts, seconds)
}

/// Writes the normal form of `text`, a URN, over it: the bytes before `lower_end` in lower case, and the two digits after
/// every `%` in upper case.
///
/// The last word overlaps the one before it when the length is no multiple of 8. It is made from the text as it was, and
/// both hold the same bytes where they overlap. The shortest URN has 8 bytes.
#[cfg(feature = "alloc")]
pub(crate) fn normalize(text: &mut [u8], lower_end: usize) {
    /// The normal form of `word`, whose bytes in `lower` are before the end of the lower case, and whose bytes with a
    /// high bit in `digits` are the digits of an escape. Among those, the letters have the bit 0x40.
    const fn normal(word: u64, lower: u64, digits: u64) -> u64 {
        (word | CASE & lower) & !((word << 1 & digits) >> 2)
    }
    let last = text.len().saturating_sub(8);
    let last_word = {
        let word = word(text, last);
        let percent = |back: usize| last.checked_sub(back).and_then(|at| text.get(at)) == Some(&b'%');
        // A `%` right before the word has two digits in it, and one before that has one.
        let carried = (u64::from(percent(1)) * 0x8080) | (u64::from(percent(2)) << 7);
        let percents = equal(word, b'%');
        normal(word, before(lower_end, last), percents << 8 | percents << 16 | carried)
    };
    let (mut at, mut carried) = (0, 0);
    for bytes in text.as_chunks_mut::<8>().0 {
        let word = u64::from_le_bytes(*bytes);
        let percents = equal(word, b'%');
        *bytes = normal(word, before(lower_end, at), percents << 8 | percents << 16 | carried).to_le_bytes();
        carried = percents >> 56 | percents >> 48;
        at += 8;
    }
    if let Some(bytes) = text.last_chunk_mut::<8>() {
        *bytes = last_word.to_le_bytes();
    }
}

#[cfg(test)]
mod tests;
