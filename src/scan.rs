//! The scanner of the RFC 8141 section 2 grammar, one pass over the text.
//!
//! The scanner has one function per component and [`scan`](constant::scan), which runs them in order and records the
//! [`Layout`](crate::layout::Layout). A run kernel skips each component's bytes and valid escapes, and the scanner looks
//! at a byte only where the kernel stops: a delimiter ends the component, a `%` there starts an escape without two hex
//! digits, and anything else is the error. The same pass records which parts are already in normal form.
//!
//! `scanner!` writes one instance of the scanner per set of kernels, and every instance returns the same result on
//! every input:
//!
//! - [`constant`] is a `const fn` instance with the kernels of [`scalar`], for the `parse_const` functions and the
//!   literal macros;
//! - `neon` on little-endian `aarch64`, and `sse2`, `ssse3` and `avx2` on `x86_64`, live in `simd` with their kernels.
//!   Those with a mask kernel first try the compact scan on a whole URN of 16 to 64 bytes, and run the scanner where
//!   that returns nothing.
//!
//! [`runtime`] runs the instance of the CPU, or the `const` one in a build without `simd`, for `parse` and the
//! component `parse` functions.
#![expect(
    clippy::indexing_slicing,
    reason = "`get` is not `const`, and each index is the scanner's position, checked against the length before it"
)]

use crate::{
    error::{Component, Reason, SyntaxError},
    layout::{position, too_long},
};

mod class;
mod scalar;

/// `?` of `result`, for `const fn`s, which cannot use the operator.
macro_rules! tri {
    ($result:expr) => {
        match $result {
            Ok(value) => value,
            Err(error) => return Err(error),
        }
    };
}

/// What a run kernel, a NID kernel or the compact scan found: where the run ends, and whether it is in normal form.
///
/// A run kernel skips the bytes of a class and the valid escapes between them. It stops at the first byte that is
/// neither, or at the end of the text. A `%` there starts an escape without two hex digits after it. A NID kernel skips
/// up to 33 bytes of [`NID`](class::NID).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    /// The index of the first byte at or after the start that is neither in the class nor part of a valid escape, or
    /// the length of the text. For a NID, the index after its bytes.
    pub(crate) end: usize,
    /// Whether every escape before `end` has upper-case hex digits. For a NID, whether it is in lower case.
    pub(crate) normal: bool,
}

/// What a component function found: where the component ends, and whether it is already in normal form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scanned {
    /// The index of the byte after the component.
    pub(crate) end: usize,
    /// Whether the component is in normal form: a NID in lower case, or escapes with upper-case hex digits.
    pub(crate) normal: bool,
}

/// What may follow a NID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NidEnd {
    /// The `:` before the NSS, or the end of the text, which the caller reports.
    Colon,
    /// Only the end of the text, for a NID parsed alone.
    Whole,
}

/// The error at `at` with `reason`.
const fn error(at: usize, reason: Reason) -> SyntaxError {
    SyntaxError::new(position(at), reason)
}

/// The error for the character at `at`, which `component` may not hold there: [`Reason::NotAscii`] from `0x80` up and
/// [`Reason::InvalidCharacter`] below.
#[cold]
const fn unexpected(bytes: &[u8], at: usize, component: Component) -> SyntaxError {
    let byte = bytes[at];
    if byte < 0x80 {
        error(
            at,
            Reason::InvalidCharacter {
                character: byte as char,
                component,
            },
        )
    } else {
        error(
            at,
            Reason::NotAscii {
                character: char_at(bytes, at),
                component,
            },
        )
    }
}

/// The non-ASCII character that starts at `at` in UTF-8 text. The error paths decode it, and nothing else does.
const fn char_at(bytes: &[u8], at: usize) -> char {
    let lead = bytes[at];
    let (len, mut code) = match lead {
        0xC0..=0xDF => (2, (lead & 0x1F) as u32),
        0xE0..=0xEF => (3, (lead & 0x0F) as u32),
        _ => (4, (lead & 0x07) as u32),
    };
    let mut k = 1;
    while k < len && at + k < bytes.len() {
        code = (code << 6) | (bytes[at + k] & 0x3F) as u32;
        k += 1;
    }
    match char::from_u32(code) {
        Some(character) => character,
        None => char::REPLACEMENT_CHARACTER,
    }
}

/// Whether the text starts with `urn:` in any case, and if so whether `urn` is in lower case, its normal form.
const fn scheme(bytes: &[u8]) -> Option<bool> {
    if bytes.len() < 4 || bytes[0] | 0x20 != b'u' || bytes[1] | 0x20 != b'r' || bytes[2] | 0x20 != b'n' || bytes[3] != b':' {
        None
    } else {
        Some(bytes[0] == b'u' && bytes[1] == b'r' && bytes[2] == b'n')
    }
}

/// Whether the NID of `len` bytes from `start` is `urn` in any case, which RFC 2141 section 2.1 reserves.
const fn reserved(bytes: &[u8], start: usize, len: usize) -> bool {
    len == 3 && bytes[start] | 0x20 == b'u' && bytes[start + 1] | 0x20 == b'r' && bytes[start + 2] | 0x20 == b'n'
}

/// Whether `bytes[at]` is `?` and `next` follows it.
const fn question(bytes: &[u8], at: usize, next: u8) -> bool {
    at + 1 < bytes.len() && bytes[at] == b'?' && bytes[at + 1] == next
}

/// Checks the NID from `start` that a NID kernel found, `run`, followed by what `end` allows. The checks run in a fixed
/// order, which also sets which error wins: a 33rd NID byte, then the byte after the NID, then the length, the hyphens
/// and the reserved NID `urn`.
const fn nid(bytes: &[u8], start: usize, end: NidEnd, run: Run) -> Result<Scanned, SyntaxError> {
    let i = run.end;
    let len = i - start;
    if len == 33 {
        return Err(error(start, Reason::NidLength));
    }
    if i < bytes.len() {
        let allowed = match end {
            NidEnd::Colon => bytes[i] == b':',
            NidEnd::Whole => false,
        };
        if !allowed {
            return Err(unexpected(bytes, i, Component::Nid));
        }
    }
    if len < 2 {
        return Err(error(start, Reason::NidLength));
    }
    if bytes[start] == b'-' {
        return Err(error(start, Reason::NidHyphen));
    }
    if bytes[i - 1] == b'-' {
        return Err(error(i - 1, Reason::NidHyphen));
    }
    if reserved(bytes, start, len) {
        return Err(error(start, Reason::ReservedNid));
    }
    Ok(Scanned { end: i, normal: run.normal })
}

/// Writes one instance of the scanner, with `$nid` as the NID kernel, `$run` as the run kernel, `$masks`, if given, as
/// the mask kernel of the compact scan, and `$($qualifier)*` in front of every `fn` and `$(#[$function])*` on it.
macro_rules! scanner {
    (
        $(#[$attribute:meta])* mod $name:ident,
        [$($qualifier:tt)*],
        [$(#[$function:meta])*],
        $(masks = $masks:path,)?
        nid = $nid:path,
        run = $run:path
    ) => {
        $(#[$attribute])*
        pub(crate) mod $name {
            use crate::{
                error::{Component, Reason, SyntaxError},
                layout::{Flags, Layout, too_long},
                scan::{NidEnd, Scanned, class::Class, error, nid, question, scheme, unexpected},
            };

            /// Scans the NSS from `start` to `?+`, `?=`, `#` or the end. It must not be empty or start with `/`, and a
            /// `?` that starts neither `?+` nor `?=` is an error.
            #[inline]
            $(#[$function])*
            pub(crate) $($qualifier)* fn nss(bytes: &[u8], start: usize) -> Result<Scanned, SyntaxError> {
                if start == bytes.len() || bytes[start] == b'?' || bytes[start] == b'#' {
                    return Err(error(start, Reason::Empty { component: Component::Nss }));
                }
                if bytes[start] == b'/' {
                    return Err(error(start, Reason::LeadingCharacter { character: '/', component: Component::Nss }));
                }
                let run = $run(bytes, start, Class::Path);
                let i = run.end;
                if i < bytes.len() {
                    match bytes[i] {
                        b'%' => return Err(error(i, Reason::InvalidPercentEncoding { component: Component::Nss })),
                        b'?' if question(bytes, i, b'+') || question(bytes, i, b'=') => {}
                        b'?' => return Err(error(i, Reason::BareQuestionMark)),
                        b'#' => {}
                        _ => return Err(unexpected(bytes, i, Component::Nss)),
                    }
                }
                Ok(Scanned { end: i, normal: run.normal })
            }

            /// Scans the r-component from `start` to `?=`, `#` or the end. It must not be empty or start with `/` or
            /// `?`, and a `?` that does not start `?=` is data.
            #[inline]
            $(#[$function])*
            pub(crate) $($qualifier)* fn r_component(bytes: &[u8], start: usize) -> Result<Scanned, SyntaxError> {
                if start == bytes.len() || bytes[start] == b'#' || question(bytes, start, b'=') {
                    return Err(error(start, Reason::Empty { component: Component::RComponent }));
                }
                if bytes[start] == b'/' || bytes[start] == b'?' {
                    let character = bytes[start] as char;
                    return Err(error(start, Reason::LeadingCharacter { character, component: Component::RComponent }));
                }
                let mut normal = true;
                let mut i = start;
                loop {
                    let run = $run(bytes, i, Class::Path);
                    normal = normal && run.normal;
                    i = run.end;
                    if i == bytes.len() {
                        break;
                    }
                    match bytes[i] {
                        b'%' => return Err(error(i, Reason::InvalidPercentEncoding { component: Component::RComponent })),
                        b'?' if question(bytes, i, b'=') => break,
                        b'?' => i += 1,
                        b'#' => break,
                        _ => return Err(unexpected(bytes, i, Component::RComponent)),
                    }
                }
                Ok(Scanned { end: i, normal })
            }

            /// Scans the q-component from `start` to `#` or the end. It must not be empty or start with `/` or `?`.
            #[inline]
            $(#[$function])*
            pub(crate) $($qualifier)* fn q_component(bytes: &[u8], start: usize) -> Result<Scanned, SyntaxError> {
                if start == bytes.len() || bytes[start] == b'#' {
                    return Err(error(start, Reason::Empty { component: Component::QComponent }));
                }
                if bytes[start] == b'/' || bytes[start] == b'?' {
                    let character = bytes[start] as char;
                    return Err(error(start, Reason::LeadingCharacter { character, component: Component::QComponent }));
                }
                tail(bytes, start, Component::QComponent)
            }

            /// Scans the f-component from `start` to the end. It may be empty.
            #[inline]
            $(#[$function])*
            pub(crate) $($qualifier)* fn f_component(bytes: &[u8], start: usize) -> Result<Scanned, SyntaxError> {
                tail(bytes, start, Component::FComponent)
            }

            /// Scans bytes of [`Class::Query`] and escapes from `start` to the end, or to `#` in a q-component.
            #[inline]
            $(#[$function])*
            $($qualifier)* fn tail(bytes: &[u8], start: usize, component: Component) -> Result<Scanned, SyntaxError> {
                let run = $run(bytes, start, Class::Query);
                let i = run.end;
                if i < bytes.len() {
                    match bytes[i] {
                        b'%' => return Err(error(i, Reason::InvalidPercentEncoding { component })),
                        b'#' if matches!(component, Component::QComponent) => {}
                        _ => return Err(unexpected(bytes, i, component)),
                    }
                }
                Ok(Scanned { end: i, normal: run.normal })
            }

            /// Scans a whole URN and records its layout. It is not `#[inline]`, so this crate compiles the scanner once,
            /// and not each crate that parses.
            $(#[$function])*
            pub(crate) $($qualifier)* fn scan(bytes: &[u8]) -> Result<Layout, SyntaxError> {
                let len = bytes.len();
                $(
                    if (16..=64).contains(&len) && let Some(layout) = super::compact::scan(bytes, $masks(bytes)) {
                        return Ok(layout);
                    }
                )?
                if too_long(len) {
                    return Err(error(0, Reason::TooLong));
                }
                let Some(lowercase) = scheme(bytes) else {
                    return Err(error(0, Reason::NotUrn));
                };
                let nid = tri!(nid(bytes, 4, NidEnd::Colon, $nid(bytes, 4)));
                if nid.end == len {
                    return Err(error(nid.end, Reason::MissingNss));
                }
                let nss = tri!(nss(bytes, nid.end + 1));
                let mut flags = Flags::when(lowercase, Flags::SCHEME)
                    .with(Flags::when(nid.normal, Flags::NID))
                    .with(Flags::when(nss.normal, Flags::NSS));
                let mut end = nss.end;
                let r_end = if question(bytes, end, b'+') {
                    let r = tri!(r_component(bytes, end + 2));
                    flags = flags.with(Flags::when(r.normal, Flags::R));
                    r.end
                } else {
                    flags = flags.with(Flags::R);
                    end
                };
                end = r_end;
                let q_end = if question(bytes, end, b'=') {
                    let q = tri!(q_component(bytes, end + 2));
                    flags = flags.with(Flags::when(q.normal, Flags::Q));
                    q.end
                } else {
                    flags = flags.with(Flags::Q);
                    end
                };
                if q_end < len {
                    let f = tri!(f_component(bytes, q_end + 1));
                    flags = flags.with(Flags::when(f.normal, Flags::F));
                } else {
                    flags = flags.with(Flags::F);
                }
                Ok(Layout::new(nid.end - 4, nss.end, r_end, q_end, flags))
            }
        }
    };
}

scanner!(
    /// The `const` instance of the scanner, whose kernels are [`scalar::nid_table`] and [`scalar::run`], SWAR between
    /// escapes. The `parse_const` functions, the literal macros and the run-time scanner of a build without `simd` run
    /// it.
    mod constant, [const], [], nid = super::scalar::nid_table, run = super::scalar::run
);

/// Builds the items of the first block under the condition, and those of the second otherwise.
macro_rules! cfg_if {
    (if #[cfg $condition:tt] { $($with:item)* } else { $($without:item)* }) => {
        $(#[cfg $condition] $with)*
        $(#[cfg(not $condition)] $without)*
    };
}

// The SIMD kernels, and the scanner instances that run them: on little-endian `aarch64` with NEON and on `x86_64` with
// SSE2, but not under Miri or with `--cfg urn_rs_scalar`. The modules of `simd` rely on this condition and test only
// the architecture. It stands here and once more below, because `cargo mutants` does not see a module that a macro
// declares.
#[cfg(all(
    not(any(miri, urn_rs_scalar)),
    any(
        all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"),
        all(target_arch = "x86_64", target_feature = "sse2")
    )
))]
mod simd;

cfg_if! {
    if #[cfg(all(
        not(any(miri, urn_rs_scalar)),
        any(all(target_arch = "aarch64", target_feature = "neon", target_endian = "little"), all(target_arch = "x86_64", target_feature = "sse2"))
    ))] {
        /// The run-time scanner: the instance of the CPU.
        pub(crate) use self::simd::runtime;
    } else {
        /// The run-time scanner: the `const` instance.
        pub(crate) use self::constant as runtime;
        /// The table run kernel counts as used here: only the SIMD kernels and the tests run it.
        const _: fn(&[u8], usize, class::Class) -> Run = scalar::run_table;
    }
}

/// The check of a component parsed alone that nothing follows the component's own end.
const fn whole(bytes: &[u8], scanned: Result<Scanned, SyntaxError>, component: Component) -> Result<bool, SyntaxError> {
    let scanned = tri!(scanned);
    if scanned.end < bytes.len() {
        Err(unexpected(bytes, scanned.end, component))
    } else {
        Ok(scanned.normal)
    }
}

/// The length check of a component parsed alone.
const fn fits(bytes: &[u8]) -> Result<&[u8], SyntaxError> {
    if too_long(bytes.len()) { Err(error(0, Reason::TooLong)) } else { Ok(bytes) }
}

/// Parses a NID alone, at compile time or at run time. It returns whether the NID is in lower case.
pub(crate) const fn parse_nid(text: &str) -> Result<bool, SyntaxError> {
    let bytes = text.as_bytes();
    match nid(bytes, 0, NidEnd::Whole, scalar::nid_table(bytes, 0)) {
        Ok(scanned) => Ok(scanned.normal),
        Err(error) => Err(error),
    }
}

/// Parses an NSS alone. It returns whether its escapes have upper-case hex digits.
pub(crate) fn parse_nss(text: &str) -> Result<bool, SyntaxError> {
    let bytes = fits(text.as_bytes())?;
    whole(bytes, runtime::nss(bytes, 0), Component::Nss)
}

/// Parses an NSS alone in a constant evaluation, as [`parse_nss`] does at run time.
pub(crate) const fn parse_nss_const(text: &str) -> Result<bool, SyntaxError> {
    let bytes = tri!(fits(text.as_bytes()));
    whole(bytes, constant::nss(bytes, 0), Component::Nss)
}

/// Parses an r-component alone. It returns whether its escapes have upper-case hex digits.
pub(crate) fn parse_r_component(text: &str) -> Result<bool, SyntaxError> {
    let bytes = fits(text.as_bytes())?;
    whole(bytes, runtime::r_component(bytes, 0), Component::RComponent)
}

/// Parses an r-component alone in a constant evaluation, as [`parse_r_component`] does at run time.
pub(crate) const fn parse_r_component_const(text: &str) -> Result<bool, SyntaxError> {
    let bytes = tri!(fits(text.as_bytes()));
    whole(bytes, constant::r_component(bytes, 0), Component::RComponent)
}

/// Parses a q-component alone. It returns whether its escapes have upper-case hex digits.
pub(crate) fn parse_q_component(text: &str) -> Result<bool, SyntaxError> {
    let bytes = fits(text.as_bytes())?;
    whole(bytes, runtime::q_component(bytes, 0), Component::QComponent)
}

/// Parses a q-component alone in a constant evaluation, as [`parse_q_component`] does at run time.
pub(crate) const fn parse_q_component_const(text: &str) -> Result<bool, SyntaxError> {
    let bytes = tri!(fits(text.as_bytes()));
    whole(bytes, constant::q_component(bytes, 0), Component::QComponent)
}

/// Parses an f-component alone. It returns whether its escapes have upper-case hex digits.
pub(crate) fn parse_f_component(text: &str) -> Result<bool, SyntaxError> {
    let bytes = fits(text.as_bytes())?;
    whole(bytes, runtime::f_component(bytes, 0), Component::FComponent)
}

/// Parses an f-component alone in a constant evaluation, as [`parse_f_component`] does at run time.
pub(crate) const fn parse_f_component_const(text: &str) -> Result<bool, SyntaxError> {
    let bytes = tri!(fits(text.as_bytes()));
    whole(bytes, constant::f_component(bytes, 0), Component::FComponent)
}

#[cfg(test)]
mod tests;
