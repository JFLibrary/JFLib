// qualitytest -- (G7h) render3d::Quality and GpuClass: render3dtest --test quality, and in the browser (web.rs) the same
// table and the browser's own adapter
//
//   table      without a GPU: the adapters of the measurements as each backend names them (Vulkan under Windows and Mesa,
//              Metal, the browser) and the class each gets; every class on both levels: its shadows and resolution, never
//              more than Shadows::for_level of the level, which stays what it was (4 x 2048 on Voll, 2 x 1024 on Basis)
//   device     every adapter this machine has: its class from its own kind and name (a CPU rasteriser Software, a
//              discrete GPU High), and on its device and on one limited to Basis Quality::of as for_adapter says

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use gpu::{AdapterInfo, AdapterKind as K, Device, Level};
use render3d::{GpuClass, Quality, Shadows};

/// an adapter as a backend describes it
fn adapter(name: &str, vendor: &'static str, vendor_id: u32, kind: K, backend: &'static str, arch: &str) -> AdapterInfo {
    AdapterInfo { name: name.into(), vendor_id, device_id: 0, vendor, kind, driver: String::new(), driver_info: arch.into(), driver_version: String::new(), api_version: (1, 3, 0), backend, missing: None }
}

/// the adapters of the measurements (docs/GAME1.md, "Messwerte") and others as their backends name them, with their class
pub fn named() -> Vec<(AdapterInfo, GpuClass)> {
    use GpuClass::*;
    alloc::vec![
        (adapter("NVIDIA GeForce RTX 2070 SUPER", "NVIDIA", 0x10de, K::Discrete, "Vulkan", ""), High),
        (adapter("NVIDIA T500", "NVIDIA", 0x10de, K::Discrete, "Vulkan", ""), High),
        (adapter("AMD Radeon RX 6600", "AMD", 0x1002, K::Discrete, "Vulkan", ""), High),
        (adapter("Intel(R) Arc(TM) A770 Graphics", "Intel", 0x8086, K::Discrete, "Vulkan", ""), High),
        (adapter("Intel(R) Xe Graphics (TGL GT2)", "Intel", 0x8086, K::Integrated, "Vulkan", ""), Medium),
        (adapter("Intel(R) Iris(R) Xe Graphics", "Intel", 0x8086, K::Integrated, "Vulkan", ""), Medium),
        (adapter("Intel(R) Arc(TM) Graphics", "Intel", 0x8086, K::Integrated, "Vulkan", ""), Medium),
        (adapter("Intel(R) Graphics (ADL GT2)", "Intel", 0x8086, K::Integrated, "Vulkan", ""), Medium),
        (adapter("Intel(R) Iris(R) Plus Graphics 655", "Apple", 0x106b, K::Integrated, "Metal", "Mac2"), Medium),
        (adapter("AMD Radeon(TM) Graphics", "AMD", 0x1002, K::Integrated, "Vulkan", ""), Medium),
        (adapter("Apple M2", "Apple", 0x106b, K::Integrated, "Metal", "Apple8"), Medium),
        (adapter("Mali-G615", "ARM", 0x13b5, K::Integrated, "Vulkan", ""), Medium),
        (adapter("Virtio-GPU Venus (NVIDIA GeForce RTX 2070 SUPER)", "unknown", 0x1af4, K::Virtual, "Vulkan", ""), Medium),
        (adapter("Intel(R) HD Graphics 610 (KBL GT1)", "Intel", 0x8086, K::Integrated, "Vulkan", ""), Low),
        (adapter("Intel(R) UHD Graphics 615", "Intel", 0x8086, K::Integrated, "Vulkan", ""), Low),
        (adapter("Intel(R) UHD Graphics 770", "Intel", 0x8086, K::Integrated, "Vulkan", ""), Low),
        (adapter("Intel(R) UHD Graphics 630", "Apple", 0x106b, K::Integrated, "Metal", "Mac2"), Low),
        (adapter("llvmpipe (LLVM 20.1.2, 256 bits)", "Mesa", 0x10005, K::Cpu, "Vulkan", ""), Software),
        (adapter("Microsoft Basic Render Driver", "Microsoft", 0x1414, K::Other, "Vulkan", ""), Software),
        // the browser: no kind, a vendor and an architecture (Chrome's descriptions are mostly empty)
        (adapter("intel gen-9", "Intel", 0, K::Other, "WebGPU", "gen-9"), Low),
        (adapter("intel gen-12lp", "Intel", 0, K::Other, "WebGPU", "gen-12lp"), Medium),
        (adapter("apple metal-3", "Apple", 0, K::Other, "WebGPU", "metal-3"), Medium),
        (adapter("nvidia turing", "NVIDIA", 0, K::Other, "WebGPU", "turing"), High),
        (adapter("google swiftshader", "Google", 0, K::Cpu, "WebGPU", "swiftshader"), Software),
    ]
}

/// the texels the shadows draw (0: none)
fn cost(s: &Option<Shadows>) -> u64 {
    s.map_or(0, |s| s.cascades as u64 * s.size as u64 * s.size as u64)
}

/// the checks without a GPU (see the module header)
pub fn table(ok: &mut dyn FnMut(bool, &str)) {
    ok(Shadows::for_level(Level::Voll) == Shadows::DEFAULT && Shadows::for_level(Level::Basis) == Shadows::BASIS
           && (Shadows::DEFAULT.cascades, Shadows::DEFAULT.size, Shadows::BASIS.cascades, Shadows::BASIS.size) == (4, 2048, 2, 1024),
       "Shadows::for_level stays: 4 x 2048 on Voll, 2 x 1024 on Basis");
    for (info, class) in named() {
        let got = GpuClass::of(&info);
        ok(got == class, &format!("{} ({}, {:?}) is {:?} (expected {:?})", info.name, info.backend, info.kind, got, class));
    }
    let want = |class: GpuClass, level: Level| -> (Option<Shadows>, f64) {
        match class {
            GpuClass::High => (Some(Shadows::for_level(level)), 1.0),
            GpuClass::Medium => (Some(Shadows::BASIS), 1.0),
            _ => (Some(Shadows::BASIS), 0.75),
        }
    };
    for class in [GpuClass::Software, GpuClass::Low, GpuClass::Medium, GpuClass::High] {
        for level in [Level::Basis, Level::Voll] {
            let q = Quality::for_class(class, level);
            ok(q.class == class && (q.shadows, q.scale) == want(class, level), &format!("{:?} on {:?}: shadows {:?}, scale {}", class, level, q.shadows.map(|s| (s.cascades, s.size)), q.scale));
            ok(cost(&q.shadows) <= cost(&Some(Shadows::for_level(level))) && q.scale > 0.0 && q.scale <= 1.0,
               &format!("{:?} on {:?}: no more than Shadows::for_level, a scale in 0 ..= 1", class, level));
        }
    }
    // the classes in order of strength: a weaker one never draws more
    let order = [GpuClass::Software, GpuClass::Low, GpuClass::Medium, GpuClass::High];
    for w in order.windows(2) {
        let (a, b) = (Quality::for_class(w[0], Level::Voll), Quality::for_class(w[1], Level::Voll));
        ok(w[0] < w[1] && cost(&a.shadows) <= cost(&b.shadows) && a.scale <= b.scale, &format!("{:?} draws no more than {:?}", w[0], w[1]));
    }
    // the measured GPUs on their levels: the RTX the full picture, the HD 610 and the UHD 615 2 x 1024 at 75 %
    let on = |name: &str| named().into_iter().find(|n| n.0.name == name).map(|n| Quality::for_adapter(&n.0, Level::Voll));
    let full = Some((Some(Shadows::DEFAULT), 1.0));
    let weak = Some((Some(Shadows::BASIS), 0.75));
    let pick = |q: Option<Quality>| q.map(|q| (q.shadows, q.scale));
    ok(pick(on("NVIDIA GeForce RTX 2070 SUPER")) == full && pick(on("NVIDIA T500")) == full, "RTX 2070 SUPER and T500: 4 x 2048 at 100 %");
    ok(pick(on("Intel(R) Xe Graphics (TGL GT2)")) == Some((Some(Shadows::BASIS), 1.0)), "Iris Xe: 2 x 1024 at 100 %");
    ok(pick(on("Intel(R) HD Graphics 610 (KBL GT1)")) == weak && pick(on("Intel(R) UHD Graphics 615")) == weak, "HD 610 and UHD 615: 2 x 1024 at 75 %");
}

/// a device's quality: as for_adapter says for its adapter and level, and within what its level allows
pub fn device(dev: &Device, what: &str, ok: &mut dyn FnMut(bool, &str)) {
    let q = Quality::of(dev);
    let i = dev.info();
    ok(q == Quality::for_adapter(i, dev.level()), &format!("{what}: Quality::of = for_adapter ({} {:?}, level {:?}: {:?}, shadows {:?}, scale {})", i.name, i.kind, dev.level(), q.class,
                                                         q.shadows.map(|s| (s.cascades, s.size)), q.scale));
    ok(cost(&q.shadows) <= cost(&Some(Shadows::for_level(dev.level()))), &format!("{what}: no more shadows than its level's"));
    let kind_says = match i.kind {
        K::Cpu => q.class == GpuClass::Software,
        K::Discrete => q.class == GpuClass::High,
        K::Integrated => matches!(q.class, GpuClass::Low | GpuClass::Medium),
        _ => true,
    };
    ok(kind_says, &format!("{what}: a {:?} adapter is {:?}", i.kind, q.class));
}

/// render3dtest --test quality (Vulkan)
#[cfg(not(target_arch = "wasm32"))]
pub fn quality(t: &mut crate::tests::T) {
    use crate::tests::{out, setup};
    table(&mut |c, w| {
        t.ok(c, w);
    });
    let Some(g) = setup(t) else { return };
    let adapters = match g.inst.adapters() {
        Ok(a) => a,
        Err(e) => {
            t.ok(false, &format!("Instance::adapters: {e}"));
            return;
        }
    };
    for a in adapters.iter().filter(|a| a.info().missing.is_none()) {
        let i = a.info();
        out(&format!("  adapter {} ({:?}, {}, level {:?}): {:?}", i.name, i.kind, i.vendor, a.level(), GpuClass::of(i)));
        let Some(dev) = t.res(a.create_device(&gpu::DeviceDesc::DEFAULT), &format!("{}: device", i.name)) else { continue };
        device(&dev, &i.name, &mut |c, w| {
            t.ok(c, w);
        });
        if a.level() == Level::Voll {
            let Some(basis) = t.res(a.create_device(&gpu::DeviceDesc { max_level: Level::Basis }), &format!("{}: Basis device", i.name)) else { continue };
            device(&basis, &format!("{} on Basis", i.name), &mut |c, w| {
                t.ok(c, w);
            });
        }
    }
}
