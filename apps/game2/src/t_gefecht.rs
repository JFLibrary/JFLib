// t_gefecht -- (Munster) the vehicles against each other on a plain: the checks behind game2 --test panzer (a fight on the training area without a
// picture: game2 --munster-schlacht, t_munster.rs)
//
//   platten     a plate counts by the angle it is met at: flat it throws the shell off, square on it lets it through or stops it; the same
//               shell does the same twice
//   stellen     shells from all sides into every kind: what they go through, what they break; the places hold differently
//   folgen      what a hit leaves: a torn track holds the tank until it is mended, a dead motor too, a jammed ring the turret, a gun
//               with a blow fires no more; a fire is put out, the second one is not; the ammunition throws the turret
//   duell       two crews on the plain: they see each other, lay their guns, hit, and one of them is left
//   feld        the fight of the game: it begins, everybody goes to his place; all whole again after the reset

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart, Teil};
use game2_core::beschuss::{beschuss, Anflug, Ausgang, Ziel};
use game2_core::gefecht::Was;
use game2_core::panzer::{Ende, Flick};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::{Iso, Vec3};

use crate::t_panzer::{ebene, lage, lauf, p, GRAD, X};
use crate::{out, Ctx};

pub fn run(c: &mut Ctx) -> Result<(), String> {
    platten(c)?;
    stellen(c)?;
    folgen(c)?;
    duell(c)?;
    feld(c)
}

/// the tanks the tests of the armour and the fight know by heart
const VIER: [Art; 4] = [Art::Tiger, Art::Sherman, Art::Leopard, Art::Abrams];

fn ziel(art: Art) -> Result<Ziel, String> {
    Ok(Ziel { seite: 0, luft: false, ueber: 0.0, bau: alloc::sync::Arc::new(Bauart::lesen(art)?), lage: Iso::IDENTITY, turm: 0.0, rohr: 0.0, tempo: Vec3::ZERO, turm_da: true, wrack: false, geparkt: false, stoert: false, land: None, reste: None, offen: false, last: None })
}

/// a shell of one kind from 100 m away to a point, from a direction (degrees round the tank, 0 from the front, 90 from its left), so high
fn anflug(von: Art, z: Vec3, grad: f64, hoch: f64, nr: u32) -> Result<Anflug, String> {
    let w = Bauart::lesen(von)?.w.waffen[0];
    let (s, c) = physics::math::sincos(grad * GRAD);
    let o = z + Vec3::new(s, physics::math::sin(hoch * GRAD), c) * 100.0;
    Ok(Anflug { von: o, richtung: (z - o).normalize_or_zero(), kaliber: w.kaliber, pfeil: w.pfeil(), durchschlag: w.durchschlag - 0.1 * w.abfall, splitter: w.splitter, wirkung: w.wirkung, nr })
}

fn platten(c: &mut Ctx) -> Result<(), String> {
    let t = ziel(Art::Tiger)?;
    let seite = Vec3::new(1.5, 1.5, 0.0);
    // ---- the Sherman's shell on the side of the Tiger: square on it goes through, flat along the side it glances off
    let schuss = |grad: f64, nr: u32| -> Result<_, String> { Ok(beschuss(&t, &anflug(Art::Sherman, seite, grad, 0.0, nr)?)) };
    let gerade = schuss(90.0, 1)?.ok_or("platten: die Seite verfehlt")?;
    c.check(gerade.ausgang == Ausgang::Durchschlagen && (gerade.wirksam - 80.0).abs() < 1.0, || format!("platten: quer auf die Seite: {:?}, {:.0} mm", gerade.ausgang, gerade.wirksam));
    let schraeg = schuss(142.0, 1)?.ok_or("platten: die Seite verfehlt")?;
    c.check(schraeg.ausgang == Ausgang::Gestoppt && schraeg.wirksam > 125.0, || format!("platten: unter 52 Grad: {:?}, {:.0} mm", schraeg.ausgang, schraeg.wirksam));
    let flach = schuss(168.0, 1)?.ok_or("platten: die Seite verfehlt")?;
    c.check(flach.ausgang == Ausgang::Abgeprallt, || format!("platten: unter 78 Grad: {:?}", flach.ausgang));
    // ---- the same twice
    c.check(schuss(90.0, 77)? == schuss(90.0, 77)?, || String::from("platten: derselbe Schuss zweimal anders"));
    // ---- past it, over it
    let vorbei = Anflug { von: Vec3::new(0.0, 8.0, 100.0), ..anflug(Art::Sherman, seite, 0.0, 0.0, 1)? };
    c.check(beschuss(&t, &Anflug { richtung: Vec3::new(0.0, 0.0, -1.0), ..vorbei }).is_none(), || String::from("platten: drüber und doch getroffen"));
    Ok(())
}

fn stellen(c: &mut Ctx) -> Result<(), String> {
    let mut zeilen: Vec<String> = Vec::new();
    for auf in VIER {
        let z = ziel(auf)?;
        let (wm, tm) = (z.wanne_mitte(), z.turm_mitte());
        for von in VIER {
            if von.seite() == auf.seite() {
                continue;
            }
            let mut teile: Vec<String> = Vec::new();
            let mut mittel = [0.0f64; 2];
            for (wort, grad) in [("vorn", 0.0), ("schräg", 35.0), ("Seite", 90.0), ("Heck", 180.0)] {
                for (k, (wo, p)) in [("Wanne", wm), ("Turm", tm)].into_iter().enumerate() {
                    // (thirty shells about the place)
                    let (mut durch, mut struktur, mut ab, mut knall) = (0, 0.0, 0, 0);
                    for n in 0..30u32 {
                        let um = Vec3::new(0.35 * physics::math::sin(n as f64 * 2.1), 0.22 * physics::math::sin(n as f64 * 1.3 + 0.5), 0.35 * physics::math::sin(n as f64 * 0.9 + 2.0));
                        let Some(e) = beschuss(&z, &anflug(von, p + um, grad, 0.6, 100 + n)?) else { continue };
                        match e.ausgang {
                            Ausgang::Durchschlagen => {
                                durch += 1;
                                struktur += e.struktur;
                                knall += u32::from(e.teile.iter().any(|t| t.1 > 0.6 && matches!(z.bau.module[t.0].teil, Teil::Munition(_))));
                            }
                            Ausgang::Abgeprallt => ab += 1,
                            _ => {}
                        }
                    }
                    if wort == "vorn" {
                        mittel[0] += durch as f64 / 60.0;
                    } else if wort == "Seite" {
                        mittel[1] += durch as f64 / 60.0;
                    }
                    let _ = k;
                    teile.push(format!("{wo} {wort} {durch}/30{}{}{}", if durch > 0 { format!(" (je {:.0} %)", 100.0 * struktur / durch as f64) } else { String::new() }, if ab > 0 { format!(" {ab} ab") } else { String::new() }, if knall > 0 { format!(" {knall} Mun") } else { String::new() }));
                }
            }
            zeilen.push(format!("{} auf {}: {}", von.name(), auf.name(), teile.join(", ")));
            // (the side is never harder than the front)
            c.check(mittel[1] >= mittel[0] - 1e-9 && mittel[1] > 0.2, || format!("stellen: {} auf {}: vorn {:.2}, Seite {:.2}", von.name(), auf.name(), mittel[0], mittel[1]));
        }
    }
    for z in &zeilen {
        c.note(z);
    }
    Ok(())
}

/// a Tiger with the player in it, a Sherman at his side to be shot at, both on the plain
fn zwei() -> Result<Spiel, String> {
    let mut s = ebene()?;
    for (art, x, z) in [(Art::Tiger, 0.0, 0.0), (Art::Sherman, 0.0, -120.0)] {
        let o = (Vec3::new(X + x, 0.0, z), 0.0);
        s.panzer_dazu(art, o, o);
    }
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 60, &Eingabe::default());
    Ok(s)
}

fn kaputt(s: &mut Spiel, i: usize, was: impl Fn(Teil) -> bool, h: f64) {
    if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)) {
        for k in 0..p.bau.module.len() {
            if was(p.bau.module[k].teil) {
                p.schaden.teile[k] = h;
            }
        }
    }
}

fn folgen(c: &mut Ctx) -> Result<(), String> {
    let vor = Eingabe { vor: 1.0, ..Eingabe::default() };
    // ---- a torn track
    let mut s = zwei()?;
    if let Some(g) = s.gefecht.as_mut() {
        g.panzer[0].schaden.kette[0] = DT;
    }
    let von = lage(&s).pos;
    lauf(&mut s, 300, &vor);
    let weg = (lage(&s).pos - von).length();
    c.check(weg < 0.4 && p(&s).stand(&s.sim).liegt == [1.0, 0.0], || format!("folgen: mit gerissener Kette {weg:.2} m weit"));
    c.check(p(&s).schaden.flickt.is_some_and(|f| f.0 == Flick::Kette(0)), || format!("folgen: geflickt wird {:?}", p(&s).schaden.flickt));
    lauf(&mut s, 600, &Eingabe::default());
    c.check(p(&s).schaden.kette == [0.0; 2], || String::from("folgen: die Kette ist nach 10 s nicht geflickt"));
    lauf(&mut s, 300, &vor);
    c.check((lage(&s).pos - von).length() > 4.0, || String::from("folgen: mit geflickter Kette fährt er nicht"));
    // ---- the motor
    let mut s = zwei()?;
    kaputt(&mut s, 0, |t| t == Teil::Motor, 0.0);
    let von = lage(&s).pos;
    lauf(&mut s, 300, &vor);
    c.check((lage(&s).pos - von).length() < 0.4 && p(&s).drehzahl < 1.0, || String::from("folgen: ohne Motor fährt er"));
    lauf(&mut s, 900, &Eingabe::default());
    c.check(p(&s).teil(|t| t == Teil::Motor) > 0.4, || String::from("folgen: der Motor wird nicht geflickt"));
    // ---- barrel to armour: the muzzle is behind the other's turret, the shell meets it
    let mut s = ebene()?;
    for (art, x, g) in [(Art::Leopard, 0.0, 0.0), (Art::Sherman, -5.2, 0.0)] {
        let o = (Vec3::new(X + x, 0.0, 0.0), g);
        s.panzer_dazu(art, o, o);
    }
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    s.tick(&Eingabe { platz: Some(1), ..Eingabe::default() });
    if let Some(g) = s.gefecht.as_mut() {
        (g.panzer[0].turm, g.panzer[0].rohr) = (90.0 * GRAD, 0.0);
    }
    lauf(&mut s, 2, &Eingabe::default());
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    lauf(&mut s, 4, &Eingabe::default());
    let m = s.gefecht.as_ref().and_then(|g| g.meldung.clone());
    c.check(m.as_ref().is_some_and(|m| m.art == Art::Sherman && m.ausgang == Ausgang::Durchschlagen), || format!("folgen: aus nächster Nähe: {m:?}"));
    // ---- the ring, the gun
    let mut s = zwei()?;
    kaputt(&mut s, 0, |t| matches!(t, Teil::Turmkranz | Teil::Geschuetz), 0.0);
    s.tick(&Eingabe { platz: Some(1), ..Eingabe::default() });
    lauf(&mut s, 120, &Eingabe { seite: 1.0, feuer: true, ..Eingabe::default() });
    c.check(p(&s).turm.abs() < 1e-6 && p(&s).schuss.is_none() && p(&s).rohr < 0.0, || format!("folgen: Turm {:.2}, Schuss {:?}, Rohr {:.2}", p(&s).turm / GRAD, p(&s).schuss, p(&s).rohr / GRAD));
    // ---- a fire: once it is put out, then it is not
    let mut s = zwei()?;
    let brennen = |s: &mut Spiel| {
        if let Some(g) = s.gefecht.as_mut() {
            g.panzer[0].schaden.brennt = DT;
        }
    };
    brennen(&mut s);
    lauf(&mut s, 260, &Eingabe::default());
    c.check(p(&s).schaden.brennt == 0.0 && p(&s).schaden.loescher == 0 && !p(&s).zerstoert(), || format!("folgen: das Feuer: {:?}", p(&s).schaden));
    brennen(&mut s);
    lauf(&mut s, 700, &Eingabe::default());
    c.check(!p(&s).zerstoert(), || String::from("folgen: nach 12 s schon ausgebrannt"));
    lauf(&mut s, 200, &Eingabe::default());
    let e = p(&s).schaden.ende;
    c.check(e.is_some_and(|e| e.ende == Ende::Ausgebrannt && e.knall && e.wrack && e.turm_ab.is_some()), || format!("folgen: durchgebrannt: {e:?}"));
    // ---- the turret comes down beside or on the hull and stays there; the player is still in his seat and can get out
    let oben = p(&s).stand(&s.sim).turm_ab.map_or(0.0, |t| t.pos.y);
    lauf(&mut s, 360, &Eingabe::default());
    let t = p(&s).stand(&s.sim).turm_ab.ok_or("folgen: der Turm ist weg")?;
    let d = t.pos - lage(&s).pos;
    let gefallen = s.gefecht.as_ref().is_some_and(|g| g.vorfaelle.iter().any(|v| v.was == Was::Aufschlag));
    c.note(&format!("der Turm flog {oben:.1} m hoch und liegt {:.1} m neben der Wanne", physics::math::sqrt(d.x * d.x + d.z * d.z)));
    c.check(t.pos.y < 4.0 && d.length() < 14.0 && gefallen, || format!("folgen: der Turm liegt bei {d:?}, aufgeschlagen: {gefallen}"));
    lauf(&mut s, 600, &Eingabe::default());
    let u = p(&s).stand(&s.sim).turm_ab.ok_or("folgen: der Turm ist weg")?;
    c.check((u.pos - t.pos).length() < 0.6, || format!("folgen: der Turm rutscht {:.2} m", (u.pos - t.pos).length()));
    s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
    c.check(s.modus == Modus::ZuFuss, || String::from("folgen: aus dem Wrack kommt er nicht heraus"));
    // ---- a shell of the player's into the Sherman: it arrives, the player reads of it, the parked one wakes
    let mut s = zwei()?;
    if let Some(g) = s.gefecht.as_mut() {
        g.panzer[0].rohr = -0.004;
    }
    s.tick(&Eingabe { platz: Some(1), ..Eingabe::default() });
    lauf(&mut s, 60, &Eingabe::default());
    let mut schuesse = 0;
    for _ in 0..2400 {
        let vorher = p(&s).schuss.map_or(0, |x| x.nr);
        s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
        schuesse += p(&s).schuss.map_or(0, |x| x.nr) - vorher;
        if s.gefecht.as_ref().is_some_and(|g| g.panzer[1].zerstoert()) {
            break;
        }
    }
    let g = s.gefecht.as_ref().ok_or("folgen: kein Gefecht")?;
    c.check(g.panzer[1].zerstoert() && g.an, || format!("folgen: der Sherman hält {schuesse} Schüsse aus: {:?}", g.panzer[1].schaden));
    c.check(g.meldung.as_ref().is_some_and(|m| m.art == Art::Sherman || m.auf_mich), || format!("folgen: die Meldung: {:?}", g.meldung));
    c.note(&format!("der Sherman von hinten: nach {schuesse} Schüssen {:?}", g.panzer[1].schaden.ende.map(|e| (e.ende, e.knall))));
    Ok(())
}

/// what came of a fight of crews on the plain
fn kampf(a: Art, b: Art, weit: f64, quer: f64, nach: u32) -> Result<(Option<u8>, f64, u32, u32), String> {
    let mut s = ebene()?;
    let (oa, ob) = ((Vec3::new(X, 0.0, 0.0), 0.0), (Vec3::new(X + quer, 0.0, -weit), core::f64::consts::PI));
    s.panzer_dazu(a, oa, oa);
    s.panzer_dazu(b, ob, ob);
    lauf(&mut s, 30 + nach, &Eingabe::default());
    s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
    let mut t = 0.0;
    let (mut schuesse, mut treffer, mut nr) = (0, 0, 0);
    let mut letzter = [0u32; 2];
    while t < 120.0 {
        s.tick(&Eingabe::default());
        t += DT;
        let g = s.gefecht.as_ref().ok_or("kampf")?;
        for (p, l) in g.panzer.iter().zip(letzter.iter_mut()) {
            let n = p.schuss.map_or(0, |x| x.nr);
            schuesse += n.saturating_sub(*l);
            *l = n;
        }
        for v in g.vorfaelle.iter().filter(|v| v.nr > nr) {
            treffer += u32::from(matches!(v.was, Was::Abpraller | Was::Gestoppt | Was::Durchschlag));
        }
        if crate::flag("--ausfuehrlich") {
            for v in g.vorfaelle.iter().filter(|v| v.nr > nr && !matches!(v.was, Was::Einschlag | Was::Austritt)) {
                let z = &g.panzer[v.panzer.map_or(0, |p| p as usize)];
                out(&format!("    {t:5.1} s  {} {:?} {:.0} % {:?}\n", z.bau.art.name(), v.was, z.schaden.struktur * 100.0, v.gruppe));
            }
        }
        nr = g.vorfaelle.last().map_or(nr, |v| v.nr);
        if g.sieger.is_some() {
            break;
        }
    }
    Ok((s.gefecht.as_ref().and_then(|g| g.sieger), t, schuesse, treffer))
}

fn duell(c: &mut Ctx) -> Result<(), String> {
    for (a, b) in [(Art::Tiger, Art::Sherman), (Art::Leopard, Art::Abrams), (Art::Tiger, Art::Abrams), (Art::Leopard, Art::Sherman)] {
        let mut gewonnen = [0; 3];
        let (mut dauer, mut sch, mut tr) = (0.0, 0, 0);
        let faelle = [(160.0, 0.0), (240.0, 60.0), (120.0, -70.0), (300.0, 20.0), (200.0, -20.0), (90.0, 10.0)];
        for (k, (w, q)) in faelle.into_iter().enumerate() {
            let (s, t, n, m) = kampf(a, b, w, q, 37 * k as u32)?;
            gewonnen[s.map_or(2, |s| s as usize)] += 1;
            (dauer, sch, tr) = (dauer + t, sch + n, tr + m);
        }
        let n = faelle.len() as f64;
        c.note(&format!("{} gegen {}: {} : {}, {} offen, im Mittel {:.0} s, {:.1} Schuss, {:.0} % Treffer", a.name(), b.name(), gewonnen[0], gewonnen[1], gewonnen[2], dauer / n, sch as f64 / n, 100.0 * tr as f64 / sch.max(1) as f64));
        c.check(gewonnen[2] <= 1 && sch > 0 && tr * 3 > sch, || format!("duell: {} gegen {}: {gewonnen:?}, {tr} Treffer von {sch}", a.name(), b.name()));
    }
    Ok(())
}

fn feld(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene()?;
    for (k, art) in VIER.into_iter().enumerate() {
        let x = X + 6.0 * k as f64;
        s.panzer_dazu(art, (Vec3::new(x, 0.0, 0.0), 0.0), (Vec3::new(x, 0.0, if art.seite() == 0 { 0.0 } else { -200.0 }), if art.seite() == 0 { 0.0 } else { core::f64::consts::PI }));
    }
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:2");
    lauf(&mut s, 30, &Eingabe::default());
    c.check(p(&s).bau.art == Art::Leopard, || format!("feld: eingestiegen in {:?}", p(&s).bau.art));
    // (nothing happens before the fight)
    let g = s.gefecht.as_ref().ok_or("feld")?;
    c.check(!g.an && g.panzer.iter().all(|p| p.schuss.is_none()), || String::from("feld: sie schießen ohne Gefecht"));
    let hier = lage(&s).pos;
    s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
    let g = s.gefecht.as_ref().ok_or("feld")?;
    c.check(g.an && (lage(&s).pos - hier).length() < 0.1 && (g.panzer[1].lage(&s.sim).pos.z + 200.0).abs() < 1.0, || String::from("feld: die Plätze"));
    lauf(&mut s, 3600, &Eingabe::default());
    let g = s.gefecht.as_ref().ok_or("feld")?;
    let stand: Vec<String> = g.panzer.iter().map(|p| format!("{} {:.0} %{}", p.bau.art.name(), p.schaden.struktur * 100.0, if p.zerstoert() { " zerstört" } else { "" })).collect();
    c.note(&format!("nach einer Minute: {}", stand.join(", ")));
    c.check(g.panzer.iter().any(|p| p.zerstoert()), || String::from("feld: nach einer Minute ist noch keiner zerstört"));
    s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
    lauf(&mut s, 60, &Eingabe::default());
    let g = s.gefecht.as_ref().ok_or("feld")?;
    let heil = g.panzer.iter().enumerate().all(|(i, p)| !p.zerstoert() && p.schaden.struktur == 1.0 && (p.lage(&s.sim).pos - Vec3::new(X + 6.0 * i as f64, 0.0, 0.0)).length() < 0.3);
    c.check(heil && !g.an && g.sieger.is_none() && s.modus == Modus::ImPanzer, || String::from("feld: nach dem Aufstellen"));
    Ok(())
}
