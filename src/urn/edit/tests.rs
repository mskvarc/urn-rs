//! `compose` and every setter give what parsing gives.

use std::{format, string::String};

use crate::{
    Urn,
    component::{FComponent, Nid, Nss, QComponent, RComponent},
    nid,
};

/// Inputs with every combination of components and cases.
const INPUTS: &[&str] = &[
    "urn:ex:a",
    "URN:EX:a%2f",
    "urn:ex:a?+r",
    "urn:ex:a?=q",
    "urn:ex:a#f",
    "urn:ex:a#",
    "urn:ex:a?+r%2a?=q%2B#f%2c",
    "urn:NGSI-LD:Building:store001?+x?=y=1&z#",
];

/// Checks that `urn` equals what parsing its text gives, layout and flags included.
fn assert_reparses(urn: &Urn) {
    let parsed = Urn::parse(urn.as_str()).unwrap();
    assert_eq!(urn.layout, parsed.layout, "{urn:?}");
}

/// `text` with `urn:` in lower case, which is how `compose` writes it, because the parts do not hold the scheme.
fn lowercase_scheme(text: &str) -> String {
    format!("urn:{}", text.split_at(4).1)
}

#[test]
fn compose_gives_back_every_urn() {
    for &input in INPUTS {
        let urn = Urn::parse(input).unwrap();
        let composed = Urn::compose(urn.parts());
        assert_eq!(composed, lowercase_scheme(input));
        assert_reparses(&composed);
        assert_eq!(Urn::compose(urn.into_parts()), composed);
        if input.starts_with("urn:") {
            assert_eq!(composed, urn);
        }
    }
}

#[test]
fn compose_reserves_the_exact_length() {
    for &input in INPUTS {
        let composed = Urn::compose(Urn::parse(input).unwrap().parts());
        let text: String = composed.into_inner();
        assert_eq!(text.capacity(), text.len(), "{input:?}");
    }
}

#[test]
fn each_setter_gives_what_parsing_gives() {
    for &target in INPUTS {
        for &source in INPUTS {
            let source_urn = Urn::parse(source).unwrap();
            let parts = source_urn.parts();
            let original = Urn::parse(target).unwrap();
            let mut urn: Urn = target.parse().unwrap();
            urn.set_nid(parts.nid);
            assert_reparses(&urn);
            urn.set_nss(parts.nss);
            assert_reparses(&urn);
            urn.set_r_component(parts.r_component);
            assert_reparses(&urn);
            urn.set_q_component(parts.q_component);
            assert_reparses(&urn);
            urn.set_f_component(parts.f_component);
            assert_reparses(&urn);
            let expected = (target.split_at(4).0, source.split_at(4).1);
            assert_eq!(urn.as_str().split_at(4), expected, "{target:?} set to {source:?}");
            let mut same: Urn = target.parse().unwrap();
            let own = original.parts();
            same.set_nid(own.nid);
            same.set_nss(own.nss);
            same.set_r_component(own.r_component);
            same.set_q_component(own.q_component);
            same.set_f_component(own.f_component);
            assert_eq!(same, original);
        }
    }
}

#[test]
fn removing_and_adding_components_in_order() {
    let mut urn: Urn = "urn:ex:a".parse().unwrap();
    urn.set_q_component(Some(QComponent::parse("x").unwrap()));
    assert_eq!(urn, "urn:ex:a?=x");
    urn.set_r_component(Some(RComponent::parse("y").unwrap()));
    assert_eq!(urn, "urn:ex:a?+y?=x");
    urn.set_f_component(Some(FComponent::parse("").unwrap()));
    assert_eq!(urn, "urn:ex:a?+y?=x#");
    urn.set_r_component(None);
    assert_eq!(urn, "urn:ex:a?=x#");
    urn.set_nid(nid!("BX"));
    assert_eq!(urn, "urn:BX:a?=x#");
    assert_reparses(&urn);
    urn.set_nss(Nss::parse("long/er").unwrap());
    urn.set_q_component(None);
    urn.set_f_component(None);
    assert_eq!(urn, "urn:BX:long/er");
    assert_reparses(&urn);
    urn.set_nid(Nid::parse("abcdef").unwrap());
    assert_eq!(urn.nss().as_str(), "long/er");
    assert_reparses(&urn);
}
