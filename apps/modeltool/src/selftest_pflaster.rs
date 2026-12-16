// selftest_pflaster -- (GAME2 wave 5) the group pflaster of modeltool's checks: geom.paving and m.uv_path (pflaster.rs) on a street
// with a bend, a crossing and a square, against what they promise: the ground is covered exactly once (areas), every triangle looks
// up, the rows lie across the way at every point (the direction of the texture's v against the way's, from the triangles' own
// UV), along the way the texture neither jumps nor stretches by more than the bend makes it, no corner of a piece lies inside
// another piece's edge (no cracks), what stays out stays out; the kinds of stones (texgen_pflaster.rs) repeat without a seam

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::math::{abs, sqrt, Vec3};
use geom::Mesh;

use crate::pflaster::{along, pave, Repeat, Way};
use crate::selftest::Ctx;

fn tris(r: &[[f64; 4]]) -> Vec<[[f64; 2]; 3]> {
    r.iter().flat_map(|b| { let (p, q, s, t) = ([b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]); [[p, q, s], [p, s, t]] }).collect()
}

fn area(m: &Mesh) -> f64 {
    (0..m.triangle_count()).map(|t| { let [a, b, c] = m.corners(t); 0.5 * (b - a).cross(c - a).y }).sum()
}

/// d(uv)/d(x, z) of a triangle: the directions on the ground in which u and v grow, and how fast
fn gradient(m: &Mesh, t: usize) -> Option<([f64; 2], [f64; 2])> {
    let i = m.triangle(t).map(|i| i as usize);
    let [a, b, c] = m.corners(t);
    let (e, f) = (b - a, c - a);
    let det = e.x * f.z - f.x * e.z;
    if abs(det) < 1e-6 {
        return None;
    }
    let g = |k: usize| {
        let (p, q) = (m.uvs[i[1]][k] - m.uvs[i[0]][k], m.uvs[i[2]][k] - m.uvs[i[0]][k]);
        [(p * f.z - q * e.z) / det, (q * e.x - p * f.x) / det]
    };
    Some((g(0), g(1)))
}

fn len(a: [f64; 2]) -> f64 {
    sqrt(a[0] * a[0] + a[1] * a[1])
}

pub fn pflaster(c: &mut Ctx) {
    wege(c);
    kreuzung(c);
    ecke(c);
    kante(c);
    steine(c);
}

/// a street with bends through a wide piece of ground
fn wege(c: &mut Ctx) {
    let ground = tris(&[[-40.0, -12.0, 0.0, 12.0], [0.0, -12.0, 40.0, 12.0]]);
    let way = Way { pts: vec![[-40.0, -5.0], [-20.0, -2.0], [-5.0, 2.0], [10.0, 3.0], [30.0, -2.0], [40.0, -7.0]], half: 100.0, on: true };
    for rows in [true, false] {
        let rep = Repeat { tile: 3.2, across: 1.0, along: 1.0, rows };
        let m = pave(&ground, &[way.clone()], -0.15, rep, &[], false);
        c.check(m.validate().is_ok(), || String::from("das Mesh ist gültig"));
        c.check(abs(area(&m) - 80.0 * 24.0) < 0.05, || format!("die Fläche: {} statt {}", area(&m), 80.0 * 24.0));
        c.check(m.positions.iter().all(|p| p.y == -0.15) && m.normals.iter().all(|n| *n == Vec3::new(0.0, 1.0, 0.0)), || String::from("alles auf seiner Höhe, nach oben"));
        // the way's direction at a point: its nearest segment
        let dir = |x: f64, z: f64| {
            let mut best = (f64::INFINITY, [1.0, 0.0]);
            for w in way.pts.windows(2) {
                let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
                let l = len(d);
                let d = [d[0] / l, d[1] / l];
                let s = ((x - w[0][0]) * d[0] + (z - w[0][1]) * d[1]).clamp(0.0, l);
                let e = len([x - w[0][0] - d[0] * s, z - w[0][1] - d[1] * s]);
                if e < best.0 {
                    best = (e, d);
                }
            }
            best
        };
        let (mut schief, mut gedehnt, mut n) = (0.0f64, 0.0f64, 0);
        for t in 0..m.triangle_count() {
            let Some((u, v)) = gradient(&m, t) else { continue };
            let [a, b, e] = m.corners(t);
            let (x, z) = ((a.x + b.x + e.x) / 3.0, (a.z + b.z + e.z) / 3.0);
            let (weit, d) = dir(x, z);
            // (no street is wider: far inside a bend the stones would have to be thin)
            if weit > 6.0 {
                continue;
            }
            let (quer, laengs) = if rows { (u, v) } else { (v, u) };
            // the rows: where `along` does not change.  They may lean by what the bends next to them turn (13 degrees at most here)
            let (lq, ll) = (len(quer), len(laengs));
            schief = schief.max(abs((laengs[0] * -d[1] + laengs[1] * d[0]) / ll));
            gedehnt = gedehnt.max(abs(ll - 1.0)).max(abs(lq - 1.0));
            n += 1;
        }
        c.check(n > 10 && schief < 0.2, || format!("rows {rows}: die Reihen liegen quer zum Weg (sin {schief:.3})"));
        c.check(gedehnt < 0.35, || format!("rows {rows}: die Steine sind um höchstens ein Drittel gedehnt ({gedehnt:.3})"));
        // two triangles that share an edge: the same place of the texture on both sides but for whole repeats
        risse(c, &m, &format!("rows {rows}"), Some(3.2));
    }
}

/// no corner inside another triangle's edge, and over each shared edge UV that are whole repeats apart
fn risse(c: &mut Ctx, m: &Mesh, was: &str, tile: Option<f64>) {
    let mut kanten: Vec<([u64; 2], [u64; 2], usize, usize)> = Vec::new();
    let key = |i: u32| { let p = m.positions[i as usize]; [p.x.to_bits(), p.z.to_bits()] };
    for t in 0..m.triangle_count() {
        let i = m.triangle(t);
        for k in 0..3 {
            let (a, b) = (i[k], i[(k + 1) % 3]);
            let (ka, kb) = (key(a), key(b));
            kanten.push(if ka < kb { (ka, kb, a as usize, b as usize) } else { (kb, ka, b as usize, a as usize) });
        }
    }
    kanten.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let (mut einzeln, mut sprung, mut mehr) = (Vec::new(), 0, 0);
    let mut k = 0;
    while k < kanten.len() {
        let mut e = k + 1;
        while e < kanten.len() && (kanten[e].0, kanten[e].1) == (kanten[k].0, kanten[k].1) {
            e += 1;
        }
        match e - k {
            1 => einzeln.push(kanten[k]),
            2 => {
                if let Some(tile) = tile {
                    for (a, b) in [(kanten[k].2, kanten[k + 1].2), (kanten[k].3, kanten[k + 1].3)] {
                        for q in 0..2 {
                            let d = (m.uvs[a][q] - m.uvs[b][q]) / tile;
                            if abs(d - geom::math::floor(d + 0.5)) > 1e-4 {
                                sprung += 1;
                            }
                        }
                    }
                }
            }
            _ => mehr += 1,
        }
        k = e;
    }
    c.check(mehr == 0, || format!("{was}: {mehr} Kanten mit mehr als zwei Flächen"));
    c.check(sprung == 0, || format!("{was}: an {sprung} Stellen springt die Textur über eine Kante"));
    // the edges with one triangle: the outline alone; a corner of the mesh inside one would be a crack
    let mut riss = 0;
    for e in &einzeln {
        let (a, b) = (m.positions[e.2], m.positions[e.3]);
        let l = sqrt((b - a).dot(b - a));
        for p in &m.positions {
            let s = (*p - a).dot(b - a) / l;
            let d = sqrt(((*p - a) - (b - a) * (s / l)).dot((*p - a) - (b - a) * (s / l)));
            if s > 1e-3 && s < l - 1e-3 && d < 2e-3 {
                riss += 1;
            }
        }
    }
    c.check(riss == 0, || format!("{was}: {riss} Ecken in der Kante einer anderen Fläche"));
}

/// two streets that cross, a square with a tram's strip: the first runs through, what stays out stays out
fn kreuzung(c: &mut Ctx) {
    let ground = tris(&[[-30.0, -4.5, 30.0, 4.5], [-3.5, -30.0, 3.5, -4.5], [-3.5, 4.5, 3.5, 30.0]]);
    let ganz = 60.0 * 9.0 + 2.0 * 7.0 * 25.5;
    let haupt = Way { pts: vec![[-30.0, 0.0], [30.0, 0.0]], half: 4.52, on: false };
    let neben = Way { pts: vec![[0.0, -30.0], [0.0, 30.0]], half: 3.52, on: false };
    let rep = Repeat { tile: 3.2, across: 1.0, along: 1.0, rows: true };
    let m = pave(&ground, &[haupt.clone(), neben.clone()], 0.0, rep, &[], false);
    c.check(abs(area(&m) - ganz) < 0.1, || format!("die Kreuzung: {} statt {ganz} m²", area(&m)));
    risse(c, &m, "die Kreuzung", None);
    let mut falsch = 0;
    for t in 0..m.triangle_count() {
        let Some((_, v)) = gradient(&m, t) else { continue };
        let [a, b, e] = m.corners(t);
        let z = (a.z + b.z + e.z) / 3.0;
        // in the first street's width the rows lie across it (v grows along x), beyond it across the other
        // (the two centimetres the first one takes of the other's)
        let im_haupt = abs(z) < 4.5;
        if abs(abs(z) - 4.51) < 0.011 {
            continue;
        }
        if (abs(v[0]) > abs(v[1])) != im_haupt {
            falsch += 1;
        }
    }
    c.check(falsch == 0, || format!("an der Kreuzung liegen {falsch} Dreiecke in der falschen Richtung"));
    // a strip and the rest: together the whole, neither in the other
    let platz = tris(&[[-20.0, -15.0, 20.0, 15.0]]);
    let gleis = Way { pts: vec![[-20.0, -3.0], [0.0, 1.0], [20.0, 2.0]], half: 1.75, on: false };
    let achse = Way { pts: vec![[-20.0, -3.0], [20.0, 2.0]], half: 1000.0, on: true };
    let a = pave(&platz, &[gleis.clone()], 0.0, rep, &[], true);
    let b = pave(&platz, &[achse], 0.0, rep, &[gleis], false);
    c.check(abs(area(&a) + area(&b) - 1200.0) < 0.05 && area(&a) > 138.0 && area(&a) < 146.0, || format!("Streifen {} und Rest {} m² von 1200", area(&a), area(&b)));
}

/// an outline as a plan has it, with points a few millimetres apart at an inward corner: covered once, nothing beyond it
fn ecke(c: &mut Ctx) {
    let ring = vec![[0.0, 0.0], [12.0, 0.0], [12.0, 4.0], [4.006, 4.0], [4.002, 4.002], [4.0, 4.006], [4.0, 11.0], [0.0, 11.0]];
    let soll = 12.0 * 4.0 + 4.0 * 7.0;
    let Ok(f) = geom::fill::Fill::new(&[ring], geom::region::FillRule::EvenOdd) else {
        c.check(false, || String::from("die Ecke: Fill"));
        return;
    };
    let t: Vec<[[f64; 2]; 3]> = f.triangles.iter().map(|t| t.map(|i| f.points[i as usize])).collect();
    let rep = Repeat { tile: 3.2, across: 1.0, along: 1.0, rows: true };
    for (was, weg) in [("gerade", vec![[-1.0, 2.0], [13.0, 2.0]]), ("um die Ecke", vec![[13.0, 2.0], [2.0, 2.0], [2.0, 12.0]])] {
        let m = pave(&t, &[Way { pts: weg, half: 2.02, on: true }], 0.0, rep, &[], false);
        c.check(abs(area(&m) - soll) < 0.02, || format!("eine Ecke mit Punkten dicht beieinander, der Weg {was}: {} statt {soll} m²", area(&m)));
        risse(c, &m, was, None);
    }
}

/// a kerb swept along a bend: u runs with it, its top goes over into its front
fn kante(c: &mut Ctx) {
    let weg = [[0.0, 0.0], [10.0, 0.0], [20.0, 3.0]];
    let profil = [[-0.2, -0.27], [0.0, -0.27], [0.0, 0.002], [-0.03, 0.008], [-0.2, 0.008]];
    let pfad: Vec<Vec3> = weg.iter().map(|p| Vec3::new(p[0], 0.0, p[1])).collect();
    let Ok(m) = geom::sweep(&profil, &pfad, false, 20.0) else {
        c.check(false, || String::from("der Bordstein baut"));
        return;
    };
    let k = along(&m, &weg, Repeat { tile: 4.0, across: 1.0, along: 1.0, rows: false }, 0.0);
    c.check(k.triangle_count() == m.triangle_count() && k.validate().is_ok(), || String::from("dieselben Dreiecke"));
    let mut schlecht = 0;
    for t in 0..k.triangle_count() {
        let i = k.triangle(t).map(|i| i as usize);
        let [a, b, e] = k.corners(t);
        let n = (b - a).cross(e - a);
        // the ends' faces stand across the way: nothing to say of them
        let l = sqrt(n.dot(n));
        if l < 1e-9 || (abs(n.x / l) > 0.9) {
            continue;
        }
        for (p, q) in [(0, 1), (1, 2), (2, 0)] {
            let (x, y) = ([a, b, e][p], [a, b, e][q]);
            let lang = sqrt((y - x).dot(y - x));
            let uv = len([k.uvs[i[p]][0] - k.uvs[i[q]][0], k.uvs[i[p]][1] - k.uvs[i[q]][1]]);
            if abs(uv - lang) > 0.03 + 0.05 * lang {
                schlecht += 1;
            }
        }
    }
    c.check(schlecht == 0, || format!("am Bordstein sind {schlecht} Kanten gedehnt"));
}

/// the stones' textures: no seam where they repeat (the texels beside the border as like as any two neighbours)
fn steine(c: &mut Ctx) {
    for (kind, tile, count) in [("rows", 3.2, 18u32), ("rows", 3.2, 14), ("arcs", 2.8, 2), ("curb", 4.0, 4), ("flags", 4.0, 8)] {
        let mut spec = crate::texgen::TexSpec::new(kind);
        (spec.seed, spec.tile, spec.count) = (5, [tile, tile], count);
        let t = crate::texgen::generate(&spec, 256);
        let r = crate::texgen::seam_ratio(&t.albedo, 256);
        c.check(r < 2.5, || format!("{kind}: eine Naht an der Wiederholung ({r:.2})"));
    }
}
