// fahrwerk -- (Munster) how what drives on wheels of its own stands on its springs, holds the road and is steered (panzer.rs has the tracks,
// anhaenger.rs what is pulled).  t_fahrwerk.rs measures every one of them.
//
//   schwerpunkt   how high its weight lies
//   einschlagen   the steering: the keyboard knows only all or nothing, so the wheels go as far as the speed allows, not at once, and
//                 back sooner than out
//   raeder        a tick of its wheels: the springs, the stabilisers, the tyres
//
// What makes it fall over or break away, and what is done about it (2026-12-22; before that the light cars tipped over at a touch of A or D):
//
//   the pull      the steering went as far as the tyres hold at most, within three ticks: a blow to the side.  Now it asks for PULL, a good
//                 deal less than they hold, and takes a third of a second and more for it
//   the lever     the tyres pulled at the ground, a good 0.7 m below the weight, with nothing against the roll but the springs.  On level
//                 ground they pull now nearer to the weight's height (an axle's roll centre), and a stabiliser joins the two wheels of an
//                 axle.  On a steep slope the force stays at the ground: there it can still fall over
//   the slide     a tyre held with all it had against every slide, however small, until it held no more: front and back gave way at the same
//                 moment.  Now it holds the more the more it runs askew, up to PEAK, and the back ones hold a little more than the front
//                 ones: too fast, it goes wide, its tail stays where it is
//   the driver    where the tail comes round all the same, on a slope or after a jump, he steers against it, as anybody would
//   both          what a tyre pushes along it cannot hold across.  The brake lets the wheels roll enough to steer; the handbrake does not, and
//                 with the steering held the tail comes round: that is the way to slide on purpose

use physics::math::{atan2, clamp, sqrt};
use physics::{Aabb, BodyId, Filter, Iso, Nearby, Shape, Simulation, Vec3};

use crate::bauart::{Bauart, ACHSEN};
use crate::munster::Gelaende;
use crate::panzer::{dreh, hin, Panzer, VORN};
use crate::spiel::DT;
use crate::uhren::{messe, zaehle, Uhr};
use crate::welt::{EBENE_DECK, EBENE_TUER, EBENE_WELT};

/// what a tyre holds on concrete (its share of the weight on it), the front ones' and the rear ones' part of that
const HAELT: f64 = 0.85;
const VORN_HINTEN: [f64; 2] = [0.92, 1.0];
/// it holds most when it runs so far askew (radians: the front ones, the rear ones); far beyond that a little less
const PEAK: [f64; 2] = [0.125, 0.095];
const JENSEITS: f64 = 0.90;
/// creeping it does not slide at all; from the second speed on the angle counts alone (m/s)
const KRIECHT: [f64; 2] = [3.0, 7.0];
/// with the handbrake drawn and the steering held the rear wheels hold this part of it across
const HANDBREMSE: f64 = 0.44;
/// the sideways pull the steering asks for (m/s²): a light car, a heavy lorry, and from which mass to which it goes over (kg)
const ZUG: [f64; 2] = [4.8, 3.5];
const SCHWER: [f64; 2] = [5_000.0, 24_000.0];
/// fast it asks for a little less: so much less from the second speed on (m/s)
const ZAHM: f64 = 0.20;
const SCHNELL: [f64; 2] = [16.0, 32.0];
/// backing up it is steered as if it were so much faster (m/s)
const ZURUECK: f64 = 1.5;
/// from which slide of the tail on the driver steers against it, how much of the rest (radians)
const GEGEN: [f64; 2] = [0.055, 0.8];
/// the part of the weight's height at which the tyres pull on level ground, light and heavy; from which slope on they pull at the ground
/// (cosines)
const HEBEL: [f64; 2] = [0.28, 0.05];
const EBEN: [f64; 2] = [0.970, 0.900];
/// the stabiliser: its part of an axle's springs, light and heavy (a lorry's frame twists and gives way: it leans on its springs alone); the damping of the roll and of the
/// springs against the model's
const STABIL: [f64; 2] = [0.45, 0.0];
const DAEMPFT: [f64; 2] = [0.80, 1.25];

/// so steeply the hull's underside rises before the front axle and behind the rear one
const BUG: f64 = 0.25;

/// what a tyre holds on heather, grass, sand, earth, against concrete
const BODEN: [f64; 4] = [0.80, 0.86, 0.66, 0.76];

/// what lies under a vehicle on wheels lets its tyres hold that much
pub fn am_boden(p: &mut Panzer, g: &Gelaende, ort: Vec3) {
    // (concrete, and whatever stands above the ground: a bridge, a ramp, a hold)
    p.griff_boden = if g.beton_da(ort.x, ort.z) || ort.y > g.hoehe(ort.x, ort.z) + 0.8 {
        1.0
    } else {
        g.boden(ort.x, ort.z).iter().zip(BODEN).map(|(&a, k)| a as f64 * k).sum::<f64>() / 255.0
    };
}

/// 0 at a, 1 at b, between them on a line
fn anteil(a: f64, b: f64, x: f64) -> f64 {
    clamp((x - a) / (b - a), 0.0, 1.0)
}

/// 0 a light car .. 1 a heavy lorry
fn schwer(b: &Bauart) -> f64 {
    anteil(SCHWER[0], SCHWER[1], b.w.masse)
}

fn misch(v: [f64; 2], u: f64) -> f64 {
    v[0] + (v[1] - v[0]) * u
}

/// how far below its hook a hull's rear edge lies at least (m; a drawbar's eye is 0.12 thick to each side of its middle)
const UNTER_HAKEN: f64 = 0.26;

/// how far below the middle of its box the weight of what stands on wheels lies: so low that its tyres slide before it falls over
pub(crate) fn schwerpunkt(b: &Bauart) -> f64 {
    (b.spur_je[0] / 1.05 - b.mitte.y).min(-0.12)
}

/// the hull's box, its underside rising before the front axle and behind the rear one: it comes over a bank or a crater's rim as the real one
/// does instead of running its lower edge into it
pub(crate) fn wanne(b: &Bauart) -> Option<Shape> {
    Shape::hull_from_points(&kanten(b, true)).ok()
}

/// how far its underside lies under the middle of its box, so far before that (kanten)
pub(crate) fn unten(b: &Bauart, z: f64) -> f64 {
    let h = b.halb;
    let (vorn, hinten) = ((b.achsen[0] - b.mitte.z).min(h.z), (b.achsen[b.n() - 1] - b.mitte.z).max(-h.z));
    let frei = if z > vorn { z - vorn } else { (hinten - z).max(0.0) };
    h.y - (BUG * frei).min(0.8 * h.y)
}

/// ... its corners (`oben`: those of its upper side too)
pub(crate) fn kanten(b: &Bauart, oben: bool) -> alloc::vec::Vec<Vec3> {
    let h = b.halb;
    let (vorn, hinten) = (b.achsen[0] - b.mitte.z, b.achsen[b.n() - 1] - b.mitte.z);
    let mut p = alloc::vec::Vec::with_capacity(32);
    for x in [h.x, -h.x] {
        for (achse, ende) in [(vorn.min(h.z), h.z), (hinten.max(-h.z), -h.z)] {
            let mut hebt = (BUG * (ende - achse).abs()).min(0.8 * h.y);
            if let Some(q) = b.haken.filter(|_| ende < 0.0) {
                // (behind a hook the edge stays below it: the eye of what it backs up to meets the tail and does not slide in under it)
                hebt = hebt.min((q.y - UNTER_HAKEN - (b.mitte.y - h.y)).max(0.0));
            }
            if oben {
                p.push(Vec3::new(x, h.y, ende));
            }
            p.extend([Vec3::new(x, hebt - h.y, ende), Vec3::new(x, -h.y, achse)]);
        }
    }
    p
}

/// Before the wheels feel for the ground: the bodies round all of them, looked up together.  Each wheel does it with two to six short rays,
/// and with hundreds of vehicles every one of them walked the trees of all the world's bodies (2026-12-24: 2600 rays a tick in a fight).
/// `hoch`: from where to where the rays go in the hull's frame, `rand`: how far beside and before a wheel's middle
pub(crate) fn spueren(nahe: &mut Nearby, sim: &Simulation, l: &Iso, b: &Bauart, hoch: [f64; 2], rand: [f64; 2], filter: &Filter) {
    let n = b.n();
    let x = b.spur_je[..n].iter().fold(0.0, |a: f64, x| a.max(x.abs())) + rand[0];
    let (von, bis) = b.achsen[..n].iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b): (f64, f64), z| (a.min(*z), b.max(*z)));
    let mut kasten = Aabb::EMPTY;
    for k in 0..8 {
        let z = if k & 1 == 0 { von - rand[1] } else { bis + rand[1] };
        kasten = kasten.add_point(l.transform_point(Vec3::new(if k & 2 == 0 { -x } else { x }, hoch[k >> 2], z)));
    }
    nahe.look(sim.world(), &kasten, SPIELRAUM, filter);
}

/// how far over its hub a civil car's wheel feels for the ground
const UEBER_NABE: f64 = 0.12;

/// what stands still is looked up for so much more on every side (m): a fast one looks again every few ticks
const SPIELRAUM: f64 = 1.0;

/// how much a tyre holds that runs so far askew (1: all it can)
fn halt(schraeg: f64, peak: f64) -> f64 {
    let x = schraeg / peak;
    if x < 1.0 { x * (1.5 - 0.5 * x * x) } else { 1.0 - (1.0 - JENSEITS) * ((x - 1.0) / 3.0).min(1.0) }
}

/// ... and how far askew it runs to hold that much
fn schraeglauf(haelt: f64, peak: f64) -> f64 {
    let h = haelt.clamp(0.0, 0.95);
    let mut x = h / 1.5;
    for _ in 0..6 {
        x = (h + 0.5 * x * x * x) / 1.5;
    }
    x * peak
}

/// a wheel on the ground: how deep it is in its springs, the place, the ground's normal, how fast it moves there
#[derive(Clone, Copy)]
struct Rad {
    /// the body it stands on
    wer: BodyId,
    druck: f64,
    hoch: f64,
    p: Vec3,
    normal: Vec3,
    v: Vec3,
}

impl Panzer {
    /// how far the wheels go at most at this speed (radians)
    pub fn einschlag(&self, v: f64) -> f64 {
        let b = &self.bau;
        // (a civil car as its kind is driven, and no harder than the ground holds: gefahren.rs)
        let zug = b.zivil.as_ref().map_or(misch(ZUG, schwer(b)), |z| z.fahrart.zug.min(0.80 * HAELT * 9.81 * self.griff_boden));
        let zug = zug * (1.0 - ZAHM * anteil(SCHNELL[0], SCHNELL[1], v.abs())) * (1.0 + 0.5 * self.handbremse);
        // (the front tyres run askew a little more than the rear ones: that much farther)
        let [vorn, hinten] = [0, 1].map(|k| schraeglauf(zug / (HAELT * 9.81 * VORN_HINTEN[k]), PEAK[k]));
        // (rear wheels that steer against the front ones turn it as well)
        let gegen = if b.lenken.contains(&0.0) { 1.0 } else { 1.0 - b.rad_lenkt(b.n() - 1, 1.0, self.lenk_gegen) };
        b.einschlag.min((atan2(b.radstand() * zug, (v * v).max(1e-6)) + vorn - hinten) / gegen)
    }

    /// the steering follows the hand: `seite` -1 left .. 1 right, `v` the speed ahead
    pub(crate) fn einschlagen(&mut self, seite: f64, v: f64) {
        // (steered against the front ones the rear wheels turn it on the spot at a walk; fast they would throw it round: there they stand straight)
        if let Some([a, b]) = self.bau.gegen_bis {
            self.lenk_gegen = hin(self.lenk_gegen, 1.0 - anteil(a, b, v.abs()), DT);
        }
        // (backing up the steered wheels run behind: the wheels go back before the speed asks for it)
        let ganz = self.einschlag(if v < 0.0 { v - ZURUECK * clamp(-v, 0.0, 1.0) } else { v });
        let rutscht = self.schraeg - clamp(self.schraeg, -GEGEN[0], GEGEN[0]);
        let gegen = if self.handbremse > 0.0 || v < 2.5 { 0.0 } else { GEGEN[1] * rutscht };
        let soll = clamp(-clamp(seite, -1.0, 1.0) * ganz + gegen, -self.bau.einschlag, self.bau.einschlag);
        let ganz = ganz.max(gegen.abs());
        // (out to its stop in a third of a second and more, the faster it drives the longer; back sooner)
        let zurueck = soll.abs() < self.lenk.abs() || soll * self.lenk < 0.0;
        let zeit = (0.30 + 0.012 * v.abs()) * (1.0 + 0.5 * schwer(&self.bau)) * if !zurueck { 1.0 } else if v < -0.5 { 0.35 } else { 0.6 };
        let schritt = (ganz / zeit).min(1.1) * DT;
        // (the last bit softly)
        let rest = soll - self.lenk;
        self.lenk += clamp(rest * 0.22, -schritt, schritt);
        if (soll - self.lenk).abs() < 1e-5 {
            self.lenk = soll;
        }
    }

    /// the springs and the tyres of what drives on wheels.  `fein`: every wheel feels its way with six rays; `bremst`: all wheels are held at the
    /// speed the driver wants
    pub(crate) fn raeder(&mut self, sim: &mut Simulation, l: &Iso, fein: bool, bremst: bool) {
        let _zeit = messe(Uhr::Raeder);
        let b = self.bau.clone();
        let n = b.n();
        let (up, ahead) = (l.rot.rotate(Vec3::Y), l.rot.rotate(VORN));
        let teil = b.w.masse / (2.0 * n as f64);
        let (rr, ry) = (b.rolle_r, b.rolle_y);
        let filter = Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_DECK);
        // (the six places under a wheel: along its rim, on two lines across it)
        let (dz, dx) = (0.675 * rr, 0.234 * b.breite);
        let stellen = [(0.0, dx), (0.0, -dx), (-dz, dx), (dz, dx), (-dz, -dx), (dz, -dx)];
        let stellen = &stellen[..if fein { 6 } else { 2 }];
        zaehle(Uhr::StrahlFeder, 2 * n * stellen.len());
        // (schwimmbruecke.rs) its floats out, a floating bridge's link has drawn its wheels up: they do not stand on the bank
        let oben = self.ponton.as_ref().is_some_and(|q| q.schwimmt && q.aus);
        // ---- where the ground is under each
        let mut raeder = [[None::<Rad>; ACHSEN]; 2];
        let mut platten = [[None::<(physics::BodyId, f64)>; ACHSEN]; 2];
        // (a civil car's wheel does not get onto what is higher than its hub: a crate, a dustbin.  What the others drive over is meant)
        let zivil = self.zivil.is_some();
        let ab = if zivil { UEBER_NABE } else { 0.45 };
        let lang = ab + ry + b.aus + 0.02;
        spueren(&mut self.nahe, sim, l, &b, [ry + ab - lang, ry + ab], [dx, dz], &filter);
        let halb = 0.5 * (b.achsen[0] + b.achsen[n - 1]);
        // (tieflader.rs: what it stands on where that drives itself; what lies on its saddle)
        let unterlage = self.unterlage;
        let mut sattel = crate::tieflader::unter_dem_sattel(&b, self.auflast);
        // (abschleppen.rs: what lies on its lift arm)
        for (s, h) in sattel.iter_mut().zip(crate::abschleppen::unter_dem_hubarm(&b, self.hublast)) {
            *s *= h;
        }
        for (s, kette) in self.ketten.iter_mut().enumerate() {
            for (i, r) in kette.rollen.iter_mut().enumerate().take(n) {
                let (x, z) = (if s == 0 { b.spur_je[i] } else { -b.spur_je[i] }, b.achsen[i]);
                // (a flat tyre stands a fifth of its height lower)
                let platt = if self.schaden.reifen & 1 << (2 * i + s) != 0 { 0.20 * rr } else { 0.0 };
                // (cobbles, furrows, tufts under a civil car: gefahren.rs)
                let platt = platt - self.zivil.as_ref().map_or(0.0, |f| { let p = l.transform_point(Vec3::new(x, 0.0, z)); f.rau(p.x, p.z) });
                if oben {
                    (r.hub, r.traegt) = (hin(r.hub, b.ein, 0.15 * DT), false);
                    continue;
                }
                let (mut hoch, mut normal, mut wer) = (f64::NEG_INFINITY, up, self.koerper);
                for &(dz, dx) in stellen {
                    let von = l.transform_point(Vec3::new(x + dx, ry + ab, z + dz));
                    let trifft = crate::welt::nah_unter_dem_rad(&self.nahe, sim.world(), von, -up, lang, &filter, b.ueber_bruestung());
                    // (in something that high: what is under that)
                    let trifft = trifft.and_then(|(id, h)| if zivil && h.t <= 0.0 { crate::welt::unter_dem_rad(sim.world(), von, -up, lang, &filter.excluding(id), false) } else { Some((id, h)) });
                    if let Some((id, h)) = trifft {
                        let y = ab - h.t + sqrt(rr * rr - dz * dz) - platt;
                        if y > hoch && h.normal.dot(up) > 0.3 {
                            (hoch, normal, wer) = (y, h.normal, id);
                        }
                    }
                }
                // (hanging free it drops to its stop)
                // (... an axle that lies on a fork does not drop)
                let ab = if self.am_hubarm && i == 0 { 0.0 } else { -b.aus };
                r.hub = hin(r.hub, if hoch > ab { hoch.min(b.ein) } else { ab }, 1.8 * DT);
                r.traegt = false;
                let druck = hoch + b.ruhe;
                if druck > 0.0 {
                    let p = l.transform_point(Vec3::new(x, ry + hoch - rr, z));
                    // (schwimmbruecke.rs) on a plate of a floating bridge: over that it rolls, that it pushes down
                    let platte = crate::schwimmbruecke::platte(sim, wer).map(|m| (wer, m));
                    let schwankt = platte.and_then(|(id, _)| sim.velocity_at(id, p)).unwrap_or(Vec3::ZERO);
                    if platte.is_some() {
                        self.unter = schwankt;
                    }
                    platten[s][i] = platte;
                    // (on a deck that drives: against that)
                    let boden = if unterlage.is_some_and(|u| u.deck == wer) { unterlage.map_or(Vec3::ZERO, |u| sim.velocity_at(u.traeger, p).unwrap_or(Vec3::ZERO) - u.zieht) } else { schwankt };
                    raeder[s][i] = Some(Rad { wer, druck: druck.min(b.ein + b.ruhe), hoch, p, normal, v: sim.velocity_at(self.koerper, p).unwrap_or(Vec3::ZERO) - boden });
                }
            }
        }
        // ---- its tail against the way it points
        let hinten = l.transform_point(Vec3::new(0.0, 0.0, b.drehachse()));
        let v = sim.velocity_at(self.koerper, hinten).unwrap_or(Vec3::ZERO) - self.unter;
        let am_boden = raeder.iter().flatten().flatten().count();
        self.schraeg = if am_boden < 3 || v.dot(ahead) < 2.5 { 0.0 } else { atan2(v.dot(l.rot.rotate(Vec3::X)), v.dot(ahead)) };
        // ---- the differentials: round a bend each driven wheel rolls its own way, and the motor pushes them all alike, by how far the
        // middle is from the speed it wants
        let mitte = sim.velocity_at(self.koerper, l.pos).map_or(0.0, |v| (v - self.unter - self.boden_tempo(sim, None, l.pos)).dot(ahead));
        let last = schwer(&b);
        let (stabil, daempfer) = (misch(STABIL, last), b.daempfer * DAEMPFT[1]);
        let gewicht = b.mitte.y + schwerpunkt(&b);
        // (what a step's gravity will do down a slope is held already: it does not creep)
        let faellt = Vec3::Y * (9.81 * DT);
        let mut stoesse = [(Vec3::ZERO, Vec3::ZERO, None::<BodyId>); 4 * ACHSEN];
        let mut zahl = 0;
        for i in 0..n {
            let feder = b.feder * b.feder_je[i] * sattel[i];
            let daempfer = daempfer * sattel[i];
            let tief = |s: usize| raeder[s][i].map_or(0.0, |r| r.druck);
            let sinkt = |s: usize| raeder[s][i].map_or(0.0, |r| r.v.dot(up));
            let gegen = stabil * feder * (tief(0) - tief(1)) - DAEMPFT[0] * b.daempfer * (sinkt(0) - sinkt(1)) * f64::from(u8::from(raeder[0][i].is_some() && raeder[1][i].is_some()));
            // (backing up the front ones run behind: whatever runs behind holds more, or it would come round)
            let k = usize::from((b.achsen[i] < halb) != (mitte < -1.0));
            let heck = b.achsen[i] < halb;
            for s in 0..2 {
                let Some(r) = raeder[s][i] else { continue };
                let mut kraft = feder * r.druck - daempfer * r.v.dot(up) + if s == 0 { gegen } else { -gegen };
                if r.hoch > b.ein {
                    // (its stop takes the blow, it does not throw it up again)
                    kraft += 4.25 * feder * (r.hoch - b.ein) * if r.v.dot(up) > 0.0 { 0.3 } else { 1.0 };
                }
                if kraft <= 0.0 {
                    continue;
                }
                let grenze = kraft.min(12.0 * teil * sattel[i] * 9.81) * DT;
                self.ketten[s].rollen[i].traegt = true;
                // ---- the tyre: the way it rolls, across it
                let hin = l.rot.rotate(dreh([b.rad_lenkt(i, self.lenk, self.lenk_gegen), 0.0]).rotate(VORN));
                let f = (hin - r.normal * hin.dot(r.normal)).normalize_or_zero();
                let q = r.normal.cross(f);
                let (vf, vq) = (r.v.dot(f), r.v.dot(q));
                // (under more than its share it holds a little less of it)
                let schwerer = 1.0 - 0.06 * (kraft / (teil * 9.81) - 1.0).clamp(-1.0, 2.0);
                let auf = unterlage.filter(|u| u.deck == r.wer);
                let (griff, mit) = auf.map_or((HAELT * self.griff_boden, 1.0), |u| (crate::tieflader::LOSE_HAELT, u.mit));
                let haelt = griff * schwerer * grenze;
                let kriecht = 1.0 - anteil(KRIECHT[0], KRIECHT[1], vf.abs());
                let zieht = halt(atan2(vq.abs(), vf.abs().max(0.5)), PEAK[k]);
                let hinten = if heck { self.handbremse } else { 0.0 };
                let quer = haelt * self.gleitet * VORN_HINTEN[k] * (zieht + (1.0 - zieht) * kriecht) * (1.0 - (1.0 - HANDBREMSE) * hinten);
                // (what stops its slide at once is the most: both wheels of an axle push at the same roll)
                // (schwimmbruecke.rs) a link under it gives way
                let packt = platten[s][i].map_or(1.0, |(_, m)| crate::schwimmbruecke::weich(m, b.w.masse));
                let jq = clamp(-(vq - faellt.dot(q)) * teil * mit * 0.6 * packt, -quer, quer);
                // (a wheel the motor does not turn rolls along; the brake is on all of them)
                let tempo = if self.geschleppt || !b.getrieben[i] && !bremst && !self.fussbremse {
                    vf
                } else if bremst {
                    self.ketten[s].tempo
                } else {
                    self.ketten[s].tempo + vf - mitte
                };
                // (what it holds across it cannot push; the handbrake does not care)
                let uebrig = sqrt((1.0 - (jq / haelt) * (jq / haelt)).max(0.12)).max(hinten);
                let jl = if self.am_hubarm {
                    // (abschleppen.rs: towed on its rear wheels: they roll, brake with the lorry)
                    let r = crate::abschleppen::rollt_mit(self.schaden.reifen & 1 << (2 * i + s) != 0, grenze, teil, self.mitbremse).min(haelt * uebrig);
                    clamp(-vf * teil * 0.8, -r, r)
                } else {
                    clamp((tempo - vf) * teil * mit * 0.8 * packt, -haelt * uebrig, haelt * uebrig)
                };
                // (on level ground the tyre pulls nearer to the weight: an axle's roll centre)
                let hebel = misch(HEBEL, last) * gewicht * anteil(EBEN[1], EBEN[0], r.normal.y);
                let traeger = auf.map(|u| u.traeger);
                stoesse[zahl] = (up * grenze + f * jl, r.p, traeger);
                stoesse[zahl + 1] = (q * jq, r.p + up * hebel, traeger);
                zahl += 2;
                if let Some((id, _)) = platten[s][i] {
                    self.drueckt.push((id, up * grenze + f * jl + q * jq, r.p));
                }
            }
        }
        for &(j, p, traeger) in &stoesse[..zahl] {
            sim.apply_impulse(self.koerper, j, p);
            if let Some(t) = traeger {
                sim.apply_impulse(t, -j, p);
            }
        }
    }
}
