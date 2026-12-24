// look -- (GAME2 wave 2b) the picture of style 1 (docs/RENDER3D.md "Das Bild von Stil 1", docs/GAME2.md S10): soft light with
// ambient occlusion, soft shadows of the sun, a sky light, detail textures, and linear light with an exposure, bloom and
// grading after the scene.  Every part is a scene's choice: a scene with none of them is drawn by the pipelines it was drawn
// by before, word for word.
//
//   Scene::set_ao(Some(&Ao))                       GTAO from the depth buffer, on the ambient and sky light only (hdr.wgsl)
//   Scene::set_soft_shadows(Some(&SoftShadows))    the sun's shadows filtered by the penumbra its disc casts (PCSS), the
//                                                  cascades blended over a band along their edges (look.wgsl)
//   Scene::set_bloom(Some(&Bloom))                 the light above a threshold spread over a chain of halved images, its sum kept
//   Scene::set_auto_exposure(Some(&AutoExposure))  the exposure from a histogram of the luminance, approached over time
//   Scene::set_grading(Some(&Lut))                 a 3D table after the tone mapper (Lut::identity changes nothing; Grade)
//   Scene::set_sky_light(Some(&SkyLight))          a hemisphere of sky and ground and a glow towards the sun: the ambient light
//   MaterialDesc::detail                           a material's detail albedo and normal at a finer scale, fading with distance
//   TerrainDesc::triplanar, TerrainDesc::normals   the terrain's layers from the sides on steep slopes, their normal maps
//   Quality::ao, soft_shadows, bloom               what a GPU of a class affords of them
//
// How a scene is drawn (Variant, settled by prepare): with none of these by the old pipelines; with soft shadows, a sky
// light, detail materials or the terrain's options by look.wgsl's pipelines into the target as before (tone mapped in the
// fragment shader: Plain); with AO, bloom, an automatic exposure or grading in linear light into Rgba16Float images of the
// renderer's and then hdr.wgsl's passes into the target (Hdr; with AO the direct and the ambient light apart, two images:
// Split).  hdr.rs records those passes.

use alloc::boxed::Box;
use alloc::vec::Vec;

use gpu::*;

use crate::math::{self, V3};
use crate::texture::Textures;
use crate::{AlphaClass, Renderer, TextureRef};

// ---------------------------------------------------------------- the settings

/// (GAME2 wave 2b) ambient occlusion in screen space (Scene::set_ao): GTAO over the depth buffer, a blur over its noise that
/// keeps edges in depth, at full or half resolution, acting on the ambient light and the sky light only (not on the sun,
/// the point and spot lights or emission).  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Ao {
    /// how far an occluder reaches, world units (above 0)
    pub radius: f32,
    /// the last share of the radius over which an occluder fades out (0 < falloff <= 1)
    pub falloff: f32,
    /// 0 ..= 2: 1 as computed, 0 none, above 1 darker (1 - strength (1 - ao), not below 0)
    pub strength: f32,
    /// planes through the view per pixel (1 ..= 4) and samples on either side in each (1 ..= 8)
    pub slices: u32,
    pub steps: u32,
    /// computed at half the width and height and brought up by depth (about a quarter of the cost)
    pub half: bool,
    /// 0 ..= 4: thin occluders' compensation (the screen sees only an occluder's front: GTAO takes it as infinitely thick;
    /// with t > 0 a sample's distance in depth counts 1 + t times for the fade, so thin things in front of a point occlude
    /// less); 0: none
    pub thickness: f32,
}

impl Ao {
    /// reaching `radius` world units: falloff 0.4, strength 1, 3 slices of 5 steps, full resolution
    pub const fn new(radius: f32) -> Ao {
        Ao { radius, falloff: 0.4, strength: 1.0, slices: 3, steps: 5, half: false, thickness: 0.0 }
    }

    fn check(&self) -> Result<()> {
        let fine = self.radius.is_finite() && self.radius > 0.0 && self.falloff.is_finite() && self.falloff > 0.0 && self.falloff <= 1.0 && self.strength.is_finite()
            && (0.0..=2.0).contains(&self.strength) && (1..=4).contains(&self.slices) && (1..=8).contains(&self.steps) && (0.0..=4.0).contains(&self.thickness);
        if fine { Ok(()) } else { Err(GpuError::Invalid("Ao: radius above 0, 0 < falloff <= 1, strength 0 ..= 2, 1 ..= 4 slices, 1 ..= 8 steps, thickness 0 ..= 4")) }
    }
}

/// (GAME2 wave 2b) soft shadows of the sun (Scene::set_soft_shadows): the penumbra a disc of the sun casts, wider the farther
/// the blocker (a search for blockers in the cascade's map, then a filter of the penumbra's radius: PCSS), and the cascades
/// blended over a band along their edges.  None: the old 3 x 3 filter.  Made with `new` and changed field by field
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SoftShadows {
    /// the sun's disc, its angle across in radians (the real sun 0.0093; a softer picture takes more)
    pub sun_angle: f32,
    /// the filter's taps (4 ..= 32) and the blocker search's (4 ..= 16)
    pub taps: u32,
    pub search: u32,
    /// the widest penumbra's radius in texels of a cascade's map (1 ..= 64): the search reaches this far, a wider penumbra
    /// stays this wide
    pub max_texels: f32,
    /// 0 ..= 0.5: the band along the edge of what a cascade's map holds (share of its half width) over which it blends into
    /// the next one (beyond the last: into sunlight); 0: hard seams as with the old filter
    pub blend: f32,
}

impl SoftShadows {
    /// a sun disc of `sun_angle` radians: 16 taps, a search of 12, at most 24 texels, a band of 0.15
    pub const fn new(sun_angle: f32) -> SoftShadows {
        SoftShadows { sun_angle, taps: 16, search: 12, max_texels: 24.0, blend: 0.15 }
    }

    fn check(&self) -> Result<()> {
        let fine = self.sun_angle.is_finite() && self.sun_angle >= 0.0 && self.sun_angle < 0.5 && (4..=32).contains(&self.taps) && (4..=16).contains(&self.search)
            && self.max_texels.is_finite() && (1.0..=64.0).contains(&self.max_texels) && self.blend.is_finite() && (0.0..=0.5).contains(&self.blend);
        if fine { Ok(()) } else { Err(GpuError::Invalid("SoftShadows: 0 <= sun_angle < 0.5, 4 ..= 32 taps, 4 ..= 16 search, max_texels 1 ..= 64, blend 0 ..= 0.5")) }
    }
}

/// (GAME2 wave 2b) bloom (Scene::set_bloom): the bright part of the image (after the exposure) spread over a chain of halved
/// images and back; in its place goes `strength` of it spread and the rest stays: the light's sum is kept, and below
/// threshold - knee nothing changes.  Made with `new` and changed field by field
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Bloom {
    /// the luminance above which light spreads, and the soft knee below it (0 <= knee <= threshold)
    pub threshold: f32,
    pub knee: f32,
    /// 0 ..= 1: the share of the bright part that spreads
    pub strength: f32,
    /// 0 ..= 1: how much of each level comes from the coarser ones (more: wider)
    pub radius: f32,
    /// halvings (2 ..= 7): how far it reaches
    pub levels: u32,
}

impl Bloom {
    /// `strength` of the light above luminance 1 (knee 0.5) spreads, radius 0.7 over 6 levels
    pub const fn new(strength: f32) -> Bloom {
        Bloom { threshold: 1.0, knee: 0.5, strength, radius: 0.7, levels: 6 }
    }

    fn check(&self) -> Result<()> {
        let fine = self.threshold.is_finite() && self.knee.is_finite() && self.knee >= 0.0 && self.knee <= self.threshold && (0.0..=1.0).contains(&self.strength)
            && (0.0..=1.0).contains(&self.radius) && (2..=7).contains(&self.levels);
        if fine { Ok(()) } else { Err(GpuError::Invalid("Bloom: 0 <= knee <= threshold, strength and radius 0 ..= 1, 2 ..= 7 levels")) }
    }
}

/// (GAME2 wave 2b) the exposure from the image (Scene::set_auto_exposure): a histogram of the luminance (of the scene's
/// light times Scene::exposure), its mean log between the darkest and the brightest shares left out, the factor that brings
/// that mean to `key`, approached over the time Scene::set_time gives.  The first frame takes it at once.  Made with `new`
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct AutoExposure {
    /// the mean luminance the image is brought to (0.18: middle grey)
    pub key: f32,
    /// the factor's bounds (0 < min <= max)
    pub min: f32,
    pub max: f32,
    /// how fast it follows, per second, towards a brighter and towards a darker image (0: it keeps the first frame's)
    pub speed_up: f32,
    pub speed_down: f32,
    /// shares of the darkest and the brightest samples left out (low + high < 1)
    pub low: f32,
    pub high: f32,
}

impl AutoExposure {
    /// towards `key`: factors 1/64 ..= 64, 3 per second up and 1.5 down, the darkest 30 % and the brightest 5 % left out
    pub const fn new(key: f32) -> AutoExposure {
        AutoExposure { key, min: 1.0 / 64.0, max: 64.0, speed_up: 3.0, speed_down: 1.5, low: 0.3, high: 0.05 }
    }

    fn check(&self) -> Result<()> {
        let pos = |v: f32| v.is_finite() && v >= 0.0;
        let fine = self.key.is_finite() && self.key > 0.0 && self.min.is_finite() && self.min > 0.0 && self.max.is_finite() && self.max >= self.min
            && pos(self.speed_up) && pos(self.speed_down) && pos(self.low) && pos(self.high) && self.low + self.high < 1.0;
        if fine { Ok(()) } else { Err(GpuError::Invalid("AutoExposure: key above 0, 0 < min <= max, speeds not negative, low + high < 1")) }
    }
}

/// (GAME2 wave 2b) a grading table (Scene::set_grading): n x n x n colours over 0 ..= 1 in each channel (r fastest), looked
/// up after the tone mapper, trilinear.  With n = 2^k + 1 (17, 33, 65) the identity is exact: Lut::identity changes no pixel
#[derive(Clone, Debug, PartialEq)]
pub struct Lut {
    size: u32,
    data: Vec<[f32; 3]>,
}

impl Lut {
    /// the size Grade::lut takes
    pub const SIZE: u32 = 33;

    /// n points a side, the colours (r fastest, then g, then b); Invalid for n outside 2 ..= 65, the wrong number of colours
    /// or colours that are not finite
    pub fn new(size: u32, data: Vec<[f32; 3]>) -> Result<Lut> {
        if !(2..=65).contains(&size) || data.len() != (size * size * size) as usize || !data.iter().all(|c| c.iter().all(|v| v.is_finite())) {
            return Err(GpuError::Invalid("Lut: 2 ..= 65 points a side, n^3 finite colours"));
        }
        Ok(Lut { size, data })
    }

    /// the table of f at its points (f takes and gives linear colours in 0 ..= 1)
    pub fn from_fn(size: u32, f: &dyn Fn([f32; 3]) -> [f32; 3]) -> Result<Lut> {
        let s = size.clamp(2, 65);
        let m = (s - 1) as f32;
        let mut data = Vec::with_capacity((s * s * s) as usize);
        for b in 0..s {
            for g in 0..s {
                for r in 0..s {
                    data.push(f([r as f32 / m, g as f32 / m, b as f32 / m]));
                }
            }
        }
        Lut::new(size, data)
    }

    /// the identity: each point its own colour
    pub fn identity(size: u32) -> Result<Lut> {
        Lut::from_fn(size, &|c| c)
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn data(&self) -> &[[f32; 3]] {
        &self.data
    }

    /// the lookup as the GPU does it (hdr.wgsl grade: trilinear, a + t (b - a), the same order), for tools and tests
    pub fn apply(&self, c: [f32; 3]) -> [f32; 3] {
        let n = self.size as usize;
        let m = (self.size - 1) as f32;
        let mut i = [0usize; 3];
        let mut f = [0f32; 3];
        for k in 0..3 {
            let x = c[k].clamp(0.0, 1.0) * m;
            let fl = math::floor(x as f64) as f32;
            let ik = fl.min(m - 1.0);
            i[k] = ik as usize;
            f[k] = x - ik;
        }
        let at = |x: usize, y: usize, z: usize| self.data[x + n * (y + n * z)];
        let lerp = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
        let (x, y, z) = (i[0], i[1], i[2]);
        let c00 = lerp(at(x, y, z), at(x + 1, y, z), f[0]);
        let c10 = lerp(at(x, y + 1, z), at(x + 1, y + 1, z), f[0]);
        let c01 = lerp(at(x, y, z + 1), at(x + 1, y, z + 1), f[0]);
        let c11 = lerp(at(x, y + 1, z + 1), at(x + 1, y + 1, z + 1), f[0]);
        lerp(lerp(c00, c10, f[1]), lerp(c01, c11, f[1]), f[2])
    }
}

/// (GAME2 wave 2b) a colour grade made into a Lut (Grade::lut): lift, gamma and gain per channel (as in film grading:
/// gain (c + lift (1 - c)), then to the power 1 / gamma), contrast about mid grey and saturation on the sRGB-encoded values,
/// warmth (more red and less blue, or the other way).  On the tone mapper's output in 0 ..= 1.  NEUTRAL changes nothing
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Grade {
    pub lift: [f32; 3],
    pub gamma: [f32; 3],
    pub gain: [f32; 3],
    /// 1: none; above 1 more
    pub contrast: f32,
    pub saturation: f32,
    /// -1 ..= 1: towards blue, none, towards warm yellow-red
    pub warmth: f32,
}

impl Grade {
    pub const NEUTRAL: Grade = Grade { lift: [0.0; 3], gamma: [1.0; 3], gain: [1.0; 3], contrast: 1.0, saturation: 1.0, warmth: 0.0 };

    /// the grade of a linear colour in 0 ..= 1 (f64 on the CPU)
    pub fn color(&self, c: [f32; 3]) -> [f32; 3] {
        let enc = |v: f64| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * math::pow(v, 1.0 / 2.4) - 0.055 };
        let dec = |v: f64| if v <= 0.040_45 { v / 12.92 } else { math::pow((v + 0.055) / 1.055, 2.4) };
        let w = self.warmth.clamp(-1.0, 1.0) as f64;
        let mut l = [0f64; 3];
        for k in 0..3 {
            let mut v = c[k].clamp(0.0, 1.0) as f64;
            v *= [1.0 + 0.12 * w, 1.0 + 0.02 * w, 1.0 - 0.12 * w][k];
            v = self.gain[k] as f64 * (v + self.lift[k] as f64 * (1.0 - v));
            let g = (self.gamma[k] as f64).max(1e-3);
            v = if v > 0.0 { math::pow(v, 1.0 / g) } else { 0.0 };
            l[k] = enc(v.clamp(0.0, 1.0));
        }
        let luma = 0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2];
        let mut out = [0f32; 3];
        for k in 0..3 {
            let s = luma + (l[k] - luma) * self.saturation as f64;
            let v = 0.5 + (s - 0.5) * self.contrast as f64;
            out[k] = dec(v.clamp(0.0, 1.0)) as f32;
        }
        out
    }

    /// the table of this grade, n points a side (Lut::SIZE)
    pub fn lut(&self, size: u32) -> Result<Lut> {
        Lut::from_fn(size, &|c| self.color(c))
    }
}

/// (GAME2 wave 2b) a sky light (Scene::set_sky_light): the ambient light as a hemisphere of `sky` above and of `ground`
/// below (a face looking up sees the sky, a wall half of each), with a hemisphere of `glow` around the sun's side on top
/// (walls towards the sun's side brighter than those away from it).  Radiances, linear, before the exposure.  It takes the
/// place of Sun::ambient and of the environment for the diffuse and the specular ambient light.  Made with `new`
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SkyLight {
    pub sky: [f32; 3],
    pub ground: [f32; 3],
    pub glow: [f32; 3],
}

impl SkyLight {
    /// sky above and ground below, no glow
    pub const fn new(sky: [f32; 3], ground: [f32; 3]) -> SkyLight {
        SkyLight { sky, ground, glow: [0.0; 3] }
    }

    fn check(&self) -> Result<()> {
        let fine = self.sky.iter().chain(self.ground.iter()).chain(self.glow.iter()).all(|v| v.is_finite() && *v >= 0.0);
        if fine { Ok(()) } else { Err(GpuError::Invalid("SkyLight: finite radiances, not negative")) }
    }
}

/// (GAME2 wave 2b) a material's detail textures (MaterialDesc::detail): a second albedo and normal map at `scale` times the
/// material's uv, fading out between fade[0] and fade[1] from the eye.  The albedo is linear and multiplies the base colour
/// by 1 + strength (2 a - 1) (0.5 changes nothing); the normal map adds to the material's in its tangent space.  Drawn in a
/// scene with look.wgsl's pipelines (any feature of this file on, or a material with details in the renderer).  Made with
/// `new` and changed field by field
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Detail {
    pub albedo: Option<TextureRef>,
    pub normal: Option<TextureRef>,
    /// the detail's uv: the material's times this (above 0)
    pub scale: f32,
    /// 0 ..= 1: the albedo's strength
    pub strength: f32,
    pub normal_scale: f32,
    /// where it begins to fade and where it is gone (0 <= fade[0] < fade[1])
    pub fade: [f32; 2],
    /// (GAME2, the region's houses) what years leave on it (None: nothing)
    pub weather: Option<Weather>,
    /// flowing water: so much of the material's uv the detail's normal map goes along v in a second of the scene's clock (Scene::set_time),
    /// the material's own normal map at 0.6 of it; the albedos stay; what its waves would mirror of the ground below the horizon they mirror
    /// of the sky light (0: nothing moves)
    pub flow: f32,
}

/// (GAME2, the region's houses) what weather and years leave on a surface, laid over the world rather than over its uv, so that it goes on from one wall
/// piece, one roof, one house to the next and is the same whatever the mesh is (docs/RENDER3D.md "Alterung"; look.wgsl): a linear texture, 25.6 m a
/// repeat.  r: patches lighter and darker, g: streaks that run down, b: where moss grows (on what looks up, more to the north, -z), a: lichens.
/// 0.5 in r and g changes nothing.  It does not fade with the distance: from afar its mips are its mean
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    pub texture: TextureRef,
    /// 0 ..= 1, kept in steps of a seventh
    pub strength: f32,
}

impl Detail {
    /// at `scale` times the uv, full strength, fading out from 4 to 16 world units
    pub const fn new(scale: f32) -> Detail {
        Detail { albedo: None, normal: None, scale, strength: 1.0, normal_scale: 1.0, fade: [4.0, 16.0], weather: None, flow: 0.0 }
    }

    /// the words of look.wgsl's Detail
    pub(crate) fn words(&self, t: &Textures) -> Result<[u32; DETAIL_WORDS]> {
        let fine = self.scale.is_finite() && self.scale > 0.0 && (0.0..=1.0).contains(&self.strength) && self.normal_scale.is_finite() && self.fade[0].is_finite()
            && self.fade[1].is_finite() && self.fade[0] >= 0.0 && self.fade[1] > self.fade[0] && self.flow.is_finite();
        if !fine {
            return Err(GpuError::Invalid("Detail: scale above 0, strength 0 ..= 1, finite normal_scale, 0 <= fade[0] < fade[1], finite flow"));
        }
        let weather = match &self.weather {
            Some(w) if !(0.0..=1.0).contains(&w.strength) => return Err(GpuError::Invalid("Weather: strength 0 ..= 1")),
            // (a texture's word leaves its three highest bits free; all of them set is `none`)
            Some(w) => t.word(&Some(w.texture))? | ((w.strength * 7.0 + 0.5) as u32) << 29,
            None => u32::MAX,
        };
        Ok([t.word(&self.albedo)?, t.word(&self.normal)?, self.scale.to_bits(), self.strength.to_bits(), self.normal_scale.to_bits(), self.fade[0].to_bits(),
            self.fade[1].to_bits(), weather, self.flow.to_bits(), 0, 0, 0])
    }

    /// its textures (u32::MAX: none), for their counts of users
    pub(crate) fn textures(&self) -> [u32; 5] {
        let id = |t: &Option<TextureRef>| t.map_or(u32::MAX, |t| t.texture.0);
        [id(&self.albedo), id(&self.normal), id(&self.weather.map(|w| w.texture)), u32::MAX, u32::MAX]
    }
}

// ---------------------------------------------------------------- what the GPU gets

/// bytes of look.wgsl's Look (group 0, binding 8: the scene's lights buffer at LOOK_OFFSET)
pub(crate) const LOOK_BYTES: u64 = 656;
pub(crate) const LOOK_OFFSET: u64 = 512;
/// the scene's lights buffer: draw.wgsl's Lights, then (from LOOK_OFFSET) look.wgsl's Look
pub(crate) const LIGHTS_SIZE: u64 = LOOK_OFFSET + LOOK_BYTES;
/// bytes of hdr.wgsl's Hdr (the renderer's, copied from the scene's stage by every frame that has the HDR passes)
pub(crate) const HDR_BYTES: u64 = 304;
/// where both lie in a frame's stage (lib.rs STAGE_BYTES holds them)
pub(crate) const LOOK_AT: u64 = crate::POST_AT + crate::post::OUTLINE_BYTES;
pub(crate) const HDR_AT: u64 = LOOK_AT + LOOK_BYTES;
/// (engine wave 1) then the air's (air.rs)
pub(crate) const AIR_AT: u64 = HDR_AT + HDR_BYTES;
pub(crate) const STAGE_END: u64 = AIR_AT + crate::air::AIR_BYTES;
/// how far beyond the radius at the pixel's depth GTAO's samples reach on the screen (hdr.wgsl Hdr::ao3.x)
pub(crate) const AO_REACH: f32 = 1.0;
/// the exposure's state: e, goal, mean, frames, 128 bins
pub(crate) const EXPO_BYTES: u64 = 16 + 128 * 4;
/// Material::flags (draw.wgsl's word 17): detail textures (look.wgsl DETAIL)
pub(crate) const FLAG_DETAIL: u32 = 8;
/// a row of the detail table (look.wgsl Detail)
pub(crate) const DETAIL_BYTES: u64 = 4 * DETAIL_WORDS as u64;
const DETAIL_WORDS: usize = 12;

/// how a scene is drawn this frame (prepare settles it)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Variant {
    /// look.wgsl's pipelines into the target, tone mapped as before
    Plain,
    /// linear light into an Rgba16Float image, then hdr.wgsl's passes
    Hdr,
    /// the direct and the ambient light apart into two such images (ambient occlusion), composed, then as Hdr
    Split,
}

/// a scene's choices of this file and what it keeps for them on the GPU
pub(crate) struct SceneLook {
    pub ao: Option<Ao>,
    pub soft: Option<SoftShadows>,
    pub bloom: Option<Bloom>,
    pub auto: Option<AutoExposure>,
    pub lut: Option<Lut>,
    pub sky: Option<SkyLight>,
    /// what prepare settled; whether its stage holds the Look block (copied into the lights buffer) and the Hdr block
    pub variant: Option<Variant>,
    /// the exposure's state (made with the first frame that wants it; zeroed by the first frame after that), the grading's
    /// table (a zero entry when none), the HDR passes' group 1 for the fragment and for the compute shaders
    pub expo: Option<Buffer>,
    pub expo_fresh: bool,
    pub lut_buf: Option<Buffer>,
    lut_sent: bool,
    pub frag_group: Option<BindGroup>,
    pub cs_group: Option<BindGroup>,
    /// the time of the last frame that had an automatic exposure (its rates come from the time since)
    last_time: Option<f64>,
    /// (GAME2 wave 5) the textures' mip levels shifted (set_texture_bias), the normals' spread in the roughness
    /// (set_normal_spread)
    bias: f32,
    variance: bool,
    /// (engine wave 1) the air over the scene (set_air)
    pub air: Option<Box<crate::air::SceneAir>>,
}

impl SceneLook {
    pub(crate) fn new() -> SceneLook {
        SceneLook { ao: None, soft: None, bloom: None, auto: None, lut: None, sky: None, variant: None, expo: None, expo_fresh: false, lut_buf: None, lut_sent: false,
                    frag_group: None, cs_group: None, last_time: None, bias: 0.0, variance: false, air: None }
    }

    /// the frame went to the GPU: its exposure buffer is zeroed
    pub(crate) fn submitted(&mut self) {
        if self.variant.is_some_and(|v| v != Variant::Plain) {
            self.expo_fresh = false;
        }
        if let Some(a) = &mut self.air {
            a.submitted();
        }
    }

    fn hdr_wanted(&self) -> bool {
        self.ao.is_some() || self.bloom.is_some() || self.auto.is_some() || self.lut.is_some() || self.air.is_some()
    }
}

/// what Scene::prepare hands to prepare (the scene's own fields stay in scene.rs)
pub(crate) struct Frame<'a> {
    pub camera: &'a crate::Camera,
    pub sun: &'a crate::Sun,
    pub origin: V3,
    pub time: f64,
    pub viewmodel: bool,
    pub tonemap: bool,
    /// the terrain's look (triplanar, normals) and its layers' scales, if it has one that wants look.wgsl
    pub terrain: Option<([bool; 2], [f64; 4])>,
    pub stage: &'a Buffer,
    /// the pipelines its lists draw with
    pub need: Need,
    /// (GAME2 wave 5) anti-aliasing over time is on; the frame's number for the noise's turns (0 without it), the textures' mip
    /// levels' shift it wants
    pub temporal: bool,
    pub turn: u32,
    pub mip_bias: f32,
    /// (GAME2 engine wave 1) the scene has plants: they are drawn with look.wgsl's light
    pub plants: bool,
    /// (GAME2 engine wave 1) the scene has shadows beyond its cascades (far_shadow.rs): look.wgsl's pictures show them
    pub far: bool,
}

/// which of a variant's pipelines a scene draws with: the main pass's [double-sided][alpha class (opaque, MASK)][mirrored],
/// the blended instances', the terrain's.  The renderer makes only these (each pipeline of look.wgsl is a large shader: a
/// browser takes seconds to compile one), and the rest when a scene first needs them
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Need {
    pub main: [[[bool; 2]; 2]; 2],
    pub blend: bool,
    /// (engine wave 1) the blended instances seen through the air
    pub blend_air: bool,
    pub terrain: bool,
    /// (GAME2, the region) a terrain with a map on it or holes in it
    pub terrain_ground: bool,
    /// (GAME2 wave 4b) impostors
    pub impostor: bool,
}

/// 0 ..= 15 by a place in a 4 x 4 tile (hdr.wgsl bayer)
fn bayer(x: u32, y: u32) -> u32 {
    let m2 = |a: u32, b: u32| ((a ^ b) << 1) | b;
    4 * m2(x & 1, y & 1) + m2((x >> 1) & 1, (y >> 1) & 1)
}

/// (GAME2 wave 5) a frame's turn of the noise: multiples of the golden ratio, their whole part left out (0 for frame 0)
fn golden(turn: u32) -> f64 {
    let x = turn as f64 * 0.618_033_988_749_894_9;
    x - math::floor(x)
}

/// Scene::prepare: what the scene draws with this frame, the renderer's pipelines for it, the stage's blocks; lights: draw.wgsl's
/// Lights of the frame (its tone mapper goes off for the HDR passes, which tone map at their end)
pub(crate) fn prepare(l: &mut SceneLook, r: &mut Renderer, fr: &Frame, lights: &mut [f32]) -> Result<()> {
    let terrain_look = fr.terrain.is_some_and(|(t, _)| t[0] || t[1]);
    let any = l.soft.is_some() || l.sky.is_some() || l.hdr_wanted() || r.look.details > 0 || terrain_look || fr.temporal || l.bias != 0.0 || l.variance || fr.plants || fr.far;
    l.variant = if !any {
        None
    } else if l.ao.is_some() {
        Some(Variant::Split)
    } else if l.hdr_wanted() || fr.temporal {
        Some(Variant::Hdr)
    } else {
        Some(Variant::Plain)
    };
    let Some(variant) = l.variant else { return Ok(()) };
    let need = Need { blend_air: fr.need.blend && l.air.is_some(), blend: fr.need.blend && l.air.is_none(), ..fr.need };
    r.look_pipelines(variant, &need)?;
    if l.air.is_some() {
        r.air_pipelines()?;
    } else {
        // (look.wgsl's pipelines read the block: no air)
        fr.stage.write(AIR_AT, &[0.0f32; crate::air::AIR_WORDS])?;
    }
    if fr.temporal {
        r.temporal_pipelines()?;
    }
    // the Look block
    let mut w = [0f32; (LOOK_BYTES / 4) as usize];
    if let Some(s) = &l.soft {
        w[..4].copy_from_slice(&[1.0, math::tan(s.sun_angle as f64 * 0.5) as f32, s.max_texels, s.blend]);
        w[4] = s.taps as f32;
        w[5] = s.search as f32;
    } else {
        w[4] = 16.0;
        w[5] = 12.0;
    }
    w[6] = if variant == Variant::Plain { 0.0 } else { 1.0 };
    // (within the hour: 32 bits keep a flow's place)
    w[7] = (fr.time - 3600.0 * math::floor(fr.time / 3600.0)) as f32;
    if let Some(s) = &l.sky {
        w[8..12].copy_from_slice(&[s.sky[0], s.sky[1], s.sky[2], 1.0]);
        w[12..15].copy_from_slice(&s.ground);
        w[16..19].copy_from_slice(&s.glow);
    }
    let d = fr.sun.direction;
    let h = math::len([d[0], 0.0, d[2]]);
    if h > 1e-9 {
        w[20..23].copy_from_slice(&[(d[0] / h) as f32, 0.0, (d[2] / h) as f32]);
    }
    // (GAME2 wave 5) the cross-fade's pattern (the threshold's six bits flipped by the frame's number, lowest bit first), the
    // normals' spread, the textures' levels
    w[15] = ((fr.turn & 63).reverse_bits() >> 26) as f32;
    w[19] = l.variance as u32 as f32;
    let bias = (l.bias + fr.mip_bias) as f64;
    w[23] = if bias == 0.0 { 1.0 } else { math::pow(2.0, bias) as f32 };
    // (the bounds of look_shade's loop over its textures and of terrain_look's over the layers: look.wgsl Look::terrain)
    w[26] = 7.0;
    w[27] = 4.0;
    if let Some((t, scales)) = fr.terrain {
        w[24] = t[0] as u32 as f32;
        w[25] = t[1] as u32 as f32;
        // (the uv's offset in y per layer: the origin's place in the texture's repeat, as terrain.rs does for x and z)
        for k in 0..4 {
            let v = -fr.origin[1] / scales[k];
            w[28 + k] = (v - math::floor(v)) as f32;
        }
    }
    // 16 turns of the filter's disc by the pixel's place in a 4 x 4 tile
    for y in 0..4u32 {
        for x in 0..4u32 {
            let i = (x + 4 * y) as usize;
            let a = core::f64::consts::TAU * ((bayer(x, y) as f64 + 0.5) / 16.0 + golden(fr.turn));
            let (s, c) = math::sincos(a);
            w[32 + 2 * i] = c as f32;
            w[33 + 2 * i] = s as f32;
        }
    }
    // the Vogel discs: the filter's taps, then the search's
    let (taps, search) = l.soft.map_or((16, 12), |s| (s.taps, s.search));
    let golden = core::f64::consts::PI * (3.0 - math::sqrt(5.0));
    for (first, n) in [(0usize, taps), (32usize, search)] {
        for i in 0..n as usize {
            let r = math::sqrt((i as f64 + 0.5) / n as f64);
            let (s, c) = math::sincos(i as f64 * golden);
            w[64 + 2 * (first + i)] = (r * c) as f32;
            w[65 + 2 * (first + i)] = (r * s) as f32;
        }
    }
    // (GAME2, the region's houses) where the origin lies in the world, modulo 1024 m (what is laid over the world: Weather)
    for k in 0..3 {
        let v = fr.origin[k] / 1024.0;
        w[160 + k] = ((v - math::floor(v)) * 1024.0) as f32;
    }
    fr.stage.write(LOOK_AT, &w)?;
    if variant == Variant::Plain {
        return Ok(());
    }
    // the HDR passes tone map at their end; the scene's passes give linear light times the exposure
    lights[7] = 0.0;
    prepare_hdr(l, r, fr, variant)
}

/// the Hdr block, the exposure's state, the grading's table and their groups
fn prepare_hdr(l: &mut SceneLook, r: &mut Renderer, fr: &Frame, variant: Variant) -> Result<()> {
    let dev = r.dev.clone();
    let c = fr.camera;
    let rr = math::cross(c.forward, c.up);
    let depth = if fr.viewmodel { (0.5, 0.0) } else { (1.0, 0.0) };
    let block = c.view_block(fr.origin, depth);
    let mut w = [0f32; (HDR_BYTES / 4) as usize];
    let ortho = c.ortho.is_some() as u32 as f32;
    w[..4].copy_from_slice(&[rr[0] as f32, rr[1] as f32, rr[2] as f32, ortho]);
    w[4..8].copy_from_slice(&[c.up[0] as f32, c.up[1] as f32, c.up[2] as f32, fr.viewmodel as u32 as f32]);
    w[8..11].copy_from_slice(&[c.forward[0] as f32, c.forward[1] as f32, c.forward[2] as f32]);
    // (zz, zw, fx, fy from the view's block: floats 46, 47, 44, 45)
    w[12..16].copy_from_slice(&[block[46], block[47], block[44], block[45]]);
    if let Some(a) = &l.ao {
        w[16..20].copy_from_slice(&[a.radius, 1.0 / (a.falloff * a.radius), a.strength, a.steps as f32]);
        let (s, co) = math::sincos(core::f64::consts::PI / a.slices as f64);
        w[20..24].copy_from_slice(&[a.slices as f32, co as f32, s as f32, a.half as u32 as f32]);
        w[40..42].copy_from_slice(&[AO_REACH, a.thickness]);
        // (GAME2 wave 5) the tile's place by the frame's number: Bayer's order backwards, each place once in 16 frames
        let t = fr.turn & 15;
        w[42..44].copy_from_slice(&[(((t >> 1) & 1) | ((t >> 3) & 1) << 1) as f32, ((t & 1) | ((t >> 2) & 1) << 1) as f32]);
        // the first slice's direction by the pixel's place (hdr.wgsl indexes by bayer): turns of 0 .. pi / slices, an order
        // apart from the steps' jitter
        for i in 0..16u32 {
            let a2 = core::f64::consts::PI / a.slices as f64 * ((((i * 5 + 2) & 15) as f64 + 0.5) / 16.0 + golden(fr.turn));
            let (s2, c2) = math::sincos(a2);
            w[44 + 2 * i as usize] = c2 as f32;
            w[45 + 2 * i as usize] = s2 as f32;
        }
    }
    if let Some(b) = &l.bloom {
        w[24..28].copy_from_slice(&[b.threshold, b.knee, b.strength, b.radius]);
    }
    w[28] = fr.tonemap as u32 as f32;
    w[29] = l.lut.as_ref().map_or(0.0, |t| t.size as f32);
    w[30] = l.auto.is_some() as u32 as f32;
    if let Some(a) = &l.auto {
        let dt = match l.last_time {
            Some(t) if fr.time > t => fr.time - t,
            _ => 0.0,
        };
        let rate = |speed: f32| (1.0 - math::exp(-dt * speed as f64)) as f32;
        w[32..36].copy_from_slice(&[a.key, a.min, a.max, rate(a.speed_up)]);
        w[36..39].copy_from_slice(&[rate(a.speed_down), a.low, a.high]);
        l.last_time = Some(fr.time);
    } else {
        l.last_time = None;
    }
    fr.stage.write(HDR_AT, &w)?;
    // the exposure's state and the grading's table (a zero entry without one), group 1 of the passes
    let mut groups = false;
    if l.expo.is_none() {
        l.expo = Some(dev.create_buffer(&BufferDesc { size: EXPO_BYTES, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?);
        l.expo_fresh = true;
        groups = true;
    }
    let want = l.lut.as_ref().map_or(16, |t| t.data.len() as u64 * 16);
    if l.lut_buf.as_ref().is_none_or(|b| b.size() < want) {
        l.lut_buf = Some(dev.create_buffer(&BufferDesc { size: want, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?);
        l.lut_sent = false;
        groups = true;
    }
    if !l.lut_sent {
        if let (Some(t), Some(b)) = (&l.lut, &l.lut_buf) {
            let words: Vec<[f32; 4]> = t.data.iter().map(|c| [c[0], c[1], c[2], 0.0]).collect();
            // (a new buffer, not read by a frame before: the queue's write runs ahead of this frame's commands)
            dev.queue().write_buffer(b, 0, &words)?;
        }
        l.lut_sent = true;
    }
    if groups || l.frag_group.is_none() {
        let p = r.look.post.as_ref().ok_or(GpuError::Invalid("look: no HDR pipelines"))?;
        let (Some(e), Some(t)) = (&l.expo, &l.lut_buf) else { return Err(GpuError::Invalid("look: no buffers")) };
        let buf = |binding, buffer| BindEntry { binding, resource: Resource::Buffer { buffer, offset: 0, size: 0 } };
        l.frag_group = Some(dev.create_bind_group(&BindGroupDesc { layout: &p.frag1, entries: &[buf(1, t), buf(2, e)] })?);
        l.cs_group = Some(dev.create_bind_group(&BindGroupDesc { layout: &p.cs1, entries: &[buf(0, e)] })?);
    }
    let _ = variant;
    Ok(())
}

/// the grading's table changed: sent again with the next frame
pub(crate) fn lut_changed(l: &mut SceneLook) {
    l.lut_sent = false;
}

// ---------------------------------------------------------------- the renderer's part

/// the main pass's pipelines of a variant: [double-sided][alpha class (opaque, MASK)][mirrored]; the blended instances',
/// the terrain's; each made when a scene first needs it (Need)
#[derive(Default)]
pub(crate) struct Pipes {
    pub main: [[[Option<RenderPipeline>; 2]; 2]; 2],
    pub blend: Option<RenderPipeline>,
    /// (engine wave 1) seen through the air (fs_blend_look_air)
    pub blend_air: Option<RenderPipeline>,
    pub terrain: Option<RenderPipeline>,
    /// (GAME2, the region) with a map on it or holes in it (fs_terrain_ground, fs_terrain_ground_split)
    pub terrain_ground: Option<RenderPipeline>,
    /// (GAME2 wave 4b) impostors (fs_look_impostor, fs_look_split_impostor)
    pub impostor: Option<RenderPipeline>,
    /// (L2) the impostors in two passes: their coverage into the depth buffer alone (fs_look_impostor_cover, no colour written), then the
    /// lit pass of `impostor` where its depth is the one written (equal, not written again, the fragment shader unchanged): each pixel is
    /// shaded once, not once for every impostor drawn over it, and the picture is the same (hdr.rs, the camera's two phases)
    pub impostor_cover: Option<RenderPipeline>,
    pub impostor_lit: Option<RenderPipeline>,
    /// (GAME2, the region's woods) the same for MASK lists, [double-sided][mirrored]: their coverage (fs_look_mask_cover), their light where the
    /// depth is the one written
    pub mask_cover: [[Option<[RenderPipeline; 2]>; 2]; 2],
}

/// the renderer's: the detail table (a row per material slot), the pipelines of the variants, the HDR passes'
pub(crate) struct RendererLook {
    pub details: u32,
    rows: Vec<[u32; DETAIL_WORDS]>,
    tex: Vec<[u32; 5]>,
    descs: Vec<Option<Detail>>,
    pub buf: Buffer,
    cap: u32,
    dirty: Option<(u32, u32)>,
    pub up: Option<(Buffer, u64, u64)>,
    pub up_done: core::cell::Cell<bool>,
    pub plain: Option<Box<Pipes>>,
    pub hdr: Option<Box<Pipes>>,
    pub split: Option<Box<Pipes>>,
    pub post: Option<Box<crate::hdr::Post>>,
    /// (GAME2 wave 5) the passes of the anti-aliasing over time
    pub temporal: Option<Box<crate::temporal::Post>>,
    /// (engine wave 1) the passes of the air
    pub air: Option<Box<crate::air::Post>>,
    /// (GAME2, the river) water.rs
    pub water: Option<Box<crate::water::Post>>,
    modules: Option<Box<Modules>>,
    /// per depth attachment its images in linear light (hdr.rs)
    pub nodes: core::cell::OnceCell<Box<crate::hdr::Node>>,
}

/// the shader modules of look.wgsl's, look_terrain.wgsl's and hdr.wgsl's entry points (one each on Vulkan; one per source
/// in the browser)
pub(crate) struct Modules {
    pub fs_look: ShaderModule,
    pub fs_look_mask: ShaderModule,
    pub fs_look_split: ShaderModule,
    pub fs_look_split_mask: ShaderModule,
    pub fs_blend_look: ShaderModule,
    pub fs_blend_look_air: ShaderModule,
    pub vs_terrain: ShaderModule,
    pub fs_terrain_look: ShaderModule,
    pub fs_terrain_look_split: ShaderModule,
    /// (GAME2, the region) fs_terrain_ground, fs_terrain_ground_split
    pub fs_terrain_ground: [ShaderModule; 2],
    pub hdr: [ShaderModule; 10],
    /// (GAME2 wave 4b) fs_look_impostor, fs_look_split_impostor, (L2) fs_look_impostor_cover
    pub imp: [ShaderModule; 3],
    /// (GAME2, the region's woods) fs_look_mask_cover
    pub mask_cover: ShaderModule,
}

/// hdr.wgsl's entry points in the order of Modules::hdr
pub(crate) const HDR_ENTRIES: [&str; 10] = ["vs_hdr", "fs_ao", "fs_ao_blur", "fs_compose", "fs_down0", "fs_down", "fs_up", "fs_final", "cs_histogram", "cs_exposure"];

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> Result<Modules> {
    let m = |w: &[u32]| ShaderModule::from_spirv(dev, w);
    Ok(Modules {
        fs_look: m(crate::FS_LOOK_SPV)?,
        fs_look_mask: m(crate::FS_LOOK_MASK_SPV)?,
        fs_look_split: m(crate::FS_LOOK_SPLIT_SPV)?,
        fs_look_split_mask: m(crate::FS_LOOK_SPLIT_MASK_SPV)?,
        fs_blend_look: m(crate::FS_BLEND_LOOK_SPV)?,
        fs_blend_look_air: m(crate::FS_BLEND_LOOK_AIR_SPV)?,
        vs_terrain: m(crate::VS_TERRAIN_SPV)?,
        fs_terrain_look: m(crate::FS_TERRAIN_LOOK_SPV)?,
        fs_terrain_look_split: m(crate::FS_TERRAIN_LOOK_SPLIT_SPV)?,
        fs_terrain_ground: [m(crate::FS_TERRAIN_GROUND_SPV)?, m(crate::FS_TERRAIN_GROUND_SPLIT_SPV)?],
        hdr: [m(crate::VS_HDR_SPV)?, m(crate::FS_AO_SPV)?, m(crate::FS_AO_BLUR_SPV)?, m(crate::FS_COMPOSE_SPV)?, m(crate::FS_DOWN0_SPV)?, m(crate::FS_DOWN_SPV)?,
              m(crate::FS_UP_SPV)?, m(crate::FS_FINAL_SPV)?, m(crate::CS_HISTOGRAM_SPV)?, m(crate::CS_EXPOSURE_SPV)?],
        imp: [m(crate::FS_LOOK_IMPOSTOR_SPV)?, m(crate::FS_LOOK_SPLIT_IMPOSTOR_SPV)?, m(crate::FS_LOOK_IMPOSTOR_COVER_SPV)?],
        mask_cover: m(crate::FS_LOOK_MASK_COVER_SPV)?,
    })
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> Result<Modules> {
    let l = ShaderModule::from_wgsl(dev, crate::LOOK_WGSL)?;
    let t = ShaderModule::from_wgsl(dev, crate::TERRAIN_LOOK_WGSL)?;
    let g = ShaderModule::from_wgsl(dev, crate::GROUND_WGSL)?;
    let h = ShaderModule::from_wgsl(dev, crate::HDR_WGSL)?;
    Ok(Modules {
        fs_look: l.clone(),
        fs_look_mask: l.clone(),
        fs_look_split: l.clone(),
        fs_look_split_mask: l.clone(),
        fs_blend_look: l.clone(),
        fs_blend_look_air: l.clone(),
        imp: [l.clone(), l.clone(), l.clone()],
        mask_cover: l,
        vs_terrain: t.clone(),
        fs_terrain_look: t.clone(),
        fs_terrain_look_split: t,
        fs_terrain_ground: [g.clone(), g],
        hdr: [h.clone(), h.clone(), h.clone(), h.clone(), h.clone(), h.clone(), h.clone(), h.clone(), h.clone(), h],
    })
}

impl RendererLook {
    pub(crate) fn new(dev: &Device) -> Result<RendererLook> {
        Ok(RendererLook { details: 0, rows: Vec::new(), tex: Vec::new(), descs: Vec::new(), buf: details_buffer(dev, 64)?, cap: 64, dirty: None, up: None,
                          up_done: core::cell::Cell::new(true), plain: None, hdr: None, split: None, post: None, temporal: None, air: None, water: None, modules: None, nodes: core::cell::OnceCell::new() })
    }

    pub(crate) fn pipes(&self, v: Variant) -> Option<&Pipes> {
        match v {
            Variant::Plain => self.plain.as_deref(),
            Variant::Hdr => self.hdr.as_deref(),
            Variant::Split => self.split.as_deref(),
        }
    }

    /// the blended instances' pipeline of a variant (Split draws them after the composition, into the HDR image: Hdr's)
    pub(crate) fn blend(&self, v: Variant, air: bool) -> Option<&RenderPipeline> {
        match v {
            Variant::Plain => self.plain.as_ref().and_then(|p| p.blend.as_ref()),
            _ if air => self.hdr.as_ref().and_then(|p| p.blend_air.as_ref()),
            _ => self.hdr.as_ref().and_then(|p| p.blend.as_ref()),
        }
    }
}

/// the detail table's buffer for cap rows
fn details_buffer(dev: &Device, cap: u32) -> Result<Buffer> {
    dev.create_buffer(&BufferDesc { size: cap as u64 * DETAIL_BYTES, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })
}

/// a material slot's detail row (zeros: none; its textures' users counted)
pub(crate) fn set_detail(r: &mut Renderer, slot: usize, d: Option<&Detail>) -> Result<()> {
    let row = match d {
        Some(d) => d.words(&r.textures)?,
        None => [0; DETAIL_WORDS],
    };
    let tex = d.map_or([u32::MAX; 5], |d| d.textures());
    while r.look.rows.len() <= slot {
        r.look.rows.push([0; DETAIL_WORDS]);
        r.look.tex.push([u32::MAX; 5]);
        r.look.descs.push(None);
    }
    let old = r.look.tex[slot];
    r.textures.use_all(&old, false);
    r.textures.use_all(&tex, true);
    let l = &mut r.look;
    let had = l.descs[slot].is_some();
    l.tex[slot] = tex;
    l.rows[slot] = row;
    l.descs[slot] = d.copied();
    if had != d.is_some() {
        l.details = if had { l.details - 1 } else { l.details + 1 };
    }
    let i = slot as u32;
    l.dirty = Some(l.dirty.map_or((i, i + 1), |(a, b)| (a.min(i), b.max(i + 1))));
    Ok(())
}

/// a removed material's row goes (its textures lose a user)
pub(crate) fn drop_detail(r: &mut Renderer, slot: usize) {
    if r.look.descs.get(slot).is_some_and(|d| d.is_some()) {
        let _ = set_detail(r, slot, None);
    }
}

/// the detail of a material's slot (set_material keeps it)
pub(crate) fn detail_of(r: &Renderer, slot: usize) -> Option<Detail> {
    r.look.descs.get(slot).copied().flatten()
}

/// (Renderer::prepare_materials) the rows that changed for the next frame's commands, a larger buffer when the table grew
/// (group 2 then binds it anew)
pub(crate) fn prepare_details(r: &mut Renderer, resend: bool) -> Result<u64> {
    let dev = r.dev.clone();
    let l = &mut r.look;
    if (!l.up_done.get() || resend) && !l.rows.is_empty() {
        l.dirty = Some((0, l.rows.len() as u32));
    }
    let n = l.rows.len() as u32;
    if n > l.cap {
        l.cap = n.max(l.cap * 2);
        l.buf = details_buffer(&dev, l.cap)?;
        l.dirty = if n > 0 { Some((0, n)) } else { None };
        r.shadow.set_details(&dev, &r.look.buf)?;
    }
    let l = &mut r.look;
    let Some((a, b)) = l.dirty.take() else { return Ok(0) };
    let size = (b - a) as u64 * DETAIL_BYTES;
    let up = dev.create_buffer(&BufferDesc { size, usage: BufferUsage::NONE, memory: MemoryKind::Upload })?;
    up.write(0, &l.rows[a as usize..b as usize])?;
    l.up = Some((up, a as u64 * DETAIL_BYTES, size));
    l.up_done.set(false);
    Ok(size)
}

impl Renderer {
    /// (look) the pipelines a scene of this variant needs (need), those the renderer does not have yet
    pub(crate) fn look_pipelines(&mut self, v: Variant, need: &Need) -> Result<()> {
        if self.look.modules.is_none() {
            self.look.modules = Some(Box::new(modules(&self.dev)?));
        }
        if v != Variant::Plain && self.look.post.is_none() {
            let m = self.look.modules.as_deref().ok_or(GpuError::Invalid("look: no modules"))?;
            self.look.post = Some(Box::new(crate::hdr::Post::new(self, m)?));
        }
        // (Split draws its blended instances with Hdr's pipeline)
        if v == Variant::Split {
            self.make_pipes(Variant::Split, &Need { blend: false, blend_air: false, ..*need })?;
            if need.blend || need.blend_air {
                self.make_pipes(Variant::Hdr, &Need { blend: need.blend, blend_air: need.blend_air, ..Need::default() })?;
            }
            return Ok(());
        }
        self.make_pipes(v, need)
    }

    /// (GAME2 wave 5) the passes of the anti-aliasing over time (the HDR passes are there: look_pipelines)
    fn temporal_pipelines(&mut self) -> Result<()> {
        if self.look.temporal.is_none() {
            let (Some(m), Some(p)) = (self.look.modules.as_deref(), self.look.post.as_deref()) else { return Err(GpuError::Invalid("look: no HDR pipelines")) };
            self.look.temporal = Some(Box::new(crate::temporal::Post::new(self, &m.hdr[0], &p.frag1)?));
        }
        Ok(())
    }

    /// (engine wave 1) the passes of the air (the HDR passes are there: look_pipelines)
    fn air_pipelines(&mut self) -> Result<()> {
        if self.look.air.is_none() {
            let (Some(m), Some(p)) = (self.look.modules.as_deref(), self.look.post.as_deref()) else { return Err(GpuError::Invalid("look: no HDR pipelines")) };
            self.look.air = Some(Box::new(crate::air::Post::new(self, p, &m.hdr[0])?));
        }
        Ok(())
    }

    /// (GAME2, the river) the water's passes (the air's are there)
    pub(crate) fn water_pipelines(&mut self) -> Result<()> {
        let (Some(a), Some(m)) = (self.look.air.as_deref(), self.look.modules.as_deref()) else { return Err(GpuError::Invalid("Scene::set_water: the scene has no air (Scene::set_air)")) };
        self.look.water = Some(Box::new(crate::water::Post::new(self, a, &m.hdr[0])?));
        Ok(())
    }

    /// the pipelines of variant v in need that the renderer does not have yet
    fn make_pipes(&mut self, v: Variant, need: &Need) -> Result<()> {
        let mut todo = *need;
        if let Some(p) = self.look.pipes(v) {
            for (d, row) in todo.main.iter_mut().enumerate() {
                for (c, pair) in row.iter_mut().enumerate() {
                    for (k, want) in pair.iter_mut().enumerate() {
                        *want = *want && p.main[d][c][k].is_none();
                    }
                }
            }
            todo.blend = todo.blend && p.blend.is_none();
            todo.blend_air = todo.blend_air && p.blend_air.is_none();
            todo.terrain = todo.terrain && p.terrain.is_none();
            todo.terrain_ground = todo.terrain_ground && p.terrain_ground.is_none();
            todo.impostor = todo.impostor && p.impostor.is_none();
        }
        if !todo.blend && !todo.blend_air && !todo.terrain && !todo.terrain_ground && !todo.impostor && todo.main.iter().flatten().flatten().all(|w| !*w) {
            return Ok(());
        }
        if todo.terrain || todo.terrain_ground {
            self.terrain_pipelines()?;
        }
        let m = self.look.modules.as_deref().ok_or(GpuError::Invalid("look: no modules"))?;
        let dev = &self.dev;
        let enc = v == Variant::Plain && self.desc.encodes_srgb();
        let color = if v == Variant::Plain { self.desc.color } else { Format::Rgba16Float };
        let one = [ColorTarget { format: color, blend: None, write_mask: 0xF }];
        let two = [ColorTarget { format: Format::Rgba16Float, blend: None, write_mask: 0xF }, ColorTarget { format: Format::Rgba16Float, blend: None, write_mask: 0xF }];
        let targets: &[ColorTarget] = if v == Variant::Split { &two } else { &one };
        let (fs, fs_mask, entry, entry_mask) = if v == Variant::Split {
            (&m.fs_look_split, &m.fs_look_split_mask, "fs_look_split", "fs_look_split_mask")
        } else {
            (&m.fs_look, &m.fs_look_mask, "fs_look", "fs_look_mask")
        };
        let pipe = |class: AlphaClass, front_cw: bool, double: bool| -> Result<RenderPipeline> {
            let mut constants: Vec<Constant> = Vec::new();
            if enc {
                constants.push(Constant { id: 0, value: 1.0 });
            }
            if double {
                constants.push(Constant { id: 1, value: 1.0 });
            } else if class == AlphaClass::Mask {
                // (GAME2, the region's houses) the lists windows with rooms are in
                constants.push(Constant { id: 10, value: 1.0 });
            }
            let fragment = match class {
                AlphaClass::Mask => ShaderStage { module: fs_mask, entry: entry_mask, constants: &constants },
                _ => ShaderStage { module: fs, entry, constants: &constants },
            };
            // ((GAME2, the region's trees) MASK, double-sided: leaves' cards)
            let cards: &[Constant] = if double && class == AlphaClass::Mask { &[Constant { id: 9, value: 1.0 }] } else { &[] };
            look_pipeline(dev, &self.draw_pl, ShaderStage { module: &self.md.vs, entry: "vs", constants: cards }, fragment, targets, double, front_cw)
        };
        let mut main: [[[Option<RenderPipeline>; 2]; 2]; 2] = Default::default();
        for (d, row) in main.iter_mut().enumerate() {
            for (c, pair) in row.iter_mut().enumerate() {
                for (k, slot) in pair.iter_mut().enumerate() {
                    if todo.main[d][c][k] {
                        let class = if c == 0 { AlphaClass::Opaque } else { AlphaClass::Mask };
                        *slot = Some(pipe(class, k == 1, d == 1)?);
                    }
                }
            }
        }
        // (GAME2, the region's woods) MASK lists in two passes
        let mut mask_cover: [[Option<[RenderPipeline; 2]>; 2]; 2] = Default::default();
        for (i, slot) in mask_cover.iter_mut().flatten().enumerate() {
            let (d, k) = (i / 2, i % 2);
            if !todo.main[d][1][k] {
                continue;
            }
            let made = |fragment: ShaderStage, targets: &[ColorTarget], depth: DepthState| dev.create_render_pipeline(&RenderPipelineDesc {
                layout: &self.draw_pl,
                vertex: ShaderStage { module: &self.md.vs, entry: "vs", constants: if d == 1 { &[Constant { id: 9, value: 1.0 }] } else { &[] } },
                fragment: Some(fragment),
                buffers: &[],
                topology: Topology::Triangles,
                cull: if d == 1 { Cull::None } else { Cull::Back },
                front_cw: k == 1,
                targets,
                depth: Some(depth),
            });
            let silent: Vec<ColorTarget> = targets.iter().map(|t| ColorTarget { write_mask: 0, ..*t }).collect();
            let mut constants = Vec::new();
            constants.push(Constant { id: if d == 1 { 1 } else { 10 }, value: 1.0 });
            if enc {
                constants.push(Constant { id: 0, value: 1.0 });
            }
            *slot = Some([made(ShaderStage::new(&m.mask_cover, "fs_look_mask_cover"), &silent, DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater })?,
                          made(ShaderStage { module: fs_mask, entry: entry_mask, constants: &constants }, targets, DepthState { format: Format::Depth32Float, write: false, compare: Compare::Equal })?]);
        }
        // the blended instances (premultiplied, the depth tested and not written); Split's are never drawn (Hdr's draw them)
        let benc: &[Constant] = if enc { &[Constant { id: 0, value: 1.0 }] } else { &[] };
        let blended = |want: bool, module: &ShaderModule, entry: &'static str| -> Result<Option<RenderPipeline>> {
            if !want {
                return Ok(None);
            }
            Ok(Some(dev.create_render_pipeline(&RenderPipelineDesc {
                layout: &self.blend_pl,
                vertex: ShaderStage::new(&self.md.vs_blend, "vs_blend"),
                fragment: Some(ShaderStage { module, entry, constants: benc }),
                buffers: &[],
                topology: Topology::Triangles,
                cull: Cull::None,
                front_cw: false,
                targets: &[ColorTarget { format: color, blend: Some(Blend::PREMULTIPLIED), write_mask: 0xF }],
                depth: Some(DepthState { format: Format::Depth32Float, write: false, compare: Compare::Greater }),
            })?))
        };
        let blend = blended(todo.blend, &m.fs_blend_look, "fs_blend_look")?;
        let blend_air = blended(todo.blend_air, &m.fs_blend_look_air, "fs_blend_look_air")?;
        let terrain = |want: bool, ground: bool| -> Result<Option<RenderPipeline>> { Ok(match (&self.terrain, want) {
            (Some(t), true) => {
                let tl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&t.layout, &self.textures.layout, &self.shadow.layout], push_constants: 4 })?;
                let (module, entry) = if v == Variant::Split { (&m.fs_terrain_look_split, "fs_terrain_look_split") } else { (&m.fs_terrain_look, "fs_terrain_look") };
                let (module, entry) = if !ground { (module, entry) } else if v == Variant::Split { (&m.fs_terrain_ground[1], "fs_terrain_ground_split") } else { (&m.fs_terrain_ground[0], "fs_terrain_ground") };
                let tenc: &[Constant] = if enc { &[Constant { id: 0, value: 1.0 }] } else { &[] };
                Some(dev.create_render_pipeline(&RenderPipelineDesc {
                    layout: &tl,
                    vertex: ShaderStage::new(&m.vs_terrain, "vs_terrain"),
                    fragment: Some(ShaderStage { module, entry, constants: tenc }),
                    buffers: &[],
                    topology: Topology::Triangles,
                    cull: Cull::Back,
                    front_cw: false,
                    targets,
                    depth: Some(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }),
                })?)
            }
            _ => None,
        }) };
        let (terrain, terrain_ground) = (terrain(todo.terrain, false)?, terrain(todo.terrain_ground, true)?);
        // (GAME2 wave 4b) impostors: both faces, look.wgsl's fragment shader of the variant
        let impostor = if !todo.impostor {
            None
        } else {
            let (module, entry) = if v == Variant::Split { (&m.imp[1], "fs_look_split_impostor") } else { (&m.imp[0], "fs_look_impostor") };
            let ienc: &[Constant] = if enc { &[Constant { id: 0, value: 1.0 }] } else { &[] };
            let lit = |depth: DepthState, targets: &[ColorTarget], fragment: ShaderStage| dev.create_render_pipeline(&RenderPipelineDesc {
                layout: &self.draw_pl,
                vertex: ShaderStage::new(&self.md.imp[0], "vs_impostor"),
                fragment: Some(fragment),
                buffers: &[],
                topology: Topology::Triangles,
                cull: Cull::None,
                front_cw: false,
                targets,
                depth: Some(depth),
            });
            // (L2) the coverage alone (no colour written), then the light where the depth is the coverage's
            let silent: Vec<ColorTarget> = targets.iter().map(|t| ColorTarget { write_mask: 0, ..*t }).collect();
            let cover = lit(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }, &silent,
                            ShaderStage::new(&m.imp[2], "fs_look_impostor_cover"))?;
            let equal = lit(DepthState { format: Format::Depth32Float, write: false, compare: Compare::Equal }, targets, ShaderStage { module, entry, constants: ienc })?;
            Some((look_pipeline(dev, &self.draw_pl, ShaderStage::new(&self.md.imp[0], "vs_impostor"), ShaderStage { module, entry, constants: ienc }, targets, true, false)?, cover, equal))
        };
        let slot = match v {
            Variant::Plain => &mut self.look.plain,
            Variant::Hdr => &mut self.look.hdr,
            Variant::Split => &mut self.look.split,
        };
        let p = slot.get_or_insert_with(Default::default);
        if let Some((one, cover, lit)) = impostor {
            p.impostor = Some(one);
            p.impostor_cover = Some(cover);
            p.impostor_lit = Some(lit);
        }
        for (d, row) in main.into_iter().enumerate() {
            for (c, pair) in row.into_iter().enumerate() {
                for (k, made) in pair.into_iter().enumerate() {
                    if made.is_some() {
                        p.main[d][c][k] = made;
                    }
                }
            }
        }
        for (i, made) in mask_cover.into_iter().flatten().enumerate() {
            if made.is_some() {
                p.mask_cover[i / 2][i % 2] = made;
            }
        }
        if blend.is_some() {
            p.blend = blend;
        }
        if blend_air.is_some() {
            p.blend_air = blend_air;
        }
        if terrain.is_some() {
            p.terrain = terrain;
        }
        if terrain_ground.is_some() {
            p.terrain_ground = terrain_ground;
        }
        Ok(())
    }
}

/// a main pass's pipeline of look.wgsl (as lib.rs main_pipeline makes fs's): vertex is the stage that places the instances
fn look_pipeline(dev: &Device, layout: &PipelineLayout, vertex: ShaderStage, fragment: ShaderStage, targets: &[ColorTarget], double: bool, front_cw: bool) -> Result<RenderPipeline> {
    dev.create_render_pipeline(&RenderPipelineDesc {
        layout,
        vertex,
        fragment: Some(fragment),
        buffers: &[],
        topology: Topology::Triangles,
        cull: if double { Cull::None } else { Cull::Back },
        front_cw,
        targets,
        depth: Some(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }),
    })
}

// ---------------------------------------------------------------- the scene's setters

impl crate::Scene {
    /// (GAME2 wave 2b) ambient occlusion on the ambient and sky light (Ao); None: none.  The scene is then drawn in linear
    /// light, the direct and the ambient light apart, and the HDR passes follow (docs/RENDER3D.md "Das Bild von Stil 1").
    /// The depth attachment must be sampled (the renderer's own is); Invalid for values out of range
    pub fn set_ao(&mut self, ao: Option<&Ao>) -> Result<()> {
        if let Some(a) = ao {
            a.check()?;
        }
        self.look.ao = ao.copied();
        Ok(())
    }

    pub fn ao(&self) -> Option<Ao> {
        self.look.ao
    }

    /// (GAME2 wave 2b) the sun's shadows soft (SoftShadows); None: the 3 x 3 filter as before
    pub fn set_soft_shadows(&mut self, s: Option<&SoftShadows>) -> Result<()> {
        if let Some(s) = s {
            s.check()?;
        }
        self.look.soft = s.copied();
        Ok(())
    }

    pub fn soft_shadows(&self) -> Option<SoftShadows> {
        self.look.soft
    }

    /// (GAME2 wave 2b) bloom (Bloom); None: none
    pub fn set_bloom(&mut self, b: Option<&Bloom>) -> Result<()> {
        if let Some(b) = b {
            b.check()?;
        }
        self.look.bloom = b.copied();
        Ok(())
    }

    pub fn bloom(&self) -> Option<Bloom> {
        self.look.bloom
    }

    /// (GAME2 wave 2b) the exposure from the image (AutoExposure), on top of Scene::exposure; None: that one alone.  A new
    /// setting starts again from its first frame
    pub fn set_auto_exposure(&mut self, a: Option<&AutoExposure>) -> Result<()> {
        if let Some(a) = a {
            a.check()?;
        }
        if a.is_some() && self.look.auto.is_none() {
            self.look.expo_fresh = self.look.expo.is_some();
            self.look.last_time = None;
        }
        self.look.auto = a.copied();
        Ok(())
    }

    pub fn auto_exposure(&self) -> Option<AutoExposure> {
        self.look.auto
    }

    /// (GAME2 wave 2b) a grading table after the tone mapper (Lut, Grade::lut); None: none
    pub fn set_grading(&mut self, lut: Option<&Lut>) -> Result<()> {
        self.look.lut = lut.cloned();
        // (a new buffer: frames in flight keep reading the old table)
        self.look.lut_buf = None;
        lut_changed(&mut self.look);
        Ok(())
    }

    pub fn grading(&self) -> Option<&Lut> {
        self.look.lut.as_ref()
    }

    /// (GAME2 wave 2b) the ambient light as a sky light (SkyLight); None: Sun::ambient or the environment as before
    pub fn set_sky_light(&mut self, s: Option<&SkyLight>) -> Result<()> {
        if let Some(s) = s {
            s.check()?;
        }
        self.look.sky = s.copied();
        Ok(())
    }

    pub fn sky_light(&self) -> Option<SkyLight> {
        self.look.sky
    }

    /// (GAME2 wave 5) the textures' mip levels shifted by `levels` (-4 ..= 12; 0: as the derivatives say; above 0 softer: with 12
    /// every texture its mean colour).  Antialias::Temporal adds its own (Temporal::mip_bias).  Drawn by look.wgsl's pipelines,
    /// like the settings above; outside the range: clamped
    pub fn set_texture_bias(&mut self, levels: f32) {
        self.look.bias = if levels.is_finite() { levels.clamp(-4.0, 12.0) } else { 0.0 };
    }

    pub fn texture_bias(&self) -> f32 {
        self.look.bias
    }

    /// (GAME2 wave 5) a normal map's mip levels keep the roughness: where a texel's normals point many ways (the mean of them is
    /// shorter than 1), the highlight is as wide as theirs together, instead of one sharp glint that jumps from pixel to pixel.
    /// false at first (as before)
    pub fn set_normal_spread(&mut self, on: bool) {
        self.look.variance = on;
    }

    pub fn normal_spread(&self) -> bool {
        self.look.variance
    }

    /// (GAME2 wave 2b; tests) the automatic exposure's state on the GPU: f32 exposure, its goal, the mean log2 luminance, u32
    /// frames seen, then 128 bins (zeroed after each frame), None before the first frame that had one
    pub fn exposure_buffer(&self) -> Option<&Buffer> {
        self.look.expo.as_ref()
    }

    /// (GAME2 wave 2b; tests) how the last prepare draws the scene: 0 as before, 1 look.wgsl into the target, 2 in linear
    /// light with the HDR passes, 3 the same with the light apart for ambient occlusion
    pub fn look_path(&self) -> u32 {
        match self.look.variant {
            None => 0,
            Some(Variant::Plain) => 1,
            Some(Variant::Hdr) => 2,
            Some(Variant::Split) => 3,
        }
    }
}
