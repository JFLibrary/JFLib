// bake -- modeltool's .glb into game 1's .g1m (game1_core::map): `game1 --bake IN.glb OUT.g1m`, run by
// apps/game1/tools/content.py for every script in apps/game1/content.  The glTF is read with lib/gltf; the client
// and the server then read only the .g1m (no JFScript, no glTF at start-up).
//
// A node's name says what its part is (docs/GAME1.md, "Karte"):
//   "@NAME"              a marker: the box of its vertices under NAME ("spawn 90", "weg", "muendung"); not drawn,
//                        not collided
//   "NAME #deko"         drawn, not collided;  "NAME #unsichtbar" collided, not drawn;  "NAME #rand" with the rim
//                        light (a material of its own: "MATERIAL+rand")
// Way points ("@weg") are linked where a bot can walk straight from one to the other: a sphere of 0.3 m at 1 m
// above the feet passes, the ground along the line (a ray down every 0.5 m from 1.9 m above the line of the feet) is
// there and never rises or falls by more than 0.45 m between two samples (a step, not a wall or a ledge), and the
// movement itself gets there both ways (reaches: game1_core::movement::Mover run as the bots run, straight at the other
// point, nav::steer; from the point and from every place 0.9 m around it where a figure can stand, within 4 s).  Such a
// link is level ground (nav::LINK_WALK: its ends less than 0.3 m apart in height), stairs (the ground sampled every
// 5 cm rises in the link's direction by 8 cm or more at least three times and never falls by as much) or a ramp.  Only
// one way gets there and it goes down 0.6 m or more: a drop (nav::LINK_DROP, one way).  A drop also links a way point
// to one 0.6 to 4.5 m lower and at most 9 m away on the ground that no other link joins, where the movement gets there.
// Everything is computed from the glTF's f32 positions with lib/physics: the same file bakes to the same bytes.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::net::input::NetInput;
use game::net::predict::Movement;
use game::net::quant::axis_q;
use game1_core::map::{bounds_of, Marker, MaterialData, ModelData, PartData, MAT_RIM, PART_COLLIDE, PART_DRAW};
use game1_core::movement::{MoveState, Mover};
use game1_core::nav::{steer, LINK_DROP, LINK_KINDS, LINK_RAMP, LINK_STAIRS, LINK_WALK, REACH, REACH_UP};
use physics::{Filter, Iso, Shape, TriMesh, Vec3};

/// how far apart two way points may be linked (m)
const LINK_MAX: f64 = 26.0;
/// the largest rise or fall between two samples of the ground along a link (m)
const LINK_STEP: f64 = 0.45;
/// a link whose ends differ this much in height climbs (stairs or a ramp, m)
const CLIMB: f64 = 0.3;
/// the ground along a climbing link every FINE m: a stair's step rises STEP_EDGE or more between two samples, a ramp
/// of 45 degrees 0.05 m
const FINE: f64 = 0.05;
const STEP_EDGE: f64 = 0.08;
/// a drop: how far down (m), how far away on the ground (m); the ticks a test run of the movement may take (4 s)
const DROP_DOWN: (f64, f64) = (0.6, 4.5);
const DROP_FAR: f64 = 9.0;
const DROP_TICKS: u32 = 240;

/// a .glb's bytes -> the model or map
pub fn bake(glb: &[u8]) -> Result<ModelData, String> {
    let doc = gltf::load(glb, &mut |_| None, &gltf::Limits::DEFAULT).map_err(|e| format!("glTF: {:?}", e))?;
    let mut out = ModelData { name: doc.scenes.first().map(|s| s.name.clone()).unwrap_or_default(), ..ModelData::default() };
    let mut mats: Vec<(usize, bool)> = Vec::new();
    for node in &doc.nodes {
        let Some(mi) = node.mesh else { continue };
        let Some(mesh) = doc.meshes.get(mi) else { continue };
        let name = node.name.trim();
        if let Some(marker) = name.strip_prefix('@') {
            let pts: Vec<[f32; 3]> = mesh.primitives.iter().flat_map(|p| p.positions.iter().copied()).collect();
            let (min, max) = bounds_of(&pts);
            out.markers.push(Marker { name: String::from(marker.trim()), min, max });
            continue;
        }
        let mut words: Vec<&str> = Vec::new();
        let (mut flags, mut rim) = (PART_DRAW | PART_COLLIDE, false);
        for w in name.split(' ').filter(|w| !w.is_empty()) {
            match w {
                "#deko" => flags &= !PART_COLLIDE,
                "#unsichtbar" => flags &= !PART_DRAW,
                "#rand" => rim = true,
                t if t.starts_with('#') => return Err(format!("{}: unknown tag {}", name, t)),
                _ => words.push(w),
            }
        }
        let pname = words.join(" ");
        for (k, prim) in mesh.primitives.iter().enumerate() {
            let gm = prim.material.unwrap_or(usize::MAX);
            let mat = match mats.iter().position(|m| *m == (gm, rim)) {
                Some(i) => i,
                None => {
                    let (mname, c) = match doc.materials.get(gm) {
                        Some(m) => (m.name.clone(), [m.base_color_factor[0], m.base_color_factor[1], m.base_color_factor[2]]),
                        None => (String::from("grau"), [0.5, 0.5, 0.5]),
                    };
                    let mname = if rim { format!("{}+rand", mname) } else { mname };
                    out.materials.push(MaterialData { name: mname, color: c, flags: if rim { MAT_RIM } else { 0 } });
                    mats.push((gm, rim));
                    mats.len() - 1
                }
            };
            let n = if mesh.primitives.len() > 1 { format!("{} {}", pname, k) } else { pname.clone() };
            out.parts.push(PartData { name: n, material: mat as u16, flags, positions: prim.positions.clone(), normals: prim.normals.clone(), indices: prim.indices.clone() });
        }
    }
    out.links = links(&out)?;
    Ok(out)
}

/// the links between the way points and their kinds (see the module header)
fn links(m: &ModelData) -> Result<Vec<(u16, u16, u8)>, String> {
    let ways: Vec<usize> = (0..m.markers.len()).filter(|&k| m.markers[k].kind() == "weg").collect();
    if ways.is_empty() {
        return Ok(Vec::new());
    }
    let (p, i) = m.collision_soup();
    let mesh = TriMesh::new(&p, &i).map_err(|e| format!("the collision mesh: {:?}", e))?;
    let mut world = physics::World::new();
    world.add(Shape::mesh(mesh), Iso::IDENTITY);
    let ball = Shape::sphere(0.3);
    let up = Vec3::new(0.0, 1.0, 0.0);
    let mover = Mover::default();
    let mut out = Vec::new();
    for (x, &a) in ways.iter().enumerate() {
        for &b in &ways[x + 1..] {
            let (fa, fb) = (m.markers[a].foot(), m.markers[b].foot());
            let flat = Vec3::new(fb.x - fa.x, 0.0, fb.z - fa.z).length();
            if flat > LINK_MAX || flat < 0.5 {
                continue;
            }
            if world.cast(&ball, &Iso::at(fa + up), fb - fa, &Filter::ALL).is_some() {
                continue;
            }
            if !walkable(&world, fa, fb, flat) {
                continue;
            }
            // (the movement must get there: a corner of a block next to the line stops a figure the line does not)
            match (reaches(&world, &mover, fa, fb), reaches(&world, &mover, fb, fa)) {
                (true, true) => out.push((a as u16, b as u16, kind_of(&world, fa, fb, flat))),
                (true, false) if fa.y - fb.y >= DROP_DOWN.0 => out.push((a as u16, b as u16, LINK_DROP)),
                (false, true) if fb.y - fa.y >= DROP_DOWN.0 => out.push((b as u16, a as u16, LINK_DROP)),
                _ => {}
            }
        }
    }
    // the drops: down from a ledge where no other link goes
    for &a in &ways {
        for &b in &ways {
            let (fa, fb) = (m.markers[a].foot(), m.markers[b].foot());
            let flat = Vec3::new(fb.x - fa.x, 0.0, fb.z - fa.z).length();
            let down = fa.y - fb.y;
            let linked = out.iter().any(|l| (l.0 as usize, l.1 as usize) == (a, b) || (l.0 as usize, l.1 as usize) == (b, a));
            if a == b || down < DROP_DOWN.0 || down > DROP_DOWN.1 || flat > DROP_FAR || linked {
                continue;
            }
            if reaches(&world, &mover, fa, fb) {
                out.push((a as u16, b as u16, LINK_DROP));
            }
        }
    }
    Ok(out)
}

/// the ground's height under a point p of a line (a ray down from 1.9 m above it; None: no ground within 4 m)
fn ground(world: &physics::World, p: Vec3) -> Option<f64> {
    let top = p + Vec3::new(0.0, 1.9, 0.0);
    world.ray_cast(top, Vec3::new(0.0, -1.0, 0.0), 4.0, &Filter::ALL).map(|(_, hit)| top.y - hit.t)
}

/// a walkable link's kind: level, stairs (three steps or more the link's way in the ground every FINE m, none back) or a
/// ramp
fn kind_of(world: &physics::World, a: Vec3, b: Vec3, flat: f64) -> u8 {
    if (b.y - a.y).abs() < CLIMB {
        return LINK_WALK;
    }
    let way = if b.y > a.y { 1.0 } else { -1.0 };
    let n = (flat / FINE) as usize + 1;
    let (mut last, mut steps, mut back): (Option<f64>, u32, u32) = (None, 0, 0);
    for k in 0..=n {
        let y = ground(world, a + (b - a) * (k as f64 / n as f64));
        if let (Some(y), Some(l)) = (y, last) {
            if (y - l) * way >= STEP_EDGE {
                steps += 1;
            } else if (l - y) * way >= STEP_EDGE {
                back += 1;
            }
        }
        last = y.or(last);
    }
    if steps >= 3 && back == 0 { LINK_STAIRS } else { LINK_RAMP }
}

/// can a figure stand with its feet at p (the capsule free, the ground under it within LINK_STEP: a stair below a way
/// point that stands on the stairs' top)
fn stands(world: &physics::World, mover: &Mover, p: Vec3) -> bool {
    let mut hits = Vec::new();
    let centre = p + Vec3::new(0.0, 0.5 * mover.height(false) + 0.02, 0.0);
    world.overlap(&mover.shape(false), &Iso::at(centre), &Filter::ALL, &mut hits);
    hits.is_empty() && world.ray_cast(p + Vec3::new(0.0, 0.1, 0.0), Vec3::new(0.0, -1.0, 0.0), 0.1 + LINK_STEP, &Filter::ALL).is_some()
}

/// does a figure that runs straight at b (as a bot does) get there from a and from every place 0.9 m around a where it
/// can stand
fn reaches(world: &physics::World, mover: &Mover, a: Vec3, b: Vec3) -> bool {
    if !stands(world, mover, a) {
        return false;
    }
    let around = [Vec3::ZERO, Vec3::new(0.9, 0.0, 0.0), Vec3::new(-0.9, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.9), Vec3::new(0.0, 0.0, -0.9)];
    around.iter().map(|d| a + *d).filter(|s| *s == a || stands(world, mover, *s)).all(|s| run_to(world, mover, s, b))
}

/// a figure standing at `start` runs straight at `to` -> there (nav's reach, on the ground) within DROP_TICKS, never
/// more than a metre below both
pub fn run_to(world: &physics::World, mover: &Mover, start: Vec3, to: Vec3) -> bool {
    let low = start.y.min(to.y) - 1.0;
    let mut s = MoveState::at(start);
    for _ in 0..DROP_TICKS {
        let (mx, mz) = steer(0.0, s.feet(), to);
        let input = NetInput { move_x: axis_q(mx), move_z: axis_q(mz), ..NetInput::default() };
        s = mover.step(world, &s, &input, 1.0 / game1_core::rules::RATE as f64);
        let f = s.feet();
        if s.grounded() && Vec3::new(f.x - to.x, 0.0, f.z - to.z).length() < REACH && (f.y - to.y).abs() < REACH_UP {
            return true;
        }
        if f.y < low {
            return false;
        }
    }
    false
}

/// the ground along the line from a to b: there, and no rise or fall above LINK_STEP between two samples
fn walkable(world: &physics::World, a: Vec3, b: Vec3, flat: f64) -> bool {
    let n = (flat / 0.5) as usize + 1;
    let down = Vec3::new(0.0, -1.0, 0.0);
    let mut last: Option<f64> = None;
    for k in 0..=n {
        let t = k as f64 / n as f64;
        let p = a + (b - a) * t + Vec3::new(0.0, 1.9, 0.0);
        let Some((_, hit)) = world.ray_cast(p, down, 4.0, &Filter::ALL) else { return false };
        let y = p.y - hit.t;
        if last.is_some_and(|l| (y - l).abs() > LINK_STEP) {
            return false;
        }
        last = Some(y);
    }
    true
}

/// `game1 --bake IN OUT`: read, bake, write -> exit code
pub fn run(input: &str, output: &str) -> i32 {
    let Some(b) = plat::read_file(input) else {
        crate::out(&format!("bake: {} cannot be read\n", input));
        return 1;
    };
    match bake(&b) {
        Ok(m) => {
            let bytes = m.encode();
            // (read back: what was written is what the game reads)
            if ModelData::decode(&bytes).as_ref() != Ok(&m) {
                crate::out("bake: the file does not read back the same\n");
                return 1;
            }
            if !plat::write_file(output, &bytes) {
                crate::out(&format!("bake: {} cannot be written\n", output));
                return 1;
            }
            let tris: usize = m.parts.iter().map(|p| p.indices.len() / 3).sum();
            let kinds: Vec<usize> = (0..LINK_KINDS as u8).map(|k| m.links.iter().filter(|l| l.2 == k).count()).collect();
            crate::out(&format!(
                "bake: {} -> {} ({} bytes): {} materials, {} parts, {} triangles, {} markers, {} links (walk, stairs, ramp, drop: {:?})\n",
                input,
                output,
                bytes.len(),
                m.materials.len(),
                m.parts.len(),
                tris,
                m.markers.len(),
                m.links.len(),
                kinds
            ));
            0
        }
        Err(e) => {
            crate::out(&format!("bake: {}: {}\n", input, e));
            1
        }
    }
}
