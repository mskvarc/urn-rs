# Changelog

## [2.1.1](https://github.com/mskvarc/urn-rs/compare/v2.1.0...v2.1.1) - 2026-12-29

### Changes

#### ⚡ Performance

- **urn:** avoid a mispredicted branch for uuids
- **layout:** pack layouts without a zero check
- **scan:** parse short urns faster on sse2
- **component:** split pairs 64 bytes at a time
- **scan:** don't read long urns twice
- compare and normalise 8 bytes at a time
- **scan:** parse short plain urns with one lookup
- **urn:** copy less when composing a urn

#### 📚 Documentation

- rewrite readme, add pages and examples
- correct and rewrap comments

#### 👷 CI

- bump taiki-e/install-action from 2.91.6 to 2.91.9

#### 🧪 Tests

- **urn:** normalise escapes around 128 bytes

#### 🧹 Chores

- update dependencies

## [2.1.0](https://github.com/mskvarc/urn-rs/compare/v2.0.0...v2.1.0) - 2026-12-26

### Highlights

- `normalized_for_namespace()` gives the normal form with the rules of the namespace. It knows one namespace, `uuid`, and writes the UUID of a `urn:uuid:` URN in lower case, so two spellings of one UUID get the same form. `into_normalized_for_namespace()` does the same in place. `normalized()` and `equivalent()` don't change.
- The parser accepts the NID `urn`, as RFC 8141 does.

### Upgrade notes

- `urn:urn:x` is a URN now. 2.0.0 rejected it, because RFC 2141 reserved the NID `urn`. RFC 8141, which obsoletes RFC 2141, doesn't. If your code relied on the rejection, check `urn.nid() == "urn"`.
- `Reason::ReservedNid` is deprecated, because no parse gives it any more. The next major version removes it.

### Changes

#### 🗑️ Deprecations

- **error:** deprecate `Reason::ReservedNid`

#### 🚀 Features

- add `normalized_for_namespace`
- accept the nid `urn`

#### 📚 Documentation

- remove advice for specific standards
- **uuid:** credit rfc 4122 for lower case

#### 📦 Dependencies

- update lockfiles
- bump pct to 5.0.1
- bump rust-toolchain to 1.101.0

#### 👷 CI

- bump taiki-e/install-action from 2.91.5 to 2.91.6

## [2.0.0](https://github.com/mskvarc/urn-rs/releases/tag/v2.0.0) - 2026-12-24

### Highlights

`urn-rs` 2.0 is written from scratch, with a new API, and it is a single crate again.

- `Urn<S>` works over any string storage. `Urn<&str>` borrows, plain `Urn` owns a `String`, and `Urn<Arc<str>>` or `Urn<Cow<str>>` work the same way. Parsing doesn't allocate, and it keeps the text as written.
- The NID, the NSS and the r-, q- and f-components have their own types. You can compare each with a string, and `urn.nid() == "isbn"` ignores case. `Urn::compose` and the setters take components that are already checked, so they return no error.
- If a string isn't a URN, the `SyntaxError` has the reason and the byte offset. `?` turns it into any error type.
- `urn!` and the new `nid!` check a literal at compile time. They don't need a feature or a proc macro.
- The `uuid1` feature converts between `Urn` and `uuid::Uuid`.
- Parsing, comparing and decoding work without an allocator. The parser uses SIMD on AArch64 and x86-64, on stable Rust and without a feature.

### Upgrade notes

Two changes don't cause a compile error, so check your code for them first.

- `==`, `Ord` and `Hash` on a URN compare the text as written. In 1.0.0 they followed RFC 8141 equivalence, so `URN:ISBN:1` was equal to `urn:isbn:1#f`. Replace `a == b` with `a.equivalent(&b)`. If a map or a set depends on the old equality, key it by `urn.assigned_name().normalized().into_owned()`.
- A URN keeps its text as written. In 1.0.0 `as_str()`, `Display`, `String::from(urn)`, serde and the component accessors gave the normal form. To get it, parse with `Urn::parse_normalized` or call `into_normalized()` on an owned URN. Check this wherever you store URNs or send them to something that compares strings.

The compiler finds most of the rest.

- `UrnSlice<'a>` is now `Urn<&'a str>`, and `UrnBuilder` is now `Urn::compose`, which keeps the case of the NID. `UrnBuilder` lowercased it.
- The setters are on `Urn<String>` alone. If you have a borrowed URN, call `into_owned()` first.
- The `percent` module is gone. Each component has `encode` and `decode()`, as in `Nss::encode(text)`. `encode` returns a `Cow<str>`. It accepts empty text, where 1.0.0 returned an error for the NSS, the r-component and the q-component.
- Input of 4 GiB or more is rejected.
- `Debug` prints `"urn:ex:a"`, where 1.0.0 printed `Urn(urn:ex:a)`.
- Depend on `urn-rs` alone. 2.0 has no `urn-rs-core` or `urn-rs-static`. Remove the `static` feature from your manifest, because `urn!` is always there.
- The minimum supported Rust version is 1.89, up from 1.88.
- The licence is MIT or Apache-2.0. 1.0.0 was also available under 0BSD.

This builds a URN in each version.

```rust
// 1.0.0
let urn = UrnBuilder::new("example", "a").r_component(Some("res")).build()?;

// 2.0
let urn = Urn::compose(Parts {
    r_component: Some(RComponent::parse("res")?),
    ..Parts::new(nid!("example"), Nss::parse("a")?)
});
```

The table has the other names that changed.

| 1.0.0 | 2.0 |
|---|---|
| `UrnSlice::try_from(text)` | `Urn::parse(text)` or `Urn::try_from(text)` |
| `Urn::try_from(text)` for a `&str` | `text.parse::<Urn>()` |
| `Urn::try_from(string)` for a `String` | the same, or `Urn::parse(string)` if you don't need the `String` back after an error |
| `try_from` for `&mut str`, `&[u8]`, `&mut [u8]` and `Vec<u8>` | `str::from_utf8(bytes)`, then `Urn::parse` |
| `UrnSlice::from_static(text)` | `urn!("urn:example:a")` for a literal, or `Urn::parse(text)` |
| a `UrnSlice` field that you deserialize | `Urn<Cow<str>>` with `#[serde(borrow)]` |
| `&*urn` and `urn.as_ref()` as a `&UrnSlice` | `urn.as_borrowed()` |
| `urn.as_ref()` as a `&[u8]` | `urn.as_str().as_bytes()` |
| `nid()`, `nss()` and the other accessors, as a `&str` | `nid().as_str()`, `nss().as_str()` |
| `q_pairs()` | `q_component()`, then `pairs()` |
| `set_nss("a")?` | `set_nss(Nss::parse("a")?)` |
| `UrnBuilder::build_slice()?` | `Urn::compose(..)`, then `into_storage()` for a `Urn<Cow<str>>` |
| `into_string()` | `into_inner()` |
| `percent::decode_nss(text)?` | `Nss::parse(text)?.decode().into_utf8()?` |
| `percent::decode_nss_iter(text)` | `Nss::parse(text)?.decode()`, whose items are bytes and not results |
| `percent::decode_q_param(text)?` | `decode().into_utf8()?` on the `QParam` from `pairs()` |
| `percent::encode_nss(text)?` | `Nss::encode(text)` |
| `percent::encode_q_param(text)` | `QParam::encode(text)` |
| `percent::encode_nss_iter(text)?` | `Nss::encode(text)`, or `pct::rfc8141::encode_nss(text)` if you don't have `alloc` |
| `Error::InvalidNid` and the other variants | `error.component()` and `error.reason()` on a `SyntaxError` |

The `percent` functions for the r-, q- and f-components change in the same way as the ones for the NSS.

### Changes

#### 🚀 Features

- add rfc 8141 urns over any string storage

#### 🧹 Chores

- init

<!-- generated by git-cliff -->
