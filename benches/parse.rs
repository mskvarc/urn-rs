//! The operations of urn-rs 2 on the inputs of the kernel measurements.
//!
//! `parse/<case>/runtime` is `Urn::parse`, whose wide kernel is the fastest the target has, and
//! `parse/<case>/const` is `Urn::parse_const` called at run time, whose wide kernel is SWAR. The other groups measure
//! `normalized`, `equivalent`, `compose`, each setter, `decode().into_bytes()` and each encoder.

mod inputs;

use std::{hint::black_box, time::Duration};

use criterion::{Criterion, criterion_group, criterion_main};
use inputs::parse_cases;
use urn_rs::{
    Urn,
    component::{FComponent, Nid, Nss, QComponent, QParam, RComponent},
};

/// `Urn::parse` and `Urn::parse_const` on every case.
fn parse(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse");
    for (case, texts) in parse_cases() {
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        group.bench_function(format!("{case}/runtime"), |bencher| {
            bencher.iter(|| {
                for &text in &texts {
                    let _ = black_box(Urn::parse(black_box(text)));
                }
            });
        });
        group.bench_function(format!("{case}/const"), |bencher| {
            bencher.iter(|| {
                for &text in &texts {
                    let _ = black_box(Urn::parse_const(black_box(text)));
                }
            });
        });
    }
    group.finish();
}

/// `normalized`, and `equivalent` on equal, equivalent and different pairs.
fn normal_form(c: &mut Criterion) {
    let mut group = c.benchmark_group("normal-form");
    for (case, text) in [
        ("normal", "urn:ngsi-ld:Building:store001"),
        ("upper-nid", "URN:NGSI-LD:Building:store001"),
        ("escapes", "urn:example:%3d%3a%2f%40%21"),
    ] {
        let Ok(urn) = Urn::parse(text) else { continue };
        group.bench_function(format!("normalized/{case}"), |bencher| bencher.iter(|| black_box(black_box(&urn).normalized())));
    }
    let pairs = [
        ("equal", "urn:ngsi-ld:Building:store001", "urn:ngsi-ld:Building:store001"),
        ("equivalent", "urn:ngsi-ld:Building:a%2fb?=q", "URN:NGSI-LD:Building:a%2Fb#f"),
        ("different", "urn:ngsi-ld:Building:store001", "urn:ngsi-ld:Building:store002"),
    ];
    for (case, a, b) in pairs {
        let (Ok(a), Ok(b)) = (Urn::parse(a), Urn::parse(b)) else { continue };
        group.bench_function(format!("equivalent/{case}"), |bencher| {
            bencher.iter(|| black_box(black_box(&a).equivalent(black_box(&b))));
        });
    }
    group.finish();
}

/// `compose`, each setter, decoding and each encoder.
fn build(c: &mut Criterion) {
    let mut group = c.benchmark_group("build");
    let Ok(urn) = Urn::parse("urn:example:foo?+res:x?=a=1&b=2#frag") else {
        return;
    };
    let parts = urn.parts();
    group.bench_function("compose", |bencher| bencher.iter(|| black_box(Urn::compose(black_box(parts)))));
    let owned: Urn = urn.into_owned();
    let (Ok(nid), Ok(nss), Ok(r), Ok(q), Ok(f)) = (
        Nid::parse("example"),
        Nss::parse("bar/baz"),
        RComponent::parse("r"),
        QComponent::parse("x=1"),
        FComponent::parse("g"),
    ) else {
        return;
    };
    group.bench_function("set_nid", |bencher| bencher.iter(|| black_box(owned.clone()).set_nid(black_box(nid))));
    group.bench_function("set_nss", |bencher| bencher.iter(|| black_box(owned.clone()).set_nss(black_box(nss))));
    group.bench_function("set_r_component", |bencher| {
        bencher.iter(|| black_box(owned.clone()).set_r_component(black_box(Some(r))));
    });
    group.bench_function("set_q_component", |bencher| {
        bencher.iter(|| black_box(owned.clone()).set_q_component(black_box(Some(q))));
    });
    group.bench_function("set_f_component", |bencher| {
        bencher.iter(|| black_box(owned.clone()).set_f_component(black_box(Some(f))));
    });
    let Ok(escaped) = Nss::parse("caf%C3%A9%20au%20lait") else { return };
    group.bench_function("decode", |bencher| bencher.iter(|| black_box(black_box(escaped).decode().into_bytes())));
    let text = "a/b c?d=e&f#g é";
    group.bench_function("encode/nss", |bencher| bencher.iter(|| black_box(Nss::encode(black_box(text)))));
    group.bench_function("encode/r-component", |bencher| bencher.iter(|| black_box(RComponent::encode(black_box(text)))));
    group.bench_function("encode/q-component", |bencher| bencher.iter(|| black_box(QComponent::encode(black_box(text)))));
    group.bench_function("encode/q-param", |bencher| bencher.iter(|| black_box(QParam::encode(black_box(text)))));
    group.bench_function("encode/f-component", |bencher| bencher.iter(|| black_box(FComponent::encode(black_box(text)))));
    group.finish();
}

/// Short runs, so the whole binary finishes in a few minutes.
fn config() -> Criterion {
    Criterion::default()
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(2))
        .sample_size(30)
}

criterion_group! {
    name = benches;
    config = config();
    targets = parse, normal_form, build
}
criterion_main!(benches);
