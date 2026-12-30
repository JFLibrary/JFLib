// bild_land/karte/garten -- the ground right about a building, for the map near by: nothing grows under its floors, its drives, its steps; the lawn of a garden as
// it was mown, beds with an edge along walls and fences
//
//   grundrisse   the plans of the buildings that stand on the ground in a box (ruins are left out: there it grows)
//   platten      what of one lies on the ground before its walls: drives, ramps, steps, porches (worked out once: Welt::platten)
//   Beete        which texels of a tile are bed, of what
//   rasen        a lawn's colour: swathes of clover, the mower's lanes, piece by piece its own way

use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::zerstoerung::werk::Werk;
use game2_core::zerstoerung::HausNr;
use landstrich::aufbau::davor;
use landstrich::aufbau::fassade::Plan;
use landstrich::kirchenbau::wand;
use landstrich::noise::{floor_i, hash2, smooth, sqrt_fast, unit};
use landstrich::typen::{merkmal, Haus, Hausart, Trakt, Zaunart};

use super::malen::{S_ERDE, S_RASEN};
use super::pinsel::{lin, linien, mal, misch, Blatt, Farbe, Was, N, P};
use crate::bild_land::grund::*;
use crate::bild_land::Welt;

/// (a mast on legs, a crane, a yard with transformers, what is a ruin already: grass grows there)
fn offen(h: Hausart) -> bool {
    matches!(h, Hausart::Ruine | Hausart::Sendemast | Hausart::Kran | Hausart::Umspannwerk | Hausart::Steinbruch)
}

/// a wing on the ground: its corners (the region's metres), a round one's middle and radius
pub struct Umriss {
    pub ecken: [P; 4],
    pub rund: Option<(P, f32)>,
    /// how thick its walls are (m)
    pub dick: f32,
}

impl Umriss {
    /// its corners so much farther out
    pub fn weiter(&self, d: f32) -> [P; 4] {
        let e = &self.ecken;
        let hin = |a: P, b: P| { let l = landstrich::math::sqrt((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1)).max(0.01); (d * (b.0 - a.0) / l, d * (b.1 - a.1) / l) };
        core::array::from_fn(|k| {
            let (u, v) = (hin(e[(k + 1) % 4], e[k]), hin(e[(k + 3) % 4], e[k]));
            (e[k].0 + u.0 + v.0, e[k].1 + u.1 + v.1)
        })
    }
}

/// the buildings of a place that stand in a box (the region's metres), their plans on the ground
pub fn grundrisse(w: &Welt, o: usize, k: [f32; 4], f: &mut dyn FnMut(HausNr, &Umriss)) {
    let ort = &w.l.orte[o];
    for (h, haus) in ort.bestand.haeuser.iter().enumerate() {
        let (x, z, r) = (ort.x + haus.x, ort.z + haus.z, haus.r);
        if x < k[0] - r || x > k[2] + r || z < k[1] - r || z > k[3] + r || offen(haus.art) {
            continue;
        }
        for t in ort.bestand.teile(haus).iter().filter(|t| t.ab < 0.5 && !landstrich::ruinen::steht_offen(haus.art, t)) {
            let ecken = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| { let e = t.ecke(a, b); (ort.x + e.0, ort.z + e.1) });
            f((o as u16, h as u32), &Umriss { ecken, rund: t.hat(merkmal::RUND).then(|| ((ort.x + t.x, ort.z + t.z), 0.5 * t.breit.min(t.tief))), dick: { let d = landstrich::aufbau::bauart(t, haus.art).dick(); d[0] + d[1] } });
        }
    }
}

/// what of a building lies on the ground before its walls, as rectangles (the region's metres)
pub fn platten(w: &Welt, nr: HausNr) -> Arc<Vec<[P; 4]>> {
    if let Some(v) = w.platten.lock().get(&nr) {
        return v.clone();
    }
    let land = Land(w.l);
    let ort = &w.l.orte[nr.0 as usize];
    let b = &ort.bestand;
    let haus = &b.haeuser[nr.1 as usize];
    let boden = |x: f32, z: f32| game2_core::land_boden::fest(land, (ort.x + x) as f64, (ort.z + z) as f64) as f32;
    let mut v: Vec<[P; 4]> = Vec::new();
    let hin = |p: P| (ort.x + p.0, ort.z + p.1);
    let mut keile = davor::fahrbahnen(b, nr.1 as usize, &boden);
    let werk = Werk::neu(land, nr);
    keile.extend(davor::stufen(b, nr.1 as usize, &werk.a, &boden));
    v.extend(keile.iter().map(|k| [k.ecke(0.0, -1.0), k.ecke(0.0, 1.0), k.ecke(k.lang, 1.0), k.ecke(k.lang, -1.0)].map(hin)));
    let teile = b.teile(haus);
    for q in (0..teile.len()).filter_map(|i| landstrich::vorbau::vorbau(haus.art, teile, i)).flat_map(|x| x.kloetze()).filter(|q| q.y[0] < 0.3) {
        let s = (-q.u.1, q.u.0);
        v.push([(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, c)| hin((q.m.0 + q.u.0 * a * q.halb[0] + s.0 * c * q.halb[1], q.m.1 + q.u.1 * a * q.halb[0] + s.1 * c * q.halb[1]))));
    }
    let v = Arc::new(v);
    let mut alle = w.platten.lock();
    // (whoever flies over the whole land does not keep all of it)
    if alle.len() > 6000 {
        alle.clear();
    }
    alle.insert(nr, v.clone());
    v
}

// ---------------------------------------------------------------- beds

/// from this texel on a bed is not told from the lawn
pub const BEETE_BIS: f32 = 2.1;

/// a bed's half breadth (m)
const HALB: f32 = 0.52;

/// a texel's part of a bed: how much of it is bed, which one, how far along it, how far from its middle
#[derive(Clone, Copy, Default)]
pub struct Stelle {
    pub da: f32,
    salz: u32,
    s: f32,
    quer: f32,
}

pub struct Beete(Vec<Stelle>);

impl Beete {
    /// the beds of a place's gardens in a tile.  r3: its waves of 3 m
    pub fn neu(w: &Welt, o: usize, b: &Blatt, r3: &[f32]) -> Beete {
        let ort = &w.l.orte[o];
        let mut v = alloc::vec![Stelle::default(); N * N];
        let k = b.kasten(3.0);
        let mut strich = |p: P, q: P, salz: u32| {
            let (p, q) = (b.an(ort.x + p.0, ort.z + p.1), b.an(ort.x + q.0, ort.z + q.1));
            let lang = sqrt_fast((q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1));
            b.streifen(p, q, HALB + 0.2, false, &mut |i, _, s, quer| {
                // (its edge cut with a spade, not with a ruler)
                let aus = 0.16 * r3[i];
                let da = ((HALB + aus - quer.abs()).min(s.min(lang - s) + 0.1 - aus.abs()) / b.je + 0.5).clamp(0.0, 1.0) * (2.0 * HALB / b.je).min(1.0);
                if da > v[i].da {
                    v[i] = Stelle { da, salz, s, quer };
                }
            });
        };
        // ---- along the walls of who lives there
        for (n, haus) in ort.bestand.haeuser.iter().enumerate() {
            let (x, z, r) = (ort.x + haus.x, ort.z + haus.z, haus.r);
            if x < k[0] - r || x > k[2] + r || z < k[1] - r || z > k[3] + r || !wohnt(haus.art) {
                continue;
            }
            let teile = ort.bestand.teile(haus);
            for (i, t) in teile.iter().enumerate().filter(|t| t.1.ab < 0.05 && !t.1.hat(merkmal::RUND | merkmal::ZERSTOERT)) {
                for seite in 0..4 {
                    let salz = hash2(n as i32 * 8 + i as i32, seite as i32, haus.wurf ^ 0x6C7);
                    if unit(salz, 1) > [0.62, 0.34, 0.30, 0.34][seite] {
                        continue;
                    }
                    let q = wand(t, seite);
                    for [a, e] in frei(haus, teile, i, seite, q.halb) {
                        // (rarely as long as the wall)
                        let kurz = (e - a) * (1.0 - 0.45 * unit(salz, 2));
                        let a = a + (e - a - kurz) * unit(salz, 3);
                        if kurz > 1.3 {
                            strich(q.ort(a, HALB + 0.06), q.ort(a + kurz, HALB + 0.06), salz);
                        }
                    }
                }
            }
        }
        // ---- along the fences
        for (n, z) in ort.bestand.zaeune.iter().enumerate().filter(|z| z.1.art.im_garten() && z.1.art != Zaunart::Weidezaun) {
            for (m, w) in z.punkte.windows(2).enumerate() {
                let (a, e) = (w[0], w[1]);
                if ort.x + a.0.max(e.0) < k[0] || ort.x + a.0.min(e.0) > k[2] || ort.z + a.1.max(e.1) < k[1] || ort.z + a.1.min(e.1) > k[3] {
                    continue;
                }
                let d = (e.0 - a.0, e.1 - a.1);
                let l = sqrt_fast(d.0 * d.0 + d.1 * d.1);
                if l < 2.6 {
                    continue;
                }
                let u = (d.0 / l, d.1 / l);
                let zahl = ((l / 12.0) as i32).max(1);
                let je = l / zahl as f32;
                for q in 0..zahl {
                    let salz = hash2(n as i32 * 64 + m as i32, q, 0x6C8);
                    if unit(salz, 1) > 0.36 {
                        continue;
                    }
                    let lang = (je - 0.8).min(2.6 + 6.0 * unit(salz, 2));
                    let ab = q as f32 * je + 0.4 + (je - 0.8 - lang) * unit(salz, 3);
                    let weit = (HALB + if z.art == Zaunart::Hecke { 0.55 } else { 0.18 }) * if salz & 1 == 0 { 1.0 } else { -1.0 };
                    let p = |s: f32| (a.0 + u.0 * s - u.1 * weit, a.1 + u.1 * s + u.0 * weit);
                    strich(p(ab), p(ab + lang), salz);
                }
            }
        }
        Beete(v)
    }

    #[inline]
    pub fn an(&self, i: usize) -> Stelle {
        self.0[i]
    }
}

fn wohnt(h: Hausart) -> bool {
    use Hausart as H;
    matches!(h, H::Wohnhaus | H::Doppelhaus | H::Reihenhaus | H::Villa | H::Bauernhaus | H::Forsthaus | H::Mehrfamilienhaus | H::Gasthof | H::Zeile)
}

/// where along a wall nobody goes in or out (from its middle)
fn frei(haus: &Haus, teile: &[Trakt], i: usize, seite: usize, halb: f32) -> Vec<[f32; 2]> {
    let t = &teile[i];
    let (lo, hi) = (-halb + 0.25, halb - 0.25);
    if seite != 0 {
        return alloc::vec![[lo, hi]];
    }
    if t.hat(merkmal::TORE | merkmal::LADEN | merkmal::RAMPE | merkmal::ARKADE) {
        return Vec::new();
    }
    if !t.hat(merkmal::TUER) {
        return alloc::vec![[lo, hi]];
    }
    // (its door: the middle one of its bays)
    let p = Plan::von(haus, teile, i);
    let zahl = p.felder(halb, 0, 0).1;
    let feld = 2.0 * halb / zahl as f32;
    let x = -halb + ((zahl / 2) as f32 + 0.5) * feld;
    let weg = p.tuermass(p.hoch).0 + 0.75;
    [[lo, x - weg], [x + weg, hi]].into_iter().filter(|q| q[1] - q[0] > 1.3).collect()
}

/// what blooms in a bed, as one sees it from above (sRGB)
const BLUETEN: [[f64; 3]; 7] = [[0.560, 0.400, 0.450], [0.460, 0.410, 0.530], [0.590, 0.540, 0.330], [0.590, 0.580, 0.520], [0.540, 0.340, 0.310], [0.420, 0.440, 0.530], [0.570, 0.450, 0.320]];

/// a bed's ground at a texel: its colour, what stands there.  Perennials and low shrubs in round tufts, dark leaves and soil between them, bare soil at the edge.  What
/// blooms shows as specks among the leaves, from afar as a tinge of green
pub fn beet(q: &Stelle, je: f32, r3: f32, korn: f32) -> (Farbe, Was) {
    let erde = mal(lin([0.335, 0.270, 0.200]), 1.0 + 0.10 * korn + 0.08 * r3);
    if HALB - q.quer.abs() + 0.05 * r3 < 0.09 {
        return (erde, Was { stoff: S_ERDE, kraut: W_ACKER, dicht: 0, reihe: 0 });
    }
    // ---- the nearest tuft: one in each half a metre, not on a grid
    const JE: f32 = 0.52;
    let (u, v) = (q.s / JE, q.quer / JE + 8.5);
    let (i, k) = (floor_i(u), floor_i(v));
    let mut best = (f32::MAX, 0u32);
    for n in 0..9 {
        let (a, b) = (i + n % 3 - 1, k + n / 3 - 1);
        let w = hash2(a, b, q.salz ^ 0x6CC);
        let d = (u - a as f32 - 0.2 - 0.6 * unit(w, 1), v - b as f32 - 0.2 - 0.6 * unit(w, 2));
        // (some are larger)
        let weit = (d.0 * d.0 + d.1 * d.1) * (0.75 + 0.6 * unit(w, 3));
        if weit < best.0 {
            best = (weit, w);
        }
    }
    let (weit, wurf) = best;
    let blatt = mal(lin([[0.285, 0.365, 0.185], [0.325, 0.390, 0.215], [0.300, 0.370, 0.235]][(wurf >> 5) as usize % 3]), 1.0 + 0.12 * korn);
    let nah = je < 0.4;
    // (its middle stands higher and is lighter, soil shows between the tufts)
    let grund = misch(blatt, erde, if nah { 0.10 + 0.55 * smooth(0.12, 0.34, weit) } else { 0.30 });
    let art = wurf % 8;
    if art == 7 {
        return (misch(grund, erde, 0.5), Was { stoff: S_ERDE, kraut: W_BEET, dicht: 70, reihe: 0 });
    }
    if art > 3 {
        return (grund, Was { stoff: S_ERDE, kraut: W_BEET, dicht: 255, reihe: 0 });
    }
    // (each bed has two kinds or three)
    let bluete = lin(BLUETEN[(q.salz >> 8).wrapping_add((wurf >> 9) % 3 * 2) as usize % BLUETEN.len()]);
    let voll = if nah { 0.62 * smooth(0.42, 0.80, unit(hash2(floor_i(q.s / 0.11), floor_i(q.quer / 0.11), q.salz ^ 0x6CD), 1)) * (1.0 - smooth(0.16, 0.30, weit)) } else { 0.16 };
    (misch(grund, bluete, voll), Was { stoff: S_ERDE, kraut: W_HEIDE, dicht: 235, reihe: 0 })
}

// ---------------------------------------------------------------- lawns

/// a lawn's colour at a place of a ground: s, t along its longest side and across (m)
pub fn rasen(c: &mut Farbe, g: &mut f32, was: &mut Was, (s, t): P, salz: u32, je: f32, (r3, r8): P) {
    // ---- clover and moss in it, a shade darker
    *c = misch(*c, lin([0.330, 0.415, 0.205]), 0.26 * smooth(0.05, 0.65, r8 + 0.35 * r3));
    was.stoff = S_RASEN;
    // ---- mown in lanes: each piece on its own day, its own way; some let it grow
    let (a, b) = (s / 23.0, t / 17.0);
    let wurf = hash2(floor_i(a), floor_i(b), salz ^ 0x6CA);
    *g *= 0.975 + 0.05 * unit(wurf, 1);
    if wurf & 7 < 5 && je < 1.4 {
        let v = if wurf & 8 == 0 { s } else { t } + 0.10 * r3;
        // (the grass lies away from one, then towards one)
        *g *= 0.965 + 0.07 * linien(v, 1.10, 0.55, je);
    }
}
