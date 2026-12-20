// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The block types and block counts of a meta-block (RFC 7932 section 6).

use crate::bits::Bits;
use crate::error::SWITCH;
use crate::tables::{BLOCK_BASE, BLOCK_EXTRA};

/// The block types of the three categories (literals, insert-and-copy commands, distances) in a meta-block.
pub(crate) struct Blocks {
    pub(crate) types: [usize; 3],
    pub(crate) type_code: [u32; 3],
    pub(crate) count_code: [u32; 3],
    pub(crate) cur: [usize; 3],
    pub(crate) prev: [usize; 3],
    pub(crate) left: [usize; 3],
}

/// The block count of a block switch, with prefix code `h` (RFC 7932 section 6).
pub(crate) fn block_count(br: &mut Bits, tab: &[u32], h: u32) -> Result<usize, String> {
    let s = br.symbol(tab, h)? as usize;
    if s >= 26 {
        return Err(String::from(SWITCH));
    }
    Ok(BLOCK_BASE[s] as usize + br.take(BLOCK_EXTRA[s] as u32)? as usize)
}

/// A block switch in category `c` (RFC 7932 section 6). The bit reader comes in and goes out by value, so that the
/// hot loop of `compressed` can keep it in registers.
pub(crate) fn switch<'a>(mut br: Bits<'a>, tab: &[u32], b: &mut Blocks, c: usize) -> Result<Bits<'a>, String> {
    if b.types[c] < 2 {
        return Err(String::from(SWITCH));
    }
    let s = br.symbol(tab, b.type_code[c])? as usize;
    b.left[c] = block_count(&mut br, tab, b.count_code[c])?;
    let mut t = if s == 0 {
        b.prev[c]
    } else if s == 1 {
        b.cur[c] + 1
    } else {
        s - 2
    };
    if t >= b.types[c] {
        t -= b.types[c];
    }
    if t >= b.types[c] {
        return Err(String::from(SWITCH));
    }
    b.prev[c] = b.cur[c];
    b.cur[c] = t;
    Ok(br)
}
