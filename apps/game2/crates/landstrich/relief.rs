//! The land without what men built, as a picture from above: the heights' colours or what grows there, light from the north-west, its waters.

use crate::flusslauf::P;
use crate::form::{fein, Feld};
use crate::gelaende::Landschaft;
use crate::noise::{floor_i, grad, smooth, sqrt_fast};
use crate::wasser::{Gewaesser, Ufer, Wasser};
use crate::{lot, Werk};
use alloc::vec::Vec;

/// the colours of a school atlas: green low, brown high, white above
fn atlas(h: f32) -> [f32; 3] {
    const T: [(f32, [f32; 3]); 11] = [
        (-60.0, [120.0, 170.0, 130.0]), (0.0, [146.0, 190.0, 134.0]), (30.0, [172.0, 206.0, 142.0]), (80.0, [202.0, 218.0, 154.0]), (160.0, [230.0, 224.0, 166.0]), (300.0, [222.0, 196.0, 140.0]), (480.0, [200.0, 164.0, 114.0]),
        (750.0, [172.0, 134.0, 98.0]), (1100.0, [160.0, 138.0, 124.0]), (1500.0, [206.0, 202.0, 204.0]), (2000.0, [250.0, 250.0, 254.0]),
    ];
    for w in T.windows(2) {
        if h < w[1].0 {
            let t = ((h - w[0].0) / (w[1].0 - w[0].0)).max(0.0);
            return core::array::from_fn(|i| w[0].1[i] + (w[1].1[i] - w[0].1[i]) * t);
        }
    }
    T[10].1
}

/// as from an aeroplane: fields on good soil, woods on poor and steep ground, heath, bog, rock
fn natur(l: &Landschaft, x: f32, z: f32, h: f32, fern: bool) -> [f32; 3] {
    let b = l.boden(x, z);
    let s = l.plan.salz;
    // (parcels as patches, only to give an idea)
    let feld = crate::noise::rand01(floor_i((x + 0.3 * z) / 330.0), floor_i((z - 0.3 * x) / 210.0), s ^ 0x3A);
    // (from high up they run together)
    let feld = if fern { 0.9 } else { feld };
    let mut c = if fern { [156.0, 160.0, 98.0] } else if feld < 0.3 { [196.0, 178.0, 122.0] } else if feld < 0.5 { [150.0, 132.0, 96.0] } else if feld < 0.8 { [140.0, 164.0, 92.0] } else { [118.0, 148.0, 84.0] };
    let m = |c: &mut [f32; 3], z: [f32; 3], w: f32| for i in 0..3 { c[i] += (z[i] - c[i]) * w.clamp(0.0, 1.0) };
    if fern {
        m(&mut c, [186.0, 170.0, 112.0], 0.8 * smooth(0.55, 0.95, b.guete));
        m(&mut c, [132.0, 154.0, 88.0], 0.8 * smooth(0.55, 0.30, b.guete));
    }
    m(&mut c, [128.0, 158.0, 94.0], smooth(0.45, 0.7, b.naesse));
    m(&mut c, [146.0, 124.0, 112.0], if b.heide > 0.5 && grad(x / 900.0, z / 900.0, s ^ 0x3B) > 0.05 { 0.85 } else { 0.0 });
    m(&mut c, [124.0, 112.0, 84.0], 0.9 * smooth(0.4, 0.7, b.moor));
    let wald = b.wald + 0.42 * grad(x / 1900.0, z / 1900.0, s ^ 0x3C) + 0.22 * grad(x / 520.0, z / 520.0, s ^ 0x3D);
    if wald > 0.52 {
        let nadel = smooth(250.0, 700.0, h) + 0.6 * b.heide + 0.5 * grad(x / 1500.0, z / 1500.0, s ^ 0x3E);
        c = if nadel > 0.45 { [58.0, 84.0, 60.0] } else { [80.0, 108.0, 62.0] };
    }
    m(&mut c, [150.0, 160.0, 112.0], smooth(1250.0, 1420.0, h) * if wald > 0.52 { 0.0 } else { 1.0 });
    m(&mut c, [176.0, 172.0, 166.0], smooth(1480.0, 1680.0, h));
    c
}

/// what a picture shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Hoehen,
    Natur,
}

/// the box [x0, z0, x1, z1] as `b` pixels across: RGBA, its height in pixels
pub fn malen(f: &Feld, w: &Wasser, l: &Landschaft, k: [f32; 4], b: usize, art: Art, werk: &Werk) -> (Vec<u8>, usize) {
    let salz = l.plan.salz;
    let h = (b as f32 * (k[3] - k[1]) / (k[2] - k[0])) as usize;
    let m = (k[2] - k[0]) / b as f32;
    let ueber = if m > 60.0 { 4.5 } else if m > 20.0 { 2.8 } else { 1.6 };
    // (near by with the beds, from afar the open land)
    let genau = m < 14.0;
    let hoehe = |x: f32, z: f32| {
        let v = f.spline(x, z);
        if genau { w.bett(x, z, v + fein(x, z, v, salz)) } else { v }
    };
    let mut px = werk.alle(h, &|y| {
        let mut zeile = Vec::with_capacity(b * 4);
        for x in 0..b {
            let (wx, wz) = (k[0] + (x as f32 + 0.5) * m, k[1] + (y as f32 + 0.5) * m);
            let nass = if genau { w.zelle(wx, wz).map(|z| (z.tief, z.schaum)) } else { w.see(wx, wz).filter(|s| s.0 < 0.0).map(|s| (-0.02 * s.0, 0.0)) };
            let c = if let Some((t, s)) = nass {
                let t = sqrt_fast((t / 5.0).clamp(0.0, 1.0));
                [122.0 - 60.0 * t, 166.0 - 58.0 * t, 196.0 - 40.0 * t].map(|v| v + (242.0 - v) * s)
            } else {
                let d = if genau { m.max(2.0) } else { m.max(20.0) * 0.7 };
                let v = hoehe(wx, wz);
                let (dx, dz) = ((hoehe(wx + d, wz) - hoehe(wx - d, wz)) / (2.0 * d) * ueber, (hoehe(wx, wz + d) - hoehe(wx, wz - d)) / (2.0 * d) * ueber);
                let licht = (dx * 0.6 + dz * 0.6 + 0.62) / sqrt_fast(1.0 + dx * dx + dz * dz) / 0.62;
                let licht = (0.36 + 0.64 * licht).clamp(0.25, 1.32);
                let mut c = if art == Art::Natur { natur(l, wx, wz, v, m > 60.0) } else { atlas(v) };
                if genau {
                    if let Some((u, d, _)) = w.ufer(wx, wz).filter(|u| u.1 < 5.0 || w.kiesbett(wx, wz)) {
                        let t = if d > 5.0 { 1.0 } else { 1.0 - smooth(2.0, 5.0, d) };
                        let z = match u {
                            Ufer::Sand => [224.0, 208.0, 158.0],
                            Ufer::Kies => [196.0, 192.0, 182.0],
                            Ufer::Schilf => [142.0, 150.0, 88.0],
                            Ufer::Fels => [146.0, 142.0, 138.0],
                            Ufer::Mauer => [130.0, 126.0, 124.0],
                            Ufer::Boeschung => [112.0, 146.0, 82.0],
                        };
                        for i in 0..3 {
                            c[i] += (z[i] - c[i]) * t;
                        }
                    }
                    if w.wall(wx, wz).is_some() {
                        c = [146.0, 170.0, 110.0];
                    }
                }
                c.map(|c| (c * licht).min(255.0))
            };
            zeile.extend([c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
        zeile
    }).concat();
    if !genau {
        let blau = [70.0, 116.0, 166.0];
        for (t, a) in w.laeufe.iter().zip(&w.laufarten) {
            let kanal = w.baender[a.band as usize].art == Gewaesser::Graben;
            linie(&mut px, b, h, k, m, t.a, t.b, t.halb[0].max(if kanal { 0.10 } else { 0.17 } * m), blau);
        }
        for q in &w.waelle {
            for p in q.punkte.windows(2) {
                linie(&mut px, b, h, k, m, p[0], p[1], 0.24 * m, [120.0, 84.0, 66.0]);
            }
        }
    }
    (px, h)
}

#[allow(clippy::too_many_arguments)]
fn linie(px: &mut [u8], b: usize, h: usize, k: [f32; 4], m: f32, a: P, e: P, halb: f32, c: [f32; 3]) {
    let (a, e) = (((a.0 - k[0]) / m, (a.1 - k[1]) / m), ((e.0 - k[0]) / m, (e.1 - k[1]) / m));
    let halb = halb / m;
    let (stark, halb) = if halb < 0.5 { (2.0 * halb, 0.5) } else { (1.0, halb) };
    let r = halb + 1.0;
    if a.0.max(e.0) < -r || a.1.max(e.1) < -r || a.0.min(e.0) > b as f32 + r || a.1.min(e.1) > h as f32 + r {
        return;
    }
    for y in floor_i(a.1.min(e.1) - r).max(0)..=floor_i(a.1.max(e.1) + r).min(h as i32 - 1) {
        for x in floor_i(a.0.min(e.0) - r).max(0)..=floor_i(a.0.max(e.0) + r).min(b as i32 - 1) {
            let d = sqrt_fast(lot(x as f32 + 0.5, y as f32 + 0.5, a.0, a.1, e.0, e.1)[0]);
            let w = (halb + 0.5 - d).clamp(0.0, 1.0) * stark;
            if w > 0.0 {
                let o = (y as usize * b + x as usize) * 4;
                for i in 0..3 {
                    px[o + i] = (px[o + i] as f32 * (1.0 - w) + c[i] * w) as u8;
                }
            }
        }
    }
}
