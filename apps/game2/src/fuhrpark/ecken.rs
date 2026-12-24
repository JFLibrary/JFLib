// ecken -- (L3, B8; docs/LEISTUNG_PLAN.md) what 16 bytes a vertex do to the models of the training area, without the graphics card:
//
//   game2 --ecken [--munster WORLD] [--nur NAME[,NAME ..]]     per model its grid, the meshes that stay at 32 bytes, the largest errors, and:
//        seams     places that are the same in two vertices of a model stay the same (none may part); neighbours that fell onto one place;
//                  triangles that had an area and have none
//        gaps      a vertex close over a face that looks its way or away from it (5 micrometres to 2 mm, a sticker, a plate on a plate): how far
//                  the closest one is, by how much a gap changed at most, how many changed sides, the widest of them
//      then the bytes of all and the time the vertices took
//
// pruefen (group daten) does the same to a small model made here

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use rt::sync::SpinLock;

use super::{fertig_lesen, verkleinern, FertigTeil, Roh};
use crate::out;

type V = [f64; 3];

fn d(p: [f32; 3]) -> V {
    p.map(|v| v as f64)
}

fn minus(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn mal(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn kreuz(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn lang(a: V) -> f64 {
    physics::math::sqrt(mal(a, a))
}

/// what one model says
#[derive(Clone, Default)]
struct Befund {
    name: String,
    /// vertices in 16 and in 32 bytes, the meshes of either
    ecken: [u64; 2],
    netze: [u32; 2],
    /// the grid's step (m)
    schritt: f64,
    /// the largest errors: a coordinate (m), a normal (degrees), uv (of a texture's edge)
    fehler: [f64; 3],
    /// places, those that parted, those that fell together, triangles that lost their area
    orte: u64,
    getrennt: u64,
    zusammen: u64,
    flach: u64,
    /// gaps, the narrowest (m), the largest change of one (m), those that changed sides, the widest of those (m)
    spalte: u64,
    engste: f64,
    aenderung: f64,
    gekippt: u64,
    gekippt_bis: f64,
    /// µs of making the vertices
    zeit: u64,
}

/// a triangle with its places before and after
struct Flaeche {
    vor: [V; 3],
    nach: [V; 3],
    n: V,
}

/// the height of p over a triangle's plane and whether it lies over the triangle
fn ueber(p: V, t: &[V; 3]) -> Option<(f64, bool)> {
    let (a, b) = (minus(t[1], t[0]), minus(t[2], t[0]));
    let n = kreuz(a, b);
    let l = lang(n);
    if l < 1e-14 {
        return None;
    }
    let q = minus(p, t[0]);
    let (u, v) = (mal(kreuz(q, b), n) / (l * l), mal(kreuz(a, q), n) / (l * l));
    Some((mal(q, n) / l, u > 1e-3 && v > 1e-3 && u + v < 0.999))
}

fn untersuchen(name: &str, gruppen: &mut [(String, Vec<FertigTeil>)], doc: &gltf::Document) -> Befund {
    let mut b = Befund { name: String::from(name), engste: f64::INFINITY, ..Befund::default() };
    let vorher: Vec<Vec<[f32; 2]>> = gruppen.iter().flat_map(|g| &g.1).map(|t| t.voll.uv.clone()).collect();
    let t0 = plat::time_us();
    verkleinern(gruppen, doc);
    b.zeit = plat::time_us() - t0;
    // ---- the errors; where each place goes
    let mut orte: BTreeMap<[u32; 3], [u32; 3]> = BTreeMap::new();
    let mut flaechen: Vec<Flaeche> = Vec::new();
    let mut punkte: Vec<([u32; 3], V, V, V)> = Vec::new();
    for (t, uv0) in gruppen.iter().flat_map(|g| &g.1).zip(&vorher) {
        let v = &t.voll;
        let k = usize::from(t.klein.is_none());
        b.ecken[k] += v.p.len() as u64;
        b.netze[k] += 1;
        let nach: Vec<[f32; 3]> = match &t.klein {
            None if t.rund.is_empty() => v.p.clone(),
            None => t.rund.clone(),
            Some(c) => {
                b.schritt = c.grid().step() as f64;
                (0..v.p.len()).map(|i| {
                    let (p, n, uv) = c.vertex(i);
                    for a in 0..3 {
                        b.fehler[0] = b.fehler[0].max((p[a] as f64 - v.p[i][a] as f64).abs());
                    }
                    b.fehler[1] = b.fehler[1].max(lang(kreuz(d(n), d(v.n[i]))) * 180.0 / core::f64::consts::PI);
                    for a in 0..2 {
                        // (moved by whole numbers and rounded: against what the file has)
                        let w = uv[a] as f64 - uv0[i][a] as f64;
                        let ganz = (w + if w < 0.0 { -0.5 } else { 0.5 }) as i64 as f64;
                        b.fehler[2] = b.fehler[2].max((w - ganz).abs());
                    }
                    p
                }).collect()
            }
        };
        for (i, p) in v.p.iter().enumerate() {
            // (-0 is 0)
            let (von, zu) = (p.map(|x| (x + 0.0).to_bits()), nach[i].map(|x| (x + 0.0).to_bits()));
            match orte.get(&von) {
                Some(z) => b.getrennt += u64::from(*z != zu),
                None => {
                    orte.insert(von, zu);
                    punkte.push((von, d(*p), d(nach[i]), d(v.n[i])));
                }
            }
        }
        for i in v.ix.chunks_exact(3) {
            let k = [i[0] as usize, i[1] as usize, i[2] as usize];
            let (vor, na) = (k.map(|k| d(v.p[k])), k.map(|k| d(nach[k])));
            let n = kreuz(minus(vor[1], vor[0]), minus(vor[2], vor[0]));
            let l = lang(n);
            if l > 0.0 && lang(kreuz(minus(na[1], na[0]), minus(na[2], na[0]))) == 0.0 {
                b.flach += 1;
            }
            // (a triangle lower than 0.2 mm is no wall: its plane swings with every micrometre)
            let kante = (0..3).map(|a| lang(minus(vor[(a + 1) % 3], vor[a]))).fold(0.0, f64::max);
            if l > 2e-4 * kante {
                flaechen.push(Flaeche { vor, nach: na, n: n.map(|x| x / l) });
            }
        }
    }
    b.orte = orte.len() as u64;
    let mut ziele: Vec<[u32; 3]> = orte.values().copied().collect();
    ziele.sort_unstable();
    ziele.dedup();
    b.zusammen = b.orte - ziele.len() as u64;
    // ---- the gaps: the faces in boxes of 10 cm, each place against those of its box
    const BOX: f64 = 0.1;
    const NAH: f64 = 0.002;
    // (rounded down)
    let fach = |x: f64| (x / BOX + 65_536.0) as i32 - 65_536;
    let mut faecher: BTreeMap<[i32; 3], Vec<u32>> = BTreeMap::new();
    for (k, f) in flaechen.iter().enumerate() {
        let lo: [i32; 3] = core::array::from_fn(|a| fach(f.vor.iter().map(|p| p[a]).fold(f64::INFINITY, f64::min) - NAH));
        let hi: [i32; 3] = core::array::from_fn(|a| fach(f.vor.iter().map(|p| p[a]).fold(f64::NEG_INFINITY, f64::max) + NAH));
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    // (a large slanted face passes few of the boxes around it)
                    let m = [x, y, z].map(|i| (i as f64 + 0.5) * BOX);
                    if mal(minus(m, f.vor[0]), f.n).abs() <= 0.5 * BOX * 1.733 + NAH {
                        faecher.entry([x, y, z]).or_default().push(k as u32);
                    }
                }
            }
        }
    }
    for (_, p, q, n) in &punkte {
        let Some(liste) = faecher.get(&p.map(fach)) else { continue };
        for f in liste.iter().map(|&k| &flaechen[k as usize]) {
            if mal(f.n, *n).abs() < 0.98 {
                continue;
            }
            let (Some((s, true)), Some((z, _))) = (ueber(*p, &f.vor), ueber(*q, &f.nach)) else { continue };
            if !(5e-6..NAH).contains(&s.abs()) {
                continue;
            }
            b.spalte += 1;
            b.engste = b.engste.min(s.abs());
            b.aenderung = b.aenderung.max((s - z).abs());
            if s * z <= 0.0 {
                b.gekippt += 1;
                b.gekippt_bis = b.gekippt_bis.max(s.abs());
            }
        }
    }
    b
}

fn zeile(b: &Befund) -> String {
    format!("{:<34} {:>7} {:>6} {:>6.1} {:>7.2} {:>7.4} {:>7.4} {:>7} {:>5} {:>5} {:>5} {:>8} {:>8.1} {:>7.2} {:>5} {:>7.1} {:>7.1}\n", b.name, b.ecken[0], b.ecken[1], b.schritt * 1e6, b.fehler[0] * 1e6, b.fehler[1], b.fehler[2] * 1024.0,
            b.orte, b.getrennt, b.zusammen, b.flach, b.spalte, if b.engste.is_finite() { b.engste * 1e6 } else { 0.0 }, b.aenderung * 1e6, b.gekippt, b.gekippt_bis * 1e6, b.zeit as f64 / 1e3)
}

fn alle() -> Result<bool, String> {
    let dir = crate::welt::munster().ok_or("kein Übungsplatz (--munster DIR)")?;
    let nur: Vec<String> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect()).unwrap_or_default();
    let mut namen: Vec<String> = Vec::new();
    plat::dir_list(&dir, &mut |n, ordner, _| {
        if ordner && (nur.is_empty() || nur.iter().any(|x| x == n)) {
            namen.push(String::from(n));
        }
    });
    namen.retain(|n| plat::file_exists(&format!("{dir}/{n}/{}", super::FERTIG3)) == 1);
    namen.sort();
    out(&format!("{:<34} {:>7} {:>6} {:>6} {:>7} {:>7} {:>7} {:>7} {:>5} {:>5} {:>5} {:>8} {:>8} {:>7} {:>5} {:>7} {:>7}\n", "Modell", "16 B", "32 B", "Raster", "Ort um", "Grad", "Texel", "Orte", "getr.", "zus.", "flach", "Spalte",
                 "engster", "anders", "gek.", "bis um", "ms"));
    // (a few threads: each takes the next name)
    let (naechster, fertig) = (Arc::new(SpinLock::new(0usize)), Arc::new(SpinLock::new(vec![None::<Option<Befund>>; namen.len()])));
    let namen = Arc::new(namen);
    let arbeit = {
        let (naechster, fertig, namen, dir) = (naechster.clone(), fertig.clone(), namen.clone(), dir.clone());
        move || loop {
            let k = {
                let mut n = naechster.lock();
                *n += 1;
                *n - 1
            };
            let Some(name) = namen.get(k) else { break };
            let pfad = format!("{dir}/{name}");
            let b = crate::welt::glb_wenn_da(&pfad).ok().flatten().zip(fertig_lesen(&pfad)).map(|(doc, mut g)| {
                g.iter_mut().flat_map(|g| &mut g.1).for_each(FertigTeil::ordnen);
                untersuchen(name, &mut g, &doc)
            });
            fertig.lock()[k] = Some(b);
        }
    };
    for _ in 0..3 {
        let _ = plat::thread_spawn(2 << 20, alloc::boxed::Box::new(arbeit.clone()));
    }
    arbeit();
    let mut summe = Befund { name: String::from("alle"), engste: f64::INFINITY, ..Befund::default() };
    let mut gut = true;
    for k in 0..namen.len() {
        let b = loop {
            if let Some(b) = fertig.lock()[k].take() {
                break b;
            }
            plat::sleep_ms(2);
        };
        let Some(b) = b else {
            out(&format!("{}: lässt sich nicht lesen\n", namen[k]));
            gut = false;
            continue;
        };
        out(&zeile(&b));
        // (a gap of less than three steps may close: less than the places in the world are rounded by on the graphics card, docs/RENDER3D.md)
        gut &= b.getrennt == 0 && b.gekippt_bis <= 3.0 * b.schritt;
        for a in 0..2 {
            summe.ecken[a] += b.ecken[a];
            summe.netze[a] += b.netze[a];
        }
        for a in 0..3 {
            summe.fehler[a] = summe.fehler[a].max(b.fehler[a]);
        }
        (summe.schritt, summe.engste, summe.aenderung) = (summe.schritt.max(b.schritt), summe.engste.min(b.engste), summe.aenderung.max(b.aenderung));
        (summe.orte, summe.getrennt, summe.zusammen, summe.flach) = (summe.orte + b.orte, summe.getrennt + b.getrennt, summe.zusammen + b.zusammen, summe.flach + b.flach);
        (summe.spalte, summe.gekippt, summe.zeit) = (summe.spalte + b.spalte, summe.gekippt + b.gekippt, summe.zeit + b.zeit);
        summe.gekippt_bis = summe.gekippt_bis.max(b.gekippt_bis);
    }
    out(&zeile(&summe));
    let (klein, voll) = (summe.ecken[0], summe.ecken[1]);
    out(&format!("{} Modelle: {:.1} MB Ecken in 32 Byte, {:.1} MB mit 16, wo es geht ({} von {} Netzen bleiben bei 32: {:.1} MB); {:.2} s Rechenzeit für alle, nacheinander\n", namen.len(), (klein + voll) as f64 * 32e-6,
                 klein as f64 * 16e-6 + voll as f64 * 32e-6, summe.netze[1], summe.netze[0] + summe.netze[1], voll as f64 * 32e-6, summe.zeit as f64 / 1e6));
    Ok(gut)
}

pub fn run() -> i32 {
    match alle() {
        Ok(gut) => i32::from(!gut),
        Err(e) => {
            out(&format!("game2 --ecken: {e}\n"));
            1
        }
    }
}

/// (group daten) a model made here: two boxes that share a side, a sticker 0.1 mm over one of them, a plate whose uv is too far apart: what the
/// loader makes of it leaves the exact places, normals and triangles alone, parts no seam and turns no gap round
pub fn pruefen(c: &mut crate::Ctx) {
    let platte = |ecke: [f32; 3], u: [f32; 3], v: [f32; 3], uv: [f32; 2]| -> Roh {
        let n = kreuz(d(u), d(v));
        let l = lang(n);
        let p = |a: f32, b: f32| [ecke[0] + a * u[0] + b * v[0], ecke[1] + a * u[1] + b * v[1], ecke[2] + a * u[2] + b * v[2]];
        Roh { stoff: 0, p: vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)], n: vec![n.map(|x| (x / l) as f32); 4], uv: vec![uv, [uv[0] + 2.7, uv[1]], [uv[0] + 2.7, uv[1] + 1.3], [uv[0], uv[1] + 1.3]],
              ix: vec![0, 1, 2, 0, 2, 3] }
    };
    let (u, v) = ([1.234_5f32, 0.456_7, 0.111_1], [-0.333_3f32, 1.111_1, 0.777_7]);
    let n = kreuz(d(u), d(v)).map(|x| x / lang(kreuz(d(u), d(v))));
    let auf = [0.5, 0.6, 0.7].map(|x| x as f32);
    let kleber = [auf[0] + 0.2 * u[0] + 0.2 * v[0] + (n[0] * 1e-4) as f32, auf[1] + 0.2 * u[1] + 0.2 * v[1] + (n[1] * 1e-4) as f32, auf[2] + 0.2 * u[2] + 0.2 * v[2] + (n[2] * 1e-4) as f32];
    // (the second one begins where the first one ends)
    let ende = [auf[0] + u[0], auf[1] + u[1], auf[2] + u[2]];
    // (and one whose uv is too far apart for 16 bytes begins where the first one does)
    let mut weit = platte(auf, [3.0, 0.0, 0.0], [0.0, 0.0, -3.0], [0.0, 0.0]);
    weit.uv[2] = [30.0, 0.0];
    let teile = [platte(auf, u, v, [70.3, -12.2]), platte(ende, u, v, [-5.1, 3.3]), platte(kleber, u.map(|x| x * 0.3), v.map(|x| x * 0.3), [0.1, 0.2]), weit];
    let mut gruppen = vec![(String::from("wanne"), teile.iter().map(|t| FertigTeil { voll: t.clone(), stufen: vec![(vec![0, 1, 2], 0.1)], fremd: 0, klein: None, rund: Vec::new() }).collect::<Vec<_>>())];
    let doc = gltf::Document::default();
    let b = untersuchen("Probe", &mut gruppen, &doc);
    let da = &gruppen[0].1;
    c.check(da.iter().zip(&teile).all(|(a, t)| a.voll.p == t.p && a.voll.n == t.n && a.voll.ix == t.ix), || String::from("ecken: die Orte, Normalen oder Dreiecke haben sich geändert"));
    c.check(da[..3].iter().all(|t| t.klein.is_some()) && da[3].klein.is_none() && b.netze == [3, 1], || format!("ecken: {:?} Netze in 16 und in 32 Byte statt 3 und 1", b.netze));
    c.check(b.getrennt == 0 && b.flach == 0 && b.gekippt == 0 && b.spalte >= 2 && b.engste > 9e-5 && b.aenderung < 1.5e-5, || format!("ecken: {}", zeile(&b)));
    c.check(b.fehler[0] <= b.schritt * 0.500_001 && b.fehler[1] <= 0.0075 && b.fehler[2] * 1024.0 <= 0.0626, || format!("ecken: Fehler {:?} bei Schritt {}", b.fehler, b.schritt));
}
