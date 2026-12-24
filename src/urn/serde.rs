//! `Serialize` and `Deserialize` for [`Urn`], with the feature `serde`.
//!
//! A URN serialises as its text. It deserialises from a string, which it parses. `Urn<&'de str>` borrows from the
//! input and fails on a string the deserialiser cannot lend, such as JSON with an escape. `Urn<Cow<'de, str>>` borrows
//! when it can and owns otherwise; in a derived struct the field needs `#[serde(borrow)]`.

#[cfg(all(feature = "alloc", target_has_atomic = "ptr"))]
use alloc::sync::Arc;
#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, boxed::Box, rc::Rc, string::String, vec::Vec};
use core::ops::Deref;
#[cfg(feature = "alloc")]
use core::{fmt, marker::PhantomData, str};

#[cfg(feature = "alloc")]
use serde::de::{Unexpected, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::Urn;

impl<S: Deref<Target = str>> Serialize for Urn<S> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// Parses deserialised text, giving a rejection as a custom error that says it was a URN.
fn parse<S: Deref<Target = str>, E: de::Error>(text: S) -> Result<Urn<S>, E> {
    Urn::parse(text).map_err(|error| E::custom(format_args!("invalid URN: {error}")))
}

impl<'de: 'a, 'a> Deserialize<'de> for Urn<&'a str> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        parse(<&'a str>::deserialize(deserializer)?)
    }
}

/// The visitor of a string that borrows from the input when the deserialiser lends it. Like the visitors of `&str` and
/// `String`, it takes UTF-8 bytes too, which is how some deserialisers give a string.
#[cfg(feature = "alloc")]
struct CowVisitor<'a>(PhantomData<&'a str>);

#[cfg(feature = "alloc")]
impl<'de: 'a, 'a> Visitor<'de> for CowVisitor<'a> {
    type Value = Cow<'a, str>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a URN string")
    }

    fn visit_borrowed_str<E: de::Error>(self, text: &'de str) -> Result<Cow<'a, str>, E> {
        Ok(Cow::Borrowed(text))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Cow<'a, str>, E> {
        Ok(Cow::Owned(String::from(text)))
    }

    fn visit_string<E: de::Error>(self, text: String) -> Result<Cow<'a, str>, E> {
        Ok(Cow::Owned(text))
    }

    fn visit_borrowed_bytes<E: de::Error>(self, bytes: &'de [u8]) -> Result<Cow<'a, str>, E> {
        match str::from_utf8(bytes) {
            Ok(text) => Ok(Cow::Borrowed(text)),
            Err(_) => Err(E::invalid_value(Unexpected::Bytes(bytes), &self)),
        }
    }

    fn visit_bytes<E: de::Error>(self, bytes: &[u8]) -> Result<Cow<'a, str>, E> {
        match str::from_utf8(bytes) {
            Ok(text) => Ok(Cow::Owned(String::from(text))),
            Err(_) => Err(E::invalid_value(Unexpected::Bytes(bytes), &self)),
        }
    }

    fn visit_byte_buf<E: de::Error>(self, bytes: Vec<u8>) -> Result<Cow<'a, str>, E> {
        match String::from_utf8(bytes) {
            Ok(text) => Ok(Cow::Owned(text)),
            Err(error) => Err(E::invalid_value(Unexpected::Bytes(error.as_bytes()), &self)),
        }
    }
}

/// Borrows when the deserialiser lends the string, unlike the `Deserialize` of `Cow<str>`, which always owns.
#[cfg(feature = "alloc")]
impl<'de: 'a, 'a> Deserialize<'de> for Urn<Cow<'a, str>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        parse(deserializer.deserialize_str(CowVisitor(PhantomData))?)
    }
}

/// Writes `Deserialize` for owned storages, through `String`.
macro_rules! owned {
    ($($(#[$attribute:meta])* $storage:ty),*) => {
        $(
            #[cfg(feature = "alloc")]
            $(#[$attribute])*
            impl<'de> Deserialize<'de> for Urn<$storage> {
                fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                    let urn: Urn<String> = parse(String::deserialize(deserializer)?)?;
                    Ok(urn.into_storage())
                }
            }
        )*
    };
}

owned!(String, Box<str>, Rc<str>, #[cfg(target_has_atomic = "ptr")] Arc<str>);
