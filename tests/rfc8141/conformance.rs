//! Conformance to RFC 8141 over the cases of `cases`: syntax, normal form and equivalence. Every case runs through every
//! constructor the feature set has.

use std::{
    ops::Deref,
    panic::{self, AssertUnwindSafe},
};

use urn_rs::Urn;
#[cfg(feature = "alloc")]
use urn_rs::{
    Parts,
    component::{FComponent, Nid, Nss, QComponent, RComponent},
};

use crate::cases::{EQUIVALENCE, Equiv, INVALID, Invalid, VALID, Valid};

/// Runs `check` on every case and fails once at the end, listing every case that failed.
fn run_all<T>(kind: &str, cases: &[T], check: impl Fn(&T)) {
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|case| panic::catch_unwind(AssertUnwindSafe(|| check(case))).err())
        .map(|payload| {
            payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default()
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} {kind} cases failed:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

/// Checks the components of `urn`, parsed from `case.input`, as written.
fn assert_written(case: &Valid, urn: &Urn<&str>) {
    let ctx = format!("{:?} ({})", case.input, case.source);
    let same = |actual: Option<&str>, expected: Option<&str>| match (actual, expected) {
        (Some(actual), Some(expected)) => actual.eq_ignore_ascii_case(expected),
        (None, None) => true,
        _ => false,
    };
    assert_eq!(urn.as_str(), case.input, "as_str, {ctx}");
    assert!(same(Some(urn.nid().as_str()), Some(case.nid)), "nid {:?}, {ctx}", urn.nid());
    assert!(same(Some(urn.nss().as_str()), Some(case.nss)), "nss {:?}, {ctx}", urn.nss());
    assert!(
        same(urn.r_component().map(|r| r.as_str()), case.r),
        "r-component {:?}, {ctx}",
        urn.r_component()
    );
    assert!(
        same(urn.q_component().map(|q| q.as_str()), case.q),
        "q-component {:?}, {ctx}",
        urn.q_component()
    );
    assert!(
        same(urn.f_component().map(|f| f.as_str()), case.f),
        "f-component {:?}, {ctx}",
        urn.f_component()
    );
}

/// Checks that the components of `urn` equal the expected ones exactly.
fn assert_exact<S: Deref<Target = str>>(case: &Valid, urn: &Urn<S>, path: &str) {
    let ctx = format!("{path}: {:?} ({})", case.input, case.source);
    assert_eq!(urn.as_str(), case.normalized, "normal form, {ctx}");
    assert_eq!(urn.nid().as_str(), case.nid, "nid, {ctx}");
    assert_eq!(urn.nss().as_str(), case.nss, "nss, {ctx}");
    assert_eq!(urn.r_component().map(|r| r.as_str()), case.r, "r-component, {ctx}");
    assert_eq!(urn.q_component().map(|q| q.as_str()), case.q, "q-component, {ctx}");
    assert_eq!(urn.f_component().map(|f| f.as_str()), case.f, "f-component, {ctx}");
    assert!(urn.is_normalized(), "is_normalized, {ctx}");
}

#[test]
fn valid_cases_parse_to_expected_parts() {
    run_all("valid", VALID, check_valid);
}

fn check_valid(case: &Valid) {
    let ctx = format!("{:?} ({})", case.input, case.source);
    let urn = Urn::parse(case.input).unwrap_or_else(|error| panic!("parse: {ctx}: {error}"));
    assert_written(case, &urn);
    let constant = Urn::parse_const(case.input).unwrap_or_else(|error| panic!("parse_const: {ctx}: {error}"));
    assert_eq!(constant.parts(), urn.parts(), "parse_const, {ctx}");
    assert_eq!(constant.is_normalized(), urn.is_normalized(), "parse_const flags, {ctx}");
    assert_eq!(
        constant.assigned_name().is_normalized(),
        urn.assigned_name().is_normalized(),
        "parse_const flags, {ctx}"
    );
    assert_eq!(urn.is_normalized(), case.input == case.normalized, "is_normalized, {ctx}");
    let again = Urn::parse(case.normalized).unwrap_or_else(|error| panic!("re-parse of the normal form, {ctx}: {error}"));
    assert_exact(case, &again, "re-parse");
    assert!(urn.equivalent(&again), "equivalent to the normal form, {ctx}");
    #[cfg(feature = "alloc")]
    check_valid_owned(case, &urn);
}

#[cfg(feature = "alloc")]
fn check_valid_owned(case: &Valid, urn: &Urn<&str>) {
    let ctx = format!("{:?} ({})", case.input, case.source);
    assert_exact(case, &urn.normalized(), "normalized");
    // The one UUID among the cases is in lower case, so the rule of its namespace changes nothing.
    assert_exact(case, &urn.normalized_for_namespace(), "normalized_for_namespace");
    let assigned = urn.assigned_name();
    assert_eq!(
        assigned.is_normalized(),
        assigned.normalized().as_str() == assigned.as_str(),
        "assigned-name flag, {ctx}"
    );
    let owned: Urn = case.input.parse().unwrap_or_else(|error| panic!("FromStr: {ctx}: {error}"));
    assert_eq!(owned, *urn, "FromStr, {ctx}");
    assert_eq!(Urn::try_from(case.input).unwrap().parts(), urn.parts(), "TryFrom<&str>, {ctx}");
    assert_eq!(Urn::try_from(case.input.to_owned()).unwrap().parts(), urn.parts(), "TryFrom<String>, {ctx}");
    assert_exact(case, &owned.into_normalized(), "into_normalized");
    assert_exact(case, &Urn::parse_normalized(case.input).unwrap(), "parse_normalized");
    let parts = Parts {
        r_component: case
            .r
            .map(|r| RComponent::parse(r).unwrap_or_else(|error| panic!("r-component: {ctx}: {error}"))),
        q_component: case
            .q
            .map(|q| QComponent::parse(q).unwrap_or_else(|error| panic!("q-component: {ctx}: {error}"))),
        f_component: case
            .f
            .map(|f| FComponent::parse(f).unwrap_or_else(|error| panic!("f-component: {ctx}: {error}"))),
        ..Parts::new(Nid::parse(case.nid).unwrap(), Nss::parse(case.nss).unwrap())
    };
    assert_exact(case, &Urn::compose(parts), "compose");
}

/// Over every pair of valid cases, `==`, `Hash` and `Ord` agree with `as_str()` in every storage.
#[cfg(feature = "alloc")]
#[test]
fn identity_follows_the_text_over_every_pair_of_valid_cases() {
    use std::{borrow::Cow, collections::hash_map::RandomState, hash::BuildHasher, sync::Arc};
    let state = RandomState::new();
    for a in VALID {
        let borrowed = Urn::parse(a.input).unwrap();
        let cow = Urn::parse(Cow::Borrowed(a.input)).unwrap();
        assert_eq!(state.hash_one(&cow), state.hash_one(a.input), "{:?}", a.input);
        for b in VALID {
            let owned: Urn = b.input.parse().unwrap();
            let shared = Urn::parse(Arc::<str>::from(b.input)).unwrap();
            assert_eq!(borrowed == owned, a.input == b.input, "{:?} {:?}", a.input, b.input);
            assert_eq!(cow == shared, a.input == b.input, "{:?} {:?}", a.input, b.input);
            assert_eq!(borrowed.partial_cmp(&shared), Some(a.input.cmp(b.input)), "{:?} {:?}", a.input, b.input);
            assert_eq!(state.hash_one(&shared), state.hash_one(b.input), "{:?}", b.input);
        }
    }
}

/// Over the valid cases, `compose(parts())` gives the URN with `urn:` in lower case, and each setter given the
/// case's own component or the next case's gives what parsing its text gives.
#[cfg(feature = "alloc")]
#[test]
fn compose_and_setters_agree_with_parsing_over_the_valid_cases() {
    let reparsed = |urn: &Urn, ctx: &str| {
        let parsed = Urn::parse(urn.as_str()).unwrap_or_else(|error| panic!("{ctx}: {urn:?}: {error}"));
        assert_eq!(urn.parts(), parsed.parts(), "{ctx}");
        assert_eq!(urn.is_normalized(), parsed.is_normalized(), "{ctx}");
        assert_eq!(urn.assigned_name().is_normalized(), parsed.assigned_name().is_normalized(), "{ctx}");
    };
    for (index, case) in VALID.iter().enumerate() {
        let urn = Urn::parse(case.input).unwrap();
        let composed = Urn::compose(urn.parts());
        assert_eq!(composed.as_str().split_at(4), ("urn:", case.input.split_at(4).1), "compose {:?}", case.input);
        reparsed(&composed, case.input);
        let other = Urn::parse(VALID[(index + 1) % VALID.len()].input).unwrap();
        for parts in [urn.parts(), other.parts()] {
            let mut changed: Urn = case.input.parse().unwrap();
            changed.set_nid(parts.nid);
            reparsed(&changed, case.input);
            changed.set_nss(parts.nss);
            reparsed(&changed, case.input);
            changed.set_r_component(parts.r_component);
            reparsed(&changed, case.input);
            changed.set_q_component(parts.q_component);
            reparsed(&changed, case.input);
            changed.set_f_component(parts.f_component);
            reparsed(&changed, case.input);
        }
    }
}

#[test]
fn invalid_cases_are_rejected_with_their_reason_and_offset() {
    run_all("invalid", INVALID, check_invalid);
}

fn check_invalid(case: &Invalid) {
    let ctx = format!("{:?} ({})", case.input, case.source);
    let error = Urn::parse(case.input).unwrap_err();
    assert_eq!((error.reason(), error.offset()), (case.reason, case.offset), "parse: {ctx}");
    assert_eq!(Urn::parse_const(case.input).unwrap_err(), error, "parse_const: {ctx}");
    assert_eq!(Urn::try_from(case.input).unwrap_err(), error, "TryFrom<&str>: {ctx}");
    #[cfg(feature = "alloc")]
    {
        assert_eq!(case.input.parse::<Urn>().unwrap_err(), error, "FromStr: {ctx}");
        assert_eq!(Urn::parse_normalized(case.input).unwrap_err(), error, "parse_normalized: {ctx}");
        let owned = Urn::try_from(case.input.to_owned()).unwrap_err();
        assert_eq!(owned.syntax_error(), error, "TryFrom<String>: {ctx}");
        assert_eq!(owned.into_input(), case.input, "TryFrom<String> gives the input back: {ctx}");
    }
}

#[test]
fn equivalence_cases_compare_as_expected() {
    run_all("equivalence", EQUIVALENCE, check_equiv);
}

fn check_equiv(case: &Equiv) {
    let ctx = format!("{:?} and {:?} ({})", case.a, case.b, case.source);
    let a = Urn::parse(case.a).unwrap_or_else(|error| panic!("a: {ctx}: {error}"));
    let b = Urn::parse(case.b).unwrap_or_else(|error| panic!("b: {ctx}: {error}"));
    assert_eq!(a.equivalent(&b), case.equal, "a.equivalent(b), {ctx}");
    assert_eq!(b.equivalent(&a), case.equal, "b.equivalent(a), {ctx}");
    #[cfg(feature = "alloc")]
    assert_eq!(
        a.assigned_name().normalized() == b.assigned_name().normalized(),
        case.equal,
        "normalized assigned names, {ctx}"
    );
}
