// awacs -- (Munster) the flying radar E-3A: its cabin (it goes by the Pegasus' rules, pegasus.rs), how well it listens, and what only it has: the
// radar in the dome on its back, which sees what flies
//
//   RAUM       the numbers of its cabin and of its autopilot; the stairs are too steep for a slope: they are steps
//   Gehoer     how well each of the two planes hears the vehicles on the ground (aufklaerung.rs): the E-3A the radars from farther than the
//              Pegasus, the radio from less far and less exactly
//   abtasten   the beam goes round with the dome, once in ten seconds.  What it meets in the air on the other side gives a track (Spur): a place,
//              a height, and from the second time on a course and a speed, so that it moves on until the beam comes round again.  A silent
//              aircraft is seen as well; one that hangs low, slow, behind woods and hills often is not
//   uebung     without a fight the other side's helicopters that stand out on the area fly a low round, only while an E-3A looks
//
// A track is a Fund like the others: it is on the same map, in the same list, it is named at the desks by its sound picture, and the crews of its
// own side know of it.  Without an E-3A in the air nothing here runs and nothing changes.  Its own streams of Pcg32, physics::math: the same on
// every system.

use base::rng::Pcg32;
use physics::math::{atan2, clamp, sqrt};
use physics::{Iso, Simulation, Vec3};

use crate::aufklaerung::{freie_bahn, Aufklaerung, Band, KLASSE_AB};
use crate::bauart::Art;
use crate::munster::Gelaende;
use crate::panzer::{im_rumpf, Auftrag, Panzer};
use crate::pegasus::{Bahn, Form, Raum, Treppe};
use crate::spiel::DT;

/// its place at the northern end of the flight line (flugplatz::LINIE_X)
pub const STAND_Z: f64 = -324.0;

const TAU: f64 = core::f64::consts::TAU;

// ---- how well they hear

/// how well a plane hears who sends
#[derive(Debug, PartialEq)]
pub struct Gehoer {
    /// how far a loud sender is heard from high up (m), how much larger a direction's error is: radio, radar
    pub reichweite: [f64; 2],
    pub fehler: [f64; 2],
    /// how many operators work through the recordings
    pub bediener: usize,
    /// its own stream of chance, its own moment in the second
    pub strom: u64,
    pub versatz: u64,
    /// it has a radar of its own
    pub radar: bool,
}

pub static PEGASUS: Gehoer = Gehoer { reichweite: crate::aufklaerung::REICHWEITE, fehler: [1.0; 2], bediener: 4, strom: 0x7065_696C, versatz: 0, radar: false };
pub static E3A: Gehoer = Gehoer { reichweite: [4200.0, 9500.0], fehler: [1.6, 0.9], bediener: 6, strom: 0x6577_6163, versatz: 30, radar: true };

pub fn gehoer(a: Art) -> &'static Gehoer {
    if a == Art::E3A { &E3A } else { &PEGASUS }
}

// ---- its radar

/// so far it sees an aircraft (m); once round in so many seconds
pub const REICHWEITE: f64 = 14_000.0;
pub const UMLAUF: f64 = 10.0;
/// a track that the beam did not find again is given up after so long (s)
pub const VERLOREN: f64 = 45.0;

/// what the radar knows of an aircraft beside its place (Fund::ort)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spur {
    /// its height above the sea (m) as measured, its speed over the ground (east, south; m/s)
    pub hoehe: f64,
    pub v: [f64; 2],
    /// seconds since the beam met it, how often it did
    pub seit: f64,
    pub treffer: u32,
}

impl Spur {
    /// where it goes (0 north, clockwise; radians), how fast (m/s)
    pub fn kurs(&self) -> (f64, f64) {
        (atan2(self.v[0], -self.v[1]), sqrt(self.v[0] * self.v[0] + self.v[1] * self.v[1]))
    }

    /// a tick without the beam -> how far it moved
    pub(crate) fn weiter(&mut self) -> [f64; 2] {
        self.seit += DT;
        // (not found again: nobody knows where it went)
        if self.seit > 1.6 * UMLAUF {
            self.v = self.v.map(|v| v * (1.0 - 0.25 * DT));
        }
        self.v.map(|v| v * DT)
    }
}

/// an angle within the first turn (0 .. TAU; it is at most two turns off)
pub fn rund(w: f64) -> f64 {
    let mut w = w;
    while w < 0.0 {
        w += TAU;
    }
    while w >= TAU {
        w -= TAU;
    }
    w
}

/// how likely the beam finds an aircraft (0 .. 1): how far, how low and slow, what is in the way
fn sieht(weit: f64, reicht: f64, frei: f64, ueber: f64, tempo: f64) -> f64 {
    clamp(2.2 * (1.0 - weit / reicht), 0.0, 1.0) * frei * frei * (0.40 + 0.60 * clamp(tempo / 12.0, 0.0, 1.0)) * clamp(ueber / 14.0, 0.25, 1.0)
}

/// a tick of the beam: the aircraft of the other side it passes -> whether a new track is on the map
pub(crate) fn abtasten(a: &mut Aufklaerung, panzer: &[Panzer], sim: &Simulation, g: Option<&Gelaende>, ohr: Vec3, seite: u8, uhr: u64) -> bool {
    let schritt = TAU * DT / UMLAUF;
    let vorher = a.strahl;
    a.strahl = rund(vorher + schritt);
    let mut neu = false;
    for (i, p) in panzer.iter().enumerate() {
        let Some(f) = p.flug.as_ref().filter(|f| f.luft && f.ueber > 3.0 && p.seite != seite && !p.zerstoert() && p.fracht.is_none()) else { continue };
        let q = p.lage(sim).pos;
        let d = [q.x - ohr.x, q.z - ohr.z];
        let w = atan2(d[0], -d[1]);
        if rund(w - vorher) >= schritt {
            continue;
        }
        let weit = (q - ohr).length();
        let (besser, fein) = match a.suche.passt(Band::Luft, q.x, q.z) {
            Some(true) => (1.15, 0.75),
            Some(false) => (0.85, 1.25),
            None => (1.0, 1.0),
        };
        let v = sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
        let tempo = sqrt(v.x * v.x + v.z * v.z);
        let mut z = Pcg32::derive(0x6B75_7070 + i as u64, uhr);
        if z.f64() > sieht(weit, REICHWEITE * besser, freie_bahn(g, q, ohr), f.ueber, tempo) {
            continue;
        }
        let mut streut = || 2.0 * (z.f64() + z.f64() + z.f64() - 1.5);
        let s = (24.0 + 8.0 * weit / 1000.0) * fein;
        let mess = [q.x + s * streut(), q.z + s * streut()];
        let hoehe = q.y + (12.0 + 5.0 * weit / 1000.0) * streut();
        let k = a.fund_von(i, p.bau.art, Band::Luft, mess, [s * s, 0.0, s * s]);
        let x = &mut a.funde[k];
        match x.spur.as_mut() {
            None => {
                (x.ort, x.streu) = (mess, [s * s, 0.0, s * s]);
                x.spur = Some(Spur { hoehe, v: [0.0; 2], seit: 0.0, treffer: 1 });
            }
            // (onto what was measured, most of the way; the difference says how fast it goes)
            Some(t) => {
                let e = [mess[0] - x.ort[0], mess[1] - x.ort[1]];
                let schnell = if t.treffer == 1 { 1.0 } else { 0.8 };
                for c in 0..2 {
                    x.ort[c] += 0.7 * e[c];
                    t.v[c] = clamp(t.v[c] + schnell * e[c] / t.seit.max(3.0), -400.0, 400.0);
                }
                t.hoehe += 0.6 * (hoehe - t.hoehe);
                (t.seit, t.treffer) = (0.0, t.treffer + 1);
                x.streu = [0.7 * s * s, 0.0, 0.7 * s * s];
                // (rotor or wing: that much the echo says by itself)
                x.wissen = x.wissen.max(KLASSE_AB);
                if !x.gemeldet {
                    (x.gemeldet, neu) = (true, true);
                }
            }
        }
        x.gesehen(tempo);
    }
    neu
}

// ---- the practice

/// a helicopter's low round about its place out on the area, at the pace of somebody who looks at the ground
pub(crate) fn uebung(p: &Panzer, l: &Iso, mitte: Vec3) -> Auftrag {
    let mut a = Auftrag::default();
    let Some(f) = p.flug.as_ref() else { return a };
    let (dx, dz) = (l.pos.x - mitte.x, l.pos.z - mitte.z);
    let d = sqrt(dx * dx + dz * dz);
    // (onto the circle of 480 m and along it)
    let n = if d > 1.0 { [dx / d, dz / d] } else { [0.0, 1.0] };
    let e = clamp((d - 480.0) / 200.0, -1.0, 1.0);
    let hin = Vec3::new(-n[1] - e * n[0], 0.0, n[0] - e * n[1]);
    a.hoch = if f.ueber < 38.0 { 1 } else if f.ueber > 58.0 { -1 } else { 0 };
    if f.ueber > 15.0 {
        let kurs = im_rumpf(l, hin)[0];
        a.seite = -clamp(1.6 * kurs, -1.0, 1.0);
        a.vor = (30.0 / p.bau.w.vor.max(1.0)).min(1.0) * clamp(1.3 - 1.2 * kurs.abs(), 0.0, 1.0);
    }
    a
}

// ---- its cabin

/// its cabin: from the door at the front on the left past the radio operator to three rows of three desks, the aisle on the left; behind the leader's
/// table through between the racks to the galley, the seats and the bunks.  Its autopilot flies long legs beside and round the area, high
pub static RAUM: Raum = Raum {
    boden: 3.2,
    tuer: [1.84, 15.35],
    // (content/fahrzeuge/e3a_tuer.jfs: the sledge's step at 3.0, below it fourteen, each 20 cm lower and 18.65 cm farther out)
    treppe: Treppe::Stufen { oben: [1.748, 3.0], weiter: [0.1865, 0.2], zahl: 15, halb: [0.096, 0.345] },
    kasten: &KASTEN,
    innen: [[-1.65, 3.05, -8.6], [1.62, 4.0, 19.3]],
    am_hebel: [[-0.7, -0.6, 13.2], [6.4, 4.0, 17.5]],
    cockpit: 16.33,
    gang: [0.45, 1.22, 1.22],
    vorn: [0.18, 17.70],
    reise: 115.0,
    radius: [1800.0, 4500.0],
    hoehe: [600.0, 5000.0],
    bahn: Bahn { an: false, form: Form::Rennbahn, mitte: [0.0, 500.0], radius: 2300.0, schenkel: 2200.0, achse: 0.25 * TAU, hoehe: 1700.0, sinn: 1.0 },
};

static KASTEN: [[[f64; 3]; 2]; 50] = [
    // ---- the hull: floor, sill, belly, sides (left with the door), ceiling, nose, tail
    [[-1.62, 2.90, -8.62], [1.62, 3.20, 20.00]],
    // (the sill is a step of its own: right behind the stairs' last one the floor would be 40 cm up at once, more than anybody steps)
    [[1.50, 2.90, 14.92], [1.655, 3.20, 15.78]],
    [[1.655, 2.90, 14.92], [1.80, 3.10, 15.78]],
    [[-1.50, 1.70, -8.62], [1.50, 2.90, 20.00]],
    [[-1.90, 2.90, -8.62], [-1.57, 5.60, 20.00]],
    [[1.57, 2.90, -8.62], [1.90, 5.60, 14.92]],
    [[1.57, 2.90, 15.78], [1.90, 5.60, 20.00]],
    [[-1.70, 5.42, -8.62], [1.70, 5.70, 20.00]],
    [[-1.70, 1.80, 20.00], [1.70, 5.00, 21.60]],
    [[-1.60, 2.20, -14.00], [1.60, 5.70, -8.62]],
    // ---- the walls: behind the cockpit with its door, behind the entrance, behind the racks
    [[0.34, 3.20, 16.27], [1.57, 5.42, 16.33]],
    [[-1.57, 3.20, 16.27], [-0.34, 5.42, 16.33]],
    [[-1.57, 3.20, 14.44], [0.78, 5.42, 14.48]],
    [[0.38, 3.20, -1.32], [1.57, 5.42, -1.28]],
    [[-1.57, 3.20, -1.32], [-0.38, 5.42, -1.28]],
    // ---- the entrance's cupboard and chest
    [[-1.57, 3.20, 14.49], [-0.98, 5.10, 15.00]],
    [[-1.57, 3.20, 15.06], [-1.02, 3.70, 16.20]],
    // ---- the cabinet in the middle, the radio operator's table and chair
    [[0.10, 3.20, 12.42], [0.70, 5.10, 14.44]],
    [[-1.57, 3.20, 12.42], [-0.80, 3.95, 14.42]],
    [[-1.57, 4.24, 12.42], [-1.06, 5.10, 14.42]],
    [[-0.72, 3.20, 13.30], [-0.20, 4.20, 13.82]],
    // ---- three rows of desks and their chairs
    [[-1.57, 3.20, 10.94], [0.92, 4.78, 11.65]],
    [[-1.57, 3.20, 8.99], [0.92, 4.78, 9.70]],
    [[-1.57, 3.20, 7.04], [0.92, 4.78, 7.75]],
    [[-1.57, 3.20, 10.36], [0.77, 4.30, 10.84]],
    [[-1.57, 3.20, 8.41], [0.77, 4.30, 8.89]],
    [[-1.57, 3.20, 6.46], [0.77, 4.30, 6.94]],
    // ---- the leader's wall, table and the two chairs
    [[-1.57, 3.20, 5.61], [0.76, 5.42, 5.66]],
    [[-1.57, 3.20, 4.22], [0.39, 3.95, 4.82]],
    [[-1.57, 3.20, 3.58], [0.01, 4.30, 4.08]],
    // ---- the racks, the galley
    [[0.43, 3.20, -1.28], [1.57, 5.10, 2.60]],
    [[-1.57, 3.20, -1.28], [-0.43, 5.10, 2.60]],
    [[0.775, 3.20, -3.06], [1.57, 5.10, -1.42]],
    // ---- where they rest: two tables, four chairs, the bunks
    [[-1.57, 3.20, -2.92], [-0.56, 3.91, -2.38]],
    [[0.56, 3.20, -4.62], [1.57, 3.91, -4.08]],
    [[-1.40, 3.20, -3.72], [-0.74, 4.30, -3.12]],
    [[-1.40, 3.20, -2.16], [-0.74, 4.30, -1.56]],
    [[0.74, 3.20, -5.42], [1.40, 4.30, -4.82]],
    [[0.74, 3.20, -3.88], [1.40, 4.30, -3.28]],
    [[0.56, 3.20, -8.56], [1.57, 5.30, -5.78]],
    [[-1.57, 3.20, -8.56], [-0.56, 5.30, -5.08]],
    // ---- the cockpit: seats, console, panel, side shelves; the engineer's table and chair, the cupboard with the maps
    [[0.28, 3.20, 18.20], [0.82, 4.60, 18.80]],
    [[-0.82, 3.20, 18.20], [-0.28, 4.60, 18.80]],
    [[-0.22, 3.20, 18.20], [0.22, 3.79, 19.62]],
    [[-1.57, 3.20, 19.20], [1.57, 4.30, 20.00]],
    [[0.95, 3.20, 18.42], [1.57, 3.72, 19.20]],
    [[-1.57, 3.20, 16.43], [-0.94, 3.96, 17.86]],
    [[-0.92, 3.20, 16.92], [-0.36, 4.30, 17.48]],
    [[0.99, 3.20, 16.36], [1.57, 4.15, 17.50]],
    [[1.57, 2.90, 14.92], [1.90, 5.60, 15.78]],
];
