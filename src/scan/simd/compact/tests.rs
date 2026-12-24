//! The compact scan accepts exactly the valid URNs of up to 64 bytes, with the layout of the regular scan.

use proptest::prelude::{ProptestConfig, proptest};

use crate::{
    layout::Layout,
    scan::{
        constant::scan as scan_const,
        simd::{compact::scan, tests::masks_table},
        tests::{REJECTED, cases, urn_bytes},
    },
};

/// The compact scan of `text` with the table's masks.
fn compact_scan(text: &[u8]) -> Option<Layout> {
    scan(text, masks_table(text))
}

/// What the compact scan must return: the layout of the regular scan for a valid URN of at most 64 bytes, and
/// `None` for everything else.
fn expected_compact(text: &[u8]) -> Option<Layout> {
    match scan_const(text) {
        Ok(layout) if text.len() <= 64 => Some(layout),
        _ => None,
    }
}

#[test]
fn the_compact_scan_takes_every_valid_case_and_nothing_else() {
    for &(input, _, _) in REJECTED {
        assert_eq!(compact_scan(input.as_bytes()), None, "{input}");
    }
    for text in [
        "urn:ex:a",
        "URN:Ex:a?+r?b?=q?x#f?/",
        "urn:ngsi-ld:Building:store001",
        "urn:example:foo?+res:x?=a=1&b=2#frag",
        "urn:example:a#",
        "urn:example:a#/b?c",
        "urn:ex:a?+?",
        "urn:ex:a?+b?",
        "urn:ex:a?=b?",
        "urn:0123456789abcdef0123456789abcdef:x",
        "urn:ex:0123456789012345678901234567890123456789012345678901234",
        "urn:ex:01234567890123456789012345678901234567890123456789012345",
        "urn:ex:a%41",
        "urn:ex:a?=%41",
        "urn:ex:%4a?+%4A?=%4a#%4a",
        "urn:ex:%4A?+%4a?=%4A#%4A",
        "urn:ex:a%4",
        "urn:ex:a%",
        "urn:ex:a%%41",
        "urn:ex:a#%4g",
        "urn:ex:0123456789012345678901234567890123456789012345678901%41",
        "urn:ex:01234567890123456789012345678901234567890123456789012%4",
        "urn:ex:012345678901234567890123456789012345678901234567890123%",
    ] {
        assert_eq!(compact_scan(text.as_bytes()), expected_compact(text.as_bytes()), "{text}");
    }
}

#[test]
fn the_compact_scan_takes_every_ending_around_64_bytes() {
    for body in 40..=60 {
        for end in ["", "%41", "%4a", "%4", "%", "?+r?", "?=q?", "?=q", "?=", "?", "#", "#?", "#%4a", "#%"] {
            let text = std::format!("urn:ex:{}{end}", "a".repeat(body));
            assert_eq!(compact_scan(text.as_bytes()), expected_compact(text.as_bytes()), "{text}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn the_compact_scan_agrees_with_the_regular_scan(text in urn_bytes(72)) {
        assert_eq!(compact_scan(&text), expected_compact(&text), "{text:?}");
    }
}
