// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Reading the prefix codes and the context maps of a meta-block.

use crate::decoder::Decoder;
use crate::error::*;
use crate::huffman::{build, build_listed, fill, single};
use crate::tables::{CL_LEN, CL_ORDER, CL_VAL};

// The prefix codes and the context maps of a meta-block (RFC 7932 sections 3 and 7.3).
impl<'a> Decoder<'a> {
    /// Reads a prefix code over `alphabet` symbols (RFC 7932 sections 3.4 and 3.5) into `tab`; returns its handle.
    pub(crate) fn read_code(&mut self, alphabet: usize) -> Result<u32, String> {
        let hskip = self.br.take(2)?;
        if hskip == 1 {
            let nsym = self.br.take(2)? as usize + 1;
            let mut width = 0;
            while (1usize << width) < alphabet {
                width += 1;
            }
            let mut syms = [0usize; 4];
            let mut i = 0;
            while i < nsym {
                let s = self.br.take(width)? as usize;
                if s >= alphabet {
                    return Err(String::from(CODE));
                }
                let mut j = 0;
                while j < i {
                    if syms[j] == s {
                        return Err(String::from(CODE));
                    }
                    j += 1;
                }
                syms[i] = s;
                i += 1;
            }
            if nsym == 1 {
                return single(&mut self.tab, syms[0] as u32);
            }
            // RFC 7932 section 3.4: the lengths of the listed symbols; codes of one length go by symbol value.
            let mut lens = [1usize, 1, 2, 2];
            let mut count = [0u32; 16];
            if nsym == 2 {
                count[1] = 2;
            } else if nsym == 3 {
                lens = [1, 2, 2, 0];
                count[1] = 1;
                count[2] = 2;
            } else if self.br.take(1)? == 0 {
                lens = [2, 2, 2, 2];
                count[2] = 4;
            } else {
                lens = [1, 2, 3, 3];
                count[1] = 1;
                count[2] = 1;
                count[3] = 2;
            }
            // Sorted by (length, symbol): at most four, by insertion.
            let mut order = [0u16; 4];
            let mut key = [0usize; 4];
            i = 0;
            while i < nsym {
                let k = (lens[i] << 16) | syms[i];
                let mut j = i;
                while j > 0 && key[j - 1] > k {
                    key[j] = key[j - 1];
                    order[j] = order[j - 1];
                    j -= 1;
                }
                key[j] = k;
                order[j] = syms[i] as u16;
                i += 1;
            }
            return fill(&mut self.tab, &order[..nsym], count);
        }
        // The code lengths of the code of code lengths.
        let mut cl = [0u8; 18];
        let mut space = 32i32;
        let mut num = 0;
        let mut i = hskip as usize;
        while i < 18 {
            if self.br.have < 4 {
                self.br.fill();
            }
            let ix = (self.br.val & 15) as usize;
            let n = CL_LEN[ix] as u32;
            if n > self.br.have {
                return Err(String::from(SHORT));
            }
            self.br.val >>= n;
            self.br.have -= n;
            let v = CL_VAL[ix];
            cl[CL_ORDER[i] as usize] = v;
            if v != 0 {
                space -= 32 >> v;
                num += 1;
                if space <= 0 {
                    break;
                }
            }
            i += 1;
        }
        if !(num == 1 || space == 0) {
            return Err(String::from(CODE));
        }
        let mark = self.tab.len();
        let clh = build(&mut self.tab, &cl, &mut self.codes)?;
        // Only the symbols of nonzero length are kept, as they come (google/brotli's symbol_lists): the table is
        // then built without a pass over the whole alphabet.
        self.lens.clear();
        self.syms.clear();
        // The code lengths of the symbols.
        let mut sym = 0usize;
        let mut prev = 8u8;
        let mut repeat = 0usize;
        let mut repeat_len = 0u8;
        let mut space = 32768i32;
        while sym < alphabet && space > 0 {
            let c = self.br.symbol(&self.tab, clh)?;
            if c < 16 {
                repeat = 0;
                if c != 0 {
                    self.syms.push(sym as u16);
                    self.lens.push(c as u8);
                    prev = c as u8;
                    space -= 32768 >> c;
                }
                sym += 1;
            } else {
                let extra = if c == 16 { 2 } else { 3 };
                let new_len = if c == 16 { prev } else { 0 };
                let bits = self.br.take(extra)? as usize;
                if repeat_len != new_len {
                    repeat = 0;
                    repeat_len = new_len;
                }
                let old = repeat;
                if repeat > 0 {
                    repeat = (repeat - 2) << extra;
                }
                repeat += bits + 3;
                let delta = repeat - old;
                if delta > alphabet - sym {
                    return Err(String::from(CODE));
                }
                if repeat_len != 0 {
                    let mut k = 0;
                    while k < delta {
                        self.syms.push((sym + k) as u16);
                        self.lens.push(repeat_len);
                        k += 1;
                    }
                    space -= (delta as i32) << (15 - repeat_len);
                }
                sym += delta;
            }
        }
        if space != 0 {
            return Err(String::from(CODE));
        }
        self.tab.truncate(mark);
        build_listed(&mut self.tab, &self.syms, &self.lens, &mut self.codes)
    }

    /// `n` prefix codes over `alphabet` symbols.
    pub(crate) fn read_codes(&mut self, n: usize, alphabet: usize) -> Result<Vec<u32>, String> {
        let mut v = Vec::new();
        let mut i = 0;
        while i < n {
            let h = self.read_code(alphabet)?;
            v.push(h);
            i += 1;
        }
        Ok(v)
    }

    /// A context map of `size` entries (RFC 7932 section 7.3): its number of trees, and the map.
    pub(crate) fn context_map(&mut self, size: usize) -> Result<(usize, Vec<u8>), String> {
        let trees = self.count()?;
        let mut map = vec![0u8; size];
        if trees < 2 {
            return Ok((1, map));
        }
        let rlemax = if self.br.take(1)? == 1 { self.br.take(4)? + 1 } else { 0 };
        let mark = self.tab.len();
        let h = self.read_code(trees + rlemax as usize)?;
        let mut i = 0;
        while i < size {
            let c = self.br.symbol(&self.tab, h)?;
            if c == 0 {
                i += 1;
            } else if c > rlemax {
                map[i] = (c - rlemax) as u8;
                i += 1;
            } else {
                let reps = (1usize << c) + self.br.take(c)? as usize;
                if reps > size - i {
                    return Err(String::from(MAP));
                }
                i += reps;
            }
        }
        if self.br.take(1)? == 1 {
            // Inverse move-to-front.
            let mut mtf = [0u8; 256];
            let mut k = 0;
            while k < 256 {
                mtf[k] = k as u8;
                k += 1;
            }
            i = 0;
            while i < size {
                let j = map[i] as usize;
                let v = mtf[j];
                map[i] = v;
                mtf.copy_within(0..j, 1);
                mtf[0] = v;
                i += 1;
            }
        }
        i = 0;
        while i < size {
            if map[i] as usize >= trees {
                return Err(String::from(MAP));
            }
            i += 1;
        }
        self.tab.truncate(mark);
        Ok((trees, map))
    }
}
