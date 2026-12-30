//! Closed rows: a house is fitted between what stands there already, so that no two stand in each other and the street's front stays closed.
//!
//!   einpassen   the front it gets on its plot: up to its neighbours, shorter (or less deep) where a bend turns one of them into it
//!   stutzen     its wings in the yard: cut where a neighbour's stand, left out where too little would remain
//!   keile       a bend leaves a wedge between two square houses: a strip of wall closes it, flush with one of the two, up to the lower eaves; round a corner that
//!               is cut off it is a piece as broad as a small house.  Nobody goes in there (aufbau/tafeln.rs `keil`)
//!   ohne_lose   where the streets cut a house shorter afterwards, a strip that touches it no more goes
//!   hoefe_lichten   of two yard wings whose windows would look at each other's wall from less than five metres one goes

use super::bau::{Bau, Kiste, Wand, BERUEHRT};
use super::geo::*;
use super::haus::Riss;
use crate::orte::Ort;
use crate::typen::*;
use alloc::vec::Vec;

/// so far a house is let into its neighbour: a little less than what counts as standing in it
const AN: f32 = BERUEHRT - 0.02;

/// so far beside a house's corner the next wall is looked for: across the nook where two rows meet askew
const WEIT: f32 = 11.0;

/// where a house of a row stands
#[derive(Clone, Copy, Debug)]
pub struct Stelle {
    /// the middle of its front, where that looks
    pub o: P,
    pub hin: P,
    pub breit: f32,
    pub tief: f32,
    /// so far behind the street's line it stands
    pub vor: f32,
}

/// a frame on the ground: from o along u, back from the street along v
#[derive(Clone, Copy)]
struct Rahmen {
    o: P,
    u: P,
    v: P,
}

impl Rahmen {
    fn von(&self, p: P) -> P {
        let d = minus(p, self.o);
        (skalar(d, self.u), skalar(d, self.v))
    }

    fn ort(&self, x: f32, y: f32) -> P {
        hin(hin(self.o, self.u, x), self.v, y)
    }

    fn kiste(&self, e: [f32; 4], reihe: u32) -> Kiste {
        Kiste { m: self.ort(0.5 * (e[0] + e[1]), 0.5 * (e[2] + e[3])), u: self.u, a: 0.5 * (e[1] - e[0]), b: 0.5 * (e[3] - e[2]), reihe }
    }

    /// what of a house lies in the box x0 .. x1, y0 .. y1: from, to, from, to (None: nothing)
    fn darin(&self, k: &Kiste, e: [f32; 4]) -> Option<[f32; 4]> {
        // (an eight-cornered piece at most: four corners, one more for each side of the box)
        let mut p = [(0.0f32, 0.0f32); 12];
        for (q, c) in p.iter_mut().zip(eckig(k.m, k.u, 2.0 * k.a, 2.0 * k.b)) {
            *q = self.von(c);
        }
        let mut n = 4;
        for (seite, grenze) in e.iter().enumerate() {
            let innen = |q: P| match seite { 0 => q.0 - grenze, 1 => grenze - q.0, 2 => q.1 - grenze, _ => grenze - q.1 };
            let (mut neu, mut m) = ([(0.0f32, 0.0f32); 12], 0);
            for i in 0..n {
                let (a, b) = (p[i], p[(i + 1) % n]);
                let (x, y) = (innen(a), innen(b));
                if x >= 0.0 && m < 12 {
                    neu[m] = a;
                    m += 1;
                }
                if (x >= 0.0) != (y >= 0.0) && m < 12 {
                    neu[m] = mi(a, b, x / (x - y));
                    m += 1;
                }
            }
            (p, n) = (neu, m);
            if n == 0 {
                return None;
            }
        }
        Some(p[..n].iter().fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |r, q| [r[0].min(q.0), r[1].max(q.0), r[2].min(q.1), r[3].max(q.1)]))
    }

    /// a box of the frame seen from above
    fn kasten(&self, e: [f32; 4]) -> [f32; 4] {
        [(e[0], e[2]), (e[1], e[2]), (e[1], e[3]), (e[0], e[3])].iter().map(|q| self.ort(q.0, q.1)).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, q| [r[0].min(q.0), r[1].min(q.1), r[2].max(q.0), r[3].max(q.1)])
    }
}

impl Bau<'_> {
    /// how much of a front x0 .. x1 its neighbours leave, for a house from y0 to y1 behind the line; whether a neighbour ends it on the left, on the right
    fn zwischen(&self, r: &Rahmen, x: P, y: P) -> Option<(P, [bool; 2])> {
        let (mut von, mut bis, mut an) = (x.0, x.1, [false; 2]);
        self.waende_in(r.kasten([x.0, x.1, y.0, y.1]), &mut |k, _| {
            let Some(e) = r.darin(k, [von, bis.max(von), y.0 + BERUEHRT, y.1 - BERUEHRT]) else { return };
            if e[1] <= von + BERUEHRT || e[0] >= bis - BERUEHRT {
                return;
            }
            // (from the side that loses less by it)
            if e[1] - von <= bis - e[0] {
                von = e[1] - AN;
                an[0] = true;
            } else {
                bis = e[0] + AN;
                an[1] = true;
            }
        });
        (bis > von).then_some(((von, bis), an))
    }

    /// room for a house of a row on the front from a to b (left to right), `vor` behind it, `tief` deep if it can be, at least so broad and so deep; it may
    /// come so much farther out over a and b to a neighbour that stands there
    pub fn einpassen(&self, a: P, b: P, vor: f32, tief: f32, mindest: P, weiter: P) -> Option<Stelle> {
        let ganz = abstand(a, b);
        if ganz < 0.5 {
            return None;
        }
        let u = einheit(minus(b, a));
        let r = Rahmen { o: a, u, v: innen(u) };
        let mut best: Option<(f32, [f32; 4])> = None;
        let mut letzte = f32::MAX;
        for f in [1.0f32, 0.86, 0.73, 0.6] {
            let t = (tief * f).max(mindest.1);
            if t > letzte - 0.3 {
                continue;
            }
            letzte = t;
            // (from the sides: what a street that comes in at a sharp corner takes)
            let (mut y, mut links, mut rechts) = (vor, -weiter.0, ganz + weiter.1);
            for _ in 0..26 {
                let Some(((mut x0, mut x1), an)) = self.zwischen(&r, (links, rechts), (y, y + t)) else { break };
                if !an[0] {
                    x0 = x0.max(0.0);
                }
                if !an[1] {
                    x1 = x1.min(ganz);
                }
                if x1 - x0 < mindest.0 {
                    break;
                }
                let frei = |p: f32, q: f32| self.platz_boden(&r.kiste([x0 + p * (x1 - x0), x0 + q * (x1 - x0), y, y + t], 0), 0.0);
                if frei(0.0, 1.0) {
                    let wert = (x1 - x0) * (t + 14.0) - 8.0 * (y - vor);
                    if best.is_none_or(|b| wert > b.0) {
                        best = Some((wert, [x0, x1, y, y + t]));
                    }
                    break;
                }
                // ---- a street's bend, a corner: the end that stands in it gives way, or all of the front steps back a little
                let (l, m, e) = (frei(0.0, 0.3), frei(0.3, 0.7), frei(0.7, 1.0));
                match (l, m, e) {
                    (false, true, true) => links = x0 + 0.4,
                    (true, true, false) => rechts = x1 - 0.4,
                    _ if y < vor + 1.5 => y += 0.25,
                    (false, _, true) => links = x0 + 0.4,
                    (true, _, false) => rechts = x1 - 0.4,
                    _ => break,
                }
            }
            // (nothing lost: no need to look for a shallower one)
            if best.is_some_and(|b| b.1[1] - b.1[0] > ganz - 0.35) {
                break;
            }
        }
        let e = best?.1;
        Some(Stelle { o: r.ort(0.5 * (e[0] + e[1]), e[2]), hin: mal(r.v, -1.0), breit: e[1] - e[0], tief: e[3] - e[2], vor: e[2] })
    }

    /// the wings behind a house's front cut to what the neighbours leave them; one that is left with too little goes, and what stood behind it.  Turrets, gables
    /// at the front stay as they are, or go
    pub fn stutzen(&self, x: &mut Riss, reihe: u32) {
        let Some(vorn) = x.t.first().copied() else { return };
        let r = Rahmen { o: x.o, u: x.u(), v: mal(x.hin, -1.0) };
        let mitte = r.von((vorn.x, vorn.z)).1;
        let mut ab = false;
        let mut i = 1;
        while i < x.t.len() {
            let t = x.t[i];
            if t.ab > 0.1 {
                i += 1;
                continue;
            }
            let m = r.von((t.x, t.z));
            let quer = skalar(t.hin, r.u).abs() > 0.7;
            let (a, b) = if quer { (0.5 * t.tief, 0.5 * t.breit) } else { (0.5 * t.breit, 0.5 * t.tief) };
            let e = [m.0 - a, m.0 + a, m.1 - b, m.1 + b];
            if e[2] < mitte {
                if self.platz(&Bau::kiste(&t, reihe), 0.0, 0.0) { i += 1 } else { x.t.remove(i); }
                continue;
            }
            let neu = if ab { None } else { self.kuerzen(&r, e, reihe) };
            let Some(n) = neu else {
                ab = true;
                x.t.remove(i);
                continue;
            };
            if n != e {
                let m = r.ort(0.5 * (n[0] + n[1]), 0.5 * (n[2] + n[3]));
                let (breit, tief) = if quer { (n[3] - n[2], n[1] - n[0]) } else { (n[1] - n[0], n[3] - n[2]) };
                // (its roof as steep as it was)
                let spann = |b: f32, t: f32| if x.t[i].laengs { t } else { b };
                let hoch = if t.dach == Dachform::Flach { 0.0 } else { t.dachhoch * (spann(breit, tief) / spann(t.breit, t.tief)).min(1.0) };
                x.t[i] = Trakt { x: m.0, z: m.1, breit, tief, dachhoch: hoch, ..t };
            }
            i += 1;
        }
    }

    /// a box behind a house cut at its sides and its back until nothing else stands in it
    fn kuerzen(&self, r: &Rahmen, mut e: [f32; 4], reihe: u32) -> Option<[f32; 4]> {
        const MINDEST: P = (3.2, 3.6);
        for _ in 0..7 {
            self.waende_in(r.kasten(e), &mut |k, _| {
                let l = [e[0] + BERUEHRT, e[1] - BERUEHRT, e[2] + BERUEHRT, e[3] - BERUEHRT];
                if l[0] >= l[1] || l[2] >= l[3] {
                    return;
                }
                let Some(d) = r.darin(k, l) else { return };
                let (breit, tief) = (e[1] - e[0], e[3] - e[2]);
                let kostet = [(d[1] - e[0]) * tief, (e[1] - d[0]) * tief, (e[3] - d[2]) * breit];
                if kostet[2] <= kostet[0].min(kostet[1]) {
                    e[3] = d[2] + AN;
                } else if kostet[0] <= kostet[1] {
                    e[0] = d[1] - AN;
                } else {
                    e[1] = d[0] + AN;
                }
            });
            if e[1] - e[0] < MINDEST.0 || e[3] - e[2] < MINDEST.1 {
                return None;
            }
            if self.platz(&r.kiste(e, reihe), 0.0, 0.0) {
                return Some(e);
            }
            // (a street, a bank, a slope behind it)
            e[3] -= 1.6;
        }
        None
    }

    /// the wedges beside a house of a row closed to the street: by strips of its own, or of the house next to it where that one's wall is the one that runs askew
    /// (which house gets it: `anbauen`, when this one stands)
    pub fn keile(&self, x: &mut Riss, reihe: u32) -> Vec<(u32, Trakt)> {
        let mut nachbarn = Vec::new();
        for s in [-1.0f32, 1.0] {
            match self.keil(x, s, reihe) {
                Some((None, t)) => x.t.push(t),
                Some((Some(n), t)) => nachbarn.push((n, t)),
                None => {}
            }
        }
        nachbarn
    }

    fn keil(&self, x: &Riss, s: f32, reihe: u32) -> Option<(Option<u32>, Trakt)> {
        let r = Rahmen { o: x.o, u: x.u(), v: mal(x.hin, -1.0) };
        // ---- the wing at that end of the front
        let halb = x.t.iter().filter(|t| skalar(t.hin, x.hin) > 0.99).map(|t| s * r.von((t.x, t.z)).0 + 0.5 * t.breit).fold(0.0f32, f32::max);
        let eigen = *x.t.iter().find(|t| { let q = r.ort(s * (halb - 0.3), 0.4); let (u, v) = t.innen(q.0, q.1); u.abs() < 0.5 * t.breit && v.abs() < 0.5 * t.tief })?;
        // ---- the nearest wall of the row beside it, a step behind the front
        let streifen = if s > 0.0 { [halb - 0.2, halb + WEIT, 0.25, 2.4] } else { [-halb - WEIT, -halb + 0.2, 0.25, 2.4] };
        let mut nah: Option<(f32, Kiste, Wand)> = None;
        self.waende_in(r.kasten(streifen), &mut |k, w| {
            if w.traufe < 2.4 || k.reihe != reihe {
                return;
            }
            let Some(e) = r.darin(k, streifen) else { return };
            let g = if s > 0.0 { e[0] - halb } else { -halb - e[1] };
            if nah.is_none_or(|n| g < n.0) {
                nah = Some((g, *k, w));
            }
        });
        let (_, k, w) = nah?;
        let ich = self.fuellung(&eigen, s, &k, w.traufe, None);
        // ---- the other way round: from the neighbour's front to this house's wall
        let er = self.b.haeuser.get(w.haus as usize).and_then(|h| {
            let t = self.b.teile(h);
            let q = t.iter().find(|q| abstand((q.x, q.z), k.m) < 0.05 && skalar(q.hin, t[0].hin) > 0.99)?;
            let seite = if skalar(minus((eigen.x, eigen.z), k.m), (-q.hin.1, q.hin.0)) > 0.0 { 1.0 } else { -1.0 };
            self.fuellung(q, seite, &Bau::kiste(&eigen, reihe), eigen.traufe(), Some(w.haus))
        });
        match (ich, er) {
            (Some(a), Some(b)) if b.0 < a.0 - 0.3 => Some((Some(w.haus), b.1)),
            (Some(a), _) => Some((None, a.1)),
            (None, Some(b)) => Some((Some(w.haus), b.1)),
            _ => None,
        }
    }

    /// what closes the front between a wing's corner (s: its right or its left) and a wall that looks towards it, flush with that wall, as high as the lower of
    /// the two: how far it stands back behind both fronts, the piece (`ohne`: the house it becomes part of, if that one stands already)
    fn fuellung(&self, eigen: &Trakt, s: f32, k: &Kiste, hoch: f32, ohne: Option<u32>) -> Option<(f32, Trakt)> {
        let (vorn_u, hinten) = ((-eigen.hin.1, eigen.hin.0), mal(eigen.hin, -1.0));
        let (c, zu_uns) = (eigen.ecke(s, 1.0), mal(vorn_u, -s));
        // ---- seen from that wall: x away from it to this house, y to the street
        let mut wand: Option<(P, f32, Rahmen, P, P)> = None;
        for (n, da, db) in [(k.u, k.a, k.b), (mal(k.u, -1.0), k.a, k.b), (innen(k.u), k.b, k.a), (aussen(k.u), k.b, k.a)] {
            let y = if skalar(innen(n), eigen.hin) > 0.0 { innen(n) } else { aussen(n) };
            let w = Rahmen { o: hin(k.m, n, da), u: n, v: y };
            let q = w.von(c);
            // (which way this house's front, its side wall run there)
            let (front, seite) = ((skalar(zu_uns, n), skalar(zu_uns, y)), (skalar(hinten, n), skalar(hinten, y)));
            if front.0 > 0.55 && seite.1 < -0.55 && q.0 > wand.map_or(0.1, |w| w.0.0) {
                wand = Some((q, db, w, front, seite));
            }
        }
        let ((cx, cy), db, w, front, seite) = wand?;
        // (at a bend a strip; at a corner what lies between two houses that look onto two streets, and that may be as broad as a house)
        let schief = front.0 < 0.96;
        if cx > if schief { WEIT } else { 2.4 } {
            return None;
        }
        let neigt = front.1 / front.0;
        let breit = (cx + 0.2f32.min(0.08 / neigt.abs().max(0.01))).max(0.62);
        let vorn = (cy + (breit - cx).max(0.0) * neigt).min(cy).min(db) - 0.05;
        // (it stands in this house less than a wall's depth: the rooms behind that stay as they are.  One that is askew leaves them alone anyway: aufbau/tafeln.rs `keil`)
        let naeher = seite.0 / seite.1;
        let drin = |t: f32| breit - (cx + (vorn - t - cy) * naeher);
        let mut tief = (vorn + db).min(0.9 * eigen.tief).min(6.0);
        while tief > 0.7 && drin(tief) > if schief { 0.8 * breit } else { 0.85 } {
            tief -= 0.2;
        }
        let traufe = eigen.traufe().min(hoch) - 0.12;
        let h = traufe - eigen.ab;
        if h < 2.2 {
            return None;
        }
        let geschosse = ((h / eigen.hoch.max(1.0) + 0.5) as u8).clamp(1, eigen.geschosse.max(1));
        // (farther back where the street bends before it, not so deep where something stands behind it)
        for (teil, zurueck) in [(1.0f32, 0.0f32), (1.0, 0.25), (1.0, 0.6), (0.55, 0.1), (0.3, 0.1), (0.3, 0.6)] {
            let (tief, vorn) = (tief * teil, vorn - zurueck);
            if tief < 0.7 {
                continue;
            }
            let m = w.ort(0.5 * breit, vorn - 0.5 * tief);
            let t = Trakt {
                x: m.0, z: m.1, hin: w.v, breit, tief, ab: eigen.ab, geschosse, hoch: h / geschosse as f32, dach: Dachform::Flach, dachhoch: 0.0, laengs: true,
                fassade: if eigen.fassade == Fassade::Fachwerk { Fassade::Putz } else { eigen.fassade }, farbe: eigen.farbe, dachfarbe: eigen.dachfarbe,
                merkmale: eigen.merkmale & merkmal::ZERSTOERT | if breit < 2.2 { merkmal::FENSTERLOS } else { 0 },
            };
            let q = Bau::kiste(&t, k.reihe);
            let mut frei = true;
            let e = w.kasten([0.0, breit, vorn - tief, vorn]);
            self.waende_in(e, &mut |k, d| frei &= Some(d.haus) == ohne || !kisten(q.m, q.u, q.a, q.b, k.m, k.u, k.a, k.b, BERUEHRT));
            if frei && self.platz_boden(&q, 0.0) {
                return Some((cy.max(db) - vorn, t));
            }
        }
        None
    }
}

/// the strips that touch no other wing of their house go: a street's bend made that one shorter after the place was planned (wege/kurven.rs).  -> was there one
pub(crate) fn ohne_lose(b: &mut Bestand) -> bool {
    let kiste = |t: &Trakt| ((t.x, t.z), t.hin, 0.5 * t.tief, 0.5 * t.breit);
    let mut fort: Vec<usize> = Vec::new();
    for h in b.haeuser.iter().filter(|h| h.zahl > 1 && crate::wege::raeumen::schlicht(h.art)) {
        let teile = b.teile(h);
        for (i, t) in teile.iter().enumerate().skip(1) {
            let schraeg = (0.0001..0.9999).contains(&skalar(t.hin, teile[0].hin).abs());
            if schraeg && t.dach == Dachform::Flach && t.dachhoch == 0.0 && t.breit <= WEIT && t.tief <= 6.01 {
                let (m, u, l, q) = kiste(t);
                if !teile.iter().enumerate().any(|(k, w)| k != i && { let (n, w, c, d) = kiste(w); kisten(m, u, l, q, n, w, c, d, -0.3) }) {
                    fort.push(h.erster as usize + i);
                }
            }
        }
    }
    streichen(b, &fort);
    !fort.is_empty()
}

/// wings go (their places in `trakte`, rising)
fn streichen(b: &mut Bestand, fort: &[usize]) {
    for &i in fort.iter().rev() {
        b.trakte.remove(i);
        for h in &mut b.haeuser {
            if h.erster as usize > i {
                h.erster -= 1;
            } else if h.erster as usize + h.zahl as usize > i {
                h.zahl -= 1;
            }
        }
    }
}

/// so much air a yard wing's windows have to have before them (m): what the old building orders asked of a yard
const LICHT: f32 = 5.0;

/// a wing into the yard whose windows would look at another house's wall right before them
fn ohne_licht(o: &Ort, nr: usize, i: usize, fort: &[bool]) -> bool {
    let h = &o.bestand.haeuser[nr];
    let t = &o.bestand.trakte[h.erster as usize + i];
    // (what stands at a place: other houses; with `eigen` this house's other wings too)
    let da = |p: P, eigen: bool| {
        o.haeuser_bei(o.x + p.0, o.z + p.1).iter().any(|&k| {
            let q = &o.bestand.haeuser[k as usize];
            (eigen || k as usize != nr) && (q.erster as usize..q.erster as usize + q.zahl as usize).any(|j| {
                let w = &o.bestand.trakte[j];
                j != h.erster as usize + i && w.ab < 0.1 && !fort[j] && { let (u, v) = w.innen(p.0, p.1); u.abs() < 0.5 * w.breit && v.abs() < 0.5 * w.tief }
            })
        })
    };
    let quer = innen(t.hin);
    [(t.hin, 0.5 * t.tief, 0.5 * t.breit), (mal(t.hin, -1.0), 0.5 * t.tief, 0.5 * t.breit), (quer, 0.5 * t.breit, 0.5 * t.tief), (mal(quer, -1.0), 0.5 * t.breit, 0.5 * t.tief)].into_iter().any(|(r, vor, halb)| {
        let ort = |q: f32, d: f32| plus(plus((t.x, t.z), mal(r, vor + d)), mal(innen(r), halb * q));
        // (a wall something is built against has none: aufbau/fassade.rs `davor`)
        ![-0.9, 0.0, 0.9].iter().any(|q| da(ort(*q, 0.28), true)) && (1..=6).any(|k| da(ort(0.0, LICHT * k as f32 / 6.0), false))
    })
}

/// the yard wings of town houses whose windows have too little light, marked in `fort` one after the other: of two that face each other the later one stays.
/// -> how many
fn dunkle(o: &Ort, fort: &mut [bool]) -> u32 {
    let mut zahl = 0;
    for (nr, h) in o.bestand.haeuser.iter().enumerate() {
        if h.zahl < 2 || !matches!(h.art, Hausart::Stadthaus | Hausart::Laden | Hausart::Gasthof | Hausart::Hotel | Hausart::Bank) {
            continue;
        }
        let teile = o.bestand.teile(h);
        for (i, t) in teile.iter().enumerate().skip(1) {
            // (behind the front, square to it; turrets, bays, strips, what is over a gateway stays)
            let vorn = &teile[0];
            let hinten = skalar(minus((t.x, t.z), (vorn.x, vorn.z)), vorn.hin) < -0.5 * vorn.tief;
            let gerade = !(0.0001..0.9999).contains(&skalar(t.hin, vorn.hin).abs());
            let k = h.erster as usize + i;
            if t.ab < 0.1 && hinten && gerade && !t.hat(merkmal::RUND) && !fort[k] && ohne_licht(o, nr, i, fort) {
                fort[k] = true;
                zahl += 1;
            }
        }
    }
    zahl
}

/// yard wings that take each other's light go: the yard is worth more than a gap one cannot walk through.  -> was there one
pub(crate) fn hoefe_lichten(o: &mut Ort) -> bool {
    let mut fort = alloc::vec![false; o.bestand.trakte.len()];
    // (without its neighbour a wall has windows that had none: again)
    for _ in 0..6 {
        if dunkle(o, &mut fort) == 0 {
            break;
        }
    }
    let fort: Vec<usize> = fort.iter().enumerate().filter(|f| *f.1).map(|f| f.0).collect();
    streichen(&mut o.bestand, &fort);
    !fort.is_empty()
}

/// (for the check) how many yard wings of a place still have too little light
pub(crate) fn dunkle_hoefe(o: &Ort) -> u32 {
    dunkle(o, &mut alloc::vec![false; o.bestand.trakte.len()])
}
