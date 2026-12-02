// src/lib.rs : compact quoted decimals in JSON financial data (for Rust).

//! Compact quoted decimal strings in JSON financial data (for Rust).
//!
//! Financial prices and quantities are usually carried as fixed-precision
//! decimal *strings* so binary floating point never appears on the wire.
//! Those spellings preserve exact value, but they also pad weight that a
//! compact archive or stream does not need.
//!
//! This revision publishes no encode/decode API.


#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    #![cfg_attr(debug_assertions, allow(unused_imports))]


    #[test]
    fn TEST_CRATE_BOILERPLATE_BUILDS() {
        assert_eq!("jsonsmol", env!("CARGO_PKG_NAME"));
        assert_eq!("0.0.0", env!("CARGO_PKG_VERSION"));
    }
}

// ///////////////////////////// end of file //////////////////////////// //
