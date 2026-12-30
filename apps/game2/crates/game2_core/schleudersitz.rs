// schleudersitz -- (Munster) out of a jet in the air: the seat throws the pilot out, his parachute opens, he comes down and walks on
//
//   Schirm        how far he is: where, how fast, the parachute 0 packed .. 1 open, the seat that falls beside him
//   schleudern    the canopy goes, the seat fires; the jet flies on without him until it meets the ground.  By the key (E twice), and by itself
//                 before the jet breaks up: nobody is ever in it then
//   schirm_tick   a tick of his way down: the keys drift him a little, on the ground the figure is the player's again
//
// Who comes down beyond the map is brought back to the airfield: nothing there is a ground one could walk on.

use alloc::vec::Vec;

use physics::math::clamp;
use physics::{CharacterState, Filter, Vec3};

use crate::flugplatz;
use crate::kamera;
use crate::panzer::{einheit, Platz, VORN};
use crate::spiel::{Eingabe, Ereignis, Modus, Spiel, DT, TAKTE};
use crate::welt::EBENE_WELT;

/// the seat's rocket burns so long, the parachute begins to open then, is open after (s)
const BRENNT: f64 = 0.35;
const OEFFNET: f64 = 1.5;
const OFFEN: f64 = 1.3;
/// the second press of the key within this time (ticks)
const NOCHMAL: u64 = 2 * TAKTE as u64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schirm {
    /// the pilot's feet, his speed, the seconds since the seat fired
    pub ort: Vec3,
    pub v: Vec3,
    pub seit: f64,
    /// 0 packed .. 1 open
    pub offen: f64,
    /// the empty seat, its speed (it lies once that is nothing); the canopy that flew off
    pub sitz: Vec3,
    sitz_v: Vec3,
    pub haube: Vec3,
    haube_v: Vec3,
    /// which vehicle he left
    pub jet: usize,
}

impl Spiel {
    /// the key to get out, pressed in a jet in the air: the second press within two seconds does it -> whether it was for the seat
    pub(crate) fn notausstieg(&mut self) -> bool {
        // (the Pegasus has none)
        let Some(j) = self.panzer().and_then(|p| p.jet()).filter(|j| j.kabine.is_none()) else { return false };
        if j.boden && j.tempo < 30.0 {
            return false;
        }
        if self.takt < self.notaus + NOCHMAL && self.notaus > 0 {
            self.schleudern();
        } else {
            self.notaus = self.takt;
            self.melde("Noch einmal E: Schleudersitz.", Vec::new());
        }
        true
    }

    /// out he goes
    pub fn schleudern(&mut self) {
        let Some(g) = self.gefecht.as_mut() else { return };
        let nr = g.mein;
        let Some(p) = g.panzer.get_mut(nr) else { return };
        let l = p.lage(&self.sim);
        let auge = p.bau.luft.as_ref().map_or(Vec3::new(0.0, 3.0, 4.0), |f| f.pilot);
        p.platz = Platz::Kommandant;
        let Some(j) = p.flug.as_mut().and_then(|f| f.jet.as_mut()) else { return };
        // (it broke up in this very step: from where it was before, and as fast as it was)
        let (ort, v) = if p.schaden.ende.is_some() || p.schaden.struktur <= 0.0 { j.vorher } else { (l.pos, self.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0)) };
        j.leer = true;
        // (its nose sinks slowly from now on)
        let vorn = l.rot.rotate(VORN);
        j.ziel = einheit(Vec3::new(vorn.x, (vorn.y - 0.2).clamp(-0.5, 0.05), vorn.z), VORN);
        let up = l.rot.rotate(Vec3::Y);
        // (always upwards, whichever way the aircraft lies)
        let hinaus = einheit(up + Vec3::new(0.0, 0.8, 0.0), Vec3::Y);
        let o = ort + l.rot.rotate(auge - Vec3::new(0.0, 1.1, 0.0)) + hinaus * 1.2;
        let v = v * 0.9 + hinaus * 14.0;
        self.schirm = Some(Schirm { ort: o, v, seit: 0.0, offen: 0.0, sitz: o, sitz_v: v, haube: o + hinaus, haube_v: v * 0.8 + hinaus * 9.0 - vorn * 14.0, jet: nr });
        self.notaus = 0;
        self.figur = CharacterState::new(o);
        self.gier = physics::math::atan2(-vorn.x, -vorn.z);
        self.modus = Modus::ZuFuss;
        (self.kamera.min_distance, self.kamera.max_distance, self.kamera.distance) = (6.0, 30.0, 13.0);
        (self.kamera.pitch, self.kamera.pitch_min, self.kamera.pitch_max) = (-0.25, -1.2, 0.8);
        self.kamera.yaw = self.gier;
        self.kamera_setzen();
        self.ereignisse.push(Ereignis::Ausgestiegen);
        self.laute.push(crate::umfeld::Laut { art: crate::umfeld::LautArt::Raketenstart, ort: o });
        self.melde("Schleudersitz! Der Fallschirm öffnet sich von selbst.", Vec::new());
    }

    /// a tick of the way down
    pub(crate) fn schirm_tick(&mut self, e: &Eingabe) {
        let Some(mut s) = self.schirm else { return };
        s.seit += DT;
        s.offen = clamp((s.seit - OEFFNET) / OFFEN, 0.0, 1.0);
        // ---- the rocket, the air, the weight; under the open parachute a little to where he pulls
        if s.seit < BRENNT {
            s.v = s.v + Vec3::new(0.0, 125.0 * DT, 0.0);
        }
        let wish = game::camera::walk_dir(self.kamera.yaw, clamp(e.vor, -1.0, 1.0), clamp(e.seite, -1.0, 1.0)) * (3.2 * s.offen);
        let haelt = 0.16 + 1.5 * s.offen * s.offen;
        let d = Vec3::new(s.v.x - wish.x, s.v.y, s.v.z - wish.z);
        s.v = s.v - d * (haelt * DT).min(0.5) - Vec3::new(0.0, 9.81 * DT, 0.0);
        let filter = Filter::mask(EBENE_WELT);
        let karte = self.karte.as_ref();
        let land = karte.and_then(|k| k.gelaende.land);
        // (the seat and the canopy fall on their own)
        for (o, v) in [(&mut s.sitz, &mut s.sitz_v), (&mut s.haube, &mut s.haube_v)] {
            if *v == Vec3::ZERO {
                continue;
            }
            *v = *v * (1.0 - 0.14 * DT) - Vec3::new(0.0, 9.81 * DT, 0.0);
            let weg = *v * DT;
            let l = weg.length().max(1e-9);
            match self.sim.world().ray_cast(*o, weg * (1.0 / l), l, &filter) {
                Some((_, h)) => (*o, *v) = (h.point, Vec3::ZERO),
                None => *o = *o + weg,
            }
            // (a region: they come down where no body is the ground)
            if let Some(h) = karte.filter(|_| land.is_some() && flugplatz::draussen(o.x, o.z)).map(|k| k.hoehe(o.x, o.z)).filter(|h| o.y < *h) {
                (o.y, *v) = (h, Vec3::ZERO);
            }
            if o.y < -60.0 {
                *v = Vec3::ZERO;
            }
        }
        if s.seit < OEFFNET - 0.2 {
            (s.sitz, s.sitz_v) = (s.ort - Vec3::new(0.0, 0.1, 0.0), s.v);
        }
        let weg = s.v * DT;
        // (with a region he walks on from wherever he comes down)
        let aussen = flugplatz::draussen(s.ort.x, s.ort.z) && self.karte.is_some() && land.is_none();
        let unten = if aussen {
            let h = crate::munster::fern(None, s.ort.x, s.ort.z);
            (s.ort.y + weg.y < h).then(|| Vec3::new(s.ort.x, h, s.ort.z))
        } else {
            let von = s.ort + Vec3::new(0.0, 0.9, 0.0);
            let lang = weg.length().max(1e-9);
            self.sim.world().ray_cast(von, weg * (1.0 / lang), lang + 0.9, &filter).filter(|(_, h)| h.normal.y > 0.2).map(|(_, h)| h.point)
        };
        // (into the water: he swims, waten.rs)
        let unten = unten.or_else(|| self.schwimmhoehe(s.ort.x, s.ort.z).filter(|y| !aussen && s.ort.y + weg.y < *y).map(|y| Vec3::new(s.ort.x, y, s.ort.z)));
        s.ort = s.ort + weg;
        self.gier = game::camera::wrap_angle(self.gier + game::camera::wrap_angle(self.kamera.yaw - self.gier) * (1.2 * DT));
        self.figur.position = s.ort;
        self.figur.velocity = Vec3::ZERO;
        self.luft = 10;
        let Some(p) = unten.or((s.seit > 900.0).then_some(s.ort)) else {
            self.schirm = Some(s);
            return;
        };
        // ---- down
        self.schirm = None;
        self.luft = 0;
        let (ort, text) = if aussen || s.seit > 900.0 {
            let y = flugplatz::PLATZ_Y + 0.02;
            (Vec3::new(flugplatz::STAND[0] + 9.0, y, flugplatz::STAND[1] + 17.0), "Gut gelandet. Ein Hubschrauber hat Sie zum Flugplatz zurückgebracht.")
        } else {
            (p + Vec3::new(0.0, 0.02, 0.0), "Gut gelandet.")
        };
        self.figur = CharacterState::new(ort);
        (self.kamera.min_distance, self.kamera.max_distance, self.kamera.distance) = (kamera::ARM_MIN, kamera::ARM_MAX, kamera::ARM);
        (self.kamera.pitch, self.kamera.pitch_min, self.kamera.pitch_max) = (kamera::NICK, kamera::NICK_MIN, kamera::NICK_MAX);
        self.kamera_setzen();
        self.melde(text, Vec::new());
    }
}
