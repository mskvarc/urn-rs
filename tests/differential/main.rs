//! urn-rs 2.0 against 1.0.0, imported as `urn_rs_1`, on generated input.
//!
//! 1.0.0 is the oracle: 2.0 accepts and rejects what it does, finds the same components, and gives its normal form,
//! equivalence, encodings and decodings, except where the release notes of 2.0 or 2.1 list a change.

mod strategy;

use std::{borrow::Cow, collections::HashSet, str};

use proptest::{
    collection::vec,
    prelude::{ProptestConfig, Strategy, any, proptest},
    strategy::ValueTree,
    test_runner::{TestCaseError, TestRunner},
};
use strategy::{cases, component_text, inputs};
use urn_rs::{
    Urn,
    component::{FComponent, Nss, QComponent, QParam, RComponent},
    error::Component,
};
use urn_rs_1::{Error as Error1, UrnSlice, percent};

/// The variant of 1.0.0's error for the component of a 2.0 error.
const fn error_1(component: Option<Component>) -> Option<Error1> {
    match component {
        None => Some(Error1::InvalidScheme),
        Some(Component::Nid) => Some(Error1::InvalidNid),
        Some(Component::Nss) => Some(Error1::InvalidNss),
        Some(Component::RComponent) => Some(Error1::InvalidRComponent),
        Some(Component::QComponent) => Some(Error1::InvalidQComponent),
        Some(Component::FComponent) => Some(Error1::InvalidFComponent),
        Some(_) => None,
    }
}

/// Whether two optional components are equal after ASCII lowercasing.
const fn same(v2: Option<&str>, v1: Option<&str>) -> bool {
    match (v2, v1) {
        (Some(v2), Some(v1)) => v2.eq_ignore_ascii_case(v1),
        (None, None) => true,
        _ => false,
    }
}

/// `text` with the NID `urn` replaced by another one. 1.0.0 rejects that NID, which RFC 2141 section 2.1 reserved, and
/// 2.1 treats it as any other, after RFC 8141.
fn without_nid_urn(text: &str) -> Cow<'_, str> {
    let Some((scheme, rest)) = text.split_once(':') else {
        return Cow::Borrowed(text);
    };
    let (nid, after) = rest.split_at(rest.find(':').unwrap_or(rest.len()));
    if nid.eq_ignore_ascii_case("urn") {
        Cow::Owned(format!("{scheme}:nid{after}"))
    } else {
        Cow::Borrowed(text)
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// Every case is accepted or rejected exactly as by 1.0.0, and a rejection names the component of 1.0.0's
    /// error. 1.0.0 gets a text with the NID `urn` under another NID.
    #[test]
    fn acceptance_matches_1_0_0(text in inputs()) {
        match (Urn::parse(text.as_str()), UrnSlice::try_from(&*without_nid_urn(&text))) {
            (Ok(_), Ok(_)) => {}
            (Err(v2), Err(v1)) => {
                assert_eq!(error_1(v2.component()), Some(v1), "{text:?}: {v2}");
            }
            (v2, v1) => return Err(TestCaseError::fail(format!("{text:?}: 2.0 {v2:?}, 1.0.0 {v1:?}"))),
        }
    }

    /// The components of an accepted case equal 1.0.0's after ASCII lowercasing, because 1.0.0 changed case and
    /// nothing else.
    #[test]
    fn components_match_1_0_0(text in inputs()) {
        if let (Ok(v2), Ok(v1)) = (Urn::parse(text.as_str()), UrnSlice::try_from(text.as_str())) {
            assert!(same(Some(v2.nid().as_str()), Some(v1.nid())), "nid {text:?}");
            assert!(same(Some(v2.nss().as_str()), Some(v1.nss())), "nss {text:?}");
            assert!(same(v2.r_component().map(|r| r.as_str()), v1.r_component()), "r {text:?}");
            assert!(same(v2.q_component().map(|q| q.as_str()), v1.q_component()), "q {text:?}");
            assert!(same(v2.f_component().map(|f| f.as_str()), v1.f_component()), "f {text:?}");
            let pairs_2: Vec<(&str, Option<&str>)> = v2.q_component().into_iter().flat_map(|q| q.pairs()).map(|(key, value)| (key.as_str(), value.map(|value| value.as_str()))).collect();
            let pairs_1: Vec<(String, Option<String>)> = v1.q_pairs().map(|(key, value)| (key.to_owned(), value.map(str::to_owned))).collect();
            assert_eq!(pairs_2.len(), pairs_1.len(), "pairs {text:?}");
            for ((key_2, value_2), (key_1, value_1)) in pairs_2.into_iter().zip(&pairs_1) {
                assert!(same(Some(key_2), Some(key_1)) && same(value_2, value_1.as_deref()), "pairs {text:?}");
            }
        }
    }

    /// `parse` and `parse_const` give the same components and flags, or the same error.
    #[test]
    fn runtime_and_const_scanners_agree(text in inputs()) {
        match (Urn::parse(text.as_str()), Urn::parse_const(text.as_str())) {
            (Ok(runtime), Ok(constant)) => {
                assert_eq!(runtime.parts(), constant.parts(), "{text:?}");
                assert_eq!(runtime.is_normalized(), constant.is_normalized(), "{text:?}");
                assert_eq!(runtime.assigned_name().is_normalized(), constant.assigned_name().is_normalized(), "{text:?}");
            }
            (Err(runtime), Err(constant)) => assert_eq!(runtime, constant, "{text:?}"),
            (runtime, constant) => return Err(TestCaseError::fail(format!("{text:?}: runtime {runtime:?}, const {constant:?}"))),
        }
    }

    /// Normalising is idempotent, every URN is equivalent to its normal form, and the flags match the normal form.
    #[test]
    fn normal_form_properties_hold(text in inputs()) {
        if let Ok(urn) = Urn::parse(text.as_str()) {
            let normal = urn.normalized();
            assert_eq!(normal.normalized().as_str(), normal.as_str(), "{text:?}");
            assert!(urn.equivalent(&normal) && normal.equivalent(&urn), "{text:?}");
            assert_eq!(urn.is_normalized(), normal.as_str() == urn.as_str(), "{text:?}");
            assert_eq!(urn.assigned_name().is_normalized(), normal.assigned_name().as_str() == urn.assigned_name().as_str(), "{text:?}");
        }
    }

    /// The normal form is 1.0.0's text.
    #[test]
    fn normal_form_matches_1_0_0(text in inputs()) {
        if let (Ok(v2), Ok(v1)) = (Urn::parse(text.as_str()), UrnSlice::try_from(text.as_str())) {
            assert_eq!(v2.normalized().as_str(), v1.as_str(), "{text:?}");
            assert_eq!(v2.is_normalized(), text == v1.as_str(), "{text:?}");
            let owned: Urn = text.parse().unwrap();
            assert_eq!(owned.into_normalized().as_str(), v1.as_str(), "{text:?}");
        }
    }

    /// Equivalence is 1.0.0's `==`.
    #[test]
    fn equivalence_matches_1_0_0(a in inputs(), b in inputs()) {
        for (a, b) in [(a.as_str(), b.as_str()), (a.as_str(), a.as_str())] {
            if let (Ok(a2), Ok(b2), Ok(a1), Ok(b1)) = (Urn::parse(a), Urn::parse(b), UrnSlice::try_from(a), UrnSlice::try_from(b)) {
                assert_eq!(a2.equivalent(&b2), a1 == b1, "{a:?} {b:?}");
                assert_eq!(a2.assigned_name().normalized() == b2.assigned_name().normalized(), a1 == b1, "{a:?} {b:?}");
            }
        }
    }

    /// Equivalence on pairs built to be equivalent often: the same URN with case and the optional components changed.
    #[test]
    fn equivalence_matches_1_0_0_on_variants(text in inputs(), flips in vec(any::<bool>(), 64), cut in any::<bool>()) {
        if let Ok(urn) = Urn::parse(text.as_str()) {
            let mut variant: String = text.chars().zip(flips.iter().cycle()).map(|(character, &flip)| if flip { character.to_ascii_uppercase() } else { character }).collect();
            if cut {
                variant.truncate(urn.assigned_name().as_str().len());
            }
            if let (Ok(b2), Ok(a1), Ok(b1)) = (Urn::parse(variant.as_str()), UrnSlice::try_from(text.as_str()), UrnSlice::try_from(variant.as_str())) {
                assert_eq!(urn.equivalent(&b2), a1 == b1, "{text:?} {variant:?}");
            }
        }
    }

    /// Each encoder gives 1.0.0's output for non-empty text.
    #[test]
    fn encoders_match_1_0_0(text in any::<String>().prop_filter("non-empty", |text| !text.is_empty())) {
        assert_eq!(Nss::encode(&text), percent::encode_nss(&text).unwrap(), "{text:?}");
        assert_eq!(RComponent::encode(&text), percent::encode_r_component(&text).unwrap(), "{text:?}");
        assert_eq!(QComponent::encode(&text), percent::encode_q_component(&text).unwrap(), "{text:?}");
        assert_eq!(QParam::encode(&text), percent::encode_q_param(&text), "{text:?}");
        assert_eq!(FComponent::encode(&text), percent::encode_f_component(&text).unwrap(), "{text:?}");
    }

    /// The encoders on text made of the characters the encoders treat specially.
    #[test]
    fn encoders_match_1_0_0_on_component_text(text in component_text().prop_filter("non-empty", |text| !text.is_empty())) {
        assert_eq!(Nss::encode(&text), percent::encode_nss(&text).unwrap(), "{text:?}");
        assert_eq!(RComponent::encode(&text), percent::encode_r_component(&text).unwrap(), "{text:?}");
        assert_eq!(QComponent::encode(&text), percent::encode_q_component(&text).unwrap(), "{text:?}");
        assert_eq!(QParam::encode(&text), percent::encode_q_param(&text), "{text:?}");
        assert_eq!(FComponent::encode(&text), percent::encode_f_component(&text).unwrap(), "{text:?}");
    }

    /// Decoding a valid component gives the bytes of 1.0.0's decoder, which also requires UTF-8.
    #[test]
    fn decoders_match_1_0_0(text in component_text()) {
        let checks: [(Option<Vec<u8>>, Option<String>); 4] = [
            (Nss::parse(&text).ok().map(|c| c.decode().into_bytes().into_owned()), percent::decode_nss(&text).ok()),
            (RComponent::parse(&text).ok().map(|c| c.decode().into_bytes().into_owned()), percent::decode_r_component(&text).ok()),
            (QComponent::parse(&text).ok().map(|c| c.decode().into_bytes().into_owned()), percent::decode_q_component(&text).ok()),
            (FComponent::parse(&text).ok().map(|c| c.decode().into_bytes().into_owned()), percent::decode_f_component(&text).ok()),
        ];
        for (index, (v2, v1)) in checks.into_iter().enumerate() {
            if let Some(v1) = v1 {
                assert_eq!(v2.as_deref(), Some(v1.as_bytes()), "decoder {index}, {text:?}");
            } else if let Some(bytes) = v2 {
                assert!(str::from_utf8(&bytes).is_err(), "decoder {index}: 1.0.0 rejects {text:?}, 2.0 decodes it to UTF-8");
            }
        }
    }

    /// Decoding the keys and values of a q-component gives what 1.0.0's `decode_q_param` gives for the same text.
    #[test]
    fn q_params_decode_as_in_1_0_0(text in component_text()) {
        let text = format!("k={text}");
        if let Ok(q) = QComponent::parse(&text) {
            for param in q.pairs().flat_map(|(key, value)| [Some(key), value]).flatten() {
                match percent::decode_q_param(param.as_str()) {
                    Ok(v1) => assert_eq!(&*param.decode().into_bytes(), v1.as_bytes(), "{text:?}"),
                    Err(_) => assert!(param.decode().into_utf8().is_err(), "{text:?}"),
                }
            }
        }
    }
}

/// The generator yields enough valid URNs, and enough of each kind of rejection, for the properties above to bite.
#[test]
fn the_generator_covers_valid_and_invalid_urns() {
    let mut runner = TestRunner::deterministic();
    let strategy = inputs();
    let mut valid = 0;
    let mut components = HashSet::new();
    for _ in 0..10_000 {
        let text = strategy.new_tree(&mut runner).unwrap().current();
        match Urn::parse(text.as_str()) {
            Ok(urn) => {
                valid += 1;
                components.insert((urn.r_component().is_some(), urn.q_component().is_some(), urn.f_component().is_some()));
            }
            Err(error) => {
                components.insert((false, false, error.component().is_none()));
            }
        }
    }
    assert!(valid > 800, "only {valid} of 10,000 generated inputs are valid");
    assert!(components.len() >= 8, "{components:?}");
}
