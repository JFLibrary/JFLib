// schwimmbruecke -- (Munster, water) vehicles that drive into the water, fold out their floats and couple to a ferry or a bridge
// (content/fahrzeuge/FAHRZEUG.md, "Schwimmbrücken"); nothing here knows a certain vehicle: whose measures have a PONTON is a link
//
//   Angaben       what a link's file says (Bauart::ponton): along which way its road runs, how far apart two of them lie, what of it floats
//                 folded out, what one drives and walks on, its ramps, its crane
//   Ponton        its state (Panzer::ponton): floats, ramps, where its jets hold it, what stands on it
//   Verband       (Gefecht::schwimm) who is coupled to whom; the plan of the computer's crews (brueckenbau.rs)
//   Lage          what a coupling would need now (the hint)
//   impl Gefecht  the keys, a tick of all of them
//
// How it moves: the jets hold a link where it is, its place and the way its bow points; the driver's keys move that place, a coupled row's
// all together.  The crew stays aboard: a link nobody steers holds itself against the current.
//
// How it carries: a link is one body in the water (wasser.rs).  What one drives on are plates without weight of their own that go along
// with it (layer EBENE_DECK); the wheels on them push at the link (Panzer::drueckt), so it sinks under its load and comes up again.  Two
// links hang on a hinge that bends a few degrees: the neighbours help to carry.  With its deck under water it floods.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::math::{atan2, clamp, max, min, sincos, sqrt};
use physics::{BodyId, Filter, Iso, Joint, JointId, JointKind, MassProps, Mat3, Quat, RigidBody, Shape, Simulation, Spring, Vec3};

use crate::bauart::{An, Gelenk};
use crate::daten::{Daten, Wert};
use crate::gefecht::Gefecht;
use crate::panzer::{gelenk_iso, hin, Befehl, GRAD};
use crate::spiel::DT;
use crate::umfeld::{Laut, LautArt};
use crate::wasser::{Kasten, FALL};
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_LADUNG, EBENE_PANZER, EBENE_RUMPF, EBENE_TUER, EBENE_WELT};

/// the most pieces of a ramp
pub const STUECKE: usize = 3;

/// a piece of a ramp that a crane lays: the joint whose group it is, the end it belongs to (None: it goes to either), how it is turned
/// about its length against the way it lies
#[derive(Clone, Copy, Debug)]
pub struct Stueck {
    pub gelenk: usize,
    pub ende: Option<usize>,
    pub dreh: f64,
}

/// a ramp that folds out by joints of its own: the end it belongs to, the joint that lets it down (its angle where the ramp lies level, which
/// way it goes down), what unfolds before that; what unfolds on its way, while it stands so far up (ab, nachher); the float it is folded
/// under, how far that is raised for it to come out (hebt, hoch); what hangs on that float and only swings while float and ramp make room
#[derive(Clone, Debug)]
pub struct Klappe {
    pub ende: usize,
    pub gelenk: usize,
    pub eben: f64,
    pub sinn: f64,
    pub vorher: Vec<usize>,
    pub hebt: Option<(usize, f64)>,
    pub ab: f64,
    pub nachher: Vec<usize>,
    pub raum: Option<Raum>,
    /// what goes along with that joint (the ramp in the other lane)
    pub mit: Vec<usize>,
}

/// (raum) those joints swing while the float stands at `bei`, the ramp at `auf`
#[derive(Clone, Debug)]
pub struct Raum {
    pub gelenke: Vec<usize>,
    pub bei: f64,
    pub auf: f64,
}

/// what a link's file says of it (PONTON)
#[derive(Clone, Debug)]
pub struct Angaben {
    /// only links of the same word couple
    pub bauart: String,
    /// a boat that pushes such links: its bow takes hold of a link's side
    pub boot: bool,
    /// its road runs across it (from its left to its right), else along it; coupled ones all look the same way
    pub quer: bool,
    pub gleich: bool,
    /// how far apart the middles of two coupled ones are, how high the road lies over the ground line, its middle along the other axis
    pub teilung: f64,
    pub hoehe: f64,
    pub mitte: f64,
    /// what one stands on (the vehicle's frame); at its two ends what a ramp there takes the place of
    pub deck: Vec<(Vec3, Vec3)>,
    pub enden: [Vec<(Vec3, Vec3)>; 2],
    /// the joints that fold the floats out, what floats of each once it is out (and only while another joint is at rest)
    pub schwimmer: Vec<usize>,
    /// each waits for the one before it (on the way in for the one after it)
    pub folge: bool,
    pub auf: Vec<(usize, Option<usize>, Kasten)>,
    /// what floats of a joint's group only as long as it is folded; so many of its armour's bodies stand for it folded, the others unfolded
    pub zu: Vec<(usize, Kasten)>,
    pub gefaltet: usize,
    /// the water that goes along with a flat, light one folded out (kg): it makes it slower, not heavier
    pub mitwasser: f64,
    pub strahlen: Vec<usize>,
    /// a bolt into the neighbour: the joint, at which end
    pub riegel: Vec<(usize, usize)>,
    // ---- the ramps: how far from its middle they are hinged, how long they are, half as wide; where the pieces lie across them
    pub scharnier: f64,
    pub lang: f64,
    pub halb: f64,
    pub spuren: Vec<f64>,
    pub stuecke: Vec<Stueck>,
    pub klappen: Vec<Klappe>,
    /// how far up the ramps are held over the water (degrees)
    pub gehoben: f64,
    /// what takes the place of the piece without an end
    pub hubboden: Option<usize>,
    /// the crane's five joints (turn, lift, two that draw out, the hook) and its shortest reach
    pub kran: Option<([usize; 5], f64)>,
    /// how fast it goes folded out (m/s): ahead, back, to the side
    pub tempo: [f64; 3],
    /// how much stands on one alone (kg; the display)
    pub traegt: f64,
    /// so far its deck's edge may go under before water runs in (m; less than nothing: that much must stay over it)
    pub ueberspuelt: f64,
    /// how much harder than others its ramps prop up the end they hang at (1)
    pub stuetzt: f64,
    /// half its size on the water folded out (x, z), the middle of that along z
    pub umriss: [f64; 3],
}

impl Raum {
    /// all of them are where they shall be
    fn da(&self, bau: &[Gelenk], w: &[f64], aus: bool) -> bool {
        self.gelenke.iter().all(|&k| w[k] == if aus { bau[k].bis } else { bau[k].ruhe })
    }
}

impl Angaben {
    pub fn lesen(d: &Daten, gelenke: &[Gelenk]) -> Result<Option<Angaben>, String> {
        let Some(p) = d.get("PONTON") else { return Ok(None) };
        let z = |n: &str| p.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("PONTON: {n} fehlt oder ist keine Zahl"));
        let g = |v: Option<&Wert>, wo: &str| -> Result<usize, String> {
            let n = v.and_then(|v| v.text()).ok_or_else(|| format!("PONTON: {wo}: der Name eines Gelenks erwartet"))?;
            gelenke.iter().position(|g| g.name == n).ok_or_else(|| format!("PONTON: {wo}: das Gelenk {n} gibt es nicht"))
        };
        let liste = |v: Option<&Wert>| -> Vec<Wert> { v.and_then(|v| v.liste()).unwrap_or(&[]).to_vec() };
        let kasten = |v: &Wert| -> Result<(Vec3, Vec3), String> {
            let q = v.zahlen::<6>().ok_or("PONTON: [x0, y0, z0, x1, y1, z1] erwartet")?;
            if !(q[0] < q[3] && q[1] < q[4] && q[2] < q[5]) {
                return Err(format!("PONTON: {q:?}: die Ecken sind vertauscht"));
            }
            let (a, b) = (Vec3::new(q[0], q[1], q[2]), Vec3::new(q[3], q[4], q[5]));
            Ok(((a + b) * 0.5, (b - a) * 0.5))
        };
        let kaesten = |v: Option<&Wert>| liste(v).iter().map(kasten).collect::<Result<Vec<_>, _>>();
        let enden = liste(p.get("deck_enden"));
        let mut auf = Vec::new();
        for a in liste(p.get("auf")) {
            let q = a.get("kasten").and_then(|v| v.zahlen::<7>()).ok_or("PONTON: auf: kasten [x0, y0, z0, x1, y1, z1, dicht] erwartet")?;
            let ohne = a.get("ohne").map(|v| g(Some(v), "auf")).transpose()?;
            auf.push((g(a.get("gelenk"), "auf")?, ohne, Kasten::ecken(Vec3::new(q[0], q[1], q[2]), Vec3::new(q[3], q[4], q[5]), q[6])));
        }
        let mut zu = Vec::new();
        for a in liste(p.get("zu")) {
            let q = a.get("kasten").and_then(|v| v.zahlen::<7>()).ok_or("PONTON: zu: kasten [x0, y0, z0, x1, y1, z1, dicht] erwartet")?;
            zu.push((g(a.get("gelenk"), "zu")?, Kasten::ecken(Vec3::new(q[0], q[1], q[2]), Vec3::new(q[3], q[4], q[5]), q[6])));
        }
        let ende = |v: Option<&Wert>| v.and_then(|v| v.zahl()).and_then(|v| if v == 0.0 { Some(0) } else if v == 1.0 { Some(1) } else { None });
        let mut stuecke = Vec::new();
        for s in liste(p.get("rampen")) {
            stuecke.push(Stueck { gelenk: g(s.get("gelenk"), "rampen")?, ende: ende(s.get("ende")), dreh: s.get("dreh").and_then(|v| v.zahl()).unwrap_or(0.0) * GRAD });
        }
        if stuecke.len() > STUECKE {
            return Err(format!("PONTON: rampen: höchstens {STUECKE}"));
        }
        let mut klappen = Vec::new();
        for s in liste(p.get("klappen")) {
            let gelenke = |n: &str| liste(s.get(n)).iter().map(|v| g(Some(v), "klappen")).collect::<Result<Vec<_>, _>>();
            let zahl = |n: &str, sonst: f64| s.get(n).and_then(|v| v.zahl()).unwrap_or(sonst);
            let raum = gelenke("raum")?;
            klappen.push(Klappe {
                ende: ende(s.get("ende")).ok_or("PONTON: klappen: ende 0 oder 1")?,
                gelenk: g(s.get("gelenk"), "klappen")?,
                eben: zahl("eben", 180.0) * GRAD,
                sinn: zahl("sinn", 1.0),
                vorher: gelenke("vorher")?,
                hebt: s.get("hebt").map(|v| g(Some(v), "klappen")).transpose()?.map(|h| (h, zahl("hoch", 90.0) * GRAD)),
                ab: zahl("ab", 90.0) * GRAD,
                nachher: gelenke("nachher")?,
                mit: gelenke("mit")?,
                raum: if raum.is_empty() { None } else { Some(Raum { gelenke: raum, bei: zahl("raum_bei", 110.0) * GRAD, auf: zahl("raum_auf", 90.0) * GRAD }) },
            });
        }
        let mut riegel = Vec::new();
        for s in liste(p.get("riegel")) {
            riegel.push((g(s.get("gelenk"), "riegel")?, ende(s.get("ende")).unwrap_or(0)));
        }
        let kran = match p.get("kran") {
            None => None,
            Some(k) => {
                let n = liste(k.get("gelenke")).iter().map(|v| g(Some(v), "kran")).collect::<Result<Vec<_>, _>>()?;
                let n: [usize; 5] = n.try_into().map_err(|_| "PONTON: kran: fünf Gelenke erwartet")?;
                Some((n, k.get("kurz").and_then(|v| v.zahl()).ok_or("PONTON: kran: kurz fehlt")?))
            }
        };
        let namen = |n: &str| liste(p.get(n)).iter().map(|v| g(Some(v), n)).collect::<Result<Vec<_>, _>>();
        let a = Angaben {
            bauart: String::from(p.get("bauart").and_then(|v| v.text()).ok_or("PONTON: bauart fehlt")?),
            boot: z("boot").unwrap_or(0.0) != 0.0,
            quer: z("quer")? != 0.0,
            gleich: z("gleich").unwrap_or(0.0) != 0.0,
            teilung: z("teilung")?,
            hoehe: z("hoehe")?,
            mitte: z("mitte").unwrap_or(0.0),
            deck: kaesten(p.get("deck"))?,
            enden: [kaesten(enden.first())?, kaesten(enden.get(1))?],
            schwimmer: namen("schwimmer")?,
            folge: z("folge").unwrap_or(0.0) != 0.0,
            auf,
            zu,
            gefaltet: z("gefaltet").unwrap_or(0.0) as usize,
            mitwasser: z("mitwasser").unwrap_or(0.0),
            strahlen: namen("strahlen")?,
            riegel,
            scharnier: z("scharnier")?,
            lang: z("lang")?,
            halb: z("halb")?,
            spuren: p.get("spuren").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.zahl()).collect(),
            stuecke,
            klappen,
            gehoben: z("gehoben").unwrap_or(HOCH),
            hubboden: p.get("hubboden").map(|v| g(Some(v), "hubboden")).transpose()?,
            kran,
            tempo: p.get("tempo").and_then(|v| v.zahlen::<3>()).ok_or("PONTON: tempo: [vor, zurück, quer] erwartet")?,
            traegt: z("traegt")?,
            ueberspuelt: z("ueberspuelt").unwrap_or(-0.06),
            stuetzt: z("stuetzt").unwrap_or(1.0),
            umriss: p.get("umriss").and_then(|v| v.zahlen::<3>()).ok_or("PONTON: umriss: [halbe Breite, halbe Länge, Mitte] erwartet")?,
        };
        if a.teilung < 1.0 || a.lang < 1.0 {
            return Err(String::from("PONTON: teilung und lang in m"));
        }
        Ok(Some(a))
    }

    /// out of an end in the vehicle's frame: 0 its left or front, 1 its right or back; where a boat takes hold: 2 its left side, 3 its right one
    pub fn raus(&self, ende: usize) -> Vec3 {
        let s = if ende % 2 == 0 { 1.0 } else { -1.0 };
        if self.quer || ende > 1 { Vec3::new(s, 0.0, 0.0) } else { Vec3::new(0.0, 0.0, s) }
    }

    /// how far from its middle something is coupled there
    pub fn weit(&self, ende: usize) -> f64 {
        if ende > 1 { self.umriss[0] } else { 0.5 * self.teilung }
    }

    /// half the width of its road, from the road's middle
    pub fn strasse(&self) -> f64 {
        self.deck.first().map_or(0.0, |(m, h)| if self.quer { h.z - (m.z - self.mitte).abs() } else { h.x - m.x.abs() })
    }

    /// a place on the road's line, so far out of its middle at an end
    pub fn bahn(&self, ende: usize, weit: f64) -> Vec3 {
        Vec3::new(0.0, self.hoehe, self.mitte) + self.raus(ende) * weit
    }

    /// how deep it reaches at a place of its outline (the vehicle's frame): one that lies across the stream is shallow at its ends, and an
    /// end that is raised does not reach down at all (None)
    fn tiefe(&self, kaesten: &[Kasten], x: f64, z: f64) -> Option<f64> {
        let da = |k: &&Kasten| (x - k.mitte.x).abs() < k.halb.x + 0.4 && (z - k.mitte.z).abs() < k.halb.z + 0.4;
        kaesten.iter().filter(da).map(|k| k.mitte.y - k.halb.y).reduce(f64::min)
    }

    /// what a link has floating folded out and in: how far each float is on its way, eased in over the last of it
    fn kaesten(&self, fest: &[Kasten], bau: &[Gelenk], gelenke: &[f64], ziel: &mut Vec<Kasten>) {
        ziel.clear();
        ziel.extend_from_slice(fest);
        let weg = |k: usize| (gelenke[k] - bau[k].ruhe) / (bau[k].bis - bau[k].ruhe);
        // (one after the other: the first one carries itself until the last one is down too, or it would push the vehicle over)
        let alle = if self.folge { self.schwimmer.iter().map(|&k| weg(k)).fold(1.0, f64::min) } else { 1.0 };
        let alle = clamp((alle - 0.6) / 0.4, 0.0, 1.0);
        for (k, kasten) in &self.zu {
            let u = clamp(1.0 - (weg(*k) - 0.4) / 0.5, 0.0, 1.0);
            if u > 0.0 {
                ziel.push(Kasten { dicht: kasten.dicht * u, ..*kasten });
            }
        }
        for (k, ohne, kasten) in &self.auf {
            // (what hangs on another float is only down with it)
            let an = match bau[*k].an {
                An::Gelenk(e) if self.schwimmer.contains(&e) => clamp((weg(e) - 0.6) / 0.4, 0.0, 1.0),
                _ => 1.0,
            };
            let u = alle * an * clamp((weg(*k) - 0.6) / 0.4, 0.0, 1.0) * ohne.map_or(1.0, |o| clamp(1.0 - 4.0 * weg(o), 0.0, 1.0));
            if u > 0.0 {
                ziel.push(Kasten { dicht: kasten.dicht * u, ..*kasten });
            }
        }
    }
}

/// how a link's ramps at one of its ends stand
#[derive(Clone, Copy, Debug, Default)]
pub struct Rampe {
    /// they are to lie there; laid out they are held up over the water (a ferry on its way) instead of on the ground
    pub soll: bool,
    pub angehoben: bool,
    /// how far they are (0 stowed .. 1 laid out), how they point (radians, down); they lie on the ground now
    pub legt: f64,
    pub neigung: f64,
    unten: bool,
    /// how high their hinge was as they came down
    stuetze: Option<f64>,
    /// what stands on them (kg)
    last: f64,
}

impl Rampe {
    /// they lie on the ground: it is moored there
    pub fn liegt(&self) -> bool {
        self.legt >= 1.0 && self.unten
    }

    /// they hang at its end, on the ground or over the water
    pub fn ausgelegt(&self) -> bool {
        self.legt >= 1.0
    }

    /// they are in their places and stay there
    pub(crate) fn weg(&self) -> bool {
        self.legt <= 0.0 && !self.soll
    }

    /// nothing of them touches the ground or is on the way there
    fn los(&self) -> bool {
        self.legt <= 0.0 && !self.soll || self.ausgelegt() && self.angehoben && !self.unten
    }
}

/// a link's state
#[derive(Clone, Debug)]
pub struct Ponton {
    /// its floats are to be out; they are (all the way)
    pub aus: bool,
    pub offen: bool,
    /// it floats and no wheel of it bears any more
    pub schwimmt: bool,
    /// its ramps at its left or front, at its right or back
    pub rampen: [Rampe; 2],
    /// the pieces against the vehicle once they have left their places
    pub teile: [Option<Iso>; STUECKE],
    /// where the crane's hook is (the vehicle's frame; None: at rest)
    haken: Option<Vec3>,
    /// where the jets hold it: x, z, the yaw (-Z at 0); how fast that place moves by the keys: ahead, to the left, turning to the left
    pub halt: Option<[f64; 3]>,
    pub fahrt: [f64; 3],
    /// how far that place moved in this tick (x, z, yaw), how fast a crew moves it (m/s)
    rueckte: [f64; 3],
    pub(crate) tempo_bau: f64,
    /// the jets' push (the vehicle's frame, to the left and ahead; 0 .. 1), for the picture and the ears
    pub schub: [f64; 2],
    /// what stands on it (kg), how far its road is over the water (m)
    pub last: f64,
    pub frei: f64,
    /// (brueckenbau.rs) what the computer's crew does with it
    pub schritt: crate::brueckenbau::Schritt,
    /// what its driver wants on wheels and jets: ahead, to the right, sideways instead
    will: (f64, f64, bool),
    /// its plates, the ramp's
    platten: Vec<(BodyId, usize)>,
    /// ticks since a wheel of it bore, since the water carried it
    frei_seit: u32,
    trocken: u32,
}

/// which plate it is: 0 what always lies there, 1 and 2 an end's, 3 and 4 the ramps there
const PLATTE_RAMPE: usize = 3;

impl Ponton {
    pub fn neu() -> Ponton {
        Ponton {
            aus: false,
            offen: false,
            schwimmt: false,
            rampen: Default::default(),
            teile: [None; STUECKE],
            haken: None,
            halt: None,
            fahrt: [0.0; 3],
            rueckte: [0.0; 3],
            tempo_bau: 0.0,
            schub: [0.0; 2],
            last: 0.0,
            frei: 0.0,
            schritt: Default::default(),
            will: (0.0, 0.0, false),
            platten: Vec::new(),
            frei_seit: 0,
            trocken: 0,
        }
    }

    /// ramps of it lie on the ground: it is moored
    pub fn liegt(&self) -> bool {
        self.rampen.iter().any(Rampe::liegt)
    }

    /// ramps hang at an end of it, on the ground or over the water
    pub fn ausgelegt(&self) -> bool {
        self.rampen.iter().any(Rampe::ausgelegt)
    }

    /// nothing of them touches the ground or is on the way there: it may drive
    fn los(&self) -> bool {
        self.rampen.iter().all(Rampe::los)
    }

    /// all its ramps back into their places
    pub(crate) fn einholen(&mut self) {
        for r in &mut self.rampen {
            (r.soll, r.angehoben) = (false, false);
        }
    }

    /// the place its jets hold it at moves by so much (x, z, yaw)
    pub(crate) fn rueckt(&mut self, um: [f64; 3]) {
        if let Some(h) = self.halt.as_mut() {
            *h = [h[0] + um[0], h[1] + um[1], wickel(h[2] + um[2])];
            for (a, b) in self.rueckte.iter_mut().zip(um) {
                *a += b;
            }
        }
    }

    /// one of its plates
    pub(crate) fn hat_platte(&self, id: BodyId) -> bool {
        self.platten.iter().any(|p| p.0 == id)
    }

    /// its plates in the world
    pub fn platten(&self) -> impl Iterator<Item = BodyId> + '_ {
        self.platten.iter().map(|p| p.0)
    }

    /// out of the world
    pub fn weg(&self, sim: &mut Simulation) {
        for &(id, _) in &self.platten {
            sim.remove(id);
        }
    }
}

/// a plate of a floating bridge (its body's number, above its link's weight in kg)
const PLATTE: u64 = 0x5057_4249 << 32;

/// is that body a plate of a floating bridge -> how heavy its link is
pub(crate) fn platte(sim: &Simulation, id: BodyId) -> Option<f64> {
    sim.world().body(id).filter(|b| b.layers == EBENE_DECK && b.user & !0xFFFF_FFFF == PLATTE).map(|b| (b.user & 0xFFFF_FFFF) as f64)
}

/// what drives on a link pushes it away as it pushes itself: how much of its grip takes hold at once, or the two would shake each other up
/// (the link gives way more than its weight says: it rolls about its middle as well)
pub(crate) fn weich(glied: f64, masse: f64) -> f64 {
    0.55 * glied / (0.55 * glied + masse)
}

/// two links that hold each other: (whose, which end) twice; the hinge (None: they still draw together, so long)
#[derive(Clone, Debug)]
pub struct Kupplung {
    pub a: (usize, usize),
    pub b: (usize, usize),
    pub gelenk: Option<JointId>,
    /// a boat has taken hold: no hinge, it only pushes and pulls (each sinks and heels as it likes)
    pub boot: bool,
    seit: f64,
}

impl Kupplung {
    /// they hold each other
    pub fn haelt(&self) -> bool {
        self.gelenk.is_some() || self.boot
    }
}

/// all the floating bridges
#[derive(Clone, Debug, Default)]
pub struct Verband {
    pub kupplungen: Vec<Kupplung>,
    pub plan: Option<crate::brueckenbau::Bauplan>,
    /// (faltbruecke.rs) links on their way off a lorry and up onto it, the ferries the crews build of them
    pub gleiten: Vec<crate::faltbruecke::Gleiten>,
    pub faehren: Vec<crate::faltbruecke::Faehrbau>,
}

/// what the nearest link that could be coupled is like from here
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lage {
    /// V couples now
    Bereit,
    /// so many metres are missing
    Weit(f64),
    /// so many degrees askew
    Schraeg(f64),
    /// it looks the other way
    Verkehrt,
}

/// what a picture shows of a link
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bild {
    pub teile: [Option<Iso>; STUECKE],
    pub schub: [f64; 2],
    pub schwimmt: bool,
    /// how steep the ramps lie that are on the ground
    pub rampen: [Option<f64>; 2],
}

impl Bild {
    pub fn zwischen(a: &Bild, b: &Bild, k: f64) -> Bild {
        let mut teile = b.teile;
        for (t, (x, y)) in teile.iter_mut().zip(a.teile.iter().zip(&b.teile)) {
            if let (Some(x), Some(y)) = (x, y) {
                *t = Some(Iso::new(x.pos.lerp(y.pos, k), game::nlerp(x.rot, y.rot, k)));
            }
        }
        Bild { teile, schub: [a.schub[0] + (b.schub[0] - a.schub[0]) * k, a.schub[1] + (b.schub[1] - a.schub[1]) * k], schwimmt: b.schwimmt, rampen: b.rampen }
    }
}

// ---- how it handles

/// the jets of one link push so hard at most (N), turn it so hard (N m); how stiffly they hold its place (1/s)
const SCHUB: f64 = 62_000.0;
const DREHT: f64 = 420_000.0;
const HAELT: f64 = 0.95;
/// how quickly the speed the keys ask for changes (m/s²), the turn's (rad/s²); the turn's most (rad/s)
const ANZUG: f64 = 0.75;
const WENDET_AN: f64 = 0.30;
const WENDET: f64 = 0.32;
/// two links couple when their ends are so near (m), so straight (degrees)
pub const NAH: f64 = 1.7;
pub const GERADE: f64 = 13.0;
/// so near and straight the bolts go in; after so long (s) they give up
const EINGERASTET: f64 = 0.05;
const ZU_LANGE: f64 = 16.0;
/// so long (m) is a ferry: it puts out the ramps at both its ends
const FAEHRE: core::ops::RangeInclusive<f64> = 9.0..=24.0;
/// where a link whose road runs along it feels for the ground (shares of half its size on the water): its ends, its sides, its hull's ends
/// (one that lies along the stream: its sides, its ends, its hull's sides)
const QUER: [(f64, f64); 10] = [(1.0, 0.8), (1.0, 0.0), (1.0, -0.8), (-1.0, 0.8), (-1.0, 0.0), (-1.0, -0.8), (0.0, 0.95), (0.0, -0.95), (0.35, 0.0), (-0.35, 0.0)];
const LAENGS: [(f64, f64); 10] = [(1.0, 0.8), (1.0, 0.0), (1.0, -0.8), (-1.0, 0.8), (-1.0, 0.0), (-1.0, -0.8), (0.0, 1.0), (0.0, -1.0), (0.0, 0.5), (0.0, -0.5)];
/// how far a hinge between two bends (degrees)
const KNICK: f64 = 0.9;
/// the ramps take so long (s), lie down so steeply at most (degrees, down and up), may end so deep in the water (m)
const RAMPE_ZEIT: f64 = 15.0;
const STEIL: [f64; 2] = [11.0, 9.0];
/// how hard they prop up their end (N per metre it dips, N at most); longer links than this (m) are heavier, their rams as much stronger
const STUETZE: [f64; 2] = [130_000.0, 90_000.0];
const STUETZE_BIS: f64 = 9.0;
/// how far up they are held over the water (degrees; where the file says nothing else)
const HOCH: f64 = 5.0;
const RAMPE_NASS: f64 = 0.45;
/// where the crane's boom stands while the road is there: along its edge, to the vehicle's left
const KRAN_STEHT: f64 = -90.0 * GRAD;
/// the hook goes so fast (m/s), hangs so far over what it holds
const HAKEN: f64 = 2.6;
const GEHAENGE: f64 = 0.45;

fn yaw(v: Vec3) -> f64 {
    atan2(-v.x, -v.z)
}

/// the way ahead for a yaw
pub(crate) fn voraus(gier: f64) -> Vec3 {
    let (s, c) = sincos(gier);
    Vec3::new(-s, 0.0, -c)
}

pub(crate) fn wickel(w: f64) -> f64 {
    game::camera::wrap_angle(w)
}

impl Gefecht {
    /// the links of a row from its one end to the other: which, which of its ends looks to the row's beginning
    pub fn reihe(&self, i: usize) -> Vec<(usize, usize)> {
        let weiter = |k: usize, e: usize| {
            self.schwimm.kupplungen.iter().filter(|q| q.gelenk.is_some()).find_map(|q| if q.a == (k, e) { Some(q.b) } else if q.b == (k, e) { Some(q.a) } else { None })
        };
        // (to the end it looks at with its 0, from there back through all of them)
        let (mut k, mut e) = (i, 0);
        for _ in 0..self.panzer.len() {
            let Some((n, f)) = weiter(k, e) else { break };
            (k, e) = (n, 1 - f);
        }
        let mut alle = alloc::vec![(k, e)];
        while let Some((n, f)) = weiter(k, 1 - e).filter(|_| alle.len() <= self.panzer.len()) {
            alle.push((n, f));
            (k, e) = (n, f);
        }
        alle
    }

    /// who hangs on an end of it
    pub fn nachbar(&self, i: usize, ende: usize) -> Option<usize> {
        self.schwimm.kupplungen.iter().find_map(|q| if q.a == (i, ende) { Some(q.b.0) } else if q.b == (i, ende) { Some(q.a.0) } else { None })
    }

    /// an end of a link in the world: the place, the way out of it
    fn ende(&self, sim: &Simulation, i: usize, ende: usize) -> Option<(Vec3, Vec3)> {
        let p = &self.panzer[i];
        let a = p.bau.ponton.as_ref()?;
        let l = p.lage(sim);
        Some((l.transform_point(a.bahn(ende, a.weit(ende))), l.rot.rotate(a.raus(ende))))
    }

    /// the link a boat has taken hold of
    pub fn geschoben(&self, i: usize) -> Option<usize> {
        self.schwimm.kupplungen.iter().find_map(|q| if q.b == (i, 0) && q.boot { Some(q.a.0) } else { None })
    }

    /// everything that moves together: a row, the boats that hold on to it
    pub fn verbund(&self, i: usize) -> Vec<(usize, usize)> {
        let mut alle = self.reihe(self.geschoben(i).unwrap_or(i));
        for q in self.schwimm.kupplungen.iter().filter(|q| q.boot) {
            if alle.iter().any(|x| x.0 == q.a.0) {
                alle.push(q.b);
            }
        }
        alle
    }

    /// it can be coupled at that end
    fn koppelbar(&self, i: usize, ende: usize) -> bool {
        let p = &self.panzer[i];
        p.ponton.as_ref().is_some_and(|q| q.offen && q.schwimmt && q.rampen.get(ende).is_none_or(|r| r.legt <= 0.0 && !r.soll)) && !p.zerstoert() && self.nachbar(i, ende).is_none()
    }

    /// the nearest one this row could be coupled to: from which end of whom to which end of whom, what is missing
    pub fn kandidat(&self, sim: &Simulation, i: usize) -> Option<((usize, usize), (usize, usize), Lage)> {
        let a = self.panzer[i].bau.ponton.as_ref()?;
        // (a boat: the link it holds, or one whose side it could take hold of)
        let schiebt = self.geschoben(i);
        let sucht = a.boot && schiebt.is_none();
        let reihe = self.reihe(schiebt.unwrap_or(i));
        let (vorn, hinten) = (reihe[0], reihe[reihe.len() - 1]);
        let mut best: Option<(f64, (usize, usize), (usize, usize), Lage)> = None;
        let enden = [vorn, (hinten.0, 1 - hinten.1)];
        for &(k, e) in if sucht { &enden[..1] } else { &enden } {
            if !self.koppelbar(k, e) {
                continue;
            }
            let Some((o, r)) = self.ende(sim, k, e) else { continue };
            for j in 0..self.panzer.len() {
                if reihe.iter().any(|x| x.0 == j) || self.panzer[j].bau.ponton.as_ref().is_none_or(|b| b.bauart != a.bauart || b.boot) {
                    continue;
                }
                for f in if sucht { 2..4 } else { 0..2 } {
                    if !self.koppelbar(j, f) {
                        continue;
                    }
                    let Some((q, s)) = self.ende(sim, j, f) else { continue };
                    let d = q - o;
                    let weit = sqrt(d.x * d.x + d.z * d.z);
                    if weit > 14.0 || best.is_some_and(|b| b.0 < weit) {
                        continue;
                    }
                    let schraeg = atan2(sqrt(max(1.0 - r.dot(s) * r.dot(s), 0.0)), -r.dot(s)) / GRAD;
                    let vor = |n: usize| self.panzer[n].lage(sim).rot.rotate(Vec3::new(0.0, 0.0, 1.0));
                    let lage = if a.gleich && vor(k).dot(vor(j)) < 0.0 {
                        Lage::Verkehrt
                    } else if schraeg > GERADE {
                        Lage::Schraeg(schraeg)
                    } else if weit > NAH {
                        Lage::Weit(weit)
                    } else {
                        Lage::Bereit
                    };
                    best = Some((weit, (k, e), (j, f), lage));
                }
            }
        }
        best.map(|b| (b.1, b.2, b.3))
    }

    /// couple two ends: they draw together, then the bolts go in
    pub(crate) fn koppeln(&mut self, a: (usize, usize), b: (usize, usize)) {
        self.schwimm.kupplungen.push(Kupplung { a, b, gelenk: None, boot: false, seit: 0.0 });
    }

    /// let go at an end -> whether something hung there
    pub(crate) fn glied_loesen(&mut self, sim: &mut Simulation, i: usize, ende: usize) -> bool {
        let Some(k) = self.schwimm.kupplungen.iter().position(|q| q.a == (i, ende) || q.b == (i, ende)) else { return false };
        let q = self.schwimm.kupplungen.remove(k);
        if let Some(j) = q.gelenk {
            sim.remove_joint(j);
        }
        for n in [q.a.0, q.b.0] {
            // (it holds where it is now, not where the row wanted it)
            if let Some(p) = self.panzer[n].ponton.as_mut() {
                p.halt = None;
            }
        }
        true
    }

    /// all of them stand on land again (stellen)
    pub(crate) fn schwimm_neu(&mut self, sim: &mut Simulation) {
        self.schwimm = Verband::default();
        self.aufladen(sim);
    }

    /// would its ramps at that end lie on firm ground
    pub fn rampe_reicht(&self, sim: &Simulation, i: usize, ende: usize) -> bool {
        let p = &self.panzer[i];
        let Some(a) = p.bau.ponton.as_ref() else { return false };
        let hat = a.klappen.iter().any(|k| k.ende == ende) || a.stuecke.iter().any(|s| s.ende.is_none_or(|e| e == ende));
        hat && rampe_lage(sim, a, &p.lage(sim), ende).is_some_and(|r| r.reicht && r.ende.y > p.wasser.spiegel.unwrap_or(f64::NEG_INFINITY) - RAMPE_NASS)
    }

    /// the player's keys in a link that floats: V couples and lets go, T the ramps, B the floats, 1 and 2 the computer's crews
    pub(crate) fn schwimm_tasten(&mut self, sim: &mut Simulation, b: &Befehl) {
        let i = self.mein;
        if self.panzer.get(i).is_some_and(|p| p.bau.ladegestell.is_some() || p.bau.ponton.as_ref().is_some_and(|a| a.boot)) {
            self.falt_tasten(sim, b);
            return;
        }
        let Some(p) = self.panzer.get(i).filter(|p| p.ponton.is_some() && !p.zerstoert()) else { return };
        let (schwimmt, aus) = p.ponton.as_ref().map_or((false, false), |q| (q.schwimmt, q.aus));
        if let Some(n) = b.waffe.filter(|n| *n < 2) {
            self.ansage = Some(if n == 0 { self.bauen(sim, i) } else { self.abbauen() });
            return;
        }
        let selbst = b.vor != 0.0 || b.seite != 0.0 || b.arbeit || b.kuppeln || b.auf;
        if selbst {
            self.uebernehmen(i);
        }
        if b.arbeit {
            self.ansage = Some(if !schwimmt {
                "Die Schwimmkörper klappen erst im Wasser aus."
            } else if aus && self.reihe(i).len() > 1 {
                "Erst lösen, dann einklappen."
            } else if aus && self.panzer[i].ponton.as_ref().is_some_and(|q| q.rampen.iter().any(|r| r.legt > 0.0) || q.last > 300.0) {
                "Erst die Rampen einholen und das Deck räumen."
            } else {
                if let Some(q) = self.panzer[i].ponton.as_mut() {
                    q.aus = !q.aus;
                }
                // (the line at the bottom says it as long as they move: ponton_hud.rs)
                ""
            })
            .filter(|s| !s.is_empty());
        }
        if b.auf && schwimmt {
            self.ansage = Some(self.rampen_taste(sim, i));
        }
        if b.kuppeln {
            self.ansage = Some(self.koppeln_taste(sim, i));
        }
    }

    /// the ramps of this row: down where they reach the ground, or all of them up again
    pub(crate) fn rampen_taste(&mut self, sim: &Simulation, i: usize) -> &'static str {
        if !self.panzer[i].ponton.as_ref().is_some_and(|q| q.offen) {
            return "Erst die Schwimmkörper ausklappen.";
        }
        let reihe = self.reihe(i);
        let glied = |k: usize| self.panzer[k].ponton.as_ref();
        // ---- on the ground: up from it, the ferry is free
        let unten: Vec<(usize, usize)> = reihe.iter().flat_map(|x| [(x.0, 0), (x.0, 1)]).filter(|&(k, e)| glied(k).is_some_and(|q| q.rampen[e].soll && !q.rampen[e].angehoben)).collect();
        if !unten.is_empty() {
            if unten.iter().any(|&(k, e)| glied(k).is_some_and(|q| q.rampen[e].last > 100.0)) {
                return "Erst die Rampen räumen.";
            }
            for (k, e) in unten {
                if let Some(q) = self.panzer[k].ponton.as_mut() {
                    q.rampen[e].angehoben = true;
                }
            }
            return "Die Rampen heben sich …";
        }
        // ---- a bank within reach: down onto it; a ferry puts out the ones at its other end as well, held up, for the other bank
        let (vorn, hinten) = (reihe[0], reihe[reihe.len() - 1]);
        let enden = [vorn, (hinten.0, 1 - hinten.1)];
        let hat = |(k, e): (usize, usize)| glied(k).is_some_and(|q| q.rampen[e].soll);
        let reicht = enden.map(|(k, e)| (hat((k, e)) || self.koppelbar(k, e)) && self.rampe_reicht(sim, k, e));
        let voll = reihe.iter().any(|x| glied(x.0).is_some_and(|q| q.last > 300.0));
        if reicht != [false; 2] {
            // (as long as a battle tank and no longer than two of them)
            let a = self.panzer[i].bau.ponton.as_ref();
            let faehre = a.is_some_and(|a| FAEHRE.contains(&(a.teilung * reihe.len() as f64)));
            let mut soll: Vec<(usize, usize, bool)> = (0..2).filter(|&n| reicht[n] || faehre && self.koppelbar(enden[n].0, enden[n].1)).map(|n| (enden[n].0, enden[n].1, reicht[n])).collect();
            if reihe.len() == 1 && a.is_some_and(|a| !a.stuecke.is_empty()) {
                // (one crane, one end)
                soll.truncate(1);
            }
            if voll && soll.iter().any(|&(k, e, _)| !hat((k, e))) {
                return "Erst das Deck räumen.";
            }
            for (k, e, unten) in soll {
                if let Some(q) = self.panzer[k].ponton.as_mut() {
                    (q.rampen[e].soll, q.rampen[e].angehoben) = (true, !unten);
                }
            }
            return "Die Rampen werden gelegt …";
        }
        // ---- held up, no bank near: back into their places
        if !reihe.iter().any(|x| glied(x.0).is_some_and(|q| q.rampen.iter().any(|r| r.soll))) {
            return "Näher ans Ufer: die Rampen finden keinen festen Boden.";
        }
        if voll {
            return "Erst das Deck räumen.";
        }
        for (k, _) in reihe {
            if let Some(q) = self.panzer[k].ponton.as_mut() {
                q.einholen();
            }
        }
        "Die Rampen werden eingeholt …"
    }

    fn koppeln_taste(&mut self, sim: &mut Simulation, i: usize) -> &'static str {
        if !self.panzer[i].ponton.as_ref().is_some_and(|q| q.offen && q.schwimmt) {
            return "Erst ins Wasser fahren und die Schwimmkörper ausklappen.";
        }
        match self.kandidat(sim, i) {
            Some((a, b, Lage::Bereit)) => {
                self.koppeln(a, b);
                return "Die Glieder ziehen sich heran …";
            }
            Some((_, _, Lage::Weit(w))) if w < 6.0 && self.reihe(i).len() == 1 => return "Näher heran, dann V.",
            Some((_, _, Lage::Schraeg(_))) if self.reihe(i).len() == 1 => return "Gerade daneben legen, dann V.",
            Some((_, _, Lage::Verkehrt)) if self.reihe(i).len() == 1 => return "Der Bug muss in dieselbe Richtung zeigen.",
            _ => {}
        }
        self.teilen(sim, i)
    }

    /// let go: the shorter part of the row, seen from here
    pub(crate) fn teilen(&mut self, sim: &mut Simulation, i: usize) -> &'static str {
        let reihe = self.reihe(i);
        let Some(n) = reihe.iter().position(|x| x.0 == i) else { return "Hier ist nichts zum Koppeln." };
        if reihe.len() < 2 {
            let halb = self.schwimm.kupplungen.iter().any(|q| q.a.0 == i || q.b.0 == i);
            for e in 0..2 {
                self.glied_loesen(sim, i, e);
            }
            return if halb { "Abgebrochen." } else { "Hier ist nichts zum Koppeln." };
        }
        let (davor, danach) = (n, reihe.len() - 1 - n);
        let ende = if danach == 0 || davor != 0 && davor < danach { reihe[n].1 } else { 1 - reihe[n].1 };
        let nachbar = self.nachbar(i, ende);
        let voll = |k: usize| self.panzer[k].ponton.as_ref().is_some_and(|q| q.last > 300.0);
        if voll(i) || nachbar.is_some_and(voll) {
            return "Erst die Fahrbahn räumen.";
        }
        self.glied_loesen(sim, i, ende);
        "Gelöst."
    }

    // ---- a tick

    /// all the links, after the vehicles' own steps, before the physics'
    pub(crate) fn schwimmen(&mut self, sim: &mut Simulation, laute: &mut Vec<Laut>) {
        if self.panzer.iter().all(|p| p.ponton.is_none()) {
            return;
        }
        self.lasten(sim);
        self.bauleiten(sim);
        self.falten(sim, laute);
        self.leiten(sim);
        for i in 0..self.panzer.len() {
            let Some(mut q) = self.panzer[i].ponton.take() else { continue };
            self.glied(sim, i, &mut q);
            self.panzer[i].ponton = Some(q);
        }
        self.kupplungen_tick(sim, laute);
        self.beruehren(sim);
    }

    /// what the wheels on the plates pushed in this tick goes to the links
    fn lasten(&mut self, sim: &mut Simulation) {
        let mut wer: Vec<(BodyId, usize, usize)> = Vec::new();
        for (i, p) in self.panzer.iter().enumerate() {
            if let Some(q) = &p.ponton {
                wer.extend(q.platten.iter().map(|&(id, art)| (id, i, art)));
            }
        }
        let mut summe: Vec<[f64; 3]> = alloc::vec![[0.0; 3]; self.panzer.len()];
        for p in &self.panzer {
            for &(id, j, ort) in &p.drueckt {
                let Some(&(_, i, art)) = wer.iter().find(|w| w.0 == id) else { continue };
                let g = &self.panzer[i];
                let (mut j, mut ort) = (j, ort);
                if art >= PLATTE_RAMPE {
                    summe[i][1 + art - PLATTE_RAMPE] += j.y / (FALL * DT);
                }
                if art >= PLATTE_RAMPE && g.ponton.as_ref().is_some_and(|q| q.rampen[art - PLATTE_RAMPE].unten) {
                    // (the ground carries its share of what is on a ramp)
                    let Some(a) = g.bau.ponton.as_ref() else { continue };
                    let oben = g.lage(sim).transform_point(a.bahn(art - PLATTE_RAMPE, a.scharnier));
                    let weit = sqrt((ort.x - oben.x) * (ort.x - oben.x) + (ort.z - oben.z) * (ort.z - oben.z));
                    j = j * clamp(1.0 - weit / a.lang, 0.0, 1.0);
                    ort = oben;
                }
                sim.apply_impulse(g.koerper, -j, ort);
                summe[i][0] += j.y / (FALL * DT);
            }
        }
        for (p, [s, l, r]) in self.panzer.iter_mut().zip(summe) {
            if let Some(q) = p.ponton.as_mut() {
                (q.rampen[0].last, q.rampen[1].last) = (l, r);
                // (smoothed: a track's springs push unevenly)
                q.last += (s - q.last) * min(4.0 * DT, 1.0);
                if s == 0.0 && q.last < 20.0 {
                    q.last = 0.0;
                }
            }
        }
    }

    /// where the jets are to hold them: the keys move a row's places all together
    fn leiten(&mut self, sim: &Simulation) {
        for i in 0..self.panzer.len() {
            let l = self.panzer[i].lage(sim);
            let v = sim.velocity(self.panzer[i].koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO));
            let kann = self.panzer[i].faehrt();
            let Some(q) = self.panzer[i].ponton.as_mut() else { continue };
            if !q.schwimmt {
                q.halt = None;
                continue;
            }
            if q.halt.is_none() {
                let f = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
                q.halt = Some([l.pos.x, l.pos.z, yaw(f)]);
                q.fahrt = [v.0.dot(f), v.0.dot(l.rot.rotate(Vec3::X)), v.1.y];
            }
            let (vor, seite, quer) = q.will;
            if !kann {
                continue;
            }
            let reihe = self.verbund(i);
            let fest = reihe.iter().any(|x| self.panzer[x.0].ponton.as_ref().is_some_and(|q| !q.los()));
            let zieht = self.schwimm.kupplungen.iter().any(|q| !q.haelt() && reihe.iter().any(|x| x.0 == q.a.0 || x.0 == q.b.0));
            let gefragt = vor != 0.0 || seite != 0.0;
            if gefragt && fest && i == self.mein && self.panzer[i].ponton.as_ref().is_some_and(|q| !q.schritt.an()) {
                self.ansage = Some("Erst die Rampen einholen (T).");
            }
            // (what a boat pushes slows it, the boat itself does not)
            let n = reihe.iter().filter(|x| self.panzer[x.0].bau.ponton.as_ref().is_some_and(|a| !a.boot)).count().max(1) as f64;
            let (offen, tempo) = (self.panzer[i].ponton.as_ref().is_some_and(|q| q.offen), self.panzer[i].bau.wasser.tempo);
            let Some(t) = self.panzer[i].bau.ponton.as_ref().map(|a| a.tempo) else { continue };
            // (folded it is slim, alone it goes faster than in a row)
            let t = if offen { t.map(|t| t / (1.0 + 0.12 * (n - 1.0))) } else { [tempo[0], tempo[1], 0.4 * tempo[1]] };
            let frei = !fest && !zieht;
            let soll = [
                if !frei { 0.0 } else if vor > 0.0 { vor * t[0] } else { vor * t[1] },
                if frei && quer { -seite * t[2] } else { 0.0 },
                if frei && !quer { -seite * WENDET / (1.0 + 0.45 * (n - 1.0)) } else { 0.0 },
            ];
            let Some(q) = self.panzer[i].ponton.as_mut() else { continue };
            let traege = 1.0 / (1.0 + 0.10 * (n - 1.0));
            for (k, s) in soll.into_iter().enumerate() {
                q.fahrt[k] = hin(q.fahrt[k], s, if k == 2 { WENDET_AN } else { ANZUG } * traege * DT);
            }
            let f = q.fahrt;
            if f == [0.0; 3] {
                continue;
            }
            // ---- the place this one is held at, and how the others lie about it
            let Some(h) = q.halt else { continue };
            let (vorn, links) = (voraus(h[2]), voraus(h[2] + 0.5 * core::f64::consts::PI));
            let mut w = vorn * f[0] + links * f[1];
            // (held up by a bank the place does not run away from it)
            let voraus_um = Vec3::new(h[0] - l.pos.x, 0.0, h[1] - l.pos.z);
            if voraus_um.length() > 2.6 && voraus_um.dot(w) > 0.0 {
                w = Vec3::ZERO;
            }
            // (and it slows down before the bank: aground one side would be held up, the other pushed under)
            if self.panzer[i].ponton.as_ref().is_some_and(|q| q.offen) {
                let ganz = self.vor_dem_ufer(sim, &reihe, w);
                // (held up at the bank it still goes along it, or out from it)
                w = if ganz.length() > 0.02 || w.length() < 0.05 { ganz } else {
                    let teile = [Vec3::new(w.x, 0.0, 0.0), Vec3::new(0.0, 0.0, w.z)].map(|t| self.vor_dem_ufer(sim, &reihe, t));
                    if teile[0].length() > teile[1].length() { teile[0] } else { teile[1] }
                };
            }
            let ist = yaw(l.rot.rotate(Vec3::new(0.0, 0.0, 1.0)));
            let dreht = if wickel(h[2] - ist).abs() > 0.30 && wickel(h[2] - ist) * f[2] > 0.0 { 0.0 } else { f[2] * DT };
            self.ruecken(&reihe, h, [w.x * DT, w.z * DT, dreht]);
        }
    }

    /// their places move together: so far, turned about one of them (x, z, yaw)
    pub(crate) fn ruecken(&mut self, wer: &[(usize, usize)], um: [f64; 3], [dx, dz, dreht]: [f64; 3]) {
        let (s, c) = sincos(dreht);
        for &(k, _) in wer {
            if let Some((q, x)) = self.panzer[k].ponton.as_mut().and_then(|q| q.halt.map(|x| (q, x))) {
                // (turned about the upright: x' = c x + s z, z' = c z - s x)
                let (a, b) = (x[0] - um[0], x[1] - um[1]);
                q.rueckt([c * a + s * b - a + dx, c * b - s * a - b + dz, dreht]);
            }
        }
    }

    /// how fast a row may go that way: towards shallow water slower and slower, at last not at all
    fn vor_dem_ufer(&self, sim: &Simulation, reihe: &[(usize, usize)], w: Vec3) -> Vec3 {
        let schnell = w.length();
        if schnell < 1e-6 {
            return w;
        }
        let hin = w * (1.0 / schnell);
        let mut darf = schnell;
        for &(k, _) in reihe {
            let p = &self.panzer[k];
            let Some(a) = p.bau.ponton.as_ref() else { continue };
            let l = p.lage(sim);
            for &(x, z) in if a.quer { &QUER[..] } else { &LAENGS } {
                let Some(unten) = a.tiefe(&p.wasser.rumpf.kaesten, x * a.umriss[0], z * a.umriss[1]) else { continue };
                let ort = l.transform_point(Vec3::new(x * a.umriss[0], unten, a.umriss[2] + z * a.umriss[1]));
                if (ort - l.pos).dot(hin) < 0.0 {
                    continue;
                }
                for (weit, v) in [(0.4, 0.0), (1.4, 0.35), (2.8, 0.8)] {
                    let q = ort + hin * weit;
                    if darf > v && sim.world().ray_cast(Vec3::new(q.x, ort.y + 2.0, q.z), -Vec3::Y, 2.25, &Filter::mask(EBENE_WELT)).is_some() {
                        darf = v;
                        break;
                    }
                }
            }
        }
        hin * darf
    }

    /// one link: its floats, its plates, its ramps, what runs in, its jets
    fn glied(&mut self, sim: &mut Simulation, i: usize, q: &mut Box<Ponton>) {
        let bau = self.panzer[i].bau.clone();
        let Some(a) = bau.ponton.as_ref() else { return };
        let l = self.panzer[i].lage(sim);
        let masse = bau.w.masse;
        if self.panzer[i].zerstoert() {
            q.weg(sim);
            q.platten.clear();
            // (it sinks alone, without the water that went along with it)
            let koerper = self.panzer[i].koerper;
            if a.mitwasser > 0.0 && sim.mass(koerper).is_some_and(|m| m.mass > masse + 1.0) {
                schwer(sim, koerper, masse, crate::panzer::traegheit(&bau, 2.0 * a.umriss[0], 2.0 * a.umriss[1]), None);
            }
            (q.schwimmt, q.offen, q.rampen, q.teile, q.halt, q.schub) = (false, false, Default::default(), [None; STUECKE], None, [0.0; 2]);
            q.schritt = Default::default();
            return;
        }
        if self.panzer[i].fracht.is_some() {
            // (faltbruecke.rs) it lies folded on its lorry
            (q.schwimmt, q.offen, q.aus, q.halt, q.schub) = (false, false, false, None, [0.0; 2]);
            return;
        }
        let gekoppelt = [0, 1].map(|e| self.nachbar(i, e).is_some());
        let p = &mut self.panzer[i];
        // ---- does it float: no wheel bears any more
        let traegt = p.ketten.iter().any(|k| k.rollen.iter().any(|r| r.traegt));
        q.frei_seit = if traegt { 0 } else { q.frei_seit.saturating_add(1) };
        let verdraengt = p.wasser.nass.map_or(0.0, |n| n.verdraengt);
        if q.schwimmt {
            // (a flat light one may leap out of the water for a moment)
            q.trocken = if verdraengt > 0.35 * masse { 0 } else { q.trocken.saturating_add(1) };
            q.schwimmt = q.trocken <= if a.gefaltet > 0 { 60 } else { 0 } && (q.offen || !traegt);
        } else {
            q.schwimmt = verdraengt > 0.80 * masse && q.frei_seit > 12;
        }
        if q.schwimmt {
            p.offen = false;
        }
        // ---- the floats
        let tuer = bau.gelenke.iter().zip(&p.gelenke).all(|(g, w)| g.nutzen != crate::bauart::Nutzen::Auf || *w == g.ruhe);
        if !q.schwimmt && !q.offen {
            q.aus = false;
        }
        // (one a ramp is folded under is that ramp's while it goes out and in)
        let rampen = q.rampen;
        let gehoben = |k: usize| a.klappen.iter().any(|x| x.hebt.is_some_and(|h| h.0 == k) && rampen[x.ende].legt > 0.0);
        let weg = |w: &[f64], k: usize| (w[k] - bau.gelenke[k].ruhe) / (bau.gelenke[k].bis - bau.gelenke[k].ruhe);
        for (n, &k) in a.schwimmer.iter().enumerate().filter(|&(_, &k)| tuer && !gehoben(k)) {
            let g = &bau.gelenke[k];
            let mut ziel = if q.aus { g.bis } else { g.ruhe };
            // (what hangs on another float follows it out, and goes in before it)
            let mut frei = if q.aus {
                !matches!(g.an, An::Gelenk(e) if a.schwimmer.contains(&e) && weg(&p.gelenke, e) < 0.6)
            } else {
                a.schwimmer.iter().all(|&c| bau.gelenke[c].an != An::Gelenk(k) || p.gelenke[c] == bau.gelenke[c].ruhe)
            };
            // (first the crane's boom out of the way of the floats that come in)
            frei &= q.aus || q.haken.is_none() && a.kran.is_none_or(|c| p.gelenke[c.0[0]] == bau.gelenke[c.0[0]].ruhe);
            // (one over the other: the next one waits until the one before it is out of its way)
            if a.folge {
                frei &= if q.aus { n == 0 || weg(&p.gelenke, a.schwimmer[n - 1]) > 0.45 } else { a.schwimmer.get(n + 1).is_none_or(|&c| weg(&p.gelenke, c) < 0.55) };
            }
            // (in the way of the ramp folded beneath it: the float waits half-way, the ramp opens, it swings, the ramp closes, the float goes on)
            for x in &a.klappen {
                let (Some((h, _)), Some(raum)) = (x.hebt, &x.raum) else { continue };
                if h == k && !(raum.da(&bau.gelenke, &p.gelenke, q.aus) && p.gelenke[x.gelenk] == bau.gelenke[x.gelenk].ruhe) {
                    (ziel, frei) = (raum.bei, true);
                } else if raum.gelenke.contains(&k) {
                    frei = p.gelenke[h] == raum.bei && p.gelenke[x.gelenk] == raum.auf || p.gelenke[k] == ziel;
                }
            }
            if frei {
                p.gelenke[k] = hin(p.gelenke[k], ziel, g.tempo * DT);
            }
        }
        let offen = q.schwimmt || q.offen;
        q.offen = offen && a.schwimmer.iter().all(|&k| gehoben(k) || p.gelenke[k] == bau.gelenke[k].bis);
        a.kaesten(&bau.wasser.rumpf, &bau.gelenke, &p.gelenke, &mut p.wasser.rumpf.kaesten);
        if a.gefaltet > 0 {
            // (its hull is nothing but its floats: what of them is steel)
            p.wasser.rumpf.fest = clamp(masse / crate::wasser::STAHL / max(p.wasser.rumpf.raum(), 1e-6), 0.0, 1.0);
        }
        for &(k, e) in &a.riegel {
            let g = &bau.gelenke[k];
            p.gelenke[k] = hin(p.gelenke[k], if gekoppelt[e] { g.bis } else { g.ruhe }, g.tempo * DT);
        }
        // ---- the water: over its deck it runs in, a hole lets it in, the pumps get it out
        let spiegel = p.wasser.spiegel.unwrap_or(f64::NEG_INFINITY);
        q.frei = if q.schwimmt { l.transform_point(a.bahn(0, 0.0)).y - spiegel } else { 0.0 };
        let loch = clamp((0.75 - p.schaden.struktur) / 0.75, 0.0, 1.0);
        // (corner by corner: heeled over, one side goes under first)
        let ueber = if q.schwimmt && q.offen {
            let (h, lang) = (Vec3::new(a.umriss[0], a.hoehe, 0.0), 0.68 * a.umriss[1]);
            let ecke = |x: f64, z: f64| clamp((spiegel - a.ueberspuelt - l.transform_point(Vec3::new(x * h.x, h.y, a.umriss[2] + z * lang)).y) / 0.35, 0.0, 1.0);
            0.25 * (ecke(1.0, 1.0) + ecke(1.0, -1.0) + ecke(-1.0, 1.0) + ecke(-1.0, -1.0))
        } else {
            0.0
        };
        p.wasser.leck = 9.0 * ueber + 1.1 * loch - 0.25;
        // ---- the ramps
        self.rampen_tick(sim, i, q, &l);
        // ---- on the ground the ramps' rams prop up the end they hang at: it dips less under what drives over it
        for (e, r) in q.rampen.iter_mut().enumerate() {
            if !r.unten {
                r.stuetze = None;
                continue;
            }
            // (a long one sinks as a whole under what stands in its middle: only what its end dips more than that is held up)
            let ort = l.transform_point(a.bahn(e, a.scharnier));
            let koerper = self.panzer[i].koerper;
            let (y0, v0) = if a.quer || a.gefaltet > 0 { (0.0, 0.0) } else { (l.pos.y, sim.velocity_at(koerper, l.pos).map_or(0.0, |v| v.y)) };
            let hoch = *r.stuetze.get_or_insert(ort.y - y0) + y0;
            let v = sim.velocity_at(koerper, ort).map_or(0.0, |v| v.y) - v0;
            let stark = max(a.teilung / STUETZE_BIS, 1.0) * a.stuetzt;
            let kraft = clamp(stark * STUETZE[0] * (hoch - ort.y - 0.12 * v), 0.0, stark * STUETZE[1]);
            sim.apply_impulse(koerper, Vec3::Y * (kraft * f64::from(u8::from(hoch > ort.y)) * DT), ort);
        }
        // ---- its plates
        self.platten(sim, i, q, &l);
        if a.mitwasser > 0.0 && !q.platten.is_empty() {
            // (the water that goes along with it weighs nothing)
            let k = self.panzer[i].koerper;
            if let Some(m) = sim.iso(k).zip(sim.mass(k)).map(|(b, m)| b.transform_point(m.center)) {
                sim.apply_force(k, Vec3::Y * (a.mitwasser * FALL), m);
            }
        }
        // ---- the jets
        self.strahlen(sim, i, q, &l);
    }

    /// the ramps on their way
    fn rampen_tick(&mut self, sim: &Simulation, i: usize, q: &mut Ponton, l: &Iso) {
        let bau = self.panzer[i].bau.clone();
        let Some(a) = bau.ponton.as_ref() else { return };
        if !q.offen {
            q.rampen[0].soll = false;
            q.rampen[1].soll = false;
        }
        if !a.stuecke.is_empty() {
            self.rampenkran_tick(sim, i, q, l, a);
        }
        for k in &a.klappen {
            self.klappe_tick(sim, i, q, l, a, k);
            let w = &mut self.panzer[i].gelenke;
            for &m in &k.mit {
                w[m] = w[k.gelenk];
            }
        }
    }

    /// how the ramps at an end point: down to the ground there, or held up -> whether there is ground for them
    fn neigen(sim: &Simulation, a: &Angaben, l: &Iso, r: &mut Rampe, ende: usize) -> bool {
        let ziel = if r.angehoben { None } else { rampe_lage(sim, a, l, ende) };
        let neigung = if r.angehoben { Some(-a.gehoben * GRAD) } else { ziel.as_ref().map(|r| r.neigung) };
        r.unten = false;
        if let Some(w) = neigung {
            // (it follows the ground softly while the link rises and sinks; up and down its rams take their time)
            let weit = (w - r.neigung).abs();
            r.neigung = if r.legt < 1.0 { w } else { hin(r.neigung, w, if weit > 0.30 { 0.16 } else if r.angehoben || weit > 0.03 { 0.045 } else { 0.25 } * DT) };
            r.unten = !r.angehoben && (w - r.neigung).abs() < 0.015;
        }
        r.angehoben || ziel.is_some_and(|r| r.reicht)
    }

    /// ramps in pieces: one after the other, each up from its place, over, down; the crane that carries them serves one end at a time
    fn rampenkran_tick(&mut self, sim: &Simulation, i: usize, q: &mut Ponton, l: &Iso, a: &Angaben) {
        let bau = self.panzer[i].bau.clone();
        let p = &mut self.panzer[i];
        let an = (0..2).find(|&e| q.rampen[e].legt > 0.0).or_else(|| (0..2).find(|&e| q.rampen[e].soll));
        let Some(ende) = an.or(q.haken.map(|_| 0)) else {
            // (the crane back into its place; its boom stands off the road while there is one)
            q.teile = [None; STUECKE];
            for k in a.kran.iter().flat_map(|k| &k.0).chain(&a.hubboden) {
                let ziel = if q.offen && q.aus && a.kran.is_some_and(|c| c.0[0] == *k) { KRAN_STEHT } else { bau.gelenke[*k].ruhe };
                p.gelenke[*k] = hin(p.gelenke[*k], ziel, bau.gelenke[*k].tempo * DT);
            }
            return;
        };
        if let (Some((k, _)), None) = (a.kran, q.haken) {
            // (from there it begins)
            p.gelenke[k[0]] = hin(p.gelenke[k[0]], KRAN_STEHT, bau.gelenke[k[0]].tempo * DT);
            if p.gelenke[k[0]] != KRAN_STEHT {
                return;
            }
        }
        let ab = q.rampen[ende].soll;
        let boden = Self::neigen(sim, a, l, &mut q.rampen[ende], ende);
        let legt = q.rampen[ende].legt;
        let mut kommt = 1.0;
        let stuecke: Vec<(usize, Stueck)> = a.stuecke.iter().copied().enumerate().filter(|(_, s)| s.ende.is_none_or(|e| e == ende)).collect();
        if !stuecke.is_empty() {
            let n = stuecke.len() as f64;
            let rampe = rampe_iso(a, l, ende, q.rampen[ende].neigung);
            // (where they lie stowed: on a floor that is down)
            let mut ruhig = p.gelenke.clone();
            if let Some(h) = a.hubboden {
                ruhig[h] = bau.gelenke[h].ruhe;
            }
            let mut haken = None;
            q.teile = [None; STUECKE];
            let dran = if ab { (legt * n) as usize } else { ((legt * n - 1e-9).max(0.0)) as usize }.min(stuecke.len() - 1);
            for (nr, (k, s)) in stuecke.iter().enumerate() {
                let u = clamp(legt * n - nr as f64, 0.0, 1.0);
                let ruht = Iso::IDENTITY.mul(&l.inv_mul(&gelenk_iso(&bau, l, p.turm, p.rohr, &ruhig, s.gelenk)));
                let liegt = l.inv_mul(&rampe.mul(&Iso::new(Vec3::new(a.spuren.get(nr).copied().unwrap_or(0.0), 0.0, 0.5 * a.lang), Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), s.dreh))));
                let weg = tragen(&ruht, &liegt, u);
                if u > 0.0 {
                    q.teile[*k] = Some(weg);
                }
                if nr == dran {
                    haken = Some(weg.pos + Vec3::new(0.0, GEHAENGE, 0.0));
                }
                if s.ende.is_none() {
                    if let Some(h) = a.hubboden {
                        p.gelenke[h] = hin(p.gelenke[h], if u > 0.3 { bau.gelenke[h].bis } else { bau.gelenke[h].ruhe }, bau.gelenke[h].tempo * DT);
                    }
                }
            }
            if let (Some((k, kurz)), Some(ziel)) = (&a.kran, haken) {
                let fuss = l.inverse_transform_point(gelenk_iso(&bau, l, p.turm, p.rohr, &p.gelenke, k[1]).pos);
                let fertig = if ab { legt >= 1.0 } else { legt <= 0.0 };
                let heim = fuss + Vec3::new(*kurz, 0.0, 0.0);
                let jetzt = q.haken.unwrap_or(heim);
                let soll = if fertig { heim } else { ziel };
                let d = soll - jetzt;
                let weit = d.length();
                let neu = if weit <= HAKEN * DT { soll } else { jetzt + d * (HAKEN * DT / weit) };
                q.haken = if fertig && weit <= HAKEN * DT { None } else { Some(neu) };
                kommt = if (soll - neu).length() < 0.30 { 1.0 } else { 0.0 };
                kran(&bau.gelenke, k, *kurz, fuss, neu, &mut p.gelenke);
            }
        }
        let r = &mut q.rampen[ende];
        if ab && !boden && r.legt < 1.0 {
            // (nothing to lie on any more)
            r.soll = false;
        }
        r.legt = clamp(r.legt + kommt * if ab { DT } else { -DT } / RAMPE_ZEIT, 0.0, 1.0);
    }

    /// a ramp on joints of its own: what unfolds first, then it comes down; one folded under a float comes out while that is raised
    fn klappe_tick(&mut self, sim: &Simulation, i: usize, q: &mut Ponton, l: &Iso, a: &Angaben, k: &Klappe) {
        let bau = self.panzer[i].bau.clone();
        let g = &bau.gelenke;
        let w = &mut self.panzer[i].gelenke;
        let r = &mut q.rampen[k.ende];
        let ab = r.soll;
        let geht = |w: &mut [f64], n: usize, ziel: f64| -> bool {
            w[n] = hin(w[n], ziel, g[n].tempo * DT);
            w[n] == ziel
        };
        if !ab && r.legt <= 0.0 {
            // (at rest)
            for &n in &k.vorher {
                geht(w, n, g[n].ruhe);
            }
            // (it makes room for what swings past it)
            let platz = k.raum.as_ref().zip(k.hebt).filter(|(m, h)| w[h.0] == m.bei && !m.da(g, w, q.aus)).map(|(m, _)| m.auf);
            geht(w, k.gelenk, platz.unwrap_or(g[k.gelenk].ruhe));
            return;
        }
        let boden = Self::neigen(sim, a, l, r, k.ende);
        let liegt = clamp(k.eben + k.sinn * r.neigung, min(g[k.gelenk].von, g[k.gelenk].bis), max(g[k.gelenk].von, g[k.gelenk].bis));
        let da = if ab {
            let mut frei = true;
            for &v in &k.vorher {
                frei &= geht(w, v, g[v].bis);
            }
            match k.hebt {
                // (up, out, down with it, then it follows the ground)
                Some((h, hoch)) if frei => {
                    if (w[k.gelenk] - k.eben).abs() > 0.21 {
                        if geht(w, h, hoch) {
                            geht(w, k.gelenk, k.eben);
                        }
                        false
                    } else if !geht(w, h, g[h].bis) {
                        geht(w, k.gelenk, k.eben);
                        false
                    } else {
                        geht(w, k.gelenk, liegt)
                    }
                }
                None if frei && k.nachher.iter().all(|&n| w[n] == g[n].bis) => geht(w, k.gelenk, liegt),
                // (up first; standing it unfolds)
                None if frei => {
                    if geht(w, k.gelenk, k.ab) {
                        for &n in &k.nachher {
                            geht(w, n, g[n].bis);
                        }
                    }
                    false
                }
                _ => false,
            }
        } else {
            let mut zu = w[k.gelenk] == g[k.gelenk].ruhe;
            match k.hebt {
                Some((h, hoch)) if !zu => {
                    if w[h] == hoch {
                        geht(w, k.gelenk, g[k.gelenk].ruhe);
                    } else if geht(w, k.gelenk, k.eben) {
                        geht(w, h, hoch);
                    }
                }
                Some((h, _)) => zu = geht(w, h, g[h].bis),
                None if k.nachher.iter().all(|&n| w[n] == g[n].ruhe) => zu = geht(w, k.gelenk, g[k.gelenk].ruhe),
                None => {
                    zu = false;
                    if geht(w, k.gelenk, k.ab) {
                        for &n in &k.nachher {
                            geht(w, n, g[n].ruhe);
                        }
                    }
                }
            }
            if zu {
                for &v in &k.vorher {
                    zu &= geht(w, v, g[v].ruhe);
                }
            }
            zu
        };
        // (how far it is, for whoever asks: all of it once it lies)
        r.legt = match (ab, da || r.legt >= 1.0 && (w[k.gelenk] - liegt).abs() < 0.05) {
            (true, true) => 1.0,
            (true, false) => min(max(r.legt, 0.01) + 0.03 * DT, 0.95),
            (false, _) if da => 0.0,
            (false, _) => clamp(r.legt - 0.02 * DT, 0.01, 0.95),
        };
        if ab && !boden && r.legt < 1.0 {
            r.soll = false;
        }
    }

    /// the plates one drives and walks on, where it will be after the step
    fn platten(&mut self, sim: &mut Simulation, i: usize, q: &mut Ponton, l: &Iso) {
        let bau = self.panzer[i].bau.clone();
        // (a boat has no road)
        let Some(a) = bau.ponton.as_ref().filter(|a| !a.deck.is_empty()) else { return };
        let koerper = self.panzer[i].koerper;
        if !(q.offen && q.schwimmt) {
            if !q.platten.is_empty() {
                q.weg(sim);
                q.platten.clear();
                sim.set_layers(koerper, EBENE_PANZER, crate::fracht::maske(&bau));
                schwer(sim, koerper, bau.w.masse, crate::panzer::traegheit_wanne(&bau), (a.gefaltet > 0).then_some(crate::panzer::SCHWERPUNKT - bau.mitte.y));
            }
            return;
        }
        if q.platten.is_empty() {
            // (its box reaches over the road: from now on the plates stand for it)
            sim.set_layers(koerper, EBENE_RUMPF, EBENE_WELT | EBENE_TUER | EBENE_AUTO);
            sim.set_world_motion(true);
            // (its floats lie far out, and the water beside them moves along: it rolls and turns that much more slowly)
            let masse = bau.w.masse + a.mitwasser;
            schwer(sim, koerper, masse, crate::panzer::traegheit(&bau, 2.0 * a.umriss[0], 2.0 * a.umriss[1]).scale(masse / bau.w.masse), (a.gefaltet > 0).then_some(0.6 * a.hoehe - bau.mitte.y));
        }
        let (v, w) = sim.velocity(koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO));
        // (its middle goes on with its speed, it turns on)
        let mitte = sim.iso(koerper).map_or(l.pos, |b| b.transform_point(sim.mass(koerper).map_or(Vec3::ZERO, |m| m.center)));
        let dreh = Quat::from_scaled_axis(w * DT);
        let dann = Iso::new(mitte + v * DT + dreh.rotate(l.pos - mitte), dreh.mul(l.rot));
        let rampen = q.rampen;
        let rampe = |e: usize| {
            let r = rampe_iso(a, &dann, e, rampen[e].neigung);
            (PLATTE_RAMPE + e, r.mul(&Iso::at(Vec3::new(0.0, -0.12, 0.5 * a.lang))), Vec3::new(a.halb, 0.12, 0.5 * a.lang))
        };
        let teile = a.deck.iter().map(|&(m, h)| (0, dann.mul(&Iso::at(m)), h));
        let enden = a.enden.iter().enumerate().flat_map(|(e, v)| v.iter().map(move |&(m, h)| (e, m, h)));
        // (an end's plates make room as soon as its ramp is over them; those of a float that is raised for its ramp are away so long)
        let gelenke = &self.panzer[i].gelenke;
        let da = [0, 1].map(|e| match a.klappen.iter().find_map(|k| k.hebt.filter(|_| k.ende == e)) {
            Some((h, _)) => gelenke[h] == bau.gelenke[h].bis,
            // (one of its own joints: it is hinged at the deck's edge)
            None => !rampen[e].ausgelegt() || a.klappen.iter().any(|k| k.ende == e),
        });
        let enden = enden.filter(|&(e, _, _)| da[e]).map(|(e, m, h)| (1 + e, dann.mul(&Iso::at(m)), h));
        let soll: Vec<(usize, Iso, Vec3)> = teile.chain(enden).chain((0..2).filter(|&e| rampen[e].ausgelegt()).map(rampe)).collect();
        if q.platten.len() != soll.len() || q.platten.iter().zip(&soll).any(|(p, s)| p.1 != s.0) {
            q.weg(sim);
            q.platten.clear();
            for (art, o, h) in &soll {
                let k = RigidBody::kinematic(Shape::cuboid(*h), *o).with_layers(EBENE_DECK, EBENE_PANZER | EBENE_LADUNG).with_friction(0.6).with_user(PLATTE | (bau.w.masse + a.mitwasser) as u64);
                if let Ok(id) = sim.add(k) {
                    q.platten.push((id, *art));
                }
            }
        }
        for (&(id, _), (_, o, _)) in q.platten.iter().zip(&soll) {
            sim.move_kinematic(id, *o, DT);
        }
    }

    /// the jets hold it at its place
    fn strahlen(&mut self, sim: &mut Simulation, i: usize, q: &mut Ponton, l: &Iso) {
        let bau = self.panzer[i].bau.clone();
        let Some(a) = bau.ponton.as_ref() else { return };
        let p = &mut self.panzer[i];
        let (k, kann) = (p.koerper, p.faehrt());
        let (vorn, links) = (l.rot.rotate(Vec3::new(0.0, 0.0, 1.0)), l.rot.rotate(Vec3::X));
        let Some((v, w)) = sim.velocity(k) else { return };
        let Some(m) = sim.mass(k) else { return };
        let mitte = sim.iso(k).map_or(l.pos, |b| b.transform_point(m.center));
        let mut kraft = Vec3::ZERO;
        let mut moment = 0.0;
        if kann && q.schwimmt {
            if let Some(h) = q.halt {
                let schwer = m.mass + q.last;
                let d = Vec3::new(h[0] - l.pos.x, 0.0, h[1] - l.pos.z);
                let u = Vec3::new(v.x, 0.0, v.z);
                kraft = (d * (HAELT * HAELT) - u * (2.0 * HAELT)) * schwer;
                // (that place moves: they push as fast as it goes, or the link would lag behind)
                kraft += Vec3::new(q.rueckte[0], 0.0, q.rueckte[1]) * (2.0 * HAELT * schwer / DT);
                let grenze = SCHUB * if q.liegt() { 2.5 } else { 1.0 };
                let f = kraft.length();
                if f > grenze {
                    kraft = kraft * (grenze / f);
                }
                let traege = schwer * 17.0;
                let dw = wickel(h[2] - yaw(vorn));
                moment = clamp((dw * HAELT * HAELT + 2.0 * HAELT * (q.rueckte[2] / DT - w.y)) * traege, -DREHT, DREHT);
            }
        } else if kann && p.wasser.nass.is_some_and(|n| n.verdraengt > 0.15 * bau.w.masse) {
            // (half afloat on a ramp: the jets help the wheels)
            kraft = vorn * (q.will.0 * 0.45 * SCHUB - v.dot(vorn) * 0.12 * SCHUB) * f64::from(u8::from(q.will.0 != 0.0));
        }
        q.rueckte = [0.0; 3];
        if kraft != Vec3::ZERO {
            sim.apply_force(k, kraft, mitte);
        }
        if moment != 0.0 {
            sim.apply_torque(k, Vec3::new(0.0, moment, 0.0));
        }
        // ---- the picture: where the jets point (each has its share of the turn), how hard they push
        let n = a.strahlen.len().max(1) as f64;
        let (fx, fz) = (kraft.dot(links), kraft.dot(vorn));
        // (a link without an engine lies at its anchor, or a boat's jets do it)
        let motor = !bau.antriebslos();
        q.schub = if motor { [fx / SCHUB, fz / SCHUB] } else { [0.0; 2] };
        if a.boot {
            // (light as it is it needs little; what it pushes is moved by the same jets)
            q.schub = [q.schub[0] + 0.16 * q.fahrt[1], q.schub[1] + 0.16 * q.fahrt[0]];
        }
        for &s in &a.strahlen {
            let g = &bau.gelenke[s];
            let x = fx / n + if g.ort.z.abs() > 0.3 { moment / (n * g.ort.z) } else { 0.0 };
            if x * x + fz * fz / (n * n) > 9.0e6 {
                let soll = atan2(x, fz / n);
                let d = wickel(soll - p.gelenke[s]);
                p.gelenke[s] = wickel(p.gelenke[s] + clamp(d, -g.tempo * DT, g.tempo * DT));
            }
        }
        // (the motor for the ears)
        if q.schwimmt && kann && motor {
            let laut = min(kraft.length() / SCHUB + moment.abs() / DREHT * 0.5, 1.0);
            p.gas = max(p.gas, laut);
            let [leer, voll] = bau.w.drehzahl;
            p.drehzahl = max(p.drehzahl, leer + (voll - leer) * 0.8 * laut);
        }
    }

    /// what draws together, what holds, what breaks
    fn kupplungen_tick(&mut self, sim: &mut Simulation, laute: &mut Vec<Laut>) {
        let mut n = 0;
        while n < self.schwimm.kupplungen.len() {
            let q = self.schwimm.kupplungen[n].clone();
            let ganz = |k: usize| !self.panzer[k].zerstoert() && self.panzer[k].wasser.rumpf.voll < 0.5 && self.panzer[k].ponton.as_ref().is_some_and(|p| p.offen);
            if !ganz(q.a.0) || !ganz(q.b.0) {
                let war = q.gelenk.is_some();
                self.glied_loesen(sim, q.a.0, q.a.1);
                if war {
                    self.ansage = Some("Ein Glied sinkt: Die Brücke hat eine Lücke.");
                }
                continue;
            }
            n += 1;
            if q.gelenk.is_some() {
                continue;
            }
            let (Some((oa, ra)), Some((ob, rb))) = (self.ende(sim, q.a.0, q.a.1), self.ende(sim, q.b.0, q.b.1)) else { continue };
            self.schwimm.kupplungen[n - 1].seit += DT;
            let boot = [q.a.0, q.b.0].iter().any(|&k| self.panzer[k].bau.ponton.as_ref().is_some_and(|a| a.boot));
            if q.seit > ZU_LANGE && !q.boot {
                self.glied_loesen(sim, q.a.0, q.a.1);
                self.ansage = Some("Die Glieder finden nicht zueinander: neu ansetzen.");
                n -= 1;
                continue;
            }
            // ---- two lines between them, at both sides of the road
            let quer = Vec3::Y.cross(ra).normalize_or_zero();
            let quer_b = Vec3::Y.cross(rb).normalize_or_zero() * -1.0;
            let mut passt = true;
            // (light ones pull each other the more softly; a boat's knees stand nearer together)
            let leicht = [q.a.0, q.b.0].iter().filter_map(|&k| sim.mass(self.panzer[k].koerper)).fold(26_000.0, |m: f64, x| m.min(x.mass)) / 26_000.0;
            let halb = if boot { 0.9 } else { 2.4 };
            for s in [halb, -halb] {
                let (x, y) = (oa + quer * s, ob + quer_b * s);
                let d = y - x;
                let d = Vec3::new(d.x, 0.0, d.z);
                let (ka, kb) = (self.panzer[q.a.0].koerper, self.panzer[q.b.0].koerper);
                let v = sim.velocity_at(kb, y).unwrap_or(Vec3::ZERO) - sim.velocity_at(ka, x).unwrap_or(Vec3::ZERO);
                let v = Vec3::new(v.x, 0.0, v.z);
                let f = (d * 42_000.0 + v * 46_000.0) * leicht;
                // (they begin to pull softly)
                let f = f * (min(38_000.0 * leicht * min(0.05 + q.seit / 1.5, 1.0) / max(f.length(), 1e-6), 1.0) * DT);
                // (in the height of their middles: they do not heel)
                let tief = |n: usize, o: Vec3| {
                    let p = &self.panzer[n];
                    let mitte = if boot || p.bau.antriebslos() { sim.iso(p.koerper).zip(sim.mass(p.koerper)).map(|(i, m)| i.transform_point(m.center).y) } else { None };
                    Vec3::new(o.x, mitte.unwrap_or(o.y - 0.9), o.z)
                };
                let (tx, ty) = (tief(q.a.0, x), tief(q.b.0, y));
                sim.apply_impulse(ka, f, tx);
                sim.apply_impulse(kb, -f, ty);
                passt &= d.length() < EINGERASTET && v.length() < 0.05;
            }
            if q.boot {
                continue;
            }
            // ---- the one that is free is led to where it belongs, with its whole row
            let (fuehrt, folgt) = {
                let fest = |k: usize| {
                    let r = self.reihe(k);
                    if r.iter().any(|x| self.panzer[x.0].ponton.as_ref().is_some_and(|p| p.rampen.iter().any(|r| r.legt > 0.0))) || r.len() > 1 { 2 } else { i32::from(self.verbund(k).len() == 1) }
                };
                // (a boat goes to the link; of two links the one a boat holds)
                if boot || fest(q.a.0) > fest(q.b.0) { (q.a, q.b) } else { (q.b, q.a) }
            };
            self.anlegen(sim, fuehrt, folgt);
            if passt && boot {
                self.schwimm.kupplungen[n - 1].boot = true;
                laute.push(Laut { art: LautArt::Gurt, ort: oa });
                if [q.a.0, q.b.0].contains(&self.mein) {
                    self.ansage = Some("Das Boot hat das Glied.");
                }
            } else if passt {
                if let Some(j) = self.scharnier(sim, q.a, q.b) {
                    self.schwimm.kupplungen[n - 1].gelenk = Some(j);
                    laute.push(Laut { art: LautArt::Gurt, ort: oa });
                    if [q.a.0, q.b.0].contains(&self.mein) {
                        self.ansage = Some("Gekoppelt.");
                    }
                }
            }
        }
    }

    /// the place where a link has to be for its end to meet another's end
    pub(crate) fn platz_neben(&self, sim: &Simulation, wo: (usize, usize), wer: (usize, usize)) -> Option<[f64; 3]> {
        let (o, r) = self.ende(sim, wo.0, wo.1)?;
        let a = self.panzer[wer.0].bau.ponton.as_ref()?;
        // (its way out of that end looks back at the other)
        let r = Vec3::new(r.x, 0.0, r.z).normalize_or_zero();
        let e = a.raus(wer.1);
        // (the yaw at which its end's way is -r: ahead of the vehicle is +z)
        let g = wickel(yaw(-r) - yaw(e) + core::f64::consts::PI);
        let l = Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::Y, g + core::f64::consts::PI));
        let ende = l.transform_point(a.bahn(wer.1, a.weit(wer.1)));
        Some([o.x - ende.x, o.z - ende.z, g])
    }

    /// the place of the one that comes moves to where it belongs, its row's with it
    fn anlegen(&mut self, sim: &Simulation, wo: (usize, usize), wer: (usize, usize)) {
        let Some(z) = self.platz_neben(sim, wo, wer) else { return };
        let Some(h) = self.panzer[wer.0].ponton.as_ref().and_then(|q| q.halt) else { return };
        let (dx, dz) = (z[0] - h[0], z[1] - h[1]);
        let weit = sqrt(dx * dx + dz * dz);
        let k = min(0.45 * DT / max(weit, 1e-9), 1.0);
        let dw = clamp(wickel(z[2] - h[2]), -0.10 * DT, 0.10 * DT);
        let (s, c) = sincos(dw);
        for (n, _) in self.verbund(wer.0) {
            if let Some(q) = self.panzer[n].ponton.as_mut() {
                q.fahrt = [0.0; 3];
                if let Some(x) = q.halt {
                    let (a, b) = (x[0] - h[0], x[1] - h[1]);
                    q.rueckt([c * a + s * b - a + dx * k, c * b - s * a - b + dz * k, dw]);
                }
            }
        }
    }

    /// the hinge between two ends: it bends about the line across the road
    fn scharnier(&self, sim: &mut Simulation, a: (usize, usize), b: (usize, usize)) -> Option<JointId> {
        let frame = |(i, e): (usize, usize), sinn: f64| {
            let p = &self.panzer[i];
            let q = p.bau.ponton.as_ref()?;
            let raus = q.raus(e) * sinn;
            let quer = Vec3::Y.cross(raus);
            // (x across the road, y up, z out: about y from the vehicle's z to the way out)
            let rot = Quat::from_axis_angle(Vec3::Y, atan2(raus.x, raus.z));
            debug_assert!((rot.rotate(Vec3::X) - quer).length() < 1e-9);
            let ort = q.bahn(e, 0.5 * q.teilung) - Vec3::new(0.0, 0.7, 0.0) - p.bau.mitte;
            Some((p.koerper, Iso::new(ort, rot)))
        };
        let ((ka, fa), (kb, fb)) = (frame(a, 1.0)?, frame(b, -1.0)?);
        let kind = JointKind::Hinge { limits: Some((-KNICK * GRAD, KNICK * GRAD)), motor: None, spring: Some(Spring { target: 0.0, hertz: 2.2, damping_ratio: 0.9 }) };
        sim.add_joint_local(Joint { a: ka, b: kb, frame_a: fa, frame_b: fb, kind, collide_connected: false, user: 0 }).ok()
    }

    /// links that are not coupled push each other away with their floats: their bodies are only as wide as the hull
    fn beruehren(&mut self, sim: &mut Simulation) {
        struct Kasten2 {
            k: usize,
            m: Vec3,
            x: Vec3,
            z: Vec3,
            h: [f64; 2],
        }
        let mut alle: Vec<Kasten2> = Vec::new();
        for (k, p) in self.panzer.iter().enumerate() {
            let (Some(a), Some(q)) = (p.bau.ponton.as_ref(), p.ponton.as_ref()) else { continue };
            if !q.schwimmt {
                continue;
            }
            let l = p.lage(sim);
            let weit = a.schwimmer.iter().map(|&s| { let g = &p.bau.gelenke[s]; (p.gelenke[s] - g.ruhe) / (g.bis - g.ruhe) }).fold(0.0, f64::max);
            let schmal = p.bau.halb.x;
            // (one whose ends unfold is as long as its hull until then)
            let kurz = min(p.bau.halb.z, a.umriss[1]);
            alle.push(Kasten2 { k, m: l.transform_point(Vec3::new(0.0, 1.0, a.umriss[2])), x: l.rot.rotate(Vec3::X), z: l.rot.rotate(Vec3::new(0.0, 0.0, 1.0)), h: [schmal + (a.umriss[0] - schmal) * weit, kurz + (a.umriss[1] - kurz) * weit] });
        }
        // ---- the bank under a float: it runs up on it, and slides off
        for a in &alle {
            let p = &self.panzer[a.k];
            let Some(an) = p.bau.ponton.as_ref() else { continue };
            for &(x, z) in if an.quer { &[(1.0, 0.7), (1.0, 0.0), (1.0, -0.7), (-1.0, 0.7), (-1.0, 0.0), (-1.0, -0.7)][..] } else { &LAENGS } {
                let ort = a.m + a.x * (x * a.h[0]) + a.z * (z * a.h[1]);
                let Some(tief) = an.tiefe(&p.wasser.rumpf.kaesten, x * a.h[0], z * a.h[1]) else { continue };
                let unten = p.lage(sim).transform_point(Vec3::new(x * a.h[0], tief, an.umriss[2] + z * a.h[1])).y;
                let Some((_, h)) = sim.world().ray_cast(Vec3::new(ort.x, unten + 2.0, ort.z), -Vec3::Y, 2.0, &Filter::mask(EBENE_WELT)) else { continue };
                let v = sim.velocity_at(p.koerper, h.point).map_or(0.0, |v| v.dot(h.normal));
                let kraft = clamp(500_000.0 * (2.0 - h.t) - 50_000.0 * v, 0.0, 350_000.0);
                sim.apply_impulse(p.koerper, h.normal * (kraft * DT), h.point);
            }
        }
        for i in 0..alle.len() {
            for j in i + 1..alle.len() {
                let (a, b) = (&alle[i], &alle[j]);
                let d = b.m - a.m;
                if d.x * d.x + d.z * d.z > 4.0 * max(a.h[0] * a.h[0] + a.h[1] * a.h[1], b.h[0] * b.h[0] + b.h[1] * b.h[1]) || self.schwimm.kupplungen.iter().any(|q| [(q.a.0, q.b.0), (q.b.0, q.a.0)].contains(&(a.k, b.k))) {
                    continue;
                }
                let mut best = (f64::INFINITY, Vec3::ZERO);
                for n in [a.x, a.z, b.x, b.z] {
                    let n = Vec3::new(n.x, 0.0, n.z).normalize_or_zero();
                    let r = |q: &Kasten2| q.x.dot(n).abs() * q.h[0] + q.z.dot(n).abs() * q.h[1];
                    let s = d.dot(n);
                    let tief = r(a) + r(b) - s.abs();
                    if tief < best.0 {
                        best = (tief, if s < 0.0 { -n } else { n });
                    }
                }
                let (tief, n) = best;
                if tief <= 0.0 {
                    continue;
                }
                let (ka, kb) = (self.panzer[a.k].koerper, self.panzer[b.k].koerper);
                let v = (sim.velocity(kb).map_or(Vec3::ZERO, |v| v.0) - sim.velocity(ka).map_or(Vec3::ZERO, |v| v.0)).dot(n);
                let f = clamp(260_000.0 * tief - 60_000.0 * min(v, 0.0), 0.0, 260_000.0) * DT;
                let (pa, pb) = (sim.iso(ka).map_or(a.m, |i| i.pos), sim.iso(kb).map_or(b.m, |i| i.pos));
                sim.apply_impulse(ka, n * -f, pa - Vec3::new(0.0, 0.8, 0.0));
                sim.apply_impulse(kb, n * f, pb - Vec3::new(0.0, 0.8, 0.0));
            }
        }
    }

    /// what the driver of a link wants: the player's keys or its crew's (panzer.rs asks before the wheels turn)
    pub(crate) fn schwimm_will(&mut self, i: usize, vor: f64, seite: f64, quer: bool) {
        if let Some(q) = self.panzer[i].ponton.as_mut() {
            q.will = (clamp(vor, -1.0, 1.0), clamp(seite, -1.0, 1.0), quer);
        }
    }
}

/// where a link's ramps at an end would lie
struct Rampenlage {
    neigung: f64,
    /// their far end
    ende: Vec3,
    /// it finds ground at a slope they can lie on
    reicht: bool,
}

/// how steeply the ramps at an end must go down to lie on the ground (radians, down)
fn rampe_lage(sim: &Simulation, a: &Angaben, l: &Iso, ende: usize) -> Option<Rampenlage> {
    let oben = l.transform_point(a.bahn(ende, a.scharnier));
    let r = l.rot.rotate(a.raus(ende));
    let r = Vec3::new(r.x, 0.0, r.z).normalize_or_zero();
    let boden = |q: Vec3| sim.world().ray_cast(Vec3::new(q.x, oben.y + 6.0, q.z), -Vec3::Y, 20.0, &Filter::mask(EBENE_WELT)).map(|(_, h)| h.point.y);
    let mut w = 0.0;
    let mut unten = oben;
    // (its end moves a little as it goes down: twice is enough)
    for _ in 0..2 {
        let (_, c) = sincos(w);
        let q = oben + r * (a.lang * c);
        let y = boden(q)? + 0.05;
        let s = clamp((oben.y - y) / a.lang, -0.6, 0.6);
        w = atan2(s, sqrt(1.0 - s * s));
        unten = Vec3::new(q.x, y, q.z);
    }
    Some(Rampenlage { neigung: clamp(w, -STEIL[1] * GRAD, STEIL[0] * GRAD), ende: unten, reicht: w < STEIL[0] * GRAD && w > -STEIL[1] * GRAD })
}

/// another weight and resistance against turning (and another height of its middle), everything else as it was
fn schwer(sim: &mut Simulation, k: BodyId, masse: f64, traegheit: Mat3, hoch: Option<f64>) {
    if let Some(m) = sim.mass(k) {
        sim.set_mass(k, MassProps::new(masse, Vec3::new(m.center.x, hoch.unwrap_or(m.center.y), m.center.z), traegheit));
    }
}

/// the ramps' frame in the world: its beginning at the hinge, +z out along them, y up from them
pub fn rampe_iso(a: &Angaben, l: &Iso, ende: usize, neigung: f64) -> Iso {
    let r = l.rot.rotate(a.raus(ende));
    let rot = Quat::from_axis_angle(Vec3::Y, atan2(r.x, r.z)).mul(Quat::from_axis_angle(Vec3::X, neigung));
    Iso::new(l.transform_point(a.bahn(ende, a.scharnier)), rot)
}

/// a piece on its way from where it rests to where it lies: up, over, down (u: 0 .. 1)
fn tragen(ruht: &Iso, liegt: &Iso, u: f64) -> Iso {
    const HOCH: f64 = 1.25;
    let glatt = |x: f64| x * x * (3.0 - 2.0 * x);
    let hoch = glatt(clamp(u / 0.22, 0.0, 1.0)) * glatt(clamp((1.0 - u) / 0.22, 0.0, 1.0)) * HOCH;
    let k = glatt(clamp((u - 0.16) / 0.68, 0.0, 1.0));
    Iso::new(ruht.pos.lerp(liegt.pos, k) + Vec3::new(0.0, hoch, 0.0), game::nlerp(ruht.rot, liegt.rot, k))
}

/// the crane's joints for a place of its hook: it turns about the upright, lifts, draws out its two sections alike, the hook hangs down
fn kran(gelenke: &[Gelenk], k: &[usize; 5], kurz: f64, fuss: Vec3, haken: Vec3, w: &mut [f64]) {
    let d = haken - fuss;
    let flach = sqrt(d.x * d.x + d.z * d.z);
    let grenze = |n: usize, v: f64| clamp(v, min(gelenke[k[n]].von, gelenke[k[n]].bis), max(gelenke[k[n]].von, gelenke[k[n]].bis));
    let hebt = grenze(1, atan2(d.y, flach));
    w[k[0]] = yaw(d);
    w[k[1]] = hebt;
    let raus = 0.5 * max(d.length() - kurz, 0.0);
    w[k[2]] = grenze(2, raus);
    w[k[3]] = grenze(3, raus);
    w[k[4]] = grenze(4, 0.5 * core::f64::consts::PI + hebt);
}
