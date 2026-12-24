//! The macros that write what the components share. [`Urn`](crate::Urn) takes its comparisons with strings from
//! [`equality!`] too, so one list of string types serves the crate.

/// Writes what every component has: `as_str`, `Display`, a `Debug` that prints the string, and `AsRef<str>`.
macro_rules! text {
    ($name:ident) => {
        impl<'a> $name<'a> {
            /// The text of the component, as written.
            #[must_use]
            pub const fn as_str(&self) -> &'a str {
                self.text
            }
        }

        impl fmt::Display for $name<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(self.text, f)
            }
        }

        impl fmt::Debug for $name<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Debug::fmt(self.text, f)
            }
        }

        impl AsRef<str> for $name<'_> {
            fn as_ref(&self) -> &str {
                self.text
            }
        }
    };
}

/// Writes how a type compares with strings, by `$equal` of the two texts.
///
/// `equality!(Name, equal)` is for a component. It writes `PartialEq` between two of them, and then the form below.
/// What else a component records follows from its text, so the text alone decides.
///
/// `equality!([generics] Type, equal)` writes `PartialEq` between `Type` and each of `str`, `&str`, `String` and
/// `Cow<str>`, in both directions, so a string stands on either side of `==`. `Type` has `as_str()`, and its impls
/// take `generics`. [`Urn`](crate::Urn) compares with strings by this form.
macro_rules! equality {
    ($name:ident, $equal:expr) => {
        impl PartialEq for $name<'_> {
            fn eq(&self, other: &Self) -> bool {
                $equal(self.text, other.text)
            }
        }

        equality!([] $name<'_>, $equal);
    };
    ([$($generics:tt)*] $type:ty, $equal:expr) => {
        equality!(@string [$($generics)*] $type, $equal, str);
        equality!(@string [$($generics)*] $type, $equal, &str);
        equality!(@string [$($generics)*] $type, $equal, #[cfg(feature = "alloc")] String);
        equality!(@string [$($generics)*] $type, $equal, #[cfg(feature = "alloc")] Cow<'_, str>);
    };
    (@string [$($generics:tt)*] $type:ty, $equal:expr, $(#[$attribute:meta])* $string:ty) => {
        $(#[$attribute])*
        impl<$($generics)*> PartialEq<$string> for $type {
            fn eq(&self, other: &$string) -> bool {
                let other: &str = other;
                $equal(self.as_str(), other)
            }
        }

        $(#[$attribute])*
        impl<$($generics)*> PartialEq<$type> for $string {
            fn eq(&self, other: &$type) -> bool {
                other == self
            }
        }
    };
}

/// Writes `PartialEq`, `Eq`, `PartialOrd`, `Ord` and `Hash` over the bytes, which every component but
/// [`Nid`](crate::component::Nid) has.
macro_rules! bytes {
    ($name:ident) => {
        equality!($name, str::eq);

        impl Eq for $name<'_> {}

        impl PartialOrd for $name<'_> {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }

        impl Ord for $name<'_> {
            fn cmp(&self, other: &Self) -> Ordering {
                self.text.cmp(other.text)
            }
        }

        impl Hash for $name<'_> {
            fn hash<H: Hasher>(&self, state: &mut H) {
                self.text.hash(state);
            }
        }
    };
}

/// Writes a percent-encoded component, all but its `parse`: the struct, whose docs stand in front, with its text and
/// whether that is in normal form, `parse_const` with `$parse_const` of the scanner, `is_normalized`, `decode`, `encode`
/// with `$encoder` of pct, and the impls of [`text!`] and [`bytes!`]. `also = "…"` adds to the docs of `encode` which
/// characters it escapes although the component may hold them, and which it keeps.
macro_rules! component {
    (
        $(#[$attribute:meta])* struct $name:ident,
        parse_const = $parse_const:ident,
        encoder = $encoder:ident
        $(, also = $also:literal)?
    ) => {
        $(#[$attribute])*
        #[derive(Clone, Copy)]
        pub struct $name<'a> {
            /// The component as written.
            text: &'a str,
            /// Whether its escapes have upper-case hex digits.
            normal: bool,
        }

        text!($name);
        bytes!($name);

        impl<'a> $name<'a> {
            /// A component the scanner found, with its hex case.
            pub(crate) const fn scanned(text: &'a str, normal: bool) -> $name<'a> {
                $name { text, normal }
            }

            /// Parses the component in a constant evaluation. It accepts and rejects what `parse` does, which is
            /// faster at run time.
            ///
            /// ```
            /// # use urn_rs::component::*;
            #[doc = concat!("const A: ", stringify!($name), " = match ", stringify!($name), "::parse_const(\"a%2F\") {")]
            ///     Ok(component) => component,
            ///     Err(_) => panic!("invalid"),
            /// };
            /// assert_eq!(A, "a%2F");
            /// ```
            ///
            /// # Errors
            ///
            /// As `parse`.
            pub const fn parse_const(text: &'a str) -> Result<$name<'a>, SyntaxError> {
                match scan::$parse_const(text) {
                    Ok(normal) => Ok($name::scanned(text, normal)),
                    Err(error) => Err(error),
                }
            }

            /// Whether the hex digits of every escape are upper case, the normal form of RFC 8141 section 3.1. A
            /// component without escapes is normal.
            ///
            /// ```
            /// # use urn_rs::component::*;
            #[doc = concat!("assert!(", stringify!($name), "::parse(\"a%2F\").unwrap().is_normalized());")]
            #[doc = concat!("assert!(!", stringify!($name), "::parse(\"a%2f\").unwrap().is_normalized());")]
            /// ```
            #[must_use]
            pub const fn is_normalized(&self) -> bool {
                self.normal
            }

            /// The bytes the component stands for, with every `%XX` decoded.
            ///
            /// ```
            /// # use urn_rs::component::*;
            #[doc = concat!("assert_eq!(", stringify!($name), "::parse(\"a%20b\").unwrap().decode().collect::<Vec<u8>>(), b\"a b\");")]
            /// ```
            #[must_use]
            pub fn decode(&self) -> Decode<'a> {
                Decode::new(self.text)
            }

            /// Percent-encodes `text` as the text of this component. A character that the component may not hold where
            /// it stands becomes `%XX` with upper-case hex digits, one for each byte of a non-ASCII character. A `%`
            /// becomes `%25`.
            $(#[doc = concat!("\n", $also, "\n")])?
            /// It borrows `text` when nothing needs encoding. Empty text gives the empty string, which only an
            /// f-component may be.
            ///
            /// ```
            /// # use urn_rs::component::*;
            #[doc = concat!("let encoded = ", stringify!($name), "::encode(\"a b\");")]
            #[doc = concat!("assert_eq!(", stringify!($name), "::parse(&encoded).unwrap().decode().collect::<Vec<u8>>(), b\"a b\");")]
            /// ```
            #[cfg(feature = "alloc")]
            #[must_use]
            pub fn encode(text: &str) -> Cow<'_, str> {
                pct::rfc8141::$encoder(text).into_cow()
            }
        }
    };
}

pub(super) use bytes;
pub(super) use component;
pub(crate) use equality;
pub(super) use text;
