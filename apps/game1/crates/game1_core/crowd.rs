// crowd -- the figures as bodies of a physics world, so that they block each other (docs/GAME1.md, "Bewegung"): the
// map's world (a clone: its mesh is shared) and for every figure the controller's two capsules, standing and crouched;
// the one its state has is in LAYER_FIG, the other one (and both of a dead figure) in no layer, so no query sees it
//
//   Crowd       the world the figures move in: put(id, state) places a figure as its state says, remove, retain,
//               clear, set_map (another map: a new world, nobody in it), world(), body(id) (the figure's own capsule,
//               which its own step leaves out: Mover::step_among)
//   LAYER_*     the layers: the map's mesh (physics::World::add puts a body into layer 1), the figures
//   gap         how far apart two figures' capsules are (negative: inside each other)
//   free_spot   where a figure placed at an occupied spawn point stands instead: beside it
//
// Who uses it: the room on the server (sim.rs) moves its figures one after the other in id order, each against the
// others where they are at that moment (those before it where their step of this tick put them, those after it where
// they began the tick), so no two end a tick inside each other, and the order is a fixed rule, the same on every target.
// A client (round.rs, Follow) predicts its own figure against the others as its newest snapshot has them; its own
// figure is not in its world.  The controller treats a capsule like any other body: a figure stops at it and slides
// along it, and one that lands on a head is pushed off it (movement.rs).  Shots and shells never ask this world: they
// keep the map's and the lag compensation's capsules (sim.rs).

use alloc::collections::BTreeMap;
use alloc::sync::Arc;

use physics::{BodyId, CharacterState, Filter, Iso, Vec3, World};

use crate::map::Map;
use crate::movement::{MoveState, Mover};

/// the layer of the map's mesh (physics::World::add puts a body into layer 1; map.rs adds the mesh that way)
pub const LAYER_MAP: u32 = 1;
/// the layer of a figure's capsule
pub const LAYER_FIG: u32 = 2;

/// a figure's bodies: the standing and the crouched capsule, and the one in LAYER_FIG (None: dead, in no layer)
#[derive(Clone, Copy, Debug)]
struct Bodies {
    stand: BodyId,
    crouch: BodyId,
    active: Option<BodyId>,
}

/// the world the figures move in (see the module header)
#[derive(Clone)]
pub struct Crowd {
    world: World,
    map: Arc<Map>,
    mover: Mover,
    figs: BTreeMap<u16, Bodies>,
}

impl Crowd {
    /// the map's world with nobody in it; `mover` gives the capsules
    pub fn new(map: &Arc<Map>, mover: &Mover) -> Crowd {
        Crowd { world: map.world.clone(), map: map.clone(), mover: mover.clone(), figs: BTreeMap::new() }
    }

    /// another map: its world with nobody in it (the same map: nothing changes)
    pub fn set_map(&mut self, map: &Arc<Map>) {
        if !Arc::ptr_eq(&self.map, map) {
            *self = Crowd::new(map, &self.mover);
        }
    }

    /// the map and the figures' capsules (a step among them: Mover::step_among)
    pub fn world(&self) -> &World {
        &self.world
    }

    /// figure id's capsule in LAYER_FIG (None: not there, or dead)
    pub fn body(&self, id: u16) -> Option<BodyId> {
        self.figs.get(&id).and_then(|b| b.active)
    }

    /// nobody there, alive or dead
    pub fn is_empty(&self) -> bool {
        self.figs.is_empty()
    }

    /// figure id as its state says: its capsule (standing or crouched) at its feet; dead: in no layer
    pub fn put(&mut self, id: u16, s: &MoveState) {
        let b = match self.figs.get(&id) {
            Some(b) => *b,
            None => {
                let at = Iso::at(s.feet());
                let stand = self.world.add_with_layers(self.mover.shape(false), at, 0);
                let crouch = self.world.add_with_layers(self.mover.shape(true), at, 0);
                Bodies { stand, crouch, active: None }
            }
        };
        let (on, off) = if s.crouched() { (b.crouch, b.stand) } else { (b.stand, b.crouch) };
        let active = if s.dead() {
            self.world.set_layers(on, 0);
            self.world.set_layers(off, 0);
            None
        } else {
            let cs = CharacterState { crouched: s.crouched(), ..CharacterState::new(s.feet()) };
            self.world.set_iso(on, self.mover.ctrl.capsule_iso(&cs));
            self.world.set_layers(on, LAYER_FIG);
            self.world.set_layers(off, 0);
            Some(on)
        };
        self.figs.insert(id, Bodies { active, ..b });
    }

    /// figure id is gone
    pub fn remove(&mut self, id: u16) {
        if let Some(b) = self.figs.remove(&id) {
            self.world.remove(b.stand);
            self.world.remove(b.crouch);
        }
    }

    /// only the figures `keep` names stay
    pub fn retain(&mut self, mut keep: impl FnMut(u16) -> bool) {
        let gone: alloc::vec::Vec<u16> = self.figs.keys().copied().filter(|id| !keep(*id)).collect();
        for id in gone {
            self.remove(id);
        }
    }

    /// nobody
    pub fn clear(&mut self) {
        self.retain(|_| false);
    }
}

/// how far apart the capsules of two figures are (feet, crouched): the distance of their axes less two radii; negative:
/// they are inside each other by so much
pub fn gap(mover: &Mover, a: Vec3, a_crouched: bool, b: Vec3, b_crouched: bool) -> f64 {
    let r = mover.ctrl.params().radius;
    // (the axes: from a radius above the feet to a radius below the top)
    let (a0, a1) = (a.y + r, a.y + mover.height(a_crouched) - r);
    let (b0, b1) = (b.y + r, b.y + mover.height(b_crouched) - r);
    let dy = if a1 < b0 { b0 - a1 } else if b1 < a0 { a0 - b1 } else { 0.0 };
    let (dx, dz) = (a.x - b.x, a.z - b.z);
    physics::math::sqrt(dx * dx + dz * dz + dy * dy) - 2.0 * r
}

/// the gap a figure placed beside an occupied spawn point keeps from the others (m)
pub const SPOT_GAP: f64 = 0.1;
/// the rings around an occupied spawn point a free place is looked for on (m from it)
const RINGS: [f64; 3] = [1.0, 2.0, 3.0];
/// the directions on a ring (forward, right) along the spawn point's view: beside it first, then behind, then in front
const DIRS: [(f64, f64); 8] = {
    let s = core::f64::consts::FRAC_1_SQRT_2;
    [(0.0, 1.0), (0.0, -1.0), (-s, s), (-s, -s), (-1.0, 0.0), (s, s), (s, -s), (1.0, 0.0)]
};
/// how far above the feet the way from the spawn point to a place beside it is tried (m: over the floor's rounding)
const LIFT: f64 = 0.05;

/// where a figure placed at `at` (its feet; the spawn point looks along `yaw`) stands: there when no figure of `others`
/// (feet, crouched) comes within SPOT_GAP of its standing capsule; else the first place on rings of 1, 2 and 3 m around
/// it, in eight directions each, that keeps that gap, that a standing capsule reaches from `at` without meeting the map,
/// and that has ground under it at most a step lower; none of them: `at` (the controller then pushes the two apart)
pub fn free_spot(map: &Map, mover: &Mover, at: Vec3, yaw: f64, others: &[(Vec3, bool)]) -> Vec3 {
    let free = |p: Vec3| others.iter().all(|(o, c)| gap(mover, p, false, *o, *c) >= SPOT_GAP);
    if free(at) {
        return at;
    }
    let shape = mover.shape(false);
    let lift = Vec3::new(0.0, LIFT, 0.0);
    let from = Iso::at(at + lift + Vec3::new(0.0, 0.5 * mover.height(false), 0.0));
    let down = Vec3::new(0.0, -1.0, 0.0);
    let reach = LIFT + mover.ctrl.params().step_height;
    for r in RINGS {
        for (f, s) in DIRS {
            let way = game::camera::walk_dir(yaw, f, s) * r;
            let p = at + way;
            if !free(p) || map.world.cast(&shape, &from, way, &Filter::ALL).is_some() {
                continue;
            }
            if map.world.ray_cast(p + lift, down, reach, &Filter::ALL).is_some() {
                return p;
            }
        }
    }
    at
}
