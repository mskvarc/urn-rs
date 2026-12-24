//! urn-rs 2 against urn-rs 1.0.0, other URN parsers and generic URI parsers, in one binary.
//!
//! Each ID is `<suite>/<case>/<parser>`, where the parser is `v1` (urn-rs 1.0.0), `v2` (urn-rs 2), `urn-0.7`,
//! `sip-uri`, `oxiri` or `fluent-uri`. `URN_RS_COMPARE_ORDER=v1-first` or `v2-first` sets which of `v1` and `v2` runs
//! first in each case, so the release measurement runs both orders (ABBA) and takes the mean of the two medians. The
//! suites are these.
//!
//! - `parse`: a parse that validates and records the components. 1.0.0 also normalises while it parses.
//! - `equivalent`: RFC 8141 equivalence of two parsed URNs, 2.0's `equivalent()` against 1.0.0's `==`.
//! - `normalized`: 2.0's `normalized()` of a parsed URN against 1.0.0's parse, which normalises.

mod inputs;

use std::{env, hint::black_box, time::Duration};

use criterion::{BenchmarkGroup, Criterion, criterion_group, criterion_main, measurement::WallTime};
use inputs::parse_cases;
use sip_uri::{UriParse, UrnUri};
use urn_rs::Urn;
use urn_rs_1::UrnSlice;

/// A parser's ID suffix, and a function that says whether it accepts a text.
type Parser = (&'static str, fn(&str) -> bool);

/// Whether `v1` runs before `v2`, from `URN_RS_COMPARE_ORDER`.
fn v1_first() -> bool {
    env::var("URN_RS_COMPARE_ORDER").map_or(true, |order| order != "v2-first")
}

/// Runs the `v1` and `v2` closures of one case in the order `URN_RS_COMPARE_ORDER` sets.
fn pair(group: &mut BenchmarkGroup<'_, WallTime>, case: &str, mut v1: impl FnMut(), mut v2: impl FnMut()) {
    let mut run = |parser: &str, routine: &mut dyn FnMut()| {
        group.bench_function(format!("{case}/{parser}"), |bencher| bencher.iter(&mut *routine));
    };
    if v1_first() {
        run("v1", &mut v1);
        run("v2", &mut v2);
    } else {
        run("v2", &mut v2);
        run("v1", &mut v1);
    }
}

/// The `parse` suite.
fn parse(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse");
    for (case, texts) in parse_cases() {
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        pair(
            &mut group,
            &case,
            || {
                for &text in &texts {
                    let _ = black_box(UrnSlice::try_from(black_box(text)));
                }
            },
            || {
                for &text in &texts {
                    let _ = black_box(Urn::parse(black_box(text)));
                }
            },
        );
        let others: [Parser; 4] = [
            ("urn-0.7", |text| urn::UrnSlice::try_from(text).is_ok()),
            ("sip-uri", |text| UrnUri::parse(text).is_ok()),
            ("oxiri", |text| oxiri::Iri::parse(text).is_ok()),
            ("fluent-uri", |text| fluent_uri::Uri::parse(text).is_ok()),
        ];
        for (parser, accepts) in others {
            group.bench_function(format!("{case}/{parser}"), |bencher| {
                bencher.iter(|| {
                    for &text in &texts {
                        black_box(accepts(black_box(text)));
                    }
                });
            });
        }
    }
    group.finish();
}

/// The pairs of the `equivalent` suite.
const EQUIVALENT: &[(&str, &str, &str)] = &[
    (
        "equal",
        "urn:ngsi-ld:Building:6e8bc430-9c3a-11d9-9669-0800200c9a66",
        "urn:ngsi-ld:Building:6e8bc430-9c3a-11d9-9669-0800200c9a66",
    ),
    ("equivalent", "urn:ngsi-ld:Building:a%2fb?=q", "URN:NGSI-LD:Building:a%2Fb#f"),
    (
        "different",
        "urn:ngsi-ld:Building:6e8bc430-9c3a-11d9-9669-0800200c9a66",
        "urn:ngsi-ld:Building:6e8bc430-9c3a-11d9-9669-0800200c9a67",
    ),
];

/// The `equivalent` suite: two parsed URNs compared.
fn equivalent(c: &mut Criterion) {
    let mut group = c.benchmark_group("equivalent");
    for &(case, a, b) in EQUIVALENT {
        let (Ok(a1), Ok(b1), Ok(a2), Ok(b2)) = (UrnSlice::try_from(a), UrnSlice::try_from(b), Urn::parse(a), Urn::parse(b)) else {
            continue;
        };
        pair(
            &mut group,
            case,
            || {
                black_box(black_box(&a1) == black_box(&b1));
            },
            || {
                black_box(black_box(&a2).equivalent(black_box(&b2)));
            },
        );
    }
    group.finish();
}

/// The inputs of the `normalized` suite.
const NORMALIZED: &[(&str, &str)] = &[
    ("normal", "urn:ngsi-ld:Building:6e8bc430-9c3a-11d9-9669-0800200c9a66"),
    ("upper-nid", "urn:NGSI-LD:Building:6e8bc430-9c3a-11d9-9669-0800200c9a66"),
    ("escapes", "urn:example:%3d%3a%2f%40%21"),
];

/// The `normalized` suite: 2.0's `normalized()` of a parsed URN against 1.0.0's normalising parse.
fn normalized(c: &mut Criterion) {
    let mut group = c.benchmark_group("normalized");
    for &(case, text) in NORMALIZED {
        let Ok(urn) = Urn::parse(text) else {
            continue;
        };
        pair(
            &mut group,
            case,
            || {
                let _ = black_box(UrnSlice::try_from(black_box(text)));
            },
            || {
                let _ = black_box(black_box(&urn).normalized());
            },
        );
    }
    group.finish();
}

/// Short runs, so both orders of the whole binary finish in minutes.
fn config() -> Criterion {
    Criterion::default()
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(2))
        .sample_size(30)
}

criterion_group! {
    name = benches;
    config = config();
    targets = parse, equivalent, normalized
}
criterion_main!(benches);
