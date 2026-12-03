// pictures -- `game1 --pictures DIR`: the weapons as pictures to look at and to choose from (no test, no reference):
// offscreen through the game's own scene, PNG files.  Deterministic but for the GPU's rounding
//
//   vor_der_kamera_1 .. 4   each weapon in front of the camera at 1280 x 720, from a spawn point of the practice map
//   schuss_1 .. 4           the same 20 ms after a shot: the kick, the flash, the tracers
//   zoom                    what the Praezisionsgewehr's zoom shows
//   in_der_hand             four figures side by side, each with another weapon; in_der_hand_1 .. 4 each from near
//   geschoss                a shell in flight with its trail;  explosion_1 .. 4 a burst after 30, 100, 220 and 500 ms

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::Vec3;
use game1_core::rules::{PELLETS, W_RIFLE, W_SCATTER, ZOOM};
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
        self.v.frame = f.clone();
        let (w, h) = SIZE;
        match self.off.frame(&self.dev, &mut self.v, true, true) {
            Ok(Some(img)) => {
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
