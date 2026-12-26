<h1 align="center">urn-rs</h1>

<p align="center">
  <strong>RFC 8141 URNs for Rust.</strong><br>
  Parses, compares, normalises and builds URNs, percent-encodes their components, and checks the URNs in your source when it compiles. It is <code>no_std</code>, parsing never allocates and uses SIMD on AArch64 and x86-64, and the default build depends only on <code>pct</code>.
</p>

<p align="center">
  <a href="#overview">Overview</a> ·
  <a href="#usage">Usage</a> ·
  <a href="#features">Features</a> ·
  <a href="#correctness">Correctness</a> ·
  <a href="#scope">Scope</a> ·
  <a href="#licence">Licence</a>
</p>

<p align="center">
  <a href="https://crates.io/crates/urn-rs"><img alt="crates.io" src="https://img.shields.io/crates/v/urn-rs"></a>
  <a href="https://docs.rs/urn-rs"><img alt="docs.rs" src="https://img.shields.io/docsrs/urn-rs"></a>
  <a href="#licence"><img alt="licence: MIT OR Apache-2.0" src="https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-blue"></a>
  <img alt="msrv: 1.89" src="https://img.shields.io/badge/msrv-1.89-orange">
</p>

<p align="center">
  <a href="https://github.com/mskvarc/urn-rs/actions/workflows/tests.yaml"><img alt="tests" src="https://github.com/mskvarc/urn-rs/actions/workflows/tests.yaml/badge.svg"></a>
  <a href="https://github.com/mskvarc/urn-rs/actions/workflows/clippy.yaml"><img alt="clippy" src="https://github.com/mskvarc/urn-rs/actions/workflows/clippy.yaml/badge.svg"></a>
  <a href="https://github.com/mskvarc/urn-rs/actions/workflows/deny.yaml"><img alt="deny" src="https://github.com/mskvarc/urn-rs/actions/workflows/deny.yaml/badge.svg"></a>
</p>

---

## Overview

A URN is a name for a resource, such as `urn:isbn:0451450523` for a book. After `urn:` it has a namespace identifier (the NID, here `isbn`) and a namespace-specific string (the NSS). It can end with parameters for a resolver, a query and a fragment, which [RFC 8141](https://datatracker.ietf.org/doc/html/rfc8141) calls the r-, q- and f-component. The RFC also says when two URNs that are spelled differently are equivalent.

- `Urn<S>` works over any string storage. `Urn<&str>` borrows the text, plain `Urn` owns a `String`, and `Urn<Arc<str>>` or `Urn<Cow<str>>` work the same way. Parsing keeps the text exactly as written and remembers where each component is.
- Each component has its own type, which checks its text once. You build and edit a URN from checked components, so those calls return no error.
- `==` compares the text as written, so you can look up a `HashMap<Urn, _>` with a `&str`. RFC 8141 equivalence is a separate method, `equivalent()`.
- If a string isn't a URN, the error has the reason and the byte offset.
- The parser uses NEON on AArch64 and SSE2, SSSE3 or AVX2 on x86-64. Other targets get a portable version.

## Usage

```sh
cargo add urn-rs
```

### Parsing URNs

`Urn::parse` borrows the string you give it. Components compare with strings directly, and the NID ignores case, so `urn:EXAMPLE:weather` has the NID `"example"` too.

```rust
use urn_rs::Urn;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let urn = Urn::parse("urn:example:weather?=op=map&lat=39.56#frag")?;
    assert_eq!(urn.nid(), "example");
    assert_eq!(urn.nss(), "weather");
    assert!(urn.r_component().is_none());
    assert!(urn.f_component().is_some_and(|fragment| fragment == "frag"));

    let query = urn.q_component().ok_or("no query")?;
    let (key, value) = query.pairs().next().ok_or("no pairs")?;
    assert_eq!(key, "op");
    assert!(value.is_some_and(|value| value == "map"));

    let error = Urn::parse("urn:example:a b").unwrap_err();
    assert_eq!(error.to_string(), "' ' is not allowed in the NSS at byte 13");
    Ok(())
}
```

To keep a URN around, move it into a storage that owns its text. That doesn't parse it again.

```rust
use std::sync::Arc;
use urn_rs::{Urn, error::SyntaxError};

fn main() -> Result<(), SyntaxError> {
    let owned: Urn = Urn::parse("urn:isbn:0451450523")?.into_owned();
    let shared: Urn<Arc<str>> = owned.clone().into_storage();
    assert_eq!(shared, owned);
    Ok(())
}
```

If you have a `String`, `Urn::parse(string.as_str())` borrows it and `Urn::try_from(string)` takes it, and hands it back in the error if it isn't a URN. The accessors borrow from the `Urn`. When a component has to outlive it, call `into_parts()` on a `Urn<&str>`, whose components borrow from the original text.

### Building URNs

`Urn::compose` builds a URN, and the setters replace one component. `encode` escapes whatever the component can't hold.

```rust
use urn_rs::{Parts, Urn, component::{Nss, QComponent, QParam}, nid};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let nss = format!("report:{}", Nss::encode("sales 2026/7"));
    let mut urn = Urn::compose(Parts::new(nid!("example"), Nss::parse(&nss)?));
    assert_eq!(urn, "urn:example:report:sales%202026%2F7");

    let query = format!("owner={}", QParam::encode("Smith & Sons"));
    urn.set_q_component(Some(QComponent::parse(&query)?));
    assert_eq!(urn, "urn:example:report:sales%202026%2F7?=owner=Smith%20%26%20Sons");

    assert_eq!(urn.nss().decode().into_utf8()?, "report:sales 2026/7");
    Ok(())
}
```

`Nss::encode` escapes `/` but keeps `:`, which many namespaces split at. If the text you encode could contain a `:`, replace it with `%3A` after encoding, or it adds another level to the name. `decode()` is an iterator of bytes, because an escape can stand for any byte, and `into_utf8()` checks that they are text.

### Comparing URNs

`==` compares the text as written. `equivalent()` compares two URNs after RFC 8141 section 3.1. It ignores the case of `urn`, of the NID and of the hex digits in an escape, and it ignores the r-, q- and f-components. It doesn't decode escapes, so `urn:example:a~b` and `urn:example:a%7Eb` are different URNs.

`assigned_name().normalized()` gives the same equivalence as a value, which you can use as the key of a map. Two URNs are equivalent exactly when these values are equal.

```rust
use std::collections::HashSet;
use urn_rs::{Urn, error::SyntaxError};

fn main() -> Result<(), SyntaxError> {
    let a = Urn::parse("urn:example:a%2c?+r")?;
    let b = Urn::parse("URN:EXAMPLE:a%2C#f")?;
    assert!(a != b && a.equivalent(&b));

    let names: HashSet<Urn> = [a, b].iter().map(|urn| urn.assigned_name().normalized().into_owned()).collect();
    assert_eq!(names.len(), 1);

    assert_eq!(b.normalized(), "urn:example:a%2C#f");
    assert_eq!(Urn::parse_normalized("URN:EXAMPLE:a%2c")?, "urn:example:a%2C");
    Ok(())
}
```

`normalized()` keeps the r-, q- and f-components. It borrows text that is already normal and copies it otherwise. `Urn::parse_normalized` parses and normalises in one step, and `into_normalized()` changes a `Urn<String>` in place.

### UUIDs

RFC 8141 lets a namespace add rules of its own, and `normalized_for_namespace()` applies the one of `uuid`. A UUID compares without regard to case, so it writes the UUID of a `urn:uuid:` URN in lower case. For every other URN it gives what `normalized()` gives.

```rust
use urn_rs::{Urn, error::SyntaxError};

fn main() -> Result<(), SyntaxError> {
    let urn = Urn::parse("urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6#f")?;
    assert_eq!(urn.normalized_for_namespace(), "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6#f");
    assert_eq!(urn.assigned_name().normalized_for_namespace(), "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6");
    Ok(())
}
```

The feature `uuid1` adds conversions with the `uuid` crate. `to_uuid()` gives the `Uuid` of a `urn:uuid:` URN and `None` for any other URN, and `Urn::from(uuid)` writes one.

```sh
cargo add urn-rs --features uuid1
```

```rust
use urn_rs::Urn;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let urn = Urn::parse("urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6")?;
    let uuid = urn.to_uuid().ok_or("not a UUID")?;
    assert_eq!(uuid.to_string(), "f81d4fae-7dec-11d0-a765-00a0c91e6bf6");
    assert_eq!(Urn::from(uuid), "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6");

    assert!(Urn::parse("urn:isbn:0451450523")?.to_uuid().is_none());
    Ok(())
}
```

### Literals

`urn!` and `nid!` check a literal at compile time, without a proc macro. A bad one fails the build, and `cargo check` catches it as well. The other components have a `parse_const` that you can call in a constant.

```rust
use urn_rs::{Urn, component::Nid, nid, urn};

const BOOK: Urn<&str> = urn!("urn:isbn:0451450523");
const ISBN: Nid = nid!("isbn");

fn main() {
    assert_eq!(BOOK.nid(), ISBN);
}
```

## Features

The default feature is `std`. With default features off, the crate still parses, reads and decodes components, compares URNs with `equivalent()` and checks literals.

| Feature | Default | Enables |
|---|---|---|
| `std` | yes | Runtime detection of SSSE3 and AVX2 on x86-64, and `alloc` |
| `alloc` | yes | Owned URNs, `compose` and the setters, normalising, the encoders, and `into_bytes()` and `into_utf8()` on decoded text |
| `serde` | no | `Serialize` and `Deserialize` for `Urn`. `Urn<&str>` borrows from the input, and `Urn<Cow<str>>` borrows when it can |
| `uuid1` | no | `Urn::to_uuid()`, and with `alloc` also `From<uuid::Uuid>` |

`urn-rs` needs Rust 1.89 or later. To build it without SIMD, set `RUSTFLAGS="--cfg urn_rs_scalar"`.

## Correctness

- No text makes a parse panic. `Urn::compose` and the setters panic only if the URN would be 4 GiB or longer, which is more than a `Urn` holds.
- The SIMD kernels are safe code. The only `unsafe` is in the calls that start them, after a check that the CPU has the instructions they need.
- Each SIMD kernel is tested against the scalar code, with every byte value at every position of a short text and with random longer ones. Fuzz targets compare whole parses the same way.
- The conformance cases come from RFC 8141, RFC 2141 and the test suites of other URN libraries, and each one names its source.
- The tests run on AArch64, x86_64, i686 and big-endian s390x.

## Scope

`urn-rs` covers the syntax and equivalence of RFC 8141, for the URNs of every namespace. The support for UUIDs above is the only code for a single namespace. It doesn't resolve URNs or check a NID against the IANA registry.

NIDs that RFC 8141 section 5 keeps out of registration, such as `X-…`, `urn-0`, two-letter NIDs and `xn--…`, are valid syntax, so they parse. So does the NID `urn`, which RFC 2141 section 2.1 reserved and RFC 8141 does not.

## Upgrading from 1.x

2.0 is written from scratch, and its API is not compatible with 1.x. Some 1.x code still compiles but behaves differently, so read the [release notes](CHANGELOG.md) before you upgrade.

## Documentation

The API reference is on [docs.rs](https://docs.rs/urn-rs). The [contributing guide](CONTRIBUTING.md) covers the setup and the checks a pull request must pass.

## Community

Report bugs and suggest features in [issues](https://github.com/mskvarc/urn-rs/issues), and ask questions in [discussions](https://github.com/mskvarc/urn-rs/discussions). Report a vulnerability privately, as the [security policy](SECURITY.md) describes. Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Licence

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE.md) or the [MIT licence](LICENSE-MIT.md), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
