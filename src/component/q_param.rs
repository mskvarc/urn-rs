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
    mem,
};

#[cfg(feature = "alloc")]
use pct::rfc8141;

use crate::{
    component::{
        Decode,
        macros::{bytes, equality, text},
    },
    scan::runtime::marks,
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

    /// Percent-encodes `text` as a key or a value. It escapes what a q-component may not hold, and `&`, `=` and `+`
    /// too, since `&` and `=` delimit the pairs and a reader may take `+` for a space. A `%` becomes `%25`.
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
#[derive(Clone)]
pub struct QPairs<'a> {
    /// The text of the q-component.
    text: &'a str,
    /// Where the first pair not yet taken starts, or a place past `end` when none is left.
    start: usize,
    /// Where the last pair not yet taken ends.
    end: usize,
    /// The place that the lowest bit of the two masks stands for. The masks tell of 64 bytes from there.
    base: usize,
    /// Where pairs that are not yet taken end: at a `&`, or at the end of the text. Zero when the next pair needs new
    /// masks.
    ends: u64,
    /// The `=` of the pairs that are not yet taken.
    separators: u64,
}

impl<'a> QPairs<'a> {
    /// The pairs of the q-component text `text`.
    pub(crate) const fn new(text: &'a str) -> QPairs<'a> {
        QPairs {
            text,
            start: 0,
            end: text.len(),
            base: 0,
            ends: 0,
            separators: 0,
        }
    }

    /// The pairs not yet taken, as one text.
    fn rest(&self) -> &'a str {
        self.text.get(self.start..self.end).unwrap_or_default()
    }

    /// Makes the masks from the first pair on, and gives the place where it ends and that of its first `=` where they
    /// do not hold its end.
    fn look(&mut self) -> Option<(usize, Option<usize>)> {
        let rest = self.rest().as_bytes();
        self.base = self.start;
        (self.ends, self.separators) = marks(rest, b'&', b'=');
        if rest.len() < 64 {
            self.ends |= 1 << rest.len();
        }
        (self.ends == 0).then(|| self.beyond())
    }

    /// Where the first pair ends, and where its first `=` is, when the masks from its start hold no end.
    #[cold]
    fn beyond(&self) -> (usize, Option<usize>) {
        let from = self.start + 64;
        let place = |to: usize, character: char| Some(from + self.text.get(from..to)?.find(character)?);
        let end = place(self.end, '&').unwrap_or(self.end);
        let separator = lowest(self.separators).map(|at| self.start + at);
        (end, separator.or_else(|| place(end, '=')))
    }

    /// The text from `start` to `end` as a pair, whose first `=` is at `separator`.
    #[inline]
    fn pair(&self, start: usize, end: usize, separator: Option<usize>) -> (QParam<'a>, Option<QParam<'a>>) {
        let param = |start: usize, end: usize| QParam {
            text: self.text.get(start..end).unwrap_or_default(),
        };
        match separator {
            Some(at) => (param(start, at), Some(param(at + 1, end))),
            None => (param(start, end), None),
        }
    }
}

/// The place of the lowest bit of `mask`, if it has one.
#[inline]
fn lowest(mask: u64) -> Option<usize> {
    (mask != 0).then(|| mask.trailing_zeros() as usize)
}

// The masks follow from the text, so the output is the text of the pairs not yet taken alone.
impl fmt::Debug for QPairs<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QPairs").field("rest", &self.rest()).finish()
    }
}

impl<'a> Iterator for QPairs<'a> {
    type Item = (QParam<'a>, Option<QParam<'a>>);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        while self.start <= self.end {
            let long = if self.ends == 0 { self.look() } else { None };
            let (end, separator) = long.unwrap_or_else(|| {
                let at = self.ends.trailing_zeros();
                let separator = lowest(self.separators).map(|at| self.base + at);
                let end = self.base + at as usize;
                self.ends &= self.ends - 1;
                // The bits above that of the end, which may be the highest one.
                self.separators &= !1 << at;
                (end, separator.filter(|&separator| separator < end))
            });
            let start = self.start;
            self.start = end + 1;
            if start < end {
                return Some(self.pair(start, end, separator));
            }
        }
        None
    }
}

impl DoubleEndedIterator for QPairs<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        while self.start <= self.end {
            let end = self.end;
            let start = if let Some(at) = self.rest().rfind('&') {
                // The masks stay right, because the pair before this one ends at the `&`.
                self.end = self.start + at;
                self.end + 1
            } else {
                mem::replace(&mut self.start, end + 1)
            };
            if start < end {
                let piece = self.text.get(start..end).unwrap_or_default();
                return Some(self.pair(start, end, piece.find('=').map(|at| start + at)));
            }
        }
        None
    }
}

impl FusedIterator for QPairs<'_> {}
