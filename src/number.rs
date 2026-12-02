// src/number.rs : encode and decode one quoted-decimal interior.

//! Encode and decode a single decimal / compact-decimal string.
//!
//! Public functions take the subject string first and flags last. Empty
//! flags are pass-through. Non-decimal strings are returned unchanged as
//! [`Cow::Borrowed`].
//!
//! [`Flags::TILDE_WHOLE`] rewrites three or more trailing zeros in the
//! whole part as `~N` (for example `"1000.000"` → `"1~3"`).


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

    let mut out : Cow<'a, str> = Cow::Borrowed(s);

    if flags.contains(Flags::TRIM_FRAC) {
        if let Some(Cow::Owned(trimmed)) = trim_frac_decimal(out.as_ref()) {
            out = Cow::Owned(trimmed);
        }
    }

    if flags.contains(Flags::TILDE_WHOLE) {
        if let Some(compacted) = tilde_encode_whole(out.as_ref()) {
            out = Cow::Owned(compacted);
        }
    }

    if out.as_ref() == s {
        Ok(Cow::Borrowed(s))
    } else {
        Ok(out)
    }
}

/// Expands or normalises a compact decimal string according to `flags`.
///
/// With [`Flags::TRIM_FRAC`], trailing fractional zeros are stripped the
/// same way as on encode (canonical form; padding is not restored). With
/// [`Flags::TILDE_WHOLE`], `sig~N` expands to `sig` followed by `N` zeros.
/// Empty flags are pass-through. A `~` without [`Flags::TILDE_WHOLE`] is a
/// flag mismatch.
///
/// # Parameters
///
/// * `s` — subject string;
/// * `flags` — flags that must match how the value was encoded;
///
/// # Errors
///
/// * [`DecodeError::FlagMismatch`] — subject requires flags not supplied;
/// * [`DecodeError::MalformedCompactForm`] — `~` form is not well-formed;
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

    let mut out : Cow<'a, str> = Cow::Borrowed(s);

    if flags.contains(Flags::TILDE_WHOLE) && s.contains('~') {
        out = Cow::Owned(tilde_decode_whole(s)?);
    }

    if flags.contains(Flags::TRIM_FRAC) {
        if let Some(Cow::Owned(trimmed)) = trim_frac_decimal(out.as_ref()) {
            out = Cow::Owned(trimmed);
        }
    }

    if out.as_ref() == s {
        Ok(Cow::Borrowed(s))
    } else {
        Ok(out)
    }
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

    if int.is_empty() || !int.bytes().all(|b| b.is_ascii_digit()) || !frac.bytes().all(|b| b.is_ascii_digit()) {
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

/// Encodes ≥3 trailing whole-part zeros as `~N`.
///
/// Returns [`None`] when `s` is not a plain signed decimal/integer, already
/// contains `~`, or has fewer than three trailing whole zeros.
fn tilde_encode_whole(s : &str) -> Option<String> {
    if s.contains('~') {
        return None;
    }

    let body = s.strip_prefix('-').unwrap_or(s);
    let (int, frac) = match body.split_once('.') {
        Some((int, frac)) => {
            if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (int, Some(frac))
        },
        None => (body, None),
    };

    if int.is_empty() || !int.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    let sig = int.trim_end_matches('0');
    let zeros = int.len() - sig.len();

    if sig.is_empty() || zeros < 3 {
        return None;
    }

    let sign = &s[..s.len() - body.len()];
    let mut out = String::with_capacity(sign.len() + sig.len() + 4 + frac.map_or(0, |f| f.len() + 1));

    out.push_str(sign);
    out.push_str(sig);
    out.push('~');
    out.push_str(&zeros.to_string());
    if let Some(frac) = frac {
        out.push('.');
        out.push_str(frac);
    }

    Some(out)
}

/// Expands `sig~N` (optional fractional part) into a plain decimal string.
fn tilde_decode_whole(s : &str) -> Result<String, DecodeError> {
    let body = s.strip_prefix('-').unwrap_or(s);
    let (int_part, frac) = match body.split_once('.') {
        Some((int_part, frac)) => {
            if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
                return Err(DecodeError::MalformedCompactForm);
            }
            (int_part, Some(frac))
        },
        None => (body, None),
    };

    let (sig, zeros_str) = int_part.split_once('~').ok_or(DecodeError::MalformedCompactForm)?;

    if sig.is_empty()
        || !sig.bytes().all(|b| b.is_ascii_digit())
        || zeros_str.is_empty()
        || zeros_str.as_bytes()[0] == b'0'
        || !zeros_str.bytes().all(|b| b.is_ascii_digit())
        || int_part.matches('~').count() != 1
    {
        return Err(DecodeError::MalformedCompactForm);
    }

    let zeros : usize = zeros_str.parse().map_err(|_| DecodeError::MalformedCompactForm)?;

    if zeros < 3 {
        return Err(DecodeError::MalformedCompactForm);
    }

    let sign = &s[..s.len() - body.len()];
    let mut out = String::with_capacity(sign.len() + sig.len() + zeros + frac.map_or(0, |f| f.len() + 1));

    out.push_str(sign);
    out.push_str(sig);
    out.extend(std::iter::repeat('0').take(zeros));
    if let Some(frac) = frac {
        out.push('.');
        out.push_str(frac);
    }

    Ok(out)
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
            tilde_decode_whole,
            tilde_encode_whole,
            trim_frac_decimal,
        };

        use crate::{
            error::{
                DecodeError,
                EncodeError,
            },
            flags::Flags,
        };

        use std::borrow::Cow;


        #[test]
        fn TEST_decode_number_WITH_tilde_WITHOUT__TILDE_WHOLE__IS_FlagMismatch() {
            assert_eq!(Err(DecodeError::FlagMismatch), decode_number("1~3", Flags::TRIM_FRAC),);
        }

        #[test]
        fn TEST_decode_number__TILDE_WHOLE__EXPANDS_RUNS() {
            assert_eq!(
                Ok(Cow::Owned("1000".to_string())),
                decode_number("1~3", Flags::TILDE_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned("1200000.5".to_string())),
                decode_number("12~5.5", Flags::TILDE_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned("-1000".to_string())),
                decode_number("-1~3", Flags::TILDE_WHOLE),
            );
        }

        #[test]
        fn TEST_decode_number__TILDE_WHOLE__REJECTS_MALFORMED() {
            assert_eq!(
                Err(DecodeError::MalformedCompactForm),
                decode_number("1~", Flags::TILDE_WHOLE),
            );
            assert_eq!(
                Err(DecodeError::MalformedCompactForm),
                decode_number("~3", Flags::TILDE_WHOLE),
            );
            assert_eq!(
                Err(DecodeError::MalformedCompactForm),
                decode_number("1~03", Flags::TILDE_WHOLE),
            );
            assert_eq!(
                Err(DecodeError::MalformedCompactForm),
                decode_number("1~2", Flags::TILDE_WHOLE),
            );
        }

        #[test]
        fn TEST_decode_number__TRIM_FRAC__NORMALISES_LIKE_encode_number() {
            assert_eq!(
                Ok(Cow::Owned("6.6153".to_string())),
                decode_number("6.61530000", Flags::TRIM_FRAC),
            );
            assert_eq!(Ok(Cow::Borrowed("6.6153")), decode_number("6.6153", Flags::TRIM_FRAC),);
        }

        #[test]
        fn TEST_decode_number__TRIM_FRAC__OR__TILDE_WHOLE__EXPANDS_THEN_TRIMS() {
            let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;

            assert_eq!(Ok(Cow::Owned("1000".to_string())), decode_number("1~3.0", flags),);
        }
    }


    mod TEST_encode_number {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            decode_number,
            encode_number,
            tilde_decode_whole,
            tilde_encode_whole,
            trim_frac_decimal,
        };

        use crate::{
            error::{
                DecodeError,
                EncodeError,
            },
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

            assert_eq!(Err(EncodeError::ConflictingWholeCodecs), encode_number("1.0", flags),);
        }

        #[test]
        fn TEST_encode_number_THEN_decode_number__TILDE_WHOLE__ROUND_TRIP() {
            let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;
            let encoded = encode_number("1000.000", flags).unwrap();

            assert_eq!("1~3", encoded.as_ref());
            assert_eq!(
                Ok(Cow::Owned("1000".to_string())),
                decode_number(encoded.as_ref(), flags),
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
        fn TEST_encode_number__TILDE_WHOLE__COMPACTS_RUNS_OF_THREE_OR_MORE() {
            assert_eq!(
                Ok(Cow::Owned("1~3.000".to_string())),
                encode_number("1000.000", Flags::TILDE_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned("12~5.5".to_string())),
                encode_number("1200000.5", Flags::TILDE_WHOLE),
            );
            assert_eq!(Ok(Cow::Borrowed("120.5")), encode_number("120.5", Flags::TILDE_WHOLE),);
            assert_eq!(
                Ok(Cow::Owned("1~3".to_string())),
                encode_number("1000", Flags::TILDE_WHOLE),
            );
        }

        #[test]
        fn TEST_encode_number__TILDE_WHOLE__IS_IDEMPOTENT() {
            let flags = Flags::TILDE_WHOLE;
            let once = encode_number("1000", flags).unwrap();
            let twice = encode_number(once.as_ref(), flags).unwrap();

            assert_eq!("1~3", once.as_ref());
            assert_eq!(Cow::Borrowed(once.as_ref()), twice);
        }

        #[test]
        fn TEST_encode_number__TRIM_FRAC__DROPS_TRAILING_FRACTIONAL_ZEROS() {
            assert_eq!(
                Ok(Cow::Owned("6.6153".to_string())),
                encode_number("6.61530000", Flags::TRIM_FRAC),
            );
            assert_eq!(Ok(Cow::Owned("5".to_string())), encode_number("5.0", Flags::TRIM_FRAC),);
            assert_eq!(
                Ok(Cow::Owned("5".to_string())),
                encode_number("5.000", Flags::TRIM_FRAC),
            );
            assert_eq!(Ok(Cow::Borrowed("200.3")), encode_number("200.3", Flags::TRIM_FRAC),);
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
            assert_eq!(Ok(Cow::Borrowed("5")), encode_number("5", Flags::TRIM_FRAC),);
            assert_eq!(Ok(Cow::Borrowed("btc")), encode_number("btc", Flags::TRIM_FRAC),);
            assert_eq!(Ok(Cow::Borrowed("1.2.3")), encode_number("1.2.3", Flags::TRIM_FRAC),);
        }

        #[test]
        fn TEST_encode_number__TRIM_FRAC__OR__TILDE_WHOLE__TRIMS_THEN_COMPACTS() {
            let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;

            assert_eq!(Ok(Cow::Owned("1~3".to_string())), encode_number("1000.000", flags),);
            assert_eq!(Ok(Cow::Owned("1.23".to_string())), encode_number("1.2300", flags),);
        }
    }


    mod TEST_tilde_decode_whole {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            decode_number,
            encode_number,
            tilde_decode_whole,
            tilde_encode_whole,
            trim_frac_decimal,
        };

        use crate::{
            error::{
                DecodeError,
                EncodeError,
            },
            flags::Flags,
        };

        use std::borrow::Cow;


        #[test]
        fn TEST_tilde_decode_whole_EXPANDS_SIGNED_AND_FRACTIONAL_FORMS() {
            assert_eq!(Ok("1000".to_string()), tilde_decode_whole("1~3"));
            assert_eq!(Ok("1200000.5".to_string()), tilde_decode_whole("12~5.5"));
            assert_eq!(Ok("1000.000".to_string()), tilde_decode_whole("1~3.000"));
            assert_eq!(Ok("-1000".to_string()), tilde_decode_whole("-1~3"));
            assert_eq!(Ok("-1200000.5".to_string()), tilde_decode_whole("-12~5.5"));
            assert_eq!(Ok("10000".to_string()), tilde_decode_whole("1~4"));
            assert_eq!(Ok("12000.34".to_string()), tilde_decode_whole("12~3.34"));
        }

        #[test]
        fn TEST_tilde_decode_whole_REJECTS_MALFORMED_FORMS() {
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole(""),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1000"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("~3"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~2"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~03"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~0"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~~3"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~3~1"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("a~3"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~3a"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~.5"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~3."),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~3.x"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("1~3.1.2"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("-~3"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), tilde_decode_whole("+1~3"),);
        }

        #[test]
        fn TEST_tilde_decode_whole_ROUND_TRIPS_WITH_tilde_encode_whole() {
            for s in ["1000", "1000.000", "1200000.5", "-1000", "-1200000.50", "9000.001"] {
                let encoded = tilde_encode_whole(s).unwrap();
                let decoded = tilde_decode_whole(&encoded).unwrap();

                assert_eq!(s, decoded.as_str());
            }
        }
    }


    mod TEST_tilde_encode_whole {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            decode_number,
            encode_number,
            tilde_decode_whole,
            tilde_encode_whole,
            trim_frac_decimal,
        };

        use crate::{
            error::{
                DecodeError,
                EncodeError,
            },
            flags::Flags,
        };

        use std::borrow::Cow;


        #[test]
        fn TEST_tilde_encode_whole_COMPACTS_RUNS_OF_THREE_OR_MORE() {
            assert_eq!(Some("1~3".to_string()), tilde_encode_whole("1000"));
            assert_eq!(Some("1~3.000".to_string()), tilde_encode_whole("1000.000"));
            assert_eq!(Some("12~5.5".to_string()), tilde_encode_whole("1200000.5"));
            assert_eq!(Some("1~4".to_string()), tilde_encode_whole("10000"));
            assert_eq!(Some("12~3.34".to_string()), tilde_encode_whole("12000.34"));
            assert_eq!(Some("-1~3".to_string()), tilde_encode_whole("-1000"));
            assert_eq!(Some("-12~5.5".to_string()), tilde_encode_whole("-1200000.5"));
            assert_eq!(Some("01~3".to_string()), tilde_encode_whole("01000"));
        }

        #[test]
        fn TEST_tilde_encode_whole_RETURNS_None_WHEN_ALREADY_COMPACT_OR_INELIGIBLE() {
            assert_eq!(None, tilde_encode_whole("1~3"));
            assert_eq!(None, tilde_encode_whole("12~5.5"));
            assert_eq!(None, tilde_encode_whole(""));
            assert_eq!(None, tilde_encode_whole("0"));
            assert_eq!(None, tilde_encode_whole("000"));
            assert_eq!(None, tilde_encode_whole("0000"));
            assert_eq!(None, tilde_encode_whole("100"));
            assert_eq!(None, tilde_encode_whole("120.5"));
            assert_eq!(None, tilde_encode_whole("120.50"));
            assert_eq!(None, tilde_encode_whole("120.500"));
            assert_eq!(None, tilde_encode_whole("120.5000"));
            assert_eq!(None, tilde_encode_whole("10.000"));
            assert_eq!(None, tilde_encode_whole("btc"));
            assert_eq!(None, tilde_encode_whole("1."));
            assert_eq!(None, tilde_encode_whole("1.x"));
            assert_eq!(None, tilde_encode_whole(".1000"));
            assert_eq!(None, tilde_encode_whole("-.1000"));
            assert_eq!(None, tilde_encode_whole("+1000"));
            assert_eq!(None, tilde_encode_whole("1.2.3"));
            assert_eq!(None, tilde_encode_whole("a1000"));
            assert_eq!(None, tilde_encode_whole("1000a"));
        }
    }


    mod TEST_trim_frac_decimal {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            decode_number,
            encode_number,
            tilde_decode_whole,
            tilde_encode_whole,
            trim_frac_decimal,
        };

        use crate::{
            error::{
                DecodeError,
                EncodeError,
            },
            flags::Flags,
        };

        use std::borrow::Cow;


        #[test]
        fn TEST_trim_frac_decimal_PRESERVES_SIGN_AND_WHOLE_DIGITS() {
            assert_eq!(Some(Cow::Owned("-1.25".to_string())), trim_frac_decimal("-1.2500"),);
            assert_eq!(Some(Cow::Owned("-5".to_string())), trim_frac_decimal("-5.000"),);
            assert_eq!(Some(Cow::Owned("01.5".to_string())), trim_frac_decimal("01.50"),);
            assert_eq!(Some(Cow::Owned("0".to_string())), trim_frac_decimal("0.0"),);
            assert_eq!(Some(Cow::Owned("0".to_string())), trim_frac_decimal("0.000"),);
            assert_eq!(Some(Cow::Owned("-0.1".to_string())), trim_frac_decimal("-0.100"),);
        }

        #[test]
        fn TEST_trim_frac_decimal_RETURNS_Borrowed_WHEN_ALREADY_TRIMMED() {
            assert_eq!(Some(Cow::Borrowed("1.23")), trim_frac_decimal("1.23"));
            assert_eq!(Some(Cow::Borrowed("200.3")), trim_frac_decimal("200.3"));
            assert_eq!(Some(Cow::Borrowed("-1.25")), trim_frac_decimal("-1.25"));
            assert_eq!(Some(Cow::Borrowed("1.")), trim_frac_decimal("1."));
            assert_eq!(Some(Cow::Borrowed("0.1")), trim_frac_decimal("0.1"));
        }

        #[test]
        fn TEST_trim_frac_decimal_RETURNS_None_FOR_NON_DOTTED_DECIMALS() {
            assert_eq!(None, trim_frac_decimal(""));
            assert_eq!(None, trim_frac_decimal("5"));
            assert_eq!(None, trim_frac_decimal("-5"));
            assert_eq!(None, trim_frac_decimal("btc"));
            assert_eq!(None, trim_frac_decimal(".5"));
            assert_eq!(None, trim_frac_decimal("-.5"));
            assert_eq!(None, trim_frac_decimal("."));
            assert_eq!(None, trim_frac_decimal("1.2.3"));
            assert_eq!(None, trim_frac_decimal("1.2x"));
            assert_eq!(None, trim_frac_decimal("a.5"));
            assert_eq!(None, trim_frac_decimal("+1.50"));
            assert_eq!(None, trim_frac_decimal("1..0"));
        }

        #[test]
        fn TEST_trim_frac_decimal_TRIMS_TRAILING_FRACTIONAL_ZEROS() {
            assert_eq!(Some(Cow::Owned("6.6153".to_string())), trim_frac_decimal("6.61530000"),);
            assert_eq!(Some(Cow::Owned("5".to_string())), trim_frac_decimal("5.0"),);
            assert_eq!(Some(Cow::Owned("5".to_string())), trim_frac_decimal("5.000"),);
            assert_eq!(Some(Cow::Owned("1.23".to_string())), trim_frac_decimal("1.2300"),);
            assert_eq!(Some(Cow::Owned("1000".to_string())), trim_frac_decimal("1000.000"),);
        }
    }
}

// ///////////////////////////// end of file //////////////////////////// //
