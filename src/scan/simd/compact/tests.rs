//! The scan of a whole URN of every level the host has gives what the `const` scanner gives, and the compact scan
//! accepts exactly the valid URNs of 8 to 64 bytes.

use proptest::prelude::{ProptestConfig, proptest};
use std::{format, vec, vec::Vec};

use crate::{
    error::{Reason, SyntaxError},
    layout::Packed,
    scan::{
        class::{HEX, NID, PATH, is},
        scalar::{nid_table, run_table, tests::CLASSES},
        scan_const,
        simd::{
            compact::{Marks, long_nid, marked, nid as nid_of, start as start_of},
            padded,
            starts,
            tests::{ComponentKernel, Scanner, components, scanners},
        },
        tests::{ACCEPTED, REJECTED, cases, urn_bytes},
    },
};

/// The marks of `text`, at most 64 bytes, by the table.
fn marks_table(text: &[u8]) -> Marks {
    let mask = |marked: fn(u8) -> bool| (0..).zip(text).fold(0, |mask, (at, &byte)| mask | u64::from(marked(byte)) << at);
    Marks {
        outside: mask(|byte| !is(byte, PATH)),
        percent: mask(|byte| byte == b'%'),
        question: mask(|byte| byte == b'?'),
        hex: mask(|byte| is(byte, HEX)),
        lower: mask(|byte| (b'a'..=b'f').contains(&byte)),
    }
}

/// Checks each of `scanners` on `text` against the `const` scanner, the error included, and that the compact scan takes
/// a text of 8 to 64 bytes when it is a URN.
fn check(scanners: &[Scanner], text: &[u8]) {
    let expected = scan_const(text);
    for (name, scan) in scanners {
        let mut fault = SyntaxError::new(0, Reason::NotUrn);
        let found = scan(text, &mut fault).map(Packed::layout).ok_or(fault);
        assert_eq!(found, expected, "{name} {}", text.escape_ascii());
    }
    if text.len() <= 64 {
        let nid = long_nid(text, nid_table(text, text.len().min(4)));
        let compact = nid.and_then(|(nid_len, name)| marked(text, nid_len, name, marks_table(text)));
        assert_eq!(compact.map(Packed::layout), expected.ok(), "compact {}", text.escape_ascii());
    }
}

#[test]
fn every_scan_agrees_on_every_case() {
    let scanners = scanners();
    let inputs = REJECTED.iter().map(|case| case.0).chain(ACCEPTED.iter().map(|case| case.0));
    for input in inputs {
        check(&scanners, input.as_bytes());
    }
}

/// Texts with every component, delimiter and kind of escape, and near misses of each.
const SHAPES: &[&str] = &[
    "",
    "/",
    "a",
    "/b?",
    "?",
    "??",
    "?+",
    "?+r",
    "?+?",
    "?+?=",
    "?+/",
    "?+r?",
    "?+r?=",
    "?+r?=q",
    "?+r?b?=q?x#f?/",
    "?+r?+s?=q?=r?+t",
    "?+r#",
    "?+#",
    "?=",
    "?=q",
    "?=?",
    "?=/",
    "?=#",
    "?=q?",
    "?=q?=r?+s",
    "?=q#",
    "?=q#f?=x?+y",
    "#",
    "##",
    "#?",
    "#f#",
    "#f?+r?=q",
    "%",
    "%4",
    "%41",
    "%4a",
    "%4A",
    "%aF",
    "%4g",
    "%%41",
    "%4%41",
    "%41%4a%4A",
    "%4a?+%4A?=%4A#%4A",
    "%4A?+%4a?=%4A#%4A",
    "%4A?+%4A?=%4a#%4A",
    "%4A?+%4A?=%4A#%4a",
    "%4A?+%4A?=%4A#%4",
    "?+%4a?%4A?=%4A",
    "?=%4",
    "?+%",
    "#%",
];

#[test]
fn every_scan_agrees_on_every_shape_at_every_length() {
    let scanners = scanners();
    for shape in SHAPES {
        for nid in [
            "ex",
            "EX",
            "eX-1",
            "a-b-c-d-e-f",
            "a-b-c-d-e-fg",
            "0123456789abcdef0123456789abcdeF",
            "a",
            "-a",
            "a-",
        ] {
            for before in (0..=64usize).chain([90, 117, 118, 119, 120, 130, 180]) {
                for after in [0, 1, 2, 13, 60] {
                    let text = format!("urn:{nid}:{}{shape}{}", "x".repeat(before), "y".repeat(after));
                    check(&scanners, text.as_bytes());
                }
            }
        }
    }
}

#[test]
fn every_scan_agrees_on_every_shape_in_every_block() {
    let scanners = scanners();
    for first in SHAPES {
        for second in ["", "%4a", "%4A", "%4", "?=q", "?", "#", "\u{1a}"] {
            for before in (40..=140usize).step_by(5) {
                for between in [0, 1, 2, 57, 61, 63, 64] {
                    let text = format!("urn:ex:{}{first}{}{second}", "x".repeat(before), "y".repeat(between));
                    check(&scanners, text.as_bytes());
                    check(&scanners, format!("{text}zz").as_bytes());
                }
            }
        }
    }
}

#[test]
fn every_scan_agrees_on_every_length_of_the_nid() {
    let scanners = scanners();
    for len in 0..=40usize {
        for nss in ["", "a", "/", "?", "#", "abcdefghijklmnopqrstuvwxyz", &"long".repeat(20)] {
            let nid = "n".repeat(len);
            for text in [format!("urn:{nid}:{nss}"), format!("uRn:{nid}"), format!("urn:{nid}{nss}")] {
                check(&scanners, text.as_bytes());
            }
            for at in 0..len {
                for byte in *b"-N_:%\x80" {
                    let mut text = Vec::from(format!("urn:{nid}:{nss}"));
                    text[4 + at] = byte;
                    check(&scanners, &text);
                }
            }
        }
    }
}

#[test]
fn every_scan_agrees_on_every_byte_at_every_place() {
    let scanners = scanners();
    for shape in ["", "%4A", "?+r?=q#f"] {
        for len in (8..=66usize).chain([96, 127, 128, 129, 200]) {
            let Some(filler) = len.checked_sub(7 + shape.len()) else { continue };
            let mut text = vec![b'a'; len];
            text[..7].copy_from_slice(b"urn:ex:");
            text[7 + filler..].copy_from_slice(shape.as_bytes());
            for at in 0..len {
                let kept = text[at];
                for byte in 0..=255u8 {
                    text[at] = byte;
                    check(&scanners, &text);
                }
                text[at] = kept;
            }
        }
    }
}

/// Checks each of `components` on `text` against the table: up to 64 bytes it knows every component whose run reaches
/// the end, and above only one that holds nothing but bytes of `Class::Path`.
fn check_component(components: &[ComponentKernel], text: &[u8]) {
    for class in CLASSES {
        let run = run_table(text, 0, class);
        let expected = if text.len() <= 64 {
            (run.end == text.len()).then_some(run.normal)
        } else {
            text.iter().all(|&byte| is(byte, PATH)).then_some(true)
        };
        for (name, component) in components {
            assert_eq!(component(text, class), expected, "{name} {} in {class:?}", text.escape_ascii());
        }
    }
}

#[test]
fn a_component_alone_agrees_on_every_shape_at_every_length() {
    let components = components();
    for shape in SHAPES {
        for before in 0..=130usize {
            for after in [0, 1, 2, 13] {
                let text = format!("{}{shape}{}", "x".repeat(before), "y".repeat(after));
                if text.len() >= 8 {
                    check_component(&components, text.as_bytes());
                }
            }
        }
    }
}

#[test]
fn a_component_alone_agrees_on_every_byte_at_every_place() {
    let components = components();
    for len in [8, 9, 15, 16, 17, 31, 32, 33, 48, 63, 64, 65, 100, 128, 130] {
        for at in 0..len {
            for byte in 0..=255u8 {
                let mut text = vec![b'a'; len];
                text[at] = byte;
                check_component(&components, &text);
            }
        }
    }
}

#[test]
fn a_text_starts_with_the_scheme_in_any_case() {
    for scheme in ["urn:", "URN:", "uRn:", "urN:"] {
        let start = u32::from_le_bytes(*scheme.as_bytes().first_chunk().unwrap());
        assert_eq!(start_of(format!("{scheme}ex:a").as_bytes()), Some(start), "{scheme}");
    }
    for at in 0..4 {
        for byte in 0..=255u8 {
            let mut text = *b"urn:ex:a";
            let case = text[at] ^ 0x20;
            text[at] = byte;
            assert_eq!(start_of(&text).is_some(), byte == case || byte == b"urn:"[at], "{}", text.escape_ascii());
        }
    }
    assert_eq!(start_of(b"urn"), None);
}

#[test]
fn the_first_window_gives_the_nid_that_the_table_gives() {
    /// The mask of the bytes of `text` from byte 4 to byte 15 that `marked` holds for, with `UNIT` bits per byte.
    fn mask<const UNIT: usize>(text: &[u8], marked: fn(u8) -> bool) -> u64 {
        let window = (0..).zip(&text[4..16]);
        window.fold(0, |mask, (at, &byte)| mask | (u64::from(marked(byte)) * ((1 << UNIT) - 1)) << (UNIT * at))
    }
    let cased = |byte: u8| byte & 0x20 != 0;
    for scheme in ["urn:", "uRn:"] {
        for nid in ["a", "ab", "aB", "Ab", "a-b", "-ab", "ab-", "0123456789a", "0123456789A", "a_b"] {
            for after in [":a", ":/", ";a", ":A", ":"] {
                let end = format!("{scheme}{nid}{after}");
                let text = format!("{end:A<16}");
                // The windows of a text go on after its end where it is short, so the text here has the padding.
                let bytes = text.as_bytes();
                let start = start_of(bytes).unwrap();
                let (stops, stops4) = (mask::<1>(bytes, |byte| !is(byte, NID)), mask::<4>(bytes, |byte| !is(byte, NID)));
                let expected = long_nid(bytes, nid_table(bytes, 4));
                assert_eq!(nid_of::<1>(bytes, start, stops, mask::<1>(bytes, cased)), expected, "{text}");
                assert_eq!(nid_of::<4>(bytes, start, stops4, mask::<4>(bytes, cased)), expected, "{text}");
            }
        }
    }
}

#[test]
fn the_windows_cover_the_text_and_stay_in_it() {
    for len in 16..=64usize {
        let starts = starts(len);
        assert!(starts.iter().all(|start| start + 16 <= len), "{len}");
        assert!((0..len).all(|at| starts.iter().any(|start| (*start..start + 16).contains(&at))), "{len}");
    }
}

#[test]
fn a_short_text_is_padded_after_its_end() {
    for len in 8..=15usize {
        let text: Vec<u8> = (b'a'..).take(len).collect();
        let words = padded(&text).map(u64::to_le_bytes).concat();
        assert_eq!(words[..len], text);
        assert!(words[len..].iter().all(|&byte| byte == b'~'), "{len}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn every_scan_agrees_on_random_urns(text in urn_bytes(96)) {
        check(&scanners(), &text);
        if let Some(component) = text.get(8..).filter(|component| component.len() >= 8) {
            check_component(&components(), component);
        }
    }
}
