//! The literal macros give what a run-time parse gives.

use urn_rs::{Urn, component::Nid, nid, urn};

/// A named constant, which `urn!` accepts as well as a literal.
const TEXT: &str = "urn:ex:named";

/// A constant whose name a macro could shadow.
const URN: &str = "urn:ex:shadow";

/// A constant whose name a macro could shadow.
const NID: &str = "ex";

#[test]
fn literals_equal_their_runtime_parses() {
    const X: Urn<&str> = urn!("urn:isbn:0451450523");
    const N: Nid = nid!("ngsi-ld");
    assert_eq!(X, Urn::parse("urn:isbn:0451450523").unwrap());
    assert_eq!(X.parts(), Urn::parse("urn:isbn:0451450523").unwrap().parts());
    assert_eq!(urn!(concat!("urn:", "ex", ":a")), Urn::parse("urn:ex:a").unwrap());
    assert_eq!(urn!(TEXT).nss().as_str(), "named");
    assert_eq!(urn!(URN).nss().as_str(), "shadow");
    assert_eq!(nid!(NID).as_str(), "ex");
    assert_eq!(N, Nid::parse("ngsi-ld").unwrap());
    assert!(N.is_lowercase());
    assert_eq!(N.as_str(), "ngsi-ld");
}
