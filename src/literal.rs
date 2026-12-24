//! The literal macros [`urn!`](crate::urn!) and [`nid!`](crate::nid!), which check a literal at compile time.
//!
//! Each expands to a block that defines a `const` item and yields it. The item has a name no caller uses, because items
//! of a `macro_rules!` expansion are not hygienic and would shadow a constant of the same name in the argument.
//! `cargo check` evaluates every `const` item, so an invalid literal fails there too, where an inline `const { }` block
//! is evaluated only when the code is compiled to machine code.

/// A [`Urn<&'static str>`](crate::Urn) from a constant string, checked at compile time.
///
/// The macro runs `Urn::parse_const` in a `const` item, so an invalid literal fails the build, with a message
/// that names the [`Reason`](crate::error::Reason). The argument is any constant `&'static str` expression, such as a
/// literal, a `concat!` or a named constant.
///
/// ```
/// use urn_rs::{Urn, urn};
///
/// const ISBN: Urn<&str> = urn!("urn:isbn:0451450523");
/// assert_eq!(ISBN.nss().as_str(), "0451450523");
/// assert_eq!(urn!(concat!("urn:", "ex", ":a")), "urn:ex:a");
/// ```
///
/// ```compile_fail
/// let _ = urn_rs::urn!("urn:a:b");
/// ```
#[macro_export]
macro_rules! urn {
    ($text:expr) => {{
        const __URN_RS_LITERAL: $crate::Urn<&'static str> = match $crate::Urn::<&'static str>::parse_const($text) {
            ::core::result::Result::Ok(value) => value,
            ::core::result::Result::Err(error) => error.abort(),
        };
        __URN_RS_LITERAL
    }};
}

/// A [`Nid<'static>`](crate::component::Nid) from a constant string, checked at compile time, as [`urn!`](crate::urn!)
/// checks a URN.
///
/// ```
/// use urn_rs::{Urn, component::Nid, nid};
///
/// const NGSI_LD: Nid = nid!("ngsi-ld");
/// assert_eq!(Urn::parse("urn:NGSI-LD:x").unwrap().nid(), NGSI_LD);
/// ```
///
/// ```compile_fail
/// let _ = urn_rs::nid!("a_b");
/// ```
#[macro_export]
macro_rules! nid {
    ($text:expr) => {{
        const __URN_RS_LITERAL: $crate::component::Nid<'static> = match $crate::component::Nid::parse($text) {
            ::core::result::Result::Ok(value) => value,
            ::core::result::Result::Err(error) => error.abort(),
        };
        __URN_RS_LITERAL
    }};
}
