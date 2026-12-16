// texgen_pflanzen -- (GAME2 wave 4b) the texture kinds of plants for texgen.rs: bark (fissured ridges along v; a plane's
// bark flaking in plates), leaves (painted leaves cut out by alpha, for the cards around a crown), foliage (the same leaves
// on a dark ground of shadowed leaves, opaque: the mass of a crown), grass (blades along v, cut out).  The same rules as
// texgen.rs: patterns on the torus [0, 1)², an integer hash, + - * / and the correctly rounded square root, so the bytes
// are the same on every target.
//
// A leaf is an ellipse pointed at both ends (its half width (1 - x^2) times the width over its length) at a jittered point
// of a periodic grid, turned by a random unit vector (no angle, no sine), with a midrib, lighter toward its tip and on one
// side (the painted highlight); layers of leaves lie over each other, the highest one wins.
//
// (GAME2 round after wave 4, S16) The kinds' outline by species: count >= 100 gives it in the hundreds (1 a lime's heart,
// broad at the stem and pointed; 2 a chestnut's long leaflets, widest toward the tip, the card's spray one fingered leaf;
// 3 a plane's lobed leaf, broad with teeth; 4 an apple's or pear's oval), the rest of count as before.  The foliage lies in
// painted tufts: cells of leaves, each lit like a little dome (light in its middle, dark at its rim), the gaps between them
// deep shadow, so a crown's mass reads as leaves in clumps from a distance and as leaves up close.

use geom::math::{floor, sqrt};

use crate::texgen::{Px, Rgb, TexSpec, fbm, h2, mix, rnd, rnd_id, scale, smoothstep, tint, vnoise, worley, wrap};

/// the plants' kinds, with what they are for (texgen.rs dispatches them; they are not in texgen::KINDS, whose every kind the
/// style sample's checksum folds)
pub const KINDS: &[(&str, &str)] = &[
    ("bark", "Rinde: Leisten entlang v zwischen wandernden Furchen, Moos (wear); count 1: Platane, Platten in Oliv, Creme und Grau"),
    ("leaves", "Blätter, ausgeschnitten (Alpha): Karten um eine Krone; count: Blätter je Seite der Kachel (6), ab 100 die Hunderter die Form (1 Linde, 2 Kastanie, 3 Platane, 4 Obst)"),
    ("foliage", "Laub als Masse: Büschel aus Blättern über dunklerem Laub im Schatten, deckend; color2: das Dunkel; count ab 100 wie leaves"),
    ("grass", "Grashalme von unten (v = 1) nach oben, ausgeschnitten; count: Halme je Kachel (28)"),
];

/// the half width of a leaf of outline `shape` at `a` (-1 the stem, 1 the tip), at most about 1
fn half_width(shape: u32, a: f64) -> f64 {
    match shape {
        // a lime's heart: broadest a third from the stem, a pointed tip, a small notch at the stem
        1 => {
            let t = 1.0 - a * a;
            sqrt(t.max(0.0)) * (0.9 - 0.3 * a) * (0.55 + 0.45 * smoothstep(-1.0, -0.7, a))
        }
        // a chestnut's leaflet: narrow at the stem, widest toward the tip, pointed
        2 => (1.0 - a * a) * (0.55 + 0.6 * smoothstep(-0.9, 0.5, a)),
        // a plane's lobed leaf: broad, with three teeth on each side
        3 => {
            let f = (a + 1.0) * 1.5;
            let saw = (f - floor(f) - 0.5).abs() * 2.0;
            (1.0 - a * a) * (0.8 + 0.4 * saw)
        }
        // an oval
        4 => sqrt((1.0 - a * a).max(0.0)),
        _ => 1.0 - a * a,
    }
}

/// the outline and the count of a kind's `count` (see the module header)
fn shape_count(count: u32) -> (u32, u32) {
    if count >= 100 { (count / 100, count % 100) } else { (0, count) }
}

/// a leaf at texel (u, v): (inside 0 ..= 1 with a soft edge, height, the leaf's id, along 0 ..= 1 from stem to tip, across
/// -1 ..= 1) of the topmost leaf of `layers` layers on a g x g grid, of the outline `shape`; None where no leaf is
#[allow(clippy::too_many_arguments)]
fn leaf_at_shaped(u: f64, v: f64, g: i64, layers: u32, len: f64, wid: f64, seed: u64, shape: u32) -> Option<(f64, f64, u64, f64, f64)> {
    let mut best: Option<(f64, f64, u64, f64, f64)> = None;
    for layer in 0..layers {
        let ls = seed ^ (layer as u64).wrapping_mul(0x51_7cc1);
        // each layer shifted by a fraction of a cell
        let (ox, oy) = (rnd(layer as i64, 7, ls), rnd(layer as i64, 11, ls));
        let (x, y) = (u * g as f64 + ox, v * g as f64 + oy);
        let (cx, cy) = (floor(x) as i64, floor(y) as i64);
        for dy in -2..=2i64 {
            for dx in -2..=2i64 {
                let (nx, ny) = (cx + dx, cy + dy);
                let (wx, wy) = (wrap(nx, g), wrap(ny, g));
                let id = h2(wx, wy, ls);
                let px = nx as f64 + 0.15 + 0.7 * rnd_id(id, 1);
                let py = ny as f64 + 0.15 + 0.7 * rnd_id(id, 2);
                // the leaf's axis: a random unit vector, leaning downward a little (leaves hang)
                let (ax, ay) = (rnd_id(id, 3) - 0.5, rnd_id(id, 4) - 0.3);
                let n = sqrt(ax * ax + ay * ay).max(1e-6);
                let (ax, ay) = (ax / n, ay / n);
                let l = len * (0.75 + 0.5 * rnd_id(id, 5));
                let w = wid * (0.8 + 0.4 * rnd_id(id, 6));
                let (qx, qy) = (x - px, y - py);
                // along from the stem (-l/2) to the tip (+l/2), across
                let a = (qx * ax + qy * ay) / (0.5 * l);
                let c = (qx * -ay + qy * ax) / (0.5 * w);
                if !(-1.0..=1.0).contains(&a) {
                    continue;
                }
                let half = half_width(shape, a);
                let rel = c / half.max(1e-6);
                if rel.abs() >= 1.0 {
                    continue;
                }
                let inside = smoothstep(1.0, 0.82, rel.abs()) * smoothstep(1.0, 0.9, a.abs());
                // a dome over the leaf, higher in later layers
                let h = 0.25 * layer as f64 + 0.35 * half * (1.0 - rel * rel) + 0.1 * rnd_id(id, 7);
                if best.is_none_or(|b| h > b.1) {
                    best = Some((inside, h, id, 0.5 * (a + 1.0), rel));
                }
            }
        }
    }
    best
}

/// the colour of a leaf (sRGB) at `along` and `across`
fn leaf_color(base: Rgb, id: u64, along: f64, across: f64, u: f64, v: f64, seed: u64) -> Rgb {
    let r = rnd_id(id, 9);
    // each leaf its own value, hue and warmth (a few yellowing)
    let mut c = tint(base, 0.78 + 0.42 * r, 0.9 + 0.25 * rnd_id(id, 10), if rnd_id(id, 11) > 0.9 { 0.05 } else { 0.0 });
    // lighter toward the tip and on the lit side, the midrib darker
    c = scale(c, 0.86 + 0.22 * along + 0.1 * across);
    let rib = smoothstep(0.12, 0.0, across.abs()) * smoothstep(0.05, 0.25, along);
    c = scale(c, 1.0 - 0.18 * rib);
    let blot = fbm(u, v, 6, 6, 2, seed ^ 0x77);
    scale(c, 0.94 + 0.12 * (blot - 0.5))
}

/// twelve directions around the circle (30 degrees apart; exact from square roots, no sine)
fn dir12(k: u64) -> (f64, f64) {
    let h = sqrt(3.0) * 0.5;
    let t = [(1.0, 0.0), (h, 0.5), (0.5, h), (0.0, 1.0), (-0.5, h), (-h, 0.5), (-1.0, 0.0), (-h, -0.5), (-0.5, -h), (0.0, -1.0), (0.5, -h), (h, -0.5)];
    t[(k % 12) as usize]
}

/// leaves cut out by alpha: a spray of `count` leaves (7) on a twig from the middle of the tile out, the border of the tile
/// clear (one tile is one card around a crown; it tiles trivially)
pub fn leaves(s: &TexSpec, u: f64, v: f64) -> Px {
    let base = s.color.unwrap_or([0.27, 0.42, 0.16]);
    let (shape, count) = shape_count(s.count);
    let k = if count == 0 { 7 } else { count as u64 }.clamp(3, 16);
    // (the outline's proportions: a lime's leaves small and many, a chestnut's leaflets long, a plane's broad)
    let (lf, wf) = match shape {
        1 => (0.72, 1.1),
        2 => (1.25, 0.95),
        3 => (0.9, 1.6),
        4 => (0.8, 1.15),
        _ => (1.0, 1.0),
    };
    let (x, y) = (u - 0.5, v - 0.5);
    let mut best: Option<(f64, f64, u64, f64, f64)> = None;
    for i in 0..k {
        let id = h2(i as i64, 17, s.seed);
        // the leaf's direction: evenly around, mixed a little with the next of the twelve
        let slot = (i * 12 / k + (rnd_id(id, 1) * 2.0) as u64) % 12;
        let (a0, a1) = (dir12(slot), dir12(slot + 1));
        let t = 0.35 * rnd_id(id, 2);
        let (dx, dy) = (a0.0 + (a1.0 - a0.0) * t, a0.1 + (a1.1 - a0.1) * t);
        let n = sqrt(dx * dx + dy * dy).max(1e-9);
        let (dx, dy) = (dx / n, dy / n);
        let len = (0.3 + 0.12 * rnd_id(id, 3)) * lf;
        let wid = (0.13 + 0.05 * rnd_id(id, 4)) * wf;
        // (small leaves sit apart on the twig: their stems out from the middle)
        let start = 0.05 + 0.04 * rnd_id(id, 5) + if shape == 1 || shape == 4 { 0.05 } else { 0.0 };
        let (cx, cy) = (dx * (start + len * 0.5), dy * (start + len * 0.5));
        let (qx, qy) = (x - cx, y - cy);
        let a = (qx * dx + qy * dy) / (0.5 * len);
        let c = (qx * -dy + qy * dx) / (0.5 * wid);
        if !(-1.0..=1.0).contains(&a) {
            continue;
        }
        let half = half_width(shape, a);
        let rel = c / half.max(1e-6);
        if rel.abs() >= 1.0 {
            continue;
        }
        let inside = smoothstep(1.0, 0.8, rel.abs()) * smoothstep(1.0, 0.9, a.abs());
        let h = 0.2 + 0.1 * (i as f64 / k as f64) + 0.4 * half * (1.0 - rel * rel);
        if best.is_none_or(|b| h > b.1) {
            best = Some((inside, h, id, 0.5 * (a + 1.0), rel));
        }
    }
    // the twig: from the middle down to the tile's edge, thin
    let twig = smoothstep(0.012, 0.004, x.abs()) * smoothstep(0.02, 0.06, -y) * smoothstep(0.49, 0.44, -y);
    match best {
        Some((inside, h, id, along, across)) if inside > 0.02 => {
            let c = leaf_color(base, id, along, across, u, v, s.seed);
            Px { c, h: 0.3 + 0.5 * h, r: 0.62 + 0.1 * rnd_id(id, 12), m: 0.0, a: inside }
        }
        _ if twig > 0.0 => Px { c: [0.3, 0.24, 0.17], h: 0.2, r: 0.8, m: 0.0, a: twig },
        _ => Px { c: tint(base, 0.4, 0.8, 0.0), h: 0.0, r: 0.8, m: 0.0, a: 0.0 },
    }
}

/// the mass of a crown: leaves over a ground of darker leaves in shadow (opaque); with an outline (count >= 100) the leaves
/// lie in painted tufts (see the module header)
pub fn foliage(s: &TexSpec, u: f64, v: f64) -> Px {
    let base = s.color.unwrap_or([0.27, 0.42, 0.16]);
    let (shape, count) = shape_count(s.count);
    let g = if count == 0 { 8 } else { count as i64 };
    let deep = s.color2.unwrap_or(tint(base, 0.42, 0.85, -0.01));
    // the ground: leaves too, darker and smaller, in soft clouds of shade
    let cloud = fbm(u, v, 3, 3, 3, s.seed ^ 5);
    let under = match leaf_at_shaped(u, v, g * 2, 2, 1.2, 0.6, s.seed ^ 0x99, shape) {
        Some((inside, _, id, along, across)) => mix(scale(deep, 0.7), leaf_color(deep, id, along, across, u, v, s.seed), inside),
        None => scale(deep, 0.7),
    };
    let ground = scale(under, 0.8 + 0.35 * cloud);
    // the tufts: soft patches of light over the mass (a cloud of a few per tile) and gaps of deep shadow where it is thin
    let (dome, rim) = if shape > 0 {
        let cov = fbm(u, v, 4, 4, 3, s.seed ^ 0x7a);
        let near = fbm(u, v, 9, 9, 2, s.seed ^ 0x3b);
        (0.66 + 0.52 * smoothstep(0.32, 0.78, cov) + 0.1 * (near - 0.5), smoothstep(0.2, 0.42, cov * 0.7 + near * 0.3))
    } else {
        (1.0, 1.0)
    };
    let (len, wid) = match shape {
        1 => (1.05, 0.78),
        2 => (1.6, 0.6),
        3 => (1.3, 0.85),
        4 => (1.1, 0.62),
        _ => (1.3, 0.62),
    };
    match leaf_at_shaped(u, v, g, 3, len, wid, s.seed, shape) {
        Some((inside, h, id, along, across)) if inside > 0.0 && rim > 0.0 => {
            let lit = leaf_color(base, id, along, across, u, v, s.seed);
            // leaves deeper in the mass catch less light; a patch of light more than a gap
            let c = scale(lit, (0.8 + 0.25 * h.min(1.0)) * dome);
            let k = inside * rim;
            Px { c: mix(ground, c, k), h: 0.25 + 0.55 * h * k * dome, r: 0.7, m: 0.0, a: 1.0 }
        }
        _ => Px { c: scale(ground, 0.75 + 0.25 * rim), h: 0.15 * cloud * rim, r: 0.85, m: 0.0, a: 1.0 },
    }
}

/// bark: ridges along v between fissures that wander; count 1: a plane's bark of flaking plates
pub fn bark(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    if s.count == 1 {
        // plates of olive, cream and grey with darker rims (worley cells stretched along v)
        let (f1, f2, id, _) = worley(u, v, 7, 0.9, seed);
        let edge = smoothstep(0.0, 0.12, f2 - f1);
        let pick = rnd_id(id, 1);
        let base = s.color.unwrap_or([0.55, 0.53, 0.42]);
        let c = if pick < 0.33 { tint(base, 1.25, 0.6, 0.02) } else if pick < 0.66 { tint(base, 0.9, 1.1, -0.01) } else { tint(base, 0.75, 0.7, 0.0) };
        let grain = fbm(u, v, 8, 24, 3, seed ^ 3);
        let c = scale(c, (0.78 + 0.22 * edge) * (0.92 + 0.16 * grain));
        return Px { c, h: 0.4 + 0.5 * edge + 0.1 * grain, r: 0.8, m: 0.0, a: 1.0 };
    }
    let ridges = if s.count == 0 { 9 } else { s.count as i64 };
    // the fissures wander across u with a noise along v
    let wander = fbm(u, v, 3, 2, 3, seed ^ 7) - 0.5;
    let x = u * ridges as f64 + 0.9 * wander;
    let fx = x - floor(x);
    let col = wrap(floor(x) as i64, ridges);
    // a ridge is broken along v into plates of different lengths
    let breaks = vnoise(col as f64 * 3.0 + 0.5, v * 5.0, ridges * 3, 5, seed ^ 13);
    let ridge = smoothstep(0.0, 0.32, fx.min(1.0 - fx)) * (0.75 + 0.25 * smoothstep(0.25, 0.6, breaks));
    let base = s.color.unwrap_or([0.36, 0.31, 0.26]);
    let deep = s.color2.unwrap_or(tint(base, 0.45, 0.8, 0.0));
    let grain = fbm(u, v, 12, 40, 3, seed ^ 21);
    let moss = smoothstep(0.62, 0.85, fbm(u, v, 4, 4, 3, seed ^ 31)) * s.wear;
    let mut c = mix(deep, scale(base, 0.85 + 0.3 * grain), ridge);
    c = mix(c, [0.33, 0.4, 0.18], moss * 0.5 * ridge);
    let h = 0.15 + 0.7 * ridge + 0.15 * grain;
    Px { c, h, r: 0.88 - 0.1 * moss, m: 0.0, a: 1.0 }
}

/// grass: blades along v from the bottom of the tile (v = 1) up, cut out
pub fn grass(s: &TexSpec, u: f64, v: f64) -> Px {
    let base = s.color.unwrap_or([0.36, 0.5, 0.2]);
    let blades = if s.count == 0 { 28 } else { s.count as i64 };
    let up = 1.0 - v;
    let mut best: Option<(f64, f64, u64)> = None;
    for layer in 0..3i64 {
        let x = u * blades as f64 + rnd(layer, 3, s.seed);
        let cx = floor(x) as i64;
        for dx in -1..=1i64 {
            let n = cx + dx;
            let id = h2(wrap(n, blades), layer, s.seed);
            let height = 0.45 + 0.5 * rnd_id(id, 1);
            if up > height {
                continue;
            }
            let t = up / height;
            // the blade leans: its middle moves with t^2
            let centre = n as f64 + 0.5 + (rnd_id(id, 2) - 0.5) * 1.6 * t * t;
            let width = 0.42 * (1.0 - t) + 0.04;
            let d = (x - centre).abs() / width;
            if d < 1.0 {
                let inside = smoothstep(1.0, 0.75, d);
                let h = 0.3 * layer as f64 + 0.5 * (1.0 - d * d);
                if best.is_none_or(|b| h > b.1) {
                    best = Some((inside, h, id));
                }
            }
        }
    }
    match best {
        Some((inside, h, id)) => {
            let c = tint(base, (0.55 + 0.6 * up) * (0.85 + 0.3 * rnd_id(id, 3)), 0.9 + 0.2 * rnd_id(id, 4), if rnd_id(id, 5) > 0.85 { 0.04 } else { 0.0 });
            Px { c, h: 0.3 + 0.5 * h, r: 0.7, m: 0.0, a: inside }
        }
        None => Px { c: scale(base, 0.5), h: 0.0, r: 0.8, m: 0.0, a: 0.0 },
    }
}
