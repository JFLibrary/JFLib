// airtest -- (engine wave 1) the air over a scene (lib/render3d air.rs, air.wgsl, air_over.wgsl, air_cloud.wgsl; docs/RENDER3D.md "Luft")
// against an integration of its own on the CPU in f64, which shares no code and no table with the engine: a round earth around (0, 0, 0)
// in kilometres, the densities as they are defined, every ray walked in steps that follow the density, and from each step another such
// walk to the sun.
//
//   tables     the sun's light at heights and angles (AirModel::sunlight), the sky's radiance on the CPU (AirModel::radiance)
//   light      AirLight: the sky light's parts against an integral over the sky
//   sky        the sky as the GPU draws it: single scattering against the integral for suns from near the zenith to ten degrees under the
//              horizon and eyes from 2 m to 10 km; all orders of scattering against light paths followed at random
//   way        the air in front of black and of shining plates from 60 m to 8 km away against the same integral along the way, from the
//              ground and down from 1200 m; the same plate blended (air_over) and opaque; a particle
//   fog        a fog of a known density at each height against exp(-depth); in steps and in one
//   clouds     the share of the sky they cover, their shadows on the land, the wind
//   bodies     (GAME2, the region) clouds with a body: the share of the sky, their shadows against the clouds themselves seen from the sun, what stands
//              before and behind them, the eye going through one, calm pictures, another origin, all heights of sun and eye
//   whole      no picture with a value that is not a number, for any height of sun and eye; another origin, the same picture; switched off
//              again, the picture from before byte for byte; Voll = Basis; what the API refuses
// Bounds and the numbers they held are in docs/RENDER3D.md.

use alloc::format;
use alloc::vec::Vec;
use core::f64::consts::PI;

use gpu::*;
use render3d::{Air, AirModel, Ao, Camera, CloudBody, Clouds, Emitter, Fog, FogBand, Instance, Material, MaterialDesc, ParticleBlend, Renderer, Scene, Sun, Tonemap, Transform};

use crate::common::*;
use crate::cpu;
use crate::tests::{T, on_levels, out, shot};

type V = [f64; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn mul(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn norm(a: V) -> V {
    mul(a, 1.0 / cpu::sqrt(dot(a, a)))
}

/// a direction by its height over the horizon and its azimuth from +x (degrees)
fn dir(height: f64, azimuth: f64) -> V {
    let (sh, ch) = cpu::sincos(height * PI / 180.0);
    let (sa, ca) = cpu::sincos(azimuth * PI / 180.0);
    [ch * ca, sh, ch * sa]
}

// ---------------------------------------------------------------- the reference (kilometres)

const EARTH: f64 = 6360.0;
const EDGE: f64 = 6460.0;

struct Ref {
    /// the molecules' scattering, the haze's scattering and extinction at the ground (1/km), its scale height; ozone's absorption
    ray: V,
    haze_s: f64,
    haze_t: f64,
    haze_h: f64,
    tint: V,
    ozone: V,
    g: f64,
    land: V,
}

impl Ref {
    fn of(a: &Air) -> Ref {
        let k = a.rayleigh as f64;
        // (Air::haze is what the haze takes of a view: the light it throws straight on, the share g^2 of what it scatters, not counted.
        // Where light scattered more than once is left out, it is the extinction itself)
        let (w, g) = (a.haze_albedo as f64, a.haze_forward as f64);
        let t = a.haze as f64 * 1000.0 / (1.0 - w * g * g * a.multiple as f64);
        Ref { ray: [5.802e-3 * k, 13.558e-3 * k, 33.1e-3 * k], haze_s: t * w, haze_t: t, haze_h: a.haze_height as f64 / 1000.0, tint: a.haze_tint.map(|v| v as f64),
              ozone: mul([2.3e-3, 1.75e-3, 0.2e-3], a.ozone as f64), g: a.haze_forward as f64, land: a.land.map(|v| v as f64) }
    }

    /// (molecules' scattering, haze's scattering, extinction) at a point
    fn at(&self, p: V) -> (V, V, V) {
        let h = (cpu::sqrt(dot(p, p)) - EARTH).max(0.0);
        let (r, m) = (cpu::exp(-h / 8.0), cpu::exp(-h / self.haze_h));
        let o = (1.0 - (h - 25.0).abs() / 15.0).max(0.0);
        let sca = mul(self.ray, r);
        (sca, mul(self.tint, self.haze_s * m), core::array::from_fn(|k| sca[k] + self.haze_t * self.tint[k] * m + self.ozone[k] * o))
    }

    /// a step along d at p: a small part of the way on which the density changes
    fn step(&self, p: V, d: V) -> f64 {
        let r = cpu::sqrt(dot(p, p));
        let up = (dot(p, d) / r).abs();
        let h = (r - EARTH).max(0.0);
        (0.06 * (self.haze_h.min(8.0) + h) / up.max(0.02 + 0.01 * cpu::sqrt(h))).min(6.0)
    }

    /// the way to the atmosphere's edge, and whether the land stands before it (then to the land)
    fn way(p: V, d: V) -> (f64, bool) {
        let b = dot(p, d);
        let c = dot(p, p);
        let g = b * b - (c - EARTH * EARTH);
        if g > 0.0 && b < 0.0 {
            return (-b - cpu::sqrt(g), true);
        }
        (-b + cpu::sqrt((b * b - (c - EDGE * EDGE)).max(0.0)), false)
    }

    /// the optical depth from p along d over len (midpoints)
    fn depth(&self, p: V, d: V, len: f64) -> V {
        let mut s = 0.0;
        let mut od = [0.0; 3];
        while s < len {
            let q = add(p, mul(d, s));
            let ds = self.step(q, d).min(len - s);
            let (_, _, e) = self.at(add(q, mul(d, 0.5 * ds)));
            od = add(od, mul(e, ds));
            s += ds;
        }
        od
    }

    /// the sun's light at p against that above the atmosphere (the sun as a point: the tests stay off the moment it sets)
    fn sun(&self, p: V, sun: V) -> V {
        let (len, land) = Ref::way(p, sun);
        if land { [0.0; 3] } else { self.depth(p, sun, len).map(|v| cpu::exp(-v)) }
    }

    fn phases(&self, nu: f64) -> (f64, f64) {
        let g = self.g;
        let d = 1.0 + g * g - 2.0 * g * nu;
        (3.0 / (16.0 * PI) * (1.0 + nu * nu), 3.0 / (8.0 * PI) * (1.0 - g * g) * (1.0 + nu * nu) / ((2.0 + g * g) * d * cpu::sqrt(d)))
    }

    /// the light scattered once along d over at most `len` km for a sun of 1: (its radiance, what is left of the light behind); the
    /// land's light not counted
    fn once(&self, p: V, d: V, sun: V, len: f64) -> (V, V) {
        let (full, _) = Ref::way(p, d);
        let len = len.min(full);
        let (pr, pm) = self.phases(dot(d, sun));
        let (mut l, mut od, mut s) = ([0.0; 3], [0.0; 3], 0.0);
        while s < len {
            let q = add(p, mul(d, s));
            // (finer while little has been passed: near the eye counts most)
            let ds = (0.5 * self.step(q, d)).min(0.02 + 0.2 * s).min(len - s);
            let mid = add(q, mul(d, 0.5 * ds));
            let (r, m, e) = self.at(mid);
            let lit = self.sun(mid, sun);
            for k in 0..3 {
                l[k] += cpu::exp(-od[k] - 0.5 * e[k] * ds) * lit[k] * (r[k] * pr + m[k] * pm) * ds;
                od[k] += e[k] * ds;
            }
            s += ds;
        }
        (l, od.map(|v| cpu::exp(-v)))
    }

    /// once, with the sun's light that the land throws back
    fn once_land(&self, p: V, d: V, sun: V) -> V {
        let (len, land) = Ref::way(p, d);
        let (mut l, t) = self.once(p, d, sun, f64::INFINITY);
        if land {
            let n = norm(add(p, mul(d, len)));
            let lit = self.sun(mul(n, EARTH + 1e-6), sun);
            for k in 0..3 {
                l[k] += t[k] * self.land[k] / PI * dot(n, sun).max(0.0) * lit[k];
            }
        }
        l
    }

    /// all orders of scattering in one colour k: n light paths followed back from the eye at random (the free way by the extinction's
    /// integral, at each place the sun's light scattered towards the path, the next direction by the phase function or the land's
    /// cosine); their mean and its standard error
    fn paths(&self, p: V, d: V, sun: V, k: usize, n: u32, rng: &mut Rng) -> (f64, f64) {
        let (mut all, mut squares) = (0.0, 0.0);
        for _ in 0..n {
            let mut sum = 0.0;
            let (mut p, mut d, mut w) = (p, d, 1.0);
            for order in 0..40 {
                let (len, land) = Ref::way(p, d);
                let goal = -cpu::ln(1.0 - rng.unit());
                let (mut od, mut s, mut hit) = (0.0, 0.0, None);
                while s < len {
                    let q = add(p, mul(d, s));
                    let ds = self.step(q, d).min(len - s);
                    let (_, _, e) = self.at(add(q, mul(d, 0.5 * ds)));
                    if od + e[k] * ds >= goal {
                        hit = Some(s + (goal - od) / e[k]);
                        break;
                    }
                    od += e[k] * ds;
                    s += ds;
                }
                d = match hit {
                    Some(s) => {
                        p = add(p, mul(d, s));
                        let (r, m, e) = self.at(p);
                        let (pr, pm) = self.phases(dot(d, sun));
                        sum += w * self.sun(p, sun)[k] * (r[k] * pr + m[k] * pm) / e[k];
                        w *= (r[k] + m[k]) / e[k];
                        // the next direction: for the molecules an even one, weighed; for the haze Henyey and Greenstein's by its
                        // inversion, weighed to Cornette and Shanks'
                        let u = rng.unit();
                        let g = self.g;
                        let c = if rng.unit() * (r[k] + m[k]) < r[k] {
                            let c = 2.0 * u - 1.0;
                            w *= 0.75 * (1.0 + c * c);
                            c
                        } else {
                            let t = (1.0 - g * g) / (1.0 - g + 2.0 * g * u);
                            let c = (1.0 + g * g - t * t) / (2.0 * g);
                            w *= 1.5 * (1.0 + c * c) / (2.0 + g * g);
                            c
                        };
                        turned(d, c, 2.0 * PI * rng.unit())
                    }
                    None if land => {
                        let up = norm(add(p, mul(d, len)));
                        p = mul(up, EARTH + 1e-6);
                        sum += w * self.land[k] / PI * dot(up, sun).max(0.0) * self.sun(p, sun)[k];
                        w *= self.land[k];
                        turned(up, cpu::sqrt(rng.unit()), 2.0 * PI * rng.unit())
                    }
                    None => break,
                };
                // (a path with little light left ends by chance, the others count for those that ended)
                if order > 3 {
                    let live = w.min(0.95);
                    if rng.unit() >= live {
                        break;
                    }
                    w /= live;
                }
            }
            all += sum;
            squares += sum * sum;
        }
        let n = n as f64;
        let mean = all / n;
        (mean, cpu::sqrt((squares / n - mean * mean).max(0.0) / n))
    }
}

/// the direction at the angle of cosine c to d, turned by phi around it
fn turned(d: V, c: f64, phi: f64) -> V {
    let a = norm(cross(d, if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
    let b = cross(d, a);
    let s = cpu::sqrt((1.0 - c * c).max(0.0));
    let (sp, cp) = cpu::sincos(phi);
    norm(add(mul(d, c), add(mul(a, s * cp), mul(b, s * sp))))
}

// ---------------------------------------------------------------- pictures

/// a camera at eye looking along d, `fov` degrees high
pub(crate) fn look(eye: V, d: V, fov: f64, aspect: f64) -> Camera {
    let up = if d[1].abs() > 0.99 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    Camera::look_at(eye, add(eye, d), up, fov * PI / 180.0, aspect, 0.1, f64::INFINITY)
}

/// the direction through a pixel's middle
pub(crate) fn ray(c: &Camera, w: u32, h: u32, x: u32, y: u32) -> V {
    let (s, co) = cpu::sincos(0.5 * c.fov_y);
    let t = s / co;
    let nx = (x as f64 + 0.5) / w as f64 * 2.0 - 1.0;
    let ny = 1.0 - (y as f64 + 0.5) / h as f64 * 2.0;
    norm(add(c.forward, add(mul(cross(c.forward, c.up), nx * t * c.aspect), mul(c.up, ny * t))))
}

pub(crate) struct Pic {
    w: u32,
    pub(crate) px: Vec<f32>,
}

impl Pic {
    pub(crate) fn at(&self, x: u32, y: u32) -> V {
        let i = 4 * (y * self.w + x) as usize;
        [self.px[i] as f64, self.px[i + 1] as f64, self.px[i + 2] as f64]
    }

    pub(crate) fn bad(&self) -> usize {
        self.px.iter().filter(|v| !v.is_finite() || **v < 0.0).count()
    }
}

pub(crate) struct Lab {
    pub(crate) dev: Device,
    off: Off,
    pub(crate) r: Renderer,
    pub(crate) s: Scene,
}

const PW: u32 = 64;
const PH: u32 = 48;
const ASPECT: f64 = PW as f64 / PH as f64;

impl Lab {
    /// a scene in linear light into 32-bit floats
    pub(crate) fn new(t: &mut T, dev: &Device, w: u32, h: u32) -> Option<Lab> {
        let off = t.res(Off::new(dev, w, h, Format::Rgba32Float), "target")?;
        let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba32Float)), "Renderer::new")?;
        let mut s = t.res(Scene::new(&r), "Scene::new")?;
        s.set_tonemap(Tonemap::None);
        t.res(r.set_size(w, h), "set_size")?;
        Some(Lab { dev: dev.clone(), off, r, s })
    }

    pub(crate) fn pic(&mut self, t: &mut T, what: &str) -> Option<Pic> {
        let px = shot(t, &self.dev, &mut self.off, &mut self.r, &mut self.s, what)?;
        Some(Pic { w: self.off.w, px: px.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect() })
    }

    /// a sun that lights the air alone
    fn sun(&mut self, d: V) {
        self.s.set_sun(&Sun { direction: d, color: [0.0; 3], ambient: [0.0; 3] });
    }

    fn air(&mut self, t: &mut T, a: &Air) -> Option<()> {
        t.res(self.s.set_air(Some(a)), "set_air")
    }
}

/// an air for the comparisons: a sun of 1 (so a radiance is the reference's), no disc
pub(crate) fn bare(haze: f32) -> Air {
    let mut a = Air::new([1.0; 3]);
    a.disc = 0.0;
    a.haze = haze;
    a
}

/// a material without light of its own, black or shining
pub(crate) fn matte(shines: f32) -> Material {
    let mut m = Material::color(0.0, 0.0, 0.0);
    m.roughness = 1.0;
    m.emissive = [shines; 3];
    m
}

/// how far x lies from what it should be, against that (and no less than `floor`)
fn off_by(x: V, want: V, floor: f64) -> f64 {
    (0..3).map(|k| (x[k] - want[k]).abs() / want[k].abs().max(floor)).fold(0.0, f64::max)
}

fn luma(c: V) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

// ---------------------------------------------------------------- the checks

/// a view of the sky and its light by paths at random
struct Case {
    haze: f32,
    sun: V,
    cam: Camera,
    /// the sun's height and the ray's (degrees)
    up: (f64, f64),
    light: f64,
    noise: f64,
}

fn cases() -> Vec<Case> {
    let mut rng = Rng(77);
    let mut v = Vec::new();
    for haze in [1.0e-4f32, 6.0e-4] {
        let r = Ref::of(&bare(haze));
        for (e, n) in [(50.0, 4000), (12.0, 8000), (-3.0, 20000)] {
            let sun = dir(e, 20.0);
            for (up, az) in [(60.0, 20.0), (20.0, 110.0), (6.0, 200.0)] {
                let cam = look([0.0, 2.0, 0.0], dir(up, az), 10.0, ASPECT);
                let d = ray(&cam, PW, PH, 32, 24);
                let found: [(f64, f64); 3] = core::array::from_fn(|k| r.paths([0.0, EARTH + 0.002, 0.0], d, sun, k, n, &mut rng));
                let light = luma(found.map(|v| v.0));
                v.push(Case { haze, sun, cam, up: (e, up), light, noise: luma(found.map(|v| v.1)) / light });
            }
        }
    }
    v
}

pub fn air(t: &mut T) {
    tables(t);
    light(t);
    let paths = cases();
    let mut pics: Vec<Vec<f32>> = Vec::new();
    let mut bodies_of: Vec<Vec<f32>> = Vec::new();
    on_levels(t, &mut |t, dev, level| {
        out(&format!(" {level}"));
        sky(t, dev, &paths);
        way(t, dev);
        fog(t, dev);
        clouds(t, dev);
        if let Some(p) = bodies(t, dev) {
            bodies_of.push(p);
        }
        if let Some(p) = whole(t, dev) {
            pics.push(p);
        }
    });
    if let [a, b] = &bodies_of[..] {
        let most = a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        t.ok(most <= 1.0 / 255.0, &format!("clouds with a body: Voll and Basis draw the same picture: the largest difference {most:.6}"));
    }
    if let [a, b] = &pics[..] {
        let most = a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        t.ok(most <= 1.0 / 255.0, &format!("Voll and Basis draw the same picture: the largest difference {most:.6}"));
    }
    refused(t);
}

fn tables(t: &mut T) {
    let t0 = plat::time_us();
    let mut a = bare(1.0e-4);
    let Some(m) = t.res(AirModel::new(&a), "AirModel::new") else { return };
    out(&format!("  the tables: {:.1} ms", (plat::time_us() - t0) as f64 / 1000.0));
    let r = Ref::of(&a);
    let mut worst: (f64, f64, f64) = (0.0, 0.0, 0.0);
    for h in [0.002, 0.3, 1.5, 6.0, 20.0, 60.0] {
        for e in [90.0, 60.0, 33.0, 12.0, 5.0, 2.0, 0.8, -0.8, -2.0] {
            let s = dir(e, 0.0);
            let want = r.sun([0.0, EARTH + h, 0.0], s);
            let d = (0..3).map(|k| (m.sunlight(h * 1000.0, s)[k] - want[k]).abs()).fold(0.0, f64::max);
            // (near its setting the sun's disc is cut by the horizon, which the reference's point is not)
            let dip = cpu::sqrt(2.0 * h / EARTH) * 180.0 / PI;
            if (e + dip).abs() > 0.4 && d > worst.0 {
                worst = (d, h, e);
            }
        }
    }
    t.ok(worst.0 < 0.004, &format!("the sun's light from the table against the integral: at most {:.4} off (height {} km, the sun {} degrees up)", worst.0, worst.1, worst.2));
    // the sky on the CPU, single scattering
    a.multiple = 0.0;
    let r = Ref::of(&a);
    let Some(m) = t.res(AirModel::new(&a), "AirModel::new") else { return };
    let mut worst: (f64, f64, f64) = (0.0, 0.0, 0.0);
    for e in [70.0, 33.0, 12.0, 2.0, -3.0] {
        let s = dir(e, 0.0);
        for (dh, da) in [(80.0, 0.0), (40.0, 60.0), (15.0, 100.0), (4.0, 180.0), (1.0, 30.0)] {
            let d = dir(dh, da);
            let want = r.once_land([0.0, EARTH + 0.002, 0.0], d, s);
            let x = off_by(m.radiance(2.0, d, s, 160), want, 1e-5);
            if x > worst.0 {
                worst = (x, e, dh);
            }
        }
    }
    t.ok(worst.0 < 0.04, &format!("AirModel::radiance against the integral, single scattering: at most {:.2} % off (the sun {}, the ray {} degrees up)", 100.0 * worst.0, worst.1, worst.2));
}

fn light(t: &mut T) {
    let mut a = Air::new([4.0, 4.0, 4.0]);
    a.haze = 1.0e-4;
    let Some(m) = t.res(AirModel::new(&a), "AirModel::new") else { return };
    // the sky's irradiance by its own radiance over 40 x 64 directions
    let mut worst = (0.0f64, 0.0);
    for e in [60.0, 33.0, 12.0, 3.0, -4.0] {
        let s = dir(e, 40.0);
        let t0 = plat::time_us();
        let l = m.light(s);
        let us = plat::time_us() - t0;
        let (mut up, mut to, mut away) = ([0.0; 3], [0.0; 3], [0.0; 3]);
        let side = norm([s[0], 0.0, s[2]]);
        for i in 0..40 {
            let (y0, y1) = (i as f64 / 40.0, (i + 1) as f64 / 40.0);
            let y = 0.5 * (y0 * y0 + y1 * y1);
            let w = (y1 * y1 - y0 * y0) * 2.0 / 64.0;
            for j in 0..64 {
                let (sn, cs) = cpu::sincos(2.0 * PI * (j as f64 + 0.5) / 64.0);
                let c = cpu::sqrt(1.0 - y * y);
                let d = [c * cs, y, c * sn];
                let l = m.radiance(2.0, d, s, 32);
                up = add(up, mul(l, w * y));
                to = add(to, mul(l, w * dot(d, side).max(0.0)));
                away = add(away, mul(l, w * (-dot(d, side)).max(0.0)));
            }
        }
        // what faces up, walls towards and away from the sun get of the sun, the sky and the land together
        let f = |c: [f32; 3]| c.map(|v| v as f64);
        let (sun, sh) = (f(l.sun), cpu::sqrt(1.0 - s[1] * s[1]));
        let land: V = core::array::from_fn(|k| (m.sunlight(2.0, s)[k] * s[1].max(0.0) / PI + up[k]) * a.land[k] as f64);
        let direct = m.sunlight(2.0, s);
        for (got, want) in [(add(add(f(l.sky.sky), mul(f(l.sky.glow), 0.5)), mul(sun, s[1].max(0.0) / PI)), add(up, mul(direct, s[1].max(0.0) / PI))),
                            (add(add(mul(f(l.sky.sky), 0.5), mul(f(l.sky.ground), 0.5)), add(f(l.sky.glow), mul(sun, sh / PI))), add(to, add(mul(land, 0.5), mul(direct, sh / PI)))),
                            (add(mul(f(l.sky.sky), 0.5), mul(f(l.sky.ground), 0.5)), add(away, mul(land, 0.5)))] {
            let k = off_by(got, want, 0.1 * luma(want));
            if k > worst.0 {
                worst = (k, e);
            }
        }
        out(&format!("  sun {e:>3} degrees up: its light {:.3?}, sky {:.3?}, ground {:.3?}, glow {:.3?}, exposure {:.2} ({us} us)", l.sun, l.sky.sky, l.sky.ground, l.sky.glow, l.exposure));
    }
    t.ok(worst.0 < 0.30, &format!("the light on faces up and on walls towards and away from the sun against the integral over the sky: at most {:.1} % off in a colour (the sun {} degrees up)", 100.0 * worst.0, worst.1));
}

fn sky(t: &mut T, dev: &Device, paths: &[Case]) -> Option<()> {
    let mut l = Lab::new(t, dev, PW, PH)?;
    let mut a = bare(1.0e-4);
    a.multiple = 0.0;
    l.air(t, &a)?;
    let r = Ref::of(&a);
    let (mut worst, mut mean, mut n) = ((0.0f64, 0.0, 0.0, 0.0, 0.0), 0.0, 0);
    for eye in [2.0, 1200.0, 10_000.0] {
        for e in [85.0, 33.0, 12.0, 3.0, -1.5, -4.0, -10.0] {
            let s = dir(e, 20.0);
            l.sun(s);
            for (up, az) in [(25.0, 20.0), (25.0, 200.0), (-20.0, 110.0)] {
                let c = look([0.0, eye, 0.0], dir(up, az), 75.0, ASPECT);
                l.s.set_camera(&c);
                let p = l.pic(t, "the sky")?;
                for (x, y) in [(3, 2), (32, 5), (50, 14), (20, 24), (33, 30), (60, 36), (10, 45)] {
                    let d = ray(&c, PW, PH, x, y);
                    // (the horizon's edge itself lies within a pixel)
                    if (d[1] + cpu::sqrt(2.0 * eye / 6.36e6)).abs() < 0.02 {
                        continue;
                    }
                    let want = r.once_land([0.0, EARTH + eye / 1000.0, 0.0], d, s);
                    let k = off_by(p.at(x, y), want, 2e-5);
                    mean += k;
                    n += 1;
                    if k > worst.0 {
                        worst = (k, eye, e, d[1], luma(want));
                    }
                }
            }
        }
    }
    // close over and under the horizon, where the two halves of the table meet
    let mut edge = (0.0f64, 0.0, 0.0, 0.0);
    for eye in [2.0, 45.0, 1200.0] {
        let dip = -cpu::sqrt(2.0 * eye / 6.36e6) * 180.0 / PI;
        for e in [33.0, 12.0] {
            let s = dir(e, 20.0);
            l.sun(s);
            for az in [20.0, 110.0, 200.0] {
                let c = look([0.0, eye, 0.0], dir(dip, az), 1.2, ASPECT);
                l.s.set_camera(&c);
                let p = l.pic(t, "the horizon")?;
                for y in [4, 16, 21, 27, 32, 44] {
                    let d = ray(&c, PW, PH, 32, y);
                    let k = off_by(p.at(32, y), r.once_land([0.0, EARTH + eye / 1000.0, 0.0], d, s), 2e-5);
                    if k > edge.0 {
                        edge = (k, eye, e, d[1] - dip * PI / 180.0);
                    }
                }
            }
        }
    }
    t.ok(edge.0 < 0.15, &format!("within half a degree of the horizon: at most {:.1} % off (eye {} m, the sun {} degrees up, {:.4} over the horizon)", 100.0 * edge.0, edge.1, edge.2, edge.3));
    mean /= n as f64;
    t.ok(worst.0 < 0.11 && mean < 0.01, &format!("the sky drawn against the integral, single scattering, {n} rays: {:.2} % off in the mean, at most {:.1} % (eye {} m, the sun {} degrees up, the ray's height {:.3}, light {:.5})",
        100.0 * mean, 100.0 * worst.0, worst.1, worst.2, worst.3, worst.4));
    // all orders against paths at random
    a.multiple = 1.0;
    // (the worst by day and in the dusk: there the approximation, that the light after the second time comes from all sides alike, is far
    // from what is)
    let mut worst = [(0.0f64, 0.0, 0.0, 0.0); 2];
    let mut lines = Vec::new();
    for c in paths {
        a.haze = c.haze;
        l.air(t, &a)?;
        l.sun(c.sun);
        l.s.set_camera(&c.cam);
        let got = luma(l.pic(t, "the sky")?.at(32, 24)) / c.light - 1.0;
        lines.push(format!("{:.0e} {} {}: {:+.1} % (+- {:.1})", c.haze, c.up.0, c.up.1, 100.0 * got, 100.0 * c.noise));
        // (what the paths' own chance explains is not counted)
        let k = (got.abs() - 2.0 * c.noise).max(0.0);
        let w = &mut worst[(c.up.0 < 0.0) as usize];
        if k > w.0 {
            *w = (k, c.up.0, c.up.1, c.haze);
        }
    }
    out(&format!("  {}", lines.join(", ")));
    for (w, (most, name)) in worst.iter().zip([(0.25, "by day"), (0.45, "in the dusk")]) {
        t.ok(w.0 < most, &format!("the sky with all orders of scattering against light paths at random, {name}: at most {:.1} % off beyond the paths' own noise (the sun {}, the ray {} degrees up, haze {:.0e})", 100.0 * w.0, w.1, w.2, w.3));
    }
    Some(())
}

fn way(t: &mut T, dev: &Device) -> Option<()> {
    let mut l = Lab::new(t, dev, PW, PH)?;
    let plate = t.res(l.r.add_mesh(&plate().data()), "mesh")?;
    let mut a = bare(2.0e-4);
    a.multiple = 0.0;
    l.air(t, &a)?;
    // (ambient occlusion of no strength: the air comes with the composition, each colour as it is)
    let mut ao = Ao::new(1.0);
    ao.strength = 0.0;
    t.res(l.s.set_ao(Some(&ao)), "set_ao")?;
    let r = Ref::of(&a);
    let black = t.res(l.r.add_material(&matte(0.0)), "material")?;
    let white = t.res(l.r.add_material(&matte(1.0)), "material")?;
    let mut glass = MaterialDesc::new(matte(1.0));
    glass.blend = true;
    let glass = t.res(l.r.add_material_desc(&glass), "material")?;
    let (mut worst, mut worst_t, mut worst_b) = ((0.0f64, 0.0, 0.0, 0.0), 0.0f64, 0.0f64);
    for (eye, up) in [(2.0, 1.2), (2.0, 5.0), (1200.0, -7.0), (300.0, -1.0)] {
        for e in [70.0, 33.0, 12.0, 3.0] {
            let s = dir(e, 20.0);
            l.sun(s);
            for az in [20.0, 140.0] {
                let c = look([0.0, eye, 0.0], dir(up, az), 40.0, ASPECT);
                l.s.set_camera(&c);
                for far in [60.0, 700.0, 3000.0, 8000.0] {
                    let p = add([0.0, eye, 0.0], mul(c.forward, far));
                    // an upright plate across the view, its face to the eye
                    let tr = Transform { pos: p, rot: quat([0.0, 1.0, 0.0], -(az + 90.0) * PI / 180.0), scale: [far as f32, far as f32, 1.0] };
                    let mut seen = Vec::new();
                    for m in [black, white, glass] {
                        let id = t.res(l.s.add(Instance { mesh: plate, material: m, transform: tr }), "add")?;
                        seen.push(l.pic(t, "a plate in the air")?.at(32, 24));
                        t.res(l.s.remove(id), "remove")?;
                    }
                    let d = ray(&c, PW, PH, 32, 24);
                    let face = norm([c.forward[0], 0.0, c.forward[2]]);
                    let len = far * dot(c.forward, face) / dot(d, face);
                    let (s1, t1) = r.once([0.0, EARTH + eye / 1000.0, 0.0], d, s, len / 1000.0);
                    let k = off_by(seen[0], s1, 0.002);
                    if k > worst.0 {
                        worst = (k, eye, e, far);
                    }
                    for c in 0..3 {
                        worst_t = worst_t.max((seen[1][c] - seen[0][c] - t1[c]).abs());
                        worst_b = worst_b.max((seen[2][c] - seen[1][c]).abs());
                    }
                }
            }
        }
    }
    t.ok(worst.0 < 0.08, &format!("the light of the air before a black plate against the integral along the way: at most {:.1} % off (eye {} m, the sun {} degrees up, {} m away)", 100.0 * worst.0, worst.1, worst.2, worst.3));
    t.ok(worst_t < 0.004, &format!("what the air leaves of a shining plate: at most {worst_t:.4} off"));
    t.ok(worst_b < 0.002, &format!("the same plate blended (air_over) and opaque (the pass): at most {worst_b:.5} apart"));
    // the seam: a black thing very far away just over the horizon is as bright as the sky beside it (all orders of scattering)
    let mut far = a;
    (far.multiple, far.haze) = (1.0, 3.0e-4);
    l.air(t, &far)?;
    let mut seam = (0.0f64, 0.0, 0.0);
    for e in [50.0, 33.0, 12.0] {
        l.sun(dir(e, 20.0));
        for az in [20.0, 80.0, 140.0, 200.0] {
            let c = look([0.0, 30.0, 0.0], dir(0.15, az), 1.0, ASPECT);
            l.s.set_camera(&c);
            let sky = l.pic(t, "the sky over the horizon")?.at(32, 24);
            let tr = Transform { pos: add([0.0, 30.0, 0.0], mul(c.forward, 30_000.0)), rot: quat([0.0, 1.0, 0.0], -(az + 90.0) * PI / 180.0), scale: [3000.0, 3000.0, 1.0] };
            let id = t.res(l.s.add(Instance { mesh: plate, material: black, transform: tr }), "add")?;
            let k = off_by(l.pic(t, "a black plate 30 km away")?.at(32, 24), sky, 1e-4);
            t.res(l.s.remove(id), "remove")?;
            if k > seam.0 {
                seam = (k, e, az);
            }
        }
    }
    t.ok(seam.0 < 0.25, &format!("a black plate 30 km away against the sky beside it: at most {:.1} % apart (the sun {} degrees up, the view {} degrees from x)", 100.0 * seam.0, seam.1, seam.2));
    l.air(t, &a)?;
    // a particle: a grey disc high up, its middle pixel
    t.res(l.s.set_particles(64), "set_particles")?;
    let mut em = Emitter::new(1);
    (em.life, em.speed, em.spread, em.radius, em.gravity, em.drag) = ([1000.0; 2], [0.0; 2], 0.0, 0.0, 0.0, 0.0);
    (em.size, em.color, em.blend) = ([1200.0; 2], [[0.5, 0.5, 0.5, 1.0]; 2], ParticleBlend::Alpha);
    let em = t.res(l.s.add_emitter(&em), "add_emitter")?;
    let c = look([0.0, 2.0, 0.0], dir(6.0, 140.0), 40.0, ASPECT);
    l.s.set_camera(&c);
    l.sun(dir(33.0, 20.0));
    let d = ray(&c, PW, PH, 32, 24);
    t.res(l.s.emit(em, add([0.0, 2.0, 0.0], mul(d, 4000.0)), [0.0, 1.0, 0.0], 1), "emit")?;
    l.s.set_time(0.5);
    let got = l.pic(t, "a particle in the air")?.at(32, 24);
    let (s1, t1) = r.once([0.0, EARTH + 0.002, 0.0], d, dir(33.0, 20.0), 4.0);
    let k = off_by(got, core::array::from_fn(|k| 0.5 * t1[k] + s1[k]), 0.01);
    t.ok(k < 0.04, &format!("a particle 4 km away through the air: {:.2} % off", 100.0 * k));
    Some(())
}

fn fog(t: &mut T, dev: &Device) -> Option<()> {
    let mut l = Lab::new(t, dev, PW, PH)?;
    let plate = t.res(l.r.add_mesh(&plate().data()), "mesh")?;
    let black = t.res(l.r.add_material(&matte(0.0)), "material")?;
    let white = t.res(l.r.add_material(&matte(1.0)), "material")?;
    l.sun(dir(33.0, 20.0));
    let c = look([0.0, 2.0, 0.0], [0.0, 0.0, -1.0], 40.0, ASPECT);
    l.s.set_camera(&c);
    let d = ray(&c, PW, PH, 32, 22);
    let (mut worst, mut apart) = (0.0f64, 0.0f64);
    let mut a = bare(0.0);
    (a.rayleigh, a.ozone) = (0.0, 0.0);
    for (height, far) in [(4000.0f32, 50.0f64), (4000.0, 200.0), (12.0, 80.0), (3.0, 150.0)] {
        let mut f = Fog::new(195.0, 0.0, height);
        f.banks = 0.0;
        a.fog = Some(f);
        let mut pair = Vec::new();
        for steps in [8, 0] {
            a.fog_steps = steps;
            l.air(t, &a)?;
            let mut seen = Vec::new();
            for m in [black, white] {
                let id = t.res(l.s.add(Instance { mesh: plate, material: m, transform: Transform { pos: [0.0, 2.0, -far], rot: [0.0, 0.0, 0.0, 1.0], scale: [far as f32, far as f32, 1.0] } }), "add")?;
                seen.push(l.pic(t, "a plate in fog")?.at(32, 22));
                t.res(l.s.remove(id), "remove")?;
            }
            // the fog's depth along the ray by a thousand steps
            let len = far / -d[2];
            let od: f64 = (0..1000).map(|i| 0.02 * cpu::exp(-(2.0 + d[1] * len * (i as f64 + 0.5) / 1000.0) / height as f64) * len / 1000.0).sum();
            for k in 0..3 {
                worst = worst.max((seen[1][k] - seen[0][k] - cpu::exp(-od)).abs());
            }
            pair.push(seen[0]);
        }
        apart = apart.max(off_by(pair[0], pair[1], 1e-3));
    }
    t.ok(worst < 0.002, &format!("what a fog leaves of a plate's light against exp(-depth): at most {worst:.5} off"));
    t.ok(apart < 0.03, &format!("the fog's light in eight steps and in one: at most {:.2} % apart", 100.0 * apart));
    // along a line: the whole of it between the eye and a plate, none of it aside
    t.res(l.s.add(Instance { mesh: plate, material: white, transform: Transform { pos: [0.0, 2.0, -100.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [100.0, 100.0, 1.0] } }), "add")?;
    let mut left = Vec::new();
    for aside in [None, Some(0.0), Some(400.0)] {
        let mut f = Fog::new(195.0, 0.0, 4000.0);
        (f.banks, f.along) = (0.0, aside.map(|x| FogBand { a: [x, 100.0], b: [x, -300.0], width: 60.0 }));
        a.fog = Some(f);
        l.air(t, &a)?;
        left.push(l.pic(t, "a fog along a line")?.at(32, 22));
    }
    let clear = { a.fog = None; l.air(t, &a)?; l.pic(t, "no fog")?.at(32, 22) };
    t.ok(off_by(left[1], left[0], 1e-3) < 1e-3 && off_by(left[2], clear, 1e-3) < 1e-3, "a fog along a line: in it the whole fog, 400 m aside none");
    Some(())
}

fn clouds(t: &mut T, dev: &Device) -> Option<()> {
    let mut l = Lab::new(t, dev, 256, 256)?;
    let mut a = bare(2.0e-5);
    l.sun(dir(60.0, 20.0));
    // straight up, 100 degrees wide, from many places: the share of the sky that the clouds cover
    let mut lines = Vec::new();
    let mut worst = 0.0f64;
    for cover in [0.15f32, 0.35, 0.6] {
        let mut share = 0.0;
        for k in 0..12 {
            let at = [k as f64 * 7130.0, 0.0, k as f64 * -3971.0];
            l.s.set_camera(&look(add(at, [0.0, 2.0, 0.0]), [0.0, 1.0, 0.0], 100.0, 1.0));
            l.s.set_origin(at);
            a.clouds = None;
            l.air(t, &a)?;
            let clear = l.pic(t, "a clear sky")?;
            let mut cl = Clouds::new(cover);
            cl.sharpness = 1.0;
            a.clouds = Some(cl);
            l.air(t, &a)?;
            let p = l.pic(t, "clouds")?;
            let n = p.px.chunks_exact(4).zip(clear.px.chunks_exact(4)).filter(|(a, b)| (a[0] - b[0]).abs() > 0.02).count();
            share += n as f64 / (256.0 * 256.0) / 12.0;
        }
        lines.push(format!("{cover}: {share:.3}"));
        worst = worst.max((share - cover as f64).abs());
    }
    l.s.set_origin([0.0; 3]);
    t.ok(worst < 0.13, &format!("the share of the sky under clouds against Clouds::cover: {}", lines.join(", ")));
    // their shadows: a pale land from above, with and without
    let plate = t.res(l.r.add_mesh(&plate().data()), "mesh")?;
    let pale = t.res(l.r.add_material(&Material { roughness: 1.0, ..Material::color(0.8, 0.8, 0.8) }), "material")?;
    t.res(l.s.add(Instance { mesh: plate, material: pale, transform: Transform { pos: [0.0; 3], rot: quat([1.0, 0.0, 0.0], -PI * 0.5), scale: [20000.0, 20000.0, 1.0] } }), "add")?;
    l.s.set_sun(&Sun { direction: dir(60.0, 20.0), color: [3.0; 3], ambient: [0.0; 3] });
    l.s.set_camera(&look([0.0, 300.0, 0.0], [0.0, -1.0, 0.0], 160.0, 1.0));
    let mut a = bare(0.0);
    a.rayleigh = 0.0;
    l.air(t, &a)?;
    let clear = l.pic(t, "the land in the sun")?;
    let mut cl = Clouds::new(0.4);
    (cl.shadow, cl.drift) = (0.5, 1.0);
    a.clouds = Some(cl);
    l.air(t, &a)?;
    let p = l.pic(t, "the land under clouds")?;
    let k: Vec<f64> = p.px.chunks_exact(4).zip(clear.px.chunks_exact(4)).map(|(a, b)| (a[1] / b[1]) as f64).collect();
    let (lo, hi) = (k.iter().copied().fold(f64::INFINITY, f64::min), k.iter().copied().fold(0.0, f64::max));
    let dark = k.iter().filter(|v| **v < 0.75).count() as f64 / k.len() as f64;
    t.ok((lo - 0.5).abs() < 0.01 && (hi - 1.0).abs() < 1e-3 && (0.2..0.6).contains(&dark), &format!("the clouds' shadows take up to their strength of the sun: {lo:.3} to {hi:.3} of it left, {:.0} % of the land in shadow under a cover of 40 %", 100.0 * dark));
    // ... and drift: the land after 50 s of 10 m/s is the one that lay 500 m upwind
    l.s.set_wind([8.0, -6.0]);
    l.s.set_time(10.0);
    l.s.set_camera(&look([-400.0, 300.0, 300.0], [0.0, -1.0, 0.0], 60.0, 1.0));
    let was = l.pic(t, "shadows upwind")?;
    l.s.set_camera(&look([0.0, 300.0, 0.0], [0.0, -1.0, 0.0], 60.0, 1.0));
    for k in 1..10 {
        l.s.set_time(10.0 + 5.0 * k as f64);
        l.pic(t, "shadows drifting")?;
    }
    l.s.set_time(60.0);
    let now = l.pic(t, "shadows downwind")?;
    let most = was.px.iter().zip(&now.px).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    t.ok(most < 0.01, &format!("the shadows drift with Scene::wind over Scene::set_time: after 50 s of 10 m/s the picture from 500 m upwind, at most {most:.4} apart"));
    Some(())
}

/// clouds with a body in an air, changed by f
fn body(a: &mut Air, f: &dyn Fn(&mut CloudBody)) {
    let mut c = a.clouds.unwrap_or(Clouds::new(0.3));
    let mut b = CloudBody::new();
    f(&mut b);
    c.body = Some(b);
    a.clouds = Some(c);
}

/// (GAME2, the region) clouds with a body -> a picture of them (for the other level)
fn bodies(t: &mut T, dev: &Device) -> Option<Vec<f32>> {
    const N: u32 = 128;
    let many = |l: &mut Lab, t: &mut T, n: u32, what: &str| -> Option<Pic> {
        let mut p = None;
        for _ in 0..n {
            p = l.pic(t, what);
        }
        p
    };
    let heap = |cover: f32| {
        let mut c = Clouds::new(cover);
        (c.height, c.thickness, c.size) = (1300.0, 1200.0, 2200.0);
        c.body = Some(CloudBody::new());
        c
    };
    let mut l = Lab::new(t, dev, N, N)?;
    let mut a = bare(2.0e-5);
    l.sun(dir(60.0, 20.0));
    // ---- the share of the sky: straight up from many places (narrow views: at a slant one sees the clouds' sides too)
    let (mut lines, mut worst) = (Vec::new(), 0.0f64);
    for cover in [0.15f32, 0.35, 0.6, 0.95] {
        let mut share = 0.0;
        a.clouds = None;
        l.air(t, &a)?;
        l.s.set_camera(&look([0.0, 2.0, 0.0], [0.0, 1.0, 0.0], 50.0, 1.0));
        let clear = l.pic(t, "a clear sky")?;
        a.clouds = Some(heap(cover));
        l.air(t, &a)?;
        for k in 0..36 {
            let at = [(k % 6) as f64 * 8000.0, 0.0, (k / 6) as f64 * 8000.0];
            l.s.set_camera(&look(add(at, [0.0, 2.0, 0.0]), [0.0, 1.0, 0.0], 50.0, 1.0));
            l.s.set_origin(at);
            let p = many(&mut l, t, 2, "clouds with a body")?;
            let n = p.px.chunks_exact(4).zip(clear.px.chunks_exact(4)).filter(|(a, b)| (a[0] - b[0]).abs() > 0.015).count();
            share += n as f64 / (N * N) as f64 / 36.0;
        }
        lines.push(format!("{cover}: {share:.3}"));
        worst = worst.max((share - cover as f64).abs());
    }
    l.s.set_origin([0.0; 3]);
    t.ok(worst < 0.14, &format!("clouds with a body: the share of the sky against Clouds::cover: {}", lines.join(", ")));
    // ---- the shadows are the clouds': from far away towards the sun every shadow hides behind its cloud
    let mesh = t.res(l.r.add_mesh(&plate().data()), "mesh")?;
    let pale = t.res(l.r.add_material(&Material { roughness: 1.0, ..Material::color(0.8, 0.8, 0.8) }), "material")?;
    t.res(l.s.add(Instance { mesh, material: pale, transform: Transform { pos: [0.0; 3], rot: quat([1.0, 0.0, 0.0], -PI * 0.5), scale: [60000.0, 60000.0, 1.0] } }), "add")?;
    let sun = dir(50.0, 20.0);
    l.s.set_sun(&Sun { direction: sun, color: [3.0; 3], ambient: [0.0; 3] });
    let mut a = bare(0.0);
    a.rayleigh = 0.0;
    let mut c = heap(0.35);
    c.shadow = 1.0;
    // (black clouds before a shining land: what is dark is a cloud or a shadow)
    c.light = 0.0;
    // (seen from 60 km off)
    if let Some(b) = &mut c.body {
        b.far = 200_000.0;
    }
    a.clouds = Some(c);
    l.air(t, &a)?;
    let mut only = c;
    only.shadow = 0.0;
    let (mut lit, mut seen, mut under, mut least) = (0, 0, 0, f32::INFINITY);
    for k in 0..9 {
        // (some five kilometres across from each place, as fine as the clouds' edges)
        let at = [(k % 3) as f64 * 15_000.0 - 15_000.0, 0.0, (k / 3) as f64 * 15_000.0 - 15_000.0];
        l.s.set_camera(&look(add(at, mul(sun, 60_000.0)), mul(sun, -1.0), 5.0, 1.0));
        a.clouds = Some(c);
        l.air(t, &a)?;
        let covered = many(&mut l, t, 12, "the clouds from the sun")?;
        a.clouds = Some(only);
        l.air(t, &a)?;
        let clouds = many(&mut l, t, 12, "the clouds without their shadows")?;
        let bright = clouds.px.chunks_exact(4).map(|p| p[1]).fold(0.0f32, f32::max);
        least = least.min(bright);
        for (a, b) in clouds.px.chunks_exact(4).zip(covered.px.chunks_exact(4)) {
            seen += (b[1] < 0.6 * bright && a[1] > 0.9 * bright) as u32;
            lit += (a[1] > 0.9 * bright) as u32;
            under += (a[1] < 0.5 * bright) as u32;
        }
    }
    t.ok(least > 0.1 && lit > 20_000 && under > 20_000 && (seen as f64) < 0.10 * lit as f64, &format!("seen from the sun the clouds hide their own shadows: {under} pixels under clouds, of {lit} of open land {seen} lie in a shadow no cloud covers"));
    // ---- a plate before the clouds is as without them, one behind them is covered; through a cloud all is white, then clear again
    a.clouds = Some(heap(1.0));
    let day = bare(0.0).clouds;
    l.s.set_camera(&look([0.0, 100.0, 0.0], [0.0, 1.0, 0.0], 40.0, 1.0));
    let black = t.res(l.r.add_material(&matte(0.0)), "material")?;
    let shine = t.res(l.r.add_material(&matte(0.5)), "material")?;
    let facing = |y: f64, half: f32| Transform { pos: [0.0, y, 0.0], rot: quat([1.0, 0.0, 0.0], PI * 0.5), scale: [half, half, 1.0] };
    let near = t.res(l.s.add(Instance { mesh, material: shine, transform: facing(600.0, 60.0) }), "add")?;
    let _far = t.res(l.s.add(Instance { mesh, material: black, transform: facing(9000.0, 9000.0) }), "add")?;
    l.air(t, &a)?;
    let with = many(&mut l, t, 6, "a plate before clouds")?.at(N / 2, N / 2);
    a.clouds = day;
    l.air(t, &a)?;
    let without = l.pic(t, "a plate without clouds")?;
    let (own, black_there) = (without.at(N / 2, N / 2), without.at(4, 4));
    a.clouds = Some(heap(1.0));
    l.air(t, &a)?;
    let there = many(&mut l, t, 6, "a plate behind clouds")?.at(4, 4);
    t.ok((with[1] - own[1]).abs() < 1e-3 && black_there[1] < 1e-3 && there[1] > 0.015, &format!("a plate before the clouds is as it is without them ({:.4}, {:.4}), a black one behind them is not black any more ({:.4}, {:.4})", with[1], own[1], black_there[1], there[1]));
    t.res(l.s.remove(near), "remove")?;
    // ---- (2026-12-25) a dark wall near by before a sky of single clouds, frame after frame: their edges are the hard part, where the image takes a little
    // of its neighbours' light (bright streaks over houses and trees, along the clouds' flat undersides)
    let mut l = Lab::new(t, dev, 2 * N, 2 * N)?;
    let mut a = bare(2.0e-5);
    l.sun(dir(20.0, 180.0));
    let mesh = t.res(l.r.add_mesh(&plate().data()), "mesh")?;
    let black = t.res(l.r.add_material(&matte(0.0)), "material")?;
    let wall = t.res(l.s.add(Instance { mesh, material: black, transform: Transform { pos: [0.0, 0.0, -50.0], rot: quat([1.0, 0.0, 0.0], 0.0), scale: [90.0, 90.0, 1.0] } }), "add")?;
    l.s.set_camera(&look([0.0, 2.0, 0.0], norm([0.0, 0.12, -1.0]), 50.0, 1.0));
    l.air(t, &a)?;
    let without = l.pic(t, "a wall under a clear sky")?;
    a.clouds = Some(heap(0.4));
    l.air(t, &a)?;
    let with = many(&mut l, t, 24, "a wall before clouds")?;
    let apart: Vec<f32> = with.px.chunks_exact(4).zip(without.px.chunks_exact(4)).map(|(a, b)| (a[1] - b[1]).abs()).collect();
    t.res(l.s.remove(wall), "remove")?;
    let sky = many(&mut l, t, 24, "the clouds behind the wall")?;
    let bright = sky.px.chunks_exact(4).map(|p| p[1]).fold(0.0f32, f32::max);
    let (most, many_apart) = (apart.iter().copied().fold(0.0f32, f32::max), apart.iter().filter(|d| **d > 1e-3 * bright).count());
    t.ok(bright > 0.1 && many_apart == 0, &format!("a wall 50 m away before single clouds is as under a clear sky: at most {most:.5} apart where the clouds have up to {bright:.2}; {many_apart} pixels of {} show some of a cloud", apart.len()));
    // ---- a flight straight up through a closed sheet: below dull, inside even, above blue: no value that is no light
    let mut l = Lab::new(t, dev, N, N)?;
    let mut a = bare(2.0e-5);
    a.clouds = Some(heap(1.0));
    l.sun(dir(45.0, 20.0));
    l.air(t, &a)?;
    let (mut bad, mut even, mut clear) = (0, 1.0f64, 1.0f64);
    for k in 0..60 {
        let y = 900.0 + 45.0 * k as f64;
        l.s.set_camera(&look([0.0, y, 0.0], norm([1.0, 0.35, 0.2]), 60.0, 1.0));
        let p = l.pic(t, "through a cloud")?;
        bad += p.bad();
        let v: Vec<f64> = p.px.chunks_exact(4).map(|c| c[1] as f64).collect();
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        let dev = cpu::sqrt(v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / v.len() as f64) / mean;
        if (1350.0..1700.0).contains(&y) {
            even = even.min(dev);
        }
        if y > 3400.0 {
            // (blue: much less red than blue; the upper half of the picture, below it the sheet reaches to the horizon)
            let up = &p.px[..p.px.len() / 2];
            let (r, b) = (up.chunks_exact(4).map(|c| c[0] as f64).sum::<f64>(), up.chunks_exact(4).map(|c| c[2] as f64).sum::<f64>());
            clear = clear.min(r / b);
        }
    }
    t.ok(bad == 0 && even < 0.08 && clear < 0.8, &format!("up through a sheet of clouds: {bad} values that are no light, within it as even as {:.1} %, above it the sky is blue (red {clear:.2} of the blue)", 100.0 * even));
    // ---- calm: the mean over time stands still, and no single frame is far from it
    a.clouds = Some(heap(0.35));
    l.air(t, &a)?;
    l.s.set_camera(&look([0.0, 3000.0, 0.0], norm([1.0, -0.15, 0.3]), 60.0, 1.0));
    let first = l.pic(t, "the first frame")?;
    let one = many(&mut l, t, 40, "calm clouds")?;
    let next = l.pic(t, "the frame after")?;
    let apart = |a: &Pic, b: &Pic| {
        let mut d: Vec<f32> = a.px.iter().zip(&b.px).map(|(x, y)| (x - y).abs() / (0.05 + x.abs())).collect();
        d.sort_unstable_by(f32::total_cmp);
        // (all but one value in five hundred)
        (d[d.len() - 1 - d.len() / 500], d.iter().map(|v| *v as f64).sum::<f64>() / d.len() as f64)
    };
    let (m, n) = (apart(&one, &next), apart(&one, &first));
    t.ok(m.0 < 0.08 && m.1 < 0.005 && n.1 < 0.05, &format!("from frame to frame all but one in five hundred of the clouds' pixels change by at most {:.1} %, in the mean {:.2} %; the very first frame lies {:.1} % from the mean over time", 100.0 * m.0, 100.0 * m.1, 100.0 * n.1));
    // ---- another origin, the same clouds; every height of sun and eye
    let far = [40_000.0, 0.0, -70_000.0];
    if let Some(b) = a.clouds.as_mut().and_then(|c| c.body.as_mut()) {
        (b.veil, b.rain) = (0.6, 1.0);
    }
    let mut shots = Vec::new();
    for o in [far, add(far, [512.0, 0.0, -1024.0])] {
        l.s.set_origin(o);
        t.res(l.s.set_air(None), "set_air")?;
        l.air(t, &a)?;
        l.s.set_camera(&look(add(far, [0.0, 800.0, 0.0]), norm([1.0, 0.1, 0.3]), 60.0, 1.0));
        shots.push(many(&mut l, t, 8, "far out")?);
    }
    let d = apart(&shots[0], &shots[1]);
    t.ok(d.1 < 0.004, &format!("80 km out the same clouds from two origins: {:.2} % apart in the mean, all but one in five hundred at most {:.1} %", 100.0 * d.1, 100.0 * d.0));
    l.s.set_origin([0.0; 3]);
    let (mut bad, mut n) = (0, 0);
    for e in -6..=9 {
        l.sun(dir(10.0 * e as f64, 30.0));
        body(&mut a, &|b| (b.veil, b.rain) = (0.5, 1.0));
        (a.stars, a.moon) = (0.05, 1.0);
        l.air(t, &a)?;
        for (k, h) in [0.0, 2.0, 1300.0, 1900.0, 2600.0, 5000.0, 9000.0, 90_000.0].into_iter().enumerate() {
            l.s.set_camera(&look([0.0, h, 8.0], norm([0.3, [0.2, -0.3, 0.0, 1.0][k % 4], -1.0]), 70.0, 1.0));
            bad += l.pic(t, "any sun, any height")?.bad();
            n += 1;
        }
    }
    t.ok(bad == 0, &format!("{n} pictures of clouds with a body from 0 to 90 km up under suns from -60 to 90 degrees: {bad} values that are no light"));
    l.sun(dir(35.0, 30.0));
    l.s.set_camera(&look([0.0, 900.0, 0.0], norm([1.0, 0.12, 0.3]), 60.0, 1.0));
    Some(many(&mut l, t, 8, "for the other level")?.px)
}

/// the small scene of `whole`: land, houses into the distance, a pane
fn street(t: &mut T, l: &mut Lab, at: V) -> Option<()> {
    let cube = t.res(l.r.add_mesh(&cube().data()), "mesh")?;
    let mut mats = Vec::new();
    for c in [[0.35, 0.38, 0.30], [0.8, 0.75, 0.65], [0.6, 0.2, 0.15]] {
        mats.push(t.res(l.r.add_material(&Material::color(c[0], c[1], c[2])), "material")?);
    }
    let mut g = MaterialDesc::new(Material::color(0.3, 0.5, 0.7));
    g.material.base_color[3] = 0.5;
    g.blend = true;
    mats.push(t.res(l.r.add_material_desc(&g), "material")?);
    let mut put = |p: V, h: [f32; 3], m: usize| l.s.add(Instance { mesh: cube, material: mats[m], transform: Transform { pos: add(at, p), rot: [0.0, 0.0, 0.0, 1.0], scale: h } });
    t.res(put([0.0, -1.0, 0.0], [3000.0, 1.0, 3000.0], 0), "add")?;
    for k in 0..12 {
        let k = k as f64;
        t.res(put([-9.0 - k, 4.0 + 0.5 * k, -12.0 * k * (1.0 + 0.4 * k)], [3.0, 4.0 + 0.5 * k as f32, 4.0], 1 + (k as usize) % 2), "add")?;
        t.res(put([12.0 + 3.0 * k, 3.0, -15.0 * k * (1.0 + 0.5 * k)], [2.0, 3.0, 3.0], 1 + (k as usize + 1) % 2), "add")?;
    }
    t.res(put([2.0, 1.5, -18.0], [2.5, 1.5, 0.1], 3), "add")?;
    Some(())
}

/// everything an air can have
fn full() -> Air {
    let mut a = Air::new([4.2, 4.2, 4.4]);
    a.haze = 1.5e-4;
    a.fog = Some(Fog::new(400.0, 0.0, 6.0));
    a.clouds = Some(Clouds::new(0.4));
    a
}

fn whole(t: &mut T, dev: &Device) -> Option<Vec<f32>> {
    let aspect = 160.0 / 90.0;
    let day = Sun { direction: dir(25.0, -60.0), color: [3.2, 3.0, 2.7], ambient: [0.25, 0.28, 0.35] };
    let cam = look([0.0, 2.0, 8.0], norm([0.05, 0.08, -1.0]), 60.0, aspect);
    let mut l = Lab::new(t, dev, 160, 90)?;
    street(t, &mut l, [0.0; 3])?;
    l.s.set_sun(&day);
    t.res(l.s.set_shadows(Some(&render3d::Shadows::BASIS)), "set_shadows")?;
    l.s.set_camera(&cam);
    let before = l.pic(t, "without air")?;
    // with it, without and with ambient occlusion (the two ways the pass goes), then off again
    let t0 = plat::time_us();
    l.air(t, &full())?;
    let blended = l.pic(t, "with air")?;
    out(&format!("  the first picture with air: {:.0} ms (its tables, the noise, the pipelines)", (plat::time_us() - t0) as f64 / 1000.0));
    let mut ao = Ao::new(1.0);
    ao.strength = 0.0;
    t.res(l.s.set_ao(Some(&ao)), "set_ao")?;
    let composed = l.pic(t, "with air and occlusion")?;
    let most = blended.px.iter().zip(&composed.px).map(|(a, b)| (a - b).abs() / (0.1 + a.abs())).fold(0.0f32, f32::max);
    t.ok(most < 0.03, &format!("the air over the image (one alpha) and in the composition (each colour): at most {:.2} % apart", 100.0 * most));
    t.res(l.s.set_ao(None), "set_ao")?;
    t.res(l.s.set_air(None), "set_air")?;
    let after = l.pic(t, "without air again")?;
    t.ok(before.px == after.px, "switched off again: the picture from before, byte for byte");
    // every height of sun and eye
    t.res(l.s.set_ao(Some(&Ao::new(1.0))), "set_ao")?;
    let (mut bad, mut n) = (0, 0);
    for e in -24..=18 {
        l.s.set_sun(&Sun { direction: dir(5.0 * e as f64, 30.0), ..day });
        let mut a = full();
        a.haze = [0.0, 4.0e-6, 1.0e-3][(e + 24) as usize % 3];
        l.air(t, &a)?;
        for (k, h) in [0.0, 0.01, 2.0, 600.0, 1100.0, 5000.0, 90_000.0, 200_000.0].into_iter().enumerate() {
            l.s.set_camera(&look([0.0, h, 8.0], norm([0.3, [0.2, -0.3][k % 2], -1.0]), 70.0, aspect));
            let b = l.pic(t, "any sun, any height")?.bad();
            if b > 0 {
                out(&format!("  the sun {} degrees up, {h} m: {b}", 5 * e));
            }
            bad += b;
            n += 1;
        }
    }
    t.ok(bad == 0, &format!("{n} pictures from 0 to 200 km up under suns from -120 to 90 degrees: {bad} values that are no light"));
    l.s.set_sun(&day);
    l.air(t, &full())?;
    l.s.set_camera(&Camera::ortho_at([0.0, 60.0, 60.0], [0.0, 0.0, -20.0], [0.0, 1.0, 0.0], 60.0, aspect, 0.1, 500.0));
    let bad = l.pic(t, "an orthographic view")?.bad();
    t.ok(bad == 0, "an orthographic view through the air: all values finite");
    // the same world from two origins, far out
    let far = [1.0e6, 0.0, -2.0e6];
    let mut l = Lab::new(t, dev, 160, 90)?;
    street(t, &mut l, far)?;
    l.s.set_sun(&day);
    t.res(l.s.set_shadows(Some(&render3d::Shadows::BASIS)), "set_shadows")?;
    t.res(l.s.set_ao(Some(&Ao::new(1.0))), "set_ao")?;
    l.air(t, &full())?;
    l.s.set_camera(&Camera { eye: add(cam.eye, far), ..cam });
    l.s.set_origin(far);
    let a = l.pic(t, "far out")?;
    l.s.set_origin(add(far, [300.0, 12.0, -170.0]));
    let b = l.pic(t, "far out, another origin")?;
    let (mut n, mut most) = (0, 0.0f32);
    for (x, y) in a.px.iter().zip(&b.px) {
        let d = (x - y).abs();
        most = most.max(d);
        n += (d > 0.01) as u32;
    }
    t.ok(n <= 30, &format!("2200 km out the same picture from two origins: {n} values more than 0.01 apart, the largest difference {most:.4}"));
    Some(a.px)
}

fn refused(t: &mut T) {
    let bad = |f: &dyn Fn(&mut Air)| {
        let mut a = full();
        f(&mut a);
        matches!(AirModel::new(&a), Err(GpuError::Invalid(_)))
    };
    let all = [bad(&|a| a.haze = f32::NAN), bad(&|a| a.haze = 1.0), bad(&|a| a.haze_height = 0.0), bad(&|a| a.haze_forward = 1.0), bad(&|a| a.sun[1] = -1.0), bad(&|a| a.disc = 1.0),
               bad(&|a| a.fog_steps = 1000), bad(&|a| if let Some(f) = &mut a.fog { f.height = 0.0 }), bad(&|a| if let Some(f) = &mut a.fog { f.banks = 2.0 }),
               bad(&|a| if let Some(c) = &mut a.clouds { c.cover = 1.5 }), bad(&|a| if let Some(c) = &mut a.clouds { c.size = f32::INFINITY }),
               bad(&|a| body(a, &|b| b.veil = 1.5)), bad(&|a| body(a, &|b| b.dense = f32::NAN)), bad(&|a| body(a, &|b| b.tile = 0.0)), bad(&|a| a.moon = 2.0), bad(&|a| a.stars = -1.0)];
    t.ok(all.iter().all(|v| *v), &format!("values out of range are refused: {} of {}", all.iter().filter(|v| **v).count(), all.len()));
}
