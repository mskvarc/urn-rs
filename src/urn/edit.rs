//! Building and editing a `Urn<String>` from components: `compose` and the setters.
//!
//! Each component was checked once, by its `parse` or by the scan of the URN it came from. The rules of the
//! components keep every combination a URN: an NSS cannot start with `/` or hold `?` or `#`, an r-component cannot
//! start with `/` or `?` nor hold `?=` or `#`, a q-component cannot start with `/` or `?` nor hold `#`, and an
//! f-component cannot hold `#`. So `compose` and the setters cannot fail, except that each panics when the URN would
//! be 4 GiB or longer, since a `Urn` holds at most `u32::MAX` bytes.

use alloc::string::String;
use core::ops::Range;

use crate::{
    Parts,
    Urn,
    component::{FComponent, Nid, Nss, QComponent, RComponent},
    layout::{Flags, Layout, Lengths, too_long},
};

/// The text a component takes in the URN: its delimiter and itself, or nothing when it is absent.
fn written<'t>(delimiter: &'t str, component: Option<&'t str>) -> [&'t str; 2] {
    component.map_or(["", ""], |text| [delimiter, text])
}

impl Urn<String> {
    /// Builds a URN from its components, with no scan. It writes `urn:`, the NID as given, `:`, the NSS, `?+` and the
    /// r-component, `?=` and the q-component, and `#` and the f-component, into a `String` of the exact length.
    ///
    /// The NID keeps the case it was given. [`Urn::into_normalized`] gives the normal form.
    ///
    /// # Panics
    ///
    /// When the URN would be 4 GiB or longer. A `Urn` holds at most `u32::MAX` bytes.
    ///
    /// ```
    /// use urn_rs::{Parts, Urn, component::Nss, nid};
    ///
    /// let urn = Urn::compose(Parts::new(nid!("isbn"), Nss::parse("0451450523")?));
    /// assert_eq!(urn.as_str(), "urn:isbn:0451450523");
    /// # Ok::<(), urn_rs::error::SyntaxError>(())
    /// ```
    #[must_use]
    pub fn compose(parts: Parts<'_>) -> Urn<String> {
        let r = parts.r_component.map(|r| r.as_str());
        let q = parts.q_component.map(|q| q.as_str());
        let f = parts.f_component.map(|f| f.as_str());
        let lengths = Lengths {
            nid: parts.nid.as_str().len(),
            nss: parts.nss.as_str().len(),
            r: r.map(str::len),
            q: q.map(str::len),
        };
        let with = |delimiter: &str, component: Option<&str>| component.map_or(0, |text| delimiter.len() + text.len());
        let len = "urn:".len() + ":".len() + lengths.nid + lengths.nss + with("?+", r) + with("?=", q) + with("#", f);
        assert!(!too_long(len), "a URN of 4 GiB or more has no layout");
        let mut text = String::with_capacity(len);
        // One statement for each piece, so that the delimiters are single stores.
        text.push_str("urn:");
        text.push_str(parts.nid.as_str());
        text.push(':');
        text.push_str(parts.nss.as_str());
        if let Some(r) = r {
            text.push_str("?+");
            text.push_str(r);
        }
        if let Some(q) = q {
            text.push_str("?=");
            text.push_str(q);
        }
        if let Some(f) = f {
            text.push('#');
            text.push_str(f);
        }
        let flags = Flags::SCHEME
            .with(Flags::when(parts.nid.is_lowercase(), Flags::NID))
            .with(Flags::when(parts.nss.is_normalized(), Flags::NSS))
            .with(Flags::when(parts.r_component.is_none_or(|r| r.is_normalized()), Flags::R))
            .with(Flags::when(parts.q_component.is_none_or(|q| q.is_normalized()), Flags::Q))
            .with(Flags::when(parts.f_component.is_none_or(|f| f.is_normalized()), Flags::F));
        Urn {
            text,
            layout: Layout::compose(lengths, flags),
        }
    }

    /// Replaces the bytes of `span` with `delimiter` and `component`, or with nothing when `component` is `None`, and
    /// sets the layout to `layout`. It panics, before it changes anything, when the result would be 4 GiB or longer.
    fn splice(&mut self, span: Range<usize>, delimiter: &str, component: Option<&str>, layout: Layout) {
        let [delimiter, component] = written(delimiter, component);
        let len = self.as_str().len() - span.len() + delimiter.len() + component.len();
        assert!(!too_long(len), "a URN of 4 GiB or more has no layout");
        self.text.reserve(len.saturating_sub(self.text.len()));
        self.text.replace_range(span.clone(), component);
        self.text.insert_str(span.start, delimiter);
        debug_assert_eq!(self.text.len(), len, "the length was checked before the change");
        self.layout = layout;
    }

    /// Replaces the NID. Like every setter, it panics when the URN would be 4 GiB or longer, as [`Urn::compose`] does.
    ///
    /// ```
    /// use urn_rs::{Urn, nid};
    ///
    /// let mut urn: Urn = "urn:ex:a".parse().unwrap();
    /// urn.set_nid(nid!("example"));
    /// assert_eq!(urn, "urn:example:a");
    /// ```
    pub fn set_nid(&mut self, nid: Nid<'_>) {
        let old = self.layout;
        let lengths = Lengths {
            nid: nid.as_str().len(),
            ..old.lengths()
        };
        let layout = Layout::compose(lengths, old.flags().set(Flags::NID, nid.is_lowercase()));
        self.splice(old.nid(), "", Some(nid.as_str()), layout);
    }

    /// Replaces the NSS.
    ///
    /// ```
    /// use urn_rs::{Urn, component::Nss};
    ///
    /// let mut urn: Urn = "urn:ex:a?=q".parse().unwrap();
    /// urn.set_nss(Nss::parse("b/c").unwrap());
    /// assert_eq!(urn, "urn:ex:b/c?=q");
    /// ```
    pub fn set_nss(&mut self, nss: Nss<'_>) {
        let old = self.layout;
        let lengths = Lengths {
            nss: nss.as_str().len(),
            ..old.lengths()
        };
        let layout = Layout::compose(lengths, old.flags().set(Flags::NSS, nss.is_normalized()));
        self.splice(old.nss(), "", Some(nss.as_str()), layout);
    }

    /// Replaces or removes the r-component.
    ///
    /// ```
    /// use urn_rs::{Urn, component::RComponent};
    ///
    /// let mut urn: Urn = "urn:ex:a?=q".parse().unwrap();
    /// urn.set_r_component(Some(RComponent::parse("r").unwrap()));
    /// assert_eq!(urn, "urn:ex:a?+r?=q");
    /// urn.set_r_component(None);
    /// assert_eq!(urn, "urn:ex:a?=q");
    /// ```
    pub fn set_r_component(&mut self, r_component: Option<RComponent<'_>>) {
        let old = self.layout;
        let text = r_component.map(|r| r.as_str());
        let normal = r_component.is_none_or(|r| r.is_normalized());
        let lengths = Lengths {
            r: text.map(str::len),
            ..old.lengths()
        };
        let layout = Layout::compose(lengths, old.flags().set(Flags::R, normal));
        self.splice(old.r_span(), "?+", text, layout);
    }

    /// Replaces or removes the q-component.
    ///
    /// ```
    /// use urn_rs::{Urn, component::QComponent};
    ///
    /// let mut urn: Urn = "urn:ex:a#f".parse().unwrap();
    /// urn.set_q_component(Some(QComponent::parse("x=1").unwrap()));
    /// assert_eq!(urn, "urn:ex:a?=x=1#f");
    /// ```
    pub fn set_q_component(&mut self, q_component: Option<QComponent<'_>>) {
        let old = self.layout;
        let text = q_component.map(|q| q.as_str());
        let normal = q_component.is_none_or(|q| q.is_normalized());
        let lengths = Lengths {
            q: text.map(str::len),
            ..old.lengths()
        };
        let layout = Layout::compose(lengths, old.flags().set(Flags::Q, normal));
        self.splice(old.q_span(), "?=", text, layout);
    }

    /// Replaces or removes the f-component.
    ///
    /// ```
    /// use urn_rs::{Urn, component::FComponent};
    ///
    /// let mut urn: Urn = "urn:ex:a".parse().unwrap();
    /// urn.set_f_component(Some(FComponent::parse("").unwrap()));
    /// assert_eq!(urn, "urn:ex:a#");
    /// ```
    pub fn set_f_component(&mut self, f_component: Option<FComponent<'_>>) {
        let old = self.layout;
        let text = f_component.map(|f| f.as_str());
        let normal = f_component.is_none_or(|f| f.is_normalized());
        let layout = old.with_flags(old.flags().set(Flags::F, normal));
        let span = old.f_span(self.as_str().len());
        self.splice(span, "#", text, layout);
    }
}

#[cfg(test)]
mod tests;
