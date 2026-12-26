//! The RFC 8141 normal form and equivalence of a [`Urn`].
//!
//! RFC 8141 section 3.1 lets only `urn`, the NID and the hex digits of `%XX` differ in case between equivalent URNs.
//! Percent-encoded characters are not decoded, and the r-, q- and f-components are ignored. These methods follow that
//! section and no rule of a namespace, which `Urn::normalized_for_namespace` applies. The normal form takes its hex case
//! from the `rfc8141` module of pct. Equivalence writes no normal form: it compares the two texts as they are,
//! [`WINDOW`] bytes at a time.

#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, string::String};
use core::ops::Deref;

#[cfg(feature = "alloc")]
use pct::rfc8141;

use crate::{Urn, layout::Flags};

impl<S: Deref<Target = str>> Urn<S> {
    /// Whether the text is already in RFC 8141 normal form: `urn` and the NID in lower case, and the hex digits of every
    /// escape in upper case. The scan recorded it, so this reads one flag.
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
        let owned = Urn {
            text: String::from(self.as_str()),
            layout: self.layout,
        };
        owned.into_normalized().into_storage()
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
        if a.flags().has(Flags::ASSIGNED_NAME_NORMAL) && b.flags().has(Flags::ASSIGNED_NAME_NORMAL) {
            return left == right;
        }
        // Where the NIDs differ in length, the `:` after the shorter one makes these heads differ.
        let head = a.nss().start;
        let ((left_head, left_nss), (right_head, right_nss)) = (left.split_at(head), right.split_at(head));
        if !left_head.eq_ignore_ascii_case(right_head) {
            return false;
        }
        if a.flags().has(Flags::NSS) && b.flags().has(Flags::NSS) {
            return left_nss == right_nss;
        }
        equal_escapes(left_nss.as_bytes(), right_nss.as_bytes())
    }
}

/// How many bytes [`equal_escapes`] compares at once. Two arrays of this length compare as one or two wide loads.
const WINDOW: usize = 16;

/// Whether the byte at `at` of `text`, an NSS, is a hex digit of an escape: one of the two bytes after a `%`. The
/// scanner checked every escape, so each `%` starts one.
fn is_escape_digit(text: &[u8], at: usize) -> bool {
    let percent_before = |back: usize| at.checked_sub(back).and_then(|index| text.get(index)) == Some(&b'%');
    percent_before(1) || percent_before(2)
}

/// Whether two NSSs of equal length are equal but for the case of the hex digits of their escapes, so that their
/// normal forms are equal.
///
/// Equal windows need no look at their bytes. In a window that differs, a byte may differ only by the case bit, and
/// only where it is a hex digit of an escape. Two hex digits that differ by that bit are one letter in both cases. The
/// bytes before a difference are equal or differ in hex case, so a `%` before it in `left` stands in `right` too, and
/// the test of `left` alone holds for both.
fn equal_escapes(left: &[u8], right: &[u8]) -> bool {
    debug_assert_eq!(left.len(), right.len(), "the caller compares assigned names of one length");
    // Whether `a` and `b`, the bytes of the two NSSs from `start`, are equal but for that case.
    let same = |start: usize, a: &[u8], b: &[u8]| {
        let mut pairs = a.iter().zip(b).enumerate();
        pairs.all(|(offset, (a, b))| a == b || (a ^ b == 0x20 && is_escape_digit(left, start + offset)))
    };
    let (left_windows, left_rest) = left.as_chunks::<WINDOW>();
    let (right_windows, right_rest) = right.as_chunks::<WINDOW>();
    for (index, (a, b)) in left_windows.iter().zip(right_windows).enumerate() {
        if a != b && !same(WINDOW * index, a, b) {
            return false;
        }
    }
    same(WINDOW * left_windows.len(), left_rest, right_rest)
}

#[cfg(feature = "alloc")]
impl Urn<String> {
    /// The RFC 8141 normal form, made in place with no copy, because every change keeps the length. It lowercases
    /// `urn` and the NID, and uppercases the two hex digits after every `%`.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let urn: Urn = "URN:NGSI-LD:Building:a%2f".parse().unwrap();
    /// assert_eq!(urn.into_normalized(), "urn:ngsi-ld:Building:a%2F");
    /// ```
    #[must_use]
    pub fn into_normalized(mut self) -> Urn<String> {
        let flags = self.layout.flags();
        if flags.has(Flags::NORMAL) {
            return self;
        }
        let (scheme_and_nid, rest) = self.text.split_at_mut(self.layout.nss().start);
        scheme_and_nid.make_ascii_lowercase();
        if !flags.has(Flags::NSS.with(Flags::R).with(Flags::Q).with(Flags::F)) {
            rfc8141::uppercase_escapes(rest);
        }
        self.layout = self.layout.with_flags(Flags::NORMAL);
        self
    }
}

#[cfg(test)]
mod tests;
