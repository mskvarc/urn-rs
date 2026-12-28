//! The kernels of the three `x86_64` levels, with 1 mask bit per byte: SSE2 range compares, SSSE3 nibble lookups with
//! `pshufb`, and the SSSE3 lookups again under AVX2, BMI1, BMI2, LZCNT and POPCNT, with 256-bit blocks of 64 bytes.

use core::arch::x86_64::{
    __m128i,
    __m256i,
    _mm_add_epi8,
    _mm_and_si128,
    _mm_cmpeq_epi8,
    _mm_cmpgt_epi8,
    _mm_cmplt_epi8,
    _mm_max_epu8,
    _mm_min_epu8,
    _mm_movemask_epi8,
    _mm_or_si128,
    _mm_set_epi64x,
    _mm_set1_epi8,
    _mm_setzero_si128,
    _mm_shuffle_epi8,
    _mm_slli_epi16,
    _mm_srli_epi16,
    _mm_sub_epi8,
    _mm256_and_si256,
    _mm256_broadcastsi128_si256,
    _mm256_castsi128_si256,
    _mm256_castsi256_si128,
    _mm256_cmpeq_epi8,
    _mm256_cmpgt_epi8,
    _mm256_inserti128_si256,
    _mm256_min_epu8,
    _mm256_movemask_epi8,
    _mm256_or_si256,
    _mm256_set1_epi8,
    _mm256_setzero_si256,
    _mm256_shuffle_epi8,
    _mm256_slli_epi16,
    _mm256_srli_epi16,
    _mm256_testz_si256,
};

use crate::scan::{
    Run,
    class::{self, Class, is},
    simd::{
        compact::Marks,
        kernels::{escaped, nid, run},
        nibbles::{DIGITS, HEX_DIGIT, IN_NID, LOWER_DIGIT, NID_CASE, Nibbles, UPPER, WHOLE},
        padded,
        quarters,
        starts,
        windows,
        words,
    },
};

/// The 16 bytes of `window`, from two words.
#[inline]
#[target_feature(enable = "sse2")]
fn load(window: &[u8; 16]) -> __m128i {
    let [low, high] = words(window);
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

/// The nibble lookup of `chunk` in `tables`. `pshufb` reads the low nibble of a byte below 0x80 and gives zero for the
/// others, which no table holds either, so the low nibbles need no mask.
#[inline]
#[target_feature(enable = "ssse3")]
fn lookup(chunk: __m128i, tables: (__m128i, __m128i)) -> __m128i {
    let nibble = _mm_set1_epi8(0x0F);
    let low = _mm_shuffle_epi8(tables.0, chunk);
    _mm_and_si128(low, _mm_shuffle_epi8(tables.1, _mm_and_si128(_mm_srli_epi16::<4>(chunk), nibble)))
}

/// The nibble tables of `nibbles`, in registers.
#[inline]
#[target_feature(enable = "sse2")]
fn tables(nibbles: &Nibbles) -> (__m128i, __m128i) {
    (load(&nibbles.low), load(&nibbles.high))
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

    /// Whether the bytes of `block` are all in the class.
    #[inline]
    #[target_feature(enable = "ssse3")]
    fn clear(self, block: &[u8; 64]) -> bool {
        let [first, second, third, fourth] = quarters(block);
        let first = _mm_or_si128(self.outside(load(first)), self.outside(load(second)));
        let second = _mm_or_si128(self.outside(load(third)), self.outside(load(fourth)));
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

    /// Whether the bytes of `block` are all in the class.
    #[inline]
    #[target_feature(enable = "sse2")]
    fn clear(self, block: &[u8; 64]) -> bool {
        let [first, second, third, fourth] = quarters(block);
        let first = _mm_or_si128(self.outside(load(first)), self.outside(load(second)));
        let second = _mm_or_si128(self.outside(load(third)), self.outside(load(fourth)));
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
pub(crate) fn ssse3_escaped(bytes: &[u8], start: usize, from: usize, class: Class) -> Run {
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
pub(crate) fn sse2_escaped(bytes: &[u8], start: usize, from: usize, class: Class) -> Run {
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

/// The two halves of `block`, each in a register.
#[inline]
#[target_feature(enable = "avx2")]
fn halves(block: &[u8; 64]) -> [__m256i; 2] {
    let [first, second, third, fourth] = quarters(block);
    [pair(first, second), pair(third, fourth)]
}

/// Two windows in one register, `first` in the lower half.
#[inline]
#[target_feature(enable = "avx2")]
fn pair(first: &[u8; 16], second: &[u8; 16]) -> __m256i {
    _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(load(first)), load(second))
}

/// The nibble lookup of `chunk`, 32 bytes, in `tables`, which hold their 16 bytes in both lanes.
#[inline]
#[target_feature(enable = "avx2")]
fn lookup256(chunk: __m256i, tables: (__m256i, __m256i)) -> __m256i {
    let nibble = _mm256_set1_epi8(0x0F);
    let low = _mm256_shuffle_epi8(tables.0, chunk);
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

    /// Whether the bytes of `block` are all in the class.
    #[inline]
    #[target_feature(enable = "avx2")]
    fn clear(self, block: &[u8; 64]) -> bool {
        let [first, second] = halves(block);
        let outside = _mm256_or_si256(self.outside(first), self.outside(second));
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
pub(crate) fn avx2_escaped(bytes: &[u8], start: usize, from: usize, class: Class) -> Run {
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

/// The masks of the bytes of `window` that are `first`, and of those that are `second`.
#[inline]
#[target_feature(enable = "sse2")]
fn both(window: &[u8; 16], first: __m128i, second: __m128i) -> (u64, u64) {
    let chunk = load(window);
    (mask(_mm_cmpeq_epi8(chunk, first)), mask(_mm_cmpeq_epi8(chunk, second)))
}

/// What [`words::marks`](crate::words::marks) gives, 16 bytes at a time.
#[inline]
#[target_feature(enable = "sse2")]
pub(crate) fn marks_of(text: &[u8], first: u8, second: u8) -> (u64, u64) {
    use crate::words;

    let (windows, rest) = text.as_chunks::<16>();
    let Some(last) = text.last_chunk() else {
        return words::marks(text, first, second);
    };
    let (first, second) = (_mm_set1_epi8(first.cast_signed()), _mm_set1_epi8(second.cast_signed()));
    let (mut firsts, mut seconds, mut at) = (0, 0, 0);
    for window in windows.iter().take(4) {
        let found = both(window, first, second);
        firsts |= found.0 << at;
        seconds |= found.1 << at;
        at += 16;
    }
    if at < 64 && !rest.is_empty() {
        // The last window ends at the end of the text. The bytes that the window before holds are shifted out.
        let found = both(last, first, second);
        let seen = 16 - rest.len();
        firsts |= found.0 >> seen << at;
        seconds |= found.1 >> seen << at;
    }
    (firsts, seconds)
}

/// The windows of a text of 8 to 64 bytes for the SSSE3 compact scan, which start where [`starts`] says.
#[derive(Clone, Copy)]
pub(crate) struct Text {
    /// The bytes of the windows.
    chunks: [__m128i; 4],
    /// The lookups of the bytes in [`WHOLE`].
    found: [__m128i; 4],
}

/// Reads the windows of `bytes`, a text of 8 to 64 bytes. All windows of a text below 16 bytes hold it with padding.
#[inline]
#[target_feature(enable = "ssse3")]
pub(crate) fn read(bytes: &[u8]) -> Text {
    let chunks = if let Some([first, second, third, fourth]) = windows(bytes) {
        [load(first), load(second), load(third), load(fourth)]
    } else {
        [padding(bytes); 4]
    };
    let tables = tables(&WHOLE);
    let [first, second, third, fourth] = chunks;
    Text {
        chunks,
        found: [lookup(first, tables), lookup(second, tables), lookup(third, tables), lookup(fourth, tables)],
    }
}

/// `bytes`, a text of 8 to 15 bytes, with padding up to 16.
#[inline]
#[target_feature(enable = "sse2")]
fn padding(bytes: &[u8]) -> __m128i {
    let [low, high] = padded(bytes);
    _mm_set_epi64x(high.cast_signed(), low.cast_signed())
}

/// The masks of a window from byte 4, given its bytes and their lookups in [`WHOLE`]: of the bytes outside
/// [`NID`](crate::scan::class::NID), and of the bytes with the case bit. That bit moves to the high bit of its byte, and
/// what the shift moves in from the byte below ends up lower.
#[inline]
#[target_feature(enable = "sse2")]
fn head_of(chunk: __m128i, found: __m128i) -> (u64, u64) {
    let stops = zeros(_mm_and_si128(found, _mm_set1_epi8(IN_NID.cast_signed())));
    let cased = mask(_mm_slli_epi16::<2>(chunk));
    (stops >> 4, cased >> 4)
}

/// [`head_of`] for the first window of `text`.
#[inline]
#[target_feature(enable = "ssse3")]
pub(crate) fn head(text: Text) -> (u64, u64) {
    let ([chunk, ..], [found, ..]) = (text.chunks, text.found);
    head_of(chunk, found)
}

/// Whether every byte of `text` is in [`PATH`](crate::scan::class::PATH).
#[inline]
#[target_feature(enable = "ssse3")]
pub(crate) fn clear(text: Text) -> bool {
    let [first, second, third, fourth] = text.found;
    zeros(_mm_min_epu8(_mm_min_epu8(first, second), _mm_min_epu8(third, fourth))) == 0
}

/// The place of the first byte of `bytes`, a text of more than 64 bytes, outside [`PATH`](crate::scan::class::PATH), or
/// the length where there is none. The last 64 bytes overlap those before them.
#[inline]
#[target_feature(enable = "ssse3")]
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
#[target_feature(enable = "ssse3")]
fn outside(block: &[u8; 64], tables: (__m128i, __m128i)) -> Option<usize> {
    let [first, second, third, fourth] = quarters(block);
    let [first, second] = [lookup(load(first), tables), lookup(load(second), tables)];
    let [third, fourth] = [lookup(load(third), tables), lookup(load(fourth), tables)];
    if zeros(_mm_min_epu8(_mm_min_epu8(first, second), _mm_min_epu8(third, fourth))) == 0 {
        return None;
    }
    let first = zeros(first) | (zeros(second) << 16);
    let last = zeros(third) | (zeros(fourth) << 16);
    Some((first | (last << 32)).trailing_zeros() as usize)
}

/// Where the bits of the four windows of a text go in its mask.
#[derive(Clone, Copy)]
struct Places {
    /// Where the second window starts.
    second: usize,
    /// Where the third window starts.
    third: usize,
    /// All ones when the text has 32 bytes or more, and zero below, where the last two windows repeat the first two.
    keep: u64,
}

impl Places {
    /// The places for a text of `len` bytes.
    #[inline]
    const fn new(len: usize) -> Places {
        let [_, second, third, _] = starts(len);
        Places {
            second,
            third,
            keep: if len < 32 { 0 } else { u64::MAX },
        }
    }

    /// The mask of the text from those of its first two windows and of its last two, 16 bits for each window. The
    /// last two are next to each other in a text of 32 bytes or more.
    #[inline]
    const fn join(self, first: u64, last: u64) -> u64 {
        (first & 0xFFFF) | ((first >> 16) << self.second) | ((last & self.keep) << self.third)
    }
}

/// The mask of the text whose windows are `lanes`, of the bytes whose high bit is set.
#[inline]
#[target_feature(enable = "sse2")]
fn joined(lanes: [__m128i; 4], places: Places) -> u64 {
    let [first, second, third, fourth] = lanes;
    places.join(mask(first) | (mask(second) << 16), mask(third) | (mask(fourth) << 16))
}

/// The mask of the bytes of the windows `lanes` that equal `byte`.
#[inline]
#[target_feature(enable = "sse2")]
fn equal(lanes: [__m128i; 4], byte: u8, places: Places) -> u64 {
    let [first, second, third, fourth] = lanes;
    let byte = _mm_set1_epi8(byte.cast_signed());
    let equal = [
        _mm_cmpeq_epi8(first, byte),
        _mm_cmpeq_epi8(second, byte),
        _mm_cmpeq_epi8(third, byte),
        _mm_cmpeq_epi8(fourth, byte),
    ];
    joined(equal, places)
}

/// The masks of the hex digits and of the lower-case hex digits, from the lookups of the windows in [`DIGITS`]. A
/// lookup is above zero for a hex digit, and the shift takes [`LOWER_DIGIT`] to the high bit of its byte.
#[inline]
#[target_feature(enable = "sse2")]
fn digits_of(lanes: [__m128i; 4], places: Places) -> (u64, u64) {
    let [first, second, third, fourth] = lanes;
    let zero = _mm_setzero_si128();
    let hex = [
        _mm_cmpgt_epi8(first, zero),
        _mm_cmpgt_epi8(second, zero),
        _mm_cmpgt_epi8(third, zero),
        _mm_cmpgt_epi8(fourth, zero),
    ];
    let lower = [
        _mm_slli_epi16::<5>(first),
        _mm_slli_epi16::<5>(second),
        _mm_slli_epi16::<5>(third),
        _mm_slli_epi16::<5>(fourth),
    ];
    (joined(hex, places), joined(lower, places))
}

/// The [`Marks`] of `text`, whose length is `len`.
#[inline]
#[target_feature(enable = "ssse3")]
pub(crate) fn marks(text: Text, len: usize) -> Marks {
    let places = Places::new(len);
    let percent = equal(text.chunks, b'%', places);
    let (hex, lower) = if percent == 0 {
        (0, 0)
    } else {
        let tables = tables(&DIGITS);
        let [first, second, third, fourth] = text.chunks;
        digits_of(
            [lookup(first, tables), lookup(second, tables), lookup(third, tables), lookup(fourth, tables)],
            places,
        )
    };
    Marks {
        outside: equal(text.found, 0, places),
        percent,
        question: equal(text.chunks, b'?', places),
        hex,
        lower,
    }
}

/// The bytes of [`PATH`](crate::scan::class::PATH) that are no letter and not from `&` to `;`.
const RARE: [u8; 6] = *b"!$=@_~";

/// Whether `byte` is one of `bytes`.
const fn is_one_of(byte: u8, bytes: &[u8]) -> bool {
    let mut rest = bytes;
    while let [first, tail @ ..] = rest {
        if *first == byte {
            return true;
        }
        rest = tail;
    }
    false
}

// The compares of `common` and `rare` give the class.
const _: () = {
    let mut byte: u8 = 0;
    loop {
        let compared = byte.is_ascii_alphabetic() || matches!(byte, b'&'..=b';') || is_one_of(byte, &RARE);
        assert!(is(byte, class::PATH) == compared, "the compares of the SSE2 level give the class");
        if byte == u8::MAX {
            break;
        }
        byte += 1;
    }
};

/// All ones in the bytes of `chunk` from `first` to `last`, two ASCII bytes. The addition takes `last` to the highest
/// signed byte, where one compare tells the range from all other bytes.
#[inline]
#[target_feature(enable = "sse2")]
fn between(chunk: __m128i, first: u8, last: u8) -> __m128i {
    let moved = _mm_add_epi8(chunk, _mm_set1_epi8((0x7F - last).cast_signed()));
    _mm_cmpgt_epi8(moved, _mm_set1_epi8((0x7E - (last - first)).cast_signed()))
}

/// All ones in the letters of `chunk`.
#[inline]
#[target_feature(enable = "sse2")]
fn letters(chunk: __m128i) -> __m128i {
    between(_mm_or_si128(chunk, _mm_set1_epi8(0x20)), b'a', b'z')
}

/// All ones in the letters of `chunk` and in its bytes from `&` to `;`, which hold the digits, `-`, `.`, `/` and `:`.
/// All of them are in [`PATH`](crate::scan::class::PATH), and most text of a URN has no other byte.
#[inline]
#[target_feature(enable = "sse2")]
fn common(chunk: __m128i) -> __m128i {
    _mm_or_si128(letters(chunk), between(chunk, b'&', b';'))
}

/// All ones in the bytes of `chunk` that are in [`RARE`].
#[inline]
#[target_feature(enable = "sse2")]
fn rare(chunk: __m128i) -> __m128i {
    let mut found = _mm_setzero_si128();
    for byte in RARE {
        found = _mm_or_si128(found, _mm_cmpeq_epi8(chunk, _mm_set1_epi8(byte.cast_signed())));
    }
    found
}

/// The windows of a text of 8 to 64 bytes for the SSE2 compact scan, which start where [`windows`] says.
#[derive(Clone, Copy)]
pub(crate) struct Compared {
    /// The bytes of the windows.
    chunks: [__m128i; 4],
    /// Their [`common`] bytes.
    common: [__m128i; 4],
}

/// Reads the windows of `bytes`, a text of 8 to 64 bytes. All windows of a text below 16 bytes hold it with padding.
#[inline]
#[target_feature(enable = "sse2")]
pub(crate) fn compare(bytes: &[u8]) -> Compared {
    let chunks = if let Some([first, second, third, fourth]) = windows(bytes) {
        [load(first), load(second), load(third), load(fourth)]
    } else {
        [padding(bytes); 4]
    };
    let [first, second, third, fourth] = chunks;
    Compared {
        chunks,
        common: [common(first), common(second), common(third), common(fourth)],
    }
}

/// The masks of the first window of `text` that [`head_of`] gives.
#[inline]
#[target_feature(enable = "sse2")]
pub(crate) fn compared_head(text: Compared) -> (u64, u64) {
    let [chunk, ..] = text.chunks;
    let hyphens = _mm_cmpeq_epi8(chunk, _mm_set1_epi8(b'-'.cast_signed()));
    let nid = _mm_or_si128(_mm_or_si128(letters(chunk), between(chunk, b'0', b'9')), hyphens);
    ((mask(nid) ^ 0xFFFF) >> 4, mask(_mm_slli_epi16::<2>(chunk)) >> 4)
}

/// Whether all of `lanes` are all ones.
#[inline]
#[target_feature(enable = "sse2")]
fn full(lanes: [__m128i; 4]) -> bool {
    let [first, second, third, fourth] = lanes;
    mask(_mm_and_si128(_mm_and_si128(first, second), _mm_and_si128(third, fourth))) == 0xFFFF
}

/// All ones in the bytes of `chunks` that are in [`PATH`](crate::scan::class::PATH), of which `common` marks the
/// [`common`] ones.
#[inline]
#[target_feature(enable = "sse2")]
fn in_path(chunks: [__m128i; 4], common: [__m128i; 4]) -> [__m128i; 4] {
    let [first, second, third, fourth] = chunks;
    let mut found = [rare(first), rare(second), rare(third), rare(fourth)];
    for (found, common) in found.iter_mut().zip(common) {
        *found = _mm_or_si128(*found, common);
    }
    found
}

/// Whether every byte of `text` is in [`PATH`](crate::scan::class::PATH).
#[inline]
#[target_feature(enable = "sse2")]
pub(crate) fn compared_clear(text: Compared) -> bool {
    full(text.common) || full(in_path(text.chunks, text.common))
}

/// The place of the first byte of `block` outside [`PATH`](crate::scan::class::PATH).
#[inline]
#[target_feature(enable = "sse2")]
fn compared_outside(block: &[u8; 64]) -> Option<usize> {
    let [first, second, third, fourth] = quarters(block);
    let chunks = [load(first), load(second), load(third), load(fourth)];
    let [first, second, third, fourth] = chunks;
    let common = [common(first), common(second), common(third), common(fourth)];
    if full(common) {
        return None;
    }
    let found = in_path(chunks, common);
    if full(found) {
        return None;
    }
    let [first, second, third, fourth] = found;
    let first = mask(first) | (mask(second) << 16);
    let last = mask(third) | (mask(fourth) << 16);
    Some((first | (last << 32)).trailing_ones() as usize)
}

/// The place of the first byte of `bytes`, a text of more than 64 bytes, outside [`PATH`](crate::scan::class::PATH), or
/// the length where there is none. The last 64 bytes overlap those before them.
#[inline]
#[target_feature(enable = "sse2")]
pub(crate) fn compared_clean(bytes: &[u8]) -> usize {
    let (blocks, rest) = bytes.as_chunks::<64>();
    for (index, block) in blocks.iter().enumerate() {
        if let Some(place) = compared_outside(block) {
            return 64 * index + place;
        }
    }
    match bytes.last_chunk() {
        Some(block) if !rest.is_empty() => compared_outside(block).map_or(bytes.len(), |place| bytes.len() - 64 + place),
        _ => bytes.len(),
    }
}

/// The [`Marks`] of `text`, whose length is `len`.
#[inline]
#[target_feature(enable = "sse2")]
pub(crate) fn compared_marks(text: Compared, len: usize) -> Marks {
    let places = Places::new(len);
    let percent = equal(text.chunks, b'%', places);
    let (hex, lower) = if percent == 0 {
        (0, 0)
    } else {
        let [first, second, third, fourth] = text.chunks;
        let of = |chunk| (between(chunk, b'0', b'9'), between(chunk, b'A', b'F'), between(chunk, b'a', b'f'));
        let [first, second, third, fourth] = [of(first), of(second), of(third), of(fourth)];
        let hex = |(digit, upper, lower)| _mm_or_si128(_mm_or_si128(digit, upper), lower);
        (
            joined([hex(first), hex(second), hex(third), hex(fourth)], places),
            joined([first.2, second.2, third.2, fourth.2], places),
        )
    };
    let inside = joined(in_path(text.chunks, text.common), places);
    Marks {
        outside: !inside & (u64::MAX >> (64 - len)),
        percent,
        question: equal(text.chunks, b'?', places),
        hex,
        lower,
    }
}

/// The windows of a text of 8 to 64 bytes for the AVX2 compact scan, two in a register. They start where [`starts`]
/// says.
#[derive(Clone, Copy)]
pub(crate) struct Text256 {
    /// The bytes of the windows.
    chunks: [__m256i; 2],
    /// The lookups of the bytes in [`WHOLE`].
    found: [__m256i; 2],
}

/// Reads the windows of `bytes`, a text of 8 to 64 bytes. All windows of a text below 16 bytes hold it with padding.
#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn read256(bytes: &[u8]) -> Text256 {
    let chunks = if let Some([first, second, third, fourth]) = windows(bytes) {
        [pair(first, second), pair(third, fourth)]
    } else {
        [_mm256_broadcastsi128_si256(padding(bytes)); 2]
    };
    let tables = widen(tables(&WHOLE));
    let [first, last] = chunks;
    Text256 {
        chunks,
        found: [lookup256(first, tables), lookup256(last, tables)],
    }
}

/// [`head_of`] for the first window of `text`.
#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn head256(text: Text256) -> (u64, u64) {
    let ([chunk, _], [found, _]) = (text.chunks, text.found);
    head_of(_mm256_castsi256_si128(chunk), _mm256_castsi256_si128(found))
}

/// The mask of the bytes of `lanes` whose high bit is set, the first byte lowest.
#[inline]
#[target_feature(enable = "avx2")]
fn mask256(lanes: __m256i) -> u64 {
    u64::from(_mm256_movemask_epi8(lanes).cast_unsigned())
}

/// The mask of the bytes of `lanes` that are zero.
#[inline]
#[target_feature(enable = "avx2")]
fn zeros256(lanes: __m256i) -> u64 {
    mask256(_mm256_cmpeq_epi8(lanes, _mm256_setzero_si256()))
}

/// Whether every byte of `text` is in [`PATH`](crate::scan::class::PATH).
#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn clear256(text: Text256) -> bool {
    let [first, last] = text.found;
    zeros256(_mm256_min_epu8(first, last)) == 0
}

/// [`clean`] with 256-bit registers.
#[inline]
#[target_feature(enable = "avx2")]
pub(crate) fn clean256(bytes: &[u8]) -> usize {
    let tables = widen(tables(&WHOLE));
    let (blocks, rest) = bytes.as_chunks::<64>();
    for (index, block) in blocks.iter().enumerate() {
        if let Some(place) = outside256(block, tables) {
            return 64 * index + place;
        }
    }
    match bytes.last_chunk() {
        Some(block) if !rest.is_empty() => outside256(block, tables).map_or(bytes.len(), |place| bytes.len() - 64 + place),
        _ => bytes.len(),
    }
}

/// [`outside`] with 256-bit registers, and `tables` in both lanes.
#[inline]
#[target_feature(enable = "avx2")]
fn outside256(block: &[u8; 64], tables: (__m256i, __m256i)) -> Option<usize> {
    let [first, last] = halves(block);
    let [first, last] = [lookup256(first, tables), lookup256(last, tables)];
    if zeros256(_mm256_min_epu8(first, last)) == 0 {
        return None;
    }
    Some((zeros256(first) | (zeros256(last) << 32)).trailing_zeros() as usize)
}

/// The mask of the bytes of the windows `lanes` that equal `byte`.
#[inline]
#[target_feature(enable = "avx2")]
fn equal256(lanes: [__m256i; 2], byte: u8, places: Places) -> u64 {
    let [first, last] = lanes;
    let byte = _mm256_set1_epi8(byte.cast_signed());
    places.join(mask256(_mm256_cmpeq_epi8(first, byte)), mask256(_mm256_cmpeq_epi8(last, byte)))
}

/// The masks of the hex digits and of the lower-case hex digits, as [`digits_of`] finds them.
#[inline]
#[target_feature(enable = "avx2")]
fn digits_of256(lanes: [__m256i; 2], places: Places) -> (u64, u64) {
    let [first, last] = lanes;
    let zero = _mm256_setzero_si256();
    let hex = places.join(mask256(_mm256_cmpgt_epi8(first, zero)), mask256(_mm256_cmpgt_epi8(last, zero)));
    let lower = places.join(mask256(_mm256_slli_epi16::<5>(first)), mask256(_mm256_slli_epi16::<5>(last)));
    (hex, lower)
}

/// The [`Marks`] of `text`, whose length is `len`.
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub(crate) fn marks256(text: Text256, len: usize) -> Marks {
    let places = Places::new(len);
    let percent = equal256(text.chunks, b'%', places);
    let (hex, lower) = if percent == 0 {
        (0, 0)
    } else {
        let tables = widen(tables(&DIGITS));
        let [first, last] = text.chunks;
        digits_of256([lookup256(first, tables), lookup256(last, tables)], places)
    };
    Marks {
        outside: equal256(text.found, 0, places),
        percent,
        question: equal256(text.chunks, b'?', places),
        hex,
        lower,
    }
}
