//! The generators of random input, and how many cases each property runs.

use std::env;

use proptest::{
    prelude::{Just, Strategy, any, prop, prop_oneof},
    sample::select,
};

/// The schemes of generated URNs. A generated text starts with one of them, or with probability 1/8 with a non-scheme.
const SCHEMES: &[&str] = &["urn:", "URN:", "uRn:"];

/// Texts that are not the scheme `urn:`.
const NON_SCHEMES: &[&str] = &["", "ur", "urn", "urx:", "url:", "urn ", "urnx:", ":"];

/// The valid NIDs of generated URNs.
const NIDS: &[&str] = &["ex", "EXAMPLE", "ngsi-ld", "a-b", "abcdefghijklmnopqrstuvwxyz012345"];

/// The invalid NIDs of generated URNs.
const BAD_NIDS: &[&str] = &["urn", "-a", "a-", "a", "abcdefghijklmnopqrstuvwxyz0123456", "a_b"];

/// The pieces of a generated NSS that an NSS may hold anywhere but at its start.
const NSS_PIECES: &[&str] = &["a", "A", ":", "/", "%2c", "%2C", "~", "&", "@"];

/// The pieces of a generated NSS that make it invalid.
const BAD_NSS_PIECES: &[&str] = &["%zz", "%", "?", "é", " "];

/// The pieces of a generated r-, q- or f-component that often keep it valid: those of the NSS and the delimiters.
const COMPONENT_PIECES: &[&str] = &["a", "A", ":", "/", "%2c", "%2C", "~", "&", "@", "?", "?+", "?=", "#"];

/// Characters inserted as noise.
const NOISE: &[char] = &['?', '#', '%', '/', ' ', 'é', '+', '=', ':', '-', '\u{0}', 'Z'];

/// Up to `max` pieces, joined, each from `good` nine times in ten and from `bad` otherwise.
fn joined(good: &'static [&'static str], bad: &'static [&'static str], max: usize) -> impl Strategy<Value = String> {
    let piece = prop_oneof![9 => select(good), 1 => select(bad)];
    prop::collection::vec(piece, 0..=max).prop_map(|pieces| pieces.concat())
}

/// A component with its delimiter, or nothing.
fn component(delimiter: &'static str) -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        joined(COMPONENT_PIECES, BAD_NSS_PIECES, 6).prop_map(move |text| format!("{delimiter}{text}"))
    ]
}

/// URNs assembled from valid and invalid pieces, with one noise character in a quarter of them.
pub(crate) fn assembled() -> impl Strategy<Value = String> {
    let scheme = prop_oneof![7 => select(SCHEMES), 1 => select(NON_SCHEMES)];
    let nid = prop_oneof![4 => select(NIDS), 1 => select(BAD_NIDS)];
    let parts = (
        scheme,
        nid,
        joined(NSS_PIECES, BAD_NSS_PIECES, 6),
        component("?+"),
        component("?="),
        component("#"),
    );
    let urn = parts.prop_map(|(scheme, nid, nss, r, q, f)| format!("{scheme}{nid}:{nss}{r}{q}{f}"));
    let noise = prop_oneof![3 => Just(None), 1 => (any::<prop::sample::Index>(), select(NOISE)).prop_map(Some)];
    (urn, noise).prop_map(|(mut urn, noise)| {
        if let Some((index, character)) = noise {
            let boundaries: Vec<usize> = urn.char_indices().map(|(at, _)| at).chain([urn.len()]).collect();
            urn.insert(*index.get(&boundaries), character);
        }
        urn
    })
}

/// Arbitrary strings, which are almost never URNs.
pub(crate) fn arbitrary() -> impl Strategy<Value = String> {
    any::<String>()
}

/// Both strategies: assembled URNs four times in five, and arbitrary strings otherwise.
pub(crate) fn inputs() -> impl Strategy<Value = String> {
    prop_oneof![4 => assembled(), 1 => arbitrary()]
}

/// The text of one component, built from the pieces of the q-component without the delimiters, for the encoders and
/// decoders.
pub(crate) fn component_text() -> impl Strategy<Value = String> {
    joined(
        &["a", "Z", ":", "/", "?", "%2c", "%2C", "%C3%A9", "%FF", "%00", "~", "&", "=", "+", "@", "!"],
        &["é", " ", "#", "%"],
        8,
    )
}

/// The number of cases of each property: `PROPTEST_CASES` when set, 8 under Miri, and 2,000 otherwise.
pub(crate) fn cases() -> u32 {
    env::var("PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(if cfg!(miri) { 8 } else { 2_000 })
}
