// texgen_schloss -- (GAME2 wave 5 part 2) the masonry of castle Hohenkalm (content/stadt/schloss*.jfs), as texgen.rs's kinds (not in
// its list KINDS: the style sample's checksum stays):
//   "rubble"  roughly squared stone in courses of changing height, no two stones alike, some courses made up of two thin stones, the
//             joints wide and flush with the faces as old lime mortar is.  count: courses a tile (14); wear: how uneven and stained
//   "gravel"  raked gravel: rounded pebbles of one bed close together, sand between them.  count: pebbles along a tile (44); color2: the
//             sand; wear: how far it is trodden in (fewer pebbles stand out)
// Periodic, only + - * /, floor, sqrt and polynomials: the same bits on every target.

use geom::math::{floor, sqrt};

/// the kinds, with what they are for
pub const KINDS: &[(&str, &str)] = &[("rubble", "Bruchstein, grob behauen, in Lagen wechselnder Höhe entlang u, breite helle Fugen; count: Lagen je Kachel (14), wear: wie ungleich"), ("gravel", "geharkter Kies: runde Steinchen dicht an dicht, Sand (color2) dazwischen; count: Steinchen entlang der Kachel (44), wear: wie festgetreten")];

use crate::texgen::{Px, Rgb, TexSpec, clamp01, fbm, h2, mix, rnd, rnd_id, scale, smoothstep, tint, vnoise, wrap};

/// a stone's place on a line of `n` a period with uneven joints: (its number, 0 ..= 1 across it, its width in mean widths)
fn stein(x: f64, n: i64, uneven: f64, row: i64, seed: u64) -> (i64, f64, f64) {
    let i = floor(x) as i64;
    let joint = |k: i64| k as f64 + uneven * (rnd(wrap(k, n), row, seed) - 0.5);
    let k = if x < joint(i) { i - 1 } else if x >= joint(i + 1) { i + 1 } else { i };
    let (a, b) = (joint(k), joint(k + 1));
    (k, (x - a) / (b - a), b - a)
}

/// how far (metres) a point lies inside a stone of wx by wy, its corners rounded
fn drin(fx: f64, fy: f64, wx: f64, wy: f64, fuge: f64, rund: f64) -> f64 {
    let dx = fx.min(1.0 - fx) * wx - fuge;
    let dy = fy.min(1.0 - fy) * wy - fuge;
    if dx < rund && dy < rund {
        let (x, y) = (rund - dx, rund - dy);
        rund - sqrt(x * x + y * y)
    } else {
        dx.min(dy)
    }
}

pub fn rubble(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let n = (if s.count > 0 { s.count as i64 } else { 14 }).max(3);
    let lage = s.tile[0] / n as f64;
    // the joints waver
    let (a, b) = ((s.tile[0] * 2.5) as i64, (s.tile[0] * 7.0) as i64);
    let wu = u + 0.05 * lage / s.tile[0] * 4.0 * (fbm(u, v, b, b, 2, seed ^ 31) - 0.5);
    let wv = v + (0.10 + 0.25 * s.wear) * lage / s.tile[0] * (fbm(u, v, a, a, 2, seed ^ 32) - 0.5) + 0.12 * lage / s.tile[0] * (fbm(u, v, b, b, 2, seed ^ 33) - 0.5);
    let (row, mut fy, ry) = stein(wv * n as f64, n, 0.85, 7, seed ^ 2);
    let rw = wrap(row, n);
    let mut hoch = ry * lage;
    // a course's stones: long in the low ones, nearly square in the high ones
    let per = ((s.tile[0] / (0.26 + 0.75 * lage + 0.1 * rnd(rw, 5, seed))) as i64).max(3);
    let (col, mut fx, rx) = stein(wu * per as f64 + rnd(rw, 1, seed), per, 0.75, rw + 100, seed ^ 3);
    let mut id = h2(wrap(col, per), rw, seed ^ 4);
    let mut breit = rx * s.tile[0] / per as f64;
    // a high stone may be two thin ones, a long one two short ones
    if hoch > 0.17 && rnd_id(id, 11) < 0.28 {
        let t = 0.4 + 0.2 * rnd_id(id, 12);
        let oben = fy < t;
        fy = if oben { fy / t } else { (fy - t) / (1.0 - t) };
        hoch *= if oben { t } else { 1.0 - t };
        id = h2(id as i64 & 0xffff, oben as i64 + 3, seed ^ 5);
    } else if breit > 0.5 && rnd_id(id, 13) < 0.5 {
        let t = 0.35 + 0.3 * rnd_id(id, 14);
        let links = fx < t;
        fx = if links { fx / t } else { (fx - t) / (1.0 - t) };
        breit *= if links { t } else { 1.0 - t };
        id = h2(id as i64 & 0xffff, links as i64 + 7, seed ^ 6);
    }
    // each a little crooked in its bed
    let schief = (0.05 + 0.09 * s.wear) * (rnd_id(id, 9) - 0.5);
    let (fx, fy) = (fx + schief * (fy - 0.5), fy + schief * (fx - 0.5));
    let d = drin(fx, fy, breit, hoch, 0.007 + 0.006 * rnd_id(id, 6), 0.03);
    let stone = smoothstep(-0.002, 0.012, d);
    let dome = smoothstep(0.0, 0.06, d);
    // the stones: most of one bed of the quarry, some greyer, some redder, a few dark
    let base = s.color.unwrap_or([0.78, 0.70, 0.56]);
    let k = rnd_id(id, 1);
    let mut c: Rgb = match (k * 12.0) as u32 {
        0 => tint(base, 0.85, 0.95, 0.0),
        1 => tint(base, 0.92, 0.72, 0.0),
        2 => tint(base, 0.97, 0.8, 0.0),
        3 => tint(base, 0.94, 1.1, 0.012),
        4 => tint(base, 1.04, 0.85, 0.0),
        _ => tint(base, 0.93 + 0.1 * rnd_id(id, 2), 0.92 + 0.14 * rnd_id(id, 4), 0.01 * (rnd_id(id, 3) - 0.5)),
    };
    let g = (s.tile[0] * 60.0) as i64;
    let korn = vnoise(u * g as f64, v * g as f64, g, g, seed ^ 9);
    let rauh = fbm(u, v, b * 2, b * 2, 3, seed ^ 10);
    c = scale(c, 0.9 + 0.07 * korn + 0.14 * (rauh - 0.5) + 0.05 * dome);
    // rain and soot in large patches
    let fleck = smoothstep(0.55, 0.85, fbm(u, v, 3, 2, 3, seed ^ 12));
    c = mix(c, scale(c, 0.8), fleck * s.wear * 0.5);
    let mortar = s.color2.unwrap_or([0.80, 0.76, 0.67]);
    let mc = scale(mortar, 0.88 + 0.12 * korn + 0.14 * (rauh - 0.5));
    let col = mix(mix(mc, scale(mc, 0.85), fleck * s.wear * 0.4), c, stone);
    let h = clamp01(0.3 + 0.12 * (rauh - 0.5) + stone * (0.18 + 0.38 * dome + 0.22 * (rauh - 0.5) + 0.12 * (rnd_id(id, 8) - 0.5)));
    Px { c: col, h, r: 0.92 - 0.06 * stone * dome, m: 0.0, a: 1.0 }
}

pub fn gravel(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let n = (if s.count > 0 { s.count as i64 } else { 44 }).max(4);
    let (x, y) = (u * n as f64, v * n as f64);
    let (ix, iy) = (floor(x) as i64, floor(y) as i64);
    // the nearest pebble's middle and the next one's (squared distances, each pebble with a size of its own)
    let (mut d1, mut d2, mut id) = (9.0f64, 9.0f64, 0u64);
    for j in -1i64..=1 {
        for i in -1i64..=1 {
            let (cx, cy) = (ix + i, iy + j);
            let k = h2(wrap(cx, n), wrap(cy, n), seed ^ 41);
            let dx = x - (cx as f64 + 0.15 + 0.7 * rnd_id(k, 1));
            let dy = y - (cy as f64 + 0.15 + 0.7 * rnd_id(k, 2));
            // (longer one way than the other)
            let l = 0.75 + 0.5 * rnd_id(k, 3);
            let d = (dx * dx * l + dy * dy / l) * (0.75 + 0.6 * rnd_id(k, 4));
            if d < d1 {
                d2 = d1;
                d1 = d;
                id = k;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    let (a, b) = (sqrt(d1), sqrt(d2));
    // some lie deeper, trodden into the sand
    let grob = fbm(u, v, 3, 3, 3, seed ^ 42);
    let tief = (rnd_id(id, 5) * 0.5 + grob * 0.6 - 0.35) * s.wear;
    let stein = smoothstep(0.04 + 0.3 * tief, 0.2 + 0.3 * tief, b - a);
    let rund = clamp01(1.0 - a * 1.35);
    let base = s.color.unwrap_or([0.86, 0.81, 0.71]);
    let sand = s.color2.unwrap_or([0.72, 0.65, 0.53]);
    let c: Rgb = match (rnd_id(id, 6) * 14.0) as u32 {
        0 => tint(base, 0.84, 0.6, 0.0),
        1 => tint(base, 0.9, 1.25, 0.004),
        2 => tint(base, 0.94, 1.1, 0.0),
        _ => tint(base, 0.95 + 0.1 * rnd_id(id, 7), 0.8 + 0.35 * rnd_id(id, 8), 0.0),
    };
    let g = n * 5;
    let korn = vnoise(u * g as f64, v * g as f64, g, g, seed ^ 43);
    let c = scale(c, 0.93 + 0.05 * korn + 0.05 * rund + 0.05 * (grob - 0.5));
    let sc = scale(sand, 0.9 + 0.16 * korn + 0.06 * (grob - 0.5));
    let h = clamp01(0.25 + 0.1 * korn + 0.12 * (grob - 0.5) + stein * (0.2 + 0.35 * rund));
    Px { c: mix(sc, c, stein), h, r: 0.94 - 0.08 * stein, m: 0.0, a: 1.0 }
}
