// ops_icc -- codectest ops 320..339: colour management               [apps/codectest/src/icc_ops.s]
//
//   op 320 xform     data = {u32 slen, dlen, intent, flags, npx} + src + dst + npx BGRA
//                    arg = row length (0 = all pixels in one call) -> result ICX_* kind
//                    (or ERR_*), data = the converted pixels
//   op 321 inplace   same, converted in place (src == dst)
//   op 322 builtin   arg = ICC_BI_* -> result length (-1 unknown id), data = profile
//   op 323 describe  data = profile, arg = cap -> result bytes, data = text (with its NUL)
//   op 324 bench     like 320, arg = repetitions -> result microseconds, data = u32 kind
//   op 325 monitor   arg = window (-1 primary monitor) -> result 1 found / 0, data =
//                    {u32 len, u64 key} + the first 128 bytes (header only)
//   op 326 build     like 320 without pixels -> result kind / ERR_* (fuzzing)
//   op 327 cms eval  data = {u32 slen, dlen, intent, flags, n} + src + dst + n colours of
//                    inputs() f64 (icc_cms::ColorTransform) -> result outputs() (or ERR_*),
//                    data = n colours of outputs() f64
//   op 328 cms grid  data = {u32 slen, dlen, intent, flags, npx} + src + dst + npx pixels of
//                    inputs() bytes (ColorGrid::rows8) -> result outputs() (-1: more than 4
//                    inputs), data = npx pixels of outputs() bytes
//   op 329 cms build like 327 without colours -> result inputs() << 8 | outputs() / ERR_*
//   op 330 cms info  data = profile -> result channels / ERR_*, data = class, space, PCS (4
//                    bytes each), u32 version
//   (empty slen / dlen = the built-in sRGB; a malformed record -> -100)
//
// The LUT grids are built on the worker pool (img_core::icc_xform::set_parallel).

use alloc::vec;
use alloc::vec::Vec;

use img_core::icc_cms::{profile_info, ColorGrid, ColorTransform};
use img_core::icc_xform::{icc_builtin, icc_describe, set_parallel, IccXform};

use crate::{Ct, u32_at};

const IH_SIZE: usize = 20; // record header bytes
const R_BAD: i32 = -100;

/// plat::parallel_for for the LUT grids of img_core (which does not depend on plat)
fn par(n: usize, f: &(dyn Fn(usize) + Sync)) {
    let _ = plat::parallel_for(n, &|i, _| f(i));
}

/// run op (one record via ct.record); false = unknown op
pub fn op(ct: &mut Ct, op: u32, arg: u32, data: &[u8]) -> bool {
    set_parallel(par);
    match op {
        320 | 321 | 324 | 326 => xform(ct, op, arg, data),
        327..=329 => cms(ct, op, data),
        330 => match profile_info(data) {
            Ok(i) => {
                let mut d = Vec::with_capacity(16);
                d.extend_from_slice(&i.class);
                d.extend_from_slice(&i.space);
                d.extend_from_slice(&i.pcs);
                d.extend_from_slice(&i.version.to_le_bytes());
                ct.record(i.channels as i32, &d);
            }
            Err(e) => ct.record(e, &[]),
        },
        322 => match icc_builtin(arg) {
            Some(b) => ct.record(b.len() as i32, b),
            None => ct.record(-1, &[]),
        },
        323 => {
            // output capacity arg (1..4096)
            if arg.wrapping_sub(1) > 4095 {
                ct.record(R_BAD, &[]);
            } else {
                let mut buf = vec![0u8; arg as usize];
                let n = icc_describe(data, &mut buf);
                ct.record(n as i32, &buf[..n + 1]);
            }
        }
        325 => {
            let w = arg as i32;
            let key = plat::monitor_key(w);
            let icc = plat::monitor_icc(w);
            let len = icc.as_ref().map_or(0, |b| b.len());
            let mut d = Vec::with_capacity(12 + 128);
            d.extend_from_slice(&(len as u32).to_le_bytes());
            d.extend_from_slice(&key.to_le_bytes());
            if let Some(b) = &icc {
                d.extend_from_slice(&b[..len.min(128)]);
            }
            ct.record(icc.is_some() as i32, &d);
        }
        _ => return false,
    }
    true
}

// ops 320 / 321 / 324 / 326  [icc_op .io_x]
fn xform(ct: &mut Ct, op: u32, arg: u32, data: &[u8]) {
    if data.len() < IH_SIZE {
        return ct.record(R_BAD, &[]);
    }
    let slen = u32_at(data, 0) as usize;
    let dlen = u32_at(data, 4) as usize;
    let npx = u32_at(data, 16) as usize;
    let pend = IH_SIZE + slen + dlen;
    if pend > data.len() || pend + npx * 4 > data.len() {
        return ct.record(R_BAD, &[]);
    }
    let src = (slen != 0).then(|| &data[IH_SIZE..IH_SIZE + slen]);
    let dst = (dlen != 0).then(|| &data[IH_SIZE + slen..pend]);
    let px = &data[pend..pend + npx * 4];
    let xf = match IccXform::build(src, dst, u32_at(data, 8), u32_at(data, 12)) {
        Ok(xf) => xf,
        Err(e) => return ct.record(e, &[]),
    };
    match op {
        326 => ct.record(xf.kind() as i32, &[]),
        324 => {
            let mut out = vec![0u8; npx * 4];
            let t0 = plat::time_us();
            for _ in 0..arg {
                xf.row(px, &mut out);
            }
            let us = plat::time_us() - t0;
            ct.record(us as i32, &xf.kind().to_le_bytes());
        }
        _ => {
            // rows of arg pixels (0 = one call); in place: a copy of the input
            let mut out = vec![0u8; npx * 4];
            if op == 321 {
                out.copy_from_slice(px);
            }
            let mut i = 0;
            while i < npx {
                let mut n = npx - i;
                if arg != 0 && n > arg as usize {
                    n = arg as usize;
                }
                let o = &mut out[i * 4..(i + n) * 4];
                if op == 321 {
                    xf.row_in_place(o);
                } else {
                    xf.row(&px[i * 4..(i + n) * 4], o);
                }
                i += n;
            }
            ct.record(xf.kind() as i32, &out);
        }
    }
}

// ops 327 / 328 / 329: icc_cms
fn cms(ct: &mut Ct, op: u32, data: &[u8]) {
    if data.len() < IH_SIZE {
        return ct.record(R_BAD, &[]);
    }
    let slen = u32_at(data, 0) as usize;
    let dlen = u32_at(data, 4) as usize;
    let n = u32_at(data, 16) as usize;
    let pend = IH_SIZE + slen + dlen;
    if slen == 0 || pend > data.len() {
        return ct.record(R_BAD, &[]);
    }
    let src = &data[IH_SIZE..IH_SIZE + slen];
    let dst = (dlen != 0).then(|| &data[IH_SIZE + slen..pend]);
    let xf = match ColorTransform::new(src, dst, u32_at(data, 8), u32_at(data, 12)) {
        Ok(xf) => xf,
        Err(e) => return ct.record(e, &[]),
    };
    let (ni, no) = (xf.inputs(), xf.outputs());
    let body = &data[pend..];
    // the result's length within a record of the batch (u32), and within 1 GB
    let fits = |b: Option<usize>| b.is_some_and(|b| b <= 1 << 30);
    match op {
        329 => ct.record((ni << 8 | no) as i32, &[]),
        327 => {
            if n.checked_mul(ni * 8).is_none_or(|b| b > body.len()) {
                return ct.record(R_BAD, &[]);
            }
            if !fits(n.checked_mul(no * 8)) {
                return ct.record(R_BAD, &[]);
            }
            let mut out = Vec::with_capacity(n * no * 8);
            let mut inp = vec![0f64; ni];
            let mut o = vec![0f64; no];
            for k in 0..n {
                for (c, v) in inp.iter_mut().enumerate() {
                    let at = (k * ni + c) * 8;
                    *v = f64::from_le_bytes(body[at..at + 8].try_into().unwrap_or([0; 8]));
                }
                xf.eval(&inp, &mut o);
                for v in &o {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            ct.record(no as i32, &out);
        }
        _ => {
            if n.checked_mul(ni).is_none_or(|b| b > body.len()) {
                return ct.record(R_BAD, &[]);
            }
            let Some(g) = ColorGrid::new(&xf) else { return ct.record(-1, &[]) };
            if !fits(n.checked_mul(no)) {
                return ct.record(R_BAD, &[]);
            }
            let mut out = vec![0u8; n * no];
            g.rows8(&body[..n * ni], &mut out);
            ct.record(no as i32, &out);
        }
    }
}
