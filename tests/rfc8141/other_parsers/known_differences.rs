//! The inputs of the corpus on which another parser and urn-rs disagree, each with the RFC reason urn-rs follows.

/// One disagreement.
pub(crate) struct Difference {
    /// The other parser.
    pub(crate) parser: &'static str,
    /// The input.
    pub(crate) input: &'static str,
    /// Whether urn-rs accepts it.
    pub(crate) ours: bool,
    /// Why urn-rs decides as it does.
    pub(crate) reason: &'static str,
}

/// The known disagreements.
#[rustfmt::skip]
pub(crate) const CASES: &[Difference] = &[
    Difference { parser: "urn 0.7.0", input: "urn:ab-:x", ours: false, reason: "RFC 8141 section 2 ends a NID with a letter or digit" },
    Difference { parser: "urn 0.7.0", input: "urn:urn:x", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:urn:x", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:ab:x?+/r", ours: false, reason: "RFC 8141 section 2 starts an r- or q-component with a pchar, not `/` or `?`" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:ab:x?+?r", ours: false, reason: "RFC 8141 section 2 starts an r- or q-component with a pchar, not `/` or `?`" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:ab:x?=/q", ours: false, reason: "RFC 8141 section 2 starts an r- or q-component with a pchar, not `/` or `?`" },
    Difference { parser: "urn 0.7.0", input: "URN:URN:NSS", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "sip-uri 0.3.0", input: "URN:URN:NSS", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "urn 0.7.0", input: "URN:abcd-:x", ours: false, reason: "RFC 8141 section 2 ends a NID with a letter or digit" },
    Difference { parser: "urn 0.7.0", input: "URN:trailing-:w", ours: false, reason: "RFC 8141 section 2 ends a NID with a letter or digit" },
    Difference { parser: "urn 0.7.0", input: "urn:1E--:nss", ours: false, reason: "RFC 8141 section 2 ends a NID with a letter or digit" },
    Difference { parser: "urn 0.7.0", input: "urn:9x-:nss", ours: false, reason: "RFC 8141 section 2 ends a NID with a letter or digit" },
    Difference { parser: "urn 0.7.0", input: "urn:URN:NSS", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:URN:NSS", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "urn 0.7.0", input: "urn:UrN:NSS", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:UrN:NSS", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "urn 0.7.0", input: "urn:Urn:NSS", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:Urn:NSS", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "urn 0.7.0", input: "urn:X-:nss", ours: false, reason: "RFC 8141 section 2 ends a NID with a letter or digit" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:ex:ex?+/", ours: false, reason: "RFC 8141 section 2 starts an r- or q-component with a pchar, not `/` or `?`" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:ex:ex?+?", ours: false, reason: "RFC 8141 section 2 starts an r- or q-component with a pchar, not `/` or `?`" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:ex:ex?=/", ours: false, reason: "RFC 8141 section 2 starts an r- or q-component with a pchar, not `/` or `?`" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:ex:ex?=?", ours: false, reason: "RFC 8141 section 2 starts an r- or q-component with a pchar, not `/` or `?`" },
    Difference { parser: "urn 0.7.0", input: "urn:foobar-:x", ours: false, reason: "RFC 8141 section 2 ends a NID with a letter or digit" },
    Difference { parser: "urn 0.7.0", input: "urn:ss--:nss", ours: false, reason: "RFC 8141 section 2 ends a NID with a letter or digit" },
    Difference { parser: "urn 0.7.0", input: "urn:urn:NSS", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:urn:NSS", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "urn 0.7.0", input: "urn:urn:user:123", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "sip-uri 0.3.0", input: "urn:urn:user:123", ours: false, reason: "RFC 2141 section 2.1 reserves the NID `urn`, and urn-rs keeps the reservation" },
    Difference { parser: "urn 0.7.0", input: "urn:xn--:nss", ours: false, reason: "RFC 8141 section 2 ends a NID with a letter or digit" },
    Difference { parser: "urn 0.7.0", input: "urn:yz-:nss", ours: false, reason: "RFC 8141 section 2 ends a NID with a letter or digit" },
];
