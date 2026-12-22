// smoke -- (engine wave 1) smoke, dust, steam and fire: the particles of an emitter with a Puff (smoke.wgsl; docs/RENDER3D.md "Rauch, Staub,
// Feuer").  An emitter without one draws as it always did (particles.rs), by its own pipelines; a scene without a puff has none of this.
//
//   Emitter::puff = Some(Puff)      what its particles show: pictures over their life (smoke_sheet.rs), lit by the scene, heat that glows
//                                   and cools, wind, a swirl, growth, coming and going; a ParticleShape::Streak with one is a spark or a
//                                   splinter behind the smoke before it
//   Scene::emit_as(id, &Emission)   `emit` with more to it: born along a way and over a span of time, carried along, larger, thinner, the
//                                   ground under them
//   Scene::set_smoke(&SmokeDetail)  how fine (Quality::smoke)
//
// A frame: a compute shader moves every record and finds what can be seen and the light on it, sort.wgsl orders it; the puffs go into a
// layer of their own at half the picture's size (SmokeDetail::half), without a depth attachment: their shader reads the distances and fades
// them at surfaces; the layer goes over the scene's image, texels of a pixel's own distance first; streaks after it.  With the anti-aliasing
// over time the layer comes before it and brings the puffs' motion along, so moving smoke is neither smeared nor does its edge with what
// stands before it flicker.
//
// The scene keeps (SceneSmoke) the ring of its records (ring.rs), the frame's list, the block; the renderer (Post) the pipelines, the
// sheets, and per depth attachment (Node) the layer's images.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::cell::{Cell, OnceCell};

use gpu::*;

use crate::math::{self, V3};
use crate::particles::{self, Aim, Emitter, ParticleBlend, ParticleShape, Stream, halves, lerp};
use crate::ring::Ring;
use crate::smoke_sheet::{self, Sheet, Sheets};
use crate::{Renderer, SORT_TILE, Scene};

// ---------------------------------------------------------------- what an app says

/// (engine wave 1) what a smoke, dust, steam or fire emitter's particles show (Emitter::puff).  The emitter's colour is then how much light
/// they throw back (0 ..= 1 per channel: the scene's sun, its shadows, its sky and its lights light them) and their opacity; its size is the
/// picture's width (a puff fills about two thirds of it).  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Puff {
    pub sheet: Sheet,
    /// the light of its hottest places at birth and at death (radiance, before the exposure; Sheet::Fire and Sheet::Blast have heat);
    /// cooler places are redder and darker
    pub glow: [[f32; 3]; 2],
    /// how much of the heat is gone at birth and at death (0: every warm place glows, 1: none): a ball of fire cools into smoke
    pub cool: [f32; 2],
    /// how the size goes from birth to death: its share of the life to this power (1: evenly, 0.5: fast at first)
    pub grow: f32,
    /// the share of its life over which it comes (0: it is there at once, in the frame it is born in), and from which on it goes
    pub fade: [f32; 2],
    /// how far it has worn away from its thin places at its death (0 ..= 0.9)
    pub thin: f32,
    /// how fast it turns, either way round (radians a second, [a, b])
    pub turn: [f32; 2],
    /// it stays upright and leans the way it goes (flames); else it is turned and mirrored at random
    pub upright: bool,
    /// how much of the scene's wind it goes with (0 ..= 1; its drag says how soon)
    pub wind: f32,
    /// the swirl: how far it carries a puff off its way (world units), how fast it turns (radians a second).  Those born one after the
    /// other go much the same way, so the cloud curls
    pub swirl: [f32; 2],
    /// how much its cloud shades it (0 ..= 1): those on the side away from the sun, seen from where it was born, are darker
    pub shade: f32,
    /// how much brighter it is before the sun, as light comes through it (0: as from every side)
    pub through: f32,
    /// what stirs the air stirs it too (Scene::set_stirs); false for what that air blew up itself (the dust under a rotor)
    pub stirred: bool,
}

impl Puff {
    /// evenly growing, coming over the first tenth of its life and going from half of it on, at random turns, with the whole wind
    pub const fn new(sheet: Sheet) -> Puff {
        Puff { sheet, glow: [[0.0; 3]; 2], cool: [0.0; 2], grow: 0.5, fade: [0.1, 0.5], thin: 0.3, turn: [0.0, 0.3], upright: false, wind: 1.0, swirl: [0.0, 1.0], shade: 0.5, through: 1.0, stirred: true }
    }

    pub(crate) fn check(&self) -> bool {
        let fin = |v: &[f32]| v.iter().all(|x| x.is_finite());
        let unit = |x: f32| (0.0..=1.0).contains(&x);
        fin(&self.glow[0]) && fin(&self.glow[1]) && self.glow.iter().flatten().all(|&c| (0.0..=60000.0).contains(&c)) && self.cool.iter().all(|&c| unit(c))
            && (0.05..=20.0).contains(&self.grow) && self.fade.iter().all(|&f| unit(f)) && (0.0..=0.9).contains(&self.thin)
            && fin(&self.turn) && self.turn[0] <= self.turn[1] && self.turn[0] >= 0.0 && self.turn[1] <= 100.0
            && unit(self.wind) && fin(&self.swirl) && (0.0..=1000.0).contains(&self.swirl[0]) && (0.0..=100.0).contains(&self.swirl[1])
            && unit(self.shade) && (0.0..=20.0).contains(&self.through)
    }
}

/// (2026-12-22) how restless the scene's wind is (Scene::set_gusts).  Puffs with a drag feel it by their share of the wind (Puff::wind); a
/// column of smoke bends over, sways and trails off in a long banner, a wall of it goes along unevenly and leans.  Made with `new` and changed
/// field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Gusts {
    /// how far the gusts go beside the mean wind (0: none, 1: as over open land, at most 4).  They travel with the wind: places near each
    /// other feel the same one, a little later downwind
    pub strength: f32,
    /// how much more wind there is a metre higher up than where a puff was born, as a share of it (0 ..= 1; 0.03 over open land)
    pub rise: f32,
    /// what the gusts' clock is ahead of the scene's (s): a game whose rules know the wind too (`gusts`) gives its own clock less the scene's
    pub clock: f64,
}

impl Gusts {
    /// as over open land, by the scene's clock
    pub const fn new() -> Gusts {
        Gusts { strength: 1.0, rise: 0.03, clock: 0.0 }
    }

    pub(crate) fn check(&self) -> Result<()> {
        let fine = (0.0..=4.0).contains(&self.strength) && (0.0..=1.0).contains(&self.rise) && self.clock.is_finite();
        if fine { Ok(()) } else { Err(GpuError::Invalid("Gusts: strength 0 ..= 4, rise 0 ..= 1, a finite clock")) }
    }
}

impl Default for Gusts {
    fn default() -> Gusts {
        Gusts::new()
    }
}

/// (2026-12-22) something that stirs the smoke about it (Scene::set_stirs): the air under a rotor, a vehicle that drives through.  It drives
/// the puffs apart, so that a hole opens over its place and what was in it piles up round the rim (none is lost: where it was thin it stays
/// thin).  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Stir {
    /// its foot on the ground
    pub at: [f64; 3],
    /// the hole's radius, how high it reaches (world units): it closes towards its top
    pub radius: f32,
    pub height: f32,
    /// how far it turns the smoke about itself (radians, at the foot), how far it lifts it, how far it takes it along (x, z; world units)
    pub spin: f32,
    pub lift: f32,
    pub along: [f32; 2],
}

/// the most of them at once
pub const STIRS_MAX: usize = 24;

impl Stir {
    /// a hole of this radius, half as high again
    pub const fn new(at: [f64; 3], radius: f32) -> Stir {
        Stir { at, radius, height: 1.5 * radius, spin: 0.0, lift: 0.0, along: [0.0; 2] }
    }

    pub(crate) fn check(&self) -> Result<()> {
        let fin = |v: &[f32]| v.iter().all(|x| x.is_finite() && x.abs() <= 1000.0);
        let fine = self.at.iter().all(|x| x.is_finite()) && (0.0..=1000.0).contains(&self.radius) && self.height > 0.0 && fin(&[self.height, self.spin, self.lift]) && fin(&self.along);
        if fine { Ok(()) } else { Err(GpuError::Invalid("Stir: finite values, radius 0 ..= 1000, height above 0, all at most 1000")) }
    }

    /// (tests, tools, a game's rules) where it drives what is at p: smoke.wgsl's `stirred` for one of them, in f64
    pub fn drives(&self, p: V3) -> V3 {
        let d = math::sub(p, self.at);
        let h = (d[1] / self.height as f64).clamp(0.0, 1.0);
        let r2 = self.radius as f64 * self.radius as f64 * (1.0 - h * h) * (1.0 - h * h);
        let far2 = d[0] * d[0] + d[2] * d[2] + 1e-6;
        let w = r2 / (far2 + r2);
        if w < 1e-4 {
            return p;
        }
        let out = math::sqrt(1.0 + r2 / far2);
        let (si, co) = math::sincos(self.spin as f64 * w);
        [self.at[0] + (d[0] * co - d[2] * si) * out + self.along[0] as f64 * w, p[1] + self.lift as f64 * w, self.at[2] + (d[0] * si + d[2] * co) * out + self.along[1] as f64 * w]
    }
}

/// the gusts' waves: how often in 2^32 microseconds (whole numbers: the clock may wrap), which share of the wind, where they begin; along the
/// wind, across it.  smoke.wgsl has the same
const GUST_ALONG: [(u32, f64, f64); 3] = [(204, 0.20, 0.0), (380, 0.15, 1.9), (704, 0.10, 4.1)];
const GUST_ACROSS: [(u32, f64, f64); 3] = [(253, 0.20, 0.7), (494, 0.15, 3.0), (877, 0.09, 5.2)];
/// 2^32 microseconds
const GUST_ROUND: f64 = 4294.967296;

/// (2026-12-22; tests, tools, a game's rules) how far the gusts have carried what goes with a wind of 1 m/s until the moment t of their clock
/// (s): along the wind, across it (to the left as one looks along it from above, x to z), in m.  From one moment to another: the difference
pub fn gusts(t: f64) -> [f64; 2] {
    let wave = |v: &[(u32, f64, f64); 3]| v.iter().map(|&(n, share, at)| {
        let w = core::f64::consts::TAU * n as f64 / GUST_ROUND;
        let turns = n as f64 * (t / GUST_ROUND);
        share / w * math::sincos(core::f64::consts::TAU * (turns - math::floor(turns)) + at).0
    }).sum::<f64>();
    [wave(&GUST_ALONG), wave(&GUST_ACROSS)]
}

/// (tests, tools, a game's rules) how much later than at the origin the gusts of this wind come to a place (s): they travel with it
pub fn gust_delay(wind: [f64; 2], at: V3) -> f64 {
    let v2 = wind[0] * wind[0] + wind[1] * wind[1];
    if v2 < 1e-6 { 0.0 } else { (at[0] * wind[0] + at[2] * wind[1] + 0.6 * (at[2] * wind[0] - at[0] * wind[1])) / v2 }
}

/// (engine wave 1) one birth of particles (Scene::emit_as).  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Emission {
    /// where, in a cone around which direction, how many: as Scene::emit
    pub at: [f64; 3],
    pub dir: [f64; 3],
    pub count: u32,
    /// Some: born along the way from `at` to here (a missile's trail, what a fast thing leaves behind)
    pub to: Option<[f64; 3]>,
    /// born over the last so many seconds (a lasting source gives the time since its last emission: its particles come evenly)
    pub over: f64,
    /// the speed of what they come from: added to theirs
    pub carried: [f64; 3],
    /// their size, the ball they are born in and their swirl times this; their speed times this; their life times this
    pub size: f32,
    pub speed: f32,
    pub life: f32,
    /// their opacity (and their glow) times this, their colour times this
    pub strength: f32,
    pub tint: [f32; 3],
    /// the ground's height (y) at `at`, its slopes along x and z: they do not sink into it but go along it
    pub ground: Option<f64>,
    pub slope: [f32; 2],
}

impl Emission {
    pub const fn new(at: [f64; 3], dir: [f64; 3], count: u32) -> Emission {
        Emission { at, dir, count, to: None, over: 0.0, carried: [0.0; 3], size: 1.0, speed: 1.0, life: 1.0, strength: 1.0, tint: [1.0; 3], ground: None, slope: [0.0; 2] }
    }

    pub(crate) fn check(&self) -> Result<()> {
        let f = |v: &[f64]| v.iter().all(|x| x.is_finite());
        let range = |v: f32, hi: f32| (0.0..=hi).contains(&v);
        let fine = f(&self.at) && f(&self.dir) && self.to.is_none_or(|t| f(&t)) && (0.0..=60.0).contains(&self.over) && f(&self.carried) && range(self.size, 1000.0) && range(self.speed, 1000.0)
            && (0.01..=100.0).contains(&self.life) && range(self.strength, 100.0) && self.tint.iter().all(|&t| range(t, 100.0)) && self.ground.is_none_or(|g| g.is_finite())
            && self.slope.iter().all(|s| s.abs() <= 100.0);
        if fine { Ok(()) } else { Err(GpuError::Invalid("Emission: finite values, over 0 ..= 60 s, size and speed 0 ..= 1000, life 0.01 ..= 100, strength and tint 0 ..= 100")) }
    }
}

/// (engine wave 1) how fine the puffs are (Scene::set_smoke, Quality::smoke).  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SmokeDetail {
    /// texels a side of a puff's picture (64, 128 or 256), pictures over its life (4 ..= 64)
    pub tile: u32,
    pub frames: u32,
    /// the layer at half the picture's size (else at its own)
    pub half: bool,
    /// how often large puffs may cover the picture: beyond it they go by turns and those that stay grow denser (1 ..= 1000)
    pub cover: f32,
    /// what share of their particles ready-made effects take (effects.rs; 0.1 ..= 1)
    pub share: f32,
}

impl SmokeDetail {
    /// 128 texels, 16 pictures, the layer at half the size, large puffs up to 16 times over the picture
    pub const fn new() -> SmokeDetail {
        SmokeDetail { tile: 128, frames: 16, half: true, cover: 16.0, share: 1.0 }
    }

    pub(crate) fn check(&self) -> Result<()> {
        let fine = matches!(self.tile, 64 | 128 | 256) && (4..=64).contains(&self.frames) && (1.0..=1000.0).contains(&self.cover) && (0.1..=1.0).contains(&self.share);
        if fine { Ok(()) } else { Err(GpuError::Invalid("SmokeDetail: tile 64, 128 or 256, frames 4 ..= 64, cover 1 ..= 1000, share 0.1 ..= 1")) }
    }
}

impl Default for SmokeDetail {
    fn default() -> SmokeDetail {
        SmokeDetail::new()
    }
}

// ---------------------------------------------------------------- a record

/// words of a record (smoke.wgsl Puff)
pub(crate) const WORDS: usize = 32;
const FLAG_UPRIGHT: u32 = 8;
const FLAG_MIRROR: u32 = 16;
const FLAG_FLOOR: u32 = 32;
const FLAG_STEADY: u32 = 64;

/// a unit vector on the octahedron as two snorm16
fn octahedral(n: V3) -> u32 {
    let s = n[0].abs() + n[1].abs() + n[2].abs();
    let (mut x, mut y) = if s > 0.0 { (n[0] / s, n[1] / s) } else { (0.0, 0.0) };
    if n[2] < 0.0 {
        let sign = |v: f64| if v >= 0.0 { 1.0 } else { -1.0 };
        (x, y) = ((1.0 - y.abs()) * sign(x), (1.0 - x.abs()) * sign(y));
    }
    let q = |v: f64| (math::floor(v.clamp(-1.0, 1.0) * 32767.0 + 0.5) as i32 as i16 as u16) as u32;
    q(x) | q(y) << 16
}

/// what an emission settles once for all its particles
pub(crate) struct Birth<'a> {
    pub emitter: &'a Emitter,
    pub puff: &'a Puff,
    pub aim: Aim,
    pub emission: &'a Emission,
    /// `at` and `to` relative to the records' origin, the ground there
    pub at: V3,
    pub to: V3,
    pub ground: Option<f64>,
    pub wind: [f32; 2],
    /// the scene's time (s)
    pub time: f64,
    /// how restless the wind is, what the ring's clock is behind the gusts' there (in 2^16ths of its round)
    pub gusts: [f32; 2],
    pub gust_at: u32,
}

/// the gusts' clock at a place against the ring's (whose epoch is the scene's time `epoch`), in 2^16ths of 2^32 microseconds
pub(crate) fn gust_at(g: &Gusts, wind: [f32; 2], at: V3, epoch: f64) -> u32 {
    let turns = (epoch + g.clock - gust_delay([wind[0] as f64, wind[1] as f64], at)) / GUST_ROUND;
    math::floor((turns - math::floor(turns)) * 65536.0 + 0.5) as u32 & 0xFFFF
}

/// particle `serial` of an emitter, number j of its emission, born at most `birth` (the ring's microseconds)
pub(crate) fn spawn(b: &Birth, serial: u32, j: u32, birth: u32) -> [u32; WORDS] {
    let (e, p, m) = (b.emitter, b.puff, b.emission);
    let mut s = Stream::of(e.seed, serial);
    let life = lerp(e.life, s.next()) * m.life as f64;
    let speed = lerp(e.speed, s.next()) * m.speed as f64;
    let d = s.cone(&b.aim);
    let off = s.ball();
    // along the way and over the time, evenly with a little disorder
    let u = (j as f64 + s.next()) / m.count as f64;
    let ago = u * m.over;
    let radius = e.radius as f64 * m.size as f64;
    let from = math::add(b.at, math::mul(math::sub(b.to, b.at), 1.0 - u));
    let pos = math::add(from, math::mul(off, radius));
    let vel = math::add(math::mul(d, speed), m.carried);
    let born = birth.wrapping_sub((ago * 1e6) as u32);
    let streak = e.shape == ParticleShape::Streak;
    let (turn, spin) = (s.next(), lerp(p.turn, s.next()) * if s.next() < 0.5 { -1.0 } else { 1.0 });
    let variant = if s.next() < 0.5 { 0 } else { 1 };
    let mut flags = match e.blend {
        ParticleBlend::Additive => particles::P_ADDITIVE,
        ParticleBlend::Alpha => 0,
    };
    if streak {
        flags |= particles::P_STREAK;
    }
    if p.upright {
        flags |= FLAG_UPRIGHT;
    }
    if s.next() < 0.5 {
        flags |= FLAG_MIRROR;
    }
    if b.ground.is_some() {
        flags |= FLAG_FLOOR;
    }
    if !p.stirred {
        flags |= FLAG_STEADY;
    }
    let (turn, spin) = if p.upright { (0.0, 0.0) } else { (turn * core::f64::consts::TAU, spin) };
    let rank = (s.next() * 65535.0) as u32;
    // where it lies in its cloud: off the middle of its birth, and the way it goes off its axis
    let axis = b.aim.axis();
    let off_axis = math::sub(d, math::mul(axis, math::dot(d, axis)));
    let side = math::norm(math::add(off, math::mul(off_axis, 1.5)));
    let side = if math::dot(side, side) > 0.0 { side } else { [0.0, 1.0, 0.0] };
    // the swirl: its phases go with the time of birth (those born together go together) and a little with the place
    let rate = p.swirl[1] as f64;
    let wrap = |v: f64| (v - core::f64::consts::TAU * math::floor(v / core::f64::consts::TAU)) as f32;
    let when = (b.time - ago) * rate;
    let seed = |k: u32| (particles::hash(e.seed.wrapping_mul(3).wrapping_add(k)) >> 8) as f64 / (1u32 << 24) as f64 * core::f64::consts::TAU;
    let q = [wrap(seed(0) + 0.9 * off[0] - 0.6 * when), wrap(seed(1) + 0.9 * off[1] - when), wrap(seed(2) + 0.9 * off[2] - 0.4 * when)];
    let f = |v: f64| (v as f32).to_bits();
    let k = m.strength;
    let tint = |c: [f32; 4]| [c[0] * m.tint[0], c[1] * m.tint[1], c[2] * m.tint[2]].map(|v| v.min(60000.0));
    let (c0, c1) = (tint(e.color[0]), tint(e.color[1]));
    let (o0, o1) = ((e.color[0][3] * k).min(1.0), (e.color[1][3] * k).min(1.0));
    let glow = p.glow.map(|g| g.map(|v| (v * k).min(60000.0)));
    let sheet = (p.sheet.index() as u32) << 8 | variant;
    [f(pos[0]), f(pos[1]), f(pos[2]), born, f(vel[0]), f(vel[1]), f(vel[2]), f(life),
     halves(e.size[0] * m.size, e.size[1] * m.size), halves(c0[0], c0[1]), halves(c0[2], o0), halves(c1[0], c1[1]), halves(c1[2], o1), halves(e.gravity, e.drag),
     flags | (crate::to_half(e.stretch) as u32) << 16, sheet | rank << 16,
     halves(glow[0][0], glow[0][1]), halves(glow[0][2], p.cool[0]), halves(glow[1][0], glow[1][1]), halves(glow[1][2], p.cool[1]),
     halves(b.wind[0] * p.wind, b.wind[1] * p.wind), halves(p.grow, p.thin), halves(p.fade[0], p.fade[1]), halves(turn as f32, spin as f32),
     halves(p.swirl[0] * m.size, p.swirl[1]), f(b.ground.unwrap_or(0.0)), halves(m.slope[0], m.slope[1]), octahedral(side),
     halves(p.shade, b.gusts[1]), halves(p.through, b.gusts[0]), halves(q[0], q[1]), halves(q[2], 0.0) | b.gust_at << 16]
}

/// (tests and tools) where a record is at this age (s), relative to what it was made with (Scene::smoke_origin), as smoke.wgsl's `place` computes it, in f64: gravity along
/// -y and a linear drag towards the wind, v' = -k (v - w) + g, in closed form; the swirl, four waves of its phases each across its own
/// direction, that grows in with 1 - e^(-rate t); lifted off the ground by a smooth maximum.  (2026-12-22) With Gusts: the wind grows evenly with
/// the height over its birth, w (1 + rise (y - y0)), which has a closed form too; the gusts carry it from where they were at its birth to where
/// they are, as soon as its drag lets them
pub fn place(rec: &[u32], age: f64) -> V3 {
    place_among(rec, age, &[], [0.0; 3])
}

/// (tests and tools) `place` where these stir the air (Scene::set_stirs; origin: Scene::smoke_origin)
pub fn place_among(rec: &[u32], age: f64, stirs: &[Stir], origin: V3) -> V3 {
    let g = |i: usize| f32::from_bits(rec[i]) as f64;
    let half = |i: usize, hi: bool| crate::from_half(if hi { (rec[i] >> 16) as u16 } else { rec[i] as u16 }) as f64;
    let (p0, v0) = ([g(0), g(1), g(2)], [g(4), g(5), g(6)]);
    let (grav, k) = (half(13, false), half(13, true));
    let mut at = p0;
    if k > 1e-4 {
        let e = math::exp(-k * age);
        let a = [half(20, false), -grav / k, half(20, true)];
        at = math::add(at, math::add(math::mul(a, age), math::mul(math::sub(v0, a), (1.0 - e) / k)));
        let (rise, strength) = (half(28, true), half(29, true));
        let u = (1.0 - e) / k;
        if rise > 0.0 {
            let b = (v0[1] - a[1]) / k;
            let higher = rise * (a[1] * (0.5 * age * age - age / k + u / k) + b * (age - 2.0 * u + age * e));
            at = math::add(at, math::mul([a[0], 0.0, a[2]], higher.max(0.0)));
        }
        if strength > 0.0 {
            let born = rec[3].wrapping_add(rec[31] & 0xFFFF_0000) as f64 * 1e-6;
            let (from, to) = (gusts(born), gusts(born + age));
            let (l, q) = (strength * (1.0 - e) * (to[0] - from[0]), strength * (1.0 - e) * (to[1] - from[1]));
            at = math::add(at, [a[0] * l - a[2] * q, 0.0, a[2] * l + a[0] * q]);
        }
    } else {
        at = math::add(at, math::add(math::mul(v0, age), [0.0, -0.5 * grav * age * age, 0.0]));
    }
    let (far, rate) = (half(24, false), half(24, true));
    if far > 0.0 {
        let w = rate * age;
        let q = [half(30, false) + 0.31 * w, half(30, true) + 0.5 * w, half(31, false) + 0.23 * w];
        let sin = |v: f64| math::sincos(v).0;
        let (a, b, c) = (sin(q[0] + 2.0 * q[1]), sin(q[1] + 2.0 * q[2] + 1.3), sin(2.0 * q[0] + q[2] + 2.1));
        let (d, e) = (0.35 * sin(q[1] - q[0] + 3.0 * q[2] + 4.2), 0.35 * sin(3.0 * q[0] - q[1] + q[2] + 0.7));
        at = math::add(at, math::mul([b + d, c + d + e, a + e], far * (1.0 - math::exp(-rate * age.max(0.0)))));
    }
    if rec[14] & FLAG_STEADY == 0 {
        for s in stirs {
            at = math::sub(s.drives(math::add(at, origin)), origin);
        }
    }
    if rec[14] & FLAG_FLOOR != 0 {
        let t = (age / g(7)).clamp(0.0, 1.0);
        let h = 0.5 * (half(8, false) + (half(8, true) - half(8, false)) * if t > 0.0 { math::pow(t, half(21, false)) } else { 0.0 });
        let low = g(25) + half(26, false) * (at[0] - p0[0]) + half(26, true) * (at[2] - p0[2]) + 0.45 * h;
        let (d, soft) = (at[1] - low, 0.25 * h);
        at[1] = low + 0.5 * (d + math::sqrt(d * d + soft * soft));
    }
    at
}

// ---------------------------------------------------------------- the renderer's part

/// smoke.wgsl's entry points in the order of their modules
const ENTRIES: [&str; 9] = ["cs_smoke", "vs_whole", "fs_distance", "vs_puff", "fs_puff", "fs_over", "fs_moved", "vs_spark", "fs_spark"];

/// the pipelines of one target's format
struct Over {
    over: RenderPipeline,
    sparks: RenderPipeline,
}

/// the layouts, pipelines and sheets, made with the first scene that has a puff
pub(crate) struct Post {
    m: Vec<ShaderModule>,
    cs_layout: BindGroupLayout,
    draw_layout: BindGroupLayout,
    depth_layout: BindGroupLayout,
    sheet_layout: BindGroupLayout,
    over_layout: BindGroupLayout,
    over_pl: PipelineLayout,
    cs: ComputePipeline,
    distance: RenderPipeline,
    puffs: RenderPipeline,
    moved: RenderPipeline,
    /// into the renderer's colour format, into the scene's image in linear light
    plain: Option<Over>,
    hdr: Option<Over>,
    smp: Sampler,
    shadow_smp: Sampler,
    sheet_modules: [ShaderModule; 6],
    sheets: Option<Sheets>,
    /// counts the sheets made (the nodes' groups follow)
    sheets_gen: u32,
}

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> Result<(Vec<ShaderModule>, [ShaderModule; 6])> {
    let m = |w: &[u32]| ShaderModule::from_spirv(dev, w);
    let mut v = Vec::new();
    for w in [crate::CS_SMOKE_SPV, crate::VS_WHOLE_SPV, crate::FS_DISTANCE_SPV, crate::VS_PUFF_SPV, crate::FS_PUFF_SPV, crate::FS_OVER_SPV, crate::FS_MOVED_SPV, crate::VS_SPARK_SPV, crate::FS_SPARK_SPV] {
        v.push(m(w)?);
    }
    Ok((v, [m(crate::CS_NOISE_SPV)?, m(crate::CS_FLOW_SPV)?, m(crate::CS_DENSITY_SPV)?, m(crate::CS_SUM_SPV)?, m(crate::CS_PROJECT_SPV)?, m(crate::CS_MIP_SPV)?]))
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> Result<(Vec<ShaderModule>, [ShaderModule; 6])> {
    let a = ShaderModule::from_wgsl(dev, crate::SMOKE_WGSL)?;
    let b = ShaderModule::from_wgsl(dev, crate::SMOKE_SHEET_WGSL)?;
    Ok((alloc::vec![a; 9], core::array::from_fn(|_| b.clone())))
}

/// the layer's light and opacity, what goes with it (motion, distance, share)
const LAYER: Format = Format::Rgba16Float;

impl Post {
    fn new(dev: &Device) -> Result<Post> {
        let (m, sheet_modules) = modules(dev)?;
        let b = |binding, kind, stages| Binding { binding, kind, stages };
        let (cs, vs, fs) = (Stages::COMPUTE, Stages::VERTEX, Stages::FRAGMENT);
        use BindingKind::{Sampler as Smp, StorageBuffer as Rw, StorageBufferRead as Ro, Texture as Tex, UniformBuffer as Uni};
        let cs_layout = dev.create_bind_group_layout(&[b(0, Uni, cs), b(1, Ro, cs), b(2, Rw, cs), b(3, Rw, cs), b(4, Uni, cs), b(5, Ro, cs), b(6, Rw, cs), b(7, Tex, cs), b(8, Smp, cs),
                                                       b(13, Rw, cs)])?;
        let draw_layout = dev.create_bind_group_layout(&[b(0, Uni, vs | fs), b(4, Uni, fs), b(12, Uni, fs), b(9, Ro, vs), b(10, Ro, vs), b(11, Ro, vs)])?;
        let depth_layout = dev.create_bind_group_layout(&[b(0, Tex, fs)])?;
        let sheet_layout = dev.create_bind_group_layout(&[b(1, Tex, fs), b(4, Tex, fs), b(5, Tex, fs), b(6, Tex, fs), b(7, Smp, fs)])?;
        let over_layout = dev.create_bind_group_layout(&[b(0, Tex, fs), b(1, Tex, fs), b(2, Tex, fs), b(3, Tex, fs)])?;
        let pl = |g: &[&BindGroupLayout]| dev.create_pipeline_layout(&PipelineLayoutDesc { groups: g, push_constants: 0 });
        let (cs_pl, depth_pl, puff_pl, over_pl) = (pl(&[&cs_layout])?, pl(&[&draw_layout, &depth_layout])?, pl(&[&draw_layout, &sheet_layout])?, pl(&[&draw_layout, &over_layout])?);
        let cs = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &cs_pl, shader: ShaderStage::new(&m[0], ENTRIES[0]) })?;
        let draw = |layout: &PipelineLayout, v: usize, f: usize, targets: &[ColorTarget]| pipeline(dev, &m, layout, v, f, targets, &[]);
        let over = |format| ColorTarget { format, blend: Some(Blend::PREMULTIPLIED), write_mask: 0xF };
        let plain = |format| ColorTarget { format, blend: None, write_mask: 0xF };
        let distance = draw(&depth_pl, 1, 2, &[plain(Format::R32Float)])?;
        let puffs = draw(&puff_pl, 3, 4, &[over(LAYER), over(LAYER)])?;
        let moved = draw(&over_pl, 1, 6, &[plain(crate::temporal::MOTION)])?;
        let smp = dev.create_sampler(&SamplerDesc::LINEAR)?;
        let shadow_smp = dev.create_sampler(&SamplerDesc { compare: Some(Compare::GreaterEqual), mip: Filter::Nearest, ..SamplerDesc::LINEAR })?;
        Ok(Post { m, cs_layout, draw_layout, depth_layout, sheet_layout, over_layout, over_pl, cs, distance, puffs, moved, plain: None, hdr: None, smp, shadow_smp, sheet_modules, sheets: None,
                  sheets_gen: 0 })
    }

    /// the pipelines into the picture, in linear light or in the renderer's format
    fn over_for(&mut self, dev: &Device, hdr: bool, color: Format, encode: bool) -> Result<()> {
        let there = if hdr { &self.hdr } else { &self.plain };
        if there.is_some() {
            return Ok(());
        }
        let enc = [Constant { id: 0, value: 1.0 }];
        let constants: &[Constant] = if encode && !hdr { &enc } else { &[] };
        let target = [ColorTarget { format: if hdr { Format::Rgba16Float } else { color }, blend: Some(Blend::PREMULTIPLIED), write_mask: 0xF }];
        let o = Over { over: pipeline(dev, &self.m, &self.over_pl, 1, 5, &target, constants)?, sparks: pipeline(dev, &self.m, &self.over_pl, 7, 8, &target, constants)? };
        *(if hdr { &mut self.hdr } else { &mut self.plain }) = Some(o);
        Ok(())
    }
}

fn pipeline(dev: &Device, m: &[ShaderModule], layout: &PipelineLayout, v: usize, f: usize, targets: &[ColorTarget], constants: &[Constant]) -> Result<RenderPipeline> {
    dev.create_render_pipeline(&RenderPipelineDesc {
        layout,
        vertex: ShaderStage::new(&m[v], ENTRIES[v]),
        fragment: Some(ShaderStage { module: &m[f], entry: ENTRIES[f], constants }),
        buffers: &[],
        topology: Topology::Triangles,
        cull: Cull::None,
        front_cw: false,
        targets,
        depth: None,
    })
}

/// a depth attachment's images: the distances, the layer, what goes with it, and the groups that read them
struct Images {
    distances: Texture,
    layer: Texture,
    with_it: Texture,
    g_depth: BindGroup,
    g_over: BindGroup,
    /// with the sheets of this count
    g_sheet: OnceCell<(u32, BindGroup)>,
}

/// a link of the chain (as hiz.rs): the attachment's view (it keeps it alive), its images at the full and at half the size, when it was last
/// used
pub(crate) struct Node {
    depth: TextureView,
    images: [OnceCell<Images>; 2],
    used: Cell<u64>,
    next: OnceCell<Box<Node>>,
}

impl Node {
    fn images(&self, dev: &Device, p: &Post, half: bool) -> Result<&Images> {
        let cell = &self.images[half as usize];
        if let Some(i) = cell.get() {
            return Ok(i);
        }
        let (w, h) = layer_size(self.depth.size(), half);
        let image = |f| dev.create_texture(&TextureDesc::d2(w, h, f, TextureUsage::COLOR_TARGET | TextureUsage::SAMPLED));
        let (distances, layer, with_it) = (image(Format::R32Float)?, image(LAYER)?, image(LAYER)?);
        let g_depth = dev.create_bind_group(&BindGroupDesc { layout: &p.depth_layout, entries: &[BindEntry { binding: 0, resource: Resource::Texture(&self.depth) }] })?;
        let g_over = dev.create_bind_group(&BindGroupDesc { layout: &p.over_layout, entries: &[BindEntry { binding: 0, resource: Resource::Texture(&self.depth) }, tex(1, &distances), tex(2, &layer),
                                                                                               tex(3, &with_it)] })?;
        let _ = cell.set(Images { distances, layer, with_it, g_depth, g_over, g_sheet: OnceCell::new() });
        cell.get().ok_or(GpuError::Invalid("smoke: no images"))
    }
}

fn tex(binding: u32, t: &Texture) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Texture(t.view()) }
}

fn buf(binding: u32, buffer: &Buffer) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Buffer { buffer, offset: 0, size: 0 } }
}

fn layer_size((w, h): (u32, u32), half: bool) -> (u32, u32) {
    if half { (w.div_ceil(2), h.div_ceil(2)) } else { (w, h) }
}

/// the node of a depth attachment: found in the chain, or made and put at its end
fn find<'a>(head: &'a OnceCell<Box<Node>>, depth: &TextureView, now: u64) -> &'a Node {
    let mut at = head;
    loop {
        match at.get() {
            Some(n) if n.depth.same(depth) => {
                n.used.set(now);
                return n;
            }
            Some(n) => at = &n.next,
            None => {
                let _ = at.set(Box::new(Node { depth: depth.clone(), images: Default::default(), used: Cell::new(now), next: OnceCell::new() }));
                if let Some(n) = at.get() {
                    return n;
                }
            }
        }
    }
}

/// keep the nodes used at or after `since` whose sheets are the renderer's (the others go when the GPU is done with them)
fn prune(head: &mut OnceCell<Box<Node>>, since: u64, sheets: u32) {
    let mut keep = Vec::new();
    let mut cur = head.take();
    while let Some(mut n) = cur {
        cur = n.next.take();
        let old = n.images.iter().filter_map(|i| i.get()).any(|i| i.g_sheet.get().is_some_and(|g| g.0 != sheets));
        if n.used.get() >= since && !old {
            keep.push(n);
        }
    }
    let mut next = OnceCell::new();
    while let Some(mut n) = keep.pop() {
        n.next = next;
        next = OnceCell::new();
        let _ = next.set(n);
    }
    *head = next;
}

/// what the renderer keeps for smoke
#[derive(Default)]
pub(crate) struct RendererSmoke {
    post: Option<Box<Post>>,
    nodes: OnceCell<Box<Node>>,
}

// ---------------------------------------------------------------- the scene's part

/// bytes of smoke.wgsl's Smoke, of a Ready
const BLOCK_BYTES: u64 = 4 * (STIRS_AT + 2 * STIRS_MAX * STIR_WORDS) as u64;
/// where the stirs stand in it (words): how many now and in the last frame, then those of now, those of then
const STIRS_AT: usize = 136;
const STIR_WORDS: usize = 12;
const READY_BYTES: u64 = 160;
/// the list's head (a VkDrawIndirectCommand)
const HEAD_BYTES: u64 = 16;
/// (L2) smoke.wgsl's `after`: the sort's dispatch (groups, 1, 1, 0) and the draw of the passes over the picture (vertices, 1, 0, 0), both
/// with nothing to do until cs_smoke lists a puff
const ARGS_BYTES: u64 = 32;
const ARGS_NONE: [u32; 8] = [0, 1, 1, 0, 0, 1, 0, 0];

/// a scene's smoke
pub(crate) struct SceneSmoke {
    pub ring: Ring<WORDS>,
    list: Buffer,
    list_cap: u32,
    ready: Buffer,
    meter: Buffer,
    block: Buffer,
    /// (L2) what the passes after cs_smoke do (ARGS_BYTES): without a puff in view the sort, the distances, the layer over the picture and
    /// the motion are left out on the GPU, and the picture is the same (the layer would stay empty)
    args: Buffer,
    /// the groups of its sort, its compute shader, its draws, made for a shadow map of this size and this room for lights
    groups: Option<(BindGroup, BindGroup, BindGroup)>,
    of: (u32, u32),
    /// per frame in flight the block and the list's head, the records born
    stage: Vec<Option<Buffer>>,
    up: Vec<Option<Buffer>>,
    /// this frame has some (something may be alive), with the layer at half the picture's size, with streaks
    pub on: bool,
    half: bool,
    streaks: bool,
    /// the time of the last frame that went out, of the one prepared
    seen: Option<f64>,
    now: f64,
    /// what stirred it in that frame, in this one
    stirred: [Vec<Stir>; 2],
    /// what the records' places are relative to: the scene's origin when something was born and nothing lived
    pub origin: V3,
}

/// a scene's settings for its smoke
#[derive(Clone, Copy)]
pub(crate) struct Settings {
    /// None: the puffs are not drawn
    pub detail: Option<SmokeDetail>,
    /// a bit per Sheet its emitters showed so far; one of them was a streak
    pub kinds: u32,
    pub streaks: bool,
}

impl Settings {
    pub(crate) const fn new() -> Settings {
        Settings { detail: Some(SmokeDetail::new()), kinds: 0, streaks: false }
    }

    /// an emitter with a puff joins
    pub(crate) fn add(&mut self, e: &Emitter) {
        if let Some(p) = &e.puff {
            if e.shape == ParticleShape::Streak {
                self.streaks = true;
            } else {
                self.kinds |= 1 << p.sheet.index();
            }
        }
    }
}

/// what Scene::prepare hands over
pub(crate) struct Frame<'a> {
    pub settings: Settings,
    pub time: f64,
    pub camera: &'a crate::Camera,
    pub origin: V3,
    /// towards the sun (a unit vector), the ambient radiance or the sky light
    pub sun: V3,
    pub ambient: [f32; 3],
    pub sky: Option<crate::SkyLight>,
    /// the camera's view block as the scene is drawn but for the shift, the shift (NDC), the last frame's view_proj without one
    pub block: &'a [f32; 60],
    pub shift: [f64; 2],
    pub before: Option<[f32; 16]>,
    /// the target's size (Renderer::set_size)
    pub size: (u32, u32),
    pub viewmodel: bool,
    /// the scene has air (air.rs)
    pub air: bool,
    pub lights: &'a Buffer,
    pub punctual: (&'a Buffer, u32),
    /// what stirs it
    pub stirs: &'a [Stir],
}

impl SceneSmoke {
    pub(crate) fn new(dev: &Device, cap: u32, now: f64, frames: usize) -> Result<SceneSmoke> {
        let list_cap = cap.checked_next_power_of_two().unwrap_or(1 << 24).max(SORT_TILE);
        let storage = |size, more| dev.create_buffer(&BufferDesc { size, usage: BufferUsage::STORAGE | more, memory: MemoryKind::Device });
        Ok(SceneSmoke {
            ring: Ring::new(dev, cap, now)?,
            list: storage(HEAD_BYTES + 16 * list_cap as u64, BufferUsage::INDIRECT)?,
            list_cap,
            ready: storage(cap as u64 * READY_BYTES, BufferUsage::NONE)?,
            meter: storage(16, BufferUsage::NONE)?,
            block: dev.create_buffer(&BufferDesc { size: BLOCK_BYTES, usage: BufferUsage::UNIFORM, memory: MemoryKind::Device })?,
            args: storage(ARGS_BYTES, BufferUsage::INDIRECT)?,
            groups: None,
            of: (0, 0),
            stage: (0..frames).map(|_| None).collect(),
            up: (0..frames).map(|_| None).collect(),
            on: false,
            half: false,
            streaks: false,
            seen: None,
            now,
            stirred: Default::default(),
            origin: [0.0; 3],
        })
    }

    /// the frame went out
    pub(crate) fn submitted(&mut self) {
        if self.on {
            self.ring.submitted();
        }
        self.seen = Some(self.now);
        self.stirred.swap(0, 1);
    }

    /// (tests, tools) the frame's list: a VkDrawIndirectCommand, then per puff 4 u32 (key, place in the ring, 1 for a streak, 0), sorted
    pub(crate) fn list(&self) -> &Buffer {
        &self.list
    }

    pub(crate) fn ready(&self) -> &Buffer {
        &self.ready
    }

    /// (Scene::prepare) the records born, the block, the groups -> bytes that go up
    pub(crate) fn prepare(&mut self, r: &Renderer, slot: usize, fr: &Frame) -> Result<u64> {
        self.now = fr.time;
        self.on = false;
        self.stirred[1].clear();
        self.stirred[1].extend_from_slice(fr.stirs);
        let Some(d) = fr.settings.detail.filter(|_| self.ring.alive(fr.time)) else { return Ok(0) };
        if fr.size.0 == 0 || fr.size.1 == 0 {
            return Err(GpuError::Invalid("Scene::prepare: an emitter's Puff needs the target's size (Renderer::set_size)"));
        }
        let (Some(p), dev) = (r.smoke.post.as_deref(), &r.dev) else { return Err(GpuError::Invalid("Scene::prepare: no smoke pipelines")) };
        let Some(sheets) = &p.sheets else { return Err(GpuError::Invalid("Scene::prepare: no sheets")) };
        self.on = true;
        self.half = d.half;
        self.streaks = fr.settings.streaks;
        let key = (r.shadow.size, fr.punctual.1);
        if self.groups.is_none() || self.of != key {
            let g = |layout, entries: &[BindEntry]| dev.create_bind_group(&BindGroupDesc { layout, entries });
            let sort = g(&r.sort_layout, &[buf(0, &self.list)])?;
            let cs = g(&p.cs_layout, &[buf(0, &self.block), buf(1, &self.ring.buf), buf(2, &self.list), buf(3, &self.ready), buf(4, fr.lights), buf(5, fr.punctual.0), buf(6, &self.meter),
                                       BindEntry { binding: 7, resource: Resource::Texture(r.shadow.map()) }, BindEntry { binding: 8, resource: Resource::Sampler(&p.shadow_smp) },
                                       buf(13, &self.args)])?;
            let draw = g(&p.draw_layout, &[buf(0, &self.block), buf(4, fr.lights), buf(12, &r.shadow.air.ubo), buf(9, &self.list), buf(10, &self.ready), buf(11, &self.meter)])?;
            self.groups = Some((sort, cs, draw));
            self.of = key;
        }
        let bytes = self.ring.upload(dev, &mut self.up[slot])?;
        // ---- the block
        let mut w = [0f32; BLOCK_BYTES as usize / 4];
        let mut shifted = *fr.block;
        Scene::shifted(&mut shifted, fr.shift);
        w[..16].copy_from_slice(&shifted[..16]);
        w[16..32].copy_from_slice(&fr.block[..16]);
        w[32..48].copy_from_slice(&fr.before.unwrap_or(core::array::from_fn(|k| fr.block[k])));
        let v4 = |v: V3, x: f64| [v[0] as f32, v[1] as f32, v[2] as f32, x as f32];
        let c = fr.camera;
        w[48..52].copy_from_slice(&v4(math::sub(c.eye, fr.origin), fr.air as u32 as f64));
        w[52..56].copy_from_slice(&v4(c.forward, c.near));
        w[56..60].copy_from_slice(&v4(math::cross(c.forward, c.up), fr.shift[0]));
        w[60..64].copy_from_slice(&v4(c.up, fr.shift[1]));
        w[64..68].copy_from_slice(&[fr.block[46], fr.block[47], c.ortho.is_some() as u32 as f32, fr.viewmodel as u32 as f32]);
        let (lw, lh) = layer_size(fr.size, d.half);
        w[68..72].copy_from_slice(&[fr.size.0 as f32, fr.size.1 as f32, lw as f32, lh as f32]);
        match &fr.sky {
            Some(k) => {
                w[72..76].copy_from_slice(&[k.sky[0], k.sky[1], k.sky[2], 1.0]);
                w[76..79].copy_from_slice(&k.ground);
                w[80..83].copy_from_slice(&k.glow);
                let l = math::len([fr.sun[0], 0.0, fr.sun[2]]);
                if l > 1e-9 {
                    (w[84], w[86]) = ((fr.sun[0] / l) as f32, (fr.sun[2] / l) as f32);
                }
            }
            None => w[72..75].copy_from_slice(&fr.ambient),
        }
        // (how far a puff went since the last frame: only where there was one)
        let since = match (fr.before, self.seen) {
            (Some(_), Some(t)) => (fr.time - t).clamp(0.0, 1.0),
            _ => 0.0,
        };
        for (k, v) in [particles::micros(fr.time - self.ring.epoch), self.ring.cap, (since * 1e6) as u32, sheets.frames].into_iter().enumerate() {
            w[88 + k] = f32::from_bits(v);
        }
        // (block[45]: the camera's fy, half the picture's height over tan(fov / 2) or per world unit)
        let fy = fr.block[45];
        w[92..96].copy_from_slice(&[d.cover, d.tile as f32, fy, 0.5 * lh as f32 * fy]);
        for (k, f) in sheets.first.iter().enumerate() {
            w[96 + 4 * k] = f32::from_bits(*f);
        }
        w[128..132].copy_from_slice(&v4(math::sub(self.origin, fr.origin), 0.0));
        // (what stirred it in the last frame: a puff's motion on the screen is between the two)
        for (k, stirs) in [&self.stirred[1], if since > 0.0 { &self.stirred[0] } else { &self.stirred[1] }].into_iter().enumerate() {
            w[132 + k] = f32::from_bits(stirs.len() as u32);
            for (j, s) in stirs.iter().enumerate() {
                let at = STIRS_AT + (k * STIRS_MAX + j) * STIR_WORDS;
                w[at..at + 4].copy_from_slice(&v4(math::sub(s.at, fr.origin), s.radius as f64 * s.radius as f64));
                w[at + 4..at + 10].copy_from_slice(&[1.0 / s.height, s.spin, s.lift, 0.0, s.along[0], s.along[1]]);
            }
        }
        let st = match &self.stage[slot] {
            Some(b) => b,
            None => self.stage[slot].insert(dev.create_buffer(&BufferDesc { size: BLOCK_BYTES + HEAD_BYTES + ARGS_BYTES, usage: BufferUsage::NONE, memory: MemoryKind::Upload })?),
        };
        st.write(0, &w)?;
        st.write(BLOCK_BYTES, &[6u32, 0, 0, 0])?;
        st.write(BLOCK_BYTES + HEAD_BYTES, &ARGS_NONE)?;
        Ok(bytes + BLOCK_BYTES + HEAD_BYTES + ARGS_BYTES)
    }
}

// ---------------------------------------------------------------- a frame

/// a frame's smoke: what its passes bind
#[derive(Clone, Copy)]
pub(crate) struct Now<'a> {
    s: &'a SceneSmoke,
    p: &'a Post,
    images: &'a Images,
    sort: &'a BindGroup,
    cs: &'a BindGroup,
    draw: &'a BindGroup,
    sheet: &'a BindGroup,
}

impl Renderer {
    /// (Scene::prepare) the pipelines and the sheets this scene's emitters want, made with the first of them; images no frame used lately go
    pub(crate) fn smoke_ready(&mut self, st: &Settings, hdr: bool) -> Result<()> {
        let since = self.hiz_clock.get().saturating_sub(crate::hiz::KEEP);
        let Some(d) = st.detail.filter(|_| st.kinds != 0 || st.streaks) else { return Ok(()) };
        let dev = &self.dev;
        let sm = &mut self.smoke;
        let p = match &mut sm.post {
            Some(p) => p,
            None => sm.post.insert(Box::new(Post::new(dev)?)),
        };
        p.over_for(dev, hdr, self.desc.color, self.desc.encodes_srgb())?;
        let have = p.sheets.as_ref().map_or((0, 0, 0), |s| (s.kinds, s.tile, s.frames));
        // (a scene of streaks alone: the cheapest sheet, its groups want one)
        let want = if st.kinds == 0 { 1 << Sheet::Dust.index() } else { st.kinds };
        let same = (have.1, have.2) == (d.tile, d.frames);
        if have.0 & want != want || !same {
            p.sheets = Some(smoke_sheet::bake(dev, &p.sheet_modules, want | if same { have.0 } else { 0 }, d.tile, d.frames)?);
            p.sheets_gen += 1;
        }
        prune(&mut sm.nodes, since, p.sheets_gen);
        Ok(())
    }

    /// (tests, tools) the sheets: the light from the right, above and behind with the opacity, from the left, below and before with the heat,
    /// the motion; VARIANTS x frames layers per kind
    pub fn smoke_sheets(&self) -> Option<[&Texture; 3]> {
        self.smoke.post.as_ref().and_then(|p| p.sheets.as_ref()).map(|s| [&s.a, &s.b, &s.m])
    }

    /// (record) this frame's smoke over a depth attachment, if it has some
    pub(crate) fn smoke_now<'a>(&'a self, s: &'a Scene, depth: &TextureView, now: u64) -> Result<Option<Now<'a>>> {
        let Some(k) = s.smoke.as_ref().filter(|k| k.on) else { return Ok(None) };
        if !depth.usage().contains(TextureUsage::SAMPLED) {
            return Err(GpuError::Invalid("record: an emitter's Puff needs a depth attachment with TextureUsage::SAMPLED"));
        }
        let (Some(p), Some((sort, cs, draw))) = (self.smoke.post.as_deref(), &k.groups) else { return Err(GpuError::Invalid("record: Scene::prepare comes first")) };
        let node = find(&self.smoke.nodes, depth, now);
        let images = node.images(&self.dev, p, k.half)?;
        let sheet = match images.g_sheet.get() {
            Some(g) if g.0 == p.sheets_gen => &g.1,
            Some(_) => return Err(GpuError::Invalid("record: the sheets were made anew after Scene::prepare")),
            None => {
                let Some(sh) = &p.sheets else { return Err(GpuError::Invalid("record: no sheets")) };
                let g = self.dev.create_bind_group(&BindGroupDesc { layout: &p.sheet_layout, entries: &[tex(1, &images.distances), tex(4, &sh.a), tex(5, &sh.b), tex(6, &sh.m),
                                                                                                       BindEntry { binding: 7, resource: Resource::Sampler(&p.smp) }] })?;
                &images.g_sheet.get_or_init(|| (p.sheets_gen, g)).1
            }
        };
        Ok(Some(Now { s: k, p, images, sort, cs, draw, sheet }))
    }

    /// (record, with the frame's copies) the records born, the block, the list's head, the meter
    pub(crate) fn smoke_copies<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        let Some(k) = s.smoke.as_ref().filter(|k| k.on) else { return };
        let Some(st) = k.stage.get(s.slot).and_then(|b| b.as_ref()) else { return };
        k.ring.record(e, k.up[s.slot].as_ref());
        e.copy_buffer(st, 0, &k.block, 0, BLOCK_BYTES);
        e.copy_buffer(st, BLOCK_BYTES, &k.list, 0, HEAD_BYTES);
        e.copy_buffer(st, BLOCK_BYTES + HEAD_BYTES, &k.args, 0, ARGS_BYTES);
        e.fill_buffer(&k.meter, 0, 16, 0);
    }

    /// the puffs moved, lit, sorted and drawn into the layer.  Before: the cascades' maps in Layout::Sampled (their passes end so), the depth
    /// buffer too; after: the layer's images in Layout::Sampled.  (L2) The sort and the passes over the picture take their work from what
    /// cs_smoke listed (`args`): with no puff in view none (the layer's images are still cleared, so they read as empty)
    pub(crate) fn smoke_layer<'a>(&'a self, e: &mut CommandEncoder<'a>, n: &Now<'a>) {
        e.set_compute_pipeline(&n.p.cs);
        e.set_bind_group(0, n.cs);
        e.dispatch(n.s.ring.cap.div_ceil(64), 1, 1);
        e.barrier(Access::COMPUTE_WRITE, Access::COMPUTE_READ | Access::COMPUTE_WRITE | Access::INDIRECT);
        self.sort_steps(e, n.sort, n.s.list_cap, Some((&n.s.args, 0)));
        e.barrier(Access::COMPUTE_WRITE, Access::INDIRECT | Access::GRAPHICS_READ);
        let fresh = |t: &'a Texture, load| ColorAttachment { view: t.view(), load, clear: [0.0; 4], store: true, before: Layout::Undefined, after: Layout::Sampled };
        e.begin_render(&RenderPassDesc { color: &[fresh(&n.images.distances, Load::Discard)], depth: None });
        e.set_render_pipeline(&n.p.distance);
        e.set_bind_group(0, n.draw);
        e.set_bind_group(1, &n.images.g_depth);
        e.draw_indirect(&n.s.args, 16);
        e.end_render();
        e.begin_render(&RenderPassDesc { color: &[fresh(&n.images.layer, Load::Clear), fresh(&n.images.with_it, Load::Clear)], depth: None });
        e.set_render_pipeline(&n.p.puffs);
        e.set_bind_group(0, n.draw);
        e.set_bind_group(1, n.sheet);
        e.draw_indirect(&n.s.list, 0);
        e.end_render();
    }

    /// into the running pass: the layer over the picture
    pub(crate) fn smoke_over<'a>(&'a self, e: &mut CommandEncoder<'a>, n: &Now<'a>, hdr: bool) {
        if let Some(o) = if hdr { &n.p.hdr } else { &n.p.plain } {
            e.set_render_pipeline(&o.over);
            e.set_bind_group(0, n.draw);
            e.set_bind_group(1, &n.images.g_over);
            e.draw_indirect(&n.s.args, 16);
        }
    }

    /// into the running pass: the streaks
    pub(crate) fn smoke_sparks<'a>(&'a self, e: &mut CommandEncoder<'a>, n: &Now<'a>, hdr: bool) {
        if let (true, Some(o)) = (n.s.streaks, if hdr { &n.p.hdr } else { &n.p.plain }) {
            e.set_render_pipeline(&o.sparks);
            e.set_bind_group(0, n.draw);
            e.set_bind_group(1, &n.images.g_over);
            e.draw_indirect(&n.s.list, 0);
        }
    }

    /// (temporal.rs, into its motion image) the puffs' motion
    pub(crate) fn smoke_moved<'a>(&'a self, e: &mut CommandEncoder<'a>, n: &Now<'a>) {
        e.set_render_pipeline(&n.p.moved);
        e.set_bind_group(0, n.draw);
        e.set_bind_group(1, &n.images.g_over);
        e.draw_indirect(&n.s.args, 16);
    }
}

impl Now<'_> {
    /// it has streaks
    pub(crate) fn streaks(&self) -> bool {
        self.s.streaks
    }
}
