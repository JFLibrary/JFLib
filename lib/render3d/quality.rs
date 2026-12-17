// quality -- (G7h) what a GPU can afford by default (docs/RENDER3D.md "Qualität nach der GPU"): a class from what the
// adapter says about itself, and the settings of a game that follow from it.  Nothing here changes a scene: an app
// takes the hint for its "automatic" settings, and what Shadows::for_level gives stays what it was.
//
//   GpuClass::of(&info)          Software, Low, Medium or High: the adapter's kind, its vendor and its name (in the
//                                browser, which names no kind, its vendor and architecture)
//   Quality::of(&device)         the device's class and its defaults: the sun's shadows (never more than
//                                Shadows::for_level of the device's level) and the scene's size against the target's
//   Quality::for_adapter(&info, level), Quality::for_class(class, level)   the same without a device (tests, a choice
//                                made before the device)
//   (GAME2 wave 2b) Quality::ao, soft_shadows, bloom: what the class affords of the picture of style 1 (look.rs): the
//                                occlusion's resolution and samples, the soft filter's taps, the bloom; the look's own values
//                                (radius, sun disc, strength) are a start an app sets to its taste, the costs stay
//
// The classes (measured with game 1 in 1080p, docs/GAME1.md "Messwerte"): Intel's HD and UHD Graphics (generations 9
// to 12 with up to 32 execution units) draw a frame of game 1 in 18 to 28 ms with 4 x 2048 shadows and reach 60 frames
// a second only with 2 x 1024 and 75 %; Intel's Iris Xe holds 60 with either, the cheaper shadows save it 40 % of its
// time; discrete GPUs (an NVIDIA T500 at the low end) stay far above.

use gpu::{AdapterInfo, AdapterKind, Device, Level};

use crate::look::{Ao, Bloom, SoftShadows};
use crate::post::Antialias;
use crate::shadow::Shadows;
use crate::smoke::SmokeDetail;

/// how much a GPU can draw, as far as it says (GpuClass::of)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum GpuClass {
    /// a rasteriser on the CPU: llvmpipe, lavapipe, SwiftShader, WARP, the browser's fallback adapter
    Software,
    /// the weakest GPUs a game runs on: Intel's HD and UHD Graphics (in the browser Intel's generation 9 and older)
    Low,
    /// the other integrated GPUs (Intel Iris, Xe and Arc integrated, AMD's APUs, Apple's, phones') and virtual ones
    Medium,
    /// discrete GPUs, and those that do not say what they are (most adapters in a browser)
    High,
}

/// an ASCII-case-insensitive search (the names are ASCII where it matters)
fn has(hay: &str, needle: &str) -> bool {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    n.is_empty() || h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

impl GpuClass {
    /// the class of an adapter (see the variants)
    pub fn of(info: &AdapterInfo) -> GpuClass {
        let name = info.name.as_str();
        if info.kind == AdapterKind::Cpu || ["llvmpipe", "lavapipe", "softpipe", "swiftshader", "microsoft basic render"].iter().any(|s| has(name, s)) {
            return GpuClass::Software;
        }
        // Intel (Metal names every vendor "Apple": the name tells), integrated or not saying
        let intel = info.vendor == "Intel" || info.vendor_id == 0x8086 || has(name, "intel");
        if intel && info.kind != AdapterKind::Discrete {
            // "HD Graphics 610", "UHD Graphics 615", "UHD Graphics 770" (Vulkan, Metal, D3D names alike); the browser
            // names the architecture: Dawn's "gen-7" .. "gen-9" (gen-11, gen-12lp, xe-lpg and later are Iris class)
            let arch = if info.backend == "WebGPU" { info.driver_info.as_str() } else { "" };
            let old = ["gen-7", "gen-8", "gen-9"].iter().any(|g| arch.eq_ignore_ascii_case(g));
            return if has(name, "hd graphics") || old { GpuClass::Low } else { GpuClass::Medium };
        }
        match info.kind {
            AdapterKind::Discrete => GpuClass::High,
            AdapterKind::Integrated | AdapterKind::Virtual => GpuClass::Medium,
            // (the browser says no kind: integrated by vendor, the rest as discrete; the level Basis keeps them modest)
            _ if ["Apple", "ARM", "Qualcomm", "Imagination", "Samsung"].contains(&info.vendor) => GpuClass::Medium,
            _ => GpuClass::High,
        }
    }
}

/// (GAME2 wave 2b) the look's own values in Quality's defaults: the occlusion's radius (m), the sun's disc (radians across),
/// the bloom's strength
const LOOK_AO_RADIUS: f32 = 1.0;
const LOOK_SUN_ANGLE: f32 = 0.02;
const LOOK_BLOOM: f32 = 0.12;

/// a GPU's defaults (Quality::of): its class, the sun's shadows, the scene's size
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Quality {
    pub class: GpuClass,
    /// the sun's shadows (Scene::set_shadows; None: none)
    pub shadows: Option<Shadows>,
    /// the scene's width and height against the target's (0 < scale <= 1; below 1 the app draws the scene into a
    /// smaller image and stretches it over the target, as game 1's setting "Auflösung" does)
    pub scale: f64,
    /// (GAME2 wave 2b) ambient occlusion (Scene::set_ao): High at full resolution, 3 slices of 4 steps; Medium at half, 2 of
    /// 3; Low and Software none
    pub ao: Option<Ao>,
    /// (GAME2 wave 2b) soft shadows (Scene::set_soft_shadows): High 16 taps and a search of 12, Medium 12 and 8, Low 8 and 6
    /// (penumbras up to 12 texels), Software none (the 3 x 3 filter)
    pub soft_shadows: Option<SoftShadows>,
    /// (GAME2 wave 2b) bloom (Scene::set_bloom): High 6 levels, Medium 5, Low and Software none
    pub bloom: Option<Bloom>,
    /// (GAME2 wave 5) the anti-aliasing (Scene::set_antialias): over time on High and Medium, FXAA on Low, Software and in a
    /// browser (the level Basis without Vulkan)
    pub antialias: Antialias,
    /// (GAME2 wave 5) the samples along a slanted texture (Renderer::set_anisotropy): High 8, Medium 4, Low 2, Software 1
    pub anisotropy: u16,
    /// (GAME2 engine wave 1) how many plants (Scene::set_plant_share): High 1, Medium 0.6, Low 0.4, Software 0 (none)
    pub plants: f32,
    /// (GAME2 engine wave 1) texels a side of the maps of the sun's shadows beyond the cascades (FarShadows::with_size): High 1024,
    /// Medium 512, Low and Software 0 (none)
    pub far_shadows: u32,
    /// (engine wave 1) smoke, dust and fire (Scene::set_smoke): High 128 texels a picture, Medium and Low 64 with fewer puffs, Software none
    /// (ready-made effects then emit plain discs: effects.rs)
    pub smoke: Option<SmokeDetail>,
}

impl Quality {
    /// the defaults of a class on a device of this level: High as Shadows::for_level (4 x 2048 on Voll, 2 x 1024 on
    /// Basis), Medium 2 x 1024 (Shadows::BASIS), Low and Software 2 x 1024 at 75 %; (GAME2 wave 2b) the picture's parts as
    /// the fields say
    pub const fn for_class(class: GpuClass, level: Level) -> Quality {
        let (shadows, scale) = match class {
            GpuClass::High => (Shadows::for_level(level), 1.0),
            GpuClass::Medium => (Shadows::BASIS, 1.0),
            GpuClass::Low | GpuClass::Software => (Shadows::BASIS, 0.75),
        };
        let (ao, soft, bloom) = match class {
            GpuClass::High => (Some(Ao::new(LOOK_AO_RADIUS)), Some(SoftShadows::new(LOOK_SUN_ANGLE)), Some(Bloom::new(LOOK_BLOOM))),
            GpuClass::Medium => (Some(Ao { half: true, slices: 2, steps: 3, ..Ao::new(LOOK_AO_RADIUS) }),
                                 Some(SoftShadows { taps: 12, search: 8, ..SoftShadows::new(LOOK_SUN_ANGLE) }), Some(Bloom { levels: 5, ..Bloom::new(LOOK_BLOOM) })),
            GpuClass::Low => (None, Some(SoftShadows { taps: 8, search: 6, max_texels: 12.0, ..SoftShadows::new(LOOK_SUN_ANGLE) }), None),
            GpuClass::Software => (None, None, None),
        };
        let (antialias, anisotropy) = match class {
            GpuClass::High => (Antialias::Temporal, 8),
            GpuClass::Medium => (Antialias::Temporal, 4),
            GpuClass::Low => (Antialias::Fxaa, 2),
            GpuClass::Software => (Antialias::Fxaa, 1),
        };
        let plants = match class {
            GpuClass::High => 1.0,
            GpuClass::Medium => 0.6,
            GpuClass::Low => 0.4,
            GpuClass::Software => 0.0,
        };
        let far_shadows = match class {
            GpuClass::High => 1024,
            GpuClass::Medium => 512,
            GpuClass::Low | GpuClass::Software => 0,
        };
        let smoke = match class {
            GpuClass::High => Some(SmokeDetail::new()),
            GpuClass::Medium => Some(SmokeDetail { tile: 64, cover: 8.0, share: 0.7, ..SmokeDetail::new() }),
            GpuClass::Low => Some(SmokeDetail { tile: 64, frames: 12, cover: 4.0, share: 0.45, ..SmokeDetail::new() }),
            GpuClass::Software => None,
        };
        Quality { class, shadows: Some(shadows), scale, ao, soft_shadows: soft, bloom, antialias, anisotropy, plants, far_shadows, smoke }
    }

    /// the defaults of an adapter on a device of this level
    pub fn for_adapter(info: &AdapterInfo, level: Level) -> Quality {
        let mut q = Quality::for_class(GpuClass::of(info), level);
        // (GAME2 wave 5) a browser does not say what its GPU is: the cheap one
        if info.backend == "WebGPU" {
            q.antialias = Antialias::Fxaa;
        }
        q
    }

    /// the defaults of this device
    pub fn of(dev: &Device) -> Quality {
        Quality::for_adapter(dev.info(), dev.level())
    }
}
