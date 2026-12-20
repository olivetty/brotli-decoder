#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Makes the Brotli files that tools/bench.py measures: for each file given, a stream at quality 5 and one at quality 11
(window 22 bits, the default), made by Google's encoder (the Python `brotli` module).

    python3 -I tools/make_bench_inputs.py OUT_DIR LABEL=FILE...

Each stream is written as OUT_DIR/LABEL.q5.br and OUT_DIR/LABEL.q11.br. The label is the name that the results carry:
use one that says what the file is, and nothing that the file's origin should keep private.
"""
import os
import sys

import brotli


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for arg in sys.argv[2:]:
        label, path = arg.split('=', 1)
        data = open(path, 'rb').read()
        for q in (5, 11):
            packed = brotli.compress(data, quality=q, lgwin=22)
            with open(os.path.join(out, '%s.q%d.br' % (label, q)), 'wb') as f:
                f.write(packed)
            print('%s.q%d.br: %d bytes from %d' % (label, q, len(packed), len(data)))


if __name__ == '__main__':
    main()
