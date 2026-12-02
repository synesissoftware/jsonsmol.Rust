# jsonsmol - Changes <!-- omit in toc -->


## 0.1.0 - 3rd December 2026

* added `Flags` (`TRIM_FRAC`, `TILDE_WHOLE`, `BASE52_WHOLE`) with encode mutual exclusion;
* implemented `base-traits` `IsDefault`, `IsEmpty`, `IsZero`, and `Zero` for `Flags`;
* added `Flags::is_empty` and `Flags::is_all`;
* added `encode_number` / `decode_number` for compact decimal interiors;
* added `encode_text` / `decode_text` for quoted-decimal scan over a full string;
* added streaming `Decoder` / `Encoder` (`push` / `finish`) with chunk-span coverage;
* added examples `encode_number`, `encode_text`, and `stream_stdin`;
* added **README.md** badges, Components, Examples, and Developer Experience;


## 0.0.0 - 2nd December 2026

* initial package boilerplate (no encode/decode API yet);

<!-- ########################### end of file ########################### -->
