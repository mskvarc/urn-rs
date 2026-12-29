# How `urn-rs` follows RFC 8141

This page shows what `urn-rs` does with unusual URNs, and which part of [RFC 8141](https://www.rfc-editor.org/rfc/rfc8141) it follows there. It is for people who need the same result as another program, or who wonder why a URN was refused.

**Rules** · [Syntax](#syntax) · [Namespaces](#namespaces) · [Encoding](#encoding) · [Equivalence](#equivalence) · [UUIDs](#uuids)\
**Compare** · [The older RFC 2141](#the-older-rfc-2141) · [Where other parsers differ](#where-other-parsers-differ)

## Syntax

| Input | Result |
|---|---|
| `urn:example:a b` | Refused, because a space has to be escaped ([§&nbsp;2](https://www.rfc-editor.org/rfc/rfc8141#section-2)) |
| `urn:example:é` | Refused, because every character beyond ASCII has to be escaped ([§&nbsp;2](https://www.rfc-editor.org/rfc/rfc8141#section-2)) |
| `urn:example:%zz` | Refused, because two hex digits have to follow a `%` ([RFC&nbsp;3986, §&nbsp;2.1](https://www.rfc-editor.org/rfc/rfc3986#section-2.1)) |
| `urn:example:%FF` | Accepted, because the syntax allows any two hex digits. The RFC asks for UTF-8, and `urn-rs` doesn't check that ([§&nbsp;2.2](https://www.rfc-editor.org/rfc/rfc8141#section-2.2)) |
| `urn:example:/a` | Refused, because the name can't start with a `/` ([§&nbsp;2](https://www.rfc-editor.org/rfc/rfc8141#section-2)) |
| `urn:example:a/../b` | Accepted, and the `..` stays in the normal form, because only the case may change ([§&nbsp;3.1](https://www.rfc-editor.org/rfc/rfc8141#section-3.1)) |
| `urn:example:a?b` | Refused, because a `?` in this place should be an error ([§&nbsp;2](https://www.rfc-editor.org/rfc/rfc8141#section-2)) |
| `urn:example:a?=` | Refused, because a q-component has at least one character ([§&nbsp;2](https://www.rfc-editor.org/rfc/rfc8141#section-2)) |
| `urn:example:a#` | Accepted, with an empty f-component ([§&nbsp;2](https://www.rfc-editor.org/rfc/rfc8141#section-2)) |
| `urn:example:a?+b?+c` | The r-component is `b?+c`, because only `?=` or `#` ends it ([§&nbsp;2.3.1](https://www.rfc-editor.org/rfc/rfc8141#section-2.3.1)) |
| `urn:example:a?=b?+c` | The q-component is `b?+c`, because only `#` ends it ([§&nbsp;2.3.2](https://www.rfc-editor.org/rfc/rfc8141#section-2.3.2)) |

- The whole text has to be a URN. `urn-rs` doesn't trim it, so a space in front or a line break at the end is an error.
- The RFC says that r-components shouldn't be used until another standard gives them a meaning. `urn-rs` reads and writes them anyway.
- The RFC compares a q-component with the query of a URL, but it doesn't say how the parameters are written. `pairs()` splits at every `&` and then at the first `=`. It skips empty pairs, and keeps a `+` as it is.
- A URN of 4&nbsp;GiB or more is refused. That limit comes from `urn-rs` and not from the RFC.

## Namespaces

The part after `urn:` is the namespace identifier, or NID.

| Input | Result |
|---|---|
| `urn:a:b` | Refused, because a NID has 2 to 32 characters ([§&nbsp;2](https://www.rfc-editor.org/rfc/rfc8141#section-2)) |
| `urn:ab-:x` | Refused, because a NID can't end with a hyphen ([§&nbsp;2](https://www.rfc-editor.org/rfc/rfc8141#section-2)) |
| `urn:a_b:x` | Refused, because only letters, digits and hyphens are allowed ([§&nbsp;2](https://www.rfc-editor.org/rfc/rfc8141#section-2)) |
| `urn:X-local:x` | Accepted, although the RFC doesn't call it a valid URN ([appendix&nbsp;C](https://www.rfc-editor.org/rfc/rfc8141#appendix-C)) |
| `urn:de-x:1`<br>`urn:xn--a:1` | Accepted, although nobody can register these ([§&nbsp;5.1](https://www.rfc-editor.org/rfc/rfc8141#section-5.1)) |
| `urn:isbn:hello` | Accepted, because the rules of a namespace aren't checked |

- `urn-rs` checks how a NID is written. It doesn't check whether it is [registered](https://www.iana.org/assignments/urn-namespaces/urn-namespaces.xhtml), and the rules of section 5 are for people who register one.
- The RFC gives the colons in `urn:example:a:b` no meaning of their own ([§&nbsp;5](https://www.rfc-editor.org/rfc/rfc8141#section-5)). Each namespace can define one, so `nss()` returns `a:b` in one piece.

## Encoding

The type of each component has an `encode` function for text that isn't encoded yet.

| Text | Result |
|---|---|
| `é` | `%C3%A9`, the bytes in UTF-8 ([§&nbsp;2.2](https://www.rfc-editor.org/rfc/rfc8141#section-2.2)) |
| `a%20b` | `a%2520b`, because the `%` is part of the text |
| `a/b` | `a%2Fb` from `Nss::encode`, so that the text stays one level of the name |
| `a:b` | `a:b` from `Nss::encode`, because the RFC gives a colon no meaning ([§&nbsp;5](https://www.rfc-editor.org/rfc/rfc8141#section-5)) |
| `a?=b` | `a%3F=b` from `RComponent::encode`, because `?=` would end it ([§&nbsp;2.3.1](https://www.rfc-editor.org/rfc/rfc8141#section-2.3.1)) |
| `a&b=c+d` | `a%26b%3Dc%2Bd` from `QParam::encode` |

- Section 2.2 says that a program must not make URNs out of other names if it doesn't know the rules of the namespace. `Nss::encode` doesn't know them, so look them up first.
- Empty text stays empty. An NSS, an r-component and a q-component can't be empty, so their `parse` refuses it.

## Equivalence

`==` compares the text. `equivalent()` follows [section 3.1](https://www.rfc-editor.org/rfc/rfc8141#section-3.1), and this is what it returns.

| URNs | Equivalent |
|---|---|
| `urn:example:a`<br>`URN:EXAMPLE:a` | Yes, because the case of `urn` and of the NID doesn't count |
| `urn:example:a%2c`<br>`urn:example:a%2C` | Yes, because the case of the hex digits doesn't count |
| `urn:example:a`<br>`urn:example:a?=b#c` | Yes, because the optional components don't count |
| `urn:example:a`<br>`urn:example:A` | No, because the case of the name counts |
| `urn:example:a~b`<br>`urn:example:a%7Eb` | No, because escapes must not be decoded |
| `urn:isbn:0-395-36341-1`<br>`urn:isbn:0395363411` | No, because only the ISBN namespace has the rule that hyphens don't count |

- Normalising a URI by [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2.2) changes `%7E` to `~`, and that makes another URN out of it. Check what your URI library does with URNs before you normalise them with it.
- `normalized()` also writes the hex digits in the optional components in upper case. Section 3.1 doesn't cover those, and this follows [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2.1).
- A namespace can declare more URNs equivalent. `equivalent()` applies no such rule, and `normalized_for_namespace()` applies the one for UUIDs. The example for [ISBNs](../examples/isbn.rs) shows how to add your own.

## UUIDs

`normalized_for_namespace()` writes the UUID of a URN in lower case, and `normalized()` keeps its case. The feature `uuid1` adds `to_uuid()`.

| Input | `to_uuid()` |
|---|---|
| `urn:uuid:F81D…` | The UUID. The case of the digits doesn't matter |
| `urn:uuid:f81d…`<br>without hyphens | `None`, although this is a valid URN |
| `urn:uuid:f81d…#a` | The UUID, and the `#a` is ignored |

[RFC 4122](https://www.rfc-editor.org/rfc/rfc4122#section-3) registered this namespace. It says that programs write the hex digits in lower case and read them in any case. [RFC 9562](https://www.rfc-editor.org/rfc/rfc9562#section-4) replaced it and allows both cases in writing too. `urn-rs` writes lower case, which fits both.

## The older RFC 2141

RFC 8141 replaced [RFC 2141](https://www.rfc-editor.org/rfc/rfc2141) in 2017, and some programs still follow the older one. `urn-rs` follows only RFC 8141.

| Input | RFC 2141 | RFC 8141 |
|---|---|---|
| `urn:a:b` | Valid | Too short |
| `urn:ab-:x` | Valid | Ends with `-` |
| `urn:urn:x` | Reserved | Valid |
| `urn:example:a/b` | Reserved | Valid |
| `urn:example:a~b` | Not valid | Valid |
| `urn:example:a&b` | Not valid | Valid |

If your URNs go to a program that follows only RFC 2141, write `/`, `~` and `&` as escapes yourself, and leave out the optional components. Then use that spelling everywhere, because `a~b` and `a%7Eb` are two different names.

## Where other parsers differ

| Input | Results |
|---|---|
| `urn:ab-:x` | `urn-rs` refuses it. [`urn`](https://crates.io/crates/urn) 0.7.0 accepts it, because RFC 2141 does |
| `urn:example:a?+/b` | `urn-rs` refuses it. [`sip-uri`](https://crates.io/crates/sip-uri) 0.3.0 accepts it, also with `parse_strict` |
| `urn:example:a?+b?+c` | `urn-rs` accepts it. [`go-urn`](https://github.com/leodido/go-urn) 1.5.0 for Go refuses it, also in its mode for RFC 8141 |
| `urn:example:a b` | `urn-rs` refuses it. `sip-uri` reads it as `a%20b` with a warning, and refuses it with `parse_strict` |
| `URN:EXAMPLE:a` | `urn-rs` keeps the text, and `urn` turns it into the normal form |
| `a~b&c` as a name | `Nss::encode` writes `a~b&c`. `urn` writes `a%7Eb%26c`, which is valid in both RFCs |
