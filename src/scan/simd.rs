//! The SIMD kernels and the scanner instances that run them, on little-endian `aarch64` with NEON and on `x86_64` with
//! SSE2.
//!
//! The kernels are safe `#[target_feature]` functions, which the scanner instances below call. They load from arrays that
//! checked slicing takes out of the text, so no load can leave it, and only [`runtime`], which calls the instances, holds
//! `unsafe` code. Every kernel returns what the table gives: a run kernel what
//! [`run_table`](crate::scan::scalar::run_table) returns, a NID kernel what
//! [`nid_table`](crate::scan::scalar::nid_table) returns, and a compact scan the layout of the regular scan. Other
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
    nid = super::aarch64::nid,
    run = super::aarch64::run;

    super::kernels::whole!(
        [#[target_feature(enable = "neon")]],
        unit = 4,
        read = super::aarch64::read,
        head = super::aarch64::head,
        clear = super::aarch64::clear,
        clean = super::aarch64::clean,
        run = super::aarch64::run,
        escaped = super::aarch64::escaped,
        marks = super::aarch64::marks,
        nid = super::aarch64::nid,
        marked = inline
    );
);

scanner!(
    /// The instance of the scanner for `x86_64` with SSE2 alone, whose kernels compare ranges.
    #[cfg(target_arch = "x86_64")]
    mod sse2,
    [],
    [#[target_feature(enable = "sse2")]],
    nid = super::x86_64::sse2_nid,
    run = super::x86_64::sse2;

    /// Scans a whole URN and records its layout, or writes the error to `fault`.
    #[target_feature(enable = "sse2")]
    pub(crate) fn whole(bytes: &[u8], fault: &mut SyntaxError) -> Option<super::compact::Packed> {
        scan_with(bytes, fault).map(super::compact::Packed::new)
    }

    /// Whether the escapes of a component have upper-case hex digits, which this instance does not know.
    #[target_feature(enable = "sse2")]
    pub(crate) const fn component(_bytes: &[u8], _class: Class) -> Option<bool> {
        None
    }
);

scanner!(
    /// The instance of the scanner for `x86_64` with SSSE3, whose kernels are nibble lookups with `pshufb`.
    #[cfg(target_arch = "x86_64")]
    mod ssse3,
    [],
    [#[target_feature(enable = "ssse3")]],
    nid = super::x86_64::ssse3_nid,
    run = super::x86_64::ssse3;

    super::kernels::whole!(
        [#[target_feature(enable = "ssse3")]],
        unit = 1,
        read = super::x86_64::read,
        head = super::x86_64::head,
        clear = super::x86_64::clear,
        clean = super::x86_64::clean,
        run = super::x86_64::ssse3,
        escaped = super::x86_64::ssse3_escaped,
        marks = super::x86_64::marks,
        nid = super::x86_64::ssse3_nid,
        marked = apart
    );
);

scanner!(
    /// The instance of the scanner for `x86_64` with AVX2, BMI1, BMI2, LZCNT and POPCNT.
    #[cfg(target_arch = "x86_64")]
    mod avx2,
    [],
    [#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]],
    nid = super::x86_64::avx2_nid,
    run = super::x86_64::avx2;

    super::kernels::whole!(
        [#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]],
        unit = 1,
        read = super::x86_64::read256,
        head = super::x86_64::head256,
        clear = super::x86_64::clear256,
        clean = super::x86_64::clean256,
        run = super::x86_64::avx2,
        escaped = super::x86_64::avx2_escaped,
        marks = super::x86_64::marks256,
        nid = super::x86_64::avx2_nid,
        marked = apart
    );
);

/// The `N` bytes of `bytes` from `at`, or `None` where they pass the end.
#[inline]
pub(crate) fn chunk<const N: usize>(bytes: &[u8], at: usize) -> Option<&[u8; N]> {
    bytes.get(at..)?.first_chunk()
}

/// The two halves of a window, as little-endian words.
#[inline]
#[expect(clippy::cast_possible_truncation, reason = "each half of the number is a word")]
pub(crate) const fn words(window: &[u8; 16]) -> [u64; 2] {
    let window = u128::from_le_bytes(*window);
    [window as u64, (window >> 64) as u64]
}

/// The four windows of 16 bytes in a block of 64.
#[inline]
pub(crate) const fn quarters(block: &[u8; 64]) -> [&[u8; 16]; 4] {
    match block.as_chunks().0 {
        [first, second, third, fourth] => [first, second, third, fourth],
        _ => [&[0; 16]; 4],
    }
}

/// Where the four windows of 16 bytes start that the compact scan reads of a text of up to 64 bytes: at 0, at 16 or
/// where the last 16 bytes start, 32 bytes before the end, and 16 bytes before the end. They cover the text and overlap
/// below 64 bytes, and no window passes either end of a text of 16 bytes or more. Below 32 bytes the third window is the
/// first again, and below 16 bytes every window starts at 0.
#[inline]
pub(crate) const fn starts(len: usize) -> [usize; 4] {
    let last = len.saturating_sub(16);
    [0, if last < 16 { last } else { 16 }, last.saturating_sub(16), last]
}

/// The windows of a text of 16 to 64 bytes, which start where [`starts`] says, or `None` for a shorter text.
#[inline]
pub(crate) fn windows(bytes: &[u8]) -> Option<[&[u8; 16]; 4]> {
    let [_, second, third, _] = starts(bytes.len());
    Some([bytes.first_chunk()?, chunk(bytes, second)?, chunk(bytes, third)?, bytes.last_chunk()?])
}

/// The byte that [`padded`] writes after the text. It is in [`PATH`](crate::scan::class::PATH) and not in
/// [`NID`](crate::scan::class::NID), and is no hex digit, so it ends a NID and changes no other answer.
const PADDING: u8 = b'~';

/// A text of 8 to 15 bytes and [`PADDING`] up to 16, as two little-endian words. The bytes from the eighth on come from
/// the last 8 bytes of the text, with those before them shifted out.
#[inline]
pub(crate) const fn padded(bytes: &[u8]) -> [u64; 2] {
    let (Some(first), Some(last)) = (bytes.first_chunk(), bytes.last_chunk()) else {
        return [u64::from_le_bytes([PADDING; 8]); 2];
    };
    let rest = 8 * (bytes.len() & 7);
    // The shift is 64 when the text has 8 bytes, so it takes two steps.
    let after = u64::from_le_bytes(*last) >> (56 - rest) >> 8;
    [u64::from_le_bytes(*first), after | (u64::from_le_bytes([PADDING; 8]) << rest)]
}

#[cfg(test)]
pub(crate) mod tests;
