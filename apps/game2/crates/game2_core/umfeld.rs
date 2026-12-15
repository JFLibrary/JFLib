// umfeld -- (wave 5) what the parts of the town's life see of each other and what can be heard of them: the traffic, the
// tram and the people are written apart (leben.rs) and meet only here
//
//   Hindernis     something that moves or stands in a way: a rectangle on the ground with its velocity.  Every part lists
//                 its own once a tick, and every part sees the list of the tick before (all of them, the figure and the
//                 uncle's car among them): a car brakes for a person, a person waits for the tram, whatever the order of
//                 the parts in a tick
//   Umfeld        a tick's surroundings: the tick, the figure, the uncle's car, the obstacles, the focus (within VOLL of it
//                 a part has bodies in the Simulation, beyond it only its place on its way: the cells there are not loaded)
//   Laut          a sound that happens once (a bell, a horn), with its place; Spiel::laute holds a tick's
//   Dauerlaut     something that sounds as long as it is there (a motor, the tram's wheels, a crowd), named by an id that
//                 stays the same from tick to tick; Spiel::dauerlaute lists them

use alloc::vec::Vec;

use physics::math::sincos;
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
    /// the tram on its rails: its speed (m/s), its motors' load 0 .. 1
    Bahn { tempo: f64, last: f64 },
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
    pub laute: Vec<Laut>,
}
