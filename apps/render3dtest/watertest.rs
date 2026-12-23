// watertest -- (GAME2, the river) render3d's water (lib/render3d water.rs, water.wgsl; docs/RENDER3D.md "Wasser") against the laws it says it
// follows, worked out here on the CPU: a water without waves, plates that shine or do not, so that the difference of two pictures is what
// the water leaves of a known light.
//
//   depth      what comes up from a bed at five depths, seen straight down and aslant: Beer's law along the way through the water, less
//              what the surface mirrors; what stands out of the water, or before it, byte for byte as without it
//   mirror     an upright plate behind the water: every pixel whose mirrored ray meets the plate well inside shows it as bright as
//              Fresnel's law says, every one whose ray passes it shows nothing of it
//   ripples    one push: rings the same to all four sides, their front as fast as they say, gone after a while; the field goes with the
//              eye, the rings stay where they are
//   under      the eye under water: what is left of a plate by its distance
//   off        taken away again the picture from before byte for byte; Voll = Basis; what the API refuses

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;

use gpu::*;
use render3d::{Camera, DryBox, GpuClass, Instance, MaterialId, MeshId, Ripple, Sun, Transform, Water, WaterCell, WaterDetail};

use crate::airtest::{Lab, Pic, bare, dot, look, matte, mul, norm, ray};
use crate::common::*;
use crate::cpu;
use crate::tests::{T, on_levels, out};

type V = [f64; 3];

const W: u32 = 96;
const H: u32 = 72;
const ASPECT: f64 = W as f64 / H as f64;

/// 128 m of water at height 0 around the origin, flat as a mirror
fn still() -> Water {
    let mut w = Water::new([-64.0, -64.0], 2.0, [64, 64]);
    w.cells.iter_mut().for_each(|c| *c = WaterCell::at(0.0));
    (w.look.waves, w.look.wind, w.look.foam) = (0.0, 0.0, 0.0);
    w.look.absorb = [0.55, 0.30, 0.42];
    w.detail = WaterDetail::new(24, 0);
    w
}

/// what the surface mirrors of what comes in at this cosine (Schlick, for a surface as rough as the still one: slopes' variance 0.0009)
fn fresnel(c: f64) -> f64 {
    let s = cpu::sqrt(0.0009);
    let p = 5.0 * cpu::exp(-2.69 * s);
    0.02 + 0.98 * (if c < 1.0 { cpu::exp(p * ln(1.0 - c)) } else { 0.0 }) / (1.0 + 22.7 * s * cpu::sqrt(s))
}

/// the natural logarithm by Newton's method on exp
fn ln(x: f64) -> f64 {
    let mut y = 0.0;
    for _ in 0..60 {
        let e = cpu::exp(y);
        y += (2.0 * (x - e) / (x + e)).clamp(-1.0, 1.0);
    }
    y
}

struct Pool {
    l: Lab,
    plate: MeshId,
    dark: MaterialId,
    bright: MaterialId,
}

fn pool(t: &mut T, dev: &Device, w: Option<&Water>) -> Option<Pool> {
    let mut l = Lab::new(t, dev, W, H)?;
    let plate = t.res(l.r.add_mesh(&plate().data()), "mesh")?;
    let dark = t.res(l.r.add_material(&matte(0.0)), "material")?;
    let bright = t.res(l.r.add_material(&matte(1.0)), "material")?;
    // (an air that takes nothing: the water stands alone)
    let mut a = bare(0.0);
    (a.rayleigh, a.ozone) = (0.0, 0.0);
    t.res(l.s.set_air(Some(&a)), "set_air")?;
    l.s.set_sun(&Sun { direction: norm([0.3, 0.8, 0.2]), color: [1.0; 3], ambient: [0.1; 3] });
    t.res(l.s.set_water(w), "set_water")?;
    Some(Pool { l, plate, dark, bright })
}

impl Pool {
    /// the picture with a plate that shines less the one with the same plate dark
    fn light(&mut self, t: &mut T, tr: Transform, cam: &Camera) -> Option<Vec<V>> {
        self.l.s.set_camera(cam);
        let mut p = Vec::new();
        for material in [self.bright, self.dark] {
            let id = t.res(self.l.s.add(Instance { mesh: self.plate, material, transform: tr }), "add")?;
            p.push(self.l.pic(t, "a plate in the water")?);
            t.res(self.l.s.remove(id), "remove")?;
        }
        Some((0..W * H).map(|i| { let (a, b) = (p[0].at(i % W, i / W), p[1].at(i % W, i / W)); [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }).collect())
    }
}

/// a plate lying flat, its face up
fn flat(at: V, half: [f32; 2]) -> Transform {
    Transform { pos: at, rot: quat([1.0, 0.0, 0.0], -0.5 * PI), scale: [half[0], half[1], 1.0] }
}

/// a plate upright across z, its face to +z
fn upright(at: V, half: [f32; 2]) -> Transform {
    Transform { pos: at, rot: [0.0, 0.0, 0.0, 1.0], scale: [half[0], half[1], 1.0] }
}

pub fn water(t: &mut T) {
    let mut pics: Vec<Pic> = Vec::new();
    on_levels(t, &mut |t, dev, level| {
        out(&format!(" {level}"));
        depth(t, dev);
        mirror(t, dev);
        body(t, dev);
        ripples(t, dev);
        under(t, dev);
        if let Some(p) = off(t, dev) {
            pics.push(p);
        }
    });
    if let [a, b] = &pics[..] {
        let most = a.px.iter().zip(&b.px).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        t.ok(most <= 1.0 / 255.0, &format!("Voll and Basis draw the same water: the largest difference {most:.6}"));
    }
    refused(t);
}

fn depth(t: &mut T, dev: &Device) -> Option<()> {
    let w = still();
    let mut p = pool(t, dev, Some(&w))?;
    let views = [([0.0, 6.0, 0.0], [0.0, -1.0, 0.0]), ([0.0, 6.0, 9.0], norm([0.0, -0.62, -0.8])), ([0.0, 3.0, 14.0], norm([0.1, -0.25, -1.0]))];
    let (mut worst, mut n) = ((0.0f64, 0.0, 0.0), 0);
    for (eye, d) in views {
        let cam = look(eye, d, 40.0, ASPECT);
        for deep in [0.3, 0.8, 1.5, 3.0, 6.0] {
            let got = p.light(t, flat([0.0, -deep, 0.0], [60.0, 60.0]), &cam)?;
            for y in (4..H).step_by(9) {
                for x in (4..W).step_by(11) {
                    let r = ray(&cam, W, H, x, y);
                    // (seen flat the way ends beyond the bed's edge)
                    let foot = [eye[0] + r[0] * (eye[1] + deep) / -r[1], eye[2] + r[2] * (eye[1] + deep) / -r[1]];
                    if r[1] > -0.08 || foot[0].abs().max(foot[1].abs()) > 59.0 {
                        continue;
                    }
                    // (on the way down the ray bends; the light came down to the bed through 1.15 times its depth)
                    let c = -r[1];
                    let way = deep / cpu::sqrt(1.0 - (1.0 - c * c) / (1.33 * 1.33));
                    for (k, a) in w.look.absorb.into_iter().enumerate() {
                        let want = (1.0 - fresnel(c)) * cpu::exp(-f64::from(a) * (way + 1.15 * deep));
                        let e = (got[(y * W + x) as usize][k] - want).abs() / want.max(0.01);
                        n += 1;
                        if e > worst.0 {
                            worst = (e, deep, c);
                        }
                    }
                }
            }
        }
    }
    t.ok(worst.0 < 0.03 && n > 1500, &format!("what a bed's light loses in the water, {n} samples: at most {:.2} % off (a bed {} m down, the cosine {:.2})", 100.0 * worst.0, worst.1, worst.2));
    // ---- a plate over the water and one that rises out of it: what is above it stays as it was
    let cam = look([0.0, 3.0, 14.0], norm([0.0, -0.22, -1.0]), 40.0, ASPECT);
    p.l.s.set_camera(&cam);
    for tr in [flat([-3.0, 0.4, 2.0], [1.5, 1.5]), upright([3.0, 0.0, 0.0], [1.5, 2.0]), flat([0.0, -4.0, 0.0], [60.0, 60.0])] {
        t.res(p.l.s.add(Instance { mesh: p.plate, material: p.bright, transform: tr }), "add")?;
    }
    let with = p.l.pic(t, "with water")?;
    t.res(p.l.s.set_water(None), "set_water")?;
    let without = p.l.pic(t, "without water")?;
    let (mut same, mut other, mut wet, mut dry) = (0, 0, 0, 0);
    for i in 0..W * H {
        let (x, y) = (i % W, i / W);
        let r = ray(&cam, W, H, x, y);
        let at = |t: f64| [cam.eye[0] + r[0] * t, cam.eye[1] + r[1] * t, cam.eye[2] + r[2] * t];
        let surface = if r[1] < 0.0 { -cam.eye[1] / r[1] } else { f64::INFINITY };
        // (how far inside one of the plates before the surface the ray meets it; near its edge it does not count)
        let (a, b) = (at((0.4 - cam.eye[1]) / r[1]), at(-cam.eye[2] / r[2]));
        let ia = (1.5 - (a[0] + 3.0).abs()).min(1.5 - (a[2] - 2.0).abs());
        let ib = (1.5 - (b[0] - 3.0).abs()).min(b[1]).min(2.0 - b[1]);
        let covers = if r[1] < 0.0 { ia.max(ib) } else { ib };
        let s = if surface.is_finite() { at(surface) } else { [f64::INFINITY; 3] };
        let water = s[0].abs() < 62.0 && s[2].abs() < 62.0;
        let equal = with.at(x, y) == without.at(x, y);
        if covers > 0.15 || !surface.is_finite() {
            dry += 1;
            same += i32::from(equal);
        } else if covers < -0.15 && water {
            wet += 1;
            other += i32::from(!equal);
        }
    }
    t.ok(same == dry && dry > 400 && other == wet && wet > 2000, &format!("what stands before or out of the water is as without it: {same} of {dry} pixels; the water is where it should be: {other} of {wet}"));
    Some(())
}

fn mirror(t: &mut T, dev: &Device) -> Option<()> {
    let mut p = pool(t, dev, Some(&still()))?;
    // the plate: 10 m broad, from 0.2 to 5 m over the water, 20 m behind the origin
    let (z, wide, low, high) = (-20.0, 5.0, 0.2, 5.0);
    let (mut worst, mut hits, mut stray, mut misses) = (0.0f64, 0, 0.0f64, 0);
    let mut off = Vec::new();
    for (eye, d) in [([0.0, 1.6, 10.0], [0.0, -0.09, -1.0]), ([4.0, 3.5, 6.0], [-0.15, -0.16, -1.0])] {
        let cam = look(eye, norm(d), 45.0, ASPECT);
        let got = p.light(t, upright([0.0, 0.5 * (low + high), z], [wide as f32, 0.5 * (high - low) as f32]), &cam)?;
        for y in 0..H {
            for x in 0..W {
                let r = ray(&cam, W, H, x, y);
                if r[1] > -0.01 {
                    continue;
                }
                let k = -eye[1] / r[1];
                let s = [eye[0] + k * r[0], 0.0, eye[2] + k * r[2]];
                if s[2] < z + 1.5 || s[0].abs() > 60.0 {
                    continue;
                }
                // (thrown up a little by the surface's roughness)
                let up = -r[1] + 0.55 * 0.03 * (1.0 + r[1]);
                let m = (z - s[2]) / r[2];
                let (hx, hy) = (s[0] + m * r[0], m * up);
                let inside = (wide - hx.abs()).min(hy - low).min(high - hy);
                let e = got[(y * W + x) as usize][1];
                // (the picture's edge: there the mirrored ray's answer fades)
                let edge = (0.5 - (f64::from(x) + 0.5 - 0.5 * f64::from(W)).abs() / f64::from(W)).min(0.5 - (f64::from(y) + 0.5 - 0.5 * f64::from(H)).abs() / f64::from(H));
                if inside > 0.5 && edge > 0.08 {
                    let want = fresnel(-r[1]);
                    hits += 1;
                    let q = (e - want).abs() / want;
                    off.push(q);
                    worst = worst.max(q);
                } else if inside < -0.5 {
                    misses += 1;
                    stray = stray.max(e.abs());
                }
            }
        }
    }
    off.sort_by(f64::total_cmp);
    let most = off.get(off.len() * 98 / 100).copied().unwrap_or(1.0);
    t.ok(hits > 300 && most < 0.05, &format!("a plate in the water's mirror, {hits} pixels: 98 of 100 within {:.1} % of Fresnel's law, the worst {:.1} %", 100.0 * most, 100.0 * worst));
    t.ok(misses > 300 && stray < 0.004, &format!("where the mirrored ray passes it nothing of it shows: {misses} pixels, at most {stray:.4}"));
    Some(())
}

/// a dark body a hand's breadth under black, rough water before a bright wall: with the map's depth its waves mirror the wall as if the body
/// were not there, without it the body counts as the bank and the waves over it lie calm
fn body(t: &mut T, dev: &Device) -> Option<()> {
    let mut most = [0.0f32; 2];
    for (k, deep) in [3.0, 0.0].into_iter().enumerate() {
        let mut w = still();
        (w.look.waves, w.look.wind, w.look.body) = (1.0, 1.0, [0.0; 3]);
        w.cells.iter_mut().for_each(|c| c.deep = deep);
        let mut p = pool(t, dev, Some(&w))?;
        p.l.s.set_camera(&look([0.0, 1.6, 8.0], norm([0.0, -0.22, -1.0]), 45.0, ASPECT));
        t.res(p.l.s.add(Instance { mesh: p.plate, material: p.bright, transform: upright([0.0, 4.0, -14.0], [40.0, 4.0]) }), "add")?;
        t.res(p.l.s.add(Instance { mesh: p.plate, material: p.dark, transform: flat([0.0, -3.0, 0.0], [60.0, 60.0]) }), "add")?;
        let without = p.l.pic(t, "the wall in the waves")?;
        t.res(p.l.s.add(Instance { mesh: p.plate, material: p.dark, transform: flat([0.0, -0.12, -2.0], [1.5, 3.0]) }), "add")?;
        let with = p.l.pic(t, "and a body")?;
        most[k] = with.px.iter().zip(&without.px).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    }
    t.ok(most[0] < 0.01 && most[1] > 0.1, &format!("a body just under deep water leaves its waves as they are: {:.4} off at most, {:.4} where nobody says how deep it is", most[0], most[1]));
    Some(())
}

/// the ripples' heights read back: the cells a side, their corner, a cell's edge
struct Field {
    n: u32,
    at: [f64; 2],
    cell: f64,
    h: Vec<f32>,
}

impl Field {
    fn read(t: &mut T, p: &Pool) -> Option<Field> {
        const SRC: &str = "
            @group(0) @binding(0) var tex: texture_2d<f32>;
            @group(0) @binding(1) var<storage, read_write> out: array<f32>;
            @compute @workgroup_size(16, 16)
            fn main(@builtin(global_invocation_id) id: vec3u) {
                let d = textureDimensions(tex);
                out[id.y * d.x + id.x] = textureLoad(tex, id.xy, 0).x;
            }";
        let dev = &p.l.dev;
        let (tex, at, cell) = p.l.s.ripple_field()?;
        let (n, _) = tex.view().size();
        let o = wgsl::compile(SRC, &wgsl::CompileOptions { robust: false, ..wgsl::CompileOptions::new(shader::BASIS) }).ok()?;
        let m = t.res(ShaderModule::from_spirv(dev, &o.entries.into_iter().next()?.words), "reader")?;
        let bgl = t.res(dev.create_bind_group_layout(&[Binding { binding: 0, kind: BindingKind::Texture, stages: Stages::COMPUTE }, Binding { binding: 1, kind: BindingKind::StorageBuffer, stages: Stages::COMPUTE }]), "reader")?;
        let pl = t.res(dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&bgl], push_constants: 0 }), "reader")?;
        let pipe = t.res(dev.create_compute_pipeline(&ComputePipelineDesc { layout: &pl, shader: ShaderStage::new(&m, "main") }), "reader")?;
        let size = u64::from(n) * u64::from(n) * 4;
        let buf = t.res(dev.create_buffer(&BufferDesc { size, usage: BufferUsage::STORAGE, memory: MemoryKind::Device }), "reader")?;
        let rb = t.res(dev.create_buffer(&BufferDesc { size, usage: BufferUsage::NONE, memory: MemoryKind::Readback }), "reader")?;
        let group = t.res(dev.create_bind_group(&BindGroupDesc { layout: &bgl, entries: &[
            BindEntry { binding: 0, resource: Resource::Texture(tex.view()) },
            BindEntry { binding: 1, resource: Resource::Buffer { buffer: &buf, offset: 0, size: 0 } },
        ] }), "reader")?;
        let mut e = t.res(dev.encoder(), "reader")?;
        e.set_compute_pipeline(&pipe);
        e.set_bind_group(0, &group);
        e.dispatch(n.div_ceil(16), n.div_ceil(16), 1);
        e.barrier(Access::COMPUTE_WRITE, Access::COPY_READ);
        e.copy_buffer(&buf, 0, &rb, 0, size);
        e.barrier(Access::COPY_WRITE, Access::HOST_READ);
        let cmd = t.res(e.finish(), "reader")?;
        let id = t.res(dev.queue().submit([cmd]), "reader")?;
        t.res(dev.wait(id, 10_000_000_000), "reader")?;
        let mut h = vec![0.0f32; (n * n) as usize];
        t.res(rb.read(0, &mut h), "reader")?;
        Some(Field { n, at, cell, h })
    }

    /// the height at a place of the world (the cell it lies in), 0 outside
    fn height(&self, x: f64, z: f64) -> f64 {
        let i = |v: f64, a: f64| cpu::floor((v - a) / self.cell);
        let (i, j) = (i(x, self.at[0]), i(z, self.at[1]));
        if i < 0.0 || j < 0.0 || i >= f64::from(self.n) || j >= f64::from(self.n) { 0.0 } else { f64::from(self.h[(j as u32 * self.n + i as u32) as usize]) }
    }

    fn most(&self) -> f64 {
        self.h.iter().map(|v| f64::from(v.abs())).fold(0.0, f64::max)
    }
}

fn ripples(t: &mut T, dev: &Device) -> Option<()> {
    let mut w = still();
    w.detail = WaterDetail::new(0, 256);
    // (in the middle of a cell of 0.2 m, so that both sides are the same)
    let at = [0.1, 0.1];
    let go = |t: &mut T, moves: f64, until: f64, twice: u32| -> Option<Vec<Field>> {
        let mut p = pool(t, dev, Some(&w))?;
        let (mut fields, n) = (Vec::new(), (until * 60.0) as u32);
        // (`twice` frames a step: some of them move the eye and step nothing)
        for i in 0..=n * twice {
            let (k, time) = (i.div_ceil(twice), f64::from(i) / f64::from(60 * twice));
            p.l.s.set_time(time);
            p.l.s.set_camera(&look([moves * time, 9.0, 0.0], [0.0, -1.0, 0.0], 40.0, ASPECT));
            // (pushed for a tenth of a second, after a first frame that sets the field down)
            let push = [Ripple::new(at, 0.7, 1.0)];
            t.res(p.l.s.set_ripples(if (1..=6).contains(&k) { &push } else { &[] }), "set_ripples")?;
            p.l.pic(t, "rings")?;
            if i % twice == 0 && [60, 240, n].contains(&k) {
                fields.push(Field::read(t, &p)?);
            }
        }
        Some(fields)
    };
    let f = go(t, 0.0, 30.0, 1)?;
    let [early, later, last] = &f[..] else { t.ok(false, "ripples: three fields"); return None };
    // ---- the same to all four sides
    let (mut apart, mut front) = (0.0f64, [0.0f64; 2]);
    for (i, g) in [early, later].into_iter().enumerate() {
        let most = g.most();
        for k in 0..110 {
            let r = 0.2 * f64::from(k);
            let v = [[r, 0.0], [-r, 0.0], [0.0, r], [0.0, -r]].map(|d| g.height(at[0] + d[0], at[1] + d[1]));
            apart = apart.max(v.iter().map(|x| (x - v[0]).abs()).fold(0.0, f64::max) / most);
            if v[0].abs() > 0.05 * most {
                front[i] = r;
            }
        }
    }
    t.ok(early.most() > 0.004 && apart < 0.02, &format!("one push makes rings: {:.3} m high after a second, to the four sides at most {:.2} % apart", early.most(), 100.0 * apart));
    // (2.3 m/s, docs/RENDER3D.md)
    let speed = (front[1] - front[0]) / 3.0;
    t.ok((speed - 2.3).abs() < 0.25, &format!("their front goes {speed:.2} m/s (2.3)"));
    t.ok(last.most() < 0.02 * early.most(), &format!("after half a minute they are gone: {:.2} % left", 100.0 * last.most() / early.most()));
    // ---- the eye goes 4 m/s: the field with it, the rings stay
    for (twice, name) in [(1, "60"), (2, "120")] {
        let g = go(t, 4.0, 4.0, twice)?;
        let m = g.get(1)?;
        let (mut n, mut most) = (0, 0.0f64);
        // (the field's edge, five metres of it where the rings die away, has come close on one side)
        for k in -25..=40 {
            for j in -40..=40 {
                let (x, z) = (at[0] + 0.2 * f64::from(k), at[1] + 0.2 * f64::from(j));
                most = most.max((m.height(x, z) - later.height(x, z)).abs());
                n += 1;
            }
        }
        t.ok(m.at != later.at && most < 0.01 * later.most(), &format!("{name} frames a second: the field went from {:?} to {:?} with the eye, the rings stayed: {n} cells at most {:.2} % apart", later.at, m.at, 100.0 * most / later.most()));
    }
    Some(())
}

fn under(t: &mut T, dev: &Device) -> Option<()> {
    let w = still();
    let mut p = pool(t, dev, Some(&w))?;
    let cam = look([0.0, -2.0, 0.0], [0.0, 0.0, -1.0], 30.0, ASPECT);
    let mut worst = 0.0f64;
    for far in [0.5, 1.5, 4.0, 8.0] {
        let got = p.light(t, upright([0.0, -2.0, -far], [40.0, 1.6]), &cam)?;
        for (x, y) in [(W / 2, H / 2), (12, 36), (80, 30)] {
            let r = ray(&cam, W, H, x, y);
            if (far * r[1] / -r[2]).abs() > 1.4 {
                continue;
            }
            let way = far / dot(r, mul([0.0, 0.0, -1.0], 1.0));
            // (one share for the three colours: the pass blends)
            let want = w.look.absorb.iter().map(|a| cpu::exp(-f64::from(*a) * way)).sum::<f64>() / 3.0;
            worst = got[(y * W + x) as usize].iter().fold(worst, |m, v| m.max((v - want).abs()));
        }
    }
    t.ok(worst < 0.012, &format!("under water a plate from 0.5 to 8 m away: at most {worst:.4} off"));
    // ---- the surface from below: the world above is seen straight up, hardly flat along it
    let mut see = Vec::new();
    for up in [90.0, 12.0] {
        let (s, c) = cpu::sincos(up * PI / 180.0);
        let cam = look([0.0, -1.0, 0.0], [0.0, s, -c], 10.0, ASPECT);
        let d = 1.0 / s;
        let got = p.light(t, Transform { pos: [0.0, 1.0, -c * 2.0 * d], rot: quat([1.0, 0.0, 0.0], 0.5 * PI), scale: [30.0, 30.0, 1.0] }, &cam)?;
        see.push(got[(H / 2 * W + W / 2) as usize][1]);
    }
    t.ok(see[0] > 0.5 && see[1] < 0.35 * see[0], &format!("from below: a bright ceiling straight above {:.3}, 12 degrees over the horizon {:.3}", see[0], see[1]));
    Some(())
}

fn off(t: &mut T, dev: &Device) -> Option<Pic> {
    let mut p = pool(t, dev, None)?;
    let cam = look([0.0, 2.5, 12.0], norm([0.05, -0.2, -1.0]), 50.0, ASPECT);
    p.l.s.set_camera(&cam);
    for tr in [flat([0.0, -1.2, 0.0], [60.0, 60.0]), upright([2.0, 1.0, -8.0], [3.0, 3.0]), flat([-2.0, 0.3, 3.0], [1.0, 1.0])] {
        t.res(p.l.s.add(Instance { mesh: p.plate, material: p.bright, transform: tr }), "add")?;
    }
    let before = p.l.pic(t, "before")?;
    // a running water with everything on
    let mut w = still();
    (w.look.waves, w.look.wind, w.look.foam) = (1.0, 1.0, 1.0);
    w.detail = WaterDetail::for_class(GpuClass::High);
    for (i, c) in w.cells.iter_mut().enumerate() {
        (c.flow, c.foam) = ([0.2, 0.9], if i % 7 == 0 { 0.5 } else { 0.0 });
    }
    w.look_around(&|x, _| if x > 40.0 { 15.0 } else { 0.0 }, 100.0);
    t.res(p.l.s.set_water(Some(&w)), "set_water")?;
    let mut with = None;
    for k in 0..8 {
        p.l.s.set_time(f64::from(k) / 60.0);
        t.res(p.l.s.set_ripples(&[Ripple::new([1.0, 2.0], 0.8, 0.8).foaming(2.0)]), "set_ripples")?;
        with = Some(p.l.pic(t, "with water")?);
    }
    let with = with?;
    t.ok(p.l.s.has_water() && with.px != before.px && with.bad() == 0, &format!("running water, foam, rings: {} values that are no light", with.bad()));
    // ---- a dry box: in it the picture without the water, beside it the one with it
    let b = DryBox { center: [0.0; 3], axes: [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]], half: [3.0, 1.0, 4.0] };
    t.res(p.l.s.set_water_dry(Some(&b)), "set_water_dry")?;
    let hole = p.l.pic(t, "with a dry box")?;
    t.res(p.l.s.set_water_dry(None), "set_water_dry")?;
    let again = p.l.pic(t, "without it again")?;
    let (mut inside, mut outside) = ([0u32; 2], [0u32; 2]);
    for i in 0..W * H {
        let r = ray(&cam, W, H, i % W, i / W);
        let s = -cam.eye[1] / r[1];
        let (x, z) = (cam.eye[0] + s * r[0], cam.eye[2] + s * r[2]);
        let same = |q: &Pic| q.at(i % W, i / W) == hole.at(i % W, i / W);
        // (a pixel's width beside its edges nothing is asked)
        if s > 0.0 && x.abs() < 3.8 && z.abs() < 2.6 {
            inside = [inside[0] + 1, inside[1] + u32::from(same(&before))];
        } else if s < 0.0 || x.abs() > 4.2 || z.abs() > 3.4 {
            outside = [outside[0] + 1, outside[1] + u32::from(same(&again))];
        }
    }
    t.ok(inside[0] > 300 && inside[0] == inside[1] && outside[0] > 2000 && outside[0] == outside[1], &format!("a dry box: {} of {} pixels in it as without water, {} of {} beside it as with it", inside[1], inside[0], outside[1], outside[0]));
    t.res(p.l.s.set_water(None), "set_water")?;
    p.l.s.set_time(0.0);
    let after = p.l.pic(t, "after")?;
    t.ok(!p.l.s.has_water() && after.px == before.px, "taken away again: the picture from before, byte for byte");
    // ---- what is refused, and that it leaves the water as it was
    let ok = |r: Result<()>| matches!(r, Err(GpuError::Invalid(_)));
    t.ok(ok(p.l.s.set_water_look(&w.look)), "a look without a water is refused");
    t.ok(ok(p.l.s.set_water_dry(None)), "a dry box without a water is refused");
    t.res(p.l.s.set_water(Some(&still())), "set_water")?;
    let mut l = still().look;
    l.waves = f32::NAN;
    t.ok(ok(p.l.s.set_water_look(&l)), "a look that is not a number is refused");
    let d = [DryBox { half: [1.0, 0.0, 1.0], ..b }, DryBox { center: [f64::NAN; 3], ..b }, DryBox { axes: [[0.5, 0.0, 0.0]; 3], ..b }];
    t.ok(d.iter().all(|d| ok(p.l.s.set_water_dry(Some(d)))), "dry boxes out of range are refused");
    let r = [Ripple::new([f64::NAN, 0.0], 1.0, 1.0), Ripple::new([0.0; 2], 0.0, 1.0), Ripple::new([0.0; 2], 1.0, f32::INFINITY), Ripple::new([0.0; 2], 1.0, 1.0).foaming(-1.0)];
    t.ok(r.iter().all(|r| ok(p.l.s.set_ripples(&[*r]))), "ripples out of range are refused");
    let bad = |f: &dyn Fn(&mut Water)| { let mut w = still(); f(&mut w); w };
    let all = [bad(&|w| w.size = [0, 64]), bad(&|w| { w.cells.pop(); }), bad(&|w| w.cell = 0.0), bad(&|w| w.corner[1] = f64::NAN), bad(&|w| w.look.absorb[0] = -1.0), bad(&|w| w.look.body[2] = 2.0),
               bad(&|w| w.detail = WaterDetail::new(49, 0)), bad(&|w| w.detail = WaterDetail::new(8, 100)), bad(&|w| w.cells[5].level = f64::INFINITY), bad(&|w| w.cells[5].flow = [f32::NAN, 0.0]),
               bad(&|w| w.cells[5].foam = -0.1), bad(&|w| w.cells[5].deep = f32::NAN)];
    let n = all.iter().filter(|w| ok(p.l.s.set_water(Some(w)))).count();
    t.ok(n == all.len() && p.l.s.has_water(), &format!("waters out of range are refused: {n} of {}", all.len()));
    Some(with)
}

/// the map's own rules, without a GPU
fn refused(t: &mut T) {
    let mut w = Water::new([10.0, -20.0], 2.0, [16, 8]);
    t.ok(w.cells.len() == 128 && w.middle(0) == [11.0, -19.0] && w.middle(17) == [13.0, -17.0], "the cells' middles");
    w.cells[0] = WaterCell::at(1.0);
    // (a wall 5 m over the water, from 10 m to the east on)
    w.look_around(&|x, _| if x > 21.0 { 6.0 } else { 0.0 }, 60.0);
    let s = w.cells[0].skyline;
    let want = 5.0 / cpu::sqrt(125.0);
    t.ok((f64::from(s[0]) - want).abs() < 0.06 && s[4] == 0.0 && w.cells[1].skyline == [0.0; 8], &format!("a wall 5 m high 10 m away: {:.3} towards it ({want:.3}), {} away from it", s[0], s[4]));
}
