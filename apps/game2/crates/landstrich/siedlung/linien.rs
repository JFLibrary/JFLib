//! A plane graph of lines (streets, banks, tracks, the town's edge) and the faces between them.

use super::geo::*;
use crate::noise::floor_i;
use crate::typen::P;
use alloc::vec;
use alloc::vec::Vec;

/// squares with the numbers of what touches them
#[derive(Clone, Debug, Default)]
pub struct Raster {
    n: i32,
    r: f32,
    je: f32,
    v: Vec<Vec<u32>>,
}

impl Raster {
    pub fn neu(r: f32, je: f32) -> Raster {
        let n = (2.0 * r / je) as i32 + 2;
        Raster { n, r, je, v: vec![Vec::new(); (n * n) as usize] }
    }

    pub fn leeren(&mut self) {
        for v in &mut self.v {
            v.clear();
        }
    }

    fn i(&self, v: f32) -> i32 {
        floor_i((v + self.r) / self.je).clamp(0, self.n - 1)
    }

    pub fn ein(&mut self, k: [f32; 4], nr: u32) {
        for b in self.i(k[1])..=self.i(k[3]) {
            for a in self.i(k[0])..=self.i(k[2]) {
                self.v[(b * self.n + a) as usize].push(nr);
            }
        }
    }

    /// f(number) for everything in the squares a box touches (some of them more than once) until it says true
    #[inline]
    pub fn irgend(&self, k: [f32; 4], mut f: impl FnMut(u32) -> bool) -> bool {
        for b in self.i(k[1])..=self.i(k[3]) {
            for a in self.i(k[0])..=self.i(k[2]) {
                for &n in &self.v[(b * self.n + a) as usize] {
                    if f(n) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn um(a: P, b: P, r: f32) -> [f32; 4] {
    [a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r]
}

/// a face: its corners (positive), the kind of line each edge lies on
#[derive(Clone, Debug, Default)]
pub struct Block {
    pub p: Vec<P>,
    pub k: Vec<u16>,
}

impl Block {
    /// without edges of no length and without corners on a straight line
    pub fn putzen(&mut self) {
        let mut i = 0;
        while i < self.p.len() && self.p.len() > 3 {
            let n = self.p.len();
            if abstand2(self.p[i], self.p[(i + 1) % n]) < 0.09 {
                self.p.remove((i + 1) % n);
                self.k.remove(i);
                if i >= self.p.len() {
                    i = self.p.len() - 1;
                }
            } else {
                i += 1;
            }
        }
        // (a corner that only goes a step back is none)
        let mut i = 0;
        while i < self.p.len() && self.p.len() > 3 {
            let n = self.p.len();
            let vor = (i + n - 1) % n;
            let (a, b) = (minus(self.p[i], self.p[vor]), minus(self.p[(i + 1) % n], self.p[i]));
            let (la, lb) = (laenge(a), laenge(b));
            if la.min(lb) < 2.6 && skalar(a, b) < -0.4 * la * lb {
                if lb > la {
                    self.k[vor] = self.k[i];
                }
                self.p.remove(i);
                self.k.remove(i);
                i = i.saturating_sub(2);
            } else {
                i += 1;
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Kante {
    pub a: u32,
    pub b: u32,
    pub typ: u16,
}

/// a line with its corners round where `rund` allows it
fn runden(l: &[P], rund: &[bool]) -> Vec<P> {
    // ---- what lies on the way between two others anyway is no corner, it only makes the bend beside it tight
    let mut kurz: Vec<(P, bool)> = Vec::with_capacity(l.len());
    for i in 0..l.len() {
        if rund[i] && i + 1 < l.len() && kurz.last().is_some_and(|v| lot(l[i], v.0, l[i + 1]).0 < 0.2 * 0.2) {
            continue;
        }
        kurz.push((l[i], rund[i]));
    }
    let (l, rund): (Vec<P>, Vec<bool>) = kurz.into_iter().unzip();
    // (how much of a leg a bend may take: half of it, if there is another one at its end; else all but the mouth of the junction there)
    let darf = |i: usize, leg: f32| if i > 0 && i + 1 < rund.len() && rund[i] { 0.45 * leg } else { (0.45 * leg).max(leg - 12.0) };
    let n = l.len();
    let mut out = Vec::with_capacity(2 * n);
    for i in 0..n {
        if i == 0 || i + 1 == n || !rund[i] {
            out.push(l[i]);
            continue;
        }
        let (a, b) = (minus(l[i - 1], l[i]), minus(l[i + 1], l[i]));
        let (la, lb) = (laenge(a), laenge(b));
        let c = skalar(einheit(a), einheit(b));
        // (straight on: -1)
        if !(-0.985..0.5).contains(&c) || la < 3.0 || lb < 3.0 {
            out.push(l[i]);
            continue;
        }
        // (the sharper it bends the longer the bend)
        let s = darf(i - 1, la).min(darf(i + 1, lb)).min(if c > -0.8 { 15.0 } else { 9.0 });
        let (p, q) = (hin(l[i], a, s / la), hin(l[i], b, s / lb));
        let z = if c > -0.8 { 6 } else { 3 };
        out.extend((0..=z).map(|k| { let t = k as f32 / z as f32; mi(mi(p, l[i], t), mi(l[i], q, t), t) }));
    }
    out
}

/// a face that goes to the end of a street and back: its two sides there a hand apart, so that it is a plain polygon
fn oeffnen(b: &Block, stich: &[bool]) -> Block {
    let n = b.p.len();
    let mut out = Block::default();
    for i in 0..n {
        let vor = (i + n - 1) % n;
        let (p, a, e) = (b.p[i], b.p[vor], b.p[(i + 1) % n]);
        if !stich[i] && !stich[vor] {
            out.p.push(p);
            out.k.push(b.k[i]);
            continue;
        }
        let (d0, d1) = (einheit(minus(p, a)), einheit(minus(e, p)));
        if abstand2(a, e) < 1e-4 {
            // (the tip)
            out.p.push(hin(p, innen(d0), 0.25));
            out.k.push(b.k[i]);
            out.p.push(hin(p, innen(d1), 0.25));
            out.k.push(b.k[i]);
        } else {
            let m = plus(innen(d0), innen(d1));
            let l = laenge(m).max(0.35);
            out.p.push(hin(p, m, 0.5 / (l * l)));
            out.k.push(b.k[i]);
        }
    }
    out
}

/// nearer than this two corners are one
const FANG: f32 = 0.8;

pub struct Netz {
    pub p: Vec<P>,
    pub k: Vec<Kante>,
    /// the edges at each corner
    an: Vec<Vec<u32>>,
    kz: Raster,
    pz: Raster,
}

impl Netz {
    pub fn neu(r: f32) -> Netz {
        Netz { p: Vec::new(), k: Vec::new(), an: Vec::new(), kz: Raster::neu(r, 40.0), pz: Raster::neu(r, 40.0) }
    }

    fn punkt(&mut self, p: P) -> u32 {
        self.p.push(p);
        self.an.push(Vec::new());
        let n = self.p.len() as u32 - 1;
        self.pz.ein([p.0, p.1, p.0, p.1], n);
        n
    }

    fn neue_kante(&mut self, a: u32, b: u32, typ: u16) {
        if a == b {
            return;
        }
        let (pa, pb) = (self.p[a as usize], self.p[b as usize]);
        let da = self.an[a as usize].iter().copied().find(|&e| { let k = &self.k[e as usize]; (k.a == a && k.b == b) || (k.a == b && k.b == a) });
        if let Some(e) = da {
            let k = &mut self.k[e as usize];
            k.typ = k.typ.min(typ);
            return;
        }
        self.k.push(Kante { a, b, typ });
        for i in [a, b] {
            self.an[i as usize].push(self.k.len() as u32 - 1);
        }
        self.kz.ein(um(pa, pb, 0.2), self.k.len() as u32 - 1);
    }

    pub fn teilen(&mut self, e: u32, p: P) -> u32 {
        let n = self.punkt(p);
        self.teilen_an(e, n);
        n
    }

    fn teilen_an(&mut self, e: u32, n: u32) {
        let k = self.k[e as usize];
        if k.a == n || k.b == n {
            return;
        }
        let p = self.p[n as usize];
        self.k[e as usize].b = n;
        self.k.push(Kante { a: n, b: k.b, typ: k.typ });
        let neu = self.k.len() as u32 - 1;
        self.an[n as usize].extend([e, neu]);
        for x in self.an[k.b as usize].iter_mut().filter(|x| **x == e) {
            *x = neu;
        }
        self.kz.ein(um(p, self.p[k.b as usize], 0.2), self.k.len() as u32 - 1);
    }

    /// the corner at p: one that is there, one on an edge, a new one
    pub fn ecke(&mut self, p: P) -> u32 {
        let mut best = (FANG * FANG, u32::MAX);
        self.pz.irgend(um(p, p, FANG), |n| {
            let d = abstand2(self.p[n as usize], p);
            if d < best.0 {
                best = (d, n);
            }
            false
        });
        if best.1 != u32::MAX {
            return best.1;
        }
        let mut best = (0.5 * 0.5, u32::MAX, 0.0);
        self.kz.irgend(um(p, p, 0.6), |e| {
            let k = &self.k[e as usize];
            let (d, t) = lot(p, self.p[k.a as usize], self.p[k.b as usize]);
            if d < best.0 {
                best = (d, e, t);
            }
            false
        });
        if best.1 != u32::MAX {
            let k = self.k[best.1 as usize];
            let q = mi(self.p[k.a as usize], self.p[k.b as usize], best.2);
            return self.teilen(best.1, q);
        }
        self.punkt(p)
    }

    /// a straight piece, cut where it crosses what is there
    fn stueck(&mut self, a: u32, b: u32, typ: u16) {
        let (pa, pb) = (self.p[a as usize], self.p[b as usize]);
        let l = abstand(pa, pb);
        if a == b || l < 0.05 {
            return;
        }
        let kasten = um(pa, pb, 0.6);
        let mut auf: Vec<(f32, u32)> = Vec::new();
        self.pz.irgend(kasten, |n| {
            if n != a && n != b {
                let (d, t) = lot(self.p[n as usize], pa, pb);
                if d < 0.25 && t > 0.0 && t < 1.0 {
                    auf.push((t, n));
                }
            }
            false
        });
        let mut quer: Vec<(u32, f32, P)> = Vec::new();
        self.kz.irgend(kasten, |e| {
            let k = &self.k[e as usize];
            if k.a == a || k.b == a || k.a == b || k.b == b {
                return false;
            }
            let (pc, pd) = (self.p[k.a as usize], self.p[k.b as usize]);
            // (of two in one line the numbers say nothing: both must be there)
            if let Some((t, u)) = schnitt(pa, pb, pc, pd).filter(|q| abstand2(mi(pa, pb, q.0), mi(pc, pd, q.1)) < 0.04) {
                let lk = abstand(pc, pd);
                let s = mi(pa, pb, t);
                if u * lk < FANG {
                    auf.push((t, k.a));
                } else if (1.0 - u) * lk < FANG {
                    auf.push((t, k.b));
                } else if !quer.iter().any(|q| q.0 == e) {
                    quer.push((e, t, s));
                }
            }
            false
        });
        for (e, t, s) in quer {
            // (a corner that is there takes it, so that three lines through one place have one corner)
            let da = self.ecken_nah(s, 0.35).into_iter().find(|&n| n != a && n != b);
            let n = match da { Some(n) => { self.teilen_an(e, n); n } None => self.teilen(e, s) };
            auf.push((t, n));
        }
        auf.sort_unstable_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        let mut vor = a;
        for (_, n) in auf {
            if n != vor && n != a && n != b {
                self.neue_kante(vor, n, typ);
                vor = n;
            }
        }
        self.neue_kante(vor, b, typ);
    }

    pub fn legen(&mut self, linie: &[P], typ: u16) {
        let mut vor = None;
        for &p in linie {
            let n = self.ecke(p);
            if let Some(v) = vor {
                self.stueck(v, n, typ);
            }
            vor = Some(n);
        }
    }

    /// the edges at every corner, by their angle
    fn stern(&self) -> Vec<Vec<(f32, u32, u32)>> {
        let mut v: Vec<Vec<(f32, u32, u32)>> = vec![Vec::new(); self.p.len()];
        for (e, k) in self.k.iter().enumerate() {
            for (a, b) in [(k.a, k.b), (k.b, k.a)] {
                let d = minus(self.p[b as usize], self.p[a as usize]);
                // (grows with the angle, 0 .. 4)
                let s = d.0.abs() + d.1.abs();
                let w = if s == 0.0 { 0.0 } else if d.1 >= 0.0 { if d.0 >= 0.0 { d.1 / s } else { 1.0 - d.0 / s } } else if d.0 < 0.0 { 2.0 - d.1 / s } else { 3.0 + d.0 / s };
                v[a as usize].push((w, b, e as u32));
            }
        }
        for s in &mut v {
            s.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        }
        v
    }

    /// which piece each corner belongs to
    pub fn teile(&self) -> Vec<u32> {
        self.gruppen(u16::MAX)
    }

    /// the same by the edges of kinds below `bis` alone
    pub fn gruppen(&self, bis: u16) -> Vec<u32> {
        let mut v: Vec<u32> = (0..self.p.len() as u32).collect();
        fn wurzel(v: &mut [u32], mut i: u32) -> u32 {
            while v[i as usize] != i {
                v[i as usize] = v[v[i as usize] as usize];
                i = v[i as usize];
            }
            i
        }
        for k in self.k.iter().filter(|k| k.typ < bis) {
            let (a, b) = (wurzel(&mut v, k.a), wurzel(&mut v, k.b));
            if a != b {
                v[a.max(b) as usize] = a.min(b);
            }
        }
        for i in 0..v.len() as u32 {
            let w = wurzel(&mut v, i);
            v[i as usize] = w;
        }
        v
    }

    /// Lines that were moved (rounded, led aside) may lie across others now: each such place becomes a corner of both, or the faces round it run into each other.
    /// -> how many there were
    pub fn verknoten(&mut self) -> u32 {
        // (where they lie now)
        self.kz.v.iter_mut().for_each(Vec::clear);
        for e in 0..self.k.len() {
            let k = self.k[e];
            self.kz.ein(um(self.p[k.a as usize], self.p[k.b as usize], 0.2), e as u32);
        }
        let mut zahl = 0;
        let mut e = 0;
        while e < self.k.len() {
            let k = self.k[e];
            let (a, b) = (self.p[k.a as usize], self.p[k.b as usize]);
            let mut quer: Option<(f32, u32, P)> = None;
            self.kz.irgend(um(a, b, 0.2), |x| {
                let q = &self.k[x as usize];
                if x as usize == e || [q.a, q.b].iter().any(|n| *n == k.a || *n == k.b) {
                    return false;
                }
                let (c, d) = (self.p[q.a as usize], self.p[q.b as usize]);
                if let Some((t, _)) = schnitt(a, b, c, d).filter(|s| abstand2(mi(a, b, s.0), mi(c, d, s.1)) < 0.04) && quer.is_none_or(|v| t < v.0) {
                    quer = Some((t, x, mi(a, b, t)));
                }
                false
            });
            let Some((_, x, s)) = quer else {
                e += 1;
                continue;
            };
            zahl += 1;
            // (a corner of one of them lies there already)
            let q = self.k[x as usize];
            let da = [k.a, k.b, q.a, q.b].into_iter().find(|n| abstand2(self.p[*n as usize], s) < 0.05 * 0.05);
            let n = da.unwrap_or_else(|| self.punkt(s));
            self.teilen_an(e as u32, n);
            self.teilen_an(x, n);
            if zahl > 4000 {
                break;
            }
        }
        zahl
    }

    /// a boundary of this kind that ends a few steps before another line goes on to it: else what it bounds is no face of its own
    pub fn schliessen(&mut self, typ: u16, weit: f32) {
        for i in 0..self.p.len() as u32 {
            let [e] = self.an[i as usize][..] else { continue };
            if self.k[e as usize].typ != typ {
                continue;
            }
            let p = self.p[i as usize];
            let mut best = (weit * weit, u32::MAX, 0.0);
            self.kz.irgend(um(p, p, weit), |x| {
                let k = &self.k[x as usize];
                let (d, t) = lot(p, self.p[k.a as usize], self.p[k.b as usize]);
                if x != e && d < best.0 {
                    best = (d, x, t);
                }
                false
            });
            if best.1 == u32::MAX {
                continue;
            }
            let k = self.k[best.1 as usize];
            let (a, b) = (self.p[k.a as usize], self.p[k.b as usize]);
            let l = abstand(a, b);
            let n = if best.2 * l < FANG { k.a } else if (1.0 - best.2) * l < FANG { k.b } else { self.teilen(best.1, mi(a, b, best.2)) };
            self.neue_kante(i, n, typ);
        }
    }

    /// what hangs loose inside a face is tied to the rest on two sides (a lake's shore: paths lead to it)
    pub fn verbinden(&mut self, typ: u16, weit: f32, u: P) {
        for _ in 0..12 {
            let t = self.teile();
            // (the piece with the leftmost corner is the outer one)
            let Some(aussen) = (0..self.p.len()).filter(|&i| self.k.iter().any(|k| k.a as usize == i || k.b as usize == i)).min_by(|&a, &b| self.p[a].0.total_cmp(&self.p[b].0)).map(|i| t[i]) else { return };
            let Some(lose) = self.k.iter().map(|k| t[k.a as usize]).find(|&x| x != aussen) else { return };
            for s in [1.0f32, -1.0] {
                let Some(n) = (0..t.len()).filter(|&i| t[i] == lose).max_by(|&a, &b| (s * skalar(self.p[a], u)).total_cmp(&(s * skalar(self.p[b], u)))) else { return };
                let p = self.p[n];
                let e = hin(p, u, s * weit);
                let mut best = 1.0f32;
                for k in &self.k {
                    if t.get(k.a as usize).is_none_or(|x| *x != lose) && let Some((u, _)) = schnitt(p, e, self.p[k.a as usize], self.p[k.b as usize]) {
                        best = best.min(u);
                    }
                }
                if best < 1.0 {
                    let q = mi(p, e, best);
                    self.legen(&[p, q], typ);
                }
            }
        }
    }

    /// the faces, and the edges that end nowhere: they bound none, or (`stiche`) a face goes round each as round a thin notch
    pub fn flaechen(&self, stiche: bool) -> (Vec<Block>, Vec<u32>) {
        let mut grad = vec![0u32; self.p.len()];
        for k in &self.k {
            grad[k.a as usize] += 1;
            grad[k.b as usize] += 1;
        }
        let mut lose = vec![false; self.k.len()];
        let mut stern = self.stern();
        let mut stapel: Vec<u32> = (0..self.p.len() as u32).filter(|&i| grad[i as usize] == 1).collect();
        while let Some(i) = stapel.pop() {
            let Some(&(_, b, e)) = stern[i as usize].iter().find(|q| !lose[q.2 as usize]) else { continue };
            lose[e as usize] = true;
            grad[i as usize] -= 1;
            grad[b as usize] -= 1;
            if grad[b as usize] == 1 {
                stapel.push(b);
            }
        }
        if !stiche {
            for s in &mut stern {
                s.retain(|q| !lose[q.2 as usize]);
            }
        }
        let mut getan = vec![[false; 2]; self.k.len()];
        let mut out = Vec::new();
        for e in 0..self.k.len() {
            if lose[e] && !stiche {
                continue;
            }
            for r in 0..2 {
                if getan[e][r] {
                    continue;
                }
                let k = self.k[e];
                let (start, mut nach) = if r == 0 { (k.a, k.b) } else { (k.b, k.a) };
                let (mut von, mut kante) = (start, e as u32);
                let mut bl = Block::default();
                let mut am_stich: Vec<bool> = Vec::new();
                loop {
                    let seite = usize::from(self.k[kante as usize].a != von);
                    if getan[kante as usize][seite] {
                        break;
                    }
                    getan[kante as usize][seite] = true;
                    bl.p.push(self.p[von as usize]);
                    bl.k.push(self.k[kante as usize].typ);
                    am_stich.push(lose[kante as usize]);
                    let s = &stern[nach as usize];
                    let i = s.iter().position(|q| q.2 == kante).unwrap_or(0);
                    let w = s[(i + s.len() - 1) % s.len()];
                    (von, nach, kante) = (nach, w.1, w.2);
                }
                if am_stich.iter().any(|x| *x) {
                    bl = oeffnen(&bl, &am_stich);
                }
                if bl.p.len() >= 3 && inhalt(&bl.p) > 20.0 {
                    out.push(bl);
                }
            }
        }
        (out, (0..self.k.len() as u32).filter(|&e| lose[e as usize]).collect())
    }

    /// takes away what leads nowhere: loose ends whose tip `gut` does not want
    pub fn stutzen(&mut self, gut: &dyn Fn(P) -> bool) {
        let mut grad = vec![0u32; self.p.len()];
        for k in &self.k {
            grad[k.a as usize] += 1;
            grad[k.b as usize] += 1;
        }
        loop {
            let mut etwas = false;
            for k in &mut self.k {
                if k.a == k.b {
                    continue;
                }
                for (x, y) in [(k.a, k.b), (k.b, k.a)] {
                    if grad[x as usize] == 1 && !gut(self.p[x as usize]) {
                        grad[x as usize] = 0;
                        grad[y as usize] -= 1;
                        (k.a, k.b) = (0, 0);
                        etwas = true;
                        break;
                    }
                }
            }
            if !etwas {
                break;
            }
        }
        let weg: Vec<bool> = self.k.iter().map(|k| k.a == k.b).collect();
        self.ohne(&weg);
    }

    /// Two junctions with only some steps between them are one (where three lines cross in nearly the same place): the one with fewer ways goes into the
    /// other; a corner of a kind that `bleibt` says stays where it is
    pub fn verschmelzen(&mut self, weit: f32, bleibt: &dyn Fn(u16) -> bool) {
        self.verschmelzen_bei(weit, bleibt, &|_| false, &|_| true);
    }

    /// the same, only for ways whose middle lies where `wo` says; corners that `steht` says stay too
    pub fn verschmelzen_bei(&mut self, weit: f32, bleibt: &dyn Fn(u16) -> bool, steht: &dyn Fn(P) -> bool, wo: &dyn Fn(P) -> bool) {
        let mut kurz: Vec<(f32, u32)> = (0..self.k.len() as u32).filter(|&e| self.k[e as usize].typ < super::strassen::KEINE).map(|e| { let k = &self.k[e as usize]; (abstand(self.p[k.a as usize], self.p[k.b as usize]), e) }).filter(|k| k.0 < weit && wo({ let k = &self.k[k.1 as usize]; mi(self.p[k.a as usize], self.p[k.b as usize], 0.5) })).collect();
        kurz.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut weg = alloc::vec![false; self.k.len()];
        let mut etwas = false;
        for (_, e) in kurz {
            let Kante { a, b, .. } = self.k[e as usize];
            if weg[e as usize] || a == b {
                continue;
            }
            let da: [Vec<u32>; 2] = [a, b].map(|n| (0..self.an[n as usize].len()).map(|i| self.an[n as usize][i]).filter(|&x| x != e && !weg[x as usize]).collect());
            let fest = [0, 1].map(|i| da[i].iter().any(|&x| bleibt(self.k[x as usize].typ)) || steht(self.p[[a, b][i] as usize]));
            let strassen = [0, 1].map(|i| da[i].iter().filter(|&&x| self.k[x as usize].typ < super::strassen::KEIN_WEG).count());
            if strassen[0] < 2 || strassen[1] < 2 || fest[0] && fest[1] {
                continue;
            }
            // (`i` goes)
            let i = if fest[0] != fest[1] { usize::from(fest[0]) } else { usize::from(strassen[1] <= strassen[0]) };
            let (n, ziel) = if i == 0 { (a, b) } else { (b, a) };
            weg[e as usize] = true;
            etwas = true;
            for &x in &da[i] {
                let anderer = self.gegen(x, n);
                if let Some(&y) = da[1 - i].iter().find(|&&y| self.gegen(y, ziel) == anderer) {
                    // (both led to the same corner)
                    let t = self.k[x as usize].typ;
                    let y = &mut self.k[y as usize];
                    y.typ = y.typ.min(t);
                    weg[x as usize] = true;
                    continue;
                }
                let k = &mut self.k[x as usize];
                if k.a == n { k.a = ziel } else { k.b = ziel }
                self.an[ziel as usize].push(x);
            }
            self.an[n as usize].clear();
        }
        if etwas {
            self.ohne(&weg);
        }
    }

    /// Two junctions of streets hardly a step (`weit`) apart are one: the corner goes at which only one other street ends, and what else ends
    /// there comes along.  `strasse`: which kinds are streets (a street goes on where two of one kind meet: no junction); `steht`: corners that stay
    pub fn ohne_tritte(&mut self, weit: f32, strasse: &dyn Fn(u16) -> bool, steht: &dyn Fn(P) -> bool) {
        let mut weg = alloc::vec![false; self.k.len()];
        for e in 0..self.k.len() {
            let Kante { a, b, typ } = self.k[e];
            if weg[e] || a == b || !strasse(typ) || abstand(self.p[a as usize], self.p[b as usize]) > weit {
                continue;
            }
            // (the other streets at either end)
            let da = [a, b].map(|n| self.an[n as usize].iter().copied().filter(|&x| x as usize != e && !weg[x as usize] && strasse(self.k[x as usize].typ)).collect::<Vec<u32>>());
            if da.iter().any(|d| d.is_empty() || d.len() == 1 && self.k[d[0] as usize].typ == typ) {
                continue;
            }
            let Some(i) = (0..2).find(|&i| da[i].len() == 1 && !steht(self.p[[a, b][i] as usize])) else { continue };
            let (n, ziel) = if i == 0 { (a, b) } else { (b, a) };
            weg[e] = true;
            for x in core::mem::take(&mut self.an[n as usize]) {
                if weg[x as usize] {
                    continue;
                }
                if self.gegen(x, n) == ziel {
                    weg[x as usize] = true;
                    continue;
                }
                let k = &mut self.k[x as usize];
                if k.a == n { k.a = ziel } else { k.b = ziel }
                self.an[ziel as usize].push(x);
            }
        }
        if weg.contains(&true) {
            self.ohne(&weg);
        }
    }

    /// without some of its edges (their corners stay)
    pub fn ohne(&mut self, weg: &[bool]) {
        let mut i = 0;
        self.k.retain(|_| { i += 1; !weg[i - 1] });
        self.kz.leeren();
        for v in &mut self.an {
            v.clear();
        }
        for (e, k) in self.k.iter().enumerate() {
            self.kz.ein(um(self.p[k.a as usize], self.p[k.b as usize], 0.2), e as u32);
            self.an[k.a as usize].push(e as u32);
            self.an[k.b as usize].push(e as u32);
        }
    }

    /// every edge in the squares round a piece from a to b (some more than once)
    pub fn kanten_um(&self, a: P, b: P, weit: f32, f: &mut dyn FnMut(u32)) {
        self.kz.irgend(um(a, b, weit), |e| { f(e); false });
    }

    /// a corner of its own, whatever lies near it
    pub fn neue_ecke(&mut self, p: P) -> u32 {
        self.punkt(p)
    }

    /// some edges give way to others: those are no more than a corner on themselves until `aufraeumen`
    pub fn ersetzen(&mut self, fort: &[u32], neu: &[Kante]) {
        for &e in fort {
            let k = self.k[e as usize];
            for n in [k.a, k.b] {
                self.an[n as usize].retain(|x| *x != e);
            }
            (self.k[e as usize].a, self.k[e as usize].b) = (0, 0);
        }
        for k in neu {
            self.neue_kante(k.a, k.b, k.typ);
        }
    }

    /// without the edges that are none any more, everything found again where it lies now
    pub fn aufraeumen(&mut self) {
        let weg: Vec<bool> = self.k.iter().map(|k| k.a == k.b).collect();
        self.ohne(&weg);
        self.pz.leeren();
        for (n, p) in self.p.iter().enumerate().filter(|p| !self.an[p.0].is_empty()) {
            self.pz.ein([p.0, p.1, p.0, p.1], n as u32);
        }
    }

    /// the edges of kinds below `bis` at a corner
    pub fn an(&self, n: u32, bis: u16) -> impl Iterator<Item = u32> + '_ {
        self.an[n as usize].iter().copied().filter(move |&e| self.k[e as usize].typ < bis)
    }

    pub fn grad(&self, n: u32, bis: u16) -> usize {
        self.an(n, bis).count()
    }

    /// the other end of an edge
    pub fn gegen(&self, e: u32, n: u32) -> u32 {
        let k = &self.k[e as usize];
        if k.a == n { k.b } else { k.a }
    }

    /// the nearest edge of a kind below `bis` within `weit`: (how far, which, the share of the way along it)
    pub fn nah(&self, p: P, weit: f32, bis: u16) -> Option<(f32, u32, f32)> {
        let mut best = (weit * weit, u32::MAX, 0.0);
        self.kz.irgend(um(p, p, weit), |e| {
            let k = &self.k[e as usize];
            if k.typ < bis {
                let (d, t) = lot(p, self.p[k.a as usize], self.p[k.b as usize]);
                if d < best.0 {
                    best = (d, e, t);
                }
            }
            false
        });
        (best.1 != u32::MAX).then(|| (crate::noise::sqrt_fast(best.0), best.1, best.2))
    }

    /// the corners within `weit` of p
    pub fn ecken_nah(&self, p: P, weit: f32) -> Vec<u32> {
        let mut v = Vec::new();
        self.pz.irgend(um(p, p, weit), |n| {
            if abstand2(self.p[n as usize], p) < weit * weit {
                v.push(n);
            }
            false
        });
        v.sort_unstable();
        v.dedup();
        v
    }

    /// from a place on an edge (its share t) s metres on along the way it belongs to (s < 0: the other way), as far as nothing joins it: where that
    /// is, which way the edge runs there
    pub fn wandern(&self, e: u32, t: f32, s: f32, bis: u16) -> Option<(P, P)> {
        let (mut e, mut rest) = (e, s.abs());
        let k = &self.k[e as usize];
        let mut nach = if s < 0.0 { k.a } else { k.b };
        let mut ort = mi(self.p[k.a as usize], self.p[k.b as usize], t);
        for _ in 0..200 {
            let ziel = self.p[nach as usize];
            let l = abstand(ort, ziel);
            if rest <= l {
                let d = einheit(minus(ziel, self.p[self.gegen(e, nach) as usize]));
                return Some((hin(ort, d, rest), d));
            }
            if self.grad(nach, bis) != 2 {
                return None;
            }
            rest -= l;
            ort = ziel;
            e = self.an(nach, bis).find(|&x| x != e)?;
            nach = self.gegen(e, nach);
        }
        None
    }

    /// the shortest way from corner a to corner b along the ways (kinds below KEIN_WEG), each metre as dear as `kosten` says: its edges
    pub fn weg(&self, a: u32, b: u32, kosten: &dyn Fn(&Kante) -> f32) -> Vec<u32> {
        use alloc::collections::BinaryHeap;
        use core::cmp::Reverse;
        let mut wert = vec![f32::MAX; self.p.len()];
        let mut von = vec![u32::MAX; self.p.len()];
        let mut heap = BinaryHeap::new();
        wert[a as usize] = 0.0;
        heap.push(Reverse((0u32, a)));
        while let Some(Reverse((w, n))) = heap.pop() {
            if n == b {
                break;
            }
            if w > (16.0 * wert[n as usize]) as u32 + 1 {
                continue;
            }
            for e in self.an(n, super::strassen::KEIN_WEG) {
                let m = self.gegen(e, n);
                let v = wert[n as usize] + abstand(self.p[n as usize], self.p[m as usize]) * kosten(&self.k[e as usize]);
                if v < wert[m as usize] {
                    wert[m as usize] = v;
                    von[m as usize] = e;
                    heap.push(Reverse(((16.0 * v) as u32, m)));
                }
            }
        }
        let mut out = Vec::new();
        let mut n = b;
        while n != a && von[n as usize] != u32::MAX {
            let e = von[n as usize];
            out.push(e);
            n = self.gegen(e, n);
        }
        out
    }

    /// where a piece from a to b first crosses an edge of a kind below `bis`: (its share, the place, which edge)
    pub fn kreuzt(&self, a: P, b: P, bis: u16) -> Option<(f32, P, u32)> {
        let mut best = (2.0f32, (0.0, 0.0), u32::MAX);
        self.kz.irgend(um(a, b, 0.5), |e| {
            let k = &self.k[e as usize];
            if k.typ < bis && let Some((t, _)) = schnitt(a, b, self.p[k.a as usize], self.p[k.b as usize]) && t < best.0 {
                best = (t, mi(a, b, t), e);
            }
            false
        });
        (best.0 < 2.0).then_some(best)
    }

    /// lines as long as they go on without a bend at a corner: (their points, their kind)
    pub fn zuege(&self) -> Vec<(Vec<P>, u16)> {
        let stern = self.stern();
        // (at each corner: which edges go on into which)
        let mut weiter = vec![[u32::MAX; 2]; self.k.len()];
        let ende = |e: usize, n: u32| usize::from(self.k[e].b == n);
        for (n, s) in stern.iter().enumerate() {
            let mut paare: Vec<(f32, u32, u32)> = Vec::new();
            for i in 0..s.len() {
                for j in 0..i {
                    let (a, b) = (s[i], s[j]);
                    if self.k[a.2 as usize].typ == self.k[b.2 as usize].typ {
                        let (u, v) = (einheit(minus(self.p[a.1 as usize], self.p[n])), einheit(minus(self.p[b.1 as usize], self.p[n])));
                        paare.push((skalar(u, v), a.2, b.2));
                    }
                }
            }
            paare.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
            let grenze = if s.len() == 2 { 0.3 } else { -0.7 };
            for (c, a, b) in paare {
                let (x, y) = (ende(a as usize, n as u32), ende(b as usize, n as u32));
                if c < grenze && weiter[a as usize][x] == u32::MAX && weiter[b as usize][y] == u32::MAX {
                    weiter[a as usize][x] = b;
                    weiter[b as usize][y] = a;
                }
            }
        }
        let mut getan = vec![false; self.k.len()];
        let mut out = Vec::new();
        for runde in 0..2 {
            for e in 0..self.k.len() {
                if getan[e] || (runde == 0 && weiter[e][0] != u32::MAX && weiter[e][1] != u32::MAX) {
                    continue;
                }
                let start = if weiter[e][0] == u32::MAX || runde == 1 { self.k[e].a } else { self.k[e].b };
                let (mut von, mut k) = (start, e);
                let mut linie = vec![self.p[von as usize]];
                // (a bend where nothing joins is rounded)
                let mut rund = vec![false];
                loop {
                    getan[k] = true;
                    let nach = if self.k[k].a == von { self.k[k].b } else { self.k[k].a };
                    linie.push(self.p[nach as usize]);
                    rund.push(stern[nach as usize].len() == 2);
                    let w = weiter[k][ende(k, nach)];
                    if w == u32::MAX || getan[w as usize] {
                        break;
                    }
                    von = nach;
                    k = w as usize;
                }
                out.push((if self.k[e].typ < super::strassen::KEIN_WEG { runden(&linie, &rund) } else { linie }, self.k[e].typ));
            }
        }
        out
    }

    /// how many edges come together at the corner nearest to p
    pub fn grad_an(&self, p: P) -> usize {
        let mut best = (4.0f32, u32::MAX);
        self.pz.irgend(um(p, p, 2.0), |n| {
            let d = abstand2(self.p[n as usize], p);
            if d < best.0 {
                best = (d, n);
            }
            false
        });
        self.k.iter().filter(|k| k.a == best.1 || k.b == best.1).count()
    }
}
