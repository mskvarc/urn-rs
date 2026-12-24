//! [`Decode`], the percent-decoding of a component. It follows RFC 8141 section 2 and takes its work from pct, which
//! stays out of this crate's API, as do the `encode` functions of the components.

#[cfg(feature = "alloc")]
use alloc::borrow::Cow;
#[cfg(feature = "alloc")]
use core::str::Utf8Error;
use core::{fmt, iter::FusedIterator};

/// The decoded bytes of a component, from its `decode()`. Each `%XX` becomes one byte, and every other byte stays.
///
/// It cannot fail, because the component's `parse` already checked every `%XX`.
///
/// ```
/// use urn_rs::component::Nss;
///
/// let nss = Nss::parse("caf%C3%A9").unwrap();
/// assert_eq!(nss.decode().collect::<Vec<u8>>(), "café".as_bytes());
/// # #[cfg(feature = "alloc")]
/// assert_eq!(nss.decode().into_utf8().unwrap(), "café");
/// ```
#[derive(Clone)]
pub struct Decode<'a> {
    /// The decoder of pct, over text whose escapes are valid.
    inner: pct::DecodeLenient<'a>,
}

impl<'a> Decode<'a> {
    /// The decoding of the component text `text`.
    pub(crate) fn new(text: &'a str) -> Decode<'a> {
        Decode {
            inner: pct::decode_lenient(text),
        }
    }

    /// The decoded bytes, borrowed when the component holds no `%`.
    ///
    /// ```
    /// use std::borrow::Cow;
    /// use urn_rs::component::Nss;
    ///
    /// assert!(matches!(
    ///     Nss::parse("abc").unwrap().decode().into_bytes(),
    ///     Cow::Borrowed(b"abc")
    /// ));
    /// assert_eq!(&*Nss::parse("%FF").unwrap().decode().into_bytes(), b"\xFF");
    /// ```
    #[cfg(feature = "alloc")]
    #[must_use]
    pub fn into_bytes(self) -> Cow<'a, [u8]> {
        self.inner.into_bytes()
    }

    /// The decoded bytes as UTF-8 text, borrowed when the component holds no `%`.
    ///
    /// ```
    /// use urn_rs::component::Nss;
    ///
    /// assert_eq!(
    ///     Nss::parse("a%20b").unwrap().decode().into_utf8().unwrap(),
    ///     "a b"
    /// );
    /// assert!(Nss::parse("%FF").unwrap().decode().into_utf8().is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// The `Utf8Error` of the decoded bytes, when they are not UTF-8.
    #[cfg(feature = "alloc")]
    pub fn into_utf8(self) -> Result<Cow<'a, str>, Utf8Error> {
        self.inner.into_utf8()
    }
}

impl Iterator for Decode<'_> {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        self.inner.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl FusedIterator for Decode<'_> {}

// The field is pct's type, which stays out of the API, so the output names no pct type.
impl fmt::Debug for Decode<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Decode").finish_non_exhaustive()
    }
}
