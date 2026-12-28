//! The rules, reasons and offsets of each component, the case of a NID, the pairs and the decoding.

use core::{cmp::Ordering, fmt::Debug, hash::BuildHasher};
use std::{collections::hash_map::RandomState, format, vec::Vec};

use crate::{
    Urn,
    component::{FComponent, Nid, Nss, QComponent, RComponent},
    error::{
        Component,
        Reason::{self, BareQuestionMark, Empty, InvalidCharacter, InvalidPercentEncoding, LeadingCharacter},
        SyntaxError,
    },
    nid,
};

/// The reason and offset of an error.
fn fault<T>(result: Result<T, SyntaxError>) -> Option<(Reason, usize)> {
    result.err().map(|error| (error.reason(), error.offset()))
}

#[test]
fn each_parse_accepts_its_component() {
    let urn = Urn::parse("URN:EXAMPLE:a%2c?+R?=Q#F").unwrap();
    assert_eq!(Nid::parse(urn.nid().as_str()).unwrap(), urn.nid());
    assert_eq!(Nid::parse("URN").unwrap().as_str(), "URN");
    assert_eq!(Nss::parse(urn.nss().as_str()).unwrap(), urn.nss());
    assert_eq!(RComponent::parse("r/?x").unwrap().as_str(), "r/?x");
    assert_eq!(RComponent::parse("r?+s").unwrap().as_str(), "r?+s");
    assert_eq!(QComponent::parse("q?+r").unwrap().as_str(), "q?+r");
    assert_eq!(FComponent::parse("f/x").unwrap().as_str(), "f/x");
    assert_eq!(Nss::parse("a/b:c").unwrap().as_str(), "a/b:c");
}

#[test]
fn each_parse_rejects_with_offsets_within_the_component() {
    let nss = Component::Nss;
    let r = Component::RComponent;
    let q = Component::QComponent;
    let f = Component::FComponent;
    let cases = [
        (
            fault(Nss::parse("/a")),
            Some((
                LeadingCharacter {
                    character: '/',
                    component: nss,
                },
                0,
            )),
        ),
        (fault(Nss::parse("a?b")), Some((BareQuestionMark, 1))),
        (
            fault(Nss::parse("a?+b")),
            Some((
                InvalidCharacter {
                    character: '?',
                    component: nss,
                },
                1,
            )),
        ),
        (
            fault(Nss::parse("a#")),
            Some((
                InvalidCharacter {
                    character: '#',
                    component: nss,
                },
                1,
            )),
        ),
        (fault(Nss::parse("")), Some((Empty { component: nss }, 0))),
        (fault(Nss::parse("a%2")), Some((InvalidPercentEncoding { component: nss }, 1))),
        (fault(RComponent::parse("a?=b")), Some((InvalidCharacter { character: '?', component: r }, 1))),
        (fault(RComponent::parse("?a")), Some((LeadingCharacter { character: '?', component: r }, 0))),
        (fault(RComponent::parse("")), Some((Empty { component: r }, 0))),
        (fault(QComponent::parse("a#")), Some((InvalidCharacter { character: '#', component: q }, 1))),
        (fault(QComponent::parse("/a")), Some((LeadingCharacter { character: '/', component: q }, 0))),
        (fault(FComponent::parse("")), None),
        (fault(FComponent::parse("a#")), Some((InvalidCharacter { character: '#', component: f }, 1))),
        (fault(FComponent::parse("é")), Some((Reason::NotAscii { character: 'é', component: f }, 0))),
        (
            fault(Nid::parse("a_b")),
            Some((
                InvalidCharacter {
                    character: '_',
                    component: Component::Nid,
                },
                1,
            )),
        ),
        (
            fault(Nid::parse("ex:")),
            Some((
                InvalidCharacter {
                    character: ':',
                    component: Component::Nid,
                },
                2,
            )),
        ),
    ];
    for (index, (actual, expected)) in cases.into_iter().enumerate() {
        assert_eq!(actual, expected, "case {index}");
    }
}

#[test]
fn every_component_parses_in_a_constant() {
    const NSS: Result<Nss, SyntaxError> = Nss::parse_const("a/b%2f");
    const R: Result<RComponent, SyntaxError> = RComponent::parse_const("r?+s");
    const Q: Result<QComponent, SyntaxError> = QComponent::parse_const("a=1&b");
    const F: Result<FComponent, SyntaxError> = FComponent::parse_const("");
    const BAD: Result<Nss, SyntaxError> = Nss::parse_const("/a");
    assert_eq!(NSS.unwrap(), "a/b%2f");
    assert!(!NSS.unwrap().is_normalized());
    assert_eq!(R.unwrap(), "r?+s");
    assert_eq!(Q.unwrap().pairs().count(), 2);
    assert_eq!(F.unwrap(), "");
    assert_eq!(BAD, Nss::parse("/a"));
}

/// Checks that `value` equals `same` and differs from `other`, with the string on either side of `==`.
fn compares<V, T>(value: &V, same: &T, other: &T)
where
    V: PartialEq<T> + Debug,
    T: ?Sized + PartialEq<V> + Debug,
{
    assert!(value == same, "{value:?} == {same:?}");
    assert!(same == value, "{same:?} == {value:?}");
    assert!(value != other, "{value:?} != {other:?}");
    assert!(other != value, "{other:?} != {value:?}");
}

/// Checks `$value` against the texts `$same` and `$other` as each string type: `str`, `&str`, `String` and `Cow<str>`.
macro_rules! assert_compares {
    ($value:expr, $same:expr, $other:expr) => {{
        let (value, same, other): (_, &str, &str) = ($value, $same, $other);
        compares(&value, same, other);
        compares(&value, &same, &other);
        #[cfg(feature = "alloc")]
        {
            use std::{borrow::Cow, string::String};

            compares(&value, &String::from(same), &String::from(other));
            compares(&value, &Cow::Borrowed(same), &Cow::<str>::Owned(String::from(other)));
        }
    }};
}

#[test]
fn a_component_compares_with_a_string_on_either_side_by_its_own_rule() {
    let urn = Urn::parse("urn:ISBN:a%2c?+R?=K=V#F").unwrap();
    assert_compares!(urn.nid(), "isbn", "isb");
    assert_compares!(urn.nid(), "ISBN", "issn");
    assert_compares!(urn.nid(), "Isbn", "isbn1");
    assert_compares!(urn.nss(), "a%2c", "a%2C");
    assert_compares!(urn.nss(), "a%2c", "A%2c");
    let q = urn.q_component().unwrap();
    assert_compares!(urn.r_component().unwrap(), "R", "r");
    assert_compares!(q, "K=V", "k=v");
    assert_compares!(urn.f_component().unwrap(), "F", "f");
    let (key, value) = q.pairs().next().unwrap();
    assert_compares!(key, "K", "k");
    assert_compares!(value.unwrap(), "V", "v");
}

#[test]
fn a_nid_ignores_case_in_equality_order_and_hash() {
    let lower = nid!("ngsi-ld");
    let upper = Nid::parse("NGSI-LD").unwrap();
    assert_eq!(lower, upper);
    let state = RandomState::new();
    assert_eq!(state.hash_one(lower), state.hash_one(upper));
    assert_eq!(Nid::parse("ab").unwrap().cmp(&Nid::parse("AC").unwrap()), Ordering::Less);
    assert_eq!(Nid::parse("B1").unwrap().cmp(&Nid::parse("a2").unwrap()), Ordering::Greater);
    assert!(lower.is_lowercase() && !upper.is_lowercase());
    let other = nid!("ngsi-le");
    assert_ne!(lower, other);
    assert_ne!(lower, nid!("ngsi"));
    assert_ne!(state.hash_one(lower), state.hash_one(other));
    assert_eq!(lower.partial_cmp(&other), Some(Ordering::Less));
    assert_ne!(Nss::parse("a").unwrap(), Nss::parse("A").unwrap());
}

/// The pairs of a q-component as strings.
fn pairs(q: &str) -> Vec<(&str, Option<&str>)> {
    QComponent::parse(q)
        .unwrap()
        .pairs()
        .map(|(key, value)| (key.as_str(), value.map(|value| value.as_str())))
        .collect()
}

#[test]
fn pairs_split_at_ampersands_and_the_first_equals_sign() {
    assert_eq!(
        pairs("op=map&lat=39.56&lon=-104.85&verbose"),
        [("op", Some("map")), ("lat", Some("39.56")), ("lon", Some("-104.85")), ("verbose", None)]
    );
    assert_eq!(pairs("a=&&b"), [("a", Some("")), ("b", None)]);
    assert_eq!(pairs("=x"), [("", Some("x"))]);
    assert_eq!(pairs("a=b=c"), [("a", Some("b=c"))]);
    let q = QComponent::parse("a=1&&b&c=3&").unwrap();
    let forward: Vec<_> = q.pairs().map(|(key, _)| key.as_str()).collect();
    let mut backward: Vec<_> = q.pairs().rev().map(|(key, _)| key.as_str()).collect();
    backward.reverse();
    assert_eq!(forward, backward);
    let mut both = q.pairs();
    assert_eq!(both.next().map(|(key, _)| key.as_str()), Some("a"));
    assert_eq!(both.next_back().map(|(key, _)| key.as_str()), Some("c"));
    assert_eq!(both.next().map(|(key, _)| key.as_str()), Some("b"));
    assert!(both.next().is_none() && both.next_back().is_none());
}

#[test]
fn pairs_are_those_of_the_standard_library_from_either_end_at_every_length() {
    for piece in ["k=v", "key", "a=b=c", "", "=", "a-key-of-some-length=and-a-value-of-more-than-eight-bytes"] {
        for before in 0..=70 {
            for after in [
                "",
                "&",
                "&x",
                "&=1&&y=2",
                "&k=v&k=v&k=v&k=v&k=v&k=v&k=v&k=v&k=v&k=v&k=v&k=v&k=v&k=v&k=v&k=v&k=v",
            ] {
                let text = format!("q{}{piece}{after}", "a".repeat(before));
                let expected: Vec<_> = text
                    .split('&')
                    .filter(|piece| !piece.is_empty())
                    .map(|piece| piece.split_once('=').map_or((piece, None), |(key, value)| (key, Some(value))))
                    .collect();
                assert_eq!(pairs(&text), expected, "{text}");
                // One pair from the end after each from the start, which has to drop what the iterator knows of the
                // text.
                let mut both = QComponent::parse(&text).unwrap().pairs();
                let mut found = Vec::new();
                let mut last = Vec::new();
                while let Some((key, value)) = both.next() {
                    found.push((key.as_str(), value.map(|value| value.as_str())));
                    last.extend(both.next_back().map(|(key, value)| (key.as_str(), value.map(|value| value.as_str()))));
                }
                last.reverse();
                found.extend(last);
                assert_eq!(found, expected, "{text}");
            }
        }
    }
    let q = QComponent::parse("a=1&b").unwrap();
    assert_eq!(format!("{:?}", q.pairs()), "QPairs { rest: \"a=1&b\" }");
}

#[test]
fn decode_gives_the_bytes_and_borrows_when_it_can() {
    assert_eq!(Nss::parse("a%20b").unwrap().decode().collect::<Vec<u8>>(), b"a b");
    #[cfg(feature = "alloc")]
    {
        use std::borrow::Cow;
        assert_eq!(Nss::parse("%C3%A9").unwrap().decode().into_utf8().unwrap(), "é");
        assert!(Nss::parse("%FF").unwrap().decode().into_utf8().is_err());
        assert_eq!(&*Nss::parse("%FF").unwrap().decode().into_bytes(), [0xFF]);
        assert!(matches!(Nss::parse("abc").unwrap().decode().into_bytes(), Cow::Borrowed(b"abc")));
        assert!(matches!(FComponent::parse("").unwrap().decode().into_utf8(), Ok(Cow::Borrowed(""))));
    }
}

#[test]
fn decode_bounds_its_length_and_prints_no_field() {
    let mut decode = Nss::parse("a%20b").unwrap().decode();
    for left in [3, 2, 1, 0] {
        let (lower, upper) = decode.size_hint();
        assert!(lower <= left && upper.is_some_and(|upper| left <= upper), "{left} left, {lower} to {upper:?}");
        assert_eq!(lower == 0, left == 0);
        assert_eq!(decode.next().is_some(), left > 0);
    }
    assert_eq!(format!("{:?}", Nss::parse("a").unwrap().decode()), "Decode { .. }");
}

#[cfg(feature = "alloc")]
#[test]
fn encoders_escape_what_each_component_may_not_hold() {
    use std::borrow::Cow;

    use crate::component::QParam;

    assert_eq!(Nss::encode("a/b?c d"), "a%2Fb%3Fc%20d");
    assert_eq!(RComponent::encode("/x?=y?z"), "%2Fx%3F=y?z");
    assert_eq!(QComponent::encode("?a/b?=c"), "%3Fa/b?=c");
    assert_eq!(QParam::encode("a&b=c+d"), "a%26b%3Dc%2Bd");
    assert_eq!(FComponent::encode("a/b?c#d"), "a/b?c%23d");
    assert_eq!(Nss::encode("é"), "%C3%A9");
    assert!(matches!(Nss::encode("abc"), Cow::Borrowed("abc")));
    assert_eq!(Nss::encode(""), "");
    for text in ["a b", "/x", "?y", "%", "é/€?", "a?=b"] {
        assert_eq!(Nss::parse(&Nss::encode(text)).unwrap().decode().into_utf8().unwrap(), text);
        assert_eq!(RComponent::parse(&RComponent::encode(text)).unwrap().decode().into_utf8().unwrap(), text);
        assert_eq!(QComponent::parse(&QComponent::encode(text)).unwrap().decode().into_utf8().unwrap(), text);
        let param = QParam::encode(text);
        let q = format!("k={param}&{param}=");
        for (key, value) in QComponent::parse(&q).unwrap().pairs() {
            let encoded = if key.as_str() == "k" { value.unwrap() } else { key };
            assert_eq!(encoded.decode().into_utf8().unwrap(), text);
        }
        assert_eq!(FComponent::parse(&FComponent::encode(text)).unwrap().decode().into_utf8().unwrap(), text);
    }
}

#[test]
fn components_print_their_text_and_pad_it() {
    let urn = Urn::parse("urn:ex:a?+b?=c#d").unwrap();
    assert_eq!(format!("{:?} {}", urn.nid(), urn.nss()), "\"ex\" a");
    assert_eq!(format!("{:?}", urn.parts().r_component), "Some(\"b\")");
    assert_eq!(
        format!("{:>4}|{:<4}|{:^3}|", urn.nid(), urn.nss(), urn.f_component().unwrap()),
        "  ex|a   | d |"
    );
}
