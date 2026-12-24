//! The compact scan, a second form of the grammar for a whole URN of 16 to 64 bytes.
//!
//! It finds every stop in the [`Masks`] of the whole text, which a mask kernel makes. Every stop is the first clear bit
//! of a mask, so the components cost a few instructions each and no loop over their bytes, except one step per escape.
//! It returns the layout of a valid URN or `None`, on which the scanner runs. The tests check that it accepts exactly
//! the valid URNs of up to 64 bytes, with the scanner's layout.

use crate::{
    layout::{Flags, Layout},
    scan::{Run, reserved, scalar::escape, scheme, simd::Masks},
};

/// The bits from `at` up, none from 64.
const fn from(at: usize) -> u64 {
    if at < 64 { u64::MAX << at } else { 0 }
}

/// The first byte at or after `at` whose bit in `inside` is clear, or 64.
const fn first_outside(inside: u64, at: usize) -> usize {
    (!inside & from(at)).trailing_zeros() as usize
}

/// A component of the compact scan, which sets what a `?` in it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// The NSS, which every `?` ends.
    Nss,
    /// The r-component, which `?=` ends and which holds any other `?`.
    RComponent,
    /// The q- or the f-component, which holds every `?`.
    Tail,
}

/// The run from `at` over the bytes of [`PATH`](crate::scan::class::PATH) in the mask `path`, valid escapes, and the
/// `?` that `part` holds. It returns `None` at an invalid escape. Escapes are rare, so the scan checks each one by its
/// bytes and goes on after it.
#[expect(
    clippy::inline_always,
    reason = "`part` is a constant at each call, and the compact scan runs faster with a copy for each than with one for all"
)]
#[inline(always)]
fn run(bytes: &[u8], path: u64, at: usize, part: Part) -> Option<Run> {
    let mut from = at;
    let mut normal = true;
    loop {
        let stop = first_outside(path, from);
        match bytes.get(stop) {
            Some(b'%') => {
                normal &= escape(bytes, stop)?;
                from = stop + 3;
            }
            Some(b'?') if part != Part::Nss && !(part == Part::RComponent && bytes.get(stop + 1) == Some(&b'=')) => {
                from = stop + 1;
            }
            _ => return Some(Run { end: stop, normal }),
        }
    }
}

/// The run of a component that the URN does not have, empty at `at`. An absent component is normal.
const fn absent(at: usize) -> Run {
    Run { end: at, normal: true }
}

/// Whether an NSS, an r- or a q-component may start at `start`: with a byte of [`PATH`](crate::scan::class::PATH) that
/// is not `/`, or with a `%`, whose digits [`run`] checks.
fn starts_plainly(bytes: &[u8], path: u64, start: usize) -> bool {
    start < 64 && (path & (1 << start) != 0 || bytes.get(start) == Some(&b'%')) && bytes.get(start) != Some(&b'/')
}

/// The compact scan of a whole URN of at most 64 bytes, from the masks of its bytes. It returns the layout that the
/// regular scan returns for a valid URN, and `None` for an error or a text of more than 64 bytes, which the regular
/// scan then takes.
#[inline]
pub(crate) fn scan(bytes: &[u8], masks: Masks) -> Option<Layout> {
    let len = bytes.len();
    let scheme = scheme(bytes)?;
    if len > 64 {
        return None;
    }
    let nid_end = first_outside(masks.nid, 4);
    let nid_len = nid_end - 4;
    if !(2..=32).contains(&nid_len) || bytes.get(nid_end) != Some(&b':') || bytes[4] == b'-' || bytes[nid_end - 1] == b'-' || reserved(bytes, 4, nid_len) {
        return None;
    }
    let path = masks.path;
    let nss_start = nid_end + 1;
    if !starts_plainly(bytes, path, nss_start) {
        return None;
    }
    let nss = run(bytes, path, nss_start, Part::Nss)?;
    let r = if bytes.get(nss.end) == Some(&b'?') && bytes.get(nss.end + 1) == Some(&b'+') {
        if !starts_plainly(bytes, path, nss.end + 2) {
            return None;
        }
        run(bytes, path, nss.end + 2, Part::RComponent)?
    } else {
        absent(nss.end)
    };
    let q = if bytes.get(r.end) == Some(&b'?') && bytes.get(r.end + 1) == Some(&b'=') {
        if !starts_plainly(bytes, path, r.end + 2) {
            return None;
        }
        run(bytes, path, r.end + 2, Part::Tail)?
    } else {
        absent(r.end)
    };
    let f = if q.end == len {
        absent(len)
    } else if bytes[q.end] == b'#' {
        run(bytes, path, q.end + 1, Part::Tail)?
    } else {
        return None;
    };
    if f.end != len {
        return None;
    }
    let flags = Flags::when(scheme, Flags::SCHEME)
        .with(Flags::when(masks.upper & from(4) & !from(nid_end) == 0, Flags::NID))
        .with(Flags::when(nss.normal, Flags::NSS))
        .with(Flags::when(r.normal, Flags::R))
        .with(Flags::when(q.normal, Flags::Q))
        .with(Flags::when(f.normal, Flags::F));
    Some(Layout::new(nid_len, nss.end, r.end, q.end, flags))
}

#[cfg(test)]
mod tests;
