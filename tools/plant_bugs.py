#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Plants one bug at a time in a copy of this crate and checks that `cargo test --release` fails each time.

    python3 -I tools/plant_bugs.py

The copy is made in a temporary directory (the repository is not touched), from `Cargo.toml`, `src`, `tests` and
`examples`. Each bug is one replaced line of the source: a limit that lets one byte more through, a check of the bytes
after the stream or of the padding bits taken out, a letter of the static dictionary, a transform, a check of a copy
against the length of its meta-block, an entry of the literal context table, a window size that is not valid, and
`Error::is_truncated`. Prints one line for each, CAUGHT when a test failed, and the count. Exit status 0 when every
bug was caught. It uses the toolchain that `cargo +nightly-2026-08-15` names.
"""
import os
import resource
import shutil
import subprocess
import sys
import tempfile

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOLCHAIN = '+nightly-2026-08-15'

BUGS = [
    ('the limit lets one byte more through', 'src/decoder.rs',
     'if mlen > limit - out.len() {', 'if mlen > limit - out.len() + 1 {'),
    ('bytes after the stream are accepted', 'src/decoder.rs',
     'if !self.br.at_end() {', 'if false {'),
    ('padding bits are not checked', 'src/bits.rs',
     'if self.take(n)? != 0 {', 'if self.take(n)? == 99 {'),
    ('one letter of the static dictionary is changed', 'src/dictionary.rs',
     'timedownlifeleft', 'timedownlifelefx'),
    ('a transform cuts one byte too many at the end', 'src/transform.rs',
     'let k = kind - 11;', 'let k = kind - 10;'),
    ('a copy that runs past its meta-block is accepted', 'src/metablock.rs',
     'if ilen > end.wrapping_sub(pos) {', 'if ilen > end.wrapping_sub(pos) + 1000000 {'),
    ('one entry of the literal context table is changed', 'src/check.rs',
     '    8, 12, 16, 12, 12, 20, 12, 16, 24, 28, 12, 12, 32, 12, 36, 12,',
     '    8, 12, 16, 12, 12, 20, 12, 16, 24, 28, 12, 12, 32, 12, 36, 13,'),
    ('window bits 0b0010001 are accepted', 'src/decoder.rs',
     'if m == 1 {\n            return Err(String::from(WINDOW));', 'if m == 99 {\n            return Err(String::from(WINDOW));'),
    ('Error::is_truncated is always false', 'src/lib.rs',
     'self.message == error::SHORT', 'false'),
]


def no_core_dumps():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def main():
    caught = 0
    with tempfile.TemporaryDirectory() as tmp:
        for name, path, old, new in BUGS:
            work = os.path.join(tmp, 'copy')
            if os.path.exists(work):
                shutil.rmtree(work)
            os.makedirs(work)
            for item in ('Cargo.toml', 'src', 'tests', 'examples'):
                source = os.path.join(REPO, item)
                if os.path.isdir(source):
                    shutil.copytree(source, os.path.join(work, item))
                else:
                    shutil.copy(source, os.path.join(work, item))
            target = os.path.join(work, path)
            with open(target) as f:
                text = f.read()
            if text.count(old) != 1:
                sys.exit('%s: the line to change was found %d times in %s' % (sys.argv[0], text.count(old), path))
            with open(target, 'w') as f:
                f.write(text.replace(old, new))
            r = subprocess.run(['cargo', TOOLCHAIN, 'test', '--release', '--no-fail-fast', '--target-dir',
                                os.path.join(tmp, 'target')], cwd=work, capture_output=True, text=True,
                               preexec_fn=no_core_dumps)
            out = r.stdout + r.stderr
            failed = [l.split()[1] for l in out.splitlines() if l.startswith('test ') and l.endswith('FAILED')]
            if 'error[' in out or 'could not compile' in out:
                print('%-60s the changed copy does not build' % name)
                continue
            caught += r.returncode != 0
            print('%-60s %s %s' % (name, 'CAUGHT' if r.returncode != 0 else 'NOT CAUGHT', ', '.join(failed)), flush=True)
    print('%d of %d bugs made the tests fail' % (caught, len(BUGS)))
    sys.exit(0 if caught == len(BUGS) else 1)


if __name__ == '__main__':
    main()
