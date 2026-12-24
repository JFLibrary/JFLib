//! A face cut into blocks, street by street: every cut begins on a street, follows the lie of the land and of the streets round it, and ends
//! on a street.  So each street leads somewhere, junctions are clean, and no two blocks are alike.

use super::boden::Boden;
use super::geo::*;
use super::linien::{Block, Raster};
use super::strassen::KEINE;
use crate::noise::{grad, sqrt_fast};
use crate::rng::Rng;
use crate::typen::P;
use alloc::vec;
use alloc::vec::Vec;

/// how a quarter's streets lie
#[derive(Clone, Copy, Debug)]
pub struct Muster {
    /// a block from middle of street to middle of street
    pub lang: f32,
    pub kurz: f32,
    /// 0 every block the same .. 1 anything
    pub streu: f32,
    /// how far streets wander (rad), over what length
    pub bogen: f32,
    pub skala: f32,
    /// how gladly a street goes on beyond a junction (0 .. 1)
    pub flucht: f32,
    /// a direction it keeps to, how strongly
    pub fest: Option<(P, f32)>,
    /// how strongly it keeps to the slope
    pub hang: f32,
    /// junctions at least so far apart
    pub mindest: f32,
    /// kinds of the streets along the blocks' long sides and across
    pub typ: [u16; 2],
}

/// a cross of directions at every place
pub struct Richtfeld<'a> {
    kanten: Vec<(P, f32, f32, f32)>,
    weit2: f32,
    fest: (f32, f32, f32),
    m: &'a Muster,
    boden: &'a Boden<'a>,
    salz: u32,
}

fn vierfach(d: P) -> (f32, f32) {
    let (c, s) = (d.0 * d.0 - d.1 * d.1, 2.0 * d.0 * d.1);
    (c * c - s * s, 2.0 * c * s)
}

impl<'a> Richtfeld<'a> {
    pub fn neu(b: &Block, m: &'a Muster, boden: &'a Boden<'a>, salz: u32, gewicht: &dyn Fn(u16) -> f32) -> Richtfeld<'a> {
        let n = b.p.len();
        let mut kanten: Vec<(P, f32, f32, f32)> = Vec::new();
        let (mut von, mut l) = (b.p[0], 0.0);
        for i in 0..n {
            let e = b.p[(i + 1) % n];
            l += abstand(b.p[i], e);
            // (many short pieces count as one)
            let knick = skalar(einheit(minus(e, b.p[i])), einheit(minus(b.p[(i + 2) % n], e))) < 0.9;
            if l > 34.0 || knick || i == n - 1 || b.k[i] != b.k[(i + 1) % n] {
                let d = minus(e, von);
                let ld = laenge(d);
                if ld > 1.0 {
                    let (c, s) = vierfach(mal(d, 1.0 / ld));
                    kanten.push((mi(von, e, 0.5), c, s, ld * gewicht(b.k[i])));
                }
                (von, l) = (e, 0.0);
            }
        }
        let k = kasten(&b.p);
        let weit = (0.35 * k.kurz).clamp(30.0, 160.0);
        let fest = m.fest.map_or((0.0, 0.0, 0.0), |(d, w)| { let (c, s) = vierfach(d); (c, s, w) });
        Richtfeld { kanten, weit2: weit * weit, fest, m, boden, salz }
    }

    /// the arm of the cross at p nearest to the direction d
    pub fn an(&self, p: P, d: P) -> P {
        let (mut c, mut s, mut g) = (0.0f32, 0.0f32, 1e-6f32);
        for k in &self.kanten {
            let q = 1.0 / (1.0 + abstand2(k.0, p) / self.weit2);
            let w = k.3 * q * q;
            c += k.1 * w;
            s += k.2 * w;
            g += w;
        }
        c = c / g + self.fest.0 * self.fest.2;
        s = s / g + self.fest.1 * self.fest.2;
        if self.m.hang > 0.0 {
            let f = self.boden.gefaelle(p);
            let l = laenge(f);
            if l > 0.015 {
                let (a, b) = vierfach(mal(f, 1.0 / l));
                let w = self.m.hang * ((l - 0.015) * 14.0).min(2.0);
                c += a * w;
                s += b * w;
            }
        }
        let l = sqrt_fast(c * c + s * s);
        if l < 1e-5 {
            return d;
        }
        // (the angle's quarter by two halvings)
        let (c, s) = (c / l, s / l);
        let halbe = |c: f32, s: f32| { let h = sqrt_fast((0.5 * (1.0 - c)).max(0.0)); (sqrt_fast((0.5 * (1.0 + c)).max(0.0)), if s < 0.0 { -h } else { h }) };
        let (c, s) = halbe(c, s);
        let mut r = halbe(c, s);
        if self.m.bogen > 0.0 {
            r = gedreht(r, self.m.bogen * grad(p.0 / self.m.skala, p.1 / self.m.skala, self.salz));
        }
        let (a, b) = (skalar(r, d), skalar(innen(r), d));
        if a.abs() >= b.abs() { mal(r, a.signum()) } else { mal(innen(r), b.signum()) }
    }
}

/// where streets end on others: their places, which way they would go on
pub struct Enden {
    pub v: Vec<(P, P)>,
    r: Raster,
}

impl Enden {
    pub fn neu(r: f32) -> Enden {
        Enden { v: Vec::new(), r: Raster::neu(r, 50.0) }
    }

    pub fn ein(&mut self, p: P, d: P) {
        self.v.push((p, d));
        self.r.ein([p.0, p.1, p.0, p.1], self.v.len() as u32 - 1);
    }

    /// every junction of the main lines: streets may go on from it, none begins right beside it
    pub fn vom_netz(&mut self, netz: &super::linien::Netz) {
        for k in netz.k.iter().filter(|k| k.typ < KEINE) {
            for (x, y) in [(k.a, k.b), (k.b, k.a)] {
                if netz.grad(x, super::strassen::KEIN_WEG) != 2 {
                    let (p, q) = (netz.p[x as usize], netz.p[y as usize]);
                    self.ein(p, einheit(minus(p, q)));
                }
            }
        }
    }

    /// the nearest within `weit`: (distance, its number)
    pub fn nah(&self, p: P, weit: f32) -> Option<(f32, usize)> {
        let mut best = (weit * weit, usize::MAX);
        self.r.irgend([p.0 - weit, p.1 - weit, p.0 + weit, p.1 + weit], |n| {
            let d = abstand2(self.v[n as usize].0, p);
            if d < best.0 {
                best = (d, n as usize);
            }
            false
        });
        (best.1 != usize::MAX).then(|| (sqrt_fast(best.0), best.1))
    }
}

pub struct Teiler<'a> {
    pub boden: &'a Boden<'a>,
    pub enden: Enden,
    /// every street cut so far
    pub zuege: Vec<(Vec<P>, u16)>,
    pub salz: u32,
}

/// the end of a line drawn to a place, what lies before it a little less
fn ziehen(l: &mut [P], ziel: P, weit: f32) {
    let n = l.len();
    let ende = l[n - 1];
    let v = minus(ziel, ende);
    for q in l.iter_mut().take(n - 1).skip(1) {
        let t = 1.0 - abstand(*q, ende) / weit;
        if t > 0.0 {
            *q = hin(*q, v, t * t);
        }
    }
    l[n - 1] = ziel;
}

struct Schnitt {
    linie: Vec<P>,
    i: usize,
    j: usize,
    wert: f32,
}

/// a corner of a block that is one (no bend in a street)
fn eckig_an(b: &Block, i: usize) -> bool {
    let n = b.p.len();
    skalar(einheit(minus(b.p[i], b.p[(i + n - 1) % n])), einheit(minus(b.p[(i + 1) % n], b.p[i]))) < 0.82
}

impl Teiler<'_> {
    /// follows the field from p on edge i in the direction d to the other side
    fn spur(&self, b: &Block, f: &Richtfeld, i: usize, p: P, d: P, schritt: f32, hoechstens: f32) -> Option<(Vec<P>, usize)> {
        let n = b.p.len();
        let mut l = vec![p];
        let (mut q, mut d, mut s) = (p, d, 0.0);
        while s < hoechstens {
            let r = f.an(q, d);
            d = einheit(mi(d, r, if s < 0.5 { 0.15 } else { 0.42 }));
            let e = hin(q, d, schritt);
            let mut best = (2.0f32, usize::MAX);
            for k in 0..n {
                if k == i && s < 1.0 {
                    continue;
                }
                if let Some((t, _)) = schnitt(q, e, b.p[k], b.p[(k + 1) % n]) && t < best.0 && (s > 0.5 || t * schritt > 0.8) {
                    best = (t, k);
                }
            }
            if best.1 != usize::MAX {
                let t = mi(q, e, best.0);
                if best.0 < 0.35 && l.len() > 1 {
                    l.pop();
                }
                l.push(t);
                return Some((l, best.1));
            }
            l.push(e);
            q = e;
            s += schritt;
        }
        None
    }

    /// a street through the block, across the axis `w` at about `s0`
    #[allow(clippy::too_many_arguments)]
    fn suchen(&self, b: &Block, f: &Richtfeld, m: &Muster, w: P, s0: f32, ziel: f32, rng: &mut Rng) -> Option<Schnitt> {
        let n = b.p.len();
        let v = innen(w);
        let flaeche = inhalt(&b.p);
        let schritt = (0.12 * m.kurz.min(m.lang)).clamp(6.0, 16.0);
        // (no street begins in a corner)
        let ecken: Vec<P> = (0..n).filter(|&i| eckig_an(b, i)).map(|i| b.p[i]).collect();
        let an_ecke = |p: P, r: f32| ecken.iter().any(|e| abstand2(*e, p) < r * r);
        let mut ansatz: Vec<(usize, P, P, f32, bool)> = Vec::new();
        for k in -4i32..=4 {
            let ab = 0.11 * k as f32 * ziel;
            let s = s0 + ab;
            // (the line across at s: where it enters and leaves)
            let mut t: Vec<(f32, usize)> = Vec::new();
            for i in 0..n {
                let (p, q) = (b.p[i], b.p[(i + 1) % n]);
                let (a, c) = (skalar(p, w) - s, skalar(q, w) - s);
                if (a > 0.0) != (c > 0.0) {
                    t.push((skalar(mi(p, q, a / (a - c)), v), i));
                }
            }
            t.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let Some(c) = t.chunks_exact(2).max_by(|a, b| (a[1].0 - a[0].0).total_cmp(&(b[1].0 - b[0].0))) else { continue };
            for (e, r) in [(c[0], v), (c[1], mal(v, -1.0))] {
                let p = plus(mal(w, s), mal(v, e.0));
                ansatz.push((e.1, p, r, ab.abs() / ziel, false));
            }
        }
        // (streets that end here from the other side go on)
        for i in 0..n {
            let (p, q) = (b.p[i], b.p[(i + 1) % n]);
            let nach = innen(einheit(minus(q, p)));
            let k = [p.0.min(q.0) - 1.0, p.1.min(q.1) - 1.0, p.0.max(q.0) + 1.0, p.1.max(q.1) + 1.0];
            self.enden.r.irgend(k, |e| {
                let (o, d) = self.enden.v[e as usize];
                let ab = (skalar(o, w) - s0).abs() / ziel;
                if ab < 0.48 && lot(o, p, q).0 < 1.0 && skalar(d, nach) > 0.6 && skalar(d, v).abs() > 0.6 && !ansatz.iter().any(|a| a.4 && abstand2(a.1, o) < 1.0) {
                    ansatz.push((i, o, d, ab, true));
                }
                false
            });
        }
        // (on a street of today junctions lie farther apart than on an old lane)
        let raum = |e: usize| if super::strassen::eng(b.k[e]) { m.mindest } else { m.mindest.max(33.0) };
        let hoechstens = 2.2 * (kasten(&b.p).lang + 40.0);
        let mut best: Option<Schnitt> = None;
        for (i, p, r, ab, da) in ansatz {
            let nach = innen(einheit(minus(b.p[(i + 1) % n], b.p[i])));
            if skalar(r, nach) < 0.35 || an_ecke(p, if da { 6.0 } else { raum(i) }) {
                continue;
            }
            if !da && self.enden.nah(p, raum(i)).is_some() {
                continue;
            }
            let d = if da { r } else { einheit(mi(r, nach, 0.72)) };
            let Some((mut l, j)) = self.spur(b, f, i, p, d, schritt, hoechstens) else { continue };
            if j == i || l.len() < 2 {
                continue;
            }
            // ---- its end: square on, or where another begins
            let ende = l[l.len() - 1];
            let quer = innen(einheit(minus(b.p[(j + 1) % n], b.p[j])));
            let mut trifft = false;
            let ziel_p = match self.enden.nah(ende, raum(j)) {
                Some((_, e)) => {
                    let (o, d) = self.enden.v[e];
                    if lot(o, b.p[j], b.p[(j + 1) % n]).0 > 1.0 || skalar(d, quer) < 0.5 {
                        continue;
                    }
                    trifft = true;
                    o
                }
                None => {
                    let vor = l[l.len().saturating_sub(4)];
                    let (_, t) = lot(vor, b.p[j], b.p[(j + 1) % n]);
                    let fuss = mi(b.p[j], b.p[(j + 1) % n], t);
                    let z = mi(ende, fuss, 0.6);
                    if self.enden.nah(z, raum(j)).is_some() { ende } else { z }
                }
            };
            if an_ecke(ziel_p, if trifft { 6.0 } else { raum(j) }) {
                continue;
            }
            ziehen(&mut l, ziel_p, 4.5 * schritt);
            glaetten(&mut l, 1, false);
            let k = l.len();
            let (d0, d1) = (einheit(minus(l[1], l[0])), einheit(minus(l[k - 1], l[k - 2])));
            let (c0, c1) = (skalar(d0, nach), -skalar(d1, quer));
            if c0 < 0.74 || c1 < 0.74 {
                continue;
            }
            // (no junction at a bridge's end)
            // (on the way along the shore itself nothing goes on over the water)
            let nass = |p: P, e: usize| self.boden.wasser(p) < if matches!(b.k[e], super::strassen::FUSS | super::strassen::UFERSTR) { 5.0 } else { 15.0 };
            if nass(l[0], i) || nass(l[k - 1], j) {
                continue;
            }
            // (it keeps off the other edges)
            let luft = 0.6 * m.mindest;
            let (anfang, schluss) = (l[0], l[k - 1]);
            // (not by its two ends: the street it leaves may be a bend of many short pieces)
            let eng = l.iter().filter(|q| abstand(**q, anfang).min(abstand(**q, schluss)) > luft + 5.0).any(|q| (0..n).any(|e| e != i && e != j && lot(*q, b.p[e], b.p[(e + 1) % n]).0 < luft * luft));
            if eng {
                continue;
            }
            let unfrei = l.iter().filter(|q| !self.boden.frei(**q)).count() as f32 / k as f32;
            if unfrei > 0.34 {
                continue;
            }
            let lang = bogenmass(&l);
            let gerade = abstand(l[0], l[k - 1]);
            // (how evenly it divides)
            let mut e = l.clone();
            let mut q = (j + 1) % n;
            loop {
                e.push(b.p[q]);
                if q == i {
                    break;
                }
                q = (q + 1) % n;
            }
            let teil = (inhalt(&e).abs() / flaeche).clamp(0.0, 1.0);
            let teil = teil.min(1.0 - teil);
            if teil < 0.06 {
                continue;
            }
            // (a street that ends before the open land, a wall, the tracks: only where there is no other, and long enough to be one)
            let ins_feld = u8::from(b.k[i] >= KEINE) + u8::from(b.k[j] >= KEINE);
            if ins_feld == 2 || ins_feld == 1 && lang < 62.0 {
                continue;
            }
            let weiter = |x: bool| if x { -0.5 * m.flucht + 0.12 * (1.0 - m.flucht) } else { 0.0 };
            let wert = 1.1 * ab + 2.2 * (1.0 - c0) + 2.6 * (1.0 - c1) + 1.4 * (lang / gerade.max(1.0) - 1.0) + 3.0 * unfrei + 1.6 * (0.25 - teil).max(0.0) + weiter(da) + weiter(trifft) + 1.1 * ins_feld as f32 + 0.22 * m.streu * rng.next_f32();
            if best.as_ref().is_none_or(|b| wert < b.wert) {
                best = Some(Schnitt { linie: l, i, j, wert });
            }
        }
        best
    }

    /// the two sides of a cut
    fn trennen(b: &Block, s: &Schnitt, typ: u16) -> [Block; 2] {
        let n = b.p.len();
        let seite = |start: P, von: usize, bis: usize, zurueck: &mut dyn Iterator<Item = P>| {
            let mut x = Block { p: vec![start], k: vec![b.k[von]] };
            let mut q = (von + 1) % n;
            loop {
                x.p.push(b.p[q]);
                x.k.push(b.k[q]);
                if q == bis {
                    break;
                }
                q = (q + 1) % n;
            }
            for p in zurueck {
                x.p.push(p);
                x.k.push(typ);
            }
            x.putzen();
            x
        };
        let k = s.linie.len();
        [seite(s.linie[0], s.i, s.j, &mut s.linie.iter().rev().take(k - 1).copied()), seite(s.linie[k - 1], s.j, s.i, &mut s.linie.iter().take(k - 1).copied())]
    }

    fn legen(&mut self, b: &Block, s: Schnitt, typ: u16) -> [Block; 2] {
        let k = s.linie.len();
        self.enden.ein(s.linie[0], einheit(minus(s.linie[0], s.linie[1])));
        self.enden.ein(s.linie[k - 1], einheit(minus(s.linie[k - 1], s.linie[k - 2])));
        let mut s = Schnitt { linie: duenn(&s.linie, 0.35), ..s };
        if s.linie.len() == 2 {
            s.linie.insert(1, mi(s.linie[0], s.linie[1], 0.5));
        }
        self.zuege.push((s.linie.clone(), typ));
        Self::trennen(b, &s, typ)
    }

    /// cuts a face until its blocks are as the pattern wants them
    pub fn teilen(&mut self, b: Block, m: &Muster, gewicht: &dyn Fn(u16) -> f32, rng: &mut Rng, out: &mut Vec<Block>) {
        let boden = self.boden;
        let salz = self.salz ^ rng.next_u64() as u32;
        let mut stapel = vec![(b, 0u8)];
        while let Some((b, tief)) = stapel.pop() {
            let k = kasten(&b.p);
            let a = inhalt(&b.p);
            // (what a block may be before it is cut: some stay larger)
            let mass = 1.0 + 0.35 * m.streu * (rng.next_f32() - 0.35);
            let (rl, rk) = (k.lang / (m.lang * mass), k.kurz / (m.kurz * mass));
            if tief > 14 || (rl < 1.42 && rk < 1.42) || a < 1.25 * m.lang * m.kurz * mass || a < 700.0 {
                out.push(b);
                continue;
            }
            let mut f = Richtfeld::neu(&b, m, boden, salz, gewicht);
            // (a grid whose lines meet no edge squarely: where nothing else fits the streets follow the edges)
            let ohne = Muster { fest: None, ..*m };
            let v = innen(k.u);
            let mut gefunden = None;
            for versuch in 0..8 {
                // (across the long side, or along it; at last elsewhere than in the middle)
                let quer = (rl >= rk) == (versuch & 1 == 0);
                let (w, weit, ziel, r, typ) = if quer { (k.u, k.lang, m.lang, rl, m.typ[1]) } else { (v, k.kurz, m.kurz, rk, m.typ[0]) };
                if r < 1.3 {
                    continue;
                }
                if versuch == 6 {
                    if m.fest.is_none() {
                        break;
                    }
                    f = Richtfeld::neu(&b, &ohne, boden, salz, gewicht);
                }
                let teile = ((r + 0.5) as i32).max(2);
                let q = if teile & 1 == 1 && rng.chance(0.5) { teile / 2 + 1 } else { teile / 2 };
                // (a share of the way across, on one side of the middle, then on the other)
                let q = match versuch { 2 | 3 => (q - (teile / 4).max(1)).max(1), 4 | 5 => (q + (teile / 4).max(1)).min(teile - 1), _ => q };
                let s0 = skalar(k.m, w) - 0.5 * weit + weit * q as f32 / teile as f32 + m.streu * 0.44 * ziel * (rng.next_f32() - 0.5);
                let breit = if versuch < 2 { ziel.min(0.5 * weit) } else { (1.6 * ziel).max(70.0).min(0.5 * weit) };
                if let Some(s) = self.suchen(&b, &f, m, w, s0, breit, rng) {
                    gefunden = Some((s, typ));
                    break;
                }
            }
            match gefunden {
                Some((s, typ)) => {
                    for q in self.legen(&b, s, typ) {
                        if q.p.len() >= 3 && inhalt(&q.p) > 60.0 {
                            stapel.push((q, tief + 1));
                        }
                    }
                }
                None => out.push(b),
            }
        }
    }

    /// a street inside the face, `tief` from its edge all round, tied to it in some places -> the blocks outside it and the one inside
    pub fn ring(&mut self, b: &Block, tief: f32, zugaenge: usize, typ: u16, rng: &mut Rng) -> Option<(Vec<Block>, Block)> {
        let mut innen_p = gleich_einruecken(&b.p, tief)?;
        let k = kasten(&innen_p);
        if k.kurz < 55.0 || inhalt(&innen_p) < 0.25 * inhalt(&b.p) {
            return None;
        }
        // (round corners)
        innen_p.push(innen_p[0]);
        let mut r = gleichmaessig(&innen_p, 14.0);
        r.pop();
        glaetten(&mut r, 5, true);
        if r.len() < 8 || r.iter().any(|q| !drin(&b.p, *q) || rand_abstand(&b.p, *q) < 0.62 * tief || !self.boden.frei(*q)) {
            return None;
        }
        // ---- the ways to it: from the face's edge square to the ring
        let n = b.p.len();
        let mut geschlossen = b.p.clone();
        geschlossen.push(b.p[0]);
        let um = bogenmass(&geschlossen);
        let ab = rng.next_f32() * um;
        let auf = |p: P| {
            let mut x = (f32::MAX, 0, 0.0);
            for i in 0..n {
                let (l, t) = lot(p, b.p[i], b.p[(i + 1) % n]);
                if l < x.0 {
                    x = (l, i, t);
                }
            }
            (x.1, x.2)
        };
        // (edge, place on it, its share of the edge, the ring's corner)
        let mut wege: Vec<(usize, P, f32, usize)> = Vec::new();
        for z in 0..zugaenge {
            let mut best = (0.9f32, None);
            for t in 0..9 {
                let s = rest(ab + um * (z as f32 + 0.07 * (t as f32 - 4.0)) / zugaenge as f32 + um, um);
                let (p, d) = an_stelle(&geschlossen, s);
                let (i, anteil) = auf(p);
                // (no way in from the open land)
                if b.k[i] >= KEINE || self.enden.nah(p, 34.0).is_some() || (0..n).any(|j| abstand(b.p[j], p) < 32.0 && eckig_an(b, j)) {
                    continue;
                }
                let ziel = hin(p, innen(d), tief);
                let Some(j) = (0..r.len()).min_by(|&x, &y| abstand2(r[x], ziel).total_cmp(&abstand2(r[y], ziel))) else { continue };
                let v = minus(r[j], p);
                let w = laenge(v) / tief - 1.0 + 2.0 * (1.0 - skalar(einheit(v), innen(d))) + 0.1 * rng.next_f32();
                if w < best.0 && !wege.iter().any(|q| q.3 == j || abstand(q.1, p) < 60.0) {
                    best = (w, Some((i, p, anteil, j)));
                }
            }
            wege.extend(best.1);
        }
        if wege.is_empty() {
            return None;
        }
        let m = r.len();
        // (in turn round the face, and round the ring: else they would cross)
        wege.sort_by(|a, b| (a.0 as f32 + a.2).total_cmp(&(b.0 as f32 + b.2)));
        let null = wege[0].3;
        let v: Vec<usize> = wege.iter().map(|q| (q.3 + m - null) % m).collect();
        if v.windows(2).any(|w| w[1] <= w[0]) {
            wege.truncate(1);
        }
        let mut aussen_b = Vec::new();
        for z in 0..wege.len() {
            let (a, e) = (wege[z], wege[(z + 1) % wege.len()]);
            let mut bl = Block { p: vec![a.1], k: vec![b.k[a.0]] };
            // (round the face's edge to the next way in)
            let zahl = if a.0 == e.0 && wege.len() > 1 && e.2 > a.2 { 0 } else { (e.0 + n - a.0 - 1) % n + 1 };
            for t in 0..zahl {
                let q = (a.0 + 1 + t) % n;
                bl.p.push(b.p[q]);
                bl.k.push(b.k[q]);
            }
            // (and back along the ring; one way in alone: its two sides a hand apart)
            let spalt = if wege.len() == 1 { mal(einheit(minus(b.p[(a.0 + 1) % n], b.p[a.0])), -1.0) } else { (0.0, 0.0) };
            bl.p.push(plus(e.1, spalt));
            bl.k.push(typ);
            let zurueck = if wege.len() == 1 { m } else { (e.3 + m - a.3) % m };
            for t in 0..=zurueck {
                let j = (e.3 + m - t % m) % m;
                bl.p.push(if t == 0 { plus(r[j], spalt) } else { r[j] });
                bl.k.push(typ);
            }
            bl.putzen();
            if inhalt(&bl.p) < 100.0 {
                return None;
            }
            aussen_b.push(bl);
        }
        let mut zug = r.clone();
        zug.push(r[0]);
        self.zuege.push((zug, typ));
        for w in &wege {
            self.zuege.push((vec![w.1, mi(w.1, r[w.3], 0.5), r[w.3]], typ));
            self.enden.ein(w.1, einheit(minus(w.1, r[w.3])));
            self.enden.ein(r[w.3], einheit(minus(r[w.3], w.1)));
        }
        Some((aussen_b, Block { k: vec![typ; m], p: r }))
    }

    /// a dead end into a block at `wo` (0 .. 1) of its long side, `rest` m short of the other side: the block gets a notch -> where it ends
    pub fn stich(&mut self, b: &mut Block, rest: f32, typ: u16, wo: f32, rng: &mut Rng) -> Option<P> {
        let n = b.p.len();
        let k = kasten(&b.p);
        let s = skalar(k.m, k.u) + (wo - 0.5) * k.lang;
        let v = innen(k.u);
        let mut t: Vec<(f32, usize)> = Vec::new();
        for i in 0..n {
            let (a, c) = (skalar(b.p[i], k.u) - s, skalar(b.p[(i + 1) % n], k.u) - s);
            if (a > 0.0) != (c > 0.0) {
                t.push((skalar(mi(b.p[i], b.p[(i + 1) % n], a / (a - c)), v), i));
            }
        }
        if t.len() != 2 {
            return None;
        }
        t.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let unten = rng.chance(0.5);
        for u in [unten, !unten] {
            let (e, r) = if u { (t[0], v) } else { (t[1], mal(v, -1.0)) };
            let l = t[1].0 - t[0].0 - rest;
            let p = plus(mal(k.u, s), mal(v, e.0));
            let (a, c) = (b.p[e.1], b.p[(e.1 + 1) % n]);
            if l < 28.0 || b.k[e.1] >= KEINE || self.enden.nah(p, 30.0).is_some() || abstand(p, a) < 2.0 || abstand(p, c) < 2.0 || (0..n).any(|j| abstand(b.p[j], p) < 28.0 && eckig_an(b, j)) {
                continue;
            }
            let e_r = einheit(minus(c, a));
            let d = einheit(mi(r, innen(e_r), 0.8));
            let q = hin(p, einheit(mi(d, r, 0.5)), 0.5 * l);
            let z = hin(q, r, 0.5 * l);
            if rand_abstand(&b.p, z) < 0.55 * rest || !self.boden.frei(q) || !self.boden.frei(z) {
                continue;
            }
            let quer = innen(einheit(minus(z, q)));
            let h = 0.5;
            // (in along its left side, out along its right one, seen from the block)
            let ein = [hin(p, e_r, -h), hin(q, quer, h), hin(z, quer, h), hin(z, quer, -h), hin(q, quer, -h), hin(p, e_r, h)];
            let alt = b.k[e.1];
            b.p.splice(e.1 + 1..e.1 + 1, ein);
            b.k.splice(e.1 + 1..e.1 + 1, [typ, typ, typ, typ, typ, alt]);
            self.zuege.push((vec![p, q, z], typ));
            self.enden.ein(p, mal(d, -1.0));
            return Some(z);
        }
        None
    }
}
