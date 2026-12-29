# The SIMD code of `urn-rs`

This page is for people who want to read, judge or change the SIMD code. It assumes that you know roughly what a vector, a mask and a byte shuffle are. If you don't, the [short version](../README.md#what-makes-it-fast) is a better start.

## What it is built for

The examples in the registrations at IANA are mostly short and plain. Of 138 URNs there, 136 have nothing but `urn:`, a namespace and a name without escapes, and 130 have at most 64 bytes. Most of the design follows from that.

- The first question is whether every byte of the text is one that a name can hold. For a plain URN they all are. Then only `urn:`, the namespace and the first byte of the name are left to check.
- A valid URN of up to 64 bytes is read without a loop over its bytes, unless its namespace has 16 characters or more. From 16 bytes on, four windows of 16 bytes cover it, and they may overlap. A shorter one is filled up to 16 bytes.
- Parsing keeps the text, so the kernels only read. They return 16 bytes, with the ends of the components and one bit for each part. The bit says whether the part is in the normal form.

## One lookup for the whole text

Two tables of 16 bytes say which bytes a name can hold. A byte `b` is looked up by its low and its high half.

```text
found = low[b & 15] & high[b >> 4]
```

The result has eight bits, and it is zero for a byte that no name can hold. Four of the bits are only set for a letter, a digit or a hyphen. Those are the characters of a namespace identifier, or NID.

So one lookup answers two questions. If no byte of the text gives zero, there is no escape, no `?`, no `#` and no wrong character in it. And the first byte after `urn:` without one of the four bits has to be the `:` that ends the NID. Its length and its hyphens are checked with ordinary comparisons.

Whether the NID is in lower case comes from one more mask. All characters of a NID have the bit `0x20`, except the upper-case letters.

The NID has a lookup of its own in text of more than 64 bytes, and when it has 12 characters or more. SSE2 finds the characters of a name and of a NID by comparisons.

## Escapes and optional components

If a byte of a text of up to 64 bytes gives zero, `urn-rs` makes masks of it, with one bit for each byte. These are the ones for a short URN with an escape and a q-component. The first byte is the lowest bit, so `<<` moves a mark to the right in this picture.

```text
text  urn:ab:x%2f?=q
%     ........1.....
hex   ....11...11...
lower ....11....1...
?     ...........1..
```

Two hex digits have to follow every `%`. Two shifts and an `and` check that for the whole text.

```text
digits = percent << 1 | percent << 2
wrong  = digits & !hex
```

If a digit of an escape is in the mask for lower case, that component isn't in the normal form. The first `#` starts the f-component, and the first `?` before it ends the name. The only loop is over the `?` in an r-component, because it ends at the first `?=`.

In text of more than 64 bytes, the first test runs in blocks of 64 and finds the first byte that no name can hold. The full scanner goes on from there. It reads one component after the other, in windows of 16 bytes, and carries the digits of an escape from one window to the next.

In shorter text, the masks accept only valid URNs, and every other text goes to the full scanner. That one goes through the grammar step by step and finds the place of the error. A text that is refused can therefore be read twice. On x86-64 the masks are made in a function of their own, which also reads the text again.

## Comparing and normalising

These have no SIMD code of their own. Comparing skips equal pieces of 16 bytes if one of the two names has an escape in lower case. It looks at the other pieces 8 bytes at a time, in ordinary integers. Without such an escape, the names after the NID have to be equal byte for byte, and only the start is compared in this way. Normalising also goes 8 bytes at a time, up to a length of 128 bytes. In longer text, `pct` searches for each `%`.

Two bytes of a URN that differ only in the bit `0x20` are one letter, once in upper and once in lower case. Such a difference is allowed in `urn`, in the NID, and in the two digits after a `%`.

If both names are in the normal form, `equivalent()` compares the bytes and does nothing else.

`pairs()` finds every `&` and `=` of 64 bytes at once. It uses SSE2 for that on x86-64, and ordinary integers elsewhere.

## Instruction sets

| Target | Kernels | Vector |
|---|---|--:|
| x86-64 | AVX2, with BMI1, BMI2, LZCNT and POPCNT | 32&nbsp;bytes |
| x86-64 | SSSE3 | 16&nbsp;bytes |
| x86-64 | SSE2, by comparisons | 16&nbsp;bytes |
| AArch64, little-endian | NEON | 16&nbsp;bytes |

On x86-64 with `std`, the CPU is asked once and the answer is kept in an atomic. Without `std`, the features of the build decide. Every other target runs the [portable scanner](../src/scan/scalar.rs), which reads long pieces 8 bytes at a time and short ones byte by byte. `urn!` runs it too, when your program is compiled. With `RUSTFLAGS="--cfg urn_rs_scalar"`, the crate has only this one.

SSE2 has no byte shuffle, so it can't look anything up. The first test looks for letters and for the range from `&` to `;`, which cover nearly all bytes of a name. Only if one is left does it compare with the six other characters that are allowed. The loops over windows compare with the ranges that aren't allowed.

The [loops over windows of 16 bytes](../src/scan/simd/kernels.rs) are written once, as macros. A loop has to be compiled inside a function that has the instructions of its CPU, and Rust doesn't allow that for a method of a safe trait. The first test of long text has a short loop over blocks of 64 bytes, and each instruction set has its own.

## Why the `unsafe` code is sound

- The kernels are safe functions. The only `unsafe` code outside the tests is [the calls to them](../src/scan/simd/runtime.rs), and each names the check that allows it.
- No kernel can read outside the text. They load from arrays that normal slicing takes out of it.
- Every version is compared with the portable scanner. The tests put every byte value at every place of texts of 8 to 66 bytes and of some longer ones. Property tests add random text for every version that the computer can run, and fuzzing for the one that it picks.

## What didn't work

- Loading vectors through raw pointers. A plain URN took the same number of instructions. Long text with escapes or components was up to 20% faster, but later changes gained more than that without `unsafe`.
- Finding the components of long text in masks of 64 bytes. For text of up to a few hundred bytes, carrying the state from block to block cost more than it saved on the M3 Max.
- Making the masks in the same function with AVX2. x86-64 has few registers. The function would have to save some on the stack for every URN, also for a plain one.
- A loop of its own for two names in the normal form. The comparison of the standard library is faster, by more than three times for a name of 1&nbsp;KiB.
- Storing each place in a field of its own, and not packed into two numbers. Reading the components gets faster on x86-64, but parsing into the normal form gets slower.
