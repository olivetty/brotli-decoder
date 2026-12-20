#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Makes the files of tests/data: four sample files, generated here from fixed seeds (no text of anyone's), and Brotli
streams of them made by Google's encoder (the Python `brotli` module, which wraps the same C code as the `brotli`
tool) at several qualities, windows and modes.

    python3 -I tools/make_test_data.py tests/data

The samples are: `text.txt` (sentences of common English words, which the encoder finds in its static dictionary, with
capitals and punctuation), `page.html` (a page of generic markup, with a style and a script), `mixed.bin` (runs,
repeated records, random bytes, and words in Cyrillic, Greek, Devanagari and CJK), and `random.bin` (random bytes,
which no encoder can shrink, so every stream of it holds an uncompressed meta-block). Streams are named
`SAMPLE@TAG.br`. `text.txt@multi-q5.br` and `text.txt@multi-q11.br` are made in pieces with a flush after each, which
gives several meta-blocks and empty metadata blocks. `zeros-64MiB@q11-w24.br` is 64 MiB of zero bytes, which
the encoder turns into a few dozen bytes: the sample is not stored, the test makes it.

The Brotli module must be the one that this was run with: 1.2.0. Another encoder version gives other streams (all
valid), and the tests still pass; only `git diff` of tests/data shows it.
"""
import os
import random
import sys

import brotli

WORDS = ("the of and to in is that for it as was with be by on not he this are or his from at which but have an had "
         "they you were their one all we can her has there been if more when will would who so no she other its may "
         "these two like him into time has look more write go see number way could people my than first water been "
         "call who oil now find long down day did get come made may part over new sound take only little work know "
         "place year live me back give most very after thing our just name good sentence man think say great where "
         "help through much before line right too mean old any same tell boy follow came want show also around form "
         "three small set put end does another well large must big even such because turn here why ask went men read "
         "need land different home us move try kind hand picture again change off play spell air away animal house "
         "point page letter mother answer found study still learn should world high every near add food between own "
         "below country plant last school father keep tree never start city earth eyes light thought head under story "
         "saw left don't few while along might close something seem next hard open example begin life always those "
         "both paper together got group often run important until children side feet car mile night walk white sea "
         "began grow took river four carry state once book hear stop without second later miss idea enough eat face "
         "watch far country real almost let above girl sometimes mountain cut young talk soon list song being leave "
         "family it's body music color stand sun questions fish area mark dog horse birds problem complete room knew "
         "since ever piece told usually friends easy heard order red door sure become top ship across today during "
         "short better best however low hours black products happened whole measure remember early waves reached "
         "listen wind rock space covered fast several hold himself toward five step morning passed vowel true hundred "
         "against pattern numeral table north slowly money map farm pulled draw voice seen cold cried plan notice "
         "south sing war ground fall king town I'll unit figure certain field travel wood fire upon").split()

SAMPLES_OTHER_SCRIPTS = [
    "привет мир это пример текста для проверки словаря и контекстов",
    "γειά σου κόσμε αυτό είναι ένα παράδειγμα κειμένου για δοκιμή",
    "नमस्ते दुनिया यह परीक्षण के लिए एक उदाहरण पाठ है",
    "你好世界这是一个用于测试的示例文本",
    "こんにちは世界これはテスト用のサンプルテキストです",
]


def text(r, size):
    out = []
    n = 0
    while n < size:
        words = [r.choice(WORDS) for _ in range(r.randrange(5, 18))]
        words[0] = words[0].capitalize()
        s = ' '.join(words) + r.choice(('.', '.', '.', '?', '!', ';'))
        if r.random() < 0.1:
            s += '\n\n'
        else:
            s += ' '
        out.append(s)
        n += len(s)
    return ''.join(out).encode()[:size]


def page(r, size):
    head = ('<!DOCTYPE html>\n<html lang="en">\n<head>\n<meta charset="utf-8">\n<title>Example page</title>\n'
            '<meta name="viewport" content="width=device-width, initial-scale=1">\n'
            '<link rel="stylesheet" href="/static/style.css">\n<style>\nbody { margin: 0; font-family: sans-serif; }\n'
            '.card { border: 1px solid #ccc; padding: 8px; }\n.nav a { color: #036; text-decoration: none; }\n</style>\n'
            '<script>\nwindow.dataLayer = window.dataLayer || [];\nfunction track(e) { dataLayer.push({event: e}); }\n'
            '</script>\n</head>\n<body>\n<header class="nav">\n')
    out = [head]
    for i in range(12):
        out.append('<a href="/section/%d">%s</a>\n' % (i, r.choice(WORDS).capitalize()))
    out.append('</header>\n<main>\n')
    n = len(out[0])
    while n < size:
        title = ' '.join(r.choice(WORDS) for _ in range(r.randrange(2, 6))).capitalize()
        body = text(r, r.randrange(80, 400)).decode()
        item = ('<article class="card" id="a%d">\n<h2><a href="https://example.com/items/%d?ref=home">%s</a></h2>\n'
                '<p>%s</p>\n<ul>\n%s</ul>\n<button onclick="track(\'open-%d\')" class="btn btn-primary">Open</button>\n'
                '</article>\n') % (r.randrange(10 ** 5), r.randrange(10 ** 6), title, body,
                                   ''.join('<li><span class="tag">%s</span></li>\n' % r.choice(WORDS) for _ in range(r.randrange(2, 6))),
                                   r.randrange(100))
        out.append(item)
        n += len(item)
    out.append('</main>\n<footer><p>&copy; 2026 Example. All rights reserved.</p></footer>\n</body>\n</html>\n')
    return ''.join(out).encode()[:size]


def mixed(r, size):
    out = bytearray()
    while len(out) < size:
        kind = r.randrange(5)
        if kind == 0:
            out += bytes([r.getrandbits(8)]) * r.randrange(1, 300)
        elif kind == 1:
            rec = bytes(r.getrandbits(8) for _ in range(r.randrange(4, 24)))
            out += rec * r.randrange(2, 40)
        elif kind == 2:
            out += bytes(r.getrandbits(8) for _ in range(r.randrange(1, 200)))
        elif kind == 3:
            out += (r.choice(SAMPLES_OTHER_SCRIPTS) + '\n').encode() * r.randrange(1, 4)
        else:
            out += bytes(((i * 7 + r.randrange(3)) & 255) for i in range(r.randrange(10, 120)))
    return bytes(out[:size])


def write(path, data):
    with open(path, 'wb') as f:
        f.write(data)


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    r = random.Random(20261220)
    samples = {
        'text.txt': text(r, 24000),
        'page.html': page(r, 32000),
        'mixed.bin': mixed(r, 24000),
        'random.bin': bytes(r.getrandbits(8) for _ in range(4000)),
    }
    # (quality, window bits, mode) for each stream.
    settings = [(0, 16, 0), (1, 10, 0), (2, 22, 1), (4, 18, 1), (5, 22, 1), (6, 24, 0), (9, 22, 0), (10, 24, 2),
                (11, 22, 1), (11, 10, 0), (11, 24, 1)]
    for name, data in samples.items():
        write(os.path.join(out, name), data)
        for q, w, mode in settings:
            tag = 'q%d-w%d-m%d' % (q, w, mode)
            write(os.path.join(out, '%s@%s.br' % (name, tag)), brotli.compress(data, quality=q, lgwin=w, mode=mode))
    # Several meta-blocks: pieces with a flush after each.
    data = samples['text.txt']
    for q in (5, 11):
        c = brotli.Compressor(quality=q, lgwin=18)
        stream = b''
        for i in range(0, len(data), 5000):
            stream += c.process(data[i:i + 5000]) + c.flush()
        stream += c.finish()
        write(os.path.join(out, 'text.txt@multi-q%d.br' % q), stream)
    write(os.path.join(out, 'zeros-64MiB@q11-w24.br'), brotli.compress(bytes(1 << 26), quality=11, lgwin=24))


if __name__ == '__main__':
    main()
