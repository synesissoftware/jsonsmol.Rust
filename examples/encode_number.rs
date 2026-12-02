// examples/encode_number.rs : compact and restore one decimal string.

//! Run with `cargo run -p jsonsmol --example encode_number`.
//!
//! Optional CLI argument: the decimal string to encode (default
//! `"1000.0000"`).


use jsonsmol::{
    decode_number,
    encode_number,
    Flags,
};

use std::env;


fn main() {
    let arg = env::args().nth(1);
    let input = arg.as_deref().unwrap_or("1000.0000");
    let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;
    let encoded = encode_number(input, flags).expect("encode");

    println!("input:   {input}");
    println!("encoded: {encoded}");
    println!(
        "decoded: {}",
        decode_number(encoded.as_ref(), flags).expect("decode"),
    );
}

// ///////////////////////////// end of file //////////////////////////// //
