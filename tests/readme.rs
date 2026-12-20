// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The example at the top of README.md, as it is written there.

use brotli_decoder::decompress;

#[test]
fn readme_example() {
    // "hello, hello, hello, hello\n" packed by Google's encoder at quality 5.
    let packed = [
        0x1b, 0x1a, 0x00, 0x00, 0x24, 0x15, 0x40, 0x58, 0x72, 0x10, 0x45, 0xa6, 0xa9, 0xc4, 0x73, 0xfa, 0x4e, 0x00,
    ];
    let text = decompress(&packed, 1 << 20).unwrap();
    assert_eq!(text, b"hello, hello, hello, hello\n");

    // A stream that is cut short is an error, and so is one that would unpack to more than the limit.
    assert!(decompress(&packed[..10], 1 << 20).unwrap_err().is_truncated());
    assert!(decompress(&packed, 20).unwrap_err().exceeds_limit());
}
