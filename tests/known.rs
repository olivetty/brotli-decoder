// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Streams whose output is known: made by Google's encoder (`tests/data`), or written by hand bit by bit.

use brotli_decoder::decompress;
use std::path::PathBuf;

const BIG: usize = 1 << 30;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("data")
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

/// Every stream of tests/data whose sample is there too: `SAMPLE@TAG.br` gives `SAMPLE`.
fn made_streams() -> Vec<(String, Vec<u8>, Vec<u8>)> {
    let mut found = Vec::new();
    let mut names: Vec<_> = std::fs::read_dir(data_dir()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    for name in names {
        let Some(sample) = name.strip_suffix(".br").and_then(|n| n.split('@').next()).filter(|_| name.ends_with(".br")) else { continue };
        let Ok(raw) = std::fs::read(data_dir().join(sample)) else { continue };
        found.push((name.clone(), std::fs::read(data_dir().join(&name)).unwrap(), raw));
    }
    found
}

#[test]
fn streams_made_by_googles_encoder_give_their_samples() {
    let streams = made_streams();
    // 4 samples at 11 settings, and the 2 made in pieces.
    assert_eq!(streams.len(), 46, "the files of tests/data");
    for (name, packed, raw) in &streams {
        let out = decompress(packed, BIG).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(out == *raw, "{name}: the output differs from the sample");
        // The limit is the size of the output exactly: that works, one less does not.
        assert_eq!(decompress(packed, raw.len()).unwrap().len(), raw.len(), "{name}");
        assert!(decompress(packed, raw.len() - 1).unwrap_err().exceeds_limit(), "{name}");
    }
}

#[test]
fn the_smallest_streams() {
    // WBITS 16, then ISLAST and ISLASTEMPTY. The encoder gives 0x3b for an empty input (WBITS 22).
    assert_eq!(decompress(&[0x06], 0).unwrap(), b"");
    assert_eq!(decompress(&[0x3b], 0).unwrap(), b"");
    // Every window size, 10 to 24.
    for (stream, _) in [("8101", 17), ("33", 18), ("a101", 10), ("3f", 24)] {
        assert_eq!(decompress(&hex(stream), 0).unwrap(), b"", "{stream}");
    }
}

#[test]
fn an_uncompressed_meta_block_and_the_encoder_s_hello() {
    // The encoder keeps "hello\n" as an uncompressed meta-block, then the last, empty one.
    assert_eq!(decompress(&hex("8b028068656c6c6f0a03"), 6).unwrap(), b"hello\n");
    assert_eq!(decompress(&hex("400010616263646503"), 5).unwrap(), b"abcde");
    // Two uncompressed meta-blocks, 3 bytes and 5.
    assert_eq!(decompress(&hex("200010616263200008646566676803"), 8).unwrap(), b"abcdefgh");
}

#[test]
fn metadata_blocks_are_skipped() {
    assert_eq!(decompress(&hex("0c03"), 0).unwrap(), b"");
    // A metadata block of 3 bytes (aa bb cc), which are not output.
    assert_eq!(decompress(&hex("2c01aabbcc03"), 0).unwrap(), b"");
}

/// Streams that Google's decoder refuses too (checked with its Python module when they were written), each with
/// what this decoder says.
#[test]
fn refused_streams() {
    let cases: [(&str, &str, &str); 12] = [
        ("an empty input", "", "cut short"),
        ("a window size of 0b0010001, which is not RFC 7932's", "9101", "window size"),
        ("a metadata block with its reserved bit set", "1c03", "header"),
        ("a metadata block whose length does not have its shortest form", "cc0200000000000000", "header"),
        ("a metadata block with padding bits that are not zero", "8c03", "padding"),
        ("an uncompressed meta-block with padding bits that are not zero", "20003061626303", "padding"),
        ("an uncompressed meta-block that is cut short", "900010616263", "cut short"),
        ("a meta-block length with an unused nibble", "14000001787878", "header"),
        ("a byte after the end of the stream", "8b028068656c6c6f0a0300", "after the end"),
        ("padding bits that are not zero after the last meta-block", "8b028068656c6c6f0a0b", "padding"),
        ("a stream with its last byte missing", "8b028068656c6c6f0a", "cut short"),
        ("a stream with nothing but the window size", "01", "cut short"),
    ];
    for (what, stream, message) in cases {
        let err = decompress(&hex(stream), BIG).expect_err(what);
        assert!(err.message().contains(message), "{what}: the message was {:?}", err.message());
        assert_eq!(err.is_truncated(), message == "cut short", "{what}");
        assert!(!err.exceeds_limit(), "{what}");
    }
}

#[test]
fn the_limit() {
    // 64 MiB of zero bytes, packed into 54 bytes: a small stream that unpacks into a large output.
    let bomb = std::fs::read(data_dir().join("zeros-64MiB@q11-w24.br")).unwrap();
    assert!(bomb.len() < 100);
    let out = decompress(&bomb, 1 << 26).unwrap();
    assert_eq!(out.len(), 1 << 26);
    assert!(out.iter().all(|&b| b == 0));
    assert!(decompress(&bomb, usize::MAX).unwrap().len() == 1 << 26);
    for limit in [(1 << 26) - 1, 1 << 20, 1, 0] {
        let err = decompress(&bomb, limit).unwrap_err();
        assert!(err.exceeds_limit(), "limit {limit}: {err}");
        assert!(!err.is_truncated());
    }
    // An empty output fits in a limit of 0; a byte does not.
    assert_eq!(decompress(&[0x3b], 0).unwrap(), b"");
    assert!(decompress(&hex("8b028068656c6c6f0a03"), 5).unwrap_err().exceeds_limit());
    // The limit is checked before the data of an uncompressed meta-block is read: this one says 65,536 bytes and has
    // none, and the answer is the limit's, not "cut short".
    let says_more = hex("f0ff1f");
    assert!(decompress(&says_more, 100).unwrap_err().exceeds_limit());
    assert!(decompress(&says_more, 65_536).unwrap_err().is_truncated());
}
