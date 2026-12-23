// t_aufklaerung -- (Munster) game2 --test aufklaerung: what the Pegasus finds, and how fast (game2_core's aufklaerung.rs)
//
//   kreuzen     directions that cross pin a sender down, a course straight at it does not; far away and low nothing is heard
//   altern      what is silent again grows larger, older and is forgotten; a wreck, one's own and what is parked are never heard
//   pult        the player's keys at the desk: he is faster than the operators, a wrong and a right name, the band, the quarter, the list
//   platz       the whole area in the practice: how many are found and known after four minutes, the truth lies in the ellipses; the same
//               numbers on every system
//   seiten      whoever plays the red side finds the blue ones
//   gefecht     a fight with it in the air: the crews know where the finds are; without it nothing of all this runs
//   karte       a click near a find sets the marker on it, the autopilot's way from the map, the howitzer's digit
//   schirme     the cabin's screens: they change with what was found, show nothing of what was not; the quick blocks keep the colours

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::aufklaerung::{Aufklaerung, Band, Fund, Kenntnis, Klasse, ART_AB, KLASSE_AB, NENNEN_AB, VERGISST};
use game2_core::bauart::Art;
use game2_core::munster::Gelaende;
use game2_core::pegasus::{Bahn, Form, REISE};
use game2_core::spiel::{Eingabe, Spiel, DT};
use physics::math::{atan2, sincos, sqrt};
use physics::{Iso, Quat, Vec3};

use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        kreuzen(c, &g)?;
        altern(c, &g)?;
        pult(c, &g)?;
        platz(c, &g)?;
        seiten(c, &g)?;
        gefecht(c, &g)?;
        karte(c, &g)?;
        schirme(c, &g)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

/// a game on the training area with the Pegasus (number 0) and these vehicles of the other side, the player in the plane
fn spiel(g: &Arc<Gelaende>, andere: &[(Art, f64, f64)]) -> Result<Spiel, String> {
    spiel_mit(g, &[Art::Pegasus], andere)
}

/// the same with these planes (numbers 0 ..), the player in the first
pub fn spiel_mit(g: &Arc<Gelaende>, flieger: &[Art], andere: &[(Art, f64, f64)]) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let inhalt = Arc::new(game2_core::inhalt::Inhalt::eingebaut()?);
    let mut s = Spiel::munster(&orte, inhalt, g.clone())?;
    crate::app::munster_hinstellen(&mut s, |a| flieger.contains(&a));
    for &(a, x, z) in andere {
        let o = (Vec3::new(x, g.hoehe(x, z) + 0.05, z), 0.0);
        s.panzer_dazu(a, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.partei(1);
        }
    }
    s.benutzen("panzer:0");
    s.tick(&NICHTS);
    Ok(s)
}

/// the plane is put where it flies, once a tick: its place, where it heads
fn fuehren(s: &mut Spiel, ort: Vec3, hin: Vec3) {
    let i = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.pegasus().is_some())).unwrap_or(0);
    fuehren_nr(s, i, ort, hin);
}

/// the same with vehicle i, its crew aboard
pub fn fuehren_nr(s: &mut Spiel, i: usize, ort: Vec3, hin: Vec3) {
    let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)) else { return };
    let reise = p.raum().reise;
    if let Some(k) = p.kabine_mut() {
        k.besetzt = true;
    }
    let ueber = ort.y - 45.0;
    if let Some(f) = p.flug.as_mut() {
        (f.luft, f.dreht, f.ueber) = (true, 1.0, ueber);
        if let Some(j) = f.jet.as_mut() {
            (j.boden, j.unten, j.fahrwerk, j.hebel, j.ziel, j.oben) = (false, false, 0.0, 0.4, hin, Vec3::Y);
        }
    }
    let rot = Quat::from_axis_angle(Vec3::Y, atan2(hin.x, hin.z));
    let (k, m) = (p.koerper, p.bau.mitte);
    s.sim.set_iso(k, Iso::new(ort + rot.rotate(m), rot));
    s.sim.set_velocity(k, hin * reise, Vec3::ZERO);
}

pub fn a(s: &Spiel) -> &Aufklaerung {
    match &s.gefecht {
        Some(g) => &g.aufklaerung,
        None => unreachable!("ein Spiel auf dem Platz hat Fahrzeuge"),
    }
}

pub fn wo(s: &Spiel, i: usize) -> [f64; 2] {
    let o = s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[i].lage(&s.sim).pos);
    [o.x, o.z]
}

/// so far a find is from its vehicle (m), its ellipse's long half axis
pub fn daneben(s: &Spiel, f: &Fund) -> (f64, f64) {
    let o = wo(s, f.wessen());
    (sqrt((o[0] - f.ort[0]) * (o[0] - f.ort[0]) + (o[1] - f.ort[1]) * (o[1] - f.ort[1])), f.ellipse().0[0])
}

/// round a place at a radius, starting in the south
fn rund(s: &mut Spiel, m: [f64; 2], r: f64, h: f64, sekunden: f64, e: &Eingabe) {
    let mut w = 0.0f64;
    for _ in 0..(sekunden / DT) as u32 {
        w += REISE * DT / r;
        let (sn, cs) = sincos(w);
        fuehren(s, Vec3::new(m[0] + r * sn, h, m[1] + r * cs), Vec3::new(cs, 0.0, -sn));
        s.tick(e);
    }
}

/// to and fro on the line to a place, between two distances
fn gerade(s: &mut Spiel, m: [f64; 2], [nah, fern]: [f64; 2], h: f64, sekunden: f64) {
    let (mut d, mut hin) = (fern, -1.0);
    for _ in 0..(sekunden / DT) as u32 {
        d += hin * REISE * DT;
        if d < nah || d > fern {
            hin = -hin;
        }
        fuehren(s, Vec3::new(m[0], h, m[1] + d), Vec3::new(0.0, 0.0, hin));
        s.tick(&NICHTS);
    }
}

fn kreuzen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let ort = [150.0, -450.0];
    let ein = [(Art::Leopard, ort[0], ort[1])];
    let mut quer = spiel(g, &ein)?;
    rund(&mut quer, ort, 2600.0, 900.0, 150.0, &NICHTS);
    let mut laengs = spiel(g, &ein)?;
    gerade(&mut laengs, ort, [1500.0, 3700.0], 900.0, 150.0);
    let x = [&quer, &laengs].map(|s| a(s).funde.first().map(|f| (daneben(s, f), f.peilungen)));
    let [Some(((d1, e1), n1)), Some(((d2, e2), n2))] = x else { return Err(format!("nach 150 s ist nichts gefunden: {x:?}")) };
    c.check(e1 < 200.0 && d1 < e1, || format!("im Kreis: Ellipse {e1:.0} m, {d1:.0} m daneben"));
    c.check(d2 < 1.2 * e2, || format!("gerade darauf zu liegt es {d2:.0} m neben seiner Stelle, die Ellipse sagt {e2:.0} m"));
    c.check(e2 > 2.5 * e1, || format!("gerade darauf zu ist es so genau wie im Kreis: {e2:.0} m gegen {e1:.0} m"));
    c.check(n1 > 6 && n2 > 6, || format!("nur {n1} und {n2} Peilungen"));
    c.note(&format!("150 s um einen stehenden Panzer: Ellipse {e1:.0} m ({d1:.0} m daneben, {n1} Peilungen); gerade darauf zu {e2:.0} m ({d2:.0} m daneben, {n2} Peilungen)"));
    // ---- low or far: nothing; on the ground its aerials hear nothing at all
    let mut tief = spiel(g, &ein)?;
    rund(&mut tief, ort, 2600.0, 160.0, 90.0, &NICHTS);
    c.check(a(&tief).funde.is_empty() && a(&tief).an, || String::from("aus 100 m Höhe hört es über 2600 m"));
    let mut fern = spiel(g, &ein)?;
    rund(&mut fern, [ort[0], ort[1] + 9000.0], 2000.0, 900.0, 60.0, &NICHTS);
    c.check(a(&fern).funde.is_empty(), || String::from("es hört über 7000 m weit"));
    let mut boden = spiel(g, &ein)?;
    for _ in 0..60 * 60 {
        boden.tick(&NICHTS);
    }
    c.check(!a(&boden).an && a(&boden).funde.is_empty(), || String::from("am Boden hört es etwas"));
    Ok(())
}

fn altern(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // one's own beside it, one of the other side out there, one wrecked, one parked by the barracks
    let mut s = spiel(g, &[(Art::Leopard, 150.0, -450.0), (Art::Puma, 300.0, -450.0), (Art::T90M, 100.0, 820.0), (Art::Boxer, -200.0, -300.0)])?;
    if let Some(g) = s.gefecht.as_mut() {
        g.panzer[2].schaden.ende = Some(game2_core::panzer::Untergang { ende: game2_core::panzer::Ende::Ausgebrannt, seit: 0.0, knall: false, wrack: true, turm_ab: None, stuerzt: false });
        g.panzer[4].seite = 0;
    }
    rund(&mut s, [0.0, 0.0], 2000.0, 900.0, 100.0, &NICHTS);
    let wer: Vec<usize> = a(&s).funde.iter().map(Fund::wessen).collect();
    c.check(wer == [1], || format!("gehört wird {wer:?} statt nur der Leopard draußen"));
    let Some(f) = a(&s).funde.first().copied() else { return Ok(()) };
    let weg = |s: &mut Spiel, t: u32| {
        for _ in 0..60 * t {
            fuehren(s, Vec3::new(0.0, 900.0, 9500.0), Vec3::new(1.0, 0.0, 0.0));
            s.tick(&NICHTS);
        }
    };
    weg(&mut s, 100);
    let Some(f2) = a(&s).funde.first().copied() else { return Err(String::from("nach 100 s ohne Empfang ist der Fund schon vergessen")) };
    c.check(f2.alter > 95.0 && f2.ellipse().0[0] > f.ellipse().0[0] + 5.0 && f2.nr == f.nr && f2.wissen >= f.wissen, || format!("nach 100 s: {:.0} s alt, Ellipse {:.0} -> {:.0} m", f2.alter, f.ellipse().0[0], f2.ellipse().0[0]));
    weg(&mut s, (VERGISST - 90.0) as u32);
    c.check(a(&s).funde.is_empty() && a(&s).signale.is_empty() && a(&s).gewaehlt.is_none(), || format!("nach {VERGISST:.0} s ist noch etwas da: {}", a(&s).funde.len()));
    Ok(())
}

fn pult(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let ein = [(Art::Leopard, 150.0, -450.0), (Art::Boxer, -400.0, 100.0)];
    // ---- how long until a find can be named: the operators alone, the player with his hand on it
    let mut zeiten = [0.0f64; 2];
    let mut fertig = None;
    for (k, z) in zeiten.iter_mut().enumerate() {
        let mut s = spiel(g, &ein)?;
        rund(&mut s, [0.0, 0.0], 2200.0, 900.0, 1.0, &Eingabe { platz: Some(1), ..NICHTS });
        c.check(s.panzer().is_some_and(|p| p.am_pult().is_some()), || String::from("F2 setzt nicht ans Pult"));
        while *z < 400.0 && !a(&s).wahl().is_some_and(|f| f.wissen >= NENNEN_AB) {
            rund(&mut s, [0.0, 0.0], 2200.0, 900.0, 1.0, &Eingabe { halten: k == 1, ..NICHTS });
            *z += 1.0;
        }
        fertig = Some(s);
    }
    c.check(zeiten[1] < 0.6 * zeiten[0] && zeiten[0] < 300.0, || format!("bis zum Benennen: allein {:.0} s, mit dem Spieler {:.0} s", zeiten[0], zeiten[1]));
    let Some(mut s) = fertig else { return Ok(()) };
    // ---- the names: a wrong one, the same again (nothing), the right one
    let Some(f) = a(&s).wahl().copied() else { return Err(String::from("kein Fund gewählt")) };
    let richtig = s.gefecht.as_ref().map(|g| g.panzer[f.wessen()].bau.art).ok_or("gefecht")?;
    let n = f.namen();
    let am = n.iter().position(|x| *x == richtig).ok_or("der richtige Name steht nicht zur Wahl")?;
    let k = Klasse::von(richtig);
    c.check(n[0] != n[1] && n[1] != n[2] && n[0] != n[2] && n.iter().all(|x| Klasse::von(*x) == k), || format!("die drei Namen: {n:?}"));
    let taste = |s: &mut Spiel, k: usize| rund(s, [0.0, 0.0], 2200.0, 900.0, DT, &Eingabe { waffe: Some(k as u8), ..NICHTS });
    taste(&mut s, (am + 1) % 3);
    let nach = a(&s).wahl().copied().ok_or("kein Fund gewählt")?;
    c.check(!nach.benannt && nach.falsch == 1 << ((am + 1) % 3) && nach.wissen < f.wissen, || format!("ein falscher Name: {nach:?}"));
    while a(&s).wahl().is_some_and(|f| f.wissen < NENNEN_AB) {
        rund(&mut s, [0.0, 0.0], 2200.0, 900.0, 1.0, &Eingabe { halten: true, ..NICHTS });
    }
    taste(&mut s, am);
    let nach = a(&s).wahl().copied().ok_or("kein Fund gewählt")?;
    c.check(nach.benannt && nach.gemeldet && nach.kenntnis() == Kenntnis::Art(richtig), || format!("der richtige Name: {nach:?}"));
    // ---- the list, the band, the quarter
    rund(&mut s, [0.0, 0.0], 2200.0, 900.0, 60.0, &NICHTS);
    let vorher = a(&s).gewaehlt;
    c.check(a(&s).funde.len() == 2, || format!("{} Funde statt zwei", a(&s).funde.len()));
    rund(&mut s, [0.0, 0.0], 2200.0, 900.0, DT, &Eingabe { vor: -1.0, ..NICHTS });
    c.check(a(&s).gewaehlt != vorher && a(&s).gewaehlt.is_some(), || String::from("S wählt keinen anderen Fund"));
    rund(&mut s, [0.0, 0.0], 2200.0, 900.0, DT, &Eingabe { auf: true, ..NICHTS });
    rund(&mut s, [0.0, 0.0], 2200.0, 900.0, DT, &Eingabe { seite: 1.0, ..NICHTS });
    c.check(a(&s).suche.band == Some(Band::Funk) && a(&s).suche.viertel == Some(0) && !s.panzer().is_some_and(|p| p.offen), || format!("T und D: {:?}", a(&s).suche));
    // (B: at once on the map, without waiting for the operators)
    let mut s = spiel(g, &ein)?;
    rund(&mut s, [0.0, 0.0], 2200.0, 900.0, 1.0, &Eingabe { platz: Some(1), ..NICHTS });
    let mut t = 0;
    while a(&s).funde.is_empty() && t < 120 {
        rund(&mut s, [0.0, 0.0], 2200.0, 900.0, 1.0, &NICHTS);
        t += 1;
    }
    let da = a(&s).gemeldet().count();
    rund(&mut s, [0.0, 0.0], 2200.0, 900.0, DT, &Eingabe { arbeit: true, ..NICHTS });
    c.check(da == 0 && a(&s).gemeldet().count() == 1, || String::from("B bringt den Fund nicht auf die Karte"));
    c.note(&format!("bis ein Fund benannt werden kann: Besatzung allein {:.0} s, mit dem Spieler am Pult {:.0} s", zeiten[0], zeiten[1]));
    Ok(())
}

/// the finds as one number: every bit of their places and their certainty
pub fn summe(a: &Aufklaerung) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for f in &a.funde {
        for v in [u64::from(f.nr), f.ort[0].to_bits(), f.ort[1].to_bits(), f.wissen.to_bits(), f.alter.to_bits(), f.ellipse().0[0].to_bits(), f.ellipse().1.to_bits()] {
            h = (h ^ v).wrapping_mul(0x0000_0100_0000_01B3).rotate_left(23);
        }
    }
    h
}

/// the finds of the whole area after four minutes: the same on Windows and Linux.  (A vehicle's radio goes by its number: it changes when
/// app.rs puts others before it)
const SUMME: u64 = 0x817E_A860_C21C_66DE;

fn platz(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(g)?;
    let n = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.pegasus().is_some())).ok_or("kein Pegasus")?;
    s.benutzen(&format!("panzer:{n}"));
    s.tick(&NICHTS);
    let mut zeilen = Vec::new();
    for minute in 1..=4 {
        rund(&mut s, [0.0, 0.0], 1700.0, 900.0, 60.0, &NICHTS);
        let f = &a(&s).funde;
        let (klasse, art) = (f.iter().filter(|f| f.wissen >= KLASSE_AB).count(), f.iter().filter(|f| f.wissen >= ART_AB).count());
        zeilen.push(format!("nach {minute} min {} Funde, {} auf der Karte, {klasse} mit Klasse, {art} mit Namen", f.len(), a(&s).gemeldet().count()));
    }
    let f = a(&s).funde.clone();
    let drin = f.iter().filter(|f| { let o = wo(&s, f.wessen()); f.drin(o[0], o[1]) }).count();
    let mut weit: Vec<f64> = f.iter().map(|f| daneben(&s, f).0).collect();
    weit.sort_by(f64::total_cmp);
    let draussen = s.gefecht.as_ref().map_or(0, |g| g.panzer.iter().enumerate().filter(|(i, p)| p.seite == 1 && g.aufstellung[*i].1 .0.z < 300.0).count());
    c.check(a(&s).uebung && draussen > 4, || format!("die Übung hat nur {draussen} Fahrzeuge draußen"));
    c.check(f.len() * 10 >= draussen * 8 && f.len() <= draussen, || format!("von {draussen} sind {} gefunden", f.len()));
    c.check(drin * 4 >= f.len() * 3, || format!("nur {drin} von {} liegen in ihrer Ellipse", f.len()));
    c.check(f.iter().filter(|f| f.wissen >= ART_AB).count() * 3 >= f.len(), || String::from("die Besatzung erkennt in vier Minuten nicht einmal ein Drittel"));
    let bewegt = (0..s.gefecht.as_ref().map_or(0, |g| g.panzer.len())).filter(|i| s.gefecht.as_ref().is_some_and(|g| { let o = g.aufstellung[*i].1 .0; let q = wo(&s, *i); g.panzer[*i].seite == 1 && (q[0] - o.x).abs() + (q[1] - o.z).abs() > 4.0 })).count();
    c.check(bewegt >= 2 && s.gefecht.as_ref().is_some_and(|g| g.panzer.iter().all(|p| !p.zerstoert())), || format!("in der Übung fahren {bewegt} Fahrzeuge"));
    let z = summe(a(&s));
    c.check(z == SUMME, || format!("die Funde haben die Summe {z:#018x} statt {SUMME:#018x}"));
    for z in zeilen {
        c.note(&z);
    }
    c.note(&format!("{drin} von {} in ihrer Ellipse, in der Mitte {:.0} m daneben; {bewegt} fahren; Summe {z:#018x}", f.len(), weit.get(weit.len() / 2).copied().unwrap_or(0.0)));
    Ok(())
}

fn seiten(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, &[(Art::T90M, 150.0, -450.0), (Art::Leopard, -400.0, 100.0)])?;
    if let Some(g) = s.gefecht.as_mut() {
        g.seite = 1;
        (g.panzer[0].seite, g.panzer[2].seite) = (1, 0);
    }
    rund(&mut s, [0.0, 0.0], 2200.0, 900.0, 90.0, &NICHTS);
    let wer: Vec<usize> = a(&s).funde.iter().map(Fund::wessen).collect();
    c.check(wer == [2], || format!("für Rot wird {wer:?} gefunden statt der Leopard"));
    // the player gets into it on the red side: it is his
    if let Some(g) = s.gefecht.as_mut() {
        g.panzer[0].seite = 0;
    }
    let mut s = spiel(g, &[(Art::T90M, 150.0, -450.0)])?;
    c.check(s.panzer_aussteigen(), || String::from("man kommt nicht heraus"));
    if let Some(g) = s.gefecht.as_mut() {
        g.seite = 1;
    }
    s.benutzen("panzer:0");
    s.tick(&NICHTS);
    c.check(s.panzer().is_some_and(|p| p.pegasus().is_some() && p.seite == 1), || String::from("der Pegasus fliegt nicht für die Seite des Spielers"));
    Ok(())
}

fn gefecht(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // ---- without it: nothing is found, nobody knows anything
    let andere = [(Art::T90M, 60.0, -900.0), (Art::Bmp3, 160.0, -900.0), (Art::Gepard, 260.0, -900.0)];
    let bau = |fliegt: bool| -> Result<Spiel, String> {
        let mut s = spiel(g, &andere)?;
        for (x, a) in [(0.0, Art::Leopard), (120.0, Art::Puma)] {
            let o = (Vec3::new(x, g.hoehe(x, 500.0) + 0.05, 500.0), 0.0);
            s.panzer_dazu(a, o, o);
            if let Some(g) = s.gefecht.as_mut() {
                g.partei(0);
            }
        }
        if fliegt {
            fuehren(&mut s, Vec3::new(0.0, 900.0, 1700.0), Vec3::new(1.0, 0.0, 0.0));
            if let Some(k) = s.gefecht.as_mut().and_then(|g| g.panzer[0].kabine_mut()) {
                (k.bahn, k.besetzt) = (Bahn { an: true, ..Bahn::default() }, true);
            }
        }
        s.tick(&Eingabe { gefecht: true, ..NICHTS });
        Ok(s)
    };
    let mut ohne = bau(false)?;
    let mut mit = bau(true)?;
    let mut hatte = 0;
    // (the one with the radar is a wreck from the start: nobody hears it, in a fight neither)
    if let Some(g) = mit.gefecht.as_mut() {
        g.panzer[3].schaden.ende = Some(game2_core::panzer::Untergang { ende: game2_core::panzer::Ende::Ausgebrannt, seit: 0.0, knall: false, wrack: true, turm_ab: None, stuerzt: false });
    }
    for _ in 0..60 * 45 {
        ohne.tick(&NICHTS);
        mit.tick(&NICHTS);
        hatte += u32::from(a(&mit).gemeldet().any(Fund::genau));
    }
    c.check(a(&ohne).funde.is_empty() && !a(&ohne).an && a(&ohne).signale.is_empty(), || String::from("ohne Pegasus in der Luft wird etwas gefunden"));
    c.check(a(&mit).an && !a(&mit).uebung && !a(&mit).funde.is_empty() && hatte > 0, || format!("im Gefecht findet es {} Fahrzeuge", a(&mit).funde.len()));
    c.check(a(&mit).funde.iter().all(|f| f.wessen() != 3), || String::from("im Gefecht wird ein Wrack gehört"));
    c.check(mit.gefecht.as_ref().is_some_and(|g| g.panzer[0].kreist() && g.an), || String::from("im Gefecht kreist es nicht weiter"));
    Ok(())
}

fn karte(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut k = crate::spielerkarte::Spielerkarte::default();
    k.flaeche = [0, 0, 1000, 700];
    k.funde.push((1, [200.0, -300.0]));
    let m = crate::spielerkarte::mpp(k.stufe);
    k.setzen([200.0 + 10.0 * m, -300.0]);
    k.setzen([200.0 + 40.0 * m, -300.0]);
    c.check(k.marken[0].ort == [200.0, -300.0] && k.marken[1].ort == [200.0 + 40.0 * m, -300.0], || format!("die Marken: {:?}", k.marken));
    // ---- the ways are there only for who is in the plane
    let vier = plat::KC_1 + 4;
    c.check(!k.taste(vier, 0), || String::from("ohne den Pegasus gibt es die Marke Kreis"));
    k.fliegt = true;
    c.check(k.taste(vier + 1, 0), || String::from("im Pegasus gibt es die Marke Rennbahn nicht"));
    k.setzen([100.0, 400.0]);
    c.check(k.bahn == Some(([100.0, 400.0], Form::Rennbahn)) && k.marken.len() == 2, || format!("die Rennbahn auf der Karte: {:?}", k.bahn));
    let mut s = spiel(g, &[(Art::T90M, 150.0, -450.0)])?;
    fuehren(&mut s, Vec3::new(0.0, 900.0, 1700.0), Vec3::new(1.0, 0.0, 0.0));
    s.bahn_legen([100.0, 400.0], Form::Rennbahn);
    c.check(s.panzer().and_then(|p| p.pegasus()).is_some_and(|k| k.1.bahn.an && k.1.bahn.mitte == [100.0, 400.0] && k.1.bahn.form == Form::Rennbahn), || String::from("die Bahn der Karte kommt nicht beim Autopiloten an"));
    // ---- the howitzer: a digit lays its map on the find
    let mut s = spiel(g, &[(Art::T90M, 150.0, -450.0)])?;
    let o = (Vec3::new(300.0, g.hoehe(300.0, 650.0) + 0.05, 650.0), 0.0);
    s.panzer_dazu(Art::Pzh2000, o, o);
    rund(&mut s, [0.0, 0.0], 2200.0, 900.0, 80.0, &NICHTS);
    c.check(s.panzer_aussteigen() || s.panzer().is_some(), || String::from("aussteigen"));
    s.benutzen("panzer:2");
    let takt = |s: &mut Spiel, e: Eingabe| rund(s, [0.0, 0.0], 2200.0, 900.0, DT, &e);
    takt(&mut s, NICHTS);
    takt(&mut s, Eingabe { platz: Some(1), ..NICHTS });
    takt(&mut s, Eingabe { arbeit: true, ..NICHTS });
    let auf = s.panzer().and_then(|p| p.feuerleit);
    takt(&mut s, Eingabe { waffe: Some(0), ..NICHTS });
    let f = a(&s).gemeldet().next().map(|f| f.ort);
    let ziel = s.panzer().and_then(|p| p.feuerleit).map(|q| [q.x, q.z]);
    c.check(auf.is_some() && f.is_some() && ziel == f, || format!("die Haubitze richtet auf {ziel:?} statt {f:?}"));
    Ok(())
}

fn schirme(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use crate::schirme::{dauer, probe, Lage, Maler, Werk};
    // the same flight twice: once with a silent vehicle more
    let mut bilder = Vec::new();
    let mut maler = Maler::neu();
    for stumm in [false, true] {
        let mut s = spiel(g, &[(Art::Leopard, 150.0, -450.0), (Art::Boxer, -400.0, 100.0)])?;
        if stumm {
            // (parked by the barracks: it sends nothing)
            let o = (Vec3::new(100.0, g.hoehe(100.0, 820.0) + 0.05, 820.0), 0.0);
            s.panzer_dazu(Art::T90M, o, o);
            if let Some(g) = s.gefecht.as_mut() {
                g.partei(1);
            }
        }
        fuehren(&mut s, Vec3::new(0.0, 900.0, 2200.0), Vec3::X);
        s.tick(&NICHTS);
        let leer = Lage::von(&s).ok_or("die Bildschirme haben keinen Stand")?;
        rund(&mut s, [0.0, 0.0], 2200.0, 900.0, 60.0, &NICHTS);
        let voll = Lage::von(&s).ok_or("die Bildschirme haben keinen Stand")?;
        c.check(leer.funde.is_empty() && voll.funde.len() == 2, || format!("Funde auf den Bildschirmen: {} und {}", leer.funde.len(), voll.funde.len()));
        for n in 0..5 {
            let (a, b) = (maler.malen(n, &leer, Some(g)), maler.malen(n, &voll, Some(g)));
            c.check(a.px != b.px, || format!("Bildschirm {n} ändert sich durch zwei Funde nicht"));
            // (where three colours meet in a block of the map one of them suffers; on the whole nothing is to be seen of it)
            let (f, m) = probe(&b);
            c.check(f <= 110 && m < 1.5, || format!("Bildschirm {n}: die schnellen Blöcke liegen um höchstens {f} von 255 daneben, im Mittel {m:.2}"));
            bilder.push(b);
            if stumm {
                // (the best of three: others work on this machine too)
                let z = (0..3).map(|_| dauer(&mut maler, n, &voll, Some(g))).min_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1]))).unwrap_or_default();
                c.note(&format!("Bildschirm {n} neu: gemalt {:.2} ms, gepackt {:.2} ms", z[0], z[1]));
            }
        }
    }
    for n in 0..5 {
        c.check(bilder[n].px == bilder[n + 5].px, || format!("Bildschirm {n} verrät ein Fahrzeug, das nicht gefunden ist"));
    }
    // (the thread's pictures are the same as those painted at once, and it gives its painter back)
    let mut s = spiel(g, &[(Art::Leopard, 150.0, -450.0)])?;
    rund(&mut s, [0.0, 0.0], 2200.0, 900.0, 30.0, &NICHTS);
    let l = Lage::von(&s).ok_or("die Bildschirme haben keinen Stand")?;
    let (mut faden, mut gleich) = (Werk::default(), Werk::default());
    for n in 0..5 {
        faden.beginnen(n, &l, Some(g), true);
        let ab = plat::time_us();
        let da = loop {
            if let Some(x) = faden.holen() {
                break Some(x);
            }
            if plat::time_us() - ab > 20_000_000 {
                break None;
            }
            plat::sleep_ms(1);
        };
        c.check(da == Some((n, l.uhr, gleich.sofort(n, &l, Some(g), true))) && faden.frei(), || format!("Bildschirm {n} vom Faden ist ein anderer oder kommt nicht"));
    }
    // (nobody near it: nothing is worked out)
    let mut s = crate::t_munster::spiel(g)?;
    s.tick(&NICHTS);
    c.check(Lage::von(&s).is_none(), || String::from("ohne jemanden im Pegasus rechnen die Bildschirme"));
    Ok(())
}
