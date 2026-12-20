// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT
// Follows google/brotli's c/dec (MIT, Copyright (c) 2009, 2010, 2013-2016 by the Brotli Authors; the licence is
// LICENSE-BROTLI) where the comments below say so.

//! A compressed meta-block: the header, the tables, and the loop that decodes its commands.

use crate::bits::Bits;
use crate::blocks::{block_count, switch, Blocks};
use crate::decoder::{Decoder, SPARE};
use crate::dictionary::{DICTIONARY_LONG, DICTIONARY_SHORT, DOFFSET, NDBITS};
use crate::error::{DISTANCE, MAP, OVERRUN, SHORT, WORD};
use crate::tables::{BY_P1, BY_P2, CMD_LUT, DELTA};
use crate::transform::transform;

impl<'a> Decoder<'a> {
    /// A compressed meta-block of `mlen` bytes (RFC 7932 sections 9.2, 9.3 and 10).
    pub(crate) fn compressed(&mut self, mlen: usize, window: usize, out: &mut Vec<u8>) -> Result<(), String> {
        self.tab.clear();
        let mut b = Blocks {
            types: [1; 3],
            type_code: [0; 3],
            count_code: [0; 3],
            cur: [0; 3],
            prev: [1; 3],
            left: [1 << 24; 3],
        };
        let mut c = 0;
        while c < 3 {
            b.types[c] = self.count()?;
            if b.types[c] >= 2 {
                b.type_code[c] = self.read_code(b.types[c] + 2)?;
                b.count_code[c] = self.read_code(26)?;
                b.left[c] = block_count(&mut self.br, &self.tab, b.count_code[c])?;
            }
            c += 1;
        }
        let npostfix = self.br.take(2)?;
        let ndirect = (self.br.take(4)? as usize) << npostfix;
        let mut modes = vec![0u8; b.types[0]];
        let mut i = 0;
        while i < b.types[0] {
            modes[i] = self.br.take(2)? as u8;
            i += 1;
        }
        let (nlit, lit_map) = self.context_map(64 * b.types[0])?;
        let (ndist, dist_map) = self.context_map(4 * b.types[2])?;
        let lit_codes = self.read_codes(nlit, 256)?;
        let cmd_codes = self.read_codes(b.types[1], 704)?;
        let dist_codes = self.read_codes(ndist, 16 + ndirect + (48usize << npostfix))?;

        // The prefix code of each literal context of each block type, looked up once here rather than through the
        // context map for each literal (google/brotli goes through two tables per literal).
        let mut lit_h = vec![0u32; 64 * b.types[0]];
        let mut j = 0;
        while j < lit_h.len() {
            let m = lit_map[j] as usize;
            if m >= lit_codes.len() {
                return Err(String::from(MAP));
            }
            lit_h[j] = lit_codes[m];
            j += 1;
        }
        let mut dist_h = vec![0u32; 4 * b.types[2]];
        let mut j = 0;
        while j < dist_h.len() {
            let m = dist_map[j] as usize;
            if m >= dist_codes.len() {
                return Err(String::from(MAP));
            }
            dist_h[j] = dist_codes[m];
            j += 1;
        }
        // A block type whose 64 contexts all use one prefix code needs no context (google/brotli's
        // trivial_literal_context).
        let mut trivial = vec![false; b.types[0]];
        let mut t = 0;
        while t < b.types[0] {
            let first = lit_h[64 * t];
            let mut same = true;
            let mut j = 1;
            while j < 64 {
                if lit_h[64 * t + j] != first {
                    same = false;
                }
                j += 1;
            }
            trivial[t] = same;
            t += 1;
        }
        // The extra bits and the offset of each distance code from 16 on, for this meta-block's postfix and direct
        // codes (google/brotli's CalculateDistanceLut, RFC 7932 section 4).
        // One entry per code: the offset shifted left by 5, plus the number of extra bits.
        let nd = 16 + ndirect + (48usize << npostfix);
        let mut dlut = vec![0usize; nd];
        let mut i = 16;
        let mut j = 0;
        while j < ndirect {
            dlut[i] = (j + 1) << 5;
            i += 1;
            j += 1;
        }
        let postfix = 1usize << npostfix;
        let mut nbits = 1usize;
        let mut half = 0usize;
        while i < nd {
            let base = ndirect + ((((2 + half) << nbits) - 4) << npostfix) + 1;
            let mut j = 0;
            while j < postfix && i < nd {
                dlut[i] = ((base + j) << 5) | nbits;
                i += 1;
                j += 1;
            }
            nbits += half;
            half ^= 1;
        }

        // The meta-block is written in place, with SPARE bytes after it so that copies can move 32 bytes at a time;
        // they are cut off at the end.
        let first = out.len();
        out.resize(first + mlen + SPARE, 0);
        let end = first + mlen;
        // The loop keeps the bit reader, the tables and the last distances in locals: through `self` and `out`, the
        // compiler would load and store them again around every byte written.
        let mut br = Bits {
            data: self.br.data,
            real: self.br.real,
            pos: self.br.pos,
            val: self.br.val,
            have: self.br.have,
            short: self.br.short,
        };
        let tab: &[u32] = &self.tab;
        let mut last = self.dist;
        let o: &mut [u8] = out.as_mut_slice();
        let mut pos = first;
        // The current literal block type: its context mode and the codes of its 64 contexts.
        let mut mode = (modes[0] & 3) as usize;
        let mut hs = [0u32; 64];
        let mut j = 0;
        while j < 64 {
            hs[j] = lit_h[j];
            j += 1;
        }
        // The codes of the current command and distance block types, and what is left of their blocks, in locals.
        let mut hc = cmd_codes[0];
        let mut dh = [0u32; 4];
        let mut j = 0;
        while j < 4 {
            dh[j] = dist_h[j];
            j += 1;
        }
        let mut left1 = b.left[1];
        let mut left2 = b.left[2];
        while pos < end {
            if left1 == 0 {
                br = switch(br, tab, &mut b, 1)?;
                left1 = b.left[1];
                hc = cmd_codes[b.cur[1]];
            }
            left1 -= 1;
            br.refill();
            let cmd = br.sym_held(tab, hc) as usize;
            let v = CMD_LUT[cmd & 1023];
            // Both lengths' extra bits at once (at most 24 + 24).
            let ie = ((v >> 40) & 31) as u32;
            br.refill();
            let x = br.bits_held(ie + ((v >> 48) & 31) as u32);
            let ilen = (v & 0xff_ffff) as usize + (x & ((1u64 << ie) - 1)) as usize;
            let clen = ((v >> 24) & 0xfff) as usize + (x >> ie) as usize;
            // A short input is reported after the loop (see `refill`): until then zeros are read, and each command
            // moves `pos` on by 2 or more, but for dictionary words, which check it themselves.
            if ilen > end.wrapping_sub(pos) {
                return Err(String::from(OVERRUN));
            }
            if ilen > 0 {
                let mut p1 = if pos > 0 { o[pos - 1] } else { 0 };
                let mut p2 = if pos > 1 { o[pos - 2] } else { 0 };
                let stop = pos + ilen;
                while pos < stop {
                    if b.left[0] == 0 {
                        br = switch(br, tab, &mut b, 0)?;
                        mode = (modes[b.cur[0]] & 3) as usize;
                        let mut j = 0;
                        while j < 64 {
                            hs[j] = lit_h[64 * b.cur[0] + j];
                            j += 1;
                        }
                    }
                    // A run of literals in one block.
                    let run = if stop - pos < b.left[0] { stop - pos } else { b.left[0] };
                    b.left[0] -= run;
                    let run_end = pos + run;
                    if trivial[b.cur[0]] {
                        // The code's root and the literals' place are each checked once for the run.
                        let at = (hs[0] >> 4) as usize;
                        let root: &[u32] = &tab[at..at + 256];
                        {
                            let dst: &mut [u8] = &mut o[pos..run_end];
                            let mut i = 0;
                            while i < dst.len() {
                                br.refill();
                                dst[i] = br.sym_root(root, tab, at) as u8;
                                i += 1;
                            }
                        }
                        pos = run_end;

                        p1 = o[pos - 1];
                        p2 = if pos > 1 { o[pos - 2] } else { 0 };
                    } else {
                        let l1: &[u8; 256] = &BY_P1[mode];
                        let l2: &[u8; 256] = &BY_P2[mode];
                        {
                            let dst: &mut [u8] = &mut o[pos..run_end];
                            let mut i = 0;
                            while i < dst.len() {
                                br.refill();
                                let ctx = (l1[p1 as usize] | l2[p2 as usize]) & 63;
                                let lit = br.sym_held(tab, hs[ctx as usize]) as u8;
                                dst[i] = lit;
                                i += 1;
                                p2 = p1;
                                p1 = lit;
                            }
                        }
                        pos = run_end;

                    }
                }
            }
            if pos == end {
                break;
            }
            let mut code = 0;
            let dist = if (v >> 56) & 1 != 0 {
                last[0]
            } else {
                if left2 == 0 {
                    br = switch(br, tab, &mut b, 2)?;
                    left2 = b.left[2];
                    let mut j = 0;
                    while j < 4 {
                        dh[j] = dist_h[4 * b.cur[2] + j];
                        j += 1;
                    }
                }
                left2 -= 1;
                br.refill();
                code = br.sym_held(tab, dh[((v >> 57) & 3) as usize]) as usize;
                let d = if code < 4 {
                    last[code]
                } else if code < 16 {
                    let (base, k) = if code < 10 { (last[0], code - 4) } else { (last[1], code - 10) };
                    let d = base as i64 + DELTA[k];
                    if d <= 0 {
                        return Err(String::from(DISTANCE));
                    }
                    d as usize
                } else if code < dlut.len() {
                    let e = dlut[code];
                    (e >> 5) + ((br.bits_held((e & 31) as u32) as usize) << npostfix)
                } else {
                    return Err(String::from(DISTANCE));
                };
                d
            };
            let max = if pos < window { pos } else { window };
            if dist > max {
                // A word of the static dictionary (RFC 7932 section 8).
                if br.short {
                    return Err(String::from(SHORT));
                }
                if clen < 4 || clen > 24 {
                    return Err(String::from(WORD));
                }
                let nbits = NDBITS[clen] as usize;
                let id = dist - max - 1;
                let t = id >> nbits;
                if t > 120 {
                    return Err(String::from(WORD));
                }
                let start = DOFFSET[clen] as usize + (id & ((1usize << nbits) - 1)) * clen;
                let word: &[u8] = if clen < 11 {
                    &DICTIONARY_SHORT[start..start + clen]
                } else {
                    &DICTIONARY_LONG[start - 63488..start - 63488 + clen]
                };
                let mut buf = [0u8; 48];
                let wlen = transform(word, t, &mut buf);
                if wlen > end - pos {
                    return Err(String::from(OVERRUN));
                }
                o[pos..pos + wlen].copy_from_slice(&buf[..wlen]);
                pos += wlen;
            } else {
                // A distance is 1 or more: the last four always are, and so are the ones that the codes give.
                if clen > end.wrapping_sub(pos) {
                    return Err(String::from(OVERRUN));
                }
                let start = pos - dist;
                if dist >= clen {
                    // No overlap: moves of 32 bytes (google/brotli's memmove16, libdeflate's word copies). The bytes
                    // copied are all written already; the ones written past the copy are written again later, or
                    // fall in the spare bytes and are cut off.
                    o.copy_within(start..start + 32, pos);
                    let mut done = 32;
                    while done < clen {
                        o.copy_within(start + done..start + done + 32, pos + done);
                        done += 32;
                    }
                } else {
                    // An overlapping copy repeats the last `dist` bytes. Copying from `start` again keeps that: the
                    // bytes from `start` on have period `dist`, and each chunk but the last is a multiple of it.
                    let mut done = 0;
                    while done < clen {
                        let have = pos + done - start;
                        let n = if have < clen - done { have } else { clen - done };
                        o.copy_within(start..start + n, pos + done);
                        done += n;
                    }
                }
                pos += clen;
                if code != 0 {
                    last = [dist, last[0], last[1], last[2]];
                }
            }
        }
        br.trim();
        if br.short {
            return Err(String::from(SHORT));
        }
        self.br = br;
        self.dist = last;
        out.truncate(end);
        Ok(())
    }
}
