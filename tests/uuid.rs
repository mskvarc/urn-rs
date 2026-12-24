//! A UUID becomes a `urn:uuid:` URN and comes back.

use proptest::prelude::{ProptestConfig, any, proptest};
use urn_rs::Urn;
use uuid::Uuid;

#[test]
fn the_nil_uuid_gives_its_urn() {
    let urn = Urn::from(Uuid::nil());
    assert_eq!(urn, "urn:uuid:00000000-0000-0000-0000-000000000000");
    assert!(urn.is_normalized());
    assert_eq!(urn.parts(), Urn::parse(urn.as_str()).unwrap().parts());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_000))]

    #[test]
    fn every_uuid_comes_back(bits in any::<u128>()) {
        let uuid = Uuid::from_u128(bits);
        let urn = Urn::from(uuid);
        assert_eq!(urn.to_uuid(), Some(uuid));
        let parsed: Urn = urn.as_str().parse().unwrap();
        assert_eq!(parsed.parts(), urn.parts());
        assert_eq!(parsed.is_normalized(), urn.is_normalized());
    }
}

#[test]
fn to_uuid_reads_only_the_hyphenated_form() {
    let cases = [
        ("URN:UUID:6E8BC430-9C3A-11D9-9669-0800200C9A66", true),
        ("urn:uuid:6e8bc4309c3a11d996690800200c9a66", false),
        ("urn:uuid:6e8bc430-9c3a-11d9-9669-0800200c9a66#f", true),
        ("urn:uuid:6e8bc430-9c3a-11d9-9669-0800200c9a6g", false),
        ("urn:uuid:6e8bc430-9c3a-11d9-96690-800200c9a66", false),
        ("urn:isbn:0451450523", false),
    ];
    for (input, some) in cases {
        assert_eq!(Urn::parse(input).unwrap().to_uuid().is_some(), some, "{input:?}");
    }
}
