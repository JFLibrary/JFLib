// huelle -- (GAME2 foundation round, S35) the shell of a block of the town: from its 20 000 parts the few bodies that make its shape,
// their openings closed, what nobody sees left out, simplified.  Two things are made of it: the far stand-in (fern.rs: the shell
// with everything else painted onto it) and the collision (kollision.rs: what one walks on and bumps into).
//
//   zerlegen     every part into its connected bodies (points at one place are one point)
//   ersatz       a part of many bodies that lie in one flat layer (the 45 rows of tiles of a roof's side) is one plate with their
//                outline, one whose bodies fill a box (a stack of firewood) that box
//   huelle       1. from the largest body to the smallest: one that lies wholly within `auf` of the kept larger ones (a window's
//                   frame in its wall, a beam on it, a gutter under its roof) is not kept; nor one smaller than `kleinst`.  In
//                   rounds of half the area, on all cores; then the bodies of a round against the larger ones of the same
//                2. in a kept body's flat faces the openings up to `loch` square metres are closed (a house's walls are cut open
//                   for every window): done before the smaller bodies are looked at, so a frame in its opening lies on the wall
//                3. the triangles no ray leaves for `frei` metres go: the reveals behind a closed opening, the room behind it, backs
//                   against a neighbour, the body of a roof under its tiles
//                4. geom::simplify on what is left, with the error and the distance given
//
// Everything in the block's own frame, f32 (the parts' own precision); the same shell on every target.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use geom::Vec3;

use crate::grund::Grund;
use crate::strahl::{Baum, Dreieck, P, add, eins, kreuz, laenge, mal, punkt, richtungen, sub};
use crate::umgebung::auf_allen_kernen;

/// a part: its triangles in the block's frame
#[derive(Clone, Debug, Default)]
pub struct Teil {
    pub p: Vec<P>,
    pub d: Vec<u32>,
    pub grob: Grob,
}

/// where a part is made coarser than the rest
#[derive(Clone, Copy, Debug)]
pub struct Grob {
    /// a body that begins higher than this above the ground (grund.rs) ...
    pub ab: f32,
    /// ... is not kept when its box has a smaller diagonal or lies within `auf` of larger ones, and is simplified with these
    pub kleinst: f32,
    pub auf: f32,
    pub fehler: f64,
    pub weit: f64,
    /// with these at any height
    pub immer: bool,
    /// one walks on it: what of it looks up stays, whatever lies on it (the rays of a small piece may all begin under two beds, and the
    /// strip between them would be a hole)
    pub boden: bool,
}

impl Default for Grob {
    fn default() -> Grob {
        Grob { ab: f32::INFINITY, kleinst: 0.0, auf: 0.0, fehler: 0.0, weit: 0.0, immer: false, boden: false }
    }
}

/// a connected body of a part
#[derive(Clone, Debug, Default)]
pub struct Koerper {
    pub teil: u32,
    pub p: Vec<P>,
    pub d: Vec<[u32; 3]>,
    pub lo: P,
    pub hi: P,
    pub flaeche: f32,
    /// four times its volume over its surface: a pole's diameter, twice a board's thickness
    pub dick: f32,
}

impl Koerper {
    fn messen(&mut self) {
        (self.lo, self.hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        let (mut fl, mut vol) = (0.0f64, 0.0f64);
        let o = self.p.first().copied().unwrap_or([0.0; 3]);
        for q in &self.p {
            for a in 0..3 {
                self.lo[a] = self.lo[a].min(q[a]);
                self.hi[a] = self.hi[a].max(q[a]);
            }
        }
        for t in &self.d {
            let [a, b, c] = t.map(|i| sub(self.p[i as usize], o));
            let n = kreuz(sub(b, a), sub(c, a));
            fl += 0.5 * laenge(n) as f64;
            vol += punkt(a, kreuz(b, c)) as f64 / 6.0;
        }
        self.flaeche = fl as f32;
        self.dick = (4.0 * geom::math::abs(vol) / fl.max(1e-9)) as f32;
    }

    pub fn groesse(&self) -> f32 {
        if self.p.is_empty() { 0.0 } else { laenge(sub(self.hi, self.lo)) }
    }

    pub fn dreieck(&self, t: usize) -> Dreieck {
        self.d[t].map(|i| self.p[i as usize])
    }

    /// the middles of its longer triangles are within `auf` too
    fn dreiecke_kurz(&self, baum: &Baum, auf: f32) -> bool {
        (0..self.d.len()).step_by((self.d.len() / 100).max(1)).all(|t| proben(&self.dreieck(t), 1.0, &mut |q| baum.abstand(q, auf).is_some()))
    }
}

/// what a shell is made with (metres)
#[derive(Clone, Copy, Debug)]
pub struct Masse {
    /// a body within this of larger ones is not kept
    pub auf: f32,
    /// nor one whose box has a smaller diagonal
    pub kleinst: f32,
    /// openings of a flat face up to this many square metres are closed ...
    pub loch: f64,
    /// ... if they begin this far above the body's foot (a door stays open)
    pub schwelle: f32,
    /// (GAME2 wave 5 part 2) ... or this far above one of these floors (a castle on foundations 8 m deep, a chamber up in its tower);
    /// infinite: no floor
    pub boeden: [f32; 4],
    /// a face is seen when a ray from it goes this far
    pub frei: f32,
    /// simplify's mean error and the farthest a point may go
    pub fehler: f64,
    pub weit: f64,
    /// (GAME2, the terrain wave) points on the planes x, z = 0 and this stay where they are (the block's side; 0: none): the ground of two
    /// blocks meets there point for point
    pub seite: f32,
    /// the open edges of a body (what nobody sees of it is gone) end up no farther than this from where they were: two pieces of ground
    /// beside each other open no wider
    pub fuge: f64,
}

/// the shell, and what became of each body
pub struct Huelle {
    /// the bodies of the parts, whole
    pub alle: Vec<Koerper>,
    /// the shell's bodies: which of `alle` it was, what is left of it
    pub huelle: Vec<(u32, Koerper)>,
    /// (the ledger) triangles that nobody sees (of the kept bodies), bodies that lie on larger ones, bodies too small
    pub verdeckt: usize,
    pub liegt_auf: usize,
    pub zu_klein: usize,
    /// bodies that stand for many (they are the last of `alle`, made of no triangle of a part)
    pub ganze: usize,
    /// seconds: which bodies stay; what nobody sees, and simplifying
    pub zeiten: [f64; 2],
}

/// the bodies of the parts, in the parts' order
pub fn zerlegen(teile: &[Teil]) -> Vec<Koerper> {
    let mut out = Vec::new();
    for (nr, t) in teile.iter().enumerate() {
        let n = t.p.len();
        let key = |i: u32| t.p[i as usize].map(|x| (x + 0.0).to_bits());
        let mut ord: Vec<u32> = (0..n as u32).collect();
        ord.sort_unstable_by(|&a, &b| key(a).cmp(&key(b)).then(a.cmp(&b)));
        let mut gleich = vec![0u32; n];
        let mut k = 0;
        while k < n {
            let mut j = k;
            while j < n && key(ord[j]) == key(ord[k]) {
                gleich[ord[j] as usize] = ord[k];
                j += 1;
            }
            k = j;
        }
        let mut eltern: Vec<u32> = (0..n as u32).collect();
        fn wurzel_von(e: &mut [u32], mut i: u32) -> u32 {
            while e[i as usize] != i {
                e[i as usize] = e[e[i as usize] as usize];
                i = e[i as usize];
            }
            i
        }
        for d in t.d.chunks_exact(3) {
            let a = wurzel_von(&mut eltern, gleich[d[0] as usize]);
            let b = wurzel_von(&mut eltern, gleich[d[1] as usize]);
            let (a, b) = (a.min(b), a.max(b));
            eltern[b as usize] = a;
            let c = wurzel_von(&mut eltern, gleich[d[2] as usize]);
            let (a, c) = (a.min(c), a.max(c));
            eltern[c as usize] = a;
        }
        let mut von: BTreeMap<u32, usize> = BTreeMap::new();
        let mut neu = vec![u32::MAX; n];
        let erst = out.len();
        for d in t.d.chunks_exact(3) {
            let e = [gleich[d[0] as usize], gleich[d[1] as usize], gleich[d[2] as usize]];
            if e[0] == e[1] || e[1] == e[2] || e[0] == e[2] {
                continue;
            }
            let w = wurzel_von(&mut eltern, e[0]);
            let i = *von.entry(w).or_insert_with(|| {
                out.push(Koerper { teil: nr as u32, ..Koerper::default() });
                out.len() - 1
            });
            let b = &mut out[i];
            let m = e.map(|v| {
                if neu[v as usize] == u32::MAX {
                    neu[v as usize] = b.p.len() as u32;
                    b.p.push(t.p[v as usize]);
                }
                neu[v as usize]
            });
            b.d.push(m);
        }
        for b in &mut out[erst..] {
            b.messen();
        }
    }
    out
}

/// the corners of the smallest convex outline around points, against the clock (Andrew's chain)
fn umriss(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    let mut h: Vec<[f64; 2]> = Vec::new();
    for rueck in [false, true] {
        let von = h.len();
        let mut weiter = |q: [f64; 2]| {
            while h.len() >= von + 2 {
                let (a, b) = (h[h.len() - 2], h[h.len() - 1]);
                if (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) > 0.0 {
                    break;
                }
                h.pop();
            }
            h.push(q);
        };
        if rueck { p.iter().rev().for_each(|&q| weiter(q)) } else { p.iter().for_each(|&q| weiter(q)) }
        h.pop();
    }
    h
}

/// an outline without the corners that stand less than `um` before the line between their neighbours (the flattest first)
fn glatter(mut r: Vec<[f64; 2]>, um: f64) -> Vec<[f64; 2]> {
    while r.len() > 3 {
        let n = r.len();
        let hoehe = |i: usize| {
            let (a, p, b) = (r[(i + n - 1) % n], r[i], r[(i + 1) % n]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = geom::math::sqrt(d[0] * d[0] + d[1] * d[1]);
            if l < 1e-9 { 0.0 } else { geom::math::abs(d[0] * (p[1] - a[1]) - d[1] * (p[0] - a[0])) / l }
        };
        let Some((h, i)) = (0..n).map(|i| (hoehe(i), i)).min_by(|a, b| a.0.total_cmp(&b.0)) else { break };
        if h > um {
            break;
        }
        r.remove(i);
    }
    r
}

/// the direction the points of some bodies spread least in (the least axis of their covariance, by Jacobi's rotations)
fn flachste(ks: &[Koerper]) -> P {
    let n: usize = ks.iter().map(|k| k.p.len()).sum();
    let mut m = [0.0f64; 3];
    for q in ks.iter().flat_map(|k| &k.p) {
        for a in 0..3 {
            m[a] += q[a] as f64 / n.max(1) as f64;
        }
    }
    let mut c = [[0.0f64; 3]; 3];
    for q in ks.iter().flat_map(|k| &k.p) {
        let d = [q[0] as f64 - m[0], q[1] as f64 - m[1], q[2] as f64 - m[2]];
        for i in 0..3 {
            for j in 0..3 {
                c[i][j] += d[i] * d[j] / n.max(1) as f64;
            }
        }
    }
    let mut v = [[1.0f64, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..24 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if geom::math::abs(c[p][q]) < 1e-15 {
                continue;
            }
            let th = (c[q][q] - c[p][p]) / (2.0 * c[p][q]);
            let t = if th >= 0.0 { 1.0 } else { -1.0 } / (geom::math::abs(th) + geom::math::sqrt(th * th + 1.0));
            let co = 1.0 / geom::math::sqrt(t * t + 1.0);
            let si = t * co;
            for k in 0..3 {
                let (a, b) = (c[k][p], c[k][q]);
                (c[k][p], c[k][q]) = (co * a - si * b, si * a + co * b);
            }
            for k in 0..3 {
                let (a, b) = (c[p][k], c[q][k]);
                (c[p][k], c[q][k]) = (co * a - si * b, si * a + co * b);
            }
            for r in &mut v {
                let (a, b) = (r[p], r[q]);
                (r[p], r[q]) = (co * a - si * b, si * a + co * b);
            }
        }
    }
    let k = if c[0][0] <= c[1][1] && c[0][0] <= c[2][2] { 0 } else if c[1][1] <= c[2][2] { 1 } else { 2 };
    [v[0][k] as f32, v[1][k] as f32, v[2][k] as f32]
}

/// the one body that stands for many of one part (see the module header); None: they are what they are
fn ersatz(teil: u32, ks: &[Koerper]) -> Option<Koerper> {
    if ks.len() < 4 {
        return None;
    }
    // the plane their points lie nearest to (each row of tiles is tilted against the roof's side: their own faces do not tell it)
    let n = eins(flachste(ks));
    if n == [0.0; 3] {
        return None;
    }
    let n = if n[1] < 0.0 { mal(n, -1.0) } else { n };
    let u = eins(if n[1].abs() < 0.9 { kreuz([0.0, 1.0, 0.0], n) } else { kreuz(n, [0.0, 0.0, 1.0]) });
    let v = kreuz(n, u);
    let grenzen = |a: P| ks.iter().flat_map(|k| &k.p).fold((f32::INFINITY, f32::NEG_INFINITY), |m, q| (m.0.min(punkt(*q, a)), m.1.max(punkt(*q, a))));
    let (tief, hoch) = grenzen(n);
    let mut out = Koerper { teil, ..Koerper::default() };
    if hoch - tief <= 0.25 {
        // (what lies flat is walked on: no plate as high as the highest of them over the others, a bridge's planks between the beams
        // along its edges)
        if n[1] > 0.9 && ks.iter().any(|k| k.p.iter().map(|&q| punkt(q, n)).fold(f32::NEG_INFINITY, f32::max) < hoch - 0.03) {
            return None;
        }
        // (nor one over a hollow: the rails of a street that goes down and up again, one chord from end to end 4 cm over the roadway)
        let (mut oben, mut darunter) = (0.0f32, 0.0f32);
        for t in ks.iter().filter(|_| n[1] > 0.9).flat_map(|k| (0..k.d.len()).map(|t| k.dreieck(t))) {
            let f = kreuz(sub(t[1], t[0]), sub(t[2], t[0]));
            if punkt(eins(f), n) > 0.9 {
                oben += laenge(f);
                darunter += if t.iter().any(|&q| punkt(q, n) < hoch - 0.012) { laenge(f) } else { 0.0 };
            }
        }
        if darunter > 0.03 * oben {
            return None;
        }
        // a plate: the outlines of all of them together
        let ringe: Vec<Vec<[f64; 2]>> = ks.iter().map(|k| umriss(k.p.iter().map(|&q| [punkt(q, u) as f64, punkt(q, v) as f64]).collect())).filter(|r| r.len() >= 3).collect();
        let f = geom::Fill::new(&ringe, geom::region::FillRule::NonZero).ok()?;
        // (the rows' teeth are none: where they fill their outline, a whole roof's side, it is the plate)
        let voll: f64 = f.triangles.iter().map(|t| { let [a, b, c] = t.map(|i| f.points[i as usize]); ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * 0.5 }).sum();
        // (the outline of a bent body is larger than the body: the coping of a quay around a corner would be a floor over the path inside
        // the bend; pieces of ground along a bank, a floor over the water: what lies flat may not grow at all)
        let liegt = n[1] > 0.9;
        let eigen: f64 = ks.iter().flat_map(|k| (0..k.d.len()).map(move |t| { let [a, b, c] = k.dreieck(t); (punkt(kreuz(sub(b, a), sub(c, a)), n) as f64).abs() * 0.25 })).sum();
        if voll > if liegt { 1.005 } else { 1.2 } * eigen {
            return None;
        }
        let ganz = glatter(umriss(ringe.concat()), 0.04);
        let raum: f64 = (0..ganz.len()).map(|i| { let (a, b) = (ganz[i], ganz[(i + 1) % ganz.len()]); (a[0] * b[1] - a[1] * b[0]) * 0.5 }).sum();
        let f = if voll > 0.86 * raum && !liegt { geom::Fill::new(&[ganz], geom::region::FillRule::NonZero).ok()? } else { f };
        if f.triangles.len() > 2000 || f.triangles.is_empty() {
            return None;
        }
        let bei = |q: [f64; 2], h: f32| add(add(mal(u, q[0] as f32), mal(v, q[1] as f32)), mal(n, h));
        let m = f.points.len() as u32;
        out.p = f.points.iter().map(|&q| bei(q, hoch)).chain(f.points.iter().map(|&q| bei(q, tief))).collect();
        out.d = f.triangles.iter().flat_map(|t| [[t[0], t[1], t[2]], [m + t[2], m + t[1], m + t[0]]]).collect();
        out.d.extend(f.boundary.iter().flat_map(|&[a, b]| [[a, m + a, m + b], [a, m + b, b]]));
    } else {
        // a box, upright, along the direction; filled by them to a quarter at least
        if ks.len() < 8 || ks.iter().any(|k| k.groesse() > 3.0) {
            return None;
        }
        let w = eins([n[0], 0.0, n[2]]);
        let w = if w == [0.0; 3] { [0.0, 0.0, 1.0] } else { w };
        let s = kreuz([0.0, 1.0, 0.0], w);
        let ((x0, x1), (y0, y1), (z0, z1)) = (grenzen(s), grenzen([0.0, 1.0, 0.0]), grenzen(w));
        let voll: f32 = ks.iter().map(|k| k.dick * k.flaeche * 0.25).sum();
        let raum = (x1 - x0) * (y1 - y0) * (z1 - z0);
        if raum <= 0.0 || voll < 0.25 * raum || raum > 30.0 {
            return None;
        }
        out.p = (0..8).map(|i| add(add(mal(s, if i & 1 == 0 { x0 } else { x1 }), [0.0, if i & 2 == 0 { y0 } else { y1 }, 0.0]), mal(w, if i & 4 == 0 { z0 } else { z1 }))).collect();
        out.d = vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]];
    }
    out.messen();
    Some(out)
}

/// the flat faces of a body: per triangle its face's number, per face its normal
fn ebenen(k: &Koerper) -> (Vec<u32>, Vec<P>, BTreeMap<(u32, u32), [u32; 2]>) {
    let n: Vec<P> = (0..k.d.len()).map(|t| { let [a, b, c] = k.dreieck(t); eins(kreuz(sub(b, a), sub(c, a))) }).collect();
    // the two triangles of each edge (an edge of more: none)
    let mut kanten: BTreeMap<(u32, u32), [u32; 2]> = BTreeMap::new();
    let mut viele: Vec<(u32, u32)> = Vec::new();
    for (t, d) in k.d.iter().enumerate() {
        for e in 0..3 {
            let (a, b) = (d[e], d[(e + 1) % 3]);
            let s = kanten.entry((a.min(b), a.max(b))).or_insert([u32::MAX; 2]);
            if s[0] == u32::MAX {
                s[0] = t as u32;
            } else if s[1] == u32::MAX {
                s[1] = t as u32;
            } else {
                viele.push((a.min(b), a.max(b)));
            }
        }
    }
    for v in viele {
        kanten.remove(&v);
    }
    let mut face = vec![u32::MAX; k.d.len()];
    let mut normalen = Vec::new();
    let mut stapel = Vec::new();
    for s in 0..k.d.len() {
        if face[s] != u32::MAX || n[s] == [0.0; 3] {
            continue;
        }
        let f = normalen.len() as u32;
        normalen.push(n[s]);
        let o = k.dreieck(s)[0];
        face[s] = f;
        stapel.push(s as u32);
        while let Some(t) = stapel.pop() {
            let d = k.d[t as usize];
            for e in 0..3 {
                let (a, b) = (d[e], d[(e + 1) % 3]);
                let Some(p) = kanten.get(&(a.min(b), a.max(b))) else { continue };
                let x = if p[0] == t { p[1] } else { p[0] };
                if x == u32::MAX || face[x as usize] != u32::MAX || punkt(n[x as usize], n[s]) < 0.9995 {
                    continue;
                }
                if k.dreieck(x as usize).iter().any(|&q| punkt(sub(q, o), n[s]).abs() > 0.004) {
                    continue;
                }
                face[x as usize] = f;
                stapel.push(x);
            }
        }
    }
    (face, normalen, kanten)
}

/// the openings of a body's flat faces closed -> how many
fn fuellen(k: &mut Koerper, m: &Masse, grund: &Grund) -> usize {
    if !(m.loch > 0.0) || k.d.len() < 8 {
        return 0;
    }
    let (face, normalen, kanten) = ebenen(k);
    let mut flaeche = vec![0.0f32; normalen.len()];
    for (t, &f) in face.iter().enumerate() {
        if f != u32::MAX {
            let [a, b, c] = k.dreieck(t);
            flaeche[f as usize] += 0.5 * laenge(kreuz(sub(b, a), sub(c, a)));
        }
    }
    // the edges around each large face, as its triangles run along them
    let mut rand: BTreeMap<u32, BTreeMap<u32, Vec<u32>>> = BTreeMap::new();
    for (t, d) in k.d.iter().enumerate() {
        let f = face[t];
        if f == u32::MAX || flaeche[f as usize] < 0.5 {
            continue;
        }
        for e in 0..3 {
            let (a, b) = (d[e], d[(e + 1) % 3]);
            let innen = kanten.get(&(a.min(b), a.max(b))).is_some_and(|p| {
                let x = if p[0] == t as u32 { p[1] } else { p[0] };
                x != u32::MAX && face[x as usize] == f
            });
            if !innen {
                rand.entry(f).or_default().entry(a).or_default().push(b);
            }
        }
    }
    let mut neu: Vec<[u32; 3]> = Vec::new();
    let mut zahl = 0;
    for (f, mut weiter) in rand {
        let n = normalen[f as usize];
        // the face's own axes
        let u = eins(if n[1].abs() < 0.9 { kreuz([0.0, 1.0, 0.0], n) } else { kreuz(n, [0.0, 0.0, 1.0]) });
        let v = kreuz(n, u);
        let flach = |i: u32| { let q = k.p[i as usize]; [punkt(q, u) as f64, punkt(q, v) as f64] };
        while let Some((&start, _)) = weiter.iter().next() {
            // a loop: from point to point until it is back
            let mut ring = vec![start];
            let mut jetzt = start;
            let zu = loop {
                let Some(ziele) = weiter.get_mut(&jetzt) else { break false };
                let Some(z) = ziele.pop() else { break false };
                if ziele.is_empty() {
                    weiter.remove(&jetzt);
                }
                if z == start {
                    break true;
                }
                // (a loop that meets itself in a point: the part since then is one of its own; left out)
                if ring.contains(&z) || ring.len() > 4000 {
                    break false;
                }
                ring.push(z);
                jetzt = z;
            };
            if !zu || ring.len() < 3 {
                continue;
            }
            let mut pts: Vec<[f64; 2]> = ring.iter().map(|&i| flach(i)).collect();
            let a2 = geom::poly::signed_area2(&pts);
            // (the face's outline runs against the clock, an opening with it)
            if a2 >= 0.0 || -0.5 * a2 > m.loch || -a2 < 1e-4 {
                continue;
            }
            let am_boden = |y: f32| y < k.lo[1] + m.schwelle || m.boeden.iter().any(|b| y > b - 0.3 && y < b + m.schwelle);
            if ring.iter().any(|&i| am_boden(k.p[i as usize][1]) || grund.am_boden(k.p[i as usize], m.schwelle)) {
                continue;
            }
            pts.reverse();
            ring.reverse();
            let Ok(d) = geom::poly::triangulate(&pts) else { continue };
            neu.extend(d.iter().map(|t| t.map(|i| ring[i as usize])));
            zahl += 1;
        }
    }
    k.d.extend(neu);
    zahl
}

/// points of a triangle at most `weit` apart: its corners, its middle, in between as the size asks
fn proben(t: &Dreieck, weit: f32, f: &mut dyn FnMut(P) -> bool) -> bool {
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let l = laenge(e1).max(laenge(e2)).max(laenge(sub(t[2], t[1])));
    let n = ((l / weit) as usize + 1).min(64);
    for i in 0..=n {
        for j in 0..=n - i {
            let q = add(t[0], add(mal(e1, i as f32 / n as f32), mal(e2, j as f32 / n as f32)));
            if !f(q) {
                return false;
            }
        }
    }
    let m = add(t[0], mal(add(e1, e2), 1.0 / 3.0));
    f(m)
}

/// whether every point of a body lies within `auf` of the kept ones (a slender one, a pipe, a rail: most of them, the others within
/// twice as much; not a board, however thin: a gate 40 cm before the back of its archway is what one sees there)
fn liegt_auf(k: &Koerper, baum: &Baum, auf: f32) -> bool {
    if baum.ist_leer() {
        return false;
    }
    if k.dick < 0.8 * auf && k.flaeche < 0.7 * k.groesse() {
        let (mut alle, mut weit, mut fort) = (0, 0, false);
        for q in k.p.iter().step_by((k.p.len() / 200).max(1)) {
            match baum.abstand(*q, 2.2 * auf) {
                None => fort = true,
                Some(d) => weit += (d > auf) as usize,
            }
            alle += 1;
        }
        return !fort && weit * 4 <= alle && k.dreiecke_kurz(baum, 2.2 * auf);
    }
    // (the corners of its box's farthest points first: most that stand out do so there)
    for q in k.p.iter().step_by((k.p.len() / 16).max(1)) {
        if baum.abstand(*q, auf).is_none() {
            return false;
        }
    }
    let schritt = (k.d.len() / 200).max(1);
    for t in (0..k.d.len()).step_by(schritt) {
        if !proben(&k.dreieck(t), 0.7, &mut |q| baum.abstand(q, auf).is_some()) {
            return false;
        }
    }
    true
}

/// the same against the larger ones of its own round too, which `huelle` looks at side by side: da[erst..], the rounds before at da[..erst].
/// (The window surrounds of a whole facade are one plate, as large as the wall they lie on: kept, it stood before half of each shutter.)
/// Only half as far: the timber frame of a facade, as large as what fills it and farther out, is the facade one sees
fn liegt_auf_runde(k: &Koerper, da: &[(u32, Arc<Koerper>)], erst: usize, auf: f32) -> bool {
    let nah = |lo: P, hi: P| (0..3).all(|a| lo[a] - 2.2 * auf <= k.hi[a] && hi[a] + 2.2 * auf >= k.lo[a]);
    if !da[erst..].iter().any(|(_, o)| nah(o.lo, o.hi)) {
        return false;
    }
    let mut d = Vec::new();
    for (_, o) in da.iter().filter(|(_, o)| nah(o.lo, o.hi)) {
        d.extend((0..o.d.len()).map(|t| o.dreieck(t)).filter(|t| {
            let ecke = |f: fn(f32, f32) -> f32| [0, 1, 2].map(|a| f(f(t[0][a], t[1][a]), t[2][a]));
            nah(ecke(f32::min), ecke(f32::max))
        }));
    }
    liegt_auf(k, &Baum::neu(&d), 0.5 * auf)
}

/// whether someone sees a triangle: a ray from one of its points, before its face, goes `frei` metres
fn gesehen(t: &Dreieck, baum: &Baum, richt: &[P], frei: f32, grund: &Grund) -> bool {
    let n = eins(kreuz(sub(t[1], t[0]), sub(t[2], t[0])));
    if n == [0.0; 3] {
        return false;
    }
    let (a, b, c) = (t[0], sub(t[1], t[0]), sub(t[2], t[0]));
    let l = laenge(b).max(laenge(c)).max(laenge(sub(t[2], t[1])));
    // (the ground is always there, also where a house stands on most of it)
    if n[1] > 0.7 && t.iter().all(|q| q[1] < 1.0 + grund.hoehe(q[0], q[2])) && 0.5 * laenge(kreuz(b, c)) > 2.0 {
        return true;
    }
    let k = ((l / 0.9) as usize + 1).min(14);
    let probe = |u: f32, v: f32| -> bool {
        let o = add(add(a, add(mal(b, u), mal(c, v))), mal(n, 0.003));
        let frei_unten = o[1] > 0.3 + grund.hoehe(o[0], o[2]);
        richt.iter().any(|&r| {
            // (out into the open: not down through the ground, where nothing is any more)
            punkt(r, n) > 0.06 && (r[1] >= 0.0 || frei_unten) && !baum.verdeckt(o, r, frei)
        }) && {
            // (inside a body: the reveal of a closed window, the floor between two storeys, a chimney under the roof; most of three
            // rays, none along an axis)
            [[0.1331, 0.9411, 0.3106], [-0.4173, 0.8702, 0.2619], [0.3307, 0.8915, -0.3099]].iter().filter(|&&d| baum.windung(o, d) > 0).count() < 2
        }
    };
    // (inside the triangle: points a little off its edges)
    for i in 0..k {
        for j in 0..k - i {
            let (u, v) = ((i as f32 + 1.0 / 3.0) / k as f32, (j as f32 + 1.0 / 3.0) / k as f32);
            if probe(u, v) {
                return true;
            }
        }
    }
    [(0.05, 0.05), (0.9, 0.05), (0.05, 0.9)].iter().any(|&(u, v)| probe(u, v))
}

/// a body simplified: points only, no seams (its faces get their normals anew).  The simplifier keeps what was there near what is left
/// (Options::max_distance), not the other way round: at an inward bend of its edge an open piece of ground grew over the water beside
/// it, by 60 cm along a bank.  So what is new is held against the old too: grown farther than twice `weit`, it is done again with its
/// edges where they are, and left as it was if that does not help
pub fn vereinfachen(k: &Koerper, fehler: f64, weit: f64, seite: f32, fuge: f64) -> Koerper {
    let alt = Baum::neu(&(0..k.d.len()).map(|t| k.dreieck(t)).collect::<Vec<_>>());
    for fest in [false, true] {
        let neu = einfacher(k, fehler, weit, fest, seite, fuge);
        if neu.d.len() == k.d.len() || (0..neu.d.len()).all(|t| proben(&neu.dreieck(t), 0.4, &mut |q| alt.abstand(q, 2.0 * weit as f32 + 0.005).is_some())) {
            return neu;
        }
    }
    k.clone()
}

fn einfacher(k: &Koerper, fehler: f64, weit: f64, fest: bool, seite: f32, fuge: f64) -> Koerper {
    let mesh = geom::Mesh {
        positions: k.p.iter().map(|p| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)).collect(),
        normals: vec![Vec3::Y; k.p.len()],
        uvs: vec![[0.0; 2]; k.p.len()],
        points: (0..k.p.len() as u32).collect(),
        indices: k.d.iter().flatten().copied().collect(),
    };
    let mut o = geom::simplify::Options::new(0);
    o.max_error = fehler;
    o.max_distance = weit;
    o.lock_border = fest;
    o.border_distance = fuge;
    let am_rand: Vec<bool> = if seite > 0.0 { k.p.iter().map(|p| [p[0], p[2]].iter().any(|v| *v == 0.0 || *v == seite)).collect() } else { Vec::new() };
    let Ok(s) = geom::simplify::simplify_fixed(&mesh, &o, &am_rand) else { return k.clone() };
    let mut out = Koerper { teil: k.teil, p: s.mesh.positions.iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect(), d: s.mesh.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(), ..Koerper::default() };
    out.messen();
    out
}

/// only the points its triangles use
fn aufraeumen(k: &mut Koerper) {
    let mut neu = vec![u32::MAX; k.p.len()];
    let mut p = Vec::new();
    for t in &mut k.d {
        for i in t.iter_mut() {
            if neu[*i as usize] == u32::MAX {
                neu[*i as usize] = p.len() as u32;
                p.push(k.p[*i as usize]);
            }
            *i = neu[*i as usize];
        }
    }
    k.p = p;
    k.messen();
}

fn baum_aus(ks: &[(u32, Arc<Koerper>)]) -> Baum {
    let mut d = Vec::new();
    for (_, k) in ks {
        d.extend((0..k.d.len()).map(|t| k.dreieck(t)));
    }
    Baum::neu(&d)
}

/// how near to larger ones a body lies on them
fn wie_weit(k: &Koerper, g: &Grob, m: &Masse, grund: &Grund) -> f32 {
    if grund.ueber(k.lo, k.hi) > g.ab { g.auf.max(m.auf) } else { m.auf }
}

/// the shell of the parts on their ground (see the module header; Grund::default(): at 0)
pub fn huelle(teile: &[Teil], m: &Masse, grund: &Grund) -> Huelle {
    let grund = Arc::new(grund.clone());
    let t0 = plat::time_us();
    let mut alle = zerlegen(teile);
    let masse = *m;
    // ---- parts of many bodies that are one thing: what stands for them comes after the others
    let mut ersetzt = vec![false; alle.len()];
    let mut neu = Vec::new();
    let mut von = 0;
    while von < alle.len() {
        let bis = von + alle[von..].iter().take_while(|k| k.teil == alle[von].teil).count();
        if let Some(k) = ersatz(alle[von].teil, &alle[von..bis]) {
            ersetzt[von..bis].fill(true);
            neu.push(k);
        }
        von = bis;
    }
    let ganze = neu.len();
    alle.extend(neu);
    ersetzt.resize(alle.len(), false);
    let grob: Arc<Vec<Grob>> = Arc::new(teile.iter().map(|t| t.grob).collect());
    // ---- 1 and 2: from the largest to the smallest, in rounds of half the area
    let mut ord: Vec<u32> = (0..alle.len() as u32).filter(|&i| !ersetzt[i as usize]).collect();
    ord.sort_by(|&a, &b| alle[b as usize].flaeche.total_cmp(&alle[a as usize].flaeche).then(a.cmp(&b)));
    let (mut auf, mut klein) = (0usize, 0usize);
    let mut da: Vec<(u32, Arc<Koerper>)> = Vec::new();
    let alle = Arc::new(alle);
    let mut von = 0;
    let mut grenze = 32.0f32;
    while von < ord.len() {
        let mut bis = von;
        while bis < ord.len() && (alle[ord[bis] as usize].flaeche >= grenze || grenze < 0.02) {
            bis += 1;
        }
        grenze *= 0.5;
        let bleibt = |i: u32| {
            let (k, g) = (&alle[i as usize], &teile[alle[i as usize].teil as usize].grob);
            k.groesse() >= if grund.ueber(k.lo, k.hi) > g.ab { g.kleinst.max(m.kleinst) } else { m.kleinst }
        };
        let runde: Vec<u32> = ord[von..bis].iter().copied().filter(|&i| bleibt(i)).collect();
        klein += bis - von - runde.len();
        von = bis;
        if runde.is_empty() {
            continue;
        }
        let baum = baum_aus(&da);
        let (a, r) = (alle.clone(), Arc::new(runde));
        let (r2, n) = (r.clone(), r.len());
        let (g2, gr) = (grob.clone(), grund.clone());
        let gemacht = auf_allen_kernen(n, move |x| {
            let k = &a[r2[x] as usize];
            let g = &g2[k.teil as usize];
            if liegt_auf(k, &baum, wie_weit(k, g, &masse, &gr)) {
                return None;
            }
            let mut k = k.clone();
            fuellen(&mut k, &masse, &gr);
            Some(Arc::new(k))
        });
        let erst = da.len();
        for (x, g) in gemacht.into_iter().enumerate() {
            let k = &alle[r[x] as usize];
            match g {
                // (the larger ones of this round come first)
                Some(g) if !liegt_auf_runde(k, &da, erst, wie_weit(k, &grob[k.teil as usize], &masse, &grund)) => da.push((r[x], g)),
                _ => auf += 1,
            }
        }
    }
    // ---- 3: what nobody sees, 4: simplified
    let t1 = plat::time_us();
    let richt = richtungen(64);
    let baum = baum_aus(&da);
    let n = da.len();
    let fertig = auf_allen_kernen(n, move |x| {
        let (i, k) = &da[x];
        let vor = k.d.len();
        let mut k = (**k).clone();
        let boden = grob[k.teil as usize].boden;
        let auf = |t: &Dreieck| eins(kreuz(sub(t[1], t[0]), sub(t[2], t[0])))[1] > 0.7;
        let g: Vec<bool> = (0..k.d.len()).map(|t| k.dreieck(t)).map(|t| boden && auf(&t) || gesehen(&t, &baum, &richt, masse.frei, &grund)).collect();
        let mut s = g.iter();
        k.d.retain(|_| *s.next().unwrap_or(&true));
        let weg = vor - k.d.len();
        if k.d.is_empty() {
            return (*i, None, weg);
        }
        aufraeumen(&mut k);
        // (a thin body keeps its thickness: a lamp post does not become a blade)
        let g = &grob[k.teil as usize];
        let (fehler, weit) = if g.immer || grund.ueber(k.lo, k.hi) > g.ab { (g.fehler, g.weit) } else { (masse.fehler, masse.weit) };
        let d = weit.min((k.dick as f64 / 4.0).max(0.004));
        let mut k = vereinfachen(&k, fehler.min(d), d, masse.seite, masse.fuge);
        aufraeumen(&mut k);
        (*i, (!k.d.is_empty()).then_some(k), weg)
    });
    let mut h = Huelle { alle: Vec::new(), huelle: Vec::new(), verdeckt: 0, liegt_auf: auf, zu_klein: klein, ganze, zeiten: [(t1 - t0) as f64 / 1e6, (plat::time_us() - t1) as f64 / 1e6] };
    for (i, k, weg) in fertig {
        h.verdeckt += weg;
        h.huelle.extend(k.map(|k| (i, k)));
    }
    h.alle = Arc::try_unwrap(alle).unwrap_or_else(|a| a.to_vec());
    h
}
