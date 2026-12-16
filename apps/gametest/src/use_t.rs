// use_t -- the group "use": using things (game::interact) against references of its own: hand-placed things and
// their distances, a door behind a wall (lib/physics hides it), its own collider (does not), priorities and ties,
// reach from the figure in third person, a turned entity; the ray tests against geometry (the point lies on the
// surface, a little before it is outside; a miss has no point of the ray inside), 20 000 random rays each

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::interact::{Gaze, UseShape, Usable, pick, ray_box, ray_sphere};
use game::{Pose, Quat, Transform, Vec3, View, World};
use physics::{Filter, Iso, Shape, World as PhysicsWorld};

use crate::{Ctx, Rng};

pub fn run(c: &mut Ctx) {
    scene(c);
    ties(c);
    rays(c);
}

fn look(eye: Vec3, dir: Vec3) -> View {
    View::look_at(eye, eye + dir, Vec3::Y).unwrap_or(View { eye, forward: dir, up: Vec3::Y })
}

fn near(a: Vec3, b: Vec3, tol: f64) -> bool {
    (a - b).length() <= tol
}

fn scene(c: &mut Ctx) {
    let mut w = World::new();
    // the Unruhfeder on the counter: a ball of 0.2 m at (0, 1.5, -2)
    let feder = w.spawn_with((Pose::at(Vec3::new(0.0, 1.5, -2.0)), Usable::sphere(Vec3::ZERO, 0.2, "Unruhfeder nehmen", "nimm:unruhfeder")));
    // the door of the back room: a box at z -5 behind a wall at z -4
    let mut phys = PhysicsWorld::new();
    let wall = phys.add(Shape::cuboid(Vec3::new(3.0, 2.0, 0.1)), Iso::at(Vec3::new(0.0, 1.0, -4.0)));
    let door_body = phys.add(Shape::cuboid(Vec3::new(0.5, 1.0, 0.05)), Iso::at(Vec3::new(0.0, 1.0, -5.0)));
    let door = w.spawn_with((Usable::boxed(Vec3::new(0.0, 1.0, -5.0), Vec3::new(0.5, 1.0, 0.05), "Tür öffnen", "tür:hinterzimmer").with_reach(10.0).with_body(door_body),));
    let blockers = (&phys, &Filter::ALL);
    // first person at (0, 1.5, 0) along -Z: the feder, 1.8 m away
    let g = Gaze::first_person(look(Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.0, 0.0, -1.0)));
    let t = pick(&w, &g, Some(blockers));
    let ok = t.is_some_and(|t| {
        t.entity == feder && (t.t - 1.8).abs() < 1e-12 && (t.distance - 1.8).abs() < 1e-12 && near(t.point, Vec3::new(0.0, 1.5, -1.8), 1e-12) && t.anchor == Vec3::new(0.0, 1.5, -2.0) && t.prompt() == "Unruhfeder nehmen"
    });
    c.check(ok, || format!("the feder: {:?}", t.map(|t| (t.entity, t.t, t.point))));
    let ev = t.map(|t| t.press());
    c.check(ev.as_ref().is_some_and(|e| e.entity == feder && e.action == "nimm:unruhfeder"), || format!("press {:?}", ev));
    // lower, at y 1: the ray passes 0.5 m below the feder; the door lies behind the wall
    let g = Gaze::first_person(look(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, -1.0)));
    let hidden = pick(&w, &g, Some(blockers)).map(|t| t.entity);
    let free = pick(&w, &g, None).map(|t| (t.entity, t.t));
    c.check(hidden.is_none() && free.is_some_and(|f| f.0 == door && (f.1 - 4.95).abs() < 1e-12), || format!("the door behind the wall: {:?} / without blockers {:?}", hidden, free));
    // the wall gone: the door's own collider (hit at the same t) does not hide it, another body there would
    phys.remove(wall);
    let t = pick(&w, &g, Some((&phys, &Filter::ALL))).map(|t| t.entity);
    c.check(t == Some(door), || format!("its own collider: {:?}", t));
    if let Some(mut u) = w.get_mut::<Usable>(door) {
        u.body = None;
    }
    let t = pick(&w, &g, Some((&phys, &Filter::ALL))).map(|t| t.entity);
    c.check(t == Some(door), || format!("a collider at the same surface (within SKIN): {:?}", t));
    let pane = phys.add(Shape::cuboid(Vec3::new(1.0, 1.0, 0.01)), Iso::at(Vec3::new(0.0, 1.0, -4.9)));
    let t = pick(&w, &g, Some((&phys, &Filter::ALL))).map(|t| t.entity);
    let t2 = pick(&w, &g, Some((&phys, &Filter::ALL.excluding(pane)))).map(|t| t.entity);
    c.check(t.is_none() && t2 == Some(door), || format!("a pane 4 cm before it: {:?}, excluded {:?}", t, t2));
    // reach: the door has 10 m, the feder 2 m; from 2.5 m back the feder is out of reach
    let g = Gaze::first_person(look(Vec3::new(0.0, 1.5, 0.5), Vec3::new(0.0, 0.0, -1.0)));
    let t = pick(&w, &g, None).map(|t| t.entity);
    c.check(t == Some(door), || format!("the feder out of reach, the door (10 m) not: {:?}", t));
    // third person: the camera 3 m behind the figure; reach from the figure's head at (0, 1.5, 0)
    let cam = look(Vec3::new(0.0, 1.5, 3.0), Vec3::new(0.0, 0.0, -1.0));
    let t = pick(&w, &Gaze::third_person(cam, Vec3::new(0.0, 1.5, 0.0)), None);
    c.check(t.is_some_and(|t| t.entity == feder && (t.t - 4.8).abs() < 1e-12 && (t.distance - 1.8).abs() < 1e-12), || format!("third person: {:?}", t.map(|t| (t.t, t.distance))));
    let t = pick(&w, &Gaze::first_person(cam), None).map(|t| t.entity);
    c.check(t == Some(door), || format!("the same ray, reach from the camera: {:?}", t));
    // disabled
    if let Some(mut u) = w.get_mut::<Usable>(feder) {
        u.enabled = false;
    }
    let g = Gaze::first_person(look(Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.0, 0.0, -1.0)));
    let t = pick(&w, &g, None).map(|t| t.entity);
    c.check(t == Some(door), || format!("the feder disabled: {:?}", t));
    // a turned entity: a box at (1, 0, 0) in its frame, the entity at (0, 1, -3) turned 90 degrees to the left:
    // the box is at (0, 1, -4) in the world, its long side (2 m along its x) along the world's z
    let mut w2 = World::new();
    let rot = Quat::from_yaw_pitch(core::f64::consts::FRAC_PI_2, 0.0);
    let e = w2.spawn_with((Pose::new(Transform { pos: Vec3::new(0.0, 1.0, -3.0), rot, scale: [1.0; 3] }), Usable::boxed(Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.1, 0.1), "Hebel", "hebel").with_reach(5.0)));
    let g = Gaze::first_person(look(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, -1.0)));
    let t = pick(&w2, &g, None);
    c.check(t.is_some_and(|t| t.entity == e && near(t.anchor, Vec3::new(0.0, 1.0, -4.0), 1e-15) && (t.t - 3.0).abs() < 1e-12), || format!("turned: {:?}", t.map(|t| (t.anchor, t.t))));
    // a gaze that is not finite picks nothing
    let bad = View { eye: Vec3::new(f64::NAN, 0.0, 0.0), forward: Vec3::new(0.0, 0.0, -1.0), up: Vec3::Y };
    c.check(pick(&w2, &Gaze::first_person(bad), None).is_none(), || String::from("NaN eye"));
    let _ = UseShape::Sphere { center: Vec3::ZERO, radius: 1.0 };
}

fn ties(c: &mut Ctx) {
    // two balls the ray enters at the same t: the lower entity index; spawned the other way round, the same rule
    let g = Gaze::first_person(look(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)));
    let make = |order: [usize; 2]| {
        let mut w = World::new();
        let mut ids = [game::Entity::NONE; 2];
        let x = [0.05, -0.05];
        for &k in &order {
            ids[k] = w.spawn_with((Usable::sphere(Vec3::new(x[k], 0.0, -1.0), 0.1, "a", if k == 0 { "a" } else { "b" }),));
        }
        let t = pick(&w, &g, None).map(|t| t.entity);
        (t, ids)
    };
    let (t1, ids1) = make([0, 1]);
    let (t2, ids2) = make([1, 0]);
    c.check(t1 == Some(ids1[0]) && t2 == Some(ids2[1]), || format!("ties: {:?} {:?}", t1, t2));
    // priority before distance: a small high-priority thing behind a big one
    let mut w = World::new();
    let big = w.spawn_with((Usable::sphere(Vec3::new(0.0, 0.0, -1.0), 0.3, "Tisch", "tisch"),));
    let small = w.spawn_with((Usable::sphere(Vec3::new(0.0, 0.0, -1.5), 0.05, "Schlüssel", "schlüssel").with_priority(5),));
    let t = pick(&w, &g, None).map(|t| t.entity);
    c.check(t == Some(small), || format!("priority: {:?}", t));
    if let Some(mut u) = w.get_mut::<Usable>(small) {
        u.priority = 0;
    }
    let t = pick(&w, &g, None).map(|t| t.entity);
    c.check(t == Some(big), || format!("the nearer: {:?}", t));
    // the column's order changes (remove, insert): the same pick
    let u = w.remove::<Usable>(big);
    if let Some(u) = u {
        w.insert(big, u);
    }
    let t2 = pick(&w, &g, None).map(|t| t.entity);
    c.check(t2 == Some(big), || format!("after reordering: {:?}", t2));
}

fn rays(c: &mut Ctx) {
    let mut r = Rng::new(61);
    let (mut hits, mut misses, mut bad) = (0u32, 0u32, 0u32);
    let mut first = None;
    for i in 0..c.n(20_000) {
        let center = Vec3::new(r.range(-2.0, 2.0), r.range(-2.0, 2.0), r.range(-2.0, 2.0));
        let o = Vec3::new(r.range(-6.0, 6.0), r.range(-6.0, 6.0), r.range(-6.0, 6.0));
        let aim = center + Vec3::new(r.range(-1.5, 1.5), r.range(-1.5, 1.5), r.range(-1.5, 1.5));
        let Some(d) = (aim - o).try_normalize() else { continue };
        let sphere = i % 2 == 0;
        let (rad, half, rot) = (r.range(0.1, 1.2), Vec3::new(r.range(0.1, 1.0), r.range(0.1, 1.0), r.range(0.1, 1.0)), Quat::from_yaw_pitch(r.range(-3.0, 3.0), r.range(-1.5, 1.5)));
        // inside: the distance to the centre (ball), the largest coordinate over the half extent in the box's frame (box)
        let inside = |p: Vec3| -> f64 {
            if sphere {
                (p - center).length() / rad
            } else {
                let l = rot.inverse_rotate(p - center);
                (l.x.abs() / half.x).max(l.y.abs() / half.y).max(l.z.abs() / half.z)
            }
        };
        let got = if sphere { ray_sphere(o, d, center, rad) } else { ray_box(o, d, center, half, rot) };
        let ok = match got {
            Some(t) => {
                hits += 1;
                let p = o + d * t;
                let start_inside = inside(o) <= 1.0;
                let on = if start_inside { t == 0.0 } else { (inside(p) - 1.0).abs() < 1e-9 && inside(o + d * (t - 1e-6)) > 1.0 };
                on && t >= 0.0
            }
            None => {
                misses += 1;
                if sphere {
                    // the ray's nearest point to the centre lies outside
                    let tc = (center - o).dot(d).max(0.0);
                    (o + d * tc - center).length() > rad * (1.0 - 1e-12)
                } else {
                    // no point of the ray (to 20 m, every 5 mm) inside
                    (0..4000).all(|k| inside(o + d * (k as f64 * 0.005)) > 1.0 - 1e-12)
                }
            }
        };
        if !ok {
            bad += 1;
            first.get_or_insert_with(|| format!("{} {}: o {:?} d {:?} -> {:?}", if sphere { "ball" } else { "box" }, i, o, d, got));
        }
    }
    c.check(bad == 0 && hits > 0 && misses > 0, || format!("rays: {} hits, {} misses, {} wrong; first: {:?}", hits, misses, bad, first));
    let _: Vec<u8> = Vec::new();
}
