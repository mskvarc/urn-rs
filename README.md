# `urn-rs`

`urn-rs` parses, compares, normalises and builds URNs. A URN is a lasting name for something, such as `urn:isbn:0451450523` for a book, and RFC 8141 says how it is written and when two of them are the same.

It works without the standard library or an allocator, and it keeps a URN exactly as you wrote it. By default its only dependencies are `pct` and `memchr`. Parsing uses SIMD on AArch64 and x86-64.

<!-- badges: no-alloc rfc/8141 -->

<p>
  <a href="https://crates.io/crates/urn-rs"><img alt="latest version on crates.io" src="https://img.shields.io/crates/v/urn-rs?style=plastic&amp;labelColor=14284c&amp;label=crates.io&amp;color=005fb9"></a>
  <a href="https://docs.rs/urn-rs"><img alt="documentation on docs.rs" src="https://img.shields.io/static/v1?style=plastic&amp;labelColor=14284c&amp;label=docs&amp;message=docs.rs&amp;color=005fb9"></a>
  <a href="#licence"><img alt="licence" src="https://img.shields.io/crates/l/urn-rs?style=plastic&amp;labelColor=14284c&amp;label=licence&amp;color=1f7a37"></a>
  <a href="#stability"><img alt="oldest supported rust version" src="https://img.shields.io/crates/msrv/urn-rs?style=plastic&amp;labelColor=14284c&amp;label=rust&amp;color=b45309"></a>
  <a href="#features"><img alt="supports no_std, no alloc" src="https://img.shields.io/static/v1?style=plastic&amp;labelColor=14284c&amp;label=supports&amp;message=no_std%2C+no+alloc&amp;color=b45309"></a>
  <br>
  <a href="https://github.com/mskvarc/urn-rs/actions/workflows/tests.yaml?query=branch%3Amain"><img alt="tests" src="https://img.shields.io/github/actions/workflow/status/mskvarc/urn-rs/tests.yaml?style=plastic&amp;labelColor=14284c&amp;branch=main&amp;event=push&amp;label=tests"></a>
  <a href="https://www.rfc-editor.org/rfc/rfc8141"><img alt="implements rfc 8141" src="https://img.shields.io/static/v1?style=plastic&amp;labelColor=14284c&amp;label=rfc&amp;message=8141&amp;color=6f42c1"></a>
</p>

**Use** &nbsp;[Getting&nbsp;started](#getting-started) · [Store](#choose-how-a-urn-is-stored) · [Read](#read-the-optional-components) · [Build](#build-and-change) · [Compare](#compare) · [UUIDs](#read-and-write-uuids) · [Literals](#check-literals-when-you-compile) · [No&nbsp;allocator](#work-without-an-allocator) · [Examples](#complete-examples)<br>
**Details** &nbsp;[Where&nbsp;it&nbsp;fits](#where-it-fits) · [Standards](#standards) · [Features](#features) · [Stability](#stability) · [Correctness](#correctness) · [Benchmarks](#benchmarks)<br>
**Project** &nbsp;[Upgrading](#upgrading-from-1x) · [Community](#community) · [Licence](#licence)

## What is in a URN

These are the parts of `urn:example:weather?+res?=day=mon#wind`. Every URN has the first two, and the others are optional.

| Part | What it is |
|---|---|
| `example` | The namespace identifier, or NID. It says what kind of name follows |
| `weather` | The namespace-specific string, or NSS. It is the name itself |
| `res` | The r-component, for the service that looks up the URN |
| `day=mon` | The q-component, with parameters like those of a URL |
| `wind` | The f-component, like the fragment of a URL |

## Getting started

```bash
cargo add urn-rs
```

`Urn::parse` borrows the text and finds the parts. You can compare a part with a string. For the NID, upper and lower case are the same.

```rust
use urn_rs::Urn;

fn main() -> Result<(), urn_rs::error::SyntaxError> {
    let urn = Urn::parse("urn:ISBN:0451450523")?;
    assert_eq!(urn.nid(), "isbn");
    assert_eq!(urn.nss(), "0451450523");
    assert_eq!(urn.as_str(), "urn:ISBN:0451450523");

    let error = Urn::parse("urn:example:a b").unwrap_err();
    assert_eq!(error.to_string(), "' ' is not allowed in the NSS at byte 13");
    Ok(())
}
```

The error also gives you the reason and the byte as values, with `reason()` and `offset()`.

The full API is on [docs.rs](https://docs.rs/urn-rs). There are also [complete examples](#complete-examples) for tasks that need more than one call.

## Usage

### Choose how a URN is stored

`Urn<S>` works with any type that dereferences to `str`. `Urn<&str>` borrows the text, and a plain `Urn` owns a `String`. Changing from one to the other doesn't parse the text again.

To borrow from a `String`, call `Urn::parse(text.as_str())`. It doesn't take a `&String`.

```rust
use std::sync::Arc;

use urn_rs::Urn;

fn main() -> Result<(), urn_rs::error::SyntaxError> {
    let borrowed = Urn::parse("urn:isbn:0451450523")?;
    let owned: Urn = borrowed.into_owned();
    let shared: Urn<Arc<str>> = owned.clone().into_storage();
    assert_eq!(shared, owned);

    // If a `String` isn't a URN, the error gives it back.
    let error = Urn::try_from("isbn:0451450523".to_owned()).unwrap_err();
    assert_eq!(error.into_input(), "isbn:0451450523");
    Ok(())
}
```

`nss()` and the other accessors borrow from the `Urn`. If a part has to live longer than that, call `into_parts()` on a `Urn<&str>`. Its parts borrow from the original text.

### Read the optional components

`pairs()` goes through the parameters of a q-component. The names and values are still encoded, and `decode()` turns them into bytes, because an escape can stand for any byte.

```rust
use urn_rs::Urn;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let urn = Urn::parse("urn:example:weather?=city=Novo%20mesto&day=mon#wind")?;
    assert!(urn.r_component().is_none());
    assert!(urn.f_component().is_some_and(|f| f == "wind"));

    let query = urn.q_component().ok_or("no parameters")?;
    let (name, value) = query.pairs().next().ok_or("no parameters")?;
    assert_eq!(name, "city");
    assert_eq!(value.ok_or("no value")?.decode().into_utf8()?, "Novo mesto");
    Ok(())
}
```

### Build and change

`Urn::compose` builds a URN from its parts, and a setter replaces one of them. Each part is checked when you make it, so these calls don't return an error. `encode` escapes what the part can't hold.

```rust
use urn_rs::component::{Nss, QComponent, QParam};
use urn_rs::{Parts, Urn, nid};

fn main() -> Result<(), urn_rs::error::SyntaxError> {
    let name = format!("report:{}", Nss::encode("sales 2026/7"));
    let mut urn = Urn::compose(Parts::new(nid!("example"), Nss::parse(&name)?));
    assert_eq!(urn, "urn:example:report:sales%202026%2F7");

    let query = format!("owner={}", QParam::encode("Smith & Sons"));
    urn.set_q_component(Some(QComponent::parse(&query)?));
    assert_eq!(
        urn,
        "urn:example:report:sales%202026%2F7?=owner=Smith%20%26%20Sons"
    );
    Ok(())
}
```

`Nss::encode` escapes a `/` and keeps a `:`. Many namespaces split their names at colons, so a colon in your text would add a level. The example [for text that a user typed](examples/build_urn.rs) handles that.

### Compare

There are two ways to compare URNs. `==` compares the text, so every difference counts. `equivalent()` follows RFC 8141, which ignores some of them.

| Two URNs that differ in | `equivalent()` |
|---|---|
| the case of `urn` or the NID | equal |
| the case of an escape, such as `%2c` and `%2C` | equal |
| an optional component | equal |
| the case of the NSS | different |
| an escape and its character, such as `%2C` and `,` | different |

As the key of a map, a `Urn` compares like `==`, and you can look it up with a `&str`. If you need the other comparison there, use `assigned_name().normalized()` as the key. `assigned_name()` leaves out the optional components. Two of these keys are equal exactly when the URNs are equivalent.

```rust
use std::collections::HashSet;

use urn_rs::Urn;

fn main() -> Result<(), urn_rs::error::SyntaxError> {
    let first = Urn::parse("urn:example:a%2c?=day=mon")?;
    let second = Urn::parse("URN:EXAMPLE:a%2C#wind")?;
    assert!(first != second && first.equivalent(&second));

    let names: HashSet<Urn> = [first, second]
        .iter()
        .map(|urn| urn.assigned_name().normalized().into_owned())
        .collect();
    assert_eq!(names.len(), 1);

    // This keeps the optional components.
    assert_eq!(second.normalized(), "urn:example:a%2C#wind");
    Ok(())
}
```

If you store URNs, or send them to a program that compares strings, parse them with `Urn::parse_normalized`. It parses and normalises in one step.

### Read and write UUIDs

RFC 8141 has no rule for UUIDs, so `equivalent()` treats `urn:uuid:F81D…` and `urn:uuid:f81d…` as different. `normalized_for_namespace()` also writes the UUID in lower case. For every other namespace it does the same as `normalized()`.

With the `uuid1` feature, `to_uuid()` returns the `Uuid` of such a URN, and `Urn::from` makes a URN from a `Uuid`.

```rust
use urn_rs::Urn;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let urn = Urn::parse("urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6")?;
    let lower = "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6";
    assert_eq!(urn.normalized_for_namespace(), lower);

    let uuid = urn.to_uuid().ok_or("not a UUID")?;
    assert_eq!(Urn::from(uuid), lower);
    Ok(())
}
```

### Check literals when you compile

A mistake in `urn!` or `nid!` stops the build, and `cargo check` finds it too. Both are normal macros and need no feature.

```rust
use urn_rs::{Urn, component::Nid, nid, urn};

const BOOK: Urn<&str> = urn!("urn:isbn:0451450523");
const ISBN: Nid = nid!("isbn");

fn main() {
    assert_eq!(BOOK.nid(), ISBN);
}
```

### Work without an allocator

With default features off, `urn-rs` still parses, compares and decodes. `equivalent()` doesn't need the normal forms, and `decode()` is an iterator.

```rust
use urn_rs::Urn;

fn main() -> Result<(), urn_rs::error::SyntaxError> {
    let first = Urn::parse("urn:example:caf%c3%a9")?;
    let second = Urn::parse("URN:example:caf%C3%A9")?;
    assert!(first.equivalent(&second));
    assert!(!first.is_normalized());
    assert!(first.nss().decode().eq("café".bytes()));
    Ok(())
}
```

### Complete examples

Each of these programs answers one question and points out a mistake that is easy to make. The command `cargo run --all-features --example build_urn` runs the first one.

- [Build a URN from text that a user typed](examples/build_urn.rs)
- [Find a URN in a map when it can be written in different ways](examples/map_key.rs)
- [Read and change the parameters of a URN](examples/query_parameters.rs)
- [Add the rules of a namespace, such as ISBN](examples/isbn.rs)
- [Write UUIDs as URNs, and read them again](examples/uuids.rs)
- [Read URNs from JSON without copying each one](examples/read_json.rs)
- [Replace the `urn` crate](examples/from_urn.rs)

## Where it fits

`urn-rs` is a good fit in these cases.

- You have to return, sign or log a URN exactly as it came in. [`urn`](https://crates.io/crates/urn) 0.7.0 changes it to the normal form while it parses.
- You keep URNs in a map and look them up by a string.
- You want to tell people what is wrong with their URN. The error has the reason and the byte, while the one of `urn` only names the part.
- You have URNs in your source code, and want a mistake in one to stop the build.

Use something else in these cases.

- You read URIs or IRIs of every kind. `urn-rs` refuses everything that isn't a URN. Use [`fluent-uri`](https://crates.io/crates/fluent-uri), [`oxiri`](https://crates.io/crates/oxiri) or [`iri-rs`](https://crates.io/crates/iri-rs), which I also write.
- All your URNs are UUIDs. The [`uuid`](https://crates.io/crates/uuid) crate reads and writes `urn:uuid:` itself.
- You want `==` to follow RFC 8141. [`urn`](https://crates.io/crates/urn) works that way.
- You want to know whether a URN stands for something. `urn-rs` checks the syntax that all URNs share. It doesn't know which namespaces are registered, and it accepts `urn:isbn:hello`.

## Standards

| Standard | What `urn-rs` covers |
|---|---|
| [RFC&nbsp;8141](https://www.rfc-editor.org/rfc/rfc8141) | The syntax of URNs, their equivalence and their normal form |
| [RFC&nbsp;9562](https://www.rfc-editor.org/rfc/rfc9562) | The text form of a UUID in the namespace `uuid` |

RFC 8141 replaced RFC 2141 in 2017, and `urn-rs` follows only the newer one.

Parsers differ on unusual URNs. The [details for each rule](docs/standards.md) show what `urn-rs` does with them, and which section decides it.

## Features

| Feature | What it adds |
|---|---|
| `std` | Picks SSSE3 or AVX2 on x86-64 at run time. Turns on `alloc` |
| `alloc` | Owned URNs, building, normalising and encoding |
| `serde` | `Serialize` and `Deserialize` for `Urn` |
| `uuid1` | `to_uuid()`, and with `alloc` also `Urn::from` for a `Uuid` |

`std` is on by default. With default features off, `urn-rs` needs neither `std` nor an allocator. With `serde`, a URN is checked when it is read.

## Stability

`urn-rs` follows [Semantic Versioning](https://semver.org). It needs Rust 1.89.0 or later, and I only raise that in a minor release.

## Correctness

`urn-rs` is tested with almost 500 conformance cases from RFC 8141, RFC 2141 and the tests of nine other libraries. The [list of test sources](tests/rfc8141/cases/mod.rs) says where they come from.

- Property tests and fuzzing compare it with version 1.0.0, which has a different parser.
- Every SIMD version is tested against the portable code.
- The tests run on Linux, macOS and Windows, and on x86-64, AArch64, i686 and big-endian s390x.
- `unsafe` is denied by default. It is allowed only for the calls to the SIMD functions, where the target or a check of the CPU guarantees the instructions. The functions themselves are safe code.
- Parsing never panics, whatever the text is. `Urn::compose` and the setters panic if the URN would have 4&nbsp;GiB or more.

## Benchmarks

I measured the average time on generated URNs, on an Intel Core i9-9980HK at 2.4&nbsp;GHz. Lower is better.

<!-- table: short Parse parse_urn_generic:uuid parse_urn_generic:components -->

| Parse | A UUID | All components |
|---|--:|--:|
| **`urn-rs`** | **18&nbsp;ns** | **40&nbsp;ns** |
| `oxiri` 0.3.1 | 66&nbsp;ns | 119&nbsp;ns |
| `fluent-uri` 0.4.1 | 85&nbsp;ns | 159&nbsp;ns |
| `iri-string` 0.7.16 | 133&nbsp;ns | 202&nbsp;ns |

<!-- /table -->

<!-- table: short Parse_and_normalise normalize_urn:uuid normalize_urn:components -->

| Parse and normalise | A UUID | All components |
|---|--:|--:|
| **`urn-rs`** | **19&nbsp;ns** | **41&nbsp;ns** |
| `urn` 0.7.0 | 424&nbsp;ns | 476&nbsp;ns |

<!-- /table -->

<!-- table: short Parse_and_compare_two parse_equivalent_urn:same parse_equivalent_urn:other -->

| Parse and compare two | Same spelling | Other spelling |
|---|--:|--:|
| **`urn-rs`** | **40&nbsp;ns** | **53&nbsp;ns** |
| `urn` 0.7.0 | 683&nbsp;ns | 696&nbsp;ns |

<!-- /table -->

The UUIDs are written as `urn:uuid:…`, and the last table compares two of these. In the other spelling, one of them starts with `URN:`. On an Apple M3 Max, the crates come in the same order.

`oxiri`, `fluent-uri` and [`iri-string`](https://crates.io/crates/iri-string) read every kind of URI, and they don't check the rules that only URNs have. `urn` normalises while it parses, so its `==` only compares two texts. I didn't compare the crates on URNs that are already parsed.

All of these crates are quick, and even the slowest one here parses a thousand URNs in less than a millisecond. The difference matters if you process a lot of them.

The [full benchmark results](docs/benchmarks.md) cover both CPUs, more libraries, other URNs and long names. They also show how to run a smaller benchmark yourself. The program behind these tables isn't published yet.

### What makes it fast

The examples in the [registrations at IANA](https://www.iana.org/assignments/urn-namespaces/urn-namespaces.xhtml) are mostly short and plain. Of 138 URNs there, 136 have no escape and no optional component, and 130 have at most 64 bytes. `urn-rs` is built for that kind of text first.

- SIMD instructions test 16 or 32 bytes at once. If all bytes of a short URN are allowed in a name, only its start is left to check, up to the first character of the NSS.
- If a short URN has an escape or an optional component, `urn-rs` notes the place of every `%` and `?` as one bit in a number. A few steps of arithmetic then check all escapes together. Longer ones are checked 16 bytes at a time.
- The parser remembers where each part is and whether it is in the normal form. So `nss()` doesn't search again, and `normalized()` knows at once when there is nothing to change.
- With `std`, `urn-rs` checks once what an x86-64 CPU can do, and then uses AVX2, SSSE3 or SSE2. Without `std`, the target of the build decides, and that is SSE2 unless you choose another CPU. With SSE2, URNs with escapes and long names take longer, as the [times for older CPUs](docs/benchmarks.md#older-x86-cpus) show.

The [design of the SIMD code](docs/simd.md) describes this in more detail, and also what didn't work.

## Upgrading from 1.x

Version 2 is a complete rewrite and shares no code with [`urn`](https://crates.io/crates/urn) by chayleaf, which version 1 was forked from. Most version 1 code doesn't compile unchanged. After you have changed the names, three things compile again but behave differently.

- `==`, ordering and hashing now compare the text. Version 1 compared as RFC 8141 does, and `equivalent()` still does.
- A URN now keeps its text. In version 1, `as_str()`, `nid()`, `nss()`, `Display` and Serde gave you the normal form. Parse with `Urn::parse_normalized` to get it. `Urn::compose` and the setters also keep the case that you give them, so call `into_normalized()` on the result.
- `urn:urn:x` is now a URN. Version 1 refused it, because the older RFC 2141 reserved that namespace.

The [notes on version 2.0.0](CHANGELOG.md#200---2026-12-24) list the replacement for every other item. The licence also changed, and 0BSD is no longer one of the choices.

## Community

- Ask questions in [discussions](https://github.com/mskvarc/urn-rs/discussions).
- Report bugs and suggest features in [issues](https://github.com/mskvarc/urn-rs/issues). If something is slower than it should be, that belongs there too.
- [Contributing](CONTRIBUTING.md) covers the setup and the checks that a pull request has to pass.
- Please report security problems privately, as the [security policy](SECURITY.md) explains.

Everyone here follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Licence

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE.md) or the [MIT licence](LICENSE-MIT.md), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
