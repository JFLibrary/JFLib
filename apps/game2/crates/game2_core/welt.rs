// welt -- the static world in the game's Simulation: the baked cells' collision (without the shop door's leaves, which
// the game moves itself), the workshop's furniture, the quarter's bounds; and a replica of the market around the workshop
// for the tests that run without the baked world
//
//   EBENE_*        the physics layers: the world, the door's leaves, the people, the car
//   Zellkoerper    the colliders of the cells the streamer shows: like lib/game's CellColliders, but a cell that reaches
//                  into one of the exception boxes (the door leaves of orte.jfs, a box in the house's frame turned with it;
//                  betroffen) goes in with bodies built again from its file's raw data without the triangles inside them
//                  (bodies_ohne: the baker's active edges kept); a cell without such triangles goes in as it was built
//   innen          the workshop's furniture as one static mesh (its triangles in the market's frame)
//   grenzen        four walls at the quarter's bounds (beyond them is nothing to stand on)
//   Nachbau        the replica: the square, the pavement in front of the south row, the shop's house with its door
//                  opening, steps, corridor and room, its neighbours' walls up to the lane beside the corner house, the
//                  lane, the workshop's furniture as boxes; the same places as orte.jfs and werkstatt.jfs, so the logic tests
//                  walk the same ways as in the baked world
//
// Deterministic: meshes are built from the same f32 in the same order; nothing here reads a clock.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use game::cellfile::{CellData, ColliderShape};
use game::cells::{Cell, CellBody, CellId};
use physics::{BodyId, Iso, MeshOptions, Quat, RigidBody, Shape, Simulation, TriMesh, Vec3};

use crate::orte::{Kasten, Orte};

/// the static world: cells, furniture, bounds
pub const EBENE_WELT: u32 = 1;
/// the shop door's leaves (kinematic)
pub const EBENE_TUER: u32 = 2;
/// the people on the market
pub const EBENE_LEUTE: u32 = 4;
/// the car's chassis
pub const EBENE_AUTO: u32 = 8;

/// does a box [min, max] of the town touch the box around one of the exception boxes
fn beruehrt(lo: Vec3, hi: Vec3, ohne: &[Kasten]) -> bool {
    ohne.iter().any(|k| {
        let (a, b) = k.welt();
        lo.x <= b.x && hi.x >= a.x && lo.y <= b.y && hi.y >= a.y && lo.z <= b.z && hi.z >= a.z
    })
}

/// does a cell (its meshes' box) reach into one of the exception boxes: then its collision is built again from its file's
/// raw data without them (bodies_ohne)
pub fn betroffen(cell: &Cell, ohne: &[Kasten]) -> bool {
    let (a, b) = cell.data.bounds();
    let o = Vec3::from(cell.data.origin());
    beruehrt(o + Vec3::from(a), o + Vec3::from(b), ohne)
}

/// (before wave 5, S31) the same from the box the pack lists for the cell (PackCell::bounds, relative to its origin): a cell
/// whose meshes left the CPU (Cell::release_meshes) has no box of its own any more
pub fn betroffen_kasten(origin: [f64; 3], lo: [f32; 3], hi: [f32; 3], ohne: &[Kasten]) -> bool {
    let o = Vec3::from(origin);
    lo[0] <= hi[0] && beruehrt(o + Vec3::from(lo), o + Vec3::from(hi), ohne)
}

/// a cell's static bodies from its file's data (CellData::decode, before Cell::build drops the colliders' raw data) without
/// the triangles whose three corners lie in one of the boxes (each in its own frame), the active edges as the baker computed them over
/// the whole scene -> the bodies and how many triangles went
pub fn bodies_ohne(data: &CellData, ohne: &[Kasten]) -> (Vec<CellBody>, usize) {
    let o = Vec3::from(data.origin());
    let mut out = Vec::new();
    let mut weg = 0usize;
    for c in &data.colliders {
        let rot = Quat::new(c.rot[0], c.rot[1], c.rot[2], c.rot[3]);
        let iso = Iso::new(o + Vec3::from(c.pos), rot);
        let shape = match &c.shape {
            ColliderShape::Mesh { positions, indices, flags } => {
                let welt = |k: u32| iso.transform_point(Vec3::from(positions[k as usize]));
                let (mut idx, mut fl) = (Vec::with_capacity(indices.len()), Vec::with_capacity(flags.len()));
                for (t, tri) in indices.chunks_exact(3).enumerate() {
                    let ecken = [welt(tri[0]), welt(tri[1]), welt(tri[2])];
                    if ohne.iter().any(|k| ecken.iter().all(|p| k.innen(*p, 0.0))) {
                        weg += 1;
                        continue;
                    }
                    idx.extend_from_slice(tri);
                    if let Some(f) = flags.get(t) {
                        fl.push(*f);
                    }
                }
                let opt = MeshOptions::default();
                let m = if fl.len() == idx.len() / 3 { TriMesh::with_edge_flags(positions, &idx, &fl, &opt) } else { TriMesh::with_options(positions, &idx, &opt) };
                match m {
                    Ok(m) => Shape::mesh(m),
                    Err(_) => continue,
                }
            }
            ColliderShape::Box { half } => Shape::cuboid(Vec3::from(*half)),
        };
        out.push(CellBody { shape, iso, layers: c.layers });
    }
    (out, weg)
}

/// the colliders of the shown cells
#[derive(Clone, Debug, Default)]
pub struct Zellkoerper {
    bodies: BTreeMap<CellId, Vec<BodyId>>,
    /// triangles taken out (the door's leaves), over all cells
    pub weg: usize,
}

impl Zellkoerper {
    pub fn neu() -> Zellkoerper {
        Zellkoerper::default()
    }

    /// a shown cell's colliders into the simulation (static, layer EBENE_WELT) -> how many bodies; a cell already in stays.
    /// `bodies`: the cell's own (Cell::bodies) or those of bodies_ohne
    pub fn zeigen(&mut self, id: CellId, bodies: &[CellBody], sim: &mut Simulation) -> usize {
        if self.bodies.contains_key(&id) {
            return 0;
        }
        let mut ids = Vec::new();
        for b in bodies {
            if let Ok(k) = sim.add(RigidBody::fixed(b.shape.clone(), b.iso).with_layers(EBENE_WELT, u32::MAX).with_user(id.key())) {
                ids.push(k);
            }
        }
        let n = ids.len();
        self.bodies.insert(id, ids);
        n
    }

    /// a cell's colliders out again
    pub fn verbergen(&mut self, id: CellId, sim: &mut Simulation) -> usize {
        let Some(ids) = self.bodies.remove(&id) else { return 0 };
        for k in &ids {
            sim.remove(*k);
        }
        ids.len()
    }

    pub fn zellen(&self) -> Vec<CellId> {
        self.bodies.keys().copied().collect()
    }

    pub fn hat(&self, id: CellId) -> bool {
        self.bodies.contains_key(&id)
    }
}

/// a static mesh body from triangles in the market's frame (the workshop's furniture) -> its id
pub fn statisch(sim: &mut Simulation, pos: &[[f32; 3]], idx: &[u32]) -> Option<BodyId> {
    let m = TriMesh::new(pos, idx).ok()?;
    sim.add(RigidBody::fixed(Shape::mesh(m), Iso::IDENTITY).with_layers(EBENE_WELT, u32::MAX)).ok()
}

/// a static box [min, max]
pub fn kiste(sim: &mut Simulation, lo: Vec3, hi: Vec3) -> Option<BodyId> {
    let half = (hi - lo) * 0.5;
    sim.add(RigidBody::fixed(Shape::cuboid(half), Iso::at((lo + hi) * 0.5)).with_layers(EBENE_WELT, u32::MAX)).ok()
}

/// walls at the quarter's bounds, 4 m high from 2 m under the pavement
pub fn grenzen(sim: &mut Simulation, o: &Orte) {
    grenzen_bei(sim, o.grenze);
}

/// (before wave 5, S22) the same walls around other bounds [x0, z0, x1, z1] (the whole town's: the window's game in a world
/// of every cell)
pub fn grenzen_bei(sim: &mut Simulation, grenze: [f64; 4]) {
    let [x0, z0, x1, z1] = grenze;
    let d = 1.0;
    let (y0, y1) = (-2.0, 4.0);
    kiste(sim, Vec3::new(x0 - d, y0, z0 - d), Vec3::new(x0, y1, z1 + d));
    kiste(sim, Vec3::new(x1, y0, z0 - d), Vec3::new(x1 + d, y1, z1 + d));
    kiste(sim, Vec3::new(x0, y0, z0 - d), Vec3::new(x1, y1, z0));
    kiste(sim, Vec3::new(x0, y0, z1), Vec3::new(x1, y1, z1 + d));
}

/// a box of the house's frame [x0, y0, z0, x1, y1, z1] into the simulation, turned with the house
pub fn haus_kiste(sim: &mut Simulation, o: &Orte, k: [f64; 6]) -> Option<BodyId> {
    let w = &o.werkstatt;
    let half = Vec3::new(0.5 * (k[3] - k[0]), 0.5 * (k[4] - k[1]), 0.5 * (k[5] - k[2]));
    let mitte = w.welt(Vec3::new(0.5 * (k[0] + k[3]), 0.5 * (k[1] + k[4]), 0.5 * (k[2] + k[5])));
    sim.add(RigidBody::fixed(Shape::cuboid(half), Iso::new(mitte, w.drehung())).with_layers(EBENE_WELT, u32::MAX)).ok()
}

/// a thing of the workshop one can use: its action, its box in the house's frame, the hint
#[derive(Clone, Debug, PartialEq)]
pub struct Nutzding {
    pub aktion: &'static str,
    pub kasten: [f64; 6],
    pub hinweis: &'static str,
}

/// the things of the workshop by the furniture of werkstatt.jfs (its constants): the bench (where one works, up to head
/// height above it), the drawer cabinet, the ledger on the desk.  The window takes the boxes from the baked model's parts
/// (the same places); the replica and the tests these
pub fn nutzdinge_nachbau() -> Vec<Nutzding> {
    alloc::vec![
        Nutzding { aktion: "werkbank", kasten: [6.72, 1.23, -5.1, 7.46, 2.2, -2.7], hinweis: "Werkbank benutzen" },
        Nutzding { aktion: "schubladen", kasten: [5.75, 0.28, -7.44, 7.0, 2.2, -6.94], hinweis: "Schubladen durchsuchen" },
        Nutzding { aktion: "kassenbuch", kasten: [0.83, 1.04, -4.24, 1.15, 2.0, -3.76], hinweis: "Kassenbuch lesen" },
    ]
}

/// the furniture of werkstatt.jfs as boxes of the house's frame (for the replica): bench, drawer cabinet, shelf, clock,
/// desk and the shelves on it, chair, counter, stool
pub const MOEBEL_NACHBAU: [[f64; 6]; 9] = [
    [6.72, 0.28, -5.1, 7.46, 1.23, -2.7],
    [5.73, 0.28, -7.44, 7.02, 1.53, -6.94],
    [2.85, 0.28, -7.44, 5.35, 2.38, -7.04],
    [0.67, 0.28, -7.44, 1.23, 2.28, -7.05],
    [0.51, 0.28, -4.75, 1.26, 1.04, -3.25],
    [0.51, 1.04, -4.75, 0.76, 1.38, -3.25],
    [1.48, 0.28, -4.2, 1.9, 1.19, -3.78],
    [0.67, 0.28, -2.75, 2.47, 1.48, -2.2],
    [6.09, 0.28, -3.68, 6.45, 0.94, -3.32],
];

/// the replica of the market around the workshop (see the module header)
pub fn nachbau(sim: &mut Simulation, o: &Orte) {
    let w = &o.werkstatt;
    let [x0, z0, x1, z1] = o.grenze;
    // the square and the streets: pavement 15 cm under the pavement of the walks
    kiste(sim, Vec3::new(x0, -1.0, z0), Vec3::new(x1, -0.15, z1));
    // the house's frame: the front at z = 0, x 0 to 8; the walk in front of the south row 2.5 m deep, on to the far side of
    // the lane beside the corner house (gasse: from x = ecke, breite wide, on the walk's height, back from the front)
    let r = w.raum;
    let f = w.flur;
    let t = &w.tuer;
    let (ge, gb) = (o.gasse.ecke, o.gasse.breite);
    let hk = |sim: &mut Simulation, k: [f64; 6]| haus_kiste(sim, o, k);
    hk(sim, [-30.0, -1.0, 0.0, ge + gb, 0.0, 2.5]);
    hk(sim, [ge, -1.0, -30.0, ge + gb, 0.0, 0.0]);
    // the house: base and the walls around the room, the front wall with the corridor's opening, the ceiling
    hk(sim, [0.0, -1.0, -9.0, 8.0, r[1], 0.0]);
    hk(sim, [0.0, r[1], -9.0, r[0], 3.3, 0.0]);
    hk(sim, [r[3], r[1], -9.0, 8.0, 3.3, 0.0]);
    hk(sim, [r[0], r[1], -9.0, r[3], 3.3, r[2]]);
    hk(sim, [r[0], r[1], r[5], f[0], 3.3, 0.0]);
    hk(sim, [f[3], r[1], r[5], r[3], 3.3, 0.0]);
    hk(sim, [f[0], f[4], r[5], f[3], 3.3, 0.0]);
    hk(sim, [r[0], r[4], r[2], r[3], 3.3, r[5]]);
    // the door's frame (the zarge, 7 cm) at the sides of the opening
    let zr = 0.5 * ((f[3] - f[0]) - t.licht[0]);
    hk(sim, [f[0], t.schwelle, -0.11, f[0] + zr, f[4], -0.01]);
    hk(sim, [f[3] - zr, t.schwelle, -0.11, f[3], f[4], -0.01]);
    // two steps of 12.5 cm up to the threshold: the podium 35 cm deep, the step below 30 cm more
    hk(sim, [f[0] - 0.15, -0.02, 0.0, f[3] + 0.15, t.schwelle, 0.35]);
    hk(sim, [f[0] - 0.25, -0.02, 0.35, f[3] + 0.25, 0.5 * t.schwelle, 0.65]);
    // the neighbours: walls to the left and right of the shop (on the right up to the lane), the houses across the lane
    hk(sim, [-30.0, 0.0, -9.0, 0.0, 10.0, 0.0]);
    hk(sim, [8.0, 0.0, -9.0, ge, 10.0, 0.0]);
    hk(sim, [ge + gb, 0.0, -30.0, ge + gb + 20.0, 10.0, 0.0]);
    // the floor boards (3 cm) and the furniture
    hk(sim, [r[0], r[1], r[2], r[3], r[1] + 0.03, r[5]]);
    for k in MOEBEL_NACHBAU {
        hk(sim, k);
    }
    grenzen(sim, o);
}

/// the rotation of a yaw (lib/game's convention)
pub fn gier_quat(gier: f64) -> Quat {
    Quat::from_axis_angle(Vec3::Y, gier)
}
