// src/number.rs : encode and decode one quoted-decimal interior.

//! Encode and decode a single decimal / compact-decimal string.
//!
//! Public functions take the subject string first and flags last. Empty
//! flags are pass-through. Non-decimal strings are returned unchanged as
//! [`Cow::Borrowed`].


use crate::{
    error::{
        DecodeError,
        EncodeError,
    },
    flags::Flags,
};

use std::borrow::Cow;


/* /////////////////////////////////////////////////////////////////////////
 * API functions
 */

/// Compacts a decimal string according to `flags`.
///
/// # Parameters
///
/// * `s` — subject string (usually a JSON quoted-field interior);
/// * `flags` — compression flags; empty means pass-through;
///
/// # Errors
///
/// Returns [`EncodeError::ConflictingWholeCodecs`] when
/// [`Flags::validate_for_encode`] fails.
pub fn encode_number<'a>(
    s : &'a str,
    flags : Flags,
) -> Result<Cow<'a, str>, EncodeError> {
    flags.validate_for_encode()?;

    if flags.is_empty() {
        return Ok(Cow::Borrowed(s));
    }

    if flags.contains(Flags::TRIM_FRAC) {
        if let Some(trimmed) = trim_frac_decimal(s) {
            return Ok(trimmed);
        }
    }

    Ok(Cow::Borrowed(s))
}

/// Expands or normalises a compact decimal string according to `flags`.
///
/// With [`Flags::TRIM_FRAC`], trailing fractional zeros are stripped the
/// same way as on encode (canonical form; padding is not restored). Empty
/// flags are pass-through. A `~` in the subject without
/// [`Flags::TILDE_WHOLE`] is a flag mismatch.
///
/// # Parameters
///
/// * `s` — subject string;
/// * `flags` — flags that must match how the value was encoded;
///
/// # Errors
///
/// Returns [`DecodeError::FlagMismatch`] when the subject requires flags
/// that were not supplied.
pub fn decode_number<'a>(
    s : &'a str,
    flags : Flags,
) -> Result<Cow<'a, str>, DecodeError> {
    if flags.is_empty() {
        return Ok(Cow::Borrowed(s));
    }

    if s.contains('~') && !flags.contains(Flags::TILDE_WHOLE) {
        return Err(DecodeError::FlagMismatch);
    }

    if flags.contains(Flags::TRIM_FRAC) {
        if let Some(trimmed) = trim_frac_decimal(s) {
            return Ok(trimmed);
        }
    }

    Ok(Cow::Borrowed(s))
}


/* /////////////////////////////////////////////////////////////////////////
 * helper functions
 */

/// Trims trailing fractional `0` digits from a dotted decimal string.
///
/// Returns [`None`] when `s` is not a signed dotted decimal of ASCII
/// digits. Returns [`Cow::Borrowed`] when already trimmed.
fn trim_frac_decimal(s : &str) -> Option<Cow<'_, str>> {
    let body = s.strip_prefix('-').unwrap_or(s);
    let (int, frac) = body.split_once('.')?;

    if int.is_empty()
        || !int.bytes().all(|b| b.is_ascii_digit())
        || !frac.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }

    let kept = frac.trim_end_matches('0');

    if kept.len() == frac.len() {
        return Some(Cow::Borrowed(s));
    }

    let sign = &s[..s.len() - body.len()];
    let mut out = String::with_capacity(sign.len() + int.len() + 1 + kept.len());

    out.push_str(sign);
    out.push_str(int);
    if !kept.is_empty() {
        out.push('.');
        out.push_str(kept);
    }

    Some(Cow::Owned(out))
}


#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    #![cfg_attr(debug_assertions, allow(unused_imports))]

    mod TEST_decode_number {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            decode_number,
            encode_number,
        };

        use crate::{
            error::DecodeError,
            flags::Flags,
        };

        use std::borrow::Cow;


        #[test]
        fn TEST_decode_number_WITH_tilde_WITHOUT__TILDE_WHOLE__IS_FlagMismatch() {
            assert_eq!(
                Err(DecodeError::FlagMismatch),
                decode_number("1~3", Flags::TRIM_FRAC),
            );
        }


        #[test]
        fn TEST_decode_number__TRIM_FRAC__NORMALISES_LIKE_encode_number() {
            assert_eq!(
                Ok(Cow::Owned("6.6153".to_string())),
                decode_number("6.61530000", Flags::TRIM_FRAC),
            );
            assert_eq!(
                Ok(Cow::Borrowed("6.6153")),
                decode_number("6.6153", Flags::TRIM_FRAC),
            );
        }
    }


    mod TEST_encode_number {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            decode_number,
            encode_number,
        };

        use crate::{
            error::EncodeError,
            flags::Flags,
        };

        use std::borrow::Cow;


        #[test]
        fn TEST_encode_number_AND_decode_number_WITH__EMPTY__Flags_ARE_PASS_THROUGH() {
            let s = "6.61530000";

            assert_eq!(Ok(Cow::Borrowed(s)), encode_number(s, Flags::EMPTY));
            assert_eq!(Ok(Cow::Borrowed(s)), decode_number(s, Flags::EMPTY));
        }


        #[test]
        fn TEST_encode_number_REJECTS_CONFLICTING_WHOLE_CODECS() {
            let flags = Flags::TILDE_WHOLE | Flags::BASE52_WHOLE;

            assert_eq!(
                Err(EncodeError::ConflictingWholeCodecs),
                encode_number("1.0", flags),
            );
        }


        #[test]
        fn TEST_encode_number_THEN_decode_number__TRIM_FRAC__ROUND_TRIP() {
            let flags = Flags::TRIM_FRAC;
            let encoded = encode_number("1000.000", flags).unwrap();

            assert_eq!("1000", encoded.as_ref());
            assert_eq!(
                Ok(Cow::Borrowed(encoded.as_ref())),
                decode_number(encoded.as_ref(), flags),
            );
        }


        #[test]
        fn TEST_encode_number__TRIM_FRAC__DROPS_TRAILING_FRACTIONAL_ZEROS() {
            assert_eq!(
                Ok(Cow::Owned("6.6153".to_string())),
                encode_number("6.61530000", Flags::TRIM_FRAC),
            );
            assert_eq!(
                Ok(Cow::Owned("5".to_string())),
                encode_number("5.0", Flags::TRIM_FRAC),
            );
            assert_eq!(
                Ok(Cow::Owned("5".to_string())),
                encode_number("5.000", Flags::TRIM_FRAC),
            );
            assert_eq!(
                Ok(Cow::Borrowed("200.3")),
                encode_number("200.3", Flags::TRIM_FRAC),
            );
            assert_eq!(
                Ok(Cow::Owned("-1.25".to_string())),
                encode_number("-1.2500", Flags::TRIM_FRAC),
            );
        }


        #[test]
        fn TEST_encode_number__TRIM_FRAC__IS_IDEMPOTENT() {
            let flags = Flags::TRIM_FRAC;
            let once = encode_number("1.2300", flags).unwrap();
            let twice = encode_number(once.as_ref(), flags).unwrap();

            assert_eq!("1.23", once.as_ref());
            assert_eq!(Cow::Borrowed(once.as_ref()), twice);
        }


        #[test]
        fn TEST_encode_number__TRIM_FRAC__LEAVES_NON_DECIMALS_UNCHANGED() {
            assert_eq!(
                Ok(Cow::Borrowed("5")),
                encode_number("5", Flags::TRIM_FRAC),
            );
            assert_eq!(
                Ok(Cow::Borrowed("btc")),
                encode_number("btc", Flags::TRIM_FRAC),
            );
            assert_eq!(
                Ok(Cow::Borrowed("1.2.3")),
                encode_number("1.2.3", Flags::TRIM_FRAC),
            );
        }
    }
}

// ///////////////////////////// end of file //////////////////////////// //
