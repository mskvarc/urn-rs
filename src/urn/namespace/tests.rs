//! The normal form under the rules of the namespace.

use proptest::{
    option,
    prelude::{Strategy, any, proptest},
    sample::select,
};
use std::{borrow::Cow, format, string::String};

use crate::Urn;

/// The UUID of the example in RFC 4122 section 3 and RFC 9562 section 4, in upper case.
const UPPER: &str = "F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6";

/// The same UUID in lower case.
const LOWER: &str = "f81d4fae-7dec-11d0-a765-00a0c91e6bf6";

/// Checks the namespace form of `text`, borrowed and owned, and that it is its own normal form and keeps the layout.
fn check(text: &str, expected: &str) {
    let urn = Urn::parse(text).unwrap();
    let form = urn.normalized_for_namespace();
    assert_eq!(form.as_str(), expected, "{text:?}");
    let parsed = Urn::parse(expected).unwrap();
    assert_eq!(form.layout, parsed.layout, "{text:?}");
    assert_eq!(form.normalized_for_namespace().as_str(), expected, "{text:?}: twice");
    assert!(form.is_normalized(), "{text:?}");
    let owned: Urn = text.parse().unwrap();
    let owned = owned.into_normalized_for_namespace();
    assert_eq!(owned.as_str(), expected, "{text:?}: owned");
    assert_eq!(owned.layout, parsed.layout, "{text:?}: owned");
}

#[test]
fn a_uuid_is_written_in_lower_case() {
    let expected = format!("urn:uuid:{LOWER}");
    for text in [
        format!("urn:uuid:{UPPER}"),
        format!("URN:UUID:{UPPER}"),
        format!("urn:Uuid:{LOWER}"),
        String::from("urn:uuid:f81D4fae-7Dec-11d0-A765-00a0C91e6bF6"),
        expected.clone(),
    ] {
        check(&text, &expected);
    }
    check("urn:uuid:FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF", "urn:uuid:ffffffff-ffff-ffff-ffff-ffffffffffff");
}

#[test]
fn the_other_components_of_a_uuid_urn_keep_their_case() {
    check(&format!("urn:uuid:{UPPER}?+R%2a?=Q%2b#F%2c"), &format!("urn:uuid:{LOWER}?+R%2A?=Q%2B#F%2C"));
}

#[test]
fn the_form_of_the_assigned_name_leaves_the_other_components_out() {
    for text in [format!("urn:uuid:{UPPER}?+r"), format!("URN:UUID:{LOWER}?=q#f"), format!("urn:uuid:{UPPER}")] {
        let urn = Urn::parse(&*text).unwrap();
        assert_eq!(urn.assigned_name().normalized_for_namespace(), *format!("urn:uuid:{LOWER}"), "{text:?}");
    }
}

#[test]
fn an_nss_that_is_no_uuid_keeps_its_case() {
    for text in [
        "urn:uuid:F81D4FAE7DEC11D0A76500A0C91E6BF6",
        "urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF",
        "urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF60",
        "urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BFG",
        "urn:uuid:F81D4FAE-7DEC-11D0-A7650-0A0C91E6BF6",
        "urn:uuid:F81D4FAE-7DEC-11D0-A765:00A0C91E6BF6",
        "urn:uuid:F81D4FAE07DEC-11D0-A765-00A0C91E6BF6",
        "urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6B%41",
    ] {
        assert_eq!(Urn::parse(text).unwrap().normalized_for_namespace().as_str(), text);
    }
}

#[test]
fn no_other_namespace_has_a_rule() {
    for text in [
        // A UUID inside the name of another namespace.
        "urn:ngsi-ld:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6",
        "urn:uuid-x:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6",
        // RFC 9039 section 3.2.1: "The rest of the DEV URN is compared in a case-sensitive manner."
        "urn:dev:mac:0024BEFFFF804FF1",
        // RFC 5134, the registration of `epc`: "The entire URN is case-sensitive."
        "urn:epc:id:sgtin:0614141.107346.ABC",
        "urn:isbn:0-88-73-08-66-X",
        "urn:example:A",
    ] {
        assert_eq!(Urn::parse(text).unwrap().normalized_for_namespace().as_str(), text);
    }
}

#[test]
fn normal_text_is_borrowed_and_owned_text_keeps_its_buffer() {
    let text = format!("urn:uuid:{LOWER}");
    assert!(matches!(Urn::parse(&*text).unwrap().normalized_for_namespace().into_inner(), Cow::Borrowed(_)));
    let owned: Urn = format!("URN:UUID:{UPPER}").parse().unwrap();
    let pointer = owned.as_str().as_ptr();
    assert_eq!(owned.into_normalized_for_namespace().as_str().as_ptr(), pointer);
}

/// Texts near a `uuid` URN: a UUID in mixed case under one of four NIDs, whole or with one character replaced.
fn near_uuid() -> impl Strategy<Value = String> {
    let nid = select(&["uuid", "UUID", "uuId", "guid"][..]);
    let change = option::of((0usize..36, select(&['-', 'g', 'G', '0', 'A', ':'][..])));
    (nid, any::<u128>(), any::<u64>(), change).prop_map(|(nid, digits, cases, change)| {
        let mut uuid = format!("{digits:032x}");
        for at in [8, 13, 18, 23] {
            uuid.insert(at, '-');
        }
        let cased = uuid
            .char_indices()
            .map(|(at, digit)| if cases >> at & 1 == 1 { digit.to_ascii_uppercase() } else { digit });
        let changed = cased
            .enumerate()
            .map(|(at, digit)| change.filter(|&(place, _)| place == at).map_or(digit, |(_, new)| new));
        format!("urn:{nid}:{}", changed.collect::<String>())
    })
}

proptest! {
    /// The NSS is in lower case exactly when it is a UUID of the `uuid` namespace, and otherwise the form is the one of
    /// `normalized()`.
    #[test]
    fn only_a_uuid_changes_case(text in near_uuid()) {
        let urn = Urn::parse(text.as_str()).unwrap();
        let form = urn.normalized_for_namespace();
        let groups = || urn.nss().as_str().split('-');
        let is_uuid = urn.nid() == "uuid" && groups().map(str::len).eq([8, 4, 4, 4, 12]) && groups().all(|group| group.bytes().all(|byte| byte.is_ascii_hexdigit()));
        #[cfg(feature = "uuid1")]
        assert_eq!(urn.to_uuid().is_some(), is_uuid, "{text:?}");
        if is_uuid {
            assert_eq!(form.as_str(), text.to_ascii_lowercase());
        } else {
            assert_eq!(form.as_str(), urn.normalized().as_str());
        }
    }
}
