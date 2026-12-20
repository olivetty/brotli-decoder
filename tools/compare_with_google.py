#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Compares this crate's decoder with Google's on the same inputs, and counts how they differ.

    cargo build --release --example decode_many
    python3 -I tools/compare_with_google.py target/release/examples/decode_many OUT_DIR [options] [SEED_FILE_OR_DIR...]

An option `--streams FILE_OR_DIR` (it may be given again) adds files that are Brotli streams already, such as the test
files of another decoder, to the undamaged streams, and so to the pool that the damaged ones are made from.

Google's decoder is the one in the Python `brotli` module (libbrotlidec, the same C code as the `brotli` tool). The
inputs are made from fixed seeds, so a run with the same options and the same module version is the same run:

  1. Seed files: some generated here (empty, one byte, zeros, random bytes, runs, generated English-like text,
     generated HTML, mixed binary) and the files and directories given on the command line (every regular file up to
     --max-seed bytes; of a large file, the start and two slices of random size and place).
  2. Streams of the seeds made by Google's encoder at every quality (0 to 11), over windows of 10, 16, 22 and 24 bits
     (fewer qualities for seeds over 100,000 bytes), with the modes generic, text and font in turn.
  3. Those streams damaged, in 1 to 6 steps each: a bit flipped, a bit flipped in the first 64 bytes, cut short, bytes
     inserted, bytes deleted, a byte overwritten, a piece of another stream spliced on, a piece copied twice, garbage
     appended.

Two seeds of 32 MiB (zeros, and a repeated 7-byte word) are made into six streams each, from a few dozen bytes to about
15 KiB, so that some inputs unpack to more than the default limit.

The first inputs are the undamaged streams (those of item 2, and those given with --streams); the rest are damaged. Each input goes to Google's decoder and,
through a pipe, to `decode_many` (this crate's decoder; the limit on the output is --limit, 16 MiB unless changed).
Every input falls in exactly one of these, and the counts of all of them are printed:

  same bytes                  both decode it, to the same bytes
  both refuse                 both refuse it
  we refuse, Google decodes   this crate refuses what Google decodes (not because of the limit)
  we decode, Google refuses   this crate decodes what Google refuses
  different bytes             both decode it, to different bytes

Two more, which must be 0: this crate's decoder crashed, or did not answer in 30 seconds. An input whose output is
more than the limit on both sides is counted in "both refuse", and the line "of which, over the limit on both sides"
says how many. An input that this crate refuses at the limit (its meta-block header says too much) while Google's
decoder, which has no limit, refuses it for another reason further on ("decoder failed", or "not finished" for a stream
that is cut) is counted in "both refuse" too, and listed apart as "stops at the limit on one side only": it is not a
difference in what the two decode. A few examples of each input that falls in one of the last five categories are saved
in OUT_DIR/CATEGORY/ with the two answers. The exit status is 0 when those five are all 0.

Options: --count N (inputs; default 1,600,000), --seed S (default 1), --workers W (processes; default 6),
--limit BYTES, --max-seed BYTES (default 2,000,000), --streams FILE_OR_DIR.
"""
import collections
import hashlib
import multiprocessing
import os
import random
import resource
import select
import struct
import subprocess
import sys
import time

import brotli

EOF = object()  # what `Ours.read` gives when the process has closed its output
STREAMS = []    # the streams made by the encoder: set before the workers fork, so that they all have them

WORDS = ('the of and to in is that for it as was with be by on not this are or from at which but have an had they '
         'you were their one all we can her has there been if more when will would who so no she other its may these '
         'two like him into time look write see number way could people my than first water call find long down day '
         'did get come made part over new sound take only little work know place year live back give most very after '
         'thing our name good sentence man think say great where help through much before line right too mean old '
         'any same tell boy follow came want show also around form three small set put end does another well large '
         'must big even such because turn here why ask went read need land different home move try kind hand picture '
         'again change play spell air away animal house point page letter mother answer found study still learn '
         'should world high every near add food between own below country plant last school father keep tree never '
         'start city earth light thought head under story left few while along might close something seem next hard '
         'open example begin life always those both paper together group often run important until children side '
         'feet car mile night walk white sea began grow took river four carry state once book hear stop without '
         'second later miss idea enough eat face watch far real almost let above girl sometimes mountain cut young '
         'talk soon list song being leave family body music color stand sun question fish area mark dog horse bird '
         'problem complete room knew since ever piece told usually friends easy heard order red door sure become top '
         'ship across today during short better best however low hours black product happened whole measure '
         'remember early wave reached listen wind rock space covered fast several hold himself toward five step '
         'morning passed vowel true hundred against pattern table north slowly money map farm pulled draw voice seen '
         'cold cried plan notice south sing war ground fall king town unit figure certain field travel wood fire '
         'upon').split()


def gen_text(r, size):
    out, n = [], 0
    while n < size:
        words = [r.choice(WORDS) for _ in range(r.randrange(5, 18))]
        words[0] = words[0].capitalize()
        s = ' '.join(words) + r.choice('..!?;') + ('\n\n' if r.random() < 0.1 else ' ')
        out.append(s)
        n += len(s)
    return ''.join(out).encode()[:size]


def gen_html(r, size):
    out = ['<!DOCTYPE html>\n<html lang="en">\n<head>\n<meta charset="utf-8">\n<title>Example</title>\n'
           '<style>\nbody { margin: 0; }\n.card { border: 1px solid #ccc; }\n</style>\n</head>\n<body>\n']
    n = len(out[0])
    while n < size:
        item = ('<div class="card" id="c%d">\n<h2><a href="https://example.com/p/%d">%s</a></h2>\n<p>%s</p>\n'
                '<ul>\n%s</ul>\n</div>\n') % (
            r.randrange(10 ** 5), r.randrange(10 ** 6), ' '.join(r.choice(WORDS) for _ in range(r.randrange(2, 6))),
            gen_text(r, r.randrange(60, 300)).decode(),
            ''.join('<li class="tag">%s</li>\n' % r.choice(WORDS) for _ in range(r.randrange(2, 7))))
        out.append(item)
        n += len(item)
    return ''.join(out).encode()[:size]


def gen_mixed(r, size):
    out = bytearray()
    scripts = ['привет мир это пример текста', 'γειά σου κόσμε αυτό είναι δοκιμή', 'नमस्ते दुनिया यह एक उदाहरण है',
               '你好世界这是一个示例文本', 'こんにちは世界これはサンプルです']
    while len(out) < size:
        kind = r.randrange(5)
        if kind == 0:
            out += bytes([r.getrandbits(8)]) * r.randrange(1, 300)
        elif kind == 1:
            out += bytes(r.getrandbits(8) for _ in range(r.randrange(4, 24))) * r.randrange(2, 40)
        elif kind == 2:
            out += bytes(r.getrandbits(8) for _ in range(r.randrange(1, 200)))
        elif kind == 3:
            out += (r.choice(scripts) + '\n').encode() * r.randrange(1, 4)
        else:
            out += bytes(((i * 7 + r.randrange(3)) & 255) for i in range(r.randrange(10, 120)))
    return bytes(out[:size])


def seed_inputs(paths, max_seed):
    """The files that the streams are made from: generated ones, then the ones named on the command line."""
    r = random.Random(1)
    seeds = [b'', b'a', b'ab', bytes(1), bytes(70000), bytes(r.getrandbits(8) for _ in range(5000)),
             bytes(r.getrandbits(8) for _ in range(70000)), b'abc' * 40000, bytes(r.choice(b'ab ') for _ in range(100000)),
             gen_text(r, 3000), gen_text(r, 40000), gen_text(r, 150000), gen_html(r, 6000), gen_html(r, 60000),
             gen_mixed(r, 3000), gen_mixed(r, 50000)]
    files = []
    for p in paths:
        if os.path.isdir(p):
            for dirpath, _, names in sorted(os.walk(p)):
                files += [os.path.join(dirpath, n) for n in sorted(names)]
        else:
            files.append(p)
    used = 0
    for path in files:
        try:
            if not os.path.isfile(path) or os.path.getsize(path) > max_seed or os.path.getsize(path) == 0:
                continue
            with open(path, 'rb') as f:
                data = f.read()
        except OSError:
            continue
        used += 1
        if len(data) > 150000:
            seeds.append(data[:150000])
            for _ in range(2):
                n = r.randrange(1000, 60000)
                at = r.randrange(len(data) - n)
                seeds.append(data[at:at + n])
        else:
            seeds.append(data)
    return seeds, used


def made_streams(seeds):
    """Streams of the seeds from Google's encoder: every quality, windows of 10, 16, 22 and 24 bits."""
    out = []
    modes = (brotli.MODE_GENERIC, brotli.MODE_TEXT, brotli.MODE_FONT)
    for i, data in enumerate(seeds):
        qualities = range(12) if len(data) <= 100000 else (0, 1, 3, 5, 7, 9, 11)
        for q in qualities:
            for w in (10, 16, 22, 24):
                out.append(brotli.compress(data, mode=modes[(q + w + i) % 3], quality=q, lgwin=w))
    # Two streams that unpack to 32 MiB, twice the limit of a run that does not change it: the limit is reached.
    for data in (bytes(1 << 25), (b'abcdefg' * (1 << 22))[:1 << 25]):
        for q in (1, 5, 11):
            for w in (16, 24):
                out.append(brotli.compress(data, quality=q, lgwin=w))
    return out


def given_streams(paths):
    """Files that are Brotli streams already (every regular file of a directory, or a file), up to 4 MiB each."""
    out = []
    for p in paths:
        names = [os.path.join(p, n) for n in sorted(os.listdir(p))] if os.path.isdir(p) else [p]
        for path in names:
            if os.path.isfile(path) and os.path.getsize(path) <= 4 << 20:
                with open(path, 'rb') as f:
                    out.append(f.read())
    return out


def mutate(data, others, r):
    data = bytearray(data)
    for _ in range(r.choice((1, 1, 1, 2, 3, 6))):
        n = len(data)
        how = r.randrange(9)
        if n == 0 or how == 0:
            data += bytes(r.getrandbits(8) for _ in range(r.randrange(1, 40)))      # garbage appended
        elif how == 1:
            i = r.randrange(n)
            data[i] ^= 1 << r.randrange(8)                                          # a bit flipped
        elif how == 2:
            del data[r.randrange(n):]                                               # cut short
        elif how == 3:
            i = r.randrange(n)
            data[i:i] = bytes(r.getrandbits(8) for _ in range(r.randrange(1, 8)))   # bytes inserted
        elif how == 4:
            i = r.randrange(n)
            del data[i:i + r.randrange(1, 16)]                                      # bytes deleted
        elif how == 5:
            data[r.randrange(n)] = r.getrandbits(8)                                 # a byte overwritten
        elif how == 6:
            other = r.choice(others)                                                # spliced with another stream
            if other:
                i, j = r.randrange(n), r.randrange(len(other))
                data[i:] = other[j:j + r.randrange(1, 4096)]
        elif how == 7:
            i = r.randrange(n)
            data[i:i] = data[i:i + r.randrange(1, 64)]                              # a piece copied twice
        else:
            data[r.randrange(min(n, 64))] ^= 1 << r.randrange(8)                    # a bit flipped near the start
    return bytes(data)


def google(data, limit):
    d = brotli.Decompressor()
    try:
        out = d.process(data, output_buffer_limit=limit + 1)
    except brotli.error as e:
        return 'refused', str(e)
    if len(out) > limit:
        return 'over', b''
    if not d.is_finished():
        return 'refused', 'not finished'
    return 'ok', out


class Ours:
    """The decoder of this crate, in a process of its own that answers one input after the other."""

    def __init__(self, binary, limit, name):
        self.binary, self.limit = binary, str(limit)
        self.stderr_path = name
        self.start()

    def start(self):
        self.err = open(self.stderr_path, 'wb')
        self.p = subprocess.Popen([self.binary, self.limit], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=self.err, preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_CORE, (0, 0)))
        self.out = self.p.stdout.fileno()

    def read(self, n, deadline):
        got = bytearray()
        while len(got) < n:
            left = deadline - time.time()
            if left <= 0 or not select.select([self.out], [], [], left)[0]:
                return None
            chunk = os.read(self.out, min(n - len(got), 1 << 20))
            if not chunk:
                return EOF
            got += chunk
        return bytes(got)

    def decode(self, data):
        try:
            self.p.stdin.write(struct.pack('<I', len(data)) + data)
            self.p.stdin.flush()
        except BrokenPipeError:
            return self.died('crash')
        deadline = time.time() + 30
        head = self.read(5, deadline)
        if head is None:
            return self.died('hang')
        if head is EOF:
            return self.died('crash')
        status, n = head[0], struct.unpack('<I', head[1:])[0]
        body = self.read(n, deadline) if n else b''
        if body is None:
            return self.died('hang')
        if body is EOF:
            return self.died('crash')
        return ('ok', body) if status == 0 else ('over' if status == 2 else 'refused', body.decode('latin-1'))

    def died(self, how):
        self.p.kill()
        self.p.wait()
        self.err.close()
        message = open(self.stderr_path, 'rb').read().decode('latin-1').strip()[-300:]
        self.start()
        return how, message


def classify(mine, theirs):
    """The category of an input, from the answers of this crate and of Google's."""
    if mine[0] in ('crash', 'hang'):
        return mine[0]
    if mine[0] == 'ok' and theirs[0] == 'ok':
        return 'same bytes' if mine[1] == theirs[1] else 'different bytes'
    if mine[0] == 'ok':
        return 'we decode, Google refuses'
    if theirs[0] == 'ok':
        return 'we refuse, Google decodes'
    return 'both refuse'


KEEP = ('we refuse, Google decodes', 'we decode, Google refuses', 'different bytes', 'crash', 'hang')


def work(args):
    (binary, out_dir, first, last, seed, limit, worker) = args
    streams = STREAMS
    work_dir = os.path.join(out_dir, 'work')
    os.makedirs(work_dir, exist_ok=True)
    ours = Ours(binary, limit, os.path.join(work_dir, 'stderr-%d' % worker))
    counts = collections.Counter()
    reasons = collections.Counter()
    for n in range(first, last):
        r = random.Random(seed * 1000003 + n)
        data = streams[n] if n < len(streams) else mutate(r.choice(streams), streams, r)
        mine, theirs = ours.decode(data), google(data, limit)
        category = classify(mine, theirs)
        counts[category] += 1
        if n < len(streams):
            counts['(undamaged) ' + category] += 1
        if category == 'both refuse' and mine[0] == 'over' and theirs[0] == 'over':
            counts['(over the limit on both sides)'] += 1
        elif category == 'both refuse' and (mine[0] == 'over') != (theirs[0] == 'over'):
            category = 'stops at the limit on one side only'
            counts[category] += 1
        if category in KEEP or category == 'stops at the limit on one side only':
            why = (category, str(mine[1])[:80] if mine[0] != 'ok' else '', str(theirs[1])[:80] if theirs[0] != 'ok' else '')
            reasons[why] += 1
            if reasons[why] <= 5:
                folder = os.path.join(out_dir, category.replace(' ', '-').replace(',', ''))
                os.makedirs(folder, exist_ok=True)
                name = hashlib.sha256(data).hexdigest()[:16]
                with open(os.path.join(folder, name), 'wb') as f:
                    f.write(data)
                with open(os.path.join(folder, name + '.txt'), 'w') as f:
                    f.write('input number %d\nthis crate: %s %s\nGoogle: %s %s\n' % (
                        n, mine[0], mine[1] if mine[0] != 'ok' else '%d bytes' % len(mine[1]),
                        theirs[0], theirs[1] if theirs[0] != 'ok' else '%d bytes' % len(theirs[1])))
    return counts, reasons


def main():
    argv = sys.argv[1:]
    opts = {'--count': 1600000, '--seed': 1, '--workers': 6, '--limit': 1 << 24, '--max-seed': 2000000}
    rest, stream_paths = [], []
    while argv:
        a = argv.pop(0)
        if a in opts:
            opts[a] = int(argv.pop(0))
        elif a == '--streams':
            stream_paths.append(argv.pop(0))
        else:
            rest.append(a)
    if len(rest) < 2:
        sys.exit(__doc__)
    binary, out_dir, seed_paths = os.path.abspath(rest[0]), rest[1], rest[2:]
    os.makedirs(out_dir, exist_ok=True)
    started = time.time()
    seeds, used = seed_inputs(seed_paths, opts['--max-seed'])
    STREAMS.extend(made_streams(seeds))
    given = given_streams(stream_paths)
    STREAMS.extend(given)
    streams = STREAMS
    print('brotli module %s; %d seeds (%d of them from files given), %d streams made by the encoder, %d streams given; %.0f s'
          % (brotli.__version__, len(seeds), used, len(streams) - len(given), len(given), time.time() - started), flush=True)
    count, workers = opts['--count'], opts['--workers']
    count = max(count, len(streams))
    bounds = [count * i // workers for i in range(workers + 1)]
    jobs = [(binary, out_dir, bounds[i], bounds[i + 1], opts['--seed'], opts['--limit'], i) for i in range(workers)]
    with multiprocessing.get_context('fork').Pool(workers) as pool:
        results = pool.map(work, jobs, chunksize=1)
    counts, reasons = collections.Counter(), collections.Counter()
    for c, why in results:
        counts.update(c)
        reasons.update(why)
    total = sum(counts[k] for k in ('same bytes', 'both refuse', 'we refuse, Google decodes', 'we decode, Google refuses',
                                    'different bytes', 'crash', 'hang'))
    print('%d inputs in %.0f s (seed %d, limit %d bytes, %d workers); %d of them are the undamaged streams'
          % (total, time.time() - started, opts['--seed'], opts['--limit'], workers, len(streams)))
    for k in ('same bytes', 'both refuse', 'we refuse, Google decodes', 'we decode, Google refuses', 'different bytes', 'crash', 'hang'):
        print('  %-28s %9d   (undamaged streams: %d)' % (k, counts[k], counts['(undamaged) ' + k]))
    print('  of which, over the limit on both sides: %d' % counts['(over the limit on both sides)'])
    if counts['stops at the limit on one side only']:
        print('  (in "both refuse") stops at the limit on one side only: %d' % counts['stops at the limit on one side only'])
    if reasons:
        print('where the two disagree, or this crate failed:')
        for (category, ours, google_says), v in reasons.most_common(30):
            print('  %7d  %s | this crate: %s | Google: %s' % (v, category, ours, google_says))
    bad = counts['we refuse, Google decodes'] + counts['we decode, Google refuses'] + counts['different bytes'] + counts['crash'] + counts['hang']
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
