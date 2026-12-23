// t_abschleppen -- (Munster) game2 --test abschleppen: the recovery lorry Bison (game2_core/abschleppen.rs), without a window, driven by the game's
// own input
//
//   daten       what its file says; where the fork gets, with which joints; which vehicles it lifts, and why not the others
//   heben       backwards up to a broken-down lorry of four axles and a Wolf, led by what the display says; under the axle, up, chained; it stands;
//               down again, the arm folded up
//   schleppen   over sleepers, through a tight bend each way, a full brake, up a hill and down: nothing comes off, nothing breaks out
//   werkstatt   over the heath, the road and through the barracks into the workshop, set down there, mended
//   wracks      a wreck that still rolls comes along without brakes; one that burnt out does not
//   nein        too heavy, on tracks, askew, beside it, too far, too near, its tail, on its side, somebody in it: the reason, and nothing moves
//   winde       its winch pulls out what is stuck in a trench; too far, held fast; the rope comes off
//   kran        its crane folds back to where it lies, never through its own cab; not while the arm is out
//   schaden     the lorry lost, all put up again, the lorry left alone on a slope with its load
//   gleich      two runs, the same numbers; what a tick costs

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::abschleppen::{aufnahme, Anfahrt, Hubbau, Nein, Phase, HUB, KNICK};
use game2_core::bauart::{Art, Bauart};
use game2_core::panzer::{Ende, Platz};
use game2_core::spiel::{Eingabe, Spiel, DT};
use game2_core::welt;
use physics::math::{atan2, sqrt};
use physics::{Iso, Quat, RigidBody, Shape, Vec3};

use crate::t_panzer::{ebene, lauf, neigung, GRAD, X};
use crate::t_tieflader::{bremse, g, gas, lage, mit, p, ruhe, taste_b, taste_t, taste_v, tempo, text};
use crate::Ctx;

const PI: f64 = core::f64::consts::PI;
/// the Bison, what it is to tow
pub(crate) const WAGEN: usize = 0;
pub(crate) const LAST: usize = 1;

type Pruefung = fn(&mut Ctx) -> Result<(), String>;
pub const ALLE: &[(&str, Pruefung)] =
    &[("daten", daten), ("heben", heben), ("schleppen", schleppen), ("werkstatt", werkstatt), ("wracks", wracks), ("nein", nein), ("winde", winde), ("kran", kran), ("schaden", schaden), ("gleich", gleich)];

pub fn run(c: &mut Ctx) {
    let nur = crate::nur_teil();
    for (_, f) in ALLE.iter().filter(|a| nur.as_ref().is_none_or(|n| n == a.0)) {
        if let Err(e) = f(c) {
            c.check(false, || e);
        }
    }
}

// ---- what the tests look at

fn hubbau(s: &Spiel) -> Result<&Hubbau, String> {
    p(s, WAGEN).bau.hubarm.as_ref().ok_or_else(|| String::from("kein Hubarm"))
}

pub(crate) fn phase(s: &Spiel) -> Phase {
    p(s, WAGEN).hubarm.as_ref().map_or(Phase::Ein, |h| h.phase)
}

pub(crate) fn anfahrt(s: &Spiel) -> Option<Anfahrt> {
    g(s).anfahrt(&s.sim, WAGEN)
}

/// how far the axle is from where the fork bears (m), how far the two are bent (degrees, + to the left)
fn sitz(s: &Spiel) -> (f64, f64) {
    let (Some(h), b) = (&p(s, WAGEN).bau.hubarm, &p(s, WAGEN)) else { return (f64::NAN, f64::NAN) };
    let a = lage(s, WAGEN).transform_point(h.gabel([b.gelenke[h.schlitten], b.gelenke[h.arm], b.gelenke[h.schuss]]));
    let q = lage(s, LAST).transform_point(aufnahme(&p(s, LAST).bau));
    let d = lage(s, WAGEN).rot.inverse_rotate(lage(s, LAST).rot.rotate(Vec3::Z));
    ((a - q).length(), atan2(d.x, d.z) / GRAD)
}

/// a vehicle's front wheels over the ground (m), the ground being at y 0
fn vorn_ueber(s: &Spiel, k: usize) -> f64 {
    let b = &p(s, k).bau;
    [1.0, -1.0].map(|x| lage(s, k).transform_point(Vec3::new(x * b.spur_je[0], b.rolle_y, b.achsen[0])).y - b.rolle_r).into_iter().fold(f64::INFINITY, f64::min)
}

/// how many wheels of an axle carry
fn traegt(s: &Spiel, k: usize, achse: usize) -> usize {
    (0..2).filter(|&x| p(s, k).ketten[x].rollen[achse].traegt).count()
}

/// the Bison at `o`, driving to where `gier` says; behind it `art`, its front axle `weit` behind the arm's bolt, `quer` to the left of the middle,
/// turned to the left by `dreh`; the player at the Bison's wheel
pub(crate) fn dazu(s: &mut Spiel, o: Vec3, gier: f64, boden: &dyn Fn(f64, f64) -> f64, art: Art, [weit, quer, dreh]: [f64; 3]) -> Result<(), String> {
    let (a, b) = (Bauart::lesen(Art::Bison)?, Bauart::lesen(art)?);
    let h = a.hubarm.as_ref().ok_or("kein Hubarm")?;
    let r = |w: f64| Quat::from_axis_angle(Vec3::Y, w);
    let achse = o + r(gier).rotate(Vec3::new(-quer, 0.0, weit - h.bolzen.z));
    let q = achse + r(gier + dreh).rotate(Vec3::new(0.0, 0.0, b.achsen[0]));
    let auf = |v: Vec3| Vec3::new(v.x, boden(v.x, v.z) + 0.05, v.z);
    s.panzer_dazu(Art::Bison, (auf(o), gier), (auf(o), gier));
    s.panzer_dazu(art, (auf(q), gier + dreh), (auf(q), gier + dreh));
    lauf(s, 150, &ruhe());
    s.benutzen("panzer:0");
    lauf(s, 10, &ruhe());
    Ok(())
}

pub(crate) fn hof(art: Art, wo: [f64; 3]) -> Result<Spiel, String> {
    let mut s = ebene()?;
    dazu(&mut s, Vec3::new(X, 0.0, 0.0), 0.0, &|_, _| 0.0, art, wo)?;
    Ok(s)
}

/// until the arm does what `f` waits for, at most `sek` seconds -> how long it took
pub(crate) fn warten(s: &mut Spiel, sek: f64, e: &Eingabe, f: impl Fn(&Spiel) -> bool) -> Option<f64> {
    let mut n = 0;
    while !f(s) {
        if n as f64 * DT > sek {
            return None;
        }
        s.tick(e);
        n += 1;
    }
    Some(n as f64 * DT)
}

pub(crate) fn liegt(s: &Spiel) -> bool {
    p(s, WAGEN).hubarm.as_ref().is_some_and(|h| h.liegt)
}

/// the arm out and low
pub(crate) fn ausklappen(s: &mut Spiel) -> Result<f64, String> {
    taste_t(s);
    warten(s, 30.0, &ruhe(), |s| phase(s) == Phase::Aus && liegt(s)).ok_or_else(|| format!("der Hubarm kommt nicht herunter: {:?}, {}", phase(s), text(s)))
}

/// backwards up to the axle as the display leads one: how far, how far to which side, how askew; on to the line through the other's middle, and
/// where that comes too late ahead once more
pub(crate) fn heran(s: &mut Spiel) -> Result<Anfahrt, String> {
    let b = p(s, WAGEN).bau.clone();
    let heck = 0.5 * (b.achsen[2] + b.achsen[3]);
    let radstand = 0.5 * (b.achsen[0] + b.achsen[1]) - heck;
    let mut noch_einmal = false;
    for _ in 0..60 * 90 {
        let a = anfahrt(s).ok_or("nichts hinter dem Hubarm")?;
        if a.passt {
            lauf(s, 40, &bremse());
            return anfahrt(s).ok_or_else(|| String::from("weg"));
        }
        noch_einmal = if noch_einmal { a.rest < 6.0 } else { a.rest <= 0.0 };
        // (a point on the other's middle line, three and a half metres behind the rear axles; ahead one before the lorry)
        let (sn, cs) = physics::math::sincos(a.winkel);
        let achse = lage(s, WAGEN).inverse_transform_point(a.achse) - Vec3::new(0.0, 0.0, heck);
        let d = if noch_einmal { -achse.z + 7.0 } else { (-achse.z - 3.5).max(0.0) };
        let q = achse + Vec3::new(sn, 0.0, cs) * d;
        let lenk = atan2(2.0 * radstand * q.x / (q.x * q.x + q.z * q.z), 1.0) / b.einschlag;
        let v = tempo(s, WAGEN).abs();
        let vor = if noch_einmal { if v < 1.2 { 0.4 } else { 0.0 } } else if v < (0.7 * a.rest).clamp(0.25, 1.2) { -0.5 } else { 0.0 };
        s.tick(&Eingabe { vor, seite: (-lenk).clamp(-1.0, 1.0), ..ruhe() });
    }
    Err(format!("er kommt nicht heran: {:?}", anfahrt(s)))
}

/// under the axle, up, chained -> how long it took
pub(crate) fn anheben(s: &mut Spiel) -> Result<f64, String> {
    lauf(s, 30, &bremse());
    taste_v(s);
    warten(s, 40.0, &ruhe(), |s| matches!(phase(s), Phase::Traegt | Phase::Aus)).filter(|_| phase(s) == Phase::Traegt).ok_or_else(|| format!("nicht angehoben: {:?}, {:?}, „{}“", phase(s), anfahrt(s), text(s)))
}

/// the arm out, up to it, up
pub(crate) fn aufnehmen(art: Art, zustand: Option<Ende>) -> Result<Spiel, String> {
    let mut s = hof(art, [3.2, 0.05, 0.03])?;
    if let Some(e) = zustand {
        mit(&mut s, |g, sim| g.beenden(sim, LAST, e, false));
        lauf(&mut s, 60 * 5, &ruhe());
    }
    s.tick(&ruhe());
    // (it stands in reach already: the arm swings down over it only before it is there)
    lauf(&mut s, 60 * 2, &gas(0.25));
    lauf(&mut s, 60, &bremse());
    ausklappen(&mut s)?;
    heran(&mut s)?;
    anheben(&mut s)?;
    Ok(s)
}

/// what a run showed: how far the axle came off the fork (m), how far the two bent and how fast that grew (degrees, degrees/s), the most each leant, how
/// low the lifted wheels got (m), how far the towed one's tail slid sideways (m/s)
#[derive(Clone, Copy, Debug)]
struct Fahrt {
    spalt: f64,
    knick: f64,
    neigung: [f64; 2],
    tief: f64,
    quer: f64,
    vmax: f64,
}

impl Default for Fahrt {
    fn default() -> Fahrt {
        Fahrt { spalt: 0.0, knick: 0.0, neigung: [0.0; 2], tief: f64::INFINITY, quer: 0.0, vmax: 0.0 }
    }
}

impl core::fmt::Display for Fahrt {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "bis {:.1} m/s, Spalt {:.3} m, Knick {:.0}°, Neigung {:.1}° und {:.1}°, die Vorderräder mindestens {:.2} m hoch, das Heck {:.2} m/s quer", self.vmax, self.spalt, self.knick, self.neigung[0], self.neigung[1], self.tief, self.quer)
    }
}

/// how fast the towed one's rear axles slide sideways
fn quer(s: &Spiel) -> f64 {
    let q = p(s, LAST);
    let l = lage(s, LAST);
    let n = q.bau.n();
    let o = l.transform_point(Vec3::new(0.0, q.bau.rolle_y, 0.5 * (q.bau.achsen[n - 1] + q.bau.achsen[if n >= 4 { n / 2 } else { 1 }])));
    s.sim.velocity_at(q.koerper, o).map_or(0.0, |v| v.dot(l.rot.rotate(Vec3::X)).abs())
}

fn fahren(s: &mut Spiel, n: u32, f: &mut Fahrt, mut e: impl FnMut(&Spiel, u32) -> Eingabe) {
    for k in 0..n {
        let ein = e(s, k);
        s.tick(&ein);
        if phase(s) != Phase::Traegt {
            f.spalt = f64::INFINITY;
            return;
        }
        let (d, w) = sitz(s);
        (f.spalt, f.knick, f.vmax) = (f.spalt.max(d), f.knick.max(w.abs()), f.vmax.max(tempo(s, WAGEN)));
        for (n, i) in [WAGEN, LAST].into_iter().enumerate() {
            f.neigung[n] = f.neigung[n].max(neigung(&lage(s, i)));
        }
        f.tief = f.tief.min(p(s, WAGEN).hubarm.as_ref().map_or(0.0, |h| h.gehoben));
        f.quer = f.quer.max(quer(s));
    }
}

/// a plate of so many degrees in the way, before it level ground, on it level ground again
fn rampe(s: &mut Spiel, z: f64, grad: f64, lang: f64) -> Result<f64, String> {
    // (up along -z)
    let (sn, cs) = physics::math::sincos(grad * GRAD);
    let rot = Quat::from_axis_angle(Vec3::X, grad * GRAD);
    let (h, l) = (sn * lang, cs * lang);
    let schraeg = Iso::new(Vec3::new(X, 0.5 * h, z - 0.5 * l) - rot.rotate(Vec3::new(0.0, 0.5, 0.0)), rot);
    let platte = |halb: Vec3, wo: Iso| RigidBody::fixed(Shape::cuboid(halb), wo).with_layers(welt::EBENE_WELT, u32::MAX);
    s.sim.add(platte(Vec3::new(20.0, 0.5, 0.5 * lang), schraeg)).map_err(|e| format!("{e:?}"))?;
    s.sim.add(platte(Vec3::new(40.0, 0.5, 60.0), Iso::at(Vec3::new(X, h - 0.5, z - l - 60.0)))).map_err(|e| format!("{e:?}"))?;
    Ok(h)
}

// ---- the tests

fn daten(c: &mut Ctx) -> Result<(), String> {
    let b = Bauart::lesen(Art::Bison)?;
    let h = b.hubarm.as_ref().ok_or("kein Hubarm")?;
    c.check(h.traegt == 16_000.0 && b.w.masse == 36_000.0 && b.n() == 4 && b.seil.is_some() && b.kran.is_some() && b.art.repariert(), || format!("der Bison: {} kg auf der Gabel, {} kg", h.traegt, b.w.masse));
    // ---- the fork is where it is asked to be, all over its field; up it folds to the tail
    let [von, bis] = h.reicht(&b);
    c.check(bis - von > 0.9, || format!("die Gabel reicht nur von {von:.2} bis {bis:.2} m"));
    let (mut ab, mut n) = (0.0f64, 0);
    for y in 0..9 {
        for w in 0..9 {
            for g in [0.0, 3.0, 5.0] {
                let (y, w) = (0.30 + 0.08 * y as f64, von + (bis - von) * w as f64 / 8.0);
                let s = h.stellung(&b, y, w, g * GRAD);
                let q = h.gabel(s);
                ab = ab.max((q.y - y).abs()).max((h.bolzen.z - q.z - w).abs());
                n += 1;
                let g = [h.schlitten, h.arm, h.schuss].map(|k| &b.gelenke[k]);
                c.check((0..3).all(|k| s[k] >= g[k].von - 1e-9 && s[k] <= g[k].bis + 1e-9), || format!("Höhe {y:.2}, {w:.2} m: {s:?}"));
            }
        }
    }
    c.check(ab < 1e-3, || format!("die Gabel ist bis {ab:.4} m daneben"));
    let r = h.gabel([0.0, b.gelenke[h.arm].ruhe, 0.0]);
    c.check(r.z > h.heck - 0.45 && r.y > 2.8, || format!("eingeklappt steht sie bei {r:?}"));
    // ---- who is lifted, who not
    let (mut geht, mut nicht) = (Vec::new(), Vec::new());
    for b in Bauart::alle()?.iter().filter(|b| b.luft.is_none() && b.art != Art::Bison) {
        let s = hof(b.art, [3.2, 0.0, 0.0])?;
        let Some(a) = anfahrt(&s) else {
            c.check(false, || format!("{}: nichts hinter dem Hubarm", b.art.name()));
            continue;
        };
        c.check(a.wer == LAST && a.kg > 0.0 || b.gezogen.is_some(), || format!("{}: {a:?}", b.art.name()));
        match a.grund {
            None => geht.push(format!("{} ({:.1} t)", b.art.name(), a.kg / 1000.0)),
            Some(n) => nicht.push(format!("{} ({n:?})", b.art.name())),
        }
        let muss = match b.antrieb {
            _ if b.gezogen.is_some() => Some(Nein::Anhaenger),
            game2_core::bauart::Antrieb::Rad => None,
            _ => Some(Nein::Kette),
        };
        c.check(muss.is_none() || a.grund == muss, || format!("{}: {:?} statt {muss:?}", b.art.name(), a.grund));
    }
    c.note(&format!("{n} Stellungen; der Hubarm hebt {}: {}", geht.len(), geht.join(", ")));
    c.note(&format!("nicht: {}", nicht.join(", ")));
    for art in [Art::SltMammut, Art::Jeep, Art::LkwHx, Art::Bohdana] {
        c.check(geht.iter().any(|g| g.starts_with(art.name())), || format!("{} hebt er nicht", art.name()));
    }
    Ok(())
}

fn heben(c: &mut Ctx) -> Result<(), String> {
    for (art, wo) in [(Art::SltMammut, [6.5, 0.5, 0.10]), (Art::Jeep, [6.0, -0.6, -0.12]), (Art::LkwHx, [7.0, 0.0, 0.0]), (Art::Bohdana, [5.6, 0.3, 0.0])] {
        let mut s = hof(art, wo)?;
        let n = art.name();
        let vorher = lage(&s, WAGEN);
        let aus = ausklappen(&mut s)?;
        c.check(p(&s, WAGEN).leuchtet, || format!("{n}: die Rundumleuchten sind aus"));
        let h = hubbau(&s)?;
        let gabel = lage(&s, WAGEN).transform_point(h.gabel([h.schlitten, h.arm, h.schuss].map(|k| p(&s, WAGEN).gelenke[k])));
        let unten = gabel.y - h.auflage - h.dick[1];
        c.check(unten > 0.015 && unten < 0.09, || format!("{n}: die Gabel liegt {unten:.3} m über dem Boden"));
        let a = heran(&mut s)?;
        c.check(a.passt && a.seite.abs() < 0.24, || format!("{n}: {a:?}"));
        let (o, w0) = (lage(&s, LAST).pos, lage(&s, WAGEN).pos);
        let auf = anheben(&mut s)?;
        let h = p(&s, WAGEN).hubarm.as_ref().ok_or("weg")?;
        c.note(&format!("{n}: {aus:.0} s ausgeklappt, {:.2} m neben der Mitte und {:.1}° schräg herangefahren, in {auf:.0} s {:.2} m gehoben; {:.1} t auf der Gabel von {:.1} t; der Bison {:.2}° geneigt", a.seite, a.winkel / GRAD, h.gehoben, h.kg / 1000.0, h.ganz / 1000.0, neigung(&lage(&s, WAGEN)) - neigung(&vorher)));
        c.check(vorn_ueber(&s, LAST) > 0.18 && h.gehoben < HUB + 0.05, || format!("{n}: die Vorderräder {:.3} m hoch", vorn_ueber(&s, LAST)));
        c.check(traegt(&s, LAST, 0) == 0 && traegt(&s, LAST, p(&s, LAST).bau.n() - 1) == 2, || format!("{n}: vorn tragen {}, hinten {} Räder", traegt(&s, LAST, 0), traegt(&s, LAST, p(&s, LAST).bau.n() - 1)));
        c.check((0..4).all(|k| traegt(&s, WAGEN, k) == 2) && neigung(&lage(&s, WAGEN)) < 2.0, || format!("{n}: dem Bison fehlt vorn das Gewicht, {:.1}° geneigt", neigung(&lage(&s, WAGEN))));
        c.check(g(&s).hubketten(&s.sim).len() == 2 && sitz(&s).0 < 0.02, || format!("{n}: {} Ketten, die Achse {:.3} m neben der Gabel", g(&s).hubketten(&s.sim).len(), sitz(&s).0));
        // ---- it stands
        lauf(&mut s, 60 * 10, &bremse());
        let da = lage(&s, LAST).pos;
        lauf(&mut s, 60, &bremse());
        c.check((lage(&s, WAGEN).pos - w0).length() < 0.12 && (lage(&s, LAST).pos - da).length() < 0.005, || format!("{n}: gehoben rollt er {:.2} m weg", (lage(&s, WAGEN).pos - w0).length()));
        // ---- the arm does not fold while something lies on it
        taste_t(&mut s);
        c.check(phase(&s) == Phase::Traegt && text(&s).contains("absetzen"), || format!("{n}: eingeklappt mit Last: {}", text(&s)));
        // ---- down again
        taste_v(&mut s);
        let ab = warten(&mut s, 30.0, &ruhe(), |s| phase(s) == Phase::Aus).ok_or_else(|| format!("{n}: nicht abgesetzt"))?;
        lauf(&mut s, 120, &bremse());
        c.check(vorn_ueber(&s, LAST).abs() < 0.06 && s.sim.joints().count() == 0 && !p(&s, LAST).am_hubarm && traegt(&s, LAST, 0) == 2, || format!("{n}: abgesetzt hängen die Vorderräder {:.3} m hoch", vorn_ueber(&s, LAST)));
        c.check((lage(&s, LAST).pos - o).length() < 0.6, || format!("{n}: beim Heben und Absetzen {:.2} m gerutscht", (lage(&s, LAST).pos - o).length()));
        // (the fork is still under it: first ahead)
        taste_t(&mut s);
        c.check(phase(&s) == Phase::Aus && text(&s).contains("vorfahren"), || format!("{n}: unter dem Wagen eingeklappt: {}", text(&s)));
        lauf(&mut s, 60 * 5, &gas(0.4));
        lauf(&mut s, 60, &bremse());
        taste_t(&mut s);
        let ein = warten(&mut s, 30.0, &ruhe(), |s| phase(s) == Phase::Ein && liegt(s)).ok_or_else(|| format!("{n}: klappt nicht ein: {}", text(&s)))?;
        c.check(ab < 8.0 && ein < 20.0 && !p(&s, WAGEN).leuchtet, || format!("{n}: {ab:.0} s abgesetzt, {ein:.0} s eingeklappt"));
        // ---- free again it drives as before
        lauf(&mut s, 60 * 12, &gas(1.0));
        c.check(tempo(&s, WAGEN) > 12.0, || format!("{n}: danach fährt der Bison nur {:.1} m/s", tempo(&s, WAGEN)));
    }
    Ok(())
}

fn schleppen(c: &mut Ctx) -> Result<(), String> {
    for (art, zustand) in [(Art::SltMammut, None), (Art::Jeep, None), (Art::Bohdana, None), (Art::Jeep, Some(Ende::Beschaedigt)), (Art::SltMammut, Some(Ende::Beschaedigt))] {
        let n = format!("{}{}", art.name(), if zustand.is_some() { " (Wrack)" } else { "" });
        // ---- over sleepers and off, a full brake from its highest speed
        let mut s = aufnehmen(art, zustand)?;
        for k in 0..4 {
            let z = lage(&s, WAGEN).pos.z - 14.0 - 2.2 * k as f64;
            welt::kiste(&mut s.sim, Vec3::new(X - 6.0, -0.05, z - 0.13), Vec3::new(X + 6.0, 0.12, z + 0.13));
        }
        let mut f = Fahrt::default();
        fahren(&mut s, 60 * 8, &mut f, |s, _| gas(if tempo(s, WAGEN) < 3.0 { 1.0 } else { 0.0 }));
        c.note(&format!("{n} über Schwellen: {f}"));
        c.check(f.spalt < 0.05 && f.knick < 6.0 && f.neigung[0] < 6.0 && f.tief > 0.05, || format!("{n} über Schwellen: {f}"));
        // (its lifted wheels stand still, the others roll)
        let rollt = |s: &Spiel| [p(s, LAST).vorn_weg[0], p(s, LAST).ketten[0].weg];
        let r = rollt(&s);
        let mut f = Fahrt::default();
        fahren(&mut s, 60 * 45, &mut f, |_, _| gas(1.0));
        let r = [0, 1].map(|k| rollt(&s)[k] - r[k]);
        c.check(r[0] == 0.0 && r[1] > 100.0, || format!("{n}: geschleppt rollen die Räder vorn {:.1} m, hinten {:.1} m", r[0], r[1]));
        let (v, o) = (tempo(&s, WAGEN), lage(&s, WAGEN).pos);
        fahren(&mut s, 60 * 6, &mut f, |_, _| bremse());
        let weg = (lage(&s, WAGEN).pos - o).length();
        c.note(&format!("{n} aus {v:.1} m/s voll gebremst: {weg:.1} m; {f}"));
        c.check(v > 10.0 && v < 15.6 && weg < v * v / 4.0 && f.knick < 8.0 && f.spalt < 0.05 && f.quer < 0.6 && tempo(&s, LAST) < 0.08, || format!("{n}: aus {v:.1} m/s in {weg:.1} m, danach {:.3} m/s; {f}", tempo(&s, LAST)));
        // ---- a full brake in a bend: it does not come round
        let mut f = Fahrt::default();
        fahren(&mut s, 60 * 12, &mut f, |s, _| Eingabe { vor: if tempo(s, WAGEN) < 9.0 { 1.0 } else { 0.0 }, seite: 0.5, ..ruhe() });
        let (vorher, v) = (sitz(&s).1, tempo(&s, WAGEN));
        fahren(&mut s, 60 * 5, &mut f, |_, _| Eingabe { bremse: true, seite: 0.0, ..ruhe() });
        let nachher = sitz(&s).1;
        c.note(&format!("{n} in der Kurve aus {v:.1} m/s voll gebremst: Knick {vorher:.0}° → {nachher:.0}°; {f}"));
        c.check(f.spalt < 0.05 && nachher.abs() < vorher.abs() + 12.0 && f.neigung.iter().all(|w| *w < 8.0), || format!("{n}: in der Kurve gebremst: Knick {vorher:.0}° → {nachher:.0}°; {f}"));
        // ---- a tight bend, each way: all the way round as tight as it steers (the long ones come to the end of the fork's swing, which leads them)
        for seite in [1.0, -1.0] {
            let mut f = Fahrt::default();
            fahren(&mut s, 60 * 26, &mut f, |s, _| Eingabe { vor: if tempo(s, WAGEN) < 3.0 { 0.7 } else { 0.0 }, seite, ..ruhe() });
            c.note(&format!("{n} enge Kurve {}: {f}", if seite > 0.0 { "rechts" } else { "links" }));
            c.check(f.spalt < 0.06 && f.knick > 8.0 && f.knick < KNICK / GRAD + 0.5 && f.tief > 0.12 && f.quer < 0.5, || format!("{n} enge Kurve: {f}"));
        }
        // ---- and backwards a little: it folds, it does not break
        let mut f = Fahrt::default();
        fahren(&mut s, 60 * 2, &mut f, |_, _| gas(0.4));
        fahren(&mut s, 60 * 3, &mut f, |_, _| gas(-0.4));
        c.check(f.spalt < 0.06, || format!("{n} rückwärts: {f}"));
    }
    // ---- uphill, stopped and started again on it, over the edge, down again
    for art in [Art::SltMammut, Art::Jeep] {
        let mut s = aufnehmen(art, None)?;
        let z = lage(&s, WAGEN).pos.z - 40.0;
        let h = rampe(&mut s, z, 11.0, 70.0)?;
        let mut f = Fahrt::default();
        let steil = |s: &Spiel| neigung(&lage(s, WAGEN)) > 9.0 && neigung(&lage(s, LAST)) > 7.0;
        let mut k = 0;
        while !steil(&s) && k < 60 * 60 {
            fahren(&mut s, 1, &mut f, |_, _| gas(1.0));
            k += 1;
        }
        c.check(steil(&s), || format!("{}: er kommt den Berg nicht hinauf", art.name()));
        fahren(&mut s, 60 * 3, &mut f, |_, _| bremse());
        let o = lage(&s, WAGEN).pos;
        fahren(&mut s, 60 * 8, &mut f, |_, _| bremse());
        let kriecht = (lage(&s, WAGEN).pos - o).length();
        fahren(&mut s, 60 * 40, &mut f, |s, _| if lage(s, WAGEN).pos.y < h - 0.2 || lage(s, LAST).pos.y < h - 0.2 { gas(1.0) } else { bremse() });
        let oben = lage(&s, LAST).pos.y;
        c.note(&format!("{} 11° bergauf, angehalten ({kriecht:.3} m in 8 s) und wieder angefahren: oben bei {oben:.1} m; {f}", art.name()));
        c.check(kriecht < 0.10 && oben > h - 0.4 && f.spalt < 0.06 && f.knick < 8.0 && f.tief > -0.17, || format!("{} bergauf: kriecht {kriecht:.2} m, oben {oben:.1} von {h:.1} m; {f}", art.name()));
        // (down again backwards would fold: the same slope from above, turned round, is the brake test on it)
        let mut f = Fahrt::default();
        let (k, i) = ([WAGEN, LAST].map(|k| p(&s, k).koerper), [WAGEN, LAST].map(|k| lage(&s, k)));
        let mitte = Vec3::new(X, 0.0, i[0].pos.z - 6.0);
        let um = Quat::from_axis_angle(Vec3::Y, PI);
        for (k, l) in k.into_iter().zip(i) {
            let m = s.sim.iso(k).ok_or("iso")?;
            let _ = l;
            s.sim.set_iso(k, Iso::new(mitte + um.rotate(m.pos - mitte), um.mul(m.rot)));
        }
        let mut k = 0;
        while !steil(&s) && k < 60 * 60 {
            fahren(&mut s, 1, &mut f, |_, _| gas(0.6));
            k += 1;
        }
        fahren(&mut s, 60, &mut f, |_, _| gas(0.5));
        let (v, o) = (tempo(&s, WAGEN), lage(&s, WAGEN).pos);
        fahren(&mut s, 60 * 6, &mut f, |_, _| bremse());
        let weg = (lage(&s, WAGEN).pos - o).length();
        c.note(&format!("{} 11° bergab aus {v:.1} m/s voll gebremst: {weg:.1} m; {f}", art.name()));
        c.check(v > 2.0 && weg < v * v / 2.2 + 1.0 && f.spalt < 0.06 && f.knick < 8.0 && tempo(&s, WAGEN) < 0.1, || format!("{} bergab: aus {v:.1} m/s {weg:.1} m; {f}", art.name()));
    }
    Ok(())
}

/// a game on the training area with the two in it, at `a` and looking towards `nach`
pub(crate) fn heide(gel: &Arc<game2_core::munster::Gelaende>, a: [f64; 2], nach: [f64; 2], art: Art, wo: [f64; 3]) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), gel.clone())?;
    let gier = atan2(a[0] - nach[0], a[1] - nach[1]);
    dazu(&mut s, Vec3::new(a[0], 0.0, a[1]), gier, &|x, z| gel.ort(x, z).y + 0.15, art, wo)?;
    Ok(s)
}

/// from the heath along its sandy way, on the road (round the lamp that stands in it before the yard), through the barracks into the workshop
pub(crate) const HEIM: [[f64; 2]; 13] = [[-42.0, 316.0], [-70.0, 400.0], [-58.0, 470.0], [-40.0, 556.0], [-4.0, 632.0], [7.0, 715.0], [9.0, 775.0], [92.0, 815.0], [100.0, 840.0], [100.0, 896.0], [88.0, 902.0], [18.0, 902.0], [7.0, 913.0]];

/// how much further one leans to a side than the ground under it (degrees)
fn schraeg(s: &Spiel, gel: &game2_core::munster::Gelaende, k: usize) -> f64 {
    let (b, l) = (&p(s, k).bau, lage(s, k));
    let h = |x: f64| {
        let q = l.transform_point(Vec3::new(x * b.spur, 0.0, 0.5 * (b.achsen[b.n() - 1] + if k == LAST { b.achsen[1] } else { b.achsen[0] })));
        gel.hoehe(q.x, q.z)
    };
    let x = l.rot.rotate(Vec3::X);
    ((atan2(x.y, sqrt(x.x * x.x + x.z * x.z)) - atan2(h(1.0) - h(-1.0), 2.0 * b.spur)) / GRAD).abs()
}

fn werkstatt(c: &mut Ctx) -> Result<(), String> {
    let gel = crate::app::munster_gelaende();
    for (art, a) in [(Art::SltMammut, [-20.0, 240.0]), (Art::Jeep, [-30.0, 276.0])] {
        let mut s = heide(&gel, a, HEIM[0], art, [5.0, 0.3, 0.05])?;
        let n = art.name();
        // (broken down: its motor is dead, two tyres flat; beside the lorry nobody can help it)
        mit(&mut s, |g, _| {
            g.panzer[LAST].liegenbleiben();
            g.panzer[LAST].schaden.reifen = 0b1000_0001;
        });
        ausklappen(&mut s)?;
        heran(&mut s)?;
        anheben(&mut s)?;
        let mut f = Fahrt::default();
        let (mut k, mut t, mut weg, mut vorher, mut schief) = (0, 0u32, 0.0, lage(&s, WAGEN).pos, 0.0f64);
        while k < HEIM.len() && t < 60 * 400 && f.spalt < 1.0 {
            let l = lage(&s, WAGEN);
            let d = l.rot.inverse_rotate(Vec3::new(HEIM[k][0] - l.pos.x, 0.0, HEIM[k][1] - l.pos.z));
            let eng = k >= 6;
            if sqrt(d.x * d.x + d.z * d.z) < if eng { 5.0 } else { 8.0 } {
                k += 1;
                continue;
            }
            let (w, v) = (atan2(d.x, d.z), tempo(&s, WAGEN));
            let soll = if eng { 4.5 } else { 9.0 } * (1.0 - 0.6 * w.abs().min(1.0));
            fahren(&mut s, 1, &mut f, |_, _| Eingabe { vor: if v < soll { 1.0 } else if v > soll + 1.5 { -0.3 } else { 0.0 }, seite: (-2.5 * w).clamp(-1.0, 1.0), ..ruhe() });
            if t % 600 == 0 && crate::nur_teil().is_some() {
                c.note(&format!("   {} s: Punkt {k}, {:?}, {:.1} m/s, {:.1}°", t / 60, lage(&s, WAGEN).pos, tempo(&s, WAGEN), neigung(&lage(&s, WAGEN))));
            }
            schief = schief.max(schraeg(&s, &gel, WAGEN)).max(schraeg(&s, &gel, LAST));
            weg += (lage(&s, WAGEN).pos - vorher).length();
            vorher = lage(&s, WAGEN).pos;
            t += 1;
        }
        // (before the workshop has it: nobody mended it on the way)
        let unterwegs = (p(&s, LAST).schaden.reifen == 0b1000_0001 && !p(&s, LAST).faehrt(), format!("{:b}, Motor {:.2}, fährt {}, Panne {}", p(&s, LAST).schaden.reifen, p(&s, LAST).teil(|t| t == game2_core::bauart::Teil::Motor), p(&s, LAST).faehrt(), p(&s, LAST).panne));
        // ---- straight on through the lane until the towed one stands in it
        let mut m = 0;
        while lage(&s, LAST).pos.z < 929.0 && m < 60 * 40 && f.spalt < 1.0 {
            let l = lage(&s, WAGEN);
            let d = l.rot.inverse_rotate(Vec3::new(7.0 - l.pos.x, 0.0, 8.0));
            let v = tempo(&s, WAGEN);
            fahren(&mut s, 1, &mut f, |_, _| Eingabe { vor: if v < 2.5 { 0.7 } else { 0.0 }, seite: (-2.5 * atan2(d.x, d.z)).clamp(-1.0, 1.0), ..ruhe() });
            m += 1;
        }
        let q = lage(&s, LAST).pos;
        c.note(&format!("{n} zur Werkstatt: {weg:.0} m in {:.0} s, Punkt {k} von {}, dort bei ({:.1}, {:.1}), höchstens {schief:.1}° schiefer als der Boden; {f}", (t + m) as f64 * DT, HEIM.len(), q.x, q.z));
        if !c.check(k == HEIM.len() && f.spalt < 0.08 && game2_core::kaserne::werkstatt(q.x, q.z).is_some() && schief < 9.0, || format!("{n} zur Werkstatt: Punkt {k}, bei {q:?}; {f}; {}", text(&s))) {
            continue;
        }
        lauf(&mut s, 60, &bremse());
        taste_v(&mut s);
        let ab = warten(&mut s, 30.0, &ruhe(), |s| phase(s) == Phase::Aus);
        c.check(ab.is_some() && s.sim.joints().count() == 0, || format!("{n}: in der Werkstatt nicht abgesetzt: {}", text(&s)));
        let kaputt = |s: &Spiel| p(s, LAST).schaden.reifen != 0 && !p(s, LAST).faehrt();
        c.check(unterwegs.0, || format!("{n}: unterwegs repariert: {}", unterwegs.1));
        lauf(&mut s, 60 * 90, &bremse());
        c.check(!kaputt(&s) && !p(&s, LAST).panne && p(&s, LAST).faehrt(), || format!("{n}: die Werkstatt hat ihn nicht repariert: {:?}", p(&s, LAST).schaden));
    }
    Ok(())
}

fn wracks(c: &mut Ctx) -> Result<(), String> {
    // ---- broken but on its wheels: lifted (its tow is in `schleppen`); burnt out: the reason
    for art in [Art::Jeep, Art::SltMammut, Art::LkwHx] {
        let mut s = hof(art, [6.0, 0.0, 0.0])?;
        mit(&mut s, |g, sim| g.beenden(sim, LAST, Ende::Ausgebrannt, false));
        lauf(&mut s, 60 * 5, &ruhe());
        ausklappen(&mut s)?;
        c.check(anfahrt(&s).is_some_and(|a| a.grund == Some(Nein::Ausgebrannt)), || format!("{} ausgebrannt: {:?}", art.name(), anfahrt(&s)));
        let mut s = hof(art, [6.0, 0.0, 0.0])?;
        mit(&mut s, |g, sim| g.beenden(sim, LAST, Ende::Beschaedigt, false));
        lauf(&mut s, 60 * 5, &ruhe());
        ausklappen(&mut s)?;
        heran(&mut s)?;
        anheben(&mut s)?;
        let v = p(&s, WAGEN).hubarm.as_ref().map_or(0.0, |h| h.gehoben);
        c.check(v > 0.15, || format!("Wrack {}: {v:.2} m gehoben", art.name()));
    }
    Ok(())
}

fn nein(c: &mut Ctx) -> Result<(), String> {
    // ---- each reason; the key does nothing but say it
    let faelle: [(Art, [f64; 3], &str); 10] = [
        (Art::Kranwagen, [3.2, 0.0, 0.0], "Zu schwer"),
        (Art::Leopard, [3.2, 0.0, 0.0], "Ketten"),
        (Art::Feldhaubitze, [3.2, 0.0, 0.0], "Haken"),
        (Art::SltMammut, [3.2, 0.0, 0.30], "schräg"),
        (Art::SltMammut, [3.2, 0.42, 0.0], "daneben"),
        (Art::SltMammut, [5.2, 0.0, 0.0], "weit weg"),
        (Art::SltMammut, [2.5, 0.0, 0.0], "nah"),
        (Art::Jeep, [3.2, 0.0, PI], "Vorderachse"),
        (Art::Stapler, [3.4, 0.0, 0.0], "Gabeln"),
        (Art::Jeep, [14.0, 0.0, 0.0], "steht nichts"),
    ];
    for (art, wo, wort) in faelle {
        // (the arm is let down before the other is there: over it, it would not swing)
        let mut s = hof(art, [wo[0] + 12.0, wo[1], wo[2]])?;
        ausklappen(&mut s)?;
        let (k, i) = (p(&s, LAST).koerper, s.sim.iso(p(&s, LAST).koerper).ok_or("iso")?);
        s.sim.set_iso(k, Iso::new(i.pos - Vec3::new(0.0, 0.0, 12.0), i.rot));
        lauf(&mut s, 60, &bremse());
        let o = lage(&s, LAST);
        taste_v(&mut s);
        let was = text(&s);
        lauf(&mut s, 60 * 6, &bremse());
        c.check(was.contains(wort) && phase(&s) == Phase::Aus && s.sim.joints().count() == 0 && (lage(&s, LAST).pos - o.pos).length() < 0.05, || format!("{} {wo:?}: „{was}“ statt „{wort}“, {:?}, {:?}", art.name(), phase(&s), anfahrt(&s)));
        c.check(anfahrt(&s).is_none_or(|a| !a.passt), || format!("{} {wo:?}: es passt", art.name()));
    }
    // ---- too heavy only through its load; on its side; somebody in it while the fight is on; it is on a hook; it rolls
    let mut s = hof(Art::LkwHx, [3.2, 0.0, 0.0])?;
    c.check(anfahrt(&s).is_some_and(|a| a.passt), || format!("der LKW passt nicht: {:?}", anfahrt(&s)));
    mit(&mut s, |g, _| g.panzer[LAST].am_haken = true);
    c.check(anfahrt(&s).is_some_and(|a| a.grund == Some(Nein::Fest)), || String::from("am Haken des Krans wird er gehoben"));
    mit(&mut s, |g, _| g.panzer[LAST].am_haken = false);
    let (k, i) = (p(&s, LAST).koerper, s.sim.iso(p(&s, LAST).koerper).ok_or("iso")?);
    s.sim.set_iso(k, Iso::new(i.pos + Vec3::Y * 0.4, Quat::from_axis_angle(Vec3::Z, 1.4).mul(i.rot)));
    c.check(anfahrt(&s).is_some_and(|a| a.grund == Some(Nein::Seite)), || format!("auf der Seite: {:?}", anfahrt(&s)));
    // ---- it drives: no arm out, and with it out only at a walking pace; not lifted while it rolls
    let mut s = hof(Art::Jeep, [20.0, 0.0, 0.0])?;
    lauf(&mut s, 60 * 4, &gas(1.0));
    taste_t(&mut s);
    c.check(phase(&s) == Phase::Ein && text(&s).contains("Stand"), || format!("in der Fahrt ausgeklappt: {}", text(&s)));
    lauf(&mut s, 60 * 4, &bremse());
    ausklappen(&mut s)?;
    lauf(&mut s, 60 * 6, &gas(1.0));
    let v = tempo(&s, WAGEN);
    c.check(v > 1.2 && v < 2.6, || format!("mit ausgeklapptem Hubarm fährt er {v:.1} m/s"));
    // ---- a wall behind it: the arm stays in
    let mut s = hof(Art::Jeep, [20.0, 0.0, 0.0])?;
    let z = lage(&s, WAGEN).pos.z + 6.4;
    welt::kiste(&mut s.sim, Vec3::new(X - 3.0, 0.0, z), Vec3::new(X + 3.0, 3.0, z + 0.4));
    lauf(&mut s, 5, &ruhe());
    taste_t(&mut s);
    c.check(phase(&s) == Phase::Ein && text(&s).contains("Platz"), || format!("in die Wand geklappt: {}", text(&s)));
    // ---- the one it reaches for drives off: it gives up
    let mut s = hof(Art::Jeep, [3.2, 0.0, 0.0])?;
    lauf(&mut s, 90, &gas(0.3));
    lauf(&mut s, 60, &bremse());
    ausklappen(&mut s)?;
    heran(&mut s)?;
    taste_v(&mut s);
    lauf(&mut s, 20, &ruhe());
    let k = p(&s, LAST).koerper;
    for _ in 0..90 {
        let i = s.sim.iso(k).ok_or("iso")?;
        s.sim.set_iso(k, Iso::new(i.pos + Vec3::new(0.0, 0.0, 0.02), i.rot));
        s.tick(&ruhe());
    }
    c.check(phase(&s) == Phase::Aus && text(&s).contains("bewegt"), || format!("er greift ins Leere: {:?}, {}", phase(&s), text(&s)));
    Ok(())
}

fn winde(c: &mut Ctx) -> Result<(), String> {
    // ---- a lorry and a tank stuck in a pit whose sides are too steep for them; the winch has them out
    for (art, zustand) in [(Art::LkwHx, None), (Art::SltMammut, Some(Ende::Beschaedigt)), (Art::Bmp2, None)] {
        let n = art.name();
        let mut s = ebene()?;
        // (a slope of 26 degrees up to a level place on which the Bison stands)
        let grad = 26.0;
        let o = Vec3::new(X, 0.0, 200.0);
        let (sn, cs) = physics::math::sincos(grad * GRAD);
        let rot = Quat::from_axis_angle(Vec3::X, grad * GRAD);
        let (lang, h) = (14.0, 14.0 * sn);
        let platte = |halb: Vec3, wo: Iso| RigidBody::fixed(Shape::cuboid(halb), wo).with_layers(welt::EBENE_WELT, u32::MAX);
        s.sim.add(platte(Vec3::new(20.0, 0.5, 0.5 * lang), Iso::new(Vec3::new(X, 0.5 * h, 200.0 - 0.5 * lang * cs) - rot.rotate(Vec3::Y * 0.5), rot))).map_err(|e| format!("{e:?}"))?;
        s.sim.add(platte(Vec3::new(20.0, 0.5, 40.0), Iso::at(Vec3::new(X, h - 0.5, 200.0 - lang * cs - 40.0)))).map_err(|e| format!("{e:?}"))?;
        let a = o + Vec3::new(0.0, h, -lang * cs - 16.0);
        s.panzer_dazu(Art::Bison, (a, 0.0), (a, 0.0));
        let b = Bauart::lesen(art)?;
        let q = o + Vec3::new(0.3, 0.0, b.halb.z + 0.6);
        s.panzer_dazu(art, (q, 0.0), (q, 0.0));
        lauf(&mut s, 150, &ruhe());
        if let Some(e) = zustand {
            mit(&mut s, |g, sim| g.beenden(sim, LAST, e, false));
            lauf(&mut s, 60 * 4, &ruhe());
        }
        s.benutzen("panzer:0");
        lauf(&mut s, 20, &ruhe());
        taste_v(&mut s);
        if !c.check(g(&s).seil == Some((WAGEN, LAST)), || format!("{n}: kein Seil: {}", text(&s))) {
            continue;
        }
        let w0 = lage(&s, WAGEN).pos;
        lauf(&mut s, 60 * 3, &ruhe());
        c.check((lage(&s, LAST).pos.z - q.z).abs() < 0.5, || format!("{n}: das lose Seil zieht schon"));
        taste_v(&mut s);
        let (mut zug, mut schnell, mut t) = (0.0f64, 0.0f64, 0);
        while p(&s, WAGEN).hubarm.as_ref().is_some_and(|h| h.zieht) && t < 60 * 120 {
            s.tick(&ruhe());
            zug = zug.max(p(&s, WAGEN).hubarm.as_ref().map_or(0.0, |h| h.zug));
            schnell = schnell.max(tempo(&s, LAST));
            t += 1;
        }
        let l = lage(&s, LAST).pos;
        c.note(&format!("{n} aus der Grube: in {:.0} s mit höchstens {:.0} kN und {schnell:.2} m/s, der Bison rutscht {:.2} m: „{}“", t as f64 * DT, zug / 1000.0, (lage(&s, WAGEN).pos - w0).length(), text(&s)));
        c.check(l.y > h - 0.6 && text(&s).contains("Heck") && (lage(&s, WAGEN).pos - w0).length() < 0.6 && schnell < 1.6, || format!("{n}: nicht heraus: {l:?} von {h:.1} m, {}", text(&s)));
        taste_t(&mut s);
        c.check(g(&s).seil.is_none() && text(&s).contains("ausgehängt"), || format!("{n}: das Seil bleibt dran: {}", text(&s)));
    }
    // ---- nothing in reach; one that is held fast: it gives up and says so
    let mut s = hof(Art::Jeep, [45.0, 0.0, 0.0])?;
    taste_v(&mut s);
    c.check(g(&s).seil.is_none() && text(&s).contains("reicht"), || format!("45 m weit: {}", text(&s)));
    let mut s = hof(Art::LkwHx, [14.0, 0.0, 0.0])?;
    let z = lage(&s, LAST).transform_point(Vec3::new(0.0, 0.0, p(&s, LAST).bau.mitte.z + p(&s, LAST).bau.halb.z)).z;
    for x in [-1.0, 1.0] {
        welt::kiste(&mut s.sim, Vec3::new(X + x - 0.3, 0.0, z - 0.7), Vec3::new(X + x + 0.3, 2.5, z - 0.1));
    }
    taste_v(&mut s);
    taste_v(&mut s);
    c.check(p(&s, WAGEN).hubarm.as_ref().is_some_and(|h| h.zieht), || format!("sie zieht nicht: {}", text(&s)));
    let t = warten(&mut s, 60.0, &ruhe(), |s| p(s, WAGEN).hubarm.as_ref().is_some_and(|h| !h.zieht));
    c.check(t.is_some() && text(&s).contains("schafft es nicht"), || format!("gegen die Mauer: {t:?}, {}, {:?}, bei {:.2} von {z:.2}", text(&s), p(&s, WAGEN).hubarm, lage(&s, LAST).pos.z));
    Ok(())
}

fn kran(c: &mut Ctx) -> Result<(), String> {
    let mut s = hof(Art::Jeep, [30.0, 0.0, 0.0])?;
    let (turm, rohr) = (p(&s, WAGEN).turm, p(&s, WAGEN).rohr);
    c.check((turm / GRAD - 90.0).abs() < 0.01 && rohr.abs() < 0.01, || format!("in der Fahrt liegt der Kran bei {:.0}°, {:.0}°", turm / GRAD, rohr / GRAD));
    // ---- with the arm out the pads stay up
    ausklappen(&mut s)?;
    taste_b(&mut s);
    c.check(p(&s, WAGEN).kran.as_ref().is_some_and(|k| !k.stuetzt) && text(&s).contains("Hubarm"), || format!("mit ausgeklapptem Hubarm abgestützt: {}", text(&s)));
    taste_t(&mut s);
    warten(&mut s, 30.0, &ruhe(), |s| phase(s) == Phase::Ein && liegt(s)).ok_or("klappt nicht ein")?;
    taste_b(&mut s);
    warten(&mut s, 40.0, &ruhe(), |s| p(s, WAGEN).kran.as_ref().is_some_and(|k| k.bereit())).ok_or_else(|| format!("er stützt sich nicht ab: {}", text(&s)))?;
    taste_t(&mut s);
    c.check(phase(&s) == Phase::Ein && text(&s).contains("Kran"), || format!("abgestützt den Hubarm ausgeklappt: {}", text(&s)));
    // ---- low it turns only between the cab and the body
    mit(&mut s, |g, _| g.panzer[WAGEN].platz = Platz::Richtschuetze);
    let mut grad = [0.0; 2];
    for (k, seite) in [1.0, -1.0].into_iter().enumerate() {
        lauf(&mut s, 60 * 14, &Eingabe { seite, ..ruhe() });
        grad[k] = p(&s, WAGEN).turm / GRAD;
    }
    c.check(grad[0] > 59.0 && grad[0] < 75.0 && grad[1] < 121.0 && grad[1] > 100.0, || format!("tief dreht er von {:.0}° bis {:.0}°", grad[0], grad[1]));
    // ---- up, round over the cab, out; it folds itself back
    lauf(&mut s, 60 * 8, &Eingabe { vor: 1.0, ..ruhe() });
    lauf(&mut s, 60 * 12, &Eingabe { seite: 1.0, ..ruhe() });
    lauf(&mut s, 60 * 3, &Eingabe { kran: [1.0, 0.0], ..ruhe() });
    let w = p(&s, WAGEN).turm / GRAD;
    c.check(w < 50.0, || format!("oben dreht er nicht über die Kabine: {w:.0}°"));
    taste_b(&mut s);
    let mut tief = f64::INFINITY;
    let mut n = 0;
    while p(&s, WAGEN).kran_haelt() && n < 60 * 90 {
        s.tick(&ruhe());
        let q = p(&s, WAGEN);
        if (q.turm / GRAD) < 58.0 {
            tief = tief.min(q.rohr / GRAD);
        }
        n += 1;
    }
    let q = p(&s, WAGEN);
    c.note(&format!("der Kran packt in {:.0} s ein, über der Kabine mindestens {tief:.0}° hoch", n as f64 * DT));
    c.check(!q.kran_haelt() && (q.turm / GRAD - 90.0).abs() < 0.01 && q.rohr.abs() < 0.001 && tief > 27.5, || format!("eingepackt liegt er bei {:.1}°, {:.1}°, tief {tief:.0}°: {}", q.turm / GRAD, q.rohr / GRAD, text(&s)));
    Ok(())
}

fn schaden(c: &mut Ctx) -> Result<(), String> {
    // ---- the lorry lost, the towed one lost
    for (k, ende) in [(WAGEN, Ende::Beschaedigt), (WAGEN, Ende::Ausgebrannt), (LAST, Ende::Ausgebrannt)] {
        let mut s = aufnehmen(Art::LkwHx, None)?;
        lauf(&mut s, 60 * 5, &gas(1.0));
        mit(&mut s, |g, sim| g.beenden(sim, k, ende, false));
        lauf(&mut s, 60 * 12, &ruhe());
        c.check(s.sim.joints().count() == usize::from(k == LAST) && [WAGEN, LAST].iter().all(|&i| tempo(&s, i) < 0.1 && neigung(&lage(&s, i)) < 6.0), || format!("{k} {ende:?}: {} Gelenke, {:.2} und {:.2} m/s", s.sim.joints().count(), tempo(&s, WAGEN), tempo(&s, LAST)));
    }
    // ---- the fight: what the player tows stays; the reset puts all up again
    let mut s = aufnehmen(Art::SltMammut, None)?;
    s.tick(&Eingabe { gefecht: true, ..ruhe() });
    lauf(&mut s, 60, &ruhe());
    c.check(phase(&s) == Phase::Traegt && sitz(&s).0 < 0.03, || format!("das Gefecht nimmt ihm die Last weg: {:?}", phase(&s)));
    s.tick(&Eingabe { zuruecksetzen: true, ..ruhe() });
    lauf(&mut s, 200, &ruhe());
    c.check(s.sim.joints().count() == 0 && phase(&s) == Phase::Ein && p(&s, WAGEN).hubarm.as_ref().is_some_and(|h| h.an.is_none()), || format!("nach dem Aufstellen: {:?}, {} Gelenke", phase(&s), s.sim.joints().count()));
    // ---- left alone on a slope with its load: both stay
    let mut s = aufnehmen(Art::Jeep, None)?;
    let z = lage(&s, WAGEN).pos.z - 30.0;
    rampe(&mut s, z, 9.0, 60.0)?;
    let mut n = 0;
    while neigung(&lage(&s, LAST)) < 6.0 && n < 60 * 40 {
        s.tick(&gas(0.7));
        n += 1;
    }
    lauf(&mut s, 60 * 4, &bremse());
    s.tick(&Eingabe { benutzen: true, ..ruhe() });
    lauf(&mut s, 60 * 8, &ruhe());
    let o = [WAGEN, LAST].map(|k| lage(&s, k).pos);
    lauf(&mut s, 60 * 20, &ruhe());
    let weg = [WAGEN, LAST].map(|k| (lage(&s, k).pos - o[k]).length());
    c.check(g(&s).mein().is_none_or(|_| s.modus == game2_core::spiel::Modus::ZuFuss) && phase(&s) == Phase::Traegt && weg.iter().all(|w| *w < 0.05), || format!("allein am Hang: {weg:?} m in 20 s, {:?}", phase(&s)));
    Ok(())
}

fn gleich(c: &mut Ctx) -> Result<(), String> {
    let mut werte = Vec::new();
    for _ in 0..2 {
        let mut s = aufnehmen(Art::SltMammut, None)?;
        lauf(&mut s, 60 * 8, &gas(1.0));
        lauf(&mut s, 60 * 5, &Eingabe { vor: 0.5, seite: -0.7, ..ruhe() });
        lauf(&mut s, 60 * 2, &bremse());
        werte.push([WAGEN, LAST].map(|k| { let l = lage(&s, k); [l.pos.x, l.pos.y, l.pos.z, l.rot.x, l.rot.y, l.rot.z].map(f64::to_bits) }));
    }
    c.check(werte[0] == werte[1], || String::from("zwei Läufe, zwei Ergebnisse"));
    // (FNV-1a over all of it: the same on every target)
    let summe = werte[0].iter().flatten().fold(0xcbf2_9ce4_8422_2325_u64, |h, x| (h ^ x).wrapping_mul(0x0100_0000_01b3));
    c.note(&format!("nach dem Schleppen: {summe:#018x}"));
    Ok(())
}
