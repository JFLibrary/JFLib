// bild_land/haeuser -- what stands in a place and the ground between it: towns, villages, single farms, works, barracks
//
//   farben, stoffe, fenster   the colours, the materials, the pictures of storeys, gates, small boxes (all painted here)
//   rahmen, raeume, pinsel    the joiner's sheet (windows, doors, shutters, shop fronts), what is seen behind the panes; the brush for both
//   form                      faces into meshes; a wing's frame
//   wand, dach, sonder        a wing's walls, its roof; buildings that are no box
//   tiefe                     what gives a front its depth: reveals, cornices, joints, balconies, a roof's edge
//   zierde                    what the years left on walls, small things on fronts and roofs
//   flaechen                  polygons: what lies where in a place
//   zellen                    the nearer town: squares of 100 m that come and go with the eye
//
// Three stages.  Far (to 9.5 km): a kilometre's buildings are one mesh of coloured bodies with their roofs (`bauen`, shown as long as the nearer
// one is not there).  Middle (to about 2 km): storeys as pictures, dormers, chimneys, parapets, balconies.  Near (to 155 m): holes with windows in
// them, cornices, beams, tiles.  All three take their measures and colours from the same tables, so nothing jumps where they meet.

pub mod baeume;
pub mod dach;
pub mod dinge;
pub mod farben;
pub mod fenster;
pub mod flaechen;
pub mod form;
pub mod hofdinge;
pub mod modelle;
pub mod pinsel;
pub mod plaetze;
pub mod raeume;
pub mod rahmen;
pub mod sonder;
pub mod stoffe;
pub mod tiefe;
pub mod wand;
pub mod zaun;
pub mod zellen;
pub mod zierde;

use alloc::vec::Vec;

use landstrich::orte::Ort;
use landstrich::typen::{merkmal, Haus, Trakt, P};
use landstrich::Landstrich;

use super::{boden, Bau, Wann, Welt};
use form::{Bauplatz, Rahmen};

pub use stoffe::{fassaden_a, fassaden_b, fensterstoffe, gruende, stoffe};

/// (for the measurements) the longest a square's far picture and grounds took (µs), the most points of one
pub static FERNZEIT: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
pub static FERNPUNKTE: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stufe {
    Fern,
    /// the middle one without what is smaller than two texels there: no dormers one by one, no chimneys, balconies (zellen.rs FEIN)
    Weit,
    Mittel,
    Nah,
}

/// what the picture has to know of a place beyond what the crate says
#[derive(Default)]
pub struct Ortsbild {
    /// for each house its floor and the lowest ground under it
    pub null: Vec<[f32; 2]>,
    pub korb: flaechen::Flaechenkorb,
    /// trees that are not there (land_boden.rs baeume_im_weg)
    ohne: Vec<u32>,
}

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
        Ortsbild { null, korb: flaechen::Flaechenkorb::neu(&b.flaechen), ohne: game2_core::land_boden::baeume_im_weg(b) }
    }

    /// a tree of it that is not there: a road or a house has its place
    pub fn fehlt(&self, baum: u32) -> bool {
        self.ohne.binary_search(&baum).is_ok()
    }
}

impl Welt {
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

/// a square's part that is always there: the buildings from afar
pub fn bauen(w: &Welt, b: &mut Bau, i: i32, k: i32) {
    let inh = w.an(i, k);
    if inh.leer() {
        return;
    }
    let (uhr, vorher) = (plat::time_us(), b.teile.len());
    let mut bp = Bauplatz::neu(b.um);
    for &(o, h) in &inh.haeuser {
        haus(w, &mut bp, o as usize, h as usize, Stufe::Fern);
    }
    zaeune(w, &mut bp, i, k, Stufe::Fern, &|_, _| true);
    // (its trees: ../wald/waldung.rs)
    b.teile.extend(bp.teile.into_iter().map(|(s, m)| (s, Wann::Weit, m)));
    FERNPUNKTE.fetch_max(b.teile[vorher..].iter().map(|t| t.2.0.len()).sum(), core::sync::atomic::Ordering::Relaxed);
    FERNZEIT.fetch_max(plat::time_us() - uhr, core::sync::atomic::Ordering::Relaxed);
}

/// the nets over a square's courts, upright as they stand (the grounds themselves, their lines are the land's map: ../karte)
fn netze(w: &Welt, bp: &mut Bauplatz, i: i32, k: i32, hier: &dyn Fn(f64, f64) -> bool) {
    let l = w.l;
    for &(o, n) in &w.an(i, k).flaechen {
        let ort = &l.orte[o as usize];
        let f = &ort.bestand.flaechen[n as usize];
        for (a, c, hoch) in plaetze::netze(f.art, &f.ecken) {
            if hier((ort.x + a.0) as f64, (ort.z + a.1) as f64) {
                let um = bp.um;
                let q = |v: P| { let (x, z) = ((ort.x + v.0) as f64, (ort.z + v.1) as f64); [(x - um[0]) as f32, boden(l, x, z) as f32, (z - um[1]) as f32] };
                zaun::netz(bp, q(a), q(c), hoch);
            }
        }
    }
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
        let je = match stufe { Stufe::Nah => 6.0f32, Stufe::Mittel | Stufe::Weit => 14.0, Stufe::Fern => 40.0 };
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
            // ---- piece by piece (game2_core land_boden.rs: stuecke): where one was run over, what stood before it ends, what is left of it lies there
            let zahl = game2_core::land_boden::stuecke(z, q);
            let an = |t: f32| ort_an(s[0].0 + dx * t, s[0].1 + dz * t);
            let punkte = |p: &mut Vec<form::V>, von: f32, bis: f32| {
                let n = ((bis - von) * lang / je) as i32 + 1;
                p.extend((1..=n).map(|k| an(von + (bis - von) * k as f32 / n as f32)));
            };
            let mut ganz = 0.0f32;
            for i in 0..zahl {
                if !platt.contains(&(o as u16, n, game2_core::land_boden::stueck(q, i))) {
                    continue;
                }
                let (von, bis) = (i as f32 / zahl as f32, (i + 1) as f32 / zahl as f32);
                if von > ganz {
                    punkte(&mut p, ganz, von);
                }
                zaun::zaun(bp, z, &p, stufe, wurf);
                p.clear();
                p.push(an(von));
                punkte(&mut p, von, bis);
                zaun::truemmer(bp, z, &p, stufe, wurf ^ i << 9);
                p.clear();
                p.push(an(bis));
                ganz = bis;
            }
            if ganz < 1.0 {
                punkte(&mut p, ganz, 1.0);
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
            if w.ortsbild[o as usize].fehlt(n) {
                continue;
            }
            let q = form::wuerfel(n ^ o << 16, 3) * core::f32::consts::TAU;
            let g = baeume::gestalt(t.art);
            out(x, z, modelle::Stelle { was: (100 + baeume::nr(t.art) as u8, 0), ort: [(x - um[0]) as f32, boden(l, x, z) as f32, (z - um[1]) as f32], hin: (landstrich::math::sin(q), landstrich::math::cos(q)), dreh: None, gross: t.hoch / g.hoch, nr: zellen::stelle((ort.x + t.x, ort.z + t.z)) });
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
        // (cars: where the game has their bodies)
        if let Some((a, farbe, lage)) = game2_core::land_boden::wagen(game2_core::flugplatz::Land(l), ort, d) {
            out(x, z, modelle::Stelle { was: (modelle::AUTO + a as u8, farbe), ort: [(lage.pos.x - um[0]) as f32, lage.pos.y as f32, (lage.pos.z - um[1]) as f32], hin: d.hin, dreh: Some(lage.rot.to_f32()), gross: 1.0, nr: (o as i32, n as i32) });
            continue;
        }
        // (a boat lies on the water; what stands on a street or its pavement stands on that)
        let y = if matches!(d.art, landstrich::typen::Dingart::Boot | landstrich::typen::Dingart::Steg) { let vor = if d.art == landstrich::typen::Dingart::Steg { 4.0 } else { 0.0 }; l.wasser.spiegel(x as f32 + vor * d.hin.0, z as f32 + vor * d.hin.1).unwrap_or(boden(l, x, z) as f32) } else { game2_core::land_boden::fest(game2_core::flugplatz::Land(l), x, z) as f32 + 0.03 };
        let g = if d.art == landstrich::typen::Dingart::Felsblock { game2_core::land_boden::felsgroesse(d.wurf) } else { 1.0 };
        out(x, z, modelle::Stelle { was: (modelle::dingnummer(d.art), dinge::wahl(d.art, d.wurf) as u8), ort: [(x - um[0]) as f32, y, (z - um[1]) as f32], hin: d.hin, dreh: None, gross: g, nr: (o as i32, n as i32) });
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

/// does the roof of a neighbour go on where a wing's gable n ends (its ridge as high, in one line with it): then nobody sees the gable
fn dach_weiter(w: &Welt, o: usize, haus: usize, trakt: usize, n: usize) -> bool {
    let ort = &w.l.orte[o];
    let teile = |h: usize| ort.bestand.teile(&ort.bestand.haeuser[h]);
    let t = &teile(haus)[trakt];
    let first = |h: usize, t: &Trakt| w.ortsbild[o].null[h][0] + t.ab + t.geschosse as f32 * hoehe(t) + t.dachhoch;
    let s = Rahmen { o: [t.x, 0.0, t.z], ..Rahmen::von(t, (0.0, 0.0)) }.seite(n);
    let p = s.p(0.0, 0.0, 0.30);
    ort.haeuser_bei(ort.x + p[0], ort.z + p[2]).iter().any(|&h| {
        let h = h as usize;
        teile(h).iter().enumerate().any(|(i, q)| {
            if h == haus && i == trakt || q.dach != t.dach {
                return false;
            }
            let (u, v) = q.innen(p[0], p[2]);
            // (across its ridge: how far beside it ours runs; along it: does it reach here; do both run the same way)
            let (quer, laengs, tief) = if q.laengs { (v, u, q.breit) } else { (u, v, q.tief) };
            let gleich = (q.hin.0 * t.hin.0 + q.hin.1 * t.hin.1).abs();
            quer.abs() < 0.35 && laengs.abs() < 0.5 * tief + 0.1 && (if q.laengs == t.laengs { gleich > 0.99 } else { gleich < 0.1 }) && (first(h, q) - first(haus, t)).abs() < 0.30 && ((if q.laengs { q.tief } else { q.breit }) - if t.laengs { t.tief } else { t.breit }).abs() < 0.6
        })
    })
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
    let (stufe, knapp) = if stufe == Stufe::Weit { (Stufe::Mittel, true) } else { (stufe, false) };
    // (a shed's corners are its own size: in the middle distance they are shared)
    let klein = bp.klein;
    if stufe == Stufe::Mittel && ort.bestand.teile(h).iter().all(|t| t.breit * t.tief < 40.0 && t.traufe() < 3.6) {
        bp.klein = 3.7;
    }
    for (i, t) in ort.bestand.teile(h).iter().enumerate() {
        // (from afar what is no larger than a shed is not there)
        if stufe == Stufe::Fern && t.breit * t.tief < 14.0 && t.first() < 8.0 {
            continue;
        }
        let r = Rahmen::von(t, mitte);
        let wurf = h.wurf ^ (i as u32).wrapping_mul(0x9E37_79B9);
        // (which of its walls show themselves: the front, and a side that a street runs along)
        let schau: [bool; 4] = core::array::from_fn(|n| n == 0 || stufe != Stufe::Fern && t.hoch > 3.15 && { let s = Rahmen { o: [t.x, 0.0, t.z], u: r.u, v: r.v, a: r.a, b: r.b }.seite(n); let p = s.p(0.0, 0.0, 4.0); w.l.wege.nah(ort.x + p[0], ort.z + p[2]) < 7.0 });
        let f = wand::Fluegel { t, haus: h, r, null, tief, stufe, knapp, wurf, schau, stil: wand::stil(h.art, &if t.ab > 2.0 && i > 0 && h.art != landstrich::typen::Hausart::Kran { Trakt { hoch: ort.bestand.teile(h)[0].hoch, ..*t } } else { *t }, h.wurf), hoch: hoehe(t) };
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
        // (a wing over a gateway goes on under the same roof)
        let mut frei = frei;
        for (n, f) in frei.iter_mut().enumerate() {
            let s = Rahmen { o: [t.x, 0.0, t.z], u: r.u, v: r.v, a: r.a, b: r.b }.seite(n);
            let p = s.p(0.0, 0.0, 0.3);
            *f &= !ort.bestand.teile(h).iter().enumerate().any(|(k, q)| k != i && (q.ab > 2.0) != (t.ab > 2.0) && (q.traufe() - t.traufe()).abs() < 0.3 && { let (u, v) = q.innen(p[0], p[2]); u.abs() < 0.5 * q.breit && v.abs() < 0.5 * q.tief });
        }
        dach::Dach { t, art: h.art, r, traufe: null + t.ab + t.geschosse as f32 * hoehe(t), hoch: t.dachhoch, stufe, knapp, wurf, wand: f.stoff(), fenster: f.stil.art, farbe: f.stil.farbe, frei, giebel: core::array::from_fn(|n| frei[n] || dach::hat_giebel(t, n) && !dach_weiter(w, o, nr, i, n)) }.bauen(bp);
    }
    bp.klein = klein;
}
