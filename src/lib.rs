// src/lib.rs : compact quoted decimals in JSON financial data (for Rust).

//! Compact quoted decimal strings in JSON financial data (for Rust).
//!
//! Financial prices and quantities are usually carried as fixed-precision
//! decimal *strings* so binary floating point never appears on the wire.
//! Those spellings preserve exact value, but they also pad weight that a
//! compact archive or stream does not need.
//!
//! This revision publishes [`Flags`] and the error types [`DecodeError`],
//! [`EncodeError`], and [`StreamError`]. Encode and decode APIs are not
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


#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    #![cfg_attr(debug_assertions, allow(unused_imports))]

    use crate::{
        DecodeError,
        EncodeError,
        Flags,
        StreamError,
    };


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
}

// ///////////////////////////// end of file //////////////////////////// //
