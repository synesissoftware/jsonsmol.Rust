# jsonsmol - TODO <!-- omit in toc -->


## Table of Contents <!-- omit in toc -->

- [Functional improvements](#functional-improvements)
- [0.2+](#02)
- [Packaging improvements](#packaging-improvements)


## Functional improvements

* [x] ~~~Module layout (`error`, `flags`, `number`, `stream`, `text`) and public error types~~~ - ✅;
* [x] ~~~Runtime `Flags` (`TRIM_FRAC`, `TILDE_WHOLE`, `BASE52_WHOLE`); empty flags pass through~~~ - ✅;
* [x] ~~~`encode_number` / `decode_number` (string first, flags last); `TRIM_FRAC`, `TILDE_WHOLE`, `BASE52_WHOLE`~~~ - ✅;
* [x] ~~~`encode_text` / `decode_text` (quoted-decimal scan)~~~ - ✅;
* [x] ~~~Streaming `Decoder` / `Encoder` (`push` / `finish`); chunk-span unit tests~~~ - ✅;
* [x] ~~~Mutual exclusion of `TILDE_WHOLE` and `BASE52_WHOLE` on encode (`Flags::validate_for_encode`)~~~ - ✅;
* [x] ~~~Decode requires the same flags as encode (else hard error) for tilde/base52 forms~~~ - ✅;
* [x] ~~~Unit tests for `TRIM_FRAC`, `TILDE_WHOLE`, and `BASE52_WHOLE` (+ valid combos)~~~ - ✅;


## 0.2+

* [ ] Consider `CORRECT_OR_INFER_FORMAT` to enable "smart" input encoding whereby possible encoding scheme is inferred depending on content. There are concerns especially with `BASE52_WHOLE`, however, because it's entirely possible to encounter a (genuinely) text field that appears to match base-52 encoding that is not;
* [ ] `STRIP_ANSI` flag, which removes any recognised ANSI SGR (colour) control codes from any strings in the input;
* [ ] `TILDE_FRAC` flag — reversible fractional trailing-zero runs as `frac~N` (e.g. `"120.5000"` → `"120.5~3"`); `TRIM_FRAC` stays the lossy / shortest path and is not round-trippable for zero count;


## Packaging improvements

* [x] ~~~Version **0.1.0** with **CHANGES.md** / **NEWS.md**~~~ - ✅;
* [ ] Publish 0.1.0 to crates.io after review (human-only);
* [x] ~~~README.md badges, Components (Flags, number, text, stream), Examples~~~ - ✅;
* [x] ~~~README Developer Experience~~~ - ✅;
* [ ] README Dependencies catalogue;
* [x] ~~~Examples covering number, text, and stream layers~~~ - ✅;
* [ ] Rewire research `book-shrinker` onto **jsonsmol**;
* [ ] Criterion benches on realistic JSONL book lines;

<!-- ########################### end of file ########################### -->
