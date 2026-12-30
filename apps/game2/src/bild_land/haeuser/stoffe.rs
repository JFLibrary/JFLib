// bild_land/haeuser/stoffe -- the materials of the places and their pictures, all of them painted here
//
//   M 0        what is a colour of farben.rs, with a finer pattern on it: plaster, bricks, ashlar, boards, sheet, tiles, slate ...; the two atlases
//              of single windows and of doors, gates, shop fronts (near by)
//   M 3        windows, doors, shutters near by (rahmen.rs), the rooms behind them (raeume.rs)
//   M 5, 6     storeys as pictures (the middle distance): 6 atlases of 32 storeys, 32 bays each, of the same windows
//   M 7        grounds: lawn, garden, paving, asphalt, gravel ...
//
// A module's pictures are painted on a thread of its own while the land comes in.

use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::wurf;
use landstrich::typen::Fassade;
use physics::math::{clamp, sincos, sqrt};

use super::farben;
use super::fenster::{self, Art, Texel};
use super::form::Bruch;
use super::pinsel;
use super::{raeume, rahmen};
use crate::bild_land::karte::malen::S_RASEN;
use crate::bild_land::karte::stoffe::als_fein;
use crate::bild_land::{Fein, Stoff, Stoffbild};
use crate::bild_weite::Netz;

const M: u8 = 0;
pub const GLATT: Stoff = Stoff(M, 0);
pub const PUTZ: Stoff = Stoff(M, 1);
pub const ZIEGEL: Stoff = Stoff(M, 2);
pub const QUADER: Stoff = Stoff(M, 3);
pub const BRUCH: Stoff = Stoff(M, 4);
pub const BRETT: Stoff = Stoff(M, 5);
pub const SCHINDEL: Stoff = Stoff(M, 6);
pub const WELLE: Stoff = Stoff(M, 7);
pub const BETON: Stoff = Stoff(M, 8);
pub const DACHZIEGEL: Stoff = Stoff(M, 9);
pub const SCHIEFER: Stoff = Stoff(M, 10);
pub const FALZ: Stoff = Stoff(M, 11);
pub const KIESDACH: Stoff = Stoff(M, 12);
pub const TAFEL: Stoff = Stoff(M, 14);
pub const LACK: Stoff = Stoff(M, 15);
pub const LAUBWERK: Stoff = Stoff(M, 16);
pub const ZAUNBILD: Stoff = Stoff(M, 17);
/// what years leave on a wall (zierde.rs)
pub const SPUREN: Stoff = Stoff(M, 18);
/// all of FAMILIE in one mesh (`buendeln`)
pub const BAU: Stoff = Stoff(M, 19);

/// timber along its grain, large blocks of stone or plaster made to look like them
pub const BALKEN: Stoff = Stoff(M, 20);
pub const BOSSE: Stoff = Stoff(M, 21);

/// plain tiles with round ends: old towns
pub const BIBER: Stoff = Stoff(M, 22);

/// dressed stone (cornices, surrounds, buttresses' tops): tooled, a joint every metre along it
pub const WERKSTEIN: Stoff = Stoff(M, 23);
/// steel in plates with rows of rivets or seams (tanks, gasometers), concrete cast against panels (with its tie holes), large hollow bricks laid thin
pub const PLATTENBLECH: Stoff = Stoff(M, 24);
pub const SCHALUNG: Stoff = Stoff(M, 25);
pub const HOHLZIEGEL: Stoff = Stoff(M, 26);
/// what lies where a wall fell: lumps of brick, plaster, dust; a glasshouse's panes between their bars
pub const TRUEMMER: Stoff = Stoff(M, 27);
pub const GLASDACH: Stoff = Stoff(M, 28);
/// a building's rooms (innen.rs): what light goes back and forth between their walls is in it
pub const RAUM: Stoff = Stoff(M, 29);
/// the same with boards, with tiles, as concrete: its floors
pub const RAUMBRETT: Stoff = Stoff(M, 30);
pub const RAUMFLIESE: Stoff = Stoff(M, 31);
pub const RAUMBETON: Stoff = Stoff(M, 32);

/// windows with rooms behind them, doors, shutters (rahmen.rs); the sheet of the rooms (raeume.rs)
pub const FENSTER: Stoff = Stoff(3, 0);
pub const INNEN: Stoff = Stoff(3, 1);

/// the materials that a town's walls and roofs are made of, near and in the middle distance: a square has them in one mesh (render3d's
/// Renderer::add_material_family), so that a square is one draw and may be small
pub const FAMILIE: [Stoff; 28] = [GLATT, PUTZ, ZIEGEL, QUADER, BRUCH, BRETT, SCHINDEL, WELLE, BETON, DACHZIEGEL, SCHIEFER, FALZ, KIESDACH, Stoff(5, 0), Stoff(5, 1), Stoff(5, 2), Stoff(6, 0), Stoff(6, 1), Stoff(6, 2), BALKEN, BOSSE, BIBER, WERKSTEIN, PLATTENBLECH, SCHALUNG, HOHLZIEGEL, TRUEMMER, GLASDACH];

/// how much a material shows its years: glass hardly
pub fn verwittert(s: Stoff) -> f32 {
    match s {
        GLASDACH => 0.30,
        WELLE | FALZ | PLATTENBLECH => 0.86,
        GLATT => 0.58,
        DACHZIEGEL | BIBER | SCHIEFER | BRUCH => 1.0,
        _ => 0.72,
    }
}

/// what the years leave (render3d's Weather): r patches, g streaks that run down, b where moss grows, a lichens; 25.6 m a repeat, u along a wall, v down it
pub fn jahre() -> (usize, Vec<u8>) {
    const N: usize = 1024;
    let zeilen = rt::sync::SpinLock::new(Vec::new());
    let _ = plat::parallel_for(N, &|y, _| {
        let mut r = vec![0u8; N * 4];
        for x in 0..N {
            let (u, v) = ((x as f64 + 0.5) / N as f64, (y as f64 + 0.5) / N as f64);
            let flecken = 0.55 * kachel(u, v, 4, 600) + 0.55 * kachel(u, v, 11, 601) + 0.40 * kachel(u, v, 27, 602) + 0.28 * kachel(u, v, 71, 603) + 0.15 * kachel(u, v, 200, 615);
            // (a streak begins somewhere and ends somewhere lower; its way wavers a little)
            let lang = clamp(0.5 + 1.6 * kachel(u, v, 13, 604) + 0.5 * kachel(u, 0.0, 117, 605), 0.0, 1.0);
            let s = (u + 0.0014 * kachel(u, v, 29, 614) + 1.0).br();
            let bahn = 0.45 * kachel(s, 0.0, 150, 606) + 0.45 * kachel(s, 0.0, 410, 607) + 0.45 * kachel(u, v, 71, 608);
            let moos = 0.5 + 0.30 * kachel(u, v, 5, 609) + 0.35 * kachel(u, v, 16, 610) + 0.36 * kachel(u, v, 61, 611) + 0.30 * kachel(u, v, 230, 612);
            // (lichens: small rounds, some of them)
            let (d, w) = steine(u, v, 146, 613);
            let flechte = if w > 0.72 { clamp((d - 0.42) * 6.0, 0.0, 1.0) } else { 0.0 };
            for (k, q) in [0.5 + flecken, 0.5 + bahn * lang * 1.2, moos, flechte].into_iter().enumerate() {
                r[x * 4 + k] = (clamp(q, 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
        zeilen.lock().push((y, r));
    });
    let mut zeilen = core::mem::take(&mut *zeilen.lock());
    zeilen.sort_unstable_by_key(|z| z.0);
    let mut p: Vec<u8> = zeilen.into_iter().flat_map(|z| z.1).collect();
    p.resize(N * N * 4, 127);
    // (as a whole it changes nothing)
    for k in 0..2 {
        let m = (0..N * N).map(|i| p[i * 4 + k] as f64).sum::<f64>() / (N * N) as f64;
        for i in 0..N * N {
            p[i * 4 + k] = clamp(p[i * 4 + k] as f64 + 127.5 - m, 0.0, 255.0) as u8;
        }
    }
    (N, p)
}

/// FAMILIE's members one by one, with their weather: for meshes of one of them alone
pub const EINZELN: u8 = 10;

/// as `buendeln`, but a member with `ab` vertices or more stays a mesh by itself: its normals are of length 1, so that it can go up in half the bytes
/// (kaputt.rs `kurz`).  It looks the same
pub fn aufteilen(teile: Vec<(Stoff, Netz)>, ab: usize) -> Vec<(Stoff, Netz)> {
    let (mut aus, mut rest) = (Vec::new(), Vec::new());
    for (s, m) in teile {
        match FAMILIE.iter().position(|f| *f == s) {
            Some(k) if m.0.len() >= ab => aus.push((Stoff(EINZELN, k as u8), m)),
            _ => rest.push((s, m)),
        }
    }
    aus.extend(buendeln(rest));
    aus
}

/// the meshes of a square with all of FAMILIE put into one
pub fn buendeln(teile: Vec<(Stoff, Netz)>) -> Vec<(Stoff, Netz)> {
    let mut aus: Vec<(Stoff, Netz)> = Vec::new();
    let mut bau = Netz::default();
    for (s, m) in teile {
        let Some(k) = FAMILIE.iter().position(|f| *f == s) else {
            aus.push((s, m));
            continue;
        };
        let (o, lang) = (bau.0.len() as u32, render3d::family_normal(k as u32));
        bau.0.extend(m.0);
        bau.1.extend(m.1.into_iter().map(|n| n.map(|v| v * lang)));
        bau.2.extend(m.2);
        bau.3.extend(m.3.into_iter().map(|i| i + o));
    }
    if !bau.3.is_empty() {
        aus.push((BAU, bau));
    }
    aus
}

pub const G: u8 = 7;
pub const RASEN: Stoff = Stoff(G, 0);
pub const WIESE: Stoff = Stoff(G, 1);
pub const GARTEN: Stoff = Stoff(G, 2);
pub const NUTZGARTEN: Stoff = Stoff(G, 3);
pub const PFLASTER: Stoff = Stoff(G, 4);
pub const PLATTEN: Stoff = Stoff(G, 5);
pub const ASPHALT: Stoff = Stoff(G, 6);
pub const BETONPLATTE: Stoff = Stoff(G, 7);
pub const KIES: Stoff = Stoff(G, 8);
pub const ERDE: Stoff = Stoff(G, 9);
pub const SCHOTTER: Stoff = Stoff(G, 10);
pub const SPORT: Stoff = Stoff(G, 11);
pub const ASCHE: Stoff = Stoff(G, 12);
pub const WASSER: Stoff = Stoff(G, 13);
pub const ACKER: Stoff = Stoff(G, 14);
pub const FRIEDHOF: Stoff = Stoff(G, 15);
pub const BECKEN: Stoff = Stoff(G, 16);

/// are roofs made of it
pub fn dach(s: Stoff) -> bool {
    let s = if s.0 == EINZELN { FAMILIE[s.1 as usize % FAMILIE.len()] } else { s };
    matches!(s, GLATT | DACHZIEGEL | BIBER | SCHIEFER | FALZ | KIESDACH | BAU)
}

/// what a wall is made of, near by
pub fn wandstoff(f: Fassade) -> Stoff {
    match f {
        Fassade::Putz | Fassade::Fachwerk => PUTZ,
        Fassade::Backstein | Fassade::Klinker => ZIEGEL,
        Fassade::Sandstein => QUADER,
        Fassade::Bruchstein => BRUCH,
        Fassade::Holz => BRETT,
        Fassade::Schindeln => SCHINDEL,
        Fassade::Platte | Fassade::Beton | Fassade::Glas => BETON,
        Fassade::Blech => WELLE,
    }
}

/// what a colour of farben.rs is made of where it covers a broad face (`auf`: how much that looks up): None for paint, glass, cloth
pub fn maserung(f: farben::Fach, auf: f32) -> Option<Stoff> {
    const WAENDE: [Fassade; 12] = [Fassade::Putz, Fassade::Fachwerk, Fassade::Backstein, Fassade::Klinker, Fassade::Sandstein, Fassade::Bruchstein, Fassade::Holz, Fassade::Schindeln, Fassade::Platte, Fassade::Beton, Fassade::Glas, Fassade::Blech];
    if let Some(w) = WAENDE.get(f.1 as usize / 16) {
        // (its picture from afar has none)
        return (f.0 < 4).then(|| wandstoff(*w));
    }
    let metall = Some(if auf.abs() > 0.5 { FALZ } else { WELLE });
    match f {
        farben::BETON | farben::BETON_DUNKEL | farben::RUSS | farben::SCHUTT => Some(BETON),
        farben::STEIN | farben::STEIN_HELL | farben::SOCKEL => Some(WERKSTEIN),
        farben::HOLZ | farben::HOLZ_DUNKEL | farben::HOLZ_GRAU | farben::HOLZ_HELL => Some(BRETT),
        farben::WEISS | farben::BEIGE => Some(PUTZ),
        farben::KIES | farben::BITUMEN if auf > 0.5 => Some(KIESDACH),
        farben::KAMIN => Some(ZIEGEL),
        farben::GLAS_HELL if auf > 0.1 => Some(GLASDACH),
        farben::STAHL | farben::STAHL_HELL | farben::ZINK | farben::KUPFER => metall,
        farben::ROST => Some(PLATTENBLECH),
        _ => farben::dachstoff(f),
    }
}

/// what a thick beam of such a colour is made of
pub fn traeger(f: farben::Fach) -> Option<Stoff> {
    match f {
        farben::STAHL | farben::ROST | farben::STAHL_DUNKEL | farben::GRUEN | farben::GELB | farben::BLAU | farben::ROT => Some(PLATTENBLECH),
        farben::BETON | farben::BETON_DUNKEL => Some(BETON),
        farben::HOLZ | farben::HOLZ_DUNKEL | farben::HOLZ_GRAU | farben::HOLZ_HELL => Some(BALKEN),
        _ => None,
    }
}

/// noise that comes back after `p` squares, -0.5 .. 0.5
fn kachel(u: f64, v: f64, p: i64, samen: u64) -> f64 {
    let (x, y) = (u * p as f64, v * p as f64);
    let (i, k) = (x as i64, y as i64);
    let w = |t: f64| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(x - i as f64), w(y - k as f64));
    let q = |di: i64, dk: i64| wurf((i + di) % p, (k + dk) % p, samen) - 0.5;
    let o = q(0, 0) + (q(1, 0) - q(0, 0)) * a;
    let t = q(0, 1) + (q(1, 1) - q(0, 1)) * a;
    o + (t - o) * b
}

/// the nearest stones of a pattern that comes back after p squares: how far from the edge between the two nearest (0 on it), whose it is
fn steine(u: f64, v: f64, p: i64, samen: u64) -> (f64, f64) {
    let (x, y) = (u * p as f64, v * p as f64);
    let (i, k) = (x as i64, y as i64);
    let (mut a, mut b, mut wer) = (9.0f64, 9.0f64, 0.0);
    for dk in -1..=1 {
        for di in -1..=1 {
            let (s, t) = ((i + di).rem_euclid(p), (k + dk).rem_euclid(p));
            let (cx, cy) = ((i + di) as f64 + 0.15 + 0.7 * wurf(s, t, samen), (k + dk) as f64 + 0.15 + 0.7 * wurf(s, t, samen + 1));
            let d = sqrt((x - cx) * (x - cx) + (y - cy) * (y - cy));
            if d < a {
                (b, a, wer) = (a, d, wurf(s, t, samen + 2));
            } else if d < b {
                b = d;
            }
        }
    }
    (b - a, wer)
}

/// a finer pattern.  Its courses, its stones come 1, 2, 4, 8 or 16 to a repeat: each of the card's smaller pictures halves the one before it, and with 13
/// courses in 16 texels every fourth one goes missing -- from 60 m off a wall of bricks looked as if of blocks three times their size.
/// At (u, v: down the picture) what it does to the colour (0.5: nothing) and how high it stands (0 .. 1)
fn fein(meter: f32, stark: f32, tief: f32, bis: [f32; 2], f: impl Fn(f64, f64) -> ([f64; 3], f64)) -> Fein {
    const N: usize = 256;
    let mut farbe = vec![255u8; N * N * 4];
    let mut h = vec![0.0f32; N * N];
    for y in 0..N {
        for x in 0..N {
            let (c, hoch) = f((x as f64 + 0.5) / N as f64, (y as f64 + 0.5) / N as f64);
            for k in 0..3 {
                farbe[(y * N + x) * 4 + k] = (clamp(c[k], 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            h[y * N + x] = hoch as f32;
        }
    }
    // (as a whole it changes nothing: what is far away has the same colour)
    for k in 0..3 {
        let m = (0..N * N).map(|i| farbe[i * 4 + k] as f64).sum::<f64>() / (N * N) as f64;
        for i in 0..N * N {
            farbe[i * 4 + k] = clamp(farbe[i * 4 + k] as f64 + 127.5 - m, 0.0, 255.0) as u8;
        }
    }
    let mut normal = vec![255u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let q = |dx: usize, dy: usize| h[((y + dy) % N) * N + (x + dx) % N];
            let (nx, ny) = (q(N - 1, 0) - q(1, 0), q(0, 1) - q(0, N - 1));
            let (nx, ny) = (nx as f64 * tief as f64, ny as f64 * tief as f64);
            let l = sqrt(nx * nx + ny * ny + 1.0);
            for (k, v) in [nx / l, ny / l, 1.0 / l].into_iter().enumerate() {
                normal[(y * N + x) * 4 + k] = ((v * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            }
        }
    }
    Fein { n: N, farbe, normal, mal: farben::WEIT / meter, stark, bis }
}

const NAH: [f32; 2] = [45.0, 170.0];

/// how rough weathered sheet is; the least any roof's material may be, but for glass
const MATT: f32 = 0.84;
pub const DACH_RAU: f32 = 0.80;

fn grau(v: f64) -> [f64; 3] {
    [v; 3]
}

/// M 0
pub fn stoffe() -> Vec<Stoffbild> {
    let korn = |u: f64, v: f64, s: u64| 0.5 * kachel(u, v, 128, s) + 0.3 * kachel(u, v, 40, s + 1) + 0.3 * kachel(u, v, 11, s + 2);
    let mit = |f: Option<Fein>, rau: f32, metall: f32| { let mut s = Stoffbild::wie(0); (s.fein, s.rau, s.metall) = (f, rau, metall); s };
    let mut glatt = Stoffbild::bild(farben::N, farben::bild());
    glatt.rau = 0.85;
    let mut v = vec![glatt];
    // ---- plaster: a fine grain, faint patches
    v.push(mit(Some(fein(1.6, 0.22, 0.34, NAH, |u, v| { let k = korn(u, v, 200); (grau(0.5 + 0.5 * k), 0.5 + 0.9 * kachel(u, v, 128, 203) + 0.35 * kachel(u, v, 64, 204)) })), 0.95, 0.0));
    // ---- bricks: 0.24 m long, courses of 0.075 m, every other half a brick aside
    v.push(mit(Some(fein(1.2, 0.85, 1.6, NAH, |u, v| {
        let y = v * 16.0;
        let r = y as i64;
        let x = u * 5.0 + if r & 1 == 0 { 0.0 } else { 0.5 };
        let (p, q) = (x.br(), y.br());
        let t = wurf(x as i64 % 5, r, 210);
        let fuge = p < 0.045 || q < 0.15;
        let k = 0.10 * kachel(u, v, 128, 211);
        if fuge { ([0.62, 0.66, 0.68], 0.0) } else { ([0.40 + 0.20 * t + k, 0.41 + 0.16 * t + k, 0.41 + 0.15 * t + k], 1.0 - 0.3 * t) }
    })), 0.92, 0.0));
    // ---- ashlar: courses of 0.3 m, blocks of 0.6, worn along their edges
    v.push(mit(Some(fein(2.4, 0.42, 2.2, NAH, |u, v| {
        let y = v * 8.0;
        let r = y as i64;
        let x = u * 4.0 + if r & 1 == 0 { 0.0 } else { 0.5 };
        let (p, q) = (x.br(), y.br());
        let t = wurf(x as i64 % 4, r, 220);
        let k = korn(u, v, 221);
        // (m from the joint)
        let d = (p.min(1.0 - p) * 0.6).min(q.min(1.0 - q) * 0.3);
        let hieb = kachel((u + 0.4 * v).br(), (v * 0.5).br(), 64, 224);
        if d < 0.0055 { (grau(0.28), 0.0) } else { (grau(0.42 + 0.20 * t + 0.35 * k + 0.05 * hieb - 0.10 * (1.0 - (d / 0.03).min(1.0))), 0.55 + 0.45 * (d / 0.022).min(1.0) + 0.3 * k + 0.15 * hieb) }
    })), 0.92, 0.0));
    // ---- rubble
    v.push(mit(Some(fein(2.0, 0.75, 3.0, NAH, |u, v| {
        let (d, w) = steine(u, v, 7, 230);
        let k = korn(u, v, 233);
        if d < 0.09 { (grau(0.60 + 0.2 * k), 0.0) } else { ([0.36 + 0.30 * w + 0.4 * k, 0.36 + 0.27 * w + 0.4 * k, 0.37 + 0.22 * w + 0.4 * k], ((d * 3.0).min(1.0)) + 0.3 * k) }
    })), 0.95, 0.0));
    // ---- boards that stand
    v.push(mit(Some(fein(1.6, 0.70, 2.0, NAH, |u, v| {
        let x = u * 8.0;
        let t = wurf(x as i64, 0, 240);
        let ast = kachel(u, v, 8, 241);
        let mas = 0.5 * kachel((u * 4.0).br(), (v * 0.25).br(), 64, 242) + 0.25 * kachel(u, (v * 0.5).br(), 128, 243);
        if x.br() < 0.07 { (grau(0.12), 0.0) } else { (grau(0.42 + 0.18 * t + 0.35 * mas + 0.06 * ast), 1.0) }
    })), 0.9, 0.0));
    // ---- shingles
    v.push(mit(Some(fein(1.28, 0.75, 1.8, NAH, |u, v| {
        let y = v * 8.0;
        let r = y as i64;
        let x = u * 8.0 + 0.5 * (r & 1) as f64 + 0.1 * wurf(0, r, 250);
        let t = wurf(x as i64 % 8, r, 251);
        let q = y.br();
        if x.br() < 0.06 { (grau(0.2), 0.1) } else { (grau(0.36 + 0.28 * t + 0.16 * q - if q > 0.93 { 0.25 } else { 0.0 }), 0.3 + 0.7 * q) }
    })), 0.85, 0.0));
    // ---- profiled sheet: ribs every 0.2 m, sheets 1.6 m broad and 3.2 long, each a little lighter or darker, screws and rust along the laps, dirt that ran down
    // from them.  (Weathered: no sheet of the region shines.  The renderer's roughness is one number for a material, and its ribs fade away from the eye: what
    // is half smooth near by is a mirror from 150 m on)
    v.push(mit(Some(fein(3.2, 0.62, 2.6, [90.0, 330.0], |u, v| {
        let p = (u * 16.0).br();
        let rippe = clamp((0.30 - (p - 0.5).abs()) * 12.0, 0.0, 1.0);
        let tafel = (u * 2.0) as i64;
        // (m from the lap at the side; how far below the lap across, the second row of sheets half a sheet lower)
        let seite = (u * 2.0).br() * 1.6;
        let y = (v + 0.5 * tafel as f64).br() * 3.2;
        let ton = 0.16 * (wurf(tafel, (v + 0.5 * tafel as f64) as i64, 262) - 0.5);
        let lauf = (0.55 + 1.6 * kachel(u, 0.0, 128, 263)).max(0.0) * clamp(1.0 - y / 1.7, 0.0, 1.0);
        let schraube = (0.06..0.10).contains(&y) && (p - 0.5).abs() < 0.12;
        let stoss = if y < 0.035 { 0.22 } else if seite < 0.022 { 0.16 } else { 0.0 };
        let g = 0.45 + 0.14 * rippe + 0.10 * korn(u, v, 260) + ton - 0.15 * lauf - stoss - if schraube { 0.2 } else { 0.0 };
        ([g + 0.05 * lauf, g + 0.01 * lauf, g - 0.05 * lauf], rippe * if y < 0.035 { 0.7 } else { 1.0 })
    })), MATT, 0.05));
    // ---- concrete: the shuttering's marks, pores
    v.push(mit(Some(fein(3.0, 0.36, 0.8, NAH, |u, v| {
        let k = korn(u, v, 270);
        let tafel = v.min(1.0 - v) < 0.004;
        let pore = kachel(u, v, 128, 274) > 0.43;
        (grau(0.5 + 0.55 * k - if tafel { 0.22 } else { 0.0 } - if pore { 0.2 } else { 0.0 }), if tafel || pore { 0.2 } else { 1.0 })
    })), 0.9, 0.0));
    // ---- pantiles: 0.3 m a course, 0.3 m a tile, two waves across each
    v.push(mit(Some(fein(1.2, 0.85, 3.4, [60.0, 210.0], |u, v| {
        let (x, y) = (u * 8.0, v * 4.0);
        let t = wurf(x as i64 / 2, y as i64, 280);
        let (p, q) = (x.br(), y.br());
        let welle = 0.5 + 0.5 * sincos((p - 0.18) * core::f64::consts::TAU).1;
        // (v runs down the picture, up the roof the other way: each course lies over the one below)
        let kante = if q > 0.90 { 0.30 } else { 0.0 };
        (grau(0.34 + 0.20 * t + 0.16 * welle + 0.10 * q - kante + 0.12 * korn(u, v, 281)), 0.55 * welle + 0.45 * q)
    })), 0.93, 0.0));
    // ---- slates
    v.push(mit(Some(fein(1.28, 0.60, 1.6, [50.0, 170.0], |u, v| {
        let y = v * 8.0;
        let r = y as i64;
        let x = u * 4.0 + 0.5 * (r & 1) as f64;
        let t = wurf(x as i64 % 4, r, 290);
        let q = y.br();
        (grau(if x.br() < 0.04 || q > 0.93 { 0.22 } else { 0.42 + 0.26 * t + 0.10 * korn(u, v, 291) }), if x.br() < 0.04 { 0.0 } else { 0.3 + 0.7 * q })
    })), 0.90, 0.0));
    // ---- sheets with standing seams: pans of 0.6 m, each of another grey, a fold across them every 2.4 m (never two beside each other), beside each seam the
    // dark of its shadow and of what the rain leaves there
    v.push(mit(Some(fein(2.4, 0.70, 3.0, [110.0, 380.0], |u, v| {
        let x = u * 4.0;
        let p = x.br();
        let naht = clamp((0.035 - (p - 0.5).abs()) * 60.0, 0.0, 1.0);
        let schatten = if p > 0.5 { clamp(1.0 - (p - 0.535) / 0.09, 0.0, 1.0) } else { 0.0 } * (1.0 - naht);
        // (m below the pan's fold; a pan goes from seam to seam)
        let feld = (x + 0.5) as i64 % 4;
        let y = (v + [0.10, 0.62, 0.34, 0.86][feld as usize]).br() * 2.4;
        let lauf = (0.5 + 1.7 * kachel(u, 0.0, 100, 304)).max(0.0) * clamp(1.0 - y / 1.3, 0.0, 1.0);
        let g = 0.49 + 0.16 * naht - 0.17 * schatten + 0.14 * korn(u, v, 300) + 0.17 * (wurf(feld, 0, 303) - 0.5) - 0.13 * lauf - if y < 0.03 { 0.22 } else { 0.0 };
        ([g + 0.03 * lauf, g, g - 0.04 * lauf], naht.max(if y < 0.03 { 0.35 } else { 0.0 }))
    })), MATT, 0.05));
    // ---- a flat roof's gravel and felt
    v.push(mit(Some(fein(3.0, 0.55, 1.4, NAH, |u, v| {
        let k = korn(u, v, 310);
        (grau(0.5 + 0.8 * k + if kachel(u, v, 128, 313) > 0.3 { 0.12 } else { 0.0 }), 0.5 + kachel(u, v, 128, 314))
    })), 0.97, 0.0));
    // (13: its number stays)
    v.push(mit(None, 0.9, 0.0));
    v.push(tafelbild());
    v.push(mit(None, 0.32, 0.0));
    v.push(laubwerk());
    v.push(zaunbild());
    v.push(super::zierde::spurenbild());
    // (BAU: bild_land/mod.rs puts the family there)
    v.push(mit(None, 0.85, 0.0));
    // ---- timber: grain along it, cracks, here and there a peg
    v.push(mit(Some(fein(1.5, 0.80, 2.2, NAH, |u, v| {
        let mas = 0.5 * kachel((u * 1.0).br(), v, 64, 320) + 0.35 * kachel(u, (v * 2.0).br(), 128, 321) + 0.4 * kachel(u, v, 9, 322);
        let mas = mas + 0.5 * kachel((u * 0.125).br(), v, 128, 323);
        let riss = kachel((u * 0.25).br(), v, 40, 324) > 0.36;
        (grau(0.50 + 0.55 * mas - if riss { 0.28 } else { 0.0 }), if riss { 0.0 } else { 0.8 + 0.5 * mas })
    })), 0.85, 0.0));
    // ---- blocks: courses of 0.4 m, 0.8 m long, broad joints with sloping edges
    v.push(mit(Some(fein(1.6, 0.55, 5.0, [60.0, 210.0], |u, v| {
        let y = v * 4.0;
        let r = y as i64;
        let x = u * 2.0 + 0.5 * (r & 1) as f64;
        let (p, q) = (x.br(), y.br());
        let t = wurf(x as i64 % 2, r, 330);
        // (m from the joint)
        let d = (p.min(1.0 - p) * 0.8).min(q.min(1.0 - q) * 0.4);
        let h = clamp((d - 0.006) / 0.026, 0.0, 1.0);
        let k = korn(u, v, 331);
        (grau(0.50 + 0.10 * t + 0.30 * k - 0.24 * (1.0 - h)), 1.6 * h + 0.25 * k)
    })), 0.92, 0.0));
    // ---- plain tiles, 0.16 m broad, a course every 0.16 m, each with a round end that lies over the joint of the two below
    // (its courses are finer than a dot of the picture from 80 m on: past that they make rings)
    v.push(mit(Some(fein(1.28, 0.85, 3.0, [50.0, 170.0], |u, v| {
        // (v runs down the picture: down the roof; a tile's end is its lower edge)
        const Q: f64 = 8.0;
        let ziegel = |r: i64| -> (f64, f64, f64) {
            let x = u * 8.0 + 0.5 * (r & 1) as f64;
            let q = v * Q - r as f64;
            let p = 2.0 * (x.br() - 0.5);
            // (how far its round end reaches here)
            (q, 1.0 + 0.42 * sqrt((1.0 - p * p).max(0.0)), wurf(x as i64 % 8, r.rem_euclid(Q as i64), 340))
        };
        let r = (v * Q) as i64;
        // (the course above lies on this one as far down as its ends reach)
        let (oq, ob, ot) = ziegel(r - 1);
        let (q, t, tief) = if oq < ob { (oq, ot, ob - oq) } else { let (q, b, t) = ziegel(r); (q, t, b - q) };
        let fuge = ((u * 8.0 + 0.5 * (if oq < ob { r - 1 } else { r } & 1) as f64).br() - 0.5).abs() > 0.475;
        let schatten = if oq >= ob && oq - ob < 0.16 { 0.30 } else { 0.0 };
        (grau(0.42 + 0.22 * t + 0.05 * q + 0.10 * korn(u, v, 341) - schatten - if fuge { 0.16 } else { 0.0 } - if tief < 0.07 { 0.10 } else { 0.0 }), if fuge { 0.1 } else { 0.25 + 0.5 * q })
    })), 0.94, 0.0));
    // ---- dressed stone: grain, the chisel's slanting strokes, a joint every metre, pits
    v.push(mit(Some(fein(2.0, 0.42, 0.9, NAH, |u, v| {
        let k = korn(u, v, 350);
        let x = u * 2.0;
        let p = x.br();
        let t = wurf(x as i64 % 2, 0, 353);
        let hieb = kachel((u + 0.35 * v).br(), (v * 0.5).br(), 64, 354);
        let loch = kachel(u, v, 96, 355) > 0.41;
        if p < 0.012 { (grau(0.30), 0.0) } else { (grau(0.45 + 0.10 * t + 0.40 * k + 0.10 * hieb - if loch { 0.16 } else { 0.0 }), 1.0 + 0.45 * hieb + 0.35 * k - if loch { 0.7 } else { 0.0 }) }
    })), 0.90, 0.0));
    // ---- steel plates: 1.5 m high, 3 m long, each course aside, rivets along their edges, rust that runs down from them
    v.push(mit(Some(fein(3.0, 0.50, 1.6, [70.0, 260.0], |u, v| {
        let y = v * 2.0;
        let r = y as i64;
        let x = (u + 0.5 * (r & 1) as f64).br();
        let q = y.br();
        // (m from the plate's edges)
        let (dx, dy) = (x.min(1.0 - x) * 3.0, q.min(1.0 - q) * 1.5);
        let stoss = dx < 0.012 || dy < 0.012;
        let niet = |a: f64, l: f64| { let d = (l * 10.0).br() - 0.5; let e = (a - 0.05) * 10.0; d * d + e * e < 0.06 };
        let n = niet(dy, u * 3.0) || niet(dx, v * 3.0);
        let k = korn(u, v, 360);
        let rost = (kachel(u, v, 90, 363) - 0.18).max(0.0) * (1.0 - q) + (0.10 - dy).max(0.0) * 1.2 * (kachel(u, 0.0, 60, 364) + 0.3).max(0.0);
        let g = 0.50 + 0.22 * k - if stoss { 0.20 } else { 0.0 } + if n { 0.07 } else { 0.0 };
        ([g + 0.30 * rost, g - 0.35 * rost, g - 0.65 * rost], if stoss { 0.0 } else if n { 1.0 } else { 0.55 + 0.12 * kachel(u, v, 9, 365) })
    })), MATT, 0.05));
    // ---- concrete as it left its panels: 1.5 x 0.75 m, joints that stand out, a tie hole near each corner, the boards' grain, pores
    v.push(mit(Some(fein(3.0, 0.42, 1.3, NAH, |u, v| {
        let (x, y) = (u * 2.0, v * 4.0);
        let (p, q) = (x.br(), y.br());
        let t = wurf(x as i64 % 2, y as i64 % 4, 370);
        let k = korn(u, v, 371);
        let grat = p.min(1.0 - p) * 1.5 < 0.008 || q.min(1.0 - q) * 0.75 < 0.008;
        let (a, b) = ((p.min(1.0 - p)) * 1.5 - 0.30, (q.min(1.0 - q)) * 0.75 - 0.19);
        let anker = a * a + b * b < 0.0007;
        let pore = kachel(u, v, 128, 374) > 0.42;
        let mas = kachel(u, (v * 0.5).br(), 128, 375);
        (grau(0.46 + 0.10 * t + 0.48 * k + 0.05 * mas - if grat { 0.14 } else { 0.0 } - if anker { 0.34 } else { 0.0 } - if pore { 0.16 } else { 0.0 }), if anker { 0.0 } else if grat { 1.0 } else if pore { 0.35 } else { 0.72 + 0.10 * mas })
    })), 0.90, 0.0));
    // ---- hollow bricks: 0.5 x 0.25 m, thin beds, their faces grooved upright
    v.push(mit(Some(fein(1.0, 0.70, 1.5, NAH, |u, v| {
        let y = v * 4.0;
        let r = y as i64;
        let x = u * 2.0 + 0.5 * (r & 1) as f64;
        let (p, q) = (x.br(), y.br());
        let t = wurf(x as i64 % 2, r, 380);
        let rille = ((p * 14.0).br() - 0.5).abs() < 0.17;
        let k = 0.10 * kachel(u, v, 128, 381);
        let fuge = p < 0.014 || q < 0.045;
        if fuge { ([0.64, 0.68, 0.70], 0.25) } else { (grau(0.42 + 0.15 * t + k - if rille { 0.09 } else { 0.0 }), if rille { 0.45 } else { 1.0 }) }
    })), 0.93, 0.0));
    // ---- rubble that fell: lumps of two sizes, dust between them
    v.push(mit(Some(fein(2.6, 0.72, 4.0, NAH, |u, v| {
        let (d, w) = steine(u, v, 9, 390);
        let (e, z) = steine(u, v, 27, 393);
        let k = korn(u, v, 396);
        // (bricks, plaster, mortar)
        let farbe = |w: f64| if w < 0.42 { [0.62, 0.42, 0.36] } else if w < 0.70 { [0.66, 0.65, 0.62] } else { [0.46, 0.45, 0.43] };
        let gross = w > 0.70 && d > 0.10;
        let staub = 0.46 + 0.5 * kachel(u, v, 13, 398);
        let (c, h) = if gross { (farbe((w - 0.70) / 0.30), 0.5 + (2.2 * d).min(1.0)) } else if e > 0.10 && z > 0.48 { (farbe((z - 0.48) / 0.52), 0.2 + (1.2 * e).min(0.6)) } else { ([staub, 0.975 * staub, 0.94 * staub], 0.15 + 0.3 * k) };
        (c.map(|c| c + 0.35 * k), h)
    })), 0.97, 0.0));
    // ---- panes: 0.6 m broad, 1.2 m long, each over the next, bars of white metal, algae at their edges
    v.push(mit(Some(fein(2.4, 0.95, 1.8, [70.0, 260.0], |u, v| {
        let (x, y) = (u * 4.0, v * 2.0);
        let (p, q) = (x.br(), y.br());
        let t = wurf(x as i64 % 4, y as i64 % 2, 400);
        let rand = p.min(1.0 - p) * 0.6;
        let stab = rand < 0.022;
        let k = korn(u, v, 401);
        let alge = (0.10 - rand).max(0.0) * 1.6 + (0.10 - (1.0 - q) * 1.2).max(0.0) * 1.4;
        if stab { (grau(0.86), 1.0) } else if (1.0 - q) * 1.2 < 0.012 { (grau(0.66), 0.5) } else { let g = 0.40 + 0.16 * t + 0.25 * k; ([g - alge, g - 0.35 * alge, g - 1.2 * alge], 0.3) }
    })), 0.16, 0.0));
    // ---- rooms: the sky's light does not reach every corner of them, a part of it is theirs
    let raum = |f: Option<Fein>| Stoffbild { farbe: [0.80; 3], rau: RAUMRAU, leuchtet: RAUMLICHT, fein: f, ..Stoffbild::wie(0) };
    v.push(raum(None));
    // ---- boards 16 cm wide, laid one behind the other, their nails, where people walk
    v.push(raum(Some(fein(2.56, 1.0, 1.2, NAH, |u, v| {
        let x = u * 16.0;
        let r = x as i64;
        let y = v * 1.0 + wurf(r, 0, 410);
        let t = wurf(r, y as i64 & 1, 411);
        let q = y.br();
        let mas = 0.55 * kachel((u * 8.0).br(), (v * 0.5).br(), 128, 412) + 0.30 * kachel(u, v, 32, 413);
        let nagel = (q - 0.012).abs() < 0.004 && ((x.br() - 0.25).abs() < 0.03 || (x.br() - 0.75).abs() < 0.03);
        if x.br() < 0.05 || q < 0.005 { (grau(0.14), 0.0) } else if nagel { (grau(0.25), 0.8) } else { (grau(0.30 + 0.30 * t + 0.36 * mas), 1.0) }
    }))));
    // ---- tiles of 20 cm, their joints, one or the other darker
    v.push(raum(Some(fein(1.6, 0.9, 1.4, NAH, |u, v| {
        let (x, y) = (u * 8.0, v * 8.0);
        let (p, q) = (x.br(), y.br());
        let t = wurf(x as i64, y as i64, 420);
        let d = p.min(1.0 - p).min(q.min(1.0 - q)) * 0.2;
        if d < 0.004 { (grau(0.22), 0.0) } else { (grau(0.46 + 0.12 * t + 0.16 * korn(u, v, 421)), (d / 0.008).min(1.0)) }
    }))));
    // ---- concrete, smoothed by hand: clouds, stains, a joint every three metres, a few cracks
    v.push(raum(Some(fein(3.0, 0.9, 0.8, NAH, |u, v| {
        let wolke = kachel(u, v, 3, 430) * 0.5 + kachel(u, v, 7, 431) * 0.3 + kachel(u, v, 19, 432) * 0.2;
        let riss = (kachel(u, v, 5, 433) + 0.35 * kachel(u, v, 23, 434) - 0.675).abs();
        let fleck = (kachel(u, v, 11, 435) - 0.80).max(0.0) * 2.2;
        if u < 0.004 || v < 0.004 { (grau(0.15), 0.0) } else if riss < 0.004 && wolke > 0.45 { (grau(0.24), 0.3) } else { (grau(0.24 + 0.42 * wolke + 0.20 * korn(u, v, 436) - fleck), 1.0) }
    }))));
    v
}

/// M 3
/// how rough RAUM and its floors are: they are known by that
pub const RAUMRAU: f32 = 0.92;
/// how much RAUM shines by day
pub const RAUMLICHT: [f32; 3] = [0.33, 0.315, 0.29];

pub fn fensterstoffe() -> Vec<Stoffbild> {
    let b = rahmen::blatt(2048);
    let mut f = Stoffbild::bild(b.n, b.rgba());
    (f.relief, f.raeume, f.rau) = (Some((b.n, b.normalen(rahmen::TEILE, &rahmen::meter))), Some([rahmen::TEILE as u32; 2]), 0.6);
    let b = raeume::blatt(2048);
    let mut i = Stoffbild::bild(b.n, b.rgba());
    i.raeume = Some([0; 2]);
    vec![f, i]
}

/// what of a fence is a sheet with holes: pales, wire, barbed wire, iron bars, one row over the other (each 128 texels high)
fn zaunbild() -> Stoffbild {
    const N: usize = 512;
    let mut p = vec![255u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (r, h) = (y / 128, 1.0 - (y % 128) as f64 / 127.0);
            let u = x as f64 / N as f64;
            let nahe = |v: f64, je: f64, halb: f64| { let q = (v * je).br(); (q - 0.5).abs() * 2.0 < halb };
            let (da, c) = match r {
                0 => {
                    // (15 pales on 2 m, pointed; two rails)
                    let q = ((u * 15.0).br() - 0.5).abs();
                    let latte = q < 0.34 && h < 0.97 - 0.22 * q;
                    let t = wurf((u * 15.0) as i64, 0, 350);
                    (latte || (h - 0.24).abs() < 0.045 || (h - 0.72).abs() < 0.045, if latte { [0.50 + 0.10 * t, 0.46 + 0.09 * t, 0.40 + 0.08 * t] } else { [0.40, 0.36, 0.31] })
                }
                1 => {
                    // (lozenges of wire, a wire along the top and the bottom)
                    let (a, b) = (u * 20.0 + h * 15.0, u * 20.0 - h * 15.0 + 40.0);
                    (nahe(a, 1.0, 0.13) || nahe(b, 1.0, 0.13) || h > 0.975 || h < 0.02, [0.42, 0.50, 0.44])
                }
                2 => {
                    // (three wires with barbs, slanting posts by the posts themselves)
                    let z = [0.15, 0.52, 0.9].iter().any(|w| (h - w).abs() < 0.035);
                    let dorn = [0.15, 0.52, 0.9].iter().any(|w| (h - w).abs() < 0.12) && ((u * 14.0).br() - 0.5).abs() < 0.035;
                    (z || dorn, [0.46, 0.46, 0.45])
                }
                _ => (nahe(u, 14.0, 0.26) && h < 0.99 || (h - 0.93).abs() < 0.035 || (h - 0.10).abs() < 0.03, [0.13, 0.14, 0.15]),
            };
            let i = (y * N + x) * 4;
            for k in 0..3 {
                p[i + k] = (c[k] * 255.0) as u8;
            }
            p[i + 3] = if da { 255 } else { 0 };
        }
    }
    let mut s = Stoffbild::bild(N, p);
    (s.maske, s.beidseitig, s.rau) = (true, true, 0.7);
    s
}

/// a hedge's leaves: one over the other until nothing shows between them
fn laubwerk() -> Stoffbild {
    let mut s = Stoffbild::bild(256, super::baeume::hecke());
    s.rau = 0.9;
    s
}

fn lin(c: f64) -> f64 {
    c * c
}

/// the mean of n x n places in a texel, in the light's own numbers
fn mittel(n: usize, f: impl Fn(f64, f64) -> Texel) -> Texel {
    let mut s = [0.0; 5];
    for a in 0..n {
        for b in 0..n {
            let t = f((a as f64 + 0.5) / n as f64, (b as f64 + 0.5) / n as f64);
            for k in 0..3 {
                s[k] += lin(t.0[k]);
            }
            s[3] += t.1;
            s[4] += t.2;
        }
    }
    let m = 1.0 / (n * n) as f64;
    ([sqrt(s[0] * m), sqrt(s[1] * m), sqrt(s[2] * m)], s[3] * m, s[4] * m)
}

/// a picture, how rough it is, what of it can be lit: painted by `f(x, y)` in texels
struct Atlas {
    n: usize,
    rgba: Vec<u8>,
    glanz: Vec<u8>,
    licht: Vec<u8>,
}

impl Atlas {
    fn neu(n: usize) -> Atlas {
        Atlas { n, rgba: vec![255; n * n * 4], glanz: vec![255; n * n], licht: vec![0; n * n * 4] }
    }

    fn setzen(&mut self, x: usize, y: usize, t: Texel, hell: f64) {
        let i = (y * self.n + x) * 4;
        for k in 0..3 {
            self.rgba[i + k] = (clamp(t.0[k], 0.0, 1.0) * 255.0 + 0.5) as u8;
            self.licht[i + k] = (clamp(t.2 * hell * [1.0, 0.80, 0.50][k] * (0.35 + 0.9 * t.0[k]), 0.0, 1.0) * 255.0) as u8;
        }
        self.glanz[i / 4] = (clamp(t.1, 0.04, 1.0) * 255.0) as u8;
    }

    fn fertig(self) -> Stoffbild {
        // (both at half the size)
        let h = self.n / 2;
        let (mut g, mut l) = (vec![255u8; h * h * 4], vec![255u8; h * h * 4]);
        for y in 0..h {
            for x in 0..h {
                let q = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| (2 * y + b) * self.n + 2 * x + a);
                let i = (y * h + x) * 4;
                g[i + 1] = (q.iter().map(|&k| self.glanz[k] as u32).sum::<u32>() / 4) as u8;
                (g[i], g[i + 2]) = (255, 0);
                for k in 0..3 {
                    l[i + k] = (q.iter().map(|&p| self.licht[p * 4 + k] as u32).sum::<u32>() / 4) as u8;
                }
            }
        }
        let mut s = Stoffbild::bild(self.n, self.rgba);
        s.rau = 1.0;
        s.glanz = Some((h, g));
        s.licht = Some((h, l));
        s
    }
}

fn tafelbild() -> Stoffbild {
    let mut a = Atlas::neu(1024);
    for r in 0..8 {
        for s in 0..8 {
            for y in 0..128 {
                for x in 0..128 {
                    let t = mittel(2, |p, q| fenster::tafel(s, r, (x as f64 + p) / 128.0, 1.0 - (y as f64 + q) / 128.0));
                    a.setzen(s * 128 + x, r * 128 + y, t, 1.0);
                }
            }
        }
    }
    a.fertig()
}

// ---- storeys as pictures

/// a storey's picture: its atlas (0 .. 5), its row
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reihe(pub u8, pub u8);

pub const FELDER: usize = 32;
const HOCH: usize = 32;

impl Reihe {
    pub fn stoff(self) -> Stoff {
        Stoff(5 + self.0 / 3, self.0 % 3)
    }

    /// (bays from the picture's edge, 0 the storey's foot .. 1 its top)
    #[inline]
    pub fn an(self, feld: f32, hoch: f32) -> [f32; 2] {
        [feld / FELDER as f32, (self.1 as f32 + 1.0 - 0.008 - hoch * 0.984) / 32.0]
    }
}

/// which picture shows it, and in which of its colours the wall then is (a rare one takes the nearest there is)
pub fn reihe(a: Art, f: Fassade, farbe: u8) -> (Reihe, u8) {
    use Fassade as F;
    let k = farbe & 15;
    let r = |a: u8, n: u8, k: u8| (Reihe(a, n), k);
    match (a, f) {
        (Art::Klein | Art::Stall, F::Putz) => r(0, k, k),
        (Art::Hoch, F::Putz) => r(0, 16 + k, k),
        (Art::Zwei, F::Putz) => r(1, k, k),
        (Art::Modern, F::Putz) => r(1, 16 + k, k),
        (Art::Klein | Art::Hoch, F::Backstein) => r(2, k / 2, k),
        (Art::Zwei | Art::Modern | Art::Band | Art::Platte | Art::Loggia, F::Backstein) => r(2, 8 + k / 2, k),
        (Art::Klein | Art::Hoch, F::Klinker) => r(2, 16 + k / 2, k),
        (Art::Zwei | Art::Modern, F::Klinker) => r(2, 24 + k / 2, k),
        (_, F::Fachwerk) => r(3, k / 2, k),
        (Art::Hoch | Art::Zwei | Art::Modern | Art::Band, F::Sandstein) => r(3, 8 + k / 4, k),
        (Art::Klein | Art::Stall, F::Sandstein) => r(3, 12 + k / 4, k),
        (Art::Klein | Art::Hoch | Art::Zwei | Art::Modern | Art::Stall, F::Bruchstein) => r(3, 16 + k / 4, k),
        (Art::Stall, F::Holz) => r(5, 30, 6),
        (_, F::Holz) => r(3, 20 + k / 2, k),
        (_, F::Schindeln) => r(3, 28 + k / 4, k),
        (Art::Loggia, F::Platte | F::Beton | F::Putz | F::Klinker) if f != F::Beton => { let k = if f == F::Platte { k } else { 12 }; r(4, 8 + k / 2, k) }
        (_, F::Platte) => r(4, k / 2, k),
        (Art::Zwei | Art::Modern | Art::Klein | Art::Hoch | Art::Loggia | Art::Platte, F::Beton) => r(4, 20 + k / 4, k),
        (Art::Band | Art::Glas, F::Beton) => r(4, 16 + k / 4, k),
        (_, F::Glas) => r(4, 24 + k / 4, k),
        (Art::Band | Art::Glas | Art::Platte, F::Putz) => if k < 4 { r(4, 28, 0) } else { r(4, 29, 4) },
        (Art::Band | Art::Glas | Art::Platte | Art::Loggia, F::Klinker) => if k < 8 { r(4, 30, 2) } else { r(4, 31, 10) },
        (Art::Werk | Art::Blech, F::Backstein | F::Klinker) => if f == F::Backstein { r(5, k / 8, k / 8 * 8) } else { r(5, 2 + k / 8, k / 8 * 8) },
        (Art::Werk | Art::Blech, F::Beton) => r(5, 4 + k / 8, k / 8 * 8),
        (Art::Werk | Art::Blech, F::Putz) => r(5, 6 + k / 8, k / 8 * 8),
        (_, F::Blech) => r(5, 8 + k / 2, k),
        (Art::Kirche, F::Backstein | F::Klinker) => r(5, 16 + k / 8, k / 8 * 8),
        (Art::Kirche | Art::Glas | Art::Platte | Art::Loggia | Art::Werk | Art::Blech, F::Sandstein) => r(5, 18 + k / 8, k / 8 * 8),
        (Art::Kirche | Art::Glas | Art::Platte | Art::Loggia | Art::Werk | Art::Blech | Art::Band, F::Bruchstein) => r(5, 20 + k / 8, k / 8 * 8),
        (Art::Kirche, F::Beton) => r(5, 4 + k / 8, k / 8 * 8),
        (Art::Kirche, F::Putz) => r(5, 22 + k / 8, k / 8 * 8),
        (Art::Stall, F::Backstein | F::Klinker) => r(5, 31, 8),
        (Art::Stall, F::Beton) => r(4, 20 + k / 4, k),
        (Art::Glas, F::Backstein) => r(2, 8 + k / 2, k),
        (Art::Turm | Art::Ohne, _) => r(0, k, k),
        (Art::Loggia, _) => r(4, 8 + k / 2, k),
    }
}

/// the shop fronts' row
pub fn ladenreihe(k: u32) -> Reihe {
    Reihe(5, 24 + (k % 6) as u8)
}

/// what the rows of an atlas are
fn inhalt(atlas: u8, r: u8) -> Option<(Art, Fassade, u8)> {
    use Fassade as F;
    Some(match (atlas, r) {
        (0, 0..=15) => (Art::Klein, F::Putz, r),
        (0, _) => (Art::Hoch, F::Putz, r - 16),
        (1, 0..=15) => (Art::Zwei, F::Putz, r),
        (1, _) => (Art::Modern, F::Putz, r - 16),
        (2, 0..=7) => (Art::Hoch, F::Backstein, 2 * r),
        (2, 8..=15) => (Art::Zwei, F::Backstein, 2 * (r - 8)),
        (2, 16..=23) => (Art::Hoch, F::Klinker, 2 * (r - 16)),
        (2, _) => (Art::Zwei, F::Klinker, 2 * (r - 24)),
        (3, 0..=7) => (Art::Klein, F::Fachwerk, 2 * r),
        (3, 8..=11) => (Art::Hoch, F::Sandstein, 4 * (r - 8)),
        (3, 12..=15) => (Art::Klein, F::Sandstein, 4 * (r - 12)),
        (3, 16..=19) => (Art::Klein, F::Bruchstein, 4 * (r - 16)),
        (3, 20..=27) => (Art::Klein, F::Holz, 2 * (r - 20)),
        (3, _) => (Art::Klein, F::Schindeln, 4 * (r - 28)),
        (4, 0..=7) => (Art::Platte, F::Platte, 2 * r),
        (4, 8..=15) => (Art::Loggia, F::Platte, 2 * (r - 8)),
        (4, 16..=19) => (Art::Band, F::Beton, 4 * (r - 16)),
        (4, 20..=23) => (Art::Zwei, F::Beton, 4 * (r - 20)),
        (4, 24..=27) => (Art::Glas, F::Glas, 4 * (r - 24)),
        (4, 28..=29) => (Art::Band, F::Putz, 4 * (r - 28)),
        (4, _) => (Art::Band, F::Klinker, 2 + 8 * (r - 30)),
        (5, 0..=1) => (Art::Werk, F::Backstein, 8 * r),
        (5, 2..=3) => (Art::Werk, F::Klinker, 8 * (r - 2)),
        (5, 4..=5) => (Art::Werk, F::Beton, 8 * (r - 4)),
        (5, 6..=7) => (Art::Werk, F::Putz, 8 * (r - 6)),
        (5, 8..=15) => (Art::Blech, F::Blech, 2 * (r - 8)),
        (5, 16..=17) => (Art::Kirche, F::Backstein, 8 * (r - 16)),
        (5, 18..=19) => (Art::Kirche, F::Sandstein, 8 * (r - 18)),
        (5, 20..=21) => (Art::Kirche, F::Bruchstein, 8 * (r - 20)),
        (5, 22..=23) => (Art::Kirche, F::Putz, 8 * (r - 22)),
        (5, 30) => (Art::Stall, F::Holz, 6),
        (5, 31) => (Art::Stall, F::Backstein, 8),
        _ => return None,
    })
}

/// the beams of a bay of a timbered storey: from, to (shares of the bay and the storey), how broad (m); `n` how many
pub fn balken(feld: u32) -> [([f32; 4], f32); 11] {
    let w = feld.wrapping_mul(0x9E37_79B9) >> 24;
    let m = fenster::masse(Art::Klein);
    let (l, r) = (0.5 - m.halb - 0.035, 0.5 + m.halb + 0.035);
    let null = ([0.0f32; 4], 0.0f32);
    [
        ([0.0, 0.035, 1.0, 0.035], 0.20),
        ([0.0, 0.965, 1.0, 0.965], 0.19),
        ([0.0, 0.035, 0.0, 0.965], 0.19),
        ([l, 0.035, l, 0.965], 0.15),
        ([r, 0.035, r, 0.965], 0.15),
        ([0.0, m.unten - 0.035, 1.0, m.unten - 0.035], 0.15),
        ([l, m.oben + 0.035, r, m.oben + 0.035], 0.14),
        // (a brace beside the window, a cross under it)
        if w % 3 == 0 { ([0.03, 0.06, l - 0.02, 0.93], 0.15) } else { null },
        if w % 3 == 1 { ([0.97, 0.06, r + 0.02, 0.93], 0.15) } else { null },
        if w % 5 < 2 { ([l, 0.05, r, m.unten - 0.05], 0.12) } else { null },
        if w % 5 < 2 { ([l, m.unten - 0.05, r, 0.05], 0.12) } else { null },
    ]
}

/// the timber's colour (farben.rs) for a colour of the walls
pub fn balkenfarbe(farbe: u8) -> [f64; 3] {
    [[0.25, 0.18, 0.13], [0.36, 0.23, 0.15], [0.20, 0.16, 0.14], [0.40, 0.18, 0.13]][(farbe / 2) as usize & 3]
}

/// shutters beside the windows: which of their pictures
pub fn laeden(a: Art, f: Fassade, farbe: u8) -> Option<u8> {
    (a == Art::Klein && matches!(f, Fassade::Putz | Fassade::Bruchstein) && farbe % 3 != 1).then_some([0, 1, 2, 3, 0, 1][farbe as usize % 6])
}

/// what hangs in a bay's window, whether its lamp is on in the evening, its number: the pictures of storeys and the windows near by ask the same
#[derive(Clone, Copy, Debug)]
pub struct Bucht {
    /// raeume.rs, row 0
    pub tuch: Option<u8>,
    pub an: bool,
    pub samen: u8,
}

pub fn bucht(r: Reihe, feld: u32) -> Bucht {
    let feld = (feld % FELDER as u32) as i64;
    let w = |k: u64| wurf(feld, r.1 as i64, k + r.0 as u64);
    let samen = (w(350) * 256.0) as u8;
    let tuch = match inhalt(r.0, r.1).map(|i| i.0) {
        // (blinds here and there: from the air a tower of glass with many of them is a chequerboard)
        Some(Art::Band) => (samen & 7 == 0).then_some(6),
        Some(Art::Glas) => (samen & 15 == 0).then_some(6),
        Some(Art::Werk | Art::Blech | Art::Kirche | Art::Stall) => None,
        // (one dwelling in five has nothing in it)
        _ => [Some(1u8), Some(4), None, Some(3), Some(2), Some(0), None, Some(5), Some(7), Some(4)][(w(330) * 10.0) as usize % 10],
    };
    Bucht { tuch, an: w(340) < 0.42, samen }
}

/// a picture whose panes are open (alpha 0), its colours in the light's numbers and premultiplied, with the light of its lamps
struct Offen {
    n: usize,
    px: Vec<[f32; 4]>,
    licht: Vec<u8>,
}

impl Offen {
    fn setzen(&mut self, x: usize, y: usize, c: [f32; 4], licht: [f32; 3]) {
        self.px[y * self.n + x] = c;
        for (k, l) in licht.into_iter().enumerate() {
            self.licht[(y * self.n + x) * 4 + k] = (l.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }

    fn fertig(self) -> Stoffbild {
        let tafel: Vec<u8> = (0..=4095).map(|i| { let v = i as f32 / 4095.0; let e = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * landstrich::math::powf(v, 1.0 / 2.4) - 0.055 }; (e * 255.0 + 0.5) as u8 }).collect();
        let rgba: Vec<u8> = self.px.iter().flat_map(|p| { let e = |v: f32| tafel[(v.clamp(0.0, 1.0) * 4095.0 + 0.5) as usize]; [e(p[0]), e(p[1]), e(p[2]), (p[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8] }).collect();
        let h = self.n / 2;
        let mut l = vec![255u8; h * h * 4];
        for y in 0..h {
            for x in 0..h {
                for k in 0..3 {
                    l[(y * h + x) * 4 + k] = ([(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| self.licht[((2 * y + b) * self.n + 2 * x + a) * 4 + k] as u32).sum::<u32>() / 4) as u8;
                }
            }
        }
        let mut s = Stoffbild::bild(self.n, rgba);
        (s.rau, s.licht, s.raeume) = (0.9, Some((h, l)), Some([FELDER as u32; 2]));
        s
    }
}

/// an atlas of storeys
fn geschosse(atlas: u8) -> Stoffbild {
    const N: usize = 1024;
    let mut a = Offen { n: N, px: vec![[0.0; 4]; N * N], licht: vec![0; N * N * 4] };
    // (the windows as near by, at half the size; what hangs in them)
    let (fenster_, tuch) = (rahmen::blatt(1024), raeume::vorhaenge(512));
    let auf = |c: [f64; 3]| -> [f32; 4] { let c = c.map(|v| pinsel::lin(v as f32)); [c[0], c[1], c[2], 1.0] };
    // (a lamp's light through a pane, through cloth)
    const LAMPE: [f32; 3] = [0.62, 0.36, 0.15];
    for r in 0..32u8 {
        let Some((art, f, farbe)) = inhalt(atlas, r) else {
            // ---- a shop front: posts, panes, the board over them
            let k = r as usize;
            let zelle = rahmen::SCHAUFENSTER[k % 4];
            for y in 0..HOCH {
                for x in 0..N {
                    let mut s = [0.0f32; 4];
                    let mut hell = 0.0;
                    for q in 0..9 {
                        let (u, v) = ((x as f32 + (q % 3) as f32 / 3.0 + 0.17) / 32.0, 1.0 - (y as f32 + (q / 3) as f32 / 3.0 + 0.17) / HOCH as f32);
                        // (a front is 4 m wide, a stone post between two)
                        let u = (u * 0.72).br();
                        let schild = [[0.24, 0.30, 0.26], [0.46, 0.20, 0.15], [0.22, 0.26, 0.34], [0.74, 0.72, 0.66], [0.52, 0.42, 0.26], [0.34, 0.35, 0.36]][(k + (x as f64 / 32.0 * 0.72) as usize * 5) % 6];
                        let c = if v > 0.93 { auf([0.66, 0.64, 0.58]) }
                        else if v > 0.77 { auf(if (0.12..0.88).contains(&u) { schild } else { [0.62, 0.60, 0.55] }) }
                        else if !(0.05..=0.95).contains(&u) { auf([0.60, 0.58, 0.53]) }
                        else {
                            // (two panes to a front, goods behind them: a third of what is seen)
                            let q = ((u - 0.05) / 0.90 * 2.0).br();
                            let mut p = fenster_.an([zelle.0 as usize, zelle.1 as usize, rahmen::TEILE], q, v / 0.77, [0.02, 0.02]);
                            let ware = pinsel::mal([0.30, 0.22, 0.13], 0.35 * (1.0 - p[3]) * if v < 0.42 { 1.0 } else { 0.5 });
                            hell += 1.0 - p[3];
                            for k in 0..3 {
                                p[k] += ware[k] * 0.35;
                            }
                            p[3] += 0.35 * (1.0 - p[3]);
                            p
                        };
                        for i in 0..4 {
                            s[i] += c[i] / 9.0;
                        }
                    }
                    a.setzen(x, r as usize * HOCH + y, s, [0.85, 0.70, 0.46].map(|v| v * hell / 9.0));
                }
            }
            continue;
        };
        let wand = farben::wandfarbe(f, farbe);
        let m = fenster::masse(art);
        let hoehe = match art { Art::Klein | Art::Stall => 2.85, Art::Hoch => 3.5, Art::Werk => 6.5, Art::Blech => 7.0, Art::Kirche => 9.0, Art::Glas | Art::Band => 3.3, _ => 2.8 };
        let zelle = rahmen::fenster(art, farbe, f == Fassade::Fachwerk);
        let zelle = [zelle.0 as usize, zelle.1 as usize, rahmen::TEILE];
        let halb = [0.5 / 32.0 / 4.0 / (2.0 * m.halb).max(0.05), 0.5 / HOCH as f32 / 4.0 / (m.oben - m.unten).max(0.05)];
        // ---- the window with what frames it, once for each kind of cloth: what of it is solid, what the lamp lights, how much of the texel it covers
        let bild: Vec<([f32; 4], f32, f32)> = (0..9 * 32 * HOCH).map(|n| {
            let (v, y, x) = (n / (32 * HOCH), n % (32 * HOCH) / 32, n % 32);
            let (mut s, mut hell, mut deckt) = ([0.0f32; 4], 0.0, 0.0);
            const Q: usize = 4;
            for p in 0..Q * Q {
                let u = (x as f64 + ((p % Q) as f64 + 0.5) / Q as f64) / 32.0;
                let h = 1.0 - (y as f64 + ((p / Q) as f64 + 0.5) / Q as f64) / HOCH as f64;
                let Some(t) = umrahmt(art, f, farbe, m, hoehe, u, h) else { continue };
                deckt += 1.0;
                match t {
                    Teil::Stein(c) => { let c = auf(c); for i in 0..4 { s[i] += c[i]; } }
                    Teil::Laden(l, x, y) => { let c = fenster_.an([l.0 as usize, l.1 as usize, rahmen::TEILE], x, y, [0.03, 0.02]); for i in 0..4 { s[i] += c[i]; } }
                    // (it lies back in the wall: its lintel throws a shade on it, its sides a lesser one)
                    Teil::Scheibe(x, y, schatten) => {
                        let mut c = fenster_.an(zelle, x, y, halb);
                        let offen = 1.0 - c[3];
                        if v < 8 {
                            let t = tuch.an([v, 0, 8], x, y, [halb[0] * 0.5, halb[1] * 0.5]);
                            for i in 0..4 {
                                c[i] += 0.84 * t[i] * offen;
                            }
                            hell += offen * (1.0 - 0.6 * t[3]);
                        } else {
                            hell += offen;
                        }
                        for i in 0..3 {
                            s[i] += c[i] * schatten;
                        }
                        s[3] += c[3];
                    }
                }
            }
            let z = 1.0 / (Q * Q) as f32;
            (s.map(|v| v * z), hell * z, deckt * z)
        }).collect();
        let (holz, breit) = (balkenfarbe(farbe), m.feld as f64);
        for y in 0..HOCH {
            for x in 0..N {
                let feld = (x / 32) as u32;
                let b = bucht(Reihe(atlas, r), feld);
                let (t, hell, deckt) = bild[b.tuch.unwrap_or(8) as usize * 32 * HOCH + y * 32 + x % 32];
                let mut w = wand.map(|c| c * (1.0 + 0.05 * (wurf((x / 5) as i64, (y / 6) as i64, 331 + r as u64) - 0.5)));
                let h = 1.0 - (y as f64 + 0.5) / HOCH as f64;
                match f {
                    Fassade::Fachwerk => {
                        // (the beams, by how much of the texel they take)
                        let (px, py) = ((x % 32) as f64 + 0.5, h * HOCH as f64);
                        let mut da: f64 = 0.0;
                        for (nr, (s, b)) in balken(feld).iter().chain(&balken(feld + 1)[2..3]).enumerate() {
                            if *b <= 0.0 {
                                continue;
                            }
                            // (the next bay's post stands on this one's edge)
                            let ab = if nr == 11 { 32.0 } else { 0.0 };
                            let s = [s[0] as f64 * 32.0 + ab, s[1] as f64 * HOCH as f64, s[2] as f64 * 32.0 + ab, s[3] as f64 * HOCH as f64];
                            let (ex, ey) = (s[2] - s[0], s[3] - s[1]);
                            let t = clamp(((px - s[0]) * ex + (py - s[1]) * ey) / (ex * ex + ey * ey).max(1e-9), 0.0, 1.0);
                            let (dx, dy) = (px - s[0] - ex * t, py - s[1] - ey * t);
                            let halb = 0.5 * *b as f64 * 32.0 / breit;
                            da = da.max(clamp(halb + 0.5 - sqrt(dx * dx + dy * dy), 0.0, 1.0));
                        }
                        w = core::array::from_fn(|k| sqrt(lin(w[k]) * (1.0 - da) + lin(holz[k]) * da));
                    }
                    Fassade::Platte => {
                        // (the joints)
                        if y == HOCH - 1 || x % 32 == 0 {
                            w = w.map(|c| c * 0.80);
                        }
                    }
                    Fassade::Beton | Fassade::Glas if y == HOCH - 1 => w = w.map(|c| c * 0.88),
                    _ => {}
                }
                // (the shade under a sill that stands out, and beside what stands out at an old window)
                if m.halb > 0.0 && !matches!(f, Fassade::Blech | Fassade::Glas) {
                    let (d, unter) = ((((x % 32) as f64 + 0.5) / 32.0 - 0.5).abs() - m.halb as f64, (m.unten as f64 - h) * hoehe);
                    if d * breit < 0.10 && unter > 0.08 && unter < 0.30 {
                        w = w.map(|c| c * 0.84);
                    }
                }
                let w = auf(w);
                a.setzen(x, r as usize * HOCH + y, core::array::from_fn(|k| w[k] * (1.0 - deckt) + t[k]), if b.an { LAMPE.map(|v| v * hell) } else { [0.0; 3] });
            }
        }
    }
    a.fertig()
}

/// what a place of a bay's picture is, where it is not the wall
enum Teil {
    /// a surround, a sill: its colour (sRGB)
    Stein([f64; 3]),
    /// a shutter, where in it
    Laden(rahmen::Zelle, f32, f32),
    /// the window itself: where in it, how much of the light its reveal leaves it
    Scheibe(f32, f32, f32),
}

/// a place of a bay's picture: the window, its frame of stone, its sill, its shutters (None: the wall)
fn umrahmt(art: Art, f: Fassade, farbe: u8, m: fenster::Masse, hoehe: f64, u: f64, h: f64) -> Option<Teil> {
    let (halb, unten, oben, breit) = (m.halb as f64, m.unten as f64, m.oben as f64, m.feld as f64);
    let d = (u - 0.5).abs();
    if halb <= 0.0 {
        return None;
    }
    let bogen = |rund: f64| {
        // (its top is round, or flatly so)
        let x = d / halb;
        x < 1.0 && h < oben - rund * (1.0 - sqrt(1.0 - x * x))
    };
    let drin = match art {
        Art::Kirche => bogen(halb * breit / hoehe),
        Art::Werk => bogen(0.35 * halb * breit / hoehe),
        _ => d < halb && h < oben,
    };
    if drin && h > unten {
        let tief = match art { Art::Hoch | Art::Loggia => 0.52, Art::Klein | Art::Stall => 0.45, Art::Blech | Art::Glas => 0.0, _ => 0.34 };
        let ab = |m: f64, weit: f64| clamp(1.0 - m / weit, 0.0, 1.0);
        let s = (1.0 - tief * ab((oben - h) * hoehe, 0.42)) * (1.0 - 0.5 * tief * ab((halb - d) * breit, 0.16));
        return Some(Teil::Scheibe(((u - 0.5) / (2.0 * halb) + 0.5) as f32, ((h - unten) / (oben - unten)) as f32, (s * s) as f32));
    }
    let (rx, ry) = ((d - halb) * breit, if h > oben { (h - oben) * hoehe } else { (unten - h) * hoehe });
    let hell = Teil::Stein([0.80, 0.78, 0.71]);
    match (art, f) {
        (Art::Hoch, Fassade::Putz | Fassade::Backstein | Fassade::Klinker | Fassade::Sandstein) => {
            // (a surround, a small cornice on top)
            if h > unten - 0.03 && rx < 0.13 && ry < if h > oben { 0.24 } else { 0.10 } || (h > oben && ry > 0.14 && ry < 0.27 && rx < 0.24) { Some(hell) } else { None }
        }
        (Art::Kirche, _) => if h > unten - 0.02 && rx < 0.22 && h < oben + 0.02 && bogen_aussen(d, h, halb + 0.22 / breit, oben + 0.22 / hoehe, (halb * breit + 0.22) / hoehe) { Some(Teil::Stein([0.66, 0.62, 0.54])) } else { None },
        (Art::Zwei | Art::Modern, _) => if h < unten && ry < 0.09 && rx < 0.06 { Some(Teil::Stein([0.62, 0.61, 0.57])) } else { None },
        (Art::Klein, _) => {
            if let Some(l) = laeden(art, f, farbe) && rx > 0.03 && rx < 0.50 && h > unten && h < oben {
                return Some(Teil::Laden(rahmen::laden(l, farbe & 4 == 0), ((rx - 0.03) / 0.47) as f32, ((h - unten) / (oben - unten)) as f32));
            }
            if f != Fassade::Fachwerk && h < unten && ry < 0.08 && rx < 0.06 { Some(Teil::Stein([0.62, 0.60, 0.55])) } else { None }
        }
        _ => None,
    }
}

fn bogen_aussen(d: f64, h: f64, halb: f64, oben: f64, rund: f64) -> bool {
    let x = d / halb;
    x < 1.0 && h < oben - rund * (1.0 - sqrt(1.0 - x * x))
}

/// M 5, M 6
pub fn fassaden_a() -> Vec<Stoffbild> {
    vec![geschosse(0), geschosse(1), geschosse(2)]
}

pub fn fassaden_b() -> Vec<Stoffbild> {
    vec![geschosse(3), geschosse(4), geschosse(5)]
}

// ---- grounds

/// M 7
pub fn gruende() -> Vec<Stoffbild> {
    let misch = |a: [f64; 3], b: [f64; 3], k: f64| -> [f64; 3] { let k = clamp(k, 0.0, 1.0); core::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) };
    let mal = |c: [f64; 3], k: f64| c.map(|v| v * k);
    // (its picture, how rough; the finer pattern's metres are of this ground's own)
    let boden = |n: usize, m: f32, f: &dyn Fn(f64, f64) -> [f64; 3], fein: Option<Fein>| {
        let mut s = Stoffbild::malen(n, |u, v, _, _| f(u, v));
        s.fein = fein.map(|mut q| { q.mal *= m / farben::WEIT; q });
        s
    };
    let halme = |k: u64| fein(1.6, 0.55, 1.2, [35.0, 130.0], move |u, v| {
        let q = 0.6 * kachel(u, v, 128, k) + 0.5 * kachel(u, v, 57, k + 1) + 0.3 * kachel(u, v, 12, k + 2);
        ([0.5 + 0.6 * q, 0.5 + 0.55 * q, 0.5 + 0.5 * q], 0.5 + q)
    });
    let gras = |u: f64, v: f64, hell: f64| {
        let q = 0.5 * kachel(u, v, 5, 401) + 0.4 * kachel(u, v, 17, 402) + 0.35 * kachel(u, v, 61, 403) + 0.3 * kachel(u, v, 200, 404);
        mal(misch([0.395, 0.445, 0.265], [0.485, 0.515, 0.325], 0.5 + 0.9 * q), hell + 0.12 * q)
    };
    let steinig = |a: f64, b: f64, s: f32, st: f32, tief: f32, k: u64| fein(s, st, tief, [35.0, 130.0], move |u, v| {
        let (d, w) = steine(u, v, 24, k);
        let q = kachel(u, v, 128, k + 5);
        if d < a { (grau(0.30), 0.0) } else { (grau(0.42 + b * w + 0.2 * q), (d * 2.5).min(1.0)) }
    });
    let mut v = vec![
        // (the strip behind a pavement, the green in a street: the same blades as the lawn beside it, which is of the ground itself)
        { let mut s = boden(512, 50.0, &|u, v| gras(u, v, 1.0), None); s.fein = als_fein(S_RASEN, 50.0); s },
        // ---- a meadow: higher, with patches and what blooms in it
        boden(512, 50.0, &|u, v| {
            let q = kachel(u, v, 9, 420) + 0.6 * kachel(u, v, 31, 421);
            let bluete = wurf((u * 512.0) as i64, (v * 512.0) as i64, 422) > 0.985 && q > 0.1;
            if bluete { [0.70, 0.68, 0.48] } else { misch(gras(u, v, 0.97), [0.52, 0.51, 0.31], 0.35 + 0.8 * q) }
        }, Some(halme(430))),
        // ---- a garden: lawn, beds, a path of slabs
        boden(512, 25.0, &|u, v| {
            let q = kachel(u, v, 5, 440) + 0.35 * kachel(u, v, 19, 441);
            let g = gras(u, v, 1.02);
            if q > 0.30 {
                // (a bed: shrubs, between them small flowers)
                let (d, w) = steine(u, v, 60, 442);
                let c = misch([0.27, 0.34, 0.18], [0.37, 0.43, 0.23], w);
                let bluete = wurf((u * 512.0) as i64, (v * 512.0) as i64, 443) > 0.93 && w > 0.45;
                if bluete { [[0.62, 0.44, 0.46], [0.68, 0.62, 0.42], [0.60, 0.58, 0.60]][(w * 9.0) as usize % 3] } else { mal(c, if d < 0.12 { 0.78 } else { 1.0 }) }
            } else { misch(g, [0.44, 0.38, 0.29], (q - 0.27) * 26.0) }
        }, Some(halme(450))),
        // ---- beds of vegetables: rows across, a path between two beds
        boden(256, 10.0, &|u, v| {
            let beet = (u * 6.0).br();
            let q = kachel(u, v, 64, 460);
            if beet < 0.20 { return mal([0.52, 0.45, 0.36], 1.0 + 0.2 * q); }
            let sorte = wurf((u * 6.0) as i64, (v * 3.0) as i64, 461);
            let reihe = (beet * 4.0).br();
            let c = [[0.30, 0.42, 0.20], [0.40, 0.50, 0.30], [0.26, 0.36, 0.20], [0.44, 0.50, 0.24], [0.36, 0.30, 0.22]][(sorte * 5.0) as usize % 5];
            misch([0.38, 0.31, 0.24], c, (0.36 - (reihe - 0.5).abs()) * 9.0 + 2.0 * q)
        }, Some(halme(470))),
        // ---- setts
        boden(256, 20.0, &|u, v| {
            let q = 0.6 * kachel(u, v, 5, 480) + 0.4 * kachel(u, v, 23, 481) + 0.3 * kachel(u, v, 128, 482);
            mal([0.535, 0.515, 0.480], 1.0 + 0.16 * q)
        }, Some(fein(1.6, 0.75, 2.4, [40.0, 140.0], |u, v| {
            // (rows of ten centimetres, each stone a little its own)
            let y = v * 16.0;
            let r = y as i64;
            let x = u * 16.0 + 0.5 * (r & 1) as f64;
            let t = wurf(x as i64 % 16, r, 483);
            let (p, q) = ((x.br() - 0.5).abs(), (y.br() - 0.5).abs());
            if p > 0.44 || q > 0.44 { (grau(0.24), 0.0) } else { ([0.42 + 0.26 * t, 0.42 + 0.24 * t, 0.42 + 0.21 * t], 1.0 - 2.0 * p * p - 2.0 * q * q) }
        }))),
        // ---- slabs
        boden(256, 20.0, &|u, v| { let q = 0.6 * kachel(u, v, 5, 490) + 0.3 * kachel(u, v, 40, 491); mal([0.590, 0.580, 0.555], 1.0 + 0.12 * q) }, Some(fein(1.6, 0.50, 1.6, [40.0, 140.0], |u, v| {
            let y = v * 4.0;
            let x = u * 4.0 + 0.5 * (y as i64 & 1) as f64;
            let t = wurf(x as i64 % 4, y as i64, 492);
            if x.br() < 0.03 || y.br() < 0.03 { (grau(0.24), 0.0) } else { (grau(0.42 + 0.20 * t + 0.2 * kachel(u, v, 128, 493)), 1.0) }
        }))),
        // ---- asphalt: a seam between two lanes, here and there a mended piece, hardly darker (a large yard shows every repeat)
        boden(512, 20.0, &|u, v| {
            let q = 0.5 * kachel(u, v, 4, 500) + 0.3 * kachel(u, v, 21, 501) + 0.25 * kachel(u, v, 160, 502);
            let naht = if (u * 4.0).br() < 0.006 { 0.94 } else { 1.0 };
            let flick = [[0.13f64, 0.21, 0.075, 0.11], [0.62, 0.70, 0.12, 0.045]].iter().any(|r| (u - r[0]).abs() < r[2] && (v - r[1]).abs() < r[3]);
            mal([0.355, 0.355, 0.360], (1.0 + 0.16 * q) * naht * if flick { 0.965 } else { 1.0 })
        }, Some(steinig(0.05, 0.24, 0.5, 0.25, 0.3, 505))),
        // ---- slabs of concrete, 5 m
        boden(512, 20.0, &|u, v| {
            let (p, q) = ((u * 4.0).br(), (v * 4.0).br());
            let t = wurf((u * 4.0) as i64, (v * 4.0) as i64, 510);
            let k = 0.4 * kachel(u, v, 9, 511) + 0.3 * kachel(u, v, 60, 512);
            mal([0.575, 0.570, 0.550], (0.95 + 0.09 * t + 0.14 * k) * if p < 0.008 || q < 0.008 { 0.62 } else { 1.0 })
        }, Some(steinig(0.04, 0.18, 0.4, 0.18, 0.12, 515))),
        boden(256, 20.0, &|u, v| { let q = 0.6 * kachel(u, v, 6, 520) + 0.4 * kachel(u, v, 37, 521); mal([0.600, 0.570, 0.505], 1.0 + 0.14 * q) }, Some(steinig(0.10, 0.34, 0.8, 0.60, 1.8, 525))),
        // ---- a yard's trodden earth: ruts, damp places, grass coming in
        boden(512, 20.0, &|u, v| {
            let q = 0.7 * kachel(u, v, 4, 530) + 0.4 * kachel(u, v, 14, 531) + 0.25 * kachel(u, v, 120, 532);
            misch(mal([0.535, 0.470, 0.380], 1.0 + 0.2 * q), gras(u, v, 0.95), (kachel(u, v, 7, 533) - 0.27) * 9.0)
        }, Some(steinig(0.08, 0.30, 1.2, 0.45, 1.4, 535))),
        boden(256, 20.0, &|u, v| { let q = 0.5 * kachel(u, v, 9, 540) + 0.6 * kachel(u, v, 128, 541); mal([0.475, 0.445, 0.415], 1.0 + 0.24 * q) }, Some(steinig(0.12, 0.46, 1.4, 0.80, 2.6, 545))),
        // ---- a pitch: mown to and fro
        boden(256, 20.0, &|u, v| { let g = gras(u, v, 1.0); mal([g[0] * 0.90, g[1] * 1.03, g[2] * 0.90], if (u * 4.0) as i64 & 1 == 0 { 0.95 } else { 1.06 }) }, Some(halme(550))),
        boden(256, 20.0, &|u, v| { let q = kachel(u, v, 8, 560) + 0.5 * kachel(u, v, 90, 561); mal([0.610, 0.345, 0.245], 1.0 + 0.10 * q) }, Some(steinig(0.03, 0.2, 0.8, 0.25, 0.5, 565))),
        boden(128, 50.0, &|u, v| { let q = kachel(u, v, 6, 570) + 0.5 * kachel(u, v, 20, 571); mal([0.180, 0.235, 0.225], 1.0 + 0.10 * q) }, None),
        boden(256, 10.0, &|u, v| { let r = (u * 14.0).br(); let q = kachel(u, v, 64, 580); mal([0.440, 0.360, 0.280], 0.90 + 0.22 * (0.5 - (r - 0.5).abs()) + 0.14 * q) }, Some(halme(585))),
        // ---- a graveyard: grass and gravel paths
        boden(512, 20.0, &|u, v| {
            let weg = ((u * 2.0).br() - 0.5).abs() < 0.045 || ((v * 1.0).br() - 0.5).abs() < 0.03;
            if weg { mal([0.620, 0.590, 0.525], 1.0 + 0.1 * kachel(u, v, 128, 590)) } else { gras(u, v, 0.96) }
        }, Some(halme(595))),
        boden(128, 10.0, &|u, v| { let q = kachel(u, v, 9, 600); let f = (u * 5.0).br() < 0.02 || (v * 5.0).br() < 0.02; mal(if f { [0.52, 0.74, 0.78] } else { [0.400, 0.660, 0.730] }, 1.0 + 0.10 * q) }, None),
    ];
    (v[13].rau, v[16].rau) = (0.12, 0.10);
    v
}
