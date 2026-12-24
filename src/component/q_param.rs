//! [`QPairs`], the `key=value` pairs of a q-component, and [`QParam`], a key or a value of one.
//!
//! RFC 8141 gives the pairs no grammar of their own. They are what stands between the `&` of a valid q-component, split
//! at the first `=`, so a piece needs no check: it may be empty and may start with any character of the q-component.

#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, string::String};
use core::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    iter::FusedIterator,
};

#[cfg(feature = "alloc")]
use pct::rfc8141;

use crate::component::{
    Decode,
    macros::{bytes, equality, text},
};

/// A key or a value of a q-component pair, from [`QComponent::pairs`](crate::component::QComponent::pairs). It may be
/// empty and holds no `&`, and a key holds no `=`.
///
/// ```
/// use urn_rs::component::QComponent;
///
/// let q = QComponent::parse("city=Novo%20mesto").unwrap();
/// let (key, value) = q.pairs().next().unwrap();
/// assert_eq!(key.as_str(), "city");
/// # #[cfg(feature = "alloc")]
/// assert_eq!(value.unwrap().decode().into_utf8().unwrap(), "Novo mesto");
/// ```
#[derive(Clone, Copy)]
pub struct QParam<'a> {
    /// The key or value as written.
    text: &'a str,
}

text!(QParam);
bytes!(QParam);

impl<'a> QParam<'a> {
    /// The bytes the key or value stands for, with every `%XX` decoded. A `+` stays a `+`.
    ///
    /// ```
    /// use urn_rs::component::QComponent;
    ///
    /// let q = QComponent::parse("a%26b").unwrap();
    /// let (key, _) = q.pairs().next().unwrap();
    /// assert_eq!(key.decode().collect::<Vec<u8>>(), b"a&b");
    /// ```
    #[must_use]
    pub fn decode(&self) -> Decode<'a> {
        Decode::new(self.text)
    }

    /// Percent-encodes `text` as a key or a value. It escapes what a q-component may not hold, and `&`, `=` and `+` too,
    /// since `&` and `=` delimit the pairs and a reader may take `+` for a space. A `%` becomes `%25`.
    ///
    /// It borrows `text` when nothing needs encoding.
    ///
    /// ```
    /// use urn_rs::component::{QComponent, QParam};
    ///
    /// let text = format!("q={}", QParam::encode("a&b=c+d"));
    /// assert_eq!(text, "q=a%26b%3Dc%2Bd");
    /// assert_eq!(QComponent::parse(&text).unwrap().pairs().count(), 1);
    /// ```
    #[cfg(feature = "alloc")]
    #[must_use]
    pub fn encode(text: &str) -> Cow<'_, str> {
        rfc8141::encode_q_param(text).into_cow()
    }
}

/// The pairs of a q-component, from [`QComponent::pairs`](crate::component::QComponent::pairs).
#[derive(Clone, Debug)]
pub struct QPairs<'a> {
    /// The pairs not yet taken, from either end.
    rest: &'a str,
}

impl<'a> QPairs<'a> {
    /// The pairs of the q-component text `text`.
    pub(crate) const fn new(text: &'a str) -> QPairs<'a> {
        QPairs { rest: text }
    }
}

/// The pair `piece`, split at its first `=`.
fn pair(piece: &str) -> (QParam<'_>, Option<QParam<'_>>) {
    match piece.split_once('=') {
        Some((key, value)) => (QParam { text: key }, Some(QParam { text: value })),
        None => (QParam { text: piece }, None),
    }
}

impl<'a> Iterator for QPairs<'a> {
    type Item = (QParam<'a>, Option<QParam<'a>>);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.rest.is_empty() {
                return None;
            }
            let (piece, rest) = self.rest.split_once('&').unwrap_or((self.rest, ""));
            self.rest = rest;
            if !piece.is_empty() {
                return Some(pair(piece));
            }
        }
    }
}

impl DoubleEndedIterator for QPairs<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        loop {
            if self.rest.is_empty() {
                return None;
            }
            let (rest, piece) = self.rest.rsplit_once('&').unwrap_or(("", self.rest));
            self.rest = rest;
            if !piece.is_empty() {
                return Some(pair(piece));
            }
        }
    }
}

impl FusedIterator for QPairs<'_> {}
