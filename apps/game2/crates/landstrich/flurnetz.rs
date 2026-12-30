//! The open land in pieces: what lies between the roads, the railways, the brooks, the woods' edges and the places, each piece with what every one of its
//! sides is.  All lines are laid over each other, cut where they cross (whole numbers of a sixteenth of a metre: no crossing is missed, none seen twice),
//! and walked round.  A line that ends in the open is led on to the next one, an island of trees or houses is tied to what lies about it, so that no
//! piece has a hole.

use crate::math::sqrt;
use crate::typen::P;
use crate::{Werk, RAND, X0, X1, Z0, Z1};
use alloc::vec;
use alloc::vec::Vec;

/// what lies on a side of a field (the stronger first)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum Rand {
    /// a road or lane one turns off from
    Weg,
    /// a railway, a motorway
    Bahn,
    Bach,
    Ort,
    /// a wood, a meadow by the water, a heath: what grows by itself
    Natur,
    /// (these three the fields' own cuts make)
    Feldweg,
    /// a strip of grass, a hedge
    Rain,
    Grenze,
}

/// a side: what lies there, so many quarters of a metre the field stays back from the line
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Mark {
    pub art: Rand,
    ab: u8,
}

impl Mark {
    pub fn neu(art: Rand, ab: f32) -> Mark {
        Mark { art, ab: (4.0 * ab + 0.5).clamp(0.0, 255.0) as u8 }
    }

    pub fn ab(self) -> f32 {
        0.25 * self.ab as f32
    }

    /// does a tractor get in from there
    pub fn zugang(self) -> bool {
        matches!(self.art, Rand::Weg | Rand::Feldweg)
    }
}

pub(crate) struct Linie {
    pub p: Vec<P>,
    pub mark: Mark,
    /// a ring
    pub zu: bool,
}

/// a corner, and the side from it to the next one
#[derive(Clone, Copy, Debug)]
pub(crate) struct Eck {
    pub p: P,
    pub mark: Mark,
    /// other lines meet there
    pub knoten: bool,
}

/// a piece of the land: its corners from `um`, positive (geo::flaeche)
pub(crate) struct Flaeche {
    pub um: P,
    pub ecken: Vec<Eck>,
}

type I = [i32; 2];
/// units to a metre; a square of the index in units; points nearer than this are one
const E: f32 = 16.0;
const KORB: i32 = 2048;
const NAH: i32 = 16;
const O: P = (X0 - RAND - 200.0, Z0 - RAND - 200.0);
const NX: usize = ((X1 - X0 + 2.0 * RAND + 400.0) * E) as usize / KORB as usize + 1;
const NZ: usize = ((Z1 - Z0 + 2.0 * RAND + 400.0) * E) as usize / KORB as usize + 1;

fn ganz(p: P) -> I {
    [((p.0 - O.0) * E + 0.5) as i32, ((p.1 - O.1) * E + 0.5) as i32]
}

fn ort(p: I) -> P {
    (p[0] as f32 / E + O.0, p[1] as f32 / E + O.1)
}

#[derive(Clone, Copy)]
struct Strecke {
    a: I,
    b: I,
    mark: Mark,
}

fn kreuz(a: I, b: I, c: I) -> i64 {
    (b[0] - a[0]) as i64 * (c[1] - a[1]) as i64 - (b[1] - a[1]) as i64 * (c[0] - a[0]) as i64
}

/// the pieces by squares of 128 m
struct Korb {
    ab: Vec<u32>,
    was: Vec<u32>,
}

impl Korb {
    fn neu(v: &[Strecke]) -> Korb {
        let z = |v: i32, n: usize| (v / KORB).clamp(0, n as i32 - 1) as usize;
        let alle = |f: &mut dyn FnMut(usize, u32)| {
            for (n, s) in v.iter().enumerate() {
                for k in z(s.a[1].min(s.b[1]) - NAH, NZ)..=z(s.a[1].max(s.b[1]) + NAH, NZ) {
                    for i in z(s.a[0].min(s.b[0]) - NAH, NX)..=z(s.a[0].max(s.b[0]) + NAH, NX) {
                        f(k * NX + i, n as u32);
                    }
                }
            }
        };
        let mut ab = vec![0u32; NX * NZ + 1];
        alle(&mut |k, _| ab[k + 1] += 1);
        for k in 1..ab.len() {
            ab[k] += ab[k - 1];
        }
        let mut platz = ab.clone();
        let mut was = vec![0u32; ab[NX * NZ] as usize];
        alle(&mut |k, n| {
            was[platz[k] as usize] = n;
            platz[k] += 1;
        });
        Korb { ab, was }
    }

    fn zelle(&self, k: usize) -> &[u32] {
        &self.was[self.ab[k] as usize..self.ab[k + 1] as usize]
    }
}

/// where the pieces cross or touch: whose, how far along it (of 65536), where
fn schneiden(v: &[Strecke], korb: &Korb, werk: &Werk) -> Vec<(u32, i32, I)> {
    let teile = werk.alle(NZ, &|z| {
        let mut out: Vec<(u32, i32, I)> = Vec::new();
        for x in 0..NX {
            let hier = korb.zelle(z * NX + x);
            for (q, &i) in hier.iter().enumerate() {
                let s = &v[i as usize];
                for &j in &hier[q + 1..] {
                    let t = &v[j as usize];
                    if s.a[0].max(s.b[0]) + NAH < t.a[0].min(t.b[0]) || t.a[0].max(t.b[0]) + NAH < s.a[0].min(s.b[0]) || s.a[1].max(s.b[1]) + NAH < t.a[1].min(t.b[1]) || t.a[1].max(t.b[1]) + NAH < s.a[1].min(s.b[1]) {
                        continue;
                    }
                    // ---- an end of the one that lies on the other
                    let mut beruehrt = false;
                    for (k, s, t) in [(i, s, t), (j, t, s)] {
                        let d = [(s.b[0] - s.a[0]) as i64, (s.b[1] - s.a[1]) as i64];
                        let l = d[0] * d[0] + d[1] * d[1];
                        if l == 0 {
                            continue;
                        }
                        for e in [t.a, t.b] {
                            let w = [(e[0] - s.a[0]) as i64, (e[1] - s.a[1]) as i64];
                            let auf = w[0] * d[0] + w[1] * d[1];
                            let quer = d[0] * w[1] - d[1] * w[0];
                            // (|quer| / sqrt(l) < NAH)
                            if quer.unsigned_abs() as u128 * quer.unsigned_abs() as u128 >= (NAH as i64 * NAH as i64) as u128 * l as u128 {
                                continue;
                            }
                            if auf > 0 && auf < l {
                                beruehrt = true;
                                out.push((k, (auf * 65536 / l) as i32, e));
                            } else if (w[0] * w[0] + w[1] * w[1]).min((e[0] - s.b[0]) as i64 * (e[0] - s.b[0]) as i64 + (e[1] - s.b[1]) as i64 * (e[1] - s.b[1]) as i64) < (NAH * NAH) as i64 {
                                // (end on end)
                                beruehrt = true;
                            }
                        }
                    }
                    if beruehrt {
                        continue;
                    }
                    let (p, q) = (kreuz(s.a, s.b, t.a), kreuz(s.a, s.b, t.b));
                    let (r, w) = (kreuz(t.a, t.b, s.a), kreuz(t.a, t.b, s.b));
                    if (p > 0) == (q > 0) || (r > 0) == (w > 0) || r == w || p == q {
                        continue;
                    }
                    // (along s: r / (r - w); along t: p / (p - q))
                    let m = [s.a[0] + ((s.b[0] - s.a[0]) as i128 * r as i128 / (r - w) as i128) as i32, s.a[1] + ((s.b[1] - s.a[1]) as i128 * r as i128 / (r - w) as i128) as i32];
                    out.push((i, (r as i128 * 65536 / (r - w) as i128) as i32, m));
                    out.push((j, (p as i128 * 65536 / (p - q) as i128) as i32, m));
                }
            }
        }
        out
    });
    let mut out: Vec<(u32, i32, I)> = teile.into_iter().flatten().collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// points that lie within a metre of each other are one
struct Knoten {
    kopf: Vec<u32>,
    naechster: Vec<u32>,
    p: Vec<I>,
}

impl Knoten {
    fn neu(zahl: usize) -> Knoten {
        Knoten { kopf: vec![u32::MAX; (2 * zahl).next_power_of_two()], naechster: Vec::with_capacity(zahl), p: Vec::with_capacity(zahl) }
    }

    fn fach(&self, i: i32, k: i32) -> usize {
        let h = (i as u32).wrapping_mul(0x9E37_79B1) ^ (k as u32).wrapping_mul(0x85EB_CA6B);
        ((h ^ h >> 15) as usize) & (self.kopf.len() - 1)
    }

    fn nummer(&mut self, p: I) -> u32 {
        let (i, k) = (p[0] / NAH, p[1] / NAH);
        let mut best = (NAH * NAH, u32::MAX);
        for b in k - 1..=k + 1 {
            for a in i - 1..=i + 1 {
                let mut n = self.kopf[self.fach(a, b)];
                while n != u32::MAX {
                    let q = self.p[n as usize];
                    let (dx, dz) = ((q[0] - p[0]).abs().min(4 * NAH), (q[1] - p[1]).abs().min(4 * NAH));
                    if dx * dx + dz * dz < best.0 {
                        best = (dx * dx + dz * dz, n);
                    }
                    n = self.naechster[n as usize];
                }
            }
        }
        if best.1 != u32::MAX {
            return best.1;
        }
        let f = self.fach(i, k);
        self.naechster.push(self.kopf[f]);
        self.kopf[f] = self.p.len() as u32;
        self.p.push(p);
        self.kopf[f]
    }
}

struct Graph {
    p: Vec<I>,
    /// (from, to, what): from < to
    kanten: Vec<(u32, u32, Mark)>,
}

fn graph(v: &[Strecke], schnitte: &[(u32, i32, I)]) -> Graph {
    let mut k = Knoten::neu(v.len() + schnitte.len());
    let mut kanten: Vec<(u32, u32, Mark)> = Vec::with_capacity(v.len() + schnitte.len());
    let mut q = 0;
    for (n, s) in v.iter().enumerate() {
        let mut vor = k.nummer(s.a);
        let mut weiter = |k: &mut Knoten, p: I| {
            let m = k.nummer(p);
            if m != vor {
                kanten.push((vor.min(m), vor.max(m), s.mark));
            }
            vor = m;
        };
        while q < schnitte.len() && schnitte[q].0 == n as u32 {
            weiter(&mut k, schnitte[q].2);
            q += 1;
        }
        weiter(&mut k, s.b);
    }
    kanten.sort_unstable();
    kanten.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    Graph { p: k.p, kanten }
}

fn strecken(l: &Linie, out: &mut Vec<Strecke>) {
    let n = l.p.len();
    for i in 0..if l.zu { n } else { n.saturating_sub(1) } {
        let (a, b) = (l.p[i], l.p[(i + 1) % n]);
        let lang = sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1));
        let teile = (lang / 170.0) as i32 + 1;
        let (a, b) = (ganz(a), ganz(b));
        let mut vor = a;
        for t in 1..=teile {
            let q = if t == teile { b } else { [a[0] + (b[0] - a[0]) * t / teile, a[1] + (b[1] - a[1]) * t / teile] };
            if q != vor {
                out.push(Strecke { a: vor, b: q, mark: l.mark });
            }
            vor = q;
        }
    }
}

/// from a place some way until it meets a line that is not to be left out: where
fn strahl(v: &[Strecke], korb: &Korb, von: I, hin: P, weit: f32, gilt: &dyn Fn(u32) -> bool) -> Option<(f32, u32)> {
    let mut best: Option<(f32, u32)> = None;
    let o = (von[0] as f32, von[1] as f32);
    let je = 0.5 * KORB as f32;
    let mut s = 0.0;
    let mut zuletzt = usize::MAX;
    while s < weit * E {
        // (every half square: the index knows what comes within a metre of a square, a corner cut off is short)
        let q = (o.0 + hin.0 * s, o.1 + hin.1 * s);
        let z = ((q.1 as i32 / KORB).clamp(0, NZ as i32 - 1) as usize) * NX + (q.0 as i32 / KORB).clamp(0, NX as i32 - 1) as usize;
        if z != zuletzt {
            zuletzt = z;
            for &n in korb.zelle(z) {
                if !gilt(n) {
                    continue;
                }
                let t = &v[n as usize];
                let (a, b) = ((t.a[0] as f32 - o.0, t.a[1] as f32 - o.1), (t.b[0] as f32 - o.0, t.b[1] as f32 - o.1));
                let d = (b.0 - a.0, b.1 - a.1);
                let det = hin.0 * d.1 - hin.1 * d.0;
                if det.abs() < 0.05 * (d.0.abs() + d.1.abs()) {
                    continue;
                }
                let u = (a.0 * d.1 - a.1 * d.0) / det;
                let w = (a.0 * hin.1 - a.1 * hin.0) / det;
                if u > 2.0 * NAH as f32 && (0.0..=1.0).contains(&w) && best.is_none_or(|b| u < b.0) {
                    best = Some((u, n));
                }
            }
        }
        if best.is_some_and(|b| b.0 < s) {
            break;
        }
        s += je;
    }
    best.filter(|b| b.0 < weit * E)
}

/// (and the tracks that lead a road's loose end on)  `linien`: everything a field ends at; `achse`: the way the land lies at a place; `offen`: is there a field, were it not for them
pub(crate) fn flaechen(linien: &[Linie], achse: &dyn Fn(P) -> P, offen: &dyn Fn(P) -> bool, werk: &Werk) -> (Vec<Flaeche>, Vec<(P, P)>) {
    let mut v: Vec<Strecke> = Vec::new();
    linien.iter().for_each(|l| strecken(l, &mut v));
    // ---- once for what hangs loose: ends in the open, islands
    let korb = Korb::neu(&v);
    let g = graph(&v, &schneiden(&v, &korb, werk));
    let mut grad = vec![0u8; g.p.len()];
    let mut kopf: Vec<u32> = (0..g.p.len() as u32).collect();
    fn wurzel(k: &mut [u32], mut a: u32) -> u32 {
        while k[a as usize] != a {
            k[a as usize] = k[k[a as usize] as usize];
            a = k[a as usize];
        }
        a
    }
    for &(a, b, _) in &g.kanten {
        grad[a as usize] = grad[a as usize].saturating_add(1);
        grad[b as usize] = grad[b as usize].saturating_add(1);
        let (a, b) = (wurzel(&mut kopf, a), wurzel(&mut kopf, b));
        kopf[a.max(b) as usize] = a.min(b);
    }
    let wer: Vec<u32> = (0..g.p.len() as u32).map(|n| wurzel(&mut kopf, n)).collect();
    let mut neu: Vec<Strecke> = Vec::new();
    for &(a, b, m) in &g.kanten {
        for (von, ende) in [(a, b), (b, a)] {
            if grad[ende as usize] != 1 || !matches!(m.art, Rand::Weg | Rand::Bahn | Rand::Bach) {
                continue;
            }
            let (p, q) = (g.p[von as usize], g.p[ende as usize]);
            let d = ((q[0] - p[0]) as f32, (q[1] - p[1]) as f32);
            let l = sqrt(d.0 * d.0 + d.1 * d.1).max(1.0);
            let d = (d.0 / l, d.1 / l);
            // (straight on, or a little to the side where it is shorter and meets the other line more squarely)
            let mut best: Option<(f32, P, f32)> = None;
            for w in [0.0f32, 0.26, -0.26, 0.52, -0.52] {
                let (s, c) = crate::noise::sin_cos(w);
                let h = (d.0 * c - d.1 * s, d.0 * s + d.1 * c);
                let o = ort(q);
                if !offen((o.0 + 14.0 * h.0, o.1 + 14.0 * h.1)) {
                    continue;
                }
                if let Some((u, n)) = strahl(&v, &korb, q, h, 1500.0, &|_| true) {
                    let t = &v[n as usize];
                    let e = ((t.b[0] - t.a[0]) as f32, (t.b[1] - t.a[1]) as f32);
                    let quer = (h.0 * e.1 - h.1 * e.0).abs() / sqrt(e.0 * e.0 + e.1 * e.1).max(1.0);
                    let wert = u / E * (1.7 - quer) + 120.0 * w.abs();
                    if best.is_none_or(|b| wert < b.0) {
                        best = Some((wert, h, u));
                    }
                }
            }
            if let Some((_, h, u)) = best {
                let z = [q[0] + (h.0 * u + 0.5) as i32, q[1] + (h.1 * u + 0.5) as i32];
                neu.push(Strecke { a: q, b: z, mark: if m.art == Rand::Weg { Mark::neu(Rand::Feldweg, crate::flur::WEG_AB) } else { Mark::neu(Rand::Grenze, crate::flur::GRENZE_AB) } });
            }
        }
    }
    // ---- the islands: from their two ends along the way the land lies
    let mut gross = vec![0u32; g.p.len()];
    wer.iter().for_each(|w| gross[*w as usize] += 1);
    let haupt = (0..gross.len()).max_by_key(|n| gross[*n]).unwrap_or(0) as u32;
    let mut enden: alloc::collections::BTreeMap<u32, (P, [(f32, u32); 2])> = Default::default();
    for (n, &w) in wer.iter().enumerate() {
        if w == haupt {
            continue;
        }
        let q = ort(g.p[n]);
        let e = enden.entry(w).or_insert_with(|| (achse(q), [(f32::MAX, 0), (f32::MIN, 0)]));
        let s = e.0.0 * q.0 + e.0.1 * q.1;
        if s < e.1[0].0 {
            e.1[0] = (s, n as u32);
        }
        if s > e.1[1].0 {
            e.1[1] = (s, n as u32);
        }
    }
    // (a piece's island: by its first end)
    let mut knoten_von = Knoten::neu(g.p.len());
    g.p.iter().for_each(|p| { knoten_von.nummer(*p); });
    let mut insel: Vec<u32> = v.iter().map(|s| wer[knoten_von.nummer(s.a) as usize % wer.len()]).collect();
    insel.resize(v.len(), haupt);
    for (w, (r, e)) in &enden {
        for (n, s) in [(e[0].1, -1.0f32), (e[1].1, 1.0)] {
            let h = (r.0 * s, r.1 * s);
            let q = g.p[n as usize];
            let o = ort(q);
            if !offen((o.0 + 14.0 * h.0, o.1 + 14.0 * h.1)) {
                continue;
            }
            if let Some((u, _)) = strahl(&v, &korb, q, h, 2500.0, &|n| insel[n as usize] != *w) {
                neu.push(Strecke { a: q, b: [q[0] + (h.0 * u + 0.5) as i32, q[1] + (h.1 * u + 0.5) as i32], mark: Mark::neu(Rand::Grenze, crate::flur::GRENZE_AB) });
            }
        }
    }
    let stiche = neu.iter().filter(|s| s.mark.art == Rand::Feldweg).map(|s| (ort(s.a), ort(s.b))).collect();
    v.extend(neu);
    let korb = Korb::neu(&v);
    let g = graph(&v, &schneiden(&v, &korb, werk));
    (runden(&g), stiche)
}

/// round every piece of the plane the lines leave
fn runden(g: &Graph) -> Vec<Flaeche> {
    let n = g.p.len();
    // ---- what still ends in the open goes
    let mut grad = vec![0u32; n];
    for k in &g.kanten {
        grad[k.0 as usize] += 1;
        grad[k.1 as usize] += 1;
    }
    let mut ab = vec![0u32; n + 1];
    for i in 0..n {
        ab[i + 1] = ab[i] + grad[i];
    }
    let mut platz = ab.clone();
    let mut nachbar = vec![(0u32, 0u32); ab[n] as usize];
    for (e, k) in g.kanten.iter().enumerate() {
        nachbar[platz[k.0 as usize] as usize] = (k.1, e as u32);
        platz[k.0 as usize] += 1;
        nachbar[platz[k.1 as usize] as usize] = (k.0, e as u32);
        platz[k.1 as usize] += 1;
    }
    let mut weg = vec![false; g.kanten.len()];
    let mut stapel: Vec<u32> = (0..n as u32).filter(|i| grad[*i as usize] == 1).collect();
    while let Some(i) = stapel.pop() {
        for q in ab[i as usize]..ab[i as usize + 1] {
            let (m, e) = nachbar[q as usize];
            if !weg[e as usize] {
                weg[e as usize] = true;
                grad[i as usize] = 0;
                grad[m as usize] -= 1;
                if grad[m as usize] == 1 {
                    stapel.push(m);
                }
            }
        }
    }
    // ---- round each point its neighbours in turn
    for i in 0..n {
        let o = g.p[i];
        let halb = |p: I| u8::from(p[1] < o[1] || p[1] == o[1] && p[0] < o[0]);
        nachbar[ab[i] as usize..ab[i + 1] as usize].sort_unstable_by(|a, b| {
            let (p, q) = (g.p[a.0 as usize], g.p[b.0 as usize]);
            halb(p).cmp(&halb(q)).then_with(|| 0i64.cmp(&kreuz(o, p, q))).then(a.0.cmp(&b.0))
        });
    }
    // (each line has two ways: 2 e from its lesser point to the greater, 2 e + 1 back)
    let mut da = vec![false; 2 * g.kanten.len()];
    let mut out = Vec::new();
    let mut ring: Vec<(u32, u32)> = Vec::new();
    for start in 0..da.len() {
        if da[start] || weg[start / 2] {
            continue;
        }
        ring.clear();
        let mut h = start;
        while !da[h] {
            da[h] = true;
            let k = g.kanten[h / 2];
            let (von, zu) = if h & 1 == 0 { (k.0, k.1) } else { (k.1, k.0) };
            ring.push((von, h as u32 / 2));
            let liste = &nachbar[ab[zu as usize] as usize..ab[zu as usize + 1] as usize];
            let hier = liste.iter().position(|q| q.1 == h as u32 / 2).unwrap_or(0);
            // (the one before it in the turn that is still there)
            let mut q = hier;
            loop {
                q = (q + liste.len() - 1) % liste.len();
                if !weg[liste[q].1 as usize] {
                    break;
                }
            }
            let e = liste[q].1;
            h = 2 * e as usize + usize::from(g.kanten[e as usize].0 != zu);
        }
        if ring.len() < 3 {
            continue;
        }
        let um = g.p[ring[0].0 as usize];
        let rel = |i: usize| { let p = g.p[ring[i].0 as usize]; ((p[0] - um[0]) as i64, (p[1] - um[1]) as i64) };
        let mut summe = 0i64;
        for i in 0..ring.len() {
            let (a, b) = (rel(i), rel((i + 1) % ring.len()));
            summe += a.0 * b.1 - b.0 * a.1;
        }
        // (positive: walked with the piece inside; 400 m2)
        if summe as f32 * 0.5 / (E * E) < 400.0 {
            continue;
        }
        let ecken = ring.iter().map(|&(n, e)| {
            let p = g.p[n as usize];
            Eck { p: ((p[0] - um[0]) as f32 / E, (p[1] - um[1]) as f32 / E), mark: g.kanten[e as usize].2, knoten: grad[n as usize] > 2 }
        }).collect();
        out.push(Flaeche { um: ort(um), ecken });
    }
    out
}
