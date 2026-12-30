// t_schweben -- a town after weeks of fire: is anything of its buildings there that nothing holds, or that one sees only half of
//
//   game2 --test landstrich --teil schweben [--nur PLACE/HOUSE,..] [--schaden 20000] [--alles] [--spur | --enden]
//
// Of some hundred damaged buildings the meshes of every stage as the picture makes them, from right before one to kilometres off:
//   in the air      pieces that touch nothing which stands on the ground (halt.rs takes them out)
//   free ends       a gutter, a ledge that lies level and reaches metres past the last thing it touches: it hangs by its other end alone
//   from behind     sight lines from all sides that meet a face's back first, three quarters of a metre round about too.  A face has one side: whoever looks at its back sees the sky, and before it what
//                   stands out from that wall (ledges, a clock's ring, bars of a window) seems to hang there

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::feuerauftrag::{gefechtsstadt, vorkampf};
use game2_core::flugplatz::Land;
use game2_core::zerstoerung::werk::Werk;
use game2_core::zerstoerung::{HausNr, Klasse};

use crate::bild_land::haeuser::form::{einheit, kreuz, minus, punkt, wuerfel, Bauplatz, V};
use crate::bild_land::haeuser::truemmer::{self, Lage};
use crate::bild_land::haeuser::{self, schnitt, zellen, Stufe};
use crate::bild_land::Welt;
use crate::t_truemmer::{schwebend, Netze};
use crate::Ctx;

const STUFEN: [&str; 5] = ["mit Räumen", "bis 155 m", "bis 720 m", "bis 1,9 km", "fern"];
/// how wide a gap still holds in each (m): what the picture itself takes for joined, and a little
const LUECKE: [f32; 5] = [0.21, 0.21, 0.42, 0.72, 0.72];
/// sight lines so far from each other (m)
const JE: f32 = 0.25;
/// (which way, how far down one looks) from where a building is looked at
const BLICKE: [(f32, f32); 9] = [(0.3, 0.06), (1.35, 0.06), (2.4, 0.06), (3.45, 0.06), (4.5, 0.06), (5.55, 0.06), (0.8, 0.8), (2.9, 0.8), (5.0, 0.8)];

/// a building as it looks from one side: for each place of a grid across the view the first face there, how far, does one see its back, whose material
fn ansicht(netze: &Netze, d: V, mitte: V, halb: f32) -> Vec<(f32, bool, crate::bild_land::Stoff, V)> {
    let quer = einheit([-d[2], 0.0, d[0]]);
    let hoch = kreuz(quer, d);
    let n = (2.0 * halb / JE) as i32 + 1;
    let mut bild = alloc::vec![(f32::MAX, false, crate::bild_land::Stoff(0, 0), [0.0; 3]); (n * n) as usize];
    for (stoff, m) in netze {
        for t in m.3.chunks_exact(3) {
            let hinten = punkt(m.1[t[0] as usize], d) > 0.0;
            let p = [t[0], t[1], t[2]].map(|i| { let q = minus(m.0[i as usize], mitte); [(punkt(q, quer) + halb) / JE, (punkt(q, hoch) + halb) / JE, punkt(q, d)] });
            let flaeche = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
            if flaeche.abs() < 1e-6 {
                continue;
            }
            let von = |k: usize| (p.iter().map(|p| p[k]).fold(f32::MAX, f32::min).max(0.0) as i32).min(n);
            let bis = |k: usize| (p.iter().map(|p| p[k]).fold(f32::MIN, f32::max).max(-1.0) as i32 + 1).min(n);
            for y in von(1)..bis(1) {
                for x in von(0)..bis(0) {
                    let (a, b) = (x as f32 + 0.5, y as f32 + 0.5);
                    let w = |i: usize, j: usize| ((p[j][0] - p[i][0]) * (b - p[i][1]) - (p[j][1] - p[i][1]) * (a - p[i][0])) / flaeche;
                    let (w0, w1, w2) = (w(1, 2), w(2, 0), w(0, 1));
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let tief = w0 * p[0][2] + w1 * p[1][2] + w2 * p[2][2];
                    let q = &mut bild[(y * n + x) as usize];
                    // (of two faces at one place the one that shows itself)
                    if tief < q.0 - 0.006 || tief < q.0 + 0.006 && q.1 && !hinten {
                        *q = (tief, hinten, *stoff, m.1[t[0] as usize]);
                    }
                }
            }
        }
    }
    bild
}

/// so far a level strip may reach past the last thing it touches (m)
const FREI: f32 = 2.5;

/// level strips (a gutter, a ledge, a board: no wider than two feet) with an end that reaches farther than FREI past everything else: where that end is, how far
fn freie_enden(netze: &Netze, boden: f32) -> Vec<(V, f32)> {
    let weit = |a: V, b: V| { let d = minus(a, b); landstrich::math::sqrt(punkt(d, d)) };
    // ---- the strips: a triangle's long way, how long
    let strich = |p: &[V; 3]| {
        let l = [weit(p[0], p[1]), weit(p[1], p[2]), weit(p[2], p[0])];
        let k = (0..3).max_by(|a, b| l[*a].total_cmp(&l[*b])).unwrap_or(0);
        let kurz = l[0].min(l[1]).min(l[2]);
        (kurz < 0.6 && l[k] > 4.0 * kurz).then(|| (p[k], einheit(minus(p[(k + 1) % 3], p[k])), l[k]))
    };
    let dreiecke = || netze.iter().flat_map(|(_, m)| m.3.chunks_exact(3).map(|t| [t[0], t[1], t[2]].map(|i| m.0[i as usize])));
    let mut achsen: Vec<(V, V)> = Vec::new();
    for p in dreiecke() {
        let Some((o, r, l)) = strich(&p) else { continue };
        if l < FREI || r[1].abs() > 0.2 || o[1] < boden + 2.0 {
            continue;
        }
        let neben = |a: &(V, V)| { let d = minus(o, a.0); let u = punkt(d, a.1); punkt(r, a.1).abs() > 0.995 && weit(d, a.1.map(|v| v * u)) < 0.2 };
        if !achsen.iter().any(neben) {
            achsen.push((o, r));
        }
    }
    // ---- along each: what of it is there, where something else is by it
    let mut eigen: Vec<Vec<P>> = alloc::vec![Vec::new(); achsen.len()];
    let mut fremd: Vec<Vec<P>> = alloc::vec![Vec::new(); achsen.len()];
    type P = [f32; 2];
    const NAH: f32 = 0.4;
    // (first the strips themselves: where the others matter is known then)
    let mut um: Vec<(V, V)> = alloc::vec![([f32::MIN; 3], [f32::MAX; 3]); achsen.len()];
    for (p, runde) in dreiecke().map(|p| (p, 0)).chain(dreiecke().map(|p| (p, 1))) {
        let selbst = strich(&p);
        if runde == 0 && selbst.is_none() {
            continue;
        }
        if runde == 1 && um.first().is_some_and(|u| u.0[0] == f32::MIN) {
            for (k, (o, r)) in achsen.iter().enumerate() {
                let (a, b) = eigen[k].iter().fold((0.0f32, 0.0f32), |q, e| (q.0.min(e[0]), q.1.max(e[1])));
                um[k] = ([0, 1, 2].map(|c| o[c] + (r[c] * a).min(r[c] * b) - 2.0 * NAH), [0, 1, 2].map(|c| o[c] + (r[c] * a).max(r[c] * b) + 2.0 * NAH));
            }
        }
        for (k, (o, r)) in achsen.iter().enumerate() {
            if (0..3).any(|c| p.iter().all(|p| p[c] < um[k].0[c]) || p.iter().all(|p| p[c] > um[k].1[c])) {
                continue;
            }
            let quer = einheit([-r[2], 0.0, r[0]]);
            let hoch = kreuz(quer, *r);
            let q = p.map(|p| { let d = minus(p, *o); [punkt(d, *r), punkt(d, quer), punkt(d, hoch)] });
            if (1..3).any(|c| q.iter().all(|q| q[c] > NAH) || q.iter().all(|q| q[c] < -NAH)) {
                continue;
            }
            // (what runs along with it carries it no more than it does itself)
            let mit = selbst.is_some_and(|s| s.2 > 0.6 && punkt(s.1, *r).abs() > 0.98);
            if mit || runde == 0 {
                if mit && runde == 0 && q.iter().all(|q| q[1].abs() < 0.25 && q[2].abs() < 0.25) {
                    eigen[k].push([q[0][0].min(q[1][0]).min(q[2][0]), q[0][0].max(q[1][0]).max(q[2][0])]);
                }
                continue;
            }
            let mut v: Vec<V> = q.to_vec();
            for (c, s) in [(1, 1.0f32), (1, -1.0), (2, 1.0), (2, -1.0)] {
                let mut neu: Vec<V> = Vec::with_capacity(v.len() + 1);
                for i in 0..v.len() {
                    let (a, b) = (v[i], v[(i + 1) % v.len()]);
                    let (da, db) = (NAH - s * a[c], NAH - s * b[c]);
                    if da >= 0.0 {
                        neu.push(a);
                    }
                    if (da >= 0.0) != (db >= 0.0) {
                        let t = da / (da - db);
                        neu.push([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t));
                    }
                }
                v = neu;
            }
            if !v.is_empty() {
                fremd[k].push([v.iter().map(|q| q[0]).fold(f32::MAX, f32::min), v.iter().map(|q| q[0]).fold(f32::MIN, f32::max)]);
            }
        }
    }
    let vereint = |mut v: Vec<P>, luecke: f32| {
        v.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
        let mut aus: Vec<P> = Vec::new();
        for e in v {
            match aus.last_mut() {
                Some(z) if e[0] < z[1] + luecke => z[1] = z[1].max(e[1]),
                _ => aus.push(e),
            }
        }
        aus
    };
    let eigen: Vec<Vec<P>> = eigen.into_iter().map(|v| vereint(v, 0.3)).collect();
    let mut fremd: Vec<Vec<P>> = fremd.into_iter().map(|v| vereint(v, 0.0)).collect();
    // ---- strips beside each other hold each other: a parapet's top lies on its side, that on the wall
    let neben: Vec<(usize, usize, f32, f32)> = (0..achsen.len()).flat_map(|k| (0..achsen.len()).map(move |j| (k, j))).filter(|(k, j)| k != j).filter_map(|(k, j)| {
        let (a, b) = (&achsen[k], &achsen[j]);
        let d = minus(b.0, a.0);
        let u = punkt(d, a.1);
        let s = punkt(a.1, b.1);
        (s.abs() > 0.995 && weit(d, a.1.map(|v| v * u)) < 0.6).then_some((k, j, u, s.signum()))
    }).collect();
    for _ in 0..3 {
        for (k, j, u, s) in &neben {
            let mut dazu: Vec<P> = Vec::new();
            for f in &fremd[*j] {
                for e in &eigen[*j] {
                    let (lo, hi) = (f[0].max(e[0]), f[1].min(e[1]));
                    if hi > lo {
                        let (a, b) = (u + s * lo, u + s * hi);
                        dazu.push([a.min(b), a.max(b)]);
                    }
                }
            }
            dazu.append(&mut fremd[*k]);
            fremd[*k] = vereint(dazu, 0.0);
        }
    }
    let mut aus: Vec<(V, f32)> = Vec::new();
    for (k, (o, r)) in achsen.iter().enumerate() {
        for z in eigen[k].iter().filter(|z| z[1] - z[0] > FREI) {
            let an = |u: f32| [0, 1, 2].map(|c| o[c] + r[c] * u);
            // (the hand's breadth at its end touches the end's own cap)
            let bei = fremd[k].iter().filter(|f| f[1] > z[0] && f[0] < z[1] && f[1] - f[0] > 0.0);
            let (lo, hi) = bei.fold((f32::MAX, f32::MIN), |a, f| (a.0.min(f[0]), a.1.max(f[1])));
            for (ende, frei) in [(z[0], lo.min(z[1]) - z[0]), (z[1], z[1] - hi.max(z[0]))] {
                let p = an(ende);
                if frei > FREI && !aus.iter().any(|q| weit(q.0, p) < 0.8) {
                    aus.push((p, frei));
                }
            }
        }
    }
    aus
}

pub fn run(c: &mut Ctx, land: Land) -> Result<(), String> {
    let l = land.0;
    let t0 = plat::time_us();
    let ort = gefechtsstadt(land).ok_or("keine Stadt")?;
    let zahl = crate::arg("--schaden").and_then(|v| v.parse().ok()).unwrap_or(20_000);
    let v = crate::app::mit_werk(&|_, _| {}, |w| vorkampf(land, w, ort, zahl));
    let w = Welt::neu(l);
    let karte = v.z.bild().1;
    *w.schaden.lock() = karte.clone();
    // ---- some of each kind of building, the rest of the town's by lot
    let mut alle: Vec<HausNr> = karte.iter().filter(|s| haeuser::kaputt::zaehlt(s.1, false)).map(|s| *s.0).collect();
    alle.sort_unstable_by_key(|h| (wuerfel(h.1, 11) * 1e6) as u32);
    let mut je: alloc::collections::BTreeMap<u8, u32> = Default::default();
    let mut haeuser: Vec<HausNr> = alle.iter().copied().filter(|h| { let n = je.entry(l.orte[h.0 as usize].bestand.haeuser[h.1 as usize].art as u8).or_insert(0); *n += 1; *n <= 4 }).collect();
    let soll = if c.quick { 40 } else { 160 };
    for h in &alle {
        if haeuser.len() < soll && !haeuser.contains(h) {
            haeuser.push(*h);
        }
    }
    if let Some(v) = crate::arg("--nur") {
        haeuser = v.split(',').filter_map(|a| a.split_once('/').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).filter(|n| karte.contains_key(n)).collect();
    }
    // (a building: of each stage pieces in the air, sight lines that met it, that met a back about which there are only backs; corners; all that met a back)
    type Zeile = (HausNr, [[u32; 7]; 5], f64, [usize; 2]);
    let ergebnis: rt::sync::SpinLock<Vec<Zeile>> = rt::sync::SpinLock::new(Vec::new());
    let hinweise: rt::sync::SpinLock<Vec<(HausNr, String)>> = rt::sync::SpinLock::new(Vec::new());
    let _ = plat::parallel_for(haeuser.len(), &|n, _| {
        let nr = haeuser[n];
        let (o, haus) = (nr.0 as usize, nr.1 as usize);
        let s = &karte[&nr];
        let ort = &l.orte[o];
        let h = &ort.bestand.haeuser[haus];
        let um = [(ort.x + h.x) as f64, (ort.z + h.z) as f64];
        let boden = truemmer::null(&w, um, o, haus)[1];
        let teile = ort.bestand.teile(h);
        let hoch = teile.iter().map(|t| t.first()).fold(0.0f32, f32::max);
        let mut q = [[0u32; 7]; 5];
        let (mut us, mut anders) = (0, 0usize);
        let mut ms = 0.0;
        for (i, q) in q.iter_mut().enumerate() {
            let mut p = Bauplatz::sparsam(um, zellen::KLEIN[usize::from(i > 1)]);
            let mut ganz = Bauplatz::sparsam(um, zellen::KLEIN[usize::from(i > 1)]);
            let t = plat::time_us();
            match i {
                0 | 1 => { truemmer::haus(&w, &mut p, &schnitt::geerdet(Werk::mit(land, nr, Some(s))), Lage::von(land, nr, s, i == 0)); }
                _ => truemmer::weit(&w, &mut p, nr, s, [Stufe::Mittel, Stufe::Weit, Stufe::Fern][i - 2]),
            }
            if i == 1 {
                ms = (plat::time_us() - t) as f64 / 1e3;
            }
            haeuser::haus(&w, &mut ganz, o, haus, [Stufe::Nah, Stufe::Nah, Stufe::Mittel, Stufe::Weit, Stufe::Fern][i]);
            // ---- (what was made that way: a sign beside its wall)
            let da = schwebend(&ganz.teile, boden, LUECKE[i]);
            let luft: Vec<_> = schwebend(&p.teile, boden, LUECKE[i]).into_iter().filter(|k| !da.iter().any(|v| (0..3).all(|c| k.0[c] > v.0[c] - 0.02 && k.1[c] < v.1[c] + 0.02))).collect();
            q[0] = luft.len() as u32;
            if !luft.is_empty() {
                let v = luft.iter().take(4).map(|k| format!("[{:.1} m hoch, {:.2} x {:.2} x {:.2}, {:?} {:.3},{:.3}]", k.0[1] - boden, k.1[0] - k.0[0], k.1[1] - k.0[1], k.1[2] - k.0[2], (k.2 .0, k.2 .1), k.3[0], k.3[1])).collect::<Vec<_>>().join(" ");
                hinweise.lock().push((nr, format!("{:?} {}/{}, {}: {} in der Luft {v}", h.art, nr.0, nr.1, STUFEN[i], luft.len())));
                if crate::flag("--spur") {
                    for k in &luft {
                        let drin = |p: [f32; 3]| (0..3).all(|c| p[c] > k.0[c] - 0.01 && p[c] < k.1[c] + 0.01);
                        for (stoff, m) in &p.teile {
                            for t in m.3.chunks_exact(3).map(|t| [t[0], t[1], t[2]].map(|i| m.0[i as usize])).filter(|t| t.iter().any(|p| drin(*p))) {
                                hinweise.lock().push((nr, format!("  {}: {:?} {t:.3?}", STUFEN[i], (stoff.0, stoff.1))));
                            }
                        }
                    }
                }
            }
            // ---- what reaches out by itself (not a crane's arm, a sign's: those do in the whole building)
            let da = freie_enden(&ganz.teile, boden);
            // (a platform's roof lies on posts under its middle: its rafters reach out half its breadth)
            let weit = if h.art == landstrich::typen::Hausart::Bahnsteigdach { 0.5 * teile[0].breit.min(teile[0].tief) + 0.2 } else { 0.0 };
            let frei: Vec<(V, f32)> = freie_enden(&p.teile, boden).into_iter().filter(|k| k.1 > weit && !da.iter().any(|v| { let d = minus(v.0, k.0); punkt(d, d) < 1.0 })).collect();
            q[6] = frei.len() as u32;
            if crate::flag("--enden") {
                for (f, _) in &frei {
                    for (stoff, m) in &p.teile {
                        for t in m.3.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).filter(|t| t.iter().any(|i| { let d = minus(m.0[*i as usize], *f); punkt(d, d) < 0.5 })) {
                            hinweise.lock().push((nr, format!("  {}: Ende {:?} {:.3?} {:.3?}", STUFEN[i], (stoff.0, stoff.1), t.map(|i| m.0[i as usize]), m.2[t[0] as usize])));
                        }
                    }
                }
            }
            if !frei.is_empty() {
                hinweise.lock().push((nr, format!("{:?} {}/{}, {}: {} freie Enden, {}", h.art, nr.0, nr.1, STUFEN[i], frei.len(), frei.iter().take(4).map(|f| format!("[{:.1} m weit bei {:.1} {:.1} {:.1}]", f.1, f.0[0], f.0[1] - boden, f.0[2])).collect::<Vec<_>>().join(" "))));
            }
            // ---- sight lines from round about, some from above
            let r = teile.iter().map(|t| landstrich::math::sqrt((t.x - h.x) * (t.x - h.x) + (t.z - h.z) * (t.z - h.z)) + 0.5 * landstrich::math::sqrt(t.breit * t.breit + t.tief * t.tief)).fold(0.0f32, f32::max);
            let (mitte, halb) = ([0.0, boden + 0.5 * hoch, 0.0], landstrich::math::sqrt(r * r + 0.25 * hoch * hoch) + 1.0);
            let n = (2.0 * halb / JE) as i32 + 1;
            for (gier, neigung) in BLICKE {
                let ((sn, cs), (sa, ca)) = (landstrich::math::sin_cos(gier + 0.7 * wuerfel(nr.1, 77)), landstrich::math::sin_cos(neigung));
                let d = [cs * ca, -sa, sn * ca];
                let quer = einheit([-d[2], 0.0, d[0]]);
                let auf = kreuz(quer, d);
                let bild = ansicht(&p.teile, d, mitte, halb);
                // (a place of three quarters of a metre: a hole one sees.  A ledge's open side is a hand wide)
                let gross = |k: usize| (-1..=1).all(|b: i32| (-1..=1).all(|a: i32| { let (x, y) = (k as i32 % n + a, k as i32 / n + b); (0..n).contains(&x) && (0..n).contains(&y) && { let q = &bild[(y * n + x) as usize]; q.0 < f32::MAX && q.1 } }));
                for (k, (tief, hinten, stoff, n0)) in bild.iter().copied().enumerate().filter(|k| k.1.0 < f32::MAX) {
                    let (a, b) = ((k as i32 % n) as f32 * JE + 0.5 * JE - halb, (k as i32 / n) as f32 * JE + 0.5 * JE - halb);
                    let o = [0, 1, 2].map(|k| mitte[k] + quer[k] * a + auf[k] * b + d[k] * tief);
                    if o[1] < boden + 0.4 {
                        continue;
                    }
                    q[1] += 1;
                    if !hinten {
                        continue;
                    }
                    // (from where no other building stands in the way: its wall beside a neighbour is not in the picture)
                    let frei = (0..60).all(|m| { let (x, z) = (ort.x + h.x + o[0] - d[0] * m as f32 * 0.5, ort.z + h.z + o[2] - d[2] * m as f32 * 0.5); ort.haeuser_bei(x, z).iter().all(|q| *q as usize == haus || !ort.bestand.teile(&ort.bestand.haeuser[*q as usize]).iter().any(|t| { let (u, v) = t.innen(x - ort.x, z - ort.z); u.abs() < 0.5 * t.breit && v.abs() < 0.5 * t.tief })) });
                    if frei {
                        q[4] += 1;
                        if !gross(k) {
                            continue;
                        }
                        q[2] += 1;
                        if crate::flag("--spur") {
                            hinweise.lock().push((nr, format!("{:?} {}/{}, {}: Rückseite bei {:.1} {:.1} {:.1}, {:?} {:.1?}", h.art, nr.0, nr.1, STUFEN[i], o[0], o[1] - boden, o[2], (stoff.0, stoff.1), einheit(n0))));
                        }
                    }
                }
            }
            // ---- as it goes to the card: corners that say the same are one, no triangle is another one
            q[3] = p.teile.iter().map(|m| m.1.0.len()).sum::<usize>() as u32;
            for (_, m) in &mut p.teile {
                let alles = |m: &crate::bild_weite::Netz| m.3.iter().map(|i| { let i = *i as usize; [m.0[i][0], m.0[i][1], m.0[i][2], m.1[i][0], m.1[i][1], m.1[i][2], m.2[i][0], m.2[i][1]] }).collect::<Vec<_>>();
                let vorher = alles(m);
                let t = plat::time_us();
                zellen::schweissen(m);
                us += plat::time_us() - t;
                anders += usize::from(alles(m) != vorher);
            }
            q[5] = p.teile.iter().map(|m| m.1.0.len()).sum::<usize>() as u32;
        }
        ergebnis.lock().push((nr, q, ms, [us as usize, anders]));
    });
    let mut v = core::mem::take(&mut *ergebnis.lock());
    v.sort_unstable_by_key(|z| z.0);
    let mut h = core::mem::take(&mut *hinweise.lock());
    h.sort_unstable();
    for (_, t) in h.iter().take(if ["--alles", "--spur", "--enden"].iter().any(|f| crate::flag(f)) { 4000 } else { 12 }) {
        c.note(t);
    }
    let kl = |k: Klasse| alle.iter().filter(|h| karte[h].klasse == k).count();
    c.note(&format!("{} nach {zahl} Einschlägen: {} beschädigte Häuser ({} mit Löchern, {} ohne Dach, {} ausgebrannt, {} Stümpfe), davon {} angesehen, {:.1} s", l.orte[ort].name, alle.len(), kl(Klasse::Loecher), kl(Klasse::DachWeg), kl(Klasse::Ausgebrannt), kl(Klasse::Stumpf), v.len(), (plat::time_us() - t0) as f64 / 1e6));
    c.check(v.len() * 2 > soll || crate::arg("--nur").is_some(), || format!("nur {} Häuser", v.len()));
    let (us, anders) = v.iter().fold((0, 0), |a, z| (a.0 + z.3[0], a.1 + z.3[1]));
    c.note(&format!("gleiche Ecken zusammengelegt: {:.2} ms je Haus in allen fünf Stufen", us as f64 / 1e3 / v.len().max(1) as f64));
    c.check(anders == 0, || format!("{anders} Netze haben danach andere Dreiecke"));
    for (i, stufe) in STUFEN.iter().enumerate() {
        let s = |k: usize| v.iter().map(|z| z.1[i][k]).sum::<u32>();
        let wer = |k: usize| { let mut w: Vec<_> = v.iter().filter(|z| z.1[i][k] > 0).map(|z| (z.1[i][k], z.0)).collect(); w.sort_unstable_by(|a, b| b.cmp(a)); w.iter().take(6).map(|w| { let o = &l.orte[w.1.0 as usize]; let h = &o.bestand.haeuser[w.1.1 as usize]; format!("{:?} {}/{} bei {:.0}, {:.0} ({})", h.art, w.1.0, w.1.1, o.x + h.x, o.z + h.z, w.0) }).collect::<Vec<_>>().join(", ") };
        let n = v.len().max(1) as u32;
        c.note(&format!("{stufe}: {} Stücke in der Luft an {} Häusern, {} freie Enden an {}, {} von {} Blicken treffen eine Rückseite, {} davon auf 75 cm im Geviert, im Mittel {} Punkte, auf der Karte {}{}", s(0), v.iter().filter(|z| z.1[i][0] > 0).count(), s(6), v.iter().filter(|z| z.1[i][6] > 0).count(), s(4), s(1), s(2), s(3) / n, s(5) / n, if i == 1 { format!(", {:.1} ms je Netz", v.iter().map(|z| z.2).sum::<f64>() / n as f64) } else { String::new() }));
        c.check(s(0) * 50 <= n, || format!("{stufe}: {} Stücke hängen in der Luft: {}", s(0), wer(0)));
        // (beyond 155 m its holes come in steps of a metre and more)
        c.check(s(6) * if i < 2 { 50 } else { 25 } <= n, || format!("{stufe}: {} Leisten ragen mehr als {FREI} m ins Leere: {}", s(6), wer(6)));
        c.check(s(1) > n * 200 && s(2) * 200 <= s(1), || format!("{stufe}: {} von {} Blicken gehen durch eine Wand, die man nur von der anderen Seite sieht: {}", s(2), s(1), wer(2)));
    }
    let _ = Arc::strong_count(&karte);
    Ok(())
}
