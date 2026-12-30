// landstrich/aufbau/davor -- what lies before a building's walls and is walked and driven on.  Heights are over the building's floor.
//
//   Keil          a piece of it: level from the wall outwards, then down to the ground
//   fahrbahnen    for vehicles: the drives up to its gates, its loading ramp (as the picture has them)
//   stufen        for who walks: steps before doors that lie more than a stride over the ground (before a porch: at its edge), at one end of a loading ramp.  Their slope is that of the
//                 steps in the front's picture; those that one has not are drawn from here (bild_land/haeuser/tueren.rs)

use alloc::vec::Vec;

use super::fassade::Plan;
use super::{lage, Aufbau, Rolle};
use crate::kirchenbau::wand;
use crate::typen::{merkmal, Bestand, P};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keilart {
    Auffahrt,
    Laderampe,
    Stufen,
}

#[derive(Clone, Copy, Debug)]
pub struct Keil {
    pub art: Keilart,
    /// the middle of its edge at the wall (about the place's middle), the way it leads from there, half its breadth
    pub ort: P,
    pub hin: P,
    pub halb: f32,
    /// so high at the wall and so far out
    pub oben: f32,
    pub flach: f32,
    /// it ends so far out, there its left and its right corner (seen from the wall) lie so high
    pub lang: f32,
    pub fuss: [f32; 2],
}

impl Keil {
    /// a place of it: so far out, -1 .. 1 across it (to the right as one looks out)
    pub fn ecke(&self, weit: f32, quer: f32) -> P {
        (self.ort.0 + self.hin.0 * weit - self.hin.1 * quer * self.halb, self.ort.1 + self.hin.1 * weit + self.hin.0 * quer * self.halb)
    }

    /// how high it is at a place (over the building's floor), `um` round it still its edge; None: it does not lie there
    pub fn hoch(&self, p: P, um: f32) -> Option<f32> {
        let d = (p.0 - self.ort.0, p.1 - self.ort.1);
        let (weit, quer) = (d.0 * self.hin.0 + d.1 * self.hin.1, d.1 * self.hin.0 - d.0 * self.hin.1);
        if weit < -um || weit > self.lang + um || quer.abs() > self.halb + um {
            return None;
        }
        let t = ((weit - self.flach) / (self.lang - self.flach).max(0.01)).clamp(0.0, 1.0);
        let s = (0.5 + 0.5 * quer / self.halb).clamp(0.0, 1.0);
        // (its hull goes over the higher one of the two ways to part it into triangles)
        let (l, r) = (self.fuss[0] - self.oben, self.fuss[1] - self.oben);
        let a = if s <= t { t * l + s * (r - l) } else { t * r };
        let b = if 1.0 - s <= t { t * r + (1.0 - s) * (l - r) } else { t * l };
        Some(self.oben + a.max(b))
    }
}

/// a loading ramp: how deep, how high it is
const LADERAMPE: [f32; 2] = [2.4, 1.05];
/// a step of 17 cm every 30 cm, the topmost so deep
const NEIGUNG: f32 = 0.17 / 0.30;
const PODEST: f32 = 0.55;
/// one gets up so high without them (m); through a door lower than that no further than this: a man needs room over his head for a stride
const SCHRITT: f32 = 0.29;
const NIEDRIG: f32 = 2.16;
const KANTE: f32 = 0.03;
/// they go out no farther
const WEIT: f32 = 7.0;

/// `boden`: the ground with its streets at a place (about the place's middle, over the region's zero)
pub fn fahrbahnen(b: &Bestand, haus: usize, boden: &dyn Fn(f32, f32) -> f32) -> Vec<Keil> {
    let mut v = Vec::new();
    let h = &b.haeuser[haus];
    let teile = b.teile(h);
    if !teile.iter().any(|t| t.hat(merkmal::TORE) || t.hat(merkmal::RAMPE)) {
        return v;
    }
    let null = b.lage.null(haus);
    let mut nr = 0;
    for (i, t) in teile.iter().enumerate() {
        // (a ruin has none, its bits say other things: ruinen.rs; one that is being built neither)
        let keine = t.hat(merkmal::ZERSTOERT) || crate::ruinen::steht_offen(h.art, t) || crate::rohbau::Stand::von(h.art, t).is_some();
        let w = wand(t, 0);
        if t.hat(merkmal::TORE) {
            let p = Plan::von(h, teile, i);
            if p.hat_tore(w.halb) {
                let (zahl, halb, _) = p.tormass(w.halb);
                for k in 0..zahl {
                    let Some(&(schwelle, lang)) = b.lage.schwellen(haus).get(nr) else { break };
                    nr += 1;
                    if lang <= 0.0 || keine {
                        continue;
                    }
                    let q = w.ort(Plan::tor(w.halb, k, zahl), 0.0);
                    let mut x = Keil { art: Keilart::Auffahrt, ort: q, hin: w.aus, halb: halb + 0.1, oben: schwelle - 0.02 - null, flach: 0.0, lang, fuss: [0.0; 2] };
                    x.fuss = [-1.0, 1.0].map(|s| { let q = x.ecke(lang, s); (boden(q.0, q.1) - 0.04 - null).min(x.oben) });
                    v.push(x);
                }
            }
        }
        if t.hat(merkmal::RAMPE) && !t.hat(merkmal::RUND) && !keine {
            let y = t.ab + LADERAMPE[1];
            v.push(Keil { art: Keilart::Laderampe, ort: w.ort(0.0, 0.0), hin: w.aus, halb: w.halb, oben: y, flach: LADERAMPE[0], lang: LADERAMPE[0], fuss: [y; 2] });
        }
    }
    v
}

/// `a`: the building taken apart
pub fn stufen(b: &Bestand, haus: usize, a: &Aufbau, boden: &dyn Fn(f32, f32) -> f32) -> Vec<Keil> {
    let mut v: Vec<Keil> = Vec::new();
    let teile = b.teile(&b.haeuser[haus]);
    let null = b.lage.null(haus);
    let hoch = |p: P| boden(p.0, p.1) - null;
    // ---- how far down they go from a height: until both corners are at the ground.  Where it falls away faster than steps can follow (the bank of a street cut
    // into the slope) they end where they are nearest to it: no stairway out into the air
    let hinab = |mut k: Keil| {
        k.lang = k.flach;
        let mut nah = (f32::MAX, k.lang, k.oben);
        loop {
            let y = k.oben - (k.lang - k.flach) * NEIGUNG;
            let g = [-1.0f32, 0.0, 1.0].map(|s| hoch(k.ecke(k.lang, s)));
            let hoch = y - g[0].min(g[1]).min(g[2]);
            if hoch <= 0.02 {
                k.fuss = [y; 2];
                return k;
            }
            if hoch < nah.0 {
                nah = (hoch, k.lang, y);
            }
            if k.lang > WEIT {
                (k.lang, k.fuss) = (nah.1, [nah.2; 2]);
                return k;
            }
            k.lang += 0.30;
        }
    };
    // ---- how far a porch's floor goes on before a door
    let vorbauten: Vec<crate::vorbau::Klotz> = (0..teile.len()).filter_map(|i| crate::vorbau::vorbau(b.haeuser[haus].art, teile, i)).flat_map(|x| x.kloetze()).collect();
    let podest = |k: &Keil| {
        let mut weit = k.flach;
        for q in vorbauten.iter().filter(|q| (q.y[1] - k.oben).abs() < 0.3) {
            let v = (-q.u.1, q.u.0);
            let d = { let p = k.ecke(0.6, 0.0); (p.0 - q.m.0, p.1 - q.m.1) };
            let (a, c) = (d.0 * q.u.0 + d.1 * q.u.1, d.0 * v.0 + d.1 * v.1);
            if a.abs() > q.halb[0] || c.abs() > q.halb[1] {
                continue;
            }
            // (out along the way to its edge)
            let (ha, hc) = (k.hin.0 * q.u.0 + k.hin.1 * q.u.1, k.hin.0 * v.0 + k.hin.1 * v.1);
            let bis = |x: f32, h: f32, halb: f32| if h.abs() < 0.01 { f32::MAX } else { (halb - x * h.signum()) / h.abs() };
            weit = weit.max(0.6 + bis(a, ha, q.halb[0]).min(bis(c, hc, q.halb[1])) + 0.05);
        }
        weit
    };
    // ---- before doors
    let mut vorher: Option<(u16, u16)> = None;
    for (n, t) in a.tueren.iter().enumerate().filter(|t| !t.1.tor) {
        // (two leaves are one door)
        if vorher.replace((t.tafel, t.i.1)) == Some((t.tafel, t.i.0)) {
            continue;
        }
        let s = &a.tafeln[t.tafel as usize];
        if s.rolle != Rolle::Aussen || s.v[1] < 0.99 {
            continue;
        }
        let bis = a.tueren.get(n + 1).filter(|q| q.tafel == t.tafel && q.i.0 == t.i.1).map_or(t.i.1, |q| q.i.1);
        let (lx, ly) = (a.linien_x(s), a.linien_y(s));
        let (x0, x1, y) = (lx[t.i.0 as usize], lx[bis as usize], ly[t.j.0 as usize]);
        let (p, n) = (s.ort(0.5 * (x0 + x1), y, 0.0), s.aussen());
        let hoehe = ly[t.j.1 as usize] - y;
        let mut k = Keil { art: Keilart::Stufen, ort: (p[0], p[2]), hin: (n[0], n[2]), halb: 0.5 * (x1 - x0) + 0.25, oben: p[1] - 0.02, flach: PODEST, lang: 0.0, fuss: [0.0; 2] };
        k.flach = podest(&k);
        // (a door on a loading ramp: that one is before it)
        if p[1] - hoch(k.ecke(k.flach + 0.05, 0.0)) <= if hoehe < NIEDRIG { KANTE } else { SCHRITT } || p[1] > 3.0 || teile[s.trakt as usize].hat(merkmal::RAMPE) && { let h = teile[s.trakt as usize].hin; h.0 * n[0] + h.1 * n[2] > 0.9 } {
            continue;
        }
        v.push(hinab(k));
    }
    // ---- none in the middle of a drive up to a gate: from there one steps in; beside one as broad as there is room
    if !v.is_empty() {
        for r in fahrbahnen(b, haus, boden).iter().filter(|r| r.art == Keilart::Auffahrt) {
            v.retain_mut(|k| {
                let d = (k.ort.0 - r.ort.0, k.ort.1 - r.ort.1);
                let (weit, quer) = (d.0 * r.hin.0 + d.1 * r.hin.1, (d.1 * r.hin.0 - d.0 * r.hin.1).abs());
                if k.hin.0 * r.hin.0 + k.hin.1 * r.hin.1 < 0.9 || weit.abs() > 1.0 || quer > r.halb + k.halb {
                    return true;
                }
                k.halb = k.halb.min(quer - r.halb);
                k.halb > 0.40
            });
        }
    }
    // ---- up on a loading ramp: at the end where nothing stands, else before its middle
    for (i, t) in teile.iter().enumerate().filter(|t| t.1.hat(merkmal::RAMPE) && !t.1.hat(merkmal::RUND)) {
        let w = wand(t, 0);
        let oben = t.ab + LADERAMPE[1];
        let frei = |k: &Keil| [0.3f32, 1.2, 2.0].iter().all(|l| [-1.0f32, 0.0, 1.0].iter().all(|q| { let p = k.ecke(*l, *q); lage::davor(b, haus, i, p.0, p.1) < null + 0.2 }));
        let neu = |ort: P, hin: P| Keil { art: Keilart::Stufen, ort, hin, halb: 0.9, oben, flach: 0.0, lang: 0.0, fuss: [0.0; 2] };
        let enden = [1.0f32, -1.0].map(|s| neu(w.ort(s * w.halb, 1.35), (w.u.0 * s, w.u.1 * s)));
        let k = enden.into_iter().find(|k| frei(k)).unwrap_or_else(|| neu(w.ort(0.0, LADERAMPE[0]), w.aus));
        v.push(hinab(k));
    }
    v
}
