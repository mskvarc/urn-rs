//! The NEON kernels: nibble lookups, with 4 mask bits per byte.

use core::arch::aarch64::{
    uint8x16_t,
    uint8x16x2_t,
    uint8x16x4_t,
    vaddq_u8,
    vandq_u8,
    vceqq_u8,
    vceqzq_u8,
    vcltzq_s8,
    vdupq_n_u8,
    vdupq_n_u64,
    vget_lane_u64,
    vgetq_lane_u64,
    vmaxvq_u8,
    vminq_u8,
    vminvq_u8,
    vorrq_u8,
    vpaddq_u8,
    vqtbl1q_u8,
    vqtbl2q_u8,
    vqtbl4q_u8,
    vreinterpret_u64_u8,
    vreinterpretq_s8_u8,
    vreinterpretq_u8_u64,
    vreinterpretq_u16_u8,
    vreinterpretq_u64_u8,
    vsetq_lane_u64,
    vshrn_n_u16,
    vshrq_n_u8,
    vsubq_u8,
    vtstq_u8,
};

use crate::scan::{
    Run,
    class::Class,
    simd::{
        compact::Marks,
        kernels::{escaped, nid, run},
        nibbles::{DIGITS, FROM_ZERO, HEX_DIGIT, IN_NID, LOWER_DIGIT, NID_CASE, Nibbles, UPPER, WHOLE},
        padded,
        quarters,
        starts,
        windows,
        words,
    },
};

/// The 16 bytes of `window`, from two words.
#[inline]
#[target_feature(enable = "neon")]
fn load(window: &[u8; 16]) -> uint8x16_t {
    let [low, high] = words(window);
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
    (load(&nibbles.low), load(&nibbles.high))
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

    /// Whether the bytes of `block` are all in the class.
    #[inline]
    #[target_feature(enable = "neon")]
    fn clear(self, block: &[u8; 64]) -> bool {
        let [first, second, third, fourth] = quarters(block);
        let first = vorrq_u8(self.outside(load(first)), self.outside(load(second)));
        let second = vorrq_u8(self.outside(load(third)), self.outside(load(fourth)));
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
pub(crate) fn escaped(bytes: &[u8], start: usize, from: usize, class: Class) -> Run {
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
    let weights = load(&WEIGHTS);
    let [first, second, third, fourth] = lanes;
    let low = vpaddq_u8(vandq_u8(first, weights), vandq_u8(second, weights));
    let high = vpaddq_u8(vandq_u8(third, weights), vandq_u8(fourth, weights));
    let sums = vpaddq_u8(low, high);
    vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(sums, sums)))
}

/// The windows of a text of 8 to 64 bytes for the compact scan, which start where [`starts`] says.
#[derive(Clone, Copy)]
pub(crate) struct Text {
    /// The bytes of the windows.
    chunks: [uint8x16_t; 4],
    /// The lookups of the bytes in [`WHOLE`].
    found: [uint8x16_t; 4],
}

/// Reads the windows of `bytes`, a text of 8 to 64 bytes. All windows of a text below 16 bytes hold it with padding.
#[inline]
#[target_feature(enable = "neon")]
pub(crate) fn read(bytes: &[u8]) -> Text {
    let chunks = if let Some([first, second, third, fourth]) = windows(bytes) {
        [load(first), load(second), load(third), load(fourth)]
    } else {
        let [low, high] = padded(bytes);
        [vreinterpretq_u8_u64(vsetq_lane_u64::<1>(high, vdupq_n_u64(low))); 4]
    };
    let tables = tables(&WHOLE);
    let [first, second, third, fourth] = chunks;
    Text {
        chunks,
        found: [lookup(first, tables), lookup(second, tables), lookup(third, tables), lookup(fourth, tables)],
    }
}

/// The masks of the first window of `text` from byte 4, 4 bits per byte: of the bytes outside
/// [`NID`](crate::scan::class::NID), and of the bytes with the case bit.
#[inline]
#[target_feature(enable = "neon")]
pub(crate) fn head(text: Text) -> (u64, u64) {
    let [found, ..] = text.found;
    let [chunk, ..] = text.chunks;
    let stops = mask(vceqzq_u8(vandq_u8(found, vdupq_n_u8(IN_NID))));
    let cased = mask(vtstq_u8(chunk, vdupq_n_u8(0x20)));
    (stops >> 16, cased >> 16)
}

/// Whether every byte of `text` is in [`PATH`](crate::scan::class::PATH).
#[inline]
#[target_feature(enable = "neon")]
pub(crate) fn clear(text: Text) -> bool {
    least(text.found) != 0
}

/// The least byte of `lanes`.
#[inline]
#[target_feature(enable = "neon")]
fn least(lanes: [uint8x16_t; 4]) -> u8 {
    let [first, second, third, fourth] = lanes;
    vminvq_u8(vminq_u8(vminq_u8(first, second), vminq_u8(third, fourth)))
}

/// The place of the first byte of `bytes`, a text of more than 64 bytes, outside [`PATH`](crate::scan::class::PATH), or
/// the length where there is none. The last 64 bytes overlap those before them.
#[inline]
#[target_feature(enable = "neon")]
pub(crate) fn clean(bytes: &[u8]) -> usize {
    let tables = tables(&WHOLE);
    let (blocks, rest) = bytes.as_chunks::<64>();
    for (index, block) in blocks.iter().enumerate() {
        if let Some(place) = outside(block, tables) {
            return 64 * index + place;
        }
    }
    match bytes.last_chunk() {
        Some(block) if !rest.is_empty() => outside(block, tables).map_or(bytes.len(), |place| bytes.len() - 64 + place),
        _ => bytes.len(),
    }
}

/// The place of the first byte of `block` outside [`PATH`](crate::scan::class::PATH), by `tables`, which are those of
/// [`WHOLE`].
#[inline]
#[target_feature(enable = "neon")]
fn outside(block: &[u8; 64], tables: (uint8x16_t, uint8x16_t)) -> Option<usize> {
    let [first, second, third, fourth] = quarters(block);
    let found = [
        lookup(load(first), tables),
        lookup(load(second), tables),
        lookup(load(third), tables),
        lookup(load(fourth), tables),
    ];
    if least(found) != 0 {
        None
    } else {
        Some(equal(found, 0).trailing_zeros() as usize)
    }
}

/// The [`Marks`] of `text`, whose length is `len`. It moves the overlapping windows apart first: a lookup by the places
/// of the text's bytes in them, where a place past the end gives zero.
#[inline]
#[target_feature(enable = "neon")]
pub(crate) fn marks(text: Text, len: usize) -> Marks {
    let [_, second, third, _] = starts(len);
    let one = places(16 - second);
    let two = places(32 - third);
    let three = vaddq_u8(two, vdupq_n_u8(16));
    let chunks = apart(text.chunks, one, two, three);
    let percent = equal(chunks, b'%');
    let (hex, lower) = if percent == 0 { (0, 0) } else { digits_of(chunks) };
    Marks {
        outside: equal(apart(text.found, one, two, three), 0) & (u64::MAX >> (64 - len)),
        percent,
        question: equal(chunks, b'?'),
        hex,
        lower,
    }
}

/// The places of the 16 bytes from `from`.
#[inline]
#[target_feature(enable = "neon")]
#[expect(clippy::cast_possible_truncation, reason = "`from` is at most 32")]
fn places(from: usize) -> uint8x16_t {
    vaddq_u8(load(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]), vdupq_n_u8(from as u8))
}

/// The windows `lanes` with no overlap: the first, the second by the places `one`, and the last two by the places `two`
/// and `three` in both.
#[inline]
#[target_feature(enable = "neon")]
fn apart(lanes: [uint8x16_t; 4], one: uint8x16_t, two: uint8x16_t, three: uint8x16_t) -> [uint8x16_t; 4] {
    let [first, second, third, fourth] = lanes;
    let last = uint8x16x2_t(third, fourth);
    [first, vqtbl1q_u8(second, one), vqtbl2q_u8(last, two), vqtbl2q_u8(last, three)]
}

/// The mask of the bytes of `lanes` that equal `byte`.
#[inline]
#[target_feature(enable = "neon")]
fn equal(lanes: [uint8x16_t; 4], byte: u8) -> u64 {
    let [first, second, third, fourth] = lanes;
    let byte = vdupq_n_u8(byte);
    bits([vceqq_u8(first, byte), vceqq_u8(second, byte), vceqq_u8(third, byte), vceqq_u8(fourth, byte)])
}

/// The masks of the hex digits of `lanes` and of the lower-case hex digits, by a lookup of each byte in [`FROM_ZERO`].
#[inline]
#[target_feature(enable = "neon")]
fn digits_of(lanes: [uint8x16_t; 4]) -> (u64, u64) {
    let [first, second, third, fourth] = quarters(&FROM_ZERO);
    let table = uint8x16x4_t(load(first), load(second), load(third), load(fourth));
    let zero = vdupq_n_u8(b'0');
    let [first, second, third, fourth] = lanes;
    let first = vqtbl4q_u8(table, vsubq_u8(first, zero));
    let second = vqtbl4q_u8(table, vsubq_u8(second, zero));
    let third = vqtbl4q_u8(table, vsubq_u8(third, zero));
    let fourth = vqtbl4q_u8(table, vsubq_u8(fourth, zero));
    let hex = bits([
        vtstq_u8(first, first),
        vtstq_u8(second, second),
        vtstq_u8(third, third),
        vtstq_u8(fourth, fourth),
    ]);
    // The high bit marks the lower-case letters, which makes those lanes the negative ones.
    let signed = [
        vreinterpretq_s8_u8(first),
        vreinterpretq_s8_u8(second),
        vreinterpretq_s8_u8(third),
        vreinterpretq_s8_u8(fourth),
    ];
    let lower = bits([vcltzq_s8(signed[0]), vcltzq_s8(signed[1]), vcltzq_s8(signed[2]), vcltzq_s8(signed[3])]);
    (hex, lower)
}
