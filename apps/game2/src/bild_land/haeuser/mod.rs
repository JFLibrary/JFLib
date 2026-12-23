// bild_land/haeuser -- what stands in a place and the ground between it: towns, villages, single farms, works, barracks
//
//   farben, stoffe, fenster   the colours, the materials, the pictures of storeys, windows, doors (all painted here)
//   form                      faces into meshes; a wing's frame
//   wand, dach, sonder        a wing's walls, its roof; buildings that are no box
//   flaechen                  polygons on the land: yards, lawns, paving
//   zellen                    the nearer town: squares of 200 m that come and go with the eye
//
// Three stages.  Far (to 9.5 km): a kilometre's buildings are one mesh of coloured bodies with their roofs (`bauen`, shown as long as the nearer
// one is not there).  Middle (to about 2 km): storeys as pictures, dormers, chimneys, parapets, balconies.  Near (300 m): holes with windows in
// them, cornices, beams, tiles.  All three take their measures and colours from the same tables, so nothing jumps where they meet.

pub mod baeume;
pub mod dach;
pub mod dinge;
pub mod farben;
pub mod fenster;
pub mod flaechen;
pub mod form;
pub mod modelle;
pub mod plaetze;
pub mod sonder;
pub mod stoffe;
pub mod wand;
pub mod zaun;
pub mod zellen;

use alloc::vec::Vec;

use landstrich::orte::Ort;
use landstrich::typen::{merkmal, Haus, Trakt, P};
use landstrich::Landstrich;

use super::{boden, Bau, Wann, Welt, HUB, KACHEL};
use form::{Bauplatz, Rahmen};

pub use stoffe::{fassaden_a, fassaden_b, gruende, stoffe};

/// (for the measurements) the longest a square's far picture and grounds took (µs), the most points of one
pub static FERNZEIT: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
pub static FERNPUNKTE: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stufe {
    Fern,
    Mittel,
    Nah,
}

/// what the picture has to know of a place beyond what the crate says
#[derive(Default)]
pub struct Ortsbild {
    /// for each house its floor and the lowest ground under it
    pub null: Vec<[f32; 2]>,
    /// for each ground how many lie under it
    pub schicht: Vec<u8>,
    pub korb: flaechen::Flaechenkorb,
    /// how far inside its outline a place lies (0 .. 1 at SAUM m and more), a sample every SAUM_JE m
    saum: Vec<u8>,
    /// trees that are not there (land_boden.rs baeume_im_weg)
    ohne: Vec<u32>,
    n: i32,
    halb: f32,
}

/// the far view's fields lie HUB over the ground, a place's grounds do not: so far inside its outline the one goes over into the other
const SAUM: f32 = 45.0;
const SAUM_JE: f32 = 20.0;
/// a place's lowest ground over the land in the far view, a layer's height there; the same near by
const FERN_HUB: f32 = 0.16;
const FERN_LAGE: f32 = 0.05;
const NAH_GRAS: f32 = 0.012;
const NAH_HUB: f32 = 0.024;
const NAH_LAGE: f32 = 0.009;
/// the grids the grounds are laid on
const FERN_JE: f32 = 25.0;
const NAH_JE: f32 = 8.0;

impl Ortsbild {
    pub fn neu(l: &'static Landstrich, o: &Ort) -> Ortsbild {
        let b = &o.bestand;
        let null = b.haeuser.iter().map(|h| {
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for t in b.teile(h) {
                for (p, q) in [(0.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    let e = t.ecke(p, q);
                    let y = boden(l, (o.x + e.0) as f64, (o.z + e.1) as f64) as f32;
                    (lo, hi) = (lo.min(y), hi.max(y));
                }
            }
            if lo > hi {
                let y = boden(l, (o.x + h.x) as f64, (o.z + h.z) as f64) as f32;
                (lo, hi) = (y, y);
            }
            // (the same floor as its body has: game2_core land_boden.rs)
            [hi + 0.15, lo - 0.6]
        }).collect();
        // ---- the way in from its outline
        let halb = b.umriss.iter().fold(0.0f32, |m, p| m.max(p.0.abs()).max(p.1.abs())) + SAUM_JE;
        let n = if b.umriss.len() < 3 { 0 } else { (2.0 * halb / SAUM_JE) as i32 + 1 };
        let mut saum = Vec::with_capacity((n * n) as usize);
        for k in 0..n {
            for i in 0..n {
                let (x, z) = (i as f32 * SAUM_JE - halb, k as f32 * SAUM_JE - halb);
                let mut d = f32::MAX;
                if landstrich::siedlung::geo::drin(&b.umriss, (x, z)) {
                    for j in 0..b.umriss.len() {
                        let (p, q) = (b.umriss[j], b.umriss[(j + 1) % b.umriss.len()]);
                        d = d.min(landstrich::point_segment_dist_sq(x, z, p.0, p.1, q.0, q.1));
                    }
                    saum.push((255.0 * (form::wurzel(d) / SAUM).min(1.0)) as u8);
                } else {
                    saum.push(0);
                }
            }
        }
        Ortsbild { null, schicht: flaechen::schichten(b), korb: flaechen::Flaechenkorb::neu(&b.flaechen), ohne: game2_core::land_boden::baeume_im_weg(b), saum, n, halb }
    }

    /// 0 outside of the place .. 1 well inside
    pub fn innen(&self, x: f32, z: f32) -> f32 {
        let (u, v) = ((x + self.halb) / SAUM_JE, (z + self.halb) / SAUM_JE);
        if u < 0.0 || v < 0.0 || u >= (self.n - 1) as f32 || v >= (self.n - 1) as f32 {
            return 0.0;
        }
        let (i, k) = (u as i32, v as i32);
        let (s, t) = (u - i as f32, v - k as f32);
        let q = |a: i32, b: i32| self.saum[((k + b) * self.n + i + a) as usize] as f32 / 255.0;
        let (a, b) = (q(0, 0) + (q(1, 0) - q(0, 0)) * s, q(0, 1) + (q(1, 1) - q(0, 1)) * s);
        a + (b - a) * t
    }
}

impl Welt {
    /// how far inside a place (x, z) lies: 0 outside .. 1.  The far view's sheets lie HUB over the ground so that the coarse ground does not come
    /// through; in a place they come down to it (`senken`)
    pub fn im_ort(&self, x: f64, z: f64) -> f64 {
        let mut k = 0.0f32;
        for &n in self.orte.an(x as f32, z as f32) {
            let o = &self.l.orte[n as usize];
            k = k.max(self.ortsbild[n as usize].innen((x - o.x as f64) as f32, (z - o.z as f64) as f32));
        }
        k as f64
    }

    /// what lies on the ground at (x, z) in a place
    pub fn grund(&self, x: f64, z: f64) -> Option<landstrich::typen::Grund> {
        for &n in self.orte.an(x as f32, z as f32) {
            let o = &self.l.orte[n as usize];
            if let g @ Some(_) = flaechen::grund_an(self.l, n as usize, &self.ortsbild[n as usize].korb, (x - o.x as f64) as f32, (z - o.z as f64) as f32) {
                return g;
            }
        }
        None
    }
}

/// what of the ground's four layers (heather, grass, sand, earth) lies at a place of a town or village: grass grows only where nobody mows and
/// nothing is paved.  (The plants ask for the weights themselves: where all are small nothing grows, the ground looks the same.)  None: outside
pub fn bewuchs(w: &Welt, x: f64, z: f64) -> Option<[u8; 4]> {
    use landstrich::typen::Grund as G;
    if w.im_ort(x, z) < 0.03 {
        return None;
    }
    Some(match w.grund(x, z) {
        Some(G::Wiese | G::Obst) => [5, 235, 10, 5],
        Some(G::Brache) => [30, 150, 30, 45],
        Some(G::Rasen | G::Park | G::Garten | G::Spielplatz | G::Friedhof | G::Sportplatz) | None => [0, 27, 3, 3],
        Some(G::Nutzgarten | G::Acker | G::Hof | G::Lagerplatz) => [0, 5, 14, 32],
        Some(_) => [0, 0, 14, 38],
    })
}

/// a square's part that is always there: the buildings from afar, the grounds (from afar, near by)
pub fn bauen(w: &Welt, b: &mut Bau, i: i32, k: i32) {
    let inh = w.an(i, k);
    if inh.leer() && inh.flaechen.is_empty() && inh.umrisse.is_empty() {
        return;
    }
    let (uhr, vorher) = (plat::time_us(), b.teile.len());
    let mut bp = Bauplatz::neu(b.um);
    for &(o, h) in &inh.haeuser {
        haus(w, &mut bp, o as usize, h as usize, Stufe::Fern);
    }
    zaeune(w, &mut bp, i, k, Stufe::Fern, &|_, _| true);
    // ---- the trees as one sees them from afar
    let l = w.l;
    let netz = bp.netz(stoffe::GLATT);
    for &(o, n) in &inh.baeume {
        let ort = &l.orte[o as usize];
        let t = &ort.bestand.baeume[n as usize];
        if w.ortsbild[o as usize].ohne.binary_search(&n).is_ok() {
            continue;
        }
        let (x, z) = ((ort.x + t.x) as f64, (ort.z + t.z) as f64);
        let y = boden(l, x, z) as f32;
        baeume::kugel(netz, t.art, [(x - b.um[0]) as f32, y, (z - b.um[1]) as f32], t.hoch, farben::baum(t.art, n).mitte(0.0), n);
    }
    b.teile.extend(bp.teile.into_iter().map(|(s, m)| (s, Wann::Weit, m)));
    grund(w, b, i, k);
    FERNPUNKTE.fetch_max(b.teile[vorher..].iter().map(|t| t.2.0.len()).sum(), core::sync::atomic::Ordering::Relaxed);
    FERNZEIT.fetch_max(plat::time_us() - uhr, core::sync::atomic::Ordering::Relaxed);
}

fn strich<'a, 'b>(m: &'a mut crate::bild_weite::Netz, b: &'a mut flaechen::Netzboden<'b>, hub: f32) -> plaetze::Strich<'a, 'b> {
    plaetze::Strich { m, b, hub, seite: KACHEL as f32, um: 0.5 * KACHEL as f32, farbe: farben::LINIE }
}

/// a polygon of a place about a square's corner
fn ecken(ort: &Ort, e: [f64; 2], von: &[P], p: &mut Vec<P>) {
    p.clear();
    p.extend(von.iter().map(|q| ((ort.x as f64 + q.0 as f64 - e[0]) as f32, (ort.z as f64 + q.1 as f64 - e[1]) as f32)));
}

/// how a ground's picture lies on it
fn lage(art: landstrich::typen::Grund, p: &[P], stoff: super::Stoff) -> flaechen::Lage {
    let mal = 1.0 / stoffe::weite(stoff);
    if flaechen::eigene_lage(art) { let (o, u) = flaechen::richtung(p); flaechen::Lage { o, u, mal, fest: None } } else { flaechen::Lage { o: (0.0, 0.0), u: (1.0, 0.0), mal, fest: None } }
}

/// the grounds of a square as they are seen from afar and from the air
fn grund(w: &Welt, b: &mut Bau, i: i32, k: i32) {
    let l = w.l;
    let inh = w.an(i, k);
    let e = w.ecke(i, k);
    let um = 0.5 * KACHEL as f32;
    // (the ground's own height with its beds; at the place's edge up to where the fields lie)
    let hoehe = |x: f64, z: f64| { let k = w.im_ort(x, z); (boden(l, x, z) + (FERN_HUB as f64 - HUB) * k + (1.0 - k) * -0.18) as f32 };
    let mut netz = flaechen::Netzboden::neu(e[0], e[1], KACHEL as f32, FERN_JE, &hoehe);
    let mut p: Vec<P> = Vec::new();
    // ---- the place's own ground: grass
    for &o in &inh.umrisse {
        let ort = &l.orte[o as usize];
        ecken(ort, e, &ort.bestand.umriss, &mut p);
        flaechen::legen(b.netz(stoffe::WIESE, Wann::Fern), &mut netz, &p, 0.0, lage(landstrich::typen::Grund::Wiese, &p, stoffe::WIESE), KACHEL as f32, um);
    }
    // ---- its grounds
    for &(o, n) in &inh.flaechen {
        let ort = &l.orte[o as usize];
        let f = &ort.bestand.flaechen[n as usize];
        let nr = w.ortsbild[o as usize].schicht[n as usize] as f32;
        ecken(ort, e, &f.ecken, &mut p);
        let stoff = flaechen::belag(f.art);
        flaechen::legen(b.netz(stoff, Wann::Fern), &mut netz, &p, FERN_LAGE * (1.0 + nr), lage(f.art, &p, stoff), KACHEL as f32, um);
        if plaetze::hat(f.art) {
            plaetze::zeichnen(&mut strich(b.netz(stoffe::GLATT, Wann::Fern), &mut netz, FERN_LAGE * (1.5 + nr)), f.art, &p, 0.26);
        }
    }
    // ---- the barracks' landing place
    for &o in &inh.umrisse {
        let ort = &l.orte[o as usize];
        if let Some(((x, z), r)) = ort.bestand.kaserne.as_ref().map(|k| k.landeplatz) {
            let m = ((ort.x as f64 + x as f64 - e[0]) as f32, (ort.z as f64 + z as f64 - e[1]) as f32);
            plaetze::landeplatz(&mut strich(b.netz(stoffe::GLATT, Wann::Fern), &mut netz, FERN_LAGE * 8.0), m, r);
        }
    }
}

/// the same grounds as one walks on them, on the ground itself (about the square's middle)
fn grund_nah(w: &Welt, i: i32, k: i32) -> Bauplatz {
    let l = w.l;
    let inh = w.an(i, k);
    let e = w.ecke(i, k);
    let um = 0.5 * KACHEL as f32;
    let mut b = Bauplatz::neu([e[0] + 0.5 * KACHEL, e[1] + 0.5 * KACHEL]);
    let hoehe = |x: f64, z: f64| boden(l, x, z) as f32;
    let mut netz = flaechen::Netzboden::neu(e[0], e[1], KACHEL as f32, NAH_JE, &hoehe);
    let mut p: Vec<P> = Vec::new();
    // ---- what lies where, a point every 2 m: 0 nothing (streets, what is beside them), 1 soft, 2 paved
    const N: usize = (KACHEL * 0.5) as usize;
    let mut was = alloc::vec![0u8; N * N];
    for &(o, n) in &inh.flaechen {
        use landstrich::typen::Grund as G;
        let ort = &l.orte[o as usize];
        let f = &ort.bestand.flaechen[n as usize];
        ecken(ort, e, &f.ecken, &mut p);
        flaechen::punkte(&p, 2.0, N, &mut |q| was[q] = 1 + matches!(f.art, G::Pflaster | G::Asphalt | G::Beton | G::Parkplatz | G::Exerzierplatz) as u8);
    }
    // ---- where nothing does: short grass, between paved grounds setts; not where a brook runs through
    let je = (NAH_JE * 0.5) as i32;
    let mut art: Vec<u8> = (0..(N as i32 / je) * (N as i32 / je)).map(|q| {
        let (i, k) = (q % (N as i32 / je), q / (N as i32 / je));
        let (mut leer, mut hart, mut weich) = (false, 0, 0);
        for b in -1..=je {
            for a in -1..=je {
                let (x, z) = (i * je + a, k * je + b);
                if x < 0 || z < 0 || x >= N as i32 || z >= N as i32 {
                    continue;
                }
                let w = was[z as usize * N + x as usize];
                leer |= w == 0;
                hart += (w == 2) as i32;
                weich += (w == 1) as i32;
            }
        }
        if !leer { 0 } else if hart > weich { 2 } else { 1 }
    }).collect();
    for (q, a) in art.iter_mut().enumerate() {
        let (i, k) = (q % (N / je as usize), q / (N / je as usize));
        if *a > 0 && l.wasser.nass((e[0] + (i as f64 + 0.5) * NAH_JE as f64) as f32, (e[1] + (k as f64 + 0.5) * NAH_JE as f64) as f32, 0.8 * NAH_JE) {
            *a = 0;
        }
    }
    for &o in &inh.umrisse {
        use landstrich::typen::Grund as G;
        let ort = &l.orte[o as usize];
        ecken(ort, e, &ort.bestand.umriss, &mut p);
        for (nr, g, stoff) in [(1u8, G::Rasen, stoffe::RASEN), (2, G::Pflaster, stoffe::PFLASTER)] {
            flaechen::legen_wo(b.netz(stoff), &mut netz, &p, NAH_GRAS, lage(g, &p, stoff), KACHEL as f32, um, &mut |i, k| art[k as usize * (N / je as usize) + i as usize] == nr);
        }
    }
    for &(o, n) in &inh.flaechen {
        let ort = &l.orte[o as usize];
        let f = &ort.bestand.flaechen[n as usize];
        // (a meadow is the ground's own grass)
        if flaechen::gruen(f.art) {
            continue;
        }
        let nr = w.ortsbild[o as usize].schicht[n as usize] as f32;
        ecken(ort, e, &f.ecken, &mut p);
        let stoff = flaechen::belag(f.art);
        flaechen::legen(b.netz(stoff), &mut netz, &p, NAH_HUB + NAH_LAGE * nr, lage(f.art, &p, stoff), KACHEL as f32, um);
        if plaetze::hat(f.art) {
            plaetze::zeichnen(&mut strich(b.netz(stoffe::GLATT), &mut netz, NAH_HUB + NAH_LAGE * (nr + 0.6)), f.art, &p, 0.12);
        }
        for (a, c, hoch) in plaetze::netze(f.art, &p) {
            let q = |v: P| [v.0 - um, hoehe(e[0] + v.0 as f64, e[1] + v.1 as f64), v.1 - um];
            if a.0.min(a.1) > 0.0 && a.0.max(a.1) < KACHEL as f32 {
                zaun::netz(&mut b, q(a), q(c), hoch);
            }
        }
    }
    for &o in &inh.umrisse {
        let ort = &l.orte[o as usize];
        if let Some(((x, z), r)) = ort.bestand.kaserne.as_ref().map(|k| k.landeplatz) {
            let m = ((ort.x as f64 + x as f64 - e[0]) as f32, (ort.z as f64 + z as f64 - e[1]) as f32);
            plaetze::landeplatz(&mut strich(b.netz(stoffe::GLATT), &mut netz, NAH_HUB + NAH_LAGE * 6.0), m, r);
        }
    }
    b
}

/// the fences of a square that belong to `in_zelle(their first point)`
fn zaeune(w: &Welt, bp: &mut Bauplatz, i: i32, k: i32, stufe: Stufe, hier: &dyn Fn(f64, f64) -> bool) {
    let l = w.l;
    let platt = w.platt.lock().clone();
    let mut p: Vec<form::V> = Vec::new();
    for &(o, n) in &w.an(i, k).zaeune {
        let ort = &l.orte[o as usize];
        let z = &ort.bestand.zaeune[n as usize];
        let Some(e) = z.punkte.first() else { continue };
        if !zaun::da(z.art, stufe) || !hier((ort.x + e.0) as f64, (ort.z + e.1) as f64) {
            continue;
        }
        // (a point at least every so many metres: it follows the ground)
        let je = match stufe { Stufe::Nah => 6.0f32, Stufe::Mittel => 14.0, Stufe::Fern => 40.0 };
        let wurf = n.wrapping_mul(0x9E37_79B9) >> 7;
        p.clear();
        let um = bp.um;
        let ort_an = |x: f32, z: f32| {
            let (x, z) = ((ort.x + x) as f64, (ort.z + z) as f64);
            [(x - um[0]) as f32, boden(l, x, z) as f32, (z - um[1]) as f32]
        };
        p.push(ort_an(e.0, e.1));
        for (q, s) in z.punkte.windows(2).enumerate() {
            let (dx, dz) = (s[1].0 - s[0].0, s[1].1 - s[0].1);
            let lang = form::wurzel(dx * dx + dz * dz);
            if lang < 0.05 {
                continue;
            }
            // ---- a piece that was run over: what stood before it ends there, its stones lie about
            let liegt = platt.contains(&(o as u16, n, q as u32));
            if liegt {
                zaun::zaun(bp, z, &p, stufe, wurf);
                p.clear();
                p.push(ort_an(s[0].0, s[0].1));
            }
            let zahl = (lang / je) as i32 + 1;
            for k in 1..=zahl {
                let t = k as f32 / zahl as f32;
                p.push(ort_an(s[0].0 + dx * t, s[0].1 + dz * t));
            }
            if liegt {
                zaun::truemmer(bp, z, &p, stufe, wurf);
                p.clear();
                p.push(ort_an(s[1].0, s[1].1));
            }
        }
        zaun::zaun(bp, z, &p, stufe, wurf);
    }
}

/// where the trees and the things of a square stand (`gross`: those that are seen from the air, else the small ones)
fn stellen(w: &Welt, i: i32, k: i32, um: [f64; 2], gross: bool, hier: &dyn Fn(f64, f64) -> bool, out: &mut dyn FnMut(f64, f64, modelle::Stelle)) {
    let l = w.l;
    let inh = w.an(i, k);
    if gross {
        for &(o, n) in &inh.baeume {
            let ort = &l.orte[o as usize];
            let t = &ort.bestand.baeume[n as usize];
            let (x, z) = ((ort.x + t.x) as f64, (ort.z + t.z) as f64);
            if w.ortsbild[o as usize].ohne.binary_search(&n).is_ok() {
                continue;
            }
            let q = form::wuerfel(n ^ o << 16, 3) * core::f32::consts::TAU;
            let g = baeume::gestalt(t.art);
            out(x, z, modelle::Stelle { was: (100 + baeume::nr(t.art) as u8, 0), ort: [(x - um[0]) as f32, boden(l, x, z) as f32, (z - um[1]) as f32], hin: (landstrich::math::sin(q), landstrich::math::cos(q)), gross: t.hoch / g.hoch, nr: zellen::stelle((ort.x + t.x, ort.z + t.z)) });
        }
    }
    for &(o, n) in &inh.dinge {
        let ort = &l.orte[o as usize];
        let d = &ort.bestand.dinge[n as usize];
        if dinge::gross(d.art) != gross {
            continue;
        }
        // (the barracks' mast comes with its flag: bild_fahnen.rs)
        if d.art == landstrich::typen::Dingart::Fahnenmast && ort.bestand.kaserne.as_ref().is_some_and(|k| (k.fahne.0 - d.x).abs() + (k.fahne.1 - d.z).abs() < 1.0) {
            continue;
        }
        let (x, z) = ((ort.x + d.x) as f64, (ort.z + d.z) as f64);
        if !hier(x, z) {
            continue;
        }
        // (a boat lies on the water)
        let y = if d.art == landstrich::typen::Dingart::Boot { l.wasser.spiegel(x as f32, z as f32).unwrap_or(boden(l, x, z) as f32) } else { boden(l, x, z) as f32 + 0.03 };
        let g = if d.art == landstrich::typen::Dingart::Felsblock { game2_core::land_boden::felsgroesse(d.wurf) } else { 1.0 };
        out(x, z, modelle::Stelle { was: (modelle::dingnummer(d.art), dinge::wahl(d.art, d.wurf) as u8), ort: [(x - um[0]) as f32, y, (z - um[1]) as f32], hin: d.hin, gross: g, nr: (o as i32, n as i32) });
    }
}

/// what stands before a place of a wall: how high the wing there is up to its eaves (absolute), f32::MIN where nothing does
fn davor(w: &Welt, o: usize, haus: usize, trakt: usize, x: f32, z: f32) -> f32 {
    let ort = &w.l.orte[o];
    let mut hoch = f32::MIN;
    for &h in ort.haeuser_bei(ort.x + x, ort.z + z) {
        let hs = &ort.bestand.haeuser[h as usize];
        for (i, t) in ort.bestand.teile(hs).iter().enumerate() {
            if (h as usize == haus && i == trakt) || t.ab > 0.05 {
                continue;
            }
            let (u, v) = t.innen(x, z);
            if u.abs() < 0.5 * t.breit + 0.04 && v.abs() < 0.5 * t.tief + 0.04 {
                hoch = hoch.max(w.ortsbild[o].null[h as usize][0] + t.geschosse as f32 * hoehe(t));
            }
        }
    }
    hoch
}

/// a storey's height as it is built
fn hoehe(t: &Trakt) -> f32 {
    t.hoch.max(if t.ab > 0.05 { 0.1 } else { 1.8 })
}

/// a building of a place into a Bauplatz
pub fn haus(w: &Welt, bp: &mut Bauplatz, o: usize, nr: usize, stufe: Stufe) {
    let ort = &w.l.orte[o];
    let h: &Haus = &ort.bestand.haeuser[nr];
    let [null, tief] = w.ortsbild[o].null[nr];
    let mitte = ((ort.x as f64 - bp.um[0]) as f32, (ort.z as f64 - bp.um[1]) as f32);
    for (i, t) in ort.bestand.teile(h).iter().enumerate() {
        // (from afar what is no larger than a shed is not there)
        if stufe == Stufe::Fern && t.breit * t.tief < 14.0 && t.first() < 8.0 {
            continue;
        }
        let r = Rahmen::von(t, mitte);
        let wurf = h.wurf ^ (i as u32).wrapping_mul(0x9E37_79B9);
        let f = wand::Fluegel { t, haus: h, r, null, tief, stufe, wurf, stil: wand::stil(h.art, t, h.wurf), hoch: hoehe(t) };
        if sonder::sonder(&f, bp, i) {
            continue;
        }
        if !t.hat(merkmal::RUND) && t.ab < 0.05 && (t.hat(merkmal::ZERSTOERT) || t.dach == landstrich::typen::Dachform::Ohne) {
            f.ruine(bp);
            continue;
        }
        let frei = if t.hat(merkmal::RUND) {
            f.rund(bp);
            [true; 4]
        } else {
            f.bauen(bp, &|n, a, weit| {
                let s = Rahmen { o: [t.x, 0.0, t.z], u: r.u, v: r.v, a: r.a, b: r.b }.seite(n);
                let p = s.p(a, 0.0, weit);
                davor(w, o, nr, i, p[0], p[2])
            })
        };
        dach::Dach { t, art: h.art, r, traufe: null + t.ab + t.geschosse as f32 * hoehe(t), hoch: t.dachhoch, stufe, wurf, wand: f.stoff(), fenster: f.stil.art, frei }.bauen(bp);
    }
}
