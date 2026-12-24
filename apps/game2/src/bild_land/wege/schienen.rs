// bild_land/wege/schienen -- the railway: its bed of ballast from afar as a strip; near by rails, sleepers, masts with their wires, signals; where
// roads cross it; the tracks of stations, works and barracks
//
//   grob   the strips, banks of ballast, level crossings
//   fein   what one sees near by

use alloc::vec::Vec;

use game2_core::munster::wurf;
use landstrich::netz::{Klasse, Uebergang};
use physics::math::{max, sqrt};
use physics::Vec3;

use super::bau::{balken, quader, saeule, stab};
use super::belag::{Leger, Reihe};
use super::linien::{plus, V2};
use super::stoffe as st;
use super::zeichen::{self, schild};
use crate::bild_land::feines::Zelle;
use crate::bild_land::{am_platz, boden, Bau, Wann, Welt};

const I: Wann = Wann::Immer;
/// half the gauge between the rails' middles
const SPUR: f64 = 0.753;
/// the bed's top, half as wide; how high it lies over the ground beside it
const BETT: f64 = 2.15;
/// two tracks beside each other: each so far from their middle (their beds touch)
pub const ZWEI: f64 = BETT;

/// a track: its points with their heights (NAN: on the ground), how far along each is
pub struct Gleis {
    pub p: Vec<V2>,
    pub y: Vec<f32>,
    pub s: Vec<f64>,
    /// of two tracks each lies so far beside the points (0: there is but one, they have come together before a station, at a line's end)
    pub zwei: Vec<f64>,
    /// a main line has wires over it
    pub strom: bool,
    /// on a bridge, in a tunnel: from .. to
    pub hoch: Vec<[f64; 2]>,
    pub tunnel: Vec<[f64; 2]>,
    /// where a bridge under it was blown up
    pub luecken: Vec<[f64; 2]>,
}

impl Gleis {
    fn neu(p: Vec<V2>, y: Vec<f32>, strom: bool) -> Gleis {
        let mut s = alloc::vec![0.0f64; p.len()];
        for i in 1..p.len() {
            s[i] = s[i - 1] + super::linien::weit(p[i], p[i - 1]);
        }
        Gleis { zwei: alloc::vec![0.0; p.len()], p, y, s, strom, hoch: Vec::new(), tunnel: Vec::new(), luecken: Vec::new() }
    }

    fn quer(&self, i: usize) -> V2 {
        let (a, b) = (self.p[i.saturating_sub(1)], self.p[(i + 1).min(self.p.len() - 1)]);
        let l = super::linien::weit(a, b).max(1e-6);
        [(b[1] - a[1]) / l, -(b[0] - a[0]) / l]
    }

    /// a place on piece i (from point i - 1 to i), a share along it, `ab` to its left
    fn ort(&self, i: usize, t: f64, ab: f64) -> V2 {
        let (a, b, u, v) = (self.p[i - 1], self.p[i], self.quer(i - 1), self.quer(i));
        let m = |a: f64, b: f64| a + (b - a) * t;
        [m(a[0], b[0]) + ab * m(u[0], v[0]), m(a[1], b[1]) + ab * m(u[1], v[1])]
    }

    /// how far beside the line its tracks lie on piece i
    fn neben(&self, i: usize, t: f64) -> f64 {
        self.zwei[i - 1] + (self.zwei[i] - self.zwei[i - 1]) * t
    }

    /// where there are two: from .. to on the line, at whose ends and beside whose stretches in `eng` they come together
    fn verdoppeln(&mut self, zusammen: [bool; 2], eng: &[[f64; 2]]) {
        const WEICHE: f64 = 55.0;
        // (points close enough for the curve of the switch)
        let ende = self.s[self.s.len() - 1];
        for i in 0..self.p.len() {
            let s = self.s[i];
            let mut d = f64::MAX;
            if zusammen[0] { d = d.min(s); }
            if zusammen[1] { d = d.min(ende - s); }
            for e in eng {
                d = d.min((e[0] - s).max(s - e[1]).max(0.0));
            }
            self.zwei[i] = ZWEI * game2_core::munster::stufe(0.0, WEICHE, d);
        }
    }

    fn y(&self, w: &Welt, i: usize, t: f64) -> f64 {
        let y = self.y[i - 1] as f64 + (self.y[i] - self.y[i - 1]) as f64 * t;
        if y.is_nan() { let p = self.ort(i, t, 0.0); boden(w.l, p[0], p[1]) + 0.24 } else { y }
    }

    fn in_(v: &[[f64; 2]], s: f64) -> bool {
        v.iter().any(|h| s > h[0] && s < h[1])
    }
}

/// all tracks: the region's lines first, in the order of Netz::strassen (`von`: which), then the places'
#[derive(Default)]
pub struct Schienen {
    pub gleise: Vec<Gleis>,
    /// by squares of feines.rs: (track, piece)
    pub korb: alloc::collections::BTreeMap<(i32, i32), Vec<(u32, u32)>>,
}

impl Schienen {
    /// a piece of a track (or of both that lie beside each other) as one sees it from above, for the land's map; none in a tunnel, over a bridge only
    /// from high up
    pub fn von_oben(&self, n: usize, q: usize, hoch: bool) -> Vec<[V2; 2]> {
        let g = &self.gleise[n];
        let m = 0.5 * (g.s[q - 1] + g.s[q]);
        if Gleis::in_(&g.tunnel, m) || Gleis::in_(&g.hoch, m) && !hoch {
            return Vec::new();
        }
        let beide: &[f64] = if g.zwei[q - 1].max(g.zwei[q]) > 0.05 { &[-1.0, 1.0] } else { &[0.0] };
        beide.iter().map(|z| [g.ort(q, 0.0, z * g.zwei[q - 1]), g.ort(q, 1.0, z * g.zwei[q])]).collect()
    }

    pub fn neu(l: &landstrich::Landstrich) -> Schienen {
        let mut v = Schienen::default();
        // (the places' own tracks: where they run beside a line that has two, those come together)
        let mut eigene: Vec<landstrich::typen::P> = Vec::new();
        for o in &l.orte {
            for g in o.bestand.gleise.iter().filter(|g| g.len() > 1) {
                eigene.extend(landstrich::siedlung::geo::gleichmaessig(g, 20.0).into_iter().map(|p| (o.x + p.0, o.z + p.1)));
            }
        }
        let mut korb: alloc::collections::BTreeMap<(i32, i32), Vec<u32>> = Default::default();
        let zelle = |p: (f32, f32)| (super::floor(p.0 as f64 / 50.0) as i32, super::floor(p.1 as f64 / 50.0) as i32);
        for (n, p) in eigene.iter().enumerate() {
            korb.entry(zelle(*p)).or_default().push(n as u32);
        }
        let am_gleis = |p: (f32, f32)| { let z = zelle(p); (-1..=1).any(|a| (-1..=1).any(|b| korb.get(&(z.0 + a, z.1 + b)).is_some_and(|v| v.iter().any(|&n| { let q = eigene[n as usize]; (q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1) < 30.0 * 30.0 })))) };
        let bahnen: Vec<_> = l.netz.strassen.iter().filter(|s| s.klasse == Klasse::Bahn).collect();
        for st in &bahnen {
            let mut g = Gleis::neu(st.punkte.iter().map(|p| [p.0 as f64, p.1 as f64]).collect(), st.y.clone(), true);
            for (was, out) in [(&st.bruecke, 0), (&st.tunnel, 1)] {
                let mut i = 1;
                while i < was.len() {
                    if !(was[i] && was[i - 1]) {
                        i += 1;
                        continue;
                    }
                    let a = i - 1;
                    while i < was.len() && was[i] {
                        i += 1;
                    }
                    let e = [g.s[a], g.s[i - 1]];
                    if out == 0 {
                        g.hoch.push(e);
                        // (the bridge that begins there)
                        let o = st.punkte[a];
                        if let Some(l) = l.netz.bruecken.iter().find(|b| b.klasse == Klasse::Bahn && b.linie[0].0 == o).and_then(|b| b.luecke) {
                            g.luecken.push([e[0] + l[0] as f64, e[0] + l[1] as f64]);
                        }
                    } else {
                        g.tunnel.push(e);
                    }
                }
            }
            if st.gleise > 1 {
                // (does another line with two go on at its end)
                let weiter = |p: landstrich::typen::P| bahnen.iter().any(|o| !core::ptr::eq(*o, *st) && o.gleise > 1 && [o.punkte[0], o.punkte[o.punkte.len() - 1]].iter().any(|q| (q.0 - p.0).abs() + (q.1 - p.1).abs() < 0.5));
                let n = st.punkte.len();
                let mut eng: Vec<[f64; 2]> = Vec::new();
                for i in (0..n).filter(|&i| am_gleis(st.punkte[i])) {
                    match eng.last_mut() {
                        Some(e) if g.s[i] - e[1] < 160.0 => e[1] = g.s[i],
                        _ => eng.push([g.s[i], g.s[i]]),
                    }
                }
                g.verdoppeln([!weiter(st.punkte[0]), !weiter(st.punkte[n - 1])], &eng);
            }
            v.gleise.push(g);
        }
        for o in &l.orte {
            for g in o.bestand.gleise.iter().filter(|g| g.len() > 1) {
                // (finer than it is planned: it follows the ground)
                let mut p: Vec<V2> = Vec::new();
                for t in g.windows(2) {
                    let (a, b) = ([o.x as f64 + t[0].0 as f64, o.z as f64 + t[0].1 as f64], [o.x as f64 + t[1].0 as f64, o.z as f64 + t[1].1 as f64]);
                    let n = (super::linien::weit(a, b) / 8.0) as usize + 1;
                    p.extend((0..n).map(|i| plus(a, [b[0] - a[0], b[1] - a[1]], i as f64 / n as f64)));
                }
                let e = g[g.len() - 1];
                p.push([o.x as f64 + e.0 as f64, o.z as f64 + e.1 as f64]);
                // (where it leaves the line it is as high as that, on for some way)
                let roh: Vec<f64> = p.iter().map(|q| {
                    let mut best = (9.0f32, f32::NAN);
                    for &n in l.netz.korb.an(q[0] as f32, q[1] as f32) {
                        let t = &l.netz.stuecke[n as usize];
                        if t.klasse == Klasse::Bahn && !t.tunnel {
                            let k = landstrich::lot(q[0] as f32, q[1] as f32, t.a.0, t.a.1, t.b.0, t.b.1);
                            let d = landstrich::math::sqrt(k[0]);
                            if d < best.0 {
                                best = (d, t.y[0] + (t.y[1] - t.y[0]) * k[1]);
                            }
                        }
                    }
                    if best.1.is_nan() { l.hoehe(q[0] as f32, q[1] as f32) as f64 + 0.24 } else { best.1 as f64 }
                }).collect();
                // (even: no bump of the ground is a track's)
                let n = p.len();
                let y: Vec<f32> = (0..n).map(|i| { let r = 5.min(i).min(n - 1 - i); let v = &roh[i - r..=i + r]; (v.iter().sum::<f64>() / v.len() as f64).max(roh[i] - 0.12) as f32 }).collect();
                v.gleise.push(Gleis::neu(p, y, false));
            }
        }
        for (n, g) in v.gleise.iter().enumerate() {
            for i in 1..g.p.len() {
                let m = [0.5 * (g.p[i][0] + g.p[i - 1][0]), 0.5 * (g.p[i][1] + g.p[i - 1][1])];
                v.korb.entry(crate::bild_land::feines::zelle(m[0], m[1])).or_default().push((n as u32, i as u32));
            }
        }
        v
    }
}

/// the strip of a square's tracks, near by and from afar
pub fn grob(w: &Welt, b: &mut Bau, i: i32, k: i32) {
    for c in (0..4).flat_map(|z| (0..4).map(move |x| (4 * i + x, 4 * k + z))) {
        for &(n, q) in w.schienen.korb.get(&c).map_or(&[][..], |v| &v[..]) {
            let g = &w.schienen.gleise[n as usize];
            let q = q as usize;
            let (a, e) = (g.s[q - 1], g.s[q]);
            let m = 0.5 * (a + e);
            if am_platz(g.p[q][0], g.p[q][1]) || Gleis::in_(&g.hoch, m) || Gleis::in_(&g.tunnel, m) || e - a < 1e-3 {
                continue;
            }
            let le = Leger { w };
            let r: Vec<Reihe> = [0.0, 1.0].iter().map(|t| {
                let y = g.y(w, q, *t);
                let s = (a + (e - a) * t) / 4.8;
                // (the bed's top with the track in its picture, its flanks down to the ground)
                let c = g.neben(q, *t);
                [(-c - BETT - 1.0, -0.42), (-c - BETT, 0.0), (0.0, 0.0), (c + BETT, 0.0), (c + BETT + 1.0, -0.42)].iter().map(|x| { let p = g.ort(q, *t, x.0); (p, le.hoehe(p, (y + x.1) as f32, 0.0), [0.5 + x.0 / 5.2, s]) }).collect()
            }).collect();
            // (its right half and its left: each about its own track, one picture where there is but one)
            for (f, z) in [(1usize, -1.0), (2, 1.0)] {
                le.gitter(b, st::GLEIS, &r.iter().zip([0.0, 1.0]).map(|(r, t)| r[f..f + 2].iter().map(|x| (x.0, x.1, [x.2[0] - z * g.neben(q, t) / 5.2, x.2[1]])).collect()).collect::<Vec<_>>());
            }
            for f in [0usize, 3] {
                le.gitter(b, st::SCHOTTER, &r.iter().enumerate().map(|(j, r)| r[f..f + 2].iter().enumerate().map(|(h, x)| (x.0, x.1, [h as f64 * 0.36, (a + (e - a) * j as f64) / 3.0])).collect()).collect::<Vec<_>>());
            }
        }
    }
    for &n in &w.an(i, k).uebergaenge {
        uebergang(w, b, &w.l.netz.uebergaenge[n as usize]);
    }
}

/// where a road crosses: planks between and beside the rails, the road's surface over the bed
fn uebergang(w: &Welt, b: &mut Bau, u: &Uebergang) {
    let o = [u.ort.0 as f64, u.ort.1 as f64];
    let hin = [u.hin.0 as f64, u.hin.1 as f64];
    let gleis = gleisrichtung(w, o).unwrap_or([-hin[1], hin[0]]);
    // (along the rails as far as the road is wide: more where it crosses at a slant)
    let sinus = (hin[0] * gleis[1] - hin[1] * gleis[0]).abs().max(0.35);
    let halb = u.halb as f64 / sinus + 0.5;
    let links = [gleis[1], -gleis[0]];
    let c = w.schienen.neben_an(o);
    let g = Leger { w };
    let platte = |b: &mut Bau, stoff, x0: f64, x1: f64, hub: f64, je: f64| {
        let r: Vec<Reihe> = [-halb, halb].iter().map(|s| [x0, x1].iter().map(|x| { let p = plus(plus(o, gleis, *s), links, *x); (p, g.hoehe(p, u.y, hub), [*x / je, *s / je]) }).collect()).collect();
        g.gitter(b, stoff, &r);
    };
    platte(b, st::ASPHALT, c + SPUR + 0.12, c + BETT + 1.2, 0.055, 10.0);
    platte(b, st::ASPHALT, -c - BETT - 1.2, -c - SPUR - 0.12, 0.055, 10.0);
    if c > SPUR + 0.2 {
        platte(b, st::ASPHALT, -c + SPUR + 0.12, c - SPUR - 0.12, 0.055, 10.0);
    }
    for m in if c > 0.05 { &[-1.0, 1.0][..] } else { &[0.0][..] } {
        platte(b, st::SCHWELLE, m * c - SPUR + 0.09, m * c + SPUR - 0.09, 0.060, 1.2);
    }
}

impl Schienen {
    /// how far beside the line its two tracks lie there (0: it has one)
    fn neben_an(&self, p: V2) -> f64 {
        let z = crate::bild_land::feines::zelle(p[0], p[1]);
        let mut best = (400.0, 0.0);
        for c in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (z.0 + a, z.1 + b))) {
            for &(n, q) in self.korb.get(&c).map_or(&[][..], |v| &v[..]) {
                let (g, q) = (&self.gleise[n as usize], q as usize);
                let (d, t) = super::linien::lot(p, g.p[q - 1], g.p[q]);
                if d < best.0 && g.strom {
                    best = (d, g.neben(q, t));
                }
            }
        }
        best.1
    }
}

fn gleisrichtung(w: &Welt, o: V2) -> Option<V2> {
    let mut best: Option<(f32, V2)> = None;
    for &n in w.l.netz.korb.an(o[0] as f32, o[1] as f32) {
        let t = &w.l.netz.stuecke[n as usize];
        if t.klasse == Klasse::Bahn {
            let d = landstrich::lot(o[0] as f32, o[1] as f32, t.a.0, t.a.1, t.b.0, t.b.1)[0];
            if best.is_none_or(|b| d < b.0) {
                let v = [(t.b.0 - t.a.0) as f64, (t.b.1 - t.a.1) as f64];
                let l = sqrt(v[0] * v[0] + v[1] * v[1]).max(1e-6);
                best = Some((d, [v[0] / l, v[1] / l]));
            }
        }
    }
    best.filter(|b| b.0 < 25.0).map(|b| b.1)
}

/// rails and sleepers, masts and wires, signals, the barriers of level crossings
pub fn fein(w: &Welt, b: &mut Bau, z: &Zelle) {
    for &(n, q) in w.schienen.korb.get(&z.nr).map_or(&[][..], |v| &v[..]) {
        let g = &w.schienen.gleise[n as usize];
        let q = q as usize;
        let (a, e) = (g.s[q - 1], g.s[q]);
        let m = 0.5 * (a + e);
        if am_platz(g.p[q][0], g.p[q][1]) || e - a < 1e-3 {
            continue;
        }
        let y = |t: f64| g.y(w, q, t);
        let r = { let (p, c) = (g.p[q - 1], g.p[q]); let l = super::linien::weit(p, c).max(1e-6); Vec3::new((c[0] - p[0]) / l, 0.0, (c[1] - p[1]) / l) };
        let beide: &[f64] = if g.zwei[q - 1].max(g.zwei[q]) > 0.05 { &[-1.0, 1.0] } else { &[0.0] };
        for &gl in beide {
            let an = |t: f64, ab: f64, h: f64| { let p = g.ort(q, t, ab + gl * g.neben(q, t)); Vec3::new(p[0], y(t) + h, p[1]) };
            // ---- the rails: head, web, foot; none over a gap, there they hang down into it
            let teil = |s: f64| (s - a) / (e - a);
            let mut stuecke = alloc::vec![[a, e]];
            for l in g.luecken.iter().filter(|l| l[0] < e && l[1] > a) {
                stuecke = stuecke.into_iter().flat_map(|t| [[t[0], t[1].min(l[0])], [t[0].max(l[1]), t[1]]]).filter(|t| t[1] - t[0] > 0.05).collect();
            }
            for t in &stuecke {
                for r in [-SPUR, SPUR] {
                    for (h, breit, hoch) in [(0.125, 0.07, 0.05), (0.065, 0.026, 0.09), (0.018, 0.14, 0.03)] {
                        balken(b, st::SCHIENE, I, an(teil(t[0]), r, h), an(teil(t[1]), r, h), breit, hoch, Vec3::Y, 2.0);
                    }
                }
            }
            for l in &g.luecken {
                for (s, z) in [(l[0], 1.0), (l[1], -1.0)] {
                    if s < a || s >= e {
                        continue;
                    }
                            for (k, ab) in [-SPUR, SPUR].into_iter().enumerate() {
                        let w = |j: i64| wurf(s as i64, 7 * k as i64 + j, 0x75);
                        let mut p = an(teil(s), ab, 0.08);
                        let mut d = r * z;
                        let quer = Vec3::new(r.z, 0.0, -r.x) * (0.25 * (w(0) - 0.5));
                        for _ in 0..6 {
                            let o = p + d * (0.45 + 0.35 * w(1));
                            balken(b, st::SCHIENE, I, p, o, 0.09, 0.15, Vec3::Y, 2.0);
                            p = o;
                            d = (d + Vec3::new(0.0, -0.10 - 0.16 * w(2), 0.0) + quer).normalize_or_zero();
                        }
                    }
                }
            }
            // ---- the sleepers: concrete, tapered at their middle; on sidings some are of wood
            let r = { let (p, c) = (g.p[q - 1], g.p[q]); let l = super::linien::weit(p, c).max(1e-6); Vec3::new((c[0] - p[0]) / l, 0.0, (c[1] - p[1]) / l) };
            let l = Vec3::new(r.z, 0.0, -r.x);
            let holz = !g.strom && wurf(n as i64, 1, 0x71) < 0.6;
            let mut s = ((a / 0.6) as i64 + 1) as f64 * 0.6;
            while s < e {
                if !Gleis::in_(&g.luecken, s) {
                    quader(b, if holz { st::HOLZ } else { st::SCHWELLE }, I, an(teil(s), 0.0, -0.045), [r, Vec3::Y, l], [0.125, 0.055, 1.28], if holz { 2.0 } else { 1.3 });
                }
                s += 0.6;
            }
            if !g.strom {
                break;
            }
            // ---- masts every 60 m, their arms and wires
            let je = 60.0;
            let mut s = ((a / je) as i64) as f64 * je;
            let seite = |i: i64| if wurf(n as i64, i / 9, 0x72) < 0.5 { 1.0 } else { -1.0 };
            while s < e {
                if s >= a && !Gleis::in_(&g.tunnel, s) && !am_uebergang(w, g.ort(q, (s - a) / (e - a), 0.0)) {
                    mast(w, b, g, q, (s - a) / (e - a), r, l, if gl == 0.0 { seite((s / je) as i64) } else { gl }, gl);
                }
                s += je;
            }
            // (the wires from piece to piece: they sag between the masts)
            if !Gleis::in_(&g.tunnel, m) {
                let hang = |s: f64| { let t = s / je - (s / je) as i64 as f64; 4.0 * t * (1.0 - t) };
                let zick = |s: f64| { let t = s / je - (s / je) as i64 as f64; let i = (s / je) as i64; let v = |i: i64| if i % 2 == 0 { 0.3 } else { -0.3 }; v(i) + (v(i + 1) - v(i)) * t };
                stab(b, st::DRAHT, I, an(0.0, zick(a), 5.55), an(1.0, zick(e), 5.55), 0.012);
                stab(b, st::DRAHT, I, an(0.0, 0.0, 6.95 - 1.05 * hang(a)), an(1.0, 0.0, 6.95 - 1.05 * hang(e)), 0.012);
                let t = 0.5;
                stab(b, st::DRAHT, I, an(t, zick(m), 5.55), an(t, 0.0, 6.95 - 1.05 * hang(m)), 0.007);
            }
        }
        if !g.strom {
            continue;
        }
        // ---- a signal every 1.4 km, for both ways
        for (je, v) in [(1400.0, 1.0), (1400.0, -1.0)] {
            let s = ((m / je) as i64) as f64 * je + if v > 0.0 { 310.0 } else { 520.0 };
            if s >= a && s < e && !Gleis::in_(&g.tunnel, s) && !Gleis::in_(&g.hoch, s) {
                signal(w, b, g.ort(q, (s - a) / (e - a), -v * (3.1 + g.neben(q, (s - a) / (e - a)))), r * -v, wurf(n as i64, s as i64, 0x73) < 0.4);
            }
        }
    }
    let k = z.kachel();
    for &n in &w.an(k.0, k.1).uebergaenge {
        let u = &w.l.netz.uebergaenge[n as usize];
        if z.hat(u.ort.0 as f64, u.ort.1 as f64) {
            schranken(w, b, u);
        }
    }
}

fn am_uebergang(w: &Welt, p: V2) -> bool {
    let nr = (((p[0] - crate::bild_land::X0) / 1000.0) as i32, ((p[1] - crate::bild_land::Z0) / 1000.0) as i32);
    nr.0 >= 0 && nr.1 >= 0 && nr.0 < w.nx && nr.1 < w.nz && w.an(nr.0, nr.1).uebergaenge.iter().any(|&n| { let o = w.l.netz.uebergaenge[n as usize].ort; (o.0 as f64 - p[0]).abs() < 8.0 && (o.1 as f64 - p[1]).abs() < 8.0 })
}

/// a mast of steel lattice beside the track, its arm holds the wires (z: on which side; gl: which of two tracks)
#[allow(clippy::too_many_arguments)]
fn mast(w: &Welt, b: &mut Bau, g: &Gleis, q: usize, t: f64, r: Vec3, l: Vec3, z: f64, gl: f64) {
    let y = g.y(w, q, t);
    let auf = Gleis::in_(&g.hoch, g.s[q - 1] + (g.s[q] - g.s[q - 1]) * t);
    let ab = z * if auf { 2.75 } else { 3.3 };
    let p = g.ort(q, t, ab + gl * g.neben(q, t));
    let o = Vec3::new(p[0], if auf { y - 0.1 } else { boden(w.l, p[0], p[1]).min(y) - 0.4 }, p[1]);
    let oben = y + 7.9;
    // (two channels, bars between them)
    let c = |k: f64, h: f64| o + r * (0.16 * k * (1.0 - 0.35 * h)) + Vec3::new(0.0, (oben - o.y) * h, 0.0);
    for k in [-1.0, 1.0] {
        balken(b, st::STAHL_GRUEN, I, c(k, 0.0), c(k, 1.0), 0.07, 0.12, l, 1.0);
    }
    for i in 0..9 {
        let (u, v) = (i as f64 / 9.0, (i as f64 + 1.0) / 9.0);
        let k = if i % 2 == 0 { 1.0 } else { -1.0 };
        balken(b, st::STAHL_GRUEN, I, c(-k, u), c(k, v), 0.03, 0.03, l, 1.0);
    }
    if !auf {
        saeule(b, st::BETON, I, o, o.y + 0.75, [0.38, 0.36], 6, 6.0);
    }
    // (the arm: a tube slanting up to the carrying wire, one level, insulators)
    let m = Vec3::new(p[0], 0.0, p[1]);
    let zu = l * -z;
    let am = |d: f64, h: f64| m + zu * d + Vec3::new(0.0, y + h, 0.0);
    let weit = ab.abs();
    stab(b, st::STAHL_GRAU, I, am(0.12, 5.9), am(weit, 6.95), 0.03);
    stab(b, st::STAHL_GRAU, I, am(0.12, 7.1), am(weit, 6.95), 0.022);
    stab(b, st::STAHL_GRAU, I, am(0.55 * weit, 6.45), am(weit + 0.4, 5.75), 0.02);
    for h in [5.95, 7.1] {
        stab(b, st::KERAMIK, I, am(0.16, h), am(0.46, h + if h < 6.5 { 0.10 } else { -0.02 }), 0.055);
    }
}

/// a light signal: a post, its board with lamps
fn signal(w: &Welt, b: &mut Bau, p: V2, nach: Vec3, frei: bool) {
    let o = Vec3::new(p[0], boden(w.l, p[0], p[1]), p[1]);
    saeule(b, st::STAHL_GRAU, I, o - Vec3::new(0.0, 0.3, 0.0), o.y + 5.2, [0.09, 0.07], 6, 1.0);
    let r = Vec3::new(nach.z, 0.0, -nach.x);
    let m = o + Vec3::new(0.0, 4.6, 0.0) + nach * 0.12;
    quader(b, st::SCHWARZ, I, m, [r, Vec3::Y, nach], [0.32, 0.55, 0.06], 1.0);
    for (x, y, an, farbe) in [(-0.12, 0.28, frei, st::LAMPE_GRUEN), (0.12, 0.28, !frei, st::LAMPE_ROT)] {
        quader(b, if an { farbe } else { st::SCHWARZ }, I, m + r * x + Vec3::new(0.0, y, 0.0) + nach * 0.07, [r, Vec3::Y, nach], [0.075, 0.075, 0.03], 1.0);
    }
    // (white, red, white on its post)
    for (i, stoff) in [(0, st::WEISS), (1, st::ROTWEISS), (2, st::WEISS)] {
        quader(b, stoff, I, o + Vec3::new(0.0, 2.3 + 0.42 * i as f64, 0.0) + nach * 0.09, [r, Vec3::Y, nach], [0.09, 0.2, 0.012], 1.0);
    }
}

/// barriers, crosses, lamps where a road crosses; a sign some way before it
fn schranken(w: &Welt, b: &mut Bau, u: &Uebergang) {
    let o = [u.ort.0 as f64, u.ort.1 as f64];
    let hin = [u.hin.0 as f64, u.hin.1 as f64];
    let gleis = gleisrichtung(w, o).unwrap_or([-hin[1], hin[0]]);
    let sinus = (hin[0] * gleis[1] - hin[1] * gleis[0]).abs().max(0.35);
    let links = [hin[1], -hin[0]];
    let halb = u.halb as f64;
    let klein = halb < 2.4;
    // (closed on most: a train may come; the lane's own tracks have none)
    let offen = wurf(u.ort.0 as i64, u.ort.1 as i64, 0x74) < 0.75;
    for v in [-1.0, 1.0] {
        // (as he comes: his right)
        let d = (4.2 + w.schienen.neben_an(o) + 0.8 * halb * (1.0 - sinus)) / sinus;
        let p = plus(plus(o, hin, v * d), links, v * (halb + 0.9));
        let ort = Vec3::new(p[0], max(boden(w.l, p[0], p[1]), u.y as f64 - 0.5), p[1]);
        let nach = Vec3::new(hin[0] * v, 0.0, hin[1] * v);
        let zur_mitte = Vec3::new(-links[0] * v, 0.0, -links[1] * v);
        // ---- the cross: two boards, white with red ends, on a post; lamps under it
        saeule(b, st::STAHL_GRAU, I, ort - Vec3::new(0.0, 0.3, 0.0), ort.y + 2.7, [0.045, 0.045], 5, 1.0);
        for k in [-1.0, 1.0] {
            let d = (zur_mitte * k + Vec3::new(0.0, 0.62, 0.0)).normalize_or_zero();
            let m = ort + Vec3::new(0.0, 2.45, 0.0) + nach * (0.06 + 0.012 * k);
            let n = d.cross(nach);
            quader(b, st::WEISS, I, m, [d, n, nach], [0.42, 0.085, 0.008], 1.0);
            for e in [-1.0, 1.0] {
                quader(b, st::ROT, I, m + d * (0.52 * e), [d, n, nach], [0.12, 0.085, 0.009], 1.0);
            }
        }
        if klein {
            continue;
        }
        quader(b, st::SCHWARZ, I, ort + Vec3::new(0.0, 1.75, 0.0) + nach * 0.09, [zur_mitte, Vec3::Y, nach], [0.17, 0.30, 0.05], 1.0);
        quader(b, if offen { st::SCHWARZ } else { st::LAMPE_ROT }, I, ort + Vec3::new(0.0, 1.88, 0.0) + nach * 0.15, [zur_mitte, Vec3::Y, nach], [0.09, 0.09, 0.02], 1.0);
        // ---- the barrier: its drive, the boom over his half of the road
        let a = ort + nach * -0.9;
        quader(b, st::STAHL_GRAU, I, a + Vec3::new(0.0, 0.55, 0.0), [zur_mitte, Vec3::Y, nach], [0.22, 0.6, 0.28], 1.0);
        let wurzel = a + Vec3::new(0.0, 1.0, 0.0) + nach * 0.34;
        let lang = halb + 0.75;
        let (s, c) = physics::math::sincos(if offen { 1.46 } else { 0.02 });
        let dir = zur_mitte * c + Vec3::new(0.0, s, 0.0);
        let q = (Vec3::Y * c - zur_mitte * s).normalize_or_zero();
        // (its red and white by lengths)
        let n = (lang / 0.625) as usize + 1;
        for i in 0..n {
            let (x0, x1) = (lang * i as f64 / n as f64, lang * (i as f64 + 1.0) / n as f64);
            quader(b, if i % 2 == 0 { st::ROT } else { st::WEISS }, I, wurzel + dir * (0.5 * (x0 + x1)), [dir, q, nach], [0.5 * (x1 - x0), 0.06, 0.035], 1.0);
        }
        balken(b, st::STAHL_GRAU, I, wurzel, wurzel - dir * 0.9, 0.12, 0.22, q, 1.0);
        // ---- 90 m before it: the triangle with the gate
        let p = plus(plus(o, hin, v * 90.0), links, v * (halb + 1.2));
        if w.plan.nah(p[0], p[1]) < 3.0 {
            schild(b, Vec3::new(p[0], boden(w.l, p[0], p[1]), p[1]), nach, 2.0, zeichen::BAHN, 0.42);
        }
    }
}
