//! The loops of the kernels, as macros.
//!
//! [`run!`], [`escaped!`] and [`nid!`] write the loops, so that each loop compiles inside the `#[target_feature]`
//! function of its kernel, which a safe trait method cannot be. Each takes what differs between the kernels as
//! arguments, and imports everything else it names:
//!
//! - `unit`, the mask bits per byte: 4 on NEON and 1 on `x86_64`;
//! - `load`, which reads the 16 bytes from an index;
//! - `percents`, which gives the mask of the `%` of 16 bytes;
//! - a lookup of a class, whose methods give the masks of 16 bytes: `stops(chunk) -> u64` of the bytes outside the
//!   class, `digits(chunk) -> (u64, u64)` of the hex digits and of the lower-case hex digits, and
//!   `clear(bytes, at) -> bool`, whether the 64 bytes from `at` are all in the class.

/// The loop of a run kernel over 16-byte windows from `$start`, while no `%` comes first: from the window that has one,
/// `$escaped` runs on. `$lookup` gives the mask of the bytes of a window outside the class, and tells whether 64 bytes
/// from an index are all in the class with one test, which skips long runs a block at a time. The byte at a stop is
/// tested for `%` by its value, which the scanner reads next anyway. Text below 16 bytes runs the table. The window
/// that reaches the end of the text ends there, and overlaps the one before it, whose bytes it shifts out.
macro_rules! run {
    (
        $bytes:expr, $start:expr, $class:expr,
        unit = $unit:literal,
        load = $load:path,
        lookup = $lookup:expr,
        escaped = $escaped:path $(,)?
    ) => {{
        use crate::scan::{Run, scalar::run_table};

        let (bytes, start, class, lookup) = ($bytes, $start, $class, $lookup);
        let len = bytes.len();
        if len < 16 {
            return run_table(bytes, start, class);
        }
        // The end of the run if it is in the window at `i`, or the escaped run from there if a `%` comes first in it.
        let window = |i: usize| {
            let stop = lookup.stops($load(bytes, i));
            if stop == 0 {
                return None;
            }
            let end = i + (stop.trailing_zeros() / $unit) as usize;
            Some(if bytes.get(end) != Some(&b'%') {
                Run { end, normal: true }
            } else {
                $escaped(bytes, start, i, class)
            })
        };
        let mut i = start;
        if i + 16 <= len {
            // Most runs end in their first window, so the blocks of 64 bytes start after it.
            if let Some(run) = window(i) {
                return run;
            }
            i += 16;
            while i + 64 <= len && lookup.clear(bytes, i) {
                i += 64;
            }
            while i + 16 <= len {
                if let Some(run) = window(i) {
                    return run;
                }
                i += 16;
            }
        }
        if i == len {
            return Run { end: len, normal: true };
        }
        // The last window ends at the end of the text. Its first `seen` bytes were in the window before, so its masks
        // shift them out. With no stop in it, the run ends with the text, and the result does not wait for the mask.
        let last = len - 16;
        let seen = (i - last) * $unit;
        let stop = lookup.stops($load(bytes, last)) >> seen;
        if stop == 0 {
            return Run { end: len, normal: true };
        }
        let end = i + (stop.trailing_zeros() / $unit) as usize;
        if bytes.get(end) != Some(&b'%') {
            Run { end, normal: true }
        } else {
            $escaped(bytes, start, i, class)
        }
    }};
}

/// The loop of a run kernel from `$from`, a window of the run from `$start` with no `%` before it.
/// [`Escapes`](crate::scan::simd::escapes::Escapes) finds where the run ends in the masks of each window: `stops` and
/// `digits` of `$lookup`, and `$percents`. The window that reaches the end of the text ends there, as in [`run!`].
macro_rules! escaped {
    (
        $bytes:expr, $start:expr, $from:expr, $class:expr,
        unit = $unit:literal,
        load = $load:path,
        percents = $percents:path,
        lookup = $lookup:expr $(,)?
    ) => {{
        use crate::scan::simd::escapes::{Escapes, invalid};

        let (bytes, start, class, lookup) = ($bytes, $start, $class, $lookup);
        let len = bytes.len();
        let mut escapes = Escapes::<$unit>::new();
        let mut i = $from;
        while i + 16 <= len {
            let chunk = $load(bytes, i);
            let stop = lookup.stops(chunk);
            if stop | escapes.carry != 0 {
                let pct = $percents(chunk);
                let (hex, lower) = if pct | escapes.carry != 0 { lookup.digits(chunk) } else { (0, 0) };
                match escapes.window(stop, pct, hex, lower) {
                    None => return invalid(bytes, start, class),
                    Some(first) if first < 64 => return escapes.run(i + (first / $unit) as usize),
                    Some(_) => {}
                }
            }
            i += 16;
        }
        if i == len {
            return escapes.finish(bytes, start, class);
        }
        let last = len - 16;
        let seen = (i - last) * $unit;
        let chunk = $load(bytes, last);
        let stop = (lookup.stops(chunk) >> seen) | Escapes::<$unit>::end(len - i);
        let pct = $percents(chunk) >> seen;
        let (hex, lower) = if pct | escapes.carry != 0 {
            let (hex, lower) = lookup.digits(chunk);
            (hex >> seen, lower >> seen)
        } else {
            (0, 0)
        };
        match escapes.window(stop, pct, hex, lower) {
            None => invalid(bytes, start, class),
            Some(first) => escapes.run(i + (first / $unit) as usize),
        }
    }};
}

/// The NID kernel from `$start`: one window, whose masks `$stops` and `$upper` give, of its bytes outside
/// [`NID`](crate::scan::class::NID) and of its upper-case letters. The window starts at `$start`, or ends at the end of
/// the text and shifts out the bytes before `$start`. A NID of 16 bytes or more, and text below 16 bytes, run the
/// table.
macro_rules! nid {
    (
        $bytes:expr, $start:expr,
        unit = $unit:literal,
        load = $load:path,
        stops = $stops:expr,
        upper = $upper:expr $(,)?
    ) => {{
        use crate::scan::{Run, scalar::nid_table, simd::escapes::Escapes};

        let (bytes, start, stops, upper) = ($bytes, $start, $stops, $upper);
        let len = bytes.len();
        if len < 16 || start >= len {
            return nid_table(bytes, start);
        }
        let (at, end) = if start + 16 <= len {
            (start, 0)
        } else {
            (len - 16, Escapes::<$unit>::end(len - start))
        };
        let seen = (start - at) * $unit;
        let chunk = $load(bytes, at);
        let stop = (stops(chunk) >> seen) | end;
        if stop == 0 {
            return nid_table(bytes, start);
        }
        let first = stop.trailing_zeros();
        Run {
            end: start + (first / $unit) as usize,
            normal: (upper(chunk) >> seen) & !(u64::MAX << first) == 0,
        }
    }};
}

pub(crate) use escaped;
pub(crate) use nid;
pub(crate) use run;
