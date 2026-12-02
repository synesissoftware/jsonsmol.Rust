// src/number.rs : encode and decode one quoted-decimal interior.

//! Encode and decode a single decimal / compact-decimal string.
//!
//! Public functions take the subject string first and flags last. Empty
//! flags are pass-through. Non-decimal strings are returned unchanged as
//! [`Cow::Borrowed`].
//!
//! * [`Flags::TRIM_FRAC`] — drop trailing fractional zeros;
//! * [`Flags::TILDE_WHOLE`] — ≥3 trailing whole zeros as `sig~N`;
//! * [`Flags::BASE52_WHOLE`] — whole part in base 52 (`A`=0 … `z`=51);


use crate::{
    error::{
        DecodeError,
        EncodeError,
    },
    flags::Flags,
};

use base_traits::IsZero as _;

use std::borrow::Cow;


/* /////////////////////////////////////////////////////////////////////////
 * constants
 */

const BASE52_DIGITS : &[u8; 52] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";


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

    if flags.is_zero() {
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

    if flags.contains(Flags::BASE52_WHOLE) {
        if let Some(compacted) = base52_encode_whole(out.as_ref()) {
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
/// same way as on encode. With [`Flags::TILDE_WHOLE`], `sig~N` expands to
/// `sig` followed by `N` zeros. With [`Flags::BASE52_WHOLE`], a base-52
/// whole part expands to decimal digits. Empty flags are pass-through.
///
/// # Parameters
///
/// * `s` — subject string;
/// * `flags` — flags that must match how the value was encoded;
///
/// # Errors
///
/// * [`DecodeError::FlagMismatch`] — subject requires flags not supplied;
/// * [`DecodeError::MalformedCompactForm`] — compact form is not
///   well-formed;
pub fn decode_number<'a>(
    s : &'a str,
    flags : Flags,
) -> Result<Cow<'a, str>, DecodeError> {
    if flags.is_zero() {
        return Ok(Cow::Borrowed(s));
    }

    if s.contains('~') && !flags.contains(Flags::TILDE_WHOLE) {
        return Err(DecodeError::FlagMismatch);
    }

    if looks_like_base52_compact(s) && !flags.contains(Flags::BASE52_WHOLE) {
        return Err(DecodeError::FlagMismatch);
    }

    let mut out : Cow<'a, str> = Cow::Borrowed(s);

    if flags.contains(Flags::TILDE_WHOLE) && s.contains('~') {
        out = Cow::Owned(tilde_decode_whole(s)?);
    } else if flags.contains(Flags::BASE52_WHOLE) && whole_has_base52_letter(out.as_ref()) {
        out = Cow::Owned(base52_decode_whole(out.as_ref())?);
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
    let (whole, frac) = body.split_once('.')?;

    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    let kept = frac.trim_end_matches('0');

    if kept.len() == frac.len() {
        return Some(Cow::Borrowed(s));
    }

    let sign = &s[..s.len() - body.len()];
    let mut out = String::with_capacity(sign.len() + whole.len() + 1 + kept.len());

    out.push_str(sign);
    out.push_str(whole);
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
    let (whole, frac) = match body.split_once('.') {
        Some((whole, frac)) => {
            if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (whole, Some(frac))
        },
        None => (body, None),
    };

    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    let sig = whole.trim_end_matches('0');
    let zeros = whole.len() - sig.len();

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

/// Rewrites a decimal whole part in base 52 (`A`=0 … `z`=51).
///
/// Skips values with leading zeros (other than a lone `0`) and wholes that
/// already contain letters. Returns [`None`] when not applicable.
fn base52_encode_whole(s : &str) -> Option<String> {
    if s.contains('~') {
        return None;
    }

    let body = s.strip_prefix('-').unwrap_or(s);
    let (whole, frac) = match body.split_once('.') {
        Some((whole, frac)) => {
            if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (whole, Some(frac))
        },
        None => (body, None),
    };

    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    if whole.len() > 1 && whole.starts_with('0') {
        return None;
    }

    let n : u128 = whole.parse().ok()?;
    let encoded = to_base52(n);
    let sign = &s[..s.len() - body.len()];
    let mut out = String::with_capacity(sign.len() + encoded.len() + frac.map_or(0, |f| f.len() + 1));

    out.push_str(sign);
    out.push_str(&encoded);
    if let Some(frac) = frac {
        out.push('.');
        out.push_str(frac);
    }

    Some(out)
}

/// Expands a base-52 whole part to decimal digits.
fn base52_decode_whole(s : &str) -> Result<String, DecodeError> {
    let body = s.strip_prefix('-').unwrap_or(s);
    let (whole, frac) = match body.split_once('.') {
        Some((whole, frac)) => {
            if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
                return Err(DecodeError::MalformedCompactForm);
            }
            (whole, Some(frac))
        },
        None => (body, None),
    };

    if whole.is_empty() || !whole.bytes().all(is_base52_digit) {
        return Err(DecodeError::MalformedCompactForm);
    }

    let n = from_base52(whole)?;
    let sign = &s[..s.len() - body.len()];
    let decimal = n.to_string();
    let mut out = String::with_capacity(sign.len() + decimal.len() + frac.map_or(0, |f| f.len() + 1));

    out.push_str(sign);
    out.push_str(&decimal);
    if let Some(frac) = frac {
        out.push('.');
        out.push_str(frac);
    }

    Ok(out)
}

fn to_base52(mut n : u128) -> String {
    let mut buf = Vec::new();

    loop {
        buf.push(BASE52_DIGITS[(n % 52) as usize]);
        n /= 52;
        if n == 0 {
            break;
        }
    }

    buf.reverse();
    String::from_utf8(buf).expect("base52 digits are ASCII")
}

fn from_base52(s : &str) -> Result<u128, DecodeError> {
    let mut n : u128 = 0;

    for b in s.bytes() {
        let digit = match b {
            b'A'..=b'Z' => (b - b'A') as u128,
            b'a'..=b'z' => (b - b'a') as u128 + 26,
            _ => return Err(DecodeError::MalformedCompactForm),
        };
        n = n
            .checked_mul(52)
            .and_then(|v| v.checked_add(digit))
            .ok_or(DecodeError::MalformedCompactForm)?;
    }

    Ok(n)
}

fn is_base52_digit(b : u8) -> bool {
    b.is_ascii_uppercase() || b.is_ascii_lowercase()
}

fn whole_has_base52_letter(s : &str) -> bool {
    let body = s.strip_prefix('-').unwrap_or(s);
    let whole = body.split_once('.').map_or(body, |(w, _)| w);

    whole.bytes().any(is_base52_digit)
}

/// True when `s` looks like a base-52 compact number (not plain text).
///
/// Pure letter strings without a fractional part stay non-decimal
/// (pass-through under other flags). A letter in the whole part plus a
/// digit fractional part, or a mix of letters and digits in the whole,
/// counts as compact.
fn looks_like_base52_compact(s : &str) -> bool {
    if s.contains('~') {
        return false;
    }

    let body = s.strip_prefix('-').unwrap_or(s);
    let (whole, frac) = match body.split_once('.') {
        Some((whole, frac)) => {
            if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
            (whole, Some(frac))
        },
        None => (body, None),
    };

    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit() || is_base52_digit(b))
        || !whole.bytes().any(is_base52_digit)
    {
        return false;
    }

    frac.is_some() || whole.bytes().any(|b| b.is_ascii_digit())
}


#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    #![cfg_attr(debug_assertions, allow(unused_imports))]


    mod TEST_base52_decode_whole {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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
        fn TEST_base52_decode_whole_EXPANDS_SIGNED_AND_FRACTIONAL_FORMS() {
            assert_eq!(Ok("1.23".to_string()), base52_decode_whole("B.23"));
            assert_eq!(Ok("200.3".to_string()), base52_decode_whole("Ds.3"));
            assert_eq!(Ok("5".to_string()), base52_decode_whole("F"));
            assert_eq!(Ok("-52".to_string()), base52_decode_whole("-BA"));
            assert_eq!(Ok("0".to_string()), base52_decode_whole("A"));
            assert_eq!(Ok("51".to_string()), base52_decode_whole("z"));
            assert_eq!(Ok("52".to_string()), base52_decode_whole("BA"));
        }

        #[test]
        fn TEST_base52_decode_whole_REJECTS_MALFORMED_FORMS() {
            assert_eq!(Err(DecodeError::MalformedCompactForm), base52_decode_whole(""),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), base52_decode_whole("B!"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), base52_decode_whole("B.x"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), base52_decode_whole("B."),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), base52_decode_whole(".23"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), base52_decode_whole("B1"),);
            assert_eq!(Err(DecodeError::MalformedCompactForm), base52_decode_whole("+B"),);
        }

        #[test]
        fn TEST_base52_decode_whole_ROUND_TRIPS_WITH_base52_encode_whole() {
            for s in ["0", "1", "5", "51", "52", "200.3", "1.23", "-52", "-1.5"] {
                let encoded = base52_encode_whole(s).unwrap();
                let decoded = base52_decode_whole(&encoded).unwrap();

                assert_eq!(s, decoded.as_str());
            }
        }
    }


    mod TEST_base52_encode_whole {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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
        fn TEST_base52_encode_whole_COMPACTS_DECIMAL_WHOLE_PARTS() {
            assert_eq!(Some("A".to_string()), base52_encode_whole("0"));
            assert_eq!(Some("B.23".to_string()), base52_encode_whole("1.23"));
            assert_eq!(Some("Ds.3".to_string()), base52_encode_whole("200.3"));
            assert_eq!(Some("F".to_string()), base52_encode_whole("5"));
            assert_eq!(Some("z".to_string()), base52_encode_whole("51"));
            assert_eq!(Some("BA".to_string()), base52_encode_whole("52"));
            assert_eq!(Some("-BA".to_string()), base52_encode_whole("-52"));
            assert_eq!(Some("-B.5".to_string()), base52_encode_whole("-1.5"));
        }

        #[test]
        fn TEST_base52_encode_whole_RETURNS_None_WHEN_INELIGIBLE() {
            assert_eq!(None, base52_encode_whole(""));
            assert_eq!(None, base52_encode_whole("01.5"));
            assert_eq!(None, base52_encode_whole("0100"));
            assert_eq!(None, base52_encode_whole("1~3"));
            assert_eq!(None, base52_encode_whole("B.23"));
            assert_eq!(None, base52_encode_whole("Ds.3"));
            assert_eq!(None, base52_encode_whole("btc"));
            assert_eq!(None, base52_encode_whole("1."));
            assert_eq!(None, base52_encode_whole("1.x"));
            assert_eq!(None, base52_encode_whole(".5"));
            assert_eq!(None, base52_encode_whole("+1"));
            assert_eq!(None, base52_encode_whole("1.2.3"));
            assert_eq!(None, base52_encode_whole("a100"));
        }
    }


    mod TEST_decode_number {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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
        fn TEST_decode_number_WITH_base52_WITHOUT__BASE52_WHOLE__IS_FlagMismatch() {
            assert_eq!(Err(DecodeError::FlagMismatch), decode_number("B.23", Flags::TRIM_FRAC),);
            assert_eq!(Err(DecodeError::FlagMismatch), decode_number("Ds3", Flags::TRIM_FRAC),);
        }

        #[test]
        fn TEST_decode_number_WITH_tilde_WITHOUT__TILDE_WHOLE__IS_FlagMismatch() {
            assert_eq!(Err(DecodeError::FlagMismatch), decode_number("1~3", Flags::TRIM_FRAC),);
        }

        #[test]
        fn TEST_decode_number__BASE52_WHOLE__EXPANDS_WHOLE_PART() {
            assert_eq!(
                Ok(Cow::Owned("1.23".to_string())),
                decode_number("B.23", Flags::BASE52_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned("200.3".to_string())),
                decode_number("Ds.3", Flags::BASE52_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned("-52".to_string())),
                decode_number("-BA", Flags::BASE52_WHOLE),
            );
            assert_eq!(Ok(Cow::Owned("5".to_string())), decode_number("F", Flags::BASE52_WHOLE),);
        }

        #[test]
        fn TEST_decode_number__BASE52_WHOLE__REJECTS_MALFORMED() {
            assert_eq!(
                Err(DecodeError::MalformedCompactForm),
                decode_number("B!", Flags::BASE52_WHOLE),
            );
            assert_eq!(
                Err(DecodeError::MalformedCompactForm),
                decode_number("B.x", Flags::BASE52_WHOLE),
            );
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
        fn TEST_decode_number__TRIM_FRAC__OR__BASE52_WHOLE__EXPANDS_THEN_TRIMS() {
            let flags = Flags::TRIM_FRAC | Flags::BASE52_WHOLE;

            assert_eq!(Ok(Cow::Owned("1.23".to_string())), decode_number("B.2300", flags),);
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
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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
        fn TEST_encode_number_THEN_decode_number__BASE52_WHOLE__ROUND_TRIP() {
            let flags = Flags::TRIM_FRAC | Flags::BASE52_WHOLE;
            let encoded = encode_number("200.3000", flags).unwrap();

            assert_eq!("Ds.3", encoded.as_ref());
            assert_eq!(
                Ok(Cow::Owned("200.3".to_string())),
                decode_number(encoded.as_ref(), flags),
            );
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
        fn TEST_encode_number__BASE52_WHOLE__COMPACTS_WHOLE_PART() {
            assert_eq!(
                Ok(Cow::Owned("B.23".to_string())),
                encode_number("1.23", Flags::BASE52_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned("Ds.3".to_string())),
                encode_number("200.3", Flags::BASE52_WHOLE),
            );
            assert_eq!(Ok(Cow::Owned("F".to_string())), encode_number("5", Flags::BASE52_WHOLE),);
            assert_eq!(
                Ok(Cow::Owned("-BA".to_string())),
                encode_number("-52", Flags::BASE52_WHOLE),
            );
            assert_eq!(Ok(Cow::Borrowed("01.5")), encode_number("01.5", Flags::BASE52_WHOLE),);
        }

        #[test]
        fn TEST_encode_number__BASE52_WHOLE__IS_IDEMPOTENT() {
            let flags = Flags::BASE52_WHOLE;
            let once = encode_number("200.3", flags).unwrap();
            let twice = encode_number(once.as_ref(), flags).unwrap();

            assert_eq!("Ds.3", once.as_ref());
            assert_eq!(Cow::Borrowed(once.as_ref()), twice);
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
            assert_eq!(Ok(Cow::Borrowed("120.50")), encode_number("120.50", Flags::TILDE_WHOLE),);
            assert_eq!(
                Ok(Cow::Borrowed("120.500")),
                encode_number("120.500", Flags::TILDE_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Borrowed("120.5000")),
                encode_number("120.5000", Flags::TILDE_WHOLE),
            );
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
        fn TEST_encode_number__TRIM_FRAC__OR__BASE52_WHOLE__TRIMS_THEN_COMPACTS() {
            let flags = Flags::TRIM_FRAC | Flags::BASE52_WHOLE;

            assert_eq!(Ok(Cow::Owned("B.23".to_string())), encode_number("1.2300", flags),);
            assert_eq!(Ok(Cow::Owned("-BA".to_string())), encode_number("-52.0", flags),);
        }

        #[test]
        fn TEST_encode_number__TRIM_FRAC__OR__TILDE_WHOLE__TRIMS_THEN_COMPACTS() {
            let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;

            assert_eq!(Ok(Cow::Owned("1~3".to_string())), encode_number("1000.000", flags),);
            assert_eq!(Ok(Cow::Owned("1.23".to_string())), encode_number("1.2300", flags),);
        }
    }


    mod TEST_from_base52 {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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
        fn TEST_from_base52_PARSES_DIGITS_AND_REJECTS_INVALID() {
            assert_eq!(Ok(0), from_base52("A"));
            assert_eq!(Ok(1), from_base52("B"));
            assert_eq!(Ok(25), from_base52("Z"));
            assert_eq!(Ok(26), from_base52("a"));
            assert_eq!(Ok(51), from_base52("z"));
            assert_eq!(Ok(52), from_base52("BA"));
            assert_eq!(Ok(200), from_base52("Ds"));
            assert_eq!(Ok(0), from_base52(""));
            assert_eq!(Err(DecodeError::MalformedCompactForm), from_base52("0"));
            assert_eq!(Err(DecodeError::MalformedCompactForm), from_base52("B!"));
            assert_eq!(Err(DecodeError::MalformedCompactForm), from_base52("B1"));
        }
    }


    mod TEST_is_base52_digit {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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
        fn TEST_is_base52_digit_ACCEPTS_ONLY_ASCII_LETTERS() {
            assert!(is_base52_digit(b'A'));
            assert!(is_base52_digit(b'Z'));
            assert!(is_base52_digit(b'a'));
            assert!(is_base52_digit(b'z'));
            assert!(!is_base52_digit(b'0'));
            assert!(!is_base52_digit(b'9'));
            assert!(!is_base52_digit(b'!'));
            assert!(!is_base52_digit(b'_'));
            assert!(!is_base52_digit(b'~'));
        }
    }


    mod TEST_looks_like_base52_compact {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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
        fn TEST_looks_like_base52_compact_DETECTS_COMPACT_SHAPES() {
            assert!(looks_like_base52_compact("B.23"));
            assert!(looks_like_base52_compact("Ds.3"));
            assert!(looks_like_base52_compact("-BA1"));
            assert!(looks_like_base52_compact("B1"));
            assert!(!looks_like_base52_compact("btc"));
            assert!(!looks_like_base52_compact("F"));
            assert!(!looks_like_base52_compact("200.3"));
            assert!(!looks_like_base52_compact("1~3"));
            assert!(!looks_like_base52_compact("B.x"));
            assert!(!looks_like_base52_compact(""));
            assert!(!looks_like_base52_compact(".23"));
            assert!(!looks_like_base52_compact("+B.23"));
        }
    }


    mod TEST_tilde_decode_whole {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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


    mod TEST_to_base52 {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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
        fn TEST_to_base52_ENCODES_VALUES() {
            assert_eq!("A", to_base52(0));
            assert_eq!("B", to_base52(1));
            assert_eq!("Z", to_base52(25));
            assert_eq!("a", to_base52(26));
            assert_eq!("z", to_base52(51));
            assert_eq!("BA", to_base52(52));
            assert_eq!("Ds", to_base52(200));
        }
    }


    mod TEST_trim_frac_decimal {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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


    mod TEST_whole_has_base52_letter {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            base52_decode_whole,
            base52_encode_whole,
            decode_number,
            encode_number,
            from_base52,
            is_base52_digit,
            looks_like_base52_compact,
            tilde_decode_whole,
            tilde_encode_whole,
            to_base52,
            trim_frac_decimal,
            whole_has_base52_letter,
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
        fn TEST_whole_has_base52_letter_DETECTS_LETTERS_IN_WHOLE_PART() {
            assert!(whole_has_base52_letter("B.23"));
            assert!(whole_has_base52_letter("Ds.3"));
            assert!(whole_has_base52_letter("-BA"));
            assert!(whole_has_base52_letter("F"));
            assert!(whole_has_base52_letter("B1"));
            assert!(!whole_has_base52_letter("200.3"));
            assert!(!whole_has_base52_letter("1.23"));
            assert!(!whole_has_base52_letter(""));
            assert!(!whole_has_base52_letter("-52"));
        }
    }
}

// ///////////////////////////// end of file //////////////////////////// //
