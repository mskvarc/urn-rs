//! The scalar kernels, which are `const`.
//!
//! A skip kernel takes the text, a start index and a [`Class`], and returns the index of the first byte at or after
//! the start that is not in the class, or the length of the text if every byte is. The table kernel tests one byte
//! per step, and the SWAR kernel tests 8. A run kernel skips valid escapes too and returns a [`Run`]. The `const`
//! instance of the scanner runs these kernels, and the `simd` kernels fall back to the table and are checked against it.
#![expect(clippy::indexing_slicing, reason = "`get` is not `const`, and each index is below a length checked before it")]

use crate::scan::{
    Run,
    class::{Class, HEX, NID, is},
};

/// The table kernel, one byte per step.
#[inline]
pub(crate) const fn table(bytes: &[u8], start: usize, class: Class) -> usize {
    let bit = class.bit();
    let mut i = start;
    while i < bytes.len() && is(bytes[i], bit) {
        i += 1;
    }
    i
}

/// The table kernel over at most `limit` bytes from `start`. It returns the first byte not in the class, or
/// `start + limit` when all of those bytes are in it, or the length.
#[inline]
pub(crate) const fn table_within(bytes: &[u8], start: usize, class: Class, limit: usize) -> usize {
    let bit = class.bit();
    let end = if start + limit < bytes.len() { start + limit } else { bytes.len() };
    let mut i = start;
    while i < end && is(bytes[i], bit) {
        i += 1;
    }
    i
}

/// `0x01` in every byte of a word.
const ONES: u64 = 0x0101_0101_0101_0101;

/// `0x80` in every byte of a word.
const HIGH: u64 = 0x8080_8080_8080_8080;

/// The high bit of each byte of `low7`, a word whose bytes are all below `0x80`, set where the byte is at least
/// `bound`. `bound` is at most `0x80`, so no byte carries into the next.
#[inline]
const fn at_least(low7: u64, bound: u8) -> u64 {
    low7.wrapping_add((0x80 - bound as u64) * ONES)
}

/// The high bit of each byte of `word` set where the byte is not in `class`: a byte from `0x80` up, or an ASCII byte
/// in one of the complement ranges.
#[inline]
const fn stop_mask(word: u64, class: Class) -> u64 {
    let low7 = word & !HIGH;
    let ranges = class.complement();
    let mut stop = word;
    let mut k = 0;
    while k < ranges.len() {
        let (first, last) = ranges[k];
        stop |= at_least(low7, first) & !at_least(low7, last + 1);
        k += 1;
    }
    stop & HIGH
}

/// The 8 bytes of `bytes` from `at`, as a little-endian word. Every caller has checked that they exist.
#[inline]
const fn word_at(bytes: &[u8], at: usize) -> u64 {
    if let Some((_, rest)) = bytes.split_at_checked(at)
        && let Some(chunk) = rest.first_chunk::<8>()
    {
        u64::from_le_bytes(*chunk)
    } else {
        0
    }
}

/// The SWAR kernel, 8 bytes per step. Below 8 remaining bytes it runs the table kernel. The last window overlaps the
/// one before it, whose bytes are known to be in the class.
#[inline]
pub(crate) const fn swar(bytes: &[u8], start: usize, class: Class) -> usize {
    let len = bytes.len();
    if len < start + 8 {
        return table(bytes, start, class);
    }
    let mut i = start;
    while i + 8 <= len {
        let stop = stop_mask(word_at(bytes, i), class);
        if stop != 0 {
            return i + (stop.trailing_zeros() / 8) as usize;
        }
        i += 8;
    }
    if i < len {
        let last = len - 8;
        let stop = stop_mask(word_at(bytes, last), class);
        if stop != 0 {
            return last + (stop.trailing_zeros() / 8) as usize;
        }
    }
    len
}

/// The table NID kernel, one byte per step, and the reference of the others: the bytes of [`NID`] from `start`, at
/// most 33 of them, because a 33rd makes the NID too long, and whether none of them is upper case.
#[expect(clippy::inline_always, reason = "the scanner's NID checks follow at once, and a call costs as much as the loop")]
#[inline(always)]
pub(crate) const fn nid_table(bytes: &[u8], start: usize) -> Run {
    let mut i = start;
    let mut lowercase = true;
    while i < bytes.len() && i - start < 33 && is(bytes[i], NID) {
        if bytes[i].is_ascii_uppercase() {
            lowercase = false;
        }
        i += 1;
    }
    Run { end: i, normal: lowercase }
}

/// Checks the escape at `at`, where `bytes[at]` is `%`. It returns `None` when two hex digits do not follow, and
/// otherwise whether both digits are already upper case.
pub(crate) const fn escape(bytes: &[u8], at: usize) -> Option<bool> {
    if at + 2 >= bytes.len() || !is(bytes[at + 1], HEX) || !is(bytes[at + 2], HEX) {
        return None;
    }
    Some(!bytes[at + 1].is_ascii_lowercase() && !bytes[at + 2].is_ascii_lowercase())
}

/// The table run kernel, one byte per step, and the reference of the others: each returns what this one returns. It
/// stays out of line, so that the window loop of a SIMD kernel, which runs it on text below 16 bytes, is small enough to
/// inline into the scanner.
#[inline(never)]
pub(crate) const fn run_table(bytes: &[u8], start: usize, class: Class) -> Run {
    let mut i = table(bytes, start, class);
    let mut normal = true;
    while i < bytes.len()
        && bytes[i] == b'%'
        && let Some(upper) = escape(bytes, i)
    {
        normal = normal && upper;
        i = table(bytes, i + 3, class);
    }
    Run { end: i, normal }
}

/// How many bytes after an escape the table tests before the tiered kernel runs. Text with one escape often has
/// more, with short runs between them, where a wide kernel costs more than it skips.
const AFTER_ESCAPE: usize = 8;

/// The tiered skip kernel of the `const` scanner. Below 16 remaining bytes the table runs. From 16 bytes the first
/// byte goes through the table, because a component often stops right where the last one ended, and the SWAR kernel
/// runs from the second byte.
#[inline]
pub(crate) const fn tiered(bytes: &[u8], start: usize, class: Class) -> usize {
    if bytes.len() < start + 16 {
        table(bytes, start, class)
    } else if !is(bytes[start], class.bit()) {
        start
    } else {
        swar(bytes, start + 1, class)
    }
}

/// Skips from `start`, just after an escape. The table tests up to [`AFTER_ESCAPE`] bytes, and the tiered kernel
/// runs on only when all of them are in the class.
#[inline]
const fn after_escape(bytes: &[u8], start: usize, class: Class) -> usize {
    let i = table_within(bytes, start, class, AFTER_ESCAPE);
    if i == start + AFTER_ESCAPE { tiered(bytes, i, class) } else { i }
}

/// The run kernel of the `const` scanner: the tiered kernel between escapes, which the table checks.
#[inline]
pub(crate) const fn run(bytes: &[u8], start: usize, class: Class) -> Run {
    let mut i = tiered(bytes, start, class);
    let mut normal = true;
    while i < bytes.len()
        && bytes[i] == b'%'
        && let Some(upper) = escape(bytes, i)
    {
        normal = normal && upper;
        i = after_escape(bytes, i + 3, class);
    }
    Run { end: i, normal }
}

// The `simd` tests run the checks of the run kernels on their kernels.
#[cfg(test)]
pub(crate) mod tests;
