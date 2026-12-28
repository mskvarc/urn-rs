//! The RFC 8141 normal form and equivalence of a [`Urn`].
//!
//! RFC 8141 section 3.1 lets only `urn`, the NID and the hex digits of `%XX` differ in case between equivalent URNs.
//! Percent-encoded characters are not decoded, and the r-, q- and f-components are ignored. These methods follow that
//! section and no rule of a namespace, which `Urn::normalized_for_namespace` applies. The hex case of the normal form
//! comes from `normalize` in `words` for a text of up to 128 bytes, and from the `rfc8141` module of pct for a longer
//! one. Equivalence writes no normal form: it compares the two texts as they are, 16 bytes at a time.

#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, string::String};
use core::ops::Deref;

#[cfg(feature = "alloc")]
use pct::rfc8141;

use crate::{
    Urn,
    layout::Flags,
    words::{CASE, before, equal, word},
};
#[cfg(feature = "alloc")]
use crate::{layout::Layout, words::normalize};

impl<S: Deref<Target = str>> Urn<S> {
    /// Whether the text is already in RFC 8141 normal form: `urn` and the NID in lower case, and the hex digits of
    /// every escape in upper case. The scan recorded it, so this reads one flag.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// assert!(Urn::parse("urn:ex:A%2F").unwrap().is_normalized());
    /// assert!(!Urn::parse("urn:ex:a?=%2f").unwrap().is_normalized());
    /// ```
    #[must_use]
    pub const fn is_normalized(&self) -> bool {
        self.layout.flags().has(Flags::NORMAL)
    }

    /// The RFC 8141 normal form: `urn` and the NID in lower case, and the hex digits of every `%XX` in every component
    /// in upper case, after RFC 8141 section 3.1 and RFC 3986 section 6.2.2.1. Nothing else changes, and no escape is
    /// decoded. It borrows the text when it is already normal, and copies it once otherwise.
    ///
    /// ```
    /// use std::borrow::Cow;
    /// use urn_rs::Urn;
    ///
    /// assert_eq!(
    ///     Urn::parse("URN:EXAMPLE:a%7e?+%2a").unwrap().normalized(),
    ///     "urn:example:a%7E?+%2A"
    /// );
    /// assert!(matches!(
    ///     Urn::parse("urn:ex:a").unwrap().normalized().into_inner(),
    ///     Cow::Borrowed(_)
    /// ));
    /// ```
    #[cfg(feature = "alloc")]
    #[must_use]
    pub fn normalized(&self) -> Urn<Cow<'_, str>> {
        if self.is_normalized() {
            return Urn {
                text: Cow::Borrowed(self.as_str()),
                layout: self.layout,
            };
        }
        Urn::respell(String::from(self.as_str()), self.layout, self.layout.nss().start).into_storage()
    }

    /// Whether this URN and `other` are equivalent under RFC 8141 section 3.1: `urn` and the NID compare without
    /// regard to ASCII case, the NSS compares byte for byte except the case of the hex digits of `%XX`, and the r-, q-
    /// and f-components are ignored. It never allocates.
    ///
    /// `a.equivalent(&b)` holds exactly when `a.assigned_name().normalized() == b.assigned_name().normalized()`.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let a = Urn::parse("urn:example:a%2c?+r").unwrap();
    /// assert!(a.equivalent(&Urn::parse("URN:EXAMPLE:a%2C#f").unwrap()));
    /// assert!(!a.equivalent(&Urn::parse("urn:example:a,").unwrap()));
    /// ```
    #[must_use]
    pub fn equivalent<S2: Deref<Target = str>>(&self, other: &Urn<S2>) -> bool {
        let (a, b) = (&self.layout, &other.layout);
        let len = a.assigned_name_len();
        // Normalisation keeps the length, so assigned names of different lengths differ.
        if len != b.assigned_name_len() {
            return false;
        }
        let (left, right) = (self.as_str().split_at(len).0, other.as_str().split_at(len).0);
        // Two normal forms are equivalent only where they are equal.
        let name = Flags::SCHEME.with(Flags::NID).with(Flags::NSS);
        if a.flags().has(name) && b.flags().has(name) {
            return left == right;
        }
        let respelled = !a.flags().has(Flags::NSS) || !b.flags().has(Flags::NSS);
        equal_forms(left.as_bytes(), right.as_bytes(), a.nss().start, respelled)
    }
}

/// Whether two assigned names of equal length have equal normal forms. The NSS of `left` starts at `nss`, and
/// `respelled` says whether one of the two NSSs has an escape in lower case. It is out of line, so that the compare of
/// two normal forms is not a part of a larger function.
#[inline(never)]
fn equal_forms(left: &[u8], right: &[u8], nss: usize, respelled: bool) -> bool {
    if respelled {
        return equal_names(left, right, nss);
    }
    // Without such an escape the NSSs are equivalent only where they are equal.
    let last = left.len().saturating_sub(8);
    left.get(nss..) == right.get(nss..) && (0..nss).step_by(8).all(|at| equal_words(left, right, at.min(last), nss))
}

/// Whether two assigned names of equal length are equal but for the case of `urn`, the NID and the hex digits of their
/// escapes, so that their normal forms are equal. The NSS of `left` starts at `nss`.
///
/// Equal windows need no look at their bytes. [`equal_words`] judges the words of a window that differs.
fn equal_names(left: &[u8], right: &[u8], nss: usize) -> bool {
    debug_assert_eq!(left.len(), right.len(), "the caller compares assigned names of one length");
    let same = |at: usize| equal_words(left, right, at, nss);
    let (left_windows, left_rest) = left.as_chunks::<16>();
    let (right_windows, _) = right.as_chunks::<16>();
    for (index, (a, b)) in left_windows.iter().zip(right_windows).enumerate() {
        if a != b && !(same(16 * index) && same(16 * index + 8)) {
            return false;
        }
    }
    // The shortest assigned name has 8 bytes, so the last words may start before the rest but not before the text.
    let len = left.len();
    left_rest.is_empty() || (left_rest.len() <= 8 || same(len - left_rest.len())) && same(len - 8)
}

/// Whether the words of two assigned names at `at` are equal but for the case that equivalence ignores. The NSS of
/// `left` starts at `nss`. Where that of `right` starts at another place, a `:` stands against another character.
///
/// Two characters of a URN that differ by the case bit alone are one letter in both cases. In the NSS that letter must
/// be one of the two characters after a `%`, which starts an escape, because the scanner checked every one. The other
/// name has its `%` at the same places, since no other character of a URN differs from a `%` by the case bit.
#[inline]
fn equal_words(left: &[u8], right: &[u8], at: usize, nss: usize) -> bool {
    let difference = word(left, at) ^ word(right, at);
    if difference == 0 {
        return true;
    }
    // The high bit of each byte of the word that has a `%` the given number of bytes before it. The first word of a
    // name holds no digit of an escape, and there is none before it.
    let after_percent = |back: usize| at.checked_sub(back).map_or(0, |at| equal(word(left, at), b'%'));
    let ignored = after_percent(1) | after_percent(2) | before(nss, at);
    difference & !CASE == 0 && (difference << 2) & !ignored == 0
}

#[cfg(feature = "alloc")]
impl Urn<String> {
    /// The RFC 8141 normal form, made in place with no copy, because every change keeps the length. It lowercases
    /// `urn` and the NID, and uppercases the two hex digits after every `%`.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let urn: Urn = "URN:EXAMPLE:report:a%2f".parse().unwrap();
    /// assert_eq!(urn.into_normalized(), "urn:example:report:a%2F");
    /// ```
    #[must_use]
    pub fn into_normalized(self) -> Urn<String> {
        if self.is_normalized() {
            return self;
        }
        let lower_end = self.layout.nss().start;
        Urn::respell(self.text, self.layout, lower_end)
    }

    /// The normal form of the URN whose text is `text` and whose layout is `layout`. The bytes before `lower_end`, the
    /// start of the NSS or a place after it, get lower case, and the digits of the escapes upper case.
    pub(super) fn respell(mut text: String, layout: Layout, lower_end: usize) -> Urn<String> {
        /// Up to this length, 8 bytes at a time cost less than a search for each `%`.
        const SHORT: usize = 128;

        if layout.flags().has(Flags::COMPONENTS) {
            text.split_at_mut(lower_end).0.make_ascii_lowercase();
        } else if text.len() <= SHORT {
            let mut bytes = text.into_bytes();
            normalize(&mut bytes, lower_end);
            // Only the case of ASCII letters changed, so the bytes are still UTF-8.
            text = String::from_utf8(bytes).unwrap_or_default();
        } else {
            let (lower, rest) = text.split_at_mut(lower_end);
            lower.make_ascii_lowercase();
            rfc8141::uppercase_escapes(rest);
        }
        Urn {
            text,
            layout: layout.with_flags(Flags::NORMAL),
        }
    }
}

#[cfg(test)]
mod tests;
