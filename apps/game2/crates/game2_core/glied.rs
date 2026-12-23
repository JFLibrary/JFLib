// glied -- (Munster) a vehicle of two cars on tracks with a joint between them (content/fahrzeuge/FAHRZEUG.md, "Zwei Wagen"): the front one has the
// motor, the seats and the weapon, its file names the kind of the rear one (GLIED) and the pin (HAKEN); the rear one's ANTRIEB is "glied".  Nothing here
// knows a certain vehicle
//
//   Bauart::nachlaeufer    whether a kind is such a rear car
//   Gefecht::hinterer      the rear car of a front one (it stands right after it in the list, `dazu` puts it there), `vorderer` the other way
//   Gefecht::gliedern      before the physics' step, for every such pair: hooked on by itself where the pin and the eye meet (also after the two were
//                          put up, or were mended apart from each other); the rear one's tracks
//
// The rear car is a tracked vehicle like the others, with springs and tracks of its own; only that nobody sits in it: its tracks run as fast as the
// front one's.  Such a vehicle steers by bending: the front car turns about its middle no tighter than `kreis`, and the rear one's tracks turn it until
// the two stand at the angle at which both follow the same circle; backwards the same, so it does not jackknife.  The pin itself is the ball joint
// of anhaenger.rs.  A wreck lets go of the other one, which stays where it is (the rear one) or drives on alone (the front one).

use physics::math::{atan2, clamp};
use physics::{Iso, Simulation, Vec3};

use crate::anhaenger::Anhaenger;
use crate::arten::Art;
use crate::bauart::Bauart;
use crate::gefecht::Gefecht;
use crate::panzer::{lage_von, SCHLUPF, VORN};

/// so near the eye has to be to the pin that it catches (m: over the ground, in height)
const FASST: [f64; 2] = [0.60, 0.45];
/// how fast the rear car goes to its angle (1/s), at most (rad/s)
const FOLGT: f64 = 1.8;
const FOLGT_MAX: f64 = 0.6;
/// what the cylinders at the joint add: Nm for each rad it is off, for each rad/s it goes too fast, at most (they steer; the tracks go along)
const ZYLINDER: [f64; 3] = [120_000.0, 22_000.0, 30_000.0];

fn gier(l: &Iso) -> f64 {
    let v = l.rot.rotate(VORN);
    atan2(v.x, v.z)
}

impl Bauart {
    /// the rear one of two cars: tracks, but no motor and nobody in it
    pub fn nachlaeufer(&self) -> bool {
        self.gezogen.as_ref().is_some_and(|g| g.glied)
    }
}

/// where the rear car stands when the front one stands there: in line behind it
pub fn dahinter(vorn: &Bauart, hinten: &Bauart, ort: Vec3, gier: f64) -> Vec3 {
    let (Some(h), Some(g)) = (vorn.haken, &hinten.gezogen) else { return ort };
    lage_von(ort, gier).transform_point(h - g.oese)
}

impl Gefecht {
    /// the rear car that belongs to this one
    pub fn hinterer(&self, i: usize) -> Option<usize> {
        let art = self.panzer.get(i)?.bau.glied?;
        self.panzer.get(i + 1).filter(|p| p.bau.art == art).map(|_| i + 1)
    }

    /// the front car this one belongs to; everything else is its own
    pub fn vorderer(&self, k: usize) -> usize {
        if self.panzer.get(k).is_some_and(|p| p.bau.nachlaeufer()) && k > 0 && self.hinterer(k - 1) == Some(k) { k - 1 } else { k }
    }

    pub(crate) fn gliedern(&mut self, sim: &mut Simulation) {
        for i in 0..self.panzer.len() {
            let Some(k) = self.hinterer(i) else { continue };
            let an = self.panzer[k].zug.as_ref().is_some_and(|z| z.an == Some(i));
            if !an {
                // (the brakes hold it where it stands, until the pin is at its eye again)
                if let Some(z) = self.panzer[k].zug.as_mut() {
                    z.zieht = [0.0; 2];
                }
                self.fasst(sim, i, k);
                continue;
            }
            let (a, b) = (self.panzer[i].lage(sim), self.panzer[k].lage(sim));
            let dreht = sim.velocity(self.panzer[i].koerper).map_or(0.0, |v| v.1.y);
            let (vorn, hinten) = (&self.panzer[i], &self.panzer[k]);
            let (Some(h), Some(g)) = (vorn.bau.haken, hinten.bau.gezogen.as_ref()) else { continue };
            // ---- how far the two stand bent against each other, how far they should for the circle the front one is on
            let ist = game::camera::wrap_angle(gier(&a) - gier(&b));
            let soll = if vorn.fahrt.abs() > 0.08 {
                let k = vorn.wende / vorn.fahrt;
                clamp(atan2(h.z.abs() * k, 1.0) + atan2(g.oese.z.abs() * k, 1.0), -0.92 * g.knick, 0.92 * g.knick)
            } else {
                ist
            };
            let wende = dreht - clamp(FOLGT * (soll - ist), -FOLGT_MAX, FOLGT_MAX);
            let wende = if vorn.fahrt.abs() > 0.08 { wende } else { 0.0 };
            let zieht = [1.0, -1.0].map(|x| vorn.fahrt - wende * x * hinten.bau.spur * SCHLUPF);
            // ---- the cylinders press the two to that angle, one against the other
            if vorn.ruhig <= 60 && hinten.zug.as_ref().is_some_and(|z| z.hebt_an.is_none()) {
                let knickt = dreht - sim.velocity(hinten.koerper).map_or(0.0, |v| v.1.y);
                let m = clamp(ZYLINDER[0] * (soll - ist) - ZYLINDER[1] * knickt, -ZYLINDER[2], ZYLINDER[2]);
                let (a, b) = (vorn.koerper, hinten.koerper);
                sim.apply_torque(a, Vec3::new(0.0, m, 0.0));
                sim.apply_torque(b, Vec3::new(0.0, -m, 0.0));
            }
            let (ruht, schleppt, offen) = (vorn.ruhig > 60, vorn.geschleppt, vorn.offen);
            // (in the water: schwimmen.rs)
            let (vor, nach) = self.panzer.split_at_mut(k);
            crate::schwimmen::mit_dem_vorderen(&vor[i], &mut nach[0], dreht, &a, &b);
            let q = &mut self.panzer[k];
            // (at rest it is held as every parked one is, but not before the front one)
            if !ruht {
                q.ruhig = q.ruhig.min(60);
            }
            (q.geschleppt, q.offen) = (schleppt, offen);
            if let Some(z) = q.zug.as_mut() {
                z.zieht = zieht;
            }
        }
    }

    /// the pin at the eye: it catches
    fn fasst(&mut self, sim: &Simulation, i: usize, k: usize) {
        if self.abstand_haken(sim, i, k).is_none_or(|d| d[0] > FASST[0] || d[1] > FASST[1]) {
            return;
        }
        let (Some((a, _)), Some((b, _))) = (self.haken_ort(sim, i), self.oese_ort(sim, k)) else { return };
        let von = self.panzer[i].lage(sim).rot.inverse_rotate(b - a);
        let seite = self.panzer[i].seite;
        let q = &mut self.panzer[k];
        (q.ruhig, q.seite) = (0, seite);
        if let Some(z) = q.zug.as_mut() {
            z.fassen(i, von);
        }
    }

    /// another vehicle put up: does it bring its rear car along?
    pub(crate) fn mit_glied(&self, art: Art) -> Option<Art> {
        self.bau.get(art.nr()).and_then(|b| b.glied)
    }
}

impl Anhaenger {
    /// on the pin of that one; the last hand's breadth it slides on
    fn fassen(&mut self, an: usize, von: Vec3) {
        (self.an, self.hebt_an, self.wende) = (Some(an), Some((von, 1.0)), 0.0);
    }
}
