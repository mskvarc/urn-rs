//! The SIMD kernels and the scanner instances that run them, on little-endian `aarch64` with NEON and on `x86_64` with
//! SSE2.
//!
//! The kernels are safe `#[target_feature]` functions that load their bytes with safe `u64` reads. The scanner
//! instances below call them, and only [`runtime`], which calls the instances, holds `unsafe` code. Every kernel
//! returns what the table gives: a run kernel what [`run_table`](crate::scan::scalar::run_table) returns, a NID kernel
//! what [`nid_table`](crate::scan::scalar::nid_table) returns, and a mask kernel the bits of the class table. Other
//! targets, such as the soft-float `x86_64-unknown-none` and big-endian `aarch64`, Miri and `--cfg urn_rs_scalar` run
//! the `const` scanner, whose wide kernel is SWAR.
//!
//! A run kernel reads 16 bytes per window and turns each window into masks with `UNIT` bits per byte, the first byte
//! lowest: the bytes outside the class, the `%`, the hex digits and the lower-case hex digits.
//! [`Escapes`](escapes::Escapes) finds in those masks where the run ends, so an escape does not stop the window loop. It
//! carries the digits of an escape that crosses into the next window, and the window that reaches the end of the text
//! overlaps the one before it and shifts out the bytes already seen, so text of 16 bytes or more runs the table only to
//! find an invalid escape.
//!
//! `kernels` holds the loops as macros, `nibbles` the lookup tables, `level` the detection on `x86_64`, `aarch64` and
//! `x86_64` the kernels, and `compact` the scan of a whole short URN from its masks.

#[cfg(target_arch = "aarch64")]
pub(crate) mod aarch64;
mod compact;
mod escapes;
mod kernels;
#[cfg(target_arch = "x86_64")]
pub(crate) mod level;
mod nibbles;
pub(crate) mod runtime;
#[cfg(target_arch = "x86_64")]
pub(crate) mod x86_64;

scanner!(
    /// The instance of the scanner for `aarch64` with NEON, whose kernels are nibble lookups.
    #[cfg(target_arch = "aarch64")]
    mod neon,
    [],
    [#[target_feature(enable = "neon")]],
    masks = super::aarch64::masks,
    nid = super::aarch64::nid,
    run = super::aarch64::run
);

scanner!(
    /// The instance of the scanner for `x86_64` with SSE2 alone, whose kernels compare ranges.
    #[cfg(target_arch = "x86_64")]
    mod sse2,
    [],
    [#[target_feature(enable = "sse2")]],
    nid = super::x86_64::sse2_nid,
    run = super::x86_64::sse2
);

scanner!(
    /// The instance of the scanner for `x86_64` with SSSE3, whose kernels are nibble lookups with `pshufb`.
    #[cfg(target_arch = "x86_64")]
    mod ssse3,
    [],
    [#[target_feature(enable = "ssse3")]],
    masks = super::x86_64::masks,
    nid = super::x86_64::ssse3_nid,
    run = super::x86_64::ssse3
);

scanner!(
    /// The instance of the scanner for `x86_64` with AVX2, BMI1, BMI2, LZCNT and POPCNT.
    #[cfg(target_arch = "x86_64")]
    mod avx2,
    [],
    [#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]],
    masks = super::x86_64::masks256,
    nid = super::x86_64::avx2_nid,
    run = super::x86_64::avx2
);

/// The masks of a whole text of at most 64 bytes, one bit per byte, the first byte lowest. The bits past the end of
/// the text are zero. A mask kernel makes them for the compact scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Masks {
    /// The bytes of [`NID`](crate::scan::class::NID).
    pub(crate) nid: u64,
    /// The upper-case letters.
    pub(crate) upper: u64,
    /// The bytes of [`PATH`](crate::scan::class::PATH).
    pub(crate) path: u64,
}

/// Where the four windows of 16 bytes of a text of 16 to 64 bytes start: at 0, 16, 32 and 48, or, for a window that
/// would pass the end, where the 16 bytes that end the text start. Windows overlap in a text below 64 bytes, and their
/// masks agree where they do, so the masks of the text need no padding past its end.
#[inline]
pub(crate) fn windows(len: usize) -> [usize; 4] {
    [0, 1, 2, 3].map(|window| (16 * window).min(len - 16))
}

/// The mask of a text of 16 to 64 bytes from the 16-bit masks of its windows, which start at `at`.
#[inline]
pub(crate) const fn join(masks: [u64; 4], at: [usize; 4]) -> u64 {
    (masks[0] << at[0]) | (masks[1] << at[1]) | (masks[2] << at[2]) | (masks[3] << at[3])
}

/// The two halves of the 16 bytes of `bytes` from `at`, as little-endian words. Every caller has checked that they
/// exist.
#[inline]
pub(crate) fn halves(bytes: &[u8], at: usize) -> (u64, u64) {
    let word = |from: usize| bytes.get(from..from + 8).and_then(|chunk| chunk.try_into().ok()).map_or(0, u64::from_le_bytes);
    (word(at), word(at + 8))
}

#[cfg(test)]
pub(crate) mod tests;
