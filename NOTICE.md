# Notices

The code of this repository is under the MIT licence ([LICENSE](LICENSE)). It was written from RFC 7932 and from reading
other decoders; the parts below come from somebody else's work, or were read.

## google/brotli (MIT)

[google/brotli](https://github.com/google/brotli), commit `717514a6` (c/dec, c/common): Copyright (c) 2009, 2010,
2013-2016 by the Brotli Authors, MIT licence, in [LICENSE-BROTLI](LICENSE-BROTLI). The decoder follows its decoder where
the comments in `src/huffman.rs`, `src/tables.rs` and `src/metablock.rs` say so: the construction of the code tables with
a root of 8 bits (`BrotliBuildHuffmanTable`, `huffman.c`), the table that gives everything about an insert-and-copy
symbol at once (`kCmdLut`, `prefix.h`), the table of the distance codes of a meta-block (`CalculateDistanceLut`,
`decode.c`), the literal context as two lookups (`context.h`), and the code of one block type when all its contexts
share one. The choices that RFC 7932 leaves to the decoder (a window of `0b0010001`, padding bits, a meta-block that
overruns its length, a block switch in a category of one block type) are taken from `decode.c`. Its dictionary
(`c/common/dictionary.bin`) and transforms (`c/common/transform.c`) are the references that the tests and
`tools/compare_tables_with_google.py` compare with; none of its files is copied into this repository.

## RFC 7932 (the dictionary, the transforms, the context tables)

`src/dictionary.rs` is the static dictionary of RFC 7932, Appendix A (122,784 bytes, there in hexadecimal; CRC-32
`0x5136cb04`). The 121 transforms in `src/transform.rs` are Appendix B, and the context tables in `src/check.rs` and
`src/tables.rs` come from section 7.1. RFC 7932 is Copyright (c) 2016 IETF Trust and the persons identified as the authors of the document. Under the IETF
Trust's Legal Provisions Relating to IETF Documents (section 4), the code components of an RFC are licensed under the
Revised BSD licence, and the text below is the notice that goes with code components taken from one. Google's brotli
ships the same dictionary bytes under the MIT licence ([LICENSE-BROTLI](LICENSE-BROTLI)).

> Copyright (c) 2016 IETF Trust and the persons identified as authors of the code. All rights reserved.
>
> Redistribution and use in source and binary forms, with or without modification, are permitted provided that the
> following conditions are met:
>
> - Redistributions of source code must retain the above copyright notice, this list of conditions and the following
>   disclaimer.
> - Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following
>   disclaimer in the documentation and/or other materials provided with the distribution.
> - Neither the name of Internet Society, IETF or IETF Trust, nor the names of specific contributors, may be used to
>   endorse or promote products derived from this software without specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
> INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
> DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
> SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
> SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
> WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
> OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## Read, not copied

- Fabian Giesen, "Reading bits in far too many ways" (parts 1 to 3), and libdeflate's `decompress_template.h` (MIT,
  Copyright 2016 Eric Biggers): the idea of the bit reader that loads 8 bytes at a time without a branch on how many
  bits it holds. `src/bits.rs` is written in Rust for this decoder; no code was taken from either.
