//! [`Nid`], the namespace identifier, which compares without regard to ASCII case.

#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, string::String};
use core::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
};

use crate::{
    component::macros::{equality, text},
    error::SyntaxError,
    scan,
};

/// A namespace identifier, such as `isbn` in `urn:isbn:0451450523`. It is 2 to 32 letters, digits and hyphens, and
/// starts and ends with a letter or digit. It is never `urn`, which RFC 2141 section 2.1 reserves.
///
/// A `Nid` compares, orders and hashes without regard to ASCII case. `==` takes a string on either side, so the NID
/// of `urn:NGSI-LD:x` equals `"ngsi-ld"`. Its `as_str()` is the text as written, which compares with case.
///
/// ```
/// use urn_rs::{Urn, component::Nid, nid};
///
/// let urn = Urn::parse("urn:NGSI-LD:Building:store001").unwrap();
/// assert_eq!(urn.nid(), "ngsi-ld");
/// assert_eq!("ngsi-ld", urn.nid());
/// assert_eq!(urn.nid(), nid!("ngsi-ld"));
/// assert_ne!(urn.nid().as_str(), "ngsi-ld");
/// assert!(Nid::parse("a_b").is_err());
/// ```
#[derive(Clone, Copy)]
pub struct Nid<'a> {
    /// The NID as written.
    text: &'a str,
    /// Whether it is in lower case.
    lowercase: bool,
}

text!(Nid);

impl<'a> Nid<'a> {
    /// Parses a NID. It is `const`, and `nid!` calls it.
    ///
    /// # Errors
    ///
    /// A [`SyntaxError`] at an offset within `text`, as a whole URN would give for its NID.
    pub const fn parse(text: &'a str) -> Result<Nid<'a>, SyntaxError> {
        match scan::parse_nid(text) {
            Ok(lowercase) => Ok(Nid { text, lowercase }),
            Err(error) => Err(error),
        }
    }

    /// A NID the scanner found, with its case.
    pub(crate) const fn scanned(text: &'a str, lowercase: bool) -> Nid<'a> {
        Nid { text, lowercase }
    }

    /// Whether the NID is written in lower case, its normal form.
    ///
    /// ```
    /// use urn_rs::component::Nid;
    ///
    /// assert!(Nid::parse("isbn").unwrap().is_lowercase());
    /// assert!(!Nid::parse("ISBN").unwrap().is_lowercase());
    /// ```
    #[must_use]
    pub const fn is_lowercase(&self) -> bool {
        self.lowercase
    }
}

// The derived impls would compare case, and RFC 8141 section 2.1 says NIDs are case insensitive.
equality!(Nid, str::eq_ignore_ascii_case);

impl Eq for Nid<'_> {}

impl PartialOrd for Nid<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Nid<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.text
            .bytes()
            .map(|byte| byte.to_ascii_lowercase())
            .cmp(other.text.bytes().map(|byte| byte.to_ascii_lowercase()))
    }
}

impl Hash for Nid<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for byte in self.text.bytes() {
            state.write_u8(byte.to_ascii_lowercase());
        }
        state.write_u8(0xFF);
    }
}
