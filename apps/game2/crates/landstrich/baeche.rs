//! The streams: traced from where the water gathers, steep and narrow in the mountains, winding in the plains; dams across valleys and what they hold
//! back.  In limestone they vanish and come up again where it ends.

use crate::flusslauf::{misch, richtung, runden, schlingen, wandern, weit, P};
use crate::form::{Feld, Roh, Rohsee};
use crate::landschaft::Plan;
use crate::math::powf;
use crate::noise::{grad, rand01, smooth, sqrt_fast};
use crate::seen::Seeart;
use crate::{vom_platz, Werk};
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

/// from this much ground on (m2) there is a stream
pub const AB_M2: f32 = 1.7e6;

/// where a stream ends
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wohin {
    /// over the region's edge
    Rand,
    /// in that lake (its number in Wasser::seen)
    See(u32),
    /// in that band (its number in Wasser::baender)
    Band(u32),
    /// into the ground (limestone)
    Weg,
}

/// a stream, downstream
#[derive(Clone, Debug)]
pub struct Bachlauf {
    pub punkte: Vec<P>,
    pub spiegel: Vec<f32>,
    pub halb: Vec<f32>,
    /// what gathers at its end (m2)
    pub m2: f32,
    pub nach: Wohin,
    /// it comes out of that lake
    pub aus: Option<u32>,
}

/// as wide as a stream of that catchment is (half, m)
pub fn halb(m2: f32) -> f32 {
    (0.85 * powf(m2.max(1.0) * 1.0e-6, 0.42)).clamp(0.6, 26.0)
}

struct Weg {
    knoten: Vec<u32>,
    /// the way it runs into, its point there
    eltern: Option<(usize, usize)>,
}

fn sichtbar(roh: &Roh, k: usize) -> bool {
    if roh.flaeche[k] < AB_M2 || roh.fest[k] || roh.see_an[k] != 0 {
        return false;
    }
    let (x, z) = roh.feld.ort(k);
    let r = roh.raster.nr(x, z);
    let s = &roh.raster.v[r];
    roh.flaeche[k] > AB_M2 * (1.0 + 2.2 * s.sand + 3.0 * roh.aue[r]) && s.karst < 0.4 && vom_platz(x, z) > 2500.0 && roh.stuetzen.iter().all(|q| (q.0.0 - x).abs() > 1000.0 || weit(q.0, (x, z)) > 1000.0)
}

/// walls across valleys: lakes in the mountains, chains of ponds in the hills
pub fn stauen(roh: &mut Roh, plan: &Plan, salz: u32) {
    let nx = roh.feld.nx;
    // ---- places where a wall would hold much: [worth, node]
    let mut wahl: Vec<(f32, usize)> = Vec::new();
    let mut teichwahl: Vec<(f32, usize)> = Vec::new();
    for k in 0..roh.flaeche.len() {
        let a = roh.flaeche[k];
        if !(5.0e5..9.0e7).contains(&a) || roh.fest[k] || roh.see_an[k] != 0 {
            continue;
        }
        let los = rand01(k as i32, 3, salz ^ 0xD1);
        if los > 0.03 {
            continue;
        }
        let (x, z) = roh.feld.ort(k);
        if crate::tiefe(x) < 3000.0 || z.abs() > crate::Z1 - 1500.0 || vom_platz(x, z) < 7000.0 {
            continue;
        }
        let s = &roh.raster.v[roh.raster.nr(x, z)];
        if a > 5.0e6 && s.berg > 0.25 && s.karst < 0.3 {
            wahl.push((los * 33.0, k));
        } else if a < 5.0e6 && s.berg < 0.4 && s.karst < 0.2 && s.sand < 0.3 && (a > 7.0e5) {
            teichwahl.push((los * 33.0, k));
        }
    }
    wahl.sort_by(|a, b| a.0.total_cmp(&b.0));
    teichwahl.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut da = 0;
    let mut orte: Vec<P> = Vec::new();
    for &(_, k) in wahl.iter().take(4000) {
        if da >= plan.stauseen {
            break;
        }
        let p = roh.feld.ort(k);
        if orte.iter().any(|q| weit(*q, p) < 7000.0) {
            continue;
        }
        let hoch = 22.0 + 42.0 * rand01(k as i32, 4, salz ^ 0xD2);
        if mauer(roh, k, hoch, [1.6e5, 7.0e6], 270.0, Seeart::Stausee) {
            da += 1;
            orte.push(p);
        }
    }
    let mut ketten = 0;
    for &(_, k) in teichwahl.iter().take(6000) {
        if ketten >= plan.teiche {
            break;
        }
        let p = roh.feld.ort(k);
        if orte.iter().any(|q| weit(*q, p) < 5000.0) {
            continue;
        }
        // (one above the other, up the valley)
        let mut q = k;
        let mut zahl = 0;
        let hoechstens = 2 + (rand01(k as i32, 5, salz ^ 0xD3) * 5.0) as usize;
        for schritt in 0..220 {
            if zahl >= hoechstens {
                break;
            }
            if roh.see_an[q] == 0 && (zahl == 0 || schritt % 3 == 0) {
                let hoch = 2.4 + 2.6 * rand01(q as i32, 6, salz ^ 0xD4);
                zahl += usize::from(mauer(roh, q, hoch, [6000.0, 1.4e5], 130.0, Seeart::Teich));
            }
            // (on upwards: where most comes from)
            let mut best = (0.0f32, usize::MAX);
            for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let n = (q as i32 + dz * nx as i32 + dx) as usize;
                if n < roh.hinab.len() && roh.hinab[n] as usize == q && roh.flaeche[n] > best.0 {
                    best = (roh.flaeche[n], n);
                }
            }
            if best.1 == usize::MAX || best.0 < 2.0e5 {
                break;
            }
            q = best.1;
        }
        if zahl > 0 {
            ketten += 1;
            orte.push(p);
        }
    }
}

/// a wall `hoch` over the valley's floor at a node: what it holds back becomes a lake, if its size is right and the wall not too long
fn mauer(roh: &mut Roh, k: usize, hoch: f32, m2: [f32; 2], lang: f32, art: Seeart) -> bool {
    let f = &roh.feld;
    let p = f.ort(k);
    // (the way the valley runs there: from some nodes above to some below)
    let mut unten = k;
    for _ in 0..5 {
        unten = roh.hinab[unten] as usize;
    }
    let u = f.ort(unten);
    let l = weit(p, u);
    if l < 30.0 || roh.fest[unten] || roh.see_an[unten] != 0 {
        return false;
    }
    let (ex, ez) = ((u.0 - p.0) / l, (u.1 - p.1) / l);
    let y0 = f.spline(p.0, p.1);
    let y = y0 + hoch;
    // (across it, until the slopes stand over the crest)
    let seite = |s: f32| -> Option<f32> {
        let mut d = 0.0;
        while d < lang {
            d += 8.0;
            if f.spline(p.0 - ez * s * d, p.1 + ex * s * d) > y + 1.0 {
                return Some(d + 6.0);
            }
        }
        None
    };
    let (Some(a), Some(b)) = (seite(1.0), seite(-1.0)) else { return false };
    let nr = roh.seen.len() as u16 + 1;
    if roh.seen.len() > 60_000 {
        return false;
    }
    // ---- the water behind it
    let je = f.schritt * f.schritt;
    let hoechstens = (m2[1] / je) as usize;
    let nx = f.nx as i32;
    let mut teil: Vec<u32> = Vec::new();
    let mut kasten = [usize::MAX, usize::MAX, 0, 0];
    let hinter = |x: f32, z: f32| (x - p.0) * ex + (z - p.1) * ez < -4.0;
    // (begun some nodes above the wall)
    let start = f.knoten(p.0 - ex * 1.6 * f.schritt, p.1 - ez * 1.6 * f.schritt);
    if roh.see_an[start] != 0 || roh.fest[start] || f.v[start] >= y {
        return false;
    }
    let mut gut = true;
    let mut tief = 0.0f32;
    let am = |k: usize, roh_an: &mut Vec<u16>, teil: &mut Vec<u32>| {
        roh_an[k] = nr;
        teil.push(k as u32);
    };
    am(start, &mut roh.see_an, &mut teil);
    let mut i = 0;
    while i < teil.len() {
        let q = teil[i] as i32;
        i += 1;
        let (x, z) = (q % nx, q / nx);
        kasten = [kasten[0].min(x as usize), kasten[1].min(z as usize), kasten[2].max(x as usize), kasten[3].max(z as usize)];
        tief = tief.max(y - f.v[q as usize]);
        if x < 4 || z < 4 || x > nx - 5 || z > f.nz as i32 - 5 || teil.len() > hoechstens {
            gut = false;
            break;
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = ((z + dz) * nx + x + dx) as usize;
            if roh.see_an[n] != 0 || f.v[n] >= y {
                continue;
            }
            let (wx, wz) = f.ort(n);
            if !hinter(wx, wz) {
                // (round the wall's end: it holds nothing)
                let quer = -(wx - p.0) * ez + (wz - p.1) * ex;
                if quer > a || quer < -b {
                    gut = false;
                }
                continue;
            }
            if roh.fest[n] {
                gut = false;
                continue;
            }
            am(n, &mut roh.see_an, &mut teil);
        }
    }
    if !gut || (teil.len() as f32) * je < m2[0] {
        for &k in &teil {
            roh.see_an[k as usize] = 0;
        }
        return false;
    }
    let mitte = teil[teil.len() / 2] as usize;
    // (the lake on its left: a -> b)
    let wall = ((p.0 - ez * a, p.1 + ex * a), (p.0 + ez * b, p.1 - ex * b));
    let links = (wall.1.0 - wall.0.0) * (p.1 - 50.0 * ez - wall.0.1) - (wall.1.1 - wall.0.1) * (p.0 - 50.0 * ex - wall.0.0) > 0.0;
    let wall = if links { wall } else { (wall.1, wall.0) };
    let ort = f.ort(mitte);
    roh.seen.push(Rohsee { y, m2: teil.len() as f32 * je, ort, tief, art, kasten, wall: Some(wall) });
    true
}

/// what a stream looks like before it is joined to the others
struct Form {
    punkte: Vec<P>,
    y: Vec<f32>,
    halb: Vec<f32>,
    /// half as wide as its valley's even floor (at every point of the guide)
    boden: Vec<f32>,
    leit: Vec<P>,
    leit_y: Vec<f32>,
    /// the nodes' places along the points
    wo: Vec<u32>,
}

/// falling as a stream does: what is too high is cut, what is too low is filled, more cut than filled
fn fallend(y: &mut [f32]) {
    let n = y.len();
    let mut unten = y.to_vec();
    for i in 1..n {
        unten[i] = unten[i].min(unten[i - 1]);
    }
    let mut oben = y.to_vec();
    for i in (0..n - 1).rev() {
        oben[i] = oben[i].max(oben[i + 1]);
    }
    for i in 0..n {
        y[i] = 0.82 * unten[i] + 0.18 * oben[i];
    }
}

fn formen(f: &Feld, roh: &Roh, w: &Weg, salz: u32) -> Form {
    let roh_p: Vec<P> = w.knoten.iter().map(|&k| f.ort(k as usize)).collect();
    let n = roh_p.len();
    let mut p = roh_p;
    runden(&mut p, 5);
    // ---- in a valley it runs where the valley is lowest
    for runde in 0..3 {
        let alt = p.clone();
        for i in 1..n - 1 {
            let r = richtung(&alt, i);
            let faellt = (f.spline(alt[i - 1].0, alt[i - 1].1) - f.spline(alt[i + 1].0, alt[i + 1].1)).abs() / weit(alt[i - 1], alt[i + 1]).max(1.0);
            let stark = smooth(0.006, 0.03, faellt);
            if stark <= 0.0 {
                continue;
            }
            let mut best = (f32::MAX, 0.0f32);
            for q in -4..=4 {
                let d = q as f32 * if runde == 0 { 11.0 } else { 6.0 };
                let h = f.spline(alt[i].0 - r.1 * d, alt[i].1 + r.0 * d) + 0.0012 * d * d;
                if h < best.0 {
                    best = (h, d);
                }
            }
            p[i] = (alt[i].0 - r.1 * best.1 * stark, alt[i].1 + r.0 * best.1 * stark);
        }
        runden(&mut p, 2);
    }
    let m2: Vec<f32> = w.knoten.iter().map(|&k| roh.flaeche[k as usize]).collect();
    // ---- the guide: its level, how much it winds
    let mut y: Vec<f32> = p.iter().map(|q| f.spline(q.0, q.1) - 0.42).collect();
    fallend(&mut y);
    let mut faellt = vec![0.0f32; n];
    for i in 0..n {
        let (a, b) = (i.saturating_sub(7), (i + 7).min(n - 1));
        let l: f32 = p[a..=b].windows(2).map(|q| weit(q[0], q[1])).sum();
        faellt[i] = (y[a] - y[b]).max(0.0) / l.max(1.0);
    }
    // (its catchment at the junction is the other one's)
    let hb: Vec<f32> = (0..n).map(|i| halb(m2[i.min(n - 2)])).collect();
    let breit: Vec<f32> = hb.iter().map(|h| (2.0 * h).max(5.0)).collect();
    let spiel: Vec<f32> = (0..n).map(|i| {
        let flach = 1.0 - smooth(0.0025, 0.022, faellt[i]);
        let rand = (i.min(n - 1 - i) as f32 / 5.0).min(1.0);
        breit[i] * misch(0.6, 7.5, flach) * (0.7 + 0.6 * grad(p[i].0 / 1900.0, p[i].1 / 1900.0, salz ^ 0x62)) * rand
    }).collect();
    let boden: Vec<f32> = (0..n).map(|i| {
        let flach = 1.0 - smooth(0.004, 0.05, faellt[i]);
        let (x, z) = p[i];
        let hart = roh.raster.v[roh.raster.nr(x, z)].berg;
        (spiel[i].min(4.5 * breit[i]) * 1.15 + 1.5 * breit[i] + flach * (16.0 + 13.0 * sqrt_fast(m2[i] * 1.0e-6)) * (1.0 - 0.45 * hart)).min(420.0)
    }).collect();
    // (a stream too runs calmly down its valley; loops here and there in a level meadow)
    let raum: Vec<f32> = (0..n).map(|i| breit[i] * misch(0.8, 7.5, 1.0 - smooth(0.003, 0.03, faellt[i])) * (i.min(n - 1 - i) as f32 / 5.0).min(1.0)).collect();
    let lang: Vec<f32> = p.iter().enumerate().scan(0.0f32, |s, (i, q)| { if i > 0 { *s += weit(p[i - 1], *q); } Some(*s) }).collect();
    let eigen = salz ^ w.knoten[0];
    let schlinge = if n > 12 { schlingen(&lang, &breit, 0.17, &|i| faellt[i] < 0.007, eigen) } else { vec![0.0; n] };
    let spiel: Vec<f32> = spiel.iter().zip(&schlinge).map(|(a, b)| a * b).collect();
    let l = wandern(&p, &raum, &spiel, &breit, 0.75 + 0.55 * rand01(w.knoten[0] as i32, 9, salz), eigen);
    let auf = |v: &[f32], u: f32| { let i = (u.max(0.0) as usize).min(n - 1); misch(v[i], v[(i + 1).min(n - 1)], (u - i as f32).clamp(0.0, 1.0)) };
    let mut ys: Vec<f32> = l.an.iter().zip(&l.punkte).map(|(&u, q)| { let g = auf(&y, u); if auf(&faellt, u) > 0.02 { g.min(f.spline(q.0, q.1) - 0.35) } else { g } }).collect();
    for i in 1..ys.len() {
        ys[i] = ys[i].min(ys[i - 1]);
    }
    let hs: Vec<f32> = l.an.iter().map(|&u| auf(&hb, u) * (1.0 + 0.18 * grad(u * 0.21, 0.5, salz ^ 0x63))).collect();
    let mut wo = vec![0u32; n];
    for (i, &u) in l.an.iter().enumerate() {
        wo[(u + 0.5) as usize % n] = i as u32;
    }
    let mut z = 0;
    for w in &mut wo {
        z = z.max(*w);
        *w = z;
    }
    Form { punkte: l.punkte, y: ys, halb: hs, boden, leit: p, leit_y: y, wo }
}

/// all streams of the land; their valleys' floors are made even in the field
pub fn ziehen(roh: &mut Roh, werk: &Werk, salz: u32) -> Vec<Bachlauf> {
    let n = roh.flaeche.len();
    let nx = roh.feld.nx;
    // ---- every node's largest one that runs into it
    let sicht: Vec<bool> = {
        let r = &*roh;
        werk.alle(r.feld.nz, &|j| (j * nx..(j + 1) * nx).map(|k| sichtbar(r, k)).collect::<Vec<_>>()).concat()
    };
    let mut haupt = vec![u32::MAX; n];
    for k in 0..n {
        let d = roh.hinab[k] as usize;
        if sicht[k] && d != k && (haupt[d] == u32::MAX || roh.flaeche[k] > roh.flaeche[haupt[d] as usize]) {
            haupt[d] = k as u32;
        }
    }
    let mut wege: Vec<Weg> = Vec::new();
    let mut an: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
    for &k in &roh.folge {
        let k = k as usize;
        let d = roh.hinab[k] as usize;
        if !sicht[k] || (haupt[d] as usize == k && sicht[d]) {
            continue;
        }
        let mut weg = vec![d as u32, k as u32];
        let mut q = k;
        while haupt[q] != u32::MAX {
            q = haupt[q] as usize;
            weg.push(q as u32);
        }
        // (out of a lake: it begins in it)
        let aus_see = {
            let (i, j) = ((q % nx) as i32, (q / nx) as i32);
            let mut da = None;
            for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (a, b) = (i + dx, j + dz);
                if a >= 0 && b >= 0 && (a as usize) < nx && (b as usize) < roh.feld.nz {
                    let m = b as usize * nx + a as usize;
                    if roh.see_an[m] != 0 && roh.hinab[m] as usize == q {
                        da = Some(m as u32);
                    }
                }
            }
            da
        };
        if let Some(m) = aus_see {
            weg.push(m);
        }
        weg.reverse();
        if weg.len() < if aus_see.is_some() { 3 } else { 9 } {
            continue;
        }
        let eltern = an.get(&(d as u32)).map(|&(w, i)| (w as usize, i as usize));
        // (one that runs into a stream too short to be drawn is not drawn either)
        if eltern.is_none() && sicht[d] {
            continue;
        }
        let nr = wege.len() as u32;
        for (i, &q) in weg.iter().enumerate().take(weg.len() - 1) {
            an.insert(q, (nr, i as u32));
        }
        wege.push(Weg { knoten: weg, eltern });
    }
    let mut formen: Vec<Form> = {
        let r = &*roh;
        werk.alle(wege.len(), &|i| self::formen(&r.feld, r, &wege[i], salz))
    };
    // ---- joined: each ends where the one it runs into flows now
    let mut out: Vec<Bachlauf> = Vec::with_capacity(wege.len());
    for (nr, w) in wege.iter().enumerate() {
        let ende = w.knoten[w.knoten.len() - 1] as usize;
        let (mut nach, mut ziel): (Wohin, Option<(P, f32)>) = (Wohin::Rand, None);
        let mut fo = core::mem::replace(&mut formen[nr], Form { punkte: Vec::new(), y: Vec::new(), halb: Vec::new(), boden: Vec::new(), leit: Vec::new(), leit_y: Vec::new(), wo: Vec::new() });
        if let Some((e, i)) = w.eltern {
            let g = &out[e];
            let m = formen[e].wo.get(i).map_or(0, |&m| m as usize).min(g.punkte.len() - 1);
            // (where the two first meet)
            let (von, bis) = (m.saturating_sub(26), (m + 27).min(g.punkte.len()));
            let mut treffer = None;
            'such: for (k, p) in fo.punkte.iter().enumerate().skip(fo.punkte.len().saturating_sub(40)) {
                for q in von..bis {
                    if weit(*p, g.punkte[q]) < g.halb[q] + 3.0 {
                        treffer = Some((k, q));
                        break 'such;
                    }
                }
            }
            let (k, q) = treffer.unwrap_or_else(|| {
                let p = fo.punkte[fo.punkte.len() - 1];
                (fo.punkte.len() - 1, (von..bis).min_by(|&a, &b| weit(g.punkte[a], p).total_cmp(&weit(g.punkte[b], p))).unwrap_or(m))
            });
            let q = (q + 1).min(g.punkte.len() - 1);
            fo.punkte.truncate(k.max(1));
            nach = Wohin::Band(e as u32);
            ziel = Some((g.punkte[q], g.spiegel[q]));
        } else if roh.see_an[ende] != 0 {
            let s = roh.see_an[ende] as u32 - 1;
            nach = Wohin::See(s);
            ziel = Some((fo.punkte[fo.punkte.len() - 1], roh.seen[s as usize].y));
            fo.punkte.pop();
        } else if roh.fest[ende] {
            // (a great river: its real course, the nearest place of it)
            let p = fo.punkte[fo.punkte.len() - 1];
            let mut best = (f32::MAX, 0usize, 0usize);
            for (a, r) in roh.fluesse.iter().enumerate() {
                for (b, q) in r.punkte.iter().enumerate() {
                    let d = weit(*q, p);
                    if d < best.0 {
                        best = (d, a, b);
                    }
                }
            }
            if best.0 < 200.0 {
                let r = &roh.fluesse[best.1];
                let k = fo.punkte.iter().enumerate().skip(fo.punkte.len().saturating_sub(40)).find(|(_, q)| weit(**q, r.punkte[best.2]) < r.halb[best.2] + 4.0).map_or(fo.punkte.len() - 1, |t| t.0);
                fo.punkte.truncate(k.max(1));
                let q = (best.2 + 1).min(r.punkte.len() - 1);
                nach = Wohin::Band(u32::MAX - best.1 as u32);
                ziel = Some((r.punkte[q], r.spiegel[q]));
            }
        } else if !roh.fest[ende] && sicht.get(ende) == Some(&false) {
            nach = Wohin::Weg;
        }
        let m = fo.punkte.len();
        fo.y.truncate(m);
        fo.halb.truncate(m);
        if let Some((p, y)) = ziel {
            // (the last steps, and never lower than what it runs into)
            let von = fo.punkte[m - 1];
            let teile = (weit(von, p) / 9.0) as usize + 1;
            let (y0, h0) = (fo.y[m - 1], fo.halb[m - 1]);
            for t in 1..=teile {
                let s = t as f32 / teile as f32;
                fo.punkte.push((misch(von.0, p.0, s), misch(von.1, p.1, s)));
                fo.y.push(misch(y0, y, s));
                fo.halb.push(h0);
            }
            let a = (m + teile).saturating_sub(teile + 9);
            let mut t = fo.punkte[a..].to_vec();
            runden(&mut t, 5);
            fo.punkte[a..].copy_from_slice(&t);
            for v in &mut fo.y {
                *v = v.max(y);
            }
        }
        let aus = roh.see_an[w.knoten[0] as usize];
        if aus != 0 {
            // (it leaves the lake on its level)
            let y = roh.seen[aus as usize - 1].y;
            for v in &mut fo.y {
                *v = v.min(y);
            }
            fo.y[0] = y;
        }
        let m2 = roh.flaeche[w.knoten[w.knoten.len() - 2] as usize];
        out.push(Bachlauf { punkte: core::mem::take(&mut fo.punkte), spiegel: core::mem::take(&mut fo.y), halb: core::mem::take(&mut fo.halb), m2, nach, aus: (aus != 0).then(|| aus as u32 - 1) });
        formen[nr] = fo;
    }
    // ---- the larger ones have made their valley's floor even
    let f = &mut roh.feld;
    let mut nah = vec![1.0f32; n];
    let mut ziel = vec![0.0f32; n];
    for (fo, b) in formen.iter().zip(&out) {
        if b.m2 < 2.5e6 {
            continue;
        }
        for i in (0..fo.leit.len()).step_by(2) {
            let r = fo.boden[i];
            if r < 0.9 * f.schritt {
                continue;
            }
            let p = fo.leit[i];
            // (the level where the stream really is)
            let y = fo.leit_y[i].min(b.spiegel[(fo.wo[i] as usize).min(b.spiegel.len() - 1)]);
            let q = (r / f.schritt) as i32 + 1;
            let k0 = f.knoten(p.0, p.1);
            let (i0, j0) = ((k0 % f.nx) as i32, (k0 / f.nx) as i32);
            for b in (j0 - q).max(0)..=(j0 + q).min(f.nz as i32 - 1) {
                for a in (i0 - q).max(0)..=(i0 + q).min(f.nx as i32 - 1) {
                    let k = b as usize * f.nx + a as usize;
                    let t = weit((f.x(a as usize), f.z(b as usize)), p) / r;
                    if t < nah[k] {
                        nah[k] = t;
                        ziel[k] = y;
                    }
                }
            }
        }
    }
    for k in 0..n {
        let t = nah[k];
        if t < 1.0 && !roh.fest[k] && roh.see_an[k] == 0 {
            let (x, z) = f.ort(k);
            let boden = ziel[k] + 0.75 + 0.45 * t + 0.22 * grad(x / 130.0, z / 130.0, salz ^ 0x64);
            let w = 1.0 - smooth(0.42, 1.0, t);
            f.v[k] += (boden - f.v[k]) * if f.v[k] > boden { w } else { 0.8 * w };
        }
    }
    out
}
