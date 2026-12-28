//! [`Urn`]: its constructors, its storage conversions and its component accessors. The modules below hold the rest of
//! its methods and impls, by topic.

#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, string::String};
use core::ops::{Deref, Range};
#[cfg(feature = "alloc")]
use core::str::FromStr;

#[cfg(feature = "alloc")]
use crate::error::ParseError;
use crate::{
    Parts,
    component::{FComponent, Nid, Nss, QComponent, RComponent},
    error::SyntaxError,
    layout::{Flags, Layout},
    scan,
};

#[cfg(feature = "alloc")]
mod edit;
mod identity;
#[cfg(feature = "alloc")]
mod namespace;
mod normalize;
#[cfg(feature = "serde")]
mod serde;
#[cfg(feature = "uuid1")]
mod uuid;
#[cfg(any(feature = "alloc", feature = "uuid1"))]
mod uuid_form;

/// A URN after RFC 8141, valid by construction, with its text kept as written.
///
/// `S` is the storage of the text: `&str` to borrow it, `String` to own it, or any other type that derefs to `str`,
/// such as `Cow<str>`, `Box<str>` or `Arc<str>`. With the `alloc` feature `String` is the default, so in a type `Urn`
/// is `Urn<String>`. In an expression the storage is inferred, so `Urn::parse("…")` gives a `Urn<&str>`.
///
/// Parsing never changes a byte and never allocates. `as_str()` gives the input, and `==`, `Hash` and `Ord` compare
/// it as a string. RFC 8141 equivalence, which ignores the case of `urn`, the NID and hex digits and ignores the r-, q-
/// and f-components, is [`Urn::equivalent`], and the normal form is `Urn::normalized`.
///
/// ```
/// use urn_rs::Urn;
///
/// let urn = Urn::parse("URN:Example:a%2c?=q#f").unwrap();
/// assert_eq!(urn.as_str(), "URN:Example:a%2c?=q#f");
/// assert_eq!(urn.nid().as_str(), "Example");
/// assert_eq!(urn.nss().as_str(), "a%2c");
/// assert_eq!(urn.q_component().unwrap().as_str(), "q");
/// # #[cfg(feature = "alloc")]
/// assert_eq!(urn.normalized().as_str(), "urn:example:a%2C?=q#f");
/// assert!(urn.equivalent(&Urn::parse("urn:example:a%2C").unwrap()));
/// ```
#[derive(Clone, Copy)]
pub struct Urn<#[cfg(feature = "alloc")] S = String, #[cfg(not(feature = "alloc"))] S> {
    /// The text as written.
    text: S,
    /// Where the components are, and which parts are normal.
    layout: Layout,
}

/// The bytes of `text` in `range`, a range of its layout.
#[inline]
#[expect(clippy::string_slice, reason = "the ranges of a layout are in bounds of its text, which is ASCII")]
fn slice(text: &str, range: Range<usize>) -> &str {
    &text[range]
}

/// The NID of `text`, whose layout is `layout`.
#[inline]
fn nid<'t>(text: &'t str, layout: &Layout) -> Nid<'t> {
    Nid::scanned(slice(text, layout.nid()), layout.flags().has(Flags::NID))
}

/// The NSS of `text`, whose layout is `layout`.
#[inline]
fn nss<'t>(text: &'t str, layout: &Layout) -> Nss<'t> {
    Nss::scanned(slice(text, layout.nss()), layout.flags().has(Flags::NSS))
}

/// The r-component of `text`, whose layout is `layout`, if there is one.
#[inline]
fn r_component<'t>(text: &'t str, layout: &Layout) -> Option<RComponent<'t>> {
    let range = layout.r_component()?;
    Some(RComponent::scanned(slice(text, range), layout.flags().has(Flags::R)))
}

/// The q-component of `text`, whose layout is `layout`, if there is one.
#[inline]
fn q_component<'t>(text: &'t str, layout: &Layout) -> Option<QComponent<'t>> {
    let range = layout.q_component()?;
    Some(QComponent::scanned(slice(text, range), layout.flags().has(Flags::Q)))
}

/// The f-component of `text`, whose layout is `layout`, if there is one.
#[inline]
fn f_component<'t>(text: &'t str, layout: &Layout) -> Option<FComponent<'t>> {
    let range = layout.f_component(text.len())?;
    Some(FComponent::scanned(slice(text, range), layout.flags().has(Flags::F)))
}

impl<S> Urn<S> {
    /// The storage, given back.
    ///
    /// ```
    /// let urn = urn_rs::Urn::parse(String::from("urn:ex:a")).unwrap();
    /// assert_eq!(urn.into_inner(), "urn:ex:a");
    /// ```
    #[must_use]
    pub fn into_inner(self) -> S {
        self.text
    }
}

impl<S: Deref<Target = str>> Urn<S> {
    /// Parses a URN, keeping `text` as it is.
    ///
    /// ```
    /// use urn_rs::{Urn, error::Reason};
    ///
    /// let urn = Urn::parse("urn:isbn:0451450523").unwrap();
    /// assert_eq!(urn.nss().as_str(), "0451450523");
    /// assert_eq!(
    ///     Urn::parse("urn:a:b").unwrap_err().reason(),
    ///     Reason::NidLength
    /// );
    ///
    /// fn namespace(text: &str) -> Result<String, Box<dyn std::error::Error>> {
    ///     Ok(Urn::parse(text)?.nid().as_str().to_owned())
    /// }
    /// assert_eq!(namespace("urn:isbn:0451450523").unwrap(), "isbn");
    /// ```
    ///
    /// # Errors
    ///
    /// The [`SyntaxError`] of the first component that breaks RFC 8141 section 2. In a NID, a disallowed character
    /// among the first 33 is reported before the length and the hyphens. Text of 4 GiB or more is rejected too.
    ///
    /// The error borrows nothing, so `?` turns it into any error type, and `text` is dropped. `Urn::try_from(string)`
    /// gives a rejected `String` back.
    ///
    /// `text` is the storage itself, so a `String` is borrowed with `Urn::parse(string.as_str())`: a `&String` derefs
    /// to `String` and does not compile.
    pub fn parse(text: S) -> Result<Urn<S>, SyntaxError> {
        match scan::runtime::scan(text.as_bytes()) {
            Ok(layout) => Ok(Urn { text, layout }),
            Err(error) => Err(error),
        }
    }

    /// The text as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// A `Urn` that borrows this one's text.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let owned = Urn::parse(String::from("urn:ex:a")).unwrap();
    /// let borrowed: Urn<&str> = owned.as_borrowed();
    /// assert_eq!(borrowed, owned);
    /// ```
    #[must_use]
    pub fn as_borrowed(&self) -> Urn<&str> {
        Urn {
            text: &self.text,
            layout: self.layout,
        }
    }

    /// A `Urn` that owns its text as a `String`, with no copy when the storage already is one. For a storage that
    /// does not convert into `String`, such as `Arc<str>`, `as_borrowed().into_owned()` copies the text. The components
    /// keep their places, so `S::into` must keep the text, as the standard string types do.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let owned: Urn = Urn::parse("urn:ex:a").unwrap().into_owned();
    /// assert_eq!(owned.as_str(), "urn:ex:a");
    /// ```
    #[cfg(feature = "alloc")]
    #[must_use]
    pub fn into_owned(self) -> Urn<String>
    where
        S: Into<String>,
    {
        Urn {
            text: self.text.into(),
            layout: self.layout,
        }
    }

    /// The same URN in another storage, with no second scan. The components keep their places, so `T::from` must keep
    /// the text, as the standard string types do.
    ///
    /// ```
    /// use std::sync::Arc;
    /// use urn_rs::Urn;
    ///
    /// let shared: Urn<Arc<str>> = Urn::parse("urn:ex:a").unwrap().into_storage();
    /// assert_eq!(shared.as_str(), "urn:ex:a");
    /// ```
    #[must_use]
    pub fn into_storage<T: From<S> + Deref<Target = str>>(self) -> Urn<T> {
        Urn {
            text: T::from(self.text),
            layout: self.layout,
        }
    }

    /// The namespace identifier, as written. Like every component accessor, it borrows from this `Urn`. To keep a
    /// component of a `Urn<&str>` for as long as its text, take it from [`Urn::into_parts`].
    #[must_use]
    pub fn nid(&self) -> Nid<'_> {
        nid(self.as_str(), &self.layout)
    }

    /// The namespace-specific string, as written. [`Urn::into_parts`] gives one that outlives a `Urn<&str>`.
    #[must_use]
    pub fn nss(&self) -> Nss<'_> {
        nss(self.as_str(), &self.layout)
    }

    /// The r-component after `?+`, if there is one. [`Urn::into_parts`] gives one that outlives a `Urn<&str>`.
    #[must_use]
    pub fn r_component(&self) -> Option<RComponent<'_>> {
        r_component(self.as_str(), &self.layout)
    }

    /// The q-component after `?=`, if there is one. [`Urn::into_parts`] gives one that outlives a `Urn<&str>`.
    #[must_use]
    pub fn q_component(&self) -> Option<QComponent<'_>> {
        q_component(self.as_str(), &self.layout)
    }

    /// The f-component after `#`, if there is one. It may be empty. [`Urn::into_parts`] gives one that outlives a
    /// `Urn<&str>`.
    #[must_use]
    pub fn f_component(&self) -> Option<FComponent<'_>> {
        f_component(self.as_str(), &self.layout)
    }

    /// All the components, borrowed from this `Urn`. `Urn::compose` turns them back into this URN, with `urn:` in lower
    /// case.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// let urn = Urn::parse("urn:ex:a?+r#f").unwrap();
    /// let parts = urn.parts();
    /// assert_eq!(parts.nss.as_str(), "a");
    /// assert!(parts.q_component.is_none());
    /// # #[cfg(feature = "alloc")]
    /// assert_eq!(Urn::compose(parts), urn);
    /// ```
    #[must_use]
    pub fn parts(&self) -> Parts<'_> {
        self.as_borrowed().into_parts()
    }

    /// The assigned name, `urn:NID:NSS`, without the r-, q- and f-components. RFC 8141 section 3 compares URNs by it,
    /// so its normal form is the key for URN-equivalence.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// assert_eq!(
    ///     Urn::parse("urn:ex:a?+r?=q#f").unwrap().assigned_name(),
    ///     "urn:ex:a"
    /// );
    /// ```
    #[must_use]
    pub fn assigned_name(&self) -> Urn<&str> {
        Urn {
            text: slice(self.as_str(), 0..self.layout.assigned_name_len()),
            layout: self.layout.assigned_name(),
        }
    }
}

impl<'a> Urn<&'a str> {
    /// Parses a URN in a constant evaluation. It accepts and rejects what [`Urn::parse`] does, and `urn!` calls it.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// const ISBN: Urn<&str> = match Urn::parse_const("urn:isbn:0451450523") {
    ///     Ok(urn) => urn,
    ///     Err(_) => panic!("invalid"),
    /// };
    /// assert_eq!(ISBN.nid().as_str(), "isbn");
    /// ```
    ///
    /// # Errors
    ///
    /// As [`Urn::parse`].
    pub const fn parse_const(text: &'a str) -> Result<Urn<&'a str>, SyntaxError> {
        match scan::scan_const(text.as_bytes()) {
            Ok(layout) => Ok(Urn { text, layout }),
            Err(error) => Err(error),
        }
    }

    /// The components, borrowed for as long as the text, so they outlive the `Urn`. The accessors, such as
    /// [`Urn::nss`], borrow from the `Urn` itself.
    ///
    /// ```
    /// use urn_rs::Urn;
    ///
    /// fn nss_of(text: &str) -> &str {
    ///     Urn::parse(text).map_or("", |urn| urn.into_parts().nss.as_str())
    /// }
    /// assert_eq!(nss_of("urn:ex:a?=q"), "a");
    /// ```
    #[must_use]
    #[inline]
    pub fn into_parts(self) -> Parts<'a> {
        let (text, layout) = (self.text, &self.layout);
        Parts {
            nid: nid(text, layout),
            nss: nss(text, layout),
            r_component: r_component(text, layout),
            q_component: q_component(text, layout),
            f_component: f_component(text, layout),
        }
    }
}

#[cfg(feature = "alloc")]
impl<'a> Urn<Cow<'a, str>> {
    /// Parses a URN and gives its RFC 8141 normal form, as [`Urn::normalized`] does. It scans once. Text that is
    /// already normal is kept, owned text is normalised in place with no allocation, and borrowed text that is not
    /// normal is copied once.
    ///
    /// ```
    /// use std::borrow::Cow;
    /// use urn_rs::Urn;
    ///
    /// let normal = Urn::parse_normalized("urn:ex:a").unwrap();
    /// assert!(matches!(normal.into_inner(), Cow::Borrowed(_)));
    /// let urn = Urn::parse_normalized(String::from("URN:EX:a%2f")).unwrap();
    /// assert_eq!(urn.as_str(), "urn:ex:a%2F");
    /// ```
    ///
    /// # Errors
    ///
    /// As [`Urn::parse`].
    pub fn parse_normalized(text: impl Into<Cow<'a, str>>) -> Result<Urn<Cow<'a, str>>, SyntaxError> {
        let urn = Urn::parse(text.into())?;
        if urn.is_normalized() {
            return Ok(urn);
        }
        Ok(urn.into_storage::<String>().into_normalized().into_storage())
    }
}

/// Parses a URN that borrows `text`, as [`Urn::parse`] does.
impl<'a> TryFrom<&'a str> for Urn<&'a str> {
    type Error = SyntaxError;

    fn try_from(text: &'a str) -> Result<Urn<&'a str>, SyntaxError> {
        Urn::parse(text)
    }
}

/// Parses a URN that keeps `text`, as [`Urn::parse`] does. The error gives `text` back, so a rejected `String` is not
/// lost.
///
/// ```
/// use urn_rs::{Urn, error::Reason};
///
/// let error = Urn::try_from(String::from("urn:a:b")).unwrap_err();
/// assert_eq!(error.syntax_error().reason(), Reason::NidLength);
/// assert_eq!(error.into_input(), "urn:a:b");
/// ```
#[cfg(feature = "alloc")]
impl TryFrom<String> for Urn<String> {
    type Error = ParseError<String>;

    fn try_from(text: String) -> Result<Urn<String>, ParseError<String>> {
        match scan::runtime::scan(text.as_bytes()) {
            Ok(layout) => Ok(Urn { text, layout }),
            Err(error) => Err(ParseError::new(text, error)),
        }
    }
}

/// Parses a URN and copies its text into a `String`. Text that is no URN is not copied.
#[cfg(feature = "alloc")]
impl FromStr for Urn<String> {
    type Err = SyntaxError;

    fn from_str(text: &str) -> Result<Urn<String>, SyntaxError> {
        Urn::try_from(text).map(Urn::into_owned)
    }
}
