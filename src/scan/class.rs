//! The classes of bytes that the kernels skip, as one table and as ranges, with the characters of the components from
//! pct.
#![expect(clippy::indexing_slicing, reason = "each index is a byte into a table of 256, or is computed at compile time")]

use pct::rfc8141;

/// One bit per class of byte, for each of the 256 byte values.
pub(crate) const CLASS: [u8; 256] = class_table();

/// `ALPHA / DIGIT / "-"`, the bytes of a NID (RFC 8141 section 2).
pub(crate) const NID: u8 = 1;

/// `pchar` without `%`, plus `/`, as in the path of a URI (RFC 3986 section 3.3): the bytes that the NSS and the
/// r-component hold unescaped (RFC 8141 section 2).
pub(crate) const PATH: u8 = 1 << 1;

/// [`PATH`] plus `?`, as in the query and the fragment of a URI (RFC 3986 sections 3.4 and 3.5): the bytes that the q-
/// and f-components hold unescaped.
pub(crate) const QUERY: u8 = 1 << 2;

/// `HEXDIG`, the digits of an escape.
pub(crate) const HEX: u8 = 1 << 3;

/// A class of bytes that a kernel skips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    /// The bytes of [`PATH`].
    Path,
    /// The bytes of [`QUERY`].
    Query,
}

impl Class {
    /// The bit of the class in [`CLASS`].
    #[inline]
    pub(crate) const fn bit(self) -> u8 {
        match self {
            Class::Path => PATH,
            Class::Query => QUERY,
        }
    }

    /// The ranges of ASCII bytes outside the class, as `(first, last)`.
    #[inline]
    pub(crate) const fn complement(self) -> &'static [(u8, u8)] {
        match self {
            Class::Path => PATH_COMPLEMENT,
            Class::Query => QUERY_COMPLEMENT,
        }
    }
}

/// Whether `byte` is in the class with bit `class`.
#[inline]
pub(crate) const fn is(byte: u8, class: u8) -> bool {
    CLASS[byte as usize] & class != 0
}

/// Builds [`CLASS`], with the characters of the components from pct.
const fn class_table() -> [u8; 256] {
    let mut table = [0u8; 256];
    let mut c: u8 = 0;
    while c < 128 {
        let mut bits = 0;
        if c.is_ascii_alphanumeric() || c == b'-' {
            bits |= NID;
        }
        if rfc8141::NSS.contains(c) {
            bits |= PATH;
        }
        if rfc8141::Q_COMPONENT.contains(c) {
            bits |= QUERY;
        }
        if c.is_ascii_hexdigit() {
            bits |= HEX;
        }
        table[c as usize] = bits;
        c += 1;
    }
    table
}

/// Up to 16 inclusive ranges of ASCII bytes.
struct Ranges {
    /// The ranges, as `(first, last)`.
    list: [(u8, u8); 16],
    /// How many entries of `list` hold ranges.
    len: usize,
}

impl Ranges {
    /// The ranges, as `(first, last)`.
    const fn as_slice(&self) -> &[(u8, u8)] {
        self.list.split_at(self.len).0
    }
}

/// The ASCII bytes outside [`PATH`].
const PATH_COMPLEMENT: &[(u8, u8)] = {
    const RANGES: Ranges = complement(PATH);
    RANGES.as_slice()
};

/// The ASCII bytes outside [`QUERY`].
const QUERY_COMPLEMENT: &[(u8, u8)] = {
    const RANGES: Ranges = complement(QUERY);
    RANGES.as_slice()
};

/// The ranges of ASCII bytes whose class bits miss `class`.
const fn complement(class: u8) -> Ranges {
    let mut ranges = Ranges { list: [(0, 0); 16], len: 0 };
    let mut byte: u8 = 0;
    while byte < 128 {
        if !is(byte, class) {
            let first = byte;
            while byte + 1 < 128 && !is(byte + 1, class) {
                byte += 1;
            }
            ranges.list[ranges.len] = (first, byte);
            ranges.len += 1;
        }
        byte += 1;
    }
    ranges
}

#[cfg(test)]
mod tests;
