//! The normal form of a [`Urn`] under the rules of its namespace.
//!
//! RFC 8141 section 3.1 lets a namespace add rules for URN-equivalence, "such as case insensitivity of the NSS (or parts
//! thereof)". [`Urn::normalized`] and [`Urn::equivalent`] hold for every URN and apply no such rule. The methods here
//! apply the rule of `uuid`, the one namespace they know. RFC 4122 section 3, its registration, says that the hex
//! digits of a UUID "are output as lower case characters and are case insensitive on input".
//!
//! A caller may store the result as a key, so another namespace, or another rule, comes only with a major version.

use alloc::{borrow::Cow, string::String};
use core::ops::Deref;

use crate::Urn;

impl<S: Deref<Target = str>> Urn<S> {
    /// Whether the URN names a UUID: the NID is `uuid` in any case, and the NSS is the 36-character `8-4-4-4-12` hex
    /// form in any case, which `Urn::to_uuid` reads as well.
    fn names_uuid(&self) -> bool {
        let is_uuid_byte = |(at, byte): (usize, u8)| {
            if matches!(at, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        };
        self.nid() == "uuid" && self.nss().as_str().len() == 36 && self.nss().as_str().bytes().enumerate().all(is_uuid_byte)
    }

    /// The normal form under the rules of the namespace: that of [`Urn::normalized`], and for a `uuid` URN the UUID in
    /// lower case too, after RFC 4122 section 3. No other namespace has a rule here, and the set changes only in a
    /// major version, so the result can be stored.
    ///
    /// The UUID is the 36-character `8-4-4-4-12` hex form. Any other NSS is no UUID and keeps its case, and so do the
    /// r-, q- and f-components. The length never changes. It borrows the text when it is already normal, and copies it
    /// once otherwise.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let urn = Urn::parse("URN:UUID:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6#F").unwrap();
    /// assert_eq!(
    ///     urn.normalized_for_namespace(),
    ///     "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6#F"
    /// );
    /// assert_eq!(
    ///     urn.normalized(),
    ///     "urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6#F"
    /// );
    /// ```
    #[must_use]
    pub fn normalized_for_namespace(&self) -> Urn<Cow<'_, str>> {
        if self.names_uuid() && self.nss().as_str().bytes().any(|byte| byte.is_ascii_uppercase()) {
            let owned = Urn {
                text: String::from(self.as_str()),
                layout: self.layout,
            };
            return owned.into_normalized_for_namespace().into_storage();
        }
        self.normalized()
    }
}

impl Urn<String> {
    /// The normal form of [`Urn::normalized_for_namespace`], made in place with no copy, because every change keeps the
    /// length.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let urn: Urn = "urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6"
    ///     .parse()
    ///     .unwrap();
    /// assert_eq!(
    ///     urn.into_normalized_for_namespace(),
    ///     "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6"
    /// );
    /// ```
    #[must_use]
    pub fn into_normalized_for_namespace(self) -> Urn<String> {
        let mut urn = self.into_normalized();
        if urn.names_uuid()
            && let Some(nss) = urn.text.get_mut(urn.layout.nss())
        {
            nss.make_ascii_lowercase();
        }
        urn
    }
}

#[cfg(test)]
mod tests;
