# Contributing to urn-rs

Thank you for helping improve `urn-rs`. This guide explains how to report a problem, set up the project, and get a change merged.

By taking part you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md). To report a security issue, follow the [security policy](SECURITY.md) and do not open a public issue.

## Project Principles

Every review comes back to these, so read them before you write code.

- The crate implements [RFC 8141](https://datatracker.ietf.org/doc/html/rfc8141). A change to how a URN is parsed, compared, normalised or encoded cites the section that justifies it. Where RFC 2141 or another URN library disagrees with RFC 8141, the crate follows RFC 8141.
- NIDs are checked for syntax only, because the rules of RFC 8141 section 5 govern registration.
- Every public item is a SemVer commitment.
- No text makes a parse panic. `Urn::compose` and the setters panic only where the URN would be 4 GiB or longer. `unsafe_code` is denied, and outside the tests `unsafe` appears only in `src/scan/simd/runtime.rs`, which calls the scanner of the CPU, under an `#[expect(unsafe_code, reason = "...")]` and with a `// SAFETY:` comment on each call.
- The crate is `no_std`, and without `alloc` it still parses, compares and decodes.
- Every SIMD kernel returns what the table kernel returns, and is tested against it. `--cfg urn_rs_scalar` builds the crate without the SIMD kernels.

## Reporting a Bug

Open an issue with:

- the crate version and the Cargo features you enabled
- the target, and any `RUSTFLAGS`, since the SIMD kernels differ by CPU
- a minimal code sample that reproduces the problem
- what you expected and what happened
- if the crate disagrees with an RFC, the section and the text that says so

## Proposing a Change

Open a pull request directly for a bug fix or a documentation fix.

Open an issue first for new functionality, a new public item, a new dependency or a breaking change, so the design is agreed before the code is written.

## Setting Up

The stable toolchain is pinned in `rust-toolchain.toml`, and `rustup` installs it on first use. Formatting, the docs.rs build of the docs and the fuzz targets run on the nightly that `fuzz/rust-toolchain.toml` pins, because `rustfmt.toml` uses unstable options and docs.rs builds with `--cfg docsrs`. The MSRV check needs Rust 1.89.0, the `rust-version` in `Cargo.toml`. The `no_std` check needs the `thumbv7em-none-eabihf` target. The other checks need the tools on the last line.

```sh
rustup toolchain install nightly-2026-09-25 --profile minimal --component rustfmt
rustup toolchain install 1.89.0 --profile minimal
rustup target add thumbv7em-none-eabihf
cargo install --locked taplo-cli cargo-deny cargo-machete cargo-semver-checks cargo-fuzz cargo-mutants
```

A newer nightly is a change of its own: it changes the channel of `fuzz/rust-toolchain.toml` and `NIGHTLY` in every workflow that names it.

## Before You Open a Pull Request

Each check below runs in CI and must pass with no warnings. The commands use the nightly of `fuzz/rust-toolchain.toml` as `nightly-2026-09-25`.

| Check | Command |
| --- | --- |
| Format | `cargo +nightly-2026-09-25 fmt --all --check`, and again with `--manifest-path fuzz/Cargo.toml` for the fuzz workspace |
| TOML format | `taplo fmt --check` |
| Clippy | `cargo clippy --all-targets --all-features --locked -- -D warnings`, and again with `--manifest-path fuzz/Cargo.toml --all-targets` for the fuzz workspace |
| Clippy per build | `cargo clippy --all-targets --no-default-features --features "<set>" --locked -- -D warnings`, once for each set: none, `alloc`, `serde`, `uuid1` and `alloc,serde`; then under `RUSTFLAGS="--cfg urn_rs_scalar"` with `--all-features` and with `--no-default-features` |
| Tests | `cargo test --all-features --locked`, and once more under `RUSTFLAGS="--cfg urn_rs_scalar"` |
| Examples | `cargo run --all-features --locked --example NAME` for each file in `examples/` |
| Tests per build | `cargo test --no-default-features --features "<set>" --locked`, once for each set: none, `alloc`, `serde`, `uuid1` and `alloc,serde,uuid1` |
| `no_std` | `cargo build --no-default-features --target thumbv7em-none-eabihf --locked`, and again with `--features alloc,serde,uuid1` |
| MSRV | `cargo +1.89.0 check --all-features --lib --locked`, and again with `--no-default-features` in place of `--all-features` |
| Rustdoc | `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features --locked`, and again with `--no-default-features` in place of `--all-features` |
| Rustdoc as docs.rs builds it | `RUSTDOCFLAGS="-D warnings --cfg docsrs" cargo +nightly-2026-09-25 doc --no-deps --all-features --locked -Zunstable-options -Zrustdoc-scrape-examples` |
| SemVer | `cargo semver-checks check-release --all-features` |
| Licences, advisories, bans and sources | `cargo deny check` |
| Unused dependencies | `cargo machete` |

CI also runs the tests on i686, on big-endian s390x, on AArch64, macOS and Windows, and at `x86-64-v3`. On each push to main it runs each fuzz target for a minute, and once a week it runs the mutation tests.

The lint levels in `Cargo.toml`, `fuzz/Cargo.toml`, `clippy.toml`, `rustfmt.toml`, `.taplo.toml` and `deny.toml` are project policy. Fix the code, not the lint. Do not lower a level or add `#[allow(...)]` or `#[expect(...)]`. If you think a lint is wrong for one specific case, say why in the pull request.

## Tests

- Every module has tests, in a `tests` module next to it or in `tests/`.
- A change to parsing, normalisation, equivalence or encoding adds cases to `tests/rfc8141/cases`: `valid.rs`, `invalid.rs` or `equivalence.rs`. Every case names its source with `.src(...)`, such as the RFC section or the test suite of another URN library.
- Every rejection the crate promises has a test that matches on the reason and the offset.
- `tests/differential` compares the crate with urn-rs 1.0.0 on generated input, and `tests/rfc8141/other_parsers` lists every case on which another URN parser disagrees, with the reason. `PROPTEST_CASES` sets how many cases each property runs.
- The fuzz targets live in `fuzz/`, a cargo workspace of its own that builds on nightly. Run one with `cargo +nightly-2026-09-25 fuzz run <target> -- -dict=fuzz/urn.dict`, for `parse_any`, `normalize_any`, `compose_any`, `percent_any` and `kernels_any`. A change to the scanner or an encoder runs the fuzz targets it reaches for a few minutes.
- `cargo mutants --all-features` finds no mutant that the tests miss. `.cargo/mutants.toml` lists the ones no test can catch, each with the reason. When an edit moves a line listed there, check that the reason still holds, then update the line and column.
- The benchmarks are `cargo bench --bench parse` for the operations of this crate and `cargo bench --bench compare` against urn-rs 1.0.0 and other parsers. A change meant to make something faster shows a benchmark before and after it.
- A change to a SIMD kernel or to a rule of the parser also corrects the page about it, [the SIMD code](docs/simd.md) or [the standards](docs/standards.md).

## Dependencies

- Before writing new functionality, look for a well-maintained crate that already does it.
- Every downstream build pays for a dependency. The default build depends directly on `pct` alone, which does the percent-encoding, and every other dependency sits behind a feature. When a dependency's default features pull in something the crate doesn't use, or `std`, set `default-features = false` and list only the features it needs.
- Declare full versions (`1.2.3`, never `1` or `1.2`) and no range operators, except the `=` pins of the parsers that the tests compare with. Keep every dependency table in alphabetical order.
- Name a feature after the standard or the crate it enables, and enable optional dependencies with `dep:`.
- `Cargo.lock` and `fuzz/Cargo.lock` are committed, and CI builds with `--locked`.

## Commits

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org), written in lowercase. The types are `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `style`, `build`, `ci` and `chore`. Mark a breaking change with `!`, as in `feat(component)!: rename the check of the normal form`.

The changelog is generated from commit messages with `git-cliff`, and a commit that does not follow the format is left out of it.

## Pull Requests

- Keep a pull request to one concern.
- A change to an API updates every caller in the same pull request, and nothing is kept around for compatibility.

## Licence

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed under the [Apache License, Version 2.0](LICENSE-APACHE.md) and the [MIT licence](LICENSE-MIT.md), without any additional terms or conditions.
