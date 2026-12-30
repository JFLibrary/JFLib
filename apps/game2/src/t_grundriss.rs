// t_grundriss -- (the region) a building taken apart (landstrich::aufbau) as a picture without any of the game's drawing: seen from above at a slant, cut open at a
// height, its walls by what they are, its floors by what the room is for, its furniture, doors, stairs.  For looking at plans of rooms.
//
//   game2 --hausbild DIR --aufgeschnitten KIND,..|alle [--landstrich SEED] [--je 3] [--stock 0] [--seite 420] [--spalten 5] [--wege]
//             a sheet for each kind (a Hausart in small letters): in a row a building's storeys (at most four), then all of it; `--stock N`: that storey alone,
//             one building beside the other; `--wege`: where a man gets to in it (t_gehen).  DIR/aufgeschnitten_KIND.png
//
//   bild      one building into a square of pixels
//   Bild      such a square: triangles with a depth
//   bogen     the sheets

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use landstrich::aufbau::{self, lies, Aufbau, Fuell, Raumart, Rolle, Stand};
use landstrich::math::{atan2, cos, sin, sqrt};
use landstrich::typen::Trakt;
use landstrich::Landstrich;

use crate::out;

pub struct Bild {
    pub seite: usize,
    pub px: Vec<u8>,
    tiefe: Vec<f32>,
    /// pixels a metre, the picture's middle in the building, which way one looks (its sine, cosine), how steeply down
    mass: f32,
    mitte: [f32; 3],
    dreh: (f32, f32),
    neig: (f32, f32),
}

impl Bild {
    pub fn neu(seite: usize, mass: f32, mitte: [f32; 3], dreh: f32, neig: f32) -> Bild {
        Bild { seite, px: alloc::vec![244; seite * seite * 3], tiefe: alloc::vec![f32::MIN; seite * seite], mass, mitte, dreh: (sin(dreh), cos(dreh)), neig: (sin(neig), cos(neig)) }
    }

    fn punkt(&self, p: [f32; 3]) -> [f32; 3] {
        let d = [p[0] - self.mitte[0], p[1] - self.mitte[1], p[2] - self.mitte[2]];
        let (x, z) = (d[0] * self.dreh.1 + d[2] * self.dreh.0, d[2] * self.dreh.1 - d[0] * self.dreh.0);
        let halb = 0.5 * self.seite as f32;
        // (z towards the one who looks: lower in the picture)
        [halb + self.mass * x, halb + self.mass * (z * self.neig.0 - d[1] * self.neig.1), d[1] * self.neig.0 + z * self.neig.1]
    }

    pub fn dreieck(&mut self, p: [[f32; 3]; 3], farbe: [u8; 3]) {
        let q = p.map(|p| self.punkt(p));
        let f = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
        if f.abs() < 1e-4 {
            return;
        }
        let (lo, hi) = ([0, 1].map(|k| q.iter().map(|p| p[k]).fold(f32::MAX, f32::min).max(0.0) as usize), [0, 1].map(|k| (q.iter().map(|p| p[k]).fold(f32::MIN, f32::max).max(0.0) as usize + 1).min(self.seite)));
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w0 = ((q[1][0] - px) * (q[2][1] - py) - (q[2][0] - px) * (q[1][1] - py)) / f;
                let w1 = ((q[2][0] - px) * (q[0][1] - py) - (q[0][0] - px) * (q[2][1] - py)) / f;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let t = w0 * q[0][2] + w1 * q[1][2] + w2 * q[2][2];
                let k = y * self.seite + x;
                if t > self.tiefe[k] {
                    self.tiefe[k] = t;
                    self.px[3 * k..3 * k + 3].copy_from_slice(&farbe);
                }
            }
        }
    }

    /// a box: its middle, its three directions, half its sides; faces lit by where they look
    pub fn kasten(&mut self, m: [f32; 3], e: [[f32; 3]; 3], halb: [f32; 3], farbe: [u8; 3]) {
        for k in 0..3 {
            let (a, b) = ((k + 1) % 3, (k + 2) % 3);
            for s in [-1.0f32, 1.0] {
                let n = e[k].map(|x| x * s);
                let licht = 0.62 + 0.30 * n[1].max(0.0) + 0.10 * (n[0] * 0.7 + n[2] * 0.7);
                let f = farbe.map(|c| (c as f32 * licht).clamp(0.0, 255.0) as u8);
                let p = |u: f32, v: f32| [0, 1, 2].map(|i| m[i] + n[i] * halb[k] + e[a][i] * halb[a] * u + e[b][i] * halb[b] * v);
                let q = [p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)];
                self.dreieck([q[0], q[1], q[2]], f);
                self.dreieck([q[0], q[2], q[3]], f);
            }
        }
    }
}

fn boden(a: Raumart) -> [u8; 3] {
    match a {
        Raumart::Flur => [214, 205, 188],
        Raumart::Treppenhaus => [196, 186, 172],
        Raumart::Wohnen => [214, 170, 120],
        Raumart::Schlafen => [178, 190, 222],
        Raumart::Kueche => [236, 220, 150],
        Raumart::Bad => [160, 215, 220],
        Raumart::Dachboden => [190, 160, 130],
        Raumart::Laden => [235, 190, 190],
        Raumart::Gastraum => [215, 150, 110],
        Raumart::Buero => [190, 205, 190],
        Raumart::Klasse => [205, 225, 170],
        Raumart::Halle => [200, 200, 205],
        Raumart::Saal => [225, 210, 225],
        Raumart::Lager => [205, 195, 165],
        Raumart::Stall => [220, 200, 130],
        Raumart::Gewoelbe => [180, 180, 170],
    }
}

fn moebelfarbe(k: u8) -> [u8; 3] {
    // (each kind its own)
    let h = (k as u32 + 1).wrapping_mul(0x9E37_79B9);
    [90 + (h >> 24) as u8 % 120, 70 + (h >> 16) as u8 % 110, 60 + (h >> 8) as u8 % 110]
}

/// a building cut open at `schnitt` (m over its floor; f32::MAX: whole); `stand`: its damage; dreh, neig: from where one looks
pub fn bild(a: &Aufbau, teile: &[Trakt], stand: &[u8], seite: usize, schnitt: f32, unten: f32, dreh: f32, neig: f32) -> Bild {
    // ---- as large as it is
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for t in &a.tafeln {
        let (l, h) = (a.linien_x(t)[t.nu()], a.linien_y(t)[t.nv()]);
        for e in [[0.0, 0.0], [l, 0.0], [0.0, h], [l, h]] {
            let p = t.ort(e[0], e[1], 0.0);
            (lo, hi) = ([0, 1, 2].map(|k| lo[k].min(p[k])), [0, 1, 2].map(|k| hi[k].max(p[k])));
        }
    }
    let oben = hi[1].min(schnitt);
    let d = [hi[0] - lo[0], oben - unten, hi[2] - lo[2]];
    let gross = sqrt(d[0] * d[0] + d[2] * d[2]).max(1.0) + 0.6 * d[1].max(0.0) * cos(neig);
    let mut b = Bild::neu(seite, 0.94 * seite as f32 / gross, [0.5 * (lo[0] + hi[0]), 0.5 * (unten + oben), 0.5 * (lo[2] + hi[2])], dreh, neig);
    let hoch = [0.0, 1.0, 0.0];
    for r in &a.raeume {
        if r.unten > schnitt - 0.2 || r.oben < unten + 0.1 {
            continue;
        }
        let t = &teile[r.trakt as usize];
        let e = ([t.x, 0.0, t.z], [-t.hin.1, 0.0, t.hin.0], [t.hin.0, 0.0, t.hin.1]);
        let (u, v) = (0.5 * (r.von.0 + r.bis.0), 0.5 * (r.von.1 + r.bis.1));
        let m = [e.0[0] + e.1[0] * u + e.2[0] * v, r.unten + 0.012, e.0[2] + e.1[2] * u + e.2[2] * v];
        b.kasten(m, [e.1, hoch, e.2], [0.5 * (r.bis.0 - r.von.0), 0.01, 0.5 * (r.bis.1 - r.von.1)], boden(r.art));
    }
    for t in &a.tafeln {
        let n = t.aussen();
        let dick = t.dick[0] + t.dick[1];
        let (lx, ly) = (a.linien_x(t), a.linien_y(t));
        for j in 0..t.nv() {
            for i in 0..t.nu() {
                let nr = t.nr(i, j);
                let s = lies(stand, nr);
                if a.fuell[nr] == Fuell::Leer || s == Stand::Weg {
                    continue;
                }
                let farbe = match (a.fuell[nr], t.rolle) {
                    (Fuell::Scheibe, _) => [90, 160, 225],
                    (Fuell::Tuer, _) => [150, 85, 40],
                    (Fuell::Tor, _) => [110, 60, 30],
                    (_, Rolle::Aussen) => [150, 140, 130],
                    (_, Rolle::Innen) => [250, 246, 238],
                    (_, Rolle::Decke) => [205, 200, 190],
                    (_, Rolle::Dach) => [190, 95, 70],
                    (_, Rolle::Kamin) => [150, 60, 45],
                    (_, Rolle::Stuetze) => [120, 120, 130],
                };
                let farbe = if s == Stand::Riss { farbe.map(|c| c / 2) } else { farbe };
                let duenn = matches!(a.fuell[nr], Fuell::Scheibe | Fuell::Tuer | Fuell::Tor);
                let (mut y0, mut y1) = (ly[j], ly[j + 1]);
                let m = t.ort(0.5 * (lx[i] + lx[i + 1]), 0.5 * (y0 + y1), 0.0);
                if t.v[1] > 0.99 {
                    // (cut off at the height, below what is shown)
                    y1 = y1.min(schnitt - t.o[1]);
                    y0 = y0.max(unten - t.o[1]);
                    if y1 - y0 < 0.01 {
                        continue;
                    }
                } else if m[1] > schnitt || m[1] < unten - 0.05 {
                    continue;
                }
                let tief = if duenn { 0.10 } else { 0.5 * dick };
                b.kasten(t.ort(0.5 * (lx[i] + lx[i + 1]), 0.5 * (y0 + y1), tief), [t.u, t.v, n], [0.5 * (lx[i + 1] - lx[i]), 0.5 * (y1 - y0), if duenn { 0.03 } else { 0.5 * dick }], farbe);
            }
        }
    }
    for t in &a.treppen {
        if t.glatt {
            let l = sqrt(t.lang * t.lang + t.hoch * t.hoch);
            let (h, r) = (t.lang / l, t.hoch / l);
            b.kasten([t.fuss[0] + 0.5 * t.lang * t.hin.0, t.fuss[1] + 0.5 * t.hoch - 0.05, t.fuss[2] + 0.5 * t.lang * t.hin.1], [[t.hin.0 * h, r, t.hin.1 * h], [-t.hin.0 * r, h, -t.hin.1 * r], [-t.hin.1, 0.0, t.hin.0]], [0.5 * l, 0.05, 0.5 * t.breit], [170, 120, 90]);
            continue;
        }
        let stufen = (t.hoch / 0.18) as usize + 1;
        for k in 0..stufen {
            let (s, y) = ((k as f32 + 0.5) / stufen as f32 * t.lang, t.hoch * (k + 1) as f32 / stufen as f32);
            if t.fuss[1] + y > schnitt || t.fuss[1] + y < unten {
                continue;
            }
            b.kasten([t.fuss[0] + t.hin.0 * s, t.fuss[1] + y - 0.09, t.fuss[2] + t.hin.1 * s], [[t.hin.0, 0.0, t.hin.1], hoch, [-t.hin.1, 0.0, t.hin.0]], [0.5 * t.lang / stufen as f32, 0.09, 0.5 * t.breit], [235, 140, 50]);
        }
    }
    for m in &a.moebel {
        if m.ort[1] > schnitt || m.ort[1] < unten - 0.05 {
            continue;
        }
        let o = (m.ort[1] + 2.0 * m.halb[1]).min(schnitt);
        b.kasten([m.ort[0], 0.5 * (m.ort[1] + o), m.ort[2]], [[-m.hin.1, 0.0, m.hin.0], hoch, [m.hin.0, 0.0, m.hin.1]], [m.halb[0], 0.5 * (o - m.ort[1]), m.halb[2]], moebelfarbe(m.art));
    }
    b
}

/// a storey is cut open so high over its floor (m)
const SCHNITT: f32 = 1.9;

/// `--aufgeschnitten`: what could not be written
pub fn bogen(l: &Landstrich, dir: &str, was: &str) -> u32 {
    let zahl = |n: &str, d: usize| crate::arg(n).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (je, seite) = (zahl("--je", 3).max(1), zahl("--seite", 420).max(64));
    let nur: Option<usize> = crate::arg("--stock").and_then(|v| v.parse().ok());
    let spalten = zahl("--spalten", 5).max(1);
    let mut arten: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
    for (o, ort) in l.orte.iter().enumerate() {
        for (n, h) in ort.bestand.haeuser.iter().enumerate() {
            arten.entry(format!("{:?}", h.art).to_lowercase()).or_default().push((o, n));
        }
    }
    let mut schlecht = 0;
    for (art, v) in arten.iter().filter(|a| was == "alle" || was.split(',').any(|w| w == a.0)) {
        let zahl = v.len().min(je);
        let mut tafeln: Vec<Option<Bild>> = Vec::new();
        for k in 0..zahl {
            let (o, n) = v[(2 * k + 1) * v.len() / (2 * zahl)];
            let b = &l.orte[o].bestand;
            let teile = b.teile(&b.haeuser[n]);
            let a = aufbau::aufbau(b, n);
            let dreh = atan2(teile[0].hin.0, teile[0].hin.1);
            let mut boeden: Vec<f32> = a.raeume.iter().map(|r| r.unten).chain([0.0]).collect();
            boeden.sort_by(f32::total_cmp);
            boeden.dedup_by(|a, b| (*a - *b).abs() < 1.0);
            let m = boeden.len();
            let zeig: Vec<f32> = match nur { Some(k) => alloc::vec![boeden[k.min(m - 1)]], None if m < 5 => boeden, None => alloc::vec![boeden[0], boeden[1], boeden[m / 2], boeden[m - 1]] };
            let wege = if crate::flag("--wege") { crate::t_gehen::gehen(&a, teile, true).wege } else { Vec::new() };
            for y in zeig {
                let mut q = bild(&a, teile, &[], seite, y + SCHNITT, y - 0.05, dreh + 0.25, 1.1);
                for p in wege.iter().filter(|p| p[1] > y - 0.1 && p[1] < y + SCHNITT - 0.3) {
                    q.kasten([p[0], p[1] + 0.03, p[2]], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [0.03, 0.02, 0.03], [220, 0, 0]);
                }
                tafeln.push(Some(q));
            }
            if nur.is_none() {
                while tafeln.len() % spalten != spalten - 1 {
                    tafeln.push(None);
                }
                tafeln.push(Some(bild(&a, teile, &[], seite, f32::MAX, -0.5, dreh + 0.5, 0.6)));
            }
            out(&format!("  {art} {o}/{n}: {} Kacheln, {} Räume, {} Möbel, {} Türen, {} Treppen\n", a.fuell.len(), a.raeume.len(), a.moebel.len(), a.tueren.len(), a.treppen.len()));
        }
        let (gb, gh) = (spalten * seite, tafeln.len().div_ceil(spalten) * seite);
        let mut z = alloc::vec![255u8; gb * gh * 4];
        for (k, q) in tafeln.iter().enumerate() {
            let Some(q) = q else { continue };
            for y in 0..seite {
                let o = ((k / spalten * seite + y) * gb + k % spalten * seite) * 4;
                for x in 0..seite {
                    let p = (y * seite + x) * 3;
                    z[o + 4 * x..o + 4 * x + 3].copy_from_slice(&q.px[p..p + 3]);
                }
            }
        }
        schlecht += u32::from(!crate::bilder::speichern(dir, &format!("aufgeschnitten_{art}"), &z, gb as u32, gh as u32));
    }
    schlecht
}
