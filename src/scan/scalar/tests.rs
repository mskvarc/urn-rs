//! Every skip kernel returns what the table kernel returns, and every run kernel what the table run kernel returns. The
//! checks of the run kernels are shared with the `simd` kernels.

use proptest::prelude::{Just, ProptestConfig, Strategy, any, prop, prop_oneof, proptest};
use std::{vec, vec::Vec};

use crate::scan::{
    Run,
    class::{CLASS, Class},
    scalar::{escape, nid_table, run, run_table, swar, table, tiered},
    tests::cases,
};

/// The classes the kernels skip.
pub(crate) const CLASSES: [Class; 2] = [Class::Path, Class::Query];

/// A run kernel and its name.
pub(crate) type RunKernel = (&'static str, fn(&[u8], usize, Class) -> Run);

/// A byte of `class`, the first one at or after `seed`.
pub(crate) fn member(class: Class, seed: u8) -> u8 {
    (0..=255u8)
        .map(|step| seed.wrapping_add(step))
        .find(|&byte| CLASS[usize::from(byte)] & class.bit() != 0)
        .unwrap_or(b'a')
}

/// Checks every skip kernel against the table kernel on `bytes` from `start`.
fn check(bytes: &[u8], start: usize, class: Class) {
    let expected = table(bytes, start, class);
    assert_eq!(swar(bytes, start, class), expected, "swar {bytes:?} from {start} in {class:?}");
    assert_eq!(tiered(bytes, start, class), expected, "tiered {bytes:?} from {start} in {class:?}");
}

/// Checks each of `kernels` against the table run kernel on `bytes` from `start`.
pub(crate) fn check_runs(kernels: &[RunKernel], bytes: &[u8], start: usize, class: Class) {
    let expected = run_table(bytes, start, class);
    for (name, kernel) in kernels {
        assert_eq!(kernel(bytes, start, class), expected, "{name} {bytes:?} from {start} in {class:?}");
    }
}

/// Checks `kernels` on every text up to 64 bytes of one byte of the class and one other byte, at every place and from
/// the starts around it.
pub(crate) fn check_runs_on_every_stop(kernels: &[RunKernel]) {
    for class in CLASSES {
        let fill = member(class, b'a');
        for len in 0..=64 {
            check_runs(kernels, &vec![fill; len], 0, class);
            for stop in 0..=255u8 {
                for at in 0..len {
                    let at: usize = at;
                    let mut bytes = vec![fill; len];
                    bytes[at] = stop;
                    for start in [0, 1, at.saturating_sub(1), at] {
                        if start <= len {
                            check_runs(kernels, &bytes, start, class);
                        }
                    }
                }
            }
        }
    }
}

/// Checks `kernels` on a text of 1,024 bytes of the class with a stop or an escape at each of the first 200 places, so
/// that one falls in every window of the 64-byte blocks that a wide kernel skips with one test.
pub(crate) fn check_runs_on_every_block(kernels: &[RunKernel]) {
    for class in CLASSES {
        for at in 0..200 {
            for stop in ["#", "%41", "%4a", "%4", "\u{80}"] {
                let mut bytes = vec![member(class, b'a'); 1024];
                bytes[at..at + stop.len()].copy_from_slice(stop.as_bytes());
                for start in [0, 1, 5] {
                    check_runs(kernels, &bytes, start, class);
                }
            }
        }
    }
}

/// The bytes after a `%` that the escape checks try: an upper-case, a lower-case and a decimal digit, a letter that is
/// not hex, a `%`, a delimiter and a byte from `0x80` up.
const AFTER_PERCENT: [u8; 7] = [b'A', b'f', b'7', b'g', b'%', b'?', 0xC3];

/// Checks `kernels` on texts up to 40 bytes that hold one `%` at every place, with every pair of bytes of
/// [`AFTER_PERCENT`] after it, and a `#` after the escape or none, from the starts around it. The texts cross two
/// window boundaries, so an escape is split by each of them.
pub(crate) fn check_runs_on_every_escape(kernels: &[RunKernel]) {
    for class in CLASSES {
        let fill = member(class, b'x');
        for len in 1..=40usize {
            for at in 0..len {
                for first in AFTER_PERCENT {
                    for second in AFTER_PERCENT {
                        let mut bytes = vec![fill; len];
                        bytes[at] = b'%';
                        if let Some(byte) = bytes.get_mut(at + 1) {
                            *byte = first;
                        }
                        if let Some(byte) = bytes.get_mut(at + 2) {
                            *byte = second;
                        }
                        for stop in [None, Some(at + 3), Some(at + 4), Some(len - 1)] {
                            let mut bytes = bytes.clone();
                            if let Some(stop) = stop
                                && stop > at + 2
                                && stop < len
                            {
                                bytes[stop] = b'#';
                            }
                            for start in [0, at.saturating_sub(1), at, at + 1] {
                                if start <= len {
                                    check_runs(kernels, &bytes, start, class);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Checks `kernels` on texts up to 64 bytes of escapes back to back, with upper-case, lower-case and mixed digits,
/// at every phase, so that the last one may be cut short by the end.
pub(crate) fn check_runs_on_chained_escapes(kernels: &[RunKernel]) {
    for class in CLASSES {
        for len in 0..=64usize {
            for phase in 0..3 {
                for digits in [*b"4A", *b"4a", *b"a4", *b"F0"] {
                    let bytes: Vec<u8> = (0..len)
                        .map(|k| match (k + phase) % 3 {
                            0 => b'%',
                            1 => digits[0],
                            _ => digits[1],
                        })
                        .collect();
                    for start in [0, 1, 2, 3] {
                        if start <= len {
                            check_runs(kernels, &bytes, start, class);
                        }
                    }
                }
            }
        }
    }
}

/// Bytes that are mostly in a class, with escapes, so that runs are long and the stops land anywhere.
pub(crate) fn mostly_in_class() -> impl Strategy<Value = Vec<u8>> {
    let byte = prop_oneof![
        20 => any::<u8>().prop_map(|seed| member(Class::Path, seed)),
        2 => any::<u8>().prop_map(|seed| member(Class::Query, seed)),
        2 => Just(b'%'),
        2 => prop::sample::select(b"0123456789ABCDEFabcdef".as_slice()),
        1 => Just(b'?'),
        1 => any::<u8>(),
    ];
    prop::collection::vec(byte, 0..=2048)
}

#[test]
fn the_table_nid_kernel_stops_at_33_bytes_and_reports_the_case() {
    assert_eq!(nid_table(b"urn:ex:a", 4), Run { end: 6, normal: true });
    assert_eq!(nid_table(b"urn:eX:a", 4), Run { end: 6, normal: false });
    assert_eq!(nid_table(&[b'a'; 40], 0), Run { end: 33, normal: true });
    assert_eq!(nid_table(b"ab", 2), Run { end: 2, normal: true });
}

/// The run kernels of this module, checked against the table run kernel.
const RUN_KERNELS: &[RunKernel] = &[("run", run)];

#[test]
fn kernels_agree_on_every_length_stop_byte_and_stop_position() {
    for class in CLASSES {
        let fill = member(class, b'a');
        for len in 0..=64 {
            check(&vec![fill; len], 0, class);
            for stop in 0..=255u8 {
                for at in 0..len {
                    let at: usize = at;
                    let mut bytes = vec![fill; len];
                    bytes[at] = stop;
                    for start in [0, 1, at.saturating_sub(1), at] {
                        if start <= len {
                            check(&bytes, start, class);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn escape_accepts_two_hex_digits_and_reports_their_case() {
    assert_eq!(escape(b"%4A", 0), Some(true));
    assert_eq!(escape(b"%a4", 0), Some(false));
    assert_eq!(escape(b"%4f", 0), Some(false));
    assert_eq!(escape(b"x%4F", 1), Some(true));
    assert_eq!(escape(b"%4", 0), None);
    assert_eq!(escape(b"%4g", 0), None);
    assert_eq!(escape(b"%g4", 0), None);
}

#[test]
fn the_table_run_skips_valid_escapes_and_stops_at_an_invalid_one() {
    assert_eq!(run_table(b"a%41b?", 0, Class::Path), Run { end: 5, normal: true });
    assert_eq!(run_table(b"a%4ab", 0, Class::Path), Run { end: 5, normal: false });
    assert_eq!(run_table(b"a%4Ab%4", 0, Class::Path), Run { end: 5, normal: true });
    assert_eq!(run_table(b"%%41", 0, Class::Path), Run { end: 0, normal: true });
    assert_eq!(run_table(b"a?b", 0, Class::Query), Run { end: 3, normal: true });
}

#[test]
fn run_kernels_agree_on_every_stop() {
    check_runs_on_every_stop(RUN_KERNELS);
}

#[test]
fn run_kernels_agree_on_every_block() {
    check_runs_on_every_block(RUN_KERNELS);
}

#[test]
fn run_kernels_agree_on_every_escape() {
    check_runs_on_every_escape(RUN_KERNELS);
}

#[test]
fn run_kernels_agree_on_chained_escapes() {
    check_runs_on_chained_escapes(RUN_KERNELS);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn kernels_agree_on_random_input(bytes in mostly_in_class(), start in 0usize..64) {
        for class in CLASSES {
            check(&bytes, start.min(bytes.len()), class);
            check_runs(RUN_KERNELS, &bytes, start.min(bytes.len()), class);
        }
    }
}
