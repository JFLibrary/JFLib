// fern -- (GAME2 foundation round, S35) modeltool --fernteil: the far stand-in of a block of the town (docs/GAMECORE.md "Nah und
// fern"): everything beyond the pieces around the player, the whole town at once, in a few thousand triangles and one texture a
// block.
//
//   modeltool --fernteil ORDNER --geo DATEI --texturliste DATEI --eine-zelle X,Z [--zelle 128] [--stueck 32] [--bc7 normal]
//             [--fern-texel WAND,DACH,BODEN] [--fern-bild DATEI] [--ausschnitt] [--grund DATEI]
//        what zellstufe.rs bakes near, far: the shell of the block (huelle.rs: the bodies that make its shape, their openings
//        closed, nothing nobody sees, simplified to a few centimetres), and a texture with what lies on it: every flat part of the
//        shell is a chart of it, and each of its texels is looked up by rays from 46 cm before the shell inwards, so windows, beams,
//        shutters, signs and kerbs are where they were, in the colour they had (the materials' albedo, no light: the game lights
//        both the same).  Trees keep their own materials at 128 texels: their wood and the hull of their crowns simplified, of the
//        leaves every eighth, larger.  A plate nobody sees (nur_stoss) is there only when a paving lies on it ("belag NAME" for the plate
//        NAME).  --grund: the heights of the ground (grund.rs), what is ground counts from them.  ORDNER gets teil.pack, texturen.txt, tex/, cells/X_Z.cell (no collision), bericht.txt.
//
// A block's stand-in is in pieces as its near cells are (--stueck): each piece of either holds the same parts (zellkern::
// stueck_von), one instance of the cell per piece and material at the piece's corner, so the game takes a piece's stand-in away
// when the near one is there.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game::cellfile::{AlphaMode, CellData, CellInstance, CellMesh, Pack, PackCell, PackMaterial, PackTexture, TexSlot, cell_path, texture_path};
use game::cells::{CellId, Grid};
use render3d::ktx2::Ktx2;
use render3d::{TexelFormat, TextureData};

use crate::geodatei::{Geo, arg, hex, write_whole};
use crate::grund::Grund;
use crate::huelle::{Grob, Koerper, Masse, Teil, huelle};
use crate::out;
use crate::strahl::{Baum, P, add, eins, kreuz, laenge, mal, punkt, sub, wurzel};
use crate::texquelle::{fnv, source_key};
use crate::umgebung::auf_allen_kernen;
use crate::zellkern::{ONLY_COLLISION, ausschnitt, only_picture, stueck_von};
use crate::zellstufe::texturliste;

/// the shell of the far stand-in
pub const MASSE: Masse = Masse { auf: 0.20, kleinst: 0.50, loch: 14.0, schwelle: -1.0, boeden: [f32::INFINITY; 4], frei: 14.0, fehler: 0.03, weit: 0.08, seite: 0.0, fuge: f64::INFINITY };
/// how far before the shell a ray begins (as far as a thin thing may lie before it and not be a body of its own, huelle::liegt_auf: the
/// boards of a gate in its archway), and how deep behind it it still finds something (a room behind a closed opening)
const DAVOR: f32 = 2.2 * MASSE.auf + 0.02;
const DAHINTER: f32 = 3.0;
/// texels around a chart
const RAND: usize = 3;
/// a page is at most this many texels a side
const SEITE_MAX: usize = 2048;
/// the trees' own textures at this many texels
const BAUM_TEXEL: u32 = 128;

/// a material as rays find it: linear colour, its texture's levels from 256 texels down
struct Farbe {
    rgb: P,
    alpha: f32,
    stufen: Vec<(u32, Vec<P>)>,
}

impl Farbe {
    fn mittel(&self) -> P {
        self.stufen.last().and_then(|s| s.1.first()).copied().unwrap_or(self.rgb)
    }

    /// the colour at uv where a sample is `weit` of the texture wide
    fn bei(&self, uv: [f32; 2], weit: f32) -> P {
        let Some(erste) = self.stufen.first() else { return self.rgb };
        // the level whose texel is about the sample
        let mut k = 0;
        let mut t = weit * erste.0 as f32;
        while t > 1.42 && k + 1 < self.stufen.len() {
            t *= 0.5;
            k += 1;
        }
        let (n, tex) = &self.stufen[k];
        let n = *n as i64;
        let boden = geom::math::floor;
        let (x, y) = ((uv[0] as f64 - boden(uv[0] as f64)) * n as f64 - 0.5, (uv[1] as f64 - boden(uv[1] as f64)) * n as f64 - 0.5);
        let (x0, y0) = (boden(x), boden(y));
        let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
        let um = |v: i64| v.rem_euclid(n) as usize;
        let h = |i: i64, j: i64| tex[um(y0 as i64 + j) * n as usize + um(x0 as i64 + i)];
        let misch = |a: P, b: P, f: f32| add(mal(a, 1.0 - f), mal(b, f));
        misch(misch(h(0, 0), h(1, 0), fx), misch(h(0, 1), h(1, 1), fx), fy)
    }
}

/// the linear value of each sRGB byte
fn aus_srgb() -> Vec<f32> {
    (0..256)
        .map(|i| {
            let c = i as f64 / 255.0;
            (if c <= 0.04045 { c / 12.92 } else { hoch24((c + 0.055) / 1.055) }) as f32
        })
        .collect()
}

/// x to the 2.4: x² · x^(2/5), the fifth root by Newton's steps (no library's power: the same bits everywhere)
fn hoch24(x: f64) -> f64 {
    let a = x * x;
    let mut r = 0.5 + 0.5 * a;
    for _ in 0..60 {
        let r4 = r * r * r * r;
        r -= (r4 * r - a) / (5.0 * r4);
    }
    a * r
}

/// the sRGB byte nearest to a linear value
fn nach_srgb(t: &[f32], v: f32) -> u8 {
    let k = t.partition_point(|&x| x <= v);
    if k == 0 {
        return 0;
    }
    if k >= 256 {
        return 255;
    }
    if v - t[k - 1] < t[k] - v { (k - 1) as u8 } else { k as u8 }
}

/// a texture as it lies in the store
fn ktx(pfad: &str) -> Result<Ktx2, String> {
    let b = plat::read_file(pfad).ok_or_else(|| format!("kann {pfad} nicht lesen"))?;
    Ktx2::read(&b).map_err(|e| format!("{pfad}: {e}"))
}

fn rgba(k: &Ktx2, stufe: usize) -> Result<Vec<u8>, String> {
    match k.format {
        TexelFormat::Bc7 => render3d::bc7_to_rgba(&k.levels[stufe], (k.size >> stufe).max(1)).ok_or_else(|| String::from("BC7")),
        _ => Ok(k.levels[stufe].clone()),
    }
}

/// what a part is here
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Art {
    Fest,
    Holz,
    Krone,
    Blatt,
}

/// what a texture's generator makes a part of
fn art_von(spec: &str) -> Art {
    match spec.split(' ').nth(1) {
        Some("bark") => Art::Holz,
        Some("foliage") => Art::Krone,
        Some("leaves") => Art::Blatt,
        _ => Art::Fest,
    }
}

/// a flat (or nearly flat) part of the shell in the texture
#[derive(Clone)]
struct Karte {
    /// the body of `alle` it belongs to, the piece, its triangles, their corners in the chart's plane (metres)
    koerper: u32,
    stueck: u8,
    d: Vec<[P; 3]>,
    ecken: Vec<[[f32; 2]; 3]>,
    normalen: Vec<[P; 3]>,
    /// its normal and the picture's axes, the plane's corner, metres a texel, its size in texels with the margin
    n: P,
    u: P,
    v: P,
    von: [f32; 2],
    texel: f32,
    b: usize,
    h: usize,
    /// where it lies: page, x, y
    seite: usize,
    x: usize,
    y: usize,
    /// one colour for all of it (the material's mean): a small thing
    fleck: Option<u32>,
    /// the ground: every flat face of the block near the street's height, looked at from above, in one picture
    boden: bool,
}

/// the sizes of a texel (metres): walls, roofs, the ground
#[derive(Clone, Copy, Debug)]
pub struct Texel {
    pub wand: f32,
    pub dach: f32,
    pub boden: f32,
}

impl Default for Texel {
    fn default() -> Texel {
        Texel { wand: 0.09, dach: 0.11, boden: 0.20 }
    }
}

/// rectangles onto a square of `s` texels, in the order given, each as low as it goes (a skyline) -> where each lies (None: no room)
fn packen(rechtecke: &[(usize, usize)], ord: &[usize], s: usize) -> Vec<Option<(usize, usize)>> {
    let mut wo = vec![None; rechtecke.len()];
    // the skyline: x, y, width
    let mut linie: Vec<(usize, usize, usize)> = vec![(0, 0, s)];
    for &i in ord {
        let (b, h) = rechtecke[i];
        let mut best: Option<(usize, usize)> = None;
        for k in 0..linie.len() {
            let x = linie[k].0;
            if x + b > s {
                break;
            }
            let (mut y, mut rest, mut j) = (0usize, b as isize, k);
            while rest > 0 {
                y = y.max(linie[j].1);
                rest -= linie[j].2 as isize;
                j += 1;
            }
            if y + h <= s && best.is_none_or(|(by, _)| y < by) {
                best = Some((y, x));
            }
        }
        let Some((y, x)) = best else { continue };
        wo[i] = Some((x, y));
        // the new step, the ones it covers cut or gone
        let mut neu: Vec<(usize, usize, usize)> = Vec::with_capacity(linie.len() + 2);
        for &(lx, ly, lb) in &linie {
            let e = lx + lb;
            if e <= x || lx >= x + b {
                neu.push((lx, ly, lb));
                continue;
            }
            if lx < x {
                neu.push((lx, ly, x - lx));
            }
            if e > x + b {
                neu.push((x + b, ly, e - x - b));
            }
        }
        neu.push((x, y + h, b));
        neu.sort_unstable();
        // (neighbours of one height are one)
        linie.clear();
        for n in neu {
            match linie.last_mut() {
                Some(l) if l.1 == n.1 && l.0 + l.2 == n.0 => l.2 += n.2,
                _ => linie.push(n),
            }
        }
    }
    wo
}

/// the charts of a body of the shell
fn karten(nr: u32, stueck: u8, k: &Koerper, t: &Texel, material: u32, grund: &Grund) -> Vec<Karte> {
    let n: Vec<P> = (0..k.d.len()).map(|i| { let [a, b, c] = k.dreieck(i); eins(kreuz(sub(b, a), sub(c, a))) }).collect();
    let leer = Karte { koerper: nr, stueck, d: Vec::new(), ecken: Vec::new(), normalen: Vec::new(), n: [0.0, 1.0, 0.0], u: [1.0, 0.0, 0.0], v: [0.0, 0.0, 1.0], von: [0.0; 2], texel: 1.0, b: 0, h: 0, seite: 0, x: 0, y: 0, fleck: None, boden: false };
    // a small or thin thing has one colour: its triangles share a few texels
    let g = k.groesse();
    if k.flaeche < 0.6 || g < 0.9 || k.flaeche / g < 0.5 {
        let d: Vec<[P; 3]> = (0..k.d.len()).map(|i| k.dreieck(i)).collect();
        return vec![Karte { ecken: vec![[[0.0; 2]; 3]; d.len()], normalen: n.iter().map(|&n| [n; 3]).collect(), d, fleck: Some(material), ..leer }];
    }
    let mut kanten: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    for (i, d) in k.d.iter().enumerate() {
        for e in 0..3 {
            let (a, b) = (d[e], d[(e + 1) % 3]);
            kanten.entry((a.min(b), a.max(b))).or_default().push(i as u32);
        }
    }
    let quer = |i: usize| { let [a, b, c] = k.dreieck(i); kreuz(sub(b, a), sub(c, a)) };
    let mut ord: Vec<usize> = (0..k.d.len()).collect();
    ord.sort_by(|&a, &b| laenge(quer(b)).total_cmp(&laenge(quer(a))).then(a.cmp(&b)));
    let mut vergeben = vec![false; k.d.len()];
    let mut out = Vec::new();
    for s in ord {
        if vergeben[s] || n[s] == [0.0; 3] {
            continue;
        }
        vergeben[s] = true;
        let mut liste = vec![s];
        let mut i = 0;
        while i < liste.len() {
            let d = k.d[liste[i]];
            i += 1;
            for e in 0..3 {
                let (a, b) = (d[e], d[(e + 1) % 3]);
                for &x in kanten.get(&(a.min(b), a.max(b))).map_or(&[][..], |v| &v[..]) {
                    if !vergeben[x as usize] && punkt(n[x as usize], n[s]) > 0.88 {
                        vergeben[x as usize] = true;
                        liste.push(x as usize);
                    }
                }
            }
        }
        liste.sort_unstable();
        let m = liste.iter().fold([0.0f32; 3], |m, &i| add(m, quer(i)));
        let m = if laenge(m) > 0.0 { eins(m) } else { n[s] };
        // the picture's axes: up stays up
        let u = if m[1].abs() > 0.96 { eins(kreuz([0.0, 0.0, 1.0], m)) } else { eins(kreuz([0.0, 1.0, 0.0], m)) };
        let v = kreuz(m, u);
        let d: Vec<[P; 3]> = liste.iter().map(|&i| k.dreieck(i)).collect();
        let ecken: Vec<[[f32; 2]; 3]> = d.iter().map(|t| t.map(|q| [punkt(q, u), punkt(q, v)])).collect();
        let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for q in ecken.iter().flatten() {
            for a in 0..2 {
                lo[a] = lo[a].min(q[a]);
                hi[a] = hi[a].max(q[a]);
            }
        }
        if m[1] > 0.98 && d.iter().flatten().all(|q| q[1] - grund.hoehe(q[0], q[2]) < 0.6) && (hi[0] - lo[0]).max(hi[1] - lo[1]) > 2.5 {
            // (the frame of all of them: bodenkarte)
            out.push(Karte { normalen: vec![[m; 3]; d.len()], d, boden: true, ..leer.clone() });
            continue;
        }
        // (what looks down, the eaves' underside, is dark whatever is on it: one colour)
        if m[1] < -0.3 {
            out.push(Karte { ecken: vec![[[0.0; 2]; 3]; d.len()], normalen: vec![[m; 3]; d.len()], d, fleck: Some(material), ..leer.clone() });
            continue;
        }
        // smooth where the chart bends, flat where it is flat
        let normalen = if liste.iter().all(|&i| punkt(n[i], n[s]) > 0.9986) {
            vec![[m; 3]; d.len()]
        } else {
            let mut je: BTreeMap<u32, P> = BTreeMap::new();
            for &i in &liste {
                for p in k.d[i] {
                    let e = je.entry(p).or_insert([0.0; 3]);
                    *e = add(*e, quer(i));
                }
            }
            liste.iter().map(|&i| k.d[i].map(|p| eins(je[&p]))).collect()
        };
        let mut gruppen = vec![(0..d.len()).collect::<Vec<usize>>()];
        while let Some(g) = gruppen.pop() {
            let (mut lo, mut hi, mut voll) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2], 0.0f32);
            for &i in &g {
                let [a, b, c] = ecken[i];
                voll += ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() * 0.5;
                for q in [a, b, c] {
                    (lo, hi) = ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]);
                }
            }
            let (bb, hh) = (hi[0] - lo[0], hi[1] - lo[1]);
            // (a band around a gable fills little of its box: in parts it does)
            if g.len() > 1 && bb * hh > 2.0 && voll < 0.45 * bb * hh {
                let a = (hh > bb) as usize;
                let mitte = |i: usize| ecken[i].iter().map(|q| q[a]).sum::<f32>();
                let mut g = g;
                g.sort_by(|&x, &y| mitte(x).total_cmp(&mitte(y)).then(x.cmp(&y)));
                let rest = g.split_off(g.len() / 2);
                gruppen.push(rest);
                gruppen.push(g);
                continue;
            }
            let (d, normalen): (Vec<[P; 3]>, Vec<[P; 3]>) = g.iter().map(|&i| (d[i], normalen[i])).unzip();
            // (a strip up a gable fills little of an upright box: turned along the edge that gives the smallest one)
            let (mut u, mut v, mut lo, mut bb, mut hh) = (u, v, lo, bb, hh);
            let mut kanten: Vec<P> = d.iter().flat_map(|t| (0..3).map(|e| sub(t[(e + 1) % 3], t[e]))).collect();
            kanten.sort_by(|a, b| laenge(*b).total_cmp(&laenge(*a)));
            let aufrecht = bb * hh;
            for k in kanten.iter().take(24) {
                let a = eins(sub(*k, mal(m, punkt(*k, m))));
                let b = kreuz(m, a);
                let (mut l, mut h) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
                for q in d.iter().flatten() {
                    let q = [punkt(*q, a), punkt(*q, b)];
                    (l, h) = ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]);
                }
                let (x, y) = (h[0] - l[0], h[1] - l[1]);
                if a != [0.0; 3] && x * y < 0.75 * aufrecht && x * y < bb * hh - 1e-4 {
                    (u, v, lo, bb, hh) = (a, b, l, x, y);
                }
            }
            // (a narrow strip, a kerb's side, a board's edge: one colour)
            if bb.min(hh) < 0.35 {
                out.push(Karte { ecken: vec![[[0.0; 2]; 3]; d.len()], normalen, d, fleck: Some(material), ..leer.clone() });
                continue;
            }
            let platz = SEITE_MAX - 2 * RAND;
            let texel = (if m[1].abs() > 0.3 { t.dach } else { t.wand }).max(bb / (platz - 1) as f32).max(hh / (platz - 1) as f32);
            let weit = |x: f32| ((x / texel) as usize + 1).min(platz) + 2 * RAND;
            out.push(Karte { ecken: d.iter().map(|t| t.map(|q| [punkt(q, u), punkt(q, v)])).collect(), d, normalen, n: m, u, v, von: lo, texel, b: weit(bb), h: weit(hh), ..leer.clone() });
        }
    }
    out
}

/// the ground's faces of every body as one chart: seen from above, so a street that bends round three corners takes no more of the
/// texture than what it covers (None: the block has none)
fn bodenkarte(alle: &mut Vec<Karte>, texel: f32) -> Option<Karte> {
    let (boden, rest): (Vec<Karte>, Vec<Karte>) = core::mem::take(alle).into_iter().partition(|k| k.boden);
    *alle = rest;
    let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for q in boden.iter().flat_map(|k| k.d.iter().flatten()) {
        (lo, hi) = ([lo[0].min(q[0]), lo[1].min(-q[2])], [hi[0].max(q[0]), hi[1].max(-q[2])]);
    }
    let platz = SEITE_MAX - 2 * RAND;
    let texel = texel.max((hi[0] - lo[0]) / (platz - 1) as f32).max((hi[1] - lo[1]) / (platz - 1) as f32);
    let weit = |x: f32| ((x / texel) as usize + 1).min(platz) + 2 * RAND;
    let (n, u, v) = ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]);
    for k in boden {
        let ecken = k.d.iter().map(|t| t.map(|q| [q[0], -q[2]])).collect();
        alle.push(Karte { ecken, n, u, v, von: lo, texel, b: weit(hi[0] - lo[0]), h: weit(hi[1] - lo[1]), ..k });
    }
    // (what the rays paint: all of their triangles, the lowest first, so that a higher one has the texel where two meet)
    let mut ganz: Vec<([P; 3], [[f32; 2]; 3])> = alle.iter().filter(|k| k.boden).flat_map(|k| k.d.iter().copied().zip(k.ecken.iter().copied())).collect();
    ganz.sort_by(|a, b| b.0[0][1].total_cmp(&a.0[0][1]));
    let vor = alle.iter().find(|k| k.boden)?;
    Some(Karte { koerper: u32::MAX, stueck: 0, d: ganz.iter().map(|g| g.0).collect(), ecken: ganz.iter().map(|g| g.1).collect(), normalen: Vec::new(), n, u, v, von: lo, texel, b: vor.b, h: vor.h, seite: 0, x: 0, y: 0, fleck: None, boden: true })
}

/// everything the rays need
struct Malen {
    baum: Baum,
    /// per triangle of the tree: its part, its place there, its body
    woher: Vec<(u32, u32, u32)>,
    /// the bodies that stand as geometry of their own; those with a face in the ground's picture
    steht: Vec<bool>,
    boden: Vec<bool>,
    farben: Vec<Farbe>,
    geo: Geo,
}

impl Malen {
    /// the colour along a ray from before the shell inwards (None: nothing there)
    fn strahl(&self, o: P, d: P, eigen: u32, weit: f32) -> Option<P> {
        let nimmt = |t: u32| {
            let k = self.woher[t as usize].2;
            k == eigen || !self.steht[k as usize] || (eigen == u32::MAX && self.boden[k as usize])
        };
        let (mut von, mut rest, mut summe) = (0.0f32, 1.0f32, [0.0f32; 3]);
        let mut etwas = false;
        for _ in 0..12 {
            let Some(h) = self.baum.treffer(o, d, von, DAVOR + DAHINTER, &nimmt) else { break };
            von = h.t + 1e-4;
            let (teil, t, _) = self.woher[h.nr as usize];
            let p = &self.geo.parts[teil as usize];
            let f = &self.farben[p.material as usize];
            // (from behind: the ray began inside something that stands out farther)
            if h.hinten && f.alpha >= 1.0 {
                continue;
            }
            let ix = [p.indices[3 * t as usize], p.indices[3 * t as usize + 1], p.indices[3 * t as usize + 2]].map(|i| i as usize);
            let c = if f.stufen.is_empty() {
                f.rgb
            } else {
                let (a, b, c) = (p.uvs[ix[0]], p.uvs[ix[1]], p.uvs[ix[2]]);
                let (e, g) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
                let uv = [a[0] + e[0] * h.u + g[0] * h.v, a[1] + e[1] * h.u + g[1] * h.v];
                let [x, y, z] = ix.map(|i| p.positions[i]);
                let w = laenge(kreuz(sub(y, x), sub(z, x)));
                let je_meter = if w > 1e-9 { wurzel((e[0] * g[1] - e[1] * g[0]).abs() / w) } else { 1.0 };
                f.bei(uv, je_meter * weit)
            };
            etwas = true;
            let a = f.alpha.clamp(0.0, 1.0);
            summe = add(summe, mal(c, rest * a));
            rest *= 1.0 - a;
            if rest < 0.02 {
                break;
            }
        }
        etwas.then_some(summe)
    }

    /// a chart's texels, linear, rows from its low side (None: no triangle there or nothing found)
    fn karte(&self, k: &Karte) -> Vec<Option<P>> {
        let mut wer = vec![u32::MAX; k.b * k.h];
        // which triangle a texel belongs to: those whose middle lies in it, then those it touches
        for rand in [0.0f32, 0.75] {
            for (i, e) in k.ecken.iter().enumerate() {
                let q = e.map(|p| [(p[0] - k.von[0]) / k.texel + RAND as f32, (p[1] - k.von[1]) / k.texel + RAND as f32]);
                let lo = [0, 1].map(|a| (q[0][a].min(q[1][a]).min(q[2][a]) - rand - 0.5).max(0.0) as usize);
                let hi = [0, 1].map(|a| (q[0][a].max(q[1][a]).max(q[2][a]) + rand + 0.5).max(0.0) as usize + 1);
                if (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[1][1] - q[0][1]) * (q[2][0] - q[0][0]) <= 0.0 {
                    continue;
                }
                for y in lo[1]..hi[1].min(k.h) {
                    for x in lo[0]..hi[0].min(k.b) {
                        if wer[y * k.b + x] != u32::MAX {
                            continue;
                        }
                        let p = [x as f32 + 0.5, y as f32 + 0.5];
                        let drin = (0..3).all(|s| {
                            let (a, b) = (q[s], q[(s + 1) % 3]);
                            let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
                            (ex * (p[1] - a[1]) - ey * (p[0] - a[0])) / wurzel(ex * ex + ey * ey).max(1e-9) >= -rand
                        });
                        if drin {
                            wer[y * k.b + x] = i as u32;
                        }
                    }
                }
            }
        }
        let mut out = vec![None; k.b * k.h];
        let d = mal(k.n, -1.0);
        for y in 0..k.h {
            for x in 0..k.b {
                let w = wer[y * k.b + x];
                if w == u32::MAX {
                    continue;
                }
                // the height of the triangle's plane along the chart's normal at a place of the picture
                let t = &k.d[w as usize];
                let tn = kreuz(sub(t[1], t[0]), sub(t[2], t[0]));
                let steil = punkt(tn, k.n);
                let (mut summe, mut zahl) = ([0.0f32; 3], 0);
                // (two of its four quarters across; the others where these two see different things)
                let mut erst: [Option<P>; 2] = [None; 2];
                for (i, (sx, sy)) in [(0.25f32, 0.25f32), (0.75, 0.75), (0.75, 0.25), (0.25, 0.75)].into_iter().enumerate() {
                    if let (2, [Some(p), Some(q)]) = (i, erst) {
                        if (0..3).all(|c| (p[c] - q[c]).abs() < 0.012) {
                            break;
                        }
                    }
                    let a = k.von[0] + (x as f32 - RAND as f32 + sx) * k.texel;
                    let b = k.von[1] + (y as f32 - RAND as f32 + sy) * k.texel;
                    let q = add(mal(k.u, a), mal(k.v, b));
                    let hoch = if steil.abs() > 1e-9 { punkt(sub(t[0], q), tn) / steil } else { punkt(t[0], k.n) };
                    let c = self.strahl(add(q, mal(k.n, hoch + DAVOR)), d, k.koerper, k.texel * 0.5);
                    if let Some(c) = c {
                        summe = add(summe, c);
                        zahl += 1;
                    }
                    if i < 2 {
                        erst[i] = c;
                    }
                }
                if zahl > 0 {
                    out[y * k.b + x] = Some(mal(summe, 1.0 / zahl as f32));
                }
            }
        }
        out
    }
}

/// empty texels take the colour around them, from the coarser levels of the picture (so no level of a chart takes nothing in)
fn auffuellen(bild: &mut [Option<P>], s: usize) {
    let mut stufen: Vec<Vec<Option<P>>> = vec![bild.to_vec()];
    let mut n = s;
    while n > 1 {
        let h = n / 2;
        let alt = &stufen[stufen.len() - 1];
        let mut neu = vec![None; h * h];
        for y in 0..h {
            for x in 0..h {
                let (mut c, mut w) = ([0.0; 3], 0.0);
                for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    if let Some(p) = alt[(2 * y + j) * n + 2 * x + i] {
                        (c, w) = (add(c, p), w + 1.0);
                    }
                }
                if w > 0.0 {
                    neu[y * h + x] = Some(mal(c, 1.0 / w));
                }
            }
        }
        stufen.push(neu);
        n = h;
    }
    for (i, b) in bild.iter_mut().enumerate() {
        let (mut x, mut y, mut n) = (i % s, i / s, s);
        for st in &stufen[1..] {
            if b.is_some() {
                break;
            }
            (x, y, n) = (x / 2, y / 2, n / 2);
            *b = st[y * n + x];
        }
    }
}

/// a texture of the stand-in: its name, what it was made from, its file
struct Datei {
    name: String,
    key: u128,
    datei: Vec<u8>,
}

/// a block's stand-in
pub struct Ferne {
    pub pack: Pack,
    pub zelle: CellData,
    texturen: Vec<Datei>,
    pub bericht: String,
    /// (--fern-bild) the first page as RGBA
    bild: Option<(usize, Vec<u8>)>,
}

impl Ferne {
    /// (the tests) the pages' files, and the first page as RGBA with its side (--fern-bild)
    pub fn dateien(&self) -> Vec<&[u8]> {
        self.texturen.iter().map(|d| &d.datei[..]).collect()
    }

    pub fn bild(&self) -> Option<(usize, &[u8])> {
        self.bild.as_ref().map(|b| (b.0, &b.1[..]))
    }
}

/// the levels of a page a little sharper than the means of their texels: a facade 150 m away is drawn between two levels, and a
/// window of a few texels would go under in its wall (each texel away from its four neighbours by a fifth of the difference)
fn schaerfer(mut levels: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    const STARK: i32 = 5;
    let gross = levels.len() - 1;
    for (l, px) in levels.iter_mut().enumerate().take(gross.saturating_sub(3)) {
        let s = 1usize << (gross - l);
        let alt = px.clone();
        for y in 0..s {
            for x in 0..s {
                for c in 0..3 {
                    let bei = |x: usize, y: usize| alt[(y * s + x) * 4 + c] as i32;
                    let m = bei(x, y);
                    let rings = bei(x.saturating_sub(1), y) + bei((x + 1).min(s - 1), y) + bei(x, y.saturating_sub(1)) + bei(x, (y + 1).min(s - 1));
                    px[(y * s + x) * 4 + c] = (m + (4 * m - rings) / STARK).clamp(0, 255) as u8;
                }
            }
        }
    }
    levels
}

/// leaves: every `jeder`-th card (a piece of one or two triangles), `groesser` times as large about its middle
fn blaetter(m: &geom::Mesh, jeder: usize, groesser: f64) -> geom::Mesh {
    let mut out = geom::Mesh::new();
    let mut punkte = 0u32;
    for s in crate::stufenkern::pieces_of(m).into_iter().step_by(jeder) {
        let s = s.mesh;
        let Some(b) = s.bounds() else { continue };
        let c = b.center();
        let base = out.positions.len() as u32;
        out.positions.extend(s.positions.iter().map(|p| c + (*p - c) * groesser));
        out.normals.extend_from_slice(&s.normals);
        out.uvs.extend_from_slice(&s.uvs);
        out.points.extend(s.points.iter().map(|p| p + punkte));
        punkte += s.points.iter().map(|p| p + 1).max().unwrap_or(0);
        out.indices.extend(s.indices.iter().map(|i| i + base));
    }
    out
}

/// the trees: what their parts are far away, per piece and material
fn baeume(geo: &Geo, arten: &[Art], stuecke: &[u8]) -> BTreeMap<(u8, u32), CellMesh> {
    let teile: Vec<(u8, u32, Art, CellMesh)> = geo
        .parts
        .iter()
        .zip(stuecke)
        .filter(|(p, _)| arten[p.material as usize] != Art::Fest && !p.indices.is_empty())
        .map(|(p, &st)| (st, p.material, arten[p.material as usize], CellMesh { positions: p.positions.clone(), normals: p.normals.clone(), uvs: p.uvs.clone(), indices: p.indices.clone() }))
        .collect();
    let teile = Arc::new(teile);
    let t = teile.clone();
    let neu = auf_allen_kernen(teile.len(), move |i| {
        let (_, _, art, netz) = &t[i];
        let m = crate::stufenkern::cell_mesh(netz)?;
        Some(match art {
            Art::Blatt => blaetter(&m, 8, 1.6),
            _ => {
                // (twigs thinner than a pixel at 80 m are none)
                let mut stuecke = crate::stufenkern::pieces_of(&m);
                stuecke.retain(|s| s.dick > if *art == Art::Krone { 0.2 } else { 0.07 });
                let n = m.triangle_count();
                let m = crate::stufenkern::level_of(&stuecke, if *art == Art::Krone { 0.14 } else { 0.06 }, n * 2, None).map_or(m, |l| l.0);
                // (a crown's lumps: their outline to 20 cm, the leaves around it hide the rest)
                let mut ziel = geom::simplify::Options::new(if *art == Art::Krone { 1000 } else { 300 });
                ziel.max_distance = 0.2;
                geom::simplify::simplify(&m, &ziel).map_or(m, |s| s.mesh)
            }
        })
    });
    let mut out: BTreeMap<(u8, u32), CellMesh> = BTreeMap::new();
    for ((st, m, _, _), g) in teile.iter().zip(neu) {
        let Some(g) = g.filter(|g| g.triangle_count() > 0) else { continue };
        let netz = out.entry((*st, *m)).or_default();
        let base = netz.positions.len() as u32;
        netz.positions.extend(g.positions_f32());
        netz.normals.extend(g.normals_f32());
        netz.uvs.extend(g.uvs_f32());
        netz.indices.extend(g.indices.iter().map(|i| i + base));
    }
    out
}

/// where things go: the block, how many pieces it has a side, a piece's side
#[derive(Clone, Copy)]
pub struct Ort {
    pub cell: f64,
    pub id: CellId,
    pub stueck: f64,
}

/// the stand-in of what a script built (`texturen`: zellstufe's list; `grund`: the ground under it)
pub fn bauen(mut geo: Geo, texturen: &[(String, crate::geodatei::TexDatei)], ort: Ort, t: &Texel, bc7: u32, mit_bild: bool, grund: &Grund) -> Result<Ferne, String> {
    let t0 = plat::time_us();
    let Ort { cell, id, stueck } = ort;
    let grid = Grid::new(cell).ok_or("die Größe der Zellen")?;
    let o = grid.origin(id).to_array();
    let grund = grund.bei(o);
    let je = (cell / stueck) as usize;
    if !(1..=15).contains(&je) || je as f64 * stueck != cell {
        return Err(String::from("--stueck teilt die Zelle nicht"));
    }
    // (the terrain wave) a plate that nobody sees and no paving covers is no part of the picture: the land that the game draws itself,
    // the walls that only stop a body
    let platten: Vec<bool> = geo.parts.iter().map(|p| {
        geo.materials[p.material as usize].name == ONLY_COLLISION && !geo.parts.iter().any(|b| b.name.strip_prefix("belag ").is_some_and(|n| n == p.name))
    }).collect();
    let mut weg = platten.iter();
    geo.parts.retain(|_| !*weg.next().unwrap_or(&false));
    let tabelle = aus_srgb();
    // ---- the materials as rays find them
    let mut farben = Vec::with_capacity(geo.materials.len());
    let mut arten = Vec::with_capacity(geo.materials.len());
    let mut quellen: Vec<Option<usize>> = Vec::new();
    for m in &geo.materials {
        let mut f = Farbe { rgb: m.color, alpha: m.alpha, stufen: Vec::new() };
        let art = art_von(&m.texture);
        let q = if m.texture.is_empty() { None } else { Some(texturen.iter().position(|t| t.1.spec == m.texture).ok_or_else(|| format!("{}: die Textur {} fehlt in der Liste", m.name, m.texture))?) };
        if let (Some(q), Art::Fest) = (q, art) {
            let k = ktx(&format!("{}.farbe.ktx2", texturen[q].0))?;
            for st in (0..k.levels.len()).filter(|st| k.size >> st <= 256) {
                let px = rgba(&k, st)?;
                f.stufen.push(((k.size >> st).max(1), px.chunks_exact(4).map(|c| [tabelle[c[0] as usize], tabelle[c[1] as usize], tabelle[c[2] as usize]]).collect()));
            }
        }
        quellen.push(q);
        farben.push(f);
        arten.push(art);
    }
    // (the ground's plates carry the shell, their paving the colour: the rays from above meet it first; an edge of a plate that shows
    // has the pavings' mean)
    if let Some(k) = geo.materials.iter().position(|m| m.name == ONLY_COLLISION) {
        let mut belag: Vec<u32> = geo.parts.iter().filter(|p| only_picture(p)).map(|p| p.material).collect();
        belag.sort_unstable();
        belag.dedup();
        let summe = belag.iter().fold([0.0f32; 3], |s, &m| add(s, farben[m as usize].mittel()));
        if !belag.is_empty() {
            farben[k] = Farbe { rgb: mal(summe, 1.0 / belag.len() as f32), alpha: 1.0, stufen: Vec::new() };
        }
    }
    // ---- the parts in the block's frame, each with its piece; the shell of those that are no trees
    let (mut teile, mut nummer) = (Vec::new(), Vec::new());
    let mut stuecke = Vec::with_capacity(geo.parts.len());
    for (i, p) in geo.parts.iter_mut().enumerate() {
        stuecke.push(stueck_von(&p.positions, &grid, id, stueck));
        for q in &mut p.positions {
            *q = [(q[0] as f64 - o[0]) as f32, (q[1] as f64 - o[1]) as f32, (q[2] as f64 - o[2]) as f32];
        }
        if arten[p.material as usize] == Art::Fest {
            nummer.push(i as u32);
            // (a paving is never a body of the shell: its plate is, in its piece; the rays find the paving on it)
            let grob = if only_picture(p) { Grob { ab: f32::NEG_INFINITY, kleinst: f32::INFINITY, ..Grob::default() } } else { Grob::default() };
            teile.push(Teil { p: p.positions.clone(), d: p.indices.clone(), grob });
        }
    }
    let ganz = geo.triangles();
    let h = huelle(&teile, &MASSE, &grund);
    drop(teile);
    let t1 = plat::time_us();
    // ---- the charts
    let mut alle: Vec<Karte> = Vec::new();
    let mut steht = vec![false; h.alle.len()];
    let mut dreiecke = 0;
    for (i, k) in &h.huelle {
        steht[*i as usize] = true;
        dreiecke += k.d.len();
        let teil = nummer[h.alle[*i as usize].teil as usize];
        alle.extend(karten(*i, stuecke[teil as usize], k, t, geo.parts[teil as usize].material, &grund));
    }
    let mut am_boden = vec![false; h.alle.len()];
    for k in alle.iter().filter(|k| k.boden) {
        am_boden[k.koerper as usize] = true;
    }
    let boden = bodenkarte(&mut alle, t.boden);
    let mut fleck: BTreeMap<u32, usize> = alle.iter().filter_map(|k| k.fleck).map(|m| (m, 0)).collect();
    for (n, f) in fleck.values_mut().enumerate() {
        *f = n;
    }
    // ---- their places: the spots of one colour are squares of 4 texels, 64 to a square of 32, on the first page
    let flecken = fleck.len().div_ceil(64);
    let mut rechtecke: Vec<(usize, usize)> = vec![(32, 32); flecken];
    // (the ground's picture is the last of `alle`: no triangles of its own in the mesh)
    alle.extend(boden);
    let gross: Vec<usize> = (0..alle.len()).filter(|&i| alle[i].fleck.is_none() && (!alle[i].boden || alle[i].koerper == u32::MAX)).collect();
    rechtecke.extend(gross.iter().map(|&i| (alle[i].b, alle[i].h)));
    let mut offen: Vec<usize> = (0..rechtecke.len()).collect();
    offen.sort_by_key(|&i| (i >= flecken, core::cmp::Reverse(rechtecke[i].1), core::cmp::Reverse(rechtecke[i].0), i));
    let mut wo: Vec<(usize, usize, usize)> = vec![(0, 0, 0); rechtecke.len()];
    let mut seiten: Vec<usize> = Vec::new();
    while !offen.is_empty() {
        let summe: usize = offen.iter().map(|&i| rechtecke[i].0 * rechtecke[i].1).sum();
        let mut s = 128;
        let gelegt = loop {
            if s >= SEITE_MAX || summe <= s * s {
                let w = packen(&rechtecke, &offen, s);
                if s >= SEITE_MAX || offen.iter().all(|&i| w[i].is_some()) {
                    break w;
                }
            }
            s *= 2;
        };
        let vor = offen.len();
        offen.retain(|&i| {
            if let Some((x, y)) = gelegt[i] {
                wo[i] = (seiten.len(), x, y);
            }
            gelegt[i].is_none()
        });
        if offen.len() == vor {
            return Err(String::from("eine Karte passt auf keine Seite"));
        }
        seiten.push(s);
    }
    for (j, &i) in gross.iter().enumerate() {
        (alle[i].seite, alle[i].x, alle[i].y) = wo[flecken + j];
    }
    let wo_boden = alle.last().filter(|k| k.koerper == u32::MAX).map(|k| (k.seite, k.x, k.y));
    for k in &mut alle {
        if let (true, Some(w)) = (k.boden, wo_boden) {
            (k.seite, k.x, k.y) = w;
        }
        if let Some(m) = k.fleck {
            let n = fleck[&m];
            let (s, x, y) = wo[n / 64];
            (k.seite, k.x, k.y) = (s, x + (n % 8) * 4, y + (n % 64 / 8) * 4);
        }
    }
    // ---- the triangles the rays look for, each with the body it belongs to
    let (mut woher, mut d) = (Vec::new(), Vec::new());
    let mut je_teil: Vec<Vec<u32>> = vec![Vec::new(); nummer.len()];
    for (i, k) in h.alle.iter().enumerate().take(h.alle.len() - h.ganze) {
        je_teil[k.teil as usize].push(i as u32);
    }
    let bits = |q: P| q.map(|x| (x + 0.0).to_bits());
    for (n, &i) in nummer.iter().enumerate() {
        let p = &geo.parts[i as usize];
        let eigene = &je_teil[n];
        let mut punkte: BTreeMap<[u32; 3], u32> = BTreeMap::new();
        if eigene.len() > 1 {
            for &k in eigene {
                punkte.extend(h.alle[k as usize].p.iter().map(|&q| (bits(q), k)));
            }
        }
        for (t, ix) in p.indices.chunks_exact(3).enumerate() {
            let e = [p.positions[ix[0] as usize], p.positions[ix[1] as usize], p.positions[ix[2] as usize]];
            let k = if eigene.len() == 1 { Some(eigene[0]) } else { punkte.get(&bits(e[0])).copied() };
            if let Some(k) = k {
                woher.push((i, t as u32, k));
                d.push(e);
            }
        }
    }
    let baum_netze = baeume(&geo, &arten, &stuecke);
    let malen = Arc::new(Malen { baum: Baum::neu(&d), woher, steht, boden: am_boden, farben, geo });
    drop(d);
    let t2 = plat::time_us();
    let alle = Arc::new(alle);
    let mut reihe = gross.clone();
    reihe.sort_by_key(|&i| (core::cmp::Reverse(alle[i].b * alle[i].h), i));
    let gemalt = {
        let (m, a, r) = (malen.clone(), alle.clone(), Arc::new(reihe.clone()));
        auf_allen_kernen(reihe.len(), move |i| m.karte(&a[r[i]]))
    };
    let t3 = plat::time_us();
    // ---- the pages
    let mut bilder: Vec<Vec<Option<P>>> = seiten.iter().map(|s| vec![None; s * s]).collect();
    for (&i, px) in reihe.iter().zip(&gemalt) {
        let k = &alle[i];
        for y in 0..k.h {
            let von = (k.y + y) * seiten[k.seite] + k.x;
            bilder[k.seite][von..von + k.b].copy_from_slice(&px[y * k.b..(y + 1) * k.b]);
        }
    }
    for k in alle.iter() {
        if let Some(m) = k.fleck {
            let c = malen.farben[m as usize].mittel();
            for y in 0..4 {
                let von = (k.y + y) * seiten[k.seite] + k.x;
                bilder[k.seite][von..von + 4].fill(Some(c));
            }
        }
    }
    let mut dateien = Vec::new();
    let mut erstes = None;
    for (n, (b, &s)) in bilder.iter_mut().zip(&seiten).enumerate() {
        auffuellen(b, s);
        let px: Vec<u8> = b
            .iter()
            .flat_map(|c| {
                let c = c.unwrap_or([0.1; 3]).map(|x| nach_srgb(&tabelle, x));
                [c[0], c[1], c[2], 255]
            })
            .collect();
        if n == 0 && mit_bild {
            erstes = Some((s, px.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], c[3]]).collect()));
        }
        let levels = Arc::new(schaerfer(render3d::mip_chain(&TextureData { width: s as u32, height: s as u32, rgba: &px, srgb: true, nearest: false })));
        let key = source_key(&levels, true, false, Some(bc7));
        let l = levels.clone();
        let bloecke: Option<Vec<Vec<u8>>> = auf_allen_kernen(levels.len(), move |i| render3d::rgba_to_bc7(&l[i], (s as u32 >> i).max(1), bc7)).into_iter().collect();
        let k = Ktx2 { format: TexelFormat::Bc7, srgb: true, size: s as u32, levels: bloecke.ok_or("BC7")? };
        dateien.push(Datei { name: format!("fern_{}_{}_{n}", id.x, id.z), key, datei: k.write().ok_or("nicht im KTX2 der Untermenge")? });
    }
    let t4 = plat::time_us();
    // ---- the materials: a page each, then the trees'
    let mut pack = Pack::new(cell);
    let matt = |name: &str, t: usize| {
        let mut m = PackMaterial::color(name, [1.0; 4]);
        m.metallic = 0.0;
        m.roughness = 0.85;
        m.base_color_texture = TexSlot { texture: t as u32, sampling: TexSlot::LINEAR };
        m
    };
    for (n, d) in dateien.iter().enumerate() {
        pack.materials.push(matt(&format!("fern {} {} {n}", id.x, id.z), n));
        pack.textures.push(PackTexture { name: d.name.clone(), srgb: true });
    }
    let mut baum_material: BTreeMap<u32, u32> = BTreeMap::new();
    for (_, m) in baum_netze.keys() {
        if baum_material.contains_key(m) {
            continue;
        }
        let g = &malen.geo.materials[*m as usize];
        let k = ktx(&format!("{}.farbe.ktx2", texturen[quellen[*m as usize].ok_or("ein Baum ohne Textur")?].0))?;
        let ab = (0..k.levels.len()).find(|&l| k.size >> l <= BAUM_TEXEL).unwrap_or(0);
        let klein = Ktx2 { format: k.format, srgb: k.srgb, size: (k.size >> ab).max(1), levels: k.levels[ab..].to_vec() };
        let mut pm = matt(&format!("fern {}", g.name), pack.textures.len());
        if arten[*m as usize] == Art::Blatt {
            (pm.alpha, pm.alpha_cutoff) = (AlphaMode::Mask, 0.5);
        }
        let name = format!("fern_{}", g.name.chars().map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { '_' }).collect::<String>());
        pack.textures.push(PackTexture { name: name.clone(), srgb: true });
        dateien.push(Datei { name, key: source_key(&klein.levels, true, false, Some(bc7)), datei: klein.write().ok_or("nicht im KTX2 der Untermenge")? });
        baum_material.insert(*m, pack.materials.len() as u32);
        pack.materials.push(pm);
    }
    // ---- the meshes: a piece and a material each, at the piece's corner
    let ecke = |st: u8| [(st as usize % je) as f32 * stueck as f32, 0.0, (st as usize / je) as f32 * stueck as f32];
    let mut netze: BTreeMap<(u8, u32), CellMesh> = BTreeMap::new();
    for k in alle.iter().filter(|k| k.koerper != u32::MAX) {
        let (s, e) = (seiten[k.seite] as f32, ecke(k.stueck));
        let netz = netze.entry((k.stueck, k.seite as u32)).or_default();
        // (a chart's corners once each)
        let mut da: BTreeMap<[u32; 8], u32> = BTreeMap::new();
        for ((t, n), q) in k.d.iter().zip(&k.normalen).zip(&k.ecken) {
            for c in 0..3 {
                let uv = match k.fleck {
                    Some(_) => [(k.x as f32 + 2.0) / s, (k.y as f32 + 2.0) / s],
                    None => [(k.x as f32 + RAND as f32 + (q[c][0] - k.von[0]) / k.texel) / s, (k.y as f32 + RAND as f32 + (q[c][1] - k.von[1]) / k.texel) / s],
                };
                let (p, n) = (sub(t[c], e), n[c]);
                let key = [p[0], p[1], p[2], n[0], n[1], n[2], uv[0], uv[1]].map(|v| (v + 0.0).to_bits());
                let v = *da.entry(key).or_insert_with(|| {
                    netz.positions.push(p);
                    netz.normals.push(n);
                    netz.uvs.push(uv);
                    (netz.positions.len() - 1) as u32
                });
                netz.indices.push(v);
            }
        }
    }
    let mut baum_dreiecke = 0;
    let mut je_art = [0usize; 3];
    for ((st, m), mut netz) in baum_netze {
        baum_dreiecke += netz.indices.len() / 3;
        je_art[match arten[m as usize] { Art::Krone => 0, Art::Blatt => 1, _ => 2 }] += netz.indices.len() / 3;
        let e = ecke(st);
        for p in &mut netz.positions {
            *p = sub(*p, e);
        }
        netze.insert((st, baum_material[&m]), netz);
    }
    let mut zelle = CellData::new(id, cell);
    for ((st, m), netz) in netze {
        let e = ecke(st);
        zelle.instances.push(CellInstance { mesh: zelle.meshes.len() as u32, material: m, pos: [e[0] as f64, 0.0, e[2] as f64], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
        zelle.meshes.push(netz);
    }
    let ecken: usize = zelle.meshes.iter().map(|m| m.positions.len()).sum();
    let s_ = |a: u64, b: u64| (b - a) as f64 / 1e6;
    let bericht = format!(
        "Ferne {} {}: {} Dreiecke von {ganz} (die Hülle {dreiecke}, Bäume {baum_dreiecke}: Kronen {}, Blätter {}, Holz {}), {ecken} Ecken, {} Instanzen; {} Karten auf {} Seiten ({}), {} Farben\n  Körper: {} im Ganzen, {} bleiben, {} liegen auf größeren, {} zu klein, {} stehen für viele; {} Dreiecke sieht niemand\n  Hülle {:.1} s ({:.1} und {:.1}), Baum {:.1} s, Strahlen {:.1} s, Texturen {:.1} s\n",
        id.x,
        id.z,
        zelle.meshes.iter().map(|m| m.triangles()).sum::<u64>(),
        je_art[0],
        je_art[1],
        je_art[2],
        zelle.instances.len(),
        gross.len(),
        seiten.len(),
        seiten.iter().map(|s| format!("{s}")).collect::<Vec<_>>().join(", "),
        fleck.len(),
        h.alle.len(),
        h.huelle.len(),
        h.liegt_auf,
        h.zu_klein,
        h.ganze,
        h.verdeckt,
        s_(t0, t1),
        h.zeiten[0],
        h.zeiten[1],
        s_(t1, t2),
        s_(t2, t3),
        s_(t3, t4)
    );
    let mut bericht = bericht;
    if mit_bild {
        // (the ledger: what the shell is made of)
        let mut je: BTreeMap<String, [usize; 5]> = BTreeMap::new();
        for (i, k) in &h.huelle {
            let x = je.entry(malen.geo.parts[nummer[h.alle[*i as usize].teil as usize] as usize].name.clone()).or_default();
            (x[0], x[1]) = (x[0] + 1, x[1] + k.d.len());
        }
        for k in alle.iter().filter(|k| k.koerper != u32::MAX) {
            let x = je.entry(malen.geo.parts[nummer[h.alle[k.koerper as usize].teil as usize] as usize].name.clone()).or_default();
            if k.fleck.is_none() {
                (x[2], x[3]) = (x[2] + 1, x[3] + if k.boden { 0 } else { k.b * k.h });
            } else {
                x[4] += 1;
            }
        }
        let mut v: Vec<(String, [usize; 5])> = je.into_iter().collect();
        for (was, n) in [("Texel", 3), ("Dreiecke", 1)] {
            v.sort_by_key(|x| core::cmp::Reverse(x.1[n]));
            bericht.push_str(&format!("  nach {was}: Name, Körper, Dreiecke, Karten, Texel, einfarbig\n"));
            for (n, x) in v.iter().take(40) {
                bericht.push_str(&format!("    {n:<28} {:>6} {:>7} {:>6} {:>9} {:>6}\n", x[0], x[1], x[2], x[3], x[4]));
            }
        }
    }
    Ok(Ferne { pack, zelle, texturen: dateien, bericht, bild: erstes })
}

fn bake(dir: &str, args: &[String]) -> Result<(), String> {
    let t0 = plat::time_us();
    let read = |f: &str| plat::read_file(f).ok_or_else(|| format!("kann {f} nicht lesen"));
    let opt = crate::zellkern::options(args)?;
    let id = opt.one_cell.ok_or("--fernteil braucht --eine-zelle X,Z")?;
    let f = arg(args, "--geo").ok_or("--geo DATEI fehlt")?;
    let mut g = Geo::decode(&read(f)?).map_err(|e| format!("{f}: {e}"))?;
    if args.iter().any(|a| a == "--ausschnitt") {
        ausschnitt(&mut g, &Grid::new(opt.cell).ok_or("die Größe der Zellen")?, id);
    }
    let liste = read(arg(args, "--texturliste").ok_or("--texturliste DATEI fehlt")?)?;
    let texturen = texturliste(&String::from_utf8(liste).map_err(|_| "--texturliste: kein UTF-8")?)?;
    let mut t = Texel::default();
    if let Some(v) = arg(args, "--fern-texel") {
        let w: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).filter(|x: &f32| *x >= 0.01 && *x <= 4.0).collect();
        if w.len() != 3 {
            return Err(String::from("--fern-texel WAND,DACH,BODEN (Meter je Texel)"));
        }
        t = Texel { wand: w[0], dach: w[1], boden: w[2] };
    }
    let bc7 = crate::texkern::bc7_level(arg(args, "--bc7").unwrap_or("normal")).flatten().ok_or("--bc7 schnell, normal oder gruendlich")?;
    let bild = arg(args, "--fern-bild");
    let fe = bauen(g, &texturen, Ort { cell: opt.cell, id, stueck: opt.piece.unwrap_or(opt.cell) }, &t, bc7, bild.is_some(), &Grund::aus(args)?)?;
    let dir = dir.trim_end_matches(['/', '\\']);
    for sub in ["", "/cells", "/tex"] {
        if !plat::mkdir(&format!("{dir}{sub}")) {
            return Err(format!("kann den Ordner {dir}{sub} nicht anlegen"));
        }
    }
    let mut pack = fe.pack.clone();
    let bytes = fe.zelle.encode_compact(&opt.compact.unwrap_or_default());
    pack.cells.push(PackCell { id, bytes: bytes.len() as u64, counts: fe.zelle.counts(), bounds: fe.zelle.bounds() });
    write_whole(&format!("{dir}/{}", cell_path(id)), &bytes)?;
    let mut txt = String::new();
    let mut groesse = 0;
    for x in &fe.texturen {
        write_whole(&format!("{dir}/{}", texture_path(&x.name)), &x.datei)?;
        groesse += x.datei.len();
        // (its place relative to the piece: the store moves the folder)
        txt.push_str(&format!("{}\t1\t{:032x}\t{:016x}\t{}\t{}\t{}\n", x.name, x.key, fnv(&x.datei), hex(&crypto::sha2::sha256(&x.datei)), x.datei.len(), texture_path(&x.name)));
    }
    write_whole(&format!("{dir}/texturen.txt"), txt.as_bytes())?;
    if let (Some(p), Some((s, px))) = (bild, fe.bild()) {
        write_whole(p, &img_png::encode(px, s, s, s * 4, false))?;
    }
    let b = format!("{}  Zelle {:.2} MB, Texturen {:.2} MB, zusammen {:.1} s\n", fe.bericht, bytes.len() as f64 / 1e6, groesse as f64 / 1e6, (plat::time_us() - t0) as f64 / 1e6);
    write_whole(&format!("{dir}/bericht.txt"), b.as_bytes())?;
    // (last: a piece without its pack is not finished)
    write_whole(&format!("{dir}/teil.pack"), &pack.encode())?;
    out(&b);
    Ok(())
}

/// modeltool --fernteil ORDNER ...: 0, 2 what is wrong
pub fn command(dir: &str, args: &[String]) -> i32 {
    match bake(dir, args) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            2
        }
    }
}
