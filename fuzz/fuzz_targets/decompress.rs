// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

#![no_main]
use libfuzzer_sys::fuzz_target;

// Any bytes are an input: `decompress` must answer, and the answer must obey its rules. A stream that unpacks must
// unpack the same under a limit of exactly its size, and must be refused under a limit of one byte less.
fuzz_target!(|data: &[u8]| {
    if let Ok(out) = brotli_decoder::decompress(data, 1 << 24) {
        assert!(out.len() <= 1 << 24);
        assert!(brotli_decoder::decompress(data, out.len()).as_ref() == Ok(&out));
        if !out.is_empty() {
            assert!(brotli_decoder::decompress(data, out.len() - 1).unwrap_err().exceeds_limit());
        }
    }
});
