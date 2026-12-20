// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The speed of `decompress` on Brotli files: `bench_decode FILE...`. For each file it unpacks the stream over and
//! over, in 8 samples of enough calls to last about 40 ms, drops the first sample, and prints one line:
//! `NAME PACKED_BYTES UNPACKED_BYTES MEDIAN_NS_PER_CALL CALLS_PER_SAMPLE`, where the median is over the other 7
//! samples. Each call allocates its output, as `decompress` does. `tools/bench_google.c` is the same program for
//! Google's decoder, and `tools/bench.py` runs both. It uses integers only and the plain standard library, so that
//! the same file builds with Rattle (`BUILD.bazel`, target `bench_decode`).

use std::time::Instant;

const SAMPLES: usize = 8;
const SAMPLE_NS: u64 = 40_000_000;

fn nanos(since: Instant) -> u64 {
    let d = since.elapsed();
    d.as_secs() * 1_000_000_000 + d.subsec_nanos() as u64
}

fn main() {
    let mut args = std::env::args();
    args.next();
    let mut sink: usize = 0;
    for name in args {
        let packed = match std::fs::read(&name) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("bench_decode: {}: {}", name, e);
                std::process::exit(2);
            }
        };
        let first = match brotli_decoder::decompress(&packed, 1 << 30) {
            Ok(out) => out,
            Err(e) => {
                eprintln!("bench_decode: {}: {}", name, e);
                std::process::exit(1);
            }
        };
        let unpacked = first.len();
        // How many calls last about SAMPLE_NS: from three calls, after one that warms the caches.
        let t = Instant::now();
        for _ in 0..3 {
            let out = brotli_decoder::decompress(&packed, 1 << 30).unwrap();
            sink += out.len();
        }
        let one = nanos(t) / 3 + 1;
        let calls = if one >= SAMPLE_NS { 1 } else { SAMPLE_NS / one };
        let mut per_call = [0u64; SAMPLES];
        for slot in per_call.iter_mut() {
            let t = Instant::now();
            for _ in 0..calls {
                let out = brotli_decoder::decompress(&packed, 1 << 30).unwrap();
                sink += out.len() + if out.is_empty() { 0 } else { out[out.len() / 2] as usize };
            }
            *slot = nanos(t) / calls;
        }
        // The first sample is dropped; the median of the other seven.
        let mut seven = [0u64; SAMPLES - 1];
        seven.copy_from_slice(&per_call[1..]);
        for i in 1..seven.len() {
            let mut j = i;
            while j > 0 && seven[j - 1] > seven[j] {
                seven.swap(j - 1, j);
                j -= 1;
            }
        }
        println!("{} {} {} {} {}", name, packed.len(), unpacked, seven[seven.len() / 2], calls);
    }
    if sink == 1 {
        eprintln!("bench_decode: (the sum of the output sizes was 1)");
    }
}
