// t_versorgung -- (Munster) game2 --test versorgung: the supply trailer behind the lorry, without a window, driven by the game's own input
//
//   steht      loaded and alone it stands level on its wheels and its leg, also when only its rear end is loaded; nothing on it moves
//   gezogen    hooked on, the leg comes up; top speed, a hard stop, the tightest circle, backwards into a bend: the load stays where it is
//   umladen    its sides down, not while it rolls; the forklift takes a pallet off and puts it back; what hangs over the edge keeps them down
//   fliegen    the two drive into the C-5, are lashed as one, flown, and drive out at its nose with all that is on it
//   platz      on the training area itself: V, and it hangs; without the lorry's crew nobody "makes it ready"

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::anhaenger::{Kuppel, Stellung};
use game2_core::bauart::{Art, Nutzen};
use game2_core::ladung::{auf_pritsche, Gabelstand, Halt, SORTEN};
use game2_core::spiel::{Eingabe, Modus, Spiel};
use physics::math::{atan2, sqrt};
use physics::{Iso, Vec3};

use crate::t_jet::{anlauf, ebene, j, NICHTS, XJ};
use crate::t_ladung::{arm, dazu, strecke, wo};
use crate::t_panzer::{lage, lauf, neigung, p, GRAD};
use crate::Ctx;

const PI: f64 = core::f64::consts::PI;
/// the forklift's middle before the middle of a wooden pallet in the middle of the bed: its nose 12 cm from the side that hangs down
const DRIN: f64 = 3.72;

pub fn run(c: &mut Ctx) {
    for f in [steht, gezogen, umladen, fliegen, platz] {
        if let Err(e) = f(c) {
            c.check(false, || e);
        }
    }
}

/// a plain
fn flach() -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    game2_core::welt::kiste(&mut s.sim, Vec3::new(XJ - 700.0, -1.0, -700.0), Vec3::new(XJ + 700.0, 0.0, 700.0));
    Ok(s)
}

/// the trailer on the plain (its middle, where its front looks), with all it brings along -> its number, its loads'
fn anhaenger(s: &mut Spiel, x: f64, z: f64, gier: f64, voll: bool) -> Result<(usize, Vec<usize>), String> {
    let o = (Vec3::new(XJ + x, 0.02, z), gier);
    s.panzer_dazu(Art::Versorgungsanhaenger, o, o);
    let g = s.gefecht.as_mut().ok_or("kein Gefecht")?;
    let k = g.panzer.len() - 1;
    g.panzer[k].hinstellen(false);
    let (l, bett) = (g.panzer[k].lage(&s.sim), g.panzer[k].bau.pritsche.ok_or("der Anhänger hat keine Pritsche")?);
    let mut v = Vec::new();
    if voll {
        for (sorte, ort, dreh) in auf_pritsche(bett) {
            v.push(g.ladung.stuecke.len());
            g.ladung.dazu(&mut s.sim, sorte, l.transform_point(ort), gier + PI + dreh);
        }
    }
    Ok((k, v))
}

pub fn wagen(s: &Spiel, k: usize) -> Iso {
    s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[k].lage(&s.sim))
}

fn halt(s: &Spiel, n: usize) -> Halt {
    s.gefecht.as_ref().map_or(Halt::Weg, |g| g.ladung.stuecke[n].halt)
}

fn text(s: &Spiel) -> String {
    s.meldung.as_ref().map(|m| m.text.clone()).unwrap_or_default()
}

/// where the loads are in the trailer's frame
pub fn drauf(s: &Spiel, k: usize, v: &[usize]) -> Vec<Vec3> {
    let l = wagen(s, k);
    v.iter().map(|&n| l.inverse_transform_point(wo(s, n).pos)).collect()
}

pub fn verrutscht(a: &[Vec3], b: &[Vec3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max)
}

/// a joint's value: 0 at rest, 1 at its other end
fn stellt(s: &Spiel, k: usize, art: Nutzen) -> f64 {
    let Some(p) = s.gefecht.as_ref().map(|g| &g.panzer[k]) else { return -1.0 };
    p.bau.gelenke.iter().zip(&p.gelenke).filter(|(g, _)| g.nutzen == art).map(|(g, w)| ((w - g.ruhe) / (if g.bis == g.ruhe { g.von } else { g.bis } - g.ruhe)).abs()).fold(0.0, f64::max)
}

fn steht(c: &mut Ctx) -> Result<(), String> {
    let mut s = flach()?;
    let (k, v) = anhaenger(&mut s, 0.0, 0.0, 0.4, true)?;
    lauf(&mut s, 60 * 3, &NICHTS);
    let masse: f64 = v.iter().map(|&n| s.gefecht.as_ref().map_or(0.0, |g| SORTEN[g.ladung.stuecke[n].sorte].masse)).sum();
    let beladen = s.gefecht.as_ref().map_or(0.0, |g| g.panzer[k].beladen);
    c.check(v.len() == 3 && v.iter().all(|&n| matches!(halt(&s, n), Halt::Anhaenger { .. })) && beladen == masse, || format!("auf dem Anhänger stehen {} Lasten, {beladen} von {masse} kg", v.len()));
    let (l, d) = (wagen(&s, k), drauf(&s, k, &v));
    c.check(neigung(&l) < 1.0 && l.pos.y.abs() < 0.06, || format!("beladen steht er {:.2} Grad schief, {:.3} m hoch", neigung(&l), l.pos.y));
    c.check(stellt(&s, k, Nutzen::Stuetzrad) == 1.0, || String::from("ohne Lkw ist sein Bein nicht unten"));
    lauf(&mut s, 60 * 10, &NICHTS);
    let (m, e) = (wagen(&s, k), drauf(&s, k, &v));
    c.check((m.pos - l.pos).length() < 0.01 && verrutscht(&d, &e) < 0.005, || format!("in 10 s rollt er {:.3} m, die Ladung rutscht {:.3} m", (m.pos - l.pos).length(), verrutscht(&d, &e)));
    c.note(&format!("beladen mit {beladen:.0} kg: {:.2} Grad, Öse {:.3} m hoch", neigung(&m), s.gefecht.as_ref().and_then(|g| g.oese_ort(&s.sim, k)).map_or(0.0, |o| o.0.y)));
    // ---- only at its rear end: it does not go up in front
    let mut s = flach()?;
    let (k, _) = anhaenger(&mut s, 0.0, 0.0, 0.0, false)?;
    let ort = wagen(&s, k).transform_point(Vec3::new(0.0, 1.33, 1.95)) - Vec3::X * XJ;
    dazu(&mut s, "ladung_luftpalette", ort.x, ort.y, ort.z, PI / 2.0);
    lauf(&mut s, 60 * 4, &NICHTS);
    let l = wagen(&s, k);
    c.check(neigung(&l) < 2.0, || format!("nur hinten beladen steht er {:.2} Grad schief", neigung(&l)));
    Ok(())
}

/// the lorry with the loaded trailer half a metre behind its hook, hooked on; the player in the lorry
pub fn gespann(s: &mut Spiel, z: f64) -> Result<(usize, usize, Vec<usize>), String> {
    let o = (Vec3::new(XJ, 0.02, z), 0.0);
    s.panzer_dazu(Art::LkwHx, o, o);
    let l = s.gefecht.as_ref().map_or(0, |g| g.panzer.len() - 1);
    let (k, v) = anhaenger(s, 0.05, z + 4.23 + 0.5 + 6.05, PI, true)?;
    lauf(s, 60 * 2, &NICHTS);
    s.benutzen(&format!("panzer:{l}"));
    lauf(s, 30, &NICHTS);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    lauf(s, 120, &NICHTS);
    if !s.gefecht.as_ref().is_some_and(|g| g.panzer[k].zug.as_ref().is_some_and(|z| z.haengt() && z.an == Some(l))) {
        return Err(format!("der Anhänger hängt nicht am Lkw: {}", text(s)));
    }
    Ok((l, k, v))
}

fn knick(s: &Spiel, l: usize, k: usize) -> f64 {
    let Some((a, b)) = s.gefecht.as_ref().and_then(|g| g.haken_ort(&s.sim, l).zip(g.oese_ort(&s.sim, k))) else { return f64::NAN };
    atan2(a.1.cross(b.1).length(), a.1.dot(b.1)) / GRAD
}

fn tempo(s: &Spiel) -> f64 {
    s.sim.velocity(p(s).koerper).map_or(0.0, |v| sqrt(v.0.x * v.0.x + v.0.z * v.0.z))
}

fn gezogen(c: &mut Ctx) -> Result<(), String> {
    let mut s = flach()?;
    let (l, k, v) = gespann(&mut s, 500.0)?;
    c.check(stellt(&s, k, Nutzen::Stuetzrad) == 0.0, || String::from("angehängt bleibt sein Bein unten"));
    let d = drauf(&s, k, &v);
    // ---- to its top speed, a hard stop
    let (mut schnell, mut schief) = (0.0f64, 0.0f64);
    for _ in 0..60 * 35 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        schnell = schnell.max(tempo(&s));
        schief = schief.max(neigung(&wagen(&s, k)));
    }
    let gerade = knick(&s, l, k);
    let (a, tv) = (lage(&s).pos, tempo(&s));
    for _ in 0..60 * 12 {
        s.tick(&Eingabe { bremse: true, ..NICHTS });
        schief = schief.max(neigung(&wagen(&s, k)));
    }
    let weg = (lage(&s).pos - a).length();
    c.check(schnell > 14.0 && gerade < 3.0 && schief < 4.0 && tempo(&s) < 0.05 && weg < tv * tv / 3.0, || format!("beladen: {:.0} km/h, Knick {gerade:.1}, schief {schief:.1} Grad, aus {tv:.1} m/s steht er nach {weg:.0} m", schnell * 3.6));
    // ---- round the tightest circle, then backwards until the two are bent as far as they go
    let mut eng = 0.0f64;
    for _ in 0..60 * 25 {
        let vor = if tempo(&s) < 3.0 { 0.5 } else { 0.0 };
        s.tick(&Eingabe { vor, seite: 1.0, ..NICHTS });
        (eng, schief) = (eng.max(knick(&s, l, k)), schief.max(neigung(&wagen(&s, k))));
    }
    let mut zurueck = 0.0f64;
    for _ in 0..60 * 24 {
        let vor = if tempo(&s) < 1.5 { -0.5 } else { 0.0 };
        s.tick(&Eingabe { vor, seite: 0.35, ..NICHTS });
        (zurueck, schief) = (zurueck.max(knick(&s, l, k)), schief.max(neigung(&wagen(&s, k))));
    }
    let haengt = s.gefecht.as_ref().is_some_and(|g| g.panzer[k].zug.as_ref().is_some_and(|z| z.haengt()));
    c.check(haengt && eng > 20.0 && zurueck < 78.0 && zurueck > 40.0 && schief < 8.0, || format!("hängt {haengt}, im Kreis {eng:.0}, rückwärts {zurueck:.0} Grad geknickt, {schief:.1} Grad schief"));
    lauf(&mut s, 60 * 16, &Eingabe { vor: 0.4, ..NICHTS });
    let e = drauf(&s, k, &v);
    c.check(verrutscht(&d, &e) < 0.05 && v.iter().all(|&n| matches!(halt(&s, n), Halt::Anhaenger { .. })), || format!("die Ladung ist {:.3} m verrutscht", verrutscht(&d, &e)));
    c.note(&format!("Lkw mit {:.1} t am Haken: {:.0} km/h, Bremsweg {weg:.0} m, im Kreis {eng:.0}, rückwärts {zurueck:.0} Grad, Ladung verrutscht {:.4} m", (4900.0 + s.gefecht.as_ref().map_or(0.0, |g| g.panzer[k].beladen)) / 1000.0, schnell * 3.6, verrutscht(&d, &e)));
    // ---- its sides stay up while it rolls
    lauf(&mut s, 60 * 3, &Eingabe { vor: 0.5, ..NICHTS });
    s.benutzen(&format!("panzer:{k}"));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    c.check(!s.gefecht.as_ref().is_some_and(|g| g.panzer[k].offen) && text(&s).contains("im Stand"), || format!("in der Fahrt gehen die Bordwände auf: {}", text(&s)));
    // ---- standing they go down and what is loose now stays; whoever drives off like that still pulls it
    s.benutzen(&format!("panzer:{l}"));
    lauf(&mut s, 60 * 8, &Eingabe { bremse: true, ..NICHTS });
    s.benutzen(&format!("panzer:{k}"));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    let d = drauf(&s, k, &v);
    lauf(&mut s, 60 * 5, &NICHTS);
    let um = verrutscht(&d, &drauf(&s, k, &v));
    c.check(stellt(&s, k, Nutzen::Auf) == 1.0 && um < 0.01, || format!("am Haken geöffnet: Wände {:.2}, die Ladung rutscht {um:.3} m, {}", stellt(&s, k, Nutzen::Auf), text(&s)));
    s.benutzen(&format!("panzer:{l}"));
    lauf(&mut s, 30, &NICHTS);
    let a = wagen(&s, k).pos;
    lauf(&mut s, 60 * 5, &Eingabe { vor: 0.5, ..NICHTS });
    let weg = (wagen(&s, k).pos - a).length();
    c.check(weg > 5.0, || format!("mit offenen Wänden folgt er nur {weg:.1} m weit"));
    Ok(())
}

/// the forks to the height of the next pocket
fn auf_hoehe(s: &mut Spiel) {
    let hoch = |s: &Spiel| match s.gefecht.as_ref().and_then(|g| g.gabelstand(&s.sim)) {
        Some(Gabelstand::Vor { hoch, .. }) => hoch,
        _ => 0.0,
    };
    let wie = if hoch(s) >= 0.0 { 1.0 } else { -1.0 };
    arm(s, 0, wie, |s| hoch(s) * wie < 0.004);
}

fn umladen(c: &mut Ctx) -> Result<(), String> {
    let mut s = flach()?;
    // (it looks to the west, its left side to the south, where the forklift comes from)
    let (k, v) = anhaenger(&mut s, 0.0, 0.0, PI / 2.0, true)?;
    let o = (Vec3::new(XJ, 0.0, 14.0), 0.0);
    let palette = v[2];
    lauf(&mut s, 60 * 2, &NICHTS);
    let x = wo(&s, palette).pos.x;
    s.panzer_dazu(Art::Stapler, (Vec3::new(x, 0.0, 14.0), 0.0), o);
    lauf(&mut s, 60 * 2, &NICHTS);
    // ---- on foot beside it: T
    let seite = wagen(&s, k).transform_point(Vec3::new(2.2, 0.0, 1.0));
    s.figur.position = Vec3::new(seite.x, 0.0, seite.z);
    s.tick(&NICHTS);
    c.check(s.modus == Modus::ZuFuss && s.gefecht.as_ref().is_some_and(|g| g.am_anhaenger(&s.sim, s.figur.position) == Some(k)), || format!("zu Fuß neben ihm: {:?}", s.modus));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 3, &NICHTS);
    c.check(stellt(&s, k, Nutzen::Auf) == 1.0 && v.iter().all(|&n| halt(&s, n) == Halt::Frei), || format!("offen: Wände {:.2}, {:?}", stellt(&s, k, Nutzen::Auf), v.iter().map(|&n| halt(&s, n)).collect::<Vec<_>>()));
    let vorher = drauf(&s, k, &v);
    lauf(&mut s, 60 * 10, &NICHTS);
    let um = verrutscht(&vorher, &drauf(&s, k, &v));
    c.check(um < 0.01, || format!("auf der offenen Pritsche rutscht die Ladung in 10 s {um:.3} m"));
    // ---- the forklift: to the pallet's pocket, up, back, down
    s.figur.position = Vec3::new(XJ + 30.0, 0.0, 30.0);
    s.benutzen(&format!("panzer:{}", k + 1));
    lauf(&mut s, 30, &NICHTS);
    let zp = wo(&s, palette).pos.z;
    strecke(&mut s, [x, 14.0], [x, zp + 6.7], 1.0);
    auf_hoehe(&mut s);
    strecke(&mut s, [x, 14.0], [x, zp + DRIN], 0.7);
    arm(&mut s, 0, 1.0, |s| matches!(halt(s, palette), Halt::Gabel { .. }) && wo(s, palette).pos.y > 1.45);
    c.check(matches!(halt(&s, palette), Halt::Gabel { .. }) && wo(&s, palette).pos.y > 1.4, || format!("vom Anhänger: {:?} bei {:.2} m, {:?}", halt(&s, palette), wo(&s, palette).pos.y, s.gefecht.as_ref().and_then(|g| g.gabelstand(&s.sim))));
    strecke(&mut s, [x, 0.0], [x, 12.0], -1.0);
    let rest = drauf(&s, k, &v);
    let um = [0usize, 1].iter().map(|&i| (rest[i] - vorher[i]).length()).fold(0.0, f64::max);
    c.check(um < 0.05, || format!("beim Abladen rutschen die anderen {um:.3} m"));
    arm(&mut s, 0, -1.0, |_| false);
    c.check(halt(&s, palette) == Halt::Frei && wo(&s, palette).pos.y.abs() < 0.03, || format!("abgesetzt: {:?} bei {:.2} m", halt(&s, palette), wo(&s, palette).pos.y));
    // ---- and back onto it, first too far out: the sides stay down
    let rauf = |s: &mut Spiel, bis: f64| {
        arm(s, 0, 1.0, |s| wo(s, palette).pos.y > 1.48);
        strecke(s, [x, 14.0], [x, bis], 0.7);
        arm(s, 0, -1.0, |s| halt(s, palette) == Halt::Frei);
        let h = p(s).gelenke[0];
        arm(s, 0, -1.0, |s| p(s).gelenke[0] < h - 0.06);
        strecke(s, [x, bis], [x, 12.0], -0.9);
    };
    rauf(&mut s, zp + DRIN + 0.85);
    let zu = |s: &mut Spiel| {
        s.benutzen(&format!("panzer:{k}"));
        s.tick(&Eingabe { auf: true, ..NICHTS });
        lauf(s, 60 * 3, &NICHTS);
        let offen = s.gefecht.as_ref().is_some_and(|g| g.panzer[k].offen);
        s.benutzen(&format!("panzer:{}", k + 1));
        s.tick(&NICHTS);
        offen
    };
    let y = drauf(&s, k, &[palette])[0];
    let offen = zu(&mut s);
    c.check(offen && text(&s).contains("über den Rand"), || format!("mit der Palette bei {y:?} gehen die Wände zu: {}", text(&s)));
    // (taken again, further in)
    strecke(&mut s, [x, 14.0], [x, zp + DRIN + 0.85], 0.7);
    arm(&mut s, 0, 1.0, |s| matches!(halt(s, palette), Halt::Gabel { .. }) && wo(s, palette).pos.y > 1.45);
    rauf(&mut s, zp + DRIN);
    let y = drauf(&s, k, &[palette])[0];
    let offen = zu(&mut s);
    c.check(!offen && stellt(&s, k, Nutzen::Auf) == 0.0 && v.iter().all(|&n| matches!(halt(&s, n), Halt::Anhaenger { .. })), || format!("mit der Palette bei {y:?} bleiben die Wände offen: {}, {:?}", text(&s), v.iter().map(|&n| halt(&s, n)).collect::<Vec<_>>()));
    Ok(())
}

fn fliegen(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene(Art::C5)?;
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    let (l, k, v) = gespann(&mut s, 44.0)?;
    let d = drauf(&s, k, &v);
    let zug = |s: &Spiel| s.gefecht.as_ref().map(|g| [l, k].map(|i| wagen(s, 0).inv_mul(&g.panzer[i].lage(&s.sim)).pos)).unwrap_or_default();
    let z = wagen(&s, 0).pos.z;
    strecke(&mut s, [XJ, 44.0], [XJ, z - 7.0], 2.5);
    let hier = zug(&s);
    c.check(hier.iter().all(|q| q.x.abs() < 0.4 && q.y > 2.4) && hier[1].z > -14.0, || format!("im Laderaum stehen die beiden bei {hier:?}"));
    // ---- lashed as one
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    let masse = Art::LkwHx.werte().masse + Art::Versorgungsanhaenger.werte().masse + s.gefecht.as_ref().map_or(0.0, |g| g.panzer[k].beladen);
    c.check(p(&s).bau.art == Art::C5 && (p(&s).zuladung - masse).abs() < 0.5, || format!("gesichert sind {} statt {masse} kg: {}", p(&s).zuladung, text(&s)));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    let vorher = zug(&s);
    let (weg, _, _) = anlauf(&mut s, false);
    lauf(&mut s, 60 * 10, &NICHTS);
    let um = verrutscht(&vorher, &zug(&s)).max(verrutscht(&d, &drauf(&s, k, &v)));
    c.check(weg > 0.0 && !j(&s).boden && um < 0.03, || format!("im Flug (Start nach {weg:.0} m) verrutscht das Gespann {um:.3} m"));
    // ---- out at the nose, all still on it
    let mut s = ebene(Art::C5)?;
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    let (l, k, v) = gespann(&mut s, 44.0)?;
    let d = drauf(&s, k, &v);
    let z = wagen(&s, 0).pos.z;
    strecke(&mut s, [XJ, 44.0], [XJ, z - 7.0], 2.5);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    lauf(&mut s, 60, &NICHTS);
    s.benutzen(&format!("panzer:{l}"));
    lauf(&mut s, 30, &NICHTS);
    strecke(&mut s, [XJ, z - 7.0], [XJ, z - 54.0], 2.5);
    let (a, b) = (lage(&s).pos, wagen(&s, k).pos);
    let haengt = s.gefecht.as_ref().is_some_and(|g| g.panzer[k].zug.as_ref().is_some_and(|z| z.haengt()));
    c.check(haengt && a.y.abs() < 0.1 && b.y.abs() < 0.1 && b.z < z - 36.0, || format!("durch den Bug hinaus: Lkw {a:?}, Anhänger {b:?}, hängt {haengt}"));
    c.check(verrutscht(&d, &drauf(&s, k, &v)) < 0.05 && p(&s).schaden.struktur > 0.999, || format!("dabei verrutscht die Ladung {:.3} m", verrutscht(&d, &drauf(&s, k, &v))));
    Ok(())
}

fn platz(c: &mut Ctx) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(&crate::app::munster_gelaende())?;
    lauf(&mut s, 60 * 3, &NICHTS);
    let g = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    let k = g.panzer.iter().position(|p| p.bau.lastanhaenger()).ok_or("kein Versorgungsanhänger")?;
    let l = k - 1;
    c.check(g.panzer[l].bau.art == Art::LkwHx && g.panzer[k].beladen > 6500.0 && neigung(&g.panzer[k].lage(&s.sim)) < 1.5, || format!("vor ihm steht {}, geladen {} kg", g.panzer[l].bau.art.name(), g.panzer[k].beladen));
    // (nobody makes it ready to fire, whoever fights)
    c.check(g.panzer[k].zug.as_ref().is_some_and(|z| z.stellung == Stellung::Fahrt && !z.bereit && z.leute.is_empty()), || String::from("der Anhänger ist in Stellung gegangen"));
    s.benutzen(&format!("panzer:{l}"));
    lauf(&mut s, 60, &NICHTS);
    c.check(s.gefecht.as_ref().and_then(|g| g.kuppelhinweis(&s.sim, None)) == Some(Kuppel::Anhaengen), || format!("am Platz: {:?}", s.gefecht.as_ref().and_then(|g| g.kuppelhinweis(&s.sim, None))));
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    lauf(&mut s, 120, &NICHTS);
    let a = wagen(&s, k).pos;
    lauf(&mut s, 60 * 8, &Eingabe { vor: 0.6, ..NICHTS });
    let weg = (wagen(&s, k).pos - a).length();
    c.check(weg > 15.0 && s.gefecht.as_ref().is_some_and(|g| g.am_haken(l) == Some(k)), || format!("er folgt dem Lkw {weg:.1} m weit"));
    Ok(())
}

/// on the training area: the two where they wait, the forklift at the open bed, the way into the C-5, in its hold
pub fn bilder(st: &mut crate::bilder::Studio, foto: &mut crate::t_anhaenger::Foto) -> Result<(), String> {
    let finde = |s: &Spiel, a: Art| s.gefecht.as_ref().and_then(|g| g.panzer.iter().rposition(|p| p.bau.art == a));
    let (Some(c5), Some(stapler), Some(k)) = (finde(&st.s, Art::C5), finde(&st.s, Art::Stapler), finde(&st.s, Art::Versorgungsanhaenger)) else { return Err(String::from("C-5, Stapler oder Anhänger fehlt")) };
    let l = k - 1;
    lauf(&mut st.s, 120, &NICHTS);
    let w = wagen(&st.s, k);
    let a = |x: f64, y: f64, z: f64| w.transform_point(Vec3::new(x, y, z));
    foto(st, "versorgung_platz", a(8.6, 3.4, -16.5), a(0.2, 1.3, -4.5), 50.0)?;
    foto(st, "versorgung_heck", a(-5.6, 3.1, 8.4), a(0.0, 1.5, -0.6), 48.0)?;
    // ---- its sides down, the forklift at the last pallet
    if let Some(g) = st.s.gefecht.as_mut() {
        g.panzer[k].offen = true;
    }
    let palette = st.s.gefecht.as_ref().map_or(Vec::new(), |g| (0..g.ladung.stuecke.len()).filter(|&n| matches!(g.ladung.stuecke[n].halt, Halt::Anhaenger { .. })).collect::<Vec<_>>());
    let Some(&palette) = palette.iter().max_by(|a, b| wo(&st.s, **a).pos.x.total_cmp(&wo(&st.s, **b).pos.x)) else { return Err(String::from("auf dem Anhänger steht nichts")) };
    let (o, y) = (wo(&st.s, palette).pos, w.pos.y);
    crate::t_anhaenger::hinsetzen(&mut st.s, stapler, Vec3::new(o.x + 13.0, y + 0.05, o.z), PI / 2.0);
    st.s.benutzen(&format!("panzer:{stapler}"));
    lauf(&mut st.s, 60 * 3, &NICHTS);
    strecke(&mut st.s, [o.x + 13.0, o.z], [o.x + 6.7, o.z], 1.0);
    auf_hoehe(&mut st.s);
    strecke(&mut st.s, [o.x + 13.0, o.z], [o.x + DRIN, o.z], 0.7);
    arm(&mut st.s, 0, 1.0, |s| matches!(halt(s, palette), Halt::Gabel { .. }) && wo(s, palette).pos.y > y + 1.75);
    strecke(&mut st.s, [o.x, o.z], [o.x + 5.2, o.z], -0.8);
    foto(st, "versorgung_umladen", o + Vec3::new(6.0, 2.6, 7.5), o + Vec3::new(1.2, 0.5, -0.6), 52.0)?;
    foto(st, "versorgung_pritsche", o + Vec3::new(5.5, 4.4, -8.5), o + Vec3::new(-0.6, 0.0, -2.2), 50.0)?;
    // ---- shut again, hooked on, into the plane
    if let Some(g) = st.s.gefecht.as_mut() {
        g.panzer[k].offen = false;
    }
    st.s.benutzen(&format!("panzer:{c5}"));
    lauf(&mut st.s, 60, &NICHTS);
    // (the pictures of the loads may have left it open)
    if !p(&st.s).offen {
        st.s.tick(&Eingabe { auf: true, ..NICHTS });
        lauf(&mut st.s, 60 * 26, &NICHTS);
    }
    let f = wagen(&st.s, c5);
    let cx = f.pos.x;
    // (the two Wolves that wait there make room)
    let wolf: Vec<(usize, Vec3)> = st.s.gefecht.as_ref().map_or(Vec::new(), |g| g.panzer.iter().map(|p| (p.nr, p.lage(&st.s.sim).pos, p.bau.art)).filter(|x| x.2 == Art::Jeep && (x.1.x - cx).abs() < 4.0 && x.1.z > 220.0).map(|x| (x.0, x.1)).collect());
    for (n, o) in wolf {
        crate::t_anhaenger::hinsetzen(&mut st.s, n, o + Vec3::new(13.0, 0.05, 0.0), 0.0);
    }
    // (both set over behind the tail, with what stands on the bed)
    let (alt, neu) = (wagen(&st.s, l), game2_core::panzer::lage_von(Vec3::new(cx, y + 0.02, 250.0), 0.0));
    let mit: Vec<_> = st.s.gefecht.as_ref().map_or(Vec::new(), |g| g.ladung.stuecke.iter().filter(|x| matches!(x.halt, Halt::Anhaenger { .. })).map(|x| x.koerper).chain([g.panzer[l].koerper, g.panzer[k].koerper]).collect());
    for b in mit {
        if let Some(i) = st.s.sim.iso(b) {
            st.s.sim.set_iso(b, neu.mul(&alt.inv_mul(&i)));
        }
    }
    st.s.benutzen(&format!("panzer:{l}"));
    lauf(&mut st.s, 60, &NICHTS);
    st.s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    lauf(&mut st.s, 120, &NICHTS);
    strecke(&mut st.s, [cx, 250.0], [cx, 214.0], 2.2);
    let g = lage(&st.s);
    foto(st, "versorgung_rampe", g.transform_point(Vec3::new(-10.5, 3.6, -19.0)), g.transform_point(Vec3::new(0.0, 2.4, -3.0)), 55.0)?;
    let ziel = f.pos.z - 7.0;
    strecke(&mut st.s, [cx, 250.0], [cx, ziel], 2.2);
    foto(st, "versorgung_laderaum", f.transform_point(Vec3::new(-2.0, 4.9, -15.0)), f.transform_point(Vec3::new(0.3, 3.6, -3.0)), 66.0)?;
    foto(st, "versorgung_bug", f.transform_point(Vec3::new(4.8, 3.2, 38.0)), f.transform_point(Vec3::new(0.0, 4.0, 12.0)), 50.0)?;
    Ok(())
}
