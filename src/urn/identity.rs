//! The identity of a [`Urn`]: equality, order and hash of its text, its formatting, and its conversions.
//!
//! `==`, `Hash` and `Ord` compare `as_str()` as a string, so `Borrow<str>` holds and a `Urn` is found in a map by a
//! `&str`. `==` takes a string on either side: a `str`, a `&str`, and with `alloc` a `String` or a `Cow<str>`. RFC 8141
//! equivalence is [`Urn::equivalent`], a method of its own.

#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, string::String};
use core::{
    borrow::Borrow,
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    ops::Deref,
};

use crate::{Urn, component::macros::equality};

// Equality crosses storages, which a derive cannot express.
impl<S: Deref<Target = str>, S2: Deref<Target = str>> PartialEq<Urn<S2>> for Urn<S> {
    fn eq(&self, other: &Urn<S2>) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<S: Deref<Target = str>> Eq for Urn<S> {}

equality!([S: Deref<Target = str>] Urn<S>, str::eq);

// Order crosses storages and follows the bytes of the text, which a derive over the layout would not.
impl<S: Deref<Target = str>, S2: Deref<Target = str>> PartialOrd<Urn<S2>> for Urn<S> {
    fn partial_cmp(&self, other: &Urn<S2>) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_str()))
    }
}

impl<S: Deref<Target = str>> Ord for Urn<S> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

// `Borrow<str>` needs the hash to equal the hash of the `str`.
impl<S: Deref<Target = str>> Hash for Urn<S> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl<S: Deref<Target = str>> Borrow<str> for Urn<S> {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl<S: Deref<Target = str>> AsRef<str> for Urn<S> {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl<S: Deref<Target = str>> fmt::Display for Urn<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

// The layout is an implementation detail, so the output is the text alone.
impl<S: Deref<Target = str>> fmt::Debug for Urn<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

/// Copies the text, with no second scan.
#[cfg(feature = "alloc")]
impl<'a> From<Urn<&'a str>> for Urn<String> {
    fn from(urn: Urn<&'a str>) -> Urn<String> {
        urn.into_owned()
    }
}

/// Borrows the text, so a function can take `impl Into<Urn<&'a str>>` and accept every storage.
impl<'a, S: Deref<Target = str>> From<&'a Urn<S>> for Urn<&'a str> {
    fn from(urn: &'a Urn<S>) -> Urn<&'a str> {
        urn.as_borrowed()
    }
}

#[cfg(feature = "alloc")]
impl<S: Deref<Target = str> + Into<String>> From<Urn<S>> for String {
    fn from(urn: Urn<S>) -> String {
        urn.into_inner().into()
    }
}

#[cfg(test)]
mod tests;
