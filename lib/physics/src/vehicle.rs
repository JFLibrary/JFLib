// vehicle -- wheeled vehicles of a Simulation: a dynamic chassis on wheels that are casts along their
// suspension, springs and dampers with a bump stop, tyres with slip ratio and slip angle in one friction
// ellipse, Ackermann steering, an engine with a torque curve, an automatic clutch, gears and an open
// differential to the driven wheels, brakes and a handbrake, rolling resistance and air drag
//
// A vehicle is not a body: it drives one dynamic body of the Simulation (its chassis) and acts in the solver of
// the step (sim.rs).  At the step's start every wheel casts its shape (a ray, a sphere or a cylinder) from one
// radius above its bump stop down along its suspension against the World (the chassis and sensors left out);
// a hit is the wheel's contact for the step: a point, a normal, the body under it.  In every substep, before
// the joints and the contacts:
//   - the engine's torque (from the driven wheels' mean speed and the gear; an automatic clutch slips below
//     the launch speed) turns the driven wheels, split equally (an open differential); air drag slows the chassis
//   - the spring and damper along the contact normal, solved implicitly with their own stiffness and damping
//     (Catto's soft step: any stiffness is stable), the compression followed through the substeps from the
//     chassis' motion against the contact plane; at the bump stop a rigid contact
//   - the tyre: the slip of the contact patch without this wheel's own impulses (slip ratio against the wheel's
//     spin, slip angle) gives the force of the tyre model, a curve of the combined slip in one friction ellipse.
//     That force is the most the tyre gives; the impulses stop the slip when less is enough (stuck: a braked car
//     on a slope does not creep).  Lengthwise the tyre and the brake are one block of two frictions (contact
//     patch against road, wheel against chassis), solved exactly as a box-constrained problem of two impulses
//   - every wheel keeps its impulses for the next substep and step (warm start): four springs on one rigid
//     chassis then share its weight as the statics say
// The forces act on the chassis at the contact point; their reactions on the body under the wheel when that
// one moves in the solver.  Deterministic: + - * / and correctly rounded square roots in f64, rt's portable sine,
// cosine and atan2, fixed orders; a cloned Simulation steps on to the same bits.  docs/PHYSICS.md, "Fahrzeuge".

use crate::hull::ConvexHull;
use crate::math::{Aabb, Iso, Quat, Vec3, abs, atan2, clamp, max, min, sincos, sqrt};
use crate::query::NO_TRIANGLE;
use crate::shape::Shape;
use crate::solver::{self, NONE, SBody, Soft};
use crate::world::{Body, BodyId, World};
use alloc::vec;
use alloc::vec::Vec;

/// at most so many wheels on one vehicle
pub const MAX_WHEELS: usize = 16;

/// sides of the cylinder a wheel casts (a corner at the bottom, one in front, one behind)
const CYLINDER_SIDES: usize = 32;
/// a contact whose normal is flatter than this against the suspension axis (cosine) carries no wheel: a wall
/// beside it, which the chassis' own shape meets
const MIN_UP: f64 = 0.1;
/// the speed under which a slip counts as large against the speed (m/s): no division by 0
const SLIP_EPS: f64 = 1e-9;
/// beyond the peak the tyre loses grip over this much more combined slip
const SLIDE_SPAN: f64 = 2.0;
/// the part of the tyres' and brakes' impulses a substep starts with (the springs': all).  Four tyres on one chassis
/// can hold forces that cancel (the left ones pushing right, the right ones left: no motion tells them to stop);
/// with all of the last impulse such a squeeze from a landing stays for ever, with 85 % it fades within a step,
/// while what is needed (a car held on a slope) comes back within the substep
const FRICTION_WARM: f64 = 1.0;
const TAU: f64 = 2.0 * core::f64::consts::PI;
/// rad/s of the wheels to rpm of the engine (per unit of overall ratio)
const RPM: f64 = 60.0 / TAU;

/// a vehicle of a Simulation: an index and a generation (an id stays dead after remove)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VehicleId {
    pub(crate) index: u32,
    pub(crate) generation: u32,
}

impl VehicleId {
    /// the slot (used again after a remove)
    #[inline]
    pub fn index(self) -> u32 {
        self.index
    }

    /// how often the slot was used before
    #[inline]
    pub fn generation(self) -> u32 {
        self.generation
    }
}

/// how a wheel finds the ground
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelCast {
    /// a ray from the hub down the suspension: the cheapest; sees a kerb only when the hub is over it (the wheel
    /// then jumps up in one step) and nothing beside the ray
    Ray,
    /// a ball of the wheel's radius: rolls over edges, but is as wide as it is tall (touches a kerb beside the tyre)
    Sphere,
    /// a cylinder of the wheel's radius and width (a hull of 2 x 16 points, a corner at the bottom): rolls over
    /// edges and touches only what lies under the tyre (the default; docs/PHYSICS.md has the measurement)
    Cylinder,
}

/// The tyre model: the force of the contact patch as a curve of the combined slip.  The slip ratio s (the wheel's
/// surface speed against the ground, over the larger of the two speeds) and the tangent of the slip angle t are
/// scaled by their peaks: x = s / slip_peak, y = t / tan(angle_peak), σ = √(x² + y²).  The force is μ N g(σ) in
/// the direction of (x, y) within one ellipse (μ lengthwise, μ · lateral sideways), g(σ) = σ (2 − σ) up to the
/// peak at σ = 1, then down to `slide` at σ = 3.  μ = friction times the friction of the body under the wheel
/// ([`crate::RigidBody::friction`]: a road's grip).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tyre {
    /// the peak friction coefficient on a surface of friction 1 (default 1)
    pub friction: f64,
    /// the sideways peak over the lengthwise one (default 1: a friction circle)
    pub lateral: f64,
    /// the slip ratio of the peak (default 0.15)
    pub slip_peak: f64,
    /// the slip angle of the peak (rad, default 10°)
    pub angle_peak: f64,
    /// the part of the peak left when the tyre slides fully, a locked wheel (default 0.7)
    pub slide: f64,
}

impl Default for Tyre {
    fn default() -> Tyre {
        Tyre { friction: 1.0, lateral: 1.0, slip_peak: 0.15, angle_peak: 10.0 * core::f64::consts::PI / 180.0, slide: 0.7 }
    }
}

/// One wheel: where it hangs, its spring, its size and what drives and brakes it.  The chassis frame of a
/// vehicle: +X right, +Y up, −Z forward (a figure's yaw 0), X = 0 its centre line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelParams {
    /// the hub at full compression (at the bump stop), chassis frame
    pub position: Vec3,
    /// the way the hub goes as the spring extends, chassis frame (default down, −Y; any length)
    pub direction: Vec3,
    /// how far the hub moves from the bump stop to full extension (m, default 0.15)
    pub travel: f64,
    /// m (default 0.41: a 1912 wheel of 820 mm)
    pub radius: f64,
    /// the tyre's width for the cylinder cast (m, default 0.12)
    pub width: f64,
    /// the spring rate (N/m, default 42 000)
    pub stiffness: f64,
    /// the spring's force at full extension (N, default 0)
    pub preload: f64,
    /// the damper while the spring is compressed further (N s/m, default 1800)
    pub bump_damping: f64,
    /// the damper while it extends (N s/m, default 3000)
    pub rebound_damping: f64,
    /// the wheel's moment of inertia about its axle (kg m², default 2)
    pub inertia: f64,
    /// how much of the steering angle it takes: 1 a steered wheel, 0 a fixed one (default 0)
    pub steer: f64,
    /// the engine drives it (default false)
    pub driven: bool,
    /// the brake's torque at full pedal (N m, default 0)
    pub brake: f64,
    /// the handbrake's torque (N m, default 0)
    pub handbrake: f64,
    /// its tyre
    pub tyre: Tyre,
}

impl Default for WheelParams {
    fn default() -> WheelParams {
        WheelParams {
            position: Vec3::ZERO,
            direction: Vec3::new(0.0, -1.0, 0.0),
            travel: 0.15,
            radius: 0.41,
            width: 0.12,
            stiffness: 42_000.0,
            preload: 0.0,
            bump_damping: 1800.0,
            rebound_damping: 3000.0,
            inertia: 2.0,
            steer: 0.0,
            driven: false,
            brake: 0.0,
            handbrake: 0.0,
            tyre: Tyre::default(),
        }
    }
}

impl WheelParams {
    /// the defaults at `position`
    pub fn at(position: Vec3) -> WheelParams {
        WheelParams { position, ..WheelParams::default() }
    }
}

/// The engine: a torque curve and an automatic clutch.  With throttle the clutch slips below `launch_rpm` (the
/// engine holds that speed and gives its torque there: pulling away, also uphill); above it is closed.  Without
/// throttle it stays closed down to `idle_rpm` (the engine brakes with `braking` times its speed over the curve's
/// last speed) and opens below.  Above the curve's last point the engine gives nothing (a governor).
#[derive(Clone, Debug, PartialEq)]
pub struct Engine {
    /// (rpm, N m) at full throttle, rpm ascending; linear in between, the first torque below the first point,
    /// none above the last (default a four-cylinder of 1912: 112 N m at 1100 rpm, 16 kW at 1500 rpm, cut off
    /// at 1900)
    pub torque: Vec<(f64, f64)>,
    /// rpm (default 450)
    pub idle_rpm: f64,
    /// rpm (default 900)
    pub launch_rpm: f64,
    /// the engine's friction torque at the curve's last speed (N m, default 25)
    pub braking: f64,
}

impl Default for Engine {
    fn default() -> Engine {
        Engine {
            torque: vec![(450.0, 80.0), (800.0, 105.0), (1100.0, 112.0), (1500.0, 102.0), (1800.0, 85.0), (1900.0, 0.0)],
            idle_rpm: 450.0,
            launch_rpm: 900.0,
            braking: 25.0,
        }
    }
}

impl Engine {
    /// the torque at full throttle at `rpm` (N m)
    pub fn torque_at(&self, rpm: f64) -> f64 {
        let t = &self.torque;
        let (Some(first), Some(last)) = (t.first(), t.last()) else {
            return 0.0;
        };
        if !(rpm > first.0) {
            return first.1;
        }
        if rpm > last.0 {
            return 0.0;
        }
        for k in 1..t.len() {
            let (a, b) = (t[k - 1], t[k]);
            if rpm <= b.0 {
                let span = b.0 - a.0;
                return if span > 0.0 { a.1 + (b.1 - a.1) * ((rpm - a.0) / span) } else { b.1 };
            }
        }
        last.1
    }

    /// the speed of the curve's last point (rpm)
    pub fn max_rpm(&self) -> f64 {
        self.torque.last().map_or(0.0, |p| p.0)
    }
}

/// gears, final drive and the losses on the way to the driven wheels
#[derive(Clone, Debug, PartialEq)]
pub struct Gearbox {
    /// the forward ratios, first gear first (default 3.2, 1.8, 1.0: three gears of 1912)
    pub forward: Vec<f64>,
    /// the reverse ratio, a positive number (default 3.8)
    pub reverse: f64,
    /// the final drive (default 3.4)
    pub final_drive: f64,
    /// the part of the engine's torque that reaches the wheels (default 0.85)
    pub efficiency: f64,
}

impl Default for Gearbox {
    fn default() -> Gearbox {
        Gearbox { forward: vec![3.2, 1.8, 1.0], reverse: 3.8, final_drive: 3.4, efficiency: 0.85 }
    }
}

/// what [`crate::Simulation::add_vehicle`] makes a vehicle from
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleParams {
    /// 1 to [`MAX_WHEELS`] wheels
    pub wheels: Vec<WheelParams>,
    /// the engine
    pub engine: Engine,
    /// the gears
    pub gearbox: Gearbox,
    /// the steering angle at full lock (rad, default 35°)
    pub max_steer: f64,
    /// 1: Ackermann geometry (every steered wheel points at the turning centre on the line of the fixed wheels'
    /// axles), 0: all steered wheels at the same angle (default 1)
    pub ackermann: f64,
    /// air drag: ½ ρ c_w A (N per (m/s)², default 1.35: c_w 0.9 on 2.5 m² at 1.2 kg/m³)
    pub drag: f64,
    /// the rolling resistance coefficient (default 0.02: narrow tyres on a rough road)
    pub rolling_resistance: f64,
    /// how the wheels find the ground (default [`WheelCast::Cylinder`])
    pub cast: WheelCast,
    /// the layers the wheels touch (default all; leave the figures' layer out)
    pub mask: u32,
}

impl Default for VehicleParams {
    fn default() -> VehicleParams {
        VehicleParams {
            wheels: Vec::new(),
            engine: Engine::default(),
            gearbox: Gearbox::default(),
            max_steer: 35.0 * core::f64::consts::PI / 180.0,
            ackermann: 1.0,
            drag: 1.35,
            rolling_resistance: 0.02,
            cast: WheelCast::Cylinder,
            mask: u32::MAX,
        }
    }
}

/// what the driver does, for the next steps ([`crate::Simulation::set_vehicle_input`])
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct VehicleInput {
    /// 0 to 1
    pub throttle: f64,
    /// 0 to 1
    pub brake: f64,
    /// −1 (full right) to 1 (full left)
    pub steer: f64,
    /// −1 reverse, 0 neutral, 1 to the number of forward gears
    pub gear: i32,
    /// 0 to 1
    pub handbrake: f64,
}

/// why [`crate::Simulation::add_vehicle`] refused a vehicle
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleError {
    /// the chassis is not a body of the simulation
    DeadBody,
    /// the chassis is not dynamic
    NotDynamic,
    /// the chassis drives another vehicle already
    Taken,
    /// no wheels or more than [`MAX_WHEELS`]
    Wheels,
    /// a parameter is not finite
    NotFinite,
    /// a parameter is out of its range (a size or a mass not positive, a peak not in its range, the engine's
    /// curve not ascending, a ratio not positive, ...)
    Range,
}

/// a wheel after a step: for drawing, sounds and skid marks
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelState {
    /// it touched the ground in the step
    pub contact: bool,
    /// the body under it
    pub body: Option<BodyId>,
    /// the triangle under it on a mesh, else [`crate::NO_TRIANGLE`]
    pub triangle: u32,
    /// the contact point (world, at the step's start)
    pub point: Vec3,
    /// the contact normal (world, unit)
    pub normal: Vec3,
    /// how far the spring is compressed at the step's end (m; 0 at full extension, `travel` at the bump stop)
    pub compression: f64,
    /// the force of spring and bump stop along the normal in the last substep (N)
    pub load: f64,
    /// rad/s, positive rolling forward
    pub spin: f64,
    /// the wheel's turn about its axle for drawing (rad, 0 to 2π; [`Vehicle::wheel_iso`])
    pub angle: f64,
    /// its steering angle (rad, positive to the left)
    pub steer: f64,
    /// the slip ratio at the step's end: (surface speed − ground speed) / the larger of them (positive: spinning)
    pub slip_ratio: f64,
    /// the slip angle at the step's end (rad, positive: the patch slides to the left)
    pub slip_angle: f64,
    /// the tyre's force on the chassis forward in the last substep (N)
    pub longitudinal: f64,
    /// sideways, positive to the left (N)
    pub lateral: f64,
    /// how fast the contact patch slides over the ground at the step's end (m/s: skid marks, squeal)
    pub slip_speed: f64,
}

impl Default for WheelState {
    fn default() -> WheelState {
        WheelState {
            contact: false,
            body: None,
            triangle: NO_TRIANGLE,
            point: Vec3::ZERO,
            normal: Vec3::ZERO,
            compression: 0.0,
            load: 0.0,
            spin: 0.0,
            angle: 0.0,
            steer: 0.0,
            slip_ratio: 0.0,
            slip_angle: 0.0,
            longitudinal: 0.0,
            lateral: 0.0,
            slip_speed: 0.0,
        }
    }
}

/// A vehicle: its parameters, the driver's input, the wheels after the last step.  Read it through
/// [`crate::Simulation::vehicle`].
#[derive(Clone, Debug)]
pub struct Vehicle {
    chassis: BodyId,
    params: VehicleParams,
    input: VehicleInput,
    wheels: Vec<WheelState>,
    /// the impulses of the last substep per wheel, as forces: spring, bump stop, tyre lengthwise, sideways (N),
    /// brake (N m)
    warm: Vec<[f64; 5]>,
    /// the cast shape of each wheel (None: a ray)
    shapes: Vec<Option<Shape>>,
    /// tan(angle_peak) of each wheel
    tan_peak: Vec<f64>,
    /// the line of the fixed wheels' axles (chassis z), the centre of Ackermann's turning circle lies on it
    axle_z: f64,
    driven: usize,
    rpm: f64,
    speed: f64,
}

fn fin(x: f64) -> bool {
    x.is_finite()
}

impl Vehicle {
    /// a vehicle from checked parameters
    pub(crate) fn new(chassis: BodyId, mut params: VehicleParams) -> Result<Vehicle, VehicleError> {
        let n = params.wheels.len();
        if n == 0 || n > MAX_WHEELS {
            return Err(VehicleError::Wheels);
        }
        let p = &params;
        let mut finite = fin(p.max_steer) && fin(p.ackermann) && fin(p.drag) && fin(p.rolling_resistance);
        finite &= fin(p.engine.idle_rpm) && fin(p.engine.launch_rpm) && fin(p.engine.braking);
        finite &= p.engine.torque.iter().all(|t| fin(t.0) && fin(t.1));
        finite &= p.gearbox.forward.iter().all(|g| fin(*g)) && fin(p.gearbox.reverse) && fin(p.gearbox.final_drive) && fin(p.gearbox.efficiency);
        for w in &p.wheels {
            finite &= w.position.is_finite() && w.direction.is_finite();
            finite &= [w.travel, w.radius, w.width, w.stiffness, w.preload, w.bump_damping, w.rebound_damping, w.inertia, w.steer, w.brake, w.handbrake].iter().all(|x| fin(*x));
            let t = &w.tyre;
            finite &= [t.friction, t.lateral, t.slip_peak, t.angle_peak, t.slide].iter().all(|x| fin(*x));
        }
        if !finite {
            return Err(VehicleError::NotFinite);
        }
        let half_pi = 0.5 * core::f64::consts::PI;
        let mut ok = p.max_steer >= 0.0 && p.max_steer < half_pi && (0.0..=1.0).contains(&p.ackermann) && p.drag >= 0.0 && p.rolling_resistance >= 0.0;
        ok &= p.engine.idle_rpm >= 0.0 && p.engine.launch_rpm >= p.engine.idle_rpm && p.engine.braking >= 0.0;
        ok &= p.engine.torque.windows(2).all(|w| w[0].0 < w[1].0) && p.engine.torque.iter().all(|t| t.0 >= 0.0 && t.1 >= 0.0);
        ok &= p.gearbox.forward.iter().all(|g| *g > 0.0) && p.gearbox.reverse > 0.0 && p.gearbox.final_drive > 0.0;
        ok &= p.gearbox.efficiency > 0.0 && p.gearbox.efficiency <= 1.0 && p.gearbox.forward.len() < i32::MAX as usize;
        for w in &p.wheels {
            ok &= w.direction.length_sq() > 0.0 && w.travel >= 0.0 && w.radius > 0.0 && w.width >= 0.0;
            ok &= w.stiffness >= 0.0 && w.preload >= 0.0 && w.bump_damping >= 0.0 && w.rebound_damping >= 0.0 && w.inertia > 0.0;
            ok &= w.brake >= 0.0 && w.handbrake >= 0.0 && (p.cast != WheelCast::Cylinder || w.width > 0.0);
            let t = &w.tyre;
            ok &= t.friction >= 0.0 && t.lateral >= 0.0 && t.slip_peak > 0.0 && t.angle_peak > 0.0 && t.angle_peak < half_pi && (0.0..=1.0).contains(&t.slide);
        }
        if !ok {
            return Err(VehicleError::Range);
        }
        for w in &mut params.wheels {
            w.direction = w.direction.normalize_or_zero();
        }
        let mut shapes: Vec<Option<Shape>> = Vec::with_capacity(n);
        for w in &params.wheels {
            shapes.push(match params.cast {
                WheelCast::Ray => None,
                WheelCast::Sphere => Some(Shape::sphere(w.radius)),
                WheelCast::Cylinder => Some(cylinder(w.radius, w.width).ok_or(VehicleError::Range)?),
            });
        }
        let tan_peak = params
            .wheels
            .iter()
            .map(|w| {
                let (s, c) = sincos(w.tyre.angle_peak);
                s / c
            })
            .collect();
        // the fixed wheels' axle line: the mean of their z (of all, when every wheel steers)
        let fixed: Vec<f64> = params.wheels.iter().filter(|w| w.steer == 0.0).map(|w| w.position.z).collect();
        let zs: Vec<f64> = if fixed.is_empty() { params.wheels.iter().map(|w| w.position.z).collect() } else { fixed };
        let axle_z = zs.iter().sum::<f64>() / zs.len() as f64;
        let driven = params.wheels.iter().filter(|w| w.driven).count();
        let idle = params.engine.idle_rpm;
        Ok(Vehicle {
            chassis,
            params,
            input: VehicleInput::default(),
            wheels: vec![WheelState::default(); n],
            warm: vec![[0.0; 5]; n],
            shapes,
            tan_peak,
            axle_z,
            driven,
            rpm: idle,
            speed: 0.0,
        })
    }

    /// the body it drives
    pub fn chassis(&self) -> BodyId {
        self.chassis
    }

    /// its parameters
    pub fn params(&self) -> &VehicleParams {
        &self.params
    }

    /// the driver's input it steps with
    pub fn input(&self) -> &VehicleInput {
        &self.input
    }

    /// the wheels after the last step, in the order of the parameters
    pub fn wheels(&self) -> &[WheelState] {
        &self.wheels
    }

    /// the chassis' speed along its forward axis (−Z) at the last step's end (m/s, negative backwards)
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// the engine's speed in the last substep (rpm: the idle speed when the clutch is open, the launch speed while it
    /// slips; in neutral it revs with the throttle)
    pub fn rpm(&self) -> f64 {
        self.rpm
    }

    /// the gear (−1 reverse, 0 neutral)
    pub fn gear(&self) -> i32 {
        self.input.gear
    }

    /// wheel `k`'s placement for drawing, given the chassis' (axle along X, turned by its steering angle and its
    /// roll about the axle, the hub where the spring holds it)
    pub fn wheel_iso(&self, k: usize, chassis: &Iso) -> Option<Iso> {
        let w = self.params.wheels.get(k)?;
        let s = self.wheels.get(k)?;
        let c = clamp(s.compression, 0.0, w.travel);
        let hub = w.position + w.direction * (w.travel - c);
        let rot = Quat::from_axis_angle(-w.direction, s.steer).mul(Quat::from_axis_angle(Vec3::X, -s.angle));
        Some(chassis.mul(&Iso::new(hub, rot)))
    }

    /// the box around everything its wheels reach, given the chassis' placement
    pub(crate) fn wheels_box(&self, chassis: &Iso) -> Aabb {
        let mut b = Aabb::EMPTY;
        for w in &self.params.wheels {
            let r = Vec3::splat(w.radius + w.width);
            for hub in [w.position, w.position + w.direction * w.travel] {
                let p = chassis.transform_point(hub);
                b = b.add_point(p - r).add_point(p + r);
            }
        }
        b
    }

    /// the input, made sane: numbers in their ranges, NaN as 0, the gear one that exists
    pub(crate) fn set_input(&mut self, input: VehicleInput) -> bool {
        let unit = |x: f64| if x.is_finite() { clamp(x, 0.0, 1.0) } else { 0.0 };
        let top = self.params.gearbox.forward.len() as i32;
        let input = VehicleInput {
            throttle: unit(input.throttle),
            brake: unit(input.brake),
            steer: if input.steer.is_finite() { clamp(input.steer, -1.0, 1.0) } else { 0.0 },
            gear: input.gear.clamp(-1, top),
            handbrake: unit(input.handbrake),
        };
        let changed = input != self.input;
        self.input = input;
        changed
    }

    /// the overall ratio of the gear engaged, signed (0: neutral)
    fn ratio(&self) -> f64 {
        let g = &self.params.gearbox;
        let r = match self.input.gear {
            0 => 0.0,
            k if k < 0 => -g.reverse,
            k => g.forward.get(k as usize - 1).copied().unwrap_or(0.0),
        };
        r * g.final_drive
    }

    /// the steering angle of wheel `w` for the input (Ackermann: its axis through the turning centre on the fixed
    /// axle's line)
    fn steer_angle(&self, w: &WheelParams) -> f64 {
        let d = w.steer * self.input.steer * self.params.max_steer;
        if d == 0.0 {
            return 0.0;
        }
        let l = self.axle_z - w.position.z;
        let a = self.params.ackermann;
        if !(l > 0.0) || a == 0.0 {
            return d;
        }
        let (s, c) = sincos(d);
        let ack = atan2(l * s, l * c + w.position.x * s);
        (1.0 - a) * d + a * ack
    }

    /// the step's start: every wheel's cast and its constraint data.  `pred(slot, body)` says what a wheel may touch;
    /// `ground(slot)` gives the body's solver index (or NONE), centre of mass, friction and whether it is a sleeping
    /// dynamic body (it wakes for the next step) -> the vehicle's data for the step, the slots to wake
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn begin(
        &self,
        slot: usize,
        sb: u32,
        iso: &Iso,
        center: Vec3,
        world: &World,
        pred: impl Fn(u32, &Body) -> bool,
        ground: impl Fn(u32) -> (u32, Vec3, f64, bool),
        bodies: &[SBody],
        h: f64,
    ) -> (VehicleRt, Vec<u32>) {
        let mut wake: Vec<u32> = Vec::new();
        let mut wheels: Vec<WheelRt> = Vec::with_capacity(self.wheels.len());
        let chassis = &bodies[sb as usize];
        let inp = &self.input;
        for (k, w) in self.params.wheels.iter().enumerate() {
            let state = &self.wheels[k];
            let steer = self.steer_angle(w);
            let up_local = -w.direction;
            let wheel_rot = iso.rot.mul(Quat::from_axis_angle(up_local, steer));
            let d = iso.rot.rotate(w.direction);
            let extra = w.radius;
            let start = iso.transform_point(w.position - w.direction * extra);
            let mut rt = WheelRt {
                contact: false,
                body: None,
                triangle: NO_TRIANGLE,
                point: Vec3::ZERO,
                sa: NONE,
                n: Vec3::ZERO,
                un: 1.0,
                ra: Vec3::ZERO,
                rb: Vec3::ZERO,
                ta: Vec3::ZERO,
                tb: Vec3::ZERO,
                base: 0.0,
                c0: 0.0,
                f0: Vec3::ZERO,
                s0: Vec3::ZERO,
                mass_n: 0.0,
                inv_f: 0.0,
                inv_s: 0.0,
                travel: w.travel,
                radius: w.radius,
                inv_inertia: 1.0 / w.inertia,
                stiffness: w.stiffness,
                preload: w.preload,
                bump_damping: w.bump_damping,
                rebound_damping: w.rebound_damping,
                mu_x: 0.0,
                mu_y: 0.0,
                slip_peak: w.tyre.slip_peak,
                tan_peak: self.tan_peak[k],
                slide: w.tyre.slide,
                brake: inp.brake * w.brake + inp.handbrake * w.handbrake,
                rolling: self.params.rolling_resistance * w.radius,
                driven: w.driven,
                steer,
                spin: state.spin,
                angle: state.angle,
                acc: [0.0; 5],
                drive_dw: 0.0,
            };
            // where the wheel touches: (slot, body, way of the hub from the bump stop, point, normal, triangle)
            let hit = match &self.shapes[k] {
                None => world.ray_cast_where(start, d, extra + w.travel + w.radius, &pred).map(|(id, h)| (id, h.t - w.radius - extra, h.point, h.normal, h.triangle)),
                Some(shape) => world
                    .cast_where(shape, &Iso::new(start, wheel_rot), d * (extra + w.travel), &pred)
                    .map(|(id, h)| (id, h.fraction * (extra + w.travel) - extra, h.point, h.normal, h.triangle)),
            };
            if let Some((id, s, point, n, tri)) = hit {
                let un = -d.dot(n);
                if un >= MIN_UP {
                    let (gs, gc, friction, asleep) = ground(id.index());
                    if asleep {
                        wake.push(id.index());
                    }
                    let attach = iso.transform_point(w.position);
                    // the patch: where the suspension's line meets the contact plane.  Spring, bump stop and tyre act
                    // there, on the line their compression is measured along (at the cast's own point, half a tyre's
                    // width aside, the spring's lever and its compression disagree and the chassis rocks for ever)
                    let point = attach + d * ((point - attach).dot(n) / (-un));
                    let ta = point - gc;
                    let tb = attach - center;
                    let ground_body = solver::load(bodies, gs);
                    let fwd = wheel_rot.rotate(Vec3::new(0.0, 0.0, -1.0));
                    let f0 = (fwd - n * n.dot(fwd)).try_normalize().unwrap_or_else(|| n.any_perpendicular());
                    let s0 = n.cross(f0);
                    let rb = point - center;
                    let mass_n = solver::axis_mass(&ground_body, chassis, ta, rb, n);
                    let mf = solver::axis_mass(&ground_body, chassis, ta, rb, f0);
                    let ms = solver::axis_mass(&ground_body, chassis, ta, rb, s0);
                    let mu = w.tyre.friction * max(friction, 0.0);
                    rt.contact = mass_n > 0.0 && mf > 0.0 && ms > 0.0;
                    rt.body = Some(id);
                    rt.triangle = tri;
                    rt.point = point;
                    rt.sa = gs;
                    rt.n = n;
                    rt.un = un;
                    rt.ra = ta;
                    rt.rb = rb;
                    rt.ta = ta;
                    rt.tb = tb;
                    rt.base = -(tb - ta).dot(n);
                    rt.c0 = w.travel - s;
                    rt.f0 = f0;
                    rt.s0 = s0;
                    rt.mass_n = mass_n;
                    rt.inv_f = if mf > 0.0 { 1.0 / mf } else { 0.0 };
                    rt.inv_s = if ms > 0.0 { 1.0 / ms } else { 0.0 };
                    rt.mu_x = mu;
                    rt.mu_y = mu * w.tyre.lateral;
                    if rt.contact && state.contact {
                        let warm = &self.warm[k];
                        for (a, f) in rt.acc.iter_mut().zip(warm.iter()) {
                            *a = f * h;
                        }
                    }
                }
            }
            wheels.push(rt);
        }
        let rt = VehicleRt { slot, sb, wheels, rpm: self.rpm, engine_brake: 0.0, forward0: iso.rot.rotate(Vec3::new(0.0, 0.0, -1.0)) };
        (rt, wake)
    }

    /// the step's end: the wheels' states, the warm starts, speed and rpm -> whether the vehicle keeps its chassis
    /// awake (throttle in gear, wheels turning)
    pub(crate) fn finish(&mut self, rt: &VehicleRt, bodies: &[SBody], inv_h: f64) -> bool {
        let ch = &bodies[rt.sb as usize];
        let mut busy = self.input.throttle > 0.0 && self.input.gear != 0;
        for (k, w) in rt.wheels.iter().enumerate() {
            let st = &mut self.wheels[k];
            st.spin = w.spin;
            st.angle = w.angle;
            st.steer = w.steer;
            busy |= abs(w.spin) > 0.5;
            if !w.contact {
                *st = WheelState { spin: w.spin, angle: w.angle, steer: w.steer, ..WheelState::default() };
                self.warm[k] = [0.0; 5];
                continue;
            }
            let g = solver::load(bodies, w.sa);
            let s = (ch.dp - g.dp + ch.dq.rotate(w.tb) - g.dq.rotate(w.ta)).dot(w.n) + w.base;
            let (f, side) = w.directions(ch);
            let dv = solver::relative_velocity(&g, ch, w.ra, w.rb);
            let (vx, vy) = (dv.dot(f), dv.dot(side));
            let surface = w.spin * w.radius;
            let top = max(abs(vx), abs(surface));
            st.contact = true;
            st.body = w.body;
            st.triangle = w.triangle;
            st.point = w.point;
            st.normal = w.n;
            st.compression = w.c0 - s / w.un;
            st.load = (w.acc[0] + w.acc[1]) * inv_h;
            st.slip_ratio = if top > 1e-6 { (surface - vx) / top } else { 0.0 };
            st.slip_angle = if top > 1e-6 || abs(vy) > 1e-6 { atan2(vy, abs(vx)) } else { 0.0 };
            st.longitudinal = w.acc[2] * inv_h;
            st.lateral = w.acc[3] * inv_h;
            st.slip_speed = sqrt((vx - surface) * (vx - surface) + vy * vy);
            for (f, a) in self.warm[k].iter_mut().zip(w.acc.iter()) {
                *f = a * inv_h;
            }
        }
        self.rpm = rt.rpm;
        // the chassis' forward axis at the step's end: its rotation turned by the step's
        self.speed = ch.v.dot(ch.dq.rotate(rt.forward0));
        busy
    }

    /// the chassis fell asleep: the wheels stand still
    pub(crate) fn rest(&mut self) {
        for w in &mut self.wheels {
            w.spin = 0.0;
            w.slip_speed = 0.0;
        }
        self.speed = 0.0;
    }
}

/// a cylinder about X: two rings of `CYLINDER_SIDES` points, a corner straight down, one straight ahead
fn cylinder(radius: f64, width: f64) -> Option<Shape> {
    let mut pts: Vec<Vec3> = Vec::with_capacity(2 * CYLINDER_SIDES);
    for side in [-0.5 * width, 0.5 * width] {
        for k in 0..CYLINDER_SIDES {
            let (s, c) = sincos(TAU * k as f64 / CYLINDER_SIDES as f64);
            pts.push(Vec3::new(side, -radius * c, radius * s));
        }
    }
    ConvexHull::new(&pts).ok().map(Shape::hull)
}

/// the tyre's force at combined slip `s` over its peak force (σ (2 − σ) up to the peak, then a smooth step down
/// to `slide` over SLIDE_SPAN)
pub(crate) fn grip(s: f64, slide: f64) -> f64 {
    if s <= 1.0 {
        s * (2.0 - s)
    } else if s >= 1.0 + SLIDE_SPAN {
        slide
    } else {
        let t = (s - 1.0) / SLIDE_SPAN;
        1.0 - (1.0 - slide) * (t * t * (3.0 - 2.0 * t))
    }
}

/// The two frictions of a wheel lengthwise, solved together: the tyre's impulse `l` (on the chassis forward,
/// |l| <= lt) and the brake's `b` (on the wheel's spin, |b| <= lb), from the slip `u` (ground speed minus surface
/// speed) and spin `om` without them.  After them u' = u + (a + k r²) l − k r b and ω' = om − k r l + k b (a: the
/// chassis' inverse mass along the tyre, k: the wheel's inverse inertia).  Friction stops what it can: the
/// impulses minimise the energy ½ xᵀ A x + qᵀ x over the box (the interior minimum, else the best minimum of the
/// four edges) -> (l, b)
pub(crate) fn block(u: f64, om: f64, a: f64, k: f64, r: f64, lt: f64, lb: f64) -> (f64, f64) {
    let a11 = a + k * r * r;
    let a12 = -k * r;
    let a22 = k;
    let det = a11 * a22 - a12 * a12;
    if det > 0.0 {
        let l = (-a22 * u + a12 * om) / det;
        let b = (a12 * u - a11 * om) / det;
        if abs(l) <= lt && abs(b) <= lb {
            return (l, b);
        }
    }
    let energy = |l: f64, b: f64| 0.5 * (a11 * l * l + 2.0 * a12 * l * b + a22 * b * b) + u * l + om * b;
    let mut best = (0.0, 0.0);
    let mut low = f64::INFINITY;
    for l in [-lt, lt] {
        let b = if a22 > 0.0 { clamp(-(om + a12 * l) / a22, -lb, lb) } else { 0.0 };
        let e = energy(l, b);
        if e < low {
            low = e;
            best = (l, b);
        }
    }
    for b in [-lb, lb] {
        let l = if a11 > 0.0 { clamp(-(u + a12 * b) / a11, -lt, lt) } else { 0.0 };
        let e = energy(l, b);
        if e < low {
            low = e;
            best = (l, b);
        }
    }
    best
}

/// a wheel in one step
#[derive(Clone, Copy, Debug)]
pub(crate) struct WheelRt {
    contact: bool,
    body: Option<BodyId>,
    triangle: u32,
    point: Vec3,
    /// the body under it in the solver (NONE: does not move)
    sa: u32,
    n: Vec3,
    /// the suspension axis (up) against the normal: the cosine
    un: f64,
    /// the contact point relative to the ground's and the chassis' centres of mass (step start)
    ra: Vec3,
    rb: Vec3,
    /// followed through the substeps: the contact point on the ground, the hub's bump-stop point on the chassis
    ta: Vec3,
    tb: Vec3,
    base: f64,
    /// the compression at the step's start
    c0: f64,
    /// forward and left along the ground at the step's start (they turn with the chassis)
    f0: Vec3,
    s0: Vec3,
    mass_n: f64,
    inv_f: f64,
    inv_s: f64,
    travel: f64,
    radius: f64,
    inv_inertia: f64,
    stiffness: f64,
    preload: f64,
    bump_damping: f64,
    rebound_damping: f64,
    mu_x: f64,
    mu_y: f64,
    slip_peak: f64,
    tan_peak: f64,
    slide: f64,
    /// brake and handbrake (N m)
    brake: f64,
    /// rolling resistance x radius: the torque per newton of load (m)
    rolling: f64,
    driven: bool,
    steer: f64,
    spin: f64,
    angle: f64,
    /// the impulses of this substep: spring, bump stop, tyre lengthwise, sideways, brake
    acc: [f64; 5],
    /// what the engine added to the spin in this substep (rad/s)
    drive_dw: f64,
}

impl WheelRt {
    /// forward and left along the ground now: the step's start turned with the chassis, back into the plane
    fn directions(&self, ch: &SBody) -> (Vec3, Vec3) {
        let n = self.n;
        let f = ch.dq.rotate(self.f0);
        let f = (f - n * n.dot(f)).try_normalize().unwrap_or(self.f0);
        (f, n.cross(f))
    }
}

/// a vehicle in one step
#[derive(Clone, Debug)]
pub(crate) struct VehicleRt {
    /// its slot among the simulation's vehicles
    pub(crate) slot: usize,
    /// the chassis' solver index
    sb: u32,
    wheels: Vec<WheelRt>,
    rpm: f64,
    /// the engine's friction on each driven wheel in this substep (N m; throttle off, clutch closed)
    engine_brake: f64,
    /// the chassis' forward axis at the step's start
    forward0: Vec3,
}

impl VehicleRt {
    /// the substep's start, after the velocities: air drag on the chassis, the engine's torque on the driven wheels
    pub(crate) fn drive(&mut self, v: &Vehicle, bodies: &mut [SBody], h: f64) {
        let p = &v.params;
        let ch = &mut bodies[self.sb as usize];
        let vel = ch.v;
        let k = min(p.drag * vel.length() * ch.inv_mass * h, 1.0);
        ch.v = vel - vel * k;
        self.engine_brake = 0.0;
        for w in &mut self.wheels {
            w.drive_dw = 0.0;
        }
        let ratio = v.ratio();
        let e = &p.engine;
        let throttle = v.input.throttle;
        if ratio == 0.0 || v.driven == 0 {
            self.rpm = e.idle_rpm + throttle * max(e.max_rpm() - e.idle_rpm, 0.0);
            return;
        }
        let nd = v.driven as f64;
        let mean = self.wheels.iter().filter(|w| w.driven).map(|w| w.spin).sum::<f64>() / nd;
        let rpm = mean * ratio * RPM;
        if throttle > 0.0 {
            let rpm = max(rpm, e.launch_rpm);
            let per = e.torque_at(rpm) * throttle * ratio * p.gearbox.efficiency / nd;
            for w in self.wheels.iter_mut().filter(|w| w.driven) {
                w.drive_dw = per * h * w.inv_inertia;
                w.spin += w.drive_dw;
            }
            self.rpm = rpm;
        } else if rpm > e.idle_rpm {
            let top = e.max_rpm();
            let at = if top > 0.0 { min(rpm / top, 1.0) } else { 1.0 };
            self.engine_brake = e.braking * at * abs(ratio) / nd;
            self.rpm = rpm;
        } else {
            self.rpm = e.idle_rpm;
        }
    }

    /// the impulses of the last substep again
    pub(crate) fn warm_start(&mut self, bodies: &mut [SBody]) {
        for w in &mut self.wheels {
            if !w.contact {
                continue;
            }
            let (g, ch) = solver::pair(bodies, w.sa, self.sb);
            let (f, side) = w.directions(ch);
            for a in &mut w.acc[2..] {
                *a *= FRICTION_WARM;
            }
            let imp = w.n * (w.acc[0] + w.acc[1]) + f * w.acc[2] + side * w.acc[3];
            solver::apply(g, ch, w.ra, w.rb, imp);
            w.spin += w.inv_inertia * (w.acc[4] - w.radius * w.acc[2]);
        }
    }

    /// one pass: with `use_bias` the springs and bump stops of all wheels, then their tyres; without (relax) the bump
    /// stops only.  All normal impulses first, then the friction (as within a contact manifold): per wheel, a tyre's
    /// friction took back the roll its own spring had just given the chassis, the other side's spring undid that roll
    /// a moment later, and the two tyres kept pushing against each other (a squeeze of half the load that ate the grip
    /// a car on a slope needs)
    pub(crate) fn solve(&mut self, bodies: &mut [SBody], soft: &Soft, h: f64, max_push: f64, use_bias: bool) {
        let inv_h = 1.0 / h;
        for w in &mut self.wheels {
            if !w.contact {
                continue;
            }
            let (g, ch) = solver::pair(bodies, w.sa, self.sb);
            let n = w.n;
            let s = (ch.dp - g.dp + ch.dq.rotate(w.tb) - g.dq.rotate(w.ta)).dot(n) + w.base;
            let c = w.c0 - s / w.un;
            if use_bias {
                // the spring and damper: along the normal its stiffness k / un² and damping d / un², its force
                // (preload + k x) / un, solved implicitly over the substep (with the accumulated impulse taken back)
                let vn = solver::relative_velocity(g, ch, w.ra, w.rb).dot(n);
                let total = if c > 0.0 {
                    let x = min(c, w.travel);
                    let damp = if vn < 0.0 { w.bump_damping } else { w.rebound_damping };
                    let inv_un2 = 1.0 / (w.un * w.un);
                    let xx = h * (h * w.stiffness + damp) * inv_un2 / w.mass_n;
                    let force = (w.preload + w.stiffness * x) / w.un;
                    let imp = (h * force - w.mass_n * xx * vn - w.acc[0]) / (1.0 + xx);
                    max(w.acc[0] + imp, 0.0)
                } else {
                    0.0
                };
                solver::apply(g, ch, w.ra, w.rb, n * (total - w.acc[0]));
                w.acc[0] = total;
            }
            // the bump stop: a rigid contact at the room left before it (speculative while there is room)
            let room = (w.travel - c) * w.un;
            let (bias, mass_scale, impulse_scale) = if room > 0.0 {
                (room * inv_h, 1.0, 0.0)
            } else if use_bias {
                (max(soft.bias_rate * room, -max_push), soft.mass_scale, soft.impulse_scale)
            } else {
                (0.0, 1.0, 0.0)
            };
            let vn = solver::relative_velocity(g, ch, w.ra, w.rb).dot(n);
            let imp = -w.mass_n * mass_scale * (vn + bias) - impulse_scale * w.acc[1];
            let total = max(w.acc[1] + imp, 0.0);
            solver::apply(g, ch, w.ra, w.rb, n * (total - w.acc[1]));
            w.acc[1] = total;
        }
        if !use_bias {
            return;
        }
        for w in &mut self.wheels {
            if !w.contact {
                // in the air the brake (and the engine's friction) stops the wheel
                let limit = (w.brake + if w.driven { self.engine_brake } else { 0.0 }) * h * w.inv_inertia;
                w.spin = if w.spin > limit {
                    w.spin - limit
                } else if w.spin < -limit {
                    w.spin + limit
                } else {
                    0.0
                };
                continue;
            }
            let (g, ch) = solver::pair(bodies, w.sa, self.sb);
            // the tyre: the slip without this wheel's own impulses of the substep
            let load = (w.acc[0] + w.acc[1]) * inv_h;
            let (f, side) = w.directions(ch);
            let dv = solver::relative_velocity(g, ch, w.ra, w.rb);
            let vx = dv.dot(f) - w.inv_f * w.acc[2];
            let vy = dv.dot(side) - w.inv_s * w.acc[3];
            let k = w.inv_inertia;
            let r = w.radius;
            let om = w.spin + k * (r * w.acc[2] - w.acc[4]);
            let u = vx - r * om;
            let brake = w.brake + w.rolling * load + if w.driven { self.engine_brake } else { 0.0 };
            // The tyre's force is the curve's at the slip it will have.  Within the substep the wheel's own torques move
            // its spin between the spin before the engine's push and the spin the brake alone would leave: the most the
            // tyre gives is the curve's largest value over that range (the peak, when the range crosses it).  At the
            // slip before the brake only, a wheel braked below its grip locked at walking pace: one substep's brake took
            // the slip from below the peak to beyond it, and the sliding force could not turn the wheel again.
            let stop = k * brake * h;
            let alone = if om > stop {
                om - stop
            } else if om < -stop {
                om + stop
            } else {
                0.0
            };
            let slip = |o: f64| {
                let speed = max(max(abs(vx), abs(r * o)), SLIP_EPS);
                ((r * o - vx) / speed / w.slip_peak, vy / speed / w.tan_peak)
            };
            let ends = [slip(om - w.drive_dw), slip(om), slip(alone)];
            let mut best = 0.0f64;
            let (mut lo, mut hi) = (f64::INFINITY, 0.0f64);
            let (mut sx, mut sy) = ends[1];
            for &(ex, ey) in &ends {
                let e = sqrt(ex * ex + ey * ey);
                best = max(best, grip(e, w.slide));
                lo = min(lo, e);
                hi = max(hi, e);
                if abs(ex) > abs(sx) {
                    (sx, sy) = (ex, ey);
                }
            }
            if (ends[0].0 < 0.0) != (ends[2].0 < 0.0) || (ends[0].0 < 0.0) != (ends[1].0 < 0.0) {
                // the lengthwise slip passes 0 on the way: the least combined slip is the sideways one
                lo = min(lo, abs(ends[1].1));
            }
            if lo < 1.0 && hi > 1.0 {
                best = 1.0;
            }
            let sigma = sqrt(sx * sx + sy * sy);
            let (fx, fy) = if sigma > 0.0 {
                let q = best * load / sigma;
                (w.mu_x * q * abs(sx), w.mu_y * q * abs(sy))
            } else {
                (0.0, 0.0)
            };
            let (lon, br) = block(u, om, w.inv_f, k, r, fx * h, brake * h);
            let limit = fy * h;
            let lat = clamp(-vy / w.inv_s, -limit, limit);
            solver::apply(g, ch, w.ra, w.rb, f * (lon - w.acc[2]) + side * (lat - w.acc[3]));
            w.spin = om - k * r * lon + k * br;
            w.acc[2] = lon;
            w.acc[3] = lat;
            w.acc[4] = br;
        }
    }

    /// after the positions: the wheels turn by their spin
    pub(crate) fn turn(&mut self, h: f64) {
        for w in &mut self.wheels {
            let a = w.angle + w.spin * h;
            w.angle = if (0.0..TAU).contains(&a) { a } else { a - TAU * floor(a / TAU) };
            if !(w.angle >= 0.0 && w.angle < TAU) {
                w.angle = 0.0;
            }
        }
    }
}

/// the largest integer not above x (for the wheel's angle; x finite)
fn floor(x: f64) -> f64 {
    let t = x as i64 as f64;
    if t > x { t - 1.0 } else { t }
}

/// the slot of a vehicle in a Simulation
#[derive(Clone, Debug)]
pub(crate) struct VSlot {
    pub(crate) generation: u32,
    pub(crate) v: Option<Vehicle>,
}
