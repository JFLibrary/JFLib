// pufftest -- (engine wave 1) the test group `smoke`: render3d's puffs (smoke.rs, smoke_sheet.rs) and ready-made effects (effects.rs) against
// references of its own (docs/RENDER3D.md "Rauch, Staub, Feuer"), on Voll and Basis:
//   the motion   gravity, drag and wind stepped on the CPU (Runge and Kutta), the swirl and the ground's edge laid on
//   the wind     (2026-12-22) more of it higher up and its gusts against the same, stepped with the wind there and then; what stirs the air: the hole
//                it makes, what does not feel it, the motion it gives the puffs
//   the picture  one puff half in a wall: its pictures read back, blended along their motion, lit from six sides by sun, ambient light and
//                lamps, faded by how much of its ball lies before the surface, its heat; pixel by pixel
//   the order    the list holds what is in the view, the farthest first; the same calls give the same picture
//   nothing      what must leave a picture byte for byte; an old emitter beside new ones
//   the limit    many large puffs held to a share of the picture; those beside the eye do not count
//   the history  with the anti-aliasing over time moving smoke is neither smeared nor leaves anything behind
//   the effects  every one of them, with puffs and as plain discs; what is refused

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::effects::{Dose, Effect, Effects, Source};
use render3d::{Antialias, Camera, Emission, Emitter, Gusts, Instance, Light, Material, ParticleShape, Puff, Renderer, Scene, Sheet, SmokeDetail, Stir, Sun, Tonemap, Transform};

use crate::common::{Off, cube, diff, linear_desc};
use crate::cpu;
use crate::smoketest::layers_of;
use crate::tests::{T, on_levels, read_depth};

const W: u32 = 320;
const H: u32 = 240;
/// the tangent of half the angle of view (1 radian)
const TAN: f64 = 0.546302489843790;

type V3 = [f64; 3];

fn add(a: V3, b: V3, k: f64) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn sin(x: f64) -> f64 {
    cpu::sincos(x).0
}

fn pow(x: f64, y: f64) -> f64 {
    if x > 0.0 { cpu::exp(y * cpu::ln(x)) } else { 0.0 }
}

/// a half in a record's word
fn half(w: u32, hi: bool) -> f64 {
    render3d::from_half(if hi { (w >> 16) as u16 } else { w as u16 }) as f64
}

fn words(t: &mut T, dev: &Device, b: &Buffer) -> Option<Vec<u32>> {
    let mut w = vec![0u32; b.size() as usize / 4];
    t.res(dev.queue().read_buffer(b, 0, &mut w), "read a buffer")?;
    Some(w)
}

/// a scene in linear light without tone mapping
struct Set {
    r: Renderer,
    s: Scene,
    off: Off,
}

const EYE: V3 = [0.0, 0.0, 5.0];

/// the eye at EYE, looking along -z at a wall that fills the right half, its front 0.3 behind the middle
fn set(t: &mut T, dev: &Device) -> Option<Set> {
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    t.res(r.set_size(W, H), "set_size")?;
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    let mesh = t.res(r.add_mesh(&cube().data()), "mesh")?;
    let material = t.res(r.add_material(&Material::color(0.25, 0.10, 0.05)), "material")?;
    t.res(s.add(Instance { mesh, material, transform: Transform { scale: [4.0, 4.0, 0.5], ..Transform::at([4.0, 0.0, -0.8]) } }), "wall")?;
    s.set_sun(&Sun { direction: [0.4, 0.5, 0.77], color: [1.4, 1.3, 1.1], ambient: [0.10, 0.12, 0.16] });
    s.set_tonemap(Tonemap::None);
    s.set_camera(&Camera::look_at(EYE, [0.0; 3], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.1, f64::INFINITY));
    t.res(s.set_particles(512), "set_particles")?;
    t.res(s.set_smoke(Some(&small(true))), "set_smoke")?;
    let off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
    Some(Set { r, s, off })
}

/// small pictures of the puffs (a rasteriser on the CPU makes these too), the layer at half the size of the picture or as large
fn small(half: bool) -> SmokeDetail {
    let mut d = SmokeDetail::new();
    (d.tile, d.frames, d.half) = (64, 8, half);
    d
}

/// the pictures an app has, the layer as large as the picture
fn whole() -> SmokeDetail {
    let mut d = SmokeDetail::new();
    d.half = false;
    d
}

fn shot(t: &mut T, dev: &Device, x: &mut Set, what: &str) -> Option<Vec<u8>> {
    crate::tests::shot(t, dev, &mut x.off, &mut x.r, &mut x.s, what)
}

/// what the last frame had: its list (key, place in the ring, 1 for a streak), the records, what was made ready to draw
struct Seen {
    list: Vec<[u32; 3]>,
    recs: Vec<[u32; 32]>,
    ready: Vec<[f32; 40]>,
    /// the clock of the births
    now: u32,
}

impl Seen {
    fn age(&self, rec: &[u32; 32]) -> f64 {
        (self.now.wrapping_sub(rec[3]) as f32 * 1e-6) as f64
    }
}

fn seen(t: &mut T, dev: &Device, s: &Scene) -> Option<Seen> {
    let Some((list, recs, ready)) = s.smoke_buffers() else {
        t.ok(false, "no smoke in the scene");
        return None;
    };
    let (l, r, d) = (words(t, dev, list)?, words(t, dev, recs)?, words(t, dev, ready)?);
    Some(Seen {
        list: (0..l[1] as usize).map(|k| [l[4 + k * 4], l[5 + k * 4], l[6 + k * 4]]).collect(),
        recs: r.chunks_exact(32).map(|c| core::array::from_fn(|k| c[k])).collect(),
        ready: d.chunks_exact(40).map(|c| core::array::from_fn(|k| f32::from_bits(c[k]))).collect(),
        now: ((s.time() - s.smoke_epoch()) * 1e6) as u64 as u32,
    })
}

pub fn smoke(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        let _ = motion_on(t, dev, level);
        let _ = wind_on(t, dev, level);
        let _ = stirs_on(t, dev, level);
        let _ = picture_on(t, dev, level);
        let _ = order_on(t, dev, level);
        let _ = nothing_on(t, dev, level);
        let _ = limit_on(t, dev, level);
        let _ = history_on(t, dev, level);
        let _ = inside_on(t, dev, level);
        let _ = effects_on(t, dev, level);
        let _ = refusals_on(t, dev, level);
    });
}

// ---------------------------------------------------------------- the motion

/// v' = -k (v - wind) - g, stepped over `age` (the classic method of Runge and Kutta, 1 ms)
fn stepped(mut at: V3, mut v: V3, k: f64, air: V3, down: f64, age: f64) -> V3 {
    let acc = |v: V3| [-k * (v[0] - air[0]), -k * (v[1] - air[1]) - down, -k * (v[2] - air[2])];
    let steps = cpu::floor(age / 1e-3) as usize + 1;
    let h = age / steps as f64;
    for _ in 0..steps {
        let k1 = acc(v);
        let v2 = add(v, k1, 0.5 * h);
        let k2 = acc(v2);
        let v3 = add(v, k2, 0.5 * h);
        let k3 = acc(v3);
        let v4 = add(v, k3, h);
        let k4 = acc(v4);
        at = add(add(add(add(at, v, h / 6.0), v2, h / 3.0), v3, h / 3.0), v4, h / 6.0);
        v = add(add(add(add(v, k1, h / 6.0), k2, h / 3.0), k3, h / 3.0), k4, h / 6.0);
    }
    at
}

/// where the GPU has the puffs.  The constants are the test's own, not what the record says
fn motion_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut x = set(t, dev)?;
    x.s.set_camera(&Camera::look_at([0.0, 4.0, 60.0], [0.0, 2.0, 0.0], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.1, f64::INFINITY));
    let wind = [3.0f32, -1.25];
    x.s.set_wind(wind);
    let (share, far, rate) = (0.75, 0.5, 1.25);
    // (what, its fall, its drag, with the swirl, over a slope)
    for (what, down, drag, swirled, sloped) in [("that falls without drag", 1.5, 0.0, false, false), ("that rises with drag into the wind", -1.5, 0.75, false, false),
                                                ("with the swirl", -1.5, 0.75, true, false), ("that goes down on a slope", 4.0, 0.75, false, true)] {
        x.s.clear_particles();
        let mut e = Emitter::new(77);
        (e.life, e.speed, e.spread, e.radius) = ([6.0, 6.0], [1.0, 4.0], 1.0, 0.5);
        (e.size, e.drag, e.gravity, e.color) = ([0.5, 2.0], drag as f32, down as f32, [[0.5, 0.5, 0.5, 0.9]; 2]);
        let mut p = Puff::new(Sheet::Dust);
        (p.wind, p.grow, p.fade, p.swirl) = (share as f32, 1.0, [0.0, 1.0], if swirled { [far as f32, rate as f32] } else { [0.0, 1.0] });
        e.puff = Some(p);
        let id = t.res(x.s.add_emitter(&e), "add_emitter")?;
        let t0 = x.s.time() + 1.0;
        x.s.set_time(t0);
        let mut em = Emission::new([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], 40);
        if sloped {
            (em.ground, em.slope) = (Some(0.25), [0.25, -0.125]);
        }
        t.res(x.s.emit_as(id, &em), "emit_as")?;
        let (mut worst, mut n, mut under) = (0.0f64, 0, 0);
        for after in [0.4, 1.7, 4.0] {
            x.s.set_time(t0 + after);
            shot(t, dev, &mut x, what)?;
            let z = seen(t, dev, &x.s)?;
            for l in &z.list {
                let (rec, r) = (&z.recs[l[1] as usize], &z.ready[l[1] as usize]);
                let f = |k: usize| f32::from_bits(rec[k]) as f64;
                let age = z.age(rec);
                let from = [f(0), f(1), f(2)];
                let mut at = stepped(from, [f(4), f(5), f(6)], drag, [wind[0] as f64 * share, 0.0, wind[1] as f64 * share], down, age);
                if swirled {
                    let w = rate * age;
                    let q = [half(rec[30], false) + 0.31 * w, half(rec[30], true) + 0.5 * w, half(rec[31], false) + 0.23 * w];
                    let (a, b, c) = (sin(q[0] + 2.0 * q[1]), sin(q[1] + 2.0 * q[2] + 1.3), sin(2.0 * q[0] + q[2] + 2.1));
                    let (d, e) = (0.35 * sin(q[1] - q[0] + 3.0 * q[2] + 4.2), 0.35 * sin(3.0 * q[0] - q[1] + q[2] + 0.7));
                    at = add(at, [b + d, c + d + e, a + e], far * (1.0 - cpu::exp(-rate * age)));
                }
                let radius = 0.5 * (0.5 + 1.5 * age / 6.0);
                if sloped {
                    let ground = 0.25 + 0.25 * (at[0] - from[0]) - 0.125 * (at[2] - from[2]);
                    let over = at[1] - (ground + 0.45 * radius);
                    at[1] = ground + 0.45 * radius + 0.5 * (over + cpu::sqrt(over * over + 0.0625 * radius * radius));
                    under += u32::from((r[1] as f64) < ground);
                }
                for c in 0..3 {
                    worst = worst.max((r[c] as f64 - at[c]).abs());
                }
                worst = worst.max((r[3] as f64 - radius).abs());
                n += 1;
            }
        }
        t.ok(n == 120 && worst < 5e-3 && under == 0, &format!("{level}: a puff {what}: {n} places of the GPU's against the motion stepped on the CPU, at most {:.2} mm off; {under} under the ground", worst * 1e3));
        t.res(x.s.remove_emitter(id), "remove_emitter")?;
    }
    Some(())
}

/// the gusts' periods (s), their share of the wind and where they begin, along the wind and across it: the test's own numbers
const ALONG: [[f64; 3]; 3] = [[21.053761, 0.20, 0.0], [11.302546, 0.15, 1.9], [6.100806, 0.10, 4.1]];
const ACROSS: [[f64; 3]; 3] = [[16.976155, 0.20, 0.7], [8.694266, 0.15, 3.0], [4.897340, 0.09, 5.2]];

/// the wind's gusts at a moment of their clock, as shares of it: along it, across it
fn gust(t: f64) -> [f64; 2] {
    [ALONG, ACROSS].map(|v| v.iter().map(|w| w[1] * cpu::sincos(2.0 * core::f64::consts::PI * t / w[0] + w[2]).1).sum())
}

/// puffs in a wind that grows with the height and comes in gusts
fn wind_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let wind = [2.5f64, -1.5];
    let (drag, down) = (0.75, -0.9);
    // (how much more wind a metre higher, how restless, the gusts' clock ahead of the scene's)
    for (what, rise, strength, clock) in [("more wind higher up", 0.0625, 0.0, 0.0), ("gusts", 0.0, 1.5, 0.0), ("both, by another clock", 0.0625, 1.0, 9001.25)] {
        let mut x = set(t, dev)?;
        x.s.set_camera(&Camera::look_at([0.0, 6.0, 90.0], [0.0, 6.0, 0.0], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.1, f64::INFINITY));
        x.s.set_wind(wind.map(|v| v as f32));
        let mut g = Gusts::new();
        (g.rise, g.strength, g.clock) = (rise as f32, strength as f32, clock);
        t.res(x.s.set_gusts(Some(&g)), "set_gusts")?;
        let mut e = Emitter::new(78);
        (e.life, e.speed, e.spread, e.radius) = ([9.0, 9.0], [1.0, 4.0], 0.8, 2.0);
        (e.size, e.drag, e.gravity, e.color) = ([0.5, 2.0], drag as f32, down as f32, [[0.5, 0.5, 0.5, 0.9]; 2]);
        let mut p = Puff::new(Sheet::Dust);
        (p.grow, p.fade) = (1.0, [0.0, 1.0]);
        e.puff = Some(p);
        let id = t.res(x.s.add_emitter(&e), "add_emitter")?;
        let (mut worst, mut n, mut moved, mut plain) = (0.0f64, 0, 0.0f64, 0.0f64);
        // (two births at different moments, far from each other: the gusts come to them at different times)
        let t0 = x.s.time() + 1.0;
        let places = [[-9.0, 1.0, 4.0], [12.0, 2.0, -30.0]];
        for (k, at) in places.iter().enumerate() {
            x.s.set_time(t0 + 1.5 * k as f64);
            t.res(x.s.emit(id, *at, [0.0, 1.0, 0.0], 20), "emit")?;
        }
        for after in [2.0, 4.5, 8.0] {
            x.s.set_time(t0 + after);
            shot(t, dev, &mut x, what)?;
            let z = seen(t, dev, &x.s)?;
            for l in &z.list {
                let (rec, r) = (&z.recs[l[1] as usize], &z.ready[l[1] as usize]);
                let f = |k: usize| f32::from_bits(rec[k]) as f64;
                let age = z.age(rec);
                let (from, v) = ([f(0), f(1), f(2)], [f(4), f(5), f(6)]);
                // (which of the two it is; the gusts travel with the wind, slanting across it)
                let k = usize::from(from[2] < -15.0);
                let v2 = wind[0] * wind[0] + wind[1] * wind[1];
                let later = (places[k][0] * wind[0] + places[k][2] * wind[1] + 0.6 * (places[k][2] * wind[0] - places[k][0] * wind[1])) / v2;
                let born = t0 + 1.5 * k as f64 + clock - later;
                let mut at = higher(from, v, drag, wind, down, rise, age);
                // (how far the gusts blew since its birth: Simpson's rule over what they are at each moment)
                let steps = 400;
                let h = age / steps as f64;
                let mut far = [0.0f64; 2];
                for i in 0..=steps {
                    let w = if i == 0 || i == steps { 1.0 } else if i % 2 == 1 { 4.0 } else { 2.0 } * h / 3.0;
                    let g = gust(born + i as f64 * h);
                    far = [far[0] + w * g[0], far[1] + w * g[1]];
                }
                let lets = strength * (1.0 - cpu::exp(-drag * age));
                let by = [lets * (wind[0] * far[0] - wind[1] * far[1]), 0.0, lets * (wind[1] * far[0] + wind[0] * far[1])];
                at = add(at, by, 1.0);
                let even = stepped(from, v, drag, [wind[0], 0.0, wind[1]], down, age);
                for c in 0..3 {
                    worst = worst.max((r[c] as f64 - at[c]).abs());
                    moved = moved.max((r[c] as f64 - even[c]).abs());
                }
                let cpu_side = render3d::smoke::place(rec, age);
                plain = plain.max((0..3).map(|c| (cpu_side[c] - r[c] as f64).abs()).fold(0.0, f64::max));
                n += 1;
            }
        }
        // (the gusts' clock at a place is kept to 33 ms of its 71 minutes: a few millimetres)
        t.ok(n == 120 && worst < 0.12 && moved > 2.0 && plain < 0.01,
             &format!("{level}: {what}: {n} places of the GPU's against the motion stepped on the CPU, at most {:.1} mm off; up to {moved:.1} m from where an even wind takes them; the library's own closed form {:.2} mm", worst * 1e3, plain * 1e3));
    }
    Some(())
}

/// v' = -k (v - wind (1 + rise (y - y0))) - g, stepped (Runge and Kutta, 2 ms)
fn higher(from: V3, mut v: V3, k: f64, wind: [f64; 2], down: f64, rise: f64, age: f64) -> V3 {
    let mut at = from;
    let acc = |at: V3, v: V3| {
        let more = 1.0 + rise * (at[1] - from[1]);
        [-k * (v[0] - wind[0] * more), -k * v[1] - down, -k * (v[2] - wind[1] * more)]
    };
    let steps = cpu::floor(age / 2e-3) as usize + 1;
    let h = age / steps as f64;
    for _ in 0..steps {
        let (x1, k1) = (v, acc(at, v));
        let x2 = add(v, k1, 0.5 * h);
        let k2 = acc(add(at, x1, 0.5 * h), x2);
        let x3 = add(v, k2, 0.5 * h);
        let k3 = acc(add(at, x2, 0.5 * h), x3);
        let x4 = add(v, k3, h);
        let k4 = acc(add(at, x3, h), x4);
        at = add(add(add(add(at, x1, h / 6.0), x2, h / 3.0), x3, h / 3.0), x4, h / 6.0);
        v = add(add(add(add(v, k1, h / 6.0), k2, h / 3.0), k3, h / 3.0), k4, h / 6.0);
    }
    at
}

/// what stirs the air: a hole of 3 m in a cloud of 4
fn stirs_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut x = set(t, dev)?;
    x.s.set_camera(&Camera::look_at([0.0, 3.0, 40.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.1, f64::INFINITY));
    let mut e = Emitter::new(79);
    (e.life, e.speed, e.radius, e.size, e.color) = ([9.0, 9.0], [0.0, 0.0], 4.0, [0.4, 0.4], [[0.5, 0.5, 0.5, 0.9]; 2]);
    let mut p = Puff::new(Sheet::Dust);
    p.fade = [0.0, 1.0];
    e.puff = Some(p);
    let id = t.res(x.s.add_emitter(&e), "add_emitter")?;
    p.stirred = false;
    e.puff = Some(p);
    let steady = t.res(x.s.add_emitter(&e), "add_emitter")?;
    x.s.set_time(1.0);
    t.res(x.s.emit(id, [0.0, 2.0, 0.0], [0.0, 1.0, 0.0], 200), "emit")?;
    t.res(x.s.emit(steady, [0.0, 2.0, 0.0], [0.0, 1.0, 0.0], 50), "emit")?;
    x.s.set_time(1.5);
    let calm = shot(t, dev, &mut x, "calm air")?;
    let still = seen(t, dev, &x.s)?;
    let mut hole = Stir::new([0.5, -1.0, 0.25], 3.0);
    (hole.height, hole.spin, hole.lift, hole.along) = (12.0, 0.5, 0.25, [0.5, -0.25]);
    t.res(x.s.set_stirs(&[hole]), "set_stirs")?;
    let first = shot(t, dev, &mut x, "stirred")?;
    let z = seen(t, dev, &x.s)?;
    let near = |r: &[f32; 40]| { let d = [r[0] as f64 - 0.5, r[2] as f64 - 0.25]; cpu::sqrt(d[0] * d[0] + d[1] * d[1]) };
    let (mut worst, mut core, mut core_before, mut kept, mut n) = (0.0f64, 0, 0, 0.0f64, 0);
    for l in &z.list {
        let k = l[1] as usize;
        let (a, b, rec) = (&still.ready[k], &z.ready[k], &z.recs[k]);
        if rec[14] & 64 != 0 {
            kept = kept.max((0..3).map(|c| (a[c] - b[c]).abs() as f64).fold(0.0, f64::max));
            continue;
        }
        // (its area is kept: what was within r is out to the root of r2 + R2; the hole closes towards its top)
        let d = [a[0] as f64 - 0.5, a[1] as f64 + 1.0, a[2] as f64 - 0.25];
        let h = (d[1] / 12.0).clamp(0.0, 1.0);
        let r2 = 9.0 * pow(1.0 - h * h, 2.0);
        let f2 = d[0] * d[0] + d[2] * d[2];
        let w = r2 / (f2 + r2);
        let (si, co) = cpu::sincos(0.5 * w);
        let k = cpu::sqrt((f2 + r2) / f2);
        let want = [0.5 + (d[0] * co - d[2] * si) * k + 0.5 * w, a[1] as f64 + 0.25 * w, 0.25 + (d[0] * si + d[2] * co) * k - 0.25 * w];
        worst = worst.max((0..3).map(|c| (b[c] as f64 - want[c]).abs()).fold(0.0, f64::max));
        core += u32::from(near(b) < 1.6);
        core_before += u32::from(near(a) < 1.6);
        n += 1;
    }
    let again = shot(t, dev, &mut x, "stirred, again")? == first;
    t.res(x.s.set_stirs(&[]), "set_stirs")?;
    shot(t, dev, &mut x, "calm again")?;
    let back = shot(t, dev, &mut x, "calm again")? == calm;
    let (differ, _) = diff(&calm, &first);
    t.ok(n == 200 && worst < 5e-3 && core == 0 && core_before > 15 && kept == 0.0 && again && back && differ > 500,
         &format!("{level}: stirred air: {n} puffs at most {:.2} mm off the hole worked out on the CPU, {core} of {core_before} left within 1.6 m; those that do not feel it stay ({kept} m); the same twice ({again}); without it the calm picture again ({back})", worst * 1e3));
    Some(())
}

// ---------------------------------------------------------------- the picture

/// a sheet's pictures on the CPU
struct Pictures {
    n: usize,
    px: Vec<u8>,
}

impl Pictures {
    /// bilinear, the edge held
    fn at(&self, layer: usize, u: f64, v: f64) -> [f64; 4] {
        let top = self.n as f64 - 1.0;
        let (x, y) = ((u * self.n as f64 - 0.5).clamp(0.0, top), (v * self.n as f64 - 0.5).clamp(0.0, top));
        let (fx, fy) = (x - cpu::floor(x), y - cpu::floor(y));
        let (x0, y0) = (cpu::floor(x) as usize, cpu::floor(y) as usize);
        let (x1, y1) = ((x0 + 1).min(self.n - 1), (y0 + 1).min(self.n - 1));
        let p = |x: usize, y: usize, c: usize| self.px[((layer * self.n + y) * self.n + x) * 4 + c] as f64 / 255.0;
        core::array::from_fn(|c| (p(x0, y0, c) * (1.0 - fx) + p(x1, y0, c) * fx) * (1.0 - fy) + (p(x0, y1, c) * (1.0 - fx) + p(x1, y1, c) * fx) * fy)
    }
}

/// a direction on the octahedron, two snorm16
fn octahedral(w: u32) -> V3 {
    let snorm = |v: u32| ((v as u16 as i16) as f64 / 32767.0).max(-1.0);
    let (x, y) = (snorm(w), snorm(w >> 16));
    let z = 1.0 - x.abs() - y.abs();
    let sign = |v: f64| if v >= 0.0 { 1.0 } else { -1.0 };
    cpu::norm(if z < 0.0 { [(1.0 - y.abs()) * sign(x), (1.0 - x.abs()) * sign(y), z] } else { [x, y, z] })
}

/// one puff of 3 m half in the wall
fn picture_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let pi = core::f64::consts::PI;
    let sun = cpu::norm([0.4, 0.5, 0.77]);
    let (sun_color, ambient) = ([1.4, 1.3, 1.1], [0.10, 0.12, 0.16]);
    let lamps = [Light::point([-1.5, 1.0, 1.2], [1.0, 0.5, 0.2], 5.0, Some(6.0)), Light::point([0.5, -2.0, 0.5], [0.2, 0.4, 1.0], 3.0, None)];
    let (life, radius, opaque, albedo) = (4.0, 1.5, 0.85, [0.75f64, 0.6, 0.5]);
    let (thin, shade, through) = (0.3, 0.5, 1.5);
    for (what, sheet, glow, cool) in [("smoke", Sheet::Smoke, [0.0f64; 3], [0.0f64; 2]), ("a ball of fire", Sheet::Blast, [1.6, 0.9, 0.3], [0.1, 0.5])] {
        let mut x = set(t, dev)?;
        t.res(x.s.set_smoke(Some(&whole())), "set_smoke")?;
        t.res(x.s.set_lights(&lamps), "set_lights")?;
        let base = shot(t, dev, &mut x, "without it")?;
        let depth = read_depth(t, dev, &x.off)?;
        let mut e = Emitter::new(5);
        (e.life, e.speed, e.size) = ([life as f32; 2], [0.0; 2], [2.0 * radius as f32; 2]);
        e.color = [[albedo[0] as f32, albedo[1] as f32, albedo[2] as f32, opaque as f32]; 2];
        let mut p = Puff::new(sheet);
        (p.glow, p.cool, p.fade, p.thin, p.turn, p.wind) = ([glow.map(|v| v as f32); 2], cool.map(|v| v as f32), [0.0, 1.0], thin as f32, [0.2, 0.2], 0.0);
        (p.shade, p.through) = (shade as f32, through as f32);
        e.puff = Some(p);
        let id = t.res(x.s.add_emitter(&e), "add_emitter")?;
        x.s.set_time(1.0);
        t.res(x.s.emit(id, [0.0; 3], [0.0, 1.0, 0.0], 1), "emit")?;
        x.s.set_time(2.3);
        let img = shot(t, dev, &mut x, what)?;
        let z = seen(t, dev, &x.s)?;
        let [a, b, m] = x.r.smoke_sheets()?.map(|s| s.clone());
        let mut read = |s: &Texture| layers_of(t, dev, s).map(|px| Pictures { n: s.width() as usize, px });
        let (sheet_a, sheet_b, sheet_m) = (read(&a)?, read(&b)?, read(&m)?);
        let frames = whole().frames as f64;
        // ---- its frame: towards the eye, turned by what its record says, mirrored or not
        let rec = &z.recs[z.list.first()?[1] as usize];
        let age = z.age(rec);
        let part = age / life;
        let to_eye = cpu::norm(EYE);
        let right = cpu::norm(cross([0.0, 1.0, 0.0], to_eye));
        let up = cross(to_eye, right);
        let (si, co) = cpu::sincos(half(rec[23], false) + half(rec[23], true) * age);
        let ax = add(right.map(|v| v * co), up, si).map(|v| if rec[14] & 16 != 0 { -v } else { v });
        let ay = add(up.map(|v| v * co), right, -si);
        // ---- its light: the sun by its place in the cloud and through it, then from six sides (+-x, +-y, +-z of its frame)
        let side = octahedral(rec[27]);
        let behind = f64::max(-cpu::dot(to_eye, sun), 0.0);
        let sunlight = (1.0 + through * behind * behind * behind * behind) * (1.0 - 0.85 * shade * (0.5 - 0.5 * cpu::dot(side, sun))) / pi;
        let sky = (1.0 - 0.5 * shade * (0.5 - 0.5 * side[1])) * 1.25 / 6.0;
        let mut from: [[f64; 3]; 6] = [ambient.map(|v| v * sky); 6];
        for l in &lamps {
            let d2 = cpu::dot(l.pos, l.pos);
            let mut at = cpu::exp(-1.2 * shade * cpu::sqrt(d2) / (1.0 + radius)) / (d2 + radius * radius + 0.05);
            if let Some(r) = l.range {
                let q = d2 / (r as f64 * r as f64);
                at *= 1.0 - q * q;
            }
            let dir = cpu::norm(l.pos);
            for (k, axis) in [ax, ay, to_eye].into_iter().enumerate() {
                let m = cpu::dot(dir, axis);
                for c in 0..3 {
                    from[2 * k + usize::from(m <= 0.0)][c] += l.color[c] as f64 * l.intensity as f64 * at / pi * m * m;
                }
            }
        }
        // ---- its two pictures, how dense, worn and cooled it is
        let layer = (rec[15] & 255) as f64 * frames + part * (frames - 1.0);
        let (i0, k) = (cpu::floor(layer) as usize, layer - cpu::floor(layer));
        let dense = cpu::ln(1.0 - opaque) / cpu::ln(0.005);
        let (worn, cooled) = (thin * part, cool[0] + (cool[1] - cool[0]) * part);
        let many = 0.55 * albedo[0] * albedo[0];
        let soft = |v: f64| v * (v * (1.0 - many) + many);
        let to_sun = [cpu::dot(sun, ax), cpu::dot(sun, ay), cpu::dot(sun, to_eye)];
        let (mut over, mut largest, mut covered, mut cut) = (0, 0u8, 0, 0);
        for i in 0..(W * H) as usize {
            let (px, py) = ((i % W as usize) as f64 + 0.5, (i / W as usize) as f64 + 0.5);
            let ray = [(px / W as f64 * 2.0 - 1.0) * TAN * W as f64 / H as f64, (1.0 - py / H as f64 * 2.0) * TAN, -1.0];
            let s = -cpu::dot(EYE, to_eye) / cpu::dot(ray, to_eye);
            let q = add(EYE, ray, s);
            let (u, v) = (cpu::dot(q, ax) / radius, cpu::dot(q, ay) / radius);
            let mut want: V3 = core::array::from_fn(|c| base[i * 4 + c] as f64 / 255.0);
            // (reversed depth without a far plane: near / distance)
            let surface = if depth[i] > 0.0 { 0.1 / depth[i] as f64 } else { 1e9 };
            let deep = radius * cpu::sqrt((1.0 - u * u - v * v).max(0.04));
            let shown = ((f64::min(s + deep, surface) - (s - deep)) / (2.0 * deep)).clamp(0.0, 1.0);
            if u * u + v * v < 1.0 && shown > 0.0 {
                let (tu, tv) = (0.5 + 0.5 * u, 0.5 - 0.5 * v);
                let way = |l: usize| { let m = sheet_m.at(l, tu, tv); [(m[0] * 2.0 - 1.0) * 0.125, (m[1] * 2.0 - 1.0) * 0.125] };
                let (m0, m1) = (way(i0), way(i0 + 1));
                let between = |s: &Pictures| -> [f64; 4] {
                    let (p, q) = (s.at(i0, tu - m0[0] * k, tv - m0[1] * k), s.at(i0 + 1, tu + m1[0] * (1.0 - k), tv + m1[1] * (1.0 - k)));
                    core::array::from_fn(|c| p[c] * (1.0 - k) + q[c] * k)
                };
                let (a, b) = (between(&sheet_a), between(&sheet_b));
                if a[3] > 0.002 {
                    // (a: what comes from the right, above, behind; b: from the left, below, before)
                    let six = [soft(a[0]), soft(b[0]), soft(a[1]), soft(b[1]), soft(b[2]), soft(a[2])];
                    let direct: f64 = (0..3).map(|c| to_sun[c] * to_sun[c] * six[2 * c + usize::from(to_sun[c] <= 0.0)]).sum();
                    let there = ((a[3] - worn) / (1.0 - worn)).clamp(0.0, 1.0);
                    let hot = ((b[3] - cooled) / (1.001 - cooled)).clamp(0.0, 1.0);
                    let alpha = 1.0 - pow(1.0 - there.min(0.995), dense * shown);
                    for c in 0..3 {
                        let light = albedo[c] * (sun_color[c] * sunlight * direct + (0..6).map(|j| from[j][c] * six[j]).sum::<f64>());
                        want[c] = want[c] * (1.0 - alpha) + light * alpha + glow[c] * pow(hot, [1.0, 1.5, 2.5][c]) * there * shown;
                    }
                    covered += 1;
                    cut += u32::from(shown < 1.0);
                }
            }
            let d = (0..3).map(|c| (cpu::floor(want[c].clamp(0.0, 1.0) * 255.0 + 0.5) as u8).abs_diff(img[i * 4 + c])).max().unwrap_or(0);
            over += u32::from(d > 3);
            largest = largest.max(d);
        }
        t.ok(over * 200 <= covered && covered > 6000 && cut > 1500,
             &format!("{level}: {what} half in a wall against the CPU: {covered} pixels of it, {cut} of them cut by the surface; {over} off by more than 3 of 255 (largest {largest})"));
    }
    Some(())
}

// ---------------------------------------------------------------- the order

/// puffs and streaks all around the middle
fn order_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut runs = Vec::new();
    for _ in 0..2 {
        let mut x = set(t, dev)?;
        x.s.set_wind([0.5, 0.2]);
        let mut e = Emitter::new(31);
        (e.life, e.speed, e.spread, e.radius, e.size, e.color) = ([2.0, 5.0], [0.2, 1.5], 3.1, 2.0, [0.3, 1.2], [[0.6, 0.6, 0.6, 0.5]; 2]);
        let mut p = Puff::new(Sheet::Smoke);
        (p.swirl, p.fade) = ([0.3, 1.0], [0.0, 1.0]);
        e.puff = Some(p);
        let puffs = t.res(x.s.add_emitter(&e), "add_emitter")?;
        (e.shape, e.stretch, e.size) = (ParticleShape::Streak, 0.05, [0.03, 0.03]);
        let streaks = t.res(x.s.add_emitter(&e), "add_emitter")?;
        x.s.set_time(1.0);
        t.res(x.s.emit(puffs, [0.0; 3], [0.0, 1.0, 0.0], 250), "emit")?;
        t.res(x.s.emit(streaks, [0.0; 3], [0.0, 1.0, 0.0], 60), "emit")?;
        x.s.set_time(2.5);
        let img = shot(t, dev, &mut x, "many")?;
        runs.push((img, seen(t, dev, &x.s)?));
    }
    let same = runs[0].0 == runs[1].0 && runs[0].1.recs == runs[1].1.recs;
    let z = &runs[0].1;
    let (mut alive, mut inside, mut missing) = (0, 0, 0);
    for (k, rec) in z.recs.iter().enumerate() {
        let age = z.age(rec);
        if age >= f32::from_bits(rec[7]) as f64 {
            continue;
        }
        alive += 1;
        // (its middle in the picture by the CPU's closed form, which motion_on has checked on the GPU's side)
        let p = render3d::smoke::place(rec, age);
        let far = EYE[2] - p[2];
        if far > 0.2 && p[0].abs() < far * TAN * W as f64 / H as f64 && p[1].abs() < far * TAN {
            inside += 1;
            missing += u32::from(!z.list.iter().any(|l| l[1] == k as u32));
        }
    }
    let sorted = z.list.windows(2).all(|p| (p[0][0], p[0][1]) < (p[1][0], p[1][1]));
    let dist = |l: &[u32; 3]| {
        let r = &z.ready[l[1] as usize];
        let d = [r[0] as f64, r[1] as f64, r[2] as f64 - EYE[2]];
        cpu::dot(d, d)
    };
    let wrong = z.list.windows(2).filter(|p| dist(&p[0]) < dist(&p[1]) * (1.0 - 1e-5)).count();
    t.ok(same && sorted && wrong == 0 && missing == 0 && inside > 80 && z.list.len() <= alive && alive == 310,
         &format!("{level}: the same calls, the same records and picture ({same}); {alive} alive, {} listed, {inside} with their middle in the picture ({missing} of them not listed); the farthest first ({sorted}, {wrong} out of order)", z.list.len()));
    Some(())
}

// ---------------------------------------------------------------- what leaves a picture as it is

fn nothing_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut x = set(t, dev)?;
    let base = shot(t, dev, &mut x, "nothing")?;
    let mut e = Emitter::new(3);
    (e.life, e.size, e.color) = ([1.0, 1.0], [1.5, 1.5], [[0.8, 0.8, 0.8, 0.9]; 2]);
    e.puff = Some(Puff::new(Sheet::Wisp));
    let id = t.res(x.s.add_emitter(&e), "add_emitter")?;
    let silent = shot(t, dev, &mut x, "an emitter that never emits")? == base;
    x.s.set_time(1.0);
    t.res(x.s.emit(id, [0.0; 3], [0.0, 1.0, 0.0], 5), "emit")?;
    x.s.set_time(1.4);
    let (n, _) = diff(&base, &shot(t, dev, &mut x, "five puffs")?);
    t.res(x.s.set_smoke(None), "set_smoke")?;
    let off = shot(t, dev, &mut x, "switched off")? == base;
    t.res(x.s.set_smoke(Some(&small(true))), "set_smoke")?;
    let (again, _) = diff(&base, &shot(t, dev, &mut x, "on again")?);
    x.s.set_time(2.5);
    let dead = shot(t, dev, &mut x, "all dead")? == base;
    // an old emitter alone, and beside puffs that nobody sees (behind the eye)
    let mut old = Vec::new();
    for beside in [false, true] {
        let mut y = set(t, dev)?;
        if beside {
            let id = t.res(y.s.add_emitter(&e), "add_emitter")?;
            y.s.set_time(1.0);
            t.res(y.s.emit(id, [0.0, 0.0, 30.0], [0.0, 1.0, 0.0], 5), "emit")?;
        }
        let mut o = Emitter::new(8);
        (o.life, o.spread, o.size, o.speed) = ([2.0, 3.0], 0.8, [0.2, 0.5], [0.5, 1.5]);
        let id = t.res(y.s.add_emitter(&o), "add_emitter")?;
        y.s.set_time(1.0);
        t.res(y.s.emit(id, [0.0, -0.5, 0.5], [0.0, 1.0, 0.0], 80), "emit")?;
        y.s.set_time(1.8);
        let img = shot(t, dev, &mut y, "an old emitter")?;
        old.push((img, words(t, dev, y.s.particle_records()?)?));
    }
    let (seen_old, _) = diff(&base, &old[0].0);
    let old = old[0] == old[1];
    // in the frame it is born in: there when it needs no time to come (a puff, a streak that will be far away in the next), else not yet
    let mut born = Vec::new();
    for (streak, come) in [(false, 0.0), (true, 0.0), (false, 0.1)] {
        let mut y = set(t, dev)?;
        let mut e = Emitter::new(4);
        (e.life, e.size, e.speed) = ([0.03, 0.03], if streak { [0.1, 0.1] } else { [1.5, 1.5] }, if streak { [800.0, 800.0] } else { [0.0, 0.0] });
        (e.shape, e.stretch) = (if streak { ParticleShape::Streak } else { ParticleShape::Disc }, 0.001);
        e.color = [[0.8, 0.8, 0.8, 0.9]; 2];
        let mut p = Puff::new(Sheet::Smoke);
        p.fade = [come, 1.0];
        e.puff = Some(p);
        let id = t.res(y.s.add_emitter(&e), "add_emitter")?;
        y.s.set_time(1.0);
        t.res(y.s.emit(id, [0.0; 3], [1.0, 0.0, 0.0], 1), "emit")?;
        born.push(diff(&base, &shot(t, dev, &mut y, "just born")?).0);
    }
    t.ok(born[0] > 1500 && born[1] > 60 && born[2] == 0, &format!("{level}: in the frame it is born in a puff without a time to come has {} pixels, a streak at 800 m/s {}; one that comes slowly {}", born[0], born[1], born[2]));
    t.ok(silent && n > 2000 && off && again == n && dead && old && seen_old > 500,
         &format!("{level}: byte for byte the picture without smoke: an emitter that never emits ({silent}), smoke switched off ({off}), all died ({dead}); five puffs change {n} pixels, switched on again {again}; \
                   an old emitter's records and its {seen_old} pixels beside puffs out of sight: the same ({old})"));
    Some(())
}

// ---------------------------------------------------------------- the limit of what large puffs cover

fn limit_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    // (where, how many: in the view; left of the eye and a little behind it; left before it, their balls just within reach of the view's side but
    // not their squares)
    let many: [(V3, u32); 1] = [([0.0; 3], 60)];
    let beside: [(V3, u32); 3] = [([0.0; 3], 3), ([-2.9, 0.0, 6.0], 100), ([-3.9, 0.0, 3.5], 100)];
    let draw = |t: &mut T, cover: f32, groups: &[(V3, u32)]| {
        let mut x = set(t, dev)?;
        let mut d = small(false);
        d.cover = cover;
        t.res(x.s.set_smoke(Some(&d)), "set_smoke")?;
        let mut e = Emitter::new(21);
        (e.life, e.speed, e.radius, e.size, e.color) = ([4.0, 4.0], [0.0, 0.0], 0.1, [3.5, 3.5], [[0.8, 0.8, 0.8, 0.10]; 2]);
        let mut p = Puff::new(Sheet::Smoke);
        p.fade = [0.0, 1.0];
        e.puff = Some(p);
        let id = t.res(x.s.add_emitter(&e), "add_emitter")?;
        x.s.set_time(1.0);
        for (at, n) in groups {
            t.res(x.s.emit(id, *at, [0.0, 1.0, 0.0], *n), "emit")?;
        }
        x.s.set_time(2.0);
        shot(t, dev, &mut x, "large puffs")
    };
    let (none, all, few) = (draw(t, 1000.0, &[])?, draw(t, 1000.0, &many)?, draw(t, 4.0, &many)?);
    // (how much of the picture behind they take: the sum of what they change)
    let taken = |v: &[u8]| v.iter().zip(&none).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>();
    let share = taken(&few) / taken(&all);
    let (n, _) = diff(&all, &few);
    let (m, _) = diff(&draw(t, 1000.0, &beside)?, &draw(t, 4.0, &beside)?);
    t.ok(n > 1000 && (share - 1.0).abs() < 0.25 && m == 0,
         &format!("{level}: sixty large puffs held to cover the picture 4 times: {n} pixels differ, they change the picture by {share:.2} of what all of them do; two hundred beside the eye take nothing from three before it ({m} pixels)"));
    Some(())
}

// ---------------------------------------------------------------- the history

/// smoke that passes the wall's edge at 5 m/s
fn history_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut x = set(t, dev)?;
    let over_time = Antialias::Temporal;
    x.s.set_antialias(over_time);
    x.s.set_wind([5.0, 0.0]);
    t.res(x.s.set_smoke(Some(&small(false))), "set_smoke")?;
    let mut e = Emitter::new(13);
    // (so much drag that it goes with the wind at once)
    (e.life, e.speed, e.radius, e.size, e.color, e.drag) = ([1.2, 1.2], [0.0, 0.0], 0.25, [1.2, 1.6], [[0.85, 0.85, 0.85, 0.7]; 2], 50.0);
    let mut p = Puff::new(Sheet::Smoke);
    (p.fade, p.turn) = ([0.0, 1.0], [0.0, 0.0]);
    e.puff = Some(p);
    let id = t.res(x.s.add_emitter(&e), "add_emitter")?;
    let mut now = 1.0;
    let mut go = |t: &mut T, x: &mut Set, frames: u32| {
        let mut img = None;
        for _ in 0..frames {
            now += 1.0 / 60.0;
            x.s.set_time(now);
            img = Some(shot(t, dev, x, "a frame")?);
        }
        img
    };
    let clean = go(t, &mut x, 40)?;
    t.res(x.s.emit(id, [-3.0, 0.4, 0.8], [0.0, 1.0, 0.0], 12), "emit")?;
    let passing = go(t, &mut x, 36)?;
    // the mean of 16 pictures of this moment, each shifted by a part of a pixel
    x.s.set_antialias(Antialias::None);
    let mut sum = vec![0.0f64; passing.len()];
    for k in 0..16 {
        x.s.set_subpixel(Some([(k % 4) as f64 / 4.0 - 0.375, (k / 4) as f64 / 4.0 - 0.375]));
        for (a, b) in sum.iter_mut().zip(shot(t, dev, &mut x, "shifted")?) {
            *a += b as f64 / 16.0;
        }
    }
    x.s.set_subpixel(None);
    let (mut off, mut n) = (0.0, 0.0);
    for i in (0..passing.len()).step_by(4) {
        if (0..3).any(|c| (sum[i + c] - clean[i + c] as f64).abs() > 12.0) {
            off += (0..3).map(|c| (sum[i + c] - passing[i + c] as f64).abs()).sum::<f64>() / 3.0;
            n += 1.0;
        }
    }
    let off = off / f64::max(n, 1.0);
    // (the history starts anew: again past the edge, all of them dead after 1.2 s, then a quarter of a second more)
    x.s.set_antialias(over_time);
    t.res(x.s.emit(id, [-3.0, 0.4, 0.8], [0.0, 1.0, 0.0], 12), "emit")?;
    let after = go(t, &mut x, 73 + 15)?;
    let left = clean.iter().zip(&after).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(255);
    t.ok(n > 2000.0 && off < 2.5 && left <= 3, &format!("{level}: smoke at 5 m/s with the anti-aliasing over time: {off:.2} of 255 off the mean of 16 shifted pictures of the same moment over its {n:.0} pixels; \
                                                        a quarter of a second after it died at most {left} of it left"));
    Some(())
}

/// the eye in the smoke: a puff's motion on the screen is that of what is seen of it.  Its middle may lie a hand's breadth before the eye or
/// behind it, where its own motion crosses the picture in a frame or is none
fn inside_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut x = set(t, dev)?;
    // (without a history nothing asks for a motion)
    x.s.set_antialias(Antialias::Temporal);
    x.s.set_camera(&Camera::look_at([0.0, 3.0, 10.0], [0.0, 3.0, 0.0], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.1, f64::INFINITY));
    x.s.set_wind([4.0, 1.0]);
    let mut e = Emitter::new(83);
    (e.life, e.speed, e.radius, e.size, e.color, e.drag) = ([9.0, 9.0], [0.0, 0.0], 0.0, [4.0, 4.0], [[0.5, 0.5, 0.5, 0.4]; 2], 50.0);
    let mut p = Puff::new(Sheet::Smoke);
    p.fade = [0.0, 1.0];
    e.puff = Some(p);
    let id = t.res(x.s.add_emitter(&e), "add_emitter")?;
    x.s.set_time(1.0);
    // (how far ahead of the eye their middles are)
    for k in 0..24 {
        let ahead = -1.6 + 0.35 * k as f64;
        t.res(x.s.emit(id, [-1.0 + 0.05 * k as f64, 2.4 + 0.05 * k as f64, 10.0 - ahead], [0.0, 1.0, 0.0], 1), "emit")?;
    }
    x.s.set_time(1.5);
    shot(t, dev, &mut x, "the frame before")?;
    x.s.set_time(1.5 + 1.0 / 60.0);
    shot(t, dev, &mut x, "in the smoke")?;
    let z = seen(t, dev, &x.s)?;
    let f = 1.0 / { let (si, co) = cpu::sincos(0.5); si / co };
    let on = |q: V3, deep: f64| [0.5 * f * H as f64 / W as f64 * q[0] / deep, -0.5 * f * (q[1] - 3.0) / deep];
    let (mut worst, mut most, mut own, mut around, mut n) = (0.0f64, 0.0f64, 0.0f64, 0, 0);
    for l in &z.list {
        let k = l[1] as usize;
        // (where its middle is by the closed form: one around the eye is drawn as a veil before it)
        let (is, rec) = (&z.ready[k], &z.recs[k]);
        let age = z.age(rec);
        let (was, now) = (render3d::smoke::place(rec, age - 1.0 / 60.0), render3d::smoke::place(rec, age));
        let half = is[3] as f64;
        let (d0, d1) = (10.0 - was[2], 10.0 - now[2]);
        let more = (half - d1).max(0.0);
        let (p0, p1) = (on(was, d0 + more), on(now, d1 + more));
        for c in 0..2 {
            let m = is[24 + c] as f64;
            worst = worst.max((m - (p0[c] - p1[c])).abs());
            most = most.max(m.abs());
            if d1 > 0.02 && d0 > 0.02 {
                own = own.max((on(was, d0)[c] - on(now, d1)[c]).abs());
            }
        }
        around += u32::from(more > 0.0);
        n += 1;
    }
    t.ok(n >= 20 && around >= 6 && worst < 2e-4 && most < 0.03 && own > 4.0 * most,
         &format!("{level}: the eye in the smoke: {n} puffs, {around} of them around it: their motion on the screen at most {worst:.5} of the picture off that of what is seen of them, at most {most:.3} (their middles': up to {own:.2})"));
    Some(())
}

// ---------------------------------------------------------------- the effects

fn effects_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let fine = small(true);
    let mut coarse = fine;
    coarse.share = 0.4;
    let (mut unseen, mut differ, mut most, mut fewer) = (Vec::new(), 0, 0, 0);
    for x in Effect::ALL {
        // (how many particles were born, the last picture: twice the same, with a smaller share)
        let mut runs = Vec::new();
        for detail in [Some(fine), Some(fine), Some(coarse), None] {
            let mut y = set(t, dev)?;
            let base = shot(t, dev, &mut y, "before")?;
            t.res(y.s.set_particles(2048), "set_particles")?;
            let mut fx = t.res(Effects::new(&mut y.s, detail.as_ref(), &[x]), "Effects::new")?;
            let mut src = Source::new(x);
            let (mut largest, mut last) = (0, None);
            for f in 0..20 {
                y.s.set_time(1.0 + f as f64 / 20.0);
                let d = Dose::towards([0.0, -0.6, 1.5], [0.3, 1.0, 0.1]).sized(0.6).along([-0.5, -0.6, 1.5]).over_ground(-0.8);
                if f == 0 {
                    t.res(fx.once(&mut y.s, x, &d), "once")?;
                }
                t.res(fx.run(&mut y.s, &mut src, &d, 0.05), "run")?;
                let lights = t.res(fx.frame(&mut y.s, 0.05, EYE, 2), "frame")?;
                most = most.max(lights.len());
                t.res(y.s.set_lights(&lights), "set_lights")?;
                // (what flashes is seen at once, what rises after a while; not every frame: a rasteriser on the CPU draws these too)
                if [0, 1, 4, 9, 19].contains(&f) {
                    let img = shot(t, dev, &mut y, "an effect")?;
                    largest = largest.max(diff(&base, &img).0);
                    last = Some(img);
                }
            }
            if largest < 60 {
                unseen.push(format!("{x:?} ({largest} pixels{})", if detail.is_none() { ", plain" } else { "" }));
            }
            if detail.is_some() {
                let born = words(t, dev, y.s.smoke_buffers()?.1)?.chunks_exact(32).filter(|c| c[7] != 0).count();
                runs.push((born, last));
            }
        }
        differ += u32::from(runs[0] != runs[1]);
        fewer += u32::from(runs[2].0 < runs[0].0);
    }
    let all = Effect::ALL.len();
    let but = if unseen.is_empty() { String::new() } else { format!(" but {}", unseen.join(", ")) };
    t.ok(unseen.is_empty() && differ == 0 && most == 2 && fewer as usize == all,
         &format!("{level}: {all} ready-made effects, with puffs and as plain discs: all are seen{but}; {differ} differ in a second run; at most {most} lights where 2 are asked for; {fewer} have fewer particles at a smaller share"));
    Some(())
}

/// what is refused; without a perspective
fn refusals_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut x = set(t, dev)?;
    let bad = |r: gpu::Result<()>| matches!(r, Err(GpuError::Invalid(_)));
    let mut e = Emitter::new(1);
    let mut p = Puff::new(Sheet::Dust);
    p.shade = 2.0;
    e.puff = Some(p);
    let shade = bad(x.s.add_emitter(&e).map(|_| ()));
    e.puff = Some(Puff::new(Sheet::Dust));
    e.viewmodel = true;
    let weapon = bad(x.s.add_emitter(&e).map(|_| ()));
    e.viewmodel = false;
    (e.size, e.life, e.speed, e.color) = ([1.5, 1.5], [3.0, 3.0], [0.0, 0.0], [[0.6, 0.5, 0.4, 0.9]; 2]);
    let id = t.res(x.s.add_emitter(&e), "add_emitter")?;
    let mut em = Emission::new([0.0; 3], [0.0, 1.0, 0.0], 3);
    em.over = -1.0;
    let future = bad(x.s.emit_as(id, &em));
    let mut d = SmokeDetail::new();
    d.tile = 100;
    let tile = bad(x.s.set_smoke(Some(&d)));
    let gust = |f: &dyn Fn(&mut Gusts)| { let mut g = Gusts::new(); f(&mut g); g };
    let wild = [gust(&|g| g.strength = 5.0), gust(&|g| g.rise = -0.1), gust(&|g| g.clock = f64::NAN)].iter().filter(|g| bad(x.s.set_gusts(Some(g)))).count();
    let mut flat = Stir::new([0.0; 3], 1.0);
    flat.height = 0.0;
    let one = Stir::new([0.0; 3], 1.0);
    let stirs = bad(x.s.set_stirs(&[flat])) && bad(x.s.set_stirs(&vec![one; render3d::smoke::STIRS_MAX + 1])) && x.s.stirs().is_empty() && x.s.gusts().is_none();
    t.ok(wild == 3 && stirs, &format!("{level}: refused: {wild} of 3 winds with values out of range, a hole without a height, more than {} of them ({stirs})", render3d::smoke::STIRS_MAX));
    let mut fx = t.res(Effects::new(&mut x.s, Some(&small(true)), &[Effect::Fire]), "Effects::new")?;
    let unknown = bad(fx.once(&mut x.s, Effect::Steel, &Dose::new([0.0; 3])));
    x.s.set_camera(&Camera::ortho_at([0.0, 0.0, 8.0], [0.0; 3], [0.0, 1.0, 0.0], 6.0, W as f64 / H as f64, 0.1, 50.0));
    let base = shot(t, dev, &mut x, "without a perspective")?;
    x.s.set_time(1.0);
    t.res(x.s.emit(id, [0.0, 0.0, 2.0], [0.0, 1.0, 0.0], 3), "emit")?;
    x.s.set_time(1.5);
    let img = shot(t, dev, &mut x, "without a perspective")?;
    let (mut x0, mut x1, mut y0, mut y1) = (W, 0, H, 0);
    for k in 0..W * H {
        let i = 4 * k as usize;
        if base[i..i + 3] != img[i..i + 3] {
            (x0, x1, y0, y1) = (x0.min(k % W), x1.max(k % W), y0.min(k / W), y1.max(k / W));
        }
    }
    // (1.5 of 6 high: 60 pixels across, of which a puff fills about two thirds)
    let (w, h) = ((x1 + 1).saturating_sub(x0), (y1 + 1).saturating_sub(y0));
    t.ok(shade && weapon && future && tile && unknown && (25..=62).contains(&w) && (25..=62).contains(&h),
         &format!("{level}: refused: a share above 1 ({shade}), the viewmodel's space ({weapon}), a birth in the future ({future}), pictures of 100 texels ({tile}), an effect that was not made ({unknown}); without a perspective \
                   a puff of 60 pixels covers {w} x {h}"));
    Some(())
}
