// gefecht -- (Munster) all the tanks: where they stand, the shells in the air, what a hit does, how a tank ends, what its crew mends
//
//   Gefecht      the tanks, the shells, what happened (Vorfall: for the picture and the ears), the fight
//   vor_schritt  before the physics' step: the player's hands and the crews', the shots, the shells' way of this tick, the fires
//   nach_schritt after it
//   beginnen     the fight: every tank goes to its place in the town, the crews wake; zuruecksetzen: all of them whole on the market again
//
// Two sides: the Tiger and the Leopard against the Sherman and the Abrams.  Before the fight the tanks stand without a crew, and
// the player climbs into whichever he likes; a hit on one wakes all the crews where they stand.  The tank the player sits in is his;
// when he gets out during a fight its own crew takes it over.
//
// What a hit does.  beschuss.rs says whether the shell went through and what it met inside.  Each part has its health: a dead motor or
// gearbox stops the tank, a jammed ring the turret, a gun with a blow in it fires no more, a cracked sight shows little.  Petrol and a
// shattered motor may burn; the crew has one or two means to put that out, then the fire finds the ammunition.  Ammunition that is hit hard
// goes up: flames out of the hatches for half a second, then the turret flies; behind the doors of the modern ones it burns away
// through the roof's panels and the tank lives on, slower to load.  A torn track holds the tank where it is.  Standing still and not
// burning, the crew mends one thing after the other.  What is left of the whole tank (struktur) falls with every shell that
// comes through; at nothing the crew gives it up.  Nobody is hurt: the crews are out before anybody looks.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::World;
use physics::math::{sincos, sqrt};
use physics::{Filter, Iso, MassProps, Mat3, Quat, RigidBody, Shape, Simulation, Vec3};
use base::rng::Pcg32;

use crate::bauart::{Antrieb, Art, Bauart, Gruppe, Nutzen, Teil};
use crate::beschuss::{abstand, beschuss, Anflug, Ausgang, Ergebnis, Ziel};
use crate::nebel::{Nebelbild, Nebelwolke, Ruehrt, Saeule, Wirbelfeld};
use crate::panzer::{gelenk_iso, turm_iso, Befehl, Ende, Flick, Hand, Legen, Panzer, Untergang, WEIT};
use crate::panzer_ki::{Ki, Lagebild, Strassen};
use crate::spiel::DT;
use crate::uhren::{messe, Uhr};
use crate::umfeld::{Hindernis, Laut, LautArt};
use crate::waffen::{Flug, Waffe};
use crate::welt::{EBENE_AUTO, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

/// what happened (its place, the surface's direction there, the way the shell flew)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Was {
    /// a shell met the town
    Einschlag,
    /// on a tank: it glanced off, stayed in the plate, went through, came out again
    Abpraller,
    Gestoppt,
    Durchschlag,
    Austritt,
    /// a shell, a rocket, a missile bursts (Vorfall::mass: how far)
    Sprengung,
    /// a piece of a clearing line goes off (Vorfall::richtung: the way it runs; raeumschnur.rs)
    Raeumung,
    /// a track tore (0 left, 1 right), is on its wheels again
    KetteRiss(u8),
    KetteGanz(u8),
    Geflickt,
    Brand,
    Geloescht,
    /// the ammunition behind the doors burns away through the roof
    Abblasen,
    /// flames out of the hatches: the ammunition goes up; then the turret flies
    Stichflamme,
    Explosion,
    /// a burning tank burns out
    Verpuffung,
    /// given up
    Aus,
    /// the turret comes down
    Aufschlag,
    /// (water) something that does not burst struck its surface: it splashes (Vorfall::mass: how big it is, 1 the Tiger's shell)
    Wasser,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vorfall {
    /// 1 the first of them all
    pub nr: u32,
    pub was: Was,
    pub ort: Vec3,
    pub normal: Vec3,
    pub richtung: Vec3,
    pub panzer: Option<u8>,
    /// how big it is: 1 the Tiger's shell; a blast: its radius (m)
    pub mass: f64,
    /// a blast: what burst, kg of explosive as TNT (Waffe::ladung; 0: anything else)
    pub ladung: f64,
    /// a hit on armour: which part of the tank
    pub gruppe: Option<Gruppe>,
    /// (military wave 2) a blast of what the player fired on foot (a grenade digs its small crater: munster.rs, Karte::granate)
    pub zu_fuss: bool,
}

/// how many of them are kept for a picture that comes late
const VORFAELLE: usize = 48;

/// a shell in the air
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geschoss {
    pub nr: u32,
    pub waffe: Waffe,
    /// whose
    pub von: usize,
    pub ort: Vec3,
    pub v: Vec3,
    pub weit: f64,
    /// what it goes through (at the muzzle; after a track or a tank what is left)
    pub durchschlag: f64,
    /// how often it glanced off
    pub prall: u8,
    /// a guided one's target; the flare it follows instead
    pub ziel: Option<usize>,
    pub koeder: Option<u32>,
    /// (military wave 2) a streak in the picture: every shell of a vehicle, of the player's bullets the tracers
    pub leucht: bool,
}

/// (military wave 2) `Geschoss::von` of what the player fires on foot (schuetze.rs)
pub const ZU_FUSS: usize = usize::MAX;
/// (military wave 2) a calibre below this is a rifle's bullet (mm): it wakes no crew and tears no track, it pushes what it meets as a machine
/// gun's bullet does, and it makes no sound where it meets something (no vehicle fires one: their machine guns' bullets are panzer.rs' Kugel)
pub const GEWEHR: f64 = 12.0;
/// what a rifle's bullet pushes (N s)
const GEWEHR_WUCHT: f64 = 9.0;

/// a burning flare behind a jet
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fackel {
    pub nr: u32,
    /// the group it left with
    pub gruppe: u32,
    pub ort: Vec3,
    pub v: Vec3,
    pub seit: f64,
}

/// how long one burns (s)
pub const FACKEL_DAUER: f64 = 4.5;

/// what the player reads of a hit: his own, or one on his tank
#[derive(Clone, Debug, PartialEq)]
pub struct Treffermeldung {
    pub takt: u64,
    /// on the player's tank; (military wave 2) what he fired on foot
    pub auf_mich: bool,
    pub zu_fuss: bool,
    /// which kind was hit
    pub art: Art,
    pub ausgang: Ausgang,
    pub platte: String,
    /// the plate as the shell met it (mm), the way it came (degrees from square on)
    pub wirksam: f64,
    pub winkel: f64,
    pub teile: Vec<Teil>,
    pub kette: bool,
    pub ende: Option<Ende>,
    /// the way it came from (a unit vector; a blast: from its middle)
    pub her: Vec3,
}

/// a bridge that lies
#[derive(Clone, Debug)]
pub struct Bruecke {
    pub von: usize,
    pub art: usize,
    /// the frame its roadway is told in, its pieces (the joint whose group it is, where)
    pub lage: Iso,
    pub teile: Vec<(usize, Iso)>,
    koerper: physics::BodyId,
}

/// a place and a yaw
pub type Standplatz = (Vec3, f64);

pub struct Gefecht {
    pub bau: Vec<Arc<Bauart>>,
    pub panzer: Vec<Panzer>,
    /// the tank the player is in, or was in last
    pub mein: usize,
    /// (military wave 1) the side the player took on the military home screen: 0 blue, 1 red
    pub seite: u8,
    pub geschosse: Vec<Geschoss>,
    pub vorfaelle: Vec<Vorfall>,
    pub meldung: Option<Treffermeldung>,
    /// a rope: who tows whom; the bridges that lie: whose, where, their bodies; what the player is told
    pub seil: Option<(usize, usize)>,
    pub bruecken: Vec<Bruecke>,
    /// (tieflader.rs) the rope of a tractor's winches; the trains that stand coupled from the beginning: tractor, low-loader
    pub winde: Option<crate::tieflader::Winde>,
    pub paare: Vec<(usize, usize)>,
    /// floating bridges: who hangs on whom, what the computer's crews build (schwimmbruecke.rs)
    pub schwimm: crate::schwimmbruecke::Verband,
    /// pallets, boxes, drums (ladung.rs)
    pub ladung: crate::ladung::Ladung,
    /// containers and flat racks (container.rs)
    pub aufsaetze: crate::container::Aufsaetze,
    /// clearing lines on their way, the practice mines (raeumschnur.rs, minen.rs)
    pub raeumen: crate::raeumschnur::Raeumen,
    pub ansage: Option<&'static str>,
    /// what the player's vehicle is getting beside another: 1 ammunition, 2 repairs, 3 both
    hilfe: u8,
    /// the clouds of the smoke launchers and grenades (nebel.rs), what of them hides something in this tick, what stirs them
    pub nebel: Vec<Nebelwolke>,
    pub nebelbild: Arc<Nebelbild>,
    pub wirbel: Wirbelfeld,
    /// hand grenades in the air and on the ground (wurf.rs), how many were thrown in all
    pub wuerfe: [Option<crate::wurf::Geworfen>; crate::wurf::PLAETZE],
    pub geworfen: u32,
    /// the jets' flares; the air they may use (the training area's: None elsewhere)
    pub fackeln: Vec<Fackel>,
    fackel: u32,
    pub luftraum: Option<crate::flugplatz::Luftraum>,
    /// (Munster) the ground with its water: what falls in splashes there, bursts at the surface, goes out
    pub wasser: Option<Arc<crate::munster::Gelaende>>,
    /// (military wave 2) an aircraft that flies a line over the range for the player's launchers (werfer.rs; the scripts' `cmd 26`)
    pub zielflug: Option<crate::werfer::Zielflug>,
    /// loads on their way down out of a transport plane
    pub schirme: crate::fallschirm::Fallschirme,
    /// what a Pegasus in the air found for the player's side (aufklaerung.rs)
    pub aufklaerung: crate::aufklaerung::Aufklaerung,
    /// (the region) orders to fire at an area: which guns, where they drive, what they do (feuerauftrag.rs)
    pub feuer: crate::feuerauftrag::Artillerie,
    /// (drohnenflug.rs) the small drones in the air in this tick, which of them were hit in it
    pub drohnen: Vec<Luftziel>,
    pub(crate) drohne_getroffen: Vec<u32>,
    /// the last bullet of each vehicle that was looked at for them
    kugel_nr: Vec<u32>,
    /// the crews are awake
    pub an: bool,
    /// the side that is left over
    pub sieger: Option<u8>,
    /// which tank stands where before the fight, where in it
    pub aufstellung: Vec<(Art, Standplatz, Standplatz)>,
    pub ki: Vec<Ki>,
    pub strassen: Arc<Strassen>,
    /// (schwimmen.rs) the ways of those that swim: the same, and on over the river
    pub wasserwege: Option<Arc<Strassen>>,
    geschoss: u32,
    vorfall: u32,
    geburten: u32,
    /// ticks since the tanks are there
    pub uhr: u64,
    /// how fast a flying turret fell in the tick before
    faellt: Vec<f64>,
    /// (the region) its damage while the shells fly through its buildings (Spiel lends it); what is left of them, for rays
    pub(crate) truemmer: Option<crate::zerstoerung::Zerstoerung>,
    pub(crate) reste: Option<Arc<crate::zerstoerung::Reste>>,
}

/// a small drone in the air, as a crew sees it and a shell meets it (drohnenflug.rs)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Luftziel {
    pub nr: u32,
    pub ort: Vec3,
    pub v: Vec3,
    /// how large it is, whose, from how near a crew notices it (m)
    pub halb: f64,
    pub seite: u8,
    pub laut: f64,
}

impl Luftziel {
    /// a way from `o` along `d` for `l` metres comes nearer to it than `rand`: where (m)
    pub fn auf_dem_weg(&self, o: Vec3, d: Vec3, l: f64, rand: f64) -> Option<f64> {
        let t = (self.ort - o).dot(d).clamp(0.0, l);
        ((o + d * t - self.ort).length() < self.halb + rand).then_some(t)
    }
}

/// flames for so long before the turret flies; a burning tank burns out after
const STICHFLAMME: f64 = 0.6;
const BRENNT_AUS: f64 = 2.6;
/// a fire is put out after, finds the ammunition after (s), takes of the whole tank a second
const LOESCHEN: f64 = 3.2;
const DURCHGEBRANNT: f64 = 13.0;
const FEUER: f64 = 0.035;
/// ammunition goes up below this health
const ZUENDET: f64 = 0.40;

/// how long the crew mends something (s)
pub fn flickzeit(f: Flick, b: &Bauart) -> f64 {
    match f {
        Flick::Kette(_) => 9.0,
        Flick::Modul(k) => match b.module[k].teil {
            Teil::Motor => 16.0,
            Teil::Getriebe => 13.0,
            Teil::Turmkranz => 9.0,
            Teil::Geschuetz => 13.0,
            Teil::Optik => 6.0,
            // (what a helicopter lost in the air no crew mends on the ground)
            Teil::Tank | Teil::Munition(_) | Teil::Rotor | Teil::Heckrotor | Teil::Cockpit | Teil::Fluegel | Teil::Ruder => 1.0,
        },
    }
}

impl Gefecht {
    pub fn neu(bau: Vec<Arc<Bauart>>, strassen: Arc<Strassen>) -> Gefecht {
        Gefecht {
            bau,
            panzer: Vec::new(),
            mein: 0,
            seite: 0,
            geschosse: Vec::new(),
            vorfaelle: Vec::new(),
            meldung: None,
            seil: None,
            bruecken: Vec::new(),
            winde: None,
            paare: Vec::new(),
            schwimm: Default::default(),
            ladung: crate::ladung::Ladung::default(),
            aufsaetze: Default::default(),
            raeumen: Default::default(),
            ansage: None,
            hilfe: 0,
            nebel: Vec::new(),
            nebelbild: Arc::default(),
            wirbel: Wirbelfeld::default(),
            wuerfe: Default::default(),
            geworfen: 0,
            fackeln: Vec::new(),
            fackel: 0,
            luftraum: None,
            wasser: None,
            zielflug: None,
            schirme: Default::default(),
            aufklaerung: Default::default(),
            feuer: Default::default(),
            drohnen: Vec::new(),
            drohne_getroffen: Vec::new(),
            kugel_nr: Vec::new(),
            an: false,
            sieger: None,
            aufstellung: Vec::new(),
            ki: Vec::new(),
            strassen,
            wasserwege: None,
            geschoss: 0,
            vorfall: 0,
            geburten: 0,
            uhr: 0,
            faellt: Vec::new(),
            truemmer: None,
            reste: None,
        }
    }

    /// another tank: where it stands before the fight, where in it
    pub fn dazu(&mut self, sim: &mut Simulation, dinge: &mut World, art: Art, steht: Standplatz, kaempft: Standplatz) {
        let nr = self.panzer.len();
        self.aufstellung.push((art, steht, kaempft));
        self.panzer.push(Panzer::neu(sim, dinge, &self.bau[art.nr()], nr, steht.0, steht.1));
        if let Some(p) = self.panzer.last_mut() {
            p.land = self.luftraum.and_then(|r| r.land);
        }
        self.ki.push(Ki::neu(nr));
        self.faellt.push(0.0);
        self.aufladen(sim);
        if let Some(h) = self.mit_glied(art) {
            // (its rear car right after it: glied.rs)
            let [steht, kaempft] = [steht, kaempft].map(|(o, g)| (crate::glied::dahinter(&self.bau[art.nr()], &self.bau[h.nr()], o, g), g));
            self.dazu(sim, dinge, h, steht, kaempft);
        }
    }

    /// the last one put up fights for this side
    pub fn partei(&mut self, seite: u8) {
        if let Some(p) = self.panzer.last_mut() {
            p.seite = seite;
        }
        let i = self.vorderer(self.panzer.len().saturating_sub(1));
        if let Some(p) = self.panzer.get_mut(i) {
            p.seite = seite;
        }
    }

    /// (gefahren.rs) one more line for a civil car at the end of the list; the last line off again; a number for the picture
    pub(crate) fn zivil_zeile(&mut self, art: Art, steht: Standplatz, ki: Ki) {
        self.aufstellung.push((art, steht, steht));
        self.ki.push(ki);
        self.faellt.push(0.0);
    }

    pub(crate) fn zeile_weg(&mut self) {
        let n = self.panzer.len();
        self.aufstellung.truncate(n);
        self.ki.truncate(n);
        self.faellt.truncate(n);
        self.kugel_nr.truncate(n);
    }

    pub(crate) fn neue_geburt(&mut self) -> u32 {
        self.geburten += 1;
        self.geburten
    }

    fn stellen(&mut self, sim: &mut Simulation, dinge: &mut World, kampf: bool, ausser: Option<usize>) {
        // (what hangs on the player's hook stays there)
        let mit = ausser.and_then(|i| self.gespann(i));
        self.kraene_leeren(sim, ausser);
        self.hubarme_leeren(sim, ausser);
        // (... and what lies on his lift arm: abschleppen.rs)
        let auf_dem_arm = ausser.and_then(|i| self.panzer.get(i)).and_then(|p| p.hubarm.as_ref()).and_then(|h| h.an.filter(|_| h.beladen()));
        // (the loads: those on or in what is put somewhere else, or all of them, are back at their places too)
        let bleibt = |i: usize| Some(i) == ausser || Some(i) == mit || Some(i) == auf_dem_arm || self.panzer.get(i).and_then(|p| p.fracht).is_some_and(|(k, _)| Some(k) == ausser);
        let mut bleibt: Vec<bool> = (0..self.panzer.len()).map(bleibt).collect();
        // (what is tied down on a low-loader, that and its tractor stay together: tieflader.rs)
        for _ in 0..3 {
            for i in 0..self.panzer.len() {
                if let Some((k, _)) = self.panzer[i].fracht.filter(|f| self.panzer[f.0].tief.is_some()) {
                    let zug = self.gespann(k).unwrap_or(k);
                    if bleibt[i] || bleibt[k] || bleibt[zug] {
                        (bleibt[i], bleibt[k], bleibt[zug]) = (true, true, true);
                    }
                }
            }
        }
        let bleibt_dran = self.aufsaetze_hinstellen(sim, &bleibt, kampf);
        self.ladung.hinstellen(sim, |s| match s.halt {
            crate::ladung::Halt::Frei | crate::ladung::Halt::Hand | crate::ladung::Halt::Aufgebaut => kampf,
            crate::ladung::Halt::Gabel { wer: k, .. } | crate::ladung::Halt::Kran { wer: k } | crate::ladung::Halt::Flugzeug { k, .. } | crate::ladung::Halt::Anhaenger { k, .. } => bleibt[k],
            crate::ladung::Halt::Aufsatz { n, .. } => bleibt_dran[n],
            // (one in the air has nothing that carries it down any more)
            crate::ladung::Halt::Weg | crate::ladung::Halt::Schirm | crate::ladung::Halt::Auf { .. } => false,
        });
        for i in 0..self.panzer.len() {
            // (a Pegasus that circles on its autopilot goes on)
            if kampf && self.panzer[i].kreist() || bleibt[i] {
                continue;
            }
            self.panzer[i].weg(sim, dinge);
            let (art, a, b) = self.aufstellung[i];
            let (mut ort, gier) = if kampf { b } else { a };
            // (onto the street, wherever its height is)
            // (a boat lies on the water)
            let boot = self.bau[art.nr()].ponton.as_ref().is_some_and(|a| a.boot);
            // (close to its place first: what stands under a roof stays under it; from above only where there is no ground near)
            let grund = |hoch: f64, tief: f64| sim.world().ray_cast(ort + Vec3::new(0.0, hoch, 0.0), Vec3::new(0.0, -1.0, 0.0), tief, &Filter::mask(EBENE_WELT)).map(|(_, h)| h.point.y);
            if let Some(y) = grund(1.2, 2.4).or_else(|| grund(14.0, 40.0)).filter(|_| !boot) {
                ort.y = y + 0.02;
            }
            // (a helicopter begins the fight in the air: on the ground it would be a target)
            // (a jet waits for its pilot, so does what came with the model list)
            let luft = kampf && !art.wartet() && self.bau[art.nr()].luft.is_some();
            if luft {
                ort.y += 38.0;
            }
            let (seite, bereit) = (self.panzer[i].seite, self.panzer[i].zug.as_ref().is_some_and(|z| z.von_anfang));
            let (offen, panne, ruht) = (self.panzer[i].offen_da, self.panzer[i].panne_da, self.panzer[i].ruht);
            self.panzer[i] = Panzer::neu(sim, dinge, &self.bau[art.nr()], i, ort, gier);
            self.panzer[i].seite = seite;
            (self.panzer[i].land, self.panzer[i].ruht) = (self.luftraum.and_then(|r| r.land), ruht);
            self.panzer[i].hinstellen(bereit);
            (self.panzer[i].offen, self.panzer[i].offen_da) = (offen, offen);
            if panne {
                self.panzer[i].liegenbleiben();
            }
            if let Some(f) = self.panzer[i].flug.as_mut().filter(|_| luft) {
                f.in_der_luft();
            }
            self.geburten += 1;
            self.panzer[i].geburt = self.geburten;
            self.ki[i] = Ki::neu(i);
            self.faellt[i] = 0.0;
        }
        self.aufsaetze_aufsitzen(sim);
        self.geschosse.clear();
        self.nebel.clear();
        self.wirbel.leeren();
        self.wuerfe = Default::default();
        self.fackeln.clear();
        self.zielflug = None;
        self.schirme = Default::default();
        self.aufklaerung = Default::default();
        self.seil = None;
        self.winde = None;
        self.paare_anhaengen(sim);
        self.raeumen.legen();
        for b in self.bruecken.drain(..) {
            sim.remove(b.koerper);
        }
        for p in self.panzer.iter_mut().filter(|p| p.bruecke_weg || p.legen != Legen::Nichts) {
            (p.bruecke_weg, p.legen) = (false, Legen::Nichts);
            for (w, g) in p.gelenke.iter_mut().zip(&p.bau.gelenke).filter(|(_, g)| g.nutzen == Nutzen::Legen) {
                *w = g.ruhe;
            }
        }
        self.schwimm_neu(sim);
        self.feuer.von_vorn();
        self.meldung = None;
        self.sieger = None;
    }

    /// the fight: every tank but the player's to its place in the town, the crews wake
    pub fn beginnen(&mut self, sim: &mut Simulation, dinge: &mut World, drin: bool) {
        self.stellen(sim, dinge, true, drin.then_some(self.mein).filter(|&m| !self.panzer[m].zerstoert()));
        self.an = true;
    }

    /// all of them whole and empty on the market again
    pub fn zuruecksetzen(&mut self, sim: &mut Simulation, dinge: &mut World) {
        self.stellen(sim, dinge, false, None);
        self.an = false;
    }

    pub fn mein(&self) -> Option<&Panzer> {
        self.panzer.get(self.mein)
    }

    /// the tanks as the others see them
    pub fn ziele(&self, sim: &Simulation) -> Vec<Ziel> {
        let mut v: Vec<Ziel> = self.panzer.iter().map(|p| p.als_ziel(sim)).collect();
        // (a container on a lorry has no body a shot would meet)
        for a in &self.aufsaetze.alle {
            if let crate::container::Halt::Fahrzeug { k } | crate::container::Halt::Haken { k } | crate::container::Halt::Rahmen { k, .. } = a.halt {
                v[k].last = Some(a.kasten());
            }
        }
        if let Some(z) = v.first_mut() {
            z.reste = self.reste.clone();
        }
        v
    }

    /// the number of the last thing that happened
    pub(crate) fn vorfall_nr(&self) -> u32 {
        self.vorfall
    }

    pub(crate) fn melden(&mut self, was: Was, ort: Vec3, normal: Vec3, richtung: Vec3, panzer: Option<usize>) {
        self.vorfall += 1;
        if self.vorfaelle.len() >= VORFAELLE {
            self.vorfaelle.remove(0);
        }
        self.vorfaelle.push(Vorfall { nr: self.vorfall, was, ort, normal, richtung, panzer: panzer.map(|p| p as u8), mass: 1.0, ladung: 0.0, gruppe: None, zu_fuss: false });
    }

    /// the smoke of this tick: what burns on, what goes out, what the rotors and the vehicles in it stir, where it is now
    fn nebeln(&mut self, sim: &Simulation, ziele: &[Ziel]) {
        for w in self.nebel.iter_mut() {
            w.seit += DT;
            if w.hang.is_none() {
                // (it goes along the ground: how that slopes over the first metres downwind)
                let hoch = |x: f64, z: f64| sim.world().ray_cast(w.ort + Vec3::new(x, 25.0, z), -Vec3::Y, 60.0, &Filter::mask(EBENE_WELT)).map_or(w.ort.y, |(_, h)| h.point.y);
                let steil = |a: f64, b: f64, weit: f64| ((a - b) / weit).clamp(-0.3, 0.3);
                w.hang = Some([steil(hoch(14.0, 0.0), hoch(-6.0, 0.0), 20.0), steil(hoch(0.0, 12.0), hoch(0.0, -8.0), 20.0)]);
            }
        }
        self.nebel.retain(|w| w.seit < crate::nebel::DAUER);
        let mut ruehrt = Vec::new();
        for (i, (p, z)) in self.panzer.iter().zip(ziele).enumerate() {
            let ort = z.lage.pos;
            if let Some(f) = p.flug.as_ref().filter(|f| f.jet.is_none() && !p.zerstoert()) {
                // (the air under a rotor, near the ground: the faster it flies, the more of it stays behind over the ground)
                let v = z.tempo.length();
                let stark = (1.0 - f.ueber / 22.0).clamp(0.0, 1.0) * ((f.dreht - 0.55) / 0.4).clamp(0.0, 1.0) * if f.luft { 1.0 } else { 0.5 } * (1.4 - v / 14.0).clamp(0.0, 1.0);
                if let (true, Some(l)) = (stark > 0.05, p.bau.luft.as_ref()) {
                    ruehrt.push(Ruehrt::rotor(i, Vec3::new(ort.x, ort.y - f.ueber, ort.z), f.ueber, l.rotor_r, l.sinn, stark));
                }
            } else if p.flug.is_none() && !z.wrack && z.tempo.length() > 1.5 && self.nebelbild.nahe(ort, 4.0) {
                ruehrt.push(Ruehrt::fahrzeug(i, ort, 2.0 * p.bau.halb.x, z.tempo));
            }
        }
        self.wirbel.tick(&ruehrt);
        let saeulen: Vec<Saeule> = self.panzer.iter().zip(ziele).filter(|(p, z)| !self.wasser.as_ref().is_some_and(|w| crate::waten::geloescht(&**w, &p.bau, &z.lage))).filter_map(|(p, z)| crate::nebel::saeule(&p.bau, &z.lage, p.schaden.ende.as_ref())).collect();
        if !(self.nebel.is_empty() && saeulen.is_empty() && self.nebelbild.ballen.is_empty()) {
            self.nebelbild = Arc::new(Nebelbild::neu(&self.nebel, &saeulen, self.uhr as f64 * DT, &self.wirbel.liste));
        }
    }

    /// before the physics' step.  `spieler`: his hands, where he sits in a tank
    pub fn vor_schritt(&mut self, sim: &mut Simulation, spieler: Option<&Befehl>, hindernisse: &[Hindernis], laute: &mut Vec<Laut>) {
        let _ganz = messe(Uhr::Vorher);
        let zeit = messe(Uhr::Geraete);
        self.uhr += 1;
        self.gespanne(sim);
        self.tieflader_vor(sim, spieler);
        self.hubarme_vor();
        self.fracht_sichern(sim, spieler.is_some());
        self.abwerfen(sim, spieler, laute);
        if let Some(b) = spieler {
            self.noch_nicht(b);
            self.schwimm_tasten(sim, b);
        }
        drop(zeit);
        let zeit = messe(Uhr::Ziele);
        let ziele = self.ziele(sim);
        self.nebeln(sim, &ziele);
        drop(zeit);
        let wolken = self.nebelbild.clone();
        let hinweise = self.hinweise();
        if !self.drohnen.is_empty() {
            self.kugel_nr.resize(self.panzer.len(), 0);
        }
        self.feuer_tick(sim, spieler.is_some().then_some(self.mein));
        self.flieger_starten(sim, spieler.is_some().then_some(self.mein));
        let mut ins_wasser: Vec<Vec3> = Vec::new();
        for i in 0..self.panzer.len() {
            let ich = spieler.filter(|_| i == self.mein);
            self.panzer[i].besetzt = ich.is_some();
            // (tied down on a low-loader: whoever sits in it stays there, a fire burns on)
            if self.panzer[i].fracht.is_some_and(|f| self.panzer[f.0].tief.is_some()) {
                self.panzer[i].mitfahren(ich);
                laute.append(&mut self.panzer[i].laute);
                self.zustand(sim, i, ich.is_some(), laute);
                continue;
            }
            if self.panzer[i].fracht.is_some() || self.schirme.haelt(self.panzer[i].koerper) { continue; }
            let zeit = messe(Uhr::Besatzung);
            // (brueckenbau.rs) a bridge vehicle's crew on its way; the player in it watches
            let bau = self.falt_auftrag(sim, i).or_else(|| self.bau_auftrag(sim, i));
            // (feuerauftrag.rs) one that has an order to fire
            let bau = if ich.is_some() { bau } else { bau.or_else(|| self.feuer_auftrag(sim, i)) };
            let gefahren = ich.zip(bau).map(|(b, a)| Befehl { vor: a.vor, seite: a.seite, bremse: a.bremse, ..*b });
            let ich = gefahren.as_ref().or(ich);
            let will = ich.map(|b| (b.vor, b.seite, b.quer)).or(bau.map(|a| (a.vor, a.seite, false))).unwrap_or_default();
            self.schwimm_will(i, will.0, will.1, will.2);
            let auftrag = match ich {
                Some(_) => None,
                None if bau.is_some() => bau,
                // ((military wave 2) the target that flies over the range, whether the crews are awake or not)
                None if self.zielflug.as_ref().is_some_and(|z| z.panzer == i) && !self.panzer[i].zerstoert() => {
                    let geschosse = &self.geschosse;
                    self.zielflug.as_mut().map(|z| z.auftrag(&mut self.panzer[i], sim, geschosse))
                }
                // (no crew of its own flies a jet or takes what only waits on the park)
                None if self.an && !self.panzer[i].zerstoert() && !self.panzer[i].wasser.verloren() && !self.panzer[i].bau.art.wartet() && !self.panzer[i].ruht => {
                    let bild = Lagebild { sim, ziele: &ziele, panzer: &self.panzer, hindernisse, strassen: self.wasserwege.as_ref().filter(|_| self.panzer[i].bau.schwimmer()).unwrap_or(&self.strassen), wolken: &wolken, uhr: self.uhr, drohnen: &self.drohnen, hinweise: if self.panzer[i].seite == self.seite { &hinweise } else { &[] } };
                    Some(self.ki[i].tick(&bild))
                }
                None if !self.an && !self.panzer[i].am_hubarm => self.uebungsfahrt(sim, i),
                None => None,
            };
            // (waten.rs) no crew drives into water too deep for it
            // (those that build a bridge know how far in they may go; one that swims makes itself ready first)
            let auftrag = if bau.is_some() { auftrag } else { auftrag.map(|a| crate::schwimmen::besatzung(crate::waten::meiden(a, &self.panzer[i]), &mut self.panzer[i])) };
            let hand = match (ich, &auftrag) {
                (Some(b), _) => Hand::Spieler(b),
                (None, Some(a)) => Hand::Besatzung(a),
                _ => Hand::Niemand,
            };
            drop(zeit);
            let luftraum = self.luftraum;
            let p = &mut self.panzer[i];
            if let Some(j) = p.flug.as_mut().and_then(|f| f.jet.as_mut()) {
                j.raum = luftraum;
            }
            p.wolken = wolken.clone();
            p.vor_schritt(sim, &ziele, hand);
            // (the machine guns' bullets of this tick on the drones)
            if !self.drohnen.is_empty() {
                let neu = p.kugeln.iter().flatten().filter(|k| k.nr > self.kugel_nr[i]);
                for k in neu.clone() {
                    let trifft = self.drohnen.iter().find(|z| z.auf_dem_weg(k.von, k.richtung, k.weit, 0.05).is_some());
                    self.drohne_getroffen.extend(trifft.map(|z| z.nr));
                }
                self.kugel_nr[i] = neu.map(|k| k.nr).max().unwrap_or(self.kugel_nr[i]);
            }
            if p.wirft && p.jet().is_some() {
                // (a group of them out of both dispensers, down and to the sides)
                let l = p.lage(sim);
                let v = sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
                let gruppe = self.fackel;
                for (k, &(o, gier, hoch)) in p.bau.nebel.iter().enumerate() {
                    self.fackel += 1;
                    let d = l.rot.rotate(crate::panzer::dreh([gier, hoch]).rotate(crate::panzer::VORN));
                    self.fackeln.push(Fackel { nr: self.fackel, gruppe, ort: l.transform_point(o), v: v + d * (26.0 + 5.0 * (k % 3) as f64), seit: 0.0 });
                }
            } else if p.wirft {
                // (they burst some thirty metres off, in a half circle where the launchers point)
                let l = p.lage(sim);
                let t = if p.bau.nebel_fest { l } else { turm_iso(&p.bau, &l, p.turm) };
                for (k, (o, gier)) in crate::nebel::salve(&p.bau.nebel).into_iter().enumerate() {
                    let d = t.rot.rotate(crate::panzer::dreh([gier, 0.0]).rotate(crate::panzer::VORN));
                    let mut q = t.transform_point(o) + Vec3::new(d.x, 0.0, d.z) * (26.0 + 5.0 * (k % 3) as f64);
                    if let Some((_, h)) = sim.world().ray_cast(q + Vec3::new(0.0, 25.0, 0.0), -Vec3::Y, 90.0, &Filter::mask(EBENE_WELT)) {
                        q.y = h.point.y;
                    }
                    // (one that falls into the water goes out)
                    let tief = self.wasser.as_ref().map_or(0.0, |w| w.wasser(q.x, q.z));
                    if tief > 0.25 {
                        ins_wasser.push(q + Vec3::new(0.0, tief, 0.0));
                        continue;
                    }
                    self.nebel.push(Nebelwolke::neu(q));
                }
            }
            laute.append(&mut p.laute);
            if let Some((von, d, ziel)) = p.abschuss.take() {
                self.geschoss += 1;
                let w = *p.waffe();
                // (a howitzer's charge for its arc, which is longer than a shell is followed otherwise)
                let (v0, weit) = if p.abschuss_v > 0.0 { (p.abschuss_v, -6000.0) } else { (w.v0, 0.0) };
                // (what leaves a jet has its speed too)
                let mit = if p.jet().is_some() { sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0) } else { Vec3::ZERO };
                self.geschosse.push(Geschoss { nr: self.geschoss, waffe: w, von: i, ort: von, v: d * v0 + mit, weit, durchschlag: w.durchschlag, prall: 0, ziel, koeder: None, leucht: true });
            }
            if ich.is_some() && self.panzer[i].sagt.is_some() {
                self.ansage = self.panzer[i].sagt.take();
            }
            let bemannt = ich.is_some() || auftrag.is_some() || self.panzer[i].kreist();
            self.panzer[i].besetzt = bemannt;
            self.zustand(sim, i, bemannt, laute);
        }
        let zeit = messe(Uhr::Geraete);
        self.kraene(sim, spieler);
        for q in ins_wasser {
            self.melden(Was::Wasser, q, Vec3::Y, -Vec3::Y, None);
            self.gross(0.3);
        }
        self.kuppeln(sim);
        self.laden(sim, spieler.is_some());
        self.haken_tick(sim, spieler);
        self.heber_tick(sim, spieler);
        self.aufsaetze.tueren_tick(sim, DT);
        self.legen(sim);
        self.schwimmen(sim, laute);
        self.schnur_tick(sim, laute);
        self.minen_tick(sim, laute);
        if self.uhr.is_multiple_of(60) {
            self.versorgen(sim);
        }
        self.ziehen(sim);
        self.winden_ziehen(sim);
        self.hubarme(sim);
        for f in self.fackeln.iter_mut() {
            f.ort = f.ort + f.v * DT;
            f.v = f.v * (1.0 - 0.9 * DT) - Vec3::new(0.0, 6.0 * DT, 0.0);
            f.seit += DT;
        }
        self.fackeln.retain(|f| f.seit < FACKEL_DAUER);
        drop(zeit);
        let zeit = messe(Uhr::Geschosse);
        self.fliegen(sim, laute);
        self.wuerfe_tick(sim, laute);
        drop(zeit);
        self.tieflader_lasten(sim);
        // ---- who is left
        if self.an && self.sieger.is_none() {
            // (an empty jet at its place does not fight, nor does what waits on the park)
            let lebt = |s: u8| self.panzer.iter().enumerate().any(|(i, p)| p.seite == s && !p.zerstoert() && !p.wasser.verloren() && (!p.bau.art.wartet() && !p.ruht || spieler.is_some() && i == self.mein));
            match (lebt(0), lebt(1)) {
                (true, false) => self.sieger = Some(0),
                (false, true) => self.sieger = Some(1),
                _ => {}
            }
        }
    }

    /// the key at a recovery vehicle: the rope to the next one or off again; at a bridge layer: the bridge down or up
    fn kuppeln(&mut self, sim: &mut Simulation) {
        let Some(i) = self.panzer.iter().position(|p| p.kuppelt && !p.zerstoert() && p.laderaum().is_none()) else { return };
        // (a tractor whose rope is on something: its winches, tieflader.rs)
        if self.winde.is_some_and(|w| w.zug == i || w.auf == i) {
            self.winde_taste(sim);
            return;
        }
        if self.haken_taste(sim, i) || self.heber_taste(sim, i) {
            return;
        }
        if self.panzer[i].hubarm.is_some() {
            self.hubarm_kuppeln(sim, i);
            return;
        }
        if self.panzer[i].bau.haken.is_some() && self.panzer[i].bau.glied.is_none() || self.panzer[i].zug.is_some() {
            if !self.kuppeln_anhaenger(sim, Some(i), None) {
                self.ansage = Some("Hier ist nichts zum Anhängen.");
            }
            return;
        }
        let p = &self.panzer[i];
        if p.ponton.is_some() {
            // (its own keys: schwimmbruecke.rs)
            return;
        }
        let l = p.lage(sim);
        if let Some(o) = p.bau.seil {
            if self.seil.take().is_some() {
                self.ansage = Some("Abgehängt.");
                return;
            }
            let a = l.transform_point(o);
            let nah = (0..self.panzer.len()).filter(|&k| k != i && !self.panzer[k].flug.as_ref().is_some_and(|f| f.luft)).map(|k| (k, (self.haken(sim, k, a) - a).length())).min_by(|x, y| x.1.total_cmp(&y.1));
            match nah.filter(|n| n.1 < 14.0) {
                Some((k, _)) => {
                    self.seil = Some((i, k));
                    self.ansage = Some("Angehängt. Langsam anfahren.");
                }
                None => self.ansage = Some("Zum Anhängen näher heranfahren."),
            }
        } else if p.bau.bruecke.is_some() {
            let (neu, ansage) = match (p.legen, self.bruecken.iter().position(|b| b.von == i)) {
                (Legen::Ab | Legen::Holen, _) => (Legen::Auf, "Abgebrochen."),
                (Legen::Auf, _) => (Legen::Ab, "Die Brücke fährt aus …"),
                (Legen::Nichts, None) => {
                    if p.fahrt.abs() > 0.5 {
                        (Legen::Nichts, "Zum Ablegen erst anhalten.")
                    } else {
                        (Legen::Ab, "Die Brücke fährt aus …")
                    }
                }
                (Legen::Nichts, Some(k)) => {
                    // (taken up at either end, where the arm reaches it)
                    let (hier, dort) = (self.bruecke_aussen(i, &l), self.bruecken[k].lage);
                    // (the middle of the bridge on the middle: it looks the same from both ends)
                    let m = p.bau.bruecke.as_ref().map_or(0.0, |b| 0.5 * (b.1[0][0] + b.1[b.1.len() - 1][0]));
                    let d = dort.transform_point(Vec3::new(0.0, 0.0, m)) - hier.transform_point(Vec3::new(0.0, 0.0, m));
                    let gerade = hier.rot.rotate(Vec3::new(0.0, 0.0, 1.0)).dot(dort.rot.rotate(Vec3::new(0.0, 0.0, 1.0))).abs();
                    if sqrt(d.x * d.x + d.z * d.z) < 4.0 && d.y.abs() < 4.0 && gerade > 0.97 { (Legen::Holen, "Der Arm fährt zur Brücke …") } else { (Legen::Nichts, "Zum Aufnehmen gerade und dicht vor ein Ende der Brücke fahren.") }
                }
            };
            self.panzer[i].legen = neu;
            self.ansage = Some(ansage);
        } else {
            self.ansage = None;
        }
    }

    /// once a second: who stands beside a lorry or a recovery vehicle of his side
    fn versorgen(&mut self, sim: &Simulation) {
        let (mut mein, mut bison) = (0, false);
        for i in 0..self.panzer.len() {
            let p = &self.panzer[i];
            let hubarm = p.hubarm.is_some();
            let (munition, werkstatt) = (p.bau.art.bringt_munition(), p.bau.art.repariert());
            if !(munition || werkstatt) || p.zerstoert() || p.fahrt.abs() > 0.6 {
                continue;
            }
            let (hier, seite, lang) = (p.lage(sim).pos, p.seite, p.bau.halb.z);
            for k in (0..self.panzer.len()).filter(|&k| k != i) {
                let q = &self.panzer[k];
                let d = q.lage(sim).pos - hier;
                if q.zivil.is_some() || q.seite != seite || q.zerstoert() || q.fahrt.abs() > 0.6 || q.flug.as_ref().is_some_and(|f| f.luft) || d.length() > lang + q.bau.halb.z + 6.0 {
                    continue;
                }
                let q = &mut self.panzer[k];
                // (one that has broken down for good is a matter for the workshop: abschleppen.rs)
                if werkstatt && q.panne {
                    mein |= u8::from(k == self.mein) << 3;
                    continue;
                }
                let neu = u8::from(munition && q.munition_nehmen()) | u8::from(werkstatt && q.reparieren()) << 1;
                if k == self.mein {
                    mein |= neu;
                    bison |= hubarm && neu != 0;
                }
            }
        }
        // (the barracks' workshop mends who stands on one of its lanes, of whichever side: kaserne.rs)
        for (k, q) in self.panzer.iter_mut().enumerate() {
            let hier = q.lage(sim).pos;
            let steht = !q.zerstoert() && q.fahrt.abs() < 0.6 && !q.flug.as_ref().is_some_and(|f| f.luft);
            if steht && crate::kaserne::werkstatt(hier.x, hier.z).is_some() {
                let noch = q.reparieren();
                q.panne &= noch;
                mein |= u8::from(noch && k == self.mein) << 2;
            }
        }
        match (self.hilfe, mein) {
            (a, b) if a == b => {}
            (_, b) if b & 4 != 0 => self.ansage = Some("Die Werkstatt repariert …"),
            (_, b) if b & 8 != 0 => self.ansage = Some("Der Motor ist hin: Das geht nur in der Werkstatt."),
            (8, 0) => {}
            (_, 0) => self.ansage = Some("Fertig: weiter geht es."),
            (_, 1) => self.ansage = Some("Munition wird aufgefüllt …"),
            _ if bison => self.ansage = Some("Die Besatzung des Bergewagens repariert …"),
            _ => self.ansage = Some("Die Besatzung des Bergepanzers repariert …"),
        }
        self.hilfe = mein;
    }

    /// the frame of a bridge layer's bridge when it is all the way out
    fn bruecke_aussen(&self, i: usize, l: &Iso) -> Iso {
        let p = &self.panzer[i];
        let Some((_, _, an)) = &p.bau.bruecke else { return *l };
        let aus: Vec<f64> = p.bau.gelenke.iter().zip(&p.gelenke).map(|(g, w)| if g.nutzen == Nutzen::Legen { g.bis } else { *w }).collect();
        gelenk_iso(&p.bau, l, p.turm, p.rohr, &aus, *an)
    }

    /// the bridges on their way down and up
    fn legen(&mut self, sim: &mut Simulation) {
        for i in 0..self.panzer.len() {
            let p = &self.panzer[i];
            let Some((halb, profil, an)) = p.bau.bruecke.as_ref().filter(|_| p.legen != Legen::Nichts && !p.zerstoert()) else { continue };
            let l = p.lage(sim);
            let hier = gelenk_iso(&p.bau, &l, p.turm, p.rohr, &p.gelenke, *an);
            match p.legen {
                Legen::Ab => {
                    // (the last joint lets it down until it touches, or to its stop)
                    let reihe = p.bau.legen_reihe();
                    if reihe.iter().take(reihe.len().saturating_sub(1)).any(|&k| p.gelenke[k] != p.bau.gelenke[k].bis) {
                        continue;
                    }
                    let boden = |q: Vec3| sim.world().ray_cast(q + Vec3::new(0.0, 1.5, 0.0), -Vec3::Y, 14.0, &Filter::mask(EBENE_WELT)).map(|(_, h)| q + Vec3::new(0.0, 1.5 - h.t, 0.0));
                    let (a, b) = (profil[0], profil[profil.len() - 1]);
                    let (qa, qb) = (hier.transform_point(Vec3::new(0.0, a[1], a[0])), hier.transform_point(Vec3::new(0.0, b[1], b[0])));
                    let (Some(ga), Some(gb)) = (boden(qa), boden(qb)) else {
                        self.panzer[i].legen = Legen::Auf;
                        self.ansage = Some("Dort trägt nichts die Brücke.");
                        continue;
                    };
                    let (ta, tb) = (qa.y - ga.y, qb.y - gb.y);
                    if ta.min(tb) > 0.04 && !p.bruecke_aussen() {
                        continue;
                    }
                    if ta.max(tb) > 1.8 {
                        self.panzer[i].legen = Legen::Auf;
                        self.ansage = Some("Die Brücke liegt nicht auf: beide Enden brauchen festen Boden.");
                        continue;
                    }
                    // (both ends on the ground)
                    let dreh = Quat::from_rotation_arc((qa - qb).normalize_or_zero(), (ga - gb).normalize_or_zero());
                    let rot = dreh.mul(hier.rot);
                    let lage = Iso::new(ga - rot.rotate(Vec3::new(0.0, a[1], a[0])), rot);
                    let teile = (0..p.bau.gelenke.len()).filter(|&k| p.bau.teil_der_bruecke(k)).map(|k| (k, lage.mul(&hier.inv_mul(&gelenk_iso(&p.bau, &l, p.turm, p.rohr, &p.gelenke, k))))).collect();
                    let Some(m) = fahrbahn(*halb, profil) else { continue };
                    let art = p.bau.art.nr();
                    if let Ok(koerper) = sim.add(RigidBody::fixed(Shape::mesh(m), lage).with_layers(EBENE_WELT, u32::MAX)) {
                        self.bruecken.push(Bruecke { von: i, art, lage, teile, koerper });
                        (self.panzer[i].bruecke_weg, self.panzer[i].legen) = (true, Legen::Nichts);
                        self.ansage = Some("Die Brücke liegt.");
                    }
                }
                Legen::Holen if p.bruecke_aussen() => {
                    if let Some(k) = self.bruecken.iter().position(|b| b.von == i) {
                        let b = self.bruecken.remove(k);
                        sim.remove(b.koerper);
                    }
                    (self.panzer[i].bruecke_weg, self.panzer[i].legen) = (false, Legen::Auf);
                    self.ansage = Some("Brücke aufgenommen.");
                }
                _ => {}
            }
        }
    }

    /// where a rope holds the one of a number: at its front or its back, whichever is nearer
    pub(crate) fn haken(&self, sim: &Simulation, k: usize, a: Vec3) -> Vec3 {
        let b = &self.panzer[k].bau;
        let l = self.panzer[k].lage(sim);
        let q = [1.0, -1.0].map(|s| l.transform_point(Vec3::new(0.0, 0.75, b.mitte.z + s * b.halb.z)));
        if (q[0] - a).length() < (q[1] - a).length() { q[0] } else { q[1] }
    }

    /// the rope's two ends
    pub fn seil_enden(&self, sim: &Simulation) -> Option<(Vec3, Vec3)> {
        let (i, k) = self.seil?;
        let a = self.panzer[i].lage(sim).transform_point(self.panzer[i].bau.seil?);
        Some((a, self.haken(sim, k, a)))
    }

    /// the rope pulls once it is tight
    fn ziehen(&mut self, sim: &mut Simulation) {
        for p in self.panzer.iter_mut() {
            p.geschleppt = false;
        }
        let Some((i, k)) = self.seil else { return };
        let Some((a, b)) = self.seil_enden(sim) else { return };
        let w = b - a;
        let l = w.length();
        // (a recovery lorry's winch has a rope of its own length: abschleppen.rs)
        if let Some(h) = &self.panzer[i].hubarm {
            if l > crate::abschleppen::SEIL_LANG + 4.0 || self.panzer[i].zerstoert() {
                (self.seil, self.ansage) = (None, Some("Das Seil ist gerissen."));
                return;
            }
            if l > h.seil {
                let d = w * (1.0 / l);
                let (ki, kk) = (self.panzer[i].koerper, self.panzer[k].koerper);
                let v = (sim.velocity_at(kk, b).unwrap_or(Vec3::ZERO) - sim.velocity_at(ki, a).unwrap_or(Vec3::ZERO)).dot(d);
                let f = h.zugkraft(l, v, self.panzer[k].bau.w.masse);
                (self.panzer[k].geschleppt, self.panzer[k].ruhig) = (true, 0);
                sim.apply_impulse(kk, d * (-f * DT), b);
                sim.apply_impulse(ki, d * (f * DT), a);
                self.verkeilt(sim, i, i, d * f);
            }
            return;
        }
        self.panzer[k].geschleppt = true;
        if l > 30.0 {
            self.seil = None;
            self.ansage = Some("Das Seil ist gerissen.");
            return;
        }
        const LANG: f64 = 4.5;
        if l > LANG {
            let d = w * (1.0 / l);
            let (ki, kk) = (self.panzer[i].koerper, self.panzer[k].koerper);
            let v = (sim.velocity_at(kk, b).unwrap_or(Vec3::ZERO) - sim.velocity_at(ki, a).unwrap_or(Vec3::ZERO)).dot(d);
            let m = self.panzer[k].bau.w.masse;
            let f = (2.2 * m * (l - LANG) + 1.5 * m * v).clamp(0.0, 4.0e5);
            sim.apply_impulse(kk, d * (-f * DT), b);
            sim.apply_impulse(ki, d * (f * DT), a);
        }
    }

    /// a bomb that is let go (feuerauftrag.rs)
    pub(crate) fn fallen_lassen(&mut self, waffe: Waffe, von: usize, ort: Vec3, v: Vec3) {
        self.geschoss += 1;
        self.geschosse.push(Geschoss { nr: self.geschoss, waffe, von, ort, v, weit: -6000.0, durchschlag: waffe.durchschlag, prall: 0, ziel: None, koeder: None, leucht: false });
    }

    /// a shell from nowhere, as if a tank had fired it (the tests, the pictures)
    pub fn einwurf(&mut self, von: usize, ort: Vec3, richtung: Vec3, durchschlag: f64) {
        let Some(&waffe) = self.panzer[von].bau.w.waffen.first() else { return };
        self.geschoss += 1;
        let v0 = waffe.v0;
        self.geschosse.push(Geschoss { nr: self.geschoss, waffe, von, ort, v: richtung * v0, weit: 0.0, durchschlag, prall: 0, ziel: None, koeder: None, leucht: true });
    }

    /// (military wave 2) a bullet, a grenade, a rocket the player fires on foot: it flies from `ort` with `v` as the shells do; a guided one
    /// to its target (its number in `panzer`) -> its number
    pub fn abfeuern(&mut self, waffe: Waffe, ort: Vec3, v: Vec3, leucht: bool, ziel: Option<usize>) -> u32 {
        self.geschoss += 1;
        self.geschosse.push(Geschoss { nr: self.geschoss, waffe, von: ZU_FUSS, ort, v, weit: 0.0, durchschlag: waffe.durchschlag, prall: 0, ziel, koeder: None, leucht });
        self.geschoss
    }

    /// the shells' way in this tick
    fn fliegen(&mut self, sim: &mut Simulation, laute: &mut Vec<Laut>) {
        if self.geschosse.is_empty() {
            return;
        }
        let ziele = self.ziele(sim);
        let mut alle = core::mem::take(&mut self.geschosse);
        alle.retain_mut(|g| {
            let faellt = schwere(&g.waffe);
            // (flares before its target's heat: it may take one of them for it)
            if let Some(z) = g.ziel.and_then(|z| ziele.get(z)).filter(|z| g.waffe.flug == Flug::Lenk && z.stoert && (z.lage.pos - g.ort).length() < 1800.0) {
                let hier = self.fackeln.iter().filter(|f| f.seit < 2.5 && (f.ort - z.lage.pos).length() < 260.0).min_by(|a, b| a.nr.cmp(&b.nr));
                if let Some(f) = hier {
                    let mut w = Pcg32::derive(0x6661_636B, g.nr as u64 * 4096 + u64::from(f.gruppe));
                    if w.f64() < 0.4 {
                        (g.ziel, g.koeder) = (None, Some(f.nr));
                    }
                }
            }
            let koeder = g.koeder.and_then(|n| self.fackeln.iter().find(|f| f.nr == n)).map(|f| f.ort);
            // (one without a target of its own follows the sight of who fired it)
            let geleitet = self.panzer.get(g.von).and_then(|p| p.leitpunkt);
            let hin = match (g.waffe.flug, g.ziel.and_then(|z| ziele.get(z)).filter(|z| !z.wrack), geleitet) {
                (Flug::Lenk, Some(z), _) => {
                    // (towards where its target will be; it goes in from a little above)
                    let p = z.wanne_mitte();
                    let w = p - g.ort;
                    let t = w.length() / g.v.length().max(1.0);
                    Some((p + z.tempo * t + Vec3::new(0.0, (0.05 * w.length()).min(6.0) * if w.length() > 60.0 { 1.0 } else { 0.0 }, 0.0) - g.ort).normalize_or_zero())
                }
                (Flug::Lenk, None, _) if g.koeder.is_some() => koeder.map(|p| (p - g.ort).normalize_or_zero()),
                (Flug::Lenk, None, Some(p)) if (p - g.ort).dot(g.v) > 0.0 => Some((p - g.ort).normalize_or_zero()),
                _ => None,
            };
            if g.waffe.gleitet {
                g.v = g.v * (1.0 - 0.00004 * g.v.length() * DT);
            }
            if let Some(hin) = hin {
                // (it turns as fast as its fins let it)
                let jetzt = g.v.normalize_or_zero();
                let quer = hin - jetzt;
                let q = quer.length();
                let schwenk = if g.waffe.gleitet { 0.30 } else { 1.5 } * DT;
                let neu = if q > schwenk { (jetzt + quer * (schwenk / q)).normalize_or_zero() } else { hin };
                g.v = neu * g.v.length();
            }
            let schritt = g.v * DT - Vec3::new(0.0, 0.5 * faellt * DT * DT, 0.0);
            let l = schritt.length();
            let d = schritt * (1.0 / l.max(1e-9));
            let welt = sim.world().ray_cast(g.ort, d, l, &Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_AUTO | crate::welt::EBENE_LADUNG));
            let grenze = welt.as_ref().map_or(l, |(_, h)| h.t);
            // (a region: where no body is the ground its height is, and its houses'.  With no body in this step it counts right to the end of it: in the
            // next one the shell would be under the roof already)
            let land = self.luftraum.and_then(|r| r.land).and_then(|k| crate::land_boden::strahl_mit(k, self.reste.as_deref(), g.ort, d, l)).filter(|t| welt.is_none() || t.0 < grenze - 0.6);
            let mut land = land;
            let mut grenze = land.map_or(grenze, |t| t.0);
            // (what a shell goes through falls with its way)
            let w = g.waffe;
            let pen = (g.durchschlag - w.abfall * g.weit * 0.001).max(5.0);
            // ((military wave 2) what bursts does so once it is armed: nearer the muzzle it meets what it meets as a plain shell)
            let scharf = w.spreng > 0.0 && (w.scharf <= 0.0 || g.weit >= w.scharf);
            let (von, ort, prall, nr) = (g.von, g.ort, g.prall, g.nr);
            let suche = |grenze: f64, durchschlag: f64| {
                let mut erster: Option<(f64, usize, Ergebnis)> = None;
                for (i, z) in ziele.iter().enumerate() {
                    if i == von && prall == 0 {
                        continue;
                    }
                    let a = Anflug { von: ort, richtung: d, kaliber: w.kaliber, pfeil: w.pfeil(), durchschlag, splitter: w.splitter, wirkung: w.wirkung, nr: nr * 4 + prall as u32 };
                    if let Some(e) = beschuss(z, &a) {
                        let t = (e.ort - ort).dot(d);
                        if t <= grenze && erster.as_ref().is_none_or(|x| t < x.0) {
                            erster = Some((t, i, e));
                        }
                    }
                }
                erster
            };
            let mut erster = suche(grenze, pen);
            // (the region) a building in its way: through its windows, holes, thin walls, to where it stops or its fuse goes off, or out of it again
            let mut hindurch: Option<(f64, f64)> = None;
            if let (None, true, Some(l), Some(z)) = (&erster, w.kaliber >= crate::zerstoerung::KANONE && (land.is_some() || welt.is_some()), self.luftraum.and_then(|r| r.land), self.truemmer.as_mut()) {
                let s = crate::zerstoerung::Schuss { kaliber: w.kaliber, durchschlag: pen, scharf, verzug: w.verzug };
                let ende = z.weg(l, g.ort, d, grenze, &s);
                let rest = match ende {
                    Some(crate::zerstoerung::Flugende::Halt { t, normal }) => {
                        (land, grenze) = (Some((t, normal)), t);
                        pen
                    }
                    Some(crate::zerstoerung::Flugende::Durch { t, rest }) => {
                        (hindurch, grenze) = (Some((t, rest)), t);
                        rest
                    }
                    None => pen,
                };
                if ende.is_some() {
                    // (a tank in it, behind its first wall)
                    erster = suche(grenze, rest);
                }
            }
            // (a small shell with a fuse bursts beside what flies; the player's grenade has none)
            if scharf && (w.kaliber < 60.0 && w.flug == Flug::Geschoss && g.von != ZU_FUSS || w.naehe > 0.0) && erster.is_none() {
                let nah = ziele.iter().enumerate().filter(|(i, z)| *i != g.von && z.luft && !z.wrack).find_map(|(_, z)| {
                    let m = z.wanne_mitte();
                    let t = (m - g.ort).dot(d).clamp(0.0, grenze);
                    let p = g.ort + d * t;
                    ((p - m).length() < if w.naehe > 0.0 { w.naehe + z.bau.halb.x } else { 1.2 + 0.75 * w.spreng + z.bau.halb.x } && t < l).then_some(p)
                });
                if let Some(p) = nah {
                    self.sprengen(sim, p, &w, g.von, None, g.nr, laute);
                    return false;
                }
            }
            // (a small drone on its way: a fuse goes off beside it too)
            if !self.drohnen.is_empty() {
                let bis = erster.as_ref().map_or(grenze, |x| x.0);
                let rand = if w.naehe > 0.0 { w.naehe } else if scharf && w.kaliber < 60.0 && g.von != ZU_FUSS { 0.4 + 0.5 * w.spreng } else { 0.06 };
                if let Some((nr, t)) = self.drohnen.iter().find_map(|z| z.auf_dem_weg(g.ort, d, bis, rand).map(|t| (z.nr, t))) {
                    self.drohne_getroffen.push(nr);
                    if scharf {
                        self.sprengen(sim, g.ort + d * t, &w, g.von, None, g.nr, laute);
                        return false;
                    }
                }
            }
            // ---- (water) its surface before all that: what is armed bursts there, the rest goes under with a splash
            if let Some((t, p)) = self.wasser.as_ref().and_then(|w| crate::waten::durchs_wasser(w, g.ort, d, l)) {
                if t < erster.as_ref().map_or(grenze, |e| e.0.min(grenze)) {
                    if scharf {
                        self.sprengen(sim, p + Vec3::new(0.0, 0.05, 0.0), &w, g.von, None, g.nr, laute);
                    } else {
                        self.melden(Was::Wasser, p, Vec3::Y, d, None);
                        self.gross(w.kaliber / 88.0);
                        if w.kaliber >= GEWEHR {
                            laute.push(Laut { art: LautArt::Einschlag, ort: p });
                        }
                    }
                    return false;
                }
            }
            if let Some((_, i, e)) = erster {
                self.treffen(sim, i, &e, g, d, laute);
                if scharf && e.ausgang != Ausgang::Kette {
                    self.sprengen(sim, e.ort + e.normal * 0.1, &w, g.von, Some(i), g.nr, laute);
                    return false;
                }
                match e.ausgang {
                    Ausgang::Abgeprallt if g.prall < 2 => {
                        // (it goes on along the plate, slower)
                        let r = d - e.normal * (1.75 * d.dot(e.normal));
                        g.v = r.normalize_or_zero() * (g.v.length() * 0.45);
                        g.ort = e.ort + e.normal * 0.06;
                        g.durchschlag = pen * 0.25;
                        g.prall += 1;
                        return true;
                    }
                    Ausgang::Kette | Ausgang::Durchschlagen => {
                        if let Some((p, rest)) = e.hinaus {
                            if e.ausgang == Ausgang::Durchschlagen {
                                self.melden(Was::Austritt, p, d, d, Some(i));
                            }
                            g.weit += (p - g.ort).length();
                            g.ort = p;
                            g.durchschlag = rest;
                            // (behind its first tank its own one is no more in its back)
                            return g.weit < WEIT;
                        }
                        return false;
                    }
                    _ => return false,
                }
            }
            if let Some((t, rest)) = hindurch {
                g.ort = g.ort + d * t;
                g.weit += t;
                g.durchschlag = g.durchschlag - pen + rest;
                return g.weit < WEIT;
            }
            if let Some((t, n)) = land {
                let p = g.ort + d * t;
                if scharf {
                    self.sprengen(sim, p + n * 0.15, &w, g.von, None, g.nr, laute);
                } else {
                    self.melden(Was::Einschlag, p, n, d, None);
                    self.gross(w.kaliber / 88.0);
                    if w.kaliber >= GEWEHR {
                        laute.push(Laut { art: LautArt::Einschlag, ort: p });
                    }
                }
                return false;
            }
            if let Some((k, h)) = welt {
                if scharf {
                    self.sprengen(sim, h.point + h.normal * 0.15, &w, g.von, None, g.nr, laute);
                } else {
                    self.melden(Was::Einschlag, h.point, h.normal, d, None);
                    self.gross(w.kaliber / 88.0);
                    if w.kaliber >= GEWEHR {
                        laute.push(Laut { art: LautArt::Einschlag, ort: h.point });
                    }
                }
                // (a car it meets flies; the kinematic ones, the traffic and the tram, stay)
                let j = if w.kaliber < GEWEHR { GEWEHR_WUCHT } else if w.wucht > 0.0 { w.wucht } else { 9_000.0 * (w.kaliber / 88.0).min(1.5) * if g.prall > 0 { 0.2 } else { 1.0 } };
                let j = self.ladung.masse(k).map_or(j, |m| j.min(4.0 * m));
                sim.apply_impulse(k, d * j + Vec3::new(0.0, 0.25 * j, 0.0), h.point);
                return false;
            }
            g.ort = g.ort + schritt;
            g.v.y -= faellt * DT;
            g.weit += l;
            // (beyond the map no body is the ground)
            if self.luftraum.is_some_and(|r| r.land.is_none() && crate::flugplatz::draussen(g.ort.x, g.ort.z) && g.ort.y < crate::munster::fern(r.land, g.ort.x, g.ort.z)) {
                if scharf {
                    self.sprengen(sim, g.ort, &w, g.von, None, g.nr, laute);
                }
                return false;
            }
            g.weit < if w.reichweite > 0.0 { 1.3 * w.reichweite } else { WEIT * if w.flug == Flug::Lenk { 2.0 } else { 1.0 } }
        });
        alle.append(&mut self.geschosse);
        self.geschosse = alle;
    }

    /// a shell's work on a tank
    fn treffen(&mut self, sim: &mut Simulation, i: usize, e: &Ergebnis, g: &Geschoss, d: Vec3, laute: &mut Vec<Laut>) {
        let mut wuerfel = Pcg32::derive(0x7472_6566_6665, g.nr as u64 * 8 + i as u64);
        let was = match e.ausgang {
            Ausgang::Abgeprallt => Was::Abpraller,
            Ausgang::Durchschlagen => Was::Durchschlag,
            _ => Was::Gestoppt,
        };
        // (one that glances off: the way it goes on)
        let hin = if was == Was::Abpraller { (d - e.normal * (1.75 * d.dot(e.normal))).normalize_or_zero() } else { d };
        self.melden(was, e.ort, e.normal, hin, Some(i));
        self.gross(g.waffe.kaliber / 88.0);
        if e.ausgang != Ausgang::Kette {
            let g = self.panzer[i].bau.koerper[e.koerper].gruppe;
            if let Some(v) = self.vorfaelle.last_mut() {
                v.gruppe = Some(g);
            }
        }
        let gewehr = g.waffe.kaliber < GEWEHR;
        if !gewehr {
            laute.push(Laut { art: if was == Was::Abpraller { LautArt::Abpraller } else { LautArt::Treffer }, ort: e.ort });
        }
        // the blow
        let j = if gewehr { GEWEHR_WUCHT } else if g.waffe.wucht > 0.0 { g.waffe.wucht } else { 5_500.0 * (g.waffe.kaliber / 88.0).min(1.5) * if g.prall > 0 { 0.2 } else { 1.0 } };
        sim.apply_impulse(self.panzer[i].koerper, d * j, e.ort);
        // (the crews of a parked row wake with the first hit; not with a rifle's bullet)
        if !self.panzer[i].zerstoert() && g.prall == 0 && !gewehr {
            self.an = true;
            self.ki[i].getroffen(-d);
        }
        if self.panzer[i].zerstoert() {
            return;
        }
        let mut teile: Vec<Teil> = Vec::new();
        let (mut knall, mut abblasen, mut brand) = (false, None, false);
        let p = &mut self.panzer[i];
        if was == Was::Durchschlag {
            crate::schwimmen::loch(p, sim, e.ort, g.waffe.kaliber);
        }
        let mut riss = None;
        if p.bau.antrieb == Antrieb::Rad {
            // (a tyre: it drives on, lame)
            if let Some(k) = e.kette {
                p.schaden.reifen |= 1 << k;
            }
        } else if let Some(k) = e.kette.filter(|&k| p.schaden.kette.get(k) == Some(&0.0) && !gewehr && !(g.von == ZU_FUSS && g.waffe.flug == Flug::Geschoss)) {
            // (a rifle's bullet, the player's grenade: no track tears)
            p.schaden.kette[k] = DT;
            riss = Some(k);
        }
        for &(k, s) in &e.teile {
            let m = p.bau.module[k];
            let (vorher, jetzt) = (p.schaden.teile[k], (p.schaden.teile[k] - s).max(0.0));
            p.schaden.teile[k] = jetzt;
            if s > 0.12 && !teile.contains(&m.teil) {
                teile.push(m.teil);
            }
            match m.teil {
                Teil::Munition(ab) if jetzt < ZUENDET && vorher >= ZUENDET && p.waffen[0].alle() > 0 => {
                    if ab {
                        abblasen = Some(turm_oder_wanne(p, sim, m.gruppe == Gruppe::Wanne, 0.5 * (m.lo.x + m.hi.x), m.hi.y, 0.5 * (m.lo.z + m.hi.z)));
                    } else if p.flug.is_some() && wuerfel.f64() > 0.35 {
                        // (a helicopter's belts lie in thin boxes: most of it goes out through the skin)
                        p.schaden.struktur = (p.schaden.struktur - 0.30).max(0.0);
                    } else {
                        knall = true;
                    }
                }
                Teil::Tank => brand |= s > 0.15 && wuerfel.f64() < 0.55,
                Teil::Motor => brand |= jetzt <= 0.0 && vorher > 0.0 && wuerfel.f64() < 0.50,
                _ => {}
            }
        }
        p.schaden.struktur = (p.schaden.struktur - e.struktur).max(0.0);
        p.schaden.flickt = None;
        if brand && p.schaden.brennt == 0.0 {
            p.schaden.brennt = DT;
        } else {
            brand = false;
        }
        if abblasen.is_some() {
            p.schaden.abgeblasen = true;
            let rest = p.bau.w.waffen[0].vorrat / 3;
            p.waffen[0].vorrat = p.waffen[0].vorrat.min(rest);
            p.schaden.struktur = (p.schaden.struktur - 0.25).max(0.0);
        }
        let ende = if knall {
            Some((Ende::Ausgebrannt, true))
        } else if p.schaden.struktur <= 0.0 {
            Some((if p.schaden.brennt > 0.0 { Ende::Ausgebrannt } else { Ende::Beschaedigt }, false))
        } else {
            None
        };
        let l = p.lage(sim);
        let art = p.bau.art;
        let (wirksam, winkel) = (e.wirksam, e.winkel * 180.0 / core::f64::consts::PI);
        let platte = if e.ausgang == Ausgang::Kette { String::from("Kette") } else { p.bau.koerper[e.koerper].platten[e.platte].0.clone() };
        if let Some(k) = riss {
            let x = if k == 0 { p.bau.spur } else { -p.bau.spur };
            let z = p.bau.achsen[0] + 0.6;
            self.melden(Was::KetteRiss(k as u8), l.transform_point(Vec3::new(x, 0.6, z)), Vec3::Y, d, Some(i));
            laute.push(Laut { art: LautArt::KetteRiss, ort: l.pos });
        }
        if let Some(o) = abblasen {
            self.melden(Was::Abblasen, o, Vec3::Y, d, Some(i));
            laute.push(Laut { art: LautArt::Stichflamme, ort: o });
        }
        if brand {
            self.melden(Was::Brand, l.pos, Vec3::Y, d, Some(i));
        }
        if let Some((ende, knall)) = ende {
            self.enden(sim, i, ende, knall, laute);
        }
        // ---- the player reads of it ((military wave 2) also of what he fired on foot)
        if (i == self.mein || g.von == self.mein || g.von == ZU_FUSS) && !gewehr {
            self.meldung = Some(Treffermeldung { takt: self.uhr, auf_mich: i == self.mein && g.von != ZU_FUSS, zu_fuss: g.von == ZU_FUSS, art, ausgang: e.ausgang, platte, wirksam, winkel, teile, kette: riss.is_some(), ende: ende.map(|e| e.0), her: d * -1.0 });
        }
    }

    /// a tank comes to its end, whatever it had left (the tests, the pictures)
    pub fn beenden(&mut self, sim: &mut Simulation, i: usize, ende: Ende, knall: bool) {
        self.enden(sim, i, ende, knall, &mut Vec::new());
    }

    /// how big the last thing was that happened
    pub(crate) fn gross(&mut self, mass: f64) {
        if let Some(v) = self.vorfaelle.last_mut() {
            v.mass = mass;
        }
    }

    /// a blast: thin steel near by gives way, tyres burst, a track may tear, a sight cracks; thick armour hardly feels it.  `an`: the one it
    /// went off at
    pub(crate) fn sprengen(&mut self, sim: &mut Simulation, ort: Vec3, w: &Waffe, von: usize, an: Option<usize>, nr: u32, laute: &mut Vec<Laut>) {
        self.melden(Was::Sprengung, ort, Vec3::Y, Vec3::Y, an);
        self.gross(w.spreng);
        if let Some(v) = self.vorfaelle.last_mut() {
            (v.ladung, v.zu_fuss) = (w.ladung, von == ZU_FUSS);
        }
        laute.push(Laut { art: LautArt::Sprengung, ort });
        self.ladung_wirft(sim, ort, w.spreng);
        self.drohne_getroffen.extend(self.drohnen.iter().filter(|z| (z.ort - ort).length() < 0.9 * w.spreng + z.halb).map(|z| z.nr));
        for i in 0..self.panzer.len() {
            let p = &mut self.panzer[i];
            if p.zerstoert() {
                continue;
            }
            let l = p.lage(sim);
            let d = abstand(l.inverse_transform_point(ort), p.bau.mitte - p.bau.halb, p.bau.mitte + p.bau.halb);
            if d >= w.spreng {
                continue;
            }
            let mut wuerfel = Pcg32::derive(0x7370_7265_6E67, nr as u64 * 8 + i as u64);
            let k = 1.0 - d / w.spreng;
            let schutz = (1.0 - p.bau.haut / 55.0).clamp(0.03, 1.0);
            let stark = w.wirkung * k * schutz;
            let vorher = p.schaden.struktur;
            p.schaden.struktur = (vorher - 0.62 * stark * (0.8 + 0.4 * wuerfel.f64())).max(0.0);
            let mut teile: Vec<Teil> = Vec::new();
            for m in 0..p.bau.module.len() {
                let teil = p.bau.module[m].teil;
                // (the sight is outside: no armour before it)
                let s = if teil == Teil::Optik { 0.45 * w.wirkung * k * wuerfel.f64() } else { 0.75 * stark * wuerfel.f64() };
                p.schaden.teile[m] = (p.schaden.teile[m] - s).max(0.0);
                if s > 0.15 && !teile.contains(&teil) {
                    teile.push(teil);
                }
            }
            let mut riss = false;
            if p.bau.antrieb == Antrieb::Rad {
                for r in 0..2 * p.bau.n() {
                    if wuerfel.f64() < 0.55 * k * w.wirkung {
                        p.schaden.reifen |= 1 << r;
                    }
                }
            } else if p.bau.antrieb == Antrieb::Kette && w.kaliber >= 90.0 && d < 1.0 && wuerfel.f64() < 0.45 {
                let s = usize::from(l.inverse_transform_point(ort).x < 0.0);
                if p.schaden.kette[s] == 0.0 {
                    (p.schaden.kette[s], riss) = (DT, true);
                }
            }
            let aus = p.schaden.struktur <= 0.0;
            let (art, brennt) = (p.bau.art, p.schaden.brennt > 0.0 || stark > 0.5);
            // (what the artillery fires at an area wakes nobody who is parked in it)
            if i != von && !self.feuer.schiesst(von) {
                self.an = true;
            }
            if aus {
                self.enden(sim, i, if brennt { Ende::Ausgebrannt } else { Ende::Beschaedigt }, false, laute);
            }
            if an != Some(i) && (i == self.mein || von == self.mein || von == ZU_FUSS) && (stark > 0.03 || riss) {
                let ende = aus.then_some(if brennt { Ende::Ausgebrannt } else { Ende::Beschaedigt });
                self.meldung = Some(Treffermeldung { takt: self.uhr, auf_mich: i == self.mein && von != ZU_FUSS, zu_fuss: von == ZU_FUSS, art, ausgang: Ausgang::Gesprengt, platte: String::new(), wirksam: 0.0, winkel: 0.0, teile, kette: riss, ende, her: (ort - l.pos).normalize_or_zero() });
            }
        }
    }

    /// the end of a tank begins
    fn enden(&mut self, sim: &mut Simulation, i: usize, ende: Ende, knall: bool, laute: &mut Vec<Laut>) {
        let p = &mut self.panzer[i];
        if p.zerstoert() {
            return;
        }
        // (a helicopter in the air comes down first; one that fell goes up where it hit)
        let (fliegt, schlug) = p.flug.as_ref().map_or((false, false), |f| (f.luft && f.ueber > 2.0 && f.aufprall < 3.0, f.aufprall >= 3.0));
        let (ende, knall) = if fliegt || schlug { (Ende::Ausgebrannt, true) } else { (ende, knall) };
        p.schaden.ende = Some(Untergang { ende, seit: if schlug { STICHFLAMME - 0.5 * DT } else { 0.0 }, knall, wrack: ende == Ende::Beschaedigt, turm_ab: None, stuerzt: fliegt });
        (p.schaden.brennt, p.schaden.flickt) = (0.0, None);
        p.platz = crate::panzer::Platz::Kommandant;
        let o = turm_iso(&p.bau, &p.lage(sim), p.turm).transform_point(p.bau.turm_mitte);
        let was = match (ende, knall) {
            (_, _) if fliegt => Was::Brand,
            (Ende::Beschaedigt, _) => Was::Aus,
            (_, true) => Was::Stichflamme,
            _ => Was::Brand,
        };
        self.melden(was, o, Vec3::Y, Vec3::Y, Some(i));
        laute.push(Laut { art: if knall && !fliegt { LautArt::Stichflamme } else { LautArt::Treffer }, ort: o });
    }

    /// what goes on in a tank: the fire, the mending, the end
    fn zustand(&mut self, sim: &mut Simulation, i: usize, bemannt: bool, laute: &mut Vec<Laut>) {
        let _zeit = messe(Uhr::Zustand);
        let (uhr, luftraum) = (self.uhr, self.luftraum);
        let p = &mut self.panzer[i];
        // (a civil car has no crew that mends it and no ammunition: a shell that goes through it sets it on fire, the rest are its dents: gefahren.rs)
        if p.zivil.is_some() {
            if p.schaden.ende.take().is_some() || p.schaden.struktur <= 0.0 || p.schaden.brennt > 0.0 {
                (p.schaden.struktur, p.schaden.brennt) = (1.0, 0.0);
                if let Some(f) = p.zivil.as_mut() {
                    (f.raus, f.zuendet) = (true, true);
                }
            }
            return;
        }
        let l = p.lage(sim);
        let mitte = l.transform_point(Vec3::new(0.0, p.bau.dach, p.bau.turm_z));
        // ---- the end goes its way
        if let Some(mut u) = p.schaden.ende {
            if u.stuerzt {
                let unten = p.flug.as_ref().is_none_or(|f| f.aufprall > 2.5 || f.ueber < 0.4);
                if !unten {
                    return;
                }
                (u.stuerzt, u.seit) = (false, STICHFLAMME - 0.5 * DT);
            }
            let vorher = u.seit;
            u.seit += DT;
            let hier = |t: f64| vorher < t && u.seit >= t;
            let mut was = None;
            if u.ende == Ende::Ausgebrannt {
                if u.knall && hier(STICHFLAMME) {
                    u.wrack = true;
                    // (beyond the map nothing carries a body: the pieces stay together)
                    let haelt = p.jet().is_none() || luftraum.is_none_or(|r| r.land.is_some()) || !crate::flugplatz::draussen(l.pos.x, l.pos.z);
                    u.turm_ab = if !haelt { None } else if p.flug.is_some() { heck_werfen(sim, p, &l, uhr) } else if p.zug.is_some() { None } else { turm_werfen(sim, p, &l, uhr) };
                    if let Some(f) = p.flug.as_mut() {
                        (f.luft, f.dreht) = (false, 0.0);
                    }
                    was = Some(Was::Explosion);
                } else if !u.knall && hier(BRENNT_AUS) {
                    u.wrack = true;
                    was = Some(Was::Verpuffung);
                }
            }
            p.schaden.ende = Some(u);
            if let Some(k) = u.turm_ab {
                // (it comes down: from a fall to rest in one tick)
                let v = sim.velocity(k).map_or(0.0, |v| v.0.y);
                if self.faellt[i] < -3.5 && v > 0.35 * self.faellt[i] {
                    let o = sim.iso(k).map_or(mitte, |x| x.pos);
                    self.melden(Was::Aufschlag, o - Vec3::new(0.0, 0.5, 0.0), Vec3::Y, Vec3::Y, Some(i));
                    laute.push(Laut { art: LautArt::Aufschlag, ort: o });
                }
                self.faellt[i] = v;
            }
            if let Some(w) = was {
                self.melden(w, mitte, Vec3::Y, Vec3::Y, Some(i));
                laute.push(Laut { art: if w == Was::Explosion { LautArt::Explosion } else { LautArt::Stichflamme }, ort: mitte });
            }
            return;
        }
        // ---- a hard landing, a wall, the ground
        if p.schaden.struktur <= 0.0 {
            let brennt = p.schaden.brennt > 0.0;
            self.enden(sim, i, if brennt { Ende::Ausgebrannt } else { Ende::Beschaedigt }, false, laute);
            return;
        }
        // ---- a fire
        if p.schaden.brennt > 0.0 {
            p.schaden.brennt += DT;
            p.schaden.struktur = (p.schaden.struktur - FEUER * DT).max(0.02);
            if p.schaden.loescher > 0 && p.schaden.brennt > LOESCHEN && bemannt {
                p.schaden.loescher -= 1;
                p.schaden.brennt = 0.0;
                self.melden(Was::Geloescht, l.pos, Vec3::Y, Vec3::Y, Some(i));
            } else if p.schaden.brennt > DURCHGEBRANNT {
                // (what stands behind doors burns away, what lies open goes up)
                let offen = p.bau.module.iter().any(|m| m.teil == Teil::Munition(false)) && p.waffen[0].alle() > 0;
                self.enden(sim, i, Ende::Ausgebrannt, offen, laute);
            }
            return;
        }
        // ---- the crew mends
        for k in p.schaden.kette.iter_mut().filter(|k| **k > 0.0) {
            *k += DT;
        }
        let steht = p.tempo(sim).abs() < 0.4;
        if !bemannt || !steht {
            return;
        }
        if p.schaden.flickt.is_none() {
            let f = p.schaden.kette.iter().position(|k| *k > 1.5).map(Flick::Kette).or_else(|| {
                let rang = |t: Teil| match t {
                    Teil::Motor => 0,
                    Teil::Getriebe => 1,
                    Teil::Geschuetz => 2,
                    Teil::Turmkranz => 3,
                    Teil::Optik => 4,
                    _ => 9,
                };
                (0..p.schaden.teile.len()).filter(|&k| p.schaden.teile[k] <= 0.0 && rang(p.bau.module[k].teil) < 9).min_by_key(|&k| rang(p.bau.module[k].teil)).map(Flick::Modul)
            });
            if let Some(f) = f {
                let t = flickzeit(f, &p.bau);
                p.schaden.flickt = Some((f, t, t));
            }
        }
        if let Some((f, rest, ganz)) = p.schaden.flickt {
            let rest = rest - DT;
            if rest > 0.0 {
                p.schaden.flickt = Some((f, rest, ganz));
                return;
            }
            p.schaden.flickt = None;
            match f {
                Flick::Kette(k) => {
                    p.schaden.kette[k] = 0.0;
                    self.melden(Was::KetteGanz(k as u8), l.pos, Vec3::Y, Vec3::Y, Some(i));
                }
                Flick::Modul(k) => {
                    p.schaden.teile[k] = 0.55;
                    self.melden(Was::Geflickt, l.pos, Vec3::Y, Vec3::Y, Some(i));
                }
            }
            laute.push(Laut { art: LautArt::Gurt, ort: l.pos });
        }
    }

    /// after the physics' step
    pub fn nach_schritt(&mut self, sim: &mut Simulation, dinge: &mut World, drin: bool) {
        self.fracht_folgen(sim);
        self.tieflader_nach(sim);
        self.abwurf_folgen(sim);
        self.haken_folgen(sim);
        self.heber_folgen(sim);
        if self.aufsaetze.unruhig() {
            let wagen: Vec<_> = self.panzer.iter().map(|p| (p.koerper, p.lage(sim))).collect();
            self.aufsaetze.folgen(sim, &wagen);
        }
        self.ladung_folgen(sim);
        self.kraene_folgen(sim);
        for (i, p) in self.panzer.iter_mut().enumerate() {
            let ich = drin && i == self.mein;
            // (in a battle too whatever has nobody in it comes to rest: a wreck, what waits on the park)
            p.nach_schritt(sim, dinge, ich, ich || self.an && p.besetzt);
        }
        self.glied_zeigt_laster(dinge);
        self.mannschaften(sim);
        for p in &mut self.panzer {
            p.frachtboden(sim);
            if p.pegasus().is_some() { p.kabine_boden(sim); }
        }
    }
}

/// a bridge's roadway as a body: the line of its top, a hand's breadth thick, from side to side
fn fahrbahn(halb: f64, profil: &[[f64; 2]]) -> Option<physics::TriMesh> {
    let (mut p, mut ix): (Vec<[f32; 3]>, Vec<u32>) = (Vec::new(), Vec::new());
    for q in profil {
        for (x, y) in [(halb, 0.0), (-halb, 0.0), (halb, -0.25), (-halb, -0.25)] {
            p.push([x as f32, (q[1] + y) as f32, q[0] as f32]);
        }
    }
    for i in 0..profil.len() as u32 - 1 {
        let (a, b) = (4 * i, 4 * i + 4);
        for [q, r, s, t] in [[a, a + 1, b + 1, b], [a + 2, b + 2, b + 3, a + 3], [a, b, b + 2, a + 2], [a + 1, a + 3, b + 3, b + 1]] {
            ix.extend([q, r, s, q, s, t]);
        }
    }
    physics::TriMesh::new(&p, &ix).ok()
}

/// a point of the turret's or the hull's frame in the world
fn turm_oder_wanne(p: &Panzer, sim: &Simulation, wanne: bool, x: f64, y: f64, z: f64) -> Vec3 {
    let l = p.lage(sim);
    let i = if wanne { l } else { turm_iso(&p.bau, &l, p.turm) };
    i.transform_point(Vec3::new(x, y, z))
}

/// the turret flies: a body of its own, up and a little aside, turning over
fn turm_werfen(sim: &mut Simulation, p: &Panzer, l: &Iso, uhr: u64) -> Option<physics::BodyId> {
    let mut w = Pcg32::derive(0x7475_726D, uhr.wrapping_mul(8).wrapping_add(p.nr as u64));
    let b = &p.bau;
    let t = turm_iso(b, l, p.turm);
    let halb = Vec3::new(b.turm_halb.x * 0.94, b.turm_halb.y * 0.94, b.turm_halb.z * 0.94);
    let i = Iso::new(t.transform_point(b.turm_mitte + Vec3::new(0.0, 0.06, 0.0)), t.rot);
    let masse = 0.19 * b.w.masse;
    let k = masse / 3.0;
    let koerper = RigidBody::dynamic(Shape::cuboid(halb), i)
        .with_mass(MassProps::new(masse, Vec3::new(0.0, -0.1, 0.0), Mat3::diagonal(Vec3::new(k * (halb.y * halb.y + halb.z * halb.z), k * (halb.x * halb.x + halb.z * halb.z), k * (halb.x * halb.x + halb.y * halb.y)))))
        .with_friction(0.7)
        .with_layers(EBENE_PANZER, EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_PANZER);
    let id = sim.add(koerper).ok()?;
    let (s, c) = sincos(w.f64() * core::f64::consts::TAU);
    let v0 = sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
    let hoch = 8.6 + 2.0 * w.f64();
    let seit = 1.7 + 1.0 * w.f64();
    let dreht = 1.5 + 1.3 * w.f64();
    // (over the side it flies to)
    sim.set_velocity(id, v0 + Vec3::new(c * seit, hoch, s * seit), Vec3::new(s * dreht, 0.5 * (w.f64() - 0.5), -c * dreht));
    Some(id)
}

/// a helicopter's tail breaks off: a body of its own beside the fuselage
fn heck_werfen(sim: &mut Simulation, p: &Panzer, l: &Iso, uhr: u64) -> Option<physics::BodyId> {
    let f = p.bau.luft.as_ref()?;
    let mut w = Pcg32::derive(0x6865_636B, uhr.wrapping_mul(8).wrapping_add(p.nr as u64));
    let halb = f.wrack_halb * 0.88;
    let i = Iso::new(l.transform_point(f.heck_mitte + Vec3::new(0.0, 0.15, -0.35)), l.rot);
    let masse = 0.08 * p.bau.w.masse;
    let k = masse / 3.0;
    let koerper = RigidBody::dynamic(Shape::cuboid(halb), i)
        .with_mass(MassProps::new(masse, Vec3::ZERO, Mat3::diagonal(Vec3::new(k * (halb.y * halb.y + halb.z * halb.z), k * (halb.x * halb.x + halb.z * halb.z), k * (halb.x * halb.x + halb.y * halb.y)))))
        .with_friction(0.8)
        .with_layers(EBENE_PANZER, EBENE_WELT | EBENE_TUER | EBENE_AUTO);
    let id = sim.add(koerper).ok()?;
    let v = sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0) * 0.5;
    let seit = l.rot.rotate(Vec3::new(2.0 * w.f64() - 1.0, 0.0, -1.2)) * (1.5 + 1.5 * w.f64());
    sim.set_velocity(id, Vec3::new(v.x, 0.0, v.z) + seit + Vec3::new(0.0, 2.5 + 1.5 * w.f64(), 0.0), Vec3::new(0.6 * w.f64(), 1.6 * (w.f64() - 0.5), 0.8 * (w.f64() - 0.5)));
    Some(id)
}

/// how fast a shell falls on its way (m/s²): out of a barrel as anything; a rocket's motor carries most of it; a guided one holds its height,
/// a bomb glides down
pub fn schwere(w: &Waffe) -> f64 {
    match w.flug {
        Flug::Geschoss => 9.81,
        Flug::Rakete => 2.5,
        Flug::Lenk if w.gleitet => 9.81,
        Flug::Lenk => 0.0,
    }
}

/// how far two places are from each other on the ground
pub fn weite(a: Vec3, b: Vec3) -> f64 {
    let (x, z) = (a.x - b.x, a.z - b.z);
    sqrt(x * x + z * z)
}
