# brotli-decoder: a Brotli (RFC 7932) decoder in Rust, built with Rattle

A Brotli decoder in 1,967 lines of Rust and a 1,781-line file that holds the static dictionary as data: no dependencies,
no `unsafe`. On **5,000,000 inputs it gave the same answer as Google's decoder (libbrotlidec 1.2.0) in every case**: the
inputs are 2,948 streams from Google's encoder at every quality from 0 to 11, 45 streams from Google's own test files,
and 4,997,007 damaged copies of them (bits flipped, streams cut short, bytes inserted, deleted, overwritten, pieces
spliced on, garbage appended). 254,178 gave the same bytes, 4,745,822 were refused by both, and **none was decoded by
one and refused by the other, none gave different bytes, none made this decoder crash or hang**. The same 5,000,000
inputs gave the same counts through three builds: cargo release, cargo release with overflow checks, and the build that
[Rattle](https://github.com/anthropics/rattle)'s compiler proves memory-safe, at O3. Its dictionary (122,784 bytes) and
all 1,633,984 transformed dictionary words (13,504 words, 121 transforms) are the same as libbrotlicommon's. Built by
Rattle, the decoder ran at **0.97 times the speed of libbrotlidec (median) on 36 inputs, 0.73 to 1.07 times, on one
core**; 25 of the 36 ran at 0.95 times or more, and the 14 web-page and documentation inputs at quality 11 ran at
0.96 to 1.07. The cargo release build ran at 0.85 times (median; 0.63 to 0.95).

Rattle's compiler proves that this code is memory-safe for any input: no undefined behaviour, and an integer overflow
or an index out of range stops the program where a plain build would wrap or read on. No contracts are written for this
code, so that is what is proved; that it never aborts and always ends is argued in `src/lib.rs` and tested, not proved.

```rust
let packed = [0x8b, 0x02, 0x80, b'h', b'e', b'l', b'l', b'o', b'\n', 0x03];
let text = brotli_decoder::decompress(&packed, 1 << 20).unwrap();
assert_eq!(text, b"hello\n");

// A stream that is cut short, or that unpacks to more than the limit, is an error.
assert!(brotli_decoder::decompress(&packed[..6], 1 << 20).unwrap_err().is_truncated());
assert!(brotli_decoder::decompress(&packed, 5).unwrap_err().exceeds_limit());
```

This example is a test: `cargo test` runs every Rust example of this README as a doctest (`src/lib.rs` has the same one
in its documentation, and `tests/readme.rs` runs another, on a stream of Google's encoder).

## Measured

All on 2026-12-20, on an Intel Core Ultra 7 270K Plus (24 cores, Ubuntu), toolchain `nightly-2026-08-15`, Rattle at
commit `3237c1496`. The logs are kept by the author and are not part of this repository; their names are given so
that each number can be traced, and the command of each is in its header.

| What | Against | Cases | Result | Log |
|---|---|---|---|---|
| Streams of Google's encoder (qualities 0 to 11, windows 10, 16, 22 and 24, generic, text and font modes) of 67 seeds (33 files of this machine, the rest generated), 45 streams of Google's test files, and damaged copies; seed 1, limit 16 MiB; cargo release | libbrotlidec 1.2.0 (the Python module `brotli` 1.2.0) | 5,000,000 | 254,178 same bytes, 4,745,822 both refuse, **0** we refuse what Google decodes, **0** we decode what Google refuses, **0** different bytes, 0 crashes, 0 hangs | `brotli-decoder-compare-release-3.txt` |
| The same inputs, cargo release with `overflow-checks` and `debug-assertions` on | the same | 5,000,000 | the same counts | `brotli-decoder-compare-checked-3.txt` |
| The same inputs, `decode_many` built by Rattle (proved, O3) | the same | 5,000,000 | the same counts | `brotli-decoder-compare-rattle-3.txt` |
| The static dictionary and the 121 transforms of every dictionary word | libbrotlicommon 1.2.0 (`BrotliGetDictionary`, `BrotliGetTransforms`, `BrotliTransformDictionaryWord`) | 122,784 bytes; 1,633,984 words | **0** differences | `brotli-decoder-tables-2.txt` |
| The streams in the test directory of Google's repository (the 45 `.compressed` files) | the files they unpack to | 45 | all 45 unpack to their files | `brotli-decoder-known-answers-1.txt` |
| Speed, one core (`taskset -c 20`), median of 7 samples, then median of 5 rounds; 18 files at quality 5 and at quality 11; cargo release | libbrotlidec 1.2.0 (C harness, buffer reused) | 36 inputs | 0.63 to 0.95 times its speed, median 0.85 | `brotli-decoder-bench-1.txt` |
| The same, built by Rattle (proved, O3) | the same | 36 inputs | **0.73 to 1.07 times, median 0.97**; 25 of 36 at 0.95 or more | `brotli-decoder-bench-1.txt` |
| Tests: known streams, hostile streams, the limit, the tables, the README examples (19 tests with the two doctests) | themselves | 19 tests | pass, in the release and in the debug profile (overflow checks on); `clippy --all-targets --release` has 4 style warnings and no error, `cargo doc` with `-D warnings` is clean | `brotli-decoder-tests-3.txt` |
| Nine bugs planted one at a time (a limit one byte too wide, a check of trailing bytes or padding removed, a letter of the dictionary, a transform, a check of a copy, an entry of a context table, a window size, `is_truncated`) | the tests | 9 | all 9 make the tests fail | `brotli-decoder-plant-bugs-1.txt` |
| This code as it was in the program it was taken from, and the same code cut into the files of this repository, in one program | each other | 4,000,000 | 349,572 same bytes, 3,650,428 same refusal with the same message, **0** different | `brotli-decoder-split-vs-original-1.txt` |
| cargo-fuzz with the address sanitizer, debug assertions and overflow checks; the target also checks that a stream that unpacks unpacks the same under a limit of its size and is refused under a limit one byte less | itself | two runs: 411,808 runs in 601 s (planned 10 minutes) on the code before the last documentation changes, and 835,852 runs on the final code, stopped before its planned 10 minutes had ended by an out-of-memory event of the machine | no crash, no failed assertion in either log, nothing in the artifacts directory | `brotli-decoder-cargo-fuzz-1.log`, `brotli-decoder-cargo-fuzz-2.log` |
| `bazel build //:brotli_decoder //:bench_decode //:decode_many`, after `bazel clean` | Rattle's compiler | 3 targets | succeeds in 95.3 s (a cold build that proves Rattle's standard library too), writes `brotli_decoder.theorem` and the theorems of the two programs, no `.unproved` file; the library alone took 91.4 s in an earlier build of this repository | `brotli-decoder-rattle-2.log`, `brotli-decoder-rattle-1.log` |
| The same comparison with Google's decoder in the program this code was taken from | libbrotlidec | 2,505,472 | 128,606 same bytes, 2,376,866 both refuse, 0 different (measured earlier in the project this code was taken from, not run again here) | |

In the three comparison rows, 1,918 of the "both refuse" inputs unpack to more than the limit on both sides, and in
5,069 this decoder stops at the limit while Google's decoder, which has no limit, refuses the damaged stream later for another
reason ("decoder failed" in 4,624, "not finished" in 445); the tool counts those as "both refuse" and lists them apart.
Of the 2,993 undamaged streams, 2,981 are decoded by both to the same bytes, and the 12 that unpack to more than the
16 MiB limit (six each from two 32 MiB seeds) are refused by both.

### Speed in more detail

The ratio is the speed of this decoder over the speed of libbrotlidec, per input; the table gives the median over a
group of inputs and, in brackets, the range. The inputs are 8 HTML documentation pages from Ubuntu packages
(`/usr/share/doc`), 6 saved web pages, and 4 text files (the GPL-3 text and three files of the Canterbury corpus as
`google/brotli` keeps them). Each is compressed by Google's encoder at quality 5 and at quality 11 (window 22), and its
stream is decoded in a loop by each program. The saved web pages are not in this repository: they belong to their sites.

| Inputs | Quality | Rattle build (proved, O3) | cargo release |
|---|---|---|---|
| 8 documentation pages | 11 | 1.00 (0.97 to 1.07) | 0.88 (0.83 to 0.95) |
| 8 documentation pages | 5 | 0.94 (0.77 to 1.01) | 0.83 (0.70 to 0.87) |
| 6 saved web pages | 11 | 1.01 (0.96 to 1.02) | 0.89 (0.86 to 0.92) |
| 6 saved web pages | 5 | 0.97 (0.76 to 1.03) | 0.83 (0.69 to 0.91) |
| 4 text files | 11 | 0.95 (0.85 to 0.96) | 0.85 (0.78 to 0.88) |
| 4 text files | 5 | 0.90 (0.73 to 0.94) | 0.81 (0.63 to 0.83) |

- The ratio of an input is the median over the five rounds of that round's ratio, as the log prints it; the medians and
  ranges of a group are those of its inputs' ratios.
- The six inputs whose output is under 100,000 bytes (three files, at both qualities) are the slowest relative to
  libbrotlidec: 0.73 to 0.97 (median 0.81) for the Rattle build and 0.63 to 0.86 (median 0.74) for cargo release. For the
  30 inputs of 100,000 bytes or more: 0.85 to 1.07 (median 0.98) and 0.78 to 0.95 (median 0.85).
- The Rattle build ran faster than the cargo release build on all 36 inputs.
- `decompress` allocates and zeroes its output on each call; the C harness has two modes, a buffer allocated once (the
  ratios above) and a new buffer on each call. Against the new-buffer mode (from the MB/s columns of the log) the medians
  are 1.01 (0.73 to 1.56) for the Rattle build and 0.88 (0.66 to 1.34) for cargo release.
- Cargo release with overflow checks on, which has the semantics of the Rattle build (overflow stops the program), runs
  at 0.83 (median; 0.63 to 0.90).
- libbrotlidec decodes these inputs at 488 to 2,205 MB/s of output, the Rattle build at 459 to 2,168 MB/s, cargo release
  at 410 to 1,783 MB/s.
- Other programs were running on other cores during the measurement (load average 12 at the start and 15 at the end, in
  the log). The pinning and the medians reduce that and do not remove it; the range of each ratio over the five rounds is
  in the log.
- The reference is Ubuntu's package, `libbrotlidec.so.1.2.0`, not a build made for this measurement, used through a C
  harness compiled with `gcc -O2`.

### Memory

Peak resident memory of one process that unpacks one file and writes the bytes to `/dev/null` (`ru_maxrss`, median of 5
runs, cargo release build of `examples/unbrotli`; the log is `brotli-decoder-memory-1.txt`, kept by the author, and the
tools to repeat it are `examples/unbrotli.rs` and a six-line C harness around `BrotliDecoderDecompress`). The streams are
made by Google's encoder from Python sources, window 24:

| Unpacked | Packed | this decoder | Google, one call (`BrotliDecoderDecompress`, a buffer of the exact size) | Google, streaming (`brotli -d -c`) |
|---|---|---|---|---|
| 0.1 MB and 1 MB (q5, q11) | 0.02 to 0.2 MB | 8.9 MB | 8.9 MB | 8.9 MB |
| 16 MB (q5) | 3.2 MB | 24.1 MB | 35.4 MB | 19.0 MB |
| 16 MB (q11) | 2.7 MB | 22.9 MB | 34.8 MB | 18.8 MB |
| 128 MB (q5) | 24.1 MB | 170.9 MB | 162.7 MB | 19.8 MB |

Where a caller has the whole stream and wants the whole output, as `decompress` does, this decoder used 0.66 to 0.68 of
the memory of Google's one call at 16 MB (the one call keeps a ring buffer of the window's size beside the output; this
decoder writes straight into the output) and 1.05 of it at 128 MB, where the output and the input dominate. Google's
streaming decoder needs about 19 MB at any size, which this crate cannot do: it has no streaming interface (see Limits).
The Rattle build was not measured for memory, and q11 at 128 MB was not made.

## API

```text
pub fn decompress(input: &[u8], limit: usize) -> Result<Vec<u8>, Error>
```

`decompress` unpacks a whole Brotli stream held in memory. It returns the bytes, or an `Error` for a stream that is not
valid (`Error::message()` says why in words), that is cut short (`is_truncated()`), or that unpacks to more than `limit`
bytes (`exceeds_limit()`); it stops before the output would pass `limit`, so `limit` bounds the memory a small stream can
ask for. A stream of exactly `limit` bytes is unpacked.

Where RFC 7932 leaves a choice to the decoder, `decompress` follows Google's decoder: window bits `0b0010001` (a large
window) are refused; the padding bits before an uncompressed or metadata block and after the last meta-block must be
zero; a meta-block that runs past its length is refused; a block switch in a category of one block type is refused.
Bytes after the end of the stream are refused, as `brotli -d` does (`BrotliDecoderDecompress` accepts them).

```bash
cargo +nightly-2026-08-15 run --release --example unbrotli -- [--limit BYTES] FILE > out      # FILE - reads standard input
```

`unbrotli` exits 0 and writes the bytes, 1 with a message on standard error for a stream it refuses, 2 on a wrong
command line. The default limit is 1 GiB.

## Build and test

```bash
cargo +nightly-2026-08-15 test --release
cargo +nightly-2026-08-15 test            # debug: overflow checks on
cargo +nightly-2026-08-15 run --release --example unbrotli -- tests/data/text.txt@q11-w22-m1.br
```

The one toolchain tried is `nightly-2026-08-15`; the code uses no `#![feature]`, and a stable toolchain was not tried.
There are no dependencies. With Rattle: clone it, put `common --override_module=rattle=/path/to/rattle/rattle` in
`user.bazelrc` (not in git), and run `bazel build //:brotli_decoder`; `//:decode_many` and `//:bench_decode` build the
two programs that the measurements below run. The comparisons need `python3` with the `brotli` module (1.2.0 was used),
and the speed measurement needs `gcc` and `libbrotlidec` with its headers.

## Reproduce

Each command is run from the root of the repository, after the builds it names.

```bash
# The comparison with Google's decoder (5,000,000 inputs, 6 worker processes, about 150 s).
# SEED_FILES: any files; the counts depend on them. The run in the log was given 35 paths, of which 33 were used (the
# other two are over the 2,000,000 bytes that --max-seed allows): 11 HTML documentation pages under /usr/share/doc, 7
# licence texts, one program, three source files and two sample files of this repository, and nine saved web pages;
# they are listed in the header of each log. GOOGLE is a clone of google/brotli.
cargo +nightly-2026-08-15 build --release --example decode_many
python3 -I tools/compare_with_google.py target/release/examples/decode_many out/compare \
    --count 5000000 --seed 1 --workers 6 $(for f in GOOGLE/tests/testdata/*.compressed*; do echo --streams $f; done) SEED_FILES

# The dictionary and the transforms against libbrotlicommon
cargo +nightly-2026-08-15 build --release --example dump_tables
python3 -I tools/compare_tables_with_google.py target/release/examples/dump_tables

# The 45 streams of Google's test directory against their files
cargo +nightly-2026-08-15 build --release --example unbrotli
python3 -I tools/check_known_answers.py target/release/examples/unbrotli GOOGLE/tests/testdata

# Speed: the inputs (LABEL=FILE pairs, each made at quality 5 and 11), the C harness, the run
cargo +nightly-2026-08-15 build --release --example bench_decode
gcc -O2 -o out/bench_google tools/bench_google.c -lbrotlidec
python3 -I tools/make_bench_inputs.py out/bench html-nano=/usr/share/doc/nano/nano.html text-gpl3=/usr/share/common-licenses/GPL-3 ...
python3 -I tools/bench.py --core 20 --rounds 5 --google out/bench_google --google-fresh \
    --program 'cargo release=target/release/examples/bench_decode' out/bench/*.br
# the Rattle build: --program 'Rattle O3 proved=PATH/bazel-bin/bench_decode', after bazel build //:bench_decode

# Bugs planted one at a time (a copy is made in a temporary directory)
python3 -I tools/plant_bugs.py

# The test data, regenerated: the same files as tests/data
python3 -I tools/make_test_data.py out/regen

# cargo-fuzz (10 minutes; the corpus is a copy of the .br files of tests/data; needs cargo-fuzz and its libfuzzer-sys)
mkdir -p fuzz/corpus/decompress && cp tests/data/*.br fuzz/corpus/decompress/
cargo +nightly-2026-08-15 fuzz run decompress -- -max_total_time=600
```

The seed files of the logged comparison are listed in the header of each log; the saved web pages among them and in the
speed measurement are not in this repository, so the exact counts of the comparison rows are those of that machine and
those files. The speed inputs from `/usr/share/doc` depend on the installed packages.

## Limits

- Not supported: streaming (the whole stream and the whole output are in memory: at 128 MB of output Google's streaming
  decoder used 20 MB and this one 171 MB, see Memory), large windows (window bits
  `0b0010001`), custom dictionaries, bytes after the end of the stream.
- `decompress` copies the input once (with 64 zero bytes after it) and holds the output; a stream of 54 bytes unpacks to
  64 MiB, and the process measured 67 MB resident for it (`brotli-decoder-cut-bomb-1.txt`). A caller that does not trust
  its input sets `limit` to the memory it can spend: with `usize::MAX` a small stream can ask for as much as it unpacks to.
- A stream that is cut short is reported when its last meta-block ends, so a cut stream costs the decoding of the
  meta-blocks before the cut and of one more, of at most 16 MiB of output each: the 54-byte stream above, cut at 20 to 40
  bytes, was refused in 0.00 to 0.02 s with 18 to 51 MB resident (`brotli-decoder-cut-bomb-1.txt`).
- That `decompress` never panics and always ends is an argument (in `src/lib.rs`) and the result of the tests, the
  fuzzer and the comparison; with the code in plain Rust, no contracts, Rattle proves memory safety and not that.
- The decoder was compared with one other decoder, Google's, in the version 1.2.0, and fuzzed for the two runs of
  the table; the counts above are those of the inputs named, with the damages named.
- Speed was measured on one machine and one core, with 36 inputs of 35,149 to 1,808,320 bytes of output; no input of a
  few kilobytes was measured. Of the three inputs under 100,000 bytes, at both qualities, the Rattle build ran at 0.73
  to 0.97 times the speed of libbrotlidec and cargo release at 0.63 to 0.86.
- `src/dictionary.rs` (data) and the tables stay whole; every other file is under 340 lines.
- The toolchain tried is `nightly-2026-08-15`, on Linux on x86-64.
- The tests, `tools/` and `fuzz/` need the dependencies they name (the Python module `brotli`, libbrotlidec, cargo-fuzz);
  the crate has none.

## Built with Rattle

[Rattle](https://github.com/anthropics/rattle) is a Rust dialect whose compiler proves memory safety. This code is plain
`.rs`, so what Rattle proves is memory safety, and every `+`, index and cast is a run-time check that stops the program;
no contracts are written for it, so nothing beyond memory safety is proved. `MODULE.bazel` and `BUILD.bazel` build the
library and two programs with Rattle (see "Build and test").

Measured for this repository on 2026-12-20, with Rattle at commit `3237c1496` and its compiler whose SHA-256 is
`f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0`:

- `bazel build //:brotli_decoder //:bench_decode //:decode_many` finished without error in 95.3 s after `bazel clean`
  (a cold build, which includes proving Rattle's own standard library), and wrote `brotli_decoder.theorem` and the
  theorems of the two programs, with no `.unproved` file (`brotli-decoder-rattle-2.log`). The library alone took 91.4 s
  in an earlier build of this repository (`brotli-decoder-rattle-1.log`).
- Two programs built by Rattle from this code were run: `decode_many` gave the counts of the comparison rows of
  "Measured" on 5,000,000 inputs, and `bench_decode` gave the speeds of the Rattle build in "Speed in more detail".

## Origin and licences

The code is MIT ([LICENSE](LICENSE)). It was taken from a program of the author's (a web reader written in Rattle),
where it had been written from RFC 7932 and by reading Google's decoder; [CHANGES.md](CHANGES.md) lists what is different
here and how each change was checked. It follows `c/dec` of [google/brotli](https://github.com/google/brotli) (MIT,
Copyright (c) 2009, 2010, 2013-2016 by the Brotli Authors, [LICENSE-BROTLI](LICENSE-BROTLI)) where its files say so: the
construction of the code tables, the insert-and-copy and distance tables, and the literal context as two lookups.
The static dictionary, the transforms and the context tables are those of RFC 7932 (Appendices A and B and section 7.1);
[NOTICE.md](NOTICE.md) says under which terms. The bit reader that loads 8 bytes at a time follows ideas read in
Fabian Giesen's articles and in libdeflate; no code of theirs is in this repository.

## Sources

- RFC 7932, "Brotli Compressed Data Format": https://www.rfc-editor.org/rfc/rfc7932
- google/brotli, `c/dec` and `c/common`, commit `717514a6`: https://github.com/google/brotli
- Fabian Giesen, "Reading bits in far too many ways", parts 1 to 3: https://fgiesen.wordpress.com/2018/02/19/reading-bits-in-far-too-many-ways-part-1/
- libdeflate, `lib/decompress_template.h`: https://github.com/ebiggers/libdeflate
- Rattle: https://github.com/anthropics/rattle
