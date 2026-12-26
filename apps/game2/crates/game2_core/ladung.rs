// ladung -- (Munster) pallets, boxes and drums: bodies of their own that stand, stack, tip and slide, the forks that take them from below, what
// holds them in a plane's hold and on a trailer
//
//   Sorte        one kind: its model, its weight, its box, its pockets (where the tines go in)
//   Stueck       one of them: its body, what holds it (Halt), whether the tines are in it
//   Ladung       all of them, and the bodies of the forks and under the player's vehicle
//   Gabelstand   what the forklift's driver has to know: how far, how high, how heavy (panzer_hud.rs)
//   impl Gefecht laden (before the physics' step), ladung_folgen (after it), the hold's and the trailer's questions
//
// The forks.  A load is one box for the physics; its pockets are numbers (Tasche).  Tines that fit the pocket go in without touching; at any
// other height or place they are a plate that pushes it.  Inside they push it to the side at the pocket's walls, the carriage pushes at its
// front.  Once they press against the pocket's roof while they rise, a joint holds it on the forks (its frame goes with the mast); it is let
// go as soon as it stands on something on the way down.  What lies on top is held by nothing but its friction.  What is too heavy, or has the
// tines not far enough under it, stops the hydraulics.  Driving, the forks rise by themselves where the ground rises before them.
//
// A hold's cargo is lashed as soon as the hold is not open: it is a part of the plane then; open again it is free.  On a trailer it is
// lashed while its side boards are shut, by a joint: its weight is on the trailer's wheels.
//
// Out of a plane in the air (fallschirm.rs) each that stands on the floor of the hold is a load, and all that stands on it goes with it: under
// the canopies they are one.  What comes down too hard is crushed: lower, its pockets gone, what stood on it strewn about.
//
// Loads at rest sleep: they cost a few comparisons a tick.

use alloc::vec::Vec;

use physics::math::{clamp, sqrt};
use physics::{BodyId, Filter, Iso, Joint, JointId, JointKind, MassProps, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::bauart::{Bauart, Gabel, Lkwbett};
use crate::fallschirm::{Ladung as Last, Verzurrt, Wer};
use crate::gefecht::Gefecht;
use crate::panzer::{gelenk_iso, Panzer};
use crate::spiel::DT;
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_LADUNG, EBENE_LEUTE, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

/// the plate of the tines that do not fit; what pushes always: the forks' carriage, the body under a vehicle
const EBENE_ZINKEN: u32 = 2048;
pub(crate) const EBENE_SCHUB: u32 = 4096;

/// where tines go in, along the load's z: from its bottom to the roof, the opening on both sides of its middle |x| (m)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tasche {
    pub hoch: [f64; 2],
    pub breit: [f64; 2],
}

/// one kind of load (kg, m; its frame: the middle of its bottom, the tines go in along z)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sorte {
    pub datei: &'static str,
    /// its name (German key)
    pub name: &'static str,
    pub masse: f64,
    pub halb: Vec3,
    /// how high its weight lies over its bottom, as a share of its height
    pub schwer: f64,
    pub tasche: Option<Tasche>,
    pub rund: bool,
}

const fn sorte(datei: &'static str, name: &'static str, masse: f64, halb: [f64; 3], schwer: f64, tasche: Option<Tasche>) -> Sorte {
    Sorte { datei, name, masse, halb: Vec3::new(halb[0], halb[1], halb[2]), schwer, tasche, rund: false }
}

const HOELZER: Option<Tasche> = Some(Tasche { hoch: [0.0, 0.140], breit: [0.050, 1.220] });
const PALETTE: Option<Tasche> = Some(Tasche { hoch: [0.022, 0.122], breit: [0.073, 0.455] });

/// an aluminium pallet of the air force on three timbers under its net (boxes; drums), a wooden one with boxes, with cans, three sizes of boxes,
/// a drum, a power unit that is more than the forklift lifts; the boxes of the small drones (drohnenkiste.rs, its `ERSTE` on, in the order of its
/// `ARTEN`; so high as the next one stands over them: its feet go into the lid's hollows)
pub const SORTEN: [Sorte; 17] = [
    sorte("ladung_luftpalette", "Luftpalette mit Kisten", 3_400.0, [1.370, 1.033, 1.120], 0.42, HOELZER),
    sorte("ladung_luftpalette_fass", "Luftpalette mit Fässern", 2_650.0, [1.370, 0.553, 1.120], 0.50, HOELZER),
    sorte("ladung_palette", "Palette mit Kisten", 780.0, [0.600, 0.600, 0.500], 0.48, PALETTE),
    sorte("ladung_palette_kanister", "Palette mit Kanistern", 450.0, [0.600, 0.302, 0.500], 0.52, PALETTE),
    sorte("ladung_kiste_gross", "Große Kiste", 420.0, [0.600, 0.400, 0.400], 0.45, Some(Tasche { hoch: [0.0, 0.120], breit: [0.045, 0.505] })),
    sorte("ladung_kiste_mittel", "Kiste", 190.0, [0.500, 0.290, 0.350], 0.45, Some(Tasche { hoch: [0.0, 0.120], breit: [0.040, 0.440] })),
    sorte("ladung_kiste_klein", "Kleine Kiste", 38.0, [0.300, 0.170, 0.200], 0.45, None),
    Sorte { datei: "ladung_fass", name: "Fass", masse: 195.0, halb: Vec3::new(0.292, 0.440, 0.292), schwer: 0.48, tasche: None, rund: true },
    sorte("ladung_aggregat", "Stromaggregat", 7_400.0, [1.500, 0.880, 0.850], 0.42, Some(Tasche { hoch: [0.015, 0.160], breit: [0.180, 0.900] })),
    sorte("drohnenkiste_mavic_3", "Drohnenkiste Mavic 3", 6.0, [0.250, 0.100, 0.180], 0.45, None),
    sorte("drohnenkiste_fpv_drohne", "Drohnenkiste FPV-Drohne", 8.0, [0.275, 0.130, 0.210], 0.45, None),
    sorte("drohnenkiste_desert_hawk_iii", "Drohnenkiste Desert Hawk III", 14.0, [0.475, 0.160, 0.225], 0.45, None),
    sorte("drohnenkiste_leleka_100", "Drohnenkiste Leleka-100", 16.0, [0.550, 0.170, 0.240], 0.45, None),
    sorte("drohnenkiste_rq_20_puma", "Drohnenkiste RQ-20 Puma", 18.0, [0.600, 0.180, 0.240], 0.45, None),
    sorte("drohnenkiste_lancet_3", "Drohnenkiste Lancet-3", 22.0, [0.650, 0.190, 0.250], 0.45, None),
    sorte("drohnenkiste_orlan_10", "Drohnenkiste Orlan-10", 24.0, [0.650, 0.215, 0.275], 0.45, None),
    sorte("drohnenkiste_spy_ranger_330", "Drohnenkiste Spy'Ranger 330", 22.0, [0.650, 0.200, 0.275], 0.45, None),
];

/// a kind by its model's name
pub fn sorte_nr(datei: &str) -> Option<usize> {
    SORTEN.iter().position(|s| s.datei == datei)
}

/// what a supply trailer brings along: two aluminium pallets one behind the other, behind them a wooden one, all in its middle (nothing beside
/// them: the tines are longer than a wooden pallet); the pockets look to its sides, where the forklift comes from; in its own frame, on its bed
pub fn auf_pritsche([boden, von, bis, _]: [f64; 4]) -> Vec<(usize, Vec3, f64)> {
    let mut v = Vec::new();
    let mut z = von + 0.03;
    for n in ["ladung_luftpalette", "ladung_luftpalette_fass", "ladung_palette"] {
        let Some(s) = sorte_nr(n) else { continue };
        let h = SORTEN[s].halb;
        if z + 2.0 * h.x > bis {
            break;
        }
        v.push((s, Vec3::new(0.0, boden + 0.004, z + h.x), core::f64::consts::FRAC_PI_2));
        z += 2.0 * h.x + 0.03;
    }
    v
}

/// where they wait on the training area (kind, the middle of the bottom, yaw), in rows on `flugplatz::PARK`, their pockets to the west, where the
/// forklift comes from
pub fn aufstellung() -> Vec<(usize, Vec3, f64)> {
    let [x0, z0, _, _] = crate::flugplatz::PARK;
    let mut v = Vec::new();
    // (what stands on one another at one place, from below)
    let mut stapel = |x: f64, z: f64, was: &[&str]| {
        let mut y = crate::flugplatz::PLATZ_Y;
        for (k, n) in was.iter().enumerate() {
            let Some(s) = sorte_nr(n) else { continue };
            // (nobody puts them down quite straight)
            let schief = 0.03 * ((v.len() * 7 % 5) as f64 - 2.0);
            v.push((s, Vec3::new(x + 0.012 * (k * (v.len() % 3)) as f64, y, z), core::f64::consts::FRAC_PI_2 + schief * if k == 0 { 0.5 } else { 1.0 }));
            y += 2.0 * SORTEN[s].halb.y + 0.002;
        }
    };
    const L: &str = "ladung_luftpalette";
    const LF: &str = "ladung_luftpalette_fass";
    const P: &str = "ladung_palette";
    const PK: &str = "ladung_palette_kanister";
    const G: &str = "ladung_kiste_gross";
    const M: &str = "ladung_kiste_mittel";
    const K: &str = "ladung_kiste_klein";
    const F: &str = "ladung_fass";
    for (k, was) in [&[L][..], &[L], &[LF], &[L], &[LF]].iter().enumerate() {
        stapel(x0 + 5.0, z0 + 5.0 + 4.2 * k as f64, was);
    }
    for (k, was) in [&[P, PK][..], &[P], &[PK, PK], &[P, P], &[PK]].iter().enumerate() {
        stapel(x0 + 4.6, z0 + 27.5 + 2.3 * k as f64, was);
    }
    for (k, was) in [&[G, G][..], &[G, M, K], &[G], &[M, M, K], &[M, K]].iter().enumerate() {
        stapel(x0 + 4.4, z0 + 40.5 + 2.2 * k as f64, was);
    }
    for (x, z) in [(0.0, 0.0), (0.0, 0.66), (0.62, 0.32), (0.64, 0.98), (0.02, 1.34), (2.4, 0.6)] {
        stapel(x0 + 4.3 + x, z0 + 52.5 + z, &[F]);
    }
    for (x, z) in [(0.0, 0.0), (0.1, 0.8), (1.0, 0.3)] {
        stapel(x0 + 4.2 + x, z0 + 56.5 + z, &[K]);
    }
    stapel(x0 + 5.0, z0 + 62.0, &["ladung_aggregat"]);
    // (the second row, room for the forklift before it)
    for (k, was) in [&[L][..], &[LF], &[L]].iter().enumerate() {
        stapel(x0 + 17.0, z0 + 5.0 + 4.2 * k as f64, was);
    }
    for (k, was) in [&[P][..], &[P, P], &[PK]].iter().enumerate() {
        stapel(x0 + 16.6, z0 + 27.5 + 2.3 * k as f64, was);
    }
    v
}

/// what holds a load
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Halt {
    /// nothing: it stands, falls, slides
    Frei,
    /// a forklift: which, where it lies in the frame of its forks
    Gabel { wer: usize, rel: Iso, gelenk: JointId },
    /// a crane's hook: which one's (kran.rs pulls at it)
    Kran { wer: usize },
    /// a plane's straps: which, where in its frame
    Flugzeug { k: usize, rel: Iso },
    /// a trailer's, by a joint, or (while a plane carries the trailer) as a part of it
    Anhaenger { k: usize, rel: Iso, gelenk: Option<JointId> },
    /// on its way out of a plane, under its canopies: fallschirm.rs moves it until it is down
    Schirm,
    /// on top of such a one: on which, where in the frame of that one's box
    Auf { n: usize, rel: Iso },
    /// lost with the plane that carried it
    Weg,
    /// (drohnenkiste.rs) in the soldier's hands; open beside the drone that came out of it (its closed model is not shown)
    Hand,
    Aufgebaut,
    /// tied down on a flat rack, or held on it while a lorry drives with it (container.rs): on which, where in its frame
    Aufsatz { n: usize, rel: Iso },
}

#[derive(Clone, Copy, Debug)]
pub struct Stueck {
    pub sorte: usize,
    pub koerper: BodyId,
    /// where it stands at the beginning (the middle of its bottom), its yaw
    pub start: (Vec3, f64),
    pub halt: Halt,
    /// the tines are in its pocket
    pub drin: bool,
    /// it came down too hard: lower than it was, nothing for tines any more
    pub platt: bool,
    /// the body's mask, not to wake it for nothing
    maske: u32,
    /// (waten.rs) how far it is full of water
    pub voll: f64,
}

/// how high a crushed one still is, as a share
pub const PLATT: f64 = 0.62;

impl Stueck {
    /// half its size as it is now
    pub fn halb(&self) -> Vec3 {
        let h = SORTEN[self.sorte].halb;
        if self.platt { Vec3::new(h.x, h.y * PLATT, h.z) } else { h }
    }
}

/// a forklift's forks as bodies on its chassis: the tines, the carriage; for which place of the arm
struct Gabelkoerper {
    wer: usize,
    zinken: BodyId,
    ruecken: BodyId,
    gelenke: [JointId; 2],
    werte: Vec<f64>,
    /// where the chassis is held while the arm works: its tyres do not give when a load is moved to the side
    steht: Option<Iso>,
}

#[derive(Default)]
pub struct Ladung {
    pub stuecke: Vec<Stueck>,
    gabeln: Vec<Gabelkoerper>,
    /// under the player's vehicle, while something low is near it: whose, the body
    schuerze: Option<(usize, BodyId)>,
}

/// what the forklift's driver has to know
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gabelstand {
    /// something to lift ahead: how far to its pocket, how much higher the forks have to go (below 0: lower), how far to the left (below 0:
    /// right), whether they point into it
    Vor { sorte: usize, weit: f64, hoch: f64, seite: f64, gerade: bool },
    /// the tines are in: how far they still have to go in before it can be lifted
    Drin { sorte: usize, fehlt: f64 },
    /// on the forks (kg); too heavy (kg)
    Traegt(f64),
    ZuSchwer(f64),
}

const FREI: u32 = EBENE_WELT | EBENE_TUER | EBENE_LEUTE | EBENE_AUTO | EBENE_PANZER | EBENE_DECK | EBENE_LADUNG | EBENE_SCHUB;
/// so much of a load's depth has to lie on the tines
const DRIN: f64 = 0.62;
/// tines that point into a pocket (the cosine of the angle between them)
const GERADE: f64 = 0.990;
/// so far beside its opening (m) a tine still finds in, the pocket's wall slides over then; the driver is told of more
pub const FINDET: f64 = 0.012;
/// how fast the forks rise by themselves before rising ground (m/s), how much air they keep over it (m)
const SCHWIMMT: f64 = 1.3;
const LUFT: f64 = 0.022;
/// how fast they sink again behind it (m/s)
const SINKT: f64 = 0.25;

fn unten(h: Vec3) -> Iso {
    Iso::at(Vec3::new(0.0, -h.y, 0.0))
}

/// the tines in the frame of a load: how far their tips are past its front (m; below 0: before it), what is wrong with where they are
#[derive(Clone, Copy, Debug)]
struct Blick {
    tief: f64,
    /// they point along the pocket
    gerade: bool,
    /// both in their openings: over its floor, under its roof; how far they are over the roof (below 0: under it)
    hoehe: bool,
    ueber: f64,
    /// how far each has to go up (+) or down to fit; how far the load would have to go along its x at each tine's tip and at the front, there
    fehlt: f64,
    seite: [(f64, Vec3); 4],
}

/// `f`: the forks' frame in the load's; `x`: the tines' middles
fn blick(s: &Stueck, g: &Gabel, f: &Iso, x: [f64; 2]) -> Option<Blick> {
    let t = SORTEN[s.sorte].tasche.filter(|_| !s.platt)?;
    let d = f.rot.rotate(Vec3::Z);
    let nach = if d.z < 0.0 { -1.0 } else { 1.0 };
    let tiefe = s.halb().z;
    let mut b = Blick { tief: f64::NEG_INFINITY, gerade: d.z.abs() > GERADE, hoehe: true, ueber: f64::NEG_INFINITY, fehlt: 0.0, seite: [(0.0, Vec3::ZERO); 4] };
    if d.z.abs() < 0.7 {
        return None;
    }
    let quer = if f.rot.rotate(Vec3::X).x < 0.0 { -1.0 } else { 1.0 };
    for (i, x) in x.into_iter().enumerate() {
        // (each has its own opening, on its side of the middle)
        let v = if x < 0.0 { -quer } else { quer };
        let (a, e) = (f.transform_point(Vec3::new(x, g.oben, g.von)), f.transform_point(Vec3::new(x, g.oben, g.bis)));
        let (sa, se) = (a.z * nach, e.z * nach);
        b.tief = b.tief.max(se + tiefe);
        // (at the front, and at the tip or the far end)
        for (n, z) in [-tiefe, clamp(se, -tiefe, tiefe)].into_iter().enumerate() {
            let q = a + (e - a) * ((z - sa) / (se - sa).max(1e-6));
            let (lo, hi) = (t.breit[0] + g.halb, t.breit[1] - g.halb);
            let w = q.x * v;
            b.seite[2 * i + n] = (if w < lo { v * (w - lo) } else if w > hi { v * (w - hi) } else { 0.0 }, q);
            let (zu_tief, zu_hoch) = (t.hoch[0] - (q.y - g.dick), q.y - t.hoch[1]);
            b.hoehe &= zu_tief < 0.006 && zu_hoch < 0.004;
            b.ueber = b.ueber.max(zu_hoch);
            if b.fehlt.abs() < zu_tief.max(zu_hoch) {
                b.fehlt = if zu_tief > zu_hoch { zu_tief } else { -zu_hoch };
            }
        }
    }
    Some(b)
}

impl Ladung {
    fn koerper(sorte: usize, ort: Vec3, gier: f64) -> RigidBody {
        let h = SORTEN[sorte].halb;
        Ladung::koerper_an(sorte, h, Iso::new(ort + Vec3::new(0.0, h.y, 0.0), Quat::from_axis_angle(Vec3::Y, gier)))
    }

    /// `h`: half its size; `wo`: its box' middle
    fn koerper_an(sorte: usize, h: Vec3, wo: Iso) -> RigidBody {
        let s = &SORTEN[sorte];
        let form = if s.rund {
            let ecken = (0..24).map(|k| {
                let (sn, cs) = physics::math::sincos((k / 2) as f64 * core::f64::consts::TAU / 12.0);
                Vec3::new(h.x * cs, if k % 2 == 0 { -h.y } else { h.y }, h.x * sn)
            });
            Shape::hull_from_points(&ecken.collect::<Vec<_>>()).unwrap_or(Shape::cuboid(h))
        } else {
            Shape::cuboid(h)
        };
        let (x, y, z) = (2.0 * h.x, 2.0 * h.y, 2.0 * h.z);
        let k = s.masse / 12.0;
        let m = MassProps::new(s.masse, Vec3::new(0.0, (s.schwer - 0.5) * y, 0.0), physics::Mat3::diagonal(Vec3::new(k * (y * y + z * z), k * (x * x + z * z), k * (x * x + y * y))));
        RigidBody::dynamic(form, wo)
            .with_mass(m)
            .with_friction(0.6)
            // (nothing brakes it along its way: under its canopies it comes down where the pilot was told)
            .with_damping(0.0, 0.15)
            .with_rolling_resistance(if s.rund { 0.02 } else { 0.0 })
            .with_layers(EBENE_LADUNG, FREI | EBENE_ZINKEN)
    }

    /// another one, at rest: the middle of its bottom, its yaw
    pub fn dazu(&mut self, sim: &mut Simulation, sorte: usize, ort: Vec3, gier: f64) {
        if let Ok(koerper) = sim.add(Ladung::koerper(sorte, ort, gier)) {
            self.stuecke.push(Stueck { sorte, koerper, start: (ort, gier), halt: Halt::Frei, drin: false, platt: false, maske: FREI | EBENE_ZINKEN, voll: 0.0 });
        }
    }

    /// all back to where they were, but what `bleibt` says
    pub(crate) fn hinstellen(&mut self, sim: &mut Simulation, bleibt: impl Fn(&Stueck) -> bool) {
        self.gabeln_weg(sim);
        for s in self.stuecke.iter_mut().filter(|s| !bleibt(s)) {
            sim.remove(s.koerper);
            if let Ok(k) = sim.add(Ladung::koerper(s.sorte, s.start.0, s.start.1)) {
                *s = Stueck { koerper: k, halt: Halt::Frei, drin: false, platt: false, maske: FREI | EBENE_ZINKEN, voll: 0.0, ..*s };
            }
        }
    }

    /// the forks' bodies out of the world (their forklift is put somewhere else)
    fn gabeln_weg(&mut self, sim: &mut Simulation) {
        for g in self.gabeln.drain(..) {
            sim.remove(g.zinken);
            sim.remove(g.ruecken);
        }
        if let Some((_, k)) = self.schuerze.take() {
            sim.remove(k);
        }
    }

    /// what a forklift carries on its joints
    pub fn auf_der_gabel(&self, wer: usize) -> impl Iterator<Item = &Stueck> + '_ {
        self.stuecke.iter().filter(move |s| matches!(s.halt, Halt::Gabel { wer: w, .. } if w == wer))
    }

    /// how heavy the body is, where it is one of these
    pub fn masse(&self, koerper: BodyId) -> Option<f64> {
        self.stuecke.iter().find(|s| s.koerper == koerper && s.halt != Halt::Weg).map(|s| SORTEN[s.sorte].masse)
    }

    /// where they are, for the picture: the middle of the bottom; None: lost
    pub fn lagen(&self, sim: &Simulation) -> Vec<Option<Iso>> {
        self.stuecke.iter().map(|s| sim.iso(s.koerper).filter(|_| !matches!(s.halt, Halt::Weg | Halt::Aufgebaut)).map(|i| i.mul(&unten(s.halb())))).collect()
    }

    fn maske(&mut self, sim: &mut Simulation, n: usize, maske: u32) {
        let s = &mut self.stuecke[n];
        if s.maske != maske {
            s.maske = maske;
            sim.set_layers(s.koerper, EBENE_LADUNG, maske);
        }
    }

    /// free again, where it is
    pub(crate) fn frei(&mut self, sim: &mut Simulation, n: usize) {
        let s = &mut self.stuecke[n];
        match s.halt {
            Halt::Gabel { gelenk, .. } | Halt::Anhaenger { gelenk: Some(gelenk), .. } => {
                sim.remove_joint(gelenk);
            }
            Halt::Flugzeug { .. } | Halt::Anhaenger { .. } | Halt::Aufsatz { .. } | Halt::Hand | Halt::Aufgebaut => {
                sim.set_gravity_scale(s.koerper, 1.0);
            }
            _ => {}
        }
        s.halt = Halt::Frei;
        self.maske(sim, n, FREI | EBENE_ZINKEN);
    }

    /// on a crane's hook: a body as before, only no forks take it
    pub(crate) fn an_den_kran(&mut self, n: usize, wer: usize) {
        (self.stuecke[n].halt, self.stuecke[n].drin) = (Halt::Kran { wer }, false);
    }

    /// a part of something else: it follows, nothing pushes it
    pub(crate) fn mit(&mut self, sim: &mut Simulation, n: usize, halt: Halt) {
        let k = self.stuecke[n].koerper;
        (self.stuecke[n].halt, self.stuecke[n].drin) = (halt, false);
        sim.set_gravity_scale(k, 0.0);
        sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
        self.maske(sim, n, 0);
        // (what he carries is nowhere in anybody's way, least of all in his own: it would push him back at every step)
        if halt == Halt::Hand {
            sim.set_layers(k, 0, 0);
        }
    }

    /// what stands on this one, on that, and so on
    pub(crate) fn darauf(&self, sim: &Simulation, n: usize) -> Vec<usize> {
        let mut alle = alloc::vec![n];
        let mut i = 0;
        while i < alle.len() {
            let a = &self.stuecke[alle[i]];
            let ha = a.halb();
            if let Some(ia) = sim.iso(a.koerper) {
                for (m, s) in self.stuecke.iter().enumerate().filter(|(_, s)| s.halt == Halt::Frei) {
                    let Some(b) = sim.iso(s.koerper) else { continue };
                    let q = ia.inverse_transform_point(b.transform_point(Vec3::new(0.0, -s.halb().y, 0.0)));
                    if (q.y - ha.y).abs() < 0.05 && q.x.abs() < ha.x && q.z.abs() < ha.z && !alle.contains(&m) {
                        alle.push(m);
                    }
                }
            }
            i += 1;
        }
        alle.remove(0);
        alle
    }
}

// ---- on a flat rack (container.rs)

impl Ladung {
    /// whether it lies on (or in) what is at `lage`, or hangs over its edge
    fn liegt_auf(&self, sim: &Simulation, s: &Stueck, lage: &Iso, art: &crate::container::Sorte) -> bool {
        sim.iso(s.koerper).is_some_and(|i| {
            let q = lage.inverse_transform_point(i.pos);
            q.y > art.boden - 0.05 && q.y < 4.0 && q.x.abs() < art.raum[0] + 0.35 && q.z > art.raum[2] - 0.45 && q.z < art.raum[3] + 0.1
        })
    }

    /// what is on load `n`: its weight (kg), how high it reaches in that one's frame
    pub fn auf_dem_aufsatz(&self, sim: &Simulation, n: usize, lage: &Iso, art: &crate::container::Sorte) -> (f64, f64) {
        let (mut m, mut hoch) = (0.0, 0.0f64);
        if art.tueren {
            return (m, hoch);
        }
        for s in &self.stuecke {
            let q = match s.halt {
                Halt::Aufsatz { n: w, rel } if w == n => rel,
                Halt::Frei if self.liegt_auf(sim, s, lage, art) => match sim.iso(s.koerper) {
                    Some(i) => lage.inv_mul(&i),
                    None => continue,
                },
                _ => continue,
            };
            m += SORTEN[s.sorte].masse;
            hoch = hoch.max(q.pos.y + ausmass(q.rot, s.halb()).y);
        }
        (m, hoch)
    }

    /// the bodies that belong to load `n`: tied down on it, or free on it
    pub(crate) fn koerper_auf(&self, sim: &Simulation, n: usize, lage: &Iso, art: &crate::container::Sorte) -> Vec<BodyId> {
        let dran = |s: &&Stueck| matches!(s.halt, Halt::Aufsatz { n: w, .. } if w == n) || !art.tueren && s.halt == Halt::Frei && self.liegt_auf(sim, s, lage, art);
        self.stuecke.iter().filter(dran).map(|s| s.koerper).collect()
    }

    /// all that is free on it is tied down
    pub(crate) fn auf_den_aufsatz(&mut self, sim: &mut Simulation, n: usize, lage: &Iso, art: &crate::container::Sorte) {
        if art.tueren {
            return;
        }
        for i in 0..self.stuecke.len() {
            let s = &self.stuecke[i];
            if s.halt == Halt::Frei && self.liegt_auf(sim, s, lage, art) {
                if let Some(o) = sim.iso(s.koerper) {
                    self.mit(sim, i, Halt::Aufsatz { n, rel: lage.inv_mul(&o) });
                }
            }
        }
    }

    /// ... and free again
    pub(crate) fn vom_aufsatz(&mut self, sim: &mut Simulation, n: usize) {
        for i in 0..self.stuecke.len() {
            if matches!(self.stuecke[i].halt, Halt::Aufsatz { n: w, .. } if w == n) {
                self.frei(sim, i);
            }
        }
    }

    /// what lies loose on it feels that it moves
    pub(crate) fn wecken(&self, sim: &mut Simulation, lage: &Iso, art: &crate::container::Sorte) {
        for s in self.stuecke.iter().filter(|s| s.halt == Halt::Frei) {
            if self.liegt_auf(sim, s, lage, art) {
                sim.wake(s.koerper);
            }
        }
    }
}

impl Gefecht {
    /// (aufsatz_speicher.rs) all that is on a rack: which, of what kind, on which one it is tied down, where
    pub(crate) fn auf_pritschen(&self, sim: &Simulation) -> Vec<(usize, usize, Option<usize>, Iso)> {
        let mut v = Vec::new();
        for (i, s) in self.ladung.stuecke.iter().enumerate() {
            let auf = match s.halt {
                Halt::Aufsatz { n, .. } => Some(n),
                Halt::Frei if self.aufsaetze.alle.iter().any(|a| !a.art().tueren && self.ladung.liegt_auf(sim, s, &a.lage, a.art())) => None,
                _ => continue,
            };
            if let Some(l) = sim.iso(s.koerper) {
                v.push((i, s.sorte, auf, l));
            }
        }
        v
    }

    /// one of them out of a save, unless it is another one now
    pub(crate) fn last_wieder_da(&mut self, sim: &mut Simulation, i: usize, sorte: usize, auf: Option<usize>, l: Iso) {
        if self.ladung.stuecke.get(i).is_none_or(|s| s.sorte != sorte || !matches!(s.halt, Halt::Frei | Halt::Aufsatz { .. })) {
            return;
        }
        let k = self.ladung.stuecke[i].koerper;
        sim.set_iso(k, l);
        sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
        if let Some(n) = auf {
            let rel = self.aufsaetze.alle[n].lage.inv_mul(&l);
            self.ladung.mit(sim, i, Halt::Aufsatz { n, rel });
        }
    }

    pub(crate) fn lasten_los(&mut self, sim: &mut Simulation, n: usize) {
        self.ladung.vom_aufsatz(sim, n);
    }
}

// ---- out of a plane in the air (fallschirm.rs)

impl Ladung {
    /// what stands tied down in plane `k`: each with the one it stands on, on the floor or on one another (itself: on the floor)
    fn stapel(&self, k: usize) -> Vec<(usize, usize)> {
        let alle: Vec<(usize, Iso, Vec3)> = self.stuecke.iter().enumerate().filter_map(|(n, s)| match s.halt {
            Halt::Flugzeug { k: w, rel } if w == k => Some((n, rel, ausmass(rel.rot, s.halb()))),
            _ => None,
        }).collect();
        // (right under it, of several the one its middle is nearest to)
        let traegt = |i: usize| {
            let (_, b, hb) = &alle[i];
            let ueber = |(j, (_, a, ha)): (usize, &(usize, Iso, Vec3))| {
                let d = b.pos - a.pos;
                let an = i != j && (d.y - ha.y - hb.y).abs() < 0.06 && d.x.abs() < ha.x + hb.x - 0.02 && d.z.abs() < ha.z + hb.z - 0.02;
                an.then_some((d.x * d.x + d.z * d.z, j))
            };
            alle.iter().enumerate().filter_map(ueber).min_by(|x, y| x.0.total_cmp(&y.0)).map(|x| x.1)
        };
        (0..alle.len()).map(|i| {
            let mut j = i;
            while let Some(u) = traegt(j).filter(|&u| alle[u].1.pos.y < alle[j].1.pos.y) {
                j = u;
            }
            (alle[i].0, alle[j].0)
        }).collect()
    }

    /// it stands on the floor of the hold it is tied down in, not on a vehicle in there
    fn am_boden(&self, n: usize, boden: f64) -> bool {
        let s = &self.stuecke[n];
        matches!(s.halt, Halt::Flugzeug { rel, .. } if rel.pos.y - ausmass(rel.rot, s.halb()).y < boden + 0.12)
    }

    /// the loads in plane `k` with its floor so high: each that stands on that, with all that stands on it (which: its number in `stuecke`)
    pub(crate) fn verzurrt(&self, k: usize, boden: f64) -> Vec<Verzurrt> {
        let stapel = self.stapel(k);
        stapel.iter().filter(|(n, u)| n == u && self.am_boden(*n, boden)).filter_map(|&(n, _)| {
            let s = &self.stuecke[n];
            let Halt::Flugzeug { rel, .. } = s.halt else { return None };
            let mut halb = s.halb();
            let hoch = halb.y;
            let (mut masse, mut schulter, breit) = (0.0, halb.y, halb.x);
            for m in stapel.iter().filter(|(_, u)| *u == n).map(|(m, _)| &self.stuecke[*m]) {
                let Halt::Flugzeug { rel: r, .. } = m.halt else { continue };
                let (q, h) = (rel.inv_mul(&r), m.halb());
                let h = ausmass(q.rot, h);
                if q.pos.x.abs() + h.x > breit - 0.10 {
                    schulter = f64::max(schulter, q.pos.y + h.y);
                }
                halb = Vec3::new(halb.x.max(q.pos.x.abs() + h.x), halb.y.max(q.pos.y + h.y), halb.z.max(q.pos.z.abs() + h.z));
                masse += SORTEN[m.sorte].masse;
            }
            Some(Verzurrt { wer: Wer::Stueck(n as u32), ladung: Last { koerper: s.koerper, masse, halb, hoch, schulter, plattform: false, ebenen: (EBENE_LADUNG, FREI | EBENE_ZINKEN) }, rel })
        }).collect()
    }

    /// what else stands on it on its way
    pub fn darauf_nr(&self, n: usize) -> usize {
        let k = match self.stuecke[n].halt {
            Halt::Flugzeug { k, .. } => return self.stapel(k).iter().filter(|x| x.1 == n && x.0 != n).count(),
            _ => n,
        };
        self.stuecke.iter().filter(|s| matches!(s.halt, Halt::Auf { n, .. } if n == k)).count()
    }

    /// one leaves the hold, what stands on it with it
    pub(crate) fn los(&mut self, n: usize) {
        let Halt::Flugzeug { k, rel } = self.stuecke[n].halt else { return };
        for (m, _) in self.stapel(k).into_iter().filter(|x| x.1 == n && x.0 != n) {
            if let Halt::Flugzeug { rel: r, .. } = self.stuecke[m].halt {
                self.stuecke[m].halt = Halt::Auf { n, rel: rel.inv_mul(&r) };
            }
        }
        self.stuecke[n].halt = Halt::Schirm;
    }

    /// it is down, and what stands on it: free where they are; crushed, if it was too hard (what stood on it falls off)
    pub(crate) fn gelandet(&mut self, sim: &mut Simulation, n: usize, heil: bool) {
        for m in 0..self.stuecke.len() {
            if m != n && !matches!(self.stuecke[m].halt, Halt::Auf { n: u, .. } if u == n) {
                continue;
            }
            self.stuecke[m].halt = Halt::Frei;
            if !heil {
                self.zerdruecken(sim, m, m != n);
            }
            let s = &mut self.stuecke[m];
            s.maske = FREI | EBENE_ZINKEN;
            sim.set_layers(s.koerper, EBENE_LADUNG, s.maske);
            sim.set_gravity_scale(s.koerper, 1.0);
        }
    }

    /// lower than it was, `weg`: thrown off to a side, each to another
    fn zerdruecken(&mut self, sim: &mut Simulation, n: usize, weg: bool) {
        let s = &mut self.stuecke[n];
        let (Some(o), Some((v, w))) = (sim.iso(s.koerper), sim.velocity(s.koerper)) else { return };
        let boden = o.mul(&unten(s.halb()));
        s.platt = true;
        let h = s.halb();
        let (sn, cs) = physics::math::sincos(2.4 * n as f64);
        let (v, w) = if weg { (Vec3::new(2.6 * sn, 1.2, 2.6 * cs), Vec3::new(1.8 * cs, 0.0, -1.8 * sn)) } else { (v, w) };
        sim.remove(s.koerper);
        if let Ok(k) = sim.add(Ladung::koerper_an(s.sorte, h, boden.mul(&Iso::at(Vec3::new(0.0, h.y, 0.0)))).with_velocity(v).with_angular_velocity(w)) {
            s.koerper = k;
        }
    }
}

impl Gefecht {
    /// a vehicle came down: what stood on it is free; what a trailer has lashed on its bed is only if it was too hard
    pub(crate) fn abladen(&mut self, sim: &mut Simulation, k: usize, heil: bool) {
        let bleibt = heil && self.panzer[k].bau.bett().is_some();
        for n in 0..self.ladung.stuecke.len() {
            if !bleibt && matches!(self.ladung.stuecke[n].halt, Halt::Anhaenger { k: w, .. } if w == k) {
                self.ladung.gelandet(sim, n, heil);
            }
        }
    }

    /// what stands on vehicle `i` that is tied down in plane `k`: which, where in its frame
    pub(crate) fn auf_fahrzeug(&self, k: usize, i: usize) -> Vec<(usize, Iso)> {
        let (Some(raum), Some((w, wo))) = (self.panzer[k].laderaum(), self.panzer[i].fracht) else { return Vec::new() };
        let b = &self.panzer[i].bau;
        // (that is its body's place, its frame is below that)
        let wo = wo.mul(&Iso::at(-b.mitte));
        self.ladung.stapel(k).into_iter().filter(|&(_, u)| w == k && !self.ladung.am_boden(u, raum.boden)).filter_map(|(n, u)| {
            let (Halt::Flugzeug { rel, .. }, Halt::Flugzeug { rel: unten, .. }) = (self.ladung.stuecke[n].halt, self.ladung.stuecke[u].halt) else { return None };
            let q = wo.inverse_transform_point(unten.pos) - b.mitte;
            (q.x.abs() < b.halb.x + 0.3 && q.z.abs() < b.halb.z + 0.3).then(|| (n, wo.inv_mul(&rel)))
        }).collect()
    }

    /// vehicle `i` leaves plane `k`, what stands on it with it
    pub(crate) fn mitnehmen(&mut self, i: usize) {
        let Some((k, _)) = self.panzer[i].fracht else { return };
        for (n, rel) in self.auf_fahrzeug(k, i) {
            self.ladung.stuecke[n].halt = Halt::Anhaenger { k: i, rel, gelenk: None };
        }
    }

    /// load `n` stands tied down in plane `k` at once, the middle of its bottom there in the plane's frame, its yaw (for what begins in the air)
    pub fn verzurren_ladung(&mut self, sim: &mut Simulation, n: usize, k: usize, ort: Vec3, gier: f64) {
        let s = &self.ladung.stuecke[n];
        let rel = Iso::new(ort + Vec3::new(0.0, s.halb().y, 0.0), Quat::from_axis_angle(Vec3::Y, gier));
        self.panzer[k].zuladung += SORTEN[s.sorte].masse;
        self.ladung.mit(sim, n, Halt::Flugzeug { k, rel });
    }
}

/// half of what a box covers along each axis of a frame it is turned in
fn ausmass(rot: Quat, h: Vec3) -> Vec3 {
    let (x, y, z) = (rot.rotate(Vec3::X * h.x), rot.rotate(Vec3::Y * h.y), rot.rotate(Vec3::Z * h.z));
    Vec3::new(x.x.abs() + y.x.abs() + z.x.abs(), x.y.abs() + y.y.abs() + z.y.abs(), x.z.abs() + y.z.abs() + z.z.abs())
}

/// where a load is against a hold
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ort {
    Draussen,
    /// on a ramp, across the hinge, too close to a wall
    Halb,
    Drin,
}

impl Panzer {
    /// the forks' frame against the vehicle, the tines' middles in it
    fn gabel_lage(&self, g: &Gabel) -> (Iso, [f64; 2]) {
        let b = &self.bau;
        let x = g.zinken.map(|k| b.gelenke[k].ort.x + b.gelenke[k].achse.x * self.gelenke.get(k).copied().unwrap_or(0.0));
        (gelenk_iso(b, &Iso::IDENTITY, self.turm, self.rohr, &self.gelenke, g.an), x)
    }

    /// how high its forks are over their lower stop (m)
    fn gabel_hoch(&self, g: &Gabel) -> f64 {
        let b = &self.bau.gelenke;
        // (the inner mast goes half the way)
        let stufen = 1.0 + b.iter().filter(|x| x.wie == Some(g.hub)).count() as f64;
        (self.gelenke[g.hub] - b[g.hub].von) * stufen
    }

    /// the forks up or down by so much (m), the mast with them
    fn heben(&mut self, um: f64) {
        let b = self.bau.clone();
        let Some(g) = &b.gabel else { return };
        let x = &b.gelenke[g.hub];
        let stufen = 1.0 + b.gelenke.iter().filter(|x| x.wie == Some(g.hub)).count() as f64;
        self.gelenke[g.hub] = clamp(self.gelenke[g.hub] + um / stufen, x.von, x.bis);
        for (k, x) in b.gelenke.iter().enumerate() {
            if let Some(w) = x.wie {
                self.gelenke[k] = self.gelenke[w];
            }
        }
    }

    /// what it weighs with what lies on its bed
    pub fn gewicht(&self) -> f64 {
        self.bau.w.masse + self.beladen
    }
}

/// what a load may touch of a lorry whose bed is open (middle, half the size): the floor first
fn bettteile(b: &Bauart, f: &Lkwbett) -> Vec<(Vec3, Vec3)> {
    let ([boden, von, bis, halb], m, h) = (f.bett, b.mitte, b.halb);
    let kasten = |x: [f64; 2], y: [f64; 2], z: [f64; 2]| (Vec3::new(0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1]), 0.5 * (z[0] + z[1])), Vec3::new(0.5 * (x[1] - x[0]), 0.5 * (y[1] - y[0]), 0.5 * (z[1] - z[0])));
    let (hinten, vorn, unten, oben) = (m.z - h.z, m.z + h.z, m.y - h.y, m.y + h.y);
    let mut v = alloc::vec![
        kasten([0.04 - h.x, h.x - 0.04], [boden - 0.178, boden + 0.002], [von, bis]),
        kasten([-h.x, h.x], [unten, boden - 0.18], [hinten, vorn]),
        kasten([-h.x, h.x], [boden - 0.18, oben], [f.frei, vorn]),
    ];
    for s in [1.0, -1.0] {
        let seite = |a: f64, b: f64| if s > 0.0 { [a, b] } else { [-b, -a] };
        if f.schiene > 0.0 {
            v.push(kasten(seite(h.x - 0.16, h.x), [f.schiene - 0.03, f.schiene], [hinten, f.frei]));
        }
        if halb < 1.0 {
            v.push(kasten(seite(halb, h.x - 0.04), [boden, boden + 0.42], [von, f.frei]));
        }
    }
    v
}

impl Gefecht {
    /// before the physics' step
    pub(crate) fn laden(&mut self, sim: &mut Simulation, drin: bool) {
        if self.ladung.stuecke.is_empty() {
            return;
        }
        for i in 0..self.panzer.len() {
            if self.panzer[i].bau.gabel.is_some() {
                self.gabeln(sim, i, drin && i == self.mein);
            }
        }
        self.zurren(sim);
        self.pritschen(sim);
        self.ladeflaechen(sim);
        self.schuerze(sim, drin);
        // (whatever went through the ground after all is back at its place)
        let n = (self.uhr % 256) as usize;
        for k in (n..self.ladung.stuecke.len()).step_by(256) {
            let s = self.ladung.stuecke[k];
            if s.halt == Halt::Frei && sim.iso(s.koerper).is_some_and(|i| i.pos.y < s.start.0.y - 60.0) {
                let h = s.halb().y;
                sim.set_iso(s.koerper, Iso::new(s.start.0 + Vec3::new(0.0, h + 0.05, 0.0), Quat::from_axis_angle(Vec3::Y, s.start.1)));
                sim.set_velocity(s.koerper, Vec3::ZERO, Vec3::ZERO);
            }
        }
    }

    /// one forklift's forks and what they do to the loads near them
    fn gabeln(&mut self, sim: &mut Simulation, i: usize, faehrt: bool) {
        let b = self.panzer[i].bau.clone();
        let Some(g) = &b.gabel else { return };
        let l = self.panzer[i].lage(sim);
        let (fl, x) = self.panzer[i].gabel_lage(g);
        let f = l.mul(&fl);
        let weg = self.panzer[i].zerstoert() || self.panzer[i].fracht.is_some();
        let nah: Vec<usize> = (0..self.ladung.stuecke.len()).filter(|&n| {
            let s = &self.ladung.stuecke[n];
            s.halt != Halt::Weg && sim.iso(s.koerper).is_some_and(|o| (o.pos - f.pos).length() < 7.0)
        }).collect();
        self.panzer[i].traegt_nicht = false;
        let k = self.ladung.gabeln.iter().position(|x| x.wer == i);
        if weg || nah.is_empty() {
            if !weg {
                self.vor_der_gabel(sim, i, g, &l, &fl, x, faehrt);
            }
            for n in 0..self.ladung.stuecke.len() {
                if matches!(self.ladung.stuecke[n].halt, Halt::Gabel { wer, .. } if wer == i) {
                    self.ladung.frei(sim, n);
                }
            }
            if let Some(k) = k {
                let a = self.ladung.gabeln.swap_remove(k);
                sim.remove(a.zinken);
                sim.remove(a.ruecken);
            }
            return;
        }
        let werte = self.panzer[i].gelenke.clone();
        // ---- did they rise or sink since the last tick (at the load's middle), did anything of the arm move
        let mitte = Vec3::new(0.0, g.oben, g.weit + g.von);
        let vorher = k.map(|k| gelenk_iso(&b, &Iso::IDENTITY, 0.0, 0.0, &self.ladung.gabeln[k].werte, g.an));
        let hub = vorher.map_or(0.0, |v| fl.transform_point(mitte).y - v.transform_point(mitte).y);
        let bewegt = vorher.is_none_or(|v| v != fl) || k.is_some_and(|k| self.ladung.gabeln[k].werte != werte);
        self.gabelkoerper(sim, i, g, &fl, x, &werte, bewegt);
        if let Some(k) = self.ladung.gabeln.iter_mut().find(|x| x.wer == i) {
            let steht = self.panzer[i].arbeitet && self.panzer[i].tempo(sim).abs() < 0.05;
            k.steht = if steht { k.steht.or(sim.iso(self.panzer[i].koerper)) } else { None };
        }
        // ---- what is on them: along with the mast, or down onto whatever comes under it
        let mut getragen: Vec<usize> = Vec::new();
        for &n in &nah {
            let s = self.ladung.stuecke[n];
            let Halt::Gabel { wer, rel, gelenk } = s.halt else { continue };
            if wer != i {
                continue;
            }
            if hub < -1e-7 && self.steht_auf(sim, n) {
                self.ladung.frei(sim, n);
                self.ladung.maske(sim, n, FREI);
                continue;
            }
            getragen.push(n);
            if bewegt {
                sim.remove_joint(gelenk);
                if let Some(gelenk) = self.fest(sim, i, s.koerper, &fl.mul(&rel)) {
                    self.ladung.stuecke[n].halt = Halt::Gabel { wer, rel, gelenk };
                }
            }
        }
        // ---- the pockets
        let (mut halt, mut neu, mut ueber) = (false, Vec::new(), f64::NEG_INFINITY);
        for &n in &nah {
            let s = self.ladung.stuecke[n];
            if s.halt != Halt::Frei {
                continue;
            }
            let so = &SORTEN[s.sorte];
            let Some(o) = sim.iso(s.koerper) else { continue };
            let u = o.mul(&unten(s.halb()));
            let bl = blick(&s, g, &u.inv_mul(&f), x);
            let passt = bl.is_some_and(|b| b.gerade && b.hoehe && b.seite.iter().all(|s| s.0.abs() <= FINDET));
            let mut drin = s.drin;
            match bl {
                Some(b) if b.tief > 0.0 => drin |= passt && b.tief < 0.5,
                _ => drin = false,
            }
            self.ladung.stuecke[n].drin = drin;
            self.ladung.maske(sim, n, if drin || passt && bl.is_some_and(|b| b.tief > -1.5) { FREI } else { FREI | EBENE_ZINKEN });
            let Some(bl) = bl.filter(|_| drin) else { continue };
            // ---- the tines at the pocket's walls: they push it to the side, it pushes back
            let quer = u.rot.rotate(Vec3::X);
            let v = |sim: &Simulation, id: BodyId, p: Vec3| sim.velocity_at(id, p).unwrap_or(Vec3::ZERO).dot(quer);
            for (e, q) in bl.seite.into_iter().filter(|s| s.0.abs() > 0.002) {
                let p = u.transform_point(q);
                let soll = clamp(8.0 * e, -0.8, 0.8);
                let fehlt = soll - (v(sim, s.koerper, p) - v(sim, self.panzer[i].koerper, p));
                if fehlt * e > 0.0 {
                    let j = clamp(0.35 * so.masse * fehlt, -30_000.0 * DT, 30_000.0 * DT);
                    sim.apply_impulse(s.koerper, quer * j, p);
                    sim.apply_impulse(self.panzer[i].koerper, quer * -j, p);
                }
            }
            // ---- at its roof
            if bl.ueber > -0.003 {
                ueber = ueber.max(bl.ueber);
                if bl.tief < 2.0 * so.halb.z * DRIN {
                    halt = true;
                } else {
                    neu.push(n);
                }
            }
        }
        // ---- taken up together, if they are not too heavy; the hydraulics give way before the back wheels do
        if !neu.is_empty() || halt {
            let last = |n: usize| {
                let s = &self.ladung.stuecke[n];
                let m = SORTEN[s.sorte].masse;
                (m, m * sim.iso(s.koerper).map_or(0.0, |o| (f.inverse_transform_point(o.pos).z - g.von).max(0.3)))
            };
            let mut summe = (0.0, 0.0);
            for &n in getragen.iter().chain(&neu) {
                for m in core::iter::once(n).chain(self.ladung.darauf(sim, n)) {
                    let (a, c) = last(m);
                    summe = (summe.0 + a, summe.1 + c);
                }
            }
            if halt || summe.0 > g.traegt * 1.02 || summe.1 > g.traegt * g.weit * 1.02 {
                self.panzer[i].traegt_nicht = true;
                if !halt && hub > 1e-7 {
                    self.ansage = Some("Zu schwer für die Gabel.");
                }
                // (they stay at the roof)
                self.panzer[i].heben(-(ueber + 0.002).max(0.0));
            } else if hub > 1e-7 {
                for n in neu {
                    let k = self.ladung.stuecke[n].koerper;
                    let Some(o) = sim.iso(k) else { continue };
                    let rel = f.inv_mul(&o);
                    if let Some(gelenk) = self.fest(sim, i, k, &fl.mul(&rel)) {
                        self.ladung.stuecke[n].halt = Halt::Gabel { wer: i, rel, gelenk };
                        self.ladung.maske(sim, n, FREI & !EBENE_SCHUB);
                    }
                }
            }
        }
        self.vor_der_gabel(sim, i, g, &l, &fl, x, faehrt);
    }

    /// a load's body fixed at a place of a vehicle's frame (where its box' middle goes)
    fn fest(&self, sim: &mut Simulation, i: usize, koerper: BodyId, wo: &Iso) -> Option<JointId> {
        let p = &self.panzer[i];
        sim.add_joint_local(Joint { a: p.koerper, b: koerper, frame_a: Iso::at(-p.bau.mitte).mul(wo), frame_b: Iso::IDENTITY, kind: JointKind::Fixed, collide_connected: false, user: 0 }).ok()
    }

    /// whether something is right under a load
    fn steht_auf(&self, sim: &Simulation, n: usize) -> bool {
        let s = &self.ladung.stuecke[n];
        let Some(o) = sim.iso(s.koerper) else { return false };
        let mut c = Vec::new();
        let f = Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_DECK | EBENE_LADUNG | EBENE_PANZER | EBENE_AUTO).excluding(s.koerper);
        sim.world().contacts(&Shape::cuboid(s.halb()), &o, 0.012, &f, &mut c);
        c.iter().any(|(id, c)| c.normal.y > 0.6 && !self.ladung.stuecke.iter().any(|s| s.koerper == *id && matches!(s.halt, Halt::Gabel { .. })))
    }

    /// the tines and the carriage as bodies on the chassis, where the arm is now
    #[allow(clippy::too_many_arguments)]
    fn gabelkoerper(&mut self, sim: &mut Simulation, i: usize, g: &Gabel, fl: &Iso, x: [f64; 2], werte: &[f64], bewegt: bool) {
        let p = &self.panzer[i];
        let (chassis, zu) = (p.koerper, Iso::at(-p.bau.mitte));
        let l = p.lage(sim);
        let breite = x[0].max(x[1]) + g.halb;
        let orte = [Iso::at(Vec3::new(0.0, g.oben - 0.5 * g.dick, 0.5 * (g.von + g.bis))), Iso::at(Vec3::new(0.0, g.oben + 0.56, g.von - 0.07))];
        let k = self.ladung.gabeln.iter().position(|x| x.wer == i);
        let gespreizt = k.is_some_and(|k| g.zinken.iter().any(|&z| self.ladung.gabeln[k].werte.get(z) != werte.get(z)));
        if let Some(k) = k.filter(|_| gespreizt) {
            // (the tines set apart: a wider plate)
            let a = self.ladung.gabeln.swap_remove(k);
            sim.remove(a.zinken);
            sim.remove(a.ruecken);
        }
        let k = if gespreizt { None } else { k };
        let gelenk = |sim: &mut Simulation, koerper: BodyId, o: &Iso| sim.add_joint_local(Joint { a: chassis, b: koerper, frame_a: zu.mul(fl).mul(o), frame_b: Iso::IDENTITY, kind: JointKind::Fixed, collide_connected: false, user: 0 });
        match k {
            Some(k) if bewegt => {
                for (n, o) in orte.iter().enumerate() {
                    let (id, alt) = (if n == 0 { self.ladung.gabeln[k].zinken } else { self.ladung.gabeln[k].ruecken }, self.ladung.gabeln[k].gelenke[n]);
                    sim.remove_joint(alt);
                    if let Ok(j) = gelenk(sim, id, o) {
                        self.ladung.gabeln[k].gelenke[n] = j;
                    }
                }
                self.ladung.gabeln[k].werte.clear();
                self.ladung.gabeln[k].werte.extend_from_slice(werte);
            }
            Some(_) => {}
            None => {
                let v = sim.velocity(chassis).map_or(Vec3::ZERO, |v| v.0);
                let mut koerper = |h: Vec3, o: &Iso, ebene: u32, maske: u32| {
                    let r = RigidBody::dynamic(Shape::cuboid(h), l.mul(fl).mul(o)).with_velocity(v).with_friction(0.25).with_gravity_scale(0.0)
                        .with_mass(MassProps::new(420.0, Vec3::ZERO, physics::Mat3::diagonal(Vec3::new(160.0, 190.0, 160.0)))).with_layers(ebene, maske);
                    let id = sim.add(r).ok()?;
                    Some((id, gelenk(sim, id, o).ok()?))
                };
                let a = koerper(Vec3::new(breite, 0.5 * g.dick, 0.5 * (g.bis - g.von)), &orte[0], EBENE_ZINKEN, EBENE_LADUNG | EBENE_PANZER | EBENE_AUTO);
                let c = koerper(Vec3::new(0.62, 0.60, 0.07), &orte[1], EBENE_SCHUB, EBENE_LADUNG);
                if let (Some(a), Some(c)) = (a, c) {
                    self.ladung.gabeln.push(Gabelkoerper { wer: i, zinken: a.0, ruecken: c.0, gelenke: [a.1, c.1], werte: werte.to_vec(), steht: None });
                }
            }
        }
    }

    /// what the driver would see to: the forks rise where the ground rises before them, he stops before what tines or mast would run into, the mast
    /// stops under a roof
    #[allow(clippy::too_many_arguments)]
    fn vor_der_gabel(&mut self, sim: &Simulation, i: usize, g: &Gabel, l: &Iso, fl: &Iso, x: [f64; 2], faehrt: bool) {
        let f = l.mul(fl);
        let up = l.rot.rotate(Vec3::Y);
        let boden = Filter::mask(EBENE_WELT | EBENE_DECK | EBENE_TUER);
        // ---- the mast's head under a roof
        let kopf = {
            let p = &self.panzer[i];
            let b = &p.bau;
            let k = b.gelenke.iter().position(|x| x.wie == Some(g.hub)).unwrap_or(g.hub);
            gelenk_iso(b, l, p.turm, p.rohr, &p.gelenke, k).transform_point(Vec3::new(0.0, g.kopf, 0.0))
        };
        if sim.world().ray_cast(kopf - up * 0.2, up, 0.27, &boden).is_some() {
            self.panzer[i].traegt_nicht = true;
        }
        if self.panzer[i].arbeitet {
            self.panzer[i].gehoben = 0.0;
        }
        if !faehrt || self.panzer[i].arbeitet {
            return;
        }
        // ---- the ground under the tines' tips and under what they carry
        let mut punkte: Vec<Vec3> = x.iter().flat_map(|&x| [g.bis, 0.5 * (g.bis + g.von)].map(|z| f.transform_point(Vec3::new(x, g.oben - g.dick, z)))).collect();
        for s in self.ladung.auf_der_gabel(i) {
            let h = s.halb();
            if let Some(o) = sim.iso(s.koerper) {
                punkte.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (0.0, -1.0), (0.0, 1.0)].map(|(a, c)| o.transform_point(Vec3::new(a * h.x, -h.y, c * h.z))));
            }
        }
        let v = self.panzer[i].tempo(sim);
        if v.abs() > 0.05 {
            let fehlt = punkte.iter().filter_map(|q| {
                let (_, h) = sim.world().ray_cast(*q + Vec3::Y * 0.6, -Vec3::Y, 1.2, &boden)?;
                (h.normal.y > 0.6).then_some(0.6 + LUFT - h.t)
            }).fold(f64::NEG_INFINITY, f64::max);
            let p = &mut self.panzer[i];
            let vorher = p.gabel_hoch(g);
            if fehlt > 0.0 {
                p.heben(fehlt.min(SCHWIMMT * DT));
            } else if fehlt.is_finite() && fehlt < -0.004 && p.gehoben > 0.0 {
                // (behind the rise as low again as they were; not off the edge of a trailer's bed)
                p.heben(-p.gehoben.min(-fehlt).min(SINKT * DT));
            }
            p.gehoben = (p.gehoben + p.gabel_hoch(g) - vorher).max(0.0);
        }
        // ---- a wall before the tines, the lintel before the mast
        if v > -0.05 {
            let ahead = l.rot.rotate(Vec3::Z);
            let brems = 0.4 + v.max(0.0) * v.max(0.0) / 5.0;
            let mut platz = f64::INFINITY;
            for (von, lang) in [(f.transform_point(Vec3::new(x[0], g.oben + 0.04, g.von)), g.bis - g.von + 0.05), (f.transform_point(Vec3::new(x[1], g.oben + 0.04, g.von)), g.bis - g.von + 0.05), (kopf - up * 0.05, 0.12)] {
                if let Some((_, h)) = sim.world().ray_cast(von, ahead, lang + brems, &boden) {
                    if h.normal.y.abs() < 0.6 {
                        platz = platz.min(h.t - lang);
                    }
                }
            }
            if platz.is_finite() {
                let p = &mut self.panzer[i];
                p.fahrt = p.fahrt.min(sqrt(5.0 * platz.max(0.0)));
            }
        }
    }

    /// where a load is against a plane's hold
    fn im_laderaum_von(&self, sim: &Simulation, k: usize, n: usize) -> (Ort, Iso) {
        let (t, s) = (&self.panzer[k], &self.ladung.stuecke[n]);
        let (Some(raum), Some(o)) = (t.laderaum(), sim.iso(s.koerper)) else { return (Ort::Draussen, Iso::IDENTITY) };
        let l = t.lage(sim);
        if (o.pos - l.pos).length() > 45.0 {
            return (Ort::Draussen, Iso::IDENTITY);
        }
        let rel = l.inv_mul(&o);
        let h = ausmass(rel.rot, s.halb());
        let [von, bis] = raum.von_bis();
        if rel.pos.x.abs() - h.x > raum.breite || rel.pos.z + h.z < von || rel.pos.z - h.z > bis || rel.pos.y.abs() > 8.0 {
            return (Ort::Draussen, rel);
        }
        let innen = rel.pos.x.abs() + h.x < raum.breite + 0.05 && rel.pos.z - h.z > raum.heck - 0.02 && rel.pos.z + h.z < raum.schott + 0.02
            && rel.pos.y - h.y > raum.boden - 0.12 && rel.pos.y + h.y < raum.decke + 0.05;
        (if innen { Ort::Drin } else { Ort::Halb }, rel)
    }

    /// how much stands loose in a hold (kg)
    pub(crate) fn lose_ladung(&self, sim: &Simulation, k: usize) -> f64 {
        (0..self.ladung.stuecke.len()).filter(|&n| self.ladung.stuecke[n].halt == Halt::Frei && self.im_laderaum_von(sim, k, n).0 == Ort::Drin).map(|n| SORTEN[self.ladung.stuecke[n].sorte].masse).sum()
    }

    /// (pictures, window scripts) vehicle `k` set over to `o` with what stands on its forks, at rest
    pub fn umsetzen(&mut self, sim: &mut Simulation, k: usize, o: Vec3, gier: f64) {
        // (the bodies of its forks and the one under it are made anew where it stands then)
        if let Some((_, b)) = self.ladung.schuerze.take() {
            sim.remove(b);
        }
        if let Some(i) = self.ladung.gabeln.iter().position(|x| x.wer == k) {
            let a = self.ladung.gabeln.swap_remove(i);
            sim.remove(a.zinken);
            sim.remove(a.ruecken);
        }
        let p = &self.panzer[k];
        let (alt, neu) = (p.lage(sim), crate::panzer::lage_von(o, gier));
        let mit = self.ladung.auf_der_gabel(k).map(|s| s.koerper).chain([p.koerper]).collect::<Vec<_>>();
        for b in mit {
            if let Some(i) = sim.iso(b) {
                sim.set_iso(b, neu.mul(&alt.inv_mul(&i)));
                sim.set_velocity(b, Vec3::ZERO, Vec3::ZERO);
            }
        }
    }

    /// why the loads keep a plane's ramps open (what its pilot is told)
    pub fn ladung_belegt(&self, sim: &Simulation, k: usize) -> Option<&'static str> {
        let raum = self.panzer[k].laderaum()?;
        if self.ladung.stuecke.is_empty() || !self.panzer[k].ladebereit(sim) {
            return None;
        }
        let mut masse = self.panzer[k].zuladung;
        for n in 0..self.ladung.stuecke.len() {
            let s = &self.ladung.stuecke[n];
            match (s.halt, self.im_laderaum_von(sim, k, n).0) {
                (Halt::Weg | Halt::Flugzeug { .. } | Halt::Anhaenger { .. } | Halt::Schirm | Halt::Auf { .. } | Halt::Aufsatz { .. } | Halt::Hand | Halt::Aufgebaut, _) | (_, Ort::Draussen) => {}
                (Halt::Gabel { .. }, _) => return Some("Erst die Last auf der Gabel absetzen."),
                (Halt::Kran { .. }, _) => return Some("Erst die Last am Kran absetzen."),
                (Halt::Frei, Ort::Halb) => return Some("Auf der Laderampe steht noch Ladung."),
                (Halt::Frei, Ort::Drin) => masse += SORTEN[s.sorte].masse,
            }
        }
        (masse > raum.nutzlast).then_some("Zu viel Ladung für dieses Flugzeug.")
    }

    /// how much stands loose in the open hold of plane k (kg)
    pub fn ladung_im_raum(&self, sim: &Simulation, k: usize) -> f64 {
        if self.ladung.stuecke.is_empty() || !self.panzer[k].ladebereit(sim) {
            return 0.0;
        }
        (0..self.ladung.stuecke.len()).filter(|&n| self.ladung.stuecke[n].halt == Halt::Frei && self.im_laderaum_von(sim, k, n).0 == Ort::Drin).map(|n| SORTEN[self.ladung.stuecke[n].sorte].masse).sum()
    }

    /// the planes' straps: tight while the hold is not open, off when it is
    fn zurren(&mut self, sim: &mut Simulation) {
        for k in 0..self.panzer.len() {
            if self.panzer[k].laderaum().is_none() {
                continue;
            }
            let (offen, aus) = (self.panzer[k].ladebereit(sim), self.panzer[k].zerstoert());
            for n in 0..self.ladung.stuecke.len() {
                let m = SORTEN[self.ladung.stuecke[n].sorte].masse;
                match self.ladung.stuecke[n].halt {
                    Halt::Flugzeug { k: w, .. } if w == k => {
                        if aus {
                            self.ladung.stuecke[n].halt = Halt::Weg;
                            let id = self.ladung.stuecke[n].koerper;
                            sim.set_layers(id, 0, 0);
                        } else if offen {
                            self.panzer[k].zuladung -= m;
                            self.ladung.frei(sim, n);
                        }
                    }
                    Halt::Frei if !offen && !aus => {
                        if let (Ort::Drin, rel) = self.im_laderaum_von(sim, k, n) {
                            self.panzer[k].zuladung += m;
                            self.ladung.mit(sim, n, Halt::Flugzeug { k, rel });
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// what stands on a trailer's bed: how heavy it makes it; held while its side boards are shut
    fn pritschen(&mut self, sim: &mut Simulation) {
        for k in 0..self.panzer.len() {
            let Some([boden, von, bis, halb]) = self.panzer[k].bau.bett() else { continue };
            let l = self.panzer[k].lage(sim);
            // (carried: in a plane, or out of it under its canopies)
            let fracht = self.panzer[k].fracht.is_some() || self.schirme.haelt(self.panzer[k].koerper);
            let lkw = self.panzer[k].bau.lkwbett;
            let (offen, aus) = match &lkw {
                Some(f) => (self.lkw_bett(sim, k, f, fracht), false),
                None => (self.panzer[k].offen, self.panzer[k].zerstoert()),
            };
            // (with its sides down it is held, and what stands on it stands on a floor of its own, as in a plane: on its springs it would creep.
            // Whoever pulls it away takes both from it)
            let an = self.panzer[k].zug.as_ref().and_then(|z| z.an);
            let gezogen = an.is_some_and(|i| self.panzer[i].gas > 0.3 || self.panzer[i].fahrt.abs() > 0.3);
            let langsam = self.panzer[k].fahrt.abs() < 0.25;
            let p = &mut self.panzer[k];
            if lkw.is_some() {
            } else if !offen || aus || fracht || gezogen {
                for id in p.deck.drain(..) {
                    sim.remove(id);
                }
            } else if p.deck.is_empty() && langsam {
                let mitte = l.mul(&Iso::at(Vec3::new(0.0, boden + 0.002 - 0.09, 0.5 * (von + bis))));
                let b = RigidBody::kinematic(Shape::cuboid(Vec3::new(halb, 0.09, 0.5 * (bis - von))), mitte).with_layers(EBENE_DECK, EBENE_LADUNG);
                p.deck.extend(sim.add(b));
                if let Some(z) = p.zug.as_mut() {
                    z.steht = Some(l);
                }
            }
            let mut schwer = 0.0;
            for n in 0..self.ladung.stuecke.len() {
                let s = self.ladung.stuecke[n];
                let so = &SORTEN[s.sorte];
                match s.halt {
                    Halt::Anhaenger { k: w, rel, gelenk } if w == k => {
                        schwer += so.masse;
                        if (offen || aus) && !fracht {
                            self.ladung.frei(sim, n);
                        } else if fracht && gelenk.is_some() {
                            // (tied down in a plane: a part of the trailer, as that is one of the plane)
                            self.ladung.frei(sim, n);
                            self.ladung.mit(sim, n, Halt::Anhaenger { k, rel, gelenk: None });
                        } else if !fracht && gelenk.is_none() {
                            sim.set_iso(s.koerper, l.mul(&rel));
                            self.ladung.frei(sim, n);
                            self.anbinden(sim, k, n, rel);
                        }
                    }
                    Halt::Frei => {
                        if let Some(rel) = self.auf_dem_bett(sim, k, n) {
                            schwer += so.masse;
                            if fracht && !aus {
                                // (its sides down or not: the floor of its own is gone, it would fall through the bed)
                                self.ladung.mit(sim, n, Halt::Anhaenger { k, rel, gelenk: None });
                            } else if !offen && !aus {
                                self.anbinden(sim, k, n, rel);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if self.panzer[k].beladen != schwer {
                self.panzer[k].beladen = schwer;
                self.panzer[k].ruhig = 0;
            }
        }
    }

    /// a lorry's bed: open to a crane while its sides and its tarpaulin are and it stands (a wreck's always).  Its hull is a box over all of it: then
    /// the loads have bodies of their own there, the floor, what is under it, the cab with the tarpaulin pushed together, the rails, the benches.
    /// As soon as it drives what stands on it is lashed, whatever its sides do
    fn lkw_bett(&mut self, sim: &mut Simulation, k: usize, f: &Lkwbett, fracht: bool) -> bool {
        let p = &mut self.panzer[k];
        let b = p.bau.clone();
        let faehrt = p.gas > 0.3 && !p.zerstoert() || p.fahrt.abs() > if p.deck.is_empty() { 0.12 } else { 0.30 };
        let auf = (p.offen || p.zerstoert()) && !faehrt && !fracht;
        let l = p.lage(sim);
        if !auf {
            if !p.deck.is_empty() {
                for id in p.deck.drain(..) {
                    sim.remove(id);
                }
                if !fracht {
                    sim.set_layers(p.koerper, EBENE_PANZER, crate::fracht::maske(&b));
                }
            }
            return false;
        }
        let teile = bettteile(&b, f);
        if p.deck.is_empty() {
            for (n, (mitte, halb)) in teile.iter().enumerate() {
                let r = RigidBody::kinematic(Shape::cuboid(*halb), l.mul(&Iso::at(*mitte))).with_layers(if n == 0 { EBENE_DECK } else { EBENE_SCHUB }, EBENE_LADUNG);
                p.deck.extend(sim.add(r));
            }
            sim.set_layers(p.koerper, EBENE_PANZER, crate::fracht::maske(&b) & !EBENE_LADUNG);
        } else {
            // (it gives on its springs: they go along)
            for (id, (mitte, _)) in p.deck.iter().zip(&teile) {
                let soll = l.mul(&Iso::at(*mitte));
                if sim.iso(*id).is_some_and(|i| i.pos != soll.pos || i.rot != soll.rot) || sim.velocity(*id).is_some_and(|v| v != (Vec3::ZERO, Vec3::ZERO)) {
                    sim.move_kinematic(*id, soll, DT);
                }
            }
        }
        true
    }

    /// where a load stands on a trailer's or a lorry's bed (or on what stands there), in its frame
    fn auf_dem_bett(&self, sim: &Simulation, k: usize, n: usize) -> Option<Iso> {
        let ([boden, von, bis, halb], s) = (self.panzer[k].bau.bett()?, &self.ladung.stuecke[n]);
        let l = self.panzer[k].lage(sim);
        let o = sim.iso(s.koerper).filter(|o| (o.pos - l.pos).length() < 12.0)?;
        let rel = l.inv_mul(&o);
        let h = ausmass(rel.rot, s.halb());
        (rel.pos.x.abs() < halb && rel.pos.z > von && rel.pos.z < bis && rel.pos.y - h.y > boden - 0.10 && rel.pos.y - h.y < boden + 3.0).then_some(rel)
    }

    /// something on its bed is in the way of its sides
    pub(crate) fn steht_ueber(&self, sim: &Simulation, k: usize) -> bool {
        let Some([boden, von, bis, halb]) = self.panzer[k].bau.bett() else { return false };
        let l = self.panzer[k].lage(sim);
        self.ladung.stuecke.iter().filter(|s| s.halt == Halt::Frei).any(|s| {
            let Some(o) = sim.iso(s.koerper).filter(|o| (o.pos - l.pos).length() < 12.0) else { return false };
            let rel = l.inv_mul(&o);
            let h = ausmass(rel.rot, s.halb());
            let (x, z) = (rel.pos.x.abs(), rel.pos.z);
            let hoch = (boden - 0.10..boden + 0.45).contains(&(rel.pos.y - h.y));
            // (it touches the bed, but does not stand within it)
            hoch && x - h.x < halb && z + h.z > von && z - h.z < bis && (x + h.x > halb + 0.035 || z - h.z < von - 0.01 || z + h.z > bis + 0.01)
        })
    }

    pub(crate) fn anbinden(&mut self, sim: &mut Simulation, k: usize, n: usize, rel: Iso) {
        let id = self.ladung.stuecke[n].koerper;
        if let Some(gelenk) = self.fest(sim, k, id, &rel) {
            self.ladung.stuecke[n].halt = Halt::Anhaenger { k, rel, gelenk: Some(gelenk) };
            self.ladung.stuecke[n].drin = false;
        }
    }

    /// a body under the player's vehicle down to the ground, while something lower than its hull is near: nothing goes under its wheels
    fn schuerze(&mut self, sim: &mut Simulation, drin: bool) {
        let ich = self.panzer.get(self.mein).filter(|p| drin && p.bau.luft.is_none() && p.fracht.is_none() && !p.zerstoert());
        let braucht = ich.is_some_and(|p| {
            let (l, h) = (p.lage(sim), p.bau.halb);
            let unten = p.bau.mitte.y - h.y;
            let weit = sqrt(h.x * h.x + h.z * h.z) + 2.5;
            self.ladung.stuecke.iter().any(|s| s.halt == Halt::Frei && sim.iso(s.koerper).is_some_and(|o| {
                let q = l.inverse_transform_point(o.pos);
                (o.pos - l.pos).length() < weit && q.y + s.halb().y < unten + 0.35 && q.y > 0.0
            }))
        });
        if self.ladung.schuerze.is_some_and(|(k, _)| k != self.mein || !braucht) {
            if let Some((_, k)) = self.ladung.schuerze.take() {
                sim.remove(k);
            }
        }
        let Some(p) = ich.filter(|_| braucht && self.ladung.schuerze.is_none()) else { return };
        let (l, b) = (p.lage(sim), &p.bau);
        let oben = b.mitte.y - b.halb.y;
        let form = Shape::cuboid(Vec3::new(b.halb.x - 0.04, 0.5 * (oben - 0.16), b.halb.z - 0.04));
        let wo = Iso::at(Vec3::new(0.0, 0.5 * (oben + 0.16), b.mitte.z));
        // (not over something that lies there already)
        let mut im = Vec::new();
        sim.world().overlap(&form, &l.mul(&wo), &Filter::mask(EBENE_LADUNG), &mut im);
        if oben < 0.30 || !im.is_empty() {
            return;
        }
        let v = sim.velocity(p.koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO));
        let r = RigidBody::dynamic(form, l.mul(&wo)).with_velocity(v.0).with_angular_velocity(v.1).with_friction(0.2).with_gravity_scale(0.0)
            .with_mass(MassProps::new(500.0, Vec3::ZERO, physics::Mat3::diagonal(Vec3::new(900.0, 1000.0, 300.0)))).with_layers(EBENE_SCHUB, EBENE_LADUNG);
        if let Ok(k) = sim.add(r) {
            let _ = self.fest(sim, self.mein, k, &wo);
            self.ladung.schuerze = Some((self.mein, k));
        }
    }

    /// after the physics' step: what is tied down in a plane goes where that goes; a forklift that lifts stays where it stands
    pub(crate) fn ladung_folgen(&mut self, sim: &mut Simulation) {
        for g in &mut self.ladung.gabeln {
            let k = self.panzer[g.wer].koerper;
            let (Some(a), Some(b), Some((v, w))) = (g.steht, sim.iso(k), sim.velocity(k)) else { continue };
            let (d, vorn) = (b.pos - a.pos, a.rot.inverse_rotate(b.rot.rotate(Vec3::Z)));
            let um = physics::math::atan2(vorn.x, vorn.z);
            if d.x * d.x + d.z * d.z > 0.02 * 0.02 || um.abs() > 0.01 {
                // (something moved it that is stronger)
                g.steht = None;
            } else if d.x != 0.0 || d.z != 0.0 || um != 0.0 {
                sim.set_iso(k, Iso::new(Vec3::new(a.pos.x, b.pos.y, a.pos.z), Quat::from_axis_angle(Vec3::Y, -um).mul(b.rot)));
                sim.set_velocity(k, Vec3::new(0.0, v.y, 0.0), Vec3::new(w.x, 0.0, w.z));
            }
        }
        for s in &self.ladung.stuecke {
            let soll = match s.halt {
                Halt::Flugzeug { k, rel } | Halt::Anhaenger { k, rel, gelenk: None } => self.panzer[k].lage(sim).mul(&rel),
                Halt::Aufsatz { n, rel } => self.aufsaetze.alle[n].lage.mul(&rel),
                Halt::Auf { n, rel } => match sim.iso(self.ladung.stuecke[n].koerper) {
                    Some(i) => i.mul(&rel),
                    None => continue,
                },
                _ => continue,
            };
            if sim.iso(s.koerper).is_none_or(|i| (i.pos - soll.pos).length() > 1e-9 || i.rot != soll.rot) {
                sim.set_iso(s.koerper, soll);
                sim.set_velocity(s.koerper, Vec3::ZERO, Vec3::ZERO);
            }
        }
    }

    /// a blast throws what stands near it
    pub(crate) fn ladung_wirft(&self, sim: &mut Simulation, ort: Vec3, weit: f64) {
        for s in self.ladung.stuecke.iter().filter(|s| s.halt == Halt::Frei) {
            let Some(o) = sim.iso(s.koerper) else { continue };
            let d = o.pos - ort;
            let l = d.length();
            if l < 1.6 * weit {
                let m = SORTEN[s.sorte].masse;
                let v = 5.0 * (1.0 - l / (1.6 * weit)) * (300.0 / (300.0 + m));
                sim.apply_impulse(s.koerper, (d * (1.0 / l.max(0.3)) + Vec3::Y * 0.6) * (m * v), o.pos - Vec3::Y * 0.1);
            }
        }
    }

    /// what the player's forks have before them, in them, on them
    pub fn gabelstand(&self, sim: &Simulation) -> Option<Gabelstand> {
        let p = self.mein().filter(|p| !p.zerstoert())?;
        let g = p.bau.gabel.as_ref()?;
        let getragen: f64 = (0..self.ladung.stuecke.len()).filter(|&n| matches!(self.ladung.stuecke[n].halt, Halt::Gabel { wer, .. } if wer == self.mein))
            .flat_map(|n| core::iter::once(n).chain(self.ladung.darauf(sim, n))).map(|n| SORTEN[self.ladung.stuecke[n].sorte].masse).sum();
        if getragen > 0.0 {
            return Some(Gabelstand::Traegt(getragen));
        }
        let (fl, x) = p.gabel_lage(g);
        let f = p.lage(sim).mul(&fl);
        // (as low as they go, but for what they rise by themselves in driving, nobody is told to lower them: from afar a forklift that nods on
        // its tyres points over the pocket)
        let unten_an = p.gabel_hoch(g) - p.gehoben <= 0.003;
        let mut best: Option<(f64, Gabelstand)> = None;
        for (n, s) in self.ladung.stuecke.iter().enumerate().filter(|(_, s)| s.halt == Halt::Frei) {
            let so = &SORTEN[s.sorte];
            let Some(u) = sim.iso(s.koerper).filter(|o| (o.pos - f.pos).length() < 9.0).map(|o| o.mul(&unten(s.halb()))) else { continue };
            let Some(b) = blick(s, g, &u.inv_mul(&f), x) else { continue };
            // (ahead of the tines, not beside them; of two side by side the one they point at, of a stack the one whose pocket is nearest in height)
            let q = f.inverse_transform_point(u.pos);
            if q.x.abs() > so.halb.x + 0.6 || q.z < g.von || b.tief < -5.0 {
                continue;
            }
            let rang = if s.drin { -10.0 } else { b.tief.abs() + 2.0 * b.fehlt.abs() + 4.0 * (q.x.abs() - 0.3).max(0.0) };
            if best.is_some_and(|b| b.0 <= rang) {
                continue;
            }
            let stand = if s.drin {
                let m = so.masse + self.ladung.darauf(sim, n).into_iter().map(|n| SORTEN[self.ladung.stuecke[n].sorte].masse).sum::<f64>();
                if p.traegt_nicht && b.ueber > -0.006 && b.tief >= 2.0 * so.halb.z * DRIN { Gabelstand::ZuSchwer(m) } else { Gabelstand::Drin { sorte: s.sorte, fehlt: (2.0 * so.halb.z * DRIN - b.tief).max(0.0) } }
            } else {
                // (how far the forks have to go to the left: the load's x looks the other way when they come from its back)
                let e = b.seite.iter().map(|s| s.0).fold(0.0, |a: f64, e| if e.abs() > a.abs() { e } else { a });
                let links = f.rot.rotate(Vec3::X).dot(u.rot.rotate(Vec3::X));
                Gabelstand::Vor { sorte: s.sorte, weit: (-b.tief).max(0.0), hoch: if b.hoehe || unten_an && b.fehlt < 0.0 { 0.0 } else { b.fehlt }, seite: -e * links, gerade: b.gerade }
            };
            best = Some((rang, stand));
        }
        best.map(|b| b.1)
    }
}
