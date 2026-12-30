// zerstoerung/rammen -- vehicles go on into what stands there
//
//   rammen    the tiles a hull will be in after the next step are gone before it touches them, as far as its motion and its engine pay for them: what is
//             armoured goes through brick, stone, concrete, everything else through boards, doors, light walls alone
//   rampe     before a floor that lies high it pushes what broke up to a slope, or its hull would stay at the plinth
//   walzen    tracks press rubble down and out to both sides: nobody drives up on what he broke
//   bauch     no hull lies on loose rubble: what stands higher than its underside gives way, or its tracks, its wheels would hang in the air and turn for ever

use alloc::vec::Vec;

use landstrich::aufbau::Fuell;
use physics::{Iso, Vec3};

use super::auflage::{Schuttart, SEITE};
use super::treffer::{haeuser_um, haus_an};
use super::werk::{bricht, hausgrund, liegt, stoff, wand, RISS, WEG};
use super::{HausNr, Klasse, Zerstoerung};
use crate::flugplatz::Land;
use crate::land_boden::{beiwerk_an, fest};
use crate::spiel::DT;

/// of its motion a hull can give so much to a wall in one go; what its engine pushes in a tick (J for each kg)
const WUCHT: f64 = 0.40;
const SCHUB: f64 = 0.26;
/// what stands before a building's walls stands no farther from them (m)
const GERUESTWEIT: f64 = 3.4;
/// a door, a gate's leaf (J for each m²)
const TUER: f32 = 900.0;

/// floors so high over the ground (m) get a slope, this steep
const SOCKEL: [f64; 2] = [0.42, 1.6];
const STEIGT: f64 = 0.5;

/// rubble under tracks is no higher than this; so much a tick goes to the side (cm)
const FLACH: i32 = 22;
const SCHIEBT: i32 = 9;
const VOLL: i32 = 80;
/// under a hull it gives way so fast (cm a tick; the bodies' ground goes down by 4), so far round the hull too: from there on no slope between two places reaches
/// under it (m); it stays so far under the hull (m)
const WEICHT: i32 = 6;
const SAUM: f64 = 1.0;
const LUFT: f64 = 0.15;
/// a floor so far under the tracks breaks with what stands on it, if it lies so high over the building's own (m)
const DECKE_TRAEGT: f32 = 0.35;
const OBEN: f32 = 1.2;

impl Zerstoerung {
    /// ... at a building whose floor lies high: a slope before the wall it breaks (`richtung`: where it goes, `vorn`: how far it reaches there)
    fn rampe(&mut self, l: Land, haus: HausNr, m: Vec3, richtung: [f64; 2], halb: Vec3, art: Schuttart) {
        let null = hausgrund(l, haus)[1];
        let o = &l.0.orte[haus.0 as usize];
        let teile = o.bestand.teile(&o.bestand.haeuser[haus.1 as usize]);
        let (lx, lz) = (richtung[0], richtung[1]);
        let (a, b) = (halb.x + 0.9, halb.z + 4.0);
        let ab = |v: f64| landstrich::noise::floor_i(v as f32);
        let r = a + b;
        for k in ab(m.z - r)..=ab(m.z + r) + 1 {
            for i in ab(m.x - r)..=ab(m.x + r) + 1 {
                let (dx, dz) = (i as f64 - m.x, k as f64 - m.z);
                let (s, q) = (dx * lx + dz * lz, dx * lz - dz * lx);
                if s < 0.0 || s > b || q.abs() > a {
                    continue;
                }
                let weit = -teile.iter().map(|t| wand(t, i as f32 - o.x, k as f32 - o.z)).fold(f32::MIN, f32::max) as f64;
                let hoch = null - fest(l, i as f64, k as f64);
                let soll = hoch - STEIGT * (weit - 0.3).max(0.0);
                if hoch < SOCKEL[0] || hoch > SOCKEL[1] || soll < 0.12 || haus_an(l, i as f64, k as f64, 0.0).is_some() {
                    continue;
                }
                let cm = (100.0 * soll) as i16;
                if self.rampen.get(&(i, k)).is_none_or(|h| *h < cm) {
                    self.rampen.insert((i, k), cm);
                    let da = self.auflage.zelle(i, k).hoch;
                    if da < cm {
                        self.heben(i, k, (cm - da) as i32, art);
                    }
                }
            }
        }
    }

    /// a heavy hull (its middle, how it lies, half its breadth and length) on rubble
    pub fn walzen(&mut self, huelle: &Iso, halb: Vec3) {
        if self.auflage.leer() {
            return;
        }
        let m = huelle.pos;
        let lang = huelle.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
        let l = physics::math::sqrt(lang.x * lang.x + lang.z * lang.z).max(1e-6);
        let (lx, lz) = (lang.x / l, lang.z / l);
        let (a, b) = (halb.x + 0.35, halb.z + 0.6);
        let r = a + b;
        let ab = |v: f64| landstrich::noise::floor_i(v as f32);
        for k in ab(m.z - r)..=ab(m.z + r) + 1 {
            for i in ab(m.x - r)..=ab(m.x + r) + 1 {
                let (dx, dz) = (i as f64 - m.x, k as f64 - m.z);
                let (s, q) = (dx * lx + dz * lz, dx * lz - dz * lx);
                if s.abs() > b || q.abs() > a {
                    continue;
                }
                let z = self.auflage.zelle(i, k);
                let bleibt = self.rampen.get(&(i, k)).map_or(FLACH, |h| FLACH.max(*h as i32));
                let zu = z.hoch as i32 - bleibt;
                if zu <= 0 || z.schutt == 0 {
                    continue;
                }
                let cm = zu.min(SCHIEBT).min(10 * z.schutt as i32);
                // (to the nearer side, a stride beside it; to the other one if a heap stands there already)
                let bei = |aus: f64| { let c = self.auflage.zelle(ab(m.x + lx * s + lz * aus + 0.5), ab(m.z + lz * s - lx * aus + 0.5)); c.hoch as i32 };
                let aus = if q >= 0.0 { a + 0.9 } else { -a - 0.9 };
                let aus = if bei(aus) > bei(-aus) + VOLL { -aus } else { aus };
                let (x, y) = (m.x + lx * s + lz * aus, m.z + lz * s - lx * aus);
                self.heben(i, k, -cm, z.art);
                self.nachgeben(i, k);
                self.heben(ab(x + 0.5), ab(y + 0.5), cm, z.art);
            }
        }
    }

    /// a hull (its middle, how it lies, half its size; `unten`: how far under that middle its underside is, so far before it) over rubble that stands higher.
    /// `raeder`: on wheels.  Meanwhile nothing slides in under those: what came from a heap as fast as it gave way held a car on its belly for ever.  (Tracks
    /// press it down (`walzen`), and before a tank it has to come: else that stood before a wall of rubble)
    pub fn bauch(&mut self, land: Land, huelle: &Iso, halb: Vec3, unten: &dyn Fn(f64) -> f64, raeder: bool) {
        if self.auflage.leer() {
            return;
        }
        let m = huelle.pos;
        let achse = |a: Vec3| huelle.rot.rotate(a);
        let (quer, auf, lang) = (achse(Vec3::X), achse(Vec3::Y), achse(Vec3::new(0.0, 0.0, 1.0)));
        // (on its side, on its roof it lies as it lies)
        if auf.y < 0.5 {
            return;
        }
        let (a, b) = (halb.x + SAUM, halb.z + SAUM);
        let r = a + b;
        let ab = |v: f64| landstrich::noise::floor_i(v as f32);
        for k in ab(m.z - r)..=ab(m.z + r) + 1 {
            for i in ab(m.x - r)..=ab(m.x + r) + 1 {
                let (dx, dz) = (i as f64 - m.x, k as f64 - m.z);
                // (where a plumb line through the place meets the hull: along it, across it)
                let hoch = |y: f64| Vec3::new(dx, y, dz);
                let y = -(dx * auf.x + dz * auf.z) / auf.y;
                let (s, q) = (hoch(y).dot(lang), hoch(y).dot(quer));
                if s.abs() > b || q.abs() > a {
                    continue;
                }
                if raeder && self.auflage.da(i.div_euclid(SEITE as i32), k.div_euclid(SEITE as i32)) {
                    self.haelt[0].insert((k, i));
                }
                let z = self.auflage.zelle(i, k);
                if z.schutt == 0 || z.hoch as i32 <= FLACH {
                    continue;
                }
                // (beside the hull as under its side)
                let innen = q.clamp(-halb.x, halb.x);
                let wo = m + lang * s + quer * innen - auf * unten(s.clamp(-halb.z, halb.z));
                let zu = ((self.boden(land, i as f64, k as f64) - wo.y + LUFT) * 100.0) as i32;
                if zu <= 0 {
                    continue;
                }
                let cm = zu.min(WEICHT).min(10 * z.schutt as i32).min(z.hoch as i32 - FLACH);
                // (to where it lies lowest round the hull: up on the heap beside it, it would come back at once)
                let hin = [lang * s + quer * (a + 1.0), lang * s - quer * (a + 1.0), quer * q + lang * (b + 1.0), quer * q - lang * (b + 1.0)].map(|d| (ab(m.x + d.x + 0.5), ab(m.z + d.z + 0.5)));
                let y = hin.map(|h| self.boden(land, h.0 as f64, h.1 as f64));
                let hin = hin[(0..4).fold(0, |n, i| if y[i] < y[n] { i } else { n })];
                self.heben(i, k, -cm, z.art);
                self.nachgeben(i, k);
                self.heben(hin.0, hin.1, cm, z.art);
            }
        }
    }

    /// a vehicle's hull (its middle, how it lies; half its size; `unter`: what lies lower than that against its middle is under it) goes on into what stands there
    /// -> the energy that took from it (J).  `panzer`: armoured
    #[allow(clippy::too_many_arguments)]
    pub fn rammen(&mut self, l: Land, huelle: &Iso, halb: Vec3, unter: f64, v: Vec3, masse: f64, panzer: bool) -> f64 {
        let m = huelle.pos;
        if l.0.ortskorb.an(m.x as f32, m.z as f32).is_empty() {
            return 0.0;
        }
        let tempo2 = v.x * v.x + v.z * v.z;
        let r = (halb.x * halb.x + halb.z * halb.z).max(0.01);
        let r = physics::math::sqrt(r) + 0.4;
        let mut gebraucht = 0.0;
        let mut gestemmt = core::mem::take(&mut self.gestemmt);
        // (tiles that fell otherwise)
        if gestemmt.len() > 64 {
            gestemmt.clear();
        }
        // (a scaffold stands farther out than the wall it belongs to)
        for (weg, haus) in haeuser_um(l, m.x, m.z, (r + GERUESTWEIT) as f32) {
            if !bricht(l, haus) {
                continue;
            }
            let davor = panzer && beiwerk_an(l, haus, &Iso::new(m + v * DT, huelle.rot), [halb.x + 0.12, halb.y + 0.05, halb.z + 0.15 + 2.0 * DT * physics::math::sqrt(tempo2)]);
            if weg as f64 > r && !davor {
                continue;
            }
            let takt = self.takt;
            // (doors that stand open are no obstacle)
            let offen: Vec<u32> = self.offen_tueren.range((haus, 0)..=(haus, u32::MAX)).map(|q| q.1).collect();
            let kaputt = self.haus(haus).is_some_and(|s| s.klasse > Klasse::Heil);
            let w = self.werk(l, haus);
            // (to go through its sheets)
            let last = 4 * w.a.tafeln.len() + 150;
            let mitte = w.hinein(m + v * DT);
            let achse = |a: Vec3| { let a = huelle.rot.rotate(a); [a.x as f32, a.y as f32, a.z as f32] };
            let (quer, auf, lang) = (achse(Vec3::X), achse(Vec3::Y), achse(Vec3::new(0.0, 0.0, 1.0)));
            let punkt = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            // (a hand to its sides, a finger where a gate stands open, or it takes the jambs of every one it goes through; what it does in two ticks and a hand before it)
            let rand = [halb.x as f32 + if offen.is_empty() { 0.12 } else { 0.04 }, halb.y as f32 + 0.05, halb.z as f32 + 0.15 + (2.0 * DT * physics::math::sqrt(tempo2)) as f32];
            let weit = rand[0].max(rand[2]) + 0.3;
            let mut hier: Vec<(f32, u32, f32)> = Vec::new();
            for (n, t) in w.a.tafeln.iter().enumerate() {
                let b = &w.blatt[n];
                if (0..3).any(|k| mitte[k] + weit < b.lo[k] || mitte[k] - weit > b.hi[k]) {
                    continue;
                }
                let st = stoff(t.bauart);
                // (what is left of an upper floor in a building that was shot at bears no tank: it goes down through it)
                let bricht_durch = panzer && kaputt && liegt(t.rolle);
                let unten = if bricht_durch { DECKE_TRAEGT } else { 0.0 };
                let dick = t.dick[0] + t.dick[1];
                let [pu, pv, tief] = t.darin(mitte);
                if tief.abs() > weit + dick {
                    continue;
                }
                let (lx, ly) = (w.a.linien_x(t), w.a.linien_y(t));
                let ab = |l: &[f32], x: f32| l.partition_point(|v| *v <= x - weit).saturating_sub(1);
                for j in ab(ly, pv)..t.nv() {
                    if ly[j] > pv + weit {
                        break;
                    }
                    for i in ab(lx, pu)..t.nu() {
                        if lx[i] > pu + weit {
                            break;
                        }
                        let q = t.nr(i, j);
                        if w.stand[q] == WEG || w.a.fuell[q] == Fuell::Leer {
                            continue;
                        }
                        // (the nearest place of the tile to the hull's middle)
                        let (x, y) = (pu.clamp(lx[i], lx[i + 1]), pv.clamp(ly[j], ly[j + 1]));
                        let p = t.ort(x, y, tief.clamp(0.0, dick));
                        let d = [p[0] - mitte[0], p[1] - mitte[1], p[2] - mitte[2]];
                        let (a, h, z) = (punkt(d, quer), punkt(d, auf), punkt(d, lang));
                        if a.abs() > rand[0] || h > rand[1] || h < -rand[1] - unten || z.abs() > rand[2] {
                            // (once more its middle: a sheet that runs along the hull)
                            let p = t.ort(0.5 * (lx[i] + lx[i + 1]), 0.5 * (ly[j] + ly[j + 1]), 0.5 * dick);
                            let d = [p[0] - mitte[0], p[1] - mitte[1], p[2] - mitte[2]];
                            if punkt(d, quer).abs() > rand[0] || punkt(d, auf) > rand[1] || punkt(d, auf) < -rand[1] - unten || punkt(d, lang).abs() > rand[2] {
                                continue;
                            }
                        }
                        // (the wall under an open door, a gate: its sill, a vehicle goes over it)
                        if j + 1 < t.nv() && offen.binary_search(&(t.nr(i, j + 1) as u32)).is_ok() {
                            continue;
                        }
                        if w.a.fuell[q] != Fuell::Stoff {
                            if w.stand[q] < RISS && offen.binary_search(&(q as u32)).is_err() {
                                hier.push((z.abs(), q as u32, if w.a.fuell[q] == Fuell::Scheibe { 0.0 } else { TUER * w.a.flaeche(t, i, j) }));
                            }
                        } else if st.schwer && !panzer || liegt(t.rolle) && h < unter as f32 && !(bricht_durch && p[1] > OBEN) {
                            // (a floor it drives on; one that meets its bow breaks)
                            continue;
                        } else {
                            hier.push((z.abs(), q as u32, st.rammen * w.volumen(t, i, j) * if w.stand[q] >= RISS { 0.6 } else { 1.0 }));
                        }
                    }
                }
            }
            // ---- a scaffold, a buttress, a column before its wall: it comes down with a piece of the wall behind it, as long as none is gone it stands (its picture, its
            // bodies) and would hold a tank
            if hier.is_empty() && davor && !w.stand.iter().zip(&w.a.fuell).any(|(s, f)| *s == WEG && *f == Fuell::Stoff) {
                let mut best = (f32::MAX, None);
                for t in w.a.tafeln.iter().filter(|t| !liegt(t.rolle)) {
                    for (i, j) in (0..t.nv()).flat_map(|j| (0..t.nu()).map(move |i| (i, j))) {
                        if w.a.fuell[t.nr(i, j)] != Fuell::Stoff {
                            continue;
                        }
                        let q = w.a.mitte(t, i, j);
                        let p = t.ort(q[0], q[1], 0.0);
                        let d = [p[0] - mitte[0], p[1] - mitte[1], p[2] - mitte[2]];
                        let d = punkt(d, d);
                        if d < best.0 {
                            best = (d, Some((t.nr(i, j) as u32, stoff(t.bauart).rammen * w.volumen(t, i, j))));
                        }
                    }
                }
                hier.extend(best.1.map(|(q, e)| (0.0, q, e)));
            }
            if hier.is_empty() {
                self.schuld += last;
                continue;
            }
            hier.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            // ---- what it can pay for: a light one that runs against a brick wall gets nowhere, its doors do not help it
            let darf = (WUCHT * masse * tempo2 - gebraucht).max(0.0) + if tempo2 > 0.04 { SCHUB * masse } else { 0.0 };
            let mut kostet = 0.0;
            let mut weg = Vec::new();
            let mut anders = false;
            for (_, q, e) in hier {
                kostet += e as f64;
                if kostet > darf {
                    kostet -= e as f64;
                    // (what its engine cannot do in one go it does in some: a large tile of concrete held a tank for ever)
                    if !panzer {
                        break;
                    }
                    let da = gestemmt.entry((haus, q)).or_insert(0.0);
                    *da += darf - kostet;
                    if *da < e as f64 {
                        break;
                    }
                    gestemmt.remove(&(haus, q));
                    kostet = darf;
                }
                let q = q as usize;
                if w.a.fuell[q] == Fuell::Stoff {
                    w.stand[q] = WEG;
                    weg.push(q as u32);
                } else {
                    w.stand[q] = RISS;
                }
                w.neu = true;
                anders = true;
            }
            gebraucht += (kostet - if tempo2 > 0.04 { SCHUB * masse } else { 0.0 }).max(0.0);
            if !weg.is_empty() {
                weg.sort_unstable();
                // (the pieces go before it)
                let von = m - v * 0.4 - Vec3::new(0.0, 0.4, 0.0);
                self.loesen(l, haus, &weg, Some((von, 0.12)), takt);
                self.pruefen(haus, takt + 4);
                if panzer && tempo2 > 1e-6 {
                    let t = physics::math::sqrt(tempo2);
                    self.rampe(l, haus, m, [v.x / t, v.z / t], halb, Schuttart::Ziegel);
                }
            }
            self.schuld += last;
            if anders {
                self.sofort.insert(haus);
            }
        }
        self.gestemmt = gestemmt;
        gebraucht
    }
}
