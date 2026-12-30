//! Guard rails: where they stand, one answer for whoever draws them and for what drives into them.  A rail is counted in sections of `STUECK` m along
//! its edge; each gives way as a whole.

use super::*;
use crate::siedlung::geo::kiste_stueck;
use crate::Landstrich;

/// a section's length (m): from post to post
pub const STUECK: f32 = 4.0;
/// a rail beside the carriageway: so far from its edge; the two between a motorway's ways: so far from its middle
pub const NEBEN: f32 = 0.55;
pub const MITTE: f32 = 0.42;

/// where one stands: on the right, on the left, both in the middle
pub const RECHTS: u32 = 0;
pub const LINKS: u32 = 1;
pub const ZWISCHEN: u32 = 2;

/// neither a junction nor a bridge nor another way at that side
pub fn frei(k: &Kante, s: f32, rechts: bool) -> bool {
    let nicht = |v: &[[f32; 2]], r: f32| v.iter().all(|x| s < x[0] - r || s > x[1] + r);
    s > k.ab[0] + 1.0 && s < k.lang() - k.ab[1] - 1.0 && nicht(&k.hoch, 0.5) && nicht(&k.offen[usize::from(!rechts)], 2.0) && nicht(&k.zebra, 1.0) && k.bahn.iter().all(|b| s < b.von - 1.0 || s > b.bis + 1.0) && k.quert.iter().all(|x| x.rechts != rechts || (x.s - s).abs() > x.halb + 1.5)
}

/// how far the land falls away beside a road there (`z`: 1 to the right, -1 to the left)
pub fn hang(l: &Landstrich, k: &Kante, s: f32, z: f32) -> f32 {
    let p = plus(k.um, k.ort(s, z * (k.breite(s)[0] + 9.0)));
    k.hoehe(s) - l.hoehe(p.0, p.1)
}

/// which rails stand along the piece q of an edge (by RECHTS, LINKS, ZWISCHEN)
pub fn planken(l: &Landstrich, k: &Kante, q: usize) -> [bool; 3] {
    let mut da = [false; 3];
    let (a, e) = (k.s[q - 1], k.s[q]);
    if k.gasse.is_some() || e - a < 0.5 {
        return da;
    }
    let mitte = 0.5 * (a + e);
    da[ZWISCHEN as usize] = k.art == Art::Autobahn && !k.oben(mitte);
    if matches!(k.art, Art::Autobahn | Art::Haupt | Art::Neben | Art::Rampe) && a > k.ab[0] && e < k.lang() - k.ab[1] {
        for (wo, rechts) in [(RECHTS, true), (LINKS, false)] {
            if !frei(k, mitte, rechts) {
                continue;
            }
            let vor_bruecke = k.hoch.iter().any(|h| mitte > h[0] - 26.0 && mitte < h[1] + 26.0);
            let tief = hang(l, k, mitte, if rechts { 1.0 } else { -1.0 });
            da[wo as usize] = tief > if k.art == Art::Autobahn { 4.2 } else { 3.2 } || vor_bruecke && tief > 1.2;
        }
    }
    da
}

/// a section's number: how far along, which rail
pub fn nummer(s: f32, wo: u32) -> u32 {
    ((s / STUECK) as u32) << 2 | wo
}

impl Landstrich {
    /// the sections of guard rails a box stands on (m its middle, y how high it is, h along it, half its breadth and length): edge, number, the way the rail runs
    pub fn planken_unter(&self, m: P, y: f32, h: P, a: P, f: &mut dyn FnMut(u32, u32, P)) {
        let r = a.0 + a.1;
        let mut gesehen = [(u32::MAX, 0u32); 24];
        let mut n = 0;
        for w in [(0.0f32, 0.0f32), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            for &t in self.wege.korb.an(m.0 + w.0 * r, m.1 + w.1 * r) {
                let (kn, q) = self.wege.stuecke[t as usize];
                let k = &self.wege.kanten[kn as usize];
                if k.gasse.is_some() || !matches!(k.art, Art::Autobahn | Art::Haupt | Art::Neben | Art::Rampe) {
                    continue;
                }
                // (near enough at all; each once)
                let p = minus(m, k.um);
                let weit = k.profil.halb + 6.0 + r;
                if lot(p, k.punkte[q as usize - 1], k.punkte[q as usize]).0 > weit * weit || gesehen[..n].contains(&(kn, q)) || n == gesehen.len() {
                    continue;
                }
                gesehen[n] = (kn, q);
                n += 1;
                let q = q as usize;
                let (s0, s1) = (k.s[q - 1], k.s[q]);
                // (not one of a road that runs over it or under it)
                if (k.hoehe(0.5 * (s0 + s1)) - y).abs() > 4.0 {
                    continue;
                }
                let mut da: Option<[bool; 3]> = None;
                for (wo, ab) in [(RECHTS, k.breite(0.5 * (s0 + s1))[0] + NEBEN), (LINKS, -k.breite(0.5 * (s0 + s1))[0] - NEBEN), (ZWISCHEN, 0.0)] {
                    if kiste_stueck(p, h, a.1, a.0, k.ort(s0, ab), k.ort(s1, ab)) > 0.0 || !da.get_or_insert_with(|| planken(self, k, q))[wo as usize] {
                        continue;
                    }
                    // (which of its sections)
                    let mut s = ((s0 / STUECK) as u32) as f32 * STUECK;
                    while s < s1 {
                        let (u, o) = (s.max(s0), (s + STUECK).min(s1));
                        if o - u > 0.02 && kiste_stueck(p, h, a.1, a.0, k.ort(u, ab), k.ort(o, ab)) == 0.0 {
                            f(kn, nummer(u + 0.01, wo), k.richtung(0.5 * (u + o)));
                        }
                        s += STUECK;
                    }
                }
            }
        }
    }

    /// may one stand somewhere about there, `r` m around a place: not in the open land, nor well inside a carriageway
    pub fn nah_am_rand(&self, x: f32, z: f32, r: f32) -> bool {
        self.wege.nah(x, z) < 4.0 + r && !self.wege.an(x, z).is_some_and(|s| s.was == Streifen::Fahrbahn && s.rand < -r)
    }

    /// may a sign, a post stand there: beside a carriageway, not on it (what drives there knocks it over)
    pub fn am_rand(&self, x: f32, z: f32) -> bool {
        let d = self.wege.nah(x, z);
        d < 4.0 && !self.wege.an(x, z).is_some_and(|s| matches!(s.was, Streifen::Fahrbahn | Streifen::Parken))
    }
}
