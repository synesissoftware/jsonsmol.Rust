# jsonsmol <!-- omit in toc -->


## Table of Contents <!-- omit in toc -->

- [Introduction](#introduction)
- [Installation](#installation)
- [Examples](#examples)
- [Components](#components)
  - [Flags](#flags)
  - [Number](#number)
  - [Text](#text)
  - [Stream](#stream)
- [Round-trip and lossiness](#round-trip-and-lossiness)
- [License](#license)


## Introduction

Compact quoted decimal strings in JSON financial data (for Rust).

**jsonsmol** shrinks and restores quoted decimal strings inside JSON text.
It is aimed at financial market data, where prices and quantities are almost
always carried as fixed-precision decimal *strings* (for example
`"6.61530000"` or `"1000.00000000"`) so that binary floating point never
appears on the wire. Those spellings preserve exact value, but they also pad
a great deal of weight that a compact archive or stream does not need.
**jsonsmol** rewrites only those quoted numeric forms under selectable
flags; JSON structure and non-numeric fields pass through unchanged.
Encoding keeps the numeric value exact; it does not try to recreate the
exchange's original padding on decode.


## Installation

```toml
jsonsmol = { version = "0" }
```


## Examples

* [examples/encode_number.rs](examples/encode_number.rs) — compact and
  restore one decimal string;
* [examples/encode_text.rs](examples/encode_text.rs) — rewrite quoted
  decimals inside a JSON object line;
* [examples/stream_stdin.rs](examples/stream_stdin.rs) — JSONL filter on
  stdin using [`Encoder`](https://docs.rs/jsonsmol/latest/jsonsmol/struct.Encoder.html);


```bash
cargo run -p jsonsmol --example encode_number
cargo run -p jsonsmol --example encode_number -- 1200000.5000
cargo run -p jsonsmol --example encode_text
cargo run -p jsonsmol --example encode_text -- '{"p":"1000.0000"}'
printf '%s\n' '{"p":"1000.0000"}' | cargo run -p jsonsmol --example stream_stdin
```


## Components


### Flags

[`Flags`](https://docs.rs/jsonsmol/latest/jsonsmol/struct.Flags.html)
selects the codecs. Combine with `|`. Empty flags are pass-through.

* `TRIM_FRAC` — drop trailing fractional `0` digits (lossy for zero count);
* `TILDE_WHOLE` — ≥3 trailing whole zeros as `sig~N` (e.g. `"1000"` →
  `"1~3"`);
* `BASE52_WHOLE` — whole part in base 52 (`A`=0 … `z`=51); mutually
  exclusive with `TILDE_WHOLE` on encode;

`BASE52_WHOLE` on decode expands any letter-only quoted field (including
JSON keys such as `"p"`). Prefer digit keys or array forms when that flag
is set, or restrict the stream to known-numeric fields.


### Number

[`encode_number`](https://docs.rs/jsonsmol/latest/jsonsmol/fn.encode_number.html)
/
[`decode_number`](https://docs.rs/jsonsmol/latest/jsonsmol/fn.decode_number.html)
operate on a single decimal / compact-decimal interior (no quote scan).
Subject string first; flags last. Non-decimal strings are returned
unchanged as `Cow::Borrowed`.


```rust
use jsonsmol::{
    encode_number,
    Flags,
};

let s = encode_number("6.61530000", Flags::TRIM_FRAC).unwrap();
assert_eq!("6.6153", s.as_ref());
```


### Text

[`encode_text`](https://docs.rs/jsonsmol/latest/jsonsmol/fn.encode_text.html)
/
[`decode_text`](https://docs.rs/jsonsmol/latest/jsonsmol/fn.decode_text.html)
walk a full string, honour `\"`, and rewrite only quoted interiors via the
number layer. An unclosed quote is an error.


```rust
use jsonsmol::{
    encode_text,
    Flags,
};

let line = encode_text(r#"{"p":"1.2300"}"#, Flags::TRIM_FRAC).unwrap();
assert_eq!(r#"{"p":"1.23"}"#, line.as_ref());
```


### Stream

[`Decoder`](https://docs.rs/jsonsmol/latest/jsonsmol/struct.Decoder.html)
/
[`Encoder`](https://docs.rs/jsonsmol/latest/jsonsmol/struct.Encoder.html)
accept chunks with `push` and complete with `finish`, writing to any
`std::io::Write`. Quote, escape, and number interiors may span chunks;
`finish` while inside a quote fails.


```rust
use jsonsmol::{
    Encoder,
    Flags,
};

let mut encoder = Encoder::new(Flags::TRIM_FRAC).unwrap();
let mut out = Vec::new();
encoder.push(r#"{"p":"1.23"#, &mut out).unwrap();
encoder.push(r#"00"}"#, &mut out).unwrap();
encoder.finish(&mut out).unwrap();
assert_eq!(br#"{"p":"1.23"}"#, &out[..]);
```


## Round-trip and lossiness

For a given non-empty `flags` value:

* encode then decode yields the **canonical** spelling the codecs emit
  (not the exchange’s original padding once `TRIM_FRAC` is set);
* encode is idempotent under the same flags;
* decode with fewer flags than encode is a hard error when the payload
  requires a missing codec (`~` or base-52 shape);

`TRIM_FRAC` does not restore dropped fractional zeros. A future
`TILDE_FRAC` (see **TODO.md**) is intended as the reversible alternative.


## License

**jsonsmol** is published under the BSD 3-Clause license. See
[LICENSE](LICENSE).

<!-- ########################### end of file ########################### -->
