//! [`Escapes`], which finds the end of a run in the masks of its windows, escapes included.

use crate::scan::{Run, class::Class, scalar::run_table};

/// The state of a run between windows of 16 bytes, whose masks have `UNIT` bits per byte, the first byte lowest.
///
/// A `%` at byte `p` makes `p + 1` and `p + 2` digits, which must be hex. The run ends at the first byte outside the
/// class that is not a `%`, unless a digit that is not hex comes first or at the same byte: then an escape before it
/// is invalid, and the cold path finds it with the table.
pub(crate) struct Escapes<const UNIT: u32> {
    /// The digits in the next window of escapes that start in this one.
    pub(super) carry: u64,
    /// Not zero when a digit before the window is lower case.
    lower: u64,
}

impl<const UNIT: u32> Escapes<UNIT> {
    /// The mask bits of a window.
    const BITS: u32 = 16 * UNIT;

    /// Every mask bit of a window.
    const FULL: u64 = u64::MAX >> (64 - Self::BITS);

    /// The state at the start of a run.
    #[inline]
    pub(crate) const fn new() -> Escapes<UNIT> {
        Escapes { carry: 0, lower: 0 }
    }

    /// The mask of byte `at` of a window, below 16.
    #[inline]
    pub(crate) const fn end(at: usize) -> u64 {
        ((1 << UNIT) - 1) << (at * UNIT as usize)
    }

    /// Takes the masks of a window. It returns the first mask bit of the byte that ends the run, or 64 when the run
    /// goes on past the window, and `None` when an escape in the window or before it is invalid.
    #[inline]
    pub(crate) fn window(&mut self, stop: u64, pct: u64, hex: u64, lower: u64) -> Option<u32> {
        let digits = ((pct << UNIT) | (pct << (2 * UNIT)) | self.carry) & Self::FULL;
        let bad = digits & !hex;
        let first = (stop & !pct).trailing_zeros();
        if bad != 0 && bad.trailing_zeros() <= first {
            return None;
        }
        self.lower |= digits & lower & !u64::MAX.checked_shl(first).unwrap_or(0);
        self.carry = (pct >> (Self::BITS - UNIT)) | (pct >> (Self::BITS - 2 * UNIT));
        Some(first)
    }

    /// The run that ends at `end`.
    #[inline]
    pub(crate) const fn run(&self, end: usize) -> Run {
        Run { end, normal: self.lower == 0 }
    }

    /// The run that reaches the end of `bytes`, where an escape whose digits pass the end is invalid.
    #[inline]
    pub(crate) const fn finish(&self, bytes: &[u8], start: usize, class: Class) -> Run {
        if self.carry == 0 {
            self.run(bytes.len())
        } else {
            invalid(bytes, start, class)
        }
    }
}

/// The run from `start` that holds an invalid escape, found with the table. The scanner reports it as an error.
#[cold]
pub(crate) const fn invalid(bytes: &[u8], start: usize, class: Class) -> Run {
    run_table(bytes, start, class)
}
