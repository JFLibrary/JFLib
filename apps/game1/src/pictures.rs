// pictures -- `game1 --pictures DIR`: the weapons as pictures to look at and to choose from (no test, no reference):
// offscreen through the game's own scene, PNG files.  Deterministic but for the GPU's rounding
//
//   vor_der_kamera_1 .. 4   each weapon in front of the camera at 1280 x 720, from a spawn point of the practice map
//   schuss_1 .. 4           the same 20 ms after a shot: the kick, the flash, the tracers
//   zoom                    what the Praezisionsgewehr's zoom shows
//   in_der_hand             four figures side by side, each with another weapon; in_der_hand_1 .. 4 each from near
//   geschoss                a shell in flight with its trail;  explosion_1 .. 4 a burst after 30, 100, 220 and 500 ms
//
// `game1 --map-pictures DIR [FILE.g1m ...]`: every map of map::MAPS (or the baked files named) in the game's look at
// 1280 x 720, into DIR/NAME/ (the map's name in small letters; DIR must exist: the permission fs.user grants the
// folders named on the command line), with figures standing on some of its way points:
//
//   rot, blau               from the first spawn point of each team (without teams: the first two), as a player
//                           sees it there (100 degrees across)
//   oben                    the whole map from above at a steep angle
//   bild_1 ..               from the map's own viewpoints: a marker "@bild GRAD NICKEN" (the eye at the middle of its
//                           box, looking GRAD left of -Z and NICKEN degrees up)
//   wege                    the bots' ways from straight above (nav.rs): level links white, stairs yellow, ramps orange,
//                           drops magenta with a point where they land; way points white, those of high places cyan
//   spuren_allein           where eight bots, each alone in a room, went in a minute (every 0.1 s a dot: blue on the
//                           ground, red 1 m or more above the lowest way point), over the ways
//   spuren_kampf            the same for eight bots in one room that fight

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::Vec3;
use game1_core::map::{Map, SIDE_BLUE, SIDE_RED};
use game1_core::nav::{HIGH, LINK_DROP, LINK_RAMP, LINK_STAIRS};
use game1_core::rules::{PELLETS, RATE, W_RIFLE, W_SCATTER, ZOOM};
use game1_core::sim::{Match, MatchConfig};
use gpu::Device;

use crate::look::{Pose, VmState};
use crate::scene::{Frame, Fx, View};
use crate::shells::ShellView;
use crate::t_render::{device, Off};
use crate::{look, look_yaw, out};

const SIZE: (u32, u32) = (1280, 720);

struct Studio {
    dev: Device,
    v: View,
    off: Off,
    dir: String,
    failed: u32,
}

impl Studio {
    /// a frame without a picture (the particles go on)
    fn run(&mut self, f: &Frame) {
        self.v.frame = f.clone();
        if let Err(e) = self.off.frame(&self.dev, &mut self.v, false, true) {
            out(&format!("pictures: {}\n", e));
            self.failed += 1;
        }
    }

    fn save(&mut self, name: &str, f: &Frame) {
        self.save_over(name, f, &mut |_| {});
    }

    /// a picture with something drawn over it (into its RGBA bytes, SIZE)
    fn save_over(&mut self, name: &str, f: &Frame, over: &mut dyn FnMut(&mut [u8])) {
        self.v.frame = f.clone();
        let (w, h) = SIZE;
        match self.off.frame(&self.dev, &mut self.v, true, true) {
            Ok(Some(mut img)) => {
                over(&mut img);
                let path = format!("{}/{}.png", self.dir, name);
                if plat::write_file(&path, &img_png::encode(&img, w as usize, h as usize, w as usize * 4, false)) {
                    out(&format!("pictures: {}\n", path));
                    return;
                }
                out(&format!("pictures: {} cannot be written\n", path));
            }
            r => out(&format!("pictures: {}: {:?}\n", name, r.err())),
        }
        self.failed += 1;
    }
}

/// a camera at `eye` that looks at `to`
fn camera(eye: Vec3, to: Vec3, time: f64) -> Frame {
    let d = to - eye;
    let pitch = physics::math::atan2(d.y, Vec3::new(d.x, 0.0, d.z).length());
    Frame { eye, yaw: look_yaw(d.x, d.z), pitch, fov: 0.95, time, ..Frame::default() }
}

fn standing(feet: Vec3, yaw: f64, weapon: u8) -> Pose {
    Pose { feet, yaw, pitch: 0.0, crouched: false, grounded: true, phase: 0.6, swing: 0.4, weapon }
}

/// -> exit code
pub fn run(dir: &str) -> i32 {
    let dev = match device("pictures") {
        Ok(d) => d,
        Err(e) => {
            out(&format!("pictures: {}\n", e));
            return 1;
        }
    };
    let mut v = View::new(game1_core::map::werft());
    if let Err(e) = v.attach_to(&dev) {
        out(&format!("pictures: {}\n", e));
        return 1;
    }
    let off = match Off::new(&dev, SIZE.0, SIZE.1) {
        Ok(o) => o,
        Err(e) => {
            out(&format!("pictures: {}\n", e));
            return 1;
        }
    };
    let mut s = Studio { dev, v, off, dir: String::from(dir.trim_end_matches(['/', '\\'])), failed: 0 };
    // in front of the camera: from a spawn point in the south, two figures in the yard
    let eye = Vec3::new(-8.0, 1.65, 18.0);
    let mut yard = camera(eye, Vec3::new(-5.0, 1.5, 6.0), 1.0);
    yard.fov = 2.0 * physics::math::atan2(1.1917535925942 / (16.0 / 9.0), 1.0); // (100 degrees across)
    yard.figures = alloc::vec![(2, standing(Vec3::new(-8.6, 0.0, 10.5), 3.0, 1)), (5, standing(Vec3::new(-2.5, 0.0, 7.0), 2.6, 3))];
    yard.show_vm = true;
    for gun in 0..4u8 {
        yard.gun = gun;
        s.save(&format!("vor_der_kamera_{}", gun + 1), &yard);
    }
    yard.vm = VmState { kick: 1.0, ..VmState::default() };
    for gun in 0..4u8 {
        yard.gun = gun;
        yard.time += 5.0;
        s.run(&yard);
        s.v.fx.push(Fx::MuzzleOwn { weapon: gun });
        let (d, right, up) = game::camera::basis(yard.yaw, yard.pitch);
        for k in 0..if gun == W_SCATTER { PELLETS } else { 1 } {
            let (x, y) = if gun == W_SCATTER { game1_core::guns::pellet(3, k) } else { (0.0, 0.0) };
            let to = yard.eye + (d + right * (x * 0.0875) + up * (y * 0.0875)) * 18.0;
            s.v.fx.push(Fx::TracerOwn { to, weapon: gun });
        }
        s.run(&yard);
        yard.time += 0.02;
        s.save(&format!("schuss_{}", gun + 1), &yard);
    }
    yard.vm = VmState::default();
    yard.time += 5.0;
    yard.gun = W_RIFLE;
    yard.show_vm = false;
    yard.fov = look::zoomed(yard.fov, ZOOM);
    s.save("zoom", &yard);
    // in the hand: four figures in a row, then each from near
    let row: Vec<(u16, Pose)> = (0..4u8).map(|g| (g as u16 + 1, standing(Vec3::new(-12.6 + 1.6 * g as f64, 0.0, 8.5), core::f64::consts::PI + 0.75, g))).collect();
    let mut f = camera(Vec3::new(-10.2, 1.7, 14.4), Vec3::new(-10.2, 0.95, 8.5), 40.0);
    f.figures = row.clone();
    f.fov = 0.62;
    s.save("in_der_hand", &f);
    for g in 0..4usize {
        let at = row[g].1.feet;
        let mut f = camera(at + Vec3::new(1.5, 1.55, 2.4), at + Vec3::new(0.15, 1.15, 0.3), 41.0 + g as f64);
        f.figures = alloc::vec![row[g]];
        f.fov = 0.6;
        s.save(&format!("in_der_hand_{}", g + 1), &f);
    }
    // a shell from the left to the right at 25 m/s, 60 frames a second
    let mut f = camera(Vec3::new(-10.0, 1.9, 13.5), Vec3::new(-9.5, 1.4, 8.0), 60.0);
    let mut last = Vec3::ZERO;
    for k in 0..16 {
        last = Vec3::new(-14.4 + 25.0 / 60.0 * k as f64, 1.5, 8.5);
        f.shells = alloc::vec![ShellView { key: 1, pos: last, dir: Vec3::new(1.0, 0.0, 0.0), muzzle: 0.0, own: false, owner: 1 }];
        f.time += 1.0 / 60.0;
        s.run(&f);
    }
    s.save("geschoss", &f);
    // its burst on the ground between two figures
    let mut f = camera(Vec3::new(-10.0, 2.6, 17.5), Vec3::new(-9.0, 1.0, 8.0), 80.0);
    f.figures = alloc::vec![(1, standing(Vec3::new(-12.5, 0.0, 8.5), -1.5, 0)), (4, standing(Vec3::new(-5.6, 0.0, 8.0), 1.7, 2))];
    s.run(&f);
    s.v.fx.push(Fx::Burst { at: Vec3::new(-9.0, 0.15, last.z) });
    s.run(&f);
    let start = f.time;
    for (k, ms) in [30.0, 100.0, 220.0, 500.0].iter().enumerate() {
        f.time = start + ms / 1000.0;
        s.save(&format!("explosion_{}", k + 1), &f);
    }
    if s.failed == 0 { 0 } else { 1 }
}

/// the vertical field of view that is 100 degrees across at 16:9 (the game's default)
fn fov_100() -> f64 {
    2.0 * physics::math::atan2(1.1917535925942 / (16.0 / 9.0), 1.0)
}

/// the pictures of one map into `dir` (see the module header) -> failures
fn map_set(dev: &Device, map: Arc<Map>, dir: &str) -> u32 {
    let mut v = View::new(map.clone());
    let off = match (v.attach_to(dev), Off::new(dev, SIZE.0, SIZE.1)) {
        (Ok(()), Ok(o)) => o,
        (Err(e), _) | (_, Err(e)) => {
            out(&format!("map pictures: {}\n", e));
            return 1;
        }
    };
    let mut s = Studio { dev: dev.clone(), v, off, dir: String::from(dir), failed: 0 };
    // figures on every third way point at least 9 m from the eye (for the scale), half of them turned to the camera,
    // each with another weapon
    let points = map.nav.points.clone();
    let mut time = 10.0;
    let mut shot = |s: &mut Studio, name: &str, eye: Vec3, yaw: f64, pitch: f64, fov: f64| {
        time += 1.0;
        let figures = points
            .iter()
            .step_by(3)
            .filter(|p| Vec3::new(p.x - eye.x, 0.0, p.z - eye.z).length() >= 9.0)
            .take(10)
            .enumerate()
            .map(|(k, p)| (k as u16 + 1, standing(*p, look_yaw(eye.x - p.x, eye.z - p.z) + if k % 2 == 0 { 0.4 } else { 2.2 }, (k % 4) as u8)))
            .collect();
        let f = Frame { eye, yaw, pitch, fov, time, figures, ..Frame::default() };
        s.save(name, &f);
    };
    // from a spawn point of each team
    let red = map.spawns.iter().find(|p| p.side == SIDE_RED).or(map.spawns.first()).copied();
    let blue = map.spawns.iter().find(|p| p.side == SIDE_BLUE).or(map.spawns.get(1)).copied();
    for (name, sp) in [("rot", red), ("blau", blue)] {
        if let Some(sp) = sp {
            shot(&mut s, name, sp.feet + Vec3::new(0.0, 1.65, 0.0), sp.yaw, -0.06, fov_100());
        }
    }
    // from above, steep: over the south edge, looking at the middle
    let (lo, hi) = game1_core::map::bounds_of(&map.data.collision_soup().0);
    let (cx, cz) = ((lo[0] + hi[0]) as f64 * 0.5, (lo[2] + hi[2]) as f64 * 0.5);
    let (sx, sz) = ((hi[0] - lo[0]) as f64, (hi[2] - lo[2]) as f64);
    let ext = sx.max(sz * 16.0 / 9.0);
    let eye = Vec3::new(cx, 0.78 * ext, cz + 0.42 * ext);
    let to = Vec3::new(cx, 0.0, cz + 0.04 * sz);
    let d = to - eye;
    shot(&mut s, "oben", eye, look_yaw(d.x, d.z), physics::math::atan2(d.y, Vec3::new(d.x, 0.0, d.z).length()), 0.75);
    // the map's own viewpoints
    let deg = core::f64::consts::PI / 180.0;
    for (k, m) in map.data.markers.iter().filter(|m| m.kind() == "bild").enumerate() {
        let pitch = m.tag().parse::<f64>().unwrap_or(0.0);
        shot(&mut s, &format!("bild_{}", k + 1), m.centre(), m.arg() * deg, pitch * deg, fov_100());
    }
    ways(&mut s, &map);
    s.failed
}

/// a colour (r, g, b, alpha 0 ..= 255) over a pixel of a picture of SIZE as the offscreen view reads it back (b, g, r, a)
fn blend(img: &mut [u8], x: i32, y: i32, rgba: [u8; 4]) {
    let (w, h) = (SIZE.0 as i32, SIZE.1 as i32);
    if x < 0 || y < 0 || x >= w || y >= h {
        return;
    }
    let i = ((y * w + x) * 4) as usize;
    let a = rgba[3] as u32;
    for k in 0..3 {
        img[i + k] = ((img[i + k] as u32 * (255 - a) + rgba[2 - k] as u32 * a) / 255) as u8;
    }
}

/// a filled disc
fn disc(img: &mut [u8], cx: f64, cy: f64, r: f64, rgba: [u8; 4]) {
    let n = r as i32 + 1;
    for dy in -n..=n {
        for dx in -n..=n {
            if (dx * dx + dy * dy) as f64 <= r * r {
                blend(img, cx as i32 + dx, cy as i32 + dy, rgba);
            }
        }
    }
}

/// a line of discs from a to b
fn stroke(img: &mut [u8], a: (f64, f64), b: (f64, f64), r: f64, rgba: [u8; 4]) {
    let len = physics::math::sqrt((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1));
    let steps = (len / (r * 0.7).max(0.5)) as i32 + 1;
    for k in 0..=steps {
        let t = k as f64 / steps as f64;
        disc(img, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, r, rgba);
    }
}

/// where a point of the world shows in a picture of SIZE taken with frame f (None: behind the camera)
fn project(f: &Frame, p: Vec3) -> Option<(f64, f64)> {
    let (w, h) = (SIZE.0 as f64, SIZE.1 as f64);
    let (dir, right, up) = game::camera::basis(f.yaw, f.pitch);
    let d = p - f.eye;
    let z = d.dot(dir);
    if z < 0.3 {
        return None;
    }
    let t = physics::math::sin(f.fov * 0.5) / physics::math::cos(f.fov * 0.5);
    Some((w * 0.5 * (1.0 + d.dot(right) / (z * t * (w / h))), h * 0.5 * (1.0 - d.dot(up) / (z * t))))
}

/// the bots' ways and where bots went (see the module header)
fn ways(s: &mut Studio, map: &Arc<Map>) {
    let nav = &map.nav;
    let (lo, hi) = game1_core::map::bounds_of(&map.data.collision_soup().0);
    let (cx, cz) = ((lo[0] + hi[0]) as f64 * 0.5, (lo[2] + hi[2]) as f64 * 0.5);
    let (sx, sz) = ((hi[0] - lo[0]) as f64, (hi[2] - lo[2]) as f64);
    let height = 100.0;
    let ext = (sz * 0.5).max(sx * 0.5 * 9.0 / 16.0) + 2.0;
    let f = Frame { eye: Vec3::new(cx, height, cz), yaw: 0.0, pitch: -core::f64::consts::FRAC_PI_2 + 0.002, fov: 2.0 * physics::math::atan2(ext, height), time: 50.0, ..Frame::default() };
    let low = nav.points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let graph = |img: &mut [u8]| {
        // the links: one way first (drops), then both ways
        for (a, ls) in nav.links.iter().enumerate() {
            for l in ls {
                let (Some(pa), Some(pb)) = (project(&f, nav.points[a]), project(&f, nav.points[l.to])) else { continue };
                let colour = match l.kind {
                    LINK_STAIRS => [255, 212, 0, 255],
                    LINK_RAMP => [255, 128, 0, 255],
                    LINK_DROP => [255, 0, 255, 210],
                    _ => [255, 255, 255, 120],
                };
                stroke(img, pa, pb, if l.kind == LINK_DROP { 1.2 } else { 1.6 }, colour);
                if l.kind == LINK_DROP {
                    // (where it lands: a point a little before the lower way point)
                    let t = 0.85;
                    disc(img, pa.0 + (pb.0 - pa.0) * t, pa.1 + (pb.1 - pa.1) * t, 3.0, colour);
                }
            }
        }
        for (k, p) in nav.points.iter().enumerate() {
            let Some(q) = project(&f, *p) else { continue };
            if nav.high(k) {
                disc(img, q.0, q.1, 7.0, [0, 0, 0, 255]);
                disc(img, q.0, q.1, 5.0, [0, 230, 255, 255]);
            } else {
                disc(img, q.0, q.1, 4.5, [0, 0, 0, 255]);
                disc(img, q.0, q.1, 3.0, [255, 255, 255, 255]);
            }
        }
    };
    s.save_over("wege", &f, &mut |img| graph(img));
    // where bots went in a minute: each alone, and eight that fight
    for (name, rooms) in [("spuren_allein", (0..8u64).map(|k| (1usize, 31 + k)).collect::<Vec<_>>()), ("spuren_kampf", alloc::vec![(8usize, 31u64)])] {
        let mut trail: Vec<Vec3> = Vec::new();
        for (bots, seed) in rooms {
            let mut m = Match::new(MatchConfig { bots, seed, ..MatchConfig::default() }, map.clone());
            for t in 1..=60 * RATE {
                game::net::server::RoomSim::step(&mut m, t, 1.0 / RATE as f64, &[]);
                if t % 6 == 0 {
                    trail.extend(m.figures().values().filter(|f| !f.state.dead()).map(|f| f.state.feet()));
                }
            }
        }
        s.save_over(name, &f, &mut |img| {
            graph(img);
            for p in &trail {
                if let Some(q) = project(&f, *p) {
                    let colour = if p.y - low >= HIGH { [230, 30, 30, 255] } else { [30, 90, 255, 200] };
                    disc(img, q.0, q.1, 2.2, colour);
                }
            }
        });
    }
}

/// `game1 --map-pictures DIR [FILE.g1m ...]` -> exit code
pub fn maps(dir: &str, files: &[String]) -> i32 {
    let dev = match device("map pictures") {
        Ok(d) => d,
        Err(e) => {
            out(&format!("map pictures: {}\n", e));
            return 1;
        }
    };
    let dir = dir.trim_end_matches(['/', '\\']);
    let mut sets: Vec<(String, Arc<Map>)> = Vec::new();
    if files.is_empty() {
        for info in game1_core::map::MAPS {
            if let Some(m) = game1_core::map::load(info.id) {
                sets.push((info.name.to_lowercase(), m));
            }
        }
    } else {
        for f in files {
            match plat::read_file(f).ok_or_else(|| String::from("cannot be read")).and_then(|b| Map::parse(&b)) {
                Ok(m) => sets.push((m.data.name.to_lowercase(), Arc::new(m))),
                Err(e) => {
                    out(&format!("map pictures: {}: {}\n", f, e));
                    return 1;
                }
            }
        }
    }
    let mut failed = 0;
    for (name, map) in sets {
        let sub = format!("{}/{}", dir, name);
        if !plat::mkdir(&sub) {
            out(&format!("map pictures: {} cannot be made\n", sub));
            return 1;
        }
        failed += map_set(&dev, map, &sub);
    }
    if failed == 0 { 0 } else { 1 }
}
