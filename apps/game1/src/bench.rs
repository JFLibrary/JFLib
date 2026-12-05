// bench -- game 1's measurements (`game1 --bench`, release build; docs/GAME1.md, "Messwerte")
//
//   frame      the client's scene offscreen at 1920 x 1080 (the full picture: shadows high, FXAA, 100 %, as on every GPU
//              before the automatic choice; the line before it names that choice) with 16 figures walking, turning, shooting (muzzle flashes,
//              tracers, impacts), eight shells in flight and bursts, the weapon in front of the camera: the time of a frame waited for (CPU and GPU one
//              after the other), the frames a second with two in flight, the GPU's time from its timestamps
//   graphics   the same scene with each choice of the settings' page "Grafik": shadows, edges, resolution, and the
//              defaults (what "automatic" chose on this GPU by its class, render3d::Quality)
//   server     a room with 16 bots and nobody connected: the time of a tick (bots thinking, moving, shooting); and a
//              server with 16 clients over the simulated network (typical weather): the time of NetServer::step
//              (with the snapshots of every second tick)
//   bandwidth  per client of that session: up and down, payload with netchan's header and with IPv4 and UDP
//   maps       (`--bench-maps`) the frame's scene on every map: triangles drawn and collided, the time of a frame with
//              the full picture (shadows high, 100 %); the same with the shadows low at 75 % (what the weakest GPUs take
//              by default) and, where the GPU's class chooses neither, with the defaults
//   parts      (with frame and maps) where the GPU's time goes, p50 of each part on its own (render3d's timestamps):
//              uploads and culling, the sun's cascades (culling and depth passes), the main pass, what follows it
//              (the occlusion test's second phase, particles, FXAA)

use alloc::format;
use alloc::vec::Vec;

use game::net::server::{RoomSim, ServerOptions};
use game::net::sim::Weather;
use game1_core::rules::RATE;
use game1_core::sim::{Match, MatchConfig};

use crate::local::Local;
use crate::out;
use crate::scene::{Fx, Gfx, ShadowMode, View};
use crate::shells::ShellView;
use crate::t_render::{device, test_figures, test_frame, Off};

fn stats(v: &mut [f64]) -> (f64, f64, f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    (mean, v[v.len() / 2], v[(v.len() * 99 / 100).min(v.len() - 1)], v[v.len() - 1])
}

/// where the GPU's time of these frames went: p50 of each part on its own (stamps: start, uploads, culling, end;
/// cascades: culling and depth pass each; draw: the main passes, both phases; occlusion: pyramid, phase 2's culling,
/// phase 2's pass with the particles and FXAA)
fn parts(st: &[render3d::FrameStats]) -> alloc::string::String {
    let mut front = Vec::new();
    let mut cull = Vec::new();
    let mut depth = Vec::new();
    let mut main = Vec::new();
    let mut after = Vec::new();
    for f in st {
        let Some(t) = f.stamps else { continue };
        front.push(t[2] - t[0]);
        cull.push(f.cascades.iter().map(|c| c[0]).sum::<f64>());
        depth.push(f.cascades.iter().map(|c| c[1]).sum::<f64>());
        main.push(f.draw - f.occlusion[2]);
        after.push(f.occlusion.iter().sum::<f64>());
    }
    if front.is_empty() {
        return alloc::string::String::from("no timestamps");
    }
    let p = |v: &mut Vec<f64>| stats(v).1;
    format!(
        "uploads and culling {:.2} ms, shadows {:.2} (culling {:.2}, depth {:.2}), main pass {:.2}, after it (FXAA, particles) {:.2}",
        p(&mut front),
        p(&mut cull.iter().zip(&depth).map(|(a, b)| a + b).collect()),
        p(&mut cull),
        p(&mut depth),
        p(&mut main),
        p(&mut after)
    )
}

/// shadows high, FXAA, 100 %: what every GPU of level Voll drew before the automatic choice by its class
const FULL: Gfx = Gfx { shadows: ShadowMode::High, fxaa: true, scale: 100 };

/// what "automatic" comes to on the view's GPU: its class, shadows and resolution
fn auto_text(v: &View) -> alloc::string::String {
    let Some(q) = v.quality() else { return alloc::string::String::from("not attached") };
    format!("class {:?}, {}", q.class, Gfx::default().resolve(&q).text())
}

/// the weapon in hand in a frame of the measurement: another every second
fn f_gun(k: usize) -> u8 {
    (k / 60 % game1_core::rules::WEAPONS) as u8
}

/// frame k of the measured scene: 16 figures, shots, eight shells in flight with their trails, a burst every half second
fn moment(v: &mut View, k: usize) {
    let t = k as f64 / 60.0;
    let mut f = test_frame();
    f.eye = game::Vec3::new(4.0 * physics::math::sin(t * 0.3), 1.65, 18.0);
    f.pitch = -0.05;
    f.figures = test_figures(16, t);
    f.show_vm = true;
    f.gun = f_gun(k);
    f.shells = (0..8)
        .map(|j| {
            let x = t * 25.0 + j as f64 * 3.7;
            let n = (x / 24.0) as u32;
            ShellView { key: j + n * 8, pos: game::Vec3::new(-7.0 + j as f64 * 2.0, 1.2, 14.0 - (x - n as f64 * 24.0)), dir: game::Vec3::new(0.0, 0.0, -1.0), muzzle: 0.0, own: false, owner: 0 }
        })
        .collect();
    f.vm.bob = t * 9.0;
    f.vm.bob_amount = 1.0;
    f.time = t;
    v.frame = f;
    if k % 30 == 0 {
        v.fx.push(Fx::Burst { at: game::Vec3::new(-6.0 + (k / 30 % 7) as f64 * 2.0, 0.2, 6.0) });
    }
    if k % 7 == 0 {
        v.fx.push(Fx::MuzzleOwn { weapon: f_gun(k) });
        let to = game::Vec3::new(-6.0 + (k % 13) as f64, 0.0, 2.0);
        v.fx.push(Fx::TracerOwn { to, weapon: f_gun(k) });
        v.fx.push(Fx::Impact { at: to, normal: game::Vec3::new(0.0, 1.0, 0.0) });
    }
    if k % 5 == 0 {
        v.fx.push(Fx::Muzzle { at: game::Vec3::new(-5.0 + (k % 11) as f64, 1.2, 10.0), dir: game::Vec3::new(0.0, 0.0, 1.0), weapon: f_gun(k) });
    }
}

fn frames(quick: bool) {
    let dev = match device("bench frame") {
        Ok(d) => d,
        Err(e) => {
            out(&format!("bench frame: SKIP: {}\n", e));
            return;
        }
    };
    let (w, h) = (1920u32, 1080u32);
    let mut v = View::new(game1_core::map::werft());
    // (the full picture, as measured before the automatic choice by the GPU's class: comparable on every GPU)
    v.gfx = FULL;
    if let Err(e) = v.attach_to(&dev) {
        out(&format!("bench frame: attach: {}\n", e));
        return;
    }
    out(&format!("bench frame: automatic here: {}\n", auto_text(&v)));
    let mut off = match Off::new(&dev, w, h) {
        Ok(o) => o,
        Err(e) => {
            out(&format!("bench frame: target: {}\n", e));
            return;
        }
    };
    if let Some((_, s)) = v.parts_mut() {
        s.set_stats(true);
    }
    let n = if quick { 60 } else { 300 };
    let mut times = Vec::new();
    // waited for: every frame alone
    for k in 0..n + 30 {
        moment(&mut v, k);
        let t0 = plat::time_us();
        if let Err(e) = off.frame(&dev, &mut v, false, true) {
            out(&format!("bench frame: {}\n", e));
            return;
        }
        if k >= 30 {
            times.push((plat::time_us() - t0) as f64 / 1000.0);
        }
    }
    let (mean, p50, p99, max) = stats(&mut times);
    // the GPU's own time
    let mut gpu = Vec::new();
    let mut split = alloc::string::String::new();
    if let Some((_, s)) = v.parts_mut() {
        s.collect_stats();
        let all = s.take_stats();
        for st in &all {
            if let Some(t) = st.stamps {
                gpu.push(t[3] - t[0]);
            }
        }
        split = parts(&all);
    }
    let (_, g50, g99, _) = stats(&mut gpu);
    // two in flight: frames a second
    let t0 = plat::time_us();
    for k in 0..n {
        moment(&mut v, k);
        let last = k + 1 == n;
        if let Err(e) = off.frame(&dev, &mut v, false, last) {
            out(&format!("bench frame: {}\n", e));
            return;
        }
    }
    let fps = n as f64 / ((plat::time_us() - t0) as f64 * 1e-6);
    out(&format!(
        "bench frame 1920x1080, 16 figures, {} instances: waited {:.2} ms mean, p50 {:.2}, p99 {:.2}, max {:.2}; GPU p50 {:.2} ms, p99 {:.2} ({} stamps); pipelined {:.0} frames/s\n",
        v.stats.instances,
        mean,
        p50,
        p99,
        max,
        g50,
        g99,
        gpu.len(),
        fps
    ));
    out(&format!("bench frame, the GPU's parts p50: {}\n", split));
}

fn server(quick: bool) {
    let map = game1_core::map::werft();
    let mut m = Match::new(MatchConfig { bots: 16, seed: 3, ..MatchConfig::default() }, map.clone());
    let ticks = if quick { 600 } else { 3600 };
    let mut t = Vec::new();
    let mut snap = game::net::snapshot::Snapshot::new(0);
    for k in 1..=ticks + 120 {
        let t0 = plat::time_us();
        m.step(k, 1.0 / RATE as f64, &[]);
        if k % 2 == 0 {
            m.snapshot(k, &mut snap);
        }
        if k > 120 {
            t.push((plat::time_us() - t0) as f64);
        }
    }
    let st = m.stats();
    let (mean, p50, p99, max) = stats(&mut t);
    out(&format!(
        "bench server, a room with 16 bots, {} s: a tick {:.0} us mean, p50 {:.0}, p99 {:.0}, max {:.0} ({:.2} % of a core at 60 Hz); {} shots, {} kills\n",
        ticks / RATE,
        mean,
        p50,
        p99,
        max,
        mean * RATE as f64 / 1e4,
        st.shots,
        st.kills
    ));
    // 16 clients over the simulated network
    let mut l = Local::new(9, ServerOptions::default(), MatchConfig { seed: 9, ..MatchConfig::default() }, map.clone());
    l.tick_us = Some(Vec::new());
    for k in 0..16 {
        l.add_client(&format!("Last {}", k + 1), k % 4 == 3, Weather::TYPICAL, k as u64 * 60);
    }
    let mut d = crate::t_net::Drivers::new(16, 9, true);
    for _ in 0..3000 {
        l.step_ms(&mut |k, c| d.input(&map, k, c));
    }
    let before: Vec<_> = l.net.peers.iter().map(|p| p.stats).collect();
    if let Some(v) = &mut l.tick_us {
        v.clear();
    }
    let secs = if quick { 5 } else { 30 };
    for _ in 0..secs * 1000 {
        l.step_ms(&mut |k, c| d.input(&map, k, c));
    }
    let mut ticks: Vec<f64> = l.tick_us.take().unwrap_or_default().iter().map(|v| *v as f64).collect();
    let (mean, p50, p99, max) = stats(&mut ticks);
    out(&format!(
        "bench server, 16 clients over the simulated network (typical weather), {} s: NetServer::step {:.0} us mean, p50 {:.0}, p99 {:.0}, max {:.0}; {} playing\n",
        secs,
        mean,
        p50,
        p99,
        max,
        l.playing()
    ));
    let (mut up, mut down, mut upp, mut downp) = (0.0, 0.0, 0.0, 0.0);
    for (p, b) in l.net.peers.iter().zip(&before) {
        up += (p.stats.up_bytes - b.up_bytes) as f64;
        down += (p.stats.down_bytes - b.down_bytes) as f64;
        upp += (p.stats.up_packets - b.up_packets) as f64;
        downp += (p.stats.down_packets - b.down_packets) as f64;
    }
    let n = l.net.peers.len().max(1) as f64 * secs as f64;
    let ss = l.server.stats();
    out(&format!(
        "bench bandwidth per client: up {:.2} KB/s in {:.0} packets/s ({:.2} KB/s with IPv4+UDP), down {:.2} KB/s in {:.0} packets/s ({:.2} KB/s); snapshots up to {} bytes\n",
        up / n / 1000.0,
        upp / n,
        (up + upp * 28.0) / n / 1000.0,
        down / n / 1000.0,
        downp / n,
        (down + downp * 28.0) / n / 1000.0,
        ss.max_snapshot
    ));
}

/// -> exit code
/// every choice of the graphics page at 1920 x 1080: the GPU's time of the scene (its timestamps, without the pass that
/// stretches a smaller picture) and a frame waited for
fn graphics(quick: bool) {
    let dev = match device("bench graphics") {
        Ok(d) => d,
        Err(e) => {
            out(&format!("bench graphics: SKIP: {}\n", e));
            return;
        }
    };
    let full = FULL;
    let cases = [
        ("shadows high, FXAA, 100 %", full),
        ("shadows low", Gfx { shadows: ShadowMode::Low, ..full }),
        ("shadows off", Gfx { shadows: ShadowMode::Off, ..full }),
        ("without FXAA", Gfx { fxaa: false, ..full }),
        ("75 %", Gfx { scale: 75, ..full }),
        ("67 %", Gfx { scale: 67, ..full }),
        ("50 %", Gfx { scale: 50, ..full }),
        ("shadows off, no FXAA, 50 %", Gfx { shadows: ShadowMode::Off, fxaa: false, scale: 50 }),
        ("shadows low, 75 %", Gfx { shadows: ShadowMode::Low, fxaa: true, scale: 75 }),
        ("shadows off, 75 %", Gfx { shadows: ShadowMode::Off, fxaa: true, scale: 75 }),
        ("automatic (the defaults)", Gfx::default()),
    ];
    let mut v = View::new(game1_core::map::werft());
    let (Ok(()), Ok(mut off)) = (v.attach_to(&dev), Off::new(&dev, 1920, 1080)) else {
        out("bench graphics: no target\n");
        return;
    };
    out(&format!("bench graphics: automatic here: {}\n", auto_text(&v)));
    if let Some((_, s)) = v.parts_mut() {
        s.set_stats(true);
    }
    for (name, gfx) in cases {
        v.gfx = gfx;
        let mut times = Vec::new();
        for k in 0..if quick { 40 } else { 230 } {
            moment(&mut v, k);
            let t0 = plat::time_us();
            if let Err(e) = off.frame(&dev, &mut v, false, true) {
                out(&format!("bench graphics: {}: {}\n", name, e));
                return;
            }
            if k == 29 {
                if let Some((_, s)) = v.parts_mut() {
                    s.collect_stats();
                    s.take_stats();
                }
            } else if k >= 30 {
                times.push((plat::time_us() - t0) as f64 / 1000.0);
            }
        }
        let mut gpu = Vec::new();
        if let Some((_, s)) = v.parts_mut() {
            s.collect_stats();
            gpu.extend(s.take_stats().iter().filter_map(|st| st.stamps.map(|t| t[3] - t[0])));
        }
        out(&format!("graphics {:<28} GPU p50 {:.2} ms, a frame waited for p50 {:.2} ms\n", name, stats(&mut gpu).1, stats(&mut times).1));
    }
}

pub fn run(quick: bool) -> i32 {
    frames(quick);
    graphics(quick);
    server(quick);
    0
}

/// `game1 --bench-maps`: every map of map::MAPS with the scene of the frame measurement (16 figures, shots, shells,
/// bursts; the camera over the south edge looking north): its drawn and collision triangles, a frame waited for and
/// the GPU's time, p50
pub fn maps(quick: bool) -> i32 {
    let dev = match device("bench maps") {
        Ok(d) => d,
        Err(e) => {
            out(&format!("bench maps: SKIP: {}\n", e));
            return 0;
        }
    };
    let weak = Gfx { shadows: ShadowMode::Low, fxaa: true, scale: 75 };
    // the full picture and the weak one (as measured before the automatic choice), then the defaults where they are
    // neither on this GPU
    let q = render3d::Quality::of(&dev);
    let auto = Gfx::default().resolve(&q);
    out(&format!("bench maps: {}, level {:?}; automatic here: class {:?}, {}\n", dev.info().name, dev.level(), q.class,
                 if auto == FULL.resolve(&q) { "the full picture" } else if auto == weak.resolve(&q) { "shadows low, 75 %" } else { "measured on its own" }));
    let mut sets = alloc::vec![FULL, weak];
    if auto != FULL.resolve(&q) && auto != weak.resolve(&q) {
        sets.push(Gfx::default());
    }
    for (info, gfx) in sets.iter().flat_map(|g| game1_core::map::MAPS.iter().map(move |m| (m, *g))) {
        let Some(map) = game1_core::map::load(info.id) else { continue };
        let drawn: usize = map.data.parts.iter().filter(|p| p.flags & game1_core::map::PART_DRAW != 0).map(|p| p.indices.len() / 3).sum();
        let mut v = View::new(map.clone());
        v.gfx = gfx;
        let (Ok(()), Ok(mut off)) = (v.attach_to(&dev), Off::new(&dev, 1920, 1080)) else {
            out("bench maps: no target\n");
            return 1;
        };
        if let Some((_, s)) = v.parts_mut() {
            s.set_stats(true);
        }
        let mut times = Vec::new();
        for k in 0..if quick { 60 } else { 330 } {
            moment(&mut v, k);
            let t0 = plat::time_us();
            if let Err(e) = off.frame(&dev, &mut v, false, true) {
                out(&format!("bench maps: {}: {}\n", info.name, e));
                return 1;
            }
            if k == 29 {
                if let Some((_, s)) = v.parts_mut() {
                    s.collect_stats();
                    s.take_stats();
                }
            } else if k >= 30 {
                times.push((plat::time_us() - t0) as f64 / 1000.0);
            }
        }
        let mut gpu = Vec::new();
        let mut split = alloc::string::String::new();
        if let Some((_, s)) = v.parts_mut() {
            s.collect_stats();
            let all = s.take_stats();
            gpu.extend(all.iter().filter_map(|st| st.stamps.map(|t| t[3] - t[0])));
            split = parts(&all);
        }
        out(&format!(
            "map {} {:<11} {:>5} drawn, {:>5} collision triangles, {} instances{}: GPU p50 {:.2} ms, a frame waited for p50 {:.2} ms\n",
            info.id,
            info.name,
            drawn,
            map.triangles(),
            v.stats.instances,
            if gfx == weak { ", shadows low, 75 %" } else if gfx == FULL { "" } else { ", automatic" },
            stats(&mut gpu).1,
            stats(&mut times).1
        ));
        out(&format!("  the GPU's parts p50: {}\n", split));
    }
    0
}
