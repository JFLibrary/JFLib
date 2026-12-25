// waten -- (Munster, water) vehicles and the player in the water
//
//   ImWasser     what a vehicle knows of the water: how deep it stands in it, how far it is flooded, whether its motor is drowned
//   vehicles     every tick the water pushes at its hull (wasser::wirken).  It wades as deep as its measures say (Angaben::watet);
//                deeper water runs in: after a few seconds the motor drowns, it goes on filling and lies on the ground.  Nobody
//                drives along the bottom.  Its crew gets out: such a vehicle is lost for the fight, though no wreck; pulled out by a
//                recovery vehicle's rope it runs dry and drives again.  One whose hull carries it floats and floods only through a leak
//   crews        do not drive into water that is too deep for them (meiden)
//   the player   walks slower the deeper it is, swims where he cannot stand, the current takes him along; out of a vehicle that sinks he
//                comes up beside it

use physics::math::{clamp, max, min, sin};
use physics::{BodyId, CharacterController, CharacterInput, CharacterParams, CharacterState, Filter, Simulation, Vec3};

use crate::panzer::{Auftrag, Panzer};
use crate::spiel::{figur_params, Eingabe, Modus, Spiel, DT};
use crate::wasser::{rumpf, wirken, Gewaesser, Kasten, Nass, Rumpf};

/// what a vehicle knows of the water
#[derive(Clone, Debug, PartialEq)]
pub struct ImWasser {
    /// its hull, how far it is flooded (Rumpf::voll)
    pub rumpf: Rumpf,
    /// what the water did to it in this tick (None: it touches none)
    pub nass: Option<Nass>,
    /// the level where it is, if water can stand there
    pub spiegel: Option<f64>,
    /// how deep the water stands over the ground line of its tracks or wheels (m; 0: none)
    pub tiefe: f64,
    /// water that runs into a hull that floats (m³/s): a hit under the water line, a hatch left open
    pub leck: f64,
    /// its motor is drowned
    pub abgesoffen: bool,
    /// ahead, behind: water too deep for it (looked at only for a crew of its own)
    pub zu_tief: [bool; 2],
}

/// flooded so far the motor drowns; one that floats has its motor higher
const ABGESOFFEN: [f64; 2] = [0.30, 0.65];
/// flooded so far the crew is out
pub const VERLOREN: f64 = 0.75;

impl ImWasser {
    pub fn neu(bau: &crate::bauart::Bauart) -> ImWasser {
        let mut rumpf = rumpf(&bau.wasser, bau.mitte, bau.halb, bau.w.masse);
        if bau.luft.is_some() {
            // (a fuselage is no wall)
            rumpf.stumpf = 1.0;
        }
        ImWasser { rumpf, nass: None, spiegel: None, tiefe: 0.0, leck: 0.0, abgesoffen: false, zu_tief: [false; 2] }
    }

    /// its crew is out, it lies in the water
    pub fn verloren(&self) -> bool {
        self.abgesoffen && self.rumpf.voll >= VERLOREN
    }

    /// it floats: the water carries at least half of what it weighs
    pub fn schwimmt(&self, masse: f64) -> bool {
        self.nass.is_some_and(|n| n.verdraengt > 0.5 * masse)
    }
}

/// one vehicle in this tick, before its own step: how deep it stands, what runs in, what the water pushes
pub fn tick(p: &mut Panzer, sim: &mut Simulation, w: &dyn Gewaesser) {
    let vorher = p.wasser.nass.take();
    if p.fracht.is_some() {
        return;
    }
    let l = p.lage(sim);
    let bau = p.bau.clone();
    let lang = 0.8 * bau.halb.z;
    let mitte = bau.mitte.z;
    let ort = |z: f64| l.transform_point(Vec3::new(0.0, 0.0, z));
    let punkte = [ort(mitte), ort(mitte + lang), ort(mitte - lang)];
    let unter = punkte.map(|q| w.spiegel_an(q).map(|s| (s, s - q.y)));
    p.wasser.spiegel = unter.iter().flatten().map(|u| u.0).next();
    // (its middle counts, an end that dips in a little less)
    let t = |k: usize| unter[k].map_or(0.0, |u| max(u.1, 0.0));
    p.wasser.tiefe = max(t(0), max(t(1), t(2)) - 0.3);
    let schwimmt = bau.wasser.schwimmt();
    let tot = p.zerstoert();
    let raum = p.wasser.rumpf.raum();
    // ---- what runs in, what runs out again
    let zu_tief = p.wasser.tiefe - bau.wasser.watet;
    let voll = p.wasser.rumpf.voll;
    // (a bay of a bridge and a boat lie flat in the water)
    let flach = bau.antriebslos() || bau.ponton.as_ref().is_some_and(|a| a.boot);
    let im_wasser = p.wasser.tiefe > if flach { 0.03 } else { 0.3 };
    let je = if tot && im_wasser {
        0.2
    } else if schwimmt {
        // (a floating bridge's link pumps in schwimmbruecke.rs, everything else that swims in schwimmen.rs)
        let q = if bau.ponton.is_some() { p.wasser.leck } else { crate::schwimmen::zulauf(p, &l, vorher) };
        if im_wasser { q / max(raum, 1e-6) } else { -0.04 }
    } else if zu_tief > 0.05 {
        clamp(0.05 + 0.12 * zu_tief, 0.05, 0.25)
    } else if zu_tief < -0.2 {
        -0.04
    } else {
        0.0
    };
    p.wasser.rumpf.voll = clamp(voll + je * DT, 0.0, 1.0);
    if p.wasser.rumpf.voll > ABGESOFFEN[usize::from(schwimmt)] {
        p.wasser.abgesoffen = true;
    } else if p.wasser.rumpf.voll <= 0.0 {
        p.wasser.abgesoffen = false;
    }
    if p.wasser.spiegel.is_none() {
        return;
    }
    // ---- a fire goes out where the water comes to the hull's middle, however it lies (of one that rests too)
    if p.schaden.brennt > 0.0 && geloescht(w, &bau, &l) {
        p.schaden.brennt = 0.0;
    }
    if p.steht_gehalten() && !p.wasser.schwimmt(bau.w.masse) {
        return;
    }
    let wellig = crate::schwimmen::wellig(p, w);
    p.wasser.nass = wirken(sim, p.koerper, -bau.mitte, &p.wasser.rumpf, &wellig, DT);
}

/// its middle lies under water, whichever way up it is (one that swims has it there anyway: nearly all of it): nothing on it burns or smokes
pub fn geloescht(w: &dyn Gewaesser, b: &crate::bauart::Bauart, l: &physics::Iso) -> bool {
    let m = l.transform_point(b.mitte);
    let auf = if b.wasser.schwimmt() { 0.8 * b.halb.y } else { 0.0 };
    w.spiegel_an(m).is_some_and(|s| s > m.y + auf)
}

/// how fast it can drive in the water it stands in (m/s): up to its hull's middle it pushes a wave before it, deeper it crawls
pub fn hoechstens(p: &Panzer) -> f64 {
    let t = p.wasser.tiefe;
    if t < 0.25 || p.bau.wasser.schwimmt() {
        return f64::INFINITY;
    }
    max(2.5, 11.0 - 8.5 * (t - 0.25))
}

/// what a crew of the computer's does near water too deep for its vehicle: it does not drive in, it drives out again
pub fn meiden(mut a: Auftrag, p: &Panzer) -> Auftrag {
    if p.flug.is_some() || p.bau.wasser.schwimmt() {
        return a;
    }
    match p.wasser.zu_tief {
        [true, false] if a.vor > -0.2 => (a.vor, a.bremse) = (-0.6, false),
        [false, true] if a.vor < 0.2 => (a.vor, a.bremse) = (0.6, false),
        [true, true] if a.vor.abs() > 0.0 => (a.vor, a.bremse) = (0.0, true),
        _ => {}
    }
    a
}

/// what a track or a wheel throws up whose sole is there: None: what lies on dry ground; water when it stands in it (true), nothing
/// when it goes over the water, on a bridge or a ferry's deck (false)
pub fn wirbelt(w: &dyn Gewaesser, sohle: Vec3) -> Option<bool> {
    (w.tiefe(sohle.x, sohle.z) > 0.10).then(|| w.spiegel(sohle.x, sohle.z).is_some_and(|s| sohle.y < s + 0.05))
}

/// is there water too deep for it ahead or behind, within the way it needs to stop
pub fn voraus(p: &mut Panzer, sim: &Simulation, w: &dyn Gewaesser) {
    p.wasser.zu_tief = zu_tief_voraus(p, sim, w);
}

/// that alone: (ahead, behind)
pub fn zu_tief_voraus(p: &Panzer, sim: &Simulation, w: &dyn Gewaesser) -> [bool; 2] {
    if p.flug.is_some() || p.bau.wasser.schwimmt() || p.fracht.is_some() {
        return [false; 2];
    }
    let l = p.lage(sim);
    let v = p.tempo(sim);
    let grenze = p.bau.wasser.watet - 0.15;
    [1.0, -1.0].map(|s| {
        let nase = p.bau.mitte.z + s * p.bau.halb.z;
        let weit = 3.0 + 1.6 * max(s * v, 0.0);
        [0.5, 0.5 * weit, weit].iter().any(|d| {
            let q = l.transform_point(Vec3::new(0.0, 0.0, nase + s * d));
            // (over a bridge: it carries, a floating one's plates too)
            w.tiefe(q.x, q.z) > grenze && {
                let o = Vec3::new(q.x, l.pos.y + 1.2, q.z);
                let boden = sim.world().ray_cast(o, -Vec3::Y, 8.0, &Filter::mask(crate::welt::EBENE_WELT | crate::welt::EBENE_DECK)).map_or(f64::MIN, |(_, h)| o.y - h.t);
                w.spiegel_an(Vec3::new(q.x, l.pos.y, q.z)).is_some_and(|s| s - boden > grenze)
            }
        })
    })
}

/// where a way from `o` along `d`, so long, goes through the surface of water deeper than a hand -> how far on, the place
pub fn durchs_wasser(w: &crate::munster::Gelaende, o: Vec3, d: Vec3, lang: f64) -> Option<(f64, Vec3)> {
    let e = o + d * lang;
    if d.y >= 0.0 || w.land.is_none() && e.y > crate::fluss::UFER_Y + 60.0 {
        return None;
    }
    let s = w.spiegel_an(e).or_else(|| w.spiegel_an(o))?;
    if o.y <= s || e.y > s {
        return None;
    }
    let t = (o.y - s) / -d.y;
    let p = o + d * t;
    (w.wasser(p.x, p.z) > 0.15).then_some((t, p))
}

/// the loads, the turrets and tails that were blown off: they fall in, float as long as they are not full, sink
pub fn lose(g: &mut crate::gefecht::Gefecht, sim: &mut Simulation, w: &dyn Gewaesser) {
    let nass = |sim: &Simulation, k: BodyId| sim.iso(k).is_some_and(|i| w.spiegel_an(i.pos).is_some_and(|s| i.pos.y < s + 2.0));
    for s in g.ladung.stuecke.iter_mut().filter(|s| s.halt == crate::ladung::Halt::Frei) {
        if !nass(sim, s.koerper) {
            continue;
        }
        let a = &crate::ladung::SORTEN[s.sorte];
        // (its body's origin: the middle of the box)
        let mut r = Rumpf::neu(alloc::vec![Kasten { mitte: Vec3::ZERO, halb: a.halb, dicht: 0.9 }]).aus_stahl(a.masse);
        r.voll = s.voll;
        if wirken(sim, s.koerper, Vec3::ZERO, &r, w, DT).is_some() {
            // (a crate takes a minute, a tight drum floats on)
            s.voll = min(s.voll + if a.rund { 0.0 } else { DT / 60.0 }, 1.0);
        }
    }
    for p in g.panzer.iter() {
        let Some(k) = p.schaden.ende.and_then(|e| e.turm_ab).filter(|k| nass(sim, *k)) else { continue };
        let halb = match p.bau.luft.as_ref() {
            Some(f) => f.wrack_halb * 0.88,
            None => p.bau.turm_halb * 0.94,
        };
        let mut r = Rumpf::neu(alloc::vec![Kasten { mitte: Vec3::ZERO, halb, dicht: 0.4 }]).aus_stahl(0.15 * p.bau.w.masse);
        r.voll = 1.0;
        wirken(sim, k, Vec3::ZERO, &r, w, DT);
    }
}

// ---- the player

/// the feet hang so far under the level while he swims; where he can stand he wades
pub const SCHWIMMTIEFE: f64 = 1.42;
const STEHT: f64 = 1.28;
/// swimming (m/s), with the key that runs
const TEMPO: [f64; 2] = [0.8, 1.35];

/// the player in the water
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Schwimmer {
    /// he swims (else he stands or wades)
    pub an: bool,
    /// how deep he stands in it (m), the level there
    pub tiefe: f64,
    pub spiegel: f64,
    /// how far his arms are in their stroke (0 .. 1), how fast he moves through the water (m/s)
    pub zug: f64,
    pub fahrt: f64,
}

/// the controller that swims: nothing pulls it down, this file says how fast it goes
fn schwimm_params() -> CharacterParams {
    CharacterParams { gravity: 0.0, jump_height: 0.0, step_height: 0.05, ..figur_params() }
}

impl Spiel {
    /// where his feet are when he swims at a place (None: dry, or he can stand there)
    pub(crate) fn schwimmhoehe(&self, x: f64, z: f64) -> Option<f64> {
        let k = self.karte.as_ref()?;
        let s = k.gelaende.spiegel(x, z)?;
        (s - k.hoehe(x, z) > SCHWIMMTIEFE).then_some(s - SCHWIMMTIEFE)
    }

    /// how much of his pace the water leaves him: 1 dry .. 0.4 up to the chest
    pub(crate) fn waten(&mut self) -> f64 {
        let p = self.figur.position;
        let Some(k) = self.karte.as_ref() else { return 1.0 };
        let s = k.gelaende.spiegel_an(p);
        self.schwimmer.tiefe = s.map_or(0.0, |s| max(s - p.y, 0.0));
        self.schwimmer.spiegel = s.unwrap_or(0.0);
        1.0 - 0.6 * clamp(self.schwimmer.tiefe / 1.2, 0.0, 1.0)
    }

    /// he swims in this tick (-> true), or can stand
    pub(crate) fn schwimmen(&mut self, e: &Eingabe) -> bool {
        let p = self.figur.position;
        let Some((g, grund)) = self.karte.as_ref().map(|k| (k.gelaende.clone(), k.hoehe(p.x, p.z))) else { return false };
        let Some(s) = g.spiegel_an(p) else {
            self.schwimmer = Schwimmer::default();
            return false;
        };
        let tief = s - max(grund, p.y);
        // (on a sunken vehicle's roof he can stand too)
        let steht = s - grund < STEHT || self.figur.grounded && s - p.y < STEHT;
        if steht || !self.schwimmer.an && tief < SCHWIMMTIEFE - 0.04 {
            self.schwimmer.an = false;
            return false;
        }
        if !self.schwimmer.an {
            self.haltung_zuruecksetzen();
        }
        // ---- towards where he wants, the current takes him along, the water holds him up
        let schnell = e.laufen && !self.haende_voll();
        let hin = game::camera::walk_dir(self.kamera.yaw, clamp(e.vor, -1.0, 1.0), clamp(e.seite, -1.0, 1.0)) * TEMPO[usize::from(schnell)];
        let f = g.stroemung(p.x, p.z);
        let v = self.figur.velocity;
        let soll = Vec3::new(hin.x + f[0], 0.0, hin.z + f[1]);
        let zu = |a: f64, b: f64| a + (b - a) * min(2.2 * DT, 1.0);
        let wiegt = 0.03 * sin(core::f64::consts::TAU * self.takt as f64 * DT / 2.6);
        // (his feet stay clear of the ground: on it they would stop him)
        let hoch = clamp(4.0 * (max(s - SCHWIMMTIEFE + wiegt, grund + 0.08) - p.y), -2.0, 2.0);
        // (who falls in goes under first, the water stops him)
        let v = Vec3::new(zu(v.x, soll.x), v.y + (hoch - v.y) * min(6.0 * DT, 1.0), zu(v.z, soll.z));
        // (off the ground: his feet on it would hold him)
        let ab = Vec3::new(0.0, if self.figur.grounded { 0.05 } else { 0.0 }, 0.0);
        let vorher = CharacterState { position: p + ab, velocity: v, crouched: false, ..self.figur };
        let filter = Filter::mask(crate::haltung::masse());
        let input = CharacterInput { wish: Vec3::ZERO, run: false, jump: false, crouch: false };
        let (st, _) = CharacterController::new(schwimm_params()).step(&vorher, self.sim.world(), &filter, &input, DT);
        self.figur = st;
        self.luft = 0;
        let v = Vec3::new(st.velocity.x - f[0], 0.0, st.velocity.z - f[1]);
        let fahrt = v.length();
        let x = &mut self.schwimmer;
        (x.an, x.tiefe, x.spiegel, x.fahrt) = (true, s - st.position.y, s, fahrt);
        x.zug = {
            let z = x.zug + DT * (0.35 + 0.45 * fahrt);
            if z >= 1.0 { z - 1.0 } else { z }
        };
        if hin.length() > 0.05 {
            let d = game::camera::wrap_angle(physics::math::atan2(-hin.x, -hin.z) - self.gier);
            let max = 2.4 * DT;
            self.gier = game::camera::wrap_angle(self.gier + clamp(d, -max, max));
        }
        true
    }

    /// what the water does to the vehicle the player is in: he hears of it, and gets out when it goes down
    pub(crate) fn im_wasser(&mut self) {
        if self.modus != Modus::ImPanzer {
            return;
        }
        let Some(p) = self.panzer().filter(|p| !p.bau.art.fliegt() || p.wasser.tiefe > 0.5) else { return };
        let (voll, tief, aus) = (p.wasser.rumpf.voll, p.wasser.tiefe, p.wasser.abgesoffen);
        let l = p.lage(&self.sim);
        let (dach, halb) = (p.bau.dach, p.bau.halb);
        let raus = p.wasser.verloren() && tief > 0.8;
        // (said once each time it begins)
        let stufe = if voll <= 0.0 { 0 } else if aus { 2 } else { 1 };
        if stufe > self.wasser_gesagt {
            self.melde(if stufe == 2 { "Der Motor ist abgesoffen." } else { "Wasser dringt ein: zurück ans Ufer!" }, alloc::vec::Vec::new());
        }
        self.wasser_gesagt = stufe;
        if !raus {
            return;
        }
        // out through the hatch: beside it on the water, or on its roof as long as that is dry
        let oben = l.transform_point(Vec3::new(0.0, dach, 0.0));
        let s = self.karte.as_ref().and_then(|k| k.gelaende.spiegel(oben.x, oben.z)).unwrap_or(oben.y);
        let neben = l.transform_point(Vec3::new(halb.x + 0.9, 0.0, 0.0));
        let ort = if oben.y > s - 0.6 { oben + Vec3::new(0.0, 0.05, 0.0) } else { Vec3::new(neben.x, s - SCHWIMMTIEFE, neben.z) };
        self.figur = CharacterState::new(ort);
        self.gier = self.kamera.yaw;
        self.zu_fuss();
        self.melde("Das Fahrzeug sinkt: Du bist ausgestiegen.", alloc::vec::Vec::new());
    }
}
