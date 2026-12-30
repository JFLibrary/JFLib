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

/// each variant of what stands in works and yards: is its body within its picture, its picture on the ground its plan gives it (what is wrong; all of them if asked)
pub fn technik_deckung(alle: bool) -> Vec<String> {
    let mut v = Vec::new();
    for &a in modelle::DINGE.iter() {
        for n in 0..crate::bild_land::haeuser::technik::zahl(a).unwrap_or(0) {
            let Some(plan) = landstrich::siedlung::technik::halb(a, n as u16) else { continue };
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in dinge::modell(a, n).nah.iter().flat_map(|t| &t.1.0).filter(|p| p[1] > 0.03) {
                (lo, hi) = (core::array::from_fn(|k| lo[k].min(p[k])), core::array::from_fn(|k| hi[k].max(p[k])));
            }
            let mut k: Option<physics::Aabb> = None;
            game2_core::land_technik::formen(a, n as u16, &mut |s, i| {
                let b = s.aabb(&i);
                k = Some(k.as_ref().map_or(physics::Aabb::new(b.min, b.max), |q| physics::Aabb::new(physics::Vec3::new(q.min.x.min(b.min.x), q.min.y.min(b.min.y), q.min.z.min(b.min.z)), physics::Vec3::new(q.max.x.max(b.max.x), q.max.y.max(b.max.y), q.max.z.max(b.max.z)))));
            });
            let (lo, hi) = (lo.map(|x| x as f64), hi.map(|x| x as f64));
            let bild = [lo[0], hi[0], lo[2], hi[2]];
            // (a jib, a drawbar, a hand rail may reach over it)
            let weit = [plan.0 as f64, plan.0 as f64, plan.1 as f64, plan.1 as f64].iter().zip(bild).map(|(p, b)| b.abs() - p).fold(f64::MIN, f64::max);
            let koerper = k.as_ref().map(|k| [k.min.x, k.max.x, k.min.z, k.max.z]);
            let (vor, hoch, teil) = koerper.map_or((0.0, 0.0, 1.0), |q| {
                let vor = (bild[0] - q[0]).max(q[1] - bild[1]).max(bild[2] - q[2]).max(q[3] - bild[3]);
                let f = |r: [f64; 4]| (r[1] - r[0]) * (r[3] - r[2]);
                (vor, k.as_ref().map_or(0.0, |k| k.max.y) - hi[1], f(q) / f(bild).max(0.01))
            });
            // (a mast is thin, a field of switchgear is mostly air; a railing, a wire, a belt's head have no body)
            let duenn = matches!(a, Dingart::Lichtmast | Dingart::Siebanlage | Dingart::Schaltfeld);
            let luftig = duenn || matches!(a, Dingart::Foerderband | Dingart::Sandfang | Dingart::Rundbecken | Dingart::Belebung | Dingart::Absetzbecken | Dingart::Planschbecken | Dingart::Schwimmbecken | Dingart::Loeschteich);
            let falsch = weit > 1.2 || vor > 0.45 || hoch > 0.6 || !duenn && teil < 0.25 || koerper.is_some() && !luftig && hoch < -0.42 * hi[1];
            if alle || falsch {
                v.push(format!("{}{a:?} {n}: Bild {:.1} bis {:.1}, {:.1} bis {:.1}, {:.1} hoch; {weit:.2} m über den Grundriss hinaus; Körper {vor:.2} m vor dem Bild, {hoch:.2} m darüber, {:.0} % seiner Fläche", if falsch { "FALSCH " } else { "" }, bild[0], bild[1], bild[2], bild[3], hi[1], 100.0 * teil));
            }
        }
    }
    v
}

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let l = g.land.ok_or("kein Land")?.0;
    // ---- the things
    // (with a throw of 64 a rock is as large as its model)
    for &a in modelle::DINGE.iter() {
        let Some(halb) = land_boden::ding_halb(a, 64) else { continue };
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        // (what stands in works and yards: every variant, below)
        if game2_core::land_technik::halb(a, 64).is_some() {
            continue;
        }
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
        // (a heap's slopes, a crane's jib, an awning, a drawbar, an island's kerb, bricks that lie beside a pallet have no body: only that nothing of the body stands out of the picture)
        let innen = matches!(a, Dingart::Misthaufen | Dingart::Schuettgut | Dingart::Baukran | Dingart::Kiosk | Dingart::Wohnwagen | Dingart::Zapfsaeule | Dingart::Steg | Dingart::Bauwagen | Dingart::Steinpalette | Dingart::Sandhaufen | Dingart::Erdhaufen);
        let gut = if innen { (0..3).all(|k| halb[k] <= bild[k] + 0.05) } else { (breit || (bild[0] - halb[0]).abs() < 0.35) && (breit || lang || (bild[2] - halb[2]).abs() < 0.35) && (hoch || (bild[1] - halb[1]).abs() < 0.45) };
        c.check(gut, || format!("{a:?}: im Bild {:.2} x {:.2} x {:.2} m, der Körper {:.2} x {:.2} x {:.2} (halbe Maße: quer, hoch, längs)", bild[0], bild[1], bild[2], halb[0], halb[1], halb[2]));
    }
    let falsch = technik_deckung(false);
    c.check(falsch.is_empty(), || format!("Geräte, deren Körper oder Grundriss nicht zum Bild passt: {}", falsch.join("; ")));
    let ohne: usize = l.orte.iter().map(|o| land_boden::baeume_im_weg(&o.bestand).len()).sum();
    c.note(&format!("{ohne} Bäume der Orte ständen auf Spielplätzen oder in Becken: weder im Bild noch als Körper da"));
    // ---- the buildings
    let w = crate::bild_land::Welt::neu(l);
    if crate::flag("--glatte") {
        glatte(&w);
    }
    if crate::flag("--teile") {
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
            // (some of the first, not neighbours; a winding tower, a crane are lattices, one looks through them from above; what the war hit stands as a ruin, its
            // picture here is the whole building's: t_schweben.rs)
            if *n >= JE_ART || ort.bestand.gebrannt.contains(&(nr as u32)) || nr % 7 != *n % 7 || matches!(h.art, Hausart::Ruine | Hausart::Foerderturm | Hausart::Kran) {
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

/// every building of the land in all four stages: none may fail, have a point that is no number, or one far from where it stands
pub fn alle(c: &mut Ctx, l: &'static landstrich::Landstrich) {
    let w = crate::bild_land::Welt::neu(l);
    crate::t_land_wand::waende(c, &w);
    crate::t_land_wand::daecher(c, &w);
    crate::t_land_wand::tore(c, &w);
    let zahlen = rt::sync::SpinLock::new((0usize, [0usize; 4], Vec::<String>::new(), [0usize; 2]));
    let _ = plat::parallel_for(l.orte.len(), &|o, _| {
        let ort = &l.orte[o];
        let (mut punkte, mut was, mut gesims) = ([0usize; 4], Vec::new(), [0usize; 2]);
        for (nr, h) in ort.bestand.haeuser.iter().enumerate() {
            let hoch = ort.bestand.teile(h).iter().map(|t| t.first()).fold(3.0f32, f32::max);
            // (a church's cornices lie under its roofs, never across them)
            if matches!(h.art, Hausart::Kirche | Hausart::Kapelle) {
                let t = ort.bestand.teile(h);
                for i in (0..t.len()).filter(|i| matches!(landstrich::kirchenbau::teil(t, *i), landstrich::kirchenbau::Teil::Turm | landstrich::kirchenbau::Teil::Apsis | landstrich::kirchenbau::Teil::Rundbau)) {
                    gesims[0] += 1;
                    gesims[1] += usize::from(haeuser::kirche::gesims_im_dach(&t[i]) > 0.005);
                }
            }
            for (k, stufe) in [Stufe::Nah, Stufe::Mittel, Stufe::Weit, Stufe::Fern].into_iter().enumerate() {
                let mut bp = Bauplatz::sparsam([(ort.x + h.x) as f64, (ort.z + h.z) as f64], if k == 0 { haeuser::zellen::KLEIN[0] } else { haeuser::zellen::KLEIN[1] });
                haeuser::haus(&w, &mut bp, o, nr, stufe);
                punkte[k] += bp.teile.iter().map(|t| t.1.0.len()).sum::<usize>();
                // (a windmill's sails, a crane's jib, a winding tower's struts reach far)
                let (weit, ueber) = if matches!(h.art, Hausart::Kran | Hausart::Windmuehle | Hausart::Windrad | Hausart::Foerderturm | Hausart::Sendemast | Hausart::Umspannwerk) { (h.r.max(90.0), 1.6 * hoch + 60.0) } else { (h.r + 6.0, hoch + 14.0) };
                let grund = w.ortsbild[o].null[nr][0];
                let falsch = bp.teile.iter().flat_map(|t| &t.1.0).find(|p| !p.iter().all(|v| v.is_finite()) || p[0].abs() > weit || p[2].abs() > weit || p[1] > grund + ueber || p[1] < grund - 30.0);
                if let Some(p) = falsch && !was.iter().any(|w: &String| w.starts_with(&format!("{:?} ", h.art))) {
                    was.push(format!("{:?} bei {:.0}, {:.0}, Stufe {k}: ein Punkt bei {:.1}, {:.1}, {:.1} (Boden {grund:.1}, {hoch:.1} m hoch, Halbmesser {:.1})", h.art, ort.x + h.x, ort.z + h.z, p[0], p[1], p[2], h.r));
                }
            }
        }
        let mut z = zahlen.lock();
        z.0 += ort.bestand.haeuser.len();
        for k in 0..4 {
            z.1[k] += punkte[k];
        }
        z.2.extend(was);
        z.3 = [z.3[0] + gesims[0], z.3[1] + gesims[1]];
    });
    let z = zahlen.lock();
    c.note(&format!("{} Häuser in allen vier Stufen gebaut: {} Punkte je Haus nah, {} mittel, {} weit, {} fern", z.0, z.1[0] / z.0.max(1), z.1[1] / z.0.max(1), z.1[2] / z.0.max(1), z.1[3] / z.0.max(1)));
    c.note(&format!("{} Türme und Apsiden von Kirchen, bei {} kommt das Gesims durch das Dach", z.3[0], z.3[1]));
    c.check(z.3[1] == 0, || format!("bei {} von {} Türmen und Apsiden kommt das Gesims durch das Dach", z.3[1], z.3[0]));
    c.check(z.2.is_empty(), || format!("{} Häuser mit Punkten, die nicht dorthin gehören, z. B. {}", z.2.len(), z.2.iter().take(9).cloned().collect::<Vec<_>>().join("; ")));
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
    let mut teuer = (0.0f64, [0i32; 2]);
    for (n, (haeuser, i, k)) in wahl.into_iter().enumerate() {
        // (the second time: the first asks for memory)
        let _ = haeuser::zellen::messen(w, i, k);
        let q = haeuser::zellen::messen(w, i, k);
        let text = |q: (u64, usize, usize)| format!("{:.1} ms, {:.1} MB", q.0 as f64 / 1e3, (q.1 * 32 + q.2 * 2) as f64 / 1e6);
        c.note(&format!("km² mit {haeuser} Häusern: mittlere Stufe {}, ab 980 m {}; teuerste nahe Zelle {}", text(q[0]), text(q[2]), text(q[1])));
        c.check(n > 0 || q[0].0 < 400_000, || format!("das dichteste Quadrat braucht {} ms", q[0].0 / 1000));
        let mb = |q: (u64, usize, usize)| (q.1 * 32 + q.2 * 2) as f64 / 1e6;
        if mb(q[0]) > teuer.0 {
            teuer = (mb(q[0]), [i, k]);
        }
        c.check(mb(q[0]) < 18.5 && mb(q[2]) < 10.0, || format!("das Quadrat mit {haeuser} Häusern braucht {:.1} MB nahebei, {:.1} MB dahinter", mb(q[0]), mb(q[2])));
    }
    if crate::flag("--teile") {
        arten(w, teuer.1);
    }
}

/// `--teile`: what the most expensive square costs in the middle stage: vertices by the kind of building, and how many of each there are; its fences
fn arten(w: &crate::bild_land::Welt, [i, k]: [i32; 2]) {
    crate::out(&format!("    Quadrat {i}, {k} mit {} Häusern\n", w.an(i, k).haeuser.len()));
    let mut v: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut stadthaeuser = 0usize;
    let mut arten: BTreeMap<(u32, &str, &str, &str), usize> = BTreeMap::new();
    // (`--teile-art Kirche`: another kind's)
    let genau = crate::arg("--teile-art").unwrap_or_else(|| "Stadthaus".into());
    let um = w.ecke(i, k);
    for &(o, h) in &w.an(i, k).haeuser {
        let mut bp = Bauplatz::sparsam(um, haeuser::zellen::KLEIN[1]);
        haeuser::haus(w, &mut bp, o as usize, h as usize, Stufe::Mittel);
        let (bestand, bau) = (&w.l.orte[o as usize].bestand, &w.l.orte[o as usize].bestand.haeuser[h as usize]);
        let offen = bestand.teile(bau).iter().any(|t| landstrich::ruinen::steht_offen(bau.art, t));
        let name = format!("{:?}{}", bau.art, if offen { "Ruine" } else { "" });
        if name == genau {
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
        let e = v.entry(name).or_default();
        (e.0, e.1) = (e.0 + bp.teile.iter().map(|t| t.1.0.len()).sum::<usize>(), e.1 + 1);
    }
    let mut v: Vec<_> = v.into_iter().collect();
    v.sort_by_key(|x| core::cmp::Reverse(x.1.0));
    for (a, (n, z)) in v.into_iter().take(16) {
        crate::out(&format!("    {a}: {z} Stück, {} Punkte je, {:.2} MB\n", n / z.max(1), n as f64 * 35.0 / 1e6));
    }
    let mut a: Vec<_> = arten.into_iter().collect();
    a.sort_by_key(|x| core::cmp::Reverse(x.1));
    for (a, n) in a.into_iter().take(16) {
        crate::out(&format!("      {genau}: Stoff {}, hoch {}, breit {}, {}: {:.1} Punkte\n", a.0, a.1, a.2, a.3, n as f64 / stadthaeuser.max(1) as f64));
    }
    crate::out(&format!("    Zäune: {:.2} MB\n", haeuser::zellen::zaeune_kosten(w, i, k) as f64 * 35.0 / 1e6));
}

/// `--glatte`: what is large and has only a colour near by: by the kind of building the square metres of faces of the plain material (`GLATT`) that are
/// broader than 60 cm, and in which colour (its field in farben.rs)
fn glatte(w: &crate::bild_land::Welt) {
    let mut v: BTreeMap<(String, u32), (f32, [f32; 3])> = BTreeMap::new();
    let mut zahl: BTreeMap<String, (u32, f32)> = BTreeMap::new();
    for (o, ort) in w.l.orte.iter().enumerate() {
        for (nr, h) in ort.bestand.haeuser.iter().enumerate() {
            let art = format!("{:?}", h.art);
            let z = zahl.entry(art.clone()).or_default();
            if z.0 >= 24 {
                continue;
            }
            z.0 += 1;
            let mut bp = Bauplatz::sparsam([(ort.x + h.x) as f64, (ort.z + h.z) as f64], haeuser::zellen::KLEIN[0]);
            haeuser::haus(w, &mut bp, o, nr, Stufe::Nah);
            for (stoff, m) in &bp.teile {
                for t in m.3.chunks_exact(3) {
                    let q = [t[0], t[1], t[2]].map(|i| m.0[i as usize]);
                    let ab = |a: [f32; 3], b: [f32; 3]| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                    let lang = |a: [f32; 3]| landstrich::math::sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]);
                    let (u, s) = (ab(q[0], q[1]), ab(q[0], q[2]));
                    let f = 0.5 * lang([u[1] * s[2] - u[2] * s[1], u[2] * s[0] - u[0] * s[2], u[0] * s[1] - u[1] * s[0]]);
                    z.1 += f;
                    // (the breadth of the face: its area by its longest side)
                    let l = lang(u).max(lang(s)).max(lang(ab(q[1], q[2])));
                    if *stoff != haeuser::stoffe::GLATT || 2.0 * f < 0.6 * l || m.1[t[0] as usize][1] < -0.5 {
                        continue;
                    }
                    let uv = m.2[t[0] as usize];
                    let feld = (uv[1] * haeuser::farben::REIHEN as f32) as u32 * 8 + (uv[0] * 8.0) as u32;
                    let e = v.entry((art.clone(), feld)).or_default();
                    e.0 += f;
                    e.1 = q[0];
                }
            }
        }
    }
    let mut v: Vec<_> = v.into_iter().map(|((a, f), e)| { let z = zahl[&a]; (e.0 / z.0 as f32, e.0 / z.1.max(1.0), a, f, e.1) }).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (je, teil, art, feld, _) in v.into_iter().filter(|x| x.0 > 1.5).take(90) {
        crate::out(&format!("    glatt: {art}: {je:.1} m² je Bau ({:.1} % seiner Flächen), Farbe {}\n", 100.0 * teil, if feld / 8 >= 208 { format!("extra {}", feld - 208 * 8) } else { format!("Feld {}/{}", feld / 8, feld % 8) }));
    }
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
