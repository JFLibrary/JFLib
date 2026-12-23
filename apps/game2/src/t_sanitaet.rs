// t_sanitaet -- (Munster) game2 --test sanitaet: the ambulances and the two-axle lorry (game2_core sanitaet.rs, sanplatz.rs), without a window, worked with
// the game's own input; `--nur NAME`: one of them (lkw_zwei, lkw_sani, sani_gelaende, sani_dreiachs); `--teil NAME`: one of the exercises below; `--bruch WAS`: something is wrong on purpose (see
// `brechen`), then the checks have to fail
//
//   fahren     each drives, turns hard, goes from side to side and brakes without falling over or sliding round
//   tueren     first the doors, then the stretcher, then its tilt, and back the other way round; not while it drives; whoever steps on the pedal shuts it
//              and waits; a wall behind it, somebody behind it: the stretcher stays in; the key on foot
//   blaulicht  on and off; a double flash, the lamps by turns; no smoke, no weapon
//   ladung     the lorry's open bed: pallets, a crate and a drum tied down, round a bend, off again; seats for six on its benches
//   gefecht    crews that see an ambulance nearest of all fight each other and never choose it, nor fire through it; a hint of the Pegasus neither
//   verirrt    a stray shell hurts it as it does any vehicle; a wreck opens nothing
//   hilfe      (prepared) who would be helped: at the rear of one that stands with its doors open, nowhere else
//   zeichen    no red cross: not in the baked textures, not on the vehicles, not in the texts; the one they have is white on green
//   platz      on the training area: each at its place, room for its stretcher there, off it goes forwards
//   gleich     the same twice; R shuts it

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Nutzen};
use game2_core::ladung::{Halt, SORTEN};
use game2_core::panzer::Panzer;
use game2_core::sanitaet::blitz;
use game2_core::spiel::{Eingabe, Spiel, DT};
use game2_core::welt::kiste;
use physics::math::sqrt;
use physics::{Iso, Vec3};

use crate::sanplatz::WAGEN;
use crate::t_ladung::{halt, nr, schief, wo};
use crate::t_panzer::{gier, lauf, neigung, p, GRAD};
use crate::Ctx;

/// the plain's middle
const X: f64 = 70_000.0;
const RUHE: Eingabe = crate::t_jet::NICHTS;

type Pruefung = fn(&mut Ctx, Art) -> Result<(), String>;

pub fn run(c: &mut Ctx) {
    let nur = crate::arg("--nur");
    let teil = crate::nur_teil();
    let dran = |name: &str| teil.as_ref().is_none_or(|t| t == name);
    let jeder: [(&str, Pruefung); 7] = [("fahren", fahren), ("tueren", tueren), ("blaulicht", blaulicht), ("ladung", ladung), ("verirrt", verirrt), ("hilfe", hilfe), ("gleich", gleich)];
    for (art, _) in WAGEN.iter().filter(|w| nur.as_ref().is_none_or(|n| n == w.0.datei())) {
        for (name, f) in jeder.into_iter().filter(|j| dran(j.0)) {
            let vorher = c.failed;
            if let Err(e) = f(c, *art) {
                c.check(false, || format!("{} {name}: {e}", art.name()));
            }
            if c.failed > vorher {
                c.note(&format!("({} {name}: {} Fehler)", art.datei(), c.failed - vorher));
            }
        }
    }
    for (name, f) in [("gefecht", gefecht as fn(&mut Ctx) -> Result<(), String>), ("zeichen", zeichen), ("platz", platz)].into_iter().filter(|j| dran(j.0)) {
        if let Err(e) = f(c) {
            c.check(false, || format!("{name}: {e}"));
        }
    }
}

fn bruch(was: &str) -> bool {
    crate::arg("--bruch").is_some_and(|b| b == was)
}

/// what is wrong with a vehicle when one asks for it: `lahm` a third of its speed (fahren), `glatt` its tyres hold like on ice (fahren), `hastig` the
/// stretcher does not wait for the doors (tueren), `ziel` it is no ambulance for the others (gefecht), `bett` its bed is a hand higher than it says (ladung),
/// `heil` nothing hurts it (verirrt); `kreuz` (zeichen), `zugestellt` (platz) and `anders` (gleich) are in their exercises
fn brechen(s: &mut Spiel, k: usize) {
    let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(k)) else { return };
    if bruch("glatt") {
        p.griff_boden = 0.3;
    }
    let mut b = (*p.bau).clone();
    if bruch("lahm") {
        b.w.vor /= 3.0;
    }
    if bruch("hastig") {
        b.gelenke.iter_mut().for_each(|g| g.folgt = false);
    }
    if bruch("ziel") {
        b.sanitaet = None;
    }
    if let Some(l) = b.lkwbett.as_mut().filter(|_| bruch("bett")) {
        l.bett[0] += 0.12;
    }
    p.bau = Arc::new(b);
}

/// a plain with the vehicle in its middle (it looks to where z falls, its rear is where z grows), the player at its wheel
fn mit(art: Art) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    kiste(&mut s.sim, Vec3::new(X - 1200.0, -1.0, -1500.0), Vec3::new(X + 1200.0, 0.0, 900.0));
    let o = (Vec3::new(X, 0.02, 0.0), 0.0);
    s.panzer_dazu(art, o, o);
    brechen(&mut s, 0);
    lauf(&mut s, 60, &RUHE);
    s.benutzen("panzer:0");
    lauf(&mut s, 60, &RUHE);
    if s.panzer().is_none_or(|p| p.bau.art != art) {
        return Err(String::from("der Spieler sitzt nicht darin"));
    }
    Ok(s)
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

fn taste(s: &mut Spiel, e: Eingabe) {
    s.tick(&e);
    lauf(s, 2, &RUHE);
}

fn taste_t(s: &mut Spiel) {
    taste(s, Eingabe { auf: true, ..RUHE });
}

/// how far the wheels go sideways against where it points (degrees), at more than a walk
fn schraeg(s: &Spiel, k: usize) -> f64 {
    let v = s.sim.velocity(der(s, k).koerper).map_or(Vec3::ZERO, |v| v.0);
    let r = ort(s, k).inverse_transform_vector(v);
    if r.z.abs() < 3.0 { 0.0 } else { physics::math::atan2(r.x.abs(), r.z.abs()) / GRAD }
}

fn fahren(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = mit(art)?;
    let l = ort(&s, 0);
    c.check(neigung(&l) < 0.6 && l.pos.y.abs() < 0.08, || format!("{n} steht {:.2} Grad schief, {:.3} m hoch", neigung(&l), l.pos.y));
    taste(&mut s, Eingabe { platz: Some(0), ..RUHE });
    let soll = p(&s).bau.w.vor;
    lauf(&mut s, 60 * 40, &Eingabe { vor: 1.0, ..RUHE });
    let v = p(&s).tempo(&s.sim);
    c.check(v > 0.85 * art_vor(art) && v < 1.15 * soll.max(art_vor(art)), || format!("{n}: nach 40 s fährt er {:.0} statt {:.0} km/h", v * 3.6, art_vor(art) * 3.6));
    // ---- hard round, then from side to side at that speed: it leans, it neither falls over nor slides round
    let (mut schief, mut rutscht, a) = (0.0f64, 0.0f64, gier(&s));
    for _ in 0..60 * 5 {
        s.tick(&Eingabe { vor: 1.0, seite: 1.0, ..RUHE });
        (schief, rutscht) = (schief.max(neigung(&ort(&s, 0))), rutscht.max(schraeg(&s, 0)));
    }
    let gedreht = game::camera::wrap_angle(gier(&s) - a).abs() / GRAD;
    for k in 0..60 * 8 {
        s.tick(&Eingabe { vor: 1.0, seite: if (k / 80) % 2 == 0 { -1.0 } else { 1.0 }, ..RUHE });
        (schief, rutscht) = (schief.max(neigung(&ort(&s, 0))), rutscht.max(schraeg(&s, 0)));
    }
    c.check(schief < 11.0 && rutscht < 12.0 && gedreht > 25.0, || format!("{n}: in Kurve und Slalom neigt er sich {schief:.1} Grad, fährt bis {rutscht:.1} Grad schräg, dreht in 5 s {gedreht:.0} Grad"));
    // ---- hard on the brake
    let mut t = 0;
    while p(&s).tempo(&s.sim).abs() > 0.05 && t < 60 * 20 {
        s.tick(&Eingabe { bremse: true, ..RUHE });
        (schief, rutscht) = (schief.max(neigung(&ort(&s, 0))), rutscht.max(schraeg(&s, 0)));
        t += 1;
    }
    // (it nods when it stops)
    lauf(&mut s, 60 * 2, &RUHE);
    c.check(t < 60 * 7 && neigung(&ort(&s, 0)) < 0.6 && schief < 11.0, || format!("{n}: er bremst {:.1} s, steht dann {:.1} Grad schief", t as f64 * DT, neigung(&ort(&s, 0))));
    // ---- backwards round a bend
    for _ in 0..60 * 5 {
        s.tick(&Eingabe { vor: -1.0, seite: 1.0, ..RUHE });
        schief = schief.max(neigung(&ort(&s, 0)));
    }
    c.check(p(&s).tempo(&s.sim) < -1.0 && schief < 11.0, || format!("{n}: rückwärts {:.1} m/s, {schief:.1} Grad", p(&s).tempo(&s.sim)));
    c.note(&format!("{n}: {:.0} km/h, höchstens {schief:.1} Grad geneigt und {rutscht:.1} Grad schräg, Bremsen {:.1} s", v * 3.6, t as f64 * DT));
    Ok(())
}

/// its speed on the road by the table (m/s)
fn art_vor(art: Art) -> f64 {
    game2_core::bauart::Bauart::lesen(art).map_or(0.0, |b| b.w.vor)
}

/// the joints with the key T that do not wait for others (the doors), all as far as `soll` says
fn tueren_bei(p: &Panzer, offen: bool) -> bool {
    p.bau.gelenke.iter().zip(&p.gelenke).filter(|(g, _)| g.nutzen == Nutzen::Auf && !g.folgt && g.wie.is_none()).all(|(g, w)| *w == if offen { g.bis } else { g.ruhe })
}

/// what goes wrong while the doors and the stretcher move
#[derive(Default)]
struct Ablauf {
    /// ticks in which the stretcher moved while a door was not wide open, the doors moved while it was out
    zu_frueh: u32,
    /// the tilt away from what its way says (rad)
    kippt: f64,
    /// it leapt (m in a tick)
    sprung: f64,
    ticks: u32,
}

/// so many ticks, or until `fertig`
fn beobachten(s: &mut Spiel, n: u32, e: &Eingabe, fertig: impl Fn(&Panzer) -> bool) -> Result<Ablauf, String> {
    let t = der(s, 0).bau.sanitaet.as_ref().ok_or("keine Trage")?.trage;
    let mut a = Ablauf::default();
    for _ in 0..n {
        let vorher = der(s, 0).gelenke.clone();
        s.tick(e);
        let q = der(s, 0);
        let (von, jetzt) = (vorher[t.schub], q.gelenke[t.schub]);
        let ruhe = q.bau.gelenke[t.schub].ruhe;
        let bewegt = q.bau.gelenke.iter().enumerate().any(|(k, g)| g.nutzen == Nutzen::Auf && k != t.schub && k != t.kippt && g.wie.is_none() && vorher[k] != q.gelenke[k]);
        a.zu_frueh += u32::from(von != jetzt && !tueren_bei(q, true)) + u32::from(bewegt && (von > ruhe && jetzt > ruhe));
        a.kippt = a.kippt.max((q.gelenke[t.kippt] - t.winkel(&q.bau.gelenke, jetzt)).abs());
        a.sprung = a.sprung.max((jetzt - von).abs());
        a.ticks += 1;
        if fertig(q) {
            break;
        }
    }
    Ok(a)
}

/// the place on foot at its rear, so far behind it and beside its middle (model's x)
fn hinten(s: &Spiel, weit: f64, x: f64) -> Vec3 {
    let q = der(s, 0);
    let o = ort(s, 0).transform_point(Vec3::new(x, 0.0, q.bau.mitte.z - q.bau.halb.z - weit));
    Vec3::new(o.x, 0.02, o.z)
}

fn tueren(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    if !art.sanitaet() {
        return Ok(());
    }
    let mut s = mit(art)?;
    let zu = |p: &Panzer| tueren_bei(p, false) && p.trage_drin() && p.gelenke.iter().zip(&p.bau.gelenke).all(|(w, g)| g.nutzen != Nutzen::Auf || *w == g.ruhe);
    c.check(zu(p(&s)), || format!("{n}: am Anfang ist etwas offen"));
    // ---- open: the doors, the stretcher, its tilt
    taste_t(&mut s);
    let a = beobachten(&mut s, 60 * 20, &RUHE, Panzer::trage_draussen)?;
    let t = p(&s).bau.sanitaet.as_ref().ok_or("keine Trage")?.trage;
    let kippt = p(&s).gelenke[t.kippt];
    c.check(p(&s).trage_draussen() && (kippt - p(&s).bau.gelenke[t.kippt].bis).abs() < 1e-9 && kippt.abs() > 8.0 * GRAD, || format!("{n}: nach {:.1} s ist die Trage {:.2} m draußen, {:.1} Grad geneigt: „{}“", a.ticks as f64 * DT, p(&s).gelenke[t.schub], kippt / GRAD, text(&s)));
    c.check(a.zu_frueh == 0 && a.kippt < 1e-9 && a.sprung < 0.03, || format!("{n}: beim Öffnen {} Takte zu früh, die Neigung {:.4} falsch, Sprung {:.3} m", a.zu_frueh, a.kippt, a.sprung));
    c.check((60 * 2..60 * 14).contains(&a.ticks), || format!("{n}: das Öffnen dauert {:.1} s", a.ticks as f64 * DT));
    let auf = a.ticks as f64 * DT;
    // ---- shut: the other way round
    taste_t(&mut s);
    let a = beobachten(&mut s, 60 * 20, &RUHE, zu)?;
    c.check(zu(p(&s)) && a.zu_frueh == 0 && a.kippt < 1e-9, || format!("{n}: beim Schließen {} Takte zu früh, nach {:.1} s zu: {}", a.zu_frueh, a.ticks as f64 * DT, zu(p(&s))));
    // ---- off with the stretcher out: it goes in first, he waits for it, then he drives
    taste_t(&mut s);
    beobachten(&mut s, 60 * 20, &RUHE, Panzer::trage_draussen)?;
    let o = ort(&s, 0).pos;
    let gas = Eingabe { vor: 1.0, ..RUHE };
    let mut sagt = false;
    let (mut t, mut weg) = (0, 0.0f64);
    while !p(&s).trage_drin() && t < 60 * 20 {
        s.tick(&gas);
        sagt |= text(&s) == "Erst fährt die Trage hinein.";
        weg = if p(&s).trage_drin() { weg } else { weg.max((ort(&s, 0).pos - o).length()) };
        t += 1;
    }
    c.check(sagt && weg < 0.03 && t > 30, || format!("{n}: mit der Trage draußen fährt er {weg:.2} m weit, gesagt: {sagt}"));
    lauf(&mut s, 60 * 5, &gas);
    c.check((ort(&s, 0).pos - o).length() > 6.0 && zu(p(&s)), || format!("{n}: danach fährt er {:.1} m, geschlossen: {}", (ort(&s, 0).pos - o).length(), zu(p(&s))));
    // ---- not while it drives
    taste_t(&mut s);
    c.check(text(&s) == "Die Türen erst im Stand öffnen." && !p(&s).offen, || format!("{n}: im Fahren: „{}“, offen {}", text(&s), p(&s).offen));
    lauf(&mut s, 60 * 6, &Eingabe { bremse: true, ..RUHE });
    // ---- a wall behind it: the doors open, the stretcher stays in; a few metres on it comes
    let h = p(&s).bau.sanitaet.as_ref().map_or(0.0, |x| p(&s).bau.gelenke[x.trage.schub].bis);
    let w = hinten(&s, 0.8 * h, 0.0);
    kiste(&mut s.sim, w + Vec3::new(-3.0, 0.0, 0.0), w + Vec3::new(3.0, 3.0, 0.4));
    taste_t(&mut s);
    let sagt = text(&s);
    lauf(&mut s, 60 * 10, &RUHE);
    c.check(sagt == "Hinter dem Wagen ist kein Platz für die Trage." && p(&s).trage_drin() && p(&s).trage_wartet && tueren_bei(p(&s), true), || format!("{n}: vor der Wand „{sagt}“, die Trage drin: {}, die Türen offen: {}", p(&s).trage_drin(), tueren_bei(p(&s), true)));
    lauf(&mut s, 60 * 3, &Eingabe { vor: 0.6, ..RUHE });
    lauf(&mut s, 60 * 5, &Eingabe { bremse: true, ..RUHE });
    taste_t(&mut s);
    beobachten(&mut s, 60 * 20, &RUHE, Panzer::trage_draussen)?;
    c.check(p(&s).trage_draussen(), || format!("{n}: weg von der Wand kommt die Trage nicht: „{}“", text(&s)));
    taste_t(&mut s);
    beobachten(&mut s, 60 * 20, &RUHE, zu)?;
    // ---- on foot at its rear: the key works there too; whoever stands in the way of the stretcher is not run over
    let o = hinten(&s, 1.1, 0.1);
    crate::t_tieflader::zu_fuss(&mut s, o);
    let hin = crate::sanitaet_hud::hinweis(&s);
    c.check(hin.is_some(), || format!("{n}: zu Fuß am Heck steht kein Hinweis"));
    taste_t(&mut s);
    lauf(&mut s, 60 * 10, &RUHE);
    let steht = (s.figur.position - o).length();
    c.check(der(&s, 0).offen && der(&s, 0).trage_drin() && steht < 0.6, || format!("{n}: zu Fuß dahinter: offen {}, die Trage drin {}, der Spieler {steht:.2} m weiter", der(&s, 0).offen, der(&s, 0).trage_drin()));
    let o = hinten(&s, 0.6, -2.0);
    crate::t_tieflader::hinstellen(&mut s, o);
    beobachten(&mut s, 60 * 20, &RUHE, Panzer::trage_draussen)?;
    c.check(der(&s, 0).trage_draussen(), || format!("{n}: tritt der Spieler zur Seite, kommt die Trage nicht: „{}“", text(&s)));
    taste_t(&mut s);
    beobachten(&mut s, 60 * 20, &RUHE, zu)?;
    c.check(zu(der(&s, 0)), || format!("{n}: zu Fuß geht er nicht zu"));
    c.note(&format!("{n}: offen nach {auf:.1} s, die Trage {h:.2} m draußen, {:.0} Grad geneigt", kippt.abs() / GRAD));
    Ok(())
}

fn blaulicht(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = mit(art)?;
    c.check(!p(&s).leuchtet && p(&s).bau.w.waffen.is_empty(), || format!("{n}: leuchtet von Anfang an, oder er hat eine Waffe"));
    taste(&mut s, Eingabe { nebel: true, ..RUHE });
    c.check(p(&s).leuchtet == art.sanitaet(), || format!("{n}: nach X leuchtet {}", p(&s).leuchtet));
    c.check(s.gefecht.as_ref().is_some_and(|g| g.nebel.is_empty()), || format!("{n}: X wirft Nebel"));
    // (it goes on while it drives and once he got out)
    lauf(&mut s, 60 * 3, &Eingabe { vor: 1.0, ..RUHE });
    lauf(&mut s, 60 * 4, &Eingabe { bremse: true, ..RUHE });
    s.panzer_aussteigen();
    lauf(&mut s, 60, &RUHE);
    c.check(der(&s, 0).leuchtet == art.sanitaet(), || format!("{n}: nach dem Aussteigen leuchtet {}", der(&s, 0).leuchtet));
    s.benutzen("panzer:0");
    lauf(&mut s, 60, &RUHE);
    taste(&mut s, Eingabe { nebel: true, ..RUHE });
    c.check(!p(&s).leuchtet, || format!("{n}: X schaltet nicht aus"));
    let Some(x) = &p(&s).bau.sanitaet else { return Ok(()) };
    // ---- every lamp on the vehicle, up on it, a flash twice in a round, never two neighbours at once
    let b = &p(&s).bau;
    c.check(x.lampen.len() >= 2 && x.lampen.iter().all(|(o, breit)| (o.x - b.mitte.x).abs() < b.halb.x && (o.z - b.mitte.z).abs() < b.halb.z + 0.1 && o.y > 1.7 && o.y < 3.8 && (0.0..1.2).contains(breit)), || format!("{n}: die Blaulichter sitzen bei {:?}", x.lampen));
    let hell = |k: usize| (0..12 * 48u64).map(|t| blitz(t, k)).collect::<Vec<f64>>();
    let (a, b) = (hell(0), hell(1));
    let zahl = |v: &[f64]| v.iter().filter(|h| **h == 1.0).count();
    let beide = a.iter().zip(&b).filter(|(a, b)| **a > 0.3 && **b > 0.3).count();
    let dunkel = a.iter().filter(|h| **h == 0.0).count();
    c.check(zahl(&a) == 24 && zahl(&b) == 24 && beide == 0 && dunkel > 300 && a.iter().all(|h| (0.0..=1.0).contains(h)), || format!("{n}: in zwölf Runden {} und {} Blitze, {beide} Takte beide zugleich, {dunkel} dunkel", zahl(&a), zahl(&b)));
    Ok(())
}

fn ladung(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let bett = game2_core::bauart::Bauart::lesen(art)?.bett();
    if art != Art::LkwZwei {
        c.check(bett.is_none(), || format!("{n} hat eine Ladefläche"));
        return Ok(());
    }
    let mut s = mit(art)?;
    let bett = bett.ok_or("der Lkw hat keine Ladefläche")?;
    // ---- its sides down
    taste_t(&mut s);
    lauf(&mut s, 60 * 5, &RUHE);
    c.check(p(&s).offen && tueren_bei(p(&s), true), || format!("die Bordwände gehen nicht auf: „{}“", text(&s)));
    // ---- two pallets, a crate on one of them, a drum: put down a little over its bed
    let l = ort(&s, 0);
    let mut dazu = |art: &str, x: f64, y: f64, z: f64| {
        let o = l.transform_point(Vec3::new(x, y, z));
        let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
        g.ladung.dazu(&mut s.sim, nr(art), o, 0.0);
        g.ladung.stuecke.len() - 1
    };
    let hoch = 2.0 * SORTEN[nr("ladung_palette_kanister")].halb.y;
    let v = [dazu("ladung_palette", 0.0, bett[0] + 0.02, bett[1] + 0.7), dazu("ladung_palette_kanister", 0.0, bett[0] + 0.02, bett[1] + 1.9), dazu("ladung_kiste_mittel", 0.0, bett[0] + hoch + 0.03, bett[1] + 1.9), dazu("ladung_fass", 0.2, bett[0] + 0.02, bett[2] - 0.6)];
    lauf(&mut s, 60 * 2, &RUHE);
    let rel = |s: &Spiel, k: usize| ort(s, 0).inverse_transform_point(wo(s, k).pos);
    c.check(v.iter().all(|&k| halt(&s, k) == Halt::Frei && schief(&wo(&s, k)) < 1.5) && (rel(&s, v[0]).y - bett[0]).abs() < 0.03, || format!("die Ladung liegt nicht: die Palette bei {:.2}, der Boden bei {:.2}", rel(&s, v[0]).y, bett[0]));
    // ---- its sides up: tied down, each by a joint of its own (so its weight goes along)
    taste_t(&mut s);
    lauf(&mut s, 60 * 5, &RUHE);
    let kg: f64 = ["ladung_palette", "ladung_palette_kanister", "ladung_kiste_mittel", "ladung_fass"].iter().map(|n| SORTEN[nr(n)].masse).sum();
    c.check(v.iter().all(|&k| matches!(halt(&s, k), Halt::Anhaenger { k: 0, gelenk: Some(_), .. })), || format!("geschlossen ist nicht verzurrt: {:?}, „{}“", v.map(|k| halt(&s, k)), text(&s)));
    // (those on the benches whose legs would be in the load are not there; all are once it is gone)
    let sitzt = |s: &Spiel, l: &[crate::bild_ladung::Lage]| {
        let b = &der(s, 0).bau;
        let frei = |hinten: bool| b.insassen.iter().filter(|(o, g)| (o.z < bett[2]) == hinten && crate::bild_ladung::beinfreiheit(l, &ort(s, 0).mul(&Iso::new(*o, physics::Quat::from_axis_angle(Vec3::Y, *g))))).count();
        (frei(false), frei(true))
    };
    let (leer, voll) = (sitzt(&s, &[]), sitzt(&s, &crate::bild_ladung::stand(&s)));
    c.check(leer == (2, 6) && voll.0 == 2 && (1..5).contains(&voll.1), || format!("auf dem leeren Lkw sitzen {leer:?}, neben der Ladung {voll:?}"));
    let a = v.map(|k| rel(&s, k));
    let mut schraeg = 0.0f64;
    for k in 0..60 * 25 {
        s.tick(&Eingabe { vor: 1.0, seite: if k > 60 * 15 { 0.8 } else { 0.0 }, ..RUHE });
        schraeg = schraeg.max(neigung(&ort(&s, 0)));
    }
    lauf(&mut s, 60 * 8, &Eingabe { bremse: true, ..RUHE });
    let rutscht = v.iter().zip(a).map(|(&k, a)| (rel(&s, k) - a).length()).fold(0.0, f64::max);
    c.check(rutscht < 0.03 && schraeg < 11.0, || format!("beladen rutscht die Ladung {rutscht:.3} m, er neigt sich {schraeg:.1} Grad"));
    // ---- its sides down again: free
    taste_t(&mut s);
    lauf(&mut s, 60 * 5, &RUHE);
    c.check(v.iter().all(|&k| halt(&s, k) == Halt::Frei), || format!("offen ist die Ladung noch fest: {:?}", v.map(|k| halt(&s, k))));
    // ---- two in the cab, six on the benches, beside what lies between them
    let b = &der(&s, 0).bau;
    let (vorn, hinten): (Vec<_>, Vec<_>) = b.insassen.iter().partition(|(o, _)| o.z > bett[2]);
    c.check(vorn.len() == 2 && hinten.len() == 6 && hinten.iter().all(|(o, g)| o.z > bett[1] && o.y - bett[0] > 0.35 && o.y - bett[0] < 0.65 && o.x.abs() > 0.69 && o.x.abs() < b.halb.x && (g / GRAD).abs() == 90.0 && o.x * g < 0.0), || format!("die Plätze: {:?}", b.insassen));
    c.note(&format!("{n}: {kg:.0} kg verzurrt, {:.0} mm gerutscht, {schraeg:.1} Grad geneigt, {} Mitfahrer, neben der Ladung {}", rutscht * 1000.0, b.insassen.len() - 1, voll.0 + voll.1 - 1));
    Ok(())
}

fn verirrt(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = mit(art)?;
    if art.sanitaet() {
        taste_t(&mut s);
        lauf(&mut s, 60 * 12, &RUHE);
    }
    // (a tank far away, whose shell it is)
    let o = (Vec3::new(X + 900.0, 0.02, 700.0), 0.0);
    s.panzer_dazu(Art::Leopard, o, o);
    lauf(&mut s, 30, &RUHE);
    // (the lorry's bed is open and there is air above its frame: into the engine under its cab)
    let wohin = if art.sanitaet() { der(&s, 0).bau.mitte + Vec3::new(0.0, -0.5, -0.4) } else { Vec3::new(0.0, 1.3, 2.3) };
    let schuss = |s: &mut Spiel| {
        let z = ort(s, 0).transform_point(wohin);
        if let Some(g) = s.gefecht.as_mut() {
            g.einwurf(1, z + Vec3::new(60.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), 500.0);
        }
        lauf(s, 60, &RUHE);
        if let Some(g) = s.gefecht.as_mut().filter(|_| bruch("heil")) {
            g.panzer[0].schaden.struktur = 1.0;
            g.panzer[0].schaden.ende = None;
        }
    };
    schuss(&mut s);
    let erst = der(&s, 0).schaden.struktur;
    c.check(erst < 0.95, || format!("{n}: ein verirrter Treffer lässt ihn bei {erst:.2}"));
    let mut zahl = 1;
    while !der(&s, 0).zerstoert() && zahl < 12 {
        schuss(&mut s);
        zahl += 1;
    }
    c.check(der(&s, 0).zerstoert(), || format!("{n}: nach {zahl} Treffern fährt er noch ({:.2})", der(&s, 0).schaden.struktur));
    lauf(&mut s, 60 * 3, &RUHE);
    c.check(!der(&s, 0).offen || !art.sanitaet(), || format!("{n}: das Wrack ist offen"));
    let o = hinten(&s, 1.5, -1.6);
    crate::t_tieflader::hinstellen(&mut s, o);
    taste_t(&mut s);
    c.check(s.gefecht.as_ref().is_some_and(|g| g.am_sanitaetswagen(&s.sim, s.figur.position).is_none() && g.hilfe(&s.sim, s.figur.position).is_none()), || format!("{n}: am Wrack wird noch geholfen"));
    c.note(&format!("{n}: ein Treffer {erst:.2}, zerstört nach {zahl}"));
    Ok(())
}

fn hilfe(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = mit(art)?;
    let o = hinten(&s, 1.0, -1.7);
    let hier = |s: &Spiel, o: Vec3| s.gefecht.as_ref().and_then(|g| g.hilfe(&s.sim, o));
    c.check(hier(&s, o).is_none(), || format!("{n}: geschlossen wird schon geholfen"));
    taste_t(&mut s);
    lauf(&mut s, 60 * 12, &RUHE);
    let vorn = ort(&s, 0).transform_point(Vec3::new(0.0, 0.0, der(&s, 0).bau.halb.z + 1.5));
    let weit = hinten(&s, 6.0, 0.0);
    let soll = art.sanitaet().then_some(0);
    c.check(hier(&s, o) == soll && hier(&s, vorn).is_none() && hier(&s, weit).is_none(), || format!("{n}: Hilfe am Heck {:?}, vorn {:?}, weit weg {:?}", hier(&s, o), hier(&s, vorn), hier(&s, weit)));
    lauf(&mut s, 60 * 6, &Eingabe { vor: 1.0, ..RUHE });
    let o = hinten(&s, 1.0, -1.7);
    c.check(hier(&s, o).is_none(), || format!("{n}: in der Fahrt wird geholfen"));
    Ok(())
}

fn gleich(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut summen = Vec::new();
    for i in 0..2 {
        let mut s = mit(art)?;
        if i == 1 && bruch("anders") {
            lauf(&mut s, 7, &Eingabe { vor: 0.3, ..RUHE });
        }
        taste_t(&mut s);
        lauf(&mut s, 60 * 6, &RUHE);
        lauf(&mut s, 60 * 12, &Eingabe { vor: 1.0, seite: 0.4, ..RUHE });
        let l = ort(&s, 0);
        let mut v: Vec<u64> = [l.pos.x, l.pos.y, l.pos.z, l.rot.x, l.rot.y, l.rot.z, l.rot.w].map(f64::to_bits).to_vec();
        v.extend(p(&s).gelenke.iter().map(|w| w.to_bits()));
        summen.push(v);
        if i == 1 {
            // ---- R while its doors are open: shut, at its place
            lauf(&mut s, 60 * 8, &Eingabe { bremse: true, ..RUHE });
            // (the lorry's sides are down still: it drives with them)
            if !p(&s).offen {
                taste_t(&mut s);
            }
            lauf(&mut s, 60 * 12, &RUHE);
            let offen = p(&s).offen;
            s.panzer_zuruecksetzen();
            lauf(&mut s, 60, &RUHE);
            let q = der(&s, 0);
            c.check(offen && !q.offen && !q.leuchtet && q.trage_drin() && (ort(&s, 0).pos - Vec3::new(X, 0.0, 0.0)).length() < 0.2, || format!("{n}: nach R offen {}, Trage drin {}, bei {:?}", q.offen, q.trage_drin(), ort(&s, 0).pos));
        }
    }
    c.check(summen[0] == summen[1], || format!("{n}: zwei Läufe sind verschieden"));
    Ok(())
}

/// two sides that fight on the heath, an ambulance of each nearest to the other side's crews and in the open; the player watches from one of them
fn gefecht(c: &mut Ctx) -> Result<(), String> {
    let g = crate::app::munster_gelaende();
    let mut s = crate::t_handwaffen::spiel(&g, "g95", "p8")?;
    let mut dazu = |art: Art, x: f64, z: f64, seite: u8| {
        let [x, z] = g.freier_platz(x, z);
        let o = (Vec3::new(x, g.hoehe(x, z) + 0.05, z), if seite == 0 { core::f64::consts::PI } else { 0.0 });
        s.panzer_dazu(art, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(seite);
        }
    };
    // (blue in the south, red in the north; between them, well before the lines, the ambulances)
    dazu(Art::SaniDreiachs, 20.0, 450.0, 0);
    dazu(Art::SaniGelaende, -40.0, 440.0, 1);
    dazu(Art::LkwSani, 60.0, 470.0, 0);
    dazu(Art::Leopard, 0.0, 620.0, 0);
    dazu(Art::Puma, 60.0, 640.0, 0);
    dazu(Art::T90M, -20.0, 260.0, 1);
    dazu(Art::Bmp3, 40.0, 250.0, 1);
    const SANI: usize = 3;
    for k in 0..SANI {
        brechen(&mut s, k);
    }
    s.benutzen("panzer:0");
    lauf(&mut s, 60, &RUHE);
    s.tick(&Eingabe { gefecht: true, ..RUHE });
    for k in 0..SANI {
        brechen(&mut s, k);
    }
    let (mut auf_sani, mut auf_andere, mut naechste, mut schuesse) = (0u32, 0u32, 0u32, 0usize);
    let mut nr_vorher = 0;
    let dauer = 60 * if c.quick { 60 } else { 120 };
    for _ in 0..dauer {
        s.tick(&RUHE);
        let Some(g) = &s.gefecht else { break };
        // (whoever is nearest to a crew: with an ambulance there it would be chosen, were it none)
        for (k, ki) in g.ki.iter().enumerate().skip(SANI) {
            match ki.ziel {
                Some(z) if z < SANI => auf_sani += 1,
                Some(_) => {
                    auf_andere += 1;
                    let hier = g.panzer[k].lage(&s.sim).pos;
                    let nah = (0..g.panzer.len()).filter(|&i| g.panzer[i].seite != g.panzer[k].seite && !g.panzer[i].zerstoert()).min_by(|&a, &b| (g.panzer[a].lage(&s.sim).pos - hier).length().total_cmp(&(g.panzer[b].lage(&s.sim).pos - hier).length()));
                    naechste += u32::from(nah.is_some_and(|i| i < SANI));
                }
                None => {}
            }
        }
        schuesse += g.geschosse.iter().filter(|x| x.nr > nr_vorher).count();
        nr_vorher = g.geschosse.iter().map(|x| x.nr).fold(nr_vorher, u32::max);
    }
    let g = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    c.check(auf_andere > 60 * 5 && naechste > 60 && schuesse >= 3, || format!("das Gefecht sagt nichts: {auf_andere} Takte ein Ziel, davon {naechste} mit einem Sanitätswagen als nächstem, {schuesse} Schüsse"));
    c.check(auf_sani == 0, || format!("{auf_sani} Takte lang zielt eine Besatzung auf ein Sanitätsfahrzeug"));
    let heil: Vec<f64> = g.panzer[..SANI].iter().map(|p| p.schaden.struktur).collect();
    c.note(&format!("Gefecht: {:.0} s mit Ziel, davon {:.0} s ein Sanitätswagen näher als das Ziel, {schuesse} Schüsse; die Sanitätswagen danach {heil:.2?}", auf_andere as f64 * DT, naechste as f64 * DT));
    // ---- a find of the Pegasus on one of them sends nobody there: with every one of them reported the crews' hints name none
    for z in g.panzer.iter().take(SANI) {
        c.check(z.als_ziel(&s.sim).geparkt, || format!("{} gilt den anderen als Ziel", z.bau.art.name()));
    }
    Ok(())
}

// ---- the sign

/// a picture's texels as red, light or something else
fn farbe(p: &[u8]) -> u8 {
    let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
    if r > 95 && r > 2 * g && r > 2 * b { 1 } else if r > 120 && g > 110 && b > 100 && (r - b).abs() < 60 { 2 } else { 0 }
}

/// whether a picture of n x n texels (r g b a) shows a red cross on light ground: a patch of red as wide as it is high whose arms are full, whose
/// corners are light -> where
pub fn rotes_kreuz(px: &[u8], n: usize) -> Option<[usize; 4]> {
    let f: Vec<u8> = px.chunks_exact(4).map(farbe).collect();
    let mut da = vec![false; n * n];
    let mut stapel = Vec::new();
    for k in 0..n * n {
        if f[k] != 1 || da[k] {
            continue;
        }
        let (mut x0, mut x1, mut y0, mut y1, mut zahl) = (n, 0, n, 0, 0usize);
        da[k] = true;
        stapel.push(k);
        while let Some(k) = stapel.pop() {
            let (x, y) = (k % n, k / n);
            (x0, x1, y0, y1, zahl) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y), zahl + 1);
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let (a, b) = (x as i32 + dx, y as i32 + dy);
                if a >= 0 && b >= 0 && (a as usize) < n && (b as usize) < n {
                    let q = b as usize * n + a as usize;
                    if f[q] == 1 && !da[q] {
                        da[q] = true;
                        stapel.push(q);
                    }
                }
            }
        }
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        if w < 7 || h < 7 || w * 10 > h * 13 || h * 10 > w * 13 {
            continue;
        }
        // (a cross of arms between a fifth and a half of its width: 36 to 75 per cent of its square)
        let anteil = zahl as f64 / (w * h) as f64;
        let feld = |fx: f64, fy: f64, was: u8| {
            let (r, mut g, mut v) = ((w.min(h) / 14).max(1) as i32, 0, 0);
            let (mx, my) = (x0 as f64 + fx * w as f64, y0 as f64 + fy * h as f64);
            for a in -r..=r {
                for b in -r..=r {
                    let (x, y) = (mx as i32 + a, my as i32 + b);
                    if x >= 0 && y >= 0 && (x as usize) < n && (y as usize) < n {
                        g += 1;
                        v += i32::from(f[y as usize * n + x as usize] == was);
                    }
                }
            }
            v * 10 >= 7 * g
        };
        let arme = [(0.5, 0.12), (0.5, 0.88), (0.12, 0.5), (0.88, 0.5), (0.5, 0.5)].iter().all(|&(x, y)| feld(x, y, 1));
        let ecken = [(0.12, 0.12), (0.88, 0.12), (0.12, 0.88), (0.88, 0.88)].iter().all(|&(x, y)| feld(x, y, 2));
        if (0.34..0.78).contains(&anteil) && arme && ecken {
            return Some([x0, y0, x1, y1]);
        }
    }
    None
}

/// a cross of a colour on a ground, `arm` texels its arms' width, `lang` its height, in the middle of 256 x 256
fn bild(kreuz: [u8; 3], grund: [u8; 3], arm: i32, lang: i32) -> Vec<u8> {
    let mut v = Vec::with_capacity(256 * 256 * 4);
    for y in -128..128i32 {
        for x in -128..128i32 {
            let drin = x.abs() * 2 < arm && y.abs() * 2 < lang || y.abs() * 2 < arm && x.abs() * 2 < lang;
            let f = if drin { kreuz } else { grund };
            v.extend([f[0], f[1], f[2], 255]);
        }
    }
    v
}

fn zeichen(c: &mut Ctx) -> Result<(), String> {
    // ---- the eye itself: it sees a red cross, small and big, and no other one
    let (rot, weiss, gruen) = ([190, 20, 30], [235, 232, 225], [20, 120, 74]);
    for (arm, lang) in [(8, 24), (30, 90), (60, 200)] {
        c.check(rotes_kreuz(&bild(rot, weiss, arm, lang), 256).is_some(), || format!("ein rotes Kreuz von {lang} Bildpunkten wird nicht erkannt"));
        c.check(rotes_kreuz(&bild(weiss, gruen, arm, lang), 256).is_none() && rotes_kreuz(&bild(weiss, rot, arm, lang), 256).is_none(), || String::from("ein weißes Kreuz gilt als rotes"));
    }
    c.check(rotes_kreuz(&bild(rot, weiss, 90, 90), 256).is_none(), || String::from("ein rotes Quadrat gilt als Kreuz"));
    // ---- the texts, in both languages
    for z in crate::texte::UI_TSV.lines() {
        let k = z.to_lowercase();
        c.check(!["rotes kreuz", "roten kreuz", "rotkreuz", "red cross"].iter().any(|w| k.contains(w)), || format!("der Text nennt das rote Kreuz: {z}"));
    }
    let Some(welt) = crate::welt::munster() else {
        c.note("SKIP the textures and the vehicles' colours: no baked training area");
        return Ok(());
    };
    // ---- every colour texture of both worlds, at 256 texels
    let mut ordner = vec![format!("{welt}/texturen")];
    ordner.extend(crate::arg("--welt").map(|w| format!("{w}/texturen")));
    let t0 = plat::time_us();
    let (mut zahl, mut funde) = (0, 0);
    for o in &ordner {
        for e in plat::fs::read_dir(o).unwrap_or_default().iter().filter(|e| e.name.ends_with(".ktx2")) {
            let Some(b) = plat::read_file(&format!("{o}/{}", e.name)).and_then(|b| render3d::ktx2::Ktx2::read(&b).ok()) else {
                c.check(false, || format!("{o}/{} ist nicht zu lesen", e.name));
                continue;
            };
            if !b.srgb || b.format != render3d::TexelFormat::Bc7 {
                continue;
            }
            let k = (0..b.levels.len()).find(|k| b.size >> k <= 256).unwrap_or(0);
            let n = (b.size >> k).max(1);
            let Some(px) = render3d::bc7_to_rgba(&b.levels[k], n) else {
                c.check(false, || format!("{o}/{} ist nicht zu entpacken", e.name));
                continue;
            };
            zahl += 1;
            if let Some(w) = rotes_kreuz(&px, n as usize) {
                funde += 1;
                c.check(false, || format!("ein rotes Kreuz in {o}/{} bei {w:?} von {n}", e.name));
            }
        }
    }
    c.check(zahl > 200, || format!("nur {zahl} Texturen gesehen"));
    c.note(&format!("{zahl} Farbtexturen durchgesehen in {:.1} s, {funde} rote Kreuze", (plat::time_us() - t0) as f64 / 1e6));
    // ---- the vehicles: what is red on them are small lamps, the cross is white, its ground green
    for (art, _) in WAGEN {
        let n = art.datei();
        for (zustand, o) in [("", format!("{welt}/{n}")), ("_wrack1", format!("{welt}/{n}_wrack1")), ("_wrack2", format!("{welt}/{n}_wrack2"))] {
            if plat::file_exists(&format!("{o}/model.glb")) != 1 {
                c.note(&format!("SKIP {n}{zustand}: not baked"));
                continue;
            }
            // (the meshes as the picture has them: fertig.cell)
            let b = game2_core::bauart::Bauart::lesen(art)?;
            let d = crate::fuhrpark::Lader::neu(vec![(o, Some(crate::bild_panzer::gruppierung(&b)))]).naechstes()?.ok_or("kein Modell")?;
            let mut je: Vec<(String, f64)> = Vec::new();
            d.je_dreieck(None, &mut |stoff, p, _| {
                let f = flaeche(p);
                match je.iter_mut().find(|j| j.0 == stoff) {
                    Some(j) => j.1 += f,
                    None => je.push((String::from(stoff), f)),
                }
            });
            let mut mass = Flaechen::default();
            for (m, f) in je.iter().filter_map(|(n, f)| Some((d.doc.materials.iter().find(|m| m.name == *n)?, *f))) {
                let k = m.base_color_factor;
                let k = if bruch("kreuz") && m.name == "sani_zeichen_weiss" { [0.5, 0.01, 0.01, 1.0] } else { k };
                match m.name.as_str() {
                    "sani_zeichen_weiss" => {
                        mass.weiss += f;
                        c.check(k[..3].iter().all(|v| *v > 0.6), || format!("{n}{zustand}: das Kreuz ist nicht weiß: {k:?}"));
                    }
                    "sani_zeichen_gruen" => {
                        mass.gruen += f;
                        c.check(k[1] > 2.0 * k[0] && k[1] > 1.5 * k[2], || format!("{n}{zustand}: der Grund ist nicht grün: {k:?}"));
                    }
                    _ => {}
                }
                // (the glass of its tail lights and of its indicators)
                if m.base_color_texture.is_none() && k[0] > 0.12 && k[0] > 3.0 * k[1] && k[0] > 3.0 * k[2] {
                    c.check(["panzer_rot", "lkw_man_hx_orange"].contains(&m.name.as_str()), || format!("{n}{zustand}: {} ist rot: {k:?}", m.name));
                    mass.rot += f;
                }
            }
            c.check(mass.rot < 0.40, || format!("{n}{zustand}: {:.2} m² sind rot", mass.rot));
            c.check(if art.sanitaet() { mass.weiss > 0.10 && mass.gruen > 0.3 || zustand == "_wrack2" } else { mass.weiss == 0.0 && mass.gruen == 0.0 }, || format!("{n}{zustand}: das Kreuz {:.2} m², sein Grund {:.2} m²", mass.weiss, mass.gruen));
            if zustand.is_empty() {
                c.note(&format!("{n}: Kreuz {:.2} m² auf {:.2} m² Grün, Rot {:.3} m²", mass.weiss, mass.gruen, mass.rot));
            }
        }
    }
    Ok(())
}

#[derive(Default)]
struct Flaechen {
    weiss: f64,
    gruen: f64,
    rot: f64,
}

/// a triangle's area (m²)
fn flaeche(p: [[f32; 3]; 3]) -> f64 {
    let [a, b, c] = p.map(|q| Vec3::new(f64::from(q[0]), f64::from(q[1]), f64::from(q[2])));
    let n = (b - a).cross(c - a);
    0.5 * sqrt(n.dot(n))
}

/// the four at their places on the training area
fn platz(c: &mut Ctx) -> Result<(), String> {
    let g = crate::app::munster_gelaende();
    let mut s = crate::t_munster::spiel(&g)?;
    let wer: Vec<(Art, usize)> = WAGEN.iter().map(|w| {
        let da: Vec<usize> = s.gefecht.iter().flat_map(|g| g.panzer.iter().enumerate()).filter(|(_, p)| p.bau.art == w.0).map(|(i, _)| i).collect();
        match da[..] { [k] => Ok((w.0, k)), _ => Err(format!("{} steht {} mal da", w.0.name(), da.len())) }
    }).collect::<Result<_, String>>()?;
    let vorher: Vec<Vec3> = wer.iter().map(|w| ort(&s, w.1).pos).collect();
    if bruch("zugestellt") {
        for o in &vorher {
            kiste(&mut s.sim, *o + Vec3::new(-6.2, 0.0, -1.0), *o + Vec3::new(-5.8, 3.0, 1.0));
        }
    }
    lauf(&mut s, 60 * 4, &RUHE);
    for ((art, k), o) in wer.iter().zip(&vorher) {
        let l = ort(&s, *k);
        let x = WAGEN.iter().find(|w| w.0 == *art).map_or(0.0, |w| w.1);
        c.check((l.pos - *o).length() < 0.12 && neigung(&l) < 2.0 && (l.pos.x - x).abs() < 0.3 && (l.pos.z - crate::sanplatz::STREIFEN).abs() < 0.3, || format!("{} steht bei {:?}, {:.1} Grad schief", art.name(), l.pos, neigung(&l)));
        // (nobody else's hull in its way)
        let q = der(&s, *k);
        let nah = s.gefecht.iter().flat_map(|g| g.panzer.iter().enumerate()).filter(|(i, _)| i != k).map(|(_, p)| (p.lage(&s.sim).pos - l.pos).length() - p.bau.halb.z).fold(f64::INFINITY, f64::min);
        c.check(nah > q.bau.halb.z + 0.8, || format!("{}: der nächste Wagen ist {nah:.1} m von seiner Mitte", art.name()));
    }
    for &(art, k) in &wer {
        let n = art.name();
        s.panzer_aussteigen();
        s.benutzen(&format!("panzer:{k}"));
        lauf(&mut s, 60, &RUHE);
        c.check(s.panzer().is_some_and(|p| p.bau.art == art), || format!("{n}: man kommt an seinem Platz nicht hinein"));
        taste_t(&mut s);
        lauf(&mut s, 60 * 14, &RUHE);
        c.check(der(&s, k).offen && tueren_bei(der(&s, k), true) && (der(&s, k).trage_draussen() || !art.sanitaet()), || format!("{n}: an seinem Platz geht er nicht ganz auf: „{}“", text(&s)));
        taste_t(&mut s);
        lauf(&mut s, 60 * 14, &RUHE);
        let a = ort(&s, k);
        lauf(&mut s, 60 * 4, &Eingabe { vor: 1.0, ..RUHE });
        let weit = a.inverse_transform_point(ort(&s, k).pos).z;
        c.check(weit > 7.0, || format!("{n}: er kommt vorwärts nicht von seinem Platz: {weit:.1} m, „{}“", text(&s)));
        s.panzer_zuruecksetzen();
        lauf(&mut s, 60, &RUHE);
    }
    Ok(())
}
