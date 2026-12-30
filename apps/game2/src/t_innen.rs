// t_innen -- (the region) its buildings from inside and what grows about them: game2 --test landstrich --teil innenbild
//
//   dach         over every place of every room is a ceiling or a roof, as one sees it from there: every church, every building with a room under its
//                roof and more than one wing or dormers, some of all others (--alles: all of them; --jedes N: every Nth)
//   bewuchs      nothing grows in the rooms, on steps and drives; before the walls it grows up to them (--gras-im-haus: to see it fail)
//   rasen        lawns are green but for beds along walls and fences (--flecken: to see it fail)
//   wohnungen    the rooms of flats are rooms, no halls
//   decken       in shelled buildings nothing that fell onto a floor comes out of the whole ceiling below it (--holz-schief: to see it fail)

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::zerstoerung::werk::{self, Werk};
use game2_core::zerstoerung::HausNr;
use landstrich::aufbau::{Fuell, Raumart, Rolle};
use landstrich::typen::{merkmal, Haus, Hausart};
use render3d::GROUND_KINDS;

use crate::bild_land::haeuser::form::Bauplatz;
use crate::bild_land::haeuser::truemmer::{self, Lage};
use crate::bild_land::haeuser::schnitt::{self, Blaetter};
use crate::bild_land::haeuser::zellen;
use crate::bild_land::grund::W_ACKER;
use crate::bild_land::karte::malen::{S_ERDE, S_RASEN};
use crate::bild_land::karte::{garten, malen, probe};
use crate::bild_land::Welt;

pub fn run(c: &mut crate::Ctx, land: Land) {
    let w = Welt::neu(land.0);
    // (`--was dach,decken`: only these)
    let was = crate::arg("--was");
    let dran = |n: &str| was.as_deref().is_none_or(|w| w.split(',').any(|w| w == n));
    if dran("dach") {
        dach_dicht(c, &w, land);
    }
    if dran("bewuchs") {
        bewuchs(c, &w, land);
    }
    if dran("rasen") {
        rasen(c, &w, land);
    }
    if dran("wohnungen") {
        wohnungen(c, land);
    }
    if dran("decken") {
        durch_die_decke(c, &w, land);
    }
}

/// every Nth building (--alles: all; --nur PLACE/HOUSE,..: only these), besides all for which `immer` holds
fn auswahl(land: Land, je: usize, immer: &dyn Fn(&Haus) -> bool) -> Vec<HausNr> {
    if let Some(v) = crate::arg("--nur") {
        return v.split(',').filter_map(|a| a.split_once('/').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).collect();
    }
    let je = crate::arg("--jedes").and_then(|s| s.parse().ok()).unwrap_or(if crate::flag("--alles") { 1 } else { je });
    let mut v = Vec::new();
    let mut nummer = 0usize;
    for (n, o) in land.0.orte.iter().enumerate() {
        for (k, h) in o.bestand.haeuser.iter().enumerate() {
            let nr = (n as u16, k as u32);
            if h.art == Hausart::Ruine || !werk::bricht(land, nr) {
                continue;
            }
            nummer += 1;
            if nummer % je == 0 || immer(h) {
                v.push(nr);
            }
        }
    }
    v
}

fn liste() -> usize {
    if crate::flag("--lang") { 40 } else { 3 }
}

/// how many places of a building's rooms are looked at, over how many of them one sees the sky; the first few of these
fn himmel(w: &Welt, land: Land, nr: HausNr) -> (usize, usize, String) {
    let (o, k) = (nr.0 as usize, nr.1 as usize);
    let ort = &land.0.orte[o];
    let h = &ort.bestand.haeuser[k];
    let um = [(ort.x + h.x) as f64, (ort.z + h.z) as f64];
    let werk = Werk::neu(land, nr);
    let mut p = Bauplatz::sparsam(um, zellen::KLEIN[0]);
    let _ = truemmer::haus(w, &mut p, &werk, Lage { innen: true, betreten: true, leer: true, ..Lage::default() });
    let null = truemmer::null(w, um, o, k);
    // ---- the places: five by five of each room, a metre over its floor
    struct Stelle {
        p: [f32; 3],
        raum: usize,
        zu: bool,
    }
    let mut v: Vec<Stelle> = Vec::new();
    for (n, r) in werk.a.raeume.iter().enumerate() {
        let t = &werk.trakte[r.trakt as usize];
        let rund = t.hat(merkmal::RUND);
        for i in 0..25 {
            // (none right under a ridge: there two slopes end, each a hair before the other)
            let f = [(i % 5) as f32 * 0.233 + 0.027, (i / 5) as f32 * 0.231 + 0.031];
            let (a, b) = (r.von.0 + (r.bis.0 - r.von.0) * f[0], r.von.1 + (r.bis.1 - r.von.1) * f[1]);
            // (a round wing's room is a square of its plan)
            let weit = 0.5 * t.breit.min(t.tief) - 0.6;
            if rund && a * a + b * b > weit * weit {
                continue;
            }
            v.push(Stelle { p: [null[0] + t.x - t.hin.1 * a + t.hin.0 * b, null[1] + r.unten + 1.0f32.min(0.4 * (r.oben - r.unten)), null[2] + t.z + t.hin.0 * a + t.hin.1 * b], raum: n, zu: false });
        }
    }
    // ---- the faces one sees from below
    let grenzen = v.iter().fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |g, s| [g[0].min(s.p[0]), g[1].max(s.p[0]), g[2].min(s.p[2]), g[3].max(s.p[2])]);
    for (_, m) in &p.teile {
        for t in m.3.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.0[i as usize]);
            let (x, z) = ([a[0].min(b[0]).min(c[0]), a[0].max(b[0]).max(c[0])], [a[2].min(b[2]).min(c[2]), a[2].max(b[2]).max(c[2])]);
            if x[0] > grenzen[1] || x[1] < grenzen[0] || z[0] > grenzen[3] || z[1] < grenzen[2] {
                continue;
            }
            // (twice its size seen from above: positive where it looks down)
            let quer = |p: [f32; 3], q: [f32; 3], r: [f32; 2]| (q[0] - p[0]) * (r[1] - p[2]) - (q[2] - p[2]) * (r[0] - p[0]);
            let flaeche = quer(a, b, [c[0], c[2]]);
            if flaeche < 1e-5 {
                continue;
            }
            for s in v.iter_mut().filter(|s| !s.zu && s.p[0] >= x[0] && s.p[0] <= x[1] && s.p[2] >= z[0] && s.p[2] <= z[1]) {
                let q = [s.p[0], s.p[2]];
                let f = [quer(b, c, q), quer(c, a, q), quer(a, b, q)].map(|f| f / flaeche);
                s.zu = f.iter().all(|f| *f > -1e-3) && f[0] * a[1] + f[1] * b[1] + f[2] * c[1] > s.p[1];
            }
        }
    }
    let offen: Vec<&Stelle> = v.iter().filter(|s| !s.zu).collect();
    let mut wo = String::new();
    for s in offen.iter().take(3) {
        let r = &werk.a.raeume[s.raum];
        // (how far it is open about there: across, along the wing)
        let hin = werk.trakte[r.trakt as usize].hin;
        let weit = |d: (f32, f32)| (0..60).map(|i| 0.01 * (1 + i * i / 3) as f32).take_while(|l| !oben_zu(&p.teile, [s.p[0] + d.0 * l, s.p[1], s.p[2] + d.1 * l])).last().unwrap_or(0.0);
        let q = [(-hin.1, hin.0), (hin.1, -hin.0), hin, (-hin.0, -hin.1)].map(weit);
        wo += &format!(" [Raum {} {:?} Trakt {} bei {:.1} {:.1} {:.1}, offen {:.2} + {:.2} x {:.2} + {:.2}]", s.raum, r.art, r.trakt, s.p[0] - null[0], s.p[1] - null[1], s.p[2] - null[2], q[0], q[1], q[2], q[3]);
    }
    (v.len(), offen.len(), wo)
}

/// is there a face over a place that looks down at it
fn oben_zu(teile: &[(crate::bild_land::Stoff, crate::bild_weite::Netz)], p: [f32; 3]) -> bool {
    teile.iter().any(|(_, m)| m.3.chunks_exact(3).any(|t| {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.0[i as usize]);
        let quer = |p: [f32; 3], q: [f32; 3], r: [f32; 3]| (q[0] - p[0]) * (r[2] - p[2]) - (q[2] - p[2]) * (r[0] - p[0]);
        let flaeche = quer(a, b, c);
        flaeche > 1e-5 && {
            let f = [quer(b, c, p), quer(c, a, p), quer(a, b, p)].map(|f| f / flaeche);
            f.iter().all(|f| *f > -1e-3) && f[0] * a[1] + f[1] * b[1] + f[2] * c[1] > p[1]
        }
    }))
}

fn dach_dicht(c: &mut crate::Ctx, w: &Welt, land: Land) {
    let l = land.0;
    let t0 = plat::time_us();
    let haeuser = auswahl(land, 80, &|h| matches!(h.art, Hausart::Kirche | Hausart::Kapelle | Hausart::Kloster));
    #[derive(Default)]
    struct Zahl {
        haeuser: usize,
        offen: usize,
        stellen: usize,
        himmel: usize,
        wo: Vec<(usize, HausNr, String)>,
    }
    let alle: rt::sync::SpinLock<BTreeMap<String, Zahl>> = rt::sync::SpinLock::new(BTreeMap::new());
    let _ = plat::parallel_for(haeuser.len(), &|i, _| {
        let nr = haeuser[i];
        let (n, offen, wo) = himmel(w, land, nr);
        let art = l.orte[nr.0 as usize].bestand.haeuser[nr.1 as usize].art;
        let mut a = alle.lock();
        let e = a.entry(format!("{art:?}")).or_default();
        (e.haeuser, e.stellen, e.himmel, e.offen) = (e.haeuser + usize::from(n > 0), e.stellen + n, e.himmel + offen, e.offen + usize::from(offen > 0));
        if offen > 0 {
            e.wo.push((offen, nr, wo));
        }
    });
    let mut alle = core::mem::take(&mut *alle.lock());
    let summe = |f: &dyn Fn(&Zahl) -> usize| alle.values().map(f).sum::<usize>();
    let (haeuser, offen, stellen, himmel) = (summe(&|z| z.haeuser), summe(&|z| z.offen), summe(&|z| z.stellen), summe(&|z| z.himmel));
    c.note(&format!("Dach von innen: {haeuser} Häuser mit Räumen, {stellen} Stellen; über {himmel} Stellen in {offen} Häusern sieht man den Himmel ({:.1} s)", (plat::time_us() - t0) as f64 / 1e6));
    for (a, z) in alle.iter_mut().filter(|z| z.1.offen > 0) {
        z.wo.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let wo = z.wo.iter().take(liste()).map(|w| format!("{}/{} ({}){}", w.1 .0, w.1 .1, w.0, w.2)).collect::<Vec<_>>().join("; ");
        c.note(&format!("  {a}: {} von {} Häusern, {} von {} Stellen: {wo}", z.offen, z.haeuser, z.himmel, z.stellen));
    }
    c.check(himmel * 2000 <= stellen, || format!("über {himmel} von {stellen} Stellen in Räumen fehlt Dach oder Decke"));
}

/// so wide is a texel of the level that says what grows (render3d plants.wgsl plant_map), of its kinds
const JE: f64 = 0.125;

/// how much grows at a place, as the plants ask the map: between the four kinds' texels about it
fn wuchs(kacheln: &mut BTreeMap<[i64; 2], Vec<[u8; 4]>>, w: &Welt, t: &crate::bild_land::karte::farben::Toene, x: f64, z: f64) -> f32 {
    let n = GROUND_KINDS as i64;
    let floor = |v: f64| { let k = v as i64; if (k as f64) > v { k - 1 } else { k } };
    let (u, v) = (x / (2.0 * JE) - 0.5, z / (2.0 * JE) - 0.5);
    let (i, k) = (floor(u), floor(v));
    let (s, q) = ((u - i as f64) as f32, (v - k as f64) as f32);
    let mut an = |i: i64, k: i64| {
        let nr = [i.div_euclid(n), k.div_euclid(n)];
        let was = kacheln.entry(nr).or_insert_with(|| malen::malen(w, t, JE, nr).was);
        let q = was[(k.rem_euclid(n) * n + i.rem_euclid(n)) as usize];
        if q[1] == W_ACKER { 0.0 } else { q[2] as f32 / 255.0 }
    };
    (an(i, k) * (1.0 - s) + an(i + 1, k) * s) * (1.0 - q) + (an(i, k + 1) * (1.0 - s) + an(i + 1, k + 1) * s) * q
}

fn bewuchs(c: &mut crate::Ctx, w: &Welt, land: Land) {
    let l = land.0;
    let t0 = plat::time_us();
    // (houses by themselves in a village or outside: there the meadow comes up to the walls)
    let haeuser = auswahl(land, 300, &|h| h.art == Hausart::Bauernhaus && h.wurf % 32 == 0);
    let toene = probe::toene();
    // (places in rooms, with grass; on steps, drives, porches, with grass; before walls where a stride farther out it grows, where it does)
    let zahl = rt::sync::SpinLock::new([0usize; 6]);
    let wo: rt::sync::SpinLock<Vec<(usize, HausNr)>> = rt::sync::SpinLock::new(Vec::new());
    let _ = plat::parallel_for(haeuser.len(), &|n, _| {
        let nr = haeuser[n];
        let ort = &l.orte[nr.0 as usize];
        let h = &ort.bestand.haeuser[nr.1 as usize];
        let mut kacheln = BTreeMap::new();
        let mut z = [0usize; 6];
        let a = Werk::neu(land, nr);
        for r in a.a.raeume.iter().filter(|r| r.unten < 0.5) {
            let t = &a.trakte[r.trakt as usize];
            for i in 0..36 {
                let f = [(i % 6) as f32 / 5.0, (i / 6) as f32 / 5.0];
                let (p, q) = (r.von.0 + (r.bis.0 - r.von.0) * f[0], r.von.1 + (r.bis.1 - r.von.1) * f[1]);
                if t.hat(merkmal::RUND) && p * p + q * q > 0.2 * t.breit * t.breit {
                    continue;
                }
                let e = (ort.x + t.x - t.hin.1 * p + t.hin.0 * q, ort.z + t.z + t.hin.0 * p + t.hin.1 * q);
                z[0] += 1;
                z[1] += usize::from(wuchs(&mut kacheln, w, &toene, e.0 as f64, e.1 as f64) > 0.02);
            }
        }
        let platten = garten::platten(w, nr);
        for p in platten.iter() {
            let m = p.iter().fold((0.0, 0.0), |s, q| (s.0 + 0.25 * q.0, s.1 + 0.25 * q.1));
            for q in [(0usize, 0.0f32), (0, 0.6), (1, 0.6), (2, 0.6), (3, 0.6)] {
                let e = (m.0 + (p[q.0].0 - m.0) * q.1, m.1 + (p[q.0].1 - m.1) * q.1);
                z[2] += 1;
                z[3] += usize::from(wuchs(&mut kacheln, w, &toene, e.0 as f64, e.1 as f64) > 0.02);
            }
        }
        // ---- right before its walls, a stride farther out
        for t in ort.bestand.teile(h).iter().filter(|t| t.ab < 0.05 && !t.hat(merkmal::RUND)) {
            for seite in 0..4 {
                let q = landstrich::kirchenbau::wand(t, seite);
                for k in 0..(2.0 * q.halb) as usize {
                    let a = -q.halb + 0.5 + k as f32;
                    let mut an = |weit: f32| { let p = q.ort(a, weit); wuchs(&mut kacheln, w, &toene, (ort.x + p.0) as f64, (ort.z + p.1) as f64) };
                    if an(1.3) > 0.5 && an(0.8) > 0.5 {
                        z[4] += 1;
                        z[5] += usize::from(an(0.35) > 0.35);
                    }
                }
            }
        }
        let mut alle = zahl.lock();
        for k in 0..6 {
            alle[k] += z[k];
        }
        if z[1] + z[3] > 0 {
            wo.lock().push((z[1] + z[3], nr));
        }
    });
    let z = *zahl.lock();
    let mut v = core::mem::take(&mut *wo.lock());
    v.sort_unstable_by(|a, b| b.cmp(a));
    let orte = v.iter().take(liste()).map(|q| format!("{:?} {}/{} ({})", l.orte[q.1 .0 as usize].bestand.haeuser[q.1 .1 as usize].art, q.1 .0, q.1 .1, q.0)).collect::<Vec<_>>().join(", ");
    c.note(&format!("Bewuchs: {} Häuser; in Räumen wächst es an {} von {} Stellen, auf Stufen und Auffahrten an {} von {}, in {} Häusern: {orte}; vor den Wänden, wo es wächst, bis an sie heran an {} von {} ({:.1} s)", haeuser.len(), z[1], z[0], z[3], z[2], v.len(), z[5], z[4], (plat::time_us() - t0) as f64 / 1e6));
    c.check(z[0] > 1000 && z[1] * 2000 <= z[0], || format!("an {} von {} Stellen wächst es durch den Fußboden: {orte}", z[1], z[0]));
    c.check(z[3] * 50 <= z[2], || format!("an {} von {} Stellen wächst es durch Stufen und Auffahrten: {orte}", z[3], z[2]));
    c.check(z[4] > 200 && z[5] * 10 >= z[4] * 9, || format!("nur an {} von {} Stellen reicht das Gras bis an die Wand", z[5], z[4]));
}

fn rasen(c: &mut crate::Ctx, w: &Welt, land: Land) {
    use landstrich::typen::Grund;
    let l = land.0;
    let t0 = plat::time_us();
    let mut gaerten: Vec<(usize, usize)> = Vec::new();
    for (o, ort) in l.orte.iter().enumerate() {
        gaerten.extend(ort.bestand.flaechen.iter().enumerate().filter(|f| matches!(f.1.art, Grund::Garten | Grund::Park) && f.1.ecken.len() > 2).map(|f| (o, f.0)));
    }
    let je = (gaerten.len() / 250).max(1);
    let gaerten: Vec<(usize, usize)> = gaerten.into_iter().step_by(je).collect();
    let toene = probe::toene();
    // (places of lawns, bare ones far from walls and fences, beds)
    let zahl = rt::sync::SpinLock::new([0usize; 3]);
    let meiste = rt::sync::SpinLock::new((0usize, 0i32, 0i32));
    let wo: rt::sync::SpinLock<Vec<(usize, usize, usize, [f64; 2])>> = rt::sync::SpinLock::new(Vec::new());
    let _ = plat::parallel_for(gaerten.len(), &|n, _| {
        let (o, nr) = gaerten[n];
        let ort = &l.orte[o];
        let b = &ort.bestand;
        let f = &b.flaechen[nr];
        const JE: f64 = 0.25;
        let m = landstrich::geo::schwerpunkt(&f.ecken);
        let weit = JE * render3d::GROUND_TILE as f64;
        let kachel = [(ort.x + m.0) as f64, (ort.z + m.1) as f64].map(|v| { let k = (v / weit) as i64; if k as f64 > v / weit { k - 1 } else { k } });
        let bild = malen::malen(w, &toene, JE, kachel);
        let null = kachel.map(|k| k as f64 * weit);
        let nahe = |k: &[(f32, f32)]| { let q = landstrich::geo::kasten(k); let (x, z) = ((null[0] - ort.x as f64) as f32, (null[1] - ort.z as f64) as f32); q[2] > x - 3.0 && q[0] < x + weit as f32 + 3.0 && q[3] > z - 3.0 && q[1] < z + weit as f32 + 3.0 };
        let andere: Vec<_> = b.flaechen[nr + 1..].iter().filter(|f| nahe(&f.ecken)).collect();
        let zaeune: Vec<_> = b.zaeune.iter().filter(|z| nahe(&z.punkte)).collect();
        let teile: Vec<_> = b.haeuser.iter().flat_map(|h| b.teile(h)).filter(|t| t.ab < 0.5 && nahe(&[t.ecke(-1.0, -1.0), t.ecke(1.0, 1.0), t.ecke(-1.0, 1.0), t.ecke(1.0, -1.0)])).collect();
        let mut z = [0usize; 3];
        for i in (0..128 * 128usize).step_by(3) {
            let (x, y) = (i % 128, i / 128);
            let p = ((null[0] + JE * (x as f64 + 0.5) - ort.x as f64) as f32, (null[1] + JE * (y as f64 + 0.5) - ort.z as f64) as f32);
            let art = bild.was[y / 2 * GROUND_KINDS + x / 2][0];
            if !matches!(art, S_RASEN | S_ERDE) || !landstrich::geo::drin(&f.ecken, p.0, p.1) || andere.iter().any(|f| landstrich::geo::drin(&f.ecken, p.0, p.1)) {
                continue;
            }
            let q = bild.farbe[i];
            // (a bed is leaves for the most part: what its ground is counts as well)
            let braun = q[0] > q[1] || art == S_ERDE;
            z[0] += 1;
            if !braun {
                continue;
            }
            let am_haus = teile.iter().any(|t| { let (u, v) = t.innen(p.0, p.1); u.abs() < 0.5 * t.breit + 1.6 && v.abs() < 0.5 * t.tief + 1.6 });
            let am_zaun = || zaeune.iter().any(|z| z.punkte.windows(2).any(|w| {
                let (d, e) = ((w[1].0 - w[0].0, w[1].1 - w[0].1), (p.0 - w[0].0, p.1 - w[0].1));
                let t = ((d.0 * e.0 + d.1 * e.1) / (d.0 * d.0 + d.1 * d.1).max(1e-3)).clamp(0.0, 1.0);
                let r = (e.0 - t * d.0, e.1 - t * d.1);
                r.0 * r.0 + r.1 * r.1 < 2.0 * 2.0
            }));
            z[if am_haus || am_zaun() { 2 } else { 1 }] += 1;
        }
        let mut g = zahl.lock();
        for k in 0..3 { g[k] += z[k]; }
        let mut m1 = meiste.lock();
        *m1 = (*m1).max((z[2], (ort.x + m.0) as i32, (ort.z + m.1) as i32));
        if z[1] > 0 {
            wo.lock().push((z[1], o, nr, [(ort.x + m.0) as f64, (ort.z + m.1) as f64]));
        }
    });
    let (z, beste) = (*zahl.lock(), *meiste.lock());
    let mut v = core::mem::take(&mut *wo.lock());
    v.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let orte = v.iter().take(liste()).map(|q| format!("{} bei {:.0}, {:.0} ({})", l.orte[q.1].name, q.3[0], q.3[1], q.0)).collect::<Vec<_>>().join(", ");
    c.note(&format!("Rasen: {} Gärten und Parks, {} Stellen; Beete an {} (die meisten um {}, {}), kahle Flecken fern von Wand und Zaun an {} in {} davon: {orte} ({:.1} s)", gaerten.len(), z[0], z[2], beste.1, beste.2, z[1], v.len(), (plat::time_us() - t0) as f64 / 1e6));
    c.check(z[0] > 10000 && z[1] * 500 <= z[0] && z[2] * 200 > z[0], || format!("an {} von {} Stellen in Gärten und Parks liegen Flecken im Rasen, Beete an {}: {orte}", z[1], z[0], z[2]));
}

fn wohnungen(c: &mut crate::Ctx, land: Land) {
    let l = land.0;
    let hoch = |h: &Haus| matches!(h.art, Hausart::Hochhaus | Hausart::Punkthaus | Hausart::Plattenbau);
    let wohnt = |h: Hausart| { use Hausart as H; matches!(h, H::Wohnhaus | H::Doppelhaus | H::Reihenhaus | H::Stadthaus | H::Villa | H::Mehrfamilienhaus | H::Zeile | H::Punkthaus | H::Plattenbau | H::Hochhaus | H::Bauernhaus | H::Forsthaus) };
    let haeuser: Vec<HausNr> = auswahl(land, 25, &hoch).into_iter().filter(|nr| wohnt(l.orte[nr.0 as usize].bestand.haeuser[nr.1 as usize].art)).collect();
    // (buildings, those with a hall, rooms, halls, their area together, the largest (dm2), without a way out)
    let alle: rt::sync::SpinLock<BTreeMap<String, ([usize; 6], Vec<(usize, HausNr)>)>> = rt::sync::SpinLock::new(BTreeMap::new());
    let _ = plat::parallel_for(haeuser.len(), &|n, _| {
        let nr = haeuser[n];
        let a = Werk::neu(land, nr);
        let mut z = [1usize, 0, 0, 0, 0, 0];
        for r in a.a.raeume.iter().filter(|r| matches!(r.art, Raumart::Wohnen | Raumart::Schlafen | Raumart::Kueche | Raumart::Bad)) {
            let q = (100.0 * (r.bis.0 - r.von.0) * (r.bis.1 - r.von.1)) as usize;
            (z[2], z[4], z[5]) = (z[2] + 1, z[4] + q, z[5].max(q));
            z[3] += usize::from(q > 5000);
        }
        z[1] = usize::from(z[3] > 0);
        let mut alle = alle.lock();
        let e = alle.entry(format!("{:?}", l.orte[nr.0 as usize].bestand.haeuser[nr.1 as usize].art)).or_default();
        for k in 0..5 {
            e.0[k] += z[k];
        }
        e.0[5] = e.0[5].max(z[5]);
        if z[3] > 0 {
            e.1.push((z[5], nr));
        }
    });
    let mut alle = core::mem::take(&mut *alle.lock());
    let (mut raeume, mut saele) = (0, 0);
    for (a, (z, wo)) in &mut alle {
        wo.sort_unstable_by(|a, b| b.cmp(a));
        (raeume, saele) = (raeume + z[2], saele + z[3]);
        c.note(&format!("Wohnungen {a}: {} Häuser, {} Räume, im Mittel {:.1} m², der größte {:.0} m²; über 50 m²: {} in {} Häusern {}", z[0], z[2], z[4] as f32 / 100.0 / z[2].max(1) as f32, z[5] as f32 / 100.0, z[3], z[1], wo.iter().take(liste()).map(|q| format!("{}/{} ({} m²)", q.1 .0, q.1 .1, q.0 / 100)).collect::<Vec<_>>().join(", ")));
    }
    c.check(raeume > 500 && saele * 100 <= raeume, || format!("{saele} von {raeume} Wohnräumen sind Säle über 50 m²"));
}

fn durch_die_decke(c: &mut crate::Ctx, w: &Welt, land: Land) {
    let l = land.0;
    let t0 = plat::time_us();
    let haeuser = if crate::arg("--nur").is_some() { auswahl(land, 1, &|_| false) } else {
        // (some of each kind that has floors)
        let mut je: BTreeMap<String, usize> = BTreeMap::new();
        let mut v = auswahl(land, 7, &|_| false);
        v.retain(|nr| {
            let (o, h) = (&l.orte[nr.0 as usize], &l.orte[nr.0 as usize].bestand.haeuser[nr.1 as usize]);
            // (a car park's ramps go through its decks)
            if h.art == Hausart::Parkhaus {
                return false;
            }
            let n = je.entry(format!("{:?}", h.art)).or_default();
            *n += usize::from(o.bestand.teile(h).iter().any(|t| t.geschosse > 1));
            *n > 0 && *n <= 9
        });
        v
    };
    // (buildings that broke, triangles that go through whole floors, of how many)
    let zahl = rt::sync::SpinLock::new([0usize; 3]);
    let wo: rt::sync::SpinLock<Vec<(usize, HausNr, String)>> = rt::sync::SpinLock::new(Vec::new());
    let _ = plat::parallel_for(haeuser.len(), &|n, _| {
        let nr = haeuser[n];
        let (o, k) = (nr.0 as usize, nr.1 as usize);
        let ort = &l.orte[o];
        let h = &ort.bestand.haeuser[k];
        let um = [(ort.x + h.x) as f64, (ort.z + h.z) as f64];
        let z = crate::t_truemmer::beschuss(land, &[nr], ["3", "7", "12b", "8x25"][n % 4]);
        let Some(s) = z.haus(nr) else { return };
        let werk = schnitt::geerdet(Werk::mit(land, nr, Some(s)));
        let mut p = Bauplatz::sparsam(um, zellen::KLEIN[0]);
        let _ = truemmer::haus(w, &mut p, &werk, Lage { betreten: true, leer: true, ..Lage::von(land, nr, s, true) });
        let bl = Blaetter::neu(&werk, truemmer::null(w, um, o, k), None);
        let decken: Vec<&schnitt::Blatt> = bl.v.iter().filter(|b| b.t.rolle == Rolle::Decke && b.e.n[1].abs() > 0.99 && b.e.o[1] - bl.null[1] > 1.5).collect();
        let waende: Vec<&schnitt::Blatt> = bl.v.iter().filter(|b| b.e.n[1].abs() < 0.99).collect();
        let (mut durch, mut alle, mut stellen) = (0usize, 0usize, String::new());
        for (stoff, m) in &p.teile {
            for (nr3, d) in m.3.chunks_exact(3).enumerate() {
                let e = [d[0], d[1], d[2]].map(|i| m.0[i as usize]);
                let (lo, hi) = (e[0][1].min(e[1][1]).min(e[2][1]), e[0][1].max(e[1][1]).max(e[2][1]));
                alle += 1;
                for b in &decken {
                    let dick = b.t.dick[0] + b.t.dick[1];
                    let oben = if b.e.n[1] > 0.0 { b.e.o[1] } else { b.e.o[1] + dick };
                    if hi < oben + 0.03 || lo > oben - dick - 0.04 {
                        continue;
                    }
                    // (where it goes through the floor's middle)
                    let y = oben - 0.5 * dick;
                    let mut q = [0.0f32; 3];
                    let mut n = 0.0f32;
                    for (a, c) in [(e[0], e[1]), (e[1], e[2]), (e[2], e[0])] {
                        if (a[1] - y) * (c[1] - y) < 0.0 {
                            let t = (y - a[1]) / (c[1] - a[1]);
                            for i in 0..3 { q[i] += a[i] + (c[i] - a[i]) * t; }
                            n += 1.0;
                        }
                    }
                    if n < 1.5 {
                        continue;
                    }
                    let q = q.map(|v| v / n);
                    let r = [q[0] - b.e.o[0], q[2] - b.e.o[2]];
                    let (x, z) = (r[0] * b.e.u[0] + r[1] * b.e.u[2], r[0] * b.e.v[0] + r[1] * b.e.v[2]);
                    let heil = [-0.2f32, 0.0, 0.2].iter().all(|a| [-0.2f32, 0.0, 0.2].iter().all(|c| {
                        let (x, z) = (x + a, z + c);
                        x > 0.0 && z > 0.0 && x < b.l[0] && z < b.l[1] && { let (i, j) = b.kern.kachel(x, z); b.kern.an(i as i32, j as i32) == schnitt::Feld::Da && werk.a.fuell[b.t.nr(i, j)] == Fuell::Stoff }
                    }));
                    // (walls, chimneys, roofs stand on through a floor)
                    let an_wand = || waende.iter().any(|w| {
                        let d = [0, 1, 2].map(|i| q[i] - w.e.o[i]);
                        let an = |v: [f32; 3]| (0..3).map(|i| v[i] * d[i]).sum::<f32>();
                        let (a, c, t) = (an(w.e.u), an(w.e.v), an(w.e.n));
                        // (a chimney's sheet is what of it stands over the roof: its shaft goes down from there)
                        let c = if w.t.rolle == Rolle::Kamin { c.max(0.0) } else { c };
                        a > -0.3 && c > -0.6 && a < w.l[0] + 0.3 && c < w.l[1] + 0.6 && t < 0.35 && t > -0.35 - w.t.dick[0] - w.t.dick[1]
                    });
                    if heil && !an_wand() {
                        durch += 1;
                        if durch < 6 {
                            // (all of the thing: what was drawn right before and after it and touches it)
                            let (mut u, mut o) = (e[0], e[0]);
                            for um in [&mut m.3.chunks_exact(3).skip(nr3).take(400) as &mut dyn Iterator<Item = &[u32]>, &mut m.3[..3 * nr3].chunks_exact(3).rev().take(400)] {
                                for t in um {
                                    let t = [t[0], t[1], t[2]].map(|i| m.0[i as usize]);
                                    if !(0..3).all(|k| t.iter().any(|p| p[k] < o[k] + 0.05) && t.iter().any(|p| p[k] > u[k] - 0.05)) {
                                        break;
                                    }
                                    for p in t { for k in 0..3 { u[k] = u[k].min(p[k]); o[k] = o[k].max(p[k]); } }
                                }
                            }
                            let y0 = bl.null[1];
                            stellen += &format!(" [{:?} {:.3?} {:.2} x {:.2} x {:.2} bei {:.1} {:.1}, von {:.2} bis {:.2} über dem Boden, Decke {:.2} dick {dick:.2} {:?}]", (stoff.0, stoff.1), m.2[d[0] as usize], o[0] - u[0], o[1] - u[1], o[2] - u[2], q[0], q[2], u[1] - y0, o[1] - y0, oben - y0, b.t.bauart);
                        }
                    }
                }
            }
        }
        let mut g = zahl.lock();
        *g = [g[0] + 1, g[1] + durch, g[2] + alle];
        if durch > 0 {
            wo.lock().push((durch, nr, stellen));
        }
    });
    let z = *zahl.lock();
    let mut v = core::mem::take(&mut *wo.lock());
    v.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    for q in v.iter().take(liste()) {
        c.note(&format!("  durch heile Decken: {:?} {}/{}: {}{}", l.orte[q.1 .0 as usize].bestand.haeuser[q.1 .1 as usize].art, q.1 .0, q.1 .1, q.0, q.2));
    }
    c.note(&format!("Decken nach Treffern: {} Häuser, in {} gehen {} von {} Dreiecken durch heile Decken ({:.1} s)", z[0], v.len(), z[1], z[2], (plat::time_us() - t0) as f64 / 1e6));
    c.check(z[0] > 40 && v.len() * 50 <= z[0], || format!("in {} von {} beschossenen Häusern ragt etwas durch heile Decken", v.len(), z[0]));
}
