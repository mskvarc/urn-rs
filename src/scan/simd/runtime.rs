//! The run-time scanner of a build with SIMD kernels: each function runs the scanner instance of the CPU. `Urn::parse`
//! and the component `parse` functions run it.
//!
//! This module holds the only `unsafe` code of the crate outside its tests. The SIMD instances are `#[target_feature]`
//! functions, and calling one is `unsafe` even where the build enables its features, so each call names what
//! guarantees them: the target features of the build, which the condition on `simd` in `scan.rs` requires and the
//! assertions below check, and on `x86_64` the level of the CPU, which `Level::current` detects once.
#![expect(unsafe_code, reason = "calls of scanner instances whose target features are checked")]

#[cfg(target_arch = "aarch64")]
use crate::scan::simd::neon;
#[cfg(target_arch = "x86_64")]
use crate::scan::simd::{avx2, level::Level, sse2, ssse3, x86_64};
use crate::{
    error::{Reason, SyntaxError},
    layout::Layout,
    scan::{Scanned, class::Class, simd::compact::Packed},
};

// `scan.rs` builds this module on `aarch64` only with NEON and on `x86_64` only with SSE2. The calls below rely on it.
#[cfg(target_arch = "aarch64")]
const _: () = assert!(cfg!(target_feature = "neon"));
#[cfg(target_arch = "x86_64")]
const _: () = assert!(cfg!(target_feature = "sse2"));

/// The call of `$name` in the instance of the CPU: the NEON instance, which the build's target features allow.
#[cfg(target_arch = "aarch64")]
macro_rules! instance {
    ($name:ident($($argument:ident),*)) => {
        // SAFETY: the build enables NEON, as the assertion above checks, and the instance enables nothing more.
        unsafe { neon::$name($($argument),*) }
    };
}

/// The call of `$name` in the instance of the CPU's level.
#[cfg(target_arch = "x86_64")]
macro_rules! instance {
    ($name:ident($($argument:ident),*)) => {
        match Level::current() {
            // SAFETY: `Level::current()` gives `Avx2` only where every feature of that level is enabled at compile
            // time or detected at run time.
            Level::Avx2 => unsafe { avx2::$name($($argument),*) },
            // SAFETY: `Level::current()` gives `Ssse3` only where SSSE3 is enabled at compile time or detected at run
            // time.
            Level::Ssse3 => unsafe { ssse3::$name($($argument),*) },
            // SAFETY: the build enables SSE2, as the assertion above checks.
            Level::Sse2 => unsafe { sse2::$name($($argument),*) },
        }
    };
}

/// Writes each function as a call of the function of the same name in the instance of the CPU.
macro_rules! dispatch {
    ($($(#[$attribute:meta])* fn $name:ident($($argument:ident: $type:ty),*) -> $output:ty;)*) => {
        $(
            $(#[$attribute])*
            #[inline]
            pub(crate) fn $name($($argument: $type),*) -> $output {
                instance!($name($($argument),*))
            }
        )*
    };
}

/// Scans a whole URN and records its layout.
#[inline]
pub(crate) fn scan(bytes: &[u8]) -> Result<Layout, SyntaxError> {
    let mut fault = SyntaxError::new(0, Reason::NotUrn);
    match whole(bytes, &mut fault) {
        Some(packed) => Ok(packed.layout()),
        None => Err(fault),
    }
}

/// The places of `first` and of `second` in the first 64 bytes of `text`, as [`words::marks`](crate::words::marks)
/// gives them.
#[cfg(target_arch = "x86_64")]
#[inline]
pub(crate) fn marks(text: &[u8], first: u8, second: u8) -> (u64, u64) {
    // SAFETY: the build enables SSE2, as the assertion above checks.
    unsafe { x86_64::marks_of(text, first, second) }
}
#[cfg(target_arch = "aarch64")]
pub(crate) use crate::words::marks;

dispatch! {
    /// Scans a whole URN and records its layout, or writes the error to `fault`, which the caller sets to
    /// [`Reason::NotUrn`].
    fn whole(bytes: &[u8], fault: &mut SyntaxError) -> Option<Packed>;
    /// Whether the escapes of a component of 8 bytes or more have upper-case hex digits, where every byte of it is in
    /// `class` or in a valid escape. It is `None` where that is not so, and where the instance does not know.
    fn component(bytes: &[u8], class: Class) -> Option<bool>;
    /// Scans an NSS from `start`.
    fn nss(bytes: &[u8], start: usize, fault: &mut SyntaxError) -> Option<Scanned>;
    /// Scans an r-component from `start`.
    fn r_component(bytes: &[u8], start: usize, fault: &mut SyntaxError) -> Option<Scanned>;
    /// Scans a q-component from `start`.
    fn q_component(bytes: &[u8], start: usize, fault: &mut SyntaxError) -> Option<Scanned>;
    /// Scans an f-component from `start`.
    fn f_component(bytes: &[u8], start: usize, fault: &mut SyntaxError) -> Option<Scanned>;
}
