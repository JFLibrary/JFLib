// t_schwimmbruecke -- (Munster, water) game2 --test schwimmbruecke: vehicles that fold out to floats, couple to a ferry and a bridge, without a window
//
//   angaben      every link's measures: it floats folded in and out, two of them carry a battle tank, its road and ramps fit together
//   einfahrt     down the ramp, afloat, the floats out, ahead, round, sideways, held against the current; in again, folded, up the ramp
//   koppeln      too far, askew, the wrong way round, ready; they draw together and hold; let go
//   lang         one whose road runs along it (the EFA): its ends unfold, two of them couple end to end, one alone is a ferry with ramps at both
//                its ends, which come out while the end they are folded under is raised
//   faehre       a battle tank onto one link alone: it floods and goes down; onto two: over the river and off again on the other bank
//   bruecke      the crews build it alone: every link in its place, the ramps on both banks; a battle tank drives over it, each link gives way
//                under it and comes up again; the crews take it down and stand where they stood
//   (t_faltbruecke.rs) abladen, boot, faehrbau: the links of the ribbon bridges, their lorries and boats
//   treffer      a link that is hit goes down, the others hold, the bridge has a gap; R puts all of them back

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart};
use game2_core::brueckenbau::{self, Schritt};
use game2_core::fluss;
use game2_core::munster::Gelaende;
use game2_core::panzer::{Panzer, GRAD};
use game2_core::schwimmbruecke::{Lage, Ponton};
use game2_core::spiel::{Eingabe, Modus, Spiel};
use physics::math::{atan2, sqrt};
use physics::{Iso, Quat, Vec3};

use crate::Ctx;

const DT: f64 = game2_core::spiel::DT;
const PI: f64 = core::f64::consts::PI;
pub(crate) const OST: f64 = -0.5 * PI;
const NICHTS: Eingabe = crate::t_jet::NICHTS;
pub(crate) const M3: Art = Art::AmphibieM3;

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    let teil = crate::nur_teil();
    let mut lauf = |n: &str, f: &mut dyn FnMut(&mut Ctx) -> Result<(), String>| {
        if teil.as_deref().is_none_or(|t| t == n) {
            if let Err(e) = f(c) {
                c.check(false, || format!("{n}: {e}"));
            }
        }
    };
    lauf("angaben", &mut angaben);
    lauf("einfahrt", &mut |c| einfahrt(c, &g));
    lauf("koppeln", &mut |c| koppeln(c, &g));
    lauf("lang", &mut |c| lang(c, &g));
    lauf("faehre", &mut |c| faehre(c, &g));
    lauf("bruecke", &mut |c| bruecke(c, &g));
    lauf("mitten", &mut |c| mitten(c, &g));
    lauf("treffer", &mut |c| treffer(c, &g));
    crate::t_faltbruecke::teile(&mut |n, f| lauf(n, &mut |c| f(c, &g)));
}

/// the training area with these kinds alone (their place, their yaw)
pub(crate) fn spiel(g: &Arc<Gelaende>, wer: &[(Art, f64, f64, f64)]) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    for &(a, x, z, gier) in wer {
        let o = (Vec3::new(x, g.hoehe(x, z) + 0.05, z), gier);
        s.panzer_dazu(a, o, o);
    }
    lauf(&mut s, 60, &NICHTS);
    Ok(s)
}

pub(crate) fn lauf(s: &mut Spiel, n: u32, e: &Eingabe) {
    for _ in 0..n {
        s.tick(e);
    }
}

pub(crate) fn panzer(s: &Spiel, k: usize) -> &Panzer {
    s.gefecht.as_ref().and_then(|g| g.panzer.get(k)).unwrap_or_else(|| unreachable!())
}

pub(crate) fn glied(s: &Spiel, k: usize) -> &Ponton {
    panzer(s, k).ponton.as_ref().unwrap_or_else(|| unreachable!())
}

pub(crate) fn wo(s: &Spiel, k: usize) -> Vec3 {
    panzer(s, k).lage(&s.sim).pos
}

pub(crate) fn gier(s: &Spiel, k: usize) -> f64 {
    let f = panzer(s, k).lage(&s.sim).rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    atan2(-f.x, -f.z)
}

fn weit(a: Vec3, x: f64, z: f64) -> f64 {
    sqrt((a.x - x) * (a.x - x) + (a.z - z) * (a.z - z))
}

/// into that vehicle, wherever it is; its crew takes the last one over
pub(crate) fn einsteigen(s: &mut Spiel, k: usize) {
    let n = s.gefecht.as_ref().map_or(1, |g| g.panzer.len());
    if s.modus != Modus::ImPanzer {
        s.benutzen(&format!("panzer:{k}"));
    }
    for _ in 0..n {
        if s.gefecht.as_ref().is_some_and(|g| g.mein == k) {
            break;
        }
        s.panzer_wechseln(1);
    }
}

/// a link put into the water as if it had driven there, its floats out
pub(crate) fn aufs_wasser(s: &mut Spiel, k: usize, x: f64, z: f64, gier: f64) {
    let Some(g) = s.gefecht.as_mut() else { return };
    let p = &mut g.panzer[k];
    let bau = p.bau.clone();
    let rot = Quat::from_axis_angle(Vec3::Y, gier + PI);
    let tief = bau.ponton.as_ref().map_or(1.30, |a| if a.gefaltet > 0 { 0.15 } else if a.boot { 0.60 } else { 1.30 });
    let l = Iso::new(Vec3::new(x, fluss::SPIEGEL - tief, z), rot);
    s.sim.set_iso(p.koerper, Iso::new(l.transform_point(bau.mitte), rot));
    s.sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
    if let (Some(q), Some(a)) = (p.ponton.as_mut(), bau.ponton.as_ref()) {
        **q = Ponton::neu();
        (q.aus, q.offen, q.schwimmt) = (true, true, true);
        for &n in &a.schwimmer {
            p.gelenke[n] = bau.gelenke[n].bis;
        }
    }
}

pub(crate) fn ansage(s: &Spiel) -> String {
    s.meldung.as_ref().map_or(String::new(), |m| m.text.clone())
}

/// until something is so, at most so many seconds -> after how many
pub(crate) fn bis(s: &mut Spiel, sekunden: f64, e: &Eingabe, f: impl Fn(&Spiel) -> bool) -> Option<f64> {
    for t in 0..(sekunden / DT) as usize {
        if f(s) {
            return Some(t as f64 * DT);
        }
        s.tick(e);
    }
    None
}

fn angaben(c: &mut Ctx) -> Result<(), String> {
    let alle = Bauart::alle()?;
    let leo = alle[Art::Leopard.nr()].w.masse;
    let mut n = 0;
    for b in &alle {
        let Some(a) = &b.ponton else { continue };
        n += 1;
        let name = b.art.name();
        if a.boot {
            let voll: f64 = b.wasser.rumpf.iter().map(|k| k.raum()).sum();
            c.check(1000.0 * voll > 1.5 * b.w.masse, || format!("{name}: schwimmt nicht sicher ({voll:.1} m³)"));
            c.check(alle.iter().any(|x| x.antriebslos() && x.ponton.as_ref().is_some_and(|q| q.bauart == a.bauart)), || format!("{name}: es gibt kein Glied für dieses Boot"));
            continue;
        }
        let fest: f64 = b.wasser.rumpf.iter().map(|k| k.raum()).sum();
        // (what only floats folded in does not float folded out)
        let zu = fest + a.zu.iter().map(|k| k.1.raum()).sum::<f64>();
        let auf: f64 = fest + a.auf.iter().filter(|k| k.1.is_none()).map(|k| k.2.raum()).sum::<f64>();
        c.note(&format!("{name}: {:.0} t, eingeklappt trägt das Wasser {:.0} t, ausgeklappt {:.0} t; {:.2} m Brücke je Glied", b.w.masse / 1000.0, zu, auf, a.teilung));
        c.check(1000.0 * zu > 1.25 * b.w.masse, || format!("{name}: schwimmt eingeklappt nicht sicher ({zu:.1} m³)"));
        let rest = 1000.0 * auf - b.w.masse;
        // (a long one has its ends' room in reserve: what stands off its middle must not push one under)
        c.check(if a.quer { (rest - a.traegt).abs() < 0.15 * a.traegt } else { rest > a.traegt && rest < 1.6 * a.traegt }, || format!("{name}: trägt {:.0} t, in der Datei stehen {:.0} t", rest / 1000.0, a.traegt / 1000.0));
        // (a ferry from one alone carries the tank, of short ones it takes two)
        // (a ribbon bridge's link is light: three of them)
        c.check(if b.antriebslos() { rest < leo && 3.0 * rest > 1.3 * leo } else if !a.quer { rest > 1.1 * leo } else { rest < leo && 2.0 * rest > 1.25 * leo }, || format!("{name}: ein Glied trägt {:.0} t, zwei {:.0} t; der Leopard 2 wiegt {:.0} t", rest / 1000.0, 2.0 * rest / 1000.0, leo / 1000.0));
        // ---- the plates end where the next link's begin, the ramps begin on them
        for e in 0..2 {
            let r = a.raus(e);
            let ende = a.enden[e].iter().chain(&a.deck).filter(|(m, h)| (m.y + h.y - a.hoehe).abs() < 0.03).map(|(m, h)| m.dot(r) + h.dot(r.abs())).fold(0.0, f64::max);
            c.check((ende - 0.5 * a.teilung).abs() < 0.03, || format!("{name}: die Fahrbahn endet {ende:.2} m neben der Mitte, der Nachbar beginnt bei {:.2}", 0.5 * a.teilung));
        }
        c.check(a.scharnier <= 0.5 * a.teilung + 0.3 && a.scharnier + a.lang > 0.5 * a.teilung + 4.0, || format!("{name}: die Rampen ragen nicht übers Ufer"));
    }
    c.check(n > 0, || String::from("kein Fahrzeug hat PONTON"));
    Ok(())
}

/// those whose road runs across them, or only the one of --art
fn quere() -> impl Iterator<Item = Art> {
    [M3, Art::Pmm2m].into_iter().filter(|x| crate::arg("--art").is_none_or(|a| a == x.datei()))
}

/// all its floats lie folded in
fn eingeklappt(s: &Spiel, k: usize) -> bool {
    let p = panzer(s, k);
    p.bau.ponton.as_ref().is_some_and(|a| a.schwimmer.iter().all(|&n| p.gelenke[n] == p.bau.gelenke[n].ruhe))
}

fn einfahrt(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for art in quere() {
        einfahrt_von(c, g, art)?;
    }
    Ok(())
}

fn einfahrt_von(c: &mut Ctx, g: &Arc<Gelaende>, art: Art) -> Result<(), String> {
    let (r, _) = fluss::RAMPEN[2];
    let name = art.name();
    let mut s = spiel(g, &[(art, r[0] - 12.0, r[1], OST)])?;
    einsteigen(&mut s, 0);
    // ---- on land the floats stay in
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    lauf(&mut s, 60, &NICHTS);
    c.check(!glied(&s, 0).aus && eingeklappt(&s, 0), || String::from("die Schwimmkörper klappen an Land aus"));
    // ---- down the ramp
    let mut t = 0.0;
    while !glied(&s, 0).schwimmt && t < 40.0 {
        let v = panzer(&s, 0).tempo(&s.sim);
        s.tick(&Eingabe { vor: if v < 3.0 { 1.0 } else { 0.0 }, ..NICHTS });
        t += DT;
    }
    let ein = wo(&s, 0);
    c.note(&format!("{name} schwimmt nach {t:.1} s, {:.0} m vor dem Kopf der Rampe", ein.x - r[0]));
    c.check(t < 30.0 && ein.x - r[0] < 45.0, || format!("{name}: sie schwimmt nicht auf (x = {:.0})", ein.x));
    let da = bis(&mut s, 30.0, &Eingabe { vor: 0.6, ..NICHTS }, |s| wo(s, 0).x > r[0] + 42.0);
    c.check(da.is_some(), || format!("{name}: sie schwimmt nicht vom Ufer weg (x = {:.0})", wo(&s, 0).x));
    lauf(&mut s, 60, &NICHTS);
    // ---- the floats out
    let tief0 = panzer(&s, 0).wasser.tiefe;
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    let auf = bis(&mut s, 25.0, &NICHTS, |s| glied(s, 0).offen);
    lauf(&mut s, 180, &NICHTS);
    let tief1 = panzer(&s, 0).wasser.tiefe;
    let neigt = panzer(&s, 0).lage(&s.sim).rot.rotate(Vec3::Y).y;
    c.note(&format!("{name}: aufgeklappt in {:.1} s; sie taucht {:.2} m ein, danach {:.2} m; Fahrbahn {:.2} m über dem Wasser", auf.unwrap_or(99.0), tief0 - 0.9, tief1 - 0.9, glied(&s, 0).frei));
    c.check(auf.is_some_and(|t| (8.0..25.0).contains(&t)), || format!("{name}: die Schwimmkörper sind nicht draußen: {auf:?}"));
    c.check(tief1 < tief0 - 0.1, || format!("{name}: ausgeklappt liegt sie nicht höher: {tief0:.2} → {tief1:.2}"));
    c.check(neigt > 0.9985, || format!("{name}: sie liegt schief ({:.1} Grad)", 57.3 * sqrt(2.0 * (1.0 - neigt))));
    // ---- it holds its place against the current
    let (o, w) = (wo(&s, 0), gier(&s, 0));
    lauf(&mut s, 20 * 60, &NICHTS);
    let ab = weit(wo(&s, 0), o.x, o.z);
    let fluss = g_stroemung(g, o.x, o.z);
    c.check(ab < 0.6 && (gier(&s, 0) - w).abs() < 0.05, || format!("{name}: sie treibt in 20 s {ab:.2} m ab (Strömung {fluss:.2} m/s)"));
    // ---- ahead, round, sideways
    let v0 = wo(&s, 0);
    lauf(&mut s, 8 * 60, &Eingabe { vor: 1.0, ..NICHTS });
    let v = s.sim.velocity(panzer(&s, 0).koerper).map_or(0.0, |v| v.0.length());
    c.check((2.2..3.6).contains(&v) && weit(wo(&s, 0), v0.x, v0.z) > 10.0, || format!("{name}: ausgeklappt fährt sie {v:.1} m/s"));
    lauf(&mut s, 7 * 60, &NICHTS);
    let v = s.sim.velocity(panzer(&s, 0).koerper).map_or(0.0, |v| v.0.length());
    c.check(v < 0.15, || format!("{name}: losgelassen steht sie nicht: {v:.2} m/s"));
    let w = gier(&s, 0);
    lauf(&mut s, 5 * 60, &Eingabe { seite: -1.0, ..NICHTS });
    let dreht = game::camera::wrap_angle(gier(&s, 0) - w);
    lauf(&mut s, 3 * 60, &NICHTS);
    c.check(dreht > 0.9, || format!("{name}: nach links gedreht: {:.0} Grad in 5 s", 57.3 * dreht));
    let (o, w) = (wo(&s, 0), gier(&s, 0));
    lauf(&mut s, 5 * 60, &Eingabe { seite: 1.0, laufen: true, ..NICHTS });
    let d = wo(&s, 0) - o;
    let rechts = d.dot(Vec3::new(physics::math::cos(w), 0.0, -physics::math::sin(w)));
    c.check(rechts > 4.0 && game::camera::wrap_angle(gier(&s, 0) - w).abs() < 0.06, || format!("{name}: seitwärts: {rechts:.1} m nach rechts, {:.1} Grad verdreht", 57.3 * game::camera::wrap_angle(gier(&s, 0) - w)));
    // ---- in again and out of the water
    aufs_wasser(&mut s, 0, r[0] + 46.0, r[1], -OST);
    lauf(&mut s, 120, &NICHTS);
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    bis(&mut s, 30.0, &NICHTS, |s| eingeklappt(s, 0));
    c.check(eingeklappt(&s, 0) && glied(&s, 0).schwimmt, || String::from("sie klappt nicht wieder ein"));
    let raus = bis(&mut s, 60.0, &Eingabe { vor: 0.5, ..NICHTS }, |s| wo(s, 0).x < r[0]);
    c.check(raus.is_some() && !glied(&s, 0).schwimmt && panzer(&s, 0).wasser.nass.is_none(), || format!("{name}: sie kommt die Rampe nicht herauf (x = {:.1}, {:.2} m tief)", wo(&s, 0).x, panzer(&s, 0).wasser.tiefe));
    Ok(())
}

fn g_stroemung(g: &Gelaende, x: f64, z: f64) -> f64 {
    let f = g.stroemung(x, z);
    sqrt(f[0] * f[0] + f[1] * f[1])
}

fn lage(s: &Spiel, k: usize) -> Option<Lage> {
    s.gefecht.as_ref().and_then(|g| g.kandidat(&s.sim, k)).map(|x| x.2)
}

fn koppeln(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // (both looking upstream, the second to the east of the first)
    let mut s = spiel(g, &[(M3, 850.0, 600.0, OST), (M3, 850.0, 620.0, OST), (M3, 850.0, 640.0, OST)])?;
    let (x, z) = (945.0, 655.0);
    einsteigen(&mut s, 1);
    aufs_wasser(&mut s, 0, x, z, 0.0);
    aufs_wasser(&mut s, 1, x + 6.57 + 5.0, z, 0.0);
    lauf(&mut s, 120, &NICHTS);
    c.check(matches!(lage(&s, 1), Some(Lage::Weit(w)) if (4.0..6.0).contains(&w)), || format!("5 m auseinander: {:?}", lage(&s, 1)));
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    c.check(s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.is_empty()), || String::from("sie koppeln auf 5 m"));
    aufs_wasser(&mut s, 1, x + 6.57 + 0.9, z + 0.5, 0.40);
    s.tick(&NICHTS);
    c.check(matches!(lage(&s, 1), Some(Lage::Schraeg(_))), || format!("23 Grad schräg: {:?}", lage(&s, 1)));
    aufs_wasser(&mut s, 1, x + 6.57 + 0.9, z, PI);
    s.tick(&NICHTS);
    c.check(lage(&s, 1) == Some(Lage::Verkehrt), || format!("Bug an Heck: {:?}", lage(&s, 1)));
    aufs_wasser(&mut s, 1, x + 6.57 + 1.2, z + 0.7, 0.10);
    lauf(&mut s, 60, &NICHTS);
    c.check(lage(&s, 1) == Some(Lage::Bereit), || format!("1,2 m daneben: {:?}", lage(&s, 1)));
    // ---- they draw together, softly
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    let (mut schnell, mut ruck) = (0.0f64, 0.0f64);
    let mut vor = Vec3::ZERO;
    let mut da = None;
    for t in 0..14 * 60 {
        s.tick(&NICHTS);
        let v = s.sim.velocity(panzer(&s, 1).koerper).map_or(Vec3::ZERO, |v| v.0);
        schnell = schnell.max(v.length());
        ruck = ruck.max((v - vor).length() / DT);
        vor = v;
        if da.is_none() && s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.iter().any(|q| q.gelenk.is_some())) {
            da = Some(t as f64 * DT);
        }
    }
    c.note(&format!("gekoppelt nach {:.1} s, dabei höchstens {schnell:.2} m/s und {ruck:.1} m/s²", da.unwrap_or(99.0)));
    c.check(da.is_some() && schnell < 1.0 && ruck < 6.0, || format!("sie ziehen sich nicht sanft heran: {da:?}, {schnell:.2} m/s, {ruck:.1} m/s²"));
    let d = wo(&s, 1) - wo(&s, 0);
    c.check((d.length() - 6.57).abs() < 0.05 && (gier(&s, 1) - gier(&s, 0)).abs() < 0.01, || format!("gekoppelt liegen sie {:.2} m auseinander, {:.1} Grad verdreht", d.length(), 57.3 * (gier(&s, 1) - gier(&s, 0))));
    let reihe = |s: &Spiel, k: usize| s.gefecht.as_ref().map_or(Vec::new(), |g| g.reihe(k));
    c.check(reihe(&s, 0) == [(0, 0), (1, 0)] && reihe(&s, 1) == reihe(&s, 0), || format!("die Reihe: {:?}, {:?}", reihe(&s, 0), reihe(&s, 1)));
    // ---- the pair drives and turns as one
    let o = [wo(&s, 0), wo(&s, 1)];
    lauf(&mut s, 6 * 60, &Eingabe { vor: 1.0, ..NICHTS });
    lauf(&mut s, 4 * 60, &Eingabe { seite: 1.0, ..NICHTS });
    lauf(&mut s, 4 * 60, &NICHTS);
    let n = [wo(&s, 0), wo(&s, 1)];
    let d = (n[1] - n[0]).length();
    c.check((n[0] - o[0]).length() > 6.0 && (n[1] - o[1]).length() > 6.0 && (d - 6.57).abs() < 0.06, || format!("das Paar fährt {:.1} und {:.1} m, danach {d:.2} m auseinander", (n[0] - o[0]).length(), (n[1] - o[1]).length()));
    c.check((gier(&s, 1) - gier(&s, 0)).abs() < 0.012 && gier(&s, 0) < -0.3, || format!("gedreht: {:.0} und {:.0} Grad", 57.3 * gier(&s, 0), 57.3 * gier(&s, 1)));
    // ---- let go
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    c.check(s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.is_empty()), || String::from("V löst nicht"));
    lauf(&mut s, 4 * 60, &Eingabe { seite: 1.0, laufen: true, ..NICHTS });
    c.check((wo(&s, 1) - wo(&s, 0)).length() > 8.0, || String::from("gelöst kommen sie nicht voneinander los"));
    // ---- one of another make beside it, close and straight: they do not fit
    let mut s = spiel(g, &[(M3, 850.0, 600.0, OST), (Art::Pmm2m, 850.0, 620.0, OST)])?;
    let halb = 0.5 * panzer(&s, 1).bau.ponton.as_ref().map_or(0.0, |a| a.teilung);
    aufs_wasser(&mut s, 0, x, z, 0.0);
    aufs_wasser(&mut s, 1, x + 0.5 * 6.57 + halb + 0.8, z, 0.0);
    einsteigen(&mut s, 0);
    lauf(&mut s, 60, &NICHTS);
    let da = lage(&s, 0);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    c.check(da.is_none() && s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.is_empty()), || format!("eine M3 koppelt an einen PMM-2M: {da:?}"));
    Ok(())
}

/// the player in vehicle k drives along a line of points (x, z) not faster than `tempo` -> did he get to the last one
pub(crate) fn fahren(s: &mut Spiel, k: usize, weg: &[[f64; 2]], tempo: f64, sekunden: f64, mut sieht: impl FnMut(&Spiel)) -> bool {
    let mut n = 0;
    for _ in 0..(sekunden / DT) as usize {
        let l = panzer(s, k).lage(&s.sim);
        let [x, z] = weg[n];
        if weit(l.pos, x, z) < if n + 1 == weg.len() { 0.4 } else { 3.0 } {
            n += 1;
            if n == weg.len() {
                return true;
            }
            continue;
        }
        let w = game2_core::panzer::im_rumpf(&l, Vec3::new(x - l.pos.x, 0.0, z - l.pos.z))[0];
        let v = panzer(s, k).fahrt;
        s.tick(&Eingabe { vor: if v < tempo { 0.5 } else { 0.0 }, seite: (-3.0 * w).clamp(-1.0, 1.0), ..NICHTS });
        sieht(s);
    }
    false
}

/// no plate of a link lies where its end is raised, and where it lies again
fn platten_von(s: &Spiel, k: usize) -> usize {
    glied(s, k).platten().count()
}

fn lang(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let art = Art::Efa;
    let (r, _) = fluss::RAMPEN[2];
    // ---- down the ramp, unfolded, held against the current, folded and up again
    let mut s = spiel(g, &[(art, r[0] - 12.0, r[1], OST)])?;
    einsteigen(&mut s, 0);
    let auf = bis(&mut s, 40.0, &Eingabe { vor: 0.4, ..NICHTS }, |s| glied(s, 0).schwimmt && wo(s, 0).x > r[0] + 44.0);
    c.check(auf.is_some(), || format!("er schwimmt nicht auf (x = {:.0})", wo(&s, 0).x));
    lauf(&mut s, 60, &NICHTS);
    let tief0 = panzer(&s, 0).wasser.tiefe;
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    let auf = bis(&mut s, 30.0, &NICHTS, |s| glied(s, 0).offen);
    lauf(&mut s, 180, &NICHTS);
    let gerade = panzer(&s, 0).lage(&s.sim).rot.rotate(Vec3::Y).y;
    c.note(&format!("der EFA klappt in {:.1} s aus; er taucht {tief0:.2} m ein, danach {:.2} m; Fahrbahn {:.2} m über dem Wasser", auf.unwrap_or(99.0), panzer(&s, 0).wasser.tiefe, glied(&s, 0).frei));
    c.check(auf.is_some_and(|t| (10.0..25.0).contains(&t)) && gerade > 0.9985, || format!("ausgeklappt: {auf:?}, {:.1} Grad schief", 57.3 * sqrt(2.0 * (1.0 - gerade))));
    let o = wo(&s, 0);
    lauf(&mut s, 15 * 60, &NICHTS);
    c.check(weit(wo(&s, 0), o.x, o.z) < 0.6, || format!("er treibt {:.1} m ab", weit(wo(&s, 0), o.x, o.z)));
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    let zu = bis(&mut s, 30.0, &NICHTS, |s| panzer(s, 0).gelenke.iter().zip(&panzer(s, 0).bau.gelenke).zip(0..).all(|((w, g), k)| *w == g.ruhe || !panzer(s, 0).bau.ponton.as_ref().is_some_and(|a| a.schwimmer.contains(&k))));
    c.check(zu.is_some() && glied(&s, 0).schwimmt, || String::from("er klappt nicht wieder ein"));
    let raus = bis(&mut s, 60.0, &Eingabe { vor: -0.8, ..NICHTS }, |s| wo(s, 0).x < r[0]);
    c.check(raus.is_some() && panzer(&s, 0).wasser.nass.is_none(), || format!("er kommt die Rampe nicht rückwärts herauf (x = {:.1})", wo(&s, 0).x));
    // ---- two end to end, the other one's bow whichever way it likes
    let mut s = spiel(g, &[(art, 850.0, 600.0, OST), (art, 850.0, 620.0, OST)])?;
    let teilung = panzer(&s, 0).bau.ponton.as_ref().map_or(0.0, |a| a.teilung);
    let z = 655.0;
    aufs_wasser(&mut s, 0, 930.0, z, OST);
    aufs_wasser(&mut s, 1, 930.0 + teilung + 1.0, z + 0.6, -OST);
    einsteigen(&mut s, 1);
    lauf(&mut s, 60, &NICHTS);
    c.check(lage(&s, 1) == Some(Lage::Bereit), || format!("Heck an Heck: {:?}", lage(&s, 1)));
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    let da = bis(&mut s, 15.0, &NICHTS, |s| s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.iter().any(|q| q.gelenk.is_some())));
    lauf(&mut s, 120, &NICHTS);
    let d = (wo(&s, 1) - wo(&s, 0)).length();
    c.check(da.is_some() && (d - teilung).abs() < 0.08, || format!("sie koppeln nicht hintereinander: {da:?}, {d:.2} m"));
    // ---- one alone is a ferry
    let (west, ost) = (ufer(g, z, true), ufer(g, z, false));
    let mut s = spiel(g, &[(Art::Leopard, west - 24.0, z, OST), (art, 850.0, 600.0, OST)])?;
    let ab = 0.5 * teilung + 2.6;
    aufs_wasser(&mut s, 1, west + ab, z, OST);
    einsteigen(&mut s, 1);
    lauf(&mut s, 90, &NICHTS);
    let (leer, platten) = (glied(&s, 1).frei, platten_von(&s, 1));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    // (its ends go up for it, its road has a gap there so long, it stays afloat and unfolded)
    let mut hebt = [0.0f64; 2];
    let mut luecke = false;
    let mut offen = true;
    let mut t = 0.0;
    while t < 60.0 && !(glied(&s, 1).rampen[1].liegt() && glied(&s, 1).rampen[0].ausgelegt()) {
        s.tick(&NICHTS);
        t += DT;
        for e in 0..2 {
            hebt[e] = hebt[e].max(PI - panzer(&s, 1).gelenke[e]);
        }
        luecke |= platten_von(&s, 1) < platten;
        offen &= glied(&s, 1).offen;
    }
    let q = glied(&s, 1);
    c.note(&format!("der EFA als Fähre: beide Rampen in {t:.0} s, {:.1} und {:.1} Grad geneigt; Fahrbahn leer {leer:.2} m über dem Wasser", 57.3 * q.rampen[1].neigung, 57.3 * q.rampen[0].neigung));
    c.check(q.rampen[1].liegt() && q.rampen[0].ausgelegt() && !q.rampen[0].liegt(), || format!("die Rampen liegen nicht: {}", ansage(&s)));
    c.check(hebt.iter().all(|h| *h > 1.4) && luecke && offen, || format!("die Enden heben sich nicht dafür: {hebt:.2?}, Lücke {luecke}, offen {offen}"));
    c.check(platten_von(&s, 1) == platten + 2, || String::from("die Fahrbahn ist nicht wieder ganz"));
    einsteigen(&mut s, 0);
    let mut tief = f64::INFINITY;
    let drauf = fahren(&mut s, 0, &[[west - 10.0, z], [west + ab, z]], 1.6, 70.0, |s| tief = tief.min(glied(s, 1).frei));
    lauf(&mut s, 180, &Eingabe { bremse: true, ..NICHTS });
    let voll = glied(&s, 1).frei;
    c.note(&format!("mit dem Leopard 2 {voll:.2} m, beim Auffahren am tiefsten {tief:.2} m; darauf {:.0} t", glied(&s, 1).last / 1000.0));
    c.check(drauf && tief > 0.05 && voll < leer - 0.3, || format!("der Leopard 2 kommt nicht darauf (x = {:.1})", wo(&s, 0).x - west));
    c.check(panzer(&s, 1).wasser.rumpf.voll < 0.02, || String::from("er zieht dabei Wasser"));
    einsteigen(&mut s, 1);
    s.tick(&Eingabe { auf: true, ..NICHTS });
    bis(&mut s, 15.0, &NICHTS, |s| glied(s, 1).rampen[1].angehoben && glied(s, 1).rampen[1].neigung < -0.08);
    let ziel = ost - ab;
    let drueben = bis(&mut s, 90.0, &Eingabe { vor: 1.0, ..NICHTS }, |s| wo(s, 1).x > ziel - 0.4);
    lauf(&mut s, 5 * 60, &NICHTS);
    c.check(drueben.is_some(), || format!("die Fähre kommt nicht hinüber (x = {:.1} von {ziel:.1}): {}", wo(&s, 1).x, ansage(&s)));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    let liegt = bis(&mut s, 20.0, &NICHTS, |s| glied(s, 1).rampen[0].liegt());
    c.check(liegt.is_some(), || format!("drüben kommt die Rampe nicht aufs Ufer: {}", ansage(&s)));
    einsteigen(&mut s, 0);
    let zd = wo(&s, 0).z;
    let runter = fahren(&mut s, 0, &[[ost + 4.0, zd], [ost + 16.0, zd]], 1.8, 60.0, |_| {});
    c.check(runter, || format!("er kommt drüben nicht herunter (x = {:.1} vom Ufer)", wo(&s, 0).x - ost));
    // ---- the ramps in again: folded as they were, the road whole
    einsteigen(&mut s, 1);
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 5 * 60, &NICHTS);
    lauf(&mut s, 7 * 60, &Eingabe { vor: -1.0, ..NICHTS });
    s.tick(&Eingabe { auf: true, ..NICHTS });
    let ein = bis(&mut s, 60.0, &NICHTS, |s| glied(s, 1).rampen.iter().all(|r| r.legt <= 0.0));
    c.check(ein.is_some() && glied(&s, 1).offen && platten_von(&s, 1) == platten, || format!("die Rampen kommen nicht zurück: {}", ansage(&s)));
    lauf(&mut s, 120, &NICHTS);
    c.check((glied(&s, 1).frei - leer).abs() < 0.08, || format!("danach liegt er anders: {:.2} statt {leer:.2} m", glied(&s, 1).frei));
    Ok(())
}

fn faehre(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for art in quere() {
        faehre_von(c, g, art)?;
    }
    Ok(())
}

fn faehre_von(c: &mut Ctx, g: &Arc<Gelaende>, art: Art) -> Result<(), String> {
    let name = art.name();
    let Some(a) = Bauart::lesen(art)?.ponton else { return Err(format!("{name}: kein PONTON")) };
    // (as near to the bank as its ramps want it)
    let (teilung, ab) = (a.teilung, 0.5 * a.teilung + 5.1);
    let z = 655.0;
    let west = ufer(g, z, true);
    let ost = ufer(g, z, false);
    // ---- one alone: too heavy for it
    let mut s = spiel(g, &[(Art::Leopard, west - 24.0, z, OST), (art, 850.0, 600.0, OST), (art, 850.0, 620.0, OST)])?;
    // (its left looks to the west bank)
    aufs_wasser(&mut s, 1, west + ab, z, 0.0);
    einsteigen(&mut s, 1);
    lauf(&mut s, 120, &NICHTS);
    s.tick(&Eingabe { auf: true, ..NICHTS });
    let liegt = bis(&mut s, 40.0, &NICHTS, |s| glied(s, 1).liegt());
    c.check(liegt.is_some(), || format!("{name}: die Rampen kommen nicht aufs Ufer: {}", ansage(&s)));
    c.note(&format!("{name}: die Rampen liegen nach {:.0} s, {:.1} Grad geneigt", liegt.unwrap_or(99.0), 57.3 * glied(&s, 1).rampen[0].neigung));
    einsteigen(&mut s, 0);
    fahren(&mut s, 0, &[[west - 10.0, z], [west + ab, z]], 1.6, 40.0, |_| {});
    let unter = bis(&mut s, 60.0, &Eingabe { bremse: true, ..NICHTS }, |s| panzer(s, 1).wasser.rumpf.voll > 0.8);
    c.note(&format!("{name}: eine allein: der Leopard 2 steht bei x = {:.1}, vollgelaufen nach {:.0} s", wo(&s, 0).x - west, unter.unwrap_or(99.0)));
    c.check(unter.is_some(), || format!("{name}: eine allein trägt den Leopard 2: Fahrbahn {:.2} m über dem Wasser, {:.0} t darauf", glied(&s, 1).frei, glied(&s, 1).last / 1000.0));
    // ---- two of them
    let mut s = spiel(g, &[(Art::Leopard, west - 24.0, z, OST), (art, 850.0, 600.0, OST), (art, 850.0, 620.0, OST)])?;
    aufs_wasser(&mut s, 1, west + ab, z, 0.0);
    aufs_wasser(&mut s, 2, west + ab + teilung + 0.6, z, 0.0);
    einsteigen(&mut s, 2);
    lauf(&mut s, 60, &NICHTS);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    let da = bis(&mut s, 15.0, &NICHTS, |s| s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.iter().any(|q| q.gelenk.is_some())));
    c.check(da.is_some(), || String::from("die zwei koppeln nicht"));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    let liegt = bis(&mut s, 40.0, &NICHTS, |s| glied(s, 1).liegt() && glied(s, 2).ausgelegt());
    c.check(liegt.is_some(), || format!("{name}: die Fähre legt keine Rampen: {}", ansage(&s)));
    let leer = [glied(&s, 1).frei, glied(&s, 2).frei];
    // (moored it does not go)
    let o = wo(&s, 2);
    lauf(&mut s, 120, &Eingabe { seite: 1.0, laufen: true, ..NICHTS });
    c.check(weit(wo(&s, 2), o.x, o.z) < 0.4, || String::from("sie fährt mit den Rampen auf dem Ufer los"));
    einsteigen(&mut s, 0);
    let mitte = west + ab + 0.5 * teilung;
    let mut tief = f64::INFINITY;
    let drauf = fahren(&mut s, 0, &[[west - 10.0, z], [mitte, z]], 1.6, 60.0, |s| tief = tief.min(glied(s, 1).frei).min(glied(s, 2).frei));
    lauf(&mut s, 180, &Eingabe { bremse: true, ..NICHTS });
    let voll = [glied(&s, 1).frei, glied(&s, 2).frei];
    c.note(&format!("{name}: Fähre aus zwei: Fahrbahn leer {:.2} m, mit dem Leopard 2 {:.2} und {:.2} m über dem Wasser, beim Auffahren am tiefsten {tief:.2} m; darauf {:.0} t", leer[0], voll[0], voll[1], (glied(&s, 1).last + glied(&s, 2).last) / 1000.0));
    c.check(drauf, || format!("{name}: der Leopard 2 kommt nicht auf die Fähre (x = {:.1})", wo(&s, 0).x - west));
    c.check(tief > 0.05 && voll[0] < leer[0] - 0.2 && voll[1] < leer[1] - 0.2, || String::from("sie taucht unter der Last nicht sichtbar ein oder geht unter"));
    c.check((glied(&s, 1).last + glied(&s, 2).last - panzer(&s, 0).bau.w.masse).abs() < 2500.0, || String::from("die Last stimmt nicht mit dem Gewicht überein"));
    // ---- the ramps up, over the river: the tank rides along, nobody in it
    let rel0 = wo(&s, 0) - wo(&s, 1);
    einsteigen(&mut s, 2);
    s.tick(&Eingabe { auf: true, ..NICHTS });
    let oben = bis(&mut s, 15.0, &NICHTS, |s| glied(s, 1).rampen[0].angehoben && glied(s, 1).rampen[0].neigung < -0.08);
    c.check(oben.is_some() && glied(&s, 2).ausgelegt(), || format!("{name}: die Rampen heben sich nicht: {}", ansage(&s)));
    // (it stops by itself where the water gets too shallow for it)
    let ziel = ost - ab - 2.0;
    let drueben = bis(&mut s, 90.0, &Eingabe { seite: 1.0, laufen: true, ..NICHTS }, |s| wo(s, 2).x > ziel);
    lauf(&mut s, 5 * 60, &NICHTS);
    let rel = wo(&s, 0) - wo(&s, 1);
    let steht = -glied(&s, 1).rampen[0].neigung / GRAD;
    c.check((steht - a.gehoben).abs() < 2.0, || format!("{name}: unterwegs stehen die Rampen bei {steht:.0} statt {:.0} Grad", a.gehoben));
    c.note(&format!("{name}: übergesetzt in {:.0} s; der Panzer rutscht dabei {:.2} m", drueben.unwrap_or(999.0), (rel - rel0).length()));
    c.check(drueben.is_some(), || format!("{name}: die Fähre kommt nicht hinüber (x = {:.0} von {ziel:.0})", wo(&s, 2).x));
    c.check((rel - rel0).length() < 0.5, || format!("{name}: der Panzer bleibt nicht stehen: {:.2} m", (rel - rel0).length()));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    let liegt = bis(&mut s, 40.0, &NICHTS, |s| glied(s, 2).liegt());
    c.check(liegt.is_some(), || format!("{name}: drüben kommen die Rampen nicht aufs Ufer: {}", ansage(&s)));
    einsteigen(&mut s, 0);
    let zd = wo(&s, 0).z;
    let runter = fahren(&mut s, 0, &[[ost + 4.0, zd], [ost + 16.0, zd]], 1.8, 60.0, |_| {});
    lauf(&mut s, 5 * 60, &NICHTS);
    c.check(runter, || format!("{name}: er kommt drüben nicht herunter (x = {:.1} vom Ufer)", wo(&s, 0).x - ost));
    let wieder = [glied(&s, 1).frei, glied(&s, 2).frei];
    c.check((wieder[0] - leer[0]).abs() < 0.12 && (wieder[1] - leer[1]).abs() < 0.12, || format!("{name}: leer liegt sie nicht wieder wie vorher: {wieder:.2?} statt {leer:.2?}"));
    Ok(())
}

/// where the river's edge is on a line, on the west or the east bank
pub(crate) fn ufer(g: &Gelaende, z: f64, west: bool) -> f64 {
    let mitte = 945.0;
    (0..160).map(|k| if west { mitte - 0.5 * k as f64 } else { mitte + 0.5 * k as f64 }).find(|&x| g.hoehe(x, z) > fluss::SPIEGEL).unwrap_or(mitte)
}

pub(crate) fn uferplaetze(art: Art) -> Vec<(Art, f64, f64, f64)> {
    let Some(&(_, plaetze)) = brueckenbau::STEHEN.iter().find(|x| x.0 == art) else { return Vec::new() };
    plaetze
        .iter()
        .map(|&k| {
            let (o, w) = brueckenbau::platz(k);
            (art, o.x, o.z, w)
        })
        .collect()
}

/// the bridge built by the crews, the player beside it in a tank (vehicle 0)
pub(crate) fn gebaut(c: &mut Ctx, g: &Arc<Gelaende>, art: Art) -> Result<Spiel, String> {
    let mut alle = alloc::vec![(Art::Leopard, 868.0, 655.0, OST)];
    alle.extend(uferplaetze(art));
    let mut s = spiel(g, &alle)?;
    // (from the last one, which stays)
    einsteigen(&mut s, alle.len() - 1);
    s.tick(&Eingabe { waffe: Some(0), ..NICHTS });
    let n = s.gefecht.as_ref().and_then(|g| g.schwimm.plan.as_ref()).map_or(0, |p| p.wer.len());
    c.check(n > 0, || format!("{}: der Befehl zum Bauen wird nicht angenommen: {}", art.name(), ansage(&s)));
    if n == 0 {
        return Err(String::from("kein Plan"));
    }
    let fertig = |s: &Spiel| s.gefecht.as_ref().and_then(|g| g.schwimm.plan.as_ref()).is_none_or(|p| p.fertig);
    let t = bis(&mut s, 600.0, &NICHTS, fertig);
    let plan = s.gefecht.as_ref().and_then(|g| g.schwimm.plan.clone());
    let stand: Vec<String> = plan.iter().flat_map(|p| &p.wer).map(|&k| format!("{k}: {:?} ({:.0}, {:.0})", glied(&s, k).schritt, wo(&s, k).x, wo(&s, k).z)).collect();
    c.check(t.is_some() && plan.is_some(), || format!("{}: die Brücke wird in 600 s nicht fertig: {stand:?}", art.name()));
    c.note(&format!("{}: {n} Glieder in {:.0} s", art.name(), t.unwrap_or(999.0)));
    if t.is_none() || plan.is_none() { Err(String::from("keine Brücke")) } else { Ok(s) }
}

fn bruecke(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for &(art, _) in brueckenbau::STEHEN.iter().filter(|x| crate::arg("--art").is_none_or(|a| a == x.0.datei())) {
        let mut s = gebaut(c, g, art)?;
        let Some(p) = s.gefecht.as_ref().and_then(|g| g.schwimm.plan.clone()) else { return Err(String::from("kein Plan")) };
        let teilung = panzer(&s, p.wer[0]).bau.ponton.as_ref().map_or(0.0, |a| a.teilung);
        lauf(&mut s, 5 * 60, &NICHTS);
        // ---- one line, all of them coupled, ramps on both banks
        let reihe = s.gefecht.as_ref().map_or(Vec::new(), |g| g.reihe(p.wer[0]));
        c.check(reihe.len() == p.wer.len() && p.wer.iter().all(|&k| glied(&s, k).schritt == Schritt::Liegt), || format!("{}: {} von {} hängen aneinander", art.name(), reihe.len(), p.wer.len()));
        let (a, b) = (wo(&s, p.wer[0]), wo(&s, p.wer[p.wer.len() - 1]));
        c.check(((b - a).length() - teilung * (p.wer.len() - 1) as f64).abs() < 0.3, || format!("{}: die Reihe ist {:.1} m lang", art.name(), (b - a).length()));
        c.check(glied(&s, p.wer[0]).liegt() && glied(&s, p.wer[p.wer.len() - 1]).liegt(), || String::from("nicht an beiden Ufern liegen Rampen"));
        // ---- a battle tank over it, in the row's line
        let leer: Vec<f64> = p.wer.iter().map(|&k| glied(&s, k).frei).collect();
        let mut tief = leer.clone();
        einsteigen(&mut s, 0);
        let ort = |d: f64| [a.x + (b.x - a.x) * d, a.z + (b.z - a.z) * d];
        let lang = (b - a).length();
        let weg: Vec<[f64; 2]> = [-24.0, -14.0, -4.0].into_iter().chain((0..=(lang / 8.0) as usize).map(|k| 8.0 * k as f64)).chain([lang, lang + 8.0, lang + 14.0, lang + 22.0]).map(|d| ort(d / lang)).collect();
        let t0 = s.takt;
        // (a crew's look ahead: the bridge carries, no water too deep before it)
        let mut haelt = 0u32;
        // (how far beside the row's line it goes, and how far both tracks may: the road's edge)
        let mut neben = 0.0f64;
        // (its tracks throw up water on the bridge)
        let mut gischt = 0u32;
        let strasse = panzer(&s, p.wer[0]).bau.ponton.as_ref().map_or(0.0, |a| a.strasse());
        let spur = panzer(&s, 0).bau.halb.x;
        let drueben = fahren(&mut s, 0, &weg, 3.4, 120.0, |s| {
            haelt += u32::from(game2_core::waten::zu_tief_voraus(panzer(s, 0), &s.sim, &**g)[0]);
            for (t, &k) in tief.iter_mut().zip(&p.wer) {
                *t = t.min(glied(s, k).frei);
            }
            let l = panzer(s, 0).lage(&s.sim);
            gischt += [-1.4, 1.4].iter().filter(|x| game2_core::waten::wirbelt(&**g, l.transform_point(Vec3::new(**x, 0.0, -3.0))) == Some(true)).count() as u32;
            for q in p.wer.iter().map(|&k| panzer(s, k)) {
                let (o, Some(a)) = (q.lage(&s.sim).inverse_transform_point(wo(s, 0)), q.bau.ponton.as_ref()) else { continue };
                let (laengs, quer) = if a.quer { (o.x, o.z - a.mitte) } else { (o.z, o.x) };
                if laengs.abs() < 0.5 * a.teilung {
                    neben = neben.max(quer.abs());
                }
            }
        });
        c.note(&format!("{}: er fährt höchstens {neben:.2} m neben der Mitte; die Fahrbahn ist {:.2} m breit, er {:.2} m", art.name(), 2.0 * strasse, 2.0 * spur));
        c.check(spur + neben < strasse + 0.1, || format!("{}: seine Kette steht {:.2} m über den Rand der Fahrbahn", art.name(), spur + neben - strasse));
        c.check(gischt == 0, || format!("{}: seine Ketten werfen auf der Brücke Wasser auf ({gischt})", art.name()));
        c.check(haelt == 0, || format!("{}: eine Besatzung hielte auf der Brücke an ({haelt} Takte)", art.name()));
        c.note(&format!("{}: der Leopard 2 ist in {:.0} s drüben; die Fahrbahn liegt leer {:.2} m über dem Wasser, unter ihm {:.2} bis {:.2} m", art.name(), (s.takt - t0) as f64 * DT, leer[1], tief.iter().copied().fold(f64::INFINITY, f64::min), tief.iter().copied().fold(0.0, f64::max)));
        c.check(drueben, || format!("{}: der Leopard 2 kommt nicht hinüber (x = {:.1}, z = {:.1}, Brücke bis {:.1})", art.name(), wo(&s, 0).x, wo(&s, 0).z, b.x));
        c.check(tief.iter().zip(&leer).all(|(t, l)| l - t > 0.12 && *t > 0.05), || format!("{}: nicht jedes Glied gibt nach und trägt: leer {leer:.2?}, am tiefsten {tief:.2?}", art.name()));
        lauf(&mut s, 6 * 60, &NICHTS);
        let nach: Vec<f64> = p.wer.iter().map(|&k| glied(&s, k).frei).collect();
        c.check(nach.iter().zip(&leer).all(|(n, l)| (n - l).abs() < 0.10), || format!("{}: danach liegen sie anders: {leer:.2?} → {nach:.2?}", art.name()));
        c.check(p.wer.iter().all(|&k| panzer(&s, k).wasser.rumpf.voll < 0.01), || String::from("ein Glied hat Wasser gezogen"));
        // ---- down again
        let k = s.gefecht.as_ref().map_or(1, |g| g.panzer.len()) - 1;
        einsteigen(&mut s, k);
        s.tick(&Eingabe { waffe: Some(1), ..NICHTS });
        let t = bis(&mut s, 700.0, &NICHTS, |s| s.gefecht.as_ref().is_some_and(|g| g.schwimm.plan.is_none()));
        let stand: Vec<String> = p.wer.iter().map(|&k| format!("{k}: {:?} ({:.0}, {:.0})", glied(&s, k).schritt, wo(&s, k).x, wo(&s, k).z)).collect();
        c.check(t.is_some(), || format!("{}: der Rückbau wird in 700 s nicht fertig: {stand:?}", art.name()));
        c.note(&format!("{}: abgebaut in {:.0} s", art.name(), t.unwrap_or(999.0)));
        // (where they stood at the beginning, behind the tank)
        let platz = uferplaetze(art);
        let daneben = p.wer.iter().map(|&k| weit(wo(&s, k), platz[k - 1].1, platz[k - 1].2)).fold(0.0, f64::max);
        let verdreht = p.wer.iter().map(|&k| game::camera::wrap_angle(gier(&s, k) - platz[k - 1].3).abs()).fold(0.0, f64::max);
        c.check(daneben < 2.5 && verdreht < 0.25, || format!("{}: sie stehen bis zu {daneben:.1} m und {:.0} Grad neben ihrem Platz", art.name(), 57.3 * verdreht));
        c.check(p.wer.iter().all(|&k| !panzer(&s, k).zerstoert() && !glied(&s, k).offen && panzer(&s, k).wasser.nass.is_none()), || String::from("eines ist nicht heil und trocken zurück"));
    }
    Ok(())
}

/// the order to build from a link the player has afloat and folded out already: that one takes part, first of all, and all of them find their
/// places on the bank afterwards
fn mitten(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for art in [M3, Art::Efa].into_iter().filter(|x| crate::arg("--art").is_none_or(|a| a == x.datei())) {
        let (n, wer) = (art.name(), uferplaetze(art));
        let mut s = spiel(g, &wer)?;
        let ich = wer.len() - 1;
        aufs_wasser(&mut s, ich, 948.0, 640.0, 0.4);
        einsteigen(&mut s, ich);
        lauf(&mut s, 60, &NICHTS);
        s.tick(&Eingabe { waffe: Some(0), ..NICHTS });
        let plan = |s: &Spiel| s.gefecht.as_ref().and_then(|g| g.schwimm.plan.clone());
        let Some(p) = plan(&s) else {
            c.check(false, || format!("{n}: aus dem Wasser wird der Befehl nicht angenommen: {}", ansage(&s)));
            continue;
        };
        c.check(p.wer[0] == ich, || format!("{n}: das schwimmende Glied ist nicht das erste: {:?}", p.wer));
        let t = bis(&mut s, 600.0, &NICHTS, |s| plan(s).is_none_or(|p| p.fertig));
        let reihe = s.gefecht.as_ref().map_or(0, |g| g.reihe(ich).len());
        c.check(t.is_some() && plan(&s).is_some() && reihe == p.wer.len(), || format!("{n}: mit dem schwimmenden Glied wird die Brücke nicht fertig: {reihe} von {}, {t:?}", p.wer.len()));
        s.tick(&Eingabe { waffe: Some(1), ..NICHTS });
        let ab = bis(&mut s, 700.0, &NICHTS, |s| plan(s).is_none());
        let daneben = p.wer.iter().map(|&k| weit(wo(&s, k), wer[k].1, wer[k].2)).fold(0.0, f64::max);
        c.note(&format!("{n}: aus dem Wasser gebaut in {:.0} s, abgebaut in {:.0} s, höchstens {daneben:.1} m neben dem Platz", t.unwrap_or(999.0), ab.unwrap_or(999.0)));
        c.check(ab.is_some() && daneben < 2.5, || format!("{n}: nach dem Rückbau steht eines {daneben:.1} m neben seinem Platz"));
    }
    Ok(())
}

fn treffer(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, &[(M3, 850.0, 560.0, OST), (M3, 850.0, 580.0, OST), (M3, 850.0, 600.0, OST)])?;
    let (x, z) = (938.0, 655.0);
    for k in 0..3 {
        aufs_wasser(&mut s, k, x + 6.57 * k as f64, z, 0.0);
    }
    lauf(&mut s, 60, &NICHTS);
    for k in [0, 2] {
        einsteigen(&mut s, k);
        s.tick(&Eingabe { kuppeln: true, ..NICHTS });
        bis(&mut s, 15.0, &NICHTS, |s| s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.iter().filter(|q| q.gelenk.is_some()).count() == 1 + k / 2));
    }
    let n = s.gefecht.as_ref().map_or(0, |g| g.reihe(0).len());
    c.check(n == 3, || format!("drei hängen nicht aneinander: {n}"));
    if let Some(gf) = s.gefecht.as_mut() {
        gf.beenden(&mut s.sim, 1, game2_core::panzer::Ende::Ausgebrannt, false);
    }
    lauf(&mut s, 25 * 60, &NICHTS);
    let tief = fluss::SPIEGEL - wo(&s, 1).y;
    let frei: Vec<f64> = [0, 2].iter().map(|&k| glied(&s, k).frei).collect();
    c.note(&format!("das mittlere liegt {tief:.1} m tief, die anderen {frei:.2?} m frei"));
    c.check(tief > 2.2, || format!("das getroffene Glied sinkt nicht: {tief:.2} m"));
    c.check(frei.iter().all(|f| *f > 0.7) && s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.is_empty()), || format!("es zieht die anderen mit: {frei:.2?}"));
    s.tick(&Eingabe { zuruecksetzen: true, ..NICHTS });
    lauf(&mut s, 60, &NICHTS);
    c.check((0..3).all(|k| wo(&s, k).x < 860.0 && !glied(&s, k).schwimmt && !panzer(&s, k).zerstoert()), || String::from("nach R stehen sie nicht wieder heil am Ufer"));
    c.check(s.modus == Modus::ImPanzer, || String::from("der Spieler sitzt nicht mehr in seinem"));
    Ok(())
}
