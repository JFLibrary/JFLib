// t_land_haus -- (the region) game2 --test landstrich --teil deckung: what one sees of a place (bild_land/haeuser) is what one touches
// (game2_core land_boden.rs)
//
//   roofs    for some buildings of every kind: from above, twice a metre, the picture's highest point against the body a ray meets there
//   things   each solid thing's model against its body: as long, as broad, as high, the same way round

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::land_boden::{self, Bedarf};
use game2_core::munster::Gelaende;
use game2_core::spiel::Spiel;
use landstrich::typen::{merkmal, Dingart, Hausart};
use physics::{Filter, Vec3};

use crate::bild_land::haeuser::{self, dinge, form::Bauplatz, modelle, Stufe};
use crate::Ctx;

/// buildings of a kind that are looked at; a step (m)
const JE_ART: usize = 6;
const SCHRITT: f64 = 0.5;

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let l = g.land.ok_or("kein Land")?.0;
    // ---- the things
    // (with a throw of 64 a rock is as large as its model)
    for &a in modelle::DINGE.iter() {
        let Some(halb) = land_boden::ding_halb(a, 64) else { continue };
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (_, m) in dinge::modell(a, 0).nah {
            for p in &m.0 {
                for k in 0..3 {
                    (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]));
                }
            }
        }
        let bild = [0.5 * (hi[0] - lo[0]) as f64, 0.5 * hi[1] as f64, 0.5 * (hi[2] - lo[2]) as f64];
        // (a column in a fountain, a figure on its pedestal, an excavator's arm stand out)
        let (hoch, lang) = (matches!(a, Dingart::Denkmal | Dingart::Brunnen | Dingart::Bagger), a == Dingart::Bagger);
        let breit = a == Dingart::Denkmal;
        // (a heap's slopes, a crane's jib, an awning, a drawbar, an island's kerb have no body: only that nothing of the body stands out of the picture)
        let innen = matches!(a, Dingart::Misthaufen | Dingart::Schuettgut | Dingart::Baukran | Dingart::Kiosk | Dingart::Wohnwagen | Dingart::Zapfsaeule | Dingart::Steg);
        let gut = if innen { (0..3).all(|k| halb[k] <= bild[k] + 0.05) } else { (breit || (bild[0] - halb[0]).abs() < 0.35) && (breit || lang || (bild[2] - halb[2]).abs() < 0.35) && (hoch || (bild[1] - halb[1]).abs() < 0.45) };
        c.check(gut, || format!("{a:?}: im Bild {:.2} x {:.2} x {:.2} m, der Körper {:.2} x {:.2} x {:.2} (halbe Maße: quer, hoch, längs)", bild[0], bild[1], bild[2], halb[0], halb[1], halb[2]));
    }
    let ohne: usize = l.orte.iter().map(|o| land_boden::baeume_im_weg(&o.bestand).len()).sum();
    c.note(&format!("{ohne} Bäume der Orte ständen auf Spielplätzen oder in Becken: weder im Bild noch als Körper da"));
    // ---- the buildings
    let w = crate::bild_land::Welt::neu(l);
    if crate::flag("--teile") {
        arten(&w);
        teile(&w);
    }
    kosten(c, &w);
    let mut s = crate::t_land_boden::spiel(g, &[])?;
    let filter = Filter::mask(game2_core::welt::EBENE_WELT);
    let mut da: BTreeMap<Hausart, usize> = BTreeMap::new();
    // (the kind and the roof -> points, those that are wrong, the sum of what they are off, the worst: by how much, where)
    let mut werte: BTreeMap<String, (u32, u32, f64, f64, [f64; 2])> = BTreeMap::new();
    let (mut alle, mut falsch) = (0u32, 0u32);
    for (o, ort) in l.orte.iter().enumerate() {
        for (nr, h) in ort.bestand.haeuser.iter().enumerate() {
            let n = da.entry(h.art).or_default();
            // (some of the first, not neighbours; a winding tower, a crane are lattices, one looks through them from above)
            if *n >= JE_ART || nr % 7 != *n % 7 || matches!(h.art, Hausart::Ruine | Hausart::Foerderturm | Hausart::Kran) {
                continue;
            }
            let m = [(ort.x + h.x) as f64, (ort.z + h.z) as f64];
            if !land_boden::im_land(m[0], m[1], 80.0) || land_boden::auf_karte(m[0], m[1]) {
                continue;
            }
            *n += 1;
            // the picture from above
            let mut bp = Bauplatz::neu(m);
            haeuser::haus(&w, &mut bp, o, nr, Stufe::Mittel);
            let r = h.r as f64 + 1.0;
            let seite = (2.0 * r / SCHRITT) as usize + 1;
            let mut bild = alloc::vec![f32::MIN; seite * seite];
            for (_, netz) in &bp.teile {
                for d in netz.3.chunks_exact(3) {
                    von_oben([netz.0[d[0] as usize], netz.0[d[1] as usize], netz.0[d[2] as usize]], r, seite, &mut bild);
                }
            }
            let Spiel { karte, sim, .. } = &mut s;
            let b = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
            b.tick(sim, &[Bedarf { ort: Vec3::new(m[0], 0.0, m[1]), weg: Vec3::ZERO, weit: r, eng: r }]);
            for k in 0..seite {
                for i in 0..seite {
                    let (x, z) = (i as f64 * SCHRITT - r, k as f64 * SCHRITT - r);
                    let (lx, lz) = (h.x + x as f32, h.z + z as f32);
                    // (well inside one of its wings, no other building over it)
                    let Some(t) = ort.bestand.teile(h).iter().filter(|t| { let (u, v) = t.innen(lx, lz); let (a, b) = (0.5 * t.breit - 0.6, 0.5 * t.tief - 0.6); if t.hat(merkmal::RUND) { a > 0.0 && b > 0.0 && u * u / (a * a) + v * v / (b * b) < 0.9 } else { u.abs() < a && v.abs() < b } }).max_by(|a, b| a.first().total_cmp(&b.first())) else { continue };
                    // (a viewing tower's roof stands out over its platform)
                    if (h.art == Hausart::Aussichtsturm && t.ab > 0.05) || t.hat(merkmal::ZERSTOERT) || t.dach == landstrich::typen::Dachform::Ohne || ort.haeuser_bei(ort.x + lx, ort.z + lz).iter().any(|q| *q as usize != nr) {
                        continue;
                    }
                    let Some((_, q)) = sim.world().ray_cast(Vec3::new(m[0] + x, g.hoehe(m[0], m[1]) + 260.0, m[1] + z), -Vec3::Y, 400.0, &filter) else { continue };
                    let y = bild[k * seite + i] as f64;
                    let d = if y < -1e6 { 99.0 } else { y - q.point.y };
                    let e = werte.entry(format!("{:?}, {:?}{}{}", h.art, t.dach, if t.hat(merkmal::RUND) { ", rund" } else { "" }, if t.ab > 0.05 { ", hoch" } else { "" })).or_insert((0, 0, 0.0, 0.0, [0.0; 2]));
                    e.0 += 1;
                    alle += 1;
                    // (a chimney, a dormer, a parapet stand out of the roof)
                    if d.abs() > 1.0 {
                        e.1 += 1;
                        falsch += 1;
                        e.2 += d;
                    }
                    if d.abs() > e.3.abs() {
                        (e.3, e.4) = (d, [m[0] + x, m[1] + z]);
                    }
                }
            }
        }
    }
    let mut v: Vec<_> = werte.into_iter().collect();
    v.sort_by(|a, b| (b.1.1 as f64 / b.1.0 as f64).total_cmp(&(a.1.1 as f64 / a.1.0 as f64)));
    if crate::flag("--liste") {
        for (n, e) in v.iter().filter(|e| e.1.1 > 0) {
            crate::out(&format!("  {n}: {} von {} Punkten daneben, im Mittel {:.1} m, höchstens {:.1} m bei {:.1}, {:.1}\n", e.1, e.0, e.2 / e.1 as f64, e.3, e.4[0], e.4[1]));
        }
    }
    for (n, e) in v.iter().filter(|e| e.1.0 > 40 && e.1.1 * 5 > e.1.0 * 2) {
        c.check(false, || format!("{n}: {} von {} Punkten daneben (höchstens {:.1} m bei {:.1}, {:.1})", e.1, e.0, e.3, e.4[0], e.4[1]));
    }
    c.check(alle > 20_000 && falsch * 100 < alle * 6, || format!("Dächer: {falsch} von {alle} Punkten sind im Bild mehr als einen Meter höher oder tiefer als der Körper"));
    c.note(&format!("{} Hausarten von oben: {alle} Punkte, {falsch} mehr als einen Meter daneben", da.len()));
    Ok(())
}

/// a triangle seen from above into the grid: at each point the highest
fn von_oben(p: [[f32; 3]; 3], r: f64, seite: usize, bild: &mut [f32]) {
    let q = p.map(|v| [(v[0] as f64 + r) / SCHRITT, (v[2] as f64 + r) / SCHRITT, v[1] as f64]);
    let det = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
    if det.abs() < 1e-9 {
        return;
    }
    let rand = |k: usize| { let (a, b) = (q[0][k].min(q[1][k]).min(q[2][k]), q[0][k].max(q[1][k]).max(q[2][k])); (a.max(0.0) as usize, (b.max(-1.0) + 1.0) as usize) };
    let ((i0, i1), (k0, k1)) = (rand(0), rand(1));
    for k in k0..k1.min(seite) {
        for i in i0..i1.min(seite) {
            let (x, z) = (i as f64 - q[0][0], k as f64 - q[0][1]);
            let u = (x * (q[2][1] - q[0][1]) - z * (q[2][0] - q[0][0])) / det;
            let v = (z * (q[1][0] - q[0][0]) - x * (q[1][1] - q[0][1])) / det;
            if u > -1e-6 && v > -1e-6 && u + v < 1.000001 {
                let y = (q[0][2] + u * (q[1][2] - q[0][2]) + v * (q[2][2] - q[0][2])) as f32;
                let z = &mut bild[k * seite + i];
                *z = z.max(y);
            }
        }
    }
}

/// what the squares with the most buildings cost on one core, in memory (32 bytes a vertex, 2 or 4 an index)
fn kosten(c: &mut Ctx, w: &crate::bild_land::Welt) {
    let mut v: Vec<(usize, i32, i32)> = (0..w.nz).flat_map(|k| (0..w.nx).map(move |i| (i, k))).map(|(i, k)| (w.an(i, k).haeuser.len(), i, k)).filter(|q| q.0 > 0).collect();
    v.sort_unstable_by_key(|q| core::cmp::Reverse(q.0));
    let zahl = v.len();
    // (the densest; one in the middle of the rest)
    let mut wahl: Vec<(usize, i32, i32)> = [0, 1, 2, zahl / 50, zahl / 10, zahl / 2].iter().filter_map(|n| v.get(*n).copied()).collect();
    // (and those with the most storeys' ground: a few large houses may need more than many small ones)
    let stock = |i: i32, k: i32| -> f32 { w.an(i, k).haeuser.iter().map(|&(o, h)| { let b = &w.l.orte[o as usize].bestand; b.teile(&b.haeuser[h as usize]).iter().map(|t| t.breit * t.tief * (t.geschosse as f32 + 1.0)).sum::<f32>() }).sum() };
    let mut hoch: Vec<(f32, usize, i32, i32)> = v.iter().map(|&(n, i, k)| (stock(i, k), n, i, k)).collect();
    hoch.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    wahl.extend(hoch.iter().take(3).map(|q| (q.1, q.2, q.3)));
    for (n, (haeuser, i, k)) in wahl.into_iter().enumerate() {
        // (the second time: the first asks for memory)
        let _ = haeuser::zellen::messen(w, i, k);
        let q = haeuser::zellen::messen(w, i, k);
        let text = |q: (u64, usize, usize)| format!("{:.1} ms, {:.1} MB", q.0 as f64 / 1e3, (q.1 * 32 + q.2 * 2) as f64 / 1e6);
        c.note(&format!("km² mit {haeuser} Häusern: mittlere Stufe {}, ab 980 m {}; teuerste nahe Zelle {}", text(q[0]), text(q[2]), text(q[1])));
        c.check(n > 0 || q[0].0 < 400_000, || format!("das dichteste Quadrat braucht {} ms", q[0].0 / 1000));
        let mb = |q: (u64, usize, usize)| (q.1 * 32 + q.2 * 2) as f64 / 1e6;
        c.check(mb(q[0]) < 14.5 && mb(q[2]) < 10.0, || format!("das Quadrat mit {haeuser} Häusern braucht {:.1} MB nahebei, {:.1} MB dahinter", mb(q[0]), mb(q[2])));
    }
}

/// `--teile`: what the densest square costs in the middle stage: vertices by the kind of building, and how many of each there are; its fences
fn arten(w: &crate::bild_land::Welt) {
    let Some((_, i, k)) = (0..w.nz).flat_map(|k| (0..w.nx).map(move |i| (i, k))).map(|(i, k)| (w.an(i, k).haeuser.len(), i, k)).max() else { return };
    let mut v: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut stadthaeuser = 0usize;
    let mut arten: BTreeMap<(u32, &str, &str, &str), usize> = BTreeMap::new();
    let um = w.ecke(i, k);
    for &(o, h) in &w.an(i, k).haeuser {
        let mut bp = Bauplatz::sparsam(um, haeuser::zellen::KLEIN[1]);
        haeuser::haus(w, &mut bp, o as usize, h as usize, Stufe::Mittel);
        if w.l.orte[o as usize].bestand.haeuser[h as usize].art == Hausart::Stadthaus {
            stadthaeuser += 1;
            for (stoff, m) in &bp.teile {
                // (each vertex by the largest triangle it belongs to: how high, how broad that is)
                let mut groesse = vec![[0.0f32; 2]; m.0.len()];
                for t in m.3.chunks_exact(3) {
                    let q = [t[0], t[1], t[2]].map(|i| m.0[i as usize]);
                    let spanne = |f: &dyn Fn(&[f32; 3]) -> f32| q.iter().map(f).fold(f32::MIN, f32::max) - q.iter().map(f).fold(f32::MAX, f32::min);
                    let (h, b) = (spanne(&|p| p[1]), spanne(&|p| p[0]).max(spanne(&|p| p[2])));
                    for i in t {
                        let g = &mut groesse[*i as usize];
                        if h * b >= g[0] * g[1] { *g = [h, b]; }
                    }
                }
                for (g, n) in groesse.iter().zip(&m.1) {
                    let k = |v: f32| if v < 0.7 { "<0.7" } else if v < 1.8 { "<1.8" } else if v < 4.2 { "<4.2" } else { "groß" };
                    *arten.entry((stoff.0 as u32 * 100 + stoff.1 as u32, k(g[0]), k(g[1]), if n[1] > 0.5 { "auf" } else if n[1] < -0.5 { "ab" } else { "quer" })).or_default() += 1;
                }
            }
        }
        let e = v.entry(format!("{:?}", w.l.orte[o as usize].bestand.haeuser[h as usize].art)).or_default();
        (e.0, e.1) = (e.0 + bp.teile.iter().map(|t| t.1.0.len()).sum::<usize>(), e.1 + 1);
    }
    let mut v: Vec<_> = v.into_iter().collect();
    v.sort_by_key(|x| core::cmp::Reverse(x.1.0));
    for (a, (n, z)) in v.into_iter().take(12) {
        crate::out(&format!("    {a}: {z} Stück, {} Punkte je, {:.2} MB\n", n / z.max(1), n as f64 * 35.0 / 1e6));
    }
    let mut a: Vec<_> = arten.into_iter().collect();
    a.sort_by_key(|x| core::cmp::Reverse(x.1));
    for (a, n) in a.into_iter().take(16) {
        crate::out(&format!("      ein Stadthaus: Stoff {}, hoch {}, breit {}, {}: {:.1} Punkte\n", a.0, a.1, a.2, a.3, n as f64 / stadthaeuser.max(1) as f64));
    }
    crate::out(&format!("    Zäune: {:.2} MB\n", haeuser::zellen::zaeune_kosten(w, i, k) as f64 * 35.0 / 1e6));
}

/// `--teile`: what a town's buildings are made of in each stage: faces of the plain material by their size and where they look (vertices)
fn teile(w: &crate::bild_land::Welt) {
    let Some((o, ort)) = w.l.orte.iter().enumerate().find(|o| o.1.art == landstrich::orte::OrtArt::Grossstadt) else { return };
    for stufe in [Stufe::Fern, Stufe::Mittel, Stufe::Nah] {
        let (mut alle, mut haeuser) = (0usize, 0usize);
        let mut v: BTreeMap<(u32, u32, &str), usize> = BTreeMap::new();
        for nr in (0..ort.bestand.haeuser.len()).step_by(17) {
            let h = &ort.bestand.haeuser[nr];
            let mut bp = Bauplatz::neu([(ort.x + h.x) as f64, (ort.z + h.z) as f64]);
            haeuser::haus(w, &mut bp, o, nr, stufe);
            haeuser += 1;
            for (stoff, m) in &bp.teile {
                alle += m.0.len();
                // (faces: the vertices follow each other, one normal each)
                let mut k = 0;
                while k < m.0.len() {
                    let mut e = k + 1;
                    while e < m.0.len() && e < k + 4 && m.1[e] == m.1[k] {
                        e += 1;
                    }
                    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                    for q in &m.0[k..e] {
                        for a in 0..3 {
                            (lo[a], hi[a]) = (lo[a].min(q[a]), hi[a].max(q[a]));
                        }
                    }
                    let mut d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
                    d.sort_by(|a, b| b.total_cmp(a));
                    let schmal = if d[1] < 0.12 { "bis 12 cm" } else if d[1] < 0.3 { "bis 30 cm" } else if d[1] < 1.0 { "bis 1 m" } else { "groß" };
                    let n = m.1[k][1];
                    *v.entry((stoff.0 as u32 * 100 + stoff.1 as u32, if n < -0.3 { 0 } else if n > 0.3 { 2 } else { 1 }, schmal)).or_default() += e - k;
                    k = e;
                }
            }
        }
        crate::out(&format!("  Stufe {}: {} Punkte je Haus\n", stufe as u32, alle / haeuser.max(1)));
        let mut v: Vec<_> = v.into_iter().collect();
        v.sort_by_key(|x| core::cmp::Reverse(x.1));
        for ((s, n, g), z) in v.into_iter().take(12) {
            crate::out(&format!("    Stoff {s}, {}, {g}: {:.1} je Haus\n", ["nach unten", "zur Seite", "nach oben"][n as usize], z as f64 / haeuser as f64));
        }
    }
}
