// anhaenger -- (Munster) what a lorry pulls: a trailer with wheels and a weight of its own on the pin behind it, and the gun that is one
// (content/fahrzeuge/FAHRZEUG.md, "Anhänger"); nothing here knows a certain vehicle: whose file names a HAKEN pulls, whose ANTRIEB is
// "gezogen" is pulled
//
//   Gezogen       what a trailer's file says of it (Bauart::gezogen): its eye, how far the two bend, where it stands besides on its wheels,
//                 how it travels, where its crew stands
//   Anhaenger     its state (Panzer::zug): travelling, ready or between the two, who pulls it, how fast its crew turns it, the crew
//   Kuppel        what the key for the hook would do now (the hint)
//   impl Panzer   its tick: from the way to the place and back, the crew's turning, its wheels on the ground
//   impl Gefecht  the pairs: hook on, let go, the brake, what is lost; the crews' walking about
//
// The eye hangs on the pin by a ball joint of lib/physics that bends as far as the file says: so it follows through a bend, jackknifes
// backwards, pushes and pulls the lorry with all its weight.  Hooking on: the crew lifts the eye over, held at a place that glides from where it
// was to the pin; nothing jumps.  Its wheels roll freely, with a little of the ground's resistance, and brake with the lorry's.  Alone it stands on
// them, braked, and on its legs (springs at the two points the file names); once it rests it is held there as the tanks are.
//
// The crew are figures in the picture, no bodies: they walk beside it, climb onto the lorry that pulls it, step aside for whatever drives there
// and run from a blast.  Nobody is ever hurt.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Filter, Iso, Joint, JointId, JointKind, Quat, Simulation, Vec3};

use crate::bauart::{Bauart, Bewegung, Gelenk, Nutzen};
use crate::daten::Daten;
use crate::gefecht::{Gefecht, Was};
use crate::panzer::{dreh, gelenk_iso, hin, Befehl, Hand, Panzer, Platz, GRAD, VORN};
use crate::spiel::DT;
use crate::umfeld::{Laut, LautArt};
use crate::welt::{EBENE_DECK, EBENE_TUER, EBENE_WELT};

/// what a trailer's file says of it (FAHRZEUG.md)
#[derive(Clone, Debug)]
pub struct Gezogen {
    /// the eye, how far the two bend against each other (radians), the share of its weight that rests on the hook
    pub oese: Vec3,
    pub knick: f64,
    pub last: f64,
    /// where it stands besides on its wheels: a joint and the point in its frame that comes to the ground
    pub stuetzen: Vec<(usize, Vec3)>,
    /// how the turret and the gun lie while it travels, how high the gun is while it goes about
    pub marsch: [f64; 2],
    pub schwenk: f64,
    /// the rear one of two cars (glied.rs): its eye is ahead of it, its tracks go with the front one's
    pub glied: bool,
    /// the crew: where each stands beside it (x, z), where he looks (to the left of ahead)
    pub stehen: Vec<([f64; 2], f64)>,
}

impl Gezogen {
    /// men carry it (a tripod, a mortar): it goes on no hook
    pub fn tragbar(&self) -> bool {
        self.oese.z > -2.0 && !self.glied
    }

    pub fn lesen(d: &Daten, gelenke: &[Gelenk]) -> Result<Gezogen, String> {
        let z = |n: &str| d.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("{n} fehlt oder ist keine Zahl"));
        let o = d.get("OESE").and_then(|v| v.zahlen::<3>()).ok_or("OESE: [x, y, z] erwartet")?;
        if d.get("ANTRIEB").and_then(|v| v.text()) == Some("glied") {
            return Ok(Gezogen { oese: Vec3::new(o[0], o[1], o[2]), knick: z("KNICK")? * GRAD, last: 0.0, stuetzen: Vec::new(), marsch: [0.0; 2], schwenk: 0.0, glied: true, stehen: Vec::new() });
        }
        let mut stuetzen = Vec::new();
        for s in d.get("STUETZEN").and_then(|v| v.liste()).ok_or("STUETZEN fehlt")? {
            let l = s.liste().unwrap_or(&[]);
            let q: Vec<f64> = l.iter().skip(1).filter_map(|v| v.zahl()).collect();
            let (Some(n), &[x, y, z]) = (l.first().and_then(|v| v.text()), q.as_slice()) else { return Err(String::from("STUETZEN: [Gelenk, x, y, z] erwartet")) };
            let k = gelenke.iter().position(|g| g.name == n).ok_or_else(|| format!("STUETZEN: das Gelenk {n} gibt es nicht"))?;
            stuetzen.push((k, Vec3::new(x, y, z)));
        }
        if stuetzen.is_empty() {
            return Err(String::from("STUETZEN: worauf steht er ohne Zugwagen?"));
        }
        let mut stehen = Vec::new();
        for s in d.get("STEHEN").and_then(|v| v.liste()).unwrap_or(&[]) {
            let [x, z, g] = s.zahlen::<3>().ok_or("STEHEN: [x, z, Grad] erwartet")?;
            stehen.push(([x, z], g * GRAD));
        }
        let sonst = |n: &str| d.get(n).and_then(|v| v.zahl()).unwrap_or(0.0) * GRAD;
        Ok(Gezogen { oese: Vec3::new(o[0], o[1], o[2]), knick: z("KNICK")? * GRAD, last: z("STUETZLAST")?, stuetzen, marsch: [sonst("MARSCH_TURM"), sonst("MARSCH_ROHR")], schwenk: sonst("SCHWENK_ROHR"), glied: false, stehen })
    }
}

/// how it stands
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stellung {
    /// its legs together, the barrel back over them: it can be pulled
    Fahrt,
    Wechselt,
    /// its legs spread, the barrel ahead: it can fire
    Feuer,
}

/// one of the crew: where he stands, where he looks (-Z at 0, as everywhere), how fast he walks, how far he has
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mann {
    pub ort: Vec3,
    pub gier: f64,
    pub tempo: f64,
    pub weg: f64,
    /// he sits on the lorry: nobody sees him
    pub fort: bool,
}

/// a trailer's state
#[derive(Clone, Debug)]
pub struct Anhaenger {
    pub stellung: Stellung,
    /// its crew is to make it ready; it was so from the beginning
    pub bereit: bool,
    pub von_anfang: bool,
    /// its legs lie on the ground
    pub fest: bool,
    /// who pulls it
    pub an: Option<usize>,
    gelenk: Option<JointId>,
    /// the eye on its way to the hook: where it was beside it (in the frame of who pulls), how much of that is left (1 .. 0)
    pub(crate) hebt_an: Option<(Vec3, f64)>,
    /// the rear one of two cars: how fast its tracks are to run (glied.rs)
    pub(crate) zieht: [f64; 2],
    /// how hard its wheels brake with the lorry's (m/s²)
    bremse: f64,
    /// the crew turns it (rad/s, to the left); it lifts the legs for that; the map's place lies beside its swing
    pub wende: f64,
    pub hebt: bool,
    daneben: bool,
    pub leute: Vec<Mann>,
    /// they run from something, so long still (s); the last thing that happened they know of
    schreck: f64,
    weiss: u32,
    /// steel on steel: the eye on the pin, off it
    klirrt: bool,
    /// where it stopped with something on it, where it stood as its sides went down
    pub(crate) steht: Option<Iso>,
}

impl Anhaenger {
    fn neu() -> Anhaenger {
        Anhaenger { stellung: Stellung::Fahrt, bereit: false, von_anfang: false, fest: false, an: None, gelenk: None, hebt_an: None, zieht: [0.0; 2], bremse: 0.0, wende: 0.0, hebt: false, daneben: false, leute: Vec::new(), schreck: 0.0, weiss: 0, klirrt: false, steht: None }
    }

    /// the eye is on the hook
    pub fn haengt(&self) -> bool {
        self.an.is_some() && self.hebt_an.is_none()
    }
}

/// what the key for the hook does now
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kuppel {
    /// so far is the eye from the hook still (m)
    Fern(f64),
    Anhaengen,
    Abhaengen,
}

/// so near the eye has to be to the hook: over the ground, in height (m); how fast the crew lifts it over (m/s)
const REICH: [f64; 2] = [1.3, 0.8];
const HEBEN: f64 = 0.9;
/// from here on the driver reads how far it still is
const SEHEN: f64 = 9.0;
/// what the soft ground holds back of a wheel that rolls, as a share of its weight; of one without air
const ROLLT: f64 = 0.022;
const PLATT: f64 = 0.16;
/// its grip, the brakes' share of it
const GRIFF: f64 = 0.80;
/// the barrel goes about (rad/s, rad/s²), up and down for that (rad/s)
const SCHWENKT: [f64; 2] = [42.0 * GRAD, 1.1];
const HEBT_ROHR: f64 = 16.0 * GRAD;
/// the crew's walk, their run (m/s)
const GEHT: f64 = 1.5;
const LAEUFT: f64 = 4.4;

fn wrap(w: f64) -> f64 {
    game::camera::wrap_angle(w)
}

fn flach(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

impl Panzer {
    /// a trailer put down at once: travelling on its small wheels, or ready
    pub fn hinstellen(&mut self, bereit: bool) {
        let b = self.bau.clone();
        let (Some(g), Some(z)) = (&b.gezogen, self.zug.as_mut()) else { return };
        (z.bereit, z.von_anfang, z.stellung, z.fest) = (bereit, bereit, if bereit { Stellung::Feuer } else { Stellung::Fahrt }, bereit);
        [self.turm, self.rohr] = if bereit { [0.0, g.schwenk] } else { g.marsch };
        for (k, x) in b.gelenke.iter().enumerate() {
            self.gelenke[k] = match x.nutzen {
                Nutzen::Spreizen if bereit => x.bis,
                Nutzen::Stuetzrad if !bereit => x.von,
                _ => x.ruhe,
            };
        }
        for &(k, p) in g.stuetzen.iter().filter(|s| bereit && b.gelenke[s.0].nutzen == Nutzen::Senken) {
            // (down to the ground as the model has it)
            let x = &b.gelenke[k];
            let (mut a, mut e) = (x.ruhe, x.bis);
            for _ in 0..24 {
                self.gelenke[k] = 0.5 * (a + e);
                if gelenk_iso(&b, &Iso::IDENTITY, self.turm, self.rohr, &self.gelenke, k).transform_point(p).y > 0.0 { a = self.gelenke[k] } else { e = self.gelenke[k] }
            }
        }
    }

    pub(crate) fn zug_neu(b: &Bauart) -> Option<Anhaenger> {
        b.gezogen.as_ref().map(|_| Anhaenger::neu())
    }

    /// its gun may be laid and loaded: every tank's always, a trailer's when it stands ready
    pub fn bereit(&self) -> bool {
        self.zug.as_ref().is_none_or(|z| z.stellung == Stellung::Feuer && z.bereit)
    }

    /// it may fire: ready, its legs on the ground
    pub fn steht_fest(&self) -> bool {
        self.zug.as_ref().is_none_or(|z| z.stellung == Stellung::Feuer && z.bereit && z.fest && z.wende == 0.0)
    }

    /// the key for it: ready, or fit to travel -> what the player is told
    pub fn stellung_wechseln(&mut self) -> Option<&'static str> {
        let z = self.zug.as_mut()?;
        if z.an.is_some() {
            return Some("Zum Feuern erst abhängen.");
        }
        z.bereit = !z.bereit;
        Some(if z.bereit { "In Stellung: Holme auseinander, Rohr nach vorn." } else { "Fahrbereit machen: Rohr nach hinten, Holme zusammen." })
    }

    /// before the physics' step: its crew makes it ready or fit to travel, turns the whole of it
    pub(crate) fn stellung_tick(&mut self, sim: &Simulation, hand: &Hand, l: &Iso) {
        let b = self.bau.clone();
        if b.nachlaeufer() {
            return;
        }
        let (Some(g), Some(mut z)) = (&b.gezogen, self.zug.take()) else { return };
        if matches!(hand, Hand::Besatzung(_)) && z.an.is_none() && !b.lastanhaenger() {
            z.bereit = true;
        }
        let bereit = z.bereit;
        let vorher = z.stellung;
        // ---- whoever wants it turned: with A and D beside it, on the map when the place lies beside its swing
        let mut will = match hand {
            Hand::Spieler(b) if self.platz != Platz::Richtschuetze => -clamp(b.seite, -1.0, 1.0),
            _ => 0.0,
        };
        z.daneben &= self.feuerleit.is_some();
        if let Some(p) = self.feuerleit {
            let q = self.bogen(l, p).0[0];
            z.daneben = q.abs() > if z.daneben { 0.3 } else { 0.98 } * b.w.schwenk;
            will = if z.daneben { clamp(q / (8.0 * GRAD), -1.0, 1.0) } else { 0.0 };
        }
        if z.an.is_some() || b.w.wenden == 0.0 || z.stellung == Stellung::Wechselt || bereit != (z.stellung == Stellung::Feuer) {
            will = 0.0;
        }
        z.hebt = will != 0.0 || z.wende != 0.0;
        let oben = b.gelenke.iter().zip(&self.gelenke).all(|(x, w)| x.nutzen != Nutzen::Senken || (w - x.ruhe).abs() < 0.4 * GRAD);
        z.wende = hin(z.wende, if oben { will * b.w.wenden } else { 0.0 }, 0.35 * DT);
        // ---- the barrel: up, about, down again
        let mut fertig = true;
        if !(bereit && z.stellung == Stellung::Feuer) {
            let d = wrap(if bereit { 0.0 } else { g.marsch[0] } - self.turm);
            let da = d.abs() < 1e-4;
            let zu = b.gelenke.iter().zip(&self.gelenke).all(|(x, w)| !matches!(x.nutzen, Nutzen::Spreizen | Nutzen::Senken) || *w == x.ruhe);
            let hoch = if da && !bereit && zu { g.marsch[1] } else if da && bereit { self.rohr.max(g.schwenk) } else { g.schwenk };
            self.rohr = hin(self.rohr, hoch, HEBT_ROHR * DT);
            let frei = self.rohr >= g.schwenk - 1e-3;
            let soll = if frei { d.signum() * (sqrt(1.7 * SCHWENKT[1] * d.abs()) - 0.5 * SCHWENKT[1] * DT).clamp(0.02, SCHWENKT[0]) } else { 0.0 };
            self.turm_tempo = if soll.abs() < self.turm_tempo.abs() { soll } else { hin(self.turm_tempo, soll, SCHWENKT[1] * DT) };
            self.turm = if frei && d.abs() <= (self.turm_tempo * DT).abs().max(1e-4) {
                self.turm_tempo = 0.0;
                wrap(self.turm + d)
            } else {
                wrap(self.turm + self.turm_tempo * DT)
            };
            self.rohr_tempo = 0.0;
            fertig = da && (self.rohr - hoch).abs() < 1e-6 && (bereit || zu);
        }
        // ---- the legs, the small wheels, what stands beside it
        let gestellt = |p: &Panzer, art: Nutzen, f: &dyn Fn(&Gelenk) -> f64| b.gelenke.iter().zip(&p.gelenke).all(|(x, w)| x.nutzen != art || *w == f(x));
        let auseinander = b.gelenke.iter().zip(&self.gelenke).all(|(x, w)| x.nutzen != Nutzen::Spreizen || x.art == Bewegung::Schub || *w == x.bis);
        let eingezogen = gestellt(self, Nutzen::Senken, &|x| x.ruhe);
        let vorn = self.turm.abs() < 1e-4 || z.stellung == Stellung::Feuer;
        let mut unten = true;
        for (k, x) in b.gelenke.iter().enumerate() {
            let soll = match x.nutzen {
                // (what comes out of the ground comes last and goes first)
                Nutzen::Spreizen if x.art == Bewegung::Schub => if bereit && vorn && auseinander { x.bis } else { x.ruhe },
                Nutzen::Spreizen => if bereit { x.bis } else if eingezogen { x.ruhe } else { self.gelenke[k] },
                Nutzen::Stuetzrad => if z.an.is_none() && !bereit { x.von } else { x.ruhe },
                Nutzen::Senken => {
                    let p = g.stuetzen.iter().find(|s| s.0 == k).map(|s| s.1);
                    if !(bereit && auseinander) || z.hebt {
                        unten = false;
                        x.ruhe
                    } else if let Some(p) = p {
                        // (down until its end touches the ground)
                        let i = gelenk_iso(&b, l, self.turm, self.rohr, &self.gelenke, k);
                        let q = i.transform_point(p);
                        let luft = sim.world().ray_cast(q + Vec3::new(0.0, 1.0, 0.0), -Vec3::Y, 2.6, &Filter::mask(EBENE_WELT)).map_or(1.0, |(_, h)| h.t - 1.0);
                        let w = clamp(self.gelenke[k] + luft / p.length().max(0.5), x.ruhe, x.bis);
                        unten &= luft.abs() < 0.03 || (w - self.gelenke[k]).abs() < 1e-6;
                        w
                    } else {
                        x.ruhe
                    }
                }
                _ => continue,
            };
            self.gelenke[k] = hin(self.gelenke[k], soll, x.tempo * DT);
            if !matches!(x.nutzen, Nutzen::Senken | Nutzen::Stuetzrad) {
                fertig &= self.gelenke[k] == soll;
            }
        }
        let fest = unten && z.stellung == Stellung::Feuer;
        let klirrt = core::mem::take(&mut z.klirrt) || fest && !z.fest;
        z.fest = fest;
        z.stellung = match (bereit, fertig) {
            (true, true) if unten || z.stellung == Stellung::Feuer => Stellung::Feuer,
            (false, true) if eingezogen => Stellung::Fahrt,
            _ => Stellung::Wechselt,
        };
        if vorher != z.stellung || klirrt {
            self.laute.push(Laut { art: LautArt::Gurt, ort: l.pos });
        }
        if z.stellung != Stellung::Feuer || !bereit {
            self.feuerleit = None;
        }
        self.zug = Some(z);
    }

    /// its wheels on the ground, its legs where they stand, the crew's hands on it
    pub(crate) fn rollen(&mut self, sim: &mut Simulation, l: &Iso) {
        let _zeit = crate::uhren::messe(crate::uhren::Uhr::Anhaenger);
        let b = self.bau.clone();
        let (Some(g), Some(z)) = (&b.gezogen, self.zug.as_mut()) else { return };
        // (on a recovery vehicle's rope it rolls too, unless its legs are down)
        let frei = z.an.is_some() || self.geschleppt && z.stellung == Stellung::Fahrt;
        let haengt = z.haengt();
        let v = sim.velocity(self.koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO));
        let ahead = l.rot.rotate(VORN);
        let up = l.rot.rotate(Vec3::Y);
        self.fahrt = v.0.dot(ahead);
        // (a low-loader's axles steer: tieflader.rs)
        self.lenk = self.tief.as_ref().map_or(0.0, |t| t.lenk);
        // ---- at rest it is held, whoever stands beside it; with its sides down whatever stands on it (ladung.rs: `pritschen`)
        // (a low-loader while its ramps are not up, and loaded too: its load is a part of it)
        let offen = !self.deck.is_empty() || self.tief.as_ref().is_some_and(|t| t.fest);
        let haelt = self.ruhig > 60 && !frei && z.wende == 0.0 && (self.beladen == 0.0 || self.tief.is_some()) || offen;
        let lose = self.tief.as_mut().map_or(0.0, |t| {
            t.haelt = haelt;
            t.lose
        });
        if haelt {
            sim.set_gravity_scale(self.koerper, 0.0);
            if offen {
                // (on a hook the pin pushes at it in every step: back to where it was)
                let s = *z.steht.get_or_insert(*l);
                if (s.pos - l.pos).length() > 1e-4 {
                    sim.set_iso(self.koerper, Iso::new(s.transform_point(b.mitte), s.rot));
                }
            }
            sim.set_velocity(self.koerper, Vec3::ZERO, Vec3::ZERO);
            for k in self.ketten.iter_mut() {
                k.tempo = 0.0;
            }
            return;
        }
        sim.set_gravity_scale(self.koerper, 1.0);
        // ---- the crew turns it about the middle of its axles
        if z.wende != 0.0 {
            self.ruhig = 0;
            let m = b.achsen.iter().sum::<f64>() / b.n() as f64;
            if let Some(s) = sim.state(self.koerper) {
                let w = up * z.wende;
                let q = w.cross(s.center - l.transform_point(Vec3::new(0.0, 0.0, m)));
                sim.set_velocity(self.koerper, Vec3::new(q.x, v.0.y, q.z), v.1 - up * v.1.dot(up) + w);
            }
        }
        let n = b.n();
        // (what stands on its bed is on its springs: they are as much stiffer as it is heavier, air springs do that)
        let schwer = self.beladen / b.w.masse;
        let teil = (b.w.masse + self.beladen) / (2.0 * n as f64);
        // (what stands loose on it does not slide with it: tieflader.rs)
        let mit = (b.w.masse + self.beladen - lose) / (b.w.masse + self.beladen);
        // (and swings on springs of its own: these carry it, they damp the trailer alone)
        let daempft = if lose > 0.0 { sqrt(mit) } else { 1.0 };
        // (loaded it cannot be held as one at rest is, what stands on it pulls at it: its brakes bring it back to where it stopped, until something
        // pushes it away)
        z.steht = if frei || z.wende != 0.0 || self.beladen == 0.0 { None } else { z.steht.filter(|s| flach(s.pos - l.pos).length() < 0.05).or_else(|| (v.0.length() < 0.10).then_some(*l)) };
        let steht = z.steht;
        let ab = |p: Vec3| steht.map_or(Vec3::ZERO, |s| flach(p - s.transform_point(l.inverse_transform_point(p))) * 3.0);
        let filter = Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_DECK);
        let (rr, ry) = (b.rolle_r, b.rolle_y);
        let (dz, dx) = (0.675 * rr, 0.234 * b.breite);
        let mut kraefte: Vec<(Vec3, Vec3)> = Vec::with_capacity(2 * n + g.stuetzen.len());
        crate::uhren::zaehle(crate::uhren::Uhr::StrahlFeder, if g.tragbar() { 0 } else { 12 * n });
        let lang = 0.45 + ry + b.aus + 0.02;
        if !g.tragbar() {
            crate::fahrwerk::spueren(&mut self.nahe, sim, l, &b, [ry + 0.45 - lang, ry + 0.45], [dx, dz], &filter);
        }
        for (s, kette) in self.ketten.iter_mut().enumerate() {
            let mut rollt = None;
            // (what men carry has none: its file's are only a form)
            for i in 0..if g.tragbar() { 0 } else { n } {
                let x = if s == 0 { b.spur_je[i] } else { -b.spur_je[i] };
                let luftlos = self.schaden.reifen & 1 << (2 * i + s) != 0;
                let platt = if luftlos { 0.20 * rr } else { 0.0 };
                let (mut hoch, mut normal) = (f64::NEG_INFINITY, up);
                // (its rim on two lines across the tyre)
                for (dz, dx) in [(0.0, dx), (0.0, -dx), (-dz, dx), (dz, dx), (-dz, -dx), (dz, -dx)] {
                    let von = l.transform_point(Vec3::new(x + dx, ry + 0.45, b.achsen[i] + dz));
                    if let Some((_, h)) = self.nahe.ray_cast(sim.world(), von, -up, lang) {
                        let y = 0.45 - h.t + sqrt(rr * rr - dz * dz) - platt;
                        if y > hoch && h.normal.dot(up) > 0.3 {
                            (hoch, normal) = (y, h.normal);
                        }
                    }
                }
                let r = &mut kette.rollen[i];
                r.hub = hin(r.hub, if hoch > -b.aus { hoch.min(b.ein) } else { -b.aus }, 1.8 * DT);
                r.traegt = false;
                let druck = hoch + b.ruhe;
                if druck <= 0.0 {
                    continue;
                }
                let p = l.transform_point(Vec3::new(x, ry + hoch - rr, b.achsen[i]));
                let vp = sim.velocity_at(self.koerper, p).unwrap_or(Vec3::ZERO);
                let mut kraft = b.feder * (1.0 + schwer) * b.feder_je[i] * druck.min(b.ein + b.ruhe) - b.daempfer * (1.0 + schwer) * daempft * vp.dot(up);
                // (what the step's gravity will do down a slope is held already)
                let vp = vp - Vec3::Y * (9.81 * DT) + ab(p);
                if hoch > b.ein {
                    kraft += 4.25 * b.feder * (1.0 + schwer) * (hoch - b.ein);
                }
                if kraft <= 0.0 {
                    continue;
                }
                let grenze = kraft.min(12.0 * teil * 9.81) * DT;
                r.traegt = true;
                let hin = if self.lenk == 0.0 { ahead } else { crate::tieflader::radrichtung(l, self.lenk * b.lenken[i]) };
                let f = (hin - normal * hin.dot(normal)).normalize_or_zero();
                let q = normal.cross(f);
                rollt = Some(v.0.dot(f));
                // (pulled or turned by hand it rolls, else its brake holds it)
                let haelt = if frei { (if luftlos { PLATT } else { ROLLT }) * grenze + z.bremse * teil * DT } else if z.wende != 0.0 { 0.0 } else { GRIFF * grenze }.min(GRIFF * grenze);
                // (half of what would stop it at once: both wheels of an axle push at the same roll)
                let jl = clamp(-vp.dot(f) * teil * mit * 0.5, -haelt, haelt);
                let jq = clamp(-vp.dot(q) * teil * mit * 0.5, -GRIFF * grenze, GRIFF * grenze);
                kraefte.push((up * grenze + f * jl + q * jq, p));
            }
            kette.tempo = rollt.filter(|_| frei || z.wende != 0.0).unwrap_or(0.0);
            kette.weg += kette.tempo * DT;
        }
        // ---- its legs: stiff springs under the two places, as far out as they are now; they carry less and less while it is hooked on
        if !haengt {
            let anteil = z.hebt_an.map_or(1.0, |(_, u)| u);
            let m = (b.w.masse + self.beladen) * 9.81;
            // (a tripod stands on them alone: they give a centimetre and a half under all of it)
            let traegt = g.stuetzen.len() + if g.tragbar() { 2 * n } else { 0 };
            let (feder, daempfer) = if g.tragbar() {
                let f = m / (0.015 * traegt as f64);
                (f, 0.022 * f)
            } else {
                let f = m * (g.last + 0.06) / (0.02 * g.stuetzen.len() as f64);
                (f, 0.13 * f * daempft)
            };
            for i in 0..traegt {
                let o = match g.stuetzen.get(i) {
                    Some(&(k, p)) => l.inverse_transform_point(gelenk_iso(&b, l, self.turm, self.rohr, &self.gelenke, k).transform_point(p)),
                    // (what men carry stands besides on its middle: a mortar's plate, a tripod's foot, where its file has the axle)
                    None => {
                        let j = i - g.stuetzen.len();
                        Vec3::new(if j % 2 == 0 { b.spur_je[j / 2] } else { -b.spur_je[j / 2] }, 0.0, b.achsen[j / 2])
                    }
                };
                let o = l.transform_point(Vec3::new(o.x, 0.0, o.z));
                let Some((_, h)) = sim.world().ray_cast(o + up * 0.8, -up, 1.1, &filter) else { continue };
                let v = sim.velocity_at(self.koerper, o).unwrap_or(Vec3::ZERO);
                let kraft = clamp(feder * (0.8 - h.t) - daempfer * v.dot(up), 0.0, 0.8 * m) * anteil;
                let quer = v - Vec3::Y * (9.81 * DT) + ab(o);
                let quer = quer - up * quer.dot(up);
                // (dug in it holds whatever comes, on its small wheels its weight does, in the crew's hands nothing)
                let haelt = if frei || z.wende != 0.0 { 0.0 } else if z.fest { 0.4 * m * DT } else { 0.6 * kraft * DT };
                let j = quer * (-0.04 * b.w.masse);
                let j = if j.length() > haelt { j.normalize_or_zero() * haelt } else { j };
                kraefte.push((up * (kraft * DT) + j, o));
            }
        }
        for (j, p) in kraefte {
            sim.apply_impulse(self.koerper, j, p);
        }
    }
}

impl Gefecht {
    /// the pin a trailer's eye hangs on, the way back from it
    pub fn haken_ort(&self, sim: &Simulation, i: usize) -> Option<(Vec3, Vec3)> {
        let p = self.panzer.get(i).filter(|p| !p.zerstoert())?;
        let l = p.lage(sim);
        Some((l.transform_point(p.bau.haken?), l.rot.rotate(-VORN)))
    }

    /// a trailer's eye, the way from it to the trailer
    pub fn oese_ort(&self, sim: &Simulation, k: usize) -> Option<(Vec3, Vec3)> {
        let p = self.panzer.get(k).filter(|p| !p.zerstoert())?;
        let l = p.lage(sim);
        let g = p.bau.gezogen.as_ref()?;
        Some((l.transform_point(g.oese), l.rot.rotate(if g.glied { -VORN } else { VORN })))
    }

    /// what hangs on one's hook
    pub fn am_haken(&self, i: usize) -> Option<usize> {
        self.panzer.iter().position(|p| p.zug.as_ref().is_some_and(|z| z.an == Some(i)))
    }

    /// the one a vehicle is hooked to, whichever of the two it is
    pub fn gespann(&self, i: usize) -> Option<usize> {
        self.panzer.get(i).and_then(|p| p.zug.as_ref()).and_then(|z| z.an).or_else(|| self.am_haken(i))
    }

    /// how far the eye of a trailer is from a hook: over the ground, in height; None: the two do not go together
    pub(crate) fn abstand_haken(&self, sim: &Simulation, i: usize, k: usize) -> Option<[f64; 2]> {
        if i == k || self.gespann(i).is_some() || self.gespann(k).is_some() || self.panzer[i].bau.sattel != self.panzer[k].bau.sattel {
            return None;
        }
        let ((a, zurueck), (b, hin)) = (self.haken_ort(sim, i)?, self.oese_ort(sim, k)?);
        let knick = self.panzer[k].bau.gezogen.as_ref()?.knick;
        let (_, c) = sincos(0.9 * knick);
        let (z, h) = (flach(zurueck).normalize_or_zero(), flach(hin).normalize_or_zero());
        (z.dot(h) > c).then(|| [flach(b - a).length(), (b.y - a.y).abs()])
    }

    /// the nearest pair of a hook and a free eye: with this vehicle in it, or with its eye near somebody's feet
    fn naechstes_paar(&self, sim: &Simulation, wer: Option<usize>, fuss: Option<Vec3>) -> Option<(usize, usize, [f64; 2])> {
        let n = self.panzer.len();
        let mut best: Option<(usize, usize, [f64; 2])> = None;
        for k in (0..n).filter(|&k| self.panzer[k].zug.is_some() && self.panzer[k].bau.gezogen.as_ref().is_some_and(|g| !g.tragbar() && !g.glied)) {
            if fuss.is_some_and(|f| self.oese_ort(sim, k).is_none_or(|o| (o.0 - f).length() > 2.6)) {
                continue;
            }
            for i in (0..n).filter(|&i| self.panzer[i].bau.haken.is_some() && self.panzer[i].bau.glied.is_none()) {
                if wer.is_some_and(|w| w != i && w != k) {
                    continue;
                }
                if let Some(d) = self.abstand_haken(sim, i, k).filter(|d| best.is_none_or(|b| d[0] < b.2[0])) {
                    best = Some((i, k, d));
                }
            }
        }
        best
    }

    /// what the key would do now for who sits in a vehicle, or stands at an eye
    pub fn kuppelhinweis(&self, sim: &Simulation, fuss: Option<Vec3>) -> Option<Kuppel> {
        let steht = |i: usize| self.panzer.get(i).is_some_and(|p| sim.velocity(p.koerper).is_none_or(|v| v.0.length() < 0.7));
        let wer = if fuss.is_none() { Some(self.mein) } else { None };
        if let Some(k) = self.angehaengt(sim, wer, fuss) {
            return steht(k).then_some(Kuppel::Abhaengen);
        }
        let (i, k, d) = self.naechstes_paar(sim, wer, fuss)?;
        if self.panzer[k].zug.as_ref().is_none_or(|z| z.stellung != Stellung::Fahrt || z.bereit) {
            return None;
        }
        let reich = if self.panzer[k].bau.sattel { crate::tieflader::SATTEL_REICHT } else { REICH };
        if d[0] < reich[0] && d[1] < reich[1] && steht(i) {
            Some(Kuppel::Anhaengen)
        } else {
            (d[0] < SEHEN && fuss.is_none()).then_some(Kuppel::Fern(d[0]))
        }
    }

    /// the trailer the key for the hook would take now
    pub fn kuppelt_an(&self, sim: &Simulation, fuss: Option<Vec3>) -> Option<usize> {
        let wer = if fuss.is_none() { Some(self.mein) } else { None };
        self.angehaengt(sim, wer, fuss).or_else(|| self.naechstes_paar(sim, wer, fuss).map(|x| x.1))
    }

    /// the trailer with a bed somebody on foot stands beside
    pub fn am_anhaenger(&self, sim: &Simulation, ort: Vec3) -> Option<usize> {
        self.panzer.iter().position(|p| {
            let a = p.lage(sim).inverse_transform_point(ort) - p.bau.mitte;
            p.bau.lastanhaenger() && !p.zerstoert() && a.x.abs() < p.bau.halb.x + 1.6 && a.z.abs() < p.bau.halb.z + 1.6 && a.y.abs() < 2.5
        })
    }

    /// its sides down, up again -> why not
    pub(crate) fn bordwaende(&mut self, sim: &Simulation, k: usize) -> Option<&'static str> {
        let p = self.panzer.get(k)?;
        if p.tief.is_some() {
            return self.rampen(sim, k);
        }
        if !p.offen && sim.velocity(p.koerper).is_some_and(|v| v.0.length() > 0.7) {
            return Some("Die Bordwände erst im Stand öffnen.");
        }
        if p.offen && self.steht_ueber(sim, k) {
            return Some("Die Ladung steht über den Rand: weiter in die Mitte setzen.");
        }
        let p = &mut self.panzer[k];
        p.offen = !p.offen;
        p.laute.push(Laut { art: LautArt::Gurt, ort: p.lage(sim).pos });
        None
    }

    /// the trailer this one pulls or is, or the one whose eye is at somebody's feet
    fn angehaengt(&self, sim: &Simulation, wer: Option<usize>, fuss: Option<Vec3>) -> Option<usize> {
        match (wer, fuss) {
            // (two cars with a joint between them stay together)
            (Some(i), _) if self.panzer.get(i)?.bau.glied.is_some() || self.panzer[i].bau.nachlaeufer() => None,
            (Some(i), _) => if self.panzer.get(i)?.zug.as_ref().is_some_and(|z| z.an.is_some()) { Some(i) } else { self.am_haken(i) },
            (None, Some(f)) => (0..self.panzer.len()).find(|&k| !self.panzer[k].bau.nachlaeufer() && self.panzer[k].zug.as_ref().is_some_and(|z| z.an.is_some()) && self.oese_ort(sim, k).is_some_and(|o| (o.0 - f).length() < 2.6)),
            _ => None,
        }
    }

    /// the key: on or off, from one of the two seats or on foot beside the eye -> whether there was something to do
    pub fn kuppeln_anhaenger(&mut self, sim: &mut Simulation, wer: Option<usize>, fuss: Option<Vec3>) -> bool {
        let hinweis = self.kuppelhinweis(sim, fuss);
        if let Some(k) = self.angehaengt(sim, wer, fuss) {
            if hinweis == Some(Kuppel::Abhaengen) {
                self.loesen(sim, k);
                self.ansage = Some("Abgehängt.");
            } else {
                self.ansage = Some("Zum Abhängen erst anhalten.");
            }
            return true;
        }
        let Some((i, k, d)) = self.naechstes_paar(sim, wer, fuss) else { return false };
        if hinweis == Some(Kuppel::Anhaengen) {
            self.anhaengen(sim, i, k);
        } else if d[0] < SEHEN && self.panzer[k].zug.as_ref().is_some_and(|z| z.stellung != Stellung::Fahrt || z.bereit) {
            self.ansage = Some("Zum Anhängen das Geschütz erst fahrbereit machen.");
        } else {
            self.ansage = Some(if self.panzer[k].bau.sattel { "Zum Aufsatteln rückwärts gerade unter den Hals des Tiefladers fahren." } else { "Zum Anhängen rückwärts an die Zugöse fahren." });
        }
        true
    }

    /// the eye goes over to the hook
    pub(crate) fn anhaengen(&mut self, sim: &mut Simulation, i: usize, k: usize) {
        let (Some((a, _)), Some((b, _))) = (self.haken_ort(sim, i), self.oese_ort(sim, k)) else { return };
        let von = self.panzer[i].lage(sim).rot.inverse_rotate(b - a);
        self.panzer[k].ruhig = 0;
        if let Some(z) = self.panzer[k].zug.as_mut() {
            (z.an, z.hebt_an, z.wende) = (Some(i), Some((von, 1.0)), 0.0);
        }
        self.ansage = Some("Angehängt.");
    }

    pub(crate) fn loesen(&mut self, sim: &mut Simulation, k: usize) {
        let Some(p) = self.panzer.get_mut(k) else { return };
        p.ruhig = 0;
        if let Some(z) = p.zug.as_mut() {
            if let Some(j) = z.gelenk.take() {
                sim.remove_joint(j);
            }
            (z.an, z.hebt_an, z.bremse, z.klirrt, z.zieht) = (None, None, 0.0, true, [0.0; 2]);
        }
    }

    /// before the physics' step: every pair: what the lorry has to pull, the eye on its way to the hook, the brake; who is lost lets go
    pub(crate) fn gespanne(&mut self, sim: &mut Simulation) {
        for p in self.panzer.iter_mut() {
            p.last = 0.0;
        }
        self.gliedern(sim);
        for k in 0..self.panzer.len() {
            let Some((i, hebt)) = self.panzer[k].zug.as_ref().and_then(|z| z.an.map(|i| (i, z.hebt_an))) else { continue };
            let (Some((a, _)), Some((b, _))) = (self.haken_ort(sim, i), self.oese_ort(sim, k)) else {
                // (one of them is a wreck)
                self.loesen(sim, k);
                continue;
            };
            let weit = (b - a).length();
            if weit > REICH[0] + REICH[1] + 0.6 {
                self.loesen(sim, k);
                self.ansage = Some(if self.panzer[k].bau.nachlaeufer() { "Der hintere Wagen hat sich gelöst." } else { "Der Anhänger hat sich gelöst." });
                continue;
            }
            let (v, fahrt) = (self.panzer[i].tempo(sim), self.panzer[i].fahrt);
            // (a rear car runs by itself, and rests with the front one)
            let glied = self.panzer[k].bau.nachlaeufer();
            self.panzer[i].last = if glied { 0.0 } else { self.panzer[k].gewicht() };
            let q = &mut self.panzer[k];
            q.ruhig = if glied { q.ruhig } else { 0 };
            let Some(z) = q.zug.as_mut() else { continue };
            // (its brakes take hold as the lorry's do: with what its wheels are slower than the ground)
            z.bremse = clamp((v.abs() - fahrt.abs() - 0.06) * 9.0, 0.0, 6.0);
            let Some((von, u)) = hebt else { continue };
            // ---- the eye held at a place that goes over to the pin, once there it turns on it as far as the two may bend
            let u = (u - HEBEN / von.length().max(0.3) * DT).max(0.0);
            z.klirrt = u == 0.0;
            self.einhaengen(sim, i, k, von, u);
        }
    }

    /// the eye held at a place between where it was (`von` from the pin, u = 1) and the pin itself (u = 0): there the two hang together
    pub(crate) fn einhaengen(&mut self, sim: &mut Simulation, i: usize, k: usize, von: Vec3, u: f64) {
        let (koerper, mitte, haken) = (self.panzer[i].koerper, self.panzer[i].bau.mitte, self.panzer[i].bau.haken.unwrap_or(Vec3::ZERO));
        let q = &mut self.panzer[k];
        if let (Some(g), Some(z)) = (&q.bau.gezogen, q.zug.as_mut()) {
            z.hebt_an = (u > 0.0).then_some((von, u));
            if let Some(j) = z.gelenk.take() {
                sim.remove_joint(j);
            }
            let viertel = |s: f64| Quat::from_axis_angle(Vec3::Y, s * core::f64::consts::FRAC_PI_2);
            let frame_a = Iso::new(haken + von * (u * u * (3.0 - 2.0 * u)) - mitte, viertel(1.0));
            let frame_b = Iso::new(g.oese - q.bau.mitte, viertel(if g.glied { 1.0 } else { -1.0 }));
            let kind = if u > 0.0 { JointKind::BALL } else { JointKind::Ball { cone: Some(g.knick), twist: Some(if q.bau.sattel { (-crate::tieflader::SATTEL_DREHT, crate::tieflader::SATTEL_DREHT) } else { (-40.0 * GRAD, 40.0 * GRAD) }) } };
            z.gelenk = sim.add_joint_local(Joint { a: koerper, b: q.koerper, frame_a, frame_b, kind, collide_connected: false, user: 0 }).ok();
        }
    }

    /// the player wants the map or a shot before the gun is ready
    pub(crate) fn noch_nicht(&mut self, b: &Befehl) {
        let Some(p) = self.panzer.get(self.mein).filter(|p| !p.zerstoert() && (b.arbeit || b.feuer)) else { return };
        if let Some(z) = p.zug.as_ref().filter(|_| !p.bereit() && !p.bau.lastanhaenger()) {
            self.ansage = Some(if z.an.is_some() { "Zum Feuern erst abhängen." } else if z.bereit { "Noch nicht in Stellung." } else { "Erst in Stellung gehen: T." });
        }
    }

    /// after the physics' step: the crews
    pub(crate) fn mannschaften(&mut self, sim: &Simulation) {
        // (what stands or drives there: its place, half its box, its speed)
        let wagen: Vec<(Iso, Vec3, Vec3)> = self.panzer.iter().map(|p| (p.lage(sim), p.bau.halb, sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0))).collect();
        for k in 0..self.panzer.len() {
            let b = self.panzer[k].bau.clone();
            let Some(g) = &b.gezogen else { continue };
            let l = wagen[k].0;
            let zum = self.panzer[k].zug.as_ref().and_then(|z| z.an).map(|i| (wagen[i].0.transform_point(Vec3::new(0.0, 0.0, -wagen[i].1.z - 0.9)), wagen[i].0.rot.rotate(Vec3::X), wagen[i].2.length()));
            let aus = self.panzer[k].zerstoert();
            // ---- a blast near by
            let neu = self.vorfaelle.last().map_or(0, |v| v.nr);
            let weiss = self.panzer[k].zug.as_ref().map_or(0, |z| z.weiss);
            let knallt = self.vorfaelle.iter().any(|v| v.nr > weiss && matches!(v.was, Was::Sprengung | Was::Explosion | Was::Durchschlag | Was::Gestoppt) && (v.ort - l.pos).length() < 32.0);
            // (the legs' ends: there they push)
            let enden: Vec<Vec3> = g.stuetzen.iter().map(|&(j, p)| l.inverse_transform_point(gelenk_iso(&b, &l, self.panzer[k].turm, self.panzer[k].rohr, &self.panzer[k].gelenke, j).transform_point(p))).collect();
            let Some(z) = self.panzer[k].zug.as_mut() else { continue };
            z.weiss = neu;
            z.schreck = if knallt || aus { 11.0 } else { (z.schreck - DT).max(0.0) };
            let welt = |x: f64, y: f64| flach(l.rot.rotate(Vec3::new(x, 0.0, y)));
            if z.leute.is_empty() {
                z.leute = g.stehen.iter().map(|s| Mann { ort: boden(sim, l.pos + welt(s.0[0], s.0[1]), l.pos.y), gier: blick(&l, s.1), ..Mann::default() }).collect();
            }
            for (n, (m, s)) in z.leute.iter_mut().zip(&g.stehen).enumerate() {
                let seite = if s.0[0] < 0.0 { -1.0 } else { 1.0 };
                let (mut ziel, mut schaut, mut tempo) = (l.pos + welt(s.0[0], s.0[1]), blick(&l, s.1), GEHT);
                if z.schreck > 0.0 {
                    // ---- away from it, each his own way
                    let (sn, cs) = sincos(0.9 * (n as f64 - 2.5));
                    let quer = Vec3::new(cs * seite, 0.0, sn);
                    ziel = l.pos + flach(l.rot.rotate(quer)).normalize_or_zero() * (24.0 + 3.0 * (n % 3) as f64);
                    (schaut, tempo) = (atan2(m.ort.x - l.pos.x, m.ort.z - l.pos.z), LAEUFT);
                    if m.fort {
                        (m.ort, m.fort) = (l.pos + welt(s.0[0], s.0[1]), false);
                    }
                } else if let Some((heck, quer, v)) = zum {
                    // ---- onto the lorry, the last ones at a run; it does not wait for long
                    ziel = heck + quer * (0.7 * if quer.dot(m.ort - heck) < 0.0 { -1.0 } else { 1.0 });
                    tempo = 0.5 * (GEHT + LAEUFT);
                    m.fort |= flach(ziel - m.ort).length() < 0.5 || v > 1.6;
                    if m.fort {
                        (m.ort, m.tempo) = (ziel, 0.0);
                        continue;
                    }
                } else if z.hebt {
                    if let Some(e) = enden.get(n % enden.len().max(1)) {
                        let aussen = if e.x < 0.0 { -1.0 } else { 1.0 };
                        ziel = l.pos + welt(e.x + aussen * 0.55, e.z + 0.5 + 0.9 * (n / enden.len().max(1)) as f64);
                        (schaut, tempo) = (blick(&l, -aussen * 80.0 * GRAD), 2.2);
                    }
                }
                m.fort = false;
                // ---- out of the way of whatever stands or comes there
                let hier = m.ort;
                for (j, (w, halb, v)) in wagen.iter().enumerate().filter(|(j, w)| *j != k && (w.0.pos - hier).length() < 16.0) {
                    let voraus = w.rot.inverse_rotate(*v).z * 1.3;
                    let (x, t) = (halb.x + 0.9, halb.z + 0.9);
                    let innen = |q: Vec3, rand: f64| q.x.abs() < x - rand && q.z < t - rand + voraus.max(0.0) && q.z > -t + rand + voraus.min(0.0);
                    let (q, zq) = (w.inverse_transform_point(m.ort), w.inverse_transform_point(ziel));
                    if Some(j) != z.an && (innen(zq, 0.0) || innen(q, 0.0)) {
                        let s = if (if innen(q, 0.0) { q.x } else { zq.x }) < 0.0 { -1.0 } else { 1.0 };
                        ziel = w.transform_point(Vec3::new(s * (x + 0.3), 0.0, if innen(q, 0.0) { q.z } else { zq.z }));
                        tempo = LAEUFT;
                    }
                    // (and never in it)
                    if q.x.abs() < halb.x + 0.35 && q.z.abs() < halb.z + 0.35 && q.y.abs() < 4.0 {
                        let s = if q.x < 0.0 { -1.0 } else { 1.0 };
                        let o = w.transform_point(Vec3::new(s * (halb.x + 0.36), q.y, q.z));
                        m.ort = Vec3::new(o.x, m.ort.y, o.z);
                    }
                }
                // ---- a step
                let d = flach(ziel - m.ort);
                let weit = d.length();
                let soll = if weit > 0.10 { tempo.min(0.4 + 3.0 * weit) } else { 0.0 };
                m.tempo = hin(m.tempo, soll, 7.0 * DT);
                let schritt = (m.tempo * DT).min(weit);
                if schritt > 0.0 {
                    m.ort = boden(sim, m.ort + d * (schritt / weit.max(1e-9)), m.ort.y);
                    m.weg += schritt;
                }
                let dahin = if m.tempo > 0.4 { atan2(-d.x, -d.z) } else { schaut };
                let w = wrap(dahin - m.gier);
                m.gier = wrap(m.gier + clamp(w, -6.0 * DT, 6.0 * DT));
            }
        }
    }
}

/// a yaw of the world (-Z at 0) for a look to the left of a trailer's front
fn blick(l: &Iso, w: f64) -> f64 {
    let r = l.rot.rotate(dreh([w, 0.0]).rotate(VORN));
    atan2(-r.x, -r.z)
}

/// a place on the ground
fn boden(sim: &Simulation, p: Vec3, y: f64) -> Vec3 {
    let von = Vec3::new(p.x, y + 1.6, p.z);
    match sim.world().ray_cast(von, -Vec3::Y, 6.0, &Filter::mask(EBENE_WELT)) {
        Some((_, h)) => Vec3::new(p.x, h.point.y, p.z),
        None => Vec3::new(p.x, y, p.z),
    }
}
