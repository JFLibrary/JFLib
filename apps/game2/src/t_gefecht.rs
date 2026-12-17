// t_gefecht -- (experiment) the tanks against each other: the checks behind game2 --test panzer, the pictures of game2 --panzer-bilder DIR
// [--nur NAME,..], and game2 --panzer-schlacht [N] [--sekunden S]: N fights in the baked town without a picture, what each of them does
//
//   platten     a plate counts by the angle it is met at: flat it throws the shell off, square on it lets it through or stops it; the same
//               shell does the same twice
//   stellen     shells from all sides into every kind: what they go through, what they break; the places hold differently
//   folgen      what a hit leaves: a torn track holds the tank until it is mended, a dead motor too, a jammed ring the turret, a gun
//               with a blow fires no more; a fire is put out, the second one is not; the ammunition throws the turret
//   duell       two crews on the plain: they see each other, lay their guns, hit, and one of them is left
//   feld        the fight of the game: it begins, everybody goes to his place; all whole again after the reset
//   strassen    from every start of the fight there is a way along the streets to the market
//   buerger     during a fight the people of the town run into the houses and stay there; after it they come out again

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart, Gruppe, Teil};
use game2_core::beschuss::{beschuss, Anflug, Ausgang, Ziel};
use game2_core::gefecht::Was;
use game2_core::panzer::{Ende, Flick};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use game2_core::welt;
use physics::{Iso, Quat, Vec3};

use crate::t_panzer::{ebene, gier, lage, lauf, p, GRAD, X};
use crate::{out, Ctx};

pub fn run(c: &mut Ctx) -> Result<(), String> {
    platten(c)?;
    stellen(c)?;
    folgen(c)?;
    duell(c)?;
    feld(c)?;
    strassen(c)?;
    buerger(c)
}

/// the tanks the tests of the armour and the fight know by heart
const VIER: [Art; 4] = [Art::Tiger, Art::Sherman, Art::Leopard, Art::Abrams];

fn ziel(art: Art) -> Result<Ziel, String> {
    Ok(Ziel { seite: 0, luft: false, ueber: 0.0, bau: alloc::sync::Arc::new(Bauart::lesen(art)?), lage: Iso::IDENTITY, turm: 0.0, rohr: 0.0, tempo: Vec3::ZERO, turm_da: true, wrack: false })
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

fn strassen(c: &mut Ctx) -> Result<(), String> {
    let s = crate::t_verkehr::platte()?;
    let Some(l) = s.leben.as_ref() else { return Err(String::from("strassen: kein Leben")) };
    let st = game2_core::panzer_ki::Strassen::aus(&l.verkehr.netz);
    let m = crate::app::PANZER_ORT;
    for (art, _, (o, _)) in crate::app::PANZER {
        let w = st.weg([o.x, o.z], [m.x, m.z], &[]);
        let mut lang = 0.0;
        let mut sprung = 0.0f64;
        for k in 1..w.len() {
            let d = physics::math::sqrt((w[k][0] - w[k - 1][0]) * (w[k][0] - w[k - 1][0]) + (w[k][1] - w[k - 1][1]) * (w[k][1] - w[k - 1][1]));
            lang += d;
            sprung = sprung.max(d);
        }
        let nah = st.naechste([o.x, o.z]).map_or(f64::MAX, |n| n.2);
        c.note(&format!("{}: {lang:.0} m auf den Straßen bis zum Markt, {nah:.1} m neben der nächsten", art.name()));
        c.check(lang < 900.0 && sprung < 70.0, || format!("strassen: {}: {lang:.0} m, der längste Schritt {sprung:.0} m", art.name()));
        if art.seite() == 1 {
            c.check(nah < 4.0 && lang > 250.0, || format!("strassen: {} beginnt {nah:.1} m neben der Straße, {lang:.0} m weit weg", art.name()));
        }
    }
    Ok(())
}

fn buerger(c: &mut Ctx) -> Result<(), String> {
    use game2_core::passanten::Tun;
    let mut s = crate::t_verkehr::platte()?;
    // (two tanks far out on plains of their own, so far apart that they do not find each other)
    for (k, art) in [Art::Tiger, Art::Abrams].into_iter().enumerate() {
        let x = X + 3000.0 * k as f64;
        welt::kiste(&mut s.sim, Vec3::new(x - 400.0, -1.0, -400.0), Vec3::new(x + 400.0, 0.0, 400.0));
        let o = (Vec3::new(x, 0.1, 0.0), 0.0);
        s.panzer_dazu(art, o, o);
    }
    let draussen = |s: &Spiel| {
        let f = s.fokus();
        s.leben.as_ref().map_or(0, |l| l.passanten.leute.iter().filter(|m| (m.ort - f).length() < 70.0 && !matches!(m.tun, Tun::Drin { .. } | Tun::Hinein { .. })).count())
    };
    lauf(&mut s, 900, &Eingabe::default());
    let vorher = draussen(&s);
    s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
    lauf(&mut s, 1500, &Eingabe::default());
    let jetzt = draussen(&s);
    lauf(&mut s, 900, &Eingabe::default());
    let dann = draussen(&s);
    s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
    lauf(&mut s, 3000, &Eingabe::default());
    let danach = draussen(&s);
    c.note(&format!("am Markt sind {vorher} Leute auf der Straße, nach 25 s Gefecht {jetzt}, nach 40 s {dann}, 50 s nach dem Ende {danach}"));
    c.check(vorher > 20 && jetzt * 3 < vorher && dann * 6 < vorher && danach > dann, || format!("buerger: {vorher}, {jetzt}, {dann}, {danach}"));
    Ok(())
}

// ---- the pictures

pub fn bilder(dir: &str) -> i32 {
    match bilder_lauf(dir.trim_end_matches(['/', '\\'])) {
        Ok(0) => 0,
        Ok(n) => {
            out(&format!("game2 --panzer-bilder: {n} Fehler\n"));
            1
        }
        Err(e) => {
            out(&format!("game2 --panzer-bilder: {e}\n"));
            1
        }
    }
}

fn bilder_lauf(dir: &str) -> Result<u32, String> {
    use crate::bilder::{ansicht, aufloesung, speichern, Studio};
    use crate::szene::Tageszeit;
    let (w, h) = aufloesung();
    let mut st = Studio::neu(w, h)?;
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let will = |n: &str| nur.as_ref().is_none_or(|l| l.iter().any(|x| n.starts_with(x.as_str())));
    crate::app::panzer_hinstellen(&mut st.s, |_| true);
    let m = Tageszeit::Morgen;
    let still = Eingabe::default();
    let mut fehler = 0;
    let lauf = |st: &mut Studio, n: u32, e: &Eingabe| -> Result<(), String> {
        for _ in 0..n {
            st.s.tick(e);
            st.bild(m);
            st.zeichnen()?;
        }
        Ok(())
    };
    // a picture from a camera in a tank's frame (None: the game's own)
    let mut foto = |st: &mut Studio, name: &str, kam: Option<(usize, [f64; 3], [f64; 3], f64)>, setzt: u32| -> Result<(), String> {
        if !will(name) {
            return Ok(());
        }
        st.bild(m);
        let alt = st.sz.bild.fov;
        st.sz.bild.im_panzer = kam.is_none();
        if kam.is_some() {
            st.sz.bild.ab = 0.05;
        }
        if let Some((i, e, z, fov)) = kam {
            let l = st.s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[i].lage(&st.s.sim));
            let v = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
            let l = Iso::new(l.pos, Quat::from_axis_angle(Vec3::Y, physics::math::atan2(v.x, v.z)));
            st.sz.bild.ansicht = ansicht(l.transform_point(Vec3::new(e[0], e[1], e[2])), l.transform_point(Vec3::new(z[0], z[1], z[2])));
            st.sz.bild.fov = fov * GRAD;
        }
        let img = st.bild_lesen(setzt)?;
        if !speichern(dir, name, &img, w, h) {
            fehler += 1;
        }
        st.sz.bild.fov = alt;
        Ok(())
    };
    lauf(&mut st, 60, &still)?;
    foto(&mut st, "start", None, 12)?;
    // ---- what they cost: frames with and without them by turns (ms: the scene's prepare on the CPU, the rest with the wait for the GPU)
    if will("kosten") {
        st.bild(m);
        let mut zeiten: [Vec<(u64, u64)>; 2] = [Vec::new(), Vec::new()];
        for k in 0..400usize {
            st.s.tick(&still);
            st.bild(m);
            let l = st.s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[1].lage(&st.s.sim));
            st.sz.bild.ansicht = ansicht(l.transform_point(Vec3::new(-4.0, 4.5, 17.0)), l.transform_point(Vec3::new(3.0, 1.0, 0.0)));
            let ohne = k / 20 % 2 == 1;
            if ohne {
                st.sz.bild.leben.gefecht.panzer.clear();
            }
            let (_, a, b) = st.off.frame_zeiten(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
            if k % 20 >= 5 {
                zeiten[usize::from(ohne)].push((a, b));
            }
        }
        let mitte = |v: &[(u64, u64)], f: fn(&(u64, u64)) -> u64| {
            let mut x: Vec<u64> = v.iter().map(f).collect();
            x.sort_unstable();
            x[x.len() / 2] as f64 / 1000.0
        };
        out(&format!("  Kosten der vier Panzer (Median): Vorbereiten {:.2} ms mit, {:.2} ohne; Bild {:.2} ms mit, {:.2} ohne\n", mitte(&zeiten[0], |t| t.0), mitte(&zeiten[1], |t| t.0), mitte(&zeiten[0], |t| t.1), mitte(&zeiten[1], |t| t.1)));
    }
    let arten: Vec<(usize, Art)> = st.s.gefecht.as_ref().map_or(Vec::new(), |g| g.panzer.iter().enumerate().map(|(i, p)| (i, p.bau.art)).collect());
    // ---- each of them as it stands
    for &(i, art) in &arten {
        let n = art.datei();
        for (wort, e, z, f) in [
            ("vorn", [4.8, 2.0, 7.8], [0.1, 1.35, 0.9], 42.0),
            ("seite", [9.5, 2.1, 1.0], [0.0, 1.3, 0.6], 48.0),
            ("hinten", [-5.2, 2.9, -7.4], [0.0, 1.3, -0.6], 42.0),
            ("laufwerk", [4.2, 1.0, 2.9], [1.4, 0.62, 0.9], 46.0),
        ] {
            foto(&mut st, &format!("{n}_{wort}"), Some((i, e, z, f)), 10)?;
        }
    }
    // ---- its seats, its drive, its track torn, a hit of each kind, its two ends
    for &(i, art) in &arten {
        let n = art.datei();
        st.s.benutzen(&format!("panzer:{i}"));
        lauf(&mut st, 50, &still)?;
        foto(&mut st, &format!("{n}_kommandant"), None, 8)?;
        foto(&mut st, &format!("{n}_luke"), Some((i, [3.0, 3.9, 2.6], [0.2, 2.7, -0.2], 42.0)), 8)?;
        for (k, wort) in [(0, "fahrer"), (1, "optik")] {
            st.s.tick(&Eingabe { platz: Some(k), ..still });
            lauf(&mut st, 40, &still)?;
            foto(&mut st, &format!("{n}_{wort}"), None, 8)?;
        }
        st.s.tick(&Eingabe { platz: Some(0), ..still });
        if p(&st.s).bau.bug_mg.is_some() {
            st.s.tick(&Eingabe { zoom: 1.0, ..still });
            lauf(&mut st, 20, &still)?;
            foto(&mut st, &format!("{n}_kzf"), None, 8)?;
            foto(&mut st, &format!("{n}_bugmg"), Some((i, [-2.6, 1.9, 4.6], [-0.5, 1.5, 1.8], 40.0)), 8)?;
        }
        st.s.tick(&Eingabe { platz: Some(2), ..still });
        // the track
        if let Some(g) = st.s.gefecht.as_mut() {
            g.panzer[i].schaden.kette[0] = DT;
        }
        lauf(&mut st, 18, &still)?;
        foto(&mut st, &format!("{n}_kette_0"), Some((i, [6.2, 1.9, 5.8], [1.0, 0.8, 1.0], 46.0)), 0)?;
        lauf(&mut st, 60, &still)?;
        foto(&mut st, &format!("{n}_kette_1"), Some((i, [6.2, 1.9, 5.8], [1.0, 0.8, 1.0], 46.0)), 0)?;
    }
    for &(i, art) in &arten {
        let n = art.datei();
        for (k, ende) in [Ende::Beschaedigt, Ende::Ausgebrannt].into_iter().enumerate() {
            if !will(&format!("{n}_ende{k}")) {
                continue;
            }
            st.s.tick(&Eingabe { zuruecksetzen: true, ..still });
            lauf(&mut st, 40, &still)?;
            schlag(&mut st.s, i);
            lauf(&mut st, 3, &still)?;
            let sim = &mut st.s.sim;
            if let Some(g) = st.s.gefecht.as_mut() {
                // (the modern ones burn out, the others' ammunition goes up)
                let offen = !g.panzer[i].waffe().pfeil();
                g.panzer[i].schaden.ende = None;
                g.beenden(sim, i, ende, ende == Ende::Ausgebrannt && offen);
            }
            let mut t = 0;
            for (b, bis) in [2u32, 14, 41, 60, 90, 170, 420].into_iter().enumerate() {
                lauf(&mut st, bis - t, &still)?;
                t = bis;
                foto(&mut st, &format!("{n}_ende{k}_{b}"), Some((i, [9.0, 3.6, 10.0], [0.0, 1.8, 0.3], 50.0)), 0)?;
            }
            foto(&mut st, &format!("{n}_ende{k}_nah"), Some((i, [4.8, 2.2, 6.6], [0.0, 1.2, 0.5], 46.0)), 0)?;
            foto(&mut st, &format!("{n}_ende{k}_hinten"), Some((i, [-6.0, 3.4, -7.4], [0.0, 1.2, -0.4], 46.0)), 0)?;
        }
    }
    Ok(fehler)
}

/// a shell into the side of a tank
fn schlag(s: &mut Spiel, i: usize) {
    let Some(g) = s.gefecht.as_mut() else { return };
    let l = g.panzer[i].lage(&s.sim);
    let von = (i + 1) % g.panzer.len();
    g.einwurf(von, l.transform_point(Vec3::new(9.0, 1.5, 0.4)), l.rot.rotate(Vec3::new(-1.0, 0.0, 0.0)), 60.0);
}

// ---- fights in the town without a picture

/// a game in the whole town, as the window has it: its ground everywhere, its edge, its life
fn ganze_stadt(st: &mut crate::bilder::Studio) -> Result<(), String> {
    let o = st.s.orte.clone();
    let mut s = Spiel::neu(o.clone(), st.s.inhalt.clone(), &[]);
    if let Some(w) = &st.sz.welt {
        game2_core::welt::grenzen_bei(&mut s.sim, w.grenze(&o));
        for [x0, z0, x1, z1] in w.luecken() {
            game2_core::welt::kiste(&mut s.sim, Vec3::new(x0, -1.3, z0), Vec3::new(x1, -0.3, z1));
        }
    }
    s.beleben();
    let mut zk = game2_core::welt::Zellkoerper::neu();
    crate::app::beginnen(&st.sz, &mut zk, &mut s.sim);
    st.s = s;
    Ok(())
}

/// game2 --panzer-schlacht [N]: what the crews do in the baked streets
pub fn schlacht(n: u32) -> i32 {
    match schlachten(n) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --panzer-schlacht: {e}\n"));
            1
        }
    }
}

fn schlachten(n: u32) -> Result<(), String> {
    let mut st = crate::bilder::Studio::neu(320, 180)?;
    ganze_stadt(&mut st)?;
    crate::app::panzer_hinstellen(&mut st.s, |_| true);
    let dauer = crate::arg("--sekunden").and_then(|v| v.parse::<f64>().ok()).unwrap_or(240.0);
    lauf(&mut st.s, 60, &Eingabe::default());
    for k in 0..n {
        st.s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
        // (another moment of the town's life: other cars in the way)
        lauf(&mut st.s, 60 + 97 * k, &Eingabe::default());
        st.s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
        out(&format!("---- Gefecht {}\n", k + 1));
        let mut nr = st.s.gefecht.as_ref().and_then(|g| g.vorfaelle.last()).map_or(0, |v| v.nr);
        let mut t = 0.0;
        let mut weg = [0.0f64; 8];
        let mut vorher: Vec<Vec3> = st.s.gefecht.as_ref().map_or(Vec::new(), |g| g.panzer.iter().map(|p| p.lage(&st.s.sim).pos).collect());
        while t < dauer {
            st.s.tick(&Eingabe::default());
            t += DT;
            let Some(g) = st.s.gefecht.as_ref() else { break };
            for v in g.vorfaelle.iter().filter(|v| v.nr > nr) {
                if !matches!(v.was, Was::Einschlag | Was::Austritt) {
                    out(&format!("  {t:6.1} s  {}  {:?}{}\n", v.panzer.map_or("", |p| g.panzer[p as usize].bau.art.name()), v.was, if v.gruppe == Some(Gruppe::Turm) { " am Turm" } else { "" }));
                }
            }
            nr = g.vorfaelle.last().map_or(nr, |v| v.nr);
            for (i, p) in g.panzer.iter().enumerate() {
                let q = p.lage(&st.s.sim).pos;
                weg[i] += (q - vorher[i]).length();
                vorher[i] = q;
            }
            if (t / 10.0) as i64 != ((t - DT) / 10.0) as i64 {
                let z: Vec<String> = g.panzer.iter().enumerate().map(|(i, p)| format!("{} {:.0},{:.0} {:.0} m {:.0} %{}", p.bau.art.name(), vorher[i].x, vorher[i].z, weg[i], p.schaden.struktur * 100.0, if p.zerstoert() { String::from(" aus") } else { format!(" {:?}{}{}", g.ki[i].tun, g.ki[i].wer.map_or(String::new(), |w| format!(" {w:?}")), if g.ki[i].ziel.is_some() { " sieht" } else { "" }) })).collect();
                out(&format!("  {t:6.1} s  {}\n", z.join("  |  ")));
            }
            if g.sieger.is_some() {
                out(&format!("  {t:6.1} s  Sieger: Seite {:?}\n", g.sieger));
                break;
            }
        }
        let _ = gier(&st.s);
    }
    Ok(())
}

/// game2 --panzer-plaetze [--bei X,Z,R]: where a tank has room in the baked town: a map of the places, a digit for how many of eight
/// yaws fit (the first that does: one in twelve o'clock steps of 22.5 degrees), `s` on a lane, `b` on the rails
pub fn plaetze() -> i32 {
    let Ok(mut st) = crate::bilder::Studio::neu(320, 180) else { return 1 };
    if ganze_stadt(&mut st).is_err() {
        return 1;
    }
    let v: Vec<f64> = crate::arg("--bei").map_or(Vec::new(), |a| a.split(',').filter_map(|x| x.parse().ok()).collect());
    let (mx, mz, r) = if v.len() == 3 { (v[0], v[1], v[2]) } else { (-255.0, -20.0, 50.0) };
    let welt = physics::Filter::mask(game2_core::welt::EBENE_WELT | game2_core::welt::EBENE_TUER | game2_core::welt::EBENE_LEUTE);
    let kasten = physics::Shape::cuboid(Vec3::new(2.15, 0.85, 4.3));
    let Some(l) = st.s.leben.as_ref() else { return 1 };
    // (--fein: what stands there, half a metre a character)
    if crate::flag("--fein") {
        let klein = physics::Shape::cuboid(Vec3::new(0.24, 0.8, 0.24));
        let n = (2.0 * r) as i32;
        for j in -n..=n {
            let mut zeile = format!("{:7.1} ", mz + 0.5 * j as f64);
            for i in -n..=n {
                let (x, z) = (mx + 0.5 * i as f64, mz + 0.5 * j as f64);
                let y = st.s.sim.world().ray_cast(Vec3::new(x, 3.0, z), Vec3::new(0.0, -1.0, 0.0), 8.0, &welt).map(|(_, h)| h.point.y);
                let mut im = Vec::new();
                st.s.sim.world().overlap(&klein, &Iso::at(Vec3::new(x, y.unwrap_or(0.0).min(0.6) + 1.2, z)), &welt, &mut im);
                zeile.push(match y {
                    None => ' ',
                    Some(_) if !im.is_empty() => '#',
                    Some(y) => char::from(b'a' + ((y + 1.0) * 10.0).clamp(0.0, 25.0) as u8),
                });
            }
            out(&format!("{zeile}\n"));
        }
        return 0;
    }
    let n = (r / 1.5) as i32;
    for j in -n..=n {
        let z = mz + 1.5 * j as f64;
        let mut zeile = format!("{z:7.1} ");
        for i in -n..=n {
            let x = mx + 1.5 * i as f64;
            let hoehe = |x: f64, z: f64| st.s.sim.world().ray_cast(Vec3::new(x, 3.0, z), Vec3::new(0.0, -1.0, 0.0), 8.0, &welt).map(|(_, h)| h.point.y);
            let Some(y) = hoehe(x, z) else {
                zeile.push(' ');
                continue;
            };
            let (mut gut, mut erst) = (0, 0);
            for g in 0..8 {
                let w = g as f64 * core::f64::consts::PI / 8.0;
                let (s, c) = physics::math::sincos(w);
                let eben = [(1.8, 3.4), (-1.8, 3.4), (1.8, -3.4), (-1.8, -3.4)].iter().all(|(a, b)| hoehe(x + a * c + b * s, z - a * s + b * c).is_some_and(|h| (h - y).abs() < 0.25));
                let mut im = Vec::new();
                st.s.sim.world().overlap(&kasten, &Iso::new(Vec3::new(x, y + 1.25, z), Quat::from_axis_angle(Vec3::Y, w)), &welt, &mut im);
                if eben && im.is_empty() {
                    if gut == 0 {
                        erst = g;
                    }
                    gut += 1;
                }
            }
            let spur = l.verkehr.netz.spuren.iter().map(|s| s.weg.naechster([x, z]).abstand.abs()).chain(l.verkehr.netz.wege.iter().map(|s| s.weg.naechster([x, z]).abstand.abs())).fold(f64::MAX, f64::min);
            let bahn = l.bahn.linie.weg.naechster([x, z]).abstand.abs();
            let _ = erst;
            let spur = if crate::flag("--auch-strassen") { 99.0 } else { spur };
            let bahn = if crate::flag("--auch-strassen") { 99.0 } else { bahn };
            zeile.push(if bahn < 3.4 { 'b' } else if spur < 3.4 { 's' } else if gut == 0 { '.' } else { char::from(b'0' + gut as u8) });
        }
        out(&format!("{zeile}\n"));
    }
    out(&format!("x von {} bis {} in Schritten von 1.5\n", mx - 1.5 * n as f64, mx + 1.5 * n as f64));
    0
}
