# Benchmarks

These are the times that `urn-rs` and other Rust crates take to parse and compare URNs. They are nanoseconds per URN, or per pair under [Compare](#compare), and lower is better. The lowest time in each column is bold, together with every time within 5% of it.

**Results** · [Parse](#parse) · [Compare](#compare) · [Where other libraries are faster](#where-other-libraries-are-faster) · [Long names](#long-names) · [Older x86 CPUs](#older-x86-cpus)\
**Method** · [Inputs](#inputs) · [Computers](#computers) · [How I measured](#how-i-measured) · [Libraries](#libraries) · [Run it yourself](#run-it-yourself)

## In short

`urn-rs` has the lowest time in every table, on both computers. The URNs are generated, so your own may give other times.

All of these crates are quick. With short URNs, the slowest one here parses a thousand of them in less than a millisecond. The difference matters only if you process a lot of them.

## Inputs

| Input | What it is |
|---|---|
| ISBN<br>19&nbsp;bytes | `urn:isbn:` and ten digits |
| IETF<br>37&nbsp;bytes | `urn:ietf:params:` and three words |
| UUID<br>45&nbsp;bytes | `urn:uuid:` and a UUID in lower case |
| Nested<br>56&nbsp;bytes | A UUID after a word, as in `urn:example:sensor:6e8b…` |
| Short<br>15&nbsp;bytes | A random namespace, and a name of three characters |
| Full<br>55&nbsp;bytes | `urn:example:` and a word, with all three optional components |
| Escapes<br>38&nbsp;bytes | Names such as `%3fab%c1x%2e`, with about five escapes |
| Mixed<br>49&nbsp;bytes | Names of 3 to 60 characters. Two in three have an escape, and one in three has an optional component |

The lengths are averages. There are 4,096 different URNs of each kind, and about half as many with a name of 1&nbsp;KiB. A random generator with a fixed start makes them.

The examples in the [registrations at IANA](https://www.iana.org/assignments/urn-namespaces/urn-namespaces.xhtml) look mostly like the first four kinds. Of 138 URNs there, 136 have neither an escape nor an optional component, and 130 have at most 64 bytes.

## Computers

The tables show an Intel Core i9-9980HK. It does nothing but benchmarks, and its clock is fixed at 2.4&nbsp;GHz. That keeps the times steady, but they are longer than in normal use.

Below most tables you can open the same one for an Apple M3 Max. Compare the libraries with each other and not the two CPUs.

## Parse

### Keep the text as written

`Urn::parse(text)`

The other crates here are parsers for URIs or IRIs. They accept a URN because it is a URI, and they don't check the rules that only URNs have.

<!-- table: times parse_urn_generic isbn uuid -->

| Library | ISBN | UUID |
|---|--:|--:|
| **`urn-rs`** | **17** | **18** |
| `oxiri` | 48 | 66 |
| `fluent-uri` | 51 | 85 |
| `oxixml-iri` | 63 | 124 |
| `iri-string` | 72 | 133 |
| `iref` | 152 | 505 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | ISBN | UUID |
|---|--:|--:|
| **`urn-rs`** | **3.7** | **3.7** |
| `oxixml-iri` | 16 | 29 |
| `oxiri` | 17 | 23 |
| `fluent-uri` | 17 | 31 |
| `iri-string` | 19 | 33 |
| `iref` | 46 | 166 |

</details>

<!-- /table -->

<!-- table: times parse_urn_generic components escapes -->

| Library | Full | Escapes |
|---|--:|--:|
| **`urn-rs`** | **40** | **40** |
| `oxiri` | 119 | 172 |
| `fluent-uri` | 159 | 138 |
| `oxixml-iri` | 182 | 206 |
| `iri-string` | 202 | 184 |
| `iref` | 600 | 412 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | Full | Escapes |
|---|--:|--:|
| **`urn-rs`** | **10** | **12** |
| `oxiri` | 38 | 39 |
| `oxixml-iri` | 53 | 51 |
| `fluent-uri` | 56 | 39 |
| `iri-string` | 69 | 57 |
| `iref` | 191 | 140 |

</details>

<!-- /table -->

These are the other four inputs, with the fastest other crate.

<!-- table: next more -->

|  | `urn-rs` | Fastest other |
|---|--:|:--|
| IETF | **18** | 77<br>`oxiri` |
| Nested | **18** | 90<br>`oxiri` |
| Short | **24** | 59<br>`oxiri` |
| Mixed | **61** | 122<br>`fluent-uri` |

<details>
<summary>On the Apple M3 Max</summary>

|  | `urn-rs` | Fastest other |
|---|--:|:--|
| IETF | **3.6** | 24<br>`oxiri` |
| Nested | **3.6** | 27<br>`oxiri` |
| Short | **4.2** | 17<br>`oxixml-iri` |
| Mixed | **11** | 36<br>`oxiri` |

</details>

<!-- /table -->

### Into the normal form

`Urn::parse_normalized(text)`

`urn` writes every URN in its normal form while it parses, so this is the call that does the same work.

<!-- table: next normal -->

|  | `urn-rs` | `urn` |
|---|--:|--:|
| ISBN | **19** | 99 |
| IETF | **19** | 276 |
| UUID | **19** | 424 |
| Nested | **19** | 532 |
| Short | **28** | 104 |
| Full | **41** | 476 |
| Escapes | **125** | 357 |
| Mixed | **67** | 493 |

<details>
<summary>On the Apple M3 Max</summary>

|  | `urn-rs` | `urn` |
|---|--:|--:|
| ISBN | **4.0** | 33 |
| IETF | **3.9** | 80 |
| UUID | **4.0** | 139 |
| Nested | **3.9** | 174 |
| Short | **6.5** | 32 |
| Full | **11** | 138 |
| Escapes | **50** | 132 |
| Mixed | **14** | 159 |

</details>

<!-- /table -->

## Compare

`Urn::parse(first)?.equivalent(&Urn::parse(second)?)`

These are the times to parse two equivalent URNs and compare them. `urn` compares with `==`. With the other spelling, the scheme and the hex digits of the escapes are in the other case.

<!-- table: next pairs -->

|  | `urn-rs` | `urn` |
|---|--:|--:|
| UUID, same spelling | **40** | 683 |
| UUID, other spelling | **53** | 696 |
| Escapes, same spelling | **106** | 633 |
| Escapes, other spelling | **147** | 653 |
| Mixed, same spelling | **124** | 800 |
| Mixed, other spelling | **177** | 874 |

<details>
<summary>On the Apple M3 Max</summary>

|  | `urn-rs` | `urn` |
|---|--:|--:|
| UUID, same spelling | **9.2** | 268 |
| UUID, other spelling | **14** | 301 |
| Escapes, same spelling | **30** | 248 |
| Escapes, other spelling | **35** | 263 |
| Mixed, same spelling | **28** | 308 |
| Mixed, other spelling | **36** | 360 |

</details>

<!-- /table -->

## Where other libraries are faster

I timed the calls on this page with different inputs, 46 cases in all, and no other library was faster in any of them. The smallest lead is a factor of two, over `fluent-uri` with the mixed names on the i9.

I didn't compare the libraries on URNs that are already parsed. `urn` normalises while it parses, so its `==` only compares two texts. `equivalent()` does the same when both names are in the normal form. Otherwise it has to look at the differences each time. If you compare the same URNs often, parse them with `Urn::parse_normalized`.

## Long names

Most URNs are short, but the standard has no limit. This is `Urn::parse` with names of two lengths.

<!-- table: times parse_urn_generic long longer -->

| Library | 128&nbsp;bytes | 1&nbsp;KiB |
|---|--:|--:|
| **`urn-rs`** | **28** | **79** |
| `oxiri` | 164 | 954 |
| `fluent-uri` | 216 | 1,343 |
| `oxixml-iri` | 358 | 2,478 |
| `iri-string` | 389 | 2,727 |
| `iref` | 1,448 | 11,135 |

<details>
<summary>On the Apple M3 Max</summary>

| Library | 128&nbsp;bytes | 1&nbsp;KiB |
|---|--:|--:|
| **`urn-rs`** | **8.8** | **32** |
| `oxiri` | 55 | 327 |
| `fluent-uri` | 88 | 576 |
| `oxixml-iri` | 94 | 619 |
| `iri-string` | 96 | 597 |
| `iref` | 582 | 4,565 |

</details>

<!-- /table -->

## Older x86 CPUs

With `std`, `urn-rs` picks the instructions when your program runs. These are the times of `Urn::parse` on the i9 with `urn-rs` limited to older ones. The last row is a name of 1&nbsp;KiB. [What makes it fast](../README.md#what-makes-it-fast) explains the difference.

<!-- table: own levels -->

|  | AVX2 | SSSE3 | SSE2 |
|---|--:|--:|--:|
| ISBN | 17 | 20 | 19 |
| UUID | 18 | 20 | 19 |
| Full | 40 | 47 | 70 |
| Escapes | 40 | 51 | 73 |
| 1&nbsp;KiB | 79 | 115 | 341 |

<!-- /table -->

## How I measured

- Every library gets the same URNs. I compared the results of `urn`, and for the parsers of URIs whether they accept each URN.
- Of the mixed names, 66 start with a `/`. Those aren't valid URNs, so they are left out for every library.
- I timed `Iri::parse` of `oxiri` and `oxixml-iri`, `Uri::parse` of `fluent-uri`, `UriStr::new` of `iri-string`, `Uri::new` of `iref` and `UrnSlice::try_from` of `urn`.
- These calls borrow the text. `urn` and `Urn::parse_normalized` copy it when it isn't in the normal form.
- Everything is built with Rust 1.101.0 in release mode, with fat LTO and one codegen unit, and without flags for a specific CPU.
- A time is the median of five runs on the i9 and six on the M3 Max. Each run goes through all URNs of one kind, so the CPU can't learn the pattern of one URN.
- On the i9, every run has the functions of the program in another order. The order alone can change a time, and the median evens that out. The M3 Max runs all have the same order.
- Two builds of the same code differ by less than 5% in most cases, so I treat smaller differences as a tie.
- `sip-uri` also parses URNs. It isn't in the tables, because it copies each component into a `String` and so does more work.

## Libraries

I measured `urn-rs` 2.1.1 with `pct` 5.1.1 on 29 December 2026 against these versions.

| Library | What it is |
|---|---|
| [`urn`](https://crates.io/crates/urn) 0.7.0 | A library for URNs |
| [`oxiri`](https://crates.io/crates/oxiri) 0.3.1 | A parser for IRIs |
| [`fluent-uri`](https://crates.io/crates/fluent-uri) 0.4.1 | A library for URIs and IRIs |
| [`iri-string`](https://crates.io/crates/iri-string) 0.7.16 | String types for URIs and IRIs |
| [`iref`](https://crates.io/crates/iref) 5.0.0 | A library for URIs and IRIs |
| [`oxixml-iri`](https://crates.io/crates/oxixml-iri) 0.1.3 | A parser for URIs and IRIs |

## Run it yourself

This runs in a clone of the repository.

```sh
cargo bench --bench compare -- \
  parse/generated-1k
```

This parses 1,024 generated URNs with `urn-rs`, `urn`, `sip-uri`, `oxiri` and `fluent-uri`. In the output, `v2` is `urn-rs` and `v1` is its version 1.0.0. Criterion shows the time for all of the URNs and not for one, so compare the rows with each other. Without the filter you also get cases that parse a single URN again and again, which the CPU learns.

The tables come from a larger program with all of the libraries. It isn't published yet.
