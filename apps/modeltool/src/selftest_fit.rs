// selftest_fit -- (GAME2 quality round) the checks of the fit check (fit.rs, group fit): constructed models with
// answers known by hand (a bar 3 mm above a plate floats with a gap of 3 mm, a bar pushed 20 mm into a plate goes 20
// mm deep, a frame put together right gives nothing, a cube in a cube is hidden 0.4 m deep, two boxes in one place
// lie on each other, a wall with an empty opening, a muntin that stops short of the post), the same turned about a
// slanted axis and mirrored, a posed figure whose arm the pose swings into a block; the depth against a brute-force
// reference on random small pairs (every point of a fine grid, every triangle, the inside by refs.rs' parity of four
// rays: nothing shared with fitgeom's trees); the distance of the tree against every pair of triangles; the rules of
// a script (allow with and without a depth, exempt, expect_fit, a rules file) and their messages; the same result
// twice.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use geom::{Mesh, Vec3};

use crate::fit::{self, Kind, Outcome};
use crate::fitgeom::{self, Mesh3, Tri};
use crate::run;
use crate::selftest::{Ctx, Rng};

/// run a script (no modules) and check its model; (the run, the outcome, the problems as text)
fn fit_of(src: &str) -> (run::Run, Option<Outcome>, String) {
    let mut loader = |_: &str| -> Result<String, String> { Err(String::from("die Datei gibt es nicht")) };
    let r = run::run_script("fit.jfs", src, &[], &mut loader);
    let sources = alloc::vec![(String::from("fit.jfs"), String::from(src))];
    let text: String = r.problems.iter().map(|p| run::format_problem(p, &sources)).collect();
    if !r.ok() {
        return (r, None, text);
    }
    let meshes = crate::skinning::posed_meshes(&r.model);
    let o = fit::check(&r.model, &meshes, &r.model.fit);
    (r, Some(o), text)
}

/// the findings as lines (for a failure's message)
fn listed(r: &run::Run, o: &Outcome) -> String {
    o.findings.iter().map(|f| fit::line(&r.model, f)).collect::<Vec<_>>().join(" | ")
}

/// the kinds of the findings, in order
fn kinds(o: &Outcome) -> Vec<Kind> {
    o.findings.iter().map(|f| f.kind).collect()
}

/// one finding of this kind between parts named a and b (b None: no other part), its amount within `tol` of `want`
fn one(c: &mut Ctx, what: &str, src: &str, kind: Kind, a: &str, b: Option<&str>, want: f64, tol: f64) -> Option<Outcome> {
    let (r, o, text) = fit_of(src);
    let Some(o) = o else {
        c.check(false, || format!("{what}: the script failed: {text}"));
        return None;
    };
    let ok = o.findings.len() == 1 && o.findings[0].kind == kind;
    if !c.check(ok, || format!("{what}: want one {:?}, got {}: {}", kind, o.findings.len(), listed(&r, &o))) {
        return Some(o);
    }
    let f = &o.findings[0];
    let names = (r.model.parts[f.a as usize].name.as_str(), f.b.map(|p| r.model.parts[p as usize].name.as_str()));
    // (either order: the smaller piece is named first)
    let same = names == (a, b) || (b.is_some() && names == (b.unwrap_or(""), Some(a)));
    c.check(same, || format!("{what}: parts {:?}, want {} and {:?}", names, a, b));
    c.check(geom::math::abs(f.amount - want) <= tol, || format!("{what}: {} m, want {} (within {})", f.amount, want, tol));
    Some(o)
}

/// nothing found
fn none(c: &mut Ctx, what: &str, src: &str) {
    let (r, o, text) = fit_of(src);
    match o {
        Some(o) => {
            c.check(o.findings.is_empty(), || format!("{what}: want nothing, got {}", listed(&r, &o)));
        }
        None => {
            c.check(false, || format!("{what}: the script failed: {text}"));
        }
    }
}

/// a script with the same parts turned by `deg` about the slanted axis (1, 2, 3) and moved, or mirrored along x
fn turned(body: &str, how: &str) -> String {
    // each `model.add(M, ...)` of `body` becomes model.add(t(M), ...)
    let mut s = format!("fn t(m) {{ return m{} }}\n", how);
    for l in body.lines() {
        if let Some(rest) = l.strip_prefix("model.add(") {
            let (m, tail) = rest.split_once(", \"").unwrap_or((rest, ""));
            s.push_str(&format!("model.add(t({}), \"{}\n", m, tail));
        } else {
            s.push_str(l);
            s.push('\n');
        }
    }
    s
}

// ---------------------------------------------------------------- the brute-force reference

/// the distance from p to a triangle, computed another way than fitgeom (Ericson's regions): the foot in the plane
/// when it lies inside (by the signs of the three edge functions), else the nearest of the three edges (each a
/// clamped projection)
fn point_tri(p: Vec3, t: &Tri) -> f64 {
    let n = (t[1] - t[0]).cross(t[2] - t[0]);
    let nl = n.length();
    let seg = |a: Vec3, b: Vec3| -> f64 {
        let ab = b - a;
        let s = if ab.length_sq() > 0.0 { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
        (p - (a + ab * s)).length()
    };
    let edges = seg(t[0], t[1]).min(seg(t[1], t[2])).min(seg(t[2], t[0]));
    if nl == 0.0 {
        return edges;
    }
    let u = n * (1.0 / nl);
    let h = (p - t[0]).dot(u);
    let foot = p - u * h;
    let inside = (0..3).all(|k| (t[(k + 1) % 3] - t[k]).cross(foot - t[k]).dot(n) >= 0.0);
    if inside { geom::math::abs(h) } else { edges }
}

/// The deepest point of a's surface inside b by brute force: a's triangles on a grid of `step` (barycentric, every
/// triangle the same way), each point's distance to every triangle of b, inside by refs.rs (four rays, every
/// triangle; a point it cannot decide is left out)
fn brute_depth(a: &[Tri], b: &Mesh, step: f64) -> f64 {
    let bt: Vec<Tri> = (0..b.triangle_count()).map(|t| b.corners(t)).collect();
    let mut best: f64 = 0.0;
    for t in a {
        let l = (t[1] - t[0]).length().max((t[2] - t[0]).length()).max((t[2] - t[1]).length());
        let n = ((l / step) as usize).clamp(1, 400);
        for i in 0..=n {
            for j in 0..=(n - i) {
                let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
                let p = t[0] + (t[1] - t[0]) * u + (t[2] - t[0]) * v;
                let d = bt.iter().map(|q| point_tri(p, q)).fold(f64::INFINITY, f64::min);
                if d > best && crate::refs::inside_mesh(b, p) == Some(true) {
                    best = d;
                }
            }
        }
    }
    best
}

/// a random box turned about a random axis and moved
fn random_box(rng: &mut Rng, centre: Vec3, size: f64) -> Mesh {
    let (w, h, d) = (rng.range(0.3, 1.0) * size, rng.range(0.3, 1.0) * size, rng.range(0.3, 1.0) * size);
    let m = geom::cuboid(w, h, d).unwrap().translated(Vec3::new(0.0, -h * 0.5, 0.0));
    let axis = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)).normalize_or_zero();
    let a = geom::Affine::rotation_about(if axis.length() > 0.0 { axis } else { Vec3::Y }, rng.range(0.0, 180.0)).unwrap_or(geom::Affine::IDENTITY);
    m.transformed(&a).translated(centre)
}

fn tris_of(m: &Mesh) -> Vec<Tri> {
    (0..m.triangle_count()).map(|t| m.corners(t)).collect()
}

pub fn fit_tests(c: &mut Ctx) {
    // ---- constructed cases, answers by hand
    let plate = "model.add(geom.box(0.4, 0.02, 0.4), \"grau\", \"platte\")\n";
    // a bar 3 mm above a plate: it floats, 3 mm from the plate
    let floating = format!("{plate}model.add(geom.box(0.05, 0.3, 0.05).move(0, 0.023, 0), \"grau\", \"stab\")\n");
    one(c, "bar 3 mm above a plate", &floating, Kind::Floats, "stab", Some("platte"), 0.003, 1e-9);
    // a bar pushed 20 mm into a plate 60 mm thick: 20 mm deep (its lower corners)
    let pushed = "model.add(geom.box(0.4, 0.06, 0.4), \"grau\", \"platte\")\nmodel.add(geom.box(0.04, 0.3, 0.04).move(0.05, 0.04, -0.03), \"grau\", \"stab\")\n";
    one(c, "bar 20 mm into a plate", pushed, Kind::Penetrates, "stab", Some("platte"), 0.02, 1e-9);
    // a frame put together right: sill, head, two posts between them, standing on the ground; posts touch both ends
    let frame = "let w = 0.8\nlet h = 1.2\nlet r = 0.055\nmodel.add(geom.box(w, r, 0.07), \"grau\", \"rahmen\")\nmodel.add(geom.box(w, r, 0.07).move(0, h - r, 0), \"grau\", \"rahmen\")\nmodel.add(geom.box(r, h - 2 * r, 0.07).move(-w / 2 + r / 2, r, 0), \"grau\", \"rahmen\")\nmodel.add(geom.box(r, h - 2 * r, 0.07).move(w / 2 - r / 2, r, 0), \"grau\", \"rahmen\")\nmodel.add(geom.box(w - 2 * r, 0.022, 0.03).move(0, h / 2, 0.02), \"grau\", \"sprosse\")\n";
    none(c, "a frame put together right", frame);
    // the same frame with the posts made as the style sample made them (rotate_z(90) of a box centred in x: half a
    // length too low): the posts go 0.545 m into the ground and through the sill
    let shifted = "let w = 0.8\nlet h = 1.2\nlet r = 0.055\nmodel.add(geom.box(3, 2, 3).move(0, -2, 0), \"grau\", \"boden\")\nmodel.add(geom.box(w, r, 0.07), \"grau\", \"rahmen\")\nmodel.add(geom.box(w, r, 0.07).move(0, h - r, 0), \"grau\", \"rahmen\")\nmodel.add(geom.box(h - 2 * r, r, 0.07).rotate_z(90).move(-w / 2 + r, r, 0), \"grau\", \"pfosten\")\nmodel.allow(\"rahmen\", \"rahmen\")\n";
    let (r, o, text) = fit_of(shifted);
    match o {
        Some(o) => {
            let pen = o.findings.iter().filter(|f| f.kind == Kind::Penetrates).count();
            c.check(pen >= 2, || format!("shifted post: penetrations of ground and sill, got {}", listed(&r, &o)));
            // into the ground: (h - 2r) / 2 - r below 0, i.e. 0.49 m; the post is 5.5 cm wide: the ground's top inside it
            // and the post's sides inside the ground; the deepest point is the post's lower end, 0.49 m under the top
            let deep = o.findings.iter().filter(|f| f.kind == Kind::Penetrates).map(|f| f.amount).fold(0.0, f64::max);
            c.check(geom::math::abs(deep - 0.49) < 1e-9, || format!("shifted post: deepest {deep}, want 0.49"));
        }
        None => {
            c.check(false, || format!("shifted post: {text}"));
        }
    }
    // a cube in a cube: hidden, its shallowest point 0.4 m under the outer surface
    let nested = "model.add(geom.box(1, 1, 1), \"grau\", \"aussen\")\nmodel.add(geom.box(0.2, 0.2, 0.2).move(0, 0.4, 0), \"grau\", \"innen\")\n";
    one(c, "a cube in a cube", nested, Kind::Hidden, "innen", Some("aussen"), 0.4, 1e-9);
    // a cube in a block of glass is not hidden (glass hides nothing), and the glass holds it
    let in_glass = "model.material(\"klar\", {color: \"#ccddee\", alpha: 0.3})\nmodel.add(geom.box(1, 1, 1), \"klar\", \"vitrine\")\nmodel.add(geom.box(0.2, 0.2, 0.2).move(0, 0.4, 0), \"grau\", \"uhr\")\n";
    none(c, "a cube in a glass cube", in_glass);
    // two boxes in one place
    let twice = "model.add(geom.box(0.5, 0.5, 0.5), \"grau\", \"eins\")\nmodel.add(geom.box(0.5, 0.5, 0.5), \"grau\", \"zwei\")\n";
    one(c, "two boxes in one place", twice, Kind::Coincident, "eins", Some("zwei"), 0.0, 0.0);
    // the cases turned about a slanted axis and moved, and mirrored: the same answers
    for (how, name) in [(".rotate(37, 1, 2, 3).move(0.3, 1.7, -2.2)", "turned"), (".mirror(\"x\").mirror(\"z\").move(-1, 0, 2)", "mirrored")] {
        one(c, &format!("{name}: bar 3 mm above a plate"), &turned(&floating, how), Kind::Floats, "stab", Some("platte"), 0.003, 1e-9);
        one(c, &format!("{name}: bar 20 mm into a plate"), &turned(pushed, how), Kind::Penetrates, "stab", Some("platte"), 0.02, 1e-9);
        none(c, &format!("{name}: a frame put together right"), &turned(frame, how));
        one(c, &format!("{name}: a cube in a cube"), &turned(nested, how), Kind::Hidden, "innen", Some("aussen"), 0.4, 1e-9);
    }
    // a posed figure: an arm bound to one bone, a pose swings it 90 degrees about z into a block; at rest it floats
    // above it.  Posed, the arm lies along -x at y 0.475 .. 0.525; the block's top is at 0.51: 35 mm deep
    let posed = "let sk = rig.skeleton([{name: \"arm\", head: [0, 0.5, 0], tail: [0, 1.0, 0]}])\nmodel.add(geom.box(0.05, 0.5, 0.05).move(0, 0.5, 0), \"grau\", \"arm\")\nmodel.add(geom.box(0.2, 0.51, 0.2).move(-0.5, 0, 0), \"grau\", \"block\")\nmodel.skin(sk, [\"arm\"], {bone: \"arm\"})\n";
    one(c, "posed arm in a block", &format!("{posed}model.pose(sk, {{arm: [0, 0, 90]}})\n"), Kind::Penetrates, "arm", Some("block"), 0.035, 1e-9);
    // (at rest the arm hangs 0.375 m beside the block, 0.5 m above the ground: the block is nearer)
    one(c, "the same arm at rest", posed, Kind::Floats, "arm", Some("block"), 0.375, 1e-9);
    // a wall with a window opening and nothing in it; the same with a pane in the opening
    let wall = "model.add(geom.difference(geom.box(3, 2.5, 0.12), geom.box(0.8, 1.2, 0.4).move(0, 0.8, 0)), \"grau\", \"wand\")\n";
    one(c, "an empty opening", wall, Kind::Open, "wand", None, 0.8, 1e-9);
    none(c, "an opening with glass", &format!("{wall}model.add(geom.box(0.8, 1.2, 0.008).move(0, 0.8, 0), \"grau\", \"glas\")\n"));
    // a muntin that stops 3 cm short of the post, in front of a pane 3 mm behind it: a free end; a lever standing
    // free in the air from the same frame is none
    let pane = "model.add(geom.box(0.69, 1.09, 0.008).move(0, 0.055, -0.022), \"grau\", \"glas\")\nmodel.allow(\"glas\", \"rahmen\")\n";
    let short = format!("{frame}{pane}").replace("model.add(geom.box(w - 2 * r, 0.022, 0.03).move(0, h / 2, 0.02)", "model.add(geom.box(w - 2 * r - 0.03, 0.022, 0.03).move(-0.015, h / 2, 0.0)");
    let (r, o, text) = fit_of(&short);
    match o {
        Some(o) => {
            c.check(kinds(&o) == [Kind::FreeEnd], || format!("short muntin: {} {}", listed(&r, &o), text));
        }
        None => {
            c.check(false, || format!("short muntin: {text}"));
        }
    }
    none(c, "a lever in the air", &format!("{frame}model.add(geom.box(0.03, 0.4, 0.03).move(0.2, 1.2, 0), \"grau\", \"hebel\")\n"));

    // ---- the rules
    // allowed without a depth: nothing; allowed to 10 mm: the 20 mm remain, with the rule's place
    none(c, "allowed", &format!("{pushed}model.allow(\"stab\", \"platte\")\n"));
    none(c, "allowed by pattern and material", &format!("{pushed}model.allow(\"st*\", \"@grau\")\n"));
    none(c, "allowed to 25 mm", &format!("{pushed}model.allow([\"x\", \"platte\"], \"stab\", 0.025)\n"));
    if let Some(o) = one(c, "allowed to 10 mm", &format!("{pushed}model.allow(\"stab\", \"platte\", 0.01)\n"), Kind::Penetrates, "stab", Some("platte"), 0.02, 1e-9) {
        c.check(o.findings.first().and_then(|f| f.limit.as_ref()).is_some_and(|(d, at)| *d == 0.01 && at.line == 3 && at.file == "fit.jfs"), || "allowed to 10 mm: the rule's depth and place".into());
    }
    none(c, "exempted from floating", &format!("{floating}model.exempt(\"stab\", \"floats\")\n"));
    none(c, "exempted from everything", &format!("{pushed}model.exempt([\"stab\"], [\"penetrates\"])\n"));
    // expect_fit: the check is a rule of the model, with its tolerances: a 3 mm gap counts as touching with gap 0.004
    {
        let (r, o, _) = fit_of(&format!("{floating}model.expect_fit(0.004, 0.002)\n"));
        let e = r.model.fit.expect.clone();
        c.check(e.as_ref().is_some_and(|e| e.gap == 0.004 && e.depth == 0.002 && e.at.line == 3), || format!("expect_fit: {:?}", e));
        c.check(o.is_some_and(|o| o.findings.is_empty()), || "expect_fit: a gap of 3 mm touches at 4 mm".into());
    }
    // the messages
    let wrong = [
        ("model.add(geom.box(1, 1, 1))\nmodel.exempt(\"a\", \"fliegt\")\n", "fit.jfs:2:", "eine Art \"fliegt\" gibt es nicht"),
        ("model.add(geom.box(1, 1, 1))\nmodel.allow(\"a\", 3)\n", "fit.jfs:2:", "b muss ein Name oder eine Liste von Namen sein"),
        ("model.add(geom.box(1, 1, 1))\nmodel.allow(\"a\", \"b\", -1)\n", "fit.jfs:2:", "depth darf nicht negativ sein"),
        ("model.add(geom.box(1, 1, 1))\nmodel.expect_fit(0)\n", "fit.jfs:2:", "gap und depth zwischen 0 und 1 Meter"),
        ("model.add(geom.box(1, 1, 1))\nmodel.allow([], \"b\")\n", "fit.jfs:2:", "a muss ein Name oder eine Liste von Namen sein"),
    ];
    for (src, at, msg) in wrong {
        let (_, o, text) = fit_of(src);
        c.check(o.is_none() && text.contains(at) && text.contains(msg), || format!("{src:?}: want {at} {msg}, got {text}"));
    }
    // a rules file: its rules, without parts of its own
    {
        let mut loader = |_: &str| -> Result<String, String> { Err(String::from("nein")) };
        let rr = run::run_rules("regeln.jfs", "model.allow(\"stab\", \"platte\", 0.03)\nmodel.exempt(\"x\", [\"open\", \"hidden\"])\n", &mut loader);
        c.check(rr.as_ref().is_ok_and(|r| r.allows.len() == 1 && r.exempts.len() == 1 && r.exempts[0].kinds == (Kind::Open.bit() | Kind::Hidden.bit()) && r.allows[0].at.file == "regeln.jfs"), || format!("rules file: {:?}", rr));
        let bad = run::run_rules("regeln.jfs", "model.allow(\"stab\")\n", &mut loader);
        c.check(bad.as_ref().is_err_and(|e| e.contains("regeln.jfs:1:")), || format!("rules file with an error: {:?}", bad));
    }
    // patterns
    for (p, n, want) in [("*", "x", true), ("fenster*", "fensterrahmen", true), ("*rahmen", "erker fensterrahmen", true), ("* l", "figur ohr l", true), ("a*b*c", "axxbyyc", true), ("a*b*c", "axxbyy", false), ("rahmen", "rahmen2", false), ("", "", true), ("x", "", false)] {
        c.check(fit::glob(p, n) == want, || format!("glob({p:?}, {n:?}) != {want}"));
    }

    // ---- the depth against the brute-force reference: random pairs of turned boxes, partly into each other
    let mut rng = Rng::new(20261208);
    let cases = c.n(40);
    let (mut worst, mut compared) = (0.0f64, 0);
    for k in 0..cases {
        let a = random_box(&mut rng, Vec3::ZERO, 0.2);
        let at = Vec3::new(rng.range(-0.08, 0.08), rng.range(-0.08, 0.08), rng.range(-0.08, 0.08));
        let b = random_box(&mut rng, at, 0.25);
        let (ta, tb) = (tris_of(&a), tris_of(&b));
        let pa = fit::Piece { parts: alloc::vec![0], tri_part: alloc::vec![0; ta.len()], mesh: Mesh3::new(ta.clone()), closed: true };
        let pb = fit::Piece { parts: alloc::vec![1], tri_part: alloc::vec![1; tb.len()], mesh: Mesh3::new(tb.clone()), closed: true };
        let got = fit::depth_of(&pa, &pb, 0.0).unwrap_or(0.0);
        let want = brute_depth(&ta, &b, 0.0015);
        // the fine grid of the check is at most a sixth of its coarse one (5 mm at most for these sizes); the
        // reference's grid 1.5 mm: they agree within the two spacings
        let tol = 0.0025 + 0.02 * want;
        worst = worst.max(geom::math::abs(got - want));
        compared += 1;
        c.check(geom::math::abs(got - want) <= tol, || format!("depth case {k}: {got} against the brute force {want}"));
    }
    crate::out(&format!("  fit: depth against brute force: {compared} pairs, largest difference {:.2} mm\n", worst * 1000.0));
    // the distance of the trees against every pair of triangles (fitgeom's triangle distance), and against points
    // sampled on both surfaces (an upper bound that comes within the sampling's step)
    let mut far = 0;
    for k in 0..c.n(60) {
        let a = random_box(&mut rng, Vec3::ZERO, 0.3);
        let at = Vec3::new(rng.range(0.15, 0.4), rng.range(-0.2, 0.2), rng.range(-0.2, 0.2));
        let b = random_box(&mut rng, at, 0.3);
        let (ta, tb) = (tris_of(&a), tris_of(&b));
        let tree = fitgeom::distance(&Mesh3::new(ta.clone()), &Mesh3::new(tb.clone()), f64::INFINITY, 0.0).map(|d| d.0).unwrap_or(f64::INFINITY);
        let all = ta.iter().flat_map(|x| tb.iter().map(move |y| fitgeom::tri_tri_dist2(x, y).0)).fold(f64::INFINITY, f64::min);
        let all = geom::math::sqrt(all);
        c.check(geom::math::abs(tree - all) <= 1e-12, || format!("distance case {k}: tree {tree}, all pairs {all}"));
        if all > 0.0 {
            far += 1;
            // sampled: every point of a on a grid against every triangle of b (point_tri): never below the distance,
            // and within the grid's step of it
            let mut sampled = f64::INFINITY;
            for t in &ta {
                for i in 0..=20 {
                    for j in 0..=(20 - i) {
                        let p = t[0] + (t[1] - t[0]) * (i as f64 / 20.0) + (t[2] - t[0]) * (j as f64 / 20.0);
                        sampled = sampled.min(tb.iter().map(|q| point_tri(p, q)).fold(f64::INFINITY, f64::min));
                    }
                }
            }
            c.check(sampled >= all - 1e-12 && sampled - all <= 0.03, || format!("distance case {k}: sampled {sampled}, exact {all}"));
        }
    }
    crate::out(&format!("  fit: distance against every pair of triangles: {far} pairs apart\n"));

    // ---- the same result twice, and the floating group named once
    let (_, o1, _) = fit_of(&floating);
    let (_, o2, _) = fit_of(&floating);
    c.check(o1.as_ref().zip(o2.as_ref()).is_some_and(|(a, b)| fit::fingerprint(a) == fit::fingerprint(b) && a.findings == b.findings), || "twice: different".into());
    let group = format!("{plate}model.add(geom.box(0.05, 0.3, 0.05).move(0, 0.05, 0), \"grau\", \"stab\")\nmodel.add(geom.box(0.2, 0.02, 0.2).move(0, 0.35, 0), \"grau\", \"deckel\")\n");
    if let Some(o) = one(c, "a floating group", &group, Kind::Floats, "stab", Some("platte"), 0.03, 1e-9) {
        c.check(o.findings[0].members.len() == 2, || format!("a floating group: {} pieces", o.findings[0].members.len()));
    }
    // the pieces of one part: a merge of two boxes is two pieces, a part made of three touching boxes nothing
    let (_, o, _) = fit_of("model.add(geom.merge(geom.box(1, 0.1, 1), geom.box(0.1, 0.5, 0.1).move(0, 0.1, 0)), \"grau\", \"tisch\")\n");
    c.check(o.as_ref().is_some_and(|o| o.pieces.len() == 2 && o.findings.is_empty()), || "a merge of two boxes: two pieces, nothing found".to_string());
}
