// flug -- (Munster) a helicopter in the air: a vehicle of panzer.rs whose weight a rotor carries
//
//   Flug          its state: the rotor, whether it flies, the height it holds, the sight in its nose, how hard it last met something
//   fliegen       before the physics' step: what the pilot wants becomes a lean and a thrust
//   zielen_luft   the sight and the gun under the nose, which follows it as far as it can
//   angekommen    after the step: what it ran into
//
// How it flies.  The keys ask for a speed, not for a lean: forward and back (W S), round to the left and right (A D), up (space), down
// (shift).  The helicopter leans as far as it has to for that and no farther, banks into a turn at speed, and without a key it comes to a
// stand in the air and keeps its height.  It lands where it sinks to the ground: the nearer that is the slower it sinks.  Nothing is
// moved by hand: thrust goes along its own mast, so it slides, swings and needs its way to stop.
//
// What breaks.  The motor or the gearbox: the rotor turns on by the air from below, it goes down fast; whoever asks for "up" shortly
// before the ground catches it once.  The tail rotor: it turns round itself, less at speed (one with two rotors above each other has
// none and does not care).  The rotor: it falls.  Blades that touch a wall break.

use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Filter, Iso, Quat, Simulation, Vec3};

use crate::bauart::{Bauart, Teil};
use crate::beschuss::Ziel;
use crate::panzer::{dreh, einheit, hin, im_rumpf, Befehl, Hand, Panzer, Platz, Schaden, VORN};
use crate::spiel::DT;
use crate::welt::{EBENE_TUER, EBENE_WELT};

const G: f64 = 9.81;
/// it does not climb higher above the ground (m)
pub const DECKE: f64 = 350.0;
/// a landing as hard as this (m/s at once) does no harm, every m/s more costs so much of it
const HART: f64 = 4.5;
const SCHADEN: f64 = 0.13;
/// the rotor needs so long to run up (s)
const HOCHLAUF: f64 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Flug {
    /// the rotor: the share of its speed, its angle
    pub dreht: f64,
    pub winkel: f64,
    /// it flies; how high above what is below
    pub luft: bool,
    pub ueber: f64,
    /// the height it holds
    pub hoehe: Option<f64>,
    /// how fast it turns because the pilot wants it, because the tail rotor is gone
    kurve: f64,
    kreisel: f64,
    /// what the rotor has left once the motor is gone: 1 .. 0
    pub energie: f64,
    /// the sight in the hull: to the left, up; where it looks in the world
    pub visier: [f64; 2],
    halten: Option<Vec3>,
    visier_tempo: [f64; 2],
    /// the gun points where the sight looks
    pub folgt: bool,
    /// how hard it met something in the last tenth of a second (m/s), its speed before that step, whether a blade touches something
    pub aufprall: f64,
    pub(crate) vorher: Vec3,
    pub streift: bool,
    /// the farthest it may fly: the middle, the radius (Munster ends somewhere)
    pub grenze: Option<(Vec3, f64)>,
    /// it has wings (jet.rs)
    pub jet: Option<alloc::boxed::Box<crate::jet::Jet>>,
}

impl Flug {
    /// the sight there at once, at rest
    pub fn richten(&mut self, visier: [f64; 2]) {
        (self.visier, self.visier_tempo, self.halten) = (visier, [0.0; 2], None);
    }

    pub fn neu() -> Flug {
        Flug {
            dreht: 0.0,
            winkel: 0.4,
            luft: false,
            ueber: 0.0,
            hoehe: None,
            kurve: 0.0,
            kreisel: 0.0,
            energie: 1.0,
            visier: [0.0; 2],
            halten: None,
            visier_tempo: [0.0; 2],
            folgt: true,
            aufprall: 0.0,
            vorher: Vec3::ZERO,
            streift: false,
            grenze: None,
            jet: None,
        }
    }

    /// it flies already, its rotor at its speed
    pub fn in_der_luft(&mut self) {
        (self.luft, self.dreht, self.ueber) = (true, 1.0, 38.0);
    }

    /// after the physics' step: a speed lost at once is what it ran into
    pub fn angekommen(&mut self, v: Vec3, l: &Iso, schaden: &mut Schaden, b: &Bauart) {
        // (its springs take a blow in a few steps: what it lost in the last tenth of a second counts)
        let d = ((v - self.vorher).length() - 0.4).max(0.0);
        let alt = self.aufprall;
        self.aufprall = if 0.82 * alt + d > 0.1 { 0.82 * alt + d } else { 0.0 };
        self.vorher = v;
        let k = SCHADEN * (self.aufprall.max(HART) - alt.max(HART)).max(0.0);
        if schaden.ende.is_some() || k <= 0.0 {
            return;
        }
        schaden.struktur = (schaden.struktur - k).max(0.0);
        // (on its side, the rotor turning: the blades hit the ground)
        if l.rot.rotate(Vec3::Y).y < 0.45 && self.dreht > 0.4 {
            schaden.struktur = 0.0;
        }
        for (m, t) in b.module.iter().zip(schaden.teile.iter_mut()) {
            if matches!(m.teil, Teil::Optik | Teil::Geschuetz) {
                *t = (*t - 0.8 * k).max(0.0);
            }
        }
    }
}

impl Panzer {
    /// dropped by parachute, this fast as its platform met the ground: that takes as much as a pilot's landing gear, the rest is a blow as any
    pub(crate) fn hart_gelandet(&mut self, tempo: f64) {
        let k = SCHADEN * (tempo - 2.0 * HART).max(0.0);
        self.schaden.struktur = (self.schaden.struktur - k).max(0.0);
        for (m, t) in self.bau.module.iter().zip(self.schaden.teile.iter_mut()) {
            if matches!(m.teil, Teil::Optik | Teil::Geschuetz) {
                *t = (*t - 0.8 * k).max(0.0);
            }
        }
    }

    /// its heading (as everywhere: -Z at 0)
    pub fn kurs(&self, sim: &Simulation) -> f64 {
        let r = self.lage(sim).rot.rotate(VORN);
        atan2(-r.x, -r.z)
    }

    /// it can stay in the air
    pub fn traegt(&self) -> bool {
        !self.zerstoert() && !self.wasser.abgesoffen && self.teil(|t| matches!(t, Teil::Motor | Teil::Getriebe | Teil::Rotor)) > 0.0
    }

    /// where the sight in the nose looks
    pub fn visier_richtung(&self, l: &Iso) -> Vec3 {
        let w = self.flug.as_ref().map_or([self.turm, self.rohr], |f| f.visier);
        l.rot.rotate(dreh(w).rotate(VORN))
    }

    /// the view that aims: the seat's, outside the camera's behind it
    pub fn zielblick(&self, sim: &Simulation) -> Option<game::View> {
        self.ansicht(sim).or(self.auge)
    }

    /// (a region) a wreck that a house's wall pressed through the ground: below it nothing held it, and it fell for good.  It comes up again, a hand a step
    pub(crate) fn wrack_heben(&mut self, sim: &mut Simulation, l: &Iso) {
        let Some(land) = self.land.filter(|_| self.unten.is_none() && self.zerstoert()) else { return };
        let Some(tief) = crate::land_boden::verschuettet(land, l.transform_point(self.bau.mitte) + Vec3::new(0.0, self.mulde, 0.0)) else { return };
        let (Some(i), Some((v, om))) = (sim.iso(self.koerper), sim.velocity(self.koerper)) else { return };
        sim.set_iso(self.koerper, Iso::new(i.pos + Vec3::new(0.0, (tief + 0.1).min(0.3), 0.0), i.rot));
        sim.set_velocity(self.koerper, Vec3::new(v.x, v.y.max(0.0), v.z), om);
    }

    /// the thrust of the rotor for what the pilot wants.  `b`: None: nobody flies it
    pub(crate) fn fliegen(&mut self, sim: &mut Simulation, b: Option<&Befehl>, l: &Iso) {
        if self.jet().is_some() {
            return self.jet_fliegen(sim, b, l);
        }
        let bau = self.bau.clone();
        let (w, Some(teile)) = (bau.w, bau.luft.as_ref()) else { return };
        let Some((v, om)) = sim.velocity(self.koerper) else { return };
        let tot = self.zerstoert() || self.wasser.abgesoffen;
        // (over water its surface is what is below)
        let wasser = self.wasser.spiegel;
        let motor = self.teil(|t| t == Teil::Motor).min(self.teil(|t| t == Teil::Getriebe));
        let rotor = self.teil(|t| t == Teil::Rotor);
        let heck = self.teil(|t| t == Teil::Heckrotor) > 0.0 || teile.heckrotor.is_none();
        let Some(f) = self.flug.as_mut() else { return };
        // (before this step's thrust; gravity is the step's own)
        let zieht = motor > 0.0 && rotor > 0.0 && !tot;
        let laeuft = b.is_some() && zieht;
        // ---- the rotor
        let soll = if laeuft { 1.0 } else if f.luft && rotor > 0.0 { 0.74 } else { 0.0 };
        f.dreht = hin(f.dreht, soll, DT / if soll > f.dreht { HOCHLAUF } else { 9.0 });
        f.winkel = game::camera::wrap_angle(f.winkel + teile.sinn * 29.0 * f.dreht * DT);
        // ---- what is below
        let filter = Filter::mask(EBENE_WELT | EBENE_TUER);
        let fuss = l.transform_point(Vec3::new(0.0, 0.6, 0.0));
        // (a region: high over it there is no body below, only the land's height)
        let frei = self.unten.map_or(600.0, |h| (fuss.y - 0.6 - h).min(600.0));
        f.ueber = sim.world().ray_cast(fuss, -Vec3::Y, 600.0, &filter).map_or(frei, |(_, h)| h.t - 0.6);
        f.ueber = wasser.map_or(f.ueber, |s| f.ueber.min(fuss.y - 0.6 - s));
        let hoch = b.map_or(0.0, |b| f64::from(u8::from(b.bremse)) - f64::from(u8::from(b.sinken)));
        if !f.luft {
            f.hoehe = None;
            f.energie = 1.0;
            (f.kurve, f.kreisel) = (0.0, 0.0);
            if !(laeuft && f.dreht > 0.93 && hoch > 0.0) {
                f.vorher = v - Vec3::new(0.0, G * DT, 0.0);
                return;
            }
            f.luft = true;
        } else if f.ueber < 0.22 && hoch <= 0.0 && v.length() < 2.0 && f.aufprall > 0.0 || f.ueber < 0.12 && hoch <= 0.0 && v.length() < 1.5 {
            f.luft = false;
            f.vorher = v - Vec3::new(0.0, G * DT, 0.0);
            return;
        }
        let up = l.rot.rotate(Vec3::Y);
        let vorn = l.rot.rotate(VORN);
        let vorn = einheit(Vec3::new(vorn.x, 0.0, vorn.z), VORN);
        let links = Vec3::Y.cross(vorn);
        // ---- the blades and the walls: a cushion before them, sparks and an end where they touch
        let nabe = l.transform_point(teile.rotor);
        let (mut weg, mut streift) = (Vec3::ZERO, 0.0f64);
        if f.dreht > 0.3 {
            for k in 0..8 {
                let (s, c) = sincos(f.winkel + k as f64 * core::f64::consts::FRAC_PI_4);
                let d = l.rot.rotate(Vec3::new(s, 0.0, c));
                let weit = teile.rotor_r + 2.5;
                if let Some((_, h)) = sim.world().ray_cast(nabe, d, weit, &filter) {
                    weg = weg - d * ((weit - h.t) / 2.5).min(2.0);
                    streift = streift.max(0.94 * teile.rotor_r - h.t);
                }
            }
        }
        f.streift = streift > 0.0;
        // ---- what is wanted
        let leer = Befehl::default();
        let b = b.unwrap_or(&leer);
        let matt = 0.55 + 0.45 * motor;
        let (v_vorn, v_links) = (v.dot(vorn), v.dot(links));
        let ziel = if !zieht { v_vorn * 0.9 } else if b.vor > 0.0 { b.vor.min(1.0) * w.vor * matt } else { b.vor.max(-1.0) * w.zurueck };
        let kurve = w.wenden.min(11.0 / v_vorn.abs().max(1.0));
        f.kurve = hin(f.kurve, -clamp(b.seite, -1.0, 1.0) * kurve, 2.2 * DT);
        // (without its tail rotor it turns against the main one, less the faster the tail is blown on)
        let schnell = sqrt(v_vorn * v_vorn + v_links * v_links);
        f.kreisel = if heck { 0.0 } else { hin(f.kreisel, -teile.sinn * 3.0 * (1.0 - schnell / 38.0).clamp(0.08, 1.0), 1.4 * DT) };
        let dreht = f.kreisel + if heck { f.kurve } else { 0.25 * f.kurve };
        let a_vorn = clamp((ziel - v_vorn) * 0.60, -1.15 * w.anzug, w.anzug);
        let a_links = clamp(-v_links * 0.85, -5.0, 5.0) + dreht.clamp(-1.0, 1.0) * v_vorn * if heck { 1.0 } else { 0.2 };
        let mut a = vorn * a_vorn + links * a_links + Vec3::new(weg.x, 0.0, weg.z) * 5.0;
        // (a soft wall where the map ends)
        if let Some((m, r)) = f.grenze {
            let d = Vec3::new(l.pos.x - m.x, 0.0, l.pos.z - m.z);
            let zu = d.length() - r;
            if zu > 0.0 {
                let d = d.normalize_or_zero();
                a = a - d * (a.dot(d).max(0.0) + (0.4 * zu + 1.2 * v.dot(d).max(0.0)).min(14.0));
            }
        }
        // (and where a region ends)
        if self.land.is_some() {
            let zu = crate::land_boden::hinaus(l.pos);
            if zu != [0.0; 2] {
                let halten = |a: f64, v: f64, zu: f64| if zu == 0.0 { a } else { let s = zu.signum(); a - s * ((a * s).max(0.0) + (0.4 * zu.abs() + 1.2 * (v * s).max(0.0)).min(14.0)) };
                (a.x, a.z) = (halten(a.x, v.x, zu[0]), halten(a.z, v.z, zu[1]));
            }
        }
        let al = a.length();
        let a = if al > 11.5 { a * (11.5 / al) } else { a };
        // ---- up and down
        let steigt = if zieht {
            if hoch != 0.0 || f.ueber > DECKE {
                f.hoehe = None;
                if f.ueber > DECKE { -4.0 } else if hoch > 0.0 { w.kraft * matt } else { -0.85 * w.kraft }
            } else {
                // (where it would come to a stop by itself)
                let h = *f.hoehe.get_or_insert(l.pos.y + v.y * (0.2 + v.y.abs() / 11.0));
                clamp((h - l.pos.y) * 1.2, -7.0, 7.0)
            }
        } else if hoch > 0.0 && f.energie > 0.0 && f.ueber < 40.0 {
            // (the flare: what the rotor still has, once)
            f.energie = (f.energie - DT / 2.6).max(0.0);
            -2.2
        } else {
            f.hoehe = None;
            -11.5
        };
        let steigt = if zieht { steigt.max(-(1.1 + 0.75 * f.ueber)) } else { steigt };
        let a_hoch = clamp((steigt - v.y) * 2.2, -6.5, 8.0);
        // ---- the lean it needs, the thrust along its mast
        let hin_up = einheit(Vec3::new(a.x, G + a_hoch.max(-3.0), a.z), Vec3::Y);
        let schub = clamp((G + a_hoch) / up.y.max(0.45), 0.0, 2.1 * G) * clamp(f.dreht * 1.35, 0.0, 1.0) * if rotor > 0.0 { 1.0 } else { 0.0 };
        let schub = if tot { schub * 0.35 } else { schub };
        let v_neu = v + up * (schub * DT) - v * (0.012 * DT);
        let folgt = if tot || rotor <= 0.0 {
            // (nobody holds it any more: it turns over slowly)
            om + (links * 0.5 + Vec3::Y * (2.6 * -teile.sinn) - om) * (0.8 * DT)
        } else {
            let q = up.cross(hin_up) * 4.2;
            let ql = q.length();
            let soll = if ql > 1.5 { q * (1.5 / ql) } else { q } + Vec3::Y * dreht;
            om + (soll - om) * (7.0 * DT)
        };
        f.vorher = v_neu - Vec3::new(0.0, G * DT, 0.0);
        sim.set_velocity(self.koerper, v_neu, folgt);
        if streift > 0.0 {
            for (m, t) in bau.module.iter().zip(self.schaden.teile.iter_mut()) {
                if m.teil == Teil::Rotor {
                    *t = (*t - DT * (0.5 + 1.2 * streift + 0.12 * schnell)).max(0.0);
                }
            }
        }
    }

    /// the sight and the gun: the gunner's keys turn the sight (it stays on its place in the world while the helicopter moves), the
    /// pilot's head and the camera outside lead it; the gun goes where it looks, as far as its mounting lets it
    pub(crate) fn zielen_luft(&mut self, sim: &Simulation, ziele: &[Ziel], hand: &Hand, l: &Iso) {
        // (an aircraft's gun is part of it)
        if let Some(f) = self.flug.as_mut().filter(|f| f.jet.is_some()) {
            (f.visier, f.folgt) = ([0.0; 2], true);
            (self.turm, self.rohr) = (0.0, 0.0);
            return;
        }
        let w = self.bau.w;
        let fein = self.fein();
        let blick = match hand {
            Hand::Spieler(_) if self.platz != Platz::Richtschuetze => self.zielblick(sim).map(|v| self.blickpunkt(sim, ziele, &v, crate::panzer::WEIT)),
            _ => None,
        };
        let drehkranz = l.transform_point(Vec3::new(self.bau.turm_x, self.bau.dach, self.bau.turm_z));
        // (the sight stands a few metres from the gun: near by the two do not look the same way)
        let punkt = match hand {
            Hand::Spieler(_) if blick.is_none() => self.zielblick(sim).map(|v| self.blickpunkt(sim, ziele, &v, crate::panzer::WEIT)),
            _ => None,
        };
        let zapfen = drehkranz + l.rot.rotate(Vec3::Y) * self.bau.zapfen[0];
        let Some(mut f) = self.flug.take() else { return };
        match hand {
            Hand::Niemand => f.visier = [hin(f.visier[0], 0.0, DT), hin(f.visier[1], 0.0, DT)],
            Hand::Besatzung(a) => {
                if let Some(r) = a.richten {
                    f.visier = r;
                }
            }
            Hand::Spieler(b) => match blick {
                Some(p) => f.visier = im_rumpf(l, einheit(p - drehkranz, VORN)),
                None => {
                    if let Some(d) = f.halten {
                        f.visier = im_rumpf(l, d);
                    }
                    // (the sight is light: it starts and stops at once)
                    let soll = [-clamp(b.seite, -1.0, 1.0) * 0.95 * fein, clamp(b.vor, -1.0, 1.0) * 0.70 * fein];
                    for k in 0..2 {
                        f.visier_tempo[k] = hin(f.visier_tempo[k], soll[k], 4.5 * fein * DT);
                        f.visier[k] += f.visier_tempo[k] * DT;
                    }
                    f.visier[0] = clamp(f.visier[0], -2.1, 2.1);
                    f.visier[1] = clamp(f.visier[1], -1.15, 0.45);
                }
            },
        }
        // (what it looks at stays in the middle: a direction of the world)
        f.halten = matches!(hand, Hand::Spieler(_)).then(|| l.rot.rotate(dreh(f.visier).rotate(VORN)));
        // ---- the gun
        let k = self.kranz();
        // (near the ground no lower than its muzzle stays out of the earth)
        let (hoch, lang) = ((self.bau.dach + self.bau.zapfen[0] + f.ueber.max(0.0) - 0.22).max(0.0), self.bau.muendung);
        let tief = if hoch < lang { w.rohr[0].max(-atan2(hoch, sqrt(lang * lang - hoch * hoch))) } else { w.rohr[0] };
        let ziel = punkt.map_or(f.visier, |p| im_rumpf(l, einheit(p - zapfen, VORN)));
        let [rechts, links] = self.bau.kanone_seiten();
        let soll = [clamp(ziel[0], rechts, links), clamp(ziel[1], tief, w.rohr[1])];
        self.turm = clamp(hin(self.turm, soll[0], w.turm_tempo * k * DT), rechts, links);
        self.rohr = if self.kanone_ganz() { hin(self.rohr, soll[1], w.rohr_tempo * k * DT) } else { hin(self.rohr, tief, 0.5 * DT) };
        f.folgt = (self.turm - ziel[0]).abs() < 0.035 && (self.rohr - ziel[1]).abs() < 0.035;
        self.flug = Some(f);
    }
}

/// where the pilot's eye is in the hull, its nose this far down (the sine).  The hull leans up to 37 degrees to gather speed, but from his seat
/// the windscreen ends 26 to 35 degrees above his eyes: the horizon would be behind the edge of the roof.  So he bends forward (and a little
/// down) with it, 16 cm at the most
pub fn pilotenauge(b: &Bauart, unten: f64) -> Vec3 {
    let Some(f) = b.luft.as_ref() else { return Vec3::ZERO };
    let vor = f.kopf_vor * clamp(unten, 0.0, 0.6);
    f.pilot + Vec3::new(0.0, -0.3 * vor, vor)
}

/// a rotor's turn about its own axis in the hull: its mast leans forward
pub fn rotor_iso(b: &Bauart, welcher: usize, winkel: f64) -> Iso {
    let Some(f) = b.luft.as_ref() else { return Iso::IDENTITY };
    let (ort, w) = match welcher {
        0 => (f.rotor, winkel),
        _ => (f.rotor_2.unwrap_or(f.rotor), -winkel + 0.5),
    };
    Iso::new(ort, Quat::from_axis_angle(Vec3::X, f.neigung).mul(Quat::from_axis_angle(Vec3::Y, w)))
}

/// the tail rotor turns faster, about x or an axle tilted from it
pub fn heckrotor_iso(b: &Bauart, winkel: f64) -> Option<Iso> {
    let f = b.luft.as_ref()?;
    Some(Iso::new(f.heckrotor?, Quat::from_axis_angle(Vec3::Z, -f.heckrotor_neigung).mul(Quat::from_axis_angle(Vec3::X, winkel * 5.0))))
}
