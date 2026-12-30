// t_gefecht_bilder -- (the region) game2 --landstrich-bilder DIR --nur gefecht_..: the battle for a town (game2_core feuerauftrag.rs)
//
//   gefecht_stufen   the same places before it and after 200, 2 000, 20 000 hits (--stufen A,B,..): from the air, over the roofs, in two streets, from the guns
//   gefecht_stunde   an hour of it as it goes in the game: the guns drive forward, fire, the hits in the town, the same places after --minuten (60)
//   gefecht_wald     a wood that weeks of shells fell into: from 2 000 m, 1 100 m, 300 m, 60 m, from inside it
//   gefecht_start    what one sees first in the game: at the edge, in the middle, beside the guns; the town untouched, after days, after weeks
//   gefecht_messen   what a tick and a frame cost while salvos come down in the dense town (--minuten: how long it goes on)
//
// --vorher N: so many hits before the hour or the measurement begins

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::feuerauftrag::{gefechtsstadt, haelften, vorkampf, Netz, Tut};
use game2_core::flugplatz::Land;
use game2_core::gefecht::Was;
use game2_core::munster::Gelaende;
use game2_core::spiel::Eingabe;
use game2_core::startplatz::Startplatz;
use game2_core::uhren::{self, Uhr};
use physics::math::sqrt;
use physics::{CharacterState, Vec3};

use crate::bilder::Studio;
use crate::out;
use crate::t_jet_bilder::{zeit, Foto};

const NICHTS: Eingabe = crate::t_jet::NICHTS;

type P = [f64; 2];

fn weit(a: P, b: P) -> f64 {
    let (x, z) = (a[0] - b[0], a[1] - b[1]);
    sqrt(x * x + z * z)
}

/// a place to take a picture from: its name, the eye, what it looks at, how wide
type Blick = (&'static str, Vec3, Vec3, f64);

/// the places the pictures are taken from: the same before and after
fn blicke(g: &Gelaende, land: Land, ort: usize) -> Result<Vec<Blick>, String> {
    let o = &land.0.orte[ort];
    let (m, r) = ([o.x as f64, o.z as f64], o.gebaut() as f64);
    let h = haelften(land, ort).ok_or("keine Hälften")?;
    let hoch = |p: P, y: f64| Vec3::new(p[0], g.hoehe(p[0], p[1]) + y, p[1]);
    let mut v = alloc::vec![("luft", hoch([m[0] - 0.95 * r, m[1] + 0.75 * r], 0.42 * r), hoch(m, 0.0), 58.0), ("daecher", hoch([h[0].0[0] - 150.0, h[0].0[1] + 130.0], 62.0), hoch(h[0].0, 4.0), 60.0)];
    // ---- two streets with houses on both sides, one in each half: along them at a man's height
    let netz = Netz::neu(land, m, r + 300.0);
    for (name, q) in [("strasse_a", h[0].0), ("strasse_b", h[1].0)] {
        let mut best: Option<(f64, Vec3, Vec3)> = None;
        for i in 0..netz.strassen.zahl() {
            let (p, lang) = netz.strassen.strasse(i);
            if lang < 55.0 || p.len() < 4 || weit(p[p.len() / 2], q) > 0.45 * r {
                continue;
            }
            // (straight, houses beside it)
            let (a, b) = (p[1], p[p.len() - 2]);
            let gerade = weit(p[0], p[p.len() - 1]) / lang;
            let haeuser: usize = p.iter().map(|w| land.0.ortskorb.an(w[0] as f32, w[1] as f32).iter().map(|&n| land.0.orte[n as usize].haeuser_bei(w[0] as f32, w[1] as f32).len()).sum::<usize>()).sum::<usize>() / p.len();
            let wert = haeuser as f64 * gerade - 0.01 * weit(p[p.len() / 2], q);
            if gerade > 0.9 && best.as_ref().is_none_or(|b| wert > b.0) {
                best = Some((wert, hoch(a, 1.9), hoch(b, 4.0)));
            }
        }
        if let Some((_, a, b)) = best {
            v.push((name, a, b, 66.0));
        }
    }
    // ---- the trees beside its houses: from 300 m, from 30 m, from 6 m
    v.push(("fern", hoch([h[0].0[0] - 235.0, h[0].0[1] + 186.0], 42.0), hoch(h[0].0, 2.0), 40.0));
    let frei = |a: P, b: P| (0..=30).all(|k| { let t = k as f64 / 30.0; land.0.dach((a[0] + (b[0] - a[0]) * t) as f32, (a[1] + (b[1] - a[1]) * t) as f32) <= 0.0 });
    let stehen: Vec<P> = o.bestand.baeume.iter().filter(|t| t.hoch > 8.0).map(|t| [(o.x + t.x) as f64, (o.z + t.z) as f64]).collect();
    let mut best: Option<(f64, P, P)> = None;
    for t in stehen.iter().filter(|t| (90.0..0.55 * r).contains(&weit(**t, h[0].0))) {
        let um = stehen.iter().filter(|q| weit(**q, *t) < 22.0).count() as f64;
        for k in 0..12 {
            let (s, c) = physics::math::sincos(k as f64 * 0.5236);
            let a = [t[0] + 30.0 * c, t[1] + 30.0 * s];
            let wert = um - 0.01 * weit(*t, h[0].0) - 4.0 * stehen.iter().filter(|q| weit(**q, a) < 5.0).count() as f64;
            if best.is_none_or(|b| wert > b.0) && frei(a, *t) {
                best = Some((wert, a, *t));
            }
        }
    }
    if let Some((_, a, t)) = best {
        v.push(("baum", hoch(a, 1.8), hoch(t, 4.5), 62.0));
        v.push(("baum_nah", hoch([t[0] + (a[0] - t[0]) * 0.2, t[1] + (a[1] - t[1]) * 0.2], 1.8), hoch(t, 4.0), 66.0));
    }
    Ok(v)
}

/// where most of the trees about a town have no leaves any more: from 300 m, from 60 m
fn hain(st: &Studio, g: &Gelaende, land: Land, m: P, zahl: u32) -> Vec<Blick> {
    use game2_core::land_boden::Baumrest;
    let Some(b) = st.s.karte.as_ref().and_then(|k| k.land_boden.as_ref()) else { return Vec::new() };
    let feld = |x: f32| landstrich::noise::floor_i(x / 60.0);
    let mut felder: alloc::collections::BTreeMap<(i32, i32), [u32; 3]> = Default::default();
    for (s, _, r) in b.entkront.values() {
        felder.entry((feld(s.x), feld(s.z))).or_default()[*r as usize] += 1;
    }
    let Some((f, z)) = felder.iter().max_by_key(|(_, z)| z[Baumrest::Kahl as usize]) else { return Vec::new() };
    let q = [60.0 * f.0 as f64 + 30.0, 60.0 * f.1 as f64 + 30.0];
    let d = weit(q, m).max(1.0);
    let (dx, dz) = ((q[0] - m[0]) / d, (q[1] - m[1]) / d);
    out(&format!("  {zahl}: am meisten kahle Bäume bei {:.0}, {:.0}: braun, kahl, Stamm {z:?}\n", q[0], q[1]));
    let von = |w: f64, y: f64| Vec3::new(q[0] + w * dx, g.hoehe(q[0] + w * dx, q[1] + w * dz) + y, q[1] + w * dz);
    let hin = Vec3::new(q[0], g.hoehe(q[0], q[1]) + 3.0, q[1]);
    // (from where no building stands between)
    let frei = |a: P| (0..=30).filter(|k| { let t = *k as f64 / 30.0; land.0.dach((a[0] + (q[0] - a[0]) * t) as f32, (a[1] + (q[1] - a[1]) * t) as f32) > 0.0 }).count();
    let nah = (0..16).map(|k| { let (s, c) = physics::math::sincos(k as f64 * 0.3927); [q[0] + 55.0 * c, q[1] + 55.0 * s] }).min_by_key(|a| frei(*a)).unwrap_or(q);
    alloc::vec![("hain_300", von(300.0, 45.0), hin, 40.0), ("hain_60", Vec3::new(nah[0], g.hoehe(nah[0], nah[1]) + 9.0, nah[1]), hin, 62.0)]
}

/// a wood before and after 90 shells of 155 mm on 260 x 200 m of it
fn wald(st: &mut Studio, f: &mut Foto, g: &Gelaende, land: Land) -> Result<(), String> {
    let (x, z) = crate::t_splitter::waldstueck(land).ok_or("kein Wald")?;
    hin(st, g, [x - 600.0, z]);
    let hoch = |a: f64, b: f64, y: f64| Vec3::new(x + a, g.hoehe(x + a, z + b) + y, z + b);
    let mitte = hoch(0.0, 0.0, 8.0);
    let blicke: [Blick; 5] = [("wald_2000", hoch(1950.0, -420.0, 330.0), mitte, 26.0), ("wald_1100", hoch(1060.0, -260.0, 200.0), mitte, 34.0), ("wald_300", hoch(280.0, -100.0, 85.0), mitte, 55.0), ("wald_60", hoch(-60.0, 10.0, 34.0), hoch(0.0, 0.0, 4.0), 65.0), ("wald_innen", hoch(-22.0, 6.0, 1.8), hoch(10.0, 0.0, 6.0), 70.0)];
    for nach in [false, true] {
        if nach {
            let w = |n: u32, k: u32| landstrich::noise::hash2(n as i32, k as i32, 0x3A1) as f64 / 4_294_967_296.0 - 0.5;
            let sim = &mut st.s.sim;
            let b = st.s.karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
            let ladung = game2_core::waffen::PZH_155.ladung;
            for n in 0..90 {
                let (px, pz) = (x + 260.0 * w(n, 1), z + 200.0 * w(n, 2));
                b.umwerfen(sim, px, pz, game2_core::munster::faellweite(ladung));
                b.treffer(sim, Vec3::new(px, b.hoehe(px, pz) + 0.2, pz), -Vec3::Y, ladung, 7000 + n, true);
            }
            for _ in 0..1200 {
                st.s.tick(&NICHTS);
            }
        }
        for (name, a, b, fov) in &blicke {
            ruhig(st, *a, *b, *fov, 0)?;
            f.von(st, &format!("gefecht_{name}_{}", if nach { "nach" } else { "vor" }), *a, *b, *fov)?;
        }
    }
    Ok(())
}

/// how the town is now
fn stand(st: &Studio, land: Land, ort: usize) -> String {
    let Some(b) = st.s.karte.as_ref().and_then(|k| k.land_boden.as_ref()) else { return String::new() };
    let mut k = [0u32; 5];
    let mut brennt = 0;
    for (_, s) in b.zerstoerung.haeuser() {
        k[s.klasse as usize] += 1;
        brennt += u32::from(s.brand.is_some());
    }
    format!("{} von {} Häusern getroffen: heil, Löcher, ohne Dach, ausgebrannt, Stumpf {k:?}; Brände {brennt}; {:.0} m³ gefallen", k.iter().sum::<u32>(), land.0.orte[ort].bestand.haeuser.len(), b.zerstoerung.gefallen)
}

/// the player stands there (what is about him gets its bodies)
fn hin(st: &mut Studio, g: &Gelaende, p: P) {
    st.s.figur = CharacterState::new(Vec3::new(p[0], g.hoehe(p[0], p[1]) + 0.05, p[1]));
    st.s.kamera_setzen();
}

fn vorher(st: &mut Studio, land: Land, ort: usize, zahl: u32) {
    let t0 = plat::time_us();
    let v = crate::app::mit_werk(&|_, _| {}, |w| vorkampf(land, w, ort, zahl));
    let t1 = plat::time_us();
    st.s.umkaempft(v);
    if crate::flag("--ohne-splitter") && let Some(b) = st.s.karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
        // (to hold it against: the trees that rubble or a burning house took, all others whole)
        let z = &b.zerstoerung;
        let mut da: game2_core::land_boden::Kahle = game2_core::land_boden::im_schutt(land, z).1.into_iter().map(|(s, y)| (crate::bild_land::haeuser::zellen::stelle((s.x, s.z)), (s, y, game2_core::land_boden::Baumrest::Stumpf))).collect();
        let o = &land.0.orte[ort];
        for (nr, s) in z.haeuser().filter(|h| h.0.0 as usize == ort) {
            da.extend(b.entkront.iter().filter(|t| game2_core::land_boden::versengt(&o.bestand, nr.1 as usize, s, t.1.0.x - o.x, t.1.0.z - o.z).is_some_and(|r| r > game2_core::land_boden::Baumrest::Braun)).map(|t| (*t.0, (t.1.0, t.1.1, game2_core::land_boden::Baumrest::Stumpf))));
        }
        b.entkront = alloc::sync::Arc::new(da);
    }
    out(&format!("  {zahl} Einschläge vorher: gerechnet {:.1} s, gesetzt {:.1} s\n", (t1 - t0) as f64 / 1e6, (plat::time_us() - t1) as f64 / 1e6));
}

/// drawn from there, so many ticks while the game goes on (smoke rises), then until the picture has caught up with the game: what fell in a moment is
/// some hundred squares of houses to make anew
fn ruhig(st: &mut Studio, a: Vec3, b: Vec3, fov: f64, takte: u32) -> Result<(), String> {
    let blick = |st: &mut Studio| {
        st.bild(zeit());
        st.sz.bild.im_panzer = false;
        st.sz.bild.ansicht = crate::bilder::ansicht(a, b);
        st.sz.bild.fov = fov * core::f64::consts::PI / 180.0;
    };
    for _ in 0..takte {
        st.s.tick(&NICHTS);
        blick(st);
        st.zeichnen()?;
    }
    blick(st);
    let mut still = 0;
    for _ in 0..4000 {
        st.zeichnen()?;
        still = if st.sz.land_wartet() == 0 { still + 1 } else { 0 };
        if still > 90 {
            break;
        }
    }
    Ok(())
}

pub fn lauf(st: &mut Studio, f: &mut Foto, g: &Gelaende, land: Land) -> Result<(), String> {
    let teile = ["stufen", "stunde", "messen", "start", "wald"].map(|t| f.will(&format!("gefecht_{t}")));
    if !teile.iter().any(|t| *t) || f.nur.is_none() {
        return Ok(());
    }
    let ort = crate::arg("--stadt").and_then(|s| s.parse().ok()).or_else(|| gefechtsstadt(land)).ok_or("keine Stadt")?;
    let o = &land.0.orte[ort];
    let m = [o.x as f64, o.z as f64];
    out(&format!("  {} (Ort {ort}, {} Häuser, bebaut bis {:.0} m) bei {:.0}, {:.0}\n", o.name, o.bestand.haeuser.len(), o.gebaut(), m[0], m[1]));
    let alle = blicke(g, land, ort)?;
    let minuten: u32 = crate::arg("--minuten").and_then(|s| s.parse().ok()).unwrap_or(60);
    let nur = f.nur.take();
    let davor: u32 = crate::arg("--vorher").and_then(|s| s.parse().ok()).unwrap_or(0);
    if davor > 0 {
        vorher(st, land, ort, davor);
    }
    let r = (|| -> Result<(), String> {
        if teile[0] {
            let stufen: Vec<u32> = crate::arg("--stufen").map_or(alloc::vec![0, 200, 2000, 20_000], |s| s.split(',').filter_map(|x| x.parse().ok()).collect());
            hin(st, g, [m[0] - 1.4 * o.gebaut() as f64, m[1]]);
            for n in stufen {
                if n > 0 {
                    vorher(st, land, ort, n);
                }
                for _ in 0..40 {
                    st.s.tick(&NICHTS);
                }
                out(&format!("  {n}: {}\n", stand(st, land, ort)));
                let dazu = hain(st, g, land, m, n);
                for (name, a, b, fov) in alle.iter().chain(&dazu) {
                    ruhig(st, *a, *b, *fov, 0)?;
                    f.von(st, &format!("gefecht_{n:05}_{name}"), *a, *b, *fov)?;
                }
            }
        }
        if teile[1] {
            stunde(st, f, g, land, ort, &alle, minuten)?;
        }
        if teile[3] {
            starten(st, f, land, ort)?;
        }
        if teile[4] {
            wald(st, f, g, land)?;
        }
        if teile[2] {
            messen(st, g, land, ort, minuten)?;
        }
        Ok(())
    })();
    f.nur = nur;
    if crate::flag("--speicher") {
        crate::ledger::stand("nach dem Gefecht", &st.sz, &st.dev);
    }
    r
}

fn beginnen(st: &mut Studio, ort: usize, platz: Startplatz) -> Result<(Vec3, Vec3), String> {
    let welt = crate::welt::ordner().and_then(|d| crate::welt::Welt::laden(&d).ok()).ok_or("keine Welt")?;
    crate::app::mit_werk(&|_, _| {}, |w| st.s.stadtgefecht(ort, platz, [0.0; 2], w, &|a| welt.hat_munster(a.datei()))).map_err(String::from)
}

/// the player's own first view of the battle, from every place he may begin at (the shells after days are the first ones of those after weeks: one game does);
/// `--stand heil|tage|wochen`: only that one, as a player begins who chose it
fn starten(st: &mut Studio, f: &mut Foto, land: Land, ort: usize) -> Result<(), String> {
    let geschuetze = beginnen(st, ort, Startplatz::Geschuetze)?;
    let nur = crate::arg("--stand");
    // (the land comes in the background, as it does in the game)
    st.sz.geduldig = nur.is_some();
    for &(wort, _, _, zahl) in crate::militaer::STADT.iter().filter(|s| nur.as_ref().is_none_or(|n| n == s.0)) {
        if zahl > 0 {
            vorher(st, land, ort, zahl);
        }
        for &(name, _, _, platz) in &crate::militaer::START {
            let (von, blick) = crate::app::mit_werk(&|_, _| {}, |w| st.s.gefechtsanfang(ort, platz, crate::luft::sonnenseite(st.sz.bild.zeit, st.sz.bild.wetter), w)).unwrap_or(geschuetze);
            crate::militaer::hinstellen(&mut st.s, von, blick);
            // (as the game does: the loading screen stays until the town stands as it is: what one sees when it goes up)
            if nur.is_some() {
                // (the camera goes to him with the tick)
                st.tick(&NICHTS, zeit())?;
                let (t0, mut still, mut n, mut gesagt) = (plat::time_us(), 0, 0, 0);
                out(&format!("    am Anfang fehlen Häuser in {} Quadraten; {}\n", st.sz.stadt_fehlt(), st.sz.land_stand()));
                st.sz.schnell(true);
                while n < 6000 && !st.sz.stadt_steht(&mut still) {
                    st.zeichnen()?;
                    n += 1;
                    if plat::time_us() - t0 > gesagt * 10_000_000 {
                        gesagt += 1;
                        out(&format!("    {:.1} s, {n} Bilder: es fehlen Häuser in {} Quadraten, {} Dinge warten; {}\n", (plat::time_us() - t0) as f64 / 1e6, st.sz.stadt_fehlt(), st.sz.land_wartet(), st.sz.land_stand()));
                    }
                    if n == 60 {
                        let img = st.bild_lesen(1)?;
                        f.fehler += u32::from(!crate::bilder::speichern(f.dir, &format!("gefecht_vorhang_{}_{name}_{wort}_ohne", land.0.seed), &img, f.w, f.h));
                    }
                }
                st.sz.schnell(false);
                out(&format!("  {name}/{wort}: die Stadt steht nach {n} Bildern, {:.1} s; es wartet noch {}\n", (plat::time_us() - t0) as f64 / 1e6, st.sz.land_wartet()));
                let img = st.bild_lesen(1)?;
                f.fehler += u32::from(!crate::bilder::speichern(f.dir, &format!("gefecht_vorhang_{}_{name}_{wort}_auf", land.0.seed), &img, f.w, f.h));
            }
            for _ in 0..45 {
                st.tick(&NICHTS, zeit())?;
            }
            // (until the picture has caught up)
            let mut still = 0;
            for _ in 0..4000 {
                st.zeichnen()?;
                still = if st.sz.land_wartet() == 0 { still + 1 } else { 0 };
                if still > 90 {
                    break;
                }
            }
            let img = st.bild_lesen(14)?;
            f.fehler += u32::from(!crate::bilder::speichern(f.dir, &format!("gefecht_start_{}_{name}_{wort}", land.0.seed), &img, f.w, f.h));
            out(&format!("  {name}/{wort}: {:.0}, {:.0}; {}\n", von.x, von.z, stand(st, land, ort)));
        }
        if crate::flag("--speicher") {
            crate::ledger::stand(wort, &st.sz, &st.dev);
        }
    }
    Ok(())
}

fn stunde(st: &mut Studio, f: &mut Foto, g: &Gelaende, land: Land, ort: usize, alle: &[Blick], minuten: u32) -> Result<(), String> {
    let (von, blick) = beginnen(st, ort, Startplatz::Geschuetze)?;
    hin(st, g, [von.x, von.z]);
    let hoch = |p: P, y: f64| Vec3::new(p[0], g.hoehe(p[0], p[1]) + y, p[1]);
    // (beside the player's figure, not in it)
    let ab = [blick.x - von.x, blick.z - von.z];
    let n = weit(ab, [0.0; 2]).max(1.0);
    let stand_hier = hoch([von.x + ab[0] / n * 2.0 - ab[1] / n * 4.0, von.z + ab[1] / n * 2.0 + ab[0] / n * 4.0], 1.8);
    let (mut gesehen, mut einschlaege, mut schuesse) = (0u32, 0u32, 0usize);
    let (mut faehrt, mut feuert, mut trifft, mut bombe) = (false, false, 0u32, false);
    let mut bisher = 0usize;
    let (mut us, mut takte, mut laengster) = (0u64, 0u64, 0u64);
    for t in 0..minuten * 3600 {
        let t0 = plat::time_us();
        st.s.tick(&NICHTS);
        let dauer = (plat::time_us() - t0) as u64;
        (us, takte, laengster) = (us + dauer, takte + 1, laengster.max(dauer));
        let Some(gf) = st.s.gefecht.as_ref() else { return Err(String::from("kein Gefecht")) };
        let l = |i: usize| gf.panzer[i].lage(&st.s.sim);
        if !faehrt && t >= 25 * 60 {
            // ---- the first of them on the road, those behind it
            faehrt = true;
            if let Some(d) = gf.feuer.dienst.iter().find(|d| d.tun == Tut::Faehrt && gf.panzer[d.wer].seite == 0) {
                let i = l(d.wer);
                let (p, vorn, quer) = (i.pos, i.rot.rotate(Vec3::Z), i.rot.rotate(Vec3::X));
                let auge = p + vorn * 13.0 + quer * 7.5;
                let auge = hoch([auge.x, auge.z], 2.4);
                let oben = p + vorn * 34.0 + quer * 40.0;
                let oben = hoch([oben.x, oben.z], 26.0);
                f.von(st, "gefecht_anfahrt", auge, p + Vec3::Y * 1.4, 62.0)?;
                f.von(st, "gefecht_anfahrt_luft", oben, p - vorn * 30.0, 58.0)?;
            }
            continue;
        }
        let neu = gf.geschosse.len() > bisher;
        bisher = gf.geschosse.len();
        schuesse += usize::from(neu);
        if !feuert && neu && gf.geschosse.last().is_some_and(|q| gf.panzer[q.von].seite == 0 && weit([l(q.von).pos.x, l(q.von).pos.z], [von.x, von.z]) < 260.0) && gf.feuer.dienst.iter().filter(|d| d.tun == Tut::Feuert && gf.panzer[d.wer].seite == 0).count() >= 3 {
            // ---- a salvo: from behind the guns towards the town, then from beside the one that fired
            feuert = true;
            let i = l(gf.geschosse[gf.geschosse.len() - 1].von);
            let (p, vorn, quer) = (i.pos, i.rot.rotate(Vec3::Z), i.rot.rotate(Vec3::X));
            let neben = p + quer * 15.0 + vorn * 8.0;
            let neben = hoch([neben.x, neben.z], 2.2);
            for _ in 0..3 {
                st.tick(&NICHTS, zeit())?;
            }
            f.von(st, "gefecht_stellung_neben", neben, p + Vec3::Y * 2.4, 62.0)?;
            f.von(st, "gefecht_stellung", stand_hier, blick, 62.0)?;
            f.von(st, "gefecht_stellung_glas", stand_hier, blick, 14.0)?;
            let d = [von.x - blick.x, von.z - blick.z];
            let n = weit(d, [0.0; 2]);
            f.von(st, "gefecht_stellung_luft", hoch([von.x + d[0] / n * 90.0, von.z + d[1] / n * 90.0], 55.0), Vec3::new(von.x - d[0] / n * 300.0, von.y - 20.0, von.z - d[1] / n * 300.0), 62.0)?;
            bisher = st.s.gefecht.as_ref().map_or(0, |g| g.geschosse.len());
            continue;
        }
        let mut hier = None;
        for v in gf.vorfaelle.iter().filter(|v| v.nr > gesehen && v.was == Was::Sprengung) {
            einschlaege += 1;
            let flieger = v.ladung > 40.0;
            if t > 120 && !land.0.orte[ort].haeuser_bei((v.ort.x - land.0.orte[ort].x as f64) as f32 + land.0.orte[ort].x, v.ort.z as f32).is_empty() && (trifft < 3 && einschlaege > 6 * trifft + 4 || flieger && !bombe) {
                hier = Some((v.ort, flieger));
            }
        }
        gesehen = gf.vorfaelle.last().map_or(gesehen, |v| v.nr);
        if let Some((o, flieger)) = hier {
            // ---- a hit: at once, a moment later, when its dust has gone up
            let name = if flieger { bombe = true; String::from("bombe") } else { trifft += 1; format!("treffer_{trifft}") };
            let (a, b) = (hoch([o.x - 52.0, o.z + 44.0], 34.0), o + Vec3::Y * 2.0);
            for (k, n) in [(0u32, 4u32), (1, 26), (2, 150)] {
                for _ in 0..n {
                    st.tick(&NICHTS, zeit())?;
                }
                f.von(st, &format!("gefecht_{name}_{k}"), a, b, 60.0)?;
            }
            bisher = st.s.gefecht.as_ref().map_or(0, |g| g.geschosse.len());
            continue;
        }
        if t + 1 == minuten * 3600 || t == 12 * 3600 {
            let n = (t + 1) / 3600;
            for (name, a, b, fov) in alle {
                ruhig(st, *a, *b, *fov, 900)?;
                f.von(st, &format!("gefecht_min{n:02}_{name}"), *a, *b, *fov)?;
            }
            f.von(st, &format!("gefecht_min{n:02}_stellung"), stand_hier, blick, 20.0)?;
            bisher = st.s.gefecht.as_ref().map_or(0, |g| g.geschosse.len());
        }
        if (t + 1).is_multiple_of(10 * 3600) {
            let Some(gf) = st.s.gefecht.as_ref() else { break };
            out(&format!("  je Takt {:.2} ms, der längste {:.1}; {} Fahrzeuge\n", us as f64 / 1000.0 / takte as f64, laengster as f64 / 1000.0, gf.panzer.len()));
            (us, takte, laengster) = (0, 0, 0);
            out(&format!("  {} min: {schuesse} Schüsse, {einschlaege} Einschläge; {}; {:?}\n", (t + 1) / 3600, stand(st, land, ort), gf.feuer.dienst.iter().map(|d| (d.tun, d.angekommen, d.klemmte, d.geholfen)).collect::<Vec<_>>()));
        }
    }
    Ok(())
}

/// ticks and frames of the running battle, seen over the roofs where the shells come down
fn messen(st: &mut Studio, g: &Gelaende, land: Land, ort: usize, minuten: u32) -> Result<(), String> {
    let h = haelften(land, ort).ok_or("keine Hälften")?;
    let hoch = |p: P, y: f64| Vec3::new(p[0], g.hoehe(p[0], p[1]) + y, p[1]);
    // (the player in the town's middle: everything about him has its bodies)
    let o = &land.0.orte[ort];
    let m = [o.x as f64, o.z as f64];
    hin(st, g, m);
    let ts = st.dev.create_timestamps(2).map_err(|e| format!("{e}"))?;
    let blick = |st: &mut Studio| {
        st.bild(zeit());
        st.sz.bild.im_panzer = false;
        st.sz.bild.ansicht = crate::bilder::ansicht(hoch([h[0].0[0] - 150.0, h[0].0[1] + 130.0], 62.0), hoch(h[0].0, 4.0));
        st.sz.bild.fov = 60.0 * core::f64::consts::PI / 180.0;
    };
    for _ in 0..240 {
        st.s.tick(&NICHTS);
    }
    let reihe = |st: &mut Studio, name: &str, bilder: u32| -> Result<(), String> {
        // (what comes in and what is made anew comes as in the window: beside the pictures, a little in each)
        st.sz.geduldig = true;
        crate::stoppuhr::anstellen();
        // (what comes in first is not measured)
        blick(st);
        for _ in 0..600 {
            st.zeichnen()?;
            if st.sz.land_wartet() == 0 {
                break;
            }
        }
        let (mut schritt, mut gpu, mut ganz) = (Vec::new(), Vec::new(), Vec::new());
        let mut schaden = [0u64; 5];
        uhren::null();
        uhren::stellen(Some(|| plat::time_us() as u64 * 1000));
        if let Some(b) = st.s.karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
            b.messen = Some(|| plat::time_us() as u64);
        }
        let mut n = 0;
        // (each frame without its tick and the card: how many ticks after a hit it was)
        let (mut seit, mut nachher) = (u32::MAX, Vec::new());
        let mut lange: Vec<(u32, u32, Vec<(&str, u32)>)> = Vec::new();
        let mut gesehen = st.s.gefecht.as_ref().and_then(|g| g.vorfaelle.last()).map_or(0, |v| v.nr);
        for k in 0..bilder + 20 {
            let t0 = plat::time_us();
            st.s.tick(&NICHTS);
            let t1 = plat::time_us();
            if let Some(b) = st.s.karte.as_ref().and_then(|k| k.land_boden.as_ref()) {
                schaden.iter_mut().zip(b.schaden_us).for_each(|(a, b)| *a += b);
            }
            blick(st);
            crate::stoppuhr::beginn();
            let g = st.off.frame_gpu(&st.dev, &mut st.sz, &ts).map_err(|e| format!("{e}"))?;
            crate::stoppuhr::runde("GPU und Rest");
            let mut teile = crate::stoppuhr::nimm();
            let t2 = plat::time_us();
            if let Some(gf) = st.s.gefecht.as_ref() {
                let neu = gf.vorfaelle.iter().filter(|v| v.nr > gesehen && v.was == Was::Sprengung).count();
                n += neu;
                seit = if neu > 0 { 0 } else { seit.saturating_add(1) };
                gesehen = gf.vorfaelle.last().map_or(gesehen, |v| v.nr);
            }
            if k >= 20 {
                schritt.push((t1 - t0) as f64 / 1000.0);
                gpu.push(g);
                ganz.push((t2 - t0) as f64 / 1000.0);
                nachher.push(((t2 - t1) as f64 / 1000.0 - g, seit));
                teile.sort_by_key(|t| core::cmp::Reverse(t.1));
                teile.truncate(4);
                lange.push(((t2 - t0) as u32 / 1000, seit, teile));
                lange.sort_by_key(|l| core::cmp::Reverse(l.0));
                lange.truncate(8);
            }
        }
        uhren::stellen(None);
        if let Some(b) = st.s.karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
            b.messen = None;
        }
        let zeile = |v: &mut Vec<f64>| { let summe = v.iter().sum::<f64>() / v.len() as f64; v.sort_by(f64::total_cmp); format!("Mittel {summe:.2}, Median {:.2}, 99 % {:.2}, schlechtester {:.2}", v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1]) };
        out(&format!("  {name} ({bilder} Bilder, {n} Einschläge)\n    Schritt: {} ms\n    Bild und Schritt: {} ms\n    GPU: {} ms\n", zeile(&mut schritt), zeile(&mut ganz), zeile(&mut gpu)));
        let teil = |was: &str, f: &dyn Fn(u32) -> bool| {
            let mut v: Vec<f64> = nachher.iter().filter(|q| f(q.1)).map(|q| q.0).collect();
            if !v.is_empty() {
                out(&format!("    Bild ohne Schritt und GPU, {was} ({} Bilder): {} ms\n", v.len(), zeile(&mut v)));
            }
        };
        teil("bis 6 Takte nach einem Einschlag", &|s| s < 6);
        teil("6 bis 60 Takte danach", &|s| (6..60).contains(&s));
        teil("sonst", &|s| s >= 60);
        for (ms, seit, teile) in &lange {
            out(&format!("    lang: {ms} ms, {seit} Takte nach dem letzten Einschlag: {teile:?}\n"));
        }
        st.sz.geduldig = false;
        let je = 1.0 / f64::from(bilder + 20);
        let mut v: Vec<(f64, &str)> = Uhr::ALLE.iter().map(|u| (uhren::lesen(*u).0 as f64 / 1e6 * je, u.text().1)).filter(|q| q.0 > 0.03).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        out(&format!("    im Schritt (Mittel): {}\n", v.iter().map(|q| format!("{} {:.2}", q.1, q.0)).collect::<Vec<_>>().join("; ")));
        out(&format!("    Schaden (Mittel): Regeln, Häuser, Boden, Treffer, Gerammtes {:?} us\n", schaden.map(|t| (t as f64 * je) as u64)));
        Ok(())
    };
    reihe(st, "ohne Gefecht", 600)?;
    if crate::flag("--speicher") {
        crate::ledger::stand("ohne Gefecht", &st.sz, &st.dev);
    }
    beginnen(st, ort, Startplatz::Geschuetze)?;
    hin(st, g, m);
    // (until both sides fire)
    for _ in 0..12 * 3600 {
        st.s.tick(&NICHTS);
        if st.s.gefecht.as_ref().is_some_and(|g| g.feuer.dienst.iter().filter(|d| d.tun == Tut::Feuert).count() >= 6 && g.geschosse.len() >= 4) {
            break;
        }
    }
    reihe(st, "im Gefecht", 3600)?;
    if crate::flag("--speicher") {
        crate::ledger::stand("im Gefecht", &st.sz, &st.dev);
    }
    for _ in 0..minuten * 3600 {
        st.s.tick(&NICHTS);
    }
    out(&format!("  nach {minuten} Minuten: {}\n", stand(st, land, ort)));
    reihe(st, &format!("nach {minuten} Minuten Gefecht"), 3600)?;
    if crate::flag("--speicher") {
        crate::ledger::stand(&format!("nach {minuten} Minuten Gefecht"), &st.sz, &st.dev);
    }
    Ok(())
}
