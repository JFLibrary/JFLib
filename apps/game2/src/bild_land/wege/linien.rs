// bild_land/wege/linien -- every way a wheel goes on as one kind of line: the region's roads, the places' streets, and where they meet
//
//   Linie     its middle, how high it lies, how far across, what it is made of
//   Knoten    a place where lines meet: one goes through (the better one), the others end on it in a mouth with rounded corners
//   Netzplan  all of them, once for the whole region; for each line where its own surface begins, where its sides are open, where the paint
//             of its texture has to give way
//
// What a junction looks like is asked for by whoever builds a square (Netzplan::muendung): the plan keeps only the lengths along the lines.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use landstrich::netz::Klasse;
use landstrich::typen::{Belag, Gassenart};
use landstrich::Landstrich;
use physics::math::sqrt;
use rt::sync::SpinLock;

pub type V2 = [f64; 2];

pub fn plus(a: V2, b: V2, k: f64) -> V2 {
    [a[0] + b[0] * k, a[1] + b[1] * k]
}

pub fn weit(a: V2, b: V2) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1]];
    sqrt(d[0] * d[0] + d[1] * d[1])
}

fn einheit(a: V2) -> V2 {
    let l = sqrt(a[0] * a[0] + a[1] * a[1]).max(1e-9);
    [a[0] / l, a[1] / l]
}

fn skalar(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// to the left of a way (x east, z south: north of one that runs east)
pub fn links(r: V2) -> V2 {
    [r[1], -r[0]]
}

/// what a way is made of
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Art {
    Autobahn,
    Haupt,
    Neben,
    Rampe,
    Weg,
    Feldweg,
    Waldweg,
    /// streets: asphalt with a line in its middle, without; stones, cobbles, slabs, gravel, earth
    Strich,
    Asphalt,
    Pflaster,
    Kopfstein,
    Platten,
    Kies,
    Erde,
}

pub struct Linie {
    pub p: Vec<V2>,
    /// its surface; empty: it lies on the ground (NAN: there it does)
    pub y: Vec<f32>,
    /// how far along it each point is
    pub s: Vec<f32>,
    /// at each point to its left, so long that a strip keeps its width in a bend
    pub q: Vec<[f32; 2]>,
    pub halb: f32,
    /// a pavement (`bord`: with a kerb) or a verge on each side
    pub seite: f32,
    pub bord: bool,
    pub art: Art,
    /// of a place's streets: Gassenart
    pub gasse: Option<Gassenart>,
    /// who goes through where two meet: the smaller
    pub rang: u8,
    /// from .. to on a bridge or in a tunnel
    pub hoch: Vec<[f32; 2]>,
    /// how wide it is (half, a side) where it begins, where it ends, if not as elsewhere: it goes on in another
    pub ende: [Option<[f32; 2]>; 2],
    /// not its own surface: a mouth lies there
    pub aus: Vec<[f32; 2]>,
    /// its own surface, but plain: a junction paints its own lines
    pub glatt: Vec<[f32; 2]>,
    /// where its right, its left side is open
    pub offen: [Vec<[f32; 2]>; 2],
}

/// a line that leaves a junction
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub linie: u32,
    /// where on it the junction lies, which way it leaves (1: towards the line's end)
    pub s: f32,
    pub hin: f32,
    /// how far it goes on that way, how far to its next junction
    pub lang: f32,
}

pub struct Knoten {
    pub ort: V2,
    /// the two that go through, then those that end on them
    pub arme: Vec<Arm>,
}

#[derive(Default)]
pub struct Netzplan {
    pub linien: Vec<Linie>,
    pub knoten: Vec<Knoten>,
    /// for each road of the region its line (u32::MAX: none, a railway)
    pub strassen: Vec<u32>,
    /// the lines' pieces (line, its end's point) and where they lie
    pub stuecke: Vec<(u32, u32)>,
    pub korb: landstrich::Verzeichnis,
    /// the bridges of the places' streets, with their heights
    pub ortsbruecken: Vec<landstrich::typen::Bruecke>,
}

/// a point of a way's surface
#[derive(Clone, Copy, Debug)]
pub struct Punkt {
    pub p: V2,
    /// f32::NAN: on the ground
    pub y: f32,
}

/// a pavement round a corner: at the kerb, behind it
pub struct Ecke {
    pub innen: Vec<Punkt>,
    pub aussen: Vec<Punkt>,
    pub bord: bool,
}

/// where a line ends on another one
pub struct Muendung {
    /// its outline, once round
    pub rand: Vec<Punkt>,
    pub ecken: [Option<Ecke>; 2],
    /// the rounded edges right and left (as one comes from the junction), from the way through to where the line's own strip begins
    pub kanten: [Vec<Punkt>; 2],
    /// so far from the junction its own strip begins
    pub ab: f32,
    /// how far from it the way through ends on this line's middle
    pub schwelle: f32,
    /// along the way through (from the junction, > 0: along its first arm): from where to where its side is open
    pub offen: [f32; 2],
    /// on which side of the first arm it lies (0 right, 1 left)
    pub seite: usize,
}

impl Linie {
    #[allow(clippy::too_many_arguments)]
    fn neu(p: Vec<V2>, y: Vec<f32>, halb: f32, seite: f32, bord: bool, art: Art, rang: u8, gasse: Option<Gassenart>) -> Linie {
        let mut s = vec![0.0f32; p.len()];
        for i in 1..p.len() {
            s[i] = s[i - 1] + weit(p[i], p[i - 1]) as f32;
        }
        let n = p.len();
        let q = (0..n).map(|i| {
            let a = if i > 0 { einheit([p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]]) } else { [0.0; 2] };
            let b = if i + 1 < n { einheit([p[i + 1][0] - p[i][0], p[i + 1][1] - p[i][1]]) } else { [0.0; 2] };
            let r = einheit(plus(a, b, 1.0));
            let e = links(r);
            // (in a bend longer, but not without end)
            let k = if i > 0 && i + 1 < n { 1.0 / skalar(r, a).clamp(0.55, 1.0) } else { 1.0 };
            [(e[0] * k) as f32, (e[1] * k) as f32]
        }).collect();
        Linie { p, y, s, q, halb, seite, bord, art, gasse, rang, hoch: Vec::new(), ende: [None; 2], aus: Vec::new(), glatt: Vec::new(), offen: Default::default() }
    }

    pub fn lang(&self) -> f32 {
        self.s[self.s.len() - 1]
    }

    /// it goes over a bridge: from bank to bank as high as its deck
    fn ueber(&mut self, b: &landstrich::typen::Bruecke) {
        let am = |p: (f32, f32)| {
            let p = [p.0 as f64, p.1 as f64];
            let mut best = (f64::MAX, 0.0f32);
            for i in 1..self.p.len() {
                let q = lot(p, self.p[i - 1], self.p[i]);
                if q.0 < best.0 {
                    best = (q.0, self.s[i - 1] + (self.s[i] - self.s[i - 1]) * q.1 as f32);
                }
            }
            best.1
        };
        let n = b.linie.len();
        let (s0, s1) = (am(b.linie[0].0), am(b.linie[n - 1].0));
        if s1 - s0 < 1.0 {
            return;
        }
        // (its points and those of the bridge's ends)
        let mut neu: Vec<(f32, V2)> = self.s.iter().copied().zip(self.p.iter().copied()).filter(|q| (q.0 - s0).abs() > 0.3 && (q.0 - s1).abs() > 0.3).collect();
        neu.extend([(s0, self.ort(s0, 0.0)), (s1, self.ort(s1, 0.0))]);
        neu.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let alt = core::mem::take(&mut self.y);
        let y = neu.iter().map(|&(s, _)| {
            if s > s0 - 0.01 && s < s1 + 0.01 {
                b.an((s - s0) / (s1 - s0) * b.lang()).1
            } else if alt.is_empty() {
                f32::NAN
            } else {
                // (another bridge before it)
                let i = self.s.partition_point(|v| *v < s - 0.01).min(alt.len() - 1);
                alt[i]
            }
        }).collect();
        *self = Linie::neu(neu.into_iter().map(|q| q.1).collect(), y, self.halb, self.seite, self.bord, self.art, self.rang, self.gasse);
    }

    /// the piece a length lies on (its end's number), the share of it
    pub fn stelle(&self, s: f32) -> (usize, f64) {
        let i = self.s.partition_point(|v| *v < s).clamp(1, self.s.len() - 1);
        let l = self.s[i] - self.s[i - 1];
        (i, if l > 1e-6 { ((s - self.s[i - 1]) / l).clamp(0.0, 1.0) as f64 } else { 0.0 })
    }

    /// a place on it, `ab` m to the left of its middle
    pub fn ort(&self, s: f32, ab: f64) -> V2 {
        let (i, t) = self.stelle(s);
        self.ort_in(i, t, ab)
    }

    pub fn ort_in(&self, i: usize, t: f64, ab: f64) -> V2 {
        let (a, b, u, v) = (self.p[i - 1], self.p[i], self.q[i - 1], self.q[i]);
        let m = |a: f64, b: f64| a + (b - a) * t;
        [m(a[0], b[0]) + ab * m(u[0] as f64, v[0] as f64), m(a[1], b[1]) + ab * m(u[1] as f64, v[1] as f64)]
    }

    pub fn hoehe(&self, s: f32) -> f32 {
        if self.y.is_empty() {
            return f32::NAN;
        }
        let (i, t) = self.stelle(s);
        self.y[i - 1] + (self.y[i] - self.y[i - 1]) * t as f32
    }

    pub fn richtung(&self, s: f32) -> V2 {
        let (i, _) = self.stelle(s);
        einheit([self.p[i][0] - self.p[i - 1][0], self.p[i][1] - self.p[i - 1][1]])
    }

    /// half its carriageway and a side there: near an end where it goes on in another it becomes as wide as that one
    pub fn breite(&self, s: f32) -> [f32; 2] {
        const UEBER: f32 = 14.0;
        let mut b = [self.halb, self.seite];
        for (e, d) in [(self.ende[0], s), (self.ende[1], self.lang() - s)] {
            if let Some(e) = e && d < UEBER {
                let t = (d / UEBER.min(0.5 * self.lang())).clamp(0.0, 1.0);
                b = [e[0] + (b[0] - e[0]) * t, e[1] + (b[1] - e[1]) * t];
            }
        }
        b
    }

    pub fn oben(&self, s: f32) -> bool {
        self.hoch.iter().any(|h| s > h[0] && s < h[1])
    }
}

impl Arm {
    fn s(&self, t: f32) -> f32 {
        self.s + self.hin * t
    }

    /// a place `t` m along it, `ab` to its left as one leaves the junction
    fn ort(&self, l: &Linie, t: f32, ab: f64) -> V2 {
        l.ort(self.s(t), ab * self.hin as f64)
    }

    fn punkt(&self, l: &Linie, t: f32, ab: f64) -> Punkt {
        Punkt { p: self.ort(l, t, ab), y: l.hoehe(self.s(t)) }
    }

    fn richtung(&self, l: &Linie, t: f32) -> V2 {
        let r = l.richtung(self.s(t.max(0.01)));
        [r[0] * self.hin as f64, r[1] * self.hin as f64]
    }

    fn breite(&self, l: &Linie, t: f32) -> [f32; 2] {
        l.breite(self.s(t))
    }
}

/// where two pieces cross: the shares of both
fn kreuzt(a: V2, b: V2, c: V2, d: V2) -> Option<(f64, f64)> {
    let (r, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let k = r[0] * s[1] - r[1] * s[0];
    if k.abs() < 1e-9 {
        return None;
    }
    let q = [c[0] - a[0], c[1] - a[1]];
    let (t, u) = ((q[0] * s[1] - q[1] * s[0]) / k, (q[0] * r[1] - q[1] * r[0]) / k);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// a corner's curve from a to b that would meet in c
fn bogen(a: Punkt, c: V2, b: Punkt, n: usize) -> Vec<Punkt> {
    (0..=n).map(|i| {
        let t = i as f64 / n as f64;
        let (u, v, w) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
        Punkt { p: [u * a.p[0] + v * c[0] + w * b.p[0], u * a.p[1] + v * c[1] + w * b.p[1]], y: a.y + (b.y - a.y) * t as f32 }
    }).collect()
}

/// how far along the arms a corner is looked for
const REICHT: f32 = 75.0;

impl Netzplan {
    pub fn neu(l: &'static Landstrich) -> Netzplan {
        let mut n = Netzplan::default();
        // ---- the region's roads
        for st in &l.netz.strassen {
            let (art, seite, rang) = match st.klasse {
                Klasse::Bahn => {
                    n.strassen.push(u32::MAX);
                    continue;
                }
                Klasse::Autobahn => (Art::Autobahn, 1.4, 0),
                Klasse::Haupt => (Art::Haupt, 1.4, 1),
                _ if st.rampe => (Art::Rampe, 1.1, 2),
                Klasse::Neben => (Art::Neben, 1.1, 3),
                Klasse::Weg => (Art::Weg, 0.8, 9),
                Klasse::Feldweg => (Art::Feldweg, 0.5, 14),
                Klasse::Waldweg => (Art::Waldweg, 0.0, 12),
            };
            let p: Vec<V2> = st.punkte.iter().map(|p| [p.0 as f64, p.1 as f64]).collect();
            let mut li = Linie::neu(p, st.y.clone(), if st.rampe { 2.9 } else { st.klasse.halb() }, seite, false, art, rang, None);
            // (where it is not on the ground)
            let mut i = 1;
            while i < st.punkte.len() {
                let oben = |i: usize| st.bruecke[i - 1] && st.bruecke[i] || st.tunnel[i - 1] && st.tunnel[i];
                if !oben(i) {
                    i += 1;
                    continue;
                }
                let a = i - 1;
                while i < st.punkte.len() && oben(i) {
                    i += 1;
                }
                li.hoch.push([li.s[a], li.s[i - 1]]);
            }
            n.strassen.push(n.linien.len() as u32);
            n.linien.push(li);
        }
        let der_region = n.linien.len();
        // ---- the places' streets
        let mut orte: Vec<(usize, usize)> = Vec::new();
        for o in &l.orte {
            // (its bridges, in the order of Landstrich::ortsbruecken)
            let ueber: Vec<(usize, landstrich::typen::Bruecke)> = o.bestand.bruecken.iter().filter_map(|b| Some((b.gasse as usize, landstrich::bruecken::ortsbruecke(l, o, b)?))).collect();
            let ab = n.linien.len();
            for (nr, g) in o.bestand.gassen.iter().enumerate().filter(|g| g.1.punkte.len() > 1 && g.1.halb > 0.05) {
                let mut p: Vec<V2> = Vec::with_capacity(g.punkte.len());
                for q in &g.punkte {
                    let q = [o.x as f64 + q.0 as f64, o.z as f64 + q.1 as f64];
                    if p.last().is_none_or(|a| weit(*a, q) > 0.05) {
                        p.push(q);
                    }
                }
                if p.len() < 2 {
                    continue;
                }
                let art = match g.belag {
                    Belag::Asphalt if g.markiert => Art::Strich,
                    Belag::Asphalt => Art::Asphalt,
                    Belag::Pflaster => Art::Pflaster,
                    Belag::Kopfstein => Art::Kopfstein,
                    Belag::Platten => Art::Platten,
                    Belag::Kies => Art::Kies,
                    Belag::Erde => Art::Erde,
                };
                let _ = nr;
                let rang = match g.art { Gassenart::Hauptstrasse | Gassenart::Allee => 4, Gassenart::Strasse => 6, Gassenart::Gasse => 8, Gassenart::Zufahrt => 11, Gassenart::Fussweg => 13 };
                let mut li = Linie::neu(p, Vec::new(), g.halb, g.gehweg, true, art, rang, Some(g.art));
                for (_, b) in ueber.iter().filter(|b| b.0 == nr) {
                    li.ueber(b);
                }
                n.linien.push(li);
            }
            orte.push((ab, n.linien.len()));
            n.ortsbruecken.extend(ueber.into_iter().map(|b| b.1));
        }
        n.knoten_finden(l, der_region, &orte);
        n.zuschneiden();
        n.stuecke = n.linien.iter().enumerate().flat_map(|(i, l)| (1..l.p.len()).map(move |q| (i as u32, q as u32))).collect();
        n.korb = landstrich::Verzeichnis::mit(60.0, &n.stuecke.iter().map(|&(i, q)| {
            let l = &n.linien[i as usize];
            let (a, b, r) = (l.p[q as usize - 1], l.p[q as usize], (l.halb + l.seite + 1.0) as f64);
            [(a[0].min(b[0]) - r) as f32, (a[1].min(b[1]) - r) as f32, (a[0].max(b[0]) + r) as f32, (a[1].max(b[1]) + r) as f32]
        }).collect::<Vec<_>>());
        n
    }

    /// how far a place lies outside the nearest way with its pavement or verge (< 0: on it; f64::MAX: none within a metre)
    pub fn nah(&self, x: f64, z: f64) -> f64 {
        let mut best = f64::MAX;
        for &n in self.korb.an(x as f32, z as f32) {
            let (i, q) = self.stuecke[n as usize];
            let l = &self.linien[i as usize];
            best = best.min(lot([x, z], l.p[q as usize - 1], l.p[q as usize]).0 - (l.halb + if l.bord { l.seite } else { 0.4 * l.seite }) as f64);
        }
        best
    }

    fn knoten_finden(&mut self, l: &'static Landstrich, der_region: usize, orte: &[(usize, usize)]) {
        // (each junction as places on lines; the same place twice is one)
        let mut roh: Vec<(V2, Vec<(u32, f32)>)> = Vec::new();
        // ---- within the places: by themselves, on every core
        let fertig = SpinLock::new(Vec::new());
        let _ = plat::parallel_for(orte.len(), &|o, _| {
            let v = self.in_ort(orte[o].0, orte[o].1);
            if !v.is_empty() {
                fertig.lock().push((o, v));
            }
        });
        let mut fertig = core::mem::take(&mut *fertig.lock());
        fertig.sort_unstable_by_key(|f| f.0);
        roh.extend(fertig.into_iter().flat_map(|f| f.1));
        // ---- the region's roads among themselves: Netz::stuecke are their pieces in turn
        let mut stueck: Vec<(u32, u32)> = Vec::with_capacity(l.netz.stuecke.len());
        for (st, &li) in l.netz.strassen.iter().zip(&self.strassen) {
            stueck.extend((1..st.punkte.len() as u32).map(|i| (li, i)));
        }
        let mut neu: Vec<(V2, Vec<(u32, f32)>)> = Vec::new();
        for li in 0..der_region {
            let a = &self.linien[li];
            for i in 1..a.p.len() {
                let (u, v) = (a.p[i - 1], a.p[i]);
                for &t in l.netz.korb.an(0.5 * (u[0] + v[0]) as f32, 0.5 * (u[1] + v[1]) as f32) {
                    let (lj, j) = stueck[t as usize];
                    if lj == u32::MAX || lj as usize <= li {
                        continue;
                    }
                    let b = &self.linien[lj as usize];
                    let (c, d) = (b.p[j as usize - 1], b.p[j as usize]);
                    if let Some((x, y)) = kreuzt(u, v, c, d) {
                        let (sa, sb) = (a.s[i - 1] + (a.s[i] - a.s[i - 1]) * x as f32, b.s[j as usize - 1] + (b.s[j as usize] - b.s[j as usize - 1]) * y as f32);
                        if (a.hoehe(sa) - b.hoehe(sb)).abs() < 1.6 && !(a.oben(sa) && b.oben(sb)) {
                            neu.push((plus(u, [v[0] - u[0], v[1] - u[1]], x), vec![(li as u32, sa), (lj, sb)]));
                        }
                    }
                }
            }
            // (an end near another way)
            for e in [0, a.p.len() - 1] {
                let p = a.p[e];
                let mut best = (f64::MAX, 0u32, 0.0f32);
                let mut enden: Vec<(u32, f32)> = Vec::new();
                for &t in l.netz.korb.an(p[0] as f32, p[1] as f32) {
                    let (lj, j) = stueck[t as usize];
                    if lj == u32::MAX || lj as usize == li {
                        continue;
                    }
                    let b = &self.linien[lj as usize];
                    let (c, d) = (b.p[j as usize - 1], b.p[j as usize]);
                    let q = lot(p, c, d);
                    let sb = b.s[j as usize - 1] + (b.s[j as usize] - b.s[j as usize - 1]) * q.1 as f32;
                    if (a.y[e] - b.hoehe(sb)).abs() > 1.6 {
                        continue;
                    }
                    let am_ende = sb < 0.5 || sb > b.lang() - 0.5;
                    if am_ende && q.0 < 3.0 {
                        enden.push((lj, if sb < 0.5 { 0.0 } else { b.lang() }));
                    } else if q.0 < best.0 && q.0 < b.halb as f64 + 9.0 && !(a.art == Art::Autobahn) {
                        best = (q.0, lj, sb);
                    }
                }
                let hier = (li as u32, a.s[e]);
                if best.0 < f64::MAX {
                    neu.push((self.linien[best.1 as usize].ort(best.2, 0.0), vec![(best.1, best.2), hier]));
                } else if !enden.is_empty() {
                    enden.push(hier);
                    neu.push((p, enden));
                }
            }
        }
        // ---- where the region's roads go on in a place's streets
        let zelle = |p: V2| ((p[0] / 8.0) as i32, (p[1] / 8.0) as i32);
        let mut tafel: BTreeMap<(i32, i32), Vec<(u32, bool)>> = BTreeMap::new();
        for (li, a) in self.linien.iter().enumerate().take(der_region) {
            for (hinten, e) in [(false, 0), (true, a.p.len() - 1)] {
                tafel.entry(zelle(a.p[e])).or_default().push((li as u32, hinten));
            }
        }
        for li in der_region..self.linien.len() {
            let a = &self.linien[li];
            for e in [0, a.p.len() - 1] {
                let z = zelle(a.p[e]);
                for c in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (z.0 + x, z.1 + y))) {
                    for &(lj, hinten) in tafel.get(&c).map_or(&[][..], |v| &v[..]) {
                        let b = &self.linien[lj as usize];
                        let q = if hinten { b.p[b.p.len() - 1] } else { b.p[0] };
                        if weit(a.p[e], q) < 6.0 {
                            neu.push((a.p[e], vec![(lj, if hinten { b.lang() } else { 0.0 }), (li as u32, a.s[e])]));
                        }
                    }
                }
            }
        }
        roh.extend(neu);
        // ---- places that are one: near together
        let mut korb: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
        let mut knoten: Vec<(V2, Vec<(u32, f32)>)> = Vec::new();
        for (p, v) in roh {
            let nah = if v.iter().all(|x| x.0 as usize >= der_region) { 1.2 } else { 5.0 };
            let z = zelle(p);
            let da = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (z.0 + x, z.1 + y))).flat_map(|c| korb.get(&c).into_iter().flatten().copied()).find(|&k| weit(knoten[k as usize].0, p) < nah);
            let k = da.unwrap_or_else(|| {
                knoten.push((p, Vec::new()));
                korb.entry(z).or_default().push(knoten.len() as u32 - 1);
                knoten.len() as u32 - 1
            });
            for x in v {
                let hier = &mut knoten[k as usize].1;
                if !hier.iter().any(|y| y.0 == x.0 && (y.1 - x.1).abs() < 12.0) {
                    hier.push(x);
                }
            }
        }
        // ---- the arms: who goes through
        for (ort, v) in knoten {
            let mut arme: Vec<Arm> = Vec::new();
            for &(li, s) in &v {
                let l = self.linien[li as usize].lang();
                // (an end that lies a little behind the junction is an end)
                if l - s > 2.5 {
                    arme.push(Arm { linie: li, s, hin: 1.0, lang: l - s });
                }
                if s > 2.5 {
                    arme.push(Arm { linie: li, s, hin: -1.0, lang: s });
                }
            }
            if arme.len() < 2 {
                continue;
            }
            // (the best that goes on; else the two best ends that lie most nearly in a line)
            let r = |a: &Arm| a.richtung(&self.linien[a.linie as usize], 4.0);
            let mut best = (f64::MAX, 0, 1);
            for i in 0..arme.len() {
                for j in i + 1..arme.len() {
                    let (a, b) = (&arme[i], &arme[j]);
                    let (la, lb) = (&self.linien[a.linie as usize], &self.linien[b.linie as usize]);
                    let selbe = a.linie == b.linie;
                    let wert = la.rang.max(lb.rang) as f64 * 10.0 + 9.0 * skalar(r(a), r(b)) - if selbe { 24.0 } else { 0.0 } - (la.halb + lb.halb) as f64 * 0.4;
                    if wert < best.0 {
                        best = (wert, i, j);
                    }
                }
            }
            let (i, j) = (best.1, best.2);
            let (a, b) = (arme[i], arme[j]);
            let mut neu = vec![a, b];
            neu.extend(arme.iter().enumerate().filter(|x| x.0 != i && x.0 != j).map(|x| *x.1));
            self.knoten.push(Knoten { ort, arme: neu });
        }
        // ---- how far to the next junction on each line
        let mut auf: Vec<Vec<f32>> = vec![Vec::new(); self.linien.len()];
        for k in &self.knoten {
            for a in &k.arme {
                auf[a.linie as usize].push(a.s);
            }
        }
        for v in &mut auf {
            v.sort_unstable_by(f32::total_cmp);
        }
        for a in self.knoten.iter_mut().flat_map(|k| k.arme.iter_mut()) {
            for &s in &auf[a.linie as usize] {
                let d = (s - a.s) * a.hin;
                if d > 1.0 {
                    a.lang = a.lang.min(d);
                }
            }
        }
    }

    /// the junctions of a place's streets: they share points, or one ends on another
    fn in_ort(&self, ab: usize, bis: usize) -> Vec<(V2, Vec<(u32, f32)>)> {
        let mut out: Vec<(V2, Vec<(u32, f32)>)> = Vec::new();
        const JE: f64 = 16.0;
        let zelle = |p: V2| (super::floor(p[0] / JE) as i32, super::floor(p[1] / JE) as i32);
        let mut korb: BTreeMap<(i32, i32), Vec<(u32, u32)>> = BTreeMap::new();
        for li in ab..bis {
            let a = &self.linien[li];
            for i in 1..a.p.len() {
                let (u, v) = (zelle([a.p[i - 1][0].min(a.p[i][0]) - 1.5, a.p[i - 1][1].min(a.p[i][1]) - 1.5]), zelle([a.p[i - 1][0].max(a.p[i][0]) + 1.5, a.p[i - 1][1].max(a.p[i][1]) + 1.5]));
                for z in u.1..=v.1 {
                    for x in u.0..=v.0 {
                        korb.entry((x, z)).or_default().push((li as u32, i as u32));
                    }
                }
            }
        }
        for li in ab..bis {
            let a = &self.linien[li];
            for (i, &p) in a.p.iter().enumerate() {
                let rand = i == 0 || i + 1 == a.p.len();
                let mut hier: Vec<(u32, f32)> = Vec::new();
                let mut erster = true;
                for &(lj, j) in korb.get(&zelle(p)).map_or(&[][..], |v| &v[..]) {
                    if lj as usize == li {
                        continue;
                    }
                    let b = &self.linien[lj as usize];
                    let j = j as usize;
                    let q = lot(p, b.p[j - 1], b.p[j]);
                    let ecke = weit(p, b.p[j]).min(weit(p, b.p[j - 1])) < 0.35;
                    // (points in the middle of both: only where they share one)
                    if q.0 < if rand { 1.0 } else { 0.35 } && (rand || ecke) {
                        erster &= (lj as usize) > li || !ecke;
                        let s = b.s[j - 1] + (b.s[j] - b.s[j - 1]) * q.1 as f32;
                        if !hier.iter().any(|h| h.0 == lj && (h.1 - s).abs() < 2.0) {
                            hier.push((lj, s));
                        }
                    }
                }
                if !hier.is_empty() && (erster || rand) {
                    hier.push((li as u32, a.s[i]));
                    out.push((p, hier));
                }
            }
        }
        out
    }

    /// what each junction takes of its lines
    fn zuschneiden(&mut self) {
        // ---- two that end on each other: as wide as each other, across the same way
        for k in 0..self.knoten.len() {
            let [a, b] = [self.knoten[k].arme[0], self.knoten[k].arme[1]];
            if a.linie == b.linie {
                continue;
            }
            let (ra, rb) = (a.richtung(&self.linien[a.linie as usize], 1.0), b.richtung(&self.linien[b.linie as usize], 1.0));
            let (ba, bb) = ({ let l = &self.linien[a.linie as usize]; [l.halb, l.seite] }, { let l = &self.linien[b.linie as usize]; [l.halb, l.seite] });
            let mitte = [0.5 * (ba[0] + bb[0]), if ba[1] < 0.05 || bb[1] < 0.05 { 0.0 } else { 0.5 * (ba[1] + bb[1]) }];
            // (across: half way between the two)
            let r = einheit([rb[0] - ra[0], rb[1] - ra[1]]);
            let e = links(r);
            let f = 1.0 / skalar(r, rb).abs().clamp(0.55, 1.0);
            for (arm, dir) in [(a, -1.0), (b, 1.0)] {
                let l = &mut self.linien[arm.linie as usize];
                let hinten = arm.hin < 0.0;
                let i = if hinten { l.p.len() - 1 } else { 0 };
                // (its own left: along the line, not along the arm)
                let v = dir * arm.hin as f64 * f;
                l.q[i] = [(e[0] * v) as f32, (e[1] * v) as f32];
                l.ende[usize::from(hinten)] = Some(mitte);
                l.p[i] = self.knoten[k].ort;
            }
        }
        // ---- those that end on a way through begin on its middle
        for k in 0..self.knoten.len() {
            for m in 2..self.knoten[k].arme.len() {
                let (a, ort) = (self.knoten[k].arme[m], self.knoten[k].ort);
                let l = &mut self.linien[a.linie as usize];
                let n = l.p.len();
                let (i, j) = if a.s < 0.5 { (0, 1) } else if a.s > l.lang() - 0.5 { (n - 1, n - 2) } else { continue };
                if weit(l.p[i], ort) < 14.0 && weit(l.p[j], ort) > 0.5 {
                    l.p[i] = ort;
                    let r = einheit([l.p[j][0] - ort[0], l.p[j][1] - ort[1]]);
                    let e = links(if i == 0 { r } else { [-r[0], -r[1]] });
                    l.q[i] = [e[0] as f32, e[1] as f32];
                }
            }
        }
        let fertig = SpinLock::new(Vec::new());
        const JE: usize = 64;
        let _ = plat::parallel_for(self.knoten.len().div_ceil(JE), &|n, _| {
            let mut v = Vec::new();
            for k in n * JE..((n + 1) * JE).min(self.knoten.len()) {
                for m in 2..self.knoten[k].arme.len() {
                    if let Some(q) = self.muendung(k, m) {
                        v.push((k, m, q.ab, q.offen, q.seite));
                    }
                }
            }
            fertig.lock().push((n, v));
        });
        let mut fertig = core::mem::take(&mut *fertig.lock());
        fertig.sort_unstable_by_key(|f| f.0);
        if crate::flag("--messen") {
            let mut v: Vec<(f32, usize, usize)> = fertig.iter().flat_map(|f| f.1.iter()).map(|q| (q.2, q.0, q.1)).collect();
            v.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            crate::out(&alloc::format!("  Wege: {} Linien, {} Knoten, {} Mündungen, davon {} länger als 25 m\n", self.linien.len(), self.knoten.len(), v.len(), v.iter().filter(|x| x.0 > 25.0).count()));
            // (`--knoten X,Z`: what lies within 80 m)
            if let Some(q) = crate::arg("--knoten").and_then(|a| a.split_once(',').and_then(|(x, z)| Some([x.parse().ok()?, z.parse().ok()?]))) {
                for k in self.knoten.iter().filter(|k| weit(k.ort, q) < 80.0) {
                    crate::out(&alloc::format!("    Knoten {:.1},{:.1}\n", k.ort[0], k.ort[1]));
                    for a in &k.arme {
                        let l = &self.linien[a.linie as usize];
                        crate::out(&alloc::format!("      {} {:?} {:?} halb {} von {:.1} hin {} lang {:.1} (ganz {:.1}), {} Punkte ab {:.1},{:.1}\n", a.linie, l.art, l.gasse, l.halb, a.s, a.hin, a.lang, l.lang(), l.p.len(), l.p[0][0], l.p[0][1]));
                    }
                }
            }
            for (ab, k, m) in v.iter().filter(|x| self.linien[self.knoten[x.1].arme[x.2].linie as usize].gasse.is_some()).take(6) {
                let kn = &self.knoten[*k];
                crate::out(&alloc::format!("    {:.0},{:.0}: {ab:.1} m, {:?} auf {:?}, Arm {:.0} m\n", kn.ort[0], kn.ort[1], self.linien[kn.arme[*m].linie as usize].art, self.linien[kn.arme[0].linie as usize].art, kn.arme[*m].lang));
            }
        }
        for (k, m, ab, offen, seite) in fertig.into_iter().flat_map(|f| f.1) {
            let [a, b, c] = [self.knoten[k].arme[0], self.knoten[k].arme[1], self.knoten[k].arme[m]];
            let von_bis = |x: f32, y: f32| [x.min(y), x.max(y)];
            let l = &mut self.linien[c.linie as usize];
            l.aus.push(von_bis(c.s - c.hin, c.s + c.hin * ab));
            // (the way through: its side, its paint)
            for (arm, von, bis, s) in [(a, offen[0].max(0.0), offen[1], seite), (b, (-offen[1]).max(0.0), -offen[0], 1 - seite)] {
                if bis <= von {
                    continue;
                }
                let l = &mut self.linien[arm.linie as usize];
                let s = if arm.hin > 0.0 { s } else { 1 - s };
                l.offen[s].push(von_bis(arm.s + arm.hin * von, arm.s + arm.hin * bis));
                l.glatt.push(von_bis(arm.s + arm.hin * (von - 0.5).max(0.0), arm.s + arm.hin * (bis + 2.0)));
            }
        }
        for l in &mut self.linien {
            let lang = l.lang();
            for v in [&mut l.aus, &mut l.glatt].into_iter().chain(l.offen.iter_mut()) {
                vereinen(v, lang);
            }
        }
    }

    /// the mouth of an arm that ends on the way through
    pub fn muendung(&self, k: usize, m: usize) -> Option<Muendung> {
        let kn = &self.knoten[k];
        let c = kn.arme[m];
        let lc = &self.linien[c.linie as usize];
        let rc = c.richtung(lc, 3.0);
        // ---- on its right and on its left: which arm of the way through
        let mut wahl = [0usize, 1];
        let r = [0, 1].map(|i| kn.arme[i].richtung(&self.linien[kn.arme[i].linie as usize], 3.0));
        // (the one that lies further round to the left)
        let winkel = |v: V2| { let w = physics::math::atan2(skalar(v, links(rc)), skalar(v, rc)); if w < 0.0 { w + core::f64::consts::TAU } else { w } };
        if winkel(r[0]) < winkel(r[1]) {
            wahl = [1, 0];
        }
        let grenze_c = c.lang.min(REICHT);
        if grenze_c < 1.0 {
            return None;
        }
        // ---- the corner on each side: where its edge leaves the way through for good
        let mut ecken: [(f32, f32, V2, V2); 2] = [(0.0, 0.0, [0.0; 2], [0.0; 2]); 2];
        for (s, z) in [(0usize, -1.0f64), (1, 1.0)] {
            let a = kn.arme[wahl[s]];
            let la = &self.linien[a.linie as usize];
            let grenze_a = a.lang.min(REICHT);
            let mut gefunden: Option<(f32, f32, V2)> = None;
            // (their edges as chains of so long pieces)
            let kette = |arm: &Arm, l: &Linie, bis: f32, z: f64, mehr: bool| -> Vec<(f32, V2)> {
                let n = (bis / 1.5) as usize + 1;
                (0..=n).map(|i| { let t = bis * i as f32 / n as f32; let b = arm.breite(l, t); (t, arm.ort(l, t, z * (b[0] + if mehr { b[1] } else { 0.0 }) as f64)) }).collect()
            };
            let (ec, ea) = (kette(&c, lc, grenze_c, z, false), kette(&a, la, grenze_a, -z, false));
            'suche: for i in 1..ec.len() {
                // (they meet again farther on, where one bends back: that is another matter)
                if gefunden.is_some_and(|g| ec[i - 1].0 > g.0 + 12.0) {
                    break;
                }
                for j in 1..ea.len() {
                    if let Some((t, u)) = kreuzt(ec[i - 1].1, ec[i].1, ea[j - 1].1, ea[j].1) {
                        gefunden = Some((ec[i - 1].0 + (ec[i].0 - ec[i - 1].0) * t as f32, ea[j - 1].0 + (ea[j].0 - ea[j - 1].0) * u as f32, plus(ec[i - 1].1, [ec[i].1[0] - ec[i - 1].1[0], ec[i].1[1] - ec[i - 1].1[1]], t)));
                        continue 'suche;
                    }
                }
            }
            let (t, u, p) = gefunden.unwrap_or_else(|| {
                // (they lie side by side: from where it is out of the other's width)
                let abstand = |p: V2| ea.windows(2).map(|w| lot(p, w[0].1, w[1].1).0).fold(f64::MAX, f64::min);
                let i = (0..ec.len()).min_by(|&i, &j| abstand(ec[i].1).total_cmp(&abstand(ec[j].1))).unwrap_or(0);
                let j = (0..ea.len()).min_by(|&x, &y| weit(ea[x].1, ec[i].1).total_cmp(&weit(ea[y].1, ec[i].1))).unwrap_or(0);
                (ec[i].0, ea[j].0, ea[j].1)
            });
            // the pavements' own corner
            let (gc, ga) = (kette(&c, lc, grenze_c, z, true), kette(&a, la, grenze_a, -z, true));
            let mut aussen = p;
            let t_innen = t;
            'draussen: for i in 1..gc.len() {
                for j in 1..ga.len() {
                    if let Some((t, _)) = kreuzt(gc[i - 1].1, gc[i].1, ga[j - 1].1, ga[j].1) {
                        if gc[i - 1].0 > t_innen + 9.0 {
                            break 'draussen;
                        }
                        aussen = plus(gc[i - 1].1, [gc[i].1[0] - gc[i - 1].1[0], gc[i].1[1] - gc[i - 1].1[1]], t);
                    }
                }
            }
            ecken[s] = (t, u, p, aussen);
        }
        // ---- rounded: as far back on both edges as its radius asks for and there is room
        let stadt = lc.gasse.is_some();
        let radius = match (lc.gasse, lc.art) {
            (Some(Gassenart::Fussweg), _) => 0.6,
            (Some(Gassenart::Zufahrt), _) => 2.0,
            (Some(Gassenart::Gasse), _) => 3.2f32.max(lc.seite + 0.6),
            (Some(_), _) => 5.0f32.max(lc.seite + 0.8),
            (_, Art::Rampe) => 14.0,
            (_, Art::Haupt) => 13.0,
            (_, Art::Neben) => 10.0,
            _ => 6.0,
        };
        let mut kanten: [Vec<Punkt>; 2] = Default::default();
        let mut aussen: [Option<Ecke>; 2] = [None, None];
        let mut ab = 0.0f32;
        let mut zurueck = [(0.0f32, 0.0f32); 2];
        for s in 0..2 {
            let a = kn.arme[wahl[s]];
            let la = &self.linien[a.linie as usize];
            let (t, u, _, _) = ecken[s];
            let cos = skalar(c.richtung(lc, t + 1.0), a.richtung(la, u + 1.0)).clamp(-0.999, 0.999);
            // (1 / tan of half the angle between them)
            let cot = sqrt((1.0 + cos) / (1.0 - cos)) as f32;
            let k = (radius * cot).min(if stadt { 14.0 } else { 34.0 });
            let raum_c = (0.5 * (c.lang.min(REICHT) - t)).max(0.0);
            let raum_a = (0.5 * (a.lang.min(REICHT) - u)).max(0.0);
            let k = k.min(raum_c.max(0.2)).min(raum_a.max(0.2));
            zurueck[s] = (t + k, u + k);
            ab = ab.max(t + k);
        }
        ab = (ab + 0.3).min(c.lang);
        for (s, z) in [(0usize, -1.0f64), (1, 1.0)] {
            let a = kn.arme[wahl[s]];
            let la = &self.linien[a.linie as usize];
            let (_, _, p, q) = ecken[s];
            let (t, u) = zurueck[s];
            let (bc, ba) = (c.breite(lc, t), a.breite(la, u));
            let n = if stadt { 4 } else { 6 };
            let (pa, pc) = (a.punkt(la, u, -z * ba[0] as f64), c.punkt(lc, t, z * bc[0] as f64));
            let mut innen = bogen(pa, p, pc, n);
            // (no higher or lower than its own line on the way)
            if lc.gasse.is_none() {
                let l = weit(pa.p, pc.p).max(0.1);
                for q in &mut innen {
                    let w = (weit(q.p, pa.p) / l.min(4.0)).min(1.0) as f32;
                    q.y = pa.y + (pc.y - pa.y) * w;
                }
            }
            // on along its own edge to where its strip begins
            let weiter = |out: &mut Vec<Punkt>, mehr: f32| {
                let n = ((ab - t) / 6.0) as usize + 1;
                if ab - t > 0.05 {
                    for i in 1..=n {
                        let t = t + (ab - t) * i as f32 / n as f32;
                        let b = c.breite(lc, t);
                        out.push(c.punkt(lc, t, z * (b[0] + mehr * b[1]) as f64));
                    }
                }
            };
            if ba[1] + bc[1] > 0.1 {
                let (ga, gc) = (a.punkt(la, u, -z * (ba[0] + ba[1]) as f64), c.punkt(lc, t, z * (bc[0] + bc[1]) as f64));
                let mut draussen = bogen(ga, q, gc, n);
                for (d, i) in draussen.iter_mut().zip(&innen) {
                    d.y = i.y;
                }
                let mut ganz = innen.clone();
                weiter(&mut ganz, 0.0);
                weiter(&mut draussen, 1.0);
                aussen[s] = Some(Ecke { innen: ganz, aussen: draussen, bord: lc.bord && la.bord || lc.bord && lc.seite > 0.05 });
            }
            weiter(&mut innen, 0.0);
            kanten[s] = innen;
        }
        // ---- its outline: up its right edge, across, down its left edge, back along the way through
        let mut rand: Vec<Punkt> = kanten[0].clone();
        rand.extend(kanten[1].iter().rev());
        for (s, z) in [(1usize, 1.0f64), (0, -1.0)] {
            let a = kn.arme[wahl[s]];
            let la = &self.linien[a.linie as usize];
            let u = zurueck[s].1;
            let n = (u / 5.0) as usize + 1;
            for i in 0..=n {
                let i = if s == 1 { n - i } else { i };
                if i == 0 && s == 0 || i == n {
                    continue;
                }
                let t = u * i as f32 / n as f32;
                // (a little under the way through: its edge bends, the corners' curves must not cross it)
                let h = a.breite(la, t)[0] as f64;
                rand.push(a.punkt(la, t, -z * (h - (0.5 * h).min(1.6))));
            }
        }
        // ---- where the way through ends on this line's middle
        let halb_a = kn.arme[0].breite(&self.linien[kn.arme[0].linie as usize], 0.0)[0];
        let sinus = (rc[0] * r[0][1] - rc[1] * r[0][0]).abs().max(0.2) as f32;
        // (in lengths along the first arm)
        let first_left = wahl[1] == 0;
        let (u_r, u_l) = (zurueck[0].1, zurueck[1].1);
        // the first arm lies on this line's left: from there the line leaves to its right
        let offen = if first_left { [-u_r, u_l] } else { [-u_l, u_r] };
        Some(Muendung { rand, ecken: aussen, kanten, ab, schwelle: (halb_a / sinus).min(ab), offen, seite: usize::from(!first_left) })
    }
}

/// from a place to a piece: how far, the share of the way along it
pub fn lot(p: V2, a: V2, b: V2) -> (f64, f64) {
    let e = [b[0] - a[0], b[1] - a[1]];
    let l = skalar(e, e);
    let t = if l > 1e-9 { (skalar([p[0] - a[0], p[1] - a[1]], e) / l).clamp(0.0, 1.0) } else { 0.0 };
    (weit(p, plus(a, e, t)), t)
}

/// stretches along a line, those that touch as one
fn vereinen(v: &mut Vec<[f32; 2]>, lang: f32) {
    v.retain(|x| x[1] > 0.0 && x[0] < lang);
    v.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out: Vec<[f32; 2]> = Vec::with_capacity(v.len());
    for x in v.iter() {
        match out.last_mut() {
            Some(o) if x[0] <= o[1] + 0.5 => o[1] = o[1].max(x[1]),
            _ => out.push(*x),
        }
    }
    *v = out;
}

/// a stretch without others: the pieces of [a, b] outside (`innen` false) or inside of them
pub fn schneiden(a: f32, b: f32, v: &[[f32; 2]], innen: bool, f: &mut dyn FnMut(f32, f32)) {
    let mut s = a;
    for x in v {
        if x[1] <= a || x[0] >= b {
            continue;
        }
        let (u, o) = (x[0].max(a), x[1].min(b));
        if innen {
            f(u, o);
        } else if u > s + 1e-3 {
            f(s, u);
        }
        s = s.max(o);
    }
    if !innen && b > s + 1e-3 {
        f(s, b);
    }
}
