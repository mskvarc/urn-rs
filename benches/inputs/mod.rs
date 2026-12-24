//! The inputs of the benchmarks of urn-rs and of the comparison benchmarks, by case name.

use std::iter;

/// The inputs of the parse benchmarks, by case name.
pub(crate) const INPUTS: &[(&str, &str)] = &[
    ("isbn", "urn:isbn:0451450523"),
    ("ngsi-ld", "urn:ngsi-ld:Building:store001"),
    ("uuid", "urn:uuid:6e8bc430-9c3a-11d9-9669-0800200c9a66"),
    ("weather-q", "urn:example:weather?=op=map&lat=39.56&lon=-104.85&datetime=1969-07-21T02:56:15Z"),
    ("components", "urn:example:foo?+res:x?=a=1&b=2#frag"),
    ("mixed-case", "uRn:eXaMpLe:Foo-Bar"),
    ("escapes", "urn:example:%3d%3a%2f%40%21"),
];

/// The typical-URN corpus: the seven inputs of [`INPUTS`].
pub(crate) fn typical_corpus() -> Vec<&'static str> {
    INPUTS.iter().map(|&(_, text)| text).collect()
}

/// The NGSI-LD corpus: eight entity IDs of typical shapes, most with a UUID.
pub(crate) const NGSI_LD_CORPUS: &[&str] = &[
    "urn:ngsi-ld:Building:6e8bc430-9c3a-11d9-9669-0800200c9a66",
    "urn:ngsi-ld:Vehicle:0f1a6c2e-8d5b-4c3a-9e7f-1b2c3d4e5f60",
    "urn:ngsi-ld:Sensor:7a9b0c1d-2e3f-4a5b-8c7d-9e0f1a2b3c4d",
    "urn:ngsi-ld:Device:c0ffee00-1234-4abc-9def-0123456789ab",
    "urn:ngsi-ld:Parking:3f2504e0-4f89-41d3-9a0c-0305e82c3301",
    "urn:ngsi-ld:Building:store001",
    "urn:ngsi-ld:Room:r42",
    "urn:uuid:6e8bc430-9c3a-11d9-9669-0800200c9a66",
];

/// A 200-byte NSS with `%2F` every few bytes.
pub(crate) fn escaped_nss() -> String {
    let mut text = String::from("urn:example:");
    while text.len() < 212 {
        text.push_str("abcd%2F");
    }
    text.truncate(212);
    while text.ends_with('%') || text.ends_with("%2") {
        text.pop();
    }
    text
}

/// A 1 KiB NSS of plain characters.
pub(crate) fn long_nss() -> String {
    let mut text = String::from("urn:example:");
    text.extend(iter::repeat_n('a', 1024));
    text
}

/// 1,024 URNs of varied shapes, the same on every run: NIDs of 2 to 12 bytes, some in upper case, NSSs of 3 to 60
/// bytes with an escape in some, and r-, q- and f-components in some. Parsed in order, their lengths and stops vary
/// too much for the branch predictor to learn, unlike a case that repeats one input.
pub(crate) fn generated() -> Vec<String> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move |bound: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % bound).unwrap_or(0)
    };
    #[expect(clippy::indexing_slicing, reason = "the index is taken modulo the length")]
    let pick = |alphabet: &[u8], k: usize| char::from(alphabet[k % alphabet.len()]);
    let nid_bytes = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let nss_bytes = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._:/";
    (0..1024)
        .map(|_| {
            let mut text = String::from("urn:");
            let nid_len = 2 + next(11);
            for k in 0..nid_len {
                let byte = pick(nid_bytes, next(36));
                text.push(if k > 0 && k + 1 < nid_len && next(8) == 0 { '-' } else { byte });
            }
            if next(8) == 0 {
                text.make_ascii_uppercase();
            }
            text.push(':');
            for _ in 0..3 + next(58) {
                if next(24) == 0 {
                    text.push_str("%2F");
                } else {
                    text.push(pick(nss_bytes, next(66)));
                }
            }
            if next(8) == 0 {
                text.push_str("?+r");
            }
            if next(6) == 0 {
                text.push_str("?=a=1&b=2");
            }
            if next(8) == 0 {
                text.push_str("#frag");
            }
            text
        })
        .collect()
}

/// The parse cases, by name: each single input, the two long NSSs, both corpora and the generated URNs.
pub(crate) fn parse_cases() -> Vec<(String, Vec<String>)> {
    let mut cases: Vec<(String, Vec<String>)> = INPUTS.iter().map(|&(name, text)| (name.to_owned(), vec![text.to_owned()])).collect();
    cases.push(("escaped-200".to_owned(), vec![escaped_nss()]));
    cases.push(("nss-1k".to_owned(), vec![long_nss()]));
    cases.push(("typical-corpus".to_owned(), typical_corpus().into_iter().map(str::to_owned).collect()));
    cases.push(("ngsi-ld-corpus".to_owned(), NGSI_LD_CORPUS.iter().map(|&text| text.to_owned()).collect()));
    cases.push(("generated-1k".to_owned(), generated()));
    cases
}
