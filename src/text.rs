// src/text.rs : encode and decode quoted decimals inside a full string.

//! Encode and decode quoted decimal strings inside a complete JSON text.
//!
//! Public functions take the subject string first and flags last. Only the
//! interiors of `"` … `"` fields are considered; JSON structure and
//! non-decimal quoted values pass through unchanged. Backslash escapes are
//! honoured so that `\"` does not end a field. An unclosed quote is
//! [`EncodeError::UnfinishedQuote`] / [`DecodeError::UnfinishedQuote`].


use crate::{
    error::{
        DecodeError,
        EncodeError,
    },
    flags::Flags,
    number::{
        decode_number,
        encode_number,
    },
};

use base_traits::IsZero as _;

use std::borrow::Cow;


/* /////////////////////////////////////////////////////////////////////////
 * API functions
 */

/// Compacts quoted decimal interiors in `s` according to `flags`.
///
/// Empty flags are pass-through. Outside quotes, and quoted interiors that
/// are not decimals, are copied unchanged.
///
/// # Errors
///
/// * [`EncodeError::ConflictingWholeCodecs`] — both whole codecs set;
/// * [`EncodeError::UnfinishedQuote`] — `s` ends inside a quoted field;
pub fn encode_text<'a>(
    s : &'a str,
    flags : Flags,
) -> Result<Cow<'a, str>, EncodeError> {
    if flags.is_zero() {
        return Ok(Cow::Borrowed(s));
    }

    flags.validate_for_encode()?;

    rewrite_quoted_interiors(s, EncodeError::UnfinishedQuote, |interior| {
        encode_number(interior, flags)
    })
}

/// Expands or normalises quoted compact-decimal interiors in `s`.
///
/// Empty flags are pass-through. Decode flag mismatches and malformed
/// compact forms inside any quoted field fail the whole call.
///
/// # Errors
///
/// * [`DecodeError::FlagMismatch`] / [`DecodeError::MalformedCompactForm`]
///   — from [`decode_number`] on a field;
/// * [`DecodeError::UnfinishedQuote`] — `s` ends inside a quoted field;
pub fn decode_text<'a>(
    s : &'a str,
    flags : Flags,
) -> Result<Cow<'a, str>, DecodeError> {
    if flags.is_zero() {
        return Ok(Cow::Borrowed(s));
    }

    rewrite_quoted_interiors(s, DecodeError::UnfinishedQuote, |interior| {
        decode_number(interior, flags)
    })
}


/* /////////////////////////////////////////////////////////////////////////
 * helper functions
 */

/// Walks `s`, rewriting each closed quote interior via `map_interior`.
///
/// Honours `\\` and `\"` (and any one-byte escape after `\`). Returns
/// [`Cow::Borrowed`] when no interior changes. Yields `unfinished` when a
/// quote is still open at the end of `s`.
fn rewrite_quoted_interiors<'a, E, F>(
    s : &'a str,
    unfinished : E,
    mut map_interior : F,
) -> Result<Cow<'a, str>, E>
where
    F : FnMut(&str) -> Result<Cow<'_, str>, E>,
{
    let bytes = s.as_bytes();
    let mut out : Option<String> = None;
    let mut last = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] != b'"' {
            i += 1;
            continue;
        }

        let interior_start = i + 1;
        let mut j = interior_start;
        let mut escaped = false;

        while j < bytes.len() {
            let b = bytes[j];

            if escaped {
                escaped = false;
                j += 1;
                continue;
            }

            if b == b'\\' {
                escaped = true;
                j += 1;
                continue;
            }

            if b == b'"' {
                let interior = &s[interior_start..j];
                let mapped = map_interior(interior)?;

                if mapped.as_ref() != interior {
                    let buf = out.get_or_insert_with(|| String::with_capacity(s.len()));

                    buf.push_str(&s[last..interior_start]);
                    buf.push_str(mapped.as_ref());
                    last = j;
                }

                i = j + 1;
                break;
            }

            j += 1;
        }

        if j == bytes.len() {
            return Err(unfinished);
        }
    }

    match out {
        Some(mut buf) => {
            buf.push_str(&s[last..]);
            Ok(Cow::Owned(buf))
        },
        None => Ok(Cow::Borrowed(s)),
    }
}


#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    #![cfg_attr(debug_assertions, allow(unused_imports))]


    mod TEST_decode_text {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            decode_text,
            encode_text,
        };

        use crate::{
            error::DecodeError,
            flags::Flags,
        };

        use std::borrow::Cow;


        #[test]
        fn TEST_decode_text_AND_encode_text_WITH__EMPTY__Flags_ARE_PASS_THROUGH() {
            let s = r#"{"p":"1.2300","s":"btc"}"#;

            assert_eq!(Ok(Cow::Borrowed(s)), encode_text(s, Flags::EMPTY));
            assert_eq!(Ok(Cow::Borrowed(s)), decode_text(s, Flags::EMPTY));
        }

        #[test]
        fn TEST_decode_text_EXPANDS_QUOTED_COMPACT_DECIMALS() {
            // Letter-only JSON keys are themselves base-52 spellings; prefer
            // array forms (or non-letter keys) when exercising BASE52_WHOLE.
            assert_eq!(
                Ok(Cow::Owned(r#"["1000","1.23"]"#.to_string())),
                decode_text(r#"["1~3","B.23"]"#, Flags::TILDE_WHOLE | Flags::BASE52_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned(r#"{"p":"1000"}"#.to_string())),
                decode_text(r#"{"p":"1~3.0"}"#, Flags::TRIM_FRAC | Flags::TILDE_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned(r#"{"0":"1.23"}"#.to_string())),
                decode_text(r#"{"0":"B.23"}"#, Flags::BASE52_WHOLE),
            );
        }

        #[test]
        fn TEST_decode_text_LEAVES_NON_DECIMAL_QUOTES_UNCHANGED() {
            assert_eq!(
                Ok(Cow::Borrowed(r#"{"s":"btc","n":"pair"}"#)),
                decode_text(r#"{"s":"btc","n":"pair"}"#, Flags::TRIM_FRAC | Flags::TILDE_WHOLE),
            );
        }

        #[test]
        fn TEST_decode_text_PROPAGATES_FlagMismatch() {
            assert_eq!(
                Err(DecodeError::FlagMismatch),
                decode_text(r#"{"p":"1~3"}"#, Flags::TRIM_FRAC),
            );
            assert_eq!(
                Err(DecodeError::FlagMismatch),
                decode_text(r#"{"p":"B.23"}"#, Flags::TRIM_FRAC),
            );
        }

        #[test]
        fn TEST_decode_text_PROPAGATES_MalformedCompactForm() {
            assert_eq!(
                Err(DecodeError::MalformedCompactForm),
                decode_text(r#"{"p":"1~"}"#, Flags::TILDE_WHOLE),
            );
        }

        #[test]
        fn TEST_decode_text_REJECTS_UNFINISHED_QUOTE() {
            assert_eq!(
                Err(DecodeError::UnfinishedQuote),
                decode_text(r#"{"p":"1.23"#, Flags::TRIM_FRAC),
            );
        }
    }


    mod TEST_encode_text {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::{
            decode_text,
            encode_text,
        };

        use crate::{
            error::EncodeError,
            flags::Flags,
        };

        use std::borrow::Cow;


        #[test]
        fn TEST_encode_text_AND_decode_text_ROUND_TRIP_JSON_LINE() {
            let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;
            let input = r#"{"p":"1000.0000","q":"6.61530000","s":"btc"}"#;
            let encoded = encode_text(input, flags).unwrap();

            assert_eq!(r#"{"p":"1~3","q":"6.6153","s":"btc"}"#, encoded.as_ref());
            assert_eq!(
                Ok(Cow::Owned(r#"{"p":"1000","q":"6.6153","s":"btc"}"#.to_string())),
                decode_text(encoded.as_ref(), flags),
            );
        }

        #[test]
        fn TEST_encode_text_COMPACTS_QUOTED_DECIMALS_ONLY() {
            assert_eq!(
                Ok(Cow::Owned(r#"{"p":"1.23","s":"btc"}"#.to_string())),
                encode_text(r#"{"p":"1.2300","s":"btc"}"#, Flags::TRIM_FRAC),
            );
            assert_eq!(
                Ok(Cow::Owned(r#"{"p":"1~3.000"}"#.to_string())),
                encode_text(r#"{"p":"1000.000"}"#, Flags::TILDE_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned(r#"{"p":"B.23"}"#.to_string())),
                encode_text(r#"{"p":"1.23"}"#, Flags::BASE52_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned(r#"[ "1~3", "200.3" ]"#.to_string())),
                encode_text(r#"[ "1000.000", "200.3000" ]"#, Flags::TRIM_FRAC | Flags::TILDE_WHOLE),
            );
            assert_eq!(
                Ok(Cow::Owned(r#"[ "B", "Ds.3" ]"#.to_string())),
                encode_text(r#"[ "1.0", "200.3000" ]"#, Flags::TRIM_FRAC | Flags::BASE52_WHOLE),
            );
        }

        #[test]
        fn TEST_encode_text_HONOURS_ESCAPED_QUOTES() {
            assert_eq!(
                Ok(Cow::Owned(r#"{"n":"say \"hi\"","p":"1.23"}"#.to_string())),
                encode_text(r#"{"n":"say \"hi\"","p":"1.2300"}"#, Flags::TRIM_FRAC),
            );
            assert_eq!(
                Ok(Cow::Borrowed(r#"{"n":"a\\\"b"}"#)),
                encode_text(r#"{"n":"a\\\"b"}"#, Flags::TRIM_FRAC),
            );
        }

        #[test]
        fn TEST_encode_text_IS_IDEMPOTENT_ON_COMPACTED_LINE() {
            let flags = Flags::TRIM_FRAC | Flags::BASE52_WHOLE;
            let once = encode_text(r#"{"p":"200.3000"}"#, flags).unwrap();
            let twice = encode_text(once.as_ref(), flags).unwrap();

            assert_eq!(r#"{"p":"Ds.3"}"#, once.as_ref());
            assert_eq!(Cow::Borrowed(once.as_ref()), twice);
        }

        #[test]
        fn TEST_encode_text_LEAVES_TEXT_WITHOUT_CHANGES_Borrowed() {
            assert_eq!(
                Ok(Cow::Borrowed(r#"{"p":"1.23"}"#)),
                encode_text(r#"{"p":"1.23"}"#, Flags::TRIM_FRAC),
            );
            assert_eq!(
                Ok(Cow::Borrowed("no-quotes-here")),
                encode_text("no-quotes-here", Flags::TRIM_FRAC),
            );
        }

        #[test]
        fn TEST_encode_text_REJECTS_CONFLICTING_WHOLE_CODECS() {
            let flags = Flags::TILDE_WHOLE | Flags::BASE52_WHOLE;

            assert_eq!(
                Err(EncodeError::ConflictingWholeCodecs),
                encode_text(r#"{"p":"1.0"}"#, flags),
            );
        }

        #[test]
        fn TEST_encode_text_REJECTS_UNFINISHED_QUOTE() {
            assert_eq!(
                Err(EncodeError::UnfinishedQuote),
                encode_text(r#"{"p":"1.2300"#, Flags::TRIM_FRAC),
            );
        }
    }


    mod TEST_rewrite_quoted_interiors {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::rewrite_quoted_interiors;

        use crate::error::{
            DecodeError,
            EncodeError,
        };

        use std::borrow::Cow;


        #[test]
        fn TEST_rewrite_quoted_interiors_COPIES_UNCHANGED_WHEN_MAP_IS_IDENTITY() {
            let s = r#"{"a":"1","b":"2"}"#;

            assert_eq!(
                Ok(Cow::Borrowed(s)),
                rewrite_quoted_interiors(s, EncodeError::UnfinishedQuote, |interior| {
                    Ok(Cow::Borrowed(interior))
                }),
            );
        }

        #[test]
        fn TEST_rewrite_quoted_interiors_REJECTS_UNFINISHED_QUOTE() {
            assert_eq!(
                Err(EncodeError::UnfinishedQuote),
                rewrite_quoted_interiors(r#""open"#, EncodeError::UnfinishedQuote, |_| { Ok(Cow::Borrowed("")) }),
            );
        }
    }
}

// ///////////////////////////// end of file //////////////////////////// //
