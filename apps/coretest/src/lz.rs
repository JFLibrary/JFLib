// lz -- lib/compress: xxHash32/64, CRC-32 and Adler-32 vectors, LZ4 block (also compress_hc)
// and frame, zstd, DEFLATE, zlib and gzip round trips on many shapes of data and levels,
// streams of zlib, gzip and libbrotlienc (Brotli) and the Brotli encoder at every level,
// corrupt, truncated and trailing input, and the file modes for tools/lz4_check.py and
// tools/zstd_check.py (interop with the zstd tool); (L2) a short corruption run of lzfuzz.rs, and
// --zstd bench LEVEL FILE.. (the decoders' speed) and --zstd fuzz N [SEED] [FILE..] (the long one)

use alloc::vec::Vec;

use compress::{adler32, brotli, crc32, deflate, gzip, lz4, xxh32, xxh64, zlib, zstd};

use crate::T;

/// a reproducible pseudo-random generator (xorshift)
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

pub(crate) fn samples() -> Vec<(&'static str, Vec<u8>)> {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    let text: Vec<u8> = b"Ein Backup ist erst dann ein Backup, wenn die Wiederherstellung funktioniert. ".iter().copied().cycle().take(200_000).collect();
    let random: Vec<u8> = (0..300_000).map(|_| r.next() as u8).collect();
    let mut mixed = Vec::new();
    for i in 0..2000 {
        if i % 3 == 0 {
            mixed.extend((0..97).map(|_| r.next() as u8));
        } else {
            mixed.extend_from_slice(&text[i * 7 % 1000..i * 7 % 1000 + 131]);
        }
    }
    let mut v = alloc::vec![
        ("empty", Vec::new()),
        ("one byte", alloc::vec![7]),
        ("12 bytes", b"abcdabcdabcd".to_vec()),
        ("13 bytes", b"abcdabcdabcda".to_vec()),
        ("zeros 1 MiB", alloc::vec![0u8; 1 << 20]),
        ("run 70000", alloc::vec![b'x'; 70_000]),
        ("text", text),
        ("random", random),
        ("mixed", mixed),
    ];
    // longer than one frame block (4 MiB)
    v.push(("big 9 MiB", (0..9 << 20).map(|i: usize| (i / 3000 % 251) as u8 ^ (i as u8 & 1)).collect()));
    v
}

pub fn run(t: &mut T) {
    t.eq("xxh32 empty", xxh32(b"", 0), 0x02CC_5D05);
    t.eq("xxh32 abc", xxh32(b"abc", 0), 0x32D1_53FF);
    t.eq("xxh32 seed", xxh32(b"", 1), 0x0B2C_B792);
    t.eq("xxh64 empty", xxh64(b"", 0), 0xEF46_DB37_51D8_E999);
    t.eq("xxh64 abc", xxh64(b"abc", 0), 0x44BC_2CF5_AD77_0999);
    t.eq("lz4 empty block", lz4::compress(b""), alloc::vec![0u8]);
    for (name, data) in samples() {
        let c = lz4::compress(&data);
        t.check(&alloc::format!("lz4 bound {}", name), c.len() <= lz4::bound(data.len()));
        let d = lz4::decompress(&c, data.len());
        t.check(&alloc::format!("lz4 block {}", name), d.as_deref() == Some(&data[..]));
        let f = lz4::frame_compress(&data);
        let d = lz4::frame_decompress(&f, data.len() + 1);
        t.check(&alloc::format!("lz4 frame {}", name), d.as_deref() == Some(&data[..]));
        if name == "text" {
            t.check("lz4 text compresses", c.len() < data.len() / 10);
        }
        if name == "random" {
            t.check("lz4 random stays small", c.len() <= data.len() + data.len() / 200 + 16);
        }
        let mut hc_ok = true;
        for level in [3, lz4::LEVEL_HC_DEFAULT, 12] {
            if data.len() > 1 << 20 && level == 12 {
                continue;
            }
            let h = lz4::compress_hc(&data, level);
            hc_ok &= h.len() <= lz4::bound(data.len()) && lz4::decompress(&h, data.len()).as_deref() == Some(&data[..]);
        }
        t.check(&alloc::format!("lz4 compress_hc {}: levels 3, 9, 12", name), hc_ok);
        if name == "mixed" {
            t.check(&alloc::format!("lz4 compress_hc {}: smaller than compress", name), lz4::compress_hc(&data, 9).len() * 100 < c.len() * 97);
        }
    }
    // limits and corruption: never more output than allowed, no panic on any truncation
    let data = b"hello hello hello hello hello hello hello hello hello world".to_vec();
    let c = lz4::compress(&data);
    t.check("lz4 max_out", lz4::decompress(&c, data.len() - 1).is_none());
    let mut all_ok = true;
    for cut in 0..c.len() {
        if lz4::decompress(&c[..cut], 1 << 20).as_deref() == Some(&data[..]) {
            all_ok = false;
        }
    }
    t.check("lz4 truncated blocks fail", all_ok);
    t.check("lz4 offset 0", lz4::decompress(&[0x10, b'a', 0, 0, 0x50, 1, 2, 3, 4, 5], 100).is_none());
    t.check("lz4 offset past start", lz4::decompress(&[0x10, b'a', 2, 0, 0x50, 1, 2, 3, 4, 5], 100).is_none());
    let f = lz4::frame_compress(&data);
    let mut bad = f.clone();
    let n = bad.len();
    bad[n - 1] ^= 1;
    t.check("lz4 frame checksum", lz4::frame_decompress(&bad, 1000).is_none());
    let mut bad = f.clone();
    bad[5] ^= 0x40; // header checksum no longer matches
    t.check("lz4 frame header checksum", lz4::frame_decompress(&bad, 1000).is_none());
    zstd_run(t);
    zdict_run(t);
    let mut fuzz = Rng(42);
    let mut no_panic = 0;
    for _ in 0..2000 {
        let mut b = c.clone();
        let k = (fuzz.next() as usize) % b.len();
        b[k] = fuzz.next() as u8;
        let _ = lz4::decompress(&b, 4096);
        no_panic += 1;
    }
    t.eq("lz4 mutated blocks", no_panic, 2000);
    // ((L2, P5) the corruption run of lzfuzz.rs, short: the samples' frames as they are and 3000 damaged ones)
    let mut rng = crate::lzfuzz::Rng(0x5EED_2026);
    let inputs: Vec<Vec<u8>> = samples().into_iter().map(|s| s.1).collect();
    let fr = crate::lzfuzz::frames(&inputs, 2, &mut rng);
    let (z, zn, l, ln) = crate::lzfuzz::clean(&fr, &mut rng);
    t.check("lzfuzz: the stream decoders end every whole frame as the one-shot ones", z == zn && l == ln);
    let mut tally = crate::lzfuzz::Tally::default();
    crate::lzfuzz::run(&fr, 3000, &mut rng, &mut tally);
    t.check("lzfuzz: 3000 damaged frames, no output over the limit, no stuck stream", tally.bad == 0 && tally.cases == 3000 && tally.refused > 0);
    checksum_run(t);
    flate_run(t);
    brotli_run(t);
    brotli_enc_run(t);
}

// Adler-32 byte by byte, as RFC 1950 defines it
fn adler_ref(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    b << 16 | a
}

fn checksum_run(t: &mut T) {
    t.eq("crc32 empty", crc32(0, b""), 0);
    t.eq("crc32 check string", crc32(0, b"123456789"), 0xCBF4_3926);
    t.eq("crc32 continued", crc32(crc32(0, b"12345"), b"6789"), 0xCBF4_3926);
    t.eq("adler32 empty", adler32(1, b""), 1);
    t.eq("adler32 Wikipedia", adler32(1, b"Wikipedia"), 0x11E6_0398);
    let mut sound = true;
    for (name, data) in samples() {
        if adler32(1, &data) != adler_ref(&data) {
            sound = false;
            t.check(&alloc::format!("adler32 {}", name), false);
        }
        // split anywhere, continued: the same value
        let k = data.len() / 3;
        if adler32(adler32(1, &data[..k]), &data[k..]) != adler_ref(&data) {
            sound = false;
            t.check(&alloc::format!("adler32 continued {}", name), false);
        }
    }
    let ff = alloc::vec![0xFFu8; 100_003];
    t.check("adler32 all 0xFF (largest sums)", adler32(1, &ff) == adler_ref(&ff));
    t.check("adler32 against the byte-by-byte definition", sound);
}

fn flate_run(t: &mut T) {
    // streams of other encoders: zlib.compress (Python), raw deflate (zlib, wbits -15), gzip -n -9
    let z: &[u8] = &[0x78, 0xda, 0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x27, 0x01, 0x68, 0x03, 0x08, 0xb1];
    t.check("zlib of Python", zlib::decompress(z, 100).as_deref() == Some(&b"hello hello hello hello"[..]));
    t.check("zlib of Python, empty", zlib::decompress(&[0x78, 0xda, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01], 10).as_deref() == Some(&b""[..]));
    let raw: &[u8] = &[0x2b, 0x4a, 0x2c, 0x57, 0x48, 0x49, 0x4d, 0xcb, 0x49, 0x2c, 0x49, 0xd5, 0x51, 0x28, 0xc2, 0xc1, 0x01, 0x00];
    t.check("deflate of zlib", deflate::decompress(raw, 100).as_deref() == Some(&b"raw deflate, raw deflate, raw deflate"[..]));
    let gz: &[u8] = &[
        0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x03, 0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0xe7, 0x02, 0x00, 0x20,
        0x30, 0x3a, 0x36, 0x06, 0x00, 0x00, 0x00,
    ];
    t.check("gzip of gzip -n", gzip::decompress(gz, 100).as_deref() == Some(&b"hello\n"[..]));
    t.eq("gzip stored size", gzip::stored_size(gz), Some(6));
    let mut two = gz.to_vec();
    two.extend_from_slice(&gzip::compress(b"world\n", 6));
    t.check("gzip two members", gzip::decompress(&two, 100).as_deref() == Some(&b"hello\nworld\n"[..]));
    t.check("gzip member consumed", gzip::decompress_member_into(None, &two, &mut [0u8; 64]) == Ok((6, gz.len())));
    t.check("gzip empty input", gzip::decompress(b"", 100).is_none());
    // a preset dictionary (FDICT) is refused
    t.check("zlib FDICT refused", zlib::decompress_into(None, &[0x78, 0xbb, 0, 0, 0, 1, 3, 0], &mut [0u8; 16]) == Err(deflate::Error::Header));
    // round trips on every shape of data, the bounds, the reusable states
    let mut dst = deflate::DeflateState::new();
    let mut ist = deflate::InflateState::new();
    for (name, data) in samples() {
        for level in [0, 1, 6, 9] {
            let d = deflate::compress(&data, level);
            let zl = zlib::compress(&data, level);
            let g = gzip::compress(&data, level);
            t.check(&alloc::format!("deflate bound {} {}", name, level), zl.len() <= deflate::bound(data.len()));
            t.check(&alloc::format!("deflate {} level {}", name, level), deflate::decompress(&d, data.len()).as_deref() == Some(&data[..]));
            t.check(&alloc::format!("zlib {} level {}", name, level), zlib::decompress(&zl, data.len()).as_deref() == Some(&data[..]));
            t.check(&alloc::format!("gzip {} level {}", name, level), gzip::decompress(&g, data.len()).as_deref() == Some(&data[..]));
            t.check(&alloc::format!("deflate state {} {}", name, level), deflate::compress_with(Some(&mut dst), &data, level) == d);
            if level == 6 {
                let mut out = alloc::vec![0u8; data.len()];
                let r = zlib::decompress_into(Some(&mut ist), &zl, &mut out);
                t.check(&alloc::format!("zlib into {}", name), r == Ok((data.len(), zl.len())) && out == data);
                if name == "text" {
                    t.check("deflate text compresses", d.len() < data.len() / 50);
                }
                if name == "random" {
                    t.check("deflate random stays small", d.len() <= data.len() + data.len() / 1000 + 64);
                }
            }
        }
    }
    // limits, trailing bytes, truncation and corruption
    let data: Vec<u8> = b"Ein Backup ist erst dann ein Backup, wenn die Wiederherstellung funktioniert. ".iter().copied().cycle().take(5000).collect();
    let zl = zlib::compress(&data, 6);
    let g = gzip::compress(&data, 6);
    let d = deflate::compress(&data, 6);
    t.check("zlib max_out", zlib::decompress(&zl, data.len() - 1).is_none());
    t.check("gzip max_out", gzip::decompress(&g, data.len() - 1).is_none());
    t.check("deflate max_out", deflate::decompress(&d, data.len() - 1).is_none());
    let mut more = zl.clone();
    more.push(0);
    t.check("zlib trailing byte refused", zlib::decompress(&more, 10_000).is_none());
    let mut more = g.clone();
    more.push(0);
    t.check("gzip trailing byte refused", gzip::decompress(&more, 10_000).is_none());
    let mut more = d.clone();
    more.push(0);
    t.check("deflate trailing byte refused", deflate::decompress(&more, 10_000).is_none());
    let mut bad = zl.clone();
    let n = bad.len();
    bad[n - 1] ^= 1;
    t.check("zlib Adler-32", zlib::decompress(&bad, 10_000).is_none());
    let mut bad = g.clone();
    let n = bad.len();
    bad[n - 6] ^= 1;
    t.check("gzip CRC-32", gzip::decompress(&bad, 10_000).is_none());
    let mut all_ok = true;
    for cut in 0..zl.len() {
        if zlib::decompress(&zl[..cut], 1 << 20).is_some() || deflate::decompress(&d[..cut.min(d.len() - 1)], 1 << 20).is_some() {
            all_ok = false;
        }
    }
    for cut in 0..g.len() {
        if gzip::decompress(&g[..cut], 1 << 20).is_some() {
            all_ok = false;
        }
    }
    t.check("deflate, zlib and gzip truncated streams fail", all_ok);
    let mut fuzz = Rng(11);
    let mut sound = true;
    for k in 0..3000 {
        let mut b = if k % 2 == 0 { zl.clone() } else { g.clone() };
        for _ in 0..1 + k % 3 {
            let i = (fuzz.next() as usize) % b.len();
            b[i] ^= 1 << (fuzz.next() % 8);
        }
        let out = if k % 2 == 0 { zlib::decompress(&b, 8192) } else { gzip::decompress(&b, 8192) };
        if out.is_some_and(|o| o.len() > 8192) {
            sound = false;
        }
        let _ = deflate::decompress(&b, 8192);
    }
    t.check("zlib, gzip and deflate mutated streams", sound);
    // a zlib bomb within max_out grows its buffer, past it stops
    let bomb = zlib::compress(&alloc::vec![0u8; 8 << 20], 9);
    t.check("zlib 8 MiB of zeros", zlib::decompress(&bomb, 8 << 20).is_some_and(|o| o.len() == 8 << 20));
    t.check("zlib 8 MiB of zeros, 1 MiB allowed", zlib::decompress(&bomb, 1 << 20).is_none());
}

// streams of libbrotlienc 1.2 (BrotliEncoderCompress: quality, lgwin 22, mode generic or text)
pub(crate) static BROTLI: &[(&str, &[u8])] = &[
    ("empty", &[0x06]),
    ("hello", &[0x0b, 0x02, 0x80, 0x68, 0x65, 0x6c, 0x6c, 0x6f, 0x03]),
    ("text q1", &[
        0x8b, 0x9b, 0x00, 0x00, 0x80, 0xaa, 0xaa, 0xaa, 0xea, 0xff, 0x74, 0x65, 0xb8, 0x1b, 0xd8, 0xe5, 0x60, 0x00, 0x76,
        0x38, 0xdb, 0x59, 0xc1, 0x84, 0xcd, 0x4c, 0x40, 0x15, 0xd8, 0x0c, 0x44, 0x45, 0xc0, 0x60, 0x03, 0x6e, 0x19, 0xd8,
        0xc7, 0x81, 0x31, 0x1c, 0xcc, 0x87, 0x8d, 0x31, 0xcf, 0xd0, 0x68, 0xd8, 0x5d, 0xd8, 0xda, 0xd9, 0xeb, 0x83, 0xcf,
        0x04, 0x63, 0x26, 0xac, 0x49, 0x60, 0x34, 0x58, 0xf0, 0x53, 0x82, 0x39, 0x71, 0x38, 0x8d, 0xf1, 0x2c, 0xc5, 0x38,
        0x46, 0xe9, 0xc6, 0x55, 0xea, 0xe9, 0xaf, 0x9c, 0x91, 0x2b, 0x1e, 0x2f, 0x62,
    ]),
    ("text q11", &[
        0x1b, 0x37, 0x01, 0xf8, 0xc5, 0x5c, 0x5b, 0xaa, 0x47, 0x17, 0x4b, 0x10, 0x0c, 0xd9, 0xfc, 0xb8, 0x53, 0xc7, 0x3f,
        0xa7, 0x6c, 0x7b, 0xac, 0x8f, 0x46, 0x2c, 0x14, 0xba, 0x80, 0xdd, 0x85, 0xad, 0x9d, 0x7d, 0x7e, 0xf0, 0x2c, 0x30,
        0xb2, 0x60, 0x4d, 0x02, 0x4d, 0xd2, 0x82, 0x9f, 0x12, 0xcc, 0x89, 0xc3, 0x69, 0x8c, 0x87, 0x91, 0xc5, 0x31, 0xa6,
        0x6e, 0x5c, 0x53, 0xbd, 0xfc, 0x95, 0x33, 0x6a, 0x45,
    ]),
    ("words q11", &[
        0x1b, 0x58, 0x00, 0x88, 0x1c, 0x09, 0x76, 0xec, 0xc8, 0x3a, 0x87, 0x8c, 0x1e, 0xa9, 0xa8, 0xd0, 0x40, 0x0f, 0x96,
        0xea, 0x1e, 0x8a, 0x9a, 0xa0, 0x68, 0x0a, 0x2a, 0xec, 0x0d, 0x36, 0xe0, 0xc0, 0x21, 0x0b, 0x64, 0x7f, 0x21, 0xbf,
        0x41, 0xa7, 0x15, 0xce, 0x0c, 0x3c, 0x4e, 0xd4, 0xbc, 0x14, 0x32, 0x08, 0x77, 0xda, 0x1f, 0xbe, 0x0c, 0xb1, 0x02,
    ]),
    ("html q9 text mode", &[
        0x1b, 0x45, 0x00, 0x00, 0x44, 0x27, 0x87, 0x78, 0x90, 0xef, 0x18, 0xb4, 0x84, 0x8a, 0x0e, 0x95, 0x07, 0x5c, 0xfc,
        0xb0, 0x46, 0xa4, 0x54, 0xa3, 0x12, 0x6c, 0x8c, 0x9d, 0x63, 0x20, 0x8d, 0x27, 0x2a, 0x09, 0x52, 0xfb, 0x8d, 0xdb,
        0x65, 0x94, 0x3b, 0x0f, 0xb6, 0x14, 0x46, 0xf3, 0xfb, 0xa2, 0xfe, 0x23, 0xa8, 0x09, 0x07,
    ]),
];

pub(crate) fn brotli_plain(name: &str) -> Vec<u8> {
    let text = b"Ein Backup ist erst dann ein Backup, wenn die Wiederherstellung funktioniert. ";
    match name {
        "empty" => Vec::new(),
        "hello" => b"hello".to_vec(),
        "text q1" | "text q11" => text.iter().copied().cycle().take(4 * text.len()).collect(),
        "words q11" => b"The quick brown fox jumps over the lazy dog. The quick brown fox jumps over the lazy dog!".to_vec(),
        _ => b"<html><head><title>JFLib</title></head><body>compression</body></html>".to_vec(),
    }
}

fn brotli_run(t: &mut T) {
    for &(name, stream) in BROTLI {
        let want = brotli_plain(name);
        t.check(&alloc::format!("brotli {}", name), brotli::decompress(stream, 1000).as_deref() == Some(&want[..]));
        if !want.is_empty() {
            t.check(&alloc::format!("brotli limit {}", name), brotli::decompress_prefix(stream, want.len() - 1).err() == Some(brotli::Error::Limit));
        }
        let mut more = stream.to_vec();
        more.push(0);
        t.check(&alloc::format!("brotli trailing byte {}", name), brotli::decompress(&more, 1000).is_none());
        t.check(&alloc::format!("brotli prefix {}", name), brotli::decompress_prefix(&more, 1000).is_ok_and(|(o, used)| o == want && used == stream.len()));
        let mut all_ok = true;
        for cut in 0..stream.len() {
            if brotli::decompress(&stream[..cut], 1000).is_some_and(|o| o == want) {
                all_ok = false;
            }
        }
        t.check(&alloc::format!("brotli truncated {}", name), all_ok);
    }
    let mut fuzz = Rng(13);
    let mut sound = true;
    for k in 0..4000 {
        let mut b = BROTLI[2 + k % 4].1.to_vec();
        for _ in 0..1 + k % 3 {
            let i = (fuzz.next() as usize) % b.len();
            b[i] ^= 1 << (fuzz.next() % 8);
        }
        if brotli::decompress(&b, 4096).is_some_and(|o| o.len() > 4096) {
            sound = false;
        }
    }
    t.check("brotli mutated streams", sound);
}

fn zstd_run(t: &mut T) {
    for (name, data) in samples() {
        for level in [1, 3, 9] {
            let c = zstd::compress(&data, level);
            t.check(&alloc::format!("zstd bound {} {}", name, level), c.len() <= zstd::bound(data.len()));
            t.check(&alloc::format!("zstd size {} {}", name, level), zstd::content_size(&c) == Some(data.len() as u64));
            let d = zstd::decompress(&c, data.len());
            t.check(&alloc::format!("zstd {} level {}", name, level), d.as_deref() == Some(&data[..]));
            if name == "text" {
                t.check(&alloc::format!("zstd text compresses {}", level), c.len() < data.len() / 50);
                t.check(&alloc::format!("zstd beats lz4 on text {}", level), c.len() <= lz4::compress(&data).len());
            }
            if name == "mixed" && level == 3 {
                t.check("zstd beats lz4 on mixed data", c.len() < lz4::compress(&data).len());
            }
            if name == "random" {
                t.check("zstd random stays small", c.len() <= data.len() + 64);
            }
        }
    }
    // several frames and a skippable frame in between
    let mut two = zstd::compress(b"erster Teil, ", 3);
    two.extend_from_slice(&[0x50, 0x2A, 0x4D, 0x18, 3, 0, 0, 0, 1, 2, 3]);
    two.extend_from_slice(&zstd::compress(b"zweiter Teil", 3));
    t.check("zstd concatenated frames", zstd::decompress(&two, 100).as_deref() == Some(&b"erster Teil, zweiter Teil"[..]));
    let data: Vec<u8> = b"Ein Backup ist erst dann ein Backup, wenn die Wiederherstellung funktioniert. ".iter().copied().cycle().take(5000).collect();
    let c = zstd::compress(&data, 3);
    t.check("zstd max_out", zstd::decompress(&c, data.len() - 1).is_none());
    let mut bad = c.clone();
    let n = bad.len();
    bad[n - 1] ^= 1;
    t.check("zstd checksum", zstd::decompress(&bad, 10_000).is_none());
    let mut all_ok = true;
    for cut in 0..c.len() {
        if zstd::decompress(&c[..cut], 1 << 20).is_some_and(|d| d == data) {
            all_ok = false;
        }
    }
    t.check("zstd truncated frames fail", all_ok);
    // corruption anywhere: no panic, never more than max_out
    let mut fuzz = Rng(7);
    let mut sound = true;
    for k in 0..3000 {
        let mut b = c.clone();
        let flips = 1 + k % 3;
        for _ in 0..flips {
            let i = 4 + (fuzz.next() as usize) % (b.len() - 4);
            b[i] ^= 1 << (fuzz.next() % 8);
        }
        if zstd::decompress(&b, 8192).is_some_and(|d| d.len() > 8192) {
            sound = false;
        }
    }
    t.check("zstd mutated frames", sound);
    zstd_wide_run(t);
}

/// whether a frame has a compressed block whose literals take a 5-byte header (Size_Format 3)
/// with a compressed size of 1024 or more: the header's 40 bits are then all in use
fn wide_literals(f: &[u8]) -> bool {
    let Some(&fhd) = f.get(4) else { return false };
    let fcs = [usize::from(fhd & 0x20 != 0), 2, 4, 8][(fhd >> 6) as usize];
    let mut p = 5 + usize::from(fhd & 0x20 == 0) + [0, 1, 2, 4][(fhd & 3) as usize] + fcs;
    while let Some(b) = f.get(p..p + 3) {
        let h = u32::from_le_bytes([b[0], b[1], b[2], 0]);
        let (ty, size) = ((h >> 1) & 3, (h >> 3) as usize);
        if let Some(l) = f.get(p + 3..p + 8).filter(|_| ty == 2) {
            let v = l.iter().rev().fold(0u64, |a, &x| a << 8 | x as u64);
            if v & 3 >= 2 && (v >> 2) & 3 == 3 && v >> 22 >= 1024 {
                return true;
            }
        }
        if h & 1 != 0 {
            break;
        }
        p += 3 + if ty == 1 { 1 } else { size };
    }
    false
}

/// a frame of one compressed block of literals only: `lits` (0 and 1, a multiple of 4 from 256
/// to 65 791) in four Huffman streams of one bit per literal (symbol 0 of weight 1, symbol 1's
/// implied), behind a literals header of 5 bytes (Size_Format 3)
fn wide_frame(lits: &[u8]) -> Vec<u8> {
    let n = lits.len();
    let mut body = alloc::vec![128u8, 0x10]; // the tree: one weight given directly
    let streams: Vec<Vec<u8>> = lits
        .chunks(n / 4)
        .map(|s| {
            // read backwards from the end marker: the first literal is the bit just below it
            let mut b = alloc::vec![0u8; s.len() / 8 + 1];
            for (k, &x) in s.iter().enumerate() {
                let bit = s.len() - 1 - k;
                b[bit / 8] |= (x & 1) << (bit % 8);
            }
            b[s.len() / 8] |= 1 << (s.len() % 8);
            b
        })
        .collect();
    for s in &streams[..3] {
        body.extend_from_slice(&(s.len() as u16).to_le_bytes());
    }
    for s in &streams {
        body.extend_from_slice(s);
    }
    let h = 2 | 3 << 2 | (n as u64) << 4 | (body.len() as u64) << 22;
    let mut block = h.to_le_bytes()[..5].to_vec();
    block.extend_from_slice(&body);
    block.push(0); // no sequences
    let mut f = alloc::vec![0x28, 0xB5, 0x2F, 0xFD, 0x60]; // single segment, content size in 2 bytes
    f.extend_from_slice(&((n - 256) as u16).to_le_bytes());
    let bh = 1 | 2 << 1 | (block.len() as u32) << 3; // the last block, compressed
    f.extend_from_slice(&bh.to_le_bytes()[..3]);
    f.extend_from_slice(&block);
    f
}

/// literals behind a 5-byte header (more than 16 KiB of them in a block): its 40 bits were read
/// into a usize, on 32-bit targets (wasm32) the compressed size lost its upper bits and such
/// frames did not decode
fn zstd_wide_run(t: &mut T) {
    use compress::stream::{Decode, Status};
    let mut r = Rng(0x0DDB_A11C_AFE5_EED5);
    let lits: Vec<u8> = (0..40_000).map(|_| (r.next() >> 33) as u8 & 1).collect();
    let f = wide_frame(&lits);
    t.check("zstd literals with a 5-byte header: the frame made by hand has one", wide_literals(&f));
    t.check("zstd literals with a 5-byte header: decompress", zstd::decompress(&f, lits.len()).as_deref() == Some(&lits[..]));
    let mut o = alloc::vec![0u8; lits.len()];
    let s = zstd::Decoder::new().decode(&f, &mut o);
    t.check("zstd literals with a 5-byte header: Decoder", s.is_ok_and(|s| s.status == Status::End && o[..s.written] == lits[..]));
    // the same from compress(): few matches, many literals of 16 values (Huffman, 4 bits each)
    let data: Vec<u8> = (0..300_000).map(|_| b'a' + (r.next() >> 40) as u8 % 16).collect();
    for level in [1, 3, 9] {
        let c = zstd::compress(&data, level);
        t.check(&alloc::format!("zstd level {level}: compress writes literals with a 5-byte header"), wide_literals(&c));
        let mut o = alloc::vec![0u8; data.len()];
        let s = zstd::Decoder::new().decode(&c, &mut o);
        let back = zstd::decompress(&c, data.len()).as_deref() == Some(&data[..]) && s.is_ok_and(|s| s.status == Status::End && o[..s.written] == data[..]);
        t.check(&alloc::format!("zstd level {level}: literals with a 5-byte header back (decompress, Decoder)"), back);
    }
}

/// --zstd c IN OUT [LEVEL [DICT]] | d IN OUT [DICT] | train DICT MAXSIZE FILE...: compress or
/// decompress a file, with a dictionary file, or train one (for tools/zstd_check.py)
pub fn zstd_args(op: &str, rest: &[alloc::string::String]) -> i32 {
    let dict_at = |k: usize| -> Option<Option<zstd::Dictionary>> {
        match rest.get(k) {
            None => Some(None),
            Some(f) => Some(Some(zstd::Dictionary::parse(&plat::read_file(f)?)?)),
        }
    };
    if op == "train" {
        let (Some(out), Some(max)) = (rest.first(), rest.get(1).and_then(|m| m.parse().ok())) else { return 2 };
        let Some(samples) = rest[2..].iter().map(|f| plat::read_file(f)).collect::<Option<Vec<_>>>() else { return 2 };
        let refs: Vec<&[u8]> = samples.iter().map(|s| &s[..]).collect();
        return match zstd::Dictionary::train(&refs, max) {
            Some(d) if plat::write_file(out, &d.to_bytes()) => 0,
            _ => 1,
        };
    }
    if op == "bench" {
        return bench(rest);
    }
    if op == "fuzz" {
        return fuzz(rest);
    }
    let (Some(input), Some(output)) = (rest.first(), rest.get(1)) else { return 2 };
    let Some(data) = plat::read_file(input) else { return 2 };
    let out = match op {
        "c" => {
            let level = rest.get(2).and_then(|l| l.parse().ok()).unwrap_or(3);
            let Some(dict) = dict_at(3) else { return 2 };
            Some(match &dict {
                Some(d) => zstd::compress_with_dict(&data, level, d),
                None => zstd::compress(&data, level),
            })
        }
        _ => {
            let Some(dict) = dict_at(2) else { return 2 };
            match &dict {
                Some(d) => zstd::decompress_with_dict(&data, 1 << 30, d),
                None => zstd::decompress(&data, 1 << 30),
            }
        }
    };
    match out {
        Some(o) if plat::write_file(output, &o) => 0,
        _ => 1,
    }
}

/// (engine wave L2, P5) --zstd bench LEVEL FILE..: each file packed with zstd at LEVEL and as one LZ4 block, then unpacked
/// again and again on this thread: the best of the rounds as MB/s of output, each decoder's output checked against the file;
/// the files' sum at the end ("zstd bench total: N MB, zstd X MB/s, lz4 Y MB/s").  Exit code 1 when an output differs
pub fn bench(rest: &[alloc::string::String]) -> i32 {
    let Some(level) = rest.first().and_then(|l| l.parse::<i32>().ok()) else { return 2 };
    let (mut total, mut tz, mut tl, mut bad) = (0u64, 0f64, 0f64, 0);
    for f in &rest[1..] {
        let Some(data) = plat::read_file(f) else {
            plat::write_stdout(alloc::format!("{f}: not read\n").as_bytes());
            return 2;
        };
        let z = zstd::compress(&data, level);
        let l = lz4::compress(&data);
        // (rounds: enough for about a quarter of a second per decoder, at least 3)
        let best = |f: &dyn Fn() -> Option<Vec<u8>>| -> (f64, bool) {
            let t0 = plat::time_us();
            let ok = f().as_deref() == Some(&data[..]);
            let once = (plat::time_us() - t0).max(1) as f64;
            let rounds = ((250_000.0 / once) as usize).clamp(3, 200);
            let mut b = once;
            for _ in 0..rounds {
                let t0 = plat::time_us();
                let o = f();
                b = b.min((plat::time_us() - t0).max(1) as f64);
                core::hint::black_box(o);
            }
            (b, ok)
        };
        let (bz, okz) = best(&|| zstd::decompress(&z, data.len()));
        let (bl, okl) = best(&|| lz4::decompress(&l, data.len()));
        bad += (!okz) as i32 + (!okl) as i32;
        let mb = data.len() as f64 / 1e6;
        plat::write_stdout(alloc::format!("{f}: {mb:.2} MB, zstd {:.1} % {:.0} MB/s{}, lz4 {:.1} % {:.0} MB/s{}\n", z.len() as f64 * 100.0 / data.len().max(1) as f64, mb / (bz / 1e6), if okz { "" } else { " FALSCH" },
                                   l.len() as f64 * 100.0 / data.len().max(1) as f64, mb / (bl / 1e6), if okl { "" } else { " FALSCH" }).as_bytes());
        total += data.len() as u64;
        tz += bz;
        tl += bl;
    }
    let mb = total as f64 / 1e6;
    plat::write_stdout(alloc::format!("zstd bench total: {mb:.1} MB, zstd {:.0} MB/s, lz4 {:.0} MB/s\n", mb / (tz / 1e6).max(1e-9), mb / (tl / 1e6).max(1e-9)).as_bytes());
    (bad > 0) as i32
}

/// (engine wave L2, P5) --zstd fuzz N [SEED] [FILE..]: N damaged frames of lz.rs's samples and the files through the zstd and
/// LZ4 decoders (lzfuzz.rs); a line of counts every tenth; exit code 1 when one was bad
pub fn fuzz(rest: &[alloc::string::String]) -> i32 {
    let Some(n) = rest.first().and_then(|v| v.parse::<u64>().ok()) else { return 2 };
    let seed = rest.get(1).and_then(|v| v.parse::<u64>().ok()).unwrap_or(1);
    let mut inputs: Vec<Vec<u8>> = samples().into_iter().map(|s| s.1).collect();
    for f in rest.iter().skip(2) {
        let Some(d) = plat::read_file(f) else {
            plat::write_stdout(alloc::format!("{f}: not read\n").as_bytes());
            return 2;
        };
        inputs.push(d);
    }
    let mut rng = crate::lzfuzz::Rng(seed | 1);
    let fr = crate::lzfuzz::frames(&inputs, 6, &mut rng);
    let clean = crate::lzfuzz::clean(&fr, &mut rng);
    plat::write_stdout(alloc::format!("lzfuzz: {} zstd frames, {} LZ4 blocks, {} LZ4 frames; whole through the streams: {clean:?}\n", fr.zstd.len(), fr.lz4.len(), fr.lz4f.len()).as_bytes());
    let mut t = crate::lzfuzz::Tally::default();
    let step = (n / 10).max(1);
    let mut done = 0;
    while done < n {
        let k = step.min(n - done);
        crate::lzfuzz::run(&fr, k, &mut rng, &mut t);
        done += k;
        plat::write_stdout(alloc::format!("lzfuzz: {t:?}\n").as_bytes());
    }
    (t.bad > 0 || clean.0 != clean.1 || clean.2 != clean.3) as i32
}

/// --lz4 c|d IN OUT: frame-compress or -decompress a file (for tools/lz4_check.py)
pub fn file_mode(op: &str, input: &str, output: &str) -> i32 {
    let Some(data) = plat::read_file(input) else { return 2 };
    let out = match op {
        "c" => Some(lz4::frame_compress(&data)),
        _ => lz4::frame_decompress(&data, 1 << 30),
    };
    match out {
        Some(o) if plat::write_file(output, &o) => 0,
        _ => 1,
    }
}

// ---------------------------------------------------------------------------- the Brotli encoder

fn brotli_enc_run(t: &mut T) {
    let all = samples();
    for (name, data) in &all {
        let mut ok = true;
        for level in 0..=11 {
            // the large inputs at a few levels, levels 10 and 11 up to 300 KB
            if (data.len() > 1 << 20 && level % 5 != 0) || (level >= 10 && data.len() > 300_000) {
                continue;
            }
            let c = brotli::compress(data, level);
            ok &= c.len() <= brotli::bound(data.len()) && brotli::decompress(&c, data.len()).as_deref() == Some(&data[..]);
        }
        t.check(&alloc::format!("brotli compress {name}: levels 0 to 11 decode"), ok);
    }
    let text = &all.iter().find(|s| s.0 == "text").unwrap().1;
    let (c0, c5, c11) = (brotli::compress(text, 0).len(), brotli::compress(text, 5).len(), brotli::compress(text, 11).len());
    t.check("brotli compress text: smaller with the level", c11 <= c0 && c5 <= c0 && c5 < text.len() / 100);
    let random = &all.iter().find(|s| s.0 == "random").unwrap().1;
    t.check("brotli compress random: stored, a few bytes larger", brotli::compress(random, 5).len() <= random.len() + random.len() / 1000 + 16);
    // words of the static dictionary, each once: only the dictionary finds them
    let words = b"The international development of information technology is the environment of the community, and the government knows it. ";
    let (plain, dict) = (brotli::compress(words, 1).len(), brotli::compress(words, 5).len());
    t.check("brotli compress: words of the static dictionary", dict * 10 < plain * 8 && brotli::decompress(&brotli::compress(words, 11), 200).as_deref() == Some(&words[..]));
    let mixed = &all.iter().find(|s| s.0 == "mixed").unwrap().1;
    t.check("brotli compress: the same bytes again", brotli::compress(mixed, 9) == brotli::compress(mixed, 9));
    t.check("brotli compress: levels out of range clamp", brotli::compress(mixed, -4) == brotli::compress(mixed, 0) && brotli::compress(words, 40) == brotli::compress(words, 11));
    // nothing: one byte (WBITS 16 in one bit, ISLAST, ISLASTEMPTY); a small input keeps WBITS 16
    t.check("brotli compress: nothing", brotli::compress(b"", 5) == [6] && brotli::decompress(&[6], 0).is_some_and(|o| o.is_empty()));
    t.check("brotli compress: a small window for a small input", brotli::compress(words, 5)[0] & 1 == 0);
    // the window of a large input: 4 MiB (WBITS 22), 16 MiB at levels 10 and 11
    let big = &all.iter().find(|s| s.0 == "big 9 MiB").unwrap().1;
    t.check("brotli compress: the window of 9 MiB", brotli::compress(big, 0)[0] & 0x0F == ((22 - 17) << 1 | 1) as u8);
}

// ---------------------------------------------------------------------------- zstd dictionaries

/// records of a backup log as JSON, the data dictionaries are for: many small, alike pieces
fn records(r: &mut Rng, n: usize) -> Vec<Vec<u8>> {
    let users = ["anna", "bert", "carla", "dieter", "eva", "frank"];
    let states = ["ok", "ok", "ok", "skipped", "failed: permission denied"];
    (0..n)
        .map(|i| {
            let u = users[r.next() as usize % users.len()];
            let mut chunks = alloc::string::String::new();
            for k in 0..1 + r.next() % 5 {
                if k > 0 {
                    chunks.push_str(", ");
                }
                chunks.push_str(&alloc::format!("{}", r.next() % 100_000));
            }
            alloc::format!(
                "{{\n \"id\": {},\n \"time\": \"2026-11-{:02}T{:02}:{:02}:00Z\",\n \"host\": \"srv-{:02}.backup.lan\",\n \"user\": \"{u}\",\n \"path\": \"/home/{u}/Dokumente/{:06x}\",\n \"status\": \"{}\",\n \"bytes\": {},\n \"chunks\": [{chunks}]\n}}",
                100_000 + i,
                1 + r.next() % 28,
                r.next() % 24,
                r.next() % 60,
                r.next() % 20,
                r.next() % 0xFF_FFFF,
                states[r.next() as usize % states.len()],
                r.next() % 1_000_000_000,
            )
            .into_bytes()
        })
        .collect()
}

fn zdict_run(t: &mut T) {
    use compress::stream::{Decode, Encode, Error, Flush, Status};
    use zstd::Dictionary;
    let mut r = Rng(0x2545_F491_4F6C_DD1D);
    let recs = records(&mut r, 1500);
    let (learn, test) = recs.split_at(1200);
    let refs: Vec<&[u8]> = learn.iter().map(|s| &s[..]).collect();
    let dict = Dictionary::train(&refs, 16 << 10);
    t.check("zstd dictionary trained", dict.as_ref().is_some_and(|d| d.has_tables() && d.id() >= 32768 && d.to_bytes().len() <= 16 << 10));
    let Some(dict) = dict else { return };
    let again = Dictionary::train(&refs, 16 << 10);
    t.check("zstd dictionary training is deterministic", again.is_some_and(|d| d.to_bytes() == dict.to_bytes()));
    let bytes = dict.to_bytes();
    let back = Dictionary::parse(&bytes);
    t.check("zstd dictionary parse(to_bytes())", back.as_ref().is_some_and(|d| d.id() == dict.id() && d.content() == dict.content() && d.has_tables()));
    // every test record: back with the dictionary, smaller than without, and the frame names it
    let (mut with, mut without, mut raw) = (0usize, 0usize, 0usize);
    let mut ok = true;
    for s in test {
        let c = zstd::compress_with_dict(s, 3, &dict);
        ok &= zstd::decompress_with_dict(&c, s.len(), &dict).as_deref() == Some(&s[..]) && zstd::dictionary_id(&c) == Some(dict.id());
        ok &= zstd::decompress(&c, 1 << 20).is_none(); // it needs the dictionary
        with += c.len();
        without += zstd::compress(s, 3).len();
        raw += s.len();
    }
    t.check("zstd with a dictionary: 300 records back", ok);
    t.check(&alloc::format!("zstd with a dictionary: records at least 2x smaller than without ({raw} -> {without} without, {with} with)"), with * 2 <= without);
    // the stream encoder with a size gives the same bytes, the stream decoder takes them in pieces
    let s = &test[7];
    let one = zstd::compress_with_dict(s, 3, &dict);
    let mut e = zstd::Encoder::new(3).with_size(s.len() as u64).with_dictionary(&dict);
    let mut out = alloc::vec![0u8; 4096];
    let st = e.encode(s, &mut out, Flush::Finish);
    t.check("zstd stream encoder with_dictionary: the bytes of compress_with_dict", st.is_ok_and(|st| st.status == Status::End && out[..st.written] == one[..]));
    let mut d = zstd::Decoder::new().with_dictionary(dict.clone());
    let (mut got, mut o) = (Vec::new(), [0u8; 37]);
    let mut p = 0;
    let mut fine = true;
    while p < one.len() || got.len() < s.len() {
        let k = (one.len() - p).min(5);
        match d.decode(&one[p..p + k], &mut o) {
            Ok(st) => {
                p += st.read;
                got.extend_from_slice(&o[..st.written]);
                if st.status == Status::End {
                    break;
                }
            }
            Err(_) => {
                fine = false;
                break;
            }
        }
    }
    t.check("zstd stream decoder with_dictionary, in pieces", fine && got == *s);
    // several blocks with the dictionary: the tables carry on
    let big: Vec<u8> = recs.concat();
    for level in [1, 3, 9] {
        let c = zstd::compress_with_dict(&big, level, &dict);
        t.check(&alloc::format!("zstd {} KiB with a dictionary level {level}", big.len() >> 10), zstd::decompress_with_dict(&c, big.len(), &dict).as_deref() == Some(&big[..]));
    }
    // another dictionary, none, the wrong one
    let other = Dictionary::train(&refs[..600], 8 << 10).unwrap();
    let c = zstd::compress_with_dict(&test[0], 3, &dict);
    t.check("zstd: a frame with another dictionary", other.id() != dict.id() && zstd::decompress_with_dict(&c, 1 << 20, &other).is_none());
    let mut d = zstd::Decoder::new().with_dictionary(other.clone());
    t.check("zstd stream decoder: a dictionary not given", d.decode(&c, &mut [0u8; 64]) == Err(Error::Dictionary));
    let mut d = zstd::Decoder::new().with_dictionary(other.clone()).with_dictionary(dict.clone());
    let mut o = alloc::vec![0u8; 4096];
    t.check("zstd stream decoder: the dictionary chosen by its ID", d.decode(&c, &mut o).is_ok_and(|st| o[..st.written] == test[0][..]));
    // raw content: the frame names no dictionary, the decoder must be given it
    let rawd = Dictionary::raw(&learn[..50].concat());
    let c = zstd::compress_with_dict(&test[1], 3, &rawd);
    t.check("zstd raw content dictionary", rawd.id() == 0 && zstd::dictionary_id(&c).is_none() && zstd::decompress_with_dict(&c, 1 << 20, &rawd).as_deref() == Some(&test[1][..]));
    t.check("zstd raw content: parse of bytes without the magic", Dictionary::parse(b"just some text that is content").is_some_and(|d| d.id() == 0 && !d.has_tables()));
    // 110000 empty frames of 9 bytes under a dictionary of 1 MiB: its content stands before each
    // frame's output without being copied there (110 GB of copies), in both decoders
    let big_dict = Dictionary::raw(&alloc::vec![7u8; 1 << 20]);
    let frames = [0x28, 0xB5, 0x2F, 0xFD, 0x20, 0x00, 0x01, 0x00, 0x00].repeat(110_000);
    let t0 = plat::time_us();
    let one = zstd::decompress_with_dict(&frames, 1 << 20, &big_dict);
    let mut d = zstd::Decoder::new().with_dictionary(big_dict.clone());
    let st = d.decode(&frames, &mut [0u8; 64]);
    let us = plat::time_us().wrapping_sub(t0);
    let ok = one.as_deref() == Some(&[][..]) && st.is_ok_and(|s| s.read == frames.len() && s.written == 0) && d.frames() == 110_000;
    t.check(&alloc::format!("zstd: 110000 empty frames under a 1 MiB dictionary in {} ms", us / 1000), ok && us < 1_000_000);
    // a damaged dictionary is refused or, read, never breaks a decoder
    let mut sound = true;
    let mut refused = 0;
    for k in 0..400 {
        let mut b = bytes.clone();
        let cut = 8 + (r.next() as usize) % (bytes.len() - dict.content().len() - 8);
        if k % 2 == 0 {
            b.truncate(cut);
        } else {
            b[cut] ^= 1 << (r.next() % 8);
        }
        match Dictionary::parse(&b) {
            None => refused += 1,
            Some(dd) => {
                let c = zstd::compress_with_dict(&test[k % 300], 3, &dd);
                sound &= zstd::decompress_with_dict(&c, 1 << 20, &dd).as_deref() == Some(&test[k % 300][..]);
            }
        }
    }
    t.check(&alloc::format!("zstd damaged dictionaries: {refused} of 400 refused, the rest still round trip"), sound && refused > 100);
    // damaged frames with a dictionary: one-shot and stream agree, nothing above the limit
    let base = zstd::compress_with_dict(&big[..60_000], 3, &dict);
    let mut agree = true;
    for _ in 0..1000 {
        let mut m = base.clone();
        let i = r.next() as usize % m.len();
        m[i] ^= 1 << (r.next() % 8);
        let a = zstd::decompress_with_dict(&m, 1 << 20, &dict);
        let mut d = zstd::Decoder::new().with_dictionary(dict.clone());
        let mut o = alloc::vec![0u8; 1 << 20];
        let b = d.decode(&m, &mut o).ok().filter(|st| st.status == Status::End).map(|st| o[..st.written].to_vec());
        agree &= a == b;
    }
    t.check("zstd damaged frames with a dictionary: one-shot and stream agree", agree);
}
