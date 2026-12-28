//! The SIMD half of the kernel checks: every SIMD kernel the host supports returns what the table kernel returns, and
//! the nibble tables are exact.

use proptest::prelude::{ProptestConfig, proptest};
use std::{vec, vec::Vec};

use crate::{
    error::SyntaxError,
    scan::{
        Run,
        class::{CLASS, Class, NID, PATH, is},
        scalar::{
            nid_table,
            tests::{
                CLASSES,
                check_runs,
                check_runs_on_chained_escapes,
                check_runs_on_every_block,
                check_runs_on_every_escape,
                check_runs_on_every_stop,
                mostly_in_class,
            },
        },
        simd::{
            compact::Packed,
            escapes::Escapes,
            nibbles::{DIGITS, HEX_DIGIT, IN_NID, LOWER_DIGIT, NID_CASE, UPPER, WHOLE},
        },
        tests::cases,
    },
};

/// A NID kernel and its name.
type NidKernel = (&'static str, fn(&[u8], usize) -> Run);

/// Checks each of `kernels` against the table NID kernel on `bytes` from `start`.
fn check_nids(kernels: &[NidKernel], bytes: &[u8], start: usize) {
    let expected = nid_table(bytes, start);
    for (name, kernel) in kernels {
        assert_eq!(kernel(bytes, start), expected, "{name} {bytes:?} from {start}");
    }
}

/// Checks `kernels` on every text up to 48 bytes of one NID byte and one other byte, at every place or none, from the
/// starts around it. Every byte value stops a lower-case fill, and a few stop the other fills.
fn check_nids_on_every_stop(kernels: &[NidKernel]) {
    let all: Vec<u8> = (0..=255u8).collect();
    for (fill, stops) in [
        (b'a', all.as_slice()),
        (b'Z', b":Az_\x80".as_slice()),
        (b'7', b":-Q".as_slice()),
        (b'-', b":aA".as_slice()),
    ] {
        for len in 0..=48usize {
            for &stop in stops {
                for at in 0..=len {
                    let mut bytes = vec![fill; len];
                    if let Some(byte) = bytes.get_mut(at) {
                        *byte = stop;
                    }
                    for start in [0, 1, 4, at.saturating_sub(1), at] {
                        if start <= len {
                            check_nids(kernels, &bytes, start);
                        }
                    }
                }
            }
        }
    }
}

/// A scan of a whole URN and its name.
pub(crate) type Scanner = (&'static str, fn(&[u8], &mut SyntaxError) -> Option<Packed>);

/// The test of a component alone and its name.
pub(crate) type ComponentKernel = (&'static str, fn(&[u8], Class) -> Option<bool>);

/// The NEON kernels.
#[cfg(target_arch = "aarch64")]
#[expect(unsafe_code, reason = "calls of the NEON kernels, whose feature the build enables")]
pub(crate) mod host {
    use std::{vec, vec::Vec};

    use crate::scan::{
        scalar::tests::RunKernel,
        simd::{
            aarch64,
            neon,
            tests::{ComponentKernel, NidKernel, Scanner},
        },
    };

    /// The run kernels, by name.
    pub(super) fn kernels() -> Vec<RunKernel> {
        // SAFETY: this module is built on `aarch64` only where the build enables NEON.
        vec![("neon", |bytes, start, class| unsafe { aarch64::run(bytes, start, class) })]
    }

    /// The NID kernels, by name.
    pub(super) fn nid_kernels() -> Vec<NidKernel> {
        // SAFETY: as above.
        vec![("neon", |bytes, start| unsafe { aarch64::nid(bytes, start) })]
    }

    /// The scans of a whole URN, by name.
    pub(crate) fn scanners() -> Vec<Scanner> {
        // SAFETY: as above.
        vec![("neon", |bytes, fault| unsafe { neon::whole(bytes, fault) })]
    }

    /// The tests of a component alone, by name.
    pub(crate) fn components() -> Vec<ComponentKernel> {
        // SAFETY: as above.
        vec![("neon", |bytes, class| unsafe { neon::component(bytes, class) })]
    }
}

/// The kernels of each `x86_64` level the host has.
#[cfg(target_arch = "x86_64")]
#[expect(unsafe_code, reason = "calls of the kernels of the levels the host has")]
pub(crate) mod host {
    use std::{vec, vec::Vec};

    use crate::scan::{
        scalar::tests::RunKernel,
        simd::{
            avx2,
            level::Level,
            sse2,
            ssse3,
            tests::{ComponentKernel, NidKernel, Scanner},
            x86_64,
        },
    };

    /// The levels the host has.
    pub(crate) fn levels() -> Vec<Level> {
        let mut levels = vec![Level::Sse2];
        if std::is_x86_feature_detected!("ssse3") {
            levels.push(Level::Ssse3);
        }
        if std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt")
        {
            levels.push(Level::Avx2);
        }
        levels
    }

    /// The run kernels of the levels the host has, by name.
    pub(super) fn kernels() -> Vec<RunKernel> {
        let kernel = |level| -> RunKernel {
            match level {
                // SAFETY: `levels()` holds a level only where the host has its features.
                Level::Sse2 => ("sse2", |bytes, start, class| unsafe { x86_64::sse2(bytes, start, class) }),
                // SAFETY: as above.
                Level::Ssse3 => ("ssse3", |bytes, start, class| unsafe { x86_64::ssse3(bytes, start, class) }),
                // SAFETY: as above.
                Level::Avx2 => ("avx2", |bytes, start, class| unsafe { x86_64::avx2(bytes, start, class) }),
            }
        };
        levels().into_iter().map(kernel).collect()
    }

    /// The NID kernels of the levels the host has, by name.
    pub(super) fn nid_kernels() -> Vec<NidKernel> {
        let kernel = |level| -> NidKernel {
            match level {
                // SAFETY: `levels()` holds a level only where the host has its features.
                Level::Sse2 => ("sse2", |bytes, start| unsafe { x86_64::sse2_nid(bytes, start) }),
                // SAFETY: as above.
                Level::Ssse3 => ("ssse3", |bytes, start| unsafe { x86_64::ssse3_nid(bytes, start) }),
                // SAFETY: as above.
                Level::Avx2 => ("avx2", |bytes, start| unsafe { x86_64::avx2_nid(bytes, start) }),
            }
        };
        levels().into_iter().map(kernel).collect()
    }

    /// The scans of a whole URN of the levels the host has, by name.
    pub(crate) fn scanners() -> Vec<Scanner> {
        let scanner = |level| -> Scanner {
            match level {
                // SAFETY: `levels()` holds a level only where the host has its features.
                Level::Sse2 => ("sse2", |bytes, fault| unsafe { sse2::whole(bytes, fault) }),
                // SAFETY: as above.
                Level::Ssse3 => ("ssse3", |bytes, fault| unsafe { ssse3::whole(bytes, fault) }),
                // SAFETY: as above.
                Level::Avx2 => ("avx2", |bytes, fault| unsafe { avx2::whole(bytes, fault) }),
            }
        };
        levels().into_iter().map(scanner).collect()
    }

    /// The tests of a component alone of the levels the host has, by name.
    pub(crate) fn components() -> Vec<ComponentKernel> {
        let component = |level| -> ComponentKernel {
            match level {
                // SAFETY: `levels()` holds a level only where the host has its features.
                Level::Sse2 => ("sse2", |bytes, class| unsafe { sse2::component(bytes, class) }),
                // SAFETY: as above.
                Level::Ssse3 => ("ssse3", |bytes, class| unsafe { ssse3::component(bytes, class) }),
                // SAFETY: as above.
                Level::Avx2 => ("avx2", |bytes, class| unsafe { avx2::component(bytes, class) }),
            }
        };
        levels().into_iter().map(component).collect()
    }

    #[test]
    fn the_current_level_is_the_highest_the_host_has_with_std_and_the_static_one_without() {
        let expected = if cfg!(feature = "std") {
            levels().into_iter().max().unwrap_or(Level::Sse2)
        } else {
            Level::STATIC
        };
        assert_eq!(Level::current(), expected);
    }
}

pub(crate) use host::{components, scanners};
use host::{kernels, nid_kernels};

#[test]
fn the_nibble_tables_are_exact() {
    for class in CLASSES {
        let tables = class.nibbles();
        for byte in 0..=255u8 {
            let looked_up = tables.low[usize::from(byte & 15)] & tables.high[usize::from(byte >> 4)] != 0;
            assert_eq!(looked_up, CLASS[usize::from(byte)] & class.bit() != 0, "{byte:#04x} in {class:?}");
        }
    }
}

#[test]
fn the_nid_case_tables_are_exact() {
    for byte in 0..=255u8 {
        let found = NID_CASE.low[usize::from(byte & 15)] & NID_CASE.high[usize::from(byte >> 4)];
        assert_eq!(found != 0, CLASS[usize::from(byte)] & NID != 0, "{byte:#04x}");
        assert_eq!(found & UPPER != 0, byte.is_ascii_uppercase(), "{byte:#04x}");
    }
}

#[test]
fn the_whole_tables_are_exact() {
    for byte in 0..=255u8 {
        let found = WHOLE.low[usize::from(byte & 15)] & WHOLE.high[usize::from(byte >> 4)];
        assert_eq!(found != 0, is(byte, PATH), "{byte:#04x}");
        assert_eq!(found & IN_NID != 0, is(byte, NID), "{byte:#04x}");
    }
}

#[test]
fn simd_nid_kernels_agree_on_every_stop() {
    check_nids_on_every_stop(&nid_kernels());
}

#[test]
fn the_digit_tables_are_exact() {
    for byte in 0..=255u8 {
        let found = DIGITS.low[usize::from(byte & 15)] & DIGITS.high[usize::from(byte >> 4)];
        assert_eq!(found & HEX_DIGIT != 0, byte.is_ascii_hexdigit(), "{byte:#04x}");
        assert_eq!(found != 0, byte.is_ascii_hexdigit(), "{byte:#04x}");
        assert_eq!(found & LOWER_DIGIT != 0, (b'a'..=b'f').contains(&byte), "{byte:#04x}");
    }
}

#[cfg(target_arch = "x86_64")]
#[test]
fn the_marks_of_a_text_are_those_from_its_words() {
    use crate::{scan::simd::runtime, words};

    for len in 0..=80usize {
        for at in 0..=len {
            let mut text = vec![b'a'; len];
            if let Some(byte) = text.get_mut(len / 3) {
                *byte = b'=';
            }
            if let Some(byte) = text.get_mut(at) {
                *byte = b'&';
            }
            assert_eq!(runtime::marks(&text, b'&', b'='), words::marks(&text, b'&', b'='), "{len} {at}");
        }
    }
}

#[cfg(target_arch = "aarch64")]
#[test]
fn the_digits_from_zero_are_exact() {
    use crate::scan::simd::nibbles::FROM_ZERO;

    for byte in 0..=255u8 {
        let found = FROM_ZERO.get(usize::from(byte.wrapping_sub(b'0'))).copied().unwrap_or(0);
        assert_eq!(found != 0, byte.is_ascii_hexdigit(), "{byte:#04x}");
        assert_eq!(found & 0x80 != 0, (b'a'..=b'f').contains(&byte), "{byte:#04x}");
    }
}

#[test]
fn an_escape_carries_its_digits_into_the_next_window() {
    // A `%` at byte 15 makes bytes 0 and 1 of the next window digits, and one at byte 14 makes byte 15 and byte 0.
    let mut escapes = Escapes::<1>::new();
    assert_eq!(escapes.window(1 << 15, 1 << 15, 0, 0), Some(64));
    assert_eq!(escapes.carry, 0b11);
    let mut escapes = Escapes::<4>::new();
    assert_eq!(escapes.window(0xF << 56, 0xF << 56, 0xF << 60, 0), Some(64));
    assert_eq!(escapes.carry, 0xF);
    assert_eq!(Escapes::<4>::new().window(0xF << 56, 0xF << 56, 0, 0), None);
}

#[test]
fn simd_kernels_agree_on_every_stop() {
    check_runs_on_every_stop(&kernels());
}

#[test]
fn simd_kernels_agree_on_every_block() {
    check_runs_on_every_block(&kernels());
}

#[test]
fn simd_kernels_agree_on_every_escape() {
    check_runs_on_every_escape(&kernels());
}

#[test]
fn simd_kernels_agree_on_chained_escapes() {
    check_runs_on_chained_escapes(&kernels());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn simd_kernels_agree_on_random_input(bytes in mostly_in_class(), start in 0usize..64) {
        let start = start.min(bytes.len());
        for class in CLASSES {
            check_runs(&kernels(), &bytes, start, class);
        }
        check_nids(&nid_kernels(), &bytes, start);
    }
}
