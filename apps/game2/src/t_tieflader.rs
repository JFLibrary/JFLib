// t_tieflader -- (Munster) game2 --test tieflader: the heavy transporter SLT Mammut (game2_core/tieflader.rs), without a window, driven by the
// game's own input
//
//   daten       what its file says; which vehicles go on it, and why the others do not
//   steht       alone on its legs it is level and stays where it is, on a slope and loaded too
//   ankuppeln   backwards under the neck, the key; a lorry does not take it, a saddle tractor no gun; off again
//   rampen      down and up, the feet on the ground on the flat, before a rise and a hollow; not while it drives, not onto something; while they
//               are down the train stands
//   verladen    a Leopard drives up, is tied down and driven off again; light vehicles, two at once
//   reise       tied down over sleepers, up a hill, through a tight bend, a full stop: it stands where it stood, to the millimetre; what the
//               weight costs; backwards; over the heath and its ways
//   lose        not tied down it slides in the same stop, tied down it does not
//   nein        too heavy, too wide, too long, an aircraft, half on it: the reason
//   kran        a crane sets a vehicle on it: no chains while its slings are on, then as for any other
//   winde       a wreck comes up by the winches and is tied down; askew, too far, the ramps up: the reason
//   schaden     the tractor lost, the trailer lost, all put up again
//   stellt_ab   the loaded trailer put down on its legs: it does not tip, creep or rock
//   gleich      two runs, the same numbers; what a tick costs

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::anhaenger::Kuppel;
use game2_core::bauart::{Art, Bauart};
use game2_core::gefecht::Gefecht;
use game2_core::panzer::{Ende, Panzer};
use game2_core::spiel::{Eingabe, Spiel, DT};
use game2_core::tieflader::{hinter, Nein};
use game2_core::welt;
use physics::math::{atan2, sincos, sqrt};
use physics::{Iso, Quat, RigidBody, Shape, Vec3};

use crate::t_panzer::{ebene, lauf, neigung, GRAD, X};
use crate::Ctx;

const PI: f64 = core::f64::consts::PI;
/// the tractor, the low-loader, what is to go on it
pub(crate) const ZUG: usize = 0;
pub(crate) const TIEF: usize = 1;
pub(crate) const LAST: usize = 2;

type Pruefung = fn(&mut Ctx) -> Result<(), String>;
pub const ALLE: &[(&str, Pruefung)] = &[
    ("daten", daten),
    ("steht", steht),
    ("ankuppeln", ankuppeln),
    ("rampen", rampen),
    ("verladen", verladen),
    ("reise", reise),
    ("gelaende", gelaende),
    ("lose", lose),
    ("nein", nein),
    ("kran", kran),
    ("winde", winde),
    ("schaden", schaden),
    ("stellt_ab", stellt_ab),
    ("gleich", gleich),
];

pub fn run(c: &mut Ctx) {
    for (_, f) in ALLE {
        if let Err(e) = f(c) {
            c.check(false, || e);
        }
    }
}

// ---- what the tests look at

pub(crate) fn g(s: &Spiel) -> &Gefecht {
    s.gefecht.as_ref().unwrap_or_else(|| unreachable!())
}

pub(crate) fn p(s: &Spiel, k: usize) -> &Panzer {
    &g(s).panzer[k]
}

pub(crate) fn lage(s: &Spiel, k: usize) -> Iso {
    p(s, k).lage(&s.sim)
}

pub(crate) fn tempo(s: &Spiel, k: usize) -> f64 {
    s.sim.velocity(p(s, k).koerper).map_or(0.0, |v| v.0.length())
}

pub(crate) fn text(s: &Spiel) -> String {
    s.meldung.as_ref().map(|m| m.text.clone()).unwrap_or_default()
}

pub(crate) fn haengt(s: &Spiel) -> bool {
    g(s).auflieger(ZUG) == Some(TIEF)
}

/// how far the two are bent against each other (degrees), how far the pin is from the saddle
fn knick(s: &Spiel) -> (f64, f64) {
    match (g(s).haken_ort(&s.sim, ZUG), g(s).oese_ort(&s.sim, TIEF)) {
        (Some(a), Some(b)) => (atan2(a.1.cross(b.1).length(), a.1.dot(b.1)) / GRAD, (a.0 - b.0).length()),
        _ => (f64::NAN, f64::NAN),
    }
}

/// something done to the fight itself
pub(crate) fn mit<T>(s: &mut Spiel, f: impl FnOnce(&mut Gefecht, &mut physics::Simulation) -> T) -> Option<T> {
    let mut g = s.gefecht.take()?;
    let t = f(&mut g, &mut s.sim);
    s.gefecht = Some(g);
    Some(t)
}

pub(crate) fn ruhe() -> Eingabe {
    Eingabe::default()
}

pub(crate) fn gas(vor: f64) -> Eingabe {
    Eingabe { vor, ..ruhe() }
}

pub(crate) fn bremse() -> Eingabe {
    Eingabe { bremse: true, ..ruhe() }
}

pub(crate) fn taste_v(s: &mut Spiel) {
    s.tick(&Eingabe { kuppeln: true, ..ruhe() });
}

pub(crate) fn taste_t(s: &mut Spiel) {
    s.tick(&Eingabe { auf: true, ..ruhe() });
}

pub(crate) fn taste_b(s: &mut Spiel) {
    s.tick(&Eingabe { arbeit: true, ..ruhe() });
}

/// the train on the ground at `o`, driving to where `gier` says, coupled as the training area puts it up; `art` behind it, `weit` behind the ramps'
/// feet and turned about by `dreh`; the player in the tractor
fn zug_auf(s: &mut Spiel, o: Vec3, gier: f64, last: &[(Art, f64, f64)]) -> Result<(), String> {
    let (a, b) = (Bauart::lesen(Art::SltMammut)?, Bauart::lesen(Art::SltTieflader)?);
    let r = Quat::from_axis_angle(Vec3::Y, gier);
    // (the tractor's frame looks back along the way)
    let h = hinter(&a, &b).ok_or("die Zugmaschine hat keinen Sattel")?;
    let z = o + r.rotate(Vec3::new(0.0, 0.0, -h.z));
    s.panzer_dazu(Art::SltMammut, (o, gier), (o, gier));
    s.panzer_dazu(Art::SltTieflader, (z, gier + PI), (z, gier + PI));
    for &(art, weit, dreh) in last {
        let q = z + r.rotate(Vec3::new(0.0, 0.0, 9.9 + weit));
        s.panzer_dazu(art, (q, gier + dreh), (q, gier + dreh));
    }
    mit(s, |g, sim| g.aufsatteln(sim, ZUG, TIEF));
    lauf(s, 120, &ruhe());
    s.benutzen("panzer:0");
    lauf(s, 10, &ruhe());
    if haengt(s) { Ok(()) } else { Err(format!("der Zug hängt nicht: {:?}", knick(s))) }
}

fn hof(last: &[(Art, f64, f64)]) -> Result<Spiel, String> {
    let mut s = ebene()?;
    zug_auf(&mut s, Vec3::new(X, 0.0, 0.0), 0.0, last)?;
    Ok(s)
}

/// the ramps where they are to be -> the seconds
pub(crate) fn klappen(s: &mut Spiel, unten: bool) -> f64 {
    taste_t(s);
    let mut n = 0;
    while n < 60 * 20 && if unten { !p(s, TIEF).rampen_liegen() } else { !p(s, TIEF).rampen_oben() } {
        s.tick(&ruhe());
        n += 1;
    }
    n as f64 * DT
}

/// into vehicle `i`, up the ramps to where it stands best -> the seconds, how steep it stood, how high its front rose
pub(crate) fn hinauf(s: &mut Spiel, i: usize) -> Result<(f64, f64), String> {
    s.benutzen(&format!("panzer:{i}"));
    lauf(s, 20, &ruhe());
    let (mut n, mut steil) = (0, 0.0f64);
    loop {
        let Some((_, rest, quer, warum)) = g(s).faehrt_auf(&s.sim) else { return Err(format!("{}: nicht vor den Rampen", p(s, i).bau.art.name())) };
        if let Some(w) = warum {
            return Err(format!("{}: {w:?}", p(s, i).bau.art.name()));
        }
        if rest < 0.05 || n > 60 * 60 {
            break;
        }
        let l = lage(s, i);
        steil = steil.max(neigung(&l));
        // (towards the axis: how far beside it, how askew)
        let a = lage(s, TIEF).inv_mul(&l).rot.rotate(Vec3::Z);
        let schief = atan2(a.x, -a.z) * if a.z < 0.0 { 1.0 } else { -1.0 };
        let v = tempo(s, i);
        s.tick(&Eingabe { vor: if v < 2.5 { 1.0 } else { 0.0 }, seite: (0.8 * quer - 2.0 * schief).clamp(-0.5, 0.5), ..ruhe() });
        n += 1;
    }
    lauf(s, 60, &bremse());
    Ok((n as f64 * DT, steil))
}

/// the train with something tied down on it, the ramps up, the player at the tractor's wheel
fn beladen(art: Art) -> Result<Spiel, String> {
    let mut s = hof(&[(art, 6.0, 0.0)])?;
    klappen(&mut s, true);
    hinauf(&mut s, LAST)?;
    taste_b(&mut s);
    if !fest(&s, LAST) {
        return Err(format!("{}: nicht verzurrt: {}", art.name(), text(&s)));
    }
    s.benutzen("panzer:0");
    lauf(&mut s, 10, &ruhe());
    klappen(&mut s, false);
    lauf(&mut s, 30, &ruhe());
    Ok(s)
}

pub(crate) fn fest(s: &Spiel, i: usize) -> bool {
    g(s).auf_deck(&s.sim, TIEF).iter().any(|x| x.0 == i && x.2)
}

/// where `i` stands on the deck
pub(crate) fn auf(s: &Spiel, i: usize) -> Iso {
    lage(s, TIEF).inv_mul(&lage(s, i))
}

/// what a run showed: how far the pin came off (m), the most the tractor and the trailer leant against the ground's own lean, how far the two
/// bent (degrees), how far the load moved on the deck (m)
#[derive(Clone, Copy, Debug, Default)]
struct Fahrt {
    spalt: f64,
    neigung: [f64; 2],
    knick: f64,
    weg: f64,
    sprung: f64,
}

impl core::fmt::Display for Fahrt {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "Spalt {:.3} m, Neigung {:.1}° und {:.1}°, Knick {:.0}°, die Ladung {:.4} m, Sprung {:.4} m", self.spalt, self.neigung[0], self.neigung[1], self.knick, self.weg, self.sprung)
    }
}

fn beobachten(s: &mut Spiel, n: u32, f: &mut Fahrt, mut e: impl FnMut(&Spiel, u32) -> Eingabe) {
    let last = (s.gefecht.as_ref().map_or(0, |g| g.panzer.len()) > LAST).then(|| auf(s, LAST));
    let mitte = |s: &Spiel| s.sim.state(p(s, TIEF).koerper).map_or(Vec3::ZERO, |x| x.center);
    let mut o = mitte(s);
    for k in 0..n {
        let ein = e(s, k);
        s.tick(&ein);
        let (w, q) = (s.sim.velocity(p(s, TIEF).koerper).map_or(Vec3::ZERO, |v| v.0), mitte(s));
        f.sprung = f.sprung.max((q - o - w * DT).length());
        o = q;
        let (w, d) = knick(s);
        (f.knick, f.spalt) = (f.knick.max(w), f.spalt.max(d));
        for (n, i) in [ZUG, TIEF].into_iter().enumerate() {
            f.neigung[n] = f.neigung[n].max(neigung(&lage(s, i)));
        }
        if let Some(a) = last {
            f.weg = f.weg.max((auf(s, LAST).pos - a.pos).length());
        }
    }
}

// ---- the tests

fn daten(c: &mut Ctx) -> Result<(), String> {
    let (zug, tief) = (Bauart::lesen(Art::SltMammut)?, Bauart::lesen(Art::SltTieflader)?);
    let (h, o) = (zug.haken.ok_or("kein Sattel")?, tief.gezogen.as_ref().ok_or("nicht gezogen")?.oese);
    let bett = tief.tiefbett.as_ref().ok_or("kein Tiefbett")?;
    c.check(zug.sattel && tief.sattel && (h.y - o.y).abs() < 0.02 && zug.winden.len() == 2 && bett.rollen.len() == 2, || format!("der Sattel {h:?} und der Zapfen {o:?}"));
    c.check(bett.traegt == 70_000.0 && zug.w.masse > 20_000.0 && tief.w.masse > 20_000.0, || String::from("die Gewichte"));
    // ---- who goes on it, who does not
    let (mut geht, mut nicht) = (Vec::new(), Vec::new());
    for b in Bauart::alle()?.iter().filter(|b| b.gezogen.is_none() && b.luft.is_none()) {
        match bett.grund(b, b.w.masse, 0.0) {
            None => geht.push(b.art.name()),
            Some(n) => nicht.push(format!("{} ({n:?})", b.art.name())),
        }
    }
    c.note(&format!("{} Fahrzeuge passen auf den Tieflader; nicht: {}", geht.len(), nicht.join(", ")));
    for art in [Art::Leopard, Art::Tiger, Art::LkwHx] {
        c.check(geht.contains(&art.name()), || format!("{} passt nicht: {:?}", art.name(), Bauart::lesen(art).ok().and_then(|b| bett.grund(&b, b.w.masse, 0.0))));
    }
    c.check(Bauart::alle()?.iter().filter(|b| b.luft.is_some()).all(|b| bett.grund(b, b.w.masse, 0.0) == Some(Nein::Fliegt)), || String::from("ein Luftfahrzeug darf hinauf"));
    c.check(Bauart::alle()?.iter().filter(|b| b.glied.is_some()).all(|b| bett.grund(b, b.w.masse, 0.0) == Some(Nein::Gelenk)), || String::from("zwei Wagen mit Gelenk dürfen hinauf"));
    // ---- each reason, on a Leopard that is made so
    let leo = Bauart::lesen(Art::Leopard)?;
    let mut breit = leo.clone();
    breit.halb.x = 2.3;
    let mut spur = leo.clone();
    spur.spur_je.iter_mut().for_each(|x| *x *= 1.2);
    let mut lang = leo.clone();
    lang.halb.z = 5.0;
    c.check(matches!(bett.grund(&breit, 60_000.0, 0.0), Some(Nein::Breit(..))) && matches!(bett.grund(&spur, 60_000.0, 0.0), Some(Nein::Breit(..))), || String::from("zu breit geht hinauf"));
    c.check(matches!(bett.grund(&lang, 60_000.0, 0.0), Some(Nein::Lang(..))) && matches!(bett.grund(&leo, 70_500.0, 0.0), Some(Nein::Schwer(..))), || String::from("zu lang, zu schwer geht hinauf"));
    c.check(matches!(bett.grund(&leo, 66_500.0, 4_000.0), Some(Nein::Voll(_, frei)) if frei == 66_000.0), || String::from("die Gewichte werden nicht zusammengezählt"));
    Ok(())
}

fn steht(c: &mut Ctx) -> Result<(), String> {
    for (grad, gier) in [(0.0, 0.0), (5.0, 0.0), (5.0, 0.5 * PI), (5.0, PI)] {
        let mut s = ebene()?;
        let y = if grad > 0.0 { 6.0 } else { 0.0 };
        if grad > 0.0 {
            let rot = Quat::from_axis_angle(Vec3::X, grad * GRAD);
            let platte = RigidBody::fixed(Shape::cuboid(Vec3::new(40.0, 0.5, 40.0)), Iso::new(Vec3::new(X, y, 0.0) - rot.rotate(Vec3::new(0.0, 0.5, 0.0)), rot));
            s.sim.add(platte.with_layers(welt::EBENE_WELT, u32::MAX)).map_err(|e| format!("{e:?}"))?;
        }
        let o = (Vec3::new(X, y + 0.5, 0.0), gier);
        s.panzer_dazu(Art::SltTieflader, o, o);
        lauf(&mut s, 300, &ruhe());
        let a = p(&s, 0).lage(&s.sim);
        lauf(&mut s, 60 * 10, &ruhe());
        let b = p(&s, 0).lage(&s.sim);
        c.check((b.pos - a.pos).length() < 0.005 && (neigung(&b) - grad).abs() < 1.0, || format!("{grad} Grad, {gier:.1}: er kriecht {:.3} m in 10 s, {:.1} Grad geneigt", (b.pos - a.pos).length(), neigung(&b)));
    }
    Ok(())
}

fn ankuppeln(c: &mut Ctx) -> Result<(), String> {
    let mut s = hof(&[])?;
    c.check(g(&s).kuppelhinweis(&s.sim, None) == Some(Kuppel::Abhaengen), || String::from("kein Hinweis zum Abhängen"));
    taste_v(&mut s);
    c.check(!haengt(&s) && text(&s) == "Abgehängt.", || format!("nicht abgesattelt: {}", text(&s)));
    let o = lage(&s, TIEF);
    let v = lage(&s, ZUG).pos;
    // (its legs come down before the tractor is gone)
    lauf(&mut s, 60 * 4, &gas(0.3));
    lauf(&mut s, 180, &bremse());
    let (a, l) = (lage(&s, TIEF), lage(&s, ZUG));
    c.check((a.pos - o.pos).length() < 0.10 && neigung(&a) < 1.5 && (l.pos - v).length() > 5.0, || format!("abgesattelt: der Tieflader {:.2} m weit, {:.1} Grad geneigt; die Zugmaschine {:.1} m", (a.pos - o.pos).length(), neigung(&a), (l.pos - v).length()));
    // ---- too far: what to do; backwards under the neck, a little aside
    taste_v(&mut s);
    c.check(!haengt(&s) && text(&s).contains("rückwärts"), || format!("aus der Ferne aufgesattelt: {}", text(&s)));
    let mut n = 0;
    while !matches!(g(&s).kuppelhinweis(&s.sim, None), Some(Kuppel::Anhaengen)) && n < 60 * 30 {
        let v = tempo(&s, ZUG);
        s.tick(&if knick(&s).1 > 0.7 && v < 1.0 { gas(-0.3) } else { bremse() });
        n += 1;
    }
    let weit = knick(&s).1;
    taste_v(&mut s);
    let mut f = Fahrt::default();
    beobachten(&mut s, 180, &mut f, |_, _| ruhe());
    c.check(haengt(&s) && knick(&s).1 < 0.02 && f.sprung < 0.03, || format!("aufgesattelt aus {weit:.2} m: {}, {f}", text(&s)));
    c.note(&format!("aufsatteln nach {:.0} s rückwärts aus {weit:.2} m: {f}", n as f64 * DT));
    let legs = p(&s, TIEF);
    c.check(legs.bau.gelenke.iter().zip(&legs.gelenke).filter(|(g, _)| g.name.starts_with("stuetze")).all(|(g, w)| *w == g.ruhe), || String::from("die Stützen sind noch unten"));
    // ---- not in the drive; a lorry takes no low-loader, the tractor no gun
    lauf(&mut s, 180, &gas(0.5));
    taste_v(&mut s);
    c.check(haengt(&s) && text(&s).contains("anhalten"), || format!("in der Fahrt abgesattelt: {}", text(&s)));
    for (zieht, haengt) in [(Art::LkwHx, Art::SltTieflader), (Art::SltMammut, Art::Feldhaubitze)] {
        let (a, b) = (Bauart::lesen(zieht)?, Bauart::lesen(haengt)?);
        let h = hinter(&a, &b).ok_or("kein Haken")?;
        let mut s = ebene()?;
        let o = Vec3::new(X, 0.0, 0.0);
        let q = o + Vec3::new(0.0, 0.3, -h.z);
        s.panzer_dazu(zieht, (o, 0.0), (o, 0.0));
        s.panzer_dazu(haengt, (q, PI), (q, PI));
        lauf(&mut s, 30, &ruhe());
        s.benutzen("panzer:0");
        lauf(&mut s, 10, &ruhe());
        taste_v(&mut s);
        lauf(&mut s, 60, &ruhe());
        c.check(g(&s).gespann(0).is_none(), || format!("{} zieht {}", zieht.name(), haengt.name()));
    }
    Ok(())
}

/// the ends of the feet over the ground (m): the end of the roadway on both
fn fussspitzen(s: &Spiel, boden: impl Fn(Vec3) -> f64) -> [f64; 2] {
    let (t, l) = (p(s, TIEF), lage(s, TIEF));
    let Some(b) = &t.bau.tiefbett else { return [f64::NAN; 2] };
    [0, 1].map(|k| {
        let i = game2_core::panzer::gelenk_iso(&t.bau, &l, 0.0, 0.0, &t.gelenke, b.gelenke[2 + k]);
        let q = i.transform_point(Vec3::new(0.0, -b.fuss, 0.1965));
        q.y - boden(q)
    })
}

fn rampen(c: &mut Ctx) -> Result<(), String> {
    // ---- what the display is told of them: up at rest, on their way, lying; the key for the chains with nothing on the deck says so
    let mut s = hof(&[])?;
    lauf(&mut s, 120, &ruhe());
    let stand = |s: &Spiel| g(s).tieflader_stand(&s.sim, TIEF).map(|b| (b.liegen, b.bewegt));
    let oben = stand(&s);
    taste_b(&mut s);
    c.check(text(&s).contains("steht nichts"), || format!("B in der Zugmaschine, das Deck leer: {}", text(&s)));
    taste_t(&mut s);
    lauf(&mut s, 30, &ruhe());
    let unterwegs = stand(&s);
    lauf(&mut s, 60 * 9, &ruhe());
    let unten = stand(&s);
    c.check([oben, unterwegs, unten] == [Some((false, false)), Some((false, true)), Some((true, false))], || format!("die Rampen für die Anzeige (liegen, bewegt): {oben:?}, {unterwegs:?}, {unten:?}"));
    // ---- flat, before a rise, before a hollow
    for (grad, was) in [(0.0, "eben"), (3.5, "vor einem Anstieg"), (-3.5, "vor einer Senke")] {
        let mut s = crate::t_panzer::ebene()?;
        let kante = 11.1 + 5.2;
        let rot = Quat::from_axis_angle(Vec3::X, -grad * GRAD);
        let boden = |q: Vec3| if q.z > kante { (q.z - kante) * sincos(grad * GRAD).0 / sincos(grad * GRAD).1 } else { 0.0 };
        let mut hebt = 0.0;
        if grad != 0.0 {
            // (the plain is raised where the train stands, so that what falls away behind it does)
            hebt = 2.0;
            welt::kiste(&mut s.sim, Vec3::new(X - 8.0, 1.0, -40.0), Vec3::new(X + 8.0, 2.0, kante));
            let platte = RigidBody::fixed(Shape::cuboid(Vec3::new(8.0, 0.5, 15.0)), Iso::new(Vec3::new(X, 2.0, kante) + rot.rotate(Vec3::new(0.0, -0.5, 15.0)), rot));
            s.sim.add(platte.with_layers(welt::EBENE_WELT, u32::MAX)).map_err(|e| format!("{e:?}"))?;
        }
        zug_auf(&mut s, Vec3::new(X, hebt, 0.0), 0.0, &[])?;
        let zeit = klappen(&mut s, true);
        let h = fussspitzen(&s, |q| hebt + boden(q));
        c.check(p(&s, TIEF).rampen_liegen() && h.iter().all(|h| h.abs() < 0.05) && zeit > 3.0 && zeit < 12.0, || format!("Rampen {was}: nach {zeit:.1} s {:.3} m und {:.3} m über dem Boden", h[0], h[1]));
        c.note(&format!("Rampen {was}: {zeit:.1} s, die Fußspitzen {:.0} und {:.0} mm über dem Boden", h[0] * 1000.0, h[1] * 1000.0));
        // ---- it stands while they are down
        let o = lage(&s, ZUG).pos;
        s.meldung = None;
        lauf(&mut s, 120, &gas(1.0));
        c.check((lage(&s, ZUG).pos - o).length() < 0.02 && text(&s).contains("Rampen"), || format!("mit den Rampen unten fährt er {:.2} m: „{}“", (lage(&s, ZUG).pos - o).length(), text(&s)));
        let zeit = klappen(&mut s, false);
        c.check(p(&s, TIEF).rampen_oben() && zeit < 12.0, || format!("Rampen {was}: nach {zeit:.1} s nicht oben"));
        lauf(&mut s, 180, &gas(1.0));
        c.check((lage(&s, ZUG).pos - o).length() > 3.0, || format!("mit den Rampen oben fährt er nur {:.2} m", (lage(&s, ZUG).pos - o).length()));
        // ---- not while it drives
        taste_t(&mut s);
        c.check(p(&s, TIEF).rampen_oben() && text(&s).contains("Stand"), || format!("in der Fahrt gehen die Rampen herunter: {}", text(&s)));
    }
    // ---- something stands there; a wall
    let mut s = hof(&[(Art::Leopard, -1.5, 0.0)])?;
    taste_t(&mut s);
    c.check(text(&s).contains("kein Platz"), || format!("die Rampen gehen auf den Leopard herunter: {}", text(&s)));
    let mut s = hof(&[])?;
    welt::kiste(&mut s.sim, Vec3::new(X - 5.0, 0.0, 19.0), Vec3::new(X + 5.0, 3.0, 19.6));
    taste_t(&mut s);
    c.check(text(&s).contains("kein Platz"), || format!("die Rampen gehen in die Mauer: {}", text(&s)));
    // ---- something stands on them
    let mut s = hof(&[(Art::Leopard, 5.0, 0.0)])?;
    klappen(&mut s, true);
    s.benutzen("panzer:2");
    lauf(&mut s, 20, &ruhe());
    let mut n = 0;
    while auf(&s, LAST).pos.z > 9.5 && n < 1200 {
        s.tick(&gas(0.6));
        n += 1;
    }
    lauf(&mut s, 60, &bremse());
    s.benutzen("panzer:0");
    lauf(&mut s, 10, &ruhe());
    taste_t(&mut s);
    c.check(p(&s, TIEF).rampen_liegen() && text(&s).contains("steht noch"), || format!("die Rampen klappen mit dem Leopard darauf: {} ({:.1})", text(&s), auf(&s, LAST).pos.z));
    Ok(())
}

fn verladen(c: &mut Ctx) -> Result<(), String> {
    for (art, dreh) in [(Art::Leopard, 0.0), (Art::Leopard, PI), (Art::Tiger, 0.0), (Art::LkwHx, 0.0), (Art::Jeep, 0.0)] {
        let n = art.name();
        // (turned about it backs up)
        let mut s = hof(&[(art, 7.0, dreh)])?;
        klappen(&mut s, true);
        let (zeit, steil) = if dreh == 0.0 {
            hinauf(&mut s, LAST)?
        } else {
            s.benutzen("panzer:2");
            lauf(&mut s, 20, &ruhe());
            let mut k = 0;
            while g(&s).faehrt_auf(&s.sim).is_some_and(|x| x.1 < -0.05) && k < 60 * 60 {
                s.tick(&gas(-1.0));
                k += 1;
            }
            lauf(&mut s, 60, &bremse());
            (k as f64 * DT, 0.0)
        };
        let a = auf(&s, LAST);
        let bett = p(&s, TIEF).bau.tiefbett.clone().ok_or("tiefbett")?;
        let m = a.transform_point(Vec3::new(0.0, 0.0, p(&s, LAST).bau.mitte.z));
        c.note(&format!("{n}{}: in {zeit:.0} s oben, bis {steil:.0}° steil, Mitte bei z {:.2}, {:.2} m neben der Achse, {:.0} mm über dem Deck", if dreh == 0.0 { "" } else { " rückwärts" }, m.z, m.x, (m.y - bett.hoehe) * 1000.0));
        c.check(m.x.abs() < 0.25 && (m.y - bett.hoehe).abs() < 0.12 && m.z > bett.von && m.z < 0.6 && steil < 22.0, || format!("{n}: er steht nicht richtig oben: {m:?}, {steil:.0} Grad"));
        // ---- tied down from his seat
        taste_b(&mut s);
        c.check(fest(&s, LAST), || format!("{n}: nicht verzurrt: {}", text(&s)));
        let o = auf(&s, LAST);
        lauf(&mut s, 120, &gas(1.0));
        c.check((auf(&s, LAST).pos - o.pos).length() < 1e-6, || format!("{n}: verzurrt fährt er {:.3} m", (auf(&s, LAST).pos - o.pos).length()));
        let ketten = p(&s, TIEF).tief.as_ref().map_or(0, |t| t.ketten.len());
        c.check(ketten == 4 && g(&s).zurrketten(&s.sim).iter().all(|k| (k.0 - k.1).length() > 0.25 && (k.0 - k.1).length() < 4.0), || format!("{n}: {ketten} Ketten, {:?}", g(&s).zurrketten(&s.sim).iter().map(|k| (k.0 - k.1).length()).collect::<Vec<_>>()));
        // ---- let go he drives off again
        taste_b(&mut s);
        c.check(!fest(&s, LAST) && text(&s).contains("gelöst"), || format!("{n}: nicht gelöst: {}", text(&s)));
        let mut k = 0;
        while auf(&s, LAST).pos.z < 16.0 && k < 60 * 60 {
            s.tick(&gas(if dreh == 0.0 { -1.0 } else { 1.0 }));
            k += 1;
        }
        lauf(&mut s, 120, &bremse());
        let l = lage(&s, LAST);
        c.check(l.pos.y.abs() < 0.1 && neigung(&l) < 2.0 && auf(&s, LAST).pos.z > 15.0, || format!("{n}: er kommt nicht herunter: {:?}, {:.0} Grad", l.pos, neigung(&l)));
    }
    // ---- two light ones behind each other
    let mut s = hof(&[(Art::Jeep, 5.0, 0.0), (Art::Jeep, 10.5, 0.0)])?;
    klappen(&mut s, true);
    s.benutzen("panzer:2");
    lauf(&mut s, 20, &ruhe());
    let mut k = 0;
    while auf(&s, LAST).pos.z > -2.4 && k < 60 * 60 {
        s.tick(&gas(1.0));
        k += 1;
    }
    lauf(&mut s, 60, &bremse());
    hinauf(&mut s, 3)?;
    taste_b(&mut s);
    let (a, b) = (auf(&s, 2).pos, auf(&s, 3).pos);
    c.check(fest(&s, 2) && fest(&s, 3), || format!("zwei Wölfe ({a:?}, {b:?}): {}", text(&s)));
    c.check((p(&s, TIEF).beladen - 2.0 * p(&s, 2).gewicht()).abs() < 1.0, || format!("zwei Wölfe wiegen {:.0} kg", p(&s, TIEF).beladen));
    Ok(())
}

fn reise(c: &mut Ctx) -> Result<(), String> {
    // ---- what the weight costs: the way to 30 km/h, to a stand
    let mut werte = Vec::new();
    for voll in [false, true] {
        let mut s = if voll { beladen(Art::Leopard)? } else { hof(&[])? };
        let a = voll.then(|| auf(&s, LAST));
        let mut n = 0;
        while tempo(&s, ZUG) < 30.0 / 3.6 && n < 60 * 90 {
            s.tick(&gas(1.0));
            n += 1;
        }
        let (von, mut f) = (lage(&s, ZUG).pos, Fahrt::default());
        beobachten(&mut s, 60 * 12, &mut f, |_, _| bremse());
        let weg = (lage(&s, ZUG).pos - von).length();
        werte.push((n as f64 * DT, weg));
        c.check(f.spalt < 0.03 && f.neigung.iter().all(|x| *x < 4.0) && tempo(&s, ZUG) < 0.1, || format!("Vollbremsung (beladen: {voll}): {f}, noch {:.2} m/s", tempo(&s, ZUG)));
        c.check(a.is_none_or(|a| (auf(&s, LAST).pos - a.pos).length() < 1e-6 && f.weg < 1e-3), || format!("die verzurrte Ladung rutscht: {f}"));
        c.note(&format!("{}: 30 km/h nach {:.0} s, Bremsweg {weg:.1} m, {f}", if voll { "mit Leopard" } else { "leer" }, n as f64 * DT));
    }
    c.check(werte[1].0 > 1.8 * werte[0].0 && werte[1].1 > 1.25 * werte[0].1, || format!("beladen ist er nicht träger: {werte:.1?}"));
    // ---- the load is a part of the trailer: its weight, its height, what the neck lays on the tractor; let go it is its own again
    let mut s = beladen(Art::Leopard)?;
    let traegt = |s: &Spiel| s.sim.mass(p(s, TIEF).koerper).map_or((0.0, 0.0, 0.0), |m| (m.mass, m.center.y, g(s).sattellast(&s.sim, TIEF)));
    let voll = traegt(&s);
    let last = p(&s, LAST).gewicht();
    taste_b(&mut s);
    lauf(&mut s, 30, &ruhe());
    let leer = traegt(&s);
    c.check((voll.0 - leer.0 - last).abs() < 1.0 && voll.1 > leer.1 + 0.5 && voll.2 > leer.2 * 0.8 && leer.2 > 50_000.0, || format!("der Tieflader mit dem Leopard {voll:.1?}, nach dem Lösen {leer:.1?}, der Leopard {last:.0} kg"));
    // ---- the top speed on a road, straight and calm
    let mut s = beladen(Art::Leopard)?;
    let mut f = Fahrt::default();
    lauf(&mut s, 60 * 50, &gas(1.0));
    beobachten(&mut s, 60 * 10, &mut f, |_, _| gas(1.0));
    let v = tempo(&s, ZUG);
    c.check(v > 9.0 && v < 25.0 && f.knick < 1.5 && f.neigung.iter().all(|x| *x < 2.5) && f.weg < 1e-3, || format!("Endgeschwindigkeit {:.0} km/h: {f}", v * 3.6));
    c.note(&format!("beladen auf der Ebene {:.0} km/h: {f}", v * 3.6));
    // ---- too fast into a bend: it goes wide, it does not fall over
    let mut f = Fahrt::default();
    beobachten(&mut s, 60 * 8, &mut f, |_, _| Eingabe { vor: 1.0, seite: 1.0, ..ruhe() });
    c.check(f.neigung.iter().all(|x| *x < 14.0) && f.spalt < 0.06 && f.weg < 1e-3, || format!("mit {:.0} km/h in die engste Kurve: {f}", v * 3.6));
    c.note(&format!("mit {:.0} km/h in die engste Kurve: {f}", v * 3.6));
    // ---- the tightest circle at a walk: both on their wheels, the last axles inside the tractor's circle
    let mut s = beladen(Art::Leopard)?;
    let langsam = |s: &Spiel| Eingabe { vor: if tempo(s, ZUG) < 2.5 { 0.5 } else { 0.0 }, seite: 1.0, ..ruhe() };
    let mut f = Fahrt::default();
    beobachten(&mut s, 60 * 30, &mut f, |s, _| langsam(s));
    let mut orte: [Vec<Vec3>; 2] = [Vec::new(), Vec::new()];
    beobachten(&mut s, 60 * 40, &mut f, |s, _| {
        orte[0].push(lage(s, ZUG).pos);
        orte[1].push(lage(s, TIEF).pos);
        langsam(s)
    });
    let radius = |v: &[Vec3]| {
        let (mut lo, mut hi) = (v[0], v[0]);
        for q in v {
            (lo, hi) = (Vec3::new(lo.x.min(q.x), 0.0, lo.z.min(q.z)), Vec3::new(hi.x.max(q.x), 0.0, hi.z.max(q.z)));
        }
        0.25 * (hi.x - lo.x + hi.z - lo.z)
    };
    let (a, b) = (radius(&orte[0]), radius(&orte[1]));
    let lenkt = p(&s, TIEF).lenk;
    c.note(&format!("engster Kreis beladen: Zugmaschine {a:.1} m, Tieflader {b:.1} m, seine Achsen lenken {:.0}°, {f}", lenkt / GRAD));
    c.check(b < a && b > 4.0 && a < 16.0 && f.neigung.iter().all(|x| *x < 5.0) && f.weg < 1e-3 && lenkt.abs() > 5.0 * GRAD, || format!("im Kreis: {a:.1} m, {b:.1} m, {f}"));
    // ---- a bend and straight again
    beobachten(&mut s, 60 * 25, &mut f, |_, _| gas(0.4));
    c.check(knick(&s).0 < 2.0, || format!("vorwärts wird er nicht wieder gerade: {:.1} Grad", knick(&s).0));
    // ---- up a hill of 12 in 100, a stand and a start on it
    let mut s = beladen(Art::Leopard)?;
    let rot = Quat::from_axis_angle(Vec3::X, atan2(0.12, 1.0));
    let fuss = Vec3::new(X, 0.0, lage(&s, ZUG).pos.z - 20.0);
    let platte = RigidBody::fixed(Shape::cuboid(Vec3::new(12.0, 0.5, 100.0)), Iso::new(fuss + rot.rotate(Vec3::new(0.0, -0.5, -100.0)), rot));
    s.sim.add(platte.with_layers(welt::EBENE_WELT, u32::MAX)).map_err(|e| format!("{e:?}"))?;
    let mut f = Fahrt::default();
    let mut n = 0;
    while lage(&s, TIEF).pos.y < 4.0 && n < 60 * 90 {
        beobachten(&mut s, 1, &mut f, |_, _| gas(1.0));
        n += 1;
    }
    let v = tempo(&s, ZUG);
    let h = lage(&s, TIEF).pos.y;
    beobachten(&mut s, 60 * 6, &mut f, |_, _| bremse());
    let steht = lage(&s, TIEF).pos;
    beobachten(&mut s, 60 * 6, &mut f, |_, _| ruhe());
    let rollt = (lage(&s, TIEF).pos - steht).length();
    beobachten(&mut s, 60 * 12, &mut f, |_, _| gas(1.0));
    let weiter = lage(&s, TIEF).pos.y - steht.y;
    c.note(&format!("12 % hinauf mit Leopard: {:.0} km/h, gehalten rollt er {rollt:.2} m, in 12 s weiter {weiter:.1} m hoch, {f}", v * 3.6));
    c.check(h >= 4.0 && v > 2.0 && rollt < 0.3 && weiter > 1.0 && f.spalt < 0.04 && f.weg < 1e-3, || format!("am Berg: {h:.1} m hoch, {v:.1} m/s, {rollt:.2} m zurück, {weiter:.1} m weiter, {f}"));
    // ---- sleepers across the way
    let mut s = beladen(Art::Leopard)?;
    let mut z = lage(&s, ZUG).pos.z - 20.0;
    for k in 0..25 {
        let x1 = if k % 3 == 2 { X + 0.1 } else { X + 4.0 };
        welt::kiste(&mut s.sim, Vec3::new(X - 4.0, -0.2, z - 0.3), Vec3::new(x1, 0.10, z + 0.3));
        z -= 6.0 + (k * 7 % 5) as f64;
    }
    let mut f = Fahrt::default();
    beobachten(&mut s, 60 * 35, &mut f, |s, _| gas(if tempo(s, ZUG) < 6.0 { 1.0 } else { 0.2 }));
    c.note(&format!("über Schwellen von 10 cm: {f}"));
    c.check(haengt(&s) && f.spalt < 0.06 && f.neigung.iter().all(|x| *x < 8.0) && f.weg < 1e-3, || format!("über Schwellen: {f}"));
    // ---- backwards: straight on for a while, then bent as far as it goes
    let mut s = hof(&[])?;
    let o = lage(&s, TIEF).pos;
    beobachten(&mut s, 60 * 8, &mut f, |s, _| {
        // (against the bend: as one steers a trailer back)
        let (a, b) = (lage(s, ZUG).rot.rotate(Vec3::Z), lage(s, TIEF).rot.rotate(-Vec3::Z));
        Eingabe { vor: -0.4, seite: (3.0 * a.cross(b).y).clamp(-1.0, 1.0), ..ruhe() }
    });
    c.check((lage(&s, TIEF).pos - o).length() > 8.0 && knick(&s).0 < 12.0, || format!("rückwärts: {:.1} m, Knick {:.0} Grad", (lage(&s, TIEF).pos - o).length(), knick(&s).0));
    let mut f = Fahrt::default();
    let soll = p(&s, TIEF).bau.gezogen.as_ref().map_or(0.0, |z| z.knick) / GRAD;
    beobachten(&mut s, 60 * 30, &mut f, |s, _| Eingabe { vor: if tempo(s, ZUG) < 2.0 { -0.5 } else { 0.0 }, seite: 0.6, ..ruhe() });
    c.note(&format!("rückwärts eingeschlagen, Anschlag {soll:.0}°: {f}"));
    c.check(f.knick > 40.0 && f.knick < soll + 4.0 && f.spalt < 0.12 && f.neigung.iter().all(|x| *x < 6.0), || format!("rückwärts eingeschlagen: {f}"));
    Ok(())
}

/// a game on the training area with nothing in it but the train, coupled, at `a` and looking towards `nach`, and what is to go on it: each `weit`
/// behind the ramps' feet, turned about by `dreh`; the player in the tractor
pub(crate) fn heide(gel: &Arc<game2_core::munster::Gelaende>, a: [f64; 2], nach: [f64; 2], last: &[(Art, f64, f64)]) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), gel.clone())?;
    let gier = atan2(a[0] - nach[0], a[1] - nach[1]);
    let r = Quat::from_axis_angle(Vec3::Y, gier);
    let am_boden = |z: f64| {
        let q = Vec3::new(a[0], 0.0, a[1]) + r.rotate(Vec3::new(0.0, 0.0, z));
        gel.ort(q.x, q.z) + Vec3::new(0.0, 0.15, 0.0)
    };
    let mitte = hinter(&Bauart::lesen(Art::SltMammut)?, &Bauart::lesen(Art::SltTieflader)?).ok_or("kein Sattel")?;
    let zug = [(Art::SltMammut, 0.0, 0.0), (Art::SltTieflader, -mitte.z, PI)];
    for (art, z, dreh) in zug.into_iter().chain(last.iter().map(|x| (x.0, -mitte.z + 9.9 + x.1, x.2))) {
        s.panzer_dazu(art, (am_boden(z), gier + dreh), (am_boden(z), gier + dreh));
    }
    mit(&mut s, |g, sim| g.aufsatteln(sim, ZUG, TIEF));
    lauf(&mut s, 180, &ruhe());
    s.benutzen("panzer:0");
    lauf(&mut s, 10, &ruhe());
    Ok(s)
}

/// over the heath along its sandy ways, up and down, a Leopard on it
fn gelaende(c: &mut Ctx) -> Result<(), String> {
    let gel = crate::app::munster_gelaende();
    let a = [-20.0, 240.0];
    let punkte = [[-60.0, 130.0], [-90.0, 60.0], [-60.0, -140.0], [-150.0, -330.0]];
    let mut s = heide(&gel, a, punkte[0], &[(Art::Leopard, 8.1, 0.0)])?;
    klappen(&mut s, true);
    c.check(p(&s, TIEF).rampen_liegen(), || format!("Heide: die Rampen liegen nicht: {}", text(&s)));
    hinauf(&mut s, LAST)?;
    taste_b(&mut s);
    if !c.check(fest(&s, LAST), || format!("Heide: nicht verzurrt: {}", text(&s))) {
        return Ok(());
    }
    s.benutzen("panzer:0");
    lauf(&mut s, 10, &ruhe());
    klappen(&mut s, false);
    let mut f = Fahrt::default();
    let (mut k, mut n, mut hoch, mut schief) = (0, 0, [f64::INFINITY, f64::NEG_INFINITY], 0.0f64);
    while k < punkte.len() && n < 60 * 200 {
        let l = lage(&s, ZUG);
        let d = l.rot.inverse_rotate(Vec3::new(punkte[k][0] - l.pos.x, 0.0, punkte[k][1] - l.pos.z));
        if sqrt(d.x * d.x + d.z * d.z) < 9.0 {
            k += 1;
            continue;
        }
        let (w, v) = (atan2(d.x, d.z), tempo(&s, ZUG));
        hoch = [hoch[0].min(l.pos.y), hoch[1].max(l.pos.y)];
        beobachten(&mut s, 1, &mut f, |_, _| Eingabe { vor: if v < 6.0 { 1.0 } else { 0.1 }, seite: (-2.5 * w).clamp(-1.0, 1.0), ..ruhe() });
        // (how much more it leans than the ground under its axles)
        let l = lage(&s, TIEF);
        let [a, b] = [4.0, -4.0].map(|z| { let q = l.transform_point(Vec3::new(0.0, 0.0, z)); gel.ort(q.x, q.z) });
        let [e, d] = [1.6, -1.6].map(|x| { let q = l.transform_point(Vec3::new(x, 0.0, 0.0)); gel.ort(q.x, q.z) });
        let normal = (a - b).cross(e - d).normalize_or_zero();
        schief = schief.max(atan2(normal.cross(l.rot.rotate(Vec3::Y)).length(), normal.dot(l.rot.rotate(Vec3::Y)).abs()) / GRAD);
        n += 1;
    }
    c.note(&format!("mit Leopard über die Heide: {:.0} s, {:.0} m Höhenunterschied, höchstens {schief:.1}° schiefer als der Boden, {f}", n as f64 * DT, hoch[1] - hoch[0]));
    c.check(k == punkte.len() && haengt(&s) && f.spalt < 0.08 && f.weg < 1e-3 && schief < 8.0, || format!("über die Heide: Punkt {k} von {}, {:.0} s, {f}", punkte.len(), n as f64 * DT));
    // ---- down again where it arrived
    lauf(&mut s, 60 * 6, &bremse());
    klappen(&mut s, true);
    if c.check(p(&s, TIEF).rampen_liegen(), || format!("am Ziel: die Rampen liegen nicht: {}", text(&s))) {
        s.benutzen("panzer:2");
        lauf(&mut s, 10, &ruhe());
        taste_b(&mut s);
        let mut n = 0;
        while auf(&s, LAST).pos.z < 16.0 && n < 60 * 40 {
            s.tick(&gas(-1.0));
            n += 1;
        }
        let q = lage(&s, LAST).pos;
        c.check(auf(&s, LAST).pos.z >= 16.0 && (q.y - gel.hoehe(q.x, q.z)).abs() < 0.4, || format!("am Ziel kommt der Leopard nicht herunter: {:?}", auf(&s, LAST).pos));
    }
    Ok(())
}

fn lose(c: &mut Ctx) -> Result<(), String> {
    let (mut wege, mut halt) = (Vec::new(), Vec::new());
    for zurrt in [true, false] {
        let mut s = beladen(Art::Leopard)?;
        if !zurrt {
            taste_b(&mut s);
            c.check(!fest(&s, LAST), || format!("nicht gelöst: {}", text(&s)));
        }
        // ---- off gently it stays there by its weight
        s.meldung = None;
        let a = auf(&s, LAST).pos;
        lauf(&mut s, 60 * 4, &gas(0.5));
        let warnt = text(&s).contains("nicht verzurrt");
        c.check(warnt != zurrt, || format!("verzurrt {zurrt}, die Warnung: „{}“", text(&s)));
        lauf(&mut s, 60 * 8, &gas(0.5));
        let sacht = (auf(&s, LAST).pos - a).length();
        c.check(sacht < 0.05, || format!("beim sachten Anfahren rutscht er {sacht:.2} m"));
        while tempo(&s, ZUG) < 8.0 {
            s.tick(&gas(1.0));
        }
        let b = auf(&s, LAST).pos;
        lauf(&mut s, 60 * 6, &bremse());
        halt.push((auf(&s, LAST).pos - b).length());
        // (and the bend)
        for _ in 0..3 {
            lauf(&mut s, 60 * 7, &gas(1.0));
            lauf(&mut s, 60 * 3, &Eingabe { vor: 1.0, seite: 1.0, ..ruhe() });
            lauf(&mut s, 60 * 5, &bremse());
        }
        wege.push((auf(&s, LAST).pos - b).length());
    }
c.note(&format!("Vollbremsung aus 29 km/h: verzurrt {:.4} m, lose {:.2} m auf dem Deck gerutscht; mit drei scharfen Kurven danach {:.4} m und {:.2} m", halt[0], halt[1], wege[0], wege[1]));
    c.check(wege[0] < 1e-6 && halt[1] > 0.3, || format!("verzurrt {:.4} m, lose {:.2} m und {:.2} m", wege[0], halt[1], wege[1]));
    Ok(())
}

fn nein(c: &mut Ctx) -> Result<(), String> {
    // ---- half on it
    let mut s = hof(&[(Art::Leopard, 6.0, 0.0)])?;
    klappen(&mut s, true);
    s.benutzen("panzer:2");
    lauf(&mut s, 20, &ruhe());
    let mut n = 0;
    while auf(&s, LAST).pos.z > 4.0 && n < 60 * 40 {
        s.tick(&gas(1.0));
        n += 1;
    }
    lauf(&mut s, 60, &bremse());
    taste_b(&mut s);
    c.check(!fest(&s, LAST) && text(&s).contains("nicht ganz"), || format!("halb auf dem Deck verzurrt: {} (z {:.1})", text(&s), auf(&s, LAST).pos.z));
    // ---- a Leopard that is made too heavy, too wide, too long: the hint before the ramps, no chains; two that are too heavy together
    for (was, wort, aendern, wie) in [
        ("zu schwer", "Nicht verzurrt: zu schwer", (|b: &mut Bauart| b.w.masse = 74_000.0) as fn(&mut Bauart), (|n: &Nein| matches!(n, Nein::Schwer(..))) as fn(&Nein) -> bool),
        ("zu breit", "Nicht verzurrt: zu breit", |b| b.halb.x = 2.2, |n| matches!(n, Nein::Breit(..))),
        ("zu lang", "Nicht verzurrt: zu lang", |b| b.halb.z = 4.9, |n| matches!(n, Nein::Lang(..))),
    ] {
        let mut s = hof(&[(Art::Leopard, 6.0, 0.0)])?;
        klappen(&mut s, true);
        s.benutzen("panzer:2");
        lauf(&mut s, 20, &ruhe());
        let mut b = (*p(&s, LAST).bau).clone();
        aendern(&mut b);
        mit(&mut s, |g, _| g.panzer[LAST].bau = Arc::new(b));
        let grund = g(&s).faehrt_auf(&s.sim).and_then(|x| x.3);
        c.check(grund.as_ref().is_some_and(wie), || format!("{was}: der Hinweis vor den Rampen: {grund:?}"));
        // (put there by a crane)
        let (l, k, m) = (lage(&s, TIEF), p(&s, LAST).koerper, p(&s, LAST).bau.mitte);
        let auf_deck = l.mul(&Iso::new(Vec3::new(0.0, 1.26, 0.0), Quat::from_axis_angle(Vec3::Y, PI)));
        s.sim.set_iso(k, Iso::new(auf_deck.transform_point(m), auf_deck.rot));
        s.sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
        lauf(&mut s, 60, &bremse());
        taste_b(&mut s);
        c.check(!fest(&s, LAST) && text(&s).contains(wort), || format!("{was}: {} ({:?})", text(&s), auf(&s, LAST).pos));
    }
    // ---- two that are too heavy together: one of them is tied down, the other one not
    let mut s = hof(&[(Art::Jeep, 6.0, 0.0), (Art::Jeep, 14.0, 0.0)])?;
    let l = lage(&s, TIEF);
    for (i, z) in [(LAST, -2.4), (LAST + 1, 2.4)] {
        let mut b = (*p(&s, i).bau).clone();
        b.w.masse = 40_000.0;
        let (k, m) = (p(&s, i).koerper, b.mitte);
        mit(&mut s, |g, _| g.panzer[i].bau = Arc::new(b));
        let o = l.mul(&Iso::at(Vec3::new(0.0, 1.35, z)));
        s.sim.set_iso(k, Iso::new(o.transform_point(m), o.rot));
        s.sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
    }
    lauf(&mut s, 120, &ruhe());
    taste_b(&mut s);
    c.check(fest(&s, LAST) != fest(&s, LAST + 1) && text(&s).contains("zusammen zu schwer"), || format!("zweimal 40 t: verzurrt {} und {}: {}", fest(&s, LAST), fest(&s, LAST + 1), text(&s)));
    // ---- what the crane puts there (upright, standing still) is tied down as well, by somebody on foot
    let mut s = hof(&[(Art::Jeep, 6.0, 0.0)])?;
    let (l, k, m) = (lage(&s, TIEF), p(&s, LAST).koerper, p(&s, LAST).bau.mitte);
    let auf_deck = l.mul(&Iso::new(Vec3::new(0.1, 1.5, 0.5), Quat::from_axis_angle(Vec3::Y, 0.2)));
    s.sim.set_iso(k, Iso::new(auf_deck.transform_point(m), auf_deck.rot));
    s.sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
    lauf(&mut s, 120, &ruhe());
    s.tick(&Eingabe { benutzen: true, ..ruhe() });
    lauf(&mut s, 30, &ruhe());
    hinstellen(&mut s, l.transform_point(Vec3::new(2.6, 0.1, 0.5)));
    lauf(&mut s, 10, &ruhe());
    // (not while it is still on the crane's hook)
    mit(&mut s, |g, _| g.panzer[LAST].am_haken = true);
    taste_b(&mut s);
    c.check(!fest(&s, LAST) && text(&s).contains("am Haken"), || format!("am Haken des Krans verzurrt: {}", text(&s)));
    mit(&mut s, |g, _| g.panzer[LAST].am_haken = false);
    taste_b(&mut s);
    c.check(fest(&s, LAST), || format!("zu Fuß nicht verzurrt: {} {:?} {:?}", text(&s), s.modus, auf(&s, LAST).pos));
    taste_t(&mut s);
    lauf(&mut s, 60 * 8, &ruhe());
    c.check(p(&s, TIEF).rampen_liegen(), || format!("zu Fuß gehen die Rampen nicht herunter: {}", text(&s)));
    Ok(())
}

/// the player on foot at `ort`
pub(crate) fn zu_fuss(s: &mut Spiel, ort: Vec3) {
    s.tick(&Eingabe { benutzen: true, ..ruhe() });
    lauf(s, 30, &ruhe());
    hinstellen(s, ort);
    lauf(s, 10, &ruhe());
}

pub(crate) fn hinstellen(s: &mut Spiel, ort: Vec3) {
    s.figur = physics::CharacterState::new(ort);
}

fn kran(c: &mut Ctx) -> Result<(), String> {
    use crate::t_kran::{absetzen, aufbauen, aufnehmen, hin, stand};
    let mut s = hof(&[(Art::Jeep, 9.0, 0.0)])?;
    // (beside the deck: what it takes stands on its other side)
    let deck = lage(&s, TIEF).transform_point(Vec3::new(0.0, 1.22, 0.0));
    let (k, wolf) = (LAST + 1, LAST + 2);
    for (art, x) in [(Art::Kranwagen, 9.0), (Art::Jeep, 17.0)] {
        let o = (Vec3::new(deck.x + x, 0.02, deck.z), 0.0);
        s.panzer_dazu(art, o, o);
    }
    lauf(&mut s, 60, &ruhe());
    s.benutzen(&format!("panzer:{k}"));
    lauf(&mut s, 60, &ruhe());
    aufbauen(&mut s);
    let von = lage(&s, wolf).pos;
    aufnehmen(&mut s, von, 58.0, 4.5)?;
    if !hin(&mut s, deck, 58.0) {
        return Err(format!("der Wolf kommt nicht über den Tieflader: {:?} „{}“", stand(&s), text(&s)));
    }
    lauf(&mut s, 60 * 5, &ruhe());
    let mut n = 0;
    while stand(&s).last.is_some_and(|l| l.1) && n < 60 * 90 {
        s.tick(&Eingabe { sinken: true, ..ruhe() });
        n += 1;
    }
    lauf(&mut s, 60 * 2, &Eingabe { sinken: true, ..ruhe() });
    lauf(&mut s, 60, &ruhe());
    let m = mit(&mut s, |g, sim| g.festzurren(sim, TIEF)).flatten();
    c.check(m.is_some_and(|m| m.contains("am Haken")) && !fest(&s, wolf) && stand(&s).last.is_some(), || format!("er steht noch am Haken: {m:?}, verzurrt {}", fest(&s, wolf)));
    absetzen(&mut s)?;
    lauf(&mut s, 60, &ruhe());
    let m = mit(&mut s, |g, sim| g.festzurren(sim, TIEF)).flatten();
    c.check(m.is_some_and(|m| m.starts_with("Verzurrt")) && fest(&s, wolf), || format!("vom Haken: {m:?}, {:?}", auf(&s, wolf)));
    // (tied down it is nothing for the hook)
    c.check(stand(&s).greift.is_none_or(|g| !g.passt || g.name != p(&s, wolf).bau.art.name()), || String::from("der Kran hebt, was verzurrt ist"));
    c.note(&format!("der Wolf vom Kran auf das Deck, {:.2} m neben der Achse", auf(&s, wolf).pos.x));
    Ok(())
}

fn winde(c: &mut Ctx) -> Result<(), String> {
    for (art, ende, quer, dreh) in [(Art::Leopard, Some(Ende::Ausgebrannt), 0.0, 0.0), (Art::Leopard, Some(Ende::Beschaedigt), 0.5, 0.05), (Art::Tiger, Some(Ende::Beschaedigt), -0.4, PI), (Art::Jeep, None, 0.3, -0.08)] {
        let n = format!("{} ({ende:?})", art.name());
        let mut s = hof(&[(art, 8.0, dreh)])?;
        if let Some(e) = ende {
            mit(&mut s, |g, sim| g.beenden(sim, LAST, e, false));
        }
        let (k, i) = (p(&s, LAST).koerper, s.sim.iso(p(&s, LAST).koerper).ok_or("iso")?);
        s.sim.set_iso(k, Iso::new(i.pos + Vec3::new(quer, 0.0, 0.0), i.rot));
        lauf(&mut s, 60 * 6, &ruhe());
        // ---- the ramps still up: the rope goes on, the winches do not turn
        let vorn = lage(&s, LAST).transform_point(Vec3::new(1.2, 0.1, p(&s, LAST).bau.mitte.z + if dreh > 1.0 { -1.0 } else { 1.0 } * (p(&s, LAST).bau.halb.z + 0.7)));
        zu_fuss(&mut s, vorn);
        taste_v(&mut s);
        if !c.check(g(&s).winde.is_some(), || format!("{n}: kein Seil: {}", text(&s))) {
            continue;
        }
        c.check(g(&s).windenseile(&s.sim).len() == 4, || format!("{n}: {} Seile", g(&s).windenseile(&s.sim).len()));
        taste_v(&mut s);
        c.check(text(&s).contains("Rampen") && g(&s).winde.is_some_and(|w| w.laeuft == 0.0), || format!("{n}: die Winden ziehen auf die geschlossenen Rampen: {}", text(&s)));
        mit(&mut s, |g, sim| { let w = g.winde.take(); let _ = g.rampen(sim, TIEF); g.winde = w; });
        lauf(&mut s, 60 * 8, &ruhe());
        let o = lage(&s, LAST).pos;
        taste_v(&mut s);
        let mut zeit = 0;
        let (mut steil, mut schnell) = (0.0f64, 0.0f64);
        while g(&s).winde.is_some_and(|w| w.laeuft != 0.0) && zeit < 60 * 120 {
            s.tick(&ruhe());
            steil = steil.max(neigung(&lage(&s, LAST)));
            schnell = schnell.max(tempo(&s, LAST));
            zeit += 1;
        }
        let a = auf(&s, LAST).transform_point(Vec3::new(0.0, 0.0, p(&s, LAST).bau.mitte.z));
        c.note(&format!("{n}: in {:.0} s mit höchstens {schnell:.2} m/s hinauf, {:.1} m weit, bis {steil:.0}° steil, oben z {:.2}, {:.2} m neben der Achse: „{}“", zeit as f64 * DT, (lage(&s, LAST).pos - o).length(), a.z, a.x, text(&s)));
        c.check(text(&s).contains("steht oben") && a.x.abs() < 0.3 && a.z < 0.2, || format!("{n}: nicht oben: {a:?}, {}", text(&s)));
        // ---- tied down it is fast, the rope is off
        let daneben = lage(&s, TIEF).transform_point(Vec3::new(2.8, 0.1, 0.0));
        hinstellen(&mut s, daneben);
        lauf(&mut s, 60, &ruhe());
        taste_b(&mut s);
        c.check(fest(&s, LAST) && g(&s).winde.is_none(), || format!("{n}: nicht verzurrt: {}", text(&s)));
        // ---- and down again: let go, the rope on, the winches let it down
        if ende == Some(Ende::Ausgebrannt) {
            taste_b(&mut s);
            let hinten = lage(&s, LAST).transform_point(Vec3::new(1.9, -1.2, p(&s, LAST).bau.mitte.z + p(&s, LAST).bau.halb.z - 0.3));
            hinstellen(&mut s, hinten + Vec3::new(0.0, 0.1, 0.0));
            lauf(&mut s, 30, &ruhe());
            taste_v(&mut s);
            taste_v(&mut s);
            let w = g(&s).winde;
            c.check(w.is_some_and(|w| w.laeuft < 0.0), || format!("{n}: sie lassen es nicht herunter: {} {w:?}", text(&s)));
            let mut zeit = 0;
            while g(&s).winde.is_some() && zeit < 60 * 120 {
                s.tick(&ruhe());
                zeit += 1;
            }
            c.check(auf(&s, LAST).pos.z > 12.0 && lage(&s, LAST).pos.y < 0.3, || format!("{n}: nicht unten: {:?}, {}", auf(&s, LAST).pos, text(&s)));
        }
    }
    // ---- too far off, too much askew, beside it; the tractor gone
    for (weit, quer, dreh, wort) in [(40.0, 0.0, 0.0, "zu kurz"), (6.0, 0.0, 0.9, "schräg"), (6.0, 6.5, 0.0, "schräg")] {
        let mut s = hof(&[(Art::Jeep, weit, dreh)])?;
        let (k, i) = (p(&s, LAST).koerper, s.sim.iso(p(&s, LAST).koerper).ok_or("iso")?);
        s.sim.set_iso(k, Iso::new(i.pos + Vec3::new(quer, 0.0, 0.0), i.rot));
        lauf(&mut s, 30, &ruhe());
        let vorn = lage(&s, LAST).transform_point(Vec3::new(0.0, 0.1, p(&s, LAST).bau.mitte.z + p(&s, LAST).bau.halb.z + 0.8));
        zu_fuss(&mut s, vorn);
        taste_v(&mut s);
        c.check(g(&s).winde.is_none() && text(&s).contains(wort), || format!("{weit} m weit, {quer} m daneben, {dreh:.1} schräg: „{}“", text(&s)));
    }
    Ok(())
}

fn schaden(c: &mut Ctx) -> Result<(), String> {
    // ---- the tractor lost: the trailer stands with its load
    for ende in [Ende::Beschaedigt, Ende::Ausgebrannt] {
        let mut s = beladen(Art::Leopard)?;
        let a = auf(&s, LAST).pos;
        lauf(&mut s, 60 * 6, &gas(1.0));
        mit(&mut s, |g, sim| g.beenden(sim, ZUG, ende, false));
        lauf(&mut s, 60 * 15, &ruhe());
        c.check(!haengt(&s) && fest(&s, LAST) && (auf(&s, LAST).pos - a).length() < 1e-6 && tempo(&s, TIEF) < 0.05 && neigung(&lage(&s, TIEF)) < 4.0, || format!("Zugmaschine {ende:?}: {:.2} m/s, {:.1} Grad", tempo(&s, TIEF), neigung(&lage(&s, TIEF))));
        // ---- the trailer lost: its load is free and stands on it
        let mut s = beladen(Art::Leopard)?;
        mit(&mut s, |g, sim| g.beenden(sim, TIEF, ende, false));
        lauf(&mut s, 60 * 10, &ruhe());
        let l = lage(&s, LAST);
        c.check(!fest(&s, LAST) && neigung(&l) < 8.0 && l.pos.y > 0.7 && l.pos.y < 1.5 && tempo(&s, LAST) < 0.1, || format!("Tieflader {ende:?}: der Leopard {:?}, {:.1} Grad, {:.2} m/s", l.pos.y, neigung(&l), tempo(&s, LAST)));
    }
    // ---- the load burns out on it: it stays tied down
    let mut s = beladen(Art::Leopard)?;
    mit(&mut s, |g, sim| g.beenden(sim, LAST, Ende::Ausgebrannt, false));
    lauf(&mut s, 60 * 6, &gas(1.0));
    c.check(fest(&s, LAST) && haengt(&s) && tempo(&s, ZUG) > 1.0, || format!("mit dem brennenden Leopard: {:.1} m/s", tempo(&s, ZUG)));
    // ---- the fight: the player's train stays together; the reset puts all up again, the train coupled
    let mut s = beladen(Art::Leopard)?;
    let o = lage(&s, TIEF).pos;
    s.tick(&Eingabe { gefecht: true, ..ruhe() });
    lauf(&mut s, 60, &ruhe());
    c.check(haengt(&s) && fest(&s, LAST) && (lage(&s, TIEF).pos - o).length() < 0.3, || String::from("das Gefecht nimmt dem Spieler die Ladung weg"));
    s.tick(&Eingabe { zuruecksetzen: true, ..ruhe() });
    lauf(&mut s, 200, &ruhe());
    c.check(haengt(&s) && !fest(&s, LAST) && s.sim.joints().count() == 1 && auf(&s, LAST).pos.z > 9.0, || format!("nach dem Aufstellen: hängt {}, fest {}, der Leopard bei {:?}", haengt(&s), fest(&s, LAST), auf(&s, LAST).pos));
    // ---- a blow against the load is one against the trailer: the train rocks, the chains hold
    let mut s = beladen(Art::Leopard)?;
    let a = auf(&s, LAST).pos;
    lauf(&mut s, 60, &gas(0.3));
    let (k, m) = (p(&s, LAST).koerper, s.sim.state(p(&s, LAST).koerper).map_or(Vec3::ZERO, |x| x.center));
    s.sim.apply_impulse(k, Vec3::new(120_000.0, 0.0, 0.0), m + Vec3::new(0.0, 1.0, 0.0));
    lauf(&mut s, 1, &ruhe());
    // (120 kNs against some 100 t in all: a good metre a second to the side, on both of them alike, the tyres hold it soon after)
    let ort = s.sim.state(k).map_or(m, |x| x.center);
    let quer = |k: usize| s.sim.velocity_at(p(&s, k).koerper, ort).map_or(0.0, |v| v.x);
    let (v, l) = (quer(TIEF), quer(LAST));
    c.check(v > 0.6 && v < 3.0 && (v - l).abs() < 0.05, || format!("nach dem Schlag gegen die Ladung: der Tieflader {v:.2} m/s zur Seite, die Ladung {l:.2}"));
    let mut f = Fahrt::default();
    beobachten(&mut s, 60 * 3, &mut f, |_, _| ruhe());
    c.check(f.neigung[1] > 0.3 && f.neigung[1] < 10.0 && (auf(&s, LAST).pos - a).length() < 1e-6, || format!("ein Schlag gegen die Ladung: {f}"));
    Ok(())
}

/// the trailer put down on its legs, loaded, tied down or not: it neither tips nor creeps nor rocks
fn stellt_ab(c: &mut Ctx) -> Result<(), String> {
    for zurrt in [true, false] {
        let mut s = beladen(Art::Leopard)?;
        if !zurrt {
            taste_b(&mut s);
        }
        taste_v(&mut s);
        lauf(&mut s, 60 * 8, &gas(0.3));
        let (a, r) = (lage(&s, TIEF), auf(&s, LAST));
        let mut f = 0.0f64;
        for _ in 0..60 * 5 {
            s.tick(&ruhe());
            f = f.max((lage(&s, TIEF).pos - a.pos).length());
        }
        c.check(!haengt(&s) && f < 0.001 && neigung(&a) < 1.5 && (auf(&s, LAST).pos - r.pos).length() < 0.001, || format!("abgestellt mit Leopard (verzurrt {zurrt}): {f:.4} m, {:.1} Grad, der Leopard {:.4} m", neigung(&a), (auf(&s, LAST).pos - r.pos).length()));
        c.check((lage(&s, ZUG).pos - a.pos).length() > 13.0, || String::from("die Zugmaschine kommt nicht weg"));
    }
    Ok(())
}

fn gleich(c: &mut Ctx) -> Result<(), String> {
    let mut werte = Vec::new();
    for _ in 0..2 {
        let mut s = beladen(Art::Tiger)?;
        lauf(&mut s, 60 * 10, &gas(1.0));
        lauf(&mut s, 60 * 5, &Eingabe { vor: 0.5, seite: -0.7, ..ruhe() });
        lauf(&mut s, 60 * 2, &bremse());
        werte.push([ZUG, TIEF, LAST].map(|k| { let l = lage(&s, k); [l.pos.x, l.pos.y, l.pos.z, l.rot.x, l.rot.y, l.rot.z].map(f64::to_bits) }));
    }
    c.check(werte[0] == werte[1], || String::from("zwei Läufe, zwei Ergebnisse"));
    // (FNV-1a over all of it: the same on every target)
    let summe = werte[0].iter().flatten().fold(0xcbf2_9ce4_8422_2325_u64, |h, x| (h ^ x).wrapping_mul(0x0100_0000_01b3));
    c.note(&format!("nach 17 s mit dem Tiger: {summe:#018x}"));
    Ok(())
}
