//! The normal form of a [`Urn`] under the rules of its namespace.
//!
//! RFC 8141 section 3.1 lets a namespace add rules for URN-equivalence, "such as case insensitivity of the NSS (or parts
//! thereof)". [`Urn::normalized`] and [`Urn::equivalent`] hold for every URN and apply no such rule. The methods here
//! apply the rule of `uuid`, the one namespace they know. RFC 4122 section 3, its registration, says that the hex
//! digits of a UUID "are output as lower case characters and are case insensitive on input".

use alloc::{borrow::Cow, string::String};
use core::ops::Deref;

use crate::{Urn, urn::uuid_form::is_lowercase};

impl<S: Deref<Target = str>> Urn<S> {
    /// The normal form under the rules of the namespace: that of [`Urn::normalized`], and for a `uuid` URN the UUID in
    /// lower case too, after RFC 4122 section 3. No other namespace has a rule here.
    ///
    /// The UUID is the 36-character `8-4-4-4-12` hex form. Any other NSS is no UUID and keeps its case, and so do the
    /// r-, q- and f-components. The length never changes. It borrows the text when it is already normal, and copies it
    /// once otherwise.
    ///
    /// The r-, q- and f-components stay in the form. `urn.assigned_name().normalized_for_namespace()` leaves them out,
    /// so it is the key for a map in which they don't count.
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
        if self.uuid_text().and_then(is_lowercase) == Some(false) {
            return Urn::respell(String::from(self.as_str()), self.layout, self.layout.nss().end).into_storage();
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
        if self.uuid_text().and_then(is_lowercase) == Some(false) {
            let (layout, lower_end) = (self.layout, self.layout.nss().end);
            return Urn::respell(self.text, layout, lower_end);
        }
        self.into_normalized()
    }
}

#[cfg(test)]
mod tests;
