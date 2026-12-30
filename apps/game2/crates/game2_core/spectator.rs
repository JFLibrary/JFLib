// spectator -- the free camera of the pause menu ("Spectator Cam"): it leaves the player where he is, flies through the world and either comes
// back to him or puts him on his feet where it is.
//
// While it flies the game stands: nobody calls Spiel::tick, the camera only reads the game.  So whoever comes back finds every body, every
// clock and his own view exactly as they were, a plane in the air too.
//
//   Raum      where it may fly: the town, the training area, the region; what is solid to it there
//   Steuern   what the player wants of it in a frame
//   Kamera    where it is, how fast; schritt(): a frame of its flight
//   Spiel::teleport_grund, Spiel::teleport   whether the player can be fetched, onto which ground
//
// What is solid: in the town everything but upwards (its houses are hollow, one would see them from inside; upwards is always free, so it is
// never shut in where a wall came after it).  On the training area and in the region the ground, the water and a tunnel's walls: the land's
// heights are known everywhere, its bodies only near the player.

use alloc::collections::{BTreeSet, BinaryHeap};
use alloc::vec::Vec;

use game::camera::{basis, wrap_angle, yaw_pitch_of, View};
use physics::math::{clamp, sincos, sqrt};
use physics::{CharacterState, Filter, Iso, Shape, Vec3, VehicleInput};

use crate::flugplatz::{platz, Land};
use crate::land_boden::{auf_karte, im_land, Bedarf, LANDRAND, TUNNELHOCH};
use crate::munster::HALB;
use crate::panzer::IM_WEG;
use crate::spiel::{Modus, Spiel};
use crate::welt::{EBENE_TUER, EBENE_WELT};

/// the slowest speed (m/s); each step is so many times the one before (two of them: twice as fast)
pub const LANGSAM: f64 = 0.5;
pub const JE_STUFE: f64 = core::f64::consts::SQRT_2;
/// the step it begins with: about 41 km/h
pub const STUFE: u8 = 9;
/// it follows the keys within about this time (s)
const TRAEGE: f64 = 0.22;
/// it looks at most so far up and down
const NICK: f64 = 89.0 * core::f64::consts::PI / 180.0;
/// so near it comes to the ground, for each m/s so much less near, never held off farther (m)
const NAH: f64 = 0.35;
const NAH_JE: f64 = 0.012;
const NAH_HOECHST: f64 = 18.0;
/// its body in the town (m)
const LEIB: f64 = 0.2;
/// what is ground in the town where nothing says otherwise: so much over the land's height (gelaende.rs)
const PFLASTER: f64 = 0.1;

/// where it flies
#[derive(Clone, Copy)]
pub enum Raum {
    /// the town: its bounds [x0, z0, x1, z1]
    Stadt([f64; 4]),
    /// the training area by itself
    Platz,
    Land(Land),
}

impl Raum {
    /// `grenze`: the town's bounds, as the window has them (a world of every cell reaches farther than orte.jfs says)
    pub fn von(s: &Spiel, grenze: [f64; 4]) -> Raum {
        match s.karte.as_ref() {
            None => Raum::Stadt(grenze),
            Some(k) => k.gelaende.land.map_or(Raum::Platz, Raum::Land),
        }
    }

    /// the fastest step: a town is crossed in half a minute, the region's 100 km in a good one
    pub fn hoechste(&self) -> u8 {
        match self {
            Raum::Stadt(_) => 15,
            Raum::Platz => 19,
            Raum::Land(_) => 23,
        }
    }

    /// no higher than this (m)
    pub fn decke(&self) -> f64 {
        match self {
            Raum::Stadt(_) => 400.0,
            _ => 6500.0,
        }
    }

    /// a place, brought back over the world
    pub fn innen(&self, mut p: Vec3) -> Vec3 {
        match self {
            Raum::Stadt([x0, z0, x1, z1]) => {
                p.x = clamp(p.x, x0 + 1.0, (x1 - 1.0).max(x0 + 1.0));
                p.z = clamp(p.z, z0 + 1.0, (z1 - 1.0).max(z0 + 1.0));
            }
            Raum::Platz => {
                // (as far as the picture's land goes round the area)
                const WEIT: f64 = 9000.0;
                let r = sqrt(p.x * p.x + p.z * p.z);
                if r > WEIT {
                    p.x *= WEIT / r;
                    p.z *= WEIT / r;
                }
            }
            Raum::Land(_) => {
                p.x = clamp(p.x, landstrich::X0 as f64 + LANDRAND, landstrich::X1 as f64 - LANDRAND);
                p.z = clamp(p.z, landstrich::Z0 as f64 + LANDRAND, landstrich::Z1 as f64 - LANDRAND);
            }
        }
        p.y = p.y.min(self.decke());
        p
    }

    /// a tunnel there: its floor, how high it is inside, which way it goes
    fn roehre(&self, x: f64, z: f64) -> Option<(f64, f64, [f64; 2])> {
        let Raum::Land(l) = self else { return None };
        if auf_karte(x, z) {
            return None;
        }
        let (y, d, nr) = l.0.im_tunnel(x as f32, z as f32)?;
        let t = l.0.netz.tunnel.get(nr as usize).filter(|_| d > 0.25)?;
        let nah = |w: &[(landstrich::typen::P, f32)]| landstrich::lot(x as f32, z as f32, w[0].0 .0, w[0].0 .1, w[1].0 .0, w[1].0 .1)[0];
        let w = t.linie.windows(2).min_by(|a, b| nah(a).total_cmp(&nah(b)))?;
        let (dx, dz) = ((w[1].0 .0 - w[0].0 .0) as f64, (w[1].0 .1 - w[0].0 .1) as f64);
        let l = sqrt(dx * dx + dz * dz).max(1e-6);
        Some((y as f64, TUNNELHOCH[usize::from(!t.klasse.strasse())], [dx / l, dz / l]))
    }
}

/// what the player wants of it in a frame
#[derive(Clone, Copy, Debug, Default)]
pub struct Steuern {
    /// along the view, to its right, straight up (each -1 .. 1)
    pub vor: f64,
    pub rechts: f64,
    pub hoch: f64,
    /// the view: to the right, down (radians)
    pub dreh: [f64; 2],
    /// the wheel's notches since the last frame (up: faster)
    pub rasten: f64,
}

#[derive(Clone, Copy)]
pub struct Kamera {
    pub ort: Vec3,
    pub gier: f64,
    pub nick: f64,
    pub v: Vec3,
    pub stufe: u8,
    pub raum: Raum,
    /// a wheel without notches: what is still missing to the next step
    rest: f64,
    /// it began nearer to the ground than it would come by itself: by so much, less with every metre
    knapp: f64,
    /// it is inside a tunnel
    drin: bool,
}

impl Kamera {
    /// it begins where the player's picture is seen from
    pub fn neu(s: &Spiel, v: &View, grenze: [f64; 4]) -> Kamera {
        let raum = Raum::von(s, grenze);
        let (gier, nick) = yaw_pitch_of(v.forward).unwrap_or((0.0, 0.0));
        let mut k = Kamera { ort: v.eye, gier, nick: clamp(nick, -NICK, NICK), v: Vec3::ZERO, stufe: STUFE, raum, rest: 0.0, knapp: 0.0, drin: false };
        k.drin = raum.roehre(v.eye.x, v.eye.z).is_some_and(|(y, h, _)| v.eye.y > y - 1.0 && v.eye.y < y + h && v.eye.y < k.grund(s, v.eye.x, v.eye.z));
        let unten = match raum {
            Raum::Stadt(_) => k.pflaster(s, v.eye),
            _ => k.grund(s, v.eye.x, v.eye.z),
        };
        k.knapp = if k.drin { 0.0 } else { (unten + NAH - v.eye.y).max(0.0) };
        k
    }

    pub fn ansicht(&self) -> View {
        let (forward, _, up) = basis(self.gier, self.nick);
        View { eye: self.ort, forward, up }
    }

    /// the speed of the step it is on (m/s)
    pub fn tempo(&self) -> f64 {
        (0..self.stufe).fold(LANGSAM, |t, _| t * JE_STUFE)
    }

    /// a step faster, slower
    pub fn schalten(&mut self, um: i32) {
        self.stufe = (self.stufe as i32 + um).clamp(0, self.raum.hoechste() as i32) as u8;
    }

    /// training area, region: the surface it flies over (the ground, a road, the water)
    fn grund(&self, s: &Spiel, x: f64, z: f64) -> f64 {
        let Some(k) = s.karte.as_ref() else { return 0.0 };
        let mut h = k.hoehe(x, z);
        if let (Raum::Land(l), false) = (&self.raum, auf_karte(x, z)) {
            h = l.0.fahrbahn(x as f32, z as f32).map_or(h, |y| h.max(y as f64));
        }
        k.gelaende.spiegel(x, z).map_or(h, |w| h.max(w))
    }

    /// town: the lowest it may be there (the pavement; over the river its water)
    fn pflaster(&self, s: &Spiel, p: Vec3) -> f64 {
        let g = &s.orte.gelaende;
        let land = g.hoehe(p.x, p.z);
        let von = Vec3::new(p.x, p.y.max(land + 0.5), p.z);
        match s.sim.world().ray_cast(von, -Vec3::Y, von.y - land + 8.0, &Filter::mask(EBENE_WELT)) {
            Some((_, h)) if h.point.y < land - 0.5 => h.point.y.max(g.wasser(p.z)),
            // (the land's height goes on over the river's bed)
            _ => (land + PFLASTER - NAH).max(g.wasser(p.z)),
        }
    }

    /// how high it is over the ground (over the water, in a tunnel over its floor, m)
    pub fn hoehe(&self, s: &Spiel) -> f64 {
        let p = self.ort;
        let unten = match self.raum {
            Raum::Stadt(_) => {
                let g = &s.orte.gelaende;
                s.sim.world().ray_cast(p, -Vec3::Y, 600.0, &Filter::mask(EBENE_WELT)).map_or_else(|| g.hoehe(p.x, p.z), |(_, h)| h.point.y).max(g.wasser(p.z))
            }
            _ => self.raum.roehre(p.x, p.z).filter(|_| self.drin).map_or_else(|| self.grund(s, p.x, p.z), |r| r.0),
        };
        (p.y - unten).max(0.0)
    }

    /// a frame of its flight (`dt` s): the view, the speed, then the way in small steps
    pub fn schritt(&mut self, s: &Spiel, e: &Steuern, dt: f64) {
        // ---- the view, as Follow::look
        self.gier = wrap_angle(self.gier - e.dreh[0]);
        self.nick = clamp(self.nick - e.dreh[1], -NICK, NICK);
        // ---- the wheel: a notch a step; the other way round begins anew
        if e.rasten != 0.0 {
            if self.rest * e.rasten < 0.0 {
                self.rest = 0.0;
            }
            self.rest += clamp(e.rasten, -30.0, 30.0);
            while self.rest.abs() >= 1.0 - 1e-6 {
                let um = if self.rest > 0.0 { 1 } else { -1 };
                self.schalten(um);
                self.rest -= um as f64;
            }
        }
        // ---- where to
        let (vorn, rechts, _) = basis(self.gier, self.nick);
        let mut hin = vorn * e.vor + rechts * e.rechts + Vec3::Y * e.hoch;
        let l = hin.length();
        if l > 1.0 {
            hin = hin * (1.0 / l);
        }
        let soll = hin * self.tempo();
        let dt = clamp(dt, 0.0, 0.1);
        let n = ((dt * 120.0) as usize + 1).min(12);
        let h = dt / n as f64;
        for _ in 0..n {
            self.v = self.v + (soll - self.v) * (h / (TRAEGE + h));
            if l == 0.0 && self.v.length() < 0.004 {
                self.v = Vec3::ZERO;
            }
            if self.v == Vec3::ZERO {
                break;
            }
            let von = self.ort;
            match self.raum {
                Raum::Stadt(_) => self.in_der_stadt(s, self.v * h),
                _ => self.ueber_land(s, self.v * h),
            }
            let innen = self.raum.innen(self.ort);
            // (at the world's edge it goes along it)
            if innen.x != self.ort.x {
                self.v.x = 0.0;
            }
            if innen.z != self.ort.z {
                self.v.z = 0.0;
            }
            if innen.y != self.ort.y {
                self.v.y = self.v.y.min(0.0);
            }
            self.ort = innen;
            self.knapp = (self.knapp - 0.5 * (self.ort - von).length()).max(0.0);
        }
    }

    /// training area, region: over the ground, through a tunnel
    fn ueber_land(&mut self, s: &Spiel, weg: Vec3) {
        let nah = (NAH + NAH_JE * self.v.length()).min(NAH_HOECHST) - self.knapp;
        let mut n = self.ort + weg;
        let g = self.grund(s, n.x, n.z);
        if n.y >= g + nah {
            self.ort = n;
            self.drin = false;
            return;
        }
        // (inside a tunnel: between its floor and its ceiling)
        let innen = |y: f64, (boden, hoch, _): (f64, f64, [f64; 2])| clamp(y, boden + NAH, boden + hoch - NAH);
        match self.raum.roehre(n.x, n.z) {
            Some(r) if self.drin || n.y > r.0 - 1.0 && n.y < r.0 + r.1 - 0.2 => {
                n.y = innen(n.y, r);
                self.ort = n;
                self.drin = true;
            }
            // (its wall: along it)
            None if self.drin => {
                let Some(r) = self.raum.roehre(self.ort.x, self.ort.z) else {
                    self.drin = false;
                    return;
                };
                let laengs = |v: Vec3| {
                    let k = v.x * r.2[0] + v.z * r.2[1];
                    Vec3::new(r.2[0] * k, v.y, r.2[1] * k)
                };
                self.v = laengs(self.v);
                let m = self.ort + laengs(weg);
                self.ort = match self.raum.roehre(m.x, m.z) {
                    Some(q) => Vec3::new(m.x, innen(m.y, q), m.z),
                    // (out of its mouth, slanting)
                    None if self.grund(s, m.x, m.z) < m.y => {
                        self.drin = false;
                        m
                    }
                    None => Vec3::new(self.ort.x, innen(self.ort.y + weg.y, r), self.ort.z),
                };
            }
            _ => {
                n.y = g + nah;
                self.v.y = self.v.y.max(0.0);
                self.ort = n;
                self.drin = false;
            }
        }
    }

    /// town: along what is solid
    fn in_der_stadt(&mut self, s: &Spiel, weg: Vec3) {
        let (welt, filter, leib) = (s.sim.world(), Filter::mask(EBENE_WELT), Shape::sphere(LEIB));
        let mut rest = Vec3::new(weg.x, 0.0, weg.z);
        for _ in 0..4 {
            let l = rest.length();
            if l < 1e-9 {
                break;
            }
            match welt.cast(&leib, &Iso::at(self.ort), rest, &filter) {
                // (in something already: out of it)
                Some((_, h)) if h.depth <= 0.0 => {
                    let f = clamp(h.fraction - 0.01 / l, 0.0, 1.0);
                    self.ort = self.ort + rest * f;
                    let gegen = |v: Vec3| v - h.normal * v.dot(h.normal).min(0.0);
                    rest = gegen(rest * (1.0 - f));
                    self.v = gegen(self.v);
                }
                _ => {
                    self.ort = self.ort + rest;
                    break;
                }
            }
        }
        // ---- up is always free, down is not
        let mut y = self.ort.y + weg.y;
        if weg.y < 0.0 {
            if let Some((_, h)) = welt.cast(&leib, &Iso::at(self.ort), Vec3::Y * weg.y, &filter).filter(|h| h.1.depth <= 0.0) {
                y = self.ort.y + (weg.y * h.fraction + 0.01).min(0.0);
                self.v.y = 0.0;
            }
        }
        let tief = self.pflaster(s, self.ort) + NAH - self.knapp;
        if y < tief {
            y = tief;
            self.v.y = self.v.y.max(0.0);
        }
        self.ort.y = y;
    }
}

// ---- the player to where it is

/// no steeper than this (its normal's height: 35 degrees), nothing over it as far up as this (m)
const EBEN: f64 = 0.819;
const HIMMEL: f64 = 60.0;
/// town: one of the people's ways no farther than this, seen from there, no higher or lower (m)
const WEG_NAH: f64 = 14.0;
const WEG_HOCH: f64 = 0.7;
/// how far it looks for a place (m)
const WEIT: f64 = 30_000.0;

/// town: whether one gets away from there on foot (houses are hollow, some yards shut, some roofs flat): in steps of a metre, up and down no
/// more than a step or a steep path, to where its people walk or, on the level, so far (m); after so many places he does not
const HINAUF: f64 = 0.7;
const HINAB: f64 = 0.9;
const FORT: f64 = 40.0;
const SCHRITTE: usize = 3000;
/// town: ground no higher than this over the land (m); what is higher is a roof or a wall
const EBENERDIG: f64 = 0.6;

/// town: the places the people walk; where one has looked already and found no way out (a metre's squares, their height)
#[derive(Default)]
struct Wege {
    punkte: Vec<Vec3>,
    zu: BTreeSet<(i32, i32, i32)>,
}

impl Spiel {
    /// why the player cannot be fetched now (None: he can)
    pub fn teleport_grund(&self) -> Option<&'static str> {
        let in_der_luft = |k: usize| self.gefecht.as_ref().and_then(|g| g.panzer.get(k)).is_some_and(|p| p.flug.as_ref().is_some_and(|f| f.luft));
        if self.im_film() {
            return Some("Erst die Szene zu Ende sehen.");
        }
        if self.gespraech.is_some() {
            return Some("Erst das Gespräch beenden.");
        }
        if self.am_werk() {
            return Some("Erst von der Werkbank aufstehen.");
        }
        if self.in_schicht() {
            return Some("Erst die Schicht beenden.");
        }
        if self.karte.as_ref().and_then(|k| k.bahn.as_ref()).is_some_and(|b| b.fahrt.is_some()) {
            return Some("Erst mit dem Zug ankommen.");
        }
        // (under a parachute, in a plane in the air, in the hold or the cabin of one)
        let mein = self.panzer().filter(|_| self.modus == Modus::ImPanzer);
        let fliegt = self.schirm.is_some()
            || mein.is_some_and(|p| in_der_luft(p.nr) || p.fracht.is_some_and(|f| in_der_luft(f.0)))
            || self.modus == Modus::ZuFuss && self.gefecht.as_ref().is_some_and(|g| g.panzer.iter().any(|p| in_der_luft(p.nr) && !p.deck.is_empty() && (p.lage(&self.sim).pos - self.figur.position).length() < 40.0));
        fliegt.then_some("Erst landen.")
    }

    /// the player on his feet on the ground under the camera, else on the nearest that is free: dry, not steep, under the sky, nothing in his
    /// way.  What he sat in stays where it is.  false: he stays where he was
    pub fn teleport(&mut self, k: &Kamera) -> bool {
        if self.teleport_grund().is_some() {
            return false;
        }
        let Some(ort) = self.landeplatz(k) else { return false };
        // ---- what he leaves behind stands
        self.drohne_loslassen();
        self.drohnen.arbeit = None;
        self.kiste_abstellen(true);
        match self.modus {
            Modus::ZuFuss => {}
            Modus::ImAuto => {
                self.sim.set_vehicle_input(self.wagen.fahrzeug, VehicleInput { throttle: 0.0, brake: 1.0, steer: 0.0, gear: 0, handbrake: 1.0 });
                self.sim.set_velocity(self.wagen.koerper, Vec3::ZERO, Vec3::ZERO);
            }
            Modus::ImPanzer => {
                if let Some(g) = self.gefecht.as_ref() {
                    for p in [Some(g.mein), g.am_haken(g.mein)].into_iter().flatten().filter_map(|i| g.panzer.get(i)) {
                        self.sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
                    }
                }
            }
        }
        // ---- he stands there and looks where the camera looked
        self.haltung_zuruecksetzen();
        self.schwimmer = Default::default();
        self.figur = CharacterState::new(ort);
        self.luft = 0;
        self.gier = k.gier;
        self.hinweis = None;
        self.zu_fuss();
        true
    }

    /// where he would stand
    pub fn landeplatz(&mut self, k: &Kamera) -> Option<Vec3> {
        let mut wege = Wege::default();
        if let Raum::Stadt(_) = k.raum {
            let netz = match self.leben.as_ref().map(|l| l.passanten.netz.clone()) {
                Some(n) => n,
                None => alloc::sync::Arc::new(crate::wege::Netz::eingebaut(&self.orte.gelaende).ok()?),
            };
            wege.punkte.extend(netz.punkte.iter().map(|p| self.orte.gelaende.welt(p.ort)));
            // (and up at the castle, before its gate: whether one gets into its yard its doors say)
            wege.punkte.extend(self.schloss.iter().flat_map(|s| ["schloss_tor", "treppe_unten", "vorhof"].into_iter().filter_map(|n| Some(s.daten.ort(n)?.ort))));
        }
        // ---- rings around the place under it, the nearest first
        let (mut r, mut ring) = (0.0, 0u32);
        while r < WEIT {
            let zahl = if ring == 0 { 1 } else { (6 + 2 * ring).min(24) };
            for i in 0..zahl {
                let (s, c) = sincos(core::f64::consts::TAU * (i as f64 + 0.37 * ring as f64) / zahl as f64);
                let (x, z) = (k.ort.x + r * s, k.ort.z + r * c);
                let ort = match k.raum {
                    Raum::Stadt(grenze) => self.platz_in_der_stadt(k, grenze, &mut wege, x, z),
                    _ => self.platz_im_land(k, x, z),
                };
                if ort.is_some() {
                    return ort;
                }
            }
            if matches!(k.raum, Raum::Stadt(_)) && r > 500.0 {
                break;
            }
            ring += 1;
            r = if ring < 4 { 0.8 * ring as f64 } else { r * 1.27 };
        }
        // ---- town: the nearest way of its people
        let Raum::Stadt([x0, z0, x1, z1]) = k.raum else { return None };
        let d = |p: &Vec3| (p.x - k.ort.x) * (p.x - k.ort.x) + (p.z - k.ort.z) * (p.z - k.ort.z);
        wege.punkte.iter().filter(|p| p.x > x0 + 2.0 && p.x < x1 - 2.0 && p.z > z0 + 2.0 && p.z < z1 - 2.0).min_by(|a, b| d(a).total_cmp(&d(b))).map(|p| *p + Vec3::Y * 0.02)
    }

    /// the feet of somebody who stands on that surface, when nothing is in his way
    fn steht(&self, punkt: Vec3, normal: Vec3) -> Option<Vec3> {
        if normal.y < EBEN {
            return None;
        }
        // (the capsule's round end on a slope)
        let fuss = punkt + Vec3::Y * (0.28 * (1.0 / normal.y - 1.0) + 0.02);
        // (and room over his head: nobody is put under a shelf that just clears it)
        let mut im = Vec::new();
        for y in [0.0, 0.35] {
            self.sim.world().overlap(&self.ctl.capsule(false), &self.ctl.capsule_iso(&CharacterState::new(fuss + Vec3::Y * y)), &Filter::mask(IM_WEG), &mut im);
        }
        im.is_empty().then_some(fuss)
    }

    /// training area, region
    fn platz_im_land(&mut self, k: &Kamera, x: f64, z: f64) -> Option<Vec3> {
        let karte = self.karte.as_ref()?;
        let innen = match k.raum {
            Raum::Land(_) => im_land(x, z, LANDRAND + 5.0),
            _ => (x - platz(x)).abs().max(z.abs()) < HALB - 12.0,
        };
        if !innen {
            return None;
        }
        // ---- in a tunnel: on its floor
        let rohr = k.raum.roehre(x, z).filter(|_| k.drin);
        if k.drin && rohr.is_none() {
            return None;
        }
        // (a region: rubble and craters are in it, land_boden/schaden.rs)
        let h = |x: f64, z: f64| karte.hoehe(x, z);
        let g = rohr.map_or_else(|| h(x, z), |r| r.0);
        // ---- what the land's heights say already: water, a slope, a roof (a bridge over it is asked its body)
        let deck = rohr.is_none().then(|| self.deck(k, x, z)).flatten().filter(|y| *y < k.ort.y + 0.5);
        if rohr.is_none() && deck.is_none() {
            const UM: [[f64; 2]; 5] = [[0.0, 0.0], [0.7, 0.0], [-0.7, 0.0], [0.0, 0.7], [0.0, -0.7]];
            if UM.iter().any(|u| karte.gelaende.spiegel(x + u[0], z + u[1]).is_some_and(|w| w > h(x + u[0], z + u[1]) - 0.02)) {
                return None;
            }
            let (a, b) = ((h(x + 0.7, z) - h(x - 0.7, z)) / 1.4, (h(x, z + 0.7) - h(x, z - 0.7)) / 1.4);
            if a * a + b * b > 0.5 {
                return None;
            }
            if let Raum::Land(l) = k.raum
                && !auf_karte(x, z)
                // (a building whose roof is gone: whether there is room between what is left its bodies say)
                && karte.land_boden.as_ref().map_or_else(|| l.0.dach(x as f32, z as f32) > 0.0, |b| b.bedacht(x, z))
            {
                return None;
            }
        }
        // ---- the ground there must be solid now
        if let Some(mut b) = self.karte.as_mut().and_then(|k| k.land_boden.take()) {
            b.tick(&mut self.sim, &[Bedarf { ort: Vec3::new(x, g, z), weg: Vec3::ZERO, weit: 6.0, eng: 6.0 }]);
            if let Some(k) = self.karte.as_mut() {
                k.land_boden = Some(b);
            }
        }
        // (from the camera down: under a bridge it is under it; a mountain may be higher than the camera)
        let filter = Filter::mask(EBENE_WELT);
        let oben = match (rohr, deck) {
            (Some(r), _) => r.0 + 2.2,
            (None, Some(y)) => y + 2.2,
            _ if k.ort.y > g => (k.ort.y + 0.3).min(g + HIMMEL),
            _ => g + HIMMEL,
        };
        let (_, t) = self.sim.world().ray_cast(Vec3::new(x, oben, z), -Vec3::Y, oben - g + 3.0, &filter)?;
        if (t.point.y - deck.unwrap_or(g)).abs() > 0.5 {
            return None;
        }
        let fuss = self.steht(t.point, t.normal)?;
        // (under the sky, so in no hall and under no bridge; in a tunnel there is none, and over a bridge's deck may be its truss)
        let frei = rohr.is_some() || deck.is_some() || self.sim.world().ray_cast(fuss + Vec3::Y, Vec3::Y, HIMMEL, &filter).is_none();
        frei.then_some(fuss)
    }

    /// region: the surface of a bridge over a place, well inside its parapets and not over its gap
    fn deck(&self, k: &Kamera, x: f64, z: f64) -> Option<f64> {
        let Raum::Land(_) = k.raum else { return None };
        let b = self.karte.as_ref()?.land_boden.as_ref()?;
        b.korb.bruecken.iter().enumerate().filter_map(|(nr, q)| {
            let halb = q.halb - 0.9;
            let mut s = 0.0f32;
            for w in q.linie.windows(2) {
                let (a, e) = (w[0].0, w[1].0);
                let lang = sqrt(((e.0 - a.0) * (e.0 - a.0) + (e.1 - a.1) * (e.1 - a.1)) as f64) as f32;
                if (x as f32 - a.0).abs() < lang + 20.0 && (z as f32 - a.1).abs() < lang + 20.0 {
                    let l = landstrich::lot(x as f32, z as f32, a.0, a.1, e.0, e.1);
                    let hier = s + lang * l[1];
                    let weg = [q.luecke, b.gesprengt.get(&(nr as u32)).copied()].into_iter().flatten().any(|g| hier > g[0] - 1.5 && hier < g[1] + 1.5);
                    if halb > 0.0 && l[0] < halb * halb && !weg {
                        return Some((w[0].1 + (w[1].1 - w[0].1) * l[1]) as f64);
                    }
                }
                s += lang;
            }
            None
        }).max_by(f64::total_cmp)
    }

    /// town: a street, a square, a way, open land; in the workshop its floor
    fn platz_in_der_stadt(&self, k: &Kamera, [x0, z0, x1, z1]: [f64; 4], wege: &mut Wege, x: f64, z: f64) -> Option<Vec3> {
        if !(x > x0 + 2.0 && x < x1 - 2.0 && z > z0 + 2.0 && z < z1 - 2.0) {
            return None;
        }
        let (welt, filter) = (self.sim.world(), Filter::mask(EBENE_WELT));
        let w = &self.orte.werkstatt;
        // (as high over the land there as the camera is over its own, where the land rises)
        let land = self.orte.gelaende.hoehe(x, z);
        let oben = k.ort.y + 0.3 + (land - self.orte.gelaende.hoehe(k.ort.x, k.ort.z)).max(0.0);
        let mut alle = Vec::new();
        welt.ray_cast_all(Vec3::new(x, oben, z), -Vec3::Y, (oben - land).max(0.0) + 5.0, &filter, &mut alle);
        alle.iter().find_map(|(_, t)| {
            let fuss = self.steht(t.point, t.normal)?;
            if w.im_raum(k.ort) {
                return w.im_raum(fuss + Vec3::Y * 0.5).then_some(fuss);
            }
            let auge = fuss + Vec3::Y * 1.2;
            if fuss.y < self.orte.gelaende.wasser(z) + 0.1 || welt.ray_cast(auge, Vec3::Y, HIMMEL, &filter).is_some() {
                return None;
            }
            // (he sees one of the people's ways before him)
            let sieht = wege.punkte.iter().filter(|p| (p.x - x).abs() < WEG_NAH && (p.z - z).abs() < WEG_NAH && (p.y - fuss.y).abs() < WEG_HOCH).any(|p| {
                let d = *p + Vec3::Y * 1.2 - auge;
                let l = d.length();
                l < 0.3 || l < WEG_NAH && welt.cast(&Shape::sphere(0.25), &Iso::at(auge), d, &filter).is_none()
            });
            (sieht || self.kommt_weg(wege, t.point)).then_some(fuss)
        })
    }

    /// town: from that place on foot to one of the people's ways, or far enough over level ground
    fn kommt_weg(&self, wege: &mut Wege, von: Vec3) -> bool {
        let (welt, filter) = (self.sim.world(), Filter::mask(EBENE_WELT | EBENE_TUER));
        let leib = Shape::capsule(0.35, 0.26);
        let rund = |v: f64| if v < 0.0 { (v - 0.5) as i32 } else { (v + 0.5) as i32 };
        let feld = |p: Vec3| (rund(p.x), rund(p.z), rund(p.y));
        let flach = |a: Vec3, b: Vec3| sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z));
        let nah: Vec<Vec3> = wege.punkte.iter().copied().filter(|p| flach(*p, von) < 2.0 * FORT).collect();
        // (the most promising place first: towards a way when there is one near, else away from the start)
        let wert = |p: Vec3| {
            let d = nah.iter().map(|q| flach(*q, p)).fold(f64::MAX, f64::min);
            (if d < f64::MAX { 4000.0 - 10.0 * d } else { 10.0 * flach(p, von) }).max(0.0) as u32
        };
        let mut orte = alloc::vec![von];
        let mut offen: BinaryHeap<(u32, usize)> = BinaryHeap::new();
        let mut gesehen: BTreeSet<(i32, i32, i32)> = BTreeSet::new();
        offen.push((wert(von), 0));
        gesehen.insert(feld(von));
        let mut weg = false;
        while let Some((_, i)) = offen.pop() {
            let p = orte[i];
            if wege.zu.contains(&feld(p)) {
                break;
            }
            if self.orte.gelaende.ueber(von) < EBENERDIG && flach(p, von) > FORT || nah.iter().any(|q| flach(*q, p) < 1.5 && (q.y - p.y).abs() < WEG_HOCH) {
                weg = true;
                break;
            }
            if orte.len() > SCHRITTE {
                break;
            }
            for (dx, dz) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (-0.7, -0.7), (0.7, -0.7)] {
                let oben = p + Vec3::new(dx, HINAUF + 0.05, dz);
                let Some((_, t)) = welt.ray_cast(oben, -Vec3::Y, HINAUF + HINAB, &filter).filter(|t| t.1.normal.y > 0.77) else { continue };
                let q = t.point;
                if gesehen.contains(&feld(q)) || welt.cast(&leib, &Iso::at(p + Vec3::Y), q - p, &filter).is_some() {
                    continue;
                }
                gesehen.insert(feld(q));
                offen.push((wert(q), orte.len()));
                orte.push(q);
            }
        }
        if !weg {
            wege.zu.append(&mut gesehen);
        }
        weg
    }
}
