// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT
//
// The decoder was written from RFC 7932, reading google/brotli's c/dec (MIT, Copyright (c) 2009, 2010, 2013-2016 by the
// Brotli Authors; the licence is LICENSE-BROTLI). The files that follow it closely say so. The changes from the copy
// this code was taken from are in CHANGES.md.

//! Brotli decompression (RFC 7932) of a whole stream held in memory, with a limit on the size of the output.
//!
//! ```
//! let packed = [0x8b, 0x02, 0x80, b'h', b'e', b'l', b'l', b'o', b'\n', 0x03];
//! let text = brotli_decoder::decompress(&packed, 1 << 20).unwrap();
//! assert_eq!(text, b"hello\n");
//!
//! // A stream that is cut short, or that unpacks to more than the limit, is an error.
//! assert!(brotli_decoder::decompress(&packed[..6], 1 << 20).unwrap_err().is_truncated());
//! assert!(brotli_decoder::decompress(&packed, 5).unwrap_err().exceeds_limit());
//! ```
//!
//! [`decompress`] returns an error for a stream that is not valid, and it stops with an error before the output would
//! pass `limit` bytes, so a small stream cannot unpack into an unbounded one. It is written not to panic or loop
//! without end on any input; the tests, the fuzzer and a comparison with Google's decoder on millions of damaged
//! streams (see the README) found no input where it does, and that is evidence, not a proof. The code has no `unsafe`
//! and no dependencies. It is built with [Rattle](https://github.com/anthropics/rattle) as well as with cargo: Rattle's
//! compiler proves memory safety for any input, and an index out of range or an overflow stops the program instead of
//! running on.
//!
//! The decoder was written from the RFC, and from google/brotli's decoder (`c/dec`, MIT) for the points where the RFC
//! leaves a choice to the decoder:
//! - window bits `0b0010001` are refused (large windows are not RFC 7932);
//! - the padding bits before an uncompressed or metadata block and after the last meta-block must be zero;
//! - a meta-block that overruns its length is refused;
//! - a block switch in a category of one block type is refused;
//! - bytes after the end of the stream are refused, as google/brotli's command line tool does (its one-shot
//!   `BrotliDecoderDecompress` takes them).
//!
//! For speed it takes from google/brotli's `c/dec` (`decode.c`, `huffman.c`, `prefix.h`, `context.h`): code tables with
//! a fixed root of 8 bits, built as `BrotliBuildHuffmanTable` does, from the list of symbols of nonzero length that is
//! kept while their lengths are read; one table for the insert-and-copy symbols (`kCmdLut`); one for the distance codes
//! of a meta-block (`CalculateDistanceLut`); the literal context as two lookups; a code of its own per block type when
//! every context of a block type uses the same code; copies that move more bytes than asked into spare room that is cut
//! off later (`memmove16`). From Fabian Giesen's "Reading bits in far too many ways" (parts 1 to 3) and libdeflate's
//! `decompress_template.h`: a bit reader that loads 8 bytes at once, without a branch on how many bits it holds, from
//! input padded with zero bytes so that the load needs no end test; the bytes it took from the padding are given back
//! at the end, and a stream that needed them is short.
//!
//! Why it should always end (an argument, not a proof): every loop either reads input or adds output, and the output
//! is checked against `limit` before each meta-block. A prefix code of one symbol reads no bits, so the one case to rule out is a command that reads
//! nothing and adds nothing: a dictionary word that its transform leaves empty. A distance code that reads no extra
//! bits is a direct one, at most 120, or one of the last four distances plus or minus 3; those were each at most the
//! largest distance when they were pushed (which never shrinks) or are the first four, at most 16. Its word index is
//! then below 120, so its transform is 0 to 3 (at least 2^5 words of each length), and none of those empties a word.
//! A stream that is cut short is reported after its meta-block; until then the bit reader gives zero bits and reads
//! no input, so there each command must add output: a copy adds 2 bytes or more, and a dictionary word checks for a
//! short stream first.

#![forbid(unsafe_code)]

// The README's Rust examples are run by `cargo test` as doctests of this item.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeIsATest;

mod bits;
mod blocks;
#[doc(hidden)]
pub mod check;
mod codes;
mod decoder;
mod dictionary;
mod error;
mod huffman;
mod metablock;
mod tables;
mod transform;

use std::fmt;

/// Why a stream was refused.
///
/// A stream is refused when it is not valid Brotli, when it is cut short, when bytes follow its end, or when it would
/// unpack to more than the limit. [`message`](Error::message) says which, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    message: String,
}

impl Error {
    /// The reason, in words. The text is for people: match on [`is_truncated`](Error::is_truncated) and
    /// [`exceeds_limit`](Error::exceeds_limit) rather than on it.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The stream ended before it was complete. It may be the start of a valid stream.
    pub fn is_truncated(&self) -> bool {
        self.message == error::SHORT
    }

    /// The stream would unpack to more than the `limit` that was given.
    pub fn exceeds_limit(&self) -> bool {
        self.message == error::TOO_BIG
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// Unpacks the Brotli stream `input`, which must end where `input` ends, into at most `limit` bytes.
///
/// `limit` is any number of bytes, `usize::MAX` too. The output is checked against it before each meta-block (which
/// adds at most 16 MiB), so the memory used and the time are in proportion to the input plus the output, and never
/// pass what `limit` allows. A stream that would give more than `limit` bytes is refused
/// ([`Error::exceeds_limit`]) and its output is not returned. A stream of `limit` bytes exactly is unpacked.
///
/// Bytes after the end of the stream are an error, and so is a stream that has no end in `input`.
pub fn decompress(input: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    decoder::decode(input, limit).map_err(|message| Error { message })
}
