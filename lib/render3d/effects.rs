// effects -- (engine wave 1) ready-made smoke, dust, fire and water out of the puffs of smoke.rs (docs/RENDER3D.md "Fertige Effekte"): what
// a game says is what it is, where, how large and how strong; how many particles of which kind that takes is in here.
//
//   let mut fx = Effects::new(&mut scene, q.smoke.as_ref(), &[Effect::Chimney, Effect::Explosion])?;   after set_particles
//   let mut chimney = Source::new(Effect::Chimney);
//   each frame, after Scene::set_time:
//     fx.run(&mut scene, &mut chimney, &Dose::new(top), dt)?;              a lasting source
//     fx.once(&mut scene, Effect::Explosion, &Dose::new(at).sized(1.5))?;  something that happens
//     lights.extend(fx.frame(&mut scene, dt, eye, 8)?);                   pieces that fly on and trail smoke; the lights of what burns,
//                                                                         the nearest and brightest first
//
// Each Effect is a few Layers: an Emitter at its natural size, how many of its particles come (a second, at once, a metre of way) and where.
// A Dose of another size scales them: lengths by the size, speeds and times by its root (a large fire moves slower for its size).  The
// same calls give the same particles.  Without puffs (Quality::smoke None) the layers are plain discs and streaks.

use alloc::vec::Vec;

use gpu::{GpuError, Result};

use crate::math::{self, V3};
use crate::particles::{Emitter, EmitterId, ParticleBlend, ParticleShape, hash};
use crate::smoke::{Emission, Puff, SmokeDetail};
use crate::smoke_sheet::Sheet;
use crate::{Light, Scene};

/// (engine wave 1) what there is.  In brackets what size 1 is.  `once`: for Effects::once, the others for Effects::run
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Effect {
    /// thin smoke of a house's chimney (0.3 m across)
    Chimney,
    /// flames with embers and black smoke above them, and their light (a metre across)
    Fire,
    /// black smoke alone (a metre across)
    Smoke,
    /// white steam (0.3 m across)
    Steam,
    /// what wheels and tracks throw up (a wheel; Dose::tint: the ground's colour)
    Dust,
    /// a motor's exhaust (a pipe of 0.1 m)
    Exhaust,
    /// the spray of a jet of water (a jet of a metre)
    Spray,
    /// a smoke screen's cloud (about 5 m across)
    Screen,
    /// the smoke behind a missile, along Dose::to .. at (0.2 m across)
    Trail,
    /// the flame of a rocket's motor, along its direction (0.2 m across), and its light
    Jet,
    /// the dust under a rotor, from where it leaves the ground along its direction (a metre)
    Wash,
    /// a jet of flame out of an opening, along its direction (0.5 m across), and its light
    Flare,
    /// once: a flash, a ball of fire that cools into dark smoke, a ring of dust, pieces that trail smoke, a light (3 m across)
    Explosion,
    /// once: a gun's flash and smoke along its direction (a calibre of 0.1 m), a light
    Muzzle,
    /// once: a machine gun's flash (a rifle's calibre)
    Shot,
    /// once: a shell in the ground: earth thrown up, clods, dust (half a metre across; Dose::tint: the earth's colour)
    Earth,
    /// once: a blow on steel: sparks along its direction, a flash, a wisp of smoke
    Steel,
    /// once: a ring of dust that a blow of air drives off over the ground (a metre; Dose::tint: the ground's colour)
    Blow,
    /// once: a small blow on stone or wood: a puff of dust, splinters (a bullet's; Dose::tint: the colour)
    Chip,
    /// (2026-12-22) the thick black column over a burning wreck, of oil and rubber: it shoots up, bends over and trails off far downwind (a tank's;
    /// Fire beside it for its flames).  With Scene::set_gusts it sways
    Pyre,
    /// (2026-12-22) once: what a blast leaves standing in the air, thinning out for ten seconds (3 m across; Dose::tint: smoke's or dust's colour)
    Pall,
    /// (2026-12-22) once: the thick smoke of a gun that hangs before it and drifts off, along its direction (a calibre of 0.1 m; Muzzle for its flash)
    Fume,
    /// (2026-12-22) the cloud of dust a vehicle leaves hanging behind it (a track; Dust for what it throws up; Dose::tint: the ground's colour)
    Wake,
    /// (2026-12-22) a smoke screen's cloud that goes with the wind and tears as its source weakens (a grenade's, about 8 m across)
    Wall,
    /// (water) once: something strikes water: a white column that goes up and falls back, a crown around it, drops, a mist that drifts off (a
    /// shell of 0.1 m; along its direction: up)
    Splash,
    /// (water) what wheels and tracks throw up out of water (a track)
    Churn,
    /// (water) the spray a rotor drives off a water's surface, along its direction (a metre)
    Mist,
}

impl Effect {
    pub const ALL: [Effect; 27] = [Effect::Chimney, Effect::Fire, Effect::Smoke, Effect::Steam, Effect::Dust, Effect::Exhaust, Effect::Spray, Effect::Screen, Effect::Trail, Effect::Jet, Effect::Wash,
                                   Effect::Flare, Effect::Explosion, Effect::Muzzle, Effect::Shot, Effect::Earth, Effect::Steel, Effect::Blow, Effect::Chip,
                                   Effect::Pyre, Effect::Pall, Effect::Fume, Effect::Wake, Effect::Wall,
                                   Effect::Splash, Effect::Churn, Effect::Mist];
}

/// (engine wave 1) where and how much of an effect.  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Dose {
    pub at: [f64; 3],
    /// the way it goes (a muzzle's, a nozzle's, off the surface a shell met); up at first
    pub dir: [f64; 3],
    /// Some: along the way from there to `at` (a trail; a source that moved since the last frame)
    pub from: Option<[f64; 3]>,
    /// against its natural size (Effect)
    pub size: f64,
    /// how much of it: more particles up to twice, beyond it denser
    pub strength: f64,
    /// how much of its smoke and dust (its fire and sparks stay: a gunner wants to see where he hits)
    pub smoke: f64,
    /// its smoke's and dust's colour against the effect's own
    pub tint: [f32; 3],
    /// the speed of what it comes from
    pub carried: [f64; 3],
    /// the ground's height (y) under it and its slopes along x and z: smoke and dust go along it
    pub ground: Option<f64>,
    pub slope: [f32; 2],
}

impl Dose {
    pub const fn new(at: [f64; 3]) -> Dose {
        Dose { at, dir: [0.0, 1.0, 0.0], from: None, size: 1.0, strength: 1.0, smoke: 1.0, tint: [1.0; 3], carried: [0.0; 3], ground: None, slope: [0.0; 2] }
    }

    /// the same towards `dir`
    pub const fn towards(at: [f64; 3], dir: [f64; 3]) -> Dose {
        Dose { dir, ..Dose::new(at) }
    }

    pub const fn sized(self, size: f64) -> Dose {
        Dose { size, ..self }
    }

    pub const fn strong(self, strength: f64) -> Dose {
        Dose { strength, ..self }
    }

    pub const fn smoky(self, smoke: f64) -> Dose {
        Dose { smoke, ..self }
    }

    pub const fn tinted(self, tint: [f32; 3]) -> Dose {
        Dose { tint, ..self }
    }

    pub const fn along(self, from: [f64; 3]) -> Dose {
        Dose { from: Some(from), ..self }
    }

    pub const fn over_ground(self, y: f64) -> Dose {
        Dose { ground: Some(y), ..self }
    }
}

/// the most layers of an effect
const LAYERS: usize = 7;

/// (engine wave 1) a lasting source (Effects::run): its effect and what is left over of a particle from the frame before
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub effect: Effect,
    rest: [f64; LAYERS],
    /// how long it has run (its light flickers with it)
    age: f64,
}

impl Source {
    pub const fn new(effect: Effect) -> Source {
        Source { effect, rest: [0.5; LAYERS], age: 0.0 }
    }
}

/// how many particles of a layer come
#[derive(Clone, Copy, Debug, PartialEq)]
enum Many {
    Second(f64),
    Once(f64),
    /// a metre of the way, for the natural size
    Metre(f64),
}

/// which way a layer's particles go
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// the dose's
    Along,
    Up,
}

#[derive(Clone, Copy)]
struct Layer {
    e: Emitter,
    many: Many,
    way: Way,
    /// where they are born off the source, along their way, and over how long a piece of it (for the natural size)
    ahead: f64,
    long: f64,
    /// it takes the dose's tint
    tinted: bool,
}

impl Layer {
    /// how much of it comes: less of what is smoke when the dose wants less
    fn share(&self, d: &Dose) -> f64 {
        let shines = self.e.blend == ParticleBlend::Additive || self.e.puff.is_some_and(|p| p.glow[0][0] > 0.0);
        if shines { 1.0 } else { d.smoke.clamp(0.0, 1.0) }
    }
}

/// the light of an effect: colour, candela, where off the source along its way, how far it reaches (m), how long it lasts when it happens once
#[derive(Clone, Copy)]
struct Glow {
    color: [f32; 3],
    candela: f64,
    ahead: f64,
    range: f64,
    lasts: f64,
}

/// something that happened and shines on for a moment
#[derive(Clone, Copy)]
struct Flash {
    glow: Glow,
    at: V3,
    age: f64,
    size: f64,
    candela: f64,
}

/// a piece of an explosion in the air: it trails smoke
#[derive(Clone, Copy)]
struct Piece {
    at: V3,
    v: V3,
    age: f64,
    life: f64,
    size: f64,
    rest: f64,
}

struct Made {
    effect: Effect,
    layers: Vec<(EmitterId, Layer)>,
    glow: Option<Glow>,
}

/// (engine wave 1) the ready-made effects of a scene
pub struct Effects {
    made: Vec<Made>,
    /// an explosion's pieces' smoke
    trail: Option<(EmitterId, f64)>,
    pieces: Vec<Piece>,
    flashes: Vec<Flash>,
    /// this frame's lights of lasting sources
    lit: Vec<(Light, V3)>,
    /// what share of the particles come
    share: f64,
    /// counts what happened (the pieces' randomness)
    count: u32,
}

// ---------------------------------------------------------------- what each is made of

const SMOKE_BLACK: [[f32; 3]; 2] = [[0.040, 0.036, 0.032], [0.115, 0.105, 0.095]];

fn puff(seed: u32, sheet: Sheet, f: impl Fn(&mut Emitter, &mut Puff)) -> Emitter {
    let mut e = Emitter::new(seed);
    e.blend = ParticleBlend::Alpha;
    let mut p = Puff::new(sheet);
    f(&mut e, &mut p);
    e.puff = Some(p);
    e
}

/// sparks (they shine) or splinters (they are lit)
fn streak(seed: u32, shines: bool, f: impl Fn(&mut Emitter)) -> Emitter {
    let mut e = Emitter::new(seed);
    e.shape = ParticleShape::Streak;
    e.blend = if shines { ParticleBlend::Additive } else { ParticleBlend::Alpha };
    let mut p = Puff::new(Sheet::Dust);
    p.fade = [0.0, if shines { 0.35 } else { 0.8 }];
    f(&mut e);
    e.puff = Some(p);
    e
}

fn rgba(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

/// an effect's layers (farthest from the eye's attention first: the order is of no matter, they are sorted) and its light
fn recipe(x: Effect) -> (Vec<Layer>, Option<Glow>) {
    let mut v = Vec::new();
    let mut glow = None;
    let mut add = |many, way, ahead, tinted, e| v.push(Layer { e, many, way, ahead, long: 0.0, tinted });
    // (a seed per layer: what one draws the others do not)
    let s = 1000 + 16 * x as u32;
    match x {
        Effect::Chimney => {
            add(Many::Second(8.0), Way::Up, 0.15, true, puff(s, Sheet::Wisp, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([6.0, 11.0], [0.9, 1.5], 0.16, 0.10);
                (e.size, e.gravity, e.drag) = ([0.55, 4.6], -0.26, 0.55);
                e.color = [[0.68, 0.69, 0.72, 0.93], [0.76, 0.77, 0.80, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through) = (0.85, [0.04, 0.25], 0.35, [0.55, 0.8], 0.45, 1.5);
                p.turn = [0.05, 0.35];
            }));
        }
        Effect::Fire => {
            add(Many::Second(24.0), Way::Up, 0.1, false, puff(s, Sheet::Fire, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.5, 1.15], [0.6, 1.7], 0.22, 0.36);
                (e.size, e.gravity, e.drag) = ([1.7, 1.5], -2.8, 0.9);
                e.color = [[0.05, 0.04, 0.035, 0.45], [0.04, 0.035, 0.03, 0.20]];
                p.glow = [[2.9, 1.55, 0.36], [2.3, 0.95, 0.14]];
                (p.cool, p.grow, p.fade, p.thin, p.upright, p.swirl, p.shade) = ([0.0, 0.45], 1.0, [0.18, 0.5], 0.4, true, [0.12, 7.0], 0.0);
                p.wind = 0.8;
            }));
            add(Many::Second(5.0), Way::Up, 0.4, false, streak(s + 1, true, |e| {
                (e.life, e.speed, e.spread, e.radius, e.stretch) = ([0.7, 2.2], [1.0, 3.2], 0.5, 0.35, 0.015);
                (e.size, e.gravity, e.drag) = ([0.022, 0.010], -1.4, 0.8);
                e.color = [[14.0, 5.5, 1.0, 1.0], [5.0, 0.9, 0.05, 0.0]];
            }));
            add(Many::Second(8.0), Way::Up, 0.8, true, puff(s + 2, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([5.5, 10.0], [1.5, 2.6], 0.20, 0.26);
                (e.size, e.gravity, e.drag) = ([1.0, 8.0], -0.85, 0.42);
                e.color = [rgba(SMOKE_BLACK[0], 0.90), rgba(SMOKE_BLACK[1], 0.0)];
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.75, [0.10, 0.30], 0.25, [0.5, 0.7], 0.6);
                p.turn = [0.1, 0.5];
            }));
            glow = Some(Glow { color: [1.0, 0.52, 0.20], candela: 62.0, ahead: 1.3, range: 20.0, lasts: 0.0 });
        }
        Effect::Smoke => {
            add(Many::Second(7.0), Way::Up, 0.15, true, puff(s, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([5.0, 10.0], [1.0, 2.2], 0.22, 0.24);
                (e.size, e.gravity, e.drag) = ([0.75, 7.0], -0.75, 0.45);
                e.color = [rgba(SMOKE_BLACK[0], 0.85), rgba(SMOKE_BLACK[1], 0.0)];
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.75, [0.10, 0.30], 0.25, [0.5, 0.7], 0.6);
                p.turn = [0.1, 0.5];
            }));
        }
        Effect::Steam => {
            add(Many::Second(11.0), Way::Along, 0.1, true, puff(s, Sheet::Wisp, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.9, 2.2], [0.8, 1.8], 0.28, 0.08);
                (e.size, e.gravity, e.drag) = ([0.35, 1.8], -0.9, 1.1);
                e.color = [[0.86, 0.87, 0.88, 0.50], [0.90, 0.90, 0.90, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through) = (0.7, [0.08, 0.25], 0.5, [0.25, 1.6], 0.3, 2.0);
                p.turn = [0.1, 0.7];
            }));
        }
        Effect::Dust => {
            add(Many::Second(9.0), Way::Along, 0.0, true, puff(s, Sheet::Dust, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([1.2, 3.2], [0.4, 2.2], 0.75, 0.22);
                (e.size, e.gravity, e.drag) = ([0.65, 3.4], -0.10, 1.4);
                e.color = [[0.56, 0.49, 0.38, 0.66], [0.58, 0.52, 0.42, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through) = (0.5, [0.10, 0.22], 0.35, [0.3, 1.1], 0.35, 1.2);
                p.turn = [0.1, 0.6];
            }));
        }
        Effect::Exhaust => {
            add(Many::Second(13.0), Way::Along, 0.05, true, puff(s, Sheet::Wisp, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.7, 1.9], [0.9, 2.2], 0.22, 0.03);
                (e.size, e.gravity, e.drag) = ([0.22, 1.25], -0.6, 1.1);
                e.color = [[0.11, 0.105, 0.10, 0.52], [0.22, 0.21, 0.20, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.7, [0.06, 0.2], 0.45, [0.15, 2.0], 0.2);
                p.turn = [0.2, 1.0];
            }));
        }
        Effect::Spray => {
            add(Many::Second(26.0), Way::Along, 0.0, true, puff(s, Sheet::Spray, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.45, 0.9], [1.6, 2.6], 0.22, 0.05);
                (e.size, e.gravity, e.drag) = ([0.22, 0.60], 6.0, 0.6);
                e.color = [[0.80, 0.86, 0.90, 0.50], [0.84, 0.89, 0.93, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through, p.wind) = (0.8, [0.05, 0.4], 0.3, [0.0, 1.0], 0.0, 3.0, 0.3);
                p.turn = [0.0, 0.5];
            }));
        }
        Effect::Screen => {
            add(Many::Second(5.4), Way::Up, 0.0, true, puff(s, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([5.0, 8.5], [0.3, 3.2], 1.5, 2.6);
                (e.size, e.gravity, e.drag) = ([3.8, 10.5], 0.03, 0.6);
                e.color = [[0.80, 0.80, 0.79, 0.92], [0.84, 0.84, 0.84, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.wind) = (0.6, [0.10, 0.45], 0.4, [0.8, 0.6], 0.45, 0.25);
                p.turn = [0.02, 0.2];
            }));
        }
        Effect::Trail => {
            add(Many::Metre(1.1), Way::Up, 0.0, true, puff(s, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([1.4, 4.2], [0.1, 0.7], 3.1, 0.16);
                (e.size, e.gravity, e.drag) = ([0.80, 4.0], -0.06, 0.9);
                e.color = [[0.78, 0.78, 0.77, 0.50], [0.82, 0.82, 0.82, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through) = (0.55, [0.02, 0.2], 0.4, [0.22, 1.0], 0.3, 1.5);
                p.turn = [0.1, 0.6];
            }));
        }
        Effect::Jet => {
            add(Many::Second(90.0), Way::Along, 0.1, false, puff(s, Sheet::Blast, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.03, 0.08], [8.0, 22.0], 0.10, 0.03);
                (e.size, e.drag) = ([0.42, 0.20], 1.0);
                e.color = [[0.1, 0.1, 0.1, 0.0], [0.1, 0.1, 0.1, 0.0]];
                p.glow = [[26.0, 18.0, 8.0], [9.0, 5.0, 1.2]];
                (p.fade, p.cool, p.shade) = ([0.0, 0.4], [0.0, 0.3], 0.0);
            }));
            glow = Some(Glow { color: [1.0, 0.68, 0.36], candela: 60.0, ahead: 0.3, range: 25.0, lasts: 0.0 });
        }
        Effect::Wash => {
            add(Many::Second(60.0), Way::Along, 0.0, true, puff(s, Sheet::Dust, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([1.0, 2.4], [4.5, 11.0], 0.30, 0.5);
                (e.size, e.gravity, e.drag) = ([1.1, 4.6], -0.25, 1.0);
                e.color = [[0.56, 0.49, 0.38, 0.55], [0.58, 0.52, 0.42, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through) = (0.6, [0.12, 0.35], 0.4, [0.6, 1.4], 0.3, 1.2);
                p.turn = [0.2, 1.0];
                // (the air that drives it is what a Stir there would be)
                p.stirred = false;
            }));
        }
        Effect::Flare => {
            add(Many::Second(84.0), Way::Along, 0.1, false, puff(s, Sheet::Fire, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.22, 0.60], [8.0, 17.0], 0.11, 0.12);
                (e.size, e.gravity, e.drag) = ([0.9, 2.9], -2.0, 2.0);
                e.color = [[0.04, 0.035, 0.03, 0.22], [0.03, 0.03, 0.03, 0.35]];
                p.glow = [[6.0, 3.6, 1.0], [2.8, 1.25, 0.2]];
                (p.cool, p.grow, p.fade, p.thin, p.upright, p.swirl, p.shade) = ([0.0, 0.5], 0.7, [0.05, 0.45], 0.3, true, [0.2, 9.0], 0.0);
            }));
            add(Many::Second(14.0), Way::Along, 0.5, false, streak(s + 1, true, |e| {
                (e.life, e.speed, e.spread, e.radius, e.stretch) = ([0.5, 1.6], [6.0, 15.0], 0.28, 0.1, 0.012);
                (e.size, e.gravity, e.drag) = ([0.034, 0.016], 4.5, 0.8);
                e.color = [[18.0, 7.5, 1.5, 1.0], [5.0, 0.9, 0.05, 0.0]];
            }));
            add(Many::Second(9.0), Way::Along, 2.2, true, puff(s + 2, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([2.5, 5.5], [3.0, 6.0], 0.22, 0.35);
                (e.size, e.gravity, e.drag) = ([1.3, 5.5], -0.9, 0.8);
                e.color = [rgba(SMOKE_BLACK[0], 0.85), rgba(SMOKE_BLACK[1], 0.0)];
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.6, [0.12, 0.3], 0.45, [0.7, 1.0], 0.6);
            }));
            glow = Some(Glow { color: [1.0, 0.56, 0.23], candela: 190.0, ahead: 2.0, range: 32.0, lasts: 0.0 });
        }
        Effect::Explosion => {
            // the flash: a few puffs far too bright, for three frames
            add(Many::Once(5.0), Way::Up, 0.4, false, puff(s, Sheet::Blast, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.05, 0.10], [2.0, 8.0], 1.6, 0.4);
                e.size = [2.6, 4.4];
                e.color = [[0.1, 0.1, 0.1, 0.0]; 2];
                p.glow = [[60.0, 42.0, 20.0], [20.0, 12.0, 3.4]];
                (p.fade, p.shade) = ([0.0, 0.3], 0.0);
            }));
            // the ball of fire: its lumps roll apart, cool from the outside, and are its smoke
            add(Many::Once(15.0), Way::Up, 0.5, false, puff(s + 1, Sheet::Blast, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.9, 2.1], [3.0, 13.0], 1.35, 0.55);
                (e.size, e.gravity, e.drag) = ([1.9, 5.6], -1.6, 3.4);
                e.color = [[0.035, 0.032, 0.030, 0.96], [0.10, 0.095, 0.09, 0.0]];
                p.glow = [[8.0, 4.9, 1.5], [2.6, 1.05, 0.14]];
                (p.cool, p.grow, p.fade, p.thin, p.swirl, p.shade) = ([0.0, 1.0], 0.40, [0.01, 0.45], 0.25, [0.35, 2.0], 0.3);
                p.turn = [0.1, 0.9];
            }));
            // what stays: dark smoke that rises and goes with the wind
            add(Many::Once(13.0), Way::Up, 0.6, false, puff(s + 2, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([2.6, 6.0], [2.0, 9.0], 1.1, 0.7);
                (e.size, e.gravity, e.drag) = ([2.0, 7.5], -0.75, 1.7);
                e.color = [[0.070, 0.062, 0.054, 0.80], [0.19, 0.175, 0.155, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.45, [0.05, 0.25], 0.2, [0.8, 1.0], 0.55);
                p.turn = [0.05, 0.4];
            }));
            // the ring of dust that runs off over the ground
            add(Many::Once(20.0), Way::Up, 0.0, true, puff(s + 3, Sheet::Dust, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([1.2, 3.0], [5.0, 15.0], 1.57, 0.6);
                (e.size, e.gravity, e.drag) = ([1.3, 4.6], 1.5, 3.0);
                e.color = [[0.42, 0.36, 0.28, 0.48], [0.46, 0.41, 0.33, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.45, [0.05, 0.25], 0.4, [0.4, 1.2], 0.4);
            }));
            add(Many::Once(46.0), Way::Up, 0.2, false, streak(s + 4, true, |e| {
                (e.life, e.speed, e.spread, e.radius, e.stretch) = ([0.4, 1.5], [7.0, 30.0], 1.3, 0.4, 0.014);
                (e.size, e.gravity, e.drag) = ([0.045, 0.02], 6.0, 1.3);
                e.color = [[24.0, 11.0, 2.8, 1.0], [6.0, 1.2, 0.08, 0.0]];
            }));
            add(Many::Once(40.0), Way::Up, 0.1, true, streak(s + 5, false, |e| {
                (e.life, e.speed, e.spread, e.radius, e.stretch) = ([0.8, 2.0], [6.0, 20.0], 0.95, 0.5, 0.008);
                (e.size, e.gravity, e.drag) = ([0.13, 0.10], 9.8, 0.35);
                e.color = [[0.12, 0.10, 0.08, 1.0]; 2];
            }));
            glow = Some(Glow { color: [1.0, 0.62, 0.28], candela: 900.0, ahead: 1.2, range: 45.0, lasts: 0.45 });
        }
        Effect::Muzzle => {
            // (the flame: long and narrow, out of it within a tenth of a second)
            add(Many::Once(11.0), Way::Along, 0.2, false, puff(s, Sheet::Blast, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.05, 0.12], [6.0, 34.0], 0.13, 0.06);
                (e.size, e.drag) = ([0.75, 1.7], 9.0);
                e.color = [[0.12, 0.11, 0.10, 0.10], [0.12, 0.11, 0.10, 0.10]];
                p.glow = [[30.0, 20.0, 7.5], [8.0, 4.0, 0.7]];
                (p.fade, p.cool, p.shade) = ([0.0, 0.4], [0.0, 0.5], 0.0);
            }));
            add(Many::Once(22.0), Way::Along, 0.3, false, streak(s + 1, true, |e| {
                (e.life, e.speed, e.spread, e.radius, e.stretch) = ([0.10, 0.45], [14.0, 58.0], 0.20, 0.05, 0.012);
                (e.size, e.gravity, e.drag) = ([0.03, 0.016], 8.0, 2.4);
                e.color = [[22.0, 10.0, 2.8, 1.0], [5.0, 1.2, 0.1, 0.0]];
            }));
            add(Many::Once(10.0), Way::Along, 0.6, true, puff(s + 2, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.8, 2.1], [2.0, 17.0], 0.26, 0.10);
                (e.size, e.gravity, e.drag) = ([0.7, 3.2], -0.35, 3.2);
                e.color = [[0.60, 0.58, 0.54, 0.34], [0.64, 0.62, 0.60, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.45, [0.05, 0.15], 0.6, [0.35, 1.8], 0.3);
                p.turn = [0.2, 1.2];
            }));
            glow = Some(Glow { color: [1.0, 0.66, 0.32], candela: 420.0, ahead: 0.9, range: 45.0, lasts: 0.10 });
            v[0].long = 1.9;
            v[2].long = 1.2;
        }
        Effect::Shot => {
            add(Many::Once(2.0), Way::Along, 0.05, false, puff(s, Sheet::Fire, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.02, 0.045], [2.0, 9.0], 0.2, 0.01);
                (e.size, e.drag) = ([0.22, 0.42], 2.0);
                e.color = [[0.1, 0.1, 0.1, 0.0]; 2];
                p.glow = [[26.0, 17.0, 6.5], [9.0, 4.6, 0.9]];
                (p.fade, p.shade) = ([0.0, 0.5], 0.0);
            }));
            add(Many::Once(0.34), Way::Along, 0.15, true, puff(s + 1, Sheet::Wisp, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.4, 0.9], [1.0, 3.0], 0.3, 0.02);
                (e.size, e.gravity, e.drag) = ([0.16, 0.8], -0.3, 2.5);
                e.color = [[0.60, 0.59, 0.57, 0.28], [0.62, 0.61, 0.60, 0.0]];
                (p.grow, p.fade, p.thin) = (0.5, [0.05, 0.2], 0.5);
            }));
        }
        Effect::Earth => {
            add(Many::Once(2.0), Way::Along, 0.1, false, puff(s, Sheet::Blast, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.04, 0.07], [1.0, 4.0], 0.6, 0.05);
                e.size = [0.5, 1.0];
                e.color = [[0.1, 0.1, 0.1, 0.0]; 2];
                p.glow = [[18.0, 11.5, 3.6], [6.0, 2.8, 0.4]];
                (p.fade, p.cool, p.shade) = ([0.0, 0.4], [0.0, 0.5], 0.0);
            }));
            // earth that goes up in a sheaf and falls back
            add(Many::Once(26.0), Way::Along, 0.1, true, puff(s + 1, Sheet::Dust, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.8, 1.6], [0.8, 6.8], 0.30, 0.30);
                (e.size, e.gravity, e.drag) = ([1.1, 3.2], 4.6, 0.9);
                e.color = [[0.19, 0.145, 0.10, 0.97], [0.26, 0.21, 0.16, 0.0]];
                (p.grow, p.fade, p.thin, p.shade) = (0.6, [0.03, 0.62], 0.15, 0.4);
                p.turn = [0.2, 1.4];
            }));
            add(Many::Once(34.0), Way::Along, 0.1, true, streak(s + 2, false, |e| {
                (e.life, e.speed, e.spread, e.radius, e.stretch) = ([0.6, 1.5], [4.0, 14.0], 0.62, 0.15, 0.010);
                (e.size, e.gravity, e.drag) = ([0.085, 0.06], 9.8, 0.4);
                e.color = [[0.16, 0.12, 0.085, 1.0]; 2];
            }));
            // the dust that hangs on
            add(Many::Once(12.0), Way::Along, 0.1, true, puff(s + 3, Sheet::Dust, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([1.6, 3.8], [1.0, 5.0], 1.1, 0.4);
                (e.size, e.gravity, e.drag) = ([1.1, 4.4], -0.08, 2.4);
                e.color = [[0.40, 0.34, 0.26, 0.86], [0.46, 0.41, 0.33, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.5, [0.08, 0.2], 0.4, [0.3, 1.2], 0.35);
            }));
        }
        Effect::Steel => {
            add(Many::Once(3.0), Way::Along, 0.05, false, puff(s, Sheet::Blast, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.04, 0.09], [1.0, 7.0], 0.6, 0.03);
                e.size = [0.6, 1.3];
                e.color = [[0.1, 0.1, 0.1, 0.0]; 2];
                p.glow = [[34.0, 20.0, 8.0], [10.0, 3.4, 0.6]];
                (p.fade, p.cool, p.shade) = ([0.0, 0.4], [0.0, 0.5], 0.0);
            }));
            add(Many::Once(64.0), Way::Along, 0.02, false, streak(s + 1, true, |e| {
                (e.life, e.speed, e.spread, e.radius, e.stretch) = ([0.10, 0.55], [6.0, 38.0], 0.75, 0.03, 0.011);
                (e.size, e.gravity, e.drag) = ([0.030, 0.014], 9.8, 1.7);
                e.color = [[26.0, 15.0, 5.5, 1.0], [6.0, 1.6, 0.2, 0.0]];
            }));
            add(Many::Once(4.0), Way::Along, 0.15, true, puff(s + 2, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.8, 2.0], [0.6, 3.4], 0.7, 0.08);
                (e.size, e.gravity, e.drag) = ([0.4, 2.0], -0.35, 2.4);
                e.color = [[0.28, 0.27, 0.26, 0.55], [0.38, 0.37, 0.36, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl) = (0.5, [0.05, 0.2], 0.55, [0.2, 1.6]);
            }));
            glow = Some(Glow { color: [1.0, 0.72, 0.42], candela: 60.0, ahead: 0.3, range: 14.0, lasts: 0.08 });
        }
        Effect::Blow => {
            add(Many::Once(12.0), Way::Up, 0.0, true, puff(s, Sheet::Dust, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.8, 2.0], [2.0, 7.5], 1.57, 0.4);
                (e.size, e.gravity, e.drag) = ([0.8, 3.2], 0.8, 2.6);
                e.color = [[0.46, 0.40, 0.31, 0.50], [0.50, 0.45, 0.36, 0.0]];
                // (it rises after the flash that drives it up)
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.5, [0.18, 0.3], 0.35, [0.3, 1.2], 0.35);
            }));
        }
        Effect::Chip => {
            add(Many::Once(2.0), Way::Along, 0.03, true, puff(s, Sheet::Dust, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.4, 1.0], [0.6, 3.4], 0.5, 0.03);
                (e.size, e.gravity, e.drag) = ([0.20, 1.0], 0.3, 2.8);
                e.color = [[0.50, 0.45, 0.36, 0.60], [0.52, 0.48, 0.40, 0.0]];
                (p.grow, p.fade, p.thin) = (0.45, [0.03, 0.2], 0.5);
            }));
            add(Many::Once(3.0), Way::Along, 0.01, false, streak(s + 1, true, |e| {
                (e.life, e.speed, e.spread, e.radius, e.stretch) = ([0.06, 0.22], [4.0, 15.0], 0.8, 0.01, 0.010);
                (e.size, e.gravity, e.drag) = ([0.018, 0.010], 9.8, 1.0);
                e.color = [[12.0, 6.0, 1.8, 1.0], [4.0, 1.0, 0.1, 0.0]];
            }));
        }
        Effect::Pyre => {
            // (little drag: it goes up before it goes along, the wind higher up draws it out)
            add(Many::Second(9.0), Way::Up, 0.3, true, puff(s, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([11.0, 19.0], [4.6, 7.4], 0.13, 0.8);
                (e.size, e.gravity, e.drag) = ([2.8, 17.0], -0.42, 0.26);
                e.color = [rgba(SMOKE_BLACK[0], 0.95), [0.135, 0.125, 0.115, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.62, [0.03, 0.42], 0.22, [1.6, 0.35], 0.6);
                p.turn = [0.03, 0.2];
            }));
        }
        Effect::Pall => {
            add(Many::Once(11.0), Way::Up, 0.8, true, puff(s, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([7.0, 15.0], [0.6, 3.6], 1.2, 1.1);
                (e.size, e.gravity, e.drag) = ([3.2, 11.0], -0.22, 0.6);
                e.color = [[0.23, 0.21, 0.185, 0.62], [0.30, 0.28, 0.25, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.5, [0.06, 0.30], 0.35, [1.2, 0.5], 0.5);
                p.turn = [0.02, 0.25];
            }));
        }
        Effect::Fume => {
            add(Many::Once(9.0), Way::Along, 1.0, true, puff(s, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([2.4, 5.5], [2.0, 13.0], 0.30, 0.25);
                (e.size, e.gravity, e.drag) = ([1.3, 5.6], -0.12, 2.4);
                e.color = [[0.64, 0.62, 0.59, 0.50], [0.68, 0.67, 0.65, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through) = (0.45, [0.04, 0.20], 0.45, [0.5, 1.1], 0.35, 1.2);
                p.turn = [0.1, 0.7];
            }));
            v[0].long = 3.0;
        }
        Effect::Wake => {
            add(Many::Second(6.0), Way::Along, 0.0, true, puff(s, Sheet::Dust, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([3.5, 8.5], [0.5, 2.4], 0.8, 0.5);
                (e.size, e.gravity, e.drag) = ([1.3, 6.4], -0.10, 1.2);
                e.color = [[0.56, 0.49, 0.38, 0.42], [0.58, 0.52, 0.42, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through) = (0.55, [0.12, 0.25], 0.40, [0.7, 0.7], 0.35, 1.3);
                p.turn = [0.05, 0.35];
            }));
        }
        Effect::Wall => {
            add(Many::Second(6.0), Way::Up, 0.0, true, puff(s, Sheet::Smoke, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([6.2, 9.65], [0.3, 3.2], 1.5, 2.6);
                (e.size, e.gravity, e.drag) = ([4.2, 11.5], -0.198, 0.55);
                e.color = [[0.80, 0.80, 0.79, 0.94], [0.84, 0.84, 0.84, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through, p.wind) = (0.55, [0.07, 0.42], 0.35, [1.1, 0.5], 0.5, 1.3, 0.9);
                p.turn = [0.02, 0.2];
            }));
        }
        Effect::Splash => {
            // the column
            add(Many::Once(30.0), Way::Along, 0.1, true, puff(s, Sheet::Spray, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.8, 1.7], [2.0, 10.5], 0.12, 0.20);
                (e.size, e.gravity, e.drag) = ([0.55, 1.9], 7.4, 0.45);
                e.color = [[0.80, 0.84, 0.86, 0.95], [0.86, 0.89, 0.91, 0.0]];
                (p.grow, p.fade, p.thin, p.shade, p.through, p.wind) = (0.6, [0.02, 0.55], 0.25, 0.3, 1.5, 0.3);
                p.turn = [0.0, 0.5];
            }));
            // the crown
            add(Many::Once(22.0), Way::Along, 0.05, true, puff(s + 1, Sheet::Spray, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.45, 1.0], [1.4, 5.2], 1.05, 0.30);
                (e.size, e.gravity, e.drag) = ([0.35, 1.35], 7.8, 0.7);
                e.color = [[0.78, 0.83, 0.86, 0.80], [0.86, 0.89, 0.91, 0.0]];
                (p.grow, p.fade, p.thin, p.shade, p.through, p.wind) = (0.7, [0.03, 0.45], 0.3, 0.25, 2.0, 0.3);
                p.turn = [0.0, 0.8];
            }));
            add(Many::Once(44.0), Way::Along, 0.1, false, streak(s + 2, false, |e| {
                (e.life, e.speed, e.spread, e.radius, e.stretch) = ([0.6, 1.6], [3.5, 12.5], 0.50, 0.15, 0.010);
                (e.size, e.gravity, e.drag) = ([0.055, 0.035], 9.8, 0.35);
                e.color = [[0.80, 0.85, 0.88, 0.85]; 2];
            }));
            // what hangs on
            add(Many::Once(7.0), Way::Along, 0.6, true, puff(s + 3, Sheet::Wisp, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([1.8, 3.6], [0.6, 3.4], 0.7, 0.4);
                (e.size, e.gravity, e.drag) = ([1.2, 4.2], 0.12, 1.5);
                e.color = [[0.82, 0.86, 0.89, 0.34], [0.86, 0.89, 0.92, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through) = (0.6, [0.12, 0.25], 0.5, [0.3, 1.0], 0.2, 2.5);
            }));
        }
        Effect::Churn => {
            add(Many::Second(36.0), Way::Along, 0.0, true, puff(s, Sheet::Spray, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.35, 0.80], [1.2, 4.2], 0.50, 0.24);
                (e.size, e.gravity, e.drag) = ([0.26, 1.0], 7.0, 0.6);
                e.color = [[0.78, 0.83, 0.86, 0.72], [0.86, 0.89, 0.91, 0.0]];
                (p.grow, p.fade, p.thin, p.shade, p.through, p.wind) = (0.7, [0.04, 0.4], 0.3, 0.2, 2.2, 0.3);
                p.turn = [0.0, 0.8];
            }));
            add(Many::Second(26.0), Way::Along, 0.0, false, streak(s + 1, false, |e| {
                (e.life, e.speed, e.spread, e.radius, e.stretch) = ([0.35, 0.90], [1.8, 5.6], 0.60, 0.24, 0.012);
                (e.size, e.gravity, e.drag) = ([0.030, 0.018], 9.8, 0.4);
                e.color = [[0.80, 0.85, 0.88, 0.80]; 2];
            }));
        }
        Effect::Mist => {
            add(Many::Second(64.0), Way::Along, 0.0, true, puff(s, Sheet::Spray, |e, p| {
                (e.life, e.speed, e.spread, e.radius) = ([0.8, 1.9], [4.5, 11.5], 0.26, 0.5);
                (e.size, e.gravity, e.drag) = ([0.9, 4.2], 0.35, 1.05);
                e.color = [[0.82, 0.86, 0.89, 0.42], [0.86, 0.89, 0.92, 0.0]];
                (p.grow, p.fade, p.thin, p.swirl, p.shade, p.through) = (0.6, [0.10, 0.35], 0.4, [0.5, 1.2], 0.2, 2.5);
                p.turn = [0.1, 0.8];
                p.stirred = false;
            }));
        }
    }
    (v, glow)
}

/// the smoke of an explosion's pieces, a metre of their way
fn piece_smoke() -> (Emitter, f64) {
    (puff(990, Sheet::Smoke, |e, p| {
        (e.life, e.speed, e.spread, e.radius) = ([0.9, 2.2], [0.1, 0.5], 3.1, 0.05);
        (e.size, e.gravity, e.drag) = ([0.55, 2.2], -0.25, 1.2);
        e.color = [[0.16, 0.15, 0.14, 0.46], [0.30, 0.29, 0.28, 0.0]];
        (p.grow, p.fade, p.thin, p.swirl, p.shade) = (0.5, [0.02, 0.15], 0.6, [0.25, 1.4], 0.2);
        p.glow = [[0.0; 3]; 2];
        p.turn = [0.2, 1.0];
    }), 3.4)
}

/// a layer without puffs: plain discs of about the light the puffs would have in daylight; what glows adds its light
fn plain(mut e: Emitter) -> Emitter {
    let Some(p) = e.puff.take() else { return e };
    if e.shape == ParticleShape::Streak {
        if e.blend == ParticleBlend::Alpha {
            for c in e.color.iter_mut().flat_map(|c| c.iter_mut().take(3)) {
                *c *= 0.8;
            }
        }
        return e;
    }
    e.size = e.size.map(|v| v * 0.66);
    if p.glow[0][0] > 0.0 && e.color[0][3] < 0.5 {
        e.blend = ParticleBlend::Additive;
        e.color = [rgba(p.glow[0].map(|v| v * 0.45), 0.45), rgba(p.glow[1].map(|v| v * 0.2), 0.0)];
    } else {
        for c in e.color.iter_mut().flat_map(|c| c.iter_mut().take(3)) {
            *c *= 0.85;
        }
        e.color[0][3] *= 0.8;
    }
    e
}

impl Effects {
    /// the emitters of these effects in a scene that has room for particles (Scene::set_particles: about 60 a chimney, 80 a fire, 300 an
    /// explosion).  detail: Quality::smoke, set for the scene too (Scene::set_smoke); None: plain discs and streaks
    pub fn new(s: &mut Scene, detail: Option<&SmokeDetail>, effects: &[Effect]) -> Result<Effects> {
        if s.particle_capacity() == 0 {
            return Err(GpuError::Invalid("Effects::new: no room for particles (Scene::set_particles)"));
        }
        s.set_smoke(detail)?;
        let fit = |e: Emitter| if detail.is_some() { e } else { plain(e) };
        let mut made: Vec<Made> = Vec::new();
        for &x in effects {
            if made.iter().any(|m| m.effect == x) {
                continue;
            }
            let (l, glow) = recipe(x);
            let mut layers = Vec::with_capacity(l.len());
            for mut l in l {
                l.e = fit(l.e);
                layers.push((s.add_emitter(&l.e)?, l));
            }
            made.push(Made { effect: x, layers, glow });
        }
        let trail = if effects.contains(&Effect::Explosion) {
            let (e, metre) = piece_smoke();
            Some((s.add_emitter(&fit(e))?, metre))
        } else {
            None
        };
        Ok(Effects { made, trail, pieces: Vec::new(), flashes: Vec::new(), lit: Vec::new(), share: detail.map_or(0.6, |d| d.share as f64), count: 0 })
    }

    fn of(&self, x: Effect) -> Result<&Made> {
        self.made.iter().find(|m| m.effect == x).ok_or(GpuError::Invalid("Effects: this effect was not made (Effects::new names them)"))
    }

    /// a lasting source for the next dt seconds (after Scene::set_time: its particles are spread over the time since)
    pub fn run(&mut self, s: &mut Scene, src: &mut Source, d: &Dose, dt: f64) -> Result<()> {
        if !(dt > 0.0 && d.strength > 0.0 && d.size > 0.0) {
            return Ok(());
        }
        // (a source found running, its smoke there already: as much as half a minute at once)
        let dt = dt.min(30.0);
        src.age += dt;
        let m = self.of(src.effect)?;
        let more = d.strength.min(2.0) * self.share;
        // (fewer, each denser; beyond twice the strength only denser)
        let dense = denser(d, self.share);
        let way = d.from.map_or(0.0, |f| math::len(math::sub(d.at, f)));
        let glow = m.glow;
        for (k, (id, l)) in m.layers.iter().enumerate() {
            let rate = match l.many {
                Many::Second(n) => n * dt / math::sqrt(d.size),
                Many::Metre(n) => n * way / d.size,
                Many::Once(_) => continue,
            };
            src.rest[k] += rate * more * l.share(d);
            let n = math::floor(src.rest[k]);
            src.rest[k] -= n;
            emit(s, *id, l, d, n as u32, dt, dense)?;
        }
        if let Some(g) = glow {
            // (a fire's light wavers: three waves that do not meet)
            let a = src.age;
            let (x, y, z) = (math::sincos(a * 11.0 + d.at[0]).0, math::sincos(a * 17.3 + d.at[2]).0, math::sincos(a * 5.1).0);
            let k = 0.80 + 0.10 * x + 0.06 * y + 0.08 * z;
            let at = ahead(d, l_way(Way::Along, d), g.ahead * d.size);
            self.lit.push((light(&g, at, d.size, k * d.strength), at));
        }
        Ok(())
    }

    /// something that happens now
    pub fn once(&mut self, s: &mut Scene, x: Effect, d: &Dose) -> Result<()> {
        if !(d.strength > 0.0 && d.size > 0.0) {
            return Ok(());
        }
        self.count = self.count.wrapping_add(1);
        let (share, dense) = (self.share, denser(d, self.share));
        let m = self.of(x)?;
        let glow = m.glow;
        for (k, (id, l)) in m.layers.iter().enumerate() {
            let Many::Once(n) = l.many else { continue };
            // (what is left of a particle comes as often)
            let all = n * d.strength.min(2.0) * l.share(d);
            // (a smaller share takes the last one of nothing away)
            let n = if all >= 1.0 { (all * share).max(1.0) } else { all * share };
            let left = (hash(self.count.wrapping_mul(31).wrapping_add(k as u32)) >> 8) as f64 / (1u32 << 24) as f64;
            let n = math::floor(n) + if left < n - math::floor(n) { 1.0 } else { 0.0 };
            emit(s, *id, l, d, n as u32, 0.0, dense)?;
        }
        if let Some(g) = glow {
            self.flashes.push(Flash { glow: g, at: ahead(d, math::norm(d.dir), g.ahead * d.size), age: 0.0, size: d.size, candela: d.strength });
        }
        if x == Effect::Explosion {
            let n = (7.0 * d.strength.min(2.0) * share) as u32;
            let root = math::sqrt(d.size);
            for k in 0..n {
                let u = |j: u32| (hash(self.count.wrapping_mul(977) ^ hash(8 * k + j)) >> 8) as f64 / (1u32 << 24) as f64;
                let (si, co) = math::sincos((k as f64 + u(0)) / n as f64 * core::f64::consts::TAU);
                let (out, up) = (5.0 + 8.0 * u(1), 6.0 + 9.0 * u(2));
                self.pieces.push(Piece { at: math::add(d.at, [0.0, 0.4 * d.size, 0.0]), v: [co * out * root, up * root, si * out * root], age: 0.0, life: (0.9 + 1.1 * u(3)) * root, size: d.size * (0.7 + 0.6 * u(4)), rest: 0.5 });
            }
        }
        Ok(())
    }

    /// once a frame, after the runs: the pieces in the air go on and trail their smoke; the lights of what burns and flashed, at most `most`,
    /// those that light most at the eye first (Scene::set_lights, with the app's own)
    pub fn frame(&mut self, s: &mut Scene, dt: f64, eye: [f64; 3], most: usize) -> Result<Vec<Light>> {
        let dt = if dt.is_finite() { dt.clamp(0.0, 1.0) } else { 0.0 };
        if let Some((id, metre)) = self.trail {
            for p in &mut self.pieces {
                let was = p.at;
                p.at = math::add(was, math::add(math::mul(p.v, dt), [0.0, -0.5 * 9.8 * dt * dt, 0.0]));
                p.v[1] -= 9.8 * dt;
                p.v = math::mul(p.v, math::exp(-0.35 * dt));
                p.age += dt;
                // (it burns out on its way)
                let left = (1.0 - p.age / p.life).max(0.0);
                p.rest += math::len(math::sub(p.at, was)) * metre / p.size * self.share * (0.35 + 0.65 * left);
                let n = math::floor(p.rest);
                p.rest -= n;
                if n > 0.0 && left > 0.0 {
                    let mut m = Emission::new(p.at, [0.0, 1.0, 0.0], n as u32);
                    (m.to, m.over) = (Some(was), dt);
                    (m.size, m.strength) = ((p.size * (0.4 + 0.6 * left)) as f32, (0.3 + 0.7 * left) as f32);
                    s.emit_as(id, &m)?;
                }
            }
            self.pieces.retain(|p| p.age < p.life);
        }
        let mut out = core::mem::take(&mut self.lit);
        for f in &mut self.flashes {
            let k = (1.0 - f.age / f.glow.lasts).max(0.0);
            out.push((light(&f.glow, f.at, f.size, f.candela * k * k), f.at));
            f.age += dt;
        }
        self.flashes.retain(|f| f.age < f.glow.lasts);
        let worth = |l: &(Light, V3)| l.0.intensity as f64 / (math::dot(math::sub(l.1, eye), math::sub(l.1, eye)) + 25.0);
        out.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
        out.truncate(most);
        Ok(out.into_iter().map(|l| l.0).collect())
    }

    /// nothing of the past goes on (another place, a new game)
    pub fn clear(&mut self) {
        self.pieces.clear();
        self.flashes.clear();
        self.lit.clear();
    }
}

/// how much denser each particle is than its emitter says
fn denser(d: &Dose, share: f64) -> f64 {
    (d.strength / 2.0).max(1.0) / math::sqrt(share)
}

fn l_way(w: Way, d: &Dose) -> V3 {
    match w {
        Way::Along => math::norm(d.dir),
        Way::Up => [0.0, 1.0, 0.0],
    }
}

fn ahead(d: &Dose, way: V3, far: f64) -> V3 {
    math::add(d.at, math::mul(way, far))
}

/// a light of k times its strength: its candela grow with the burning surface, its reach with the size
fn light(g: &Glow, at: V3, size: f64, k: f64) -> Light {
    Light::point(at, g.color, (g.candela * size * size * k) as f32, Some((g.range * size.max(0.2)) as f32))
}

fn emit(s: &mut Scene, id: EmitterId, l: &Layer, d: &Dose, n: u32, over: f64, dense: f64) -> Result<()> {
    if n == 0 {
        return Ok(());
    }
    let way = l_way(l.way, d);
    let off = math::mul(way, l.ahead * d.size);
    let mut m = Emission::new(math::add(d.at, off), way, n);
    m.to = match d.from {
        Some(f) => Some(math::add(f, off)),
        None if l.long > 0.0 => Some(math::add(m.at, math::mul(way, l.long * d.size))),
        None => None,
    };
    let root = math::sqrt(d.size);
    (m.over, m.carried, m.size, m.speed, m.life, m.strength) = (over, d.carried, d.size as f32, root as f32, root as f32, dense as f32);
    if l.tinted {
        m.tint = d.tint;
    }
    (m.ground, m.slope) = (d.ground, d.slope);
    s.emit_as(id, &m)
}
