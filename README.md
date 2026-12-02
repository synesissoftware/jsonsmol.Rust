# jsonsmol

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

This revision is package boilerplate only: there is no encode/decode API
yet.


## Installation

```toml
jsonsmol = { version = "0" }
```


## License

**jsonsmol** is published under the BSD 3-Clause license. See
[LICENSE](LICENSE).

<!-- ########################### end of file ########################### -->
