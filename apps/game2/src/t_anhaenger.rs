// t_anhaenger -- (Munster) game2 --test anhaenger: what a lorry pulls (game2_core/anhaenger.rs), without a window, driven by the game's own input
//
//   daten       a trailer's file says what the game needs; its eye is as high as the hooks it goes on
//   steht       alone on its wheels and its legs it is level and stays where it is, on a slope too
//   ankuppeln   the hint from far, then from near; the key takes the eye over without a jump, from the seat and on foot; what does not go says so
//   fahren      behind the lorry to its top speed, straight and calm; the lorry is slower for it; a hard stop
//   kurve       round the tightest circle it cuts the corner and stays on its wheels
//   rueckwaerts backwards it jackknifes as far as the two bend and no farther
//   holper      over sleepers at speed; gelaende: over the heath, through the ford: on the hook all the time, never a jump
//   verloren    the lorry burns out, the gun is wrecked, all are put up again: nothing hangs on what is gone
//   stellung    one key: its legs apart, the barrel ahead, and back; only so it fires, only so it is pulled
//   feuern      the map, its swing, the crew turns the whole of it, a shell flies; a slow reload, the lorry brings more
//   am_hang     on a slope it still fires, whichever way it leans
//   schaden     hit and blasted as the others are; its crew is far away at the end
//   leute       its crew walks, steps aside, runs from a blast, climbs onto the lorry
//   gleich      two runs, the same numbers; what a tick costs

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::anhaenger::{Kuppel, Stellung};
use game2_core::bauart::{Art, Bauart};
use game2_core::gefecht::{Gefecht, Was};
use game2_core::munster::FURT;
use game2_core::panzer::{Ende, Panzer, Platz};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use game2_core::welt;
use physics::math::{atan2, sqrt};
use physics::{Iso, Quat, RigidBody, Shape, Vec3};

use crate::t_panzer::{ebene, lauf, neigung, GRAD, X};
use crate::Ctx;

const PI: f64 = core::f64::consts::PI;

pub fn run(c: &mut Ctx) {
    let mut alle = || -> Result<(), String> {
        daten(c)?;
        steht(c)?;
        ankuppeln(c)?;
        fahren(c)?;
        kurve(c)?;
        rueckwaerts(c)?;
        holper(c)?;
        gelaende(c)?;
        verloren(c)?;
        stellung(c)?;
        feuern(c)?;
        dreibein(c)?;
        am_hang(c)?;
        schaden(c)?;
        leute(c)?;
        gleich(c)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

// ---- what the tests look at

fn g(s: &Spiel) -> &Gefecht {
    s.gefecht.as_ref().unwrap_or_else(|| unreachable!())
}

fn p(s: &Spiel, k: usize) -> &Panzer {
    &g(s).panzer[k]
}

fn lage(s: &Spiel, k: usize) -> Iso {
    p(s, k).lage(&s.sim)
}

/// how far the eye is from the hook
fn spalt(s: &Spiel) -> f64 {
    match (g(s).haken_ort(&s.sim, 0), g(s).oese_ort(&s.sim, 1)) {
        (Some(a), Some(b)) => (a.0 - b.0).length(),
        _ => f64::NAN,
    }
}

/// how far the two are bent against each other (degrees)
fn knick(s: &Spiel) -> f64 {
    match (g(s).haken_ort(&s.sim, 0), g(s).oese_ort(&s.sim, 1)) {
        (Some(a), Some(b)) => atan2(a.1.cross(b.1).length(), a.1.dot(b.1)) / GRAD,
        _ => f64::NAN,
    }
}

fn haengt(s: &Spiel) -> bool {
    p(s, 1).zug.as_ref().is_some_and(|z| z.haengt())
}

/// its speed over the ground
fn tempo(s: &Spiel, k: usize) -> f64 {
    s.sim.velocity(p(s, k).koerper).map_or(0.0, |v| sqrt(v.0.x * v.0.x + v.0.z * v.0.z))
}

fn text(s: &Spiel) -> String {
    s.meldung.as_ref().map(|m| m.text.clone()).unwrap_or_default()
}

/// the lorry (0) with the gun (1) behind it, its eye `weit` metres behind the hook and `quer` beside it; the player in the lorry
fn hof(weit: f64, quer: f64) -> Result<Spiel, String> {
    let mut s = ebene()?;
    let bau = Bauart::lesen(Art::LkwHx)?;
    let z = Bauart::lesen(Art::Feldhaubitze)?;
    let (h, e) = (bau.haken.ok_or("der Lkw hat keinen Haken")?, z.gezogen.as_ref().ok_or("die Feldhaubitze wird nicht gezogen")?.oese);
    let o = Vec3::new(X, 0.0, 0.0);
    let (a, b) = ((o, 0.0), (o + Vec3::new(quer, 0.0, -h.z + weit - e.z), PI));
    s.panzer_dazu(Art::LkwHx, a, a);
    s.panzer_dazu(Art::Feldhaubitze, b, b);
    lauf(&mut s, 120, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 10, &Eingabe::default());
    Ok(s)
}

fn taste_v(s: &mut Spiel) {
    s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
}

/// the two on the plain, hooked on
fn gespann() -> Result<Spiel, String> {
    let mut s = hof(0.5, 0.1)?;
    taste_v(&mut s);
    lauf(&mut s, 120, &Eingabe::default());
    if haengt(&s) { Ok(s) } else { Err(format!("das Gespann hängt nicht: {}, {:.2} m", text(&s), spalt(&s))) }
}

/// what a run showed: how far the eye came off the hook (m), the hardest push in a tick (m/s²), how far the gun leant, how far the two bent
/// (degrees), the largest step in a tick that its speed does not explain (m; the crew lifts the eye over with at most 2.3 cm)
#[derive(Clone, Copy, Debug, Default)]
struct Ruhe {
    spalt: f64,
    stoss: f64,
    neigung: f64,
    knick: f64,
    sprung: f64,
}

impl core::fmt::Display for Ruhe {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "Spalt {:.3} m, Stoß {:.0} m/s², Neigung {:.1}°, Knick {:.1}°, Sprung {:.4} m", self.spalt, self.stoss, self.neigung, self.knick, self.sprung)
    }
}

fn beobachten(s: &mut Spiel, n: u32, r: &mut Ruhe, mut e: impl FnMut(&Spiel, u32) -> Eingabe) {
    let tempo = |s: &Spiel| s.sim.velocity(p(s, 1).koerper).map_or(Vec3::ZERO, |v| v.0);
    // (of the body's middle: the model's origin turns about it)
    let mitte = |s: &Spiel| s.sim.state(p(s, 1).koerper).map_or(Vec3::ZERO, |x| x.center);
    let (mut v, mut o) = (tempo(s), mitte(s));
    for k in 0..n {
        let ein = e(s, k);
        s.tick(&ein);
        let (w, q) = (tempo(s), mitte(s));
        r.stoss = r.stoss.max((w - v).length() / DT);
        r.sprung = r.sprung.max((q - o - w * DT).length());
        (v, o) = (w, q);
        if haengt(s) {
            r.spalt = r.spalt.max(spalt(s));
            r.knick = r.knick.max(knick(s));
        }
        r.neigung = r.neigung.max(neigung(&lage(s, 1)));
    }
}

// ---- the tests

fn daten(c: &mut Ctx) -> Result<(), String> {
    for b in Bauart::alle()?.iter().filter(|b| b.gezogen.is_some() && !b.antriebslos()) {
        let n = b.art.name();
        let z = b.gezogen.as_ref().ok_or("gezogen")?;
        c.check(z.knick > 30.0 * GRAD && z.knick < 90.0 * GRAD && (z.last > 0.0 || z.tragbar() || z.glied) && z.last < 0.3, || format!("{n}: Knick {:.0} Grad, Stützlast {:.2}", z.knick / GRAD, z.last));
        // (the rear one of two cars: its eye is ahead, it has no crew)
        if z.glied {
            c.check(z.oese.z > 1.0 && z.stehen.is_empty() && b.w.waffen.is_empty(), || format!("{n}: die Öse bei {:?}", z.oese));
            continue;
        }
        // (what men carry: one behind it is enough, a missile on its tripod turns all round)
        if z.tragbar() {
            c.check(!z.stehen.is_empty() && b.w.masse < 1000.0 && b.w.waffen.iter().all(|w| w.vorrat > 0), || format!("{n}: {} Mann, {:.0} kg", z.stehen.len(), b.w.masse));
            continue;
        }
        c.check(z.oese.z < -2.0 && (b.lastanhaenger() && z.stehen.is_empty() || z.stehen.len() >= 3 && z.stehen.len() <= 6), || format!("{n}: die Öse bei {:?}, {} Mann", z.oese, z.stehen.len()));
        c.check(b.lastanhaenger() || (b.w.schwenk < PI || b.w.radar) && b.w.waffen.iter().all(|w| w.vorrat > 0), || format!("{n}: Schwenkbereich und Vorrat"));
    }
    let ziehen: Vec<Arc<Bauart>> = Bauart::alle()?.into_iter().filter(|b| b.haken.is_some()).collect();
    c.check(!ziehen.is_empty(), || String::from("niemand hat einen Haken"));
    for b in &ziehen {
        let h = b.haken.ok_or("haken")?;
        // (a saddle lies on the frame between the last axles: t_tieflader.rs)
        if b.sattel {
            continue;
        }
        // (a small car's hangs lower than a lorry's: 0.55 m at the VBL)
        c.check(h.y > 0.5 && h.y < 1.2 && h.z < b.mitte.z - b.halb.z + 0.4, || format!("{}: der Haken bei {h:?}", b.art.name()));
    }
    Ok(())
}

fn steht(c: &mut Ctx) -> Result<(), String> {
    for (grad, gier) in [(0.0, 0.0), (8.0, 0.0), (8.0, 0.5 * PI), (8.0, PI)] {
        let mut s = ebene()?;
        let y = if grad > 0.0 { 6.0 } else { 0.0 };
        if grad > 0.0 {
            // (a plate that leans, the gun on its middle)
            let rot = Quat::from_axis_angle(Vec3::X, grad * GRAD);
            let platte = RigidBody::fixed(Shape::cuboid(Vec3::new(30.0, 0.5, 30.0)), Iso::new(Vec3::new(X, y, 0.0) - rot.rotate(Vec3::new(0.0, 0.5, 0.0)), rot));
            s.sim.add(platte.with_layers(welt::EBENE_WELT, u32::MAX)).map_err(|e| format!("{e:?}"))?;
        }
        let o = (Vec3::new(X, y + 0.3, 0.0), gier);
        s.panzer_dazu(Art::Feldhaubitze, o, o);
        let l = |s: &Spiel| p(s, 0).lage(&s.sim);
        lauf(&mut s, 240, &Eingabe::default());
        let a = l(&s);
        lauf(&mut s, 60 * 10, &Eingabe::default());
        let b = l(&s);
        let steil = neigung(&b);
        c.check((b.pos - a.pos).length() < 0.005, || format!("{grad} Grad, {gier:.1}: sie kriecht {:.3} m in 10 s", (b.pos - a.pos).length()));
        c.check((steil - grad).abs() < 1.5 && p(&s, 0).ketten.iter().all(|k| k.rollen[0].traegt), || format!("{grad} Grad, {gier:.1}: sie steht {steil:.1} Grad schief"));
        c.check(grad > 0.0 || b.pos.y.abs() < 0.04, || format!("sie steht {:.3} m über dem Boden", b.pos.y));
    }
    Ok(())
}

fn ankuppeln(c: &mut Ctx) -> Result<(), String> {
    // ---- too far: the distance is told, the key says what to do
    let mut s = hof(5.0, 0.0)?;
    let h = g(&s).kuppelhinweis(&s.sim, None);
    c.check(matches!(h, Some(Kuppel::Fern(d)) if (d - 5.0).abs() < 0.3), || format!("5 m davor: {h:?}"));
    taste_v(&mut s);
    c.check(g(&s).gespann(0).is_none() && text(&s).contains("rückwärts"), || format!("aus 5 m angehängt: {}", text(&s)));
    // ---- backwards to it, the key from the seat
    let mut n = 0;
    while !matches!(g(&s).kuppelhinweis(&s.sim, None), Some(Kuppel::Anhaengen)) && n < 60 * 20 {
        let (weit, v) = (spalt(&s), tempo(&s, 0));
        s.tick(&Eingabe { vor: if weit > 1.0 && v < 0.9 { -0.4 } else { 0.0 }, bremse: weit <= 1.0, ..Eingabe::default() });
        n += 1;
    }
    let weit = spalt(&s);
    c.check(weit < 1.5, || format!("nach {n} Takten rückwärts: {weit:.2} m, {:?}", g(&s).kuppelhinweis(&s.sim, None)));
    taste_v(&mut s);
    let mut r = Ruhe::default();
    beobachten(&mut s, 150, &mut r, |_, _| Eingabe::default());
    c.check(haengt(&s) && spalt(&s) < 0.02 && r.sprung < 0.026, || format!("angehängt: {}, {:.3} m, {r}", haengt(&s), spalt(&s)));
    c.note(&format!("ankuppeln aus {weit:.2} m: {r}"));
    // ---- off again, and not while it drives
    lauf(&mut s, 180, &Eingabe { vor: 0.5, ..Eingabe::default() });
    taste_v(&mut s);
    c.check(haengt(&s) && text(&s).contains("anhalten"), || format!("in der Fahrt abgehängt: {}", text(&s)));
    lauf(&mut s, 240, &Eingabe { bremse: true, ..Eingabe::default() });
    c.check(g(&s).kuppelhinweis(&s.sim, None) == Some(Kuppel::Abhaengen), || String::from("kein Hinweis zum Abhängen"));
    let o = lage(&s, 1);
    taste_v(&mut s);
    c.check(g(&s).gespann(0).is_none() && text(&s) == "Abgehängt.", || format!("nicht abgehängt: {}", text(&s)));
    lauf(&mut s, 300, &Eingabe { vor: 0.5, ..Eingabe::default() });
    c.check((lage(&s, 1).pos - o.pos).length() < 0.15 && neigung(&lage(&s, 1)) < 1.5, || format!("abgehängt rollt sie {:.2} m, {:.1} Grad schief", (lage(&s, 1).pos - o.pos).length(), neigung(&lage(&s, 1))));
    // ---- full back into it from 3.5 m as a player does it (tests/munster/anhaenger.uis): the eye meets the tail and stays at the hook (it
    // does not slide in under the hull, which would throw the gun back)
    let mut s = hof(3.5, 0.0)?;
    lauf(&mut s, 138, &Eingabe { vor: -1.0, ..Eingabe::default() });
    lauf(&mut s, 54, &Eingabe { bremse: true, ..Eingabe::default() });
    lauf(&mut s, 18, &Eingabe::default());
    let h = g(&s).kuppelhinweis(&s.sim, None);
    c.check(h == Some(Kuppel::Anhaengen), || format!("mit vollem Gas rückwärts daran gestoßen: {h:?}, {:.2} m", spalt(&s)));
    // ---- a little aside, and on foot beside the eye
    let mut s = hof(0.6, 0.7)?;
    s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
    let e = g(&s).oese_ort(&s.sim, 1).ok_or("die Öse")?.0;
    s.figur.position = Vec3::new(e.x + 1.2, 0.0, e.z);
    s.tick(&Eingabe::default());
    let h = g(&s).kuppelhinweis(&s.sim, Some(s.figur.position));
    c.check(s.modus == Modus::ZuFuss && h == Some(Kuppel::Anhaengen), || format!("zu Fuß an der Öse: {:?}, {h:?}", s.modus));
    taste_v(&mut s);
    let mut r = Ruhe::default();
    beobachten(&mut s, 150, &mut r, |_, _| Eingabe::default());
    c.check(haengt(&s) && r.sprung < 0.026, || format!("zu Fuß angehängt: {}, {r}", haengt(&s)));
    let e = g(&s).oese_ort(&s.sim, 1).ok_or("die Öse")?.0;
    s.figur.position = Vec3::new(e.x + 1.2, 0.0, e.z + 1.0);
    taste_v(&mut s);
    c.check(g(&s).gespann(0).is_none(), || String::from("zu Fuß nicht abgehängt"));
    // ---- far from everything the key does nothing
    s.figur.position = Vec3::new(X + 80.0, 0.0, 0.0);
    s.tick(&Eingabe::default());
    taste_v(&mut s);
    c.check(g(&s).gespann(0).is_none() && g(&s).kuppelhinweis(&s.sim, Some(s.figur.position)).is_none(), || String::from("aus der Ferne angehängt"));
    Ok(())
}

fn fahren(c: &mut Ctx) -> Result<(), String> {
    // ---- the lorry alone, then with the gun
    let mut s = hof(40.0, 0.0)?;
    let (mut allein, mut t15) = (0.0f64, [0u32; 2]);
    for _ in 0..60 * 30 {
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        allein = allein.max(tempo(&s, 0));
        t15[0] += u32::from(allein < 15.0);
    }
    let mut s = gespann()?;
    lauf(&mut s, 60 * 2, &Eingabe { vor: 1.0, ..Eingabe::default() });
    let mut r = Ruhe::default();
    let mut mit = 0.0f64;
    beobachten(&mut s, 60 * 30, &mut r, |s, _| {
        mit = mit.max(tempo(s, 0));
        t15[1] += u32::from(mit < 15.0);
        Eingabe { vor: 1.0, ..Eingabe::default() }
    });
    c.note(&format!("Lkw allein {:.0} km/h, auf 54 km/h in {:.1} s; mit Anhänger {:.0} km/h, {:.1} s; {r}", allein * 3.6, t15[0] as f64 * DT, mit * 3.6, t15[1] as f64 * DT));
    t15[1] += 120;
    c.check(mit > 18.0 && mit < allein - 1.5 && t15[1] > t15[0] + 60, || format!("der Anhänger bremst den Lkw nicht: {mit:.1} statt {allein:.1} m/s, {t15:?}"));
    c.check(r.spalt < 0.03 && r.knick < 2.0 && r.neigung < 3.0 && r.sprung < 0.01, || format!("geradeaus unruhig: {r}"));
    // ---- weaving at top speed, then the brake
    let mut r = Ruhe::default();
    beobachten(&mut s, 60 * 8, &mut r, |_, k| Eingabe { vor: 1.0, seite: if k / 60 % 2 == 0 { 0.35 } else { -0.35 }, ..Eingabe::default() });
    c.check(r.spalt < 0.05 && r.knick < 25.0 && r.neigung < 14.0, || format!("in Schlangenlinien bei Höchsttempo: {r}"));
    c.note(&format!("Schlangenlinien bei {:.0} km/h: {r}", tempo(&s, 0) * 3.6));
    let (a, v) = (lage(&s, 0).pos, tempo(&s, 0));
    let mut r = Ruhe::default();
    beobachten(&mut s, 60 * 10, &mut r, |_, _| Eingabe { bremse: true, ..Eingabe::default() });
    let weg = (lage(&s, 0).pos - a).length();
    c.check(tempo(&s, 0) < 0.05 && weg < v * v / 4.0 && r.knick < 40.0 && r.spalt < 0.06, || format!("Vollbremsung aus {v:.1} m/s: {weg:.0} m, {r}"));
    c.note(&format!("Vollbremsung aus {:.0} km/h: {weg:.0} m, {r}", v * 3.6));
    Ok(())
}

fn kurve(c: &mut Ctx) -> Result<(), String> {
    let mut s = gespann()?;
    let mut r = Ruhe::default();
    let langsam = |s: &Spiel| Eingabe { vor: if tempo(s, 0) < 3.0 { 0.5 } else { 0.0 }, seite: 1.0, ..Eingabe::default() };
    beobachten(&mut s, 60 * 25, &mut r, |s, _| langsam(s));
    // (the radii of the two circles: from the middle of a round's places)
    let mut orte: [Vec<Vec3>; 2] = [Vec::new(), Vec::new()];
    beobachten(&mut s, 60 * 30, &mut r, |s, _| {
        orte[0].push(lage(s, 0).pos);
        orte[1].push(lage(s, 1).pos);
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
    c.note(&format!("engster Kreis: Lkw {a:.1} m, Anhänger {b:.1} m, {r}"));
    c.check(b < a - 0.3 && knick(&s) > 25.0 && r.spalt < 0.05 && r.neigung < 8.0, || format!("im Kreis: {a:.1} m, {b:.1} m, {r}"));
    // ---- too fast into a bend
    let mut s = gespann()?;
    lauf(&mut s, 60 * 14, &Eingabe { vor: 0.7, ..Eingabe::default() });
    let v = tempo(&s, 0);
    let mut r = Ruhe::default();
    beobachten(&mut s, 60 * 8, &mut r, |_, _| Eingabe { vor: 0.7, seite: 1.0, ..Eingabe::default() });
    c.check(r.neigung < 25.0 && r.spalt < 0.08, || format!("mit {v:.0} m/s in die Kurve: {r}"));
    c.note(&format!("mit {:.0} km/h in die engste Kurve: {r}", v * 3.6));
    Ok(())
}

fn rueckwaerts(c: &mut Ctx) -> Result<(), String> {
    let mut s = gespann()?;
    let soll = p(&s, 1).bau.gezogen.as_ref().map_or(0.0, |z| z.knick) / GRAD;
    let mut r = Ruhe::default();
    beobachten(&mut s, 60 * 24, &mut r, |s, _| Eingabe { vor: if tempo(s, 0) < 2.0 { -0.5 } else { 0.0 }, seite: 0.35, ..Eingabe::default() });
    c.note(&format!("rückwärts eingeschlagen, Anschlag {soll:.0}°: {r}"));
    c.check(r.knick > 45.0 && r.knick < soll + 4.0 && r.spalt < 0.12 && r.neigung < 12.0 && r.sprung < 0.02, || format!("rückwärts: {r}, Anschlag {soll:.0} Grad"));
    // ---- ahead again it comes straight
    lauf(&mut s, 60 * 20, &Eingabe { vor: 0.4, ..Eingabe::default() });
    c.check(haengt(&s) && knick(&s) < 4.0, || format!("vorwärts wird es nicht wieder gerade: {:.0} Grad", knick(&s)));
    Ok(())
}

fn holper(c: &mut Ctx) -> Result<(), String> {
    let mut s = gespann()?;
    // sleepers across the way, 12 cm high, every 6 to 10 metres, every third only under the left wheels
    let mut z = -30.0;
    for k in 0..40 {
        let x1 = if k % 3 == 2 { X + 0.1 } else { X + 4.0 };
        welt::kiste(&mut s.sim, Vec3::new(X - 4.0, -0.2, z - 0.3), Vec3::new(x1, 0.12, z + 0.3));
        z -= 6.0 + (k * 7 % 5) as f64;
    }
    let mut r = Ruhe::default();
    beobachten(&mut s, 60 * 30, &mut r, |_, _| Eingabe { vor: 0.55, ..Eingabe::default() });
    c.note(&format!("über Schwellen von 12 cm mit {:.0} km/h: {r}", tempo(&s, 0) * 3.6));
    c.check(haengt(&s) && r.spalt < 0.08 && r.neigung < 18.0 && r.sprung < 0.04, || format!("über Schwellen: {r}"));
    Ok(())
}

/// over the heath along a sandy way, through the ford
fn gelaende(c: &mut Ctx) -> Result<(), String> {
    let gel = crate::app::munster_gelaende();
    let orte = game2_core::orte::Orte::eingebaut()?;
    for (name, a, punkte) in [
        ("über die Heide", [-20.0, 240.0], [[-60.0, 130.0], [-90.0, 60.0], [-60.0, -140.0], [-150.0, -330.0]].as_slice()),
        ("durch die Furt", [392.0, 40.0], &[[FURT[0], FURT[1]], [270.0, 40.0], [235.0, 60.0]]),
    ] {
        let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), gel.clone())?;
        let b = punkte[0];
        let gier = atan2(a[0] - b[0], a[1] - b[1]);
        let vorn = Vec3::new(b[0] - a[0], 0.0, b[1] - a[1]).normalize_or_zero();
        let o = gel.ort(a[0], a[1]) + Vec3::new(0.0, 0.05, 0.0);
        s.panzer_dazu(Art::LkwHx, (o, gier), (o, gier));
        let q = o - vorn * 11.8;
        let q = (gel.ort(q.x, q.z) + Vec3::new(0.0, 0.1, 0.0), gier + PI);
        s.panzer_dazu(Art::Feldhaubitze, q, q);
        lauf(&mut s, 150, &Eingabe::default());
        s.benutzen("panzer:0");
        lauf(&mut s, 10, &Eingabe::default());
        taste_v(&mut s);
        lauf(&mut s, 120, &Eingabe::default());
        if !c.check(haengt(&s), || format!("{name}: hängt nicht: {}, {:.2} m", text(&s), spalt(&s))) {
            continue;
        }
        let mut r = Ruhe::default();
        let (mut k, mut n, mut nass) = (0, 0, 0.0f64);
        while k < punkte.len() && n < 60 * 150 {
            let l = lage(&s, 0);
            let [x, z] = punkte[k];
            let d = l.rot.inverse_rotate(Vec3::new(x - l.pos.x, 0.0, z - l.pos.z));
            if sqrt(d.x * d.x + d.z * d.z) < 8.0 {
                k += 1;
                continue;
            }
            let (w, v) = (atan2(d.x, d.z), tempo(&s, 0));
            let hier = lage(&s, 1).pos;
            nass = nass.max(s.karte.as_ref().map_or(0.0, |k| k.wasser(hier.x, hier.z)));
            beobachten(&mut s, 1, &mut r, |_, _| Eingabe { vor: if v < 7.0 { 0.8 } else { 0.1 }, seite: (-2.5 * w).clamp(-1.0, 1.0), ..Eingabe::default() });
            n += 1;
        }
        c.note(&format!("{name}: {:.0} s, Wasser bis {nass:.2} m, {r}", n as f64 * DT));
        c.check(k == punkte.len() && haengt(&s) && r.spalt < 0.12 && r.sprung < 0.05, || format!("{name}: Punkt {k} von {}, {:.0} s, {r}", punkte.len(), n as f64 * DT));
        c.check(name != "durch die Furt" || nass > 0.6, || format!("die Furt war nur {nass:.2} m tief"));
    }
    Ok(())
}

fn verloren(c: &mut Ctx) -> Result<(), String> {
    // ---- one of the two is lost at speed: the gun rolls on and comes to rest on its own
    for (wer, ende) in [(0usize, Ende::Ausgebrannt), (0, Ende::Beschaedigt), (1, Ende::Beschaedigt), (1, Ende::Ausgebrannt)] {
        let mut s = gespann()?;
        lauf(&mut s, 60 * 8, &Eingabe { vor: 0.6, ..Eingabe::default() });
        if let Some(mut g) = s.gefecht.take() {
            g.beenden(&mut s.sim, wer, ende, wer == 0 && ende == Ende::Ausgebrannt);
            s.gefecht = Some(g);
        }
        let mut r = Ruhe::default();
        beobachten(&mut s, 60 * 20, &mut r, |_, _| Eingabe::default());
        c.check(g(&s).gespann(0).is_none() && s.sim.joints().count() == 0, || format!("{wer} zerstört ({ende:?}): noch angehängt"));
        c.check(tempo(&s, 1) < 0.05 && neigung(&lage(&s, 1)) < 4.0 && r.sprung < 0.04, || format!("{wer} zerstört ({ende:?}): {:.2} m/s, {:.1} Grad schief, {r}", tempo(&s, 1), neigung(&lage(&s, 1))));
        c.check(wer == 1 || !p(&s, 1).zerstoert(), || String::from("das Geschütz geht mit dem Lkw verloren"));
    }
    // ---- the fight, the reset: what the player drives keeps its gun, then all starts anew
    let mut s = gespann()?;
    s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
    lauf(&mut s, 60, &Eingabe::default());
    c.check(haengt(&s), || String::from("das Gefecht nimmt dem Spieler den Anhänger weg"));
    s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
    lauf(&mut s, 60, &Eingabe::default());
    c.check(g(&s).gespann(0).is_none() && s.sim.joints().count() == 0 && p(&s, 1).zug.as_ref().is_some_and(|z| z.stellung == Stellung::Fahrt), || String::from("nach dem Aufstellen hängt sie noch"));
    Ok(())
}

/// the player at the gun, the lorry far off
fn am_geschuetz() -> Result<Spiel, String> {
    let mut s = hof(60.0, 0.0)?;
    s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
    s.benutzen("panzer:1");
    lauf(&mut s, 10, &Eingabe::default());
    Ok(s)
}

fn stufe(s: &Spiel) -> Stellung {
    p(s, 1).zug.as_ref().map_or(Stellung::Wechselt, |z| z.stellung)
}

/// the key for its place, until it is there -> the seconds
fn wechseln(s: &mut Spiel, hin: Stellung) -> f64 {
    s.tick(&Eingabe { auf: true, ..Eingabe::default() });
    let mut n = 0;
    while stufe(s) != hin && n < 60 * 40 {
        s.tick(&Eingabe::default());
        n += 1;
    }
    n as f64 * DT
}

/// the lorry put down somewhere else, its front to where `gier` says
fn lkw_nach(s: &mut Spiel, o: Vec3, gier: f64) {
    if let Some((k, m)) = s.gefecht.as_ref().map(|g| (g.panzer[0].koerper, g.panzer[0].bau.mitte)) {
        let l = game2_core::panzer::lage_von(o, gier);
        s.sim.set_iso(k, Iso::new(l.transform_point(m), l.rot));
        s.sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
    }
}

fn stellung(c: &mut Ctx) -> Result<(), String> {
    let mut s = am_geschuetz()?;
    c.check(stufe(&s) == Stellung::Fahrt && (p(&s, 1).turm.abs() - PI).abs() < 1e-6, || String::from("sie steht nicht fahrbereit da"));
    // ---- not ready: neither the map nor a shot
    s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
    c.check(p(&s, 1).feuerleit.is_none() && text(&s).contains("Stellung"), || format!("die Karte geht fahrbereit auf: {}", text(&s)));
    s.tick(&Eingabe { platz: Some(1), ..Eingabe::default() });
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    c.check(p(&s, 1).schuss.is_none(), || String::from("sie feuert fahrbereit"));
    s.tick(&Eingabe { platz: Some(2), ..Eingabe::default() });
    let o = lage(&s, 1);
    let vorher = p(&s, 1).gelenke.clone();
    let auf = wechseln(&mut s, Stellung::Feuer);
    lauf(&mut s, 120, &Eingabe::default());
    let z = p(&s, 1);
    c.check(auf > 3.0 && auf < 14.0 && z.turm.abs() < 1e-3 && z.steht_fest(), || format!("in Stellung nach {auf:.1} s, Rohr {:.1} Grad, fest {}", z.turm / GRAD, z.steht_fest()));
    let gespreizt = z.bau.gelenke.iter().zip(&z.gelenke).zip(&vorher).filter(|((g, w), v)| g.name.starts_with("gabel") && (**w - **v).abs() > 0.4).count();
    c.check(gespreizt == 2, || format!("{gespreizt} Holme gespreizt"));
    c.check((lage(&s, 1).pos - o.pos).length() < 0.05 && neigung(&lage(&s, 1)) < 1.5, || format!("beim Aufstellen verrutscht sie {:.2} m", (lage(&s, 1).pos - o.pos).length()));
    // ---- ready it does not go on a hook
    let e = g(&s).oese_ort(&s.sim, 1).ok_or("die Öse")?.0;
    lkw_nach(&mut s, Vec3::new(e.x, 0.0, e.z - 4.232 - 0.5), 0.0);
    lauf(&mut s, 60, &Eingabe::default());
    taste_v(&mut s);
    c.check(g(&s).gespann(1).is_none() && text(&s).contains("fahrbereit"), || format!("in Stellung angehängt: {}", text(&s)));
    let zu = wechseln(&mut s, Stellung::Fahrt);
    c.check(zu > 3.0 && zu < 16.0, || format!("fahrbereit nach {zu:.1} s"));
    lauf(&mut s, 60, &Eingabe::default());
    taste_v(&mut s);
    lauf(&mut s, 120, &Eingabe::default());
    c.check(haengt(&s), || format!("danach hängt sie nicht: {}, {:.2} m", text(&s), spalt(&s)));
    // ---- on the hook it does not go into its place
    s.tick(&Eingabe { auf: true, ..Eingabe::default() });
    c.check(text(&s).contains("abhängen") && stufe(&s) == Stellung::Fahrt, || format!("am Haken in Stellung: {}", text(&s)));
    c.note(&format!("in Stellung in {auf:.1} s, fahrbereit in {zu:.1} s"));
    // ---- another mind halfway: it turns round from where it is, both ways
    let mut s = am_geschuetz()?;
    for (hin, warten) in [(Stellung::Fahrt, 150), (Stellung::Fahrt, 330)] {
        s.tick(&Eingabe { auf: true, ..Eingabe::default() });
        lauf(&mut s, warten, &Eingabe::default());
        let mitten = stufe(&s);
        let t = wechseln(&mut s, hin);
        let gut = p(&s, 1).gelenke.iter().zip(&p(&s, 1).bau.gelenke).all(|(w, g)| *w == g.ruhe || g.name.starts_with("rad")) && (p(&s, 1).turm.abs() - PI).abs() < 1e-3;
        c.check(mitten == Stellung::Wechselt && t < 12.0 && gut, || format!("nach {warten} Takten umgekehrt: {mitten:?}, {t:.1} s, Rohr {:.0} Grad", p(&s, 1).turm / GRAD));
    }
    Ok(())
}

fn feuern(c: &mut Ctx) -> Result<(), String> {
    let mut s = am_geschuetz()?;
    wechseln(&mut s, Stellung::Feuer);
    lauf(&mut s, 60, &Eingabe::default());
    s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
    s.tick(&Eingabe::default());
    c.check(p(&s, 1).feuerleit.is_some() && p(&s, 1).platz == Platz::Richtschuetze, || String::from("die Karte geht nicht auf"));
    let gier = |s: &Spiel| {
        let v = lage(s, 1).rot.rotate(Vec3::new(0.0, 0.0, 1.0));
        atan2(v.x, v.z)
    };
    let gerichtet = |s: &Spiel| {
        p(s, 1).steht_fest() && p(s, 1).feuerleit.is_some_and(|o| {
            let (q, _, _) = p(s, 1).bogen(&lage(s, 1), o);
            game::camera::wrap_angle(q[0] - p(s, 1).turm).abs() < 0.006 && (q[1] - p(s, 1).rohr).abs() < 0.006
        })
    };
    let richten = |s: &mut Spiel| {
        let mut n = 0;
        // (a moment until it knows the new place)
        lauf(s, 2, &Eingabe::default());
        while !gerichtet(s) && n < 60 * 60 {
            s.tick(&Eingabe::default());
            n += 1;
        }
        n as f64 * DT
    };
    let hin = |l: &Iso, w: f64, weit: f64| l.pos + l.rot.rotate(Quat::from_axis_angle(Vec3::Y, w).rotate(Vec3::new(0.0, 0.0, weit)));
    let setze = |s: &mut Spiel, o: Vec3| {
        if let Some(g) = s.gefecht.as_mut() {
            g.panzer[1].feuerleit = Some(Vec3::new(o.x, 0.0, o.z));
        }
    };
    // ---- a place within its swing: the barrel alone goes there
    let schwenk = p(&s, 1).bau.w.schwenk;
    let (l, g0) = (lage(&s, 1), gier(&s));
    let ziel = hin(&l, 0.7 * schwenk, 400.0);
    setze(&mut s, ziel);
    let t = richten(&mut s);
    c.check(t < 20.0 && (gier(&s) - g0).abs() < 0.01 && p(&s, 1).turm > 0.4 * schwenk, || format!("im Schwenkbereich: {t:.0} s, Lafette um {:.1} Grad gedreht", (gier(&s) - g0) / GRAD));
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    let n = p(&s, 1).schuss.map_or(0, |x| x.nr);
    c.check(n == 1, || format!("{n} Schuss statt einem"));
    // (the shell comes down where the map said, the gun rocks and stays)
    let mut treffer = None;
    for _ in 0..60 * 60 {
        s.tick(&Eingabe::default());
        treffer = g(&s).vorfaelle.iter().find(|v| v.was == Was::Sprengung).map(|v| v.ort);
        if treffer.is_some() {
            break;
        }
    }
    let ab = treffer.map_or(f64::INFINITY, |o| {
        let d = o - ziel;
        sqrt(d.x * d.x + d.z * d.z)
    });
    c.check(ab < 25.0, || format!("die Granate fällt {ab:.0} m daneben"));
    c.check((lage(&s, 1).pos - l.pos).length() < 0.06 && neigung(&lage(&s, 1)) < 1.5, || format!("der Schuss verschiebt sie um {:.2} m", (lage(&s, 1).pos - l.pos).length()));
    let laden = p(&s, 1).ladezeit();
    c.check(laden > 1.4 * Art::Pzh2000.werte().waffen[0].nachladen, || format!("sie lädt in {laden:.1} s"));
    // ---- a place behind it: the crew turns the whole of it
    let l = lage(&s, 1);
    let ziel = hin(&l, 2.6, 500.0);
    setze(&mut s, ziel);
    let t = richten(&mut s);
    let um = game::camera::wrap_angle(gier(&s) - g0) / GRAD;
    c.check(t > 8.0 && t < 40.0 && um > 100.0 && (lage(&s, 1).pos - l.pos).length() < 0.4, || format!("nach hinten: {t:.0} s, um {um:.0} Grad gedreht, {:.2} m verrutscht", (lage(&s, 1).pos - l.pos).length()));
    c.note(&format!("um 149 Grad nach hinten in {t:.0} s, die Granate lag {ab:.1} m neben dem Punkt der Karte"));
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    c.check(p(&s, 1).schuss.map_or(0, |x| x.nr) == 2, || String::from("nach dem Drehen feuert sie nicht"));
    // ---- by hand with A and D beside it
    s.tick(&Eingabe { platz: Some(2), ..Eingabe::default() });
    let g1 = gier(&s);
    lauf(&mut s, 60 * 6, &Eingabe { seite: 1.0, ..Eingabe::default() });
    let d = game::camera::wrap_angle(gier(&s) - g1) / GRAD;
    c.check(d < -15.0, || format!("D dreht sie um {d:.0} Grad"));
    // ---- limited shots, a lorry beside it brings more
    if let Some(g) = s.gefecht.as_mut() {
        g.an = true;
        (g.panzer[1].waffen[0].vorrat, g.panzer[1].waffen[0].drin) = (0, 0);
    }
    lauf(&mut s, 60 * 5, &Eingabe::default());
    c.check(p(&s, 1).granaten() == 0, || String::from("ohne Lkw kommt Munition"));
    let e = lage(&s, 1).pos;
    lkw_nach(&mut s, Vec3::new(e.x + 6.0, 0.0, e.z), 0.0);
    lauf(&mut s, 60 * 40, &Eingabe::default());
    c.check(p(&s, 1).granaten() == p(&s, 1).bau.w.waffen[0].vorrat, || format!("neben dem Lkw: {} von {}", p(&s, 1).granaten(), p(&s, 1).bau.w.waffen[0].vorrat));
    Ok(())
}

/// hit as the others are: steel that stops little, a blast near by, its tyres; at the end its crew is far away
fn schaden(c: &mut Ctx) -> Result<(), String> {
    // ---- a blast beside it: it suffers, a tyre may burst, the crew mends what is broken
    let mut s = am_geschuetz()?;
    let wurf = |s: &mut Spiel, von: Vec3, d: Vec3, pen: f64, waffe: game2_core::waffen::Waffe| {
        if let Some(g) = s.gefecht.as_mut() {
            g.einwurf(0, von, d, pen);
            if let Some(x) = g.geschosse.last_mut() {
                x.waffe = waffe;
            }
        }
    };
    let l = lage(&s, 1);
    wurf(&mut s, l.pos + Vec3::new(5.0, 12.0, 0.0), -Vec3::Y, 10.0, game2_core::waffen::SPRENG_120);
    lauf(&mut s, 60, &Eingabe::default());
    let heil = p(&s, 1).schaden.struktur;
    c.check(heil < 0.98 && !p(&s, 1).zerstoert(), || format!("nach einer Sprenggranate daneben: {:.0} %", 100.0 * heil));
    // ---- shots into its middle until it is given up
    let mut n = 0;
    while !p(&s, 1).zerstoert() && n < 30 {
        let l = lage(&s, 1);
        wurf(&mut s, l.transform_point(Vec3::new(30.0, 0.75, -0.2 + 0.1 * (n % 5) as f64)), l.rot.rotate(-Vec3::X), 165.0, game2_core::waffen::KWK_88);
        lauf(&mut s, 40, &Eingabe::default());
        n += 1;
    }
    c.check(p(&s, 1).zerstoert() && n >= 2, || format!("nach {n} Treffern {:.0} %", 100.0 * p(&s, 1).schaden.struktur));
    lauf(&mut s, 60 * 12, &Eingabe::default());
    let o = lage(&s, 1).pos;
    let nah = p(&s, 1).zug.as_ref().map_or(0.0, |z| z.leute.iter().map(|m| (m.ort - o).length()).fold(f64::INFINITY, f64::min));
    c.check(nah > 15.0 && p(&s, 1).schaden.ende.is_some_and(|e| e.wrack && e.turm_ab.is_none()), || format!("{nah:.0} m vom Wrack weg, {:?}", p(&s, 1).schaden.ende));
    c.note(&format!("eine Sprenggranate daneben lässt {:.0} %, nach {n} Treffern der 8,8 ist es aus", 100.0 * heil));
    // ---- nobody uses a wreck: no place, no map, no hook
    s.tick(&Eingabe { auf: true, ..Eingabe::default() });
    s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
    taste_v(&mut s);
    c.check(g(&s).gespann(1).is_none() && p(&s, 1).feuerleit.is_none(), || String::from("das Wrack lässt sich bedienen"));
    Ok(())
}

/// on a slope, whichever way it leans, the gun still reaches its place
/// a missile on its tripod (the model list): it stands still, the gunner lays it by his keys, it goes up to the tank and hits it; the lorry does not
/// take it on its hook
fn dreibein(c: &mut Ctx) -> Result<(), String> {
    for (art, gegner) in [(Art::SpikeLr2, Art::T90M), (Art::Kornet, Art::Leopard), (Art::StugnaP, Art::T90M), (Art::AkeronMp, Art::T90M)] {
        let n = art.name();
        let mut s = ebene()?;
        let o = (Vec3::new(X, 0.05, 0.0), 0.0);
        s.panzer_dazu(art, o, o);
        if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.last_mut()) {
            p.hinstellen(true);
        }
        let z = (Vec3::new(X + 120.0, 0.05, 500.0), 0.5 * PI);
        s.panzer_dazu(gegner, z, z);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(1);
        }
        lauf(&mut s, 240, &Eingabe::default());
        let l = lage(&s, 0);
        c.check((l.pos - o.0).length() < 0.15 && neigung(&l) < 2.0, || format!("{n}: steht nach vier Sekunden {:.2} m weiter, {:.1} Grad schief", (l.pos - o.0).length(), neigung(&l)));
        s.benutzen("panzer:0");
        s.tick(&Eingabe { platz: Some(1), ..Eingabe::default() });
        lauf(&mut s, 60, &Eingabe::default());
        c.check(p(&s, 0).platz == Platz::Richtschuetze, || format!("{n}: kein Platz am Visier"));
        let mut gefeuert = false;
        for _ in 0..60 * 40 {
            // (the middle of the tank in the weapon's frame: left of ahead, above it)
            let q = lage(&s, 0).inverse_transform_point(lage(&s, 1).transform_point(p(&s, 1).bau.mitte));
            let (soll, hoch) = (atan2(q.x, q.z), atan2(q.y - 0.5, sqrt(q.x * q.x + q.z * q.z)));
            let (a, b) = (game::camera::wrap_angle(soll - p(&s, 0).turm), hoch - p(&s, 0).rohr);
            let da = a.abs() < 0.004 && b.abs() < 0.004;
            let feuer = da && !gefeuert;
            gefeuert |= feuer;
            s.tick(&Eingabe { seite: (-a * 12.0).clamp(-1.0, 1.0), vor: (b * 12.0).clamp(-1.0, 1.0), feuer, ..Eingabe::default() });
            if p(&s, 1).zerstoert() {
                break;
            }
        }
        let t = p(&s, 1);
        c.check(gefeuert && p(&s, 0).schuss.is_some(), || format!("{n}: sie feuert nicht, Turm {:.1} Grad, Rohr {:.1}", p(&s, 0).turm / GRAD, p(&s, 0).rohr / GRAD));
        c.check(t.zerstoert() || t.schaden.struktur < 0.9 || t.schaden.teile.iter().any(|w| *w < 1.0), || format!("{n}: der Flugkörper trifft den {} nicht", gegner.name()));
        c.note(&format!("{n}: {} {}", gegner.name(), if t.zerstoert() { String::from("zerstört") } else { format!("noch {:.0} % ganz", 100.0 * t.schaden.struktur) }));
        // ---- no hook takes it
        let l = lage(&s, 0);
        lkw_dazu(&mut s, l.pos + Vec3::new(0.0, 0.0, -0.8 - 0.5 - 4.23));
        lauf(&mut s, 60, &Eingabe::default());
        taste_v(&mut s);
        c.check(g(&s).gespann(0).is_none(), || format!("{n}: der Lkw hängt sie an"));
    }
    Ok(())
}

/// a lorry with its hook towards the weapon behind it
fn lkw_dazu(s: &mut Spiel, o: Vec3) {
    s.panzer_dazu(Art::LkwHx, (o, PI), (o, PI));
}

fn am_hang(c: &mut Ctx) -> Result<(), String> {
    for gier in [0.0, 0.5 * PI, PI, 1.5 * PI] {
        let mut s = ebene()?;
        let rot = Quat::from_axis_angle(Vec3::X, 8.0 * GRAD);
        let platte = RigidBody::fixed(Shape::cuboid(Vec3::new(30.0, 0.5, 30.0)), Iso::new(Vec3::new(X, 6.0, 0.0) - rot.rotate(Vec3::new(0.0, 0.5, 0.0)), rot));
        s.sim.add(platte.with_layers(welt::EBENE_WELT, u32::MAX)).map_err(|e| format!("{e:?}"))?;
        let o = (Vec3::new(X, 6.3, 0.0), gier);
        s.panzer_dazu(Art::Feldhaubitze, o, o);
        lauf(&mut s, 120, &Eingabe::default());
        s.benutzen("panzer:0");
        s.tick(&Eingabe { auf: true, ..Eingabe::default() });
        lauf(&mut s, 60 * 12, &Eingabe::default());
        s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
        lauf(&mut s, 60 * 12, &Eingabe::default());
        s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
        let z = p(&s, 0);
        c.check(z.schuss.is_some(), || format!("am Hang, {:.0} Grad: kein Schuss, fest {}, Rohr {:.1} Grad", gier / GRAD, z.steht_fest(), z.rohr / GRAD));
    }
    Ok(())
}

fn leute(c: &mut Ctx) -> Result<(), String> {
    let mut s = hof(0.5, 0.0)?;
    let da = |s: &Spiel| p(s, 1).zug.as_ref().map_or(Vec::new(), |z| z.leute.clone());
    let n = da(&s).len();
    c.check(n >= 3 && da(&s).iter().all(|m| !m.fort && m.ort.y.abs() < 0.05), || format!("{n} Mann am Geschütz"));
    // ---- onto the lorry, off again
    taste_v(&mut s);
    lauf(&mut s, 60 * 12, &Eingabe::default());
    c.check(da(&s).iter().all(|m| m.fort), || format!("nicht alle sitzen auf: {} von {n}", da(&s).iter().filter(|m| m.fort).count()));
    taste_v(&mut s);
    lauf(&mut s, 60 * 12, &Eingabe::default());
    let l = lage(&s, 1);
    c.check(da(&s).iter().all(|m| !m.fort && (m.ort - l.pos).length() < 6.0), || String::from("nach dem Abhängen fehlen Leute"));
    // ---- the lorry backs over where one stands: he steps aside, nobody is ever in it
    let mut drin = 0u32;
    let halb = p(&s, 0).bau.halb;
    for k in 0..60 * 20 {
        s.tick(&Eingabe { vor: if k < 60 * 8 { 1.0 } else { -1.0 }, seite: if k < 60 * 8 { 0.5 } else { -0.7 }, ..Eingabe::default() });
        let w = lage(&s, 0);
        drin += da(&s).iter().filter(|m| { let q = w.inverse_transform_point(m.ort); !m.fort && q.x.abs() < halb.x && q.z.abs() < halb.z }).count() as u32;
    }
    c.check(drin == 0, || format!("{drin}-mal steht einer unter dem Lkw"));
    // ---- a blast beside it: they run
    let l = lage(&s, 1);
    if let Some(g) = s.gefecht.as_mut() {
        g.einwurf(0, l.pos + Vec3::new(14.0, 12.0, 0.0), -Vec3::Y, 10.0);
        if let Some(x) = g.geschosse.last_mut() {
            x.waffe = game2_core::waffen::PZH_155;
        }
    }
    lauf(&mut s, 60 * 7, &Eingabe::default());
    let weit = da(&s).iter().map(|m| (m.ort - l.pos).length()).fold(f64::INFINITY, f64::min);
    c.check(weit > 12.0, || format!("nach dem Einschlag ist einer noch {weit:.0} m daneben"));
    Ok(())
}

fn gleich(c: &mut Ctx) -> Result<(), String> {
    let fahrt = || -> Result<u64, String> {
        let mut s = gespann()?;
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for k in 0..60 * 20 {
            s.tick(&Eingabe { vor: if k < 700 { 0.8 } else { -0.5 }, seite: if k / 120 % 2 == 0 { 0.4 } else { -0.6 }, ..Eingabe::default() });
            for i in 0..2 {
                let l = lage(&s, i);
                for v in [l.pos.x, l.pos.y, l.pos.z, l.rot.x, l.rot.y, l.rot.z, l.rot.w] {
                    h = (h ^ v.to_bits()).wrapping_mul(0x100_0000_01b3);
                }
            }
        }
        Ok(h)
    };
    let (a, b) = (fahrt()?, fahrt()?);
    c.check(a == b, || format!("zwei Läufe: {a:016x} und {b:016x}"));
    // ---- what a tick with it costs
    let messen = |mit: bool| -> Result<f64, String> {
        let mut s = if mit { gespann()? } else { hof(60.0, 0.0)? };
        if !mit {
            if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.pop()) {
                p.weg(&mut s.sim, &mut s.dinge);
            }
        }
        let t0 = plat::time_us();
        lauf(&mut s, 60 * 20, &Eingabe { vor: 0.5, seite: 0.2, ..Eingabe::default() });
        Ok((plat::time_us() - t0) as f64 / (60.0 * 20.0))
    };
    let (ohne, mit) = (messen(false)?, messen(true)?);
    c.note(&format!("Prüfsumme einer Fahrt {a:016x}; ein Takt: der Lkw allein {ohne:.0} µs, mit Anhänger {mit:.0} µs"));
    Ok(())
}

// ---- the pictures (game2 --munster-bilder DIR --nur anhaenger)

/// a picture from a place to a place, with a field of view (degrees)
pub type Foto<'a> = dyn FnMut(&mut crate::bilder::Studio, &str, Vec3, Vec3, f64) -> Result<(), String> + 'a;

pub fn hinsetzen(s: &mut Spiel, k: usize, o: Vec3, gier: f64) {
    if let Some((i, m)) = s.gefecht.as_ref().map(|g| (g.panzer[k].koerper, g.panzer[k].bau.mitte)) {
        let l = game2_core::panzer::lage_von(o, gier);
        s.sim.set_iso(i, Iso::new(l.transform_point(m), l.rot));
        s.sim.set_velocity(i, Vec3::ZERO, Vec3::ZERO);
    }
}

/// the gun on the training area: on the park, on the hook, over the heath, in the ford, ready, at work, as a wreck
pub fn bilder(st: &mut crate::bilder::Studio, foto: &mut Foto) -> Result<(), String> {
    let (Some(lkw), Some(nr)) = st.s.gefecht.as_ref().map_or((None, None), |g| (g.panzer.iter().position(|p| p.bau.haken.is_some()), g.panzer.iter().position(|p| p.zug.is_some()))) else { return Err(String::from("kein Anhänger auf dem Platz")) };
    let gel = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    let an = |s: &Spiel, k: usize, x: f64, y: f64, z: f64| lage(s, k).transform_point(Vec3::new(x, y, z));
    let leer = Eingabe::default();
    let (a, b) = (an(&st.s, nr, 9.5, 3.2, -9.0), an(&st.s, nr, 0.0, 1.0, -4.0));
    foto(st, "anhaenger_hof", a, b, 50.0)?;
    // ---- from the far way to the hook by the game's own keys
    st.s.benutzen(&format!("panzer:{lkw}"));
    let mut n = 0;
    while g(&st.s).kuppelhinweis(&st.s.sim, None) != Some(Kuppel::Anhaengen) && n < 60 * 20 {
        let (weit, v) = (g(&st.s).kuppelhinweis(&st.s.sim, None), tempo(&st.s, lkw));
        let nah = !matches!(weit, Some(Kuppel::Fern(d)) if d > 1.0);
        st.s.tick(&Eingabe { vor: if !nah && v < 0.9 { -0.4 } else { 0.0 }, bremse: nah, ..Eingabe::default() });
        n += 1;
    }
    taste_v(&mut st.s);
    lauf(&mut st.s, 90, &leer);
    let (a, b) = (an(&st.s, nr, -3.4, 2.0, -5.4), an(&st.s, nr, 0.0, 0.9, -6.8));
    foto(st, "anhaenger_haken", a, b, 44.0)?;
    // ---- over the heath: along the sandy way, in a bend, through the ford
    let mut fahren = |st: &mut crate::bilder::Studio, name: &str, von: [f64; 2], nach: [f64; 2], takte: u32, seite: f64| -> Result<(), String> {
        lauf(&mut st.s, 200, &Eingabe { bremse: true, ..Eingabe::default() });
        taste_v(&mut st.s);
        lauf(&mut st.s, 5, &Eingabe::default());
        let gier = atan2(von[0] - nach[0], von[1] - nach[1]);
        let vorn = Vec3::new(nach[0] - von[0], 0.0, nach[1] - von[1]).normalize_or_zero();
        let o = gel.ort(von[0], von[1]);
        let q = o - vorn * 11.6;
        hinsetzen(&mut st.s, lkw, o + Vec3::new(0.0, 0.1, 0.0), gier);
        hinsetzen(&mut st.s, nr, gel.ort(q.x, q.z) + Vec3::new(0.0, 0.1, 0.0), gier + PI);
        lauf(&mut st.s, 60, &Eingabe::default());
        taste_v(&mut st.s);
        lauf(&mut st.s, 90, &Eingabe::default());
        for k in 0..takte {
            let l = lage(&st.s, lkw);
            let d = l.rot.inverse_rotate(Vec3::new(nach[0] - l.pos.x, 0.0, nach[1] - l.pos.z));
            let s = if seite != 0.0 && k > takte / 2 { seite } else { (-2.5 * atan2(d.x, d.z)).clamp(-1.0, 1.0) };
            st.s.tick(&Eingabe { vor: if tempo(&st.s, lkw) < 8.0 { 0.8 } else { 0.2 }, seite: s, ..Eingabe::default() });
        }
        let (a, b) = (an(&st.s, lkw, -9.5, 3.4, 9.5), an(&st.s, lkw, 0.0, 1.0, -4.5));
        foto(st, &format!("anhaenger_{name}"), a, b, 50.0)?;
        let (a, b) = (an(&st.s, nr, 7.0, 4.5, 8.5), an(&st.s, nr, 0.0, 1.0, -5.0));
        foto(st, &format!("anhaenger_{name}_hinten"), a, b, 50.0)
    };
    fahren(st, "heide", [-90.0, 60.0], [-60.0, -140.0], 60 * 9, 0.0)?;
    fahren(st, "kurve", [-60.0, -140.0], [-150.0, -330.0], 60 * 12, 1.0)?;
    fahren(st, "furt", [395.0, 40.0], [FURT[0] - 8.0, FURT[1]], 60 * 9, 0.0)?;
    // ---- ready: step by step, then at work
    st.s.tick(&Eingabe { bremse: true, ..Eingabe::default() });
    lauf(&mut st.s, 120, &Eingabe { bremse: true, ..Eingabe::default() });
    taste_v(&mut st.s);
    let [x, z] = gel.freier_platz(-40.0, -300.0);
    hinsetzen(&mut st.s, nr, gel.ort(x, z) + Vec3::new(0.0, 0.05, 0.0), 0.0);
    st.s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
    st.s.benutzen(&format!("panzer:{nr}"));
    if let Some(z) = st.s.gefecht.as_mut().and_then(|g| g.panzer[nr].zug.as_mut()) {
        z.leute.clear();
    }
    lauf(&mut st.s, 120, &leer);
    for k in 0..4 {
        let (a, b) = (an(&st.s, nr, 9.0, 4.4, 8.0), an(&st.s, nr, 0.0, 1.0, -1.0));
        foto(st, &format!("anhaenger_stellung{k}"), a, b, 52.0)?;
        if k == 0 {
            st.s.tick(&Eingabe { auf: true, ..Eingabe::default() });
        }
        lauf(&mut st.s, if k < 2 { 110 } else { 260 }, &leer);
    }
    let ziel = an(&st.s, nr, 60.0, 0.0, 420.0);
    st.s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
    if let Some(p) = st.s.gefecht.as_mut().map(|g| &mut g.panzer[nr]) {
        p.feuerleit = Some(Vec3::new(ziel.x, 0.0, ziel.z));
    }
    lauf(&mut st.s, 60 * 12, &leer);
    let (a, b) = (an(&st.s, nr, -9.0, 3.0, -7.5), an(&st.s, nr, 0.0, 1.8, 1.0));
    foto(st, "anhaenger_gerichtet", a, b, 52.0)?;
    // (the flash and its light stand in the second tick; the scene sees the shot as it draws)
    st.s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    if p(&st.s, nr).schuss.is_none() {
        let (q, l) = (p(&st.s, nr), lage(&st.s, nr));
        return Err(format!("kein Schuss: {:?}, Rohr {:.1}, fest {}", q.feuerleit.map(|o| q.bogen(&l, o).0), q.rohr / GRAD, q.steht_fest()));
    }
    lauf(&mut st.s, 1, &leer);
    let (a, b) = (an(&st.s, nr, 11.0, 3.4, -7.0), an(&st.s, nr, 0.5, 3.4, 1.0));
    foto(st, "anhaenger_schuss", a, b, 56.0)?;
    lauf(&mut st.s, 60, &leer);
    // ---- the crew turns it
    st.s.tick(&Eingabe { platz: Some(2), ..Eingabe::default() });
    lauf(&mut st.s, 60 * 4, &Eingabe { seite: 1.0, ..Eingabe::default() });
    let (a, b) = (an(&st.s, nr, 8.0, 4.0, -10.0), an(&st.s, nr, 0.0, 0.8, -3.0));
    foto(st, "anhaenger_dreht", a, b, 52.0)?;
    lauf(&mut st.s, 60, &leer);
    // ---- what is left of it
    for (k, ende) in [Ende::Beschaedigt, Ende::Ausgebrannt].into_iter().enumerate() {
        if let Some(mut g) = st.s.gefecht.take() {
            g.panzer[nr].schaden.ende = None;
            g.beenden(&mut st.s.sim, nr, ende, false);
            st.s.gefecht = Some(g);
        }
        lauf(&mut st.s, 60 * 5, &leer);
        let (a, b) = (an(&st.s, nr, 9.0, 4.0, 7.0), an(&st.s, nr, 0.0, 1.0, -1.0));
        foto(st, &format!("anhaenger_wrack{}", k + 1), a, b, 52.0)?;
    }
    Ok(())
}
