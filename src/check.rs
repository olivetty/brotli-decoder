// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! What the tests and `tools/` need to look at inside the decoder: the dictionary, the transforms, and the tables that
//! a script made from the RFC, each next to the RFC's own definition of it. Not part of the API: it may change.

use crate::dictionary::{DICTIONARY_LONG, DICTIONARY_SHORT, DOFFSET, NDBITS};
use crate::tables::{BY_P1, BY_P2, CMD_LUT, COPY_BASE, COPY_CELL, COPY_EXTRA, INS_BASE, INS_CELL, INS_EXTRA};
use crate::transform::transform;

/// The static dictionary, 122,784 bytes: the words of each length from 4 to 24, one length after the other.
pub fn dictionary() -> Vec<u8> {
    let mut all = DICTIONARY_SHORT.to_vec();
    all.extend_from_slice(DICTIONARY_LONG);
    all
}

/// For each word length 0 to 24, log2 of the number of words of that length (RFC 7932 Appendix A, NDBITS).
pub fn dictionary_size_bits() -> [u8; 25] {
    NDBITS
}

/// For each word length 0 to 24, where its words start in `dictionary()`.
pub fn dictionary_offsets() -> [u32; 25] {
    DOFFSET
}

/// The number of transforms: 121 (RFC 7932 Appendix B).
pub const TRANSFORMS_COUNT: usize = 121;

/// Transform number `t` (below 121) of `word` (4 to 24 bytes), as the decoder makes it.
pub fn transform_word(word: &[u8], t: usize) -> Vec<u8> {
    assert!(t < TRANSFORMS_COUNT && word.len() <= 24, "a word of at most 24 bytes and a transform below 121");
    let mut buf = [0u8; 48];
    let n = transform(word, t, &mut buf);
    buf[..n].to_vec()
}

/// The entry of the command table for insert-and-copy symbol `symbol` (below 704), as the decoder holds it.
pub fn command_entry(symbol: usize) -> u64 {
    assert!(symbol < 704, "a command symbol is below 704");
    CMD_LUT[symbol]
}

/// The same entry, made again from the cells and the length codes of RFC 7932 section 5. Bits 0 to 23: the insert
/// length base; 24 to 35: the copy length base; 40 to 44 and 48 to 52: the extra bits of each; 56: the command takes
/// the last distance again (symbols 0 to 127); 57 and 58: the distance context, which the copy length code decides
/// (RFC 7932 section 4: copy length 2, 3, 4, or 5 and more).
pub fn command_entry_from_rfc(symbol: usize) -> u64 {
    assert!(symbol < 704, "a command symbol is below 704");
    let cell = symbol >> 6;
    let insert = INS_CELL[cell] as usize + ((symbol >> 3) & 7);
    let copy = COPY_CELL[cell] as usize + (symbol & 7);
    let mut v = INS_BASE[insert] as u64;
    v |= (COPY_BASE[copy] as u64) << 24;
    v |= (INS_EXTRA[insert] as u64) << 40;
    v |= (COPY_EXTRA[copy] as u64) << 48;
    if cell < 2 {
        v |= 1 << 56;
    }
    let context = if copy < 3 { copy } else { 3 };
    v | (context as u64) << 57
}

/// The context (0 to 63) of a literal after bytes `p1` (the last) and `p2` (the one before), in `mode` (0 LSB6,
/// 1 MSB6, 2 UTF8, 3 Signed), as the decoder looks it up: two tables, ORed.
pub fn literal_context(mode: usize, p1: u8, p2: u8) -> u8 {
    assert!(mode < 4, "a context mode is 0 to 3");
    (BY_P1[mode][p1 as usize] | BY_P2[mode][p2 as usize]) & 63
}

/// The same context, from RFC 7932 section 7.1: the function of each mode, with Lut0, Lut1 and Lut2.
pub fn literal_context_from_rfc(mode: usize, p1: u8, p2: u8) -> u8 {
    let (a, b) = (p1 as usize, p2 as usize);
    match mode {
        0 => p1 & 0x3f,
        1 => p1 >> 2,
        2 => LUT0[a] | LUT1[b],
        3 => (LUT2[a] << 3) | LUT2[b],
        _ => panic!("a context mode is 0 to 3"),
    }
}

/// RFC 7932 section 7.1, Lut0.
pub(crate) static LUT0: [u8; 256] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 4, 0, 0, 4, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    8, 12, 16, 12, 12, 20, 12, 16, 24, 28, 12, 12, 32, 12, 36, 12,
    44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 32, 32, 24, 40, 28, 12,
    12, 48, 52, 52, 52, 48, 52, 52, 52, 48, 52, 52, 52, 52, 52, 48,
    52, 52, 52, 52, 52, 48, 52, 52, 52, 52, 52, 24, 12, 28, 12, 12,
    12, 56, 60, 60, 60, 56, 60, 60, 60, 56, 60, 60, 60, 60, 60, 56,
    60, 60, 60, 60, 60, 56, 60, 60, 60, 60, 60, 24, 12, 28, 12, 0,
    0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1,
    0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1,
    0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1,
    0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1,
    2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3,
    2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3,
    2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3,
    2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3,
];

/// RFC 7932 section 7.1, Lut1.
pub(crate) static LUT1: [u8; 256] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1,
    1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1,
    1, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 1, 1, 1, 1, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
];

/// RFC 7932 section 7.1, Lut2.
pub(crate) static LUT2: [u8; 256] = [
    0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
    5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
    5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
    6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 7,
];
