//! The compact scan, a second form of the grammar from bit masks, with no loop over the bytes of a text of up to 64 bytes.
//!
//! Most URNs hold nothing but `urn:`, a NID and an NSS without escapes. Every byte of those is in
//! [`PATH`](crate::scan::class::PATH), so one test over the whole text and the end of the NID, which the first window
//! holds, give the layout. A text of up to 64 bytes that holds another byte has its [`Marks`] made, which say where the
//! escapes and the delimiters are, and [`marked`] finds the components from them. A longer one goes on with the regular
//! scan where the first such byte may be.
//!
//! `whole!` in `kernels` puts the parts together for each level. The compact scan accepts nothing but valid URNs, and
//! the regular scan runs on what it does not accept, so that scan finds every error. The tests check that both give the
//! same layout.

use core::num::{NonZeroU64, NonZeroU128};

use crate::{
    layout::{Flags, Layout, too_long},
    scan::{Run, URN, class::Class, scheme},
};

/// A [`Layout`] as one number, its first word in the lower half. A function returns an `Option` of it in two registers,
/// and can end with a call of another one that does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Packed(NonZeroU128);

impl Packed {
    /// `layout` as one number.
    #[inline]
    pub(crate) const fn new(layout: Layout) -> Packed {
        let number = (layout.rest.get() as u128) << 64 | layout.ends as u128;
        Packed(match NonZeroU128::new(number) {
            Some(number) => number,
            None => NonZeroU128::MIN,
        })
    }

    /// The layout.
    #[inline]
    #[expect(clippy::cast_possible_truncation, reason = "each half of the number is a word")]
    pub(crate) const fn layout(self) -> Layout {
        Layout {
            ends: self.0.get() as u64,
            rest: match NonZeroU64::new((self.0.get() >> 64) as u64) {
                Some(rest) => rest,
                None => NonZeroU64::MIN,
            },
        }
    }
}

/// The first 4 bytes of `bytes` as a little-endian word, if they are `urn:` in any case. It also lets a byte 0x1A pass for
/// the `:`, which differs from it by the case bit alone and which no component may hold, so the class of the bytes rejects
/// it.
#[inline]
pub(crate) fn start(bytes: &[u8]) -> Option<u32> {
    let word = u32::from_le_bytes(*bytes.first_chunk()?);
    ((word ^ URN) & !0x2020_2020 == 0).then_some(word)
}

/// The length of the NID that ends in the first window of a text, and the flags of the scheme and the NID, or `None`
/// when it is no NID with a `:` and the first byte of an NSS after it. That byte is not `/`, and nothing else about it is
/// known.
///
/// `start` is the first 4 bytes. `stops` and `cased` are masks of the window with `UNIT` bits per byte, whose lowest bit
/// is byte 4: of the bytes outside [`NID`](crate::scan::class::NID), not zero, and of the bytes with the case bit, which
/// in a NID all but the upper-case letters have.
#[inline]
pub(crate) fn nid<const UNIT: u32>(bytes: &[u8], start: u32, stops: u64, cased: u64) -> Option<(usize, Flags)> {
    let len = (stops.trailing_zeros() / UNIT) as usize;
    // The bits up to the lowest one of `stops`. That is the `:`, which has the case bit.
    let inside = stops ^ stops.wrapping_sub(1);
    let flags = Flags::when(start == URN, Flags::SCHEME).with(Flags::when(inside & !cased == 0, Flags::NID));
    plain_nid(bytes, len)?;
    Some((len, flags))
}

/// Whether the `len` bytes of [`NID`](crate::scan::class::NID) from byte 4 are a NID, and a `:` and the first byte of an
/// NSS follow, which is not `/`.
#[inline]
fn plain_nid(bytes: &[u8], len: usize) -> Option<()> {
    let first = *bytes.get(len + 5)?;
    let hyphen = bytes.get(4) == Some(&b'-') || bytes.get(len + 3) == Some(&b'-');
    ((2..=32).contains(&len) && bytes.get(len + 4) == Some(&b':') && first != b'/' && !hyphen).then_some(())
}

/// The length of the NID and the flags of the scheme and the NID, as [`nid`] gives them, of a text that is not
/// [`too_long`], from what a NID kernel found.
#[inline]
pub(crate) fn long_nid(bytes: &[u8], run: Run) -> Option<(usize, Flags)> {
    if too_long(bytes.len()) {
        return None;
    }
    let lowercase = scheme(bytes)?;
    let len = run.end - 4;
    plain_nid(bytes, len)?;
    Some((len, Flags::when(lowercase, Flags::SCHEME).with(Flags::when(run.normal, Flags::NID))))
}

/// The layout of a URN of `len` bytes with nothing after the NSS and no escape in it.
#[inline]
pub(crate) const fn plain(len: usize, nid_len: usize, flags: Flags) -> Packed {
    Packed::new(Layout::new(nid_len, len, len, len, flags.with(Flags::COMPONENTS)))
}

/// Masks of a whole text of at most 64 bytes, one bit per byte, the first byte lowest. The bits past the end of the
/// text are zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Marks {
    /// The bytes outside [`PATH`](crate::scan::class::PATH).
    pub(crate) outside: u64,
    /// The `%`.
    pub(crate) percent: u64,
    /// The `?`.
    pub(crate) question: u64,
    /// The hex digits.
    pub(crate) hex: u64,
    /// The lower-case hex digits.
    pub(crate) lower: u64,
}

/// Whether every escape in a component is in upper case, from the marks of the component alone, or `None` where a byte is
/// neither in `class` nor in a valid escape.
#[expect(clippy::inline_always, reason = "it has to take the instruction set of the level, which a call would not")]
#[inline(always)]
pub(crate) fn component(class: Class, marks: Marks) -> Option<bool> {
    let digits = digits(marks)?;
    let questions = match class {
        Class::Path => 0,
        Class::Query => marks.question,
    };
    (marks.outside & !marks.percent & !questions == 0).then_some(digits & marks.lower == 0)
}

/// The places of the digits of the escapes, or `None` where one of them is not a hex digit of the text. The digits of a
/// `%` in the last two places of 64 bytes are shifted out.
#[inline]
const fn digits(marks: Marks) -> Option<u64> {
    let digits = (marks.percent << 1) | (marks.percent << 2);
    if digits & !marks.hex != 0 || marks.percent >> 62 != 0 {
        None
    } else {
        Some(digits)
    }
}

/// The bits below `at`, a place from 1 to 64.
#[inline]
const fn below(at: usize) -> u64 {
    u64::MAX >> (64 - at)
}

/// The layout of a URN with a NID of `nid_len` bytes, from the marks of its text, or `None` when its components are not
/// valid. `flags` are the flags of its scheme and NID.
#[expect(clippy::inline_always, reason = "it has to take the instruction set of the level, which a call would not")]
#[inline(always)]
pub(crate) fn marked(bytes: &[u8], nid_len: usize, flags: Flags, marks: Marks) -> Option<Packed> {
    let len = bytes.len();
    let digits = digits(marks)?;
    // What is left outside the class is `?`, `#` or an error. Every component ends at the first `#`, and no second one
    // may follow it.
    let others = marks.outside & !marks.percent & !marks.question;
    let q_end = if others == 0 { len } else { others.trailing_zeros() as usize };
    if others & others.wrapping_sub(1) != 0 || others != 0 && bytes.get(q_end) != Some(&b'#') {
        return None;
    }
    let questions = marks.question & below(q_end);
    let nss_end = if questions == 0 { q_end } else { questions.trailing_zeros() as usize };
    if nss_end == nid_len + 5 {
        return None;
    }
    let r_end = if questions == 0 { q_end } else { r_end(bytes, questions, nss_end, q_end)? };
    let odd = digits & marks.lower;
    let flags = flags.with(if odd == 0 {
        Flags::COMPONENTS
    } else {
        let (nss, r, q) = (below(nss_end), below(r_end), below(q_end));
        Flags::when(odd & nss == 0, Flags::NSS)
            .with(Flags::when(odd & r & !nss == 0, Flags::R))
            .with(Flags::when(odd & q & !r == 0, Flags::Q))
            .with(Flags::when(odd & !q == 0, Flags::F))
    });
    Some(Packed::new(Layout::new(nid_len, nss_end, r_end, q_end, flags)))
}

/// The end of the r-component, from the `?` of the text before the f-component, `questions`, of which the first ends the
/// NSS at `nss_end`, and the end of the q-component. It returns `None` when that `?` starts neither an r- nor a
/// q-component, or when the component after it is empty or starts with a byte that it may not start with.
#[expect(clippy::inline_always, reason = "a call would make the scan save registers on every text")]
#[inline(always)]
fn r_end(bytes: &[u8], questions: u64, nss_end: usize, q_end: usize) -> Option<usize> {
    // Whether the component after the delimiter at `at` starts with a byte before `q_end` that is not `/` or `?`.
    let starts = |at: usize| at + 2 < q_end && !matches!(bytes.get(at + 2), None | Some(b'/' | b'?'));
    if !starts(nss_end) {
        return None;
    }
    match bytes.get(nss_end + 1)? {
        b'=' => Some(nss_end),
        b'+' => {
            // The r-component ends at the first `?=`, and any other `?` in it is data.
            let mut rest = questions & questions.wrapping_sub(1);
            while rest != 0 {
                let at = rest.trailing_zeros() as usize;
                if bytes.get(at + 1) == Some(&b'=') {
                    return starts(at).then_some(at);
                }
                rest &= rest - 1;
            }
            Some(q_end)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
