#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Runs the bench programs of this crate and of Google's decoder on the same Brotli files, pinned to one core, and prints
the speed of each in MB/s of output and the ratio to Google's.

    python3 -I tools/bench.py --core 20 --rounds 3 --google out/bench_google \\
        --program 'cargo release=target/release/examples/bench_decode' \\
        --program 'Rattle O3=bazel-bin/bench_decode' FILE.br...

`--google` is `bench_google` built from tools/bench_google.c (add `--google-fresh` to also run it with a new output
buffer for each call, which is what `decompress` does); each `--program NAME=PATH` is a build of
examples/bench_decode.rs. Every program is started as `taskset -c CORE PROGRAM FILE...`, once per round, in turn (Google's,
then each of ours, then again), so that a change in the machine's load falls on all of them. Each run prints, for each
file, the median of 7 samples of the time of one call (see the programs); the table has the median of the rounds. The
speed is the unpacked size over that time; the ratio is ours over Google's (above 1 is faster than Google's).
"""
import collections
import statistics
import subprocess
import sys


def run(core, program, files):
    p = subprocess.run(['taskset', '-c', str(core), program] + files, capture_output=True, text=True, check=True)
    out = {}
    for line in p.stdout.splitlines():
        name, packed, unpacked, ns, calls = line.rsplit(' ', 4)
        out[name] = (int(packed), int(unpacked), int(ns))
    return out


def main():
    argv = sys.argv[1:]
    core, rounds, google, fresh, programs, files = None, 3, None, False, [], []
    while argv:
        a = argv.pop(0)
        if a == '--core':
            core = int(argv.pop(0))
        elif a == '--rounds':
            rounds = int(argv.pop(0))
        elif a == '--google':
            google = argv.pop(0)
        elif a == '--google-fresh':
            fresh = True
        elif a == '--program':
            name, path = argv.pop(0).split('=', 1)
            programs.append((name, [path]))
        else:
            files.append(a)
    if core is None or not google or not programs or not files:
        sys.exit(__doc__)
    contenders = [('Google (buffer allocated once)', [google])]
    if fresh:
        contenders.append(('Google (new buffer each call)', [google, '--fresh']))
    contenders += programs
    times = collections.defaultdict(list)   # (contender, file) -> the median of each round
    sizes = {}
    for r in range(rounds):
        for name, cmd in contenders:
            result = run(core, cmd[0], cmd[1:] + files) if len(cmd) > 1 and cmd[1] == '--fresh' else run(core, cmd[0], files)
            for f, (packed, unpacked, ns) in result.items():
                times[(name, f)].append(ns)
                if sizes.setdefault(f, (packed, unpacked)) != (packed, unpacked):
                    sys.exit('%s: %s unpacks %s to %d bytes, the others to %d' % (sys.argv[0], name, f, unpacked, sizes[f][1]))
    names = [n for n, _ in contenders]
    print('core %d, %d rounds; MB/s of output: the median over the rounds of the median of 7 samples. ratio = speed over the speed of %s'
          % (core, rounds, names[0]))
    print('(the range of the ratio over the rounds is in brackets)')
    print('%-24s %9s %9s' % ('file', 'packed', 'unpacked') + ''.join(' | %-36s' % n for n in names))
    for f in files:
        packed, unpacked = sizes[f]
        base = times[(names[0], f)]
        cells = []
        for n in names:
            t = times[(n, f)]
            ratios = [b / x for b, x in zip(base, t)]
            cells.append('%7.0f MB/s %5.2f [%4.2f-%4.2f]' % (unpacked / statistics.median(t) * 1000, statistics.median(ratios), min(ratios), max(ratios)))
        print('%-24s %9d %9d' % (f.split('/')[-1], packed, unpacked) + ''.join(' | %-36s' % c for c in cells))


if __name__ == '__main__':
    main()
