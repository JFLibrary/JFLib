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
//
// The classes (measured with game 1 in 1080p, docs/GAME1.md "Messwerte"): Intel's HD and UHD Graphics (generations 9
// to 12 with up to 32 execution units) draw a frame of game 1 in 18 to 28 ms with 4 x 2048 shadows and reach 60 frames
// a second only with 2 x 1024 and 75 %; Intel's Iris Xe holds 60 with either, the cheaper shadows save it 40 % of its
// time; discrete GPUs (an NVIDIA T500 at the low end) stay far above.

use gpu::{AdapterInfo, AdapterKind, Device, Level};

use crate::shadow::Shadows;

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
}

impl Quality {
    /// the defaults of a class on a device of this level: High as Shadows::for_level (4 x 2048 on Voll, 2 x 1024 on
    /// Basis), Medium 2 x 1024 (Shadows::BASIS), Low and Software 2 x 1024 at 75 %
    pub const fn for_class(class: GpuClass, level: Level) -> Quality {
        let (shadows, scale) = match class {
            GpuClass::High => (Shadows::for_level(level), 1.0),
            GpuClass::Medium => (Shadows::BASIS, 1.0),
            GpuClass::Low | GpuClass::Software => (Shadows::BASIS, 0.75),
        };
        Quality { class, shadows: Some(shadows), scale }
    }

    /// the defaults of an adapter on a device of this level
    pub fn for_adapter(info: &AdapterInfo, level: Level) -> Quality {
        Quality::for_class(GpuClass::of(info), level)
    }

    /// the defaults of this device
    pub fn of(dev: &Device) -> Quality {
        Quality::for_adapter(dev.info(), dev.level())
    }
}
