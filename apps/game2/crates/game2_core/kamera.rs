// kamera -- the camera over the shoulder (S14, after wave 4): on foot behind the figure's right shoulder, the figure a little
// left of the picture's middle; behind the car while driving.  Part of the tick, deterministic like the rest.
//
//   the rig       on foot: a pivot SEITE right of the head's middle and HOEHE above the head, the eye ARM behind the
//                 pivot along the view (yaw and pitch: lib/game's Follow, its distance the arm the wheel sets between
//                 ARM_MIN and ARM_MAX); the view goes through the pivot.  In the car: the pivot over the chassis, the eye
//                 ABSTAND_AUTO behind it, the yaw swinging back behind the car (FREI_AUTO ticks after the last look)
//   looking       the right mouse button held (the window: never a pointer lock, the pointer stays free), the arrow keys
//                 or the pad's right stick turn the view (Eingabe::blick_x/_y); Eingabe::umsehen says one of them is held.
//                 On foot the view stays where it was left: releasing the button changes nothing, the camera does not
//                 swing back on its own.  The figure walks along the view's ground direction (W forward, S back, A D to
//                 the sides) and turns towards where it walks (spiel.rs, DREHEN): starting to walk forward turns it
//                 into the view; standing, it does not turn, the view goes round it.  In the car the view swings back
//                 behind the car FREI_AUTO ticks after the button was released (or the stick let go)
//   spring arm    a sphere of PROBE cast from the head to the pivot (a wall on the right pulls the pivot in towards the
//                 head) and from the pivot back to the eye (a wall behind pulls the eye in): pulled in at once, so the
//                 eye is never behind a wall; eased out again after HALTEN ticks without a pull, at most RAUS metres a
//                 second, so a lamp post passing behind does not make it jump in and out.  Against the static world,
//                 the door's leaves, the people and (on foot) the car
//   steps         the pivot's height follows the feet with a spring (HOEHE_FEDER of the difference a tick): a step up
//                 or down a kerb does not jerk the picture; a jump of more than a metre (loading a save, a script's
//                 place) is taken at once
//   near          when the eye comes nearer than NAH_KOPF to the head or NAH_KOERPER to the body's axis (a corner with
//                 walls behind and to the right), the figure is hidden (Spiel::kamera_nah; render3d has no fade per
//                 instance); the pivot rises over the head as the arm and the shoulder shrink (UEBER), so it seldom
//                 comes to that

use physics::math::{clamp, sqrt};
use physics::{Filter, Iso, Shape, Vec3};

use crate::spiel::{Modus, Spiel, DT, TAKTE};
use crate::welt::{EBENE_LEUTE, EBENE_TUER, EBENE_WELT};

/// the pivot right of the head's middle (m): the figure stands a little left of the picture's middle
pub const SEITE: f64 = 0.45;
/// the pivot above the head (the head at spiel::KOPF over the feet standing; haltung.rs: lower crouched and lying)
pub const HOEHE: f64 = 0.08;
/// the eye behind the pivot (m): default, nearest and farthest the wheel sets
pub const ARM: f64 = 2.1;
pub const ARM_MIN: f64 = 1.0;
pub const ARM_MAX: f64 = 4.5;
/// the pitch at the start and after getting out (rad, negative: looking down)
pub const NICK: f64 = -0.1;
/// the pitch's limits on foot (down, up)
pub const NICK_MIN: f64 = -1.05;
pub const NICK_MAX: f64 = 0.6;
/// the car: the pivot over the chassis' centre, the eye behind it, the pitch, ticks before the view swings back
pub const AUTO_DREHPUNKT: f64 = 0.9;
pub const ABSTAND_AUTO: f64 = 7.0;
pub const NICK_AUTO: f64 = -0.2;
pub const FREI_AUTO: u32 = TAKTE;
/// (Munster) the Tiger: the pivot over its ground point (above the hatch, so that the middle of the picture is free), the eye behind it
pub const PANZER_DREHPUNKT: f64 = 3.9;
pub const ABSTAND_PANZER: f64 = 11.0;
pub const NICK_PANZER: f64 = -0.14;
/// behind a lorry with something on its hook: both in the picture
pub const ABSTAND_GESPANN: f64 = 23.0;
/// behind the tractor of a low-loader
pub const ABSTAND_SATTELZUG: f64 = 27.0;
/// behind a helicopter: higher over its ground point, farther away
pub const LUFT_DREHPUNKT: f64 = 5.6;
pub const ABSTAND_LUFT: f64 = 19.0;
/// behind a jet (jet.rs: its own camera; the wheel sets this)
pub const ABSTAND_JET: f64 = 21.0;
/// the spring arm: the probe's radius, ticks before easing out, how fast it eases out (m/s)
pub const PROBE: f64 = 0.18;
pub const HALTEN: u32 = 12;
pub const RAUS: f64 = 2.5;
/// the pivot's height follows the feet by this share a tick
pub const HOEHE_FEDER: f64 = 0.2;
/// in a room lower than this over the feet the arm is no longer than that (m)
pub const ZIMMER: [f64; 2] = [3.0, 1.6];
/// the figure hidden when the eye is nearer than this to its head or to its body's axis; shown again only beyond NAH_ZURUECK
/// more (so it does not flicker at the edge)
pub const NAH_KOPF: f64 = 0.33;
pub const NAH_KOERPER: f64 = 0.3;
pub const NAH_ZURUECK: f64 = 0.05;
/// how far the pivot rises over the head when arm and shoulder are pulled in to nothing
pub const UEBER: f64 = 0.35;

/// the distance of point p from the segment a b
fn zur_strecke(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    let t = if l2 > 0.0 { clamp((p - a).dot(ab) / l2, 0.0, 1.0) } else { 0.0 };
    (a + ab * t - p).length()
}

/// how far a sphere of PROBE gets from `von` along `weg` before it touches something (0 ..= the length of weg)
fn frei(s: &Spiel, von: Vec3, weg: Vec3, filter: &Filter) -> f64 {
    let l = weg.length();
    if !(l > 1e-9) {
        return 0.0;
    }
    match s.sim.world().cast(&Shape::sphere(PROBE), &Iso::at(von), weg, filter) {
        Some((_, hit)) => (l * hit.fraction - 0.01).max(0.0),
        None => l,
    }
}

/// the length now towards the length wanted: pulled in at once, eased out after HALTEN ticks without a pull
fn feder(jetzt: f64, soll: f64, halten: &mut u32) -> f64 {
    if soll < jetzt {
        *halten = 0;
        return soll;
    }
    if *halten < HALTEN {
        *halten += 1;
        return jetzt;
    }
    (jetzt + (RAUS * DT).max((soll - jetzt) * 0.08)).min(soll)
}

impl Spiel {
    /// the pivot on foot for a yaw and a shoulder (the feet's smoothed height): over the head, right of it
    pub fn drehpunkt(&self, yaw: f64, seite: f64) -> Vec3 {
        let (_, rechts, _) = game::camera::basis(yaw, 0.0);
        let f = self.figur.position;
        // (the pivot rises over the head as the shoulder and the arm come in: so the eye stays off the figure)
        let enge = (1.0 - seite / SEITE).max(0.0) * (1.0 - (self.kamera_abstand / ARM_MIN).min(1.0)).max(0.0);
        Vec3::new(f.x, self.kamera_hoehe + self.kopf() + HOEHE + UEBER * enge, f.z) + rechts * seite
    }

    /// the filter of the spring arm's casts: on foot everything but the figure (it has no body), in the car not its chassis
    fn kamera_filter(&self) -> Filter {
        match self.modus {
            // (wave 5, part 2) at the tram's controls: over its own roof
            Modus::ZuFuss if self.am_fahrschalter() => Filter::mask(EBENE_WELT | EBENE_TUER),
            Modus::ZuFuss => Filter::mask(crate::panzer::IM_WEG),
            Modus::ImAuto => Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_LEUTE).excluding(self.wagen.koerper),
            Modus::ImPanzer => Filter::mask(EBENE_WELT | EBENE_TUER | crate::welt::EBENE_DECK),
        }
    }

    /// how long the arm may be where the figure stands
    fn zimmer_arm(&self) -> f64 {
        if self.modus != Modus::ZuFuss {
            return f64::INFINITY;
        }
        let decke = self.karte.as_ref().and_then(|k| k.land_boden.as_ref()).and_then(|b| b.decke(&self.sim, self.figur.position));
        if decke.is_some_and(|h| h < ZIMMER[0]) { ZIMMER[1] } else { f64::INFINITY }
    }

    /// the camera after the tick's moves: the pivot, the spring arm, the car's swing back, the figure near the eye.
    /// `umsehen`: the player turns the view now or holds the button for it
    pub(crate) fn kamera_folgen(&mut self, umsehen: bool) {
        let filter = self.kamera_filter();
        // ((military wave 2) with a weapon in the hands the camera is the eye: no pivot, no arm, the figure out of the picture; the arm
        // eases out of the head again when the weapon goes away)
        // ((the Pegasus) in its narrow cabin too: behind the figure there is only a wall)
        if self.ich_sicht() || self.in_einer_kabine() {
            self.kamera_hoehe = self.figur.position.y;
            self.kamera.target = self.auge();
            (self.kamera_abstand, self.kamera_halten, self.kamera_nah) = (0.0, 0, true);
            return;
        }
        match self.modus {
            Modus::ZuFuss if self.am_fahrschalter() => self.schicht_kamera(umsehen),
            Modus::ZuFuss => {
                let fy = self.figur.position.y;
                self.kamera_hoehe = if (fy - self.kamera_hoehe).abs() > 1.0 { fy } else { self.kamera_hoehe + (fy - self.kamera_hoehe) * HOEHE_FEDER };
                // the shoulder: from the head's middle to the right
                let (_, rechts, _) = game::camera::basis(self.kamera.yaw, 0.0);
                let f = self.figur.position;
                let kopf = Vec3::new(f.x, self.kamera_hoehe + self.kopf() + HOEHE, f.z);
                let seite = frei(self, kopf, rechts * SEITE, &filter);
                self.kamera_seite = feder(self.kamera_seite, seite, &mut self.kamera_halten_seite);
                self.kamera.target = self.drehpunkt(self.kamera.yaw, self.kamera_seite);
            }
            // (in the two seats inside the eye is the seat's: Spiel::ansicht_raum)
            Modus::ImPanzer => {
                self.kamera.target = self.panzer_drehpunkt();
                self.hinter_dem_wagen(umsehen);
            }
            Modus::ImAuto => {
                let l = self.auto_lage();
                self.kamera.target = l.pos + Vec3::new(0.0, AUTO_DREHPUNKT, 0.0);
                // behind the car unless the player turned the view in the last FREI_AUTO ticks or holds the button
                if umsehen {
                    self.wagen.frei = FREI_AUTO;
                } else if self.wagen.frei > 0 {
                    self.wagen.frei -= 1;
                } else {
                    let ziel = crate::spiel::gier_von_iso(&l);
                    let d = game::camera::wrap_angle(ziel - self.kamera.yaw);
                    let max = 2.0 * DT;
                    self.kamera.yaw = game::camera::wrap_angle(self.kamera.yaw + clamp(d, -max, max));
                }
            }
        }
        // the eye: from the pivot back along the view, as far as nothing is in the way
        let (forward, _, _) = game::camera::basis(self.kamera.yaw, self.kamera.pitch);
        // ((the region) in a building's low room it stays close to the shoulder)
        let arm = self.kamera.distance.min(self.zimmer_arm());
        let soll = frei(self, self.kamera.target, forward * -arm, &filter);
        self.kamera_abstand = feder(self.kamera_abstand, soll, &mut self.kamera_halten);
        // the figure near the eye: hidden (shown again NAH_ZURUECK farther)
        let mehr = if self.kamera_nah { NAH_ZURUECK } else { 0.0 };
        self.kamera_nah = self.modus == Modus::ZuFuss && {
            let eye = self.kamera.target - forward * self.kamera_abstand;
            let f = self.figur.position;
            // ((military wave 2) lying, the body is along the ground: from the boots to the head)
            let (kopf, a, b) = if self.haltung() == crate::haltung::Haltung::Liegen {
                let (s, c) = physics::math::sincos(self.gier);
                let vorn = Vec3::new(-s, 0.0, -c);
                let h = Vec3::new(f.x, f.y + crate::haltung::LEIB_HOCH, f.z);
                let k = h + vorn * crate::haltung::LEIB_VORN;
                (k, h - vorn * crate::haltung::LEIB_HINTEN, k)
            } else {
                (Vec3::new(f.x, f.y + self.kopf(), f.z), Vec3::new(f.x, f.y + 0.3, f.z), Vec3::new(f.x, f.y + self.haltung.rumpf(), f.z))
            };
            (eye - kopf).length() < NAH_KOPF + mehr || zur_strecke(eye, a, b) < NAH_KOERPER + mehr
        };
    }

    /// (gefahren.rs) behind a civil car as behind the town's: the faster it goes the sooner, not while it is backed up by a metre or two
    fn hinter_dem_wagen(&mut self, umsehen: bool) {
        let Some((l, v)) = self.panzer().filter(|p| p.zivil.is_some() && !p.arbeitet).map(|p| (p.lage(&self.sim), p.fahrt)) else { return };
        if umsehen {
            self.wagen.frei = FREI_AUTO;
        } else if self.wagen.frei > 0 {
            self.wagen.frei -= 1;
        } else if v.abs() > 1.0 {
            let r = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
            // (backing up it looks where it goes)
            let ziel = if v > -1.0 { physics::math::atan2(-r.x, -r.z) } else { physics::math::atan2(r.x, r.z) };
            let d = game::camera::wrap_angle(ziel - self.kamera.yaw);
            let max = clamp(0.35 * v.abs(), 0.5, 2.4) * DT;
            // (softly at the end: a car that steers a little does not shake the picture)
            self.kamera.yaw = game::camera::wrap_angle(self.kamera.yaw + clamp(d * 0.05, -max, max));
        }
    }

    /// the camera set from scratch (a new game, a script's place, getting out): the pivot at the full shoulder, the arm
    /// at its full length, the height of the feet; the next tick's casts pull them in where needed
    pub fn kamera_setzen(&mut self) {
        self.kamera_hoehe = self.figur.position.y;
        self.kamera_seite = SEITE;
        self.kamera_halten = HALTEN;
        self.kamera_halten_seite = HALTEN;
        match self.modus {
            Modus::ZuFuss => self.kamera.target = self.drehpunkt(self.kamera.yaw, SEITE),
            Modus::ImAuto => self.kamera.target = self.auto_lage().pos + Vec3::new(0.0, AUTO_DREHPUNKT, 0.0),
            Modus::ImPanzer => self.kamera.target = self.panzer_drehpunkt(),
        }
        self.kamera_abstand = self.kamera.distance;
        self.kamera_nah = false;
    }

    /// yaw and pitch that put a point of the market in the picture's middle (the view through the pivot; three rounds:
    /// the pivot moves with the yaw)
    pub fn blick_auf(&self, ziel: Vec3) -> (f64, f64) {
        let (mut gier, mut nick) = (self.kamera.yaw, self.kamera.pitch);
        for _ in 0..3 {
            let von = self.drehpunkt(gier, self.kamera_seite);
            let d = ziel - von;
            let h = sqrt(d.x * d.x + d.z * d.z);
            gier = physics::math::atan2(-d.x, -d.z);
            nick = physics::math::atan2(d.y, h);
        }
        (gier, nick)
    }
}
