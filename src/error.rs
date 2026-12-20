// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The messages of the errors a stream can give.

pub(crate) const SHORT: &str = "brotli: the stream is cut short";
pub(crate) const WINDOW: &str = "brotli: the window size is not valid";
pub(crate) const HEADER: &str = "brotli: a meta-block header is not valid";
pub(crate) const PADDING: &str = "brotli: padding bits are not zero";
pub(crate) const CODE: &str = "brotli: a prefix code is not valid";
pub(crate) const MAP: &str = "brotli: a context map is not valid";
pub(crate) const SWITCH: &str = "brotli: a block switch is not valid";
pub(crate) const OVERRUN: &str = "brotli: a meta-block is longer than its length";
pub(crate) const DISTANCE: &str = "brotli: a distance is not valid";
pub(crate) const WORD: &str = "brotli: a dictionary reference is not valid";
pub(crate) const TRAILING: &str = "brotli: there are bytes after the end of the stream";
pub(crate) const TOO_BIG: &str = "brotli: the stream unpacks to more than the limit";
