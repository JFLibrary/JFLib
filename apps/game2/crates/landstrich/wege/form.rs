//! A junction as surfaces.  Its arms lie round it in turn; between each and the next one there is a corner: along the first one's kerb towards the
//! middle, round, and out along the next one's.  All corners one after the other are the outline of the carriageway; behind each lies its
//! pavement or verge.  An arm's own strip begins where both its corners have ended (Kante::ab), on the same two points.

use super::*;
use alloc::vec;

/// an edge as one sees it from a junction: t m away from there, right and left as one goes away
#[derive(Clone, Copy)]
pub struct Blick<'a> {
    pub k: &'a Kante,
    pub hinten: bool,
}

impl Blick<'_> {
    pub fn s(&self, t: f32) -> f32 {
        if self.hinten { self.k.lang() - t } else { t }
    }

    /// a place t m away, `ab` to the right (about the edge's `um`)
    pub fn ort(&self, t: f32, ab: f32) -> P {
        self.k.ort(self.s(t), if self.hinten { -ab } else { ab })
    }

    pub fn y(&self, t: f32) -> f32 {
        self.k.hoehe(self.s(t))
    }

    pub fn richtung(&self, t: f32) -> P {
        let d = self.k.richtung(self.s(t.max(0.01)));
        if self.hinten { mal(d, -1.0) } else { d }
    }

    /// which way it goes from here, over the first stretch
    pub fn weg(&self) -> P {
        let l = self.k.lang();
        einheit(minus(self.ort((0.5 * l).min(16.0), 0.0), self.ort(0.0, 0.0)))
    }

    pub fn breite(&self, t: f32) -> [f32; 2] {
        self.k.breite(self.s(t))
    }

    fn rand(&self, t: f32, rechts: f32, mehr: bool) -> P {
        let b = self.breite(t);
        self.ort(t, rechts * (b[0] + if mehr { b[1] } else { 0.0 }))
    }
}

/// a junction's outline as it is kept
pub struct Form<'a> {
    pub kn: &'a Knoten,
    pub(super) ecken: &'a [u16],
    pub(super) punkte: &'a [[f32; 3]],
    /// its triangles where it is not level
    pub(super) drei: &'a [[[f32; 3]; 3]],
}

/// a corner: along the kerb, behind the pavement or verge (as many points)
pub struct Ecke<'a> {
    pub innen: &'a [[f32; 3]],
    pub aussen: &'a [[f32; 3]],
    /// with a kerb
    pub bord: bool,
}

impl<'a> Form<'a> {
    pub fn zahl(&self) -> usize {
        self.ecken.len()
    }

    /// the corners in turn (corner i: from arm i to arm i + 1, of those with `mit`)
    pub fn ecken(&self) -> impl Iterator<Item = Ecke<'a>> + '_ {
        let mut ab = 0usize;
        self.ecken.iter().map(move |&e| {
            let n = (e & 0x7FFF) as usize;
            let i = ab;
            ab += 2 * n;
            Ecke { innen: &self.punkte[i..i + n], aussen: &self.punkte[i + n..i + 2 * n], bord: e & 0x8000 != 0 }
        })
    }

    /// the carriageway's outline (x and z about Knoten::p, height or NAN)
    pub fn rand(&self) -> Vec<[f32; 3]> {
        self.ecken().flat_map(|e| e.innen.iter().copied()).collect()
    }

    /// the carriageway in triangles: its outline and, last, its middle
    pub fn dreiecke(&self) -> (Vec<[f32; 3]>, Vec<[u16; 3]>) {
        let mut p = self.rand();
        p.dedup_by(|a, b| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 0.002);
        let n = p.len();
        let q: Vec<P> = p.iter().map(|p| (p[0], p[1])).collect();
        if (0..n).all(|i| kreuz(q[i], q[(i + 1) % n]) > -0.002) {
            p.push([0.0, 0.0, self.kn.y]);
            return (p, (0..n).map(|i| [n as u16, i as u16, ((i + 1) % n) as u16]).collect());
        }
        let d = ohren(&q);
        (p, d)
    }

    /// what lies at a place (about Knoten::p): what, how high (NAN: `hoch` over the ground), how far from the carriageway's edge
    pub fn an(&self, q: P) -> Option<(Streifen, f32, f32, f32)> {
        let mut rand = f32::MAX;
        let mut drinnen = false;
        let mut vor: Option<[f32; 3]> = self.ecken().last().and_then(|e| e.innen.last().copied());
        for e in self.ecken() {
            for (i, p) in e.innen.iter().enumerate() {
                if let Some(v) = vor {
                    if (p[1] > q.1) != (v[1] > q.1) && q.0 < (v[0] - p[0]) * (q.1 - p[1]) / (v[1] - p[1]) + p[0] {
                        drinnen = !drinnen;
                    }
                    if i > 0 {
                        rand = rand.min(lot(q, (v[0], v[1]), (p[0], p[1])).0);
                    }
                }
                vor = Some(*p);
            }
        }
        let rand = sqrt_fast(rand);
        if drinnen && self.kn.insel > 0.0 && q.0 * q.0 + q.1 * q.1 < self.kn.insel * self.kn.insel {
            return Some((Streifen::Mittelgruen, self.kn.y, BORD, -rand));
        }
        if drinnen {
            return Some((Streifen::Fahrbahn, self.hoehe(q), 0.0, -rand));
        }
        for e in self.ecken() {
            for i in 1..e.innen.len() {
                let f = [e.innen[i - 1], e.innen[i], e.aussen[i], e.aussen[i - 1]];
                let r: [P; 4] = f.map(|p| (p[0], p[1]));
                if drin(&r, q) {
                    let y = 0.25 * (f[0][2] + f[1][2] + f[2][2] + f[3][2]);
                    return Some(if e.bord { (Streifen::Gehweg, y, BORD, rand) } else { (Streifen::Bankett, y, 0.0, rand) });
                }
            }
        }
        None
    }

    /// its carriageway's height over a place inside of it
    pub fn hoehe(&self, q: P) -> f32 {
        let mut best = (f32::MAX, self.kn.y);
        for [a, b, c] in self.drei {
            let f = kreuz((b[0] - a[0], b[1] - a[1]), (c[0] - a[0], c[1] - a[1]));
            if f.abs() < 1e-5 {
                continue;
            }
            let u = kreuz((b[0] - q.0, b[1] - q.1), (c[0] - q.0, c[1] - q.1)) / f;
            let v = kreuz((c[0] - q.0, c[1] - q.1), (a[0] - q.0, a[1] - q.1)) / f;
            let w = 1.0 - u - v;
            let ab = -(u.min(v).min(w));
            if ab < best.0 {
                best = (ab, u * a[2] + v * b[2] + w * c[2]);
                if ab <= 1e-4 {
                    break;
                }
            }
        }
        best.1
    }
}

/// any simple positive polygon in triangles (ear by ear)
pub fn ohren(p: &[P]) -> Vec<[u16; 3]> {
    let mut da: Vec<u16> = (0..p.len() as u16).collect();
    let mut out = Vec::new();
    while da.len() > 3 {
        let n = da.len();
        let mut best = (f32::MAX, usize::MAX);
        for i in 0..n {
            let (a, b, c) = (p[da[(i + n - 1) % n] as usize], p[da[i] as usize], p[da[(i + 1) % n] as usize]);
            if kreuz(minus(b, a), minus(c, b)) <= 1e-6 {
                continue;
            }
            let frei = da.iter().all(|&k| { let q = p[k as usize]; q == a || q == b || q == c || kreuz(minus(b, a), minus(q, a)) < 0.0 || kreuz(minus(c, b), minus(q, b)) < 0.0 || kreuz(minus(a, c), minus(q, c)) < 0.0 });
            let l = abstand2(a, c);
            if frei && l < best.0 {
                best = (l, i);
            }
        }
        let i = if best.1 == usize::MAX { 0 } else { best.1 };
        out.push([da[(i + n - 1) % n], da[i], da[(i + 1) % n]]);
        da.remove(i);
    }
    if da.len() == 3 {
        out.push([da[0], da[1], da[2]]);
    }
    out
}

/// a corner while it is worked out
struct Rund {
    /// on arm i and on the next one: where their kerbs meet, where the backs of their pavements do, where the bend begins
    kante: [f32; 2],
    hinten: [f32; 2],
    ab: [f32; 2],
    /// the point both kerbs, both backs would meet in
    c: P,
    d: P,
    /// there is a corner (else both go nearly straight into each other)
    eckig: bool,
}

/// how round the corner of a way is
fn radius(k: &Kante) -> f32 {
    match (k.gasse, k.art) {
        (Some(Gassenart::Hauptstrasse), _) => if k.profil.halb > 6.0 { 9.0 } else { 7.0 },
        (Some(Gassenart::Allee), _) => 7.5,
        (Some(Gassenart::Strasse), _) => 5.5,
        (Some(Gassenart::Gasse), _) => if k.profil.bord { 3.0 } else { 5.0 },
        (Some(Gassenart::Zufahrt), _) => 3.0,
        (Some(Gassenart::Fussweg), _) => 1.0,
        (None, Art::Rampe) => 15.0,
        (None, Art::Haupt) => 14.0,
        (None, Art::Neben) => 11.0,
        (None, Art::Weg) => 8.0,
        _ => 6.0,
    }
}

/// where two chains of points cross last: how far along each, where
fn treffen(a: &[(f32, P)], b: &[(f32, P)]) -> Option<(f32, f32, P)> {
    for i in (1..a.len()).rev() {
        for j in (1..b.len()).rev() {
            if let Some((t, u)) = schnitt(a[i - 1].1, a[i].1, b[j - 1].1, b[j].1) {
                return Some((a[i - 1].0 + (a[i].0 - a[i - 1].0) * t, b[j - 1].0 + (b[j].0 - b[j - 1].0) * u, mi(a[i - 1].1, a[i].1, t)));
            }
        }
    }
    None
}

/// how far along each arm a junction of these reaches at the least: to where the edges of any two neighbours part
pub fn bedarf(arme: &[Blick]) -> Vec<f32> {
    let n = arme.len();
    let mut v = vec![0.0f32; n];
    let kette = |a: &Blick, rechts: f32| -> Vec<(f32, P)> {
        let bis = (a.k.lang() - 0.5).clamp(0.1, 75.0);
        let z = (bis / 2.5) as usize + 1;
        (0..=z).map(|i| { let t = bis * i as f32 / z as f32; (t, a.rand(t, rechts, true)) }).collect()
    };
    for i in 0..n {
        let j = (i + 1) % n;
        let (u, w) = (arme[i].weg(), arme[j].weg());
        let w = crate::math::atan2(kreuz(u, w), skalar(u, w));
        if (0.0..3.0).contains(&w) && let Some((a, b, _)) = treffen(&kette(&arme[i], 1.0), &kette(&arme[j], -1.0)) {
            v[i] = v[i].max(a + 0.4);
            v[j] = v[j].max(b + 0.4);
        }
    }
    v
}

/// the outline of a junction of these arms (in their turn; all about the same `um`, `m`: the junction's place) -> for each arm how far its own
/// strip keeps off, the corners (kerb, back, with a kerb), and whether there was too little room.  `raum`: as far as each arm may reach
#[allow(clippy::type_complexity)]
pub fn formen(m: P, arme: &[Blick], boden: bool, raum: &[f32]) -> (Vec<f32>, Vec<(Vec<[f32; 3]>, Vec<[f32; 3]>, bool)>, bool) {
    let n = arme.len();
    let mut eng = false;
    let kette = |a: &Blick, rechts: f32, mehr: bool, bis: f32| -> Vec<(f32, P)> {
        let z = (bis / 2.5) as usize + 1;
        (0..=z).map(|i| { let t = bis * i as f32 / z as f32; (t, a.rand(t, rechts, mehr)) }).collect()
    };
    let weg: Vec<P> = arme.iter().map(|a| a.weg()).collect();
    let mut rund: Vec<Rund> = Vec::with_capacity(n);
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (&arme[i], &arme[j]);
        // (the angle from this arm on to the next)
        let w = { let w = crate::math::atan2(kreuz(weg[i], weg[j]), skalar(weg[i], weg[j])); if w <= 0.0 { w + core::f32::consts::TAU } else { w } };
        let bis = [raum[i].min(75.0), raum[j].min(75.0)];
        let innen_t = if w < 3.0 { treffen(&kette(a, 1.0, false, bis[0]), &kette(b, -1.0, false, bis[1])) } else { None };
        let Some((ta, tb, c)) = innen_t else {
            // nearly straight on, or the outer side of a bend: the kerbs go over into each other
            let t = [4.0f32.min(raum[i]), 4.0f32.min(raum[j])];
            let kreuzung = |mehr: bool| {
                let (p, q) = (a.rand(t[0], 1.0, mehr), b.rand(t[1], -1.0, mehr));
                let (u, v) = (mal(a.richtung(t[0]), -1.0), mal(b.richtung(t[1]), -1.0));
                let k = kreuz(u, v);
                let halbe = mi(p, q, 0.5);
                if k.abs() < 0.12 { return halbe; }
                let s = kreuz(minus(q, p), v) / k;
                let x = hin(p, u, s);
                if s < 0.0 || abstand(x, halbe) > 2.5 * abstand(p, q) { halbe } else { x }
            };
            rund.push(Rund { kante: [0.0; 2], hinten: [0.0; 2], ab: t, c: kreuzung(false), d: kreuzung(true), eckig: false });
            continue;
        };
        let (ha, hb, d) = treffen(&kette(a, 1.0, true, bis[0]), &kette(b, -1.0, true, bis[1])).map_or((ta, tb, c), |q| if q.0 > ta - 0.5 && q.1 > tb - 0.5 { q } else { (ta, tb, c) });
        // ---- as round as both ways ask for, and the pavement leaves room for
        let halbe = 0.5 * w;
        let (sin, cos) = crate::math::sin_cos(halbe);
        let mut r = radius(a.k).min(radius(b.k)) * if w < 1.3 { 0.8 } else { 1.0 };
        if a.k.gasse.is_some() && b.k.gasse.is_some() && (a.k.profil.bord || b.k.profil.bord) {
            let platz = abstand(c, d) - 1.1;
            r = r.min((platz / (1.0 / sin - 1.0).max(0.05)).max(0.6));
        }
        let k = r * cos / sin.max(0.2);
        let mut ab = [(ta + k).max(ha + 0.15), (tb + k).max(hb + 0.15)];
        for (x, z) in [(0, raum[i]), (1, raum[j])] {
            if ab[x] > z {
                eng |= [ha, hb][x] > z;
                ab[x] = z.max(0.1);
            }
        }
        rund.push(Rund { kante: [ta, tb], hinten: [ha, hb], ab, c, d, eckig: true });
    }
    // ---- each arm's strip begins where both its corners have ended
    let ab: Vec<f32> = (0..n).map(|i| { let vor = (i + n - 1) % n; (rund[i].ab[0].max(rund[vor].ab[1]) + 0.1).min(raum[i].max(0.1)) }).collect();
    let mut ecken = Vec::with_capacity(n);
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b, r) = (&arme[i], &arme[j], &rund[i]);
        let y = |k: &Blick, t: f32| if boden { f32::NAN } else { k.y(t) };
        let (mut innen_p, mut aussen_p) = (Vec::new(), Vec::new());
        let mut hin_p = |p: P, q: P, y: f32| {
            innen_p.push([p.0 - m.0, p.1 - m.1, y]);
            aussen_p.push([q.0 - m.0, q.1 - m.1, y]);
        };
        let gerade = |k: &Blick, seite: f32, von: f32, bis: f32, mit_ende: bool, f: &mut dyn FnMut(P, P, f32)| {
            let l = (von - bis).abs();
            let z = (l / 5.0) as usize + 1;
            for q in 0..=z {
                if q == z && !mit_ende || l < 0.05 && q > 0 {
                    continue;
                }
                let t = von + (bis - von) * q as f32 / z as f32;
                f(k.rand(t, seite, false), k.rand(t, seite, true), y(k, t));
            }
        };
        let (ta, tb) = (r.ab[0].min(ab[i]), r.ab[1].min(ab[j]));
        if ab[i] - ta > 0.05 {
            gerade(a, 1.0, ab[i], ta, false, &mut hin_p);
        }
        // (the bend: an even number of steps, so that the pavement's back has its corner)
        let (p0, p1, q0, q1) = (a.rand(ta, 1.0, false), b.rand(tb, -1.0, false), a.rand(ta, 1.0, true), b.rand(tb, -1.0, true));
        let (y0, y1) = (y(a, ta), y(b, tb));
        let z = if r.eckig { (((abstand(p0, r.c) + abstand(r.c, p1)) / 3.0) as usize * 2 + 4).min(12) } else { 4 };
        // (a pavement goes round the corner into a lane that has none, and ends there)
        let ort = a.k.gasse.is_some() && b.k.gasse.is_some();
        let bord = a.k.profil.bord && b.k.profil.bord || ort && (a.k.profil.bord || b.k.profil.bord);
        for q in 0..=z {
            let t = q as f32 / z as f32;
            let p = mi(mi(p0, r.c, t), mi(r.c, p1, t), t);
            let h = if bord && r.eckig { if t < 0.5 { mi(q0, r.d, 2.0 * t) } else { mi(r.d, q1, 2.0 * t - 1.0) } } else { mi(mi(q0, r.d, t), mi(r.d, q1, t), t) };
            hin_p(p, h, y0 + (y1 - y0) * t);
        }
        if ab[j] - tb > 0.05 {
            let mut erster = true;
            gerade(b, -1.0, tb, ab[j], true, &mut |p, q, y| { if !erster { hin_p(p, q, y); } erster = false; });
        }
        let _ = (r.kante, r.hinten);
        ecken.push((innen_p, aussen_p, bord));
    }
    (ab, ecken, eng)
}

/// does an outline cross itself
pub fn verschlungen(r: &[P]) -> bool {
    let z = r.len();
    (0..z).any(|i| (i + 2..z).any(|j| {
        (i, j) != (0, z - 1) && abstand2(r[i], r[(i + 1) % z]) > 1e-4 && abstand2(r[j], r[(j + 1) % z]) > 1e-4 && schnitt(r[i], r[(i + 1) % z], r[j], r[(j + 1) % z]).is_some_and(|(t, u)| t > 0.01 && t < 0.99 && u > 0.01 && u < 0.99)
    }))
}

/// where paths meet that part at so narrow an angle that no corner fits between them: a small round place, out of which each of them comes
#[allow(clippy::type_complexity)]
pub fn plaetzchen(m: P, arme: &[Blick], boden: bool) -> (Vec<f32>, Vec<(Vec<[f32; 3]>, Vec<[f32; 3]>, bool)>) {
    let r = 1.2 * arme.iter().map(|a| a.breite(0.0)[0]).fold(0.6f32, f32::max) + 0.5;
    let y = if boden { f32::NAN } else { arme.first().map_or(f32::NAN, |a| a.y(0.0)) };
    let winkel: Vec<f32> = arme.iter().map(|a| { let d = a.weg(); crate::math::atan2(d.1, d.0) }).collect();
    let n = arme.len();
    let ecken = (0..n).map(|i| {
        let von = winkel[i];
        let mut bis = winkel[(i + 1) % n];
        if bis <= von || n == 1 {
            bis += core::f32::consts::TAU;
        }
        let seite = arme[i].breite(0.0)[1].min(arme[(i + 1) % n].breite(0.0)[1]);
        let z = ((bis - von) / 0.45) as usize + 1;
        let kreis = |r: f32| (0..=z).map(|q| { let e = richtung(von + (bis - von) * q as f32 / z as f32); [r * e.0, r * e.1, y] }).collect::<Vec<_>>();
        (kreis(r), kreis(r + seite), false)
    }).collect();
    let _ = m;
    (arme.iter().map(|a| (0.7 * r).min(0.45 * a.k.lang())).collect(), ecken)
}

/// an end where one can turn: a round place about m on the arm's line
#[allow(clippy::type_complexity)]
pub fn wende(m: P, a: &Blick, r: f32, boden: bool) -> (f32, (Vec<[f32; 3]>, Vec<[f32; 3]>, bool)) {
    let l = a.k.lang();
    let b = a.breite(0.0);
    let r = r.max(b[0] + 0.5);
    let ab = (sqrt_fast((r + 1.5) * (r + 1.5) - b[0] * b[0]) + 1.0).min(0.7 * l);
    let y = if boden { f32::NAN } else { a.y(0.0) };
    let d = a.weg();
    let w0 = crate::math::atan2(d.1, d.0);
    // (from the arm's right edge round to its left one)
    let auf = crate::math::atan2(b[0] + 0.8, sqrt_fast(r * r - b[0] * b[0]).max(0.5));
    let mut v = (vec![], vec![], a.k.profil.bord);
    let hin_p = |v: &mut (Vec<[f32; 3]>, Vec<[f32; 3]>, bool), p: P, q: P, y: f32| {
        v.0.push([p.0 - m.0, p.1 - m.1, y]);
        v.1.push([q.0 - m.0, q.1 - m.1, y]);
    };
    hin_p(&mut v, a.rand(ab, 1.0, false), a.rand(ab, 1.0, true), if boden { y } else { a.y(ab) });
    let z = 18;
    for i in 0..=z {
        let w = w0 + auf + (core::f32::consts::TAU - 2.0 * auf) * i as f32 / z as f32;
        let e = richtung(w);
        hin_p(&mut v, hin(m, e, r), hin(m, e, r + b[1]), y);
    }
    hin_p(&mut v, a.rand(ab, -1.0, false), a.rand(ab, -1.0, true), if boden { y } else { a.y(ab) });
    (ab, v)
}

/// a roundabout's outer edge, its island: half as wide (m)
pub const KREISEL: [f32; 2] = [15.0, 8.0];
/// so far from its middle an arm's own strip ends
pub const KREISEL_AB: f32 = KREISEL[0] + 7.5;

/// a roundabout about m: each arm widens into the ring, between two of them the ring's own edge
#[allow(clippy::type_complexity)]
pub fn kreisel(m: P, arme: &[Blick], boden: bool) -> (Vec<f32>, Vec<(Vec<[f32; 3]>, Vec<[f32; 3]>, bool)>) {
    let r = KREISEL[0];
    let n = arme.len();
    let ab: Vec<f32> = arme.iter().map(|a| KREISEL_AB.min(0.5 * a.k.lang() - 0.2)).collect();
    let mut ecken = Vec::with_capacity(n);
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (&arme[i], &arme[j]);
        let winkel = |x: &Blick| { let d = x.weg(); crate::math::atan2(d.1, d.0) };
        let (wa, mut wb) = (winkel(a), winkel(b));
        while wb <= wa + 0.01 {
            wb += core::f32::consts::TAU;
        }
        let (ba, bb) = (a.breite(ab[i]), b.breite(ab[j]));
        // (where the ring's own edge begins and ends)
        let auf = |b: f32| (b + 3.4) / r;
        let (mut u, mut o) = (wa + auf(ba[0]), wb - auf(bb[0]));
        if o < u + 0.05 {
            (u, o) = (0.5 * (u + o) - 0.03, 0.5 * (u + o) + 0.03);
        }
        let y = |k: &Blick, t: f32| if boden { f32::NAN } else { k.y(t) };
        let ym = if boden { f32::NAN } else { a.y(0.0) };
        let (mut innen_p, mut aussen_p) = (Vec::new(), Vec::new());
        let mut hin_p = |p: P, q: P, y: f32| {
            innen_p.push([p.0 - m.0, p.1 - m.1, y]);
            aussen_p.push([q.0 - m.0, q.1 - m.1, y]);
        };
        // (the bend into the ring: from the arm's edge, over the point where that edge would meet it)
        let bogen = |x: &Blick, seite: f32, t0: f32, w: f32, b: [f32; 2], q: f32| {
            let t = |r: f32, b: f32| sqrt_fast((r * r - b * b).max(1.0));
            let e = richtung(w);
            let kurve = |a: P, c: P, z: P| mi(mi(a, c, q), mi(c, z, q), q);
            (kurve(x.rand(t0, seite, false), x.ort(t(r, b[0]), seite * b[0]), hin(m, e, r)), kurve(x.rand(t0, seite, true), x.ort(t(r + b[1], b[0] + b[1]), seite * (b[0] + b[1])), hin(m, e, r + b[1])))
        };
        for q in 0..5 {
            let q = q as f32 / 5.0;
            let (p, h) = bogen(a, 1.0, ab[i], u, ba, q);
            hin_p(p, h, y(a, ab[i]) + (ym - y(a, ab[i])) * q);
        }
        let z = ((o - u) * r / 2.6) as usize + 1;
        for q in 0..=z {
            let t = q as f32 / z as f32;
            let e = richtung(u + (o - u) * t);
            hin_p(hin(m, e, r), hin(m, e, r + ba[1] + (bb[1] - ba[1]) * t), ym);
        }
        for q in (0..5).rev() {
            let q = q as f32 / 5.0;
            let (p, h) = bogen(b, -1.0, ab[j], o, bb, q);
            hin_p(p, h, y(b, ab[j]) + (ym - y(b, ab[j])) * q);
        }
        ecken.push((innen_p, aussen_p, a.k.profil.bord || b.k.profil.bord));
    }
    (ab, ecken)
}
