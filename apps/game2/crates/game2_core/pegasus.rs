// pegasus -- (Munster) what only the reconnaissance plane Pegasus has: its command centre, the cabin one walks into, the autopilot
//
//   Zentrale    what its file says of the desks and their screens (content/fahrzeuge/pegasus_masse.jfs: PULTE, SCHIRME_*)
//   Kabine      its state: at which desk the player sits, where he looks there, the way the autopilot flies
//   Bahn        that way: a circle or a race track about a point of the map, its radius and its height; `kurs` says where to point now
//   KASTEN      the floor, the walls, the desks and the seats as boxes: they stand while the plane stands on the ground, so that one can
//               walk in over the stairs; the plane's own body is the ground's then (as the A400M's hold: fracht.rs)
//
// The seats: F1 the left pilot, F2 the desks (again: the next one, the last is the leader's), F3 from outside.  V: the autopilot on and off; it
// also takes over when the pilot leaves his seat in the air, and it flies on when the player changes into another vehicle: its crew stays aboard
// and goes on listening (aufklaerung.rs).  While it flies, W and S change the height and A and D the radius.
//
// The plane takes the side of whoever flies it: what it finds is his.
//
// The flying radar E-3A (awacs.rs) goes by the same rules; what differs between the two, their cabins and how high, wide and fast they circle, is a
// table each (Raum).

use alloc::string::String;
use alloc::vec::Vec;

use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Iso, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::bauart::Art;
use crate::daten::Daten;
use crate::gefecht::Gefecht;
use crate::panzer::{dreh, einheit, hin, Befehl, Panzer, Platz, VORN};
use crate::spiel::{Modus, Spiel, DT};
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_PANZER, EBENE_RUMPF, EBENE_TUER, EBENE_WELT};

const GRAD: f64 = core::f64::consts::PI / 180.0;

/// its place on the old apron (flugplatz::STAND says x and where it looks)
pub const STAND_Z: f64 = 365.0;

// ---- the command centre

/// a desk: where its operator's hip is in the aircraft, where he looks (radians), whether it is the leader's
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pult {
    pub ort: Vec3,
    pub gier: f64,
    pub leitung: bool,
}

/// a screen in its seat's frame (ahead +z): its middle, how it is turned (yaw, tilt; radians), its size (m)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schirm {
    pub ort: Vec3,
    pub gier: f64,
    pub neigung: f64,
    pub breite: f64,
    pub hoehe: f64,
}

/// the desks of the cabin, the eye over the hip, the screens of a desk and of the leader's table (the first of each: the map)
#[derive(Clone, Debug, PartialEq)]
pub struct Zentrale {
    pub pulte: Vec<Pult>,
    pub auge: Vec3,
    pub schirme: [Vec<Schirm>; 2],
}

impl Zentrale {
    /// out of a vehicle's dimensions (None: it has no desks)
    pub fn lesen(d: &Daten) -> Result<Option<Zentrale>, String> {
        let Some(liste) = d.get("PULTE").and_then(|v| v.liste()) else { return Ok(None) };
        let mut pulte = Vec::new();
        for p in liste {
            let [x, y, z, g] = p.get("sitz").and_then(|v| v.zahlen::<4>()).ok_or("PULTE: sitz [x, y, z, Grad] fehlt")?;
            pulte.push(Pult { ort: Vec3::new(x, y, z), gier: g * GRAD, leitung: p.get("art").and_then(|v| v.text()) == Some("leitung") });
        }
        let auge = d.get("PULT_AUGE").and_then(|v| v.zahlen::<3>()).map(|a| Vec3::new(a[0], a[1], a[2])).ok_or("PULT_AUGE: [x, y, z] erwartet")?;
        let schirme = |n: &str| -> Result<Vec<Schirm>, String> {
            let l = d.get(n).and_then(|v| v.liste()).ok_or_else(|| alloc::format!("{n} fehlt"))?;
            l.iter()
                .map(|s| {
                    let [x, y, z, g, k, b, h] = s.zahlen::<7>().ok_or_else(|| alloc::format!("{n}: je 7 Zahlen"))?;
                    Ok(Schirm { ort: Vec3::new(x, y, z), gier: g * GRAD, neigung: k * GRAD, breite: b, hoehe: h })
                })
                .collect()
        };
        if pulte.is_empty() {
            return Err(String::from("PULTE ist leer"));
        }
        Ok(Some(Zentrale { pulte, auge, schirme: [schirme("SCHIRME_PULT")?, schirme("SCHIRME_LEITUNG")?] }))
    }
}

impl Pult {
    /// its seat in the aircraft
    pub fn iso(&self) -> Iso {
        Iso::new(self.ort, Quat::from_axis_angle(Vec3::Y, self.gier))
    }
}

impl Schirm {
    /// its picture in its seat's frame: x to the viewer's left, y up, its face looks to -z
    pub fn iso(&self) -> Iso {
        Iso::new(self.ort, Quat::from_axis_angle(Vec3::Y, self.gier).mul(Quat::from_axis_angle(Vec3::X, self.neigung)))
    }
}

// ---- the autopilot's way

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Kreis,
    /// two straight legs and two half circles
    Rennbahn,
}

/// where the autopilot flies
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bahn {
    /// it flies (once the plane is in the air: before that it waits)
    pub an: bool,
    pub form: Form,
    /// the point of the map (x, z), the radius, half the length of a straight leg, their heading (0 north, clockwise), the height
    pub mitte: [f64; 2],
    pub radius: f64,
    pub schenkel: f64,
    pub achse: f64,
    pub hoehe: f64,
    /// round to the left (1) or to the right (-1)
    pub sinn: f64,
}

/// how fast the Pegasus circles (m/s)
pub const REISE: f64 = 95.0;
/// how fast the keys change the radius and the height (m/s)
const STELLT: [f64; 2] = [260.0, 160.0];
/// lower than this the autopilot takes nothing over (m above the ground)
pub const FREI: f64 = 60.0;

impl Bahn {
    /// the Pegasus' way before anybody chose one: round the training area
    pub const PEGASUS: Bahn = Bahn { an: false, form: Form::Kreis, mitte: [0.0; 2], radius: 1700.0, schenkel: 1300.0, achse: 0.5 * core::f64::consts::PI, hoehe: 900.0, sinn: 1.0 };
}

impl Default for Bahn {
    fn default() -> Bahn {
        Bahn::PEGASUS
    }
}

impl Bahn {
    /// its straight middle line's half length: none for a circle
    fn halb(&self) -> f64 {
        if self.form == Form::Rennbahn { self.schenkel } else { 0.0 }
    }

    fn achsen(&self) -> [f64; 2] {
        let (s, c) = sincos(self.achse);
        [s, -c]
    }

    /// how far outside its line a place is (m, inside negative), the way along it there, how sharply it bends (1/m)
    pub fn ort(&self, x: f64, z: f64) -> (f64, Vec3, f64) {
        let a = self.achsen();
        let (dx, dz) = (x - self.mitte[0], z - self.mitte[1]);
        let l = self.halb();
        let laengs = dx * a[0] + dz * a[1];
        let am = clamp(laengs, -l, l);
        let d = Vec3::new(dx - am * a[0], 0.0, dz - am * a[1]);
        let n = einheit(d, Vec3::new(-a[1], 0.0, a[0]));
        // (seen from above, x to the east and z to the south: left round is against the clock)
        let weiter = Vec3::new(n.z, 0.0, -n.x) * self.sinn;
        // (a race track's bends begin and end softly, a little ahead of the way: the wings need a moment)
        let hin = (weiter.x * a[0] + weiter.z * a[1]) * if laengs < 0.0 { -1.0 } else { 1.0 };
        let k = clamp((laengs.abs() + 90.0 * hin - l + 110.0) / 220.0, 0.0, 1.0);
        (d.length() - self.radius, weiter, if l == 0.0 { 1.0 } else { k * k * (3.0 - 2.0 * k) } / self.radius)
    }

    /// so many points of its line, for the map
    pub fn linie(&self, n: usize) -> Vec<[f64; 2]> {
        let (a, l) = (self.achsen(), self.halb());
        (0..n)
            .map(|k| {
                let (s, c) = sincos(core::f64::consts::TAU * k as f64 / n as f64);
                let am = if c >= 0.0 { l } else { -l };
                let (u, w) = (am + self.radius * c, self.radius * s);
                [self.mitte[0] + u * a[0] - w * a[1], self.mitte[1] + u * a[1] + w * a[0]]
            })
            .collect()
    }

    /// where to point now: onto the line and along it, up or down to its height
    pub fn kurs(&self, ort: Vec3, v: Vec3) -> Vec3 {
        let (e, weiter, krumm) = self.ort(ort.x, ort.z);
        let tempo = v.length().max(40.0);
        let aussen = Vec3::new(-weiter.z, 0.0, weiter.x) * self.sinn;
        // (far off straight at it, near it gently in)
        let quer = clamp(-e / (0.55 * self.radius), -1.0, 1.0) * 1.25;
        let (s, c) = sincos(quer);
        // (a turn's heading runs behind the mark: the mark goes ahead by so much)
        let vor = krumm * tempo / 2.1 * self.sinn;
        let flach = Quat::from_axis_angle(Vec3::Y, vor).rotate(weiter * c + aussen * s);
        let hoch = clamp((self.hoehe - ort.y) * 0.0016 - 0.02 * v.y, -0.10, 0.15);
        einheit(Vec3::new(flach.x, hoch, flach.z), VORN)
    }
}

/// what of its state only the Pegasus has (Jet::kabine)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kabine {
    /// the player's desk, his head there (to the left, up; radians), how far he leans to the screen (0 .. 1)
    pub pult: usize,
    pub kopf: [f64; 2],
    pub nah: f64,
    nah_will: f64,
    pub bahn: Bahn,
    /// somebody was in it since it was put up: its crew is aboard
    pub besetzt: bool,
    /// its stairs stand as a body
    stufen: bool,
}

/// at a desk one looks at the middle screen, a little down
const KOPF: [f64; 2] = [0.0, -0.215];
/// on the leader's chair one looks up to the picture on the wall
const KOPF_LEITUNG: [f64; 2] = [0.0, -0.09];

impl Default for Kabine {
    fn default() -> Kabine {
        Kabine { pult: 0, kopf: KOPF, nah: 0.0, nah_will: 0.0, bahn: Bahn::default(), besetzt: false, stufen: false }
    }
}

impl Kabine {
    /// a new one's: its autopilot's way is the one of its kind
    pub fn neu(a: Art) -> Kabine {
        Kabine { bahn: raum(a).map_or(Bahn::PEGASUS, |r| r.bahn), ..Kabine::default() }
    }

    fn ans_pult(&mut self, z: &Zentrale, n: usize) {
        self.pult = n % z.pulte.len();
        self.kopf = if z.pulte[self.pult].leitung { KOPF_LEITUNG } else { KOPF };
        (self.nah, self.nah_will) = (0.0, 0.0);
    }
}

impl Panzer {
    /// its command centre, with the state of its cabin (None: another vehicle)
    pub fn pegasus(&self) -> Option<(&Zentrale, &Kabine)> {
        self.bau.luft.as_ref()?.zentrale.as_ref().zip(self.jet()?.kabine.as_ref())
    }

    /// the numbers of its cabin and its autopilot
    pub fn raum(&self) -> &'static Raum {
        raum(self.bau.art).unwrap_or(&PEGASUS)
    }

    pub fn kabine_mut(&mut self) -> Option<&mut Kabine> {
        self.flug.as_mut()?.jet.as_mut()?.kabine.as_mut()
    }

    /// the player's desk (None: he sits elsewhere)
    pub fn am_pult(&self) -> Option<usize> {
        self.pegasus().filter(|_| self.platz == Platz::Richtschuetze).map(|p| p.1.pult)
    }

    /// it is in the air with the autopilot on: it needs nobody at its controls
    pub fn kreist(&self) -> bool {
        !self.zerstoert() && self.pegasus().is_some_and(|p| p.1.bahn.an) && self.jet().is_some_and(|j| !j.boden && !j.leer)
    }

    /// an E-3A stands on its place and nobody was in it yet: the others leave it alone, else it would be gone before somebody could start it
    pub(crate) fn steht_leer(&self) -> bool {
        self.bau.art == Art::E3A && self.pegasus().is_some_and(|p| !p.1.besetzt) && self.flug.as_ref().is_some_and(|f| !f.luft)
    }

    /// high enough for the autopilot
    pub(crate) fn hoch_genug(&self) -> bool {
        self.flug.as_ref().is_some_and(|f| f.luft && f.ueber > FREI)
    }

    /// before the seats and the flight: the keys that only this aircraft has -> what the player is told
    pub(crate) fn kabine_tick(&mut self, b: Option<&Befehl>, l: &Iso) -> Option<&'static str> {
        let bau = self.bau.clone();
        let z = bau.luft.as_ref()?.zentrale.as_ref()?;
        let (hoch, am_pult) = (self.hoch_genug(), self.platz == Platz::Richtschuetze);
        let ueber = self.flug.as_ref().map_or(0.0, |f| f.ueber);
        let ganz = !self.zerstoert();
        let r = self.raum();
        let k = self.kabine_mut()?;
        let mut sagt = None;
        let Some(b) = b.filter(|_| ganz) else {
            return None;
        };
        k.besetzt = true;
        // ---- the seats: the desks one after the other
        let geht = b.platz.filter(|p| *p != Platz::Richtschuetze && am_pult);
        if b.platz == Some(Platz::Richtschuetze) {
            let n = if am_pult { k.pult + 1 } else { k.pult };
            k.ans_pult(z, n);
        }
        // ---- the autopilot: by its key, or because the pilot leaves his seat in the air
        if b.kuppeln && am_pult {
            // (at a desk one asks the pilots for another way)
            k.bahn.form = if k.bahn.form == Form::Kreis { Form::Rennbahn } else { Form::Kreis };
            sagt = Some(if k.bahn.form == Form::Kreis { "Der Pilot fliegt jetzt einen Kreis." } else { "Der Pilot fliegt jetzt eine Rennbahn." });
        } else if b.kuppeln {
            k.bahn.an = !k.bahn.an;
            sagt = Some(match (k.bahn.an, hoch) {
                (true, true) => "Autopilot ein.",
                (true, false) => "Autopilot vorgewählt: Er übernimmt nach dem Abheben.",
                _ => "Autopilot aus: Sie fliegen selbst.",
            });
            if k.bahn.an && hoch {
                k.bahn.hoehe = clamp(l.pos.y, r.hoehe[0], r.hoehe[1]);
            }
        } else if hoch && !k.bahn.an && (b.platz == Some(Platz::Richtschuetze) || am_pult && geht.is_none()) {
            (k.bahn.an, sagt) = (true, Some("Der Copilot übernimmt: Autopilot ein."));
            k.bahn.hoehe = clamp(l.pos.y.max(l.pos.y - ueber + 500.0), r.hoehe[0], r.hoehe[1]);
        }
        if b.arbeit && !am_pult && k.bahn.an && hoch {
            (k.bahn.an, sagt) = (false, Some("Autopilot aus: Landehilfe ein."));
        }
        if am_pult {
            // ---- the head at the desk, the wheel leans him to the screen
            let fein = 1.0 - 0.45 * k.nah;
            k.kopf[0] = clamp(k.kopf[0] - b.blick[0] * fein, -150.0 * GRAD, 150.0 * GRAD);
            k.kopf[1] = clamp(k.kopf[1] - b.blick[1] * fein, -58.0 * GRAD, 45.0 * GRAD);
            if b.zoom != 0.0 {
                k.nah_will = clamp(k.nah_will + 0.5 * b.zoom.signum(), 0.0, 1.0);
            }
        } else if k.bahn.an && hoch {
            // ---- the way changed by the keys that would fly it
            k.bahn.hoehe = clamp(k.bahn.hoehe + STELLT[1] * clamp(b.vor, -1.0, 1.0) * DT, r.hoehe[0], r.hoehe[1]);
            k.bahn.radius = clamp(k.bahn.radius + STELLT[0] * clamp(b.seite, -1.0, 1.0) * DT, r.radius[0], r.radius[1]);
        }
        k.nah = hin(k.nah, k.nah_will, 3.0 * DT);
        // (on the ground nobody rolls while the pilot sits at a desk)
        if let Some(j) = self.flug.as_mut().and_then(|f| f.jet.as_mut()).filter(|j| am_pult && j.boden) {
            j.hebel = hin(j.hebel, 0.0, 0.8 * DT);
        }
        sagt
    }

    /// the player leaves it in the air: its crew flies on
    pub(crate) fn fliegt_weiter(&mut self, sim: &Simulation) {
        let (y, r) = (self.lage(sim).pos.y, self.raum());
        if let Some(k) = Some(self.hoch_genug()).filter(|h| *h).and_then(|_| self.kabine_mut()).filter(|k| !k.bahn.an) {
            (k.bahn.an, k.bahn.hoehe) = (true, clamp(y, r.hoehe[0], r.hoehe[1]));
        }
    }

    /// the operator's eye at the player's desk
    pub(crate) fn ansicht_pult(&self, l: &Iso) -> Option<game::View> {
        let (z, k) = self.pegasus().filter(|_| self.platz == Platz::Richtschuetze)?;
        let sitz = l.mul(&z.pulte.get(k.pult)?.iso());
        let q = sitz.rot.mul(dreh(k.kopf));
        // (he leans forward)
        let auge = z.auge + dreh([k.kopf[0], 0.0]).rotate(VORN) * (0.10 * k.nah);
        Some(game::View { eye: sitz.transform_point(auge), forward: q.rotate(VORN), up: q.rotate(Vec3::Y) })
    }

    /// it stands on its wheels and is whole: its cabin can be walked in
    pub(crate) fn kabine_steht(&self, sim: &Simulation) -> bool {
        !self.zerstoert() && self.jet().is_some_and(|j| j.boden && !j.leer) && sim.velocity(self.koerper).is_some_and(|v| v.0.length() < 0.6)
    }

    /// how far its door with the stairs is down (0 .. 1)
    pub fn treppe(&self) -> f64 {
        self.bau.gelenke.iter().zip(&self.gelenke).filter(|(g, _)| g.nutzen == crate::bauart::Nutzen::Auf).map(|(g, w)| *w / g.bis).fold(1.0, f64::min)
    }

    /// floor, walls, desks, stairs as bodies while it stands; the plane's own body carries it then and is in nobody's way
    pub(crate) fn kabine_boden(&mut self, sim: &mut Simulation) {
        if !self.kabine_steht(sim) {
            if !self.deck.is_empty() {
                sim.set_layers(self.koerper, EBENE_PANZER, crate::fracht::maske(&self.bau));
            }
            for id in self.deck.drain(..) {
                sim.remove(id);
            }
            return;
        }
        let l = self.lage(sim);
        let unten = self.treppe() > 0.98;
        let neu = self.deck.is_empty();
        let r = self.raum();
        let kasten = r.kasten;
        if neu {
            let stufen = (0..r.treppe.teile()).map(|k| r.treppe.teil(r, k).1);
            for halb in kasten.iter().map(|[a, b]| Vec3::new(0.5 * (b[0] - a[0]), 0.5 * (b[1] - a[1]), 0.5 * (b[2] - a[2]))).chain(stufen) {
                if let Ok(id) = sim.add(RigidBody::kinematic(Shape::cuboid(halb), l).with_layers(EBENE_DECK, EBENE_PANZER)) {
                    self.deck.push(id);
                }
            }
        }
        sim.set_layers(self.koerper, EBENE_RUMPF, EBENE_WELT | EBENE_TUER | EBENE_AUTO);
        // (it stands: they are put where it is when it has moved)
        if !neu && sim.iso(self.deck[0]).is_some_and(|i| (i.pos - l.transform_point(mitte(&kasten[0]))).length() < 1.0e-4) && self.pegasus().is_some_and(|p| p.1.stufen == unten) {
            return;
        }
        if let Some(k) = self.kabine_mut() {
            k.stufen = unten;
        }
        for (id, k) in self.deck.iter().zip(kasten) {
            sim.set_iso(*id, l.mul(&Iso::new(mitte(k), Quat::IDENTITY)));
        }
        // (after the last box, the shut door, the stairs)
        let n = kasten.len();
        if let Some(&tuer) = self.deck.get(n - 1) {
            sim.set_layers(tuer, if unten { 0 } else { EBENE_DECK }, if unten { 0 } else { EBENE_PANZER });
        }
        for (k, &teil) in self.deck.iter().skip(n).enumerate() {
            sim.set_layers(teil, if unten { EBENE_DECK } else { 0 }, if unten { EBENE_PANZER } else { 0 });
            sim.set_iso(teil, l.mul(&r.treppe.teil(r, k).0));
        }
    }

    /// a place in its cabin in the aircraft's frame (None: outside)
    pub fn in_der_kabine(&self, sim: &Simulation, ort: Vec3) -> Option<Vec3> {
        self.pegasus()?;
        if self.deck.is_empty() {
            return None;
        }
        let a = self.lage(sim).inverse_transform_point(ort);
        self.raum().drinnen(a).then_some(a)
    }

    /// the seat nearest to a place in the cabin: 0 the pilot's, 1 .. the desks
    pub fn naechster_sitz(&self, a: Vec3) -> usize {
        let Some((z, _)) = self.pegasus() else { return 0 };
        if a.z > self.raum().cockpit {
            return 0;
        }
        let d = |p: &Pult| (p.ort.x - a.x) * (p.ort.x - a.x) + (p.ort.z - a.z) * (p.ort.z - a.z);
        1 + (0..z.pulte.len()).min_by(|&i, &k| d(&z.pulte[i]).total_cmp(&d(&z.pulte[k]))).unwrap_or(0)
    }

    /// where one stands who gets up from a seat: in the aisle beside it (the aircraft's frame)
    fn neben_sitz(&self) -> Vec3 {
        let r = self.raum();
        let y = r.boden + 0.03;
        match self.am_pult().and_then(|k| self.pegasus()?.0.pulte.get(k).copied()) {
            Some(p) if p.leitung => Vec3::new(r.gang[0], y, p.ort.z),
            Some(p) => Vec3::new(if p.ort.x < 0.0 { r.gang[1] } else { r.gang[2] }, y, p.ort.z),
            None => Vec3::new(r.vorn[0], y, r.vorn[1]),
        }
    }
}

/// a cabin one walks into and what its pilots fly by themselves: one kind's numbers, in the aircraft's frame (x to the left, z ahead)
#[derive(Debug)]
pub struct Raum {
    /// its floor; the door: its sill (x) and its middle (z), the stairs before it
    pub boden: f64,
    pub tuer: [f64; 2],
    pub treppe: Treppe,
    /// what one walks on and against: [low corner, high corner].  The last one is the shut door
    pub kasten: &'static [[[f64; 3]; 2]],
    /// who is in it; who reaches the door's lever, inside and from the ground: [low corner, high corner] of his feet
    pub innen: [[f64; 3]; 2],
    pub am_hebel: [[f64; 3]; 2],
    /// ahead of this the pilot's seat is the nearest
    pub cockpit: f64,
    /// where one stands who gets up: x beside the leader's place, beside a desk on the right, on the left; x and z behind the pilots
    pub gang: [f64; 3],
    pub vorn: [f64; 2],
    /// the autopilot: how fast it circles (m/s), the limits of the radius and the height (m), its way before anybody chose one
    pub reise: f64,
    pub radius: [f64; 2],
    pub hoehe: [f64; 2],
    pub bahn: Bahn,
}

/// the stairs as bodies
#[derive(Debug)]
pub enum Treppe {
    /// not steeper than one walks up: a slope from the sill down, its length, its angle, half its width
    Schraege { lang: f64, winkel: f64, halb: f64 },
    /// steeper: its steps, one below the other: the first one's middle (x) and top (y), how far the next one is out and down, how many, half a
    /// step's depth and width
    Stufen { oben: [f64; 2], weiter: [f64; 2], zahl: usize, halb: [f64; 2] },
}

impl Treppe {
    /// how many bodies
    fn teile(&self) -> usize {
        match self {
            Treppe::Schraege { .. } => 1,
            Treppe::Stufen { zahl, .. } => *zahl,
        }
    }

    /// body k: where it is in the aircraft, half its size
    fn teil(&self, r: &Raum, k: usize) -> (Iso, Vec3) {
        match *self {
            Treppe::Schraege { lang, winkel, halb } => {
                let (s, c) = sincos(winkel);
                let m = Vec3::new(r.tuer[0] + 0.5 * lang * c - 0.05 * s, r.boden - 0.5 * lang * s - 0.05 * c, r.tuer[1]);
                (Iso::new(m, Quat::from_axis_angle(Vec3::Z, -winkel)), Vec3::new(0.5 * lang, 0.05, halb))
            }
            Treppe::Stufen { oben, weiter, halb, .. } => {
                let dick = 0.5 * weiter[1];
                (Iso::at(Vec3::new(oben[0] + weiter[0] * k as f64, oben[1] - weiter[1] * k as f64 - dick, r.tuer[1])), Vec3::new(halb[0], dick, halb[1]))
            }
        }
    }
}

fn im_kasten(a: Vec3, k: &[[f64; 3]; 2]) -> bool {
    a.x > k[0][0] && a.x < k[1][0] && a.y > k[0][1] && a.y < k[1][1] && a.z > k[0][2] && a.z < k[1][2]
}

impl Raum {
    /// feet at this place are in the cabin
    pub fn drinnen(&self, a: Vec3) -> bool {
        im_kasten(a, &self.innen)
    }
}

/// a kind's cabin (None: it has none)
pub fn raum(a: Art) -> Option<&'static Raum> {
    match a {
        Art::Pegasus => Some(&PEGASUS),
        Art::E3A => Some(&crate::awacs::RAUM),
        _ => None,
    }
}

/// the Pegasus
pub static PEGASUS: Raum = Raum {
    boden: 1.8,
    tuer: [1.116, 10.1],
    treppe: Treppe::Schraege { lang: 2.86, winkel: 0.6737, halb: 0.37 },
    kasten: &KASTEN,
    innen: [[-1.3, 1.6, -3.8], [1.3, 2.6, 13.1]],
    am_hebel: [[-0.7, -0.6, 7.9], [5.2, 2.6, 12.3]],
    cockpit: 10.76,
    gang: [-0.32, 0.37, -0.37],
    vorn: [0.0, 11.2],
    reise: REISE,
    radius: [1100.0, 3200.0],
    hoehe: [350.0, 3000.0],
    bahn: Bahn::PEGASUS,
};

fn mitte(k: &[[f64; 3]; 2]) -> Vec3 {
    Vec3::new(0.5 * (k[0][0] + k[1][0]), 0.5 * (k[0][1] + k[1][1]), 0.5 * (k[0][2] + k[1][2]))
}

/// what one walks on and against in the Pegasus (Raum::kasten)
static KASTEN: [[[f64; 3]; 2]; 41] = [
    // ---- the hull: floor, belly, sides (left with the door), ceiling, nose, tail
    [[-1.20, 1.50, -3.67], [1.20, 1.80, 13.05]],
    [[-0.95, 1.21, -5.90], [0.95, 1.50, 13.05]],
    [[-1.36, 1.50, -3.67], [-1.15, 3.74, 13.05]],
    [[1.15, 1.50, -3.67], [1.36, 3.74, 9.65]],
    [[1.15, 1.50, 10.55], [1.36, 3.74, 13.05]],
    [[-1.20, 3.72, -3.67], [1.20, 3.90, 13.05]],
    [[-1.10, 1.21, 13.05], [1.10, 3.40, 13.90]],
    [[-1.30, 1.21, -5.90], [1.30, 3.90, -3.67]],
    // ---- the walls with their passages
    [[0.33, 1.80, 10.69], [1.15, 3.72, 10.76]],
    [[-1.15, 1.80, 10.69], [-0.33, 3.72, 10.76]],
    [[0.37, 1.80, 9.42], [1.15, 3.72, 9.48]],
    [[-1.15, 1.80, 9.42], [-0.37, 3.72, 9.48]],
    [[0.37, 1.80, -0.99], [1.15, 3.72, -0.93]],
    [[-1.15, 1.80, -0.99], [-0.37, 3.72, -0.93]],
    // ---- the galley, the racks
    [[-1.15, 1.80, 9.56], [-0.64, 3.40, 10.64]],
    [[0.47, 1.80, 8.20], [1.15, 3.60, 9.42]],
    [[-1.15, 1.80, 8.20], [-0.47, 3.60, 9.42]],
    [[0.80, 1.80, 5.06], [1.15, 3.50, 8.18]],
    [[-1.15, 1.80, 1.96], [-0.80, 3.50, 4.94]],
    // ---- the desks, their chairs
    [[-1.15, 1.80, 5.22], [-0.63, 3.30, 7.98]],
    [[0.63, 1.80, 2.12], [1.15, 3.30, 4.88]],
    [[-0.62, 1.80, 7.05], [-0.09, 2.75, 7.55]],
    [[-0.62, 1.80, 5.65], [-0.09, 2.75, 6.15]],
    [[0.09, 1.80, 3.95], [0.62, 2.75, 4.45]],
    [[0.09, 1.80, 2.55], [0.62, 2.75, 3.05]],
    // ---- the leader's wall, table and chair, the low cupboards
    [[0.08, 1.80, 1.30], [1.15, 3.56, 1.36]],
    [[0.13, 1.80, 0.04], [1.15, 2.55, 0.65]],
    [[0.32, 1.80, -0.50], [0.84, 2.75, -0.02]],
    [[-1.15, 1.80, -0.79], [-0.68, 2.51, 1.65]],
    // ---- the corner to rest
    [[-1.15, 1.80, -3.64], [-0.44, 2.21, -1.02]],
    [[0.33, 1.80, -2.48], [1.15, 2.51, -1.96]],
    [[0.40, 1.80, -3.28], [0.92, 2.80, -2.78]],
    [[0.40, 1.80, -1.68], [0.92, 2.80, -1.18]],
    // ---- the cockpit: seats, console, panel, side shelves, a case
    [[0.24, 1.80, 11.62], [0.76, 2.90, 12.22]],
    [[-0.76, 1.80, 11.62], [-0.24, 2.90, 12.22]],
    [[-0.205, 1.80, 11.70], [0.205, 2.40, 13.05]],
    [[-1.10, 1.80, 12.70], [1.10, 2.90, 13.05]],
    [[0.80, 1.80, 11.70], [1.10, 2.30, 12.70]],
    [[-1.10, 1.80, 11.70], [-0.80, 2.30, 12.70]],
    [[-0.88, 1.80, 10.85], [-0.56, 2.20, 11.22]],
    [[1.15, 1.50, 9.65], [1.36, 3.74, 10.55]],
];

impl Gefecht {
    /// the Pegasus (or the E-3A) whose door somebody on foot can reach: beside its stairs, on them or inside at the door
    pub fn an_der_tuer(&self, sim: &Simulation, ort: Vec3) -> Option<usize> {
        self.panzer.iter().position(|p| {
            if p.pegasus().is_none() || !p.kabine_steht(sim) {
                return false;
            }
            im_kasten(p.lage(sim).inverse_transform_point(ort), &p.raum().am_hebel)
        })
    }

    /// the howitzer's map is open: a digit lays the gun on that find on the ground -> whether it was for this
    pub(crate) fn auf_fund_richten(&mut self, n: u8, boden: Option<&crate::munster::Gelaende>) -> bool {
        let Some([x, z]) = self.aufklaerung.am_boden().nth(n as usize).map(|f| f.ort) else { return false };
        let Some(q) = self.panzer.get_mut(self.mein).and_then(|p| p.feuerleit.as_mut()) else { return false };
        *q = Vec3::new(x, boden.map_or(q.y, |g| g.hoehe(x, z)), z);
        true
    }

    /// the first Pegasus that is in the air or that the player sits in
    pub fn pegasus(&self) -> Option<&Panzer> {
        self.panzer.iter().find(|p| p.pegasus().is_some_and(|k| k.1.besetzt) && !p.zerstoert())
    }
}

impl Spiel {
    /// "use" on the aircraft from inside its cabin: the nearest seat (None: from outside, the seat as ever)
    pub(crate) fn sitz_in_der_kabine(&self, n: usize) -> Option<usize> {
        let p = self.gefecht.as_ref()?.panzer.get(n)?;
        p.in_der_kabine(&self.sim, self.figur.position).map(|a| p.naechster_sitz(a))
    }

    /// the player sits down on a seat of it: 0 the pilot's, 1 .. the desks
    pub(crate) fn hinsetzen(&mut self, sitz: usize) {
        let Some(p) = self.gefecht.as_mut().and_then(|g| g.panzer.get_mut(g.mein)) else { return };
        let bau = p.bau.clone();
        let Some(z) = bau.luft.as_ref().and_then(|f| f.zentrale.as_ref()) else { return };
        p.platz = if sitz == 0 { Platz::Fahrer } else { Platz::Richtschuetze };
        if let Some(k) = p.kabine_mut().filter(|_| sitz > 0) {
            k.ans_pult(z, sitz - 1);
        }
    }

    /// up from a seat inside while the plane stands: into the aisle beside it, the look the seat's -> it was done
    pub(crate) fn aufstehen(&mut self) -> bool {
        let Some(p) = self.panzer().filter(|p| p.platz != Platz::Kommandant && p.pegasus().is_some() && !p.deck.is_empty()) else { return false };
        let l = p.lage(&self.sim);
        let blick = p.ansicht(&self.sim).map_or(l.rot.rotate(VORN), |v| v.forward);
        self.figur = physics::CharacterState::new(l.transform_point(p.neben_sitz()));
        self.gier = atan2(-blick.x, -blick.z);
        true
    }

    /// on foot in the cabin: the camera is the eye there
    pub fn in_einer_kabine(&self) -> bool {
        self.modus == Modus::ZuFuss && self.gefecht.as_ref().is_some_and(|g| g.panzer.iter().any(|p| p.in_der_kabine(&self.sim, self.figur.position).is_some()))
    }

    /// what "use" on it says, by where the player stands
    pub(crate) fn kabine_hinweis(&mut self) {
        let Some(g) = self.gefecht.as_ref().filter(|_| self.modus == Modus::ZuFuss) else { return };
        for p in g.panzer.iter().filter(|p| p.pegasus().is_some()) {
            let text = match p.in_der_kabine(&self.sim, self.figur.position).map(|a| p.naechster_sitz(a)) {
                None => p.bau.art.hinweis(),
                Some(0) => "Ins Cockpit setzen",
                Some(k) if p.pegasus().is_some_and(|z| z.0.pulte[k - 1].leitung) => "An den Platz der Leitung setzen",
                Some(_) => "An das Pult setzen",
            };
            if let Some(mut u) = self.dinge.get_mut::<game::interact::Usable>(p.ding) {
                if u.prompt != text {
                    u.prompt = String::from(text);
                }
            }
        }
    }
}

/// how far a direction is from another in the plane (radians, to the left positive)
pub fn seitlich(a: Vec3, b: Vec3) -> f64 {
    atan2(a.z * b.x - a.x * b.z, a.x * b.x + a.z * b.z)
}

/// how far two places are from each other on the ground
pub fn flach(a: Vec3, b: Vec3) -> f64 {
    let (x, z) = (a.x - b.x, a.z - b.z);
    sqrt(x * x + z * z)
}

impl Spiel {
    /// the autopilot of the player's Pegasus flies about this point of the map from now on (its height and its radius stay)
    pub fn bahn_legen(&mut self, mitte: [f64; 2], form: Form) {
        // (over a region: anywhere in it)
        let grenze = match self.karte.as_ref().and_then(|k| k.gelaende.land) {
            Some(_) => [[landstrich::X0 as f64 + 6000.0, landstrich::X1 as f64 - 6000.0], [landstrich::Z0 as f64 + 6000.0, landstrich::Z1 as f64 - 6000.0]],
            None => [[-crate::munster::HALB, crate::munster::HALB]; 2],
        };
        let p = self.gefecht.as_mut().and_then(|g| g.panzer.get_mut(g.mein)).filter(|p| !p.zerstoert());
        let hoch = p.as_ref().is_some_and(|p| p.hoch_genug());
        let Some(k) = p.and_then(|p| p.kabine_mut()).filter(|_| self.modus == Modus::ImPanzer) else { return };
        (k.bahn.mitte, k.bahn.form) = ([clamp(mitte[0], grenze[0][0], grenze[0][1]), clamp(mitte[1], grenze[1][0], grenze[1][1])], form);
        let an = k.bahn.an;
        k.bahn.an = true;
        if let Some(g) = self.gefecht.as_mut() {
            g.ansage = Some(match (hoch, an) {
                (true, _) => "Der Autopilot fliegt dorthin.",
                (false, false) => "Autopilot vorgewählt: Er übernimmt nach dem Abheben.",
                (false, true) => "Die neue Bahn gilt nach dem Abheben.",
            });
        }
    }
}
