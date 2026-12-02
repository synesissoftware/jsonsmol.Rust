# jsonsmol - TODO <!-- omit in toc -->


## Table of Contents <!-- omit in toc -->

- [Functional improvements](#functional-improvements)
- [0.2+](#02)
- [Packaging improvements](#packaging-improvements)


## Functional improvements

* [x] ~~~Module layout (`error`, `flags`, `number`, `stream`, `text`) and public error types~~~ - ✅;
* [x] ~~~Runtime `Flags` (`TRIM_FRAC`, `TILDE_WHOLE`, `BASE52_WHOLE`); empty flags pass through~~~ - ✅;
* [x] ~~~`encode_number` / `decode_number` (string first, flags last); `TRIM_FRAC`, `TILDE_WHOLE`~~~ - ✅;
* [ ] `encode_text` / `decode_text` (quoted-decimal scan);
* [ ] Streaming `Encoder` / `Decoder` (`push` / `finish`);
* [x] ~~~Mutual exclusion of `TILDE_WHOLE` and `BASE52_WHOLE` on encode (`Flags::validate_for_encode`)~~~ - ✅;
* [ ] Decode requires the same flags as encode (else hard error) — base52 forms;
* [x] ~~~Unit tests for `TRIM_FRAC` and `TILDE_WHOLE`~~~ - ✅;
* [ ] Unit tests for base52 (+ valid combos);


## 0.2+

* [ ] `STRIP_ANSI` flag, which removes any recognised ANSI SGR (colour) control codes from any strings in the input;
* [ ] Consider `CORRECT_OR_INFER_FORMAT` to enable "smart" input encoding whereby possible encoding scheme is inferred depending on content. There are concerns especially with `BASE52_WHOLE`, however, because it's entirely possible to encounter a (genuinely) text field that appears to match base-52 encoding that is not;


## Packaging improvements

* [ ] Publish 0.0.0 to crates.io after the boilerplate is reviewed;
* [ ] Full README.md (badges, DX, Dependencies, Components, etc.);
* [ ] Examples covering each public behaviour, finished by 0.1.0;
* [ ] Rewire research `book-shrinker` onto **jsonsmol**;
* [ ] Criterion benches on realistic JSONL book lines;

<!-- ########################### end of file ########################### -->
