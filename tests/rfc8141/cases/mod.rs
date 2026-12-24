//! The corpus of RFC 8141 cases: URNs that must parse, with their normal form and components, strings that must be
//! rejected, with the reason and offset, and pairs of URNs and whether they are equivalent.
//!
//! The cases come from RFC 8141, RFC 2141 and the test suites of other URN libraries, and each cites its source. Where
//! a library or RFC 2141 disagrees with RFC 8141, the case follows RFC 8141 and says so in its source note. The rows
//! use `const fn` builders, so each reads as one line.
//!
//! A source is a section of an RFC, or a test of another library, given as the library, the file and the line:
//!
//! - `go-urn`: <https://github.com/leodido/go-urn>
//! - `gourn`: <https://github.com/companyinfo/gourn>
//! - `tobias-urn`: <https://github.com/tobias-trozowski/urn>
//! - `URI`: <https://github.com/libwww-perl/URI>
//! - `urn 0.7.0`: <https://github.com/chayleaf/urn>
//! - `urn-lib`: <https://github.com/cmawhorter/urn-lib>
//! - `urnlib`: <https://github.com/slub/urnlib>
//! - `urnparse`: <https://github.com/oarepo/urnparse>
//! - `urns`: <https://github.com/mtiller/urns>
//!
//! The line is that of the version the case was taken from, so it can differ in a newer one.

mod equivalence;
mod invalid;
mod valid;

use urn_rs::error::Reason;

/// The URNs that must parse.
pub(crate) const VALID: &[Valid] = valid::CASES;

/// The strings that must be rejected.
pub(crate) const INVALID: &[Invalid] = invalid::CASES;

/// The pairs of valid URNs and how they compare.
pub(crate) const EQUIVALENCE: &[Equiv] = equivalence::CASES;

/// A URN that must parse. `normalized` is the expected `normalized().as_str()`. The components are those of the normal
/// form, so the components as written equal them without regard to ASCII case.
pub(crate) struct Valid {
    /// The text to parse.
    pub(crate) input: &'static str,
    /// The expected normal form.
    pub(crate) normalized: &'static str,
    /// The NID of the normal form.
    pub(crate) nid: &'static str,
    /// The NSS of the normal form.
    pub(crate) nss: &'static str,
    /// The r-component of the normal form, if there is one.
    pub(crate) r: Option<&'static str>,
    /// The q-component of the normal form, if there is one.
    pub(crate) q: Option<&'static str>,
    /// The f-component of the normal form, if there is one.
    pub(crate) f: Option<&'static str>,
    /// Where the case comes from.
    pub(crate) source: &'static str,
}

/// Starts a valid case whose input is already in normal form and has no r-, q- or f-component.
pub(crate) const fn ok(input: &'static str, nid: &'static str, nss: &'static str) -> Valid {
    Valid {
        input,
        normalized: input,
        nid,
        nss,
        r: None,
        q: None,
        f: None,
        source: "",
    }
}

impl Valid {
    /// The expected normal form, when it differs from the input.
    pub(crate) const fn norm(mut self, normalized: &'static str) -> Self {
        self.normalized = normalized;
        self
    }

    /// The expected r-component.
    pub(crate) const fn r(mut self, r: &'static str) -> Self {
        self.r = Some(r);
        self
    }

    /// The expected q-component.
    pub(crate) const fn q(mut self, q: &'static str) -> Self {
        self.q = Some(q);
        self
    }

    /// The expected f-component.
    pub(crate) const fn f(mut self, f: &'static str) -> Self {
        self.f = Some(f);
        self
    }

    /// Where the case comes from.
    pub(crate) const fn src(mut self, source: &'static str) -> Self {
        self.source = source;
        self
    }
}

/// A string that must be rejected with `reason` at byte `offset`.
pub(crate) struct Invalid {
    /// The text to parse.
    pub(crate) input: &'static str,
    /// The expected reason.
    pub(crate) reason: Reason,
    /// The expected byte offset.
    pub(crate) offset: usize,
    /// Where the case comes from.
    pub(crate) source: &'static str,
}

/// Starts an invalid case.
pub(crate) const fn bad(input: &'static str, reason: Reason, offset: usize) -> Invalid {
    Invalid {
        input,
        reason,
        offset,
        source: "",
    }
}

impl Invalid {
    /// Where the case comes from.
    pub(crate) const fn src(mut self, source: &'static str) -> Self {
        self.source = source;
        self
    }
}

/// Two valid URNs and whether they are equivalent under RFC 8141 section 3 (scheme, NID and NSS only).
pub(crate) struct Equiv {
    /// The first URN.
    pub(crate) a: &'static str,
    /// The second URN.
    pub(crate) b: &'static str,
    /// Whether they are equivalent.
    pub(crate) equal: bool,
    /// Where the case comes from.
    pub(crate) source: &'static str,
}

/// Equivalent: the two differ only in the case of `urn`, the NID or hex digits, or in the r-, q- and f-components.
pub(crate) const fn same(a: &'static str, b: &'static str) -> Equiv {
    Equiv { a, b, equal: true, source: "" }
}

/// Not equivalent.
pub(crate) const fn differ(a: &'static str, b: &'static str) -> Equiv {
    Equiv {
        a,
        b,
        equal: false,
        source: "",
    }
}

impl Equiv {
    /// Where the case comes from.
    pub(crate) const fn src(mut self, source: &'static str) -> Self {
        self.source = source;
        self
    }
}
