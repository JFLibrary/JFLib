// t_faltbruecke -- (Munster, water) game2 --test schwimmbruecke: the ribbon bridges (game2_core/faltbruecke.rs), without a window
//
//   abladen      a lorry on land keeps its link; down the ramp it slides off, floats, unfolds; askew it is not taken up; folded and up again
//   boot         a boat takes hold of a link, pushes it, couples it to another, lets one go again, goes itself
//   aussteigen   out of the boat at its mooring, in again: from the water, from the bank; the lorry the same; nobody gets into a link
//   faehrbau     the crews build a ferry of three links at the ramp; a battle tank drives onto it, over the river, off on the other bank; back,
//                and the crews take it away: every lorry with a link in its place, the boat at its mooring
//
// Each for both of them (--art irb, --art pmp: one alone).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::faltbruecke::{self, Zug, GLIEDER, ZUEGE};
use game2_core::fluss;
use game2_core::munster::Gelaende;
use game2_core::panzer::GRAD;
use game2_core::spiel::{Eingabe, Modus, Spiel};
use physics::math::sqrt;
use physics::{CharacterState, Vec3};

use crate::t_schwimmbruecke::{ansage, aufs_wasser, bis, einsteigen, fahren, gier, glied, lauf, panzer, spiel, wo, OST};
use crate::Ctx;

const DT: f64 = game2_core::spiel::DT;
const PI: f64 = core::f64::consts::PI;
const WEST: f64 = 0.5 * PI;
const NICHTS: Eingabe = crate::t_jet::NICHTS;

type Teil<'a> = &'a mut dyn FnMut(&mut Ctx, &Arc<Gelaende>) -> Result<(), String>;

pub(crate) fn teile(lauf: &mut dyn FnMut(&str, Teil)) {
    lauf("abladen", &mut |c, g| zuege().try_for_each(|z| abladen(c, g, z)));
    lauf("boot", &mut |c, g| zuege().try_for_each(|z| boot(c, g, z)));
    lauf("allein", &mut |c, g| zuege().try_for_each(|z| allein(c, g, z)));
    lauf("aussteigen", &mut |c, g| zuege().try_for_each(|z| aussteigen(c, g, z)));
    lauf("faehrbau", &mut |c, g| zuege().try_for_each(|z| faehrbau(c, g, z)));
}

fn zuege() -> impl Iterator<Item = &'static Zug> {
    ZUEGE.iter().filter(|z| crate::arg("--art").is_none_or(|a| a == z.glied.datei()))
}

fn weit(a: Vec3, b: Vec3) -> f64 {
    sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z))
}

fn auf_dem_laster(s: &Spiel, laster: usize) -> Option<usize> {
    s.gefecht.as_ref().and_then(|g| g.traegt_glied(laster))
}

fn schraeg(s: &Spiel, k: usize) -> f64 {
    let y = panzer(s, k).lage(&s.sim).rot.rotate(Vec3::Y).y;
    sqrt((2.0 * (1.0 - y)).max(0.0)) / GRAD
}

/// a lorry (0) with its link (1), its tail to the ramp
fn am_ufer(g: &Arc<Gelaende>, z: &Zug) -> Result<Spiel, String> {
    let r = fluss::RAMPEN[0].0;
    let mut s = spiel(g, &[(z.laster, r[0] - 8.0, r[1], WEST), (z.glied, r[0] - 8.0, r[1], WEST)])?;
    einsteigen(&mut s, 0);
    Ok(s)
}

fn abladen(c: &mut Ctx, g: &Arc<Gelaende>, z: &Zug) -> Result<(), String> {
    let name = z.laster.name();
    let mut s = am_ufer(g, z)?;
    let r = fluss::RAMPEN[0].0;
    c.check(auf_dem_laster(&s, 0) == Some(1), || format!("{name}: das Glied liegt nicht auf dem Lastwagen"));
    // ---- its packet lies on the rollers
    let rel = panzer(&s, 0).lage(&s.sim).inv_mul(&panzer(&s, 1).lage(&s.sim));
    let b = panzer(&s, 1).bau.clone();
    let unten = rel.transform_point(b.mitte - Vec3::new(0.0, b.halb.y, 0.0));
    let soll = panzer(&s, 0).bau.ladegestell.as_ref().map_or(Vec3::ZERO, |l| l.unten);
    c.check((unten - soll).length() < 0.02, || format!("{name}: das Paket liegt {:.2} m neben den Rollen", (unten - soll).length()));
    // ---- on land it stays there
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    lauf(&mut s, 60, &NICHTS);
    c.check(auf_dem_laster(&s, 0) == Some(1) && s.gefecht.as_ref().is_some_and(|g| g.schwimm.gleiten.is_empty()), || format!("{name}: das Glied gleitet an Land ab"));
    // ---- back down the ramp until the water is deep enough
    let mut t = 0.0;
    while !s.gefecht.as_ref().is_some_and(|g| g.wurf_bereit(&s.sim, 0)) && t < 60.0 {
        let v = -panzer(&s, 0).tempo(&s.sim);
        s.tick(&Eingabe { vor: if v < 1.4 { -0.5 } else { 0.0 }, bremse: v > 2.0, ..NICHTS });
        t += DT;
    }
    bis(&mut s, 5.0, &Eingabe { bremse: true, ..NICHTS }, |s| panzer(s, 0).fahrt.abs() < 0.05);
    let halb = panzer(&s, 0).wasser.rumpf.voll;
    c.note(&format!("{name}: bereit nach {t:.0} s, {:.1} m die Rampe hinunter; das Heck steht {:.2} m tief", wo(&s, 0).x - r[0], panzer(&s, 0).wasser.tiefe));
    c.check(t < 45.0 && halb == 0.0, || format!("{name}: hinter dem Heck wird es nie tief genug, oder er läuft voll ({halb:.2}; x = {:.1})", wo(&s, 0).x));
    s.tick(&Eingabe { arbeit: true, bremse: true, ..NICHTS });
    let mut kippt = 0.0f64;
    let mut war = wo(&s, 1);
    let mut sprung = 0.0f64;
    let mut ab = None;
    for n in 0..20 * 60 {
        s.tick(&Eingabe { bremse: true, ..NICHTS });
        let o = wo(&s, 1);
        sprung = sprung.max((o - war).length() / DT);
        war = o;
        kippt = kippt.max(schraeg(&s, 1));
        if auf_dem_laster(&s, 0).is_none() {
            ab = Some(f64::from(n) * DT);
            break;
        }
    }
    let auf = bis(&mut s, 25.0, &Eingabe { bremse: true, ..NICHTS }, |s| glied(s, 1).offen);
    lauf(&mut s, 5 * 60, &NICHTS);
    let (d, frei) = (weit(wo(&s, 0), wo(&s, 1)), glied(&s, 1).frei);
    c.note(&format!("{name}: das Glied ist nach {:.1} s im Wasser (es kippt um {kippt:.0} Grad), nach weiteren {:.1} s aufgeklappt; Fahrbahn {frei:.2} m über dem Wasser, {:.1} Grad schief", ab.unwrap_or(99.0), auf.unwrap_or(99.0), schraeg(&s, 1)));
    c.check(ab.is_some_and(|t| (4.0..14.0).contains(&t)) && (8.0..22.0).contains(&kippt) && sprung < 3.0, || format!("{name}: es gleitet nicht ruhig ab: {ab:?}, {kippt:.0} Grad, {sprung:.1} m/s"));
    c.check(auf.is_some_and(|t| (4.0..25.0).contains(&t)) && schraeg(&s, 1) < 2.0, || format!("{name}: das Glied klappt nicht auf: {auf:?}, {:.1} Grad schief", schraeg(&s, 1)));
    c.check((0.45..0.75).contains(&frei), || format!("{name}: seine Fahrbahn liegt {frei:.2} m über dem Wasser"));
    // ---- it lies as if at anchor
    let o = wo(&s, 1);
    lauf(&mut s, 15 * 60, &NICHTS);
    c.check(weit(o, wo(&s, 1)) < 0.4, || format!("{name}: das Glied treibt {:.2} m ab", weit(o, wo(&s, 1))));
    // ---- up again: too far away, then behind it
    let weg = bis(&mut s, 20.0, &Eingabe { vor: 0.35, ..NICHTS }, |s| weit(wo(s, 0), wo(s, 1)) > d + 5.0);
    bis(&mut s, 5.0, &Eingabe { bremse: true, ..NICHTS }, |s| panzer(s, 0).fahrt.abs() < 0.05);
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    let sagt = ansage(&s);
    lauf(&mut s, 60, &NICHTS);
    c.check(weg.is_some() && glied(&s, 1).offen && sagt.contains("Näher"), || format!("{name}: aus {:.0} m holt er es herauf: {sagt}", weit(wo(&s, 0), wo(&s, 1))));
    t = 0.0;
    while weit(wo(&s, 0), wo(&s, 1)) > d + 0.4 && t < 30.0 {
        let v = -panzer(&s, 0).tempo(&s.sim);
        s.tick(&Eingabe { vor: if v < 0.9 { -0.4 } else { 0.0 }, bremse: v > 1.4, ..NICHTS });
        t += DT;
    }
    bis(&mut s, 5.0, &Eingabe { bremse: true, ..NICHTS }, |s| panzer(s, 0).fahrt.abs() < 0.05);
    s.tick(&Eingabe { arbeit: true, bremse: true, ..NICHTS });
    let sagt = ansage(&s);
    let oben = bis(&mut s, 60.0, &Eingabe { bremse: true, ..NICHTS }, |s| auf_dem_laster(s, 0) == Some(1) && s.gefecht.as_ref().is_some_and(|g| g.schwimm.gleiten.is_empty()));
    let rel = panzer(&s, 0).lage(&s.sim).inv_mul(&panzer(&s, 1).lage(&s.sim));
    let unten = rel.transform_point(b.mitte - Vec3::new(0.0, b.halb.y, 0.0));
    c.note(&format!("{name}: in {:.0} s wieder oben", oben.unwrap_or(99.0)));
    c.check(oben.is_some() && (unten - soll).length() < 0.03, || format!("{name}: das Glied kommt nicht wieder herauf: {oben:?}, {:.2} m daneben ({sagt})", (unten - soll).length()));
    let hoch = bis(&mut s, 40.0, &Eingabe { vor: 0.6, ..NICHTS }, |s| wo(s, 0).x < r[0] - 12.0);
    c.check(hoch.is_some() && auf_dem_laster(&s, 0) == Some(1), || format!("{name}: beladen kommt er die Rampe nicht hinauf (x = {:.1})", wo(&s, 0).x));
    Ok(())
}

fn boot(c: &mut Ctx, g: &Arc<Gelaende>, z: &Zug) -> Result<(), String> {
    let name = z.boot.name();
    let (x, q) = (936.0, 600.0);
    let mut s = spiel(g, &[(z.glied, 850.0, 560.0, OST), (z.glied, 850.0, 580.0, OST), (z.boot, 850.0, 600.0, 0.0)])?;
    let teilung = panzer(&s, 0).bau.ponton.as_ref().map_or(0.0, |a| a.teilung);
    aufs_wasser(&mut s, 0, x, q, WEST);
    aufs_wasser(&mut s, 1, x + teilung + 6.0, q, OST);
    aufs_wasser(&mut s, 2, x, q + 18.0, 0.0);
    lauf(&mut s, 3 * 60, &NICHTS);
    einsteigen(&mut s, 2);
    c.check(glied(&s, 2).schwimmt && schraeg(&s, 2) < 3.0, || format!("{name}: es schwimmt nicht ruhig ({:.1} Grad)", schraeg(&s, 2)));
    // ---- alone it is quick and turns
    let o = wo(&s, 2);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    let sagt = ansage(&s);
    c.check(s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.is_empty()), || format!("{name}: es fasst ein Glied aus {:.0} m", weit(o, wo(&s, 0))));
    c.note(&format!("{name}: aus der Ferne: {sagt}"));
    // ---- with its bow to the link's side
    let an = bis(&mut s, 30.0, &Eingabe { vor: 0.3, ..NICHTS }, |s| s.gefecht.as_ref().and_then(|g| g.kandidat(&s.sim, 2)).is_some_and(|k| k.2 == game2_core::schwimmbruecke::Lage::Bereit));
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    let fest = bis(&mut s, 16.0, &NICHTS, |s| s.gefecht.as_ref().is_some_and(|g| g.geschoben(2) == Some(0)));
    c.check(an.is_some() && fest.is_some(), || format!("{name}: es bekommt das Glied nicht zu fassen: {an:?}, {fest:?}, {}", ansage(&s)));
    // ---- it pushes it: ahead (up the stream), sideways, round
    let a = wo(&s, 0);
    lauf(&mut s, 8 * 60, &Eingabe { vor: 1.0, ..NICHTS });
    let hoch = a.z - wo(&s, 0).z;
    lauf(&mut s, 4 * 60, &NICHTS);
    let (b0, w0) = (wo(&s, 0), gier(&s, 0));
    lauf(&mut s, 8 * 60, &Eingabe { seite: -1.0, ..NICHTS });
    lauf(&mut s, 3 * 60, &NICHTS);
    let dreht = game::camera::wrap_angle(gier(&s, 0) - w0) / GRAD;
    lauf(&mut s, 8 * 60, &Eingabe { seite: 1.0, ..NICHTS });
    lauf(&mut s, 3 * 60, &NICHTS);
    let e = panzer(&s, 0).lage(&s.sim).inverse_transform_point(wo(&s, 2));
    let ab = e.x.abs() - panzer(&s, 0).bau.ponton.as_ref().map_or(0.0, |a| a.umriss[0]) - panzer(&s, 2).bau.halb.z;
    c.note(&format!("{name}: mit einem Glied in 8 s {hoch:.1} m voraus, {dreht:.0} Grad herum; {:.1} m vom Platz, zwischen Bug und Glied {ab:.2} m", weit(b0, wo(&s, 0))));
    c.check(hoch > 6.0 && dreht > 25.0, || format!("{name}: es schiebt das Glied nicht: {hoch:.1} m, {dreht:.0} Grad"));
    c.check(e.z.abs() < 0.5 && (-0.3..0.7).contains(&ab), || format!("{name}: das Glied bleibt nicht am Bug: {:.2} m daneben, {ab:.2} m Abstand", e.z.abs()));
    // ---- the link it holds to the other one: back to its line, then to the side
    let schritt = |s: &mut Spiel, dx: f64, dz: f64| {
        let e = Eingabe { vor: (-1.2 * dz).clamp(-0.6, 0.6), seite: (1.2 * dx).clamp(-1.0, 1.0), laufen: true, ..NICHTS };
        s.tick(&e);
    };
    let ziel = Vec3::new(x + 5.0, 0.0, q);
    let mut t = 0.0;
    while weit(wo(&s, 0), ziel) > 0.35 && t < 60.0 {
        let o = wo(&s, 0);
        schritt(&mut s, ziel.x - o.x, ziel.z - o.z);
        t += DT;
    }
    lauf(&mut s, 120, &NICHTS);
    let bereit = s.gefecht.as_ref().and_then(|g| g.kandidat(&s.sim, 2));
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    let zwei = bis(&mut s, 16.0, &NICHTS, |s| s.gefecht.as_ref().is_some_and(|g| g.reihe(0).len() == 2));
    c.check(zwei.is_some(), || format!("{name}: mit dem Boot koppeln zwei Glieder nicht: {bereit:?} bei x = {:.1}, z = {:.1} ({})", wo(&s, 0).x, wo(&s, 0).z, ansage(&s)));
    let l = (wo(&s, 0) - wo(&s, 1)).length();
    c.check((l - teilung).abs() < 0.1, || format!("{name}: sie liegen {l:.2} m auseinander, nicht {teilung:.2} m"));
    // ---- V: its link comes off the row with it; V: the boat goes
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    lauf(&mut s, 30, &NICHTS);
    let (r1, h1) = s.gefecht.as_ref().map_or((0, None), |g| (g.reihe(0).len(), g.geschoben(2)));
    c.check(r1 == 1 && h1 == Some(0), || format!("{name}: V löst nicht das Glied: Reihe {r1}, das Boot hält {h1:?}"));
    lauf(&mut s, 5 * 60, &Eingabe { seite: -1.0, laufen: true, ..NICHTS });
    lauf(&mut s, 3 * 60, &NICHTS);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    lauf(&mut s, 30, &NICHTS);
    c.check(s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.is_empty()), || format!("{name}: das Boot kommt nicht los ({})", ansage(&s)));
    let (o, p) = (wo(&s, 0), wo(&s, 2));
    lauf(&mut s, 6 * 60, &Eingabe { vor: -1.0, ..NICHTS });
    c.check(weit(o, wo(&s, 0)) < 0.5 && weit(p, wo(&s, 2)) > 4.0, || format!("{name}: rückwärts zieht es das Glied {:.1} m mit", weit(o, wo(&s, 0))));
    // ---- a hole in the link: it goes down, the boat stays afloat
    if let Some(gf) = s.gefecht.as_mut() {
        gf.beenden(&mut s.sim, 1, game2_core::panzer::Ende::Ausgebrannt, false);
    }
    lauf(&mut s, 25 * 60, &NICHTS);
    let tief = fluss::SPIEGEL - wo(&s, 1).y;
    c.check(tief > 1.8 && glied(&s, 2).schwimmt && glied(&s, 0).schwimmt, || format!("{name}: das getroffene Glied sinkt nicht: {tief:.1} m"));
    Ok(())
}

/// what the one on foot is told now
fn zettel(s: &Spiel) -> String {
    s.hinweis.as_ref().map_or(String::new(), |h| h.text.clone())
}

/// one bay afloat alone: nobody gets into it; hit it sinks, without the water that went along with it
fn allein(c: &mut Ctx, g: &Arc<Gelaende>, z: &Zug) -> Result<(), String> {
    let n = z.glied.name();
    let mut s = spiel(g, &[(z.glied, 850.0, 560.0, OST)])?;
    aufs_wasser(&mut s, 0, 940.0, 560.0, 0.0);
    lauf(&mut s, 120, &NICHTS);
    s.benutzen("panzer:0");
    lauf(&mut s, 30, &NICHTS);
    c.check(s.modus == Modus::ZuFuss, || format!("{n}: man sitzt in dem Glied"));
    let masse = |s: &Spiel| s.sim.mass(panzer(s, 0).koerper).map_or(0.0, |m| m.mass);
    let (frei, vorher) = (glied(&s, 0).frei, masse(&s));
    if let Some(gf) = s.gefecht.as_mut() {
        gf.beenden(&mut s.sim, 0, game2_core::panzer::Ende::Ausgebrannt, false);
    }
    lauf(&mut s, 25 * 60, &NICHTS);
    let tief = fluss::SPIEGEL - wo(&s, 0).y;
    c.note(&format!("{n}: allein {frei:.2} m über dem Wasser, {vorher:.0} kg bewegen sich mit ihm; getroffen liegt es {tief:.1} m tief und wiegt {:.0} kg", masse(&s)));
    c.check(frei > 0.3 && tief > 1.5, || format!("{n}: das getroffene Glied sinkt nicht: {tief:.2} m"));
    c.check(vorher > z.glied.werte().masse + 500.0 && (masse(&s) - z.glied.werte().masse).abs() < 1.0, || format!("{n}: es sinkt mit {:.0} kg", masse(&s)));
    Ok(())
}

fn aussteigen(c: &mut Ctx, g: &Arc<Gelaende>, z: &Zug) -> Result<(), String> {
    let mut s = zug(g, z)?;
    let (laster, glieder, boot) = wer(z, &s);
    for k in [boot, laster[0]] {
        let (n, soll) = (panzer(&s, k).bau.art.name(), panzer(&s, k).bau.art.hinweis());
        einsteigen(&mut s, k);
        lauf(&mut s, 30, &NICHTS);
        let raus = s.panzer_aussteigen();
        lauf(&mut s, 120, &NICHTS);
        let zu = zettel(&s);
        let bei = panzer(&s, k).lage(&s.sim).inverse_transform_point(s.figur.position);
        s.tick(&Eingabe { benutzen: true, ..NICHTS });
        c.note(&format!("{n}: ausgestiegen bei {bei:.1?}, die Füße {:.1} m hoch: „{zu}“", s.figur.position.y));
        c.check(raus && zu == soll && s.modus == Modus::ImPanzer && s.gefecht.as_ref().is_some_and(|g| g.mein == k), || format!("{n}: neben ihm bei {bei:.1?} heißt es „{zu}“"));
        s.panzer_aussteigen();
    }
    // ---- from the bank through the shallow water to the boat's side
    let n = z.boot.name();
    let b = wo(&s, boot);
    s.figur = CharacterState::new(Vec3::new(b.x - 9.0, g.hoehe(b.x - 9.0, b.z) + 0.05, b.z));
    s.gier = OST;
    // (he looks at it: a little down)
    s.kamera.yaw = OST;
    s.kamera.pitch = -0.2;
    s.kamera_setzen();
    lauf(&mut s, 10, &NICHTS);
    let fern = zettel(&s);
    let nah = bis(&mut s, 20.0, &Eingabe { vor: 1.0, ..NICHTS }, |s| zettel(s) == z.boot.hinweis());
    c.note(&format!("{n}: vom Ufer her nach {:.1} s, die Füße {:.2} m unter dem Wasser", nah.unwrap_or(99.0), fluss::SPIEGEL - s.figur.position.y));
    c.check(fern.is_empty() && nah.is_some(), || format!("{n}: vom Ufer her heißt es erst „{fern}“, dann „{}“ bei x = {:.1} (das Boot liegt bei {:.1})", zettel(&s), s.figur.position.x, b.x));
    // ---- the keys that go from one vehicle to the next leave the links out
    einsteigen(&mut s, boot);
    let anzahl = s.gefecht.as_ref().map_or(0, |g| g.panzer.len());
    let mut war = Vec::new();
    for _ in 0..2 * anzahl {
        s.panzer_wechseln(1);
        war.extend(s.gefecht.as_ref().map(|g| g.mein));
    }
    c.check(laster.iter().all(|k| war.contains(k)) && !glieder.iter().any(|k| war.contains(k)), || format!("{n}: beim Wechseln kommt man in {war:?}; die Glieder sind {glieder:?}"));
    Ok(())
}

/// all three lorries, their links, the boat, before them a Leopard 2 (0)
pub(crate) fn zug(g: &Arc<Gelaende>, z: &Zug) -> Result<Spiel, String> {
    let r = fluss::RAMPEN[0].0;
    let mut s = spiel(g, &[(game2_core::bauart::Art::Leopard, r[0] - 18.0, r[1] - 14.0, OST)])?;
    faltbruecke::hinstellen(&mut s, &|a| [z.laster, z.glied, z.boot].contains(&a));
    lauf(&mut s, 120, &NICHTS);
    Ok(s)
}

/// what stands in the list where: the lorries, the links, the boat
pub(crate) fn wer(z: &Zug, s: &Spiel) -> (Vec<usize>, Vec<usize>, usize) {
    let von = |a| (0..s.gefecht.as_ref().map_or(0, |g| g.panzer.len())).filter(|&k| panzer(s, k).bau.art == a).collect::<Vec<_>>();
    (von(z.laster), von(z.glied), von(z.boot).first().copied().unwrap_or(0))
}

/// the ferry, built by the crews; the player watches from the boat
pub(crate) fn gebaut(c: &mut Ctx, g: &Arc<Gelaende>, z: &Zug) -> Result<Spiel, String> {
    let name = z.glied.name();
    let mut s = zug(g, z)?;
    let (laster, glieder, boot) = wer(z, &s);
    c.check(laster.len() == GLIEDER && glieder.len() == GLIEDER && glied(&s, boot).schwimmt, || format!("{name}: {} Lastwagen, {} Glieder, das Boot schwimmt: {}", laster.len(), glieder.len(), glied(&s, boot).schwimmt));
    einsteigen(&mut s, boot);
    s.tick(&Eingabe { waffe: Some(0), ..NICHTS });
    let sagt = ansage(&s);
    let fertig = |s: &Spiel| s.gefecht.as_ref().is_some_and(|g| g.schwimm.faehren.first().is_none_or(|f| f.fertig));
    let da = s.gefecht.as_ref().is_some_and(|g| !g.schwimm.faehren.is_empty());
    let t = bis(&mut s, 500.0, &NICHTS, fertig);
    let stand = stand(&s);
    c.note(&format!("{name}: Fähre in {:.0} s", t.unwrap_or(999.0)));
    c.check(da && t.is_some() && s.gefecht.as_ref().is_some_and(|g| !g.schwimm.faehren.is_empty()), || format!("{name}: die Fähre wird nicht fertig ({sagt}): {stand}"));
    if da && t.is_some() { Ok(s) } else { Err(String::from("keine Fähre")) }
}

fn stand(s: &Spiel) -> String {
    let Some(f) = s.gefecht.as_ref().and_then(|g| g.schwimm.faehren.first()) else { return String::from("kein Plan") };
    let o = |k: &usize| { let o = wo(s, *k); format!("({:.1}, {:.1})", o.x, o.z) };
    format!("{:?} {:?}; Laster {:?}; Glieder {:?}; Boot {}", f.tut, f.fahrt, f.laster.iter().map(o).collect::<Vec<_>>(), f.glieder.iter().map(o).collect::<Vec<_>>(), o(&f.boot))
}

fn faehrbau(c: &mut Ctx, g: &Arc<Gelaende>, z: &Zug) -> Result<(), String> {
    let name = z.glied.name();
    let mut s = gebaut(c, g, z)?;
    let (laster, glieder, boot) = wer(z, &s);
    let r = fluss::RAMPEN[0].0;
    let reihe = s.gefecht.as_ref().map_or(0, |g| g.reihe(glieder[0]).len());
    c.check(reihe == GLIEDER, || format!("{name}: {reihe} Glieder hängen aneinander"));
    let vorn = glieder.iter().copied().min_by(|a, b| wo(&s, *a).x.total_cmp(&wo(&s, *b).x)).unwrap_or(0);
    let hinten = glieder.iter().copied().max_by(|a, b| wo(&s, *a).x.total_cmp(&wo(&s, *b).x)).unwrap_or(0);
    c.check(glied(&s, vorn).liegt() && !glied(&s, hinten).liegt() && glied(&s, hinten).ausgelegt(), || format!("{name}: die Rampen liegen nicht am Ufer"));
    // ---- the lorries wait or are home, dry, empty
    c.check(laster.iter().all(|&k| wo(&s, k).x < r[0] && auf_dem_laster(&s, k).is_none()), || format!("{name}: die Lastwagen: {}", stand(&s)));
    // ---- a battle tank onto its middle
    let leer: Vec<f64> = glieder.iter().map(|&k| glied(&s, k).frei).collect();
    einsteigen(&mut s, 0);
    let m = wo(&s, glieder[1]);
    let drauf = fahren(&mut s, 0, &[[r[0] - 16.0, r[1]], [r[0], r[1]], [r[0] + 16.0, r[1]], [m.x, m.z]], 2.2, 60.0, |_| {});
    lauf(&mut s, 5 * 60, &Eingabe { bremse: true, ..NICHTS });
    let voll: Vec<f64> = glieder.iter().map(|&k| glied(&s, k).frei).collect();
    c.note(&format!("{name}: leer {leer:.2?} m über dem Wasser, unter dem Leopard 2 {voll:.2?} m"));
    c.check(drauf && voll.iter().all(|f| *f > 0.05) && voll.iter().zip(&leer).any(|(v, l)| l - v > 0.12), || format!("{name}: der Leopard 2 steht nicht auf der Fähre: x = {:.1}, {voll:.2?}", wo(&s, 0).x));
    // ---- the boat pushes it over the river: ramps up, sideways, ramps down on the far bank
    einsteigen(&mut s, boot);
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 12 * 60, &NICHTS);
    let drueben = fluss::RAMPEN[3].0;
    let rutscht = weit(wo(&s, 0), wo(&s, glieder[1]));
    let mut t = 0.0;
    let mut gelegt = false;
    while t < 400.0 {
        let o = wo(&s, hinten);
        let dz = drueben[1] - o.z;
        // (first down the stream to the other ramp's line, then over)
        let quer = if dz.abs() < 1.2 { 1.0 } else { ((r[0] + 45.0 - o.x) * 0.3).clamp(-1.0, 1.0) };
        let e = Eingabe { vor: (-0.6 * dz).clamp(-1.0, 1.0), seite: quer, laufen: true, ..NICHTS };
        s.tick(&e);
        t += DT;
        let e = usize::from(panzer(&s, hinten).lage(&s.sim).rot.rotate(Vec3::new(0.0, 0.0, 1.0)).x < 0.0);
        if dz.abs() < 1.2 && s.takt.is_multiple_of(30) && s.gefecht.as_ref().is_some_and(|g| g.rampe_reicht(&s.sim, hinten, e)) {
            lauf(&mut s, 180, &NICHTS);
            s.tick(&Eingabe { auf: true, ..NICHTS });
            gelegt = bis(&mut s, 30.0, &NICHTS, |s| glied(s, hinten).liegt()).is_some();
            break;
        }
    }
    let mit = weit(wo(&s, 0), wo(&s, glieder[1]));
    c.note(&format!("{name}: in {t:.0} s über den Fluss; der Leopard 2 stand {rutscht:.2} m neben der Mitte, jetzt {mit:.2} m"));
    c.check(gelegt, || format!("{name}: die Fähre legt drüben nicht an: x = {:.1}, z = {:.1} ({})", wo(&s, hinten).x, wo(&s, hinten).z, ansage(&s)));
    c.check((mit - rutscht).abs() < 0.8, || format!("{name}: der Leopard 2 rutscht auf der Fähre {:.1} m", (mit - rutscht).abs()));
    einsteigen(&mut s, 0);
    let runter = fahren(&mut s, 0, &[[drueben[0] - 14.0, drueben[1]], [drueben[0], drueben[1]], [drueben[0] + 14.0, drueben[1]]], 2.4, 60.0, |_| {});
    c.check(runter, || format!("{name}: der Leopard 2 kommt drüben nicht hinunter: x = {:.1}, z = {:.1}", wo(&s, 0).x, wo(&s, 0).z));
    c.check(glieder.iter().all(|&k| panzer(&s, k).wasser.rumpf.voll < 0.01), || format!("{name}: ein Glied hat Wasser gezogen"));
    // ---- away with it
    einsteigen(&mut s, boot);
    s.tick(&Eingabe { waffe: Some(1), ..NICHTS });
    let sagt = ansage(&s);
    let t = bis(&mut s, 700.0, &NICHTS, |s| s.gefecht.as_ref().is_some_and(|g| g.schwimm.faehren.is_empty()));
    c.note(&format!("{name}: abgebaut in {:.0} s", t.unwrap_or(999.0)));
    c.check(t.is_some(), || format!("{name}: die Fähre wird nicht abgebaut ({sagt}): {}", stand(&s)));
    let oben = laster.iter().filter(|&&k| auf_dem_laster(&s, k).is_some()).count();
    let daneben = laster.iter().map(|&k| z.plaetze.iter().map(|p| weit(wo(&s, k), Vec3::new(p[0], 0.0, p[1]))).fold(f64::INFINITY, f64::min)).fold(0.0, f64::max);
    c.check(oben == GLIEDER && daneben < 2.5, || format!("{name}: {oben} Glieder sind verladen, ein Lastwagen steht {daneben:.1} m neben seinem Platz"));
    Ok(())
}
