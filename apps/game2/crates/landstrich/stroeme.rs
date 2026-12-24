//! The rivers of the plan: each finds its way over the coarse land, gets its level from its mouth up, its width, its bends.  They are there before
//! the land is shaped: the erosion hangs on them.

use crate::flusslauf::{gleich, misch, runden, schlingen, wandern, weit, Altarm, Lauflinie, Wegnetz, P, WEG_M};
use crate::landschaft::{Ende, Plan};
use crate::noise::{fbm, grad, smooth};
use crate::{vom_platz, Werk, OST, RAND, X0, X1, Z0, Z1};
use alloc::vec;
use alloc::vec::Vec;

/// where the training area's own river lies (game2_core fluss.rs FLUSS_PUNKTE): [x, z, width]; its level there
pub const PLATZFLUSS: [[f32; 3]; 17] = [
    [1190.0, -1960.0, 24.0], [1160.0, -1600.0, 25.0], [1135.0, -1280.0, 26.0], [1120.0, -1000.0, 24.0], [1128.0, -760.0, 24.0], [1140.0, -480.0, 30.0], [1120.0, -200.0, 26.0], [1070.0, 60.0, 34.0],
    [1010.0, 280.0, 45.0], [960.0, 480.0, 60.0], [945.0, 640.0, 80.0], [960.0, 800.0, 70.0], [985.0, 960.0, 40.0], [960.0, 1120.0, 30.0], [930.0, 1280.0, 30.0], [910.0, 1600.0, 28.0], [935.0, 1960.0, 28.0],
];
pub const PLATZSPIEGEL: f32 = 6.0;

/// where a river's water goes
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Muendung {
    /// over the region's edge
    Rand,
    Meer,
    /// into that river, near that point of its guide
    Fluss(usize, usize),
}

/// a river, downstream
#[derive(Clone, Debug)]
pub struct Fluss {
    /// the guide: a point every 100 m or so, its level, how wide the river is there (half), half its flood plain
    pub leit: Vec<P>,
    pub leit_y: Vec<f32>,
    pub leit_halb: Vec<f32>,
    pub leit_aue: Vec<f32>,
    /// the river itself, with its bends: its middle, how far along the guide, level, half width
    pub punkte: Vec<P>,
    pub an: Vec<f32>,
    pub spiegel: Vec<f32>,
    pub halb: Vec<f32>,
    pub altarme: Vec<Altarm>,
    pub nach: Muendung,
    pub platz: Option<usize>,
    pub kies: f32,
    /// a canal; its locks: where along the guide, how much higher it is upstream of each (< 0: lower, behind its highest reach)
    pub kanal: bool,
    pub schleusen: Vec<(usize, f32)>,
}

/// the training area's river as a smooth line (Catmull and Rom, as the game does it)
fn platzlinie(ox: f32) -> (Vec<P>, Vec<f32>) {
    let q = |i: i32| PLATZFLUSS[i.clamp(0, 16) as usize];
    let (mut p, mut h) = (Vec::new(), Vec::new());
    for i in 0..16 {
        for s in 0..4 {
            let t = s as f32 / 4.0;
            let (a, b, c, d) = (q(i - 1), q(i), q(i + 1), q(i + 2));
            let k = |n: usize| 0.5 * (2.0 * b[n] + (c[n] - a[n]) * t + (2.0 * a[n] - 5.0 * b[n] + 4.0 * c[n] - d[n]) * t * t + (3.0 * b[n] - a[n] - 3.0 * c[n] + d[n]) * t * t * t);
            p.push((ox + k(0), k(1)));
            h.push(0.5 * k(2));
        }
    }
    p.push((ox + PLATZFLUSS[16][0], PLATZFLUSS[16][1]));
    h.push(0.5 * PLATZFLUSS[16][2]);
    (p, h)
}

/// how long a line is up to each of its points
fn laengen(p: &[P]) -> Vec<f32> {
    let mut s = 0.0;
    let mut out = vec![0.0];
    for w in p.windows(2) {
        s += weit(w[0], w[1]);
        out.push(s);
    }
    out
}

struct Wege<'a> {
    netz: Wegnetz,
    /// the envelope at every node
    e: Vec<f32>,
    berg: Vec<f32>,
    plan: &'a Plan,
    /// which river's guide runs near a node (its number + 1)
    belegt: Vec<u16>,
}

impl Wege<'_> {
    fn neu<'a>(plan: &'a Plan, werk: &Werk) -> Wege<'a> {
        let (nx, nz) = Wegnetz::masse();
        let mut netz = Wegnetz { nx, nz, kosten: Vec::new() };
        let n = (nx * nz) as usize;
        let ort = |k: usize| ((k as i32 % nx) as f32 * WEG_M + X0 - RAND, (k as i32 / nx) as f32 * WEG_M + Z0 - RAND);
        let v = werk.alle(n, &|k| {
            let (x, z) = ort(k);
            let s = plan.stelle(x, z);
            let see = plan.kueste(x, z);
            let mut in_mulde = 0.0f32;
            for m in &plan.mulden {
                let (dx, dz) = (x - m.x, z - m.z);
                let (u, v) = ((dx * m.hin.0 + dz * m.hin.1) / (m.l + 900.0), (dz * m.hin.0 - dx * m.hin.1) / (m.b + 900.0));
                in_mulde = in_mulde.max(1.0 - smooth(0.6, 1.2, u * u + v * v));
            }
            for m in &plan.kegel {
                in_mulde = in_mulde.max(1.0 - smooth(m[2], 1.5 * m[2], weit((x, z), (m[0], m[1]))));
            }
            let e = s.h + 0.8 * s.hebt;
            let laune = 0.9 * fbm(x / 8000.0, z / 8000.0, plan.salz ^ 0x91, 2) + 0.5 * grad(x / 2600.0, z / 2600.0, plan.salz ^ 0x92);
            (e, s.berg, (1.15 + laune).max(0.35) * (1.0 + 2.5 * s.berg) + 7.0 * in_mulde + 0.35 * s.kuppig + if see < -400.0 { 0.2 } else { 0.0 })
        });
        let e: Vec<f32> = v.iter().map(|q| q.0).collect();
        netz.kosten = v.iter().map(|q| q.2 + 0.030 * (q.0 - plan.grund[0] + plan.grund[3]).clamp(-60.0, 900.0).max(0.0)).collect();
        Wege { netz, e, berg: v.iter().map(|q| q.1).collect(), plan, belegt: vec![0; n] }
    }

    fn bei(&self, v: &[f32], p: P) -> f32 {
        v[self.netz.nr(p)]
    }

    fn belegen(&mut self, nr: usize, p: &[P]) {
        for q in p {
            let k = self.netz.nr(*q);
            self.belegt[k] = nr as u16 + 1;
        }
    }

    /// the way by the places in `ueber` to the end; it may run into another river before: then that is its end
    fn weg(&self, von: P, ueber: &[P], nach: &Ende, platz: Option<usize>, fluesse: &[Fluss]) -> (Vec<P>, Muendung) {
        let nx = self.netz.nx;
        let nah = |k: usize| -> u16 {
            let mut da = self.belegt[k];
            for d in [1, -1, nx, -nx, nx + 1, nx - 1, 1 - nx, -nx - 1] {
                let q = k as i32 + d;
                if da == 0 && q >= 0 && (q as usize) < self.belegt.len() {
                    da = self.belegt[q as usize];
                }
            }
            da
        };
        let frei = |k: usize| {
            let (x, z) = self.netz.ort(k);
            let mut c = 26.0 * (1.0 - smooth(5200.0, 8200.0, vom_platz(x, z)));
            // (round the lesser bases; behind the barracks only where it cannot be helped)
            for s in &self.plan.stuetzen {
                c += 30.0 * (1.0 - smooth(1500.0, 2700.0, weit(*s, (x, z))));
            }
            if crate::jenseits(x) {
                c += 6.0;
            }
            // (not along the region's very edge)
            let am = (x - X0 + RAND).min(X1 + RAND - x).min(z - Z0 + RAND).min(Z1 + RAND - z);
            c += 2.5 * (1.0 - smooth(1500.0, 5000.0, am));
            if platz.is_some() {
                // (its own plain it crosses only where it has to; it breaks through no mountains)
                c = c.min(9.0) + 30.0 * self.berg[k];
            }
            c
        };
        let mut weg: Vec<P> = vec![von];
        let mut ende = match nach { Ende::Meer => Muendung::Meer, _ => Muendung::Rand };
        for i in 0..=ueber.len() {
            let a = weg[weg.len() - 1];
            let letzter = i == ueber.len();
            let ziel_ort = if letzter { match nach { Ende::Ort(p) => Some(self.netz.nr(*p)), _ => None } } else { Some(self.netz.nr(ueber[i])) };
            let anfang = weit(a, von) < 1.0;
            let ziel = |k: usize| -> bool {
                if ziel_ort == Some(k) {
                    return true;
                }
                if !letzter {
                    return false;
                }
                let (x, z) = self.netz.ort(k);
                if matches!(nach, Ende::Meer) && self.plan.kueste(x, z) < -700.0 {
                    return true;
                }
                // (an airfield's river leaves over the southern edge if the other one is too far off)
                if platz.is_some() && matches!(nach, Ende::Fluss(_)) && self.plan.meer.is_none() && z >= Z1 + RAND - 1.0 {
                    return true;
                }
                // (any river it meets)
                self.belegt[k] != 0 && !(anfang && weit((x, z), a) < 3000.0)
            };
            let dazu = |k: usize| {
                let mut c = frei(k);
                if !letzter && nah(k) != 0 {
                    c += 40.0;
                }
                if letzter && nah(k) != 0 && matches!(nach, Ende::Ort(_) | Ende::Meer) {
                    c += 5.0;
                }
                if !matches!(nach, Ende::Meer) && self.plan.kueste(self.netz.ort(k).0, self.netz.ort(k).1) < 0.0 {
                    c += 60.0;
                }
                c
            };
            let w = self.netz.weg(a, &ziel, &dazu);
            if w.is_empty() {
                continue;
            }
            weg.extend(w.into_iter().skip(1));
        }
        let letzt = weg[weg.len() - 1];
        let n = self.belegt[self.netz.nr(letzt)];
        if n != 0 {
            let nr = n as usize - 1;
            let l = &fluesse[nr].leit;
            let j = (0..l.len()).min_by(|&a, &b| weit(l[a], letzt).total_cmp(&weit(l[b], letzt))).unwrap_or(0);
            ende = Muendung::Fluss(nr, j);
        } else if let Ende::Ort(p) = nach {
            weg.push(*p);
        }
        (weg, ende)
    }
}

/// a rough way becomes a guide
fn zum_leit(mut p: Vec<P>) -> Vec<P> {
    runden(&mut p, 5);
    let mut p = gleich(&p, 100.0);
    runden(&mut p, 30);
    gleich(&p, 100.0)
}

/// a great river has no small bends: the wider it is, the rounder its guide
fn beruhigen(mut p: Vec<P>, breit: f32) -> Vec<P> {
    let weit = 5.5 * breit / 100.0;
    runden(&mut p, (2.0 * weit * weit) as usize);
    gleich(&p, 100.0)
}

/// a rough way becomes a canal: long straight reaches (Douglas and Peucker), wide curves between them
fn gerade(p: &[P]) -> Vec<P> {
    let mut bleibt = vec![false; p.len()];
    (bleibt[0], bleibt[p.len() - 1]) = (true, true);
    let mut stapel = vec![(0, p.len() - 1)];
    while let Some((a, b)) = stapel.pop() {
        let mut best = (520.0f32 * 520.0, 0);
        for i in a + 1..b {
            let d = crate::lot(p[i].0, p[i].1, p[a].0, p[a].1, p[b].0, p[b].1)[0];
            if d > best.0 {
                best = (d, i);
            }
        }
        if best.1 != 0 {
            bleibt[best.1] = true;
            stapel.extend([(a, best.1), (best.1, b)]);
        }
    }
    let mut q = gleich(&p.iter().zip(&bleibt).filter(|(_, b)| **b).map(|(p, _)| *p).collect::<Vec<_>>(), 100.0);
    runden(&mut q, 14);
    gleich(&q, 100.0)
}

pub fn fluesse(plan: &Plan, werk: &Werk) -> Vec<Fluss> {
    let mut wege = Wege::neu(plan, werk);
    let mut out: Vec<Fluss> = Vec::new();
    let leer = |leit: Vec<P>, nach, platz, kies| Fluss { leit, leit_y: Vec::new(), leit_halb: Vec::new(), leit_aue: Vec::new(), punkte: Vec::new(), an: Vec::new(), spiegel: Vec::new(), halb: Vec::new(), altarme: Vec::new(), nach, platz, kies, kanal: false, schleusen: Vec::new() };
    // ---- the guides
    let mut fest: Vec<Option<(usize, usize)>> = Vec::new();
    for w in &plan.fluesse {
        let (leit, nach, f) = if let Some(k) = w.platz {
            let ox = if k == 0 { 0.0 } else { OST };
            let (mitte, _) = platzlinie(ox);
            let (oben, unten) = ((ox + 1230.0, -2500.0), (ox + 960.0, 2500.0));
            let (mut a, _) = wege.weg(w.von, &[oben], &Ende::Ort(oben), None, &out);
            // (one that would have to cross another river begins behind it)
            if let Some(i) = a.iter().rposition(|&p| wege.belegt[wege.netz.nr(p)] != 0) {
                a.drain(..(i + 5).min(a.len() - 2));
            }
            // (nor does it come through a mountain: it rises at its foot)
            if let Some(i) = a.iter().rposition(|&p| wege.bei(&wege.berg, p) > 0.35) {
                a.drain(..i.min(a.len() - 5));
            }
            a.pop();
            let (b, nach) = wege.weg(unten, &[], &w.nach, Some(k), &out);
            let mut l = zum_leit({ a.push(oben); a });
            let (vor, m) = (l.len(), mitte.len());
            l.extend_from_slice(&mitte);
            l.extend(zum_leit(b));
            // (joined without a kink: the ends of the outer parts are bent towards the fixed one)
            let n = l.len();
            for _ in 0..12 {
                for i in (vor.saturating_sub(9)..vor).chain(vor + m..(vor + m + 9).min(n - 1)) {
                    if i > 0 && i + 1 < n {
                        l[i] = (0.5 * l[i].0 + 0.25 * (l[i - 1].0 + l[i + 1].0), 0.5 * l[i].1 + 0.25 * (l[i - 1].1 + l[i + 1].1));
                    }
                }
            }
            (l, nach, Some((vor, vor + m)))
        } else {
            let (p, nach) = wege.weg(w.von, &w.ueber, &w.nach, None, &out);
            (if w.kanal { gerade(&p) } else { let q = zum_leit(p); beruhigen(q, 2.0 * w.halb[1]) }, nach, None)
        };
        let nr = out.len();
        wege.belegen(nr, &leit);
        out.push(Fluss { kanal: w.kanal, ..leer(leit, nach, w.platz, w.kies) });
        fest.push(f);
    }
    // ---- the levels.  The airfields' rivers are given: what they run into has to lie low enough
    let lang: Vec<Vec<f32>> = out.iter().map(|f| laengen(&f.leit)).collect();
    let meer = plan.meer.map_or(0.0, |m| m.y);
    // (how far it is from a point of a river to the end of all water)
    let rest = |out: &[Fluss], mut nr: usize, mut j: usize| -> (f32, bool) {
        let mut s = 0.0;
        for _ in 0..8 {
            let l = &lang[nr];
            s += l[l.len() - 1] - l[j.min(l.len() - 1)];
            match out[nr].nach {
                Muendung::Fluss(n, k) => (nr, j) = (n, k),
                Muendung::Meer => return (s, true),
                Muendung::Rand => return (s, false),
            }
        }
        (s, false)
    };
    // (the most a river may have at a point of its guide)
    let mut hoechst: Vec<Vec<(usize, f32)>> = vec![Vec::new(); out.len()];
    let mut am_wenigsten: Vec<f32> = plan.fluesse.iter().map(|w| w.gefaelle[0]).collect();
    for i in (0..out.len()).rev() {
        let Some((_, bis)) = fest[i] else { continue };
        let (weg, ins_meer) = rest(&out, i, bis);
        let je = if ins_meer { (PLATZSPIEGEL - meer - 0.3) / weg } else { 0.00022f32.min(16.0 / weg) };
        am_wenigsten[i] = je;
        let (mut nr, mut s) = (i, lang[i][lang[i].len() - 1] - lang[i][bis]);
        while let Muendung::Fluss(n, k) = out[nr].nach {
            hoechst[n].push((k, PLATZSPIEGEL - je * s));
            am_wenigsten[n] = am_wenigsten[n].min(je);
            s += lang[n][lang[n].len() - 1] - lang[n][k];
            nr = n;
        }
    }
    for i in 0..out.len() {
        let w = &plan.fluesse[i];
        let l = &lang[i];
        let n = l.len();
        let e: Vec<f32> = out[i].leit.iter().map(|&p| wege.bei(&wege.e, p)).collect();
        let berg: Vec<f32> = { let b: Vec<f32> = out[i].leit.iter().map(|&p| wege.bei(&wege.berg, p)).collect(); (0..n).map(|k| { let (a, z) = (k.saturating_sub(8), (k + 9).min(n)); b[a..z].iter().sum::<f32>() / (z - a) as f32 }).collect() };
        // (the lowest ground within 1.5 km)
        let tief: Vec<f32> = (0..n).map(|k| e[k.saturating_sub(15)..(k + 16).min(n)].iter().copied().fold(f32::MAX, f32::min)).collect();
        let oben: Vec<f32> = (0..n).map(|k| hoechst[i].iter().map(|&(j, y)| y + w.gefaelle[1] * (l[j] - l[k]).max(0.0)).fold(f32::MAX, f32::min)).collect();
        let schnitt = 3.0 + 0.05 * w.halb[1];
        // (nowhere higher than the lowest ground it has come through: or it would lie on a dam behind every mountain it breaks through)
        let mut bisher = f32::MAX;
        let oben: Vec<f32> = (0..n).map(|k| {
            bisher = bisher.min(tief[k] - schnitt) - if k > 0 { am_wenigsten[i] * (l[k] - l[k - 1]) } else { 0.0 };
            oben[k].min(bisher)
        }).collect();
        let mut y = vec![0.0f32; n];
        y[n - 1] = match out[i].nach {
            Muendung::Meer => meer,
            Muendung::Fluss(m, k) => out[m].leit_y[k.min(out[m].leit_y.len() - 1)],
            Muendung::Rand => (tief[n - 1] - schnitt).min(oben[n - 1]),
        };
        if let (Some((_, bis)), Muendung::Rand) = (fest[i], out[i].nach) {
            y[n - 1] = y[n - 1].min(PLATZSPIEGEL - am_wenigsten[i] * (l[n - 1] - l[bis]));
        }
        for k in (0..n - 1).rev() {
            let ds = l[k + 1] - l[k];
            let (min, max) = (y[k + 1] + am_wenigsten[i] * ds, y[k + 1] + w.gefaelle[1] * ds);
            y[k] = (tief[k] - schnitt).clamp(min, max).min(oben[k].max(min));
            if let Some((von, bis)) = fest[i] {
                if (von.saturating_sub(5)..=bis + 5).contains(&k) {
                    y[k] = PLATZSPIEGEL;
                } else if k > bis {
                    y[k] = y[k].min(PLATZSPIEGEL - am_wenigsten[i] * (l[k] - l[bis]));
                }
            }
        }
        if w.kanal {
            // (level from lock to lock, a little under the land)
            let mut hoch = y[n - 1];
            let mut zuletzt = 0.0f32;
            for k in (0..n - 1).rev() {
                let weg = l[n - 1] - l[k];
                let soll = tief[k] - 2.2;
                if weg > 250.0 && weg - zuletzt > 2600.0 && soll > hoch + 3.5 || zuletzt == 0.0 && weg > 250.0 && soll > hoch + 1.0 {
                    let hub = (soll - hoch).min(11.0);
                    out[i].schleusen.push((k, hub));
                    hoch += hub;
                    zuletzt = weg;
                } else if weg - zuletzt > 1500.0 && soll < hoch - 4.0 {
                    // (over its highest reach it goes down on the other side)
                    let hub = (soll - hoch).max(-11.0);
                    out[i].schleusen.push((k, hub));
                    hoch += hub;
                    zuletzt = weg;
                }
                y[k] = hoch;
            }
            let aue = vec![w.aue; n];
            let f = &mut out[i];
            (f.leit_y, f.leit_halb, f.leit_aue) = (y, vec![w.halb[0]; n], aue);
            continue;
        }
        // (no kinks in its fall)
        for _ in 0..20 {
            for k in 1..n - 1 {
                if fest[i].is_none_or(|(a, b)| k + 6 < a || k > b + 6) {
                    y[k] = 0.5 * y[k] + 0.25 * (y[k - 1] + y[k + 1]);
                }
            }
        }
        // ---- how wide it is, how wide its plain
        let salz = plan.salz ^ (i as u32 * 0x1F35 + 0xB1);
        let ganz = l[n - 1];
        let mut halb: Vec<f32> = (0..n).map(|k| { let t = l[k] / ganz; misch(w.halb[0], w.halb[1], t) * (1.0 + 0.16 * grad(l[k] / 2300.0, 0.5, salz)) * (1.0 - 0.22 * berg[k]) }).collect();
        if let Some((von, bis)) = fest[i] {
            let (_, h) = platzlinie(0.0);
            for k in 0..n {
                let t = |a: f32, b: f32| smooth(a, b, l[k]);
                halb[k] = if k < von { misch(w.halb[0], 12.0, t(0.0, l[von])) * (1.0 + 0.10 * grad(l[k] / 2300.0, 0.5, salz) * (1.0 - t(l[von] - 1500.0, l[von]))) } else if k < bis { h[k - von] } else { misch(14.0, w.halb[1], t(l[bis - 1], ganz)) };
            }
        }
        let mut aue: Vec<f32> = (0..n).map(|k| w.aue * (0.55 + 0.45 * smooth(0.0, 0.25, l[k] / ganz)) * (1.0 + 0.45 * grad(l[k] / 5200.0, 0.5, salz ^ 1)) * (1.0 - 0.78 * berg[k])).map(|v| v.max(2.2 * w.halb[1])).collect();
        if let Some((von, bis)) = fest[i] {
            for k in 0..n {
                let d = if k < von { l[von] - l[k] } else if k > bis { l[k] - l[bis] } else { 0.0 };
                aue[k] = misch(120.0, aue[k], smooth(500.0, 3200.0, d));
            }
        }
        let f = &mut out[i];
        (f.leit_y, f.leit_halb, f.leit_aue) = (y, halb, aue);
    }
    // ---- the bends, each river by itself
    let linien = werk.alle(out.len(), &|i| {
        let f = &out[i];
        let w = &plan.fluesse[i];
        let l = &lang[i];
        let n = l.len();
        if w.kanal {
            return Lauflinie { an: (0..n).map(|k| k as f32).collect(), punkte: f.leit.clone(), altarme: Vec::new() };
        }
        let eigen = w.spiel * 2.0 * w.halb[1] > 1.2 * w.aue;
        let ganz = l[n - 1];
        let mut raum: Vec<f32> = (0..n).map(|k| {
            let frei = (f.leit_aue[k] / w.aue).clamp(0.2, 1.0);
            let s = w.spiel * 2.0 * f.leit_halb[k];
            let s = if eigen { s } else { (s * misch(0.4, 1.0, frei)).min(0.85 * f.leit_aue[k]) };
            s * smooth(0.0, 700.0, l[k].min(ganz - l[k]))
        }).collect();
        if let Some((von, bis)) = fest[i] {
            for (k, s) in raum.iter_mut().enumerate() {
                let d = if k < von { l[von] - l[k] } else if k > bis { l[k] - l[bis] } else { 0.0 };
                *s *= smooth(150.0, 1800.0, d);
            }
        }
        let breit: Vec<f32> = f.leit_halb.iter().map(|h| 2.0 * h).collect();
        // (loops: a tenth of its way, where its plain is level and broad, off the great city and the bases)
        let salz = plan.salz ^ (i as u32 * 0x2B5F + 0xC3);
        let weit_weg = |p: P, q: P, r: f32| weit(p, q) > r;
        let darf = |k: usize| {
            let p = f.leit[k];
            wege.bei(&wege.berg, p) < 0.12 && raum[k] > 4.0 * breit[k] && p.1.abs() < Z1 && weit_weg(p, plan.mitte, 5200.0) && plan.stuetzen.iter().all(|&s| weit_weg(p, s, 2600.0))
        };
        let schlinge = schlingen(l, &breit, 0.17, &darf, salz);
        let spiel: Vec<f32> = raum.iter().zip(&schlinge).map(|(r, s)| r * s).collect();
        wandern(&f.leit, &raum, &spiel, &breit, w.alter.clamp(1.0, 1.7), salz)
    });
    for (i, l) in linien.into_iter().enumerate() {
        let f = &mut out[i];
        let an = |v: &[f32], u: f32| { let k = (u.max(0.0) as usize).min(v.len() - 1); misch(v[k], v[(k + 1).min(v.len() - 1)], (u - k as f32).clamp(0.0, 1.0)) };
        let mut y = f32::MAX;
        f.spiegel = l.an.iter().map(|&u| { y = if f.kanal { an(&f.leit_y, u) } else { y.min(an(&f.leit_y, u)) }; y }).collect();
        f.halb = l.an.iter().map(|&u| an(&f.leit_halb, u)).collect();
        (f.punkte, f.an, f.altarme) = (l.punkte, l.an, l.altarme);
    }
    // ---- a river that runs into another ends on it, where the other runs now
    for i in 0..out.len() {
        if let Muendung::Fluss(n, j) = out[i].nach {
            let ziel = {
                let g = &out[n];
                let letzt = out[i].punkte[out[i].punkte.len() - 1];
                let q = (0..g.punkte.len()).filter(|&q| (g.an[q] - j as f32).abs() < 25.0).min_by(|&a, &b| weit(g.punkte[a], letzt).total_cmp(&weit(g.punkte[b], letzt)));
                q.map(|q| (g.punkte[(q + 2).min(g.punkte.len() - 1)], g.spiegel[(q + 2).min(g.punkte.len() - 1)]))
            };
            if let Some((p, y)) = ziel {
                anbinden(&mut out[i], p, y);
            }
        }
    }
    out
}

/// the last part of a river is led to a place on another one
fn anbinden(f: &mut Fluss, p: P, y: f32) {
    // (what is nearer than the end already falls away)
    let n = f.punkte.len();
    let mut ab = n - 1;
    for k in (n.saturating_sub(60)..n).rev() {
        if weit(f.punkte[k], p) < weit(f.punkte[ab], p) {
            ab = k;
        }
    }
    f.punkte.truncate(ab + 1);
    let von = f.punkte[ab];
    let l = weit(von, p);
    let je = 20.0;
    let mehr = (l / je) as usize + 1;
    let (h, u, y0) = (f.halb[ab], f.an[ab], f.spiegel[ab]);
    f.halb.truncate(ab + 1);
    f.an.truncate(ab + 1);
    f.spiegel.truncate(ab + 1);
    for k in 1..=mehr {
        let t = k as f32 / mehr as f32;
        f.punkte.push((misch(von.0, p.0, t), misch(von.1, p.1, t)));
        f.halb.push(h);
        f.an.push(u);
        f.spiegel.push(misch(y0, y, t));
    }
    let m = f.punkte.len();
    let a = m.saturating_sub(mehr + 14);
    let mut t = f.punkte[a..].to_vec();
    runden(&mut t, 10);
    f.punkte[a..].copy_from_slice(&t);
    for s in &mut f.spiegel {
        *s = s.max(y);
    }
    if let Some(s) = f.spiegel.last_mut() {
        *s = y;
    }
}
