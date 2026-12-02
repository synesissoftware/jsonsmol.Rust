// src/flags.rs : selectable compression flags.

//! Runtime compression flags.
//!
//! Empty flags mean pass-through: encode and decode leave input unchanged.
//! `TILDE_WHOLE` and `BASE52_WHOLE` are mutually exclusive on encode; call
//! [`Flags::validate_for_encode`] before compacting.


use crate::error::EncodeError;

use base_traits::{
    IsDefault,
    IsEmpty,
    IsZero,
    Zero,
};

use std::{
    fmt as std_fmt,
    ops as std_ops,
};


/* /////////////////////////////////////////////////////////////////////////
 * types
 */

/// Selectable compression flags for encode and decode.
///
/// Combine flags with `|`. An empty value is pass-through.
#[derive(Clone, Copy)]
#[derive(Debug)]
#[derive(Default)]
#[derive(Eq, PartialEq)]
#[derive(Hash)]
pub struct Flags(u64);

// Constants

impl Flags {
    /// Rewrite the whole part in base 52 (`A` = 0 … `z` = 51).
    pub const BASE52_WHOLE : Self = Self(1 << 2);
    /// No compression; encode and decode are identity.
    pub const EMPTY : Self = Self(0);
    /// Rewrite runs of three or more trailing whole-part zeros as `~N`.
    pub const TILDE_WHOLE : Self = Self(1 << 1);
    /// Drop trailing fractional `0` digits (and a bare trailing `.`).
    pub const TRIM_FRAC : Self = Self(1 << 0);
}

// API (class) methods

impl Flags {
    /// Returns an empty flag set (pass-through).
    pub const fn empty() -> Self {
        Self::EMPTY
    }
}

// Nonmutating methods

impl Flags {
    /// Returns `true` when every bit in `other` is set in `self`.
    pub const fn contains(
        self,
        other : Self,
    ) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` when `self` and `other` share any bit.
    pub const fn intersects(
        self,
        other : Self,
    ) -> bool {
        (self.0 & other.0) != 0
    }

    /// Returns `true` when every defined flag bit is set.
    ///
    /// Defined bits are [`TRIM_FRAC`](Self::TRIM_FRAC),
    /// [`TILDE_WHOLE`](Self::TILDE_WHOLE), and
    /// [`BASE52_WHOLE`](Self::BASE52_WHOLE). This can be `true` for a set
    /// that [`validate_for_encode`](Self::validate_for_encode) rejects.
    pub const fn is_all(self) -> bool {
        let defined = Self::TRIM_FRAC.union(Self::TILDE_WHOLE).union(Self::BASE52_WHOLE);

        self.contains(defined)
    }

    /// Returns `true` when no flag bits are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns the bitwise union of `self` and `other`.
    pub const fn union(
        self,
        other : Self,
    ) -> Self {
        Self(self.0 | other.0)
    }

    /// Checks that this set is legal for encode.
    ///
    /// # Errors
    ///
    /// Returns [`EncodeError::ConflictingWholeCodecs`] when both
    /// [`TILDE_WHOLE`](Self::TILDE_WHOLE) and
    /// [`BASE52_WHOLE`](Self::BASE52_WHOLE) are set.
    pub const fn validate_for_encode(self) -> Result<(), EncodeError> {
        if self.contains(Self::TILDE_WHOLE) && self.contains(Self::BASE52_WHOLE) {
            Err(EncodeError::ConflictingWholeCodecs)
        } else {
            Ok(())
        }
    }
}

// Trait implementations

impl std_ops::BitOr for Flags {
    type Output = Self;

    fn bitor(
        self,
        rhs : Self,
    ) -> Self::Output {
        self.union(rhs)
    }
}

impl std_ops::BitOrAssign for Flags {
    fn bitor_assign(
        &mut self,
        rhs : Self,
    ) {
        *self = self.union(rhs);
    }
}

impl std_fmt::Display for Flags {
    fn fmt(
        &self,
        f : &mut std_fmt::Formatter<'_>,
    ) -> std_fmt::Result {
        if self.is_empty() {
            return f.write_str("EMPTY");
        }

        let mut first = true;
        for (bit, name) in [
            (Self::TRIM_FRAC, "TRIM_FRAC"),
            (Self::TILDE_WHOLE, "TILDE_WHOLE"),
            (Self::BASE52_WHOLE, "BASE52_WHOLE"),
        ] {
            if self.contains(bit) {
                if !first {
                    f.write_str("|")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }

        Ok(())
    }
}

impl IsDefault for Flags {
    fn is_default(&self) -> bool {
        self.is_empty()
    }
}

impl IsEmpty for Flags {
    fn is_empty(&self) -> bool {
        Flags::is_empty(*self)
    }
}

impl IsZero for Flags {
    fn is_zero(&self) -> bool {
        self.is_empty()
    }
}

impl Zero for Flags {
    fn zero() -> Self {
        Self::EMPTY
    }
}


#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    #![cfg_attr(debug_assertions, allow(unused_imports))]


    mod TEST_Flags {
        #![allow(non_snake_case)]
        #![cfg_attr(debug_assertions, allow(unused_imports))]

        use super::super::Flags;

        use crate::error::EncodeError;

        use base_traits::{
            IsDefault as _,
            IsEmpty,
            IsZero as _,
            Zero as _,
        };


        #[test]
        fn TEST_Flags_BitOr_AND_contains() {
            let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;

            assert!(flags.contains(Flags::TRIM_FRAC));
            assert!(flags.contains(Flags::TILDE_WHOLE));
            assert!(!flags.contains(Flags::BASE52_WHOLE));
            assert!(flags.contains(Flags::TRIM_FRAC | Flags::TILDE_WHOLE));
            assert!(!flags.is_zero());
        }

        #[test]
        fn TEST_Flags_Display_FORMATS_BITS() {
            assert_eq!("EMPTY", Flags::EMPTY.to_string());
            assert_eq!("TRIM_FRAC", Flags::TRIM_FRAC.to_string());
            assert_eq!(
                "TRIM_FRAC|TILDE_WHOLE",
                (Flags::TRIM_FRAC | Flags::TILDE_WHOLE).to_string(),
            );
            assert_eq!(
                "TRIM_FRAC|BASE52_WHOLE",
                (Flags::TRIM_FRAC | Flags::BASE52_WHOLE).to_string(),
            );
        }

        #[test]
        fn TEST_Flags_IsDefault() {
            assert!(Flags::EMPTY.is_default());
            assert!(Flags::default().is_default());
            assert!(!Flags::TRIM_FRAC.is_default());
        }

        #[test]
        fn TEST_Flags_IsEmpty() {
            assert!(IsEmpty::is_empty(&Flags::EMPTY));
            assert!(IsEmpty::is_empty(&Flags::empty()));
            assert!(!IsEmpty::is_empty(&Flags::TRIM_FRAC));
        }

        #[test]
        fn TEST_Flags_is_all() {
            let all = Flags::TRIM_FRAC | Flags::TILDE_WHOLE | Flags::BASE52_WHOLE;

            assert!(all.is_all());
            assert!(!Flags::EMPTY.is_all());
            assert!(!(Flags::TRIM_FRAC | Flags::TILDE_WHOLE).is_all());
        }

        #[test]
        fn TEST_Flags_is_empty() {
            assert!(Flags::EMPTY.is_empty());
            assert!(Flags::empty().is_empty());
            assert!(!Flags::TRIM_FRAC.is_empty());
        }

        #[test]
        fn TEST_Flags_IsZero_AND_Zero() {
            assert_eq!(Flags::EMPTY, Flags::zero());
            assert!(Flags::zero().is_zero());
            assert!(!Flags::TRIM_FRAC.is_zero());
        }

        #[test]
        fn TEST_Flags__EMPTY__AND_empty_ARE_PASS_THROUGH() {
            assert!(Flags::EMPTY.is_zero());
            assert!(Flags::empty().is_zero());
            assert_eq!(Flags::EMPTY, Flags::default());
            assert_eq!(Ok(()), Flags::EMPTY.validate_for_encode());
        }

        #[test]
        fn TEST_Flags_validate_for_encode_ACCEPTS_SINGLE_WHOLE_CODEC() {
            assert_eq!(Ok(()), Flags::TILDE_WHOLE.validate_for_encode());
            assert_eq!(Ok(()), Flags::BASE52_WHOLE.validate_for_encode());
            assert_eq!(Ok(()), (Flags::TRIM_FRAC | Flags::TILDE_WHOLE).validate_for_encode(),);
            assert_eq!(Ok(()), (Flags::TRIM_FRAC | Flags::BASE52_WHOLE).validate_for_encode(),);
        }

        #[test]
        fn TEST_Flags_validate_for_encode_REJECTS_BOTH_WHOLE_CODECS() {
            let flags = Flags::TILDE_WHOLE | Flags::BASE52_WHOLE;

            assert_eq!(Err(EncodeError::ConflictingWholeCodecs), flags.validate_for_encode(),);
            assert_eq!(
                Err(EncodeError::ConflictingWholeCodecs),
                (Flags::TRIM_FRAC | flags).validate_for_encode(),
            );
        }
    }
}

// ///////////////////////////// end of file //////////////////////////// //
