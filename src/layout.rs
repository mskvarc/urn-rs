//! Where the components of a URN are, and which of them are already in RFC 8141 normal form.
//!
//! A [`Layout`] holds the ends of the components and one flag byte. Every range of a URN's text comes from here, from
//! positions the scan or a constructor checked, so a slice of the text by such a range is always in bounds.

use core::{num::NonZeroU128, ops::Range};

/// Whether a text of `len` bytes is too long for a [`Layout`], whose positions are `u32`. The scan rejects such text
/// before it records any position. The compare runs on `u64`, where a 32-bit `usize` cannot pass the bound.
pub(crate) const fn too_long(len: usize) -> bool {
    len as u64 > u32::MAX as u64
}

/// The positions of the components of a URN and the flags of its normal form, in 16 bytes.
///
/// The NID starts at byte 4, after `urn:`, and the NSS one byte after the NID. An r-component exists when
/// `r_end > nss_end`, and starts 2 bytes after `nss_end`, after `?+`. A q-component exists when `q_end > r_end`, and
/// starts after `?=`. An f-component exists when `q_end` is less than the length, and starts after `#`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Layout {
    /// From the lowest bit: the end of the NSS, and the end of the r-component, equal to that of the NSS when there is
    /// none, in 32 bits each.
    ends: u64,
    /// From the lowest bit: the [`Flags`] in 8 bits, the length of the NID in 8, from 2 to 32, the bit
    /// [`NOT_ZERO`](Layout::NOT_ZERO), and in the upper 32 the end of the q-component, equal to that of the r-component
    /// when there is none.
    rest: u64,
}

/// A [`Layout`] as one number that is never 0, with its first word in the lower half. The scan returns it, since a
/// function gives an `Option` of it in two registers and can end with a call of another one that does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Packed(NonZeroU128);

impl Packed {
    /// `layout` as one number.
    #[inline]
    pub(crate) const fn new(layout: Layout) -> Packed {
        let number = (layout.rest as u128) << 64 | layout.ends as u128;
        Packed(match NonZeroU128::new(number) {
            Some(number) => number,
            None => NonZeroU128::MAX,
        })
    }

    /// The layout.
    #[inline]
    #[expect(clippy::cast_possible_truncation, reason = "each half of the number is a word")]
    pub(crate) const fn layout(self) -> Layout {
        Layout {
            ends: self.0.get() as u64,
            rest: (self.0.get() >> 64) as u64,
        }
    }
}

/// One bit per part of a URN, set when that part is already in RFC 8141 normal form: `urn` and the NID in lower case,
/// and the hex digits of every escape in upper case. An absent component is normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Flags(u8);

impl Flags {
    /// `urn` is in lower case.
    pub(crate) const SCHEME: Flags = Flags(1);
    /// The NID is in lower case.
    pub(crate) const NID: Flags = Flags(1 << 1);
    /// The escapes of the NSS have upper-case hex digits.
    pub(crate) const NSS: Flags = Flags(1 << 2);
    /// The escapes of the r-component have upper-case hex digits.
    pub(crate) const R: Flags = Flags(1 << 3);
    /// The escapes of the q-component have upper-case hex digits.
    pub(crate) const Q: Flags = Flags(1 << 4);
    /// The escapes of the f-component have upper-case hex digits.
    pub(crate) const F: Flags = Flags(1 << 5);
    /// The NSS and the components after it are in normal form.
    pub(crate) const COMPONENTS: Flags = Flags::NSS.with(Flags::R).with(Flags::Q).with(Flags::F);
    /// The whole text is in normal form.
    pub(crate) const NORMAL: Flags = Flags::SCHEME.with(Flags::NID).with(Flags::COMPONENTS);

    /// `flag`, one of the six above, when `normal` holds, and no flag otherwise.
    #[inline]
    pub(crate) const fn when(normal: bool, flag: Flags) -> Flags {
        Flags((normal as u8) << flag.0.trailing_zeros())
    }

    /// The flags of both.
    #[inline]
    pub(crate) const fn with(self, other: Flags) -> Flags {
        Flags(self.0 | other.0)
    }

    /// These flags with `flag` set when `normal` holds and cleared otherwise.
    #[cfg(feature = "alloc")]
    pub(crate) const fn set(self, flag: Flags, normal: bool) -> Flags {
        Flags(self.0 & !flag.0).with(Flags::when(normal, flag))
    }

    /// Whether every flag of `flag` is set.
    #[inline]
    pub(crate) const fn has(self, flag: Flags) -> bool {
        self.0 & flag.0 == flag.0
    }
}

/// The lengths of the components that a [`Layout`] is built from. That of the f-component is not among them, since it
/// runs to the end of the text.
#[cfg(feature = "alloc")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Lengths {
    /// The length of the NID, from 2 to 32.
    pub(crate) nid: usize,
    /// The length of the NSS.
    pub(crate) nss: usize,
    /// The length of the r-component without its `?+`, if there is one.
    pub(crate) r: Option<usize>,
    /// The length of the q-component without its `?=`, if there is one.
    pub(crate) q: Option<usize>,
}

/// `index` as a `u32`.
#[expect(clippy::cast_possible_truncation, reason = "every caller passes an index into a text that is not `too_long`")]
pub(crate) const fn position(index: usize) -> u32 {
    index as u32
}

impl Layout {
    /// A bit of `rest` that is always set. The length of the NID keeps a layout from being 0 too, but the compiler can
    /// tell only from this bit, and a [`Packed`] is then made without a test.
    const NOT_ZERO: u64 = 1 << 16;

    /// The layout of a URN whose NID is `nid_len` bytes long, with the given component ends and flags.
    ///
    /// `nid_len` is from 2 to 32, and the ends come from a text that is not [`too_long`].
    #[inline]
    pub(crate) const fn new(nid_len: usize, nss_end: usize, r_end: usize, q_end: usize, flags: Flags) -> Layout {
        Layout {
            ends: position(nss_end) as u64 | (position(r_end) as u64) << 32,
            rest: flags.0 as u64 | (nid_len as u64) << 8 | Layout::NOT_ZERO | (position(q_end) as u64) << 32,
        }
    }

    /// The layout of a URN built from components of the given lengths. The caller has checked that the whole text is
    /// not [`too_long`].
    #[cfg(feature = "alloc")]
    pub(crate) fn compose(lengths: Lengths, flags: Flags) -> Layout {
        let nss_end = 5 + lengths.nid + lengths.nss;
        let r_end = nss_end + lengths.r.map_or(0, |len| 2 + len);
        let q_end = r_end + lengths.q.map_or(0, |len| 2 + len);
        Layout::new(lengths.nid, nss_end, r_end, q_end, flags)
    }

    /// The lengths [`compose`](Layout::compose) made this layout from, or would.
    #[cfg(feature = "alloc")]
    pub(crate) fn lengths(&self) -> Lengths {
        Lengths {
            nid: self.nid_len(),
            nss: self.nss().len(),
            r: self.r_component().map(|range| range.len()),
            q: self.q_component().map(|range| range.len()),
        }
    }

    /// The flags of the normal form.
    #[expect(clippy::cast_possible_truncation, reason = "the flags are the lowest 8 bits")]
    #[inline]
    pub(crate) const fn flags(&self) -> Flags {
        Flags(self.rest as u8)
    }

    /// The end of the NSS.
    #[inline]
    const fn nss_end(&self) -> usize {
        (self.ends & 0xFFFF_FFFF) as usize
    }

    /// The end of the r-component, or of the NSS when there is none.
    #[inline]
    const fn r_end(&self) -> usize {
        (self.ends >> 32) as usize
    }

    /// The end of the q-component, or of the r-component when there is none.
    #[inline]
    const fn q_end(&self) -> usize {
        (self.rest >> 32) as usize
    }

    /// This layout with other flags.
    #[cfg(feature = "alloc")]
    pub(crate) const fn with_flags(self, flags: Flags) -> Layout {
        Layout::new(self.nid_len(), self.nss_end(), self.r_end(), self.q_end(), flags)
    }

    /// The length of the NID.
    #[inline]
    pub(crate) const fn nid_len(&self) -> usize {
        (self.rest >> 8) as usize & 0xFF
    }

    /// The range of the NID.
    #[inline]
    pub(crate) const fn nid(&self) -> Range<usize> {
        4..4 + self.nid_len()
    }

    /// The range of the NSS.
    #[inline]
    pub(crate) const fn nss(&self) -> Range<usize> {
        5 + self.nid_len()..self.nss_end()
    }

    /// The length of `urn:NID:NSS`, the assigned name.
    #[inline]
    pub(crate) const fn assigned_name_len(&self) -> usize {
        self.nss_end()
    }

    /// The range of the r-component, if there is one.
    #[inline]
    pub(crate) const fn r_component(&self) -> Option<Range<usize>> {
        if self.r_end() > self.nss_end() {
            Some(self.nss_end() + 2..self.r_end())
        } else {
            None
        }
    }

    /// The range of the q-component, if there is one.
    #[inline]
    pub(crate) const fn q_component(&self) -> Option<Range<usize>> {
        if self.q_end() > self.r_end() {
            Some(self.r_end() + 2..self.q_end())
        } else {
            None
        }
    }

    /// The range of the f-component in a text of `len` bytes, if there is one.
    #[inline]
    pub(crate) const fn f_component(&self, len: usize) -> Option<Range<usize>> {
        if self.q_end() < len { Some(self.q_end() + 1..len) } else { None }
    }

    /// The range that the r-component and its `?+` take, empty at its place when there is none.
    #[cfg(feature = "alloc")]
    pub(crate) const fn r_span(&self) -> Range<usize> {
        self.nss_end()..self.r_end()
    }

    /// The range that the q-component and its `?=` take, empty at its place when there is none.
    #[cfg(feature = "alloc")]
    pub(crate) const fn q_span(&self) -> Range<usize> {
        self.r_end()..self.q_end()
    }

    /// The range that the f-component and its `#` take in a text of `len` bytes, empty when there is none.
    #[cfg(feature = "alloc")]
    pub(crate) const fn f_span(&self, len: usize) -> Range<usize> {
        self.q_end()..len
    }

    /// The layout of the assigned name alone, `urn:NID:NSS`.
    #[inline]
    pub(crate) const fn assigned_name(&self) -> Layout {
        let (end, flags) = (self.nss_end(), self.flags().with(Flags::R).with(Flags::Q).with(Flags::F));
        Layout::new(self.nid_len(), end, end, end, flags)
    }
}

#[cfg(test)]
mod tests;
