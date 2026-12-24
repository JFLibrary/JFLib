// heights -- the height field (TriMesh::from_heights) against the mesh of its triangles, bit for bit: every query with
// random shapes on random land, figures, bodies and cars stepped on both; and against references that use none of the
// crate's code (refs.rs: Moeller and Trumbore's ray, the nearest point by projection); changed heights against a field made
// anew, in a World and under a running Simulation; the field's border; what it weighs

use crate::refs;
use crate::tests::random_convex;
use crate::vehicle::{add_car, car_params};
use crate::{Ctx, Rng, out};
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use physics::{BodyId, CharacterController, CharacterInput, CharacterParams, CharacterState, Filter, Iso, MeshOptions, Quat, RigidBody, Shape, Simulation, TriMesh, Vec3, VehicleInput, WheelCast, World, query};

const DT: f64 = 1.0 / 60.0;

/// a grid: samples along x and z, metres between them, the heights
#[derive(Clone)]
struct Land {
    nx: usize,
    nz: usize,
    s: f64,
    h: Vec<f32>,
}

impl Land {
    /// kind 0 flat, 1 rolling hills, 2 steps of a quarter metre (faces in one plane, flat edges), 3 wild cliffs
    fn new(rng: &mut Rng, nx: usize, nz: usize, s: f64, kind: usize) -> Land {
        let (a, b, c) = (rng.range(0.1, 0.9), rng.range(0.1, 0.9), rng.range(-5.0, 5.0));
        let h = (0..nx * nz)
            .map(|k| {
                let (x, z) = ((k % nx) as f64, (k / nx) as f64);
                let hill = 1.5 * physics::math::sin(x * a) + 1.2 * physics::math::cos(z * b) + 0.3 * rng.range(-1.0, 1.0);
                (match kind {
                    0 => c,
                    1 => hill * s * 0.5,
                    2 => ((hill * 2.0) as i32) as f64 * 0.25,
                    _ => rng.range(-4.0, 4.0) * s,
                }) as f32
            })
            .collect();
        Land { nx, nz, s, h }
    }

    fn field(&self) -> TriMesh {
        TriMesh::from_heights(self.nx, self.nz, self.s, self.h.clone()).expect("ein Höhenfeld")
    }

    /// its triangles as a mesh of their own, by the list the documentation states
    fn lists(&self) -> (Vec<[f32; 3]>, Vec<u32>) {
        let p = (0..self.nx * self.nz).map(|k| [((k % self.nx) as f64 * self.s) as f32, self.h[k], ((k / self.nx) as f64 * self.s) as f32]).collect();
        let w = self.nx as u32;
        let mut i = Vec::new();
        for z in 0..self.nz as u32 - 1 {
            for x in 0..w - 1 {
                let a = z * w + x;
                i.extend([a, a + w + 1, a + 1, a, a + w, a + w + 1]);
            }
        }
        (p, i)
    }

    fn mesh(&self) -> TriMesh {
        let (p, i) = self.lists();
        TriMesh::new(&p, &i).expect("ein Netz")
    }

    fn size(&self) -> (f64, f64) {
        ((self.nx - 1) as f64 * self.s, (self.nz - 1) as f64 * self.s)
    }

    fn at(&self, x: f64, z: f64) -> f64 {
        let k = |v: f64, n: usize| ((v / self.s).max(0.0) as usize).min(n - 1);
        self.h[k(z, self.nz) * self.nx + k(x, self.nx)] as f64
    }
}

fn v(x: Vec3) -> [u64; 3] {
    [x.x.to_bits(), x.y.to_bits(), x.z.to_bits()]
}

fn ray_bits(h: &query::RayHit) -> ([u64; 7], u32) {
    let (p, n) = (v(h.point), v(h.normal));
    ([h.t.to_bits(), p[0], p[1], p[2], n[0], n[1], n[2]], h.triangle)
}

fn cast_bits(h: &query::CastHit) -> ([u64; 8], u32) {
    let (p, n) = (v(h.point), v(h.normal));
    ([h.fraction.to_bits(), h.depth.to_bits(), p[0], p[1], p[2], n[0], n[1], n[2]], h.triangle)
}

fn contact_bits(h: &query::Contact) -> ([u64; 7], u32) {
    let (p, n) = (v(h.point), v(h.normal));
    ([h.depth.to_bits(), p[0], p[1], p[2], n[0], n[1], n[2]], h.triangle)
}

fn sep_bits(h: &query::Separation) -> ([[u64; 3]; 3], u64, u32) {
    ([v(h.point_a), v(h.point_b), v(h.normal)], h.distance.to_bits(), h.triangle)
}

/// a ray for case k: through a random place, from far, along x or z or straight down, exactly through samples and along the
/// cells' edges
fn ray_case(rng: &mut Rng, land: &Land, k: usize) -> (Vec3, Vec3) {
    let (w, d) = land.size();
    let spot = |rng: &mut Rng| {
        let (x, z) = (rng.range(-0.1, 1.1) * w, rng.range(-0.1, 1.1) * d);
        Vec3::new(x, land.at(x, z) + rng.range(-1.0, 2.0) * land.s, z)
    };
    let sample = |rng: &mut Rng| {
        let (i, j) = (rng.below(land.nx), rng.below(land.nz));
        Vec3::new((i as f64 * land.s) as f32 as f64, land.h[j * land.nx + i] as f64, (j as f64 * land.s) as f32 as f64)
    };
    match k % 8 {
        0 => {
            let p = spot(rng);
            (p, spot(rng) - p)
        }
        // from above, down
        1 => (spot(rng) + Vec3::new(0.0, 20.0, 0.0), Vec3::new(0.0, -40.0, 0.0)),
        // straight down on a sample
        2 => (sample(rng) + Vec3::new(0.0, rng.range(0.1, 9.0), 0.0), Vec3::new(0.0, -20.0, 0.0)),
        // from one sample to another: through corners and along edges
        3 => {
            let p = sample(rng) + Vec3::new(0.0, 0.5 * (rng.below(3) as f64), 0.0);
            (p, sample(rng) - p)
        }
        // along an axis, long
        4 => (spot(rng) - Vec3::new(3.0 * w, 0.0, 0.0), Vec3::new(9.0 * w, 0.0, 0.0)),
        5 => (spot(rng) + Vec3::new(0.0, 0.0, 3.0 * d), Vec3::new(0.0, rng.range(-0.1, 0.1), -9.0 * d)),
        // almost straight down: what it runs across the cells is tiny
        6 => (spot(rng) + Vec3::new(0.0, 9.0, 0.0), Vec3::new(rng.range(-1e-12, 1e-12), -30.0, rng.range(-1e-9, 1e-9))),
        _ => {
            let o = Vec3::new(0.5 * w, 0.0, 0.5 * d) + rng.dir() * (2.0 * w + 2.0 * d);
            (o, (spot(rng) - o) * rng.range(0.5, 2.0))
        }
    }
}

pub fn tests(c: &mut Ctx) {
    same_as_mesh(c);
    against_refs(c);
    changed(c);
    moving(c);
    dragged(c);
    sledges(c);
    live(c);
    border(c);
    weight(c);
}

/// every query of the field and of the mesh of its triangles: the same bits; the field's own walk against every cell in turn
fn same_as_mesh(c: &mut Ctx) {
    let mut rng = Rng::new(1712);
    let (mut rays, mut hits, mut near) = (0u64, 0u64, 0u64);
    for round in 0..c.n(120) {
        let kind = round % 4;
        let s = [2.0, 1.0, 0.3, 0.5, 2.5, 7.7][rng.below(6)];
        let (nx, nz) = match round % 5 {
            0 => (2, 2 + rng.below(3)),
            1 => (17, 33),
            2 => (18, 16),
            _ => (2 + rng.below(50), 2 + rng.below(50)),
        };
        let land = Land::new(&mut rng, nx, nz, s, kind);
        let (f, m) = (land.field(), land.mesh());
        c.check(f.stored_triangle_count() == m.stored_triangle_count() && f.triangle_count() == m.triangle_count() && f.aabb() == m.aabb(), || {
            format!("round {round}: {} triangles of {}, box {:?} of {:?}", f.stored_triangle_count(), m.stored_triangle_count(), f.aabb(), m.aabb())
        });
        // the triangles themselves, the edges
        let mut sorted: Vec<(u32, [Vec3; 3])> = m.triangles().collect();
        sorted.sort_unstable_by_key(|t| t.0);
        c.check(f.triangles().zip(&sorted).all(|(a, b)| a.0 == b.0 && a.1.iter().zip(&b.1).all(|(p, q)| v(*p) == v(*q))), || format!("round {round}: the triangles"));
        let n = f.triangle_count().min(400) as u32;
        let wrong = (0..n).filter(|&t| f.edge_flags(t) != m.edge_flags(t)).count();
        c.check(wrong == 0, || format!("round {round} (land {kind}): the active edges of {wrong} of {n} triangles"));
        let at = if round % 3 == 0 { Iso::IDENTITY } else { Iso::new(rng.vec(-200.0, 200.0), if round % 3 == 1 { Quat::IDENTITY } else { rng.quat() }) };
        let (f, m) = (Shape::mesh(f), Shape::mesh(m));
        for k in 0..240 {
            let (o, d) = ray_case(&mut rng, &land, k);
            let (o, d) = (at.transform_point(o), at.transform_vector(d));
            let t = if k % 16 == 5 { f64::INFINITY } else { 1.0 };
            let (a, b) = (query::ray(&f, &at, o, d, t), query::ray(&m, &at, o, d, t));
            rays += 1;
            hits += a.is_some() as u64;
            c.check(a.as_ref().map(ray_bits) == b.as_ref().map(ray_bits), || format!("round {round} (land {kind}, {nx} x {nz} at {s}) case {k}: ray {a:?}, the mesh {b:?}"));
            if k % 4 == 0 {
                let e = query::brute::ray(&f, &at, o, d, t);
                c.check(a.as_ref().map(ray_bits) == e.as_ref().map(ray_bits), || format!("round {round} case {k}: ray {a:?}, every cell {e:?}"));
            }
            let (mut a, mut b) = (Vec::new(), Vec::new());
            query::ray_all(&f, &at, o, d, t, &mut a);
            query::ray_all(&m, &at, o, d, t, &mut b);
            c.check(a.iter().map(ray_bits).eq(b.iter().map(ray_bits)), || format!("round {round} case {k}: all along the ray {} of {}", a.len(), b.len()));
        }
        let (w, d) = land.size();
        for k in 0..60 {
            let big = [0.2, 1.0, 3.0][k % 3] * s;
            let shape = random_convex(&mut rng, k % 4, big);
            let (x, z) = (rng.range(-0.1, 1.1) * w, rng.range(-0.1, 1.1) * d);
            let p = Vec3::new(x, land.at(x, z) + rng.range(-0.5, 1.2) * big, z);
            let iso = at.mul(&Iso::new(p, if k % 5 == 0 { Quat::IDENTITY } else { rng.quat() }));
            let go = at.transform_vector(if k % 7 == 0 { Vec3::new(0.0, -5.0 * s, 0.0) } else { rng.vec(-4.0, 4.0) * s });
            let (a, b) = (query::cast(&shape, &iso, go, &f, &at), query::cast(&shape, &iso, go, &m, &at));
            c.check(a.as_ref().map(cast_bits) == b.as_ref().map(cast_bits), || format!("round {round} (land {kind}) case {k}: cast {a:?}, the mesh {b:?}"));
            let margin = [0.0, 0.05, 0.4 * s][k % 3];
            let (mut a, mut b) = (Vec::new(), Vec::new());
            query::contacts(&shape, &iso, &f, &at, margin, &mut a);
            query::contacts(&shape, &iso, &m, &at, margin, &mut b);
            near += a.len() as u64;
            c.check(a.iter().map(contact_bits).eq(b.iter().map(contact_bits)), || format!("round {round} (land {kind}) case {k}: contacts {} of {}", a.len(), b.len()));
            c.check(query::intersects(&shape, &iso, &f, &at) == query::intersects(&shape, &iso, &m, &at), || format!("round {round} case {k}: intersects"));
            let reach = [0.5 * s, 10.0 * s, f64::INFINITY][k % 3];
            let (a, b) = (query::separation(&shape, &iso, &f, &at, reach), query::separation(&shape, &iso, &m, &at, reach));
            c.check(a.as_ref().map(sep_bits) == b.as_ref().map(sep_bits), || format!("round {round} (land {kind}) case {k}: separation {a:?}, the mesh {b:?}"));
            let q = at.transform_point(p + rng.vec(-1.0, 1.0) * [0.5, 4.0, 40.0][k % 3]);
            let (a, b) = (query::closest_point(&f, &at, q, reach), query::closest_point(&m, &at, q, reach));
            let bits = |h: &query::PointHit| (v(h.point), h.distance.to_bits(), h.triangle);
            c.check(a.as_ref().map(bits) == b.as_ref().map(bits), || format!("round {round} case {k}: the nearest point {a:?}, the mesh {b:?}"));
        }
    }
    out(&format!("  heights: {rays} rays ({hits} hit), {near} contacts as the mesh's\n"));
}

/// rays and nearest points against loops over the triangles with formulas of their own
fn against_refs(c: &mut Ctx) {
    let mut rng = Rng::new(1713);
    for round in 0..c.n(30) {
        let land = Land::new(&mut rng, 12, 19, 2.0, round % 4);
        let f = Shape::mesh(land.field());
        let (p, i) = land.lists();
        let q = |k: u32| Vec3::from(p[k as usize]);
        let tris: Vec<[Vec3; 3]> = i.chunks_exact(3).map(|t| [q(t[0]), q(t[1]), q(t[2])]).collect();
        for k in 0..80 {
            let (o, d) = ray_case(&mut rng, &land, if k % 2 == 0 { 0 } else { 7 });
            let soll = tris.iter().filter_map(|t| refs::ray_tri_mt(o, d, t[0], t[1], t[2])).map(|h| h.0).filter(|t| (0.0..=1.0).contains(t)).fold(f64::INFINITY, f64::min);
            let ist = query::ray(&f, &Iso::IDENTITY, o, d, 1.0).map_or(f64::INFINITY, |h| h.t);
            c.check(ist == soll || (ist - soll).abs() < 1e-9, || format!("round {round} case {k}: the ray hits at {ist}, the reference at {soll}"));
            let soll = tris.iter().map(|t| (refs::closest_on_triangle(o, t[0], t[1], t[2]) - o).length()).fold(f64::INFINITY, f64::min);
            let ist = query::closest_point(&f, &Iso::IDENTITY, o, f64::INFINITY).map_or(f64::INFINITY, |h| h.distance);
            c.check((ist - soll).abs() < 1e-9 * (1.0 + soll), || format!("round {round} case {k}: the land is {ist} away, the reference says {soll}"));
        }
    }
}

/// a rectangle of new heights for a field: where, how many, which
fn patch(rng: &mut Rng, land: &Land) -> ([usize; 2], [usize; 2], Vec<f32>) {
    let at = [rng.below(land.nx), rng.below(land.nz)];
    let size = [1 + rng.below((land.nx - at[0]).min(9)), 1 + rng.below((land.nz - at[1]).min(9))];
    let h = (0..size[0] * size[1]).map(|_| rng.range(-6.0, 6.0) as f32).collect();
    (at, size, h)
}

fn patched(land: &mut Land, at: [usize; 2], size: [usize; 2], h: &[f32]) {
    for (k, v) in h.iter().enumerate() {
        land.h[(at[1] + k / size[0]) * land.nx + at[0] + k % size[0]] = *v;
    }
}

/// a field whose heights change is the field made with them, in itself and in a World; what does not fit changes nothing
fn changed(c: &mut Ctx) {
    let mut rng = Rng::new(1714);
    let place = Iso::at(Vec3::new(3.0, 1.0, -2.0));
    for round in 0..c.n(60) {
        let (nx, nz) = (2 + rng.below(60), 2 + rng.below(60));
        let mut land = Land::new(&mut rng, nx, nz, 1.0, round % 4);
        let mut f = land.field();
        let mut w = World::new();
        let id = w.add(Shape::mesh(f.clone()), place);
        for k in 0..12 {
            let before = w.clone();
            let (at, size, h) = patch(&mut rng, &land);
            let alt = land.clone();
            patched(&mut land, at, size, &h);
            c.check(f.set_heights(at, size, &h) && f == land.field(), || format!("round {round} change {k}: not the field made with these heights"));
            c.check(w.set_heights(id, at, size, &h), || format!("round {round} change {k}: refused"));
            let o = Vec3::new(rng.range(-2.0, nx as f64 + 4.0), 30.0, rng.range(-4.0, nz as f64));
            let d = Vec3::new(rng.range(-9.0, 9.0), -60.0, rng.range(-9.0, 9.0));
            let hit = |w: &World| w.ray_cast(o, d, 1.0, &Filter::ALL).map(|x| ray_bits(&x.1));
            let anew = |l: &Land| {
                let mut w = World::new();
                w.add(Shape::mesh(l.field()), place);
                w
            };
            c.check(hit(&w) == hit(&anew(&land)), || format!("round {round} change {k}: a ray through the World"));
            c.check(hit(&before) == hit(&anew(&alt)), || format!("round {round} change {k}: the copy of the World changed too"));
        }
        let whole = f.clone();
        let wrong = [([nx, 0], [1, 1], vec![0.0f32]), ([0, 0], [nx + 1, 1], vec![0.0; nx + 1]), ([0, 0], [1, 1], vec![f32::NAN]), ([0, 0], [1, 1], vec![]), ([0, 0], [0, 0], vec![]), ([usize::MAX, 0], [2, 1], vec![0.0; 2])];
        for (at, size, h) in wrong {
            c.check(!f.set_heights(at, size, &h) && !w.set_heights(id, at, size, &h) && f == whole, || format!("round {round}: {at:?} + {size:?} taken"));
        }
        let ball = w.add(Shape::sphere(1.0), Iso::IDENTITY);
        c.check(!w.set_heights(ball, [0, 0], [1, 1], &[0.0]) && !land.mesh().set_heights([0, 0], [1, 1], &[0.0]), || format!("round {round}: heights for something else"));
    }
    let many = physics::MAX_GRID + 1;
    for (nx, nz, s, n) in [(1, 5, 1.0, 5), (5, 1, 1.0, 5), (3, 3, 0.0, 9), (3, 3, -1.0, 9), (3, 3, f64::NAN, 9), (3, 3, f64::INFINITY, 9), (3, 3, 1.0, 8), (3, 3, 1.0, 10), (many, 2, 1.0, 2 * many)] {
        c.check(TriMesh::from_heights(nx, nz, s, vec![0.0; n]).is_err(), || format!("{nx} x {nz} at {s} with {n} heights taken"));
    }
    c.check(TriMesh::from_heights(2, 2, 1.0, vec![0.0, 0.0, f32::INFINITY, 0.0]).is_err(), || "an infinite height taken".into());
    // every edge active: as the mesh made so
    let land = Land::new(&mut rng, 9, 9, 1.0, 1);
    let (p, i) = land.lists();
    let opt = MeshOptions { active_edge_cos: 2.0, ..MeshOptions::default() };
    let (a, b) = (TriMesh::from_heights_with(9, 9, 1.0, land.h.clone(), &opt).expect("ein Höhenfeld"), TriMesh::with_options(&p, &i, &opt).expect("ein Netz"));
    c.check((0..a.triangle_count() as u32).all(|t| a.edge_flags(t) == Some(0x3f) && b.edge_flags(t) == Some(0x3f)), || "every edge active".into());
}

/// bodies, three cars and some figures on a ground: what is stepped on the field and on its mesh
struct Scene {
    sim: Simulation,
    ground: BodyId,
    bodies: Vec<BodyId>,
    cars: Vec<(BodyId, physics::VehicleId)>,
    ctl: CharacterController,
    figures: Vec<CharacterState>,
}

impl Scene {
    fn new(land: &Land, ground: TriMesh, at: Iso, seed: u64) -> Scene {
        let mut rng = Rng::new(seed);
        let mut sim = Simulation::new();
        let ground = sim.add(RigidBody::fixed(Shape::mesh(ground), at)).expect("der Boden");
        let (w, d) = land.size();
        let spot = |rng: &mut Rng, over: f64| {
            let (x, z) = (rng.range(0.15, 0.85) * w, rng.range(0.15, 0.85) * d);
            at.transform_point(Vec3::new(x, land.at(x, z) + over, z))
        };
        let bodies = (0..40)
            .map(|k| {
                let s = random_convex(&mut rng, k % 4, 0.6);
                let p = spot(&mut rng, 2.0);
                let b = RigidBody::dynamic(s, Iso::new(p, rng.quat())).with_density(400.0).with_velocity(rng.vec(-4.0, 4.0)).with_rolling_resistance(0.05);
                sim.add(b).expect("ein Körper")
            })
            .collect();
        let cars = [WheelCast::Cylinder, WheelCast::Ray, WheelCast::Sphere].into_iter().map(|k| add_car(&mut sim, Iso::at(spot(&mut rng, 2.5)), car_params(k))).collect();
        let ctl = CharacterController::new(CharacterParams::default());
        let figures = (0..4).map(|_| CharacterState::new(spot(&mut rng, 1.0))).collect();
        Scene { sim, ground, bodies, cars, ctl, figures }
    }

    fn step(&mut self, t: usize) {
        for (k, (_, car)) in self.cars.iter().enumerate() {
            let gear = if t % 240 < 200 { 1 } else { -1 };
            self.sim.set_vehicle_input(*car, VehicleInput { throttle: 0.6, brake: 0.0, steer: physics::math::sin(t as f64 * 0.02 + k as f64), gear, handbrake: 0.0 });
        }
        self.sim.step(DT);
        for (k, f) in self.figures.iter_mut().enumerate() {
            let (s, c) = physics::math::sincos(0.01 * t as f64 + k as f64);
            let i = CharacterInput { wish: Vec3::new(c, 0.0, s), run: k % 2 == 0, jump: t % 90 == 30 * k, crouch: false };
            *f = self.ctl.step(f, self.sim.world(), &Filter::ALL, &i, DT).0;
        }
    }

    fn all(&self, mut u: impl FnMut(u64)) {
        for b in self.bodies.iter().copied().chain(self.cars.iter().map(|c| c.0)) {
            if let Some(s) = self.sim.state(b) {
                for x in [s.iso.pos, s.linear_velocity, s.angular_velocity] {
                    v(x).into_iter().for_each(&mut u);
                }
                u(s.iso.rot.w.to_bits());
                u(s.awake as u64);
            }
        }
        for (_, c) in &self.cars {
            for w in self.sim.vehicle(*c).map_or(&[][..], |c| c.wheels()) {
                u(w.load.to_bits());
                u(w.triangle as u64);
            }
        }
        for f in &self.figures {
            v(f.position).into_iter().chain(v(f.velocity)).for_each(&mut u);
        }
    }

    fn bits(&self) -> Vec<u64> {
        let mut o = Vec::new();
        self.all(|x| o.push(x));
        o
    }
}

/// bodies, cars and figures step to the same bits on the field and on the mesh of its triangles; as the land changes under
/// them, a copy of the simulation steps on to the same bits
/// (2026-12-18, game2: "with the vehicles one gets stuck") a hull dragged nose down over land at 1 m that is level but for low
/// humps (every third sample of every third row raised a little, so its edges bend more than the threshold), the field and the
/// mesh of its triangles.  Its sides slope at 45 degrees, as a vehicle's do, so a real contact's normal is at most 45 degrees
/// off up; one along the ground is a ghost (a corner resting on one triangle and grazing the corner of the next got a sideways
/// normal from that one alone, and the hull stopped as at a wall).  The ghosts that are left lean back less than that and
/// brake: before the internal edges went the hull got 10 to 16 m in 6 s, after them 12 to 25, so the mean of all rounds must
/// be over 18 m
fn dragged(c: &mut Ctx) {
    let mut rng = Rng::new(2026);
    let mut wege: Vec<f64> = Vec::new();
    for round in 0..c.n(8).max(4) {
        let n = 64;
        let hoch = rng.range(0.08, 0.16);
        let h: Vec<f32> = (0..n * n).map(|k| if (k % n) % 3 == 1 && (k / n) % 3 == 1 { hoch as f32 } else { 0.0 }).collect();
        let land = Land { nx: n, nz: n, s: 1.0, h };
        for (form, ground) in [("field", land.field()), ("mesh", land.mesh())] {
            let mut sim = Simulation::new();
            let Ok(_) = sim.add(RigidBody::fixed(Shape::mesh(ground), Iso::IDENTITY)) else { continue };
            let (x0, z0) = (20.0 + (round % 3) as f64 * 9.0, 8.0);
            let gier = rng.range(-0.4, 0.4);
            let rot = Quat::from_axis_angle(Vec3::Y, gier).mul(Quat::from_axis_angle(Vec3::X, rng.range(0.02, 0.08)));
            let start = Vec3::new(x0, 0.6 + hoch, z0);
            let m = 20_000.0;
            let ecken: Vec<Vec3> = (0..8).map(|k| { let (x, z) = if k & 4 == 0 { (1.5, 3.0) } else { (0.7, 2.2) }; Vec3::new(if k & 1 == 0 { x } else { -x }, if k & 4 == 0 { 0.4 } else { -0.4 }, if k & 2 == 0 { z } else { -z }) }).collect();
            let Ok(form_rumpf) = Shape::hull_from_points(&ecken) else { continue };
            let Ok(hull) = sim.add(RigidBody::dynamic(form_rumpf, Iso::new(start, rot)).with_mass(physics::MassProps::new(m, Vec3::ZERO, physics::Mat3::diagonal(Vec3::new(m * 3.1, m * 3.6, m * 0.9)))).with_friction(0.35)) else { continue };
            let (mut sideways, mut at) = (0usize, 0usize);
            for t in 0..360 {
                let p = sim.iso(hull).map_or(start, |i| i.pos);
                sim.apply_force(hull, Quat::from_axis_angle(Vec3::Y, gier).rotate(Vec3::Z) * (0.6 * m * 9.81), p);
                sim.step(DT);
                for mf in sim.manifolds().filter(|mf| (mf.a == hull || mf.b == hull) && mf.count > 0) {
                    if mf.normal.y.abs() < 0.5 {
                        sideways += 1;
                        at = t;
                    }
                }
            }
            let weit = sim.iso(hull).map_or(0.0, |i| (i.pos - start).length());
            c.check(sideways == 0, || format!("round {round} ({form}, humps of {hoch:.2} m): {sideways} manifolds along the ground, the last at step {at}"));
            wege.push(weit);
        }
    }
    let mittel = wege.iter().sum::<f64>() / wege.len().max(1) as f64;
    out(&format!("  heights: a hull dragged over humps: {mittel:.1} m in 6 s in the mean of {} runs\n", wege.len()));
    c.check(mittel > 18.0, || format!("the hull dragged over humps got {mittel:.1} m in 6 s in the mean"));
}

/// (GAME2 terrain wave) no ground pushes down what lies on it: sledges from 0.6 to 7 m long slide without friction over gently
/// rolling land (every edge flat, the bends under 5 degrees) and over humps that bend more, the field and the mesh; a contact
/// whose normal points into the ground pushes the sledge through it
fn sledges(c: &mut Ctx) {
    let mut rng = Rng::new(77);
    let (mut down, mut steps, mut worst) = (0usize, 0usize, 0.0f64);
    let mut first = None;
    for round in 0..c.n(60).max(6) {
        let n = 64;
        let (a, k) = if round % 2 == 0 { (rng.range(0.1, 0.35), rng.range(0.2, 0.45)) } else { (rng.range(0.04, 0.12), rng.range(0.9, 1.6)) };
        let (p, q) = (rng.range(0.0, 6.0), rng.range(0.0, 6.0));
        let h: Vec<f32> = (0..n * n).map(|i| (a * (physics::math::sincos((i % n) as f64 * k + p).0 + physics::math::sincos((i / n) as f64 * k * 0.8 + q).0)) as f32).collect();
        let land = Land { nx: n, nz: n, s: 1.0, h };
        let half = Vec3::new(rng.range(0.3, 0.9), rng.range(0.1, 0.3), rng.range(0.3, 3.5));
        let gier = rng.range(0.0, 6.28);
        for (form, ground) in [("field", land.field()), ("mesh", land.mesh())] {
            let mut sim = Simulation::new();
            let Ok(_) = sim.add(RigidBody::fixed(Shape::mesh(ground), Iso::IDENTITY).with_friction(0.0)) else { continue };
            let rot = Quat::from_axis_angle(Vec3::Y, gier);
            let (sn, cs) = physics::math::sincos(rng.range(0.0, 6.28));
            let start = Vec3::new(32.0 - 12.0 * cs, 2.0 * a + half.y + 0.1, 32.0 - 12.0 * sn);
            let Ok(id) = sim.add(RigidBody::dynamic(Shape::cuboid(half), Iso::new(start, rot)).with_friction(0.0).with_velocity(Vec3::new(cs, 0.0, sn) * 5.0)) else { continue };
            for t in 0..240 {
                sim.step(DT);
                steps += 1;
                for m in sim.manifolds().filter(|m| m.a == id) {
                    let push = m.points[..m.count].iter().map(|p| p.normal_impulse).fold(0.0, f64::max);
                    if m.normal.y > 0.1 && push > 0.0 {
                        down += 1;
                        worst = worst.max(push);
                        first.get_or_insert((round, form, t, half, m.normal));
                    }
                }
            }
        }
    }
    out(&format!("  heights: sledges over rolling land: the ground pushed down in {down} of {steps} steps\n"));
    c.check(down == 0, || format!("the ground pushed sledges down in {down} of {steps} steps, with up to {worst:.1} N s, the first: {first:?}"));
}

fn moving(c: &mut Ctx) {
    let mut rng = Rng::new(1715);
    for round in 0..c.n(12).max(3) {
        let mut land = Land::new(&mut rng, 34, 41, [2.0, 1.0, 1.5][round % 3], 1 + round % 2);
        let at = if round % 2 == 0 { Iso::at(Vec3::new(-20.0, 3.0, 11.0)) } else { Iso::new(Vec3::new(4.0, -2.0, 0.0), Quat::from_axis_angle(Vec3::new(0.2, 1.0, 0.1), 0.2)) };
        let seed = rng.next_u64();
        let (mut a, mut b) = (Scene::new(&land, land.field(), at, seed), Scene::new(&land, land.mesh(), at, seed));
        let mut gone = None;
        for t in 0..420 {
            a.step(t);
            b.step(t);
            if t % 10 == 0 && a.bits() != b.bits() {
                gone = Some(t);
                break;
            }
        }
        c.check(gone.is_none(), || format!("round {round}: the field and the mesh part at step {gone:?}"));
        let mut k = a.sim.clone();
        for t in 0..60 {
            let (at, size, h) = patch(&mut rng, &land);
            patched(&mut land, at, size, &h);
            c.check(a.sim.set_heights(a.ground, at, size, &h) && k.set_heights(a.ground, at, size, &h), || format!("round {round}: new heights refused"));
            a.sim.step(DT);
            k.step(DT);
            let same = a.bodies.iter().all(|b| a.sim.iso(*b) == k.iso(*b));
            if !c.check(same, || format!("round {round} change {t}: a copy steps on to something else")) {
                break;
            }
        }
        let Some(Shape::Mesh(m)) = a.sim.world().body(a.ground).map(|b| b.shape.clone()) else { continue };
        c.check(*m == land.field(), || format!("round {round}: the simulation's field is not the land"));
        c.check(a.bodies.iter().all(|b| a.sim.iso(*b).is_some_and(|i| i.pos.is_finite())), || format!("round {round}: a body is nowhere"));
    }
}

/// what sleeps on the land wakes where it changes and nowhere else; a pit lets it fall, a heap lifts it; the contacts follow
fn live(c: &mut Ctx) {
    let n = 41;
    let land = Land { nx: n, nz: n, s: 1.0, h: vec![0.0; n * n] };
    let mut sim = Simulation::new();
    let ground = sim.add(RigidBody::fixed(Shape::mesh(land.field()), Iso::at(Vec3::new(-20.0, 0.0, -20.0)))).expect("der Boden");
    let kiste = |sim: &mut Simulation, x: f64, z: f64| sim.add(RigidBody::dynamic(Shape::cuboid(Vec3::splat(0.4)), Iso::at(Vec3::new(x, 0.4, z)))).expect("eine Kiste");
    let (grube, haufen, fern) = (kiste(&mut sim, 0.0, 0.0), kiste(&mut sim, 8.0, 8.0), kiste(&mut sim, -12.0, -12.0));
    let (wagen, kennung) = add_car(&mut sim, Iso::at(Vec3::new(-10.0, 1.2, 10.0)), car_params(WheelCast::Cylinder));
    sim.set_vehicle_input(kennung, VehicleInput { handbrake: 1.0, ..VehicleInput::default() });
    for _ in 0..600 {
        sim.step(DT);
    }
    let all = [grube, haufen, fern, wagen];
    c.check(all.iter().all(|b| !sim.is_awake(*b)), || "they do not sleep on the flat ground".into());
    let mut before = sim.clone();
    // a pit of 5 x 5 samples under the first box, a metre deep
    c.check(sim.set_heights(ground, [18, 18], [5, 5], &[-1.0; 25]), || "the pit".into());
    c.check(sim.is_awake(grube) && !sim.is_awake(haufen) && !sim.is_awake(fern) && !sim.is_awake(wagen), || "the pit wakes the box over it, only that".into());
    c.check(!sim.manifolds().any(|m| (m.a == grube || m.b == grube) && (m.a == ground || m.b == ground)), || "the old contacts over the pit".into());
    // a heap under the second, a quarter metre (less than half the box: its middle stays above the ground)
    c.check(sim.set_heights(ground, [27, 27], [3, 3], &[0.25; 9]), || "the heap".into());
    c.check(sim.is_awake(haufen), || "the heap wakes the box in it".into());
    // the ground under one wheel of the car (its chassis' box does not touch it)
    let rad = sim.vehicle(kennung).map(|v| v.wheels()[0].point).unwrap_or(Vec3::ZERO);
    let at = [(rad.x + 20.0) as usize, (rad.z + 20.0) as usize];
    c.check(sim.set_heights(ground, at, [2, 2], &[-0.1; 4]) && sim.is_awake(wagen), || "the ground gives way under a wheel: the car wakes".into());
    for _ in 0..600 {
        sim.step(DT);
    }
    let y = |s: &Simulation, b| s.iso(b).map_or(f64::NAN, |i| i.pos.y);
    c.check((y(&sim, grube) + 0.6).abs() < 0.01, || format!("the box in the pit lies at {}", y(&sim, grube)));
    c.check(y(&sim, haufen) > 0.5 && y(&sim, haufen) < 0.8, || format!("the box on the heap lies at {}", y(&sim, haufen)));
    c.check(y(&sim, fern) == y(&before, fern), || "the far box did not move".into());
    c.check(all.iter().all(|b| !sim.is_awake(*b)), || "they sleep again".into());
    // the copy made before: its land as it was
    c.check(before.world().ray_cast(Vec3::new(0.0, 5.0, 1.0), -Vec3::Y, 9.0, &Filter::ALL).is_some_and(|h| h.1.t == 5.0), || "the copy of the simulation has the pit too".into());
    before.wake(grube);
    for _ in 0..60 {
        before.step(DT);
    }
    c.check((y(&before, grube) - 0.4).abs() < 0.01, || "the box of the copy fell".into());
    c.check(!sim.set_heights(grube, [0, 0], [1, 1], &[0.0]) && !sim.set_heights(ground, [40, 40], [2, 1], &[0.0; 2]), || "heights for a box, beyond the field".into());
}

/// the field ends where its samples do: nothing is hit beyond, a ball rolls off it
fn border(c: &mut Ctx) {
    let mut rng = Rng::new(1716);
    let land = Land { nx: 20, nz: 33, s: 2.0, h: vec![1.0; 20 * 33] };
    let field = land.field();
    let f = Shape::mesh(field.clone());
    for k in 0..c.n(2000) {
        let (x, z) = (rng.range(-3.0, 41.0), rng.range(-3.0, 67.0));
        let on = (0.0..=38.0).contains(&x) && (0.0..=64.0).contains(&z);
        let h = query::ray(&f, &Iso::IDENTITY, Vec3::new(x, 9.0, z), -Vec3::Y, 20.0);
        c.check(h.is_some() == on && h.is_none_or(|h| h.t == 8.0 && h.normal == Vec3::Y), || format!("case {k}: {x}, {z}: {h:?}"));
        let up = field.heights().and_then(|g| g.height_at(x, z));
        c.check(up == on.then_some(1.0), || format!("case {k}: the height at {x}, {z}: {up:?}"));
    }
    for (x, z, hit) in [(0.0, 0.0, true), (38.0, 64.0, true), (38.0, 0.0, true), (-1e-9, 5.0, false), (38.0 + 1e-9, 5.0, false), (5.0, 64.0 + 1e-9, false)] {
        c.check(query::ray(&f, &Iso::IDENTITY, Vec3::new(x, 9.0, z), -Vec3::Y, 20.0).is_some() == hit, || format!("the border at {x}, {z}"));
    }
    let mut sim = Simulation::new();
    sim.add(RigidBody::fixed(f, Iso::IDENTITY)).expect("der Boden");
    let ball = sim.add(RigidBody::dynamic(Shape::sphere(0.5), Iso::at(Vec3::new(34.0, 1.5, 30.0))).with_velocity(Vec3::new(4.0, 0.0, 0.0))).expect("eine Kugel");
    let mut on = 0;
    for _ in 0..180 {
        sim.step(DT);
        let p = sim.iso(ball).map_or(Vec3::ZERO, |i| i.pos);
        on += (p.x < 38.0 && (p.y - 1.5).abs() < 0.01) as u32;
    }
    c.check(on > 50 && sim.iso(ball).is_some_and(|i| i.pos.x > 38.5 && i.pos.y < -2.0), || format!("the ball rolls off the edge: {on} steps on it, then at {:?}", sim.iso(ball).map(|i| i.pos)));
}

fn weight(c: &mut Ctx) {
    let land = Land { nx: 401, nz: 401, s: 2.0, h: vec![0.0; 401 * 401] };
    let (f, m) = (land.field().memory_bytes(), land.mesh().memory_bytes());
    let each = f as f64 / (401.0 * 401.0);
    out(&format!("  heights: {each:.3} bytes a sample, the mesh of its triangles {:.1}\n", m as f64 / (401.0 * 401.0)));
    c.check(each < 4.1 && m > 20 * f, || format!("{f} bytes, the mesh {m}"));
}

/// the checksum: random land, queries of every kind, a scene that steps while its ground is dug
pub fn checksum(mut u: impl FnMut(u64)) {
    let mut rng = Rng::new(1717);
    for round in 0..12 {
        let land = Land::new(&mut rng, 20 + 3 * round, 40 - round, [2.0, 1.0, 0.3][round % 3], round % 4);
        let f = Shape::mesh(land.field());
        let at = Iso::new(rng.vec(-50.0, 50.0), if round % 2 == 0 { Quat::IDENTITY } else { rng.quat() });
        for k in 0..400 {
            let (o, d) = ray_case(&mut rng, &land, k);
            if let Some(h) = query::ray(&f, &at, at.transform_point(o), at.transform_vector(d), 1.0) {
                let (b, t) = ray_bits(&h);
                b.into_iter().chain([t as u64]).for_each(&mut u);
            }
        }
        for k in 0..60 {
            let s = random_convex(&mut rng, k % 4, land.s);
            let (w, d) = land.size();
            let (x, z) = (rng.f() * w, rng.f() * d);
            let iso = at.mul(&Iso::new(Vec3::new(x, land.at(x, z) + 0.4 * land.s, z), rng.quat()));
            if let Some(h) = query::cast(&s, &iso, rng.vec(-4.0, 4.0), &f, &at) {
                let (b, t) = cast_bits(&h);
                b.into_iter().chain([t as u64]).for_each(&mut u);
            }
            let mut cs = Vec::new();
            query::contacts(&s, &iso, &f, &at, 0.1, &mut cs);
            for h in &cs {
                let (b, t) = contact_bits(h);
                b.into_iter().chain([t as u64]).for_each(&mut u);
            }
        }
    }
    let land = Land::new(&mut rng, 40, 40, 2.0, 1);
    let mut s = Scene::new(&land, land.field(), Iso::IDENTITY, 99);
    for t in 0..300 {
        if t % 7 == 0 {
            let (at, size, mut h) = patch(&mut rng, &land);
            h.iter_mut().for_each(|h| *h *= 0.3);
            s.sim.set_heights(s.ground, at, size, &h);
        }
        s.step(t);
        if t % 20 == 0 {
            s.all(&mut u);
        }
    }
}

/// a field of 1281 x 1281 samples against its triangles in tiles of 32 x 32 cells (as game 2's training area had them):
/// making, memory, rays down, rays over the land, capsule casts, a rectangle of heights changed
pub fn bench(runs: usize) {
    const N: usize = 1281;
    const T: usize = 32;
    let mut rng = Rng::new(7);
    let h: Vec<f32> = (0..N * N)
        .map(|k| {
            let (x, z) = ((k % N) as f64 * 2.0, (k / N) as f64 * 2.0);
            (9.0 * physics::math::sin(x * 0.011) + 8.0 * physics::math::cos(z * 0.013) + 1.1 * physics::math::sin(x * 0.17 + z * 0.11) + 0.2 * rng.f()) as f32
        })
        .collect();
    let land = Land { nx: N, nz: N, s: 2.0, h };
    let mut tiles = World::new();
    let t0 = plat::time_us();
    let mut bytes = 0;
    for kz in 0..(N - 1) / T {
        for kx in 0..(N - 1) / T {
            let mut h = Vec::with_capacity((T + 1) * (T + 1));
            for z in 0..=T {
                let a = (kz * T + z) * N + kx * T;
                h.extend_from_slice(&land.h[a..a + T + 1]);
            }
            let m = Land { nx: T + 1, nz: T + 1, s: 2.0, h }.mesh();
            bytes += m.memory_bytes();
            tiles.add(Shape::mesh(m), Iso::at(Vec3::new((kx * T) as f64 * 2.0, 0.0, (kz * T) as f64 * 2.0)));
        }
    }
    let tile_ms = (plat::time_us() - t0) as f64 / 1000.0;
    let t0 = plat::time_us();
    let f = land.field();
    let field_ms = (plat::time_us() - t0) as f64 / 1000.0;
    out(&format!("heights: {N} x {N} samples: tiles of meshes {tile_ms:.0} ms, {:.1} MB; a field {field_ms:.1} ms, {:.2} MB\n", bytes as f64 / 1e6, f.memory_bytes() as f64 / 1e6));
    let mut field = World::new();
    let id = field.add(Shape::mesh(f), Iso::IDENTITY);
    let size = 2.0 * (N - 1) as f64;
    let down: Vec<(Vec3, Vec3)> = (0..100_000).map(|_| (Vec3::new(rng.f() * size, 40.0, rng.f() * size), Vec3::new(rng.range(-0.2, 0.2), -1.0, rng.range(-0.2, 0.2)) * 60.0)).collect();
    let wheel: Vec<(Vec3, Vec3)> = down.iter().map(|(o, _)| (Vec3::new(o.x, land.at(o.x, o.z) + 0.5, o.z), Vec3::new(0.05, -1.2, 0.02))).collect();
    let over: Vec<(Vec3, Vec3)> = (0..20_000)
        .map(|_| {
            let (x, z) = (rng.f() * size, rng.f() * size);
            let (s, c) = physics::math::sincos(rng.f() * core::f64::consts::TAU);
            (Vec3::new(x, land.at(x, z) + 2.5, z), Vec3::new(c, rng.range(-0.01, 0.02), s) * 1200.0)
        })
        .collect();
    let capsule = Shape::capsule(0.5, 0.3);
    // the two in turn, the medians
    let pair = |name: &str, n: usize, f: &dyn Fn(&World, usize) -> bool| {
        let mut per = [Vec::new(), Vec::new()];
        let mut hits = [0u32; 2];
        for _ in 0..runs {
            for (k, w) in [&tiles, &field].into_iter().enumerate() {
                let t0 = plat::time_us();
                hits[k] = (0..n).map(|i| f(w, i) as u32).sum();
                per[k].push((plat::time_us() - t0) as f64 * 1000.0 / n as f64);
            }
        }
        for p in &mut per {
            p.sort_by(f64::total_cmp);
        }
        out(&format!("heights: {name}: tiles {:.0} ns, field {:.0} ns ({} and {} of {n} hit)\n", per[0][runs / 2], per[1][runs / 2], hits[0], hits[1]));
    };
    for (name, rays) in [("rays of a wheel", &wheel), ("rays from 40 m down", &down), ("rays over the land, 1200 m", &over)] {
        pair(name, rays.len(), &|w, i| w.ray_cast(rays[i].0, rays[i].1, 1.0, &Filter::ALL).is_some());
    }
    pair("capsule casts", 20_000, &|w, i| w.cast(&capsule, &Iso::at(wheel[i].0 + Vec3::new(0.0, 0.6, 0.0)), Vec3::new(0.6, -0.4, 0.3), &Filter::ALL).is_some());
    let t0 = plat::time_us();
    for k in 0..1000 {
        let at = [10 + (k * 37) % 1200, 10 + (k * 91) % 1200];
        field.set_heights(id, at, [5, 5], &[k as f32 * 0.001; 25]);
    }
    out(&format!("heights: 5 x 5 new heights: {:.2} us\n", (plat::time_us() - t0) as f64 / 1000.0));
}
