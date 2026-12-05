// hostile -- codectest --hostile: crafted JPEG XL / JPEG XR inputs (built here, a few bytes to a
// few KB) that the decoders must refuse quickly, without a panic and without allocating or
// working far beyond the input or the pixel budget; and controls: the same kind of input made
// valid, and encoder round trips, still decode.  Exit code 1 when a check fails.
//
//   jpeg_scans       20000 empty scans of a 2048 x 2048 progressive JPEG with restarts (200 KB)
//   png_iccp         60 iCCP chunks, each a zlib bomb past the 16 MB metadata limit (1 MB)
//   jxl_box64        a container box with a 64-bit size reaching to the end of u64 (28 bytes)
//   jxl_crop         a frame of its own size (custom crop) larger than the pixel budget
//   jxl_palettes     273 palette transforms of 137727 entries each on a 1 x 1 image
//   jxl_squeeze      65416 squeeze steps on one channel of a 1 x 1 image (74 KB), 65120 on a
//                    palette's meta channel (no shift to count)
//   jxl_spline_rows  the spline draw cache of a frame 2^30 rows high
//   jxl_patch_area   20480 patches of 128 x 128 on a 128 x 128 frame
//   jxr_index        a 16384 x 16384 image with an index table and no tile data (86 bytes)
//   jxl_icc          (U25, found by fuzzing) 229 bytes announcing an ICC profile far over 16 MiB
//                    whose histogram codes each byte in no bits (it took 4 s and 256 MiB);
//                    the writer refuses a profile past that bound (ERR_LIMIT); a profile whose
//                    lutAtoB has 16 inputs of 255 grid points is written (its CLUT's size
//                    overflowed in the writer's ICC prediction)
//   jxl_rt, jxr_rt   controls: the encoders' files decode (exactly when lossless)
//   jp2_box64        a JP2 box whose 64-bit size wraps the next box to the start (28 bytes)
//   jp2_ppm          PPM and PPT segments of length 2 (no Zppm / Zppt)
//   jp2_cut          a tile-part cut after each byte of its data, that byte made 0xFF
//   jp2_layers       8192 empty components, 65535 layers, 33 resolutions (LRCP, RLCP; 25 KB)
//   jp2_poc          7281 POC volumes over all of them (88 KB); again with one component that
//                    has a packet per layer (the passes count until the budget ends them)
//   jp2_precincts    2 million empty packets of 1 x 1 precincts (2 MB of zeros)
//   jp2_mem          Options::max_mem and the codec's ImgDec::maxmem against a 4096 x 4096 image,
//                    and against a header of 2^32 - 1 x 2^30 (U25)
//
// --only NAME runs the groups above whose names start with NAME.  (build_rs.py test codectest
// runs it through tests/hostile.uis; --script is ignored)

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::AtomicU32;

use gfx::FMT_ARGB;
use img_core::{ImgDec, ImgMeta, ImgOpt, Surface, ERR_HDR, ERR_LIMIT, ERR_TRUNC, IOF_EMBED_ICC, IOF_LOSSLESS};
use img_jxl::ewr::Jw;
use img_jxl::writer::IOF_JXL_PROGRESSIVE;

// JPEG XL U32 distributions (offset, bits) x 4
static D_SIZE: [u32; 8] = [1, 9, 1, 13, 1, 18, 1, 30];
static D_BITS: [u32; 8] = [8, 0, 10, 0, 12, 0, 1, 6];
static D_NEC: [u32; 8] = [0, 0, 1, 0, 2, 4, 1, 12];
static D_0123: [u32; 8] = [0, 0, 1, 0, 2, 0, 3, 0];
static D_1248: [u32; 8] = [1, 0, 2, 0, 4, 0, 8, 0];
static D_PASSES: [u32; 8] = [1, 0, 2, 0, 3, 0, 4, 3];
static D_ORIGIN: [u32; 8] = [0, 8, 256, 11, 2304, 14, 18688, 30];
static D_BMODE: [u32; 8] = [0, 0, 1, 0, 2, 0, 3, 2];
static D_NAME: [u32; 8] = [0, 0, 0, 4, 16, 5, 48, 10];
static D_TOC: [u32; 8] = [0, 10, 1024, 14, 17408, 22, 4211712, 30];
static D_NT: [u32; 8] = [0, 0, 1, 0, 2, 4, 18, 8];
static D_BEGIN: [u32; 8] = [0, 3, 8, 6, 72, 10, 1096, 13];
static D_NUMC: [u32; 8] = [1, 0, 3, 0, 4, 0, 1, 13];
static D_NBCOL: [u32; 8] = [0, 8, 256, 10, 1280, 12, 5376, 16];
static D_NBDELTA: [u32; 8] = [0, 0, 1, 8, 257, 10, 1281, 16];
static D_NSQ: [u32; 8] = [0, 0, 1, 4, 9, 6, 41, 8];
static D_SQNC: [u32; 8] = [1, 0, 2, 0, 3, 0, 4, 4];

/// (U25) a codestream announcing an ICC profile far over 16 MiB, each byte coded in no bits: the
/// header allocated and decoded it (4 s, 256 MiB); libFuzzer's minimal input
static JXL_ICC_HUGE: [u8; 229] = [
    0xff, 0x0a, 0x05, 0xbc, 0x88, 0x04, 0xe0, 0x5b, 0xb7, 0xff, 0xff, 0xff, 0x0a, 0xa9, 0x02, 0xa0, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2a, 0x1e,
    0x0c, 0x00, 0x13, 0x08, 0x00, 0x58, 0x53, 0x01, 0x00, 0x00, 0xa0, 0x40, 0x01, 0x00, 0x00, 0xa8, 0xaa, 0xaa, 0x4a, 0x55, 0x55, 0xd5, 0x10, 0x47,
    0x34, 0x3d, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x1b, 0x00, 0xb8, 0xd0, 0xcc, 0xaa, 0x24, 0x8a, 0x8b, 0x95, 0x08, 0x4a, 0x82, 0x82, 0x82, 0x82,
    0xfb, 0x14, 0xc6, 0x30, 0xc6, 0x30, 0xc6, 0x18, 0x63, 0x0c, 0x01, 0x00, 0x00, 0x00, 0xee, 0x33, 0x18, 0x63, 0x8c, 0x31, 0x86, 0x61, 0x8c, 0x55,
    0x01, 0x00, 0x00, 0x00, 0x4e, 0x92, 0x24, 0x49, 0x92, 0x24, 0x49, 0x9d, 0x24, 0x49, 0x92, 0x24, 0x49, 0x9d, 0x24, 0x49, 0x92, 0x24, 0x49, 0x4b,
    0x87, 0x9d, 0x24, 0x49, 0x92, 0x24, 0x49, 0x9d, 0x24, 0x49, 0x92, 0x24, 0x49, 0x92, 0x3a, 0x49, 0x92, 0x24, 0x49, 0x92, 0x5e, 0x63, 0x3b, 0x40,
    0x92, 0x24, 0x49, 0x92, 0x3a, 0x49, 0x92, 0x24, 0xff, 0x0a, 0x58, 0x0a, 0x0a, 0x0a, 0x0a, 0x8c, 0x8c, 0x0f, 0x82, 0x82, 0x82, 0x82, 0x82, 0x62,
    0x03, 0x2f, 0x00, 0x17, 0x9a, 0x59, 0x27, 0x00, 0xc0, 0x04, 0x01, 0x0d, 0x26, 0xe2, 0x88, 0xc6, 0x82, 0x82, 0x82, 0x82, 0x82, 0x82, 0x62, 0x03,
    0x2f, 0x00, 0x17, 0x9a, 0x59, 0x95, 0x44, 0x71, 0xb1, 0x12, 0x41, 0x49, 0x50, 0x50, 0x50, 0x24, 0x01, 0x00, 0x00, 0x89, 0x7b, 0x96, 0xff, 0x71,
    0x3e, 0x85, 0x30, 0x09, 0xab, 0x00, 0xa2, 0x74, 0x8a, 0x2a, 0x34, 0x70, 0x01,
];

const JFT_REGULAR: u32 = 0;
const JFT_REFONLY: u32 = 2;
const JFF_PATCHES: u32 = 2;
/// a refusal must come within this many microseconds
const QUICK_US: u64 = 1_000_000;

struct H {
    ok: u32,
    failed: u32,
    only: Option<String>, // --only NAME: the groups whose names start with NAME
}

impl H {
    fn on(&self, name: &str) -> bool {
        self.only.as_ref().is_none_or(|o| name.starts_with(o.as_str()))
    }

    fn check(&mut self, name: &str, cond: bool, what: String) {
        if cond {
            self.ok += 1;
            plat::write_stdout(format!("ok   {name}: {what}\n").as_bytes());
        } else {
            self.failed += 1;
            plat::write_stdout(format!("FAIL {name}: {what}\n").as_bytes());
        }
    }

    /// f() must give the error `want`, within QUICK_US
    fn refuse(&mut self, name: &str, want: i32, f: impl FnOnce() -> i32) {
        let t0 = plat::time_us();
        let r = f();
        let us = plat::time_us().wrapping_sub(t0);
        self.check(name, r == want && us < QUICK_US, format!("result {r} (want {want}) in {} ms", us / 1000));
    }
}

/// a JPEG XL decode with that pixel budget (0 = the default): (result, w, h)
fn jxl_dec(data: &[u8], maxpx: u64) -> (i32, i32, i32) {
    let dec = ImgDec { maxpx, ..Default::default() };
    let (mut sf, mut m) = (Surface::default(), ImgMeta::default());
    let r = img_jxl::decode(data, &mut sf, &dec, &mut m);
    (r, sf.w, sf.h)
}

/// a JPEG XR decode, with a cancel flag or not
fn jxr_dec(data: &[u8], cancel: Option<&AtomicU32>) -> (i32, Surface) {
    let dec = ImgDec { cancel, ..Default::default() };
    let (mut sf, mut m) = (Surface::default(), ImgMeta::default());
    let r = img_jxr::decode(data, &mut sf, &dec, &mut m);
    (r, sf)
}

fn done(mut w: Jw) -> Vec<u8> {
    w.pad();
    w.buf
}

// ------------------------------------------------------------------ JPEG XL writer pieces

/// the codestream's image headers: w x h, 8-bit integer samples, no XYB, sRGB, no extra
/// channels; byte aligned
fn jxl_head(w: &mut Jw, xs: u32, ys: u32) {
    w.bits(0x0AFF, 16);
    w.bits(0, 1); // SizeHeader: not div8
    w.u32(ys, &D_SIZE);
    w.bits(0, 3); // no ratio
    w.u32(xs, &D_SIZE);
    w.bits(0, 1); // ImageMetadata: not all_default
    w.bits(0, 1); // no extra fields
    w.bits(0, 1); // integer samples
    w.u32(8, &D_BITS);
    w.bits(1, 1); // modular_16_bit_buffers
    w.u32(0, &D_NEC);
    w.bits(0, 1); // xyb_encoded
    w.bits(1, 1); // colour encoding all_default (sRGB)
    w.u64(0); // extensions
    w.bits(1, 1); // TransformData all_default
    w.pad();
}

/// a modular frame (one pass, no YCbCr, no upsampling, no loop filters, blend mode replace):
/// header, a TOC of one section, the section
fn jxl_frame(w: &mut Jw, typ: u32, flags: u32, crop: Option<(u32, u32)>, last: bool, sec: &[u8]) {
    w.bits(0, 1); // not all_default
    w.u32(typ, &D_0123);
    w.bits(1, 1); // modular
    w.u64(flags);
    w.bits(0, 1); // no YCbCr
    w.u32(1, &D_1248); // upsampling 1
    w.bits(1, 2); // group size shift 1 (256)
    if typ != JFT_REFONLY {
        w.u32(1, &D_PASSES);
    }
    match crop {
        Some((xs, ys)) => {
            w.bits(1, 1);
            if typ != JFT_REFONLY {
                w.u32(0, &D_ORIGIN); // x0, y0 = 0
                w.u32(0, &D_ORIGIN);
            }
            w.u32(xs, &D_ORIGIN);
            w.u32(ys, &D_ORIGIN);
        }
        None => w.bits(0, 1),
    }
    let last = typ == JFT_REGULAR && last;
    if typ == JFT_REGULAR {
        w.u32(0, &D_BMODE); // replace (the crops here are not partial: no source)
        w.bits(last as u64, 1);
    }
    if !last {
        w.u32(0, &D_0123); // save as reference 0
        w.bits(1, 1); // before the colour transform
    }
    w.u32(0, &D_NAME);
    w.bits(0, 1); // loop filter: not all_default
    w.bits(0, 1); // no gaborish
    w.bits(0, 2); // no EPF
    w.u64(0); // loop filter extensions
    w.u64(0); // frame header extensions
    w.bits(0, 1); // TOC: no permutation
    w.pad();
    w.u32(sec.len() as u32, &D_TOC);
    w.pad();
    w.data(sec);
}

/// an entropy code whose every symbol is 0: prefix codes, one cluster of one symbol
fn ent_zero(w: &mut Jw, nctx: u32) {
    w.bits(0, 1); // no LZ77
    if nctx > 1 {
        w.bits(1, 1); // simple context map, 0 bits per entry
        w.bits(0, 2);
    }
    w.bits(1, 1); // prefix codes
    w.bits(15, 4); // HybridUintConfig: split exponent 15
    w.bits(0, 1); // alphabet size 1
}

fn varlen3(w: &mut Jw, v: u32) {
    if v == 0 {
        w.bits(0, 1);
        return;
    }
    let n = 31 - v.leading_zeros();
    w.bits(1, 1);
    w.bits(n as u64, 3);
    if n != 0 {
        w.bits((v - (1 << n)) as u64, n);
    }
}

/// an entropy code whose context i always gives vals[i] (< 256, at most 8 distinct values):
/// ANS, one single-symbol histogram per value (no bits per symbol), then the reader's initial
/// state
fn ent_const(w: &mut Jw, vals: &[u32]) {
    let mut cl: Vec<u32> = Vec::new();
    let mut map = Vec::new();
    for &v in vals {
        let k = match cl.iter().position(|&c| c == v) {
            Some(k) => k,
            None => {
                cl.push(v);
                cl.len() - 1
            }
        };
        map.push(k as u64);
    }
    w.bits(0, 1); // no LZ77
    w.bits(1, 1); // simple context map, 3 bits per entry
    w.bits(3, 2);
    for &k in &map {
        w.bits(k, 3);
    }
    w.bits(0, 1); // ANS
    w.bits(3, 2); // log alphabet size 8
    for _ in &cl {
        w.bits(8, 4); // split exponent 8
    }
    for &v in &cl {
        w.bits(1, 1); // simple histogram of one symbol
        w.bits(0, 1);
        varlen3(w, v);
    }
    w.bits(0x13_0000, 32); // ANS state (stays: one symbol)
}

/// a modular transform of the group header
#[derive(Clone)]
enum Tr {
    /// a palette of channel 0: nb_colours, nb_deltas
    Pal(u32, u32),
    /// squeeze steps: horizontal, in place, begin channel, number of channels
    Sq(Vec<[u32; 4]>),
}

/// the rest of a single-group modular frame's section: default DC quantisation, no global
/// tree; the group header with these transforms, a one-leaf tree (zero predictor), every
/// sample 0
fn jxl_modular(w: &mut Jw, trs: &[Tr]) {
    w.bits(1, 1); // default DC quantisation
    w.bits(0, 1); // no global tree
    w.bits(0, 1); // group: local tree
    w.bits(1, 1); // default weighted predictor header
    w.u32(trs.len() as u32, &D_NT);
    for tr in trs {
        match tr {
            Tr::Pal(nc, nd) => {
                w.u32(1, &D_0123); // palette
                w.u32(0, &D_BEGIN);
                w.u32(1, &D_NUMC);
                w.u32(*nc, &D_NBCOL);
                w.u32(*nd, &D_NBDELTA);
                w.bits(0, 4); // predictor 0
            }
            Tr::Sq(steps) => {
                w.u32(2, &D_0123); // squeeze
                w.u32(steps.len() as u32, &D_NSQ);
                for s in steps {
                    w.bits(s[0] as u64, 1);
                    w.bits(s[1] as u64, 1);
                    w.u32(s[2], &D_BEGIN);
                    w.u32(s[3], &D_SQNC);
                }
            }
        }
    }
    ent_zero(w, 6); // tree: one leaf
    ent_zero(w, 1); // samples
}

/// a w x h RGB image of one modular frame with these transforms
fn jxl_modular_file(xs: u32, ys: u32, trs: &[Tr]) -> Vec<u8> {
    jxl_modular_frames(xs, ys, &[trs.to_vec()])
}

/// a w x h RGB image of modular frames, each with its transforms (all but the last saved as
/// reference 0, not shown)
fn jxl_modular_frames(xs: u32, ys: u32, frames: &[Vec<Tr>]) -> Vec<u8> {
    let mut w = Jw::new();
    jxl_head(&mut w, xs, ys);
    for (i, trs) in frames.iter().enumerate() {
        let mut s = Jw::new();
        jxl_modular(&mut s, trs);
        jxl_frame(&mut w, JFT_REGULAR, 0, None, i + 1 == frames.len(), &done(s));
    }
    done(w)
}

/// a w x h RGB image of one modular frame with these palettes (nb_colours, nb_deltas)
fn jxl_palette_file(xs: u32, ys: u32, palettes: &[(u32, u32)]) -> Vec<u8> {
    jxl_modular_file(xs, ys, &palettes.iter().map(|&(c, d)| Tr::Pal(c, d)).collect::<Vec<_>>())
}

/// the steps in transforms of at most 296 (D_NSQ's largest)
fn sq_transforms(steps: &[[u32; 4]]) -> Vec<Tr> {
    steps.chunks(296).map(|c| Tr::Sq(c.to_vec())).collect()
}

/// a 16 x 16 image whose frame has its own size xs x ys (origin 0, 0); data: with the section
fn jxl_crop_file(xs: u32, ys: u32, data: bool) -> Vec<u8> {
    let mut w = Jw::new();
    jxl_head(&mut w, 16, 16);
    let sec = if data {
        let mut s = Jw::new();
        jxl_modular(&mut s, &[]);
        done(s)
    } else {
        Vec::new()
    };
    jxl_frame(&mut w, JFT_REGULAR, 0, Some((xs, ys)), true, &sec);
    let mut d = done(w);
    d.extend_from_slice(&[0; 8]);
    d
}

/// a 128 x 128 image: a reference frame (saved before the colour transform), then a frame with
/// nref patches of the whole reference frame, cnt positions each (all at 0, 0; mode add)
fn jxl_patch_file(nref: u32, cnt: u32) -> Vec<u8> {
    let mut w = Jw::new();
    jxl_head(&mut w, 128, 128);
    let mut s = Jw::new();
    jxl_modular(&mut s, &[]);
    jxl_frame(&mut w, JFT_REFONLY, 0, None, false, &done(s));
    let mut s = Jw::new();
    // contexts: count, reference, size - 1, ref position, first position, mode, offsets,
    // positions - 1, alpha, clamp
    ent_const(&mut s, &[nref, 0, 127, 0, 0, 2, 0, cnt - 1, 0, 0]);
    jxl_modular(&mut s, &[]);
    jxl_frame(&mut w, JFT_REGULAR, JFF_PATCHES, None, true, &done(s));
    done(w)
}

// ------------------------------------------------------------------ JPEG XR writer pieces

/// a JPEG XR file: the container with the size and the codestream
fn jxr_file(xs: u32, ys: u32, cs: &[u8]) -> Vec<u8> {
    let mut d = vec![0x49, 0x49, 0xBC, 0x01, 8, 0, 0, 0];
    d.extend_from_slice(&4u16.to_le_bytes());
    let ioff = 8 + 2 + 4 * 12 + 4;
    for (tag, v) in [(0xBC80u16, xs), (0xBC81, ys), (0xBCC0, ioff), (0xBCC1, cs.len() as u32)] {
        d.extend_from_slice(&tag.to_le_bytes());
        d.extend_from_slice(&4u16.to_le_bytes()); // LONG
        d.extend_from_slice(&1u32.to_le_bytes());
        d.extend_from_slice(&v.to_le_bytes());
    }
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(cs);
    d
}

/// a codestream: Y_ONLY 8 bits, DC band only, uniform DC QP 0, short header, one tile, an index
/// table of one entry (its VLW_ESC bytes), SubsequentBytes 0, then the tile data
fn jxr_cs(xs: u32, ys: u32, entry: &[u8], tile: &[u8]) -> Vec<u8> {
    let mut c = b"WMPHOTO\0".to_vec();
    c.extend_from_slice(&[0x10, 0x04, 0x80, 0x01]); // version 1; index table; short header; YONLY, BD8
    c.extend_from_slice(&((xs - 1) as u16).to_be_bytes());
    c.extend_from_slice(&((ys - 1) as u16).to_be_bytes());
    c.extend_from_slice(&[0x03, 0x80, 0x00]); // plane: YONLY, DC only, DC QP uniform 0
    c.extend_from_slice(&[0x00, 0x01]); // index table start code
    c.extend_from_slice(entry);
    c.extend_from_slice(&[0x00, 0x00]);
    c.extend_from_slice(tile);
    c
}

/// an opaque w x h test image: few colours (palette) or a gradient with a pattern
fn test_image(w: i32, h: i32, few: bool) -> Surface {
    let mut sf = Surface::new(w, h, FMT_ARGB);
    let s = sf.stride as usize;
    for y in 0..h as usize {
        for x in 0..w as usize {
            let v: u32 = if few {
                [0xFF20_4060, 0xFFFF_FFFF, 0xFF00_0000, 0xFFC0_3010, 0xFF10_A0F0][(x / 5 + y / 7 + (x * y) % 3) % 5]
            } else {
                0xFF00_0000 | ((x * 4) as u32 & 255) << 16 | ((y * 3) as u32 & 255) << 8 | (((x ^ y) * 7) as u32 & 255)
            };
            sf.px[y * s + x * 4..y * s + x * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    sf
}

fn same_pixels(a: &Surface, b: &Surface) -> bool {
    if a.w != b.w || a.h != b.h {
        return false;
    }
    let rb = a.w as usize * 4;
    (0..a.h as usize).all(|y| {
        a.px[y * a.stride as usize..y * a.stride as usize + rb] == b.px[y * b.stride as usize..y * b.stride as usize + rb]
    })
}

// ------------------------------------------------------------------ checks

/// a progressive grey JPEG of w x h with a restart interval of 1 MCU and `scans` DC scans
/// without any entropy-coded data (each SOS segment straight after the last)
fn jpeg_empty_scans(w: u16, h: u16, scans: usize) -> Vec<u8> {
    let mut d = vec![0xFF, 0xD8];
    d.extend_from_slice(&[0xFF, 0xDB, 0, 67, 0]); // DQT: table 0, all 1
    d.extend_from_slice(&[1u8; 64]);
    d.extend_from_slice(&[0xFF, 0xC2, 0, 11, 8]); // SOF2: 8 bits, h, w, 1 component (id 1, 1x1, table 0)
    d.extend_from_slice(&h.to_be_bytes());
    d.extend_from_slice(&w.to_be_bytes());
    d.extend_from_slice(&[1, 1, 0x11, 0]);
    d.extend_from_slice(&[0xFF, 0xDD, 0, 4, 0, 1]); // DRI: 1 MCU
    for _ in 0..scans {
        d.extend_from_slice(&[0xFF, 0xDA, 0, 8, 1, 1, 0x00, 0, 0, 0x00]); // SOS: DC first of component 1
    }
    d.extend_from_slice(&[0xFF, 0xD9]);
    d
}

pub fn run(only: Option<&str>) -> i32 {
    let mut t = H { ok: 0, failed: 0, only: only.map(String::from) };

    // 0: 20000 empty scans of a 2048 x 2048 progressive JPEG (200 KB): each went over every
    // block (the restart interval keeps it going) -- about 1.3e9 blocks; now the scans stop at
    // 64 x the image's blocks and the image so far comes back
    if t.on("jpeg_scans") {
        let d = jpeg_empty_scans(2048, 2048, 20_000);
        let t0 = plat::time_us();
        let r = img_jpeg::decode_fl(&d, 0);
        let us = plat::time_us().wrapping_sub(t0);
        t.check("jpeg_scans", r.as_ref().is_ok_and(|s| s.w == 2048 && s.h == 2048) && us < 4 * QUICK_US,
            format!("{} bytes: {} in {} ms", d.len(), if r.is_ok() { "the image" } else { "an error" }, us / 1000));
    }

    // 0b: 60 iCCP chunks, each inflating past the 16 MB metadata limit: every one was tried again
    // (about 32 MB of inflating each, two seconds); now the first one only, its profile dropped
    if t.on("png_iccp") {
        let bomb = img_core::deflate::zlib_deflate(&vec![0u8; 17 << 20], 9);
        let mut d = img_core::io::PNG_SIG.to_vec();
        img_png::put_chunk(&mut d, b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0]);
        let mut iccp = b"bomb\0\0".to_vec();
        iccp.extend_from_slice(&bomb);
        for _ in 0..60 {
            img_png::put_chunk(&mut d, b"iCCP", &iccp);
        }
        img_png::put_chunk(&mut d, b"IEND", &[]);
        let mut m = ImgMeta::default();
        let t0 = plat::time_us();
        let r = img_png::glue::scan(&d, &mut m, img_core::IMGD_ICC);
        let us = plat::time_us().wrapping_sub(t0);
        t.check("png_iccp", r == 0 && m.icc.is_empty() && m.w == 1 && us < QUICK_US / 4,
            format!("{} bytes: result {r}, profile {} bytes, in {} ms", d.len(), m.icc.len(), us / 1000));
    }

    // 1: box with a 64-bit size up to u64::MAX - 3 (the next box position overflowed)
    if t.on("jxl_box64") {
        let mut d = vec![0, 0, 0, 0x0C, b'J', b'X', b'L', b' ', 0x0D, 0x0A, 0x87, 0x0A];
        d.extend_from_slice(&1u32.to_be_bytes());
        d.extend_from_slice(b"jxlc");
        d.extend_from_slice(&(u64::MAX - 15).to_be_bytes());
        let mut m = ImgMeta::default();
        t.check("jxl_box64/probe", !img_jxl::probe(&d, &mut m), format!("{} bytes not recognised", d.len()));
        t.refuse("jxl_box64/decode", ERR_HDR, || jxl_dec(&d, 0).0);
    }

    // 2: a frame larger than the pixel budget (the image itself is within it)
    if t.on("jxl_crop") {
        let d = jxl_crop_file(64, 64, true);
        let (r, w, h) = jxl_dec(&d, 0);
        t.check("jxl_crop/control", r == 0 && w == 16 && h == 16, format!("64 x 64 frame on 16 x 16: result {r}, {w} x {h}"));
        t.refuse("jxl_crop/maxpx", ERR_LIMIT, || jxl_dec(&d, 1024).0);
        let d = jxl_crop_file(16384, 32768, false);
        t.refuse("jxl_crop/2^29", ERR_LIMIT, || jxl_dec(&d, 0).0);
    }

    // 3: palette channels beyond the image's samples (each below the old 2^20 threshold)
    if t.on("jxl_palettes") {
        let d = jxl_palette_file(1, 1, &[(1, 0)]);
        let (r, w, h) = jxl_dec(&d, 0);
        t.check("jxl_palettes/control", r == 0 && w == 1 && h == 1, format!("one palette: result {r}, {w} x {h}"));
        let d = jxl_palette_file(1, 1, &[(70911, 66816); 273]);
        t.refuse("jxl_palettes/273", ERR_LIMIT, || jxl_dec(&d, 0).0);
    }

    // 3b: squeeze steps on one 1 x 1 channel, each adding an empty channel (up to 65536, each
    // inserted into the middle of the list: 232 s from 74 KB); refused like libjxl: shift > 30
    if t.on("jxl_squeeze") {
        let d = jxl_modular_file(16, 16, &[Tr::Sq(vec![[1, 1, 0, 3], [0, 1, 0, 3]])]);
        let (r, w, h) = jxl_dec(&d, 0);
        t.check("jxl_squeeze/control", r == 0 && w == 16 && h == 16, format!("two squeezes: result {r}, {w} x {h}"));
        let d = jxl_modular_file(1, 1, &sq_transforms(&vec![[1, 1, 0, 1]; 221 * 296]));
        t.refuse("jxl_squeeze/1x1", ERR_HDR, || jxl_dec(&d, 0).0);
        // a palette's meta channel has no shift to count: the channel moves are (56 s before),
        // over all frames of the decode
        let meta = |steps: usize| {
            let mut trs = vec![Tr::Pal(1, 0)];
            trs.extend(sq_transforms(&vec![[1, 1, 0, 1]; steps]));
            trs
        };
        let (r, w, h) = jxl_dec(&jxl_modular_file(1, 1, &meta(1000)), 0);
        t.check("jxl_squeeze/meta_1000", r == 0 && w == 1 && h == 1, format!("1000 steps on the meta channel: result {r}, {w} x {h}"));
        let d = jxl_modular_file(1, 1, &meta(220 * 296));
        t.refuse("jxl_squeeze/meta", ERR_LIMIT, || jxl_dec(&d, 0).0);
        let (r, w, h) = jxl_dec(&jxl_modular_frames(1, 1, &[meta(4000)]), 0);
        t.check("jxl_squeeze/frames_1", r == 0 && w == 1 && h == 1, format!("one frame of 4000 steps: result {r}, {w} x {h}"));
        let d = jxl_modular_frames(1, 1, &vec![meta(4000); 6]);
        t.refuse("jxl_squeeze/frames_6", ERR_LIMIT, || jxl_dec(&d, 0).0);
    }

    // 4: the spline draw cache of a 2^30 rows high frame (no blobs)
    if t.on("jxl_spline_rows") {
        let q = img_jxl::spline::Quantized::default();
        let t0 = plat::time_us();
        let ok = img_jxl::spline::Splines::new(&q, 64, 1 << 30, 0.0, 1.0).is_ok_and(|s| s.is_empty());
        let us = plat::time_us().wrapping_sub(t0);
        t.check("jxl_spline_rows", ok && us < QUICK_US, format!("empty cache in {} ms", us / 1000));
    }

    // 5: patches whose rectangles cover the frame 20480 times
    if t.on("jxl_patch_area") {
        let d = jxl_patch_file(1, 1);
        let (r, w, h) = jxl_dec(&d, 0);
        t.check("jxl_patch_area/control", r == 0 && w == 128 && h == 128, format!("one patch: result {r}, {w} x {h}"));
        let d = jxl_patch_file(80, 256);
        t.refuse("jxl_patch_area/20480", ERR_LIMIT, || jxl_dec(&d, 0).0);
    }

    // 6: JPEG XR with an index table: the size against the data also there
    if t.on("jxr_index") {
        let d = jxr_file(16, 16, &jxr_cs(16, 16, &[0x00, 0x00], &[0x00, 0x00, 0x01, 0x00, 0, 0, 0, 0]));
        let (r, sf) = jxr_dec(&d, None);
        t.check("jxr_index/control", r == 0 && sf.w == 16 && sf.h == 16, format!("16 x 16: result {r}, {} x {}", sf.w, sf.h));
        let d = jxr_file(16384, 16384, &jxr_cs(16384, 16384, &[0xFF], &[]));
        t.refuse("jxr_index/absent", ERR_TRUNC, || jxr_dec(&d, None).0);
        // the cancel flag set: the tiles poll it (ERR_CANCEL), the refusal comes before the
        // buffers and the tiles (the decode used to end with ERR_TRUNC only after them)
        let stop = AtomicU32::new(1);
        t.refuse("jxr_index/before_tiles", ERR_TRUNC, || jxr_dec(&d, Some(&stop)).0);
    }

    if t.on("jxl_icc") {
        let mut m = ImgMeta::default();
        let t0 = plat::time_us();
        let known = img_jxl::probe(&JXL_ICC_HUGE, &mut m);
        let us = plat::time_us().wrapping_sub(t0);
        t.check("jxl_icc/probe", !known && us < QUICK_US, format!("{} bytes: recognised {known} in {} ms", JXL_ICC_HUGE.len(), us / 1000));
        let t0 = plat::time_us();
        let (r, _, _) = jxl_dec(&JXL_ICC_HUGE, 0);
        let us = plat::time_us().wrapping_sub(t0);
        t.check("jxl_icc/decode", r < 0 && us < QUICK_US, format!("result {r} in {} ms", us / 1000));
        // (review) the writer keeps to the same bound: a profile past ICC_MAXSIZE is refused,
        // not written into a file the decoder then refuses; one at the bound's scale below it
        // is written and read back
        let profile = |len: usize| {
            let mut p = alloc::vec![0u8; len];
            p[..4].copy_from_slice(&(len as u32).to_be_bytes());
            p[12..20].copy_from_slice(b"mntrRGB ");
            p[20..24].copy_from_slice(b"XYZ ");
            p[36..40].copy_from_slice(b"acsp");
            p
        };
        let src = test_image(9, 7, false);
        for (name, len, refused) in [("jxl_icc/write_huge", (img_jxl::icc::ICC_MAXSIZE + 1) as usize, true), ("jxl_icc/write_small", 4096, false)] {
            let m = ImgMeta { icc: profile(len), ..ImgMeta::default() };
            let opt = ImgOpt { quality: 100, flags: IOF_LOSSLESS | IOF_EMBED_ICC, meta: Some(&m), ..ImgOpt::from_bytes(&[]) };
            let mut out = Vec::new();
            let e = img_jxl::enc::encode(&src, &opt, &mut out);
            let ok = if refused { e == ERR_LIMIT } else { e == 0 && jxl_dec(&out, 0).0 == 0 };
            t.check(name, ok, format!("a profile of {len} bytes: result {e}, {} bytes", out.len()));
        }
        // (review) a profile's lutAtoB with 16 inputs of 255 grid points each: the size of its
        // CLUT overflowed usize in the writer's ICC prediction (eicc.rs, a panic where overflow
        // checks are on); the profile is written and read back
        let mut p = profile(512);
        p[128..132].copy_from_slice(&1u32.to_be_bytes()); // one tag
        p[132..136].copy_from_slice(b"A2B0");
        p[136..140].copy_from_slice(&144u32.to_be_bytes());
        p[140..144].copy_from_slice(&(512u32 - 144).to_be_bytes());
        p[144..148].copy_from_slice(b"mAB ");
        p[152] = 16; // inputs
        p[153] = 3; // outputs
        p[168..172].copy_from_slice(&32u32.to_be_bytes()); // the CLUT at 144 + 32
        p[176..192].fill(255); // grid points per input
        p[192] = 1; // one byte per entry
        let m = ImgMeta { icc: p, ..ImgMeta::default() };
        let opt = ImgOpt { quality: 100, flags: IOF_LOSSLESS | IOF_EMBED_ICC, meta: Some(&m), ..ImgOpt::from_bytes(&[]) };
        let mut out = Vec::new();
        let e = img_jxl::enc::encode(&src, &opt, &mut out);
        let r = if e == 0 { jxl_dec(&out, 0).0 } else { e };
        t.check("jxl_icc/write_clut_grid", r == 0, format!("16 inputs of 255 grid points: result {r}, {} bytes", out.len()));
    }
    // controls: the encoders' files (palettes, squeeze, VarDCT, JPEG XR) still decode
    if t.on("jxl_rt") {
        for (name, few, flags) in [
            ("jxl_rt/palette", true, IOF_LOSSLESS),
            ("jxl_rt/squeeze", false, IOF_LOSSLESS | IOF_JXL_PROGRESSIVE),
            ("jxl_rt/lossless", false, IOF_LOSSLESS),
        ] {
            let src = test_image(67, 45, few);
            let opt = ImgOpt { quality: 100, flags, ..ImgOpt::from_bytes(&[]) };
            let mut out = Vec::new();
            let e = img_jxl::enc::encode(&src, &opt, &mut out);
            let (mut sf, mut m) = (Surface::default(), ImgMeta::default());
            let r = if e == 0 { img_jxl::decode(&out, &mut sf, &ImgDec::default(), &mut m) } else { e };
            t.check(name, r == 0 && same_pixels(&src, &sf), format!("{} bytes: result {r}, exact", out.len()));
        }
        for (name, few) in [("jxl_rt/lossy_q90", false), ("jxl_rt/lossy_flat", true)] {
            let src = test_image(300, 200, few);
            let opt = ImgOpt { quality: 90, ..ImgOpt::from_bytes(&[]) };
            let mut out = Vec::new();
            let e = img_jxl::enc::encode(&src, &opt, &mut out);
            let (r, w, h) = if e == 0 { jxl_dec(&out, 0) } else { (e, 0, 0) };
            t.check(name, r == 0 && w == 300 && h == 200, format!("{} bytes: result {r}, {w} x {h}", out.len()));
        }
    }
    if t.on("jxr_rt") {
        let src = test_image(67, 45, false);
        let opt = ImgOpt { flags: IOF_LOSSLESS, ..ImgOpt::from_bytes(&[]) };
        let mut out = Vec::new();
        let e = img_jxr::enc::encode(&src, &opt, &mut out);
        let (r, sf) = if e == 0 { jxr_dec(&out, None) } else { (e, Surface::default()) };
        t.check("jxr_rt/lossless", r == 0 && same_pixels(&src, &sf), format!("{} bytes: result {r}, exact", out.len()));
    }
    // JPEG 2000 (third review): a box whose 64-bit size wrapped the next box in front of the
    // first went round forever; PPM / PPT segments too short for their Zppm / Zppt sliced past
    // their end; a tile cut right after a 0xFF of a packet header sliced past the data
    if t.on("jp2_box64") {
        let mut d = vec![0, 0, 0, 12, b'j', b'P', b' ', b' ', 0x0D, 0x0A, 0x87, 0x0A];
        d.extend_from_slice(&1u32.to_be_bytes());
        d.extend_from_slice(b"jp2h");
        // 12 + this = 2^64: the next box was at 0 again
        d.extend_from_slice(&(u64::MAX - 11).to_be_bytes());
        let (r, us) = jp2_dec(&d);
        t.check("jp2_box64", r.is_err() && us < QUICK_US, format!("{} bytes: {r:?} in {} ms", d.len(), us / 1000));
    }
    if t.on("jp2_ppm") {
        let (r, _) = jp2_dec(J2K_RGB);
        t.check("jp2_ppm/control", r.is_ok(), format!("the 8 x 8 codestream: {r:?}"));
        // in the main header, after SIZ (2 + 2 + 47 bytes): a PPM of length 2
        let d = insert_at(J2K_RGB, 51, &[0xFF, 0x60, 0x00, 0x02]);
        let (r, us) = jp2_dec(&d);
        t.check("jp2_ppm/main", r.is_err() && us < QUICK_US, format!("PPM without Zppm: {r:?}"));
        // in the tile-part header, after SOT: a PPT of length 2 (Psot four bytes more)
        let sot = jp2_sot(J2K_RGB);
        let mut d = insert_at(J2K_RGB, sot + 12, &[0xFF, 0x61, 0x00, 0x02]);
        let psot = u32::from_be_bytes([d[sot + 6], d[sot + 7], d[sot + 8], d[sot + 9]]) + 4;
        d[sot + 6..sot + 10].copy_from_slice(&psot.to_be_bytes());
        let (r, us) = jp2_dec(&d);
        t.check("jp2_ppm/tile", r.is_err() && us < QUICK_US, format!("PPT without Zppt: {r:?}"));
    }
    if t.on("jp2_cut") {
        // the tile-part cut after each byte of its data, that byte made 0xFF (Psot follows the
        // cut, EOC after it): every one decodes or is refused, none panics
        let sot = jp2_sot(J2K_RGB);
        let psot = u32::from_be_bytes([J2K_RGB[sot + 6], J2K_RGB[sot + 7], J2K_RGB[sot + 8], J2K_RGB[sot + 9]]) as usize;
        let (mut done, mut slowest) = (0, 0);
        for k in sot + 14..sot + psot {
            let mut d = J2K_RGB[..=k].to_vec();
            d[k] = 0xFF;
            d[sot + 6..sot + 10].copy_from_slice(&((k + 1 - sot) as u32).to_be_bytes());
            d.extend_from_slice(&[0xFF, 0xD9]);
            let (_, us) = jp2_dec(&d);
            slowest = slowest.max(us);
            done += 1;
        }
        t.check("jp2_cut", done == psot - 14 && slowest < QUICK_US, format!("{done} cut tiles, the slowest in {} ms", slowest / 1000));
    }
    // JPEG 2000 (third review, group 4): the layer-resolution orders passed over every component
    // in every layer and resolution, also over components without a precinct, at no cost; a
    // precinct's structures cost about a KB even when its packets are empty; Options had no
    // memory limit and the codec ignored ImgDec::maxmem
    // (on 1 x 1 at (1, 1) a component sub-sampled by 2 has no sample)
    let empty = J2k { x0: 1, y0: 1, x1: 2, y1: 2, comps: vec![(8, 2, 2); 8192], layers: 65535, levels: 32, ..J2k::default() };
    if t.on("jp2_layers") {
        for (name, prog) in [("jp2_layers/lrcp", 0u8), ("jp2_layers/rlcp", 1)] {
            let d = j2k(&J2k { prog, ..empty.clone() });
            let (r, us) = jp2_dec(&d);
            t.check(name, r.is_ok() && us < QUICK_US, format!("{} bytes: {} in {} ms", d.len(), if r.is_ok() { "decoded" } else { "refused" }, us / 1000));
        }
    }
    if t.on("jp2_poc") {
        // a POC segment full of volumes (9 bytes each with more than 256 components): every layer,
        // every resolution, every component, LRCP
        let mut vols = Vec::new();
        for _ in 0..7281 {
            vols.extend_from_slice(&[0, 0, 0, 0xFF, 0xFF, 33, 0, 0, 0]);
        }
        let mut poc = Vec::new();
        j2k_seg(&mut poc, 0x5F, &vols);
        let d = j2k(&J2k { main: poc.clone(), ..empty.clone() });
        let (r, us) = jp2_dec(&d);
        t.check("jp2_poc/empty", r.is_ok() && us < QUICK_US, format!("{} bytes: {r:?} in {} ms", d.len(), us / 1000));
        // component 0 has its 1 x 1 sample at the top resolution, one empty packet per layer:
        // each volume passes over its 65535 layers again until the budget of passes ends it
        let mut comps = vec![(8, 2, 2); 8192];
        comps[0] = (8, 1, 1);
        let d = j2k(&J2k { comps, main: poc, data: vec![0; 65535], ..empty.clone() });
        let (r, us) = jp2_dec(&d);
        // (2^28 passes: about 1.5 s; the old code went on for days)
        t.check("jp2_poc/live", r == Err(img_jp2::Error::Limit) && us < 8 * QUICK_US, format!("{} bytes: {r:?} in {} ms", d.len(), us / 1000));
    }
    if t.on("jp2_precincts") {
        // 2048 x 2048 with one level: 1 x 1 precincts at resolution 0, 2 x 2 at resolution 1 (one
        // sample of each band), each of the 2^21 packets one byte: empty
        let d = j2k(&J2k { x1: 2048, y1: 2048, levels: 1, precincts: Some(vec![0x00, 0x11]), data: vec![0; 1 << 21], ..J2k::default() });
        let (r, us) = jp2_dec(&d);
        t.check("jp2_precincts", r == Err(img_jp2::Error::Limit) && us < QUICK_US, format!("{} bytes: {r:?} in {} ms", d.len(), us / 1000));
    }
    if t.on("jp2_mem") {
        // 4096 x 4096 grey without data: 64 MB of samples, the plane being made twice that
        let d = j2k(&J2k { x1: 4096, y1: 4096, tw: 4096, th: 4096, levels: 5, ..J2k::default() });
        let dec = |m: u64| img_jp2::decode(&d, &img_jp2::Options { max_mem: m, ..img_jp2::Options::default() }).map(|i| i.width);
        t.check("jp2_mem/options", dec(128 << 20) == Err(img_jp2::Error::Limit) && dec(512 << 20) == Ok(4096) && dec(0) == Ok(4096), format!("128 MB: {:?}, 512 MB: {:?}, no limit: {:?}", dec(128 << 20), dec(512 << 20), dec(0)));
        let codec = |m: u64| {
            let mut sf = Surface::default();
            let mut meta = ImgMeta::default();
            let dec = ImgDec { maxmem: m, ..Default::default() };
            img_jp2::CODEC.decode.map_or(-1, |f| f(&d, &mut sf, &dec, &mut meta))
        };
        t.check("jp2_mem/codec", codec(128 << 20) == ERR_LIMIT && codec(1 << 30) == 0 && codec(0) == 0, format!("ImgDec::maxmem 128 MB: {}, 1 GB: {}, none: {}", codec(128 << 20), codec(1 << 30), codec(0)));
        // (U25, found by fuzzing) a SIZ of 2^32 - 1 x 2^30 under ImgDec::maxmem: the surface's
        // size overflowed u64 (a panic where overflow checks are on, as in a debug build)
        let huge = j2k(&J2k { x1: u32::MAX, y1: 1 << 30, ..J2k::default() });
        let mut sf = Surface::default();
        let r = img_jp2::CODEC.decode.map_or(-1, |f| f(&huge, &mut sf, &ImgDec { maxmem: 1 << 30, ..Default::default() }, &mut ImgMeta::default()));
        t.check("jp2_mem/huge", r == ERR_LIMIT, format!("4294967295 x 1073741824, ImgDec::maxmem 1 GB: {r}"));
    }
    plat::write_stdout(format!("hostile: {} of {} checks passed\n", t.ok, t.ok + t.failed).as_bytes());
    if t.failed != 0 { 1 } else { 0 }
}

/// a JPEG 2000 decode: what came out, in microseconds
fn jp2_dec(d: &[u8]) -> (Result<(), img_jp2::Error>, u64) {
    let t0 = plat::time_us();
    let r = img_jp2::decode(d, &img_jp2::Options::default()).map(|_| ());
    (r, plat::time_us().wrapping_sub(t0))
}

/// where the first SOT marker of a codestream is
fn jp2_sot(d: &[u8]) -> usize {
    d.windows(2).position(|w| w == [0xFF, 0x90]).unwrap_or(0)
}

/// a raw JPEG 2000 codestream to build (`j2k`)
#[derive(Clone)]
struct J2k {
    /// the image on the reference grid
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    /// one tile of tw x th at (0, 0) (0: as large as the image)
    tw: u32,
    th: u32,
    /// per component: precision, dx, dy
    comps: Vec<(u8, u8, u8)>,
    prog: u8,
    layers: u16,
    levels: u8,
    /// the precinct exponents per resolution (PPy << 4 | PPx), or none (2^15)
    precincts: Option<Vec<u8>>,
    /// more marker segments for the main header
    main: Vec<u8>,
    /// the data of the one tile-part
    data: Vec<u8>,
}

impl Default for J2k {
    fn default() -> J2k {
        J2k { x0: 0, y0: 0, x1: 8, y1: 8, tw: 0, th: 0, comps: vec![(8, 1, 1)], prog: 0, layers: 1, levels: 0, precincts: None, main: Vec::new(), data: Vec::new() }
    }
}

/// a marker segment 0xFF `m` with its length
fn j2k_seg(v: &mut Vec<u8>, m: u8, body: &[u8]) {
    v.extend_from_slice(&[0xFF, m]);
    v.extend_from_slice(&(body.len() as u16 + 2).to_be_bytes());
    v.extend_from_slice(body);
}

/// SIZ, COD (5/3, code-blocks of 64 x 64), QCD (no quantisation, one guard bit, exponent 8 per
/// band), the extra segments, SOT (Psot 0: to EOC), SOD, the data, EOC
fn j2k(j: &J2k) -> Vec<u8> {
    let mut v = vec![0xFF, 0x4F];
    let mut siz = vec![0, 0];
    let (tw, th) = (if j.tw == 0 { j.x1 } else { j.tw }, if j.th == 0 { j.y1 } else { j.th });
    for x in [j.x1, j.y1, j.x0, j.y0, tw, th, 0, 0] {
        siz.extend_from_slice(&x.to_be_bytes());
    }
    siz.extend_from_slice(&(j.comps.len() as u16).to_be_bytes());
    for &(prec, dx, dy) in &j.comps {
        siz.extend_from_slice(&[prec - 1, dx, dy]);
    }
    j2k_seg(&mut v, 0x51, &siz);
    let mut cod = vec![j.precincts.is_some() as u8, j.prog];
    cod.extend_from_slice(&j.layers.to_be_bytes());
    cod.extend_from_slice(&[0, j.levels, 4, 4, 0, 1]);
    cod.extend_from_slice(j.precincts.as_deref().unwrap_or(&[]));
    j2k_seg(&mut v, 0x52, &cod);
    let mut qcd = vec![0x20];
    qcd.resize(1 + 1 + 3 * j.levels as usize, 8 << 3);
    j2k_seg(&mut v, 0x5C, &qcd);
    v.extend_from_slice(&j.main);
    v.extend_from_slice(&[0xFF, 0x90, 0, 10, 0, 0, 0, 0, 0, 0, 0, 1, 0xFF, 0x93]);
    v.extend_from_slice(&j.data);
    v.extend_from_slice(&[0xFF, 0xD9]);
    v
}

/// `d` with `ins` put in at `at`
fn insert_at(d: &[u8], at: usize, ins: &[u8]) -> Vec<u8> {
    let mut v = d[..at].to_vec();
    v.extend_from_slice(ins);
    v.extend_from_slice(&d[at..]);
    v
}

// an 8 x 8 RGB codestream, lossless, one tile (the same as apps/pdftest/src/rdraw.rs J2K_RGB: Pillow
// with OpenJPEG 2.5, `python tools/jp2_check.py --fixtures`)
const J2K_RGB: &[u8] = &[0xFF, 0x4F, 0xFF, 0x51, 0x00, 0x2F, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x07, 0x01, 0x01, 0x07, 0x01, 0x01, 0x07, 0x01, 0x01, 0xFF, 0x52, 0x00, 0x0C, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x04, 0x04, 0x00, 0x01, 0xFF, 0x5C, 0x00, 0x07, 0x40, 0x40, 0x48, 0x48, 0x50, 0xFF, 0x64, 0x00, 0x25, 0x00, 0x01, 0x43, 0x72, 0x65, 0x61, 0x74, 0x65, 0x64, 0x20, 0x62, 0x79, 0x20, 0x4F, 0x70, 0x65, 0x6E, 0x4A, 0x50, 0x45, 0x47, 0x20, 0x76, 0x65, 0x72, 0x73, 0x69, 0x6F, 0x6E, 0x20, 0x32, 0x2E, 0x35, 0x2E, 0x34, 0xFF, 0x90, 0x00, 0x0A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5D, 0x00, 0x01, 0xFF, 0x93, 0xCF, 0xB4, 0x3C, 0x10, 0xCC, 0x4E, 0x0C, 0x04, 0xEC, 0x3D, 0x61, 0xE6, 0x13, 0x9C, 0x5C, 0x52, 0x33, 0x0F, 0xCF, 0xB4, 0x38, 0x06, 0x31, 0x3A, 0xE1, 0xF6, 0xBC, 0x75, 0x91, 0x87, 0x01, 0xE9, 0x44, 0x92, 0x7F, 0xCF, 0xB4, 0x38, 0x13, 0x8C, 0x45, 0x30, 0x14, 0x4D, 0x30, 0x11, 0x36, 0x09, 0x0C, 0x00, 0x02, 0x9F, 0xA3, 0xED, 0x05, 0x00, 0x0C, 0x78, 0x3B, 0x2E, 0x9F, 0xA1, 0xF5, 0x02, 0x80, 0x0F, 0x27, 0x97, 0x3C, 0x5B, 0xA1, 0xF5, 0x02, 0x80, 0x0F, 0x27, 0xA7, 0x14, 0x7F, 0xFF, 0xD9];
