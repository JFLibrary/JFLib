// shell -- the Werfer's shells: the third kind of replicated entity, simulated by the server on the grid of 1/1024 m,
// swept against the map and the figures' capsules so that none passes through anything, and the burst's damage
//
//   Shell         who shot it, the tick, where from and how fast (both on the grid), whether it burst and where.  Nothing
//                 of it changes while it flies: place(age) says where it is after so many ticks in whole numbers, at(age)
//                 in between; a snapshot carries it once, and a client computes the flight itself
//   first_hit     a shell's way through one tick against the map and the figures: the first contact (a ball of
//                 SHELL_RADIUS cast along the way; a figure's own way through the tick is taken into account)
//   burst_points  what a burst does to a figure: SPLASH_DAMAGE falling to 0 at SPLASH_RADIUS from its capsule, only
//                 where the map does not stand between the burst and the figure's head, middle and legs
//
// No lag compensation here: a shell flies in the server's present, and who it meets stands there (docs/GAME1.md,
// "Geschosse").  It starts at the eye, so it goes where the crosshair points, and the ball lies inside the shooter's
// own capsule at first: it never starts in a wall.

use physics::{Filter, Iso, Shape, Vec3, World};

use game::net::quant::{angle_f, pitch_f, round_i64, vec_f, vec_q};
use game::net::snapshot::NetState;

use crate::map::Map;
use crate::movement::Mover;
use crate::rules::{KIND_SHELL, RATE, SHELL_FIELDS, SHELL_RADIUS, SHELL_SPEED, SPLASH_DAMAGE, SPLASH_RADIUS};

/// the bit of the last field: it burst
const BURST: i32 = 1 << 16;

/// a shell (see the module header)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shell {
    /// the figure that shot it
    pub owner: u16,
    /// the tick of the shot (age 0)
    pub born: u32,
    /// where it started, in 1/1024 m; once burst: where
    pub pos: [i32; 3],
    /// its velocity in 1/1024 m/s
    pub vel: [i32; 3],
    pub burst: bool,
}

impl Shell {
    /// a shell shot in `tick` from an eye along a view (NetInput's angles: the client's prediction has the same)
    pub fn launch(owner: u16, tick: u32, eye: Vec3, yaw: u16, pitch: i16) -> Shell {
        let (dir, _, _) = game::camera::basis(angle_f(yaw), pitch_f(pitch));
        Shell { owner, born: tick, pos: vec_q(eye), vel: vec_q(dir * SHELL_SPEED), burst: false }
    }

    /// where it is `age` ticks after the shot, on the grid (whole numbers: no error adds up)
    pub fn place(&self, age: u32) -> [i32; 3] {
        let half = RATE as i64 / 2;
        let mut p = self.pos;
        for (p, v) in p.iter_mut().zip(self.vel) {
            let n = v as i64 * age as i64;
            *p = (*p as i64 + (n + half).div_euclid(RATE as i64)) as i32;
        }
        p
    }

    /// where it is at any age in ticks (metres): what a frame shows
    pub fn at(&self, age: f64) -> Vec3 {
        vec_f(self.pos) + vec_f(self.vel) * (age / RATE as f64)
    }

    /// as a replicated entity
    pub fn state(&self) -> NetState {
        let last = self.owner as i32 | if self.burst { BURST } else { 0 };
        let f: [i32; SHELL_FIELDS] = [self.pos[0], self.pos[1], self.pos[2], self.vel[0], self.vel[1], self.vel[2], self.born as i32, last];
        NetState::new(KIND_SHELL, &f)
    }

    /// of a replicated entity (None: another kind)
    pub fn of(s: &NetState) -> Option<Shell> {
        let f = &s.fields;
        (s.kind == KIND_SHELL).then(|| Shell { owner: f[7] as u16, born: f[6] as u32, pos: [f[0], f[1], f[2]], vel: [f[3], f[4], f[5]], burst: f[7] & BURST != 0 })
    }

    /// it burst at p
    pub fn burst_at(&self, p: Vec3) -> Shell {
        Shell { pos: vec_q(p), burst: true, ..*self }
    }
}

/// a figure in a shell's way: its capsule and the centre at the tick's start and end
#[derive(Clone, Debug)]
pub struct Target {
    pub id: u16,
    pub shape: Shape,
    pub from: Vec3,
    pub to: Vec3,
}

/// the first contact of a shell on its way from a to b through a tick: how much of the way (0 ..= 1) and the figure
/// (None: the map); `owner` is never in its own shell's way.  At the same place a figure counts before the map, then
/// the smaller id
pub fn first_hit(world: &World, a: Vec3, b: Vec3, owner: u16, targets: &[Target]) -> Option<(f64, Option<u16>)> {
    let ball = Shape::sphere(SHELL_RADIUS);
    let way = b - a;
    let mut best = world.cast(&ball, &Iso::at(a), way, &Filter::ALL).map(|(_, h)| (h.fraction, None));
    for t in targets {
        if t.id == owner {
            continue;
        }
        // (the figure moves too: the shell's way as the figure sees it)
        if let Some(h) = physics::query::cast(&ball, &Iso::at(a), way - (t.to - t.from), &t.shape, &Iso::at(t.from)) {
            if best.is_none_or(|x| h.fraction < x.0 || (h.fraction == x.0 && x.1.is_none())) {
                best = Some((h.fraction, Some(t.id)));
            }
        }
    }
    best
}

/// the points a burst does at `d` metres from a figure's capsule
pub fn falloff(d: f64) -> i32 {
    if d >= SPLASH_RADIUS { 0 } else { round_i64(SPLASH_DAMAGE as f64 * (1.0 - d / SPLASH_RADIUS)) as i32 }
}

/// the points a burst at `at` does to a figure whose capsule's centre is `centre` (0: too far, or the map between)
pub fn burst_points(map: &Map, mover: &Mover, at: Vec3, crouched: bool, centre: Vec3) -> i32 {
    let Some(near) = physics::query::closest_point(&mover.shape(crouched), &Iso::at(centre), at, SPLASH_RADIUS) else { return 0 };
    let points = falloff(near.distance);
    if points <= 0 {
        return 0;
    }
    let half = 0.5 * mover.height(crouched) - mover.ctrl.params().radius;
    let seen = [0.0, half, -half].iter().any(|y| map.clear(at, centre + Vec3::new(0.0, *y, 0.0)));
    if seen { points } else { 0 }
}
