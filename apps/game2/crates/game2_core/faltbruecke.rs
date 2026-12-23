// faltbruecke -- (Munster, water) the ribbon bridges: links without an engine that a lorry lets slide into the water and takes up again, a
// boat that pushes them together (schwimmbruecke.rs has the links, brueckenbau.rs the crews of those that drive themselves)
//
//   Ladegestell   what a lorry's file says of its rollers (Bauart::ladegestell)
//   Gleiten       a link on its way off a lorry, or up onto it
//   Faehrbau      a ferry the computer's crews build of three of them, and take away again
//
// A link on its lorry is freight (Panzer::fracht): it goes where the lorry goes.  Backed up to water that is deep enough the lorry lets it
// slide off: level over the rollers, tipping over the last one, afloat.  There it unfolds by itself and lies as if at anchor.  A boat takes hold
// of its side and pushes it, alone or with all that hangs on it.  The lorry gets it back the same way: the link folds, the rope pulls it up.
//
// The crews: one lorry after the other goes out of its row down the lane, backs down the ramp, lets its link go and waits farther down the lane;
// the boat pushes each link to the one before it.  At the end the ferry lies at the ramp, its ramps on the paved bank.

use alloc::string::String;
use alloc::vec::Vec;

use physics::math::{atan2, clamp, max, min, sincos, sqrt};
use physics::{Iso, Quat, Simulation, Vec3};

use crate::bauart::{Art, Bauart};
use crate::daten::Daten;
use crate::fluss;
use crate::gefecht::{Gefecht, Was};
use crate::panzer::{Auftrag, Befehl, GRAD};
use crate::schwimmbruecke::{voraus, wickel};
use crate::spiel::{Spiel, DT};
use crate::umfeld::{Laut, LautArt};
use crate::wasser::Gewaesser;
use crate::welt::EBENE_PANZER;

const PI: f64 = core::f64::consts::PI;

/// a lorry's rollers: the middle of what lies on them (its underside), where it slides off behind (z), whose links it carries
#[derive(Clone, Debug)]
pub struct Ladegestell {
    pub unten: Vec3,
    pub heck: f64,
    pub bauart: String,
}

impl Ladegestell {
    pub fn lesen(d: &Daten) -> Result<Option<Ladegestell>, String> {
        let Some(g) = d.get("LADEGESTELL") else { return Ok(None) };
        let u = g.get("unten").and_then(|v| v.zahlen::<3>()).ok_or("LADEGESTELL: unten: [x, y, z] erwartet")?;
        Ok(Some(Ladegestell {
            unten: Vec3::new(u[0], u[1], u[2]),
            heck: g.get("heck").and_then(|v| v.zahl()).ok_or("LADEGESTELL: heck fehlt")?,
            bauart: g.get("bauart").and_then(|v| v.text()).ok_or("LADEGESTELL: bauart fehlt")?.into(),
        }))
    }
}

/// a link on its way off a lorry or up onto it: how far its middle has gone back from its place there (m)
#[derive(Clone, Debug)]
pub struct Gleiten {
    pub laster: usize,
    pub glied: usize,
    pub s: f64,
    /// up onto the lorry; it lies the other way round there
    pub auf: bool,
    pub kehrt: bool,
    /// where it was against the way it takes when the rope pulled first (None: it still folds)
    von: Option<Iso>,
    v: f64,
    /// (s) since the order
    seit: f64,
}

impl Gleiten {
    /// it folds up first, the winch pulls it after that
    pub fn faltet(&self) -> bool {
        self.auf && self.von.is_none()
    }
}

/// how steeply it tips over the last roller; how far behind that its near end is afloat (m)
const KIPPT: f64 = 13.0 * GRAD;
const DAHINTER: f64 = 1.3;
/// how fast it slides (m/s): off, up
const AB: f64 = 1.3;
const HOCH: f64 = 0.65;
/// the water has to be so deep (m) under the lorry's tail, where the link will lie
const TIEF_HECK: f64 = 0.45;
const TIEF: f64 = 0.85;
/// so near its place behind the lorry it can be taken up (m, radians)
pub const NAH: f64 = 2.8;
pub const GERADE: f64 = 17.0 * GRAD;

/// how deep a folded link lies in the water (m)
fn tiefgang(b: &Bauart) -> f64 {
    b.w.masse / (800.0 * 4.0 * b.halb.x * b.halb.z)
}

/// from its place on the rollers until it floats free (m)
fn strecke(g: &Ladegestell, b: &Bauart) -> f64 {
    g.unten.z - g.heck + b.halb.z + DAHINTER
}

fn glatt(x: f64) -> f64 {
    let x = clamp(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// where a link's frame is that has gone back so far: `l` the lorry's, `spiegel` the water's level
fn auf_dem_weg(g: &Ladegestell, b: &Bauart, l: &Iso, spiegel: f64, s: f64, kehrt: bool) -> Iso {
    let hoch = b.mitte.y - b.halb.y;
    let t = max(s - (g.unten.z - g.heck), 0.0);
    // ---- over the rollers, tipping over the last one
    let w = KIPPT * glatt(t / 1.4);
    let (sw, cw) = sincos(w);
    let unten = if t > 0.0 { Vec3::new(g.unten.x, g.unten.y - t * sw, g.heck - t * cw) } else { Vec3::new(g.unten.x, g.unten.y, g.unten.z - s) };
    let dreh = Quat::from_axis_angle(Vec3::Y, if kehrt { PI } else { 0.0 });
    let rot = Quat::from_axis_angle(Vec3::X, -w).mul(dreh);
    let rollt = l.mul(&Iso::new(unten - rot.rotate(Vec3::new(b.mitte.x, hoch, b.mitte.z)), rot));
    let k = glatt((t - 0.40 * b.halb.z) / (0.60 * b.halb.z + DAHINTER));
    if k <= 0.0 {
        return rollt;
    }
    // ---- afloat behind it
    let vorn = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    let rot = Quat::from_axis_angle(Vec3::Y, atan2(vorn.x, vorn.z)).mul(dreh);
    let m = l.transform_point(Vec3::new(g.unten.x, g.unten.y, g.heck - t));
    let m = Vec3::new(m.x, spiegel - tiefgang(b), m.z) - rot.rotate(Vec3::new(b.mitte.x, hoch, b.mitte.z));
    Iso::new(rollt.pos.lerp(m, k), game::nlerp(rollt.rot, rot, k))
}

// ---- the crews

/// a lorry's crew
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fahrt {
    /// in its row; it has not been out yet
    #[default]
    Steht,
    /// down the lane, past the ramp
    Vor,
    /// back down the ramp
    Zurueck,
    /// it lets its link go, or pulls it up
    Laedt,
    /// up the ramp and on down the lane; it waits there for the others
    Weg,
    Wartet,
    /// back up the lane into its place
    Heim,
    Daheim,
}

/// the boat's crew: which link it is busy with
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boot {
    /// for the n-th link to float
    Wartet(usize),
    /// to its side
    Hin(usize),
    /// it pushes it to its place
    Schiebt(usize),
    /// it lets go and backs off
    Los(usize),
    /// to the ferry's middle, with it to the ramp, the ramps go down
    Mitte,
    Landet,
    Liegt,
    // ---- away with it
    Hebt,
    /// it brings the n-th link to where its lorry gets it, stands by
    Bringt(usize),
    Dabei(usize),
    Heim,
    Daheim,
}

/// a ferry the crews build or take away
#[derive(Clone, Debug)]
pub struct Faehrbau {
    pub laster: Vec<usize>,
    /// the links: as they went into the water, or from the bank outwards while they are taken out
    pub glieder: Vec<usize>,
    pub boot: usize,
    pub fahrt: Vec<Fahrt>,
    pub tut: Boot,
    /// where the lorries stood, where the boat lay
    heim: Vec<([f64; 2], f64)>,
    anleger: [f64; 3],
    pub abbau: bool,
    pub fertig: bool,
    /// whom the player took into his own hands
    pub hand: Option<usize>,
}

/// the ramp they use, the lane before it (x), how wide they turn (m)
const RAMPE: usize = 0;
const GASSE: f64 = 852.0;
const BOGEN: f64 = 14.0;
/// so far down the ramp a lorry's tail goes (m)
const HINAB: f64 = 20.5;
/// so far beyond the bend they stop before they back up, so far on the others wait, one behind the other
const VORBEI: f64 = 3.0;
const WARTEN: f64 = 15.0;
/// a ferry has so many links
pub const GLIEDER: usize = 3;
/// how fast they drive (m/s): along the lane, in a bend, back, down the ramp
const LAND: f64 = 5.0;
const KURVE: f64 = 2.6;
const RUECK: f64 = 2.2;
const RAMPE_TEMPO: f64 = 1.3;
/// how fast the boat goes alone, with a link, the last bit
const FAEHRT: f64 = 2.6;
const SCHIEBT: f64 = 1.1;
const SACHT: f64 = 0.45;

/// a point behind the middle of a lorry's hull: the middle between the axles that do not steer (z)
fn hinterachse(b: &Bauart) -> (f64, f64) {
    let fest: Vec<f64> = b.achsen.iter().zip(&b.lenken).filter(|(_, l)| **l == 0.0).map(|(z, _)| *z).collect();
    let m = fest.iter().sum::<f64>() / fest.len().max(1) as f64;
    (m, b.achsen[0] - m)
}

/// a bend of a quarter in short pieces: from a point along the z axis into the x axis
fn viertel(aus: [f64; 2], nach_x: f64, von_z: f64) -> impl Iterator<Item = [f64; 2]> {
    // (`aus`: where the straight along z ends; to the side of nach_x, from there on along z against von_z)
    (0..=12).map(move |k| {
        let (s, c) = sincos(0.5 * PI * f64::from(k) / 12.0);
        [aus[0] + nach_x * BOGEN * (1.0 - c), aus[1] - von_z * BOGEN * s]
    })
}

impl Gefecht {
    // ---- the links on their lorries

    /// the link a lorry carries
    pub fn traegt_glied(&self, laster: usize) -> Option<usize> {
        self.panzer[laster].bau.ladegestell.as_ref()?;
        self.panzer.iter().position(|p| p.fracht.is_some_and(|f| f.0 == laster))
    }

    /// what the crew of such a lorry or boat is at by itself: a ferry (true: they take it apart)
    pub fn faehrt_faehre(&self, i: usize) -> Option<bool> {
        self.schwimm.faehren.iter().find(|f| f.beschaeftigt(i) && f.hand != Some(i)).map(|f| f.abbau)
    }

    /// whoever looks at a link that lies on its lorry looks at the lorry: the packet hides much of it
    pub(crate) fn glied_zeigt_laster(&self, dinge: &mut game::World) {
        for p in &self.panzer {
            let Some((k, _)) = p.fracht.filter(|(k, _)| p.bau.antriebslos() && self.panzer[*k].bau.ladegestell.is_some()) else { continue };
            let Some((an, text, aktion)) = dinge.get::<game::interact::Usable>(self.panzer[k].ding).map(|u| (u.enabled, u.prompt.clone(), u.action.clone())) else { continue };
            if let Some(mut u) = dinge.get_mut::<game::interact::Usable>(p.ding) {
                (u.enabled, u.prompt, u.action) = (an, text, aktion);
            }
        }
    }

    /// what stands in the list right after such a lorry is what it carries (at the beginning, after a fight)
    pub(crate) fn aufladen(&mut self, sim: &mut Simulation) {
        for k in 1..self.panzer.len() {
            let (g, b) = (self.panzer[k - 1].bau.clone(), self.panzer[k].bau.clone());
            let (Some(g), Some(a)) = (g.ladegestell.as_ref(), b.ponton.as_ref()) else { continue };
            if a.bauart != g.bauart || !b.antriebslos() || self.panzer[k].fracht.is_some() {
                continue;
            }
            let l = self.panzer[k - 1].lage(sim);
            let ort = auf_dem_weg(g, &b, &l, 0.0, 0.0, false);
            self.glied_festmachen(sim, k - 1, k, &ort);
        }
    }

    /// from now on it goes where the lorry goes
    fn glied_festmachen(&mut self, sim: &mut Simulation, laster: usize, glied: usize, ort: &Iso) {
        let l = self.panzer[laster].lage(sim);
        let p = &mut self.panzer[glied];
        p.fracht = Some((laster, l.inv_mul(&ort.mul(&Iso::at(p.bau.mitte)))));
        sim.set_gravity_scale(p.koerper, 0.0);
        sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
        sim.set_layers(p.koerper, EBENE_PANZER, 0);
        sim.set_iso(p.koerper, ort.mul(&Iso::at(p.bau.mitte)));
    }

    /// is the water behind a lorry deep enough for its link
    pub fn wurf_bereit(&self, sim: &Simulation, i: usize) -> bool {
        let (Some(g), Some(w)) = (&self.panzer[i].bau.ladegestell, self.wasser.as_ref()) else { return false };
        let l = self.panzer[i].lage(sim);
        let tief = |z: f64| { let q = l.transform_point(Vec3::new(0.0, 0.0, z)); w.tiefe(q.x, q.z) };
        tief(g.heck) > TIEF_HECK && tief(g.heck - 2.5) > 0.5 * (TIEF_HECK + TIEF) && tief(g.heck - 5.0) > TIEF
    }

    /// the folded or unfolded link behind a lorry it could take up now: which, how far it is from where it has to lie, how much askew, whether
    /// the other way round
    pub fn holbar(&self, sim: &Simulation, i: usize) -> Option<(usize, f64, f64, bool)> {
        let g = self.panzer[i].bau.ladegestell.as_ref()?;
        let l = self.panzer[i].lage(sim);
        let mut best: Option<(usize, f64, f64, bool)> = None;
        for (k, p) in self.panzer.iter().enumerate() {
            let frei = p.fracht.is_none() && !p.zerstoert() && p.bau.antriebslos() && p.bau.ponton.as_ref().is_some_and(|a| a.bauart == g.bauart) && p.ponton.as_ref().is_some_and(|q| q.schwimmt);
            if !frei {
                continue;
            }
            let e = auf_dem_weg(g, &p.bau, &l, p.wasser.spiegel.unwrap_or(fluss::SPIEGEL), strecke(g, &p.bau), false);
            let q = p.lage(sim);
            let weit = sqrt((q.pos.x - e.pos.x) * (q.pos.x - e.pos.x) + (q.pos.z - e.pos.z) * (q.pos.z - e.pos.z));
            let vor = |i: &Iso| { let v = i.rot.rotate(Vec3::new(0.0, 0.0, 1.0)); atan2(v.x, v.z) };
            let w = wickel(vor(&q) - vor(&e));
            let kehrt = w.abs() > 0.5 * PI;
            let schraeg = if kehrt { PI - w.abs() } else { w.abs() };
            if weit < 14.0 && best.is_none_or(|b| weit < b.1) {
                best = Some((k, weit, schraeg, kehrt));
            }
        }
        best
    }

    /// B in such a lorry: off with it, or up
    fn laden_taste(&mut self, sim: &Simulation, i: usize) -> &'static str {
        if let Some(n) = self.schwimm.gleiten.iter().position(|g| g.laster == i) {
            let g = &self.schwimm.gleiten[n];
            if g.auf && g.von.is_none() {
                self.schwimm.gleiten.remove(n);
                return "Abgebrochen.";
            }
            return "";
        }
        if self.panzer[i].fahrt.abs() > 0.4 {
            return "Zum Abladen erst anhalten.";
        }
        if let Some(k) = self.traegt_glied(i) {
            if self.panzer[k].zerstoert() {
                return "Dieses Glied schwimmt nicht mehr.";
            }
            if !self.wurf_bereit(sim, i) {
                return "Rückwärts weiter ins Wasser: hinter dem Heck ist es noch zu flach.";
            }
            self.schwimm.gleiten.push(Gleiten { laster: i, glied: k, s: 0.0, auf: false, kehrt: self.liegt_kehrt(k), von: None, v: 0.0, seit: 0.0 });
            // (the line at the bottom says it as long as it moves: ponton_hud.rs)
            return "";
        }
        match self.holbar(sim, i) {
            None => "Hier ist kein Glied zum Aufladen: mit dem Heck davor fahren.",
            Some((k, ..)) if (0..4).any(|e| self.nachbar(k, e).is_some()) => "Erst das Glied lösen.",
            Some((k, ..)) if self.panzer[k].ponton.as_ref().is_some_and(|q| q.last > 200.0 || q.rampen.iter().any(|r| r.legt > 0.0)) => "Erst die Rampen einholen und das Deck räumen.",
            Some((_, _, w, _)) if w > GERADE => "Gerade mit dem Heck davor stellen.",
            Some((_, d, ..)) if d > NAH => "Näher mit dem Heck heran.",
            Some((k, _, _, kehrt)) => {
                self.schwimm.gleiten.push(Gleiten { laster: i, glied: k, s: 0.0, auf: true, kehrt, von: None, v: 0.0, seit: 0.0 });
                ""
            }
        }
    }

    /// it lies the other way round on its lorry
    fn liegt_kehrt(&self, glied: usize) -> bool {
        self.panzer[glied].fracht.is_some_and(|f| f.1.rot.rotate(Vec3::new(0.0, 0.0, 1.0)).z < 0.0)
    }

    /// they slide
    fn gleiten_tick(&mut self, sim: &mut Simulation, laute: &mut Vec<Laut>) {
        let mut n = 0;
        while n < self.schwimm.gleiten.len() {
            let mut g = self.schwimm.gleiten[n].clone();
            g.seit += DT;
            let fertig = self.gleitet(sim, &mut g, laute);
            if fertig {
                self.schwimm.gleiten.remove(n);
            } else {
                self.schwimm.gleiten[n] = g;
                n += 1;
            }
        }
    }

    /// one of them -> it is done
    fn gleitet(&mut self, sim: &mut Simulation, g: &mut Gleiten, laute: &mut Vec<Laut>) -> bool {
        let (i, k) = (g.laster, g.glied);
        let (bi, bk) = (self.panzer[i].bau.clone(), self.panzer[k].bau.clone());
        let Some(gestell) = bi.ladegestell.as_ref() else { return true };
        if self.panzer[i].zerstoert() || self.panzer[k].zerstoert() {
            return self.panzer[k].fracht.is_none() || g.s < 0.5 || { self.glied_ablassen(sim, k, Vec3::ZERO); true };
        }
        let l = self.panzer[i].lage(sim);
        let spiegel = self.panzer[k].wasser.spiegel.or(self.panzer[i].wasser.spiegel).unwrap_or(fluss::SPIEGEL);
        let ganz = strecke(gestell, &bk);
        // ---- first it folds, its place goes to where the rope takes it
        if g.auf && g.von.is_none() {
            let ziel = auf_dem_weg(gestell, &bk, &l, spiegel, ganz, g.kehrt);
            let p = &self.panzer[k];
            let ort = p.lage(sim);
            let weit = sqrt((ort.pos.x - ziel.pos.x) * (ort.pos.x - ziel.pos.x) + (ort.pos.z - ziel.pos.z) * (ort.pos.z - ziel.pos.z));
            if weit > NAH + 3.0 || g.seit > 90.0 {
                if self.mein == i {
                    self.ansage = Some("Zu weit weg: neu ansetzen.");
                }
                return true;
            }
            let v = ziel.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
            self.fuehren(k, [ziel.pos.x, ziel.pos.z, atan2(-v.x, -v.z)], 0.5);
            let ruhig = sim.velocity(self.panzer[k].koerper).is_some_and(|v| v.0.length() < 0.35);
            if self.eingeklappt(k) && weit < 1.2 && ruhig {
                g.von = Some(ziel.inv_mul(&ort));
                g.s = ganz;
                self.glied_festmachen(sim, i, k, &ort);
                if let Some(q) = self.panzer[k].ponton.as_mut() {
                    (q.schwimmt, q.offen, q.aus, q.halt) = (false, false, false, None);
                }
                laute.push(Laut { art: LautArt::Gurt, ort: ort.pos });
            }
            return false;
        }
        // ---- along its way: gently off, gently onto its place
        let war = g.s;
        if g.auf {
            g.v = min(min(g.v + 0.35 * DT, HOCH), sqrt(2.0 * 0.25 * max(g.s, 0.0)) + 0.03);
            g.s = max(g.s - g.v * DT, 0.0);
        } else {
            g.v = min(g.v + 0.45 * DT, AB);
            g.s = min(g.s + g.v * DT, ganz);
        }
        let mut ort = auf_dem_weg(gestell, &bk, &l, spiegel, g.s, g.kehrt);
        if let Some(von) = g.von {
            let u = glatt((ganz - g.s) / 1.6);
            ort = ort.mul(&Iso::new(von.pos * (1.0 - u), game::nlerp(von.rot, Quat::IDENTITY, u)));
        }
        if let Some(f) = self.panzer[k].fracht.as_mut() {
            f.1 = l.inv_mul(&ort.mul(&Iso::at(bk.mitte)));
        }
        // (its far end goes in)
        let nass = gestell.unten.z - gestell.heck + 0.45 * bk.halb.z;
        if !g.auf && war < nass && g.s >= nass {
            let q = l.transform_point(Vec3::new(0.0, 0.0, gestell.heck - 1.4 * bk.halb.z));
            for x in [-1.0, 0.0, 1.0] {
                self.melden(Was::Wasser, Vec3::new(q.x, spiegel, q.z) + l.rot.rotate(Vec3::X) * x, Vec3::Y, -Vec3::Y, None);
            }
        }
        if g.auf {
            if g.s > 0.0 {
                return false;
            }
            laute.push(Laut { art: LautArt::Gurt, ort: ort.pos });
            if self.mein == i {
                self.ansage = Some("Das Glied liegt fest auf dem Lastwagen.");
            }
            return true;
        }
        if g.s < ganz {
            return false;
        }
        self.glied_ablassen(sim, k, l.rot.rotate(Vec3::new(0.0, 0.0, -0.9 * g.v)));
        if self.mein == i {
            self.ansage = Some("Das Glied schwimmt und klappt auf.");
        }
        true
    }

    /// a link is on its own again
    fn glied_ablassen(&mut self, sim: &mut Simulation, k: usize, v: Vec3) {
        let p = &mut self.panzer[k];
        let Some((laster, rel)) = p.fracht.take() else { return };
        sim.set_layers(p.koerper, EBENE_PANZER, crate::fracht::maske(&p.bau));
        sim.set_gravity_scale(p.koerper, 1.0);
        let koerper = p.koerper;
        let ort = self.panzer[laster].lage(sim).mul(&rel);
        sim.set_iso(koerper, ort);
        sim.set_velocity(koerper, Vec3::new(v.x, 0.0, v.z), Vec3::ZERO);
    }

    // ---- the player's keys

    /// in a lorry: B the link off or up; in a boat: V takes hold, couples what it holds, lets go, T the ramps; 1 and 2 the crews
    pub(crate) fn falt_tasten(&mut self, sim: &mut Simulation, b: &Befehl) {
        let i = self.mein;
        if self.panzer[i].zerstoert() {
            return;
        }
        if let Some(n) = b.waffe.filter(|n| *n < 2) {
            self.ansage = Some(if n == 0 { self.faehre_bauen(sim, i) } else { self.faehre_abbauen(i) });
            return;
        }
        let boot = self.panzer[i].bau.ponton.is_some();
        if b.vor != 0.0 || b.seite != 0.0 || b.arbeit || b.kuppeln && boot || b.auf && boot {
            if let Some(f) = self.schwimm.faehren.iter_mut().find(|f| f.beschaeftigt(i)) {
                f.hand = Some(i);
                self.ansage = Some("Du steuerst selbst. 1: Die Besatzung macht weiter.");
            }
        }
        if !boot {
            if b.arbeit {
                self.ansage = Some(self.laden_taste(sim, i)).filter(|s| !s.is_empty());
            }
            return;
        }
        if b.arbeit {
            self.ansage = Some("Die Glieder klappen von selbst auf; ein Lastwagen nimmt sie wieder auf (B).");
        }
        if b.auf {
            self.ansage = Some(match self.geschoben(i) {
                Some(k) => self.rampen_taste(sim, k),
                None => "Erst ein Glied fassen (V).",
            });
        }
        if b.kuppeln {
            self.ansage = Some(self.boot_taste(sim, i));
        }
    }

    fn boot_taste(&mut self, sim: &mut Simulation, i: usize) -> &'static str {
        use crate::schwimmbruecke::Lage;
        let haelt = self.geschoben(i);
        // (still on its way there, or the link it holds to the next one)
        if haelt.is_none() && self.glied_loesen(sim, i, 0) {
            return "Abgebrochen.";
        }
        match self.kandidat(sim, i) {
            Some((a, b, Lage::Bereit)) => {
                if haelt.is_some() {
                    self.koppeln(a, b);
                    return "Die Glieder ziehen sich heran …";
                }
                self.koppeln(b, a);
                return "Das Boot legt sich an …";
            }
            Some((_, _, Lage::Weit(_))) if haelt.is_none() => return "Näher heran, dann V.",
            Some((_, _, Lage::Schraeg(_))) if haelt.is_none() => return "Mit dem Bug gerade auf die Seite des Glieds, dann V.",
            _ => {}
        }
        let Some(k) = haelt else { return "Hier ist kein Glied: mit dem Bug an die Seite eines Glieds fahren." };
        // ---- a link in the middle: the boat goes; one at an end: that link comes off with it
        let reihe = self.reihe(k);
        if reihe.len() > 1 && (reihe[0].0 == k || reihe[reihe.len() - 1].0 == k) {
            return self.teilen(sim, k);
        }
        self.glied_loesen(sim, i, 0);
        "Das Boot ist los."
    }

    // ---- a tick of all that

    pub(crate) fn falten(&mut self, sim: &mut Simulation, laute: &mut Vec<Laut>) {
        for k in 0..self.panzer.len() {
            if !self.panzer[k].bau.antriebslos() || self.panzer[k].ponton.is_none() || self.panzer[k].zerstoert() {
                continue;
            }
            // (afloat it unfolds by itself, until a lorry wants it)
            let holt = self.schwimm.gleiten.iter().any(|g| g.glied == k);
            let frei = self.panzer[k].fracht.is_none();
            if let Some(q) = self.panzer[k].ponton.as_mut() {
                q.aus = frei && !holt && q.schwimmt || q.aus && !holt;
            }
        }
        self.gleiten_tick(sim, laute);
        self.faehrbau_tick(sim);
    }

    /// the order: three lorries and the boat of that kind build a ferry at the ramp
    pub(crate) fn faehre_bauen(&mut self, sim: &Simulation, i: usize) -> &'static str {
        let art = |k: usize| { let b = &self.panzer[k].bau; b.ponton.as_ref().map(|a| a.bauart.clone()).or(b.ladegestell.as_ref().map(|g| g.bauart.clone())) };
        let Some(meine) = art(i) else { return "" };
        if let Some(f) = self.schwimm.faehren.iter_mut().find(|f| f.boot == i || f.laster.contains(&i)) {
            if f.hand.take().is_some() {
                return "Die Besatzung macht weiter.";
            }
            return if f.fertig { "Die Fähre liegt schon bereit." } else if f.abbau { "Erst wird die Fähre abgebaut." } else { "Die Fähre wird schon gebaut." };
        }
        if self.schwimm.faehren.iter().any(|f| !f.fertig) {
            return "An der Rampe arbeitet schon eine andere Besatzung.";
        }
        // ---- who is there: lorries with their links on, a boat afloat
        let ruht = |k: usize| self.panzer[k].faehrt() && self.panzer[k].fahrt.abs() < 0.3;
        let reihe = |k: usize| { let o = self.panzer[k].lage(sim).pos; (o.z < fluss::RAMPEN[RAMPE].0[1], o.x) };
        let mut laster: Vec<usize> = (0..self.panzer.len()).filter(|&k| self.panzer[k].bau.ladegestell.as_ref().is_some_and(|g| g.bauart == meine) && ruht(k) && reihe(k).0 && self.traegt_glied(k).is_some_and(|n| !self.panzer[n].zerstoert())).collect();
        // (the one nearest to the lane goes first)
        laster.sort_by(|a, b| (reihe(*a).1 - GASSE).abs().total_cmp(&(reihe(*b).1 - GASSE).abs()));
        let boot = (0..self.panzer.len()).find(|&k| self.panzer[k].bau.ponton.as_ref().is_some_and(|a| a.boot && a.bauart == meine) && self.panzer[k].faehrt() && self.panzer[k].ponton.as_ref().is_some_and(|q| q.schwimmt) && self.nachbar(k, 0).is_none());
        let (Some(boot), true) = (boot, laster.len() >= GLIEDER) else { return "Dafür fehlen beladene Lastwagen in ihrer Reihe oder das Boot." };
        laster.truncate(GLIEDER);
        // ---- the water before the ramp is free
        let l0 = self.wurf_ort(laster[0]);
        let im_weg = self.panzer.iter().enumerate().any(|(k, p)| {
            let o = p.lage(sim).pos;
            k != boot && p.fracht.is_none() && o.x > l0 - 9.0 && o.x < l0 + 24.0 && (o.z - fluss::RAMPEN[RAMPE].0[1]).abs() < 9.0
        });
        if im_weg {
            return "Vor der Rampe liegt noch etwas: erst das Wasser dort frei machen.";
        }
        let glieder = laster.iter().filter_map(|&k| self.traegt_glied(k)).collect();
        let ort = |k: usize| { let l = self.panzer[k].lage(sim); ([l.pos.x, l.pos.z], self.panzer[k].richtung(sim)) };
        let heim = laster.iter().map(|&k| ort(k)).collect();
        let ([x, z], gier) = ort(boot);
        self.schwimm.faehren.push(Faehrbau { fahrt: alloc::vec![Fahrt::Steht; laster.len()], laster, glieder, boot, tut: Boot::Wartet(0), heim, anleger: [x, z, gier], abbau: false, fertig: false, hand: None });
        "Die Lastwagen fahren los, das Boot macht mit."
    }

    pub(crate) fn faehre_abbauen(&mut self, i: usize) -> &'static str {
        if self.schwimm.faehren.iter().any(|f| !f.fertig && !(f.boot == i || f.laster.contains(&i))) {
            return "An der Rampe arbeitet schon eine andere Besatzung.";
        }
        let Some(f) = self.schwimm.faehren.iter_mut().find(|f| f.boot == i || f.laster.contains(&i)) else { return "Hier liegt keine Fähre der Pioniere." };
        if f.abbau {
            return if f.hand.take().is_some() { "Die Besatzung macht weiter." } else { "Die Fähre wird schon abgebaut." };
        }
        if !f.fertig {
            return "Erst wird die Fähre fertig gebaut.";
        }
        (f.abbau, f.fertig, f.tut, f.hand) = (true, false, Boot::Hebt, None);
        "Die Fähre wird abgebaut."
    }

    /// where a link lies once its lorry has let it go at the ramp (x)
    fn wurf_ort(&self, laster: usize) -> f64 {
        let b = &self.panzer[laster].bau;
        let halb = self.traegt_glied(laster).map_or(3.45, |k| self.panzer[k].bau.halb.z);
        fluss::RAMPEN[RAMPE].0[0] + HINAB + halb + DAHINTER + if b.ladegestell.is_some() { 0.6 } else { 0.0 }
    }

    /// a lorry's way in this step: points the middle of its hind axles goes along, whether it backs along it
    fn laster_weg(&self, f: &Faehrbau, k: usize, fahrt: Fahrt) -> Option<(Vec<[f64; 2]>, bool)> {
        let b = &self.panzer[f.laster[k]].bau;
        let (achse, _) = hinterachse(b);
        let ([x, z], gier) = f.heim[k];
        // (it stands with its nose to the lane, on the one side of it or on the other)
        let nach = voraus(gier).x.signum();
        let platz = [x + nach * achse, z];
        let r = fluss::RAMPEN[RAMPE].0;
        let heck = b.ladegestell.as_ref()?.heck;
        let ende = r[1] + BOGEN + VORBEI;
        // (out of its place, round into the lane, past the ramp)
        let hinaus = || {
            let mut w = alloc::vec![platz];
            let mut bogen: Vec<[f64; 2]> = viertel([GASSE, z + BOGEN], -nach, 1.0).collect();
            bogen.reverse();
            w.extend(bogen);
            w
        };
        let hinunter = || {
            let mut w = alloc::vec![[GASSE, ende]];
            w.extend(viertel([GASSE, r[1] + BOGEN], 1.0, 1.0));
            w.push([r[0] + HINAB + heck - achse, r[1]]);
            w
        };
        let warten = [GASSE, ende + WARTEN * (f.laster.len() - 1 - k) as f64];
        Some(match fahrt {
            Fahrt::Vor => { let mut w = hinaus(); w.push([GASSE, ende]); (w, false) }
            Fahrt::Zurueck => (hinunter(), true),
            Fahrt::Weg => {
                let mut w = hinunter();
                w[0] = warten;
                w.reverse();
                (w, false)
            }
            Fahrt::Heim => {
                let mut w = hinaus();
                w.push(warten);
                w.reverse();
                (w, true)
            }
            _ => return None,
        })
    }

    /// what the crew of a lorry or a boat does with its wheels in this tick (None: it has no orders)
    pub(crate) fn falt_auftrag(&self, sim: &Simulation, i: usize) -> Option<Auftrag> {
        let f = self.schwimm.faehren.iter().find(|f| f.beschaeftigt(i) && f.hand != Some(i))?;
        let steht = Auftrag { bremse: true, ..Auftrag::default() };
        let Some(k) = f.laster.iter().position(|&w| w == i) else { return Some(steht) };
        let Some((weg, rueck)) = self.laster_weg(f, k, f.fahrt[k]) else { return Some(steht) };
        let p = &self.panzer[i];
        let (achse, radstand) = hinterachse(&p.bau);
        let l = p.lage(sim);
        let a = l.transform_point(Vec3::new(0.0, 0.0, achse));
        let (s, ganz) = entlang(&weg, [a.x, a.z]);
        let rest = ganz - s;
        let v = p.tempo(sim).abs();
        if rest < 0.15 || self.steht_im_weg(sim, f, i, rueck) {
            return Some(steht);
        }
        // ---- towards a point a little farther on
        let blick = if rueck { 4.5 } else { 5.5 };
        let z = punkt(&weg, s + blick);
        let d = l.rot.inverse_rotate(Vec3::new(z[0] - a.x, 0.0, z[1] - a.z));
        let lenkt = atan2(2.0 * radstand * d.x, d.x * d.x + d.z * d.z);
        let voll = max(p.bau.einschlag, 0.1);
        // ---- slower into a bend, down the ramp, at the end
        let krumm = atan2(d.x.abs(), d.z.abs());
        let rampe = a.x > fluss::RAMPEN[RAMPE].0[0] - 12.0;
        let mut soll = if rampe { RAMPE_TEMPO } else if rueck { RUECK } else { LAND };
        if krumm > 0.12 {
            soll = min(soll, if rueck { 1.4 } else { KURVE });
        }
        soll = min(soll, sqrt(2.0 * 0.5 * rest) + 0.10);
        let vor = soll / if rueck { p.bau.w.zurueck } else { p.bau.w.vor } + 0.30 * (soll - v);
        let vor = clamp(vor, 0.0, 1.0);
        Some(Auftrag { vor: if rueck { -vor } else { vor }, seite: clamp(-lenkt / voll, -1.0, 1.0), bremse: v > soll + 0.5, ..Auftrag::default() })
    }

    /// somebody stands or drives where a lorry wants to go
    fn steht_im_weg(&self, sim: &Simulation, f: &Faehrbau, i: usize, rueck: bool) -> bool {
        let l = self.panzer[i].lage(sim);
        let b = &self.panzer[i].bau;
        let sinn = if rueck { -1.0 } else { 1.0 };
        self.panzer.iter().enumerate().any(|(j, p)| {
            if j == i || p.fracht.is_some() || f.glieder.contains(&j) || p.ponton.as_ref().is_some_and(|q| q.schwimmt) || p.flug.as_ref().is_some_and(|f| f.luft) {
                return false;
            }
            let q = l.inverse_transform_point(p.lage(sim).transform_point(p.bau.mitte));
            let (vor, quer) = (q.z * sinn, q.x.abs());
            vor > 0.0 && vor < b.halb.z + if rueck { 2.0 } else { 4.0 } + min(p.bau.halb.z, 5.0) && quer < b.halb.x + 1.6
        })
    }

    /// every ferry's next step
    fn faehrbau_tick(&mut self, sim: &mut Simulation) {
        let mut n = 0;
        while n < self.schwimm.faehren.len() {
            let mut f = self.schwimm.faehren[n].clone();
            let hin = |k: usize| self.panzer[k].zerstoert() || self.panzer[k].wasser.verloren();
            if f.laster.iter().chain(&f.glieder).chain([&f.boot]).any(|&k| hin(k)) {
                if !f.fertig {
                    self.ansage = Some("Ein Teil der Fähre ist verloren: Die Besatzungen brechen ab.");
                }
                self.schwimm.faehren.remove(n);
                continue;
            }
            // (the last lorries still drive home while the ferry lies ready)
            self.laster_tick(sim, &mut f);
            if !f.fertig && f.hand != Some(f.boot) {
                self.boot_tick(sim, &mut f);
            }
            if f.abbau && f.tut == Boot::Hebt && f.fahrt.iter().all(|x| *x == Fahrt::Daheim) {
                f.fahrt.fill(Fahrt::Steht);
            }
            if f.abbau && f.tut == Boot::Daheim && f.fahrt.iter().all(|x| *x == Fahrt::Daheim) {
                self.ansage = Some("Die Fähre ist abgebaut.");
                self.schwimm.faehren.remove(n);
                continue;
            }
            self.schwimm.faehren[n] = f;
            n += 1;
        }
    }

    fn laster_tick(&mut self, sim: &Simulation, f: &mut Faehrbau) {
        let n = f.laster.len();
        for k in 0..n {
            let i = f.laster[k];
            if f.hand == Some(i) {
                continue;
            }
            let steht = self.panzer[i].tempo(sim).abs() < 0.12;
            let da = match self.laster_weg(f, k, f.fahrt[k]) {
                None => true,
                Some((weg, _)) => {
                    let (achse, _) = hinterachse(&self.panzer[i].bau);
                    let a = self.panzer[i].lage(sim).transform_point(Vec3::new(0.0, 0.0, achse));
                    let (s, ganz) = entlang(&weg, [a.x, a.z]);
                    ganz - s < 0.45 && steht
                }
            };
            if self.uhr.is_multiple_of(900) && !da && steht && self.laster_weg(f, k, f.fahrt[k]).is_some_and(|(_, rueck)| self.steht_im_weg(sim, f, i, rueck)) {
                self.ansage = Some("Ein Fahrzeug steht den Brückenlastwagen im Weg.");
            }
            let traegt = self.traegt_glied(i).is_some();
            let gleitet = self.schwimm.gleiten.iter().any(|g| g.laster == i);
            f.fahrt[k] = match f.fahrt[k] {
                // (once the one before it is out of its way)
                Fahrt::Steht if (k == 0 || f.fahrt[k - 1] == Fahrt::Wartet) && f.tut != Boot::Hebt => Fahrt::Vor,
                // (once there is room before the ramp, or its link lies there)
                Fahrt::Vor if da && if f.abbau { f.tut == Boot::Dabei(k) } else { self.platz_frei(sim, f, k) } => Fahrt::Zurueck,
                Fahrt::Zurueck if da => Fahrt::Laedt,
                Fahrt::Laedt if gleitet => Fahrt::Laedt,
                Fahrt::Laedt if traegt == f.abbau => Fahrt::Weg,
                Fahrt::Laedt => {
                    if self.uhr.is_multiple_of(30) {
                        self.laden_taste(sim, i);
                    }
                    Fahrt::Laedt
                }
                Fahrt::Weg if da => Fahrt::Wartet,
                // (all have been down there: home, the last one first, it stands deepest in the row)
                Fahrt::Wartet if f.fahrt[k + 1..].iter().all(|x| *x == Fahrt::Daheim) => Fahrt::Heim,
                Fahrt::Heim if da => Fahrt::Daheim,
                x => x,
            };
        }
    }

    /// the water where a lorry's link goes in is free
    fn platz_frei(&self, sim: &Simulation, f: &Faehrbau, k: usize) -> bool {
        let (x, z) = (self.wurf_ort(f.laster[k]), fluss::RAMPEN[RAMPE].0[1]);
        !self.panzer.iter().any(|p| {
            let o = p.lage(sim).pos;
            p.fracht.is_none() && p.ponton.as_ref().is_some_and(|q| q.schwimmt) && (o.x - x).abs() < 8.6 && (o.z - z).abs() < 8.0
        })
    }

    /// which of a link's ends or sides looks that way
    fn seite_nach(&self, sim: &Simulation, k: usize, nach: Vec3, seiten: bool) -> usize {
        let Some(a) = self.panzer[k].bau.ponton.as_ref() else { return 0 };
        let l = self.panzer[k].lage(sim);
        let e = if seiten { 2 } else { 0 };
        if l.rot.rotate(a.raus(e)).dot(nach) > 0.0 { e } else { e + 1 }
    }

    /// the boat to a link's downstream side, it takes hold there -> it has
    fn boot_an(&mut self, sim: &Simulation, boot: usize, k: usize) -> bool {
        if self.geschoben(boot) == Some(k) {
            return true;
        }
        if self.nachbar(boot, 0).is_some() {
            return false;
        }
        let e = self.seite_nach(sim, k, Vec3::new(0.0, 0.0, 1.0), true);
        let Some(z) = self.platz_neben(sim, (k, e), (boot, 0)) else { return false };
        let o = self.panzer[boot].lage(sim).pos;
        let (dx, dz) = (z[0] - o.x, z[1] - o.z);
        // (first along below the links, then up to it)
        let daneben = dx.abs() > 1.2;
        self.fuehren(boot, [z[0], if daneben { z[1] + 5.0 } else { z[1] + 0.7 }, z[2]], if !daneben && dz.abs() < 2.5 { SACHT } else { FAEHRT });
        let gerade = wickel(z[2] - self.panzer[boot].richtung(sim)).abs() < 0.10;
        if dx.abs() < 0.5 && dz.abs() < 1.2 && gerade && self.nachbar(k, e).is_none() {
            self.koppeln((k, e), (boot, 0));
        }
        false
    }

    /// a link's place moves, all that hangs on it with it -> how far it still is
    fn schieben(&mut self, sim: &Simulation, k: usize, ziel: [f64; 3], tempo: f64) -> f64 {
        let Some(h) = self.panzer[k].ponton.as_ref().and_then(|q| q.halt) else { return f64::INFINITY };
        let alle = self.verbund(k);
        let d = Vec3::new(ziel[0] - h[0], 0.0, ziel[1] - h[1]);
        let weit = d.length();
        let Some(q) = self.panzer[k].ponton.as_mut() else { return f64::INFINITY };
        let v = min(min(tempo, q.tempo_bau + 0.25 * DT), sqrt(2.0 * 0.15 * weit) + 0.02);
        q.tempo_bau = v;
        let d = d * (min(v * DT, weit) / max(weit, 1e-6));
        for &(n, _) in &alle {
            if let Some(q) = self.panzer[n].ponton.as_mut() {
                q.fahrt = [0.0; 3];
            }
        }
        self.ruecken(&alle, h, [d.x, d.z, clamp(wickel(ziel[2] - h[2]), -0.08 * DT, 0.08 * DT)]);
        let o = self.panzer[k].lage(sim).pos;
        max(weit, sqrt((ziel[0] - o.x) * (ziel[0] - o.x) + (ziel[1] - o.z) * (ziel[1] - o.z)))
    }

    /// straight over the river, whichever way round it lies (yaw)
    fn quer_im_fluss(&self, sim: &Simulation, k: usize) -> f64 {
        if self.panzer[k].richtung(sim) > 0.0 { 0.5 * PI } else { -0.5 * PI }
    }

    fn boot_tick(&mut self, sim: &mut Simulation, f: &mut Faehrbau) {
        let b = f.boot;
        let n = f.glieder.len();
        let r = fluss::RAMPEN[RAMPE].0;
        let x0 = self.wurf_ort(f.laster[0]);
        let (ost, west) = (Vec3::X, -Vec3::X);
        let offen = |g: &Gefecht, k: usize| g.panzer[k].fracht.is_none() && g.panzer[k].ponton.as_ref().is_some_and(|q| q.offen && q.schwimmt);
        f.tut = match f.tut {
            Boot::Wartet(k) => {
                self.fuehren_halt(b);
                if offen(self, f.glieder[k]) { Boot::Hin(k) } else { f.tut }
            }
            Boot::Hin(k) => if self.boot_an(sim, b, f.glieder[k]) { Boot::Schiebt(k) } else { f.tut },
            Boot::Schiebt(0) => {
                let k = f.glieder[0];
                // (so far out that the next one has room beside it)
                let teilung = self.panzer[k].bau.ponton.as_ref().map_or(7.0, |a| a.teilung);
                let ziel = [x0 + (n - 1) as f64 * teilung + if n > 1 { 2.6 } else { 0.0 }, r[1], self.quer_im_fluss(sim, k)];
                if self.schieben(sim, k, ziel, SCHIEBT) < 0.4 { Boot::Los(0) } else { f.tut }
            }
            Boot::Schiebt(k) => {
                let (g, vor) = (f.glieder[k], f.glieder[k - 1]);
                let (meins, seins) = (self.seite_nach(sim, g, ost, false), self.seite_nach(sim, vor, west, false));
                if self.nachbar(g, meins) == Some(vor) {
                    let fest = self.schwimm.kupplungen.iter().any(|q| q.gelenk.is_some() && [(q.a, q.b), (q.b, q.a)].contains(&((g, meins), (vor, seins))));
                    if !fest { f.tut } else if k + 1 == n { Boot::Mitte } else { Boot::Los(k) }
                } else {
                    if let Some(z) = self.platz_neben(sim, (vor, seins), (g, meins)) {
                        let weit = self.schieben(sim, g, [z[0] - 0.5, z[1], z[2]], if (self.panzer[g].lage(sim).pos.x - z[0]).abs() < 1.5 { SACHT } else { SCHIEBT });
                        if weit < 0.4 && wickel(z[2] - self.panzer[g].richtung(sim)).abs() < 0.08 {
                            self.koppeln((g, meins), (vor, seins));
                        }
                    }
                    f.tut
                }
            }
            Boot::Los(k) => {
                self.glied_loesen(sim, b, 0);
                // (a little back, out of the next one's way)
                let o = self.panzer[f.glieder[k]].lage(sim).pos;
                let a = self.panzer[f.glieder[k]].bau.ponton.as_ref().map_or(4.0, |a| a.umriss[0]);
                let z = [o.x + 1.0, o.z + a + self.panzer[b].bau.halb.z + 5.0, 0.0];
                self.fuehren(b, z, 1.2);
                if (self.panzer[b].lage(sim).pos.z - z[1]).abs() < 1.0 { Boot::Wartet(k + 1) } else { f.tut }
            }
            Boot::Mitte => {
                let m = f.glieder[n / 2];
                match self.geschoben(b) {
                    Some(k) if k == m => Boot::Landet,
                    Some(_) => {
                        self.glied_loesen(sim, b, 0);
                        f.tut
                    }
                    None => {
                        self.boot_an(sim, b, m);
                        f.tut
                    }
                }
            }
            Boot::Landet => {
                let k = f.glieder[n - 1];
                let e = self.seite_nach(sim, k, west, false);
                let o = self.panzer[k].lage(sim).pos;
                let liegt = self.panzer[k].ponton.as_ref().is_some_and(|q| q.rampen[e].liegt());
                if liegt {
                    f.fertig = true;
                    self.ansage = Some("Die Fähre liegt an der Rampe bereit.");
                    Boot::Liegt
                } else if self.panzer[k].ponton.as_ref().is_some_and(|q| q.rampen[e].soll) {
                    f.tut
                } else {
                    // (towards the bank until its ramps reach it)
                    let naeher = [o.x - 1.0, r[1], self.quer_im_fluss(sim, k)];
                    if self.rampe_reicht(sim, k, e) && (o.z - r[1]).abs() < 0.8 {
                        let mut enden = alloc::vec![(k, e, false)];
                        let j = f.glieder[0];
                        enden.push((j, self.seite_nach(sim, j, ost, false), true));
                        for (k, e, hoch) in enden {
                            if let Some(q) = self.panzer[k].ponton.as_mut() {
                                (q.rampen[e].soll, q.rampen[e].angehoben) = (true, hoch);
                            }
                        }
                    } else {
                        self.schieben(sim, k, naeher, SACHT);
                    }
                    f.tut
                }
            }
            Boot::Liegt => f.tut,
            Boot::Hebt => {
                let voll = f.glieder.iter().any(|&k| self.panzer[k].ponton.as_ref().is_some_and(|q| q.last > 300.0));
                if !voll {
                    for &k in &f.glieder {
                        if let Some(q) = self.panzer[k].ponton.as_mut() {
                            q.einholen();
                        }
                    }
                }
                let oben = f.glieder.iter().all(|&k| self.panzer[k].ponton.as_ref().is_some_and(|q| q.rampen.iter().all(|r| r.legt <= 0.0)));
                if voll && self.uhr.is_multiple_of(600) {
                    self.ansage = Some("Erst das Deck der Fähre räumen.");
                }
                if voll || !oben || f.fahrt.iter().any(|x| *x != Fahrt::Steht) {
                    f.tut
                } else {
                    // (from the bank outwards)
                    f.glieder.sort_by(|a, b| self.panzer[*a].lage(sim).pos.x.total_cmp(&self.panzer[*b].lage(sim).pos.x));
                    Boot::Bringt(0)
                }
            }
            Boot::Bringt(k) => {
                let g = f.glieder[k];
                let ziel = [x0, r[1], self.quer_im_fluss(sim, g)];
                let mit = self.verbund(g).iter().any(|x| x.0 == b);
                if !mit {
                    if self.nachbar(b, 0).is_some() && self.geschoben(b).is_some() {
                        self.glied_loesen(sim, b, 0);
                    }
                    self.boot_an(sim, b, g);
                    f.tut
                } else if self.schieben(sim, g, ziel, SCHIEBT) > 0.5 {
                    f.tut
                } else {
                    for e in 0..2 {
                        self.glied_loesen(sim, g, e);
                    }
                    if self.geschoben(b) == Some(g) {
                        self.glied_loesen(sim, b, 0);
                    }
                    Boot::Dabei(k)
                }
            }
            Boot::Dabei(k) => {
                // (out of the way of the link that folds)
                let g = f.glieder[k];
                if self.nachbar(b, 0).is_none() {
                    let o = self.panzer[b].lage(sim).pos;
                    self.fuehren(b, [x0 + 9.0, max(o.z, r[1] + 14.0), 0.0], 1.2);
                }
                if self.panzer[g].fracht.is_none() || f.fahrt[k] < Fahrt::Weg { f.tut } else if k + 1 < n { Boot::Bringt(k + 1) } else { Boot::Heim }
            }
            Boot::Heim => {
                self.fuehren(b, f.anleger, FAEHRT);
                let o = self.panzer[b].lage(sim).pos;
                if (o.x - f.anleger[0]).abs() < 0.6 && (o.z - f.anleger[1]).abs() < 0.6 { Boot::Daheim } else { f.tut }
            }
            Boot::Daheim => f.tut,
        };
    }
}

impl Faehrbau {
    /// its crew has something to do
    pub fn beschaeftigt(&self, i: usize) -> bool {
        if self.boot == i {
            return !self.fertig && self.tut != Boot::Daheim;
        }
        self.laster.iter().position(|&k| k == i).is_some_and(|k| self.fahrt[k] != Fahrt::Daheim)
    }
}

/// how far along a way the point next to a place is, how long the way is (m)
fn entlang(weg: &[[f64; 2]], o: [f64; 2]) -> (f64, f64) {
    let (mut best, mut bei, mut s) = (f64::INFINITY, 0.0, 0.0);
    for w in weg.windows(2) {
        let e = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let lang = sqrt(e[0] * e[0] + e[1] * e[1]);
        if lang < 1e-6 {
            continue;
        }
        let t = clamp(((o[0] - w[0][0]) * e[0] + (o[1] - w[0][1]) * e[1]) / (lang * lang), 0.0, 1.0);
        let (u, v) = (o[0] - w[0][0] - e[0] * t, o[1] - w[0][1] - e[1] * t);
        if u * u + v * v < best {
            (best, bei) = (u * u + v * v, s + t * lang);
        }
        s += lang;
    }
    (bei, s)
}

/// the point so far along a way; beyond its end straight on
fn punkt(weg: &[[f64; 2]], s: f64) -> [f64; 2] {
    let mut rest = s;
    let mut ende = ([0.0, 0.0], [0.0, 0.0]);
    for w in weg.windows(2) {
        let e = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let lang = sqrt(e[0] * e[0] + e[1] * e[1]);
        if lang < 1e-6 {
            continue;
        }
        let r = [e[0] / lang, e[1] / lang];
        if rest <= lang {
            return [w[0][0] + r[0] * rest, w[0][1] + r[1] * rest];
        }
        rest -= lang;
        ende = (w[1], r);
    }
    [ende.0[0] + ende.1[0] * rest, ende.0[1] + ende.1[1] * rest]
}

// ---- where they stand

/// what belongs together: the lorry, its link, the boat; the lorries' places (x, z; their noses to the lane), where the boat lies (z)
pub struct Zug {
    pub laster: Art,
    pub glied: Art,
    pub boot: Art,
    pub plaetze: [[f64; 2]; GLIEDER],
    pub anleger: f64,
}

/// on the paved bank's northern end: one behind the other west of the lane, side by side east of it; the boats below the ramp
pub const ZUEGE: [Zug; 2] = [
    Zug { laster: Art::M1977Cbt, glied: Art::Irb, boot: Art::M30Beb, plaetze: [[833.0, 499.5], [820.0, 499.5], [807.0, 499.5]], anleger: 558.0 },
    Zug { laster: Art::KrazPmp, glied: Art::Pmp, boot: Art::Bmk130, plaetze: [[875.0, 499.2], [875.0, 505.5], [875.0, 511.8]], anleger: 571.0 },
];

/// a boat's place at the near bank: as near as it floats (x)
pub fn anleger(w: &dyn Gewaesser, z: f64, halb: Vec3) -> f64 {
    let mut x = 880.0;
    while x < 960.0 && (-2..=2).any(|k| w.tiefe(x, z + 0.5 * f64::from(k) * halb.z) < 1.2) {
        x += 0.25;
    }
    x + halb.x
}

/// all of them to their places; the links lie on their lorries
pub fn hinstellen(s: &mut Spiel, hat: &dyn Fn(Art) -> bool) {
    let Some(g) = s.karte.as_ref().map(|k| k.gelaende.clone()) else { return };
    for z in &ZUEGE {
        if ![z.laster, z.glied, z.boot].into_iter().all(hat) {
            continue;
        }
        for [x, y] in z.plaetze {
            let o = (Vec3::new(x, fluss::UFER_Y + 0.05, y), if x < GASSE { -0.5 * PI } else { 0.5 * PI });
            for a in [z.laster, z.glied] {
                s.panzer_dazu(a, o, o);
            }
        }
        let halb = s.gefecht.as_ref().map_or(Vec3::new(1.5, 1.0, 3.5), |g| g.bau[z.boot.nr()].halb);
        let o = (Vec3::new(anleger(&*g, z.anleger, halb), fluss::SPIEGEL - 0.6, z.anleger), 0.0);
        s.panzer_dazu(z.boot, o, o);
    }
}
