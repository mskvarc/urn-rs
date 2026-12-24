//! Over the valid and invalid cases of the corpus, acceptance agrees with each URN crate that is strict about RFC 8141,
//! except the cases in `known_differences.rs`, each with its RFC reason.

mod known_differences;

use sip_uri::{UriParse, UrnUri};
use urn_rs::Urn;

use crate::cases::{INVALID, VALID};

/// A parser's name, and a function that says whether it accepts a text.
type Parser = (&'static str, fn(&str) -> bool);

/// Each parser under its name.
const PARSERS: &[Parser] = &[
    ("urn 0.7.0", |text| urn::UrnSlice::try_from(text).is_ok()),
    ("sip-uri 0.3.0", |text| UrnUri::parse_strict(text).is_ok()),
];

#[test]
fn acceptance_agrees_with_other_parsers() {
    let inputs = VALID.iter().map(|case| case.input).chain(INVALID.iter().map(|case| case.input));
    let mut differences = Vec::new();
    for input in inputs {
        let ours = Urn::parse(input).is_ok();
        for &(name, accepts) in PARSERS {
            if accepts(input) != ours {
                differences.push((name, input, ours));
            }
        }
    }
    assert!(
        known_differences::CASES.iter().all(|case| !case.reason.is_empty()),
        "every listed difference gives its reason"
    );
    let known: Vec<(&str, &str, bool)> = known_differences::CASES.iter().map(|case| (case.parser, case.input, case.ours)).collect();
    let unknown: Vec<_> = differences.iter().filter(|difference| !known.contains(difference)).collect();
    let stale: Vec<_> = known.iter().filter(|case| !differences.contains(case)).collect();
    assert!(
        unknown.is_empty() && stale.is_empty(),
        "unlisted differences {unknown:#?}\nlisted differences that no longer occur {stale:#?}"
    );
}
