// container -- (Munster) what is set down somewhere and stands there: a container one walks into, a flat rack with pallets.  Both are the same
// thing on the same corners (an "Aufsatz"); this file knows no vehicle
//
//   Sorte        one kind: its model, its weight, its measures, its walls, where its hook bar is
//   Inhalt       what is in it, by a name ("leer", "Kisten"): what comes later adds a line
//   Aufsatz      one of them: where it is (the middle of its underside), what holds it (Halt), its feet, its doors, what is in it
//   Aufsaetze    all of them
//   Stelle       a place on the ground looked at: how it would stand there, or why it cannot
//
//   impl Aufsaetze   dazu, stelle, im_weg, hinstellen, aufnehmen, bewegen, fallen, stand (what others ask), innen (its room)
//
// How it stands.  One that is set down is not moved by the physics any more: its walls are kinematic bodies at one place, it cannot creep,
// sink or shake, whatever drives against it or goes off beside it.  Set down it is level: its underside at the height of the highest ground
// under it, four feet go down to the ground at its corners (FUSS).  Where they are too short it is "zu steil".  On the way (a hook, a frame) its
// bodies are moved along; what stands on a rack goes with it by its friction, or slides.  Only what loses its hold falls as a body of its own,
// and as soon as that lies still it stands again, as it lies.
//
// Who carries one moves it (hakenlader.rs, containerheber.rs) and says so with `Halt`; the places it stands on vehicles are the vehicles' own
// numbers (Bauart::auflage).

use alloc::vec::Vec;

use physics::math::{atan2, cos, sin};
use physics::{BodyId, Filter, Iso, Mat3, MassProps, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_LADUNG, EBENE_LEUTE, EBENE_PANZER, EBENE_RUMPF, EBENE_TUER, EBENE_WELT};

/// the measures all of them share (m): half the width, half the length, the bar the hook takes: how high, how far before the front
pub const BREIT: f64 = 1.219;
pub const LANG: f64 = 3.029;
pub const BUEGEL: [f64; 2] = [1.570, 0.100];
/// where the feet are (|x|, |z|), how far they go out at most
pub const FUSS_ORT: [f64; 2] = [1.000, 2.790];
pub const FUSS: f64 = 0.60;
/// so far apart two may be and count as at the same place
const GLEICH: f64 = 1e-9;

/// a wall, a floor: middle, half its size
pub type Kasten = ([f64; 3], [f64; 3]);

/// one kind (kg, m; its frame: the middle of its underside, +z its front with the hook bar)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sorte {
    pub datei: &'static str,
    /// its name (German key)
    pub name: &'static str,
    pub masse: f64,
    pub hoch: f64,
    /// how high its own weight lies
    pub schwer: f64,
    /// the top of its floor or deck, the room over it: half its width, its height, from where to where (z)
    pub boden: f64,
    pub raum: [f64; 4],
    pub kaesten: &'static [Kasten],
    /// two leaves at its back
    pub tueren: bool,
    /// another one may stand on it
    pub traegt: bool,
}

/// the container's walls: floor, roof, left, right, front, the frame with the hook bar
const WAENDE: [Kasten; 6] = [
    ([0.0, 0.080, 0.0], [BREIT, 0.080, LANG]),
    ([0.0, 2.546, 0.0], [BREIT, 0.045, LANG]),
    ([1.189, 1.330, 0.0], [0.030, 1.180, LANG]),
    ([-1.189, 1.330, 0.0], [0.030, 1.180, LANG]),
    ([0.0, 1.330, 2.989], [1.160, 1.180, 0.040]),
    ([0.0, 0.820, 3.090], [0.450, 0.800, 0.060]),
];
/// the rack's: its deck, the wall at its front with the hook bar
const PRITSCHE: [Kasten; 2] = [([0.0, 0.150, 0.0], [BREIT, 0.150, LANG]), ([0.0, 0.950, 3.045], [1.100, 0.650, 0.080])];

pub const CONTAINER: usize = 0;
pub const LADEPRITSCHE: usize = 1;
pub const SORTEN: [Sorte; 2] = [
    Sorte { datei: "container", name: "Container", masse: 2_350.0, hoch: 2.591, schwer: 1.10, boden: 0.160, raum: [1.159, 2.340, -2.980, 2.949], kaesten: &WAENDE, tueren: true, traegt: true },
    Sorte { datei: "ladepritsche", name: "Ladepritsche", masse: 2_050.0, hoch: 1.600, schwer: 0.35, boden: 0.300, raum: [1.219, 2.300, -3.029, 2.960], kaesten: &PRITSCHE, tueren: false, traegt: false },
];

/// a door's leaf: half its size, its hinge outside at the back corner (|x|, y of its middle, z), its middle from there; how far it opens (out to
/// the back and round to its side: radians), how fast
const TUER: ([f64; 3], [f64; 3]) = ([0.575, 1.170, 0.025], [1.195, 1.330, -3.045]);
const TUER_AN: [f64; 2] = [0.605, 0.045];
pub const TUER_AUF: f64 = 4.33;
const TUER_TEMPO: f64 = 1.45;

/// what is in one: its name (German key), its weight, its model, what of it is in the way in there (its frame is the Aufsatz')
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inhalt {
    pub name: &'static str,
    pub masse: f64,
    pub schwer: f64,
    pub datei: Option<&'static str>,
    pub kaesten: &'static [Kasten],
}

/// the boxes' two rows, each lower at its back
const KISTEN: [Kasten; 4] = [
    ([0.752, 0.850, 1.050], [0.398, 0.690, 1.650]),
    ([-0.752, 0.850, 1.050], [0.398, 0.690, 1.650]),
    ([0.670, 0.671, -1.215], [0.220, 0.511, 0.615]),
    ([-0.670, 0.671, -1.215], [0.220, 0.511, 0.615]),
];
/// nothing; boxes on both sides of an aisle
pub const INHALTE: [Inhalt; 2] = [
    Inhalt { name: "leer", masse: 0.0, schwer: 0.0, datei: None, kaesten: &[] },
    Inhalt { name: "Kisten", masse: 5_400.0, schwer: 0.95, datei: Some("container_kisten"), kaesten: &KISTEN },
];

pub fn inhalt_nr(name: &str) -> Option<usize> {
    INHALTE.iter().position(|i| i.name == name)
}

pub fn sorte_nr(datei: &str) -> Option<usize> {
    SORTEN.iter().position(|s| s.datei == datei)
}

/// what holds one
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Halt {
    /// it stands on the ground, or on this one
    Steht { auf: Option<usize> },
    /// locked onto a vehicle's back
    Fahrzeug { k: usize },
    /// on the hook of one, between the ground and its back
    Haken { k: usize },
    /// under a lifting frame; `rel`: where in the frame's own frame
    Rahmen { k: usize, rel: Iso },
    /// tied down in an aircraft's hold
    Flugzeug { k: usize, rel: Iso },
    /// nothing: it falls, tips, slides
    Frei,
}

#[derive(Clone, Debug)]
pub struct Aufsatz {
    pub sorte: usize,
    pub inhalt: usize,
    pub halt: Halt,
    /// the middle of its underside
    pub lage: Iso,
    /// how far each foot is out: front left, front right, back left, back right
    pub fuesse: [f64; 4],
    /// how far the leaves are open (left, right), whether they are wanted open
    pub tueren: [f64; 2],
    pub offen: bool,
    /// what stands on a rack is tied down
    pub verzurrt: bool,
    /// where it stands at the beginning
    pub start: (Vec3, f64),
    pub start_verzurrt: bool,
    /// ... or on whose back
    pub start_auf: Option<usize>,
    /// it was just put there: what is on it is tied down with the next tick (`verzurrt`), it is locked onto the vehicle it begins on
    pub(crate) frisch: bool,
    /// a crane has it on its hook (kran.rs): it is a body that hangs, and stays one
    pub am_haken: bool,
    /// its walls, then its leaves, then what is in it; while it falls: one body
    koerper: Vec<BodyId>,
    /// the layer its bodies are in (EBENE_WELT: it stands; EBENE_DECK: on its way), 0: no bodies of its own
    ebene: u32,
    /// ticks it lies still
    still: u32,
    /// where it was when that began; the vehicle it came to lie on, where that was then
    alt: Iso,
    stuetze: Option<(usize, Iso)>,
}

/// a place looked at
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stelle {
    /// how it would stand there
    pub lage: Iso,
    pub fuesse: [f64; 4],
    /// why it cannot (German key)
    pub grund: Option<&'static str>,
}

/// what others ask about one (a command post, a launcher, a radar): Aufsaetze::stand
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub lage: Iso,
    /// it stands on the ground or on another one, nothing holds it, nothing moves it
    pub ruht: bool,
    /// how far from level (radians)
    pub schief: f64,
    pub inhalt: &'static str,
    /// all of it (kg), without what lies on a rack
    pub masse: f64,
    /// both leaves all the way open; one of them moves
    pub offen: bool,
    pub tuer_geht: bool,
    /// another one stands on it, it stands on another
    pub drauf: bool,
    pub gestapelt: bool,
}

#[derive(Default)]
pub struct Aufsaetze {
    pub alle: Vec<Aufsatz>,
    /// what the hooks and the lifters are doing (hakenlader.rs, containerheber.rs)
    pub haken: Vec<crate::hakenlader::Ablauf>,
    pub heber: Vec<crate::containerheber::Heber>,
    /// where the player stands while he is on foot: he is no body
    pub figur: Option<Vec3>,
}

pub const STEIL: &str = "Hier ist es zu steil.";
pub const LOCH: &str = "Hier ist kein fester Boden.";
pub const JEMAND: &str = "Da steht jemand im Weg.";
pub const FAHRZEUG: &str = "Ein Fahrzeug steht im Weg.";
pub const LAST: &str = "Da liegt etwas im Weg.";
pub const ETWAS: &str = "Da steht etwas im Weg.";
pub const AUFSATZ: &str = "Da steht schon einer.";

/// how much a pose leans (radians)
pub fn schief(rot: Quat) -> f64 {
    let u = rot.rotate(Vec3::Y);
    atan2(physics::math::sqrt(u.x * u.x + u.z * u.z), u.y)
}

/// the yaw of a pose: where its +z points
pub fn gier(rot: Quat) -> f64 {
    let v = rot.rotate(Vec3::Z);
    atan2(v.x, v.z)
}

pub fn drehung(gier: f64) -> Quat {
    Quat::from_axis_angle(Vec3::Y, gier)
}

/// a leaf's hinge in the Aufsatz' frame
pub fn tuer_angel(seite: usize) -> Vec3 {
    let [x, y, z] = TUER.1;
    Vec3::new(if seite == 0 { x } else { -x }, y, z)
}

/// a leaf's middle and turn in the Aufsatz' frame (0: the left one, as seen from its front)
pub fn tuer_lage(seite: usize, auf: f64) -> Iso {
    let s = if seite == 0 { 1.0 } else { -1.0 };
    // (from its hinge it reaches to the middle, opening it swings out to the back and round to its side)
    let q = Quat::from_axis_angle(Vec3::Y, -s * auf);
    Iso::new(tuer_angel(seite) + q.rotate(Vec3::new(-s * TUER_AN[0], 0.0, TUER_AN[1])), q)
}

fn v3(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

impl Aufsatz {
    pub fn art(&self) -> &'static Sorte {
        &SORTEN[self.sorte]
    }

    pub fn was_drin(&self) -> &'static Inhalt {
        &INHALTE[self.inhalt]
    }

    /// all of it (kg) but what stands on a rack
    pub fn masse(&self) -> f64 {
        self.art().masse + self.was_drin().masse
    }

    /// the hook bar's middle
    pub fn buegel(&self) -> Vec3 {
        self.lage.transform_point(BUEGEL_ORT)
    }

    pub fn zu(&self) -> bool {
        self.tueren == [0.0; 2]
    }

    /// it as a load, `hoch`: with what stands on it; in its own frame
    pub fn als_last(&self, dazu: f64, dazu_y: f64) -> MassProps {
        let (s, i) = (self.art(), self.was_drin());
        let m = s.masse + i.masse + dazu;
        let y = (s.masse * s.schwer + i.masse * i.schwer + dazu * dazu_y) / m;
        let (b, h, l) = (2.0 * BREIT, s.hoch, 2.0 * LANG);
        let k = m / 12.0;
        MassProps::new(m, Vec3::new(0.0, y, 0.0), Mat3::diagonal(Vec3::new(k * (h * h + l * l), k * (b * b + l * l), k * (b * b + h * h))))
    }

    /// the box it fills: its middle, half its size (a rack: its deck)
    pub fn kasten(&self) -> (Iso, Vec3) {
        let hoch = if self.art().tueren { self.art().hoch } else { self.art().boden };
        (self.lage.mul(&Iso::at(Vec3::new(0.0, 0.5 * hoch, 0.0))), Vec3::new(BREIT, 0.5 * hoch, LANG))
    }

    /// where its bodies are in its frame
    fn kaesten(&self) -> Vec<(Iso, Vec3)> {
        let s = self.art();
        let mut v: Vec<(Iso, Vec3)> = s.kaesten.iter().map(|(m, h)| (Iso::at(v3(*m)), v3(*h))).collect();
        if s.tueren {
            v.extend((0..2).map(|k| (tuer_lage(k, self.tueren[k]), v3(TUER.0))));
        }
        v.extend(self.was_drin().kaesten.iter().map(|(m, h)| (Iso::at(v3(*m)), v3(*h))));
        v
    }

    fn koerper_weg(&mut self, sim: &mut Simulation) {
        for k in self.koerper.drain(..) {
            sim.remove(k);
        }
        self.ebene = 0;
    }

    /// its bodies, in this layer, at its place
    fn koerper_her(&mut self, sim: &mut Simulation, ebene: u32) {
        if self.ebene == ebene {
            return;
        }
        if self.ebene == 0 {
            self.koerper_weg(sim);
            for (i, h) in self.kaesten() {
                if let Ok(k) = sim.add(RigidBody::kinematic(Shape::cuboid(h), self.lage.mul(&i)).with_friction(0.6).with_layers(ebene, u32::MAX)) {
                    self.koerper.push(k);
                }
            }
        } else {
            for &k in &self.koerper {
                sim.set_layers(k, ebene, u32::MAX);
            }
        }
        self.ebene = ebene;
    }

    /// its bodies where it is now, standing still
    fn koerper_hin(&mut self, sim: &mut Simulation) {
        for (&k, (i, _)) in self.koerper.iter().zip(self.kaesten()) {
            sim.set_iso(k, self.lage.mul(&i));
            sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
        }
    }

    /// its bodies to a new place in this step, so that what stands on them goes along
    fn koerper_nach(&mut self, sim: &mut Simulation, dt: f64) {
        for (&k, (i, _)) in self.koerper.iter().zip(self.kaesten()) {
            sim.move_kinematic(k, self.lage.mul(&i), dt);
        }
    }
}

/// the hook bar in the Aufsatz' frame
pub const BUEGEL_ORT: Vec3 = Vec3::new(0.0, BUEGEL[0], LANG + BUEGEL[1]);

impl Aufsaetze {
    /// another one, standing: the middle of its underside, its yaw (0: its hook to +z)
    pub fn dazu(&mut self, sim: &mut Simulation, sorte: usize, inhalt: usize, ort: Vec3, gier: f64) -> usize {
        let mut a = Aufsatz {
            sorte,
            inhalt,
            halt: Halt::Steht { auf: None },
            lage: Iso::new(ort, drehung(gier)),
            fuesse: [0.0; 4],
            tueren: [0.0; 2],
            offen: false,
            verzurrt: true,
            start: (ort, gier),
            start_verzurrt: true,
            start_auf: None,
            frisch: true,
            am_haken: false,
            koerper: Vec::new(),
            ebene: 0,
            still: 0,
            alt: Iso::IDENTITY,
            stuetze: None,
        };
        let n = self.alle.len();
        // (what stands under it at that place carries it)
        let unter = (0..n).find(|&m| self.passt_auf(m, &a.lage, 0.05, 0.02));
        if let Some(m) = unter {
            (a.lage, a.halt) = (self.obenauf(m, a.lage.rot), Halt::Steht { auf: Some(m) });
        } else {
            let s = self.stelle(sim, sorte, ort, gier, &[]);
            if s.grund != Some(LOCH) && s.grund != Some(STEIL) {
                (a.lage, a.fuesse) = (s.lage, s.fuesse);
            }
        }
        a.koerper_her(sim, EBENE_WELT);
        self.alle.push(a);
        n
    }

    /// the pose on top of `m`, whichever way round
    pub fn obenauf(&self, m: usize, rot: Quat) -> Iso {
        let a = &self.alle[m];
        let l = a.lage.mul(&Iso::at(Vec3::new(0.0, a.art().hoch, 0.0)));
        if rot.rotate(Vec3::Z).dot(l.rot.rotate(Vec3::Z)) < 0.0 { l.mul(&Iso::new(Vec3::ZERO, drehung(core::f64::consts::PI))) } else { l }
    }

    /// whether what is at `l` is on top of `m`, but for so much (m, radians)
    pub fn passt_auf(&self, m: usize, l: &Iso, weit: f64, dreht: f64) -> bool {
        let a = &self.alle[m];
        if !a.art().traegt || !matches!(a.halt, Halt::Steht { .. }) || self.drauf(m).is_some() {
            return false;
        }
        let o = self.obenauf(m, l.rot);
        let d = o.inv_mul(l);
        d.pos.x.abs() < weit && d.pos.z.abs() < weit && d.pos.y.abs() < weit.max(0.05) && gier(d.rot).abs() < dreht
    }

    /// which one stands on it
    pub fn drauf(&self, m: usize) -> Option<usize> {
        self.alle.iter().position(|a| a.halt == Halt::Steht { auf: Some(m) })
    }

    /// which one is locked onto vehicle `k`
    pub fn auf_fahrzeug(&self, k: usize) -> Option<usize> {
        self.alle.iter().position(|a| a.halt == Halt::Fahrzeug { k })
    }

    /// whose body that is
    pub fn wem(&self, koerper: BodyId) -> Option<usize> {
        self.alle.iter().position(|a| a.koerper.contains(&koerper))
    }

    /// what others ask
    pub fn stand(&self, n: usize) -> Stand {
        let a = &self.alle[n];
        Stand {
            lage: a.lage,
            ruht: matches!(a.halt, Halt::Steht { .. }),
            schief: schief(a.lage.rot),
            inhalt: a.was_drin().name,
            masse: a.masse(),
            offen: a.tueren == [TUER_AUF; 2],
            tuer_geht: a.tueren.iter().any(|t| *t != if a.offen { TUER_AUF } else { 0.0 }),
            drauf: self.drauf(n).is_some(),
            gestapelt: matches!(a.halt, Halt::Steht { auf: Some(_) }),
        }
    }

    /// its room for what is built into it: the middle of its floor, half its width, its height, half its length
    pub fn innen(&self, n: usize) -> (Iso, Vec3) {
        let a = &self.alle[n];
        let [b, h, von, bis] = a.art().raum;
        (a.lage.mul(&Iso::at(Vec3::new(0.0, a.art().boden, 0.5 * (von + bis)))), Vec3::new(b, h, 0.5 * (bis - von)))
    }

    /// other things in it -> false: there is no such name, or it cannot be changed on the way
    pub fn fuellen(&mut self, sim: &mut Simulation, n: usize, name: &str) -> bool {
        let Some(i) = inhalt_nr(name).filter(|_| matches!(self.alle[n].halt, Halt::Steht { .. }) && self.alle[n].art().tueren) else { return false };
        let a = &mut self.alle[n];
        a.koerper_weg(sim);
        a.inhalt = i;
        a.koerper_her(sim, EBENE_WELT);
        true
    }

    // ---- a place

    /// how one would stand with its middle there (`ort`: about as high as the ground is): level on its feet, or why not.
    /// `ohne`: bodies that do not count
    pub fn stelle(&self, sim: &Simulation, sorte: usize, ort: Vec3, gier: f64, ohne: &[BodyId]) -> Stelle {
        let rot = drehung(gier);
        let boden = |x: f64, z: f64| {
            let p = Vec3::new(ort.x, ort.y + 1.7, ort.z) + rot.rotate(Vec3::new(x, 0.0, z));
            self.boden(sim, p, 4.2)
        };
        let mut hoch = f64::NEG_INFINITY;
        let mut loch = false;
        // (the plane through all of it, too: what stands far out of that is no ground)
        let mut punkte = [[0.0; 3]; 55];
        for (n, p) in punkte.iter_mut().enumerate() {
            let (x, z) = (BREIT * ((n / 11) as f64 * 0.5 - 1.0), LANG * ((n % 11) as f64 * 0.2 - 1.0));
            match boden(x, z) {
                Some(y) => (*p, hoch) = ([x, z, y], hoch.max(y)),
                None => loch = true,
            }
        }
        let summe = |f: &dyn Fn(&[f64; 3]) -> f64| punkte.iter().map(f).sum::<f64>();
        let mitte = summe(&|p| p[2]) / 55.0;
        let (sx, sz) = (summe(&|p| p[0] * p[2]) / summe(&|p| p[0] * p[0]).max(1e-9), summe(&|p| p[1] * p[2]) / summe(&|p| p[1] * p[1]).max(1e-9));
        let ragt = !loch && punkte.iter().any(|p| p[2] - mitte - sx * p[0] - sz * p[1] > 0.45);
        let mut ecken = [None; 4];
        for (k, e) in ecken.iter_mut().enumerate() {
            let (x, z) = (if k & 1 == 0 { FUSS_ORT[0] } else { -FUSS_ORT[0] }, if k & 2 == 0 { FUSS_ORT[1] } else { -FUSS_ORT[1] });
            *e = boden(x, z);
            match *e {
                Some(y) => hoch = hoch.max(y),
                None => loch = true,
            }
        }
        if !hoch.is_finite() {
            return Stelle { lage: Iso::new(ort, rot), fuesse: [0.0; 4], grund: Some(LOCH) };
        }
        let lage = Iso::new(Vec3::new(ort.x, hoch, ort.z), rot);
        // (a gap one cannot see needs no foot)
        let fuesse = ecken.map(|e| e.map_or(0.0, |y| hoch - y)).map(|f| if f < 0.004 { 0.0 } else { f });
        let grund = if loch {
            Some(LOCH)
        } else if fuesse.iter().any(|f| *f > FUSS) {
            Some(if ragt { ETWAS } else { STEIL })
        } else {
            self.im_weg(sim, sorte, 0.0, &lage, 0.04, ohne)
        };
        Stelle { lage, fuesse: fuesse.map(|f| f.min(FUSS)), grund }
    }

    /// the ground under a point, not further below it than so (the tops of others are none)
    pub fn boden(&self, sim: &Simulation, von: Vec3, tief: f64) -> Option<f64> {
        let welt = Filter::mask(EBENE_WELT);
        let (k, h) = sim.world().ray_cast(von, -Vec3::Y, tief, &welt)?;
        if self.wem(k).is_none() {
            return Some(h.point.y);
        }
        // (through whatever of the others is there)
        let mut alle = Vec::new();
        sim.world().ray_cast_all(von, -Vec3::Y, tief, &welt, &mut alle);
        alle.iter().find(|(k, _)| self.wem(*k).is_none()).map(|(_, h)| h.point.y)
    }

    /// what is where one would be: `dazu`: so much higher than it is itself, `luft`: so much more on every side; the ground does not count
    pub fn im_weg(&self, sim: &Simulation, sorte: usize, dazu: f64, lage: &Iso, luft: f64, ohne: &[BodyId]) -> Option<&'static str> {
        let hoch = SORTEN[sorte].hoch + dazu;
        let mut v = Vec::new();
        let frage = |unten: f64, hinten: f64, maske: u32, v: &mut Vec<BodyId>| {
            v.clear();
            let h = Vec3::new(BREIT + luft, 0.5 * (hoch - unten), LANG + luft - 0.5 * hinten);
            sim.world().overlap(&Shape::cuboid(h), &lage.mul(&Iso::at(Vec3::new(0.0, unten + h.y, 0.5 * hinten))), &Filter::mask(maske), v);
            v.retain(|k| !ohne.contains(k));
        };
        frage(0.03, 0.0, EBENE_LEUTE, &mut v);
        if !v.is_empty() || self.figur.is_some_and(|f| self.trifft(lage, hoch, luft + 0.35, f)) {
            return Some(JEMAND);
        }
        frage(0.03, 0.0, EBENE_AUTO | EBENE_PANZER | EBENE_RUMPF, &mut v);
        if !v.is_empty() {
            return Some(FAHRZEUG);
        }
        frage(0.03, 0.0, EBENE_LADUNG, &mut v);
        if !v.is_empty() {
            return Some(LAST);
        }
        // (the ground lies under it in every pose: what counts of the world begins a hand's breadth over that)
        frage(0.03, 0.0, EBENE_WELT | EBENE_DECK, &mut v);
        if v.iter().any(|k| self.wem(*k).is_some()) {
            return Some(AUFSATZ);
        }
        frage(0.36, 0.30, EBENE_WELT | EBENE_TUER, &mut v);
        v.retain(|k| self.wem(*k).is_none());
        if !v.is_empty() {
            return Some(ETWAS);
        }
        None
    }

    /// whether somebody's feet are where it is, or his head
    fn trifft(&self, lage: &Iso, hoch: f64, luft: f64, f: Vec3) -> bool {
        [0.1, 0.9, 1.75].iter().any(|y| {
            let q = lage.inverse_transform_point(f + Vec3::new(0.0, *y, 0.0));
            q.x.abs() < BREIT + luft && q.z.abs() < LANG + luft && q.y > -0.1 && q.y < hoch + 0.1
        })
    }

    /// whether somebody is in there
    pub fn jemand_drin(&self, sim: &Simulation, n: usize) -> bool {
        let (i, h) = self.innen(n);
        let mut v = Vec::new();
        let halb = Vec3::new(h.x, 0.5 * h.y - 0.05, h.z);
        sim.world().overlap(&Shape::cuboid(halb), &i.mul(&Iso::at(Vec3::new(0.0, 0.5 * h.y, 0.0))), &Filter::mask(EBENE_LEUTE), &mut v);
        !v.is_empty() || self.figur.is_some_and(|f| {
            let q = i.inverse_transform_point(f + Vec3::new(0.0, 0.3, 0.0));
            q.x.abs() < h.x && q.z.abs() < h.z + 0.4 && q.y > 0.0 && q.y < h.y
        })
    }

    /// all its bodies
    pub fn koerper(&self, n: usize) -> &[BodyId] {
        &self.alle[n].koerper
    }

    // ---- who carries one

    /// it stands from now on, there
    pub fn absetzen(&mut self, sim: &mut Simulation, n: usize, lage: Iso, fuesse: [f64; 4], auf: Option<usize>) {
        let a = &mut self.alle[n];
        if a.halt == Halt::Frei {
            a.koerper_weg(sim);
        }
        (a.lage, a.fuesse, a.halt, a.still, a.stuetze) = (lage, fuesse, Halt::Steht { auf }, 0, None);
        a.koerper_her(sim, EBENE_WELT);
        a.koerper_hin(sim);
    }

    /// something takes it: from now on that says where it is (`bewegen`)
    pub fn nehmen(&mut self, sim: &mut Simulation, n: usize, halt: Halt) {
        let a = &mut self.alle[n];
        if matches!(a.halt, Halt::Frei | Halt::Rahmen { .. }) {
            a.koerper_weg(sim);
        }
        (a.halt, a.still, a.stuetze) = (halt, 0, None);
        a.koerper_her(sim, EBENE_DECK);
    }

    /// on its way: there after this step
    pub fn bewegen(&mut self, sim: &mut Simulation, n: usize, lage: Iso, fuesse: [f64; 4], dt: f64) {
        let a = &mut self.alle[n];
        let weit = (lage.pos - a.lage.pos).length() > GLEICH || lage.rot != a.lage.rot;
        let steht = !weit && a.fuesse == fuesse;
        (a.lage, a.fuesse) = (lage, fuesse);
        if steht {
            // (what is moved once keeps its speed until it is told otherwise)
            a.koerper_hin_leise(sim);
        } else {
            a.koerper_nach(sim, dt);
        }
    }

    /// locked onto a vehicle, whose own body it is a part of now (or tied down in a hold): no bodies of its own
    pub fn verriegeln(&mut self, sim: &mut Simulation, n: usize, halt: Halt) {
        let a = &mut self.alle[n];
        a.koerper_weg(sim);
        (a.halt, a.fuesse) = (halt, [0.0; 4]);
    }

    /// nothing holds it any more: it falls as one body, with this speed; `dazu`: what lies on it and falls with it (kg)
    pub fn fallen(&mut self, sim: &mut Simulation, n: usize, v: Vec3, w: Vec3, dazu: f64) {
        let a = &mut self.alle[n];
        a.koerper_weg(sim);
        (a.halt, a.still, a.fuesse, a.offen, a.tueren, a.stuetze) = (Halt::Frei, 0, [0.0; 4], false, [0.0; 2], None);
        let s = a.art();
        let hoch = if s.tueren { s.hoch } else { 2.0 * s.boden };
        let mut m = a.als_last(dazu, 1.0);
        let h = Vec3::new(BREIT, 0.5 * hoch, LANG);
        m.center.y -= h.y;
        let wo = a.lage.mul(&Iso::at(Vec3::new(0.0, h.y, 0.0)));
        let maske = EBENE_WELT | EBENE_TUER | EBENE_LEUTE | EBENE_AUTO | EBENE_PANZER | EBENE_DECK | EBENE_LADUNG;
        if let Ok(k) = sim.add(RigidBody::dynamic(Shape::cuboid(h), wo).with_mass(m).with_friction(0.6).with_damping(0.02, 0.25).with_layers(EBENE_LADUNG, maske).with_velocity(v).with_angular_velocity(w)) {
            a.koerper.push(k);
        }
    }

    // ---- the ticks

    /// before the physics' step: the doors
    pub(crate) fn tueren_tick(&mut self, sim: &mut Simulation, dt: f64) {
        for n in 0..self.alle.len() {
            let a = &self.alle[n];
            let soll = if a.offen { TUER_AUF } else { 0.0 };
            if !a.art().tueren || a.tueren == [soll; 2] || !matches!(a.halt, Halt::Steht { .. }) {
                continue;
            }
            for k in 0..2 {
                let von = self.alle[n].tueren[k];
                // (the right one opens first, the left one shuts first: its edge lies under the other's)
                let dran = if soll > 0.0 { k == 1 || self.alle[n].tueren[1] > 0.35 } else { k == 0 || self.alle[n].tueren[0] < TUER_AUF - 0.35 || self.alle[n].tueren[0] == 0.0 };
                if von == soll || !dran {
                    continue;
                }
                let neu = crate::panzer::hin(von, soll, TUER_TEMPO * dt);
                let l = self.alle[n].lage.mul(&tuer_lage(k, neu));
                // (it stops at whoever stands there)
                let h = v3(TUER.0) + Vec3::new(0.02, -0.05, 0.04);
                let mut v = Vec::new();
                sim.world().overlap(&Shape::cuboid(h), &l, &Filter::mask(EBENE_LEUTE | EBENE_AUTO | EBENE_PANZER | EBENE_LADUNG | EBENE_WELT | EBENE_TUER | EBENE_DECK), &mut v);
                v.retain(|b| !self.alle[n].koerper.contains(b));
                let figur = self.figur.is_some_and(|f| {
                    let q = l.inverse_transform_point(f + Vec3::new(0.0, 0.9, 0.0));
                    q.x.abs() < h.x + 0.28 && q.z.abs() < h.z + 0.30 && q.y.abs() < h.y + 0.8
                });
                if !v.is_empty() || figur {
                    continue;
                }
                let a = &mut self.alle[n];
                a.tueren[k] = neu;
                if let Some(&b) = a.koerper.get(a.art().kaesten.len() + k) {
                    if neu == soll {
                        sim.set_iso(b, l);
                        sim.set_velocity(b, Vec3::ZERO, Vec3::ZERO);
                    } else {
                        sim.move_kinematic(b, l, dt);
                    }
                }
            }
        }
    }

    /// after the physics' step: where what falls is; what lies still stands again.  `wagen`: every vehicle's body, where it is
    pub(crate) fn folgen(&mut self, sim: &mut Simulation, wagen: &[(BodyId, Iso)]) {
        for n in 0..self.alle.len() {
            // (what came to lie on a vehicle falls again once that is drawn away under it)
            if let Some((k, i)) = self.alle[n].stuetze {
                if wagen.get(k).is_none_or(|w| (w.1.pos - i.pos).length() > 0.04 || schief(w.1.rot.mul(i.rot.conjugate())) > 0.02) {
                    self.fallen(sim, n, Vec3::ZERO, Vec3::ZERO, 0.0);
                }
                continue;
            }
            if self.alle[n].halt != Halt::Frei {
                continue;
            }
            let a = &mut self.alle[n];
            let Some(i) = a.koerper.first().and_then(|k| sim.iso(*k)) else { continue };
            let hoch = if a.art().tueren { a.art().hoch } else { 2.0 * a.art().boden };
            a.lage = i.mul(&Iso::at(Vec3::new(0.0, -0.5 * hoch, 0.0)));
            if a.still == 0 || (a.lage.pos - a.alt.pos).length() > 0.006 || a.lage.rot.conjugate().mul(a.alt.rot).to_scaled_axis().length() > 0.006 {
                (a.alt, a.still) = (a.lage, 0);
            }
            a.still = if a.am_haken { 0 } else { a.still + 1 };
            if a.still > 60 {
                let l = a.lage;
                let auf = self.liegt_auf(sim, n, hoch, wagen);
                self.absetzen(sim, n, l, [0.0; 4], None);
                self.alle[n].stuetze = auf;
            }
        }
    }

    /// the vehicle one lies on or leans against
    fn liegt_auf(&self, sim: &Simulation, n: usize, hoch: f64, wagen: &[(BodyId, Iso)]) -> Option<(usize, Iso)> {
        let mut v = Vec::new();
        let i = self.alle[n].lage.mul(&Iso::at(Vec3::new(0.0, 0.5 * hoch, 0.0)));
        sim.world().overlap(&Shape::cuboid(Vec3::new(BREIT + 0.03, 0.5 * hoch + 0.03, LANG + 0.03)), &i, &Filter::mask(EBENE_PANZER | EBENE_AUTO), &mut v);
        wagen.iter().position(|w| v.contains(&w.0)).map(|k| (k, wagen[k].1))
    }

    /// something of it falls or lies on a vehicle: somebody has to look after them
    pub(crate) fn unruhig(&self) -> bool {
        self.alle.iter().any(|a| a.halt == Halt::Frei || a.stuetze.is_some())
    }

    /// all back to where they were, but what `bleibt` says
    pub(crate) fn hinstellen(&mut self, sim: &mut Simulation, bleibt: impl Fn(&Aufsatz) -> bool) {
        let mut alt = core::mem::take(&mut self.alle);
        // (those that stay keep their numbers: what stands on one that goes stands on nothing)
        let weg: Vec<bool> = alt.iter().map(|a| !bleibt(a)).collect();
        for a in alt.iter_mut().zip(&weg).filter(|x| *x.1).map(|x| x.0) {
            a.koerper_weg(sim);
        }
        let mut neu = Aufsaetze::default();
        for (n, a) in alt.into_iter().enumerate() {
            if weg[n] {
                neu.dazu(sim, a.sorte, a.inhalt, a.start.0, a.start.1);
                if let Some(x) = neu.alle.last_mut() {
                    (x.verzurrt, x.start_verzurrt, x.start_auf) = (a.start_verzurrt, a.start_verzurrt, a.start_auf);
                }
            } else {
                neu.alle.push(a);
            }
        }
        for n in 0..neu.alle.len() {
            if let Halt::Steht { auf: Some(m) } = neu.alle[n].halt {
                if !weg[n] && weg[m] {
                    neu.alle[n].halt = Halt::Steht { auf: None };
                }
            }
        }
        self.alle = neu.alle;
    }

    /// none left
    pub(crate) fn leeren(&mut self, sim: &mut Simulation) {
        for a in &mut self.alle {
            a.koerper_weg(sim);
        }
        self.alle.clear();
        self.haken.clear();
        self.heber.clear();
    }

    /// one out of a save, as that has it (`halt`: but for what holds it)
    pub(crate) fn wieder_da(&mut self, sim: &mut Simulation, a: Aufsatz, halt: Option<Halt>, v: [Vec3; 2]) {
        let n = self.alle.len();
        let (soll, still, alt) = (halt.unwrap_or(a.halt), a.still, a.alt);
        self.alle.push(a);
        match soll {
            Halt::Steht { .. } => self.alle[n].koerper_her(sim, EBENE_WELT),
            Halt::Haken { .. } => self.alle[n].koerper_her(sim, EBENE_DECK),
            // (one body, as it falls: the lifter's joint holds it)
            Halt::Rahmen { .. } => self.fallen(sim, n, Vec3::ZERO, Vec3::ZERO, 0.0),
            Halt::Fahrzeug { .. } | Halt::Flugzeug { .. } => {}
            Halt::Frei => {
                self.fallen(sim, n, v[0], v[1], 0.0);
                (self.alle[n].still, self.alle[n].alt) = (still, alt);
            }
        }
        self.alle[n].halt = soll;
    }

    // ---- by hand

    /// what somebody on foot can do to one here: its doors, the straps of a rack with something on it -> which, what (German key), where
    pub fn von_hand(&self, figur: Vec3, beladen: impl Fn(usize) -> bool) -> Option<(usize, &'static str, Vec3)> {
        let mut best: Option<(f64, usize, &'static str, Vec3)> = None;
        for (n, a) in self.alle.iter().enumerate().filter(|(_, a)| matches!(a.halt, Halt::Steht { .. })) {
            let q = a.lage.inverse_transform_point(figur);
            if q.y < -1.2 || q.y > a.art().hoch - 0.6 {
                continue;
            }
            let (text, ort) = if a.art().tueren {
                if q.x.abs() > 1.5 || q.z > -LANG + 1.2 || q.z < -LANG - 1.7 {
                    continue;
                }
                (if a.offen { "Türen schließen" } else { "Türen öffnen" }, Vec3::new(0.0, 1.2, -LANG))
            } else {
                if q.x.abs() > BREIT + 0.9 || q.z.abs() > LANG + 0.9 || !beladen(n) {
                    continue;
                }
                (if a.verzurrt { "Paletten losbinden" } else { "Paletten verzurren" }, Vec3::new(q.x.clamp(-BREIT, BREIT), 0.6, q.z.clamp(-LANG, LANG)))
            };
            let weit = (a.lage.transform_point(ort) - figur).length();
            if best.is_none_or(|b| weit < b.0) {
                best = Some((weit, n, text, a.lage.transform_point(ort)));
            }
        }
        best.map(|b| (b.1, b.2, b.3))
    }

    /// a number for all they are, for the sums the tests compare
    pub fn summe(&self) -> u64 {
        let mut s = 0xcbf2_9ce4_8422_2325u64;
        let mut f = |x: u64| s = (s ^ x).wrapping_mul(0x0000_0100_0000_01b3);
        for a in &self.alle {
            let (p, q) = (a.lage.pos, a.lage.rot);
            for x in [p.x, p.y, p.z, q.x, q.y, q.z, q.w, a.tueren[0], a.tueren[1]].into_iter().chain(a.fuesse) {
                f(x.to_bits());
            }
            f(match a.halt {
                Halt::Steht { auf } => auf.map_or(1, |m| 100 + m as u64),
                Halt::Fahrzeug { k } => 200 + k as u64,
                Halt::Haken { k } => 400 + k as u64,
                Halt::Rahmen { k, .. } => 600 + k as u64,
                Halt::Flugzeug { k, .. } => 800 + k as u64,
                Halt::Frei => 2,
            });
        }
        s
    }
}

impl Aufsatz {
    // ---- in a save (aufsatz_speicher.rs)

    pub(crate) fn schreiben(&self, w: &mut game::save::Writer) {
        use crate::aufsatz_speicher::iso;
        iso(w, &self.lage);
        for x in self.fuesse.iter().chain(&self.tueren) {
            w.f64(*x);
        }
        w.bool(self.offen);
        w.bool(self.verzurrt);
        w.vec3(self.start.0);
        w.f64(self.start.1);
        w.bool(self.start_verzurrt);
        w.u32(self.start_auf.map_or(u32::MAX, |k| k as u32));
        w.bool(self.frisch);
        w.u32(self.still);
        iso(w, &self.alt);
        w.u32(self.stuetze.map_or(u32::MAX, |s| s.0 as u32));
        iso(w, &self.stuetze.map_or(Iso::IDENTITY, |s| s.1));
    }

    pub(crate) fn lesen(r: &mut game::save::Reader<'_>, sorte: usize, inhalt: usize) -> Result<Aufsatz, game::save::SaveError> {
        use crate::aufsatz_speicher::{lies_iso, zahlen};
        let (lage, fuesse, tueren) = (lies_iso(r)?, zahlen(r)?, zahlen::<2>(r)?);
        let (offen, verzurrt, ort, um, start_verzurrt) = (r.bool()?, r.bool()?, r.vec3()?, r.finite()?, r.bool()?);
        let (start_auf, frisch) = (r.u32()?, r.bool()?);
        let (still, alt, stuetze, dort) = (r.u32()?, lies_iso(r)?, r.u32()?, lies_iso(r)?);
        Ok(Aufsatz {
            sorte,
            inhalt,
            halt: Halt::Frei,
            lage,
            fuesse,
            tueren: tueren.map(|t| t.clamp(0.0, TUER_AUF)),
            offen,
            verzurrt,
            start: (ort, um),
            start_verzurrt,
            start_auf: (start_auf != u32::MAX).then_some(start_auf as usize),
            frisch,
            am_haken: false,
            koerper: Vec::new(),
            ebene: 0,
            still,
            alt,
            stuetze: (stuetze != u32::MAX).then_some((stuetze as usize, dort)),
        })
    }

    pub(crate) fn koerper_eins(&self) -> Option<BodyId> {
        self.koerper.first().copied()
    }

    /// (while it is one body) that one's middle
    pub(crate) fn koerper_mitte(&self) -> Iso {
        Iso::at(Vec3::new(0.0, if self.art().tueren { 0.5 * self.art().hoch } else { self.art().boden }, 0.0))
    }

    /// the vehicle it came to lie on
    pub(crate) fn stuetze(&self) -> Option<usize> {
        self.stuetze.map(|s| s.0)
    }

    /// its bodies stand still where they are (only where one still has a speed)
    fn koerper_hin_leise(&mut self, sim: &mut Simulation) {
        if self.koerper.first().and_then(|k| sim.velocity(*k)).is_some_and(|(v, w)| v != Vec3::ZERO || w != Vec3::ZERO) {
            self.koerper_hin(sim);
        }
    }
}

/// a turn about the vehicle's x: its nose up
pub fn nase(w: f64) -> Quat {
    Quat::new(sin(-0.5 * w), 0.0, 0.0, cos(0.5 * w))
}
