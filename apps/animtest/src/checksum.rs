// checksum -- the determinism harness: the demo figure for 20 s at 60 Hz (standing, walking, running, stopping,
// turning, waving, over uneven ground with its feet planted and its head looking at a point), every bone's model
// placement, its place in the world, root motion and events folded bit for bit into one FNV-1a hash; and the test
// file of the glTF groups read, converted and sampled.  The same numbers on Windows, Linux, macOS and in the browser
// mean every target posed the figure the same.

use anim::{Event, Rig, Transform, Vec3, Wrap};

use crate::figure::{self, Walker};

struct Hash {
    h: u64,
    n: u64,
}

impl Hash {
    fn new() -> Hash {
        Hash { h: 0xcbf2_9ce4_8422_2325, n: 0 }
    }

    fn u(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.h = (self.h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.n += 1;
    }

    fn f(&mut self, v: f64) {
        self.u(v.to_bits());
    }

    fn v(&mut self, v: Vec3) {
        self.f(v.x);
        self.f(v.y);
        self.f(v.z);
    }

    fn t(&mut self, t: &Transform) {
        self.v(t.pos);
        self.f(t.rot.x);
        self.f(t.rot.y);
        self.f(t.rot.z);
        self.f(t.rot.w);
        self.v(t.scale);
    }
}

/// the walker's parameters at a step: stand 1 s, speed up to a walk and a run, slow down, stop, turn, then walk on
/// waving; the head looks at a point on the way from 4 s on
pub fn script(w: &mut Walker, step: u32) {
    let t = step as f64 / 60.0;
    let speed = if t < 1.0 {
        0.0
    } else if t < 3.0 {
        1.4 * (t - 1.0) / 2.0
    } else if t < 5.0 {
        1.4 + 2.6 * (t - 3.0) / 2.0
    } else if t < 7.0 {
        4.0
    } else if t < 9.0 {
        4.0 * (9.0 - t) / 2.0
    } else if t < 13.0 {
        0.0
    } else if t < 20.0 {
        1.1
    } else {
        0.0
    };
    w.params[figure::P_SPEED] = speed;
    w.params[figure::P_TURN] = if (10.0..10.3).contains(&t) { 1.0 } else { 0.0 };
    w.wave = if t > 14.0 { ((t - 14.0) / 0.5).min(1.0) } else { 0.0 };
    w.look = if t > 4.0 { Some(Vec3::new(3.0, 1.7, 12.0)) } else { None };
}

/// -> (the checksum, the number of values in it)
pub fn figure() -> (u64, u64) {
    let mut h = Hash::new();
    let mut w = Walker::new();
    for step in 0..1200 {
        script(&mut w, step);
        w.step(1.0 / 60.0);
        for m in &w.model {
            h.t(m);
        }
        h.v(w.pos);
        h.f(w.heading);
        h.v(w.motion.translation);
        h.f(w.motion.yaw);
        for e in &w.events {
            match *e {
                Event::Clip { state, clip, id, weight } => {
                    h.u(state as u64);
                    h.u(clip as u64);
                    h.u(id as u64);
                    h.f(weight);
                }
                Event::Enter { state, from } => {
                    h.u(100 + state as u64);
                    h.u(from as u64);
                }
            }
        }
    }
    (h.h, h.n)
}

/// `--trace`: the checksum's walker, a line every half second (state, fade, place, heading, events so far)
pub fn trace() {
    let mut w = Walker::new();
    let mut steps = 0u32;
    for step in 0..1200 {
        script(&mut w, step);
        w.step(1.0 / 60.0);
        steps += w.events.iter().filter(|e| matches!(e, Event::Clip { weight, .. } if *weight >= 0.5)).count() as u32;
        if step % 30 == 29 {
            let name = &w.machine.states()[w.rt.state()].name;
            crate::out(&alloc::format!(
                "t {:5.2}  {:<5} {}  speed {:4.2}  at {:7.3} {:6.3} {:7.3}  heading {:7.2} deg  steps {}\n",
                (step + 1) as f64 / 60.0,
                name,
                w.rt.fading().map_or(alloc::string::String::from("       "), |f| alloc::format!("({:.2}) ", f)),
                w.params[figure::P_SPEED],
                w.pos.x,
                w.pos.y,
                w.pos.z,
                w.heading.to_degrees(),
                steps
            ));
        }
    }
}

/// the glTF test file: read, a rig of the armature, both animations as clips sampled at 300 times each
pub fn gltf() -> (u64, u64) {
    let mut h = Hash::new();
    let sp = crate::gltf_t::spec();
    let Ok(doc) = crate::gltf_t::load(&crate::gltf_t::glb(&sp.json, &sp.bin), &gltf::Limits::DEFAULT) else { return (0, 0) };
    for a in &doc.animations {
        for s in &a.samplers {
            for t in &s.times {
                h.u(t.to_bits() as u64);
            }
            for v in &s.values {
                h.u(v.to_bits() as u64);
            }
        }
    }
    let Ok(rig) = Rig::from_node(&doc, 0) else { return (h.h, h.n) };
    let mut pose = rig.skeleton.rest_pose();
    let mut model = Vec::new();
    for k in 0..doc.animations.len() {
        let Ok((clip, _)) = rig.clip(&doc, k) else { continue };
        for i in 0..300 {
            clip.sample(&rig.skeleton, i as f64 * 0.0071, Wrap::Loop, &mut pose);
            rig.skeleton.model(&pose, &mut model);
            for m in &model {
                h.t(m);
            }
        }
    }
    (h.h, h.n)
}

use alloc::vec::Vec;
