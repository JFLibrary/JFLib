//! Plane geometry for the planners: vectors, lines, polygons.  A polygon is "positive" here when its inside lies along (-ez, ex) of an edge
//! (ex, ez): (0,0) (1,0) (1,1) (0,1).

use crate::noise::sqrt_fast;
use crate::typen::P;
use alloc::vec::Vec;

#[inline]
pub fn plus(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}
#[inline]
pub fn minus(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
#[inline]
pub fn mal(a: P, s: f32) -> P {
    (a.0 * s, a.1 * s)
}
/// a + b * s
#[inline]
pub fn hin(a: P, b: P, s: f32) -> P {
    (a.0 + b.0 * s, a.1 + b.1 * s)
}
#[inline]
pub fn mi(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}
#[inline]
pub fn skalar(a: P, b: P) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
#[inline]
pub fn kreuz(a: P, b: P) -> f32 {
    a.0 * b.1 - a.1 * b.0
}
#[inline]
pub fn laenge(a: P) -> f32 {
    sqrt_fast(a.0 * a.0 + a.1 * a.1)
}
#[inline]
pub fn abstand(a: P, b: P) -> f32 {
    laenge(minus(a, b))
}
#[inline]
pub fn abstand2(a: P, b: P) -> f32 {
    let d = minus(a, b);
    d.0 * d.0 + d.1 * d.1
}
#[inline]
pub fn einheit(a: P) -> P {
    let l = laenge(a);
    if l > 1e-6 { (a.0 / l, a.1 / l) } else { (1.0, 0.0) }
}
/// a quarter turn: to the inside of a positive polygon's edge
#[inline]
pub fn innen(a: P) -> P {
    (-a.1, a.0)
}
#[inline]
pub fn aussen(a: P) -> P {
    (a.1, -a.0)
}
#[inline]
pub fn gedreht(a: P, w: f32) -> P {
    let (s, c) = crate::noise::sin_cos(w);
    (a.0 * c - a.1 * s, a.0 * s + a.1 * c)
}
#[inline]
pub fn richtung(w: f32) -> P {
    let (s, c) = crate::noise::sin_cos(w);
    (c, s)
}

/// what is left of a on a round of b (no `%` on f32: it would want the C library, and it need not be the same everywhere)
pub fn rest(a: f32, b: f32) -> f32 {
    (a - b * crate::noise::floor_i(a / b) as f32).clamp(0.0, b)
}

/// twice around: > 0 for a positive polygon
pub fn inhalt(p: &[P]) -> f32 {
    let mut s = 0.0;
    let o = p.first().copied().unwrap_or((0.0, 0.0));
    for i in 0..p.len() {
        s += kreuz(minus(p[i], o), minus(p[(i + 1) % p.len()], o));
    }
    0.5 * s
}

pub fn schwerpunkt(p: &[P]) -> P {
    let o = p.first().copied().unwrap_or((0.0, 0.0));
    let (mut x, mut z, mut a) = (0.0, 0.0, 0.0);
    for i in 0..p.len() {
        let (u, v) = (minus(p[i], o), minus(p[(i + 1) % p.len()], o));
        let k = kreuz(u, v);
        x += (u.0 + v.0) * k;
        z += (u.1 + v.1) * k;
        a += k;
    }
    if a.abs() < 1e-3 {
        let n = p.len().max(1) as f32;
        let s = p.iter().fold((0.0, 0.0), |s, q| plus(s, *q));
        return (s.0 / n, s.1 / n);
    }
    (o.0 + x / (3.0 * a), o.1 + z / (3.0 * a))
}

pub fn drin(p: &[P], q: P) -> bool {
    let mut d = false;
    let mut j = p.len().wrapping_sub(1);
    for i in 0..p.len() {
        let (a, b) = (p[i], p[j]);
        if (a.1 > q.1) != (b.1 > q.1) && q.0 < (b.0 - a.0) * (q.1 - a.1) / (b.1 - a.1) + a.0 {
            d = !d;
        }
        j = i;
    }
    d
}

/// [squared distance, share of the way] of a point to a piece
#[inline]
pub fn lot(q: P, a: P, b: P) -> (f32, f32) {
    let e = minus(b, a);
    let l = e.0 * e.0 + e.1 * e.1;
    let t = if l > 1e-9 { (skalar(minus(q, a), e) / l).clamp(0.0, 1.0) } else { 0.0 };
    (abstand2(q, hin(a, e, t)), t)
}

/// to the nearest edge
pub fn rand_abstand(p: &[P], q: P) -> f32 {
    let mut d = f32::MAX;
    for i in 0..p.len() {
        d = d.min(lot(q, p[i], p[(i + 1) % p.len()]).0);
    }
    sqrt_fast(d)
}

/// to a line of pieces: (distance, along it)
pub fn an_linie(p: &[P], q: P) -> (f32, f32) {
    let (mut best, mut s) = ((f32::MAX, 0.0), 0.0);
    for w in p.windows(2) {
        let (d, t) = lot(q, w[0], w[1]);
        let l = abstand(w[0], w[1]);
        if d < best.0 {
            best = (d, s + t * l);
        }
        s += l;
    }
    (sqrt_fast(best.0), best.1)
}

/// where two pieces cross: the shares of the way on both
#[inline]
pub fn schnitt(a: P, b: P, c: P, d: P) -> Option<(f32, f32)> {
    let (r, s) = (minus(b, a), minus(d, c));
    let k = kreuz(r, s);
    if k.abs() < 1e-7 {
        return None;
    }
    let v = minus(c, a);
    let (t, u) = (kreuz(v, s) / k, kreuz(v, r) / k);
    ((-1e-5..=1.00001).contains(&t) && (-1e-5..=1.00001).contains(&u)).then_some((t, u))
}

/// a box turned as it fits closest
#[derive(Clone, Copy, Debug, Default)]
pub struct Kasten {
    pub m: P,
    /// along its long side
    pub u: P,
    pub lang: f32,
    pub kurz: f32,
}

pub fn kasten(p: &[P]) -> Kasten {
    let mut best = (f32::MAX, Kasten::default());
    for i in 0..p.len() {
        let e = minus(p[(i + 1) % p.len()], p[i]);
        let l = laenge(e);
        if l < 3.0 && p.len() > 6 {
            continue;
        }
        let k = kasten_in(p, einheit(e));
        let f = k.lang * k.kurz;
        if f < best.0 {
            best = (f, k);
        }
    }
    if best.0 == f32::MAX { kasten_in(p, (1.0, 0.0)) } else { best.1 }
}

/// the box in the direction u (lang: the longer side, turned if need be)
pub fn kasten_in(p: &[P], u: P) -> Kasten {
    let v = innen(u);
    let (mut a, mut b, mut c, mut d) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for q in p {
        let (x, y) = (skalar(*q, u), skalar(*q, v));
        (a, b, c, d) = (a.min(x), b.max(x), c.min(y), d.max(y));
    }
    let m = plus(mal(u, 0.5 * (a + b)), mal(v, 0.5 * (c + d)));
    if b - a >= d - c { Kasten { m, u, lang: b - a, kurz: d - c } } else { Kasten { m, u: v, lang: d - c, kurz: b - a } }
}

/// a positive polygon with edge i moved inwards by w[i] -> its corners, and of which edge each one's edge is
pub fn einruecken(p: &[P], w: &[f32]) -> Option<(Vec<P>, Vec<usize>)> {
    let n = p.len();
    let mut da: Vec<usize> = (0..n).filter(|&i| abstand2(p[i], p[(i + 1) % n]) > 0.01).collect();
    let r: Vec<P> = (0..n).map(|i| einheit(minus(p[(i + 1) % n], p[i]))).collect();
    let mut q: Vec<P> = Vec::new();
    for _ in 0..n {
        let k = da.len();
        if k < 3 {
            return None;
        }
        q.clear();
        for j in 0..k {
            // (the corner between the edge before and this one)
            let (a, b) = (da[(j + k - 1) % k], da[j]);
            let (pa, pb) = (hin(p[a], innen(r[a]), w[a]), hin(p[b], innen(r[b]), w[b]));
            let c = kreuz(r[a], r[b]);
            // (straight back: the end of a narrow face, its two sides meet halfway; nearly straight on: where the two widths differ their lines would meet far off)
            if c.abs() < 0.04 || (c.abs() < 0.34 && (w[a] - w[b]).abs() > 0.08 && skalar(r[a], r[b]) > 0.0) {
                let e = hin(p[(a + 1) % n], innen(r[a]), w[a]);
                q.push(mi(e, pb, 0.5));
            } else {
                let t = kreuz(minus(pb, pa), r[b]) / c;
                q.push(hin(pa, r[a], t));
            }
        }
        // (an edge that turned round is gone: the worst first)
        let mut weg = (0.02f32, usize::MAX);
        for j in 0..k {
            let l = skalar(minus(q[(j + 1) % k], q[j]), r[da[j]]);
            if l < weg.0 {
                weg = (l, j);
            }
        }
        if weg.1 == usize::MAX {
            return (inhalt(&q) > 1.0).then(|| (q, da));
        }
        da.remove(weg.1);
    }
    None
}

pub fn gleich_einruecken(p: &[P], w: f32) -> Option<Vec<P>> {
    einruecken(p, &alloc::vec![w; p.len()]).map(|q| q.0)
}

/// what of a polygon lies on the side of the line through o that n points to
pub fn halb(p: &[P], o: P, n: P) -> Vec<P> {
    let mut out = Vec::with_capacity(p.len() + 2);
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (skalar(minus(a, o), n), skalar(minus(b, o), n));
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            out.push(mi(a, b, da / (da - db)));
        }
    }
    out
}

pub fn bogenmass(p: &[P]) -> f32 {
    p.windows(2).map(|w| abstand(w[0], w[1])).sum()
}

/// the place s metres along a line, its direction there
pub fn an_stelle(p: &[P], s: f32) -> (P, P) {
    let mut r = s.max(0.0);
    for w in p.windows(2) {
        let l = abstand(w[0], w[1]);
        if r <= l && l > 1e-4 {
            return (mi(w[0], w[1], r / l), einheit(minus(w[1], w[0])));
        }
        r -= l;
    }
    let n = p.len();
    if n < 2 { (p.first().copied().unwrap_or((0.0, 0.0)), (1.0, 0.0)) } else { (p[n - 1], einheit(minus(p[n - 1], p[n - 2]))) }
}

/// the piece of a line from s to e
pub fn stueck(p: &[P], s: f32, e: f32) -> Vec<P> {
    let mut out = alloc::vec![an_stelle(p, s).0];
    let mut r = 0.0;
    for w in p.windows(2) {
        r += abstand(w[0], w[1]);
        if r > s + 0.05 && r < e - 0.05 {
            out.push(w[1]);
        }
    }
    out.push(an_stelle(p, e).0);
    out
}

/// points every `je` metres, the ends kept
pub fn gleichmaessig(p: &[P], je: f32) -> Vec<P> {
    let l = bogenmass(p);
    let n = ((l / je + 0.5) as usize).max(1);
    let mut out = Vec::with_capacity(n + 1);
    let (mut i, mut ab) = (0usize, 0.0f32);
    for k in 0..n {
        let s = l * k as f32 / n as f32;
        while i + 2 < p.len() && ab + abstand(p[i], p[i + 1]) < s {
            ab += abstand(p[i], p[i + 1]);
            i += 1;
        }
        let d = abstand(p[i], p[(i + 1).min(p.len() - 1)]).max(1e-4);
        out.push(mi(p[i], p[(i + 1).min(p.len() - 1)], ((s - ab) / d).clamp(0.0, 1.0)));
    }
    out.push(p[p.len() - 1]);
    out
}

/// each point halfway to the middle of its neighbours, the ends stay (offen) or go round
pub fn glaetten(p: &mut [P], runden: usize, ring: bool) {
    let n = p.len();
    if n < 3 {
        return;
    }
    let mut alt: Vec<P> = Vec::with_capacity(n);
    for _ in 0..runden {
        alt.clear();
        alt.extend_from_slice(p);
        for i in 0..n {
            if !ring && (i == 0 || i == n - 1) {
                continue;
            }
            let (a, b) = (alt[(i + n - 1) % n], alt[(i + 1) % n]);
            p[i] = mi(alt[i], mi(a, b, 0.5), 0.5);
        }
    }
}

/// without the points that a straight piece passes nearer than tol
pub fn duenn(p: &[P], tol: f32) -> Vec<P> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut da = alloc::vec![false; p.len()];
    da[0] = true;
    da[p.len() - 1] = true;
    let mut stapel = alloc::vec![(0usize, p.len() - 1)];
    while let Some((a, b)) = stapel.pop() {
        let mut best = (tol * tol, 0usize);
        for (i, q) in p.iter().enumerate().take(b).skip(a + 1) {
            let d = lot(*q, p[a], p[b]).0;
            if d > best.0 {
                best = (d, i);
            }
        }
        if best.1 != 0 {
            da[best.1] = true;
            stapel.push((a, best.1));
            stapel.push((best.1, b));
        }
    }
    p.iter().zip(da).filter(|q| q.1).map(|q| *q.0).collect()
}

/// a line beside another, d to its inner side (innen of its direction)
pub fn daneben(p: &[P], d: f32) -> Vec<P> {
    (0..p.len())
        .map(|i| {
            let a = if i > 0 { einheit(minus(p[i], p[i - 1])) } else { einheit(minus(p[1.min(p.len() - 1)], p[0])) };
            let b = if i + 1 < p.len() { einheit(minus(p[i + 1], p[i])) } else { a };
            let m = einheit(plus(a, b));
            let c = skalar(m, a).max(0.5);
            hin(p[i], innen(m), d / c)
        })
        .collect()
}

/// a turned box as four corners (positive): m its middle, u along `lang`
pub fn eckig(m: P, u: P, lang: f32, breit: f32) -> [P; 4] {
    let v = innen(u);
    let (a, b) = (0.5 * lang, 0.5 * breit);
    [hin(hin(m, u, -a), v, -b), hin(hin(m, u, a), v, -b), hin(hin(m, u, a), v, b), hin(hin(m, u, -a), v, b)]
}

/// do two boxes (half sides a, b) touch, each made smaller by `luft`
pub fn kisten(m: P, u: P, a: f32, b: f32, n: P, w: P, c: f32, d: f32, luft: f32) -> bool {
    let (a, b, c, d) = (a - luft, b - luft, c, d);
    let e = minus(n, m);
    let (v, x) = (innen(u), innen(w));
    let (uw, ux, vw, vx) = (skalar(u, w).abs(), skalar(u, x).abs(), skalar(v, w).abs(), skalar(v, x).abs());
    skalar(e, u).abs() < a + c * uw + d * ux && skalar(e, v).abs() < b + c * vw + d * vx && skalar(e, w).abs() < c + a * uw + b * vw && skalar(e, x).abs() < d + a * ux + b * vx
}

/// how far a piece a..b is from a box (0: it touches)
pub fn kiste_stueck(m: P, u: P, ha: f32, hb: f32, a: P, b: P) -> f32 {
    let v = innen(u);
    let l = |q: P| (skalar(minus(q, m), u), skalar(minus(q, m), v));
    let (p, q) = (l(a), l(b));
    // (clipped by the box: does anything remain)
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    let mut drin = true;
    for (o, d, h) in [(p.0, q.0 - p.0, ha), (p.1, q.1 - p.1, hb)] {
        if d.abs() < 1e-6 {
            if o.abs() > h {
                drin = false;
            }
        } else {
            let (x, y) = ((-h - o) / d, (h - o) / d);
            t0 = t0.max(x.min(y));
            t1 = t1.min(x.max(y));
        }
    }
    if drin && t0 <= t1 {
        return 0.0;
    }
    let zum = |q: P| { let (x, y) = ((q.0.abs() - ha).max(0.0), (q.1.abs() - hb).max(0.0)); x * x + y * y };
    let mut d = zum(p).min(zum(q));
    for e in [(-ha, -hb), (ha, -hb), (ha, hb), (-ha, hb)] {
        d = d.min(lot(e, p, q).0);
    }
    sqrt_fast(d)
}

/// a positive polygon turned the right way
pub fn richtig(mut p: Vec<P>) -> Vec<P> {
    if inhalt(&p) < 0.0 {
        p.reverse();
    }
    p
}

/// how far a ray from o in direction r goes until it leaves the polygon
pub fn strahl(p: &[P], o: P, r: P, weit: f32) -> f32 {
    let e = hin(o, r, weit);
    let mut t = 1.0f32;
    for i in 0..p.len() {
        if let Some((a, _)) = schnitt(o, e, p[i], p[(i + 1) % p.len()]) && a * weit > 0.05 {
            t = t.min(a);
        }
    }
    t * weit
}
