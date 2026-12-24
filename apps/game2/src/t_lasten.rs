// t_lasten -- (Munster) game2 --test lasten: pallets, boxes and the supply trailer dropped out of a plane, by the game's own input
//
//   einzeln     each kind out of each plane from 300 m: through the hold and under the tail without touching, upright, unharmed, at the place foretold
//   stapel      what stands on a pallet stays on it all the way and stands on it on the ground; its weight and height count; the pilot reads it
//   obenauf     a box somebody has set on a car in the hold goes with the car and is free when that is down
//   reihe       eight aluminium pallets two abreast with the key held: one a second, none touches another, the C-5 does not jerk
//   gabel       nobody takes one that is still in the air; once it is down a forklift lifts it and carries it away
//   anhaenger   a lorry with its loaded trailer driven into the C-5: the trailer first, all it carries on it, let go from its hook; it is hooked on
//               again and drawn away
//   tief        too low: crushed, strewn about, nothing for the forks any more; R makes it whole
//   gleich      the same run twice: the same sums

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::fallschirm::{sinkt, Phase, Wer};
use game2_core::ladung::{Halt, PLATT, SORTEN};
use game2_core::spiel::{Eingabe, Spiel, DT};
use physics::{Iso, Vec3};

use crate::t_abwurf::{auf, gesagt, halten, in_der_luft, kisten, luft_dahinter, reise, ueber};
use crate::t_jet::{ebene, NICHTS, XJ};
use crate::t_ladung::{arm, dazu, halt, hub, nr, schief, strecke, wo};
use crate::t_panzer::{lauf, p};
use crate::t_versorgung::{drauf, gespann, verrutscht, wagen};
use crate::Ctx;

const QUER: f64 = core::f64::consts::FRAC_PI_2;

pub fn run(c: &mut Ctx) {
    for r in [einzeln(c), stapel(c), obenauf(c), reihe(c), gabel(c), anhaenger(c), waende(c), tief(c), gleich(c)] {
        if let Err(e) = r {
            c.check(false, || e);
        }
    }
}

/// a load tied down in the player's plane: the middle of its bottom over the hold's floor (across, up, along), its yaw -> its number
pub fn hinein(s: &mut Spiel, was: &str, ort: Vec3, gier: f64) -> Result<usize, String> {
    let n = dazu(s, was, 400.0, 0.0, 0.0, 0.0);
    let boden = p(s).laderaum().ok_or("kein Laderaum")?.boden;
    let g = s.gefecht.as_mut().ok_or("kein Gefecht")?;
    g.verzurren_ladung(&mut s.sim, n, g.mein, ort + Vec3::new(0.0, boden, 0.0), gier);
    Ok(n)
}

/// a tick at the speed one drops at
fn takt(s: &mut Spiel, e: Eingabe) {
    let vor = halten(s, reise(p(s).bau.art));
    s.tick(&Eingabe { vor, ..e });
}

/// until everything on its way is down, at most so long (s); before each tick `sieh`
fn bis_unten(s: &mut Spiel, lang: usize, mut sieh: impl FnMut(&Spiel)) -> bool {
    for _ in 0..60 * lang {
        takt(s, NICHTS);
        sieh(s);
        if s.gefecht.as_ref().is_some_and(|g| g.schirme.abwuerfe.iter().all(|a| a.phase == Phase::Liegt)) {
            return true;
        }
    }
    false
}

/// the least air a load on its way has in the hold and under the tail (m), what stands on a trailer too
fn luft(s: &Spiel, plane: usize) -> f64 {
    let Some(g) = s.gefecht.as_ref() else { return f64::NAN };
    let t = &g.panzer[plane];
    let Some(raum) = t.laderaum() else { return f64::NAN };
    let l = t.lage(&s.sim);
    let mut frei = f64::MAX;
    for a in g.schirme.abwuerfe.iter().filter(|a| a.phase == Phase::Rollt || a.phase == Phase::Faellt && a.frei < 3.0) {
        let (h, tief) = (a.ladung.halb, a.ladung.hoch);
        // (in the plane's frame: a stack as one box; a vehicle's hull and turret, what is lashed on it)
        let da = l.inv_mul(&a.lage);
        let teile: Vec<(Iso, Vec3, Vec3)> = match a.wer {
            Wer::Stueck(_) => Vec::from([(da, Vec3::new(0.0, 0.5 * (h.y - tief), 0.0), Vec3::new(h.x, 0.5 * (h.y + tief), h.z))]),
            Wer::Fahrzeug(i) => {
                let auf = g.ladung.stuecke.iter().filter(|x| matches!(x.halt, Halt::Anhaenger { k, .. } if k == i));
                let auf = auf.filter_map(|x| Some((l.inv_mul(&s.sim.iso(x.koerper)?), Vec3::ZERO, x.halb())));
                kisten(&g.panzer[i].bau).into_iter().map(|(m, h)| (da, m, h)).chain(auf).collect()
            }
        };
        for (rel, m, h) in teile {
            for i in 0..8 {
                let e = Vec3::new(if i & 1 == 0 { h.x } else { -h.x }, if i & 2 == 0 { h.y } else { -h.y }, if i & 4 == 0 { h.z } else { -h.z });
                let q = rel.transform_point(m + e);
                if q.z > raum.heck {
                    frei = frei.min(raum.breite - q.x.abs()).min(raum.decke - q.y).min(q.y - raum.boden + 0.12);
                }
            }
            frei = frei.min(luft_dahinter(&t.bau, raum, &rel, &[(m, h)]));
        }
    }
    frei
}

fn einzeln(c: &mut Ctx) -> Result<(), String> {
    for art in Art::ALLE.into_iter().filter(|a| a.jet().is_some() && crate::t_abwurf::wirft_ab(*a)) {
        let mut zeile = Vec::new();
        let raum = art.laderaum().ok_or("kein Laderaum")?;
        for (k, so) in SORTEN.iter().enumerate() {
            // (the smallest, the largest, a drum, a pallet beside the middle, in the quick run)
            // (nor what is as wide as the hold: the power unit in the C-130J)
            if c.quick && ![0, 2, 6, 8].contains(&k) || so.halb.z >= raum.breite || so.halb.x > raum.breite - 0.02 {
                continue;
            }
            let w = format!("{}, {}", art.name(), so.name);
            let mut s = ueber(art, &[], 300.0, reise(art))?;
            // (across, as the forks bring it: its pockets look along the hold; beside the middle where there is room)
            let seite = (raum.breite - so.halb.x - 0.15 - 0.03 * so.halb.z).min(1.2).max(0.0);
            // (the power unit fills the C-160's hold but for a hand's breadth on either side: straight in the middle)
            let gier = if raum.breite - so.halb.x > 0.15 { 0.03 } else { 0.0 };
            let n = hinein(&mut s, so.datei, Vec3::new(seite, 0.0, raum.heck + 2.4), gier)?;
            c.check(auf(&mut s), || format!("{w}: die Rampe"));
            takt(&mut s, NICHTS);
            let v0 = s.gefecht.as_ref().and_then(|g| g.schirme.vorschau).ok_or("keine Vorhersage")?;
            takt(&mut s, Eingabe { feuer: true, ..NICHTS });
            c.check(halt(&s, n) == Halt::Schirm && s.gefecht.as_ref().is_some_and(|g| g.schirme.abwuerfe.len() == 1), || format!("{w}: es löst sich nicht, {:?}: {:?}", halt(&s, n), s.meldung));
            let (mut frei, mut pendelt) = (f64::MAX, 0.0f64);
            let unten = bis_unten(&mut s, 90, |s| {
                frei = frei.min(luft(s, 0));
                if s.gefecht.as_ref().is_some_and(|g| g.schirme.abwuerfe.iter().any(|a| a.frei > 9.0)) {
                    pendelt = pendelt.max(schief(&wo(s, n)));
                }
            });
            let tempo = s.gefecht.as_ref().map_or(0.0, |g| g.schirme.abwuerfe[0].tempo);
            c.check(unten && tempo > 5.8 && tempo < 8.2 && (tempo - sinkt(so.masse)).abs() < 0.8, || format!("{w}: es setzt mit {tempo:.1} m/s auf"));
            lauf(&mut s, 60 * 3, &NICHTS);
            let (i, x) = (wo(&s, n), s.gefecht.as_ref().ok_or("weg")?.ladung.stuecke[n]);
            let weg = Vec3::new(i.pos.x - v0.ort.x, 0.0, i.pos.z - v0.ort.z).length();
            c.check(x.halt == Halt::Frei && !x.platt && !s.sim.is_awake(x.koerper), || format!("{w}: unten {:?}, zerdrückt {}", x.halt, x.platt));
            c.check(i.pos.y.abs() < 0.03 && schief(&i) < 1.0, || format!("{w}: es steht bei {:.2} m, {:.1} Grad schief", i.pos.y, schief(&i)));
            c.check(weg < 8.0, || format!("{w}: {weg:.1} m neben der Vorhersage"));
            c.check(frei > 0.07 && frei < 50.0, || format!("{w}: {frei:.2} m Luft im Laderaum und unter dem Heck"));
            c.check(pendelt < 14.0, || format!("{w}: es pendelt {pendelt:.1} Grad"));
            c.check(p(&s).zuladung == 0.0 && gesagt(&s, "Die Last ist gelandet."), || format!("{w}: danach {:.0} kg an Bord, {:?}", p(&s).zuladung, s.meldung));
            zeile.push(format!("{} {tempo:.1} m/s {weg:.0} m, Luft {frei:.2}", so.name));
        }
        c.note(&format!("{}, aus 300 m: {}", art.name(), zeile.join("; ")));
    }
    Ok(())
}

/// what stands on what: kind, across, along, its yaw, from below
const TURM: [(&str, f64, f64, f64); 4] = [("ladung_palette", 0.0, 0.0, 0.0), ("ladung_palette_kanister", 0.03, 0.0, 0.05), ("ladung_kiste_mittel", 0.04, -0.05, 0.0), ("ladung_kiste_klein", -0.10, 0.02, 0.5)];

/// these on one another at this place of the hold's floor
pub fn turm(s: &mut Spiel, x: f64, z: f64, was: &[(&str, f64, f64, f64)]) -> Result<Vec<usize>, String> {
    let (mut y, mut v) = (0.0, Vec::new());
    for (w, dx, dz, gier) in was {
        v.push(hinein(s, w, Vec3::new(x + dx, y, z + dz), *gier)?);
        y += 2.0 * SORTEN[nr(w)].halb.y;
    }
    Ok(v)
}

/// where the others are in the frame of the first
fn darauf(s: &Spiel, v: &[usize]) -> Vec<Vec3> {
    let u = wo(s, v[0]);
    v.iter().map(|&n| u.inverse_transform_point(wo(s, n).pos)).collect()
}

fn stapel(c: &mut Ctx) -> Result<(), String> {
    let mut s = ueber(Art::C5, &[], 300.0, reise(Art::C5))?;
    // (four on one another; beside them one alone and further in; it leaves after them)
    let v = turm(&mut s, -1.0, -13.0, &TURM)?;
    let neben = hinein(&mut s, "ladung_palette", Vec3::new(1.0, 0.0, -10.0), 0.0)?;
    c.check(auf(&mut s), || String::from("Stapel: die Rampe"));
    let masse: f64 = TURM.iter().map(|w| SORTEN[nr(w.0)].masse).sum();
    let liste = s.gefecht.as_ref().map(|g| g.ladeliste(0)).unwrap_or_default();
    let wer: Vec<(Wer, f64)> = liste.iter().map(|l| (l.wer, l.ladung.masse)).collect();
    c.check(wer == [(Wer::Stueck(v[0] as u32), masse), (Wer::Stueck(neben as u32), 780.0)], || format!("im Laderaum stehen {wer:?}"));
    let hoch: f64 = TURM.iter().map(|w| 2.0 * SORTEN[nr(w.0)].halb.y).sum();
    c.check(liste.first().is_some_and(|l| (l.ladung.halb.y + l.ladung.hoch - hoch).abs() < 0.01), || format!("der Stapel ist {hoch:.2} m hoch, gerechnet wird mit {:?}", liste.first().map(|l| l.ladung)));
    // (the slings run up beside all that reaches out to the pallet's edge; over that, beside the small box, they lean inwards)
    let schulter: f64 = TURM.iter().take(3).map(|w| 2.0 * SORTEN[nr(w.0)].halb.y).sum();
    c.check(liste.first().is_some_and(|l| (l.ladung.schulter + l.ladung.hoch - schulter).abs() < 0.02), || format!("die Gurte knicken auf {:?} statt {schulter:.2} m", liste.first().map(|l| l.ladung.schulter + l.ladung.hoch)));
    // ---- what the pilot reads
    let z = crate::abwurf_hud::zeilen(&s, p(&s));
    let t = crate::texte::t;
    c.check(z.len() == 5 && z[3].0.ends_with(&format!("{} +3", t("Palette mit Kisten"))) && z[3].1 == format!("{masse:.0} kg") && z[4].0 == t("Palette mit Kisten"), || format!("der Pilot liest {z:?}"));
    let vorher = darauf(&s, &v);
    takt(&mut s, Eingabe { feuer: true, ..NICHTS });
    let mut um = 0.0f64;
    c.check(bis_unten(&mut s, 90, |s| um = um.max(verrutscht(&vorher, &darauf(s, &v)))), || String::from("der Stapel kommt nicht herunter"));
    c.check(um < 0.004, || format!("in der Luft verrutscht der Stapel {um:.3} m"));
    lauf(&mut s, 60 * 3, &NICHTS);
    let nachher = darauf(&s, &v);
    let (halte, krumm) = (v.iter().map(|&n| halt(&s, n)).collect::<Vec<_>>(), v.iter().map(|&n| schief(&wo(&s, n))).fold(0.0, f64::max));
    c.check(halte.iter().all(|h| *h == Halt::Frei) && krumm < 1.5 && verrutscht(&vorher, &nachher) < 0.03, || format!("am Boden: {halte:?}, {krumm:.1} Grad schief, verrutscht {:.3} m", verrutscht(&vorher, &nachher)));
    c.check((p(&s).zuladung - 780.0).abs() < 1e-6 && matches!(halt(&s, neben), Halt::Flugzeug { .. }), || format!("die andere Palette: {:?}, {:.0} kg an Bord", halt(&s, neben), p(&s).zuladung));
    // ---- a box across two pallets beside one another goes with the one it stands more on
    let mut s = ueber(Art::C5, &[], 300.0, reise(Art::C5))?;
    let links = turm(&mut s, 0.65, -13.0, &[("ladung_palette", 0.0, 0.0, 0.0), ("ladung_kiste_gross", -0.45, 0.0, 0.0)])?;
    let rechts = hinein(&mut s, "ladung_palette", Vec3::new(-0.65, 0.0, -13.0), 0.0)?;
    let liste: Vec<(Wer, f64)> = s.gefecht.as_ref().map(|g| g.ladeliste(0).iter().map(|l| (l.wer, l.ladung.masse)).collect()).unwrap_or_default();
    let hat = |n: usize, m: f64| liste.contains(&(Wer::Stueck(n as u32), m));
    c.check(liste.len() == 2 && hat(links[0], 1200.0) && hat(rechts, 780.0), || format!("die Kiste über zwei Paletten: {liste:?}, die nähere ist {}", links[0]));
    c.note(&format!("Stapel aus vier: {masse:.0} kg, {hoch:.2} m hoch, in der Luft {um:.4} m verrutscht, am Boden {:.3} m", verrutscht(&vorher, &nachher)));
    Ok(())
}

fn obenauf(c: &mut Ctx) -> Result<(), String> {
    let mut s = ueber(Art::C5, &[Art::Jeep], 300.0, reise(Art::C5))?;
    // (over its bonnet, a second one on that; one more far from it on the floor)
    let (wo_er, oben) = s.gefecht.as_ref().and_then(|g| Some((g.verzurrt(0).first()?.rel, g.panzer[1].bau.halb.y * 2.0))).ok_or("kein Wolf im Laderaum")?;
    let v = turm(&mut s, wo_er.pos.x, wo_er.pos.z, &[("ladung_kiste_klein", 0.0, 0.0, 0.2)])?;
    let g = s.gefecht.as_mut().ok_or("weg")?;
    let boden = g.panzer[0].laderaum().ok_or("kein Laderaum")?.boden;
    g.verzurren_ladung(&mut s.sim, v[0], 0, Vec3::new(wo_er.pos.x, boden + oben + 0.4, wo_er.pos.z), 0.2);
    // (put there twice: once is enough for its weight)
    g.panzer[0].zuladung -= SORTEN[nr("ladung_kiste_klein")].masse;
    let hinten = hinein(&mut s, "ladung_kiste_klein", Vec3::new(2.0, 0.0, wo_er.pos.z + 1.0), 0.0)?;
    c.check(auf(&mut s), || String::from("obenauf: die Rampe"));
    let liste: Vec<(Wer, f64)> = s.gefecht.as_ref().map(|g| g.ladeliste(0).iter().map(|l| (l.wer, l.ladung.masse)).collect()).unwrap_or_default();
    let jeep = Art::Jeep.werte().masse;
    c.check(liste == [(Wer::Fahrzeug(1), jeep + 38.0), (Wer::Stueck(hinten as u32), 38.0)] && (p(&s).zuladung - jeep - 76.0).abs() < 1e-6, || format!("obenauf: im Laderaum stehen {liste:?}, zusammen {:.0} kg", p(&s).zuladung));
    let rel = |s: &Spiel| wagen(s, 1).inverse_transform_point(wo(s, v[0]).pos);
    let vorher = rel(&s);
    takt(&mut s, Eingabe { feuer: true, ..NICHTS });
    let (mut um, mut faellt) = (0.0f64, 0);
    let unten = bis_unten(&mut s, 90, |s| {
        if s.gefecht.as_ref().is_some_and(|g| g.schirme.haelt(g.panzer[1].koerper)) {
            (um, faellt) = (um.max((rel(s) - vorher).length()), faellt + 1);
        }
    });
    c.check(unten && faellt > 1000 && um < 0.004, || format!("obenauf: in {faellt} Takten in der Luft verrutscht sie {um:.3} m"));
    lauf(&mut s, 60 * 5, &NICHTS);
    let (a, b) = (wo(&s, v[0]).pos, wagen(&s, 1).pos);
    c.check(halt(&s, v[0]) == Halt::Frei && (a - b).length() < 5.0 && a.y > -0.02 && !s.gefecht.as_ref().is_some_and(|g| g.ladung.stuecke[v[0]].platt), || format!("obenauf: unten {:?} bei {a:?}, der Wolf bei {b:?}", halt(&s, v[0])));
    c.check(matches!(halt(&s, hinten), Halt::Flugzeug { .. }) && (p(&s).zuladung - 38.0).abs() < 1e-6, || format!("obenauf: noch {:.0} kg an Bord", p(&s).zuladung));
    Ok(())
}

fn reihe(c: &mut Ctx) -> Result<(), String> {
    let mut s = ueber(Art::C5, &[], 400.0, reise(Art::C5))?;
    let mut v = Vec::new();
    for k in 0..8 {
        v.push(hinein(&mut s, if k % 3 == 2 { "ladung_luftpalette_fass" } else { "ladung_luftpalette" }, Vec3::new(if k % 2 == 0 { 1.45 } else { -1.45 }, 0.0, -14.0 + 2.6 * (k / 2) as f64), QUER)?);
    }
    c.check(auf(&mut s), || String::from("Reihe: die Rampe"));
    let (mut nah, mut ruck, mut nick, mut wann) = (f64::MAX, 0.0f64, 0.0f64, Vec::new());
    let mut alt = s.sim.velocity(p(&s).koerper).ok_or("weg")?;
    let mut frei = f64::MAX;
    for k in 0..60 * 80 {
        takt(&mut s, Eingabe { feuer: k == 0, halten: k < 60 * 14, ..NICHTS });
        let g = s.gefecht.as_ref().ok_or("weg")?;
        let v = s.sim.velocity(g.panzer[0].koerper).ok_or("weg")?;
        (ruck, nick) = (ruck.max((v.0 - alt.0).length() / DT / 9.81), nick.max((v.1 - alt.1).length() / DT));
        alt = v;
        let a = &g.schirme.abwuerfe;
        if wann.len() < a.len() {
            wann.push(k as f64 * DT);
        }
        frei = frei.min(luft(&s, 0));
        for (i, x) in a.iter().enumerate().filter(|(_, x)| x.phase != Phase::Liegt) {
            for y in a.iter().take(i) {
                nah = nah.min((x.lage.pos - y.lage.pos).length() - 1.4 * 1.37);
            }
        }
    }
    let g = s.gefecht.as_ref().ok_or("weg")?;
    let ganz = v.iter().filter(|&&n| { let (x, i) = (g.ladung.stuecke[n], wo(&s, n)); x.halt == Halt::Frei && !x.platt && schief(&i) < 1.0 && i.pos.y.abs() < 0.03 }).count();
    c.check(wann.len() == 8 && ganz == 8, || format!("Reihe: {} hinaus, {ganz} stehen heil unten", wann.len()));
    let abstand: Vec<f64> = wann.windows(2).map(|w| w[1] - w[0]).collect();
    c.check(abstand.iter().all(|a| (0.9..1.6).contains(a)), || format!("Reihe: Abstände {abstand:?}"));
    c.check(nah > 0.05 && frei > 0.08, || format!("Reihe: sie kommen sich auf {nah:.2} m nahe, Luft im Laderaum {frei:.2} m"));
    c.check(ruck < 0.6 && nick < 0.35 && g.panzer[0].zuladung == 0.0, || format!("Reihe: das Flugzeug ruckt: {ruck:.2} g, {nick:.2} rad/s², noch {:.0} kg", g.panzer[0].zuladung));
    c.note(&format!("acht Luftpaletten im Abstand {abstand:.1?} s, nächster Abstand {nah:.1} m, Luft {frei:.2} m, die C-5 {ruck:.2} g, {nick:.2} rad/s²"));
    Ok(())
}

fn gabel(c: &mut Ctx) -> Result<(), String> {
    let mut s = ueber(Art::C5, &[], 300.0, reise(Art::C5))?;
    let v = turm(&mut s, 0.0, -13.0, &[("ladung_luftpalette", 0.0, 0.0, 0.0), ("ladung_kiste_klein", 0.3, 0.2, 0.4)])?;
    c.check(auf(&mut s), || String::from("Gabel: die Rampe"));
    takt(&mut s, Eingabe { feuer: true, ..NICHTS });
    // ---- a forklift right under it on its last metres: it takes nothing
    while s.gefecht.as_ref().is_some_and(|g| g.schirme.abwuerfe[0].lage.pos.y > 40.0) {
        takt(&mut s, NICHTS);
    }
    let i = wo(&s, v[0]);
    let gier = physics::math::atan2(-i.rot.rotate(Vec3::Z).x, -i.rot.rotate(Vec3::Z).z);
    let o = Vec3::new(i.pos.x, 0.0, i.pos.z) + i.rot.rotate(Vec3::Z) * -30.0;
    s.panzer_dazu(Art::Stapler, (o, gier), (o, gier));
    let mut genommen = 0;
    c.check(bis_unten(&mut s, 30, |s| genommen += i32::from(matches!(halt(s, v[0]), Halt::Gabel { .. }) || s.gefecht.as_ref().is_some_and(|g| g.schirme.abwuerfe[0].phase != Phase::Liegt) && halt(s, v[0]) != Halt::Schirm)), || String::from("Gabel: sie kommt nicht herunter"));
    c.check(genommen == 0, || format!("in der Luft hielt sie {genommen} Takte lang etwas anderes als der Schirm"));
    // ---- the player gets into the forklift, set before its pocket
    let k = s.gefecht.as_ref().map_or(0, |g| g.panzer.len() - 1);
    lauf(&mut s, 60 * 2, &NICHTS);
    let i = wo(&s, v[0]);
    // (its front to the tines, whichever way it came to stand)
    let d = i.rot.rotate(Vec3::Z);
    let d = Vec3::new(d.x, 0.0, d.z).normalize_or_zero();
    let von = Vec3::new(i.pos.x, 0.02, i.pos.z) + d * 9.0;
    if let Some(g) = s.gefecht.as_mut() {
        g.umsetzen(&mut s.sim, k, von, physics::math::atan2(d.x, d.z));
    }
    s.benutzen(&format!("panzer:{k}"));
    lauf(&mut s, 60, &NICHTS);
    c.check(p(&s).bau.art == Art::Stapler, || String::from("man kommt nicht in den Stapler"));
    arm(&mut s, 0, -1.0, |_| false);
    let hin = |t: f64| [i.pos.x + d.x * t, i.pos.z + d.z * t];
    strecke(&mut s, hin(9.0), hin(2.75 + 1.12), 0.8);
    arm(&mut s, 0, 1.0, |s| hub(s) > 0.35);
    let hoch = wo(&s, v[0]).pos.y;
    c.check(matches!(halt(&s, v[0]), Halt::Gabel { .. }) && hoch > 0.4, || format!("nach der Landung hebt der Stapler sie nicht: {:?}, {hoch:.2} m", halt(&s, v[0])));
    lauf(&mut s, 60 * 4, &Eingabe { vor: -0.8, ..NICHTS });
    let (a, b) = (wo(&s, v[0]).pos, wo(&s, v[1]).pos);
    c.check((a - i.pos).length() > 4.0 && b.y > 2.0, || format!("er fährt sie nicht weg: {:.1} m, die Kiste darauf bei {:.2} m", (a - i.pos).length(), b.y));
    Ok(())
}

fn anhaenger(c: &mut Ctx) -> Result<(), String> {
    // ---- a lorry with its loaded trailer drives in, all is lashed, the ramps shut
    let mut s = ebene(Art::C5)?;
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    let (l, k, v) = gespann(&mut s, 44.0)?;
    let d = drauf(&s, k, &v);
    let z = wagen(&s, 0).pos.z;
    strecke(&mut s, [XJ, 44.0], [XJ, z - 7.0], 2.5);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    in_der_luft(&mut s, 0, Vec3::new(XJ, 300.0, 3000.0), reise(Art::C5))?;
    c.check(auf(&mut s), || format!("Gespann: die Rampe: {:?}", s.meldung));
    let schwer = s.gefecht.as_ref().map_or(0.0, |g| g.panzer[k].beladen);
    let liste: Vec<(Wer, f64)> = s.gefecht.as_ref().map(|g| g.ladeliste(0).iter().map(|l| (l.wer, l.ladung.masse)).collect()).unwrap_or_default();
    let (ma, ml) = (Art::Versorgungsanhaenger.werte().masse, Art::LkwHx.werte().masse);
    c.check(schwer > 6000.0 && liste == [(Wer::Fahrzeug(k), ma + schwer), (Wer::Fahrzeug(l), ml)], || format!("im Laderaum stehen {liste:?}, geladen {schwer:.0} kg"));
    // ---- both, the trailer first
    takt(&mut s, Eingabe { feuer: true, ..NICHTS });
    let los = |s: &Spiel| s.gefecht.as_ref().is_some_and(|g| g.gespann(l).is_none());
    c.check(los(&s), || String::from("der Anhänger hängt noch am Lkw"));
    let (mut um, mut frei) = (0.0f64, f64::MAX);
    for _ in 0..70 {
        takt(&mut s, NICHTS);
        (um, frei) = (um.max(verrutscht(&d, &drauf(&s, k, &v))), frei.min(luft(&s, 0)));
    }
    takt(&mut s, Eingabe { feuer: true, ..NICHTS });
    let unten = bis_unten(&mut s, 90, |s| {
        let faellt = s.gefecht.as_ref().is_some_and(|g| g.schirme.haelt(g.panzer[k].koerper));
        (um, frei) = (if faellt { um.max(verrutscht(&d, &drauf(s, k, &v))) } else { um }, frei.min(luft(s, 0)));
    });
    c.check(unten && s.gefecht.as_ref().is_some_and(|g| g.schirme.abwuerfe.len() == 2), || format!("Gespann: nicht beide sind unten: {:?}", s.meldung));
    c.check(um < 0.03, || format!("in der Luft verrutscht die Ladung des Anhängers {um:.3} m"));
    c.check(frei > 0.08, || format!("Gespann: {frei:.2} m Luft im Laderaum und unter dem Heck"));
    lauf(&mut s, 60 * 4, &NICHTS);
    let halte: Vec<Halt> = v.iter().map(|&n| halt(&s, n)).collect();
    let nach = verrutscht(&d, &drauf(&s, k, &v));
    c.check(halte.iter().all(|h| matches!(h, Halt::Anhaenger { gelenk: Some(_), .. })) && nach < 0.05, || format!("am Boden: {halte:?}, verrutscht {nach:.3} m"));
    let heil = s.gefecht.as_ref().map_or(0.0, |g| g.panzer[k].schaden.struktur.min(g.panzer[l].schaden.struktur));
    c.check(heil > 0.999 && schief(&wagen(&s, k)) < 2.0 && p(&s).zuladung == 0.0, || format!("Gespann: heil {heil:.2}, der Anhänger {:.1} Grad schief, noch {:.0} kg an Bord", schief(&wagen(&s, k)), p(&s).zuladung));
    // ---- the lorry backs up to it (set before it: the way there is anhaenger's test), hooks it on and draws it away
    let (o, h) = s.gefecht.as_ref().and_then(|g| g.oese_ort(&s.sim, k)).ok_or("keine Öse")?;
    let weg = Vec3::new(-h.x, 0.0, -h.z).normalize_or_zero();
    if let Some(g) = s.gefecht.as_mut() {
        g.umsetzen(&mut s.sim, l, Vec3::new(o.x, 0.05, o.z) + weg * (4.23 + 0.5), physics::math::atan2(-weg.x, -weg.z));
    }
    s.benutzen(&format!("panzer:{l}"));
    lauf(&mut s, 90, &NICHTS);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    lauf(&mut s, 120, &NICHTS);
    let a = wagen(&s, k).pos;
    lauf(&mut s, 60 * 8, &Eingabe { vor: 0.7, ..NICHTS });
    let b = wagen(&s, k).pos;
    c.check(!los(&s) && (b - a).length() > 8.0 && verrutscht(&d, &drauf(&s, k, &v)) < 0.06, || format!("der Lkw zieht ihn {:.1} m weit, die Ladung verrutscht {:.3} m: {:?}", (b - a).length(), verrutscht(&d, &drauf(&s, k, &v)), s.meldung));
    c.note(&format!("Gespann: Anhänger mit {schwer:.0} kg; in der Luft {um:.3} m verrutscht, am Boden {nach:.3} m, Luft {frei:.2} m; danach {:.0} m gezogen", (b - a).length()));
    Ok(())
}

/// The trailer in the hold with its sides down: what stands on its bed belongs to it all the same and comes down with it.
fn waende(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene(Art::C5)?;
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    let (l, k, v) = gespann(&mut s, 44.0)?;
    let schwer = s.gefecht.as_ref().map_or(0.0, |g| g.panzer[k].beladen);
    let z = wagen(&s, 0).pos.z;
    strecke(&mut s, [XJ, 44.0], [XJ, z - 7.0], 2.5);
    if let Some(g) = s.gefecht.as_mut() {
        g.panzer[k].offen = true;
    }
    lauf(&mut s, 60 * 2, &NICHTS);
    let (lose, d) = (v.iter().filter(|&&n| halt(&s, n) == Halt::Frei).count(), drauf(&s, k, &v));
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    lauf(&mut s, 60, &NICHTS);
    let um = verrutscht(&d, &drauf(&s, k, &v));
    c.check(um < 0.03, || format!("Bordwände unten: beim Verzurren verrutscht die Ladung {um:.2} m"));
    s.tick(&Eingabe { auf: true, ..NICHTS });
    lauf(&mut s, 60 * 26, &NICHTS);
    let liste: Vec<(Wer, f64)> = s.gefecht.as_ref().map(|g| g.ladeliste(0).iter().map(|l| (l.wer, l.ladung.masse)).collect()).unwrap_or_default();
    let (ma, ml) = (Art::Versorgungsanhaenger.werte().masse, Art::LkwHx.werte().masse);
    c.check(lose == v.len() && liste.len() == 2 && liste[0].0 == Wer::Fahrzeug(k) && (liste[0].1 - ma - schwer).abs() < 1.0 && liste[1] == (Wer::Fahrzeug(l), ml), || format!("mit den Bordwänden unten: {lose} von {} lose, im Laderaum {liste:?}", v.len()));
    in_der_luft(&mut s, 0, Vec3::new(XJ, 300.0, 3000.0), reise(Art::C5))?;
    c.check(auf(&mut s), || format!("Bordwände: die Rampe: {:?}", s.meldung));
    takt(&mut s, Eingabe { feuer: true, ..NICHTS });
    c.check(bis_unten(&mut s, 90, |_| ()), || format!("Bordwände: er ist nicht unten: {:?}", s.meldung));
    lauf(&mut s, 60 * 3, &NICHTS);
    // (down there it is loose again, and stands where it stood)
    let (frei, um) = (v.iter().filter(|&&n| halt(&s, n) == Halt::Frei).count(), verrutscht(&d, &drauf(&s, k, &v)));
    c.check(frei == v.len() && um < 0.05, || format!("Bordwände: am Boden {frei} von {} lose, {um:.2} m verrutscht", v.len()));
    Ok(())
}

fn tief(c: &mut Ctx) -> Result<(), String> {
    let mut s = ueber(Art::C5, &[], 45.0, reise(Art::C5))?;
    let v = turm(&mut s, 0.0, -13.0, &TURM)?;
    c.check(auf(&mut s), || String::from("tief: die Rampe"));
    let sicher = s.gefecht.as_ref().and_then(|g| g.schirme.vorschau).is_some_and(|v| v.sicher());
    c.check(!sicher, || String::from("aus 45 m gilt als sicher"));
    takt(&mut s, Eingabe { feuer: true, ..NICHTS });
    let mut hart = false;
    c.check(bis_unten(&mut s, 60, |s| hart |= gesagt(s, "hart aufgeschlagen")), || String::from("tief: es kommt nicht herunter"));
    lauf(&mut s, 60 * 8, &NICHTS);
    let g = s.gefecht.as_ref().ok_or("weg")?;
    let platt = v.iter().filter(|&&n| g.ladung.stuecke[n].platt && g.ladung.stuecke[n].halt == Halt::Frei).count();
    let y: Vec<f64> = v.iter().map(|&n| wo(&s, n).pos.y).collect();
    c.check(hart && platt == 4, || format!("aus 45 m sind {platt} von vier zerdrückt, gemeldet {hart}"));
    c.check(y.iter().all(|y| (-0.05..1.0).contains(y)) && y.iter().skip(1).filter(|y| **y < 0.5).count() >= 2, || format!("aus 45 m liegen sie auf {y:.2?} m"));
    let h = g.ladung.stuecke[v[0]].halb().y;
    c.check((h - SORTEN[nr(TURM[0].0)].halb.y * PLATT).abs() < 1e-9, || format!("die Palette ist noch {:.2} m hoch", 2.0 * h));
    // ---- forks before it find nothing
    let i = wo(&s, v[0]);
    let d = i.rot.rotate(Vec3::Z);
    let d = Vec3::new(d.x, 0.0, d.z).normalize_or_zero();
    let o = (Vec3::new(i.pos.x, 0.05, i.pos.z) + d * 6.0, physics::math::atan2(d.x, d.z));
    s.panzer_dazu(Art::Stapler, o, o);
    let k = s.gefecht.as_ref().map_or(0, |g| g.panzer.len() - 1);
    s.benutzen(&format!("panzer:{k}"));
    lauf(&mut s, 60, &NICHTS);
    let stand = s.gefecht.as_ref().and_then(|g| g.gabelstand(&s.sim));
    c.check(p(&s).bau.art == Art::Stapler && !matches!(stand, Some(game2_core::ladung::Gabelstand::Vor { sorte, .. }) if sorte == nr(TURM[0].0)), || format!("die Gabel findet an der zerdrückten Palette {stand:?}"));
    // ---- R
    s.tick(&Eingabe { zuruecksetzen: true, ..NICHTS });
    lauf(&mut s, 60 * 2, &NICHTS);
    let g = s.gefecht.as_ref().ok_or("weg")?;
    c.check(v.iter().all(|&n| !g.ladung.stuecke[n].platt && g.ladung.stuecke[n].halt == Halt::Frei) && g.schirme.abwuerfe.is_empty(), || String::from("R macht sie nicht wieder heil"));
    // ---- R while one is in the air
    let mut s = ueber(Art::C5, &[], 300.0, reise(Art::C5))?;
    let v = turm(&mut s, 0.0, -13.0, &TURM)?;
    auf(&mut s);
    takt(&mut s, Eingabe { feuer: true, ..NICHTS });
    for _ in 0..60 * 9 {
        takt(&mut s, NICHTS);
    }
    let faellt = halt(&s, v[0]) == Halt::Schirm && matches!(halt(&s, v[3]), Halt::Auf { .. });
    s.tick(&Eingabe { zuruecksetzen: true, ..NICHTS });
    lauf(&mut s, 60 * 2, &NICHTS);
    let heim = v.iter().filter(|&&n| { let g = s.gefecht.as_ref(); halt(&s, n) == Halt::Frei && g.is_some_and(|g| (wo(&s, n).pos - g.ladung.stuecke[n].start.0).length() < 8.0) }).count();
    c.check(faellt && heim == 4, || format!("R aus der Luft: es fiel {faellt}, {heim} von vier sind wieder da"));
    Ok(())
}

fn gleich(c: &mut Ctx) -> Result<(), String> {
    let mut summen = [0u64; 2];
    for x in summen.iter_mut() {
        let mut s = ueber(Art::C5, &[], 250.0, reise(Art::C5))?;
        let mut v = turm(&mut s, -1.4, -13.0, &TURM)?;
        v.push(hinein(&mut s, "ladung_luftpalette", Vec3::new(1.4, 0.0, -12.0), QUER)?);
        v.push(hinein(&mut s, "ladung_fass", Vec3::new(0.0, 0.0, -9.0), 0.0)?);
        auf(&mut s);
        for k in 0..60 * 40 {
            takt(&mut s, Eingabe { feuer: k == 0, halten: k < 240, ..NICHTS });
            for &n in &v {
                let l: Iso = wo(&s, n);
                for w in [l.pos.x, l.pos.y, l.pos.z, l.rot.x, l.rot.y, l.rot.z, l.rot.w] {
                    *x = (*x ^ w.to_bits()).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(17);
                }
            }
        }
        c.check(v.iter().all(|&n| halt(&s, n) == Halt::Frei), || String::from("gleich: nicht alles ist unten"));
    }
    c.check(summen[0] == summen[1] && summen[0] == SUMME, || format!("zweimal derselbe Abwurf: {summen:x?}, erwartet {SUMME:x}"));
    Ok(())
}

/// the way of all of them, tick by tick: the same on Windows and Linux
const SUMME: u64 = 0x6CEC_FE95_9941_FA46;
