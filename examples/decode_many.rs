// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The decoder behind `tools/compare_with_google.py`: it unpacks many inputs in one process.
//!
//! `decode_many LIMIT` reads requests from standard input until it ends. A request is a length as 4 bytes (little
//! endian) and then that many bytes of input. The reply to each is a status byte, a length as 4 bytes, and that many
//! bytes: status 0 is a stream that was unpacked (the bytes are its output), 1 a stream that was refused (the bytes
//! are the message), 2 a stream that would unpack to more than `LIMIT` bytes (the bytes are the message).
//! The reply is written and flushed before the next request is read.

use std::io::{Read, Write};

fn main() {
    let limit: usize = match std::env::args().nth(1).and_then(|v| v.parse().ok()) {
        Some(n) => n,
        None => {
            eprintln!("usage: decode_many LIMIT < requests > replies");
            std::process::exit(2);
        }
    };
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut data = Vec::new();
    loop {
        let mut len = [0u8; 4];
        if input.read_exact(&mut len).is_err() {
            return;
        }
        data.clear();
        data.resize(u32::from_le_bytes(len) as usize, 0);
        input.read_exact(&mut data).expect("a request cut short");
        let (status, bytes) = match brotli_decoder::decompress(&data, limit) {
            Ok(out) => (0u8, out),
            Err(e) if e.exceeds_limit() => (2, e.message().as_bytes().to_vec()),
            Err(e) => (1, e.message().as_bytes().to_vec()),
        };
        output.write_all(&[status]).unwrap();
        output.write_all(&(bytes.len() as u32).to_le_bytes()).unwrap();
        output.write_all(&bytes).unwrap();
        output.flush().unwrap();
    }
}
