// vehicle -- the vehicles of lib/physics against closed forms and brute force, the character controller among the
// bodies a Simulation moves, their checksum and their measurement (docs/PHYSICS.md, "Fahrzeuge")
//
//   vehicle      the test car of about 1912 in scenes with references written out here: the springs' rest
//                compressions from the statics of a rigid chassis (three equilibria, solved by elimination), a drop
//                that settles, braking distances against v² / (2 μ g) with locked wheels and against the integrated
//                equation of motion with the car's own rear brakes, coasting against drag and rolling resistance
//                (integrated with RK4), the top speed of every gear from the balance of torque and resistance (by
//                bisection), a 20 % slope held without creeping and rolled down without the brake, a steep one slid
//                down, the steering angles against Ackermann's formula and the turning circle at walking pace, the
//                largest lateral acceleration on a skid pad against μ g, a kerb, a step, cobbles, thin walls at top
//                speed, clones, refusals; figures among the bodies (set_world_motion): pushed by a car, crushed against
//                a wall, carried by a cart and by a tram through a curve
//   vehiclefuzz  random maps and random cars (three to six wheels, every cast, random springs, tyres, engines) with
//                random inputs: never anything not finite, never through the ground, never faster than possible
//
// The references (statics, RK4, bisection, Ackermann's angles) share nothing with lib/physics but the input numbers;
// the engine's torque curve is interpolated here again.

use crate::character::aabox;
use crate::refs::{Poly, signed_dist};
use crate::scene::{self, MeshData};
use crate::{Ctx, Rng, out};
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use physics::math::{self, sqrt};
use physics::{
    BodyId, CharacterController, CharacterInput, CharacterState, Filter, Iso, MassProps, Mat3, Quat, RigidBody, Shape, SimParams, Simulation, Vec3, VehicleError, VehicleId,
    VehicleInput, VehicleParams, WheelCast, WheelParams,
};

pub const DT: f64 = 1.0 / 60.0;
const G: f64 = 9.81;
const PI: f64 = core::f64::consts::PI;

/// the test car: 1200 kg, a box 1.6 x 0.9 x 4.2 m, the centre of mass 0.2 m below the box's centre, wheelbase 2.9 m
/// (front axle 1.6 m ahead of the centre of mass, rear 1.3 m behind: 45 % on the front), track 1.4 m
pub const MASS: f64 = 1200.0;
const COM: Vec3 = Vec3::new(0.0, -0.2, 0.0);
const HALF: Vec3 = Vec3::new(0.8, 0.45, 2.1);
const FRONT_Z: f64 = -1.6;
const REAR_Z: f64 = 1.3;
const TRACK: f64 = 0.7;
const HUB_Y: f64 = -0.46;
/// the layer of the figures: the cars do not collide with them, the wheels do not touch them
const FIG: u32 = 2;
const STILL: CharacterInput = CharacterInput { wish: Vec3::ZERO, run: false, jump: false, crouch: false };

/// the test car of about 1912 (docs/PHYSICS.md, "Fahrzeuge"): the library's default wheels, engine and gears, front
/// wheels steered, rear wheels driven and braked (700 N m, the handbrake 600 N m)
pub fn car_params(cast: WheelCast) -> VehicleParams {
    let mut wheels = Vec::new();
    for (x, z, front) in [(-TRACK, FRONT_Z, true), (TRACK, FRONT_Z, true), (-TRACK, REAR_Z, false), (TRACK, REAR_Z, false)] {
        let mut w = WheelParams::at(Vec3::new(x, HUB_Y, z));
        if front {
            w.steer = 1.0;
        } else {
            w.driven = true;
            w.brake = 700.0;
            w.handbrake = 600.0;
        }
        wheels.push(w);
    }
    VehicleParams { wheels, cast, mask: !FIG, ..VehicleParams::default() }
}

/// the chassis: the box with the mass of the test car (the inertia of a 1200 kg box of 1.6 x 0.9 x 4.2 m)
pub fn chassis(iso: Iso) -> RigidBody {
    let inertia = Mat3::diagonal(Vec3::new(1845.0, 2020.0, 337.0));
    RigidBody::dynamic(Shape::cuboid(HALF), iso).with_mass(MassProps::new(MASS, COM, inertia))
}

pub fn add_car(sim: &mut Simulation, iso: Iso, params: VehicleParams) -> (BodyId, VehicleId) {
    let body = sim.add(chassis(iso)).expect("chassis");
    let v = sim.add_vehicle(body, params).expect("vehicle");
    (body, v)
}

fn sim0(sleep: bool) -> Simulation {
    Simulation::with_params(SimParams { sleep, ..SimParams::default() })
}

/// a flat grid of 50 m squares, x from -1000 to 1000 m, z from -3000 to 1000 m (a mesh, as a game's ground is: a box
/// 400 m wide as the ground met lib/physics' GJK error of big boxes, docs/PHYSICS.md "Fahrzeuge")
fn floor_mesh() -> Shape {
    let mut m = MeshData::new();
    let (nx, nz) = (40u32, 80u32);
    for j in 0..=nz {
        for i in 0..=nx {
            m.pos.push([-1000.0 + 50.0 * i as f32, 0.0, -3000.0 + 50.0 * j as f32]);
        }
    }
    for j in 0..nz {
        for i in 0..nx {
            let (a, b, c, d) = (j * (nx + 1) + i, j * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i);
            m.idx.extend_from_slice(&[a, d, c, a, c, b]);
        }
    }
    Shape::mesh(m.build())
}

/// the floor: the grid, its top y = 0
fn flat(sim: &mut Simulation, friction: f64) -> BodyId {
    sim.add(RigidBody::fixed(floor_mesh(), Iso::IDENTITY).with_friction(friction)).expect("floor")
}

/// a slope: the floor grid turned by `theta` about X (rising towards -Z)
fn slope_ground(sim: &mut Simulation, theta: f64, friction: f64) -> Quat {
    let rot = Quat::from_axis_angle(Vec3::X, theta);
    sim.add(RigidBody::fixed(floor_mesh(), Iso::new(Vec3::ZERO, rot)).with_friction(friction)).expect("slope");
    rot
}

/// the wheels' moments of inertia over their radius squared: the mass the spinning wheels add to the car
fn wheel_mass(p: &VehicleParams) -> f64 {
    p.wheels.iter().map(|w| w.inertia / (w.radius * w.radius)).sum()
}

/// the car's forward axis in the world
fn forward(iso: &Iso) -> Vec3 {
    iso.rot.rotate(Vec3::new(0.0, 0.0, -1.0))
}

fn input(throttle: f64, brake: f64, steer: f64, gear: i32) -> VehicleInput {
    VehicleInput { throttle, brake, steer, gear, handbrake: 0.0 }
}

/// steps until the chassis is still (sleep off) -> the steps taken
fn settle(sim: &mut Simulation, body: BodyId, most: usize) -> usize {
    for k in 0..most {
        sim.step(DT);
        let s = sim.state(body).expect("body");
        if k > 30 && s.linear_velocity.length() < 1e-6 && s.angular_velocity.length() < 1e-6 {
            return k + 1;
        }
    }
    most
}

/// a car on the floor at rest (settled with sleep off) -> (sim, chassis, vehicle)
fn parked(params: VehicleParams, friction: f64) -> (Simulation, BodyId, VehicleId) {
    let mut sim = sim0(false);
    flat(&mut sim, friction);
    let (body, car) = add_car(&mut sim, Iso::at(Vec3::new(0.0, 0.96, 0.0)), params);
    settle(&mut sim, body, 600);
    (sim, body, car)
}

/// the chassis at `v` forward and a second in neutral: the wheels spin up to the road
fn launch(sim: &mut Simulation, body: BodyId, v: f64) {
    let iso = sim.iso(body).expect("body");
    sim.set_velocity(body, forward(&iso) * v, Vec3::ZERO);
    for _ in 0..60 {
        sim.step(DT);
    }
}

// ---------------------------------------------------------------- references

/// the 3 x 3 system m x = r by Gauss-Jordan with partial pivoting
fn solve3(mut m: [[f64; 4]; 3]) -> [f64; 3] {
    for c in 0..3 {
        let mut piv = c;
        for r in c + 1..3 {
            if m[r][c].abs() > m[piv][c].abs() {
                piv = r;
            }
        }
        m.swap(c, piv);
        for r in 0..3 {
            if r != c {
                let f = m[r][c] / m[c][c];
                for k in c..4 {
                    m[r][k] -= f * m[c][k];
                }
            }
        }
    }
    [m[0][3] / m[0][0], m[1][3] / m[1][1], m[2][3] / m[2][2]]
}

/// The rest of a rigid chassis on its springs on flat ground (y = 0), exactly: its height, pitch and roll where the
/// wheels' vertical forces balance its weight and their moments about its centre of mass vanish.  A wheel's hub is
/// its radius above the ground (a round wheel), on the suspension's line, which tilts with the chassis; the force
/// acts where that line meets the ground, the spring's force over the cosine of the line's tilt.  Newton's method
/// with central differences for the Jacobian -> per wheel the compression
pub fn rest_compressions(p: &VehicleParams, mass: f64, com: Vec3) -> Vec<f64> {
    let eval = |x: [f64; 3]| -> ([f64; 3], Vec<f64>) {
        let rot = Quat::from_axis_angle(Vec3::Z, x[2]).mul(Quat::from_axis_angle(Vec3::X, x[1]));
        let o = Vec3::new(0.0, x[0], 0.0);
        let c = o + rot.rotate(com);
        let (mut f, mut mx, mut mz) = (-mass * G, 0.0, 0.0);
        let mut comps = Vec::new();
        for w in &p.wheels {
            let a = o + rot.rotate(w.position);
            let d = rot.rotate(w.direction * (1.0 / w.direction.length()));
            let s = (w.radius - a.y) / d.y;
            let comp = w.travel - s;
            let n = (w.preload + w.stiffness * comp) / -d.y;
            let at = a + d * (-a.y / d.y);
            f += n;
            mx -= (at.z - c.z) * n;
            mz += (at.x - c.x) * n;
            comps.push(comp);
        }
        ([f, mx, mz], comps)
    };
    let mut x = [0.9, 0.0, 0.0];
    for _ in 0..60 {
        let (r, _) = eval(x);
        let mut m = [[0.0f64; 4]; 3];
        for j in 0..3 {
            let e = 1e-6;
            let (mut xp, mut xm) = (x, x);
            xp[j] += e;
            xm[j] -= e;
            let (rp, rm) = (eval(xp).0, eval(xm).0);
            for i in 0..3 {
                m[i][j] = (rp[i] - rm[i]) / (2.0 * e);
            }
        }
        for i in 0..3 {
            m[i][3] = -r[i];
        }
        let dx = solve3(m);
        for j in 0..3 {
            x[j] += dx[j];
        }
        if dx.iter().all(|d| d.abs() < 1e-15) {
            break;
        }
    }
    eval(x).1
}

/// one step of RK4 for dv/dt = f(v)
fn rk4(v: f64, h: f64, f: &dyn Fn(f64) -> f64) -> f64 {
    let k1 = f(v);
    let k2 = f(v + 0.5 * h * k1);
    let k3 = f(v + 0.5 * h * k2);
    let k4 = f(v + h * k3);
    v + h / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4)
}

/// the speed after `t` seconds of dv/dt = f(v) from v0 (RK4, 1 ms steps)
fn speed_after(v0: f64, t: f64, f: &dyn Fn(f64) -> f64) -> f64 {
    let n = (t / 1e-3 + 0.5) as usize;
    let h = t / n as f64;
    let mut v = v0;
    for _ in 0..n {
        v = rk4(v, h, f);
    }
    v
}

/// the distance until v = 0 of dv/dt = -d(v) from v0 (RK4, 0.1 ms steps; the last one cut where v reaches 0)
fn stop_distance(v0: f64, d: &dyn Fn(f64) -> f64) -> f64 {
    let h = 1e-4;
    let (mut v, mut x) = (v0, 0.0);
    let f = |v: f64| -d(v);
    for _ in 0..10_000_000 {
        let nv = rk4(v, h, &f);
        if nv <= 0.0 {
            return x + 0.5 * v * h * v / (v - nv);
        }
        x += 0.5 * (v + nv) * h;
        v = nv;
    }
    x
}

/// the engine's torque at full throttle, interpolated here again
fn torque_ref(curve: &[(f64, f64)], rpm: f64) -> f64 {
    if curve.is_empty() || rpm > curve[curve.len() - 1].0 {
        return 0.0;
    }
    if rpm <= curve[0].0 {
        return curve[0].1;
    }
    let mut k = 1;
    while curve[k].0 < rpm {
        k += 1;
    }
    let (a, b) = (curve[k - 1], curve[k]);
    a.1 + (b.1 - a.1) * (rpm - a.0) / (b.0 - a.0)
}

/// the top speed in a gear of overall ratio `ratio`: drive force = drag + rolling resistance, by bisection over the
/// speeds the engine can turn (the wheels rolling without slip)
fn top_speed(p: &VehicleParams, ratio: f64, mass: f64) -> f64 {
    let r = p.wheels[0].radius;
    let to_rpm = ratio / r * 60.0 / (2.0 * PI);
    let excess = |v: f64| torque_ref(&p.engine.torque, v * to_rpm) * ratio * p.gearbox.efficiency / r - p.drag * v * v - p.rolling_resistance * mass * G;
    let (mut lo, mut hi) = (0.1, p.engine.max_rpm() / to_rpm);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if excess(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs().max(1e-300)
}

// ---------------------------------------------------------------- the scenes

pub fn scene_tests(c: &mut Ctx) {
    rest_tests(c);
    drop_tests(c);
    brake_tests(c);
    coast_tests(c);
    top_speed_tests(c);
    slope_tests(c);
    steer_tests(c);
    skidpad_tests(c);
    obstacle_tests(c);
    tunnel_tests(c);
    api_tests(c);
    figure_tests(c);
}

/// the springs at rest against the statics: the test car with every cast, and one with its weight off the centre line,
/// other springs front and rear and a preload
fn rest_tests(c: &mut Ctx) {
    // (spheres: a rolled cylinder stands on its edge, half its width times the roll higher)
    let mut odd = car_params(WheelCast::Sphere);
    for w in &mut odd.wheels {
        if w.position.z < 0.0 {
            w.stiffness = 30_000.0;
            w.preload = 500.0;
        } else {
            w.stiffness = 50_000.0;
        }
    }
    for (name, params, com) in [
        ("test car, cylinders", car_params(WheelCast::Cylinder), COM),
        ("test car, rays", car_params(WheelCast::Ray), COM),
        ("test car, spheres", car_params(WheelCast::Sphere), COM),
        ("weight aside, other springs, spheres", odd, Vec3::new(0.15, -0.2, 0.1)),
    ] {
        let mut sim = sim0(false);
        flat(&mut sim, 0.8);
        let inertia = Mat3::diagonal(Vec3::new(1845.0, 2020.0, 337.0));
        let body = sim.add(RigidBody::dynamic(Shape::cuboid(HALF), Iso::at(Vec3::new(0.0, 0.96, 0.0))).with_mass(MassProps::new(MASS, com, inertia))).expect("chassis");
        let car = sim.add_vehicle(body, params.clone()).expect("vehicle");
        let steps = settle(&mut sim, body, 900);
        let want = rest_compressions(&params, MASS, com);
        let v = sim.vehicle(car).expect("car");
        let worst = v.wheels().iter().zip(want.iter()).map(|(w, r)| (w.compression - r).abs()).fold(0.0, f64::max);
        let total: f64 = v.wheels().iter().map(|w| w.load).sum();
        out(&format!("  vehicle: rest, {}: still after {} steps, springs {:.1e} m from the statics, loads {:.1e} of the weight off\n", name, steps, worst, rel(total, MASS * G)));
        c.check(steps < 900, || format!("rest, {}: still after {} steps", name, steps));
        c.check(worst < 2e-5, || format!("rest, {}: compressions {:?} against the statics {:?} ({:.2e} m off)", name, v.wheels().iter().map(|w| w.compression).collect::<Vec<_>>(), want, worst));
        c.check(rel(total, MASS * G) < 1e-5, || format!("rest, {}: the loads add up to {} N, the weight is {} N", name, total, MASS * G));
        c.check(v.wheels().iter().all(|w| w.contact && w.slip_speed < 1e-6), || format!("rest, {}: every wheel down and still", name));
    }
}

/// dropped from 0.5 m and 2 m above the floor: lands on the wheels (from 2 m on the bump stops), never with its box in
/// the floor, bounces a few times and comes to rest where the statics put it
fn drop_tests(c: &mut Ctx) {
    let rest = rest_compressions(&car_params(WheelCast::Cylinder), MASS, COM);
    for h in [0.5, 2.0] {
        let mut sim = sim0(false);
        flat(&mut sim, 0.8);
        let (body, car) = add_car(&mut sim, Iso::at(Vec3::new(0.0, 0.96 + h, 0.0)), car_params(WheelCast::Cylinder));
        let (mut lowest, mut ups, mut was_up, mut bumped) = (f64::INFINITY, 0u32, false, false);
        for _ in 0..300 {
            sim.step(DT);
            let st = sim.state(body).expect("body");
            let box_bottom = (0..4)
                .map(|k| st.iso.transform_point(Vec3::new(if k & 1 != 0 { HALF.x } else { -HALF.x }, -HALF.y, if k & 2 != 0 { HALF.z } else { -HALF.z })).y)
                .fold(f64::INFINITY, f64::min);
            lowest = lowest.min(box_bottom);
            // a bounce: the body starts to rise faster than 5 cm/s
            let up = st.linear_velocity.y > 0.05;
            if up && !was_up {
                ups += 1;
            }
            was_up = up;
            bumped |= sim.vehicle(car).expect("car").wheels().iter().any(|w| w.compression > 0.15);
        }
        let st = sim.state(body).expect("body");
        let v = sim.vehicle(car).expect("car");
        let worst = v.wheels().iter().zip(rest.iter()).map(|(w, r)| (w.compression - r).abs()).fold(0.0, f64::max);
        c.check(lowest > 0.0, || format!("drop {} m: the box went to {} m (into the floor)", h, lowest));
        c.check(ups <= 3, || format!("drop {} m: {} bounces", h, ups));
        c.check(st.linear_velocity.length() < 1e-3 && worst < 1e-4, || format!("drop {} m: after 5 s still moving {} m/s, springs {:.2e} m from rest", h, st.linear_velocity.length(), worst));
        if h > 1.0 {
            c.check(bumped, || format!("drop {} m: never on the bump stops", h));
        }
    }
}

/// braking on the flat: with all wheels locked the car slides v0² / (2 μ slide g) (no drag); with the test car's
/// rear brakes (no wheel locks) as far as the equation of motion with its brake torque, rolling resistance, drag
/// and the wheels' inertia says
fn brake_tests(c: &mut Ctx) {
    for (mu, v0) in [(0.8, 10.0), (0.8, 20.0), (0.5, 15.0), (1.0, 5.0)] {
        let mut p = car_params(WheelCast::Cylinder);
        p.drag = 0.0;
        for w in &mut p.wheels {
            w.brake = 4000.0;
        }
        let slide = p.wheels[0].tyre.slide;
        let (mut sim, body, car) = parked(p, mu);
        launch(&mut sim, body, v0);
        let iso0 = sim.iso(body).expect("body");
        let v_start = sim.vehicle(car).expect("car").speed();
        sim.set_vehicle_input(car, input(0.0, 1.0, 0.0, 0));
        let mut steps = 0;
        while sim.vehicle(car).expect("car").speed() > 1e-4 && steps < 1200 {
            sim.step(DT);
            steps += 1;
        }
        let d = (sim.iso(body).expect("body").pos - iso0.pos).dot(forward(&iso0));
        let want = v_start * v_start / (2.0 * mu * slide * G);
        out(&format!("  vehicle: locked braking from {:.2} m/s on μ {}: {:.3} m, v²/(2 μ g) {:.3} m\n", v_start, mu, d, want));
        c.check(rel(d, want) < 0.03, || format!("locked braking from {:.2} m/s on μ {}: {:.3} m, v²/(2 μ g) {:.3} m", v_start, mu, d, want));
        let way = sim.iso(body).expect("body").pos - iso0.pos;
        let f0 = forward(&iso0);
        let aside = (way.x * f0.z - way.z * f0.x).abs();
        c.check(aside < 0.01, || format!("locked braking from {} m/s: {} m aside", v0, aside));
    }
    // the test car's own rear brakes: the wheels do not lock (700 N m against about 2200 N of grip x 0.41 m)
    for v0 in [8.0, 15.0] {
        let p = car_params(WheelCast::Cylinder);
        let (mut sim, body, car) = parked(p.clone(), 0.8);
        launch(&mut sim, body, v0);
        let iso0 = sim.iso(body).expect("body");
        let v_start = sim.vehicle(car).expect("car").speed();
        sim.set_vehicle_input(car, input(0.0, 1.0, 0.0, 0));
        let mut steps = 0;
        let mut locked = false;
        while sim.vehicle(car).expect("car").speed() > 1e-4 && steps < 1800 {
            sim.step(DT);
            steps += 1;
            locked |= sim.vehicle(car).expect("car").speed() > 1.0 && sim.vehicle(car).expect("car").wheels()[2..].iter().any(|w| w.slip_ratio < -0.5);
        }
        let d = (sim.iso(body).expect("body").pos - iso0.pos).dot(forward(&iso0));
        let m = MASS + wheel_mass(&p);
        let r = p.wheels[0].radius;
        let brakes: f64 = p.wheels.iter().map(|w| w.brake).sum::<f64>() / r;
        let want = stop_distance(v_start, &|v: f64| (brakes + p.rolling_resistance * MASS * G + p.drag * v * v) / m);
        out(&format!("  vehicle: rear brakes from {:.2} m/s: {:.3} m, the equation of motion {:.3} m\n", v_start, d, want));
        c.check(rel(d, want) < 0.015, || format!("rear brakes from {:.2} m/s: {:.3} m, the equation of motion {:.3} m", v_start, d, want));
        c.check(!locked, || "rear brakes: a wheel locked".into());
    }
}

/// coasting in neutral: the speed after 20 s against (m + Σ I / r²) dv/dt = -(c_rr m g + ½ ρ c_w A v²)
fn coast_tests(c: &mut Ctx) {
    for v0 in [10.0, 18.0] {
        let p = car_params(WheelCast::Cylinder);
        let (mut sim, body, car) = parked(p.clone(), 0.8);
        launch(&mut sim, body, v0);
        let v_start = sim.vehicle(car).expect("car").speed();
        let m = MASS + wheel_mass(&p);
        for _ in 0..1200 {
            sim.step(DT);
        }
        let v = sim.vehicle(car).expect("car").speed();
        let want = speed_after(v_start, 20.0, &|v: f64| -(p.rolling_resistance * MASS * G + p.drag * v * v) / m);
        out(&format!("  vehicle: coasting 20 s from {:.3} m/s: {:.4} m/s, the equation {:.4} m/s\n", v_start, v, want));
        c.check(rel(v, want) < 0.005, || format!("coasting 20 s from {:.3} m/s: {:.4} m/s, the equation {:.4} m/s", v_start, v, want));
    }
}

/// full throttle in every gear: the speed it ends at against the balance of the engine's torque (through gear, final
/// drive and losses) with drag and rolling resistance
fn top_speed_tests(c: &mut Ctx) {
    let p = car_params(WheelCast::Cylinder);
    for gear in [1, 2, 3, -1] {
        let ratio = match gear {
            -1 => p.gearbox.reverse,
            g => p.gearbox.forward[g as usize - 1],
        } * p.gearbox.final_drive;
        let want = top_speed(&p, ratio, MASS);
        let (mut sim, body, car) = parked(p.clone(), 0.8);
        let sign = if gear < 0 { -1.0 } else { 1.0 };
        // from 95 % of it, two minutes of full throttle
        launch(&mut sim, body, sign * 0.95 * want);
        sim.set_vehicle_input(car, input(1.0, 0.0, 0.0, gear));
        for _ in 0..7200 {
            sim.step(DT);
        }
        let v = sim.vehicle(car).expect("car").speed() * sign;
        out(&format!("  vehicle: top speed in gear {}: {:.4} m/s ({:.1} km/h), the balance {:.4} m/s\n", gear, v, v * 3.6, want));
        c.check(rel(v, want) < 0.005, || format!("top speed in gear {}: {:.4} m/s, the balance {:.4} m/s", gear, v, want));
    }
}

/// a 20 % slope: held by the brake facing up and down and across, with the handbrake too, for 10 s without creeping;
/// without the brake it rolls down as gravity, rolling resistance, drag and the wheels' inertia say; on a 60 % slope
/// with μ 0.5 a braked car slides down with g (sin θ − μ slide cos θ)
fn slope_tests(c: &mut Ctx) {
    let theta = math::atan2(0.2, 1.0);
    let slope = Quat::from_axis_angle(Vec3::X, theta);
    let normal = slope.rotate(Vec3::Y);
    let p = car_params(WheelCast::Cylinder);
    for (name, yaw, brake, hand) in [
        ("facing up, brake", 0.0, 1.0, 0.0),
        ("facing down, brake", PI, 1.0, 0.0),
        ("facing up, handbrake", 0.0, 0.0, 1.0),
        ("facing down, handbrake", PI, 0.0, 1.0),
        ("across, brake", 0.5 * PI, 1.0, 0.0),
        ("across, no brake", -0.5 * PI, 0.0, 0.0),
    ] {
        let mut sim = sim0(false);
        slope_ground(&mut sim, theta, 0.8);
        let rot = slope.mul(Quat::from_axis_angle(Vec3::Y, yaw));
        let (body, car) = add_car(&mut sim, Iso::new(normal * 0.95, rot), p.clone());
        sim.set_vehicle_input(car, VehicleInput { brake, handbrake: hand, ..VehicleInput::default() });
        // (5 s: the springs settle, the last micrometres of the roll)
        for _ in 0..300 {
            sim.step(DT);
        }
        let p0 = sim.iso(body).expect("body").pos;
        let mut moved = 0.0f64;
        for _ in 0..600 {
            sim.step(DT);
            moved = moved.max((sim.iso(body).expect("body").pos - p0).length());
        }
        out(&format!("  vehicle: 20 % slope, {}: {:.1e} m in 10 s\n", name, moved));
        c.check(moved < 1e-6, || format!("20 % slope, {}: crept {:.3e} m in 10 s", name, moved));
    }
    // rolling down without the brake, facing down and backwards facing up
    for (name, yaw, sign) in [("rolls forward down", PI, 1.0), ("rolls backwards down", 0.0, -1.0)] {
        let mut sim = sim0(false);
        slope_ground(&mut sim, theta, 0.8);
        let rot = slope.mul(Quat::from_axis_angle(Vec3::Y, yaw));
        let (_, car) = add_car(&mut sim, Iso::new(normal * 0.95, rot), p.clone());
        // held while it settles, then released
        sim.set_vehicle_input(car, VehicleInput { handbrake: 1.0, ..VehicleInput::default() });
        for _ in 0..180 {
            sim.step(DT);
        }
        sim.set_vehicle_input(car, VehicleInput::default());
        for _ in 0..240 {
            sim.step(DT);
        }
        let v = sim.vehicle(car).expect("car").speed() * sign;
        let m = MASS + wheel_mass(&p);
        let (s, co) = (math::sin(theta), math::cos(theta));
        let want = speed_after(0.0, 4.0, &|v: f64| (MASS * G * (s - p.rolling_resistance * co) - p.drag * v * v) / m);
        c.check(rel(v, want) < 0.02, || format!("20 % slope, {}: {:.4} m/s after 4 s, the equation {:.4} m/s", name, v, want));
    }
    // too steep to hold: 60 % with μ 0.5, wheels locked by strong brakes, slides at g (sin θ − μ slide cos θ)
    {
        let theta = math::atan2(0.6, 1.0);
        let slope = Quat::from_axis_angle(Vec3::X, theta);
        let normal = slope.rotate(Vec3::Y);
        let mut p = car_params(WheelCast::Cylinder);
        p.drag = 0.0;
        for w in &mut p.wheels {
            w.brake = 4000.0;
        }
        let mut sim = sim0(false);
        slope_ground(&mut sim, theta, 0.5);
        let (_, car) = add_car(&mut sim, Iso::new(normal * 0.95, slope.mul(Quat::from_axis_angle(Vec3::Y, PI))), p.clone());
        sim.set_vehicle_input(car, input(0.0, 1.0, 0.0, 0));
        for _ in 0..60 {
            sim.step(DT);
        }
        let v0 = sim.vehicle(car).expect("car").speed();
        for _ in 0..120 {
            sim.step(DT);
        }
        let v1 = sim.vehicle(car).expect("car").speed();
        let a = (v1 - v0) / 2.0;
        let want = G * (math::sin(theta) - 0.5 * p.wheels[0].tyre.slide * math::cos(theta));
        c.check(rel(a, want) < 0.03, || format!("60 % slope on μ 0.5, braked: slides at {:.4} m/s², g (sin θ − μ cos θ) = {:.4}", a, want));
    }
    // the same sideways: across the 60 % slope the tyres slide on their sides (the lateral slide)
    {
        let theta = math::atan2(0.6, 1.0);
        let mut sim = sim0(false);
        let slope = slope_ground(&mut sim, theta, 0.5);
        let normal = slope.rotate(Vec3::Y);
        let p = car_params(WheelCast::Cylinder);
        let (body, car) = add_car(&mut sim, Iso::new(normal * 0.95, slope.mul(Quat::from_axis_angle(Vec3::Y, 0.5 * PI))), p.clone());
        sim.set_vehicle_input(car, VehicleInput { brake: 1.0, handbrake: 1.0, ..VehicleInput::default() });
        let down = slope.rotate(Vec3::new(0.0, 0.0, 1.0));
        for _ in 0..60 {
            sim.step(DT);
        }
        let v0 = sim.state(body).expect("body").linear_velocity.dot(down);
        for _ in 0..120 {
            sim.step(DT);
        }
        let v1 = sim.state(body).expect("body").linear_velocity.dot(down);
        let a = (v1 - v0) / 2.0;
        let t = p.wheels[0].tyre;
        let want = G * (math::sin(theta) - 0.5 * t.lateral * t.slide * math::cos(theta));
        c.check(rel(a, want) < 0.03, || format!("across a 60 % slope on μ 0.5: slides sideways at {:.4} m/s², g (sin θ − μ cos θ) = {:.4}", a, want));
    }
}

/// the steering angles against Ackermann's formula (each steered wheel's axis through the turning centre on the rear
/// axle's line: tan δ = L / (R ± x)), and the turning circle at 1 m/s against L / tan δ₀ at the rear axle's centre
fn steer_tests(c: &mut Ctx) {
    let p = car_params(WheelCast::Cylinder);
    let l = REAR_Z - FRONT_Z;
    for s in [0.2, 0.5, 1.0, -0.7] {
        let (mut sim, body, car) = parked(p.clone(), 0.8);
        sim.set_vehicle_input(car, input(0.0, 0.0, s, 1));
        sim.step(DT);
        let d0 = s * p.max_steer;
        // the turning centre at x = -R on the rear axle's line (left of the car for R > 0)
        let r = l * math::cos(d0) / math::sin(d0);
        let v = sim.vehicle(car).expect("car");
        for (k, w) in v.wheels().iter().enumerate() {
            let x = p.wheels[k].position.x;
            let want = if p.wheels[k].steer == 0.0 { 0.0 } else { math::atan2(l, r + x) };
            // the wheel's angle in (-90°, 90°): for a right turn (R < 0) the formula's angle is past 90°
            let want = if want > 0.5 * PI { want - PI } else { want };
            c.check((w.steer - want).abs() < 1e-12, || format!("steer {}: wheel {} at {} rad, Ackermann {} rad", s, k, w.steer, want));
        }
        // drive a circle at 1 m/s: the rear axle's centre on a circle of radius L / tan δ₀
        let speed = 1.0;
        let mut pts: Vec<Vec3> = Vec::new();
        let period = 2.0 * PI * r.abs() / speed;
        let total = ((10.0 + 1.2 * period) / DT) as usize;
        for k in 0..total {
            let now = sim.vehicle(car).expect("car").speed();
            let throttle = ((speed - now) * 2.0).clamp(0.0, 1.0);
            let brake = ((now - speed) * 2.0).clamp(0.0, 1.0);
            sim.set_vehicle_input(car, input(throttle, brake, s, 1));
            sim.step(DT);
            if k as f64 * DT > 10.0 {
                pts.push(sim.iso(body).expect("body").transform_point(Vec3::new(0.0, 0.0, REAR_Z)));
            }
        }
        let (mut lo, mut hi) = (Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY));
        for q in &pts {
            lo = lo.min(*q);
            hi = hi.max(*q);
        }
        let centre = (lo + hi) * 0.5;
        let radius = pts.iter().map(|q| Vec3::new(q.x - centre.x, 0.0, q.z - centre.z).length()).sum::<f64>() / pts.len() as f64;
        out(&format!("  vehicle: steer {} at 1 m/s: circle of {:.4} m, L / tan δ {:.4} m\n", s, radius, r.abs()));
        c.check(rel(radius, r.abs()) < 0.015, || format!("steer {} at 1 m/s: circle of {:.4} m, Ackermann L / tan δ {:.4} m", s, radius, r.abs()));
    }
}

/// the skid pad: fixed steering, the speed rising; the largest lateral acceleration (speed times yaw rate, over 0.5 s).
/// Against μ g where the closed form holds: the centre of mass at the axles' height (no load moves from the inner
/// wheels to the outer ones), pulled along its way by a force at the centre of mass (the tyres do not drive), a small
/// lock (the front tyres' force is nearly sideways).  The test car itself, driven in second gear with the throttle
/// rising, stays below: its centre of mass 0.75 m high unloads the inner wheels (the inner rear one, driven through the
/// open differential, spins), and the front tyres saturate first; measured 0.84 μ g
fn skidpad_tests(c: &mut Ctx) {
    // the centripetal acceleration: the horizontal change of the velocity across it (speed times yaw rate overstates it
    // once the car turns faster than its path at the limit)
    let lateral = |sim: &Simulation, body: BodyId, before: Vec3| {
        let v = sim.state(body).expect("body").linear_velocity;
        let (v, b) = (Vec3::new(v.x, 0.0, v.z), Vec3::new(before.x, 0.0, before.z));
        let a = (v - b) / DT;
        let along = v.normalize_or_zero();
        (a - along * a.dot(along)).length()
    };
    for mu in [0.8, 0.5] {
        let mut sim = sim0(false);
        flat(&mut sim, mu);
        let inertia = Mat3::diagonal(Vec3::new(1845.0, 2020.0, 337.0));
        // the centre of mass 0.05 m above the ground
        let body = sim.add(RigidBody::dynamic(Shape::cuboid(HALF), Iso::at(Vec3::new(0.0, 0.96, 0.0))).with_mass(MassProps::new(MASS, Vec3::new(0.0, -0.9, 0.0), inertia))).expect("chassis");
        let car = sim.add_vehicle(body, car_params(WheelCast::Cylinder)).expect("vehicle");
        settle(&mut sim, body, 600);
        let (mut best, mut window) = (0.0f64, Vec::new());
        for k in 0..3600 {
            let target = 3.0 + 13.0 * (k as f64 / 3600.0);
            let st = sim.state(body).expect("body");
            let v = Vec3::new(st.linear_velocity.x, 0.0, st.linear_velocity.z);
            let along = v.try_normalize().unwrap_or(forward(&st.iso));
            let pull = (3000.0 * (target - v.length())).clamp(0.0, 20_000.0);
            sim.apply_force(body, along * pull, st.center);
            sim.set_vehicle_input(car, input(0.0, 0.0, 0.3, 0));
            sim.step(DT);
            window.push(lateral(&sim, body, st.linear_velocity));
            if window.len() > 30 {
                window.remove(0);
                best = best.max(window.iter().sum::<f64>() / 30.0);
            }
        }
        let ratio = best / (mu * G);
        out(&format!("  vehicle: skid pad on μ {}, no load transfer, pulled: {:.3} m/s² = {:.3} μ g\n", mu, best, ratio));
        c.check((0.95..=1.01).contains(&ratio), || format!("skid pad on μ {}, no load transfer, pulled: largest lateral acceleration {:.3} m/s² = {:.3} μ g", mu, best, ratio));
    }
    // the test car as it is
    let (mut sim, body, car) = parked(car_params(WheelCast::Cylinder), 0.8);
    let (mut best, mut window) = (0.0f64, Vec::new());
    for k in 0..2400 {
        sim.set_vehicle_input(car, input((k as f64 * DT / 30.0).min(1.0), 0.0, 0.5, 2));
        let before = sim.state(body).expect("body").linear_velocity;
        sim.step(DT);
        window.push(lateral(&sim, body, before));
        if window.len() > 30 {
            window.remove(0);
            best = best.max(window.iter().sum::<f64>() / 30.0);
        }
    }
    let ratio = best / (0.8 * G);
    out(&format!("  vehicle: skid pad, the test car: {:.3} m/s² = {:.3} μ g\n", best, ratio));
    c.check((0.75..=1.01).contains(&ratio), || format!("skid pad, the test car: largest lateral acceleration {:.3} m/s² = {:.3} μ g", best, ratio));
}

/// a kerb of 12 cm (climbed at 2 and 5 m/s, the box never touches it), a step of 30 cm (stops the car at 1.5 m/s, never
/// climbed, never entered), cobbles (8 m/s over 25 m: straight on, the wheels down)
fn obstacle_tests(c: &mut Ctx) {
    for (name, height, speed, climbs) in [("kerb 12 cm", 0.12, 2.0, true), ("kerb 12 cm", 0.12, 5.0, true), ("step 30 cm", 0.3, 1.5, false)] {
        let p = car_params(WheelCast::Cylinder);
        let (mut sim, body, car) = parked(p, 0.8);
        let face = -6.0;
        let kerb_half = Vec3::new(8.0, 0.5 * height, 40.0);
        let kerb_iso = Iso::at(Vec3::new(0.0, 0.5 * height, face - 40.0));
        let kerb = sim.add(RigidBody::fixed(Shape::cuboid(kerb_half), kerb_iso).with_friction(0.8)).expect("kerb");
        let mut closest = f64::INFINITY;
        for _ in 0..(12.0 / DT) as usize {
            let now = sim.vehicle(car).expect("car").speed();
            let throttle = (speed - now).clamp(0.0, 1.0);
            sim.set_vehicle_input(car, input(throttle, 0.0, 0.0, 1));
            sim.step(DT);
            let iso = sim.iso(body).expect("body");
            closest = closest.min(signed_dist(&Poly::cuboid(HALF, &iso), &Poly::cuboid(kerb_half, &kerb_iso)));
        }
        let v = sim.vehicle(car).expect("car");
        let on_top = v.wheels().iter().all(|w| w.contact && w.body == Some(kerb));
        let iso = sim.iso(body).expect("body");
        if climbs {
            c.check(on_top, || format!("{} at {} m/s: not all wheels on top (front axle at z {})", name, speed, iso.transform_point(Vec3::new(0.0, 0.0, FRONT_Z)).z));
            c.check(closest > 0.0, || format!("{} at {} m/s: the box touched the kerb ({} m)", name, speed, closest));
        } else {
            let front = iso.transform_point(Vec3::new(0.0, HUB_Y, FRONT_Z));
            c.check(front.z > face, || format!("{} at {} m/s: the front axle went over the step (z {})", name, speed, front.z));
            c.check(closest > -0.01, || format!("{} at {} m/s: the box {} m into the step", name, speed, -closest));
        }
    }
    // cobbles: 8 m/s over 25 m
    {
        let mut sim = sim0(false);
        flat(&mut sim, 0.8);
        sim.add(RigidBody::fixed(Shape::mesh(cobbles(40.0, 3.0, 0.03, 5).build()), Iso::at(Vec3::new(-1.5, 0.0, -45.0))).with_friction(0.7)).expect("cobbles");
        let (body, car) = add_car(&mut sim, Iso::at(Vec3::new(0.0, 0.96, 0.0)), car_params(WheelCast::Cylinder));
        settle(&mut sim, body, 300);
        launch(&mut sim, body, 8.0);
        let iso0 = sim.iso(body).expect("body");
        let mut touching = 0usize;
        let mut wheel_steps = 0usize;
        for _ in 0..(6.0 / DT) as usize {
            let now = sim.vehicle(car).expect("car").speed();
            sim.set_vehicle_input(car, input((8.0 - now).clamp(0.0, 1.0), 0.0, 0.0, 2));
            sim.step(DT);
            let pos = sim.iso(body).expect("body").pos;
            if pos.z < -8.0 && pos.z > -42.0 {
                let v = sim.vehicle(car).expect("car");
                touching += v.wheels().iter().filter(|w| w.contact).count();
                wheel_steps += 4;
            }
        }
        let iso = sim.iso(body).expect("body");
        let aside = (iso.pos.x - iso0.pos.x).abs();
        let heading = math::atan2(forward(&iso).x, -forward(&iso).z).abs();
        out(&format!("  vehicle: cobbles at 8 m/s: {:.3} m aside, heading {:.4} rad, wheels down in {} of {} wheel steps\n", aside, heading, touching, wheel_steps));
        c.check(iso.pos.z < -42.0, || format!("cobbles: only to z {}", iso.pos.z));
        c.check(aside < 0.3 && heading < 0.05, || format!("cobbles: {} m aside, heading {} rad", aside, heading));
        c.check(wheel_steps > 0 && touching * 100 >= wheel_steps * 95, || format!("cobbles: the wheels touched in {} of {} wheel steps", touching, wheel_steps));
    }
}

/// cobbles: stones of 15 cm in offset rows, each a rounded bump up to `amp` high, as a mesh of `wide` x `len` m from its
/// origin along +x and +z (grid 5 cm)
pub fn cobbles(len: f64, wide: f64, amp: f64, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let cell = 0.05f64;
    let (nx, nz) = ((wide / cell) as usize, (len / cell) as usize);
    let stone = 3usize; // grid cells per stone
    let hash = |i: usize, j: usize| {
        let mut h = (i as u32).wrapping_mul(0x8da6_b343) ^ (j as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
        h ^= h >> 13;
        h = h.wrapping_mul(0x5bd1_e995);
        h ^= h >> 15;
        (h % 1000) as f64 / 1000.0
    };
    for j in 0..=nz {
        for i in 0..=nx {
            let row = j / stone;
            let shift = if row % 2 == 0 { 0 } else { stone / 2 + 1 };
            let col = (i + shift) / stone;
            let (u, v) = (((i + shift) % stone) as f64 / stone as f64, (j % stone) as f64 / stone as f64);
            let bump = (1.0 - (2.0 * u - 1.0) * (2.0 * u - 1.0)) * (1.0 - (2.0 * v - 1.0) * (2.0 * v - 1.0));
            let h = amp * (0.6 + 0.4 * hash(col, row)) * bump;
            m.pos.push([(i as f64 * cell) as f32, h as f32, (j as f64 * cell) as f32]);
        }
    }
    let w = (nx + 1) as u32;
    for j in 0..nz as u32 {
        for i in 0..nx as u32 {
            let (a, b, cc, d) = (j * w + i, j * w + i + 1, (j + 1) * w + i + 1, (j + 1) * w + i);
            m.idx.extend_from_slice(&[a, d, cc, a, cc, b]);
        }
    }
    m
}

/// thin walls at top speed: a box 1 cm thick and a mesh wall of two triangles, at 19 m/s (the top speed in third gear)
/// and 40 m/s; the chassis stops before them, never through, never deeper than 2 cm
fn tunnel_tests(c: &mut Ctx) {
    for mesh in [false, true] {
        for speed in [19.0, 40.0] {
            let (mut sim, body, car) = parked(car_params(WheelCast::Cylinder), 0.8);
            let z = -30.0;
            let wall_iso = Iso::at(Vec3::new(0.0, 2.0, z));
            if mesh {
                let mut m = MeshData::new();
                m.pos = vec![[-5.0, -2.0, 0.0], [5.0, -2.0, 0.0], [5.0, 2.0, 0.0], [-5.0, 2.0, 0.0]];
                m.idx = vec![0, 1, 2, 0, 2, 3];
                sim.add(RigidBody::fixed(Shape::mesh(m.build()), wall_iso)).expect("wall");
            } else {
                sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(5.0, 2.0, 0.005)), wall_iso)).expect("wall");
            }
            let iso = sim.iso(body).expect("body");
            sim.set_velocity(body, forward(&iso) * speed, Vec3::ZERO);
            sim.set_vehicle_input(car, input(1.0, 0.0, 0.0, 3));
            let mut deepest = 0.0f64;
            for _ in 0..240 {
                sim.step(DT);
                let iso = sim.iso(body).expect("body");
                // the box's front corners against the wall's plane
                let front = (0..8)
                    .map(|k| iso.transform_point(Vec3::new(if k & 1 != 0 { HALF.x } else { -HALF.x }, if k & 2 != 0 { HALF.y } else { -HALF.y }, if k & 4 != 0 { HALF.z } else { -HALF.z })).z)
                    .fold(f64::INFINITY, f64::min);
                let face = if mesh { z } else { z + 0.005 };
                deepest = deepest.max(face - front);
            }
            let pos = sim.iso(body).expect("body").pos;
            c.check(pos.z > z && deepest < 0.02, || format!("{} wall at {} m/s: the car at z {} (wall at {}), {} m into it", if mesh { "mesh" } else { "1 cm" }, speed, pos.z, z, deepest));
        }
    }
}

/// clones step on to the same bits; the same scene twice the same bits; what is refused; inputs made sane; removing
fn api_tests(c: &mut Ctx) {
    // a busy scene: two cars, one with spheres, driving and steering over cobbles
    let build = || {
        let mut sim = sim0(true);
        flat(&mut sim, 0.8);
        sim.add(RigidBody::fixed(Shape::mesh(cobbles(20.0, 6.0, 0.03, 9).build()), Iso::at(Vec3::new(-3.0, 0.0, -25.0))).with_friction(0.7)).expect("cobbles");
        let (a, ca) = add_car(&mut sim, Iso::at(Vec3::new(-1.0, 0.96, 0.0)), car_params(WheelCast::Cylinder));
        let (b, cb) = add_car(&mut sim, Iso::new(Vec3::new(4.0, 0.96, 3.0), Quat::from_axis_angle(Vec3::Y, 0.4)), car_params(WheelCast::Sphere));
        (sim, [a, b], [ca, cb])
    };
    let drive = |sim: &mut Simulation, cars: &[VehicleId; 2], k: usize| {
        let s = math::sin(k as f64 * 0.05);
        sim.set_vehicle_input(cars[0], input(0.8, 0.0, 0.6 * s, 2));
        sim.set_vehicle_input(cars[1], VehicleInput { throttle: 0.5, brake: if k % 200 > 150 { 1.0 } else { 0.0 }, steer: -s, gear: 1, handbrake: if k % 300 > 280 { 1.0 } else { 0.0 } });
    };
    let bits = |sim: &Simulation, bodies: &[BodyId; 2], cars: &[VehicleId; 2]| {
        let mut v: Vec<u64> = Vec::new();
        for (b, car) in bodies.iter().zip(cars.iter()) {
            let st = sim.state(*b).expect("body");
            for x in [st.iso.pos, st.linear_velocity, st.angular_velocity] {
                v.extend_from_slice(&[x.x.to_bits(), x.y.to_bits(), x.z.to_bits()]);
            }
            for w in sim.vehicle(*car).expect("car").wheels() {
                v.extend_from_slice(&[w.compression.to_bits(), w.spin.to_bits(), w.angle.to_bits(), w.lateral.to_bits()]);
            }
        }
        v
    };
    let (mut s1, b1, c1) = build();
    let (mut s2, b2, c2) = build();
    let mut copy: Option<Simulation> = None;
    let mut copy_from = Vec::new();
    for k in 0..600 {
        drive(&mut s1, &c1, k);
        drive(&mut s2, &c2, k);
        s1.step(DT);
        s2.step(DT);
        if k == 299 {
            copy = Some(s1.clone());
        }
        if k >= 300 {
            copy_from.push(bits(&s1, &b1, &c1));
        }
    }
    c.check(bits(&s1, &b1, &c1) == bits(&s2, &b2, &c2), || "the same scene twice: other bits".into());
    let mut s3 = copy.expect("copy");
    let mut same = true;
    for k in 300..600 {
        drive(&mut s3, &c1, k);
        s3.step(DT);
        same &= bits(&s3, &b1, &c1) == copy_from[k - 300];
    }
    c.check(same, || "a clone made at step 300: other bits".into());
    c.check(s1.vehicle(c1[0]).expect("car").speed() > 2.0, || format!("the busy scene's car drives at {} m/s", s1.vehicle(c1[0]).expect("car").speed()));

    // refusals
    let mut sim = sim0(true);
    let floor = flat(&mut sim, 0.8);
    let kin = sim.add(RigidBody::kinematic(Shape::cuboid(HALF), Iso::at(Vec3::new(10.0, 2.0, 0.0)))).expect("kinematic");
    let (body, car) = add_car(&mut sim, Iso::at(Vec3::new(0.0, 0.96, 0.0)), car_params(WheelCast::Cylinder));
    c.check(sim.add_vehicle(floor, car_params(WheelCast::Ray)) == Err(VehicleError::NotDynamic), || "a static chassis".into());
    c.check(sim.add_vehicle(kin, car_params(WheelCast::Ray)) == Err(VehicleError::NotDynamic), || "a kinematic chassis".into());
    c.check(sim.add_vehicle(body, car_params(WheelCast::Ray)) == Err(VehicleError::Taken), || "a chassis twice".into());
    let other = sim.add(chassis(Iso::at(Vec3::new(-10.0, 0.96, 0.0)))).expect("chassis");
    c.check(sim.add_vehicle(other, VehicleParams::default()) == Err(VehicleError::Wheels), || "no wheels".into());
    let mut many = car_params(WheelCast::Ray);
    many.wheels = vec![WheelParams::default(); physics::MAX_WHEELS + 1];
    c.check(sim.add_vehicle(other, many) == Err(VehicleError::Wheels), || "too many wheels".into());
    let bad: [(&str, fn(&mut VehicleParams), VehicleError); 9] = [
        ("NaN radius", |p| p.wheels[0].radius = f64::NAN, VehicleError::NotFinite),
        ("radius 0", |p| p.wheels[0].radius = 0.0, VehicleError::Range),
        ("width 0 for a cylinder", |p| p.wheels[1].width = 0.0, VehicleError::Range),
        ("inertia 0", |p| p.wheels[2].inertia = 0.0, VehicleError::Range),
        ("slip angle peak 90°", |p| p.wheels[0].tyre.angle_peak = 0.5 * PI, VehicleError::Range),
        ("torque curve descending", |p| p.engine.torque = vec![(1000.0, 100.0), (900.0, 90.0)], VehicleError::Range),
        ("gear ratio 0", |p| p.gearbox.forward[1] = 0.0, VehicleError::Range),
        ("efficiency 1.5", |p| p.gearbox.efficiency = 1.5, VehicleError::Range),
        ("infinite drag", |p| p.drag = f64::INFINITY, VehicleError::NotFinite),
    ];
    for (name, f, e) in bad {
        let mut p = car_params(WheelCast::Cylinder);
        f(&mut p);
        c.check(sim.add_vehicle(other, p) == Err(e), || format!("refused: {}", name));
    }
    let gone = sim.add(chassis(Iso::at(Vec3::new(20.0, 0.96, 0.0)))).expect("chassis");
    sim.remove(gone);
    c.check(sim.add_vehicle(gone, car_params(WheelCast::Ray)) == Err(VehicleError::DeadBody), || "a dead chassis".into());
    // inputs made sane
    sim.set_vehicle_input(car, VehicleInput { throttle: 2.0, brake: f64::NAN, steer: -3.0, gear: 9, handbrake: -1.0 });
    let i = *sim.vehicle(car).expect("car").input();
    c.check(i.throttle == 1.0 && i.brake == 0.0 && i.steer == -1.0 && i.gear == 3 && i.handbrake == 0.0, || format!("input made sane: {:?}", i));
    sim.set_vehicle_input(car, VehicleInput { gear: -5, ..VehicleInput::default() });
    c.check(sim.vehicle(car).expect("car").gear() == -1, || "gear -5 is reverse".into());
    // a sleeping car wakes on input; removing the chassis removes the vehicle
    sim.set_vehicle_input(car, VehicleInput::default());
    for _ in 0..240 {
        sim.step(DT);
    }
    c.check(!sim.is_awake(body), || "the parked car fell asleep".into());
    sim.set_vehicle_input(car, input(1.0, 0.0, 0.0, 1));
    c.check(sim.is_awake(body), || "input wakes the car".into());
    for _ in 0..60 {
        sim.step(DT);
    }
    c.check(sim.vehicle(car).expect("car").speed() > 0.5, || "the woken car drives".into());
    c.check(sim.vehicles().count() == 1, || "one vehicle".into());
    sim.remove(body);
    c.check(sim.vehicle(car).is_none() && sim.vehicles().count() == 0, || "the vehicle went with its chassis".into());
    let (body2, car2) = add_car(&mut sim, Iso::at(Vec3::new(30.0, 0.96, 0.0)), car_params(WheelCast::Ray));
    c.check(car2 != car && sim.vehicle(car).is_none(), || "a new vehicle in the old slot has a new id".into());
    c.check(sim.remove_vehicle(car2) && !sim.remove_vehicle(car2) && sim.contains(body2), || "remove_vehicle keeps the chassis".into());
    for _ in 0..30 {
        sim.step(DT);
    }
}

// ---------------------------------------------------------------- figures among moving bodies

/// the figure's capsule for the references
fn figure_poly(ctrl: &CharacterController, st: &CharacterState) -> Poly {
    let r = ctrl.params().radius;
    let h = ctrl.height(st.crouched);
    let c = st.position + Vec3::new(0.0, 0.5 * h, 0.0);
    let a = Vec3::new(0.0, 0.5 * h - r, 0.0);
    Poly::segment(c - a, c + a, r)
}

/// figures among the bodies a Simulation moves (set_world_motion): a car at 3, 8 and 19 m/s pushes a standing figure
/// ahead (never in the box, never behind it), a wall stops the figure and the car crushes it (never through the
/// wall); without the motion the car goes through it; a cart (a dynamic box sliding on ice) and a tram (kinematic,
/// moved with move_kinematic through a curve) carry a figure standing on them; reporting the motion changes no bit
/// of the simulation
fn figure_tests(c: &mut Ctx) {
    let ctrl = CharacterController::default();
    let filter = Filter::mask(!FIG);
    for (speed, wall, motion) in [(3.0, false, true), (8.0, false, true), (19.0, false, true), (40.0, false, true), (8.0, true, true), (8.0, false, false), (100.0, false, false)] {
        let (mut sim, body, car) = parked(car_params(WheelCast::Cylinder), 0.8);
        sim.set_world_motion(motion);
        if wall {
            sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(5.0, 2.0, 0.5)), Iso::at(Vec3::new(0.0, 2.0, -12.5)))).expect("wall");
        }
        let mut st = CharacterState::new(Vec3::new(0.0, 0.0, -9.0));
        let fig = sim.add(RigidBody::kinematic(ctrl.capsule(false), ctrl.capsule_iso(&st)).with_layers(FIG, 0)).expect("figure");
        for _ in 0..30 {
            st = ctrl.step(&st, sim.world(), &filter.excluding(fig), &STILL, DT).0;
        }
        let iso = sim.iso(body).expect("body");
        sim.set_velocity(body, forward(&iso) * speed, Vec3::ZERO);
        let (mut inside, mut crushed, mut behind, mut through_wall, mut pushes) = (0u32, 0u32, false, false, 0u32);
        // (time for 12 m: the figure stands 6.5 m ahead of the box)
        for _ in 0..((12.0 / speed / DT) as usize).max(90) {
            let iso = sim.iso(body).expect("body");
            let stop = wall && iso.pos.z < -6.0;
            sim.set_vehicle_input(car, if stop { input(0.0, 1.0, 0.0, 0) } else { input(1.0, 0.0, 0.0, 3) });
            sim.step(DT);
            let (ns, ev) = ctrl.step(&st, sim.world(), &filter.excluding(fig), &STILL, DT);
            st = ns;
            sim.set_iso(fig, ctrl.capsule_iso(&st));
            let iso = sim.iso(body).expect("body");
            let gap = signed_dist(&figure_poly(&ctrl, &st), &Poly::cuboid(HALF, &iso));
            pushes += (ev.pushed > 0.0) as u32;
            if ev.crushed {
                crushed += 1;
            } else if gap < -1e-6 {
                inside += 1;
            }
            // behind: the figure's centre behind the box's front face, within its width
            let local = iso.inverse_transform_point(st.position + Vec3::new(0.0, 0.9, 0.0));
            behind |= local.z > -HALF.z + 0.1 && local.x.abs() < HALF.x;
            through_wall |= wall && st.position.z < -12.0;
        }
        let name = format!("figure, car at {} m/s{}{}", speed, if wall { " against a wall" } else { "" }, if motion { "" } else { " without the motion" });
        out(&format!("  vehicle: {}: pushed in {} steps, crushed in {}, in the box {}, behind it {}\n", name, pushes, crushed, inside, behind));
        // where it ends: ahead of the car's front
        let ahead = sim.iso(body).expect("body").inverse_transform_point(st.position + Vec3::new(0.0, 0.9, 0.0)).z < -HALF.z;
        // (a car whose front dips while it pushes reports `crushed` too: the push is a straight cast and its
        // fraction of a millimetre into the floor stops it; the figure gets out ahead all the same, docs/PHYSICS.md)
        if !motion {
            // the controller does not see the car move: nothing pushes the figure, it only gets out of overlaps, and at
            // 100 m/s (1.7 m a step) the car passes it
            c.check(pushes == 0 && (speed < 50.0 || !ahead), || format!("{}: pushed in {} steps, ahead of the car at the end {}", name, pushes, ahead));
        } else if wall {
            c.check(!through_wall && crushed > 0, || format!("{}: through the wall {}, crushed in {} steps", name, through_wall, crushed));
        } else {
            c.check(pushes > 0 && inside == 0 && !behind && ahead, || format!("{}: pushed in {} steps, {} steps in the box, behind it {}, ahead at the end {}", name, pushes, inside, behind, ahead));
        }
    }
    // a cart: a flat dynamic box sliding on ice at about 1 m/s carries a figure standing on it
    {
        let mut sim = sim0(false);
        sim.set_world_motion(true);
        flat(&mut sim, 0.0);
        let cart = sim.add(RigidBody::dynamic(Shape::cuboid(Vec3::new(1.5, 0.2, 2.0)), Iso::at(Vec3::new(0.0, 0.2, 0.0))).with_density(300.0).with_friction(0.0)).expect("cart");
        let mut st = CharacterState::new(Vec3::new(0.3, 0.4, 0.5));
        let fig = sim.add(RigidBody::kinematic(ctrl.capsule(false), ctrl.capsule_iso(&st)).with_layers(FIG, 0)).expect("figure");
        for _ in 0..30 {
            sim.step(DT);
            st = ctrl.step(&st, sim.world(), &filter.excluding(fig), &STILL, DT).0;
        }
        sim.set_velocity(cart, Vec3::new(1.0, 0.0, -0.5), Vec3::ZERO);
        let rel0 = sim.iso(cart).expect("cart").inverse_transform_point(st.position);
        let skin = ctrl.params().skin;
        let mut worst = 0.0f64;
        let mut carried = 0u32;
        for _ in 0..240 {
            sim.step(DT);
            let (ns, ev) = ctrl.step(&st, sim.world(), &filter.excluding(fig), &STILL, DT);
            st = ns;
            sim.set_iso(fig, ctrl.capsule_iso(&st));
            carried += (ev.carried_by == Some(cart)) as u32;
            // its place on the cart: the same across, its feet between touching and three skins above (the controller's
            // ground gap)
            let d = sim.iso(cart).expect("cart").inverse_transform_point(st.position) - rel0;
            let up = if d.y < 0.0 { -d.y } else if d.y > 3.0 * skin { d.y - 3.0 * skin } else { 0.0 };
            worst = worst.max(Vec3::new(d.x, up, d.z).length());
        }
        c.check(carried == 240 && worst < 1e-5, || format!("a cart carries the figure: {} of 240 steps, {:.2e} m off its place on it", carried, worst));
    }
    // a tram: kinematic, along an arc of 20 m at 5 m/s, moved with move_kinematic; the figure on it keeps its place and
    // turns with it
    {
        let mut sim = sim0(false);
        sim.set_world_motion(true);
        flat(&mut sim, 0.8);
        let radius = 20.0;
        let place = |t: f64| {
            let a = 5.0 * t / radius;
            let (s, co) = math::sincos(a);
            Iso::new(Vec3::new(radius - radius * co, 0.5, -radius * s), Quat::from_axis_angle(Vec3::Y, a))
        };
        let tram = sim.add(RigidBody::kinematic(Shape::cuboid(Vec3::new(1.2, 0.25, 5.0)), place(0.0))).expect("tram");
        let mut st = CharacterState::new(Vec3::new(0.4, 0.75, 1.0));
        for _ in 0..30 {
            sim.step(DT);
            st = ctrl.step(&st, sim.world(), &filter, &STILL, DT).0;
        }
        let rel0 = sim.iso(tram).expect("tram").inverse_transform_point(st.position);
        let (mut worst, mut turn_err, mut carried) = (0.0f64, 0.0f64, 0u32);
        for k in 1..=300 {
            let to = place(k as f64 * DT);
            sim.move_kinematic(tram, to, DT);
            sim.step(DT);
            let (ns, ev) = ctrl.step(&st, sim.world(), &filter, &STILL, DT);
            st = ns;
            carried += (ev.carried_by == Some(tram)) as u32;
            turn_err = turn_err.max((ev.turned - 5.0 * DT / radius).abs());
            worst = worst.max((sim.iso(tram).expect("tram").inverse_transform_point(st.position) - rel0).length());
        }
        c.check(carried == 300 && worst < 1e-6 && turn_err < 1e-9, || format!("a tram through a curve: carried {} of 300, {:.2e} m off its place, turn off by {:.2e} rad", carried, worst, turn_err));
        // saved between two steps and gone on from there in a fresh simulation: with set_moved the figure's next step is the
        // same to the bit, with set_iso alone it is left standing; a dead body and a place that is not finite are refused
        let (from, to) = (place(299.0 * DT), place(300.0 * DT));
        sim.move_kinematic(tram, place(301.0 * DT), DT);
        sim.step(DT);
        let (next, _) = ctrl.step(&st, sim.world(), &filter, &STILL, DT);
        let again = |moved: bool| {
            let mut s = sim0(false);
            s.set_world_motion(true);
            flat(&mut s, 0.8);
            let t = s.add(RigidBody::kinematic(Shape::cuboid(Vec3::new(1.2, 0.25, 5.0)), from)).expect("tram");
            // (the step that is gone on from is the one to 301)
            let ok = if moved { s.set_moved(t, to, place(301.0 * DT)) } else { s.set_iso(t, place(301.0 * DT)) };
            (ok, ctrl.step(&st, s.world(), &filter, &STILL, DT))
        };
        let (a, b) = (again(true), again(false));
        c.check(a.0 && (a.1 .0.position - next.position).length() < 1e-9 && a.1 .1.carried_by.is_some(), || format!("set_moved: the figure goes on {:.2e} m beside the simulation that was not saved", (a.1 .0.position - next.position).length()));
        c.check(b.0 && b.1 .1.carried_by.is_none() && (b.1 .0.position - next.position).length() > 0.05, || format!("set_iso alone: the figure is not carried"));
        let mut s = sim0(false);
        let t = s.add(RigidBody::kinematic(Shape::cuboid(Vec3::new(1.2, 0.25, 5.0)), from)).expect("tram");
        let nan = Iso::at(Vec3::new(f64::NAN, 0.0, 0.0));
        c.check(!s.set_moved(t, nan, to) && !s.set_moved(t, from, nan) && s.set_moved(t, from, to) && s.remove(t) && !s.set_moved(t, from, to), || format!("set_moved: a dead body or a place that is not finite"));
    }
    // reporting the motion changes nothing in the simulation: a scene of the dynamics' checksum both ways
    {
        let run = |motion: bool| {
            let mut rng = Rng::new(77);
            let (mut sim, ids, _, _) = crate::dynamics::showcase(&mut rng, 40, 4, 1);
            sim.set_world_motion(motion);
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for _ in 0..200 {
                sim.step(DT);
                for &id in &ids {
                    if let Some(s) = sim.state(id) {
                        for x in [s.iso.pos.x, s.iso.pos.y, s.iso.pos.z, s.linear_velocity.x, s.angular_velocity.y] {
                            h = (h ^ x.to_bits()).wrapping_mul(0x0000_0100_0000_01b3);
                        }
                    }
                }
            }
            (h, sim.world().bodies().filter(|(_, b)| b.moved_from().is_some()).count())
        };
        let (off, moving_off) = run(false);
        let (on, moving_on) = run(true);
        c.check(off == on, || "set_world_motion changed the simulation".into());
        c.check(moving_off == 0 && moving_on > 0, || format!("bodies reported moving: {} without, {} with the motion", moving_off, moving_on));
    }
}

// ---------------------------------------------------------------- random runs

/// a random car: three to six wheels, every cast, random springs, tyres, engine and gears -> (params, mass)
fn random_car(rng: &mut Rng) -> (VehicleParams, f64) {
    let n = 3 + rng.below(4);
    let cast = [WheelCast::Ray, WheelCast::Sphere, WheelCast::Cylinder][rng.below(3)];
    let mut p = VehicleParams { cast, mask: !FIG, ..VehicleParams::default() };
    let length = rng.range(1.5, 2.2);
    let mass = rng.range(300.0, 3000.0);
    for k in 0..n {
        let (x, z) = if n == 3 {
            ([0.0, -0.7, 0.7][k], [-length, length, length][k])
        } else {
            let pair = k / 2;
            let pairs = n.div_ceil(2);
            let z = -length + 2.0 * length * pair as f64 / (pairs - 1).max(1) as f64;
            (if k % 2 == 0 { -rng.range(0.5, 0.9) } else { rng.range(0.5, 0.9) }, z)
        };
        let mut w = WheelParams::at(Vec3::new(x, rng.range(-0.6, -0.3), z));
        w.radius = rng.range(0.25, 0.5);
        w.width = rng.range(0.05, 0.3);
        w.travel = rng.range(0.05, 0.3);
        w.stiffness = mass * G / n as f64 / (w.travel * rng.range(0.3, 0.8));
        w.bump_damping = rng.range(0.0, 0.5) * sqrt(w.stiffness * mass / n as f64) * 2.0;
        w.rebound_damping = rng.range(0.0, 0.7) * sqrt(w.stiffness * mass / n as f64) * 2.0;
        w.inertia = rng.range(0.3, 4.0);
        w.steer = if z < 0.0 { 1.0 } else if rng.below(4) == 0 { -0.3 } else { 0.0 };
        w.driven = z > 0.0 || rng.below(3) == 0;
        w.brake = rng.range(0.0, 3000.0);
        w.handbrake = if z > 0.0 { rng.range(0.0, 2000.0) } else { 0.0 };
        w.tyre.friction = rng.range(0.5, 1.5);
        w.tyre.lateral = rng.range(0.6, 1.2);
        w.tyre.slip_peak = rng.range(0.05, 0.3);
        w.tyre.angle_peak = rng.range(0.05, 0.4);
        w.tyre.slide = rng.range(0.3, 1.0);
        p.wheels.push(w);
    }
    p.engine.torque = (0..5).map(|k| (400.0 + 1200.0 * k as f64, rng.range(50.0, 600.0))).collect();
    p.engine.launch_rpm = rng.range(500.0, 2000.0);
    p.gearbox.forward = (0..1 + rng.below(5)).map(|k| 4.0 / (1.0 + k as f64)).collect();
    p.gearbox.final_drive = rng.range(2.0, 6.0);
    p.max_steer = rng.range(0.2, 0.8);
    p.ackermann = rng.range(0.0, 1.0);
    p.drag = rng.range(0.0, 2.0);
    (p, mass)
}

/// a random map: hills, boxes, kerbs, ramps, a patch of cobbles -> (sim, the ground mesh's id)
fn random_map(rng: &mut Rng) -> (Simulation, BodyId) {
    let mut sim = sim0(true);
    let mut m = MeshData::new();
    scene::ground(&mut m, 60, 2.0, rng.range(0.0, 4.0) as f32, rng.below(1000) as u32);
    for _ in 0..30 {
        let (x, z) = (rng.range(5.0, 115.0) as f32, rng.range(5.0, 115.0) as f32);
        let h = rng.range(0.05, 0.6) as f32;
        aabox(&mut m, [x, -1.0, z], [x + rng.range(0.5, 8.0) as f32, h + 2.0, z + rng.range(0.5, 8.0) as f32]);
    }
    for _ in 0..6 {
        scene::ramp(&mut m, [rng.range(10.0, 100.0) as f32, 1.0, rng.range(10.0, 100.0) as f32], rng.range(3.0, 10.0) as f32, 4.0, rng.range(0.5, 3.0) as f32);
    }
    let ground = sim.add(RigidBody::fixed(Shape::mesh(m.build()), Iso::IDENTITY).with_friction(rng.range(0.3, 1.0))).expect("map");
    sim.add(RigidBody::fixed(Shape::mesh(cobbles(10.0, 10.0, 0.04, rng.below(100) as u32).build()), Iso::at(Vec3::new(60.0, 5.0, 60.0))).with_friction(0.6)).expect("cobbles");
    (sim, ground)
}

/// the height of the map's ground under (x, z), from far above (None: off the map)
fn ground_y(sim: &Simulation, ground: BodyId, x: f64, z: f64) -> Option<f64> {
    let body = sim.world().body(ground)?;
    physics::query::ray(&body.shape, &body.iso, Vec3::new(x, 100.0, z), Vec3::new(0.0, -1.0, 0.0), 200.0).map(|h| h.point.y)
}

pub fn fuzz_tests(c: &mut Ctx) {
    let maps = c.n(20);
    let (mut sequences, mut steps, mut fast) = (0usize, 0usize, 0.0f64);
    for m in 0..maps {
        let mut bad = 0u32;
        let mut rng = Rng::new(0xca7 + m as u64);
        let (mut sim, ground) = random_map(&mut rng);
        let mut cars: Vec<(BodyId, VehicleId, f64)> = Vec::new();
        for _ in 0..6 {
            let (p, mass) = random_car(&mut rng);
            let (x, z) = (rng.range(10.0, 110.0), rng.range(10.0, 110.0));
            let y = ground_y(&sim, ground, x, z).unwrap_or(0.0) + 2.5;
            let rot = Quat::from_axis_angle(Vec3::Y, rng.range(-PI, PI));
            let inertia = Mat3::diagonal(Vec3::new(mass * 1.5, mass * 1.6, mass * 0.4));
            // launched at up to 25 m/s
            let v0 = rot.rotate(Vec3::new(0.0, 0.0, -1.0)) * rng.range(0.0, 25.0);
            let body = sim.add(RigidBody::dynamic(Shape::cuboid(Vec3::new(0.9, 0.4, 2.2)), Iso::new(Vec3::new(x, y, z), rot)).with_mass(MassProps::new(mass, Vec3::ZERO, inertia)).with_velocity(v0)).expect("chassis");
            let car = sim.add_vehicle(body, p).expect("vehicle");
            cars.push((body, car, mass));
        }
        let mut last: Vec<Vec3> = cars.iter().map(|&(b, _, _)| sim.state(b).expect("body").center).collect();
        for k in 0..600 {
            if k % 30 == 0 {
                for &(_, car, _) in &cars {
                    let gear = rng.below(5) as i32 - 1;
                    sim.set_vehicle_input(car, VehicleInput { throttle: rng.f(), brake: if rng.below(3) == 0 { rng.f() } else { 0.0 }, steer: rng.range(-1.0, 1.0), gear, handbrake: if rng.below(6) == 0 { 1.0 } else { 0.0 } });
                    sequences += 1;
                }
            }
            // a shove now and then: up to 10 m/s, half a metre off the centre
            if rng.below(200) == 0 {
                let (body, _, mass) = cars[rng.below(cars.len())];
                let at = sim.state(body).expect("body").center + rng.vec(-0.5, 0.5);
                sim.apply_impulse(body, rng.dir() * (mass * rng.range(0.0, 10.0)), at);
            }
            sim.step(DT);
            steps += cars.len();
            for (i, &(body, car, _)) in cars.iter().enumerate() {
                let st = sim.state(body).expect("body");
                let v = sim.vehicle(car).expect("car");
                let finite = st.iso.pos.is_finite() && st.linear_velocity.is_finite() && st.angular_velocity.is_finite() && v.wheels().iter().all(|w| w.spin.is_finite() && w.compression.is_finite() && w.load.is_finite() && w.angle.is_finite());
                let speed = st.linear_velocity.length();
                fast = fast.max(speed);
                let spin_ok = v.wheels().iter().all(|w| w.spin.abs() < 2000.0);
                // through the map: the centre's way in this step crosses one of its triangles (the maps have ramps one
                // can drive under, so not "under the first surface seen from above")
                let way = st.center - last[i];
                let below = sim.world().body(ground).is_some_and(|g| physics::query::ray(&g.shape, &g.iso, last[i], way, 1.0).is_some());
                last[i] = st.center;
                // (the simulation's own caps: 1000 m/s, an eighth of a turn a substep, 188 rad/s)
                let ok = finite && speed < 120.0 && st.angular_velocity.length() < 150.0 && spin_ok && !below;
                if !ok {
                    bad += 1;
                    if bad <= 3 {
                        out(&format!("vehiclefuzz map {} step {}: finite {}, speed {:.1}, turn {:.1}, spins ok {}, centre through the map {}\n", m, k, finite, speed, st.angular_velocity.length(), spin_ok, below));
                    }
                }
            }
        }
        c.check(bad == 0, || format!("vehiclefuzz map {}: {} bad vehicle steps", m, bad));
    }
    c.check(sequences >= maps * 6 * 20, || format!("vehiclefuzz: {} input sequences", sequences));
    out(&format!("vehiclefuzz: {} input sequences, {} vehicle steps, fastest {:.1} m/s\n", sequences, steps, fast));
}

// ---------------------------------------------------------------- checksum

/// the fifth checksum: cars of every kind on a random map with scripted random inputs, a figure pushed by one of them
/// and one carried by a kinematic tram through a curve (set_world_motion), 600 steps
pub fn checksum(mut put: impl FnMut(u64)) {
    let mut rng = Rng::new(1912);
    let (mut sim, ground) = random_map(&mut rng);
    sim.set_world_motion(true);
    let mut cars: Vec<(BodyId, VehicleId)> = Vec::new();
    for k in 0..6 {
        let (p, mass) = if k < 3 { (car_params([WheelCast::Cylinder, WheelCast::Sphere, WheelCast::Ray][k]), MASS) } else { random_car(&mut rng) };
        let (x, z) = (20.0 + 15.0 * k as f64, 30.0 + rng.range(0.0, 50.0));
        let y = ground_y(&sim, ground, x, z).unwrap_or(0.0) + 2.0;
        let inertia = Mat3::diagonal(Vec3::new(mass * 1.5, mass * 1.6, mass * 0.4));
        let body = sim.add(RigidBody::dynamic(Shape::cuboid(HALF), Iso::new(Vec3::new(x, y, z), Quat::from_axis_angle(Vec3::Y, rng.range(-PI, PI)))).with_mass(MassProps::new(mass, COM, inertia))).expect("chassis");
        cars.push((body, sim.add_vehicle(body, p).expect("vehicle")));
    }
    let ctrl = CharacterController::default();
    let filter = Filter::mask(!FIG);
    let tram = sim.add(RigidBody::kinematic(Shape::cuboid(Vec3::new(1.2, 0.25, 5.0)), Iso::at(Vec3::new(100.0, 30.0, 100.0)))).expect("tram");
    let mut figs: Vec<(BodyId, CharacterState)> = Vec::new();
    // one in front of the first car, one on the tram
    let first = sim.iso(cars[0].0).expect("car");
    for at in [first.transform_point(Vec3::new(0.0, -1.0, -6.0)), Vec3::new(100.3, 30.6, 101.0)] {
        let st = CharacterState::new(at);
        let id = sim.add(RigidBody::kinematic(ctrl.capsule(false), ctrl.capsule_iso(&st)).with_layers(FIG, 0)).expect("figure");
        figs.push((id, st));
    }
    let v = |x: Vec3, put: &mut dyn FnMut(u64)| {
        put(x.x.to_bits());
        put(x.y.to_bits());
        put(x.z.to_bits());
    };
    for k in 0..600 {
        if k % 40 == 0 {
            for (i, &(_, car)) in cars.iter().enumerate() {
                let gear = if i == 0 { 2 } else { rng.below(4) as i32 };
                sim.set_vehicle_input(car, VehicleInput { throttle: if i == 0 { 1.0 } else { rng.f() }, brake: if rng.below(4) == 0 { rng.f() } else { 0.0 }, steer: if i == 0 { 0.0 } else { rng.range(-1.0, 1.0) }, gear, handbrake: 0.0 });
            }
        }
        let a = 4.0 * (k + 1) as f64 * DT / 25.0;
        let (s, co) = math::sincos(a);
        sim.move_kinematic(tram, Iso::new(Vec3::new(125.0 - 25.0 * co, 30.0, 100.0 - 25.0 * s), Quat::from_axis_angle(Vec3::Y, a)), DT);
        sim.step(DT);
        for (id, st) in &mut figs {
            let (ns, ev) = ctrl.step(st, sim.world(), &filter.excluding(*id), &STILL, DT);
            *st = ns;
            sim.set_iso(*id, ctrl.capsule_iso(st));
            v(st.position, &mut put);
            v(st.velocity, &mut put);
            v(ev.carried, &mut put);
            put(ev.pushed.to_bits());
            put(ev.crushed as u64);
            put(ev.turned.to_bits());
        }
        for &(body, car) in &cars {
            let st = sim.state(body).expect("body");
            v(st.iso.pos, &mut put);
            v(st.linear_velocity, &mut put);
            v(st.angular_velocity, &mut put);
            for q in [st.iso.rot.x, st.iso.rot.y, st.iso.rot.z, st.iso.rot.w] {
                put(q.to_bits());
            }
            put(st.awake as u64);
            let veh = sim.vehicle(car).expect("car");
            put(veh.speed().to_bits());
            put(veh.rpm().to_bits());
            for w in veh.wheels() {
                put(w.contact as u64);
                for x in [w.compression, w.load, w.spin, w.angle, w.steer, w.slip_ratio, w.slip_angle, w.longitudinal, w.lateral, w.slip_speed] {
                    put(x.to_bits());
                }
            }
        }
    }
}

// ---------------------------------------------------------------- measurement

/// the cost of a step with one car and with 50 cars on the map of the measurements (50 068 triangles), driving with
/// random inputs, for each cast; then the casts compared on a kerb, on cobbles and beside a kerb
pub fn bench(runs: usize) {
    let data = scene::map(155, 160);
    let map = Shape::mesh(data.build());
    for cast in [WheelCast::Cylinder, WheelCast::Sphere, WheelCast::Ray] {
        for n in [1usize, 50] {
            let mut times: Vec<f64> = Vec::new();
            for run in 0..runs {
                let mut rng = Rng::new(5 + run as u64);
                let mut sim = sim0(true);
                let ground = sim.add(RigidBody::fixed(map.clone(), Iso::IDENTITY).with_friction(0.8)).expect("map");
                let mut cars: Vec<VehicleId> = Vec::new();
                for k in 0..n {
                    let (x, z) = (10.0 + (k % 10) as f64 * 13.0, 15.0 + (k / 10) as f64 * 25.0);
                    let y = ground_y(&sim, ground, x, z).unwrap_or(0.0) + 1.2;
                    let body = sim.add(chassis(Iso::new(Vec3::new(x, y, z), Quat::from_axis_angle(Vec3::Y, rng.range(-PI, PI))))).expect("chassis");
                    cars.push(sim.add_vehicle(body, car_params(cast)).expect("vehicle"));
                }
                let mut total = 0.0f64;
                for k in 0..600 {
                    if k % 60 == 0 {
                        for &car in &cars {
                            sim.set_vehicle_input(car, input(rng.range(0.3, 1.0), 0.0, rng.range(-0.5, 0.5), 1 + rng.below(2) as i32));
                        }
                    }
                    let t0 = plat::time_us();
                    sim.step(DT);
                    total += (plat::time_us() - t0) as f64;
                }
                times.push(total / 600.0);
            }
            times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
            let t = times[times.len() / 2];
            out(&format!("vehicles {:?} x {:>2}: {:>8.1} us per step, {:.1} us per vehicle\n", cast, n, t, t / n as f64));
        }
    }
}

/// the casts compared: a kerb of 12 cm crossed at 3 and 6 m/s (the chassis' largest vertical acceleration and its largest
/// deceleration: a round wheel meets the edge ahead of its hub, a ray only when the hub is over it), cobbles at 8 m/s
/// (the RMS of the vertical acceleration), a kerb 5 cm beside the tyre's outer face (wheel steps that touch it)
pub fn bench_casts() {
    for cast in [WheelCast::Ray, WheelCast::Sphere, WheelCast::Cylinder] {
        let mut row = format!("{:?}:", cast);
        for (what, speed) in [("kerb", 3.0), ("kerb", 6.0), ("cobbles", 8.0)] {
            let (mut sim, body, car) = parked(car_params(cast), 0.8);
            let (from, to) = if what == "kerb" {
                sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(8.0, 0.06, 20.0)), Iso::at(Vec3::new(0.0, 0.06, -35.0))).with_friction(0.8)).expect("kerb");
                (-10.0, -22.0)
            } else {
                sim.add(RigidBody::fixed(Shape::mesh(cobbles(40.0, 3.0, 0.03, 5).build()), Iso::at(Vec3::new(-1.5, 0.0, -55.0))).with_friction(0.7)).expect("cobbles");
                (-18.0, -52.0)
            };
            launch(&mut sim, body, speed);
            let (mut up, mut back, mut sum, mut n) = (0.0f64, 0.0f64, 0.0f64, 0usize);
            for _ in 0..(60.0 / speed / DT) as usize {
                let now = sim.vehicle(car).expect("car").speed();
                sim.set_vehicle_input(car, input((speed - now).clamp(0.0, 1.0), 0.0, 0.0, 2));
                let v0 = sim.state(body).expect("body").linear_velocity;
                sim.step(DT);
                let st = sim.state(body).expect("body");
                let a = (st.linear_velocity - v0) / DT;
                if st.center.z < from && st.center.z > to {
                    up = up.max(a.y.abs());
                    back = back.max(a.dot(forward(&st.iso)) * -1.0);
                    sum += a.y * a.y;
                    n += 1;
                }
            }
            if what == "kerb" {
                row += &format!("  kerb at {} m/s: vertical {:.1}, deceleration {:.1} m/s²", speed, up, back);
            } else {
                row += &format!("  cobbles at {} m/s: vertical RMS {:.2} m/s²", speed, sqrt(sum / n.max(1) as f64));
            }
        }
        // the kerb beside: its face 5 cm outside the left tyres' outer face, the car driving along it
        let (mut sim, body, car) = parked(car_params(cast), 0.8);
        let face = -TRACK - 0.06 - 0.05;
        let kerb = sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(2.0, 0.06, 40.0)), Iso::at(Vec3::new(face - 2.0, 0.06, -30.0)))).expect("kerb");
        launch(&mut sim, body, 3.0);
        let mut touched = 0usize;
        for _ in 0..(6.0 / DT) as usize {
            let now = sim.vehicle(car).expect("car").speed();
            sim.set_vehicle_input(car, input((3.0 - now).clamp(0.0, 1.0), 0.0, 0.0, 1));
            sim.step(DT);
            touched += sim.vehicle(car).expect("car").wheels().iter().filter(|w| w.body == Some(kerb)).count();
        }
        row += &format!("  kerb 5 cm beside: touched in {} wheel steps", touched);
        out(&format!("{}\n", row));
    }
}
