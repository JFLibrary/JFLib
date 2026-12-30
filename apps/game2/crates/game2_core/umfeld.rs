// umfeld -- (wave 5) what the parts of the town's life see of each other and what can be heard of them: the traffic, the
// tram and the people are written apart (leben.rs) and meet only here
//
//   Hindernis     something that moves or stands in a way: a rectangle on the ground with its velocity.  Every part lists
//                 its own once a tick, and every part sees the list of the tick before (all of them, the figure and the
//                 uncle's car among them): a car brakes for a person, a person waits for the tram, whatever the order of
//                 the parts in a tick
//   Absicht       where something on wheels is about to go, shown before it goes there: the traffic and the tram drive ways of their
//                 own, so nobody need guess from a velocity.  It is what they would do if nobody were in the way; the people leave
//                 that strip of ground or do not step into it (passanten.rs), and the vehicle, which brakes for whoever is in it
//                 all the same, gets on.  Without it a cart waits for the people before its nose while they wait for it
//   Umfeld        a tick's surroundings: the tick, the figure, the uncle's car, the obstacles, the focus (within VOLL of it
//                 a part has bodies in the Simulation, beyond it only its place on its way: the cells there are not loaded)
//   Laut          a sound that happens once (a bell, a horn), with its place; Spiel::laute holds a tick's
//   Dauerlaut     something that sounds as long as it is there (a motor, the tram's wheels, a crowd), named by an id that
//                 stays the same from tick to tick; Spiel::dauerlaute lists them

use alloc::vec::Vec;

use physics::math::{sincos, sqrt};

use crate::spiel::TAKTE;
use physics::Vec3;

/// within this distance of the focus a part of the town's life has bodies in the Simulation (the cells around the focus are
/// loaded at least this far); beyond it only its place on its way moves
pub const VOLL: f64 = 90.0;

/// whose obstacle it is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// the player's figure
    Figur,
    /// the uncle's car (driven or parked)
    Wagen,
    /// a car, a carriage, a cart of the traffic
    Verkehr,
    Bahn,
    /// a person of the town
    Passant,
}

/// something in the way: a rectangle on the ground
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hindernis {
    pub art: Art,
    /// the owner's number within its kind (a part knows its own by it)
    pub nr: u32,
    /// the middle on the ground
    pub ort: Vec3,
    /// the yaw of its front (-Z at 0, as everywhere)
    pub gier: f64,
    /// half its width and half its length
    pub halb: [f64; 2],
    pub tempo: Vec3,
}

impl Hindernis {
    /// a point in its frame: [to its right, to its front]
    pub fn lokal(&self, p: Vec3) -> [f64; 2] {
        let (s, c) = sincos(self.gier);
        let d = p - self.ort;
        [d.x * c - d.z * s, -d.x * s - d.z * c]
    }

    /// how far a point is from the rectangle on the ground (0 inside)
    pub fn abstand(&self, p: Vec3) -> f64 {
        let [x, y] = self.lokal(p);
        let (dx, dy) = ((x.abs() - self.halb[0]).max(0.0), (y.abs() - self.halb[1]).max(0.0));
        physics::math::sqrt(dx * dx + dy * dy)
    }
}

/// how many points an Absicht has at most, how many seconds it looks ahead
pub const PUNKTE: usize = 28;
pub const VORAUS: f64 = 8.5;

/// a little farther than it goes: nobody stands right before its nose then, or it would stop before him and not get there
const DAVOR: f64 = 1.8;

/// (one on wheels that people keep standing, for so many ticks) it waves them over: for ten of every 22 seconds it shows no way it
/// wants to go.  They cross before it from both sides then, and what had locked up (one who wants out between those who wait for
/// him) comes loose; after that it shows its way again and it is its turn
pub fn winkt(gewartet: u32) -> bool {
    gewartet % (22 * TAKTE) >= 12 * TAKTE
}

/// where something on wheels is about to go (see the module header)
#[derive(Clone, Copy, Debug)]
pub struct Absicht {
    pub art: Art,
    /// its obstacles' number
    pub nr: u32,
    /// half its width, its length from the front to the rear
    pub halb: f64,
    pub lang: f64,
    pub tempo: f64,
    /// along the middle of its way from its rear over its front on: x, z, the seconds until its front is there at the earliest
    /// (negative beside its body: since when it has been there; its rear is past a point `dauer` later)
    pub punkte: [[f64; 3]; PUNKTE],
    /// how many of them (0: it goes nowhere for now)
    pub n: usize,
    /// how long it takes to pass a point
    pub dauer: f64,
    /// it does not start before so many seconds (the tram at its stop)
    pub verzug: f64,
    /// the circle around them
    pub mitte: [f64; 2],
    pub radius: f64,
}

/// the place of an Absicht nearest to a point
#[derive(Clone, Copy, Debug)]
pub struct Streifen {
    pub abstand: f64,
    /// when its front is there
    pub zeit: f64,
    /// the direction it goes there (unit), and how far the point lies to the right of it
    pub dx: f64,
    pub dz: f64,
    pub rechts: f64,
}

impl Absicht {
    /// its first points are its body, from the rear to this one at its front
    pub const KOERPER: usize = 2;

    /// `frei`: how far its front may go until it has to stop for anything but people (INFINITY: nothing known); it pulls up from
    /// `tempo` with `anzug` to `hoch`, after `verzug` seconds; `ort`: the middle of its way so far ahead of its front
    #[allow(clippy::too_many_arguments)]
    pub fn neu(art: Art, nr: u32, halb: f64, lang: f64, tempo: f64, anzug: f64, hoch: f64, frei: f64, verzug: f64, ort: impl Fn(f64) -> [f64; 2]) -> Absicht {
        let mut a = Absicht { art, nr, halb, lang, tempo, punkte: [[0.0; 3]; PUNKTE], n: 0, dauer: lang / tempo.max(1.3), verzug, mitte: ort(0.0), radius: 0.0 };
        let hoch = hoch.max(tempo);
        let bis_hoch = (hoch * hoch - tempo * tempo) / (2.0 * anzug);
        let zeit = |d: f64| verzug + if d < bis_hoch { (sqrt(tempo * tempo + 2.0 * anzug * d) - tempo) / anzug } else { (hoch - tempo) / anzug + (d - bis_hoch) / hoch };
        // (how far it gets in the time shown)
        let t = (VORAUS - verzug).max(0.0);
        let t_hoch = (hoch - tempo) / anzug;
        let weit = if t < t_hoch { tempo * t + 0.5 * anzug * t * t } else { bis_hoch + (t - t_hoch) * hoch }.min(frei + DAVOR);
        if weit < 0.25 || frei < 0.25 {
            return a;
        }
        // (its body in two pieces, then ahead)
        let schritt = (weit / (PUNKTE - 1 - Self::KOERPER) as f64).max(0.7);
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        while a.n < PUNKTE {
            let d = if a.n < Self::KOERPER { -lang * (Self::KOERPER - a.n) as f64 / Self::KOERPER as f64 } else { ((a.n - Self::KOERPER) as f64 * schritt).min(weit) };
            let p = ort(d);
            a.punkte[a.n] = [p[0], p[1], if d < 0.0 { d / lang * a.dauer } else { zeit(d) }];
            for i in 0..2 {
                (lo[i], hi[i]) = (lo[i].min(p[i]), hi[i].max(p[i]));
            }
            a.n += 1;
            if d >= weit {
                break;
            }
        }
        a.mitte = [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1])];
        let (dx, dz) = (hi[0] - a.mitte[0], hi[1] - a.mitte[1]);
        a.radius = sqrt(dx * dx + dz * dz);
        a
    }

    /// may a point be within `weit` of it
    pub fn nahe(&self, p: Vec3, weit: f64) -> bool {
        let (dx, dz) = (p.x - self.mitte[0], p.z - self.mitte[1]);
        let r = self.radius + weit;
        self.n > 1 && dx * dx + dz * dz < r * r
    }

    /// the nearest place of it to a point (None: it goes nowhere)
    pub fn naechste(&self, p: Vec3) -> Option<Streifen> {
        let mut best = (f64::INFINITY, 0usize, 0.0);
        for i in 0..self.n.saturating_sub(1) {
            let (a, b) = (&self.punkte[i], &self.punkte[i + 1]);
            let (dx, dz, ex, ez) = (b[0] - a[0], b[1] - a[1], p.x - a[0], p.z - a[1]);
            let l = dx * dx + dz * dz;
            let t = if l > 1e-12 { ((ex * dx + ez * dz) / l).clamp(0.0, 1.0) } else { 0.0 };
            let (fx, fz) = (ex - dx * t, ez - dz * t);
            let d = fx * fx + fz * fz;
            if d < best.0 {
                best = (d, i, t);
            }
        }
        if best.0 == f64::INFINITY {
            return None;
        }
        let (a, b) = (&self.punkte[best.1], &self.punkte[best.1 + 1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = sqrt(dx * dx + dz * dz).max(1e-9);
        let (dx, dz) = (dx / l, dz / l);
        Some(Streifen { abstand: sqrt(best.0), zeit: a[2] + (b[2] - a[2]) * best.2, dx, dz, rechts: (p.x - a[0]) * -dz + (p.z - a[1]) * dx })
    }
}

/// a tick's surroundings
#[derive(Clone, Copy, Debug)]
pub struct Umfeld<'a> {
    pub takt: u64,
    /// where the cells are loaded around: the figure, or the car while it is driven
    pub fokus: Vec3,
    /// the figure on foot (None while it drives)
    pub figur: Option<Vec3>,
    /// every obstacle of the tick before, the figure and the uncle's car first
    pub hindernisse: &'a [Hindernis],
    /// where the traffic and the tram are about to go (an obstacle of theirs without one goes on as its velocity says)
    pub absichten: &'a [Absicht],
}

/// a sound that happens once
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LautArt {
    /// the tram's foot bell
    Bahnklingel,
    /// the tram's doors, its brake letting go
    Bahntuer,
    Bremse,
    /// a car's bulb horn
    Hupe,
    Peitsche,
    Wiehern,
    /// a person says good day (no words: a murmur)
    Gruss,
    /// (Munster) the Tiger's gun; its shell meets something; a shot of a machine gun, a new belt
    Kanone,
    Einschlag,
    Mg,
    Gurt,
    /// (the model list) a shot through a suppressor
    Gedaempft,
    /// a shell on armour: it glances off, it bites; a track tears; the ammunition burns, goes up; the turret comes down
    Abpraller,
    Treffer,
    KetteRiss,
    Stichflamme,
    Explosion,
    Aufschlag,
    /// a shot of an automatic cannon, a rocket or a missile leaves, a blast of a shell
    Maschinenkanone,
    Raketenstart,
    Sprengung,
    /// (wave 5, the story) the whistle of the arrival's train
    Lokpfiff,
    /// (the region) a car's metal gives way, its panes break
    Blech,
    Glas,
    /// (the region) a civil car's horn: 0 a small one's .. 3 a lorry's
    Autohupe(u8),
    /// (the region) a building's door, its gate: it opens, it shuts
    Haustuer { auf: bool, tor: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laut {
    pub art: LautArt,
    pub ort: Vec3,
}

/// something that sounds as long as it is there
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DauerArt {
    /// a car's motor: its revolutions a minute, the throttle 0 .. 1
    Motor { drehzahl: f64, gas: f64 },
    /// (the region) a civil car of today: the motor's turns a minute, the throttle, how fast its tyres roll (m/s), 0 a small car .. 1 a heavy lorry
    Auto { drehzahl: f64, gas: f64, tempo: f64, schwer: f64 },
    /// the tram on its rails: its speed (m/s), its motors' load 0 .. 1
    Bahn { tempo: f64, last: f64 },
    /// (Munster) the Tiger: its motor, its tracks
    Panzer { drehzahl: f64, gas: f64, tempo: f64 },
    /// a helicopter: its rotor's speed 0 .. 1, how hard it pulls, two rotors above each other
    Rotor { dreht: f64, last: f64, doppelt: bool },
    /// a jet's engines: how fast they turn 0 .. 1, their push 0 .. 1, the afterburner 0 .. 1
    Strahl { dreht: f64, schub: f64, nb: f64 },
    /// (the model list) a small drone: its propellers 0 .. 1, how hard they work 0 .. 1, how large it is (1: a small petrol engine)
    Drohne { dreht: f64, last: f64, gross: f64 },
    /// (wave 5, the story) the arrival's engine: its speed, how much steam it lets off 0 .. 1
    Lok { tempo: f64, dampf: f64 },
    /// hooves and iron tyres on cobbles: the speed (m/s)
    Gespann { tempo: f64 },
    /// people standing and talking: how many
    Gemurmel { leute: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dauerlaut {
    /// the same from tick to tick: the kind in the high 32 bits, its number in the low ones
    pub id: u64,
    pub art: DauerArt,
    pub ort: Vec3,
    pub tempo: Vec3,
}

/// the obstacles and sounds of one part, gathered
#[derive(Clone, Debug, Default)]
pub struct Sammlung {
    pub hindernisse: Vec<Hindernis>,
    pub absichten: Vec<Absicht>,
    pub laute: Vec<Laut>,
}
