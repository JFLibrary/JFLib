// kran -- (Munster) the crane lorry: it stands on its outriggers, turns, raises and telescopes its boom and lifts what hangs on its hook
//
//   Kranbau       what the model's file says of it (KRAN in NAME_masse.jfs)
//   Kran          its state: how far it stands on its pads, how fast each lever's movement runs, the hook, the load
//   Last          what is slung: a load (ladung.rs) or a vehicle, where the slings meet over it
//   Kranstand     what its operator has to know (kran_hud.rs)
//   Kranbild      what the picture needs: the block where it swings, every rope and chain
//   impl Gefecht  kraene (before the physics' step), kraene_folgen (after it), anschlagen, loesen
//
// The upper carriage is the group `turm`, the boom `rohr`: hits and pictures know them from the tanks.  On its pads the chassis is held where it
// was levelled: gravity and the springs have nothing to say then, whatever the load weighs.
//
// The free hook is a point on a rope, reckoned here; it lies down on what is under it.  A slung load is the body it was, pulled by a rope
// from the boom's head to the place where its slings meet (a stiff spring that only pulls), so it swings, turns, lands and pushes by the physics'
// own rules.  The rope's pull is what the display weighs: a load too heavy never leaves the ground, the winch stops when the pull is as much
// as the table allows at that radius.  Whatever would make it more stops too; the way back is always free.  It never tips over.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{BodyId, Filter, Iso, Quat, RayHit, Shape, Simulation, Vec3};

use crate::bauart::{An, Antrieb, Bauart, Gelenk};
use crate::daten::Daten;
use crate::gefecht::Gefecht;
use crate::ladung::{Halt, EBENE_SCHUB, SORTEN};
use crate::panzer::{gelenk_iso, hin, rohr_iso, turm_iso, Befehl, Panzer, Platz};
use crate::spiel::DT;
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_LADUNG, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

/// how thick a crane's own ropes are against the tow rope the pictures draw (bild_panzer.rs `tau`, 44 mm): 20 mm, as in the block and on the drum
const HUBSEIL: f64 = 0.010 / 0.022;

const GRAD: f64 = core::f64::consts::PI / 180.0;
const SCHWERE: f64 = 9.81;

/// the rope as a spring: how fast a load would bounce on it (rad/s), how much of that is damped
const SEIL: f64 = 13.8;
const SEIL_DAEMPFT: f64 = 0.6;
/// how fast a load's and the empty hook's swinging dies (1/s), a load's turning and tilting under its slings
const PENDELN: f64 = 0.55;
const KIPPELN: f64 = 1.6;
/// the boom's head goes no faster than this (m/s), with a load on the hook this part of it
const SPITZE: f64 = 2.2;
const BELADEN: f64 = 0.6;
/// a movement is at its speed after so long, stands again after so long (s)
const ANLAUF: f64 = 1.1;
const AUSLAUF: f64 = 0.8;
/// the winch until the load hangs free (m/s)
const STRAFFEN: f64 = 0.08;
/// it is raised on its pads and let down in so long (s)
const HEBEZEIT: f64 = 3.5;
/// how far the hook may hang beside the middle of a load and of a vehicle to be slung to it (m), how high over the place where its slings meet
const NEBEN: [f64; 2] = [0.70, 1.20];
const DARUEBER: f64 = 2.5;
/// a load is turned by hand so fast (rad/s)
const DREHT: f64 = 22.0 * GRAD;
/// what the boom, its load's place and the pads feel for
const FEST: u32 = EBENE_WELT | EBENE_TUER | EBENE_PANZER | EBENE_AUTO | EBENE_DECK | EBENE_LADUNG;
const BODEN: u32 = EBENE_WELT | EBENE_TUER | EBENE_DECK;

/// what the model's file says of a crane
#[derive(Clone, Debug)]
pub struct Kranbau {
    /// each outrigger's beam and jack
    pub stuetzen: [[usize; 2]; 4],
    /// the pad's underside below the jack's origin, half its side; how high it stands on them over how it stands on its wheels
    pub fuss: f64,
    pub teller: f64,
    pub hebt: f64,
    /// the first of the boom's sections (the others go as far), how many there are, the hook
    pub teleskop: usize,
    pub stufen: f64,
    pub haken: usize,
    /// from the block's top to the hook's mouth (m); its mass (kg)
    pub flasche: f64,
    pub masse: f64,
    /// the boom's head with everything drawn in, in the frame of `rohr`
    pub kopf: Vec3,
    /// the operator's eyes in the frame of `turm`
    pub sitz: Vec3,
    /// the boom's box: half its width and height, the height of its middle, from where to where (drawn in); what swings round behind (middle, half)
    pub ausleger: [f64; 5],
    pub oberwagen: [Vec3; 2],
    /// the winch (`turm`), the sheave on the head (the last section)
    pub winde: Vec3,
    pub rolle: Vec3,
    /// how it lies while it drives (its turn, the boom's angle); between which turns the boom has to be how high to clear its own cab and body
    pub ruhe: [f64; 2],
    pub frei: Vec<[f64; 3]>,
    /// the boom's highest angle, how fast it turns and rises
    pub steigt: f64,
    pub tempo: [f64; 2],
    /// how much it lifts at which radius (m from the slewing ring's middle, kg)
    pub tragkraft: Vec<[f64; 2]>,
}

impl Kranbau {
    pub(crate) fn lesen(d: &Daten, gelenke: &[Gelenk]) -> Result<Option<Kranbau>, String> {
        let Some(g) = d.get("KRAN") else { return Ok(None) };
        let z = |n: &str| g.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("KRAN: {n} fehlt"));
        let v = |n: &str| g.get(n).and_then(|v| v.zahlen::<3>()).map(|a| Vec3::new(a[0], a[1], a[2])).ok_or_else(|| format!("KRAN: {n}: [x, y, z] erwartet"));
        let nach = |n: &str| gelenke.iter().position(|g| g.name == n).ok_or_else(|| format!("KRAN: das Gelenk {n} gibt es nicht"));
        let name = |n: &str| g.get(n).and_then(|v| v.text()).ok_or_else(|| format!("KRAN: {n} fehlt"));
        let mut stuetzen = [[0; 2]; 4];
        let l = g.get("stuetzen").and_then(|v| v.liste()).filter(|l| l.len() == 4).ok_or("KRAN: vier stuetzen erwartet")?;
        for (s, e) in stuetzen.iter_mut().zip(l) {
            for (k, x) in s.iter_mut().enumerate() {
                *x = nach(e.liste().and_then(|l| l.get(k)).and_then(|v| v.text()).ok_or("KRAN: stuetzen: [Träger, Stempel] erwartet")?)?;
            }
        }
        let (teleskop, haken) = (nach(name("teleskop")?)?, nach(name("haken")?)?);
        // (the head: every section's beginning after the other, all of them along the boom)
        let mut kopf = gelenke[haken].ort;
        let mut an = gelenke[haken].an;
        while let An::Gelenk(k) = an {
            kopf = kopf + gelenke[k].ort;
            an = gelenke[k].an;
        }
        if an != An::Rohr {
            return Err(String::from("KRAN: der Haken hängt nicht am Ausleger"));
        }
        let stufen = 1.0 + gelenke.iter().filter(|g| g.wie == Some(teleskop)).count() as f64;
        let [flasche, masse] = g.get("flasche").and_then(|v| v.zahlen::<2>()).ok_or("KRAN: flasche: [Länge, Masse] erwartet")?;
        let ober = g.get("oberwagen").and_then(|v| v.liste()).ok_or("KRAN: oberwagen fehlt")?;
        let teil = |k: usize| ober.get(k).and_then(|v| v.zahlen::<3>()).map(|a| Vec3::new(a[0], a[1], a[2])).ok_or("KRAN: oberwagen: [Mitte, halbe Größe] erwartet");
        let mut tragkraft = Vec::new();
        for e in g.get("tragkraft").and_then(|v| v.liste()).unwrap_or(&[]) {
            tragkraft.push(e.zahlen::<2>().ok_or("KRAN: tragkraft: [Ausladung, kg] erwartet")?);
        }
        if tragkraft.len() < 2 || tragkraft.windows(2).any(|w| w[1][0] <= w[0][0] || w[1][1] >= w[0][1]) {
            return Err(String::from("KRAN: tragkraft: je weiter, desto weniger"));
        }
        let tempo = g.get("tempo").and_then(|v| v.zahlen::<2>()).ok_or("KRAN: tempo: [Drehen, Heben] erwartet")?;
        Ok(Some(Kranbau {
            stuetzen,
            fuss: z("fuss")?,
            teller: z("teller")?,
            hebt: z("hebt")?,
            teleskop,
            stufen,
            haken,
            flasche,
            masse,
            kopf,
            sitz: v("sitz")?,
            ausleger: g.get("ausleger").and_then(|v| v.zahlen::<5>()).ok_or("KRAN: ausleger: fünf Zahlen erwartet")?,
            oberwagen: [teil(0)?, teil(1)?],
            winde: v("winde")?,
            rolle: v("rolle")?,
            ruhe: g.get("ruhe").and_then(|v| v.zahlen::<2>()).unwrap_or([0.0; 2]).map(|w| w * GRAD),
            frei: g.get("frei").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.zahlen::<3>()).map(|f| f.map(|w| w * GRAD)).collect(),
            steigt: z("steigt")? * GRAD,
            tempo: tempo.map(|t| t * GRAD),
            tragkraft,
        }))
    }

    /// so high the boom has to be for a turn past its own cab and body
    fn drueber(&self) -> f64 {
        self.frei.iter().fold(0.0, |a, f| f64::max(a, f[2]))
    }

    /// the boom would lie in its own cab or body (its turn, its angle)
    fn im_wagen(&self, dreht: f64, hoch: f64) -> bool {
        self.frei.iter().any(|f| hoch < f[2] && [dreht, dreht + core::f64::consts::TAU].iter().any(|w| *w > f[0] && *w < f[1]))
    }

    /// what it lifts at a radius (kg): between the table's rows on a line, nothing beyond its last one
    pub fn traegt(&self, weit: f64) -> f64 {
        let t = &self.tragkraft;
        if weit <= t[0][0] {
            return t[0][1];
        }
        t.windows(2).find(|w| weit <= w[1][0]).map_or(0.0, |w| w[0][1] + (w[1][1] - w[0][1]) * (weit - w[0][0]) / (w[1][0] - w[0][0]))
    }
}

/// what hangs on the hook
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Was {
    /// its number in Ladung::stuecke
    Stueck(usize),
    /// its number in Gefecht::panzer
    Panzer(usize),
    /// its number in Aufsaetze::alle: a container, a flat rack (aufsatz_kran.rs)
    Aufsatz(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Last {
    pub was: Was,
    koerper: BodyId,
    /// where the slings meet over it, in its body's frame; how heavy it is (kg), how hard it is to turn (kg m²)
    punkt: Vec3,
    pub masse: f64,
    traege: f64,
    /// the picture: the slings' upper ends lie so far over its top, they go down to these places (its body's frame: along the top's edge, below)
    hoch: f64,
    ecken: [[Vec3; 2]; 4],
    traverse: bool,
    /// the hook goes from where it hung to its place: 0 .. 1
    weich: f64,
    von: Vec3,
    /// it hangs free: nothing carries it but the rope
    pub frei: bool,
}

/// the four movements in the order of `Kran::tempo`
pub const DREHEN: usize = 0;
pub const HEBEN: usize = 1;
pub const AUSFAHREN: usize = 2;
pub const HAKEN: usize = 3;

#[derive(Clone, Debug)]
pub struct Kran {
    /// it stands on its outriggers or is on its way there; it folds itself up
    pub stuetzt: bool,
    pub packt: bool,
    /// 0 on its wheels .. 1 raised and level
    pub hoch: f64,
    /// where it stood on its wheels, where it stands on its pads, the ground under them
    von: Iso,
    nach: Iso,
    boden: [f64; 4],
    /// where its chassis is held
    steht: Option<Iso>,
    /// how fast the four movements run (rad/s, m/s; the hook: down)
    pub tempo: [f64; 4],
    /// the boom's head and the hook's mouth in the world, how fast the hook goes
    spitze: Option<Vec3>,
    pub ort: Vec3,
    v: Vec3,
    pub last: Option<Last>,
    /// the rope's pull now and without its shaking (N)
    pub zug: f64,
    zug_ruhig: f64,
    /// the table's limit stops it; something in the way does
    pub voll: bool,
    pub stoesst: bool,
    /// how it stood when `lage` was asked for last (turn, angle, way of a section)
    gesagt: (u32, usize),
    /// where the container it just let go of has come to rest (aufsatz_kran.rs)
    abgesetzt: Option<&'static str>,
}

impl Kran {
    /// for the checksums: without the address of what was said last, which is another one in every program
    pub(crate) fn ohne_adresse(&self) -> Kran {
        Kran { gesagt: (self.gesagt.0, usize::from(self.gesagt.1 != 0)), ..self.clone() }
    }

    pub(crate) fn neu(b: &Bauart) -> Option<Box<Kran>> {
        b.kran.as_ref().map(|_| Box::new(Kran {
            stuetzt: false,
            packt: false,
            hoch: 0.0,
            von: Iso::IDENTITY,
            nach: Iso::IDENTITY,
            boden: [0.0; 4],
            steht: None,
            tempo: [0.0; 4],
            spitze: None,
            ort: Vec3::ZERO,
            v: Vec3::ZERO,
            last: None,
            zug: 0.0,
            zug_ruhig: 0.0,
            voll: false,
            stoesst: false,
            gesagt: (0, 0),
            abgesetzt: None,
        }))
    }

    /// raised and level: its operator may work
    pub fn bereit(&self) -> bool {
        self.stuetzt && self.hoch >= 1.0
    }
}

/// what its operator has to know
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kranstand {
    /// 0 on its wheels, 1 on its pads, between them on its way; it folds itself up
    pub hoch: f64,
    pub stuetzt: bool,
    pub packt: bool,
    /// on the hook (kg), what it may be at this radius (kg), its share, the radius (m)
    pub gewicht: f64,
    pub traegt: f64,
    pub anteil: f64,
    pub weit: f64,
    /// the boom's length (m) and angle (radians), its turn against the vehicle
    pub lang: f64,
    pub winkel: f64,
    pub dreht: f64,
    /// the hook's mouth or the load's underside, the place under it, how far that is
    pub haken: Vec3,
    pub lot: Vec3,
    pub ueber: f64,
    /// the load on it (its name; it hangs free), or the one it could take: how far beside its middle, how far over the place its slings meet, whether
    /// it can be slung now
    pub last: Option<(&'static str, bool)>,
    pub greift: Option<Griff>,
    pub voll: bool,
    pub stoesst: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Griff {
    pub name: &'static str,
    pub masse: f64,
    pub mitte: Vec3,
    pub neben: f64,
    pub darueber: f64,
    pub passt: bool,
}

/// the picture of a crane's ropes
#[derive(Clone, Debug, PartialEq)]
pub struct Kranbild {
    pub wer: usize,
    /// the block's frame where it swings
    pub haken: Iso,
    /// from where to where, how thick (1: a rope)
    pub seile: Vec<(Vec3, Vec3, f64)>,
}

impl Kranbild {
    pub fn zwischen(a: &Kranbild, b: &Kranbild, k: f64) -> Kranbild {
        if a.wer != b.wer || a.seile.len() != b.seile.len() || (a.haken.pos - b.haken.pos).length() > 3.0 {
            return b.clone();
        }
        Kranbild {
            wer: b.wer,
            haken: Iso::new(a.haken.pos.lerp(b.haken.pos, k), game::nlerp(a.haken.rot, b.haken.rot, k)),
            seile: a.seile.iter().zip(&b.seile).map(|(x, y)| (x.0.lerp(y.0, k), x.1.lerp(y.1, k), y.2)).collect(),
        }
    }
}

fn weich(x: f64) -> f64 {
    let x = clamp(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn misch(a: &Iso, b: &Iso, k: f64) -> Iso {
    if k <= 0.0 { *a } else if k >= 1.0 { *b } else { Iso::new(a.pos.lerp(b.pos, k), game::nlerp(a.rot, b.rot, k)) }
}

fn flach(v: Vec3) -> f64 {
    sqrt(v.x * v.x + v.z * v.z)
}

/// the boom's head with the crane so (turn, angle, way of a section)
fn kopf(b: &Bauart, k: &Kranbau, l: &Iso, s: [f64; 3]) -> Vec3 {
    turm_iso(b, l, s[0]).mul(&rohr_iso(b, s[1])).transform_point(k.kopf + Vec3::new(0.0, 0.0, k.stufen * s[2]))
}

/// how far the head is from the slewing ring's middle
fn ausladung(b: &Bauart, k: &Kranbau, s: [f64; 3]) -> f64 {
    let (sn, cs) = sincos(s[1]);
    (b.zapfen[1] + (k.kopf.z + k.stufen * s[2]) * cs - k.kopf.y * sn).abs()
}

impl Panzer {
    /// it is a crane that does not drive now: on its outriggers, or something of it is still out
    pub fn kran_haelt(&self) -> bool {
        self.kran.as_ref().is_some_and(|k| k.stuetzt || k.hoch > 0.0) || self.bau.kran.as_ref().is_some_and(|b| b.stuetzen.iter().flatten().any(|&j| self.gelenke[j] > 0.0) || self.rohr > 0.02 || self.gelenke[b.teleskop] > 0.02)
    }

    /// who sits in it has the crane's levers in his hands: in its cab, or beside it once it stands on its pads
    pub fn am_kranhebel(&self) -> bool {
        self.kran.as_ref().is_some_and(|k| self.platz == Platz::Richtschuetze || self.platz == Platz::Kommandant && k.bereit())
    }

    /// (turn, angle, way of a section) of its crane
    fn kranlage(&self, k: &Kranbau) -> [f64; 3] {
        [self.turm, self.rohr, self.gelenke[k.teleskop]]
    }

    /// what the operator sees: his seat turns with the crane, his eyes go to where the hook hangs (without its swinging), the mouse looks elsewhere
    pub(crate) fn ansicht_kran(&self, l: &Iso) -> Option<game::camera::View> {
        let (b, k) = (&self.bau, self.bau.kran.as_ref()?);
        let t = turm_iso(b, l, self.turm);
        let unten = kopf(b, k, l, self.kranlage(k)) - Vec3::Y * (self.gelenke[k.haken] + k.flasche);
        let q = t.inverse_transform_point(unten) - k.sitz;
        let gier = clamp(atan2(q.x, q.z), -35.0 * GRAD, 35.0 * GRAD) + self.kopf[0];
        let nick = clamp(clamp(atan2(q.y, flach(q)), -50.0 * GRAD, 62.0 * GRAD) + self.kopf[1], -80.0 * GRAD, 84.0 * GRAD);
        let rot = t.rot.mul(crate::panzer::dreh([gier, nick]));
        Some(game::camera::View { eye: t.transform_point(k.sitz), forward: rot.rotate(Vec3::Z), up: rot.rotate(Vec3::Y) })
    }

    /// every section as far out as the first
    fn schuesse(&mut self, k: &Kranbau, weit: f64) {
        self.gelenke[k.teleskop] = weit;
        for (j, g) in self.bau.gelenke.iter().enumerate() {
            if g.wie == Some(k.teleskop) {
                self.gelenke[j] = weit;
            }
        }
    }
}

impl Gefecht {
    /// before the physics' step: every crane
    pub(crate) fn kraene(&mut self, sim: &mut Simulation, b: Option<&Befehl>) {
        for i in 0..self.panzer.len() {
            let Some(mut k) = self.panzer[i].kran.take() else { continue };
            let bau = self.panzer[i].bau.clone();
            if let Some(kb) = &bau.kran {
                self.kran_tick(sim, i, &bau, kb, &mut k, b.filter(|_| i == self.mein));
            }
            self.panzer[i].kran = Some(k);
        }
    }

    /// after it: their chassis are where they are held
    pub(crate) fn kraene_folgen(&mut self, sim: &mut Simulation) {
        for p in &self.panzer {
            let Some(s) = p.kran.as_ref().and_then(|k| k.steht) else { continue };
            let soll = Iso::new(s.transform_point(p.bau.mitte), s.rot);
            if sim.iso(p.koerper).is_some_and(|i| (i.pos - soll.pos).length() > 1e-9 || i.rot != soll.rot) {
                sim.set_iso(p.koerper, soll);
            }
            sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
        }
    }

    /// (another fight, everything back at its place) nothing hangs on any hook but a load on the player's
    pub(crate) fn kraene_leeren(&mut self, sim: &mut Simulation, ausser: Option<usize>) {
        for i in 0..self.panzer.len() {
            if let Some(mut k) = self.panzer[i].kran.take() {
                if Some(i) != ausser || k.last.is_some_and(|x| matches!(x.was, Was::Panzer(_))) {
                    self.loslassen(sim, &mut k);
                }
                self.panzer[i].kran = Some(k);
            }
        }
    }

    fn kran_sagt(&mut self, i: usize, k: &mut Kran, was: &'static str) {
        // (a lever held against its stop says it once)
        let nr = was.as_ptr() as usize;
        if i == self.mein && (k.gesagt.1 != nr || (self.uhr as u32).wrapping_sub(k.gesagt.0) > 240) {
            self.ansage = Some(was);
        }
        k.gesagt = (self.uhr as u32, nr);
    }

    fn loslassen(&mut self, sim: &mut Simulation, k: &mut Kran) {
        let Some(l) = k.last.take() else { return };
        match l.was {
            Was::Stueck(n) => {
                if matches!(self.ladung.stuecke[n].halt, Halt::Kran { .. }) {
                    self.ladung.frei(sim, n);
                }
            }
            Was::Panzer(n) => (self.panzer[n].am_haken, self.panzer[n].ruhig) = (false, 0),
            Was::Aufsatz(n) => {
                let was = self.vom_kran(sim, n);
                k.abgesetzt = was;
            }
        }
        (k.zug, k.zug_ruhig, k.v) = (0.0, 0.0, Vec3::ZERO);
    }

    #[allow(clippy::too_many_arguments)]
    fn kran_tick(&mut self, sim: &mut Simulation, i: usize, bau: &Bauart, kb: &Kranbau, k: &mut Kran, b: Option<&Befehl>) {
        // ---- a wreck, or tied down in a plane: nothing of it works, what hung on it falls
        if self.panzer[i].zerstoert() || self.panzer[i].fracht.is_some() || self.schirme.haelt(self.panzer[i].koerper) {
            self.loslassen(sim, k);
            if k.steht.take().is_some() {
                sim.set_gravity_scale(self.panzer[i].koerper, 1.0);
            }
            (k.stuetzt, k.packt, k.hoch, k.tempo, k.spitze) = (false, false, 0.0, [0.0; 4], None);
            return;
        }
        // (at the crane the key is the hook's, not the trailer's behind it)
        if self.panzer[i].platz == Platz::Richtschuetze || self.panzer[i].kran_haelt() {
            self.panzer[i].kuppelt = false;
        }
        if b.is_some_and(|b| (b.vor != 0.0 || b.seite != 0.0) && self.panzer[i].kran_haelt() && self.panzer[i].platz != Platz::Richtschuetze && !(k.bereit() && self.panzer[i].platz == Platz::Kommandant)) {
            let oben = self.panzer[i].rohr > 0.02 || self.panzer[i].gelenke[kb.teleskop] > 0.02;
            self.kran_sagt(i, k, if oben { "Er fährt nicht an: Der Ausleger ist noch oben (B packt ein)." } else { "Er fährt nicht an: Die Stützen sind noch draußen (B packt ein)." });
        }
        let l = k.steht.unwrap_or_else(|| self.panzer[i].lage(sim));
        if b.is_some_and(|b| b.arbeit || b.nebel) {
            self.kran_taste(sim, i, bau, kb, k, &l);
        }
        self.abstuetzen(sim, i, bau, kb, k, &l);
        if let Some(s) = k.steht {
            // (the springs have pushed in this tick already: that is taken back)
            sim.set_gravity_scale(self.panzer[i].koerper, 0.0);
            sim.set_velocity(self.panzer[i].koerper, Vec3::ZERO, Vec3::ZERO);
            self.hebel(sim, i, bau, kb, k, &s, b);
        } else {
            (k.tempo, k.voll, k.stoesst) = ([0.0; 4], false, false);
            if b.is_some_and(|b| self.panzer[i].platz == Platz::Richtschuetze && (b.vor != 0.0 || b.seite != 0.0 || b.kran != [0.0; 2] || b.bremse || b.sinken || b.kuppeln)) {
                self.kran_sagt(i, k, "Erst die Stützen ausfahren (B).");
            }
        }
        // (the motor drives the pumps: one hears that something moves)
        let p = &mut self.panzer[i];
        if b.is_some() && (k.tempo != [0.0; 4] || k.hoch > 0.0 && k.hoch < 1.0 || k.stuetzt && k.hoch == 0.0) {
            let w = p.bau.w.drehzahl;
            p.drehzahl = hin(p.drehzahl, w[0] + 0.45 * (w[1] - w[0]), 5200.0 * DT);
            p.gas = hin(p.gas, 0.5, 6.0 * DT);
        }
        let l = k.steht.unwrap_or(l);
        self.am_kranseil(sim, i, bau, kb, k, &l, b);
    }

    /// the key for the outriggers
    fn kran_taste(&mut self, sim: &Simulation, i: usize, bau: &Bauart, kb: &Kranbau, k: &mut Kran, l: &Iso) {
        k.gesagt = (0, 0);
        let p = &self.panzer[i];
        let was = if k.packt {
            k.packt = false;
            "Angehalten. Der Kran bleibt, wie er steht."
        } else if !k.stuetzt {
            if k.hoch == 0.0 && p.fahrt.abs() > 0.15 {
                "Zum Abstützen erst anhalten."
            } else if k.hoch == 0.0 && self.panzer.iter().any(|q| q.zug.as_ref().is_some_and(|z| z.an == Some(i))) {
                "Erst den Anhänger abhängen."
            } else {
                match if k.hoch > 0.0 { Ok(()) } else { stuetzplatz(sim, p, bau, kb, l) } {
                    Ok(()) => {
                        k.stuetzt = true;
                        "Die Stützen fahren aus …"
                    }
                    Err(m) => m,
                }
            }
        } else if k.last.is_some() {
            "Erst die Last absetzen und lösen (V)."
        } else if k.hoch < 1.0 {
            k.stuetzt = false;
            "Die Stützen fahren ein …"
        } else {
            k.packt = true;
            "Der Kran packt ein …"
        };
        self.kran_sagt(i, k, was);
    }

    /// the outriggers on their way: the beams out, the jacks down to the ground, the vehicle up and level; back the other way round
    fn abstuetzen(&mut self, sim: &mut Simulation, i: usize, bau: &Bauart, kb: &Kranbau, k: &mut Kran, l: &Iso) {
        let faehrt = |p: &mut Panzer, j: usize, soll: f64| {
            p.gelenke[j] = hin(p.gelenke[j], soll, bau.gelenke[j].tempo * DT);
            p.gelenke[j] == soll
        };
        // (how far a jack is out so that its pad is on the ground, with the vehicle so)
        let weg = |k: &Kran, s: &Iso, n: usize| (gelenk_iso(bau, s, 0.0, 0.0, &alle_aus(bau, kb), kb.stuetzen[n][0]).pos.y - kb.fuss - k.boden[n]).max(0.0);
        if k.stuetzt {
            let mut aus = true;
            for s in kb.stuetzen {
                aus &= faehrt(&mut self.panzer[i], s[0], bau.gelenke[s[0]].bis);
            }
            if !aus {
                return;
            }
            if k.steht.is_none() {
                match ebene(sim, &self.panzer[i], bau, kb, l) {
                    Ok((nach, boden)) => (k.von, k.nach, k.boden, k.steht) = (*l, nach, boden, Some(*l)),
                    Err(m) => {
                        k.stuetzt = false;
                        self.kran_sagt(i, k, m);
                        return;
                    }
                }
            }
            if k.hoch == 0.0 {
                let mut unten = true;
                for (n, s) in kb.stuetzen.iter().enumerate() {
                    unten &= faehrt(&mut self.panzer[i], s[1], weg(k, &k.von, n));
                }
                if !unten {
                    return;
                }
            }
            if k.hoch >= 1.0 {
                return;
            }
            k.hoch = (k.hoch + DT / HEBEZEIT).min(1.0);
            if k.hoch >= 1.0 {
                self.kran_sagt(i, k, "Der Kran steht fest und gerade.");
            }
        } else if k.hoch > 0.0 {
            k.hoch = (k.hoch - DT / HEBEZEIT).max(0.0);
            if k.hoch == 0.0 {
                k.steht = None;
                sim.set_gravity_scale(self.panzer[i].koerper, 1.0);
                return;
            }
        } else {
            k.steht = None;
            let mut oben = true;
            for s in kb.stuetzen {
                oben &= faehrt(&mut self.panzer[i], s[1], bau.gelenke[s[1]].ruhe);
            }
            if oben {
                for s in kb.stuetzen {
                    faehrt(&mut self.panzer[i], s[0], bau.gelenke[s[0]].ruhe);
                }
            }
            return;
        }
        let s = misch(&k.von, &k.nach, weich(k.hoch));
        k.steht = Some(s);
        for (n, j) in kb.stuetzen.iter().enumerate() {
            self.panzer[i].gelenke[j[1]] = weg(k, &s, n).min(bau.gelenke[j[1]].bis);
        }
    }

    /// what the levers ask for, what the table and whatever stands in the way allow
    #[allow(clippy::too_many_arguments)]
    fn hebel(&mut self, sim: &mut Simulation, i: usize, bau: &Bauart, kb: &Kranbau, k: &mut Kran, l: &Iso, b: Option<&Befehl>) {
        let mut s = self.panzer[i].kranlage(kb);
        let mut seil = self.panzer[i].gelenke[kb.haken];
        let h = &bau.gelenke[kb.haken];
        let war_voll = k.voll;
        (k.voll, k.stoesst) = (false, false);
        // ---- the wishes: the operator's, the crane's own when it folds itself up (up with the hook, in, round, down)
        let mut will = [0.0; 4];
        let mut ziel = [None; 4];
        if !k.bereit() {
            k.packt = false;
        } else if k.packt {
            if seil > h.ruhe {
                ziel[HAKEN] = Some(h.ruhe);
            } else if s[AUSFAHREN] > 0.0 {
                ziel[AUSFAHREN] = Some(0.0);
            } else if s[DREHEN] != kb.ruhe[0] && s[HEBEN] < kb.drueber() {
                ziel[HEBEN] = Some(kb.drueber());
            } else if s[DREHEN] != kb.ruhe[0] {
                ziel[DREHEN] = Some(kb.ruhe[0]);
            } else if s[HEBEN] > kb.ruhe[1] {
                ziel[HEBEN] = Some(kb.ruhe[1]);
            } else if seil != h.ruhe {
                ziel[HAKEN] = Some(h.ruhe);
            } else if k.tempo == [0.0; 4] {
                (k.packt, k.stuetzt) = (false, false);
                self.kran_sagt(i, k, "Die Stützen fahren ein …");
            }
        } else if let Some(b) = b.filter(|_| matches!(self.panzer[i].platz, Platz::Richtschuetze | Platz::Kommandant)) {
            will = [-b.seite, b.vor, b.kran[0], f64::from(i8::from(b.sinken) - i8::from(b.bremse))].map(|w| clamp(w, -1.0, 1.0));
        }
        let last = k.last;
        let schwer = last.map_or(0.0, |x| x.masse);
        // (what counts against the table: all of it once it hangs, before that what the rope pulls)
        let gewicht = if last.is_some_and(|x| x.frei) { schwer } else { k.zug_ruhig / SCHWERE };
        let mal = if last.is_some() { BELADEN } else { 1.0 };
        // ---- turn, raise, telescope
        let lang = kb.kopf.z + kb.stufen * s[AUSFAHREN];
        let schnell = [
            kb.tempo[0].min(SPITZE / ausladung(bau, kb, s).max(3.0)) * mal,
            kb.tempo[1].min(SPITZE / lang) * mal,
            bau.gelenke[kb.teleskop].tempo * mal,
        ];
        let grenzen = [[f64::NEG_INFINITY, f64::INFINITY], [0.0, kb.steigt], [bau.gelenke[kb.teleskop].von, bau.gelenke[kb.teleskop].bis]];
        let mut klemmt = None;
        for a in [DREHEN, HEBEN, AUSFAHREN] {
            let (auf, ab) = (schnell[a] / ANLAUF, schnell[a] / AUSLAUF);
            let rest = ziel[a].map(|z: f64| if a == DREHEN { game::camera::wrap_angle(z - s[a]) } else { z - s[a] });
            let mut soll = match rest {
                Some(r) => r.signum() * schnell[a].min(sqrt(2.0 * ab * r.abs())),
                None => will[a] * schnell[a],
            };
            // (softly up to its stops)
            let frei = if soll > 0.0 { grenzen[a][1] - s[a] } else { s[a] - grenzen[a][0] };
            if frei.is_finite() {
                soll = soll.signum() * soll.abs().min(sqrt(2.0 * ab * frei.max(0.0)) + 0.02 * schnell[a]);
            }
            let mit = |t: f64| {
                let mut n = s;
                n[a] = clamp(s[a] + t, grenzen[a][0], grenzen[a][1]);
                n
            };
            // (where it would come to rest if it were let go now: no farther out than the table allows)
            let schritt = |soll: f64, jetzt: f64| hin(jetzt, soll, if soll * jetzt < 0.0 || soll.abs() < jetzt.abs() { ab } else { auf } * DT);
            let mut t = schritt(soll, k.tempo[a]);
            if gewicht > 0.02 * schwer {
                let hier = ausladung(bau, kb, s);
                let dort = ausladung(bau, kb, mit(t * DT + t * t.abs() / (2.0 * ab)));
                if dort > hier && gewicht > kb.traegt(dort) {
                    k.voll = true;
                    t = schritt(0.0, k.tempo[a]);
                }
            }
            if t == 0.0 {
                k.tempo[a] = 0.0;
                continue;
            }
            let mut n = mit(t * DT);
            if let Some(r) = rest.filter(|r| r.abs() <= t.abs() * DT) {
                n[a] = if a == DREHEN { ziel[a].unwrap_or(0.0) } else { s[a] + r };
            }
            if a == DREHEN {
                n[a] = game::camera::wrap_angle(n[a]);
            }
            if n == s {
                k.tempo[a] = 0.0;
                continue;
            }
            // (at the limit nothing pulls the rope tighter)
            if let Some(p) = last.and_then(|x| sim.iso(x.koerper).map(|o| o.transform_point(x.punkt))) {
                let ab = |s| (p - kopf(bau, kb, l, s)).length();
                if k.zug_ruhig > SCHWERE * kb.traegt(ausladung(bau, kb, n)) && ab(n) > ab(s) {
                    (k.voll, k.tempo[a]) = (true, 0.0);
                    continue;
                }
            }
            if kb.im_wagen(n[DREHEN], n[HEBEN]) && !kb.im_wagen(s[DREHEN], s[HEBEN]) {
                (k.stoesst, k.tempo[a]) = (true, 0.0);
                continue;
            }
            // (into something, or deeper into what it is in already)
            let tief = self.klemmt(sim, i, bau, kb, last.as_ref(), l, n);
            if tief > 0.0 && tief > *klemmt.get_or_insert_with(|| self.klemmt(sim, i, bau, kb, last.as_ref(), l, s)) + 1e-5 {
                (k.stoesst, k.tempo[a]) = (true, 0.0);
                continue;
            }
            klemmt = None;
            (s, k.tempo[a]) = (n, if rest.is_some_and(|r| r.abs() <= t.abs() * DT) { 0.0 } else { t });
        }
        // ---- the winch
        {
            let (voll, a) = (h.tempo, HAKEN);
            let rest = ziel[a].map(|z: f64| z - seil);
            let runter = rest.map_or(will[a], |r| r.signum());
            let mut schnell = voll;
            let kann = SCHWERE * kb.traegt(ausladung(bau, kb, s));
            if let Some(x) = &last {
                schnell *= BELADEN;
                if runter < 0.0 && !x.frei {
                    schnell = if k.zug > 0.0 { STRAFFEN } else { 0.4 };
                } else if runter > 0.0 {
                    // (down onto the ground slowly; once it stands the rope gives a little and the winch stops)
                    let unten = self.unter_der_last(sim, x).map_or(9.0, |(_, h)| h);
                    schnell = schnell.min((0.8 * unten).max(0.10));
                    if slack(sim, k, x, seil + kb.flasche) > 0.35 {
                        schnell = 0.0;
                    }
                }
            } else if runter > 0.0 && self.haken_liegt(sim, i, k) && k.spitze.is_some_and(|q| (q - k.ort).length() < seil + kb.flasche - 0.15) {
                // (it lies on something)
                schnell = 0.0;
            }
            let bremst = voll / AUSLAUF;
            let mut soll = match rest {
                Some(r) => r.signum() * schnell.min(sqrt(2.0 * bremst * r.abs())),
                None => runter * schnell,
            };
            let frei = if soll > 0.0 { h.bis - seil } else { seil - h.von };
            soll = soll.signum() * soll.abs().min(sqrt(2.0 * bremst * frei.max(0.0)) + 0.01);
            let mut t = hin(k.tempo[a], soll, if soll * k.tempo[a] < 0.0 || soll.abs() < k.tempo[a].abs() { bremst } else { voll / ANLAUF } * DT);
            if let Some(x) = last.filter(|x| t < 0.0 && !x.frei) {
                // (slowly tight, and no tighter than the table allows)
                t = t.max(-if k.zug > 0.0 { STRAFFEN } else { 0.4 });
                // (what is too heavy bounces on its wheels: between two bounces the winch does not go on)
                if k.zug - x.masse * SEIL * SEIL * t * DT > kann || war_voll && k.zug_ruhig > 0.85 * kann {
                    (k.voll, t) = (true, 0.0);
                }
            }
            let mut n = clamp(seil + t * DT, h.von, h.bis);
            if rest.is_some_and(|r| r.abs() <= t.abs() * DT) {
                (n, t) = (ziel[a].unwrap_or(n), 0.0);
            }
            k.tempo[a] = if n == seil { 0.0 } else { t };
            seil = n;
        }
        if k.packt && k.stoesst {
            k.packt = false;
            self.kran_sagt(i, k, "Beim Einpacken steht etwas im Weg.");
        } else if k.stoesst {
            self.kran_sagt(i, k, "Der Ausleger stößt an.");
        } else if k.voll {
            self.kran_sagt(i, k, "Die Tragkraft ist erreicht: Der Kran hält an.");
        }
        let p = &mut self.panzer[i];
        (p.turm, p.rohr) = (s[DREHEN], s[HEBEN]);
        p.gelenke[kb.haken] = seil;
        p.schuesse(kb, s[AUSFAHREN]);
    }

    /// how deep the boom and the counterweight are in something with the crane so
    #[allow(clippy::too_many_arguments)]
    fn klemmt(&self, sim: &Simulation, i: usize, bau: &Bauart, kb: &Kranbau, last: Option<&Last>, l: &Iso, s: [f64; 3]) -> f64 {
        let t = turm_iso(bau, l, s[DREHEN]);
        let [breit, hoch, y, von, bis] = kb.ausleger;
        let bis = bis + kb.stufen * s[AUSFAHREN];
        let teile = [
            (Vec3::new(breit, hoch, 0.5 * (bis - von)), t.mul(&rohr_iso(bau, s[HEBEN])).mul(&Iso::at(Vec3::new(0.0, y, 0.5 * (von + bis))))),
            (kb.oberwagen[1], t.mul(&Iso::at(kb.oberwagen[0]))),
        ];
        let f = Filter::mask(FEST).excluding(self.panzer[i].koerper);
        let mut c = Vec::new();
        for (halb, wo) in teile {
            sim.world().contacts(&Shape::cuboid(halb), &wo, 0.0, &f, &mut c);
        }
        c.iter().filter(|(id, _)| last.is_none_or(|x| x.koerper != *id)).fold(0.0, |a, (_, c)| f64::max(a, c.depth))
    }

    /// what is under a load on the hook: the place, how far below its underside
    fn unter_der_last(&self, sim: &Simulation, x: &Last) -> Option<(Vec3, f64)> {
        let o = sim.iso(x.koerper)?;
        let unten = match x.was {
            Was::Stueck(n) => self.ladung.stuecke[n].halb().y,
            Was::Panzer(n) => self.panzer[n].bau.mitte.y,
            Was::Aufsatz(n) => self.aufsaetze.alle[n].koerper_mitte().pos.y,
        };
        let von = o.pos - Vec3::Y * (0.5 * unten);
        let h = self.darunter(sim, von, 60.0, x.koerper)?;
        Some((h.point, (h.t - 0.5 * unten).max(0.0)))
    }

    fn haken_liegt(&self, sim: &Simulation, i: usize, k: &Kran) -> bool {
        self.darunter(sim, k.ort + Vec3::Y * 0.3, 0.36, self.panzer[i].koerper).is_some()
    }

    /// the first thing below a place but `ausser`: into an open bed, not onto the box around its lorry
    fn darunter(&self, sim: &Simulation, von: Vec3, weit: f64, ausser: BodyId) -> Option<RayHit> {
        let mut v = Vec::new();
        sim.world().ray_cast_all(von, -Vec3::Y, weit, &Filter::mask(FEST | EBENE_SCHUB).excluding(ausser), &mut v);
        v.into_iter().find(|(id, _)| !self.panzer.iter().any(|p| p.koerper == *id && p.bau.lkwbett.is_some() && !p.deck.is_empty())).map(|(_, h)| h)
    }

    /// the hook, what hangs on it, the key that slings and lets go
    #[allow(clippy::too_many_arguments)]
    fn am_kranseil(&mut self, sim: &mut Simulation, i: usize, bau: &Bauart, kb: &Kranbau, k: &mut Kran, l: &Iso, b: Option<&Befehl>) {
        let p = &self.panzer[i];
        let s = p.kranlage(kb);
        let lang = p.gelenke[kb.haken] + kb.flasche;
        let spitze = kopf(bau, kb, l, s);
        let faehrt = (spitze - k.spitze.unwrap_or(spitze)) * (1.0 / DT);
        // (it was put somewhere else, or it drives: the hook hangs where it is made fast)
        let fest = k.spitze.is_none() || faehrt.length() > 12.0 || k.steht.is_none();
        k.spitze = Some(spitze);
        if b.is_some_and(|b| b.kuppeln) && k.bereit() && !k.packt {
            if k.last.is_some() {
                self.haken_ab(sim, i, k);
            } else {
                self.anschlagen(sim, i, kb, k);
            }
        }
        // ---- the free hook
        let Some(mut x) = k.last else {
            (k.zug, k.zug_ruhig) = (0.0, 0.0);
            if fest {
                (k.ort, k.v) = (spitze - Vec3::Y * lang, Vec3::ZERO);
                return;
            }
            let daempft = 1.0 - PENDELN * DT;
            let quer = Vec3::new(k.v.x - faehrt.x, 0.0, k.v.z - faehrt.z);
            k.v = Vec3::new(faehrt.x + quer.x * daempft, k.v.y - SCHWERE * DT, faehrt.z + quer.z * daempft);
            let mut n = k.ort + k.v * DT;
            // (down onto the ground or a load; against a wall it stops)
            let f = Filter::mask(FEST).excluding(self.panzer[i].koerper);
            let w = n - k.ort;
            let seit = Vec3::new(w.x, 0.0, w.z);
            if seit.length() > 1e-6 {
                let d = seit.normalize_or_zero();
                if sim.world().ray_cast(k.ort + Vec3::Y * 0.4, d, seit.length() + 0.25, &f).is_some_and(|(_, h)| h.normal.y < 0.6) {
                    (n.x, n.z) = (k.ort.x, k.ort.z);
                }
            }
            let mut liegt = false;
            if let Some(h) = self.darunter(sim, n + Vec3::Y * 1.0, 1.0, self.panzer[i].koerper) {
                n.y = h.point.y;
                liegt = true;
            }
            let d = n - spitze;
            let r = d.length();
            if r > lang {
                n = spitze + d * (lang / r);
            }
            k.v = (n - k.ort) * (1.0 / DT);
            if liegt {
                k.v = k.v * 0.7;
            }
            // (nothing moves: it hangs plumb)
            let lot = spitze - Vec3::Y * lang;
            if faehrt == Vec3::ZERO && k.v.length() < 2e-3 && (n - lot).length() < 1e-3 {
                (n, k.v) = (lot, Vec3::ZERO);
            }
            k.ort = n;
            return;
        };
        // ---- a load: the rope pulls where its slings meet
        let (Some(o), Some(sch)) = (sim.iso(x.koerper), sim.state(x.koerper).map(|s| s.center)) else {
            k.last = None;
            return;
        };
        if let Was::Panzer(n) = x.was {
            // (somebody else has it now)
            if self.panzer[n].fracht.is_some() {
                self.loslassen(sim, k);
                return;
            }
            (self.panzer[n].am_haken, self.panzer[n].ruhig) = (true, 0);
        }
        if let Was::Aufsatz(n) = x.was {
            self.gefuehrt(sim, n, x.masse, x.traege);
        }
        let pp = o.transform_point(x.punkt);
        let v = sim.velocity_at(x.koerper, pp).unwrap_or(Vec3::ZERO);
        let d = pp - spitze;
        let weit = d.length();
        let e = d * (1.0 / weit.max(1e-6));
        let dehnt = weit - lang;
        k.zug = 0.0;
        if dehnt > 0.0 {
            let rate = (v - faehrt).dot(e) - k.tempo[HAKEN];
            k.zug = clamp(x.masse * (SEIL * SEIL * dehnt + 2.0 * SEIL_DAEMPFT * SEIL * rate), 0.0, 3.0 * x.masse * SCHWERE);
            sim.apply_force(x.koerper, e * -k.zug, pp);
        }
        k.zug_ruhig += (k.zug - k.zug_ruhig) * 0.12;
        // (free: the rope carries it, and it has done so for a moment; not so any more: it stands on something)
        x.frei = if x.frei { k.zug_ruhig > 0.80 * x.masse * SCHWERE } else { k.zug_ruhig > 0.985 * x.masse * SCHWERE };
        // ---- the air, the men on the guide ropes: it swings less and less, and turns as the crane does or as it is told
        let haelt = (k.zug_ruhig / (x.masse * SCHWERE)).min(1.0);
        if haelt > 0.05 {
            let w = sim.velocity(x.koerper).map_or(Vec3::ZERO, |v| v.1);
            let vs = sim.velocity(x.koerper).map_or(Vec3::ZERO, |v| v.0) - faehrt;
            sim.apply_force(x.koerper, Vec3::new(vs.x, 0.0, vs.z) * (-PENDELN * x.masse * haelt), sch);
            let dreh = b.map_or(0.0, |b| clamp(b.kran[1], -1.0, 1.0)) * DREHT;
            let soll = Vec3::new(0.0, k.tempo[DREHEN] + dreh, 0.0);
            sim.apply_torque(x.koerper, (soll - w) * (KIPPELN * x.traege * haelt));
        }
        // ---- the hook in the picture: it goes to its place over the load; with the rope slack it hangs lower
        x.weich = (x.weich + DT / 0.9).min(1.0);
        let ruht = pp - Vec3::Y * clamp(-dehnt, 0.0, (x.hoch - 0.15).max(0.0));
        k.ort = x.von.lerp(ruht, weich(x.weich));
        k.v = v;
        k.last = Some(x);
    }

    /// what the hook could take: the nearest one under it.  Err: why not
    fn griff(&self, sim: &Simulation, i: usize, ort: Vec3) -> Option<(Griff, Result<Last, &'static str>)> {
        let mut bester: Option<(f64, Griff, Result<Last, &'static str>)> = None;
        let mut nimm = |g: Griff, l: Result<Last, &'static str>| {
            let w = g.neben + 0.3 * g.darueber.abs();
            if bester.as_ref().is_none_or(|b| w < b.0) {
                bester = Some((w, g, l));
            }
        };
        for (n, s) in self.ladung.stuecke.iter().enumerate() {
            // (only what nobody has; of a fork's and a trailer's it says why not)
            if !matches!(s.halt, Halt::Frei | Halt::Gabel { .. } | Halt::Anhaenger { .. }) {
                continue;
            }
            let Some(o) = sim.iso(s.koerper).filter(|o| flach(o.pos - ort) < 6.0) else { continue };
            let (h, so) = (s.halb(), &SORTEN[s.sorte]);
            // (it lies on its side: the slings go round it as it lies)
            let hoch = clamp(0.95 * flach(h), 0.55, 1.60);
            let auf = o.rot.inverse_rotate(Vec3::Y);
            let oben = auf.x.abs() * h.x + auf.y.abs() * h.y + auf.z.abs() * h.z;
            let punkt = auf * (oben + hoch);
            let mitte = o.transform_point(auf * oben);
            let r = if so.rund { 0.72 } else { 1.0 };
            let ecken = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(a, c)| [1.0, -0.9].map(|y| Vec3::new(a * r * h.x, y * h.y, c * r * h.z)));
            let k = so.masse / 3.0;
            let l = match s.halt {
                Halt::Gabel { .. } => Err("Diese Last ist noch auf der Gabel."),
                Halt::Anhaenger { .. } => Err("Die Last ist verzurrt: Erst die Bordwände öffnen (T)."),
                _ if auf.y < 0.7 => Err("Die Last liegt auf der Seite."),
                _ if !self.ladung.darauf(sim, n).is_empty() => Err("Auf dieser Last steht noch etwas."),
                _ => Ok(Last { was: Was::Stueck(n), koerper: s.koerper, punkt, masse: so.masse, traege: k * (h.x * h.x + h.z * h.z).max(h.y * h.y), hoch, ecken, traverse: false, weich: 0.0, von: ort, frei: false }),
            };
            self.nehmbar(&mut nimm, so.name, so.masse, mitte, hoch, NEBEN[0], ort, l);
        }
        for (n, p) in self.panzer.iter().enumerate() {
            let b = &p.bau;
            if n == i || b.antrieb == Antrieb::Luft || p.fracht.is_some() || p.am_haken || p.am_hubarm {
                continue;
            }
            let Some(o) = sim.iso(p.koerper).filter(|o| flach(o.pos - ort) < 9.0) else { continue };
            let Some(m) = sim.mass(p.koerper) else { continue };
            // (over its weight, not over its middle: it hangs level)
            let turm = if p.schaden.ende.is_some_and(|e| e.turm_ab.is_some()) || b.lastanhaenger() { 0.0 } else { b.dach + b.turm_mitte.y + b.turm_halb.y };
            let oben = (b.mitte.y + b.halb.y).max(turm) - b.mitte.y;
            let hoch = clamp(0.5 * b.halb.z, 1.2, 2.6);
            let punkt = Vec3::new(m.center.x, oben + 0.45 + hoch, m.center.z);
            let mitte = o.transform_point(Vec3::new(m.center.x, oben, m.center.z));
            let (vorn, hinten) = (b.achsen[0] - b.mitte.z, b.achsen[b.n() - 1] - b.mitte.z);
            let (vorn, hinten) = if b.n() == 1 { (0.6 * b.halb.z, -0.6 * b.halb.z) } else { (vorn, hinten) };
            let x = b.halb.x + 0.06;
            let ecken = [(1.0, vorn), (-1.0, vorn), (-1.0, hinten), (1.0, hinten)].map(|(a, z)| [oben + 0.45, b.rolle_y - b.mitte.y].map(|y| Vec3::new(a * x, y, z)));
            let masse = p.gewicht();
            let bemannt = self.an && !p.zerstoert() && !b.art.wartet();
            let l = if bemannt {
                Err("In diesem Fahrzeug sitzt noch jemand.")
            } else if p.fahrt.abs() > 0.3 && !p.zerstoert() {
                Err("Das Fahrzeug rollt noch.")
            } else if b.nachlaeufer() && p.zug.as_ref().is_some_and(|z| z.an.is_some()) || self.hinterer(n).is_some_and(|k| self.panzer[k].zug.as_ref().is_some_and(|z| z.an == Some(n))) {
                Err("Zwei Wagen mit Gelenk hebt der Kran nicht.")
            } else if p.zug.as_ref().is_some_and(|z| z.an.is_some()) || self.panzer.iter().any(|q| q.zug.as_ref().is_some_and(|z| z.an == Some(n))) {
                Err("Erst den Anhänger abhängen.")
            } else if !p.deck.is_empty() || p.offen && b.lastanhaenger() {
                Err("Erst die Bordwände schließen (T).")
            } else if p.kran_haelt() {
                Err("Dieser Kranwagen steht auf seinen Stützen.")
            } else if o.rot.rotate(Vec3::Y).y < 0.7 {
                Err("Das Fahrzeug liegt auf der Seite.")
            } else {
                Ok(Last { was: Was::Panzer(n), koerper: p.koerper, punkt, masse, traege: masse / 3.0 * (b.halb.z * b.halb.z + b.halb.x * b.halb.x), hoch, ecken, traverse: true, weich: 0.0, von: ort, frei: false })
            };
            self.nehmbar(&mut nimm, b.art.name(), masse, mitte, 0.45 + hoch, NEBEN[1], ort, l);
        }
        for (n, a) in self.aufsaetze.alle.iter().enumerate().filter(|(_, a)| flach(a.lage.pos - ort) < 9.0) {
            let Some((x, grund)) = self.am_haken_moeglich(sim, n) else { continue };
            let h = x.halb;
            let l = match grund {
                Some(w) => Err(w),
                // (its body and how hard it is to turn: once it hangs, `anschlagen`)
                None => Ok(Last { was: Was::Aufsatz(n), koerper: x.koerper, punkt: Vec3::new(0.0, h.y + x.hoch, 0.0), masse: x.masse, traege: 1.0, hoch: x.hoch, ecken: [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(a, c)| [1.0, 0.94].map(|y| Vec3::new(a * (h.x - 0.08), y * h.y, c * (h.z - 0.09)))), traverse: false, weich: 0.0, von: ort, frei: false }),
            };
            self.nehmbar(&mut nimm, a.art().name, x.masse, x.mitte, x.hoch, NEBEN[1], ort, l);
        }
        bester.map(|b| (b.1, b.2))
    }

    /// one load against the hook: how far beside and over it
    #[allow(clippy::too_many_arguments)]
    fn nehmbar(&self, nimm: &mut impl FnMut(Griff, Result<Last, &'static str>), name: &'static str, masse: f64, mitte: Vec3, hoch: f64, neben: f64, ort: Vec3, l: Result<Last, &'static str>) {
        let d = ort - mitte;
        let g = Griff { name, masse, mitte, neben: flach(d), darueber: d.y - hoch, passt: flach(d) < neben && d.y > -0.15 && d.y - hoch < DARUEBER };
        nimm(g, l);
    }

    fn anschlagen(&mut self, sim: &mut Simulation, i: usize, kb: &Kranbau, k: &mut Kran) {
        k.gesagt = (0, 0);
        let was = match self.griff(sim, i, k.ort) {
            Some((g, Ok(mut x))) if g.passt => {
                match x.was {
                    Was::Stueck(n) => self.ladung.an_den_kran(n, i),
                    Was::Panzer(n) => (self.panzer[n].am_haken, self.panzer[n].ruhig) = (true, 0),
                    Was::Aufsatz(n) => {
                        let Some(q) = self.an_den_kran(sim, n) else { return };
                        (x.koerper, x.traege) = q;
                    }
                }
                // (the rope is let out as far as the slings need it)
                let p = sim.iso(x.koerper).map_or(k.ort, |o| o.transform_point(x.punkt));
                let h = &self.panzer[i].bau.gelenke[kb.haken];
                let braucht = (p - k.spitze.unwrap_or(p)).length() - kb.flasche + 0.06;
                let neu = clamp(self.panzer[i].gelenke[kb.haken].max(braucht), h.von, h.bis);
                self.panzer[i].gelenke[kb.haken] = neu;
                (k.last, k.zug, k.zug_ruhig) = (Some(x), 0.0, 0.0);
                "Angeschlagen. Langsam anheben."
            }
            Some((g, Err(m))) if g.passt => m,
            Some((g, _)) if g.neben > 0.7 => "Der Haken muss über der Mitte der Last hängen.",
            Some((g, _)) if g.darueber > 0.0 => "Den Haken tiefer lassen.",
            Some(_) => "Den Haken höher ziehen.",
            None => "Unter dem Haken ist nichts zum Anheben.",
        };
        self.kran_sagt(i, k, was);
    }

    fn haken_ab(&mut self, sim: &mut Simulation, i: usize, k: &mut Kran) {
        k.gesagt = (0, 0);
        let Some(x) = k.last else { return };
        let ruhig = sim.velocity(x.koerper).is_none_or(|v| v.0.length() < 0.25);
        let was = if k.zug_ruhig < 0.10 * x.masse * SCHWERE && ruhig {
            self.loslassen(sim, k);
            k.abgesetzt.take().unwrap_or("Gelöst.")
        } else {
            "Die Last hängt noch am Seil: Erst absetzen."
        };
        self.kran_sagt(i, k, was);
    }

    /// what the operator of crane `i` has to know
    pub fn kranstand(&self, sim: &Simulation, i: usize) -> Option<Kranstand> {
        let p = self.panzer.get(i)?;
        let (k, kb) = (p.kran.as_ref()?, p.bau.kran.as_ref()?);
        let s = p.kranlage(kb);
        let weit = ausladung(&p.bau, kb, s);
        let traegt = kb.traegt(weit);
        let gewicht = k.last.map_or(0.0, |x| if x.frei { x.masse } else { k.zug_ruhig / SCHWERE });
        let (haken, lot, ueber) = match &k.last {
            Some(x) => {
                let o = sim.iso(x.koerper).map_or(k.ort, |o| o.pos);
                let (q, h) = self.unter_der_last(sim, x).unwrap_or((o - Vec3::Y * 60.0, 60.0));
                (q + Vec3::Y * h, q, h)
            }
            None => {
                let q = self.darunter(sim, k.ort + Vec3::Y * 0.3, 60.0, p.koerper).map_or(k.ort - Vec3::Y * 60.0, |h| h.point);
                (k.ort, q, (k.ort.y - q.y).max(0.0))
            }
        };
        let name = |w: Was| match w {
            Was::Stueck(n) => SORTEN[self.ladung.stuecke[n].sorte].name,
            Was::Panzer(n) => self.panzer[n].bau.art.name(),
            Was::Aufsatz(n) => self.aufsaetze.alle[n].art().name,
        };
        Some(Kranstand {
            hoch: k.hoch,
            stuetzt: k.stuetzt,
            packt: k.packt,
            gewicht,
            traegt,
            anteil: if traegt > 0.0 { gewicht / traegt } else { 0.0 },
            weit,
            lang: kb.kopf.z + kb.stufen * s[AUSFAHREN],
            winkel: s[HEBEN],
            dreht: s[DREHEN],
            haken,
            lot,
            ueber,
            last: k.last.map(|x| (name(x.was), x.frei)),
            greift: if k.last.is_none() && k.bereit() { self.griff(sim, i, k.ort).map(|(g, l)| Griff { passt: g.passt && l.is_ok(), ..g }) } else { None },
            voll: k.voll,
            stoesst: k.stoesst,
        })
    }

    /// what the picture needs of every crane
    pub fn kranbilder(&self, sim: &Simulation) -> Vec<Kranbild> {
        let mut v = Vec::new();
        for (wer, p) in self.panzer.iter().enumerate() {
            let (Some(k), Some(kb)) = (p.kran.as_ref(), p.bau.kran.as_ref()) else { continue };
            if p.zerstoert() || k.spitze.is_none() {
                continue;
            }
            let b = &p.bau;
            // (where it is after the step: on its wheels it has moved since the hook was reckoned)
            let l = p.lage(sim);
            let s = p.kranlage(kb);
            let spitze = kopf(b, kb, &l, s);
            let ort = if k.steht.is_some() { k.ort } else { spitze - Vec3::Y * (p.gelenke[kb.haken] + kb.flasche) };
            let d = ort - spitze;
            let r = d.length().max(1e-6);
            // ---- the block: plumb as the model hangs it, then along the rope
            let lotrecht = gelenk_iso(b, &l, p.turm, p.rohr, &p.gelenke, kb.haken).rot;
            let rot = Quat::from_rotation_arc(-Vec3::Y, d * (1.0 / r)).mul(lotrecht);
            let haken = Iso::new(spitze + d * ((r - kb.flasche).max(0.05) / r), rot);
            let mut seile: Vec<(Vec3, Vec3, f64)> = b.gelenke[kb.haken].hubseil.iter().map(|q| {
                let q = Vec3::new(q[0], 0.0, q[1]);
                (spitze + lotrecht.rotate(q), haken.transform_point(q), HUBSEIL)
            }).collect();
            // ---- from the winch along the boom to its head
            let ende = turm_iso(b, &l, p.turm).mul(&rohr_iso(b, p.rohr));
            let oben = ende.transform_point(kb.kopf - b.gelenke[kb.haken].ort + kb.rolle + Vec3::new(0.0, 0.0, kb.stufen * s[AUSFAHREN]));
            seile.push((turm_iso(b, &l, p.turm).transform_point(kb.winde), oben, HUBSEIL));
            // ---- the slings
            if let Some((x, o)) = k.last.as_ref().and_then(|x| sim.iso(x.koerper).map(|o| (x, o))) {
                let da = weich(2.0 * x.weich - 1.0);
                if da > 0.0 {
                    let e = x.ecken.map(|e| e.map(|q| o.transform_point(q)));
                    for q in e {
                        seile.push((ort, ort.lerp(q[0], da), 1.3));
                        seile.push((q[0], q[0].lerp(q[1], da), 1.3));
                    }
                    if x.traverse {
                        for n in 0..4 {
                            seile.push((e[n][0], e[(n + 1) % 4][0], 4.0));
                        }
                    }
                }
            }
            v.push(Kranbild { wer, haken, seile });
        }
        v
    }
}

/// how much rope is out that nothing pulls at
fn slack(sim: &Simulation, k: &Kran, x: &Last, lang: f64) -> f64 {
    let (Some(o), Some(s)) = (sim.iso(x.koerper), k.spitze) else { return 0.0 };
    lang - (o.transform_point(x.punkt) - s).length()
}

/// the joints with every beam out
fn alle_aus(b: &Bauart, kb: &Kranbau) -> Vec<f64> {
    b.gelenke.iter().enumerate().map(|(j, g)| if kb.stuetzen.iter().any(|s| s[0] == j) { g.bis } else { 0.0 }).collect()
}

/// whether there is room beside it for its beams and pads, ground under them, flat enough
fn stuetzplatz(sim: &Simulation, p: &Panzer, b: &Bauart, kb: &Kranbau, l: &Iso) -> Result<(), &'static str> {
    let f = Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_PANZER | EBENE_AUTO | EBENE_LADUNG).excluding(p.koerper);
    let mut c = Vec::new();
    for [t, _] in kb.stuetzen {
        let g = &b.gelenke[t];
        let (innen, aussen) = (b.halb.x + 0.04, g.ort.x.abs() + g.bis + kb.teller);
        let mitte = Vec3::new(g.achse.x * 0.5 * (innen + aussen), g.ort.y - 0.10, g.ort.z);
        sim.world().contacts(&Shape::cuboid(Vec3::new(0.5 * (aussen - innen), 0.30, kb.teller)), &l.mul(&Iso::at(mitte)), 0.0, &f, &mut c);
    }
    if c.iter().any(|(_, c)| c.depth > 0.02) {
        return Err("Neben dem Kranwagen ist kein Platz für die Stützen.");
    }
    ebene(sim, p, b, kb, l).map(|_| ())
}

/// where it stands raised and level, the ground under each pad
fn ebene(sim: &Simulation, p: &Panzer, b: &Bauart, kb: &Kranbau, l: &Iso) -> Result<(Iso, [f64; 4]), &'static str> {
    let f = Filter::mask(BODEN).excluding(p.koerper);
    let unter = |q: Vec3| sim.world().ray_cast(l.transform_point(Vec3::new(q.x, 1.4, q.z)), -Vec3::Y, 3.2, &f).map(|(_, h)| h.point.y);
    let vorn = l.rot.rotate(Vec3::Z);
    let rot = Quat::from_axis_angle(Vec3::Y, atan2(vorn.x, vorn.z));
    let mut hoch = f64::NEG_INFINITY;
    for (z, x) in b.achsen.iter().zip(&b.spur_je) {
        for x in [*x, -x] {
            hoch = hoch.max(unter(Vec3::new(x, 0.0, *z)).ok_or("Der Boden trägt hier nicht.")?);
        }
    }
    let nach = Iso::new(Vec3::new(l.pos.x, hoch + kb.hebt, l.pos.z), rot);
    let mut boden = [0.0; 4];
    for (y, [t, s]) in boden.iter_mut().zip(kb.stuetzen) {
        let g = &b.gelenke[t];
        *y = unter(g.ort + g.achse * g.bis).ok_or("Unter einer Stütze fehlt der Boden.")?;
        let weg = nach.pos.y + g.ort.y - kb.fuss - *y;
        if weg < 0.02 || weg > b.gelenke[s].bis {
            return Err("Der Boden ist hier zu schräg für die Stützen.");
        }
    }
    Ok((nach, boden))
}
