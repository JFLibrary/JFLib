// wurf -- (Munster) hand grenades: what the player throws on foot on the training area
//
//   WUERFE     the kinds: a splinter grenade, a smoke grenade (their models: content/geraet/, baked as munster_NAME)
//   Geworfen   one on its way: it flies, bounces, rolls out and lies; its fuse burns from the throw on
//   Gefecht    werfen puts one into the world, wuerfe_tick moves them all, bursts them, lets them smoke
//
// The keys 4 and 5 throw (schuetze.rs: the weapon goes down for the throw and comes up again).  A grenade is a point with a radius that
// bounces off what the ray before it meets; it is no body of the simulation, so nothing is pushed by it before it bursts.

use alloc::vec::Vec;

use physics::math::sqrt;
use physics::{Filter, Quat, Simulation, Vec3};

use crate::beschuss::{strahl, Ziel};
use crate::gefecht::{Gefecht, ZU_FUSS};
use crate::spiel::DT;
use crate::umfeld::{Laut, LautArt};
use crate::waffen::{Munition, Waffe, GRANATE_40};
use crate::welt::EBENE_WELT;

/// a kind of hand grenade
pub struct Wurfart {
    /// its model's file, its name
    pub datei: &'static str,
    pub name: &'static str,
    /// its body's half width and half height (m)
    pub halb: Vec3,
    /// how many he carries; from the throw to the burst or the first smoke (s)
    pub vorrat: u32,
    pub zuender: f64,
    pub raucht: bool,
}

pub const WUERFE: [Wurfart; 2] = [
    Wurfart { datei: "dm51a1", name: "Handgranate", halb: Vec3 { x: 0.029, y: 0.053, z: 0.029 }, vorrat: 4, zuender: 4.0, raucht: false },
    Wurfart { datei: "nebelhandgranate", name: "Nebelhandgranate", halb: Vec3 { x: 0.031, y: 0.066, z: 0.031 }, vorrat: 2, zuender: 1.6, raucht: true },
];

/// the splinter grenade's burst: wider than the 40-mm grenade's, against thin steel only
pub const HANDGRANATE: Waffe = Waffe { name: "Handgranate", munition: Munition::Spreng, kaliber: 57.0, durchschlag: 10.0, v0: 18.0, wirkung: 0.26, spreng: 4.5, ladung: 0.06, scharf: 0.0, ..GRANATE_40 };

/// how fast one leaves the hand (m/s), how far above the view (the tangent), how long it smokes, a new cloud every (s)
pub const TEMPO: f64 = 18.0;
pub const HOCH: f64 = 0.20;
const RAUCHT: f64 = 32.0;
const WOLKE: f64 = 8.0;
/// how many there may be at once
pub const PLAETZE: usize = 8;
/// what it keeps of its speed across and along what it hits; slower than this it lies (m/s)
const PRALL: f64 = 0.30;
const REIBT: f64 = 0.62;
const LIEGT: f64 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geworfen {
    pub nr: u32,
    pub art: u8,
    pub ort: Vec3,
    pub v: Vec3,
    /// how it is turned, how fast it turns (rad/s about a level axis)
    pub dreh: Quat,
    achse: Vec3,
    pub seit: f64,
    pub liegt: bool,
    wolken: u32,
}

/// upright along `quer`: on its side
fn liegend(quer: Vec3) -> Quat {
    let q = Vec3::Y + quer;
    let a = Vec3::Y.cross(quer).normalize_or_zero();
    if a == Vec3::ZERO || q == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_axis_angle(a, core::f64::consts::FRAC_PI_2) }
}

impl Gefecht {
    /// one leaves the hand
    pub fn werfen(&mut self, art: u8, ort: Vec3, v: Vec3) -> Option<u32> {
        let k = self.wuerfe.iter().position(|w| w.is_none())?;
        self.geworfen += 1;
        let quer = Vec3::Y.cross(v).normalize_or_zero();
        self.wuerfe[k] = Some(Geworfen { nr: self.geworfen, art, ort, v, dreh: Quat::IDENTITY, achse: quer * 9.0, seit: 0.0, liegt: false, wolken: 0 });
        Some(self.geworfen)
    }

    /// the grenades' way in this tick
    pub(crate) fn wuerfe_tick(&mut self, sim: &mut Simulation, laute: &mut Vec<Laut>) {
        if self.wuerfe.iter().all(|w| w.is_none()) {
            return;
        }
        let ziele = self.ziele(sim);
        for k in 0..PLAETZE {
            let Some(mut w) = self.wuerfe[k] else { continue };
            let a = &WUERFE[w.art as usize];
            w.seit += DT;
            let vorher = w.ort;
            fliegt(&mut w, a, sim, &ziele);
            // (water: it splashes in, sinks slowly; under it nothing smokes)
            let spiegel = self.wasser.as_ref().and_then(|g| g.spiegel(w.ort.x, w.ort.z)).filter(|s| *s > w.ort.y);
            if let Some(s) = spiegel {
                w.v = w.v * (1.0 - 3.5 * DT);
                if vorher.y >= s {
                    self.melden(crate::gefecht::Was::Wasser, Vec3::new(w.ort.x, s, w.ort.z), Vec3::Y, -Vec3::Y, None);
                    self.gross(0.25);
                }
            }
            let ertrunken = spiegel.is_some_and(|s| s - w.ort.y > 0.12);
            let aus = w.seit >= if a.raucht { a.zuender + RAUCHT } else { a.zuender } || w.ort.y < -200.0;
            if !a.raucht && w.seit >= a.zuender {
                self.sprengen(sim, w.ort + Vec3::new(0.0, 0.10, 0.0), &HANDGRANATE, ZU_FUSS, None, 0x4847_0000 + w.nr, laute);
            }
            if a.raucht && !ertrunken && w.seit >= a.zuender + WOLKE * w.wolken as f64 && w.seit < a.zuender + RAUCHT - 0.5 * WOLKE {
                if w.wolken == 0 {
                    laute.push(Laut { art: LautArt::Gedaempft, ort: w.ort });
                }
                w.wolken += 1;
                self.nebel.push(crate::nebel::Nebelwolke::neu(w.ort));
            }
            self.wuerfe[k] = if aus { None } else { Some(w) };
        }
    }
}

fn fliegt(w: &mut Geworfen, a: &Wurfart, sim: &Simulation, ziele: &[Ziel]) {
    let r = a.halb.x;
    if w.liegt {
        // (what it lay on is gone or has driven away: it falls)
        if sim.world().ray_cast(w.ort, -Vec3::Y, r + 0.06, &Filter::mask(EBENE_WELT)).is_none() && strahl(sim, ziele, None, w.ort, -Vec3::Y, r + 0.06).is_none() {
            w.liegt = false;
        }
        return;
    }
    w.v.y -= 9.81 * DT;
    let mut rest = DT;
    // (at most three walls in a tick)
    for _ in 0..3 {
        let l = w.v.length();
        if l * rest < 1e-9 {
            break;
        }
        let d = w.v * (1.0 / l);
        let Some(t) = strahl(sim, ziele, None, w.ort, d, l * rest + r) else {
            w.ort = w.ort + d * (l * rest);
            break;
        };
        // (the side it came from)
        let n = if t.normal.dot(d) > 0.0 { -t.normal } else { t.normal };
        let weg = (t.t - r).max(0.0);
        w.ort = w.ort + d * weg;
        // (a ray along the ground meets it far before the grenade's side does: never nearer than its radius)
        let tief = r - (w.ort - t.ort).dot(n);
        if tief > 0.0 {
            w.ort = w.ort + n * tief;
        }
        let vn = w.v.dot(n);
        let laengs = w.v - n * vn;
        w.v = laengs * REIBT - n * (vn * PRALL);
        w.achse = n.cross(w.v) * (0.6 / r).min(14.0);
        if n.y > 0.7 && w.v.length() < LIEGT {
            let quer = Vec3::new(w.achse.x, 0.0, w.achse.z).normalize_or_zero();
            (w.liegt, w.v, w.achse) = (true, Vec3::ZERO, Vec3::ZERO);
            w.dreh = liegend(if quer == Vec3::ZERO { Vec3::X } else { quer });
            return;
        }
        rest -= weg / l;
        if rest <= 0.0 {
            break;
        }
    }
    let (q, s) = (w.achse, w.achse.length());
    if s > 1e-6 {
        w.dreh = Quat::from_axis_angle(q * (1.0 / s), s.min(20.0) * DT).mul(w.dreh).normalize();
    }
}

/// how far a throw goes over level ground from the hand's height (m), for the display and the tests
pub fn weite(steigung: f64, hoehe: f64) -> f64 {
    let l = sqrt(1.0 + steigung * steigung);
    let (vx, vy) = (TEMPO / l, TEMPO * steigung / l);
    vx * (vy + sqrt(vy * vy + 2.0 * 9.81 * hoehe)) / 9.81
}
