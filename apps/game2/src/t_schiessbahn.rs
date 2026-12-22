// t_schiessbahn -- (Munster, military round 3) game2 --test schiessbahn: the infantry's range (game2_core schiessbahn.rs)
//
//   ringe      what a hole is worth, on every kind of target, at its rings' edges and beside it
//   platz      the ground: level at the stand and along the way from the vehicle park, walked in under a minute; the clearing lane, the
//              barracks and the yard as they were; no tree, no crew's way on it
//   treffer    a shot at every distance: the hole where the bullet went (worked out here once more), its rings; outlines fall and come back,
//              ring targets stay; beside it nothing
//   laeufer    the runners cross from end to end and are hit on their way
//   uebung     the exercise: all hit, none hit, its count and time, a best result only for a better one, its end by leaving, by another
//              weapon, by the button; its file
//   sperre     no shot leaves: every place, every direction that is allowed ends on the range (or over the butt in the wood to the south)
//   werfer     the launchers' lane: its boards fall to grenades, rockets, hand grenades; rifles not there, launchers not on the lanes
//   munition   full again at the table; what one can use there; the place on the home screen; the lines the player reads
//   stadt      nothing of it in the town

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use base::rng::Pcg32;
use game2_core::gefecht::{Geschoss, Was, ZU_FUSS};
use game2_core::munster::{wald, wege, Gelaende, LAGER_Y, ZAUN};
use game2_core::schiessbahn::{self as bahn, klasse, ringe, umriss, Bestwert, Klasse, Loch, BAHNEN, FANG, FANG_H, GROSS, KLEIN, LAUF, LINIE, MASSE, PLATZ, RING_25, RING_50, TAFEL, WERFER, WERFERZIELE};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use game2_core::waffen::PATRONE_556;
use game2_core::wurf;
use physics::math::{sincos, sqrt};
use physics::{CharacterState, Vec3};

use crate::t_handwaffen::{in_der_hand, sch};
use crate::t_panzer::lauf;
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    werte(c);
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        platz(c, &g)?;
        treffer(c, &g)?;
        laeufer(c, &g)?;
        uebung(c, &g)?;
        sperre(c, &g)?;
        werfer(c, &g)?;
        munition(c, &g)?;
        stadt(c)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

/// a game with two weapons, the player at a lane, the first weapon in his hands
fn spiel(g: &Arc<Gelaende>, haupt: &str, zweit: &str, an: usize) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    s.bewaffnen(haupt, zweit)?;
    hin(&mut s, bahn::mitte(an), LINIE - 0.8);
    in_der_hand(&mut s, 0);
    Ok(s)
}

/// the player at a place, looking down the range
fn hin(s: &mut Spiel, x: f64, z: f64) {
    s.figur = CharacterState::new(Vec3::new(x, LAGER_Y + 0.17, z));
    s.kamera.yaw = core::f64::consts::PI;
    s.kamera.pitch = 0.0;
    s.gier = s.kamera.yaw;
    s.kamera_setzen();
    lauf(s, 10, &Eingabe::default());
}

fn die_bahn(s: &Spiel) -> &bahn::Bahn {
    &s.karte.as_ref().expect("Munster").schiessbahn
}

fn die_bahn_mut(s: &mut Spiel) -> &mut bahn::Bahn {
    &mut s.karte.as_mut().expect("Munster").schiessbahn
}

/// a target's middle
fn mitte(z: &bahn::Ziel) -> Vec3 {
    let [_, unten, oben, _] = MASSE[z.art as usize];
    z.ort + Vec3::new(0.0, 0.5 * (unten + oben), 0.0)
}

/// the eye on a point as a good shot has it: against the sway he sees in his sight
fn halten(s: &mut Spiel, p: Vec3) {
    let (yaw, pitch) = s.ziel_auf(p);
    let [u, v] = sch(s).schwanken(s.takt as f64, s.ruhe(), 0.0);
    let [a, b] = sch(s).rueck;
    (s.kamera.yaw, s.kamera.pitch) = (yaw + u + a, pitch - v - b);
}

/// the sight on a point for so many ticks, then a shot -> whether it was fired
fn schuss(s: &mut Spiel, p: impl Fn(&Spiel) -> Vec3, zielen: u32) -> bool {
    let vorher = sch(s).schuesse;
    for _ in 0..zielen {
        let q = p(s);
        halten(s, q);
        s.tick(&Eingabe { mg: true, ..Eingabe::default() });
    }
    let q = p(s);
    halten(s, q);
    s.tick(&Eingabe { mg: true, feuer: true, halten: true, ..Eingabe::default() });
    sch(s).schuesse > vorher
}

fn werte(c: &mut Ctx) {
    // (worked out by hand: rings of 25 mm at 25 m, of 50 mm at 50 m, their middle 1.35 m up)
    for (art, u, v, soll) in [
        (RING_25, 0.0, 1.35, Some(10)),
        (RING_25, 0.024, 1.35, Some(10)),
        (RING_25, 0.026, 1.35, Some(9)),
        (RING_25, 0.0, 1.35 + 0.112, Some(6)),
        (RING_25, -0.17, 1.35 - 0.17, Some(1)),
        (RING_25, 0.251, 1.35, Some(0)),
        (RING_25, 0.29, 1.62, Some(0)),
        (RING_25, 0.31, 1.35, None),
        (RING_25, 0.0, 1.66, None),
        (RING_50, 0.049, 1.35, Some(10)),
        (RING_50, 0.0, 1.35 - 0.301, Some(4)),
        (RING_50, 0.56, 1.35, None),
        (KLEIN, 0.24, 0.9, Some(10)),
        (KLEIN, 0.26, 0.9, None),
        (KLEIN, 0.0, 1.49, Some(10)),
        (KLEIN, 0.20, 1.45, None),
        (GROSS, 0.29, 0.52, Some(10)),
        (GROSS, 0.0, 0.48, None),
        (GROSS, 0.0, 2.11, None),
        (TAFEL, 0.99, 1.85, Some(10)),
        (TAFEL, 1.01, 1.0, None),
    ] {
        c.check(ringe(art, u, v) == soll, || format!("Scheibe {art} bei ({u}, {v}): {:?}, soll {soll:?}", ringe(art, u, v)));
        c.check(ringe(art, u, v) == ringe(art, -u, v), || format!("Scheibe {art}: links wie rechts"));
    }
    // (an outline is nowhere wider than its board, and it has no gap)
    for art in [KLEIN, GROSS] {
        let [b, unten, oben, _] = MASSE[art as usize];
        let ok = (1..200).all(|k| umriss(art, unten + (oben - unten) * k as f64 / 200.0).is_some_and(|x| x > 0.01 && x <= b));
        c.check(ok, || format!("Umriss {art}"));
    }
}

fn platz(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // ---- level where one stands; the banks as high as the rules take them for; the butt
    for k in 0..=BAHNEN {
        let x = bahn::mitte(k);
        for z in [LINIE - 7.0, LINIE - 1.0, LINIE + 3.0, LINIE + 40.0] {
            c.check((g.hoehe(x, z) - LAGER_Y).abs() < 0.06, || format!("Bahn {k}: Boden bei z {z}: {:.2}", g.hoehe(x, z)));
        }
    }
    for x in bahn::KRONEN {
        for k in 0..28 {
            let z = bahn::WALL_Z + 8.0 + 10.0 * k as f64;
            let h = g.hoehe(x, z) - bahn::sohle(-320.0, z);
            c.check((bahn::WALL_H - 0.6..bahn::WALL_H + 1.2).contains(&h), || format!("Wall bei ({x}, {z}): {h:.2} m"));
        }
    }
    for k in 0..12 {
        let x = -298.0 - 10.0 * k as f64;
        let h = g.hoehe(x, FANG[1]) - bahn::sohle(-320.0, FANG[1]);
        c.check(h > FANG_H - 1.2, || format!("Kugelfang bei x {x}: {h:.2} m"));
        c.check(g.boden(x, FANG[0] + 6.0)[2] > 150, || format!("Kugelfang bei x {x}: Sand {:?}", g.boden(x, FANG[0] + 6.0)));
    }
    // ---- nothing changed where others are: the clearing lane in the hollow, the barracks, the vehicle park, the fuel depot
    for (was, [x0, z0, x1, z1]) in [("Räumbahn", [-582.0, 500.0, -518.0, 815.0]), ("Kaserne", [-265.0, 866.0, 330.0, 1120.0]), ("Hof", [-210.0, 730.0, 210.0, 862.0]), ("Tanklager", [-262.0, 776.0, -230.0, 808.0])] {
        let mut anders = 0.0f64;
        for i in 0..=20 {
            for k in 0..=20 {
                let (x, z) = (x0 + (x1 - x0) * i as f64 / 20.0, z0 + (z1 - z0) * k as f64 / 20.0);
                anders = anders.max((bahn::hoehe(x, z, 5.0) - 5.0).abs());
            }
        }
        c.check(anders == 0.0, || format!("{was}: der Boden um {anders:.3} m anders"));
    }
    // ---- no tree, no wood, no crew's way, no foreign building on it
    let im_weg = g.baeume.iter().filter(|b| b.art != ZAUN && bahn::abstand(b.ort.x, b.ort.z) < 2.0).count();
    c.check(im_weg == 0, || format!("{im_weg} Bäume auf der Schießbahn"));
    // (a piece of fence is 2.5 m long: none reaches into the way or stands within half a metre of it)
    let am_weg = |x: f64, z: f64| {
        let [x0, z0, x1, z1] = bahn::WEG;
        x < x0 - 2.0 && x > x1 - 2.0 && (z - z0 - (z1 - z0) * (x - x0) / (x1 - x0)).abs() < bahn::WEG_B + 1.25 + 0.5
    };
    let im_weg = g.baeume.iter().filter(|b| b.art == ZAUN && (bahn::drin(b.ort.x, b.ort.z) || am_weg(b.ort.x, b.ort.z))).count();
    c.check(im_weg == 0, || format!("{im_weg} Zaunfelder auf der Schießbahn oder auf ihrem Weg"));
    c.check(wald(-320.0, 900.0) == 0.0 && wald(-390.0, 1000.0) == 0.0, || String::from("Wald auf der Schießbahn"));
    let (knoten, _) = wege(g, 32.0);
    let da = knoten.iter().filter(|k| bahn::abstand(k[0], k[1]) < 4.0).count();
    c.check(da == 0 && knoten.len() > 1000, || format!("{da} von {} Wegpunkten der Besatzungen auf der Schießbahn", knoten.len()));
    let fremd = g.bauten.iter().filter(|b| bahn::drin(b.ort.x, b.ort.z) && !b.art.starts_with("schiess") && b.art != "lampe").count();
    c.check(fremd == 0, || format!("{fremd} fremde Bauten auf der Schießbahn"));
    // ---- the way from the vehicle park, past the fuel depot: on foot (walking, not running) under a minute, without a step to climb
    let mut s = spiel(g, "g95", "", 0)?;
    s.tick(&Eingabe { waffe: Some(2), ..Eingabe::default() });
    s.figur = CharacterState::new(g.ort(-211.0, 739.0) + Vec3::new(0.0, 0.05, 0.0));
    let ziel = Vec3::new(-300.5, LAGER_Y, 739.5);
    let mut t = 0.0;
    while t < 70.0 && s.figur.position.x > ziel.x {
        (s.kamera.yaw, _) = s.ziel_auf(ziel + Vec3::new(-3.0, 1.0, 0.0));
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        t += DT;
    }
    let p = s.figur.position;
    c.check(t < 60.0 && p.x <= ziel.x && (p.y - ziel.y).abs() < 0.1, || format!("vom Hof zum Stand: {t:.1} s, dann bei ({:.1}, {:.2}, {:.1})", p.x, p.y, p.z));
    Ok(())
}

/// what a hole is worth, by a formula of this file: rings by the distance from the middle; an outline 10 where it is surely one, None beside
/// it and at its round rim
fn wert(art: u8, u: f64, v: f64) -> Option<i32> {
    let [b, unten, oben, r] = MASSE[art as usize];
    if r > 0.0 {
        let y = v - 0.5 * (unten + oben);
        let d = sqrt(u * u + y * y);
        return (u.abs() <= b && y.abs() <= 0.5 * (oben - unten)).then(|| (1..=10).rev().find(|n| d < r * (11 - n) as f64 / 10.0).unwrap_or(0));
    }
    (v > unten && v < oben - 0.2 * b && u.abs() < if v < oben - 1.4 * b { b } else { 0.4 * b }).then_some(10)
}

/// the shot in the air and where it goes through a target's plane, worked out from its ticks alone
fn bahnpunkt(s: &mut Spiel, z: f64, ticks: u32) -> Option<Vec3> {
    let mut alt: Option<Vec3> = None;
    for _ in 0..ticks {
        let jetzt = s.gefecht.as_ref().and_then(|g| g.geschosse.iter().filter(|x| x.von == ZU_FUSS).max_by_key(|x| x.nr)).map(|x| (x.ort, x.v));
        if let Some((p, v)) = jetzt {
            let a = alt.unwrap_or(p - v * DT);
            if a.z <= z && p.z > z {
                return Some(a + (p - a) * ((z - a.z) / (p.z - a.z)));
            }
            alt = Some(p);
        }
        s.tick(&Eingabe { mg: true, ..Eingabe::default() });
    }
    None
}

fn treffer(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for (waffe, an) in [("g28", 2), ("g95", 5)] {
        let mut s = spiel(g, waffe, "", an)?;
        // (each lane's own: five of them, nobody else's)
        let meine: Vec<usize> = die_bahn(&s).ziele.iter().enumerate().filter(|(_, z)| z.bahn == Some(an)).map(|x| x.0).collect();
        c.check(meine.len() == 5, || format!("Bahn {an}: {} Scheiben", meine.len()));
        for &k in &meine {
            let z = die_bahn(&s).ziele[k].clone();
            let [b0, unten, oben, r] = MASSE[z.art as usize];
            let rund = r > 0.0;
            // (the ring targets in the middle, then three rings beside it; every target until it is hit, four shots at the most: at 300 m the
            // weapon scatters as wide as the board)
            for daneben in if rund { &[0.0, 0.35][..] } else { &[0.0][..] } {
                die_bahn_mut(&mut s).neue_scheiben(an);
                // (a rifle zeroed at 300 m shoots high at 100 m: a hand lower, so that it goes through the broad part)
                let p = mitte(&z) - Vec3::new(daneben * r, if z.art == KLEIN { 0.15 } else { 0.0 }, 0.0);
                let (mut ringe, mut treffer) = (0, 0);
                for n in 1..=4 {
                    c.check(schuss(&mut s, |_| p, 100), || format!("{waffe} auf {} m: kein Schuss ({:?})", z.weit, s.meldung.as_ref().map(|m| m.text.clone())));
                    let durch = bahnpunkt(&mut s, z.ort.z, 90);
                    lauf(&mut s, 2, &Eingabe::default());
                    let Some(q) = durch else {
                        c.check(false, || format!("{waffe} auf {} m: der Schuss kam nicht an", z.weit));
                        break;
                    };
                    let (u, v) = (z.ort.x - q.x, q.y - z.ort.y);
                    let soll = wert(z.art, u, v);
                    let b = die_bahn(&s);
                    let jetzt = &b.ziele[k];
                    c.check(b.zaehler[an].schuesse == n, || format!("{waffe} auf {} m: {} Schüsse gezählt, {n} gefeuert", z.weit, b.zaehler[an].schuesse));
                    c.check(b.ziele.iter().enumerate().all(|(i, z)| i == k || z.loecher.is_empty()), || format!("{waffe} auf {} m: ein Loch in einer anderen Scheibe", z.weit));
                    let Some(soll) = soll else {
                        // (beside it, or at its rim, where this file's formula does not say)
                        c.check(u.abs() > 0.4 * b0 || v <= unten || v >= oben - 0.2 * b0, || format!("{waffe} auf {} m: ({u:.3}, {v:.3}) ohne Wert", z.weit));
                        if jetzt.loecher.is_empty() {
                            continue;
                        }
                        treffer = 1;
                        break;
                    };
                    let gut = jetzt.loecher.len() == 1 && (jetzt.loecher[0].u as f64 - u).abs() < 0.004 && (jetzt.loecher[0].v as f64 - v).abs() < 0.004;
                    c.check(gut, || format!("{waffe} auf {} m: Loch {:?}, der Schuss ging durch ({u:.3}, {v:.3})", z.weit, jetzt.loecher));
                    let hat = jetzt.loecher.first().map_or(99, |l| l.ringe as i32);
                    c.check(hat == soll, || format!("{waffe} auf {} m: {hat} Ringe, soll {soll} (({u:.3}, {v:.3}))", z.weit));
                    c.check(!rund || (soll - if *daneben == 0.0 { 9 } else { 6 }).abs() <= 2, || format!("{waffe} auf {} m, {daneben} daneben: {soll} Ringe", z.weit));
                    (ringe, treffer) = (soll as u32, 1);
                    c.check(b.zaehler[an].treffer == 1 && b.zaehler[an].ringe == ringe, || format!("{waffe} auf {} m gezählt: {:?}", z.weit, b.zaehler[an]));
                    c.check(b.auf_dem_schirm(an) == Some(k), || format!("der Bildschirm zeigt {:?}, getroffen ist {k}", b.auf_dem_schirm(an)));
                    break;
                }
                c.check(treffer == 1, || format!("{waffe} auf {} m: vier Schüsse, keiner getroffen", z.weit));
                // ---- outlines fall, lie, come back; ring targets stay
                lauf(&mut s, 60, &Eingabe::default());
                let liegt = die_bahn(&s).ziele[k].klappt;
                c.check(if rund { liegt == 0.0 } else { liegt > 0.99 }, || format!("{} m: eine Sekunde nach dem Treffer gefallen {liegt:.2}", z.weit));
                lauf(&mut s, 200, &Eingabe::default());
                let steht = &die_bahn(&s).ziele[k];
                c.check(steht.klappt == 0.0 && steht.steht && steht.loecher.len() == 1, || format!("{} m: steht nach vier Sekunden nicht wieder ({:.2})", z.weit, steht.klappt));
                c.note(&format!("{waffe} {} m: {ringe} Ringe", z.weit));
            }
            // ---- half a metre beside its edge: nothing
            die_bahn_mut(&mut s).neue_scheiben(an);
            let b = MASSE[z.art as usize][0] + 0.5;
            let p = mitte(&z) + Vec3::new(if z.ort.x > bahn::mitte(an) { b } else { -b }, 0.0, 0.0);
            schuss(&mut s, |_| p, 60);
            lauf(&mut s, 60, &Eingabe::default());
            c.check(die_bahn(&s).ziele[k].loecher.is_empty() && die_bahn(&s).ziele[k].klappt == 0.0, || format!("{} m: ein Schuss daneben zählt", z.weit));
        }
    }
    // ---- a target that lies is not hit
    let mut s = spiel(g, "g28", "", 3)?;
    let Some(k) = die_bahn(&s).ziele.iter().position(|z| z.bahn == Some(3) && z.weit == 100.0) else { return Err(String::from("keine Scheibe auf 100 m")) };
    let p = mitte(&die_bahn(&s).ziele[k]);
    schuss(&mut s, |_| p, 80);
    lauf(&mut s, 70, &Eingabe { mg: true, ..Eingabe::default() });
    schuss(&mut s, |_| p, 1);
    lauf(&mut s, 30, &Eingabe::default());
    let z = &die_bahn(&s).ziele[k];
    c.check(sch(&s).schuesse == 2 && z.loecher.len() == 1, || format!("durch die liegende Scheibe: {} Schüsse, {} Löcher", sch(&s).schuesse, z.loecher.len()));
    Ok(())
}

fn laeufer(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "g28", "", 4)?;
    let wer: Vec<usize> = die_bahn(&s).ziele.iter().enumerate().filter(|(_, z)| z.fahrt.is_some()).map(|x| x.0).collect();
    c.check(wer.len() == 2, || format!("{} Läuferscheiben", wer.len()));
    let (mut lo, mut hi, mut sprung) = ([f64::MAX; 2], [f64::MIN; 2], 0.0f64);
    let mut alt = [0, 1].map(|k| die_bahn(&s).ziele[wer[k]].ort.x);
    for _ in 0..50 * 60 {
        s.tick(&Eingabe::default());
        for k in 0..2 {
            let x = die_bahn(&s).ziele[wer[k]].ort.x;
            (lo[k], hi[k]) = (lo[k].min(x), hi[k].max(x));
            sprung = sprung.max((x - alt[k]).abs());
            alt[k] = x;
        }
    }
    for k in 0..2 {
        c.check((lo[k] - LAUF[0]).abs() < 0.1 && (hi[k] - LAUF[1]).abs() < 0.1, || format!("Läufer {k}: von {:.1} bis {:.1}", lo[k], hi[k]));
    }
    c.check(sprung < 0.06, || format!("ein Läufer springt um {sprung:.2} m"));
    // ---- hit on its way: the sight ahead of it by its speed times the bullet's flight
    for k in wer {
        while !(LAUF[0] + 8.0..LAUF[1] - 8.0).contains(&die_bahn(&s).ziele[k].ort.x) {
            s.tick(&Eingabe::default());
        }
        let v0 = sch(&s).waffe().map_or(800.0, |w| w.v0);
        let x0 = die_bahn(&s).ziele[k].ort.x;
        s.tick(&Eingabe::default());
        let v = (die_bahn(&s).ziele[k].ort.x - x0) / DT;
        let vor = move |s: &Spiel| {
            let z = &die_bahn(s).ziele[k];
            mitte(z) + Vec3::new(v * (z.weit / v0 + 1.5 * DT), 0.0, 0.0)
        };
        let n = die_bahn(&s).ziele[k].loecher.len();
        schuss(&mut s, vor, 40);
        lauf(&mut s, 50, &Eingabe::default());
        let z = &die_bahn(&s).ziele[k];
        c.check(z.loecher.len() == n + 1 && z.klappt > 0.8, || format!("Läufer auf {} m: {} Löcher, gefallen {:.2}", z.weit, z.loecher.len(), z.klappt));
    }
    Ok(())
}

/// shoots at every target that is up; `daneben`: beside it -> the seconds the exercise took
fn schiessen(s: &mut Spiel, daneben: bool) -> f64 {
    let mut t = 0u32;
    while die_bahn(s).uebung.is_some() && t < 200 * 60 {
        let ziel = die_bahn(s).uebung.as_ref().filter(|u| u.oben.is_some_and(|o| o > 0.7)).map(|u| u.folge[u.nr]);
        let mut e = Eingabe { mg: true, ..Eingabe::default() };
        if let Some(k) = ziel {
            let z = &die_bahn(s).ziele[k];
            let v = z.fahrt.map_or(0.0, |f| f[2]);
            let v0 = sch(s).waffe().map_or(800.0, |w| w.v0);
            // (a runner goes the way it came from)
            let u = die_bahn(s).uebung.as_ref().and_then(|u| u.oben).unwrap_or(0.0);
            let hin = if (z.ort.x - LAUF[0] - v * u).abs() < 0.5 { 1.0 } else { -1.0 };
            let p = mitte(z) + Vec3::new(if daneben { 1.5 } else { hin * v * (z.weit / v0 + 1.5 * DT) }, 0.0, 0.0);
            halten(s, p);
            e.feuer = t % 45 == 0;
            e.halten = e.feuer;
        }
        s.tick(&e);
        t += 1;
    }
    t as f64 * DT
}

fn uebung(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "g28", "g95", 6)?;
    c.check(klasse(&sch(&s).waffen[0]) == Klasse::Gewehr && sch(&s).waffe().is_some_and(|w| klasse(w) == Klasse::Zielfernrohr), || String::from("die Klassen der Waffen"));
    // ---- all hit
    s.benutzen(&format!("schiessbahn:uebung:{}", 6));
    let Some(u) = die_bahn(&s).uebung.clone() else { return Err(format!("die Übung beginnt nicht: {:?}", s.meldung)) };
    c.check(u.folge.len() == 10 && u.folge.iter().all(|&k| die_bahn(&s).ziele[k].bahn.is_none_or(|b| b == 6)), || format!("die Folge {:?}", u.folge));
    lauf(&mut s, 60, &Eingabe { mg: true, ..Eingabe::default() });
    c.check(die_bahn(&s).ziele.iter().filter(|z| z.bahn == Some(6)).all(|z| z.klappt > 0.99), || String::from("vor der ersten Scheibe liegt nicht alles"));
    c.check(die_bahn(&s).ziele.iter().filter(|z| z.bahn == Some(5)).all(|z| z.klappt == 0.0), || String::from("die Nachbarbahn liegt auch"));
    let t = schiessen(&mut s, false);
    let Some(e) = die_bahn(&s).ergebnis else { return Err(String::from("kein Ergebnis")) };
    c.check(e.von == 10 && e.treffer >= 9 && e.ringe == 10 * e.treffer && e.bestwert, || format!("alles getroffen: {e:?}"));
    c.check(e.zeit > 6.0 && e.zeit < 45.0 && t > e.zeit + 9.0 * bahn::PAUSE, || format!("Zeit {:.1} s in {t:.1} s", e.zeit));
    lauf(&mut s, 60, &Eingabe::default());
    c.check(die_bahn(&s).ziele.iter().all(|z| z.steht && z.klappt < 1e-9), || String::from("nach der Übung stehen nicht alle"));
    let best = die_bahn(&s).bestwerte.clone();
    c.check(best.len() == 1 && best[0].datei == "g28" && best[0].ringe == e.ringe && die_bahn(&s).merken, || format!("der Bestwert {best:?}"));
    // ---- none hit: its time is the targets' whole time; the best result stays
    s.uebung_beginnen(6);
    let folge = die_bahn(&s).uebung.as_ref().map(|u| u.folge.clone()).unwrap_or_default();
    let soll: f64 = folge.iter().map(|&k| &die_bahn(&s).ziele[k]).map(|z| z.fahrt.map_or(bahn::zeit(z.art, z.weit), |[a, b, v]| (b - a) / v + 0.6)).sum();
    let vorher = sch(&s).schuesse;
    schiessen(&mut s, true);
    let Some(e) = die_bahn(&s).ergebnis else { return Err(String::from("kein zweites Ergebnis")) };
    // (the G28's magazine holds twenty, nobody loads a new one)
    c.check(e.schuesse == sch(&s).schuesse - vorher && e.schuesse >= 15, || format!("{} Schüsse gezählt, {} gefeuert", e.schuesse, sch(&s).schuesse - vorher));
    c.check(e.treffer == 0 && e.ringe == 0 && !e.bestwert && (e.zeit - soll).abs() < 0.2, || format!("nichts getroffen: {e:?}, die Scheiben stehen {soll:.1} s"));
    c.check(die_bahn(&s).bestwerte == best, || String::from("ein schlechteres Ergebnis ersetzt den Bestwert"));
    // ---- the count of its own: every second target hit by hand
    s.uebung_beginnen(6);
    let mut n = 0;
    for _ in 0..200 * 60 {
        let Some(u) = die_bahn(&s).uebung.clone() else { break };
        if u.oben.is_some_and(|o| o > 0.5) && u.nr % 2 == 0 {
            let z = die_bahn(&s).ziele[u.folge[u.nr]].clone();
            let auge = Vec3::new(z.ort.x, z.ort.y + 1.0, LINIE);
            n += 1;
            loecher(&mut s, auge, mitte(&z));
        }
        s.tick(&Eingabe::default());
    }
    let e = die_bahn(&s).ergebnis;
    c.check(n == 5 && e.is_some_and(|e| e.treffer == 5 && e.ringe == 50 && !e.bestwert), || format!("jede zweite: {n} getroffen, gezählt {e:?}"));
    // ---- it ends: by the button, by leaving, by another weapon; nothing is counted
    for (wie, wort) in [(0, "Übung abgebrochen."), (1, "Übung abgebrochen: den Stand verlassen."), (2, "Übung abgebrochen: eine andere Waffe in der Hand.")] {
        hin(&mut s, bahn::mitte(6), LINIE - 0.8);
        in_der_hand(&mut s, 0);
        s.uebung_beginnen(6);
        lauf(&mut s, 30, &Eingabe::default());
        c.check(die_bahn(&s).uebung.is_some() && die_bahn(&s).ergebnis.is_none(), || format!("Abbruch {wie}: läuft nicht"));
        match wie {
            0 => s.uebung_beginnen(6),
            1 => hin(&mut s, bahn::mitte(6), LINIE - 12.0),
            _ => in_der_hand(&mut s, 1),
        }
        c.check(s.meldung.as_ref().is_some_and(|m| m.text == wort), || format!("Abbruch {wie}: {:?}", s.meldung.as_ref().map(|m| &m.text)));
        c.check(die_bahn(&s).uebung.is_none() && die_bahn(&s).ergebnis.is_none() && die_bahn(&s).bestwerte == best, || format!("Abbruch {wie}: gezählt"));
    }
    // ---- not without a weapon, not from afar
    s.tick(&Eingabe { waffe: Some(2), ..Eingabe::default() });
    lauf(&mut s, 60, &Eingabe::default());
    s.uebung_beginnen(6);
    c.check(die_bahn(&s).uebung.is_none(), || String::from("eine Übung ohne Waffe"));
    in_der_hand(&mut s, 0);
    s.uebung_beginnen(2);
    c.check(die_bahn(&s).uebung.is_none(), || String::from("eine Übung an einer fremden Bahn"));
    // ---- the file of the best results: there and back, rubbish left out
    let b = die_bahn_mut(&mut s);
    b.bestwerte.push(Bestwert { datei: String::from("p8"), ringe: 61, treffer: 8, zeit: 40.26 });
    let text = crate::schiessbahn_hud::schreiben(b);
    let zurueck = crate::schiessbahn_hud::lesen(&format!("{text}unsinn=1 2 3\np8=99 9 1\ng95=x\n"));
    c.check(zurueck.len() == 2 && zurueck[1].ringe == 61 && (zurueck[1].zeit - 40.3).abs() < 1e-9 && zurueck[0].ringe == best[0].ringe, || format!("die Datei: {zurueck:?} aus {text:?}"));
    // ---- the order is not always the same; every kind of weapon has targets at its lane
    let mut folgen = Vec::new();
    for w in sch(&s).waffen.clone().iter() {
        let an = if klasse(w) == Klasse::Werfer { WERFER } else { 1 };
        die_bahn_mut(&mut s).beginnen(an, 0, w);
        let f = die_bahn(&s).uebung.as_ref().map(|u| u.folge.clone()).unwrap_or_default();
        c.check(f.len() == klasse(w).folge().len() && f.iter().all(|&k| die_bahn(&s).ziele[k].bahn.is_none_or(|b| b == an)), || format!("{}: die Folge {f:?}", w.name));
        if klasse(w) == Klasse::Gewehr {
            folgen.push(f);
        }
        die_bahn_mut(&mut s).abbrechen();
    }
    c.check(folgen.windows(2).any(|w| w[0] != w[1]), || String::from("die Scheiben kommen immer in derselben Folge"));
    Ok(())
}

/// a shot by hand through the range's own book-keeping, without the game's ballistics
fn loecher(s: &mut Spiel, a: Vec3, b: Vec3) {
    let takt = s.takt;
    let k = s.karte.as_mut().expect("Munster");
    let v = (b - a).normalize_or_zero() * 600.0;
    let mut x = Geschoss { nr: 1 << 30, waffe: PATRONE_556, von: ZU_FUSS, ort: a, v, weit: 0.0, durchschlag: 0.0, prall: 0, ziel: None, koeder: None, leucht: false };
    for _ in 0..80 {
        x.ort = x.ort + v * DT;
        k.schiessbahn.verfolgen(&[x], &[], takt);
    }
    k.schiessbahn.verfolgen(&[], &[], takt);
}

/// where a round comes down: its fall in small steps over the land -> the place, whether it came down at all (the edge of the world else)
fn landet(g: &Gelaende, mut p: Vec3, mut v: Vec3, faellt: f64) -> Vec3 {
    let h = 0.004;
    for _ in 0..40_000 {
        p = p + v * h - Vec3::new(0.0, 0.5 * faellt * h * h, 0.0);
        v.y -= faellt * h;
        if p.y < g.hoehe(p.x, p.z) || p.x.abs() > 1270.0 || p.z.abs() > 1270.0 {
            break;
        }
    }
    p
}

/// behind the butt, west of the barracks: only wood as far as the map goes
fn im_wald(p: Vec3) -> bool {
    p.z > PLATZ[3] && p.x > -500.0 && p.x < -250.0
}

fn sperre(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // ---- every direction that is allowed, from every lane, at the cone's edge: where does it end?
    let (mut erlaubt, mut verboten, mut raus) = (0u32, 0u32, Vec::new());
    let mut zufall = Pcg32::derive(0x7363_6869, 1);
    for (v0, faellt, kegel) in [(900.0, 9.81, 0.001), (350.0, 9.81, 0.022), (400.0, 9.81, 0.042), (76.0, 9.81, 0.02), (165.0, 2.5, 0.02)] {
        let rund = v0 < 200.0;
        for k in 0..=BAHNEN {
            if rund != (k == WERFER) {
                continue;
            }
            for _ in 0..2600 {
                let ort = Vec3::new(bahn::mitte(k) + (zufall.f64() - 0.5) * if rund { 15.0 } else { 4.0 }, LAGER_Y + 0.45 + 1.3 * zufall.f64(), LINIE - 3.3 + 4.6 * zufall.f64());
                let (gier, nick) = (zufall.f64() * core::f64::consts::TAU, (zufall.f64() - 0.35) * 0.9);
                let (sg, cg) = sincos(gier);
                let (sn, cn) = sincos(nick);
                let d = Vec3::new(sg * cn, sn, cg * cn);
                if bahn::richtung(k, ort, d * v0, faellt, kegel).is_err() {
                    verboten += 1;
                    continue;
                }
                erlaubt += 1;
                // (scattered to the edge of its cone, four ways)
                let quer = d.cross(Vec3::Y).normalize_or_zero();
                let auf = quer.cross(d);
                for (a, b) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    let e = (d + quer * (a * kegel) + auf * (b * kegel)).normalize_or_zero();
                    let p = landet(g, ort, e * v0, faellt);
                    // (a bullet a little over the butt comes down in the wood behind it, as far as the map goes; never beside the range)
                    let gut = bahn::drin(p.x, p.z) || !rund && im_wald(p);
                    if !gut && raus.len() < 5 {
                        raus.push(format!("v0 {v0} Bahn {k} von ({:.1}, {:.1}) Gier {gier:.2} Nick {nick:.2}: ({:.0}, {:.0})", ort.x, ort.z, p.x, p.z));
                    }
                }
            }
        }
    }
    c.check(raus.is_empty(), || format!("Schüsse verlassen die Bahn: {raus:?}"));
    c.check(erlaubt > 700 && verboten > 5 * erlaubt, || format!("{erlaubt} erlaubt, {verboten} verboten"));
    // ---- but every weapon may shoot at every target its exercise has, standing anywhere at any lane, the sight at the eye
    let mut s = spiel(g, "g95", "p8", 0)?;
    for w in sch(&s).waffen.iter().filter(|w| w.aufschalten == 0.0) {
        let an = if klasse(w) == Klasse::Werfer { WERFER..WERFER + 1 } else { 0..BAHNEN };
        let (faellt, kegel) = (if w.v0 > 100.0 && klasse(w) == Klasse::Werfer { 2.5 } else { 9.81 }, w.streuung + w.schrot_streuung + 0.0008);
        let mut zu = Vec::new();
        for k in an {
            for dx in [-1.7, 0.0, 1.7] {
                let auge = Vec3::new(bahn::mitte(k) + dx, LAGER_Y + 1.7, LINIE - 0.8);
                for z in bahn::ziele(g).iter().filter(|z| (z.bahn == Some(k) || z.bahn.is_none() && k != WERFER) && klasse(w).folge().contains(&z.weit)) {
                    // (a runner at both ends of its way; the barrel lifted by what the round falls)
                    for x in z.fahrt.map_or([z.ort.x; 2], |f| [f[0], f[1]]) {
                        let d = mitte(z) + Vec3::new(x - z.ort.x, 0.0, 0.0) - auge;
                        let hebt = 0.5 * faellt * d.length() / (w.v0 * w.v0);
                        if let Err(e) = bahn::richtung(k, auge, (d + Vec3::new(0.0, hebt * d.length(), 0.0)).normalize_or_zero() * w.v0, faellt, kegel) {
                            zu.push((k, z.weit, x, e));
                        }
                    }
                }
            }
        }
        c.check(zu.is_empty(), || format!("{}: {} eigene Scheiben sind gesperrt: {:?}", w.name, zu.len(), &zu[..zu.len().min(3)]));
    }
    // ---- in the game: turned to the yard, the airfield, the clearing lane, into the air nothing leaves the barrel; beside the stand neither
    let auge = s.auge();
    for (was, p, wort) in [
        ("Hof", Vec3::new(0.0, 13.5, 790.0), bahn::NUR_NACH_VORN),
        ("Kaserne", Vec3::new(0.0, 14.0, 990.0), bahn::ZU_WEIT_SEITLICH),
        ("Flugplatz", Vec3::new(-985.0, 14.0, 700.0), bahn::NUR_NACH_VORN),
        ("Räumbahn", Vec3::new(-550.0, 6.0, 660.0), bahn::NUR_NACH_VORN),
        ("Himmel", auge + Vec3::new(0.0, 30.0, 60.0), bahn::ZU_HOCH),
    ] {
        let feuert = schuss(&mut s, |_| p, 5);
        c.check(!feuert && s.meldung.as_ref().is_some_and(|m| m.text == wort), || format!("Schuss zum Ziel {was}: gefeuert {feuert}, {:?}", s.meldung.as_ref().map(|m| &m.text)));
    }
    for (x, z) in [(-296.0, 735.0), (-320.0, 800.0), (-360.0, 742.0), (-430.0 + 3.0, 900.0)] {
        s.figur = CharacterState::new(g.ort(x, z) + Vec3::new(0.0, 0.05, 0.0));
        s.kamera_setzen();
        lauf(&mut s, 5, &Eingabe::default());
        let feuert = schuss(&mut s, |s| s.auge() + Vec3::new(0.0, 0.0, 100.0), 5);
        c.check(!feuert && s.meldung.as_ref().is_some_and(|m| m.text == bahn::NUR_AM_STAND), || format!("neben dem Stand bei ({x}, {z}): gefeuert {feuert}"));
    }
    // ---- a long burst from the hip along the edge of what is allowed: every bullet ends on the range or in the wood behind the butt
    let mut s = spiel(g, "mg5", "", 0)?;
    let vorher = s.gefecht.as_ref().map_or(0, |g| g.vorfaelle.last().map_or(0, |v| v.nr));
    let (mut nr, mut schlecht, mut enden) = (vorher, Vec::new(), 0);
    for t in 0..14 * 60 {
        s.kamera.yaw = core::f64::consts::PI + 0.9 * sincos(t as f64 * 0.013).0;
        s.kamera.pitch = 0.05 + 0.09 * sincos(t as f64 * 0.031).0;
        s.tick(&Eingabe { feuer: t % 2 == 0, halten: true, ..Eingabe::default() });
        for v in s.gefecht.as_ref().map_or(&[][..], |g| &g.vorfaelle[..]).iter().filter(|v| v.nr > nr && v.was == Was::Einschlag) {
            enden += 1;
            if !(bahn::drin(v.ort.x, v.ort.z) || im_wald(v.ort)) {
                schlecht.push((v.ort.x as i32, v.ort.z as i32));
            }
        }
        nr = s.gefecht.as_ref().and_then(|g| g.vorfaelle.last()).map_or(nr, |v| v.nr);
    }
    c.check(schlecht.is_empty() && sch(&s).schuesse > 40 && enden + 5 >= sch(&s).schuesse, || format!("Dauerfeuer aus der Hüfte: {} Schüsse, {enden} Einschläge, daneben {schlecht:?}", sch(&s).schuesse));
    // ---- away from the range nothing of it: the same weapon fires on range 7
    crate::t_handwaffen::stellen(&mut s, g, -640.0);
    in_der_hand(&mut s, 0);
    let n = sch(&s).schuesse;
    lauf(&mut s, 20, &Eingabe { feuer: true, halten: true, ..Eingabe::default() });
    c.check(sch(&s).schuesse > n, || String::from("auf Schießbahn 7 feuert das MG5 nicht mehr"));
    Ok(())
}

fn werfer(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let tafel = |s: &Spiel, weit: f64| die_bahn(s).ziele.iter().position(|z| z.bahn == Some(WERFER) && z.weit == weit).unwrap_or(0);
    // ---- the grenade launcher with its leaf sight at 100 m, the rocket at 150 m
    let mut s = spiel(g, "hk69a1", "panzerfaust_3", WERFER)?;
    let k = tafel(&s, 100.0);
    let p = mitte(&die_bahn(&s).ziele[k]);
    // (the wheel at the eye: the leaf sight to 100 m)
    for _ in 0..12 {
        s.tick(&Eingabe { mg: true, ..Eingabe::default() });
    }
    let marke = |s: &Spiel| sch(s).entfernung as i32;
    for _ in 0..8 {
        if marke(&s) != 100 {
            let auf = if marke(&s) < 100 { 1.0 } else { -1.0 };
            s.tick(&Eingabe { mg: true, zoom: auf, ..Eingabe::default() });
        }
    }
    c.check(marke(&s) == 100, || format!("das Klappvisier steht auf {}", marke(&s)));
    c.check(schuss(&mut s, |_| p, 60), || format!("die HK69 feuert auf der Werferbahn nicht: {:?}", s.meldung.as_ref().map(|m| &m.text)));
    lauf(&mut s, 150, &Eingabe::default());
    c.check(die_bahn(&s).ziele[k].klappt > 0.5 || die_bahn(&s).zaehler[WERFER].treffer > 0, || format!("HK69 auf 100 m: {:?}", die_bahn(&s).zaehler[WERFER]));
    in_der_hand(&mut s, 1);
    let k = tafel(&s, 150.0);
    let n = die_bahn(&s).zaehler[WERFER].treffer;
    // (a rocket falls on its way: so much higher)
    let p = mitte(&die_bahn(&s).ziele[k]);
    let v0 = sch(&s).waffe().map_or(160.0, |w| w.v0);
    let t = 150.0 / v0;
    c.check(schuss(&mut s, |_| p + Vec3::new(0.0, 0.5 * 2.5 * t * t, 0.0), 60), || format!("die Panzerfaust feuert nicht: {:?}", s.meldung.as_ref().map(|m| &m.text)));
    lauf(&mut s, 120, &Eingabe::default());
    c.check(die_bahn(&s).zaehler[WERFER].treffer > n, || format!("Panzerfaust auf 150 m: {:?}", die_bahn(&s).zaehler[WERFER]));
    // ---- hand grenades at the board at 30 m, thrown lower and higher: it falls if one bursts beside it, else it does not
    let k = tafel(&s, 30.0);
    let z = die_bahn(&s).ziele[k].clone();
    let mut gefallen = 0;
    for nick in [0.0, 0.08, 0.16, 0.24] {
        s.munition_auffuellen();
        lauf(&mut s, 240, &Eingabe::default());
        hin(&mut s, z.ort.x, LINIE + 0.3);
        s.kamera.pitch = nick;
        let n = die_bahn(&s).zaehler[WERFER].treffer;
        let nr = s.gefecht.as_ref().and_then(|g| g.vorfaelle.last()).map_or(0, |v| v.nr);
        s.tick(&Eingabe { waffe: Some(3), ..Eingabe::default() });
        let (mut klappt, mut platzt) = (false, None);
        for _ in 0..6 * 60 {
            s.tick(&Eingabe::default());
            klappt |= die_bahn(&s).ziele[k].klappt > 0.5;
            platzt = platzt.or_else(|| s.gefecht.as_ref()?.vorfaelle.iter().find(|v| v.nr > nr && v.was == Was::Sprengung).map(|v| (v.ort - mitte(&z)).length()));
        }
        let Some(d) = platzt else {
            c.check(false, || format!("Handgranate mit Nick {nick}: sie platzt nicht, übrig {:?}, {:?}", sch(&s).granaten, s.meldung.as_ref().map(|m| &m.text)));
            continue;
        };
        c.note(&format!("Handgranate mit Nick {nick}: {d:.1} m neben der Tafel"));
        c.check(klappt == (die_bahn(&s).zaehler[WERFER].treffer > n) && if d < 3.0 { klappt } else { d < 4.0 || !klappt }, || format!("Handgranate mit Nick {nick}, {d:.1} m neben der Tafel: gefallen {klappt}"));
        gefallen += u32::from(klappt);
    }
    c.check(gefallen > 0, || String::from("keine Handgranate wirft die Tafel auf 30 m um"));
    // (wherever one may be thrown from there, it comes down in the lane)
    let mut raus = Vec::new();
    for i in 0..72 {
        for n in 0..16 {
            let ((sg, cg), (sn, cn)) = (sincos(i as f64 * core::f64::consts::TAU / 72.0), sincos(-0.45 + 0.1 * n as f64));
            let d = Vec3::new(sg * cn, sn, cg * cn);
            for x in [bahn::WERFER_X - 7.7, bahn::WERFER_X + 7.7] {
                if bahn::wurfrichtung(d) {
                    let p = landet(g, Vec3::new(x, LAGER_Y + 1.7, LINIE), (d + Vec3::Y * wurf::HOCH).normalize_or_zero() * wurf::TEMPO, 9.81);
                    if p.x > bahn::KRONEN[1] - 1.0 || p.x < bahn::KRONEN[2] + 1.0 || p.z < LINIE || p.z > FANG[0] {
                        raus.push((x as i32, p.x as i32, p.z as i32));
                    }
                }
            }
        }
    }
    c.check(raus.is_empty() && bahn::wurfrichtung(Vec3::new(0.3, 0.2, 0.9)), || format!("Handgranaten verlassen die Werferbahn: {raus:?}"));
    // ---- each to its own lane: a refused grenade stays with him
    let da = sch(&s).granaten;
    hin(&mut s, bahn::mitte(7), LINIE - 0.8);
    s.tick(&Eingabe { waffe: Some(3), ..Eingabe::default() });
    lauf(&mut s, 60, &Eingabe::default());
    c.check(sch(&s).granaten == da && s.gefecht.as_ref().is_some_and(|g| g.wuerfe.iter().all(|w| w.is_none())), || format!("eine Handgranate auf Bahn 8: {:?} statt {da:?}", sch(&s).granaten));
    c.check(s.meldung.as_ref().is_some_and(|m| m.text == bahn::WERFER_NEBENAN), || String::from("Handgranate auf Bahn 8: kein Hinweis"));
    let p = Vec3::new(bahn::mitte(7), 13.0, LINIE + 100.0);
    s.munition_auffuellen();
    in_der_hand(&mut s, 0);
    c.check(!schuss(&mut s, |_| p, 5), || String::from("die HK69 feuert auf Bahn 8"));
    let mut s = spiel(g, "g95", "", WERFER)?;
    let p = Vec3::new(bahn::mitte(WERFER), 13.0, LINIE + 100.0);
    c.check(!schuss(&mut s, |_| p, 5) && s.meldung.as_ref().is_some_and(|m| m.text == bahn::NUR_WERFER), || String::from("das G95 feuert auf der Werferbahn"));
    // ---- its boards lie apart enough that a shot at one is none at another
    for (i, a) in WERFERZIELE.iter().enumerate() {
        for b in &WERFERZIELE[i + 1..] {
            c.check((a.0 - b.0).abs() > 2.2 || (a.1 - b.1).abs() > 25.0, || format!("Tafeln {a:?} und {b:?} liegen zu nah"));
        }
    }
    Ok(())
}

fn munition(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "g95", "m870", 1)?;
    let voll = sch(&s).faecher;
    let p = Vec3::new(bahn::mitte(1), 13.0, LINIE + 90.0);
    // (nine shots, a new magazine, three more: both the weapon and the pouches have less; one hand grenade goes to waste)
    for k in 0..12 {
        if k == 9 {
            s.tick(&Eingabe { nachladen: true, ..Eingabe::default() });
            lauf(&mut s, 6 * 60, &Eingabe::default());
        }
        schuss(&mut s, |_| p, 8);
    }
    if let Some(x) = s.schuetze.as_mut() {
        x.granaten[0] -= 1;
    }
    let (nun, alle) = (sch(&s).faecher[0], voll[0]);
    c.check(nun.zip(alle).is_some_and(|(n, a)| n.magazin < a.magazin && n.vorrat < a.vorrat), || format!("verschossen und nachgeladen: {nun:?}, vorher {alle:?}"));
    // ---- by hand: to the table, the eye on it, E
    let [x, z] = bahn::MUNITION[0];
    hin(&mut s, x, z + 1.3);
    (s.kamera.yaw, s.kamera.pitch) = s.ziel_auf(Vec3::new(x, LAGER_Y + 0.95, z));
    s.gier = s.kamera.yaw;
    lauf(&mut s, 3, &Eingabe::default());
    c.check(s.hinweis.as_ref().is_some_and(|h| h.text == "Munition auffüllen"), || format!("am Tisch steht {:?}", s.hinweis.as_ref().map(|h| &h.text)));
    s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
    let nun = sch(&s).faecher;
    c.check((0..2).all(|k| nun[k].map(|f| (f.magazin, f.lauf, f.vorrat)) == voll[k].map(|f| (f.magazin, f.lauf, f.vorrat))) && sch(&s).granaten == wurf::WUERFE.map(|w| w.vorrat), || format!("aufgefüllt: {nun:?}, Granaten {:?}", sch(&s).granaten));
    // ---- the screen and the button of a lane, from where one stands to shoot
    for (an, was, ziel) in [(1, "Übung beginnen oder abbrechen", bahn::schirm(1)), (WERFER, "Übung beginnen oder abbrechen", bahn::schirm(WERFER))] {
        hin(&mut s, bahn::mitte(an), LINIE - 0.8);
        (s.kamera.yaw, s.kamera.pitch) = s.ziel_auf(ziel);
        s.gier = s.kamera.yaw;
        lauf(&mut s, 3, &Eingabe::default());
        c.check(s.hinweis.as_ref().is_some_and(|h| h.text == was), || format!("Bahn {an}: am Bildschirm steht {:?}", s.hinweis.as_ref().map(|h| &h.text)));
    }
    // ---- what the player reads: at a lane its number and count, away from it nothing
    hin(&mut s, bahn::mitte(1), LINIE - 0.8);
    let z = crate::schiessbahn_hud::zeilen(&s, die_bahn(&s));
    c.check(z.len() == 2 && z[0].contains('2') && z[1].starts_with("12 "), || format!("auf Bahn 2 steht {z:?}"));
    hin(&mut s, bahn::mitte(1), LINIE - 14.0);
    c.check(crate::schiessbahn_hud::zeilen(&s, die_bahn(&s)).is_empty(), || String::from("abseits der Bahn steht noch etwas"));
    // ---- the place on the home screen: before the stand, looking down the range
    let w = crate::militaer::Wahl { standort: crate::militaer::Standort::Schiessbahn, ..crate::militaer::Wahl::default() };
    c.check(crate::militaer::Wahl::lesen(&w.schreiben()) == w, || String::from("der Standort überlebt die Datei nicht"));
    crate::militaer::aufstellen(&mut s, &w);
    lauf(&mut s, 5, &Eingabe::default());
    let p = s.figur.position;
    let vorn = game::camera::basis(s.kamera.yaw, s.kamera.pitch).0;
    c.check(bahn::drin(p.x, p.z) && p.z < LINIE && vorn.z > 0.9 && s.modus == Modus::ZuFuss, || format!("der Standort: ({:.1}, {:.1}), Blick {vorn:?}", p.x, p.z));
    // ---- many holes: the oldest go, no more than it keeps
    let b = die_bahn_mut(&mut s);
    b.ziele[0].loecher = (0..bahn::LOECHER).map(|k| Loch { u: k as f32 * 0.001, v: 1.3, ringe: 5 }).collect();
    let o = b.ziele[0].ort;
    loecher(&mut s, o + Vec3::new(0.0, 1.35, -25.0), o + Vec3::new(0.0, 1.35, 0.0));
    let l = &die_bahn(&s).ziele[0].loecher;
    c.check(l.len() == bahn::LOECHER && l[0].u == 0.001 && l[l.len() - 1].ringe == 10, || format!("{} Löcher, das älteste {:?}", l.len(), l[0]));
    Ok(())
}

fn stadt(c: &mut Ctx) -> Result<(), String> {
    let s = Spiel::neu(Arc::new(game2_core::orte::Orte::eingebaut()?), Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), &[]);
    c.check(s.karte.is_none() && s.schuetze.is_none(), || String::from("die Schießbahn in der Stadt"));
    Ok(())
}
