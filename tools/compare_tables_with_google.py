#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Compares this crate's static dictionary and its 121 transforms with Google's, byte by byte.

    cargo build --release --example dump_tables
    python3 -I tools/compare_tables_with_google.py target/release/examples/dump_tables

It runs the example, which writes the dictionary and the 121 transforms of each of its 13,504 words (1,633,984
outputs), and asks libbrotlicommon, through ctypes, for the same: `BrotliGetDictionary` (the bytes, the number of
words of each length, where each length starts) and `BrotliTransformDictionaryWord` for every word and transform. The
library is the one that the `brotli` Python module uses (libbrotlicommon.so.1, found by ctypes; set LIBBROTLICOMMON to
a path to use another). Exit status 0 when every byte is the same.
"""
import ctypes
import ctypes.util
import os
import struct
import subprocess
import sys


class Dictionary(ctypes.Structure):
    _fields_ = [('size_bits_by_length', ctypes.c_uint8 * 32), ('offsets_by_length', ctypes.c_uint32 * 32),
                ('data_size', ctypes.c_size_t), ('data', ctypes.POINTER(ctypes.c_uint8))]


def main():
    path = os.environ.get('LIBBROTLICOMMON') or ctypes.util.find_library('brotlicommon') or 'libbrotlicommon.so.1'
    lib = ctypes.CDLL(path)
    lib.BrotliGetDictionary.restype = ctypes.POINTER(Dictionary)
    lib.BrotliGetTransforms.restype = ctypes.c_void_p
    lib.BrotliTransformDictionaryWord.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int, ctypes.c_void_p, ctypes.c_int]
    lib.BrotliTransformDictionaryWord.restype = ctypes.c_int
    google = lib.BrotliGetDictionary().contents
    transforms = lib.BrotliGetTransforms()

    data = subprocess.run([sys.argv[1]], capture_output=True, check=True).stdout
    bits, offsets = list(data[:25]), list(struct.unpack('<25I', data[25:125]))
    ours = data[125:125 + google.data_size]
    pos = 125 + google.data_size
    theirs = ctypes.string_at(google.data, google.data_size)
    problems = 0

    def check(ok, what):
        nonlocal problems
        if not ok:
            problems += 1
            print('DIFFERENT:', what)

    print('dictionary: %d bytes here, %d in Google\'s' % (len(ours), google.data_size))
    check(len(ours) == google.data_size and ours == theirs, 'the bytes of the dictionary')
    for n in range(4, 25):
        check(bits[n] == google.size_bits_by_length[n], 'size bits of length %d' % n)
        check(offsets[n] == google.offsets_by_length[n], 'offset of length %d' % n)
    out = ctypes.create_string_buffer(256)
    count = 0
    for n in range(4, 25):
        for w in range(1 << bits[n]):
            word = theirs[offsets[n] + w * n:offsets[n] + (w + 1) * n]
            for t in range(121):
                m = lib.BrotliTransformDictionaryWord(out, word, n, transforms, t)
                size = data[pos]
                made = data[pos + 1:pos + 1 + size]
                pos += 1 + size
                count += 1
                if made != out.raw[:m] or size != m:
                    problems += 1
                    if problems < 20:
                        print('DIFFERENT: word %r (length %d, number %d), transform %d: %r here, %r in Google\'s'
                              % (word, n, w, t, made, out.raw[:m]))
    check(pos == len(data), 'the example wrote %d bytes more than expected' % (len(data) - pos))
    print('%d words transformed %d times each: %d outputs compared' % (count // 121, 121, count))
    print('%d differences' % problems)
    sys.exit(1 if problems else 0)


if __name__ == '__main__':
    main()
