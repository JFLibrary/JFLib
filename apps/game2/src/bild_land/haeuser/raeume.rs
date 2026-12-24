// bild_land/haeuser/raeume -- what one sees through a window: what hangs behind the pane, what stands in the room, what the wall behind it looks like.  All
// painted here into a sheet of 8 x 8 tiles (render3d's Rooms says which row is what); the room itself, its light and its depth are the shader's.
// Nobody is in: no figures, no writing.
//
//   raum       which kind of room lies behind a window of a building
//   blatt      the sheet

use landstrich::typen::Hausart;

use super::pinsel::{mal, misch, Blatt, F3};

/// render3d's Rooms::code: the kinds
pub const WOHNEN: u8 = 0;
pub const KUECHE: u8 = 1;
pub const TREPPE: u8 = 2;
pub const BUERO: u8 = 3;
pub const KLASSE: u8 = 4;
pub const HALLE: u8 = 5;
/// (six kinds of shops from here on)
pub const LADEN: u8 = 6;
pub const KIRCHE: u8 = 14;
pub const LEER: u8 = 15;

/// what a building's rooms are; `w`: 0 .. 1 of the window's own
pub fn raum(h: Hausart, w: f32) -> u8 {
    use Hausart as H;
    match h {
        H::Buero | H::Rathaus | H::Bank | H::Post | H::Polizei | H::Bahnhof | H::Krankenhaus | H::Feuerwehr => if w < 0.12 { TREPPE } else { BUERO },
        H::Schule | H::Universitaet | H::Museum | H::Theater => if w < 0.15 { TREPPE } else if w < 0.75 { KLASSE } else { BUERO },
        H::Kirche | H::Kapelle => KIRCHE,
        H::Halle | H::Lager | H::Fabrik | H::Kraftwerk | H::Werkstatt | H::Gueterhalle | H::Lokschuppen | H::Fahrzeughalle | H::Markthalle | H::Sporthalle | H::Schwimmbad | H::Supermarkt | H::Kaufhaus => HALLE,
        H::Scheune | H::Stall | H::Schuppen | H::Garage | H::Silo | H::Saegewerk | H::Umspannwerk | H::Burg | H::Stadttor | H::Mauerturm | H::Munitionsbunker | H::Wassermuehle | H::Hafenspeicher | H::Ruine => LEER,
        _ => if w < 0.70 { WOHNEN } else if w < 0.92 { KUECHE } else { LEER },
    }
}

const HOLZ: F3 = [0.42, 0.28, 0.17];
const DUNKEL: F3 = [0.26, 0.17, 0.11];
const BIRKE: F3 = [0.68, 0.55, 0.38];
const CREME: F3 = [0.86, 0.82, 0.72];
const LEINEN: F3 = [0.92, 0.91, 0.87];
const LAUB: F3 = [0.24, 0.40, 0.17];
const TON: F3 = [0.62, 0.34, 0.23];
const EISEN: F3 = [0.20, 0.21, 0.22];

fn w(samen: u32, k: u32) -> f32 {
    super::form::wuerfel(samen, k)
}

/// a colour of many
fn bunt(samen: u32, k: u32) -> F3 {
    const B: [F3; 10] = [[0.60, 0.20, 0.16], [0.22, 0.34, 0.50], [0.74, 0.60, 0.26], [0.28, 0.42, 0.28], [0.80, 0.76, 0.66], [0.46, 0.26, 0.36], [0.30, 0.30, 0.33], [0.72, 0.44, 0.24], [0.42, 0.50, 0.52], [0.86, 0.84, 0.80]];
    B[(w(samen, k) * 10.0) as usize % 10]
}

/// cloth that hangs in folds: `je` folds over the tile's breadth, gathered at x0 .. x1
fn stoff(b: &mut Blatt, k: [f32; 4], c: F3, je: f32, deckt: f32, saum: impl Fn(f32) -> f32) {
    let [x0, y0, x1, y1] = k;
    b.flaeche(k, |x, y| (x0 - x).max(x - x1).max(saum(x).max(y0) - y).max(y - y1), move |x, y| { let f = physics::math::sin((x * je * 6.283 + 0.6 * physics::math::sin(y as f64 * 5.0) as f32) as f64) as f32; mal(c, 0.86 + 0.14 * f + 0.05 * y) }, deckt);
}

fn topf(b: &mut Blatt, x: f32, y: f32, g: f32, samen: u32, bluete: Option<F3>) {
    b.busch(x, y + 1.9 * g, 1.3 * g, 26, LAUB, samen);
    if let Some(c) = bluete {
        for i in 0..7 {
            b.e(x + (w(samen, 90 + i) - 0.5) * 2.0 * g, y + (1.5 + 1.4 * w(samen, 100 + i)) * g, 0.20 * g, 0.20 * g, c);
        }
    }
    b.flaeche([x - 0.6 * g, y, x + 0.6 * g, y + 0.9 * g], |u, v| ((u - x).abs() - g * (0.38 + 0.2 * (v - y) / g)).max(y - v).max(v - y - 0.9 * g), |u, _| mal(TON, 1.1 - 0.5 * (u - x + 0.5 * g) / g), 1.0);
}

fn rahmenbild(b: &mut Blatt, [x0, y0, x1, y1]: [f32; 4], samen: u32) {
    b.r([x0, y0, x1, y1], if w(samen, 1) < 0.5 { DUNKEL } else { [0.66, 0.54, 0.30] });
    let d = 0.014;
    b.r([x0 + d, y0 + d, x1 - d, y1 - d], CREME);
    // (hills under a sky, or a still life of two shapes)
    let (h, l) = (y1 - y0, x1 - x0);
    b.r([x0 + 2.0 * d, y0 + 2.0 * d, x1 - 2.0 * d, y1 - 2.0 * d], misch([0.58, 0.68, 0.76], [0.80, 0.68, 0.50], w(samen, 2)));
    b.r([x0 + 2.0 * d, y0 + 2.0 * d, x1 - 2.0 * d, y0 + (0.35 + 0.2 * w(samen, 3)) * h], misch([0.30, 0.42, 0.24], [0.46, 0.34, 0.24], w(samen, 4)));
    b.e(x0 + (0.3 + 0.4 * w(samen, 5)) * l, y0 + 0.5 * h, 0.13 * l, 0.16 * h, bunt(samen, 6));
}

/// books side by side on a board
fn buecher(b: &mut Blatt, x0: f32, x1: f32, y: f32, hoch: f32, samen: u32) {
    let mut x = x0;
    let mut i = 0;
    while x < x1 - 0.012 {
        let d = 0.010 + 0.016 * w(samen, 3 * i);
        if w(samen, 3 * i + 1) < 0.92 {
            b.r([x, y, (x + d - 0.002).min(x1), y + hoch * (0.62 + 0.36 * w(samen, 3 * i + 2))], mal(bunt(samen, 300 + i), 0.85));
        }
        x += d;
        i += 1;
    }
}

fn regal(b: &mut Blatt, [x0, y0, x1, y1]: [f32; 4], faecher: usize, c: F3, mut inhalt: impl FnMut(&mut Blatt, [f32; 4], u32)) {
    b.r([x0, y0, x1, y1], mal(c, 0.55));
    let je = (y1 - y0 - 0.02) / faecher as f32;
    for i in 0..faecher {
        let y = y0 + 0.02 + je * i as f32;
        inhalt(b, [x0 + 0.014, y, x1 - 0.014, y + je - 0.016], i as u32);
        b.r([x0, y - 0.014, x1, y], c);
    }
    b.r([x0, y1 - 0.016, x1, y1], c);
    b.r([x0, y0, x0 + 0.014, y1], c);
    b.r([x1 - 0.014, y0, x1, y1], c);
}

fn tuer(b: &mut Blatt, x: f32, c: F3) {
    b.r([x - 0.015, 0.0, x + 0.255, 0.735], mal(c, 0.90));
    b.r([x, 0.0, x + 0.24, 0.72], c);
    for (a, e) in [(0.06, 0.28), (0.34, 0.66)] {
        b.rahmen([x + 0.04, a, x + 0.20, e], 0.008, mal(c, 0.78));
    }
    b.e(x + 0.215, 0.36, 0.010, 0.010, [0.66, 0.54, 0.28]);
}

fn stuhl(b: &mut Blatt, x: f32, s: f32, c: F3) {
    // (seen from the side, its back to the outside)
    b.l([x, 0.0], [x, 0.34], 0.016, c);
    b.l([x + 0.13 * s, 0.0], [x + 0.13 * s, 0.17], 0.016, c);
    b.r([(x - 0.01).min(x + 0.14 * s), 0.16, (x + 0.01).max(x + 0.14 * s), 0.185], mal(c, 1.1));
    b.l([x, 0.30], [x + 0.004, 0.34], 0.03, c);
}

fn haengelampe(b: &mut Blatt, x: f32, y: f32, r: f32, c: F3) {
    b.l([x, y + 0.5 * r], [x, 1.0], 0.005, EISEN);
    b.flaeche([x - r, y - 0.4 * r, x + r, y + 0.6 * r], |u, v| ((u - x).abs() - r * (1.0 - (v - y + 0.4 * r) / r * 0.8)).max(y - 0.4 * r - v).max(v - y - 0.6 * r), |_, v| mal(c, 0.8 + 0.4 * (y + 0.6 * r - v) / r), 1.0);
}

/// the sheet, n texels a side
pub fn blatt(n: usize) -> Blatt {
    let mut b = Blatt::neu(n);
    for r in 0..7 {
        for s in 0..8 {
            b.feld(s, r, 8);
            match r {
                0 => vorhang(&mut b, s),
                1 => wohnwand(&mut b, s),
                2 => andere_wand(&mut b, s),
                3 => moebel(&mut b, s),
                4 => ladenwand(&mut b, s),
                5 => auslage(&mut b, s),
                _ => andere_moebel(&mut b, s),
            }
        }
    }
    b
}

/// the tiles of what hangs behind panes alone, for the storeys' pictures
pub fn vorhaenge(n: usize) -> Blatt {
    let mut b = Blatt::neu(n);
    for s in 0..8 {
        b.feld(s, 0, 8);
        vorhang(&mut b, s);
    }
    b
}

/// what hangs right behind the pane, what stands on the sill (the tile is the window)
fn vorhang(b: &mut Blatt, s: usize) {
    match s {
        0 => {
            topf(b, 0.26, 0.02, 0.10, 11, Some([0.72, 0.22, 0.26]));
            topf(b, 0.70, 0.02, 0.085, 12, None);
        }
        1 => {
            for (a, e) in [(0.0, 0.24), (0.76, 1.0)] {
                stoff(b, [a, 0.02, e, 1.0], [0.80, 0.72, 0.56], 18.0, 1.0, |_| 0.0);
            }
        }
        2 => {
            stoff(b, [0.0, 0.0, 1.0, 1.0], LEINEN, 26.0, 0.50, |_| 0.0);
            for (a, e) in [(0.0, 0.19), (0.81, 1.0)] {
                stoff(b, [a, 0.0, e, 1.0], [0.52, 0.30, 0.24], 20.0, 1.0, |_| 0.0);
            }
            stoff(b, [0.0, 0.84, 1.0, 1.0], [0.52, 0.30, 0.24], 24.0, 1.0, |x| 0.86 + 0.03 * physics::math::sin(x as f64 * 25.0).abs() as f32);
        }
        3 => {
            b.l([0.0, 0.52], [1.0, 0.52], 0.012, [0.62, 0.50, 0.28]);
            stoff(b, [0.0, 0.0, 1.0, 0.52], LEINEN, 22.0, 0.86, |x| 0.05 + 0.025 * physics::math::sin(x as f64 * 60.0).abs() as f32);
            stoff(b, [0.0, 0.86, 1.0, 1.0], LEINEN, 22.0, 0.90, |x| 0.89 - 0.03 * physics::math::sin(x as f64 * 60.0).abs() as f32);
        }
        4 => stoff(b, [0.0, 0.0, 1.0, 1.0], LEINEN, 24.0, 0.80, |x| 0.42 * (1.0 - (x - 0.5).abs() * 2.6).max(0.0)),
        5 => {
            b.r([0.0, 0.62, 1.0, 1.0], [0.84, 0.77, 0.60]);
            b.r([0.0, 0.605, 1.0, 0.625], [0.62, 0.54, 0.40]);
            b.l([0.5, 0.52], [0.5, 0.61], 0.006, CREME);
            b.e(0.5, 0.515, 0.014, 0.014, CREME);
            topf(b, 0.78, 0.02, 0.09, 13, Some([0.84, 0.80, 0.84]));
        }
        6 => {
            for i in 0..24 {
                let y = 0.02 + i as f32 / 24.0 * 0.98;
                b.r([0.0, y, 1.0, y + 0.024], [0.80, 0.80, 0.77]);
            }
            b.l([0.25, 0.0], [0.25, 1.0], 0.005, [0.5, 0.5, 0.48]);
            b.l([0.75, 0.0], [0.75, 1.0], 0.005, [0.5, 0.5, 0.48]);
        }
        _ => {
            stoff(b, [0.0, 0.0, 0.34, 1.0], [0.34, 0.42, 0.36], 16.0, 1.0, |_| 0.0);
            // (a jug with twigs)
            b.busch(0.72, 0.34, 0.15, 34, [0.44, 0.52, 0.24], 14);
            b.e(0.72, 0.09, 0.07, 0.085, [0.78, 0.78, 0.74]);
        }
    }
}

/// the wall behind a dwelling's room, from its floor to its ceiling (about 3.5 x 2.9 m); what is open is the wall's paper
fn wohnwand(b: &mut Blatt, s: usize) {
    // (a skirting board)
    b.r([0.0, 0.0, 1.0, 0.03], if s & 1 == 0 { CREME } else { DUNKEL });
    match s {
        0 => {
            b.r([0.12, 0.0, 0.66, 0.29], HOLZ);
            for i in 0..3 {
                b.rahmen([0.14 + 0.17 * i as f32, 0.04, 0.29 + 0.17 * i as f32, 0.26], 0.007, mal(HOLZ, 0.7));
            }
            b.r([0.10, 0.285, 0.68, 0.305], mal(HOLZ, 1.2));
            rahmenbild(b, [0.16, 0.46, 0.36, 0.72], 21);
            rahmenbild(b, [0.42, 0.50, 0.56, 0.68], 22);
            b.e(0.58, 0.35, 0.028, 0.045, [0.40, 0.52, 0.58]);
            tuer(b, 0.74, CREME);
        }
        1 => {
            regal(b, [0.10, 0.0, 0.76, 0.80], 5, HOLZ, |b, k, i| if i == 1 { buecher(b, k[0], k[0] + 0.25, k[1], k[3] - k[1], 30); b.e(k[0] + 0.40, k[1] + 0.05, 0.05, 0.05, [0.72, 0.68, 0.54]); } else { buecher(b, k[0], k[2] - 0.1 * w(31, i), k[1], k[3] - k[1], 32 + i) });
            rahmenbild(b, [0.82, 0.42, 0.94, 0.62], 23);
        }
        2 => {
            tuer(b, 0.08, [0.60, 0.47, 0.32]);
            rahmenbild(b, [0.46, 0.42, 0.80, 0.70], 24);
            b.r([0.355, 0.38, 0.375, 0.405], CREME);
            b.r([0.46, 0.0, 0.84, 0.16], [0.44, 0.24, 0.22]);
        }
        3 => {
            // (a kitchen in the corner of the room)
            b.r([0.0, 0.31, 0.72, 0.52], [0.82, 0.82, 0.78]);
            for i in 0..12 {
                b.l([0.06 * i as f32, 0.31], [0.06 * i as f32, 0.52], 0.003, [0.62, 0.62, 0.58]);
            }
            b.r([0.0, 0.03, 0.72, 0.29], [0.66, 0.72, 0.66]);
            b.r([0.0, 0.29, 0.74, 0.31], DUNKEL);
            b.r([0.0, 0.52, 0.46, 0.80], [0.66, 0.72, 0.66]);
            for i in 0..5 {
                let x = 0.145 * i as f32;
                b.l([x, 0.04], [x, 0.29], 0.004, [0.42, 0.46, 0.42]);
                if i < 4 {
                    b.l([x, 0.53], [x, 0.80], 0.004, [0.42, 0.46, 0.42]);
                }
            }
            b.r([0.50, 0.62, 0.70, 0.72], [0.60, 0.61, 0.62]);
            b.e(0.60, 0.335, 0.045, 0.025, EISEN);
            tuer(b, 0.75, CREME);
        }
        4 => {
            // (a tiled stove, a clock)
            b.r([0.10, 0.0, 0.36, 0.76], [0.24, 0.40, 0.34]);
            for i in 0..7 {
                b.l([0.10, 0.10 * i as f32 + 0.08], [0.36, 0.10 * i as f32 + 0.08], 0.005, [0.16, 0.28, 0.24]);
            }
            b.r([0.08, 0.74, 0.38, 0.79], [0.28, 0.46, 0.38]);
            b.r([0.17, 0.12, 0.29, 0.26], EISEN);
            b.e(0.60, 0.68, 0.05, 0.058, [0.66, 0.54, 0.28]);
            b.e(0.60, 0.68, 0.040, 0.047, CREME);
            b.l([0.60, 0.68], [0.60, 0.715], 0.007, EISEN);
            b.l([0.60, 0.68], [0.622, 0.672], 0.007, EISEN);
            b.r([0.52, 0.0, 0.92, 0.30], DUNKEL);
            b.e(0.78, 0.33, 0.05, 0.035, [0.70, 0.62, 0.44]);
        }
        5 => {
            // (a wardrobe, a mirror)
            b.r([0.10, 0.0, 0.52, 0.78], [0.52, 0.36, 0.22]);
            b.r([0.08, 0.76, 0.54, 0.80], [0.60, 0.42, 0.26]);
            for x in [0.12f32, 0.32] {
                b.rahmen([x, 0.10, x + 0.18, 0.72], 0.010, [0.38, 0.25, 0.15]);
            }
            b.flaeche([0.62, 0.28, 0.82, 0.74], |x, y| { let (u, v) = ((x - 0.72) / 0.10, (y - 0.51) / 0.23); (super::form::wurzel(u * u + v * v) - 1.0) * 0.1 }, |x, y| misch([0.46, 0.52, 0.54], [0.78, 0.82, 0.82], (x - y + 0.3).clamp(0.0, 1.0)), 1.0);
        }
        6 => {
            rahmenbild(b, [0.28, 0.44, 0.72, 0.74], 25);
            for x in [0.18f32, 0.82] {
                b.flaeche([x - 0.05, 0.56, x + 0.05, 0.66], |u, v| ((u - x).abs() - 0.03 - 0.02 * (0.66 - v) / 0.1).max(0.56 - v).max(v - 0.66), |_, _| [0.92, 0.84, 0.62], 1.0);
            }
        }
        _ => {
            // (a doorway into the next room, its window beyond)
            b.r([0.34, 0.0, 0.70, 0.78], CREME);
            b.r([0.36, 0.0, 0.68, 0.76], [0.36, 0.33, 0.28]);
            b.r([0.36, 0.0, 0.68, 0.14], [0.30, 0.20, 0.13]);
            b.r([0.44, 0.30, 0.58, 0.62], [0.84, 0.88, 0.90]);
            b.l([0.51, 0.30], [0.51, 0.62], 0.008, CREME);
            b.l([0.44, 0.52], [0.58, 0.52], 0.006, CREME);
            rahmenbild(b, [0.10, 0.46, 0.26, 0.66], 26);
        }
    }
}

/// walls of other rooms: column = the kind of room
fn andere_wand(b: &mut Blatt, s: usize) {
    match s {
        // ---- a kitchen
        1 => {
            b.r([0.0, 0.30, 1.0, 0.54], [0.84, 0.84, 0.80]);
            for i in 0..20 {
                b.l([0.05 * i as f32, 0.30], [0.05 * i as f32, 0.54], 0.003, [0.66, 0.66, 0.62]);
            }
            for i in 1..5 {
                b.l([0.0, 0.30 + 0.05 * i as f32], [1.0, 0.30 + 0.05 * i as f32], 0.003, [0.66, 0.66, 0.62]);
            }
            let c = [0.80, 0.78, 0.70];
            b.r([0.0, 0.0, 1.0, 0.28], c);
            b.r([0.0, 0.28, 1.0, 0.30], HOLZ);
            b.r([0.0, 0.54, 0.56, 0.82], c);
            for i in 0..8 {
                b.l([0.14 * i as f32, 0.02], [0.14 * i as f32, 0.28], 0.005, mal(c, 0.6));
                if i < 5 {
                    b.l([0.14 * i as f32, 0.55], [0.14 * i as f32, 0.82], 0.005, mal(c, 0.6));
                }
            }
            b.r([0.62, 0.02, 0.80, 0.28], [0.88, 0.88, 0.87]);
            b.r([0.64, 0.06, 0.78, 0.18], [0.16, 0.16, 0.17]);
            b.r([0.60, 0.66, 0.82, 0.74], [0.62, 0.63, 0.64]);
            for (x, c) in [(0.66f32, TON), (0.75, EISEN)] {
                b.r([x - 0.03, 0.30, x + 0.03, 0.36], c);
            }
            b.r([0.86, 0.30, 0.98, 0.33], [0.60, 0.61, 0.62]);
            for i in 0..5 {
                b.e(0.10 + 0.08 * i as f32, 0.345, 0.018, 0.04, bunt(40, i));
            }
        }
        // ---- stairs: the flight up, its rail
        2 => {
            b.r([0.0, 0.0, 1.0, 1.0], [0.72, 0.70, 0.62]);
            b.r([0.0, 0.0, 1.0, 0.36], [0.46, 0.52, 0.46]);
            for i in 0..10 {
                let (x, y) = (0.08 + 0.085 * i as f32, 0.10 * i as f32);
                b.r([x, y - 0.12, x + 0.09, y + 0.02], [0.50, 0.44, 0.36]);
                b.l([x + 0.04, y + 0.02], [x + 0.04, y + 0.30], 0.008, EISEN);
            }
            b.l([0.05, 0.24], [0.95, 1.29], 0.026, DUNKEL);
        }
        // ---- an office: folders on boards, a door
        3 => {
            b.r([0.0, 0.0, 1.0, 1.0], [0.74, 0.73, 0.69]);
            regal(b, [0.05, 0.0, 0.62, 0.74], 5, [0.66, 0.60, 0.50], |b, k, i| {
                let mut x = k[0];
                let mut j = 0;
                while x < k[2] - 0.03 {
                    if w(50 + i, j) < 0.86 {
                        let c = [[0.24, 0.25, 0.27], [0.62, 0.60, 0.54], [0.30, 0.38, 0.50], [0.52, 0.24, 0.20]][(w(60 + i, j) * 4.0) as usize & 3];
                        b.r([x, k[1], x + 0.026, k[1] + 0.86 * (k[3] - k[1])], c);
                        b.r([x + 0.006, k[1] + 0.05, x + 0.020, k[1] + 0.085], CREME);
                    }
                    x += 0.029;
                    j += 1;
                }
            });
            tuer(b, 0.70, [0.62, 0.62, 0.60]);
        }
        // ---- a classroom: the board, a map
        4 => {
            b.r([0.0, 0.0, 1.0, 1.0], [0.78, 0.76, 0.66]);
            b.r([0.10, 0.28, 0.64, 0.66], HOLZ);
            b.r([0.115, 0.295, 0.625, 0.645], [0.12, 0.24, 0.19]);
            for i in 0..5 {
                b.l([0.16, 0.58 - 0.05 * i as f32], [0.24 + 0.22 * w(70, i), 0.58 - 0.05 * i as f32], 0.006, [0.66, 0.70, 0.66]);
            }
            b.r([0.70, 0.30, 0.94, 0.68], [0.72, 0.80, 0.84]);
            b.e(0.80, 0.52, 0.06, 0.08, [0.62, 0.64, 0.38]);
            b.e(0.87, 0.42, 0.04, 0.07, [0.66, 0.58, 0.40]);
        }
        // ---- a works' far side: columns, its high windows, pipes
        5 => {
            b.r([0.0, 0.0, 1.0, 1.0], [0.42, 0.40, 0.36]);
            for i in 0..5 {
                let x = 0.10 + 0.20 * i as f32;
                b.r([x - 0.06, 0.50, x + 0.06, 0.84], [0.80, 0.84, 0.84]);
                for j in 1..4 {
                    b.l([x - 0.06 + 0.03 * j as f32, 0.50], [x - 0.06 + 0.03 * j as f32, 0.84], 0.005, EISEN);
                }
                b.l([x - 0.06, 0.67], [x + 0.06, 0.67], 0.005, EISEN);
                b.r([x + 0.092, 0.0, x + 0.108, 1.0], [0.30, 0.32, 0.32]);
            }
            b.l([0.0, 0.42], [1.0, 0.42], 0.022, [0.50, 0.34, 0.26]);
            b.l([0.0, 0.92], [1.0, 0.92], 0.030, [0.28, 0.30, 0.31]);
        }
        // ---- a church: arches, columns, a window over the altar
        6 => {
            b.r([0.0, 0.0, 1.0, 1.0], [0.70, 0.67, 0.60]);
            for x in [0.18f32, 0.50, 0.82] {
                b.flaeche([x - 0.11, 0.0, x + 0.11, 0.80], |u, v| { let d = (u - x).abs(); if v < 0.66 { d - 0.11 } else { super::form::wurzel(d * d + (v - 0.66) * (v - 0.66)) - 0.11 } }, |_, _| [0.40, 0.37, 0.33], 1.0);
            }
            b.flaeche([0.46, 0.34, 0.54, 0.66], |u, v| ((u - 0.5).abs() - 0.035).max(0.34 - v).max(v - 0.64), |u, v| [[0.42, 0.30, 0.52], [0.30, 0.46, 0.66], [0.76, 0.60, 0.30]][((u * 60.0) as usize + (v * 40.0) as usize) % 3], 1.0);
        }
        // ---- bare: a door, a ladder, a bucket
        7 => {
            b.r([0.0, 0.0, 1.0, 1.0], [0.50, 0.48, 0.44]);
            tuer(b, 0.64, [0.42, 0.38, 0.32]);
            for x in [0.20f32, 0.31] {
                b.l([x, 0.0], [x + 0.05, 0.80], 0.014, BIRKE);
            }
            for i in 1..8 {
                let y = 0.10 * i as f32;
                b.l([0.20 + 0.0625 * y, y], [0.31 + 0.0625 * y, y], 0.011, BIRKE);
            }
        }
        _ => {}
    }
}

/// what stands in a dwelling's room: 2.7 x 2.7 m from the floor
fn moebel(b: &mut Blatt, s: usize) {
    match s {
        0 => {
            stuhl(b, 0.22, 1.0, HOLZ);
            stuhl(b, 0.80, -1.0, HOLZ);
            b.l([0.51, 0.0], [0.51, 0.26], 0.035, DUNKEL);
            b.r([0.30, 0.255, 0.72, 0.28], [0.56, 0.38, 0.23]);
            b.busch(0.51, 0.40, 0.06, 18, LAUB, 80);
            b.e(0.51, 0.31, 0.024, 0.034, [0.76, 0.78, 0.80]);
            haengelampe(b, 0.51, 0.72, 0.10, [0.80, 0.62, 0.34]);
        }
        1 => {
            let c = [0.44, 0.24, 0.22];
            b.r([0.10, 0.03, 0.74, 0.17], c);
            b.r([0.10, 0.15, 0.74, 0.32], mal(c, 0.86));
            for x in [0.06f32, 0.70] {
                b.r([x, 0.0, x + 0.08, 0.23], mal(c, 1.12));
            }
            b.r([0.20, 0.17, 0.32, 0.28], [0.76, 0.66, 0.44]);
            b.r([0.54, 0.17, 0.66, 0.27], [0.38, 0.46, 0.50]);
            b.l([0.86, 0.0], [0.86, 0.60], 0.010, EISEN);
            haengelampe(b, 0.86, 0.60, 0.075, [0.88, 0.78, 0.56]);
        }
        2 => {
            let c = [0.30, 0.38, 0.32];
            b.r([0.14, 0.03, 0.42, 0.17], c);
            b.r([0.14, 0.15, 0.42, 0.38], mal(c, 0.84));
            b.r([0.10, 0.0, 0.17, 0.24], mal(c, 1.12));
            b.r([0.39, 0.0, 0.46, 0.24], mal(c, 1.12));
            for i in 0..11 {
                let a = 0.4 + 2.35 * i as f32 / 10.0;
                b.l([0.74, 0.26], [0.74 + 0.24 * landstrich::math::cos(a), 0.26 + 0.34 * landstrich::math::sin(a)], 0.018, mal(LAUB, 0.7 + 0.5 * w(81, i)));
            }
            b.r([0.68, 0.0, 0.80, 0.14], TON);
            b.l([0.74, 0.12], [0.74, 0.28], 0.018, DUNKEL);
        }
        3 => {
            for x in [0.24f32, 0.48, 0.72] {
                b.r([x - 0.055, 0.0, x + 0.055, 0.36], mal(HOLZ, 0.9));
                b.r([x - 0.035, 0.20, x + 0.035, 0.33], mal(HOLZ, 0.55));
            }
            b.r([0.10, 0.25, 0.88, 0.29], [0.80, 0.78, 0.72]);
            b.r([0.13, 0.0, 0.16, 0.25], HOLZ);
            b.r([0.82, 0.0, 0.85, 0.25], HOLZ);
            b.e(0.42, 0.31, 0.07, 0.025, [0.76, 0.44, 0.20]);
        }
        4 => {
            b.r([0.10, 0.0, 0.14, 0.38], HOLZ);
            b.r([0.12, 0.10, 0.90, 0.21], [0.86, 0.85, 0.82]);
            b.e(0.24, 0.24, 0.09, 0.045, [0.92, 0.92, 0.90]);
            b.flaeche([0.32, 0.10, 0.92, 0.29], |x, y| (0.32 - x).max(x - 0.92).max(0.10 - y).max(y - 0.26 - 0.02 * physics::math::sin(x as f64 * 22.0) as f32), |x, y| mal([0.44, 0.52, 0.62], 0.85 + 0.6 * (y - 0.1) + 0.06 * physics::math::sin(x as f64 * 40.0) as f32), 1.0);
            b.r([0.88, 0.0, 0.91, 0.26], HOLZ);
        }
        5 => {
            b.r([0.18, 0.25, 0.84, 0.28], BIRKE);
            b.r([0.20, 0.0, 0.23, 0.25], BIRKE);
            b.r([0.62, 0.0, 0.82, 0.25], mal(BIRKE, 0.85));
            b.r([0.34, 0.32, 0.56, 0.48], EISEN);
            b.r([0.44, 0.28, 0.46, 0.33], EISEN);
            b.l([0.70, 0.28], [0.76, 0.42], 0.010, [0.60, 0.20, 0.16]);
            b.l([0.76, 0.42], [0.68, 0.48], 0.010, [0.60, 0.20, 0.16]);
            b.e(0.66, 0.47, 0.035, 0.025, [0.60, 0.20, 0.16]);
            b.r([0.36, 0.08, 0.52, 0.36], [0.20, 0.22, 0.26]);
        }
        6 => {
            b.busch(0.52, 0.60, 0.22, 80, LAUB, 82);
            b.busch(0.42, 0.44, 0.13, 40, LAUB, 83);
            b.l([0.52, 0.16], [0.52, 0.58], 0.020, DUNKEL);
            b.r([0.44, 0.0, 0.60, 0.17], [0.80, 0.79, 0.75]);
        }
        _ => {}
    }
}

/// the wall behind a shop: column 0 a baker's, 1 clothes, 2 books, 3 household goods, 4 an inn, 5 a greengrocer's
fn ladenwand(b: &mut Blatt, s: usize) {
    b.r([0.0, 0.0, 1.0, 1.0], [[0.80, 0.70, 0.52], [0.74, 0.70, 0.66], [0.56, 0.44, 0.30], [0.70, 0.72, 0.70], [0.44, 0.28, 0.18], [0.74, 0.76, 0.66], CREME, CREME][s]);
    match s {
        0 => {
            regal(b, [0.05, 0.28, 0.95, 0.86], 4, BIRKE, |b, k, i| {
                for j in 0..9 {
                    if w(100 + i, j) < 0.85 {
                        let x = k[0] + 0.05 + 0.096 * j as f32;
                        b.e(x, k[1] + 0.035, 0.040, 0.032 + 0.012 * w(101 + i, j), misch([0.62, 0.38, 0.18], [0.80, 0.58, 0.30], w(102 + i, j)));
                    }
                }
            });
            b.r([0.0, 0.0, 1.0, 0.27], [0.62, 0.46, 0.30]);
        }
        1 => {
            for (x0, x1, y) in [(0.05f32, 0.48f32, 0.46f32), (0.54, 0.95, 0.46), (0.05, 0.95, 0.86)] {
                b.l([x0, y], [x1, y], 0.010, [0.70, 0.66, 0.56]);
                let zahl = ((x1 - x0) / 0.036) as u32;
                for i in 0..zahl {
                    let x = x0 + 0.02 + 0.036 * i as f32;
                    let l = 0.22 + 0.12 * w(110, i);
                    b.r([x, y - l, x + 0.030, y - 0.012], mal(bunt(111, i + (y * 100.0) as u32), 0.92));
                }
            }
        }
        2 => regal(b, [0.03, 0.0, 0.97, 0.92], 7, HOLZ, |b, k, i| buecher(b, k[0], k[2], k[1], k[3] - k[1], 120 + i)),
        3 => {
            regal(b, [0.04, 0.0, 0.96, 0.88], 5, [0.66, 0.67, 0.66], |b, k, i| {
                for j in 0..11 {
                    let x = k[0] + 0.045 + 0.082 * j as f32;
                    let h = (0.35 + 0.5 * w(130 + i, j)) * (k[3] - k[1]);
                    if w(131 + i, j) < 0.5 { b.e(x, k[1] + 0.5 * h, 0.032, 0.5 * h, bunt(132 + i, j)) } else { b.r([x - 0.030, k[1], x + 0.030, k[1] + h], bunt(133 + i, j)) }
                }
            });
        }
        4 => {
            b.r([0.0, 0.0, 1.0, 0.36], [0.30, 0.19, 0.12]);
            b.r([0.0, 0.35, 1.0, 0.385], [0.52, 0.34, 0.20]);
            regal(b, [0.10, 0.46, 0.90, 0.88], 3, DUNKEL, |b, k, i| {
                for j in 0..20 {
                    let x = k[0] + 0.02 + 0.038 * j as f32;
                    let c = [[0.24, 0.36, 0.20], [0.42, 0.26, 0.12], [0.70, 0.72, 0.68], [0.50, 0.34, 0.16]][(w(140 + i, j) * 4.0) as usize & 3];
                    b.r([x - 0.010, k[1], x + 0.010, k[1] + 0.070], c);
                    b.r([x - 0.004, k[1] + 0.066, x + 0.004, k[1] + 0.100], c);
                }
            });
            for x in [0.3f32, 0.7] {
                haengelampe(b, x, 0.90, 0.05, [0.86, 0.74, 0.44]);
            }
        }
        5 => {
            regal(b, [0.04, 0.0, 0.96, 0.80], 4, BIRKE, |b, k, i| {
                for j in 0..5 {
                    let x = k[0] + 0.02 + 0.182 * j as f32;
                    b.r([x, k[1], x + 0.165, k[1] + 0.09], [0.56, 0.42, 0.26]);
                    let c = [[0.76, 0.20, 0.14], [0.86, 0.60, 0.16], [0.36, 0.56, 0.20], [0.84, 0.76, 0.30], [0.50, 0.26, 0.40], [0.80, 0.44, 0.16]][(w(150 + i, j) * 6.0) as usize % 6];
                    for q in 0..14 {
                        b.e(x + 0.015 + 0.0105 * q as f32, k[1] + 0.09 + 0.018 * w(151 + i, j * 20 + q), 0.013, 0.015, mal(c, 0.85 + 0.3 * w(152, q)));
                    }
                }
            });
        }
        _ => {}
    }
}

/// goods in a shop's window, 2.4 m high from the shop's floor
fn auslage(b: &mut Blatt, s: usize) {
    match s {
        0 => {
            b.r([0.0, 0.0, 1.0, 0.34], [0.72, 0.60, 0.42]);
            b.r([0.0, 0.33, 1.0, 0.355], CREME);
            for i in 0..5 {
                let x = 0.10 + 0.20 * i as f32;
                match (w(160, i) * 3.0) as u32 {
                    0 => { b.r([x - 0.07, 0.355, x + 0.07, 0.41], [0.60, 0.44, 0.26]); for j in 0..5 { b.e(x - 0.05 + 0.025 * j as f32, 0.42, 0.022, 0.026, [0.78, 0.55, 0.28]); } }
                    1 => { b.l([x, 0.355], [x, 0.47], 0.012, CREME); b.r([x - 0.075, 0.47, x + 0.075, 0.48], CREME); b.r([x - 0.06, 0.48, x + 0.06, 0.55], [[0.44, 0.26, 0.18], [0.86, 0.72, 0.70]][i as usize & 1]); b.r([x - 0.06, 0.535, x + 0.06, 0.555], LEINEN); }
                    _ => for j in 0..3 { b.e(x, 0.38 + 0.045 * j as f32, 0.070 - 0.012 * j as f32, 0.030, [0.66, 0.42, 0.20]); },
                }
            }
        }
        1 => {
            b.r([0.0, 0.0, 1.0, 0.16], [0.62, 0.58, 0.52]);
            // (dress forms on stands: no heads, no limbs)
            for (i, x) in [0.24f32, 0.60].into_iter().enumerate() {
                let c = [[0.30, 0.36, 0.48], [0.62, 0.24, 0.22]][i];
                b.l([x, 0.16], [x, 0.42], 0.014, HOLZ);
                b.flaeche([x - 0.13, 0.26, x + 0.13, 0.72], |u, v| { let h = (v - 0.26) / 0.46; ((u - x).abs() - if h < 0.42 { 0.125 - 0.16 * h } else { 0.058 + 0.10 * (h - 0.42) }).max(0.26 - v).max(v - 0.72) }, |u, v| mal(c, 0.85 + 0.25 * (0.5 - (u - x) * 4.0) + 0.06 * physics::math::sin(((u - x) / (0.8 - v) * 60.0) as f64) as f32), 1.0);
                b.e(x, 0.735, 0.022, 0.020, BIRKE);
            }
            b.l([0.86, 0.16], [0.86, 0.50], 0.010, EISEN);
            b.e(0.86, 0.52, 0.055, 0.035, [0.50, 0.42, 0.30]);
            b.r([0.80, 0.515, 0.92, 0.525], [0.46, 0.38, 0.27]);
        }
        2 => {
            for (y, x0) in [(0.30f32, 0.0f32), (0.40, 0.06)] {
                b.r([x0, 0.0, 1.0 - x0, y], [0.40, 0.27, 0.17]);
            }
            for i in 0..7 {
                let x = 0.10 + 0.13 * i as f32;
                let h = (1.0 + 4.0 * w(170, i)) as u32;
                if w(171, i) < 0.55 {
                    for j in 0..h {
                        b.r([x - 0.05, 0.40 + 0.022 * j as f32, x + 0.05 - 0.01 * w(172, j), 0.418 + 0.022 * j as f32], bunt(173, i * 8 + j));
                    }
                } else {
                    b.r([x - 0.040, 0.40, x + 0.040, 0.53], bunt(174, i));
                    b.r([x - 0.022, 0.47, x + 0.022, 0.50], CREME);
                }
            }
        }
        3 => {
            b.r([0.0, 0.0, 1.0, 0.24], [0.58, 0.58, 0.55]);
            b.flaeche([0.06, 0.24, 0.24, 0.42], |x, y| ((x - 0.15).abs() - 0.065 - 0.02 * (y - 0.24) / 0.18).max(0.24 - y).max(y - 0.42), |x, _| mal([0.62, 0.66, 0.70], 1.2 - 2.0 * (x - 0.06)), 1.0);
            for i in 0..4 {
                b.r([0.30, 0.24 + 0.05 * i as f32, 0.46 - 0.02 * i as f32, 0.285 + 0.05 * i as f32], [[0.66, 0.20, 0.16], [0.24, 0.36, 0.50], CREME, [0.30, 0.44, 0.30]][i]);
            }
            b.l([0.56, 0.24], [0.62, 0.78], 0.014, BIRKE);
            b.r([0.52, 0.24, 0.62, 0.33], [0.60, 0.46, 0.26]);
            b.e(0.76, 0.34, 0.075, 0.095, [0.28, 0.32, 0.36]);
            b.l([0.70, 0.44], [0.82, 0.44], 0.012, EISEN);
            b.l([0.90, 0.24], [0.90, 0.56], 0.010, EISEN);
            haengelampe(b, 0.90, 0.56, 0.06, [0.84, 0.70, 0.34]);
        }
        4 => {
            for x in [0.26f32, 0.74] {
                stuhl(b, x - 0.17, 1.0, DUNKEL);
                stuhl(b, x + 0.17, -1.0, DUNKEL);
                b.l([x, 0.0], [x, 0.30], 0.022, EISEN);
                b.r([x - 0.11, 0.295, x + 0.11, 0.315], [0.84, 0.82, 0.76]);
                b.e(x, 0.345, 0.018, 0.028, [0.82, 0.84, 0.84]);
                b.busch(x, 0.40, 0.030, 9, LAUB, 180);
            }
            // (a short curtain on a brass rod)
            b.l([0.0, 0.62], [1.0, 0.62], 0.010, [0.66, 0.54, 0.28]);
            stoff(b, [0.0, 0.40, 1.0, 0.62], [0.84, 0.78, 0.64], 30.0, 0.85, |_| 0.40);
        }
        5 => {
            for (r, y) in [0.02f32, 0.20, 0.38].into_iter().enumerate() {
                for i in 0..3 {
                    let x = 0.03 + 0.325 * i as f32;
                    b.r([x, y, x + 0.30, y + 0.12], [0.60, 0.46, 0.29]);
                    b.l([x, y + 0.06], [x + 0.30, y + 0.06], 0.008, [0.34, 0.24, 0.14]);
                    let c = [[0.76, 0.18, 0.13], [0.88, 0.62, 0.16], [0.34, 0.54, 0.18], [0.86, 0.78, 0.34], [0.46, 0.24, 0.38], [0.84, 0.46, 0.14], [0.62, 0.70, 0.30]][(w(190 + r as u32, i) * 7.0) as usize % 7];
                    for q in 0..22 {
                        b.e(x + 0.02 + 0.0125 * q as f32, y + 0.12 + 0.025 * w(191 + r as u32, i * 30 + q), 0.017, 0.019, mal(c, 0.82 + 0.35 * w(192, q)));
                    }
                }
            }
        }
        _ => {}
    }
}

/// what stands in other rooms: column = the kind of room
fn andere_moebel(b: &mut Blatt, s: usize) {
    match s {
        1 => {
            b.r([0.20, 0.255, 0.80, 0.28], [0.80, 0.78, 0.70]);
            b.r([0.23, 0.0, 0.255, 0.255], [0.80, 0.78, 0.70]);
            b.r([0.745, 0.0, 0.77, 0.255], [0.80, 0.78, 0.70]);
            stuhl(b, 0.10, 1.0, [0.62, 0.30, 0.24]);
            b.e(0.50, 0.31, 0.075, 0.030, [0.36, 0.48, 0.58]);
            for i in 0..4 {
                b.e(0.455 + 0.03 * i as f32, 0.335, 0.018, 0.018, [[0.76, 0.22, 0.14], [0.84, 0.66, 0.20]][i & 1]);
            }
            haengelampe(b, 0.50, 0.70, 0.11, [0.86, 0.84, 0.78]);
        }
        2 => {
            b.l([0.0, 0.34], [1.0, 0.34], 0.022, DUNKEL);
            for i in 0..14 {
                b.l([0.035 + 0.072 * i as f32, 0.0], [0.035 + 0.072 * i as f32, 0.34], 0.009, EISEN);
            }
        }
        3 => {
            for x in [0.04f32, 0.53] {
                b.r([x, 0.255, x + 0.43, 0.28], [0.72, 0.68, 0.60]);
                b.r([x + 0.02, 0.0, x + 0.13, 0.255], [0.62, 0.62, 0.60]);
                b.r([x + 0.40, 0.0, x + 0.42, 0.255], EISEN);
                b.r([x + 0.17, 0.31, x + 0.35, 0.45], [0.17, 0.18, 0.19]);
                b.r([x + 0.25, 0.28, x + 0.27, 0.32], EISEN);
                b.r([x + 0.18, 0.10, x + 0.32, 0.36], [0.24, 0.28, 0.34]);
                b.r([x + 0.04, 0.28, x + 0.12, 0.31], CREME);
            }
        }
        4 => {
            for (y, g) in [(0.10f32, 0.8f32), (0.0, 1.0)] {
                for i in 0..4 {
                    let x = 0.02 + 0.25 * i as f32;
                    b.r([x, y + 0.24 * g, x + 0.20, y + 0.265 * g], BIRKE);
                    b.l([x + 0.02, y], [x + 0.02, y + 0.24 * g], 0.010, EISEN);
                    b.l([x + 0.18, y], [x + 0.18, y + 0.24 * g], 0.010, EISEN);
                    b.r([x + 0.05, y + 0.20 * g, x + 0.15, y + 0.34 * g], mal(BIRKE, 0.75));
                }
            }
        }
        5 => {
            // (a lathe, a stack of crates)
            b.r([0.10, 0.0, 0.62, 0.20], [0.24, 0.34, 0.30]);
            b.r([0.12, 0.20, 0.30, 0.44], [0.26, 0.38, 0.33]);
            b.r([0.30, 0.28, 0.62, 0.31], [0.60, 0.62, 0.62]);
            b.e(0.33, 0.32, 0.035, 0.050, [0.50, 0.52, 0.52]);
            b.r([0.52, 0.20, 0.61, 0.38], [0.28, 0.40, 0.35]);
            for (x, y) in [(0.70f32, 0.0f32), (0.82, 0.0), (0.76, 0.14)] {
                b.r([x, y, x + 0.115, y + 0.13], BIRKE);
                b.rahmen([x, y, x + 0.115, y + 0.13], 0.012, HOLZ);
            }
        }
        6 => {
            for (y, h) in [(0.06f32, 0.26f32), (0.0, 0.30)] {
                b.r([0.0, y, 1.0, y + h], [0.36, 0.24, 0.15]);
                b.r([0.0, y + h, 1.0, y + h + 0.025], [0.48, 0.33, 0.20]);
            }
        }
        7 => {
            b.r([0.18, 0.0, 0.44, 0.22], BIRKE);
            b.rahmen([0.18, 0.0, 0.44, 0.22], 0.014, HOLZ);
            b.r([0.22, 0.22, 0.38, 0.36], [0.50, 0.44, 0.34]);
        }
        _ => {}
    }
}
