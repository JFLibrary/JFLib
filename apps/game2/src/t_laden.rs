// t_laden -- how long the land about the eye is not whole, and whether one sees it change:
//
//   game2 --landstrich-bilder DIR --landstrich SEED --messen laden [--nur a400m,jet,a400m_lager,sprung_stadt,..]
//       flies in as a transport plane and as a jet do, lands beside a village and before a town, and jumps from one end of the region to the other
//       (a ride by rail, a start at a barracks); for each kind of thing how much of it is missing within 1 and 3 km when the wheels touch, and
//       for how long after that
//   game2 --landstrich-bilder DIR --landstrich SEED --film steigen,sinken,anflug,landen,kreisen
//       the same land picture by picture while the eye moves by tiny steps, everything loaded: how much each picture differs from the one before.
//       Where something steps from one stage to another there is a peak (`Sprung`), its two pictures are kept.  --film-bilder N: so many steps (2400)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::munster::Gelaende;
use landstrich::orte::{Ort, OrtArt};
use landstrich::Landstrich;
use physics::math::{sincos, sqrt};
use physics::Vec3;

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::t_jet_bilder::zeit;

/// a thing's kind, how many of it are missing within 1 km, within 3 km, at all
pub type Fehlt = Vec<(&'static str, [usize; 3])>;

fn studio() -> Result<(Studio, &'static Landstrich, alloc::sync::Arc<Gelaende>, (u32, u32)), String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::luft::wetter_arg();
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("keine Karte")?;
    let l = g.land.ok_or("--landstrich fehlt")?.0;
    st.bild(zeit());
    st.sz.bild.im_panzer = false;
    Ok((st, l, g, (w, h)))
}

fn will(name: &str) -> bool {
    crate::arg("--nur").is_none_or(|n| n.split(',').any(|n| name.starts_with(n)))
}

/// what is missing over the time: when (s, 0: the wheels touch, the jump), what
pub(crate) struct Buch {
    zeilen: Vec<(f64, Fehlt)>,
    zeiten: Vec<(f64, u64)>,
    /// recording it (µs)
    pub aufnahme: Vec<u64>,
    /// what each part took of it (µs)
    teile: Vec<Vec<(&'static str, u64)>>,
}

/// bild_land/mod.rs Teile::zeiten
const TEILE: [&str; 10] = ["Karte", "Quadrate", "Ort", "Feines", "Wasser", "Bäume", "Feld", "Schlange", "Zeigen", "Rest"];

impl Buch {
    pub(crate) fn neu() -> Buch {
        Buch { zeilen: Vec::new(), zeiten: Vec::new(), aufnahme: Vec::new(), teile: Vec::new() }
    }

    /// how long pictures took before the card had them (ms): the middle, 99 of 100, the longest, how many of them more than 25
    pub(crate) fn kurz(&self) -> ([f64; 3], usize) {
        let mut t: Vec<u64> = self.zeiten.iter().map(|z| z.1).collect();
        t.sort_unstable();
        let q = |p: usize| t.get(t.len().saturating_sub(1) * p / 1000).map_or(0.0, |v| *v as f64 / 1000.0);
        ([q(500), q(990), q(1000)], t.iter().filter(|v| **v > 25_000).count())
    }

    /// the same for what one waits for: the game's tick (`spiel`, µs), the picture, its recording
    pub(crate) fn ganz(&self, spiel: &[u64]) -> ([f64; 3], usize) {
        let mut b = Buch::neu();
        b.zeiten = self.zeiten.iter().zip(&self.aufnahme).zip(spiel).map(|((z, a), s)| (z.0, z.1 + a + s)).collect();
        b.kurz()
    }

    pub(crate) fn bericht(&self, name: &str) {
        let arten: Vec<&'static str> = self.zeilen.first().map(|z| z.1.iter().map(|a| a.0).collect()).unwrap_or_default();
        let null = self.zeilen.iter().find(|z| z.0 >= 0.0);
        out(&format!("  {name}\n    {:<34}{:>22}{:>30}{:>28}{:>22}\n", "", "fehlt bei 0 s", "ganz nach (s)", "fehlte vorher (s je 10)", "höchstens nach 0,5 s"));
        let mut summe = [[0.0f64; 3]; 2];
        for (n, art) in arten.iter().enumerate() {
            let bei: [usize; 3] = null.map_or([0; 3], |z| z.1[n].1);
            // (whole from then on: after the last moment something was missing)
            let ganz: [f64; 3] = core::array::from_fn(|k| self.zeilen.iter().filter(|z| z.0 >= 0.0 && z.1[n].1[k] > 0).map(|z| z.0).fold(0.0, f64::max));
            let vorher: [f64; 3] = core::array::from_fn(|k| {
                let v: Vec<bool> = self.zeilen.iter().filter(|z| z.0 < 0.0).map(|z| z.1[n].1[k] > 0).collect();
                if v.is_empty() { 0.0 } else { 10.0 * v.iter().filter(|f| **f).count() as f64 / v.len() as f64 }
            });
            for k in 0..3 {
                summe[0][k] = summe[0][k].max(ganz[k]);
                summe[1][k] = summe[1][k].max(vorher[k]);
            }
            // (rolling out one goes on: now and then a piece is still to come)
            let danach: [usize; 3] = core::array::from_fn(|k| self.zeilen.iter().filter(|z| z.0 >= 0.5).map(|z| z.1[n].1[k]).max().unwrap_or(0));
            out(&format!("    {art:<34}{:>8}{:>7}{:>7}{:>12.1}{:>9.1}{:>9.1}{:>12.1}{:>8.1}{:>8.1}{:>8}{:>7}{:>7}\n", bei[0], bei[1], bei[2], ganz[0], ganz[1], ganz[2], vorher[0], vorher[1], vorher[2], danach[0], danach[1], danach[2]));
        }
        let mut t: Vec<u64> = self.zeiten.iter().map(|z| z.1).collect();
        t.sort_unstable();
        let q = |p: usize| if t.is_empty() { 0.0 } else { t[(t.len() - 1) * p / 1000] as f64 / 1000.0 };
        out(&format!("    ALLES bis 1 km nach {:.1} s, bis 3 km nach {:.1} s, überhaupt nach {:.1} s; vor der Karte {:.1} ms (Median), {:.1} (99 %), {:.1} (schlechtestes)\n", summe[0][0], summe[0][1], summe[0][2], q(500), q(990), q(1000)));
        // ---- where it goes: on the whole, and in the worst hundredth of the pictures
        let mut reihe: Vec<usize> = (0..self.teile.len()).collect();
        reihe.sort_unstable_by_key(|k| core::cmp::Reverse(self.zeiten[*k].1));
        let mut namen: Vec<&'static str> = Vec::new();
        for t in self.teile.iter().flatten() {
            if !namen.contains(&t.0) {
                namen.push(t.0);
            }
        }
        let mitte = |reihe: &[usize], n: &str| {
            let mut v: Vec<u64> = reihe.iter().map(|k| self.teile[*k].iter().filter(|t| t.0 == n).map(|t| t.1).sum()).collect();
            v.sort_unstable();
            v.get(v.len() / 2).map_or(0.0, |v| *v as f64 / 1000.0)
        };
        for (was, reihe) in [("die Mitte", &reihe[..]), ("im schlechtesten Fünfzigstel", &reihe[..(reihe.len() / 50).max(1).min(reihe.len())])] {
            let mut v: Vec<(&str, f64)> = namen.iter().map(|n| (*n, mitte(reihe, n))).collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            out(&format!("    {was} (ms): {}\n", v.iter().take_while(|v| v.1 > 0.05).map(|v| format!("{} {:.1}", v.0, v.1)).collect::<Vec<_>>().join(", ")));
        }
        for k in reihe.iter().take(12) {
            let mut v = self.teile[*k].clone();
            v.sort_by_key(|t| core::cmp::Reverse(t.1));
            out(&format!("      {:>7.2} s: {:>6.1} ms: {}\n", self.zeiten[*k].0, self.zeiten[*k].1 as f64 / 1000.0, v.iter().take(4).map(|t| format!("{} {:.1}", t.0, t.1 as f64 / 1000.0)).collect::<Vec<_>>().join(", ")));
        }
    }
}

/// a picture as in the window: no faster than sixty a second
pub(crate) fn schritt(st: &mut Studio, auge: Vec3, ziel: Vec3, t: f64, buch: &mut Buch) -> Result<(), String> {
    st.sz.bild.ansicht = ansicht(auge, ziel);
    st.sz.bild.fov = 60.0f64.to_radians();
    // (salve: the clock of the window's parts is on; the probe tells a picture whose core others had)
    crate::stoppuhr::beginn();
    crate::stoppuhr::probe();
    let q = crate::im_bild::bild(&st.dev, &mut st.off, &mut st.sz)?;
    let (v, b) = (q.vorb, q.aufz + q.warten);
    if v + b < 16_600 {
        plat::sleep_ms(((16_600 - v - b) / 1000) as u32);
    }
    buch.zeiten.push((t, v));
    buch.aufnahme.push(q.aufz);
    let mut teile: Vec<(&'static str, u64)> = TEILE.iter().copied().zip(st.sz.land_zeiten().unwrap_or_default()).collect();
    let land: u64 = teile.iter().map(|t| t.1).sum();
    teile.push(("(Warten auf die GPU)", q.r3d_warten));
    let uhr = crate::stoppuhr::nimm();
    if uhr.is_empty() {
        teile.push(("(das übrige Spiel)", v.saturating_sub(land + q.r3d + q.r3d_warten)));
        teile.extend(q.r3d_teile);
    } else {
        let innen: u64 = q.r3d_teile.iter().map(|t| t.1).sum();
        for (name, us) in uhr {
            match name {
                "WARTEN Karte" | "abgeben" => {}
                "m.land" => teile.push(("m.land sonst", (us as u64).saturating_sub(land))),
                "s.render3d" => teile.push(("render3d sonst", (us as u64).saturating_sub(innen))),
                _ => teile.push((name, us as u64)),
            }
        }
    }
    buch.teile.push(teile);
    buch.zeilen.push((t, st.sz.land_fehlt()));
    Ok(())
}

/// a place beside a settlement, from which one looks at it over open ground
fn landeplatz(l: &Landstrich, o: &Ort, wohin: f64) -> [f64; 2] {
    let (s, c) = sincos(wohin);
    let mut r = 0.6 * o.radius as f64;
    while r < 3.0 * o.radius as f64 + 400.0 {
        let (x, z) = (o.x as f64 + r * c, o.z as f64 + r * s);
        if (0..6).all(|i| { let (x, z) = ((x + 50.0 * i as f64 * c) as f32, (z + 50.0 * i as f64 * s) as f32); !l.fluren.decke(x, z).wald() && !l.wasser.nass(x, z, 2.0) && l.dach(x, z) == 0.0 }) {
            return [x, z];
        }
        r += 20.0;
    }
    [o.x as f64, o.z as f64]
}

/// `--messen laden`
pub fn lauf(dir: &str) -> Result<u32, String> {
    let (mut st, l, g, (w, h)) = studio()?;
    let ort = |a: OrtArt, n: usize| l.orte.iter().filter(|o| o.art == a).nth(n);
    let mut fehler = 0;
    let dauer: f64 = crate::arg("--dauer").and_then(|d| d.parse().ok()).unwrap_or(25.0);
    if let Some(sc) = st.sz.scene_mut() {
        sc.set_cpu_clock(Some(plat::time_us as fn() -> u64));
    }
    // ---- the ways in: (name, how far out, how fast out there, at the wheels, how it goes on, where)
    let dorf = ort(OrtArt::Dorf, 40).ok_or("kein Dorf")?;
    let stadt = ort(OrtArt::Stadt, 3).ok_or("keine Stadt")?;
    let wege = [("a400m_dorf", 9000.0, 115.0, 62.0, Some(dorf)), ("jet_stadt", 16_000.0, 230.0, 75.0, Some(stadt)), ("a400m_stadt", 9000.0, 115.0, 62.0, Some(stadt)), ("jet_dorf", 16_000.0, 230.0, 75.0, Some(dorf)), ("a400m_lager", 9000.0, 115.0, 62.0, None), ("jet_lager", 16_000.0, 230.0, 75.0, None)];
    for (name, weit, schnell, unten, ziel) in wege {
        if !will(name) {
            continue;
        }
        // (towards the settlement; it rolls out before it.  Or on a base's runway, along it)
        let ([zx, zz], (dx, dz)) = match (ziel, l.landebahnen().first()) {
            (Some(o), _) => { let p = landeplatz(l, o, 0.7); (p, (o.x as f64 - p[0], o.z as f64 - p[1])) }
            (None, Some(b)) => { let [a, e] = b.enden.map(|e| [e.0 as f64, e.1 as f64]); ([a[0] + 0.1 * (e[0] - a[0]), a[1] + 0.1 * (e[1] - a[1])], (1.6 * (e[0] - a[0]), 1.6 * (e[1] - a[1]))) }
            _ => continue,
        };
        let n = sqrt(dx * dx + dz * dz).max(1.0);
        let (dx, dz) = (dx / n, dz / n);
        let mut buch = Buch::neu();
        // (d: metres before the wheels touch; the speed falls over the last 5 km)
        let tempo = |d: f64| if d > 5000.0 { schnell } else if d > 0.0 { unten + (schnell - unten) * d / 5000.0 } else { 0.0 };
        let mut d = weit;
        let mut zeiten = Vec::new();
        while d > 0.0 {
            zeiten.push(d);
            d -= tempo(d) / 60.0;
        }
        let mut v = unten;
        let mut s = 0.0;
        while v > 0.0 && s < 0.7 * n {
            zeiten.push(-s);
            s += v / 60.0;
            v -= 5.0 / 60.0;
        }
        let auf = zeiten.iter().position(|d| *d <= 0.0).unwrap_or(0);
        let mut hoehe = f64::NAN;
        st.sz.geduldig = false;
        let n = zeiten.len() + (dauer * 60.0) as usize;
        for k in 0..n {
            let d = zeiten[k.min(zeiten.len() - 1)];
            let (x, z) = (zx - dx * d, zz - dz * d);
            // (over the highest ground of the next stretch)
            let voraus = (0..5).map(|i| g.hoehe(x + dx * 60.0 * i as f64, z + dz * 60.0 * i as f64)).fold(f64::MIN, f64::max);
            let soll = if d > 0.0 { (d * 0.0524).min(600.0) + voraus + 3.0 } else { g.hoehe(x, z) + 3.0 };
            hoehe = if hoehe.is_nan() { soll } else { hoehe + (soll - hoehe) * if d > 0.0 { 0.05 } else { 0.2 } };
            let auge = Vec3::new(x, hoehe.max(g.hoehe(x, z) + 2.5), z);
            let ziel = auge + Vec3::new(100.0 * dx, if d > 0.0 { -5.0 } else { -1.0 }, 100.0 * dz);
            let t = (k as f64 - auf as f64) / 60.0;
            schritt(&mut st, auge, ziel, t, &mut buch)?;
            if k == 0 {
                // (it begins whole)
                buch.zeilen.clear();
                buch.zeiten.clear();
                buch.teile.clear();
                st.sz.geduldig = true;
            }
            for (wann, was) in [(auf, "0s"), (auf + 120, "2s"), (n - 1, "ende")] {
                if k == wann {
                    let img = st.bild_lesen(0)?;
                    fehler += u32::from(!speichern(dir, &format!("laden_{name}_{was}"), &img, w, h));
                }
            }
        }
        buch.bericht(name);
        out(&format!("    {}\n", st.sz.land_stand()));
    }
    // ---- the jumps: at once somewhere else
    let gross = ort(OrtArt::Grossstadt, 0).ok_or("keine Großstadt")?;
    let kaserne = l.orte.iter().rev().find_map(|o| o.bestand.kaserne.as_ref().map(|k| [(o.x + k.tor.0 - 12.0 * k.hinein.0) as f64, (o.z + k.tor.1 - 12.0 * k.hinein.1) as f64]));
    let wald = (0..200_000i64).map(|n| (-4000.0 + 96_000.0 * game2_core::munster::wurf(n, 40, 4711), -28_000.0 + 56_000.0 * game2_core::munster::wurf(n, 41, 4711))).find(|p| l.fluren.decke(p.0 as f32, p.1 as f32).wald() && l.fluren.decke(p.0 as f32 + 60.0, p.1 as f32).wald() && p.0 > 20_000.0 && p.0 < 70_000.0);
    let orte = [("sprung_stadt", Some([gross.x as f64 + 40.0, gross.z as f64 + 10.0]), 3.0), ("sprung_kaserne", kaserne, 3.0), ("sprung_wald", wald.map(|w| [w.0, w.1]), 3.0), ("sprung_luft", Some([gross.x as f64 + 6000.0, gross.z as f64 + 3000.0]), 800.0)];
    for (n, (name, wo, hoch)) in orte.into_iter().enumerate() {
        let Some([x, z]) = wo else { continue };
        if !will(name) {
            continue;
        }
        // (from the region's other half)
        let von = if x > 44_000.0 { 8000.0 } else { 80_000.0 };
        let mut buch = Buch::neu();
        st.sz.geduldig = false;
        let a = Vec3::new(von, g.hoehe(von, 9000.0) + 40.0, 9000.0 + 500.0 * n as f64);
        schritt(&mut st, a, a + Vec3::new(100.0, -20.0, 0.0), -1.0, &mut buch)?;
        st.sz.geduldig = true;
        for k in 0..60 {
            schritt(&mut st, a, a + Vec3::new(100.0, -20.0, 0.0), -1.0 + k as f64 / 60.0, &mut buch)?;
        }
        buch.zeilen.clear();
        buch.zeiten.clear();
        buch.teile.clear();
        let auge = Vec3::new(x, g.hoehe(x, z) + hoch, z);
        let ziel = auge + Vec3::new(100.0, if hoch > 100.0 { -30.0 } else { 0.0 }, 20.0);
        let n = (dauer * 60.0) as usize;
        for k in 0..n {
            schritt(&mut st, auge, ziel, k as f64 / 60.0, &mut buch)?;
            for (wann, was) in [(60, "1s"), (180, "3s"), (n - 1, "ende")] {
                if k == wann {
                    let img = st.bild_lesen(0)?;
                    fehler += u32::from(!speichern(dir, &format!("laden_{name}_{was}"), &img, w, h));
                }
            }
        }
        buch.bericht(name);
        out(&format!("    {}\n", st.sz.land_stand()));
    }
    Ok(fehler)
}

// ---- the film

const FELD: usize = 16;

/// the picture's squares of FELD pixels: their mean brightness and colour
fn felder(img: &[u8], w: usize, h: usize) -> Vec<[f32; 3]> {
    let (nx, ny) = (w / FELD, h / FELD);
    let mut v = alloc::vec![[0.0f32; 3]; nx * ny];
    for y in 0..ny * FELD {
        for x in 0..nx * FELD {
            let o = (y * w + x) * 4;
            let q = &mut v[y / FELD * nx + x / FELD];
            for k in 0..3 {
                q[k] += img[o + k] as f32 / (FELD * FELD) as f32;
            }
        }
    }
    v
}

/// how far two pictures are apart: the mean over the squares, the mean of the worst hundredth
fn unterschied(a: &[[f32; 3]], b: &[[f32; 3]]) -> [f64; 2] {
    let mut d: Vec<f32> = a.iter().zip(b).map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>() / 3.0).collect();
    d.sort_unstable_by(|a, b| b.total_cmp(a));
    let n = (d.len() / 100).max(1);
    [d.iter().sum::<f32>() as f64 / d.len() as f64, d[..n].iter().sum::<f32>() as f64 / n as f64]
}

/// `--film`
pub fn film(dir: &str) -> Result<u32, String> {
    let (mut st, l, g, (w, h)) = studio()?;
    let was = crate::arg("--film").filter(|f| !f.starts_with("--")).unwrap_or_else(|| String::from("steigen,sinken,anflug,landen,kreisen"));
    let mut fehler = 0;
    // (fields, a village, woods: a village at a wood's edge)
    let ort = l.orte.iter().filter(|o| o.art == OrtArt::Dorf).max_by_key(|o| {
        let mut n = 0i32;
        for i in 0..144 {
            let d = l.fluren.decke(o.x + (i % 12) as f32 * 180.0 - 1000.0, o.z + (i / 12) as f32 * 180.0 - 1000.0);
            n += i32::from(d.wald());
        }
        -(n - 55).abs()
    }).ok_or("kein Dorf")?;
    let ort = match crate::arg("--ort").map(|o| o.split(',').filter_map(|z| z.parse().ok()).collect::<Vec<f64>>()).as_deref() {
        Some(&[x, z]) => [x, z],
        _ => landeplatz(l, ort, 2.1),
    };
    out(&format!("  der Film spielt bei {:.0}, {:.0}\n", ort[0], ort[1]));
    let boden = g.hoehe(ort[0], ort[1]);
    // (a base's runway: where one touches it, its way)
    let bahn = l.landebahnen().first().map_or((ort, (1.0, 0.0)), |b| {
        let [a, e] = b.enden.map(|e| [e.0 as f64, e.1 as f64]);
        let (x, z) = (e[0] - a[0], e[1] - a[1]);
        let n = sqrt(x * x + z * z).max(1.0);
        ([a[0] + 0.1 * x, a[1] + 0.1 * z], (x / n, z / n))
    });
    let bilder: usize = crate::arg("--film-bilder").and_then(|b| b.parse().ok()).unwrap_or(2400);
    for name in was.split(',') {
        // (each picture's eye and what it looks at: `t` 0 .. 1)
        let blick = |t: f64| -> (Vec3, Vec3) {
            let hoch = |t: f64| 2.0 * landstrich::math::powf(2000.0, t as f32) as f64;
            match name {
                "steigen" | "sinken" => {
                    let y = hoch(if name == "steigen" { t } else { 1.0 - t });
                    let a = Vec3::new(ort[0], boden + y, ort[1]);
                    // (level near the ground, 22 degrees down high up)
                    let tief = 0.40 * (y / 4000.0).min(1.0) + 0.02 + 0.10 * (y / 100.0).min(1.0);
                    (a, a + Vec3::new(100.0, -100.0 * tief, 30.0))
                }
                // (down to a base's runway)
                "landen" => {
                    let (o, (ux, uz)) = bahn;
                    let d = 8000.0 * (1.0 - t);
                    let h = g.hoehe(o[0], o[1]);
                    let a = Vec3::new(o[0] - ux * d, h + 4.0 + 0.0524 * d, o[1] - uz * d);
                    (Vec3::new(a.x, a.y.max(g.hoehe(a.x, a.z) + 3.0), a.z), Vec3::new(o[0] + 300.0 * ux, h, o[1] + 300.0 * uz))
                }
                "anflug" => {
                    let d = 6000.0 * (1.0 - t);
                    let a = Vec3::new(ort[0] - 0.96 * d, 0.0, ort[1] - 0.28 * d);
                    let a = Vec3::new(a.x, boden.max(g.hoehe(a.x, a.z)) + 3.0 + 0.0524 * d, a.z);
                    (a, a + Vec3::new(96.0, -5.0, 28.0))
                }
                _ => {
                    let (s, c) = sincos(t * 0.6 * core::f64::consts::TAU);
                    let a = Vec3::new(ort[0] + 700.0 * c, boden + 260.0, ort[1] + 700.0 * s);
                    (a, a + Vec3::new(-100.0 * s, -18.0, 100.0 * c))
                }
            }
        };
        let mut vor: Option<(Vec<[f32; 3]>, Vec<u8>)> = None;
        let mut reihe: Vec<(f64, [f64; 2])> = Vec::new();
        let mut streifen: Vec<Vec<u8>> = Vec::new();
        let mut schlimm: Vec<(f64, usize)> = Vec::new();
        for k in 0..bilder {
            let t = k as f64 / (bilder - 1) as f64;
            let (a, z) = blick(t);
            // (so fast it goes: a picture is no new place)
            st.sz.bild.schnell = (a - blick((t - 1.0 / bilder as f64).max(0.0)).0).length();
            st.sz.bild.ansicht = ansicht(a, z);
            st.sz.bild.fov = 60.0f64.to_radians();
            // (all that belongs there is there: what one sees change is the stages alone; the blending over time settles)
            if k == 0 {
                for _ in 0..12 {
                    st.zeichnen()?;
                }
            }
            let img = st.bild_lesen(0)?;
            let f = felder(&img, w as usize, h as usize);
            if let Some((v, alt)) = &vor {
                let u = unterschied(v, &f);
                reihe.push((a.y - boden, u));
                // ---- far more than its neighbours before it: keep both
                let n = reihe.len();
                if n > 12 {
                    let mut m: Vec<f64> = reihe[n - 12..n - 1].iter().map(|r| r.1[1]).collect();
                    m.sort_unstable_by(f64::total_cmp);
                    let mal = u[1] / m[5].max(0.7);
                    if mal > 2.0 {
                        schlimm.push((mal, k));
                        if schlimm.len() <= 5 {
                            fehler += u32::from(!speichern(dir, &format!("film_{name}_{k:04}_a"), alt, w, h));
                            fehler += u32::from(!speichern(dir, &format!("film_{name}_{k:04}_b"), &img, w, h));
                        }
                    }
                }
            }
            if k % (bilder / 12).max(1) == 0 && streifen.len() < 12 {
                streifen.push(img.clone());
            }
            vor = Some((f, img));
        }
        // ---- the strip: twelve of them, 3 beside each other, half as large
        let (hw, hh) = (w as usize / 2, h as usize / 2);
        let mut b = alloc::vec![255u8; 3 * hw * 4 * hh * 4];
        for (n, img) in streifen.iter().enumerate() {
            for y in 0..hh {
                for x in 0..hw {
                    let o = ((n / 3 * hh + y) * 3 * hw + (n % 3) * hw + x) * 4;
                    for c in 0..3 {
                        let p = |a: usize, d: usize| img[((2 * y + d) * w as usize + 2 * x + a) * 4 + c] as u32;
                        b[o + c] = ((p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1)) / 4) as u8;
                    }
                }
            }
        }
        fehler += u32::from(!speichern(dir, &format!("film_{name}"), &b, 3 * hw as u32, 4 * hh as u32));
        // ---- in numbers: how far each picture is from the one before it, against its neighbours: what is over them is no motion but a change
        let mut q: Vec<f64> = reihe.iter().map(|r| r.1[1]).collect();
        q.sort_unstable_by(f64::total_cmp);
        let mut mal: Vec<(f64, f64, usize)> = (6..reihe.len().saturating_sub(6)).map(|i| {
            let mut m: Vec<f64> = (i - 6..=i + 6).filter(|j| *j != i).map(|j| reihe[j].1[1]).collect();
            m.sort_unstable_by(f64::total_cmp);
            (reihe[i].1[1] / m[6].max(0.7), reihe[i].1[1] - m[6], i)
        }).collect();
        mal.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let ueber: f64 = mal.iter().map(|m| m.1.max(0.0)).filter(|m| *m > 0.7).sum();
        out(&format!("  {name}: {} Schritte, der mittlere {:.2} (das schlimmste Hundertstel des Bilds, Stufen von 255); Sprünge über dem Doppelten der Nachbarn: {}, zusammen {ueber:.0} Stufen; die größten: {}\n", reihe.len(), q[q.len() / 2], mal.iter().filter(|m| m.0 > 2.0).count(), mal.iter().take(6).map(|m| format!("{:.1}-mal (+{:.1}) in {:.0} m", m.0, m.1, reihe[m.2].0)).collect::<Vec<_>>().join(", ")));
        if crate::flag("--reihe") {
            for (hoch, u) in &reihe {
                out(&format!("    {hoch:7.1} m  {:.3}  {:.3}\n", u[0], u[1]));
            }
        }
    }
    Ok(fehler)
}
