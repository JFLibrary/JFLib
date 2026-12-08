// animtest -- lib/anim and the skins and animations of lib/gltf against independent references; the rigid-part
// figures of lib/game_render3d; the determinism checksum, the measurements and the pictures of the demo figure
//
//   animtest --check [--quick]      every test group (tests/check.uis); exit code 1 when a check fails
//   animtest --test NAME            one group: xform hierarchy sample events blend space machine root ik look gltf
//                                   interp rig broken figure skin
//   animtest --checksum             "animtest checksum=HEX": the demo figure walked, run, turned and waved for 20 s
//                                   over uneven ground (machine, layer, IK, root motion, events), every bone's model
//                                   placement folded bit for bit; "animtest gltf checksum=HEX": the test files read
//                                   and their clips sampled; the same on every target
//   animtest --trace                the checksum's walker: a line every half second (state, place, heading, steps)
//   animtest --bench [--runs N]     posing 100 figures of 17 parts: sampling, blending, IK, the parts' transforms and
//                                   (with a GPU) render3d's set_transform, medians of N runs (default 3)
//   animtest --pictures DIR         the demo figure offscreen: sheets of walk and run from the side and the front, the
//                                   other clips, IK on steps, the look; PNG files into DIR (a GPU is needed)
//   animtest --skin-pictures DIR    (GAME2 wave 2a) a smooth figure skinned on the GPU (skinfig.rs) walking and running, close
//                                   views; PNG files into DIR
//   animtest --bench-skin [--runs N] [--res WxH] [--basis]   (GAME2 wave 2a) 100 skinned figures of about 20 000 triangles and 60
//                                   joints, 300 of about 4 000: CPU and GPU per frame, skinned and not (default 3 runs, 1920 x 1080)
//   animtest --version | --help
//
// The references (refs.rs) share no code with lib/anim: 4 x 4 matrices multiplied out, slerp through the angle found
// by bisection, the cubic spline as a Bezier curve by de Casteljau, root motion from the closed form of the keys.
// docs/ANIM.md lists what each group covers.
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

mod bench;
mod checksum;
mod figure;
mod gltf_t;
mod pictures;
mod refs;
mod skinfig;
mod t_core;
mod t_figure;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const APP_VERSION: &str = rt::app_version!();

pub fn out(s: &str) {
    plat::write_stdout(s.as_bytes());
}

/// xorshift64*: the same numbers on every target
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// uniform in [0, 1)
    pub fn f(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    /// uniform in [lo, hi)
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f()
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    pub fn vec(&mut self, lo: f64, hi: f64) -> anim::Vec3 {
        anim::Vec3::new(self.range(lo, hi), self.range(lo, hi), self.range(lo, hi))
    }

    /// a unit vector, uniform on the sphere
    pub fn dir(&mut self) -> anim::Vec3 {
        loop {
            let v = self.vec(-1.0, 1.0);
            let l = v.length_sq();
            if l > 1e-6 && l <= 1.0 {
                return v / physics::math::sqrt(l);
            }
        }
    }

    /// a random rotation
    pub fn quat(&mut self) -> anim::Quat {
        loop {
            let q = anim::Quat::new(self.range(-1.0, 1.0), self.range(-1.0, 1.0), self.range(-1.0, 1.0), self.range(-1.0, 1.0));
            let l = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
            if l > 1e-6 && l <= 1.0 {
                return q.normalize();
            }
        }
    }
}

/// the counters of a test group and its first failures
pub struct Ctx {
    pub group: &'static str,
    pub checks: u64,
    pub failed: u64,
    pub quick: bool,
    shown: u32,
}

impl Ctx {
    pub fn new(group: &'static str, quick: bool) -> Ctx {
        Ctx { group, checks: 0, failed: 0, quick, shown: 0 }
    }

    /// count a check; print the message of the first 12 failures of the group
    pub fn check(&mut self, ok: bool, msg: impl FnOnce() -> String) -> bool {
        self.checks += 1;
        if !ok {
            self.failed += 1;
            if self.shown < 12 {
                self.shown += 1;
                out(&format!("FAIL {}: {}\n", self.group, msg()));
            }
        }
        ok
    }

    /// a number of cases, a tenth with --quick
    pub fn n(&self, full: usize) -> usize {
        if self.quick { (full / 10).max(1) } else { full }
    }
}

/// the groups of --check, in order
pub const ALL: &[&str] = &["xform", "hierarchy", "sample", "events", "blend", "space", "machine", "root", "ik", "look", "gltf", "interp", "rig", "broken", "figure",
                           "skin"];

fn run_groups(names: &[&str], quick: bool) -> i32 {
    let (mut checks, mut failed) = (0u64, 0u64);
    for &name in names {
        let Some(&g) = ALL.iter().find(|g| **g == name) else {
            out(&format!("animtest: unbekannte Gruppe {name}\n"));
            return 2;
        };
        let mut c = Ctx::new(g, quick);
        let t0 = plat::time_us();
        match g {
            "xform" => t_core::xform(&mut c),
            "hierarchy" => t_core::hierarchy(&mut c),
            "sample" => t_core::sample(&mut c),
            "events" => t_core::events(&mut c),
            "blend" => t_core::blend(&mut c),
            "space" => t_core::space(&mut c),
            "machine" => t_core::machine(&mut c),
            "root" => t_core::root(&mut c),
            "ik" => t_core::ik(&mut c),
            "look" => t_core::look(&mut c),
            "gltf" => gltf_t::read_back(&mut c),
            "interp" => gltf_t::interp(&mut c),
            "rig" => gltf_t::rig(&mut c),
            "broken" => gltf_t::broken(&mut c),
            // (GAME2 wave 2a) lib/game_render3d's skinned figures on render3d's skinning
            "skin" => skinfig::run(&mut c),
            _ => t_figure::run(&mut c),
        }
        let ms = (plat::time_us() - t0) / 1000;
        out(&format!("{:<10} {:>7} checks, {} failed ({} ms)\n", g, c.checks, c.failed, ms));
        checks += c.checks;
        failed += c.failed;
    }
    out(&format!("animtest: {} groups, {} checks, {} failed\n", names.len(), checks, failed));
    if failed > 0 { 1 } else { 0 }
}

fn usage() -> i32 {
    out("Aufruf: animtest --check [--quick] | --test NAME | --checksum | --bench [--runs N] | --pictures DIR | --skin-pictures DIR | --bench-skin [--runs N] [--res WxH] [--basis] | --version | --help\n");
    0
}

fn run() -> i32 {
    let args: Vec<String> = plat::args().into_iter().skip(1).collect();
    let quick = args.iter().any(|a| a == "--quick");
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return usage();
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        out(&format!("animtest {} (JFLib {})\n", APP_VERSION, plat::VERSION));
        return 0;
    }
    if args.iter().any(|a| a == "--checksum") {
        let (sum, n) = checksum::figure();
        out(&format!("animtest checksum={:016x} values={}\n", sum, n));
        let (sum, n) = checksum::gltf();
        out(&format!("animtest gltf checksum={:016x} values={}\n", sum, n));
        return 0;
    }
    if args.iter().any(|a| a == "--trace") {
        checksum::trace();
        return 0;
    }
    if args.iter().any(|a| a == "--bench") {
        let runs = value("--runs").and_then(|v| v.parse::<usize>().ok()).unwrap_or(3).max(1);
        bench::run(runs);
        return 0;
    }
    if let Some(dir) = value("--pictures") {
        return pictures::run(&dir);
    }
    // (GAME2 wave 2a) the smooth figure skinned on the GPU: pictures, the measurement
    if let Some(dir) = value("--skin-pictures") {
        return skinfig::pictures(&dir);
    }
    if args.iter().any(|a| a == "--bench-skin") {
        let runs = value("--runs").and_then(|v| v.parse::<usize>().ok()).unwrap_or(3).max(1);
        let (w, h) = value("--res").and_then(|r| {
            let mut p = r.split('x').filter_map(|x| x.parse::<u32>().ok());
            Some((p.next()?, p.next()?))
        }).unwrap_or((1920, 1080));
        return skinfig::bench(runs, w, h, args.iter().any(|a| a == "--basis"));
    }
    if let Some(name) = value("--test") {
        return run_groups(&[name.as_str()], quick);
    }
    if args.iter().any(|a| a == "--check") || args.is_empty() || args.iter().all(|a| a == "--quick" || a == "--script" || a.ends_with(".uis")) {
        return run_groups(ALL, quick);
    }
    plat::write_stderr(format!("animtest: unbekannte Argumente {:?}\n", args).as_bytes());
    2
}

rt::main!(run());
