// sanitaet -- (Munster) the ambulances: a box body on the two-axle lorry, the protected off-road one, the protected one on three axles.  They carry no
// weapon, a white cross on green, blue lights, and a stretcher that slides out of the rear on its rails and tilts at the end of them.
//
//   Ausbau         what the model's file says of it (BLAULICHT, the joint "trage" in NAME_masse.jfs)
//   blitz          how bright each blue light is in a tick
//   impl Panzer    the stretcher's tilt; whoever drives off waits until the stretcher is in
//   impl Gefecht   sani_tueren (the key), sanitaet (has the stretcher room?), hilfe (who is helped here)
//
// No crew aims at one of them: for the others it is what an empty vehicle is (Ziel::geparkt, Panzer::als_ziel), no crew fires at whatever stands
// behind it (panzer_ki.rs), none drives to where one was found (Gefecht::hinweise).  A stray shot does to it what it does to every vehicle.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::math::{clamp, sincos};
use physics::{Filter, Iso, Shape, Simulation, Vec3};

use crate::bauart::{Bauart, Gelenk, Nutzen};
use crate::daten::Daten;
use crate::gefecht::Gefecht;
use crate::panzer::{Befehl, Panzer};
use crate::umfeld::{Laut, LautArt};
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_HALS, EBENE_LADUNG, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

/// what a stretcher does not slide into
const IM_WEG: u32 = EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_PANZER | EBENE_DECK | EBENE_HALS | EBENE_LADUNG;
/// half the room it takes to the sides (m), how long the part is that dips when it tilts, how far a man's middle stays away from it
const HALB: f64 = 0.36;
const LANG: f64 = 1.40;
const MANN: f64 = 0.30;
/// doors are opened below this speed, shut by themselves above it (m/s)
const STEHT: f64 = 0.7;
const FAEHRT: f64 = 0.8;
/// a lamp's round (ticks), where in it it flashes, how long a flash takes to die (ticks)
const RUNDE: u64 = 48;
const BLITZE: [u64; 2] = [0, 9];
const VERGLUEHT: f64 = 8.0;

/// the stretcher: the joint it slides on, the one it tilts on, how far it is out when it begins to tilt (m)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trage {
    pub schub: usize,
    pub kippt: usize,
    pub ab: f64,
}

impl Trage {
    /// how far it is tilted when it is out so far (rad)
    pub fn winkel(&self, g: &[Gelenk], weit: f64) -> f64 {
        g[self.kippt].bis * clamp((weit - self.ab) / (g[self.schub].bis - self.ab), 0.0, 1.0)
    }
}

/// what makes a vehicle an ambulance
#[derive(Clone, Debug, PartialEq)]
pub struct Ausbau {
    /// its blue lights: the middle of each, how wide a bar it is (m; 0: a round one)
    pub lampen: Vec<(Vec3, f64)>,
    pub trage: Trage,
}

impl Ausbau {
    pub fn lesen(d: &Daten, gelenke: &[Gelenk]) -> Result<Option<Ausbau>, String> {
        let Some(l) = d.get("BLAULICHT") else { return Ok(None) };
        let l = l.liste().unwrap_or(&[]);
        let breit = d.get("BLAULICHT_BREIT").and_then(|v| v.liste()).unwrap_or(&[]);
        let lampen: Vec<(Vec3, f64)> = l.iter().zip(breit).filter_map(|(v, b)| Some((v.zahlen::<3>()?, b.zahl()?))).map(|(v, b)| (Vec3::new(v[0], v[1], v[2]), b)).collect();
        if lampen.is_empty() || lampen.len() != l.len() || lampen.len() != breit.len() {
            return Err(String::from("BLAULICHT: eine Liste von [x, y, z] erwartet, BLAULICHT_BREIT: ebenso viele Breiten"));
        }
        let kippt = gelenke.iter().position(|g| g.name == "trage").ok_or("BLAULICHT: das Gelenk trage fehlt")?;
        let schub = gelenke[kippt].wie.ok_or("trage: wie fehlt")?;
        let ab = d.get("GELENKE").and_then(|v| v.liste()).and_then(|v| v.get(kippt)).and_then(|g| g.get("ab")).and_then(|v| v.zahl()).ok_or("trage: ab fehlt")?;
        let g = &gelenke[schub];
        // (it comes out behind open doors, and is in before they shut)
        if !g.folgt || g.nutzen != Nutzen::Auf || !(ab > 0.0 && ab < g.bis) {
            return Err(format!("trage: {} steht nicht in FOLGT, oder ab liegt nicht auf seinem Weg", g.name));
        }
        Ok(Some(Ausbau { lampen, trage: Trage { schub, kippt, ab } }))
    }

    /// the room behind the vehicle the stretcher takes (from, to; the model's frame)
    pub fn raum(&self, b: &Bauart) -> [Vec3; 2] {
        let (s, k) = (&b.gelenke[self.trage.schub], &b.gelenke[self.trage.kippt]);
        let hinten = b.mitte.z - b.halb.z;
        let tief = 0.15 + LANG * sincos(k.bis).0;
        [Vec3::new(s.ort.x - HALB, s.ort.y - tief, hinten - s.bis - 0.10), Vec3::new(s.ort.x + HALB, s.ort.y + 0.75, hinten - 0.12)]
    }
}

/// how bright a blue light is in this tick (0 .. 1): a double flash, those beside each other take turns
pub fn blitz(takt: u64, lampe: usize) -> f64 {
    let t = (takt + RUNDE / 2 * (lampe as u64 % 2)) % RUNDE;
    BLITZE.iter().filter(|&&b| t >= b).map(|&b| { let k = clamp(1.0 - (t - b) as f64 / VERGLUEHT, 0.0, 1.0); k * k }).fold(0.0, f64::max)
}

impl Panzer {
    /// its stretcher is where it is while it drives (what has none too)
    pub fn trage_drin(&self) -> bool {
        self.bau.sanitaet.as_ref().is_none_or(|s| self.gelenke[s.trage.schub] <= self.bau.gelenke[s.trage.schub].ruhe)
    }

    /// its stretcher all the way out and tilted
    pub fn trage_draussen(&self) -> bool {
        self.bau.sanitaet.as_ref().is_some_and(|s| self.gelenke[s.trage.schub] >= self.bau.gelenke[s.trage.schub].bis)
    }

    /// every door of it wide open
    fn tueren_auf(&self) -> bool {
        self.bau.gelenke.iter().zip(&self.gelenke).filter(|(g, _)| g.nutzen == Nutzen::Auf && !g.folgt).all(|(g, w)| *w == g.bis)
    }

    /// before the step: the driver's foot on the pedal shuts it -> whether the brake holds until the stretcher is in
    pub(crate) fn trage_haelt(&mut self, b: Option<&Befehl>) -> bool {
        if self.bau.sanitaet.is_none() {
            return false;
        }
        if self.offen && b.is_some_and(|b| b.vor.abs() > 0.1) {
            self.offen = false;
            if !self.trage_drin() {
                self.sagt = Some("Erst fährt die Trage hinein.");
            }
        }
        !self.trage_drin()
    }

    /// after the joints: the stretcher's tilt; pulled or pushed along it shuts too
    pub(crate) fn trage_tick(&mut self) {
        let Some(s) = &self.bau.sanitaet else { return };
        self.gelenke[s.trage.kippt] = s.trage.winkel(&self.bau.gelenke, self.gelenke[s.trage.schub]);
        self.offen &= self.fahrt.abs() < FAEHRT && !self.zerstoert();
    }
}

impl Gefecht {
    /// the ambulance whose doors somebody on foot reaches: at its rear and beside it
    pub fn am_sanitaetswagen(&self, sim: &Simulation, ort: Vec3) -> Option<usize> {
        self.panzer.iter().position(|p| {
            if p.bau.sanitaet.is_none() || p.zerstoert() {
                return false;
            }
            let (a, h) = (p.lage(sim).inverse_transform_point(ort) - p.bau.mitte, p.bau.halb);
            a.x.abs() < h.x + 1.6 && a.z > -h.z - 3.4 && a.z < h.z + 0.6 && a.y.abs() < 2.8
        })
    }

    /// the key for its doors and its stretcher -> what is in the way
    pub(crate) fn sani_tueren(&mut self, sim: &Simulation, k: usize) -> Option<&'static str> {
        let p = self.panzer.get_mut(k).filter(|p| p.bau.sanitaet.is_some() && !p.zerstoert())?;
        if !p.offen && sim.velocity(p.koerper).is_some_and(|v| v.0.length() > STEHT) {
            return Some("Die Türen erst im Stand öffnen.");
        }
        p.offen = !p.offen;
        p.laute.push(Laut { art: LautArt::Gurt, ort: p.lage(sim).pos });
        let p = &self.panzer[k];
        (p.offen && self.trage_stoesst(sim, p)).then_some("Hinter dem Wagen ist kein Platz für die Trage.")
    }

    /// something stands where its stretcher would come out
    fn trage_stoesst(&self, sim: &Simulation, p: &Panzer) -> bool {
        let Some(s) = &p.bau.sanitaet else { return false };
        let [von, bis] = s.raum(&p.bau);
        let mut im = Vec::new();
        sim.world().overlap(&Shape::cuboid((bis - von) * 0.5), &p.lage(sim).mul(&Iso::at((von + bis) * 0.5)), &Filter::mask(IM_WEG).excluding(p.koerper), &mut im);
        !im.is_empty()
    }

    /// before the physics' step: a stretcher that has not come out yet waits until there is room for it, and until whoever stands behind it steps aside
    pub(crate) fn sanitaet(&mut self, sim: &Simulation, fuss: Option<Vec3>) {
        for k in 0..self.panzer.len() {
            let p = &self.panzer[k];
            let Some(s) = p.bau.sanitaet.as_ref().filter(|_| p.offen && p.trage_drin()) else { continue };
            let [von, bis] = s.raum(&p.bau);
            let steht = fuss.map(|o| p.lage(sim).inverse_transform_point(o)).is_some_and(|a| a.x > von.x - MANN && a.x < bis.x + MANN && a.z > von.z - MANN && a.z < bis.z + MANN && a.y > von.y - 2.0 && a.y < bis.y);
            let wartet = steht || self.trage_stoesst(sim, p);
            self.panzer[k].trage_wartet = wartet;
        }
    }

    /// (prepared: nobody on foot is ever hurt yet) the ambulance that would help whoever stands at `ort`: it stands, its doors are open, he is at its rear
    pub fn hilfe(&self, sim: &Simulation, ort: Vec3) -> Option<usize> {
        self.panzer.iter().position(|p| {
            if p.bau.sanitaet.is_none() || p.zerstoert() || !p.offen || !p.tueren_auf() || p.fahrt.abs() > 0.3 {
                return false;
            }
            let a = p.lage(sim).inverse_transform_point(ort);
            let hinten = p.bau.mitte.z - p.bau.halb.z;
            a.x.abs() < p.bau.halb.x + 1.0 && a.z > hinten - 4.0 && a.z < hinten + 0.4 && a.y.abs() < 2.5
        })
    }
}
