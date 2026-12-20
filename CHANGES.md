# Changes from the copy this code was taken from

The decoder was `src/brotli.rs` of a larger program of the author's (a web reader written in Rattle): one file of 3,572
lines, whose SHA-256 is `2ec47700584b9a5f31c644b6adc3f85b330bf703caeb6593e405d4111a3d0096`. It had been compared with
Google's decoder there (2,505,472 inputs, no difference). This list says what is different here and how each change
was checked. Logs are in `~/code/rattle-tools/logs/` of the machine the work was done on and are named in the README.

## What did not change: the decoding

No change was made to how a stream is read, because no comparison or test found a reason: in this repository the
comparison with Google's decoder found 0 differences in 5,000,000 inputs for each of three builds, the tables equal
Google's, and no test failed on the code as it was taken. What was changed is below, and none of it alters an answer:

| Change | How it was checked |
|---|---|
| The one file was cut into twelve (below), code moved and not rewritten | The code lines of the old file and of the new ones were sorted and compared: 49 lines only in the old, 79 only in the new, all of them the changes listed here (`brotli-decoder-split-sorted-lines-1.txt`). Then the old file and the new crate were built into one program and given the same 4,000,000 inputs (the 47 streams of `tests/data` and damaged copies of them, limit 16 MiB, overflow checks on): 349,572 gave the same bytes, 3,650,428 the same refusal with the same message, **0 differed** (`brotli-decoder-split-vs-original-1.txt`) |
| `pub fn decompress(input, limit)` of the old file is `decoder::decode`, and `decompress` is a new public function that returns `Result<Vec<u8>, Error>`; `Error` has `message()`, `is_truncated()` and `exceeds_limit()` | The messages are the old strings, unchanged; `tests/known.rs` and `tests/hostile.rs` check the three methods against the streams that should give them; the differential run above compares messages |
| Three methods of the bit reader (`sym`, `bits`, `bits64`) and the argument `limit` of `compressed` were removed | `cargo build` warned that nothing uses them once the file was split; the differential run above |
| `src/check.rs`, a `#[doc(hidden)]` module, was added: it gives the tests the dictionary, the transforms and the insert-and-copy and literal context tables, each next to the RFC's own definition of it. The three tables `LUT0`, `LUT1` and `LUT2`, which only these checks used, moved there from the decoder | `cargo build` warned of the unused statics; `tests/tables.rs` compares the tables with the RFC's functions and with Google's; the differential run |
| One stale doc line ("A block count (RFC 7932 section 6.)") above `compressed` was removed, and the module documentation was rewritten: the speed claims and the references to the files of the larger program are gone, "never panics" now says that the tests, the fuzzer and the comparison found no input where it does and that this is evidence and not a proof | Documentation only; `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` is clean |
| `#![forbid(unsafe_code)]` was added | The crate builds with it, with cargo and with Rattle |
| The header of every file reads MIT. The copy carried `SPDX-License-Identifier: AGPL-3.0-only` | See `NOTICE.md` and the README |

## The files

| File | Lines | Holds |
|---|---|---|
| `src/lib.rs` | 124 | the public API (`decompress`, `Error`) and the crate documentation |
| `src/decoder.rs` | 139 | the stream header, the meta-blocks, the decoder's state |
| `src/metablock.rs` | 338 | one compressed meta-block: the commands, copies, dictionary words |
| `src/bits.rs` | 228 | the bit reader |
| `src/huffman.rs` | 207 | prefix codes: reading them, building their tables |
| `src/codes.rs` | 233 | the code of the symbols, the context map, the block switches |
| `src/blocks.rs` | 53 | block types and counts |
| `src/tables.rs` | 279 | the insert-and-copy, distance and literal context tables |
| `src/transform.rs` | 207 | the 121 transforms of dictionary words |
| `src/check.rs` | 142 | what the tests need to see (hidden from the documentation) |
| `src/error.rs` | 17 | the messages |
| `src/dictionary.rs` | 1,781 | the static dictionary, as data; it stays whole |

Every file but the dictionary is under 340 lines. `dictionary.rs` is the 122,784 bytes of RFC 7932 Appendix A as two
byte strings (Rattle proves no static of over 65,536 scalars); splitting data adds nothing, so it stays in one file.

## What is new

- `examples/`: `unbrotli` (a file in, the bytes out), `decode_many` (the program the comparison with Google's decoder
  drives), `bench_decode` (the program the speed measurement runs), `dump_tables` (the dictionary and the transforms,
  for the comparison of the tables).
- `tests/`: the streams of Google's encoder in `tests/data` with their samples, streams written by hand, hostile streams
  (every prefix, bit flips, random damage, filled prefix-code regions), the limit, the tables, and the README example.
- `tools/`: the comparison with Google's decoder (`compare_with_google.py`, `compare_tables_with_google.py`,
  `check_known_answers.py`), the speed measurement (`bench_google.c`, `bench.py`, `make_bench_inputs.py`), the test
  data (`make_test_data.py`) and a tool that plants bugs and checks that the tests fail (`plant_bugs.py`).
- `fuzz/`: a cargo-fuzz target.
- `Cargo.toml`, `MODULE.bazel`, `BUILD.bazel`, `.bazelrc`, `.bazelversion`: the cargo and the Rattle build.

## What the work found

- No bug in the decoder: 0 differences with Google's decoder, 0 crashes and 0 hangs, in 5,000,000 inputs for each of
  three builds, and in the tests and the fuzzer.
- In the wording: the module documentation of the copy said the decoder was "as fast as google/brotli's on web pages"
  and gave a figure from an earlier note; the speed measured here (README) is what the README says, and the
  sentence was removed from the code.
- A behaviour that is stricter than Google's one-shot function and equal to its command-line tool: bytes after the end of
  the stream are refused (`brotli -d` says "corrupt input"; `BrotliDecoderDecompress` takes them). It is documented in
  `src/lib.rs`.
- When the output would pass `limit`, the decoder refuses at the meta-block header; Google's decoder, which has no
  limit, may go on and refuse the same damaged stream later for another reason. In the comparison that is the line
  "stops at the limit on one side only" (5,069 of the inputs of each run, all counted as "both refuse").
