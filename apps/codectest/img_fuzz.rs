// img_fuzz -- codectest --fuzz [--only NAME] (U25b): fixed-seed mutation fuzzing of the image decoders,
// each through its own decode (every frame up to 4, ICC, EXIF and XMP copied, straight and
// premultiplied), its probe and the generic img_core::io::decode_ex (frame 0 straight), under a
// pixel budget of 2^22 and 256 MiB of scratch. No call may panic or take QUICK_US or more (the
// unchanged seeds neither), and the process may not grow past fuzzkit::PEAK_MIB.
//
//   png bmp gif tiff tga dds webp avif heif jxl jxr pdn psd jpeg
//        seeds: the library's encoders on small synthetic images in every option they honour
//        (lossless and lossy, qualities, chroma, bit depths, interlace, RLE, mipmaps, DDS formats,
//        TIFF compressions, ICC / EXIF / XMP embedded), fixtures/ (png, jxl, pdn) and hand-made
//        files for what no encoder writes (BMP: OS/2, bitfields, RLE8, RLE4, 1 bit, V5 with alpha;
//        TGA: colour-mapped, RLE, grey, 16 bit; PSD: raw and RLE, grey, RGB, CMYK, 16 bit); mutated in bytes, in place (the sizes of boxes, chunks
//        and segments stay right) and by format: a PNG chunk changed with its CRC right, the
//        image data of a PNG inflated, changed and deflated again; a TIFF directory entry
//        changed
//   exif icc   the metadata readers on the blobs the decoders copy
//
// codectest --fuzz-file NAME FILE [--maxpx N] [--maxmem M] runs one file through codec NAME as the
// group does (with another pixel budget, 0: the library's default; another scratch budget in
// bytes, 0: none) and prints how long it took. The group "args" checks that its operands are
// taken out of the arguments before any option is looked at. JFLIB_FUZZ_SCALE=N runs N times the inputs;
// JFLIB_FUZZ_TRACE=1 names each input before it runs (fuzzkit.rs). (build_rs.py test codectest
// runs it through tests/fuzz.uis; --script is ignored)

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU64, Ordering};

use gfx::{Surface, FMT_ARGB};
use img_core::checksum::crc32;
use img_core::io::opt_init;
use img_core::*;

use crate::fuzzkit::{self, mutate, Rng, Run};

const QUICK_US: u64 = 1_000_000;

struct H {
    ok: u32,
    failed: u32,
    only: Option<String>,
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
}

/// the pixel budget of the decodes (--fuzz-file --maxpx N changes it; 0: the library's default)
static MAXPX: AtomicU64 = AtomicU64::new(1 << 22);
/// the codecs' scratch budget (ImgDec::maxmem), apart from the pixel budget
static MAXMEM: AtomicU64 = AtomicU64::new(256 << 20);

fn dec(frame: u32, flags: u32) -> ImgDec<'static> {
    let (maxpx, maxmem) = (MAXPX.load(Ordering::Relaxed), MAXMEM.load(Ordering::Relaxed));
    ImgDec { flags: flags | IMGD_ICC | IMGD_EXIF | IMGD_XMP, frame, hint: 0, maxpx, maxmem, cancel: None }
}

/// one input through everything a codec offers -> it decoded
fn call(c: &Codec, d: &[u8]) -> bool {
    if let Some(p) = c.probe {
        let _ = p(d, &mut ImgMeta::default());
    }
    let mut ok = false;
    if let Some(f) = c.decode {
        let mut frames = 1;
        let mut frame = 0;
        while frame < frames.min(4) {
            let mut sf = Surface::default();
            let mut m = ImgMeta { orient: 1, frames: 1, ..ImgMeta::default() };
            let flags = if frame % 2 == 1 { IMGD_STRAIGHT } else { 0 };
            if f(d, &mut sf, &dec(frame, flags), &mut m) != 0 {
                break;
            }
            ok = true;
            if !m.exif.is_empty() {
                exif_call(&m.exif);
            }
            if !m.icc.is_empty() {
                icc_call(&m.icc);
            }
            frames = m.frames.max(1);
            frame += 1;
        }
    }
    if let Some(s) = c.scan {
        let _ = s(d, &mut ImgMeta::default(), IMGD_ICC | IMGD_EXIF | IMGD_XMP);
    }
    // straight alpha on frame 0 too: single-frame formats (BMP and most others) never reach the
    // odd frames that the loop above decodes straight
    let _ = io::decode_ex(d, Some(&dec(0, IMGD_STRAIGHT)), Some(&mut ImgMeta::default()));
    ok
}

fn exif_call(d: &[u8]) -> bool {
    let (r, _) = exif::exif_read(d);
    let _ = exif::exif_orientation(d);
    let mut b = d.to_vec();
    let _ = exif::exif_set_orientation(&mut b, 6);
    let _ = exif::exif_read(&exif::exif_copy_orient1(d));
    r == 0
}

fn icc_call(d: &[u8]) -> bool {
    let _ = icc::icc_check(d);
    let _ = icc::icc_jpeg_segments(d);
    let ok = icc_cms::profile_info(d).is_ok();
    let _ = icc_cms::ColorTransform::new(d, None, 0, 0);
    let _ = icc_xform::IccXform::build(Some(d), None, 0, 0);
    let _ = icc_xform::IccXform::build(None, Some(d), 1, 0);
    ok
}

// ------------------------------------------------------------------ seeds

fn surf(w: i32, h: i32, alpha: bool, grey: bool) -> Surface {
    let mut s = Surface::new(w, h, FMT_ARGB);
    let stride = s.stride as usize;
    for y in 0..h as usize {
        for x in 0..w as usize {
            let i = y * stride + x * 4;
            let (r, g, b) = ((x * 37 + y * 11) as u8, (x * 5 + y * 23) as u8, ((x ^ y) * 29) as u8);
            let (g, b) = if grey { (r, r) } else { (g, b) };
            s.px[i..i + 4].copy_from_slice(&[b, g, r, if alpha { ((x + y) * 17) as u8 } else { 255 }]);
        }
    }
    s
}

/// a little-endian TIFF structure: Orientation 6 and an Exif IFD with ExifVersion
pub fn exif_blob() -> Vec<u8> {
    let mut v = b"II*\0\x08\0\0\0".to_vec();
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&[0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0]);
    v.extend_from_slice(&[0x69, 0x87, 4, 0, 1, 0, 0, 0, 0x26, 0, 0, 0]);
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&[0x00, 0x90, 7, 0, 4, 0, 0, 0, b'0', b'2', b'3', b'2']);
    v.extend_from_slice(&0u32.to_le_bytes());
    v
}

/// every encoder's files of the synthetic images in the options it honours
fn encoded(c: &Codec, fmt: u32, meta: &ImgMeta) -> Vec<Vec<u8>> {
    let Some(enc) = c.encode else { return Vec::new() };
    let surfaces = [surf(16, 12, false, false), surf(33, 7, true, false), surf(1, 1, true, false), surf(20, 20, false, true), surf(64, 48, true, false)];
    let mut opts: Vec<ImgOpt> = Vec::new();
    for q in [0u32, 30, 95] {
        for flags in [0u32, IOF_LOSSLESS, IOF_RLE | IOF_INTERLACE, IOF_EMBED_ICC | IOF_EMBED_EXIF | IOF_EMBED_XMP, IOF_MIPMAPS] {
            opts.push(ImgOpt { quality: q, flags, meta: Some(meta), ..opt_init(fmt) });
        }
    }
    for b in [8u32, 24, 32] {
        opts.push(ImgOpt { bitdepth: b, ..opt_init(fmt) });
    }
    for sb in [10u32, 12] {
        opts.push(ImgOpt { samplebits: sb, ..opt_init(fmt) });
    }
    for ch in [400u32, 420, 422, 444] {
        opts.push(ImgOpt { chroma: ch, quality: 70, ..opt_init(fmt) });
    }
    if fmt == IMGF_DDS {
        for d in DDSF_BC1..=DDSF_R8G8 {
            opts.push(ImgOpt { ddsfmt: d, flags: if d % 3 == 0 { IOF_MIPMAPS } else { 0 }, ..opt_init(fmt) });
        }
    }
    if fmt == IMGF_TIFF {
        for t in TIFC_NONE..=TIFC_PACKBITS {
            opts.push(ImgOpt { tiffcomp: t, ..opt_init(fmt) });
        }
    }
    for e in [1u32, 9] {
        opts.push(ImgOpt { effort: e, ..opt_init(fmt) });
    }
    let mut v: Vec<Vec<u8>> = Vec::new();
    for (k, o) in opts.iter().enumerate() {
        let mut b = Vec::new();
        if enc(&surfaces[k % surfaces.len()], o, &mut b) == 0 && !b.is_empty() && !v.contains(&b) {
            v.push(b);
        }
    }
    v
}

// ------------------------------------------------------------------ mutations by format

/// a PNG chunk (not the signature) changed, its CRC computed again; or IDAT's image data
/// inflated, changed and deflated again (filter bytes and pixels, past zlib)
fn png_mutate(r: &mut Rng, d: &mut Vec<u8>) {
    let mut chunks = Vec::new(); // (start, data length)
    let mut p = 8;
    while p + 12 <= d.len() {
        let n = u32::from_be_bytes([d[p], d[p + 1], d[p + 2], d[p + 3]]) as usize;
        // (n is up to 4 G: no sum with it that could pass usize on a 32-bit target)
        if n > d.len() - (p + 12) {
            break;
        }
        chunks.push((p, n));
        p += 12 + n;
    }
    if chunks.is_empty() {
        return;
    }
    let idat: Vec<usize> = (0..chunks.len()).filter(|&i| &d[chunks[i].0 + 4..chunks[i].0 + 8] == b"IDAT").collect();
    if idat.len() == 1 && r.chance(1, 3) {
        let (at, n) = chunks[idat[0]];
        let mut raw = vec![0u8; 1 << 20];
        if let Ok(k) = inflate::zlib_inflate(&d[at + 8..at + 8 + n], &mut raw) {
            raw.truncate(k);
            mutate(r, &mut raw, &[&[0], &[1], &[2], &[3], &[4], &[5]], 3);
            let z = deflate::zlib_deflate(&raw, 6);
            let mut c = Vec::with_capacity(z.len() + 12);
            c.extend_from_slice(&(z.len() as u32).to_be_bytes());
            c.extend_from_slice(b"IDAT");
            c.extend_from_slice(&z);
            c.extend_from_slice(&crc32(0, &c[4..]).to_be_bytes());
            d.splice(at..at + 12 + n, c);
            return;
        }
    }
    let (at, n) = chunks[r.below(chunks.len())];
    let mut body = d[at + 4..at + 8 + n].to_vec(); // type and data
    let ty = body[..4].to_vec();
    let mut data = body.split_off(4);
    mutate(r, &mut data, &[], 3);
    let mut c = Vec::with_capacity(data.len() + 12);
    c.extend_from_slice(&(data.len() as u32).to_be_bytes());
    c.extend_from_slice(&ty);
    c.extend_from_slice(&data);
    c.extend_from_slice(&crc32(0, &c[4..]).to_be_bytes());
    d.splice(at..at + 12 + n, c);
}

/// a TIFF directory entry (the first IFD) given another type, count or value (the offsets
/// saturate: an IFD offset of the file is up to 4 G, usize's end on a 32-bit target)
fn tiff_mutate(r: &mut Rng, d: &mut [u8]) {
    let le = d.starts_with(b"II");
    let rd16 = |d: &[u8], p: usize| d.get(p..p.saturating_add(2)).map_or(0, |b| if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) }) as usize;
    let rd32 = |d: &[u8], p: usize| d.get(p..p.saturating_add(4)).map_or(0, |b| if le { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) }) as usize;
    let ifd = rd32(d, 4);
    let n = rd16(d, ifd);
    if n == 0 {
        return;
    }
    let e = ifd.saturating_add(2 + 12 * r.below(n));
    let (off, v): (usize, u32) = match r.below(3) {
        0 => (2, *r.pick(&[0u32, 1, 2, 3, 4, 5, 7, 12, 13, 16, 17, 18, 99])),
        1 => (4, *r.pick(&[0u32, 1, 2, 0xFFFF, 0x7FFF_FFFF, 0xFFFF_FFFF])),
        _ => (8, *r.pick(&[0u32, 1, 8, 0xFFFF, 0xFFFF_FFFF, d.len() as u32])),
    };
    let w = if off == 2 { 2 } else { 4 };
    let b = v.to_le_bytes();
    let bytes: Vec<u8> = if le { b[..w].to_vec() } else { v.to_be_bytes()[4 - w..].to_vec() };
    if let Some(x) = d.get_mut(e.saturating_add(off)..e.saturating_add(off + w)) {
        x.copy_from_slice(&bytes);
    }
}

/// bytes changed where they are: nothing inserted or removed, so every size field stays right
fn in_place(r: &mut Rng, d: &mut [u8], edits: usize) {
    for _ in 0..1 + r.below(edits) {
        if d.is_empty() {
            return;
        }
        let i = r.below(d.len());
        d[i] = match r.below(5) {
            0 => r.next() as u8,
            1 => d[i] ^ (1 << r.below(8)),
            2 => 0,
            3 => 0xFF,
            _ => d[i].wrapping_add(1),
        };
    }
}

// ------------------------------------------------------------------ the run

/// the inputs of a target in one run, by what a call costs: well under a second each
fn rounds(name: &str) -> usize {
    match name {
        "bmp" | "gif" | "tga" | "dds" | "exif" => 8000,
        "avif" | "jxl" | "pdn" | "icc" => 1000,
        _ => 2000,
    }
}

/// the codecs fuzzed here: (name, codec, format)
fn codecs() -> [(&'static str, &'static Codec, u32); 14] {
    [
        ("png", &img_png::CODEC, IMGF_PNG),
        ("jpeg", &img_jpeg::CODEC, IMGF_JPEG),
        ("bmp", &img_bmp::CODEC, IMGF_BMP),
        ("gif", &img_gif::CODEC, IMGF_GIF),
        ("tiff", &img_tiff::CODEC, IMGF_TIFF),
        ("tga", &img_tga::CODEC, IMGF_TGA),
        ("dds", &img_dds::CODEC, IMGF_DDS),
        ("webp", &img_webp::CODEC, IMGF_WEBP),
        ("avif", &img_avif::CODEC, IMGF_AVIF),
        ("heif", &img_heif::CODEC, IMGF_HEIC),
        ("jxl", &img_jxl::CODEC, IMGF_JXL),
        ("jxr", &img_jxr::CODEC, IMGF_JXR),
        ("pdn", &img_pdn::CODEC, IMGF_PDN),
        ("psd", &img_all::psd::CODEC, IMGF_PSD),
    ]
}

pub fn run(only: Option<&str>) -> i32 {
    let _quiet = fuzzkit::quiet();
    let mut t = H { ok: 0, failed: 0, only: only.map(String::from) };
    let icc = icc_xform::icc_builtin(icc_xform::ICC_BI_P3).map(<[u8]>::to_vec).unwrap_or_default();
    let meta = ImgMeta { icc, exif: exif_blob(), xmp: b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF/></x:xmpmeta>".to_vec(), orient: 1, ..ImgMeta::default() };
    let scale = fuzzkit::scale();
    let codecs = codecs();
    let mut chosen = 0;
    if t.on("args") {
        chosen += 1;
        args_check(&mut t);
    }
    for (k, (name, c, fmt)) in codecs.iter().enumerate() {
        if !t.on(name) {
            continue;
        }
        chosen += 1;
        let mut seeds = encoded(c, *fmt, &meta);
        seeds.extend(fixtures(name));
        fuzzkit::dump(name, &seeds);
        if seeds.is_empty() {
            t.check(name, false, String::from("no seed"));
            continue;
        }
        // the unchanged seeds timed like the mutated ones
        let mut crun = Run::new("controls");
        let controls = seeds.iter().enumerate().filter(|(i, s)| crun.call(*i, s, |s| call(c, s))).count();
        t.check(&format!("{name}/controls"), controls > 0 && crun.worst_us < QUICK_US, format!("{controls} of {} seeds decode, the slowest {} ms", seeds.len(), crun.worst_us / 1000));
        let mut r = Rng::new(0x1A6E ^ k as u64);
        let mut run = Run::new(name);
        for i in 0..rounds(name) * scale {
            let mut d = seeds[i % seeds.len()].clone();
            match (r.below(3), *name) {
                (0, _) => mutate(&mut r, &mut d, &[], 4),
                (1, "png") => png_mutate(&mut r, &mut d),
                (1, "tiff") => tiff_mutate(&mut r, &mut d),
                _ => in_place(&mut r, &mut d, 4),
            }
            run.call(i, &d, |d| call(c, d));
        }
        t.check(name, run.worst_us < QUICK_US, run.line());
    }
    for (name, seeds, f) in [("exif", vec![exif_blob()], exif_call as fn(&[u8]) -> bool), ("icc", icc_seeds(), icc_call)] {
        if !t.on(name) {
            continue;
        }
        chosen += 1;
        fuzzkit::dump(name, &seeds);
        let mut r = Rng::new(0xE1F);
        let mut run = Run::new(name);
        for i in 0..rounds(name) * scale {
            let mut d = seeds[i % seeds.len()].clone();
            if r.chance(1, 2) { mutate(&mut r, &mut d, &[], 4) } else { in_place(&mut r, &mut d, 4) }
            run.call(i, &d, f);
        }
        t.check(name, run.worst_us < QUICK_US, run.line());
    }
    if chosen == 0 {
        let all: Vec<&str> = ["args"].into_iter().chain(codecs.iter().map(|c| c.0)).chain(["exif", "icc"]).collect();
        t.check("only", false, format!("no target starts with {:?} (the targets: {})", t.only.as_deref().unwrap_or(""), all.join(" ")));
    }
    let (ok, what) = fuzzkit::memory();
    t.check("memory", ok, what);
    plat::write_stdout(format!("fuzz: {} ok, {} failed\n", t.ok, t.failed).as_bytes());
    if t.failed == 0 { 0 } else { 1 }
}

/// (review) --fuzz-file's operands are no options: "codectest --fuzz-file png --limits" ran the
/// limits suite, since every mode before --fuzz-file saw "--limits" as a flag
fn args_check(t: &mut H) {
    let mut argv: Vec<String> = ["codectest", "--fuzz-file", "png", "--limits", "--maxpx", "5"].iter().map(|s| String::from(*s)).collect();
    let got = take_file_args(&mut argv);
    let rest = base::Args(argv);
    let ok = got == Some((String::from("png"), String::from("--limits"))) && !rest.flag("--limits") && !rest.flag("--fuzz-file") && rest.value("--maxpx") == Some("5");
    t.check("args/fuzz_file", ok, format!("{got:?}, then --limits {}, --maxpx {:?}", rest.flag("--limits"), rest.value("--maxpx")));
    let mut short: Vec<String> = ["codectest", "--fuzz-file"].iter().map(|s| String::from(*s)).collect();
    let got = take_file_args(&mut short);
    t.check("args/fuzz_file_short", got == Some((String::new(), String::new())) && short.len() == 1, format!("{got:?}, {} left", short.len()));
}

fn fixtures(name: &str) -> Vec<Vec<u8>> {
    match name {
        "png" => vec![include_bytes!("fixtures/a1_rgba.png").to_vec(), include_bytes!("fixtures/a6_photo.png").to_vec()],
        "jxl" => vec![include_bytes!("fixtures/jxl/e40x24_420_epf1.jxl").to_vec(), include_bytes!("fixtures/jxl/e101x37_420_epf2.jxl").to_vec()],
        "pdn" => vec![include_bytes!("fixtures/pdn/b_basic.pdn").to_vec(), include_bytes!("fixtures/pdn/c_layers.pdn").to_vec()],
        "bmp" => bmp_hand(),
        "tga" => tga_hand(),
        "psd" => vec![psd(8, 6, 3, 8, 3, false), psd(9, 5, 4, 8, 3, true), psd(7, 7, 1, 8, 1, true), psd(5, 4, 3, 16, 3, false), psd(16, 3, 4, 16, 3, true), psd(4, 4, 4, 8, 4, false), psd(10, 3, 1, 1, 0, false)],
        _ => Vec::new(),
    }
}

/// the library's built-in profiles (sRGB, A98, Display P3, ROMM, gray)
fn icc_seeds() -> Vec<Vec<u8>> {
    (0..icc_xform::ICC_BI_COUNT).filter_map(icc_xform::icc_builtin).map(<[u8]>::to_vec).collect()
}

/// --fuzz-file NAME FILE: one file through codec NAME (or exif, icc) as the group runs it
/// takes "--fuzz-file NAME FILE" out of the program's arguments -> (NAME, FILE; "" when it is
/// missing): the two operands are no options, whatever they say
pub fn take_file_args(argv: &mut Vec<String>) -> Option<(String, String)> {
    let i = argv.iter().position(|a| a == "--fuzz-file")?;
    let mut taken = argv.drain(i..(i + 3).min(argv.len())).skip(1);
    let name = taken.next().unwrap_or_default();
    let path = taken.next().unwrap_or_default();
    Some((name, path))
}

pub fn file(name: &str, path: &str, maxpx: Option<u64>, maxmem: Option<u64>) -> i32 {
    let _quiet = fuzzkit::quiet();
    if let Some(m) = maxpx {
        MAXPX.store(m, Ordering::Relaxed);
    }
    if let Some(m) = maxmem {
        MAXMEM.store(m, Ordering::Relaxed);
    }
    let Some(d) = plat::read_file(path) else {
        plat::write_stderr(format!("fuzz-file: cannot read {path}\n").as_bytes());
        return 2;
    };
    let t0 = plat::time_us();
    let ok = match name {
        "exif" => exif_call(&d),
        "icc" => icc_call(&d),
        _ => match codecs().iter().find(|c| c.0 == name) {
            Some((_, c, _)) => call(c, &d),
            None => {
                plat::write_stderr(format!("fuzz-file: no codec {name}\n").as_bytes());
                return 2;
            }
        },
    };
    let ms = plat::time_us().wrapping_sub(t0) / 1000;
    plat::write_stdout(format!("{name} {path}: {} in {ms} ms\n", if ok { "decoded" } else { "refused" }).as_bytes());
    0
}

// ---- hand-made files (what no encoder of the library writes)

/// PackBits of one row (PSD's RLE)
fn packbits(row: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    let mut i = 0;
    while i < row.len() {
        let mut j = i;
        while j < row.len() && j - i < 127 && row[j] == row[i] {
            j += 1;
        }
        if j - i >= 2 {
            o.push((257 - (j - i)) as u8);
            o.push(row[i]);
            i = j;
        } else {
            let mut j = i + 1;
            while j < row.len() && j - i < 128 && (j + 1 >= row.len() || row[j] != row[j + 1]) {
                j += 1;
            }
            o.push((j - i - 1) as u8);
            o.extend_from_slice(&row[i..j]);
            i = j;
        }
    }
    o
}

/// a flat PSD: w x h, `ch` channels of `depth` bits in colour mode `mode`, raw or RLE
fn psd(w: u32, h: u32, ch: u16, depth: u16, mode: u16, rle: bool) -> Vec<u8> {
    let mut v = b"8BPS".to_vec();
    v.extend_from_slice(&1u16.to_be_bytes());
    v.extend_from_slice(&[0; 6]);
    v.extend_from_slice(&ch.to_be_bytes());
    v.extend_from_slice(&h.to_be_bytes());
    v.extend_from_slice(&w.to_be_bytes());
    v.extend_from_slice(&depth.to_be_bytes());
    v.extend_from_slice(&mode.to_be_bytes());
    v.extend_from_slice(&[0; 12]); // colour mode data, image resources, layers and masks: empty
    let bps = (depth as usize).div_ceil(8).max(1);
    let row = if depth == 1 { (w as usize).div_ceil(8) } else { w as usize * bps };
    let planes: Vec<Vec<u8>> = (0..ch as usize).map(|c| (0..h as usize * row).map(|i| ((i * 7 + c * 50) & 255) as u8).collect()).collect();
    if rle {
        v.extend_from_slice(&1u16.to_be_bytes());
        let rows: Vec<Vec<u8>> = planes.iter().flat_map(|p| p.chunks(row).map(packbits).collect::<Vec<_>>()).collect();
        for r in &rows {
            v.extend_from_slice(&(r.len() as u16).to_be_bytes());
        }
        for r in &rows {
            v.extend_from_slice(r);
        }
    } else {
        v.extend_from_slice(&0u16.to_be_bytes());
        for p in &planes {
            v.extend_from_slice(p);
        }
    }
    v
}

/// a BMP: header of `hsz` bytes (12: OS/2 1.x), palette (0x00RRGGBB), masks after a 40-byte
/// header for BI_BITFIELDS (in the header from V4 on), then the pixel data as given
fn bmp(hsz: u32, w: i32, h: i32, bpp: u16, comp: u32, palette: &[u32], masks: &[u32], data: &[u8]) -> Vec<u8> {
    let entry = if hsz == 12 { 3 } else { 4 };
    let extra = if hsz == 40 && comp == 3 { 4 * masks.len() as u32 } else { 0 };
    let off = 14 + hsz + extra + entry * palette.len() as u32;
    let mut d = b"BM".to_vec();
    d.extend_from_slice(&(off + data.len() as u32).to_le_bytes());
    d.extend_from_slice(&[0; 4]);
    d.extend_from_slice(&off.to_le_bytes());
    let mut hd = vec![0u8; hsz as usize];
    hd[0..4].copy_from_slice(&hsz.to_le_bytes());
    if hsz == 12 {
        hd[4..6].copy_from_slice(&(w as u16).to_le_bytes());
        hd[6..8].copy_from_slice(&(h as u16).to_le_bytes());
        hd[8..10].copy_from_slice(&1u16.to_le_bytes());
        hd[10..12].copy_from_slice(&bpp.to_le_bytes());
    } else {
        hd[4..8].copy_from_slice(&w.to_le_bytes());
        hd[8..12].copy_from_slice(&h.to_le_bytes());
        hd[12..14].copy_from_slice(&1u16.to_le_bytes());
        hd[14..16].copy_from_slice(&bpp.to_le_bytes());
        hd[16..20].copy_from_slice(&comp.to_le_bytes());
        hd[20..24].copy_from_slice(&(data.len() as u32).to_le_bytes());
        hd[32..36].copy_from_slice(&(palette.len() as u32).to_le_bytes());
        for (i, m) in masks.iter().enumerate().filter(|_| hsz >= 56) {
            hd[40 + 4 * i..44 + 4 * i].copy_from_slice(&m.to_le_bytes());
        }
    }
    d.extend_from_slice(&hd);
    if extra > 0 {
        for m in masks {
            d.extend_from_slice(&m.to_le_bytes());
        }
    }
    for p in palette {
        d.extend_from_slice(&p.to_le_bytes()[..entry as usize]);
    }
    d.extend_from_slice(data);
    d
}

fn bmp_hand() -> Vec<Vec<u8>> {
    let pal = [0x000000, 0xFF0000, 0x00FF00, 0x0000FF];
    vec![
        // OS/2 1.x, 24 bit, 3 x 2 (rows padded to 4 bytes)
        bmp(12, 3, 2, 24, 0, &[], &[], &[1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 0, 0, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 0]),
        // BI_BITFIELDS 565, top-down
        bmp(40, 2, -2, 16, 3, &[], &[0xF800, 0x07E0, 0x001F], &[0x1F, 0xF8, 0xE0, 0x07, 0xFF, 0xFF, 0, 0]),
        // BI_RLE8: runs, end of line, an absolute run, a delta, end of bitmap
        bmp(40, 4, 3, 8, 1, &pal, &[], &[2, 1, 2, 3, 0, 0, 0, 4, 0, 1, 2, 3, 0, 0, 0, 2, 1, 0, 1, 2, 0, 1]),
        // BI_RLE4
        bmp(40, 4, 2, 4, 2, &pal, &[], &[4, 0x12, 0, 0, 0, 4, 0x30, 0x12, 0, 1]),
        // 1 bit
        bmp(40, 9, 2, 1, 0, &pal[..2], &[], &[0b1010_1010, 0b1000_0000, 0, 0, 0b0101_0101, 0, 0, 0]),
        // V5 with an alpha mask
        bmp(124, 2, 1, 32, 3, &[], &[0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000], &[1, 2, 3, 0x80, 4, 5, 6, 0x40]),
    ]
}

/// a TGA: image type, colour map (24-bit entries), w x h at `bpp`, descriptor, data as given
fn tga(ty: u8, cmap: &[[u8; 3]], w: u16, h: u16, bpp: u8, desc: u8, data: &[u8]) -> Vec<u8> {
    let mut d = vec![0u8, !cmap.is_empty() as u8, ty, 0, 0];
    d.extend_from_slice(&(cmap.len() as u16).to_le_bytes());
    d.push(if cmap.is_empty() { 0 } else { 24 });
    d.extend_from_slice(&[0, 0, 0, 0]);
    d.extend_from_slice(&w.to_le_bytes());
    d.extend_from_slice(&h.to_le_bytes());
    d.push(bpp);
    d.push(desc);
    for c in cmap {
        d.extend_from_slice(c);
    }
    d.extend_from_slice(data);
    d
}

fn tga_hand() -> Vec<Vec<u8>> {
    let cmap = [[0, 0, 0], [255, 0, 0], [0, 255, 0], [0, 0, 255]];
    vec![
        tga(1, &cmap, 3, 2, 8, 0x20, &[0, 1, 2, 3, 2, 1]),
        // RLE colour-mapped: a run of 3, then 3 raw
        tga(9, &cmap, 3, 2, 8, 0, &[0x82, 1, 0x02, 3, 2, 0]),
        tga(3, &[], 4, 2, 8, 0x20, &[0, 64, 128, 255, 255, 128, 64, 0]),
        // RLE grey across a row end
        tga(11, &[], 4, 2, 8, 0, &[0x85, 200, 0x01, 10, 20]),
        // 16-bit truecolour with one alpha bit
        tga(2, &[], 2, 1, 16, 0x01, &[0x1F, 0x80, 0xE0, 0x03]),
    ]
}
