// platform -- bodies the game moves (World::set_moving: platforms, lifts, walls) under the character controller, and
// World::set_shape: the groups "platform", "platfuzz" and "shape", their checksum (docs/PHYSICS.md, "Bewegte
// Plattformen" and "Formen ändern")
//
//   platform  scenes with exact expectations; the references are written out here (the platform's placement of each
//             tick, the turn by sine and cosine, the free flight y0 + v t - g t^2 / 2, the distances of refs.rs):
//             carried by platforms that move along x, up, down (also faster than a fall), diagonally and at 25 m/s
//             and by turntables (the feet in the platform's frame stay, the turn is reported); walking across a
//             moving platform; jumping off keeps the platform's velocity (the flight from the formula, and back on
//             it where it took off); walking off its edge; landing on one (relative velocity and impact); walls from 1
//             to 300 m/s, also 1 cm thin, push a standing figure (one skin ahead, never in or behind them); a wall
//             against a still wall and a lift into a ceiling crush (never through the still one); a falling figure
//             lands on a rising lift; a moving body far away changes no figure's step (bit for bit)
//   platfuzz  random sealed maps of "charfuzz" with bodies that move back and forth and turn (up to about 60 m/s,
//             3 rad/s) among figures of the six kinds with random inputs: never inside anything unless crushed (the
//             moving bodies against the references' distance), never through a moving body (the capsule's centre
//             on its way in the body's own frame, sampled against the references' distance), never in the other room
//   shape     set_shape: random changes of shapes (also between convex and mesh), places and motions; every query
//             bit for bit as in a world built anew with the new shapes, the trees valid; the overlap rules (a body
//             grows into another: overlap, contacts with the reference depth, a cast only going deeper, a figure
//             pushed out at its next step); a crouching figure as one body that follows its capsule: never in
//             anything

use crate::character::{DT, aabox, depth, fuzz_map, fuzz_params, random_input, spawn};
use crate::refs::{Poly, point_dist, signed_dist};
use crate::scene;
use crate::tests::random_convex;
use crate::{Ctx, Rng};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use physics::math::{self, max};
use physics::{BodyId, CharacterController, CharacterInput, CharacterState, Filter, Iso, Quat, Shape, StepEvents, Vec3, World};

const ALL: Filter = Filter::ALL;
const STILL: CharacterInput = CharacterInput { wish: Vec3::ZERO, run: false, jump: false, crouch: false };

fn ground(n: usize) -> World {
    let mut w = World::new();
    w.add(Shape::mesh(scene::flat(n, 1.0, 0.0).build()), Iso::IDENTITY);
    w
}

/// the figure's capsule for the references: its axis and radius
fn capsule_poly(ctrl: &CharacterController, st: &CharacterState) -> Poly {
    let r = ctrl.params().radius;
    let h = ctrl.height(st.crouched);
    let c = st.position + Vec3::new(0.0, 0.5 * h, 0.0);
    let a = Vec3::new(0.0, 0.5 * h - r, 0.0);
    Poly::segment(c - a, c + a, r)
}

/// the references' gap between the figure and a convex body (negative: they overlap by that much)
fn gap(ctrl: &CharacterController, st: &CharacterState, shape: &Shape, iso: &Iso) -> f64 {
    signed_dist(&capsule_poly(ctrl, st), &Poly::of(shape, iso))
}

/// steps without input until the figure stands still on the ground (at most 3 s)
fn settle(ctrl: &CharacterController, w: &World, f: &Filter, feet: Vec3) -> CharacterState {
    let mut st = CharacterState::new(feet);
    for _ in 0..180 {
        st = ctrl.step(&st, w, f, &STILL, DT).0;
        if st.grounded && st.velocity == Vec3::ZERO {
            break;
        }
    }
    st
}

/// the turn of the platform tests: about the vertical axis by `a` radians
fn turn(a: f64) -> Quat {
    Quat::from_axis_angle(Vec3::Y, a)
}

/// `d` turned about the vertical axis by `a` with sine and cosine (the reference of the turn)
fn turned(d: Vec3, a: f64) -> Vec3 {
    let (s, c) = math::sincos(a);
    Vec3::new(d.x * c + d.z * s, d.y, -d.x * s + d.z * c)
}

// ---------------------------------------------------------------- platform

pub fn scene_tests(c: &mut Ctx) {
    carry_tests(c);
    turntable_tests(c);
    walk_tests(c);
    jump_tests(c);
    land_tests(c);
    push_tests(c);
    crush_tests(c);
    far_tests(c);
}

/// a platform 4 x 0.5 x 4 m in the air at y 10 carries a figure that stands on it: the feet keep their place on it
fn carry_tests(c: &mut Ctx) {
    let ctrl = CharacterController::default();
    let half = Vec3::new(2.0, 0.25, 2.0);
    let moves = [
        ("along x", Vec3::new(3.0, 0.0, 0.0)),
        ("up", Vec3::new(0.0, 2.0, 0.0)),
        ("down", Vec3::new(0.0, -2.0, 0.0)),
        ("down faster than a fall", Vec3::new(0.0, -30.0, 0.0)),
        ("diagonally", Vec3::new(-2.0, 1.0, 4.0)),
        ("at 25 m/s", Vec3::new(0.0, 0.0, 25.0)),
    ];
    for (name, v) in moves {
        let mut w = World::new();
        let p0 = Vec3::new(0.0, 10.0, 0.0);
        let plat = w.add(Shape::cuboid(half), Iso::at(p0));
        let mut st = settle(&ctrl, &w, &ALL, Vec3::new(0.3, 10.3, -0.4));
        let rel0 = st.position - p0;
        let (mut worst, mut bad) = (0.0f64, 0u32);
        for k in 1..=120 {
            let from = Iso::at(p0 + v * ((k - 1) as f64 * DT));
            let to = Iso::at(p0 + v * (k as f64 * DT));
            w.set_moving(plat, from, to);
            let (s, ev) = ctrl.step(&st, &w, &ALL, &STILL, DT);
            worst = max(worst, (s.position - to.pos - rel0).length());
            let ok = s.grounded && s.ground_body == Some(plat) && ev.carried_by == Some(plat) && !ev.crushed && ev.pushed == 0.0 && (ev.carried - (to.pos - from.pos)).length() < 1e-9 && ev.turned == 0.0 && s.velocity.length() < 1e-9;
            bad += !ok as u32;
            st = s;
        }
        c.check(st.grounded && bad == 0 && worst < 1e-9, || format!("carried {}: the feet {:e} m off their place on the platform, {} ticks not as expected, {:?}", name, worst, bad, st));
    }
}

/// turntables: the feet turn with the table about its axis (sine and cosine), the turn is reported
fn turntable_tests(c: &mut Ctx) {
    let ctrl = CharacterController::default();
    for (rate, r0, centre) in [(1.0, 1.5, Vec3::new(0.0, 10.0, 0.0)), (-2.5, 1.2, Vec3::new(5.0, 3.0, -7.0)), (6.0, 0.8, Vec3::new(-100.0, 0.0, 40.0))] {
        let mut w = World::new();
        let table = w.add(Shape::cuboid(Vec3::new(2.0, 0.25, 2.0)), Iso::at(centre));
        let mut st = settle(&ctrl, &w, &ALL, centre + Vec3::new(r0, 0.3, 0.2));
        let f0 = st.position;
        let (mut worst, mut bad, mut turn_err) = (0.0f64, 0u32, 0.0f64);
        for k in 1..=240 {
            let (a0, a1) = (rate * (k - 1) as f64 * DT, rate * k as f64 * DT);
            w.set_moving(table, Iso::new(centre, turn(a0)), Iso::new(centre, turn(a1)));
            let (s, ev) = ctrl.step(&st, &w, &ALL, &STILL, DT);
            let want = centre + turned(f0 - centre, a1);
            worst = max(worst, (s.position - want).length());
            turn_err = max(turn_err, (ev.turned - rate * DT).abs());
            bad += !(s.grounded && ev.carried_by == Some(table) && !ev.crushed && s.velocity.length() < 1e-9) as u32;
            st = s;
        }
        c.check(bad == 0 && worst < 1e-9 && turn_err < 1e-12, || format!("a turntable at {} rad/s: the feet {:e} m off the turned place, the turn {:e} rad off, {} ticks not as expected", rate, worst, turn_err, bad));
    }
}

/// walking across a long platform that moves along x at 10 m/s: on it the figure runs as on still ground
fn walk_tests(c: &mut Ctx) {
    let ctrl = CharacterController::default();
    let run = ctrl.params().run_speed;
    let mut w = World::new();
    let p0 = Vec3::new(0.0, 5.0, 0.0);
    let v = Vec3::new(10.0, 0.0, 0.0);
    let tram = w.add(Shape::cuboid(Vec3::new(10.0, 0.25, 10.0)), Iso::at(p0));
    let mut st = settle(&ctrl, &w, &ALL, Vec3::new(0.0, 5.3, -8.0));
    let inp = CharacterInput { wish: Vec3::new(0.0, 0.0, 1.0), run: true, jump: false, crouch: false };
    let (mut prev_rel, mut worst) = (st.position - p0, 0.0f64);
    for k in 1..=90 {
        let from = Iso::at(p0 + v * ((k - 1) as f64 * DT));
        let to = Iso::at(p0 + v * (k as f64 * DT));
        w.set_moving(tram, from, to);
        let (s, _) = ctrl.step(&st, &w, &ALL, &inp, DT);
        let rel = s.position - to.pos;
        if k > 30 {
            // at full speed: the place on the platform moves by run * dt along z, nothing along x
            worst = max(worst, (rel - prev_rel - Vec3::new(0.0, 0.0, run * DT)).length());
            worst = max(worst, (s.velocity - Vec3::new(0.0, 0.0, run)).length());
        }
        prev_rel = rel;
        st = s;
    }
    c.check(st.grounded && worst < 1e-9, || format!("running across a platform at 10 m/s: {:e} off running on still ground, {:?}", worst, st));
}

/// jumping off a moving platform keeps its velocity: the flight from the formula, back on it where it took off
fn jump_tests(c: &mut Ctx) {
    let ctrl = CharacterController::default();
    let (g, j) = (ctrl.params().gravity, ctrl.jump_speed());
    for (name, v) in [("along x", Vec3::new(4.0, 0.0, 0.0)), ("a lift going up", Vec3::new(0.0, 3.0, 0.0)), ("diagonally", Vec3::new(3.0, 2.0, -1.0))] {
        let mut w = World::new();
        let p0 = Vec3::new(0.0, 10.0, 0.0);
        let plat = w.add(Shape::cuboid(Vec3::new(3.0, 0.25, 3.0)), Iso::at(p0));
        let mut st = settle(&ctrl, &w, &ALL, Vec3::new(0.0, 10.3, 0.0));
        let rel0 = st.position - p0;
        let start = st.position;
        let (mut worst, mut landed_at, mut flew) = (0.0f64, None, 0u32);
        let mut back = Vec3::ZERO;
        for k in 1..=120 {
            let from = Iso::at(p0 + v * ((k - 1) as f64 * DT));
            let to = Iso::at(p0 + v * (k as f64 * DT));
            w.set_moving(plat, from, to);
            let inp = CharacterInput { jump: k == 1, ..STILL };
            let (s, ev) = ctrl.step(&st, &w, &ALL, &inp, DT);
            if ev.landed && landed_at.is_none() {
                landed_at = Some(k);
                back = s.position - to.pos - rel0;
            } else if landed_at.is_none() {
                // in the air: x and z with the platform's velocity, y from the formula with the jump on top of it
                let t = k as f64 * DT;
                let want = start + Vec3::new(v.x * t, (j + v.y) * t - 0.5 * g * t * t, v.z * t);
                worst = max(worst, (s.position - want).length());
                flew += 1;
            }
            st = s;
        }
        // (in the platform's frame a jump on still ground: 0.69 s up and down; the landing's cast sees the platform
        // where it is at the end of the tick and the figure coming obliquely: between 0 and a skin above it)
        let skin = ctrl.params().skin;
        c.check(worst < 1e-9 && flew > 30 && landed_at.is_some() && Vec3::new(back.x, 0.0, back.z).length() < 1e-9 && back.y <= 1e-9 && back.y >= -skin && st.grounded && st.velocity.length() < 1e-6, || format!("jumping off a platform {}: {:e} m off the flight, {} ticks in the air, landed at {:?} {:e} m from the take-off on the platform, {:?}", name, worst, flew, landed_at, back.length(), st));
    }
    // walking off the edge: the velocity in the air is the one on the platform and the platform's
    let mut w = World::new();
    let (p0, v) = (Vec3::new(0.0, 10.0, 0.0), Vec3::new(0.0, 0.0, 5.0));
    let plat = w.add(Shape::cuboid(Vec3::new(2.0, 0.25, 2.0)), Iso::at(p0));
    let mut st = settle(&ctrl, &w, &ALL, Vec3::new(0.0, 10.3, 0.0));
    let inp = CharacterInput { wish: Vec3::new(1.0, 0.0, 0.0), run: true, jump: false, crouch: false };
    let mut left = None;
    for k in 1..=60 {
        w.set_moving(plat, Iso::at(p0 + v * ((k - 1) as f64 * DT)), Iso::at(p0 + v * (k as f64 * DT)));
        let before = st.velocity;
        let (s, ev) = ctrl.step(&st, &w, &ALL, &inp, DT);
        if ev.left_ground {
            left = Some((before, s.velocity));
            break;
        }
        st = s;
    }
    let ok = left.is_some_and(|(b, a)| (Vec3::new(a.x, 0.0, a.z) - Vec3::new(b.x, 0.0, b.z) - v).length() < 1e-9 && b.x > 8.9);
    c.check(ok, || format!("walking off the edge of a platform at 5 m/s: the velocity on it and after {:?}", left));
}

/// landing on a moving platform: the velocity becomes relative to it, the impact too
fn land_tests(c: &mut Ctx) {
    let ctrl = CharacterController::default();
    for (name, v) in [("along x", Vec3::new(6.0, 0.0, 0.0)), ("a rising lift", Vec3::new(0.0, 2.0, 0.0)), ("a lift going down", Vec3::new(0.0, -1.0, 0.0))] {
        let mut w = World::new();
        let p0 = Vec3::new(0.0, 0.0, 0.0);
        let plat = w.add(Shape::cuboid(Vec3::new(4.0, 0.25, 4.0)), Iso::at(p0));
        let mut st = CharacterState::new(Vec3::new(0.0, 1.5, 0.0));
        let (mut landed, mut inside) = (None, 0.0f64);
        for k in 1..=90 {
            let from = Iso::at(p0 + v * ((k - 1) as f64 * DT));
            let to = Iso::at(p0 + v * (k as f64 * DT));
            w.set_moving(plat, from, to);
            let before = st.velocity;
            let (s, ev) = ctrl.step(&st, &w, &ALL, &STILL, DT);
            inside = max(inside, -gap(&ctrl, &s, &Shape::cuboid(Vec3::new(4.0, 0.25, 4.0)), &to));
            if ev.landed && landed.is_none() {
                landed = Some((before, s.velocity, ev.impact_speed));
            }
            st = s;
        }
        // (landing turns the relative velocity's horizontal part along the ground; the impact is the speed into the
        // platform, about the fall's minus the platform's)
        let ok = landed.is_some_and(|(b, a, imp)| {
            let rel = b - v;
            (a - Vec3::new(rel.x, 0.0, rel.z)).length() < 1e-9 && imp > -rel.y - ctrl.params().gravity * DT && imp < -rel.y + ctrl.params().gravity * DT
        });
        c.check(ok && inside <= 1e-9 && st.grounded && st.ground_body == Some(plat) && st.velocity.length() < 1e-9, || format!("landing on {}: before, after, impact {:?}; {:e} m inside; {:?}", name, landed, inside, st));
    }
}

/// walls from 1 to 300 m/s (300: 5 m a tick) push a figure that stands on still ground: never in or behind them, one
/// skin ahead
fn push_tests(c: &mut Ctx) {
    let ctrl = CharacterController::default();
    let (r, skin) = (ctrl.params().radius, ctrl.params().skin);
    for (thick, speed) in [(0.5, 1.0), (0.5, 5.0), (0.5, 20.0), (0.005, 20.0), (0.005, 60.0), (0.5, 300.0), (0.005, 300.0)] {
        let mut w = ground(40);
        let half = Vec3::new(thick, 1.5, 3.0);
        let wall_shape = Shape::cuboid(half);
        let p0 = Vec3::new(14.0, 1.52, 20.0);
        let wall = w.add(wall_shape.clone(), Iso::at(p0));
        let mut st = settle(&ctrl, &w, &ALL, Vec3::new(20.0, 0.1, 20.0));
        let (mut bad, mut worst_gap, mut pushed, mut ticks) = (0u32, 0.0f64, 0.0f64, 0u32);
        let v = Vec3::new(speed, 0.0, 0.0);
        let mut k = 0;
        while k < 2000 && p0.x + v.x * k as f64 * DT < 30.0 {
            k += 1;
            let from = Iso::at(p0 + v * ((k - 1) as f64 * DT));
            let to = Iso::at(p0 + v * (k as f64 * DT));
            w.set_moving(wall, from, to);
            let (s, ev) = ctrl.step(&st, &w, &ALL, &STILL, DT);
            let g = gap(&ctrl, &s, &wall_shape, &to);
            let face = to.pos.x + thick;
            // never in the wall, never behind its face; once it reached the figure: one skin ahead of it
            bad += !(g >= -1e-9 && s.position.x - r >= face - 1e-9 && !ev.crushed && s.grounded) as u32;
            if ev.pushed > 0.0 {
                worst_gap = max(worst_gap, (g - skin).abs());
                pushed += ev.pushed;
                ticks += 1;
            }
            st = s;
        }
        let end = p0.x + v.x * k as f64 * DT + thick;
        c.check(bad == 0 && ticks > 0 && worst_gap < 1e-6 && (st.position.x - r - end - skin).abs() < 1e-6, || format!("a wall {} m thick at {} m/s: {} ticks wrong, {} pushes ({:.3} m), the gap {:e} m off the skin, the figure at {:.4} (the face {:.4})", 2.0 * thick, speed, bad, ticks, pushed, worst_gap, st.position.x - r, end));
    }
}

/// a wall pushes a figure against a still wall, a lift lifts one into a ceiling: crushed, never through the still one;
/// a figure that falls onto a rising lift lands on it and rides it
fn crush_tests(c: &mut Ctx) {
    let ctrl = CharacterController::default();
    let r = ctrl.params().radius;
    // the walls: the still one's face at x 22
    let mut w = ground(40);
    w.add(Shape::cuboid(Vec3::new(0.5, 1.5, 3.0)), Iso::at(Vec3::new(22.5, 1.52, 20.0)));
    let half = Vec3::new(0.5, 1.5, 3.0);
    let p0 = Vec3::new(17.0, 1.52, 20.0);
    let wall = w.add(Shape::cuboid(half), Iso::at(p0));
    let mut st = settle(&ctrl, &w, &ALL, Vec3::new(20.0, 0.1, 20.0));
    let (mut crushed, mut through) = (0u32, false);
    for k in 1..=120 {
        let v = Vec3::new(3.0, 0.0, 0.0);
        w.set_moving(wall, Iso::at(p0 + v * ((k - 1) as f64 * DT)), Iso::at(p0 + v * (k as f64 * DT)));
        let (s, ev) = ctrl.step(&st, &w, &ALL, &STILL, DT);
        crushed += ev.crushed as u32;
        through |= s.position.x + r > 22.0 + 1e-6;
        st = s;
    }
    c.check(crushed > 0 && !through, || format!("pushed against a still wall: crushed {} times, through it {}, {:?}", crushed, through, st));
    // the lift: its top from y 0.25, the ceiling's bottom at 3 m
    let mut w = ground(40);
    w.add(Shape::cuboid(Vec3::new(3.0, 0.5, 3.0)), Iso::at(Vec3::new(20.0, 3.5, 20.0)));
    let lift_half = Vec3::new(2.0, 0.25, 2.0);
    let l0 = Vec3::new(20.0, 0.0, 20.0);
    let lift = w.add(Shape::cuboid(lift_half), Iso::at(l0));
    let mut st = settle(&ctrl, &w, &ALL, Vec3::new(20.0, 0.4, 20.0));
    let (mut crushed, mut through, mut carried) = (0u32, false, 0u32);
    for k in 1..=120 {
        let v = Vec3::new(0.0, 2.0, 0.0);
        w.set_moving(lift, Iso::at(l0 + v * ((k - 1) as f64 * DT)), Iso::at(l0 + v * (k as f64 * DT)));
        let (s, ev) = ctrl.step(&st, &w, &ALL, &STILL, DT);
        crushed += ev.crushed as u32;
        carried += (ev.carried_by == Some(lift)) as u32;
        through |= s.position.y + ctrl.height(s.crouched) > 3.0 + 1e-6;
        st = s;
    }
    c.check(crushed > 0 && carried > 0 && !through, || format!("a lift into a ceiling: crushed {} times, carried {} times, through the ceiling {}", crushed, carried, through));
    // falling onto a rising lift
    let mut w = World::new();
    let l0 = Vec3::ZERO;
    let lift = w.add(Shape::cuboid(lift_half), Iso::at(l0));
    let mut st = CharacterState::new(Vec3::new(0.0, 1.5, 0.0));
    let (mut landed, mut inside, mut rel_after) = (0u32, 0.0f64, None);
    let v = Vec3::new(0.0, 3.0, 0.0);
    for k in 1..=120 {
        let to = Iso::at(l0 + v * (k as f64 * DT));
        w.set_moving(lift, Iso::at(l0 + v * ((k - 1) as f64 * DT)), to);
        let (s, ev) = ctrl.step(&st, &w, &ALL, &STILL, DT);
        landed += ev.landed as u32;
        inside = max(inside, -gap(&ctrl, &s, &Shape::cuboid(lift_half), &to));
        if landed > 0 {
            let rel = s.position - to.pos;
            match rel_after {
                None => rel_after = Some((rel, 0.0f64)),
                Some((r0, e)) => rel_after = Some((r0, max(e, (rel - r0).length()))),
            }
        }
        st = s;
    }
    c.check(landed == 1 && inside <= 1e-9 && rel_after.is_some_and(|(_, e)| e < 1e-9) && st.ground_body == Some(lift), || format!("falling onto a rising lift: {} landings, {:e} m inside, after the landing {:?}", landed, inside, rel_after));
}

/// a moving body far away changes nothing: the same figures with the same inputs on a random map, once with a body
/// moving 100 m away (World::set_moving) and once with the same body only put there (set_iso), bit for bit
fn far_tests(c: &mut Ctx) {
    let mut rng = Rng::new(9090);
    for map in 0..c.n(6) {
        let (mut w1, _, _, divider) = fuzz_map(&mut rng);
        let mut w2 = w1.clone();
        let far = Vec3::new(100.0, 100.0, 100.0);
        let b1 = w1.add(Shape::cuboid(Vec3::splat(1.0)), Iso::at(far));
        let b2 = w2.add(Shape::cuboid(Vec3::splat(1.0)), Iso::at(far));
        let mut differ = 0u32;
        for fig in 0..6 {
            let ctrl = CharacterController::new(fuzz_params(fig + map));
            let mut s1 = spawn(&mut rng, &ctrl, &w1, &ALL, 0.0, divider);
            let mut s2 = s1;
            let mut inp = random_input(&mut rng);
            for tick in 0..300 {
                if rng.below(30) == 0 {
                    inp = random_input(&mut rng);
                }
                let (a, b) = (Iso::at(far + Vec3::new(tick as f64 * 0.1, 0.0, 0.0)), Iso::at(far + Vec3::new((tick + 1) as f64 * 0.1, 0.0, 0.0)));
                w1.set_moving(b1, a, b);
                w2.set_iso(b2, b);
                let (n1, e1) = ctrl.step(&s1, &w1, &ALL, &inp, DT);
                let (n2, e2) = ctrl.step(&s2, &w2, &ALL, &inp, DT);
                let same_ev = StepEvents { casts: 0, ..e1 } == StepEvents { casts: 0, ..e2 };
                differ += !(n1 == n2 && same_ev && format!("{:?}", n1) == format!("{:?}", n2)) as u32;
                s1 = n1;
                s2 = n2;
            }
        }
        c.check(differ == 0, || format!("map {}: a body moving far away changed {} steps", map, differ));
    }
}

// ---------------------------------------------------------------- platfuzz

/// a body that moves back and forth along `dir` by up to `amp` at `omega` and turns about `axis` at `spin`
#[derive(Clone)]
struct Swing {
    id: BodyId,
    shape: Shape,
    base: Vec3,
    dir: Vec3,
    amp: f64,
    omega: f64,
    axis: Vec3,
    spin: f64,
    rot0: Quat,
}

impl Swing {
    fn at(&self, tick: u32) -> Iso {
        let t = tick as f64 * DT;
        Iso::new(self.base + self.dir * (self.amp * math::sin(self.omega * t)), Quat::from_axis_angle(self.axis, self.spin * t).mul(self.rot0))
    }
}

pub fn fuzz_tests(c: &mut Ctx) {
    let mut rng = Rng::new(31337);
    let (mut steps, mut carried, mut pushed, mut crushed, mut fastest) = (0u64, 0u64, 0u64, 0u64, 0.0f64);
    for map in 0..c.n(16) {
        let (mut w, map_id, _, divider) = fuzz_map(&mut rng);
        // bodies that move: in both rooms, some across the figures' way, a few that turn about a tilted axis
        let mut swings: Vec<Swing> = Vec::new();
        for k in 0..3 + rng.below(4) {
            let shape = any_convex(&mut rng, 0.5, 1.5);
            let base = Vec3::new(rng.range(1.5, 22.5), rng.range(0.3, 4.0), rng.range(1.5, 22.5));
            let dir = if k % 3 == 2 { Vec3::Y } else { let (s, co) = math::sincos(rng.range(0.0, 6.283)); Vec3::new(co, 0.0, s) };
            let (amp, omega) = (rng.range(0.5, 4.0), rng.range(0.5, 15.0));
            let axis = if rng.below(3) == 0 { rng.dir() } else { Vec3::Y };
            let spin = if rng.below(2) == 0 { 0.0 } else { rng.range(-3.0, 3.0) };
            let rot0 = rng.quat();
            let id = w.add(shape.clone(), Iso::new(base, rot0));
            fastest = max(fastest, amp * omega);
            swings.push(Swing { id, shape, base, dir, amp, omega, axis, spin, rot0 });
        }
        // platforms to stand on: flat, sliding to and fro (up to about 10 m/s), lifts, some turning about the vertical
        let mut tops: Vec<Vec3> = Vec::new();
        for k in 0..2 + rng.below(2) {
            let half = Vec3::new(rng.range(1.0, 2.5), 0.2, rng.range(1.0, 2.5));
            let shape = Shape::cuboid(half);
            let base = Vec3::new(rng.range(3.0, 9.0), rng.range(0.6, 2.5), rng.range(3.0, 21.0));
            let dir = if k % 2 == 1 { Vec3::Y } else { let (s, co) = math::sincos(rng.range(0.0, 6.283)); Vec3::new(co, 0.0, s) };
            let (amp, omega) = (rng.range(0.5, 2.5), rng.range(0.3, 4.0));
            let spin = if rng.below(2) == 0 { 0.0 } else { rng.range(-2.0, 2.0) };
            let id = w.add(shape.clone(), Iso::at(base));
            fastest = max(fastest, amp * omega);
            tops.push(base + Vec3::new(0.0, 0.2, 0.0));
            swings.push(Swing { id, shape, base, dir, amp, omega, axis: Vec3::Y, spin, rot0: Quat::IDENTITY });
        }
        let still = |w: &World, id: BodyId| swings.iter().all(|s| s.id != id) && w.body(id).is_some();
        let _ = still;
        let mut figs: Vec<(CharacterController, CharacterState, CharacterInput, u32)> = Vec::new();
        for fig in 0..6 {
            let ctrl = CharacterController::new(fuzz_params(fig + map));
            // (every other figure starts above a platform, where that is free)
            let above = tops.get(fig / 2).filter(|_| fig % 2 == 0).map(|t| CharacterState::new(*t + Vec3::new(rng.range(-0.5, 0.5), 0.3, rng.range(-0.5, 0.5))));
            let free = |st: &CharacterState| {
                let mut ov = Vec::new();
                w.overlap(&ctrl.capsule(false), &ctrl.capsule_iso(st), &ALL, &mut ov);
                ov.is_empty() && ctrl.capsule_iso(st).pos.x + ctrl.params().radius < divider
            };
            let st = match above.filter(free) {
                Some(st) => st,
                None => spawn(&mut rng, &ctrl, &w, &ALL, 0.0, divider),
            };
            let inp = random_input(&mut rng);
            figs.push((ctrl, st, inp, 0));
        }
        let mut fails = 0u32;
        for tick in 1..=600u32 {
            for s in &swings {
                w.set_moving(s.id, s.at(tick - 1), s.at(tick));
            }
            for (ctrl, st, inp, crush_left) in figs.iter_mut() {
                if rng.below(30) == 0 {
                    *inp = random_input(&mut rng);
                }
                let before = *st;
                let (s, ev) = ctrl.step(st, &w, &ALL, inp, DT);
                steps += 1;
                carried += ev.carried_by.is_some() as u64;
                pushed += (ev.pushed > 0.0) as u64;
                crushed += ev.crushed as u64;
                // (a figure crushed by a moving body overlaps it until it is free again: the game decides what then)
                if ev.crushed {
                    *crush_left = 1;
                }
                let strict = fuzz_ok(ctrl, &w, map_id, divider, &swings, &before, &s, tick, false);
                let loose = fuzz_ok(ctrl, &w, map_id, divider, &swings, &before, &s, tick, true);
                let msg = if *crush_left > 0 { loose } else { strict.clone() };
                if strict.is_none() {
                    *crush_left = 0;
                }
                let msg = msg.map(|m| format!("{} (carried by {:?} {:?}, pushed {:.4}, crushed {}, pushed out {:.4}, stood {:?} vel {:?}, now {:?} grounded {} on {:?})", m, ev.carried_by, ev.carried, ev.pushed, ev.crushed, ev.pushed_out, before.position, before.velocity, s.position, s.grounded, s.ground_body));
                if let Some(m) = msg {
                    fails += 1;
                    if fails <= 3 {
                        c.check(false, || format!("map {} tick {}: {}", map, tick, m));
                    }
                }
                *st = s;
            }
        }
        c.check(fails == 0, || format!("map {}: {} steps wrong", map, fails));
    }
    crate::out(&format!(
        "physicstest platfuzz: {} steps among moving bodies up to {:.0} m/s: carried {}, pushed {}, crushed {}\n",
        steps, fastest, carried, pushed, crushed
    ));
}

/// one step of the fuzz -> what is wrong
#[allow(clippy::too_many_arguments)]
fn fuzz_ok(ctrl: &CharacterController, w: &World, map_id: BodyId, divider: f64, swings: &[Swing], before: &CharacterState, s: &CharacterState, tick: u32, excused: bool) -> Option<String> {
    if !(s.position.is_finite() && s.velocity.is_finite()) {
        return Some(format!("not finite {:?}", s));
    }
    let r = ctrl.params().radius;
    let cen = ctrl.capsule_iso(s).pos;
    if !(cen.x + r <= divider + 1e-6 && cen.x - r >= -1e-6 && cen.z - r >= -1e-6 && cen.z + r <= 24.0 + 1e-6) {
        return Some(format!("out of its room at {:?}", cen));
    }
    // the map and the still bodies (as charfuzz), the moving bodies against the references
    let d = {
        let mut cs = Vec::new();
        w.contacts(&ctrl.capsule(s.crouched), &ctrl.capsule_iso(s), 0.0, &ALL, &mut cs);
        cs.iter().filter(|(id, _)| *id == map_id || swings.iter().all(|sw| sw.id != *id)).fold(0.0f64, |a, (_, c)| max(a, c.depth))
    };
    if d > 1e-6 && !excused {
        return Some(format!("{:e} m in the map or a still body", d));
    }
    let _ = depth;
    let h0 = 0.5 * ctrl.height(before.crouched);
    let h1 = 0.5 * ctrl.height(s.crouched);
    let c0 = before.position + Vec3::new(0.0, h0, 0.0);
    let c1 = s.position + Vec3::new(0.0, h1, 0.0);
    for sw in swings {
        let (from, to) = (sw.at(tick - 1), sw.at(tick));
        let g = gap(ctrl, s, &sw.shape, &to);
        if g < -1e-6 && !excused {
            return Some(format!("{:e} m in moving body {:?} ({:?}, from {:?} to {:?}, spin {} about {:?}, swing {} m at {})", -g, sw.id, sw.shape, from.pos, to.pos, sw.spin, sw.axis, sw.amp, sw.omega));
        }
        // through it: the centre's way in the body's own frame crosses its inside
        let local = Poly::of(&sw.shape, &Iso::IDENTITY);
        let (a, b) = (from.inverse_transform_point(c0), to.inverse_transform_point(c1));
        if !excused && point_dist(a, &local) > 0.0 {
            for k in 1..=64 {
                let p = a + (b - a) * (k as f64 / 64.0);
                if point_dist(p, &local) < -1e-6 {
                    return Some(format!("through a moving body: the centre's way {:?} -> {:?} in its frame", a, b));
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------- shape

pub fn shape_tests(c: &mut Ctx) {
    shape_world_tests(c);
    overlap_rule_tests(c);
    crouch_body_tests(c);
}

/// a convex shape of any kind, scaled between lo and hi
fn any_convex(rng: &mut Rng, lo: f64, hi: f64) -> Shape {
    let kind = rng.below(4);
    let scale = if hi > lo { rng.range(lo, hi) } else { lo };
    random_convex(rng, kind, scale)
}

/// a small mesh: a box of two triangles a face
fn mesh_box(rng: &mut Rng) -> Shape {
    let mut m = scene::MeshData::new();
    let h = [rng.range(0.1, 1.0) as f32, rng.range(0.1, 1.0) as f32, rng.range(0.1, 1.0) as f32];
    aabox(&mut m, [-h[0], -h[1], -h[2]], h);
    Shape::mesh(m.build())
}

/// every query of a world as text (f64 by Debug: the shortest form that reads back to the same bits)
fn queries(w: &World, rng: &mut Rng, n: usize) -> String {
    let mut s = String::new();
    for q in 0..n {
        let o = Vec3::new(rng.range(-2.0, 22.0), rng.range(-1.0, 6.0), rng.range(-2.0, 22.0));
        let d = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 0.5), rng.range(-1.0, 1.0)) * rng.range(1.0, 25.0);
        let f = if q % 3 == 0 { Filter::mask(0b10) } else { Filter::ALL };
        s += &format!("{:?}", w.ray_cast(o, d, 1.0, &f));
        let mut all = Vec::new();
        w.ray_cast_all(o, d, 1.0, &f, &mut all);
        s += &format!("{:?}", all);
        let sh = random_convex(rng, q % 4, 0.6);
        let iso = Iso::new(o, rng.quat());
        s += &format!("{:?}", w.cast(&sh, &iso, d * 0.2, &f));
        let mut ov = Vec::new();
        w.overlap(&sh, &iso, &f, &mut ov);
        let mut cs = Vec::new();
        w.contacts(&sh, &iso, 0.05, &f, &mut cs);
        s += &format!("{:?}{:?}{:?}\n", ov, cs, w.closest_point(o, 3.0, &f));
    }
    s
}

/// random changes of shapes, places and motions: every query bit for bit as in a world built anew, the trees valid
fn shape_world_tests(c: &mut Ctx) {
    let mut rng = Rng::new(5150);
    for round in 0..c.n(20) {
        let mut w = World::new();
        w.add(Shape::mesh(scene::map(20, 10).build()), Iso::IDENTITY);
        let mut layers = alloc::vec![1u32];
        for _ in 0..80 {
            let s = if rng.below(8) == 0 { mesh_box(&mut rng) } else { any_convex(&mut rng, 0.8, 0.8) };
            let l = 1 | (1 << rng.below(3));
            w.add_with_layers(s, Iso::new(Vec3::new(rng.range(0.0, 20.0), rng.range(0.0, 5.0), rng.range(0.0, 20.0)), rng.quat()), l);
            layers.push(l);
        }
        let ids: Vec<BodyId> = w.bodies().map(|(id, _)| id).collect();
        let (mut changed, mut bad_trees, mut differ) = (0u32, 0u32, 0u32);
        for step in 0..12 {
            for _ in 0..30 {
                let id = ids[1 + rng.below(ids.len() - 1)];
                match rng.below(4) {
                    0 => {
                        let s = if rng.below(4) == 0 { mesh_box(&mut rng) } else { any_convex(&mut rng, 0.2, 2.0) };
                        changed += w.set_shape(id, s) as u32;
                    }
                    1 => {
                        w.set_iso(id, Iso::new(Vec3::new(rng.range(0.0, 20.0), rng.range(0.0, 5.0), rng.range(0.0, 20.0)), rng.quat()));
                    }
                    2 => {
                        let at = w.body(id).map_or(Iso::IDENTITY, |b| b.iso);
                        w.set_moving(id, at, Iso::new(at.pos + rng.vec(-0.5, 0.5), rng.quat()));
                    }
                    _ => {
                        // a shape that grows a lot (also while the body is in the tree of the moving ones)
                        let s = any_convex(&mut rng, 2.0, 4.0);
                        changed += w.set_shape(id, s) as u32;
                    }
                }
            }
            bad_trees += w.trees().iter().filter(|t| t.validate().is_err()).count() as u32;
            let mut fresh = World::new();
            for (k, (_, b)) in w.bodies().enumerate() {
                fresh.add_with_layers(b.shape.clone(), b.iso, layers[k]);
            }
            let mut r1 = Rng::new(77 + step);
            let mut r2 = Rng::new(77 + step);
            differ += (queries(&w, &mut r1, c.n(60)) != queries(&fresh, &mut r2, c.n(60))) as u32;
        }
        c.check(changed > 0 && bad_trees == 0 && differ == 0, || format!("round {}: {} shapes changed, {} trees invalid, {} rounds of queries differ from a world built anew", round, changed, bad_trees, differ));
    }
    // a dead id, a shape that makes a still body a mesh and back: the trees of its kind
    let mut w = World::new();
    let a = w.add(Shape::sphere(0.5), Iso::IDENTITY);
    let b = w.add(Shape::sphere(0.5), Iso::at(Vec3::new(3.0, 0.0, 0.0)));
    w.remove(b);
    let mut rng = Rng::new(3);
    let to_mesh = w.set_shape(a, mesh_box(&mut rng)) && w.trees()[0].len() == 1 && w.trees()[1].len() == 0;
    let back = w.set_shape(a, Shape::cuboid(Vec3::splat(0.5))) && w.trees()[0].len() == 0 && w.trees()[1].len() == 1;
    c.check(!w.set_shape(b, Shape::sphere(1.0)) && to_mesh && back, || format!("a dead id, a still body's tree: mesh {} back {}", to_mesh, back));
}

/// a body grows into another: they overlap, and the queries say so as for any overlap; a figure next to a body that
/// grows into it is pushed out at its next step
fn overlap_rule_tests(c: &mut Ctx) {
    let mut w = World::new();
    let bx = w.add(Shape::cuboid(Vec3::splat(0.5)), Iso::IDENTITY);
    let cap_iso = Iso::at(Vec3::new(1.0, 0.0, 0.0));
    let cap = Shape::capsule(0.5, 0.3);
    let probe = w.add(cap.clone(), cap_iso);
    let grown = Shape::cuboid(Vec3::new(0.8, 0.5, 0.5));
    let set = w.set_shape(bx, grown.clone());
    let mut ov = Vec::new();
    w.overlap(&cap, &cap_iso, &Filter::ALL.excluding(probe), &mut ov);
    let mut cs = Vec::new();
    w.contacts(&cap, &cap_iso, 0.0, &Filter::ALL.excluding(probe), &mut cs);
    let want = -signed_dist(&Poly::of(&cap, &cap_iso), &Poly::of(&grown, &Iso::IDENTITY));
    let deep = cs.first().map_or(0.0, |(_, k)| k.depth);
    let f = Filter::ALL.excluding(probe);
    let deeper = w.cast(&cap, &cap_iso, Vec3::new(-0.5, 0.0, 0.0), &f).map(|(_, h)| h.fraction);
    let away = w.cast(&cap, &cap_iso, Vec3::new(0.5, 0.0, 0.0), &f);
    let along = w.cast(&cap, &cap_iso, Vec3::new(0.0, 0.0, 0.5), &f);
    c.check(set && ov == [bx] && (deep - want).abs() < 1e-9 && (want - 0.1).abs() < 1e-9 && deeper == Some(0.0) && away.is_none() && along.is_none(), || {
        format!("grown into a capsule: set {}, overlap {:?}, depth {} (reference {}), a cast deeper {:?}, away {:?}, along {:?}", set, ov, deep, want, deeper, away.is_some(), along.is_some())
    });
    // a figure next to a box that grows into it
    let ctrl = CharacterController::default();
    let skin = ctrl.params().skin;
    let mut w = ground(10);
    let wall = w.add(Shape::cuboid(Vec3::new(0.5, 1.5, 2.0)), Iso::at(Vec3::new(3.0, 1.52, 5.0)));
    let st = settle(&ctrl, &w, &ALL, Vec3::new(4.0, 0.1, 5.0));
    w.set_shape(wall, Shape::cuboid(Vec3::new(0.7, 1.5, 2.0)));
    let before = gap(&ctrl, &st, &Shape::cuboid(Vec3::new(0.7, 1.5, 2.0)), &Iso::at(Vec3::new(3.0, 1.52, 5.0)));
    let (s, ev) = ctrl.step(&st, &w, &ALL, &STILL, DT);
    let after = gap(&ctrl, &s, &Shape::cuboid(Vec3::new(0.7, 1.5, 2.0)), &Iso::at(Vec3::new(3.0, 1.52, 5.0)));
    c.check(before < -0.05 && (ev.pushed_out - (skin - before)).abs() < 1e-9 && (after - skin).abs() < 1e-9 && s.grounded, || format!("a figure next to a wall that grew into it: {} m in it, pushed out {} m, then {} m away", -before, ev.pushed_out, after));
}

/// a crouching figure as one body that follows its capsule (set_shape and set_iso after each step), among obstacles
/// and under low ceilings: its body never overlaps anything (the controller stands up only with room)
fn crouch_body_tests(c: &mut Ctx) {
    let mut rng = Rng::new(2468);
    let (mut switches, mut worst, mut steps) = (0u32, 0.0f64, 0u32);
    for map in 0..c.n(8) {
        let (mut w, _, _, divider) = fuzz_map(&mut rng);
        for fig in 0..3 {
            let ctrl = CharacterController::new(fuzz_params(fig * 2 + map));
            let mut st = spawn(&mut rng, &ctrl, &w, &ALL, 0.0, divider);
            let body = w.add(ctrl.capsule(st.crouched), ctrl.capsule_iso(&st));
            let f = Filter::ALL.excluding(body);
            let mut inp = random_input(&mut rng);
            for _ in 0..400 {
                if rng.below(15) == 0 {
                    inp = random_input(&mut rng);
                    inp.crouch = rng.below(2) == 0;
                }
                let (s, _) = ctrl.step(&st, &w, &f, &inp, DT);
                if s.crouched != st.crouched {
                    switches += 1;
                }
                w.set_shape(body, ctrl.capsule(s.crouched));
                w.set_iso(body, ctrl.capsule_iso(&s));
                st = s;
                steps += 1;
                // its body as the world has it: in nothing (the convex ones against the references)
                let b = w.body(body).map(|b| (b.shape.clone(), b.iso));
                let mut cs = Vec::new();
                if let Some((sh, iso)) = &b {
                    w.contacts(sh, iso, 0.0, &f, &mut cs);
                    for (id, _) in &cs {
                        if let Some(o) = w.body(*id) {
                            if o.shape.is_convex() {
                                worst = max(worst, -signed_dist(&Poly::of(sh, iso), &Poly::of(&o.shape, &o.iso)));
                            }
                        }
                    }
                    worst = max(worst, cs.iter().fold(0.0f64, |a, (_, k)| max(a, k.depth)));
                }
                let same = b.is_some_and(|(sh, iso)| format!("{:?}", sh) == format!("{:?}", ctrl.capsule(st.crouched)) && iso == ctrl.capsule_iso(&st));
                if !same {
                    worst = f64::INFINITY;
                }
            }
            w.remove(body);
        }
    }
    c.check(switches > 50 && worst <= 1e-6, || format!("a crouching figure as one body: {} switches in {} steps, its body up to {:e} m in something", switches, steps, worst));
}

// ---------------------------------------------------------------- checksum

/// the moving platforms' and set_shape's part of the determinism harness (`u` takes every value): a flat yard with
/// a lift, a tram that goes back and forth, a turntable, a wall that sweeps across, a turning hull; eight figures with
/// random inputs, 600 ticks; then a body changing shapes with queries
pub fn checksum(mut u: impl FnMut(u64)) {
    let f = |u: &mut dyn FnMut(u64), v: f64| u(v.to_bits());
    let mut rng = Rng::new(2028);
    let mut w = ground(40);
    w.add(Shape::cuboid(Vec3::new(2.0, 1.0, 2.0)), Iso::at(Vec3::new(30.0, 1.0, 30.0)));
    let lift = w.add(Shape::cuboid(Vec3::new(1.5, 0.25, 1.5)), Iso::at(Vec3::new(8.0, 0.25, 8.0)));
    let tram = w.add(Shape::cuboid(Vec3::new(4.0, 0.3, 1.5)), Iso::at(Vec3::new(20.0, 0.31, 12.0)));
    let table = w.add(Shape::cuboid(Vec3::new(2.5, 0.2, 2.5)), Iso::at(Vec3::new(12.0, 0.21, 28.0)));
    let sweep = w.add(Shape::cuboid(Vec3::new(0.2, 1.2, 4.0)), Iso::at(Vec3::new(2.0, 1.25, 20.0)));
    let hull = w.add(random_convex(&mut rng, 3, 1.5), Iso::at(Vec3::new(28.0, 1.0, 18.0)));
    let at = |id: BodyId, t: u32| -> Iso {
        let s = t as f64 * DT;
        if id == lift {
            Iso::at(Vec3::new(8.0, 0.25 + 1.5 * (1.0 - math::cos(0.8 * s)), 8.0))
        } else if id == tram {
            Iso::at(Vec3::new(20.0 + 8.0 * math::sin(0.6 * s), 0.31, 12.0))
        } else if id == table {
            Iso::new(Vec3::new(12.0, 0.21, 28.0), turn(1.5 * s))
        } else if id == sweep {
            Iso::at(Vec3::new(2.0 + 6.0 * s - 36.0 * ((6.0 * s / 36.0) as u64 as f64), 1.25, 20.0))
        } else {
            Iso::new(Vec3::new(28.0, 1.0 + 0.5 * math::sin(2.0 * s), 18.0), Quat::from_axis_angle(Vec3::new(0.6, 0.8, 0.0), 2.0 * s))
        }
    };
    let movers = [lift, tram, table, sweep, hull];
    let ctrl = CharacterController::default();
    let mut figs: Vec<(CharacterState, CharacterInput)> = Vec::new();
    let starts = [(8.0, 8.0), (20.0, 12.0), (12.0, 28.0), (5.0, 20.0), (28.0, 16.0), (18.0, 12.5), (13.0, 27.0), (8.5, 7.5)];
    for (x, z) in starts {
        figs.push((CharacterState::new(Vec3::new(x, 1.0, z)), random_input(&mut rng)));
    }
    for t in 1..=600u32 {
        for id in movers {
            w.set_moving(id, at(id, t - 1), at(id, t));
        }
        for (st, inp) in figs.iter_mut() {
            if rng.below(20) == 0 {
                *inp = random_input(&mut rng);
            }
            let (s, ev) = ctrl.step(st, &w, &ALL, inp, DT);
            for v in [s.position, s.velocity, s.ground_normal, ev.carried] {
                f(&mut u, v.x);
                f(&mut u, v.y);
                f(&mut u, v.z);
            }
            f(&mut u, ev.turned);
            f(&mut u, ev.pushed);
            f(&mut u, ev.pushed_out);
            f(&mut u, ev.impact_speed);
            u(s.ground_body.map_or(u64::MAX, |b| b.index() as u64));
            u(ev.carried_by.map_or(u64::MAX, |b| b.index() as u64));
            u((s.crouched as u64) | (s.grounded as u64) << 1 | (ev.landed as u64) << 2 | (ev.jumped as u64) << 3 | (ev.left_ground as u64) << 4 | (ev.crushed as u64) << 5 | (ev.hit_ceiling as u64) << 6);
            *st = s;
        }
    }
    // a body changing its shape among others, and the queries
    let mut w = World::new();
    w.add(Shape::mesh(scene::map(20, 10).build()), Iso::IDENTITY);
    let ids: Vec<BodyId> = (0..40).map(|_| w.add(any_convex(&mut rng, 0.8, 0.8), Iso::new(Vec3::new(rng.range(0.0, 20.0), rng.range(0.0, 4.0), rng.range(0.0, 20.0)), rng.quat()))).collect();
    for round in 0..100 {
        let id = ids[rng.below(ids.len())];
        let s = if round % 5 == 0 { mesh_box(&mut rng) } else { any_convex(&mut rng, 0.3, 2.0) };
        w.set_shape(id, s);
        for _ in 0..10 {
            let o = Vec3::new(rng.range(0.0, 20.0), rng.range(0.0, 6.0), rng.range(0.0, 20.0));
            let d = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 0.3), rng.range(-1.0, 1.0)) * 10.0;
            match w.ray_cast(o, d, 1.0, &ALL) {
                Some((id, h)) => {
                    u(id.index() as u64);
                    f(&mut u, h.t);
                }
                None => u(u64::MAX),
            }
            match w.cast(&Shape::capsule(0.5, 0.3), &Iso::at(o), d * 0.3, &ALL) {
                Some((id, h)) => {
                    u(id.index() as u64);
                    f(&mut u, h.fraction);
                    f(&mut u, h.normal.y);
                }
                None => u(u64::MAX),
            }
        }
    }
}
