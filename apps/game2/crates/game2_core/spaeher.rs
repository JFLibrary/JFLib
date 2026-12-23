// spaeher -- (Munster) how a crew uses a scout car with an observation head on its mast (mast.rs; the Fennek): it looks for the others and keeps away
// from them.  A part of panzer_ki.rs: the driving, the looking and the gun are the other crews'
//
//   a place    not far from where the car is and no nearer to the others than it has to be, where a rise hides the car and the head looks over
//              it (they come nearer by themselves); it is worked out a candidate a tick
//   there      the mast goes out, the observer sweeps the head (mast.rs) and reports; as long as he has somebody in the picture they stay, else
//              they look from somewhere else after a while
//   seen       as soon as the car itself stands in sight of something that can hurt it, or was hit: the mast in, smoke, away behind the next rise
//              farther off.  The machine gun is for what it goes through

use super::*;
use crate::munster::{wald, HALB};
use crate::waffen::Waffe;

/// it keeps so far from the others (m), goes away from one that has come nearer
const ABSTAND: [f64; 2] = [460.0, 1040.0];
const ZU_NAH: f64 = 330.0;
/// the places it thinks about: so much nearer to him than the car is now, or, going away, so much farther (m); that many to each side, so far
/// from one to the next (m)
const NAEHER: [f64; 4] = [0.0, 90.0, 180.0, 280.0];
const FERNER: [f64; 4] = [90.0, 180.0, 270.0, 380.0];
const SEITLICH: f64 = 75.0;
const PLAETZE: u32 = 28;
/// so long it looks from a place without finding anybody, with somebody in the picture, drives there at most, stays away from where it was seen (s)
const SCHAUT: f64 = 34.0;
const BLEIBT: f64 = 110.0;
const UNTERWEGS: f64 = 110.0;
const MEIDET: f64 = 25.0;
/// the car's own height that has to be hidden, the head's (m over the ground)
const WAGEN: f64 = 2.0;
const KOPF: f64 = 3.2;

#[derive(Clone, Debug, Default)]
pub struct Spaeher {
    /// the place it looks from or drives to; since when (s): on its way, there
    pub ort: Option<[f64; 2]>,
    seit: f64,
    pub dort: f64,
    /// the search: the next candidate, the best so far
    naechster: u32,
    best: Option<(f64, [f64; 2])>,
    /// where the one stands that it goes away from, for how long still
    vor: Option<(Vec3, f64)>,
    /// how often it has gone away (the tests read it)
    pub floh: u32,
}

/// what it can hurt this car with
fn gefaehrlich(z: &Ziel, haut: f64) -> bool {
    !z.wrack && !z.geparkt && !z.luft && !z.bau.art.dienst() && z.bau.w.waffen.iter().any(|w: &Waffe| w.durchschlag > 1.5 * haut)
}

/// the ground there: its height where it is level enough and there is room around it for the car
fn grund(sim: &Simulation, x: f64, z: f64) -> Option<f64> {
    let land = Filter::mask(EBENE_WELT | EBENE_TUER);
    let (_, h) = sim.world().ray_cast(Vec3::new(x, 260.0, z), -Vec3::Y, 400.0, &land)?;
    let hier = Vec3::new(x, h.point.y + 1.0, z);
    let eng = [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z].into_iter().any(|r| sim.world().ray_cast(hier, r, 5.5, &land).is_some());
    (h.normal.y > 0.95 && !eng).then_some(h.point.y)
}

impl Ki {
    /// a scout car's crew: where it goes, its mast, what of the gunner's wishes stays
    pub(super) fn spaehen(&mut self, b: &Lagebild, p: &Panzer, l: &physics::Iso, a: &mut Auftrag) {
        let hier = [l.pos.x, l.pos.z];
        // ---- the gun: what it does not go through it lets be (the flash only shows where it stands)
        let ziel = self.ziel.map(|i| (i, &b.ziele[i]));
        if ziel.is_some_and(|(_, z)| !z.luft && p.waffe().durchschlag < z.bau.haut) {
            a.feuer = false;
        }
        // ---- seen, hit, or one has come too near: away
        if let Some((_, t)) = self.spaeht.vor.as_mut() {
            *t -= DT;
            if *t <= 0.0 {
                self.spaeht.vor = None;
            }
        }
        let sieht = ziel.filter(|(_, z)| gefaehrlich(z, p.bau.haut)).map(|(_, z)| z.lage.pos);
        let nah = b.ziele.iter().filter(|z| z.seite != p.seite && gefaehrlich(z, p.bau.haut) && weite(z.lage.pos, l.pos) < ZU_NAH).map(|z| z.lage.pos).next();
        let schlag = self.blick.map(|(von, _)| l.pos + Vec3::new(von.x, 0.0, von.z).normalize_or_zero() * 400.0);
        if let Some(q) = sieht.or(schlag).or(nah).filter(|_| self.spaeht.vor.is_none()) {
            self.spaeht = Spaeher { vor: Some((q, MEIDET)), floh: self.spaeht.floh + 1, ..Spaeher::default() };
            self.weg.clear();
            // (smoke only where somebody looks at it)
            a.nebel |= sieht.is_some() && p.nebel > 0;
        }
        // ---- the place to look from
        let gegner = b.ziele.iter().filter(|z| !z.wrack && !z.geparkt && !z.luft && z.seite != p.seite).map(|z| z.lage.pos).min_by(|x, y| weite(*x, l.pos).total_cmp(&weite(*y, l.pos)));
        if self.spaeht.ort.is_none() {
            if let Some(g) = gegner {
                self.platz_suchen(b, l, p.seite, g);
            }
        }
        let steht = |a: &mut Auftrag| (a.vor, a.seite, a.bremse) = (0.0, 0.0, true);
        let Some(ort) = self.spaeht.ort else {
            // (nobody left, or still thinking)
            steht(a);
            self.tun = Tun::Steht;
            return;
        };
        let s = &mut self.spaeht;
        s.seit += DT;
        if d2(ort, hier) < 11.0 {
            // ---- there: the mast out, the sweep
            steht(a);
            a.mast = true;
            s.dort += DT;
            self.tun = Tun::Schaut;
            let sieht_wen = p.mast.as_ref().is_some_and(|m| m.erkannt().next().is_some());
            if s.dort > if sieht_wen { BLEIBT } else { SCHAUT } {
                self.spaeht = Spaeher { floh: s.floh, ..Spaeher::default() };
            }
            return;
        }
        if s.seit > UNTERWEGS {
            self.spaeht = Spaeher { floh: s.floh, vor: s.vor, ..Spaeher::default() };
            return;
        }
        // ---- on its way: first the mast in, then along the ways as the others drive (whom it sees does not stop it)
        if p.mast_aus() > 0.02 {
            steht(a);
            self.tun = Tun::Wartet;
            return;
        }
        if self.neu <= 0.0 || self.weg.is_empty() {
            self.weg = b.strassen.weg(hier, ort, &self.meiden);
            self.am = 0;
        }
        self.neu = 1.0e6;
        let (z, zuletzt) = (self.ziel.take(), self.zuletzt.take());
        self.fahren(b, p, l, a);
        (self.ziel, self.zuletzt) = (z, zuletzt);
    }

    /// one more candidate around him; after the last the best is it
    fn platz_suchen(&mut self, b: &Lagebild, l: &physics::Iso, seite: u8, g: Vec3) {
        let k = self.spaeht.naechster;
        if k >= PLAETZE {
            let best = self.spaeht.best.take();
            (self.spaeht.naechster, self.spaeht.seit, self.spaeht.dort) = (0, 0.0, 0.0);
            // (nothing better than where it stands: from here then)
            self.spaeht.ort = Some(best.map_or([l.pos.x, l.pos.z], |x| x.1));
            self.neu = 0.0;
            self.weg.clear();
            return;
        }
        self.spaeht.naechster += 1;
        // (fan-wise about the line from him to the car, near and far by turns; another fan after every search)
        let mitte = atan2(l.pos.x - g.x, l.pos.z - g.z);
        let weit = clamp(weite(l.pos, g), ABSTAND[0], ABSTAND[1]);
        let fern = if self.spaeht.vor.is_some() { weit + FERNER[(k % 4) as usize] } else { (weit - NAEHER[(k % 4) as usize]).max(ABSTAND[0]) };
        let um = ((k / 4) as f64 * if k.is_multiple_of(2) { 1.0 } else { -1.0 } + 0.3 * f64::from(self.wurf % 5)) * SEITLICH / fern;
        let (s, c) = sincos(mitte + um);
        let augen = |x: f64, z: f64| -> Option<(bool, bool)> {
            let y = grund(b.sim, x, z)?;
            let q = g + Vec3::new(0.0, 1.7, 0.0);
            Some((b.frei(Vec3::new(x, y + WAGEN, z), q, 4.0), b.frei(Vec3::new(x, y + KOPF, z), q, 4.0)))
        };
        // ---- away from him in steps, until the ground hides the car and not the head
        let mut hier: Option<(f64, [f64; 2])> = None;
        for schritt in 0..5 {
            let r = fern + 14.0 * schritt as f64;
            let (x, z) = (g.x + r * s, g.z + r * c);
            if x.abs() > 0.80 * HALB || z.abs() > 0.80 * HALB || wald(x, z) > 0.2 {
                continue;
            }
            let Some((wagen, kopf)) = augen(x, z) else { continue };
            let wert = match (wagen, kopf) {
                (false, true) => 100.0,
                (true, _) => 12.0,
                _ => 0.0,
            };
            if hier.is_none_or(|h| wert > h.0) {
                hier = Some((wert, [x, z]));
            }
            if wert > 50.0 {
                break;
            }
        }
        let Some((wert, q)) = hier else { return };
        let ort = Vec3::new(q[0], 0.0, q[1]);
        let nah = b.ziele.iter().filter(|z| !z.wrack && !z.geparkt && !z.luft && z.seite != seite).filter(|z| weite(z.lage.pos, ort) < ZU_NAH + 60.0).count();
        let gemieden = self.spaeht.vor.is_some_and(|(v, _)| weite(v, ort) < 420.0);
        let wert = wert - 0.06 * d2(q, [l.pos.x, l.pos.z]) - 45.0 * nah as f64 - if gemieden { 60.0 } else { 0.0 };
        if self.spaeht.best.is_none_or(|x| wert > x.0) {
            self.spaeht.best = Some((wert, q));
        }
    }
}
