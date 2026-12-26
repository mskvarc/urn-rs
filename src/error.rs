//! The errors of a rejected parse: [`SyntaxError`] says where and why, and `ParseError`, with the `alloc` feature, adds
//! the `String` that `Urn::try_from` took, given back. `?` turns a `ParseError` into its `SyntaxError`.
//!
//! A [`Reason`] names the rule of RFC 8141 section 2 that the text breaks, and a [`Component`] names the part of the
//! URN it breaks it in. Offsets count bytes from the start of the parsed text, so the offset of an error from a
//! component's `parse` counts within that component.

use core::{error::Error, fmt};

/// The part of a URN that an error concerns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Component {
    /// The namespace identifier, between `urn:` and the second `:`.
    Nid,
    /// The namespace-specific string, after the NID.
    Nss,
    /// The r-component, after `?+`.
    RComponent,
    /// The q-component, after `?=`.
    QComponent,
    /// The f-component, after `#`.
    FComponent,
}

impl fmt::Display for Component {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Component::Nid => "NID",
            Component::Nss => "NSS",
            Component::RComponent => "r-component",
            Component::QComponent => "q-component",
            Component::FComponent => "f-component",
        })
    }
}

/// Why a text is not a URN, or not a valid component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The text does not start with `urn:`, in any case.
    NotUrn,
    /// The NID is shorter than 2 or longer than 32 characters (RFC 8141 section 2).
    NidLength,
    /// The NID starts or ends with `-` (RFC 8141 section 2).
    NidHyphen,
    /// The NID is `urn`, in any case. No parse gives this reason: RFC 2141 section 2.1 reserved the NID, and RFC 8141,
    /// which obsoletes it, does not.
    #[deprecated(since = "2.1.0", note = "RFC 8141 allows the NID `urn`, so no parse gives this reason")]
    ReservedNid,
    /// The NID is not followed by `:` and an NSS.
    MissingNss,
    /// A component that must hold at least one character is empty.
    Empty {
        /// The empty component.
        component: Component,
    },
    /// A component starts with a character that it may hold only after its first character.
    LeadingCharacter {
        /// The first character.
        character: char,
        /// The component it starts.
        component: Component,
    },
    /// A `?` after the NSS starts neither `?+` nor `?=`. RFC 8141 section 2 says such input "SHOULD be treated as a
    /// syntax error".
    BareQuestionMark,
    /// An ASCII character that the component may not hold.
    InvalidCharacter {
        /// The character.
        character: char,
        /// The component it is in.
        component: Component,
    },
    /// A character beyond ASCII, which a URN holds only percent-encoded (RFC 8141 section 2).
    NotAscii {
        /// The character.
        character: char,
        /// The component it is in.
        component: Component,
    },
    /// A `%` that two hexadecimal digits do not follow.
    InvalidPercentEncoding {
        /// The component it is in.
        component: Component,
    },
    /// The text is longer than `u32::MAX` bytes.
    TooLong,
}

impl Reason {
    /// The component the reason concerns, if it concerns one. [`Reason::NotUrn`] and [`Reason::TooLong`] concern the
    /// whole text.
    ///
    /// ```
    /// use urn_rs::error::{Component, Reason};
    ///
    /// assert_eq!(Reason::NidHyphen.component(), Some(Component::Nid));
    /// assert_eq!(Reason::NotUrn.component(), None);
    /// ```
    #[must_use]
    pub const fn component(self) -> Option<Component> {
        match self {
            Reason::NotUrn | Reason::TooLong => None,
            #[expect(deprecated, reason = "the variant stays in the API until the next major version")]
            Reason::NidLength | Reason::NidHyphen | Reason::ReservedNid => Some(Component::Nid),
            Reason::MissingNss | Reason::BareQuestionMark => Some(Component::Nss),
            Reason::Empty { component }
            | Reason::LeadingCharacter { component, .. }
            | Reason::InvalidCharacter { component, .. }
            | Reason::NotAscii { component, .. }
            | Reason::InvalidPercentEncoding { component } => Some(component),
        }
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Reason::NotUrn => f.write_str("the scheme is not `urn`"),
            Reason::NidLength => f.write_str("the NID is not 2 to 32 characters long"),
            Reason::NidHyphen => f.write_str("the NID starts or ends with `-`"),
            #[expect(deprecated, reason = "the variant stays in the API until the next major version")]
            Reason::ReservedNid => f.write_str("the NID `urn` is reserved"),
            Reason::MissingNss => f.write_str("no `:` and NSS after the NID"),
            Reason::Empty { component } => write!(f, "the {component} is empty"),
            Reason::LeadingCharacter { character, component } => write!(f, "the {component} starts with {character:?}"),
            Reason::BareQuestionMark => f.write_str("`?` not followed by `+` or `=`"),
            Reason::InvalidCharacter { character, component } => write!(f, "{character:?} is not allowed in the {component}"),
            Reason::NotAscii { character, component } => {
                write!(f, "non-ASCII character {character:?} in the {component}, which must be percent-encoded")
            }
            Reason::InvalidPercentEncoding { component } => write!(f, "malformed percent-encoding in the {component}"),
            Reason::TooLong => f.write_str("the text is 4 GiB or longer"),
        }
    }
}

/// Where and why a text was rejected.
///
/// ```
/// use urn_rs::{
///     Urn,
///     error::{Component, Reason},
/// };
///
/// let error = Urn::parse("urn:example:a b").unwrap_err();
/// assert_eq!(error.offset(), 13);
/// assert_eq!(
///     error.reason(),
///     Reason::InvalidCharacter {
///         character: ' ',
///         component: Component::Nss
///     }
/// );
/// assert_eq!(error.component(), Some(Component::Nss));
/// assert_eq!(
///     error.to_string(),
///     "' ' is not allowed in the NSS at byte 13"
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SyntaxError {
    /// The byte offset, as [`SyntaxError::offset`] gives it.
    offset: u32,
    /// The rule it breaks.
    reason: Reason,
}

impl SyntaxError {
    /// The error of `reason` at `offset`.
    pub(crate) const fn new(offset: u32, reason: Reason) -> SyntaxError {
        SyntaxError { offset, reason }
    }

    /// The byte offset of the character that breaks the rule. It is that of the `%` for a malformed escape, the start of
    /// the NID for a wrong length, the place of the missing text for an empty component or a missing NSS, and 0 for
    /// [`Reason::NotUrn`] and [`Reason::TooLong`].
    #[must_use]
    pub const fn offset(&self) -> usize {
        self.offset as usize
    }

    /// The rule the text breaks.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// The component the error concerns, if it concerns one, as [`Reason::component`] gives it.
    #[must_use]
    pub const fn component(&self) -> Option<Component> {
        self.reason.component()
    }

    /// Stops a constant evaluation with one fixed message per reason. The literal macros call it, so an invalid
    /// literal fails the build. A constant evaluation cannot format, so the message names the reason but not the
    /// offset.
    #[doc(hidden)]
    #[expect(clippy::panic, reason = "a panic in constant evaluation is the compile error for an invalid literal")]
    pub const fn abort(self) -> ! {
        match self.reason {
            Reason::NotUrn => panic!("invalid URN literal: the scheme is not `urn`"),
            Reason::NidLength => panic!("invalid URN literal: the NID is not 2 to 32 characters long"),
            Reason::NidHyphen => panic!("invalid URN literal: the NID starts or ends with `-`"),
            #[expect(deprecated, reason = "the variant stays in the API until the next major version")]
            Reason::ReservedNid => panic!("invalid URN literal: the NID `urn` is reserved"),
            Reason::MissingNss => panic!("invalid URN literal: no `:` and NSS after the NID"),
            Reason::Empty { .. } => panic!("invalid URN literal: a component is empty"),
            Reason::LeadingCharacter { .. } => panic!("invalid URN literal: a component starts with a character it may not start with"),
            Reason::BareQuestionMark => panic!("invalid URN literal: `?` not followed by `+` or `=`"),
            Reason::InvalidCharacter { .. } => panic!("invalid URN literal: a character is not allowed where it is"),
            Reason::NotAscii { .. } => panic!("invalid URN literal: a non-ASCII character must be percent-encoded"),
            Reason::InvalidPercentEncoding { .. } => panic!("invalid URN literal: malformed percent-encoding"),
            Reason::TooLong => panic!("invalid URN literal: the text is 4 GiB or longer"),
        }
    }
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte {}", self.reason, self.offset)
    }
}

impl Error for SyntaxError {}

/// A rejected input, given back with its [`SyntaxError`]. `Urn::try_from` returns a `ParseError<String>`, so the
/// allocation is not lost. [`Urn::parse`](crate::Urn::parse) returns the [`SyntaxError`] alone.
///
/// ```
/// use urn_rs::{Urn, error::Reason};
///
/// let error = Urn::try_from(String::from("urn:a:b")).unwrap_err();
/// assert_eq!(error.syntax_error().reason(), Reason::NidLength);
/// assert_eq!(
///     error.to_string(),
///     "invalid URN: the NID is not 2 to 32 characters long at byte 4"
/// );
/// assert_eq!(error.into_input(), "urn:a:b");
/// ```
///
/// `?` turns it into its [`SyntaxError`] and drops the input.
///
/// ```
/// use urn_rs::{Urn, error::SyntaxError};
///
/// fn owned(text: String) -> Result<Urn, SyntaxError> {
///     Ok(Urn::try_from(text)?)
/// }
/// assert!(owned(String::from("urn:a:b")).is_err());
/// ```
#[cfg(feature = "alloc")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError<T> {
    /// The text that was parsed.
    input: T,
    /// Where and why it was rejected.
    error: SyntaxError,
}

#[cfg(feature = "alloc")]
impl<T> ParseError<T> {
    /// The rejection of `input` with `error`.
    pub(crate) const fn new(input: T, error: SyntaxError) -> ParseError<T> {
        ParseError { input, error }
    }

    /// The text that was parsed.
    #[must_use]
    pub const fn input(&self) -> &T {
        &self.input
    }

    /// The text that was parsed, given back.
    #[must_use]
    pub fn into_input(self) -> T {
        self.input
    }

    /// Where and why the text was rejected.
    #[must_use]
    pub const fn syntax_error(&self) -> SyntaxError {
        self.error
    }
}

#[cfg(feature = "alloc")]
impl<T> fmt::Display for ParseError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid URN: {}", self.error)
    }
}

/// The message already holds the syntax error, so `source()` is `None`.
#[cfg(feature = "alloc")]
impl<T: fmt::Debug> Error for ParseError<T> {}

/// Drops the input, so `?` turns a [`ParseError`] into its [`SyntaxError`].
#[cfg(feature = "alloc")]
impl<T> From<ParseError<T>> for SyntaxError {
    fn from(error: ParseError<T>) -> SyntaxError {
        error.error
    }
}

#[cfg(test)]
mod tests;
