// taxi -- (wave 5, part 2) people of the town who want to be driven: at the kerb of a street one raises an arm, gets in on the
// pavement's side when the player stops beside them, names the place, says where to turn, gets out there and pays
//
//   Taxi     the state (a part of fahrten.rs: its section, its checksum): the ride that is on, the pause until the next, the rear
//            doors, what the passenger says
//   Fahrt    one passenger from the raised arm to the shop's door
//   Phase    what they are doing
//
// They stand and are set down at the kerbs of fahrten_orte.jfs (halte); each has the door of a shop behind it, where they come from
// and go to.  They get in only while the car stands, and the car does not drive off while somebody has a foot on the running board
// (Spiel::fahren asks tuer_frei).  On foot they are a capsule and an obstacle like the player's figure.
//
// How calm the ride was: the car's acceleration as somebody in it feels it (smoothed over a tenth of a second), what is above a calm
// driver's adds up.  Nothing of it is shown; the passenger says a word when it was much at once, and what they give at the end tells
// the rest.

use alloc::string::String;
use alloc::vec::Vec;

use game::save::{Reader, SaveError, Writer};
use game::story::{CounterOp, Effect, Facts};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{BodyId, Filter, Iso, RigidBody, Shape, Simulation, Vec3};

use crate::ablauf::Summe;
use crate::fahrten::{wuerfel, Daten, Gestalt, Tut, NUMMER};
use crate::netz::{Netz, Richtung, Stueck};
use crate::passanten::Art;
use crate::spiel::{gier_von_iso, Modus, Spiel, AUTO_HOCH, DT};
use crate::umfeld::{Art as Hinderart, Hindernis};
use crate::wegweiser;
use crate::welt::{EBENE_AUTO, EBENE_LEUTE, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

/// the passenger's number among the people of fahrten.rs, and as an obstacle
const NR: u32 = NUMMER + 900;
const HINDERNIS: u32 = 900;

/// how long getting in or out takes (ticks), how far the door is open in that time (the first and the last share of it)
pub const STEIGEN: u32 = 132;
/// a person at the kerb raises the arm when the car is this near
const WINKEN: f64 = 48.0;
/// the car stands beside them when it is this near (from the person to the rear door)
const NEBEN: f64 = 7.5;
/// they get out when the car stands this near to the place
pub const AM_ZIEL: f64 = 14.0;
/// they appear this far off, are gone beyond
const KOMMT: [f64; 2] = [85.0, 240.0];
const VERLOREN: f64 = 300.0;
/// the sideways place of the door and of the seat in the car's frame (metres right of its middle), the seat's own ground: 45 cm
/// under its top (gesten.rs)
const TUER_X: f64 = 1.26;
const TUER_Z: f64 = 0.60;
const SITZ_X: f64 = 0.30;
const SITZ_Z: f64 = 1.21;
const SITZ_Y: f64 = 0.45;
const BODEN_Y: f64 = 0.635;
const TRITT_Y: f64 = 0.451;
/// what a calm driver does not exceed (m/s²): braking and corners, up and down
const RUHIG: [f64; 2] = [3.4, 3.2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// at the kerb
    Wartet,
    /// to the car's door
    Kommt,
    /// in through the door (ticks)
    Steigt(u32),
    Sitzt,
    /// out through the door (ticks)
    Aussteigt(u32),
    /// to the shop's door; there gone
    Geht,
    /// into it (ticks)
    Hinein(u32),
}

/// a passenger
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fahrt {
    pub phase: Phase,
    /// since when
    pub seit: u64,
    pub art: Art,
    pub aussehen: u32,
    /// the kerbs (Daten::halte)
    pub von: u8,
    pub nach: u8,
    pub ort: Vec3,
    pub gier: f64,
    pub tempo: f64,
    pub weg: f64,
    /// the car's side they get in or out: 1 right, -1 left
    pub seite: f64,
    /// Pfennig, without the tip
    pub lohn: i64,
    /// what a calm driver would not have done (m/s): it adds up
    pub unruhe: f64,
    /// of it in the last seconds
    jetzt: f64,
    v_alt: Vec3,
    a: Vec3,
    /// ticks the car stands
    pub steht: u32,
    /// the junction they said something about last (the way + 1)
    gesagt: u32,
    klage: u64,
    koerper: Option<BodyId>,
}

/// what somebody in the car says: the text with "{}" for a street's name, shown until a tick
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Satz {
    pub text: String,
    pub werte: Vec<String>,
    pub bis: u64,
}

#[derive(Clone)]
pub struct Taxi {
    pub fahrt: Option<Fahrt>,
    /// ticks until somebody may stand at a kerb again (counted while the player drives)
    pub pause: u32,
    zufall: u64,
    /// the rear doors: 0 shut .. 1 open, [right, left]
    pub tuer: [f64; 2],
    pub sagt: Option<Satz>,
}

pub struct Gelesen {
    fahrt: Option<Fahrt>,
    pause: u32,
    zufall: u64,
    tuer: [f64; 2],
    sagt: Option<Satz>,
}

const ARTEN: [Art; 5] = [Art::Buerger, Art::Dame, Art::Alter, Art::Magd, Art::Arbeiter];

fn art_nr(a: Art) -> u8 {
    ARTEN.iter().position(|x| *x == a).unwrap_or(0) as u8
}

/// the pavement's doorstep of the car's side in the world (on the ground under the car's middle)
fn neben(l: &Iso, x: f64, z: f64) -> Vec3 {
    l.transform_point(Vec3::new(x, -AUTO_HOCH, z))
}

fn weit(a: Vec3, b: Vec3) -> f64 {
    let (dx, dz) = (a.x - b.x, a.z - b.z);
    sqrt(dx * dx + dz * dz)
}

fn glatt(x: f64) -> f64 {
    let x = clamp(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// the fare for a way of so many metres (Pfennig, tens)
pub fn lohn(meter: f64) -> i64 {
    ((110.0 + 0.32 * meter).clamp(150.0, 400.0) / 10.0 + 0.5) as i64 * 10
}

/// what they give on top, and what they say
pub fn trinkgeld(unruhe: f64) -> (i64, &'static str) {
    if unruhe < 1.2 {
        (100, "So ruhig bin ich noch nie gefahren. Stimmt so.")
    } else if unruhe < 5.0 {
        (50, "Ordentlich gefahren. Der Rest ist für Sie.")
    } else {
        (0, "Das nächste Mal nehme ich die Straßenbahn.")
    }
}

/// where somebody is while getting in, t 0 (on the ground beside the door) .. 1 (in the seat): the place in the car's frame (over
/// its ground), how far they have turned from facing the car (0) to facing its front (1), how much they sit
fn stufen(t: f64) -> (Vec3, f64, f64) {
    // (the door swings first; a foot on the running board, over the sill, a turn, down)
    let p = [(0.16, TUER_X, 0.0, TUER_Z), (0.40, 0.80, TRITT_Y, 0.53), (0.66, 0.42, BODEN_Y, 0.62), (1.0, SITZ_X, SITZ_Y, SITZ_Z)];
    let mut ort = Vec3::new(p[0].1, p[0].2, p[0].3);
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t >= a.0 {
            let k = clamp((t - a.0) / (b.0 - a.0), 0.0, 1.0);
            // (up first, then over)
            let (kh, kv) = (glatt(k), glatt(if b.2 > a.2 { k * 1.6 } else { k }));
            ort = Vec3::new(a.1 + (b.1 - a.1) * kh, a.2 + (b.2 - a.2) * kv, a.3 + (b.3 - a.3) * kh);
        }
    }
    (ort, glatt((t - 0.45) / 0.3), glatt((t - 0.66) / 0.3))
}

/// how far the door is open while somebody gets in or out (t 0 .. 1)
fn tuer_auf(t: f64) -> f64 {
    glatt(t / 0.16).min(glatt((1.0 - t) / 0.14))
}

impl Taxi {
    pub fn neu() -> Taxi {
        Taxi { fahrt: None, pause: 40 * 60, zufall: 0x7a81_1912, tuer: [0.0; 2], sagt: None }
    }

    /// (pictures and tests) somebody stands at a kerb now
    pub fn hinstellen(&mut self, sim: &mut Simulation, d: &Daten, von: u8, nach: u8, wer: (Art, u32), takt: u64) {
        self.weg(sim);
        self.fahrt = Some(Fahrt { art: wer.0, aussehen: wer.1, ..gast(d, von, nach, takt) });
    }

    /// may the car drive: nobody has a foot on the running board
    pub fn tuer_frei(&self) -> bool {
        !self.fahrt.is_some_and(|f| matches!(f.phase, Phase::Steigt(_) | Phase::Aussteigt(_)))
    }

    /// somebody sits in the car (or is about to: nothing else goes onto the back seat)
    pub fn besetzt(&self) -> bool {
        self.fahrt.is_some_and(|f| matches!(f.phase, Phase::Kommt | Phase::Steigt(_) | Phase::Sitzt | Phase::Aussteigt(_)))
    }

    /// where the ride goes, once they said so
    pub fn ziel(&self) -> Option<u8> {
        self.fahrt.filter(|f| f.phase == Phase::Sitzt).map(|f| f.nach)
    }

    fn sage(&mut self, takt: u64, text: &str, werte: Vec<String>, sekunden: u64) {
        self.sagt = Some(Satz { text: String::from(text), werte, bis: takt + sekunden * 60 });
    }

    pub fn weg(&mut self, sim: &mut Simulation) {
        if let Some(k) = self.fahrt.and_then(|f| f.koerper) {
            sim.remove(k);
        }
        self.fahrt = None;
    }

    pub fn gestalten(&self, auto: &Iso, takt: u64, out: &mut Vec<Gestalt>) {
        let Some(f) = self.fahrt else { return };
        let g = |ort, gier, tut| Gestalt { nr: NR, art: f.art, aussehen: f.aussehen, ort, gier, tut };
        let im = |t: f64| {
            let (p, dreh, sitzt) = stufen(t);
            // (facing the car, then its front)
            let quer = f.seite * core::f64::consts::FRAC_PI_2 * (1.0 - dreh);
            let ort = auto.transform_point(Vec3::new(f.seite * p.x, p.y - AUTO_HOCH, p.z));
            g(ort, game::camera::wrap_angle(gier_von_iso(auto) + quer), if sitzt > 0.0 { Tut::Sitzt(sitzt) } else { Tut::Geht(if t > 0.16 { 0.7 } else { 0.0 }, f.weg + t * 1.4) })
        };
        out.push(match f.phase {
            Phase::Wartet => g(f.ort, f.gier, if f.gesagt > 0 { Tut::Winkt(f.seit) } else { Tut::Steht }),
            Phase::Kommt | Phase::Geht => g(f.ort, f.gier, Tut::Geht(f.tempo, f.weg)),
            Phase::Steigt(t) => im(t as f64 / STEIGEN as f64),
            Phase::Sitzt => im(1.0),
            Phase::Aussteigt(t) => im(1.0 - t as f64 / STEIGEN as f64),
            Phase::Hinein(t) => g(f.ort, f.gier, Tut::Verschwindet(1.0 - t as f64 / 30.0, takt)),
        });
    }

    pub fn hindernisse(&self, out: &mut Vec<Hindernis>) {
        let Some(f) = self.fahrt.filter(|f| matches!(f.phase, Phase::Wartet | Phase::Kommt | Phase::Geht)) else { return };
        let (s, c) = sincos(f.gier);
        out.push(Hindernis { art: Hinderart::Figur, nr: HINDERNIS, ort: f.ort, gier: f.gier, halb: [0.28, 0.28], tempo: Vec3::new(-s, 0.0, -c) * f.tempo });
    }

    pub fn schreiben(&self, w: &mut Writer) {
        w.u32(self.pause);
        w.u64(self.zufall);
        w.f64(self.tuer[0]);
        w.f64(self.tuer[1]);
        match &self.sagt {
            Some(s) => {
                w.bool(true);
                w.str(&s.text);
                w.u32(s.werte.len() as u32);
                for v in &s.werte {
                    w.str(v);
                }
                w.u64(s.bis);
            }
            None => w.bool(false),
        }
        let Some(f) = self.fahrt else { return w.bool(false) };
        w.bool(true);
        let (p, t) = match f.phase {
            Phase::Wartet => (0, 0),
            Phase::Kommt => (1, 0),
            Phase::Steigt(t) => (2, t),
            Phase::Sitzt => (3, 0),
            Phase::Aussteigt(t) => (4, t),
            Phase::Geht => (5, 0),
            Phase::Hinein(t) => (6, t),
        };
        w.u8(p);
        w.u32(t);
        w.u64(f.seit);
        w.u8(art_nr(f.art));
        w.u32(f.aussehen);
        w.u8(f.von);
        w.u8(f.nach);
        w.vec3(f.ort);
        for v in [f.gier, f.tempo, f.weg, f.seite, f.unruhe, f.jetzt] {
            w.f64(v);
        }
        w.i64(f.lohn);
        w.vec3(f.v_alt);
        w.vec3(f.a);
        w.u32(f.steht);
        w.u32(f.gesagt);
        w.u64(f.klage);
    }

    pub fn lesen(r: &mut Reader<'_>, d: &Daten) -> Result<Gelesen, SaveError> {
        let pause = r.u32()?;
        let zufall = r.u64()?;
        let tuer = [r.finite()?, r.finite()?];
        let sagt = if r.bool()? {
            let text = r.string()?;
            let mut werte = Vec::new();
            for _ in 0..r.count(4)? {
                werte.push(r.string()?);
            }
            Some(Satz { text, werte, bis: r.u64()? })
        } else {
            None
        };
        if !r.bool()? {
            return Ok(Gelesen { fahrt: None, pause, zufall, tuer, sagt });
        }
        let (p, t) = (r.u8()?, r.u32()?);
        let phase = match p {
            0 => Phase::Wartet,
            1 => Phase::Kommt,
            2 => Phase::Steigt(t.min(STEIGEN)),
            3 => Phase::Sitzt,
            4 => Phase::Aussteigt(t.min(STEIGEN)),
            5 => Phase::Geht,
            6 => Phase::Hinein(t),
            _ => return Err(r.malformed("fahrgast")),
        };
        let seit = r.u64()?;
        let art = *ARTEN.get(r.u8()? as usize).ok_or_else(|| r.malformed("fahrgast"))?;
        let aussehen = r.u32()?;
        let (von, nach) = (r.u8()?, r.u8()?);
        if von as usize >= d.halte.len() || nach as usize >= d.halte.len() {
            return Err(r.malformed("halt"));
        }
        let ort = r.vec3()?;
        let (gier, tempo, weg, seite, unruhe, jetzt) = (r.finite()?, r.finite()?, r.finite()?, r.finite()?, r.finite()?, r.finite()?);
        let lohn = r.i64()?;
        let (v_alt, a) = (r.vec3()?, r.vec3()?);
        let (steht, gesagt, klage) = (r.u32()?, r.u32()?, r.u64()?);
        let fahrt = Some(Fahrt { phase, seit, art, aussehen, von, nach, ort, gier, tempo, weg, seite: if seite < 0.0 { -1.0 } else { 1.0 }, lohn, unruhe, jetzt, v_alt, a, steht, gesagt, klage, koerper: None });
        Ok(Gelesen { fahrt, pause, zufall, tuer, sagt })
    }

    /// (a save from before the hills) the passenger's place from the flat plan onto the ground
    pub fn heben(g: &mut Gelesen, gelaende: &crate::gelaende::Gelaende) {
        if let Some(f) = g.fahrt.as_mut() {
            f.ort = gelaende.welt(f.ort);
        }
    }

    pub fn uebernehmen(&mut self, g: Gelesen, sim: &mut Simulation) {
        self.weg(sim);
        (self.fahrt, self.pause, self.zufall, self.tuer, self.sagt) = (g.fahrt, g.pause, g.zufall, g.tuer, g.sagt);
        if let Some(f) = self.fahrt.as_mut().filter(|f| matches!(f.phase, Phase::Wartet | Phase::Kommt | Phase::Geht)) {
            f.koerper = koerper(sim, f.ort);
        }
    }

    pub fn summe(&self, s: &mut Summe) {
        s.u(self.pause as u64);
        s.u(self.zufall);
        let Some(f) = self.fahrt else { return };
        s.u(f.seit);
        s.u(f.aussehen as u64 | (f.von as u64) << 32 | (f.nach as u64) << 40);
        s.v(f.ort);
        s.f(f.gier);
        s.f(f.unruhe);
        s.u(f.lohn as u64);
    }
}

fn koerper(sim: &mut Simulation, ort: Vec3) -> Option<BodyId> {
    sim.add(RigidBody::kinematic(Shape::capsule(0.62, 0.28), Iso::at(ort + Vec3::new(0.0, 0.9, 0.0))).with_layers(EBENE_LEUTE, u32::MAX)).ok()
}

/// a step on foot towards a point: round what stands in the way, on the ground under it -> is it there
fn schritt(f: &mut Fahrt, ziel: Vec3, tempo: f64, sim: &Simulation) -> bool {
    let (dx, dz) = (ziel.x - f.ort.x, ziel.z - f.ort.z);
    let d = sqrt(dx * dx + dz * dz);
    if d < 0.05 {
        f.tempo = 0.0;
        return true;
    }
    let schau = Filter { mask: EBENE_WELT | EBENE_TUER | EBENE_LEUTE | EBENE_AUTO | EBENE_PANZER, exclude: f.koerper };
    let form = Shape::capsule(0.5, 0.24);
    let kurs = atan2(-dx, -dz);
    let voraus = d.min(0.9);
    let mut wahl = None;
    for w in [0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5] {
        let (s, c) = sincos(kurs + w);
        // (its feet above a kerb)
        if sim.world().cast(&form, &Iso::at(f.ort + Vec3::new(0.0, 1.05, 0.0)), Vec3::new(-s, 0.0, -c) * voraus, &schau).is_none() {
            wahl = Some((kurs + w, s, c));
            break;
        }
    }
    let Some((g, s, c)) = wahl else {
        f.tempo = 0.0;
        return false;
    };
    let v = tempo.min(0.3 + 2.0 * d);
    f.tempo += clamp(v - f.tempo, -3.0 * DT, 3.0 * DT);
    let l = (f.tempo * DT).min(d);
    f.ort += Vec3::new(-s, 0.0, -c) * l;
    f.weg += l;
    let dreh = game::camera::wrap_angle(g - f.gier);
    f.gier = game::camera::wrap_angle(f.gier + clamp(dreh, -5.0 * DT, 5.0 * DT));
    boden(f, sim);
    false
}

/// the feet on the ground under them (a kerb within two steps)
fn boden(f: &mut Fahrt, sim: &Simulation) {
    if let Some((_, h)) = sim.world().ray_cast(f.ort + Vec3::new(0.0, 0.6, 0.0), Vec3::new(0.0, -1.0, 0.0), 1.2, &Filter::mask(EBENE_WELT)) {
        f.ort.y += clamp(h.point.y - f.ort.y, -1.6 * DT, 1.6 * DT);
    }
}

impl Spiel {
    /// the ride's tick (after the figure's or the car's input, before the physics)
    pub(crate) fn taxi_tick(&mut self, frei: bool) {
        let Some(mut fa) = self.fahrten.take() else { return };
        let (takt, lage) = (self.takt, self.auto_lage());
        let im_auto = self.modus == Modus::ImAuto;
        let v = self.sim.velocity(self.wagen.koerper).map_or(Vec3::ZERO, |v| v.0);
        let tempo = v.length();
        let (daten, netz) = (fa.daten.clone(), fa.netz.clone());
        let t = &mut fa.taxi;
        if t.sagt.as_ref().is_some_and(|s| s.bis <= takt) {
            t.sagt = None;
        }
        t.tuer = [0.0; 2];
        let auf = |t: &mut Taxi, seite: f64, a: f64| t.tuer[usize::from(seite < 0.0)] = a;
        let mut bezahlt: Option<(i64, i64)> = None;
        match t.fahrt {
            None => {
                if frei && im_auto && fa.lauf.is_none_or(|l| l.wo != crate::fahrten::Wo::Wagen) {
                    t.pause = t.pause.saturating_sub(1);
                    if t.pause == 0 && takt % 30 == 0 {
                        let blick = self.ansicht();
                        if let Some(f) = neuer(t, &daten, &netz, &lage, takt, blick.eye) {
                            t.fahrt = Some(f);
                            fa.begonnen = true;
                            if let Some(f) = t.fahrt.as_mut() {
                                f.koerper = koerper(&mut self.sim, f.ort);
                            }
                        }
                    }
                }
            }
            Some(mut f) => {
                f.steht = if tempo < 0.35 { f.steht.saturating_add(1) } else { 0 };
                let halt = &daten.halte[f.nach as usize];
                match f.phase {
                    Phase::Wartet => {
                        let d = weit(f.ort, lage.pos);
                        f.tempo = 0.0;
                        // (gesagt: the arm is up)
                        let nah = im_auto && d < WINKEN && !fa.lauf.is_some_and(|l| l.wo == crate::fahrten::Wo::Wagen);
                        if nah != (f.gesagt > 0) {
                            f.gesagt = u32::from(nah);
                            f.seit = takt;
                        }
                        let ziel = if d < 25.0 { atan2(f.ort.x - lage.pos.x, f.ort.z - lage.pos.z) } else { daten.halte[f.von as usize].gier };
                        f.gier = game::camera::wrap_angle(f.gier + clamp(game::camera::wrap_angle(ziel - f.gier), -2.5 * DT, 2.5 * DT));
                        boden(&mut f, &self.sim);
                        // the side they stand on; the car stands, its door is near
                        let lokal = lage.inverse_transform_point(f.ort);
                        f.seite = if lokal.x >= 0.0 { 1.0 } else { -1.0 };
                        let tuer = neben(&lage, f.seite * TUER_X, TUER_Z);
                        if nah && f.steht > 25 && weit(f.ort, tuer) < NEBEN && lokal.x.abs() > 1.0 && platz(&self.sim, tuer, f.koerper) {
                            f.phase = Phase::Kommt;
                            f.seit = takt;
                            f.gesagt = 0;
                        }
                        t.fahrt = Some(f);
                        if d > VERLOREN || !im_auto && takt.saturating_sub(f.seit) > 90 * 60 && d > 60.0 {
                            t.weg(&mut self.sim);
                            t.pause = 25 * 60;
                        }
                    }
                    Phase::Kommt => {
                        let tuer = neben(&lage, f.seite * TUER_X, TUER_Z);
                        let da = schritt(&mut f, tuer, 1.4, &self.sim);
                        if tempo > 0.6 || takt.saturating_sub(f.seit) > 20 * 60 {
                            // (it drove off: they stand where they are)
                            f.phase = Phase::Wartet;
                            f.seit = takt;
                        } else if da {
                            f.phase = Phase::Steigt(0);
                            f.seit = takt;
                            f.weg = 0.0;
                            if let Some(k) = f.koerper.take() {
                                self.sim.remove(k);
                            }
                        }
                        t.fahrt = Some(f);
                    }
                    Phase::Steigt(n) => {
                        auf(t, f.seite, tuer_auf(n as f64 / STEIGEN as f64));
                        f.phase = if n + 1 >= STEIGEN { Phase::Sitzt } else { Phase::Steigt(n + 1) };
                        f.v_alt = v;
                        f.a = Vec3::ZERO;
                        f.ort = lage.pos;
                        if f.phase == Phase::Sitzt {
                            f.seit = takt;
                            f.unruhe = 0.0;
                            t.sage(takt, &halt.wunsch, Vec::new(), 6);
                        }
                        t.fahrt = Some(f);
                    }
                    Phase::Sitzt => {
                        f.ort = lage.pos;
                        // ---- what they feel
                        let a = (v - f.v_alt) / DT;
                        f.v_alt = v;
                        f.a += (a - f.a) * 0.15;
                        let quer = sqrt(f.a.x * f.a.x + f.a.z * f.a.z);
                        let mehr = ((quer - RUHIG[0]).max(0.0) + (f.a.y.abs() - RUHIG[1]).max(0.0)) * DT;
                        f.unruhe += mehr;
                        f.jetzt = f.jetzt * (1.0 - DT / 1.5) + mehr;
                        let stand = f.steht > 30;
                        let rest = weit(lage.pos, halt.ort);
                        if f.jetzt > 0.45 && takt > f.klage + 9 * 60 {
                            let auf_dem_weg = self.orte.gelaende.ueber(lage.pos) - AUTO_HOCH > -0.09;
                            f.klage = takt;
                            f.jetzt = 0.0;
                            let k = wuerfel(&mut t.zufall) % 3;
                            let s = if auf_dem_weg { "Das war der Bordstein." } else { ["Sachte, bitte.", "Hoppla. Mein Hut!", "Wir haben doch Zeit."][k as usize] };
                            t.sage(takt, s, Vec::new(), 4);
                        } else if t.sagt.is_none() && im_auto && takt % 20 == 0 {
                            if let Some((nr, text, werte)) = hinweis(&netz, &lage, halt.ort, tempo, f.gesagt) {
                                f.gesagt = nr;
                                t.sage(takt, text, werte, 5);
                            }
                        }
                        // ---- there, or the player has left them
                        let verlassen = !im_auto && takt.saturating_sub(f.seit) > 60 && f.steht > 150 * 60;
                        if stand && (rest < AM_ZIEL || verlassen) {
                            // the pavement's side first
                            let l = lage.inverse_transform_point(halt.ort);
                            let erst = if l.x >= 0.0 { 1.0 } else { -1.0 };
                            let seite = [erst, -erst].into_iter().find(|&s| platz(&self.sim, neben(&lage, s * TUER_X, TUER_Z), None));
                            match seite {
                                Some(s) => {
                                    f.seite = s;
                                    f.phase = Phase::Aussteigt(0);
                                    f.seit = takt;
                                    if verlassen {
                                        f.lohn = f.lohn / 20 * 10;
                                        f.unruhe = 99.0;
                                        t.sage(takt, "Das letzte Stück gehe ich zu Fuß.", Vec::new(), 6);
                                    } else {
                                        let (tip, s) = trinkgeld(f.unruhe);
                                        t.sage(takt, s, Vec::new(), 7);
                                        f.jetzt = tip as f64;
                                    }
                                }
                                None if t.sagt.is_none() => t.sage(takt, "Hier geht die Tür nicht auf. Ein Stück weiter, bitte.", Vec::new(), 5),
                                None => {}
                            }
                        }
                        t.fahrt = Some(f);
                    }
                    Phase::Aussteigt(n) => {
                        auf(t, f.seite, tuer_auf(1.0 - n as f64 / STEIGEN as f64));
                        f.phase = Phase::Aussteigt(n + 1);
                        f.ort = neben(&lage, f.seite * TUER_X, TUER_Z);
                        if n + 1 >= STEIGEN {
                            f.phase = Phase::Geht;
                            f.seit = takt;
                            f.tempo = 0.0;
                            f.gier = game::camera::wrap_angle(gier_von_iso(&lage) + f.seite * core::f64::consts::FRAC_PI_2);
                            boden(&mut f, &self.sim);
                            f.koerper = koerper(&mut self.sim, f.ort);
                            bezahlt = Some((f.lohn, if f.unruhe < 90.0 { f.jetzt as i64 } else { 0 }));
                        }
                        t.fahrt = Some(f);
                    }
                    Phase::Geht => {
                        // first across the pavement, then to the door
                        let ziel = if weit(f.ort, halt.ort) > 2.0 && weit(f.ort, halt.tuer) > weit(halt.ort, halt.tuer) + 1.0 { halt.ort } else { halt.tuer };
                        let da = schritt(&mut f, ziel, 1.35, &self.sim) && ziel == halt.tuer;
                        if da || takt.saturating_sub(f.seit) > 45 * 60 {
                            f.phase = Phase::Hinein(0);
                            if let Some(k) = f.koerper.take() {
                                self.sim.remove(k);
                            }
                        }
                        t.fahrt = Some(f);
                    }
                    Phase::Hinein(n) => {
                        f.phase = Phase::Hinein(n + 1);
                        t.fahrt = if n >= 30 { None } else { Some(f) };
                        if n >= 30 {
                            t.pause = (35 + (wuerfel(&mut t.zufall) % 50) as u32) * 60;
                        }
                    }
                }
                if let Some((k, f)) = t.fahrt.and_then(|f| f.koerper.map(|k| (k, f))) {
                    self.sim.move_kinematic(k, Iso::at(f.ort + Vec3::new(0.0, 0.9, 0.0)), DT);
                }
            }
        }
        // (the first time somebody stands there)
        let winkt = fa.taxi.fahrt.is_some_and(|f| f.phase == Phase::Wartet && f.gesagt > 0);
        self.fahrten = Some(fa);
        if winkt && !self.story.flag("taxi.gesehen") {
            self.story_tun(alloc::vec![Effect::Set(String::from("taxi.gesehen"))]);
            self.melde("Am Straßenrand winkt jemand. Halten Sie daneben an.", Vec::new());
        }
        if let Some((lohn, tip)) = bezahlt {
            self.story_tun(alloc::vec![Effect::Earn(lohn + tip), Effect::Counter(String::from("taxi.zahl"), CounterOp::Add, 1)]);
        }
    }
}

/// is there room for a person on the ground there
pub(crate) fn platz(sim: &Simulation, ort: Vec3, wer: Option<BodyId>) -> bool {
    let Some((_, h)) = sim.world().ray_cast(ort + Vec3::new(0.0, 1.2, 0.0), Vec3::new(0.0, -1.0, 0.0), 2.4, &Filter::mask(EBENE_WELT)) else { return false };
    let mut im = Vec::new();
    let schau = Filter { mask: EBENE_WELT | EBENE_TUER | EBENE_LEUTE | EBENE_PANZER, exclude: wer };
    sim.world().overlap(&Shape::capsule(0.55, 0.26), &Iso::at(h.point + Vec3::new(0.0, 0.95, 0.0)), &schau, &mut im);
    im.is_empty()
}

/// somebody who wants to be driven: at a kerb some way off, ahead if there is one, to a place not too near and not too far
fn neuer(t: &mut Taxi, d: &Daten, n: &Netz, auto: &Iso, takt: u64, auge: Vec3) -> Option<Fahrt> {
    let gier = gier_von_iso(auto);
    let (s, c) = sincos(gier);
    // (first where the car can drive to on the way it is going)
    let von = wegweiser::stueck_bei(n, auto.pos, gier, 9.0)?;
    let mut da: Vec<(f64, u8)> = Vec::new();
    for (i, h) in d.halte.iter().enumerate() {
        let r = weit(h.ort, auto.pos);
        if r < KOMMT[0] || r > KOMMT[1] || weit(h.ort, auge) < KOMMT[0] {
            continue;
        }
        let vorn = ((h.ort.x - auto.pos.x) * -s + (h.ort.z - auto.pos.z) * -c) / r;
        da.push((r * (1.6 - vorn), i as u8));
    }
    da.sort_by(|a, b| a.0.total_cmp(&b.0));
    da.truncate(3);
    if da.is_empty() {
        return None;
    }
    let wo = da[(wuerfel(&mut t.zufall) % da.len() as u64) as usize].1;
    let start = &d.halte[wo as usize];
    // where to: a way of a few hundred metres from there
    let (hin, _) = wegweiser::spuren_bei(n, start.ort);
    // (the lane on their own side of the street: the nearest)
    let ab = hin.iter().min_by(|a, b| n.weg(Stueck::Spur(a.spur)).naechster([start.ort.x, start.ort.z]).abstand.total_cmp(&n.weg(Stueck::Spur(b.spur)).naechster([start.ort.x, start.ort.z]).abstand))?;
    let mut ziele: Vec<(u8, f64)> = Vec::new();
    for (i, h) in d.halte.iter().enumerate() {
        if i == wo as usize || weit(h.ort, start.ort) < 180.0 {
            continue;
        }
        if let Some(st) = wegweiser::strecke(n, (Stueck::Spur(ab.spur), ab.s), &wegweiser::spuren_bei(n, h.ort).0) {
            if st.laenge < 1100.0 && !st.wege.iter().any(|&w| n.wege[w as usize].art == Richtung::Wende) {
                ziele.push((i as u8, st.laenge));
            }
        }
    }
    if ziele.is_empty() {
        return None;
    }
    // (the way to them must exist, too)
    wegweiser::strecke(n, von, &hin)?;
    let (nach, meter) = ziele[(wuerfel(&mut t.zufall) % ziele.len() as u64) as usize];
    let wer = wuerfel(&mut t.zufall);
    let art = ARTEN[[0, 0, 1, 1, 2, 3, 4][(wer % 7) as usize]];
    Some(Fahrt { art, aussehen: (wer >> 8) as u32 & 0xffff, lohn: lohn(meter), ..gast(d, wo, nach, takt) })
}

/// a passenger at the kerb `von` who wants to go to `nach`
fn gast(d: &Daten, von: u8, nach: u8, takt: u64) -> Fahrt {
    let h = &d.halte[von as usize];
    Fahrt { phase: Phase::Wartet, seit: takt, art: Art::Buerger, aussehen: 0, von, nach, ort: h.ort, gier: h.gier, tempo: 0.0, weg: 0.0, seite: 1.0, lohn: 150, unruhe: 0.0, jetzt: 0.0, v_alt: Vec3::ZERO, a: Vec3::ZERO, steht: 0, gesagt: 0, klage: 0, koerper: None }
}

/// what the passenger says about the way now (the junction's way + 1, so that nothing is said twice)
fn hinweis(n: &Netz, auto: &Iso, ziel: Vec3, tempo: f64, gesagt: u32) -> Option<(u32, &'static str, Vec<String>)> {
    const DA: u32 = 1_000_000;
    const UM: u32 = 1_000_001;
    const GERADE: u32 = 1_000_002;
    let w = wegweiser::weisung(n, auto.pos, gier_von_iso(auto), ziel)?;
    if weit(auto.pos, ziel) < 45.0 && w.rest < 90.0 && !w.wenden {
        return (gesagt != DA).then(|| (DA, "Da vorn ist es schon.", Vec::new()));
    }
    if w.wenden {
        return (gesagt != UM).then(|| (UM, "Wir müssten umdrehen, wo Platz ist.", Vec::new()));
    }
    let Some((d, x)) = w.abbiegen else {
        return (gesagt != GERADE && gesagt < DA && w.rest > 120.0).then(|| (GERADE, "Jetzt immer geradeaus.", Vec::new()));
    };
    if x as u32 + 1 == gesagt {
        return None;
    }
    // (only when it is the next junction, in time to brake for it)
    let naechste = w.kreuzung.is_some_and(|k| k.1 == x);
    if !naechste || d > 38.0 + 6.0 * tempo {
        return (gesagt == 0 && d > 90.0).then(|| (GERADE, "Erst einmal geradeaus.", Vec::new()));
    }
    let nach = String::from(wegweiser::strasse_nach(n, x));
    let hier = &n.spuren[n.wege[x as usize].von as usize].strasse;
    let gleich = *hier == nach;
    Some((x as u32 + 1, match (n.wege[x as usize].art, gleich) {
        (Richtung::Links, false) => "Die nächste links, {}.",
        (Richtung::Rechts, false) => "Die nächste rechts, {}.",
        (Richtung::Links, true) => "Jetzt links herum.",
        (Richtung::Rechts, true) => "Jetzt rechts herum.",
        _ => "Hier bitte wenden.",
    }, if gleich { Vec::new() } else { alloc::vec![nach] }))
}
