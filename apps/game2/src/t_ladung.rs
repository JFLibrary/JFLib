// t_ladung -- (Munster) game2 --test ladung: pallets, boxes and the forklift, without a window, driven by the game's own input
//
//   stehen     each kind stands where it is put and sleeps; a stack; a fall from a stack; a push; a hundred of them cost next to nothing
//   gabel      into the pocket, up, away, down, out again: every kind with a pocket; what stands on it comes along; one onto another
//   nicht      too heavy; not far enough under it; at a wrong height the forks push; sideways the pocket's walls; a little beside the opening
//   rampe      the forks rise before the ramp by themselves and are as low as before behind it
//   flug       up a ramp into the C-5, set down, lashed when it shuts, flown, out again; what keeps the ramps open; what a wreck leaves
//   zurueck    R puts all back

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::ladung::{sorte_nr, Gabelstand, Halt, FINDET, SORTEN};
use game2_core::spiel::{Eingabe, Spiel, DT};
use physics::{Iso, Vec3};

use crate::t_jet::{anlauf, ebene, j, NICHTS, XJ};
use crate::t_panzer::{lage, lauf, p};
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    let mut e = Vec::new();
    e.push(stehen(c));
    e.push(gabel(c));
    e.push(nicht(c));
    e.push(rampe(c));
    e.push(flug(c));
    e.push(zurueck(c));
    e.push(auf_dem_platz(c));
    for r in e {
        if let Err(e) = r {
            c.check(false, || e);
        }
    }
}

pub fn nr(n: &str) -> usize {
    sorte_nr(n).unwrap_or_else(|| unreachable!())
}

/// another load on the plain (x to the east of its middle)
pub fn dazu(s: &mut Spiel, art: &str, x: f64, y: f64, z: f64, gier: f64) -> usize {
    let g = s.gefecht.as_mut().unwrap_or_else(|| unreachable!());
    g.ladung.dazu(&mut s.sim, nr(art), Vec3::new(XJ + x, y, z), gier);
    g.ladung.stuecke.len() - 1
}

pub fn halt(s: &Spiel, n: usize) -> Halt {
    s.gefecht.as_ref().map_or(Halt::Weg, |g| g.ladung.stuecke[n].halt)
}

/// the middle of a load's bottom, how it is turned
pub fn wo(s: &Spiel, n: usize) -> Iso {
    s.gefecht.as_ref().and_then(|g| g.ladung.lagen(&s.sim)[n]).unwrap_or(Iso::IDENTITY)
}

/// how far it leans (degrees)
pub fn schief(i: &Iso) -> f64 {
    let u = i.rot.rotate(Vec3::Y);
    physics::math::atan2(physics::math::sqrt(u.x * u.x + u.z * u.z), u.y).to_degrees()
}

fn wach(s: &Spiel) -> usize {
    s.gefecht.as_ref().map_or(0, |g| g.ladung.stuecke.iter().filter(|x| s.sim.is_awake(x.koerper)).count())
}

/// the driver's joint: one of the forklift's by its name
pub fn hub(s: &Spiel) -> f64 {
    p(s).gelenke[0]
}

/// along the line x (m to the east of the plain's middle), ahead (v > 0) or back, until its middle is at z
pub fn fahren(s: &mut Spiel, x: f64, z: f64, v: f64) {
    let hier = lage(s).pos.z;
    strecke(s, [XJ + x, hier], [XJ + x, z], v);
}

/// along the line from a to b (x, z), ahead (v > 0) or backwards, until its middle is there; then it brakes
pub fn strecke(s: &mut Spiel, a: [f64; 2], b: [f64; 2], v: f64) {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l = physics::math::sqrt(dx * dx + dz * dz).max(1e-6);
    let d = Vec3::new(dx / l, 0.0, dz / l);
    let h = d * v.signum();
    let links = Vec3::new(h.z, 0.0, -h.x);
    for _ in 0..60 * 60 {
        let i = lage(s);
        let weg = i.pos - Vec3::new(b[0], i.pos.y, b[1]);
        let rest = -weg.dot(d);
        if rest < 0.0 {
            break;
        }
        let (ab, dreh) = (weg.dot(links), i.rot.rotate(Vec3::Z).dot(links));
        let lenk = if v > 0.0 { 0.8 * ab + 2.5 * dreh } else { 0.8 * ab - 2.5 * dreh };
        let t = p(s).tempo(&s.sim);
        let soll = v * (0.3 + rest).min(1.0);
        let vor = if (soll - t) * v > 0.0 { v.signum() } else { 0.0 };
        s.tick(&Eingabe { vor, seite: lenk.clamp(-1.0, 1.0), ..NICHTS });
    }
    for _ in 0..60 {
        s.tick(&Eingabe { bremse: true, ..NICHTS });
    }
}

/// the forks' key, one of its joints (0 lift, 1 tilt) until `bis` says so or it does not go on
pub fn arm(s: &mut Spiel, welches: u8, wie: f64, mut bis: impl FnMut(&Spiel) -> bool) {
    s.tick(&Eingabe { arbeit: true, waffe: Some(welches), ..NICHTS });
    let mut steht = 0;
    for _ in 0..60 * 20 {
        let v = p(s).gelenke[welches as usize];
        s.tick(&Eingabe { vor: wie, ..NICHTS });
        steht = if p(s).gelenke[welches as usize] == v { steht + 1 } else { 0 };
        if bis(s) || steht > 20 {
            break;
        }
    }
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
}

/// a plain with a forklift at z looking towards -z, the player in it
fn mit_stapler(z: f64) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    game2_core::welt::kiste(&mut s.sim, Vec3::new(XJ - 200.0, -1.0, -200.0), Vec3::new(XJ + 200.0, 0.0, 200.0));
    let o = (Vec3::new(XJ, 0.0, z), 0.0);
    s.panzer_dazu(Art::Stapler, o, o);
    lauf(&mut s, 60, &NICHTS);
    s.benutzen("panzer:0");
    lauf(&mut s, 60, &NICHTS);
    Ok(s)
}

fn stehen(c: &mut Ctx) -> Result<(), String> {
    let mut s = mit_stapler(100.0)?;
    // ---- each on the ground, one of them on another
    let mut alle: Vec<(usize, f64)> = SORTEN.iter().enumerate().map(|(k, a)| (dazu(&mut s, a.datei, -30.0 - 5.0 * k as f64, 0.0, 0.0, 0.4 * k as f64), 0.0)).collect();
    let h = |n: &str| 2.0 * SORTEN[nr(n)].halb.y;
    let g = h("ladung_kiste_gross");
    alle.push((dazu(&mut s, "ladung_kiste_gross", 20.0, 0.0, 0.0, 0.0), 0.0));
    alle.push((dazu(&mut s, "ladung_kiste_gross", 20.05, g, 0.02, 0.1), g));
    alle.push((dazu(&mut s, "ladung_kiste_mittel", 20.0, 2.0 * g, 0.0, 0.0), 2.0 * g));
    alle.push((dazu(&mut s, "ladung_kiste_klein", 20.0, 2.0 * g + h("ladung_kiste_mittel"), 0.0, 0.7), 2.0 * g + h("ladung_kiste_mittel")));
    // (half over the edge: it comes down)
    dazu(&mut s, "ladung_kiste_gross", 30.0, 0.0, 0.0, 0.0);
    let faellt = dazu(&mut s, "ladung_kiste_klein", 30.75, g, 0.0, 0.0);
    lauf(&mut s, 60 * 4, &NICHTS);
    for (n, y) in alle {
        let i = wo(&s, n);
        c.check((i.pos.y - y).abs() < 0.012 && schief(&i) < 0.6, || format!("Ladung {n}: steht bei {:.3} statt {y:.3} m, {:.1} Grad schief", i.pos.y, schief(&i)));
    }
    let u = wo(&s, faellt);
    c.check(u.pos.y < 0.45 && u.pos.y > -0.02, || format!("Ladung: die kleine Kiste neben der großen liegt bei {:.2} m", u.pos.y));
    c.check(wach(&s) == 0, || format!("Ladung: {} schlafen nicht", wach(&s)));
    // ---- a car pushes a small one, a heavy one stops it; nothing under its hull
    let k = dazu(&mut s, "ladung_kiste_klein", 0.3, 0.0, 60.0, 0.3);
    s.panzer_dazu(Art::Jeep, (Vec3::new(XJ, 0.0, 80.0), 0.0), (Vec3::new(XJ, 0.0, 80.0), 0.0));
    s.benutzen("panzer:1");
    lauf(&mut s, 60, &NICHTS);
    let mut hoch = 0.0f64;
    for _ in 0..60 * 6 {
        let t = p(&s).tempo(&s.sim);
        s.tick(&Eingabe { vor: if t < 4.0 { 1.0 } else { 0.0 }, ..NICHTS });
        hoch = hoch.max(lage(&s).pos.y);
    }
    let i = wo(&s, k);
    c.check(i.pos.z < 58.0 && i.pos.y > -0.02 && hoch < 0.12, || format!("Ladung: der Wolf schiebt die Kiste bis z = {:.1}, er selbst kam {hoch:.2} m hoch", i.pos.z));
    // ---- a hundred at rest
    let mut s = mit_stapler(100.0)?;
    let zeit = |s: &mut Spiel| {
        // (the best of several: other programs run beside it)
        (0..12).map(|_| { let t = plat::time_us(); lauf(s, 60, &NICHTS); (plat::time_us() - t) as f64 / 60.0 }).fold(f64::INFINITY, f64::min)
    };
    lauf(&mut s, 120, &NICHTS);
    let leer = zeit(&mut s);
    for k in 0..100 {
        dazu(&mut s, ["ladung_palette", "ladung_kiste_gross", "ladung_fass", "ladung_kiste_klein"][k % 4], -40.0 + 3.0 * (k % 20) as f64, 0.0, -60.0 + 3.0 * (k / 20) as f64, 0.1 * k as f64);
    }
    lauf(&mut s, 180, &NICHTS);
    let voll = zeit(&mut s);
    c.check(wach(&s) == 0, || format!("Ladung: von hundert sind {} wach", wach(&s)));
    c.check(voll - leer < 60.0, || format!("Ladung: hundert ruhende kosten {:.0} Mikrosekunden im Takt", voll - leer));
    c.note(&format!("Ladung: hundert ruhende: {leer:.1} -> {voll:.1} Mikrosekunden im Takt"));
    Ok(())
}

fn gabel(c: &mut Ctx) -> Result<(), String> {
    for so in SORTEN.iter().filter(|x| x.tasche.is_some() && x.masse < 6000.0) {
        let mut s = mit_stapler(12.0)?;
        // (a hand's breadth beside the line, a little askew)
        let n = dazu(&mut s, so.datei, 0.03, 0.0, 0.0, 0.02);
        let klein = dazu(&mut s, "ladung_kiste_klein", 0.1, 2.0 * so.halb.y, 0.1, 0.4);
        lauf(&mut s, 60, &NICHTS);
        arm(&mut s, 0, -1.0, |_| false);
        c.check(matches!(s.gefecht.as_ref().and_then(|g| g.gabelstand(&s.sim)), None | Some(Gabelstand::Vor { .. })), || format!("{}: von weitem meldet die Gabel etwas anderes", so.name));
        // ---- until the carriage is at it; it nods as it starts and brakes, and the tines point over the pocket: with the forks at their lower
        // stop nobody is told to lower them
        let mut tiefer = 0;
        for t in 0..60 * 12 {
            let da = lage(&s).pos.z < 5.4 + so.halb.z;
            s.tick(&Eingabe { vor: f64::from(u8::from(!da && t % 90 < 45)), bremse: da || t % 90 >= 45, ..NICHTS });
            tiefer += i32::from(matches!(s.gefecht.as_ref().and_then(|g| g.gabelstand(&s.sim)), Some(Gabelstand::Vor { hoch, .. }) if hoch < 0.0));
        }
        c.check(tiefer == 0, || format!("{}: die Gabel ist ganz unten und soll in {tiefer} Takten noch tiefer", so.name));
        fahren(&mut s, 0.0, 2.75 + so.halb.z, 0.8);
        let da = wo(&s, n);
        c.check(da.pos.z.abs() < 0.25 && s.gefecht.as_ref().is_some_and(|g| g.ladung.stuecke[n].drin), || format!("{}: die Zinken gehen nicht hinein, sie steht bei {:.2}", so.name, da.pos.z));
        arm(&mut s, 0, 1.0, |s| hub(s) > 0.35);
        let i = wo(&s, n);
        c.check(matches!(halt(&s, n), Halt::Gabel { wer: 0, .. }) && i.pos.y > 0.45, || format!("{}: auf der Gabel {:?}, {:.2} m hoch", so.name, halt(&s, n), i.pos.y));
        let getragen = match s.gefecht.as_ref().and_then(|g| g.gabelstand(&s.sim)) { Some(Gabelstand::Traegt(m)) => m, _ => 0.0 };
        c.check((getragen - so.masse - SORTEN[nr("ladung_kiste_klein")].masse).abs() < 0.1, || format!("{}: {getragen} kg auf der Gabel gemeldet", so.name));
        // ---- in a bend, away
        let rel = lage(&s).inv_mul(&wo(&s, n));
        lauf(&mut s, 60 * 3, &Eingabe { vor: 0.7, seite: 0.6, ..NICHTS });
        lauf(&mut s, 60 * 2, &Eingabe { bremse: true, ..NICHTS });
        let jetzt = lage(&s).inv_mul(&wo(&s, n));
        c.check((jetzt.pos - rel.pos).length() < 0.05, || format!("{}: auf der Gabel verrutscht um {:.3} m", so.name, (jetzt.pos - rel.pos).length()));
        let k = wo(&s, klein);
        c.check(k.pos.y > 2.0 * so.halb.y, || format!("{}: die kleine Kiste darauf ist herunter ({:.2} m)", so.name, k.pos.y));
        // ---- set over somewhere else (pictures, window scripts) it stands there, what it carries with it, and goes straight on
        if let Some(g) = s.gefecht.as_mut() {
            g.umsetzen(&mut s.sim, 0, Vec3::new(XJ + 40.0, 0.05, 30.0), 0.0);
        }
        lauf(&mut s, 60, &NICHTS);
        lauf(&mut s, 60 * 3, &Eingabe { vor: 0.7, ..NICHTS });
        lauf(&mut s, 60 * 2, &Eingabe { bremse: true, ..NICHTS });
        let (l, neu) = (lage(&s), lage(&s).inv_mul(&wo(&s, n)));
        c.check((l.pos.x - XJ - 40.0).abs() < 0.1 && l.pos.z < 27.0 && (neu.pos - rel.pos).length() < 0.05, || format!("{}: umgesetzt fährt er nach {:?}, die Last liegt {:.3} m daneben", so.name, l.pos, (neu.pos - rel.pos).length()));
        // ---- down and out
        arm(&mut s, 0, -1.0, |_| false);
        c.check(halt(&s, n) == Halt::Frei && wo(&s, n).pos.y.abs() < 0.02, || format!("{}: abgesetzt {:?} bei {:.3} m", so.name, halt(&s, n), wo(&s, n).pos.y));
        let vorher = wo(&s, n);
        lauf(&mut s, 60 * 3, &Eingabe { vor: -0.6, ..NICHTS });
        lauf(&mut s, 60 * 2, &Eingabe { bremse: true, ..NICHTS });
        let i = wo(&s, n);
        c.check((i.pos - vorher.pos).length() < 0.05 && schief(&i) < 1.0 && !s.gefecht.as_ref().is_some_and(|g| g.ladung.stuecke[n].drin), || format!("{}: beim Herausfahren {:.2} m mitgenommen", so.name, (i.pos - vorher.pos).length()));
    }
    // ---- one onto another
    let mut s = mit_stapler(12.0)?;
    let oben = dazu(&mut s, "ladung_palette", 0.0, 0.0, 0.0, 0.0);
    let unten = dazu(&mut s, "ladung_palette", 0.0, 0.0, -8.0, 0.0);
    lauf(&mut s, 60, &NICHTS);
    arm(&mut s, 0, -1.0, |_| false);
    fahren(&mut s, 0.0, 3.25, 0.8);
    arm(&mut s, 0, 1.0, |s| hub(s) > 0.70);
    fahren(&mut s, 0.0, 3.25 - 8.0, 0.8);
    arm(&mut s, 0, -1.0, |s| halt(s, oben) == Halt::Frei);
    arm(&mut s, 0, -1.0, |s| hub(s) < 0.70 - 0.115);
    fahren(&mut s, 0.0, 6.0, -0.8);
    lauf(&mut s, 60, &NICHTS);
    let (a, b) = (wo(&s, oben), wo(&s, unten));
    c.check((a.pos.y - 1.2).abs() < 0.03 && schief(&a) < 1.0 && (b.pos.z + 8.0).abs() < 0.1, || format!("Paletten: die obere steht bei {:?}, die untere bei {:?}", a.pos, b.pos));
    Ok(())
}

fn nicht(c: &mut Ctx) -> Result<(), String> {
    // ---- too heavy
    let mut s = mit_stapler(12.0)?;
    let n = dazu(&mut s, "ladung_aggregat", 0.0, 0.0, 0.0, 0.0);
    lauf(&mut s, 60, &NICHTS);
    arm(&mut s, 0, -1.0, |_| false);
    fahren(&mut s, 0.0, 3.6, 0.8);
    let mut gesagt = false;
    s.tick(&Eingabe { arbeit: true, waffe: Some(0), ..NICHTS });
    for _ in 0..180 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        gesagt |= s.gefecht.as_ref().is_some_and(|g| matches!(g.gabelstand(&s.sim), Some(Gabelstand::ZuSchwer(m)) if m == 7400.0));
    }
    c.check(halt(&s, n) == Halt::Frei && wo(&s, n).pos.y < 0.01 && hub(&s) < 0.06 && gesagt, || format!("Aggregat: {:?}, {:.2} m hoch, Hub {:.2}, gemeldet {gesagt}", halt(&s, n), wo(&s, n).pos.y, hub(&s)));
    // ---- not far enough in
    let mut s = mit_stapler(12.0)?;
    let n = dazu(&mut s, "ladung_luftpalette", 0.0, 0.0, 0.0, 0.0);
    lauf(&mut s, 60, &NICHTS);
    arm(&mut s, 0, -1.0, |_| false);
    fahren(&mut s, 0.0, 4.49 + 1.12 - 0.8, 0.8);
    arm(&mut s, 0, 1.0, |_| false);
    c.check(halt(&s, n) == Halt::Frei && wo(&s, n).pos.y < 0.01, || format!("Luftpalette: mit den Spitzen gehoben {:?}", halt(&s, n)));
    let fehlt = match s.gefecht.as_ref().and_then(|g| g.gabelstand(&s.sim)) { Some(Gabelstand::Drin { fehlt, .. }) => fehlt, _ => 0.0 };
    c.check(fehlt > 0.3 && fehlt < 0.9, || format!("Luftpalette: es fehlen {fehlt:.2} m, die gemeldet werden"));
    // ---- at a wrong height they push it, they do not go through it
    for (h, sorte) in [(0.40, "ladung_kiste_gross"), (0.30, "ladung_luftpalette_fass")] {
        let mut s = mit_stapler(12.0)?;
        let n = dazu(&mut s, sorte, 0.0, 0.0, 0.0, 0.0);
        lauf(&mut s, 60, &NICHTS);
        arm(&mut s, 0, 1.0, |s| hub(s) >= h - 0.09);
        fahren(&mut s, 0.0, 3.2, 1.0);
        let (i, spitze) = (wo(&s, n), lage(&s).transform_point(Vec3::new(0.0, 0.0, 4.495)));
        let kante = i.pos.z + SORTEN[nr(sorte)].halb.z;
        c.check(kante < spitze.z + 0.12, || format!("{sorte}: die Zinken stecken {:.2} m darin", kante - spitze.z));
    }
    // ---- beside the middle of the pocket: its walls move it, it is not lost
    let mut s = mit_stapler(12.0)?;
    let n = dazu(&mut s, "ladung_kiste_gross", 0.0, 0.0, 0.0, 0.0);
    lauf(&mut s, 60, &NICHTS);
    arm(&mut s, 0, -1.0, |_| false);
    fahren(&mut s, 0.0, 3.2, 0.8);
    s.tick(&Eingabe { arbeit: true, waffe: Some(0), ..NICHTS });
    let x = wo(&s, n).pos.x;
    lauf(&mut s, 60 * 3, &Eingabe { seite: 1.0, ..NICHTS });
    let um = wo(&s, n).pos.x - x;
    c.check(um > 0.12 && um < 0.35, || format!("große Kiste: der Seitenschub nimmt sie {um:.2} m mit"));
    // ---- a tine a little beside its opening (0.12 m off the middle it still fits): it slides in; further beside it the driver is told, he is
    // never left before it without a word
    for (x, hinein) in [(0.126, true), (-0.126, true), (0.16, false), (-0.16, false)] {
        let mut s = mit_stapler(12.0)?;
        let n = dazu(&mut s, "ladung_kiste_gross", x, 0.0, 0.0, 0.0);
        lauf(&mut s, 60, &NICHTS);
        arm(&mut s, 0, -1.0, |_| false);
        fahren(&mut s, 0.0, 3.25, 0.8);
        let (drin, z) = (s.gefecht.as_ref().is_some_and(|g| g.ladung.stuecke[n].drin), wo(&s, n).pos.z);
        let seite = match s.gefecht.as_ref().and_then(|g| g.gabelstand(&s.sim)) { Some(Gabelstand::Vor { seite, .. }) => seite, _ => 0.0 };
        c.check(drin == hinein && (!hinein || z.abs() < 0.1) && (hinein || seite.abs() > FINDET), || format!("große Kiste {x} m daneben: die Zinken sind drin {drin}, sie steht bei {z:.2}, gemeldet {seite:.3} m zur Seite"));
        if hinein {
            arm(&mut s, 0, 1.0, |s| hub(s) > 0.2);
            c.check(matches!(halt(&s, n), Halt::Gabel { .. }), || format!("große Kiste {x} m daneben: angehoben {:?}", halt(&s, n)));
        }
    }
    Ok(())
}

/// the plane with its ramps down, another vehicle behind its tail, the player in that
fn hinter_der_c5(z: f64) -> Result<Spiel, String> {
    let mut s = ebene(Art::C5)?;
    let o = (Vec3::new(XJ, 0.05, z), 0.0);
    s.panzer_dazu(Art::Stapler, o, o);
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    if !s.gefecht.as_ref().is_some_and(|g| g.panzer[0].ladebereit(&s.sim)) {
        return Err(String::from("die C-5 ist nicht offen"));
    }
    s.benutzen("panzer:1");
    lauf(&mut s, 30, &NICHTS);
    Ok(s)
}

fn rampe(c: &mut Ctx) -> Result<(), String> {
    let mut s = hinter_der_c5(40.0)?;
    let l = s.gefecht.as_ref().map(|g| g.panzer[0].lage(&s.sim)).ok_or("kein Gefecht")?;
    let n = dazu(&mut s, "ladung_kiste_gross", 0.0, l.pos.y + 2.56, -8.0, 0.0);
    lauf(&mut s, 60, &NICHTS);
    arm(&mut s, 0, -1.0, |_| false);
    let mut hoch = 0.0f64;
    for z in 0..36 {
        fahren(&mut s, 0.0, 36.0 - z as f64, 1.0);
        hoch = hoch.max(hub(&s));
    }
    let oben = hub(&s);
    c.check(hoch > 0.05 && oben < 0.02, || format!("Rampe: die Gabel steigt um {hoch:.3} m und steht dahinter {oben:.3} m hoch"));
    fahren(&mut s, 0.0, -8.0 + 2.75 + 0.6, 1.2);
    c.check(s.gefecht.as_ref().is_some_and(|g| g.ladung.stuecke[n].drin) && (wo(&s, n).pos.z + 8.0).abs() < 0.1, || format!("Rampe: die Zinken gehen im Laderaum nicht hinein, die Kiste steht bei {:?}", wo(&s, n).pos));
    Ok(())
}

fn flug(c: &mut Ctx) -> Result<(), String> {
    let mut s = hinter_der_c5(62.0)?;
    let boden = s.gefecht.as_ref().map_or(0.0, |g| g.panzer[0].lage(&s.sim).pos.y + 2.55);
    // ---- two behind one another, one of them with a box on it
    let (a, b) = (dazu(&mut s, "ladung_luftpalette", 0.0, 0.0, 48.0, 0.0), dazu(&mut s, "ladung_palette", 12.0, 0.0, 48.0, 0.0));
    let kiste = dazu(&mut s, "ladung_kiste_klein", 0.2, 2.1, 48.2, 0.3);
    lauf(&mut s, 60, &NICHTS);
    let mut stoss = 0.0f64;
    for (n, x, z) in [(a, 0.0, -9.0), (b, 12.0, -4.0)] {
        if x != 0.0 {
            // (it is set over to the next one)
            let g = s.gefecht.as_mut().ok_or("kein Gefecht")?;
            let k = g.panzer[1].koerper;
            let mut i = s.sim.iso(k).ok_or("kein Körper")?;
            (i.pos.x, i.pos.z) = (XJ + x, 62.0);
            s.sim.set_iso(k, i);
            lauf(&mut s, 60, &NICHTS);
        }
        let halb = SORTEN[s.gefecht.as_ref().map_or(0, |g| g.ladung.stuecke[n].sorte)].halb.z;
        arm(&mut s, 0, -1.0, |_| false);
        fahren(&mut s, x, 48.0 + 2.75 + halb, 0.8);
        arm(&mut s, 0, 1.0, |s| hub(s) > 0.15);
        c.check(matches!(halt(&s, n), Halt::Gabel { .. }), || format!("vor der C-5: {:?}", halt(&s, n)));
        if x != 0.0 {
            // (round to the tail)
            fahren(&mut s, x, 66.0, -1.0);
            let k = s.gefecht.as_ref().map(|g| g.panzer[1].koerper).ok_or("kein Gefecht")?;
            let (mut i, mut l) = (s.sim.iso(k).ok_or("kein Körper")?, s.sim.iso(s.gefecht.as_ref().ok_or("kein Gefecht")?.ladung.stuecke[n].koerper).ok_or("keine Ladung")?);
            (i.pos.x, l.pos.x) = (i.pos.x - x, l.pos.x - x);
            s.sim.set_iso(k, i);
            let id = s.gefecht.as_ref().ok_or("kein Gefecht")?.ladung.stuecke[n].koerper;
            s.sim.set_iso(id, l);
            lauf(&mut s, 30, &NICHTS);
        }
        let i0 = lage(&s).inv_mul(&wo(&s, n));
        // ---- up the ramp: nothing touches it, nothing is lost
        fahren(&mut s, 0.0, z + 2.75 + halb, 1.5);
        let i1 = lage(&s).inv_mul(&wo(&s, n));
        stoss = stoss.max((i0.pos.x - i1.pos.x).abs()).max((i0.pos.z - i1.pos.z).abs());
        c.check((wo(&s, n).pos.z - z).abs() < 0.4 && wo(&s, n).pos.y > boden - 0.05, || format!("C-5: im Laderaum steht der Stapler mit der Last bei {:?}, der Boden ist bei {boden:.2}", wo(&s, n).pos));
        c.check(s.gefecht.as_ref().is_some_and(|g| g.rampe_belegt(&s.sim, 0)), || String::from("C-5: der Stapler im Laderaum hält sie nicht offen"));
        arm(&mut s, 0, -1.0, |_| false);
        c.check(halt(&s, n) == Halt::Frei && (wo(&s, n).pos.y - boden).abs() < 0.03, || format!("C-5: abgesetzt {:?} bei {:.3}, Boden {boden:.3}", halt(&s, n), wo(&s, n).pos.y));
        fahren(&mut s, 0.0, 62.0, -1.5);
        c.check(lage(&s).pos.y.abs() < 0.1 && (wo(&s, n).pos.z - z).abs() < 0.45, || format!("C-5: nach dem Zurücksetzen steht die Last bei {:?}", wo(&s, n).pos));
    }
    c.check(stoss < 0.12 && wo(&s, kiste).pos.y > boden + 2.0, || format!("C-5: auf der Rampe verrutscht {stoss:.2} m, die kleine Kiste liegt bei {:.2}", wo(&s, kiste).pos.y));
    // ---- shut: it is a part of the plane; the run, the flight
    s.benutzen("panzer:0");
    lauf(&mut s, 30, &NICHTS);
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    let masse = 3400.0 + 780.0 + 38.0;
    c.check((p(&s).zuladung - masse).abs() < 0.01, || format!("C-5: gezurrt sind {} kg statt {masse}", p(&s).zuladung));
    let bezug = |s: &Spiel, n: usize| lage(s).inv_mul(&wo(s, n)).pos;
    let vorher = [a, b, kiste].map(|n| bezug(&s, n));
    let (weg, _, _) = anlauf(&mut s, false);
    lauf(&mut s, 60 * 10, &NICHTS);
    let um = [a, b, kiste].iter().zip(vorher).map(|(&n, v)| (bezug(&s, n) - v).length()).fold(0.0, f64::max);
    c.check(weg > 0.0 && !j(&s).boden && um < 0.001, || format!("C-5: im Flug (Start nach {weg:.0} m) ist die Ladung {um:.3} m verrutscht"));
    // ---- a wreck takes it along
    if let Some(g) = s.gefecht.as_mut() {
        g.panzer[0].schaden.struktur = 0.0;
    }
    // ---- out again: a plane that never flew opens and the forklift fetches it
    let mut s = hinter_der_c5(40.0)?;
    let n = dazu(&mut s, "ladung_luftpalette", 0.0, boden, -9.0, 0.0);
    lauf(&mut s, 120, &NICHTS);
    s.benutzen("panzer:0");
    lauf(&mut s, 30, &NICHTS);
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    c.check(matches!(halt(&s, n), Halt::Flugzeug { k: 0, .. }), || format!("C-5: geschlossen ist die Palette {:?}", halt(&s, n)));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    c.check(halt(&s, n) == Halt::Frei && p(&s).zuladung == 0.0 && (wo(&s, n).pos.y - boden).abs() < 0.03, || format!("C-5: offen ist die Palette {:?} bei {:.2}, {} kg", halt(&s, n), wo(&s, n).pos.y, p(&s).zuladung));
    s.benutzen("panzer:1");
    lauf(&mut s, 30, &NICHTS);
    arm(&mut s, 0, -1.0, |_| false);
    fahren(&mut s, 0.0, -9.0 + 2.75 + 1.12, 1.2);
    arm(&mut s, 0, 1.0, |s| hub(s) > 0.12);
    fahren(&mut s, 0.0, 56.0, -1.5);
    arm(&mut s, 0, -1.0, |_| false);
    let i = wo(&s, n);
    c.check(i.pos.z > 48.0 && i.pos.y.abs() < 0.03 && halt(&s, n) == Halt::Frei && p(&s).schaden.struktur > 0.999, || format!("C-5: ausgeladen steht die Palette bei {:?}, {:?}", i.pos, halt(&s, n)));
    // ---- on the ramp it keeps it open; too much does too
    let k = dazu(&mut s, "ladung_kiste_gross", 0.0, 1.6, 20.0, 0.0);
    lauf(&mut s, 60 * 2, &NICHTS);
    let da = wo(&s, k).pos;
    let g = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    c.check(g.ladung_belegt(&s.sim, 0) == Some("Auf der Laderampe steht noch Ladung."), || format!("C-5: eine Kiste auf der Rampe bei {da:?}: {:?}", g.ladung_belegt(&s.sim, 0)));
    let mut s = hinter_der_c5(60.0)?;
    for k in 0..18 {
        dazu(&mut s, "ladung_aggregat", if k % 2 == 0 { -1.4 } else { 1.4 }, boden, -13.0 + 1.9 * (k / 2) as f64, core::f64::consts::FRAC_PI_2 * 0.0);
    }
    lauf(&mut s, 60, &NICHTS);
    let g = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    c.check(g.ladung_belegt(&s.sim, 0) == Some("Zu viel Ladung für dieses Flugzeug."), || format!("C-5: mit 18 Aggregaten: {:?}", g.ladung_belegt(&s.sim, 0)));
    c.note(&format!("C-5: Palette über die Rampe und zurück, verrutscht {stoss:.3} m, Laderaumboden {boden:.2} m, {:.0} Takte je Sekunde", 1.0 / DT));
    Ok(())
}

/// on the training area itself, on its own ground: everything stands still, the plane kneels on its apron
fn auf_dem_platz(c: &mut Ctx) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(&crate::app::munster_gelaende())?;
    // (and what the supply trailer brings along, the drones' boxes on their shelf)
    let viele = game2_core::drohnenkiste::regalplaetze()?.len() + game2_core::ladung::aufstellung().len() + game2_core::bauart::Bauart::lesen(Art::Versorgungsanhaenger)?.pritsche.map_or(0, |b| game2_core::ladung::auf_pritsche(b).len());
    // (and what lies about the cranes)
    let viele = viele + if s.gefecht.as_ref().is_some_and(|g| g.panzer.iter().any(|p| p.bau.kran.is_some())) { crate::kranplatz::lasten() } else { 0 };
    // (and on the racks beside the containers)
    let viele = viele + if s.gefecht.as_ref().is_some_and(|g| !g.aufsaetze.alle.is_empty()) { crate::containerplatz::lasten() } else { 0 };
    let wo = |s: &Spiel| s.gefecht.as_ref().map_or(Vec::new(), |g| g.ladung.lagen(&s.sim));
    // (a loaded lorry settles on its springs first)
    lauf(&mut s, 60 * 4, &NICHTS);
    let a = wo(&s);
    lauf(&mut s, 60 * 10, &NICHTS);
    let (weit, wer) = a.iter().zip(wo(&s)).map(|(a, b)| a.zip(b).map_or(99.0, |(a, b)| (a.pos - b.pos).length().max(1.0 - b.rot.rotate(Vec3::Y).y))).enumerate().fold((0.0, 0), |m, (k, w)| if w > m.0 { (w, k) } else { m });
    c.check(a.len() == viele && viele >= 35 && weit < 0.01, || format!("{} von {viele} Lasten stehen auf dem Platz, Nummer {wer} rutscht {weit:.3} m", a.len()));
    let c5 = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == Art::C5)).ok_or("keine C-5")?;
    s.benutzen(&format!("panzer:{c5}"));
    lauf(&mut s, 60, &NICHTS);
    let oben = lage(&s).pos.y;
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    let (tief, ganz) = (oben - lage(&s).pos.y, p(&s).schaden.struktur);
    c.check((tief - 1.15).abs() < 0.04 && ganz == 1.0, || format!("C-5: auf dem Platz kniet sie {tief:.2} m tief, heil {ganz:.2}"));
    // (shut and opened again it has not crept off its place: what the forklift set down in it lies where it was)
    let a = lage(&s).pos;
    for _ in 0..2 {
        s.tick(&Eingabe { auf: true, ..NICHTS });
        lauf(&mut s, 60 * 26, &NICHTS);
    }
    let um = (lage(&s).pos - a).length();
    c.check(um < 0.02, || format!("C-5: geschlossen und wieder offen steht sie {um:.3} m daneben"));
    Ok(())
}

fn zurueck(c: &mut Ctx) -> Result<(), String> {
    let mut s = mit_stapler(12.0)?;
    let n = dazu(&mut s, "ladung_palette", 0.0, 0.0, 0.0, 0.0);
    lauf(&mut s, 60, &NICHTS);
    arm(&mut s, 0, -1.0, |_| false);
    fahren(&mut s, 0.0, 3.25, 0.8);
    arm(&mut s, 0, 1.0, |s| hub(s) > 0.3);
    fahren(&mut s, 0.0, -20.0, 2.0);
    s.tick(&Eingabe { zuruecksetzen: true, ..NICHTS });
    lauf(&mut s, 60, &NICHTS);
    let i = wo(&s, n);
    c.check(halt(&s, n) == Halt::Frei && i.pos.length() - XJ.abs() < 0.1 && i.pos.z.abs() < 0.02 && i.pos.y.abs() < 0.02, || format!("nach R steht die Palette bei {:?}, {:?}", i.pos, halt(&s, n)));
    Ok(())
}

/// the loads on the training area: where they wait, on the forks, up the ramp of the C-5, in its hold
pub fn bilder(st: &mut crate::bilder::Studio, foto: &mut crate::t_anhaenger::Foto) -> Result<(), String> {
    let finde = |s: &Spiel, a: Art| s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == a));
    let (Some(c5), Some(stapler)) = (finde(&st.s, Art::C5), finde(&st.s, Art::Stapler)) else { return Err(String::from("C-5 oder Stapler fehlt")) };
    let y = game2_core::flugplatz::PLATZ_Y;
    let o = |x: f64, h: f64, z: f64| Vec3::new(x, y + h, z);
    foto(st, "ladung_platz", o(-949.0, 5.6, 240.0), o(-926.0, 0.4, 266.0), 52.0)?;
    foto(st, "ladung_paletten", o(-941.5, 2.3, 262.5), o(-930.0, 0.7, 272.0), 50.0)?;
    foto(st, "ladung_kisten", o(-938.0, 2.0, 280.0), o(-930.8, 0.6, 288.0), 52.0)?;
    foto(st, "ladung_faesser", o(-938.0, 2.1, 289.5), o(-930.0, 0.6, 296.5), 52.0)?;
    // ---- the plane open, some pallets in it already
    st.s.benutzen(&format!("panzer:{c5}"));
    lauf(&mut st.s, 60, &NICHTS);
    st.s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut st.s, 60 * 26, &NICHTS);
    let l = st.s.gefecht.as_ref().map(|g| g.panzer[c5].lage(&st.s.sim)).ok_or("kein Gefecht")?;
    if let Some(g) = st.s.gefecht.as_mut() {
        for (n, x, z) in [("ladung_luftpalette", 0.0, 13.0), ("ladung_luftpalette_fass", 0.0, 10.4), ("ladung_luftpalette", 0.0, 7.8), ("ladung_palette", 1.4, 5.6), ("ladung_palette_kanister", -1.4, 5.6), ("ladung_kiste_gross", 1.5, 4.2)] {
            g.ladung.dazu(&mut st.s.sim, nr(n), l.transform_point(Vec3::new(x, 2.56, z)), 0.0);
        }
    }
    // ---- the forklift fetches one of the row and goes round to the tail
    st.s.benutzen(&format!("panzer:{stapler}"));
    let z = game2_core::flugplatz::PARK[1] + 5.0 + 3.0 * 4.2;
    crate::t_anhaenger::hinsetzen(&mut st.s, stapler, o(-944.0, 0.05, z), -core::f64::consts::FRAC_PI_2);
    lauf(&mut st.s, 90, &NICHTS);
    arm(&mut st.s, 0, -1.0, |_| false);
    let x = game2_core::flugplatz::PARK[0] + 5.0 - 2.72 - 1.12;
    strecke(&mut st.s, [-944.0, z], [x, z], 0.9);
    arm(&mut st.s, 0, 1.0, |s| hub(s) > 0.22);
    strecke(&mut st.s, [x, z], [-946.0, z], -1.5);
    let g = lage(&st.s);
    foto(st, "ladung_stapler", g.transform_point(Vec3::new(5.4, 2.3, 7.6)), g.transform_point(Vec3::new(0.0, 1.3, 1.6)), 48.0)?;
    let cx = game2_core::flugplatz::SCHWER_STAND[0];
    // (set over behind the tail with what it carries)
    if let Some(g) = st.s.gefecht.as_mut() {
        g.umsetzen(&mut st.s.sim, stapler, o(cx, 0.05, 234.0), 0.0);
    }
    lauf(&mut st.s, 60, &NICHTS);
    strecke(&mut st.s, [cx, 262.0], [cx, 226.0], 2.0);
    let g = lage(&st.s);
    foto(st, "ladung_rampe", g.transform_point(Vec3::new(-8.5, 2.6, -8.0)), g.transform_point(Vec3::new(0.0, 2.2, 4.0)), 55.0)?;
    let ziel = l.transform_point(Vec3::new(0.0, 0.0, 0.5)).z;
    strecke(&mut st.s, [cx, 262.0], [cx, ziel], 1.5);
    foto(st, "ladung_laderaum", l.transform_point(Vec3::new(-1.9, 4.6, -6.5)), l.transform_point(Vec3::new(0.2, 3.4, 4.0)), 68.0)?;
    arm(&mut st.s, 0, -1.0, |_| false);
    strecke(&mut st.s, [cx, ziel], [cx, 226.0], -1.5);
    foto(st, "ladung_c5", l.transform_point(Vec3::new(1.2, 3.6, -19.0)), l.transform_point(Vec3::new(0.0, 3.5, 0.0)), 58.0)?;
    foto(st, "ladung_c5_heck", l.transform_point(Vec3::new(15.0, 4.5, -47.0)), l.transform_point(Vec3::new(0.0, 4.0, -18.0)), 52.0)?;
    Ok(())
}

