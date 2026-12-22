// t_flug -- (Munster) game2 --test flug: every helicopter on the plain of t_panzer, flown by the game's own input
//
//   zahlen      its files can be read; its rotor is over its hull, the parts that keep it up are there
//   start       nobody in it: it stands; the rotor needs its time to run up, then it rises and, without a key, keeps its height
//   flug        ahead: near its top speed, nose down, level in height; without a key it comes to a stand; back and round about as asked
//   landung     down to the ground: softly, unharmed; only there one may get out
//   kanone      the gunner's sight stays on its place in the world, the gun follows as far as it can; its shell meets what the sight shows
//   ausfall     without a motor it goes down fast, with the flare it can be survived; without its tail rotor it turns round itself; without a
//               rotor it falls and is a wreck
//   mauer       into a wall at speed it is a wreck; the blades near one push it off
//   gefecht     its own crew against a tank: it takes off, stands off, hits it, is hit
//   grenze      it does not fly out of its ground nor higher than it may

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart, Teil};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use game2_core::welt;
use physics::Vec3;

use crate::t_panzer::{ebene, gier, lage, lauf, neigung, p, GRAD, X};
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    let mut alle = || -> Result<(), String> {
        for art in Art::ALLE {
            let b = Bauart::lesen(art)?;
            // (one with wings: t_jet.rs)
            if b.luft.is_none() || art.jet().is_some() {
                continue;
            }
            zahlen(c, &b);
            start(c, art)?;
            flug(c, art)?;
            landung(c, art)?;
            if !b.w.waffen.is_empty() {
                kanone(c, art)?;
            }
            ausfall(c, art)?;
            mauer(c, art)?;
            grenze(c, art)?;
            // (what only waits on the park has no crew of its own)
            if !art.wartet() {
                gefecht(c, art)?;
            }
        }
        for art in Art::ALLE.into_iter().filter(|a| a.werte().radar && !a.wartet()) {
            flak(c, art)?;
        }
        for art in Art::ALLE.into_iter().filter(|a| a.jet().is_none() && !a.fliegt()) {
            rakete(c, art)?;
        }
        Ok(())
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

fn hoch() -> Eingabe {
    Eingabe { bremse: true, ..Eingabe::default() }
}

fn zahlen(c: &mut Ctx, b: &Bauart) {
    let (n, Some(f)) = (b.art.name(), b.luft.as_ref()) else { return };
    c.check(f.rotor.y > b.mitte.y + b.halb.y - 0.5 && f.rotor_r > 4.0, || format!("{n}: der Rotor liegt auf {:.2} m und misst {:.2} m", f.rotor.y, f.rotor_r));
    for t in [Teil::Motor, Teil::Getriebe, Teil::Rotor, Teil::Tank, Teil::Cockpit, Teil::Optik, Teil::Geschuetz] {
        // (a transport helicopter has no gun)
        if t == Teil::Geschuetz && b.w.waffen.is_empty() { continue; }
        c.check(b.module.iter().any(|m| m.teil == t), || format!("{n}: {t:?} fehlt"));
    }
    // (it turns about one axle that stays where it is, tilted as its data say)
    let achse = |w: f64| game2_core::flug::heckrotor_iso(b, w).map(|i| i.rot.rotate(Vec3::X));
    c.check(achse(0.0).is_none_or(|a| achse(0.7).is_some_and(|d| (d - a).length() < 1e-9) && (a.x - physics::math::cos(f.heckrotor_neigung)).abs() < 1e-9 && a.z.abs() < 1e-9), || format!("{n}: der Heckrotor taumelt: {:?} {:?}", achse(0.0), achse(0.7)));
    c.check(f.heckrotor.is_some() == b.module.iter().any(|m| m.teil == Teil::Heckrotor), || format!("{n}: der Heckrotor in den Maßen und in der Panzerung"));
    c.check(!f.behaelter.is_empty() || !b.w.waffen.iter().any(|w| w.flug == game2_core::waffen::Flug::Rakete), || format!("{n}: Raketen ohne Behälter"));
    c.check(!b.raketen.is_empty() || !b.w.waffen.iter().any(|w| w.flug == game2_core::waffen::Flug::Lenk), || format!("{n}: Lenkflugkörper ohne Starter"));
}

/// the helicopter on the plain facing -z, the player in it (outside camera)
fn besetzt(art: Art) -> Result<Spiel, String> {
    let mut s = ebene()?;
    let o = (Vec3::new(X, 0.0, 0.0), 0.0);
    s.panzer_dazu(art, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 10, &Eingabe::default());
    Ok(s)
}

/// in the air, about `h` metres up, standing
fn oben(art: Art, h: f64) -> Result<Spiel, String> {
    let mut s = besetzt(art)?;
    for _ in 0..60 * 60 {
        s.tick(&hoch());
        if lage(&s).pos.y > h - 5.0 {
            break;
        }
    }
    lauf(&mut s, 60 * 5, &Eingabe::default());
    Ok(s)
}

fn v(s: &Spiel) -> Vec3 {
    s.sim.velocity(p(s).koerper).map_or(Vec3::ZERO, |v| v.0)
}

fn luft(s: &Spiel) -> bool {
    p(s).flug.as_ref().is_some_and(|f| f.luft)
}

fn kaputt(s: &mut Spiel, t: Teil) {
    if let Some(q) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(0)) {
        for k in 0..q.bau.module.len() {
            if q.bau.module[k].teil == t {
                q.schaden.teile[k] = 0.0;
            }
        }
    }
}

fn start(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = besetzt(art)?;
    let l = lage(&s);
    c.check(l.pos.y.abs() < 0.06 && neigung(&l) < 1.5, || format!("{n}: es steht auf {:.3} m, {:.1} Grad schief", l.pos.y, neigung(&l)));
    c.check(!luft(&s), || format!("{n}: es fliegt, ohne dass jemand es will"));
    let mut t = 0;
    while !luft(&s) && t < 1200 {
        s.tick(&hoch());
        t += 1;
    }
    let nach = t as f64 * DT;
    c.check(nach > 2.5 && nach < 8.0, || format!("{n}: es hebt nach {nach:.1} s ab"));
    lauf(&mut s, 60 * 6, &hoch());
    let steigt = v(&s).y;
    c.check((steigt / p(&s).bau.w.kraft - 1.0).abs() < 0.12, || format!("{n}: es steigt mit {steigt:.1} m/s"));
    lauf(&mut s, 60 * 7, &Eingabe::default());
    let h = lage(&s).pos.y;
    lauf(&mut s, 60 * 10, &Eingabe::default());
    let l = lage(&s);
    c.check((l.pos.y - h).abs() < 0.3 && v(&s).length() < 0.2 && neigung(&l) < 1.5, || format!("{n}: es schwebt nicht still: {:.2} m Unterschied, {:.2} m/s, {:.1} Grad", l.pos.y - h, v(&s).length(), neigung(&l)));
    let ab = Vec3::new(l.pos.x - X, 0.0, l.pos.z).length();
    c.check(ab < 3.0, || format!("{n}: es ist beim Steigen {ab:.1} m abgetrieben"));
    c.check(s.platz().is_some() && s.modus == Modus::ImPanzer, || format!("{n}: der Spieler sitzt nicht mehr darin"));
    c.check(!s.panzer_aussteigen(), || format!("{n}: man kann in der Luft aussteigen"));
    c.note(&format!("{n}: hebt nach {nach:.1} s ab, steigt mit {steigt:.1} m/s"));
    Ok(())
}

fn flug(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = oben(art, 60.0)?;
    let h = lage(&s).pos.y;
    let (mut schief, mut tief) = (0.0f64, 0.0f64);
    let vor = Eingabe { vor: 1.0, ..Eingabe::default() };
    for k in 0..60 * 9 {
        s.tick(&vor);
        schief = schief.max(neigung(&lage(&s)));
        tief = tief.max((lage(&s).pos.y - h).abs());
        if k == 60 {
            let u = lage(&s).rot.rotate(Vec3::new(0.0, 0.0, 1.0)).y;
            c.check(u < -0.1, || format!("{n}: die Nase ist beim Anflug nicht unten ({u:.2})"));
        }
    }
    let w = p(&s).bau.w;
    let t = -v(&s).z;
    c.check(t > 0.55 * w.vor && t < 1.02 * w.vor, || format!("{n}: nach 9 s {t:.1} m/s, höchstens {:.1}", w.vor));
    c.check(schief < 42.0 && tief < 4.0, || format!("{n}: im Flug {schief:.0} Grad schief, {tief:.1} m aus der Höhe"));
    // a turn at speed: to the left with A, it banks
    let g0 = gier(&s);
    let mut bank = 0.0f64;
    for _ in 0..60 * 3 {
        s.tick(&Eingabe { vor: 1.0, seite: -1.0, ..Eingabe::default() });
        bank = bank.max(neigung(&lage(&s)));
    }
    let d = game::camera::wrap_angle(gier(&s) - g0) / GRAD;
    c.check(d > 18.0, || format!("{n}: die Kurve nach links dreht {d:.0} Grad"));
    c.check(bank > 20.0 && bank < 60.0, || format!("{n}: es legt sich {bank:.0} Grad in die Kurve"));
    let f = lage(&s).rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    let q = v(&s);
    let rutscht = (f.x * q.z - f.z * q.x).abs() / q.length();
    c.check(rutscht < 0.35, || format!("{n}: es rutscht quer durch die Kurve ({rutscht:.2})"));
    // the keys let go
    let mut k = 0;
    while v(&s).length() > 0.5 && k < 60 * 30 {
        s.tick(&Eingabe::default());
        k += 1;
    }
    let steht = k as f64 * DT;
    c.check(steht < 24.0, || format!("{n}: es steht erst nach {steht:.1} s"));
    // round about on the spot, back
    let g0 = gier(&s);
    lauf(&mut s, 60 * 2, &Eingabe { seite: 1.0, ..Eingabe::default() });
    let d = game::camera::wrap_angle(gier(&s) - g0) / GRAD;
    c.check(d < -60.0, || format!("{n}: im Schweben dreht es in 2 s um {d:.0} Grad nach rechts"));
    lauf(&mut s, 60 * 3, &Eingabe::default());
    lauf(&mut s, 60 * 4, &Eingabe { vor: -1.0, ..Eingabe::default() });
    let f = lage(&s).rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    c.check(v(&s).dot(f) < -0.5 * w.zurueck, || format!("{n}: rückwärts {:.1} m/s", v(&s).dot(f)));
    c.note(&format!("{n}: {t:.0} m/s nach 9 s, {schief:.0} Grad Nase, {bank:.0} Grad in der Kurve, steht nach {steht:.1} s"));
    Ok(())
}

fn landung(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = oben(art, 40.0)?;
    let mut k = 0;
    let mut hart = 0.0f64;
    while luft(&s) && k < 60 * 60 {
        s.tick(&Eingabe { sinken: true, ..Eingabe::default() });
        hart = hart.max(p(&s).flug.as_ref().map_or(0.0, |f| f.aufprall));
        k += 1;
    }
    lauf(&mut s, 120, &Eingabe::default());
    let l = lage(&s);
    c.check(!luft(&s) && l.pos.y.abs() < 0.12, || format!("{n}: es ist nicht gelandet: {:.2} m", l.pos.y));
    c.check(hart < 3.0 && p(&s).schaden.struktur > 0.999, || format!("{n}: die Landung war hart: {hart:.1} m/s, noch {:.2} ganz", p(&s).schaden.struktur));
    c.note(&format!("{n}: aus 40 m in {:.1} s unten, mit {hart:.1} m/s", k as f64 * DT));
    c.check(s.panzer_aussteigen() && s.modus == Modus::ZuFuss, || format!("{n}: am Boden kann man nicht aussteigen"));
    Ok(())
}

fn kanone(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = oben(art, 50.0)?;
    // a wall 300 m ahead
    let o = lage(&s).pos;
    welt::kiste(&mut s.sim, Vec3::new(o.x - 60.0, 0.0, o.z - 320.0), Vec3::new(o.x + 60.0, 90.0, o.z - 300.0));
    s.tick(&Eingabe { platz: Some(1), ..Eingabe::default() });
    // (as far as every gun can follow)
    lauf(&mut s, 18, &Eingabe { vor: -0.4, ..Eingabe::default() });
    lauf(&mut s, 60, &Eingabe::default());
    let a = s.ansicht();
    lauf(&mut s, 90, &Eingabe::default());
    let b = s.ansicht();
    let d = physics::math::atan2(a.forward.cross(b.forward).length(), a.forward.dot(b.forward)) / GRAD;
    c.check(d < 0.05, || format!("{n}: das Visier wandert {d:.3} Grad"));
    c.check(a.forward.y < -0.02, || format!("{n}: S senkt das Visier nicht ({:.3})", a.forward.y));
    c.check(p(&s).flug.as_ref().is_some_and(|f| f.folgt), || format!("{n}: die Kanone folgt dem Visier nicht"));
    let vorher = s.gefecht.as_ref().map_or(0, |g| g.vorfaelle.last().map_or(0, |v| v.nr));
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    lauf(&mut s, 60, &Eingabe::default());
    let v = s.ansicht();
    // (the wall, or the ground before it)
    let t = ((v.eye.z - (o.z - 300.0)) / -v.forward.z).min(v.eye.y / -v.forward.y);
    let soll = v.eye + v.forward * t;
    match s.gefecht.as_ref().and_then(|g| g.vorfaelle.iter().find(|v| v.nr > vorher)) {
        Some(x) => {
            let ab = (x.ort - soll).length();
            c.check(ab < 3.2, || format!("{n}: der Schuss liegt {ab:.1} m neben dem Visier"));
        }
        None => {
            c.check(false, || format!("{n}: der Schuss kommt nirgends an"));
        }
    }
    c.check(!luft(&s) || v_klein(&s), || format!("{n}: es schwebt nicht, während der Schütze zielt"));
    Ok(())
}

fn v_klein(s: &Spiel) -> bool {
    v(s).length() < 1.0
}

fn ausfall(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    // the motor
    let mut s = oben(art, 80.0)?;
    kaputt(&mut s, Teil::Motor);
    let mut k = 0;
    let mut sinkt = 0.0f64;
    while luft(&s) && !p(&s).zerstoert() && k < 60 * 40 {
        let unten = p(&s).flug.as_ref().map_or(0.0, |f| f.ueber);
        s.tick(&if unten < 12.0 { hoch() } else { Eingabe::default() });
        sinkt = sinkt.min(v(&s).y);
        k += 1;
    }
    c.check(sinkt < -7.0, || format!("{n}: ohne Motor sinkt es mit {sinkt:.1} m/s"));
    c.check(!p(&s).zerstoert() && p(&s).schaden.struktur > 0.5, || format!("{n}: die Notlandung zerstört es ({:.2})", p(&s).schaden.struktur));
    let mut s = oben(art, 80.0)?;
    kaputt(&mut s, Teil::Motor);
    lauf(&mut s, 60 * 14, &Eingabe::default());
    c.check(p(&s).schaden.struktur < 0.75, || format!("{n}: ohne Abfangen geschieht ihm nichts ({:.2})", p(&s).schaden.struktur));
    // the tail rotor
    if p(&s).bau.luft.as_ref().is_some_and(|f| f.heckrotor.is_some()) {
        let mut s = oben(art, 60.0)?;
        kaputt(&mut s, Teil::Heckrotor);
        lauf(&mut s, 60 * 4, &Eingabe::default());
        let w = s.sim.velocity(p(&s).koerper).map_or(0.0, |v| v.1.y);
        c.check(w.abs() > 1.8, || format!("{n}: ohne Heckrotor dreht es nur mit {w:.1} rad/s"));
    }
    // the rotor
    let mut s = oben(art, 60.0)?;
    kaputt(&mut s, Teil::Rotor);
    lauf(&mut s, 60 * 9, &Eingabe::default());
    c.check(p(&s).zerstoert(), || format!("{n}: ohne Rotor fällt es und ist noch ganz"));
    c.check(p(&s).schaden.ende.is_some_and(|e| e.wrack), || format!("{n}: es wird kein Wrack"));
    Ok(())
}

fn mauer(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = oben(art, 30.0)?;
    let o = lage(&s).pos;
    welt::kiste(&mut s.sim, Vec3::new(o.x - 60.0, 0.0, o.z - 190.0), Vec3::new(o.x + 60.0, 90.0, o.z - 180.0));
    lauf(&mut s, 60 * 12, &Eingabe { vor: 1.0, ..Eingabe::default() });
    c.check(p(&s).zerstoert(), || format!("{n}: es fliegt in die Mauer, und nichts geschieht ({:.2})", p(&s).schaden.struktur));
    // beside a wall, drifting slowly towards it
    let mut s = oben(art, 30.0)?;
    let o = lage(&s).pos;
    let r = p(&s).bau.luft.as_ref().map_or(7.0, |f| f.rotor_r);
    welt::kiste(&mut s.sim, Vec3::new(o.x + r + 1.0, 0.0, o.z - 30.0), Vec3::new(o.x + r + 9.0, 90.0, o.z + 30.0));
    lauf(&mut s, 60 * 6, &Eingabe::default());
    c.check(!p(&s).zerstoert() && lage(&s).pos.x < o.x - 0.3, || format!("{n}: die Wand neben ihm schiebt es nicht weg ({:.2} m)", lage(&s).pos.x - o.x));
    Ok(())
}

/// a helicopter's crew against one tank on the open plain
fn gefecht(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    for gegner in [Art::Leopard, Art::Sherman, Art::Tiger, Art::Abrams].into_iter().filter(|g| g.seite() != art.seite()) {
        let mut s = ebene()?;
        s.panzer_dazu(art, (Vec3::new(X, 0.0, 0.0), 0.0), (Vec3::new(X, 0.0, 0.0), 0.0));
        s.panzer_dazu(gegner, (Vec3::new(X, 0.0, -800.0), 0.0), (Vec3::new(X, 0.0, -800.0), core::f64::consts::PI));
        lauf(&mut s, 60, &Eingabe::default());
        s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
        let (mut oben, mut t, mut schuesse) = (0.0f64, 0, [0u32; 4]);
        let mut letzter = 0;
        while t < 60 * 150 && s.gefecht.as_ref().is_some_and(|g| g.sieger.is_none()) {
            s.tick(&Eingabe::default());
            let g = s.gefecht.as_ref().ok_or("gefecht")?;
            oben = oben.max(g.panzer[0].flug.as_ref().map_or(0.0, |f| f.ueber));
            if let Some(x) = g.panzer[0].schuss.filter(|x| x.nr != letzter) {
                letzter = x.nr;
                schuesse[g.panzer[0].wahl.min(3)] += 1;
            }
            t += 1;
        }
        let g = s.gefecht.as_ref().ok_or("gefecht")?;
        let stand: Vec<String> = g.panzer.iter().map(|p| format!("{} {:.0} %{}", p.bau.art.name(), p.schaden.struktur * 100.0, if p.zerstoert() { " zerstört" } else { "" })).collect();
        c.note(&format!("{n} gegen {}: nach {:.0} s: {}; bis {oben:.0} m hoch, Schüsse je Waffe {:?}", gegner.name(), t as f64 * DT, stand.join(", "), &schuesse[..p_waffen(art)]));
        c.check(oben > 30.0 && schuesse.iter().sum::<u32>() > 0, || format!("{n}: seine Besatzung fliegt und schießt nicht"));
    }
    Ok(())
}

/// what a gun with a radar does to a helicopter that flies past 600 m away, 50 m up
fn flak(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let Some(opfer) = Art::ALLE.into_iter().find(|a| a.fliegt() && a.seite() != art.seite()) else { return Ok(()) };
    let mut s = ebene()?;
    let o = (Vec3::new(X, 0.0, 0.0), -0.5 * core::f64::consts::PI);
    s.panzer_dazu(opfer, o, o);
    let f = (Vec3::new(X + 250.0, 0.0, -600.0), core::f64::consts::PI);
    s.panzer_dazu(art, f, f);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    for _ in 0..60 * 40 {
        s.tick(&hoch());
        if lage(&s).pos.y > 45.0 {
            break;
        }
    }
    s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
    let (mut t, mut erster, mut getroffen) = (0, 0, 0);
    while t < 60 * 60 && s.gefecht.as_ref().is_some_and(|g| g.sieger.is_none()) {
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        t += 1;
        let g = s.gefecht.as_ref().ok_or("gefecht")?;
        if erster == 0 && g.panzer[1].schuss.is_some() {
            erster = t;
        }
        if getroffen == 0 && g.panzer[0].schaden.struktur < 1.0 {
            getroffen = t;
        }
    }
    let g = s.gefecht.as_ref().ok_or("gefecht")?;
    let schuesse = g.panzer[1].schuss.map_or(0, |x| x.nr);
    c.note(&format!("{n} gegen {} im Vorbeiflug: der erste Schuss nach {:.1} s, der erste Treffer nach {:.1} s, am Ende ({:.1} s) {:.0} %, {schuesse} Schüsse", opfer.name(), erster as f64 * DT, getroffen as f64 * DT, t as f64 * DT, 100.0 * g.panzer[0].schaden.struktur));
    c.check(getroffen > 0 && g.panzer[0].zerstoert(), || format!("{n}: es holt den Hubschrauber nicht herunter"));
    Ok(())
}

/// (the model list) a vehicle with missiles against what flies: its gunner holds the sight on a helicopter a kilometre away until it is
/// locked on, and one missile brings it down
fn rakete(c: &mut Ctx, art: Art) -> Result<(), String> {
    use game2_core::waffen::Sucht;
    let n = art.name();
    let Some(k) = art.werte().waffen.iter().position(|w| w.sucht == Sucht::Luft) else { return Ok(()) };
    let Some(opfer) = Art::ALLE.into_iter().find(|a| a.fliegt() && a.jet().is_none() && a.seite() != art.seite()) else { return Ok(()) };
    let mut s = ebene()?;
    let o = (Vec3::new(X, 0.0, 0.0), 0.0);
    s.panzer_dazu(art, o, o);
    let f = (Vec3::new(X + 120.0, 70.0, -1000.0), 0.5 * core::f64::consts::PI);
    s.panzer_dazu(opfer, f, f);
    if let Some(f) = s.gefecht.as_mut().and_then(|g| g.panzer[1].flug.as_mut()) {
        f.in_der_luft();
    }
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 10, &Eingabe::default());
    s.tick(&Eingabe { platz: Some(1), waffe: Some(k as u8), ..Eingabe::default() });
    let (mut t, mut gefangen, mut geschossen, mut getroffen) = (0u32, 0u32, 0u32, 0u32);
    while t < 60 * 25 && getroffen == 0 {
        t += 1;
        let v = s.ansicht();
        let g = s.gefecht.as_ref().ok_or("rakete")?;
        let d = g.panzer[1].lage(&s.sim).transform_point(g.panzer[1].bau.mitte) - v.eye;
        let gier = physics::math::atan2(v.forward.x * d.z - v.forward.z * d.x, v.forward.x * d.x + v.forward.z * d.z);
        let hoch = |a: Vec3| physics::math::atan2(a.y, Vec3::new(a.x, 0.0, a.z).length());
        let fest = g.panzer[0].fang.is_some_and(|f| f.0 == 1 && f.1 >= game2_core::panzer::FANG - 0.01);
        if fest && gefangen == 0 {
            gefangen = t;
        }
        let feuer = fest && geschossen == 0;
        if feuer {
            geschossen = t;
        }
        s.tick(&Eingabe { blick_x: gier.clamp(-0.05, 0.05), blick_y: -(hoch(d) - hoch(v.forward)).clamp(-0.05, 0.05), feuer, ..Eingabe::default() });
        if s.gefecht.as_ref().is_some_and(|g| g.panzer[1].schaden.struktur < 1.0) {
            getroffen = t;
        }
    }
    let g = s.gefecht.as_ref().ok_or("rakete")?;
    c.note(&format!("{n}: Rakete gegen {} auf 1000 m: gefangen nach {:.1} s, getroffen nach {:.1} s, danach {:.0} %", opfer.name(), gefangen as f64 * DT, getroffen as f64 * DT, 100.0 * g.panzer[1].schaden.struktur));
    c.check(gefangen > 0, || format!("{n}: die Rakete fängt nichts"));
    c.check(getroffen > geschossen && geschossen > 0, || format!("{n}: die Rakete trifft nicht"));
    Ok(())
}

fn p_waffen(art: Art) -> usize {
    art.werte().waffen.len().min(4)
}

fn grenze(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = oben(art, 40.0)?;
    let o = lage(&s).pos;
    if let Some(f) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(0)).and_then(|p| p.flug.as_mut()) {
        f.grenze = Some((o, 200.0));
    }
    let mut weit = 0.0f64;
    for _ in 0..60 * 20 {
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        weit = weit.max((lage(&s).pos - o).length());
    }
    c.check(weit < 385.0, || format!("{n}: es kommt {weit:.0} m weit aus einem Kreis von 200"));
    lauf(&mut s, 60 * 50, &hoch());
    let h = lage(&s).pos.y;
    c.check(h < game2_core::flug::DECKE + 12.0 && h > 200.0, || format!("{n}: es steigt auf {h:.0} m"));
    Ok(())
}
