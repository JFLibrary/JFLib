// selftest_motion -- (GAME2 quality round 2) the checks of the motion check (motion.rs, group motion): constructed
// figures with answers from closed formulas, each worked out here without the check's code: a two-bone cylinder with
// clean weights (a smooth blend over the joint, and the bone heat's own) finds nothing in a moderate bend and twist;
// the same with a fifth of the far end's weight on the moving bone drifts by 0.2 * sqrt(1/2 + 2 r²) when the joint
// bends 90 degrees (the far ring's point across the hinge, turned about the joint) and leaks 20 %; a twist of 90
// degrees keeps cos²(45°) = 1/2 of the cross-section at the ring of half weights (120 degrees: 1/4), linear blend
// skinning's candy wrapper; a box torso whose waist hangs 10 % on the arm drifts by the largest 0.1 * |R p - p| of
// its waist corners when the arm rises (R the arm's turn about the shoulder); a finger whose blend lies 1 cm beyond its
// joint; a finger bone that reaches 2 cm past the finger; a pose beyond a joint's range; an arm that the pose swings
// into the torso; the script's rules and their messages; the same result twice; the style sample's figure twice.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use geom::skin::{Bone, Skeleton, Weights};
use geom::{Affine, Mesh, Vec3};

use crate::host::{MaterialDef, Model, Part, PartSkin, PoseRot, SkelObj, SkinMode, SkinReq};
use crate::motion::{self, Allow, Kind, OwnPose, RangeRule, Rules};
use crate::selftest::Ctx;

/// a closed tube from a to b of radius r: `rings` rings of `seg` points (the first at angle `turn` degrees about the
/// axis), flat caps with a centre point each; (positions, triangles)
fn tube(a: Vec3, b: Vec3, r: f64, rings: usize, seg: usize, turn: f64) -> (Vec<Vec3>, Vec<u32>) {
    let axis = (b - a).normalize_or_zero();
    let (e1, e2) = crate::motiongeom::frame(axis);
    let mut pos = Vec::new();
    for i in 0..rings {
        let c = a + (b - a) * (i as f64 / (rings - 1) as f64);
        for k in 0..seg {
            let (s, co) = geom::math::sin_cos_deg(turn + 360.0 * k as f64 / seg as f64);
            pos.push(c + e1 * (r * co) + e2 * (r * s));
        }
    }
    let (c0, c1) = (pos.len() as u32, pos.len() as u32 + 1);
    pos.push(a);
    pos.push(b);
    let mut idx = Vec::new();
    let at = |i: usize, k: usize| (i * seg + k % seg) as u32;
    for i in 0..rings - 1 {
        for k in 0..seg {
            // (outward: counter-clockwise seen from outside)
            idx.extend_from_slice(&[at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i, k), at(i + 1, k + 1), at(i + 1, k)]);
        }
    }
    for k in 0..seg {
        idx.extend_from_slice(&[c0, at(0, k + 1), at(0, k)]);
        idx.extend_from_slice(&[c1, at(rings - 1, k), at(rings - 1, k + 1)]);
    }
    (pos, idx)
}

/// weights from a function of the position: per vertex (bone, weight) pairs
fn weights_of(pos: &[Vec3], f: &dyn Fn(Vec3) -> Vec<(u16, f64)>) -> Weights {
    let mut w = Weights::default();
    for &p in pos {
        let list = f(p);
        let (mut j, mut x) = ([0u16; 4], [0.0f64; 4]);
        let mut sorted = list.clone();
        sorted.retain(|e| e.1 > 0.0);
        sorted.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        for (k, e) in sorted.iter().take(4).enumerate() {
            j[k] = e.0;
            x[k] = e.1;
        }
        w.joints.push(j);
        w.weights.push(x);
    }
    w
}

fn bone(name: &str, parent: Option<usize>, head: [f64; 3], tail: [f64; 3]) -> Bone {
    Bone { name: String::from(name), parent, head: Vec3::new(head[0], head[1], head[2]), tail: Vec3::new(tail[0], tail[1], tail[2]), deform: true }
}

/// a model of skinned parts on one skeleton; `heat`: the parts count as weighted by the bone heat (their regions by
/// the bones they see)
fn figure(bones: Vec<Bone>, parts: Vec<(&str, (Vec<Vec3>, Vec<u32>), Weights)>, heat: bool) -> Model {
    let mut m = Model { uv_scale: 1.0, ..Model::default() };
    m.materials.push(MaterialDef { name: String::from("grau"), color: [0.6; 3], roughness: 0.8, metallic: 0.0, texture: None, alpha: 1.0 });
    m.skeletons.push(SkelObj { local: Skeleton::new(bones).unwrap_or_default(), place: Affine::IDENTITY });
    for (name, (pos, idx), w) in parts {
        let mesh = Mesh::from_triangles(pos, idx).unwrap_or_default();
        m.parts.push(Part { name: String::from(name), mesh, material: 0, own_uv: false, skin: Some(PartSkin { skel: 0, weights: w }) });
    }
    if heat {
        let names: Vec<String> = m.parts.iter().map(|p| p.name.clone()).collect();
        m.skins.push(SkinReq { skel: 0, parts: names, mode: SkinMode::Heat(geom::skin::Options::default()), at: script::Position::default() });
    }
    m
}

/// a pose of the script's form on skeleton 0
fn pose(name: &str, rot: Vec<(usize, [f64; 3])>) -> OwnPose {
    OwnPose { name: String::from(name), skel: 0, rot: rot.into_iter().map(|(b, e)| (b, PoseRot::Euler(e))).collect(), root: Vec3::ZERO, at: script::Position::default() }
}

/// the check of a model with these own poses only (no standard pose applies to these skeletons; the model's pose too)
fn run(m: &Model, mut rules: Rules, poses: Vec<OwnPose>) -> motion::Outcome {
    rules.poses = poses;
    motion::check(m, &rules, &crate::fit::Rules::default(), &[])
}

fn listed(m: &Model, o: &motion::Outcome) -> String {
    o.findings.iter().map(|f| crate::motionreport::line(m, o, f)).collect::<Vec<_>>().join(" | ")
}

/// the findings of a kind
fn of(o: &motion::Outcome, k: Kind) -> Vec<&motion::Finding> {
    o.findings.iter().filter(|f| f.kind == k).collect()
}

const R: f64 = 0.05;

/// the two-bone cylinder: a from y 0 to 0.5, b from 0.5 to 1, radius R, rings every 2.5 cm, 24 points a ring
fn cylinder(w: &dyn Fn(Vec3) -> Vec<(u16, f64)>, heat: bool) -> Model {
    let t = tube(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), R, 41, 24, 0.0);
    let ws = weights_of(&t.0, w);
    figure(vec![bone("a", None, [0.0, 0.0, 0.0], [0.0, 0.5, 0.0]), bone("b", Some(0), [0.0, 0.5, 0.0], [0.0, 1.0, 0.0])], vec![("arm", t, ws)], heat)
}

/// a smooth blend from a to b over 0.4 .. 0.6 (linear)
fn blend(p: Vec3) -> Vec<(u16, f64)> {
    let t = ((p.y - 0.4) / 0.2).clamp(0.0, 1.0);
    vec![(0, 1.0 - t), (1, t)]
}

pub fn motion_tests(c: &mut Ctx) {
    clean(c);
    leak(c);
    twist(c);
    torso(c);
    finger(c);
    into_torso(c);
    turned(c);
    script_rules(c);
    twice(c);
}

/// a clean limb: nothing in a bend of 60 degrees and a twist of 30 (linear blend skinning keeps cos 30° = 87 % and
/// cos² 15° = 93 % there), with a smooth blend and with the bone heat's weights
fn clean(c: &mut Ctx) {
    let m = cylinder(&blend, true);
    let o = run(&m, Rules::default(), vec![pose("beuge60", vec![(1, [60.0, 0.0, 0.0])]), pose("dreh30", vec![(1, [0.0, 30.0, 0.0])])]);
    c.check(o.findings.is_empty(), || format!("clean cylinder: want nothing, got {}", listed(&m, &o)));
    c.check(o.poses.len() == 3 && o.skipped.len() >= 20, || format!("clean cylinder: {} poses, {} skipped", o.poses.len(), o.skipped.len()));
    // the same with the bone heat's weights
    let mut h = cylinder(&blend, true);
    let mesh = h.parts[0].mesh.clone();
    let sk = h.skeletons[0].world();
    match geom::skin::weights(&mesh, &sk, &geom::skin::Options::default()) {
        Ok(w) => {
            h.parts[0].skin = Some(PartSkin { skel: 0, weights: w });
            let o = run(&h, Rules::default(), vec![pose("beuge60", vec![(1, [60.0, 0.0, 0.0])]), pose("dreh30", vec![(1, [0.0, 30.0, 0.0])])]);
            c.check(o.findings.is_empty(), || format!("heat cylinder: want nothing, got {}", listed(&h, &o)));
        }
        Err(e) => {
            c.check(false, || format!("heat cylinder: {}", e.message()));
        }
    }
}

/// a fifth of the far end's weight on b: drift 0.2 * sqrt(1/2 + 2 R²) in a bend of 90 degrees, a leak of 20 %
fn leak(c: &mut Ctx) {
    let m = cylinder(&|p: Vec3| if p.y <= 0.05 + 1e-9 { vec![(0, 0.8), (1, 0.2)] } else { blend(p) }, true);
    let o = run(&m, Rules::default(), vec![pose("beuge90", vec![(1, [90.0, 0.0, 0.0])])]);
    // the point (0, 0, ±R) of the first ring: q = p - (0, 0.5, 0) turned 90 degrees about x moves by
    // |(0, 0.5 ∓ R, -0.5 ∓ R)| = sqrt(1/2 + 2 R²)
    let want = 0.2 * geom::math::sqrt(0.5 + 2.0 * R * R);
    let d = of(&o, Kind::Drift);
    c.check(d.len() == 1, || format!("leak: want one drift, got {}", listed(&m, &o)));
    if let Some(f) = d.first() {
        c.check(f.region == 0, || format!("leak: region {}", f.region));
        c.check(geom::math::abs(f.amount - want) < 1e-9, || format!("leak: drift {} m, want {}", f.amount, want));
        c.check(f.bones.first().is_some_and(|b| b.0 == 1 && geom::math::abs(b.1 - 0.2) < 1e-12), || format!("leak: culprits {:?}", f.bones));
        c.check(f.at.y <= 0.05 + 1e-9, || format!("leak: the place {:?}", f.at));
    }
    let l = of(&o, Kind::Leak);
    c.check(l.len() == 1 && geom::math::abs(l[0].amount - 0.2) < 1e-12 && l[0].bones[0].0 == 1, || format!("leak: want a leak of 20 % on b, got {}", listed(&m, &o)));
    // the distance of the far ring's points to b: sqrt(0.5² + R²) at the first ring
    if let Some(f) = l.first() {
        c.check(geom::math::abs(f.base - geom::math::sqrt(0.25 + R * R)) < 1e-9, || format!("leak: distance {} m", f.base));
    }
    // (the far end's edges stretch, its triangles flip and fold where it leaves the rest of a: consequences; the moved
    // part follows its bone)
    c.check(of(&o, Kind::Lag).is_empty() && of(&o, Kind::Collapse).is_empty(), || format!("leak: no lag, no collapse, got {}", listed(&m, &o)));
    // the script lets the region drift and leak that far: the drift's tolerance is the allowance (no drift), the leak
    // is allowed (one exempted)
    let mut rules = Rules::default();
    rules.allows.push(Allow { bones: vec![String::from("a")], kinds: Kind::Drift.bit() | Kind::Leak.bit(), amount: 0.25, at: script::Position::default() });
    let o = run(&m, rules, vec![pose("beuge90", vec![(1, [90.0, 0.0, 0.0])])]);
    c.check(o.findings.iter().all(|f| f.kind != Kind::Drift && f.kind != Kind::Leak) && o.exempted == 1, || format!("leak allowed: {} exempted, got {}", o.exempted, listed(&m, &o)));
    // the far end hangs mostly on b (60 %): by its weights it would be b's region and lag behind b; by where it lies
    // it is a's and drifts by 0.6 * sqrt(1/2 + 2 R²)
    let m2 = cylinder(&|p: Vec3| if p.y <= 0.05 + 1e-9 { vec![(0, 0.4), (1, 0.6)] } else { blend(p) }, true);
    let o = run(&m2, Rules::default(), vec![pose("beuge90", vec![(1, [90.0, 0.0, 0.0])])]);
    let d = of(&o, Kind::Drift);
    c.check(d.len() == 1 && d[0].region == 0 && geom::math::abs(d[0].amount - 3.0 * want) < 1e-9 && of(&o, Kind::Lag).is_empty(), || format!("mostly on b: want a drift of a, got {}", listed(&m2, &o)));
    let l = of(&o, Kind::Leak);
    c.check(l.len() == 1 && l[0].region == 0 && geom::math::abs(l[0].amount - 0.6) < 1e-12, || format!("mostly on b: want a leak of 60 % in a, got {}", listed(&m2, &o)));
    // a smaller allowance names the rule
    let mut rules = Rules::default();
    rules.allows.push(Allow { bones: vec![String::from("*")], kinds: Kind::Drift.bit(), amount: 0.1, at: script::Position { file: String::from("r.jfs"), line: 7, col: 1 } });
    let o = run(&m, rules, vec![pose("beuge90", vec![(1, [90.0, 0.0, 0.0])])]);
    let d = of(&o, Kind::Drift);
    c.check(d.len() == 1 && d[0].limit.as_ref().is_some_and(|l| l.0 == 0.1 && l.1.line == 7), || format!("leak, small allowance: {}", listed(&m, &o)));
}

/// a twist of 90 degrees: the ring of half weights keeps cos²(45°) = 1/2, linear blend skinning's limit; 120 degrees
/// keeps cos²(60°) = 1/4; 30 degrees nothing (cos² 15° = 0.933)
fn twist(c: &mut Ctx) {
    let m = cylinder(&blend, false);
    for (deg, want) in [(90.0, 0.5), (120.0, 0.75)] {
        let o = run(&m, Rules::default(), vec![pose("dreh", vec![(1, [0.0, deg, 0.0])])]);
        let t = of(&o, Kind::Twist);
        c.check(t.len() == 1, || format!("twist {}: want one, got {}", deg, listed(&m, &o)));
        if let Some(f) = t.first() {
            c.check(geom::math::abs(f.amount - want) < 1e-9, || format!("twist {}: lost {}, want {}", deg, f.amount, want));
            c.check(geom::math::abs(f.base - (1.0 - want)) < 1e-12 && f.note == 1, || format!("twist {}: the limit {} note {}", deg, f.base, f.note));
            c.check(geom::math::abs(f.angle - deg) < 1e-9 && geom::math::abs(f.at.y - 0.5) < 1e-12, || format!("twist {}: angle {} at {:?}", deg, f.angle, f.at));
        }
        c.check(of(&o, Kind::Collapse).is_empty(), || format!("twist {}: no bend collapse, got {}", deg, listed(&m, &o)));
    }
    // a bend of 120 degrees: cos 60° = 1/2 at the ring of half weights (in the plane across the limb turned halfway)
    let o = run(&m, Rules::default(), vec![pose("beuge", vec![(1, [120.0, 0.0, 0.0])])]);
    let k = of(&o, Kind::Collapse);
    c.check(k.len() == 1 && geom::math::abs(k[0].amount - 0.5) < 1e-9 && k[0].note == 1, || format!("bend 120: want a collapse of 50 %, got {}", listed(&m, &o)));
}

/// a box torso (a square tube) whose waist hangs 10 % on the arm: raising the arm 90 degrees about z drifts the waist
/// by 0.1 * |R (p - s) - (p - s)| at its farthest corner (s the shoulder)
fn torso_model() -> (Model, Vec<Vec3>) {
    let body = tube(Vec3::new(0.0, 0.9, 0.0), Vec3::new(0.0, 1.45, 0.0), 0.15, 23, 4, 45.0);
    let arm = tube(Vec3::new(0.16, 1.35, 0.0), Vec3::new(0.6, 1.35, 0.0), 0.04, 12, 16, 0.0);
    let wb = weights_of(&body.0, &|p: Vec3| if p.y < 1.0 { vec![(0, 0.9), (1, 0.1)] } else { vec![(0, 1.0)] });
    let wa = weights_of(&arm.0, &|_| vec![(1, 1.0)]);
    let waist: Vec<Vec3> = body.0.iter().copied().filter(|p| p.y < 1.0).collect();
    (figure(vec![bone("spine", None, [0.0, 0.9, 0.0], [0.0, 1.45, 0.0]), bone("arm", Some(0), [0.16, 1.35, 0.0], [0.6, 1.35, 0.0])], vec![("rumpf", body, wb), ("arm", arm, wa)], false), waist)
}

fn torso(c: &mut Ctx) {
    let (m, waist) = torso_model();
    let o = run(&m, Rules::default(), vec![pose("hoch", vec![(1, [0.0, 0.0, 90.0])])]);
    // the reference: the turn about z through the shoulder, by its matrix
    let s = Vec3::new(0.16, 1.35, 0.0);
    let mut want = 0.0f64;
    for p in &waist {
        let q = *p - s;
        let turned = Vec3::new(-q.y, q.x, q.z);
        want = want.max(0.1 * (turned - q).length());
    }
    let d = of(&o, Kind::Drift);
    c.check(d.len() == 1, || format!("torso: want one drift, got {}", listed(&m, &o)));
    if let Some(f) = d.first() {
        c.check(f.region == 0 && f.bones.first().is_some_and(|b| b.0 == 1), || format!("torso: region {} culprits {:?}", f.region, f.bones));
        c.check(geom::math::abs(f.amount - want) < 1e-9, || format!("torso: drift {} m, want {}", f.amount, want));
        c.check(f.at.y < 1.0, || format!("torso: the place {:?}", f.at));
    }
    c.check(of(&o, Kind::Lag).is_empty(), || format!("torso: no lag, got {}", listed(&m, &o)));
}

/// a finger along y: its blend from the first to the second phalanx lies 1 cm beyond the joint (at 4 instead of 3 cm),
/// its last bone reaches 2 cm past the tip; a pose bends the second phalanx 50 degrees where the script allows 30
fn finger_model() -> (Model, Rules) {
    let r = 0.008;
    let t = tube(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.07, 0.0), r, 71, 16, 0.0);
    let w = weights_of(&t.0, &|p: Vec3| {
        let a = ((p.y - 0.035) / 0.01).clamp(0.0, 1.0);
        let b = ((p.y - 0.045) / 0.01).clamp(0.0, 1.0);
        vec![(0, 1.0 - a), (1, a - b), (2, b)]
    });
    let bones = vec![bone("index_01_l", None, [0.0, 0.0, 0.0], [0.0, 0.03, 0.0]), bone("index_02_l", Some(0), [0.0, 0.03, 0.0], [0.0, 0.05, 0.0]), bone("index_03_l", Some(1), [0.0, 0.05, 0.0], [0.0, 0.09, 0.0])];
    let mut rules = Rules::default();
    rules.ranges.push(RangeRule { bones: vec![String::from("index_02_*")], bend: 30.0, back: f64::NAN, side: f64::NAN, twist: f64::NAN, at: script::Position::default() });
    (figure(bones, vec![("finger", t, w)], true), rules)
}

fn finger(c: &mut Ctx) {
    let (m, rules) = finger_model();
    let o = run(&m, rules, vec![pose("krumm", vec![(1, [50.0, 0.0, 0.0])])]);
    let j: Vec<&motion::Finding> = of(&o, Kind::Joint).into_iter().filter(|f| f.region == 1).collect();
    c.check(j.len() == 1, || format!("finger: want the blend beside the joint, got {}", listed(&m, &o)));
    if let Some(f) = j.first() {
        // (the points of 35 to 65 % lie at 9, 10 and 11 mm beyond the joint: their median 10 mm)
        c.check(geom::math::abs(f.amount - 0.01) < 1e-9 && f.note == 0, || format!("finger: offset {} m note {}", f.amount, f.note));
    }
    // the last bone: its surface ends 2 cm before its tail (it is 4 cm long), and it lies 1 cm out at three quarters
    let b: Vec<&motion::Finding> = of(&o, Kind::Bone).into_iter().filter(|f| f.region == 2).collect();
    let short = b.iter().find(|f| f.note == 0);
    let out = b.iter().find(|f| f.note == 2);
    c.check(short.is_some_and(|f| geom::math::abs(f.amount - 0.02) < 1e-9), || format!("finger: want the bone 20 mm past the tip, got {}", listed(&m, &o)));
    c.check(out.is_some_and(|f| geom::math::abs(f.amount - 0.01) < 1e-9 && geom::math::abs(f.angle - 0.75) < 1e-12), || format!("finger: want the bone 10 mm outside, got {}", listed(&m, &o)));
    let g = of(&o, Kind::Range);
    c.check(g.len() == 1 && g[0].region == 1 && geom::math::abs(g[0].amount - 50.0) < 1e-9 && g[0].base == 30.0, || format!("finger: want a bend of 50 beyond 30 degrees, got {}", listed(&m, &o)));
}

/// an arm the pose swings down along the torso: 3 cm of its 4 cm thickness into a torso of radius 0.15 (its axis 16 cm
/// from the torso's)
fn into_torso_model() -> Model {
    let body = tube(Vec3::new(0.0, 0.6, 0.0), Vec3::new(0.0, 1.45, 0.0), 0.15, 35, 48, 0.0);
    let arm = tube(Vec3::new(0.16, 1.35, 0.0), Vec3::new(0.76, 1.35, 0.0), 0.04, 25, 24, 0.0);
    let wb = weights_of(&body.0, &|_| vec![(0, 1.0)]);
    let wa = weights_of(&arm.0, &|_| vec![(1, 1.0)]);
    let mut m = figure(vec![bone("spine", None, [0.0, 0.6, 0.0], [0.0, 1.45, 0.0]), bone("arm", Some(0), [0.16, 1.35, 0.0], [0.76, 1.35, 0.0])], vec![("rumpf", body, wb), ("arm", arm, wa)], false);
    m.surfaces.push(vec![String::from("rumpf"), String::from("arm")]);
    m
}

fn into_torso(c: &mut Ctx) {
    let m = into_torso_model();
    let o = run(&m, Rules::default(), vec![pose("runter", vec![(1, [0.0, 0.0, -90.0])])]);
    let s = of(&o, Kind::SelfHit);
    c.check(s.len() == 1, || format!("arm into torso: want one, got {}", listed(&m, &o)));
    if let Some(f) = s.first() {
        // (the polygons: the torso's 48-gon lies up to 0.15 (1 - cos 3.75°) = 0.3 mm inside its circle)
        c.check(geom::math::abs(f.amount - 0.03) < 0.0015, || format!("arm into torso: {} m deep, want 0.03", f.amount));
        c.check((f.region == 1 && f.other == Some(0)) || (f.region == 0 && f.other == Some(1)), || format!("arm into torso: regions {} {:?}", f.region, f.other));
    }
}

/// the model placed in the world by `place` (its parts' points moved, its skeleton placed): as a scene places a figure
fn placed(m: &Model, place: &Affine) -> Model {
    let mut out = m.clone();
    for p in &mut out.parts {
        p.mesh = p.mesh.transformed(place);
    }
    for s in &mut out.skeletons {
        s.place = place.then_after(&s.place);
    }
    out
}

/// what a run found, to compare: (kind, pose, region, other, variant, count, amount)
#[allow(clippy::type_complexity)]
fn found(o: &motion::Outcome) -> Vec<(Kind, String, u32, Option<u32>, u8, usize, f64)> {
    o.findings.iter().map(|f| (f.kind, o.poses[f.pose].name.clone(), f.region, f.other, f.note, f.count, f.amount)).collect()
}

/// The same figure turned in the world: every case above (a leak, a twist and a bend, a torso, a finger, an arm into
/// the torso) turned about y by 15, 28, 45 and 90 degrees and moved as the style sample's figure stands finds the same,
/// every amount within 1e-6 of the one at 0 degrees (the measures work in the figure's own frame)
fn turned(c: &mut Ctx) {
    let leak = cylinder(&|p: Vec3| if p.y <= 0.05 + 1e-9 { vec![(0, 0.8), (1, 0.2)] } else { blend(p) }, true);
    let clean = cylinder(&blend, false);
    let (torso, _) = torso_model();
    let (finger, frules) = finger_model();
    let arm = into_torso_model();
    #[allow(clippy::type_complexity)]
    let cases: Vec<(&str, &Model, Rules, Vec<OwnPose>)> = vec![
        ("leak", &leak, Rules::default(), vec![pose("beuge90", vec![(1, [90.0, 0.0, 0.0])]), pose("dreh90", vec![(1, [0.0, 90.0, 0.0])])]),
        ("bend", &clean, Rules::default(), vec![pose("beuge120", vec![(1, [120.0, 0.0, 0.0])]), pose("dreh120", vec![(1, [0.0, 120.0, 0.0])])]),
        ("torso", &torso, Rules::default(), vec![pose("hoch", vec![(1, [0.0, 0.0, 90.0])])]),
        ("finger", &finger, frules, vec![pose("krumm", vec![(1, [50.0, 0.0, 0.0])])]),
        ("arm", &arm, Rules::default(), vec![pose("runter", vec![(1, [0.0, 0.0, -90.0])])]),
    ];
    for (name, m, rules, poses) in cases {
        let base = found(&run(m, rules.clone(), poses.clone()));
        c.check(!base.is_empty(), || format!("turned {name}: nothing found at 0 degrees"));
        for deg in [15.0, 28.0, 45.0, 90.0] {
            let place = Affine::translation(Vec3::new(-3.2, 0.0, 1.25)).then_after(&Affine::rotation(geom::Axis::Y, deg));
            let t = placed(m, &place);
            let got = found(&run(&t, rules.clone(), poses.clone()));
            let same = got.len() == base.len() && got.iter().zip(&base).all(|(x, y)| (x.0, &x.1, x.2, x.3, x.4, x.5) == (y.0, &y.1, y.2, y.3, y.4, y.5) && geom::math::abs(x.6 - y.6) <= 1e-6);
            c.check(same, || format!("turned {name} by {deg} degrees: {:?}, at 0 degrees {:?}", got, base));
        }
    }
}

/// the script's side: the four functions record what they state, a wrong kind or name is an error with the choices,
/// model.expect_motion makes the check the model's
fn script_rules(c: &mut Ctx) {
    let src = [
        r#"model.add(geom.box(1, 1, 1), "grau", "k")"#,
        r#"let sk = rig.skeleton([{name: "a", head: [0, 0, 0], tail: [0, 0.5, 0]}, {name: "b", parent: "a", head: [0, 0.5, 0], tail: [0, 1, 0]}])"#,
        r#"model.motion_pose("winken", sk, {b: [0, 0, 40], a: {aim: [1, 1, 0]}})"#,
        r#"model.joint_range(["b", "c*"], 90, twist: 20)"#,
        r#"model.motion_allow("a", ["drift", "collapse"], 0.01)"#,
        r#"model.motion_allow("b", "self")"#,
        r#"model.expect_motion(drift: 0.002, poses: ["arm_*", "winken"])"#,
    ]
    .join("\n");
    let src = src.as_str();
    let mut loader = |_: &str| -> Result<String, String> { Err(String::from("die Datei gibt es nicht")) };
    let r = crate::run::run_script("m.jfs", src, &[], &mut loader);
    c.check(r.ok(), || format!("rules script failed: {:?}", r.problems.iter().map(|p| p.message.clone()).collect::<Vec<_>>()));
    let mr = &r.model.motion;
    c.check(mr.poses.len() == 1 && mr.poses[0].name == "winken" && mr.poses[0].rot.len() == 2, || format!("motion_pose: {:?}", mr.poses));
    c.check(mr.ranges.len() == 1 && mr.ranges[0].bend == 90.0 && mr.ranges[0].twist == 20.0 && mr.ranges[0].back.is_nan() && mr.ranges[0].bones.len() == 2, || format!("joint_range: {:?}", mr.ranges));
    c.check(mr.allows.len() == 2 && mr.allows[0].kinds == Kind::Drift.bit() | Kind::Collapse.bit() && mr.allows[0].amount == 0.01 && mr.allows[1].amount == f64::INFINITY, || format!("motion_allow: {:?}", mr.allows));
    c.check(mr.expect.as_ref().is_some_and(|e| e.drift == 0.002 && e.falloff == motion::FALLOFF && e.poses.len() == 2), || format!("expect_motion: {:?}", mr.expect));
    let opt = motion::Options::of(mr, &[]);
    c.check(opt.wants("arm_side_l") && opt.wants("winken") && opt.wants("rest") && !opt.wants("fist_l"), || String::from("expect_motion: the poses it takes"));
    let opt = motion::Options::of(mr, &[String::from("fist_*")]);
    c.check(opt.wants("fist_l") && !opt.wants("winken"), || String::from("--posen narrows the poses"));
    // the messages
    for (bad, want) in [
        ("model.motion_allow(\"a\", \"drfit\")", "eine Art \"drfit\" gibt es nicht (es gibt: drift, lag, leak"),
        ("model.motion_pose(\"rest\", sk, {})", "den Namen \"rest\" hat schon eine Pose der Prüfung"),
        ("model.motion_pose(\"x y\", sk, {})", "name muss ein Name aus Buchstaben"),
        ("model.joint_range(\"b\", 200)", "die Winkel zwischen 0 und 180 Grad"),
        ("model.expect_motion(collapse: 1.5)", "collapse zwischen 0 und 1"),
        ("model.motion_pose(\"p\", sk, {z: [1, 2, 3]})", "\"z\" gibt es im Skelett nicht"),
    ] {
        let s = format!("model.add(geom.box(1, 1, 1), \"grau\", \"k\")\nlet sk = rig.skeleton([{{name: \"a\", head: [0, 0, 0], tail: [0, 1, 0]}}])\n{}\n", bad);
        let r = crate::run::run_script("m.jfs", &s, &[], &mut loader);
        let text: String = r.problems.iter().map(|p| p.message.clone()).collect::<Vec<_>>().join(" | ");
        c.check(!r.ok() && text.contains(want), || format!("{}: want \"{}\", got \"{}\"", bad, want, text));
    }
    // --regeln: a file of motion rules alone
    let rules = "model.motion_allow(\"spine_*\", \"drift\", 0.02)\nmodel.joint_range(\"forearm_*\", 100)\n";
    match crate::run::run_rules_all("r.jfs", rules, &mut loader) {
        Ok((_, m)) => {
            c.check(m.allows.len() == 1 && m.ranges.len() == 1, || format!("rules file: {:?}", m));
        }
        Err(e) => {
            c.check(false, || format!("rules file: {}", e));
        }
    }
}

/// the same answers twice: a constructed case and the style sample's figure (a few poses: rest, an arm, a fist, the
/// greeting), the fingerprint and every line
fn twice(c: &mut Ctx) {
    let m = cylinder(&|p: Vec3| if p.y <= 0.05 + 1e-9 { vec![(0, 0.8), (1, 0.2)] } else { blend(p) }, true);
    let p = || vec![pose("beuge90", vec![(1, [90.0, 0.0, 0.0])]), pose("dreh90", vec![(1, [0.0, 90.0, 0.0])])];
    let (a, b) = (run(&m, Rules::default(), p()), run(&m, Rules::default(), p()));
    c.check(crate::motionreport::fingerprint(&a) == crate::motionreport::fingerprint(&b) && listed(&m, &a) == listed(&m, &b), || String::from("twice: the cylinder differs"));
    if c.quick {
        return;
    }
    let Some(&(name, src)) = crate::stilprobe::ASSETS.iter().find(|a| a.0 == "figur.jfs") else { return };
    let mut loader = crate::stilprobe::loader;
    let r = crate::run::run_script(name, src, &[], &mut loader);
    if !c.check(r.ok(), || String::from("the figure failed to build")) {
        return;
    }
    let filter: Vec<String> = ["rest", "arm_up_l", "fist_r", "modell"].iter().map(|s| s.to_string()).collect();
    let rules = r.model.motion.clone();
    let x = motion::check(&r.model, &rules, &r.model.fit, &filter);
    let y = motion::check(&r.model, &rules, &r.model.fit, &filter);
    c.check(x.poses.len() == 4 && x.bodies.len() == 1 && x.bodies[0].names.len() == 56, || format!("the figure: {} poses, {} bodies", x.poses.len(), x.bodies.len()));
    c.check(crate::motionreport::fingerprint(&x) == crate::motionreport::fingerprint(&y) && listed(&r.model, &x) == listed(&r.model, &y), || String::from("twice: the figure differs"));
}
