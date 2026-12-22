// t_container -- (Munster) game2 --test container: containers and flat racks, the hook lorry that takes them up and puts them down, without a
// window, driven by the game's own input
//
//   geometrie   the arm's sums; the whole way is smooth, its ends are where they belong
//   hundert     up and down a hundred times: to the last bit where it was; the lorry too
//   fahren      up, away, down somewhere else, up again; driving with it on: its weight, its shape
//   schief      come up askew, too near, too far: it works or says what is missing
//   hang        on slopes, across them, on a bump: level on its feet, or "zu steil"
//   stehen      it stands for minutes, beside blasts, with a lorry driving against it
//   umkehren    stopped and turned round at any time: the same end
//   im_weg      a man, a vehicle, a post, a load where it goes: it waits, and goes on
//   pritsche    pallets on a rack: tied down they stay, loose they slide
//   wrack       the lorry blows up on the way
//   tueren      the doors, somebody in them; its room; what is in it; by hand on foot
//   speichern   saved and loaded at any time, into this game and into a new one: it goes on to the same end
//   beschuss    shells and blasts at one that stands, that is carried, that hangs

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::container::{schief as neigung, Halt, BUEGEL_ORT, CONTAINER, FUSS, LADEPRITSCHE, LANG};
use game2_core::hakenlader::{Hakenstand, SEITE, WINKEL};
use game2_core::spiel::{Eingabe, Spiel, DT};
use physics::{Iso, Quat, RigidBody, Shape, Vec3};

use crate::t_jet::NICHTS;
use crate::t_panzer::{lage, lauf, p};
use crate::Ctx;

pub const X0: f64 = 60_000.0;
const V: Eingabe = Eingabe { kuppeln: true, ..NICHTS };
const B: Eingabe = Eingabe { arbeit: true, ..NICHTS };

/// what the hook lorry says
const ANSAGEN: [&str; 24] = [
    "Darauf steht noch einer.",
    "Da ist noch jemand drin.",
    "Zu schwer für diesen Wagen.",
    "Erst anhalten.",
    "Angehalten.",
    "Weiter.",
    "Umgekehrt.",
    "Abgesetzt.",
    "Verriegelt.",
    "Hinter dem Wagen steht nichts, was der Haken greifen kann.",
    "Der Haken kommt nicht an den Bügel.",
    "Der Haken nimmt auf …",
    "Der Haken setzt ab …",
    "Achtung: Die Paletten sind nicht verzurrt. B kehrt um.",
    "Der Haken arbeitet: V hält an, B kehrt um.",
    "Die Paletten sind verzurrt.",
    "Die Paletten sind losgebunden.",
    "Hier ist keine Ladepritsche zum Verzurren.",
    game2_core::container::STEIL,
    game2_core::container::JEMAND,
    game2_core::container::AUFSATZ,
    game2_core::container::FAHRZEUG,
    game2_core::container::LAST,
    game2_core::container::ETWAS,
];

type Gruppe = (&'static str, fn(&mut Ctx) -> Result<(), String>);
const GRUPPEN: [Gruppe; 13] = [
    ("geometrie", geometrie),
    ("hundert", hundert),
    ("fahren", fahren),
    ("schief", schief),
    ("hang", hang),
    ("stehen", stehen),
    ("umkehren", umkehren),
    ("im_weg", im_weg),
    ("pritsche", pritsche),
    ("wrack", wrack),
    ("tueren", tueren),
    ("speichern", speichern),
    ("beschuss", beschuss),
];

pub fn run(c: &mut Ctx) {
    einige(c, &[]);
}

/// those with these names, or all
pub fn einige(c: &mut Ctx, nur: &[&str]) {
    for (n, f) in GRUPPEN.iter().filter(|g| nur.is_empty() || nur.contains(&g.0)) {
        if let Err(e) = f(c) {
            c.check(false, || format!("{n}: {e}"));
        }
    }
}

// ---- a plain, a lorry on it looking to -z, the player in it

pub fn mit_lkw(art: Art, ort: Vec3, gier: f64) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    game2_core::welt::kiste(&mut s.sim, Vec3::new(X0 - 300.0, -1.0, -300.0), Vec3::new(X0 + 300.0, 0.0, 300.0));
    einsteigen(&mut s, art, ort, gier);
    Ok(s)
}

fn einsteigen(s: &mut Spiel, art: Art, ort: Vec3, gier: f64) {
    s.panzer_dazu(art, (ort, gier), (ort, gier));
    lauf(s, 60, &NICHTS);
    s.benutzen("panzer:0");
    lauf(s, 60, &NICHTS);
}

/// one behind a lorry that looks to -z at (X0, z): its hook bar so far behind the tail, so far to the side, turned so far
pub fn dahinter(s: &mut Spiel, sorte: usize, inhalt: usize, weit: f64, seite: f64, um: f64) -> usize {
    let l = lage(s);
    let heck = p(s).bau.hakenarm.as_ref().map_or(0.0, |h| h.walze[1]);
    let rot = l.rot.mul(Quat::from_axis_angle(Vec3::Y, um));
    let buegel = l.transform_point(Vec3::new(seite, 0.0, heck - weit));
    let ort = buegel - rot.rotate(Vec3::new(0.0, 0.0, BUEGEL_ORT.z));
    let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
    g.aufsaetze.dazu(&mut s.sim, sorte, inhalt, Vec3::new(ort.x, 0.0, ort.z), game2_core::container::gier(rot))
}

pub fn halt(s: &Spiel, n: usize) -> Halt {
    s.gefecht.as_ref().map_or(Halt::Frei, |g| g.aufsaetze.alle[n].halt)
}

pub fn wo(s: &Spiel, n: usize) -> Iso {
    s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.aufsaetze.alle[n].lage)
}

fn fuesse(s: &Spiel, n: usize) -> [f64; 4] {
    s.gefecht.as_ref().map_or([0.0; 4], |g| g.aufsaetze.alle[n].fuesse)
}

pub fn stand(s: &Spiel) -> Option<Hakenstand> {
    s.gefecht.as_ref().and_then(|g| g.hakenstand(&s.sim))
}

fn ansage(s: &mut Spiel) -> &'static str {
    s.meldung.take().map_or("", |m| ANSAGEN.iter().copied().find(|a| *a == m.text).unwrap_or("?"))
}

/// at work just now
fn geht(s: &Spiel) -> bool {
    s.gefecht.as_ref().is_some_and(|g| g.haken_arbeitet(g.mein))
}

/// until the hook has done its work, or so many seconds -> whether it has
fn fertig(s: &mut Spiel, sekunden: u32) -> bool {
    for _ in 0..sekunden * 60 {
        if !geht(s) {
            return true;
        }
        s.tick(&NICHTS);
    }
    !geht(s)
}

/// the key, then until it has done
pub fn auf_oder_ab(s: &mut Spiel) -> bool {
    s.tick(&V);
    geht(s) && fertig(s, 70)
}

/// straight on until its middle is so far on
pub fn weiter(s: &mut Spiel, weg: f64, v: f64, seite: f64) {
    let a = lage(s).pos;
    for _ in 0..60 * 60 {
        if (lage(s).pos - a).length() > weg {
            break;
        }
        let t = p(s).tempo(&s.sim);
        s.tick(&Eingabe { vor: if (v - t) * v.signum() > 0.0 { v.signum() } else { 0.0 }, seite, ..NICHTS });
    }
    for _ in 0..240 {
        s.tick(&Eingabe { bremse: true, ..NICHTS });
        if p(s).tempo(&s.sim).abs() < 0.02 {
            break;
        }
    }
    lauf(s, 40, &NICHTS);
}

/// how two poses differ (m, degrees)
fn ab(a: &Iso, b: &Iso) -> (f64, f64) {
    ((a.pos - b.pos).length(), a.rot.conjugate().mul(b.rot).to_scaled_axis().length().to_degrees())
}

/// how far its corners are over the ground they stand on, without their feet: the least, the most
fn luft(s: &Spiel, n: usize) -> (f64, f64) {
    let (l, f) = (wo(s, n), fuesse(s, n));
    let g = s.gefecht.as_ref().unwrap_or_else(|| unreachable!());
    let mut v = (f64::INFINITY, f64::NEG_INFINITY);
    for (k, f) in f.iter().enumerate() {
        let (x, z) = (if k & 1 == 0 { 1.085 } else { -1.085 }, if k & 2 == 0 { 2.880 } else { -2.880 });
        let q = l.transform_point(Vec3::new(x, -f, z));
        let y = g.aufsaetze.boden(&s.sim, q + Vec3::new(0.0, 1.0, 0.0), 3.0).unwrap_or(-9.0);
        v = (v.0.min(q.y - y), v.1.max(q.y - y));
    }
    v
}

fn geometrie(c: &mut Ctx) -> Result<(), String> {
    let b = game2_core::bauart::Bauart::lesen(Art::ContainerLkw)?;
    let h = b.hakenarm.as_ref().ok_or("kein Hakenarm")?;
    let [y, z] = b.auflage.ok_or("keine Auflage")?;
    let r = h.haken(0.0, 0.0);
    c.check((r[0] - y - BUEGEL_ORT.y).abs() < 1e-9 && (r[1] - z - BUEGEL_ORT.z).abs() < 1e-9, || format!("in Ruhe steht der Haken bei {r:?}, der Bügel woanders"));
    let mut weit = 0.0f64;
    for i in 0..60 {
        for k in 0..12 {
            let (a, s) = (0.05 + 0.045 * i as f64, -0.7 + 0.09 * k as f64);
            let [a2, s2] = h.stellung(h.haken(a, s));
            weit = weit.max((a - a2).abs()).max((s - s2).abs());
        }
    }
    c.check(weit < 1e-9, || format!("Stellung und Haken: {weit:e} auseinander"));
    // ---- the way up, tick by tick: nothing jumps
    for sorte in [CONTAINER, LADEPRITSCHE] {
        let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
        let n = dahinter(&mut s, sorte, 0, 1.6, 0.0, 0.0);
        let start = wo(&s, n);
        lauf(&mut s, 30, &NICHTS);
        s.tick(&V);
        c.check(geht(&s), || format!("{sorte}: er fängt nicht an: {:?}, {:?}", stand(&s), s.gefecht.as_ref().and_then(|g| g.ansage)));
        let (mut vor, mut wagen) = (wo(&s, n), lage(&s));
        let (mut schritt, mut ruck, mut steil, mut tief, mut sinkt, mut takte) = (0.0f64, 0.0f64, 0.0f64, f64::INFINITY, 0.0f64, 0);
        let mut v0 = Vec3::ZERO;
        let mut wann = 0.0;
        let mut spur = Vec::new();
        while takte < 60 * 70 {
            s.tick(&NICHTS);
            takte += 1;
            if !geht(&s) {
                break;
            }
            let (i, w) = (wo(&s, n), lage(&s));
            let v = (i.pos - vor.pos) * (1.0 / DT);
            schritt = schritt.max(ab(&i, &vor).0);
            if (v - v0).length() / DT > ruck {
                ruck = (v - v0).length() / DT;
                wann = takte as f64 * DT;
            }
            steil = steil.max(neigung(i.rot).to_degrees());
            tief = tief.min(i.transform_point(Vec3::new(0.0, 0.0, -LANG)).y).min(i.transform_point(Vec3::new(0.0, 0.0, LANG)).y);
            sinkt = sinkt.max(ab(&w, &wagen).0);
            (vor, wagen, v0) = (i, w, v);
            if takte % 120 == 0 {
                spur.push(format!("{:.0}s {:.0}° {:.2}", takte as f64 * DT, neigung(i.rot).to_degrees(), lage(&s).inverse_transform_point(i.pos).z));
            }
        }
        let soll = lage(&s).mul(&Iso::at(Vec3::new(0.0, y, z)));
        let d = ab(&wo(&s, n), &soll);
        c.check(halt(&s, n) == Halt::Fahrzeug { k: 0 } && d.0 < 1e-9 && d.1 < 1e-6, || format!("{sorte}: oben {:?}, {d:?} neben seinem Platz", halt(&s, n)));
        c.check(schritt < 0.030 && ruck < 4.0, || format!("{sorte}: ein Takt {:.0} mm, Beschleunigung {ruck:.1} m/s² bei {wann:.2} s", 1000.0 * schritt));
        c.check(steil > 30.0 && steil < 42.0 && tief > -0.02, || format!("{sorte}: Kippwinkel {steil:.1} Grad, tiefste Ecke {tief:.3} m"));
        c.check(sinkt < 0.006, || format!("{sorte}: der Wagen selbst springt um {:.1} mm", 1000.0 * sinkt));
        c.note(&format!("{}: {:.1} s hinauf, bis {steil:.1} Grad; {}", ["Container", "Ladepritsche"][sorte], takte as f64 * DT, spur.join(", ")));
        // ---- held for a while longer it does not jump when it is let go
        let l = lage(&s);
        lauf(&mut s, 120, &NICHTS);
        let d = ab(&l, &lage(&s));
        c.check(d.0 < 0.015 && d.1 < 0.25, || format!("{sorte}: losgelassen sinkt der Wagen um {:.0} mm, {:.2} Grad", 1000.0 * d.0, d.1));
        // ---- and down again
        c.check(auf_oder_ab(&mut s), || format!("{sorte}: er setzt nicht ab: {}", s.gefecht.as_ref().and_then(|g| g.ansage).unwrap_or("")));
        let d = ab(&wo(&s, n), &start);
        c.check(halt(&s, n) == (Halt::Steht { auf: None }) && d.0 == 0.0 && d.1 == 0.0, || format!("{sorte}: unten {:?}, {d:?} neben dem alten Platz", halt(&s, n)));
    }
    Ok(())
}

fn hundert(c: &mut Ctx) -> Result<(), String> {
    let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
    let n = dahinter(&mut s, CONTAINER, 1, 1.7, 0.13, 0.05);
    let (start, wagen) = (wo(&s, n), lage(&s));
    lauf(&mut s, 30, &NICHTS);
    let mut weit = 0.0f64;
    for i in 0..100 {
        if !auf_oder_ab(&mut s) || halt(&s, n) != (Halt::Fahrzeug { k: 0 }) {
            c.check(false, || format!("hundert: beim {}. Mal hinauf: {:?}", i + 1, stand(&s)));
            return Ok(());
        }
        lauf(&mut s, 20 + (i * 7) % 90, &NICHTS);
        if !auf_oder_ab(&mut s) || halt(&s, n) != (Halt::Steht { auf: None }) {
            c.check(false, || format!("hundert: beim {}. Mal hinunter: {:?}", i + 1, stand(&s)));
            return Ok(());
        }
        lauf(&mut s, 20 + (i * 11) % 90, &NICHTS);
        let d = wo(&s, n);
        if d != start {
            c.check(false, || format!("hundert: nach {} Malen {:?} neben seinem Platz", i + 1, ab(&d, &start)));
            return Ok(());
        }
        weit = weit.max(ab(&lage(&s), &wagen).0);
    }
    c.check(weit < 0.05, || format!("hundert: der Wagen wandert dabei {:.0} mm", 1000.0 * weit));
    c.note(&format!("hundertmal auf und ab: auf das letzte Bit am Platz, der Wagen {:.1} mm", 1000.0 * weit));
    Ok(())
}

fn fahren(c: &mut Ctx) -> Result<(), String> {
    for (sorte, inhalt) in [(CONTAINER, 0), (CONTAINER, 1), (LADEPRITSCHE, 0)] {
        let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
        let n = dahinter(&mut s, sorte, inhalt, 1.7, -0.1, -0.03);
        lauf(&mut s, 30, &NICHTS);
        let leer = s.sim.mass(p(&s).koerper).map_or(0.0, |m| m.mass);
        let auf = auf_oder_ab(&mut s);
        let voll = s.sim.mass(p(&s).koerper).map_or(0.0, |m| m.mass);
        let last = s.gefecht.as_ref().map_or(0.0, |g| g.aufsaetze.alle[n].masse());
        c.check(auf && (voll - leer - last).abs() < 1e-6, || format!("{sorte}/{inhalt}: mit {last} kg wiegt der Wagen {leer} -> {voll}"));
        for i in 0..4 {
            // ---- out of the bend as fast as it goes: it stays on its wheels, the load where it is
            weiter(&mut s, 45.0, 9.0, 0.0);
            weiter(&mut s, 40.0, 9.0, if i % 2 == 0 { 1.0 } else { -1.0 });
            let l = lage(&s);
            c.check(neigung(l.rot).to_degrees() < 3.0 && l.pos.y.abs() < 0.25, || format!("{sorte}/{inhalt}: nach der Kurve {:.1} Grad schief", neigung(l.rot).to_degrees()));
            // ---- down
            let ab_ = auf_oder_ab(&mut s);
            let (i, u) = (wo(&s, n), luft(&s, n));
            c.check(ab_ && halt(&s, n) == (Halt::Steht { auf: None }), || format!("{sorte}/{inhalt}: er setzt nicht ab: {:?}", stand(&s)));
            c.check(neigung(i.rot) < 1e-9 && u.0.abs() < 1e-3 && u.1.abs() < 1e-3, || format!("{sorte}/{inhalt}: steht {:e} rad schief, {u:?} m über dem Boden", neigung(i.rot)));
            let q = lage(&s).inv_mul(&i);
            c.check(q.pos.x.abs() < 0.02 && game2_core::container::gier(q.rot).abs() < 0.01, || format!("{sorte}/{inhalt}: steht {:.3} m neben der Spur, {:.2} Grad verdreht", q.pos.x, game2_core::container::gier(q.rot).to_degrees()));
            // ---- away from it, back to it, up again
            weiter(&mut s, 6.0, 3.0, 0.0);
            c.check(wo(&s, n) == i, || format!("{sorte}/{inhalt}: beim Wegfahren bewegt er sich"));
            weiter(&mut s, 6.0, -2.0, 0.0);
            for _ in 0..12 {
                match stand(&s) {
                    Some(Hakenstand::Vor { fehlt, geht: false, .. }) if fehlt.weit > 0.0 => weiter(&mut s, fehlt.weit.min(0.5), -0.8, 0.0),
                    Some(Hakenstand::Vor { fehlt, geht: false, .. }) if fehlt.weit < 0.0 => weiter(&mut s, 0.3, 0.8, 0.0),
                    _ => break,
                }
            }
            c.check(auf_oder_ab(&mut s) && halt(&s, n) == (Halt::Fahrzeug { k: 0 }), || format!("{sorte}/{inhalt}: er nimmt ihn nicht wieder auf: {:?}", stand(&s)));
        }
        // ---- its shape is the load's too: a beam over the road, higher than the cab, stops it
        let l = lage(&s);
        let o = l.transform_point(Vec3::new(0.0, 3.55, 20.0));
        let _ = s.sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(4.0, 0.25, 0.3)), Iso::new(o, l.rot)).with_layers(game2_core::welt::EBENE_WELT, u32::MAX));
        for _ in 0..60 * 9 {
            let vor = if p(&s).tempo(&s.sim) < 4.0 { 1.0 } else { 0.0 };
            s.tick(&Eingabe { vor, ..NICHTS });
        }
        let q = l.inverse_transform_point(lage(&s).pos).z;
        c.check((q < 21.0) == (sorte == CONTAINER), || format!("{sorte}/{inhalt}: unter einem Balken in 3,3 m Höhe kommt er {q:.1} m weit"));
    }
    Ok(())
}

fn schief(c: &mut Ctx) -> Result<(), String> {
    // ---- everywhere within its reach it works, and it ends straight on the frame
    let mut n_gut = 0;
    for (i, (weit, seite, um)) in [(1.35, 0.0, 0.0), (2.1, 0.0, 0.0), (1.4, 0.26, 0.0), (1.4, -0.26, 0.0), (1.5, 0.0, 0.165), (1.5, 0.0, -0.165), (1.35, 0.2, -0.15), (2.0, -0.2, 0.15), (2.0, 0.2, 0.15)].into_iter().enumerate() {
        let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
        let n = dahinter(&mut s, i % 2, 0, weit, seite, um);
        lauf(&mut s, 30, &NICHTS);
        let start = wo(&s, n);
        let gut = matches!(stand(&s), Some(Hakenstand::Vor { geht: true, .. })) && auf_oder_ab(&mut s) && halt(&s, n) == (Halt::Fahrzeug { k: 0 });
        c.check(gut, || format!("schief: {weit} m, {seite} m daneben, {:.0} Grad: {:?}", um.to_degrees(), stand(&s)));
        let [y, z] = p(&s).bau.auflage.unwrap_or_default();
        let d = ab(&wo(&s, n), &lage(&s).mul(&Iso::at(Vec3::new(0.0, y, z))));
        c.check(d.0 < 1e-9 && d.1 < 1e-6, || format!("schief: {weit}/{seite}/{um}: er liegt {d:?} neben dem Rahmen"));
        c.check(auf_oder_ab(&mut s) && wo(&s, n) == start, || format!("schief: {weit}/{seite}/{um}: zurück am alten Platz ist er nicht"));
        n_gut += i32::from(gut);
    }
    // ---- outside it says what is missing, and does nothing
    for (weit, seite, um, was) in [(0.55, 0.0, 0.0, 'n'), (2.6, 0.0, 0.0, 'w'), (6.0, 0.0, 0.0, 'w'), (1.5, SEITE + 0.05, 0.0, 's'), (1.5, -SEITE - 0.05, 0.0, 's'), (1.5, 0.0, WINKEL + 0.03, 'd'), (1.5, 0.0, -WINKEL - 0.03, 'd')] {
        let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
        let n = dahinter(&mut s, CONTAINER, 0, weit, seite, um);
        lauf(&mut s, 30, &NICHTS);
        let start = wo(&s, n);
        let sagt = match stand(&s) {
            Some(Hakenstand::Vor { geht: false, fehlt, .. }) => match was {
                'n' => fehlt.weit < 0.0,
                'w' => fehlt.weit > 0.0,
                's' => fehlt.seite * seite > 0.0 && fehlt.seite.abs() > SEITE,
                _ => fehlt.winkel * um > 0.0 && fehlt.winkel.abs() > WINKEL,
            },
            _ => false,
        };
        c.check(sagt, || format!("schief: {weit}/{seite}/{um}: er sagt {:?}", stand(&s)));
        s.tick(&V);
        c.check(!geht(&s) && !ansage(&mut s).is_empty(), || format!("schief: {weit}/{seite}/{um}: er fängt trotzdem an"));
        lauf(&mut s, 60, &NICHTS);
        c.check(wo(&s, n) == start, || format!("schief: {weit}/{seite}/{um}: der Container bewegt sich"));
    }
    c.note(&format!("schief herangefahren: {n_gut} von 9 innerhalb der Grenzen"));
    Ok(())
}

/// a plain tilted by so much (radians: down to the front of a lorry looking to -z, down to its left), a lorry on it
fn am_hang(laengs: f64, quer: f64) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    let rot = Quat::from_axis_angle(Vec3::X, -laengs).mul(Quat::from_axis_angle(Vec3::Z, quer));
    let k = RigidBody::fixed(Shape::cuboid(Vec3::new(200.0, 1.0, 200.0)), Iso::new(Vec3::new(X0, 0.0, 0.0) - rot.rotate(Vec3::Y), rot));
    s.sim.add(k.with_layers(game2_core::welt::EBENE_WELT, u32::MAX)).map_err(|_| String::from("der Hang"))?;
    einsteigen(&mut s, Art::ContainerLkw, Vec3::new(X0, 0.2, 0.0), 0.0);
    lauf(&mut s, 120, &NICHTS);
    Ok(s)
}

fn hang(c: &mut Ctx) -> Result<(), String> {
    const G: f64 = core::f64::consts::PI / 180.0;
    let mut spur = Vec::new();
    for (laengs, quer, geht_) in [(1.0, 0.0, true), (-2.0, 0.0, true), (0.0, 2.0, true), (4.0, 0.0, true), (-4.0, 0.0, true), (0.0, -5.0, true), (3.0, 3.0, true), (-3.0, 2.0, true), (9.0, 0.0, false), (-9.0, 0.0, false), (7.0, 7.0, false)] {
        let mut s = am_hang(laengs * G, quer * G)?;
        // ---- one stands behind it, level, up with it
        let l = lage(&s);
        let ort = l.transform_point(Vec3::new(0.0, 0.0, -4.62 - 1.6 - BUEGEL_ORT.z));
        let n = {
            let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
            g.aufsaetze.dazu(&mut s.sim, CONTAINER, 0, ort, game2_core::container::gier(l.rot))
        };
        lauf(&mut s, 30, &NICHTS);
        if !geht_ {
            // (put there by hand it stands as the ground is; the hook lorry does not take it from so steep a place)
            continue;
        }
        let u = luft(&s, n);
        c.check(neigung(wo(&s, n).rot) < 1e-9 && u.0.abs() < 4.1e-3 && u.1.abs() < 4.1e-3, || format!("Hang {laengs}/{quer}: er steht {:.2} Grad schief, die Füße {u:?} m über dem Boden", neigung(wo(&s, n).rot).to_degrees()));
        let start = wo(&s, n);
        c.check(auf_oder_ab(&mut s) && halt(&s, n) == (Halt::Fahrzeug { k: 0 }), || format!("Hang {laengs}/{quer}: hinauf: {:?}", stand(&s)));
        // ---- a little on, down somewhere else on it
        weiter(&mut s, 8.0, 3.0, 0.0);
        let vorher = lage(&s);
        c.check(auf_oder_ab(&mut s) && halt(&s, n) == (Halt::Steht { auf: None }), || format!("Hang {laengs}/{quer}: hinunter: {:?} {}", stand(&s), ansage(&mut s)));
        let (i, u, f) = (wo(&s, n), luft(&s, n), fuesse(&s, n));
        c.check(neigung(i.rot) < 1e-9 && u.0.abs() < 4.1e-3 && u.1.abs() < 4.1e-3 && f.iter().all(|f| *f <= FUSS), || format!("Hang {laengs}/{quer}: er steht {:.2} Grad schief, die Füße {u:?} über dem Boden, {f:?}", neigung(i.rot).to_degrees()));
        c.check((i.pos - start.pos).length() > 6.0, || format!("Hang {laengs}/{quer}: er steht wieder am alten Platz"));
        let d = ab(&lage(&s), &vorher);
        c.check(d.0 < 0.15, || format!("Hang {laengs}/{quer}: der Wagen rutscht dabei {:.2} m", d.0));
        // ---- a minute later it still stands there
        lauf(&mut s, 60 * 60, &NICHTS);
        c.check(wo(&s, n) == i, || format!("Hang {laengs}/{quer}: nach einer Minute {:?} weiter", ab(&wo(&s, n), &i)));
        spur.push(format!("{laengs}/{quer}: Füße bis {:.2}", f.iter().fold(0.0f64, |a, b| a.max(*b))));
    }
    c.note(&spur.join(", "));
    // ---- from level ground backwards to a slope that is too steep: it says so and keeps it
    for (steil, soll) in [(4.0, true), (12.0, false)] {
        let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
        let n = dahinter(&mut s, CONTAINER, 0, 1.6, 0.0, 0.0);
        lauf(&mut s, 30, &NICHTS);
        let auf = auf_oder_ab(&mut s);
        let rot = Quat::from_axis_angle(Vec3::X, -steil * G);
        // (the ground rises from 6 m behind it)
        let z = lage(&s).pos.z + 6.0;
        let k = RigidBody::fixed(Shape::cuboid(Vec3::new(6.0, 1.0, 10.0)), Iso::new(Vec3::new(X0, 0.0, z) + rot.rotate(Vec3::new(0.0, -1.0, 10.0)), rot));
        let _ = s.sim.add(k.with_layers(game2_core::welt::EBENE_WELT, u32::MAX));
        weiter(&mut s, 0.2, 1.0, 0.0);
        let g = match stand(&s) {
            Some(Hakenstand::Beladen { stelle, .. }) => stelle.grund,
            _ => Some("?"),
        };
        c.check(auf && g.is_none() == soll, || format!("Böschung {steil} Grad: er sagt {g:?}"));
        s.tick(&V);
        c.check(geht(&s) == soll, || format!("Böschung {steil} Grad: angefangen {}, {}", geht(&s), ansage(&mut s)));
        if soll {
            let ab_ = fertig(&mut s, 70);
            let u = luft(&s, n);
            c.check(ab_ && neigung(wo(&s, n).rot) < 1e-9 && u.0.abs() < 4.1e-3 && u.1.abs() < 4.1e-3, || format!("Böschung {steil} Grad: {:?}, {u:?}", halt(&s, n)));
        }
    }
    Ok(())
}

fn stehen(c: &mut Ctx) -> Result<(), String> {
    let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
    let n = dahinter(&mut s, CONTAINER, 0, 1.6, 0.0, 0.0);
    let oben = {
        let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
        let l = g.aufsaetze.alle[n].lage;
        g.aufsaetze.dazu(&mut s.sim, CONTAINER, 1, l.pos + Vec3::new(0.01, 2.591, -0.01), game2_core::container::gier(l.rot))
    };
    c.check(halt(&s, oben) == (Halt::Steht { auf: Some(n) }) && ab(&wo(&s, oben), &wo(&s, n).mul(&Iso::at(Vec3::new(0.0, 2.591, 0.0)))).0 < 1e-9, || format!("gestapelt: {:?} bei {:?}", halt(&s, oben), wo(&s, oben).pos));
    s.tick(&V);
    c.check(!geht(&s) && ansage(&mut s) == "Darauf steht noch einer.", || "der Haken nimmt den unteren von zweien".into());
    let (a, b) = (wo(&s, n), wo(&s, oben));
    // ---- a lorry backs into it with all it has; the player drives on against it for a while
    for _ in 0..60 * 6 {
        s.tick(&Eingabe { vor: -1.0, ..NICHTS });
    }
    c.check(lage(&s).pos.z < 3.0 && lage(&s).pos.y.abs() < 0.3, || format!("der Wagen fährt durch ihn hindurch: {:?}", lage(&s).pos));
    lauf(&mut s, 60 * 60 * 5, &NICHTS);
    c.check(wo(&s, n) == a && wo(&s, oben) == b, || format!("nach fünf Minuten: {:?}, {:?}", ab(&a, &wo(&s, n)), ab(&b, &wo(&s, oben))));
    // ---- what it costs to have forty of them
    let zeit = |s: &mut Spiel| (0..10).map(|_| { let t = plat::time_us(); lauf(s, 60, &NICHTS); (plat::time_us() - t) as f64 / 60.0 }).fold(f64::INFINITY, f64::min);
    let leer = zeit(&mut s);
    for k in 0..40 {
        let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
        g.aufsaetze.dazu(&mut s.sim, k % 2, 0, Vec3::new(X0 - 80.0 + 8.0 * (k % 10) as f64, 0.0, -80.0 - 12.0 * (k / 10) as f64), 0.0);
    }
    lauf(&mut s, 60, &NICHTS);
    let voll = zeit(&mut s);
    c.check(voll - leer < 60.0, || format!("vierzig stehende kosten {:.0} Mikrosekunden im Takt", voll - leer));
    c.note(&format!("vierzig stehende: {leer:.1} -> {voll:.1} Mikrosekunden im Takt"));
    Ok(())
}

fn umkehren(c: &mut Ctx) -> Result<(), String> {
    let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
    let n = dahinter(&mut s, CONTAINER, 0, 1.5, 0.1, -0.04);
    lauf(&mut s, 30, &NICHTS);
    let start = wo(&s, n);
    // ---- stopped at any time, the same dice every time: it hangs still, turned round it is back where it was
    let mut w = 12345u32;
    let mut wuerfel = |n: u32| { w = w.wrapping_mul(1_103_515_245).wrapping_add(12_345); (w >> 16) % n };
    for i in 0..12 {
        s.tick(&V);
        lauf(&mut s, 30 + wuerfel(60 * 28), &NICHTS);
        if !geht(&s) {
            c.check(false, || format!("umkehren {i}: er war schon fertig"));
            break;
        }
        s.tick(&V);
        lauf(&mut s, 60, &NICHTS);
        let (a, l) = (wo(&s, n), lage(&s));
        // (who wants to drive off now does not)
        lauf(&mut s, 120, &Eingabe { vor: 1.0, seite: 1.0, ..NICHTS });
        c.check(wo(&s, n) == a && lage(&s) == l && geht(&s), || format!("umkehren {i}: angehalten bewegt er sich {:?}, {:?}", ab(&wo(&s, n), &a), ab(&lage(&s), &l)));
        c.check(ansage(&mut s) == "Der Haken arbeitet: V hält an, B kehrt um.", || "wer losfahren will, erfährt nichts".into());
        // ---- on, turned round and round again, home
        s.tick(&V);
        lauf(&mut s, wuerfel(200), &NICHTS);
        if geht(&s) {
            s.tick(&B);
            lauf(&mut s, wuerfel(300), &NICHTS);
        }
        if geht(&s) && matches!(stand(&s), Some(Hakenstand::Geht { auf: true, .. })) {
            s.tick(&B);
        }
        let ab_ = fertig(&mut s, 70);
        if halt(&s, n) == (Halt::Fahrzeug { k: 0 }) {
            auf_oder_ab(&mut s);
        }
        c.check(ab_ && wo(&s, n) == start && halt(&s, n) == (Halt::Steht { auf: None }), || format!("umkehren {i}: am Ende {:?}, {:?} daneben", halt(&s, n), ab(&wo(&s, n), &start)));
        c.check(p(&s).gelenke.iter().zip(&p(&s).bau.gelenke).all(|(w, g)| *w == g.ruhe), || format!("umkehren {i}: der Arm ist nicht zu Hause: {:?}", p(&s).gelenke));
    }
    // ---- who gets out in the middle of it stops it; who gets in again goes on
    s.tick(&V);
    lauf(&mut s, 60 * 14, &NICHTS);
    s.tick(&Eingabe { benutzen: true, ..NICHTS });
    lauf(&mut s, 60, &NICHTS);
    let a = wo(&s, n);
    let draussen = s.panzer().is_none() || s.modus != game2_core::spiel::Modus::ImPanzer;
    lauf(&mut s, 120, &NICHTS);
    c.check(draussen && wo(&s, n) == a && matches!(halt(&s, n), Halt::Haken { .. }), || format!("ausgestiegen: {draussen}, {:?}, {:?}", halt(&s, n), ab(&wo(&s, n), &a)));
    s.benutzen("panzer:0");
    lauf(&mut s, 30, &NICHTS);
    c.check(fertig(&mut s, 60) && halt(&s, n) == (Halt::Fahrzeug { k: 0 }), || format!("wieder eingestiegen: {:?}", halt(&s, n)));
    Ok(())
}

fn im_weg(c: &mut Ctx) -> Result<(), String> {
    // ---- (what stands there, its layer, what it says): where it comes down; it is there before, or comes while it goes
    use game2_core::welt::{EBENE_LADUNG, EBENE_LEUTE, EBENE_PANZER, EBENE_WELT};
    for (was, ebene, sagt) in [("ein Mensch", EBENE_LEUTE, "Da steht jemand im Weg."), ("ein Fahrzeug", EBENE_PANZER, "Ein Fahrzeug steht im Weg."), ("eine Kiste", EBENE_LADUNG, "Da liegt etwas im Weg."), ("ein Pfosten", EBENE_WELT, "Da steht etwas im Weg.")] {
        let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
        let n = dahinter(&mut s, CONTAINER, 0, 1.6, 0.0, 0.0);
        lauf(&mut s, 30, &NICHTS);
        let start = wo(&s, n);
        let auf = auf_oder_ab(&mut s);
        weiter(&mut s, 12.0, 3.0, 0.0);
        let ziel = match stand(&s) {
            Some(Hakenstand::Beladen { stelle, .. }) => stelle.lage,
            _ => start,
        };
        let steht = |s: &mut Spiel, o: Vec3| s.sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(0.25, 0.9, 0.25)), Iso::at(o)).with_layers(ebene, u32::MAX)).ok();
        // ---- before it begins
        let k = steht(&mut s, ziel.transform_point(Vec3::new(0.5, 0.9, -1.0)));
        s.tick(&V);
        let a = ansage(&mut s);
        c.check(auf && !geht(&s) && a == sagt, || format!("{was} am Ziel: er sagt „{a}“"));
        if let Some(k) = k {
            s.sim.remove(k);
        }
        // ---- in the middle of it
        s.tick(&V);
        lauf(&mut s, 60 * 6, &NICHTS);
        let k = steht(&mut s, ziel.transform_point(Vec3::new(-0.6, 0.9, 1.5)));
        lauf(&mut s, 60 * 12, &NICHTS);
        let (l, g) = (wo(&s, n), stand(&s));
        let haelt = matches!(g, Some(Hakenstand::Geht { grund: Some(x), .. }) if x == sagt);
        c.check(haelt && matches!(halt(&s, n), Halt::Haken { .. }), || format!("{was} im Weg: {g:?}, {:?}", halt(&s, n)));
        if let Some(k) = k {
            let q = l.inverse_transform_point(s.sim.iso(k).map_or(Vec3::ZERO, |i| i.pos));
            c.check(q.x.abs() > 1.4 || q.z.abs() > 3.2 || q.y < -0.7 || q.y > 3.4, || format!("{was}: er steckt darin: {q:?}"));
            s.sim.remove(k);
        }
        c.check(fertig(&mut s, 60) && halt(&s, n) == (Halt::Steht { auf: None }), || format!("{was} ist weg, er geht nicht weiter: {:?}", stand(&s)));
        c.check((wo(&s, n).pos - ziel.pos).length() < 0.02, || format!("{was}: er steht {:.2} m neben der angezeigten Stelle", (wo(&s, n).pos - ziel.pos).length()));
    }
    // ---- one stands already where the next would go
    let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
    let n = dahinter(&mut s, CONTAINER, 0, 1.6, 0.0, 0.0);
    lauf(&mut s, 30, &NICHTS);
    let auf = auf_oder_ab(&mut s);
    dahinter(&mut s, LADEPRITSCHE, 0, 1.9, 0.1, 0.0);
    s.tick(&V);
    let a = ansage(&mut s);
    c.check(auf && !geht(&s) && a == "Da steht schon einer." && halt(&s, n) == (Halt::Fahrzeug { k: 0 }), || format!("auf eine Pritsche abgesetzt: „{a}“"));
    Ok(())
}

fn palette(s: &mut Spiel, art: &str, n: usize, x: f64, z: f64) -> usize {
    let l = wo(s, n);
    let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
    let nr = game2_core::ladung::sorte_nr(art).unwrap_or_else(|| unreachable!());
    g.ladung.dazu(&mut s.sim, nr, l.transform_point(Vec3::new(x, 0.302, z)), core::f64::consts::FRAC_PI_2);
    g.ladung.stuecke.len() - 1
}

fn pritsche(c: &mut Ctx) -> Result<(), String> {
    for fest in [true, false] {
        let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
        let n = dahinter(&mut s, LADEPRITSCHE, 0, 1.6, 0.0, 0.0);
        let paletten = [("ladung_luftpalette", 0.0, 1.55), ("ladung_luftpalette_fass", 0.0, -1.25), ("ladung_kiste_klein", 0.5, -2.8)].map(|(a, x, z)| palette(&mut s, a, n, x, z));
        s.gefecht.as_mut().unwrap_or_else(|| unreachable!()).aufsaetze.alle[n].verzurrt = false;
        lauf(&mut s, 120, &NICHTS);
        let da = |s: &Spiel| paletten.map(|k| wo(s, n).inv_mul(&s.gefecht.as_ref().and_then(|g| g.ladung.lagen(&s.sim)[k]).unwrap_or(Iso::IDENTITY)));
        let vorher = da(&s);
        c.check(vorher.iter().all(|i| (i.pos.y - 0.30).abs() < 0.02), || format!("die Paletten stehen nicht auf der Pritsche: {vorher:?}"));
        if fest {
            s.tick(&B);
            c.check(ansage(&mut s) == "Die Paletten sind verzurrt.", || "B verzurrt nicht".into());
        }
        // ---- what the driver is told before it is lifted
        let lose = matches!(stand(&s), Some(Hakenstand::Vor { lose: true, .. }));
        s.tick(&V);
        let a = ansage(&mut s);
        c.check(lose != fest && a.starts_with("Achtung") != fest, || format!("verzurrt {fest}: gewarnt {lose}, „{a}“"));
        let auf = fertig(&mut s, 70);
        let oben = da(&s);
        let weit = vorher.iter().zip(&oben).map(|(a, b)| (a.pos - b.pos).length()).fold(0.0, f64::max);
        c.check(auf && halt(&s, n) == (Halt::Fahrzeug { k: 0 }) || !fest, || format!("Pritsche: hinauf: {:?}", stand(&s)));
        if !fest {
            c.check(weit > 0.5, || format!("lose Paletten bleiben stehen: {weit:.2} m"));
            c.note(&format!("lose: die Paletten rutschen bis {weit:.1} m, der Wagen: {:?}", halt(&s, n)));
            continue;
        }
        c.check(weit < 1e-6, || format!("verzurrte Paletten rutschen {weit:.3} m"));
        let m = s.gefecht.as_ref().map_or(0.0, |g| g.als_was(&s.sim, n).masse);
        c.check((m - 2050.0 - 3400.0 - 2650.0 - 38.0).abs() < 0.1, || format!("die beladene Pritsche wiegt {m} kg"));
        weiter(&mut s, 60.0, 9.0, 0.5);
        c.check(auf_oder_ab(&mut s) && halt(&s, n) == (Halt::Steht { auf: None }), || format!("Pritsche: hinunter: {:?} {}", stand(&s), ansage(&mut s)));
        let unten = da(&s);
        let weit = vorher.iter().zip(&unten).map(|(a, b)| (a.pos - b.pos).length()).fold(0.0, f64::max);
        c.check(weit < 1e-6, || format!("nach der Fahrt stehen die verzurrten Paletten {weit:.3} m woanders"));
        // ---- loosened they stand there as free loads
        s.tick(&B);
        lauf(&mut s, 180, &NICHTS);
        let los = da(&s);
        let weit = vorher.iter().zip(&los).map(|(a, b)| (a.pos - b.pos).length()).fold(0.0, f64::max);
        let frei = s.gefecht.as_ref().is_some_and(|g| paletten.iter().all(|k| g.ladung.stuecke[*k].halt == game2_core::ladung::Halt::Frei));
        c.check(frei && weit < 0.01, || format!("losgebunden: frei {frei}, {weit:.3} m woanders"));
    }
    Ok(())
}

fn wrack(c: &mut Ctx) -> Result<(), String> {
    for sekunden in [4, 13, 18, 25, 27] {
        let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
        let n = dahinter(&mut s, CONTAINER, 0, 1.6, 0.0, 0.0);
        lauf(&mut s, 30, &NICHTS);
        s.tick(&V);
        lauf(&mut s, 60 * sekunden, &NICHTS);
        if let Some(g) = s.gefecht.as_mut() {
            g.panzer[0].schaden.ende = Some(game2_core::panzer::Untergang { ende: game2_core::panzer::Ende::Beschaedigt, seit: 0.0, knall: false, wrack: true, turm_ab: None, stuerzt: false });
        }
        lauf(&mut s, 60 * 8, &NICHTS);
        let i = wo(&s, n);
        c.check(!geht(&s) && matches!(halt(&s, n), Halt::Steht { .. } | Halt::Fahrzeug { .. }) && i.pos.y > -0.05 && i.pos.y < 3.0 && neigung(i.rot).to_degrees() < 60.0, || format!("nach {sekunden} s zerstört: {:?} bei {:?}, {:.0} Grad", halt(&s, n), i.pos, neigung(i.rot).to_degrees()));
        lauf(&mut s, 60 * 20, &NICHTS);
        c.check((wo(&s, n).pos - i.pos).length() < 0.02, || format!("nach {sekunden} s zerstört: er kommt nicht zur Ruhe: {:?}", ab(&wo(&s, n), &i)));
        // ---- the wreck drawn away under it: what lay on it comes down
        let k = p(&s).koerper;
        let w = s.sim.iso(k).unwrap_or(Iso::IDENTITY);
        let lag = matches!(halt(&s, n), Halt::Steht { .. }) && i.pos.y > 0.5;
        s.sim.set_iso(k, Iso::new(w.pos + Vec3::new(30.0, 0.0, 0.0), w.rot));
        lauf(&mut s, 60 * 8, &NICHTS);
        let y = wo(&s, n).pos.y;
        c.check(!lag || (matches!(halt(&s, n), Halt::Steht { .. }) && y < 0.1), || format!("nach {sekunden} s zerstört, das Wrack ist weg: er hängt in {y:.2} m Höhe, {:?}", halt(&s, n)));
    }
    Ok(())
}

fn tueren(c: &mut Ctx) -> Result<(), String> {
    let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
    let n = dahinter(&mut s, CONTAINER, 0, 1.6, 0.0, 0.0);
    lauf(&mut s, 30, &NICHTS);
    let strahl = |s: &Spiel, von: Vec3, d: Vec3| {
        let l = wo(s, n);
        s.sim.world().ray_cast(l.transform_point(von), l.rot.rotate(d), 9.0, &physics::Filter::mask(game2_core::welt::EBENE_WELT)).map(|(_, h)| h.t)
    };
    // ---- shut: from behind one meets the leaf; open: the wall at the front, from inside too
    let zu = strahl(&s, Vec3::new(0.4, 1.4, -5.0), Vec3::Z);
    s.gefecht.as_mut().unwrap_or_else(|| unreachable!()).aufsaetze.alle[n].offen = true;
    lauf(&mut s, 60 * 4, &NICHTS);
    let auf = strahl(&s, Vec3::new(0.4, 1.4, -5.0), Vec3::Z);
    c.check(zu.is_some_and(|t| t < 2.05) && auf.is_some_and(|t| t > 7.8 && t < 8.1), || format!("Türen: zu {zu:?}, auf {auf:?}"));
    c.check(s.gefecht.as_ref().is_some_and(|g| g.aufsaetze.stand(n).offen && !g.aufsaetze.stand(n).tuer_geht), || "die Türen sind nicht ganz offen".into());
    // ---- the hook shuts them before it lifts
    c.check(auf_oder_ab(&mut s) && halt(&s, n) == (Halt::Fahrzeug { k: 0 }) && s.gefecht.as_ref().is_some_and(|g| g.aufsaetze.alle[n].zu()), || format!("mit offenen Türen: {:?}", stand(&s)));
    c.check(auf_oder_ab(&mut s), || "wieder ab".into());
    // ---- somebody in it: it stays
    let l = wo(&s, n);
    let m = s.sim.add(RigidBody::fixed(Shape::capsule(0.6, 0.3), l.mul(&Iso::at(Vec3::new(0.2, 1.1, 1.0)))).with_layers(game2_core::welt::EBENE_LEUTE, u32::MAX)).ok();
    s.tick(&V);
    let a = ansage(&mut s);
    c.check(!geht(&s) && a == "Da ist noch jemand drin.", || format!("mit jemandem darin: „{a}“"));
    if let Some(m) = m {
        s.sim.remove(m);
    }
    // ---- by hand: at the doors, not at the front; the hint says what the key does
    let mut t = crate::t_spiel::nachbau_spiel()?;
    game2_core::welt::kiste(&mut t.sim, Vec3::new(X0 - 50.0, -1.0, -50.0), Vec3::new(X0 + 50.0, 0.0, 50.0));
    t.panzer_dazu(Art::ContainerLkw, (Vec3::new(X0 + 30.0, 0.0, 0.0), 0.0), (Vec3::new(X0 + 30.0, 0.0, 0.0), 0.0));
    if let Some(g) = t.gefecht.as_mut() {
        g.aufsaetze.dazu(&mut t.sim, CONTAINER, 0, Vec3::new(X0, 0.0, 0.0), 0.0);
    }
    t.figur.position = Vec3::new(X0 + 0.3, 0.02, -LANG - 0.9);
    lauf(&mut t, 20, &NICHTS);
    let hin = |t: &Spiel| t.hinweis.as_ref().map(|h| h.text.clone());
    c.check(hin(&t).as_deref() == Some("Türen öffnen"), || format!("hinter ihm: {:?}", hin(&t)));
    t.tick(&Eingabe { benutzen: true, ..NICHTS });
    // (the leaf waits for who stands in its way)
    lauf(&mut t, 60, &NICHTS);
    let halb = t.gefecht.as_ref().map_or([9.0; 2], |g| g.aufsaetze.alle[0].tueren);
    t.figur.position = Vec3::new(X0, 0.02, -LANG - 2.6);
    lauf(&mut t, 60 * 4, &NICHTS);
    let ganz = t.gefecht.as_ref().is_some_and(|g| g.aufsaetze.stand(0).offen);
    c.check(halb[1] < 1.0 && ganz, || format!("von Hand: {halb:?} vor ihm, dann offen {ganz}"));
    // ---- in he goes, on foot, over the sill, up to the front wall
    t.gier = core::f64::consts::PI;
    t.kamera.yaw = core::f64::consts::PI;
    for _ in 0..60 * 6 {
        t.tick(&Eingabe { vor: 1.0, ..NICHTS });
    }
    let q = t.figur.position;
    c.check((q.y - 0.16).abs() < 0.03 && q.z > 1.9 && q.z < 2.95, || format!("hinein kommt er bis {q:?}"));
    lauf(&mut t, 5, &NICHTS);
    c.check(hin(&t).is_none(), || format!("vorn in ihm: {:?}", hin(&t)));
    // ---- its room, what is in it
    let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
    let (i, h) = g.aufsaetze.innen(n);
    let q = l.inv_mul(&i).pos;
    c.check((q.y - 0.16).abs() < 1e-9 && h.x > 1.1 && h.y > 2.3 && h.z > 2.9, || format!("sein Raum: {q:?}, {h:?}"));
    c.check(g.aufsaetze.fuellen(&mut s.sim, n, "Kisten") && g.aufsaetze.stand(n).inhalt == "Kisten" && !g.aufsaetze.fuellen(&mut s.sim, n, "Drache"), || "füllen".into());
    let mitte = strahl(&s, Vec3::new(0.0, 1.4, -2.5), Vec3::Z);
    let seite = strahl(&s, Vec3::new(0.8, 1.4, -2.5), Vec3::Z);
    c.check(mitte.is_some_and(|t| t > 5.0) && seite.is_some_and(|t| t < 1.2), || format!("die Kisten darin: Gang {mitte:?}, Seite {seite:?}"));
    Ok(())
}

/// all that a save of it has to bring back
fn bild(s: &Spiel, n: usize) -> (Halt, Iso, [f64; 4], Vec<u64>, Option<Iso>) {
    (halt(s, n), wo(s, n), fuesse(s, n), p(s).gelenke.iter().map(|g| g.to_bits()).collect(), s.sim.iso(p(s).koerper))
}

fn speichern(c: &mut Ctx) -> Result<(), String> {
    let neu = |sorte: usize| -> Result<(Spiel, usize, Vec<usize>), String> {
        let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
        let n = dahinter(&mut s, sorte, sorte ^ 1, 1.5, 0.1, -0.04);
        let mut paletten = Vec::new();
        if sorte == LADEPRITSCHE {
            paletten = [("ladung_luftpalette", 0.0, 1.55), ("ladung_luftpalette_fass", 0.0, -1.25)].map(|(a, x, z)| palette(&mut s, a, n, x, z)).to_vec();
        }
        // (a second one, stacked on a third: nothing to do with it)
        let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
        g.aufsaetze.dazu(&mut s.sim, CONTAINER, 0, Vec3::new(X0 + 20.0, 0.0, 0.0), 0.4);
        g.aufsaetze.dazu(&mut s.sim, CONTAINER, 1, Vec3::new(X0 + 20.0, 2.591, 0.0), 0.4);
        lauf(&mut s, 60, &NICHTS);
        Ok((s, n, paletten))
    };
    for sorte in [CONTAINER, LADEPRITSCHE] {
        // ---- the whole way without a save; on it at some times: out, a save, on in this game and in a new one
        for sekunden in [0, 3, 6, 9, 10, 14, 18, 22, 26, 27, 30] {
            let (mut s, n, paletten) = neu(sorte)?;
            s.tick(&V);
            lauf(&mut s, 60 * sekunden, &NICHTS);
            let b = game2_core::speicher::speichern(&s);
            let vorher = bild(&s, n);
            let lasten = |s: &Spiel| s.gefecht.as_ref().map(|g| { let l = g.ladung.lagen(&s.sim); paletten.iter().map(|k| l[*k]).collect::<Vec<_>>() });
            let last = lasten(&s);
            let (mut t, _, _) = neu(sorte)?;
            // (the other game is somewhere else by then)
            t.tick(&V);
            lauf(&mut t, 700 + 37 * sekunden, &NICHTS);
            for (wer, x) in [("dasselbe", &mut s), ("ein neues", &mut t)] {
                if let Err(e) = game2_core::speicher::laden(x, &b) {
                    c.check(false, || format!("{sorte} nach {sekunden} s, {wer} Spiel: {e}"));
                    continue;
                }
                let d = bild(x, n);
                c.check(d == vorher && lasten(x) == last, || format!("{sorte} nach {sekunden} s, {wer} Spiel: geladen {:?} statt {:?}", d, vorher));
                let g = x.gefecht.as_ref().map(|g| (g.aufsaetze.alle.len(), g.aufsaetze.stand(n + 2).gestapelt));
                c.check(g == Some((3, true)), || format!("{sorte} nach {sekunden} s, {wer} Spiel: die anderen: {g:?}"));
                // ---- in again, on: it ends where it would have ended
                if x.modus != game2_core::spiel::Modus::ImPanzer {
                    x.benutzen("panzer:0");
                }
                lauf(x, 60, &NICHTS);
                let gut = fertig(x, 60);
                let [y, z] = p(x).bau.auflage.unwrap_or_default();
                let soll = lage(x).mul(&Iso::at(Vec3::new(0.0, y, z)));
                let oben = sekunden == 30 || halt(x, n) == (Halt::Fahrzeug { k: 0 });
                c.check(gut && oben && ab(&wo(x, n), &soll).0 < 1e-9, || format!("{sorte} nach {sekunden} s, {wer} Spiel: es geht nicht zu Ende: {:?}, {:?}", halt(x, n), stand(x)));
                let m = x.sim.mass(p(x).koerper).map_or(0.0, |m| m.mass);
                let last = x.gefecht.as_ref().map_or(0.0, |g| g.als_was(&x.sim, n).masse);
                c.check((m - 17_500.0 - last).abs() < 1.0 && last > 7_000.0, || format!("{sorte} nach {sekunden} s, {wer} Spiel: er wiegt {m} mit {last} darauf"));
                c.check(auf_oder_ab(x) && halt(x, n) == (Halt::Steht { auf: None }), || format!("{sorte} nach {sekunden} s, {wer} Spiel: er setzt nicht ab: {:?}", stand(x)));
            }
        }
    }
    // ---- a save cut off or spoilt is refused, the game stays as it was; one without containers leaves them
    let (mut s, n, _) = neu(CONTAINER)?;
    s.tick(&V);
    lauf(&mut s, 60 * 15, &NICHTS);
    let b = game2_core::speicher::speichern(&s);
    let vorher = bild(&s, n);
    let mut nein = 0;
    for k in 0..40 {
        let mut x = b.clone();
        let i = x.len() - 1 - k * 61 % (x.len() / 2);
        x[i] ^= 0x41;
        nein += i32::from(game2_core::speicher::laden(&mut s, &x).is_err());
    }
    c.check(nein == 40 && bild(&s, n) == vorher, || format!("{nein} von 40 verdorbenen Spielständen abgelehnt"));
    let leer = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
    let l = game2_core::speicher::laden(&mut s, &game2_core::speicher::speichern(&leer));
    c.check(l.is_ok() && s.gefecht.as_ref().is_some_and(|g| g.aufsaetze.alle.len() == 3), || format!("ein Spielstand ohne Container: {l:?}"));
    Ok(())
}

fn beschuss(c: &mut Ctx) -> Result<(), String> {
    use game2_core::beschuss::strahl;
    let mut s = mit_lkw(Art::ContainerLkw, Vec3::new(X0, 0.0, 0.0), 0.0)?;
    let n = dahinter(&mut s, CONTAINER, 1, 1.6, 0.0, 0.0);
    lauf(&mut s, 30, &NICHTS);
    // ---- a shot from the side at its middle, high up on it: it stops there whatever holds it
    let trifft = |s: &Spiel| {
        let m = wo(s, n).transform_point(Vec3::new(0.0, 2.0, 0.0));
        let g = s.gefecht.as_ref()?;
        strahl(&s.sim, &g.ziele(&s.sim), None, m + Vec3::new(40.0, 0.0, 0.0), -Vec3::X, 80.0).map(|t| (t.t, t.panzer))
    };
    let soll = |t: Option<(f64, Option<usize>)>| t.is_some_and(|t| (t.0 - 40.0 + 1.219).abs() < 0.12 && t.1.is_none());
    c.check(soll(trifft(&s)), || format!("am Boden: {:?}", trifft(&s)));
    // ---- blasts beside another one, heavy ones, and on it: it does not move
    let fern = {
        let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
        g.aufsaetze.dazu(&mut s.sim, CONTAINER, 0, Vec3::new(X0 + 90.0, 0.0, 40.0), 0.7)
    };
    let start = wo(&s, fern);
    let waffe = game2_core::bauart::Bauart::lesen(Art::Pzh2000)?.w.waffen[0];
    for (x, z) in [(2.0, 0.0), (-1.6, 2.0), (0.0, 5.0), (1.3, -3.3), (0.0, 0.5)] {
        let o = start.transform_point(Vec3::new(x, 0.2, z));
        if let Some(g) = s.gefecht.as_mut() {
            g.abfeuern(waffe, o + Vec3::new(0.0, 12.0, 0.0), Vec3::new(0.0, -120.0, 0.0), true, None);
        }
        lauf(&mut s, 30, &NICHTS);
    }
    let k = s.gefecht.as_ref().map_or(0, |g| g.geschosse.len());
    c.check(wo(&s, fern) == start && k == 0 && !p(&s).zerstoert(), || format!("neben Einschlägen: {:?} weiter, {k} Geschosse fliegen noch", ab(&wo(&s, fern), &start)));
    s.tick(&V);
    lauf(&mut s, 60 * 15, &NICHTS);
    c.check(matches!(halt(&s, n), Halt::Haken { .. }) && trifft(&s).is_some_and(|t| t.0 < 39.0), || format!("am Haken: {:?}, {:?}", halt(&s, n), trifft(&s)));
    c.check(fertig(&mut s, 60) && soll(trifft(&s)), || format!("auf dem Wagen: {:?}", trifft(&s)));
    Ok(())
}
