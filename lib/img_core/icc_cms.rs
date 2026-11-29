// icc_cms -- ICC colour transforms for every device space: one colour in f64, many pixels
// through a grid (icc_xform is the fast path of 8-bit RGB and grey rows)
//
//   ColorTransform::new(src, dst, intent, flags) -> ColorTransform | ERR_*
//        src / dst = profile bytes of class scnr / mntr / prtr / spac with a device space of 1
//        to 15 channels (GRAY, RGB, CMY, CMYK, 2CLR..FCLR, MCH1..MCHF, Lab, XYZ, YCbr, Luv,
//        Yxy, HSV, HLS) and PCS XYZ or Lab; dst None = the built-in sRGB (icc_builtin).
//        intent ICC_* (icc_xform), flags ICF_BPC.  ERR_TRUNC / ERR_HDR (a broken profile or
//        tag, channel counts that do not fit the spaces), ERR_UNSUPPORTED (abstract, link and
//        named colour profiles, other tag types such as mpet, a side without its LUT or
//        matrix/TRC), ERR_LIMIT (a curve of more than 2^20 entries, a CLUT of more than 2^25
//        values)
//   xf.inputs() / xf.outputs()   the channels of src / dst
//   xf.eval(input, out)          one colour: device values 0..1 -> destination values 0..1
//                                (Lab: L / 100, (a + 128) / 255, (b + 128) / 255; XYZ: the
//                                PCS encoding, X * 32768 / 65535); missing inputs count 0
//   ColorGrid::new(&xf) -> Some for 1 to 4 inputs: the transform sampled at 256, 65^2, 33^3
//                          or 17^4 nodes (f32); grid.eval(input, out), grid.rows8(src, dst)
//                          for interleaved 8-bit pixels
//   profile_info(data) -> ProfileInfo | ERR_*   class, space, PCS, channels, version
//
// The maths are LittleCMS 2's (the reference of tools/cms_check.py, and the CMM of Poppler and
// Ghostscript), in f64:
//   * tags: the intent's A2B / B2A (absolute: *1), else *0, else matrix/TRC (RGB) or kTRC
//     (grey); lut8 / lut16 (their matrix on 3 inputs when it is not the identity, input
//     tables, CLUT, output tables), mAB (A, CLUT, M, matrix, B) and mBA (B, matrix, M, CLUT, A)
//     with 1 to 15 channels.  CLUTs: 1 input linear, 2 bilinear, 3 tetrahedral (the B2A of a
//     Lab PCS trilinear, as lcms reads it), 4 and more linear in the first input between
//     the CLUTs of the others.  lut16 with a Lab PCS has the v2 encoding (65280 = 100), every
//     other Lab the v4 one; a lut16 of a Lab device space too.
//   * matrix/TRC destinations: the inverse matrix, linear values clamped to 0..1, the inverse
//     curves (para analytically, curv through a 4096-sample inverse as cmsReverseToneCurve).
//   * the absolute intent scales XYZ by the media whites (wtpt; D50 for v2 display profiles).
//   * black point compensation (ICF_BPC, and always for perceptual and saturation into a v4
//     destination) maps the source's black point to the destination's in XYZ; the black
//     points as cmsDetectBlackPoint / cmsDetectDestinationBlackPoint find them: v4 perceptual
//     and saturation the fixed perceptual black (matrix/TRC: the darkest colorant); a v2 CMYK
//     output profile under relative colorimetric the perceptual round trip of L* = 0; else the
//     darkest colorant made neutral with L* <= 50; LUT destinations of grey, RGB and CMYK by
//     Adobe's round trip of an L* ramp and its quadratic fit.
// A grid prelinearises as lcms does: the source's separable stages (TRCs, input tables or A
// curves before; after the CLUT a lut8 / lut16's output tables or an mAB's B curves) go per
// pixel through tables of 4097 values, an mAB's M curves and matrix with its B curves exactly;
// the nodes hold what lies between (the CLUT's outputs, a matrix/TRC's XYZ), so a CLUT on a grid
// of a multiple of its density is interpolated exactly (one of other densities, 65 points to a
// grid of 33, only approximately).  Each pixel goes on to XYZ, the intent's adjustment and the
// destination, whose grey and RGB curves end through a table at linear (j / 4096)^2.
// tools/cms_check.py measures: eval within 0.0012 of LittleCMS on 71 profiles, the grids of
// those within one 8-bit step of eval.  Curves are clipped to 0..1 (ICC.1).
// Every length and offset of a profile is checked before it is read (icc_check validated the
// tag table); a transform owns its tables, the profile bytes may go.

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use rt::fx::cvttd;
use rt::x87::pow;

use crate::icc::icc_check;
use crate::icc_eval::{
    be16, be32, clamp01, cv_eval, cv_parse, lab_to_xyz, le32, mat3_inv, rd_xyz, s15, tag_find, xyz_to_lab, Curve, CVT_PARA,
    CVT_TAB, D_D50,
};
use crate::icc_xform::{icc_builtin, ICC_ABSOLUTE, ICC_BI_SRGB, ICC_PERCEPTUAL, ICC_RELATIVE, ICC_SATURATION, ICF_BPC};
use crate::{ERR_HDR, ERR_LIMIT, ERR_UNSUPPORTED};

/// the most channels of a space (15CLR)
pub const MAX_CHANNELS: usize = 15;
const MAXCH: usize = 16;
/// the most CLUT values of one element
const CLUT_MAX: usize = 1 << 25;
/// samples of an inverse curv (cmsReverseToneCurve)
const INV_SAMPLES: usize = 4096;
/// the most entries of a curv that is not monotonic searched as lcms searches it
const NONMONO_SEARCH: usize = 256;

const fn sig(s: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*s)
}

const CL_SCNR: u32 = sig(b"scnr");
const CL_MNTR: u32 = sig(b"mntr");
const CL_PRTR: u32 = sig(b"prtr");
const CL_SPAC: u32 = sig(b"spac");
const CS_GRAY: u32 = sig(b"GRAY");
const CS_RGB: u32 = sig(b"RGB ");
const CS_CMYK: u32 = sig(b"CMYK");
const CS_CMY: u32 = sig(b"CMY ");
const CS_LAB: u32 = sig(b"Lab ");
const CS_XYZ: u32 = sig(b"XYZ ");
const TYP_MFT1: u32 = sig(b"mft1");
const TYP_MFT2: u32 = sig(b"mft2");
const TYP_MAB: u32 = sig(b"mAB ");
const TYP_MBA: u32 = sig(b"mBA ");
const A2B: [u32; 3] = [sig(b"A2B0"), sig(b"A2B1"), sig(b"A2B2")];
const B2A: [u32; 3] = [sig(b"B2A0"), sig(b"B2A1"), sig(b"B2A2")];
/// the tag of each intent (absolute colorimetric reads the relative one)
const TAG_OF: [usize; 4] = [0, 1, 2, 1];
const TAGS_RGB: [u32; 6] = [sig(b"rXYZ"), sig(b"gXYZ"), sig(b"bXYZ"), sig(b"rTRC"), sig(b"gTRC"), sig(b"bTRC")];
const TAG_KTRC: u32 = sig(b"kTRC");
const TAG_WTPT: u32 = sig(b"wtpt");

/// 1 + 32767 / 32768: the XYZ of the PCS encoding's 1.0
const XYZ_MAX: f64 = 1.999969482421875;
/// 65535 / 65280: Lab of lut16 (v2) -> the v4 encoding
const LAB_V2V4: f64 = 1.00390625;
const LAB_V4V2: f64 = 65280.0 / 65535.0;
/// lcms's cmsPERCEPTUAL_BLACK_X / _Y / _Z
const PERCEPTUAL_BLACK: [f64; 3] = [0.00336, 0.0034731, 0.00287];
const I65535: f64 = 1.0 / 65535.0;

/// what the header of a profile says
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileInfo {
    /// the profile class (scnr, mntr, prtr, spac, link, abst, nmcl)
    pub class: [u8; 4],
    /// the data colour space (GRAY, RGB, CMYK, Lab, 4CLR ...)
    pub space: [u8; 4],
    /// the profile connection space (XYZ or Lab)
    pub pcs: [u8; 4],
    /// the channels of the data colour space (0 for a space this module does not know)
    pub channels: usize,
    /// the version field of the header (0x04300000 = 4.3)
    pub version: u32,
}

/// the channels of a colour space signature
fn channels(cs: u32) -> Option<usize> {
    let b = cs.to_le_bytes();
    let hex = |c: u8| match c {
        b'1'..=b'9' => Some((c - b'0') as usize),
        b'A'..=b'F' => Some((c - b'A') as usize + 10),
        _ => None,
    };
    match &b {
        b"GRAY" => Some(1),
        b"RGB " | b"Lab " | b"XYZ " | b"Luv " | b"YCbr" | b"Yxy " | b"HSV " | b"HLS " | b"CMY " => Some(3),
        b"CMYK" => Some(4),
        [d, b'C', b'L', b'R'] => hex(*d).filter(|&n| n >= 2),
        [b'M', b'C', b'H', d] => hex(*d),
        _ => None,
    }
}

/// the header of a profile (icc_check: size, 'acsp', version 2..5, the tag table)
pub fn profile_info(data: &[u8]) -> Result<ProfileInfo, i32> {
    let r = icc_check(data);
    if r < 0 {
        return Err(r as i32);
    }
    let f = |o: usize| [data[o], data[o + 1], data[o + 2], data[o + 3]];
    Ok(ProfileInfo { class: f(12), space: f(16), pcs: f(20), channels: channels(le32(data, 16)).unwrap_or(0), version: be32(data, 8) })
}

// ------------------------------------------------------------------ the profile

/// a profile's header and tags
struct Prof<'a> {
    d: &'a [u8],
    class: u32,
    cs: u32,
    pcs: u32,
    ver: u32,
    n: usize,
    wtpt: [f64; 3],
}

impl<'a> Prof<'a> {
    fn parse(data: &'a [u8]) -> Result<Prof<'a>, i32> {
        let r = icc_check(data);
        if r < 0 {
            return Err(r as i32);
        }
        let d = &data[..r as usize];
        let class = le32(d, 12);
        let cs = le32(d, 16);
        let pcs = le32(d, 20);
        if !matches!(class, CL_SCNR | CL_MNTR | CL_PRTR | CL_SPAC) || !matches!(pcs, CS_XYZ | CS_LAB) {
            return Err(ERR_UNSUPPORTED);
        }
        let n = channels(cs).ok_or(ERR_UNSUPPORTED)?;
        let ver = be32(d, 8);
        // media white: wtpt; D50 when there is none, and for v2 display profiles (lcms)
        let mut wtpt = D_D50;
        if ver >= 0x0400_0000 || class != CL_MNTR {
            if let Some(w) = tag_find(d, TAG_WTPT).and_then(rd_xyz) {
                wtpt = w;
            }
        }
        Ok(Prof { d, class, cs, pcs, ver, n, wtpt })
    }

    fn tag(&self, s: u32) -> Option<&'a [u8]> {
        tag_find(self.d, s)
    }

    fn v4(&self) -> bool {
        self.ver >= 0x0400_0000
    }

    /// cmsIsMatrixShaper: grey with kTRC, RGB with its six tags
    fn matrix_shaper(&self) -> bool {
        match self.cs {
            CS_GRAY => self.tag(TAG_KTRC).is_some(),
            CS_RGB => TAGS_RGB.iter().all(|&t| self.tag(t).is_some()),
            _ => false,
        }
    }

    /// cmsIsIntentSupported(.., LCMS_USED_AS_INPUT): the intent's own A2B tag or matrix/TRC
    fn supports_in(&self, intent: u32) -> bool {
        intent <= ICC_ABSOLUTE && self.tag(A2B[TAG_OF[intent as usize]]).is_some() || self.matrix_shaper()
    }

    /// cmsIsCLUT(.., LCMS_USED_AS_OUTPUT): the intent's own B2A tag
    fn clut_out(&self, intent: u32) -> bool {
        intent <= ICC_ABSOLUTE && self.tag(B2A[TAG_OF[intent as usize]]).is_some()
    }
}

// ------------------------------------------------------------------ curves and tables

/// a curv / para element, owned
#[derive(Clone)]
struct Cv {
    kind: u32,
    pt: u32,
    n: u32,
    tab: Vec<u8>,
    p: [f64; 7],
}

impl Cv {
    fn own(c: &Curve) -> Cv {
        Cv { kind: c.kind, pt: c.pt, n: c.n, tab: c.tab.to_vec(), p: c.p }
    }

    fn curve(&self) -> Curve<'_> {
        Curve { kind: self.kind, pt: self.pt, n: self.n, tab: &self.tab, p: self.p }
    }

    /// the curve at x, clipped to 0..1 as ICC.1 asks (icc_xform's curves are not clipped)
    fn eval(&self, x: f64) -> f64 {
        clamp01(cv_eval(&self.curve(), x))
    }
}

/// count curves from offset off of an mAB / mBA element (each padded to 4 bytes)
fn curves_at(p: &[u8], off: usize, count: usize) -> Result<Vec<Cv>, i32> {
    let mut v = Vec::with_capacity(count);
    let mut off = off;
    for _ in 0..count {
        if off >= p.len() {
            return Err(ERR_HDR);
        }
        let (c, used) = cv_parse(&p[off..])?;
        v.push(Cv::own(&c));
        off = off.saturating_add((used + 3) & !3);
    }
    Ok(v)
}

/// the inverse of a curve: para analytically (lcms's negative types), a table as
/// cmsReverseToneCurveEx samples it, the identity as it is
enum Inv {
    Id,
    Para(u32, [f64; 7]),
    Tab(Vec<f64>),
}

const DET_TOL: f64 = 0.0001; // lcms MATRIX_DET_TOLERANCE

impl Inv {
    fn of(c: &Cv) -> Inv {
        match c.kind {
            CVT_PARA => Inv::Para(c.pt, c.p),
            CVT_TAB => Inv::Tab(reverse_table(&c.tab, c.n as usize)),
            _ => Inv::Id,
        }
    }

    fn eval(&self, y: f64) -> f64 {
        let v = match self {
            Inv::Id => y,
            Inv::Para(pt, p) => para_inv(*pt, p, y),
            Inv::Tab(t) => {
                let x = clamp01(y) * (t.len() - 1) as f64;
                let mut i = cvttd(x) as usize;
                if i > t.len() - 2 {
                    i = t.len() - 2;
                }
                let f = x - i as f64;
                (t[i] + (t[i + 1] - t[i]) * f) * I65535
            }
        };
        clamp01(v)
    }
}

/// x of a para curve at y (lcms DefaultEvalParametricFn, types -1 .. -5)
fn para_inv(pt: u32, p: &[f64; 7], y: f64) -> f64 {
    let (g, a, b, c, d, e, f) = (p[0], p[1], p[2], p[3], p[4], p[5], p[6]);
    let root = |x: f64| if x <= 0.0 { 0.0 } else { pow(x, 1.0 / g) };
    match pt {
        0 => {
            if g.abs() > DET_TOL {
                root(y)
            } else {
                0.0
            }
        }
        1 => {
            if g.abs() < DET_TOL || a.abs() < DET_TOL || y < 0.0 {
                0.0
            } else {
                ((root(y) - b) / a).max(0.0)
            }
        }
        2 => {
            // the curve is c from x = -b / a down: at and below c that x (lcms gives it below c,
            // and 0 at c itself, which is no inverse)
            if a.abs() < DET_TOL || g.abs() < DET_TOL {
                0.0
            } else {
                let t = y - c;
                if t > 0.0 { (root(t) - b) / a } else { -b / a }
            }
        }
        3 => {
            let s = a * d + b;
            let disc = if s < 0.0 { 0.0 } else { pow(s, g) };
            if y >= disc {
                if g.abs() < DET_TOL || a.abs() < DET_TOL {
                    0.0
                } else {
                    (root(y) - b) / a
                }
            } else if c.abs() < DET_TOL {
                0.0
            } else {
                y / c
            }
        }
        _ => {
            let s = a * d + b;
            let disc = if s < 0.0 { 0.0 } else { pow(s, g) + e };
            if y >= disc {
                let t = y - e;
                if t < 0.0 || g.abs() < DET_TOL || a.abs() < DET_TOL {
                    0.0
                } else {
                    (root(t) - b) / a
                }
            } else if c.abs() < DET_TOL {
                0.0
            } else {
                (y - f) / c
            }
        }
    }
}

/// cmsReverseToneCurveEx(4096): for each y the interval of the table that holds it (lcms's
/// GetInterval: an ascending table searched from its top, a descending one from its start),
/// interpolated; values 0..65535 (f64, not rounded)
fn reverse_table(tab: &[u8], n: usize) -> Vec<f64> {
    let first = be16(tab, 0) as f64;
    let last = be16(tab, (n - 1) * 2) as f64;
    // GetInterval searches by t(0) < t(n - 1), the collapsed case goes by cmsIsToneCurveDescending
    let up = first < last;
    let asc = first <= last;
    // a monotonic table by bisection (it may have 2^20 entries), a small other one as lcms
    // searches it (256 x 4096 intervals at most); a larger one that is not monotonic is made so
    // (its running maximum, or minimum when it falls), so building it stays bounded
    let raw = |i: usize| be16(tab, i * 2) as f64;
    let mut vals: Vec<f64> = (0..n).map(raw).collect();
    let mut mono = (0..n - 1).all(|i| if up { vals[i] <= vals[i + 1] } else { vals[i] >= vals[i + 1] });
    if !mono && n > NONMONO_SEARCH {
        for i in 1..n {
            vals[i] = if up { vals[i].max(vals[i - 1]) } else { vals[i].min(vals[i - 1]) };
        }
        mono = true;
    }
    let t = |i: usize| vals[i];
    let (lo_all, hi_all) = vals.iter().fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let within = |i: usize, y: f64| {
        let (y0, y1) = (t(i), t(i + 1));
        if y0 <= y1 { y >= y0 && y <= y1 } else { y >= y1 && y <= y0 }
    };
    let find = |y: f64| -> Option<usize> {
        if y < lo_all || y > hi_all {
            return None;
        }
        if mono && up {
            // the last i <= n - 2 with t(i) <= y
            if y < t(0) || y > t(n - 1) {
                return None;
            }
            let (mut lo, mut hi) = (0usize, n - 1);
            while lo < hi {
                let m = (lo + hi) / 2;
                if t(m) <= y { lo = m + 1 } else { hi = m }
            }
            Some(lo - 1)
        } else if mono {
            // the first i with t(i + 1) <= y
            if y > t(0) || y < t(n - 1) {
                return None;
            }
            let (mut lo, mut hi) = (1usize, n - 1);
            while lo < hi {
                let m = (lo + hi) / 2;
                if t(m) <= y { hi = m } else { lo = m + 1 }
            }
            Some(lo - 1)
        } else if up {
            (0..n - 1).rev().find(|&i| within(i, y))
        } else {
            (0..n - 1).find(|&i| within(i, y))
        }
    };
    let mut out = vec![0f64; INV_SAMPLES];
    let (mut a, mut b) = (0.0, 0.0);
    for (i, o) in out.iter_mut().enumerate() {
        let y = i as f64 * 65535.0 / (INV_SAMPLES - 1) as f64;
        if let Some(j) = find(y) {
            let (x1, x2) = (t(j), t(j + 1));
            let y1 = j as f64 * 65535.0 / (n - 1) as f64;
            let y2 = (j + 1) as f64 * 65535.0 / (n - 1) as f64;
            if x1 == x2 {
                *o = if asc { y2 } else { y1 };
                continue;
            }
            a = (y2 - y1) / (x2 - x1);
            b = y2 - a * x2;
        }
        *o = (a * y + b).clamp(0.0, 65535.0);
    }
    out
}

/// lut8 / lut16 input or output tables: n entries per channel, 16-bit (lut8 values * 257)
struct Tabs {
    n: usize,
    v: Vec<u16>,
}

impl Tabs {
    fn read(p: &[u8], n: usize, ch: usize, prec: usize) -> Tabs {
        let v = (0..n * ch).map(|i| if prec == 2 { be16(p, i * 2) as u16 } else { p[i] as u16 * 257 }).collect();
        Tabs { n, v }
    }

    fn eval(&self, v: &mut [f64; MAXCH], ch: usize) {
        for (c, x) in v.iter_mut().enumerate().take(ch) {
            *x = self.eval1(c, *x);
        }
    }

    /// channel c's table at x (clamped)
    fn eval1(&self, c: usize, x: f64) -> f64 {
        let t = &self.v[c * self.n..(c + 1) * self.n];
        let xs = clamp01(x) * (self.n - 1) as f64;
        let mut i = cvttd(xs) as usize;
        if i > self.n - 2 {
            i = self.n - 2;
        }
        let f = xs - i as f64;
        let a = t[i] as f64;
        (a + (t[i + 1] as f64 - a) * f) * I65535
    }
}

// ------------------------------------------------------------------ CLUTs

struct Clut {
    nin: usize,
    nout: usize,
    g: [usize; MAXCH],
    /// strides in values, the first input slowest
    st: [usize; MAXCH],
    v: Vec<u16>,
    /// 3 inputs trilinear (the B2A of a Lab PCS, as lcms reads it) instead of tetrahedral
    tri: bool,
}

impl Clut {
    /// the CLUT of grid points g (per input) at p (prec bytes per value), checked
    fn read(p: &[u8], g: &[usize], nout: usize, prec: usize) -> Result<(Clut, usize), i32> {
        let nin = g.len();
        let mut count = nout;
        for &x in g {
            if x < 2 {
                return Err(ERR_HDR);
            }
            count = count.checked_mul(x).ok_or(ERR_LIMIT)?;
            if count > CLUT_MAX {
                return Err(ERR_LIMIT);
            }
        }
        let bytes = count * prec;
        if bytes > p.len() {
            return Err(ERR_HDR);
        }
        let mut c = Clut { nin, nout, g: [0; MAXCH], st: [0; MAXCH], v: Vec::new(), tri: false };
        c.g[..nin].copy_from_slice(g);
        let mut s = nout;
        for d in (0..nin).rev() {
            c.st[d] = s;
            s *= g[d];
        }
        c.v = (0..count).map(|i| if prec == 2 { be16(p, i * 2) as u16 } else { p[i] as u16 * 257 }).collect();
        Ok((c, bytes))
    }

    fn at(&self, o: usize) -> f64 {
        self.v[o] as f64 * I65535
    }

    fn eval(&self, v: &mut [f64; MAXCH]) {
        let mut f = [0f64; MAXCH];
        let mut base = 0usize;
        for d in 0..self.nin {
            let g = self.g[d];
            let xs = clamp01(v[d]) * (g - 1) as f64;
            let mut i = cvttd(xs) as usize;
            if i > g - 2 {
                i = g - 2;
            }
            f[d] = xs - i as f64;
            base += i * self.st[d];
        }
        let mut out = [0f64; MAXCH];
        self.interp(0, base, &f, &mut out);
        v[..self.nout].copy_from_slice(&out[..self.nout]);
    }

    /// inputs d0.. at base: linear / bilinear / tetrahedral (trilinear), more inputs linear in
    /// d0 between two CLUTs of one input fewer (lcms Eval4Inputs .. Eval15Inputs)
    fn interp(&self, d0: usize, base: usize, f: &[f64; MAXCH], out: &mut [f64; MAXCH]) {
        let nout = self.nout;
        match self.nin - d0 {
            1 => {
                let s = self.st[d0];
                for c in 0..nout {
                    let a = self.at(base + c);
                    out[c] = a + (self.at(base + s + c) - a) * f[d0];
                }
            }
            2 => {
                let (sx, sy) = (self.st[d0], self.st[d0 + 1]);
                let (fx, fy) = (f[d0], f[d0 + 1]);
                for c in 0..nout {
                    let d00 = self.at(base + c);
                    let d01 = self.at(base + sy + c);
                    let d10 = self.at(base + sx + c);
                    let d11 = self.at(base + sx + sy + c);
                    let x0 = d00 + (d10 - d00) * fx;
                    let x1 = d01 + (d11 - d01) * fx;
                    out[c] = x0 + (x1 - x0) * fy;
                }
            }
            3 if self.tri => {
                let (sx, sy, sz) = (self.st[d0], self.st[d0 + 1], self.st[d0 + 2]);
                let (fx, fy, fz) = (f[d0], f[d0 + 1], f[d0 + 2]);
                for c in 0..nout {
                    let l = |o: usize| self.at(base + o + c);
                    let lx = |o: usize| {
                        let a = l(o);
                        a + (l(o + sx) - a) * fx
                    };
                    let y0 = lx(0) + (lx(sy) - lx(0)) * fy;
                    let y1 = lx(sz) + (lx(sy + sz) - lx(sz)) * fy;
                    out[c] = y0 + (y1 - y0) * fz;
                }
            }
            3 => {
                // the tetrahedron of the three fractions in descending order
                let mut fs = [f[d0], f[d0 + 1], f[d0 + 2]];
                let mut ss = [self.st[d0], self.st[d0 + 1], self.st[d0 + 2]];
                for (i, j) in [(0, 1), (1, 2), (0, 1)] {
                    if !(fs[i] >= fs[j]) {
                        fs.swap(i, j);
                        ss.swap(i, j);
                    }
                }
                for c in 0..nout {
                    let mut p = base + c;
                    let c0 = self.at(p);
                    let mut acc = c0;
                    let mut prev = c0;
                    for k in 0..3 {
                        p += ss[k];
                        let x = self.at(p);
                        acc += (x - prev) * fs[k];
                        prev = x;
                    }
                    out[c] = acc;
                }
            }
            _ => {
                let mut a = [0f64; MAXCH];
                self.interp(d0 + 1, base, f, &mut a);
                if f[d0] == 0.0 {
                    out[..nout].copy_from_slice(&a[..nout]);
                    return;
                }
                let mut b = [0f64; MAXCH];
                self.interp(d0 + 1, base + self.st[d0], f, &mut b);
                for c in 0..nout {
                    out[c] = a[c] + (b[c] - a[c]) * f[d0];
                }
            }
        }
    }
}

// ------------------------------------------------------------------ LUT elements

const K_LUT8: u8 = 1;
const K_LUT16: u8 = 2;
const K_MAB: u8 = 3;
const K_MBA: u8 = 4;

/// a lut8 / lut16 / mAB / mBA element of nin inputs and nout outputs
struct Elem {
    kind: u8,
    nin: usize,
    nout: usize,
    mat3: Option<[f64; 9]>,
    intab: Option<Tabs>,
    outtab: Option<Tabs>,
    clut: Option<Clut>,
    a: Vec<Cv>,
    m: Vec<Cv>,
    b: Vec<Cv>,
    mat: Option<[f64; 12]>,
}

fn identity9(m: &[f64; 9]) -> bool {
    (0..9).all(|i| (m[i] - if i % 4 == 0 { 1.0 } else { 0.0 }).abs() < I65535)
}

impl Elem {
    /// the element at p with nin inputs and nout outputs; tri: its CLUT trilinear (a B2A of a
    /// Lab PCS, as lcms's _cmsReadOutputLUT changes it)
    fn parse(p: &[u8], nin: usize, nout: usize, tri: bool) -> Result<Elem, i32> {
        if p.len() < 32 {
            return Err(ERR_HDR);
        }
        let ty = le32(p, 0);
        if !matches!(ty, TYP_MFT1 | TYP_MFT2 | TYP_MAB | TYP_MBA) {
            return Err(ERR_UNSUPPORTED);
        }
        if (p[8] as usize, p[9] as usize) != (nin, nout) {
            return Err(ERR_HDR);
        }
        let mut e = Elem { kind: 0, nin, nout, mat3: None, intab: None, outtab: None, clut: None, a: Vec::new(), m: Vec::new(), b: Vec::new(), mat: None };
        if ty == TYP_MFT2 || ty == TYP_MFT1 {
            let lut16 = ty == TYP_MFT2;
            let hdr = if lut16 { 52 } else { 48 };
            if p.len() < hdr {
                return Err(ERR_HDR);
            }
            let grid = p[10] as usize;
            let (inn, outn) = if lut16 { (be16(p, 48) as usize, be16(p, 50) as usize) } else { (256, 256) };
            if !(2..=4096).contains(&inn) || !(2..=4096).contains(&outn) || grid == 1 || (grid == 0 && nin != nout) {
                return Err(ERR_HDR);
            }
            let prec = if lut16 { 2 } else { 1 };
            e.kind = if lut16 { K_LUT16 } else { K_LUT8 };
            let mut m = [0f64; 9];
            for (i, x) in m.iter_mut().enumerate() {
                *x = s15(p, 12 + i * 4);
            }
            if nin == 3 && !identity9(&m) {
                e.mat3 = Some(m);
            }
            let a = hdr;
            let b = a + inn * prec * nin;
            if b > p.len() {
                return Err(ERR_HDR);
            }
            e.intab = Some(Tabs::read(&p[a..b], inn, nin, prec));
            let mut c = b;
            if grid != 0 {
                let g = [grid; MAXCH];
                let (cl, bytes) = Clut::read(&p[b..], &g[..nin], nout, prec)?;
                e.clut = Some(cl);
                c += bytes;
            }
            let end = c.checked_add(outn * prec * nout).ok_or(ERR_HDR)?;
            if end > p.len() {
                return Err(ERR_HDR);
            }
            e.outtab = Some(Tabs::read(&p[c..end], outn, nout, prec));
        } else if ty == TYP_MAB || ty == TYP_MBA {
            let mab = ty == TYP_MAB;
            e.kind = if mab { K_MAB } else { K_MBA };
            let off = |o: usize| be32(p, o) as usize;
            let (ob, omat, om, oc, oa) = (off(12), off(16), off(20), off(24), off(28));
            // mAB: A (nin), CLUT, M (nout), matrix, B (nout); mBA: B (nin), matrix, M (nin),
            // CLUT, A (nout); the matrix and the M and B curves are on the PCS side (3)
            let (na, nmb) = if mab { (nin, nout) } else { (nout, nin) };
            // the B curves are in every combination of ICC.1 (10.12, 10.13)
            if ob == 0 || nmb != 3 {
                return Err(ERR_HDR);
            }
            if oa != 0 {
                e.a = curves_at(p, oa, na)?;
            }
            if ob != 0 {
                e.b = curves_at(p, ob, nmb)?;
            }
            if om != 0 {
                e.m = curves_at(p, om, nmb)?;
            }
            if omat != 0 {
                if omat > p.len() || p.len() - omat < 48 {
                    return Err(ERR_HDR);
                }
                let mut m = [0f64; 12];
                for (i, x) in m.iter_mut().enumerate() {
                    *x = s15(p, omat + i * 4);
                }
                e.mat = Some(m);
            }
            if oc != 0 {
                if oc > p.len() || p.len() - oc < 20 {
                    return Err(ERR_HDR);
                }
                let prec = p[oc + 16] as usize;
                if !(1..=2).contains(&prec) {
                    return Err(ERR_HDR);
                }
                let mut g = [0usize; MAXCH];
                for (i, x) in g.iter_mut().enumerate().take(nin) {
                    *x = p[oc + i] as usize;
                }
                let (cl, _) = Clut::read(&p[oc + 20..], &g[..nin], nout, prec)?;
                e.clut = Some(cl);
            } else if nin != nout {
                return Err(ERR_HDR);
            }
        } else {
            return Err(ERR_UNSUPPORTED);
        }
        if let Some(c) = e.clut.as_mut() {
            c.tri = tri;
        }
        Ok(e)
    }

    /// the first stage is one curve per input (lut8 / lut16 without a matrix before their
    /// tables, mAB): a grid can take it exactly per pixel (lcms's prelinearisation)
    fn separable(&self) -> bool {
        match self.kind {
            K_MAB => true,
            K_LUT8 | K_LUT16 => self.mat3.is_none(),
            _ => false,
        }
    }

    /// the first stage of input c (separable elements)
    fn first(&self, c: usize, x: f64) -> f64 {
        match self.kind {
            K_MAB => self.a.get(c).map_or(x, |cv| cv.eval(x)),
            _ => self.intab.as_ref().map_or(x, |t| t.eval1(c, x)),
        }
    }

    fn eval(&self, v: &mut [f64; MAXCH]) {
        if self.separable() {
            for (c, x) in v.iter_mut().enumerate().take(self.nin) {
                *x = self.first(c, *x);
            }
            return self.rest(v);
        }
        match self.kind {
            K_MBA => {
                curves(&self.b, v);
                if let Some(m) = &self.mat {
                    matrix(m, v);
                }
                curves(&self.m, v);
                if let Some(c) = &self.clut {
                    c.eval(v);
                }
                curves(&self.a, v);
            }
            _ => {
                if let Some(m) = &self.mat3 {
                    let (a, b, c) = (v[0], v[1], v[2]);
                    for r in 0..3 {
                        v[r] = m[r * 3] * a + m[r * 3 + 1] * b + m[r * 3 + 2] * c;
                    }
                }
                if let Some(t) = &self.intab {
                    t.eval(v, self.nin);
                }
                self.rest(v);
            }
        }
    }

    /// what follows the first stage of mAB, lut8 and lut16
    fn rest(&self, v: &mut [f64; MAXCH]) {
        self.mid(v);
        self.after(v);
    }

    /// between the first stage and what follows the CLUT: the CLUT
    fn mid(&self, v: &mut [f64; MAXCH]) {
        if let Some(c) = &self.clut {
            c.eval(v);
        }
    }

    /// what follows the CLUT of mAB (M curves, matrix, B curves), lut8 and lut16 (output tables)
    fn after(&self, v: &mut [f64; MAXCH]) {
        if self.kind == K_MAB {
            curves(&self.m, v);
            if let Some(m) = &self.mat {
                matrix(m, v);
            }
            curves(&self.b, v);
        } else if let Some(t) = &self.outtab {
            t.eval(v, self.nout);
        }
    }

    /// what follows the CLUT is one curve per output (output tables; an mAB of B curves only)
    fn after_separable(&self) -> bool {
        self.kind != K_MAB || self.m.is_empty() && self.mat.is_none()
    }

    /// the separable last stage of output c
    fn last(&self, c: usize, x: f64) -> f64 {
        if self.kind == K_MAB {
            return self.b.get(c).map_or(x, |cv| cv.eval(x));
        }
        self.outtab.as_ref().map_or(x, |t| t.eval1(c, x))
    }
}

fn curves(cv: &[Cv], v: &mut [f64; MAXCH]) {
    for (c, x) in cv.iter().zip(v.iter_mut()) {
        *x = c.eval(*x);
    }
}

/// v = m v + offset (mAB / mBA)
fn matrix(m: &[f64; 12], v: &mut [f64; MAXCH]) {
    let (a, b, c) = (v[0], v[1], v[2]);
    for r in 0..3 {
        v[r] = m[r * 3] * a + m[r * 3 + 1] * b + m[r * 3 + 2] * c + m[9 + r];
    }
}

// ------------------------------------------------------------------ the two sides

/// device -> PCS XYZ (D50, relative)
enum In {
    Lut { e: Elem, lab: bool, v2: bool, dev_v2: bool },
    Gray { c: Cv, lab: bool },
    Rgb { c: [Cv; 3], m: [f64; 9] },
}

/// PCS XYZ -> device values 0..1
enum Out {
    Lut { e: Elem, lab: bool, v2: bool, dev_v2: bool, n: usize },
    Gray { inv: Inv, lab: bool },
    Rgb { inv: [Inv; 3], m: [f64; 9] },
}

fn curve_tag(p: &Prof, s: u32) -> Result<Cv, i32> {
    let el = p.tag(s).ok_or(ERR_UNSUPPORTED)?;
    Ok(Cv::own(&cv_parse(el)?.0))
}

/// the colorants of an RGB profile as the columns of a matrix
fn colorants(p: &Prof) -> Result<[f64; 9], i32> {
    let mut m = [0f64; 9];
    for i in 0..3 {
        let c = p.tag(TAGS_RGB[i]).and_then(rd_xyz).ok_or(ERR_HDR)?;
        m[i] = c[0];
        m[3 + i] = c[1];
        m[6 + i] = c[2];
    }
    Ok(m)
}

impl In {
    /// _cmsReadInputLUT
    fn read(p: &Prof, intent: u32) -> Result<In, i32> {
        if let Some(el) = p.tag(A2B[TAG_OF[intent as usize]]).or_else(|| p.tag(A2B[0])) {
            let e = Elem::parse(el, p.n, 3, false)?;
            let lab = p.pcs == CS_LAB;
            let v2 = e.kind == K_LUT16 && lab;
            return Ok(In::Lut { e, lab, v2, dev_v2: v2 && p.cs == CS_LAB });
        }
        match p.cs {
            CS_GRAY => Ok(In::Gray { c: curve_tag(p, TAG_KTRC)?, lab: p.pcs == CS_LAB }),
            CS_RGB => {
                let m = colorants(p)?;
                Ok(In::Rgb { c: [curve_tag(p, TAGS_RGB[3])?, curve_tag(p, TAGS_RGB[4])?, curve_tag(p, TAGS_RGB[5])?], m })
            }
            _ => Err(ERR_UNSUPPORTED),
        }
    }

    fn to_xyz(&self, input: &[f64]) -> [f64; 3] {
        let mut v = [0f64; MAXCH];
        for (i, x) in v.iter_mut().enumerate().take(self.inputs()) {
            *x = self.shape(i, clamp01(input.get(i).copied().unwrap_or(0.0)));
        }
        self.rest(&mut v)
    }

    fn inputs(&self) -> usize {
        match self {
            In::Lut { e, .. } => e.nin,
            In::Gray { .. } => 1,
            In::Rgb { .. } => 3,
        }
    }

    /// the separable first stage of input c (x in 0..1): the TRCs of matrix/TRC and grey,
    /// the input tables or A curves of a LUT (with a Lab device's v2 scaling), else x
    fn shape(&self, c: usize, x: f64) -> f64 {
        match self {
            In::Lut { e, dev_v2, .. } => {
                let x = if *dev_v2 && c < 3 { x * LAB_V4V2 } else { x };
                if e.separable() { e.first(c, x) } else { x }
            }
            In::Gray { c: cv, .. } => cv.eval(x),
            In::Rgb { c: cv, .. } => cv[c.min(2)].eval(x),
        }
    }

    /// the shaped inputs -> PCS XYZ
    fn rest(&self, v: &mut [f64; MAXCH]) -> [f64; 3] {
        let mut m = self.mid(v);
        self.after(&mut m);
        self.decode(m)
    }

    /// what follows mid(): the separable tail per channel, or the M curves, matrix and B
    /// curves of an mAB
    fn after(&self, m: &mut [f64; 3]) {
        if let In::Lut { e, .. } = self {
            if !e.separable() {
                return;
            }
            if e.after_separable() {
                for (c, x) in m.iter_mut().enumerate() {
                    *x = e.last(c, *x);
                }
            } else {
                let mut v = [0f64; MAXCH];
                v[..3].copy_from_slice(m);
                e.after(&mut v);
                m.copy_from_slice(&v[..3]);
            }
        }
    }

    /// what a grid holds: the CLUT's outputs of a separable LUT (what follows comes per pixel),
    /// the encoded PCS of other LUTs, XYZ of grey and matrix/TRC
    fn mid(&self, v: &mut [f64; MAXCH]) -> [f64; 3] {
        match self {
            In::Lut { e, .. } => {
                if e.separable() {
                    e.mid(v);
                } else {
                    e.eval(v);
                }
                [v[0], v[1], v[2]]
            }
            In::Gray { lab, .. } => {
                let y = v[0];
                if *lab {
                    lab_xyz([y * 100.0, 0.0, 0.0])
                } else {
                    [y * D_D50[0], y * D_D50[1], y * D_D50[2]]
                }
            }
            In::Rgb { m, .. } => {
                let l = [v[0], v[1], v[2]];
                [m[0] * l[0] + m[1] * l[1] + m[2] * l[2], m[3] * l[0] + m[4] * l[1] + m[5] * l[2], m[6] * l[0] + m[7] * l[1] + m[8] * l[2]]
            }
        }
    }

    /// the separable last stage of PCS channel c (the output tables of a separable lut8 /
    /// lut16, the B curves of an mAB without M curves and matrix), else x
    fn tail(&self, c: usize, x: f64) -> f64 {
        match self {
            In::Lut { e, .. } if e.separable() && e.after_separable() => e.last(c, x),
            _ => x,
        }
    }

    /// a tail's output -> PCS XYZ: a LUT's PCS encoding decoded
    fn decode(&self, x: [f64; 3]) -> [f64; 3] {
        match self {
            In::Lut { lab: true, v2, .. } => {
                let k = if *v2 { LAB_V2V4 } else { 1.0 };
                lab_xyz([x[0] * k * 100.0, x[1] * k * 255.0 - 128.0, x[2] * k * 255.0 - 128.0])
            }
            In::Lut { .. } => [x[0] * XYZ_MAX, x[1] * XYZ_MAX, x[2] * XYZ_MAX],
            _ => x,
        }
    }

    /// the tail is one curve per channel and not the identity (a grid tabulates it)
    fn has_tail(&self) -> bool {
        matches!(self, In::Lut { e, .. } if e.separable() && e.after_separable() && (e.outtab.is_some() || !e.b.is_empty()))
    }

    /// what follows mid() is no curve per channel (an mAB's M curves and matrix): a grid takes
    /// it exactly per pixel
    fn after_whole(&self) -> bool {
        matches!(self, In::Lut { e, .. } if e.separable() && !e.after_separable())
    }
}

impl Out {
    /// _cmsReadOutputLUT
    fn read(p: &Prof, intent: u32) -> Result<Out, i32> {
        if let Some(el) = p.tag(B2A[TAG_OF[intent as usize]]).or_else(|| p.tag(B2A[0])) {
            let lab = p.pcs == CS_LAB;
            let e = Elem::parse(el, 3, p.n, lab)?;
            let v2 = e.kind == K_LUT16 && lab;
            return Ok(Out::Lut { e, lab, v2, dev_v2: v2 && p.cs == CS_LAB, n: p.n });
        }
        match p.cs {
            CS_GRAY => Ok(Out::Gray { inv: Inv::of(&curve_tag(p, TAG_KTRC)?), lab: p.pcs == CS_LAB }),
            CS_RGB => {
                let m = mat3_inv(&colorants(p)?).ok_or(ERR_UNSUPPORTED)?;
                let inv = [Inv::of(&curve_tag(p, TAGS_RGB[3])?), Inv::of(&curve_tag(p, TAGS_RGB[4])?), Inv::of(&curve_tag(p, TAGS_RGB[5])?)];
                Ok(Out::Rgb { inv, m })
            }
            _ => Err(ERR_UNSUPPORTED),
        }
    }

    fn from_xyz(&self, xyz: [f64; 3], out: &mut [f64]) {
        self.pre(xyz, out);
        for (c, o) in out.iter_mut().enumerate() {
            *o = self.post(c, *o);
        }
    }

    /// PCS XYZ -> the values before the last step: a LUT's device values (final), grey's Y
    /// and RGB's linear values (not clamped)
    fn pre(&self, xyz: [f64; 3], out: &mut [f64]) {
        match self {
            Out::Lut { e, lab, v2, dev_v2, n } => {
                let mut v = [0f64; MAXCH];
                if *lab {
                    let mut l = xyz;
                    xyz_to_lab(&mut l);
                    let k = if *v2 { LAB_V4V2 } else { 1.0 };
                    v[0] = l[0] / 100.0 * k;
                    v[1] = (l[1] + 128.0) / 255.0 * k;
                    v[2] = (l[2] + 128.0) / 255.0 * k;
                } else {
                    for c in 0..3 {
                        v[c] = xyz[c] / XYZ_MAX;
                    }
                }
                e.eval(&mut v);
                if *dev_v2 {
                    for x in v.iter_mut().take(3) {
                        *x *= LAB_V2V4;
                    }
                }
                for (o, x) in out.iter_mut().zip(v.iter()).take(*n) {
                    *o = clamp01(*x);
                }
            }
            Out::Gray { lab, .. } => {
                let y = if *lab {
                    let mut l = xyz;
                    xyz_to_lab(&mut l);
                    l[0] / 100.0
                } else {
                    xyz[1]
                };
                if let Some(o) = out.first_mut() {
                    *o = y;
                }
            }
            Out::Rgb { m, .. } => {
                for (r, o) in out.iter_mut().enumerate().take(3) {
                    *o = m[r * 3] * xyz[0] + m[r * 3 + 1] * xyz[1] + m[r * 3 + 2] * xyz[2];
                }
            }
        }
    }

    /// the last step of channel c: grey and RGB clamp and invert their curves
    fn post(&self, c: usize, v: f64) -> f64 {
        match self {
            Out::Lut { .. } => v,
            Out::Gray { inv, .. } => inv.eval(clamp01(v)),
            Out::Rgb { inv, .. } => inv[c.min(2)].eval(clamp01(v)),
        }
    }
}

// ------------------------------------------------------------------ black points (cmssamp.c)

/// the darkest colorant of the space in the encoding of the inputs (_cmsEndPointsBySpace)
fn darkest(cs: u32) -> Option<&'static [f64]> {
    const LAB0: f64 = 32896.0 / 65535.0; // 0x8080
    match cs {
        CS_GRAY => Some(&[0.0]),
        CS_RGB => Some(&[0.0, 0.0, 0.0]),
        CS_LAB => Some(&[0.0, LAB0, LAB0]),
        CS_CMYK => Some(&[1.0, 1.0, 1.0, 1.0]),
        CS_CMY => Some(&[1.0, 1.0, 1.0]),
        _ => None,
    }
}

fn lab_xyz(l: [f64; 3]) -> [f64; 3] {
    let mut x = l;
    lab_to_xyz(&mut x);
    x
}

fn xyz_lab(x: [f64; 3]) -> [f64; 3] {
    let mut l = x;
    xyz_to_lab(&mut l);
    l
}

/// L* clipped to 50, a* = b* = 0, as XYZ
fn neutral(lab: [f64; 3]) -> [f64; 3] {
    lab_xyz([if lab[0] > 50.0 { 50.0 } else { lab[0] }, 0.0, 0.0])
}

/// BlackPointAsDarkerColorant
fn black_darker(p: &Prof, intent: u32) -> Option<[f64; 3]> {
    if !p.supports_in(intent) {
        return None;
    }
    let dark = darkest(p.cs).filter(|d| d.len() == p.n)?;
    let s = In::read(p, intent).ok()?;
    Some(neutral(xyz_lab(s.to_xyz(dark))))
}

/// the BPC of lcms: XYZ' = a XYZ + b with bi -> bo and D50 -> D50 (per component)
fn bpc(bi: [f64; 3], bo: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let (mut a, mut b) = ([1.0; 3], [0.0; 3]);
    for i in 0..3 {
        let t = bi[i] - D_D50[i];
        if t.abs() > 1e-9 {
            a[i] = (bo[i] - D_D50[i]) / t;
            b[i] = -D_D50[i] * (bo[i] - bi[i]) / t;
        }
    }
    (a, b)
}

/// CreateRoundtripXForm: Lab -> the profile as output (intent) -> the profile as input
/// (relative colorimetric) -> Lab; lcms forces BPC for v4 profiles under perceptual and
/// saturation, from the black of its Lab profile (none) to the profile's
struct RoundTrip {
    out: Out,
    inp: In,
    n: usize,
    adj: Option<([f64; 3], [f64; 3])>,
}

impl RoundTrip {
    fn new(p: &Prof, intent: u32) -> Option<RoundTrip> {
        let out = Out::read(p, intent).ok()?;
        let inp = In::read(p, ICC_RELATIVE).ok()?;
        let mut adj = None;
        if p.v4() && (intent == ICC_PERCEPTUAL || intent == ICC_SATURATION) {
            let bo = black_out(p, intent).unwrap_or([0.0; 3]);
            if bo != [0.0; 3] {
                adj = Some(bpc([0.0; 3], bo));
            }
        }
        Some(RoundTrip { out, inp, n: p.n, adj })
    }

    fn run(&self, lab: [f64; 3]) -> [f64; 3] {
        let mut x = lab_xyz(lab);
        if let Some((a, b)) = &self.adj {
            for i in 0..3 {
                x[i] = x[i] * a[i] + b[i];
            }
        }
        let mut dev = [0f64; MAXCH];
        self.out.from_xyz(x, &mut dev[..self.n]);
        xyz_lab(self.inp.to_xyz(&dev[..self.n]))
    }
}

/// BlackPointUsingPerceptualBlack
fn black_perceptual(p: &Prof) -> Option<[f64; 3]> {
    if !p.supports_in(ICC_PERCEPTUAL) {
        return Some([0.0; 3]);
    }
    let rt = RoundTrip::new(p, ICC_PERCEPTUAL)?;
    Some(neutral(rt.run([0.0; 3])))
}

/// cmsDetectBlackPoint (None: lcms returns FALSE; the callers take 0 then)
fn black_in(p: &Prof, intent: u32) -> Option<[f64; 3]> {
    if intent > ICC_SATURATION {
        return None;
    }
    if p.v4() && (intent == ICC_PERCEPTUAL || intent == ICC_SATURATION) {
        if p.matrix_shaper() {
            return black_darker(p, ICC_RELATIVE);
        }
        return Some(PERCEPTUAL_BLACK);
    }
    if intent == ICC_RELATIVE && p.class == CL_PRTR && p.cs == CS_CMYK {
        return black_perceptual(p);
    }
    black_darker(p, intent)
}

/// RootOfLeastSquaresFitQuadraticCurve (with lcms's clamps as they are)
fn quad_root(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len();
    if n < 4 {
        return 0.0;
    }
    let (mut sx, mut sx2, mut sx3, mut sx4, mut sy, mut syx, mut syx2) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..n {
        let (xn, yn) = (x[i], y[i]);
        sx += xn;
        sx2 += xn * xn;
        sx3 += xn * xn * xn;
        sx4 += xn * xn * xn * xn;
        sy += yn;
        syx += yn * xn;
        syx2 += yn * xn * xn;
    }
    let m = [n as f64, sx, sx2, sx, sx2, sx3, sx2, sx3, sx4];
    let det = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6]) + m[2] * (m[3] * m[7] - m[4] * m[6]);
    if det.abs() < DET_TOL {
        return 0.0;
    }
    let Some(mi) = mat3_inv(&m) else { return 0.0 };
    let v = [sy, syx, syx2];
    let r = |i: usize| mi[i * 3] * v[0] + mi[i * 3 + 1] * v[1] + mi[i * 3 + 2] * v[2];
    let (c, b, a) = (r(0), r(1), r(2));
    if a.abs() < 1.0e-10 {
        if b.abs() < 1.0e-10 {
            return 0.0;
        }
        // lcms: cmsmin(0, cmsmax(50, -c / b)), which is always 0
        return 0.0;
    }
    let d = b * b - 4.0 * a * c;
    if d <= 0.0 {
        return 0.0;
    }
    let rt = (-b + rt::fx::sqrtd(d)) / (2.0 * a);
    rt.min(50.0).max(0.0)
}

/// cmsDetectDestinationBlackPoint
fn black_out(p: &Prof, intent: u32) -> Option<[f64; 3]> {
    if intent > ICC_SATURATION {
        return None;
    }
    if p.v4() && (intent == ICC_PERCEPTUAL || intent == ICC_SATURATION) {
        if p.matrix_shaper() {
            return black_darker(p, ICC_RELATIVE);
        }
        return Some(PERCEPTUAL_BLACK);
    }
    if !p.clut_out(intent) || !matches!(p.cs, CS_GRAY | CS_RGB | CS_CMYK) {
        return black_in(p, intent);
    }
    let ini = if intent == ICC_RELATIVE { xyz_lab(black_in(p, intent)?) } else { [0.0; 3] };
    let rt = RoundTrip::new(p, intent)?;
    let (mut inr, mut outr) = ([0f64; 256], [0f64; 256]);
    let (ia, ib) = (ini[1].clamp(-50.0, 50.0), ini[2].clamp(-50.0, 50.0));
    for l in 0..256 {
        let lab = [l as f64 * 100.0 / 255.0, ia, ib];
        inr[l] = lab[0];
        outr[l] = rt.run(lab)[0];
    }
    for l in (1..=254).rev() {
        outr[l] = outr[l].min(outr[l + 1]);
    }
    if !(outr[0] < outr[255]) {
        return Some([0.0; 3]);
    }
    let (minl, maxl) = (outr[0], outr[255]);
    if intent == ICC_RELATIVE {
        let straight = (0..256).all(|l| inr[l] <= minl + 0.2 * (maxl - minl) || (inr[l] - outr[l]).abs() < 4.0);
        if straight {
            return Some(lab_xyz(ini));
        }
    }
    let (lo, hi) = if intent == ICC_RELATIVE { (0.1, 0.5) } else { (0.03, 0.25) };
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for l in 0..256 {
        let y = (outr[l] - minl) / (maxl - minl);
        if y >= lo && y < hi {
            xs.push(inr[l]);
            ys.push(y);
        }
    }
    if xs.len() < 3 {
        return Some([0.0; 3]);
    }
    let l = quad_root(&xs, &ys).max(0.0);
    Some(lab_xyz([l, ini[1], ini[2]]))
}

// ------------------------------------------------------------------ the transform

/// a colour transform from one profile to another, every device space
pub struct ColorTransform {
    nin: usize,
    nout: usize,
    src: Arc<In>,
    dst: Arc<Out>,
    a: [f64; 3],
    b: [f64; 3],
}

impl ColorTransform {
    /// a transform from profile src to profile dst (None = the built-in sRGB)
    pub fn new(src: &[u8], dst: Option<&[u8]>, intent: u32, flags: u32) -> Result<ColorTransform, i32> {
        if intent > ICC_ABSOLUTE {
            return Err(ERR_UNSUPPORTED);
        }
        let dst = dst.unwrap_or_else(|| icc_builtin(ICC_BI_SRGB).unwrap_or(&[]));
        let ps = Prof::parse(src)?;
        let pd = Prof::parse(dst)?;
        let s = In::read(&ps, intent)?;
        let d = Out::read(&pd, intent)?;
        let (mut a, mut b) = ([1.0; 3], [0.0; 3]);
        if intent == ICC_ABSOLUTE {
            for i in 0..3 {
                if pd.wtpt[i].abs() > 1e-6 {
                    a[i] = ps.wtpt[i] / pd.wtpt[i];
                }
            }
        } else if flags & ICF_BPC != 0 || (pd.v4() && (intent == ICC_PERCEPTUAL || intent == ICC_SATURATION)) {
            let bi = black_in(&ps, intent).unwrap_or([0.0; 3]);
            let bo = black_out(&pd, intent).unwrap_or([0.0; 3]);
            if bi != bo {
                (a, b) = bpc(bi, bo);
            }
        }
        Ok(ColorTransform { nin: ps.n, nout: pd.n, src: Arc::new(s), dst: Arc::new(d), a, b })
    }

    /// the channels of the source profile's space
    pub fn inputs(&self) -> usize {
        self.nin
    }

    /// the channels of the destination profile's space
    pub fn outputs(&self) -> usize {
        self.nout
    }

    /// one colour: inputs 0..1 in the source's encoding -> outputs 0..1 (as many as out holds,
    /// at most outputs())
    pub fn eval(&self, input: &[f64], out: &mut [f64]) {
        let n = out.len().min(self.nout);
        self.dst.from_xyz(self.xyz(input), &mut out[..n]);
    }

    /// the source's colour in the PCS, the intent's adjustment applied
    fn xyz(&self, input: &[f64]) -> [f64; 3] {
        let mut x = self.src.to_xyz(input);
        for i in 0..3 {
            x[i] = x[i] * self.a[i] + self.b[i];
        }
        x
    }
}

// ------------------------------------------------------------------ the grid

/// entries of the tables that end a grey or RGB channel of a grid: linear (j / POST_N)^2
const POST_N: usize = 4096;

/// a transform of 1 to 4 inputs sampled on a grid, for many pixels, as LittleCMS
/// prelinearises: the separable first stage of the source (its TRCs, input tables or A
/// curves) goes per pixel through tables, the grid holds the rest in the source's own PCS
/// (Lab or XYZ, the intent's adjustment applied).  A LUT's CLUT is piecewise linear there,
/// and on a grid of a multiple of its density the interpolation gives it exactly.  Each pixel
/// then goes to XYZ and through the destination; grey and RGB end through a table of the
/// inverse curve.
pub struct ColorGrid {
    nin: usize,
    nout: usize,
    /// nodes per axis
    k: usize,
    st: [usize; 4],
    /// the 3 middle values of every node (In::mid)
    v: Vec<f32>,
    /// per input POST_N + 1 values of the first stage at j / POST_N, and 256 at the 8-bit values
    shape: Vec<f32>,
    shape8: Vec<f32>,
    /// per PCS channel POST_N + 1 values of the last stage at j / POST_N (None: the identity)
    tail: Option<Vec<f32>>,
    /// what follows the CLUT is computed per pixel (an mAB's M curves, matrix, B curves)
    after_whole: bool,
    src: Arc<In>,
    a: [f64; 3],
    b: [f64; 3],
    dst: Arc<Out>,
    /// grey and RGB: per channel POST_N + 1 values of the inverse curve at linear (j / POST_N)^2
    post: Option<Vec<f32>>,
}

impl ColorGrid {
    /// the grid of xf: 256 nodes (1 input), 65^2, 33^3, 17^4; None for more inputs
    pub fn new(xf: &ColorTransform) -> Option<ColorGrid> {
        let nin = xf.nin;
        let k = match nin {
            1 => 256,
            2 => 65,
            3 => 33,
            4 => 17,
            _ => return None,
        };
        let mut st = [0usize; 4];
        let mut s = 3;
        for d in (0..nin).rev() {
            st[d] = s;
            s *= k;
        }
        let nodes = s / 3;
        let mut v = vec![0f32; s];
        for i in 0..nodes {
            let mut u = [0f64; MAXCH];
            let mut r = i;
            for d in (0..nin).rev() {
                u[d] = (r % k) as f64 / (k - 1) as f64;
                r /= k;
            }
            let x = xf.src.mid(&mut u);
            for c in 0..3 {
                v[i * 3 + c] = x[c] as f32;
            }
        }
        let tail = xf.src.has_tail().then(|| {
            let mut p = vec![0f32; 3 * (POST_N + 1)];
            for c in 0..3 {
                for j in 0..=POST_N {
                    p[c * (POST_N + 1) + j] = xf.src.tail(c, j as f64 / POST_N as f64) as f32;
                }
            }
            p
        });
        let mut shape = vec![0f32; nin * (POST_N + 1)];
        let mut shape8 = vec![0f32; nin * 256];
        for c in 0..nin {
            for j in 0..=POST_N {
                shape[c * (POST_N + 1) + j] = xf.src.shape(c, j as f64 / POST_N as f64) as f32;
            }
            for j in 0..256 {
                shape8[c * 256 + j] = xf.src.shape(c, j as f64 / 255.0) as f32;
            }
        }
        let nout = xf.nout;
        let post = matches!(*xf.dst, Out::Gray { .. } | Out::Rgb { .. }).then(|| {
            let mut p = vec![0f32; nout * (POST_N + 1)];
            for c in 0..nout {
                for j in 0..=POST_N {
                    let x = j as f64 / POST_N as f64;
                    p[c * (POST_N + 1) + j] = xf.dst.post(c, x * x) as f32;
                }
            }
            p
        });
        let after_whole = xf.src.after_whole();
        Some(ColorGrid { nin, nout, k, st, v, shape, shape8, tail, after_whole, src: xf.src.clone(), a: xf.a, b: xf.b, dst: xf.dst.clone(), post })
    }

    /// the channels of the source's space
    pub fn inputs(&self) -> usize {
        self.nin
    }

    /// the channels of the destination's space
    pub fn outputs(&self) -> usize {
        self.nout
    }

    /// one colour: inputs 0..1 -> outputs 0..1 (as many as out holds, at most outputs())
    pub fn eval(&self, input: &[f32], out: &mut [f32]) {
        let mut u = [0f32; 4];
        for (d, x) in u.iter_mut().enumerate().take(self.nin) {
            let v = input.get(d).copied().unwrap_or(0.0);
            let v = if v > 0.0 { if v < 1.0 { v } else { 1.0 } } else { 0.0 }; // NaN -> 0
            let s = v * POST_N as f32;
            let mut i = s as usize;
            if i > POST_N - 1 {
                i = POST_N - 1;
            }
            let t = &self.shape[d * (POST_N + 1)..];
            *x = t[i] + (t[i + 1] - t[i]) * (s - i as f32);
        }
        let p = self.interp(&u[..self.nin]);
        self.finish(p, out);
    }

    /// the middle values of the grid -> the destination's values
    fn finish(&self, p: [f32; 3], out: &mut [f32]) {
        let mut q = [p[0] as f64, p[1] as f64, p[2] as f64];
        if let Some(t) = &self.tail {
            for (c, x) in q.iter_mut().enumerate() {
                let v = *x as f32;
                let v = if v > 0.0 { if v < 1.0 { v } else { 1.0 } } else { 0.0 }; // NaN -> 0
                let s = v * POST_N as f32;
                let mut i = s as usize;
                if i > POST_N - 1 {
                    i = POST_N - 1;
                }
                let tt = &t[c * (POST_N + 1)..];
                *x = (tt[i] + (tt[i + 1] - tt[i]) * (s - i as f32)) as f64;
            }
        }
        if self.after_whole {
            self.src.after(&mut q);
        }
        let mut xyz = self.src.decode(q);
        for c in 0..3 {
            xyz[c] = xyz[c] * self.a[c] + self.b[c];
        }
        let mut pre = [0f64; MAX_CHANNELS];
        self.dst.pre(xyz, &mut pre[..self.nout]);
        let n = out.len().min(self.nout);
        match &self.post {
            None => {
                for c in 0..n {
                    out[c] = pre[c] as f32;
                }
            }
            Some(p) => {
                for c in 0..n {
                    let x = pre[c] as f32;
                    let x = if x > 0.0 { if x < 1.0 { x } else { 1.0 } } else { 0.0 }; // NaN -> 0
                    let s = rt::fx::sqrt(x) * POST_N as f32;
                    let mut i = s as usize;
                    if i > POST_N - 1 {
                        i = POST_N - 1;
                    }
                    let f = s - i as f32;
                    let t = &p[c * (POST_N + 1)..];
                    out[c] = t[i] + (t[i + 1] - t[i]) * f;
                }
            }
        }
    }

    /// the grid at the shaped inputs: 1 input linear, 2 bilinear, 3 tetrahedral, 4 linear in
    /// the first between the tetrahedra of the others (as lcms interpolates)
    fn interp(&self, input: &[f32]) -> [f32; 3] {
        let mut f = [0f32; 4];
        let mut base = 0usize;
        let km = (self.k - 1) as f32;
        for d in 0..self.nin {
            let x = input.get(d).copied().unwrap_or(0.0);
            let x = if x > 0.0 { if x < 1.0 { x } else { 1.0 } } else { 0.0 }; // NaN -> 0
            let xs = x * km;
            let mut i = xs as usize;
            if i > self.k - 2 {
                i = self.k - 2;
            }
            f[d] = xs - i as f32;
            base += i * self.st[d];
        }
        let at = |o: usize| self.v[o];
        let mut out = [0f32; 3];
        match self.nin {
            1 => {
                let s = self.st[0];
                for c in 0..3 {
                    let a = at(base + c);
                    out[c] = a + (at(base + s + c) - a) * f[0];
                }
            }
            2 => {
                let (sx, sy) = (self.st[0], self.st[1]);
                for c in 0..3 {
                    let (d00, d01, d10, d11) = (at(base + c), at(base + sy + c), at(base + sx + c), at(base + sx + sy + c));
                    let x0 = d00 + (d10 - d00) * f[0];
                    let x1 = d01 + (d11 - d01) * f[0];
                    out[c] = x0 + (x1 - x0) * f[1];
                }
            }
            _ => {
                let o = self.nin - 3;
                let mut fs = [f[o], f[o + 1], f[o + 2]];
                let mut ss = [self.st[o], self.st[o + 1], self.st[o + 2]];
                for (i, j) in [(0, 1), (1, 2), (0, 1)] {
                    if !(fs[i] >= fs[j]) {
                        fs.swap(i, j);
                        ss.swap(i, j);
                    }
                }
                let tet = |b: usize, c: usize| {
                    let mut p = b + c;
                    let c0 = at(p);
                    let mut acc = c0;
                    let mut prev = c0;
                    for k in 0..3 {
                        p += ss[k];
                        let x = at(p);
                        acc += (x - prev) * fs[k];
                        prev = x;
                    }
                    acc
                };
                for c in 0..3 {
                    let a = tet(base, c);
                    out[c] = if o == 1 && f[0] != 0.0 { a + (tet(base + self.st[0], c) - a) * f[0] } else { a };
                }
            }
        }
        out
    }

    /// interleaved 8-bit pixels: src inputs() bytes each -> dst outputs() bytes each (as many
    /// pixels as both hold)
    pub fn rows8(&self, src: &[u8], dst: &mut [u8]) {
        let (ni, no) = (self.nin, self.nout);
        let n = (src.len() / ni).min(dst.len() / no);
        let to8 = |v: f32| {
            let x = v * 255.0 + 0.5;
            if x > 0.0 { if x < 255.0 { x as u8 } else { 255 } } else { 0 }
        };
        let mut inp = [0f32; 4];
        let mut out = [0f32; MAX_CHANNELS];
        let mut last: Option<&[u8]> = None;
        for i in 0..n {
            let s = &src[i * ni..(i + 1) * ni];
            if last == Some(s) {
                dst.copy_within((i - 1) * no..i * no, i * no);
                continue;
            }
            for d in 0..ni {
                inp[d] = self.shape8[d * 256 + s[d] as usize];
            }
            let p = self.interp(&inp[..ni]);
            self.finish(p, &mut out[..no]);
            for c in 0..no {
                dst[i * no + c] = to8(out[c]);
            }
            last = Some(s);
        }
    }
}
