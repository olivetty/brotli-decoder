// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Unpacks a Brotli file: `unbrotli [--limit BYTES] FILE > OUT`. `FILE` is `-` for standard input. The limit on the
//! size of the output is 1 GiB unless `--limit` says otherwise. Exit status: 0 when the stream was unpacked, 1 when it
//! was refused (the reason is on standard error), 2 for a wrong command line or a file that cannot be read.

use std::io::{Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut limit: usize = 1 << 30;
    let mut file: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--limit" {
            match args.next().and_then(|v| v.parse().ok()) {
                Some(n) => limit = n,
                None => return usage(),
            }
        } else if file.is_none() {
            file = Some(arg);
        } else {
            return usage();
        }
    }
    let Some(file) = file else { return usage() };
    let mut packed = Vec::new();
    let read = if file == "-" {
        std::io::stdin().read_to_end(&mut packed).map(|_| ())
    } else {
        std::fs::read(&file).map(|bytes| packed = bytes)
    };
    if let Err(e) = read {
        eprintln!("unbrotli: {file}: {e}");
        return ExitCode::from(2);
    }
    match brotli_decoder::decompress(&packed, limit) {
        Ok(out) => {
            if let Err(e) = std::io::stdout().write_all(&out) {
                eprintln!("unbrotli: {e}");
                return ExitCode::from(2);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("unbrotli: {e}");
            ExitCode::from(1)
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("usage: unbrotli [--limit BYTES] FILE > OUT   (FILE is - for standard input)");
    ExitCode::from(2)
}
