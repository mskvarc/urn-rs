//! The tables of the nibble lookups, built at compile time: a pair for each [`Class`], for the NID and for the digits.
#![expect(
    clippy::indexing_slicing,
    reason = "each table is a constant, so the compiler checks every index when it builds it"
)]

use crate::scan::class::{CLASS, Class, NID, PATH, QUERY};

/// The two 16-byte tables of a nibble lookup. A byte `b` looks up `low[b & 15] & high[b >> 4]`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Nibbles {
    /// The bits of each low nibble.
    pub(crate) low: [u8; 16],
    /// The bits of each high nibble, zero from `0x8` up.
    pub(crate) high: [u8; 16],
}

/// Builds the nibble tables of `class` from [`CLASS`]: a byte is in the class when its lookup is not zero. Each high
/// nibble below 8 has a pattern, the low nibbles whose byte is in the class, and each distinct pattern takes one bit.
/// Eight high nibbles give at most eight patterns, so the tables are exact for every class.
const fn nibbles(class: u8) -> Nibbles {
    let mut tables = Nibbles { low: [0; 16], high: [0; 16] };
    let mut patterns = [0u16; 8];
    let mut count = 0;
    let mut high = 0;
    while high < 8 {
        let mut pattern = 0u16;
        let mut low = 0;
        while low < 16 {
            if CLASS[high * 16 + low] & class != 0 {
                pattern |= 1 << low;
            }
            low += 1;
        }
        if pattern != 0 {
            let mut slot = 0;
            while slot < count && patterns[slot] != pattern {
                slot += 1;
            }
            if slot == count {
                patterns[slot] = pattern;
                count += 1;
            }
            tables.high[high] = 1 << slot;
            let mut low = 0;
            while low < 16 {
                if pattern & (1 << low) != 0 {
                    tables.low[low] |= 1 << slot;
                }
                low += 1;
            }
        }
        high += 1;
    }
    tables
}

/// The nibble tables of the classes, in the order of [`Class`]. They stand in one array, because LLVM chooses between
/// two separate tables half by half in general registers on `x86_64`.
static CLASS_NIBBLES: [Nibbles; 2] = [nibbles(PATH), nibbles(QUERY)];

impl Class {
    /// The nibble tables of the class.
    #[inline]
    pub(crate) const fn nibbles(self) -> &'static Nibbles {
        &CLASS_NIBBLES[self as usize]
    }
}

/// The bit of the NID lookup for `A` to `O`, row 4 with low nibbles 1 to 15.
const ROW_4: u8 = 1;

/// The bit of the NID lookup for `P` to `Z`, row 5 with low nibbles 0 to 10.
const ROW_5: u8 = 1 << 1;

/// The bit of the NID lookup for `a` to `o`, row 6 with low nibbles 1 to 15.
const ROW_6: u8 = 1 << 2;

/// The bit of the NID lookup for `p` to `z`, row 7 with low nibbles 0 to 10.
const ROW_7: u8 = 1 << 3;

/// The bit of the NID lookup for `0` to `9`, row 3 with low nibbles 0 to 9.
const ROW_3: u8 = 1 << 4;

/// The bit of the NID lookup for `-`, row 2 with low nibble 13.
const ROW_2: u8 = 1 << 5;

/// The bits of the NID lookup for the upper-case letters.
pub(crate) const UPPER: u8 = ROW_4 | ROW_5;

/// The nibble tables of the NID lookup: not zero for a byte of [`NID`], with a bit of [`UPPER`] for an upper-case letter.
/// Each row of the class has its own bit, so the case comes from the same lookup.
pub(crate) const NID_CASE: Nibbles = nid_case();

/// Builds [`NID_CASE`].
const fn nid_case() -> Nibbles {
    let mut tables = Nibbles { low: [0; 16], high: [0; 16] };
    let mut low = 0;
    while low < 16 {
        if low >= 1 {
            tables.low[low] |= ROW_4 | ROW_6;
        }
        if low <= 10 {
            tables.low[low] |= ROW_5 | ROW_7;
        }
        if low <= 9 {
            tables.low[low] |= ROW_3;
        }
        if low == 13 {
            tables.low[low] |= ROW_2;
        }
        low += 1;
    }
    tables.high[2] = ROW_2;
    tables.high[3] = ROW_3;
    tables.high[4] = ROW_4;
    tables.high[5] = ROW_5;
    tables.high[6] = ROW_6;
    tables.high[7] = ROW_7;
    tables
}

/// The bit of the whole lookup for the letters of rows 4 and 6, low nibbles 1 to 15: `A` to `O` and `a` to `o`.
const FIRST_LETTERS: u8 = 1;

/// The bit of the whole lookup for the letters of rows 5 and 7, low nibbles 0 to 10: `P` to `Z` and `p` to `z`.
const LAST_LETTERS: u8 = 1 << 1;

/// The bit of the whole lookup for `0` to `9`, row 3 with low nibbles 0 to 9.
const DECIMALS: u8 = 1 << 2;

/// The bit of the whole lookup for `-`, row 2 with low nibble 13.
const HYPHEN: u8 = 1 << 3;

/// The bits of the whole lookup for the bytes of [`NID`].
pub(crate) const IN_NID: u8 = FIRST_LETTERS | LAST_LETTERS | DECIMALS | HYPHEN;

/// The nibble tables of the whole lookup: not zero for a byte of [`PATH`], with a bit of [`IN_NID`] for a byte of
/// [`NID`]. So one lookup finds the end of the NID and the bytes that end the NSS.
///
/// The classes of the two rows of letters are equal, so four bits hold the NID, and four are left for the bytes that
/// only `PATH` holds. `@` and `_` share one: row 4 holds every low nibble, and row 5 holds 0 and 15.
pub(crate) const WHOLE: Nibbles = whole();

/// Builds [`WHOLE`].
const fn whole() -> Nibbles {
    let mut tables = Nibbles { low: [0; 16], high: [0; 16] };
    let rows = [
        (2, 1 << 4, HYPHEN),
        (3, 1 << 5, DECIMALS),
        (4, 1 << 6, FIRST_LETTERS),
        (5, 1 << 6, LAST_LETTERS),
        (6, 0, FIRST_LETTERS),
        (7, 1 << 7, LAST_LETTERS),
    ];
    let mut k = 0;
    while k < rows.len() {
        let (row, path_alone, nid) = rows[k];
        tables.high[row] = path_alone | nid;
        let mut low = 0;
        while low < 16 {
            let class = CLASS[row * 16 + low];
            if class & NID != 0 {
                tables.low[low] |= nid;
            } else if class & PATH != 0 {
                tables.low[low] |= path_alone;
            }
            low += 1;
        }
        k += 1;
    }
    tables
}

/// The bit of the digit lookup for `0` to `9`.
const DIGIT: u8 = 1;

/// The bit of the digit lookup for `A` to `F` and `a` to `f`.
const LETTER: u8 = 1 << 1;

/// The bit of the digit lookup for `a` to `f`.
pub(crate) const LOWER_DIGIT: u8 = 1 << 2;

/// The bits of the digit lookup for every hex digit.
pub(crate) const HEX_DIGIT: u8 = DIGIT | LETTER;

/// The nibble tables of the digit lookup: [`HEX_DIGIT`] for a hex digit and [`LOWER_DIGIT`] for a lower-case one. The
/// digits are row 3 with low nibbles 0 to 9, and the letters rows 4 and 6 with low nibbles 1 to 6. No other byte has a
/// bit.
pub(crate) const DIGITS: Nibbles = digits();

/// Builds [`DIGITS`].
const fn digits() -> Nibbles {
    let mut tables = Nibbles { low: [0; 16], high: [0; 16] };
    let mut low = 0;
    while low < 16 {
        if low <= 9 {
            tables.low[low] |= DIGIT;
        }
        if 1 <= low && low <= 6 {
            tables.low[low] |= LETTER | LOWER_DIGIT;
        }
        low += 1;
    }
    tables.high[3] = DIGIT;
    tables.high[4] = LETTER;
    tables.high[6] = LETTER | LOWER_DIGIT;
    tables
}

/// The hex digits by their distance from `0`, for a lookup in 64 bytes: 1 for a digit and an upper-case letter, and 0x81
/// for a lower-case letter. Every other byte is zero, and so is one whose distance is 64 or more.
#[cfg(target_arch = "aarch64")]
pub(crate) const FROM_ZERO: [u8; 64] = from_zero();

/// Builds [`FROM_ZERO`].
#[cfg(target_arch = "aarch64")]
const fn from_zero() -> [u8; 64] {
    let mut table = [0; 64];
    let mut at: u8 = 0;
    while at < 64 {
        let byte = b'0' + at;
        if byte.is_ascii_hexdigit() {
            table[at as usize] = if byte.is_ascii_lowercase() { 0x81 } else { 1 };
        }
        at += 1;
    }
    table
}
