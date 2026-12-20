// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The dictionary, the transforms and the tables that a script made: each against the RFC's own definition.

use brotli_decoder::check;

/// CRC-32 (IEEE 802.3, the one of zlib and gzip), bit by bit.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

#[test]
fn the_dictionary_is_rfc_7932_appendix_a() {
    let dictionary = check::dictionary();
    assert_eq!(dictionary.len(), 122_784);
    // The checksum of the 122,784 bytes of the RFC's Appendix A, in hexadecimal there. Google's decoder has the same
    // bytes (c/common/dictionary.bin); tools/compare_tables_with_google.py compares them byte by byte.
    assert_eq!(crc32(&dictionary), 0x5136_cb04);
}

#[test]
fn the_words_of_each_length_are_where_the_sizes_say() {
    let bits = check::dictionary_size_bits();
    let offsets = check::dictionary_offsets();
    // Words of 4 to 24 bytes, 2^bits of each length, one length after the other.
    let mut at = 0u32;
    for len in 0..25usize {
        assert_eq!(offsets[len], at, "the offset of the words of {len} bytes");
        if len >= 4 {
            at += (len as u32) << bits[len];
        }
    }
    assert_eq!(at as usize, check::dictionary().len());
    // RFC 7932 Appendix A: the number of words of each length.
    let counts: Vec<u32> = (4..25).map(|l| 1u32 << bits[l]).collect();
    assert_eq!(counts, [1024, 1024, 2048, 2048, 1024, 1024, 1024, 1024, 1024, 512, 512, 256, 128, 128, 256, 128, 128, 64, 64, 32, 32]);
}

#[test]
fn the_command_table_is_the_cells_of_rfc_7932_section_5() {
    for symbol in 0..704 {
        assert_eq!(check::command_entry(symbol), check::command_entry_from_rfc(symbol), "symbol {symbol}");
    }
}

#[test]
fn the_literal_context_tables_are_the_functions_of_rfc_7932_section_7_1() {
    for mode in 0..4 {
        for p1 in 0..=255u8 {
            for p2 in 0..=255u8 {
                assert_eq!(check::literal_context(mode, p1, p2), check::literal_context_from_rfc(mode, p1, p2), "mode {mode}, {p1} {p2}");
            }
        }
    }
}

#[test]
fn the_transforms() {
    assert_eq!(check::TRANSFORMS_COUNT, 121);
    let word = b"time";
    let expect: [(usize, &[u8]); 24] = [
        (0, b"time"),
        (1, b"time "),
        (2, b" time "),
        (3, b"ime"),
        (4, b"Time "),
        (5, b"time the "),
        (6, b" time"),
        (7, b"s time "),
        (8, b"time of "),
        (9, b"Time"),
        (10, b"time and "),
        (11, b"me"),
        (12, b"tim"),
        (13, b", time "),
        (14, b"time, "),
        (15, b" Time "),
        (16, b"time in "),
        (17, b"time to "),
        (18, b"e time "),
        (19, b"time\""),
        (20, b"time."),
        (21, b"time\">"),
        (22, b"time\n"),
        (23, b"t"),
    ];
    for (t, out) in expect {
        assert_eq!(check::transform_word(word, t), out, "transform {t}");
    }
    // OmitFirst of a word shorter than the cut gives nothing, and FermentFirst changes the bytes of a two- and a
    // three-byte UTF-8 letter as RFC 7932 section 8 says. The results of this test are Google's (BrotliTransformDictionaryWord).
    assert_eq!(check::transform_word(b"ab", 11), b"");
    assert_eq!(check::transform_word(b"\xc3\xa9t\xc3\xa9", 9), b"\xc3\x89t\xc3\xa9");
    assert_eq!(check::transform_word(b"\xe2\x82\xactoo", 9), b"\xe2\x82\xa9too");
}
