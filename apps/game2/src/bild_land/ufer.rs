// bild_land/ufer -- where land and water meet, and what men built there
//
//   Uferplan   the shores of lakes and the sea in pieces (what they are made of, which way the land lies), pipes under roads, jetties: once for the
//              region; the banks of running water are asked for square by square (in_quadrat)
//   grob       from afar a strip along each bank: reeds, gravel, sand, lush grass; walls that hold lakes, dykes' crests, locks, jetties, pipes
//   fein       near by: reeds stalk by stalk, stones on the banks and in fast water

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::{rausch, stufe, wurf};
use landstrich::orte::OrtArt;
use landstrich::seen::Seeart;
use landstrich::typen::Klasse;
use landstrich::wasser::{Gewaesser, Ufer, Wallart};
use landstrich::Landstrich;
use physics::math::{clamp, max, min, sincos, sqrt};
use physics::Vec3;

use super::feines::{zelle, Zelle};
use super::untergrund::BREIT;
use super::wege::bau::{balken, haut, quader, saeule, stab, zug, Station};
use super::wege::belag::{Leger, Reihe};
use super::wege::linien::{links, lot, plus, weit, V2};
use super::wege::stoffe::{self as st, fleck};
use super::{am_platz, boden, Bau, Stoff, Stoffbild, Wann, Welt};

const M: u8 = 4;
const SAUM_SCHILF: Stoff = Stoff(M, 1);
const SAUM_KIES: Stoff = Stoff(M, 2);
const SAUM_SAND: Stoff = Stoff(M, 3);
const SAUM_WIESE: Stoff = Stoff(M, 4);
const SCHILF: Stoff = Stoff(M, 5);

const I: Wann = Wann::Immer;

/// a piece of a bank: from a to b at the water's edge, the way to the land, the water's level
#[derive(Clone, Copy, Debug)]
pub struct Stueck {
    pub a: V2,
    pub b: V2,
    pub land: V2,
    pub y: f32,
    pub art: Ufer,
    /// how far the shore goes up the land
    pub breit: f32,
    /// a stream too narrow for the far view's ground
    pub schmal: bool,
    /// in a place: men keep it tidy
    pub ort: bool,
}

/// water under a road through pipes: where, along which way it runs, which way the road goes, its height, half its width
#[derive(Clone, Copy, Debug)]
pub struct Durchlass {
    pub ort: V2,
    pub lauf: V2,
    pub weg: V2,
    pub y: f32,
    pub oben: f32,
    pub halb: f32,
    pub breit: f32,
}

#[derive(Default)]
pub struct Uferplan {
    pub stuecke: Vec<Stueck>,
    pub durchlaesse: Vec<Durchlass>,
    /// jetties: where they begin, which way they go, how long, the water's level
    pub stege: Vec<(V2, V2, f32, f32)>,
    /// by squares of feines.rs
    pub korb: BTreeMap<(i32, i32), Vec<u32>>,
    pub durch: BTreeMap<(i32, i32), Vec<u32>>,
    pub steg: BTreeMap<(i32, i32), Vec<u32>>,
}

fn breite(u: Ufer, meer: bool) -> f32 {
    if meer { return 20.0 }
    match u { Ufer::Schilf => 4.6, Ufer::Kies => 4.6, Ufer::Sand => 6.0, Ufer::Boeschung => 3.8, Ufer::Fels => 3.6, Ufer::Mauer => 0.0 }
}

/// inside a place's outline (a single site has none that counts)
fn im_ort(l: &Landstrich, p: V2) -> bool {
    l.ortskorb.an(p[0] as f32, p[1] as f32).iter().any(|&n| { let o = &l.orte[n as usize]; o.art != OrtArt::Einzel && landstrich::geo::drin(&o.bestand.umriss, p[0] as f32 - o.x, p[1] as f32 - o.z) })
}

/// both banks of a piece of running water (Wasser::laeufe), where there is land beside it
fn flussufer(l: &Landstrich, i: usize) -> [Option<Stueck>; 2] {
    let (st, la) = (&l.wasser.laeufe[i], &l.wasser.laufarten[i]);
    let (a, b) = ([st.a.0 as f64, st.a.1 as f64], [st.b.0 as f64, st.b.1 as f64]);
    let e = weit(a, b);
    if e < 0.5 {
        return [None; 2];
    }
    let r = [(b[0] - a[0]) / e, (b[1] - a[1]) / e];
    let halb = max(st.halb[0] as f64, st.halb[1] as f64);
    let kanal = l.wasser.baender[la.band as usize].art == Gewaesser::Kanal;
    [(0usize, 1.0f64), (1, -1.0)].map(|(s, z)| {
        let q = links(r).map(|v| v * z);
        let (p, c) = (plus(a, q, st.halb[0] as f64), plus(b, q, st.halb[1] as f64));
        let m = plus([0.5 * (p[0] + c[0]), 0.5 * (p[1] + c[1])], q, 1.0);
        let (x, y) = (m[0] as f32, m[1] as f32);
        // (another water lies there: no bank)
        if am_platz(m[0], m[1]) || l.wasser.fluss(x, y).is_some_and(|f| f[0] < 0.2) || l.wasser.see(x, y).is_some_and(|s| s.0 < 0.2) {
            return None;
        }
        let art = if kanal { Ufer::Boeschung } else { la.ufer[s] };
        Some(Stueck { a: p, b: c, land: q, y: 0.5 * (st.y[0] + st.y[1]), art, breit: breite(art, false), schmal: halb <= BREIT as f64, ort: im_ort(l, m) })
    })
}

/// the banks and shores whose middles lie in a square (its corner, its side); a number of their own with each
fn in_quadrat(w: &Welt, e: V2, seite: f64, schmale: bool, f: &mut dyn FnMut(&Stueck, i64)) {
    let l = w.l;
    let hier = |m: V2| m[0] >= e[0] && m[1] >= e[1] && m[0] < e[0] + seite && m[1] < e[1] + seite;
    for n in l.wasser.korb.kasten([e[0] as f32, e[1] as f32, (e[0] + seite) as f32, (e[1] + seite) as f32]) {
        let q = &l.wasser.laeufe[n as usize];
        if !schmale && q.halb[0].max(q.halb[1]) <= BREIT || !hier([0.5 * (q.a.0 + q.b.0) as f64, 0.5 * (q.a.1 + q.b.1) as f64]) {
            continue;
        }
        for (k, s) in flussufer(l, n as usize).iter().enumerate() {
            if let Some(s) = s {
                f(s, 2 * n as i64 + k as i64);
            }
        }
    }
    let n = (seite / super::feines::SEITE + 0.5) as i32;
    let z0 = zelle(e[0] + 1.0, e[1] + 1.0);
    for z in (0..n).flat_map(|b| (0..n).map(move |a| (z0.0 + a, z0.1 + b))) {
        for &k in w.ufer.korb.get(&z).map_or(&[][..], |v| &v[..]) {
            f(&w.ufer.stuecke[k as usize], -1 - k as i64);
        }
    }
}

impl Uferplan {
    pub fn neu(l: &'static Landstrich, plan: &super::wege::linien::Netzplan) -> Uferplan {
        let mut u = Uferplan::default();
        let im_ort = |p: V2| im_ort(l, p);
        // ---- lakes, the sea: their rings
        for s in &l.wasser.seen {
            let meer = s.art == Seeart::Meer;
            for ring in core::iter::once(&s.rand).chain(&s.inseln) {
                for i in 0..ring.len() {
                    let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
                    let (a, b) = ([p.0 as f64, p.1 as f64], [q.0 as f64, q.1 as f64]);
                    let e = weit(a, b);
                    if !(0.5..400.0).contains(&e) {
                        continue;
                    }
                    let r = [(b[0] - a[0]) / e, (b[1] - a[1]) / e];
                    let mut q = links(r);
                    let m = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
                    // (which side is land)
                    let d = |z: f64| { let o = plus(m, q, 3.0 * z); l.wasser.see(o[0] as f32, o[1] as f32).map_or(0.0, |s| s.0) };
                    let (dl, dr) = (d(1.0), d(-1.0));
                    if dl.max(dr) < 0.5 || am_platz(m[0], m[1]) {
                        continue;
                    }
                    if dr > dl {
                        q = q.map(|v| -v);
                    }
                    let o = plus(m, q, 1.0);
                    let art = l.wasser.ufer(o[0] as f32, o[1] as f32).map_or(Ufer::Boeschung, |u| u.0);
                    let ort = im_ort(plus(m, q, 6.0));
                    // (pieces of 14 m)
                    let n = (e / 14.0) as usize + 1;
                    for k in 0..n {
                        let (x, y) = (plus(a, r, e * k as f64 / n as f64), plus(a, r, e * (k + 1) as f64 / n as f64));
                        u.stuecke.push(Stueck { a: x, b: y, land: q, y: s.y, art, breit: breite(art, meer && art == Ufer::Sand), schmal: false, ort });
                    }
                    // ---- a jetty now and then, where people live near by
                    let los = wurf(m[0] as i64, m[1] as i64, 0x91);
                    if !meer && matches!(s.art, Seeart::See | Seeart::Stausee | Seeart::Altarm) && art != Ufer::Fels && art != Ufer::Mauer && los < 0.10 * e / 14.0 && { let o = plus(m, q, 3.0); l.hoehe(o[0] as f32, o[1] as f32) < s.y + 0.95 } && u.stege.iter().rev().take(40).all(|t| weit(t.0, m) > 260.0)
                        && l.orte.iter().any(|o| { let (x, z) = (o.x as f64 - m[0], o.z as f64 - m[1]); x * x + z * z < (o.radius as f64 + 700.0) * (o.radius as f64 + 700.0) }) {
                        u.stege.push((plus(m, q, 2.5), q.map(|v| -v), 9.0 + 9.0 * (los * 97.0).rem_euclid_(1.0) as f32, s.y));
                    }
                }
            }
        }
        // ---- pipes: a narrow stream under a bank without a bridge
        for t in l.netz.stuecke.iter().filter(|t| !t.bruecke && !t.tunnel && t.klasse != Klasse::Feldweg) {
            let m = [0.5 * (t.a.0 + t.b.0) as f64, 0.5 * (t.a.1 + t.b.1) as f64];
            let Some((lf, _, [d, _, _])) = l.wasser.lauf(m[0] as f32, m[1] as f32) else { continue };
            let halb = max(lf.halb[0] as f64, lf.halb[1] as f64);
            if d > 7.0 || halb > 1.6 || am_platz(m[0], m[1]) {
                continue;
            }
            // (where the stream's piece goes through the road's)
            let (a, b, c, e) = ([t.a.0 as f64, t.a.1 as f64], [t.b.0 as f64, t.b.1 as f64], [lf.a.0 as f64, lf.a.1 as f64], [lf.b.0 as f64, lf.b.1 as f64]);
            let (r, s) = ([b[0] - a[0], b[1] - a[1]], [e[0] - c[0], e[1] - c[1]]);
            let k = r[0] * s[1] - r[1] * s[0];
            if k.abs() < 1e-6 {
                continue;
            }
            let v = ((c[0] - a[0]) * s[1] - (c[1] - a[1]) * s[0]) / k;
            let w = ((c[0] - a[0]) * r[1] - (c[1] - a[1]) * r[0]) / k;
            if !(-0.15..=1.15).contains(&v) || !(-0.6..=1.6).contains(&w) {
                continue;
            }
            let o = plus(a, r, v);
            if u.durchlaesse.iter().rev().take(30).any(|q| weit(q.ort, o) < 9.0) {
                continue;
            }
            let (lr, ls) = (weit(a, b).max(1e-6), weit(c, e).max(1e-6));
            u.durchlaesse.push(Durchlass { ort: o, lauf: [s[0] / ls, s[1] / ls], weg: [r[0] / lr, r[1] / lr], y: 0.5 * (lf.y[0] + lf.y[1]), oben: t.y[0] + (t.y[1] - t.y[0]) * v as f32, halb: t.klasse.halb(), breit: halb as f32 });
        }
        for (n, s) in u.stuecke.iter().enumerate() {
            u.korb.entry(zelle(0.5 * (s.a[0] + s.b[0]), 0.5 * (s.a[1] + s.b[1]))).or_default().push(n as u32);
        }
        for (n, d) in u.durchlaesse.iter().enumerate() {
            u.durch.entry(zelle(d.ort[0], d.ort[1])).or_default().push(n as u32);
        }
        for (n, d) in u.stege.iter().enumerate() {
            u.steg.entry(zelle(d.0[0], d.0[1])).or_default().push(n as u32);
        }
        let _ = plan;
        u
    }
}

trait Rest {
    fn rem_euclid_(self, m: f64) -> f64;
}

impl Rest for f64 {
    fn rem_euclid_(self, m: f64) -> f64 {
        let i = (self / m) as i64 as f64;
        let r = self - i * m;
        if r < 0.0 { r + m } else { r }
    }
}

/// the strips' pictures (u from the water up the land, v along it, 24 m), the reeds'
pub fn stoffe() -> Vec<Stoffbild> {
    const N: usize = 256;
    let saum = |f: &dyn Fn(f64, f64) -> [f64; 3], nass: f64, zack: f64, s: u64| {
        let mut b = Stoffbild::malen(N, |u, v, _, _| f(u, v));
        for y in 0..N {
            for x in 0..N {
                let (u, v) = ((x as f64 + 0.5) / N as f64, 1.0 - (y as f64 + 0.5) / N as f64);
                let q = zack * (fleck(u, v, [3, 14], s) + 0.6 * fleck(u, v, [6, 40], s + 1) + 0.35 * fleck(u, v, [14, 100], s + 2));
                let a = min(u - nass + 0.5 * q, 0.80 - u + q);
                b.rgba[(y * N + x) * 4 + 3] = (clamp(0.5 + 7.0 * a, 0.0, 1.0) * 255.0) as u8;
            }
        }
        (b.maske, b.rau) = (true, 0.96);
        b
    };
    let mal = |c: [f64; 3], k: f64| c.map(|v| v * k);
    let misch = |a: [f64; 3], b: [f64; 3], t: f64| -> [f64; 3] { let t = clamp(t, 0.0, 1.0); core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    let mut v = vec![
        saum(&|u, w| { let q = 1.0 + 0.7 * fleck(u, w, [40, 220], 1310) + 0.4 * fleck(u, w, [9, 60], 1311); mal(misch([0.235, 0.275, 0.135], [0.475, 0.455, 0.275], 0.5 + 1.3 * fleck(u, w, [5, 34], 1312)), q) }, 0.02, 0.75, 1313),
        saum(&|u, w| {
            let (a, b) = (wurf((u * 44.0) as i64, (w * 230.0) as i64, 1320), fleck(u, w, [6, 30], 1321));
            mal(misch([0.545, 0.525, 0.480], [0.40, 0.385, 0.355], 1.2 * a - 0.2 + b), 0.86 + 0.3 * a)
        }, 0.04, 0.55, 1323),
        saum(&|u, w| { let q = 1.0 + 0.10 * fleck(u, w, [60, 256], 1330) + 0.16 * fleck(u, w, [5, 22], 1331); mal(misch([0.50, 0.435, 0.33], [0.715, 0.655, 0.52], (u - 0.10) * 4.0), q) }, 0.02, 0.45, 1333),
        saum(&|u, w| { let q = 1.0 + 0.6 * fleck(u, w, [30, 180], 1340) + 0.4 * fleck(u, w, [6, 40], 1341); let busch = stufe(0.12, 0.26, fleck(u, w, [3, 20], 1342)); mal(misch([0.375, 0.430, 0.230], [0.205, 0.285, 0.130], busch), q) }, 0.06, 0.85, 1343),
    ];
    // ---- reeds: stalks with leaves, some with a plume
    v.push({
        const W: usize = 256;
        let mut b = Stoffbild::bild(W, vec![0u8; W * W * 4]);
        let mut rgb = vec![[0.0f64; 3]; W * W];
        let mut deckt = vec![0.0f64; W * W];
        let mut strich = |a: [f64; 2], e: [f64; 2], r0: f64, r1: f64, c: [f64; 3]| {
            let (x0, x1) = (min(a[0], e[0]) - max(r0, r1) - 0.006, max(a[0], e[0]) + max(r0, r1) + 0.006);
            let (y0, y1) = (min(a[1], e[1]) - max(r0, r1) - 0.006, max(a[1], e[1]) + max(r0, r1) + 0.006);
            let p = |v: f64| (clamp(v, 0.0, 1.0) * (W as f64 - 1.0)) as usize;
            for y in p(y0)..=p(y1) {
                for x in p(x0)..=p(x1) {
                    let (u, v) = ((x as f64 + 0.5) / W as f64, (y as f64 + 0.5) / W as f64);
                    let (d, t) = lot([u, v], a, e);
                    let k = clamp(0.5 + (r0 + (r1 - r0) * t - d) * W as f64, 0.0, 1.0);
                    if k > deckt[y * W + x] || k > 0.6 {
                        rgb[y * W + x] = c.map(|c| c * (0.80 + 0.30 * v));
                        deckt[y * W + x] = max(deckt[y * W + x], k);
                    }
                }
            }
        };
        for i in 0..34i64 {
            let w = |k: i64| wurf(i, k, 1350);
            let x = 0.06 + 0.88 * (i as f64 + w(0)) / 34.0;
            let h = 0.55 + 0.42 * w(1);
            let neig = 0.10 * (w(2) - 0.5);
            let ton = w(3);
            let c = misch([0.40, 0.43, 0.215], [0.60, 0.545, 0.345], ton * ton);
            let auf = |t: f64| [x + neig * t * t * 1.4, h * t];
            for s in 0..6 {
                strich(auf(s as f64 / 6.0), auf((s + 1) as f64 / 6.0), 0.0040, 0.0030, mal(c, 0.85));
            }
            for b in 0..5i64 {
                let t = 0.25 + 0.62 * (b as f64 + 0.6 * w(10 + b)) / 5.0;
                let z = if (b + i) % 2 == 0 { 1.0 } else { -1.0 };
                let o = auf(t);
                let l = 0.10 + 0.10 * w(20 + b);
                let blatt = |q: f64| [o[0] + z * l * q * 0.75, o[1] + l * (1.15 * q - 0.95 * q * q)];
                for s in 0..4 {
                    let (q0, q1) = (s as f64 / 4.0, (s + 1) as f64 / 4.0);
                    strich(blatt(q0), blatt(q1), 0.0065 * (1.0 - 0.8 * q0), 0.0065 * (1.0 - 0.8 * q1), mal(c, 0.92 + 0.2 * w(30 + b)));
                }
            }
            if w(5) < 0.55 && h > 0.7 {
                let o = auf(1.0);
                strich([o[0], o[1] - 0.06], [o[0] + 0.03 * (w(6) + 0.3), o[1] + 0.022], 0.011, 0.004, [0.42, 0.335, 0.265]);
            }
        }
        for y in 0..W {
            for x in 0..W {
                // (the picture's first row is its top)
                let q = (W - 1 - y) * W + x;
                for k in 0..3 {
                    b.rgba[q * 4 + k] = (clamp(if deckt[y * W + x] > 0.0 { rgb[y * W + x][k] } else { [0.40, 0.42, 0.24][k] }, 0.0, 1.0) * 255.0) as u8;
                }
                b.rgba[q * 4 + 3] = (deckt[y * W + x] * 255.0) as u8;
            }
        }
        (b.maske, b.beidseitig, b.rau) = (true, true, 0.9);
        b
    });
    v
}

pub fn grob(w: &Welt, b: &mut Bau, i: i32, k: i32) {
    let g = Leger { w, wann: Wann::Fern };
    in_quadrat(w, w.ecke(i, k), 1000.0, false, &mut |s, _| {
        if s.schmal || s.breit < 0.5 {
            return;
        }
        let stoff = match s.art { Ufer::Schilf if !s.ort => SAUM_SCHILF, Ufer::Sand if !s.ort => SAUM_SAND, Ufer::Kies | Ufer::Fels if !s.ort => SAUM_KIES, _ => SAUM_WIESE };
        let br = s.breit as f64;
        let l = weit(s.a, s.b);
        // (pieces of one bank go on in each other's picture: by where they lie)
        let v = |p: V2| (p[0] * (s.b[0] - s.a[0]) + p[1] * (s.b[1] - s.a[1])) / l.max(1e-6) / 24.0;
        let (va, vb) = { let a = v(s.a); let i = a as i64 as f64; (a - i, v(s.b) - i) };
        let r: Vec<Reihe> = [(s.a, va), (s.b, vb)].iter().map(|(p, v)| [-0.9, 0.3 * br, br].iter().map(|d| {
            let q = plus(*p, s.land, *d);
            (q, max(boden(w.l, q[0], q[1]), s.y as f64 - 0.35) + 0.22, [(d + 0.9) / (br + 0.9), *v])
        }).collect()).collect();
        g.gitter(b, stoff, &r);
    });
    for c in (0..4).flat_map(|z| (0..4).map(move |x| (4 * i + x, 4 * k + z))) {
        for &n in w.ufer.durch.get(&c).map_or(&[][..], |v| &v[..]) {
            rohr(w, b, &w.ufer.durchlaesse[n as usize]);
        }
        for &n in w.ufer.steg.get(&c).map_or(&[][..], |v| &v[..]) {
            steg(w, b, &w.ufer.stege[n as usize], n as i64);
        }
    }
    let l = w.l;
    let e = w.ecke(i, k);
    let hier = |x: f64, z: f64| x >= e[0] && z >= e[1] && x < e[0] + 1000.0 && z < e[1] + 1000.0;
    for q in &l.wasser.waelle {
        let m = q.punkte[q.punkte.len() / 2];
        match q.art {
            Wallart::Staumauer => if hier(m.0 as f64, m.1 as f64) { mauer(w, b, q) },
            // (a dyke: a way on its crest)
            Wallart::Deich => for (n, t) in q.punkte.windows(2).enumerate() {
                if hier(0.5 * (t[0].0 + t[1].0) as f64, 0.5 * (t[0].1 + t[1].1) as f64) {
                    let y = |x: f64, z: f64, f: f64| boden(l, x, z).max((q.krone[n] + (q.krone[n + 1] - q.krone[n]) * f as f32) as f64);
                    super::band(b, st::WEG, Wann::Fern, &q.punkte, n + 1, [1.3; 2], 20.0, n as f64 * 40.0, 16.0, &|x, z, f| y(x, z, f) + 0.30);
                    super::band(b, st::WEG, Wann::Nah, &q.punkte, n + 1, [1.3; 2], 10.0, n as f64 * 40.0, 16.0, &|x, z, f| y(x, z, f) + 0.05);
                }
            },
            Wallart::Erddamm => {}
        }
    }
    for q in &l.wasser.schleusen {
        if hier(q.x as f64, q.z as f64) {
            schleuse(w, b, q);
        }
    }
}

fn v3(p: V2, y: f64) -> Vec3 {
    Vec3::new(p[0], y, p[1])
}

/// the two ends of pipes under a road: walls with a round hole
fn rohr(w: &Welt, b: &mut Bau, d: &Durchlass) {
    let sinus = (d.lauf[0] * d.weg[1] - d.lauf[1] * d.weg[0]).abs().max(0.4);
    // (where the bank comes down to the water)
    let steigt = max((d.oben - 0.12 - d.y - 0.25) as f64, 0.0) / 0.55;
    let t = (d.halb as f64 + 0.8 + steigt) / sinus - 0.25;
    let q = links(d.lauf);
    let r = clamp(0.8 * d.breit as f64, 0.42, 0.95);
    let halb = r + 0.75;
    for z in [-1.0, 1.0] {
        let aus = Vec3::new(d.lauf[0] * z, 0.0, d.lauf[1] * z);
        let m = plus(d.ort, d.lauf, z * t);
        let quer = Vec3::new(q[0], 0.0, q[1]);
        let y = d.y as f64;
        let oben = min(y + r + 0.55, d.oben as f64 - 0.05);
        let o = v3(m, y + 0.12);
        let boden_ = boden(w.l, m[0], m[1]) - 0.5;
        // (the wall round the hole)
        let e = |x: f64, h: f64, v: f64| o + quer * x + Vec3::new(0.0, h, 0.0) + aus * v;
        let (u, h) = (min(boden_, y - 0.5) - o.y, oben - o.y);
        // (twelve ways out from its middle and those to the wall's corners)
        let mut wege: Vec<[f64; 2]> = (0..12).map(|i| { let (s, c) = sincos(core::f64::consts::TAU * i as f64 / 12.0); [c, s] }).collect();
        for (x, y) in [(halb, h), (-halb, h), (-halb, u), (halb, u)] {
            let l = sqrt(x * x + y * y).max(1e-6);
            wege.push([x / l, y / l]);
        }
        wege.sort_unstable_by(|a, b| physics::math::atan2(a[1], a[0]).total_cmp(&physics::math::atan2(b[1], b[0])));
        for i in 0..wege.len() {
            let (p, q) = (wege[i], wege[(i + 1) % wege.len()]);
            let rand = |v: [f64; 2]| { let k = (halb / v[0].abs().max(1e-3)).min(if v[1] > 0.0 { h } else { -u } / v[1].abs().max(1e-3)); (v[0] * k, v[1] * k) };
            let (a, c, f, g) = ((p[0] * r, p[1] * r), (q[0] * r, q[1] * r), rand(q), rand(p));
            b.viereck(st::BETON, I, [e(a.0, a.1, 0.0), e(c.0, c.1, 0.0), e(f.0, f.1, 0.0), e(g.0, g.1, 0.0)], aus, [a, c, f, g].map(|p| [p.0 / 6.0, p.1 / 6.0]));
            b.viereck(st::SCHWARZ, I, [e(0.0, 0.0, -0.18), e(a.0, a.1, -0.18), e(c.0, c.1, -0.18), e(0.0, 0.0, -0.18)], aus, [[0.0; 2]; 4]);
            let n = quer * -(a.0 + c.0) + Vec3::new(0.0, -(a.1 + c.1), 0.0);
            b.viereck(st::BETON, I, [e(a.0, a.1, 0.0), e(c.0, c.1, 0.0), e(c.0, c.1, -0.18), e(a.0, a.1, -0.18)], n.normalize_or_zero(), [[0.0; 2], [0.1, 0.0], [0.1, 0.1], [0.0, 0.1]]);
        }
        let k = [Station { p: e(-halb, 0.0, 0.0), links: aus * -1.0, s: 0.0 }, Station { p: e(halb, 0.0, 0.0), links: aus * -1.0, s: 2.0 * halb }];
        // (its top reaches back into the bank)
        zug(b, st::BETON, I, &k, &[(-0.08, h - 0.2), (-0.08, h), (min(1.0 + 1.4 * h, 3.4), h)], 6.0);
        // (short wings)
        for s in [-1.0, 1.0] {
            let p = [e(s * halb, u, 0.0), e(s * (halb + 0.5), u, 1.5)];
            let o = [e(s * halb, h, 0.0), e(s * (halb + 0.5), min(h, 0.35), 1.5)];
            haut(b, st::BETON, I, &p, &o, |_| quer * -s, 6.0);
            haut(b, st::BETON, I, &o, &o.map(|p| p + quer * (s * 0.25)), |_| Vec3::Y, 6.0);
        }
    }
}

/// a jetty of planks on posts, a boat beside it
fn steg(w: &Welt, b: &mut Bau, s: &(V2, V2, f32, f32), nr: i64) {
    let (o, hin, lang, y) = (s.0, s.1, s.2 as f64, s.3 as f64);
    let oben = max(y + 0.55, boden(w.l, o[0], o[1]) + 0.08);
    let l = links(hin);
    let st0 = |d: f64| Station { p: v3(plus(o, hin, d), oben), links: Vec3::new(l[0], 0.0, l[1]), s: d };
    let v = [st0(0.0), st0(lang)];
    zug(b, st::HOLZWAND, I, &v, &[(0.75, 0.0), (0.75, -0.09), (-0.75, -0.09), (-0.75, 0.0)], 4.0);
    for p in v.windows(2) {
        let e = [p[0].an(-0.75, 0.0), p[0].an(0.75, 0.0), p[1].an(0.75, 0.0), p[1].an(-0.75, 0.0)];
        b.viereck(st::BOHLEN, I, e, Vec3::Y, [[0.0, 0.0], [1.0, 0.0], [1.0, lang / 4.0], [0.0, lang / 4.0]]);
    }
    let n = (lang / 2.6) as usize + 1;
    for i in 0..=n {
        let q = st0(lang * i as f64 / n as f64);
        for z in [-0.66, 0.66] {
            let p = q.an(z, 0.0);
            saeule(b, st::HOLZ, I, Vec3::new(p.x, boden(w.l, p.x, p.z) - 0.5, p.z), oben + if i == n { 0.75 } else { -0.05 }, [0.09, 0.085], 6, 2.0);
        }
    }
    if wurf(nr, 1, 0x93) < 0.7 {
        let z = if wurf(nr, 2, 0x93) < 0.5 { 1.0 } else { -1.0 };
        let m = st0(lang * 0.7).an(z * 1.75, y - oben);
        boot(b, m, Vec3::new(hin[0], 0.0, hin[1]), wurf(nr, 3, 0x93));
    }
}

/// a rowing boat that lies on the water
fn boot(b: &mut Bau, m: Vec3, vor: Vec3, los: f64) {
    let q = Vec3::new(-vor.z, 0.0, vor.x);
    let stoff = [st::STAHL_GRUEN, st::STAHL_BLAU, st::HOLZ][(los * 3.0) as usize % 3];
    const N: usize = 8;
    // (its sections from stern to bow: half as wide above and below, its sheer)
    let s: Vec<(f64, f64, f64, f64)> = (0..=N).map(|i| { let t = i as f64 / N as f64; let k = 1.0 - (2.0 * t - 0.75).max(0.0).powi_(2) * 0.64; (-1.9 + 3.8 * t, 0.68 * k.max(0.02) * if t < 0.1 { 0.85 } else { 1.0 }, 0.42 * k.max(0.0), 0.36 + 0.16 * (2.0 * t - 0.8) * (2.0 * t - 0.8)) }).collect();
    let p = |x: f64, a: f64, h: f64| m + vor * x + q * a + Vec3::new(0.0, h, 0.0);
    for z in [-1.0, 1.0] {
        let o: Vec<Vec3> = s.iter().map(|s| p(s.0, z * s.1, s.3)).collect();
        let u: Vec<Vec3> = s.iter().map(|s| p(s.0, z * s.2, -0.16)).collect();
        haut(b, stoff, I, &u, &o, |_| q * z, 2.0);
        let i: Vec<Vec3> = s.iter().map(|s| p(s.0, z * (s.1 - 0.05).max(0.0), s.3)).collect();
        let iu: Vec<Vec3> = s.iter().map(|s| p(s.0, z * (s.2 - 0.03).max(0.0), -0.06)).collect();
        haut(b, st::HOLZ, I, &iu, &i, |_| q * -z, 2.0);
        haut(b, st::HOLZ, I, &i, &o, |_| Vec3::Y, 2.0);
    }
    let (l, r): (Vec<Vec3>, Vec<Vec3>) = (s.iter().map(|s| p(s.0, (s.2 - 0.03).max(0.0), -0.05)).collect(), s.iter().map(|s| p(s.0, -(s.2 - 0.03).max(0.0), -0.05)).collect());
    haut(b, st::HOLZ, I, &l, &r, |_| Vec3::Y, 2.0);
    b.viereck(stoff, I, [p(-1.9, -s[0].2, -0.16), p(-1.9, s[0].2, -0.16), p(-1.9, s[0].1, s[0].3), p(-1.9, -s[0].1, s[0].3)], vor * -1.0, [[0.0; 2], [0.5, 0.0], [0.5, 0.3], [0.0, 0.3]]);
    for x in [-0.9, 0.3] {
        quader(b, st::HOLZ, I, p(x, 0.0, 0.20), [q, Vec3::Y, vor], [0.6, 0.025, 0.13], 2.0);
    }
}

trait Hoch {
    fn powi_(self, n: u32) -> f64;
}

impl Hoch for f64 {
    fn powi_(self, n: u32) -> f64 {
        (0..n).fold(1.0, |s, _| s * self)
    }
}

/// a wall of concrete across a valley: its crest with a way and parapets, its back in ribs, an overflow with gates in its middle
fn mauer(w: &Welt, b: &mut Bau, q: &landstrich::wasser::Wall) {
    let l = w.l;
    let p: Vec<V2> = q.punkte.iter().map(|p| [p.0 as f64, p.1 as f64]).collect();
    let n = p.len();
    let y = q.krone[0] as f64 + 0.08;
    let r = { let d = [p[n - 1][0] - p[0][0], p[n - 1][1] - p[0][1]]; let e = sqrt(d[0] * d[0] + d[1] * d[1]).max(1e-6); [d[0] / e, d[1] / e] };
    let q0 = links(r);
    let m = p[n / 2];
    // (which side the water is on)
    let nass = |z: f64| { let o = plus(m, q0, 30.0 * z); l.wasser.see(o[0] as f32, o[1] as f32).map_or(1e9, |s| s.0) };
    let see = if nass(1.0) < nass(-1.0) { 1.0 } else { -1.0 };
    let (halb, steil) = (q.halb as f64 + 0.35, q.steil as f64);
    let lang = weit(p[0], p[n - 1]);
    let je = 4.0;
    let zahl = (lang / je) as usize + 1;
    let an = |i: usize| plus(p[0], r, lang * i as f64 / zahl as f64);
    let st0 = |i: usize| Station { p: v3(an(i), y), links: Vec3::new(q0[0], 0.0, q0[1]), s: lang * i as f64 / zahl as f64 };
    let v: Vec<Station> = (0..=zahl).map(st0).collect();
    // ---- its faces: down to the ground on both sides (a hand outside of the ground's own shape)
    for z in [see, -see] {
        let hang = 1.0 / steil;
        let n = Vec3::new(q0[0] * z, 0.0, q0[1] * z);
        let fuss: Vec<Vec3> = (0..=zahl).map(|i| {
            let o = an(i);
            let mut h = 1.0;
            while h < 90.0 {
                // (the ground has the wall's own slope in it: where it stands higher than that the valley begins)
                let g = plus(o, q0, z * (halb + h * hang));
                if boden(l, g[0], g[1]) > y - h + 0.5 {
                    break;
                }
                h += 1.0;
            }
            let h = h + 1.5;
            v3(plus(o, q0, z * (halb + h * hang + 0.7)), y - h)
        }).collect();
        let oben: Vec<Vec3> = (0..=zahl).map(|i| v3(plus(an(i), q0, z * halb), y)).collect();
        haut(b, st::BETON, I, &fuss, &oben, |_| (n + Vec3::new(0.0, 0.4, 0.0)).normalize_or_zero(), 6.0);
        if z != see {
            // (ribs)
            for i in (2..zahl - 1).step_by(4) {
                balken(b, st::BETON, I, fuss[i] + n * 0.6, oben[i] + n * 0.45 - Vec3::new(0.0, 1.2, 0.0), 1.1, 1.3, n, 6.0);
            }
        }
    }
    // ---- its crest
    zug(b, st::BETON, I, &v, &[(-halb, 0.0), (halb, 0.0)], 6.0);
    for e in v.windows(2) {
        b.viereck(st::ASPHALT, I, [e[0].an(-halb + 1.2, 0.03), e[0].an(halb - 1.2, 0.03), e[1].an(halb - 1.2, 0.03), e[1].an(-halb + 1.2, 0.03)], Vec3::Y, [[0.0, e[0].s / 10.0], [0.5, e[0].s / 10.0], [0.5, e[1].s / 10.0], [0.0, e[1].s / 10.0]]);
    }
    for z in [-1.0, 1.0] {
        let (i, a) = (z * (halb - 0.3), z * (halb + 0.12));
        let mut s = vec![(i, 0.0), (i, 1.0), (a, 1.0), (a, -0.5)];
        if z < 0.0 {
            s.reverse();
        }
        zug(b, st::BETON, I, &v, &s, 6.0);
    }
    // ---- the overflow: gates between piers, a house on them
    let mitte = zahl / 2;
    for i in 0..5usize {
        let o = st0((mitte + 2 * i).saturating_sub(4).min(zahl));
        let vor = Vec3::new(q0[0] * -see, 0.0, q0[1] * -see);
        quader(b, st::BETON, I, o.p + vor * (halb + 1.0) + Vec3::new(0.0, 0.6, 0.0), [vor, Vec3::Y, Vec3::new(r[0], 0.0, r[1])], [1.8, 2.6, 0.55], 6.0);
        if i < 4 {
            let c = st0((mitte + 2 * i + 1).saturating_sub(4).min(zahl));
            quader(b, st::STAHL_GRUEN, I, c.p + vor * (halb + 0.6) + Vec3::new(0.0, -0.9, 0.0), [Vec3::new(r[0], 0.0, r[1]), Vec3::Y, vor], [je - 0.55, 1.5, 0.12], 4.0);
        }
    }
    let o = st0(mitte + 7);
    let vor = Vec3::new(q0[0] * see, 0.0, q0[1] * see);
    let turm = o.p + vor * (halb + 2.6);
    quader(b, st::BETON, I, turm + Vec3::new(0.0, -8.0, 0.0), [Vec3::new(r[0], 0.0, r[1]), Vec3::Y, vor], [2.4, 11.5, 2.4], 6.0);
    quader(b, st::STAHL_GRAU, I, turm + Vec3::new(0.0, 3.65, 0.0), [Vec3::new(r[0], 0.0, r[1]), Vec3::Y, vor], [2.7, 0.18, 2.7], 4.0);
}

/// a lock: its chamber between two walls, gates at both ends, a house beside it
fn schleuse(w: &Welt, b: &mut Bau, q: &landstrich::wasser::Schleuse) {
    let hin = [q.hin.0 as f64, q.hin.1 as f64];
    let o = [q.x as f64, q.z as f64];
    let l = links(hin);
    let (oben, unten, halb) = (q.oben as f64, q.unten as f64, q.halb as f64);
    let kammer = 46.0;
    // (the chamber is narrower than the canal: heads close the rest)
    let k = min(halb * 0.62, 5.4);
    let krone = oben + 0.9;
    let st0 = |d: f64| Station { p: v3(plus(o, hin, d), krone), links: Vec3::new(l[0], 0.0, l[1]), s: d };
    let v = [st0(-9.0), st0(kammer * 0.5), st0(kammer + 8.0)];
    let tief = unten - 3.2 - krone;
    for z in [-1.0, 1.0] {
        let mut s = vec![(z * k, tief), (z * k, 0.0), (z * (k + 1.6), 0.0), (z * (k + 1.6), tief)];
        if z < 0.0 {
            s.reverse();
        }
        zug(b, st::BETON, I, &v, &s, 6.0);
        for (d, r) in [(-9.0, -1.0), (kammer + 8.0, 1.0)] {
            // (the heads: from the chamber's wall out to the bank)
            let p = st0(d);
            let e = [p.an(z * k, tief), p.an(z * (halb + 3.0), tief), p.an(z * (halb + 3.0), 0.0), p.an(z * k, 0.0)];
            b.viereck(st::BETON, I, e, Vec3::new(hin[0] * r, 0.0, hin[1] * r), [[0.0, 0.0], [1.0, 0.0], [1.0, 0.8], [0.0, 0.8]]);
            let c = st0(d - r * 2.2);
            b.viereck(st::BETON, I, [p.an(z * k, 0.0), p.an(z * (halb + 3.0), 0.0), c.an(z * (halb + 3.0), 0.0), c.an(z * k, 0.0)], Vec3::Y, [[0.0, 0.0], [1.0, 0.0], [1.0, 0.4], [0.0, 0.4]]);
        }
        // (a rail along the chamber, bollards)
        for i in 0..8 {
            let p = st0(kammer * (i as f64 + 0.5) / 8.0).an(z * (k + 0.45), 0.0);
            saeule(b, st::STAHL, I, p, p.y + 0.42, [0.14, 0.17], 7, 1.0);
        }
        for h in [0.55, 1.05] {
            stab(b, st::STAHL_GRAU, I, v[0].an(z * (k + 1.45), h), v[2].an(z * (k + 1.45), h), 0.03);
        }
        for i in 0..=16 {
            let p = st0(-9.0 + (kammer + 17.0) * i as f64 / 16.0);
            stab(b, st::STAHL_GRAU, I, p.an(z * (k + 1.45), 0.0), p.an(z * (k + 1.45), 1.05), 0.03);
        }
    }
    // ---- gates: two leaves each that lean against the higher water
    for d in [0.0, kammer] {
        for z in [-1.0, 1.0] {
            let (a, c) = (st0(d + 0.6).an(z * k, 0.0), st0(d - 0.28 * k).an(0.0, 0.0));
            let m = (a + c) * 0.5;
            let r = Vec3::new(c.x - a.x, 0.0, c.z - a.z);
            let e = r.length();
            let r = r * (1.0 / e);
            let n = Vec3::new(r.z, 0.0, -r.x);
            let h = 0.5 * (0.3 - tief);
            quader(b, st::STAHL_GRUEN, I, Vec3::new(m.x, krone + 0.3 - h, m.z), [r, Vec3::Y, n], [0.5 * e, h, 0.16], 4.0);
            balken(b, st::STAHL_GRAU, I, a + Vec3::new(0.0, 0.42, 0.0), c + Vec3::new(0.0, 0.42, 0.0), 0.7, 0.06, Vec3::Y, 2.0);
        }
    }
    // ---- the keeper's house
    let p = st0(kammer * 0.4).an(k + 6.5, 0.0);
    let g = boden(w.l, p.x, p.z);
    let (hx, lx) = (Vec3::new(hin[0], 0.0, hin[1]), Vec3::new(l[0], 0.0, l[1]));
    quader(b, st::STEIN, I, Vec3::new(p.x, g + 1.4, p.z), [hx, Vec3::Y, lx], [3.4, 1.9, 2.6], 4.0);
    quader(b, st::STAHL_GRAU, I, Vec3::new(p.x, g + 3.42, p.z), [hx, Vec3::Y, lx], [3.8, 0.14, 3.0], 4.0);
}

/// a stone: a ring at its foot, one at its shoulder, a top
pub fn brocken(b: &mut Bau, stoff: Stoff, o: Vec3, r: f64, los: i64) {
    let w = |k: i64| wurf(los, k, 0x94);
    let (n, dreh) = (6usize, core::f64::consts::TAU * w(0));
    let platt = 0.55 + 0.4 * w(1);
    let ring = |j: i64, r: f64, y: f64| -> Vec<Vec3> { (0..n).map(|i| { let (s, c) = sincos(dreh + core::f64::consts::TAU * (i as f64 + 0.35 * w(10 + j * 8 + i as i64)) / n as f64); let k = r * (0.72 + 0.45 * w(40 + j * 8 + i as i64)); o + Vec3::new(c * k * 1.15, y * (0.85 + 0.3 * w(70 + i as i64)), s * k) }).collect() };
    let (a, c) = (ring(0, r, -0.35 * r), ring(1, 0.80 * r, 0.42 * r * platt));
    let top = o + Vec3::new(0.2 * r * (w(2) - 0.5), 0.80 * r * platt, 0.2 * r * (w(3) - 0.5));
    for i in 0..n {
        let k = (i + 1) % n;
        let m = (a[i] + a[k] + c[i] + c[k]) * 0.25 - o;
        let nn = (Vec3::new(m.x, 0.0, m.z).normalize_or_zero() + Vec3::new(0.0, 0.45, 0.0)).normalize_or_zero();
        let u = i as f64 * 0.21 + w(4);
        b.viereck(stoff, I, [a[i], a[k], c[k], c[i]], nn, [[u, 0.0], [u + 0.2, 0.0], [u + 0.2, 0.2], [u, 0.2]]);
        let nn = (Vec3::new(m.x, 0.0, m.z).normalize_or_zero() * 0.45 + Vec3::Y).normalize_or_zero();
        b.viereck(stoff, I, [c[i], c[k], top, top], nn, [[u, 0.2], [u + 0.2, 0.2], [u + 0.1, 0.35], [u + 0.1, 0.35]]);
    }
}

pub fn fein(w: &Welt, b: &mut Bau, z: &Zelle) {
    let l = w.l;
    in_quadrat(w, z.ecke, super::feines::SEITE, true, &mut |s, n| {
        let e = weit(s.a, s.b);
        let r = [(s.b[0] - s.a[0]) / e.max(1e-6), (s.b[1] - s.a[1]) / e.max(1e-6)];
        let y = s.y as f64;
        if s.ort {
            return;
        }
        match s.art {
            Ufer::Schilf => {
                let zahl = (e / 0.62) as i64 + 1;
                for i in 0..zahl {
                    for k in 0..if s.schmal { 2 } else { 4 } {
                        let v = |j: i64| wurf(n * 64 + i, k * 8 + j, 0x95);
                        // (the outermost stand in the water)
                        let d = if s.schmal { -0.25 + 0.75 * k as f64 } else { -2.2 + 0.95 * k as f64 } + 0.7 * (v(0) - 0.5);
                        let p = plus(plus(s.a, r, e * (i as f64 + v(1)) / zahl as f64), s.land, d);
                        if rausch(p[0], p[1], 15.0, 0x96) < 0.36 {
                            continue;
                        }
                        let g = boden(l, p[0], p[1]);
                        if g > y + 0.8 || g < y - 1.3 || w.plan.nah(p[0], p[1]) < 1.5 {
                            continue;
                        }
                        let hoch = (1.35 + 0.95 * v(2)) * if s.schmal { 0.8 } else { 1.0 } + (y - g).max(0.0);
                        let (sn, cs) = sincos(core::f64::consts::PI * v(3));
                        for q in 0..2 {
                            let a = if q == 0 { Vec3::new(cs, 0.0, sn) } else { Vec3::new(-sn, 0.0, cs) };
                            let halb = 0.62 + 0.2 * v(4);
                            let o = v3(p, g - 0.06);
                            let neig = Vec3::new(0.16 * (v(5) - 0.5), 0.0, 0.16 * (v(6) - 0.5));
                            let u0 = if v(7) < 0.5 { 0.0 } else { 1.0 };
                            b.viereck(SCHILF, I, [o - a * halb, o + a * halb, o + a * halb + neig + Vec3::Y * hoch, o - a * halb + neig + Vec3::Y * hoch], (Vec3::Y * 0.9 + Vec3::new(a.z, 0.0, -a.x) * 0.3).normalize_or_zero(), [[u0, 1.0], [1.0 - u0, 1.0], [1.0 - u0, 0.0], [u0, 0.0]]);
                        }
                    }
                }
            }
            Ufer::Kies | Ufer::Fels => {
                let fels = s.art == Ufer::Fels;
                let zahl = (e / if fels { 1.1 } else { 0.9 }) as i64 + 1;
                for i in 0..zahl {
                    let v = |j: i64| wurf(n * 64 + i, j, 0x97);
                    let d = -1.2 + (s.breit as f64 + 1.0) * v(0) * v(0) * if s.schmal { 0.5 } else { 1.0 };
                    let p = plus(plus(s.a, r, e * v(1)), s.land, d);
                    let g = boden(l, p[0], p[1]);
                    if w.plan.nah(p[0], p[1]) < 1.0 {
                        continue;
                    }
                    let gross = if fels { 0.25 + 0.75 * v(2) * v(2) } else { 0.10 + 0.26 * v(2) * v(2) };
                    brocken(b, st::FELS, v3(p, g), gross, n * 64 + i);
                }
            }
            _ => {}
        }
    });
    // ---- stones in fast water
    let c = z.ecke;
    let mut gesehen: Vec<u32> = l.wasser.korb.kasten([c[0] as f32, c[1] as f32, (c[0] + super::feines::SEITE) as f32, (c[1] + super::feines::SEITE) as f32]);
    gesehen.dedup();
    for n in gesehen {
        let (f, a) = (&l.wasser.laeufe[n as usize], &l.wasser.laufarten[n as usize]);
        let m = [0.5 * (f.a.0 + f.b.0) as f64, 0.5 * (f.a.1 + f.b.1) as f64];
        if !z.hat(m[0], m[1]) || a.schaum < 0.10 && a.tempo < 1.3 || am_platz(m[0], m[1]) {
            continue;
        }
        let (p, q) = ([f.a.0 as f64, f.a.1 as f64], [f.b.0 as f64, f.b.1 as f64]);
        let e = weit(p, q);
        let r = [(q[0] - p[0]) / e.max(1e-6), (q[1] - p[1]) / e.max(1e-6)];
        let halb = 0.5 * (f.halb[0] + f.halb[1]) as f64;
        let zahl = (e * halb * 0.32 * (0.5 + 1.5 * a.schaum as f64)) as i64 + 1;
        for i in 0..zahl {
            let v = |j: i64| wurf(n as i64 * 32 + i, j, 0x98);
            let o = plus(plus(p, r, e * v(0)), links(r), halb * 1.8 * (v(1) - 0.5));
            let g = boden(l, o[0], o[1]);
            let gross = (0.16 + 0.5 * v(2) * v(2)) * min(1.0, 0.55 + 0.25 * halb);
            brocken(b, st::FELS, v3(o, max(g, f.y[0] as f64 - 0.8 * gross)), gross, n as i64 * 32 + i + 7);
        }
    }
}
