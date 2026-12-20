// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Streams that are cut, damaged or made of nothing: `decompress` must answer, and must not panic or run on. These
//! tests fail if it panics or hangs, or if the answer breaks the rules stated in the comments.

use brotli_decoder::decompress;
use std::path::PathBuf;

const LIMIT: usize = 1 << 22;

fn read(name: &str) -> Vec<u8> {
    std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join(name)).unwrap()
}

/// A small generator with a fixed seed (xorshift64*), so that a run is the same each time.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Where to cut: every length near the ends, and one in 37 between.
fn cuts(len: usize) -> Vec<usize> {
    (0..len).filter(|&i| i < 400 || i + 400 >= len || i % 37 == 0).collect()
}

#[test]
fn a_cut_stream_is_never_taken_for_a_whole_one() {
    // A stream ends at its last meta-block, so no shorter piece of it is a stream.
    for name in ["text.txt@q11-w22-m1.br", "page.html@q5-w22-m1.br", "mixed.bin@q0-w16-m0.br", "text.txt@multi-q5.br", "random.bin@q9-w22-m0.br"] {
        let whole = read(name);
        for cut in cuts(whole.len()) {
            assert!(decompress(&whole[..cut], LIMIT).is_err(), "{name} cut to {cut} of {} bytes", whole.len());
        }
    }
}

#[test]
fn a_stream_with_a_bit_flipped_is_answered() {
    // Every bit of the first 300 bytes of some streams, then one bit in 23 of the rest. When the answer is a
    // stream, it fits the limit; the answer is not compared with anything, since a flipped bit may give another valid
    // stream. tools/compare_with_google.py compares it with Google's decoder, at a larger scale.
    for name in ["text.txt@q11-w22-m1.br", "page.html@q9-w22-m0.br", "mixed.bin@q5-w22-m1.br", "text.txt@q1-w10-m0.br"] {
        let whole = read(name);
        let mut count = 0;
        for bit in 0..whole.len() * 8 {
            if bit < 300 * 8 || bit % 23 == 0 {
                let mut damaged = whole.clone();
                damaged[bit / 8] ^= 1 << (bit % 8);
                if let Ok(out) = decompress(&damaged, LIMIT) {
                    assert!(out.len() <= LIMIT);
                }
                count += 1;
            }
        }
        assert!(count > 2400, "{name}: {count} flips");
    }
}

#[test]
fn damage_of_every_other_kind() {
    // Bytes overwritten, inserted and deleted, a stream joined to another, garbage after the end.
    let streams: Vec<Vec<u8>> = ["text.txt@q11-w22-m1.br", "page.html@q5-w22-m1.br", "mixed.bin@q2-w22-m1.br", "text.txt@multi-q11.br"]
        .iter()
        .map(|n| read(n))
        .collect();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut answered = 0;
    for round in 0..6000 {
        let mut s = streams[round % streams.len()].clone();
        let at = rng.below(s.len());
        match rng.below(5) {
            0 => s[at] = rng.next() as u8,
            1 => s.insert(at, rng.next() as u8),
            2 => {
                s.remove(at);
            }
            3 => {
                let other = &streams[rng.below(streams.len())];
                let from = rng.below(other.len());
                s.truncate(at);
                s.extend_from_slice(&other[from..]);
            }
            _ => s.extend((0..1 + rng.below(30)).map(|_| rng.next() as u8)),
        }
        if let Ok(out) = decompress(&s, LIMIT) {
            assert!(out.len() <= LIMIT);
        }
        answered += 1;
    }
    assert_eq!(answered, 6000);
}

#[test]
fn bytes_that_are_not_a_stream() {
    let mut rng = Rng(12345);
    // Random bytes of every length up to 300, a few times each; and runs of one byte.
    for len in 0..300 {
        for _ in 0..30 {
            let s: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
            if let Ok(out) = decompress(&s, LIMIT) {
                assert!(out.len() <= LIMIT);
            }
        }
    }
    for byte in 0..=255u8 {
        for len in [1usize, 2, 3, 7, 64, 1000, 70_000] {
            let s = vec![byte; len];
            if let Ok(out) = decompress(&s, LIMIT) {
                assert!(out.len() <= LIMIT);
            }
        }
    }
}

#[test]
fn a_prefix_code_that_is_not_complete_or_too_long() {
    // The first meta-block of a real stream with the bytes after its header set to 0x00 or 0xff, which makes
    // prefix codes of every wrong kind: none of these may panic.
    let whole = read("text.txt@q11-w22-m1.br");
    for fill in [0x00u8, 0xff, 0x55, 0xaa] {
        for from in 2..120 {
            let mut s = whole.clone();
            for b in &mut s[from..from + 40] {
                *b = fill;
            }
            if let Ok(out) = decompress(&s, LIMIT) {
                assert!(out.len() <= LIMIT);
            }
        }
    }
}
