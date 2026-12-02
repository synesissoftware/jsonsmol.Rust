// src/lib.rs : compact quoted decimals in JSON financial data (for Rust).

//! Compact quoted decimal strings in JSON financial data (for Rust).
//!
//! Financial prices and quantities are usually carried as fixed-precision
//! decimal *strings* so binary floating point never appears on the wire.
//! Those spellings preserve exact value, but they also pad weight that a
//! compact archive or stream does not need.
//!
//! This revision publishes [`Flags`], [`encode_number`], [`decode_number`],
//! [`encode_text`], [`decode_text`], and the error types [`DecodeError`],
//! [`EncodeError`], and [`StreamError`]. Streaming transducers are not
//! published yet.


mod error;
mod flags;
mod number;
mod stream;
mod text;


pub use error::{
    DecodeError,
    EncodeError,
    StreamError,
};
pub use flags::Flags;
pub use number::{
    decode_number,
    encode_number,
};
pub use text::{
    decode_text,
    encode_text,
};


#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    #![cfg_attr(debug_assertions, allow(unused_imports))]

    use crate::{
        decode_number,
        decode_text,
        encode_number,
        encode_text,
        DecodeError,
        EncodeError,
        Flags,
        StreamError,
    };

    use std::borrow::Cow;


    #[test]
    fn TEST_CRATE_IDENTITY_VALUES() {
        assert_eq!("jsonsmol", env!("CARGO_PKG_NAME"));
        assert_eq!("0.0.0", env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn TEST_CRATE_ROOT_EXPORTS_ERROR_TYPES() {
        let _ = EncodeError::ConflictingWholeCodecs;
        let _ = DecodeError::FlagMismatch;
        let _ = DecodeError::MalformedCompactForm;
        let _ = StreamError::UnfinishedQuote;
    }

    #[test]
    fn TEST_CRATE_ROOT_EXPORTS_Flags() {
        assert!(Flags::EMPTY.is_empty());
        assert_eq!(Ok(()), Flags::TRIM_FRAC.validate_for_encode());
    }

    #[test]
    fn TEST_CRATE_ROOT_EXPORTS_encode_number_AND_decode_number() {
        assert_eq!(
            Ok(Cow::Owned("1.23".to_string())),
            encode_number("1.2300", Flags::TRIM_FRAC),
        );
        assert_eq!(Ok(Cow::Borrowed("1.23")), decode_number("1.23", Flags::TRIM_FRAC),);
    }

    #[test]
    fn TEST_CRATE_ROOT_EXPORTS_encode_text_AND_decode_text() {
        assert_eq!(
            Ok(Cow::Owned(r#"{"p":"1.23"}"#.to_string())),
            encode_text(r#"{"p":"1.2300"}"#, Flags::TRIM_FRAC),
        );
        assert_eq!(
            Ok(Cow::Borrowed(r#"{"p":"1.23"}"#)),
            decode_text(r#"{"p":"1.23"}"#, Flags::TRIM_FRAC),
        );
    }
}

// ///////////////////////////// end of file //////////////////////////// //
