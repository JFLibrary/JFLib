// world -- bodies (a shape, a placement, layers) in three dynamic AABB trees, and the queries over all of them
//
// A body starts in a tree of the bodies that stand still, with its exact box: meshes in one, the other
// shapes in another; it goes to the tree of the moving bodies when it is first moved (with a box 0.05 m
// larger, so small moves keep their leaf).  So the large box of a map never widens the nodes of the props
// and figures: rays and casts look at the map's mesh first, and its hit prunes the other trees
// (docs/PHYSICS.md, measurements).
//
// Results never depend on the shape of the tree: a first hit is the smallest (t, body, triangle), lists
// are sorted by body and triangle (rays by t first).  So a client that holds only some of the server's
// bodies gets the same answer from them, as long as the bodies have the same ids.
//
// A body the game moves tick by tick (a platform, a lift; set_moving) also knows where it was when the tick
// began: the character controller carries a figure that stood on it and pushes one it meets (character.rs).
// Queries see every body where it is now.  set_shape changes a body's shape in place; the world refuses no
// shape and no place, so a shape that grows into another body overlaps it (docs/PHYSICS.md).

use crate::gjk::CAST_SKIN;
use crate::math::{Aabb, Iso, Vec3, max};
use crate::query::{self, CastHit, Contact, PointHit, RayHit};
use crate::shape::Shape;
use crate::tree::DynamicTree;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cmp::Ordering;

/// a body of a [`World`]: an index and a generation (an id stays dead after remove, also when the index
/// is used again).  Ordered by index, then generation: the tie-break of the queries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BodyId {
    index: u32,
    generation: u32,
}

impl BodyId {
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

/// a body: what [`World::add`] took, readable through [`World::body`]
#[derive(Clone, Debug)]
pub struct Body {
    /// its shape
    pub shape: Shape,
    /// where it is (set with [`World::set_iso`])
    pub iso: Iso,
    /// the layers the body is in (bit mask); a query sees it when its filter's mask shares a bit
    pub layers: u32,
    /// free for the caller (an entity id)
    pub user: u64,
    leaf: u32,
    /// its tree: STILL_MESHES, STILL or MOVING
    tree: u8,
    /// where it was when the tick began, when it moves in this tick (set_moving)
    from: Option<Iso>,
}

const STILL_MESHES: u8 = 0;
const STILL: u8 = 1;
const MOVING: u8 = 2;

impl Body {
    /// has the body been moved since it was added (it is in the tree of the moving bodies)
    pub fn is_moving(&self) -> bool {
        self.tree == MOVING
    }

    /// where the body was when the tick began, when the game moves it in this tick ([`World::set_moving`]); None
    /// for a body that stands still or was put somewhere ([`World::set_iso`])
    pub fn moved_from(&self) -> Option<Iso> {
        self.from
    }
}

/// which bodies a query sees
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filter {
    /// bodies with `layers & mask != 0`
    pub mask: u32,
    /// one body to leave out (the query's own, e.g. a figure's capsule)
    pub exclude: Option<BodyId>,
}

impl Filter {
    /// every body
    pub const ALL: Filter = Filter { mask: u32::MAX, exclude: None };

    /// the bodies in one of the layers of `mask`
    pub const fn mask(mask: u32) -> Filter {
        Filter { mask, exclude: None }
    }

    /// the same without body `id`
    pub const fn excluding(self, id: BodyId) -> Filter {
        Filter { mask: self.mask, exclude: Some(id) }
    }

    #[inline]
    pub(crate) fn sees(&self, id: BodyId, layers: u32) -> bool {
        layers & self.mask != 0 && self.exclude != Some(id)
    }
}

impl Default for Filter {
    fn default() -> Filter {
        Filter::ALL
    }
}

#[derive(Clone)]
struct Slot {
    generation: u32,
    body: Option<Body>,
}

/// A set of bodies and the queries over them.  Bodies move with [`World::set_iso`]; nothing moves by itself
/// here (a [`crate::Simulation`] moves the bodies of its World).  A clone answers every query as the original.
#[derive(Clone)]
pub struct World {
    slots: Vec<Slot>,
    free: Vec<u32>,
    /// the meshes that never moved, the other bodies that never moved, the moving bodies
    trees: [DynamicTree; 3],
    margin: f64,
    count: usize,
    /// the slots of the bodies that move in this tick (set_moving), ascending
    moving: Vec<u32>,
}

impl Default for World {
    fn default() -> World {
        World::new()
    }
}

/// (t, body, triangle) ordering of first hits
#[inline]
pub(crate) fn earlier(t: f64, id: BodyId, tri: u32, bt: f64, bid: BodyId, btri: u32) -> bool {
    t < bt || (t == bt && (id < bid || (id == bid && tri < btri)))
}

impl World {
    /// an empty world; a moving body's box in the tree is 0.05 m larger than the body on every side
    pub fn new() -> World {
        World::with_margin(0.05)
    }

    /// an empty world with this margin around a moving body's box (a body that has never moved has none)
    pub fn with_margin(margin: f64) -> World {
        World { slots: Vec::new(), free: Vec::new(), trees: [DynamicTree::new(), DynamicTree::new(), DynamicTree::new()], margin: max(margin, 0.0), count: 0, moving: Vec::new() }
    }

    /// add a body in layer 1
    pub fn add(&mut self, shape: Shape, iso: Iso) -> BodyId {
        self.add_with_layers(shape, iso, 1)
    }

    /// add a body in `layers`
    pub fn add_with_layers(&mut self, shape: Shape, iso: Iso, layers: u32) -> BodyId {
        let aabb = shape.aabb(&iso);
        let index = match self.free.pop() {
            Some(i) => i,
            None => {
                self.slots.push(Slot { generation: 0, body: None });
                (self.slots.len() - 1) as u32
            }
        };
        let tree = if shape.is_convex() { STILL } else { STILL_MESHES };
        let leaf = self.trees[tree as usize].insert(aabb, index);
        let slot = &mut self.slots[index as usize];
        slot.body = Some(Body { shape, iso, layers, user: 0, leaf, tree, from: None });
        self.count += 1;
        BodyId { index, generation: slot.generation }
    }

    fn slot(&self, id: BodyId) -> Option<&Body> {
        let s = self.slots.get(id.index as usize)?;
        if s.generation != id.generation {
            return None;
        }
        s.body.as_ref()
    }

    fn slot_mut(&mut self, id: BodyId) -> Option<&mut Body> {
        let s = self.slots.get_mut(id.index as usize)?;
        if s.generation != id.generation {
            return None;
        }
        s.body.as_mut()
    }

    /// remove a body -> it, None when the id is dead
    pub fn remove(&mut self, id: BodyId) -> Option<Body> {
        let s = self.slots.get_mut(id.index as usize)?;
        if s.generation != id.generation || s.body.is_none() {
            return None;
        }
        let body = s.body.take()?;
        s.generation = s.generation.wrapping_add(1);
        self.trees[body.tree as usize].remove(body.leaf);
        if body.from.is_some() {
            self.stop(id.index);
        }
        self.free.push(id.index);
        self.count -= 1;
        Some(body)
    }

    /// the body, None when the id is dead
    pub fn body(&self, id: BodyId) -> Option<&Body> {
        self.slot(id)
    }

    /// move a body -> false when the id is dead.  The first move takes it to the tree of the moving bodies.  It is
    /// put there, not moved through the tick: a motion of [`World::set_moving`] ends.
    pub fn set_iso(&mut self, id: BodyId, iso: Iso) -> bool {
        let margin = self.margin;
        let index = id.index;
        let Some(b) = self.slot_mut(id) else {
            return false;
        };
        b.iso = iso;
        if b.from.take().is_some() {
            self.stop(index);
        }
        let Some(b) = self.slot_mut(id) else {
            return false;
        };
        let tight = b.shape.aabb(&iso);
        let (leaf, tree) = (b.leaf, b.tree);
        if tree != MOVING {
            self.trees[tree as usize].remove(leaf);
            let nl = self.trees[MOVING as usize].insert(tight.expanded(margin), index);
            if let Some(b) = self.slot_mut(id) {
                b.leaf = nl;
                b.tree = MOVING;
            }
        } else if !self.trees[MOVING as usize].aabb(leaf).contains(&tight) {
            self.trees[MOVING as usize].update(leaf, tight.expanded(margin));
        }
        true
    }

    /// a body the game moves itself, tick by tick (a platform, a lift, a tram, a door): it was at `from` when this tick
    /// began and is at `to` now -> false when the id is dead.  Queries see it at `to`.  A
    /// [`crate::CharacterController`] that stood on it at `from` is carried to where the body takes it (and turned
    /// with it), one it meets on its way is pushed ahead of it ([`crate::StepEvents`]).  Set it for every tick the
    /// body moves (a prediction that steps a tick again sets that tick's `from` and `to` again); `from == to`,
    /// [`World::set_iso`] and [`World::remove`] end the motion.
    pub fn set_moving(&mut self, id: BodyId, from: Iso, to: Iso) -> bool {
        if !self.set_iso(id, to) {
            return false;
        }
        if from != to {
            if let Some(b) = self.slot_mut(id) {
                b.from = Some(from);
            }
            if let Err(at) = self.moving.binary_search(&id.index) {
                self.moving.insert(at, id.index);
            }
        }
        true
    }

    /// the slot no longer moves in this tick
    fn stop(&mut self, index: u32) {
        if let Ok(at) = self.moving.binary_search(&index) {
            self.moving.remove(at);
        }
    }

    /// the bodies that move in this tick (set_moving), by id: id, body, where it was when the tick began
    pub(crate) fn moving_bodies(&self) -> impl Iterator<Item = (BodyId, &Body, Iso)> + '_ {
        self.moving.iter().filter_map(|&i| self.at(i)).filter_map(|(id, b)| b.from.map(|f| (id, b, f)))
    }

    /// whether a body moves in this tick
    pub(crate) fn has_moving(&self) -> bool {
        !self.moving.is_empty()
    }

    /// change a body's shape in place -> false when the id is dead.  Its id, placement, layers, user value and a
    /// motion of this tick stay.  The world refuses no shape, as [`World::set_iso`] refuses no place: a shape that
    /// grows into another body overlaps it, and the queries treat that as any overlap (a cast from there reports a
    /// hit only when it goes deeper, [`World::overlap`] and [`World::contacts`] report it, a
    /// [`crate::CharacterController`] next to it is pushed out at its next step).  To grow only where there is
    /// room, ask [`World::overlap`] with the new shape first (a figure's capsule: the controller stands up only
    /// with room).  A body that never moved keeps an exact box, in the tree of its kind (mesh or convex); a moving
    /// body's box grows when the shape needs more.
    pub fn set_shape(&mut self, id: BodyId, shape: Shape) -> bool {
        let margin = self.margin;
        let index = id.index;
        let Some(b) = self.slot_mut(id) else {
            return false;
        };
        let aabb = shape.aabb(&b.iso);
        let kind = if shape.is_convex() { STILL } else { STILL_MESHES };
        b.shape = shape;
        let (leaf, tree) = (b.leaf, b.tree);
        if tree == MOVING {
            if !self.trees[MOVING as usize].aabb(leaf).contains(&aabb) {
                self.trees[MOVING as usize].update(leaf, aabb.expanded(margin));
            }
        } else {
            self.trees[tree as usize].remove(leaf);
            let nl = self.trees[kind as usize].insert(aabb, index);
            if let Some(b) = self.slot_mut(id) {
                b.leaf = nl;
                b.tree = kind;
            }
        }
        true
    }

    /// (GAME2 engine wave 1) New heights for the samples `at` .. `at` + `size` ([x, z], row by row) of a body that is a
    /// height field ([`crate::TriMesh::from_heights`]) -> false, and nothing changed, when the id is dead, the body is none,
    /// the rectangle does not lie in it or a height is not finite.  In place: the work is the rectangle's, unless something
    /// else holds the same mesh (a clone of the World, a shared Shape), which then keeps the old one: the heights are
    /// copied once.  A body of a [`crate::Simulation`]: [`crate::Simulation::set_heights`]
    pub fn set_heights(&mut self, id: BodyId, at: [usize; 2], size: [usize; 2], heights: &[f32]) -> bool {
        let margin = self.margin;
        let Some(b) = self.slot_mut(id) else {
            return false;
        };
        let Shape::Mesh(m) = &mut b.shape else {
            return false;
        };
        // (refused before a shared one is copied)
        if m.heights().is_none_or(|g| !g.takes(at, size, heights)) {
            return false;
        }
        let old = m.aabb();
        if !Arc::make_mut(m).set_heights(at, size, heights) {
            return false;
        }
        if m.aabb() != old {
            let aabb = b.shape.aabb(&b.iso);
            let (leaf, tree) = (b.leaf, b.tree);
            if tree != MOVING {
                self.trees[tree as usize].update(leaf, aabb);
            } else if !self.trees[MOVING as usize].aabb(leaf).contains(&aabb) {
                self.trees[MOVING as usize].update(leaf, aabb.expanded(margin));
            }
        }
        true
    }

    /// make the body's box in the trees hold `bx` (with the margin), as a moving body: the simulation grows it
    /// by how far the body can move in a step, so two bodies that come towards each other find each other
    pub(crate) fn cover(&mut self, id: BodyId, bx: &Aabb) {
        let margin = self.margin;
        let index = id.index;
        let Some(b) = self.slot_mut(id) else {
            return;
        };
        let (leaf, tree) = (b.leaf, b.tree);
        if tree != MOVING {
            self.trees[tree as usize].remove(leaf);
            let nl = self.trees[MOVING as usize].insert(bx.expanded(margin), index);
            if let Some(b) = self.slot_mut(id) {
                b.leaf = nl;
                b.tree = MOVING;
            }
        } else if !self.trees[MOVING as usize].aabb(leaf).contains(bx) {
            self.trees[MOVING as usize].update(leaf, bx.expanded(margin));
        }
    }

    /// a body's layers -> false when the id is dead
    pub fn set_layers(&mut self, id: BodyId, layers: u32) -> bool {
        match self.slot_mut(id) {
            Some(b) => {
                b.layers = layers;
                true
            }
            None => false,
        }
    }

    /// a body's value for the caller -> false when the id is dead
    pub fn set_user(&mut self, id: BodyId, user: u64) -> bool {
        match self.slot_mut(id) {
            Some(b) => {
                b.user = user;
                true
            }
            None => false,
        }
    }

    /// the number of bodies
    pub fn len(&self) -> usize {
        self.count
    }

    /// no bodies
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// every body with its id, by index
    pub fn bodies(&self) -> impl Iterator<Item = (BodyId, &Body)> + '_ {
        self.slots.iter().enumerate().filter_map(|(i, s)| s.body.as_ref().map(|b| (BodyId { index: i as u32, generation: s.generation }, b)))
    }

    /// the broad phase (for tests and statistics): the trees of the meshes and of the other bodies that
    /// never moved, and the one of the moving bodies
    pub fn trees(&self) -> [&DynamicTree; 3] {
        [&self.trees[0], &self.trees[1], &self.trees[2]]
    }

    /// the leaves of the trees along a ray, the still meshes first; `f(item, tmax)` returns the new tmax
    fn ray_trees(&self, o: Vec3, d: Vec3, ext: Vec3, mut tmax: f64, mut f: impl FnMut(u32, f64) -> f64) {
        for tree in &self.trees {
            tmax = tree.ray(o, d, ext, tmax, &mut f);
        }
    }

    #[inline]
    fn id_of(&self, index: u32) -> BodyId {
        BodyId { index, generation: self.slots[index as usize].generation }
    }

    /// the live body in slot `index` with its id (for the simulation, which keeps its data by slot)
    #[inline]
    pub(crate) fn at(&self, index: u32) -> Option<(BodyId, &Body)> {
        let s = self.slots.get(index as usize)?;
        s.body.as_ref().map(|b| (BodyId { index, generation: s.generation }, b))
    }

    /// the slots whose box in the trees touches `bx`, in the order of the trees (the caller sorts)
    pub(crate) fn query_box(&self, bx: &Aabb, mut f: impl FnMut(u32)) {
        for tree in &self.trees {
            tree.query(bx, &mut f);
        }
    }

    /// the first hit of the ray on a body `pred` accepts (as [`World::ray_cast`]); `pred(slot, body)`
    pub(crate) fn ray_cast_where(&self, origin: Vec3, dir: Vec3, max_t: f64, pred: impl Fn(u32, &Body) -> bool) -> Option<(BodyId, RayHit)> {
        let mut best: Option<(BodyId, RayHit)> = None;
        self.ray_trees(origin, dir, Vec3::ZERO, max_t, |item, tmax| {
            let id = self.id_of(item);
            let Some(b) = self.slots[item as usize].body.as_ref() else {
                return tmax;
            };
            if !pred(item, b) {
                return tmax;
            }
            if let Some(h) = query::ray(&b.shape, &b.iso, origin, dir, tmax) {
                if best.as_ref().is_none_or(|(bid, bh)| earlier(h.t, id, h.triangle, bh.t, *bid, bh.triangle)) {
                    best = Some((id, h));
                    return h.t;
                }
            }
            tmax
        });
        best
    }

    /// the first body `pred` accepts that convex `shape`, moved from `iso` by `motion`, touches (as
    /// [`World::cast`]); `pred(slot, body)`
    pub(crate) fn cast_where(&self, shape: &Shape, iso: &Iso, motion: Vec3, pred: impl Fn(u32, &Body) -> bool) -> Option<(BodyId, CastHit)> {
        if !shape.is_convex() {
            return None;
        }
        let bx = shape.aabb(iso);
        let c = bx.center();
        let pad = CAST_SKIN + 1e-9 + 1e-12 * max(c.abs().max_elem(), bx.half_extents().max_elem());
        let ext = bx.half_extents() + Vec3::splat(pad);
        let mut best: Option<(BodyId, CastHit)> = None;
        self.ray_trees(c, motion, ext, 1.0, |item, tmax| {
            let id = self.id_of(item);
            let Some(b) = self.slots[item as usize].body.as_ref() else {
                return tmax;
            };
            if !pred(item, b) {
                return tmax;
            }
            if let Some(h) = query::cast(shape, iso, motion, &b.shape, &b.iso) {
                if best.as_ref().is_none_or(|(bid, bh)| earlier(h.fraction, id, h.triangle, bh.fraction, *bid, bh.triangle)) {
                    best = Some((id, h));
                    return h.fraction;
                }
            }
            tmax
        });
        best
    }

    // ------------------------------------------------------------ queries

    /// the first hit of the ray origin + dir * t, 0 <= t <= max_t
    pub fn ray_cast(&self, origin: Vec3, dir: Vec3, max_t: f64, filter: &Filter) -> Option<(BodyId, RayHit)> {
        self.ray_cast_where(origin, dir, max_t, |item, b| filter.sees(self.id_of(item), b.layers))
    }

    /// every hit of the ray (one per convex body, one per triangle of a mesh), appended to `out` sorted by
    /// t, body, triangle
    pub fn ray_cast_all(&self, origin: Vec3, dir: Vec3, max_t: f64, filter: &Filter, out: &mut Vec<(BodyId, RayHit)>) {
        let start = out.len();
        let mut hits: Vec<RayHit> = Vec::new();
        self.ray_trees(origin, dir, Vec3::ZERO, max_t, |item, tmax| {
            let id = self.id_of(item);
            if let Some(b) = self.slots[item as usize].body.as_ref() {
                if filter.sees(id, b.layers) {
                    hits.clear();
                    query::ray_all(&b.shape, &b.iso, origin, dir, max_t, &mut hits);
                    out.extend(hits.iter().map(|h| (id, *h)));
                }
            }
            tmax
        });
        out[start..].sort_unstable_by(|a, b| {
            a.1.t.partial_cmp(&b.1.t).unwrap_or(Ordering::Equal).then(a.0.cmp(&b.0)).then(a.1.triangle.cmp(&b.1.triangle))
        });
    }

    /// the first body convex `shape`, moved from `iso` by `motion`, touches (see [`query::cast`])
    pub fn cast(&self, shape: &Shape, iso: &Iso, motion: Vec3, filter: &Filter) -> Option<(BodyId, CastHit)> {
        self.cast_where(shape, iso, motion, |item, b| filter.sees(self.id_of(item), b.layers))
    }

    /// the candidates of a box query, by body
    fn candidates(&self, bx: &Aabb, filter: &Filter) -> Vec<u32> {
        let mut c: Vec<u32> = Vec::new();
        for tree in &self.trees {
            tree.query(bx, |item| {
                if let Some(b) = self.slots[item as usize].body.as_ref() {
                    if filter.sees(self.id_of(item), b.layers) {
                        c.push(item);
                    }
                }
            });
        }
        c.sort_unstable();
        c
    }

    /// the bodies convex `shape` at `iso` touches or overlaps, appended to `out` by id
    pub fn overlap(&self, shape: &Shape, iso: &Iso, filter: &Filter, out: &mut Vec<BodyId>) {
        if !shape.is_convex() {
            return;
        }
        for item in self.candidates(&shape.aabb(iso), filter) {
            let b = self.slots[item as usize].body.as_ref();
            if let Some(b) = b {
                if query::intersects(shape, iso, &b.shape, &b.iso) {
                    out.push(self.id_of(item));
                }
            }
        }
    }

    /// the contacts of convex `shape` at `iso` with every body (every triangle) within `margin`, appended
    /// to `out` by body and triangle: what pushes a figure out of the level
    pub fn contacts(&self, shape: &Shape, iso: &Iso, margin: f64, filter: &Filter, out: &mut Vec<(BodyId, Contact)>) {
        if !shape.is_convex() {
            return;
        }
        let mut cs: Vec<Contact> = Vec::new();
        for item in self.candidates(&shape.aabb(iso).expanded(max(margin, 0.0)), filter) {
            if let Some(b) = self.slots[item as usize].body.as_ref() {
                cs.clear();
                query::contacts(shape, iso, &b.shape, &b.iso, margin, &mut cs);
                let id = self.id_of(item);
                out.extend(cs.iter().map(|c| (id, *c)));
            }
        }
    }

    /// the nearest point of any body to `point` within `max_dist` (equal distance: the lower body, triangle)
    pub fn closest_point(&self, point: Vec3, max_dist: f64, filter: &Filter) -> Option<(BodyId, PointHit)> {
        let bx = if max_dist.is_finite() {
            Aabb::new(point - Vec3::splat(max_dist), point + Vec3::splat(max_dist))
        } else {
            Aabb::new(Vec3::splat(f64::NEG_INFINITY), Vec3::splat(f64::INFINITY))
        };
        let mut best: Option<(BodyId, PointHit)> = None;
        let mut limit = max_dist;
        for item in self.candidates(&bx, filter) {
            if let Some(b) = self.slots[item as usize].body.as_ref() {
                if let Some(h) = query::closest_point(&b.shape, &b.iso, point, limit) {
                    let id = self.id_of(item);
                    if best.as_ref().is_none_or(|(bid, bh)| earlier(h.distance, id, h.triangle, bh.distance, *bid, bh.triangle)) {
                        best = Some((id, h));
                        limit = h.distance;
                    }
                }
            }
        }
        best
    }
}
