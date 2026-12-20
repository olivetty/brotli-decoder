// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Writes the dictionary and every transform of every word of it, for `tools/compare_tables_with_google.py`:
//! 25 bytes (log2 of the number of words of each length, 0 to 24), 25 offsets of 4 bytes (little endian), the 122,784
//! bytes of the dictionary, and then, for each word in the order of the dictionary and each of the 121 transforms, one
//! byte of length and the transformed word.

use brotli_decoder::check;
use std::io::Write;

fn main() {
    let bits = check::dictionary_size_bits();
    let offsets = check::dictionary_offsets();
    let dictionary = check::dictionary();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    out.write_all(&bits).unwrap();
    for o in offsets {
        out.write_all(&o.to_le_bytes()).unwrap();
    }
    out.write_all(&dictionary).unwrap();
    for len in 4..=24usize {
        for word in 0..1usize << bits[len] {
            let at = offsets[len] as usize + word * len;
            for t in 0..check::TRANSFORMS_COUNT {
                let made = check::transform_word(&dictionary[at..at + len], t);
                out.write_all(&[made.len() as u8]).unwrap();
                out.write_all(&made).unwrap();
            }
        }
    }
    out.flush().unwrap();
}
