//! The NEON kernels: nibble lookups, with 4 mask bits per byte.

use core::arch::aarch64::{
    uint8x16_t,
    vandq_u8,
    vceqq_u8,
    vceqzq_u8,
    vdupq_n_u8,
    vdupq_n_u64,
    vget_lane_u64,
    vgetq_lane_u64,
    vmaxvq_u8,
    vorrq_u8,
    vpaddq_u8,
    vqtbl1q_u8,
    vreinterpret_u64_u8,
    vreinterpretq_u8_u64,
    vreinterpretq_u16_u8,
    vreinterpretq_u64_u8,
    vsetq_lane_u64,
    vshrn_n_u16,
    vshrq_n_u8,
    vtstq_u8,
};

use crate::scan::{
    Run,
    class::Class,
    simd::{
        Masks,
        halves,
        join,
        kernels::{escaped, nid, run},
        nibbles::{DIGITS, HEX_DIGIT, LOWER_DIGIT, NID_CASE, Nibbles, UPPER},
        windows,
    },
};

/// The 16 bytes from `at`, from two safe `u64` reads.
#[inline]
#[target_feature(enable = "neon")]
fn load(bytes: &[u8], at: usize) -> uint8x16_t {
    let (low, high) = halves(bytes, at);
    vreinterpretq_u8_u64(vsetq_lane_u64::<1>(high, vdupq_n_u64(low)))
}

/// The mask of `lanes`, whose bytes are all zeros or all ones: 4 bits per byte, the first byte lowest.
#[inline]
#[target_feature(enable = "neon")]
fn mask(lanes: uint8x16_t) -> u64 {
    vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(lanes))))
}

/// The mask of the `%` of `chunk`.
#[inline]
#[target_feature(enable = "neon")]
fn percents(chunk: uint8x16_t) -> u64 {
    mask(vceqq_u8(chunk, vdupq_n_u8(b'%')))
}

/// The nibble lookup of `chunk` in `tables`.
#[inline]
#[target_feature(enable = "neon")]
fn lookup(chunk: uint8x16_t, tables: (uint8x16_t, uint8x16_t)) -> uint8x16_t {
    vandq_u8(
        vqtbl1q_u8(tables.0, vandq_u8(chunk, vdupq_n_u8(0x0F))),
        vqtbl1q_u8(tables.1, vshrq_n_u8::<4>(chunk)),
    )
}

/// The nibble tables of `nibbles`, in registers.
#[inline]
#[target_feature(enable = "neon")]
fn tables(nibbles: &Nibbles) -> (uint8x16_t, uint8x16_t) {
    (load(&nibbles.low, 0), load(&nibbles.high, 0))
}

/// The masks of a class and of the hex digits.
#[derive(Clone, Copy)]
struct Lookup {
    /// The nibble tables of the class.
    class: (uint8x16_t, uint8x16_t),
    /// The nibble tables of [`DIGITS`].
    digits: (uint8x16_t, uint8x16_t),
}

impl Lookup {
    /// The lookup of `class`.
    #[inline]
    #[target_feature(enable = "neon")]
    fn new(class: Class) -> Lookup {
        Lookup {
            class: tables(class.nibbles()),
            digits: tables(&DIGITS),
        }
    }

    /// All ones in the bytes of `chunk` outside the class.
    #[inline]
    #[target_feature(enable = "neon")]
    fn outside(self, chunk: uint8x16_t) -> uint8x16_t {
        vceqzq_u8(lookup(chunk, self.class))
    }

    /// The mask of the bytes of `chunk` outside the class.
    #[inline]
    #[target_feature(enable = "neon")]
    fn stops(self, chunk: uint8x16_t) -> u64 {
        mask(self.outside(chunk))
    }

    /// Whether the 64 bytes of `bytes` from `at` are all in the class.
    #[inline]
    #[target_feature(enable = "neon")]
    fn clear(self, bytes: &[u8], at: usize) -> bool {
        let first = vorrq_u8(self.outside(load(bytes, at)), self.outside(load(bytes, at + 16)));
        let second = vorrq_u8(self.outside(load(bytes, at + 32)), self.outside(load(bytes, at + 48)));
        vmaxvq_u8(vorrq_u8(first, second)) == 0
    }

    /// The masks of the hex digits of `chunk` and of its lower-case hex digits.
    #[inline]
    #[target_feature(enable = "neon")]
    fn digits(self, chunk: uint8x16_t) -> (u64, u64) {
        let found = lookup(chunk, self.digits);
        (mask(vtstq_u8(found, vdupq_n_u8(HEX_DIGIT))), mask(vtstq_u8(found, vdupq_n_u8(LOWER_DIGIT))))
    }
}

/// The NEON run kernel, 16 bytes per window.
#[inline]
#[target_feature(enable = "neon")]
pub(crate) fn run(bytes: &[u8], start: usize, class: Class) -> Run {
    run!(bytes, start, class, unit = 4, load = load, lookup = Lookup::new(class), escaped = escaped)
}

/// The NEON run kernel from the window at `from`, the first with a `%`.
#[target_feature(enable = "neon")]
fn escaped(bytes: &[u8], start: usize, from: usize, class: Class) -> Run {
    escaped!(
        bytes,
        start,
        from,
        class,
        unit = 4,
        load = load,
        percents = percents,
        lookup = Lookup::new(class)
    )
}

/// The NEON NID kernel, one window.
#[inline]
#[target_feature(enable = "neon")]
pub(crate) fn nid(bytes: &[u8], start: usize) -> Run {
    let tables = tables(&NID_CASE);
    nid!(
        bytes,
        start,
        unit = 4,
        load = load,
        stops = |chunk| mask(vceqzq_u8(lookup(chunk, tables))),
        upper = |chunk| mask(vtstq_u8(lookup(chunk, tables), vdupq_n_u8(UPPER))),
    )
}

/// The weight of each byte's bit in its group of 8, for [`bits`].
const WEIGHTS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

/// The mask of `lanes`, four windows whose bytes are all zeros or all ones: 1 bit per byte, the first byte lowest.
/// Each byte keeps its weight, and three rounds of pairwise sums add up each group of 8.
#[inline]
#[target_feature(enable = "neon")]
fn bits(lanes: [uint8x16_t; 4]) -> u64 {
    let weights = load(&WEIGHTS, 0);
    let [first, second, third, fourth] = lanes.map(|lane| vandq_u8(lane, weights));
    let sums = vpaddq_u8(vpaddq_u8(first, second), vpaddq_u8(third, fourth));
    vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(sums, sums)))
}

/// The 16-bit masks of the four windows in a mask from [`bits`].
const fn split(bits: u64) -> [u64; 4] {
    [bits & 0xFFFF, (bits >> 16) & 0xFFFF, (bits >> 32) & 0xFFFF, bits >> 48]
}

/// The NEON mask kernel: the masks of a text of 16 to 64 bytes, from its four windows.
#[inline]
#[target_feature(enable = "neon")]
pub(crate) fn masks(bytes: &[u8]) -> Masks {
    let at = windows(bytes.len());
    let chunks = at.map(|at| load(bytes, at));
    let nid = tables(&NID_CASE);
    let class = tables(Class::Path.nibbles());
    let found = chunks.map(|chunk| lookup(chunk, nid));
    Masks {
        nid: join(split(bits(found.map(|found| vtstq_u8(found, found)))), at),
        upper: join(split(bits(found.map(|found| vtstq_u8(found, vdupq_n_u8(UPPER))))), at),
        path: join(
            split(bits(chunks.map(|chunk| {
                let found = lookup(chunk, class);
                vtstq_u8(found, found)
            }))),
            at,
        ),
    }
}
