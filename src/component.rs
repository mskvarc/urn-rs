//! The components of a URN, each a borrowed view that is valid by construction.
//!
//! A component comes from a [`Urn`](crate::Urn) accessor or from its own `parse`, which checks the rules of RFC 8141
//! section 2 for that component once. [`Parts`](crate::Parts), `compose` and the setters take components, so they
//! cannot fail. A [`Nid`] compares, orders and hashes without regard to ASCII case, as RFC 8141 section 2.1 says "NIDs
//! are case insensitive". Every other component compares its bytes. The percent-encoded components decode with
//! `decode()`, which gives a [`Decode`]. [`QComponent::pairs`] splits a q-component into the keys and values, each a
//! [`QParam`].
//!
//! # Comparing with strings
//!
//! `==` takes a string on either side, by the rule of the component: a `str`, a `&str`, and with `alloc` a `String` or
//! a `Cow<str>`. An `Option` of a component does not compare with an `Option` of a string, so test a component that
//! may be absent with `is_some_and`.
//!
//! ```
//! use urn_rs::Urn;
//!
//! let urn = Urn::parse("urn:ISBN:0451450523?=a=1").unwrap();
//! assert!(urn.nid() == "isbn" && "isbn" == urn.nid());
//! assert_eq!("0451450523", urn.nss());
//! assert!(urn.q_component().is_some_and(|q| q == "a=1"));
//! assert!(urn.r_component().is_none());
//! ```

#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, string::String};
use core::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
};

use self::macros::{bytes, component, equality, text};
pub use self::{
    decode::Decode,
    nid::Nid,
    q_param::{QPairs, QParam},
};
use crate::{error::SyntaxError, scan};

mod decode;
pub(crate) mod macros;
mod nid;
mod q_param;

component!(
    /// A namespace-specific string, such as `0451450523` in `urn:isbn:0451450523`. It is not empty, does not start with
    /// `/`, and holds no `?` or `#`.
    ///
    /// ```
    /// use urn_rs::component::Nss;
    ///
    /// assert_eq!(
    ///     Nss::parse("a%2Fb").unwrap().decode().collect::<Vec<u8>>(),
    ///     b"a/b"
    /// );
    /// # #[cfg(feature = "alloc")]
    /// assert_eq!(Nss::encode("a/b"), "a%2Fb");
    /// assert!(Nss::parse("/a").is_err());
    /// ```
    struct Nss,
    parse_const = parse_nss_const,
    encoder = encode_nss,
    also = "It escapes `/` too, which separates the levels of a hierarchical NSS: encode each level on its own and join them with `/`. It keeps `:`, which an NSS may hold and which many namespaces split at, so an id that holds one adds a level to `urn:ngsi-ld:Building:{id}`. Where that matters, replace `:` with `%3A` in the result."
);

impl<'a> Nss<'a> {
    /// Parses an NSS.
    ///
    /// # Errors
    ///
    /// A [`SyntaxError`] at an offset within `text`, as a whole URN would give for its NSS. A `?` or `#` that a URN
    /// would read as the end of the NSS is [`Reason::InvalidCharacter`](crate::error::Reason::InvalidCharacter).
    pub fn parse(text: &'a str) -> Result<Nss<'a>, SyntaxError> {
        scan::parse_nss(text).map(|normal| Nss::scanned(text, normal))
    }
}

component!(
    /// An r-component, the resolution parameters after `?+`. It is not empty, does not start with `/` or `?`, and holds
    /// neither `?=` nor `#`.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let urn = Urn::parse("urn:example:a?+res:x?=q").unwrap();
    /// assert_eq!(urn.r_component().unwrap().as_str(), "res:x");
    /// ```
    struct RComponent,
    parse_const = parse_r_component_const,
    encoder = encode_r_component
);

impl<'a> RComponent<'a> {
    /// Parses an r-component.
    ///
    /// # Errors
    ///
    /// A [`SyntaxError`] at an offset within `text`, as a whole URN would give for its r-component.
    pub fn parse(text: &'a str) -> Result<RComponent<'a>, SyntaxError> {
        scan::parse_r_component(text).map(|normal| RComponent::scanned(text, normal))
    }
}

component!(
    /// A q-component, the query after `?=`. It is not empty, does not start with `/` or `?`, and holds no `#`.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let urn = Urn::parse("urn:example:weather?=op=map&lat=39.56#f").unwrap();
    /// let pairs: Vec<_> = urn
    ///     .q_component()
    ///     .unwrap()
    ///     .pairs()
    ///     .map(|(k, v)| (k.as_str(), v.map(|v| v.as_str())))
    ///     .collect();
    /// assert_eq!(pairs, [("op", Some("map")), ("lat", Some("39.56"))]);
    /// ```
    struct QComponent,
    parse_const = parse_q_component_const,
    encoder = encode_q_component
);

impl<'a> QComponent<'a> {
    /// Parses a q-component.
    ///
    /// # Errors
    ///
    /// A [`SyntaxError`] at an offset within `text`, as a whole URN would give for its q-component.
    pub fn parse(text: &'a str) -> Result<QComponent<'a>, SyntaxError> {
        scan::parse_q_component(text).map(|normal| QComponent::scanned(text, normal))
    }

    /// The `key=value` pairs, split at `&` and then at the first `=`. Empty pairs are skipped, a pair without `=` has no
    /// value, and `+` is not read as a space. Nothing is decoded, and the pairs come in the order written.
    ///
    /// ```
    /// use urn_rs::component::QComponent;
    ///
    /// let q = QComponent::parse("a=&&b&=x&c=d=e").unwrap();
    /// let pairs: Vec<_> = q
    ///     .pairs()
    ///     .map(|(k, v)| (k.as_str(), v.map(|v| v.as_str())))
    ///     .collect();
    /// assert_eq!(
    ///     pairs,
    ///     [
    ///         ("a", Some("")),
    ///         ("b", None),
    ///         ("", Some("x")),
    ///         ("c", Some("d=e"))
    ///     ]
    /// );
    /// ```
    #[must_use]
    pub const fn pairs(&self) -> QPairs<'a> {
        QPairs::new(self.text)
    }
}

component!(
    /// An f-component, the fragment after `#`. It may be empty and holds no `#`.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// assert_eq!(
    ///     Urn::parse("urn:example:a#")
    ///         .unwrap()
    ///         .f_component()
    ///         .unwrap()
    ///         .as_str(),
    ///     ""
    /// );
    /// ```
    struct FComponent,
    parse_const = parse_f_component_const,
    encoder = encode_f_component
);

impl<'a> FComponent<'a> {
    /// Parses an f-component.
    ///
    /// # Errors
    ///
    /// A [`SyntaxError`] at an offset within `text`, as a whole URN would give for its f-component.
    pub fn parse(text: &'a str) -> Result<FComponent<'a>, SyntaxError> {
        scan::parse_f_component(text).map(|normal| FComponent::scanned(text, normal))
    }
}

#[cfg(test)]
mod tests;
