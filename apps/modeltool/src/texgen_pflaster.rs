// texgen_pflaster -- (GAME2 wave 5, the ground of the town) the stones of streets that follow their way (pflaster.rs), as texgen.rs's
// kinds (not in its list KINDS: the style sample's checksum stays):
//   "rows"   setts in rows, the rows along u: a street lays them from kerb to kerb (u across the street), a gutter along it.  count: rows
//            a tile; stones a quarter wider than a row is deep, every row with its own widths and joints; wear: how crooked
//   "arcs"   small setts in segment arcs, as German squares and better streets got them from 1885 on: arcs side by side along u, their
//            crowns towards -v, the stones smaller towards the valleys between two arcs.  count: arcs a tile
//   "curb"   kerb stones of granite end to end along u with their joints.  count: stones a tile
//   "flags"  slabs of sandstone in courses along u, joints broken.  count: courses a tile
// Periodic, only + - * /, floor, sqrt and polynomials: the same bits on every target.

use geom::math::{abs, floor, sqrt};

/// the kinds, with what they are for
pub const KINDS: &[(&str, &str)] = &[
    ("rows", "Reihenpflaster: Reihen entlang u; count: Reihen je Kachel (16), wear: wie krumm"),
    ("arcs", "Kleinpflaster in Segmentbögen nebeneinander entlang u, die Scheitel nach -v; count: Bögen je Kachel (2)"),
    ("curb", "Bordsteine aus Granit entlang u mit ihren Fugen; count: Steine je Kachel (4)"),
    ("flags", "Gehwegplatten aus Sandstein in Bahnen entlang u; count: Bahnen je Kachel (8)"),
];

use crate::texgen::{Px, Rgb, TexSpec, clamp01, fbm, h2, mix, rnd, rnd_id, scale, smoothstep, tint, vnoise, wrap};

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// a stone's place on a line of `n` stones a period with uneven joints: (its number, 0 ..= 1 across it, its width in mean widths)
fn stone_at(x: f64, n: i64, uneven: f64, row: i64, seed: u64) -> (i64, f64, f64) {
    let i = floor(x) as i64;
    // the joint before stone k
    let joint = |k: i64| k as f64 + uneven * (rnd(wrap(k, n), row, seed) - 0.5);
    let k = if x < joint(i) { i - 1 } else if x >= joint(i + 1) { i + 1 } else { i };
    let (a, b) = (joint(k), joint(k + 1));
    (k, (x - a) / (b - a), b - a)
}

/// a stone of sides wx by wy (metres) at (fx, fy) in 0 ..= 1: how far inside its border (metres), round corners
fn inside(fx: f64, fy: f64, wx: f64, wy: f64, gap: f64, round: f64) -> f64 {
    let dx = fx.min(1.0 - fx) * wx - gap;
    let dy = fy.min(1.0 - fy) * wy - gap;
    if dx < round && dy < round {
        let (x, y) = (round - dx, round - dy);
        round - sqrt(x * x + y * y)
    } else {
        dx.min(dy)
    }
}

/// granite and basalt setts: the colour of stone `id`, its grain, the sand between
#[allow(clippy::too_many_arguments)]
fn sett(s: &TexSpec, id: u64, d: f64, dome: f64, u: f64, v: f64, worn: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.52, 0.5, 0.47]);
    let k = rnd_id(id, 1);
    let mut c: Rgb = match (k * 9.0) as u32 {
        0 => tint(base, 0.82, 1.1, 0.02),
        1 => tint(base, 1.1, 0.8, 0.01),
        2 => tint(base, 0.94, 1.3, 0.035),
        3 => tint(base, 0.88, 0.9, -0.015),
        _ => tint(base, 0.93 + 0.14 * rnd_id(id, 2), 1.0, 0.012 * (rnd_id(id, 3) - 0.5)),
    };
    let n = (s.tile[0] * 110.0) as i64;
    let speck = vnoise(u * n as f64, v * n as f64, n, n, seed ^ 9);
    c = scale(c, 0.87 + 0.14 * speck + 0.1 * dome);
    let stone = smoothstep(0.0, 0.007, d);
    let joint = s.color2.unwrap_or([0.4, 0.35, 0.28]);
    let m = (s.tile[0] * 9.0) as i64;
    let dirt = fbm(u, v, m, m, 2, seed ^ 13);
    let jc = scale(joint, 0.75 + 0.35 * dirt);
    let col = mix(jc, c, stone);
    let h = stone * (0.5 + 0.5 * dome - 0.12 * worn) + (1.0 - stone) * 0.14 * dirt;
    Px { c: col, h, r: lerp(0.95, 0.74 - 0.1 * dome, stone), m: 0.0, a: 1.0 }
}

pub fn rows(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let n = (if s.count > 0 { s.count as i64 } else { 16 }).max(2);
    let deep = s.tile[0] / n as f64;
    let per = ((n as f64) * 0.8 + 0.5) as i64;
    // the rows waver a little: nobody laid them by a ruler
    let wave = (0.10 + 0.2 * s.wear) * (fbm(u, v, 3, 2, 2, seed ^ 21) - 0.5);
    let y = v * n as f64 + wave;
    let (row, fy, ry) = stone_at(y, n, 0.16 + 0.2 * s.wear, 7, seed ^ 2);
    let rw = wrap(row, n);
    let x = u * per as f64 + rnd(rw, 1, seed);
    let (col, fx, rx) = stone_at(x, per, 0.35 + 0.3 * s.wear, rw + 100, seed ^ 3);
    let id = h2(wrap(col, per), rw, seed ^ 4);
    // each stone a little crooked, a little lower or higher in its bed
    let skew = (0.05 + 0.1 * s.wear) * (rnd_id(id, 9) - 0.5);
    let fx = fx + skew * (fy - 0.5);
    let fy = fy + skew * (fx - 0.5);
    let (wx, wy) = (rx * s.tile[0] / per as f64, ry * deep);
    let gap = 0.004 + 0.004 * rnd_id(id, 6) + 0.004 * s.wear;
    let d = inside(fx, fy, wx, wy, gap, 0.022);
    let dome = smoothstep(0.0, 0.045, d);
    sett(s, id, d, dome, u, v, rnd_id(id, 8))
}

pub fn arcs(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let n = (if s.count > 0 { s.count as i64 } else { 2 }).max(1);
    let wide = s.tile[0] / n as f64;
    let x = u * n as f64;
    let arc = floor(x) as i64;
    // across the arc -0.5 ..= 0.5; its rise a fifth of its width (a circle of radius 0.725 of it)
    let q = x - arc as f64 - 0.5;
    const R: f64 = 0.725;
    let rise = (sqrt(R * R - q * q) - sqrt(R * R - 0.25)) * wide;
    // the rows follow the arc: their number a tile so that a stone is some 9 cm deep
    let rows = (s.tile[0] / 0.18 + 0.5) as i64 * 2;
    let y = (v * s.tile[0] + rise) / s.tile[0] * rows as f64;
    let (row, fy, ry) = stone_at(y, rows, 0.12, 7 + wrap(arc, n), seed ^ 2);
    let rw = wrap(row, rows);
    // along the arc: its angle (the arc sine as a polynomial: |q / R| <= 0.69), the stones narrower towards the valleys
    let t = q / R;
    let t2 = t * t;
    let len = R * wide * t * (1.0 + t2 * (1.0 / 6.0 + t2 * (3.0 / 40.0 + t2 * (15.0 / 336.0 + t2 * 0.04))));
    let per = (wide * 1.16 / 0.1 + 0.5) as i64;
    let a = len / (wide * 1.1);
    let z = (a + 0.5) * per as f64 + 0.5 * (rw % 2) as f64;
    let (col, fx, rx) = stone_at(z, 1 << 20, 0.22, rw + 100 + 1000 * wrap(arc, n), seed ^ 3);
    let id = h2(col, rw + 4096 * wrap(arc, n), seed ^ 4);
    let (wx, wy) = (rx * wide * 1.1 / per as f64, ry * s.tile[0] / rows as f64);
    let skew = 0.1 * (rnd_id(id, 9) - 0.5);
    let gap = 0.0025 + 0.0025 * rnd_id(id, 6);
    let mut d = inside(fx + skew * (fy - 0.5), fy, wx, wy, gap, 0.016);
    // the valley: a joint between two arcs
    d = d.min((0.5 - abs(q)) * wide - 0.003);
    let dome = smoothstep(0.0, 0.028, d);
    sett(s, id, d, dome, u, v, rnd_id(id, 8))
}

pub fn curb(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let n = (if s.count > 0 { s.count as i64 } else { 4 }).max(1);
    let (col, fx, rx) = stone_at(u * n as f64, n, 0.3, 3, seed ^ 2);
    let id = h2(wrap(col, n), 5, seed);
    let wide = rx * s.tile[0] / n as f64;
    let d = fx.min(1.0 - fx) * wide - 0.003;
    let stone = smoothstep(0.0, 0.006, d);
    let base = s.color.unwrap_or([0.56, 0.55, 0.53]);
    let m = (s.tile[0] * 90.0) as i64;
    let n1 = vnoise(u * m as f64, v * m as f64, m, m, seed ^ 5);
    let n2 = vnoise(u * 2.0 * m as f64, v * 2.0 * m as f64, 2 * m, 2 * m, seed ^ 6);
    let blot = fbm(u, v, 5, 5, 3, seed ^ 7);
    let mut c = tint(base, 0.9 + 0.2 * rnd_id(id, 1), 1.0, 0.02 * (rnd_id(id, 2) - 0.5));
    c = scale(c, 0.86 + 0.22 * blot);
    if n1 > 0.8 {
        c = scale(c, 0.62);
    } else if n2 > 0.86 {
        c = mix(c, [0.86, 0.84, 0.82], 0.5);
    }
    let c = mix([0.22, 0.2, 0.17], c, stone);
    let edge = smoothstep(0.0, 0.03, d);
    Px { c, h: stone * (0.6 + 0.25 * edge + 0.1 * n1), r: lerp(0.95, 0.82, stone), m: 0.0, a: 1.0 }
}

pub fn flags(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let n = (if s.count > 0 { s.count as i64 } else { 8 }).max(2);
    let deep = s.tile[0] / n as f64;
    let row = floor(v * n as f64) as i64;
    let fy = v * n as f64 - row as f64;
    let rw = wrap(row, n);
    let per = (s.tile[0] / (deep * 1.45) + 0.5) as i64;
    let (col, fx, rx) = stone_at(u * per as f64 + rnd(rw, 1, seed), per, 0.4, rw + 20, seed ^ 3);
    let id = h2(wrap(col, per), rw, seed);
    let d = inside(fx, fy, rx * s.tile[0] / per as f64, deep, 0.003, 0.006);
    let face = smoothstep(0.0, 0.005, d);
    let base = s.color.unwrap_or([0.66, 0.58, 0.47]);
    let (a, b) = ((s.tile[0] * 2.0) as i64, (s.tile[0] * 30.0) as i64);
    let layer = vnoise(u * a as f64, v * b as f64 + 4.0 * fbm(u, v, 5, 5, 2, seed ^ 3), a, b, seed ^ 4);
    let mut c = tint(base, 0.88 + 0.2 * rnd_id(id, 1), 0.85 + 0.3 * rnd_id(id, 2), 0.025 * (rnd_id(id, 3) - 0.5));
    let w = (s.tile[0] * 6.0) as i64;
    c = scale(c, 0.93 + 0.1 * (layer - 0.5) + 0.1 * (fbm(u, v, w, w, 3, seed ^ 5) - 0.5));
    let worn = fbm(u, v, (s.tile[0] * 3.0) as i64, (s.tile[0] * 3.0) as i64, 3, seed ^ 7);
    c = mix(c, scale(c, 0.8), smoothstep(0.6, 0.8, worn) * s.wear);
    let c = mix([0.3, 0.27, 0.22], c, face);
    Px { c, h: clamp01(face * (0.85 + 0.1 * (worn - 0.5) + 0.06 * (rnd_id(id, 4) - 0.5)) + 0.04 * layer), r: lerp(0.95, 0.84, face), m: 0.0, a: 1.0 }
}
