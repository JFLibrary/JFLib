//! Where one gets onto a motorway: slip roads to the main roads that cross it, a clover leaf where two motorways cross.
//!
//! A slip road begins as a lane beside the motorway: a wedge at first (Strasse::keil), then as wide as it stays, edge to edge with the
//! motorway and at its height; then it leaves it in a long bend.  On the crossing road it ends in a junction like any other.

use crate::netz::{kreuzt, Linie, Netz, Raster, Strasse, RAMPE_HALB};
use crate::siedlung::geo::*;
use crate::typen::{Klasse, P};
use crate::wasser::Wasser;
use alloc::vec::Vec;

/// (m from the crossing) the lane beside the motorway begins, leaves it; the slip roads meet the crossing road
const ANSCHLUSS: [f32; 3] = [430.0, 280.0, 125.0];
const KREUZ: [f32; 2] = [590.0, 430.0];
const KEIL: f32 = 45.0;
/// a leaf's radius, where the lanes before and behind it begin
const BLATT: [f32; 2] = [62.0, 36.0];

/// a way with how far along it each point is
struct Zug<'a> {
    s: &'a Strasse,
    weg: Vec<f32>,
}

struct Stelle {
    p: P,
    y: f32,
    d: P,
    bruecke: bool,
}

impl Zug<'_> {
    fn neu(s: &Strasse) -> Zug<'_> {
        let mut weg = Vec::with_capacity(s.punkte.len());
        let mut l = 0.0;
        for (i, p) in s.punkte.iter().enumerate() {
            if i > 0 {
                l += abstand(s.punkte[i - 1], *p);
            }
            weg.push(l);
        }
        Zug { s, weg }
    }

    fn an(&self, l: f32) -> Option<Stelle> {
        let n = self.weg.len();
        if l < 0.0 || l > self.weg[n - 1] {
            return None;
        }
        let i = self.weg.partition_point(|w| *w < l).clamp(1, n - 1);
        let t = ((l - self.weg[i - 1]) / (self.weg[i] - self.weg[i - 1]).max(1e-3)).clamp(0.0, 1.0);
        let p = &self.s.punkte;
        // (which way: from the pieces round it, so that a lane beside it bends as softly as it does)
        let d = |i: usize| einheit(minus(p[(i + 1).min(n - 1)], p[i.saturating_sub(1)]));
        Some(Stelle { p: mi(p[i - 1], p[i], t), y: self.s.y[i - 1] + (self.s.y[i] - self.s.y[i - 1]) * t, d: einheit(mi(d(i - 1), d(i), t)), bruecke: self.s.bruecke[i - 1] || self.s.bruecke[i] || self.s.tunnel[i] })
    }
}

/// the lane beside a motorway from `von` to `bis` (m along it): its middle, its heights; it begins as a wedge
fn spur(z: &Zug, von: f32, bis: f32, n_seite: f32) -> Option<(Vec<P>, Vec<f32>)> {
    let l = (bis - von).abs();
    let n = (l / 9.0) as usize + 1;
    let (mut p, mut y) = (Vec::new(), Vec::new());
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let q = z.an(von + (bis - von) * t)?;
        if q.bruecke {
            return None;
        }
        let halb = RAMPE_HALB * (l * t / KEIL).min(1.0);
        p.push(hin(q.p, innen(q.d), n_seite * (z.s.halb + halb)));
        y.push(q.y);
    }
    Some((p, y))
}

/// where the lane bends away it keeps the motorway's height until there is a strip of land between them (`wer`: its points from the lane's end on, `l`: m
/// along the motorway there)
fn mitgehen(z: &Zug, mut l: f32, p: &[P], wer: impl Iterator<Item = usize>, fest: &mut Vec<(u32, f32)>) {
    for i in wer {
        for _ in 0..3 {
            let Some(q) = z.an(l) else { return };
            l += skalar(minus(p[i], q.p), q.d);
        }
        let Some(q) = z.an(l) else { return };
        if abstand(q.p, p[i]) > z.s.halb + RAMPE_HALB + 3.0 {
            return;
        }
        fest.push((i as u32, q.y));
    }
}

fn bezier(a: P, b: P, c: P, d: P, je: f32) -> Vec<P> {
    let n = ((abstand(a, b) + abstand(b, c) + abstand(c, d)) / je) as usize + 1;
    (0..=n).map(|i| {
        let t = i as f32 / n as f32;
        let (x, y, z) = (mi(a, b, t), mi(b, c, t), mi(c, d, t));
        mi(mi(x, y, t), mi(y, z, t), t)
    }).collect()
}

/// round the outside of a corner between two motorways: from the lane beside the one, some way from where they meet (m along both), in one bend to that
/// beside the other (`v`: which way along each; `eng`: so much nearer to the corner than usual, where a bridge leaves no room for more)
fn aussen(z: [&Zug; 2], s: [f32; 2], v: [f32; 2], eng: f32) -> Option<Linie> {
    let kreuz = KREUZ.map(|k| k * eng);
    let (ma, mb) = (z[0].an(s[0])?, z[1].an(s[1])?);
    let (ea, eb) = (mal(ma.d, v[0]), mal(mb.d, v[1]));
    let sa = if skalar(innen(ma.d), eb) > 0.0 { 1.0f32 } else { -1.0 };
    let sb = if skalar(innen(mb.d), ea) > 0.0 { 1.0f32 } else { -1.0 };
    let (mut p, y) = spur(z[0], s[0] + v[0] * kreuz[0], s[0] + v[0] * kreuz[1], sa)?;
    let (q, w) = spur(z[1], s[1] + v[1] * kreuz[0], s[1] + v[1] * kreuz[1], sb)?;
    let (x, u) = (p[p.len() - 1], q[q.len() - 1]);
    let (da, db) = (z[0].an(s[0] + v[0] * kreuz[1])?.d, z[1].an(s[1] + v[1] * kreuz[1])?.d);
    let zug = 0.5 * abstand(x, u);
    let mut fest: Vec<(u32, f32)> = y.iter().enumerate().map(|(i, y)| (i as u32, *y)).collect();
    p.extend(bezier(x, hin(x, da, -v[0] * zug), hin(u, db, -v[1] * zug), u, 9.0).into_iter().skip(1));
    let m = p.len() - 1;
    p.extend(q.iter().rev().skip(1));
    fest.extend(w.iter().rev().enumerate().map(|(i, y)| ((m + i) as u32, *y)));
    mitgehen(z[0], s[0] + v[0] * kreuz[1], &p, y.len()..m, &mut fest);
    mitgehen(z[1], s[1] + v[1] * kreuz[1], &p, (y.len()..m).rev(), &mut fest);
    Some(rampe(p, fest, Vec::new(), [KEIL; 2]))
}

fn rampe(p: Vec<P>, fest: Vec<(u32, f32)>, knoten: Vec<(u32, u32)>, keil: [f32; 2]) -> Linie {
    Linie { klasse: Klasse::Neben, p, knoten, rampe: true, keil, fest, ..Linie::default() }
}

impl Netz {
    /// the slip roads -> their lines; junctions on the crossing roads with their heights
    pub(crate) fn anschluesse(&mut self, w: &Wasser, raster: &Raster) -> (Vec<Linie>, Vec<(u32, f32)>) {
        // ---- where main roads and motorways cross motorways: which way, how far along both
        let mut orte: Vec<(P, usize, f32, usize, f32)> = Vec::new();
        let wege: Vec<Vec<f32>> = self.strassen.iter().map(|s| if matches!(s.klasse, Klasse::Autobahn | Klasse::Haupt) { Zug::neu(s).weg } else { Vec::new() }).collect();
        // (the pieces' numbers: each way's begin where those of the way before end)
        let mut ab: Vec<u32> = Vec::new();
        let mut z = 0;
        for s in &self.strassen {
            ab.push(z);
            z += s.punkte.len() as u32 - 1;
        }
        for (nr, s) in self.strassen.iter().enumerate().filter(|(_, s)| matches!(s.klasse, Klasse::Autobahn | Klasse::Haupt)) {
            for i in 1..s.punkte.len() {
                let (a, b) = (s.punkte[i - 1], s.punkte[i]);
                for z in raster.zellen([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                    for &t in &raster.v[z] {
                        let u = self.stuecke[t as usize];
                        if u.klasse != Klasse::Autobahn || u.strasse as usize == nr {
                            continue;
                        }
                        let Some((q, v)) = kreuzt(a, b, u.a, u.b) else { continue };
                        let sinus = kreuz(einheit(minus(b, a)), einheit(minus(u.b, u.a))).abs();
                        let (yo, yu) = (s.y[i - 1] + (s.y[i] - s.y[i - 1]) * q, u.y[0] + (u.y[1] - u.y[0]) * v);
                        if sinus < 0.66 || yo < yu + 3.0 {
                            continue;
                        }
                        let (m, k) = (u.strasse as usize, (t - ab[u.strasse as usize]) as usize);
                        orte.push((mi(a, b, q), nr, wege[nr][i - 1] + q * (wege[nr][i] - wege[nr][i - 1]), m, wege[m][k] + v * (wege[m][k + 1] - wege[m][k])));
                    }
                }
            }
        }
        // ---- where a motorway ends on another: it ends before it, two ways lead on round both corners
        let mut da: Vec<P> = Vec::new();
        let mut out: Vec<Linie> = Vec::new();
        let mut gekuerzt: Vec<(usize, bool, f32)> = Vec::new();
        for nr in 0..self.strassen.len() {
            let s = &self.strassen[nr];
            if s.klasse != Klasse::Autobahn || s.rampe {
                continue;
            }
            for hinten in [false, true] {
                let e = if hinten { s.punkte[s.punkte.len() - 1] } else { s.punkte[0] };
                let haupt = (0..self.strassen.len()).filter(|&o| o != nr && self.strassen[o].klasse == Klasse::Autobahn && !self.strassen[o].rampe).find_map(|o| { let (d, l) = an_linie(&self.strassen[o].punkte, e); (d < 3.0).then_some((o, l)) });
                let Some((o, l)) = haupt else { continue };
                let (a, b) = (Zug::neu(s), Zug::neu(&self.strassen[o]));
                let ganz = a.weg[a.weg.len() - 1];
                let (von, v) = if hinten { (ganz, -1.0f32) } else { (0.0, 1.0) };
                // (no bridge, no tunnel where it is cut off)
                // (a little to one side where a bridge is in the way)
                'enger: for (eng, neben) in [1.0f32, 0.8, 0.62, 0.48].into_iter().flat_map(|e| [0.0f32, 0.35, -0.35, 0.62, -0.62].map(|n| (e, n * KREUZ[1] * e))) {
                    let schnitt = KREUZ[1] * eng - 40.0;
                    if ganz < 2.5 * KREUZ[0] * eng || a.an(von + v * schnitt).is_none_or(|q| q.bruecke) {
                        continue;
                    }
                    let neu: Vec<Linie> = [-1.0f32, 1.0].iter().filter_map(|w| aussen([&a, &b], [von, l + neben], [v, *w], eng)).collect();
                    if neu.len() == 2 {
                        out.extend(neu);
                        da.push(e);
                        gekuerzt.push((nr, hinten, schnitt));
                        break 'enger;
                    }
                }
            }
        }
        // (the crossings of two motorways first)
        orte.sort_by_key(|o| self.strassen[o.1].klasse);
        let mut hoehen = Vec::new();
        for (c, oben, s_oben, unten, s_unten) in orte {
            if da.iter().any(|d| abstand(*d, c) < 3000.0) {
                continue;
            }
            let frei = |l: &Linie, eigen: [usize; 2]| l.p.iter().enumerate().step_by(2).all(|(i, &q)| {
                if w.nass(q.0, q.1, 6.0) {
                    return false;
                }
                // (it stays on its side of both: only its last steps lead onto the crossing road)
                if let Some(&n) = l.p.get(i + 2).filter(|_| i + 5 < l.p.len()) {
                    let k = [q.0.min(n.0), q.1.min(n.1), q.0.max(n.0), q.1.max(n.1)];
                    if raster.zellen(k).flat_map(|z| &raster.v[z]).any(|&t| { let t = &self.stuecke[t as usize]; eigen.contains(&(t.strasse as usize)) && crate::netz::kreuzt(q, n, t.a, t.b).is_some() }) {
                        return false;
                    }
                }
                let weit_weg = |r: f32| raster.zellen([q.0 - 24.0, q.1 - 24.0, q.0 + 24.0, q.1 + 24.0]).flat_map(|z| &raster.v[z]).all(|&t| { let t = &self.stuecke[t as usize]; eigen.contains(&(t.strasse as usize)) || lot(q, t.a, t.b).0 > (t.halb + r) * (t.halb + r) });
                i + 2 >= l.p.len() || weit_weg(12.0)
            });
            if self.strassen[oben].klasse == Klasse::Autobahn {
                let Some(l) = self.kleeblatt(oben, s_oben, unten, s_unten) else { continue };
                if l.iter().all(|l| frei(l, [oben, unten])) {
                    da.push(c);
                    out.extend(l);
                }
                continue;
            }
            // ---- the four ends on the crossing road: on this side of the motorway and on that
            let (b, r) = (Zug::neu(&self.strassen[unten]), Zug::neu(&self.strassen[oben]));
            let Some(m) = b.an(s_unten) else { continue };
            let mut ends: Vec<(f32, P, P)> = Vec::new();
            for seite in [-1.0f32, 1.0] {
                let n = mal(innen(m.d), seite);
                let Some(q) = [1.0f32, -1.0].iter().filter_map(|v| r.an(s_oben + v * ANSCHLUSS[2])).find(|q| skalar(minus(q.p, c), n) > 0.0) else { break };
                let andere = self.strassen[oben].knoten.iter().any(|k| abstand(self.strassen[oben].punkte[k.0 as usize], q.p) < 48.0);
                if q.bruecke || andere || r.an(s_oben).is_none() {
                    break;
                }
                ends.push((seite, q.p, q.d));
            }
            if ends.len() < 2 {
                continue;
            }
            let mut neu: Vec<(Linie, P)> = Vec::new();
            for vor in [-1.0f32, 1.0] {
                for &(seite, e, d) in &ends {
                    let Some((mut p, y)) = spur(&b, s_unten + vor * ANSCHLUSS[0], s_unten + vor * ANSCHLUSS[1], seite) else { break };
                    let Some(a) = b.an(s_unten + vor * ANSCHLUSS[1]) else { break };
                    let von = p[p.len() - 1];
                    let hin_c = mal(a.d, -vor);
                    let n1 = { let n = innen(d); if skalar(minus(von, e), n) < 0.0 { mal(n, -1.0) } else { n } };
                    let zug = 0.42 * abstand(von, e);
                    p.extend(bezier(von, hin(von, hin_c, zug), hin(e, n1, zug), e, 9.0).into_iter().skip(1));
                    let mut fest: Vec<(u32, f32)> = y.iter().enumerate().map(|(i, y)| (i as u32, *y)).collect();
                    mitgehen(&b, s_unten + vor * ANSCHLUSS[1], &p, y.len()..p.len(), &mut fest);
                    neu.push((rampe(p, fest, Vec::new(), [KEIL, 0.0]), e));
                }
            }
            if neu.len() < 4 || !neu.iter().all(|l| frei(&l.0, [oben, unten])) {
                continue;
            }
            da.push(c);
            for (mut l, e) in neu {
                let (k, q, y) = self.knoten_auf(oben, e);
                let n = l.p.len() - 1;
                l.p[n] = q;
                l.knoten.push((n as u32, k));
                l.fest.push((n as u32, y));
                hoehen.push((k, y));
                out.push(l);
            }
        }
        for (nr, hinten, um) in gekuerzt {
            self.kuerzen(nr, hinten, um, ab[nr] as usize);
        }
        (out, hoehen)
    }

    /// a way loses so many metres at one of its ends, with what was built there (`ab`: the first of its pieces)
    fn kuerzen(&mut self, nr: usize, hinten: bool, um: f32, ab: usize) {
        let s = &mut self.strassen[nr];
        let n = s.punkte.len();
        let weg = Zug::neu(s).weg;
        let bleibt = |i: usize| if hinten { weg[n - 1] - weg[i] > um } else { weg[i] > um };
        let (Some(a), Some(b)) = ((0..n).find(|&i| bleibt(i)), (0..n).rev().find(|&i| bleibt(i))) else { return };
        let fort: Vec<P> = (0..n).filter(|&i| i < a || i > b).map(|i| s.punkte[i]).collect();
        s.punkte = s.punkte[a..=b].to_vec();
        s.y = s.y[a..=b].to_vec();
        s.bruecke = s.bruecke[a..=b].to_vec();
        s.tunnel = s.tunnel[a..=b].to_vec();
        s.knoten.retain(|k| (a..=b).contains(&(k.0 as usize)));
        for k in &mut s.knoten {
            k.0 -= a as u32;
        }
        let weg_ist = |p: P| fort.contains(&p);
        self.bruecken.retain(|b| b.klasse != Klasse::Autobahn || !weg_ist(b.linie[b.linie.len() / 2].0));
        self.tunnel.retain(|t| t.strasse as usize != nr || !weg_ist(t.linie[t.linie.len() / 2].0));
        // (nothing goes over it or under it there any more)
        for i in (0..n - 1).filter(|&i| i < a || i >= b) {
            let t = &mut self.stuecke[ab + i];
            (t.tunnel, t.y) = (true, [-1000.0; 2]);
        }
    }

    /// two motorways cross: in each of the four corners a way round the outside and a leaf
    fn kleeblatt(&self, oben: usize, s_oben: f32, unten: usize, s_unten: f32) -> Option<Vec<Linie>> {
        let (a, b) = (Zug::neu(&self.strassen[oben]), Zug::neu(&self.strassen[unten]));
        let (ma, mb) = (a.an(s_oben)?, b.an(s_unten)?);
        let c = mb.p;
        let mut out = Vec::new();
        for va in [-1.0f32, 1.0] {
            for vb in [-1.0f32, 1.0] {
                // (this corner lies between the ray `ea` along the upper way and `eb` along the lower one)
                let (ea, eb) = (mal(ma.d, va), mal(mb.d, vb));
                let sa = if skalar(innen(ma.d), eb) > 0.0 { 1.0f32 } else { -1.0 };
                let sb = if skalar(innen(mb.d), ea) > 0.0 { 1.0f32 } else { -1.0 };
                // ---- round the outside
                out.push(aussen([&a, &b], [s_oben, s_unten], [va, vb], 1.0)?);
                // ---- the leaf: a circle that touches both lanes, round it the long way
                let sinus = kreuz(ea, eb).abs();
                let r = BLATT[0];
                let mitte = |k: P| {
                    // (as the ways run there, not as they do at the crossing: its middle as far from both as it must be)
                    let mut k = k;
                    for _ in 0..6 {
                        for (z, s, v, seite, d) in [(&a, s_oben, va, sa, ma.d), (&b, s_unten, vb, sb, mb.d)] {
                            let q = z.an(s + v * skalar(minus(k, c), mal(d, v)).max(20.0))?;
                            let ab = skalar(minus(k, q.p), mal(innen(q.d), seite));
                            k = hin(k, mal(innen(q.d), seite), z.s.halb + RAMPE_HALB + r - ab);
                        }
                    }
                    Some(k)
                };
                let k = mitte(plus(c, mal(plus(ea, eb), (r + 18.0) / sinus)))?;
                let fuss = |z: &Zug, s: f32, v: f32, d: P| -> Option<f32> {
                    let mut l = s + v * skalar(minus(k, c), mal(d, v));
                    for _ in 0..4 {
                        let q = z.an(l)?;
                        l += skalar(minus(k, q.p), q.d);
                    }
                    Some(l)
                };
                let (la, lb) = (fuss(&a, s_oben, va, ma.d)?, fuss(&b, s_unten, vb, mb.d)?);
                let (mut p, y) = spur(&b, s_unten + vb * BLATT[1], lb, sb)?;
                let (q, z) = spur(&a, s_oben + va * BLATT[1], la, sa)?;
                let (t0, t1) = (einheit(minus(p[p.len() - 1], k)), einheit(minus(q[q.len() - 1], k)));
                // (first the way the lane runs: eb)
                let um = if kreuz(t0, eb) > 0.0 { 1.0f32 } else { -1.0 };
                let zwischen = crate::math::atan2(kreuz(t0, t1) * um, skalar(t0, t1));
                let ganz = if zwischen > 0.0 { zwischen } else { zwischen + core::f32::consts::TAU };
                let n = (ganz * r / 8.0) as usize + 1;
                let mut fest: Vec<(u32, f32)> = y.iter().enumerate().map(|(i, y)| (i as u32, *y)).collect();
                p.extend((1..n).map(|i| hin(k, gedreht(t0, um * ganz * i as f32 / n as f32), r)));
                let m = p.len();
                p.extend(q.iter().rev());
                fest.extend(z.iter().rev().enumerate().map(|(i, y)| ((m + i) as u32, *y)));
                mitgehen(&b, lb, &p, y.len()..m, &mut fest);
                mitgehen(&a, la, &p, (y.len()..m).rev(), &mut fest);
                out.push(rampe(p, fest, Vec::new(), [KEIL.min(30.0); 2]));
            }
        }
        Some(out)
    }
}
