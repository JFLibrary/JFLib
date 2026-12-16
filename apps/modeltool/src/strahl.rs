// strahl -- (GAME2 foundation round, S35) rays and distances against many triangles: what the far stand-ins (fern.rs) are painted
// with and the shells (huelle.rs) are looked at with.  A tree of boxes over the triangles in f32 (a block of the town is 3 million
// triangles: 36 bytes each and 32 per node), split by the surface area heuristic over 16 bins.
//
//   Baum::neu(dreiecke)       the tree; a triangle's number is its place in the list given
//   treffer(o, d, von, bis)   the first triangle along a ray that `nimmt` takes: its number, how far, where on it, from behind or not
//   verdeckt(o, d, bis)       whether any triangle is on the way
//   windung(o, d)             how many closed bodies o lies in: the triangles along the ray, those met from behind less the others
//   abstand(p, bis)           how far the nearest triangle is (at most `bis`)
//
// Deterministic: + - * / and the square root in f32, ties by the triangle's number, no order that depends on an address: the same
// answers on every target (the bake is compared byte for byte).

use alloc::vec;
use alloc::vec::Vec;

pub type P = [f32; 3];
pub type Dreieck = [P; 3];

const BLATT: usize = 4;
const FAECHER: usize = 16;
const TIEFE: usize = 96;

#[derive(Clone, Copy, Debug)]
struct Knoten {
    lo: P,
    /// a leaf: its first triangle in the tree's order; else its first child (the second follows it)
    erst: u32,
    hi: P,
    /// a leaf's triangles; 0: an inner node
    zahl: u32,
}

/// what a ray met
#[derive(Clone, Copy, Debug)]
pub struct Treffer {
    /// the triangle's number in the list given
    pub nr: u32,
    /// how far along the ray (in the length of its direction)
    pub t: f32,
    /// the weights of the triangle's second and third corner
    pub u: f32,
    pub v: f32,
    /// it was met from behind
    pub hinten: bool,
}

pub struct Baum {
    /// the triangles in the tree's order: a corner and its two edges
    d: Vec<[P; 3]>,
    nr: Vec<u32>,
    k: Vec<Knoten>,
}

pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn mal(a: P, k: f32) -> P {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn kreuz(a: P, b: P) -> P {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn punkt(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn wurzel(x: f32) -> f32 {
    geom::math::sqrt(x as f64) as f32
}

pub fn laenge(a: P) -> f32 {
    wurzel(punkt(a, a))
}

/// a vector of length 1 (zero stays zero)
pub fn eins(a: P) -> P {
    let l = laenge(a);
    if l > 0.0 { mal(a, 1.0 / l) } else { a }
}

fn klein(a: P, b: P) -> P {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])]
}

fn gross(a: P, b: P) -> P {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])]
}

fn halbe_flaeche(lo: P, hi: P) -> f32 {
    let e = sub(hi, lo);
    e[0] * e[1] + e[1] * e[2] + e[2] * e[0]
}

impl Baum {
    pub fn neu(dreiecke: &[Dreieck]) -> Baum {
        let n = dreiecke.len();
        let mut nr: Vec<u32> = (0..n as u32).collect();
        let mut k: Vec<Knoten> = Vec::new();
        if n > 0 {
            let kasten: Vec<(P, P)> = dreiecke.iter().map(|t| (klein(klein(t[0], t[1]), t[2]), gross(gross(t[0], t[1]), t[2]))).collect();
            let mitte = |i: u32, a: usize| 0.5 * (kasten[i as usize].0[a] + kasten[i as usize].1[a]);
            k.push(Knoten { lo: [0.0; 3], erst: 0, hi: [0.0; 3], zahl: n as u32 });
            let mut offen: Vec<(usize, usize)> = vec![(0, 1)];
            while let Some((i, tiefe)) = offen.pop() {
                let (von, zahl) = (k[i].erst as usize, k[i].zahl as usize);
                let teil = &mut nr[von..von + zahl];
                let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
                let (mut mlo, mut mhi) = (lo, hi);
                for &t in teil.iter() {
                    let (a, b) = kasten[t as usize];
                    (lo, hi) = (klein(lo, a), gross(hi, b));
                    let m = [mitte(t, 0), mitte(t, 1), mitte(t, 2)];
                    (mlo, mhi) = (klein(mlo, m), gross(mhi, m));
                }
                (k[i].lo, k[i].hi) = (lo, hi);
                if zahl <= BLATT || tiefe + 2 >= TIEFE {
                    continue;
                }
                // the best of 15 places along the longest side of the middles' box; where none is better than half and half (all
                // middles in one place), half and half
                let e = sub(mhi, mlo);
                let a = if e[0] >= e[1] && e[0] >= e[2] { 0 } else if e[1] >= e[2] { 1 } else { 2 };
                let mut schnitt = None;
                if e[a] > 0.0 {
                    let fach = |t: u32| (((mitte(t, a) - mlo[a]) / e[a] * FAECHER as f32) as usize).min(FAECHER - 1);
                    let mut f = [([f32::INFINITY; 3], [f32::NEG_INFINITY; 3], 0usize); FAECHER];
                    for &t in teil.iter() {
                        let x = &mut f[fach(t)];
                        let (p, q) = kasten[t as usize];
                        (x.0, x.1, x.2) = (klein(x.0, p), gross(x.1, q), x.2 + 1);
                    }
                    let mut rechts = [(0.0f32, 0usize); FAECHER];
                    let (mut l, mut h, mut c) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3], 0);
                    for b in (1..FAECHER).rev() {
                        (l, h, c) = (klein(l, f[b].0), gross(h, f[b].1), c + f[b].2);
                        rechts[b] = (if c > 0 { halbe_flaeche(l, h) } else { 0.0 }, c);
                    }
                    let (mut l, mut h, mut c) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3], 0);
                    let mut best = f32::INFINITY;
                    for b in 1..FAECHER {
                        (l, h, c) = (klein(l, f[b - 1].0), gross(h, f[b - 1].1), c + f[b - 1].2);
                        if c > 0 && rechts[b].1 > 0 {
                            let preis = halbe_flaeche(l, h) * c as f32 + rechts[b].0 * rechts[b].1 as f32;
                            if preis < best {
                                (best, schnitt) = (preis, Some(b));
                            }
                        }
                    }
                    if let Some(b) = schnitt {
                        // (stable: the order within the two halves stays)
                        let mut links: Vec<u32> = Vec::with_capacity(zahl);
                        let mut rest: Vec<u32> = Vec::with_capacity(zahl);
                        for &t in teil.iter() {
                            if fach(t) < b { links.push(t) } else { rest.push(t) }
                        }
                        schnitt = Some(links.len());
                        links.extend_from_slice(&rest);
                        teil.copy_from_slice(&links);
                    }
                }
                let m = schnitt.unwrap_or(zahl / 2);
                let kind = k.len();
                k.push(Knoten { lo: [0.0; 3], erst: von as u32, hi: [0.0; 3], zahl: m as u32 });
                k.push(Knoten { lo: [0.0; 3], erst: (von + m) as u32, hi: [0.0; 3], zahl: (zahl - m) as u32 });
                (k[i].erst, k[i].zahl) = (kind as u32, 0);
                offen.push((kind, tiefe + 1));
                offen.push((kind + 1, tiefe + 1));
            }
        }
        let d = nr.iter().map(|&i| { let t = dreiecke[i as usize]; [t[0], sub(t[1], t[0]), sub(t[2], t[0])] }).collect();
        Baum { d, nr, k }
    }

    pub fn ist_leer(&self) -> bool {
        self.nr.is_empty()
    }

    /// where the ray enters a node's box (None: it passes by, or beyond `bis`)
    fn kasten(k: &Knoten, o: P, inv: P, von: f32, bis: f32) -> Option<f32> {
        let (mut a, mut b) = (von, bis);
        for x in 0..3 {
            let (p, q) = ((k.lo[x] - o[x]) * inv[x], (k.hi[x] - o[x]) * inv[x]);
            // (a ray along the box's side: 0 times infinity is no number, min and max pass it by)
            a = a.max(p.min(q));
            b = b.min(p.max(q));
        }
        // (a hair wider than f32 rounds)
        (a <= b * 1.000001 + 1e-6).then_some(a)
    }

    /// the first triangle `nimmt` takes along o + t d for von < t < bis
    pub fn treffer(&self, o: P, d: P, von: f32, bis: f32, nimmt: &dyn Fn(u32) -> bool) -> Option<Treffer> {
        let mut best: Option<Treffer> = None;
        let mut bis = bis;
        if self.k.is_empty() {
            return None;
        }
        let inv = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
        let mut stapel = [0u32; TIEFE * 2];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let k = &self.k[stapel[n] as usize];
            if Self::kasten(k, o, inv, von, bis).is_none() {
                continue;
            }
            if k.zahl > 0 {
                for i in k.erst as usize..(k.erst + k.zahl) as usize {
                    let Some((t, u, v, hinten)) = self.schneiden(i, o, d) else { continue };
                    let nr = self.nr[i];
                    if t > von && (t < bis || (t == bis && best.is_some_and(|b| nr < b.nr))) && nimmt(nr) {
                        best = Some(Treffer { nr, t, u, v, hinten });
                        bis = t;
                    }
                }
            } else {
                let (a, b) = (k.erst, k.erst + 1);
                let ka = Self::kasten(&self.k[a as usize], o, inv, von, bis);
                let kb = Self::kasten(&self.k[b as usize], o, inv, von, bis);
                match (ka, kb) {
                    (Some(x), Some(y)) => {
                        // (the nearer one first: it lies on top)
                        let (weit, nah) = if x <= y { (b, a) } else { (a, b) };
                        stapel[n] = weit;
                        stapel[n + 1] = nah;
                        n += 2;
                    }
                    (Some(_), None) => {
                        stapel[n] = a;
                        n += 1;
                    }
                    (None, Some(_)) => {
                        stapel[n] = b;
                        n += 1;
                    }
                    (None, None) => {}
                }
            }
        }
        best
    }

    /// whether a ray meets anything nearer than `bis`, from whichever side
    pub fn verdeckt(&self, o: P, d: P, bis: f32) -> bool {
        if self.k.is_empty() {
            return false;
        }
        let inv = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
        let mut stapel = [0u32; TIEFE * 2];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let k = &self.k[stapel[n] as usize];
            if k.zahl > 0 {
                if (k.erst as usize..(k.erst + k.zahl) as usize).any(|i| self.schneiden(i, o, d).is_some_and(|h| h.0 > 0.0 && h.0 < bis)) {
                    return true;
                }
                continue;
            }
            // (the nearer child first: what is on the way is most often near)
            let (a, b) = (k.erst, k.erst + 1);
            let (x, y) = (Self::kasten(&self.k[a as usize], o, inv, 0.0, bis), Self::kasten(&self.k[b as usize], o, inv, 0.0, bis));
            match (x, y) {
                (Some(p), Some(q)) => {
                    (stapel[n], stapel[n + 1]) = if p <= q { (b, a) } else { (a, b) };
                    n += 2;
                }
                (Some(_), None) => {
                    stapel[n] = a;
                    n += 1;
                }
                (None, Some(_)) => {
                    stapel[n] = b;
                    n += 1;
                }
                (None, None) => {}
            }
        }
        false
    }

    /// how many closed bodies a point lies in, along one ray to infinity (one that runs through an edge may miscount: ask along a
    /// few)
    pub fn windung(&self, o: P, d: P) -> i32 {
        if self.k.is_empty() {
            return 0;
        }
        let inv = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
        let mut stapel = [0u32; TIEFE * 2];
        let (mut n, mut w) = (1, 0);
        while n > 0 {
            n -= 1;
            let k = &self.k[stapel[n] as usize];
            if Self::kasten(k, o, inv, 0.0, f32::INFINITY).is_none() {
                continue;
            }
            if k.zahl > 0 {
                for i in k.erst as usize..(k.erst + k.zahl) as usize {
                    if let Some((_, _, _, hinten)) = self.schneiden(i, o, d).filter(|h| h.0 > 0.0) {
                        w += if hinten { 1 } else { -1 };
                    }
                }
            } else {
                stapel[n] = k.erst;
                stapel[n + 1] = k.erst + 1;
                n += 2;
            }
        }
        w
    }

    /// Möller and Trumbore: t, the weights of the second and third corner, whether from behind
    fn schneiden(&self, i: usize, o: P, d: P) -> Option<(f32, f32, f32, bool)> {
        let [a, e1, e2] = self.d[i];
        let p = kreuz(d, e2);
        let det = punkt(e1, p);
        if det == 0.0 || !det.is_finite() {
            return None;
        }
        let inv = 1.0 / det;
        let s = sub(o, a);
        let u = punkt(s, p) * inv;
        // (a hair larger: no ray slips through a shared edge)
        const RAND: f32 = 1e-6;
        if !(-RAND..=1.0 + RAND).contains(&u) {
            return None;
        }
        let q = kreuz(s, e1);
        let v = punkt(d, q) * inv;
        if !(v >= -RAND && u + v <= 1.0 + RAND) {
            return None;
        }
        Some((punkt(e2, q) * inv, u, v, det < 0.0))
    }

    /// the distance from p to the nearest triangle, if it is below `bis`
    pub fn abstand(&self, p: P, bis: f32) -> Option<f32> {
        if self.k.is_empty() {
            return None;
        }
        let mut best = bis * bis;
        let mut da = false;
        let weit = |k: &Knoten| {
            let mut s = 0.0;
            for a in 0..3 {
                let x = (k.lo[a] - p[a]).max(p[a] - k.hi[a]).max(0.0);
                s += x * x;
            }
            s
        };
        let mut stapel = [0u32; TIEFE * 2];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let k = &self.k[stapel[n] as usize];
            if weit(k) >= best {
                continue;
            }
            if k.zahl > 0 {
                for i in k.erst as usize..(k.erst + k.zahl) as usize {
                    let x = naechster(p, &self.d[i]);
                    if x < best {
                        (best, da) = (x, true);
                    }
                }
            } else {
                let (a, b) = (k.erst, k.erst + 1);
                let (nah, fern) = if weit(&self.k[a as usize]) <= weit(&self.k[b as usize]) { (a, b) } else { (b, a) };
                stapel[n] = fern;
                stapel[n + 1] = nah;
                n += 2;
            }
        }
        da.then(|| wurzel(best))
    }
}

/// the squared distance from p to a triangle (Ericson, Real-Time Collision Detection 5.1.5)
fn naechster(p: P, t: &[P; 3]) -> f32 {
    let [a, ab, ac] = *t;
    let ap = sub(p, a);
    let bei = |v: f32, w: f32| {
        let q = sub(ap, add(mal(ab, v), mal(ac, w)));
        punkt(q, q)
    };
    let (d1, d2) = (punkt(ab, ap), punkt(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return bei(0.0, 0.0);
    }
    let bp = sub(ap, ab);
    let (d3, d4) = (punkt(ab, bp), punkt(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return bei(1.0, 0.0);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return bei(d1 / (d1 - d3), 0.0);
    }
    let cp = sub(ap, ac);
    let (d5, d6) = (punkt(ab, cp), punkt(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return bei(0.0, 1.0);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return bei(0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return bei(1.0 - w, w);
    }
    let s = va + vb + vc;
    if s > 0.0 { bei(vb / s, vc / s) } else { bei(0.0, 0.0) }
}

/// n directions spread evenly over the sphere (a spiral whose turns are the golden angle)
pub fn richtungen(n: usize) -> Vec<P> {
    let gold = core::f64::consts::PI * (3.0 - geom::math::sqrt(5.0));
    (0..n)
        .map(|k| {
            let y = 1.0 - 2.0 * (k as f64 + 0.5) / n as f64;
            let r = geom::math::sqrt(1.0 - y * y);
            let (s, c) = (geom::math::sin(gold * k as f64), geom::math::cos(gold * k as f64));
            [(r * c) as f32, y as f32, (r * s) as f32]
        })
        .collect()
}
