//! A URN serialises as its text and deserialises by parsing it, borrowing where it can.

use std::{borrow::Cow, sync::Arc};

use serde::{
    Deserialize,
    Deserializer,
    de::{
        Visitor,
        value::{BorrowedBytesDeserializer, BytesDeserializer, Error},
    },
    forward_to_deserialize_any,
};
use urn_rs::Urn;

#[test]
fn every_storage_round_trips() {
    let json = "\"urn:ex:a?=q#f\"";
    let owned: Urn = serde_json::from_str(json).unwrap();
    assert_eq!(serde_json::to_string(&owned).unwrap(), json);
    let borrowed: Urn<&str> = serde_json::from_str(json).unwrap();
    assert_eq!(borrowed, owned);
    let cow: Urn<Cow<str>> = serde_json::from_str(json).unwrap();
    assert_eq!(cow, owned);
    let boxed: Urn<Box<str>> = serde_json::from_str(json).unwrap();
    assert_eq!(boxed.parts(), owned.parts());
    let shared: Urn<Arc<str>> = serde_json::from_str(json).unwrap();
    assert_eq!(serde_json::to_string(&shared).unwrap(), json);
}

/// A struct with a borrowing field.
#[derive(Deserialize)]
struct Entity<'a> {
    /// The id, borrowed from the input when it holds no escape.
    #[serde(borrow)]
    id: Urn<Cow<'a, str>>,
}

#[test]
fn a_borrowed_cow_borrows_plain_strings_and_owns_escaped_ones() {
    let plain: Entity = serde_json::from_str(r#"{"id": "urn:ex:a"}"#).unwrap();
    assert!(matches!(plain.id.into_inner(), Cow::Borrowed("urn:ex:a")));
    let escaped: Entity = serde_json::from_str(r#"{"id": "urn:ex:\u0061"}"#).unwrap();
    assert!(matches!(escaped.id.into_inner(), Cow::Owned(text) if text == "urn:ex:a"));
}

#[test]
fn a_cow_takes_a_string_the_deserialiser_gives_up() {
    let urn = Urn::<Cow<str>>::deserialize(serde_json::Value::from("urn:ex:a")).unwrap();
    assert!(matches!(urn.into_inner(), Cow::Owned(text) if text == "urn:ex:a"));
}

/// A deserialiser that gives up a buffer of bytes.
struct ByteBuf(Vec<u8>);

impl<'de> Deserializer<'de> for ByteBuf {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_byte_buf(self.0)
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option unit unit_struct
        newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
    }
}

#[test]
fn every_storage_takes_a_string_given_as_bytes() {
    let bytes = b"urn:ex:a".as_slice();
    let borrowed = Urn::<&str>::deserialize(BorrowedBytesDeserializer::<Error>::new(bytes)).unwrap();
    assert_eq!(borrowed, "urn:ex:a");
    let owned = Urn::<String>::deserialize(BytesDeserializer::<Error>::new(bytes)).unwrap();
    assert_eq!(owned, "urn:ex:a");
    let lent = Urn::<Cow<str>>::deserialize(BorrowedBytesDeserializer::<Error>::new(bytes)).unwrap();
    assert!(matches!(lent.into_inner(), Cow::Borrowed("urn:ex:a")));
    let copied = Urn::<Cow<str>>::deserialize(BytesDeserializer::<Error>::new(bytes)).unwrap();
    assert!(matches!(copied.into_inner(), Cow::Owned(text) if text == "urn:ex:a"));
    let buffer = bytes.to_vec();
    let pointer = buffer.as_ptr();
    let kept = Urn::<Cow<str>>::deserialize(ByteBuf(buffer)).unwrap();
    assert!(matches!(kept.into_inner(), Cow::Owned(text) if text == "urn:ex:a" && text.as_ptr() == pointer));
}

#[test]
fn a_cow_rejects_bytes_that_are_not_utf_8() {
    let bytes = b"urn:ex:\xFF".as_slice();
    let errors = [
        Urn::<Cow<str>>::deserialize(BorrowedBytesDeserializer::<Error>::new(bytes)).unwrap_err(),
        Urn::<Cow<str>>::deserialize(BytesDeserializer::<Error>::new(bytes)).unwrap_err(),
        Urn::<Cow<str>>::deserialize(ByteBuf(bytes.to_vec())).unwrap_err(),
    ];
    for error in errors {
        assert_eq!(error.to_string(), "invalid value: byte array, expected a URN string");
    }
}

#[test]
fn errors_name_the_invalid_urn() {
    let error = serde_json::from_str::<Urn>("\"urn:a:b\"").unwrap_err();
    assert!(error.to_string().contains("invalid URN: "), "{error}");
    let error = serde_json::from_str::<Urn<&str>>("\"urn:ex:\\u0061\"").unwrap_err();
    assert!(error.to_string().contains("borrowed"), "{error}");
    let error = serde_json::from_str::<Urn<Cow<str>>>("1").unwrap_err();
    assert!(error.to_string().contains("expected a URN string"), "{error}");
}
