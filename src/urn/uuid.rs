//! Conversions between [`Urn`] and `uuid::Uuid`, with the feature `uuid1`. The one from `Uuid` needs `alloc` too.
//!
//! A UUID becomes `urn:uuid:` and its lower-case hyphenated form, with no scan. RFC 4122 section 3 gives lower case as
//! the output form, and RFC 9562, which obsoletes it, allows either case. [`Urn::to_uuid`] reads one back.

#[cfg(feature = "alloc")]
use alloc::string::String;
use core::ops::Deref;

use uuid::{Uuid, fmt::Hyphenated};

use crate::Urn;
#[cfg(feature = "alloc")]
use crate::layout::{Flags, Layout, Lengths};

/// Writes `urn:uuid:` and the lower-case hyphenated form, and computes the layout with no scan.
///
/// ```
/// use urn_rs::Urn;
/// use uuid::Uuid;
///
/// let urn = Urn::from(Uuid::nil());
/// assert_eq!(urn, "urn:uuid:00000000-0000-0000-0000-000000000000");
/// assert!(urn.is_normalized());
/// ```
#[cfg(feature = "alloc")]
impl From<Uuid> for Urn<String> {
    fn from(uuid: Uuid) -> Urn<String> {
        let mut buffer = Uuid::encode_buffer();
        let text = String::from(&*uuid.urn().encode_lower(&mut buffer));
        let lengths = Lengths {
            nid: 4,
            nss: Hyphenated::LENGTH,
            r: None,
            q: None,
        };
        Urn {
            text,
            layout: Layout::compose(lengths, Flags::NORMAL),
        }
    }
}

impl<S: Deref<Target = str>> Urn<S> {
    /// The UUID of a `uuid` URN: the NID is `uuid` in any case, and the NSS is the 36-character `8-4-4-4-12` hex form
    /// in any case. It returns `None` for any other URN. The r-, q- and f-components are ignored.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let urn = Urn::parse("URN:UUID:6E8BC430-9C3A-11D9-9669-0800200C9A66#f").unwrap();
    /// assert_eq!(
    ///     urn.to_uuid().unwrap().to_string(),
    ///     "6e8bc430-9c3a-11d9-9669-0800200c9a66"
    /// );
    /// assert!(
    ///     Urn::parse("urn:uuid:6e8bc4309c3a11d996690800200c9a66")
    ///         .unwrap()
    ///         .to_uuid()
    ///         .is_none()
    /// );
    /// ```
    #[must_use]
    pub fn to_uuid(&self) -> Option<Uuid> {
        if self.nid() != "uuid" {
            return None;
        }
        self.nss().as_str().parse().ok().map(Hyphenated::into_uuid)
    }
}
