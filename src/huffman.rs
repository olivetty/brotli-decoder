// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT
// Follows google/brotli's c/dec (MIT, Copyright (c) 2009, 2010, 2013-2016 by the Brotli Authors; the licence is
// LICENSE-BROTLI) where the comments below say so.

//! Prefix codes: building the decoding table of one (RFC 7932 section 3).

use crate::error::CODE;
use crate::tables::REV8;

/// Appends to `tab` the decoding table of the prefix code with code length `lens[s]` for each symbol `s`, and returns
/// its handle: where it starts, times 16, plus its number of root bits, always 8 (google/brotli's HUFFMAN_TABLE_BITS:
/// shorter codes fill the 256 entries again, so that a lookup needs no mask of its own). A root entry is
/// `symbol << 5 | length`, or `offset << 5 | 16 | bits` for a second-level table of `bits` bits at `offset` from the
/// start. The code must be complete, unless it has one symbol, which then takes no bits. `sorted` is scratch space.
pub(crate) fn build(tab: &mut Vec<u32>, lens: &[u8], sorted: &mut Vec<u16>) -> Result<u32, String> {
    let n = lens.len();
    let mut count = [0u32; 16];
    let mut only = 0u32;
    let mut i = 0;
    while i < n {
        let l = lens[i] as usize;
        if l > 15 {
            return Err(String::from(CODE));
        }
        count[l] += 1;
        if l != 0 {
            only = i as u32;
        }
        i += 1;
    }
    let used = n as u32 - count[0];
    if used == 0 {
        return Err(String::from(CODE));
    }
    if used == 1 {
        return single(tab, only);
    }
    let mut space = 0u32;
    let mut l = 1;
    while l < 16 {
        space += count[l] << (15 - l);
        l += 1;
    }
    if space != 1 << 15 {
        return Err(String::from(CODE));
    }
    // The symbols sorted by code length, then by value: the order of their canonical codes (RFC 7932 section 3.2).
    let mut next = [0u32; 16];
    l = 1;
    while l < 15 {
        next[l + 1] = next[l] + count[l];
        l += 1;
    }
    sorted.clear();
    sorted.resize(used as usize, 0);
    i = 0;
    while i < n {
        let l = lens[i] as usize;
        if l != 0 {
            sorted[next[l] as usize] = i as u16;
            next[l] += 1;
        }
        i += 1;
    }
    fill(tab, sorted, count)
}

/// As `build`, for a code given as its symbols of nonzero length `syms`, in increasing order, and their lengths
/// `lens` (each below 16).
pub(crate) fn build_listed(tab: &mut Vec<u32>, syms: &[u16], lens: &[u8], sorted: &mut Vec<u16>) -> Result<u32, String> {
    let used = syms.len();
    if used == 0 || lens.len() != used {
        return Err(String::from(CODE));
    }
    if used == 1 {
        return single(tab, syms[0] as u32);
    }
    let mut count = [0u32; 16];
    let mut i = 0;
    while i < used {
        count[(lens[i] & 15) as usize] += 1;
        i += 1;
    }
    let mut space = 0u32;
    let mut l = 1;
    while l < 16 {
        space += count[l] << (15 - l);
        l += 1;
    }
    if count[0] != 0 || space != 1 << 15 {
        return Err(String::from(CODE));
    }
    let mut next = [0u32; 16];
    l = 1;
    while l < 15 {
        next[l + 1] = next[l] + count[l];
        l += 1;
    }
    sorted.clear();
    sorted.resize(used, 0);
    i = 0;
    while i < used {
        let l = (lens[i] & 15) as usize;
        sorted[next[l] as usize] = syms[i];
        next[l] += 1;
        i += 1;
    }
    fill(tab, sorted, count)
}

/// A code of `len` bits (at most 15) with its bits in reverse order: the stream gives a code's first bit first.
#[inline(always)]
fn reversed(code: u32, len: usize) -> usize {
    ((((REV8[(code & 255) as usize] as u32) << 8) | REV8[((code >> 8) & 255) as usize] as u32) >> (16 - len)) as usize
}

/// The table of a complete prefix code of two or more symbols, given as its symbols in the order of their canonical
/// codes and the number of codes of each length; see `build`. As google/brotli's BrotliBuildHuffmanTable, the root is
/// filled at 2^min(longest, 8) entries and then copied until it has 256, and each second-level table has the size
/// that its codes fill (NextTableBitSize).
pub(crate) fn fill(tab: &mut Vec<u32>, sorted: &[u16], count: [u32; 16]) -> Result<u32, String> {
    let at = tab.len();
    if at >= 1 << 27 {
        return Err(String::from(CODE));
    }
    let mut longest = 15;
    while longest > 1 && count[longest] == 0 {
        longest -= 1;
    }
    let small = if longest < 8 { longest } else { 8 };
    let size = 1usize << small;
    tab.resize(at + 256, 0);
    let mut code = 0u32;
    let mut k = 0;
    let mut len = 1;
    while len <= small {
        let mut c = count[len];
        while c > 0 {
            let entry = ((sorted[k] as u32) << 5) | len as u32;
            let mut j = reversed(code, len);
            while j < size {
                tab[at + j] = entry;
                j += 1 << len;
            }
            code += 1;
            k += 1;
            c -= 1;
        }
        code <<= 1;
        len += 1;
    }
    let mut filled = size;
    while filled < 256 {
        tab.copy_within(at..at + filled, at + filled);
        filled <<= 1;
    }
    let mut left = count;
    let mut prefix = 256usize;
    let mut sub = 0usize;
    let mut bits = 0usize;
    while len <= longest {
        while left[len] > 0 {
            let r = reversed(code, len);
            if r & 255 != prefix {
                // A new second-level table: as many bits as the codes that start with these 8 need.
                prefix = r & 255;
                let mut room = 1i32 << (len - 8);
                let mut deep = len;
                while deep < 15 {
                    room -= left[deep] as i32;
                    if room <= 0 {
                        break;
                    }
                    deep += 1;
                    room <<= 1;
                }
                bits = deep - 8;
                sub = tab.len();
                tab[at + prefix] = (((sub - at) as u32) << 5) | 16 | bits as u32;
                tab.resize(sub + (1 << bits), 0);
            }
            let entry = ((sorted[k] as u32) << 5) | (len - 8) as u32;
            let mut j = r >> 8;
            while j < 1 << bits {
                tab[sub + j] = entry;
                j += 1 << (len - 8);
            }
            code += 1;
            k += 1;
            left[len] -= 1;
        }
        code <<= 1;
        len += 1;
    }
    Ok(((at as u32) << 4) | 8)
}

/// The table of a prefix code of one symbol, which takes no bits: 256 root entries, as for any code.
pub(crate) fn single(tab: &mut Vec<u32>, symbol: u32) -> Result<u32, String> {
    let at = tab.len();
    if at >= 1 << 27 {
        return Err(String::from(CODE));
    }
    tab.resize(at + 256, symbol << 5);
    Ok(((at as u32) << 4) | 8)
}
