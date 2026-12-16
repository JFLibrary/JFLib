// interact -- using things: what lies under the gaze within reach, the hint for the UI, the press as an event
// (docs/GAMECORE.md "Benutzen")
//
//   Usable (a component)   a shape in the entity's frame (its Pose: position and rotation, no scale; without a
//                          Pose in the world's frame): a sphere (a point is a small one) or a box; reach (metres from
//                          the Gaze's `from`), a prompt (a text id: the app draws the hint), an action id (what a
//                          press means to the app), enabled, priority, the body of its own collider (that does not
//                          hide it)
//   Gaze { view, from, distance }   the ray: from the camera's eye along its forward up to `distance`; reach is
//                          measured from `from` (the eye in first person, the figure's head in third person: the
//                          camera may be metres behind)
//   pick(world, gaze, blockers) -> Option<UseTarget>   every enabled Usable the ray enters (t: metres along the
//                          ray) within the gaze's distance and its own reach, not hidden by a body of the physics
//                          World that the ray hits more than SKIN before it (the filter's layers; the Usable's own
//                          body never hides it); of those the highest priority, then the nearest along the ray, then
//                          the lowest entity index: the same pick on every target
//   UseTarget              the entity, its Usable (prompt, action), where the ray enters it, the shape's centre in
//                          the world (where a hint goes), the distances; press() -> UseEvent { entity, action }
//
// Only + - * / and lib/physics' square root: the same bits everywhere.

use alloc::string::String;
use alloc::vec::Vec;

use crate::camera::View;
use crate::pose::Pose;
use crate::world::{Entity, World};
use physics::math::sqrt;
use physics::{BodyId, Filter, Quat, Vec3, World as PhysicsWorld};

/// reach unless set: 2 m
pub const DEFAULT_REACH: f64 = 2.0;

/// how far a gaze looks unless set: 50 m
pub const DEFAULT_GAZE: f64 = 50.0;

/// a body the ray hits up to this much (metres) before the shape does not hide it (the shape's own surface)
pub const SKIN: f64 = 1e-3;

/// the shape a Usable is used by, in the entity's frame
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UseShape {
    /// a ball (a point: a small radius)
    Sphere { center: Vec3, radius: f64 },
    /// a box along the entity's axes
    Box { center: Vec3, half: Vec3 },
}

/// a thing that can be used: a component
#[derive(Clone, Debug, PartialEq)]
pub struct Usable {
    pub shape: UseShape,
    /// metres from the gaze's `from` to where the ray enters the shape
    pub reach: f64,
    /// the text id of the hint ("Tür öffnen" or a key: the app draws it)
    pub prompt: String,
    /// what a press means (the app decides what it does)
    pub action: String,
    pub enabled: bool,
    /// the higher wins when the ray enters several
    pub priority: i32,
    /// its own collider in the physics World: never hides it
    pub body: Option<BodyId>,
}

impl Usable {
    /// a ball, enabled, reach DEFAULT_REACH, priority 0
    pub fn sphere(center: Vec3, radius: f64, prompt: &str, action: &str) -> Usable {
        Usable { shape: UseShape::Sphere { center, radius }, reach: DEFAULT_REACH, prompt: String::from(prompt), action: String::from(action), enabled: true, priority: 0, body: None }
    }

    /// a box, enabled, reach DEFAULT_REACH, priority 0
    pub fn boxed(center: Vec3, half: Vec3, prompt: &str, action: &str) -> Usable {
        Usable { shape: UseShape::Box { center, half }, reach: DEFAULT_REACH, prompt: String::from(prompt), action: String::from(action), enabled: true, priority: 0, body: None }
    }

    /// another reach (metres)
    pub fn with_reach(mut self, reach: f64) -> Usable {
        self.reach = reach;
        self
    }

    /// another priority (the higher wins)
    pub fn with_priority(mut self, priority: i32) -> Usable {
        self.priority = priority;
        self
    }

    /// its own collider: never hides it
    pub fn with_body(mut self, body: BodyId) -> Usable {
        self.body = Some(body);
        self
    }
}

/// where the gaze goes and where reach is measured from
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gaze {
    /// the ray: view.eye along view.forward (a unit vector)
    pub view: View,
    /// where reach is measured from
    pub from: Vec3,
    /// how far the ray goes
    pub distance: f64,
}

impl Gaze {
    /// first person: reach from the eye, DEFAULT_GAZE
    pub fn first_person(view: View) -> Gaze {
        Gaze { view, from: view.eye, distance: DEFAULT_GAZE }
    }

    /// third person: the camera's ray, reach from the figure's `from`
    pub fn third_person(view: View, from: Vec3) -> Gaze {
        Gaze { view, from, distance: DEFAULT_GAZE }
    }
}

/// what the gaze picked
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UseTarget<'a> {
    pub entity: Entity,
    pub usable: &'a Usable,
    /// where the ray enters the shape
    pub point: Vec3,
    /// metres along the ray
    pub t: f64,
    /// metres from the gaze's `from` to the point
    pub distance: f64,
    /// the shape's centre in the world: where a hint goes
    pub anchor: Vec3,
}

/// a press on a target
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UseEvent {
    pub entity: Entity,
    pub action: String,
}

impl UseTarget<'_> {
    /// the text id of the hint
    pub fn prompt(&self) -> &str {
        &self.usable.prompt
    }

    /// a press on it
    pub fn press(&self) -> UseEvent {
        UseEvent { entity: self.entity, action: self.usable.action.clone() }
    }
}

/// where the ray o + d t (d a unit vector) enters the ball, t >= 0 (0 when o is inside)
pub fn ray_sphere(o: Vec3, d: Vec3, c: Vec3, r: f64) -> Option<f64> {
    let oc = o - c;
    let b = oc.dot(d);
    let cc = oc.dot(oc) - r * r;
    if cc <= 0.0 {
        return Some(0.0);
    }
    if b >= 0.0 {
        return None;
    }
    let disc = b * b - cc;
    if disc < 0.0 {
        return None;
    }
    Some(-b - sqrt(disc))
}

/// where the ray o + d t enters the box (centre c, half extents h, turned by q), t >= 0 (0 when o is inside)
pub fn ray_box(o: Vec3, d: Vec3, c: Vec3, h: Vec3, q: Quat) -> Option<f64> {
    let lo = q.inverse_rotate(o - c);
    let ld = q.inverse_rotate(d);
    let (mut t0, mut t1) = (0.0f64, f64::INFINITY);
    for (p, v, e) in [(lo.x, ld.x, h.x), (lo.y, ld.y, h.y), (lo.z, ld.z, h.z)] {
        if v == 0.0 {
            if p < -e || p > e {
                return None;
            }
            continue;
        }
        let (mut a, mut b) = ((-e - p) / v, (e - p) / v);
        if a > b {
            core::mem::swap(&mut a, &mut b);
        }
        if a > t0 {
            t0 = a;
        }
        if b < t1 {
            t1 = b;
        }
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

/// the shape's centre in the world and where the ray enters it
fn enter(u: &Usable, pose: Option<&Pose>, gaze: &Gaze) -> Option<(f64, Vec3)> {
    let (pos, rot) = pose.map_or((Vec3::ZERO, Quat::IDENTITY), |p| (p.now.pos, p.now.rot));
    let (o, d) = (gaze.view.eye, gaze.view.forward);
    match u.shape {
        UseShape::Sphere { center, radius } => {
            let c = pos + rot.rotate(center);
            ray_sphere(o, d, c, radius).map(|t| (t, c))
        }
        UseShape::Box { center, half } => {
            let c = pos + rot.rotate(center);
            ray_box(o, d, c, half, rot).map(|t| (t, c))
        }
    }
}

/// what the gaze picks (see the module's comment); `blockers`: the physics World and the filter of the bodies that
/// hide things (exclude the figure's own capsule)
pub fn pick<'w>(world: &'w World, gaze: &Gaze, blockers: Option<(&PhysicsWorld, &Filter)>) -> Option<UseTarget<'w>> {
    let col = world.column::<Usable>()?;
    let poses = world.column::<Pose>();
    if !gaze.view.eye.is_finite() || !gaze.view.forward.is_finite() || !gaze.from.is_finite() {
        return None;
    }
    let mut cands: Vec<UseTarget<'w>> = Vec::new();
    for (e, u) in col.iter() {
        if !u.enabled {
            continue;
        }
        let Some((t, anchor)) = enter(u, poses.and_then(|p| p.get(e)), gaze) else { continue };
        if !(t <= gaze.distance) {
            continue;
        }
        let point = gaze.view.eye + gaze.view.forward * t;
        let distance = (point - gaze.from).length();
        if !(distance <= u.reach) {
            continue;
        }
        cands.push(UseTarget { entity: e, usable: u, point, t, distance, anchor });
    }
    cands.sort_by(|a, b| {
        b.usable.priority.cmp(&a.usable.priority).then(a.t.partial_cmp(&b.t).unwrap_or(core::cmp::Ordering::Equal)).then(a.entity.index().cmp(&b.entity.index()))
    });
    let mut hits = Vec::new();
    for c in cands {
        let Some((phys, filter)) = blockers else { return Some(c) };
        hits.clear();
        phys.ray_cast_all(gaze.view.eye, gaze.view.forward, c.t, filter, &mut hits);
        let hidden = hits.iter().any(|(id, h)| h.t < c.t - SKIN && Some(*id) != c.usable.body);
        if !hidden {
            return Some(c);
        }
    }
    None
}
