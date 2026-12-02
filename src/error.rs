// src/error.rs : encode, decode, and stream error types.


use std::{
    error as std_error,
    fmt as std_fmt,
    io as std_io,
};


/* /////////////////////////////////////////////////////////////////////////
 * types
 */


/* /////////////////////////////////////////////////////////////
 * DecodeError
 */

/// Failure while expanding a compact decimal string or JSON text.
#[derive(Clone, Copy)]
#[derive(Debug)]
#[derive(Eq, PartialEq)]
pub enum DecodeError {
    /// The supplied flags do not match those required to expand the form.
    FlagMismatch,
    /// The compact spelling is not well-formed for the supplied flags.
    MalformedCompactForm,
    /// Input ended while still inside a quoted field.
    UnfinishedQuote,
}

// Trait implementations

impl std_fmt::Display for DecodeError {
    fn fmt(
        &self,
        f : &mut std_fmt::Formatter<'_>,
    ) -> std_fmt::Result {
        match self {
            Self::FlagMismatch => f.write_str("decode flags do not match the compact form"),
            Self::MalformedCompactForm => f.write_str("malformed compact decimal form"),
            Self::UnfinishedQuote => f.write_str("input ended while inside a quoted field"),
        }
    }
}

impl std_error::Error for DecodeError {
}


/* /////////////////////////////////////////////////////////////
 * EncodeError
 */

/// Failure while compacting a decimal string or JSON text.
#[derive(Clone, Copy)]
#[derive(Debug)]
#[derive(Eq, PartialEq)]
pub enum EncodeError {
    /// `TILDE_WHOLE` and `BASE52_WHOLE` were both set on encode.
    ConflictingWholeCodecs,
    /// Input ended while still inside a quoted field.
    UnfinishedQuote,
}

// Trait implementations

impl std_fmt::Display for EncodeError {
    fn fmt(
        &self,
        f : &mut std_fmt::Formatter<'_>,
    ) -> std_fmt::Result {
        match self {
            Self::ConflictingWholeCodecs => {
                f.write_str("TILDE_WHOLE and BASE52_WHOLE are mutually exclusive on encode")
            },
            Self::UnfinishedQuote => f.write_str("input ended while inside a quoted field"),
        }
    }
}

impl std_error::Error for EncodeError {
}


/* /////////////////////////////////////////////////////////////
 * StreamError
 */

/// Failure while pushing chunks through a streaming encoder or decoder.
#[derive(Debug)]
pub enum StreamError {
    /// An encode step failed.
    Encode(EncodeError),
    /// A decode step failed.
    Decode(DecodeError),
    /// Writing transformed output failed.
    Io(std_io::Error),
    /// `finish` was called while still inside a quoted field.
    UnfinishedQuote,
}

// Trait implementations

impl std_fmt::Display for StreamError {
    fn fmt(
        &self,
        f : &mut std_fmt::Formatter<'_>,
    ) -> std_fmt::Result {
        match self {
            Self::Encode(error) => std_fmt::Display::fmt(error, f),
            Self::Decode(error) => std_fmt::Display::fmt(error, f),
            Self::Io(error) => std_fmt::Display::fmt(error, f),
            Self::UnfinishedQuote => f.write_str("stream finished while inside a quoted field"),
        }
    }
}

impl std_error::Error for StreamError {
    fn source(&self) -> Option<&(dyn std_error::Error + 'static)> {
        match self {
            Self::Encode(error) => Some(error),
            Self::Decode(error) => Some(error),
            Self::Io(error) => Some(error),
            Self::UnfinishedQuote => None,
        }
    }
}

impl From<DecodeError> for StreamError {
    fn from(error : DecodeError) -> Self {
        match error {
            DecodeError::UnfinishedQuote => Self::UnfinishedQuote,
            other => Self::Decode(other),
        }
    }
}

impl From<std_io::Error> for StreamError {
    fn from(error : std_io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<EncodeError> for StreamError {
    fn from(error : EncodeError) -> Self {
        match error {
            EncodeError::UnfinishedQuote => Self::UnfinishedQuote,
            other => Self::Encode(other),
        }
    }
}


#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    #![cfg_attr(debug_assertions, allow(unused_imports))]


    mod TEST_DecodeError {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            DecodeError,
            EncodeError,
            StreamError,
        };

        use std::error::Error as _;


        #[test]
        fn TEST_DecodeError_Display_FOR_FlagMismatch() {
            assert_eq!(
                "decode flags do not match the compact form",
                DecodeError::FlagMismatch.to_string(),
            );
        }

        #[test]
        fn TEST_DecodeError_Display_FOR_MalformedCompactForm() {
            assert_eq!(
                "malformed compact decimal form",
                DecodeError::MalformedCompactForm.to_string(),
            );
        }

        #[test]
        fn TEST_DecodeError_Display_FOR_UnfinishedQuote() {
            assert_eq!(
                "input ended while inside a quoted field",
                DecodeError::UnfinishedQuote.to_string(),
            );
        }
    }


    mod TEST_EncodeError {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            DecodeError,
            EncodeError,
            StreamError,
        };

        use std::error::Error as _;


        #[test]
        fn TEST_EncodeError_Display_FOR_ConflictingWholeCodecs() {
            assert_eq!(
                "TILDE_WHOLE and BASE52_WHOLE are mutually exclusive on encode",
                EncodeError::ConflictingWholeCodecs.to_string(),
            );
        }

        #[test]
        fn TEST_EncodeError_Display_FOR_UnfinishedQuote() {
            assert_eq!(
                "input ended while inside a quoted field",
                EncodeError::UnfinishedQuote.to_string(),
            );
        }

        #[test]
        fn TEST_StreamError_Display_AND_source_FOR_UnfinishedQuote() {
            let error = StreamError::UnfinishedQuote;

            assert_eq!("stream finished while inside a quoted field", error.to_string());
            assert!(error.source().is_none());
        }
    }


    mod TEST_StreamError {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            DecodeError,
            EncodeError,
            StreamError,
        };

        use std::error::Error as _;


        #[test]
        fn TEST_StreamError_from_EncodeError_PRESERVES_source() {
            let error = StreamError::from(EncodeError::ConflictingWholeCodecs);

            assert_eq!(
                "TILDE_WHOLE and BASE52_WHOLE are mutually exclusive on encode",
                error.to_string(),
            );
            assert!(error.source().is_some());
        }
    }
}

// ///////////////////////////// end of file //////////////////////////// //
