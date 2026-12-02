// examples/encode_text.rs : compact quoted decimals in a JSON line.

//! Run with `cargo run -p jsonsmol --example encode_text`.
//!
//! Optional CLI argument: the JSON / text line to encode (default
//! `{"p":"1000.0000","q":"6.61530000","s":"btc"}`).


use jsonsmol::{
    decode_text,
    encode_text,
    Flags,
};

use std::env;


fn main() {
    let arg = env::args().nth(1);
    let input = arg
        .as_deref()
        .unwrap_or(r#"{"p":"1000.0000","q":"6.61530000","s":"btc"}"#);
    let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;
    let encoded = encode_text(input, flags).expect("encode");

    println!("input:   {input}");
    println!("encoded: {encoded}");
    println!(
        "decoded: {}",
        decode_text(encoded.as_ref(), flags).expect("decode"),
    );
}

// ///////////////////////////// end of file //////////////////////////// //
