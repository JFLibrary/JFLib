// air -- (engine wave 1) the air over a scene: sky, light, haze, fog, clouds (air.wgsl, air_over.wgsl, air_cloud.wgsl; docs/RENDER3D.md
// "Luft").  One model on the CPU and the GPU: an atmosphere of molecules (Rayleigh), haze (Mie) and ozone over a round earth, lit by
// the sun, after Hillaire 2020 ("A Scalable and Production Ready Sky and Atmosphere Rendering Technique") with the tables of Bruneton
// and Neyret 2008 ("Precomputed Atmospheric Scattering").
//
//   Air            what a scene chooses (Scene::set_air): the sun above the atmosphere, the haze, Fog, Clouds, what it may cost
//   AirModel       the air's own tables on the CPU in f64: how much light comes through to the atmosphere's edge (by height and
//                  direction) and the light scattered more than once (by height and the sun's height).  They know neither the sun's
//                  place nor the camera's, so they are worked out once for an air (some 60 ms); the sky's radiance in any direction
//   AirLight       what follows for a place of the sun: the sun's light on the ground, the sky light (SkyLight), an exposure
//
// The GPU gets the two tables as textures and works out a third itself (fs_sky: the sky around the camera by height and azimuth, the
// part scattered by haze apart, so that its sharp phase function is applied per pixel), again when the sun, the light or the camera's
// height changed.  Everything per pixel is one pass over the scene's image after the ambient occlusion (air.wgsl): where nothing was
// drawn the sky, the sun's disc and the clouds; on what was drawn the air between it and the eye, in closed form (near the ground the
// densities are exponentials of the height), and the fog.  Blended instances and particles take the same with air_over (air_over.wgsl).

use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;

use gpu::*;

use crate::air_body::{self, CloudBody, MapKey};
use crate::env::to_half;
use crate::look::SkyLight;
use crate::math::{self, V3};
use crate::quality::GpuClass;
use crate::{Renderer, Scene};

// ---------------------------------------------------------------- the settings

/// (engine wave 1) the air over a scene (Scene::set_air): the sky, the sun's disc, haze on everything far, with `fog` and
/// `clouds` more.  Light in the units of Sun::color, lengths in metres.  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Air {
    /// the sun's illuminance per channel above the atmosphere; what reaches the ground follows (Scene::air_light)
    pub sun: [f32; 3],
    /// the sun's disc as it is drawn, its angle across in radians (the real one 0.0093; 0: none), and its radiance as a multiple of
    /// what a white surface facing the sun shows (the real one some 46 000; a picture's bloom wants less)
    pub disc: f32,
    pub disc_light: f32,
    /// world y of the land the atmosphere stands on
    pub ground: f64,
    /// what the land throws back (its mean colour, linear): it lights the sky from below and is the land beyond what is drawn
    pub land: [f32; 3],
    /// the molecules' scattering against the earth's (1)
    pub rayleigh: f32,
    /// how fast the haze at the ground takes away what one sees, 1/m (3.9 / the distance one can see: 4e-6 the clearest air, 1e-4 a
    /// summer's day, 8e-4 hazy), and the height over which it thins to 1/e.  (The haze throws most of the light on forward, where it is
    /// as good as not scattered: its extinction proper, which the sun's disc suffers, is larger, see AirModel)
    pub haze: f32,
    pub haze_height: f32,
    /// its colour: how much of red, green and blue it takes and scatters against that (fine summer haze is bluish)
    pub haze_tint: [f32; 3],
    /// the share of the light it meets that the haze scatters (the rest it swallows), how much of that goes forward (0 ..= 0.95)
    pub haze_albedo: f32,
    pub haze_forward: f32,
    /// the ozone against the earth's (1): the blue of the twilight's zenith
    pub ozone: f32,
    /// the light scattered more than once (1; 0: single scattering alone, for comparisons)
    pub multiple: f32,
    pub fog: Option<Fog>,
    pub clouds: Option<Clouds>,
    /// what it may cost (Air::for_class): steps through the clouds (0: none are drawn) and through the fog (0: in one step, without
    /// its banks), steps of the sun's shafts through it (the cascades' shadow map; 0: none)
    pub cloud_steps: u32,
    pub fog_steps: u32,
    pub shafts: bool,
    /// (GAME2, the region) a night: how bright its stars are (0: none), and 0 ..= 1 how much the sun is a moon (its disc's face)
    pub stars: f32,
    pub moon: f32,
}

impl Air {
    /// a summer's day's air under a sun of this illuminance above the atmosphere: no fog, no clouds, the costs of GpuClass::High
    pub const fn new(sun: [f32; 3]) -> Air {
        Air { sun, disc: 0.0093, disc_light: 120.0, ground: 0.0, land: [0.10, 0.12, 0.06], rayleigh: 1.0, haze: 4.0e-5, haze_height: 1200.0, haze_tint: [0.8, 1.0, 1.25], haze_albedo: 0.92,
              haze_forward: 0.76, ozone: 1.0, multiple: 1.0, fog: None, clouds: None, cloud_steps: 8, fog_steps: 6, shafts: true, stars: 0.0, moon: 0.0 }
    }

    /// what a GPU of this class affords: High the clouds in 8 steps, the fog in 6 with the sun's shafts; Medium 6 and 4 without
    /// them; Low 3, the fog in one step; Software neither clouds nor banks of fog
    pub const fn for_class(self, class: GpuClass) -> Air {
        let (cloud_steps, fog_steps, shafts) = match class {
            GpuClass::High => (8, 6, true),
            GpuClass::Medium => (6, 4, false),
            GpuClass::Low => (3, 0, false),
            GpuClass::Software => (0, 0, false),
        };
        Air { cloud_steps, fog_steps, shafts, ..self }
    }

    fn check(&self) -> Result<()> {
        let pos = |v: f32| v.is_finite() && v >= 0.0;
        let colours = self.sun.iter().chain(self.land.iter()).chain(self.haze_tint.iter()).all(|v| pos(*v) && *v < 1.0e6) && self.haze_tint.iter().all(|v| *v <= 4.0);
        let fine = colours && pos(self.disc) && self.disc < 0.5 && pos(self.disc_light) && self.ground.is_finite() && pos(self.rayleigh) && self.rayleigh <= 100.0 && pos(self.haze)
            && self.haze <= 0.05 && self.haze_height.is_finite() && self.haze_height >= 10.0 && self.haze_height <= 20_000.0 && (0.0..=1.0).contains(&self.haze_albedo)
            && (0.0..=0.95).contains(&self.haze_forward) && pos(self.ozone) && self.ozone <= 100.0 && (0.0..=1.0).contains(&self.multiple) && self.cloud_steps <= 64 && self.fog_steps <= 64
            && pos(self.stars) && self.stars <= 1.0e6 && (0.0..=1.0).contains(&self.moon);
        if !fine {
            return Err(GpuError::Invalid("Air: finite values, not negative; disc below 0.5, haze at most 0.05, haze_height 10 ..= 20000, haze_forward 0 ..= 0.95, haze_tint at most 4, at most 64 steps"));
        }
        if let Some(f) = &self.fog {
            f.check()?;
        }
        match &self.clouds {
            Some(c) => c.check(),
            None => Ok(()),
        }
    }
}

/// (engine wave 1) fog that lies on the land (Air::fog): thickest low down, thinning with the height, in banks that drift with the
/// wind (Scene::set_wind), lit by the sun and the sky.  Made with `new` and changed field by field
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Fog {
    /// its extinction at `base`, 1/m (3.9 / the distance one can see in it)
    pub density: f32,
    /// the world y where it has that density, the height over which it thins to 1/e (below `base` it grows no further than twice)
    pub base: f64,
    pub height: f32,
    /// 0 ..= 1: how much thicker and thinner its banks are than their mean, and how wide a bank is (m)
    pub banks: f32,
    pub size: f32,
    /// how much of the sun's light it throws forward (0 ..= 0.95): it shines towards the sun
    pub forward: f32,
    /// how bright it is against a fog in the same light
    pub light: f32,
    /// where it lies: everywhere, or along a line only (a river, a hollow)
    pub along: Option<FogBand>,
}

/// (engine wave 1) the line a fog lies along (Fog::along): between two places (world x, z), as wide to either side (m; from half of that
/// on it thins out)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogBand {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub width: f32,
}

impl Fog {
    /// fog one sees `sight` metres in at the height `base`, thinning over `height` metres
    pub fn new(sight: f32, base: f64, height: f32) -> Fog {
        Fog { density: 3.9 / sight, base, height, banks: 0.6, size: 90.0, forward: 0.6, light: 1.0, along: None }
    }

    fn check(&self) -> Result<()> {
        let fine = self.density.is_finite() && (0.0..=10.0).contains(&self.density) && self.base.is_finite() && self.height.is_finite() && self.height >= 0.1 && self.height <= 5000.0
            && (0.0..=1.0).contains(&self.banks) && self.size.is_finite() && self.size >= 1.0 && (0.0..=0.95).contains(&self.forward) && self.light.is_finite()
            && (0.0..=100.0).contains(&self.light) && self.along.is_none_or(|l| l.a.iter().chain(l.b.iter()).all(|v| v.is_finite()) && l.width.is_finite() && l.width > 0.0);
        if fine { Ok(()) } else { Err(GpuError::Invalid("Fog: density 0 ..= 10, height 0.1 ..= 5000, banks 0 ..= 1, size at least 1, forward 0 ..= 0.95")) }
    }
}

/// (engine wave 1) a layer of fair-weather clouds (Air::clouds) with their shadows on the land, drifting with the wind.  Made with
/// `new` and changed field by field
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Clouds {
    /// 0 ..= 1: the share of the sky they cover
    pub cover: f32,
    /// their flat undersides above Air::ground, how far the largest rise above them (m)
    pub height: f32,
    pub thickness: f32,
    /// how wide a cloud is (m), how sharp its edge (0 ..= 1)
    pub size: f32,
    pub sharpness: f32,
    /// 0 ..= 1: how much of the sun their shadows take from the land
    pub shadow: f32,
    /// how bright they are in the sun and the sky against a white surface in the same light
    pub light: f32,
    /// how much faster than the wind at the ground they drift
    pub drift: f32,
    /// (GAME2, the region) clouds with a body, seen from all sides and flown through; None: a plain layer that stays above the eye
    pub body: Option<CloudBody>,
}

impl Clouds {
    /// this share of the sky covered by clouds 700 m wide, 1100 m up
    pub const fn new(cover: f32) -> Clouds {
        Clouds { cover, height: 1100.0, thickness: 420.0, size: 700.0, sharpness: 0.6, shadow: 0.6, light: 1.0, drift: 2.0, body: None }
    }

    fn check(&self) -> Result<()> {
        let fine = (0.0..=1.0).contains(&self.cover) && self.height.is_finite() && (50.0..=20_000.0).contains(&self.height) && self.thickness.is_finite()
            && (1.0..=10_000.0).contains(&self.thickness) && self.size.is_finite() && (10.0..=100_000.0).contains(&self.size) && (0.0..=1.0).contains(&self.sharpness)
            && (0.0..=1.0).contains(&self.shadow) && self.light.is_finite() && (0.0..=100.0).contains(&self.light) && self.drift.is_finite() && self.drift.abs() <= 100.0
            && self.body.is_none_or(|b| b.fine());
        if fine { Ok(()) } else { Err(GpuError::Invalid("Clouds: cover, sharpness, shadow 0 ..= 1, height 50 ..= 20000, thickness 1 ..= 10000, size 10 ..= 100000")) }
    }
}

/// (engine wave 1) what follows from the air for a place of the sun (AirModel::light, Scene::air_light)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct AirLight {
    /// the sun's illuminance at the ground (Sun::color; 0 once it has set)
    pub sun: [f32; 3],
    /// the sky's light (Scene::set_sky_light): up, down and the walls towards and away from the sun get what the sky gives them
    pub sky: SkyLight,
    /// an exposure (Scene::set_exposure) that shows a white wall in the sun as 1 by day and keeps the dusk darker than the day, but
    /// not black
    pub exposure: f32,
}

// ---------------------------------------------------------------- the model (lengths in km, f64)

/// the earth's radius and the atmosphere's edge above it (km)
const RG: f64 = 6360.0;
const TOP: f64 = 100.0;
/// the edge's and the ground's geometry: sqrt(Rt^2 - Rg^2)
const RIM2: f64 = TOP * (2.0 * RG + TOP);
/// Rayleigh's scattering at the ground for red, green, blue (1/km) and its scale height (km); ozone's absorption at its densest, its
/// layer's middle and half width (km): the values of Hillaire 2020, table 1, but for the ozone's absorption.  There it is that of three
/// wavelengths (0.650, 1.881, 0.085 e-3 at 680, 550 and 440 nm) and turns every dusk purple: ozone takes most about 600 nm, where
/// sRGB's red has its weight and 680 nm does not see it.  Here it is weighed over the three primaries
const RAYLEIGH: V3 = [5.802e-3, 13.558e-3, 33.1e-3];
const RAYLEIGH_H: f64 = 8.0;
const OZONE: V3 = [2.3e-3, 1.75e-3, 0.2e-3];
const OZONE_MID: f64 = 25.0;
const OZONE_HALF: f64 = 15.0;
/// the sun's disc for the light at sunset, radians from its middle
const SUN_R: f64 = 0.00465;

/// the tables' sizes: transmittance (directions, heights), multiple scattering (the sun's height, height)
pub(crate) const TW: usize = 128;
pub(crate) const TH: usize = 40;
pub(crate) const MW: usize = 28;
pub(crate) const MH: usize = 16;

/// e^x for x in -700 ..= 700 in some ten multiplications (math::exp sums a series of divisions: the tables take a million)
fn ex(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    let k = math::floor(x * core::f64::consts::LOG2_E + 0.5);
    let r = x - k * core::f64::consts::LN_2;
    let p = 1.0 + r * (1.0 + r * (0.5 + r * (1.0 / 6.0 + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r * (1.0 / 5040.0 + r * (1.0 / 40320.0 + r / 362880.0))))))));
    p * f64::from_bits(((k as i64 + 1023) as u64) << 52)
}

/// the square root by Newton's steps for its reciprocal (math::sqrt divides six times)
fn root(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits(0x5FE6_EB50_C7B5_37A9 - (x.to_bits() >> 1));
    for _ in 0..4 {
        y *= 1.5 - 0.5 * x * y * y;
    }
    x * y
}

fn mul3(a: V3, b: V3) -> V3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// the luminance of a linear colour
fn luma(c: V3) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// the phase functions, per steradian: Rayleigh's, and for haze Cornette and Shanks' (1992) of forward share g
fn phase_ray(nu: f64) -> f64 {
    3.0 / (16.0 * PI) * (1.0 + nu * nu)
}

fn phase_mie(nu: f64, g: f64) -> f64 {
    let g2 = g * g;
    let d = 1.0 + g2 - 2.0 * g * nu;
    3.0 / (8.0 * PI) * (1.0 - g2) * (1.0 + nu * nu) / ((2.0 + g2) * d * root(d))
}

/// what the tables depend on
#[derive(Clone, Copy, Debug, PartialEq)]
struct Medium {
    rayleigh: V3,
    /// the haze's scattering and extinction at the ground (1/km), its scale height (km); ((Joseph, Wiscombe and Weinman 1976, "The
    /// Delta-Eddington Approximation") the light in the narrow peak of its phase function counted as not scattered: the share g^2 of it)
    mie_s: f64,
    mie_t: f64,
    mie_h: f64,
    tint: V3,
    /// its scattering and its extinction with the peak, against mie_s and mie_t: what single scattering and the sun's disc take; the
    /// forward share of the rest of the phase function
    peak: f64,
    full: f64,
    rest: f64,
    /// the light scattered more than once is not quite even: it keeps 1 + lean cos(angle to the sun) of where it came from, the more
    /// of it haze scattered (fitted to light paths followed at random: apps/render3dtest airtest.rs)
    lean: f64,
    ozone: V3,
    land: V3,
    multiple: f64,
}

impl Medium {
    fn of(a: &Air) -> Medium {
        let t = a.haze as f64 * 1000.0;
        let (w, g) = (a.haze_albedo as f64, a.haze_forward as f64);
        // (the peak's light comes back only as light scattered more than once: without that, the haze is taken as it is)
        let f = g * g * a.multiple as f64;
        let full = 1.0 / (1.0 - w * f);
        let rest = (g - f) / (1.0 - f);
        let (deep, clear) = (t * a.haze_height as f64 / 1000.0, RAYLEIGH[1] * RAYLEIGH_H * a.rayleigh as f64);
        Medium { rayleigh: math::mul(RAYLEIGH, a.rayleigh as f64), mie_s: t * full * w * (1.0 - f), mie_t: t, mie_h: a.haze_height as f64 / 1000.0, tint: a.haze_tint.map(|v| v as f64), peak: 1.0 / (1.0 - f), full, rest, lean: 0.9 * rest * deep / (deep + clear).max(1e-9), ozone: math::mul(OZONE, a.ozone as f64),
                 land: a.land.map(|v| v as f64), multiple: a.multiple as f64 }
    }

    /// the densities of molecules and haze at a height, against the ground's, and ozone's against its densest
    fn density(&self, h: f64) -> V3 {
        [ex(-h / RAYLEIGH_H), ex(-h / self.mie_h), (1.0 - (h - OZONE_MID).abs() / OZONE_HALF).max(0.0)]
    }

    /// the extinction for densities (1/km)
    fn extinction(&self, d: V3) -> V3 {
        core::array::from_fn(|k| self.rayleigh[k] * d[0] + self.mie_t * self.tint[k] * d[1] + self.ozone[k] * d[2])
    }
}

/// the height (km) of the point s km along a ray from height h whose cosine to the zenith is mu (from the differences of the squares
/// of the radii, so that metres count beside 6360 km)
fn height_at(h: f64, mu: f64, s: f64) -> f64 {
    let q = h * (2.0 * RG + h) + s * (s + 2.0 * (RG + h) * mu);
    q / (RG + root((RG * RG + q).max(0.0)))
}

/// how far a ray goes to the atmosphere's edge; to the ground, if it meets it
fn to_top(h: f64, mu: f64) -> f64 {
    let b = (RG + h) * mu;
    let c = RIM2 - h * (2.0 * RG + h);
    // (the form without a difference of near values, on either side)
    let d = root(b * b + c);
    if b > 0.0 { c / (d + b) } else { d - b }
}

fn to_ground(h: f64, mu: f64) -> Option<f64> {
    if mu >= 0.0 {
        return None;
    }
    let b = -(RG + h) * mu;
    let c = h * (2.0 * RG + h);
    let d = b * b - c;
    if d < 0.0 { None } else { Some(c / (b + root(d))) }
}

/// (engine wave 1) the air's tables (see the head of this file) and what is read from them: made by Scene::set_air, or alone for tools,
/// tests and lights worked out ahead.  In f64 from this crate's own functions: the same numbers everywhere.  The haze's scattering is
/// taken in two parts: the share g^2 that goes almost straight on counts as not scattered for the light's way through the air (so
/// Air::haze is what takes away the view), while the sun's disc and the glow around it lose by all of it
#[derive(Clone, Debug)]
pub struct AirModel {
    air: Air,
    m: Medium,
    trans: Arc<Vec<V3>>,
    multi: Arc<Vec<V3>>,
}

impl AirModel {
    /// the tables of an air (some 60 ms); Invalid for values out of range
    pub fn new(air: &Air) -> Result<AirModel> {
        air.check()?;
        let m = Medium::of(air);
        let mut s = AirModel { air: *air, m, trans: Arc::new(Vec::new()), multi: Arc::new(vec![[0.0; 3]; MW * MH]) };
        let mut trans = Vec::with_capacity(TW * TH);
        for j in 0..TH {
            let h = height_of(j as f64 / (TH - 1) as f64);
            for i in 0..TW {
                trans.push(s.through(h, cosine_of(h, i as f64 / (TW - 1) as f64), 1.0));
            }
        }
        s.trans = Arc::new(trans);
        if m.multiple > 0.0 {
            let dirs = sphere();
            let mut multi = vec![[0.0; 3]; MW * MH];
            for j in 0..MH {
                let v = j as f64 / (MH - 1) as f64;
                for i in 0..MW {
                    multi[j * MW + i] = s.scattered(TOP * v * v, sun_of(i as f64 / (MW - 1) as f64), &dirs);
                }
            }
            s.multi = Arc::new(multi);
        }
        Ok(s)
    }

    /// this model with other settings: the same tables when these do not depend on them (the sun, the fog, the clouds, the disc)
    pub fn with(&self, air: &Air) -> Result<AirModel> {
        air.check()?;
        if Medium::of(air) == self.m {
            return Ok(AirModel { air: *air, ..self.clone() });
        }
        AirModel::new(air)
    }

    /// the air it was made for
    pub fn air(&self) -> &Air {
        &self.air
    }

    /// the light that comes through from the atmosphere's edge to height h along the cosine mu, integrated (for the table); haze: how
    /// much of it (1, or Medium::full)
    fn through(&self, h: f64, mu: f64, haze: f64) -> V3 {
        const N: usize = 24;
        let mut od = [0.0; 3];
        // from the ray's lowest point outwards on either side (a ray down to a tangent point has its thickest air in its middle),
        // the steps growing with the square of the way
        let low = if mu < 0.0 { -(RG + h) * mu } else { 0.0 };
        let far = to_top(h, mu);
        for (from, to) in [(low, far), (low, 0.0)] {
            let len = to - from;
            if len.abs() < 1e-9 {
                continue;
            }
            for i in 0..N {
                let (a, b) = (i as f64 / N as f64, (i + 1) as f64 / N as f64);
                // (two points a step, Gauss and Legendre's)
                let (sa, sb) = (from + len * a * a, from + len * b * b);
                let (mid, half) = (0.5 * (sa + sb), 0.5 * (sb - sa));
                for x in [-0.577_350_269_189_625_8, 0.577_350_269_189_625_8] {
                    let d = self.m.density(height_at(h, mu, mid + half * x).max(0.0));
                    od = math::add(od, math::mul(d, half.abs()));
                }
            }
        }
        core::array::from_fn(|k| ex(-(self.m.rayleigh[k] * od[0] + self.m.mie_t * self.m.tint[k] * haze * od[1] + self.m.ozone[k] * od[2])))
    }

    /// the transmittance to the atmosphere's edge from the table (bilinear)
    pub(crate) fn trans_at(&self, h: f64, mu: f64) -> V3 {
        let h = h.clamp(0.0, TOP);
        let rho = root(h * (2.0 * RG + h));
        let rim = root(RIM2);
        let (lo, hi) = (TOP - h, rho + rim);
        let u = ((to_top(h, mu) - lo) / (hi - lo)).clamp(0.0, 1.0);
        bilinear(&self.trans, TW, TH, u, rho / rim)
    }

    /// the sun's light at height h against that above the atmosphere: through the air (what the haze throws straight on with it), and
    /// the share of its disc above the horizon
    pub(crate) fn sun_at(&self, h: f64, mu: f64) -> V3 {
        let h = h.max(0.0);
        let seen = sun_seen(h, mu);
        if seen <= 0.0 { [0.0; 3] } else { math::mul(self.trans_at(h, mu), seen) }
    }

    /// the same for the disc alone
    fn disc_at(&self, h: f64, mu: f64) -> V3 {
        let h = h.clamp(0.0, TOP);
        let seen = sun_seen(h, mu);
        if seen <= 0.0 { [0.0; 3] } else { math::mul(self.through(h, mu.max(-root(h * (2.0 * RG + h)) / (RG + h)), self.m.full), seen) }
    }

    /// the light scattered more than once at height h for a sun of cosine mu, against the sun's above the atmosphere: the radiance of a
    /// uniform light around the point (times the scattering)
    pub(crate) fn multi_at(&self, h: f64, mu: f64) -> V3 {
        let v = root((h / TOP).clamp(0.0, 1.0));
        bilinear(&self.multi, MW, MH, at_sun(mu), v)
    }

    /// (the table) Hillaire's second order and the sum of all those after it, each a share of the one before
    fn scattered(&self, h: f64, mus: f64, dirs: &[(V3, f64)]) -> V3 {
        const N: usize = 16;
        let sun = [root((1.0 - mus * mus).max(0.0)), mus, 0.0];
        let (mut second, mut share) = ([0.0; 3], [0.0; 3]);
        for &(d, w) in dirs {
            let hit = to_ground(h, d[1]);
            let far = hit.unwrap_or_else(|| to_top(h, d[1]));
            let nu = math::dot(d, sun);
            let mut t = [1.0; 3];
            for i in 0..N {
                let (a, b) = (i as f64 / N as f64, (i + 1) as f64 / N as f64);
                let (sa, sb) = (far * a * a, far * b * b);
                let s = 0.5 * (sa + sb);
                let hs = height_at(h, d[1], s).max(0.0);
                let den = self.m.density(hs);
                let ext = self.m.extinction(den);
                let mu = ((RG + h) * mus + s * nu) / (RG + hs);
                let lit = self.sun_at(hs, mu);
                for k in 0..3 {
                    let sca = self.m.rayleigh[k] * den[0] + self.m.mie_s * self.m.tint[k] * den[1];
                    let through = ex(-ext[k] * (sb - sa));
                    let part = if ext[k] > 1e-12 { (1.0 - through) / ext[k] } else { sb - sa };
                    second[k] += w * t[k] * sca * lit[k] / (4.0 * PI) * part;
                    share[k] += w * t[k] * sca * part;
                    t[k] *= through;
                }
            }
            if hit.is_some() {
                let mu = ((RG + h) * mus + far * nu) / RG;
                let lit = self.sun_at(0.0, mu);
                for k in 0..3 {
                    second[k] += w * t[k] * self.m.land[k] / PI * mu.max(0.0) * lit[k];
                }
            }
        }
        core::array::from_fn(|k| self.m.multiple * second[k] / (1.0 - share[k].min(0.999)))
    }

    /// the radiance of the sky seen from `height` metres above Air::ground along `dir` (y up) for a sun towards `sun`, in the units
    /// of Air::sun: what the GPU's table holds, without the disc, the fog and the clouds; `steps` along the ray (48 is plenty)
    pub fn radiance(&self, height: f64, dir: [f64; 3], sun: [f64; 3], steps: u32) -> [f64; 3] {
        let (d, s) = (math::norm(dir), math::norm(sun));
        let c = self.unit(height / 1000.0, d, s, self.slant(s[1]), steps);
        mul3(c, self.air.sun.map(|v| v as f64))
    }

    /// the sun's light over the height as exp(a + b x the molecules' density + c x the haze's), per colour: from its logarithm at
    /// three heights (the sun's cosine mu is the one at the ground: over some kilometres the zenith is the same)
    fn over_height(&self, mu: f64) -> [V3; 3] {
        let at = [0.0, 0.8 * self.m.mie_h, 2.5 * self.m.mie_h + 1.0];
        let dens = at.map(|h| self.m.density(h));
        let ln = at.map(|h| self.sun_at(h, mu).map(|v| math::ln(v.max(1e-9))));
        let (r1, m1, r2, m2) = (dens[1][0] - 1.0, dens[1][1] - 1.0, dens[2][0] - 1.0, dens[2][1] - 1.0);
        let det = r1 * m2 - r2 * m1;
        let ray: V3 = core::array::from_fn(|k| ((ln[1][k] - ln[0][k]) * m2 - (ln[2][k] - ln[0][k]) * m1) / det);
        let haze: V3 = core::array::from_fn(|k| (r1 * (ln[2][k] - ln[0][k]) - r2 * (ln[1][k] - ln[0][k])) / det);
        [core::array::from_fn(|k| ln[0][k] - ray[k] - haze[k]), ray, haze]
    }

    /// the haze's depth towards the sun at the ground, for a tint of 1 (it thins with the haze)
    fn slant(&self, mu: f64) -> f64 {
        (-self.over_height(mu)[2][0] / self.m.tint[0].max(1e-3)).max(0.0)
    }

    /// radiance for a sun of 1; slant: AirModel::slant.  (The haze's single scattering: the part of its phase function that is left
    /// without the peak, and the peak, which what the haze takes with its whole extinction weakens, Nakajima and Tanaka 1988)
    fn unit(&self, h: f64, d: V3, sun: V3, slant: f64, n: u32) -> V3 {
        let h = h.clamp(0.0, TOP);
        let hit = to_ground(h, d[1]);
        let far = hit.unwrap_or_else(|| to_top(h, d[1]));
        let nu = math::dot(d, sun);
        let (pr, rest, lean) = (phase_ray(nu), phase_mie(nu, self.m.rest), 1.0 + self.m.lean * nu);
        let sharp = (self.m.peak * phase_mie(nu, self.air.haze_forward as f64) - rest).max(0.0);
        let (mut l, mut t, mut seen) = ([0.0; 3], [1.0; 3], 0.0);
        for i in 0..n {
            let (a, b) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
            let (sa, sb) = (far * a * a, far * b * b);
            let s = 0.5 * (sa + sb);
            let hs = height_at(h, d[1], s).max(0.0);
            let den = self.m.density(hs);
            let ext = self.m.extinction(den);
            let mu = ((RG + h) * sun[1] + s * nu) / (RG + hs);
            let (lit, multi) = (self.sun_at(hs, mu), self.multi_at(hs, mu));
            let here = self.m.mie_t * den[1] * (sb - sa);
            let pm = rest + sharp * ex((1.0 - self.m.full) * (seen + 0.5 * here + slant * den[1]));
            seen += here;
            for k in 0..3 {
                let (r, m) = (self.m.rayleigh[k] * den[0], self.m.mie_s * self.m.tint[k] * den[1]);
                let through = ex(-ext[k] * (sb - sa));
                let part = if ext[k] > 1e-12 { (1.0 - through) / ext[k] } else { sb - sa };
                l[k] += t[k] * part * (lit[k] * (r * pr + m * pm) + multi[k] * lean * (r + m));
                t[k] *= through;
            }
        }
        if hit.is_some() {
            let land = self.land_light(sun[1]);
            l = math::add(l, mul3(t, mul3(land, self.m.land)));
        }
        l
    }

    /// what a white land shows under this sun (its radiance for a sun of 1): the sun's light, and about pi of the light scattered more
    /// than once and the molecules' blue from above
    fn land_light(&self, mus: f64) -> V3 {
        let (lit, multi) = (self.sun_at(0.0, mus), self.multi_at(0.0, mus));
        core::array::from_fn(|k| lit[k] * mus.max(0.0) / PI + multi[k])
    }

    /// the sun's illuminance `height` metres above Air::ground for a sun towards `sun`: what the air has left of Air::sun, 0 behind the
    /// horizon (its disc goes down over half a degree)
    pub fn sunlight(&self, height: f64, sun: [f64; 3]) -> [f64; 3] {
        mul3(self.disc_at(height / 1000.0, math::norm(sun)[1]), self.air.sun.map(|v| v as f64))
    }

    /// what follows from this air for a sun towards `sun` (any length), at the ground: 0.2 ms, so for a sun that moves when it has
    /// moved by a hundredth of a degree or so, not in every frame
    pub fn light(&self, sun: [f64; 3]) -> AirLight {
        let s = math::norm(sun);
        let e0 = self.air.sun.map(|v| v as f64);
        let eye = 0.002;
        let mut direct = mul3(self.disc_at(eye, s[1]), e0);
        // the sky's irradiance over pi on a surface facing up, on walls towards and away from the sun: rings of equal weight in the
        // height's sine, half the circle (the other is the same)
        const RINGS: usize = 8;
        const TURNS: usize = 6;
        let flat = math::norm([s[0], 0.0, s[2]]);
        let flat = if math::dot(flat, flat) > 0.5 { flat } else { [1.0, 0.0, 0.0] };
        let side = [-flat[2], 0.0, flat[0]];
        let slant = self.slant(s[1]);
        let (mut up, mut to, mut away) = ([0.0; 3], [0.0; 3], [0.0; 3]);
        for j in 0..RINGS {
            // (the square of the sine even: more rings low down, where the sky is brightest)
            let (a, b) = (j as f64 / RINGS as f64, (j + 1) as f64 / RINGS as f64);
            let y = 0.5 * (a * a + b * b);
            let w = (b * b - a * a) * 2.0 * PI / (TURNS as f64 * PI);
            let c = root(1.0 - y * y);
            for i in 0..TURNS {
                let (sn, cs) = math::sincos(PI * (i as f64 + 0.5) / TURNS as f64);
                let d = [c * (flat[0] * cs + side[0] * sn), y, c * (flat[2] * cs + side[2] * sn)];
                let l = mul3(self.unit(eye, d, s, slant, 16), e0);
                up = math::add(up, math::mul(l, w * y));
                to = math::add(to, math::mul(l, w * (c * cs).max(0.0)));
                away = math::add(away, math::mul(l, w * (-c * cs).max(0.0)));
            }
        }
        // fog: what it takes from the sun comes down as skylight, some is thrown back up
        if let Some(f) = &self.air.fog {
            let above = f.density as f64 * f.height as f64 * ex(((f.base - self.air.ground) / f.height as f64).clamp(-20.0, 0.7));
            let t = ex(-above / s[1].max(0.06));
            let down = math::mul(direct, (1.0 - t) * s[1].max(0.0) / PI * (0.5 + 0.5 * ex(-0.5 * above)));
            direct = math::mul(direct, t);
            let dim = 0.55 + 0.45 * ex(-above);
            up = math::add(math::mul(up, dim), down);
            to = math::add(math::mul(to, dim), math::mul(down, 0.55));
            away = math::add(math::mul(away, dim), math::mul(down, 0.45));
        }
        // the haze's glow around the sun that a wall facing it gets beyond what the sky light's broad glow can say goes to the sun (it
        // comes from about there): as much on the wall, and what it gives the ground is the sky's no longer
        let t = s[1].max(0.0) / math::len([s[0], 0.0, s[2]]).max(0.05);
        let side: V3 = core::array::from_fn(|k| (to[k] - away[k]).max(0.0));
        let (ls, lu) = (luma(side), luma(up));
        let share = if t > 0.0 && t < 0.9 && ls > 0.0 { ((ls - 0.7 * lu) / ((1.0 - 0.7 * t) * ls)).clamp(0.0, 0.5 * lu / (t * ls)).min(1.0) } else { 0.0 };
        let mut glow = [0.0; 3];
        for k in 0..3 {
            let more = share * side[k];
            glow[k] = (side[k] - more).min(up[k]);
            up[k] -= more * t;
            direct[k] += more * PI / root(1.0 - s[1] * s[1]).max(0.05);
        }
        // what the land throws back of the sun and the sky; SkyLight gives a wall half of sky and ground, and the glow towards the sun; up
        // the sky and half of the glow: the faces up and the walls on both sides come out as they are, the faces down about so
        let below = mul3(math::add(math::mul(direct, s[1].max(0.0) / PI), up), self.m.land);
        let f32s = |c: V3| c.map(|v| v.max(0.0) as f32);
        let sky: V3 = core::array::from_fn(|k| up[k] - 0.5 * glow[k]);
        let ground: V3 = core::array::from_fn(|k| (2.0 * away[k] + below[k] - sky[k]).max(0.3 * below[k]));
        let sky = SkyLight { glow: f32s(glow), ..SkyLight::new(f32s(sky), f32s(ground)) };
        let white = luma(math::add(math::mul(direct, 1.0 / PI), up));
        // (the eye follows the light, but not all the way down)
        let exposure = if white > 0.0 { (1.3 / white).min(math::pow(1.3 / white, 0.8)) } else { 1.0 };
        AirLight { sun: f32s(direct), sky, exposure: exposure.min(1.0e4) as f32 }
    }

    /// both tables as Rgba16Float texels
    fn texels(&self) -> [Vec<u16>; 2] {
        let half = |t: &[V3]| t.iter().flat_map(|c| [c[0], c[1], c[2], 1.0]).map(|v| to_half(v as f32)).collect();
        [half(&self.trans), half(&self.multi)]
    }
}

/// the share of the sun's disc over the horizon at height h
fn sun_seen(h: f64, mu: f64) -> f64 {
    // (the horizon's angle below the level: its cosine and sine)
    let rho = root(h * (2.0 * RG + h));
    let (c, s) = (RG / (RG + h), rho / (RG + h));
    smooth(-c * SUN_R, c * SUN_R, mu + s)
}

/// the transmittance table's rows and columns: the height of v, the cosine of u at that height (Bruneton and Neyret's: by the way to
/// the atmosphere's edge between the shortest and the one that touches the ground)
fn height_of(v: f64) -> f64 {
    let rho2 = v * v * RIM2;
    rho2 / (RG + root(RG * RG + rho2))
}

fn cosine_of(h: f64, u: f64) -> f64 {
    let rho = root(h * (2.0 * RG + h));
    let (lo, hi) = (TOP - h, rho + root(RIM2));
    let d = lo + (hi - lo) * u;
    if d <= 0.0 {
        return 1.0;
    }
    ((RIM2 - rho * rho - d * d) / (2.0 * (RG + h) * d)).clamp(-1.0, 1.0)
}

/// the multiple scattering table's columns: the sun's cosine from -0.25 (14 degrees below) to 1, finer about the horizon
fn sun_of(u: f64) -> f64 {
    let x = (u - 0.4) / 0.6;
    if u < 0.4 { -0.25 * (1.0 - u / 0.4) * (1.0 - u / 0.4) } else { x * x }
}

fn at_sun(mu: f64) -> f64 {
    if mu < 0.0 { 0.4 * (1.0 - root((-mu / 0.25).min(1.0))) } else { 0.4 + 0.6 * root(mu.min(1.0)) }
}

/// bilinear at u, v (0 and 1: the first and last texels' middles)
fn bilinear(t: &[V3], w: usize, h: usize, u: f64, v: f64) -> V3 {
    let (x, y) = (u.clamp(0.0, 1.0) * (w - 1) as f64, v.clamp(0.0, 1.0) * (h - 1) as f64);
    let (i, j) = ((x as usize).min(w - 2), (y as usize).min(h - 2));
    let (fx, fy) = (x - i as f64, y - j as f64);
    let at = |i: usize, j: usize| t[j * w + i];
    let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
    core::array::from_fn(|k| mix(mix(a[k], b[k], fx), mix(c[k], d[k], fx), fy))
}

/// directions over the sphere and their shares of it (the half towards +z: the sun lies in the plane z = 0)
fn sphere() -> Vec<(V3, f64)> {
    const RINGS: usize = 10;
    const TURNS: usize = 4;
    let mut out = Vec::with_capacity(RINGS * TURNS);
    for j in 0..RINGS {
        // (finer about the horizon: the long ways through the air)
        let edge = |j: usize| { let x = 2.0 * j as f64 / RINGS as f64 - 1.0; x * x.abs() };
        let (a, b) = (edge(j), edge(j + 1));
        let y = 0.5 * (a + b);
        let c = root(1.0 - y * y);
        for i in 0..TURNS {
            let (sn, cs) = math::sincos(PI * (i as f64 + 0.5) / TURNS as f64);
            out.push(([c * cs, y, c * sn], (b - a) * 0.5 / TURNS as f64));
        }
    }
    out
}

// ---------------------------------------------------------------- the renderer's part

/// bytes of air_over.wgsl's AirBlock, and where it lies in a frame's stage (behind hdr.wgsl's block)
pub(crate) const AIR_BYTES: u64 = 62 * 16;
pub(crate) const AIR_WORDS: usize = AIR_BYTES as usize / 4;
/// the places of its members, vec4f each (four cascades of four)
const ON: usize = 0;
const EYE: usize = 1;
const RIGHT: usize = 2;
const UP: usize = 3;
const FWD: usize = 4;
const LENS: usize = 5;
const SUN: usize = 6;
const LIT: usize = 7;
const LIT_RAY: usize = 8;
const LIT_HAZE: usize = 9;
const MULTI: usize = 10;
const RAY: usize = 11;
const HAZE: usize = 12;
const TINT: usize = 13;
const SUN_H: usize = 14;
const FOG: usize = 15;
const FOG_N: usize = 16;
const FOG_SUN: usize = 17;
const FOG_SKY: usize = 18;
const FOG_A: usize = 19;
const FOG_W: usize = 20;
const CLOUD: usize = 21;
const CLOUD_N: usize = 22;
const CLOUD_M: usize = 23;
const CLOUD_SUN: usize = 24;
const CLOUD_SKY: usize = 25;
const CLOUD_LAND: usize = 26;
const SHAFTS: usize = 27;
const CASCADES: usize = 28;
const SKY_SUN: usize = 44;
const SKY_RAY: usize = 45;
const SKY_HAZE: usize = 46;
const SKY_OZONE: usize = 47;
const SKY_LAND: usize = 48;
const BODY: usize = 49;
const BODY_M: usize = 50;
const BODY_N: usize = 51;
const BODY_L: usize = 52;
const BODY_V: usize = 53;
const BODY_S: usize = 54;
const BODY_J: usize = 55;
const BODY_B: usize = 56;
const BODY_D: usize = 60;
const NIGHT: usize = 61;
/// a side of the clouds' shape (m), how often the ragged edge of their shadows comes again in their map
const SHAPE_TILE: f64 = 2300.0;
const RAGGED: f64 = 25.0;
/// the sky's two images: azimuths and heights (an even number: half of them under the horizon)
const SKY_W: u32 = 192;
const SKY_H: u32 = 108;
/// a side of the noise's tiles
const NOISE: usize = 512;

/// the noise of clouds and fog: four tiles in one (x puffs, y the heaps on them, z soft banks, w finer ones), each channel's values
/// spread evenly over 0 ..= 1 (so a share of the sky is a threshold), with mip levels; from a hash of whole numbers, the same everywhere
fn noise_levels() -> Vec<Vec<u8>> {
    // gradient noise (Perlin) over a lattice of n x n that repeats, -1 ..= 1
    let octave = |n: usize, seed: u32| -> Vec<f32> {
        let grad: Vec<[f32; 2]> = (0..n * n)
            .map(|i| {
                let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ seed.wrapping_mul(0x85EB_CA77);
                h ^= h >> 15;
                h = h.wrapping_mul(0x2C1B_3C6D);
                h ^= h >> 12;
                h = h.wrapping_mul(0x297A_2D39);
                h ^= h >> 15;
                let (s, c) = math::sincos(h as f64 / u32::MAX as f64 * 2.0 * PI);
                [c as f32, s as f32]
            })
            .collect();
        let cell = NOISE as f32 / n as f32;
        let axis: Vec<(usize, usize, f32, f32)> = (0..NOISE)
            .map(|i| {
                let x = (i as f32 + 0.5) / cell;
                let k = x as usize;
                let f = x - k as f32;
                (k % n, (k + 1) % n, f, f * f * f * (f * (f * 6.0 - 15.0) + 10.0))
            })
            .collect();
        let mut out = Vec::with_capacity(NOISE * NOISE);
        for &(j0, j1, fy, v) in &axis {
            for &(i0, i1, fx, u) in &axis {
                let g = |i: usize, j: usize, x: f32, y: f32| { let g = grad[j * n + i]; g[0] * x + g[1] * y };
                let a = g(i0, j0, fx, fy);
                let b = g(i1, j0, fx - 1.0, fy);
                let c = g(i0, j1, fx, fy - 1.0);
                let d = g(i1, j1, fx - 1.0, fy - 1.0);
                let (t, w) = (a + (b - a) * u, c + (d - c) * u);
                out.push((t + (w - t) * v) * 1.41);
            }
        }
        out
    };
    // the octaves of each channel: cells a side, weight, whether it is folded (round heaps with creases between them)
    const CHANNELS: [&[(usize, f32, bool)]; 4] = [&[(5, 0.9, false), (7, 0.5, true), (13, 0.22, true)], &[(9, 0.5, true), (19, 0.3, true), (41, 0.18, true), (83, 0.1, true)],
                                                  &[(5, 0.6, false), (11, 0.3, false), (23, 0.12, false)], &[(19, 0.5, false), (41, 0.3, false), (83, 0.2, false)]];
    let mut px = vec![0u8; NOISE * NOISE * 4];
    let mut seed = 1;
    for (k, octaves) in CHANNELS.iter().enumerate() {
        let mut sum = vec![0.0f32; NOISE * NOISE];
        for &(n, w, fold) in *octaves {
            seed += 1;
            for (s, v) in sum.iter_mut().zip(octave(n, seed)) {
                *s += w * if fold { 0.5 - v.abs() * 1.6 } else { v };
            }
        }
        // each value's rank among all of them
        const BINS: usize = 4096;
        let bin = |v: f32| ((v + 2.0) * (BINS as f32 / 4.0)).clamp(0.0, BINS as f32 - 1.0) as usize;
        let mut count = vec![0u32; BINS + 1];
        for v in &sum {
            count[bin(*v) + 1] += 1;
        }
        for i in 0..BINS {
            count[i + 1] += count[i];
        }
        for (p, v) in px.chunks_exact_mut(4).zip(&sum) {
            let x = (v + 2.0) * (BINS as f32 / 4.0);
            let b = bin(*v);
            let (lo, hi) = (count[b] as f32, count[b + 1] as f32);
            p[k] = ((lo + (hi - lo) * (x - b as f32).clamp(0.0, 1.0)) * (255.0 / (NOISE * NOISE) as f32) + 0.5) as u8;
        }
    }
    mips(px, NOISE)
}

/// a square of n x n texels of four bytes with its smaller levels, each texel the mean of four
fn mips(px: Vec<u8>, side: usize) -> Vec<Vec<u8>> {
    let mut out = vec![px];
    let mut n = side;
    while n > 1 {
        let Some(fine) = out.last() else { break };
        let h = n / 2;
        let mut next = Vec::with_capacity(h * h * 4);
        for y in 0..h {
            for x in 0..h {
                for k in 0..4 {
                    let at = |i: usize, j: usize| fine[((2 * y + j) * n + 2 * x + i) * 4 + k] as u32;
                    next.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                }
            }
        }
        out.push(next);
        n = h;
    }
    out
}

/// the noise and, in its second layer, the map of clouds with a body (none: empty)
fn noise_texture(dev: &Device, map: Option<&MapKey>) -> Result<Texture> {
    let mut levels = noise_levels();
    let map = map.map_or_else(|| vec![vec![0; 4 * NOISE * NOISE]; 1], |k| mips(air_body::map_level(k), air_body::MAP));
    for (k, l) in levels.iter_mut().enumerate() {
        let n = l.len();
        match map.get(k) {
            Some(m) => l.extend_from_slice(&m[..n]),
            None => l.resize(2 * n, 0),
        }
    }
    layers(dev, &levels, NOISE as u32, 2)
}

/// what group 2 of the look's pipelines holds of the air (shadow.rs): the block every frame copies its scene's into, the noise (one
/// texel until a scene has air), its sampler
pub(crate) struct Shared {
    pub ubo: Buffer,
    pub noise: Texture,
    pub rep: Sampler,
    /// the noise is the real one
    pub made: bool,
    /// (GAME2, the region) what clouds with a body need; their map is the noise's second layer
    pub body: air_body::Shared,
}

impl Shared {
    pub(crate) fn new(dev: &Device) -> Result<Shared> {
        let ubo = dev.create_buffer(&BufferDesc { size: AIR_BYTES, usage: BufferUsage::UNIFORM, memory: MemoryKind::Device })?;
        let noise = layers(dev, &[vec![0; 8]], 1, 2)?;
        // (clouds low over the horizon: air.wgsl cloud_heap)
        let anisotropy = if dev.features().anisotropy { (dev.limits().max_anisotropy as u16).clamp(1, 4) } else { 1 };
        let rep = dev.create_sampler(&SamplerDesc { address: [AddressMode::Repeat; 3], anisotropy, ..SamplerDesc::LINEAR })?;
        Ok(Shared { ubo, noise, rep, made: false, body: air_body::Shared::new(dev)? })
    }
}

/// an array of these levels (each: its layers one after the other), in Layout::Sampled
fn layers(dev: &Device, levels: &[Vec<u8>], n: u32, count: u32) -> Result<Texture> {
    let t = dev.create_texture(&TextureDesc { layers: count, mips: levels.len() as u32, ..TextureDesc::d2(n, n, Format::Rgba8Unorm, TextureUsage::COPY_DST | TextureUsage::SAMPLED) })?;
    for (k, l) in levels.iter().enumerate() {
        dev.queue().write_texture(&TextureRegion::mip(&t, k as u32), l, DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
    }
    Ok(t)
}

/// a texture of these levels, in Layout::Sampled
pub(crate) fn texture(dev: &Device, levels: &[Vec<u8>], w: u32, h: u32, format: Format) -> Result<Texture> {
    let t = dev.create_texture(&TextureDesc { mips: levels.len() as u32, ..TextureDesc::d2(w, h, format, TextureUsage::COPY_DST | TextureUsage::SAMPLED) })?;
    for (k, l) in levels.iter().enumerate() {
        dev.queue().write_texture(&TextureRegion::mip(&t, k as u32), l, DataLayout::default(), Layout::Undefined, Layout::Sampled)?;
    }
    Ok(t)
}

/// the passes of air.wgsl, made with the first scene that has air
pub(crate) struct Post {
    /// group 0 of fs_air and fs_sky (the depth buffer), group 1 of the passes, the group of the particles' pipeline (the block)
    pub depth_layout: BindGroupLayout,
    pub layout: BindGroupLayout,
    pub over: BindGroup,
    sky: RenderPipeline,
    pub air: RenderPipeline,
    pub compose: RenderPipeline,
    pub last: RenderPipeline,
    /// the particles into the scene's image, seen through the air
    pub particles: RenderPipeline,
    /// (GAME2, the region) the image of clouds with a body
    pub body: air_body::Post,
    smp: Sampler,
    cmp: Sampler,
}

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> Result<[ShaderModule; 5]> {
    let m = |w: &[u32]| ShaderModule::from_spirv(dev, w);
    Ok([m(crate::FS_SKY_SPV)?, m(crate::FS_AIR_SPV)?, m(crate::FS_COMPOSE_AIR_SPV)?, m(crate::FS_FINAL_AIR_SPV)?, m(crate::FS_PARTICLE_AIR_SPV)?])
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> Result<[ShaderModule; 5]> {
    let m = ShaderModule::from_wgsl(dev, crate::AIR_WGSL)?;
    Ok([m.clone(), m.clone(), m.clone(), m, ShaderModule::from_wgsl(dev, crate::PARTICLES_AIR_WGSL)?])
}

impl Post {
    pub(crate) fn new(r: &Renderer, h: &crate::hdr::Post, vs_full: &ShaderModule) -> Result<Post> {
        let dev = &r.dev;
        let m = modules(dev)?;
        let fs = Stages::FRAGMENT;
        let b = |binding, kind| Binding { binding, kind, stages: fs };
        let depth_layout = dev.create_bind_group_layout(&[b(1, BindingKind::Texture)])?;
        let layout = dev.create_bind_group_layout(&[b(3, BindingKind::UniformBuffer), b(4, BindingKind::Texture), b(5, BindingKind::Sampler), b(6, BindingKind::Sampler),
                                                    b(7, BindingKind::Texture), b(8, BindingKind::Texture), b(9, BindingKind::Texture), b(10, BindingKind::Sampler),
                                                    b(11, BindingKind::Texture), b(12, BindingKind::Texture), b(13, BindingKind::Texture)])?;
        let over_layout = dev.create_bind_group_layout(&[b(0, BindingKind::UniformBuffer)])?;
        let pl = |g: &[&BindGroupLayout]| dev.create_pipeline_layout(&PipelineLayoutDesc { groups: g, push_constants: 0 });
        let f16 = Format::Rgba16Float;
        let plain = |format| ColorTarget { format, blend: None, write_mask: 0xF };
        let enc = [Constant { id: 0, value: 1.0 }];
        let encode: &[Constant] = if r.desc.encodes_srgb() { &enc } else { &[] };
        let full = |layout: &PipelineLayout, k: usize, entry: &'static str, targets: &[ColorTarget], constants: &[Constant]| dev.create_render_pipeline(&RenderPipelineDesc {
            layout,
            vertex: ShaderStage::new(vs_full, crate::look::HDR_ENTRIES[0]),
            fragment: Some(ShaderStage { module: &m[k], entry, constants }),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets,
            depth: None,
        });
        let over_depth = pl(&[&depth_layout, &layout])?;
        let sky = full(&over_depth, 0, "fs_sky", &[plain(f16), plain(f16)], &[])?;
        let air = full(&over_depth, 1, "fs_air", &[ColorTarget { format: f16, blend: Some(Blend::PREMULTIPLIED), write_mask: 0xF }], &[])?;
        let compose = full(&pl(&[&h.layout_ao, &layout])?, 2, "fs_compose_air", &[plain(f16)], &[])?;
        let last = full(&pl(&[&h.layout_img, &h.frag1])?, 3, "fs_final_air", &[plain(r.desc.color)], encode)?;
        let particles = dev.create_render_pipeline(&RenderPipelineDesc {
            layout: &pl(&[&r.post.particles_layout, &over_layout])?,
            vertex: ShaderStage::new(&r.md.post.vs_particle, "vs_particle"),
            fragment: Some(ShaderStage::new(&m[4], "fs_particle_air")),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &[ColorTarget { format: f16, blend: Some(Blend::PREMULTIPLIED), write_mask: 0xF }],
            depth: Some(DepthState { format: Format::Depth32Float, write: false, compare: Compare::Greater }),
        })?;
        let over = dev.create_bind_group(&BindGroupDesc { layout: &over_layout, entries: &[BindEntry { binding: 0, resource: Resource::Buffer { buffer: &r.shadow.air.ubo, offset: 0, size: 0 } }] })?;
        let smp = dev.create_sampler(&SamplerDesc { mip: Filter::Nearest, ..SamplerDesc::LINEAR })?;
        let cmp = dev.create_sampler(&SamplerDesc { compare: Some(Compare::GreaterEqual), mip: Filter::Nearest, ..SamplerDesc::LINEAR })?;
        let body = air_body::Post::new(dev, vs_full, &depth_layout, &layout)?;
        Ok(Post { depth_layout, layout, over, sky, air, compose, last, particles, body, smp, cmp })
    }
}

// ---------------------------------------------------------------- the scene's part

/// what the sky's images were drawn for: the sun's height, its light times the exposure, the eye's height (km), the model
#[derive(Clone, Copy, PartialEq)]
struct SkyKey {
    sun: f64,
    light: [f32; 3],
    eye: f64,
    model: u32,
}

/// the scene's textures and groups
struct Tables {
    trans: Texture,
    multi: Texture,
    sky: [Texture; 2],
    /// fs_sky's group and the passes' (they bind the shadow map: made again with another one)
    g_sky: BindGroup,
    g_pass: BindGroup,
    shadow: u32,
    /// (GAME2, the region) the clouds' image, the passes' groups with either of its means
    body: Option<(air_body::Images, [BindGroup; 2])>,
}

/// (GAME2, the region) a frame's clouds with a body: its camera, how far the wind had carried them
#[derive(Clone, Copy)]
struct BodyFrame {
    camera: crate::Camera,
    drift: [f64; 2],
}

/// a scene's air
pub(crate) struct SceneAir {
    model: AirModel,
    /// counts the models (their tables go up again), the one the textures hold
    version: u32,
    up: u32,
    light: Option<(V3, AirLight)>,
    tables: Option<Tables>,
    /// the key of the sky's images, and the one this frame draws them for
    key: Option<SkyKey>,
    draw: Option<SkyKey>,
    /// how far the wind has carried the clouds and the fog (m), the time of the last frame
    drift: [f64; 2],
    last: Option<f64>,
    /// (GAME2, the region) the clouds with a body: this frame draws them, the last one that went out, which mean it wrote, frames since the last cut, how
    /// far their heaps have risen (m)
    body_now: Option<BodyFrame>,
    body_last: Option<BodyFrame>,
    body_to: usize,
    body_n: u32,
    rise: f64,
}

/// what Scene::prepare hands over
pub(crate) struct Frame<'a> {
    pub camera: &'a crate::Camera,
    pub sun: V3,
    pub origin: V3,
    pub exposure: f32,
    pub time: f64,
    pub wind: [f32; 2],
    pub size: (u32, u32),
    /// the frame's shift in NDC, its number for the noise
    pub shift: [f64; 2],
    pub turn: Option<u32>,
    /// this frame has nothing to do with the last one
    pub cut: bool,
    pub viewmodel: bool,
    pub cascades: &'a [crate::Cascade],
    pub map: u32,
    pub stage: &'a Buffer,
}

/// the angle of the sun from which on the light is worked out anew (radians)
const MOVED: f64 = 2.0e-4;

impl SceneAir {
    fn new(air: &Air) -> Result<SceneAir> {
        Ok(SceneAir { model: AirModel::new(air)?, version: 1, up: 0, light: None, tables: None, key: None, draw: None, drift: [0.0; 2], last: None, body_now: None, body_last: None, body_to: 0, body_n: 0, rise: 0.0 })
    }

    fn set(&mut self, air: &Air) -> Result<()> {
        if *air == *self.model.air() {
            return Ok(());
        }
        let model = self.model.with(air)?;
        if model.m != self.model.m {
            self.version += 1;
        }
        self.model = model;
        self.light = None;
        self.key = None;
        Ok(())
    }

    fn light(&mut self, sun: V3) -> AirLight {
        let s = math::norm(sun);
        match self.light {
            Some((was, l)) if math::len(math::sub(was, s)) < MOVED => l,
            _ => {
                let l = self.model.light(s);
                self.light = Some((s, l));
                l
            }
        }
    }

    /// the frame went to the GPU
    pub(crate) fn submitted(&mut self) {
        if let Some(k) = self.draw.take() {
            self.key = Some(k);
        }
        self.body_last = self.body_now.take();
        self.body_n = if self.body_last.is_some() { self.body_n.wrapping_add(1) } else { 0 };
    }

    /// the clouds with a body, where they are drawn (not in an orthographic view)
    fn body(&self, f: &Frame) -> Option<(Clouds, CloudBody)> {
        let a = &self.model.air;
        let c = a.clouds.filter(|c| a.cloud_steps > 0 && c.cover > 0.0)?;
        Some((c, c.body.filter(|_| f.camera.ortho.is_none())?))
    }

    /// (GAME2, the region) the image of the clouds of this frame (record_hdr, before the composition)
    pub(crate) fn body_record<'a>(&'a self, r: &'a Renderer, e: &mut CommandEncoder<'a>, p: &'a Post, depth: &'a BindGroup) {
        let (Some(_), Some(t)) = (&self.body_now, &self.tables) else { return };
        let Some((i, g)) = &t.body else { return };
        let before = if self.body_last.is_some() { &g[1 - self.body_to] } else { &t.g_pass };
        r.body_passes(e, &p.body, i, self.body_to, depth, &t.g_pass, before);
    }

    /// (temporal.rs) their motion, when there is a frame before
    pub(crate) fn body_motion<'a>(&'a self, r: &'a Renderer, e: &mut CommandEncoder<'a>, p: &'a Post, depth: &'a BindGroup) {
        let images = self.tables.as_ref().and_then(|t| t.body.as_ref());
        if let (Some(_), Some(_), Some(g), Some((i, _))) = (&self.body_now, &self.body_last, self.pass(), images) {
            r.body_moved(e, &p.body, i, 1 - self.body_to, depth, g);
        }
    }

    /// (Scene::prepare) the textures, their groups, whether the sky's images are drawn anew, the block into the stage
    pub(crate) fn prepare(&mut self, r: &mut Renderer, f: &Frame) -> Result<()> {
        // ((GAME2, the region) the noise's second layer is the map of the clouds: made anew with other clouds)
        let body = self.body(f);
        let map = body.map(|(c, b)| MapKey::of(&c, &b));
        if !r.shadow.air.made || (map.is_some() && map != r.shadow.air.body.map) {
            let dev = r.dev.clone();
            let noise = noise_texture(&dev, map.as_ref())?;
            r.shadow.air.body.map = map;
            if map.is_some() {
                r.shadow.air.body.make(&dev)?;
            }
            r.shadow.set_noise(&dev, noise)?;
            self.body_last = None;
        }
        let p = r.look.air.as_deref().ok_or(GpuError::Invalid("air: no pipelines"))?;
        let dev = &r.dev;
        if self.tables.as_ref().is_none_or(|_| self.up != self.version) {
            let [trans, multi] = self.model.texels();
            let up = |t: &[u16], w: usize, h: usize| texture(dev, &[bytes_of(t).to_vec()], w as u32, h as u32, Format::Rgba16Float);
            let (trans, multi) = (up(&trans, TW, TH)?, up(&multi, MW, MH)?);
            let image = || dev.create_texture(&TextureDesc::d2(SKY_W, SKY_H, Format::Rgba16Float, TextureUsage::COLOR_TARGET | TextureUsage::SAMPLED));
            let sky = match self.tables.take() {
                Some(t) => t.sky,
                None => [image()?, image()?],
            };
            let (g_sky, g_pass) = (group(r, p, &trans, &multi, None)?, group(r, p, &sky[0], &sky[1], None)?);
            self.tables = Some(Tables { trans, multi, sky, g_sky, g_pass, shadow: r.shadow.version, body: None });
            self.body_last = None;
            self.up = self.version;
            self.key = None;
        }
        if let Some(t) = self.tables.as_mut().filter(|t| t.shadow != r.shadow.version) {
            (t.g_sky, t.g_pass, t.shadow) = (group(r, p, &t.trans, &t.multi, None)?, group(r, p, &t.sky[0], &t.sky[1], None)?, r.shadow.version);
            if let Some((i, g)) = &mut t.body {
                *g = [group(r, p, &t.sky[0], &t.sky[1], Some(&i.mean[0]))?, group(r, p, &t.sky[0], &t.sky[1], Some(&i.mean[1]))?];
            }
        }
        // (GAME2, the region) the clouds' image: half the picture's size, a third on the weakest
        self.body_now = None;
        if f.cut {
            (self.body_last, self.body_n) = (None, 0);
        }
        if body.is_some() && f.size.0 > 0 && f.size.1 > 0 {
            let by = if self.model.air.cloud_steps >= 6 { 2 } else { 3 };
            let size = (f.size.0.div_ceil(by), f.size.1.div_ceil(by));
            if let Some(t) = self.tables.as_mut().filter(|t| t.body.as_ref().is_none_or(|(i, _)| i.size != size)) {
                let i = air_body::Images::new(dev, &p.body, size)?;
                let g = [group(r, p, &t.sky[0], &t.sky[1], Some(&i.mean[0]))?, group(r, p, &t.sky[0], &t.sky[1], Some(&i.mean[1]))?];
                t.body = Some((i, g));
                self.body_last = None;
            }
            self.body_to = 1 - self.body_to;
        } else {
            self.body_last = None;
        }
        // the wind since the last frame (a clock that goes back or stands still carries nothing)
        if let Some(dt) = self.last.map(|l| f.time - l).filter(|dt| *dt > 0.0 && *dt < 10.0) {
            for (d, w) in self.drift.iter_mut().zip(f.wind) {
                *d += dt * w as f64;
            }
            // (the heaps of a cloud rise slowly through it)
            self.rise += 0.55 * dt;
        }
        self.last = Some(f.time);
        let words = self.block(f);
        f.stage.write(crate::look::AIR_AT, &words)
    }

    /// air_over.wgsl's AirBlock of a frame; settles whether the sky's images are drawn (self.draw)
    fn block(&mut self, f: &Frame) -> [f32; AIR_WORDS] {
        let light = self.light(f.sun);
        let m = &self.model;
        let a = m.air;
        let c = f.camera;
        let ex = f.exposure;
        let s = math::norm(f.sun);
        let e0: V3 = a.sun.map(|v| (v * ex) as f64);
        let mut w = [0.0f32; AIR_WORDS];
        let turn = f.turn.map_or(-1.0, |t| { let x = t as f64 * 0.618_033_988_749_894_9; x - math::floor(x) });
        put(&mut w, ON, [1.0, c.ortho.is_some() as u32 as f64, f.viewmodel as u32 as f64], turn);
        // ---- the view
        let eye = math::sub(c.eye, f.origin);
        let height = c.eye[1] - a.ground;
        put(&mut w, EYE, eye, height);
        let right = math::cross(c.forward, c.up);
        let (fx, fy) = match c.ortho {
            Some(h) => (2.0 / (h * c.aspect), 2.0 / h),
            None => { let fy = 1.0 / math::tan(c.fov_y * 0.5); (fy / c.aspect, fy) }
        };
        let (pw, ph) = (f.size.0.max(1) as f64, f.size.1.max(1) as f64);
        put(&mut w, RIGHT, math::mul(right, 1.0 / fx), 1.0 / pw);
        put(&mut w, UP, math::mul(c.up, 1.0 / fy), 1.0 / ph);
        put(&mut w, FWD, c.forward, if c.ortho.is_some() { 1e-4 } else { 2.0 / (fy * ph) });
        let b = c.view_block(f.origin, if f.viewmodel { (0.5, 0.0) } else { (1.0, 0.0) });
        put(&mut w, LENS, [b[46] as f64, b[47] as f64, f.shift[0]], f.shift[1]);
        // ---- the sun, its light over the height, the light scattered more than once
        let r = 0.5 * a.disc as f64;
        put(&mut w, SUN, s, r);
        let [lit, by_ray, by_haze] = m.over_height(s[1]);
        put(&mut w, LIT, lit, m.m.peak);
        let disc = if a.disc > 0.0 { a.disc_light as f64 / PI } else { 0.0 };
        put(&mut w, LIT_HAZE, by_haze, disc);
        put(&mut w, LIT_RAY, by_ray, m.m.rest);
        let h_km = (height / 1000.0).clamp(0.0, TOP);
        put(&mut w, MULTI, mul3(m.multi_at(h_km, s[1]), e0), a.haze_forward as f64);
        let ray = math::mul(m.m.rayleigh, 1e-3);
        put(&mut w, RAY, ray, 1e-3 / RAYLEIGH_H);
        // ---- the sky's table: drawn anew when the sun, its light or the eye's height changed (the height by more than shows)
        let want = SkyKey { sun: s[1], light: a.sun.map(|v| v * ex), eye: h_km, model: self.version };
        let near = |k: &SkyKey| SkyKey { eye: want.eye, ..*k } == want && (k.eye - want.eye).abs() <= 0.0005 + 0.01 * want.eye;
        let key = match self.key.filter(near) {
            Some(k) => { self.draw = None; k }
            None => { self.draw = Some(want); want }
        };
        let dip = angle(math::sqrt(key.eye * (2.0 * RG + key.eye)), RG);
        put(&mut w, HAZE, [m.m.mie_s * 1e-3, m.m.mie_t * 1e-3, 1e-3 / m.m.mie_h], dip);
        put(&mut w, TINT, m.m.tint, m.slant(s[1]));
        put(&mut w, SKY_SUN, e0, s[1]);
        put(&mut w, SKY_RAY, m.m.rayleigh, 1.0 / RAYLEIGH_H);
        put(&mut w, SKY_HAZE, [m.m.mie_s, m.m.mie_t, 1.0 / m.m.mie_h], m.m.full - 1.0);
        put(&mut w, SKY_OZONE, m.m.ozone, key.eye);
        put(&mut w, SKY_LAND, mul3(m.land_light(s[1]), m.m.land), m.m.lean);
        // ---- what moves with the wind, in whole tiles of the noise (worked out here in f64)
        let off = |x: f64, z: f64| [x - math::floor(x), z - math::floor(z)];
        let flat = math::norm([s[0], 0.0, s[2]]);
        let mut steps = 0.0;
        let mut clouds = None;
        let mut over = 1000.0;
        let sl = light.sky;
        let sky: V3 = core::array::from_fn(|k| ((sl.sky[k] + 0.5 * sl.glow[k]) * ex) as f64);
        let land: V3 = core::array::from_fn(|k| ((sl.ground[k] + 0.5 * sl.glow[k]) * ex) as f64);
        if let Some(cl) = a.clouds.filter(|c| a.cloud_steps > 0 && c.cover > 0.0) {
            steps = a.cloud_steps as f64;
            // (an eye that rises to the layer keeps it above itself)
            over = cl.height as f64 - height;
            if over < 400.0 {
                over = 400.0 * ex_neg((400.0 - over) / 400.0);
            }
            let soft = mix(0.30, 0.05, cl.sharpness as f64);
            put(&mut w, CLOUD, [cl.height as f64 + a.ground - f.origin[1], cl.thickness as f64, cover_threshold(cl.cover as f64)], 1.0 / soft);
            let at = [f.origin[0] - self.drift[0] * cl.drift as f64, f.origin[2] - self.drift[1] * cl.drift as f64];
            let k = 1.0 / (6.0 * cl.size as f64);
            let o = off(at[0] * k, at[1] * k);
            let shade = cl.shadow as f64 * smooth(0.03, 0.14, s[1]);
            put(&mut w, CLOUD_N, [k, o[0], o[1]], shade);
            // (the second tile 2.37 times as large, turned by 37 degrees)
            let (sn, cs) = math::sincos(0.6458);
            let (mx, my) = (cs * k / 2.37, sn * k / 2.37);
            let o = off(at[0] * mx + at[1] * my, at[1] * mx - at[0] * my);
            put(&mut w, CLOUD_M, [mx, my, o[0]], o[1]);
            let hc = cl.height as f64 / 1000.0;
            let k = cl.light as f64;
            put(&mut w, CLOUD_SUN, math::mul(mul3(m.sun_at(hc + 0.3, s[1]), e0), 0.85 * k / PI), 9.0 / cl.thickness as f64);
            put(&mut w, CLOUD_SKY, math::mul(sky, 1.1 * k), 5.0);
            put(&mut w, CLOUD_LAND, math::mul(math::add(math::mul(sky, 0.45), land), k), 0.0);
        }
        if let Some((cl, b)) = self.body(f) {
            steps = 0.0;
            clouds = self.body_block(&mut w, f, &cl, &b);
        }
        put(&mut w, NIGHT, [(a.stars * ex) as f64, a.moon as f64, 0.0], 0.0);
        put(&mut w, SUN_H, [flat[0], flat[2], over], steps);
        if let Some(g) = a.fog.filter(|g| g.density > 0.0) {
            put(&mut w, FOG, [g.density as f64, g.base - f.origin[1], 1.0 / g.height as f64], a.fog_steps as f64);
            let k = 1.0 / (5.0 * g.size as f64);
            let o = off((f.origin[0] - self.drift[0]) * k, (f.origin[2] - self.drift[1]) * k);
            put(&mut w, FOG_N, [k, o[0], o[1]], g.banks as f64);
            put(&mut w, FOG_SUN, math::mul(mul3(m.sun_at(h_km, s[1]), e0), g.light as f64), g.forward as f64);
            put(&mut w, FOG_SKY, math::mul(math::add(sky, land), 0.8 * g.light as f64), 0.6 * (g.density * g.height) as f64 / s[1].max(0.1));
        }
        if let Some(l) = a.fog.and_then(|g| g.along) {
            let (dx, dz) = (l.b[0] - l.a[0], l.b[1] - l.a[1]);
            put(&mut w, FOG_A, [l.a[0] - f.origin[0], l.a[1] - f.origin[2], dx], dz);
            put(&mut w, FOG_W, [1.0 / (dx * dx + dz * dz).max(1e-6), 1.0 / l.width as f64, 0.0], 0.0);
        }
        // (how far from the eye a cascade's map may hold a place)
        w[4 * FOG_W + 2] = f.cascades.last().map_or(0.0, |c| 1.5 * c.far as f32);
        let shafts = a.shafts && a.fog_steps > 0 && a.fog.is_some() && s[1] > 0.0;
        put(&mut w, SHAFTS, [if shafts { f.cascades.len() as f64 } else { 0.0 }, 1.0 / f.map.max(1) as f64, SKY_W as f64], SKY_H as f64);
        for (k, c) in f.cascades.iter().enumerate().filter(|_| shafts) {
            w[4 * CASCADES + 16 * k..4 * CASCADES + 16 * (k + 1)].copy_from_slice(&c.receiver(f.origin));
        }
        self.body_now = clouds;
        w
    }

    /// (GAME2, the region) the block's part of clouds with a body
    fn body_block(&self, w: &mut [f32; AIR_WORDS], f: &Frame, cl: &Clouds, b: &CloudBody) -> Option<BodyFrame> {
        let (i, _) = self.tables.as_ref()?.body.as_ref()?;
        let off = |x: f64| x - math::floor(x);
        let drift = self.drift.map(|d| d * cl.drift as f64);
        let at = [f.origin[0] - drift[0], f.origin[2] - drift[1]];
        let k = 1.0 / b.tile as f64;
        put(w, BODY, [k, off(at[0] * k), off(at[1] * k)], 1.0);
        // (two slow waves that do not come together again for hours)
        let swell = 0.6 * math::sincos(f.time * (2.0 * PI / 830.0)).0 + 0.4 * math::sincos(f.time * (2.0 * PI / 347.0) + 1.0).0;
        put(w, BODY_M, [b.grown as f64 + b.breath as f64 * swell, RAGGED, b.heaps as f64], b.soft as f64);
        let k = 1.0 / SHAPE_TILE;
        put(w, BODY_N, [k, off(at[0] * k), off(-self.rise * k)], off(at[1] * k));
        let steps = self.model.air.cloud_steps;
        put(w, BODY_L, [b.dense as f64, (8 * steps).clamp(32, 120) as f64, if steps >= 8 { 4.0 } else { 3.0 }], b.far as f64);
        put(w, BODY_V, [b.veil as f64, (b.veil_height - cl.height) as f64, 0.0], b.rain as f64 * 5.5e-4);
        let (pw, ph) = (i.size.0 as f64, i.size.1 as f64);
        put(w, BODY_S, [pw, ph, 1.0 / pw], 1.0 / ph);
        let now = BodyFrame { camera: *f.camera, drift };
        let n = self.body_n;
        // (while the view turns or flies the mean over time holds one frame: that one lies where it belongs)
        let calm = self.body_last.as_ref().map_or(1.0, |l| {
            let turned = math::len(math::sub(f.camera.forward, l.camera.forward)).max(math::len(math::sub(f.camera.up, l.camera.up)));
            let gone = math::len(math::sub(f.camera.eye, l.camera.eye)) / 500.0;
            1.0 - (3.0 * (turned + gone) * 0.5 * ph / math::tan(0.5 * f.camera.fov_y.clamp(0.01, 3.0))).min(1.0)
        });
        let shift = [2, 3].map(|b| (crate::temporal::halton(n % 8 + 1, b) - 0.5) * calm);
        put(w, BODY_J, [shift[0], shift[1], 0.0], if self.body_last.is_some() { air_body::FRAMES } else { 0.0 });
        let last = self.body_last.unwrap_or(now);
        let rows = crate::temporal::clip_rows(&last.camera, f.origin, &last.camera.view_block(f.origin, (1.0, 0.0)));
        w[4 * BODY_B..4 * BODY_B + 16].copy_from_slice(&crate::temporal::columns(&rows));
        put(w, BODY_D, [drift[0] - last.drift[0], 0.0, drift[1] - last.drift[1]], 0.0);
        Some(now)
    }
}

/// four floats of a block
fn put(w: &mut [f32; AIR_WORDS], k: usize, v: V3, last: f64) {
    w[4 * k..4 * k + 4].copy_from_slice(&[v[0] as f32, v[1] as f32, v[2] as f32, last as f32]);
}

fn ex_neg(x: f64) -> f64 {
    ex(-x)
}

/// the angle whose tangent is y / x (x above 0, y not negative and below x)
fn angle(y: f64, x: f64) -> f64 {
    let t = y / x;
    let t2 = t * t;
    t * (1.0 - t2 * (1.0 / 3.0 - t2 * (1.0 / 5.0 - t2 * (1.0 / 7.0 - t2 * (1.0 / 9.0 - t2 / 11.0)))))
}

/// the value of air_cloud.wgsl's field above which a share `cover` of it lies: the sum of two evenly spread values, one over 0 ..= 1,
/// the other over -0.225 ..= 0.225
fn cover_threshold(cover: f64) -> f64 {
    const W: f64 = 0.225;
    let g = |x: f64| if x <= 0.0 { 0.0 } else if x < 1.0 { 0.5 * x * x } else { x - 0.5 };
    let (mut lo, mut hi) = (-W, 1.0 + W);
    for _ in 0..40 {
        let t = 0.5 * (lo + hi);
        if (g(t + W) - g(t - W)) / (2.0 * W) < 1.0 - cover { lo = t } else { hi = t }
    }
    0.5 * (lo + hi)
}

fn tex(binding: u32, t: &Texture) -> BindEntry<'_> {
    BindEntry { binding, resource: Resource::Texture(t.view()) }
}

/// the passes' group 1: the sky's two images, or (fs_sky) the two tables; (GAME2, the region) the clouds' image
fn group(r: &Renderer, p: &Post, a: &Texture, b: &Texture, body: Option<&[Texture; 2]>) -> Result<BindGroup> {
    let s = &r.shadow.air.body;
    let (c, w) = body.map_or((&s.none, &s.none), |b| (&b[0], &b[1]));
    r.dev.create_bind_group(&BindGroupDesc {
        layout: &p.layout,
        entries: &[BindEntry { binding: 3, resource: Resource::Buffer { buffer: &r.shadow.air.ubo, offset: 0, size: 0 } }, tex(4, &r.shadow.air.noise),
                   BindEntry { binding: 5, resource: Resource::Sampler(&r.shadow.air.rep) }, BindEntry { binding: 6, resource: Resource::Sampler(&p.smp) }, tex(7, a), tex(8, b),
                   BindEntry { binding: 9, resource: Resource::Texture(r.shadow.map()) }, BindEntry { binding: 10, resource: Resource::Sampler(&p.cmp) },
                   tex(11, &s.shape), tex(12, c), tex(13, w)],
    })
}

impl Renderer {
    /// (record_hdr, before the passes that read them) the sky's images, when prepare found them out of date; depth: fs_sky's unused
    /// group 0
    pub(crate) fn air_sky<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, depth: &'a BindGroup) {
        let (Some(a), Some(p)) = (s.look.air.as_deref(), self.look.air.as_deref()) else { return };
        let (Some(t), Some(_)) = (&a.tables, &a.draw) else { return };
        let at = |t: &'a Texture| ColorAttachment { view: t.view(), load: Load::Discard, clear: [0.0; 4], store: true, before: Layout::Undefined, after: Layout::Sampled };
        e.begin_render(&RenderPassDesc { color: &[at(&t.sky[0]), at(&t.sky[1])], depth: None });
        e.set_render_pipeline(&p.sky);
        e.set_bind_group(0, depth);
        e.set_bind_group(1, &t.g_sky);
        e.draw(3, 1, 0, 0);
        e.end_render();
    }

    /// group 0 of fs_air and fs_sky for a depth buffer
    pub(crate) fn air_depth(&self, depth: &TextureView) -> Result<BindGroup> {
        let p = self.look.air.as_deref().ok_or(GpuError::Invalid("record: no air pipelines (Scene::prepare comes first)"))?;
        self.dev.create_bind_group(&BindGroupDesc { layout: &p.depth_layout, entries: &[BindEntry { binding: 1, resource: Resource::Texture(depth) }] })
    }
}

impl SceneAir {
    /// group 1 of fs_air and fs_compose_air
    pub(crate) fn pass(&self) -> Option<&BindGroup> {
        // ((GAME2, the region) with this frame's clouds)
        self.tables.as_ref().map(|t| t.body.as_ref().filter(|_| self.body_now.is_some()).map_or(&t.g_pass, |(_, g)| &g[self.body_to]))
    }
}

// ---------------------------------------------------------------- the scene's setters

impl Scene {
    /// (engine wave 1) the air over the scene (Air): the sky behind everything that is drawn (the clear colour is not seen), haze, fog
    /// and clouds, for the sun towards Sun::direction; None (at first): none.  The first time, and when the molecules, the haze or the
    /// ozone change, it works out its tables (some 60 ms); the sun, the fog and the clouds may change every frame.  It drifts with
    /// Scene::wind over Scene::set_time.  The scene is then drawn in linear light (as with AO or bloom); its depth attachment must be
    /// sampled.  The light on the land does not follow by itself: Scene::air_light says what it is.  Invalid for values out of range
    pub fn set_air(&mut self, air: Option<&Air>) -> Result<()> {
        match (air, &mut self.look.air) {
            (None, a) => *a = None,
            (Some(air), Some(a)) => a.set(air)?,
            (Some(air), a) => *a = Some(Box::new(SceneAir::new(air)?)),
        }
        Ok(())
    }

    pub fn air(&self) -> Option<Air> {
        self.look.air.as_ref().map(|a| *a.model.air())
    }

    /// (engine wave 1) what follows from the scene's air for a sun towards `sun`: its light on the ground, the sky light, an exposure
    /// (AirModel::light, kept while the sun stays where it is); None without air
    pub fn air_light(&mut self, sun: [f64; 3]) -> Option<AirLight> {
        self.look.air.as_mut().map(|a| a.light(sun))
    }

    /// (engine wave 1) the tables and functions behind the scene's air
    pub fn air_model(&self) -> Option<&AirModel> {
        self.look.air.as_ref().map(|a| &a.model)
    }
}
