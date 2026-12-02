// src/stream.rs : chunked Decoder and Encoder.

//! Streaming transducers that accept input chunks and write transformed
//! output.
//!
//! Forms follow a push / finish pattern similar to compression write
//! adapters and charset encoders. Quote, escape, and number interiors may
//! span `push` calls; only the current quoted interior is buffered.
//! [`Decoder::finish`] / [`Encoder::finish`] fail with
//! [`StreamError::UnfinishedQuote`] if still inside a quoted field.


use crate::{
    error::{
        EncodeError,
        StreamError,
    },
    flags::Flags,
    number::{
        decode_number,
        encode_number,
    },
};

use base_traits::IsZero as _;

use std::{
    borrow::Cow,
    io as std_io,
};


/* /////////////////////////////////////////////////////////////////////////
 * types
 */


/* /////////////////////////////////////////////////////////////
 * Decoder
 */

/// Streaming decoder: expand quoted compact decimals under [`Flags`].
#[derive(Debug)]
pub struct Decoder {
    flags : Flags,
    scan :  QuoteScan,
}

// API (class) methods

impl Decoder {
    /// Creates a decoder for `flags`.
    pub fn new(flags : Flags) -> Self {
        Self {
            flags,
            scan : QuoteScan::new(),
        }
    }

    /// Consumes the next input `chunk`, writing transformed bytes to `out`.
    ///
    /// Empty flags write `chunk` unchanged. After [`Self::finish`], further
    /// pushes are ignored.
    ///
    /// # Errors
    ///
    /// Propagates decode failures and I/O errors from `out`.
    pub fn push(
        &mut self,
        chunk : &str,
        out : &mut impl std_io::Write,
    ) -> Result<(), StreamError> {
        if self.scan.done {
            return Ok(());
        }
        if self.flags.is_zero() {
            out.write_all(chunk.as_bytes())?;

            return Ok(());
        }

        let flags = self.flags;

        self.scan.push(chunk, out, |interior| {
            decode_number(interior, flags).map_err(StreamError::from)
        })
    }

    /// Completes the stream.
    ///
    /// Empty flags always succeed (pass-through). Otherwise fails when
    /// still inside a quoted field.
    ///
    /// # Errors
    ///
    /// Returns [`StreamError::UnfinishedQuote`] when still inside a quoted
    /// field under non-empty flags.
    pub fn finish(
        &mut self,
        _out : &mut impl std_io::Write,
    ) -> Result<(), StreamError> {
        if self.flags.is_zero() {
            self.scan.done = true;

            return Ok(());
        }

        self.scan.finish()
    }
}


/* /////////////////////////////////////////////////////////////
 * Encoder
 */

/// Streaming encoder: rewrite quoted decimal interiors under [`Flags`].
#[derive(Debug)]
pub struct Encoder {
    flags : Flags,
    scan :  QuoteScan,
}

// API (class) methods

impl Encoder {
    /// Creates an encoder for `flags`.
    ///
    /// # Errors
    ///
    /// Returns [`EncodeError::ConflictingWholeCodecs`] when both whole
    /// codecs are set.
    pub fn new(flags : Flags) -> Result<Self, EncodeError> {
        flags.validate_for_encode()?;

        Ok(Self {
            flags,
            scan : QuoteScan::new(),
        })
    }

    /// Consumes the next input `chunk`, writing transformed bytes to `out`.
    ///
    /// Empty flags write `chunk` unchanged. After [`Self::finish`], further
    /// pushes are ignored.
    ///
    /// # Errors
    ///
    /// Propagates encode failures and I/O errors from `out`.
    pub fn push(
        &mut self,
        chunk : &str,
        out : &mut impl std_io::Write,
    ) -> Result<(), StreamError> {
        if self.scan.done {
            return Ok(());
        }
        if self.flags.is_zero() {
            out.write_all(chunk.as_bytes())?;

            return Ok(());
        }

        let flags = self.flags;

        self.scan.push(chunk, out, |interior| {
            encode_number(interior, flags).map_err(StreamError::from)
        })
    }

    /// Completes the stream.
    ///
    /// Empty flags always succeed (pass-through). Otherwise fails when
    /// still inside a quoted field.
    ///
    /// # Errors
    ///
    /// Returns [`StreamError::UnfinishedQuote`] when still inside a quoted
    /// field under non-empty flags.
    pub fn finish(
        &mut self,
        _out : &mut impl std_io::Write,
    ) -> Result<(), StreamError> {
        if self.flags.is_zero() {
            self.scan.done = true;

            return Ok(());
        }

        self.scan.finish()
    }
}


/* /////////////////////////////////////////////////////////////////////////
 * helper functions / private types
 */

/// Quote scanner: scan quoted fields and rewrite interiors.
#[derive(Debug)]
struct QuoteScan {
    /// True when the stream is complete.
    done :         bool,
    /// True when the current character is an escaped quote.
    escaped :      bool,
    /// True when the current position is inside a quoted field.
    inside_quote : bool,
    /// The interior of the current quoted field.
    interior :     String,
}

// API (class) methods

impl QuoteScan {
    /// Creates a new quote scanner.
    fn new() -> Self {
        Self {
            done :         false,
            escaped :      false,
            inside_quote : false,
            interior :     String::new(),
        }
    }
}

// Mutating methods

impl QuoteScan {
    /// Consumes the next input `chunk`, writing transformed bytes to `out`.
    ///
    /// # Errors
    ///
    /// Propagates stream errors from `map_interior`.
    fn push<F>(
        &mut self,
        chunk : &str,
        out : &mut impl std_io::Write,
        mut map_interior : F,
    ) -> Result<(), StreamError>
    where
        F : FnMut(&str) -> Result<Cow<'_, str>, StreamError>,
    {
        let bytes = chunk.as_bytes();
        let mut i = 0usize;

        while i < bytes.len() {
            if !self.inside_quote {
                if bytes[i] == b'"' {
                    out.write_all(b"\"")?;
                    self.inside_quote = true;
                    self.escaped = false;
                    self.interior.clear();
                    i += 1;
                    continue;
                }

                let start = i;

                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += 1;
                }
                out.write_all(&bytes[start..i])?;
                continue;
            }

            if self.escaped {
                let start = i;

                i += 1;
                self.interior.push_str(&chunk[start..i]);
                self.escaped = false;
                continue;
            }

            if bytes[i] == b'\\' {
                self.interior.push('\\');
                self.escaped = true;
                i += 1;
                continue;
            }

            if bytes[i] == b'"' {
                let mapped = map_interior(&self.interior)?;

                out.write_all(mapped.as_bytes())?;
                out.write_all(b"\"")?;
                self.inside_quote = false;
                self.interior.clear();
                i += 1;
                continue;
            }

            let start = i;

            i += 1;
            while i < bytes.len() {
                let b = bytes[i];

                if b == b'\\' || b == b'"' {
                    break;
                }
                i += 1;
            }
            self.interior.push_str(&chunk[start..i]);
        }

        Ok(())
    }

    /// Completes the stream.
    ///
    /// # Errors
    ///
    /// Returns [`StreamError::UnfinishedQuote`] when still inside a quoted
    /// field.
    fn finish(&mut self) -> Result<(), StreamError> {
        if self.done {
            return Ok(());
        }
        if self.inside_quote {
            return Err(StreamError::UnfinishedQuote);
        }
        self.done = true;

        Ok(())
    }
}


#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    #![cfg_attr(debug_assertions, allow(unused_imports))]

    use super::{
        Decoder,
        Encoder,
    };

    use crate::{
        error::StreamError,
        flags::Flags,
    };


    fn decode_all(
        s : &str,
        flags : Flags,
    ) -> Result<String, StreamError> {
        let mut decoder = Decoder::new(flags);
        let mut buf = Vec::with_capacity(s.len());

        decoder.push(s, &mut buf)?;
        decoder.finish(&mut buf)?;

        Ok(String::from_utf8(buf).expect("utf-8"))
    }


    fn encode_all(
        s : &str,
        flags : Flags,
    ) -> Result<String, StreamError> {
        let mut encoder = Encoder::new(flags)?;
        let mut buf = Vec::with_capacity(s.len());

        encoder.push(s, &mut buf)?;
        encoder.finish(&mut buf)?;

        Ok(String::from_utf8(buf).expect("utf-8"))
    }


    fn encode_split(
        s : &str,
        flags : Flags,
        at : usize,
    ) -> Result<String, StreamError> {
        let mut encoder = Encoder::new(flags)?;
        let mut buf = Vec::with_capacity(s.len());

        encoder.push(&s[..at], &mut buf)?;
        encoder.push(&s[at..], &mut buf)?;
        encoder.finish(&mut buf)?;

        Ok(String::from_utf8(buf).expect("utf-8"))
    }


    mod TEST_Decoder {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::{
            decode_all,
            encode_all,
            encode_split,
        };

        use super::super::{
            Decoder,
            Encoder,
        };

        use crate::{
            error::{
                DecodeError,
                EncodeError,
                StreamError,
            },
            flags::Flags,
            text::{
                decode_text,
                encode_text,
            },
        };


        #[test]
        fn TEST_Decoder_ROUND_TRIPS_Encoder_OUTPUT_ACROSS_CHUNKS() {
            let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;
            let input = r#"{"p":"1000.0000","q":"6.61530000","s":"btc"}"#;
            let encoded = encode_text(input, flags).unwrap();

            for at in 0..=encoded.len() {
                if !encoded.is_char_boundary(at) {
                    continue;
                }

                let mut decoder = Decoder::new(flags);
                let mut buf = Vec::new();

                decoder.push(&encoded[..at], &mut buf).unwrap();
                decoder.push(&encoded[at..], &mut buf).unwrap();
                decoder.finish(&mut buf).unwrap();
                assert_eq!(
                    r#"{"p":"1000","q":"6.6153","s":"btc"}"#,
                    String::from_utf8(buf).unwrap(),
                );
            }
        }

        #[test]
        fn TEST_Decoder_new_AND_push_AND_finish_MATCH_decode_text() {
            let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;
            let input = r#"{"p":"1~3","q":"6.61530000","s":"btc"}"#;
            let expected = decode_text(input, flags).unwrap();

            assert_eq!(expected.as_ref(), decode_all(input, flags).unwrap());
        }

        #[test]
        fn TEST_Decoder_push_PROPAGATES_FlagMismatch() {
            let mut decoder = Decoder::new(Flags::TRIM_FRAC);
            let mut buf = Vec::new();

            assert!(matches!(
                decoder.push(r#"{"p":"1~3"}"#, &mut buf),
                Err(StreamError::Decode(DecodeError::FlagMismatch)),
            ));
        }

        #[test]
        fn TEST_Decoder_push_SPANS_CHUNKS_INSIDE_QUOTES() {
            let flags = Flags::TILDE_WHOLE;
            let input = r#"["1~3","12~5.5"]"#;
            let expected = decode_text(input, flags).unwrap();

            for at in 0..=input.len() {
                if !input.is_char_boundary(at) {
                    continue;
                }

                let mut decoder = Decoder::new(flags);
                let mut buf = Vec::new();

                decoder.push(&input[..at], &mut buf).unwrap();
                decoder.push(&input[at..], &mut buf).unwrap();
                decoder.finish(&mut buf).unwrap();
                assert_eq!(expected.as_ref(), String::from_utf8(buf).unwrap());
            }
        }
    }


    mod TEST_Encoder {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::{
            decode_all,
            encode_all,
            encode_split,
        };

        use super::super::{
            Decoder,
            Encoder,
        };

        use crate::{
            error::{
                DecodeError,
                EncodeError,
                StreamError,
            },
            flags::Flags,
            text::{
                decode_text,
                encode_text,
            },
        };


        #[test]
        fn TEST_Encoder_finish_REJECTS_UNFINISHED_QUOTE() {
            let mut encoder = Encoder::new(Flags::TRIM_FRAC).unwrap();
            let mut buf = Vec::new();

            encoder.push(r#"{"p":"1.23"#, &mut buf).unwrap();
            assert!(matches!(encoder.finish(&mut buf), Err(StreamError::UnfinishedQuote)));
        }

        #[test]
        fn TEST_Encoder_new_AND_push_AND_finish_MATCH_encode_text() {
            let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;
            let input = r#"{"p":"1000.0000","q":"6.61530000","s":"btc"}"#;
            let expected = encode_text(input, flags).unwrap();

            assert_eq!(expected.as_ref(), encode_all(input, flags).unwrap());
        }

        #[test]
        fn TEST_Encoder_new_REJECTS_CONFLICTING_WHOLE_CODECS() {
            let flags = Flags::TILDE_WHOLE | Flags::BASE52_WHOLE;

            assert!(matches!(Encoder::new(flags), Err(EncodeError::ConflictingWholeCodecs)));
        }

        #[test]
        fn TEST_Encoder_push_AND_finish_WITH__EMPTY__Flags_ARE_PASS_THROUGH() {
            let input = r#"{"p":"1.2300"}"#;

            assert_eq!(input, encode_all(input, Flags::EMPTY).unwrap());
            assert_eq!(input, decode_all(input, Flags::EMPTY).unwrap());
        }

        #[test]
        fn TEST_Encoder_push_HONOURS_ESCAPED_QUOTES_ACROSS_CHUNKS() {
            let flags = Flags::TRIM_FRAC;
            let input = r#"{"n":"say \"hi\"","p":"1.2300"}"#;
            let expected = encode_text(input, flags).unwrap();
            let at = input.find('\\').expect("escape") + 1;

            assert!(input.is_char_boundary(at));
            assert_eq!(expected.as_ref(), encode_split(input, flags, at).unwrap());
        }

        #[test]
        fn TEST_Encoder_push_SPANS_CHUNKS_AT_EVERY_BOUNDARY() {
            let flags = Flags::TRIM_FRAC | Flags::BASE52_WHOLE;
            let input = r#"["1.2300","200.3000"]"#;
            let expected = encode_text(input, flags).unwrap();

            for at in 0..=input.len() {
                if !input.is_char_boundary(at) {
                    continue;
                }
                assert_eq!(expected.as_ref(), encode_split(input, flags, at).unwrap());
            }
        }
    }
}

// ///////////////////////////// end of file //////////////////////////// //
