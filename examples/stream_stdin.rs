// examples/stream_stdin.rs : encode JSONL from stdin to stdout.

//! Run with `cargo run -p jsonsmol --example stream_stdin`.
//!
//! Each input line is pushed through a `jsonsmol::Encoder` and written to
//! standard output. Default flags are `TRIM_FRAC | TILDE_WHOLE`.


use jsonsmol::{
    Encoder,
    Flags,
};

use std::io::{
    self,
    BufRead,
    Write,
};


fn main() -> Result<(), Box<dyn std::error::Error>> {
    let flags = Flags::TRIM_FRAC | Flags::TILDE_WHOLE;
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();

    for line in stdin.lock().lines() {
        let line = line?;
        let mut encoder = Encoder::new(flags)?;

        encoder.push(&line, &mut stdout)?;
        encoder.finish(&mut stdout)?;
        writeln!(stdout)?;
    }

    Ok(())
}

// ///////////////////////////// end of file //////////////////////////// //
