//! The loops of the kernels, as macros.
//!
//! [`run!`], [`escaped!`] and [`nid!`] write the loops, so that each loop compiles inside the `#[target_feature]`
//! function of its kernel, which a safe trait method cannot be. Each takes what differs between the kernels as
//! arguments, and imports everything else it names:
//!
//! - `unit`, the mask bits per byte: 4 on NEON and 1 on `x86_64`;
//! - `load`, which puts a window of 16 bytes into a register;
//! - `percents`, which gives the mask of the `%` of 16 bytes;
//! - a lookup of a class, whose methods give the masks of 16 bytes: `stops(chunk) -> u64` of the bytes outside the
//!   class, `digits(chunk) -> (u64, u64)` of the hex digits and of the lower-case hex digits, and
//!   `clear(block) -> bool`, whether the 64 bytes of a block are all in the class.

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
        let Some(last_window) = bytes.last_chunk() else {
            return run_table(bytes, start, class);
        };
        // The end of the run if it is in `window`, which starts at `i`, or the escaped run from there if a `%` comes first
        // in it.
        let end_in = |i: usize, window: &[u8; 16]| {
            let stop = lookup.stops($load(window));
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
        let (mut i, mut rest) = (start, bytes.get(start..).unwrap_or_default());
        if let Some((window, after)) = rest.split_first_chunk() {
            // Most runs end in their first window, so the blocks of 64 bytes start after it.
            if let Some(run) = end_in(i, window) {
                return run;
            }
            (i, rest) = (i + 16, after);
            while let Some((block, after)) = rest.split_first_chunk()
                && lookup.clear(block)
            {
                (i, rest) = (i + 64, after);
            }
            while let Some((window, after)) = rest.split_first_chunk() {
                if let Some(run) = end_in(i, window) {
                    return run;
                }
                (i, rest) = (i + 16, after);
            }
        }
        if rest.is_empty() {
            return Run { end: len, normal: true };
        }
        // The last window ends at the end of the text. Its first `seen` bytes were in the window before, so its masks
        // shift them out. With no stop in it, the run ends with the text, and the result does not wait for the mask.
        let last = len - 16;
        let seen = (i - last) * $unit;
        let stop = lookup.stops($load(last_window)) >> seen;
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
        let mut rest = bytes.get(i..).unwrap_or_default();
        while let Some((window, after)) = rest.split_first_chunk() {
            let chunk = $load(window);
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
            (i, rest) = (i + 16, after);
        }
        if rest.is_empty() {
            return escapes.finish(bytes, start, class);
        }
        // A text below 16 bytes has no window, and runs the table like an invalid escape.
        let Some(window) = bytes.last_chunk() else {
            return invalid(bytes, start, class);
        };
        let last = len - 16;
        let seen = (i - last) * $unit;
        let chunk = $load(window);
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
        use crate::scan::{
            Run,
            scalar::nid_table,
            simd::{chunk, escapes::Escapes},
        };

        let (bytes, start, stops, upper) = ($bytes, $start, $stops, $upper);
        let len = bytes.len();
        let Some(last_window) = bytes.last_chunk() else {
            return nid_table(bytes, start);
        };
        if start >= len {
            return nid_table(bytes, start);
        }
        let (window, seen, end) = match chunk(bytes, start) {
            Some(window) => (window, 0, 0),
            None => (last_window, (start - (len - 16)) * $unit, Escapes::<$unit>::end(len - start)),
        };
        let chunk = $load(window);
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

/// Writes `whole`, the scan of a whole URN by a scanner instance with a compact scan, the functions it ends in, and
/// `component`, the same for a component alone, into the module of the instance. `$(#[$function])*` stands on every
/// `fn`. The rest is what differs between the levels:
///
/// - `unit`, the mask bits per byte of `head`;
/// - `read`, which loads the windows of a text and looks their bytes up in
///   [`WHOLE`](crate::scan::simd::nibbles::WHOLE);
/// - `head`, which gives two masks of the first window from byte 4: of the bytes outside
///   [`NID`](crate::scan::class::NID), and of the bytes with the case bit;
/// - `clear`, whether every byte of the windows is in [`PATH`](crate::scan::class::PATH);
/// - `clean`, which gives a place before which every byte of a text of more than 64 bytes is in that class, or the length
///   where all of them are;
/// - `marks`, which makes the [`Marks`](crate::scan::simd::compact::Marks) of a text of up to 64 bytes;
/// - `nid`, the NID kernel, for a longer text and for a NID that goes on past the first window;
/// - `marked`, where the step from the marks stands: `inline` after the test of the class, which hands it what `read`
///   gave, or `apart` in a function that reads the text again. `apart` is for a CPU with so few registers that the test
///   would save some on the stack for that step on every text.
macro_rules! whole {
    (
        [$(#[$function:meta])*],
        unit = $unit:literal,
        read = $read:path,
        head = $head:path,
        clear = $clear:path,
        clean = $clean:path,
        marks = $marks:path,
        nid = $nid:path,
        marked = $marked:ident $(,)?
    ) => {
        use crate::scan::simd::compact::{self, Packed};

        /// Scans a whole URN and records its layout, or writes the error to `fault`. A URN of up to 64 bytes that the
        /// compact scan settles needs no call. Every other text ends in the call of one function, so this one saves no
        /// registers.
        $(#[$function])*
        pub(crate) fn whole(bytes: &[u8], fault: &mut SyntaxError) -> Option<Packed> {
            if !(8..=64).contains(&bytes.len()) {
                return long(bytes, fault);
            }
            let Some(start) = compact::start(bytes) else {
                return regular(bytes, fault);
            };
            let text = $read(bytes);
            let (stops, cased) = $head(text);
            if stops == 0 {
                return long(bytes, fault);
            }
            let Some((nid_len, name)) = compact::nid::<$unit>(bytes, start, stops, cased) else {
                return regular(bytes, fault);
            };
            if $clear(text) {
                Some(compact::plain(bytes.len(), nid_len, name))
            } else {
                crate::scan::simd::kernels::whole!(
                    @$marked
                    { from_marks(bytes, nid_len, name, $marks(text, bytes.len()), fault) }
                    { marked(bytes, nid_len, name, fault) }
                )
            }
        }

        /// Whether the escapes of a component of 8 bytes or more have upper-case hex digits, where every byte of it is in
        /// `class` or in a valid escape. It is `None` where one is not, and where a longer text has an escape.
        $(#[$function])*
        pub(crate) fn component(bytes: &[u8], class: Class) -> Option<bool> {
            let len = bytes.len();
            if len > 64 {
                return ($clean(bytes) == len).then_some(true);
            }
            let text = $read(bytes);
            if $clear(text) {
                return Some(true);
            }
            crate::scan::simd::kernels::whole!(
                @$marked
                { compact::component(class, $marks(text, len)) }
                {{
                    #[inline(never)]
                    $(#[$function])*
                    fn apart(bytes: &[u8], class: Class) -> Option<bool> {
                        compact::component(class, $marks($read(bytes), bytes.len()))
                    }
                    apart(bytes, class)
                }}
            )
        }

        /// Scans a whole URN with the regular scan.
        #[inline(never)]
        $(#[$function])*
        fn regular(bytes: &[u8], fault: &mut SyntaxError) -> Option<Packed> {
            scan_with(bytes, fault).map(Packed::new)
        }

        /// Scans the components of a URN with the regular scan, as [`components`] does.
        #[inline(never)]
        $(#[$function])*
        fn rest(bytes: &[u8], nid_len: usize, name: Flags, from: usize, fault: &mut SyntaxError) -> Option<Packed> {
            components(bytes, nid_len, name, from, fault).map(Packed::new)
        }

        /// Scans the components of a URN of up to 64 bytes from its marks, and runs the regular scan for the error of
        /// one that is not valid, from the first byte that may be wrong.
        #[inline]
        $(#[$function])*
        fn from_marks(bytes: &[u8], nid_len: usize, name: Flags, marks: compact::Marks, fault: &mut SyntaxError) -> Option<Packed> {
            if let Some(packed) = compact::marked(bytes, nid_len, name, marks) {
                return Some(packed);
            }
            let first = marks.outside.trailing_zeros() as usize;
            if first < nid_len + 5 { regular(bytes, fault) } else { rest(bytes, nid_len, name, first, fault) }
        }

        /// Scans the components of a URN of up to 64 bytes, as [`from_marks`] does, from the text alone.
        #[inline(never)]
        $(#[$function])*
        fn marked(bytes: &[u8], nid_len: usize, name: Flags, fault: &mut SyntaxError) -> Option<Packed> {
            from_marks(bytes, nid_len, name, $marks($read(bytes), bytes.len()), fault)
        }

        /// Scans a text of more than 64 bytes, and one whose NID goes on past the first window. Where every byte is in
        /// the class of the NSS, that settles it, and otherwise the regular scan goes on where the first other byte may
        /// be.
        #[inline(never)]
        $(#[$function])*
        fn long(bytes: &[u8], fault: &mut SyntaxError) -> Option<Packed> {
            let len = bytes.len();
            let Some((nid_len, name)) = compact::long_nid(bytes, $nid(bytes, 4)) else {
                return regular(bytes, fault);
            };
            if len <= 64 {
                return marked(bytes, nid_len, name, fault);
            }
            let from = $clean(bytes);
            if from == len {
                return Some(compact::plain(len, nid_len, name));
            }
            components(bytes, nid_len, name, from.max(nid_len + 5), fault).map(Packed::new)
        }
    };
    (@inline { $inline:expr } { $apart:expr }) => {
        $inline
    };
    (@apart { $inline:expr } { $apart:expr }) => {
        $apart
    };
}

pub(crate) use escaped;
pub(crate) use nid;
pub(crate) use run;
pub(crate) use whole;
