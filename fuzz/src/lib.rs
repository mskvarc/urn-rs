//! The checks behind the fuzz targets, one function per target of the same name. Each target hands its input to its
//! function, which panics when urn-rs 2 misbehaves. urn-rs 1.0.0, imported as `urn_rs_1`, is the oracle where a check
//! compares with it.
//!
//! The fuzz crate always links `std`; only the urn-rs calls are limited by the feature set, which mirrors the urn-rs
//! features (`--no-default-features` fuzzes the `no_std` build).

use std::{
    borrow::Cow,
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hash},
    str,
};

#[cfg(feature = "alloc")]
use urn_rs::{
    Parts,
    component::{FComponent, Nid, Nss, QComponent, QParam, RComponent},
    error::SyntaxError,
};
use urn_rs::{Urn, error::Component};
use urn_rs_1::{Error as Error1, UrnSlice};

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

/// Whether two optional texts are equal after ASCII lowercasing.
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

/// Calls every accessor and component method of `urn`, and checks what holds of every URN.
fn exercise(urn: &Urn<&str>) {
    let parts = urn.parts();
    assert_eq!(parts.nid, urn.nid());
    let _ = urn.nss().decode().count();
    if let Some(q) = urn.q_component() {
        for (key, value) in q.pairs() {
            let _ = key.decode().count();
            let _ = value.map(|value| value.decode().count());
        }
        assert_eq!(q.pairs().count(), q.pairs().rev().count());
    }
    let _ = urn.r_component().map(|r| r.decode().count());
    let _ = urn.f_component().map(|f| f.decode().count());
    assert!(urn.equivalent(urn));
    assert!(urn.assigned_name().equivalent(urn));
    let state = RandomState::new();
    assert_eq!(state.hash_one(urn), state.hash_one(urn.as_str()));
    urn.nid().hash(&mut state.build_hasher());
    #[cfg(feature = "alloc")]
    {
        let normal = urn.normalized();
        assert_eq!(normal.as_str().len(), urn.as_str().len());
        assert_eq!(urn.is_normalized(), normal.as_str() == urn.as_str());
        assert_eq!(Urn::compose(parts).as_str().split_at(4).1, urn.as_str().split_at(4).1);
        let _ = urn.nss().decode().into_utf8();
    }
}

/// Checks that the run-time scanner and the `const` one give the same components or the same error for `text`.
fn assert_scanners_agree(text: &str) {
    assert_eq!(
        Urn::parse(text).map(Urn::into_parts),
        Urn::parse_const(text).map(Urn::into_parts),
        "{text:?}: parse on the left, parse_const on the right"
    );
}

/// Parses arbitrary text, calls every method, and checks acceptance and components against 1.0.0, and the
/// `const` instance of the scanner against the run-time one. 1.0.0 gets a text with the NID `urn` under another NID.
///
/// # Panics
///
/// When a check fails.
pub fn parse_any(data: &[u8]) {
    let Ok(text) = str::from_utf8(data) else { return };
    assert_scanners_agree(text);
    let renamed = without_nid_urn(text);
    let (v2, v1) = (Urn::parse(text), UrnSlice::try_from(&*renamed));
    assert_eq!(v2.is_ok(), v1.is_ok(), "{text:?}: 2.0 {v2:?}, 1.0.0 {v1:?}");
    match (v2, v1) {
        (Ok(v2), Ok(v1)) => {
            exercise(&v2);
            let nid = if v2.nid() == "urn" { "nid" } else { v2.nid().as_str() };
            assert!(same(Some(nid), Some(v1.nid())), "{text:?}");
            assert!(same(Some(v2.nss().as_str()), Some(v1.nss())), "{text:?}");
            assert!(same(v2.r_component().map(|r| r.as_str()), v1.r_component()), "{text:?}");
            assert!(same(v2.q_component().map(|q| q.as_str()), v1.q_component()), "{text:?}");
            assert!(same(v2.f_component().map(|f| f.as_str()), v1.f_component()), "{text:?}");
            #[cfg(feature = "alloc")]
            assert_eq!(without_nid_urn(v2.normalized().as_str()), v1.as_str(), "{text:?}");
        }
        (Err(v2), Err(v1)) => assert_eq!(error_1(v2.component()), Some(v1), "{text:?}"),
        _ => {}
    }
}

/// Equivalence of two URNs agrees with their normalised assigned names and with 1.0.0's `==`, normalising is
/// idempotent, the flags match `normalized()`, and the namespace form differs from it only in the case of the NSS of a
/// `uuid` URN. The input is the two URNs, with a newline between them.
///
/// # Panics
///
/// When a check fails.
#[cfg(feature = "alloc")]
pub fn normalize_any(data: &[u8]) {
    let Some((a, b)) = str::from_utf8(data).ok().and_then(|text| text.split_once('\n')) else {
        return;
    };
    let (Ok(a2), Ok(b2), Ok(a1), Ok(b1)) = (Urn::parse(a), Urn::parse(b), UrnSlice::try_from(a), UrnSlice::try_from(b)) else {
        return;
    };
    let equivalent = a2.equivalent(&b2);
    assert_eq!(equivalent, b2.equivalent(&a2), "{a:?} {b:?}");
    assert_eq!(equivalent, a2.assigned_name().normalized() == b2.assigned_name().normalized(), "{a:?} {b:?}");
    assert_eq!(equivalent, a1 == b1, "{a:?} {b:?}");
    for urn in [&a2, &b2] {
        let once = urn.normalized();
        assert_eq!(once.normalized().as_str(), once.as_str());
        assert!(once.is_normalized());
        assert_eq!(urn.is_normalized(), once.as_str() == urn.as_str());
        assert_eq!(
            urn.assigned_name().is_normalized(),
            once.assigned_name().as_str() == urn.assigned_name().as_str()
        );
        assert!(urn.equivalent(&once));
        let form = urn.normalized_for_namespace();
        assert_eq!(form.normalized_for_namespace().as_str(), form.as_str());
        assert!(form.is_normalized());
        let (parts, once) = (form.parts(), once.parts());
        assert!(parts.nss == once.nss || parts.nid == "uuid" && *parts.nss.as_str() == once.nss.as_str().to_ascii_lowercase());
        assert_eq!(Parts { nss: once.nss, ..parts }, once);
    }
}

/// Checks that `urn` holds what parsing its text gives.
#[cfg(feature = "alloc")]
fn assert_reparses(urn: &Urn) {
    let flags = |urn: Urn<&str>| (urn.is_normalized(), urn.assigned_name().is_normalized());
    let parsed = Urn::parse(urn.as_str());
    assert_eq!(parsed.map(Urn::into_parts), Ok(urn.parts()), "{urn:?}");
    assert_eq!(parsed.map(flags), Ok(flags(urn.as_borrowed())), "{urn:?}");
}

/// Checks that `parse_const` of each component gives what `parse` gives for `text`.
#[cfg(feature = "alloc")]
fn assert_const_agrees(text: &str) {
    assert_eq!(Nss::parse(text), Nss::parse_const(text), "{text:?}");
    assert_eq!(RComponent::parse(text), RComponent::parse_const(text), "{text:?}");
    assert_eq!(QComponent::parse(text), QComponent::parse_const(text), "{text:?}");
    assert_eq!(FComponent::parse(text), FComponent::parse_const(text), "{text:?}");
}

/// `compose(parts())` gives the URN back, with `urn:` in lower case, each setter gives what parsing its text gives, and
/// each component's `parse_const` agrees with its `parse`. The input is six lines: the URN, then the NID, the NSS, and
/// the r-, the q- and the f-component to set, these three after `?+`, `?=` and `#`. A line without its delimiter
/// removes the component.
///
/// # Panics
///
/// When a check fails.
#[cfg(feature = "alloc")]
pub fn compose_any(data: &[u8]) {
    let Ok(text) = str::from_utf8(data) else { return };
    let mut lines = text.split('\n');
    let [text, nid, nss, r, q, f] = [(); 6].map(|()| lines.next().unwrap_or_default());
    let (r_text, q_text, f_text) = (r.strip_prefix("?+"), q.strip_prefix("?="), f.strip_prefix('#'));
    [Some(nss), r_text, q_text, f_text].into_iter().flatten().for_each(assert_const_agrees);
    let Ok(urn) = Urn::parse(text) else { return };
    let mut owned = Urn::compose(urn.parts());
    assert_eq!(owned.as_str().split_at(4).1, text.split_at(4).1);
    assert_reparses(&owned);
    if let Ok(nid) = Nid::parse(nid) {
        owned.set_nid(nid);
        assert_reparses(&owned);
    }
    if let Ok(nss) = Nss::parse(nss) {
        owned.set_nss(nss);
        assert_reparses(&owned);
    }
    match r_text.map(RComponent::parse) {
        Some(Ok(r)) => owned.set_r_component(Some(r)),
        Some(Err(_)) => {}
        None => owned.set_r_component(None),
    }
    assert_reparses(&owned);
    match q_text.map(QComponent::parse) {
        Some(Ok(q)) => owned.set_q_component(Some(q)),
        Some(Err(_)) => {}
        None => owned.set_q_component(None),
    }
    assert_reparses(&owned);
    match f_text.map(FComponent::parse) {
        Some(Ok(f)) => owned.set_f_component(Some(f)),
        Some(Err(_)) => {}
        None => owned.set_f_component(None),
    }
    assert_reparses(&owned);
}

/// The decoded bytes of the component `parse` makes of `text`, if it accepts it.
#[cfg(feature = "alloc")]
fn decoded<'a, T>(text: &'a str, parse: fn(&'a str) -> Result<T, SyntaxError>, decode: fn(T) -> Vec<u8>) -> Option<Vec<u8>> {
    parse(text).ok().map(decode)
}

/// Each encoder's output, when it is not empty, parses as its component and decodes to the text, and it equals
/// 1.0.0's output for non-empty text.
///
/// # Panics
///
/// When a check fails.
#[cfg(feature = "alloc")]
pub fn percent_any(data: &[u8]) {
    use urn_rs_1::percent;
    let Ok(text) = str::from_utf8(data) else { return };
    let round_trips = [
        (
            Nss::encode(text),
            decoded(&Nss::encode(text), Nss::parse, |c| c.decode().into_bytes().into_owned()),
        ),
        (
            RComponent::encode(text),
            decoded(&RComponent::encode(text), RComponent::parse, |c| c.decode().into_bytes().into_owned()),
        ),
        (
            QComponent::encode(text),
            decoded(&QComponent::encode(text), QComponent::parse, |c| c.decode().into_bytes().into_owned()),
        ),
        (
            QParam::encode(text),
            decoded(&format!("k={}", QParam::encode(text)), QComponent::parse, |q| {
                let value = q.pairs().next().and_then(|(_, value)| value);
                value.map_or_default(|value| value.decode().into_bytes().into_owned())
            }),
        ),
        (
            FComponent::encode(text),
            decoded(&FComponent::encode(text), FComponent::parse, |c| c.decode().into_bytes().into_owned()),
        ),
    ];
    for (encoded, decoded) in round_trips {
        if !encoded.is_empty() {
            assert_eq!(decoded.as_deref(), Some(text.as_bytes()), "{text:?} as {encoded:?}");
        }
    }
    if !text.is_empty() {
        assert_eq!(Nss::encode(text), percent::encode_nss(text).unwrap_or_default(), "{text:?}");
        assert_eq!(RComponent::encode(text), percent::encode_r_component(text).unwrap_or_default(), "{text:?}");
        assert_eq!(QComponent::encode(text), percent::encode_q_component(text).unwrap_or_default(), "{text:?}");
        assert_eq!(QParam::encode(text), percent::encode_q_param(text), "{text:?}");
        assert_eq!(FComponent::encode(text), percent::encode_f_component(text).unwrap_or_default(), "{text:?}");
    }
}

/// Arbitrary bytes after a prefix that puts them in an NSS (the first byte even) or an f-component (odd). The
/// run-time scanner, whose wide kernel is the one the host has, and the `const` scanner, whose wide kernel is SWAR,
/// return the same components or the same error.
///
/// # Panics
///
/// When a check fails.
pub fn kernels_any(data: &[u8]) {
    let Some((&selector, rest)) = data.split_first() else { return };
    let body = String::from_utf8_lossy(rest);
    let text = if selector % 2 == 0 {
        format!("urn:ex:a{body}")
    } else {
        format!("urn:ex:a#{body}")
    };
    assert_scanners_agree(&text);
}
