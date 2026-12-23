// spaeher -- (Munster) how a crew uses a scout car with an observation head on its mast (mast.rs; the Fennek): it looks for the others and keeps away
// from them.  A part of panzer_ki.rs: the driving, the looking and the gun are the other crews'
//
//   a place    not far from where the car is and no nearer to the others than it has to be, where a rise hides the car and the head looks over
//              it (they come nearer by themselves); it is worked out a candidate a tick
//   there      the mast goes out, the observer sweeps the head (mast.rs) about where they come from and reports; as long as he has somebody in
//              the picture they stay, else they look from somewhere else after a while
//   seen       as soon as the car itself stands in sight of something that can hurt it, or was hit: the mast in, smoke, away behind the next rise
//              farther off.  The machine gun is for what it goes through

use super::*;
use crate::munster::{wald, HALB};
use crate::waffen::Waffe;

/// it keeps so far from the others (m), goes away from one that has come nearer
const ABSTAND: f64 = 460.0;
const ZU_NAH: f64 = 330.0;
/// the places it thinks about: so much nearer to him than the car is now, or, going away, so much farther (m); that many to each side, so far
/// from one to the next (m)
const NAEHER: [f64; 4] = [0.0, 90.0, 180.0, 280.0];
const FERNER: [f64; 4] = [90.0, 180.0, 270.0, 380.0];
const SEITLICH: f64 = 75.0;
const PLAETZE: u32 = 28;
/// as long as none of them is worth so much it looks farther round, so often
const GUT: f64 = 24.0;
const WEITER: u32 = 3;
/// so much wood on the way (m) and nobody is seen through it
const HOLZ: f64 = 24.0;
/// so long it looks from a place without finding anybody, with somebody in the picture, drives there at most, stays away from where it was seen (s)
const SCHAUT: f64 = 22.0;
const BLEIBT: f64 = 110.0;
const UNTERWEGS: f64 = 110.0;
const MEIDET: f64 = 25.0;
/// the car's own height that has to be hidden, the head's (m over the ground; it stands some metres beside the place: a little to spare)
const WAGEN: f64 = 2.1;
const KOPF: f64 = 3.1;
/// his way is looked at in such steps, so many (m); what the head sees of it counts up to so many of them, and only where he is not too near
const SCHRITTE: u32 = 12;
const SCHRITTWEITE: f64 = 100.0;
const REICHT: u32 = 4;
/// so fast he comes nearer for each metre of the car's own way (their speeds), so fast at all (m/s): what he has behind him then is not worth a look,
/// and the crew waits until he can have come to where they see him
const NAEHERT: f64 = 0.65;
const KOMMT: f64 = 7.0;

#[derive(Clone, Debug, Default)]
pub struct Spaeher {
    /// the place it looks from or drives to; since when (s): on its way, there
    pub ort: Option<[f64; 2]>,
    seit: f64,
    pub dort: f64,
    /// how far it still is to there (m); it has come there
    weg: f64,
    da: bool,
    /// the search: the next candidate, the best so far
    naechster: u32,
    weiter: u32,
    /// where he will be: his way to the nearest of the car's side
    kommt: Vec<Vec3>,
    /// what it is worth, where, how long it can take until he comes in sight there (s)
    best: Option<(f64, [f64; 2], f64)>,
    /// ... of the place it has chosen
    bis: f64,
    /// it has looked from there and found nobody
    leer: Option<[f64; 2]>,
    /// where the one stands that it goes away from, for how long still
    vor: Option<(Vec3, f64)>,
    /// how often it has gone away (the tests read it)
    pub floh: u32,
}

/// what it can hurt this car with
fn gefaehrlich(z: &Ziel, haut: f64) -> bool {
    !z.wrack && !z.geparkt && !z.luft && !z.bau.art.dienst() && z.bau.w.waffen.iter().any(|w: &Waffe| w.durchschlag > 1.5 * haut)
}

/// a wood between two places
fn im_holz(a: Vec3, b: Vec3) -> bool {
    let d = b - a;
    let n = (weite(a, b) / 12.0).max(1.0);
    let mut holz = 0.0;
    (1..n as u32).any(|k| {
        let q = a + d * (k as f64 / n);
        holz += if wald(q.x, q.z) > 0.3 { 12.0 } else { 0.0 };
        holz > HOLZ
    })
}

/// so many metres along a way
fn entlang(weg: &[[f64; 2]], mut m: f64) -> [f64; 2] {
    for w in weg.windows(2) {
        let d = d2(w[0], w[1]);
        if m <= d && d > 0.0 {
            return [w[0][0] + (w[1][0] - w[0][0]) * m / d, w[0][1] + (w[1][1] - w[0][1]) * m / d];
        }
        m -= d;
    }
    weg.last().copied().unwrap_or_default()
}

fn boden(sim: &Simulation, x: f64, z: f64) -> Option<Vec3> {
    sim.world().ray_cast(Vec3::new(x, 260.0, z), -Vec3::Y, 400.0, &Filter::mask(EBENE_WELT)).map(|(_, h)| h.point)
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
        // (it stands where it was worked out that the head sees: some metres on the view can be gone)
        let weg = d2(ort, hier);
        s.da |= weg < 4.0 || (weg < 14.0 && weg > s.weg + 0.02);
        s.weg = weg;
        if s.da {
            // ---- there: the mast out, the sweep
            steht(a);
            a.mast = Some(gegner.map_or(0.0, |g| im_rumpf(l, g - l.pos)[0]));
            s.dort += DT;
            self.tun = Tun::Schaut;
            let sieht_wen = p.mast.as_ref().is_some_and(|m| m.erkannt().next().is_some());
            if s.dort > if sieht_wen { BLEIBT } else { SCHAUT + s.bis } {
                self.spaeht = Spaeher { floh: s.floh, leer: (!sieht_wen).then_some(hier), ..Spaeher::default() };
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
        a.vor = a.vor.min((KRIECHEN + 0.25 * weg) / p.bau.w.vor);
        if weg < 14.0 {
            // (the last metres straight to it: the others leave off sooner)
            let w = im_rumpf(l, Vec3::new(ort[0], l.pos.y, ort[1]) - l.pos)[0];
            (a.vor, a.seite, a.bremse) = (KRIECHEN / p.bau.w.vor, -clamp(1.9 * w, -1.0, 1.0), false);
        }
        (self.ziel, self.zuletzt) = (z, zuletzt);
    }

    /// one more candidate around him; after the last the best is it
    fn platz_suchen(&mut self, b: &Lagebild, l: &physics::Iso, seite: u8, g: Vec3) {
        let k = self.spaeht.naechster;
        if k >= PLAETZE {
            // (nothing good near by: once more, farther round)
            if self.spaeht.weiter < WEITER && self.spaeht.best.is_none_or(|x| x.0 < GUT) {
                (self.spaeht.naechster, self.spaeht.weiter) = (0, self.spaeht.weiter + 1);
                return;
            }
            let best = self.spaeht.best.take();
            self.spaeht.weiter = 0;
            self.spaeht.kommt.clear();
            (self.spaeht.naechster, self.spaeht.seit, self.spaeht.dort) = (0, 0.0, 0.0);
            (self.spaeht.weg, self.spaeht.da) = (0.0, false);
            // (nothing better than where it stands: from here then)
            self.spaeht.ort = Some(best.map_or([l.pos.x, l.pos.z], |x| x.1));
            self.spaeht.bis = best.map_or(0.0, |x| x.2);
            self.neu = 0.0;
            self.weg.clear();
            return;
        }
        self.spaeht.naechster += 1;
        if self.spaeht.kommt.is_empty() {
            let zu = b.ziele.iter().filter(|z| !z.wrack && !z.geparkt && !z.luft && z.seite == seite).map(|z| z.lage.pos).min_by(|x, y| weite(*x, g).total_cmp(&weite(*y, g))).unwrap_or(l.pos);
            let mut weg = b.strassen.weg([g.x, g.z], [zu.x, zu.z], &[]);
            weg.insert(0, [g.x, g.z]);
            let auge = |k: u32| {
                let q = entlang(&weg, SCHRITTWEITE * f64::from(k));
                boden(b.sim, q[0], q[1]).unwrap_or(g) + Vec3::new(0.0, 1.7, 0.0)
            };
            self.spaeht.kommt = (0..SCHRITTE).map(auge).collect();
        }
        let kommt = &self.spaeht.kommt;
        // (fan-wise about the line from him to the car, near and far by turns; another fan after every search)
        let mitte = atan2(l.pos.x - g.x, l.pos.z - g.z);
        let weit = weite(l.pos, g).max(ABSTAND);
        let mal = 1.0 + 0.7 * f64::from(self.spaeht.weiter);
        let fern = if self.spaeht.vor.is_some() { weit + FERNER[(k % 4) as usize] } else { (weit - mal * NAEHER[(k % 4) as usize]).max(ABSTAND) };
        let um = ((k / 4) as f64 * if k.is_multiple_of(2) { 1.0 } else { -1.0 } + 0.3 * f64::from(self.wurf % 5)) * mal * SEITLICH / fern;
        let (s, c) = sincos(mitte + um);
        // (how much the head sees of the way he still has before him when the car is there, from how much of that the car is seen; when he comes there)
        let augen = |x: f64, z: f64| -> Option<(u32, u32, f64)> {
            let y = grund(b.sim, x, z)?;
            let ort = Vec3::new(x, y, z);
            let sieht = |hoch: f64, q: Vec3| b.frei(ort + Vec3::new(0.0, hoch, 0.0), q, 4.0);
            let war = NAEHERT * weite(l.pos, ort) / SCHRITTWEITE;
            let kopf = kommt.iter().enumerate().filter(|&(i, &q)| i as f64 >= war && weite(q, ort) > ZU_NAH + 40.0 && sieht(KOPF, q) && !im_holz(ort, q)).take(REICHT as usize);
            let (kopf, wagen, erst) = kopf.fold((0, 0, None), |n, (i, &q)| (n.0 + 1, n.1 + u32::from(sieht(WAGEN, q)), n.2.or(Some(i))));
            Some((kopf, wagen, erst.map_or(0.0, |i| (i as f64 - war) * SCHRITTWEITE / KOMMT)))
        };
        // ---- away from him in steps, until the ground hides the car and not the head
        let mut hier: Option<(f64, [f64; 2], f64)> = None;
        for schritt in 0..5 {
            let r = fern + 14.0 * schritt as f64;
            let (x, z) = (g.x + r * s, g.z + r * c);
            if x.abs() > 0.80 * HALB || z.abs() > 0.80 * HALB || wald(x, z) > 0.2 {
                continue;
            }
            let Some((kopf, wagen, bis)) = augen(x, z) else { continue };
            let wert = 25.0 * f64::from(kopf) - 20.0 * f64::from(wagen) - 0.2 * bis;
            if hier.is_none_or(|h| wert > h.0) {
                hier = Some((wert, [x, z], bis));
            }
            if wert > 90.0 {
                break;
            }
        }
        let Some((wert, q, bis)) = hier else { return };
        let ort = Vec3::new(q[0], 0.0, q[1]);
        let nah = b.ziele.iter().filter(|z| !z.wrack && !z.geparkt && !z.luft && z.seite != seite).filter(|z| weite(z.lage.pos, ort) < ZU_NAH + 60.0).count();
        let gemieden = self.spaeht.vor.is_some_and(|(v, _)| weite(v, ort) < 420.0) || self.spaeht.leer.is_some_and(|v| d2(v, q) < 45.0);
        let wert = wert - 0.10 * d2(q, [l.pos.x, l.pos.z]) - 45.0 * nah as f64 - if gemieden { 60.0 } else { 0.0 };
        if self.spaeht.best.is_none_or(|x| wert > x.0) {
            self.spaeht.best = Some((wert, q, bis));
        }
    }
}
