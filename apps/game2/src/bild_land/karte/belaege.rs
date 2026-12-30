// bild_land/karte/belaege -- what lies on a paved or trodden ground besides its own colour: the lanes it was laid in, patches where a pipe was mended,
// cracks, slabs each a little other than the next, wheel tracks, oil, gullies, weeds along its edge; a pond's bank and its depth.  No yard is one tone from
// any height: what is broader than a texel is painted, what is finer keeps its mean

use landstrich::noise::{floor_i, grad, hash2, smooth, unit};
use landstrich::typen::Grund;

use super::malen::{S_ERDE, S_KIES, S_WIESE};
use super::pinsel::{lin, linien, misch, Farbe, Was, P};
use crate::bild_land::grund::*;

/// a texel of a ground: along its longest side and across (m), the waves there, m a texel, how far from the ground's edge
#[derive(Clone, Copy)]
pub struct Stelle {
    pub s: f32,
    pub t: f32,
    pub welt: P,
    pub r3: f32,
    pub r8: f32,
    pub r31: f32,
    pub korn: f32,
    pub je: f32,
    pub rand: f32,
}

/// so far from its edge a ground still shows it
pub const RAND_BIS: f32 = 6.5;

/// is there more on it than its colour
pub fn hat(g: Grund) -> bool {
    use Grund as G;
    matches!(g, G::Asphalt | G::Parkplatz | G::Exerzierplatz | G::Beton | G::Ladezone | G::Vorfeld | G::Pflaster | G::Verbund | G::Platten | G::Badplatten | G::Hof | G::Lagerplatz | G::Kies | G::Becken | G::Klaerbecken | G::Abraum)
}

fn zufall(x: i32, y: i32, salz: u32) -> f32 {
    unit(hash2(x, y, salz), 0)
}

/// mended places: rectangles of one tone in a loose grid (how much darker or lighter: -1..1; 0 where none is)
fn flicken(q: &Stelle, weit: P, anteil: f32, salz: u32) -> f32 {
    let (x, y) = (q.s / weit.0, q.t / weit.1);
    let (i, k) = (floor_i(x), floor_i(y));
    if q.je > 5.0 || zufall(i, k, salz) > anteil {
        return 0.0;
    }
    let (fx, fy) = (x - i as f32, y - k as f32);
    let (a, b) = (0.06 + 0.4 * zufall(i, k, salz ^ 0x11), 0.06 + 0.4 * zufall(i, k, salz ^ 0x22));
    let (l, h) = (0.25 + 0.55 * zufall(i, k, salz ^ 0x33), 0.2 + 0.5 * zufall(i, k, salz ^ 0x44));
    if fx > a && fx < (a + l).min(0.97) && fy > b && fy < (b + h).min(0.97) { if zufall(i, k, salz ^ 0x55) < 0.68 { -1.0 } else { 0.7 } } else { 0.0 }
}

/// lines where a wave of `weit` m crosses naught: cracks
fn risse(p: P, weit: f32, breit: f32, je: f32, salz: u32) -> f32 {
    let d = grad(p.0 / weit, p.1 / weit, salz).abs() * weit * 0.62;
    let b = breit.max(0.5 * je);
    (1.0 - d / b).clamp(0.0, 1.0) * (breit / b)
}

/// the ground there: its colour, how bright, what it is of, how wet
pub fn an(art: Grund, q: &Stelle, c: &mut Farbe, g: &mut f32, was: &mut Was, nass: &mut f32) {
    use Grund as G;
    let je = q.je;
    let gras = lin([0.36, 0.42, 0.22]);
    match art {
        G::Asphalt | G::Parkplatz | G::Exerzierplatz => {
            // ---- laid in lanes of 4 m; mended; cracked, the longer cracks closed with tar; grey dust where nobody drives
            let bahn = zufall(floor_i(q.t / 4.2), 7, 0xA51);
            *g *= 1.0 + 0.07 * (bahn - 0.5) - 0.16 * linien(q.t, 4.2, 0.07, je);
            let f = flicken(q, (13.0, 8.4), 0.30, 0xA52) + 0.7 * flicken(q, (31.0, 4.2), 0.16, 0xA53);
            *g *= 1.0 + 0.15 * f.clamp(-1.0, 1.0);
            let r = risse(q.welt, 11.0, 0.045, je, 0xA54).max(0.8 * risse(q.welt, 4.3, 0.022, je, 0xA55) * smooth(0.05, 0.4, q.r8));
            *g *= 1.0 - 0.55 * r;
            if art == G::Parkplatz {
                // (oil where the engines stand)
                *g *= 1.0 - 0.22 * smooth(0.25, 0.6, q.r3 + 0.4 * q.korn);
            }
            *c = misch(*c, lin([0.60, 0.575, 0.525]), 0.20 * smooth(0.05, 0.6, q.r8 + 0.5 * q.r31));
            *g *= 1.0 - 0.16 * linien(q.t + 9.0, 25.2, 0.32, je);
        }
        G::Beton | G::Ladezone | G::Vorfeld => {
            // ---- slabs of 5 m, each poured on another day; joints with weeds; rust, tyres
            let platte = zufall(floor_i(q.s / 5.0), floor_i(q.t / 5.0), 0xA61);
            *g *= 1.0 + 0.17 * (platte - 0.5);
            let fuge = linien(q.s, 5.0, 0.05, je).max(linien(q.t, 5.0, 0.05, je));
            *g *= 1.0 - 0.38 * fuge;
            if fuge > 0.5 && q.r3 > 0.12 {
                *c = misch(*c, gras, 0.6);
            }
            *g *= 1.0 + 0.14 * flicken(q, (15.0, 10.0), 0.20, 0xA62) - 0.5 * risse(q.welt, 14.0, 0.03, je, 0xA63);
            let reifen = linien(q.t + 1.6 * q.r31 + 0.3 * q.r8, 5.0, 0.55, je) * smooth(-0.1, 0.45, q.r31 + 0.5 * q.r8);
            *g *= 1.0 - 0.17 * reifen - 0.16 * smooth(0.30, 0.65, q.r3 + 0.3 * q.r8);
            *c = misch(*c, lin([0.52, 0.44, 0.35]), 0.22 * smooth(0.2, 0.7, q.r8 - 0.4 * q.r31));
        }
        G::Verbund | G::Platten | G::Badplatten | G::Pflaster => {
            // ---- fields between rows of a darker stone, some laid anew; the gutter
            let (a, b) = match art { G::Verbund => (9.0f32, 6.0f32), G::Badplatten => (4.0, 4.0), G::Platten => (6.0, 6.0), _ => (12.0, 7.5) };
            let feld = zufall(floor_i(q.s / a), floor_i(q.t / b), 0xA71);
            *g *= 1.0 + 0.11 * (feld - 0.5);
            let reihe = linien(q.s, a, 0.24, je).max(linien(q.t, b, 0.24, je));
            *g *= 1.0 - match art { G::Badplatten => 0.10, G::Pflaster => 0.13, _ => 0.19 } * reihe;
            *c = match art {
                G::Verbund => misch(*c, if zufall(floor_i(q.s / 45.0), floor_i(q.t / 30.0), 0xA72) < 0.4 { lin([0.56, 0.44, 0.38]) } else { lin([0.56, 0.55, 0.53]) }, 0.45),
                G::Badplatten => misch(*c, lin([0.78, 0.73, 0.64]), 0.55),
                _ => *c,
            };
            *g *= 1.0 + 0.10 * flicken(q, (17.0, 11.0), 0.22, 0xA73);
            if art != G::Badplatten && je < 1.0 && q.r3 > 0.36 && q.korn > 0.0 {
                *c = misch(*c, gras, 0.35);
            }
        }
        G::Hof | G::Lagerplatz | G::Kies => {
            // ---- where wheels go: ruts in long bends, puddles in the deepest, stones washed out beside them
            let v = q.t + 3.4 * q.r31 + 0.9 * q.r8;
            let spur = linien(v - 0.9, 8.5, 0.55, je).max(linien(v + 0.9, 8.5, 0.55, je)) * smooth(-0.35, 0.25, q.r31 + 0.6 * q.r8);
            let tief = if art == G::Kies { 0.05 } else { 0.24 };
            *g *= 1.0 - tief * spur;
            *c = misch(*c, lin([0.60, 0.565, 0.50]), 0.38 * smooth(0.0, 0.5, -q.r8 + 0.5 * q.r3));
            if art != G::Kies && smooth(0.0, 0.5, -q.r8 + 0.5 * q.r3) > 0.6 && was.stoff == S_ERDE {
                was.stoff = S_KIES;
            }
            if art == G::Lagerplatz {
                *g *= 1.0 - 0.18 * smooth(0.25, 0.7, q.r31 - 0.3 * q.r3);
            }
            if spur > 0.6 && q.r8 < -0.36 && art != G::Kies {
                *nass = 0.75;
                *g *= 0.72;
            }
        }
        G::Becken => {
            *nass = if je > 1.0 { 0.35 } else { 0.8 };
            *g *= 1.0 + 0.06 * q.r3;
        }
        G::Klaerbecken => {
            *c = misch(lin([0.30, 0.31, 0.205]), lin([0.44, 0.40, 0.29]), smooth(-0.2, 0.5, q.r8 + 0.6 * q.r3));
            *nass = 0.25;
        }
        G::Abraum => {
            // ---- gullies the rain has cut, coarse and fine as it was tipped
            *g *= 1.0 + 0.16 * q.r8 + 0.12 * q.r3;
            *c = misch(*c, lin([0.30, 0.255, 0.225]), 0.5 * smooth(0.0, 0.5, q.r31 + 0.4 * q.r3));
        }
        _ => {}
    }
    // ---- its edge: sand and leaves blown there, weeds in the last joint
    if !matches!(art, G::Becken | G::Klaerbecken | G::Abraum | G::Parkplatz | G::Ladezone | G::Badplatten) && je < 1.3 {
        let d = q.rand - 0.22 * q.r3 - 0.16 * q.korn;
        let k = (1.0 - d / 0.55).clamp(0.0, 1.0) * smooth(-0.35, 0.2, q.r8 + 0.5 * q.r3);
        *c = misch(*c, if q.r3 > 0.0 { gras } else { lin([0.42, 0.37, 0.28]) }, 0.75 * k);
        if k > 0.45 && q.r3 > 0.05 {
            *was = Was { stoff: S_WIESE, kraut: W_RAIN, dicht: 110, reihe: was.reihe };
        }
    }
}
