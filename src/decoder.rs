// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The stream: its header, its meta-blocks, and where the decoder's state lives.

use crate::bits::{Bits, PAD};
use crate::error::*;

/// Unpacks the brotli stream `input`, which must end where `input` ends, into at most `limit` bytes.
pub(crate) fn decode(input: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    // The input with PAD zero bytes after it, so that the hot loop can load 8 bytes at a time without a test of
    // how many are left (see `Bits::refill`).
    let mut padded = Vec::with_capacity(input.len() + PAD);
    padded.extend_from_slice(input);
    padded.resize(input.len() + PAD, 0);
    let mut d = Decoder {
        br: Bits { data: &padded, real: input.len(), pos: 0, val: 0, have: 0, short: false },
        tab: Vec::new(),
        lens: Vec::new(),
        codes: Vec::new(),
        syms: Vec::new(),
        dist: [4, 11, 15, 16],
    };
    let mut out = Vec::new();
    d.stream(&mut out, limit)?;
    Ok(out)
}

/// Bytes written past a meta-block's end by copies of 32 bytes at a time, and cut off.
pub(crate) const SPARE: usize = 32;

pub(crate) struct Decoder<'a> {
    pub(crate) br: Bits<'a>,
    /// The decoding tables of the current meta-block's prefix codes.
    pub(crate) tab: Vec<u32>,
    pub(crate) lens: Vec<u8>,
    pub(crate) codes: Vec<u16>,
    /// The symbols of nonzero length of the code being read, in order, with their lengths in `lens`.
    pub(crate) syms: Vec<u16>,
    /// The last four distances, the last first (RFC 7932 section 4).
    pub(crate) dist: [usize; 4],
}

impl<'a> Decoder<'a> {
    fn stream(&mut self, out: &mut Vec<u8>, limit: usize) -> Result<(), String> {
        let wbits = self.window_bits()?;
        let window = (1usize << wbits) - 16;
        loop {
            let last = self.br.take(1)? == 1;
            if last && self.br.take(1)? == 1 {
                break;
            }
            let nibbles = self.br.take(2)?;
            if nibbles == 3 {
                // Metadata, which is skipped.
                if self.br.take(1)? != 0 {
                    return Err(String::from(HEADER));
                }
                let nbytes = self.br.take(2)?;
                let mut skip = 0usize;
                let mut i = 0;
                while i < nbytes {
                    let b = self.br.take(8)?;
                    if i + 1 == nbytes && nbytes > 1 && b == 0 {
                        return Err(String::from(HEADER));
                    }
                    skip |= (b as usize) << (8 * i);
                    i += 1;
                }
                if nbytes > 0 {
                    skip += 1;
                }
                self.br.align()?;
                self.br.bytes(skip, out, false)?;
            } else {
                let nibbles = nibbles + 4;
                let mut mlen = 0usize;
                let mut i = 0;
                while i < nibbles {
                    let v = self.br.take(4)?;
                    if i + 1 == nibbles && nibbles > 4 && v == 0 {
                        return Err(String::from(HEADER));
                    }
                    mlen |= (v as usize) << (4 * i);
                    i += 1;
                }
                mlen += 1;
                let uncompressed = if last { false } else { self.br.take(1)? == 1 };
                if mlen > limit - out.len() {
                    return Err(String::from(TOO_BIG));
                }
                if uncompressed {
                    self.br.align()?;
                    self.br.bytes(mlen, out, true)?;
                } else {
                    out.reserve(mlen + SPARE);
                    self.compressed(mlen, window, out)?;
                }
            }
            if last {
                break;
            }
        }
        self.br.align()?;
        if !self.br.at_end() {
            return Err(String::from(TRAILING));
        }
        Ok(())
    }

    /// WBITS (RFC 7932 section 9.1).
    fn window_bits(&mut self) -> Result<u32, String> {
        if self.br.take(1)? == 0 {
            return Ok(16);
        }
        let n = self.br.take(3)?;
        if n != 0 {
            return Ok(17 + n);
        }
        let m = self.br.take(3)?;
        if m == 1 {
            return Err(String::from(WINDOW));
        }
        if m != 0 {
            return Ok(8 + m);
        }
        Ok(17)
    }

    /// A number from 1 to 256 (RFC 7932 section 9.2, NBLTYPESx and NTREESx).
    pub(crate) fn count(&mut self) -> Result<usize, String> {
        if self.br.take(1)? == 0 {
            return Ok(1);
        }
        let n = self.br.take(3)?;
        let extra = self.br.take(n)? as usize;
        Ok((1usize << n) + extra + 1)
    }
}
