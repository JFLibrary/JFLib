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

/// a line with its corners cut where `rund` allows it
fn runden(l: &[P], rund: &[bool]) -> Vec<P> {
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
        let s = (0.36 * la.min(lb)).min(7.0);
        let (p, q) = (hin(l[i], a, s / la), hin(l[i], b, s / lb));
        let m = mi(mi(p, q, 0.5), l[i], 0.5);
        out.extend([p, m, q]);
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
    kz: Raster,
    pz: Raster,
}

impl Netz {
    pub fn neu(r: f32) -> Netz {
        Netz { p: Vec::new(), k: Vec::new(), kz: Raster::neu(r, 40.0), pz: Raster::neu(r, 40.0) }
    }

    fn punkt(&mut self, p: P) -> u32 {
        self.p.push(p);
        let n = self.p.len() as u32 - 1;
        self.pz.ein([p.0, p.1, p.0, p.1], n);
        n
    }

    fn neue_kante(&mut self, a: u32, b: u32, typ: u16) {
        if a == b {
            return;
        }
        let (pa, pb) = (self.p[a as usize], self.p[b as usize]);
        let mut da = None;
        self.kz.irgend(um(pa, pa, 0.1), |e| {
            let k = &self.k[e as usize];
            if (k.a == a && k.b == b) || (k.a == b && k.b == a) {
                da = Some(e);
            }
            da.is_some()
        });
        if let Some(e) = da {
            let k = &mut self.k[e as usize];
            k.typ = k.typ.min(typ);
            return;
        }
        self.k.push(Kante { a, b, typ });
        self.kz.ein(um(pa, pb, 0.2), self.k.len() as u32 - 1);
    }

    fn teilen(&mut self, e: u32, p: P) -> u32 {
        let n = self.punkt(p);
        let k = self.k[e as usize];
        self.k[e as usize].b = n;
        self.k.push(Kante { a: n, b: k.b, typ: k.typ });
        self.kz.ein(um(p, self.p[k.b as usize], 0.2), self.k.len() as u32 - 1);
        n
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
            if let Some((t, u)) = schnitt(pa, pb, pc, pd) {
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
            let n = self.teilen(e, s);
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
        let mut v: Vec<u32> = (0..self.p.len() as u32).collect();
        fn wurzel(v: &mut [u32], mut i: u32) -> u32 {
            while v[i as usize] != i {
                v[i as usize] = v[v[i as usize] as usize];
                i = v[i as usize];
            }
            i
        }
        for k in &self.k {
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

    /// takes away dead ends shorter than `kurz` (their tip is not `gut`): what was begun and led to nothing
    pub fn stummel(&mut self, kurz: f32, gut: &dyn Fn(P) -> bool) {
        for _ in 0..3 {
            let mut an: Vec<Vec<u32>> = vec![Vec::new(); self.p.len()];
            for (e, k) in self.k.iter().enumerate() {
                an[k.a as usize].push(e as u32);
                an[k.b as usize].push(e as u32);
            }
            let mut weg = vec![false; self.k.len()];
            for i in 0..self.p.len() {
                if an[i].len() != 1 || gut(self.p[i]) {
                    continue;
                }
                let (mut n, mut l, mut kette) = (i, 0.0, Vec::new());
                let mut e = an[i][0];
                loop {
                    let k = self.k[e as usize];
                    l += abstand(self.p[k.a as usize], self.p[k.b as usize]);
                    kette.push(e);
                    n = if k.a as usize == n { k.b as usize } else { k.a as usize };
                    if an[n].len() != 2 || l > kurz {
                        break;
                    }
                    e = if an[n][0] == e { an[n][1] } else { an[n][0] };
                }
                if l < kurz && an[n].len() > 2 {
                    for e in kette {
                        weg[e as usize] = true;
                    }
                }
            }
            if !weg.iter().any(|w| *w) {
                break;
            }
            let mut i = 0;
            self.k.retain(|_| { i += 1; !weg[i - 1] });
            self.kz.leeren();
            for (e, k) in self.k.iter().enumerate() {
                self.kz.ein(um(self.p[k.a as usize], self.p[k.b as usize], 0.2), e as u32);
            }
        }
    }

    /// ties the pieces of the street net (kinds below `bis`) to its largest: the shortest way that `kosten(from, to)` allows (what it is
    /// worth to go there, f32::MAX: not at all)
    pub fn zusammenfuehren(&mut self, bis: u16, typ: u16, weit: f32, kosten: &dyn Fn(P, P) -> f32) {
        let mut lassen: Vec<P> = Vec::new();
        for _ in 0..60 {
            // ---- the pieces and how long each is
            let mut v: Vec<u32> = (0..self.p.len() as u32).collect();
            for k in self.k.iter().filter(|k| k.typ < bis) {
                let wurzel = |v: &mut Vec<u32>, mut i: u32| { while v[i as usize] != i { v[i as usize] = v[v[i as usize] as usize]; i = v[i as usize]; } i };
                let (a, b) = (wurzel(&mut v, k.a), wurzel(&mut v, k.b));
                v[a.max(b) as usize] = a.min(b);
            }
            for i in 0..v.len() {
                v[i] = v[v[i] as usize];
            }
            let mut lang = vec![0.0f32; v.len()];
            for k in self.k.iter().filter(|k| k.typ < bis) {
                lang[v[k.a as usize] as usize] += abstand(self.p[k.a as usize], self.p[k.b as usize]);
            }
            let Some(haupt) = (0..lang.len()).max_by(|&a, &b| lang[a].total_cmp(&lang[b])) else { return };
            let Some(lose) = (0..lang.len()).filter(|&i| i != haupt && lang[i] > 12.0 && !lassen.contains(&self.p[i])).max_by(|&a, &b| lang[a].total_cmp(&lang[b])) else { return };
            // ---- the shortest way over
            let stellen = |teil: usize| -> Vec<(P, P)> { self.k.iter().filter(|k| k.typ < bis && v[k.a as usize] as usize == teil).map(|k| (self.p[k.a as usize], self.p[k.b as usize])).collect() };
            let (a, b) = (stellen(lose), stellen(haupt));
            let mut best = (weit, (0.0, 0.0), (0.0, 0.0));
            for s in &a {
                let n = (abstand(s.0, s.1) / 14.0) as usize + 1;
                for i in 0..=n {
                    let p = mi(s.0, s.1, i as f32 / n as f32);
                    for t in &b {
                        let (d, x) = lot(p, t.0, t.1);
                        if d < best.0 * best.0 {
                            let q = mi(t.0, t.1, x);
                            let k = kosten(p, q);
                            if k < best.0 {
                                best = (k, p, q);
                            }
                        }
                    }
                }
            }
            if best.0 < weit {
                self.legen(&[best.1, mi(best.1, best.2, 0.5), best.2], typ);
            } else {
                lassen.push(self.p[lose]);
            }
        }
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
        let alt = core::mem::take(&mut self.k);
        self.k = alt.into_iter().filter(|k| k.a != k.b).collect();
        self.kz.leeren();
        for (e, k) in self.k.iter().enumerate() {
            self.kz.ein(um(self.p[k.a as usize], self.p[k.b as usize], 0.2), e as u32);
        }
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
