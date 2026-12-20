// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

// The speed of Google's decoder (libbrotlidec) on Brotli files, as examples/bench_decode.rs measures this crate's:
// the same files, the same samples, the same line of output.
//
//     gcc -O2 -o out/bench_google tools/bench_google.c -lbrotlidec
//     out/bench_google [--fresh] FILE...
//
// For each file it unpacks the stream over and over with BrotliDecoderDecompress, in 8 samples of enough calls to last
// about 40 ms, drops the first sample, and prints `NAME PACKED_BYTES UNPACKED_BYTES MEDIAN_NS_PER_CALL CALLS_PER_SAMPLE`,
// where the median is over the other 7. By default the output goes to a buffer that is allocated once (what a caller
// that unpacks many streams does); with --fresh, each call has a buffer from calloc, freed after it (what the Rust
// `decompress` does: it allocates and zeroes its output on each call).

#include <brotli/decode.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define SAMPLES 8
#define SAMPLE_NS 40000000ULL

static uint64_t now_ns(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000000ULL + (uint64_t)t.tv_nsec;
}

static uint8_t *read_file(const char *name, size_t *len) {
    FILE *f = fopen(name, "rb");
    if (!f) return NULL;
    fseek(f, 0, SEEK_END);
    long n = ftell(f);
    fseek(f, 0, SEEK_SET);
    uint8_t *buf = malloc(n ? (size_t)n : 1);
    if (!buf || fread(buf, 1, (size_t)n, f) != (size_t)n) return NULL;
    fclose(f);
    *len = (size_t)n;
    return buf;
}

static int cmp(const void *a, const void *b) {
    uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
    return x < y ? -1 : x > y;
}

int main(int argc, char **argv) {
    int fresh = 0, first = 1;
    if (argc > 1 && strcmp(argv[1], "--fresh") == 0) fresh = first = 2;
    volatile uint64_t sink = 0;
    for (int a = first; a < argc; a++) {
        size_t packed_len;
        uint8_t *packed = read_file(argv[a], &packed_len);
        if (!packed) { fprintf(stderr, "bench_google: %s: cannot read\n", argv[a]); return 2; }
        // The size of the output: unpack once into a buffer that is large enough.
        size_t cap = 1 << 28, unpacked = cap;
        uint8_t *big = malloc(cap);
        if (BrotliDecoderDecompress(packed_len, packed, &unpacked, big) != BROTLI_DECODER_RESULT_SUCCESS) {
            fprintf(stderr, "bench_google: %s: not a stream\n", argv[a]);
            return 1;
        }
        free(big);
        uint8_t *once = malloc(unpacked ? unpacked : 1);
        size_t calls_n = 0;
        uint64_t t = now_ns();
        for (int i = 0; i < 3; i++) {
            size_t n = unpacked;
            uint8_t *out = fresh ? calloc(unpacked ? unpacked : 1, 1) : once;
            BrotliDecoderDecompress(packed_len, packed, &n, out);
            sink += n;
            if (fresh) free(out);
        }
        uint64_t one = (now_ns() - t) / 3 + 1;
        calls_n = one >= SAMPLE_NS ? 1 : SAMPLE_NS / one;
        uint64_t per_call[SAMPLES];
        for (int s = 0; s < SAMPLES; s++) {
            t = now_ns();
            for (size_t i = 0; i < calls_n; i++) {
                size_t n = unpacked;
                uint8_t *out = fresh ? calloc(unpacked ? unpacked : 1, 1) : once;
                BrotliDecoderDecompress(packed_len, packed, &n, out);
                sink += n + (n ? out[n / 2] : 0);
                if (fresh) free(out);
            }
            per_call[s] = (now_ns() - t) / calls_n;
        }
        qsort(per_call + 1, SAMPLES - 1, sizeof(uint64_t), cmp);
        printf("%s %zu %zu %llu %zu\n", argv[a], packed_len, unpacked, (unsigned long long)per_call[1 + (SAMPLES - 1) / 2], calls_n);
        free(once);
        free(packed);
    }
    if (sink == 1) fprintf(stderr, "bench_google: (the sum was 1)\n");
    return 0;
}
