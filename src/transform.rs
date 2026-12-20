// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The 121 transforms of a dictionary word (RFC 7932 section 8 and Appendix B).

/// Applies FermentFirst at `pos` to the word that ends at `end` (RFC 7932 section 8); returns its step.
fn ferment(buf: &mut [u8; 48], pos: usize, end: usize) -> usize {
    let c = buf[pos];
    if c < 192 {
        if c >= 97 && c <= 122 {
            buf[pos] = c ^ 32;
        }
        1
    } else if c < 224 {
        if pos + 1 < end {
            buf[pos + 1] ^= 32;
        }
        2
    } else {
        if pos + 2 < end {
            buf[pos + 2] ^= 5;
        }
        3
    }
}

/// Writes transform `t` of `word` to `buf`; returns its length (RFC 7932 section 8 and Appendix B).
pub(crate) fn transform(word: &[u8], t: usize, buf: &mut [u8; 48]) -> usize {
    let prefix = TRANSFORMS[3 * t] as usize;
    let kind = TRANSFORMS[3 * t + 1] as usize;
    let suffix = TRANSFORMS[3 * t + 2] as usize;
    let mut n = 0;
    let mut i = 0;
    let plen = AFFIXES[prefix] as usize;
    while i < plen {
        buf[n] = AFFIXES[prefix + 1 + i];
        n += 1;
        i += 1;
    }
    let len = word.len();
    let mut from = 0;
    let mut to = len;
    if kind >= 12 {
        let k = kind - 11;
        to = if k > len { 0 } else { len - k };
    } else if kind >= 3 {
        let k = kind - 2;
        from = if k > len { len } else { k };
    }
    let start = n;
    i = from;
    while i < to {
        buf[n] = word[i];
        n += 1;
        i += 1;
    }
    if kind == 1 && start < n {
        ferment(buf, start, n);
    } else if kind == 2 {
        i = start;
        while i < n {
            i += ferment(buf, i, n);
        }
    }
    let slen = AFFIXES[suffix] as usize;
    i = 0;
    while i < slen {
        buf[n] = AFFIXES[suffix + 1 + i];
        n += 1;
        i += 1;
    }
    n
}

/// The prefixes and suffixes of RFC 7932 Appendix B, each as a length byte then its bytes.
static AFFIXES: &[u8; 217] = b"\
\x00\x01 \x05 the \x02s \x04 of \x05 and \x02, \x04 in \x04 to \x02e \x01\"\x01.\x02\">\x01\x0a\x01]\x05 for \x03\
\x20a \x06 that \x02. \x06 with \x01'\x06 from \x04 by \x06. The \x04 on \x04 as \x04 is \x04ing \x02\x0a\x09\x01\
:\x03ed \x01(\x04 at \x03ly \x02=\"\x05.com/\x08 of the \x07. This \x01,\x05 not \x03er \x03al \x02='\x04ful \x04\
ive \x05less \x04est \x04ize \x02\xc2\xa0\x04ous ";

/// RFC 7932 Appendix B: for each of the 121 transforms, the offset of its prefix in AFFIXES, its elementary
/// transform (0 Identity, 1 FermentFirst, 2 FermentAll, 3..11 OmitFirst1..9, 12..20 OmitLast1..9) and the
/// offset of its suffix.
static TRANSFORMS: [u8; 363] = [
    0, 0, 0, // 0
    0, 0, 1, // 1
    1, 0, 1, // 2
    0, 3, 0, // 3
    0, 1, 1, // 4
    0, 0, 3, // 5
    1, 0, 0, // 6
    9, 0, 1, // 7
    0, 0, 12, // 8
    0, 1, 0, // 9
    0, 0, 17, // 10
    0, 4, 0, // 11
    0, 12, 0, // 12
    23, 0, 1, // 13
    0, 0, 23, // 14
    1, 1, 1, // 15
    0, 0, 26, // 16
    0, 0, 31, // 17
    36, 0, 1, // 18
    0, 0, 39, // 19
    0, 0, 41, // 20
    0, 0, 43, // 21
    0, 0, 46, // 22
    0, 14, 0, // 23
    0, 0, 48, // 24
    0, 0, 50, // 25
    0, 5, 0, // 26
    0, 13, 0, // 27
    0, 0, 56, // 28
    0, 0, 60, // 29
    1, 1, 0, // 30
    0, 0, 67, // 31
    41, 0, 0, // 32
    1, 0, 23, // 33
    0, 6, 0, // 34
    0, 0, 70, // 35
    0, 0, 77, // 36
    0, 0, 79, // 37
    0, 0, 86, // 38
    0, 7, 0, // 39
    0, 8, 0, // 40
    3, 0, 0, // 41
    0, 15, 0, // 42
    0, 0, 91, // 43
    0, 2, 0, // 44
    0, 0, 98, // 45
    0, 0, 103, // 46
    0, 0, 108, // 47
    0, 18, 0, // 48
    0, 12, 113, // 49
    0, 0, 118, // 50
    0, 0, 121, // 51
    1, 0, 67, // 52
    0, 0, 123, // 53
    0, 11, 0, // 54
    0, 9, 0, // 55
    0, 17, 0, // 56
    0, 0, 127, // 57
    0, 1, 23, // 58
    0, 19, 0, // 59
    0, 0, 129, // 60
    0, 0, 134, // 61
    3, 0, 12, // 62
    0, 16, 0, // 63
    0, 20, 0, // 64
    1, 1, 23, // 65
    0, 1, 39, // 66
    41, 0, 127, // 67
    0, 2, 1, // 68
    0, 1, 43, // 69
    0, 0, 138, // 70
    1, 0, 41, // 71
    141, 0, 0, // 72
    3, 0, 147, // 73
    0, 1, 77, // 74
    0, 0, 156, // 75
    0, 0, 164, // 76
    41, 0, 1, // 77
    0, 1, 127, // 78
    0, 1, 41, // 79
    0, 0, 166, // 80
    1, 0, 138, // 81
    0, 0, 172, // 82
    1, 2, 1, // 83
    0, 0, 176, // 84
    1, 2, 0, // 85
    0, 0, 180, // 86
    0, 2, 39, // 87
    0, 1, 67, // 88
    1, 0, 127, // 89
    0, 0, 183, // 90
    1, 1, 67, // 91
    0, 0, 188, // 92
    0, 0, 193, // 93
    0, 2, 77, // 94
    0, 0, 199, // 95
    1, 1, 41, // 96
    0, 2, 43, // 97
    1, 0, 180, // 98
    0, 1, 164, // 99
    0, 0, 204, // 100
    0, 2, 41, // 101
    209, 0, 0, // 102
    1, 0, 164, // 103
    0, 1, 138, // 104
    0, 2, 138, // 105
    0, 0, 212, // 106
    0, 2, 23, // 107
    0, 1, 180, // 108
    1, 1, 164, // 109
    1, 2, 138, // 110
    1, 2, 23, // 111
    0, 2, 164, // 112
    0, 2, 127, // 113
    0, 2, 67, // 114
    1, 2, 41, // 115
    0, 2, 180, // 116
    1, 2, 67, // 117
    1, 1, 138, // 118
    1, 2, 180, // 119
    1, 1, 180, // 120
];
