// zug -- (wave 5, the story) the train of the arrival: a tank engine and two carriages that come in from the north, stand at the
// platform of Gerbersheim, leave southwards and are gone (content/zug: the models and their measures; the rails: stadt/einzel_plan.jfs)
//
//   Gleis         the near track's middle from north to south, and the measures of the train (zug_masse.jfs)
//   Zug           where its front is on it (s, metres from the track's first point), its speed, what it is at; a tick moves it: in
//                 with an even brake to the mark, standing, out with the pull of a small engine; whatever stands on the rails
//                 ahead makes it brake (nobody is run over), also when it has begun to leave
//   lage_lok(), lage_wagen(k)   the placements (y = 0 the top of the rail, +z ahead as the models are built), both axles on the track
//   radweg        the way its wheels have turned (m): the window turns wheels and rods by it
//
// Its bodies are kinematic boxes on EBENE_AUTO like the tram's.  The state is a few numbers and part of the story's save.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;

use game::save::{Reader, SaveError, Writer};
use physics::math::{atan2, sincos, sqrt};
use physics::{BodyId, Iso, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::ablauf::Summe;
use crate::daten::Daten;
use crate::gelaende::Gelaende;
use crate::spiel::DT;
use crate::umfeld::{Art, Hindernis};
use crate::weg::Weg;
use crate::welt::EBENE_AUTO;

pub const MASSE_JFS: &str = include_str!("../../content/zug/zug_masse.jfs");

/// the vehicles: the engine and the carriages behind it
pub const WAGEN: usize = 2;
pub const TEILE: usize = 1 + WAGEN;
/// the door the new arrival gets out of: the vehicle, the compartment from the front
pub const TUER: (usize, usize) = (1, 2);

/// it comes with this speed, brakes with this much, pulls away with so much up to this speed (m, s)
const TEMPO: f64 = 11.0;
const BREMSE: f64 = 0.62;
const ANZUG: f64 = 0.34;
const TEMPO_AUS: f64 = 13.0;
/// it stands at least so long (ticks) once it has come
pub const STEHT: u32 = 24 * 60;
/// for what is on the rails it brakes harder and keeps this distance
const NOT: f64 = 1.5;
const ABSTAND: f64 = 5.0;

/// the track and the train's measures
#[derive(Clone, Debug)]
pub struct Gleis {
    pub weg: Weg,
    /// the top of the rail over the line's ground (Gelaende::gleis)
    pub schiene: f64,
    pub gelaende: Arc<Gelaende>,
    /// where the engine's front buffers stand at the platform, along the track
    pub marke: f64,
    /// where it comes from and where it is gone (the front, along the track)
    pub von: f64,
    pub bis: f64,
    /// the engine: buffer face ahead of and behind its middle, its axles' distance; a carriage: half its length over the buffers
    pub lok: [f64; 3],
    pub wagen: f64,
    pub wagen_achsen: f64,
    pub lok_rad: f64,
    pub wagen_rad: f64,
    pub halb: [f64; 2],
}

impl Gleis {
    /// from the story's places (`gleis`) and the train's measures
    pub fn lesen(orte: &Daten, gelaende: &Arc<Gelaende>) -> Result<Gleis, String> {
        let g = orte.get("gleis").ok_or("gleis fehlt")?;
        let weg = g.get("weg").and_then(Weg::aus).ok_or("gleis.weg fehlt")?;
        let zahl = |n: &str| g.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("gleis.{n} fehlt"));
        let bei = |z: f64| weg.p.windows(2).zip(&weg.s).find(|(w, _)| z >= w[0][1] && z <= w[1][1]).map(|(w, s)| {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            s + (z - w[0][1]) / d[1] * sqrt(d[0] * d[0] + d[1] * d[1])
        });
        let (marke, von, bis) = (zahl("marke")?, zahl("von")?, zahl("bis")?);
        let (marke, von, bis) = (bei(marke).ok_or("gleis.marke")?, bei(von).ok_or("gleis.von")?, bei(bis).ok_or("gleis.bis")?);
        let m = Daten::lesen(MASSE_JFS).map_err(|e| format!("zug_masse.jfs: {e}"))?;
        let mz = |a: &str, n: &str| m.get(a).and_then(|v| v.get(n)).and_then(|v| v.zahl()).ok_or_else(|| format!("zug_masse.jfs: {a}.{n} fehlt"));
        let achsen = |a: &str| -> Result<f64, String> {
            let l = m.get(a).and_then(|v| v.get("achsen")).and_then(|v| v.liste()).ok_or_else(|| format!("zug_masse.jfs: {a}.achsen fehlt"))?;
            let (x, y) = (l.first().and_then(|v| v.zahl()), l.last().and_then(|v| v.zahl()));
            Ok((x.ok_or("achsen")? - y.ok_or("achsen")?).abs())
        };
        Ok(Gleis {
            marke,
            von,
            bis,
            schiene: m.get("schiene").and_then(|v| v.zahl()).ok_or("zug_masse.jfs: schiene fehlt")?,
            lok: [mz("lok", "vorn")?, mz("lok", "hinten")?, achsen("lok")?],
            wagen: mz("wagen", "puffer")?,
            wagen_achsen: achsen("wagen")?,
            lok_rad: mz("lok", "rad")?,
            wagen_rad: mz("wagen", "rad")?,
            halb: [mz("lok", "halb")?, mz("wagen", "halb")?],
            weg,
            gelaende: gelaende.clone(),
        })
    }

    /// the length along the track of the middle of a vehicle (0 the engine) behind the train's front
    pub fn mitte(&self, k: usize) -> f64 {
        if k == 0 { self.lok[0] } else { self.lok[0] + self.lok[1] + self.wagen * (2 * k - 1) as f64 }
    }

    /// the train's length
    pub fn lang(&self) -> f64 {
        self.lok[0] + self.lok[1] + 2.0 * self.wagen * WAGEN as f64
    }

    /// a vehicle's placement with the front at s
    pub fn lage(&self, s: f64, k: usize) -> Iso {
        let achsen = if k == 0 { self.lok[2] } else { self.wagen_achsen };
        let (p, gier) = self.weg.achsen(s - self.mitte(k), achsen);
        // (both axles on the rails: +z ahead goes down where the line does)
        let halb = 0.5 * achsen;
        let (_, c) = sincos(gier);
        let (v, h) = (self.gelaende.gleis(p[1] - c * halb), self.gelaende.gleis(p[1] + c * halb));
        let rot = Quat::from_axis_angle(Vec3::Y, gier + core::f64::consts::PI).mul(Quat::from_axis_angle(Vec3::X, -atan2(v - h, achsen)));
        Iso::new(Vec3::new(p[0], 0.5 * (v + h) + self.schiene, p[1]), rot)
    }
}

/// what it is at
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ein,
    /// at the platform for so many ticks
    Steht(u32),
    Aus,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zug {
    /// the front along the track, at the last tick, the speed
    pub s: f64,
    pub s_vor: f64,
    pub v: f64,
    pub phase: Phase,
    /// the acceleration of the last tick (the sound's, the smoke's: it works or it rolls)
    pub a: f64,
    /// the door the new arrival gets out of: wanted open, 0 shut .. 1 open
    pub offen: bool,
    pub tuer: f64,
    koerper: [Option<BodyId>; TEILE],
}

impl Zug {
    pub fn neu(g: &Gleis) -> Zug {
        Zug { s: g.von, s_vor: g.von, v: TEMPO, phase: Phase::Ein, a: 0.0, offen: false, tuer: 0.0, koerper: [None; TEILE] }
    }

    /// the way its wheels have turned since it was put on the track
    pub fn radweg(&self, g: &Gleis) -> f64 {
        self.s - g.von
    }

    /// it may leave from now on (else it stands until STEHT is over)
    pub fn abfahren(&mut self) {
        if let Phase::Steht(t) = &mut self.phase {
            *t = (*t).max(STEHT - 90);
        }
        self.offen = false;
    }

    /// how far it is to what stands on the rails ahead
    fn frei(&self, g: &Gleis, hs: &[Hindernis]) -> f64 {
        let mut frei = f64::INFINITY;
        for h in hs {
            if matches!(h.art, Art::Bahn) {
                continue;
            }
            let n = g.weg.naechster_in([h.ort.x, h.ort.z], (self.s - 1.0).max(0.0), (self.s + 160.0).min(g.weg.laenge()));
            let r = h.halb[0].max(h.halb[1]);
            if n.abstand < g.halb[0] + 0.25 + r && h.ort.y < g.gelaende.gleis(h.ort.z) + g.schiene + 1.0 && n.s > self.s {
                frei = frei.min(n.s - r - self.s);
            }
        }
        frei
    }

    /// a tick; false: it is gone
    pub fn tick(&mut self, g: &Gleis, hs: &[Hindernis]) -> bool {
        self.s_vor = self.s;
        // (the door by a hand: open in a second, shut in one; it does not leave with it open)
        let t = if self.offen && matches!(self.phase, Phase::Steht(_)) { 1.0 } else { 0.0 };
        self.tuer = (self.tuer + if t > self.tuer { DT } else { -DT }).clamp(0.0, 1.0);
        let soll = match self.phase {
            Phase::Ein => {
                let rest = (g.marke - self.s).max(0.0);
                // (the even brake to the mark, the last hand's breadth at a crawl)
                sqrt(2.0 * BREMSE * rest).max(if rest > 0.005 { 0.12 } else { 0.0 }).min(TEMPO)
            }
            Phase::Steht(t) => {
                self.phase = if t >= STEHT { Phase::Aus } else { Phase::Steht(t + 1) };
                0.0
            }
            Phase::Aus => (self.v + ANZUG * DT * (1.0 - self.v / (1.35 * TEMPO_AUS))).min(TEMPO_AUS),
        };
        let frei = (self.frei(g, hs) - ABSTAND).max(0.0);
        let soll = soll.min(sqrt(2.0 * NOT * frei));
        let v = soll.max(self.v - 2.2 * DT);
        self.a = (v - self.v) / DT;
        let mut s = self.s + v * DT;
        self.v = v;
        if self.phase == Phase::Ein && s >= g.marke - 0.005 {
            s = g.marke;
            self.v = 0.0;
            self.phase = Phase::Steht(0);
        }
        self.s = s;
        self.s < g.bis + g.lang()
    }

    /// its bodies where it is now
    pub fn koerper_setzen(&mut self, g: &Gleis, sim: &mut Simulation) {
        for k in 0..TEILE {
            let kasten = |s: f64| {
                let l = g.lage(s, k);
                // (the box from a step above the ballast to the roof, over the buffers; the engine's frame is not even about its middle)
                Iso::new(l.transform_point(Vec3::new(0.0, 1.85, if k == 0 { 0.5 * (g.lok[0] - g.lok[1]) } else { 0.0 })), l.rot)
            };
            let halb = if k == 0 { Vec3::new(g.halb[0], 1.6, 0.5 * (g.lok[0] + g.lok[1])) } else { Vec3::new(g.halb[1], 1.6, g.wagen) };
            if self.koerper[k].is_none() {
                self.koerper[k] = sim.add(RigidBody::kinematic(Shape::cuboid(halb), kasten(self.s_vor)).with_layers(EBENE_AUTO, u32::MAX)).ok();
            }
            if let Some(b) = self.koerper[k] {
                sim.move_kinematic(b, kasten(self.s), DT);
            }
        }
    }

    pub fn weg(&mut self, sim: &mut Simulation) {
        for k in &mut self.koerper {
            if let Some(b) = k.take() {
                sim.remove(b);
            }
        }
    }

    pub fn schreiben(&self, w: &mut Writer) {
        w.f64(self.s);
        w.f64(self.s_vor);
        w.f64(self.v);
        w.f64(self.a);
        w.bool(self.offen);
        w.f64(self.tuer);
        let (p, t) = match self.phase {
            Phase::Ein => (0, 0),
            Phase::Steht(t) => (1, t),
            Phase::Aus => (2, 0),
        };
        w.u8(p);
        w.u32(t);
    }

    pub fn lesen(r: &mut Reader<'_>, g: &Gleis) -> Result<Zug, SaveError> {
        let (s, s_vor, v, a) = (r.finite()?, r.finite()?, r.finite()?, r.finite()?);
        let (offen, tuer) = (r.bool()?, r.finite()?.clamp(0.0, 1.0));
        let (p, t) = (r.u8()?, r.u32()?);
        let ende = g.weg.laenge();
        if !(0.0..=ende).contains(&s) || !(0.0..=ende).contains(&s_vor) || !(0.0..=40.0).contains(&v) {
            return Err(r.malformed("zug"));
        }
        let phase = match p {
            0 => Phase::Ein,
            1 => Phase::Steht(t),
            2 => Phase::Aus,
            _ => return Err(r.malformed("zug")),
        };
        Ok(Zug { s, s_vor, v, phase, a, offen, tuer, koerper: [None; TEILE] })
    }

    pub fn summe(&self, m: &mut Summe) {
        m.f(self.s);
        m.f(self.v);
    }

    /// its obstacles for the town's life
    pub fn hindernisse(&self, g: &Gleis, out: &mut alloc::vec::Vec<Hindernis>) {
        for k in 0..TEILE {
            let l = g.lage(self.s, k);
            let lang = if k == 0 { 0.5 * (g.lok[0] + g.lok[1]) } else { g.wagen };
            let vorn = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
            out.push(Hindernis { art: Art::Wagen, nr: 100 + k as u32, ort: l.pos, gier: crate::spiel::gier_von_iso(&l) + core::f64::consts::PI, halb: [g.halb[if k == 0 { 0 } else { 1 }], lang], tempo: vorn * self.v });
        }
    }
}
