// bild_land/haeuser/technik/hof -- what a yard keeps: wire boxes, tyres, wrecks, steel in racks, pipes of concrete, boards and bricks in packs, tanks, office
// boxes, containers one on the other; conveyors and a screen for gravel; masts with lamps; a gardener's tables and tunnels

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::siedlung::technik as t;
use landstrich::typen::Dingart;

use super::super::dinge::{Modell, W};
use super::super::farben::{self, Fach};
use super::super::form::{einheit, minus, wuerfel, V};
use super::super::stoffe::{BETON, BRETT, FALZ, GLATT, LACK, LAUBWERK, PUTZ, WELLE, ZIEGEL};
use super::super::stoffe_anlagen::{ERDE, JE_HAUFEN, LACKIERT, ROSTIG, SCHROTT, VERZINKT};
use super::super::zaun;
use super::{eine, stufen, TAU};

pub fn modell(a: Dingart, v: usize) -> Modell {
    use Dingart as D;
    match a {
        D::Gitterboxen => stufen(gitterboxen(v, false), gitterboxen(v, true), 0.0040, 0.050),
        D::Reifenstapel => eine(reifen(v), 0.006),
        D::Wrackstapel => stufen(wracks(v, false), wracks(v, true), 0.0040, 0.060),
        D::Stahllager => stufen(stahl(v, false), stahl(v, true), 0.0040, 0.060),
        D::Betonteile => stufen(betonteile(v, false), betonteile(v, true), 0.0040, 0.050),
        D::Ballen => stufen(stapelgut(v, false), stapelgut(v, true), 0.0040, 0.050),
        D::Kleintank => stufen(tank(v, false), tank(v, true), 0.0035, 0.055),
        D::Buerocontainer => stufen(buero(v, false), buero(v, true), 0.0035, 0.055),
        D::Foerderband => stufen(band(v, false), band(v, true), 0.0035, 0.070),
        D::Siebanlage => stufen(sieb(false), sieb(true), 0.0030, 0.070),
        D::Lichtmast => stufen(mast(v, false), mast(v, true), 0.0060, 0.120),
        D::Containerstapel => stufen(container(v, false), container(v, true), 0.0030, 0.055),
        D::Schiffspoller => eine(poller(), 0.009),
        D::Bandbruecke => stufen(bruecke(false), bruecke(true), 0.0025, 0.110),
        D::Pflanztisch => stufen(pflanzen(v, false), pflanzen(v, true), 0.0040, 0.050),
        D::Folientunnel => stufen(tunnel(false), tunnel(true), 0.0035, 0.070),
        D::Uebungsturm => stufen(uebung(false), uebung(true), 0.0030, 0.100),
        _ => stufen(kuehler(false), kuehler(true), 0.0045, 0.060),
    }
}

pub(super) fn w01(n: u32, k: u32) -> f32 {
    wuerfel(n.wrapping_mul(0x9E37_79B9) ^ 0x77, k)
}

/// boxes of wire on feet, two or three high, what is in them; 2 x 2 of them side by side
fn gitterboxen(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let (b, l, h) = (1.24, 0.84, 0.97);
    for i in 0..2 {
        for k in 0..2 {
            let n = 1 + (w01(v as u32 * 9 + i * 2 + k, 1) * 2.6) as u32;
            for e in 0..n {
                let (x, z, y) = ((i as f32 - 0.5) * 1.34, (k as f32 - 0.5) * 0.94, e as f32 * h);
                let s = v as u32 * 50 + i * 20 + k * 10 + e;
                if fern {
                    w.quader(LACKIERT, [farben::BLAU, farben::ZINK, farben::ROST][(w01(s, 2) * 3.0) as usize % 3], [x, z], [b, l], [y + 0.1, y + h]);
                    continue;
                }
                let f = [farben::ZINK, farben::STAHL, farben::BLAU][v];
                for (a, c) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    w.quader(LACKIERT, f, [x + a * (0.5 * b - 0.03), z + c * (0.5 * l - 0.03)], [0.06, 0.06], [y, y + h]);
                }
                for y in [y + 0.12, y + 0.90] {
                    for s in [-1.0f32, 1.0] {
                        w.quader(LACKIERT, f, [x, z + s * (0.5 * l - 0.02)], [b - 0.12, 0.04], [y, y + 0.05]);
                        w.quader(LACKIERT, f, [x + s * (0.5 * b - 0.02), z], [0.04, l - 0.12], [y, y + 0.05]);
                    }
                }
                w.quader(LACKIERT, f, [x, z], [b - 0.06, l - 0.06], [y + 0.12, y + 0.14]);
                let (a, c) = (0.5 * b - 0.02, 0.5 * l - 0.02);
                zaun::blatt(&mut w.b, &[[x - a, y, z - c], [x + a, y, z - c], [x + a, y, z + c], [x - a, y, z + c], [x - a, y, z - c]], 1, 0.9, 0.16, 0.92);
                // (castings, turned parts, a sack of rests)
                let voll = 0.25 + 0.5 * w01(s, 3);
                for q in 0..7u32 {
                    let (dx, dz) = ((w01(s, 10 + q) - 0.5) * 0.85, (w01(s, 20 + q) - 0.5) * 0.5);
                    let g = 0.10 + 0.10 * w01(s, 30 + q);
                    let y0 = y + 0.14 + voll * 0.7 * w01(s, 40 + q);
                    let f = [farben::STAHL, farben::ROST, farben::STAHL_DUNKEL, farben::ORANGE][(w01(s, 50 + q) * 4.0) as usize % 4];
                    if q % 2 == 0 { w.b.rohr(LACKIERT, f, [x + dx - g, y0, z + dz], [x + dx + g, y0 + 0.05, z + dz], [0.6 * g, 0.6 * g], 8) } else { w.quader(LACKIERT, f, [x + dx, z + dz], [2.0 * g, 1.6 * g], [y0, y0 + g]) }
                }
                w.block(SCHROTT, 1.6, [x, z], [b - 0.12, l - 0.12], [y + 0.14, y + 0.14 + 0.5 * voll], 0.0);
            }
        }
    }
    w
}

/// tyres in piles; the second one of large ones, thrown on a heap
fn reifen(v: usize) -> W {
    let mut w = W::neu();
    let reif = |w: &mut W, m: V, r: f32, b: f32| w.b.dreh(GLATT, farben::REIFEN, m, &[[0.60 * r, 0.12 * b], [0.68 * r, 0.0], [0.94 * r, 0.04 * b], [r, 0.22 * b], [r, 0.78 * b], [0.94 * r, 0.96 * b], [0.68 * r, b], [0.60 * r, 0.88 * b], [0.56 * r, 0.5 * b], [0.60 * r, 0.12 * b]], 14);
    if v == 0 {
        for i in 0..5u32 {
            let (x, z) = ((i % 3) as f32 * 0.74 - 0.74, (i / 3) as f32 * 0.72 - 0.36);
            for e in 0..3 + (w01(i, 1) * 5.0) as u32 {
                reif(&mut w, [x + 0.05 * w01(i * 9 + e, 2), 0.20 * e as f32, z + 0.05 * w01(i * 9 + e, 3)], 0.32, 0.20);
            }
        }
    } else {
        for i in 0..4u32 {
            let (x, z) = ((i % 2) as f32 * 1.3 - 0.65, (i / 2) as f32 * 1.3 - 0.65);
            for e in 0..1 + (w01(i, 5) * 3.0) as u32 {
                reif(&mut w, [x + 0.10 * w01(i * 9 + e, 6), 0.42 * e as f32, z + 0.1 * w01(i * 9 + e, 7)], 0.62, 0.42);
            }
        }
    }
    w
}

/// cars without wheels, dented, one on the other; blocks from the press
fn wracks(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    if v == 1 {
        for k in 0..3 {
            for i in 0..3 {
                for e in 0..2 + (w01(k * 3 + i, 1) * 2.0) as u32 {
                    let (x, z) = ((i as f32 - 1.0) * 1.12 + 0.08 * w01(k * 9 + i + e, 2), (k as f32 - 1.0) * 1.42);
                    w.block(SCHROTT, 2.6, [x, z], [1.0, 1.3], [0.86 * e as f32, 0.86 * e as f32 + 0.84], 0.10 * (w01(k + i * 7 + e, 3) - 0.5));
                }
            }
        }
        return w;
    }
    let farbe = [farben::ROT, farben::SILBER, farben::BLAU, farben::WEISS, farben::TUER_GRUEN, farben::WEINROT, farben::STAHL, farben::BEIGE];
    // sections along a body: where, how high its waist and its roof lie, half as broad as it is below and at the roof
    const SCHNITT: [[f32; 5]; 12] = [[-2.06, 0.46, 0.46, 0.66, 0.60], [-1.98, 0.64, 0.68, 0.80, 0.72], [-1.62, 0.74, 0.80, 0.84, 0.74], [-1.30, 0.80, 0.88, 0.85, 0.72], [-0.92, 0.84, 1.26, 0.85, 0.62], [-0.10, 0.84, 1.38, 0.86, 0.62], [0.42, 0.84, 1.32, 0.86, 0.62], [0.95, 0.82, 0.92, 0.85, 0.72], [1.30, 0.76, 0.84, 0.84, 0.74], [1.72, 0.68, 0.74, 0.83, 0.74], [1.98, 0.56, 0.60, 0.79, 0.70], [2.05, 0.40, 0.42, 0.66, 0.60]];
    for s in 0..2u32 {
        let x0 = s as f32 * 2.1 - 1.05;
        let mut y = 0.12;
        for e in 0..3 {
            let n = s * 3 + e;
            let f = farbe[(w01(n, 11) * 8.0) as usize % 8];
            let platt = [0.95f32, 0.70, 0.55][(w01(n, 12) * 3.0) as usize % 3];
            let q = 0.10 * (w01(n, 13) - 0.5);
            // (around a section: sill, waist, shoulder, roof and back down)
            let p = |i: usize, k: usize| -> V {
                let c = SCHNITT[i];
                let d = |m: u32| 0.09 * (w01(n * 40 + i as u32 * 9 + k as u32, m) - 0.5);
                let (a, h) = [(-0.97 * c[3], 0.0f32), (-c[3], 0.5 * c[1]), (-0.97 * c[3], c[1]), (-c[4], c[2]), (c[4], c[2]), (0.97 * c[3], c[1]), (c[3], 0.5 * c[1]), (0.97 * c[3], 0.0)][k];
                // (what was above the waist is pushed in)
                let h = if h > c[1] + 0.01 { c[1] + (h - c[1]) * (1.6 * platt - 0.55) } else { h * (0.6 + 0.4 * platt) };
                let (x, z) = (a + d(1), c[0] + d(2));
                [x0 + x * cos(q) + z * sin(q), y + (h + d(3) * (h + 0.2)).max(0.0), z * cos(q) - x * sin(q)]
            };
            let m = |a: V, b: V, t: f32| super::mitte(a, b, t);
            for i in 0..11 {
                for k in 0..7 {
                    let e = [p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1)];
                    let nn = super::kreuz(minus(e[1], e[0]), minus(e[3], e[0]));
                    let aus = [[-1.0f32, -0.2, 0.0], [-1.0, 0.3, 0.0], [-0.7, 0.7, 0.0], [0.0, 1.0, 0.0], [0.7, 0.7, 0.0], [1.0, 0.3, 0.0], [1.0, -0.2, 0.0]][k];
                    let nn = if super::punkt(nn, aus) < 0.0 { [-nn[0], -nn[1], -nn[2]] } else { nn };
                    let rost = w01(n * 60 + i as u32 * 8 + k as u32, 5) < 0.16;
                    let (st, fa) = if rost { (ROSTIG, farben::ROST) } else { (LACKIERT, f) };
                    w.platte(st, fa, &e, nn);
                    if fern {
                        continue;
                    }
                    let nn = einheit(nn);
                    let vor = |a: V, t: f32| [a[0] + nn[0] * t, a[1] + nn[1] * t, a[2] + nn[2] * t];
                    // ---- holes where the panes were: at the sides, before and behind the roof
                    let loch = matches!((i, k), (4..=6, 2) | (4..=6, 4) | (3, 3) | (6, 3));
                    if loch {
                        let mm = m(m(e[0], e[2], 0.5), m(e[1], e[3], 0.5), 0.5);
                        w.platte(GLATT, farben::SCHWARZ, &e.map(|a| vor(m(a, mm, 0.16), 0.006)), nn);
                    }
                    // ---- the arches where its wheels were
                    if matches!((i, k), (2, 0 | 6) | (8, 0 | 6)) {
                        let u = einheit(minus(e[1], e[0]));
                        let o = m(e[0], e[1], 0.5);
                        let bogen: Vec<V> = (0..=8).map(|j| { let a = 0.5 * TAU * j as f32 / 8.0; let (c, s) = (cos(a), sin(a)); vor([o[0] + u[0] * 0.33 * c, o[1] + 0.33 * s, o[2] + u[2] * 0.33 * c], 0.02) }).collect();
                        w.platte(GLATT, farben::SCHWARZ, &bogen, nn);
                        w.rolle(ROSTIG, farben::ROST, vor([o[0], o[1] + 0.10, o[2]], -0.05), vor([o[0], o[1] + 0.10, o[2]], 0.06), 0.13, 10);
                    }
                    // ---- the gaps of doors, bonnet, boot
                    if matches!((i, k), (4 | 5 | 6, 1 | 5) | (3 | 8, 3)) {
                        let (a, b) = (e[0], e[3]);
                        let g = einheit(minus(e[1], e[0]));
                        let t = |a: V, s: f32| vor([a[0] + g[0] * s, a[1] + g[1] * s, a[2] + g[2] * s], 0.005);
                        w.platte(GLATT, farben::SCHWARZ, &[t(a, 0.0), t(a, 0.016), t(b, 0.016), t(b, 0.0)], nn);
                    }
                }
            }
            for (i, z) in [(0usize, -1.0f32), (11, 1.0)] {
                let e: Vec<V> = (0..8).map(|k| p(i, k)).collect();
                w.platte(LACKIERT, farben::STAHL_DUNKEL, &e, [0.0, 0.0, z]);
                // (holes of its lamps)
                for s in [-1.0f32, 1.0] {
                    let o = m(m(e[0], e[7], 0.5), m(e[3], e[4], 0.5), 0.72);
                    w.quader_an(GLATT, if w01(n, 30 + i as u32) < 0.5 { farben::SCHWARZ } else { farben::GLAS_HELL }, [o[0] + s * 0.42, o[2] + 0.01 * z], [0.26, 0.05], [o[1] - 0.05, o[1] + 0.05], q);
                }
            }
            y += 0.98 * platt + 0.18;
        }
    }
    let _ = fern;
    w
}

/// a rack with arms: beams and bars on it; plates that stand
fn stahl(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    if v == 0 {
        for z in [-2.4f32, -0.8, 0.8, 2.4] {
            w.quader(LACKIERT, farben::BLAU, [0.0, z], [0.20, 0.16], [0.0, 3.0]);
            w.quader(LACKIERT, farben::BLAU, [0.0, z], [2.5, 0.16], [0.0, 0.14]);
            for y in [0.9f32, 1.7, 2.5] {
                w.quader(LACKIERT, farben::ORANGE, [0.0, z], [2.3, 0.10], [y - 0.10, y]);
            }
        }
        for s in [-1.0f32, 1.0] {
            for (e, y) in [0.14f32, 0.9, 1.7, 2.5].into_iter().enumerate() {
                let n = (e as u32 + 1) * 10 + if s > 0.0 { 5 } else { 0 };
                let was = (w01(n, 1) * 4.0) as u32;
                if fern {
                    w.quader(LACKIERT, [farben::ROST, farben::STAHL, farben::ROST, farben::ZINK][was as usize % 4], [s * 0.64, 0.0], [0.85, 6.0], [y, y + 0.32]);
                    continue;
                }
                match was {
                    0 => for i in 0..3 {
                        // (beams: web, two flanges)
                        let x = s * (0.34 + 0.28 * i as f32);
                        for (b, h0, h1) in [(0.20f32, 0.0f32, 0.02f32), (0.02, 0.02, 0.28), (0.20, 0.28, 0.30)] {
                            w.quader(ROSTIG, farben::ROST, [x, 0.08 * i as f32], [b, 6.0], [y + h0, y + h1]);
                        }
                    },
                    1 => for i in 0..11 {
                        let (q, r) = (i % 6, i / 6);
                        w.b.rohr(LACKIERT, farben::STAHL, [s * (0.28 + 0.15 * q as f32 + 0.075 * r as f32), y + 0.07 + 0.13 * r as f32, -3.0], [s * (0.28 + 0.15 * q as f32 + 0.075 * r as f32), y + 0.07 + 0.13 * r as f32, 3.0], [0.068, 0.068], 8);
                    },
                    2 => for i in 0..5 {
                        let x = s * (0.30 + 0.18 * i as f32);
                        w.quader(ROSTIG, farben::ROST, [x, 0.0], [0.14, 5.6], [y, y + 0.14]);
                        w.quader(ROSTIG, farben::ROST, [x, 0.1], [0.14, 5.8], [y + 0.15, y + 0.29]);
                    },
                    _ => for i in 0..24 {
                        let (a, b) = (0.10 * w01(n + i, 3), 0.9 * w01(n + i, 4));
                        w.b.rohr(ROSTIG, farben::ROST, [s * (0.22 + b), y + 0.02 + a, -2.9 + 0.2 * w01(n + i, 5)], [s * (0.22 + b), y + 0.02 + a, 2.9], [0.014, 0.014], 4);
                    },
                }
            }
        }
        return w;
    }
    // ---- plates on edge between posts, a coil or two
    for i in 0..9 {
        let x = -1.2 + 0.18 * i as f32;
        let (l, h) = (2.4 + 1.2 * w01(i, 1), 1.1 + 0.6 * w01(i, 2));
        w.quader(ROSTIG, if i % 3 == 0 { farben::STAHL } else { farben::ROST }, [x, 0.0], [0.03, l], [0.14, 0.14 + h]);
    }
    for z in [-1.0f32, 1.0] {
        w.quader(LACKIERT, farben::GELB, [-0.3, z], [2.3, 0.14], [0.0, 0.14]);
        for i in 0..6 {
            w.quader(LACKIERT, farben::GELB, [-1.3 + 0.36 * i as f32, z], [0.06, 0.06], [0.14, 1.25]);
        }
    }
    for (x, z) in [(1.7f32, -0.9f32), (1.7, 0.9)] {
        // (a coil lies on its side)
        let (r, b) = (0.62, 0.5);
        w.achse(VERZINKT, farben::STAHL, [x - b, r + 0.1, z], [x + b, r + 0.1, z], &[[0.0, 0.30], [0.0, r], [2.0 * b, r], [2.0 * b, 0.30], [0.0, 0.30]], if fern { 10 } else { 24 });
        w.quader(BRETT, farben::HOLZ, [x, z], [1.1, 0.7], [0.0, 0.12]);
    }
    w
}

/// rings of concrete for shafts, pipes; slabs and kerbs on pallets
fn betonteile(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let n = if fern { 10 } else { 22 };
    if v == 0 {
        for i in 0..3u32 {
            let x = (i as f32 - 1.0) * 1.55;
            for e in 0..1 + (w01(i, 1) * 3.0) as u32 {
                let y = 0.52 * e as f32;
                w.walze(BETON, farben::BETON, [x, y, -0.9], &[[0.68, 0.0], [0.68, 0.50], [0.55, 0.50], [0.55, 0.0]], n);
            }
        }
        // (pipes in a pyramid)
        for (x, y) in [(-0.95f32, 0.42f32), (0.0, 0.42), (0.95, 0.42), (-0.475, 1.24), (0.475, 1.24)] {
            w.achse(BETON, farben::BETON, [x, y, 0.4], [x, y, 2.6], &[[0.0, 0.33], [0.0, 0.42], [2.2, 0.42], [2.2, 0.33], [0.0, 0.33]], n);
        }
        return w;
    }
    for i in 0..6u32 {
        let (x, z) = ((i % 3) as f32 * 1.35 - 1.35, (i / 3) as f32 * 1.35 - 0.68);
        w.quader(BRETT, farben::HOLZ, [x, z], [1.1, 1.0], [0.0, 0.13]);
        let lagen = 4 + (w01(i, 1) * 5.0) as u32;
        let f = [farben::BETON, farben::KAMIN, farben::STEIN, farben::GRAU, farben::STEIN_HELL][(w01(i, 2) * 5.0) as usize % 5];
        for e in 0..if fern { 1 } else { lagen } {
            let h = if fern { 0.11 * lagen as f32 } else { 0.105 };
            let y = 0.13 + 0.11 * e as f32;
            let d = 0.02 * (w01(i * 20 + e, 3) - 0.5);
            w.quader(BETON, f, [x + d, z - d], [1.04, 0.96], [y, y + h]);
        }
    }
    w
}

/// packs of boards with laths between them; bricks on pallets; sacks and large bags
fn stapelgut(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    match v {
        0 => for i in 0..2u32 {
            let x = (i as f32 - 0.5) * 1.45;
            for q in [-1.6f32, 0.0, 1.6] {
                w.quader(BRETT, farben::HOLZ_GRAU, [x, q], [1.2, 0.12], [0.0, 0.12]);
            }
            let pakete = 1 + (w01(i, 1) * 2.4) as u32;
            for e in 0..pakete {
                let y0 = 0.12 + 0.95 * e as f32;
                let f = [farben::HOLZ_HELL, farben::HOLZ, farben::HOLZ_GRAU][(w01(i * 3 + e, 2) * 3.0) as usize % 3];
                if fern {
                    w.quader(BRETT, f, [x, 0.0], [1.1, 4.0], [y0, y0 + 0.85]);
                    continue;
                }
                for k in 0..9 {
                    let y = y0 + 0.095 * k as f32;
                    for b in 0..6 {
                        let d = 0.07 * (w01(i * 500 + e * 90 + k * 6 + b, 3) - 0.5);
                        w.quader(BRETT, f, [x - 0.46 + 0.184 * b as f32, d], [0.175, 4.0], [y, y + 0.055]);
                    }
                }
                for z in [-1.4f32, 1.4] {
                    w.quader(LACKIERT, farben::STAHL_DUNKEL, [x, z], [1.12, 0.02], [y0 + 0.82, y0 + 0.825]);
                }
            }
        },
        1 => for i in 0..4u32 {
            let (x, z) = ((i % 2) as f32 * 1.4 - 0.7, (i / 2) as f32 * 1.4 - 0.7);
            let h = 0.13 + 0.25 * (2.0 + (w01(i, 1) * 3.0) as i32 as f32);
            w.quader(BRETT, farben::HOLZ, [x, z], [1.15, 1.05], [0.0, 0.13]);
            w.quader(ZIEGEL, [farben::KAMIN, farben::KAMIN, farben::STEIN][(w01(i, 2) * 3.0) as usize % 3], [x, z], [1.06, 0.98], [0.13, h]);
        },
        _ => for i in 0..4u32 {
            let (x, z) = ((i % 2) as f32 * 1.4 - 0.7, (i / 2) as f32 * 1.4 - 0.7);
            w.quader(BRETT, farben::HOLZ, [x, z], [1.15, 1.05], [0.0, 0.13]);
            if i % 3 == 0 {
                // (a large bag with its loops)
                w.b.dreh(PUTZ, farben::STOFF_HELL, [x, 0.13, z], &[[0.44, 0.0], [0.56, 0.12], [0.58, 0.55], [0.52, 0.90], [0.20, 1.05], [0.10, 1.12]], if fern { 6 } else { 14 });
                for (a, b) in [(-0.35f32, -0.35f32), (0.35, -0.35), (0.35, 0.35), (-0.35, 0.35)] {
                    w.b.stab(GLATT, farben::BLAU, [x + a, 0.95, z + b], [x + 0.5 * a, 1.32, z + 0.5 * b], 0.04);
                }
            } else {
                for e in 0..5 {
                    for (a, b) in [(-0.27f32, -0.24f32), (0.27, -0.24), (-0.27, 0.24), (0.27, 0.24)] {
                        let d = 0.03 * (w01(i * 40 + e, (a * 9.0 + b * 5.0 + 9.0) as u32) - 0.5);
                        w.quader(GLATT, [farben::STEIN_HELL, farben::BEIGE][(i & 1) as usize], [x + a + d, z + b - d], [0.51, 0.45], [0.135 + 0.14 * e as f32, 0.262 + 0.14 * e as f32]);
                    }
                }
            }
        },
    }
    w
}

/// a lying tank on saddles in its pan; a silo on four legs with its ladder
fn tank(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let n = if fern { 10 } else { 24 };
    if v == 0 {
        let (r, l, y) = (1.15f32, 6.0f32, 1.75f32);
        let f = farben::WEISS;
        let c = 0.5 * l;
        w.b.rohr(LACKIERT, f, [0.0, y, -c], [0.0, y, c], [r, r], n);
        for s in [-1.0f32, 1.0] {
            for (a, b, ra, rb) in [(0.0f32, 0.18f32, r, 0.86 * r), (0.18, 0.30, 0.86 * r, 0.5 * r), (0.30, 0.34, 0.5 * r, 0.02)] {
                w.b.rohr(LACKIERT, f, [0.0, y, s * (c + a)], [0.0, y, s * (c + b)], [ra, rb], n);
            }
            w.quader(BETON, farben::BETON, [0.0, s * 0.62 * c], [1.9, 0.4], [-0.3, y - 0.72 * r]);
        }
        for (x, z, b, q) in [(0.0f32, c + 0.9, 3.7f32, 0.18f32), (0.0, -c - 0.9, 3.7, 0.18), (1.76, 0.0, 0.18, l + 1.62), (-1.76, 0.0, 0.18, l + 1.62)] {
            w.quader(BETON, farben::BETON, [x, z], [b, q], [-0.3, 0.62]);
        }
        if !fern {
            for z in [-0.5 * c, 0.0, 0.5 * c] {
                w.b.rohr(VERZINKT, farben::ZINK, [0.0, y, z - 0.03], [0.0, y, z + 0.03], [r + 0.015, r + 0.015], n);
            }
            w.b.rohr(LACKIERT, f, [0.0, y + r - 0.05, 0.4], [0.0, y + r + 0.22, 0.4], [0.32, 0.32], 14);
            w.b.dreh(LACKIERT, farben::STAHL, [0.0, y + r + 0.22, 0.4], &[[0.38, 0.0], [0.38, 0.05], [0.0, 0.07]], 14);
            w.leiter(r + 0.16, 0.4, 0.25 * TAU, [0.0, y + r + 0.3]);
            w.leitung(LACKIERT, farben::GELB, &[[0.0, y - r, c - 0.6], [0.0, 0.35, c - 0.6], [0.0, 0.35, c + 1.6]], 0.05, 8, true);
            w.schild(super::super::stoffe_anlagen::S_VERBOTEN, [r + 0.02, y + 0.1, -1.4], [0.5, 0.5], 0.25 * TAU);
        }
        return w;
    }
    let (r, h0, h1) = (1.25f32, 2.6f32, 8.6f32);
    for (x, z) in [(-0.85f32, -0.85f32), (0.85, -0.85), (0.85, 0.85), (-0.85, 0.85)] {
        w.b.stab(LACKIERT, farben::ZINK, [x, 0.0, z], [x, h0 + 0.4, z], 0.16);
        w.b.stab(LACKIERT, farben::ZINK, [x, 0.3, z], [-x * z.signum() * x.signum(), 2.2, z * x.signum() * z.signum()], 0.06);
    }
    w.fundament(0.0, 0.0, 2.6, 2.6);
    w.walze(LACKIERT, farben::STEIN_HELL, [0.0; 3], &[[0.18, h0 - 1.2], [r, h0 + 0.2], [r, h1], [0.35, h1 + 0.5], [0.0, h1 + 0.5]], n);
    if !fern {
        for y in [h0 + 0.2, 4.6, 6.6, h1] {
            w.walze(VERZINKT, farben::ZINK, [0.0, y, 0.0], &[[r + 0.01, -0.05], [r + 0.04, 0.0], [r + 0.01, 0.05]], n);
        }
        w.leiter(0.0, r + 0.18, 0.0, [0.0, h1 + 0.9]);
        for i in 0..7 {
            let y = 2.6 + 0.9 * i as f32;
            for k in 0..5 {
                let q = |k: i32| { let a = (k as f32 / 5.0 - 0.5) * 0.5 * TAU; [0.36 * sin(a), y, r + 0.18 + 0.68 * (0.2 + 0.8 * cos(a))] };
                w.b.stab(VERZINKT, farben::ZINK, q(k), q(k + 1), 0.03);
            }
        }
        w.leitung(VERZINKT, farben::STAHL_HELL, &[[-r - 0.15, 0.6, 0.0], [-r - 0.15, h1 + 0.8, 0.0], [-0.2, h1 + 0.8, 0.0], [-0.2, h1 + 0.4, 0.0]], 0.055, 8, false);
        let g: Vec<V> = (0..8).map(|i| { let a = i as f32 * TAU / 8.0 + 0.4; [0.95 * r * cos(a), h1 + 0.02, 0.95 * r * sin(a)] }).collect();
        w.gelaender(&g, 1.0, 2.0, true);
    }
    w
}

/// a box to work in: an office with door and windows, two of them with a stair outside; one of sheet for tools
fn buero(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let (b, l, h) = (2.44f32, 6.06f32, 2.7f32);
    let f = [farben::STEIN_HELL, farben::TUER_BLAU, farben::ORANGE][v];
    for e in 0..if v == 1 { 2 } else { 1 } {
        let y = 0.12 + h * e as f32;
        w.quader(if v == 2 { WELLE } else { FALZ }, f, [0.0, 0.0], [b - 0.10, l - 0.10], [y + 0.12, y + h - 0.14]);
        for s in [-1.0f32, 1.0] {
            for q in [-1.0f32, 1.0] {
                w.quader(LACKIERT, farben::STAHL_HELL, [s * (0.5 * b - 0.07), q * (0.5 * l - 0.07)], [0.14, 0.14], [y, y + h]);
            }
        }
        for (y0, y1) in [(y, y + 0.14), (y + h - 0.16, y + h)] {
            w.quader(LACKIERT, farben::STAHL_HELL, [0.0, 0.0], [b, l], [y0, y1]);
        }
        if fern {
            w.quader(GLATT, farben::GLAS, [0.5 * b - 0.02, 0.8], [0.06, 2.6], [y + 1.05, y + 2.1]);
            continue;
        }
        if v == 2 {
            // (doors with their bars)
            let z = 0.5 * l;
            for s in [-1.0f32, 1.0] {
                w.quader(LACKIERT, f, [s * 0.57, z - 0.03], [1.10, 0.06], [y + 0.16, y + h - 0.18]);
                for q in [0.25f32, 0.85] {
                    w.b.rohr(VERZINKT, farben::ZINK, [s * q, y + 0.12, z + 0.03], [s * q, y + h - 0.12, z + 0.03], [0.022, 0.022], 6);
                    w.quader(VERZINKT, farben::ZINK, [s * q, z + 0.05], [0.10, 0.04], [y + 1.1, y + 1.16]);
                }
            }
            continue;
        }
        for (z, breit, tuer) in [(1.75f32, 1.7f32, false), (-0.35, 1.7, false), (-2.1, 0.95, true)] {
            let x = 0.5 * b;
            let (y0, y1) = if tuer { (y + 0.14, y + 2.16) } else { (y + 1.0, y + 2.15) };
            w.quader(LACKIERT, farben::WEISS, [x - 0.03, z], [0.08, breit], [y0, y1]);
            if tuer {
                w.quader(LACKIERT, farben::STAHL, [x + 0.012, z], [0.02, breit - 0.14], [y0 + 0.03, y1 - 0.07]);
                w.quader(GLATT, farben::GLAS, [x + 0.024, z], [0.01, 0.45], [y0 + 1.1, y1 - 0.25]);
                w.b.stab(VERZINKT, farben::STAHL_HELL, [x + 0.06, y0 + 1.0, z - 0.34], [x + 0.06, y0 + 1.0, z - 0.22], 0.03);
            } else {
                for s in [-1.0f32, 1.0] {
                    w.quader(GLATT, farben::GLAS, [x + 0.012, z + s * 0.41], [0.012, 0.72], [y0 + 0.08, y1 - 0.08]);
                }
                w.quader(LACKIERT, farben::GRAU, [x + 0.05, z], [0.13, breit + 0.06], [y1, y1 + 0.17]);
            }
        }
        w.quader(LACKIERT, farben::WEISS, [-0.3, -0.5 * l - 0.18], [0.8, 0.34], [y + 1.5, y + 2.05]);
        w.b.rohr(LACKIERT, farben::STAHL_DUNKEL, [-0.42, y + 1.77, -0.5 * l - 0.36], [-0.42, y + 1.77, -0.5 * l - 0.352], [0.21, 0.21], 14);
    }
    for (x, z) in [(-1.0f32, -2.7f32), (1.0, -2.7), (-1.0, 2.7), (1.0, 2.7)] {
        w.quader(BETON, farben::BETON, [x, z], [0.4, 0.4], [-0.2, 0.12]);
    }
    if !fern && v < 2 {
        w.quader(VERZINKT, farben::ZINK, [0.5 * b + 0.45, -2.1], [0.85, 1.2], [0.10, 0.14]);
    }
    if v == 1 {
        let x = 0.5 * b + 0.55;
        if fern {
            w.quader(VERZINKT, farben::ZINK, [x, -0.3], [1.0, 4.6], [1.4, 1.55]);
        } else {
            w.laufsteg([x, 0.12 + h + 0.12, -2.8], [x, 0.12 + h + 0.12, -1.5], 1.0, true);
            w.treppe(x, 2.0, 0.5 * TAU, 0.9, 0.12 + h + 0.12, 3.5);
            for z in [-2.7f32, -1.6] {
                w.b.stab(VERZINKT, farben::ZINK, [x + 0.45, 0.0, z], [x + 0.45, 0.12 + h, z], 0.08);
            }
        }
    }
    w
}

/// a belt that carries up, on a frame with wheels: 12 m, 20 m; its lower end at the back, its head at the front
fn band(v: usize, fern: bool) -> W {
    let l = t::BAND[v];
    let mut w = W::neu();
    let hoch = 0.33 * l;
    let (a, e) = ([0.0, 0.75, -0.5 * l], [0.0, 0.75 + hoch, 0.5 * l]);
    let q = [1.0, 0.0, 0.0];
    let b = 0.42;
    if fern {
        w.balken_an(LACKIERT, farben::GELB, a, e, q, [-b, b], [-0.3, 0.0]);
        w.b.stab(LACKIERT, farben::GELB, [0.0, 0.0, 0.05 * l], [0.0, 0.75 + 0.6 * hoch, 0.12 * l], 0.4);
        w.quader(LACKIERT, farben::GELB, [0.0, -0.5 * l + 0.5], [1.7, 1.7], [0.3, 1.9]);
        return w;
    }
    // ---- belt, its lower run, side frames of lattice, rollers
    w.balken_an(GLATT, farben::REIFEN, a, e, q, [-b, b], [0.05, 0.07]);
    w.balken_an(GLATT, farben::REIFEN, a, e, q, [-b, b], [-0.24, -0.23]);
    for s in [-1.0f32, 1.0] {
        let x = s * (b + 0.06);
        w.balken_an(LACKIERT, farben::GELB, a, e, q, [x - 0.03, x + 0.03], [-0.08, 0.06]);
        w.balken_an(LACKIERT, farben::GELB, a, e, q, [x - 0.03, x + 0.03], [-0.62, -0.55]);
        let n = (l / 1.1) as usize;
        for i in 0..n {
            let p = |t: f32, y: f32| [x, a[1] + (e[1] - a[1]) * t + y, a[2] + (e[2] - a[2]) * t];
            let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            w.b.stab(LACKIERT, farben::GELB, p(t0, if i % 2 == 0 { -0.58 } else { -0.05 }), p(t1, if i % 2 == 0 { -0.05 } else { -0.58 }), 0.05);
        }
    }
    for i in 0..(l / 0.9) as usize {
        let t = (i as f32 + 0.5) / ((l / 0.9) as usize as f32);
        let (y, z) = (a[1] + (e[1] - a[1]) * t, a[2] + (e[2] - a[2]) * t);
        w.b.rohr(VERZINKT, farben::STAHL, [-b, y - 0.01, z], [b, y - 0.01, z], [0.05, 0.05], 6);
    }
    for p in [a, e] {
        w.b.rohr(LACKIERT, farben::STAHL_DUNKEL, [-b, p[1] - 0.08, p[2]], [b, p[1] - 0.08, p[2]], [0.17, 0.17], 12);
    }
    // (what lies on it)
    w.balken_an(super::super::stoffe_anlagen::KIES, farben::KIES, [0.0, a[1] + 0.02, a[2] + 0.6], [0.0, e[1] + 0.02, e[2]], q, [-0.20, 0.20], [0.05, 0.16]);
    // ---- legs with wheels, the hopper at its foot, the motor at its head
    for s in [-1.0f32, 1.0] {
        w.b.stab(LACKIERT, farben::GELB, [s * 0.95, 0.35, 0.0], [s * 0.45, a[1] + 0.72 * hoch - 0.5, 0.22 * l], 0.12);
        w.b.stab(LACKIERT, farben::GELB, [s * 0.95, 0.35, 0.0], [s * 0.45, a[1] + 0.30 * hoch - 0.4, -0.20 * l], 0.10);
        w.b.rohr(GLATT, farben::REIFEN, [s * 0.95 - 0.11, 0.38, 0.0], [s * 0.95 + 0.11, 0.38, 0.0], [0.38, 0.38], 14);
        w.b.rohr(LACKIERT, farben::STAHL_HELL, [s * 0.95 - 0.115, 0.38, 0.0], [s * 0.95 + 0.115, 0.38, 0.0], [0.20, 0.20], 10);
    }
    w.b.stab(LACKIERT, farben::STAHL_DUNKEL, [-0.95, 0.38, 0.0], [0.95, 0.38, 0.0], 0.10);
    let z = -0.5 * l + 0.45;
    for (p, n) in [([[-0.45f32, 0.85f32, z - 0.5], [0.45, 0.85, z - 0.5], [0.95, 1.95, z - 1.0], [-0.95, 1.95, z - 1.0]], [0.0f32, -0.4, -1.0]), ([[-0.45, 0.85, z + 0.5], [0.45, 0.85, z + 0.5], [0.95, 1.95, z + 0.9], [-0.95, 1.95, z + 0.9]], [0.0, -0.4, 1.0]), ([[-0.45, 0.85, z - 0.5], [-0.45, 0.85, z + 0.5], [-0.95, 1.95, z + 0.9], [-0.95, 1.95, z - 1.0]], [-1.0, -0.4, 0.0]), ([[0.45, 0.85, z - 0.5], [0.45, 0.85, z + 0.5], [0.95, 1.95, z + 0.9], [0.95, 1.95, z - 1.0]], [1.0, -0.4, 0.0])] {
        w.platte_beide(LACKIERT, farben::GELB, &p, n);
    }
    for (x, d) in [(-0.8f32, -0.9f32), (0.8, -0.9), (0.8, 0.8), (-0.8, 0.8)] {
        w.b.stab(LACKIERT, farben::STAHL_DUNKEL, [x, 0.0, z + d], [x, 1.7, z + d], 0.09);
    }
    w.quader(LACKIERT, farben::BLAU, [b + 0.32, 0.5 * l - 0.2], [0.36, 0.5], [e[1] - 0.35, e[1]]);
    w
}

/// a screen: a hopper over a box that shakes, three belts away from it, stairs and a walk round it
fn sieb(fern: bool) -> W {
    let mut w = W::neu();
    let f = farben::TUER_GRUEN;
    let q = |w: &mut W, s, f, m: [f32; 2], g: [f32; 2], y: [f32; 2]| w.quader(s, f, m, g, y);
    for (x, z) in [(-1.6f32, -2.6f32), (1.6, -2.6), (1.6, 2.6), (-1.6, 2.6)] {
        q(&mut w, LACKIERT, farben::ZINK, [x, z], [0.24, 0.24], [0.0, 4.4]);
        w.fundament(x, z, 0.9, 0.9);
    }
    for y in [2.2f32, 4.3] {
        q(&mut w, LACKIERT, farben::ZINK, [-1.6, 0.0], [0.16, 5.0], [y, y + 0.18]);
        q(&mut w, LACKIERT, farben::ZINK, [1.6, 0.0], [0.16, 5.0], [y, y + 0.18]);
    }
    // (the box, aslant; the hopper over its upper end)
    w.balken_an(LACKIERT, f, [0.0, 5.7, -2.4], [0.0, 4.6, 2.6], [1.0, 0.0, 0.0], [-1.2, 1.2], [-0.9, 0.2]);
    for (p, n) in [([[-1.0f32, 6.0f32, -2.4f32], [1.0, 6.0, -2.4], [1.7, 7.5, -3.1], [-1.7, 7.5, -3.1]], [0.0f32, -0.3, -1.0]), ([[-1.0, 6.0, -1.0], [1.0, 6.0, -1.0], [1.7, 7.5, -0.3], [-1.7, 7.5, -0.3]], [0.0, -0.3, 1.0]), ([[-1.0, 6.0, -2.4], [-1.0, 6.0, -1.0], [-1.7, 7.5, -0.3], [-1.7, 7.5, -3.1]], [-1.0, -0.3, 0.0]), ([[1.0, 6.0, -2.4], [1.0, 6.0, -1.0], [1.7, 7.5, -0.3], [1.7, 7.5, -3.1]], [1.0, -0.3, 0.0])] {
        w.platte_beide(LACKIERT, farben::GELB, &p, n);
    }
    // ---- three belts: to the front, to both sides
    for (a, e) in [([0.0f32, 3.0f32, 2.8f32], [0.0f32, 4.0f32, 9.0f32]), ([1.4, 2.4, 0.4], [8.2, 4.3, 0.4]), ([-1.4, 2.4, 0.4], [-8.2, 4.3, 0.4])] {
        let d = einheit(minus(e, a));
        let quer = einheit([d[2], 0.0, -d[0]]);
        w.balken_an(LACKIERT, farben::GELB, a, e, quer, [-0.45, 0.45], [-0.34, 0.0]);
        w.balken_an(GLATT, farben::REIFEN, a, e, quer, [-0.36, 0.36], [0.0, 0.03]);
        let m = |t: f32| [a[0] + (e[0] - a[0]) * t, a[1] + (e[1] - a[1]) * t - 0.3, a[2] + (e[2] - a[2]) * t];
        let p = m(0.72);
        for s in [-1.0f32, 1.0] {
            w.b.stab(LACKIERT, farben::ZINK, [p[0] + quer[0] * s * 0.8, 0.0, p[2] + quer[2] * s * 0.8], [p[0] + quer[0] * s * 0.35, p[1], p[2] + quer[2] * s * 0.35], 0.12);
        }
    }
    if fern {
        return w;
    }
    for s in [-1.0f32, 1.0] {
        for z in [-1.9f32, -0.9, 0.1, 1.1, 2.0] {
            let y = 5.5 - 0.22 * (z + 2.4);
            q(&mut w, LACKIERT, f, [s * 1.24, z], [0.08, 0.10], [y - 0.75, y + 0.1]);
        }
        w.b.rohr(LACKIERT, farben::ROT, [s * 1.2, 5.0, 0.2], [s * 1.45, 5.0, 0.2], [0.42, 0.42], 18);
        w.laufsteg([s * 2.15, 4.5, -2.6], [s * 2.15, 4.5, 2.6], 0.9, true);
    }
    w.laufsteg([-2.6, 4.5, -3.0], [2.6, 4.5, -3.0], 0.8, true);
    w.treppe(2.15, 7.4, 0.5 * TAU, 0.9, 4.5, 4.8);
    w.quader(LACKIERT, farben::STEIN_HELL, [-2.9, -1.2], [0.5, 1.4], [0.1, 2.1]);
    w
}

/// a mast of lamps: 18 m with a ring of six for a yard or a pitch, 10 m with two
fn mast(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let h = [18.0f32, 10.0][v];
    let n = if fern { 6 } else { 12 };
    w.b.rohr(VERZINKT, farben::ZINK, [0.0, -0.2, 0.0], [0.0, h, 0.0], [0.19 + 0.05 * (1 - v) as f32, 0.08], n);
    if !fern {
        w.fundament(0.0, 0.0, 1.2, 1.2);
        w.b.rohr(VERZINKT, farben::ZINK, [0.0, 0.16, 0.0], [0.0, 0.20, 0.0], [0.36, 0.36], 12);
        w.quader(LACKIERT, farben::STAHL, [0.0, 0.21], [0.16, 0.03], [0.7, 1.2]);
    }
    let lampen: &[(f32, f32)] = if v == 0 { &[(-1.35, 0.5), (-0.8, 0.25), (-0.27, 0.05), (0.27, 0.05), (0.8, 0.25), (1.35, 0.5)] } else { &[(-0.55, 0.0), (0.55, 0.0)] };
    w.quader(VERZINKT, farben::ZINK, [0.0, 0.0], [if v == 0 { 3.1 } else { 1.4 }, 0.10], [h - 0.10, h]);
    for (x, _) in lampen {
        // (they look down and forward)
        let p = |a: f32, y: f32, z: f32| { let (s, c) = (0.64f32, 0.77f32); [x + a, h + 0.18 + y * c - z * s, 0.12 + z * c + y * s] };
        let e = [p(-0.22, -0.17, 0.0), p(0.22, -0.17, 0.0), p(0.22, 0.17, 0.0), p(-0.22, 0.17, 0.0)];
        w.b.wand(GLATT, super::Muster::Farbe(farben::LICHT), &e, [0.0, -0.64, 0.77], &[[0.0; 2]; 4]);
        let b = [p(-0.25, -0.20, -0.16), p(0.25, -0.20, -0.16), p(0.25, 0.20, -0.16), p(-0.25, 0.20, -0.16)];
        w.platte(LACKIERT, farben::STAHL, &b, [0.0, 0.64, -0.77]);
        for i in 0..4 {
            let k = (i + 1) % 4;
            let m = p(0.0, 0.0, -0.08);
            let o = [0.5 * (e[i][0] + e[k][0]) - m[0], 0.5 * (e[i][1] + e[k][1]) - m[1], 0.5 * (e[i][2] + e[k][2]) - m[2]];
            w.platte(LACKIERT, farben::STAHL, &[e[i], e[k], b[k], b[i]], o);
        }
    }
    w
}

/// boxes for freight one on the other: two, three high, 2 x 2, two long ones
fn container(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let l = if (3..7).contains(&v) { 12.19f32 } else { 6.06 };
    let (b, h) = (2.44f32, 2.59f32);
    let farbe = [farben::ROST, farben::BLAU, farben::TUER_GRUEN, farben::ORANGE, farben::GRAU, farben::WEINROT, farben::WEISS, farben::TUER_BLAU];
    let breite = if v == 2 { 2 } else { 1 };
    for i in 0..breite {
        let x = (i as f32 - 0.5 * (breite - 1) as f32) * (b + 0.12);
        for e in 0..[2, 3, 2, 2, 2, 1, 2, 2, 1][v] {
            let n = v as u32 * 20 + i as u32 * 7 + e as u32;
            let f = farbe[(w01(n, 1) * 8.0) as usize % 8];
            kasten_iso(&mut w, x, h * e as f32, l, f, w01(n, 2) < 0.5, fern);
        }
    }
    w
}

/// one box: ribbed sides, frame, corners, doors with their bars
fn kasten_iso(w: &mut W, x: f32, y: f32, l: f32, f: Fach, um: bool, fern: bool) {
    let (b, h) = (2.44f32, 2.57f32);
    w.quader(WELLE, f, [x, 0.0], [b - 0.10, l - 0.10], [y + 0.14, y + h - 0.10]);
    if fern {
        w.quader(LACKIERT, f, [x, 0.0], [b, l], [y, y + 0.16]);
        return;
    }
    for s in [-1.0f32, 1.0] {
        for q in [-1.0f32, 1.0] {
            w.quader(LACKIERT, f, [x + s * (0.5 * b - 0.05), q * (0.5 * l - 0.05)], [0.12, 0.12], [y + 0.1, y + h - 0.1]);
            for y in [y, y + h - 0.12] {
                w.quader(LACKIERT, farben::STAHL_DUNKEL, [x + s * (0.5 * b - 0.09), q * (0.5 * l - 0.09)], [0.18, 0.18], [y, y + 0.12]);
            }
        }
        for y in [y + 0.02, y + h - 0.12] {
            w.quader(LACKIERT, f, [x + s * (0.5 * b - 0.04), 0.0], [0.08, l - 0.34], [y, y + 0.11]);
        }
    }
    let z = if um { -1.0f32 } else { 1.0 };
    for s in [-1.0f32, 1.0] {
        w.quader(LACKIERT, f, [x + s * 0.565, z * (0.5 * l - 0.035)], [1.10, 0.05], [y + 0.14, y + h - 0.14]);
        for q in [0.28f32, 0.82] {
            w.b.rohr(VERZINKT, farben::ZINK, [x + s * q, y + 0.10, z * (0.5 * l + 0.015)], [x + s * q, y + h - 0.10, z * (0.5 * l + 0.015)], [0.02, 0.02], 6);
            w.quader(VERZINKT, farben::ZINK, [x + s * (q - 0.1), z * (0.5 * l + 0.03)], [0.34, 0.03], [y + 1.0, y + 1.05]);
        }
    }
    w.quader(LACK, farben::WEISS, [x + 0.62, z * (0.5 * l - 0.004)], [0.5, 0.012], [y + 1.75, y + 2.1]);
}

/// cast iron, for ships' ropes
fn poller() -> W {
    let mut w = W::neu();
    w.b.dreh(LACKIERT, farben::STAHL_DUNKEL, [0.0; 3], &[[0.34, -0.1], [0.34, 0.06], [0.20, 0.10], [0.17, 0.42], [0.30, 0.52], [0.31, 0.62], [0.18, 0.70], [0.0, 0.72]], 16);
    w.b.dreh(LACKIERT, farben::GELB, [0.0, 0.525, 0.0], &[[0.305, 0.0], [0.315, 0.08]], 16);
    w
}

/// a covered belt on trestles: from 3 m at its back up to 16 m at its front, 40 m long
fn bruecke(fern: bool) -> W {
    let l = t::BANDBRUECKE;
    let mut w = W::neu();
    let (a, e) = ([0.0, 2.6, -0.5 * l], [0.0, 15.6, 0.5 * l]);
    let q = [1.0, 0.0, 0.0];
    w.balken_an(WELLE, farben::STAHL_HELL, a, e, q, [-1.35, 1.35], [0.0, 2.3]);
    w.balken_an(LACKIERT, farben::STAHL, a, e, q, [-1.5, 1.5], [2.3, 2.42]);
    w.balken_an(LACKIERT, farben::ZINK, a, e, q, [-1.4, 1.4], [-0.35, 0.0]);
    let an = |t: f32| [0.0, a[1] + (e[1] - a[1]) * t, a[2] + (e[2] - a[2]) * t];
    for t in [0.18f32, 0.50, 0.82] {
        let p = an(t);
        for s in [-1.0f32, 1.0] {
            if fern { w.b.stab(LACKIERT, farben::ZINK, [s * 1.9, 0.0, p[2]], [s * 1.2, p[1] - 0.3, p[2]], 0.4) } else {
                w.gitter(LACKIERT, farben::ZINK, [s * 2.2, 0.1, p[2]], [s * 1.2, p[1] - 0.35, p[2]], [0.8, 0.5], ((p[1] / 1.4) as usize).max(2), 0.09);
                w.fundament(s * 2.2, p[2], 1.5, 1.5);
            }
        }
    }
    if !fern {
        for i in 0..(l / 4.0) as usize {
            let p = an((i as f32 + 0.5) / (l / 4.0));
            for s in [-1.0f32, 1.0] {
                w.quader(GLATT, farben::GLAS, [s * 1.36, p[2]], [0.03, 1.3], [p[1] + 1.15, p[1] + 1.75]);
            }
        }
        w.quader(LACKIERT, farben::BLAU, [0.0, 0.5 * l + 0.4], [2.2, 1.2], [15.2, 17.4]);
    }
    w
}

/// a gardener's tables: pots in rows; small trees in tubs; perennials
fn pflanzen(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let blatt = |w: &mut W, m: [f32; 2], g: [f32; 2], y: [f32; 2], schief: f32| {
        let (a, c) = (0.5 * g[0], 0.5 * g[1]);
        let q = 1.0 / 1.1;
        let o = schief;
        for (n, p, breit) in [([0.0f32, 0.3, 1.0], [[-a, y[0], c], [a, y[0], c], [a * o, y[1], c * o], [-a * o, y[1], c * o]], g[0]), ([0.0, 0.3, -1.0], [[-a, y[0], -c], [a, y[0], -c], [a * o, y[1], -c * o], [-a * o, y[1], -c * o]], g[0]), ([1.0, 0.3, 0.0], [[a, y[0], -c], [a, y[0], c], [a * o, y[1], c * o], [a * o, y[1], -c * o]], g[1]), ([-1.0, 0.3, 0.0], [[-a, y[0], -c], [-a, y[0], c], [-a * o, y[1], c * o], [-a * o, y[1], -c * o]], g[1])] {
            w.b.flaeche(LAUBWERK, &p.map(|p| [p[0] + m[0], p[1], p[2] + m[1]]), einheit(n), &[[m[0], m[1]], [m[0] + breit * q, m[1]], [m[0] + breit * q, m[1] + (y[1] - y[0]) * q], [m[0], m[1] + (y[1] - y[0]) * q]]);
        }
        w.b.flaeche(LAUBWERK, &[[m[0] - a * o, y[1], m[1] - c * o], [m[0] + a * o, y[1], m[1] - c * o], [m[0] + a * o, y[1], m[1] + c * o], [m[0] - a * o, y[1], m[1] + c * o]], [0.0, 1.0, 0.0], &[[0.0, 0.0], [g[0] * q, 0.0], [g[0] * q, g[1] * q], [0.0, g[1] * q]]);
    };
    const BLUETEN: [Fach; 6] = [farben::ROT, farben::GELB, farben::WEISS, farben::ORANGE, farben::WEINROT, farben::TUER_BLAU];
    if v == 1 {
        for i in 0..10u32 {
            let (x, z) = ((i % 2) as f32 * 1.3 - 0.65, (i / 2) as f32 * 1.2 - 2.4);
            w.b.dreh(LACKIERT, farben::KAMIN, [x, 0.0, z], &[[0.20, 0.0], [0.27, 0.36], [0.24, 0.36], [0.23, 0.32], [0.0, 0.32]], if fern { 6 } else { 10 });
            let h = 1.0 + 0.9 * w01(i, 1);
            w.b.rohr(GLATT, farben::HOLZ, [x, 0.3, z], [x, 0.6 * h, z], [0.02, 0.02], 5);
            blatt(&mut w, [x, z], [0.62, 0.62], [0.42 * h, 1.1 * h], 0.45);
        }
        return w;
    }
    let hoch = [0.78f32, 0.0, 0.0][v];
    if v == 0 {
        w.quader(VERZINKT, farben::ZINK, [0.0, 0.0], [1.6, 6.0], [0.72, 0.80]);
        for z in [-2.7f32, -0.9, 0.9, 2.7] {
            for x in [-0.7f32, 0.7] {
                w.quader(VERZINKT, farben::ZINK, [x, z], [0.06, 0.06], [0.0, 0.72]);
            }
        }
    } else {
        w.quader(BRETT, farben::HOLZ_GRAU, [0.0, 0.0], [1.7, 6.1], [-0.1, 0.16]);
        w.ebene(ERDE, JE_HAUFEN, &[[-0.8, 0.165, -3.0], [0.8, 0.165, -3.0], [0.8, 0.165, 3.0], [-0.8, 0.165, 3.0]]);
    }
    let (nx, nz) = if fern { (1, 3) } else { (5, 18) };
    for i in 0..nx {
        for k in 0..nz {
            let n = (i * 40 + k) as u32 + v as u32 * 900;
            let (x, z) = ((i as f32 + 0.5) / nx as f32 * 1.5 - 0.75, (k as f32 + 0.5) / nz as f32 * 5.8 - 2.9);
            if fern {
                blatt(&mut w, [x, z], [1.4, 1.9], [hoch + 0.02, hoch + 0.34], 0.9);
                w.quader(GLATT, BLUETEN[(w01(n, 1) * 6.0) as usize % 6], [x, z], [1.1, 1.3], [hoch + 0.34, hoch + 0.37]);
                continue;
            }
            let h = 0.16 + 0.16 * w01(n / 3, 2);
            if v == 0 {
                w.b.dreh(GLATT, farben::KAMIN, [x, hoch + 0.02, z], &[[0.055, 0.0], [0.075, 0.11]], 6);
            }
            let y = hoch + if v == 0 { 0.12 } else { 0.14 };
            blatt(&mut w, [x, z], [0.24, 0.26], [y, y + h], 0.7);
            let f = BLUETEN[(w01((k / 4) as u32 + v as u32 * 7, 3) * 6.0) as usize % 6];
            if w01(n, 4) < 0.75 {
                for d in 0..3u32 {
                    let (a, b) = ((w01(n, 5 + d) - 0.5) * 0.18, (w01(n, 8 + d) - 0.5) * 0.18);
                    w.b.dreh(GLATT, f, [x + a, y + h - 0.02, z + b], &[[0.02, 0.0], [0.05, 0.03], [0.0, 0.05]], 5);
                }
            }
        }
    }
    w
}

/// a tunnel of film over hoops, 15 m long; its front stands open
fn tunnel(fern: bool) -> W {
    let [b, l] = t::TUNNEL;
    let mut w = W::neu();
    let (r, c) = (0.5 * b, 0.5 * l);
    let n = if fern { 8 } else { 16 };
    let e = |i: usize, r: f32| { let a = 0.5 * TAU * i as f32 / n as f32; [r * cos(a), 0.86 * r * sin(a)] };
    let felder = if fern { 1 } else { 10 };
    for k in 0..felder {
        let (z0, z1) = (-c + l * k as f32 / felder as f32, -c + l * (k + 1) as f32 / felder as f32);
        for i in 0..n {
            let (p, q) = (e(i, r), e(i + 1, r));
            let a = 0.5 * TAU * (i as f32 + 0.5) / n as f32;
            // (the film sags a little between two hoops)
            w.platte(LACK, farben::GLAS_HELL, &[[p[0], p[1], z0], [p[0], p[1], z1], [q[0], q[1], z1], [q[0], q[1], z0]], [cos(a), sin(a), 0.0]);
            if !fern {
                let (p, q) = (e(i, r + 0.02), e(i + 1, r + 0.02));
                w.b.stab(VERZINKT, farben::ZINK, [p[0], p[1], z0], [q[0], q[1], z0], 0.045);
            }
        }
    }
    let giebel = |w: &mut W, z: f32, s: f32, f: Fach| {
        let p: Vec<V> = (0..=n).map(|i| { let q = e(i, r); [q[0], q[1], z] }).collect();
        for i in (0..n).step_by(4) {
            let mut v = alloc::vec![[0.0, 0.0, z]];
            v.extend_from_slice(&p[i..=(i + 4).min(n)]);
            w.platte(LACK, f, &v, [0.0, 0.0, s]);
        }
    };
    giebel(&mut w, -c, -1.0, farben::GLAS_HELL);
    giebel(&mut w, c, 1.0, farben::GLAS_HELL);
    w.quader(LACKIERT, farben::ZINK, [0.0, c + 0.02], [2.2, 0.04], [0.0, 2.2]);
    w.quader(GLATT, farben::HECKE, [0.0, c + 0.035], [2.0, 0.03], [0.02, 2.1]);
    if !fern {
        w.b.stab(LACKIERT, farben::ZINK, [0.0, 0.0, c + 0.06], [0.0, 2.2, c + 0.06], 0.06);
    }
    w
}

/// a tower to practise on: a frame of concrete with openings on four floors, a ladder, a balcony
fn uebung(fern: bool) -> W {
    let mut w = W::neu();
    let (b, h) = (4.4f32, 3.0f32);
    for e in 0..4 {
        let y = h * e as f32;
        w.quader(BETON, farben::BETON, [0.0, 0.0], [b + 0.2, b + 0.2], [y + h - 0.22, y + h]);
        for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            w.quader(BETON, farben::BETON, [x * (0.5 * b - 0.2), z * (0.5 * b - 0.2)], [0.4, 0.4], [y - if e == 0 { 0.5 } else { 0.0 }, y + h - 0.2]);
        }
        // (walls with an opening on two sides, closed ones on the others)
        w.quader(BRETT, farben::HOLZ, [0.0, -0.5 * b + 0.12], [b - 0.8, 0.14], [y, y + h - 0.22]);
        for s in [-1.0f32, 1.0] {
            w.quader(BRETT, farben::HOLZ, [s * 1.35, 0.5 * b - 0.12], [1.0, 0.14], [y, y + h - 0.22]);
        }
        w.quader(BRETT, farben::HOLZ, [0.0, 0.5 * b - 0.12], [1.7, 0.14], [y, y + 0.9]);
        w.quader(GLATT, farben::SCHWARZ, [0.0, 0.5 * b - 0.5], [1.7, 0.02], [y + 0.9, y + 2.3]);
    }
    if !fern {
        w.leiter(-0.5 * b - 0.12, 0.4, -0.25 * TAU, [0.0, 4.0 * h + 0.6]);
        let m = 0.5 * b;
        w.gelaender(&[[-m, 4.0 * h, -m], [m, 4.0 * h, -m], [m, 4.0 * h, m], [-m, 4.0 * h, m]], 1.1, 1.5, true);
        w.laufsteg([0.5 * b, 2.0 * h, 0.0], [0.5 * b + 1.4, 2.0 * h, 0.0], 1.8, true);
    }
    w
}

/// a machine that cools: a box of louvres, two fans on it
fn kuehler(fern: bool) -> W {
    let mut w = W::neu();
    w.quader(BETON, farben::BETON, [0.0, 0.0], [2.6, 4.6], [-0.3, 0.12]);
    w.quader(LACKIERT, farben::STAHL_HELL, [0.0, 0.0], [2.1, 4.1], [0.3, 2.2]);
    for (x, z) in [(-0.9f32, -1.9f32), (0.9, -1.9), (0.9, 1.9), (-0.9, 1.9)] {
        w.quader(LACKIERT, farben::ZINK, [x, z], [0.14, 0.14], [0.12, 0.3]);
    }
    for z in [-1.0f32, 1.0] {
        w.b.rohr(LACKIERT, farben::STAHL_DUNKEL, [0.0, 2.2, z], [0.0, 2.45, z], [0.8, 0.8], if fern { 8 } else { 20 });
        w.b.dreh(LACKIERT, farben::SCHWARZ, [0.0, 2.38, z], &[[0.78, 0.0], [0.0, 0.0]], if fern { 8 } else { 20 });
    }
    if !fern {
        for s in [-1.0f32, 1.0] {
            for i in 0..11 {
                let y = 0.5 + 0.145 * i as f32;
                w.quader(LACKIERT, farben::STAHL, [s * 1.06, 0.0], [0.05, 3.8], [y, y + 0.09]);
            }
        }
        w.leitung(VERZINKT, farben::STAHL_HELL, &[[0.4, 0.7, 2.05], [0.4, 0.7, 2.7], [0.4, -0.2, 2.7]], 0.09, 8, true);
        w.leitung(VERZINKT, farben::STAHL_HELL, &[[-0.4, 0.7, 2.05], [-0.4, 0.7, 2.7], [-0.4, -0.2, 2.7]], 0.09, 8, true);
    }
    w
}
