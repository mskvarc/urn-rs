//! The scanner of the RFC 8141 section 2 grammar, one pass over the text.
//!
//! The scanner has one function per component, and [`scan_with`](constant::scan_with) runs them in order and records the
//! [`Layout`]. A run kernel skips each component's bytes and valid escapes, and the scanner looks
//! at a byte only where the kernel stops: a delimiter ends the component, a `%` there starts an escape without two hex
//! digits, and anything else is the error. The same pass records which parts are already in normal form.
//!
//! `scanner!` writes one instance of the scanner per set of kernels, and every instance returns the same result on
//! every input:
//!
//! - [`constant`] is a `const fn` instance with the kernels of [`scalar`], for the `parse_const` functions and the
//!   literal macros;
//! - `neon` on little-endian `aarch64`, and `sse2`, `ssse3` and `avx2` on `x86_64`, live in `simd` with their kernels.
//!   A whole URN first goes through the compact scan of the last two and of `neon`, and their scanner takes what that
//!   does not settle.
//!
//! [`runtime`] runs the instance of the CPU, or the `const` one in a build without `simd`, for `parse` and the
//! component `parse` functions.
#![expect(
    clippy::indexing_slicing,
    reason = "`get` is not `const`, and each index is the scanner's position, checked against the length before it"
)]

use crate::{
    error::{Component, Reason, SyntaxError},
    layout::{Layout, position, too_long},
    scan::class::Class,
};

mod class;
mod scalar;

/// `?` of an `Option`, for `const fn`s, which cannot use the operator.
macro_rules! tri {
    ($option:expr) => {
        match $option {
            Some(value) => value,
            None => return None,
        }
    };
}

/// Writes the error to `$fault`, a `&mut SyntaxError`, and ends the function with `None`.
///
/// The functions of the scanner give what they find in registers, and an error by this way through memory, which only
/// rejected text pays for.
macro_rules! reject {
    ($fault:ident = $error:expr) => {{
        *$fault = $error;
        return None;
    }};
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

/// `urn:` as a little-endian word.
const URN: u32 = u32::from_le_bytes(*b"urn:");

/// Whether the text starts with `urn:` in any case, and if so whether `urn` is in lower case, its normal form.
#[inline]
const fn scheme(bytes: &[u8]) -> Option<bool> {
    let start = u32::from_le_bytes(*tri!(bytes.first_chunk()));
    let cased = start | u32::from_le_bytes([0x20, 0x20, 0x20, 0]);
    if cased == URN { Some(start == URN) } else { None }
}

/// Whether `bytes[at]` is `?` and `next` follows it.
const fn question(bytes: &[u8], at: usize, next: u8) -> bool {
    at + 1 < bytes.len() && bytes[at] == b'?' && bytes[at + 1] == next
}

/// Checks the NID from `start` that a NID kernel found, `run`, followed by what `end` allows. The checks run in a fixed
/// order, which also sets which error wins: a 33rd NID byte, then the byte after the NID, then the length and the
/// hyphens.
#[inline]
const fn nid(bytes: &[u8], start: usize, end: NidEnd, run: Run, fault: &mut SyntaxError) -> Option<Scanned> {
    let i = run.end;
    let len = i - start;
    if len == 33 {
        reject!(fault = error(start, Reason::NidLength));
    }
    if i < bytes.len() {
        let allowed = match end {
            NidEnd::Colon => bytes[i] == b':',
            NidEnd::Whole => false,
        };
        if !allowed {
            reject!(fault = unexpected(bytes, i, Component::Nid));
        }
    }
    if len < 2 {
        reject!(fault = error(start, Reason::NidLength));
    }
    if bytes[start] == b'-' {
        reject!(fault = error(start, Reason::NidHyphen));
    }
    if bytes[i - 1] == b'-' {
        reject!(fault = error(i - 1, Reason::NidHyphen));
    }
    Some(Scanned { end: i, normal: run.normal })
}

/// Writes one instance of the scanner, with `$nid` as the NID kernel, `$run` as the run kernel, `$($qualifier)*` in front
/// of every `fn` and `$(#[$function])*` on it, and with the items after them, which a SIMD instance adds.
macro_rules! scanner {
    (
        $(#[$attribute:meta])* mod $name:ident,
        [$($qualifier:tt)*],
        [$(#[$function:meta])*],
        nid = $nid:path,
        run = $run:path
        $(; $($item:item)*)?
    ) => {
        $(#[$attribute])*
        pub(crate) mod $name {
            use crate::{
                error::{Component, Reason, SyntaxError},
                layout::{Flags, Layout, too_long},
                scan::{NidEnd, Run, Scanned, class::Class, error, nid, question, scheme, unexpected},
            };

            /// Scans the NSS from `start` to `?+`, `?=`, `#` or the end. It must not be empty or start with `/`, and a
            /// `?` that starts neither `?+` nor `?=` is an error.
            #[inline]
            $(#[$function])*
            pub(crate) $($qualifier)* fn nss(bytes: &[u8], start: usize, fault: &mut SyntaxError) -> Option<Scanned> {
                nss_of(bytes, start, $run(bytes, start, Class::Path), fault)
            }

            /// Scans the NSS from `start`, as [`nss`] does, given what the run kernel finds from there.
            #[inline]
            $(#[$function])*
            $($qualifier)* fn nss_of(bytes: &[u8], start: usize, run: Run, fault: &mut SyntaxError) -> Option<Scanned> {
                if start == bytes.len() || bytes[start] == b'?' || bytes[start] == b'#' {
                    reject!(fault = error(start, Reason::Empty { component: Component::Nss }));
                }
                if bytes[start] == b'/' {
                    reject!(fault = error(start, Reason::LeadingCharacter { character: '/', component: Component::Nss }));
                }
                let i = run.end;
                if i < bytes.len() {
                    match bytes[i] {
                        b'%' => reject!(fault = error(i, Reason::InvalidPercentEncoding { component: Component::Nss })),
                        b'?' if question(bytes, i, b'+') || question(bytes, i, b'=') => {}
                        b'?' => reject!(fault = error(i, Reason::BareQuestionMark)),
                        b'#' => {}
                        _ => reject!(fault = unexpected(bytes, i, Component::Nss)),
                    }
                }
                Some(Scanned { end: i, normal: run.normal })
            }

            /// Scans the r-component from `start` to `?=`, `#` or the end. It must not be empty or start with `/` or
            /// `?`, and a `?` that does not start `?=` is data.
            #[inline]
            $(#[$function])*
            pub(crate) $($qualifier)* fn r_component(bytes: &[u8], start: usize, fault: &mut SyntaxError) -> Option<Scanned> {
                if start == bytes.len() || bytes[start] == b'#' || question(bytes, start, b'=') {
                    reject!(fault = error(start, Reason::Empty { component: Component::RComponent }));
                }
                if bytes[start] == b'/' || bytes[start] == b'?' {
                    let character = bytes[start] as char;
                    reject!(fault = error(start, Reason::LeadingCharacter { character, component: Component::RComponent }));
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
                        b'%' => reject!(fault = error(i, Reason::InvalidPercentEncoding { component: Component::RComponent })),
                        b'?' if question(bytes, i, b'=') => break,
                        b'?' => i += 1,
                        b'#' => break,
                        _ => reject!(fault = unexpected(bytes, i, Component::RComponent)),
                    }
                }
                Some(Scanned { end: i, normal })
            }

            /// Scans the q-component from `start` to `#` or the end. It must not be empty or start with `/` or `?`.
            #[inline]
            $(#[$function])*
            pub(crate) $($qualifier)* fn q_component(bytes: &[u8], start: usize, fault: &mut SyntaxError) -> Option<Scanned> {
                if start == bytes.len() || bytes[start] == b'#' {
                    reject!(fault = error(start, Reason::Empty { component: Component::QComponent }));
                }
                if bytes[start] == b'/' || bytes[start] == b'?' {
                    let character = bytes[start] as char;
                    reject!(fault = error(start, Reason::LeadingCharacter { character, component: Component::QComponent }));
                }
                tail(bytes, start, Component::QComponent, fault)
            }

            /// Scans the f-component from `start` to the end. It may be empty.
            #[inline]
            $(#[$function])*
            pub(crate) $($qualifier)* fn f_component(bytes: &[u8], start: usize, fault: &mut SyntaxError) -> Option<Scanned> {
                tail(bytes, start, Component::FComponent, fault)
            }

            /// Scans bytes of [`Class::Query`] and escapes from `start` to the end, or to `#` in a q-component.
            #[inline]
            $(#[$function])*
            $($qualifier)* fn tail(bytes: &[u8], start: usize, component: Component, fault: &mut SyntaxError) -> Option<Scanned> {
                let run = $run(bytes, start, Class::Query);
                let i = run.end;
                if i < bytes.len() {
                    match bytes[i] {
                        b'%' => reject!(fault = error(i, Reason::InvalidPercentEncoding { component })),
                        b'#' if matches!(component, Component::QComponent) => {}
                        _ => reject!(fault = unexpected(bytes, i, component)),
                    }
                }
                Some(Scanned { end: i, normal: run.normal })
            }

            /// Scans the components from the NSS on and records the layout of the URN. The NID, `nid_len` bytes long, is
            /// followed by its `:`, and `name` holds the flags of the scheme and the NID. `nss` is what the run kernel
            /// finds from the byte after that `:`.
            #[inline]
            $(#[$function])*
            pub(crate) $($qualifier)* fn components(
                bytes: &[u8],
                nid_len: usize,
                name: Flags,
                nss: Run,
                fault: &mut SyntaxError,
            ) -> Option<Layout> {
                let len = bytes.len();
                let nss = tri!(nss_of(bytes, nid_len + 5, nss, fault));
                let mut flags = name.with(Flags::when(nss.normal, Flags::NSS));
                let mut end = nss.end;
                let r_end = if question(bytes, end, b'+') {
                    let r = tri!(r_component(bytes, end + 2, fault));
                    flags = flags.with(Flags::when(r.normal, Flags::R));
                    r.end
                } else {
                    flags = flags.with(Flags::R);
                    end
                };
                end = r_end;
                let q_end = if question(bytes, end, b'=') {
                    let q = tri!(q_component(bytes, end + 2, fault));
                    flags = flags.with(Flags::when(q.normal, Flags::Q));
                    q.end
                } else {
                    flags = flags.with(Flags::Q);
                    end
                };
                if q_end < len {
                    let f = tri!(f_component(bytes, q_end + 1, fault));
                    flags = flags.with(Flags::when(f.normal, Flags::F));
                } else {
                    flags = flags.with(Flags::F);
                }
                Some(Layout::new(nid_len, nss.end, r_end, q_end, flags))
            }

            /// Scans a whole URN and records its layout, or writes the error to `fault`, which the caller sets to
            /// [`Reason::NotUrn`].
            #[inline]
            $(#[$function])*
            pub(crate) $($qualifier)* fn scan_with(bytes: &[u8], fault: &mut SyntaxError) -> Option<Layout> {
                let len = bytes.len();
                if too_long(len) {
                    reject!(fault = error(0, Reason::TooLong));
                }
                let lowercase = tri!(scheme(bytes));
                let nid = tri!(nid(bytes, 4, NidEnd::Colon, $nid(bytes, 4), fault));
                if nid.end == len {
                    reject!(fault = error(nid.end, Reason::MissingNss));
                }
                let name = Flags::when(lowercase, Flags::SCHEME).with(Flags::when(nid.normal, Flags::NID));
                components(bytes, nid.end - 4, name, $run(bytes, nid.end + 1, Class::Path), fault)
            }

            $($($item)*)?
        }
    };
}

scanner!(
    /// The `const` instance of the scanner, whose kernels are [`scalar::nid_table`] and [`scalar::run`], SWAR between
    /// escapes. The `parse_const` functions, the literal macros and the run-time scanner of a build without `simd` run
    /// it.
    mod constant, [const], [], nid = super::scalar::nid_table, run = super::scalar::run
);

/// Scans a whole URN with the `const` instance and records its layout.
pub(crate) const fn scan_const(bytes: &[u8]) -> Result<Layout, SyntaxError> {
    let mut fault = error(0, Reason::NotUrn);
    match constant::scan_with(bytes, &mut fault) {
        Some(layout) => Ok(layout),
        None => Err(fault),
    }
}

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
        pub(crate) mod runtime {
            pub(crate) use crate::words::marks;
            pub(crate) use crate::scan::{
                constant::{f_component, nss, q_component, r_component},
                scan_const as scan,
            };
            use crate::scan::class::Class;

            /// Whether the escapes of a component have upper-case hex digits, which this scanner does not know without a
            /// scan.
            pub(crate) const fn component(_bytes: &[u8], _class: Class) -> Option<bool> {
                None
            }
        }
        /// The table run kernel counts as used here: only the SIMD kernels and the tests run it.
        const _: fn(&[u8], usize, Class) -> Run = scalar::run_table;
    }
}

/// Parses a component alone with `$scan`, whose component is `$component`: the length of the text, then the scan, then
/// that nothing follows the component's own end. It returns whether the component is in normal form.
macro_rules! alone {
    ($text:ident, $component:expr, $scan:path) => {{
        let bytes = $text.as_bytes();
        if too_long(bytes.len()) {
            return Err(error(0, Reason::TooLong));
        }
        let mut fault = error(0, Reason::NotUrn);
        match $scan(bytes, 0, &mut fault) {
            Some(scanned) if scanned.end == bytes.len() => Ok(scanned.normal),
            Some(scanned) => Err(unexpected(bytes, scanned.end, $component)),
            None => Err(fault),
        }
    }};
}

/// Parses a NID alone, at compile time or at run time. It returns whether the NID is in lower case.
pub(crate) const fn parse_nid(text: &str) -> Result<bool, SyntaxError> {
    let bytes = text.as_bytes();
    let mut fault = error(0, Reason::NidLength);
    match nid(bytes, 0, NidEnd::Whole, scalar::nid_table(bytes, 0), &mut fault) {
        Some(scanned) => Ok(scanned.normal),
        None => Err(fault),
    }
}

/// Whether the escapes of the component `text` have upper-case hex digits, where a test of all its bytes at once settles
/// it: every byte is in `class` or in a valid escape, and the first one is neither `/` nor `?`, which three of the four
/// components may not start with. It is `None` where that is not so, and for text below 8 bytes.
#[inline]
fn settled(text: &str, class: Class) -> Option<bool> {
    let bytes = text.as_bytes();
    let starts = bytes.first().is_some_and(|first| !matches!(first, b'/' | b'?'));
    if starts && bytes.len() >= 8 && !too_long(bytes.len()) {
        runtime::component(bytes, class)
    } else {
        None
    }
}

/// Parses an NSS alone. It returns whether its escapes have upper-case hex digits.
pub(crate) fn parse_nss(text: &str) -> Result<bool, SyntaxError> {
    if let Some(normal) = settled(text, Class::Path) {
        return Ok(normal);
    }
    alone!(text, Component::Nss, runtime::nss)
}

/// Parses an NSS alone in a constant evaluation, as [`parse_nss`] does at run time.
pub(crate) const fn parse_nss_const(text: &str) -> Result<bool, SyntaxError> {
    alone!(text, Component::Nss, constant::nss)
}

/// Parses an r-component alone. It returns whether its escapes have upper-case hex digits.
pub(crate) fn parse_r_component(text: &str) -> Result<bool, SyntaxError> {
    if let Some(normal) = settled(text, Class::Path) {
        return Ok(normal);
    }
    alone!(text, Component::RComponent, runtime::r_component)
}

/// Parses an r-component alone in a constant evaluation, as [`parse_r_component`] does at run time.
pub(crate) const fn parse_r_component_const(text: &str) -> Result<bool, SyntaxError> {
    alone!(text, Component::RComponent, constant::r_component)
}

/// Parses a q-component alone. It returns whether its escapes have upper-case hex digits.
pub(crate) fn parse_q_component(text: &str) -> Result<bool, SyntaxError> {
    if let Some(normal) = settled(text, Class::Query) {
        return Ok(normal);
    }
    alone!(text, Component::QComponent, runtime::q_component)
}

/// Parses a q-component alone in a constant evaluation, as [`parse_q_component`] does at run time.
pub(crate) const fn parse_q_component_const(text: &str) -> Result<bool, SyntaxError> {
    alone!(text, Component::QComponent, constant::q_component)
}

/// Parses an f-component alone. It returns whether its escapes have upper-case hex digits.
pub(crate) fn parse_f_component(text: &str) -> Result<bool, SyntaxError> {
    if let Some(normal) = settled(text, Class::Query) {
        return Ok(normal);
    }
    alone!(text, Component::FComponent, runtime::f_component)
}

/// Parses an f-component alone in a constant evaluation, as [`parse_f_component`] does at run time.
pub(crate) const fn parse_f_component_const(text: &str) -> Result<bool, SyntaxError> {
    alone!(text, Component::FComponent, constant::f_component)
}

#[cfg(test)]
mod tests;
