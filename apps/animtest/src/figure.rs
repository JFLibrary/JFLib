// figure -- the demo figure of the stage: a blocky person of 17 parts on 16 bones (a root on the ground, pelvis,
// torso, head with a cap, upper and lower arms, hands, upper and lower legs, feet), facing +Z, 1.85 m tall; its clips
// idle, walk, run, wave (an upper-body layer on the right arm) and turn (90 degrees to the left on the spot), its state
// machine (idle, move: a blend space of walk and run over the speed, turn), and Walker: one figure stepped in the
// world -- the machine, the wave layer, feet planted on uneven ground by two-bone IK, the head looking at a point.
// Game 2's real figures come from JFScript later; this one is Rust in the test app.

use alloc::vec;
use alloc::vec::Vec;

use anim::blend::{self, Mask};
use anim::ik::{self, LookAt, TwoBone};
use anim::{BlendSpace1D, Bone, Clip, ClipEvent, Cond, Event, Interp, Machine, Path, Pose, Quat, RootMotion, Runtime, Skeleton, State, Track,
           Transform, Transition, Vec3, Wrap};
use physics::math::{cos, sin};

pub const ROOT: usize = 0;
pub const PELVIS: usize = 1;
pub const TORSO: usize = 2;
pub const HEAD: usize = 3;
pub const UPPER_ARM_L: usize = 4;
pub const LOWER_ARM_L: usize = 5;
pub const HAND_L: usize = 6;
pub const UPPER_ARM_R: usize = 7;
pub const LOWER_ARM_R: usize = 8;
pub const HAND_R: usize = 9;
pub const UPPER_LEG_L: usize = 10;
pub const LOWER_LEG_L: usize = 11;
pub const FOOT_L: usize = 12;
pub const UPPER_LEG_R: usize = 13;
pub const LOWER_LEG_R: usize = 14;
pub const FOOT_R: usize = 15;

/// clips of the demo, in this order
pub const IDLE: usize = 0;
pub const WALK: usize = 1;
pub const RUN: usize = 2;
pub const WAVE: usize = 3;
pub const TURN: usize = 4;

/// parameters of the machine
pub const P_SPEED: usize = 0;
pub const P_TURN: usize = 1;

/// footstep event ids
pub const STEP_L: u32 = 0;
pub const STEP_R: u32 = 1;

/// walk: 1.4 m/s, a cycle of 1 s; run: 4 m/s, a cycle of 0.7 s
pub const WALK_SPEED: f64 = 1.4;
pub const WALK_T: f64 = 1.0;
pub const RUN_SPEED: f64 = 4.0;
pub const RUN_T: f64 = 0.7;

const DEG: f64 = core::f64::consts::PI / 180.0;
const TAU: f64 = core::f64::consts::TAU;

/// a box part: its bone, size, centre in the bone's space, colour (sRGB 0 ..= 1)
#[derive(Clone, Copy, Debug)]
pub struct PartDesc {
    pub name: &'static str,
    pub bone: usize,
    pub size: Vec3,
    pub centre: Vec3,
    pub color: [f64; 3],
}

const SKIN: [f64; 3] = [0.93, 0.76, 0.62];
const SHIRT: [f64; 3] = [0.92, 0.91, 0.86];
const VEST: [f64; 3] = [0.24, 0.30, 0.26];
const TROUSERS: [f64; 3] = [0.38, 0.29, 0.21];
const SHOES: [f64; 3] = [0.12, 0.10, 0.09];
const CAP: [f64; 3] = [0.40, 0.40, 0.42];

/// the skeleton: Y up, facing +Z (its left at +X), the root on the ground under the pelvis
pub fn skeleton() -> Skeleton {
    let b = |name: &str, parent: Option<usize>, x: f64, y: f64, z: f64| Bone::new(name, parent, Transform::at(Vec3::new(x, y, z)));
    // the arms hang a little outward (5 degrees about Z)
    let arm = |name: &str, x: f64, side: f64| {
        Bone::new(name, Some(TORSO), Transform::new(Vec3::new(x, 0.46, 0.0), Quat::from_axis_angle(Vec3::Z, side * 5.0 * DEG)))
    };
    Skeleton::new(vec![
        b("root", None, 0.0, 0.0, 0.0),
        b("pelvis", Some(ROOT), 0.0, 0.95, 0.0),
        b("torso", Some(PELVIS), 0.0, 0.08, 0.0),
        b("head", Some(TORSO), 0.0, 0.52, 0.0),
        arm("upper_arm_l", 0.21, 1.0),
        b("lower_arm_l", Some(UPPER_ARM_L), 0.0, -0.28, 0.0),
        b("hand_l", Some(LOWER_ARM_L), 0.0, -0.25, 0.0),
        arm("upper_arm_r", -0.21, -1.0),
        b("lower_arm_r", Some(UPPER_ARM_R), 0.0, -0.28, 0.0),
        b("hand_r", Some(LOWER_ARM_R), 0.0, -0.25, 0.0),
        b("upper_leg_l", Some(PELVIS), 0.1, -0.04, 0.0),
        b("lower_leg_l", Some(UPPER_LEG_L), 0.0, -0.43, 0.0),
        b("foot_l", Some(LOWER_LEG_L), 0.0, -0.42, 0.0),
        b("upper_leg_r", Some(PELVIS), -0.1, -0.04, 0.0),
        b("lower_leg_r", Some(UPPER_LEG_R), 0.0, -0.43, 0.0),
        b("foot_r", Some(LOWER_LEG_R), 0.0, -0.42, 0.0),
    ])
    .expect("the demo skeleton")
}

/// the 17 parts
pub fn parts() -> Vec<PartDesc> {
    let p = |name, bone, size: [f64; 3], centre: [f64; 3], color| PartDesc { name, bone, size: Vec3::from(size), centre: Vec3::from(centre), color };
    vec![
        p("pelvis", PELVIS, [0.32, 0.17, 0.2], [0.0, 0.0, 0.0], TROUSERS),
        p("torso", TORSO, [0.36, 0.46, 0.22], [0.0, 0.25, 0.0], VEST),
        p("head", HEAD, [0.22, 0.26, 0.24], [0.0, 0.16, 0.0], SKIN),
        p("nose", HEAD, [0.05, 0.06, 0.06], [0.0, 0.13, 0.14], [0.85, 0.62, 0.50]),
        p("cap", HEAD, [0.25, 0.08, 0.27], [0.0, 0.31, 0.0], CAP),
        p("brim", HEAD, [0.24, 0.025, 0.11], [0.0, 0.28, 0.17], CAP),
        p("upper_arm_l", UPPER_ARM_L, [0.1, 0.3, 0.1], [0.0, -0.13, 0.0], SHIRT),
        p("lower_arm_l", LOWER_ARM_L, [0.09, 0.27, 0.09], [0.0, -0.12, 0.0], SHIRT),
        p("hand_l", HAND_L, [0.08, 0.1, 0.06], [0.0, -0.05, 0.0], SKIN),
        p("upper_arm_r", UPPER_ARM_R, [0.1, 0.3, 0.1], [0.0, -0.13, 0.0], SHIRT),
        p("lower_arm_r", LOWER_ARM_R, [0.09, 0.27, 0.09], [0.0, -0.12, 0.0], SHIRT),
        p("hand_r", HAND_R, [0.08, 0.1, 0.06], [0.0, -0.05, 0.0], SKIN),
        p("upper_leg_l", UPPER_LEG_L, [0.14, 0.45, 0.15], [0.0, -0.2, 0.0], TROUSERS),
        p("lower_leg_l", LOWER_LEG_L, [0.12, 0.44, 0.12], [0.0, -0.21, 0.0], TROUSERS),
        p("foot_l", FOOT_L, [0.11, 0.07, 0.25], [0.0, -0.025, 0.05], SHOES),
        p("upper_leg_r", UPPER_LEG_R, [0.14, 0.45, 0.15], [0.0, -0.2, 0.0], TROUSERS),
        p("lower_leg_r", LOWER_LEG_R, [0.12, 0.44, 0.12], [0.0, -0.21, 0.0], TROUSERS),
        p("foot_r", FOOT_R, [0.11, 0.07, 0.25], [0.0, -0.025, 0.05], SHOES),
    ]
}

/// a rotation by Euler angles in degrees, q = Rz Ry Rx (a vector is turned about X first)
fn euler(x: f64, y: f64, z: f64) -> Quat {
    Quat::from_axis_angle(Vec3::Z, z * DEG).mul(Quat::from_axis_angle(Vec3::Y, y * DEG)).mul(Quat::from_axis_angle(Vec3::X, x * DEG))
}

/// a periodic table of 8 values (phases 0, 1/8, ..) at phase p by a smooth (Catmull-Rom) curve
fn table(v: &[f64; 8], p: f64) -> f64 {
    let x = (p - anim::floor(p)) * 8.0;
    let i = anim::floor(x) as i64;
    let s = x - i as f64;
    let at = |k: i64| v[k.rem_euclid(8) as usize];
    let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
    let s2 = s * s;
    let s3 = s2 * s;
    0.5 * (2.0 * p1 + (p2 - p0) * s + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * s2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * s3)
}

/// keys at n even steps over a cycle of t seconds (n + 1 keys: the last equals the first)
fn times(n: usize, t: f64) -> Vec<f64> {
    (0..=n).map(|k| if k == n { t } else { t * k as f64 / n as f64 }).collect()
}

/// a rotation track from a function of the phase, n linear (slerp) keys
fn rot_linear(bone: usize, n: usize, t: f64, f: &dyn Fn(f64) -> Quat) -> Track {
    let keys: Vec<(f64, Quat)> = times(n, t).into_iter().map(|tk| (tk, f(tk / t))).collect();
    Track::rotation(bone, Interp::Linear, &keys).expect("track")
}

/// a rotation track from a function of the phase, n cubic keys with Catmull-Rom tangents on the quaternions (periodic)
fn rot_cubic(bone: usize, n: usize, t: f64, f: &dyn Fn(f64) -> Quat) -> Track {
    let h = t / n as f64;
    let q: Vec<Quat> = (0..=n + 1).map(|k| f((k as f64 - 0.0) / n as f64)).collect();
    let prev = f(-1.0 / n as f64);
    let align = |a: Quat, r: Quat| if a.dot(r) < 0.0 { Quat::new(-a.x, -a.y, -a.z, -a.w) } else { a };
    let mut keys = Vec::with_capacity(n + 1);
    for k in 0..=n {
        let here = q[k];
        let before = align(if k == 0 { prev } else { q[k - 1] }, here);
        let after = align(q[k + 1], here);
        let m = Quat::new((after.x - before.x) / (2.0 * h), (after.y - before.y) / (2.0 * h), (after.z - before.z) / (2.0 * h), (after.w - before.w) / (2.0 * h));
        keys.push((if k == n { t } else { h * k as f64 }, m, here, m));
    }
    Track::cubic_rotation(bone, &keys).expect("track")
}

/// a translation track from a function of the phase and its derivative (per phase), n cubic keys
fn pos_cubic(bone: usize, n: usize, t: f64, f: &dyn Fn(f64) -> (Vec3, Vec3)) -> Track {
    let keys: Vec<(f64, Vec3, Vec3, Vec3)> = times(n, t)
        .into_iter()
        .map(|tk| {
            let (v, d) = f(tk / t);
            let m = d / t; // per second
            (tk, m, v, m)
        })
        .collect();
    Track::cubic3(bone, Path::Translation, &keys).expect("track")
}

/// the gait tables of a leg (8 phases from its heel strike): hip, knee, ankle about X in degrees
struct Gait {
    hip: [f64; 8],
    knee: [f64; 8],
    ankle: [f64; 8],
}

const WALK_GAIT: Gait = Gait {
    hip: [-25.0, -16.0, -5.0, 6.0, 16.0, 18.0, -2.0, -20.0],
    knee: [4.0, 14.0, 8.0, 4.0, 10.0, 38.0, 58.0, 26.0],
    ankle: [-12.0, 2.0, 4.0, 6.0, 14.0, 22.0, 4.0, -8.0],
};

const RUN_GAIT: Gait = Gait {
    hip: [-40.0, -22.0, 0.0, 22.0, 30.0, 15.0, -20.0, -45.0],
    knee: [20.0, 35.0, 25.0, 25.0, 60.0, 100.0, 95.0, 50.0],
    ankle: [-5.0, 10.0, 15.0, 25.0, 30.0, 10.0, -5.0, -10.0],
};

/// a locomotion cycle: legs from the gait (cubic), arms swinging against them (linear), the pelvis bobbing and
/// turning, the torso against it, the root moving `stride` metres along +Z per cycle (linear: root motion)
#[allow(clippy::too_many_arguments)]
fn locomotion(name: &str, t: f64, stride: f64, g: &Gait, arm_swing: f64, elbow: (f64, f64), bob: (f64, f64, f64), lean: f64, twist: f64) -> Clip {
    let n = 16;
    let leg = |hip: usize, knee: usize, ankle: usize, shift: f64, side: f64| -> [Track; 3] {
        [
            rot_cubic(hip, n, t, &move |p| euler(table(&g.hip, p + shift), 0.0, side * 2.0)),
            rot_cubic(knee, n, t, &move |p| euler(table(&g.knee, p + shift), 0.0, 0.0)),
            rot_cubic(ankle, n, t, &move |p| euler(table(&g.ankle, p + shift), 0.0, 0.0)),
        ]
    };
    let [hl, kl, al] = leg(UPPER_LEG_L, LOWER_LEG_L, FOOT_L, 0.0, 1.0);
    let [hr, kr, ar] = leg(UPPER_LEG_R, LOWER_LEG_R, FOOT_R, 0.5, -1.0);
    let arm = |sh: usize, el: usize, shift: f64, side: f64| -> [Track; 2] {
        [
            rot_linear(sh, n, t, &move |p| euler(arm_swing * cos(TAU * (p + shift)), 0.0, side * 5.0)),
            rot_linear(el, n, t, &move |p| euler(elbow.0 - elbow.1 * (0.5 - 0.5 * cos(TAU * (p + shift))), 0.0, 0.0)),
        ]
    };
    // the left arm swings back while the left leg is forward
    let [sl, el] = arm(UPPER_ARM_L, LOWER_ARM_L, 0.0, 1.0);
    let [sr, er] = arm(UPPER_ARM_R, LOWER_ARM_R, 0.5, -1.0);
    let (base, amp, delay) = bob;
    let pelvis_pos = pos_cubic(PELVIS, n, t, &move |p| {
        let a = 2.0 * TAU * (p - delay);
        (Vec3::new(0.0, base - amp * cos(a), 0.0), Vec3::new(0.0, amp * 2.0 * TAU * sin(a), 0.0))
    });
    let pelvis_rot = rot_linear(PELVIS, n, t, &move |p| euler(0.0, -twist * cos(TAU * p), 2.0 * sin(TAU * p)));
    let torso = rot_linear(TORSO, n, t, &move |p| euler(lean, 1.6 * twist * cos(TAU * p), 0.0));
    let head = rot_linear(HEAD, n, t, &move |p| euler(-lean * 0.6, -0.6 * twist * cos(TAU * p), 0.0));
    let root = Track::vec3(ROOT, Path::Translation, Interp::Linear, &[(0.0, Vec3::ZERO), (t, Vec3::new(0.0, 0.0, stride))]).expect("track");
    Clip::new(name, t, vec![root, pelvis_pos, pelvis_rot, torso, head, hl, kl, al, hr, kr, ar, sl, el, sr, er])
        .expect("clip")
        .with_events(vec![ClipEvent { time: 0.0, id: STEP_L }, ClipEvent { time: t * 0.5, id: STEP_R }])
        .expect("events")
        .with_root_motion(ROOT)
}

/// standing: breathing, a slow look around, a little sway; 4 s, no root motion
fn idle() -> Clip {
    let t = 4.0;
    let n = 16;
    let torso = rot_linear(TORSO, n, t, &|p| euler(1.5 * sin(TAU * p), 0.0, 0.0));
    let head = rot_linear(HEAD, n, t, &|p| euler(-1.5 * sin(TAU * p), 10.0 * sin(TAU * p), 0.0));
    let arm = |bone: usize, side: f64| rot_linear(bone, n, t, &move |p| euler(-3.0, 0.0, side * (5.0 + 2.0 * sin(TAU * p))));
    let pelvis = pos_cubic(PELVIS, n, t, &|p| (Vec3::new(0.012 * sin(TAU * p), 0.95, 0.0), Vec3::new(0.012 * TAU * cos(TAU * p), 0.0, 0.0)));
    let elbow = |bone: usize| rot_linear(bone, n, t, &|_| euler(-8.0, 0.0, 0.0));
    Clip::new("idle", t, vec![torso, head, arm(UPPER_ARM_L, 1.0), arm(UPPER_ARM_R, -1.0), pelvis, elbow(LOWER_ARM_L), elbow(LOWER_ARM_R)]).expect("clip")
}

/// the right arm raised, the forearm waving; 1.6 s.  A layer: the machine's pose takes it on the right arm
fn wave() -> Clip {
    let t = 1.6;
    let up = Track::rotation(UPPER_ARM_R, Interp::Linear, &[(0.0, euler(-15.0, 0.0, -150.0)), (t, euler(-15.0, 0.0, -150.0))]).expect("track");
    let swing: Vec<(f64, Quat)> = [35.0, -15.0, 35.0, -15.0, 35.0].iter().enumerate().map(|(k, a)| (0.4 * k as f64, euler(0.0, 0.0, *a))).collect();
    let fore = Track::rotation(LOWER_ARM_R, Interp::Linear, &swing).expect("track");
    // the hand: open (step keys: a flat hand, then turned to the front)
    let hand = Track::rotation(HAND_R, Interp::Step, &[(0.0, euler(0.0, 0.0, 0.0)), (0.8, euler(0.0, 20.0, 0.0))]).expect("track");
    Clip::new("wave", t, vec![up, fore, hand]).expect("clip")
}

/// 90 degrees to the left on the spot in 0.9 s (eased: cubic with zero tangents), two small steps; root motion
fn turn() -> Clip {
    let t = 0.9;
    let z = Quat::new(0.0, 0.0, 0.0, 0.0);
    let yaw = Track::cubic_rotation(ROOT, &[(0.0, z, Quat::IDENTITY, z), (t, z, anim::from_yaw(90.0 * DEG), z)]).expect("track");
    let lift = |bone: usize, t0: f64, a: f64| {
        Track::rotation(bone, Interp::Linear, &[(0.0, Quat::IDENTITY), (t0, Quat::IDENTITY), (t0 + 0.15, euler(a, 0.0, 0.0)), (t0 + 0.3, Quat::IDENTITY), (t, Quat::IDENTITY)])
            .expect("track")
    };
    let tracks = vec![
        yaw,
        lift(UPPER_LEG_L, 0.1, -20.0),
        lift(LOWER_LEG_L, 0.1, 35.0),
        lift(UPPER_LEG_R, 0.5, -20.0),
        lift(LOWER_LEG_R, 0.5, 35.0),
    ];
    Clip::new("turn", t, tracks)
        .expect("clip")
        .with_events(vec![ClipEvent { time: 0.4, id: STEP_L }, ClipEvent { time: 0.8, id: STEP_R }])
        .expect("events")
        .with_root_motion(ROOT)
}

/// the clips: IDLE, WALK, RUN, WAVE, TURN
pub fn clips() -> Vec<Clip> {
    vec![
        idle(),
        locomotion("walk", WALK_T, WALK_SPEED * WALK_T, &WALK_GAIT, 18.0, (-10.0, 15.0), (0.95, 0.015, 0.0), 3.0, 6.0),
        locomotion("run", RUN_T, RUN_SPEED * RUN_T, &RUN_GAIT, 35.0, (-80.0, 15.0), (0.90, 0.035, 0.1), 12.0, 10.0),
        wave(),
        turn(),
    ]
}

/// idle, move (walk at 1.4 m/s and run at 4 m/s over P_SPEED), turn (on P_TURN, back to idle at its end)
pub fn machine() -> Machine {
    let space = BlendSpace1D::new(vec![(WALK_SPEED, WALK), (RUN_SPEED, RUN)]).expect("space");
    Machine::new(
        vec![State::clip("idle", IDLE, Wrap::Loop, 1.0), State::blend("move", space, P_SPEED), State::clip("turn", TURN, Wrap::Clamp, 1.0)],
        vec![
            Transition::new(Some(0), 1, &[Cond::Above(P_SPEED, 0.05)], 0.3),
            Transition::new(Some(1), 0, &[Cond::Below(P_SPEED, 0.05)], 0.3),
            Transition::new(Some(0), 2, &[Cond::Set(P_TURN)], 0.2),
            Transition::new(Some(2), 0, &[Cond::Ended], 0.25),
        ],
        0,
        2,
    )
    .expect("machine")
}

/// the ground of the walker's world: gentle waves and a step 12 cm high from z = 6 m on
pub fn ground(x: f64, z: f64) -> f64 {
    0.15 * sin(0.7 * x) * cos(0.5 * z) + if z > 6.0 { 0.12 } else { 0.0 }
}

/// the ground's normal (by differences)
fn ground_normal(x: f64, z: f64) -> Vec3 {
    let e = 1e-3;
    let dx = (ground(x + e, z) - ground(x - e, z)) / (2.0 * e);
    let dz = (ground(x, z + e) - ground(x, z - e)) / (2.0 * e);
    Vec3::new(-dx, 1.0, -dz).normalize_or_zero()
}

/// one figure stepped in the world: its placement on the ground, the machine, the wave layer, IK
pub struct Walker {
    pub sk: Skeleton,
    pub clips: Vec<Clip>,
    pub machine: Machine,
    pub rt: Runtime,
    pub params: Vec<f64>,
    /// the wave layer's weight (0 ..= 1)
    pub wave: f64,
    wave_time: f64,
    /// where the figure stands (y: the ground under it) and which way it faces (yaw)
    pub pos: Vec3,
    pub heading: f64,
    /// a point in the world the head looks at (None: no look)
    pub look: Option<Vec3>,
    /// plant the feet on ground()
    pub plant: bool,
    pub pose: Pose,
    pub model: Vec<Transform>,
    layer: Pose,
    mask: Mask,
    pub events: Vec<Event>,
    pub motion: RootMotion,
}

impl Walker {
    pub fn new() -> Walker {
        let sk = skeleton();
        let machine = machine();
        let rt = machine.runtime(&sk);
        let mask = Mask::subtree(&sk, UPPER_ARM_R);
        Walker {
            pose: sk.rest_pose(),
            layer: sk.rest_pose(),
            model: Vec::with_capacity(sk.len()),
            clips: clips(),
            sk,
            machine,
            rt,
            params: vec![0.0; 2],
            wave: 0.0,
            wave_time: 0.0,
            pos: Vec3::ZERO,
            heading: 0.0,
            look: None,
            plant: true,
            mask,
            events: Vec::new(),
            motion: RootMotion::NONE,
        }
    }

    /// a placement of the figure in the world (root on the ground, facing heading)
    pub fn place(&self) -> Transform {
        Transform::new(self.pos, anim::from_yaw(self.heading))
    }

    /// one step of dt: the machine (events, root motion moves the figure), the pose with the wave layer, IK
    pub fn step(&mut self, dt: f64) {
        self.events.clear();
        self.motion = self.machine.step(&mut self.rt, &self.sk, &self.clips, &self.params, dt, &mut self.events);
        let (p, h) = self.motion.apply(self.pos, self.heading);
        self.pos = Vec3::new(p.x, ground(p.x, p.z), p.z);
        self.heading = h;
        self.wave_time += dt;
        self.machine.pose(&mut self.rt, &self.sk, &self.clips, &mut self.pose);
        if self.wave > 0.0 {
            self.clips[WAVE].sample(&self.sk, self.wave_time, Wrap::Loop, &mut self.layer);
            blend::blend_masked(&mut self.pose, &self.layer, self.wave, &self.mask);
        }
        self.sk.model(&self.pose, &mut self.model);
        if self.plant {
            self.plant_feet();
        }
        if let Some(at) = self.look {
            let target = self.place().inverse_point(at);
            let head = LookAt { bone: HEAD, forward: Vec3::Z, up: Vec3::Y, max_yaw: 70.0 * DEG, max_pitch: 35.0 * DEG };
            let torso = LookAt { bone: TORSO, forward: Vec3::Z, up: Vec3::Y, max_yaw: 25.0 * DEG, max_pitch: 10.0 * DEG };
            let _ = ik::look_chain(&self.sk, &mut self.pose, &mut self.model, &[(torso, 0.3), (head, 1.0)], target, 1.0);
        }
    }

    /// the feet on the ground: each ankle raised or lowered by the ground under it (relative to the ground under the
    /// figure), the pelvis lowered by the lower of the two, the legs by two-bone IK (knees forward), the feet tilted
    /// with the ground
    fn plant_feet(&mut self) {
        let place = self.place();
        let feet = [(UPPER_LEG_L, LOWER_LEG_L, FOOT_L), (UPPER_LEG_R, LOWER_LEG_R, FOOT_R)];
        let mut lift = [0.0f64; 2];
        for (k, &(_, _, foot)) in feet.iter().enumerate() {
            let w = place.transform_point(self.model[foot].pos);
            lift[k] = ground(w.x, w.z) - self.pos.y;
        }
        let down = lift[0].min(lift[1]).min(0.0);
        if down < 0.0 {
            self.pose.local[PELVIS].pos.y += down;
            self.sk.model_from(&self.pose, PELVIS, &mut self.model);
        }
        let targets: [Vec3; 2] = core::array::from_fn(|k| {
            let a = self.model[feet[k].2].pos;
            Vec3::new(a.x, a.y + lift[k] - down, a.z)
        });
        for (k, &(upper, lower, end)) in feet.iter().enumerate() {
            let knee = self.model[lower].pos;
            let pole = knee + Vec3::new(0.0, 0.0, 1.0);
            let _ = ik::two_bone(&self.sk, &mut self.pose, &mut self.model, TwoBone { upper, lower, end }, targets[k], pole, 1.0);
            // the foot tilted with the ground: the turn that takes up to the ground's normal, on top of the gait's own
            // pitch (align with the local axis that points up in model space now)
            let w = place.transform_point(self.model[end].pos);
            let n = place.rot.inverse_rotate(ground_normal(w.x, w.z));
            let up = self.model[end].rot.inverse_rotate(Vec3::Y);
            let _ = ik::align(&self.sk, &mut self.pose, &mut self.model, end, up, n, 1.0);
        }
    }
}

/// a placement's inverse applied to a point (no scale)
trait Inverse {
    fn inverse_point(&self, p: Vec3) -> Vec3;
}

impl Inverse for Transform {
    fn inverse_point(&self, p: Vec3) -> Vec3 {
        self.rot.inverse_rotate(p - self.pos)
    }
}
