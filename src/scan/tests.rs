//! The reasons, offsets and components of the scanner, and the agreement of its instances.

use crate::{
    Urn,
    error::{
        Component::{FComponent, Nid, Nss, QComponent, RComponent},
        Reason::{
            self,
            BareQuestionMark,
            Empty,
            InvalidCharacter,
            InvalidPercentEncoding,
            LeadingCharacter,
            MissingNss,
            NidHyphen,
            NidLength,
            NotAscii,
            NotUrn,
        },
        SyntaxError,
    },
    scan::{
        class::Class,
        parse_f_component,
        parse_f_component_const,
        parse_nss,
        parse_nss_const,
        parse_q_component,
        parse_q_component_const,
        parse_r_component,
        parse_r_component_const,
        runtime::{self, scan},
        scan_const,
        settled,
    },
};
use proptest::{
    prelude::{Just, ProptestConfig, Strategy, any, prop, prop_oneof, proptest},
    sample::select,
};
use std::{env, string::String, vec::Vec};

/// Rejected inputs, with their reason and offset.
pub(crate) const REJECTED: &[(&str, Reason, usize)] = &[
    ("", NotUrn, 0),
    ("ur", NotUrn, 0),
    ("urnx:a:b", NotUrn, 0),
    ("url:a:b", NotUrn, 0),
    ("urn::", NidLength, 4),
    ("urn:a:b", NidLength, 4),
    ("urn:a", NidLength, 4),
    ("urn:0123456789abcdef0123456789abcdef0:x", NidLength, 4),
    ("urn:-ab:c", NidHyphen, 4),
    ("urn:ab-:c", NidHyphen, 6),
    (
        "urn:a_b:c",
        InvalidCharacter {
            character: '_',
            component: Nid,
        },
        5,
    ),
    (
        "urn:é:x",
        NotAscii {
            character: 'é',
            component: Nid,
        },
        4,
    ),
    ("urn:example", MissingNss, 11),
    ("urn:example:", Empty { component: Nss }, 12),
    ("urn:example:?+r", Empty { component: Nss }, 12),
    ("urn:example:#f", Empty { component: Nss }, 12),
    (
        "urn:example:/a",
        LeadingCharacter {
            character: '/',
            component: Nss,
        },
        12,
    ),
    ("urn:example:a?b", BareQuestionMark, 13),
    ("URN:EXAMPLE:a?foo", BareQuestionMark, 13),
    ("urn:example:a?", BareQuestionMark, 13),
    ("urn:example:a%", InvalidPercentEncoding { component: Nss }, 13),
    ("urn:example:a%g0", InvalidPercentEncoding { component: Nss }, 13),
    ("urn:example:a%0", InvalidPercentEncoding { component: Nss }, 13),
    (
        "urn:example:a b",
        InvalidCharacter {
            character: ' ',
            component: Nss,
        },
        13,
    ),
    (
        "urn:example:aé",
        NotAscii {
            character: 'é',
            component: Nss,
        },
        13,
    ),
    ("urn:example:a?+", Empty { component: RComponent }, 15),
    ("urn:example:a?+?=q", Empty { component: RComponent }, 15),
    (
        "urn:example:a?+/r",
        LeadingCharacter {
            character: '/',
            component: RComponent,
        },
        15,
    ),
    ("urn:example:a?=", Empty { component: QComponent }, 15),
    ("urn:example:a?+r?=", Empty { component: QComponent }, 18),
    (
        "urn:example:a?=?x",
        LeadingCharacter {
            character: '?',
            component: QComponent,
        },
        15,
    ),
    (
        "urn:example:a#f#g",
        InvalidCharacter {
            character: '#',
            component: FComponent,
        },
        15,
    ),
];

/// An accepted input, with its NID, NSS, r-, q- and f-components.
pub(crate) type Accepted = (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
);

/// Accepted inputs.
pub(crate) const ACCEPTED: &[Accepted] = &[
    ("URN:EXAMPLE:a%2c?+R?=Q#F", "EXAMPLE", "a%2c", Some("R"), Some("Q"), Some("F")),
    ("urn:ex:a/b:c?+r?=q=1#f/x", "ex", "a/b:c", Some("r"), Some("q=1"), Some("f/x")),
    ("urn:example:a#", "example", "a", None, None, Some("")),
    ("urn:example:a?+r?+s", "example", "a", Some("r?+s"), None, None),
    ("urn:example:a?+r/?x", "example", "a", Some("r/?x"), None, None),
    ("urn:example:a?=q?+r", "example", "a", None, Some("q?+r"), None),
];

#[test]
fn rejected_inputs_give_their_reason_and_offset() {
    for &(input, reason, offset) in REJECTED {
        let error = Urn::parse(input).unwrap_err();
        assert_eq!((error.reason(), error.offset()), (reason, offset), "{input:?}");
    }
}

#[test]
fn a_non_ascii_character_is_reported_whole() {
    for character in ['\u{80}', 'é', '\u{7FF}', '\u{800}', '€', '\u{FFFF}', '\u{10000}', '😀', '\u{10FFFF}'] {
        for rest in ["", "z", "é"] {
            let input = std::format!("urn:ex:a{character}{rest}");
            let error = Urn::parse(input.as_str()).unwrap_err();
            let reason = NotAscii { character, component: Nss };
            assert_eq!((error.reason(), error.offset()), (reason, 8), "{input:?}");
        }
    }
}

#[test]
fn accepted_inputs_give_their_components() {
    for &(input, nid, nss, r, q, f) in ACCEPTED {
        let urn = Urn::parse(input).unwrap_or_else(|error| panic!("{input:?}: {error}"));
        assert_eq!(urn.as_str(), input);
        assert_eq!(urn.nid().as_str(), nid, "{input:?}");
        assert_eq!(urn.nss().as_str(), nss, "{input:?}");
        assert_eq!(urn.r_component().map(|r| r.as_str()), r, "{input:?}");
        assert_eq!(urn.q_component().map(|q| q.as_str()), q, "{input:?}");
        assert_eq!(urn.f_component().map(|f| f.as_str()), f, "{input:?}");
    }
}

#[test]
fn both_instances_agree_on_every_case() {
    let inputs = REJECTED.iter().map(|case| case.0).chain(ACCEPTED.iter().map(|case| case.0));
    for input in inputs {
        assert_eq!(scan(input.as_bytes()), scan_const(input.as_bytes()), "{input:?}");
    }
}

#[test]
fn long_inputs_cross_every_kernel_tier() {
    for len in 0..80 {
        let nss = "a".repeat(len + 1);
        for (input, expected) in [
            (std::format!("urn:ex:{nss}"), Ok(())),
            (std::format!("urn:ex:{nss}%2a{nss}?+{nss}?={nss}#{nss}"), Ok(())),
            (std::format!("urn:ex:{nss} "), Err(7 + nss.len())),
            (std::format!("urn:ex:a?+{nss}?{nss}"), Ok(())),
            (std::format!("urn:ex:a?={nss}#{nss}#"), Err(11 + 2 * nss.len())),
        ] {
            let result = scan(input.as_bytes());
            assert_eq!(result.map(|_| ()).map_err(|error: SyntaxError| error.offset()), expected, "{input:?}");
            assert_eq!(result, scan_const(input.as_bytes()), "{input:?}");
        }
    }
}

#[test]
fn a_parse_keeps_the_text_and_finds_the_flags() {
    let urn = Urn::parse("uRn:eXaMpLe:%3d%3a?=aoiwnfuafo").unwrap();
    assert_eq!(urn.as_str(), "uRn:eXaMpLe:%3d%3a?=aoiwnfuafo");
    assert!(!urn.is_normalized());
    assert!(!urn.nid().is_lowercase());
}

#[test]
fn a_component_is_settled_at_once_where_the_run_time_scanner_knows_it() {
    for class in [Class::Path, Class::Query] {
        for text in ["abcdefgh", "abcd%2aefgh", "abcdefg?", "abcdefg#"] {
            assert_eq!(settled(text, class), runtime::component(text.as_bytes(), class), "{text} in {class:?}");
        }
        for text in ["", "abcdefg", "/abcdefgh", "?abcdefgh"] {
            assert_eq!(settled(text, class), None, "{text} in {class:?}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn both_instances_agree_on_random_urns(text in urn_bytes(72)) {
        assert_eq!(scan(&text), scan_const(&text), "{text:?}");
    }

    #[test]
    fn both_instances_agree_on_components_alone(filler in 0usize..70, pieces in component_pieces()) {
        let text = "x".repeat(filler) + &pieces;
        assert_eq!(parse_nss(&text), parse_nss_const(&text), "{text:?}");
        assert_eq!(parse_r_component(&text), parse_r_component_const(&text), "{text:?}");
        assert_eq!(parse_q_component(&text), parse_q_component_const(&text), "{text:?}");
        assert_eq!(parse_f_component(&text), parse_f_component_const(&text), "{text:?}");
    }
}

/// Up to 12 pieces of a component: text it holds, escapes, delimiters and what no component holds.
fn component_pieces() -> impl Strategy<Value = String> {
    let piece = select(["a", "B7", ":", "/", "?", "?+", "?=", "#", "%2a", "%2A", "%", " ", "é", "Building:store001"].as_slice());
    prop::collection::vec(piece, 0..=12).prop_map(|pieces| pieces.concat())
}

/// Bytes shaped like a URN: `urn:` in any case or a near miss, a NID, `:` and up to `max` bytes that are mostly what
/// the components hold, with escapes, delimiters and a few bytes that no component holds. The scanner's tests run on
/// them.
pub(crate) fn urn_bytes(max: usize) -> impl Strategy<Value = Vec<u8>> {
    let scheme = select(["urn:", "URN:", "uRn:", "urn;", "ur:"].as_slice());
    let nid = prop::collection::vec(select(b"abXZ09-".as_slice()), 0..=36);
    let byte = prop_oneof![
        12 => select(b"abcAZ09-._~:@/!$&'()*+,;=".as_slice()),
        2 => select(b"0123456789ABCDEFabcdef".as_slice()),
        2 => Just(b'%'),
        2 => select(b"?+=#".as_slice()),
        1 => any::<u8>(),
    ];
    (scheme, nid, prop::collection::vec(byte, 0..=max)).prop_map(|(scheme, nid, body)| {
        let mut text = scheme.as_bytes().to_vec();
        text.extend(nid);
        text.push(b':');
        text.extend(body);
        text
    })
}

/// The number of cases of each property: `PROPTEST_CASES` when set, 8 under Miri, and 2,000 otherwise.
pub(crate) fn cases() -> u32 {
    env::var("PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(if cfg!(miri) { 8 } else { 2_000 })
}
