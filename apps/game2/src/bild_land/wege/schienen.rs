// bild_land/wege/schienen -- the railway: its bed of ballast from afar as a strip; near by rails, sleepers, masts with their wires, signals; where
// roads cross it; the tracks of stations, works and barracks
//
//   grob   the strips, banks of ballast, level crossings
//   fein   what one sees near by

use alloc::vec::Vec;

use game2_core::munster::wurf;
use landstrich::netz::Klasse;

use physics::Vec3;

use super::bau::{balken, quader, saeule, stab};
use super::belag::{Leger, Reihe};
use super::linien::{plus, V2};
use super::stoffe as st;
use crate::bild_land::feines::Zelle;
use crate::bild_land::{am_platz, boden, Bau, Wann, Welt};

const I: Wann = Wann::Immer;
/// half the gauge between the rails' middles
const SPUR: f64 = 0.753;
/// the bed's top, half as wide; how high it lies over the ground beside it
const BETT: f64 = 2.15;
/// the rails' heads over what a track is said to lie at; a yard's paving over the ground
const RILLENTIEF: f64 = 0.145;
const HOF: f64 = 0.03;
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
    /// at each point: its rails lie flush in a paving, in grooves (a street, a works' yard)
    pub rille: Vec<bool>,
}

impl Gleis {
    fn neu(p: Vec<V2>, y: Vec<f32>, strom: bool) -> Gleis {
        let mut s = alloc::vec![0.0f64; p.len()];
        for i in 1..p.len() {
            s[i] = s[i - 1] + super::linien::weit(p[i], p[i - 1]);
        }
        Gleis { zwei: alloc::vec![0.0; p.len()], rille: alloc::vec![false; p.len()], p, y, s, strom, hoch: Vec::new(), tunnel: Vec::new(), luecken: Vec::new() }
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
    /// where streets cross the places' own tracks: a cross for whoever comes, where, which way it looks
    pub kreuze: Vec<(Vec3, Vec3)>,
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
        let mut v_kreuze: Vec<(Vec3, Vec3)> = Vec::new();
        for o in &l.orte {
            for g in o.bestand.gleise.iter().filter(|g| g.len() > 1) {
                // (finer than it is planned: it follows the ground)
                let mut p: Vec<V2> = Vec::new();
                for t in g.windows(2) {
                    let (a, b) = ([o.x as f64 + t[0].0 as f64, o.z as f64 + t[0].1 as f64], [o.x as f64 + t[1].0 as f64, o.z as f64 + t[1].1 as f64]);
                    let n = (super::linien::weit(a, b) / 4.0) as usize + 1;
                    p.extend((0..n).map(|i| plus(a, [b[0] - a[0], b[1] - a[1]], i as f64 / n as f64)));
                }
                let e = g[g.len() - 1];
                p.push([o.x as f64 + e.0 as f64, o.z as f64 + e.1 as f64]);
                // (where it leaves the line it is as high as that, on for some way; in a street, in a paved yard its rails lie in grooves, flush)
                let roh: Vec<(f64, bool)> = p.iter().map(|q| {
                    let (x, z) = (q[0] as f32, q[1] as f32);
                    let mut best = (9.0f32, f32::NAN);
                    for &n in l.netz.korb.an(x, z) {
                        let t = &l.netz.stuecke[n as usize];
                        if t.klasse == Klasse::Bahn && !t.tunnel {
                            let k = landstrich::lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1);
                            let d = landstrich::math::sqrt(k[0]);
                            if d < best.0 {
                                best = (d, t.y[0] + (t.y[1] - t.y[0]) * k[1]);
                            }
                        }
                    }
                    if let Some(s) = l.wege.an(x, z).filter(|s| s.was <= landstrich::wege::Streifen::Gehweg) {
                        let y = if s.y.is_nan() { l.hoehe(x, z) + landstrich::wege::HUB } else { s.y };
                        return (y as f64 - RILLENTIEF, true);
                    }
                    if !best.1.is_nan() {
                        return (best.1 as f64, false);
                    }
                    let q = (x - o.x, z - o.z);
                    let flach = o.bestand.flaechen.iter().rev().find(|f| landstrich::siedlung::geo::drin(&f.ecken, q)).is_some_and(|f| f.art.rille());
                    (l.hoehe(x, z) as f64 + if flach { HOF - RILLENTIEF } else { 0.24 }, flach)
                }).collect();
                // (even: no bump of the ground is a track's)
                let n = p.len();
                let y: Vec<f32> = (0..n).map(|i| {
                    if roh[i].1 {
                        return roh[i].0 as f32;
                    }
                    let r = 5.min(i).min(n - 1 - i);
                    let v = &roh[i - r..=i + r];
                    (v.iter().map(|q| q.0).sum::<f64>() / v.len() as f64).max(roh[i].0 - 0.12) as f32
                }).collect();
                // (over a brook it lies on its bridge's deck, before and behind it it comes to that height)
                let mut y = y;
                let mut hoch: Vec<[f64; 2]> = Vec::new();
                let weg: Vec<f64> = p.iter().scan((0.0f64, p[0]), |z, q| { z.0 += super::linien::weit(z.1, *q); z.1 = *q; Some(z.0) }).collect();
                for b in l.netz.bruecken.iter().filter(|b| b.klasse == Klasse::Bahn && b.halb == landstrich::bruecken::HOFGLEISBRUECKE && (b.linie[0].0.0 - o.x).abs() < o.radius * 1.2 && (b.linie[0].0.1 - o.z).abs() < o.radius * 1.2) {
                    let auf = |q: (f32, f32)| (0..n).min_by(|&i, &j| super::linien::weit(p[i], [q.0 as f64, q.1 as f64]).total_cmp(&super::linien::weit(p[j], [q.0 as f64, q.1 as f64]))).filter(|&i| super::linien::weit(p[i], [q.0 as f64, q.1 as f64]) < 2.6);
                    let e = b.linie[b.linie.len() - 1];
                    let m = b.linie[b.linie.len() / 2].0;
                    let (Some(i), Some(j), Some(_)) = (auf(b.linie[0].0), auf(e.0), auf(m)) else { continue };
                    if j <= i {
                        continue;
                    }
                    let (sa, se) = (weg[i], weg[j]);
                    hoch.push([sa, se]);
                    let (da, de) = (b.linie[0].1 - y[i], e.1 - y[j]);
                    for k in (0..n).filter(|&k| !roh[k].1) {
                        let s = weg[k];
                        if s < sa { y[k] += da * (1.0 - (sa - s) / 30.0).max(0.0) as f32 } else if s > se { y[k] += de * (1.0 - (s - se) / 30.0).max(0.0) as f32 } else { y[k] = b.an((s - sa) as f32).1 }
                    }
                }
                // ---- crosses where a street goes over it: before the first and behind the last of several beside each other
                let mut i = 1;
                while i < n {
                    let strasse = |i: usize| l.wege.an(p[i][0] as f32, p[i][1] as f32).filter(|s| s.was <= landstrich::wege::Streifen::Parken && s.kante != u32::MAX).map(|s| s.kante);
                    let Some(k) = strasse(i) else { i += 1; continue };
                    let von = i;
                    while i < n && strasse(i) == Some(k) {
                        i += 1;
                    }
                    let k = &l.wege.kanten[k as usize];
                    if k.strasse() && k.gasse.is_some_and(|g| g != landstrich::typen::Gassenart::Zufahrt) {
                        let m = p[(von + i - 1) / 2];
                        let (_, s) = landstrich::siedlung::geo::an_linie(&k.punkte, (m[0] as f32 - k.um.0, m[1] as f32 - k.um.1));
                        for v in [1.0f32, -1.0] {
                            let s = s - v * 4.2;
                            if s < 1.0 || s > k.lang() - 1.0 || k.bahn.iter().any(|b| !b.folgt && (b.s - s).abs() < 14.0 + b.vor[0].max(b.vor[1])) {
                                continue;
                            }
                            let q = k.ort(s, v * (k.breite(s)[0] + 0.7));
                            let q = (q.0 + k.um.0, q.1 + k.um.1);
                            let r = k.richtung(s);
                            let ort = Vec3::new(q.0 as f64, l.hoehe(q.0, q.1) as f64 + 0.05, q.1 as f64);
                            // (one track beside another needs none of its own, nor does one stand on rails)
                            let auf_gleis = l.ortskorb.an(q.0, q.1).iter().any(|&n| { let o = &l.orte[n as usize]; o.bestand.gleise.iter().any(|g| landstrich::siedlung::geo::an_linie(g, (q.0 - o.x, q.1 - o.z)).0 < 2.4) });
                            if !auf_gleis && !v_kreuze.iter().any(|k: &(Vec3, Vec3)| (k.0 - ort).length() < 9.0) {
                                v_kreuze.push((ort, Vec3::new((-r.0 * v) as f64, 0.0, (-r.1 * v) as f64)));
                            }
                        }
                    }
                }
                let rille: Vec<bool> = roh.iter().map(|r| r.1).collect();
                let mut g = Gleis::neu(p, y, false);
                g.rille = rille;
                g.hoch = hoch;
                v.gleise.push(g);
            }
        }
        v.kreuze = v_kreuze;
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
            if am_platz(g.p[q][0], g.p[q][1]) || Gleis::in_(&g.hoch, m) || Gleis::in_(&g.tunnel, m) || e - a < 1e-3 || g.rille[q] || g.rille[q - 1] {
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
}

impl Schienen {
    /// how high the rails' heads lie at the place of a line that is nearest (within a few metres)
    pub fn kopf_an(&self, w: &Welt, p: V2) -> Option<f64> {
        let z = crate::bild_land::feines::zelle(p[0], p[1]);
        let mut best = (36.0, None);
        for c in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (z.0 + a, z.1 + b))) {
            for &(n, q) in self.korb.get(&c).map_or(&[][..], |v| &v[..]) {
                let (g, q) = (&self.gleise[n as usize], q as usize);
                let (d, t) = super::linien::lot(p, g.p[q - 1], g.p[q]);
                if d < best.0 {
                    best = (d, Some(g.y(w, q, t) + 0.15));
                }
            }
        }
        best.1
    }

    /// how far beside the line its two tracks lie there (0: it has one)
    pub fn neben_an(&self, p: V2) -> f64 {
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
            // ---- in a paving: the groove inside each rail, a joint of tar outside it, no sleepers
            if g.rille[q] || g.rille[q - 1] {
                for z in [-1.0, 1.0] {
                    for (von, bis, stoff) in [(SPUR - 0.095, SPUR - 0.035, st::SCHWARZ), (SPUR + 0.035, SPUR + 0.062, st::SCHWARZ)] {
                        let e = [an(0.0, z * von, 0.147), an(1.0, z * von, 0.147), an(1.0, z * bis, 0.147), an(0.0, z * bis, 0.147)];
                        b.viereck(stoff, I, e, Vec3::Y, [[0.0; 2]; 4]);
                    }
                }
                if !g.strom {
                    break;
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
    for k in &w.schienen.kreuze {
        if z.hat(k.0.x, k.0.z) {
            super::uebergang::kreuz(b, k.0, k.1, Vec3::new(k.1.z, 0.0, -k.1.x));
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
