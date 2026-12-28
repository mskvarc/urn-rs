//! [`Level`], which `x86_64` scanner instance the CPU runs.

/// The instruction sets of the `x86_64` scanner instances, from the least.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    /// SSE2, which every `x86_64` CPU has.
    Sse2 = 1,
    /// SSSE3, for `pshufb`.
    Ssse3 = 2,
    /// AVX2, BMI1, BMI2, LZCNT and POPCNT, the integer part of x86-64-v3.
    Avx2 = 3,
}

impl Level {
    /// The level that the target features enabled at compile time guarantee.
    pub(super) const STATIC: Level = if cfg!(all(
        target_feature = "avx2",
        target_feature = "bmi1",
        target_feature = "bmi2",
        target_feature = "lzcnt",
        target_feature = "popcnt"
    )) {
        Level::Avx2
    } else if cfg!(target_feature = "ssse3") {
        Level::Ssse3
    } else {
        Level::Sse2
    };

    /// The level of the CPU: detected on the first call and kept, or the static level where that is the highest.
    #[cfg(feature = "std")]
    #[inline]
    pub(crate) fn current() -> Level {
        use core::sync::atomic::{AtomicU8, Ordering};

        /// The level found, or 0 before the first call.
        static FOUND: AtomicU8 = AtomicU8::new(0);

        /// The level below AVX2 that `found` names, or the detected one on the first call, which it keeps. It is out of
        /// line, so a call site holds one compare.
        #[cold]
        #[inline(never)]
        fn other(found: u8) -> Level {
            match found {
                1 => return Level::Sse2,
                2 => return Level::Ssse3,
                _ => {}
            }
            let level = if std::is_x86_feature_detected!("avx2")
                && std::is_x86_feature_detected!("bmi1")
                && std::is_x86_feature_detected!("bmi2")
                && std::is_x86_feature_detected!("lzcnt")
                && std::is_x86_feature_detected!("popcnt")
            {
                Level::Avx2
            } else if std::is_x86_feature_detected!("ssse3") {
                Level::Ssse3
            } else {
                Level::Sse2
            };
            let level = level.max(Level::STATIC);
            FOUND.store(level as u8, Ordering::Relaxed);
            level
        }

        if Level::STATIC == Level::Avx2 {
            return Level::Avx2;
        }
        match FOUND.load(Ordering::Relaxed) {
            3 => Level::Avx2,
            found => other(found),
        }
    }

    /// The level of the CPU, known only at compile time without `std`.
    #[cfg(not(feature = "std"))]
    #[inline]
    pub(crate) const fn current() -> Level {
        Level::STATIC
    }
}
