// t_kran -- (Munster) game2 --test kran: the three crane lorries, without a window, worked with the game's own input; `--nur NAME`: one of them
// (kranwagen, kran_mittel, kran_leicht); `--bruch WAS`: something is wrong on purpose (see `brechen`), then the checks have to fail
//
//   fahren     it drives, stops and turns without tipping, its boom stowed; on its outriggers it does not move off and says why
//   stuetzen   up on its pads and level, on the flat and across a slope; not where it is too steep, not beside a wall; folded up it drives again
//   umladen    a pallet from the ground onto a lorry's open bed; its sides shut it goes along; what stands on another
//   versetzen  a Wolf from one place to another; a light wreck; what sits in one's way of slinging
//   grenzen    too heavy, too far out, no outriggers: it stops by itself and never tips
//   anstossen  the load against a wall, the boom against a wall
//   ruhig      nothing moves: the rope, the load, the vehicle do not either; the hook swings and comes to rest
//   gleich     the same twice; everything back with R; its end drops the load
//   platz      on the training area: each can stand on its pads where it waits, the loads about it lie still and in reach

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::kran::{Kranstand, Was, AUSFAHREN, DREHEN, HAKEN, HEBEN};
use game2_core::ladung::{Halt, SORTEN};
use game2_core::panzer::{Ende, Panzer, Platz};
use game2_core::spiel::{Eingabe, Spiel, DT};
use game2_core::welt::{kiste, EBENE_WELT};
use physics::math::{atan2, clamp, sqrt};
use physics::{Iso, Quat, RigidBody, Shape, Vec3};

use crate::t_ladung::{halt, nr, schief, wo};
use crate::t_panzer::{lage, lauf, neigung, p, GRAD};
use crate::Ctx;

/// the plain's middle
const X: f64 = 60_000.0;
const RUHE: Eingabe = crate::t_jet::NICHTS;

pub fn run(c: &mut Ctx) {
    let nur = crate::arg("--nur");
    for u in UEBUNGEN.iter().filter(|u| nur.as_ref().is_none_or(|n| n == u.art.datei())) {
        for (name, f) in [("fahren", fahren as fn(&mut Ctx, &Uebung) -> Result<(), String>), ("stuetzen", stuetzen), ("umladen", umladen), ("versetzen", versetzen), ("grenzen", grenzen), ("anstossen", anstossen), ("ruhig", ruhig), ("gleich", gleich)] {
            let vorher = c.failed;
            if let Err(e) = f(c, u) {
                c.check(false, || e);
            }
            if c.failed > vorher {
                c.note(&format!("({} {name}: {} Fehler)", u.art.datei(), c.failed - vorher));
            }
        }
    }
    if nur.is_none() {
        if let Err(e) = platz(c) {
            c.check(false, || e);
        }
    }
}

/// what each crane is tried with: how steep its boom stands for what is seven to nine metres away, where the Wolf goes, the load it takes too far out
/// (its place beside the crane), the one whose rope has to hang still (its place, where the empty hook swings before), a crate beside a wall
struct Uebung {
    art: Art,
    steil: f64,
    wolf: [f64; 2],
    schwer: (&'static str, f64),
    still: (f64, [f64; 2]),
}

const UEBUNGEN: [Uebung; 3] = [
    Uebung { art: Art::Kranwagen, steil: 62.0, wolf: [3.0, 9.0], schwer: ("ladung_aggregat", 7.0), still: (8.0, [8.0, 6.0]) },
    Uebung { art: Art::KranMittel, steil: 62.0, wolf: [3.0, 9.0], schwer: ("ladung_aggregat", 7.0), still: (8.0, [7.0, 4.0]) },
    Uebung { art: Art::KranLeicht, steil: 50.0, wolf: [4.2, 5.0], schwer: ("ladung_luftpalette", 6.0), still: (6.0, [6.0, 3.0]) },
];

/// a plain with the crane in its middle (it looks to where z falls, its left is where x falls: a boom turned by a positive angle), the player in it
fn mit_kran(art: Art) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    kiste(&mut s.sim, Vec3::new(X - 900.0, -1.0, -900.0), Vec3::new(X + 900.0, 0.0, 1500.0));
    hinein(&mut s, art, Vec3::new(X, 0.02, 0.0));
    Ok(s)
}

fn hinein(s: &mut Spiel, art: Art, o: Vec3) {
    let k = s.gefecht.as_ref().map_or(0, |g| g.panzer.len());
    s.panzer_dazu(art, (o, 0.0), (o, 0.0));
    brechen(s, k);
    lauf(s, 60, &RUHE);
    s.benutzen(&format!("panzer:{k}"));
    lauf(s, 60, &RUHE);
}

fn bruch(was: &str) -> bool {
    crate::arg("--bruch").is_some_and(|b| b == was)
}

/// what is wrong with the crane when one asks for it: `lahm` a third of its speed (fahren), `flach` it does not rise on its pads (stuetzen), `schief` its
/// hook hangs beside the boom (umladen, versetzen), `stark` ten times the table (grenzen), `geist` its boom feels nothing (anstossen); `zittert`
/// (ruhig), `anders` (gleich), `zugestellt` and `schleift` (the load is not lifted before the boom comes in: platz) are in their exercises
fn brechen(s: &mut Spiel, k: usize) {
    let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(k)) else { return };
    let mut b = (*p.bau).clone();
    if bruch("lahm") {
        b.w.vor /= 3.0;
    }
    if let Some(kb) = b.kran.as_mut() {
        if bruch("flach") {
            kb.hebt = 0.02;
        }
        if bruch("schief") {
            kb.kopf.x += 2.0;
        }
        if bruch("stark") {
            kb.tragkraft.iter_mut().for_each(|t| t[1] *= 10.0);
        }
        if bruch("geist") {
            kb.ausleger[2] += 500.0;
        }
    }
    p.bau = Arc::new(b);
}

/// another vehicle on the plain -> its number
fn wagen(s: &mut Spiel, art: Art, x: f64, z: f64, gier: f64) -> usize {
    let o = (Vec3::new(X + x, 0.02, z), gier);
    s.panzer_dazu(art, o, o);
    s.gefecht.as_ref().map_or(0, |g| g.panzer.len() - 1)
}

fn last(s: &mut Spiel, art: &str, x: f64, y: f64, z: f64) -> usize {
    let Some(g) = s.gefecht.as_mut() else { return 0 };
    g.ladung.dazu(&mut s.sim, nr(art), Vec3::new(X + x, y, z), 0.0);
    g.ladung.stuecke.len() - 1
}

fn der(s: &Spiel, k: usize) -> &Panzer {
    s.gefecht.as_ref().map(|g| &g.panzer[k]).unwrap_or_else(|| unreachable!())
}

fn ort(s: &Spiel, k: usize) -> Iso {
    der(s, k).lage(&s.sim)
}

fn text(s: &Spiel) -> String {
    s.meldung.as_ref().map(|m| m.text.clone()).unwrap_or_default()
}

pub(crate) fn stand(s: &Spiel) -> Kranstand {
    s.gefecht.as_ref().and_then(|g| g.kranstand(&s.sim, g.mein)).unwrap_or_else(|| unreachable!())
}

fn tempo(s: &Spiel) -> [f64; 4] {
    p(s).kran.as_ref().map_or([0.0; 4], |k| k.tempo)
}

/// the same for so many ticks -> whether it was said meanwhile (a hint goes again after a few seconds)
fn sagt(s: &mut Spiel, n: u32, e: &Eingabe, was: &str) -> bool {
    let mut da = false;
    for _ in 0..n {
        s.tick(e);
        da |= text(s) == was;
    }
    da
}

fn taste(s: &mut Spiel, e: Eingabe) {
    s.tick(&e);
    lauf(s, 2, &RUHE);
}

/// out onto its pads, the player in the crane's cab -> s (it refuses: at once back)
pub(crate) fn aufbauen(s: &mut Spiel) -> f64 {
    taste(s, Eingabe { platz: Some(1), ..RUHE });
    taste(s, Eingabe { arbeit: true, ..RUHE });
    let mut n = 0;
    while p(s).kran.as_ref().is_some_and(|k| k.stuetzt && !k.bereit()) && n < 60 * 40 {
        s.tick(&RUHE);
        n += 1;
    }
    n as f64 * DT
}

/// the pallet that waits beside the player's crane
pub(crate) fn uebungslast(s: &Spiel) -> Option<usize> {
    let (g, o) = (s.gefecht.as_ref()?, lage(s).pos);
    let weit = |n: usize| (wo(s, n).pos - o).length();
    // (not one with something on it)
    let frei = |n: usize| (0..g.ladung.stuecke.len()).map(|m| wo(s, m).pos - wo(s, n).pos).all(|d| d.y < 0.1 || d.x * d.x + d.z * d.z > 0.25);
    (0..g.ladung.stuecke.len()).filter(|&n| ["ladung_palette", "ladung_palette_kanister"].contains(&SORTEN[g.ladung.stuecke[n].sorte].datei) && weit(n) < 14.0 && frei(n)).min_by(|&a, &b| weit(a).total_cmp(&weit(b)))
}

/// the levers until the crane stands so: turned towards a place, at this angle, its hook over the place.  false: it did not get there
pub(crate) fn hin(s: &mut Spiel, ziel: Vec3, winkel: f64) -> bool {
    let mut steht = 0;
    for _ in 0..60 * 150 {
        let l = lage(s);
        let b = p(s).bau.clone();
        let q = l.inverse_transform_point(ziel);
        let (dx, dz) = (q.x, q.z - b.turm_z);
        let k = stand(s);
        let (dreh, weit) = (game::camera::wrap_angle(atan2(dx, dz) - k.dreht), sqrt(dx * dx + dz * dz));
        let steil = winkel * GRAD - k.winkel;
        let fehlt = weit - k.weit;
        let da = dreh.abs() * weit < 0.04 && steil.abs() < 0.3 * GRAD && fehlt.abs() < 0.04;
        steht = if da && tempo(s)[..3] == [0.0; 3] { steht + 1 } else { 0 };
        if steht > 2 {
            return true;
        }
        let zieht = |f: f64, eng: f64, v: f64| if f.abs() < eng { 0.0 } else { clamp(f * v, -1.0, 1.0) + 0.04 * f.signum() };
        // (first up, then round, then out: as one does it over what stands about)
        let hoch = steil.abs() < 6.0 * GRAD;
        s.tick(&Eingabe { vor: zieht(steil, 0.2 * GRAD, 9.0), seite: if hoch { -zieht(dreh, 0.02 / weit.max(1.0), 5.0) } else { 0.0 }, kran: [if hoch && dreh.abs() < 0.2 { zieht(fehlt, 0.02, 0.6) } else { 0.0 }, 0.0], ..RUHE });
        if p(s).kran.as_ref().is_some_and(|k| k.voll || k.stoesst) && tempo(s) == [0.0; 4] {
            steht -= 1;
            if steht < -120 {
                return false;
            }
        }
    }
    false
}

/// the hook (or the load) up or down until it is so high over what is under it
fn winde(s: &mut Spiel, hoch: f64) {
    let mut still = 0;
    for _ in 0..60 * 90 {
        let u = stand(s).ueber - hoch;
        if u.abs() < 0.03 || still > 90 {
            break;
        }
        still = if tempo(s)[HAKEN] == 0.0 { still + 1 } else { 0 };
        s.tick(&Eingabe { sinken: u > 0.0, bremse: u < 0.0, ..RUHE });
    }
    lauf(s, 60, &RUHE);
}

/// a load over to a place, then so high over what is under it.  A boom that comes in lowers what hangs from it: by so much it goes up first
fn hinueber(s: &mut Spiel, ziel: Vec3, winkel: f64, hoch: f64) -> Result<(), String> {
    let q = lage(s).inverse_transform_point(ziel) - Vec3::Z * p(s).bau.turm_z;
    let (sn, cs) = physics::math::sincos(winkel * GRAD);
    let sinkt = (stand(s).weit - sqrt(q.x * q.x + q.z * q.z)).max(0.0) * sn / cs;
    if !bruch("schleift") {
        let u = stand(s).ueber;
        winde(s, u + sinkt);
    }
    if !hin(s, ziel, winkel) {
        return Err(format!("{}: die Last kommt nicht hinüber: {:?} „{}“", p(s).bau.art.name(), stand(s), text(s)));
    }
    lauf(s, 60 * 5, &RUHE);
    winde(s, hoch);
    Ok(())
}

/// the lorry with its sides open that is nearest to a crane
fn offener_lkw(s: &Spiel, kran: usize) -> Option<usize> {
    let (g, da) = (s.gefecht.as_ref()?, ort(s, kran).pos);
    let weit = |i: usize| (ort(s, i).pos - da).length();
    (0..g.panzer.len()).filter(|&i| i != kran && g.panzer[i].bau.lkwbett.is_some() && g.panzer[i].offen).min_by(|&a, &b| weit(a).total_cmp(&weit(b)))
}

/// the middle of a lorry's bed; where a load stands from there (sideways, over the floor, along)
fn bettmitte(s: &Spiel, lkw: usize) -> Result<Vec3, String> {
    let b = der(s, lkw).bau.bett().ok_or("der Lkw hat keine Ladefläche")?;
    Ok(Vec3::new(0.0, b[0], 0.5 * (b[1] + b[2])))
}

/// the hook over a place, down to where one can sling what stands there, slung, tight, up
pub(crate) fn aufnehmen(s: &mut Spiel, ziel: Vec3, winkel: f64, hoch: f64) -> Result<(), String> {
    if !hin(s, ziel, winkel) {
        return Err(format!("der Haken kommt nicht über die Last: {:?} „{}“", stand(s), text(s)));
    }
    lauf(s, 60 * 6, &RUHE);
    for _ in 0..60 * 60 {
        if stand(s).greift.is_some_and(|g| g.passt && g.darueber < 0.6) {
            break;
        }
        s.tick(&Eingabe { sinken: true, ..RUHE });
    }
    lauf(s, 60, &RUHE);
    s.tick(&Eingabe { kuppeln: true, ..RUHE });
    if stand(s).last.is_none() {
        return Err(format!("nicht angeschlagen: „{}“ {:?}", text(s), stand(s).greift));
    }
    lauf(s, 60, &RUHE);
    for _ in 0..60 * 90 {
        let k = stand(s);
        if k.last.is_some_and(|l| l.1) && k.ueber > hoch || k.voll {
            break;
        }
        s.tick(&Eingabe { bremse: true, ..RUHE });
    }
    lauf(s, 90, &RUHE);
    Ok(())
}

/// down, until it stands, and off the hook
pub(crate) fn absetzen(s: &mut Spiel) -> Result<(), String> {
    let mut n = 0;
    while stand(s).last.is_some_and(|l| l.1) && n < 60 * 90 {
        s.tick(&Eingabe { sinken: true, ..RUHE });
        n += 1;
    }
    lauf(s, 60 * 2, &Eingabe { sinken: true, ..RUHE });
    lauf(s, 60, &RUHE);
    s.tick(&Eingabe { kuppeln: true, ..RUHE });
    if stand(s).last.is_some() {
        return Err(format!("sie löst sich nicht: „{}“ {:?}", text(s), stand(s)));
    }
    Ok(())
}

fn fahren(c: &mut Ctx, u: &Uebung) -> Result<(), String> {
    let mut s = mit_kran(u.art)?;
    let l = lage(&s);
    c.check(neigung(&l) < 0.5 && l.pos.y.abs() < 0.08, || format!("er steht {:.2} Grad schief, {:.3} m hoch", neigung(&l), l.pos.y));
    taste(&mut s, Eingabe { platz: Some(0), ..RUHE });
    lauf(&mut s, 60 * 30, &Eingabe { vor: 1.0, ..RUHE });
    let v = p(&s).tempo(&s.sim);
    c.check(v > 17.0 && v < 26.0, || format!("nach 30 s fährt er {:.0} km/h", v * 3.6));
    // ---- hard round at full speed: it leans, it does not fall over, its boom stays where it is
    let mut schief = 0.0f64;
    for _ in 0..60 * 6 {
        s.tick(&Eingabe { vor: 1.0, seite: 1.0, ..RUHE });
        schief = schief.max(neigung(&lage(&s)));
    }
    let q = p(&s);
    c.check(schief < 9.0 && q.turm == 0.0 && q.rohr == 0.0, || format!("in der Kurve neigt er sich {schief:.1} Grad, der Ausleger steht {:.2}/{:.2}", q.turm, q.rohr));
    taste(&mut s, Eingabe { arbeit: true, ..RUHE });
    c.check(text(&s) == "Zum Abstützen erst anhalten." && !p(&s).kran_haelt(), || format!("im Fahren: „{}“", text(&s)));
    let mut n = 0;
    while p(&s).tempo(&s.sim).abs() > 0.05 && n < 60 * 20 {
        s.tick(&Eingabe { bremse: true, ..RUHE });
        n += 1;
    }
    c.check(n < 60 * 7, || format!("er bremst {:.1} s", n as f64 * DT));
    c.note(&format!("{:.0} km/h, in der Kurve {schief:.1} Grad, Bremsen {:.1} s", v * 3.6, n as f64 * DT));
    // ---- on its pads it stays, whoever steps on the pedal, and says why
    let dauert = aufbauen(&mut s);
    taste(&mut s, Eingabe { platz: Some(0), ..RUHE });
    lauf(&mut s, 60 * 5, &RUHE);
    let a = lage(&s);
    lauf(&mut s, 60 * 4, &Eingabe { vor: 1.0, seite: 0.5, ..RUHE });
    let b = lage(&s);
    c.check((a.pos - b.pos).length() < 1e-6 && text(&s).starts_with("Er fährt nicht an: Die Stützen"), || format!("auf den Stützen fährt er {:.3} m: „{}“", (a.pos - b.pos).length(), text(&s)));
    // ---- folded up it drives again
    taste(&mut s, Eingabe { arbeit: true, ..RUHE });
    let mut n = 0;
    while p(&s).kran_haelt() && n < 60 * 60 {
        s.tick(&RUHE);
        n += 1;
    }
    c.check(!p(&s).kran_haelt(), || format!("nach einer Minute hat er nicht eingepackt: {:?}", stand(&s)));
    lauf(&mut s, 60 * 5, &Eingabe { vor: 1.0, ..RUHE });
    let weg = (lage(&s).pos - b.pos).length();
    c.check(weg > 5.0, || format!("nach dem Einpacken fährt er {weg:.1} m"));
    c.note(&format!("steht nach {dauert:.1} s auf den Stützen, eingepackt nach {:.1} s", n as f64 * DT));
    Ok(())
}

fn stuetzen(c: &mut Ctx, u: &Uebung) -> Result<(), String> {
    // ---- across slopes: level where the pads reach, else it says so and stays on its wheels
    for (grad, geht) in [(0.0, true), (2.5, true), (9.0, false)] {
        let mut s = crate::t_spiel::nachbau_spiel()?;
        let q = Quat::from_axis_angle(Vec3::new(0.3, 0.0, 1.0).normalize_or_zero(), grad * GRAD);
        s.sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(40.0, 0.5, 40.0)), Iso::new(Vec3::new(X, 0.0, 0.0) - q.rotate(Vec3::new(0.0, 0.5, 0.0)), q)).with_layers(EBENE_WELT, u32::MAX)).map_err(|_| "kein Boden")?;
        hinein(&mut s, u.art, Vec3::new(X, 0.05, 0.0));
        let a = lage(&s);
        aufbauen(&mut s);
        lauf(&mut s, 60, &RUHE);
        let b = lage(&s);
        if geht {
            let k = stand(&s);
            c.check(k.hoch == 1.0 && neigung(&b) < 0.01 && b.pos.y - a.pos.y > 0.15, || format!("bei {grad} Grad Hang steht er {:.2} Grad schief, {:.2} m gehoben: „{}“", neigung(&b), b.pos.y - a.pos.y, text(&s)));
            // (every pad stands on the ground, every wheel is off it)
            let (p, kb) = (p(&s), p(&s).bau.kran.clone().ok_or("kein Kran")?);
            for [_, st] in kb.stuetzen {
                let fuss = game2_core::panzer::gelenk_iso(&p.bau, &b, 0.0, 0.0, &p.gelenke, st).pos - Vec3::Y * kb.fuss;
                let u = q.inverse_rotate(fuss - Vec3::new(X, 0.0, 0.0)).y;
                c.check(u.abs() < 0.03, || format!("bei {grad} Grad Hang steht ein Teller {u:.3} m über dem Boden"));
            }
            for (z, x) in p.bau.achsen.iter().zip(&p.bau.spur_je) {
                let r = b.transform_point(Vec3::new(*x, 0.0, *z));
                c.check(q.inverse_rotate(r - Vec3::new(X, 0.0, 0.0)).y > 0.0, || String::from("ein Rad steht noch auf dem Boden"));
            }
        } else {
            c.check(!p(&s).kran_haelt() && text(&s) == "Der Boden ist hier zu schräg für die Stützen.", || format!("bei {grad} Grad Hang: „{}“", text(&s)));
        }
    }
    // ---- a wall beside it: no room for the beams
    let mut s = mit_kran(u.art)?;
    kiste(&mut s.sim, Vec3::new(X + 2.2, 0.0, -9.0), Vec3::new(X + 2.6, 3.0, 9.0));
    aufbauen(&mut s);
    c.check(!p(&s).kran_haelt() && text(&s) == "Neben dem Kranwagen ist kein Platz für die Stützen.", || format!("neben der Mauer: „{}“", text(&s)));
    Ok(())
}

fn umladen(c: &mut Ctx, u: &Uebung) -> Result<(), String> {
    let mut s = mit_kran(u.art)?;
    let lkw = wagen(&mut s, Art::ManSv, 8.2, -2.0, 0.0);
    let palette = last(&mut s, "ladung_palette", -7.0, 0.0, -1.0);
    let fass = last(&mut s, "ladung_fass", -7.0, 0.0, 3.0);
    let unten = last(&mut s, "ladung_kiste_gross", -5.0, 0.0, 6.0);
    let oben = last(&mut s, "ladung_kiste_mittel", -5.0, 2.0 * SORTEN[nr("ladung_kiste_gross")].halb.y + 0.002, 6.0);
    if let Some(g) = s.gefecht.as_mut() {
        g.panzer[lkw].offen = true;
    }
    aufbauen(&mut s);
    lauf(&mut s, 120, &RUHE);
    let bett = der(&s, lkw).bau.bett().ok_or("der Lkw hat keine Ladefläche")?;
    let auf = |s: &Spiel, z: f64| ort(s, lkw).transform_point(Vec3::new(0.0, bett[0], z));
    let von = wo(&s, palette).pos;
    aufnehmen(&mut s, von, u.steil, 3.2)?;
    let k = stand(&s);
    let m = SORTEN[nr("ladung_palette")].masse;
    c.check((k.gewicht - m).abs() < 0.03 * m && (k.anteil - m / k.traegt).abs() < 0.03 && schief(&wo(&s, palette)) < 2.0, || format!("am Haken {:.0} statt {m} kg, {:.2} ausgelastet, {:.1} Grad schief", k.gewicht, k.anteil, schief(&wo(&s, palette))));
    let ziel = auf(&s, 0.5 * (bett[1] + bett[2]));
    if !hin(&mut s, ziel, u.steil) {
        return Err(format!("die Palette kommt nicht über den Lkw: {:?} „{}“", stand(&s), text(&s)));
    }
    lauf(&mut s, 60 * 5, &RUHE);
    absetzen(&mut s)?;
    lauf(&mut s, 60 * 2, &RUHE);
    let rel = |s: &Spiel, n: usize| ort(s, lkw).inverse_transform_point(wo(s, n).pos);
    let a = rel(&s, palette);
    c.check((a.y - bett[0]).abs() < 0.03 && a.x.abs() < 0.3 && schief(&wo(&s, palette)) < 1.5, || format!("auf dem Lkw steht die Palette bei {a:?}, der Boden ist {:.2} m hoch, sie {:.1} Grad schief", bett[0], schief(&wo(&s, palette))));
    // ---- what something stands on stays, what stands on it goes
    let o = wo(&s, unten).pos;
    if !hin(&mut s, o, u.steil) {
        return Err(String::from("der Haken kommt nicht über die Kisten"));
    }
    lauf(&mut s, 60 * 5, &RUHE);
    winde(&mut s, 0.9);
    for _ in 0..60 * 30 {
        if stand(&s).greift.is_some_and(|g| g.name == SORTEN[nr("ladung_kiste_mittel")].name && g.passt) {
            break;
        }
        s.tick(&Eingabe { sinken: true, ..RUHE });
    }
    taste(&mut s, Eingabe { kuppeln: true, ..RUHE });
    let g = p(&s).kran.as_ref().and_then(|k| k.last).map(|l| l.was);
    c.check(g == Some(Was::Stueck(oben)), || format!("von zwei Kisten nimmt er {g:?}, nicht die obere ({oben}): „{}“", text(&s)));
    if g.is_some() {
        absetzen(&mut s)?;
    }
    // ---- a drum beside the pallet
    let o = wo(&s, fass).pos;
    aufnehmen(&mut s, o, u.steil, 3.2)?;
    let ziel = auf(&s, bett[1] + 0.8);
    if !hin(&mut s, ziel, u.steil) {
        return Err(String::from("das Fass kommt nicht über den Lkw"));
    }
    lauf(&mut s, 60 * 5, &RUHE);
    absetzen(&mut s)?;
    // (the hook out of the way)
    lauf(&mut s, 60 * 5, &Eingabe { bremse: true, ..RUHE });
    // ---- its sides shut, away with it: both go along
    s.panzer_aussteigen();
    lauf(&mut s, 60, &RUHE);
    s.benutzen(&format!("panzer:{lkw}"));
    lauf(&mut s, 60, &RUHE);
    taste(&mut s, Eingabe { auf: true, ..RUHE });
    lauf(&mut s, 60 * 3, &RUHE);
    let v = [palette, fass];
    c.check(v.iter().all(|&n| matches!(halt(&s, n), Halt::Anhaenger { k, .. } if k == lkw)), || format!("geschlossen ist nicht verzurrt: {:?} „{}“", v.map(|n| halt(&s, n)), text(&s)));
    let a = v.map(|n| rel(&s, n));
    let start = ort(&s, lkw).pos;
    lauf(&mut s, 60 * 8, &Eingabe { vor: 1.0, ..RUHE });
    lauf(&mut s, 60 * 5, &Eingabe { bremse: true, ..RUHE });
    let (weg, rutscht) = ((ort(&s, lkw).pos - start).length(), v.iter().zip(a).map(|(&n, a)| (rel(&s, n) - a).length()).fold(0.0, f64::max));
    c.check(weg > 20.0 && rutscht < 0.03, || format!("der Lkw fährt {weg:.0} m, die Ladung rutscht {rutscht:.3} m"));
    c.note(&format!("Palette auf den Lkw: {:.0} kg am Haken, danach {weg:.0} m gefahren, {:.0} mm gerutscht", k.gewicht, rutscht * 1000.0));
    Ok(())
}

fn versetzen(c: &mut Ctx, u: &Uebung) -> Result<(), String> {
    let mut s = mit_kran(u.art)?;
    let wolf = wagen(&mut s, Art::Jeep, 8.0, 0.0, 0.4);
    let wrack = wagen(&mut s, Art::Jeep, -6.8, -1.6, 0.0);
    aufbauen(&mut s);
    if let Some(g) = s.gefecht.as_mut() {
        g.beenden(&mut s.sim, wrack, Ende::Ausgebrannt, false);
    }
    lauf(&mut s, 60 * 30, &RUHE);
    let m = der(&s, wolf).gewicht();
    let a = ort(&s, wolf);
    // (high: the boom drawn in on its way lets it down)
    aufnehmen(&mut s, a.pos, (u.steil - 7.0).max(50.0), 4.5)?;
    let k = stand(&s);
    c.check((k.gewicht - m).abs() < 0.03 * m && neigung(&ort(&s, wolf)) < 3.0, || format!("der Wolf wiegt {m:.0} kg, angezeigt sind {:.0}; er hängt {:.1} Grad schief", k.gewicht, neigung(&ort(&s, wolf))));
    let ziel = Vec3::new(X + u.wolf[0], 0.0, u.wolf[1]);
    if !hin(&mut s, ziel, (u.steil - 7.0).max(50.0)) {
        return Err(format!("der Wolf kommt nicht an sein Ziel: {:?} „{}“", stand(&s), text(&s)));
    }
    // (he turns it under the hook)
    let vor = ort(&s, wolf).rot.rotate(Vec3::Z);
    lauf(&mut s, 60 * 3, &Eingabe { kran: [0.0, 1.0], ..RUHE });
    let nach = ort(&s, wolf).rot.rotate(Vec3::Z);
    let dreht = atan2(vor.cross(nach).y, vor.dot(nach)) / GRAD;
    c.check(dreht > 25.0 && dreht < 80.0, || format!("in 3 s dreht er ihn {dreht:.0} Grad"));
    lauf(&mut s, 60 * 5, &RUHE);
    absetzen(&mut s)?;
    lauf(&mut s, 60 * 3, &RUHE);
    let b = ort(&s, wolf);
    let daneben = (Vec3::new(b.pos.x, 0.0, b.pos.z) - ziel).length();
    c.check(daneben < 1.0 && neigung(&b) < 1.5 && b.pos.y.abs() < 0.1 && !der(&s, wolf).zerstoert(), || format!("er steht {daneben:.2} m daneben, {:.1} Grad schief, {:.2} m hoch", neigung(&b), b.pos.y));
    lauf(&mut s, 60 * 10, &Eingabe { bremse: true, ..RUHE });
    // ---- a wreck as well
    let a = ort(&s, wrack);
    aufnehmen(&mut s, a.pos, (u.steil - 7.0).max(50.0), 1.2)?;
    let u = ort(&s, wrack).pos.y - a.pos.y;
    c.check(u > 1.0 && der(&s, wrack).zerstoert(), || format!("das Wrack hebt er {u:.2} m"));
    c.note(&format!("Wolf {m:.0} kg, {daneben:.2} m neben dem Ziel, gedreht {dreht:.0} Grad; Wrack {:.0} kg", stand(&s).gewicht));
    // ---- the Wolf drives after all that
    s.panzer_aussteigen();
    lauf(&mut s, 60, &RUHE);
    s.benutzen(&format!("panzer:{wolf}"));
    lauf(&mut s, 60, &RUHE);
    let a = ort(&s, wolf).pos;
    lauf(&mut s, 60 * 5, &Eingabe { vor: 1.0, ..RUHE });
    c.check((ort(&s, wolf).pos - a).length() > 10.0, || format!("der abgesetzte Wolf fährt {:.1} m", (ort(&s, wolf).pos - a).length()));
    // ---- the wreck still hangs there, quiet, while nobody sits at the crane
    c.check(ort(&s, wrack).pos.y > 1.0, || String::from("das Wrack ist gefallen, als er ausstieg"));
    Ok(())
}

fn grenzen(c: &mut Ctx, u: &Uebung) -> Result<(), String> {
    // ---- on its wheels it lifts nothing
    let mut s = mit_kran(u.art)?;
    let luft = last(&mut s, u.schwer.0, u.schwer.1, 0.0, -1.0);
    taste(&mut s, Eingabe { platz: Some(1), ..RUHE });
    for e in [Eingabe { vor: 1.0, ..RUHE }, Eingabe { seite: 1.0, ..RUHE }, Eingabe { kran: [1.0, 0.0], ..RUHE }, Eingabe { sinken: true, ..RUHE }, Eingabe { kuppeln: true, ..RUHE }] {
        lauf(&mut s, 60, &e);
    }
    let q = p(&s);
    c.check((q.turm, q.rohr) == (0.0, 0.0) && !q.kran_haelt() && text(&s) == "Erst die Stützen ausfahren (B).", || format!("ohne Stützen: {:.2}/{:.2} „{}“", q.turm, q.rohr, text(&s)));
    // ---- a load far out: the boom stops where the table ends, back in it goes
    aufbauen(&mut s);
    let o = wo(&s, luft).pos;
    aufnehmen(&mut s, o, 45.0, 2.0)?;
    let m = stand(&s).gewicht;
    let gesagt = sagt(&mut s, 60 * 40, &Eingabe { kran: [1.0, 0.0], ..RUHE }, "Die Tragkraft ist erreicht: Der Kran hält an.");
    let k = stand(&s);
    c.check(k.anteil > 0.93 && k.anteil <= 1.0 && k.voll && tempo(&s)[AUSFAHREN] == 0.0, || format!("weit draußen: {:.3} ausgelastet bei {:.2} m, hält an: {}", k.anteil, k.weit, k.voll));
    c.check(gesagt, || String::from("an der Grenze sagt er nichts"));
    lauf(&mut s, 60 * 10, &Eingabe { vor: -1.0, ..RUHE });
    let n = stand(&s);
    c.check(n.anteil <= 1.0 && neigung(&lage(&s)) < 0.01, || format!("gesenkt: {:.3} ausgelastet, der Wagen {:.2} Grad schief", n.anteil, neigung(&lage(&s))));
    lauf(&mut s, 60 * 5, &Eingabe { kran: [-1.0, 0.0], ..RUHE });
    let z = stand(&s);
    c.check(z.weit < n.weit - 1.0, || format!("zurück geht es von {:.1} auf {:.1} m", n.weit, z.weit));
    c.note(&format!("{m:.0} kg: Halt bei {:.1} m, {:.0} % ausgelastet", k.weit, k.anteil * 100.0));
    // ---- a tank ten metres away: slung, pulled at, it stays on the ground, the crane on its pads
    let mut s = mit_kran(u.art)?;
    let leo = wagen(&mut s, Art::Leopard, 10.0, -2.0, 0.0);
    aufbauen(&mut s);
    lauf(&mut s, 60 * 3, &RUHE);
    let (a, w) = (ort(&s, leo), lage(&s));
    aufnehmen(&mut s, a.pos, 45.0, 1.0)?;
    lauf(&mut s, 60 * 20, &Eingabe { bremse: true, ..RUHE });
    let k = stand(&s);
    c.check(k.last.is_some_and(|l| !l.1) && k.voll && k.anteil > 0.80 && k.anteil < 1.05, || format!("am Leopard: {:.2} ausgelastet, hält an: {}, frei: {:?}", k.anteil, k.voll, k.last));
    let b = ort(&s, leo);
    c.check((b.pos - a.pos).length() < 0.25 && neigung(&b) < 2.0 && lage(&s).pos == w.pos, || format!("der Leopard geht {:.2} m, der Kran {:.3} m", (b.pos - a.pos).length(), (lage(&s).pos - w.pos).length()));
    c.note(&format!("Leopard: {:.1} t gezogen, {:.1} erlaubt bei {:.1} m", k.gewicht / 1000.0, k.traegt / 1000.0, k.weit));
    // (and lets go of it)
    absetzen(&mut s)?;
    // ---- the table: less with every metre, nothing beyond it
    let kb = p(&s).bau.kran.clone().ok_or("kein Kran")?;
    c.check((4..kb.tragkraft[kb.tragkraft.len() - 1][0] as i32).all(|m| kb.traegt(f64::from(m)) > kb.traegt(f64::from(m) + 1.0)) && kb.traegt(60.0) == 0.0, || String::from("die Tabelle fällt nicht"));
    Ok(())
}

fn anstossen(c: &mut Ctx, u: &Uebung) -> Result<(), String> {
    let mut s = mit_kran(u.art)?;
    let kiste_nr = last(&mut s, "ladung_kiste_gross", 8.0, 0.0, -1.75);
    aufbauen(&mut s);
    // (four metres high, ahead of where the load comes round)
    kiste(&mut s.sim, Vec3::new(X + 4.0, 0.0, -4.4), Vec3::new(X + 12.0, 4.0, -4.0));
    let o = wo(&s, kiste_nr).pos;
    aufnehmen(&mut s, o, u.steil, 1.0)?;
    // ---- round towards the wall with the load as high as a man: it stays on this side
    let (z, von) = (wo(&s, kiste_nr).pos.z, stand(&s).dreht);
    let mut n = 0;
    while stand(&s).dreht < von + 0.5 && n < 60 * 20 {
        s.tick(&Eingabe { seite: -1.0, ..RUHE });
        n += 1;
    }
    lauf(&mut s, 60 * 4, &RUHE);
    let i = wo(&s, kiste_nr);
    let k = stand(&s);
    c.check(i.pos.z > -4.0 + 0.25 && i.pos.z < z - 0.5 && k.last.is_some(), || format!("die Kiste ist bei z {:.2} (vorher {z:.2}), die Mauer bei -4,00", i.pos.z));
    c.check(k.dreht > von + 0.2 && k.anteil <= 1.02, || format!("der Ausleger dreht von {:.0} auf {:.0} Grad, {:.2} ausgelastet", von / GRAD, k.dreht / GRAD, k.anteil));
    c.note(&format!("die Kiste bleibt {:.2} m vor der Mauer, der Ausleger dreht {:.0} Grad weiter, {:.2} ausgelastet", i.pos.z + 4.0, (k.dreht - von) / GRAD, k.anteil));
    // ---- a high wall: the boom does not go through it, and says so
    let mut s = mit_kran(u.art)?;
    kiste(&mut s.sim, Vec3::new(X - 5.4, 0.0, -12.0), Vec3::new(X - 5.0, 14.0, -4.0));
    aufbauen(&mut s);
    lauf(&mut s, 60 * 6, &Eingabe { vor: 0.5, kran: [1.0, 0.0], ..RUHE });
    let gesagt = sagt(&mut s, 60 * 20, &Eingabe { seite: -1.0, ..RUHE }, "Der Ausleger stößt an.");
    let (k, stoss) = (stand(&s), p(&s).kran.as_ref().is_some_and(|k| k.stoesst));
    let d = k.dreht;
    c.check(gesagt && stoss && d > 0.2 && d < 1.0 && tempo(&s)[DREHEN] == 0.0, || format!("an der hohen Mauer steht er bei {:.0} Grad, {:.0} Grad hoch, {:.1} m weit; gesagt: {gesagt}, stößt an: {stoss}", d / GRAD, k.winkel / GRAD, k.weit));
    lauf(&mut s, 60 * 3, &Eingabe { seite: 1.0, ..RUHE });
    c.check(stand(&s).dreht < d - 0.1, || String::from("von der Mauer kommt er nicht wieder weg"));
    Ok(())
}

fn ruhig(c: &mut Ctx, u: &Uebung) -> Result<(), String> {
    let mut s = mit_kran(u.art)?;
    let palette = last(&mut s, "ladung_luftpalette", u.still.0, 0.0, 0.0);
    aufbauen(&mut s);
    if !hin(&mut s, Vec3::new(X + u.still.1[0], 0.0, u.still.1[1]), u.steil - 2.0) {
        return Err(format!("der leere Haken kommt nicht hin: {:?}", stand(&s)));
    }
    // ---- the empty hook swings after the crane has stopped, less and less, then it hangs still
    let mitte = |s: &Spiel| s.gefecht.as_ref().map(|g| g.kranbilder(&s.sim)).and_then(|v| v.first().map(|k| k.haken.pos)).unwrap_or(Vec3::ZERO);
    lauf(&mut s, 60 * 2, &Eingabe { seite: 1.0, ..RUHE });
    lauf(&mut s, 60, &RUHE);
    let weit = |s: &mut Spiel, n: u32| {
        let (mut lo, mut hi) = (mitte(s), mitte(s));
        for i in 0..n {
            if bruch("zittert") {
                let h = p(s).bau.kran.as_ref().map_or(0, |k| k.haken);
                if let Some(g) = s.gefecht.as_mut() {
                    g.panzer[g.mein].gelenke[h] += if i % 2 == 0 { 0.02 } else { -0.02 };
                }
            }
            s.tick(&RUHE);
            let q = mitte(s);
            (lo, hi) = (lo.min(q), hi.max(q));
        }
        (hi - lo).length()
    };
    let (a, b) = (weit(&mut s, 60 * 8), { lauf(&mut s, 60 * 8, &RUHE); weit(&mut s, 60 * 8) });
    c.check(a > 0.10 && a < 3.0 && b < 0.4 * a, || format!("der Haken pendelt {a:.3} m, 16 s später {b:.3} m"));
    lauf(&mut s, 60 * 25, &RUHE);
    let still = weit(&mut s, 60 * 5);
    c.check(still == 0.0, || format!("ohne Bewegung zittert das Seil {:.5} m", still));
    // ---- the same with a load; it, the crane and the rope stand still in the air
    let o = wo(&s, palette).pos;
    aufnehmen(&mut s, o, u.steil - 2.0, 2.0)?;
    lauf(&mut s, 60 * 40, &RUHE);
    let (x, w) = (wo(&s, palette), lage(&s));
    let still = weit(&mut s, 60 * 10);
    let y = wo(&s, palette);
    c.check(still < 0.004 && (x.pos - y.pos).length() < 0.004 && lage(&s).pos == w.pos, || format!("mit Last bewegt sich das Seil {:.4} m, die Last {:.4} m", still, (x.pos - y.pos).length()));
    c.note(&format!("Haken pendelt {a:.2} m, dann {b:.3} m, dann nichts; mit 3,4 t in 10 s {:.1} mm", still * 1000.0));
    Ok(())
}

fn gleich(c: &mut Ctx, u: &Uebung) -> Result<(), String> {
    let mut summen = Vec::new();
    let mut ende = None;
    for i in 0..2 {
        let mut s = mit_kran(u.art)?;
        if i == 1 && bruch("anders") {
            lauf(&mut s, 7, &Eingabe { vor: 0.3, ..RUHE });
        }
        let n = last(&mut s, "ladung_palette", 7.0, 0.0, 0.0);
        aufbauen(&mut s);
        let o = wo(&s, n).pos;
        aufnehmen(&mut s, o, u.steil - 2.0, 1.5)?;
        lauf(&mut s, 60 * 5, &Eingabe { seite: 1.0, kran: [1.0, 0.5], ..RUHE });
        lauf(&mut s, 60 * 2, &RUHE);
        let q = wo(&s, n);
        let k = stand(&s);
        summen.push([q.pos.x, q.pos.y, q.pos.z, q.rot.x, q.rot.y, q.rot.z, q.rot.w, k.weit, k.dreht, k.gewicht].map(f64::to_bits));
        ende = Some((s, n));
    }
    c.check(summen[0] == summen[1], || format!("zwei Läufe sind verschieden: {:?}", summen));
    // ---- it is destroyed: the load falls and lies, nothing holds the wreck up
    let (mut s, n) = ende.ok_or("kein Lauf")?;
    let k = s.gefecht.as_ref().map_or(0, |g| g.mein);
    let y = wo(&s, n).pos.y;
    if let Some(g) = s.gefecht.as_mut() {
        g.beenden(&mut s.sim, k, Ende::Ausgebrannt, false);
    }
    lauf(&mut s, 60 * 6, &RUHE);
    c.check(y > 1.0 && wo(&s, n).pos.y < 0.8 && matches!(halt(&s, n), Halt::Frei), || format!("die Last fiel von {y:.2} auf {:.2} m: {:?}", wo(&s, n).pos.y, halt(&s, n)));
    c.check(ort(&s, k).pos.y.abs() < 0.25, || format!("das Wrack schwebt {:.2} m hoch", ort(&s, k).pos.y));
    // ---- R: all back at its place, stowed, on its wheels
    s.panzer_zuruecksetzen();
    lauf(&mut s, 60 * 3, &RUHE);
    let q = der(&s, k);
    c.check(!q.zerstoert() && !q.kran_haelt() && q.turm == 0.0 && matches!(halt(&s, n), Halt::Frei) && (wo(&s, n).pos - Vec3::new(X + 7.0, 0.0, 0.0)).length() < 0.2, || format!("nach R: {:?}, die Last bei {:?}", (q.turm, q.rohr), wo(&s, n).pos));
    // ---- on foot, as the driver, beside it: the seats, their names
    s.benutzen(&format!("panzer:{k}"));
    lauf(&mut s, 60, &RUHE);
    c.check(crate::tasten::plaetze(p(&s)) == ["Fahrer", "Kranführer", "Von außen"], || format!("die Plätze heißen {:?}", crate::tasten::plaetze(p(&s))));
    aufbauen(&mut s);
    // (from outside the levers work too)
    taste(&mut s, Eingabe { platz: Some(2), ..RUHE });
    lauf(&mut s, 60 * 3, &Eingabe { vor: 1.0, ..RUHE });
    c.check(p(&s).platz == Platz::Kommandant && stand(&s).winkel > 4.0 * GRAD && tempo(&s)[HEBEN] > 0.0, || format!("von außen hebt er den Ausleger auf {:.1} Grad", stand(&s).winkel / GRAD));
    Ok(())
}

/// the three at their places in the barracks: each on its pads there, nothing in the way of its boom once round, its loads still where they were put
fn platz(c: &mut Ctx) -> Result<(), String> {
    let g = crate::app::munster_gelaende();
    let mut s = crate::t_munster::spiel(&g)?;
    let orte = |s: &Spiel| s.gefecht.as_ref().map(|g| g.ladung.stuecke.iter().filter_map(|x| s.sim.iso(x.koerper)).filter(|i| i.pos.x.abs() < 36.0 && i.pos.z > 940.0 && i.pos.z < 970.0).collect::<Vec<Iso>>()).unwrap_or_default();
    let vorher = orte(&s);
    c.check(vorher.len() >= 16, || format!("nur {} Lasten auf dem Hof", vorher.len()));
    for u in &UEBUNGEN {
        let n = u.art.name();
        let da: Vec<usize> = s.gefecht.iter().flat_map(|g| g.panzer.iter().enumerate()).filter(|(_, p)| p.bau.art == u.art).map(|(i, _)| i).collect();
        let [k] = da[..] else { return Err(format!("{n} steht {} mal da", da.len())) };
        s.panzer_aussteigen();
        s.benutzen(&format!("panzer:{k}"));
        lauf(&mut s, 60, &RUHE);
        if bruch("zugestellt") {
            let o = lage(&s).pos;
            kiste(&mut s.sim, o + Vec3::new(5.0, 0.0, -1.0), o + Vec3::new(5.4, 30.0, 1.0));
        }
        let dauert = aufbauen(&mut s);
        c.check(stand(&s).hoch == 1.0, || format!("{n} steht an seinem Platz nicht auf den Stützen: „{}“", text(&s)));
        // (up as far as one needs it for the loads beside it, then once all round)
        let mut t = 0;
        while stand(&s).winkel < 28.0 * GRAD && t < 60 * 30 {
            s.tick(&Eingabe { vor: 1.0, ..RUHE });
            t += 1;
        }
        lauf(&mut s, 60, &RUHE);
        let (mut stoesst, mut herum, mut vor, mut t) = (false, 0.0, stand(&s).dreht, 0);
        while herum < 360.0 * GRAD && !stoesst && t < 60 * 120 {
            s.tick(&Eingabe { seite: 1.0, ..RUHE });
            let jetzt = stand(&s).dreht;
            herum += game::camera::wrap_angle(jetzt - vor).abs();
            vor = jetzt;
            stoesst = p(&s).kran.as_ref().is_some_and(|k| k.stoesst);
            t += 1;
        }
        c.check(!stoesst && herum >= 360.0 * GRAD, || format!("{n} kommt an seinem Platz mit {:.0} Grad Ausleger ({:.1} m weit) nicht ganz herum: {:.0} Grad", stand(&s).winkel / GRAD, stand(&s).weit, herum / GRAD));
        taste(&mut s, Eingabe { arbeit: true, ..RUHE });
        let mut t = 0;
        while p(&s).kran_haelt() && t < 60 * 90 {
            s.tick(&RUHE);
            t += 1;
        }
        c.check(!p(&s).kran_haelt(), || format!("{n} packt an seinem Platz nicht ein: {:?} „{}“", stand(&s), text(&s)));
        c.note(&format!("{n}: am Platz nach {dauert:.0} s auf den Stützen, nach {:.0} s eingepackt", t as f64 * DT));
    }
    let weg = vorher.iter().zip(orte(&s)).map(|(a, b)| (a.pos - b.pos).length()).fold(0.0, f64::max);
    c.check(weg < 0.05, || format!("eine Last auf dem Hof ist {weg:.2} m gewandert"));
    // ---- each its own pallet onto the lorry beside it
    for u in &UEBUNGEN {
        let n = u.art.name();
        s.panzer_aussteigen();
        s.panzer_zuruecksetzen();
        lauf(&mut s, 60, &RUHE);
        let Some(k) = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == u.art)) else { continue };
        s.benutzen(&format!("panzer:{k}"));
        lauf(&mut s, 60, &RUHE);
        aufbauen(&mut s);
        let palette = uebungslast(&s).ok_or("keine Palette am Platz")?;
        let lkw = offener_lkw(&s, k).ok_or("kein offener Lkw am Platz")?;
        let (von, mitte) = (wo(&s, palette).pos, bettmitte(&s, lkw)?);
        aufnehmen(&mut s, von, u.steil, 3.4)?;
        let ziel = ort(&s, lkw).transform_point(mitte);
        hinueber(&mut s, ziel, u.steil, 0.9)?;
        absetzen(&mut s)?;
        lauf(&mut s, 60, &RUHE);
        let a = ort(&s, lkw).inverse_transform_point(wo(&s, palette).pos) - mitte;
        c.check(a.y.abs() < 0.03 && a.x.abs() < 0.3 && a.z.abs() < 0.3 && schief(&wo(&s, palette)) < 1.5, || format!("{n}: am Platz steht die Palette nicht auf dem {}, sondern {:.2} m daneben, {:.2} m über seiner Ladefläche, {:.2} m längs", der(&s, lkw).bau.art.name(), a.x, a.y, a.z));
        c.note(&format!("{n}: am Platz die Palette auf dem {}, {:.0} cm neben der Mitte", der(&s, lkw).bau.art.name(), 100.0 * sqrt(a.x * a.x + a.z * a.z)));
    }
    // (all put back: the lorries for the exercise are open again; and each drives off its place forwards, onto the street)
    s.panzer_aussteigen();
    s.panzer_zuruecksetzen();
    lauf(&mut s, 60, &RUHE);
    let offen = s.gefecht.iter().flat_map(|g| &g.panzer).filter(|p| p.offen && p.bau.lkwbett.is_some()).count();
    let da = s.gefecht.iter().flat_map(|g| &g.panzer).filter(|p| p.offen_da).count();
    c.check(da > 0 && offen >= da, || format!("nach dem Zurücksetzen sind {offen} von {da} Lkw offen"));
    for u in &UEBUNGEN {
        let Some(k) = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == u.art)) else { continue };
        s.panzer_aussteigen();
        s.benutzen(&format!("panzer:{k}"));
        lauf(&mut s, 30, &RUHE);
        taste(&mut s, Eingabe { platz: Some(0), ..RUHE });
        let a = lage(&s);
        lauf(&mut s, 60 * 5, &Eingabe { vor: 1.0, ..RUHE });
        let weit = a.inverse_transform_point(lage(&s).pos).z;
        c.check(weit > 8.0, || format!("{} kommt vorwärts nicht vom Hof: nach 5 s {weit:.1} m", u.art.name()));
        s.panzer_zuruecksetzen();
        lauf(&mut s, 60, &RUHE);
    }
    Ok(())
}

/// on the training area, each of them: where it waits, from all sides; its seats; on its pads with the boom out; a pallet and a car on the hook,
/// over the lorry; its wrecks (--munster-bilder ORDNER --nur kran, or `kran_mittel`, `kran_leicht`)
pub fn bilder(st: &mut crate::bilder::Studio, foto: &mut crate::t_anhaenger::Foto, dir: &str, (w, h): (u32, u32), m: crate::szene::Tageszeit, will: &dyn Fn(&str) -> bool) -> Result<u32, String> {
    let mut schlecht = 0;
    for u in &UEBUNGEN {
        // (one that is not baked is not there)
        if let Some(k) = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == u.art)) {
            schlecht += bilder_von(st, foto, dir, (w, h), m, will, u, k)?;
        }
    }
    Ok(schlecht)
}

#[allow(clippy::too_many_arguments)]
fn bilder_von(st: &mut crate::bilder::Studio, foto: &mut crate::t_anhaenger::Foto, dir: &str, (w, h): (u32, u32), m: crate::szene::Tageszeit, will: &dyn Fn(&str) -> bool, u: &Uebung, kran: usize) -> Result<u32, String> {
    let name = |k: &str| format!("{}_{k}", if u.art == Art::Kranwagen { "kran_schwer" } else { u.art.datei() });
    if !["", "platz", "vorn", "front", "seite", "heck", "kabine", "oberwagen", "fahrersicht", "stuetze", "abgestuetzt", "ausgefahren", "kopf", "last", "haken", "fuehrersicht", "ueber_lkw", "fuehrersicht_lkw", "auf_lkw", "wagen", "wagen_nah", "wrack1", "wrack1_heck", "wrack2", "wrack2_heck"].iter().any(|k| will(&name(k))) {
        return Ok(0);
    }
    // (what stands nearest: the lorry with the open bed, the light car)
    let da = ort(&st.s, kran).pos;
    let naechst = |s: &Spiel, f: &dyn Fn(&Panzer) -> bool| s.gefecht.as_ref().and_then(|g| (0..g.panzer.len()).filter(|&i| i != kran && f(&g.panzer[i])).min_by(|&a, &b| (ort(s, a).pos - da).length().total_cmp(&(ort(s, b).pos - da).length())));
    let lkw = offener_lkw(&st.s, kran).ok_or("kein offener Lkw")?;
    let auto = naechst(&st.s, &|p| p.bau.art == Art::Vbl).filter(|&i| (ort(&st.s, i).pos - da).length() < 16.0);
    let mut schlecht = 0;
    let mut sitz = |st: &mut crate::bilder::Studio, k: &str| -> Result<(), String> {
        if will(&name(k)) {
            st.bild(m);
            st.bild(m);
            let img = st.bild_lesen(14)?;
            schlecht += u32::from(!crate::bilder::speichern(dir, &name(k), &img, w, h));
        }
        Ok(())
    };
    lauf(&mut st.s, 60 * 3, &RUHE);
    // (how much smaller than the heavy one)
    let r = der(&st.s, kran).bau.halb.z / 5.25;
    let l = ort(&st.s, kran);
    let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x * r, y, z * r));
    foto(st, &name("platz"), a(13.0, 7.5, 21.0), a(1.0, 1.0, 0.0), 58.0)?;
    foto(st, &name("vorn"), a(5.2, 2.0, 11.6), a(-0.1, 1.9, 1.0), 46.0)?;
    foto(st, &name("front"), a(0.0, 1.9, 14.5), a(0.0, 1.9, 0.0), 24.0)?;
    foto(st, &name("seite"), a(6.6, 2.1, 0.9), a(0.0, 1.9, 0.5), 88.0)?;
    foto(st, &name("heck"), a(-5.2, 3.0, -11.0), a(0.0, 1.8, -1.0), 48.0)?;
    foto(st, &name("kabine"), a(2.9, 2.6, 8.6), a(0.0, 2.2, 4.6), 44.0)?;
    foto(st, &name("oberwagen"), a(4.6, 3.6, 2.2), a(0.6, 2.4, -2.2), 52.0)?;
    st.s.panzer_aussteigen();
    st.s.benutzen(&format!("panzer:{kran}"));
    lauf(&mut st.s, 30, &RUHE);
    taste(&mut st.s, Eingabe { platz: Some(0), ..RUHE });
    lauf(&mut st.s, 60, &RUHE);
    sitz(st, "fahrersicht")?;
    // ---- on its pads, the boom up and out over the free yard
    aufbauen(&mut st.s);
    let l = ort(&st.s, kran);
    let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x * r, y, z * r));
    foto(st, &name("stuetze"), a(5.4, 1.3, 5.4), a(2.2, 0.5, 1.6), 50.0)?;
    foto(st, &name("abgestuetzt"), a(8.5, 2.6, 13.0), a(0.0, 1.8, 0.0), 50.0)?;
    hin(&mut st.s, a(5.0, 0.0, 14.0), 66.0);
    lauf(&mut st.s, 60 * 8, &RUHE);
    let kopf = stand(&st.s).lang * 0.92;
    foto(st, &name("ausgefahren"), a(22.0, 6.0, 33.0), a(2.0, 0.5 * kopf, 4.0), 62.0)?;
    foto(st, &name("kopf"), a(11.0, kopf - 3.0, 22.0), a(5.0, kopf, 13.0), 40.0)?;
    // ---- a pallet, over to the lorry
    let palette = uebungslast(&st.s).ok_or("keine Palette")?;
    let o = wo(&st.s, palette).pos;
    // (which side of the crane that is: the pictures are taken from beyond it)
    let seite = |q: Vec3| (q.x - da.x).signum();
    aufnehmen(&mut st.s, o, u.steil, 3.4)?;
    let q = wo(&st.s, palette).pos;
    foto(st, &name("last"), q + Vec3::new(4.5 * seite(q), 1.0, 8.5), q + Vec3::new(-1.5 * seite(q), 1.2, -1.0), 58.0)?;
    foto(st, &name("haken"), q + Vec3::new(2.4 * seite(q), 2.6, 3.0), q + Vec3::new(0.0, 1.5, 0.0), 58.0)?;
    sitz(st, "fuehrersicht")?;
    let ziel = ort(&st.s, lkw).transform_point(bettmitte(&st.s, lkw)?);
    hinueber(&mut st.s, ziel, u.steil, 0.9)?;
    let q = wo(&st.s, palette).pos;
    foto(st, &name("ueber_lkw"), q + Vec3::new(8.5 * seite(q), 2.0, 12.5), q + Vec3::new(-2.5 * seite(q), 0.8, -1.5), 60.0)?;
    sitz(st, "fuehrersicht_lkw")?;
    absetzen(&mut st.s)?;
    lauf(&mut st.s, 60 * 4, &Eingabe { bremse: true, ..RUHE });
    let q = wo(&st.s, palette).pos;
    if (q - ziel).length() > 0.4 {
        return Err(format!("{}: die Palette steht {:.2} m neben ihrem Platz auf dem Lkw", u.art.name(), (q - ziel).length()));
    }
    foto(st, &name("auf_lkw"), q + Vec3::new(4.8 * seite(q), 2.6, 5.2), q, 52.0)?;
    // ---- the car
    if let Some(auto) = auto {
        let o = ort(&st.s, auto).pos;
        aufnehmen(&mut st.s, o, 58.0, 2.2)?;
        let q = ort(&st.s, auto).pos;
        foto(st, &name("wagen"), q + Vec3::new(8.0 * seite(q), 0.6, 9.5), q + Vec3::new(-2.5 * seite(q), 2.4, -1.5), 64.0)?;
        foto(st, &name("wagen_nah"), q + Vec3::new(4.2 * seite(q), 2.6, 5.4), q + Vec3::new(0.0, 1.8, 0.0), 60.0)?;
        absetzen(&mut st.s)?;
    }
    // ---- the ends of it
    for (k, ende, takte) in [(1, Ende::Beschaedigt, 240), (2, Ende::Ausgebrannt, 60 * 45)] {
        st.s.panzer_aussteigen();
        st.s.panzer_zuruecksetzen();
        lauf(&mut st.s, 60, &RUHE);
        if let Some(g) = st.s.gefecht.as_mut() {
            g.beenden(&mut st.s.sim, kran, ende, k == 2);
        }
        lauf(&mut st.s, takte, &RUHE);
        let l = ort(&st.s, kran);
        let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x * r, y, z * r));
        foto(st, &name(&format!("wrack{k}")), a(6.4, 3.0, 11.0), a(0.0, 1.7, 0.5), 50.0)?;
        foto(st, &name(&format!("wrack{k}_heck")), a(-7.0, 3.4, -9.0), a(0.0, 1.7, -0.5), 52.0)?;
    }
    st.s.panzer_zuruecksetzen();
    Ok(schlecht)
}
