//! Boats: once the walls along the water are what they are, each lies where one makes a boat fast.  Along a quay, a hand's breadth off its stone, bow and
//! stern at a bollard; beside a jetty; where a place only wished for one (uferzone.rs) and has no wall, a jetty is built for it.  None lies in another,
//! under a bridge, on the bed, in a river that others could not pass any more.  Which kind lies there follows from the water: barges and trawlers at a
//! port, yachts on a lake, a rowing boat on what is hardly more than a brook.

use crate::kai::BLOCK;
use crate::noise::{hash2, unit};
use crate::orte::{Ort, OrtArt};
use crate::seen::Seeart;
use crate::siedlung::geo::*;
use crate::typen::*;
use crate::{Landstrich, Werk};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// how many kinds there are: rowing boat, motor boat, sailing boat, cabin cruiser, excursion boat, trawler, houseboat, barge, ferry
pub const ARTEN: usize = 9;
/// half its beam with its fenders, half its length, its draught (game2_core autos.rs has them too)
const MASSE: [(f32, f32, f32); ARTEN] = [(0.76, 2.14, 0.16), (1.22, 2.92, 0.34), (1.32, 3.72, 0.45), (1.62, 4.30, 0.62), (2.98, 13.0, 0.95), (2.16, 6.20, 1.20), (2.24, 6.02, 0.50), (2.82, 19.2, 1.10), (3.86, 9.60, 0.70)];
const RUDER: usize = 0;
const MOTOR: usize = 1;
const SEGEL: usize = 2;
const KAJUET: usize = 3;
const AUSFLUG: usize = 4;
const KUTTER: usize = 5;
const HAUS: usize = 6;
const KAHN: usize = 7;
const FAEHRE: usize = 8;

/// which kind a boat is
pub fn art(d: &Ding) -> usize {
    ((d.wurf & 15) as usize).min(ARTEN - 1)
}

/// half its beam, half its length; its draught
pub fn mass(d: &Ding) -> (P, f32) {
    let m = MASSE[art(d)];
    ((m.0, m.1), m.2)
}

/// a river as broad as this one sails on, tacking from bank to bank (m)
const SEGELBAR: f32 = 60.0;

/// so much water has to be over the bed where a boat lies: a hand's breadth under its keel, a foot at least (a rowing boat would do with less, but looks aground);
/// where it draws more than half a metre, as much as an empty barge with its flat bottom in the mud has (the beds of the rivers rise gently to their walls)
fn grund(tief: f32) -> f32 {
    (tief + 0.12).clamp(0.34, 0.46)
}

/// a jetty: its middle, half its breadth and length (from its foot 9 m out)
fn steg(d: &Ding) -> (P, P) {
    (hin((d.x, d.z), d.hin, 4.2), (0.95, 5.0))
}

/// what lies there: its middle, the way it looks, half its breadth and length
type Box = (P, P, P);

fn trifft(a: &Box, b: &Box, luft: f32) -> bool {
    kisten(a.0, a.1, a.2.1 + luft, a.2.0 + luft, b.0, b.1, b.2.1, b.2.0, 0.0)
}

struct Hafen<'a> {
    l: &'a Landstrich,
    o: P,
    da: Vec<Box>,
    /// (a boat lies a hand's breadth from its jetty, but well clear of the next boat)
    stege: Vec<Box>,
    neu: Vec<Ding>,
}

/// what the water is like at a place: how broad (a river's; a lake as broad as it is large), is it the sea, does it stand
#[derive(Clone, Copy)]
struct Wasserart {
    breit: f32,
    meer: bool,
    see: bool,
}

impl Hafen<'_> {
    fn wasser(&self, p: P) -> Wasserart {
        let q = plus(self.o, p);
        let w = &self.l.wasser;
        match w.see_nr(q.0, q.1).filter(|s| s.0 < 0.0) {
            Some((_, n)) => { let s = &w.seen[n as usize]; Wasserart { breit: 2.0 * s.r, meer: s.art == Seeart::Meer, see: true } }
            None => Wasserart { breit: w.fluss(q.0, q.1).map_or(0.0, |f| 2.0 * f[2]), meer: false, see: false },
        }
    }

    /// a house over the water (a crane's jib is none)
    fn unter_dach(&self, p: P) -> bool {
        self.l.ortskorb.an(p.0, p.1).iter().any(|&n| {
            let o = &self.l.orte[n as usize];
            o.haeuser_bei(p.0, p.1).iter().map(|&h| &o.bestand.haeuser[h as usize]).filter(|h| h.art != Hausart::Kran).any(|h| o.bestand.teile(h).iter().any(|t| { let (u, v) = t.innen(p.0 - o.x, p.1 - o.z); 2.0 * u.abs() < t.breit && 2.0 * v.abs() < t.tief }))
        })
    }

    /// can a kind lie there: water all about it, deep enough, nothing over it, nobody in it, room to pass beside it (n: away from what it is made fast to; `wand`: a quay)
    fn frei(&self, k: usize, m: P, h: P, n: P, wand: bool) -> bool {
        let (hb, hl, tief) = MASSE[k];
        let (l, w) = (self.l, &self.l.wasser);
        let q = innen(h);
        let zahl = (hl / 1.8) as i32 + 1;
        let mut y = [f32::MAX, f32::MIN];
        for i in -zahl..=zahl {
            let t = i as f32 / zahl as f32;
            // (its bow is pointed)
            let b = hb * if t > 0.55 { 1.0 - 0.8 * (t - 0.55) / 0.45 } else { 1.0 };
            for s in [-1.0f32, 0.0, 1.0] {
                let p = plus(self.o, hin(hin(m, h, t * (hl + 0.3)), q, s * b));
                if !w.nass(p.0, p.1, -0.35) || l.wege.nah(p.0, p.1) < 1.2 || self.unter_dach(p) {
                    return false;
                }
                let Some(e) = w.spiegel(p.0, p.1) else { return false };
                y = [y[0].min(e), y[1].max(e)];
                if s == 0.0 && t.abs() < 0.85 && e - l.hoehe(p.0, p.1) < grund(tief) {
                    return false;
                }
            }
            let p = plus(self.o, hin(hin(m, h, t * hl), n, hb + (2.4 * hb).max(4.0)));
            if !w.nass(p.0, p.1, -0.5) {
                return false;
            }
            let p = plus(self.o, hin(m, h, t * hl));
            if l.netz.korb.an(p.0, p.1).iter().any(|&t| { let t = &l.netz.stuecke[t as usize]; lot(p, t.a, t.b).0 < (t.halb + hb + 2.0) * (t.halb + hb + 2.0) }) {
                return false;
            }
        }
        let ich = (m, h, (hb, hl));
        // (others still get past between it and what lies opposite)
        let vorbei = 2.6 + 0.5 * hb;
        let gasse = (hin(m, n, 0.5 * vorbei), h, (hb + 0.5 * vorbei, 0.8 * hl));
        y[1] - y[0] < 0.14 && (!wand || !self.da.iter().any(|b| trifft(&gasse, b, 0.0))) && !self.da.iter().any(|b| trifft(&ich, b, 0.35)) && !self.stege.iter().any(|b| trifft(&ich, b, 0.05))
    }

    fn hinlegen(&mut self, k: usize, m: P, h: P, w: u32) {
        self.da.push((m, h, (MASSE[k].0, MASSE[k].1)));
        self.neu.push(Ding { x: m.0, z: m.1, hin: h, art: Dingart::Boot, wurf: k as u16 | ((w >> 9) as u16) << 4 });
    }

    /// along a wall: `dicht` of its length taken; `hafen`: a port's
    fn kai(&mut self, p: &[P], dicht: f32, hafen: bool, poller: &mut Vec<P>, salz: u32) {
        let ganz = bogenmass(p);
        let nass = |q: P, r: f32| { let q = plus(self.o, q); self.l.wasser.nass(q.0, q.1, r) };
        let (mitte, d) = an_stelle(p, 0.5 * ganz);
        let see = match (nass(hin(mitte, innen(d), 4.0), 0.0), nass(hin(mitte, innen(d), -4.0), 0.0)) { (true, false) => 1.0f32, (false, true) => -1.0, _ => return };
        let wa = self.wasser(hin(mitte, innen(d), 5.0 * see));
        // (a canal hardly broader than two boats is no harbour)
        let dicht = if wa.see { dicht } else { dicht * (wa.breit / 26.0).clamp(0.25, 1.0) };
        let mut s = 1.5 + 5.0 * unit(hash2((p[0].0 * 4.0) as i32, (p[0].1 * 4.0) as i32, salz), 0);
        let mut i = 0;
        while s < ganz - 4.0 {
            i += 1;
            let w = hash2((mitte.0 * 4.0) as i32 + 131 * i, (mitte.1 * 4.0) as i32, salz ^ 0x51);
            if unit(w, 0) > dicht {
                s += 7.0;
                continue;
            }
            let mut liegt = None;
            for (nr, k) in [wahl(wa, hafen, unit(w, 1)), wahl(wa, hafen, unit(w, 2)), wahl(wa, false, unit(w, 3)), KAJUET, MOTOR, RUDER].into_iter().enumerate() {
                let (hb, hl, _) = MASSE[k];
                // (what no one of this water would have is not put there for want of room either)
                if s + 2.0 * hl > ganz - 0.5 || nr > 2 && (k == KAJUET && wa.breit < 14.0) {
                    continue;
                }
                let r = einheit(minus(an_stelle(p, s + 1.8 * hl).0, an_stelle(p, s + 0.2 * hl).0));
                let n = mal(innen(r), see);
                let m = an_stelle(p, s + hl).0;
                // (how far the wall bends towards it, away from it)
                let zahl = (2.0 * hl / 0.7) as i32 + 2;
                let e = (0..=zahl).map(|i| skalar(minus(an_stelle(p, s + 2.0 * hl * i as f32 / zahl as f32).0, m), n)).fold([f32::MAX, f32::MIN], |a, v| [a[0].min(v), a[1].max(v)]);
                if e[1] - e[0] > 0.9 {
                    continue;
                }
                let o = hin(m, n, e[1] + BLOCK[1] + hb + 0.16 + 0.22 * unit(w, 4));
                let h = if w >> 11 & 1 == 0 { r } else { mal(r, -1.0) };
                if self.frei(k, o, h, n, true) {
                    liegt = Some((k, o, h, n, hl));
                    break;
                }
            }
            let Some((k, o, h, n, hl)) = liegt else { s += 4.0; continue };
            self.hinlegen(k, o, h, w);
            // ---- its bollards on the quay
            for t in [s + 0.12 * hl, s + 1.88 * hl] {
                let q = hin(an_stelle(p, t).0, n, BLOCK[1] - 0.62);
                if poller.iter().all(|a| abstand(*a, q) > 2.6) {
                    poller.push(q);
                    self.neu.push(Ding { x: q.0, z: q.1, hin: n, art: Dingart::Poller, wurf: (w >> 3) as u16 | 0x8000 });
                }
            }
            s += 2.0 * hl + 1.0 + 6.0 * unit(w, 5) * unit(w, 5);
        }
    }

    /// beside a jetty: a boat on either side
    fn am_steg(&mut self, d: &Ding, salz: u32) {
        let w = hash2((d.x * 4.0) as i32, (d.z * 4.0) as i32, salz ^ 0x77);
        let wa = self.wasser(hin((d.x, d.z), d.hin, 7.0));
        for (i, s) in [1.0f32, -1.0].into_iter().enumerate() {
            if unit(w, i as u32) > 0.82 {
                continue;
            }
            let v = unit(w, 2 + i as u32);
            // (one who lives by a large lake's fish)
            let kinds = if wa.see && wa.breit > 900.0 && v > 0.94 { [KUTTER, KAJUET, MOTOR] } else if wa.see && wa.breit > 240.0 { [[SEGEL, MOTOR, RUDER], [MOTOR, SEGEL, RUDER], [SEGEL, RUDER, RUDER], [KAJUET, MOTOR, RUDER]][(v * 3.99) as usize] } else if wa.breit > SEGELBAR { [[SEGEL, MOTOR, RUDER], [MOTOR, RUDER, RUDER], [RUDER, RUDER, RUDER], [KAJUET, SEGEL, RUDER]][(v * 3.99) as usize] } else if wa.breit > 16.0 { [[MOTOR, RUDER, RUDER], [RUDER, RUDER, RUDER], [KAJUET, MOTOR, RUDER]][(v * 2.99) as usize] } else { [RUDER; 3] };
            for k in kinds {
                let (hb, hl, _) = MASSE[k];
                let q = innen(d.hin);
                let n = mal(q, s);
                let h = if w >> (7 + i) & 1 == 0 { d.hin } else { mal(d.hin, -1.0) };
                // (what draws more lies farther out, half its length beyond the jetty's end)
                let m = [(9.0 - hl).max(hl + 1.9), hl + 4.4].map(|t| hin(hin((d.x, d.z), d.hin, t), n, 0.92 + 0.14 + hb)).into_iter().find(|m| self.frei(k, *m, h, n, false));
                if let Some(m) = m {
                    self.hinlegen(k, m, h, w.rotate_left(5 + 9 * i as u32));
                    break;
                }
            }
        }
    }

    /// a jetty for a boat that lies off a bank without a wall: where its foot stands
    fn bauen(&self, d: &Ding) -> Option<Ding> {
        let n = aussen(d.hin);
        let nass = |q: P, r: f32| { let q = plus(self.o, q); self.l.wasser.nass(q.0, q.1, r) };
        let mut t = 0.0;
        while nass(hin((d.x, d.z), n, -t), 0.0) {
            t += 0.25;
            if t > 9.0 {
                return None;
            }
        }
        let fuss = hin((d.x, d.z), n, -t - 0.6);
        let s = Ding { x: fuss.0, z: fuss.1, hin: n, art: Dingart::Steg, wurf: d.wurf };
        let (l, a) = (self.l, plus(self.o, fuss));
        let b = plus(self.o, hin(fuss, n, 6.0));
        let y = l.wasser.spiegel(b.0, b.1)?;
        let (m, g) = steg(&s);
        let frei = [2.5f32, 5.0, 7.5, 10.0].iter().all(|t| { let q = hin(fuss, n, *t); [-1.2f32, 1.2].iter().all(|r| nass(hin(q, d.hin, *r), -0.2)) })
            && (0.0..1.3).contains(&(l.hoehe(a.0, a.1) - y)) && l.wege.nah(a.0, a.1) > 1.0 && l.wege.nah(b.0, b.1) > 3.0 && !self.unter_dach(b)
            && !self.da.iter().chain(&self.stege).any(|b| trifft(&(m, n, g), b, 6.0));
        frei.then_some(s)
    }
}

/// what lies on such a water; v: 0 .. 1
fn wahl(w: Wasserart, hafen: bool, v: f32) -> usize {
    let t: &[(usize, u32)] = match (hafen, w.meer) {
        (true, true) => &[(KAHN, 34), (KUTTER, 34), (FAEHRE, 8), (KAJUET, 10), (AUSFLUG, 6), (MOTOR, 8)],
        (false, true) => &[(KUTTER, 32), (SEGEL, 18), (KAJUET, 20), (MOTOR, 14), (RUDER, 10), (AUSFLUG, 6)],
        (true, false) if w.breit > 26.0 => &[(KAHN, 66), (FAEHRE, 6), (HAUS, 10), (KAJUET, 10), (MOTOR, 8)],
        _ if w.see && w.breit > 700.0 => &[(SEGEL, 24), (RUDER, 17), (MOTOR, 19), (KAJUET, 14), (AUSFLUG, 9), (HAUS, 4), (KUTTER, 13)],
        _ if w.see => &[(RUDER, 68), (MOTOR, 20), (SEGEL, 12)],
        _ if w.breit > SEGELBAR => &[(KAHN, 20), (AUSFLUG, 12), (HAUS, 13), (KAJUET, 17), (MOTOR, 11), (RUDER, 8), (FAEHRE, 5), (KUTTER, 7), (SEGEL, 7)],
        _ if w.breit > 29.0 => &[(KAHN, 14), (AUSFLUG, 11), (HAUS, 17), (KAJUET, 25), (MOTOR, 18), (RUDER, 11), (FAEHRE, 4)],
        _ if w.breit > 22.0 => &[(HAUS, 24), (KAJUET, 27), (MOTOR, 24), (RUDER, 21), (AUSFLUG, 4)],
        _ if w.breit > 12.0 => &[(RUDER, 48), (MOTOR, 36), (KAJUET, 16)],
        _ => &[(RUDER, 88), (MOTOR, 12)],
    };
    let ganz: u32 = t.iter().map(|q| q.1).sum();
    let mut n = (v * ganz as f32) as u32;
    for q in t {
        if n < q.1 {
            return q.0;
        }
        n -= q.1;
    }
    t[0].0
}

/// what comes to a place instead of the boats it wished for
fn ort(l: &Landstrich, o: &Ort, salz: u32) -> Vec<Ding> {
    let b = &o.bestand;
    let wuensche: Vec<&Ding> = b.dinge.iter().filter(|d| d.art == Dingart::Boot).collect();
    let stege: Vec<&Ding> = b.dinge.iter().filter(|d| d.art == Dingart::Steg).collect();
    let mauern: Vec<&Zaun> = b.zaeune.iter().filter(|z| z.art == Zaunart::Kaimauer && z.punkte.len() > 1).collect();
    if wuensche.is_empty() && stege.is_empty() && mauern.is_empty() {
        return Vec::new();
    }
    let kraene: Vec<P> = b.haeuser.iter().filter(|h| h.art == Hausart::Kran).filter_map(|h| b.teile(h).first().map(|t| (t.x, t.z))).collect();
    let mut poller: Vec<P> = Vec::new();
    let mut h = Hafen { l, o: (o.x, o.z), da: Vec::new(), stege: stege.iter().map(|d| { let (m, g) = steg(d); (m, d.hin, g) }).collect(), neu: Vec::new() };
    for (n, z) in mauern.iter().enumerate() {
        let ganz = bogenmass(&z.punkte);
        let bei = |p: P, r: f32| an_linie(&z.punkte, p).0 < r;
        let hafen = kraene.iter().any(|k| bei(*k, 16.0));
        let zahl = wuensche.iter().filter(|d| bei((d.x, d.z), 9.0)).count();
        let dicht = if hafen { 0.62 } else { (zahl as f32 * 12.0 / ganz).min(0.9) };
        if ganz > 9.0 && dicht > 0.0 {
            h.kai(&z.punkte, dicht, hafen, &mut poller, salz ^ (n as u32) << 7);
        }
    }
    for d in &stege {
        h.am_steg(d, salz);
    }
    for d in &wuensche {
        let frei = mauern.iter().all(|z| an_linie(&z.punkte, (d.x, d.z)).0 > 14.0) && stege.iter().all(|s| abstand((s.x, s.z), (d.x, d.z)) > 24.0) && h.neu.iter().all(|s| s.art != Dingart::Steg || abstand((s.x, s.z), (d.x, d.z)) > 24.0);
        if let Some(s) = frei.then(|| h.bauen(d)).flatten() {
            let (m, g) = steg(&s);
            h.stege.push((m, s.hin, g));
            h.neu.push(s);
            h.am_steg(&s, salz);
        }
    }
    h.neu
}

/// what lies on the water in a box [x0, z0, x1, z1], boats and jetties: middle, which way it looks, half its breadth and length
pub fn kaesten(l: &Landstrich, k: [f32; 4]) -> Vec<(P, P, P)> {
    let mut out = Vec::new();
    for n in l.ortskorb.kasten(k) {
        let o = &l.orte[n as usize];
        for d in &o.bestand.dinge {
            let (m, h, g) = match d.art {
                Dingart::Boot => ((d.x, d.z), d.hin, mass(d).0),
                Dingart::Steg => { let (m, g) = steg(d); (m, d.hin, g) }
                _ => continue,
            };
            let m = plus((o.x, o.z), m);
            if m.0 > k[0] - 20.0 && m.0 < k[2] + 20.0 && m.1 > k[1] - 20.0 && m.1 < k[3] + 20.0 {
                out.push((m, h, g));
            }
        }
    }
    out
}

/// is a place within `r` m of one of them
pub fn liegt_da(k: &[(P, P, P)], x: f32, z: f32, r: f32) -> bool {
    k.iter().any(|(m, h, g)| { let d = minus((x, z), *m); skalar(d, *h).abs() < g.1 + r && kreuz(d, *h).abs() < g.0 + r })
}

/// what a jetty at a lake is called (a place of its own, as what stands on a motorway's shoulder is)
const STEG: &str = "Bootssteg";

/// how far the nearest street or track is from a place, up to so far (m; wege.nah only sees what is close by)
fn weg_bis(l: &Landstrich, p: P, weit: f32) -> f32 {
    let w = &l.wege;
    w.korb.kasten([p.0 - weit, p.1 - weit, p.0 + weit, p.1 + weit]).into_iter().map(|t| {
        let (n, i) = w.stuecke[t as usize];
        let k = &w.kanten[n as usize];
        crate::math::sqrt(lot(minus(p, k.um), k.punkte[i as usize - 1], k.punkte[i as usize]).0)
    }).fold(weit, f32::min)
}

/// jetties at the lakes' shores, away from towns: where a way comes near, one, at a larger lake three side by side; with the boats that lie there.  A lake whose shore
/// no way comes near has some too, where one walks to them across the meadows
fn seestege(l: &Landstrich, nr: usize, salz: u32) -> Vec<Ort> {
    let s = &l.wasser.seen[nr];
    let mut out: Vec<Ort> = Vec::new();
    if s.r < 70.0 || s.art == Seeart::Meer || s.art.im_ort() {
        return out;
    }
    let n = s.rand.len();
    // ---- at a place of the shore: `weit`: so far a way may be
    let stelle = |i: usize, w: u32, weit: f32| -> Option<Ort> {
        let (a, b) = (s.rand[i], s.rand[(i + 1) % n]);
        let weg = l.wege.nah(a.0, a.1);
        let nah = (4.0..60.0).contains(&weg) || weit > 60.0 && weg >= 4.0 && weg_bis(l, a, weit) < weit;
        if !nah || l.orte.iter().any(|o| !matches!(o.art, OrtArt::Einzel) && abstand((o.x, o.z), a) < o.radius + 60.0) || l.dach(a.0, a.1) > 0.0 {
            return None;
        }
        let q = innen(einheit(minus(b, a)));
        let nass = |p: P| l.wasser.nass(p.0, p.1, -0.3);
        let h = match (nass(hin(a, q, 8.0)), nass(hin(a, q, -8.0))) { (true, false) => q, (false, true) => mal(q, -1.0), _ => return None };
        let mut f = Hafen { l, o: a, da: Vec::new(), stege: Vec::new(), neu: Vec::new() };
        let zahl = if s.r > 260.0 { 3 } else { 1 };
        for k in 0..zahl {
            let m = hin(hin((0.0, 0.0), h, 3.0), innen(h), 13.5 * (k as f32 - 0.5 * (zahl - 1) as f32));
            let d = Ding { x: m.0, z: m.1, hin: innen(h), art: Dingart::Boot, wurf: (w >> (3 * k)) as u16 };
            if let Some(g) = f.bauen(&d) {
                let (m, r) = steg(&g);
                f.stege.push((m, g.hin, r));
                f.neu.push(g.clone());
                f.am_steg(&g, salz ^ 0x3D);
            }
        }
        f.neu.iter().any(|d| d.art == Dingart::Boot).then(|| Ort { art: OrtArt::Einzel, x: a.0, z: a.1, radius: 34.0, name: String::from(STEG), einfahrten: Vec::new(), zufahrten: Vec::new(), gleise: Vec::new(), bestand: Bestand { dinge: f.neu, ..Bestand::default() }, einzel: None, typ: None, korb: Default::default() })
    };
    let wurf = |i: usize| hash2(s.rand[i].0 as i32, s.rand[i].1 as i32, salz ^ 0x5E);
    let ufer: f32 = (0..n).map(|i| abstand(s.rand[i], s.rand[(i + 1) % n])).sum();
    for (weit, zahl) in [(60.0f32, usize::MAX), (260.0, (ufer / 2600.0) as usize + 1)] {
        // (what is only good for rowing boats needs none that far from everything)
        if weit > 60.0 && s.r < 120.0 {
            break;
        }
        let mut seit = 0.0;
        for i in 0..n {
            seit += abstand(s.rand[i], s.rand[(i + 1) % n]);
            let w = wurf(i);
            // (one every 700 m of shore or so, not at each)
            if out.len() >= zahl || seit < 450.0 + 500.0 * unit(w, 0) && i > 0 || out.iter().any(|o| abstand((o.x, o.z), s.rand[i]) < 400.0) {
                continue;
            }
            if let Some(o) = stelle(i, w, weit) {
                seit = 0.0;
                out.push(o);
            }
        }
    }
    out
}

pub(crate) fn anlegen(l: &mut Landstrich, werk: &Werk) {
    let ich = &*l;
    let salz = ich.salz ^ 0x0B07_E5A1;
    let neu = werk.alle(ich.orte.len(), &|n| ort(ich, &ich.orte[n], salz));
    let stege = werk.alle(ich.wasser.seen.len(), &|n| seestege(ich, n, salz));
    for (o, d) in l.orte.iter_mut().zip(neu) {
        // (no post right behind a bollard of ours)
        let fest: Vec<P> = d.iter().filter(|q| q.art == Dingart::Poller).map(|q| (q.x, q.z)).collect();
        o.bestand.dinge.retain(|d| d.art != Dingart::Boot && (d.art != Dingart::Poller || fest.iter().all(|q| abstand(*q, (d.x, d.z)) > 3.4)));
        o.bestand.dinge.extend(d);
    }
    l.orte.extend(stege.into_iter().flatten());
    l.ortskorb = crate::Verzeichnis::neu(&l.orte.iter().map(|o| o.kasten()).collect::<Vec<_>>());
}

/// what is wrong with the boats of a land: aground, in another or in a jetty, under a road, in the stone of a quay or too far from it; how many of each kind there are
pub fn pruefen(l: &Landstrich, b: &mut crate::pruefen::Befund) {
    let (mut je, mut auf_grund, mut ineinander, mut am_weg) = ([0u32; ARTEN], Vec::new(), Vec::new(), Vec::new());
    let (mut spalt, mut weit) = (Vec::<f32>::new(), Vec::new());
    for o in &l.orte {
        let da: Vec<(&Ding, Box)> = o.bestand.dinge.iter().filter_map(|d| match d.art {
            Dingart::Boot => Some((d, ((d.x, d.z), d.hin, mass(d).0))),
            Dingart::Steg => { let (m, g) = steg(d); Some((d, (m, d.hin, g))) }
            _ => None,
        }).collect();
        for (i, (d, k)) in da.iter().enumerate() {
            if d.art != Dingart::Boot {
                continue;
            }
            je[art(d)] += 1;
            let p = plus((o.x, o.z), k.0);
            if l.wasser.spiegel(p.0, p.1).is_none_or(|y| y - l.hoehe(p.0, p.1) < grund(mass(d).1) - 0.02) {
                auf_grund.push(p);
            }
            if da.iter().enumerate().any(|(j, e)| j != i && trifft(k, &e.1, 0.0)) {
                ineinander.push(p);
            }
            if l.wege.nah(p.0, p.1) < k.2.0 {
                am_weg.push(p);
            }
            // ---- a boat whose bollards stand on a quay: how much water between its fenders and the stone
            let seite = o.bestand.dinge.iter().filter(|q| q.art == Dingart::Poller && q.wurf & 0x8000 != 0 && abstand((q.x, q.z), k.0) < k.2.1 + 3.0).filter_map(|q| {
                let v = minus(k.0, (q.x, q.z));
                (skalar(v, q.hin) > 0.0 && skalar(q.hin, k.1).abs() < 0.03 && skalar(v, k.1).abs() < k.2.1).then(|| skalar(v, q.hin) - 0.62 - k.2.0)
            }).fold(f32::MAX, f32::min);
            if seite < f32::MAX {
                spalt.push(seite);
                if !(0.02..1.6).contains(&seite) {
                    weit.push((p, seite));
                }
            }
        }
    }
    spalt.sort_by(f32::total_cmp);
    let an = |t: f32| spalt.get((t * spalt.len() as f32) as usize).copied().unwrap_or(0.0);
    b.zahlen.push(format!("Boote: {:?} je Art, {} an Kais, Spalt {:.2} / {:.2} / {:.2} m", je, spalt.len(), an(0.0), an(0.5), an(0.99)));
    for (was, v) in [("auf Grund", &auf_grund), ("in anderen oder in Stegen", &ineinander), ("unter Wegen", &am_weg)] {
        if !v.is_empty() {
            b.fehler.push(format!("{} Boote {was}: {:?}", v.len(), &v[..v.len().min(4)]));
        }
    }
    if !weit.is_empty() {
        b.fehler.push(format!("{} Boote im Stein oder zu weit vom Kai: {:?}", weit.len(), &weit[..weit.len().min(4)]));
    }
}
