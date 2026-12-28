//! URNs after RFC 8141: parse, compare, normalise, build and percent-encode them.
//!
//! [`Urn<S>`](Urn) is one type for every storage of the text. `Urn<&str>` borrows it, `Urn<String>`, written `Urn`,
//! owns it, and `Urn<Cow<str>>`, `Urn<Box<str>>` or `Urn<Arc<str>>` work the same way. A `Urn` is valid by
//! construction and keeps its text as written, so parsing never allocates and never changes a byte. It records where
//! its components are, so its accessors do not scan again.
//!
//! ```
//! use urn_rs::Urn;
//!
//! let urn = Urn::parse("urn:example:weather?=op=map&lat=39.56#frag").unwrap();
//! assert_eq!(urn.nid(), "example");
//! assert_eq!(urn.nss(), "weather");
//! assert_eq!(urn.q_component().unwrap().pairs().count(), 2);
//! assert_eq!(urn.f_component().unwrap(), "frag");
//! ```
//!
//! # Components
//!
//! Each component has its own type in [`component`]: [`Nid`](component::Nid), [`Nss`](component::Nss),
//! [`RComponent`](component::RComponent), [`QComponent`](component::QComponent) and
//! [`FComponent`](component::FComponent). Each checks its rules once, in its `parse`, so `Urn::compose` and the
//! setters of `Urn<String>` take components and cannot fail. [`Parts`] holds all of them: `Urn::parts` gives them and
//! `Urn::compose` takes them. A component compares with a string on either side of `==`, and a `Nid` does so without
//! regard to case. The percent-encoded components decode with `decode()`, which gives a
//! [`Decode`](component::Decode), and encode text with `encode()`.
//!
//! The accessors borrow from the `Urn`. [`Urn::into_parts`] on a `Urn<&str>` gives components that borrow from the text
//! itself, so they outlive the `Urn`.
//!
//! # Comparing URNs
//!
//! - `==`, `Hash` and `Ord` compare the text as written, and `Borrow<str>` holds, so a map keyed by `Urn` is searched
//!   with a `&str`. `==` takes a string on either side.
//! - [`Urn::equivalent`] is RFC 8141 section 3.1 equivalence. It ignores the case of `urn`, the NID and the hex digits
//!   of `%XX`, and ignores the r-, q- and f-components.
//! - `urn.assigned_name().normalized()` is the key for a map keyed by equivalence, because two URNs are equivalent
//!   exactly when those keys are equal.
//!
//! `Urn::normalized` gives the RFC 8141 normal form, and `Urn::parse_normalized` parses straight into it.
//!
//! RFC 8141 lets a namespace add rules of its own. `Urn::normalized_for_namespace` gives the normal form with those of
//! `uuid`, the one namespace it knows: it writes the UUID in lower case.
//! `urn.assigned_name().normalized_for_namespace()` is the key without the r-, q- and f-components. Every other method
//! of the default build treats all namespaces alike.
//!
//! # Literals
//!
//! [`urn!`] and [`nid!`] check a literal at compile time and need no feature. The other components have a
//! `parse_const`.
//!
//! ```
//! use urn_rs::{Urn, nid, urn};
//!
//! const URN: Urn<&str> = urn!("urn:isbn:0451450523");
//! assert_eq!(URN.nid(), nid!("ISBN"));
//! ```
//!
//! # Features
//!
//! - `std` (default) turns on `alloc` and the runtime detection of SSSE3 and AVX2 on `x86_64`.
//! - `alloc` gives owned storage, `normalized()`, `parse_normalized()`, `normalized_for_namespace()`, `compose` and the
//!   setters, the encoders, the owned results of `decode()`, and `FromStr`.
//! - `serde` gives `Serialize` and `Deserialize`.
//! - `uuid1` gives `Urn::to_uuid`, and with `alloc` also `From<uuid::Uuid>`.
//!
//! Parsing, every accessor, the components, `equivalent()`, `is_normalized()`, `decode()` as an iterator, the literal
//! macros and `SyntaxError` work on `core` alone.
//!
//! # NIDs that are not registered
//!
//! The parser checks the syntax of a NID and not its registration. So it accepts the NIDs that RFC 8141 section 5 keeps
//! out of registration, such as `X-…`, `urn-0`, two-letter NIDs and `xn--…`. It also accepts `urn`, which RFC 2141
//! section 2.1 reserved and RFC 8141 does not.
#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "alloc")]
extern crate alloc;
#[cfg(any(feature = "std", test))]
extern crate std;

pub mod component;
pub mod error;
mod layout;
mod literal;
mod parts;
mod scan;
mod urn;
mod words;

pub use crate::{parts::Parts, urn::Urn};

/// The examples of the README, compiled and run as documentation tests. They use owned URNs and `uuid::Uuid`, so they
/// need `alloc` and `uuid1`.
#[cfg(all(doctest, feature = "alloc", feature = "uuid1"))]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
