// t_land_wand -- (the region) game2 --test landstrich --teil bauten: does a building have a wall wherever one sees one.  A wall that a neighbour hides is not
// drawn; it must not be missing where the neighbour is lower, less deep, a ruin, a building site, or not there.
//
//   waende    from just inside each wall outwards into five directions, through the faces of all buildings around up to the first it meets: a ray that comes into
//             the open before that is one along which somebody out there looks into the building

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use landstrich::aufbau::fassade;
use landstrich::typen::{merkmal, Haus, Hausart, Trakt};

use crate::bild_land::haeuser::{self, form::{Bauplatz, Rahmen}, Stufe};
use crate::bild_land::Welt;
use crate::Ctx;

type V = [f32; 3];

/// how far a ray is followed (m)
const WEIT: f32 = 90.0;

/// a face: its corners, where it looks
struct Dreieck {
    p: [V; 3],
    n: V,
}

fn minus(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn kreuz(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn punkt(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// how far along a ray a face lies
fn trifft(o: V, d: V, t: &Dreieck) -> Option<f32> {
    let (a, b) = (minus(t.p[1], t.p[0]), minus(t.p[2], t.p[0]));
    let h = kreuz(d, b);
    let det = punkt(a, h);
    if det.abs() < 1e-9 {
        return None;
    }
    let s = minus(o, t.p[0]);
    let u = punkt(s, h) / det;
    let q = kreuz(s, a);
    let v = punkt(d, q) / det;
    let w = punkt(b, q) / det;
    (u > -1e-4 && v > -1e-4 && u + v < 1.0002 && w > 0.0).then_some(w)
}

/// the kinds whose walls stand elsewhere than on their plan's edge, or that are open
fn eigen(h: &Haus, i: usize) -> bool {
    use Hausart as H;
    matches!(h.art, H::Kirche | H::Kapelle | H::Kuehlturm | H::Schlot | H::Gasometer | H::Foerderturm | H::Kran | H::Windrad | H::Windmuehle | H::Sendemast | H::Aussichtsturm | H::Tank | H::Silo | H::Biogas
        | H::Gewaechshaus | H::Bahnsteigdach | H::Stadion | H::Parkhaus | H::Burg | H::Mauerturm | H::Stadttor | H::Wasserturm | H::Ruine) || h.art == H::Kloster && i == 0 || h.art == H::Wassermuehle && i > 1
}

/// is a place within a closed wing, up to its roof (a centimetre and a half over its edge)
fn innen(t: &Trakt, null: &f32, p: V) -> bool {
    let (u, v) = t.innen(p[0], p[2]);
    let (a, b) = (0.5 * t.breit, 0.5 * t.tief);
    if u.abs() > a + 0.015 || v.abs() > b + 0.015 {
        return false;
    }
    use landstrich::typen::Dachform as D;
    let voll = !matches!(t.dach, D::Sattel | D::Walm | D::Krueppelwalm | D::Pult | D::Zelt | D::Flach | D::Ohne);
    let hoch = if voll { t.first() } else { landstrich::kirchenbau::dach_ueber(t, (p[0], p[2])).unwrap_or(0.0) };
    // (a flat roof's edge stands over its eaves, slates lie on their rafters)
    p[1] < null + hoch + if t.dachhoch < 0.6 { 0.75 } else { 0.50 }
}

/// a wing with four walls of its own, as they were built
fn ganz(h: &Haus, t: &Trakt, i: usize) -> bool {
    t.ab < 0.05 && !t.hat(merkmal::RUND) && !t.hat(merkmal::ZERSTOERT) && !landstrich::ruinen::steht_offen(h.art, t) && landstrich::rohbau::Stand::von(h.art, t).is_none() && !eigen(h, i)
}

pub fn waende(c: &mut Ctx, w: &Welt) {
    let l = w.l;
    // (walls, places on them, those hidden by a neighbour, those where one looks in; which)
    let zahlen = rt::sync::SpinLock::new(([0usize; 4], BTreeMap::<String, (usize, String)>::new()));
    let _ = plat::parallel_for(l.orte.len(), &|o, _| {
        let ort = &l.orte[o];
        let b = &ort.bestand;
        // (each building's faces in the place's own frame)
        let netze: Vec<Vec<Dreieck>> = (0..b.haeuser.len()).map(|nr| {
            let h = &b.haeuser[nr];
            let mut bp = Bauplatz::sparsam([(ort.x + h.x) as f64, (ort.z + h.z) as f64], haeuser::zellen::KLEIN[1]);
            haeuser::haus(w, &mut bp, o, nr, Stufe::Mittel);
            bp.teile.iter().flat_map(|(_, m)| m.3.chunks_exact(3).map(|d| Dreieck { p: [d[0], d[1], d[2]].map(|i| { let p = m.0[i as usize]; [p[0] + h.x, p[1], p[2] + h.z] }), n: m.1[d[0] as usize] })).collect()
        }).collect();
        let (mut zahl, mut wo) = ([0usize; 4], BTreeMap::<String, (usize, String)>::new());
        for (nr, h) in b.haeuser.iter().enumerate() {
            let null = w.ortsbild[o].null[nr][0];
            for (i, t) in b.teile(h).iter().enumerate().filter(|t| ganz(h, t.1, t.0)) {
                let hoch = t.geschosse as f32 * t.hoch.max(1.8);
                for n in 0..4 {
                    let s = Rahmen::von(t, (0.0, 0.0)).seite(n);
                    zahl[0] += 1;
                    let je = ((2.0 * s.a / 1.4) as usize).clamp(2, 24);
                    let mut offen: Option<[f32; 2]> = None;
                    let mut strahl = String::new();
                    // (its gable too)
                    let giebel = haeuser::dach::hat_giebel(t, n) && matches!(t.dach, landstrich::typen::Dachform::Sattel | landstrich::typen::Dachform::Krueppelwalm) && t.dachhoch > 1.0;
                    for q in 0..=je {
                        let x = (2.0 * q as f32 / je as f32 - 1.0) * (s.a - 0.06);
                        for y in [0.35f32, 0.5 * hoch, hoch - 0.6, hoch - 0.05, hoch + 0.3 * t.dachhoch] {
                            if y > hoch && (!giebel || x.abs() > 0.6 * s.a) {
                                continue;
                            }
                            zahl[1] += 1;
                            let von = s.p(x, null + y, -0.05);
                            let hinaus = s.d(0.0, 0.0, 1.0);
                            // (its own wall: nearly always)
                            let erster = |netz: &[Dreieck], d: V, bis: f32| netz.iter().filter_map(|t| trifft(von, d, t).map(|w| (w, punkt(t.n, d) > 0.0))).filter(|h| h.0 < bis).min_by(|a, b| a.0.total_cmp(&b.0));
                            if erster(&netze[nr], hinaus, 0.7).is_some_and(|h| h.1) {
                                continue;
                            }
                            zahl[2] += 1;
                            // (the houses along a way of the rays: near by, and once more all along where one seems to come into the open)
                            let nahe = |orte: &mut dyn Iterator<Item = [f32; 2]>| -> Vec<u32> {
                                let mut um: Vec<u32> = orte.flat_map(|q| { let p = s.p(q[0], 0.0, q[1]); ort.haeuser_bei(ort.x + p[0], ort.z + p[2]) }).copied().collect();
                                um.push(nr as u32);
                                um.sort_unstable();
                                um.dedup();
                                um
                            };
                            // (hin: so far aside and up from the place itself)
                            let gehen = |um: &[u32], r: (f32, f32), hin: [f32; 2]| -> Option<(f32, f32, (u32, usize))> {
                                let von = s.p(x + hin[0], null + y + hin[1], -0.05);
                                let erster = |netz: &[Dreieck], d: V, bis: f32| netz.iter().filter_map(|t| trifft(von, d, t).map(|w| (w, punkt(t.n, d) > 0.0))).filter(|h| h.0 < bis).min_by(|a, b| a.0.total_cmp(&b.0));
                                let d = s.d(r.0, r.1, 1.0);
                                let teile: Vec<(f32, &Trakt, u32, usize)> = um.iter().flat_map(|k| { let q = &b.haeuser[*k as usize]; b.teile(q).iter().enumerate().filter(|t| haeuser::geschlossen(q, t.1)).map(move |(j, t)| (w.ortsbild[o].null[*k as usize][0], t, *k, j)) }).collect();
                                let bis = um.iter().filter_map(|k| erster(&netze[*k as usize], d, WEIT)).map(|e| e.0).fold(WEIT, f32::min);
                                // (in the open before it meets anything: from there one looks in.  Within a building nobody stands, nor in the hand between a
                                // roof as it is reckoned and its tiles, or under its eaves)
                                let mut zuletzt = (0, 0);
                                let ende = bis.min(WEIT - 6.0) - if r.1 > 0.0 || y > hoch { 0.70 } else { 0.25 };
                                (1..(bis / 0.04) as usize).map(|i| 0.05 + 0.04 * i as f32).take_while(|q| *q < ende).find(|q| {
                                    let p = [von[0] + d[0] * q, von[1] + d[1] * q, von[2] + d[2] * q];
                                    match teile.iter().find(|(null, t, ..)| innen(t, null, p)) {
                                        Some(t) => { zuletzt = (t.2, t.3); false }
                                        // (on a slope a ray can run into the ground: nobody stands there either)
                                        None => p[1] > game2_core::land_boden::fest(game2_core::flugplatz::Land(l), (ort.x + p[0]) as f64, (ort.z + p[2]) as f64) as f32,
                                    }
                                }).map(|q| (q, bis, zuletzt))
                            };
                            let um = nahe(&mut [0.3f32, 5.0, 12.0, 22.0].into_iter().map(|v| [x, v]));
                            for r in [(0.0f32, 0.0f32), (0.9, 0.0), (-0.9, 0.0), (0.0, 0.7), (0.5, 0.35)] {
                                if offen.is_some() || gehen(&um, r, [0.0; 2]).is_none() {
                                    continue;
                                }
                                let um = nahe(&mut (0..=(WEIT / 4.0) as usize).flat_map(|i| [-5.0f32, 0.0, 5.0].map(|q| { let v = 4.0 * i as f32; [x + r.0 * v + q, v + 0.3] })));
                                // (a hole is still there a finger's breadth aside: what is not is the seam between two faces)
                                let innen = if x > 0.0 { -0.02 } else { 0.02 };
                                if let Some((q, bis, zuletzt)) = gehen(&um, r, [0.0; 2]).filter(|_| gehen(&um, r, [innen, -0.013]).is_some()) {
                                    offen = Some([x, y]);
                                    strahl = format!("Strahl {:.1}/{:.1} steht nach {q:.2} m im Freien und trifft nach {bis:.2} m, zuletzt in Haus {} Trakt {}", r.0, r.1, zuletzt.0, zuletzt.1);
                                    if crate::flag("--liste") {
                                        let zeig = |k: usize, null: f32| { let q = &b.haeuser[k]; b.teile(q).iter().map(|t| format!("[{:?} bei {:.1}, {:.1} hin {:.2}, {:.2}: {:.2}x{:.2}, ab {:.2}, {}x{:.2}, {:?} {:.2} laengs {}, m{:x}]", q.art, ort.x + t.x, ort.z + t.z, t.hin.0, t.hin.1, t.breit, t.tief, w.ortsbild[o].null[k][0] - null, t.geschosse, t.hoch, t.dach, t.dachhoch, t.laengs, t.merkmale)).collect::<Vec<_>>().join(" ") };
                                        strahl += &format!("; {} | {}", zeig(nr, null), zeig(zuletzt.0 as usize, null));
                                        // (what stands where the ray comes out)
                                        let d = s.d(r.0, r.1, 1.0);
                                        let p = [von[0] + d[0] * q, von[1] + d[1] * q, von[2] + d[2] * q];
                                        for k in &um {
                                            for (j, t) in b.teile(&b.haeuser[*k as usize]).iter().enumerate() {
                                                let (u, v) = t.innen(p[0], p[2]);
                                                let (u, v) = (u.abs() - 0.5 * t.breit, v.abs() - 0.5 * t.tief);
                                                if u < 0.6 && v < 0.6 {
                                                    strahl += &format!(" ## Haus {k} Trakt {j} {:?} zu {}, {u:.2}, {v:.2} im Rand, Traufe {:.2} First {:.2} über dem Strahl", t.dach, haeuser::geschlossen(&b.haeuser[*k as usize], t), w.ortsbild[o].null[*k as usize][0] + t.traufe() - p[1], w.ortsbild[o].null[*k as usize][0] + t.first() - p[1]);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if let Some([x, y]) = offen {
                        zahl[3] += 1;
                        // (what stands there)
                        let p = s.p(x, 0.0, 0.3);
                        let da = ort.haeuser_bei(ort.x + p[0], ort.z + p[2]).iter().flat_map(|k| { let q = &b.haeuser[*k as usize]; b.teile(q).iter().enumerate().map(move |(j, t)| (*k as usize, q, j, t)) }).find(|q| { let (u, v) = q.3.innen(p[0], p[2]); !(q.0 == nr && q.2 == i) && u.abs() < 0.5 * q.3.breit + 0.04 && v.abs() < 0.5 * q.3.tief + 0.04 });
                        let was = match da {
                            None => "niemand",
                            Some((_, q, _, t)) if t.hat(merkmal::ZERSTOERT) || landstrich::ruinen::steht_offen(q.art, t) => "eine Ruine",
                            Some((_, q, _, t)) if landstrich::rohbau::Stand::von(q.art, t).is_some() => "eine Baustelle",
                            Some((_, _, _, t)) if t.ab > 0.05 => "ein Trakt darüber",
                            Some((k, ..)) if k == nr => "ein eigener Trakt",
                            _ => "ein Nachbar",
                        };
                        let e = wo.entry(format!("{:?}, daneben {was}", h.art)).or_insert((0, String::new()));
                        e.0 += 1;
                        if e.1.is_empty() {
                            e.1 = format!("Haus {nr} bei {:.1}, {:.1}, Trakt {i}, Wand {n} (halb {:.1} m, {hoch:.1} m hoch) bei {x:.1}, {y:.1}, {strahl}", ort.x + t.x, ort.z + t.z, s.a);
                        }
                    }
                }
            }
        }
        let mut z = zahlen.lock();
        for k in 0..4 {
            z.0[k] += zahl[k];
        }
        for (k, v) in wo {
            let e = z.1.entry(k).or_insert((0, v.1));
            e.0 += v.0;
        }
    });
    let z = zahlen.lock();
    c.note(&format!("{} Hauswände, an {} Stellen angesehen: an {} deckt sie ein Nachbar, bei {} Wänden sieht man ins Haus", z.0[0], z.0[1], z.0[2], z.0[3]));
    let mut v: Vec<_> = z.1.iter().collect();
    v.sort_by_key(|e| core::cmp::Reverse(e.1.0));
    if crate::flag("--liste") {
        for (k, e) in &v {
            crate::out(&format!("  Wand fehlt: {k}: {}, z. B. {}\n", e.0, e.1));
        }
    }
    // (a ray in a few millions slips through where three roofs meet, a hand wide: one wall in a hundred thousand may be such a place, a wall left out by a wrong
    // rule comes a hundred times as often)
    c.check(z.0[3] * 100_000 <= z.0[0], || format!("bei {} von {} Hauswänden sieht man ins Haus: {}", z.0[3], z.0[0], v.iter().take(6).map(|(k, e)| format!("{k}: {} (z. B. {})", e.0, e.1)).collect::<Vec<_>>().join("; ")));
}

/// what shines on the roofs: every face of a building that looks up, near by and farther off, by its material.  None may be smoother than weathered sheet but
/// glass (the renderer's roughness is one number for a material: what is half smooth near by is a mirror from 150 m on), and hardly one as bright as paint
pub fn daecher(c: &mut Ctx, w: &Welt) {
    use haeuser::{farben, stoffe};
    let l = w.l;
    let bild = farben::bild();
    let hell = |uv: [f32; 2]| -> bool {
        let (x, y) = ((uv[0].clamp(0.0, 0.999) * farben::N as f32) as usize, (uv[1].clamp(0.0, 0.999) * farben::N as f32) as usize);
        let q = (y * farben::N + x) * 4;
        bild[q..q + 3].iter().all(|v| *v > 178)
    };
    // (material -> m² near by, in the middle distance; the kinds with bright roofs)
    let summe = rt::sync::SpinLock::new((BTreeMap::<u8, [f64; 2]>::new(), BTreeMap::<String, (f64, String)>::new()));
    let _ = plat::parallel_for(l.orte.len(), &|o, _| {
        let ort = &l.orte[o];
        let (mut je, mut helle) = (BTreeMap::<u8, [f64; 2]>::new(), BTreeMap::<String, (f64, String)>::new());
        for (nr, h) in ort.bestand.haeuser.iter().enumerate().filter(|h| h.0 % 3 == 0 || h.1.r > 14.0) {
            for (k, stufe) in [Stufe::Nah, Stufe::Mittel].into_iter().enumerate() {
                let mut bp = Bauplatz::sparsam([(ort.x + h.x) as f64, (ort.z + h.z) as f64], haeuser::zellen::KLEIN[k]);
                haeuser::haus(w, &mut bp, o, nr, stufe);
                let boden = w.ortsbild[o].null[nr][0] + 1.8;
                for (st, m) in &bp.teile {
                    for d in m.3.chunks_exact(3) {
                        let p = [d[0], d[1], d[2]].map(|i| m.0[i as usize]);
                        let q = kreuz(minus(p[1], p[0]), minus(p[2], p[0]));
                        let f = 0.5 * landstrich::math::sqrt(punkt(q, q));
                        if m.1[d[0] as usize][1] < 0.3 || f < 0.4 || p[0][1] < boden || st.0 != stoffe::GLATT.0 {
                            continue;
                        }
                        je.entry(st.1 as u8).or_default()[k] += f as f64;
                        if k == 1 && f > 6.0 && hell(m.2[d[0] as usize]) {
                            let e = helle.entry(format!("{:?}", h.art)).or_insert((0.0, format!("{:.0}, {:.0}", ort.x + h.x, ort.z + h.z)));
                            e.0 += f as f64;
                        }
                    }
                }
            }
        }
        let mut z = summe.lock();
        for (k, v) in je {
            let e = z.0.entry(k).or_default();
            (e[0], e[1]) = (e[0] + v[0], e[1] + v[1]);
        }
        for (k, v) in helle {
            let e = z.1.entry(k).or_insert((0.0, v.1));
            e.0 += v.0;
        }
    });
    let z = summe.lock();
    let alle = stoffe::stoffe();
    let ganz: f64 = z.0.values().map(|v| v[1]).sum::<f64>().max(1.0);
    let mut glatt = Vec::new();
    let mut zeile = Vec::new();
    for (k, v) in &z.0 {
        let s = &alle[*k as usize];
        zeile.push(format!("{k}: {:.1} % (rau {:.2}, Metall {:.2})", 100.0 * v[1] / ganz, s.rau, s.metall));
        if (s.rau < stoffe::DACH_RAU || s.metall > 0.10) && ![stoffe::GLASDACH, stoffe::TAFEL].iter().any(|t| t.1 as u8 == *k) {
            glatt.push(format!("Stoff {k} (rau {:.2}, Metall {:.2}): {:.0} m²", s.rau, s.metall, v[0].max(v[1])));
        }
    }
    let hell: f64 = z.1.values().map(|v| v.0).sum();
    c.note(&format!("Dachflächen nach Stoff (mittlere Stufe): {}; {:.2} % heller als 0,70", zeile.join(", "), 100.0 * hell / ganz));
    let mut v: Vec<_> = z.1.iter().collect();
    v.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    if crate::flag("--liste") {
        for (k, e) in &v {
            crate::out(&format!("  helles Dach: {k}: {:.0} m², z. B. {}\n", e.0, e.1));
        }
    }
    c.check(glatt.is_empty(), || format!("Dächer, die glänzen: {}", glatt.join("; ")));
    c.check(hell < 0.02 * ganz, || format!("{:.1} % der Dachflächen sind so hell wie Farbe: {}", 100.0 * hell / ganz, v.iter().take(6).map(|(k, e)| format!("{k} {:.0} m² ({})", e.0, e.1)).collect::<Vec<_>>().join("; ")));
}

/// the drives up to gates: none steeper than `STEIL`, no gate in the air or in the ground
pub fn tore(c: &mut Ctx, w: &Welt) {
    let l = w.l;
    let (mut zahl, mut tiefer, mut steil, mut luft, mut am) = (0usize, 0usize, 0usize, 0usize, String::new());
    let (mut hang, mut groesste) = (0usize, 0.0f32);
    let mut blicke: Vec<(f32, String)> = Vec::new();
    for (o, ort) in l.orte.iter().enumerate() {
        for (nr, h) in ort.bestand.haeuser.iter().enumerate() {
            for (i, t) in ort.bestand.teile(h).iter().enumerate().filter(|t| t.1.hat(merkmal::TORE) && !t.1.hat(merkmal::RAMPE) && ganz(h, t.1, t.0)) {
                let [null, tief] = w.ortsbild[o].null[nr];
                let _ = i;
                let s = Rahmen::von(t, (0.0, 0.0)).seite(0);
                let grund = |x: f32, weit: f32| { let p = s.p(x, 0.0, weit); game2_core::land_boden::fest(game2_core::flugplatz::Land(l), (ort.x + p[0]) as f64, (ort.z + p[2]) as f64) as f32 };
                zahl += 1;
                if null - tief < 0.10 {
                    continue;
                }
                hang += usize::from(null - tief > 0.5);
                if grund(0.0, 1.0) < null - 0.35 {
                    let (p, q) = (s.p(4.0, 0.0, 11.0), s.p(0.0, 0.0, 0.0));
                    blicke.push((null - grund(0.0, 1.0), format!("{:?}:{:.1},{:.1},1.8,{:.1},{:.1},1.4", h.art, ort.x + p[0], ort.z + p[2], ort.x + q[0], ort.z + q[2])));
                }
                let (y, lang) = fassade::schwelle(null, &|l| grund(0.0, l));
                tiefer += usize::from(y < null - 0.05);
                groesste = groesste.max(null - y);
                let fall = if lang > 0.0 { (y - grund(0.0, lang)) / lang } else { 0.0 };
                if fall > fassade::STEIL + 0.005 {
                    steil += 1;
                    am = format!("{:.0}, {:.0}", ort.x + t.x, ort.z + t.z);
                }
                luft += usize::from(lang == 0.0 && (y - grund(0.0, 0.1)).abs() > 0.10);
            }
        }
    }
    // (views of the deepest: --blicke)
    if crate::flag("--liste") {
        blicke.sort_by(|a, b| b.0.total_cmp(&a.0));
        // (the deepest; of each kind those about 0.9 m deep)
        let mut wahl: Vec<(f32, String)> = blicke.iter().take(6).cloned().collect();
        blicke.sort_by(|a, b| (a.0 - 0.9).abs().total_cmp(&(b.0 - 0.9).abs()));
        let mut je: BTreeMap<String, usize> = BTreeMap::new();
        for b in &blicke {
            let n = je.entry(b.1.split(':').next().unwrap_or("").into()).or_default();
            *n += 1;
            if *n <= 3 && (b.0 - 0.9).abs() < 0.35 {
                wahl.push(b.clone());
            }
        }
        for (t, b) in &wahl {
            crate::out(&format!("  Tor am Hang, {t:.2} m: {b}\n"));
        }
    }
    c.note(&format!("{zahl} Bauten mit Toren, {hang} davon mit dem Boden über 0,5 m über dem tiefsten Gelände: bei {tiefer} sitzt das Tor tiefer (bis {groesste:.1} m), {steil} Auffahrten steiler als 12 %, {luft} Tore ohne Anschluss"));
    c.check(steil + luft == 0, || format!("{steil} Auffahrten sind steiler als 12 % ({am}), {luft} Tore ohne Anschluss ans Gelände"));
}
