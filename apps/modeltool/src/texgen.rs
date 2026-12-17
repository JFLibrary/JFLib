// texgen -- (GAME2 wave 2c) the texture generator of modeltool: painted-looking, seamlessly tiling material maps
// computed on the CPU from a kind, colours, a seed and a few knobs (docs/GEOM.md, "Texturen").  Every kind builds a
// height field and an albedo in sRGB from the same pattern (bricks, setts, tiles, grain, weave ...), with the touches
// of a hand-painted texture: each element its own hue and value, soft gradients inside it, lighter edges where the
// relief rises, darker cavities, large soft blotches and weathering.  From the height come the normal map (central
// differences over the tile in metres, the depth of the relief per kind) and the cavity term; the maps are
// albedo (sRGB, alpha for cut-outs), normal (linear, glTF's tangent space, +y up in the image) and "orm" (linear:
// occlusion in R, roughness in G, metallic in B, as glTF's metallicRoughness and occlusion read them).
//
// Seamless: every pattern lives on the torus [0, 1)²: noise on lattices whose period divides the texture, cells and
// layouts counted in whole elements per tile, blurs and differences wrap around.  Deterministic: an integer hash
// (splitmix64's finaliser), + - * / and the correctly rounded square root, no transcendental function, no clock,
// so the bytes are the same on every target (the checksum folds them).

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::math::{floor, sqrt};

/// the kinds the generator knows, with what they are for
pub const KINDS: &[(&str, &str)] = &[
    ("brick", "Ziegel im Läuferverband mit Fugen"),
    ("plaster", "Kalkputz, gestrichen, mit weicher Fleckung und Verwitterung"),
    ("oak", "Eichenbalken mit Maserung, Rissen und Alter (Maserung entlang u)"),
    ("boards", "gestrichene Bretter (Läden, Türen), die Farbe an den Kanten abgenutzt (Bretter entlang v)"),
    ("sett", "Kleinpflaster aus Granit in Reihen mit Fugen"),
    ("cobble", "Feldsteinpflaster aus runden Steinen"),
    ("slab", "Sandsteinplatten für den Gehweg"),
    ("granite", "Granit für Bordsteine, gestockt"),
    ("sandstone", "Sandstein für Sockel, Gewände und Bänke, scharriert"),
    ("ashlar", "Quadermauerwerk aus Sandstein: Lagen gleicher Höhe, Steine verschiedener Länge, feine Fugen, scharriert"),
    ("beaver_tile", "Biberschwanzziegel in Doppeldeckung (Reihen entlang u, die runden Enden unten)"),
    ("slate", "Schiefer in Reihen"),
    ("cast_iron", "Gusseisen, gestrichen"),
    ("brass", "Messing, poliert, mit Anlauf"),
    ("zinc", "Zinkblech mit Patina (Rinnen, Fallrohre)"),
    ("glass", "altes Fensterglas, leicht wellig"),
    ("lacquer", "Lack einer Karosserie"),
    ("rubber", "Gummi der Reifen"),
    ("wool", "Wollstoff in Köperbindung (Weste, Hose, Mütze); mit tweed Sprenkel"),
    ("linen", "Leinen in Leinwandbindung (Hemd)"),
    ("leather", "Leder mit Narbung (Stiefel, Sitze)"),
    ("skin", "Haut"),
    ("hair", "Haar (Strähnen entlang v)"),
    ("paint", "glatte gestrichene Fläche (Rahmen, Schilder)"),
    ("camo", "gespritzter Tarnanstrich: breite Bänder in color2 und Rotbraun auf color, Staub und abgestoßene Stellen (Experiment Tiger)"),
    ("camo_nato", "Dreifarb-Fleckentarn mit klaren Rändern: color die Grundfarbe, color2 die zweite, dazu Schwarz (Experiment Panzer)"),
    ("armor_paint", "einfarbiger Anstrich auf gewalztem oder gegossenem Panzerstahl, mit Staub und weichen dunkleren Stellen (Experiment Panzer)"),
    ("burnt", "ausgebrannter Panzerstahl: Rost, Asche, Ruß; wear 1 ganz verbrannt, 0.3 noch viel Farbe (color, color2 als Flecken) unter Ruß (Experiment Panzer)"),
];

/// what a material asks the generator for
#[derive(Clone, Debug, PartialEq)]
pub struct TexSpec {
    pub kind: String,
    /// sRGB 0 ..= 1: the main colour and a second one (mortar, joints, grain, the wood under the paint, ...)
    pub color: Option<[f64; 3]>,
    pub color2: Option<[f64; 3]>,
    pub seed: u64,
    /// 0 ..= 1: how weathered (dirt, chips, moss, wear)
    pub wear: f64,
    /// metres the texture covers in u and v
    pub tile: [f64; 2],
    /// times the kind's relief depth
    pub relief: f64,
    /// overrides the kind's roughness (0 ..= 1)
    pub roughness: Option<f64>,
    /// elements per tile where the kind counts them (bricks per row, rows, boards, tiles); 0: the kind's own
    pub count: u32,
}

impl TexSpec {
    pub fn new(kind: &str) -> TexSpec {
        TexSpec { kind: String::from(kind), color: None, color2: None, seed: 1, wear: 0.4, tile: [default_tile(kind); 2], relief: 1.0, roughness: None, count: 0 }
    }

    /// a key for caches and file names: every field (the browser's build writes no maps)
    #[cfg(not(target_arch = "wasm32"))]
    pub fn key(&self) -> String {
        let c = |o: Option<[f64; 3]>| o.map_or(String::from("-"), |c| alloc::format!("{:016x}{:016x}{:016x}", c[0].to_bits(), c[1].to_bits(), c[2].to_bits()));
        alloc::format!(
            "tex1 {} {} {} {} {:016x} {:016x}{:016x} {:016x} {} {}",
            self.kind,
            c(self.color),
            c(self.color2),
            self.seed,
            self.wear.to_bits(),
            self.tile[0].to_bits(),
            self.tile[1].to_bits(),
            self.relief.to_bits(),
            self.roughness.map_or(String::from("-"), |r| alloc::format!("{:016x}", r.to_bits())),
            self.count
        )
    }

    /// (GAME2 before wave 5, S33) the texture of a key (None: not one key() writes)
    #[cfg(not(target_arch = "wasm32"))]
    pub fn parse(key: &str) -> Option<TexSpec> {
        let w: Vec<&str> = key.split(' ').collect();
        if w.len() != 10 || w[0] != "tex1" {
            return None;
        }
        let f = |s: &str| u64::from_str_radix(s, 16).ok().map(f64::from_bits);
        let c = |s: &str| -> Option<Option<[f64; 3]>> {
            match s {
                "-" => Some(None),
                _ if s.len() == 48 && s.is_ascii() => Some(Some([f(&s[..16])?, f(&s[16..32])?, f(&s[32..])?])),
                _ => None,
            }
        };
        if w[6].len() != 32 || !w[6].is_ascii() {
            return None;
        }
        let spec = TexSpec {
            kind: String::from(w[1]),
            color: c(w[2])?,
            color2: c(w[3])?,
            seed: w[4].parse().ok()?,
            wear: f(w[5])?,
            tile: [f(&w[6][..16])?, f(&w[6][16..])?],
            relief: f(w[7])?,
            roughness: if w[8] == "-" { None } else { Some(f(w[8])?) },
            count: w[9].parse().ok()?,
        };
        (spec.key() == key).then_some(spec)
    }
}

/// the metres a kind's texture covers by default
pub fn default_tile(kind: &str) -> f64 {
    match kind {
        "plaster" | "slab" => 2.0,
        "beaver_tile" => 0.9,
        "slate" => 0.8,
        "cast_iron" | "rubber" => 0.5,
        "brass" => 0.25,
        "wool" => 0.25,
        "linen" => 0.2,
        "leather" | "skin" => 0.3,
        "hair" => 0.2,
        // (GAME2 wave 4b) the plants
        "leaves" | "foliage" => 0.8,
        "grass" => 0.5,
        _ => 1.0,
    }
}

/// the generated maps of every texture of a run, by its key and size: each made once
pub type TexCache = BTreeMap<String, TexMaps>;

/// the maps of a texture at `size` texels, generated once per run
#[cfg(not(target_arch = "wasm32"))]
pub fn maps<'c>(cache: &'c mut TexCache, t: &TexSpec, size: usize) -> &'c TexMaps {
    let key = alloc::format!("{} {}", t.key(), size);
    cache.entry(key).or_insert_with(|| generate(t, size))
}

/// the generated maps, rows from the top, 4 bytes a texel
#[derive(Clone, Debug, PartialEq)]
pub struct TexMaps {
    pub size: usize,
    pub albedo: Vec<u8>,
    pub normal: Vec<u8>,
    pub orm: Vec<u8>,
    /// whether the albedo's alpha cuts anything out
    pub cutout: bool,
}

// ---------------------------------------------------------------- noise

fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// a hash of two lattice coordinates and a seed
pub(crate) fn h2(x: i64, y: i64, seed: u64) -> u64 {
    mix64((x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ mix64((y as u64).wrapping_add(seed.wrapping_mul(0x632b_e59b_d9b4_e019))))
}

/// uniform in [0, 1)
pub(crate) fn rnd(x: i64, y: i64, seed: u64) -> f64 {
    (h2(x, y, seed) >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
}

fn smooth5(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub(crate) fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

pub(crate) fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let t = clamp01((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}

/// a count of rows whose every other one is shifted: even, so the pattern closes over the tile
fn even_count(count: u32, default: i64) -> i64 {
    if count == 0 { default } else { (count as i64 + 1) / 2 * 2 }
}

pub(crate) fn wrap(i: i64, p: i64) -> i64 {
    i.rem_euclid(p)
}

/// value noise in [0, 1] at (x, y) in lattice units, periodic with px x py lattice cells
pub(crate) fn vnoise(x: f64, y: f64, px: i64, py: i64, seed: u64) -> f64 {
    let (x0, y0) = (floor(x), floor(y));
    let (fx, fy) = (smooth5(x - x0), smooth5(y - y0));
    let (ix, iy) = (x0 as i64, y0 as i64);
    let v = |dx: i64, dy: i64| rnd(wrap(ix + dx, px), wrap(iy + dy, py), seed);
    lerp(lerp(v(0, 0), v(1, 0), fx), lerp(v(0, 1), v(1, 1), fx), fy)
}

/// fractal value noise at (u, v) in [0, 1)²: `oct` octaves from `px` x `py` cells per tile, doubling, gain 1/2;
/// about [0, 1]
pub(crate) fn fbm(u: f64, v: f64, px: i64, py: i64, oct: u32, seed: u64) -> f64 {
    let (mut s, mut a, mut norm) = (0.0, 1.0, 0.0);
    let (mut qx, mut qy) = (px, py);
    for k in 0..oct {
        s += a * vnoise(u * qx as f64, v * qy as f64, qx, qy, seed.wrapping_add(k as u64 * 7919));
        norm += a;
        a *= 0.5;
        qx *= 2;
        qy *= 2;
    }
    s / norm
}

/// cellular noise on a g x g grid of jittered points, periodic: (nearest distance, second distance, the nearest
/// cell's id, the nearest point's offset from (u, v) in cell units)
pub(crate) fn worley(u: f64, v: f64, g: i64, jitter: f64, seed: u64) -> (f64, f64, u64, [f64; 2]) {
    let (x, y) = (u * g as f64, v * g as f64);
    let (cx, cy) = (floor(x) as i64, floor(y) as i64);
    let (mut f1, mut f2, mut id, mut off) = (f64::INFINITY, f64::INFINITY, 0u64, [0.0; 2]);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (nx, ny) = (cx + dx, cy + dy);
            let (wx, wy) = (wrap(nx, g), wrap(ny, g));
            let px = nx as f64 + 0.5 + (rnd(wx, wy, seed) - 0.5) * jitter;
            let py = ny as f64 + 0.5 + (rnd(wx, wy, seed ^ 0x5555) - 0.5) * jitter;
            let (ddx, ddy) = (px - x, py - y);
            let d = sqrt(ddx * ddx + ddy * ddy);
            if d < f1 {
                f2 = f1;
                f1 = d;
                id = h2(wx, wy, seed ^ 0xabc);
                off = [ddx, ddy];
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2, id, off)
}

pub(crate) fn rnd_id(id: u64, k: u64) -> f64 {
    (mix64(id ^ k.wrapping_mul(0x9e37_79b9_7f4a_7c15)) >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
}

// ---------------------------------------------------------------- colour

pub(crate) type Rgb = [f64; 3];

pub(crate) fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

pub(crate) fn scale(a: Rgb, s: f64) -> Rgb {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// a colour moved in value (v: times), saturation (s: towards or away from its grey) and warmth (w: + red - blue)
pub(crate) fn tint(c: Rgb, v: f64, s: f64, w: f64) -> Rgb {
    let g = (c[0] + c[1] + c[2]) / 3.0;
    let sat = [g + (c[0] - g) * s, g + (c[1] - g) * s, g + (c[2] - g) * s];
    [sat[0] * v + w, sat[1] * v, sat[2] * v - w]
}

/// a texel of a kind: albedo (sRGB), height (0 ..= 1), roughness, metallic, alpha
#[derive(Clone, Copy)]
pub(crate) struct Px {
    pub c: Rgb,
    pub h: f64,
    pub r: f64,
    pub m: f64,
    pub a: f64,
}

/// what a kind needs besides its texels: the relief's depth in metres and how strongly cavities darken and edges
/// light up
struct Look {
    depth: f64,
    cavity: f64,
    edge: f64,
    blur: f64,
}

// ---------------------------------------------------------------- the kinds

fn brick(s: &TexSpec, u: f64, v: f64) -> Px {
    let rows = even_count(s.count, 12);
    let per = 4i64;
    let seed = s.seed;
    let row = floor(v * rows as f64) as i64;
    let fy = v * rows as f64 - row as f64;
    let shift = if row % 2 == 1 { 0.5 } else { 0.0 };
    let xb = u * per as f64 + shift;
    let col = floor(xb) as i64;
    let fx = xb - col as f64;
    let colw = wrap(col, per);
    let rw = wrap(row, rows);
    // mortar: 1 cm of a 25 cm brick, 1.2 cm of a 7.7 cm course
    let (mx, my) = (0.045, 0.16);
    let ex = (fx.min(1.0 - fx)) / mx;
    let ey = (fy.min(1.0 - fy)) / my;
    let e = ex.min(ey);
    let face = smoothstep(0.35, 1.0, e);
    let id = h2(colw, rw, seed);
    let r0 = rnd_id(id, 1);
    let base = s.color.unwrap_or([0.62, 0.27, 0.17]);
    let mut c = match (r0 * 10.0) as u32 {
        0 => tint(base, 0.62, 0.8, 0.0),
        1 | 2 => tint(base, 0.85, 1.05, 0.02),
        3 => tint(base, 1.12, 0.85, 0.03),
        _ => tint(base, 0.92 + rnd_id(id, 2) * 0.16, 0.9 + rnd_id(id, 3) * 0.2, 0.0),
    };
    // inside the brick: lighter towards its top, a soft blotch, a few dark specks
    let blot = fbm(u, v, 8, 8, 3, seed ^ 11);
    c = scale(c, 0.9 + 0.12 * (1.0 - fy) + 0.12 * (blot - 0.5));
    let speck = rnd(wrap(floor(u * 512.0) as i64, 512), wrap(floor(v * 512.0) as i64, 512), seed ^ 7);
    if speck > 0.985 {
        c = scale(c, 0.75);
    }
    let mortar = s.color2.unwrap_or([0.74, 0.71, 0.64]);
    let dirt = fbm(u, v, 4, 4, 3, seed ^ 99);
    let m = scale(mortar, 0.85 + 0.2 * dirt - 0.15 * s.wear * (1.0 - dirt));
    let c = mix(m, c, face);
    let bump = fbm(u, v, 32, 32, 2, seed ^ 5);
    let h = 0.35 * smoothstep(0.0, 0.5, e) + 0.55 * face + 0.1 * bump * face;
    Px { c, h, r: 0.88 - 0.05 * face, m: 0.0, a: 1.0 }
}

fn plaster(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let paint = s.color.unwrap_or([0.91, 0.86, 0.74]);
    let lime = s.color2.unwrap_or(tint(paint, 1.06, 0.45, 0.0));
    // the paint: broad soft clouds of value and warmth, brush strokes along u, very little fine grain
    let big = fbm(u, v, 2, 2, 3, seed);
    let mid = fbm(u, v, 5, 5, 2, seed ^ 41);
    let strokes = fbm(u, v, 3, 14, 3, seed ^ 3);
    let mut c = scale(paint, 0.94 + 0.09 * (big - 0.5) * 2.0 * 0.5 + 0.04 * (mid - 0.5) + 0.035 * (strokes - 0.5));
    c = tint(c, 1.0, 1.0 + 0.2 * (big - 0.5), 0.012 * (mid - 0.5));
    // weathering: soft grey-brown rain streaks (noise stretched along v), stronger where `wear`
    let streak = fbm(u, v, 18, 2, 3, seed ^ 17);
    let grime = smoothstep(0.55, 0.9, streak) * s.wear * smoothstep(0.35, 0.7, big);
    c = mix(c, tint(paint, 0.78, 0.55, 0.01), grime * 0.35);
    // a few places where the paint has flaked off: the lime beneath, lighter and rougher, a soft darker rim
    let chipn = fbm(u, v, 6, 6, 3, seed ^ 29);
    let edge = 0.86 - 0.05 * s.wear;
    let chip = smoothstep(edge, edge + 0.02, chipn);
    let rim = smoothstep(edge - 0.03, edge, chipn) * (1.0 - chip);
    c = mix(c, scale(c, 0.93), rim * 0.4);
    let under = mix(tint(paint, 1.06, 0.55, 0.0), lime, 0.5);
    c = mix(c, under, chip * 0.85);
    let fine = fbm(u, v, 48, 48, 2, seed ^ 31);
    let h = 0.5 + 0.18 * (big - 0.5) + 0.12 * (fine - 0.5) + 0.12 * (strokes - 0.5) - 0.1 * chip;
    Px { c, h, r: 0.9 + 0.05 * chip, m: 0.0, a: 1.0 }
}

fn oak(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.36, 0.25, 0.16]);
    // growth rings as long streaks along u: many across the width, gently wavering, each its own shade
    let warp = fbm(u, v, 2, 3, 3, seed) - 0.5;
    let rings = 26.0;
    let t = v * rings + 1.6 * warp + 0.35 * (fbm(u, v, 6, 3, 2, seed ^ 3) - 0.5);
    let ri = floor(t);
    let ring = t - ri;
    let late = smoothstep(0.6, 0.9, ring) * (1.0 - smoothstep(0.9, 1.0, ring));
    let shade = rnd(wrap(ri as i64, 26), 0, seed ^ 8);
    // fibres: fine noise stretched along u
    let fib = vnoise(u * 6.0, v * 320.0, 6, 320, seed ^ 5);
    let fib2 = vnoise(u * 12.0, v * 640.0, 12, 640, seed ^ 6);
    let mut c = scale(base, 1.04 + 0.1 * (shade - 0.5) - 0.18 * late + 0.08 * (fib - 0.5) + 0.05 * (fib2 - 0.5));
    // large soft patches: a painted beam is never one value
    let patch = fbm(u, v, 3, 2, 3, seed ^ 12);
    c = scale(c, 0.9 + 0.2 * patch);
    // age: silvery grey where weathered, dark checks (cracks) along the grain
    let grey = smoothstep(0.55, 0.85, fbm(u, v, 3, 3, 3, seed ^ 9)) * s.wear;
    c = mix(c, tint(base, 1.25, 0.25, 0.0), grey * 0.3);
    let crack_line = vnoise(u * 3.0, v * 36.0, 3, 36, seed ^ 13);
    let crack = smoothstep(0.93, 0.975, crack_line) * smoothstep(0.35, 0.65, vnoise(u * 5.0, v * 5.0, 5, 5, seed ^ 15)) * (0.4 + s.wear);
    c = mix(c, scale(base, 0.22), clamp01(crack));
    let h = 0.55 - 0.12 * late + 0.08 * (fib - 0.5) - 0.7 * clamp01(crack);
    Px { c, h, r: 0.8 + 0.06 * late, m: 0.0, a: 1.0 }
}

fn boards(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let n = if s.count > 0 { s.count as i64 } else { 6 };
    let xb = u * n as f64;
    let b = floor(xb) as i64;
    let fx = xb - b as f64;
    let id = h2(wrap(b, n), 0, seed);
    let gap = smoothstep(0.0, 0.05, fx.min(1.0 - fx));
    let paint = s.color.unwrap_or([0.22, 0.38, 0.27]);
    let wood = s.color2.unwrap_or([0.45, 0.33, 0.21]);
    // the wood under the paint: grain along v
    let g = vnoise(u * n as f64 * 3.0, v * 6.0 + 4.0 * fbm(u, v, n, 2, 2, seed ^ 3), n * 3, 6, seed ^ 4);
    let wc = scale(wood, 0.85 + 0.3 * g);
    let pc = scale(paint, 0.92 + 0.1 * rnd_id(id, 1) + 0.08 * (fbm(u, v, n, 8, 3, seed ^ 7) - 0.5) + 0.06 * (g - 0.5));
    // wear: paint gone near the board's edges and in patches
    let edge = 1.0 - smoothstep(0.04, 0.16, fx.min(1.0 - fx));
    let patch = fbm(u, v, 6, 6, 3, seed ^ 11);
    let worn = smoothstep(0.75, 0.8, patch * (0.6 + 0.6 * s.wear) + edge * 0.35 * s.wear);
    let c = mix(mix(pc, wc, worn), scale(wood, 0.25), 1.0 - gap);
    let h = 0.7 * gap + 0.05 * g + 0.15 * (1.0 - worn) * gap;
    Px { c, h, r: lerp(0.55, 0.8, worn), m: 0.0, a: 1.0 }
}

fn sett(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let rows = if s.count > 0 { s.count as i64 } else { 8 };
    let row = floor(v * rows as f64) as i64;
    let fy0 = v * rows as f64 - row as f64;
    let rw = wrap(row, rows);
    // stones of varying width along a row: 7 or 8 per tile, each row its own split
    let per = 7 + (h2(rw, 0, seed) % 2) as i64;
    let shift = rnd(rw, 1, seed);
    let xb = u * per as f64 + shift;
    let col = floor(xb) as i64;
    let fx0 = xb - col as f64;
    let id = h2(wrap(col, per), rw, seed ^ 3);
    // each stone a little crooked and of its own size: its corners pulled in by up to 12 %
    let (ax, bx) = (0.03 + 0.09 * rnd_id(id, 5), 0.97 - 0.09 * rnd_id(id, 6));
    let (ay, by) = (0.04 + 0.08 * rnd_id(id, 7), 0.96 - 0.08 * rnd_id(id, 8));
    let skew = 0.08 * (rnd_id(id, 9) - 0.5);
    let fx = (fx0 - ax) / (bx - ax) + skew * (fy0 - 0.5);
    let fy = (fy0 - ay) / (by - ay);
    // a rounded square: the distance inside its border, with round corners
    let dx = (0.5 - geom::math::abs(fx - 0.5)).min(1.0);
    let dy = (0.5 - geom::math::abs(fy - 0.5)).min(1.0);
    let corner = 0.18;
    let inside = if dx < corner && dy < corner {
        let (cx, cy) = (corner - dx, corner - dy);
        corner - sqrt(cx * cx + cy * cy)
    } else {
        dx.min(dy)
    };
    let stone = smoothstep(-0.01, 0.06, inside);
    // a worn cushion: flat on top, rounding off to the edges
    let dome = smoothstep(0.0, 0.22, inside);
    let base = s.color.unwrap_or([0.52, 0.5, 0.48]);
    let k = rnd_id(id, 1);
    let mut c = match (k * 8.0) as u32 {
        0 => tint(base, 0.8, 1.1, 0.03),
        1 => tint(base, 1.1, 0.8, 0.015),
        2 => tint(base, 0.92, 1.25, 0.04),
        3 => tint(base, 0.88, 1.0, -0.01),
        _ => tint(base, 0.92 + 0.14 * rnd_id(id, 2), 1.0, 0.012 * (rnd_id(id, 3) - 0.5)),
    };
    let speck = vnoise(u * 200.0, v * 200.0, 200, 200, seed ^ 9);
    let blot = fbm(u, v, 3, 3, 3, seed ^ 19);
    c = scale(c, 0.88 + 0.12 * speck + 0.12 * dome + 0.1 * (blot - 0.5));
    // the joints: sand and dirt, warm, not black
    let joint = s.color2.unwrap_or([0.42, 0.37, 0.3]);
    let dirt = fbm(u, v, 10, 10, 3, seed ^ 13);
    let jc = scale(joint, 0.75 + 0.35 * dirt);
    let c = mix(jc, c, stone);
    let h = stone * (0.45 + 0.55 * dome) + (1.0 - stone) * 0.12 * dirt;
    Px { c, h, r: lerp(0.95, 0.7 - 0.08 * dome, stone), m: 0.0, a: 1.0 }
}

fn cobble(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let g = if s.count > 0 { s.count as i64 } else { 9 };
    let (f1, f2, id, _) = worley(u, v, g, 0.75, seed);
    let edge = f2 - f1;
    let stone = smoothstep(0.04, 0.16, edge);
    let dome = clamp01(1.0 - f1 * 1.5);
    let base = s.color.unwrap_or([0.55, 0.5, 0.44]);
    let k = rnd_id(id, 1);
    let mut c = tint(base, 0.75 + 0.45 * k, 0.7 + 0.6 * rnd_id(id, 2), 0.06 * (rnd_id(id, 3) - 0.5));
    c = scale(c, 0.88 + 0.22 * dome + 0.1 * (vnoise(u * 128.0, v * 128.0, 128, 128, seed ^ 4) - 0.5));
    let joint = s.color2.unwrap_or([0.42, 0.37, 0.3]);
    let c = mix(scale(joint, 0.8 + 0.3 * fbm(u, v, 8, 8, 2, seed ^ 6)), c, stone);
    let h = stone * (0.45 + 0.55 * dome);
    Px { c, h, r: lerp(0.95, 0.65, stone * dome), m: 0.0, a: 1.0 }
}

fn slab(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let rows = even_count(s.count, 4);
    let row = floor(v * rows as f64) as i64;
    let fy = v * rows as f64 - row as f64;
    let rw = wrap(row, rows);
    let per = 3i64;
    let xb = u * per as f64 + if rw % 2 == 1 { 0.5 } else { 0.0 };
    let col = floor(xb) as i64;
    let fx = xb - col as f64;
    let id = h2(wrap(col, per), rw, seed);
    let e = (fx.min(1.0 - fx) / 0.012).min(fy.min(1.0 - fy) / 0.018);
    let face = smoothstep(0.5, 1.5, e);
    let base = s.color.unwrap_or([0.66, 0.58, 0.47]);
    let layer = vnoise(u * 4.0, v * 60.0 + 6.0 * fbm(u, v, 3, 3, 2, seed ^ 3), 4, 60, seed ^ 4);
    let mut c = tint(base, 0.9 + 0.18 * rnd_id(id, 1), 0.85 + 0.3 * rnd_id(id, 2), 0.02 * (rnd_id(id, 3) - 0.5));
    c = scale(c, 0.93 + 0.1 * (layer - 0.5) + 0.08 * (fbm(u, v, 12, 12, 3, seed ^ 5) - 0.5));
    let worn = fbm(u, v, 6, 6, 3, seed ^ 7);
    c = mix(c, scale(c, 0.8), smoothstep(0.6, 0.8, worn) * s.wear);
    let c = mix([0.3, 0.27, 0.22], c, face);
    let h = face * (0.85 + 0.1 * (worn - 0.5)) + 0.05 * layer;
    Px { c, h, r: lerp(0.95, 0.82, face), m: 0.0, a: 1.0 }
}

fn granite(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.6, 0.6, 0.62]);
    let n1 = vnoise(u * 160.0, v * 160.0, 160, 160, seed);
    let n2 = vnoise(u * 320.0, v * 320.0, 320, 320, seed ^ 1);
    let blot = fbm(u, v, 5, 5, 3, seed ^ 2);
    let mut c = scale(base, 0.85 + 0.25 * blot);
    if n1 > 0.78 {
        c = scale(c, 0.55);
    } else if n2 > 0.85 {
        c = mix(c, [0.86, 0.84, 0.82], 0.6);
    } else if n1 < 0.12 {
        c = tint(c, 1.05, 1.0, 0.05);
    }
    // the bush hammer's pits
    let pit = vnoise(u * 96.0, v * 96.0, 96, 96, seed ^ 3);
    let h = 0.6 + 0.25 * pit + 0.15 * blot;
    Px { c, h, r: 0.85, m: 0.0, a: 1.0 }
}

fn sandstone(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.72, 0.58, 0.42]);
    let layer = vnoise(u * 3.0, v * 24.0 + 5.0 * fbm(u, v, 3, 3, 2, seed), 3, 24, seed ^ 1);
    // tooling: fine parallel strokes at a slant (u + v keeps it periodic)
    let tool = vnoise((u + v) * 96.0, (u - v) * 4.0, 96, 4, seed ^ 2);
    let blot = fbm(u, v, 4, 4, 3, seed ^ 3);
    let mut c = scale(base, 0.88 + 0.14 * (layer - 0.5) * 2.0 * 0.5 + 0.12 * blot + 0.05 * (tool - 0.5));
    c = tint(c, 1.0, 0.95 + 0.2 * layer, 0.02 * (blot - 0.5));
    let grime = smoothstep(0.55, 0.85, fbm(u, v, 12, 4, 3, seed ^ 4)) * s.wear;
    c = mix(c, scale(c, 0.65), grime * 0.5);
    let h = 0.5 + 0.2 * (tool - 0.5) + 0.2 * (blot - 0.5) + 0.1 * layer;
    Px { c, h, r: 0.9, m: 0.0, a: 1.0 }
}

fn ashlar(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let rows = even_count(s.count, 6);
    let row = floor(v * rows as f64) as i64;
    let fy = v * rows as f64 - row as f64;
    let rw = wrap(row, rows);
    // stones of 1 to 2 units along a row, the row's own split (three to five per tile)
    let per = 3 + (h2(rw, 0, seed) % 3) as i64;
    let shift = rnd(rw, 1, seed);
    let xb = u * per as f64 + shift;
    let col = floor(xb) as i64;
    let fx = xb - col as f64;
    let id = h2(wrap(col, per), rw, seed ^ 3);
    let (jx, jy) = (0.012 * per as f64, 0.035);
    let e = (fx.min(1.0 - fx) / jx).min(fy.min(1.0 - fy) / jy);
    let face = smoothstep(0.6, 1.4, e);
    let edge = smoothstep(1.0, 3.5, e);
    let base = s.color.unwrap_or([0.78, 0.64, 0.47]);
    // little difference between the stones: a dressed wall, not a patchwork
    let mut c = tint(base, 0.95 + 0.08 * rnd_id(id, 1), 0.92 + 0.12 * rnd_id(id, 2), 0.01 * (rnd_id(id, 3) - 0.5));
    let tool = vnoise((u + v) * 160.0, (u - v) * 6.0, 160, 6, seed ^ 2);
    let blot = fbm(u, v, 4, 4, 3, seed ^ 4);
    c = scale(c, 0.92 + 0.06 * (tool - 0.5) + 0.1 * (blot - 0.5) + 0.05 * (1.0 - edge));
    let grime = smoothstep(0.6, 0.9, fbm(u, v, 10, 3, 3, seed ^ 5)) * s.wear;
    c = mix(c, scale(c, 0.72), grime * 0.4);
    let mortar = s.color2.unwrap_or([0.82, 0.78, 0.7]);
    let c = mix(scale(mortar, 0.9 + 0.1 * blot), c, face);
    let h = 0.3 + 0.6 * edge + 0.05 * (tool - 0.5);
    Px { c, h, r: 0.88, m: 0.0, a: 1.0 }
}

fn beaver_tile(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    // courses along u; each course shows the lower ends of its tiles, the next course's ends lie over its top
    let rows = even_count(s.count, 6);
    let per = 5i64;
    let row = floor(v * rows as f64) as i64;
    let fy = v * rows as f64 - row as f64; // 0 at the top of the visible part, 1 at the lower end
    let rw = wrap(row, rows);
    let shift = if rw % 2 == 1 { 0.5 } else { 0.0 };
    let xb = u * per as f64 + shift;
    let col = floor(xb) as i64;
    let fx = xb - col as f64;
    let id = h2(wrap(col, per), rw, seed);
    // the rounded end: a segment of a circle, the tile's own end reaches below fy = 1 into the next course's top
    let dx = fx - 0.5;
    let end = 1.0 - 0.32 * (dx * dx * 4.0); // where the tile ends at this x (as a fraction of the course)
    let over = fy > end;
    // texels below a tile's end show the tile of the course beneath (shifted by half a tile)
    let (tid, ty, tfx) = if over {
        let rb = wrap(row + 1, rows);
        let sh2 = if rb % 2 == 1 { 0.5 } else { 0.0 };
        let xb2 = u * per as f64 + sh2;
        let c2 = floor(xb2) as i64;
        (h2(wrap(c2, per), rb, seed), fy - 1.0, xb2 - c2 as f64)
    } else {
        (id, fy, fx)
    };
    let gap = smoothstep(0.0, 0.035, tfx.min(1.0 - tfx));
    let base = s.color.unwrap_or([0.66, 0.29, 0.19]);
    let k = rnd_id(tid, 1);
    let mut c = match (k * 9.0) as u32 {
        0 => tint(base, 0.68, 0.9, 0.0),
        1 => tint(base, 0.85, 0.7, -0.01),
        2 => tint(base, 1.1, 0.85, 0.03),
        _ => tint(base, 0.9 + 0.15 * rnd_id(tid, 2), 0.95 + 0.15 * rnd_id(tid, 3), 0.0),
    };
    // lighter towards the end, dark in the shadow of the tile above (top of the visible part)
    let along = clamp01(ty + if over { 1.0 } else { 0.0 });
    c = scale(c, 0.78 + 0.28 * along);
    c = scale(c, 0.92 + 0.12 * (fbm(u, v, 10, 10, 3, seed ^ 5) - 0.5));
    // lichen: yellow-grey dots where weathered
    let lich = vnoise(u * 60.0, v * 60.0, 60, 60, seed ^ 7) * fbm(u, v, 4, 4, 2, seed ^ 8);
    if lich > 0.7 - 0.12 * s.wear {
        c = mix(c, [0.62, 0.6, 0.44], 0.4);
    }
    // the outline of the end: dark under the rim
    let rim = smoothstep(0.0, 0.04, end - fy) * if over { 0.0 } else { 1.0 };
    let shade = if over { smoothstep(0.0, 0.08, fy - end) } else { 1.0 };
    let c = scale(mix(scale(c, 0.25), c, gap), 0.55 + 0.45 * shade);
    let h = if over { 0.15 * along + 0.1 * shade } else { 0.35 + 0.6 * along * rim } * gap;
    Px { c, h, r: 0.82, m: 0.0, a: 1.0 }
}

fn slate(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let rows = even_count(s.count, 8);
    // (half a row down: the tile's border runs through the stones, not along an edge)
    let vr = v * rows as f64 + 0.5;
    let row = floor(vr) as i64;
    let fy = vr - row as f64;
    let rw = wrap(row, rows);
    let per = 5i64;
    let xb = u * per as f64 + if rw % 2 == 1 { 0.5 } else { 0.0 };
    let col = floor(xb) as i64;
    let fx = xb - col as f64;
    let id = h2(wrap(col, per), rw, seed);
    // the lower edge: a slanted, slightly ragged cut (old German slating leans its stones)
    let slant = 0.25 * (fx - 0.5);
    let ragged = 0.05 * vnoise(u * 60.0, v * 6.0, 60, 6, seed ^ 2);
    let low = 1.0 - fy - ragged + slant * 0.5 - 0.1;
    let e = ((fx.min(1.0 - fx)) / 0.025).min(low / 0.06);
    let face = smoothstep(0.2, 1.0, e);
    let base = s.color.unwrap_or([0.25, 0.27, 0.31]);
    let mut c = tint(base, 0.82 + 0.3 * rnd_id(id, 1), 0.9 + 0.3 * rnd_id(id, 3), 0.015 * (rnd_id(id, 2) - 0.5));
    let cleave = vnoise(u * 10.0, v * 90.0, 10, 90, seed ^ 3);
    c = scale(c, 0.9 + 0.18 * cleave + 0.15 * fy);
    let c = mix(scale(base, 0.3), c, face);
    let h = face * (0.35 + 0.55 * fy + 0.1 * cleave);
    Px { c, h, r: 0.55 + 0.15 * cleave, m: 0.0, a: 1.0 }
}

fn cast_iron(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.12, 0.13, 0.13]);
    let blot = fbm(u, v, 4, 4, 3, seed);
    let pit = vnoise(u * 128.0, v * 128.0, 128, 128, seed ^ 1);
    let mut c = scale(base, 0.85 + 0.35 * blot);
    let rust = smoothstep(0.7, 0.85, fbm(u, v, 8, 8, 3, seed ^ 2)) * s.wear;
    c = mix(c, [0.32, 0.17, 0.09], rust * 0.6);
    let h = 0.5 + 0.2 * (pit - 0.5) + 0.2 * (blot - 0.5);
    Px { c, h, r: 0.5 + 0.2 * blot + 0.2 * rust, m: 0.15, a: 1.0 }
}

fn brass(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.86, 0.66, 0.3]);
    let polish = fbm(u, v, 3, 3, 3, seed);
    let tarn = smoothstep(0.55, 0.8, fbm(u, v, 6, 6, 3, seed ^ 1)) * s.wear;
    let c = mix(scale(base, 0.9 + 0.15 * polish), [0.38, 0.33, 0.2], tarn * 0.6);
    let h = 0.5 + 0.05 * (vnoise(u * 64.0, v * 64.0, 64, 64, seed ^ 2) - 0.5);
    Px { c, h, r: 0.22 + 0.15 * (1.0 - polish) + 0.3 * tarn, m: 1.0 - 0.5 * tarn, a: 1.0 }
}

fn zinc(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.55, 0.57, 0.58]);
    let pat = fbm(u, v, 4, 4, 4, seed);
    let white = smoothstep(0.55, 0.8, fbm(u, v, 8, 3, 3, seed ^ 1)) * s.wear;
    let c = mix(scale(base, 0.85 + 0.25 * pat), [0.78, 0.8, 0.79], white * 0.5);
    let h = 0.5 + 0.1 * (pat - 0.5);
    Px { c, h, r: 0.55 + 0.25 * white, m: 0.5 - 0.3 * white, a: 1.0 }
}

fn glass(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.1, 0.13, 0.14]);
    let wave = fbm(u, v, 3, 5, 3, seed);
    let dirt = smoothstep(0.6, 0.9, fbm(u, v, 6, 6, 3, seed ^ 1)) * s.wear;
    let c = mix(scale(base, 0.9 + 0.2 * wave), [0.4, 0.38, 0.33], dirt * 0.3);
    Px { c, h: 0.5 + 0.5 * (wave - 0.5), r: 0.06 + 0.3 * dirt, m: 0.0, a: 1.0 }
}

fn lacquer(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.12, 0.25, 0.18]);
    let peel = vnoise(u * 48.0, v * 48.0, 48, 48, seed);
    let blot = fbm(u, v, 3, 3, 3, seed ^ 1);
    let dust = smoothstep(0.65, 0.9, fbm(u, v, 8, 8, 3, seed ^ 2)) * s.wear;
    let c = mix(scale(base, 0.92 + 0.12 * blot), [0.55, 0.5, 0.42], dust * 0.25);
    Px { c, h: 0.5 + 0.15 * (peel - 0.5), r: 0.2 + 0.1 * blot + 0.4 * dust, m: 0.0, a: 1.0 }
}

/// (experiment Tiger) a sprayed pattern: wide bands along the contours of two soft noises, their edges a few centimetres wide, over
/// rolled steel (a little uneven), dust in the hollows and a few soft darker places
fn camo(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.69, 0.60, 0.38]);
    let gruen = s.color2.unwrap_or([0.29, 0.34, 0.20]);
    let braun = [0.40, 0.21, 0.14];
    // (the edge of a spray gun wavers a little)
    let zittern = 0.02 * (vnoise(u * 24.0, v * 24.0, 24, 24, seed ^ 7) - 0.5);
    let band = |n: f64, breit: f64| 1.0 - smoothstep(breit - 0.016, breit + 0.016, (n - 0.5 + zittern).abs());
    let a = band(fbm(u, v, 3, 3, 2, seed ^ 11), 0.070);
    let b = band(fbm(u, v, 3, 3, 2, seed ^ 12), 0.052);
    let blot = fbm(u, v, 6, 6, 3, seed);
    let walz = vnoise(u * 96.0, v * 96.0, 96, 96, seed ^ 1);
    let mut c = mix(base, gruen, a);
    c = mix(c, braun, b * (1.0 - 0.75 * a));
    c = scale(c, 0.90 + 0.18 * blot);
    let staub = smoothstep(0.55, 0.85, fbm(u, v, 9, 9, 3, seed ^ 2)) * s.wear;
    c = mix(c, [0.62, 0.55, 0.42], staub * 0.35);
    // (worn places: a few soft ones, as painted, no hard chips)
    let ab = smoothstep(0.66, 0.84, fbm(u + 0.02 * (walz - 0.5), v + 0.02 * (blot - 0.5), 22, 22, 3, seed ^ 3)) * s.wear;
    c = mix(c, scale(c, 0.70), ab * 0.55);
    Px { c, h: 0.5 + 0.25 * (walz - 0.5) + 0.25 * (blot - 0.5) - 0.2 * ab, r: 0.62 + 0.12 * blot + 0.15 * staub, m: 0.0, a: 1.0 }
}

/// (experiment, the tanks) what lies on every paint of a tank: a little unevenness of the steel, dust, a few soft darker places
fn stahlanstrich(s: &TexSpec, u: f64, v: f64, c: [f64; 3]) -> Px {
    let seed = s.seed;
    let blot = fbm(u, v, 6, 6, 3, seed);
    let walz = vnoise(u * 96.0, v * 96.0, 96, 96, seed ^ 1);
    let mut c = scale(c, 0.90 + 0.18 * blot);
    let staub = smoothstep(0.55, 0.85, fbm(u, v, 9, 9, 3, seed ^ 2)) * s.wear;
    c = mix(c, [0.62, 0.55, 0.42], staub * 0.30);
    let ab = smoothstep(0.66, 0.84, fbm(u + 0.02 * (walz - 0.5), v + 0.02 * (blot - 0.5), 22, 22, 3, seed ^ 3)) * s.wear;
    c = mix(c, scale(c, 0.70), ab * 0.5);
    Px { c, h: 0.5 + 0.25 * (walz - 0.5) + 0.25 * (blot - 0.5), r: 0.62 + 0.12 * blot + 0.15 * staub, m: 0.0, a: 1.0 }
}

fn armor_paint(s: &TexSpec, u: f64, v: f64) -> Px {
    stahlanstrich(s, u, v, s.color.unwrap_or([0.30, 0.31, 0.20]))
}

/// (experiment, the tanks) large patches with clear edges: the ground colour, the second, black
fn camo_nato(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let grund = s.color.unwrap_or([0.27, 0.32, 0.22]);
    let zwei = s.color2.unwrap_or([0.35, 0.24, 0.18]);
    let z = 0.012 * (vnoise(u * 40.0, v * 40.0, 40, 40, seed ^ 7) - 0.5);
    let a = smoothstep(0.540, 0.552, fbm(u, v, 3, 3, 2, seed ^ 11) + z);
    let b = smoothstep(0.575, 0.587, fbm(u, v, 4, 4, 2, seed ^ 12) + z);
    let c = mix(mix(grund, zwei, a), [0.085, 0.085, 0.08], b);
    stahlanstrich(s, u, v, c)
}

/// (experiment, the tanks) steel after a fire: rust in browns, ash where it was hottest, soot in clouds and running down, and, the less `wear`,
/// the more of the old paint under it
fn burnt(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let farbe = s.color.unwrap_or([0.45, 0.38, 0.25]);
    let zwei = s.color2.unwrap_or(farbe);
    let gross = fbm(u, v, 3, 3, 3, seed);
    let fein = fbm(u, v, 14, 14, 3, seed ^ 1);
    let korn = fbm(u, v, 90, 90, 2, seed ^ 2);
    // rust: from a dark brown to orange
    let rost = mix([0.165, 0.108, 0.085], [0.335, 0.215, 0.148], smoothstep(0.34, 0.80, 0.55 * fein + 0.45 * gross));
    let mut c = scale(rost, 0.92 + 0.16 * korn);
    // ash: grey-white, in the middle of the hottest places
    let asche = smoothstep(0.60, 0.78, fbm(u, v, 5, 5, 3, seed ^ 3)) * s.wear;
    c = mix(c, [0.40, 0.37, 0.335], asche * 0.62);
    // the old paint where the fire did not reach
    let alt = smoothstep(s.wear - 0.16, s.wear + 0.10, 1.0 - fbm(u, v, 4, 4, 3, seed ^ 4) * 0.9) * (1.0 - smoothstep(0.85, 1.0, s.wear));
    let farben = mix(farbe, zwei, smoothstep(0.50, 0.54, fbm(u, v, 3, 3, 2, seed ^ 5)));
    c = mix(c, scale(farben, 0.62 + 0.3 * fein), alt);
    // soot: clouds, and streaks along v
    let russ = smoothstep(0.50, 0.80, 0.6 * fbm(u, v, 4, 4, 3, seed ^ 6) + 0.4 * fbm(u, v, 24, 3, 2, seed ^ 8));
    c = mix(c, [0.045, 0.042, 0.040], russ * 0.85);
    Px { c, h: 0.5 + 0.45 * (korn - 0.5) + 0.35 * (fein - 0.5) - 0.2 * alt, r: 0.88 + 0.1 * fein, m: 0.0, a: 1.0 }
}

fn rubber(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.11, 0.11, 0.1]);
    // a tread of ribs across u (the tyre's run)
    let rib = vnoise(u * 40.0, v * 2.0, 40, 2, seed);
    let t = u * 40.0 - floor(u * 40.0);
    let groove = smoothstep(0.0, 0.15, t.min(1.0 - t) * 2.0);
    let dust = fbm(u, v, 4, 4, 3, seed ^ 1);
    let c = mix(scale(base, 0.85 + 0.3 * groove), [0.35, 0.32, 0.27], 0.25 * dust * s.wear);
    Px { c, h: 0.4 + 0.5 * groove + 0.1 * rib, r: 0.85, m: 0.0, a: 1.0 }
}

fn weave(u: f64, v: f64, threads: i64, twill: bool) -> (f64, f64) {
    // (height, which thread is on top: 0 warp, 1 weft)
    let (x, y) = (u * threads as f64, v * threads as f64);
    let (ix, iy) = (floor(x) as i64, floor(y) as i64);
    let (fx, fy) = (x - ix as f64, y - iy as f64);
    let warp_on_top = if twill { wrap(ix - iy, 4) < 2 } else { (ix + iy) % 2 == 0 };
    // a thread is a ridge across its cell
    let ridge_w = 1.0 - (fx - 0.5) * (fx - 0.5) * 4.0;
    let ridge_f = 1.0 - (fy - 0.5) * (fy - 0.5) * 4.0;
    if warp_on_top { (0.5 + 0.5 * ridge_w, 0.0) } else { (0.5 + 0.5 * ridge_f, 1.0) }
}

fn wool(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.18, 0.17, 0.16]);
    let threads = if s.count > 0 { s.count as i64 } else { 96 };
    let (wh, top) = weave(u, v, threads, true);
    let fuzz = vnoise(u * 256.0, v * 256.0, 256, 256, seed);
    let blot = fbm(u, v, 4, 4, 3, seed ^ 1);
    let mut c = scale(base, 0.85 + 0.2 * wh + 0.1 * (fuzz - 0.5) + 0.1 * (blot - 0.5));
    c = tint(c, 1.0 + 0.05 * top, 1.0, 0.0);
    // tweed: specks of the second colour
    if let Some(c2) = s.color2 {
        let sp = rnd(wrap(floor(u * 384.0) as i64, 384), wrap(floor(v * 384.0) as i64, 384), seed ^ 3);
        if sp > 0.93 {
            c = mix(c, c2, 0.7);
        }
    }
    let worn = smoothstep(0.65, 0.9, fbm(u, v, 6, 6, 3, seed ^ 4)) * s.wear;
    c = mix(c, tint(c, 1.15, 0.7, 0.0), worn * 0.4);
    Px { c, h: 0.6 * wh + 0.2 * fuzz, r: 0.93, m: 0.0, a: 1.0 }
}

fn linen(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.88, 0.86, 0.8]);
    let threads = if s.count > 0 { s.count as i64 } else { 128 };
    let (wh, _) = weave(u, v, threads, false);
    // slubs: thicker spans of a thread
    let slub_w = vnoise(u * threads as f64, v * 6.0, threads, 6, seed);
    let slub_f = vnoise(u * 6.0, v * threads as f64, 6, threads, seed ^ 1);
    let slub = smoothstep(0.8, 0.95, slub_w.max(slub_f));
    let blot = fbm(u, v, 3, 3, 3, seed ^ 2);
    let mut c = scale(base, 0.9 + 0.12 * wh - 0.06 * slub + 0.06 * (blot - 0.5));
    let dirt = smoothstep(0.6, 0.85, fbm(u, v, 5, 5, 3, seed ^ 3)) * s.wear;
    c = mix(c, tint(base, 0.8, 0.8, 0.02), dirt * 0.35);
    Px { c, h: 0.5 * wh + 0.3 * slub, r: 0.9, m: 0.0, a: 1.0 }
}

fn leather(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.2, 0.12, 0.07]);
    let (f1, f2, _, _) = worley(u, v, 64, 0.9, seed);
    let grain = smoothstep(0.0, 0.25, f2 - f1);
    let crease = smoothstep(0.85, 0.95, vnoise(u * 6.0, v * 40.0, 6, 40, seed ^ 1));
    let polish = fbm(u, v, 3, 3, 3, seed ^ 2);
    let mut c = scale(base, 0.85 + 0.25 * polish + 0.1 * grain);
    c = mix(c, scale(base, 0.5), crease * 0.7);
    let scuff = smoothstep(0.7, 0.9, fbm(u, v, 8, 8, 3, seed ^ 3)) * s.wear;
    c = mix(c, tint(base, 1.6, 0.6, 0.0), scuff * 0.4);
    Px { c, h: 0.5 + 0.3 * grain - 0.4 * crease, r: 0.45 + 0.25 * (1.0 - polish) + 0.2 * scuff, m: 0.0, a: 1.0 }
}

fn skin(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.86, 0.64, 0.5]);
    // very soft: a seam of the UV must not show
    let blot = fbm(u, v, 4, 4, 3, seed);
    let red = smoothstep(0.55, 0.85, fbm(u, v, 3, 3, 3, seed ^ 1));
    let pore = vnoise(u * 192.0, v * 192.0, 192, 192, seed ^ 2);
    let mut c = scale(base, 0.985 + 0.03 * (blot - 0.5));
    c = mix(c, tint(base, 0.97, 1.15, 0.02), red * 0.15);
    Px { c, h: 0.5 + 0.1 * (pore - 0.5) + 0.1 * (blot - 0.5), r: 0.55 + 0.1 * pore, m: 0.0, a: 1.0 }
}

fn hair(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.25, 0.16, 0.1]);
    let strand = vnoise(u * 96.0, v * 4.0 + 2.0 * fbm(u, v, 3, 3, 2, seed ^ 1), 96, 4, seed);
    let fine = vnoise(u * 256.0, v * 8.0, 256, 8, seed ^ 2);
    let c = scale(base, 0.7 + 0.5 * strand + 0.2 * (fine - 0.5));
    Px { c, h: 0.4 + 0.4 * strand + 0.2 * fine, r: 0.55 + 0.2 * (1.0 - strand), m: 0.0, a: 1.0 }
}

fn paint(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.9, 0.9, 0.86]);
    let blot = fbm(u, v, 3, 3, 3, seed);
    let strokes = fbm(u, v, 4, 32, 3, seed ^ 1);
    let mut c = scale(base, 0.95 + 0.06 * (blot - 0.5) + 0.04 * (strokes - 0.5));
    let dirt = smoothstep(0.6, 0.85, fbm(u, v, 6, 6, 3, seed ^ 2)) * s.wear;
    c = mix(c, tint(base, 0.75, 0.8, 0.02), dirt * 0.3);
    Px { c, h: 0.5 + 0.2 * (strokes - 0.5), r: 0.45 + 0.15 * blot + 0.2 * dirt, m: 0.0, a: 1.0 }
}

/// the look of a kind: relief depth (metres), cavity and edge strength, the blur radius of both (metres)
fn look(kind: &str) -> Look {
    let l = |depth: f64, cavity: f64, edge: f64, blur: f64| Look { depth, cavity, edge, blur };
    match kind {
        "brick" => l(0.012, 1.6, 0.5, 0.02),
        "plaster" => l(0.004, 1.2, 0.3, 0.05),
        "oak" => l(0.004, 1.5, 0.35, 0.01),
        "boards" => l(0.006, 1.4, 0.4, 0.01),
        "sett" => l(0.014, 1.1, 0.5, 0.025),
        "cobble" => l(0.025, 1.8, 0.45, 0.03),
        "slab" => l(0.008, 1.3, 0.35, 0.03),
        "granite" | "sandstone" => l(0.002, 1.0, 0.25, 0.01),
        "ashlar" => l(0.006, 0.9, 0.3, 0.02),
        "beaver_tile" => l(0.02, 1.6, 0.5, 0.02),
        "slate" => l(0.01, 1.4, 0.4, 0.02),
        "cast_iron" => l(0.0015, 1.2, 0.4, 0.01),
        "camo" | "camo_nato" | "armor_paint" => l(0.0012, 0.8, 0.25, 0.012),
        "burnt" => l(0.0022, 1.1, 0.35, 0.012),
        "brass" | "zinc" | "lacquer" => l(0.0005, 0.6, 0.2, 0.01),
        "glass" => l(0.0008, 0.2, 0.0, 0.02),
        "rubber" => l(0.002, 1.2, 0.3, 0.005),
        "wool" => l(0.0006, 1.2, 0.3, 0.002),
        "linen" => l(0.0004, 1.0, 0.25, 0.002),
        "leather" => l(0.0006, 1.2, 0.35, 0.003),
        "skin" => l(0.0002, 0.5, 0.1, 0.004),
        "hair" => l(0.0006, 1.2, 0.3, 0.002),
        // (GAME2 wave 4b) the plants
        "bark" => l(0.012, 1.6, 0.45, 0.01),
        "leaves" | "foliage" => l(0.003, 1.4, 0.35, 0.004),
        "grass" => l(0.002, 1.2, 0.3, 0.003),
        // (GAME2 wave 5) streets
        "rows" => l(0.014, 1.3, 0.45, 0.02),
        "arcs" => l(0.01, 1.3, 0.45, 0.014),
        "curb" => l(0.004, 1.2, 0.35, 0.02),
        "flags" => l(0.007, 1.3, 0.35, 0.025),
        // (experiment) the heath (texgen_munster.rs)
        _ => crate::texgen_munster::look(kind).map_or(l(0.0005, 0.6, 0.2, 0.01), |[a, b, c, d]| l(a, b, c, d)),
    }
}

fn texel(s: &TexSpec, u: f64, v: f64) -> Px {
    match s.kind.as_str() {
        "brick" => brick(s, u, v),
        "plaster" => plaster(s, u, v),
        "oak" => oak(s, u, v),
        "boards" => boards(s, u, v),
        "sett" => sett(s, u, v),
        "cobble" => cobble(s, u, v),
        "slab" => slab(s, u, v),
        "granite" => granite(s, u, v),
        "sandstone" => sandstone(s, u, v),
        "ashlar" => ashlar(s, u, v),
        "beaver_tile" => beaver_tile(s, u, v),
        "slate" => slate(s, u, v),
        "cast_iron" => cast_iron(s, u, v),
        "brass" => brass(s, u, v),
        "zinc" => zinc(s, u, v),
        "glass" => glass(s, u, v),
        "lacquer" => lacquer(s, u, v),
        "camo" => camo(s, u, v),
        "camo_nato" => camo_nato(s, u, v),
        "armor_paint" => armor_paint(s, u, v),
        "burnt" => burnt(s, u, v),
        "rubber" => rubber(s, u, v),
        "wool" => wool(s, u, v),
        "linen" => linen(s, u, v),
        "leather" => leather(s, u, v),
        "skin" => skin(s, u, v),
        "hair" => hair(s, u, v),
        // (GAME2 wave 4b) the plants' kinds (texgen_pflanzen.rs; not in KINDS, so the style sample's checksum stays)
        "bark" => crate::texgen_pflanzen::bark(s, u, v),
        "leaves" => crate::texgen_pflanzen::leaves(s, u, v),
        "foliage" => crate::texgen_pflanzen::foliage(s, u, v),
        "grass" => crate::texgen_pflanzen::grass(s, u, v),
        // (GAME2 wave 5) the stones of streets that follow their way (texgen_pflaster.rs; not in KINDS either)
        "rows" => crate::texgen_pflaster::rows(s, u, v),
        "arcs" => crate::texgen_pflaster::arcs(s, u, v),
        "curb" => crate::texgen_pflaster::curb(s, u, v),
        "flags" => crate::texgen_pflaster::flags(s, u, v),
        // (experiment) the heath: its ground, its plants (texgen_munster.rs; not in KINDS either)
        _ => crate::texgen_munster::texel(s, u, v).unwrap_or_else(|| paint(s, u, v)),
    }
}

/// a periodic box blur of radius r texels (twice: close to a tent)
fn blur(src: &[f64], n: usize, r: usize) -> Vec<f64> {
    if r == 0 {
        return src.to_vec();
    }
    let pass = |inp: &[f64], horizontal: bool| -> Vec<f64> {
        let mut out = vec![0.0; n * n];
        let k = (2 * r + 1) as f64;
        for line in 0..n {
            let at = |i: usize| if horizontal { line * n + i % n } else { (i % n) * n + line };
            let mut s = 0.0;
            for i in 0..=2 * r {
                s += inp[at(n * 2 + i - r)];
            }
            for i in 0..n {
                out[at(i)] = s / k;
                s += inp[at(n * 2 + i + r + 1)] - inp[at(n * 2 + i - r)];
            }
        }
        out
    };
    let a = pass(src, true);
    let b = pass(&a, false);
    let c = pass(&b, true);
    pass(&c, false)
}

/// the texture of `s` at `n` texels a side (a power of two from 16)
pub fn generate(s: &TexSpec, n: usize) -> TexMaps {
    generate_at(s, n, [0, 0])
}

/// the texture sampled `tiles` whole tiles over: the same as `generate` when the pattern is periodic (the check of
/// seamlessness: selftest)
pub fn generate_at(s: &TexSpec, n: usize, tiles: [i64; 2]) -> TexMaps {
    let mut px = Vec::with_capacity(n * n);
    for j in 0..n {
        for i in 0..n {
            let (u, v) = ((i as f64 + 0.5) / n as f64 + tiles[0] as f64, (j as f64 + 0.5) / n as f64 + tiles[1] as f64);
            px.push(texel(s, u, v));
        }
    }
    let lk = look(&s.kind);
    let h: Vec<f64> = px.iter().map(|p| p.h).collect();
    // the blur's radius in texels: metres over the texel's size
    let texel_m = (s.tile[0] / n as f64).max(1e-9);
    let r = ((lk.blur / texel_m) as usize).clamp(1, n / 8);
    let soft = blur(&h, n, r);
    let mut albedo = Vec::with_capacity(4 * n * n);
    let mut normal = Vec::with_capacity(4 * n * n);
    let mut orm = Vec::with_capacity(4 * n * n);
    let depth = lk.depth * s.relief;
    let (tu, tv) = (s.tile[0] / n as f64, s.tile[1] / n as f64);
    let byte = |x: f64| (clamp01(x) * 255.0 + 0.5) as u8;
    let mut cutout = false;
    for j in 0..n {
        for i in 0..n {
            let k = j * n + i;
            let p = px[k];
            let at = |di: i64, dj: i64| h[(wrap(j as i64 + dj, n as i64) as usize) * n + wrap(i as i64 + di, n as i64) as usize];
            // slopes in metres per metre: +x to the right, +y up the image (rows go down)
            let sx = (at(1, 0) - at(-1, 0)) * 0.5 * depth / tu;
            let sy = (at(0, -1) - at(0, 1)) * 0.5 * depth / tv;
            let len = sqrt(sx * sx + sy * sy + 1.0);
            let nn = [-sx / len, -sy / len, 1.0 / len];
            normal.extend_from_slice(&[byte(nn[0] * 0.5 + 0.5), byte(nn[1] * 0.5 + 0.5), byte(nn[2] * 0.5 + 0.5), 255]);
            // painted touches: cavities darker, rises lighter
            let d = p.h - soft[k];
            let cav = clamp01(-d * lk.cavity * 2.0);
            let rise = clamp01(d * lk.edge * 2.0);
            let shade = (1.0 - 0.55 * cav) * (1.0 + 0.35 * rise);
            let c = scale(p.c, shade);
            if p.a < 0.5 {
                cutout = true;
            }
            albedo.extend_from_slice(&[byte(c[0]), byte(c[1]), byte(c[2]), byte(p.a)]);
            let ao = 1.0 - 0.6 * cav;
            let rough = match s.roughness {
                Some(r) => clamp01(r + (p.r - 0.5) * 0.3),
                None => p.r,
            };
            orm.extend_from_slice(&[byte(ao), byte(rough), byte(p.m), 255]);
        }
    }
    TexMaps { size: n, albedo, normal, orm, cutout }
}

/// how well a map tiles: the mean absolute difference of the bytes across the wrap (last column to the first, last
/// row to the first) against the mean across neighbouring columns and rows inside; 1 means as smooth as inside
pub fn seam_ratio(map: &[u8], n: usize) -> f64 {
    let at = |i: usize, j: usize, c: usize| map[(j * n + i) * 4 + c] as f64;
    let (mut seam, mut inner) = (0.0, 0.0);
    let (mut ns, mut ni) = (0u64, 0u64);
    for j in 0..n {
        for c in 0..3 {
            seam += geom::math::abs(at(n - 1, j, c) - at(0, j, c));
            ns += 1;
            for i in 0..n - 1 {
                inner += geom::math::abs(at(i + 1, j, c) - at(i, j, c));
                ni += 1;
            }
        }
    }
    for i in 0..n {
        for c in 0..3 {
            seam += geom::math::abs(at(i, n - 1, c) - at(i, 0, c));
            ns += 1;
            for j in 0..n - 1 {
                inner += geom::math::abs(at(i, j + 1, c) - at(i, j, c));
                ni += 1;
            }
        }
    }
    // (one byte added to both: a nearly constant map does not make a ratio of noise)
    let (s, i) = (seam / ns as f64, inner / ni as f64);
    (s + 1.0) / (i + 1.0)
}
