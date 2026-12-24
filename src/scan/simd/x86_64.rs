//! The kernels of the three `x86_64` levels, with 1 mask bit per byte: SSE2 range compares, SSSE3 nibble lookups with
//! `pshufb`, and the SSSE3 lookups again under AVX2, BMI1, BMI2, LZCNT and POPCNT, with 256-bit blocks of 64 bytes.

use core::arch::x86_64::{
    __m128i,
    __m256i,
    _mm_and_si128,
    _mm_cmpeq_epi8,
    _mm_cmplt_epi8,
    _mm_max_epu8,
    _mm_movemask_epi8,
    _mm_or_si128,
    _mm_set_epi64x,
    _mm_set1_epi8,
    _mm_setzero_si128,
    _mm_shuffle_epi8,
    _mm_srli_epi16,
    _mm_sub_epi8,
    _mm256_and_si256,
    _mm256_broadcastsi128_si256,
    _mm256_castsi128_si256,
    _mm256_cmpeq_epi8,
    _mm256_inserti128_si256,
    _mm256_movemask_epi8,
    _mm256_or_si256,
    _mm256_set_epi64x,
    _mm256_set1_epi8,
    _mm256_setzero_si256,
    _mm256_shuffle_epi8,
    _mm256_srli_epi16,
    _mm256_testz_si256,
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
#[target_feature(enable = "sse2")]
fn load(bytes: &[u8], at: usize) -> __m128i {
    let (low, high) = halves(bytes, at);
    _mm_set_epi64x(high.cast_signed(), low.cast_signed())
}

/// The mask of the bytes of `lanes` whose high bit is set, the first byte lowest.
#[inline]
#[target_feature(enable = "sse2")]
fn mask(lanes: __m128i) -> u64 {
    u64::from(_mm_movemask_epi8(lanes).cast_unsigned())
}

/// The mask of the bytes of `lanes` that are zero.
#[inline]
#[target_feature(enable = "sse2")]
fn zeros(lanes: __m128i) -> u64 {
    mask(_mm_cmpeq_epi8(lanes, _mm_setzero_si128()))
}

/// The mask of the bytes of `lanes` that have a bit of `bits`.
#[inline]
#[target_feature(enable = "sse2")]
fn any(lanes: __m128i, bits: u8) -> u64 {
    zeros(_mm_and_si128(lanes, _mm_set1_epi8(bits.cast_signed()))) ^ 0xFFFF
}

/// All ones in the bytes of `chunk` from `first` to `last`, by an unsigned compare.
#[inline]
#[target_feature(enable = "sse2")]
fn within(chunk: __m128i, first: u8, last: u8) -> __m128i {
    let offset = _mm_sub_epi8(chunk, _mm_set1_epi8(first.cast_signed()));
    let width = _mm_set1_epi8((last - first).cast_signed());
    _mm_cmpeq_epi8(_mm_max_epu8(offset, width), width)
}

/// The mask of the `%` of `chunk`.
#[inline]
#[target_feature(enable = "sse2")]
fn percents(chunk: __m128i) -> u64 {
    mask(_mm_cmpeq_epi8(chunk, _mm_set1_epi8(b'%'.cast_signed())))
}

/// The nibble lookup of `chunk` in `tables`.
#[inline]
#[target_feature(enable = "ssse3")]
fn lookup(chunk: __m128i, tables: (__m128i, __m128i)) -> __m128i {
    let nibble = _mm_set1_epi8(0x0F);
    let low = _mm_shuffle_epi8(tables.0, _mm_and_si128(chunk, nibble));
    _mm_and_si128(low, _mm_shuffle_epi8(tables.1, _mm_and_si128(_mm_srli_epi16::<4>(chunk), nibble)))
}

/// The nibble tables of `nibbles`, in registers.
#[inline]
#[target_feature(enable = "sse2")]
fn tables(nibbles: &Nibbles) -> (__m128i, __m128i) {
    (load(&nibbles.low, 0), load(&nibbles.high, 0))
}

/// The SSSE3 masks of a class and of the hex digits, by nibble lookups with `pshufb`.
#[derive(Clone, Copy)]
struct Shuffle {
    /// The nibble tables of the class.
    class: (__m128i, __m128i),
    /// The nibble tables of [`DIGITS`].
    digits: (__m128i, __m128i),
}

impl Shuffle {
    /// The lookup of `class`.
    #[inline]
    #[target_feature(enable = "ssse3")]
    fn new(class: Class) -> Shuffle {
        Shuffle {
            class: tables(class.nibbles()),
            digits: tables(&DIGITS),
        }
    }

    /// All ones in the bytes of `chunk` outside the class.
    #[inline]
    #[target_feature(enable = "ssse3")]
    fn outside(self, chunk: __m128i) -> __m128i {
        _mm_cmpeq_epi8(lookup(chunk, self.class), _mm_setzero_si128())
    }

    /// The mask of the bytes of `chunk` outside the class.
    #[inline]
    #[target_feature(enable = "ssse3")]
    fn stops(self, chunk: __m128i) -> u64 {
        mask(self.outside(chunk))
    }

    /// Whether the 64 bytes of `bytes` from `at` are all in the class.
    #[inline]
    #[target_feature(enable = "ssse3")]
    fn clear(self, bytes: &[u8], at: usize) -> bool {
        let first = _mm_or_si128(self.outside(load(bytes, at)), self.outside(load(bytes, at + 16)));
        let second = _mm_or_si128(self.outside(load(bytes, at + 32)), self.outside(load(bytes, at + 48)));
        mask(_mm_or_si128(first, second)) == 0
    }

    /// The masks of the hex digits of `chunk` and of its lower-case hex digits.
    #[inline]
    #[target_feature(enable = "ssse3")]
    fn digits(self, chunk: __m128i) -> (u64, u64) {
        let found = lookup(chunk, self.digits);
        (any(found, HEX_DIGIT), any(found, LOWER_DIGIT))
    }
}

/// The SSE2 masks of a class and of the hex digits, by range compares.
#[derive(Clone, Copy)]
struct Compare {
    /// The ranges of ASCII bytes outside the class.
    ranges: &'static [(u8, u8)],
}

impl Compare {
    /// The lookup of `class`.
    #[inline]
    const fn new(class: Class) -> Compare {
        Compare { ranges: class.complement() }
    }

    /// All ones in the bytes of `chunk` outside the class.
    #[inline]
    #[target_feature(enable = "sse2")]
    fn outside(self, chunk: __m128i) -> __m128i {
        let mut outside = _mm_cmplt_epi8(chunk, _mm_setzero_si128());
        for &(first, last) in self.ranges {
            outside = _mm_or_si128(outside, within(chunk, first, last));
        }
        outside
    }

    /// The mask of the bytes of `chunk` outside the class.
    #[inline]
    #[target_feature(enable = "sse2")]
    fn stops(self, chunk: __m128i) -> u64 {
        mask(self.outside(chunk))
    }

    /// Whether the 64 bytes of `bytes` from `at` are all in the class.
    #[inline]
    #[target_feature(enable = "sse2")]
    fn clear(self, bytes: &[u8], at: usize) -> bool {
        let first = _mm_or_si128(self.outside(load(bytes, at)), self.outside(load(bytes, at + 16)));
        let second = _mm_or_si128(self.outside(load(bytes, at + 32)), self.outside(load(bytes, at + 48)));
        mask(_mm_or_si128(first, second)) == 0
    }

    /// The masks of the hex digits of `chunk` and of its lower-case hex digits.
    #[expect(clippy::unused_self, reason = "the kernel loop calls the same methods on every lookup")]
    #[inline]
    #[target_feature(enable = "sse2")]
    fn digits(self, chunk: __m128i) -> (u64, u64) {
        let lower = within(chunk, b'a', b'f');
        let hex = _mm_or_si128(_mm_or_si128(within(chunk, b'0', b'9'), within(chunk, b'A', b'F')), lower);
        (mask(hex), mask(lower))
    }
}

/// The SSSE3 run kernel, 16 bytes per window.
#[inline]
#[target_feature(enable = "ssse3")]
pub(crate) fn ssse3(bytes: &[u8], start: usize, class: Class) -> Run {
    run!(
        bytes,
        start,
        class,
        unit = 1,
        load = load,
        lookup = Shuffle::new(class),
        escaped = ssse3_escaped
    )
}

/// The SSSE3 run kernel from the window at `from`, the first with a `%`.
#[target_feature(enable = "ssse3")]
fn ssse3_escaped(bytes: &[u8], start: usize, from: usize, class: Class) -> Run {
    escaped!(
        bytes,
        start,
        from,
        class,
        unit = 1,
        load = load,
        percents = percents,
        lookup = Shuffle::new(class)
    )
}

/// The SSE2 run kernel, 16 bytes per window.
#[inline]
#[target_feature(enable = "sse2")]
pub(crate) fn sse2(bytes: &[u8], start: usize, class: Class) -> Run {
    run!(bytes, start, class, unit = 1, load = load, lookup = Compare::new(class), escaped = sse2_escaped)
}

/// The SSE2 run kernel from the window at `from`, the first with a `%`.
#[target_feature(enable = "sse2")]
fn sse2_escaped(bytes: &[u8], start: usize, from: usize, class: Class) -> Run {
    escaped!(
        bytes,
        start,
        from,
        class,
        unit = 1,
        load = load,
        percents = percents,
        lookup = Compare::new(class)
    )
}

/// The SSSE3 NID kernel, one window.
#[inline]
#[target_feature(enable = "ssse3")]
pub(crate) fn ssse3_nid(bytes: &[u8], start: usize) -> Run {
    let tables = tables(&NID_CASE);
    nid!(
        bytes,
        start,
        unit = 1,
        load = load,
        stops = |chunk| zeros(lookup(chunk, tables)),
        upper = |chunk| any(lookup(chunk, tables), UPPER),
    )
}

/// The SSE2 NID kernel, one window, by range compares.
#[inline]
#[target_feature(enable = "sse2")]
pub(crate) fn sse2_nid(bytes: &[u8], start: usize) -> Run {
    nid!(
        bytes,
        start,
        unit = 1,
        load = load,
        stops = |chunk| {
            let letters = _mm_or_si128(within(chunk, b'A', b'Z'), within(chunk, b'a', b'z'));
            let hyphens = _mm_cmpeq_epi8(chunk, _mm_set1_epi8(b'-'.cast_signed()));
            mask(_mm_or_si128(_mm_or_si128(letters, within(chunk, b'0', b'9')), hyphens)) ^ 0xFFFF
        },
        upper = |chunk| mask(within(chunk, b'A', b'Z')),
    )
}

/// The 32 bytes from `at`, from four safe `u64` reads.
#[inline]
#[target_feature(enable = "avx2")]
fn load256(bytes: &[u8], at: usize) -> __m256i {
    let (first, second) = halves(bytes, at);
    let (third, fourth) = halves(bytes, at + 16);
    _mm256_set_epi64x(fourth.cast_signed(), third.cast_signed(), second.cast_signed(), first.cast_signed())
}

/// The nibble lookup of `chunk`, 32 bytes, in `tables`, which hold their 16 bytes in both lanes.
#[inline]
#[target_feature(enable = "avx2")]
fn lookup256(chunk: __m256i, tables: (__m256i, __m256i)) -> __m256i {
    let nibble = _mm256_set1_epi8(0x0F);
    let low = _mm256_shuffle_epi8(tables.0, _mm256_and_si256(chunk, nibble));
    _mm256_and_si256(low, _mm256_shuffle_epi8(tables.1, _mm256_and_si256(_mm256_srli_epi16::<4>(chunk), nibble)))
}

/// `tables` in both lanes of a register each.
#[inline]
#[target_feature(enable = "avx2")]
fn widen(tables: (__m128i, __m128i)) -> (__m256i, __m256i) {
    (_mm256_broadcastsi128_si256(tables.0), _mm256_broadcastsi128_si256(tables.1))
}

/// The AVX2 masks of a class: the SSSE3 lookup for windows of 16 bytes, and its tables in both lanes of a 256-bit
/// register for blocks of 64 bytes.
#[derive(Clone, Copy)]
struct Wide {
    /// The 128-bit lookup.
    narrow: Shuffle,
    /// The nibble tables of the class, in both lanes.
    class: (__m256i, __m256i),
}

impl Wide {
    /// The lookup of `class`.
    #[inline]
    #[target_feature(enable = "avx2")]
    fn new(class: Class) -> Wide {
        let narrow = Shuffle::new(class);
        Wide {
            narrow,
            class: widen(narrow.class),
        }
    }

    /// The mask of the bytes of `chunk` outside the class.
    #[inline]
    #[target_feature(enable = "avx2")]
    fn stops(self, chunk: __m128i) -> u64 {
        self.narrow.stops(chunk)
    }

    /// All ones in the bytes of `chunk`, 32 of them, outside the class.
    #[inline]
    #[target_feature(enable = "avx2")]
    fn outside(self, chunk: __m256i) -> __m256i {
        _mm256_cmpeq_epi8(lookup256(chunk, self.class), _mm256_setzero_si256())
    }

    /// Whether the 64 bytes of `bytes` from `at` are all in the class.
    #[inline]
    #[target_feature(enable = "avx2")]
    fn clear(self, bytes: &[u8], at: usize) -> bool {
        let outside = _mm256_or_si256(self.outside(load256(bytes, at)), self.outside(load256(bytes, at + 32)));
        _mm256_testz_si256(outside, outside) != 0
    }
}

/// The AVX2 run kernel, 16 bytes per window and 64 per block.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub(crate) fn avx2(bytes: &[u8], start: usize, class: Class) -> Run {
    run!(bytes, start, class, unit = 1, load = load, lookup = Wide::new(class), escaped = avx2_escaped)
}

/// The AVX2 run kernel from the window at `from`, the first with a `%`.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
fn avx2_escaped(bytes: &[u8], start: usize, from: usize, class: Class) -> Run {
    escaped!(
        bytes,
        start,
        from,
        class,
        unit = 1,
        load = load,
        percents = percents,
        lookup = Shuffle::new(class)
    )
}

/// The AVX2 NID kernel, one window.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub(crate) fn avx2_nid(bytes: &[u8], start: usize) -> Run {
    let tables = tables(&NID_CASE);
    nid!(
        bytes,
        start,
        unit = 1,
        load = load,
        stops = |chunk| zeros(lookup(chunk, tables)),
        upper = |chunk| any(lookup(chunk, tables), UPPER),
    )
}

/// The SSSE3 mask kernel: the masks of a text of 16 to 64 bytes, from its four windows.
#[inline]
#[target_feature(enable = "ssse3")]
pub(crate) fn masks(bytes: &[u8]) -> Masks {
    let at = windows(bytes.len());
    let chunks = at.map(|at| load(bytes, at));
    let nid = tables(&NID_CASE);
    let class = tables(Class::Path.nibbles());
    let found = chunks.map(|chunk| lookup(chunk, nid));
    Masks {
        nid: join(found.map(|found| zeros(found) ^ 0xFFFF), at),
        upper: join(found.map(|found| any(found, UPPER)), at),
        path: join(chunks.map(|chunk| zeros(lookup(chunk, class)) ^ 0xFFFF), at),
    }
}

/// The 16-bit masks of the two windows in each of `pairs`, from the bytes of each that are not zero.
#[inline]
#[target_feature(enable = "avx2")]
fn split256(pairs: [__m256i; 2]) -> [u64; 4] {
    let [first, second] = pairs.map(|pair| u64::from(_mm256_movemask_epi8(_mm256_cmpeq_epi8(pair, _mm256_setzero_si256())).cast_unsigned() ^ u32::MAX));
    [first & 0xFFFF, first >> 16, second & 0xFFFF, second >> 16]
}

/// The AVX2 mask kernel: the masks of a text of 16 to 64 bytes, from its four windows in two registers.
#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn masks256(bytes: &[u8]) -> Masks {
    let pair = |first: usize, second: usize| _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(load(bytes, first)), load(bytes, second));
    let at = windows(bytes.len());
    let chunks = [pair(at[0], at[1]), pair(at[2], at[3])];
    let nid = widen(tables(&NID_CASE));
    let class = widen(tables(Class::Path.nibbles()));
    let found = chunks.map(|chunk| lookup256(chunk, nid));
    Masks {
        nid: join(split256(found), at),
        upper: join(split256(found.map(|found| _mm256_and_si256(found, _mm256_set1_epi8(UPPER.cast_signed())))), at),
        path: join(split256(chunks.map(|chunk| lookup256(chunk, class))), at),
    }
}
