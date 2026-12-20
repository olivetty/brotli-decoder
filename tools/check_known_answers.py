#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Unpacks the test files of Google's decoder with this crate's `unbrotli` example and compares with the files that
Google's repository keeps as their expected output.

    cargo build --release --example unbrotli
    python3 -I tools/check_known_answers.py target/release/examples/unbrotli PATH/TO/google-brotli/tests/testdata

In that directory, every file named `NAME.compressed` or `NAME.compressed.NN` is a Brotli stream, and `NAME` is what it
unpacks to. Prints one line for each stream that does not give its file, and the counts. Exit status 0 when all do.
The test files are not part of this repository.
"""
import os
import subprocess
import sys


def main():
    binary, directory = sys.argv[1], sys.argv[2]
    good = bad = 0
    for name in sorted(os.listdir(directory)):
        stem, dot, rest = name.partition('.compressed')
        if not dot:
            continue
        expected_path = os.path.join(directory, stem)
        if not os.path.isfile(expected_path):
            print('no expected output for', name)
            bad += 1
            continue
        p = subprocess.run([binary, os.path.join(directory, name)], capture_output=True)
        if p.returncode == 0 and p.stdout == open(expected_path, 'rb').read():
            good += 1
        else:
            bad += 1
            print('DIFFERENT:', name, 'status', p.returncode, p.stderr.decode(errors='replace').strip())
    print('%d streams unpack to their files, %d do not' % (good, bad))
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
