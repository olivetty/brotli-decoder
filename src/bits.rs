// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The input as a stream of bits.

use crate::error::{PADDING, SHORT};

/// Zero bytes after the input, for `refill`. A stream that ends early may run into them: `refill` then sets `short`
/// once it reaches their end, and `trim` sees any bit taken from them.
pub(crate) const PAD: usize = 64;

/// The input as a stream of bits, least significant bit of each byte first (RFC 7932 section 1.5).
pub(crate) struct Bits<'a> {
    /// The input, then PAD zero bytes.
    pub(crate) data: &'a [u8],
    /// The length of the input.
    pub(crate) real: usize,
    /// The next byte of `data` that is not in `val`.
    pub(crate) pos: usize,
    /// The next `have` bits are the low bits of `val`. Bits above them are zero, or the bits of the bytes from `pos`
    /// on, in place.
    pub(crate) val: u64,
    /// At most 63.
    pub(crate) have: u32,
    /// Set by `sym` and `bits` when the input ran out; checked once per command (google/brotli checks once per
    /// command in its fast loop too).
    pub(crate) short: bool,
}

impl<'a> Bits<'a> {
    #[inline(always)]
    pub(crate) fn fill(&mut self) {
        let d = self.data;
        let p = self.pos;
        if self.real >= 8 && p <= self.real - 8 {
            let w = (d[p] as u64)
                | ((d[p + 1] as u64) << 8)
                | ((d[p + 2] as u64) << 16)
                | ((d[p + 3] as u64) << 24)
                | ((d[p + 4] as u64) << 32)
                | ((d[p + 5] as u64) << 40)
                | ((d[p + 6] as u64) << 48)
                | ((d[p + 7] as u64) << 56);
            self.val |= w << self.have;
            let k = (63 - self.have) >> 3;
            self.pos = p + k as usize;
            self.have += k << 3;
        } else {
            while self.have < 56 && self.pos < self.real {
                self.val |= (d[self.pos] as u64) << self.have;
                self.pos += 1;
                self.have += 8;
            }
        }
    }

    /// The next `n` bits (at most 32) as a number.
    pub(crate) fn take(&mut self, n: u32) -> Result<u32, String> {
        if self.have < n {
            self.fill();
            if self.have < n {
                return Err(String::from(SHORT));
            }
        }
        let v = (self.val & ((1u64 << n) - 1)) as u32;
        self.val >>= n;
        self.have -= n;
        Ok(v)
    }

    /// The next symbol of the prefix code `h` (see `build`) in `tab`.
    pub(crate) fn symbol(&mut self, tab: &[u32], h: u32) -> Result<u32, String> {
        if self.have < 15 {
            self.fill();
        }
        let at = (h >> 4) as usize;
        let root = h & 15;
        let mut e = tab[at + (self.val & ((1u64 << root) - 1)) as usize];
        let mut n = e & 15;
        if e & 16 != 0 {
            let hi = ((self.val >> root) & ((1u64 << n) - 1)) as usize;
            e = tab[at + (e >> 5) as usize + hi];
            n = root + (e & 15);
        }
        if n > self.have {
            return Err(String::from(SHORT));
        }
        self.val >>= n;
        self.have -= n;
        Ok(e >> 5)
    }

    /// Loads bytes until 56 to 63 bits are held, without a branch on how many were held (Fabian Giesen, "Reading
    /// bits in far too many ways", part 2, variant 4; libdeflate's REFILL_BITS_IN_FASTLOOP). It may load the zero
    /// bytes after the input: `trim` takes them back. Only past the padding does it set `short` and load nothing.
    #[inline(always)]
    pub(crate) fn refill(&mut self) {
        let d = self.data;
        let p = self.pos;
        // At most 63 bits are ever held; the mask says so to the compiler, and costs nothing (a shift uses 6 bits).
        let h = self.have & 63;
        if p + 8 <= d.len() {
            let w = (d[p] as u64)
                | ((d[p + 1] as u64) << 8)
                | ((d[p + 2] as u64) << 16)
                | ((d[p + 3] as u64) << 24)
                | ((d[p + 4] as u64) << 32)
                | ((d[p + 5] as u64) << 40)
                | ((d[p + 6] as u64) << 48)
                | ((d[p + 7] as u64) << 56);
            self.val |= w << h;
            self.pos = p + ((63 - h) >> 3) as usize;
            self.have = h | 56;
        } else {
            // Past the padding the input is short, and that is reported. From here on zero bits are read, so that
            // 56 or more are held after each refill and the readers that follow need no check of their own.
            self.short = true;
            self.have = 63;
        }
    }

    /// Gives back the bytes `refill` loaded from the padding, or sets `short` if some of their bits were taken.
    pub(crate) fn trim(&mut self) {
        if self.pos > self.real {
            let extra = ((self.pos - self.real) * 8) as u32;
            if extra > self.have {
                self.short = true;
            } else {
                self.have -= extra;
                self.pos = self.real;
            }
        }
    }

    /// As `symbol`, after a `refill`: no load of its own, and no `Result`: if the input runs out it sets `short` and
    /// gives 0.
    #[inline(always)]
    pub(crate) fn sym_held(&mut self, tab: &[u32], h: u32) -> u32 {
        let at = (h >> 4) as usize;
        let mut e = tab[at + (self.val & 255) as usize];
        let mut n = e & 15;
        if e & 16 != 0 {
            let hi = ((self.val >> 8) & ((1u64 << n) - 1)) as usize;
            e = tab[at + (e >> 5) as usize + hi];
            n = 8 + (e & 15);
        }
        if n > self.have {
            self.short = true;
            return 0;
        }
        self.val >>= n;
        self.have -= n;
        e >> 5
    }

    /// As `sym_held`, given the code's 256 root entries (from `at` in `tab`) as a slice of their own: a lookup in it
    /// needs no bounds check.
    #[inline(always)]
    pub(crate) fn sym_root(&mut self, root: &[u32], tab: &[u32], at: usize) -> u32 {
        let mut e = root[(self.val & 255) as usize];
        let mut n = e & 15;
        if e & 16 != 0 {
            let hi = ((self.val >> 8) & ((1u64 << n) - 1)) as usize;
            e = tab[at + (e >> 5) as usize + hi];
            n = 8 + (e & 15);
        }
        if n > self.have {
            self.short = true;
            return 0;
        }
        self.val >>= n;
        self.have -= n;
        e >> 5
    }

    /// The next `n` bits (at most 56) as a number, after a `refill`: no load of its own, and no `Result`: if the input
    /// runs out it sets `short` and gives 0.
    #[inline(always)]
    pub(crate) fn bits_held(&mut self, n: u32) -> u64 {
        if n > self.have {
            self.short = true;
            return 0;
        }
        let v = self.val & ((1u64 << n) - 1);
        self.val >>= n;
        self.have -= n;
        v
    }

    /// Skips to the next byte boundary; the bits skipped must be zero.
    pub(crate) fn align(&mut self) -> Result<(), String> {
        let n = self.have & 7;
        if self.take(n)? != 0 {
            return Err(String::from(PADDING));
        }
        Ok(())
    }

    /// After `align`: the next `count` bytes, added to `out` if `keep`, else skipped.
    pub(crate) fn bytes(&mut self, count: usize, out: &mut Vec<u8>, keep: bool) -> Result<(), String> {
        let mut left = count;
        while left > 0 && self.have >= 8 {
            let b = self.take(8)? as u8;
            if keep {
                out.push(b);
            }
            left -= 1;
        }
        if left == 0 {
            return Ok(());
        }
        // Aligned, with fewer than 8 bits: none.
        self.val = 0;
        self.have = 0;
        if self.real - self.pos < left {
            return Err(String::from(SHORT));
        }
        if keep {
            out.extend_from_slice(&self.data[self.pos..self.pos + left]);
        }
        self.pos += left;
        Ok(())
    }

    pub(crate) fn at_end(&self) -> bool {
        self.have == 0 && self.pos == self.real
    }
}
