// t_werfer -- (Munster, military wave 2) game2 --test werfer: the player's launchers fire (game2_core werfer.rs, schuetze.rs, gefecht.rs)
//
//   bogen        the HK69A1's grenade for two settings of its leaf sight (the wheel at the eye): its high, slow arc and where it comes down;
//                its burst digs the small crater and fells no tree
//   scharf       nearer than its arming distance it lands without a burst
//   panzerfaust  a Leopard 2 at 100 m: through its side, not through its front (beschuss.rs), the hit report, the crews awake
//   rueckstrahl  the back blast behind the tube; lying the tube does not fire (a hint), kneeling it does
//   stinger      no launch without a lock; a lock on a flying helicopter in its time; none on a tank; a hit on the helicopter; a jet's
//                flares lure it away
//   laden        R: each launcher's next round in its time, the barrel, the tube, the battery move
//   wuerfe       (wurf.rs) the keys 4 and 5: a hand grenade's way, its burst after its fuse, off a tank's side, the smoke grenade's clouds
//   stadt        nothing of it in the town
//
// The target that flies is Spiel::zielflug (the scripts' `cmd 26`): an aircraft on a line across the range and back.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Gruppe};
use game2_core::beschuss::{Ausgang, Ziel};
use game2_core::gefecht::{Geschoss, Vorfall, Was, ZU_FUSS};
use game2_core::munster::{Gelaende, BAHN_Z};
use game2_core::schuetze::WEG;
use game2_core::spiel::{Eingabe, Spiel, DT};
use game2_core::waffen::{GRANATE_40, PANZERFAUST_3, STINGER};
use physics::Vec3;

use crate::t_handwaffen::{in_der_hand, sch, spiel};
use crate::t_panzer::lauf;
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        bogen(c, &g)?;
        scharf(c, &g)?;
        panzerfaust(c, &g)?;
        rueckstrahl(c, &g)?;
        stinger(c, &g)?;
        laden(c, &g)?;
        wuerfe(c, &g)?;
        stadt(c)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

/// nothing pressed; the weapon at the eye
fn leer() -> Eingabe {
    Eingabe::default()
}

fn zielt() -> Eingabe {
    Eingabe { mg: true, ..Eingabe::default() }
}

/// the view on a point
fn ziel(s: &mut Spiel, p: Vec3) {
    (s.kamera.yaw, s.kamera.pitch) = s.ziel_auf(p);
}

/// at the eye, on a point, for so many ticks (with `e` besides)
fn zielend(s: &mut Spiel, n: u32, p: impl Fn(&Spiel) -> Vec3, e: Eingabe) {
    for _ in 0..n {
        let q = p(s);
        ziel(s, q);
        s.tick(&Eingabe { mg: true, ..e });
    }
}

/// the trigger at the eye, on a point
fn abdruecken(s: &mut Spiel, p: Vec3) {
    ziel(s, p);
    s.tick(&Eingabe { mg: true, feuer: true, halten: true, ..Eingabe::default() });
}

/// the newest round of the player's in the air
fn rund(s: &Spiel) -> Option<Geschoss> {
    s.gefecht.as_ref()?.geschosse.iter().filter(|g| g.von == ZU_FUSS).max_by_key(|g| g.nr).copied()
}

/// the number of the last thing that happened
fn zuletzt(s: &Spiel) -> u32 {
    s.gefecht.as_ref().and_then(|g| g.vorfaelle.last()).map_or(0, |v| v.nr)
}

/// what happened since a number
fn seit(s: &Spiel, nr: u32) -> Vec<Vorfall> {
    s.gefecht.as_ref().map_or(Vec::new(), |g| g.vorfaelle.iter().filter(|v| v.nr > nr).copied().collect())
}

/// the round flies until it is gone (at most `sek` s): the highest it was over its start, how long it flew
fn fliegt(s: &mut Spiel, sek: f64) -> (f64, f64) {
    let Some(r) = rund(s) else { return (0.0, 0.0) };
    let (mut hoch, mut t) = (0.0f64, 0.0);
    while t < sek {
        s.tick(&leer());
        t += DT;
        match s.gefecht.as_ref().and_then(|g| g.geschosse.iter().find(|x| x.nr == r.nr)) {
            Some(x) => hoch = hoch.max(x.ort.y - r.ort.y),
            None => break,
        }
    }
    (hoch, t)
}

/// the whole weapon file of a slot in the hands
fn waffe(s: &Spiel) -> Result<game2_core::handwaffen::Handwaffe, String> {
    sch(s).waffe().cloned().ok_or_else(|| String::from("keine Waffe in der Hand"))
}

fn bogen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "hk69a1", "")?;
    in_der_hand(&mut s, 0);
    lauf(&mut s, 40, &zielt());
    // ---- the wheel at the eye moves the leaf sight's slider from mark to mark, and not beyond the first and the last
    c.check(sch(&s).entfernung == 100.0, || format!("das Klappvisier steht zuerst auf {} m", sch(&s).entfernung));
    for _ in 0..3 {
        s.tick(&Eingabe { zoom: 1.0, ..zielt() });
    }
    let drei = sch(&s).entfernung;
    for _ in 0..9 {
        s.tick(&Eingabe { zoom: 1.0, ..zielt() });
    }
    let oben = sch(&s).entfernung;
    for _ in 0..9 {
        s.tick(&Eingabe { zoom: -1.0, ..zielt() });
    }
    c.check(drei == 250.0 && oben == 350.0 && sch(&s).entfernung == 50.0, || format!("das Mausrad am Klappvisier: {drei}, ganz hinauf {oben}, ganz hinab {} m", sch(&s).entfernung));
    // ---- two settings: the grenade comes down where the eye looked at the ground that far down the range
    let k0 = s.karte.as_ref().map_or(0, |k| k.gefallen.len());
    // (the highest over the muzzle: the line from the eye goes down to the ground, the arc rises above it by the leaf sight's lift)
    for (weit, hoch, zeit) in [(100.0, [0.7, 2.5], [1.1, 1.6]), (250.0, [10.0, 17.0], [3.0, 3.8])] {
        while sch(&s).entfernung < weit {
            s.tick(&Eingabe { zoom: 1.0, ..zielt() });
        }
        let f = s.figur.position;
        let p = g.ort(f.x, f.z - weit);
        zielend(&mut s, 30, |_| p, leer());
        let vorher = zuletzt(&s);
        abdruecken(&mut s, p);
        let (h, t) = fliegt(&mut s, 8.0);
        let knall = seit(&s, vorher).into_iter().find(|v| v.was == Was::Sprengung && v.zu_fuss);
        let Some(v) = knall else {
            c.check(false, || format!("die Granate auf {weit} m platzt nicht"));
            continue;
        };
        let weg = Vec3::new(v.ort.x - f.x, 0.0, v.ort.z - f.z).length();
        c.note(&format!("Granate auf {weit} m: kommt {weg:.1} m weit herunter, {:.1} m neben dem Punkt, {h:.1} m hoch, {t:.2} s", Vec3::new(v.ort.x - p.x, 0.0, v.ort.z - p.z).length()));
        c.check((weg - weit).abs() < 0.04 * weit + 3.0, || format!("die Granate auf {weit} m kommt {weg:.1} m weit herunter"));
        c.check(h > hoch[0] && h < hoch[1] && t > zeit[0] && t < zeit[1], || format!("der Bogen auf {weit} m: {h:.1} m hoch, {t:.2} s"));
        // (the small crater where it burst: the black place, the ground lower than the land was)
        let k = s.karte.as_ref().ok_or("keine Karte")?;
        let tief = k.gelaende.hoehe(v.ort.x, v.ort.z) - k.hoehe(v.ort.x, v.ort.z);
        c.check(k.braende.last().is_some_and(|b| b.nr == v.nr) && tief > 0.08 && tief < 0.3, || format!("der Krater der Granate auf {weit} m: {tief:.3} m tief, ein schwarzer Fleck: {}", k.braende.last().is_some_and(|b| b.nr == v.nr)));
        s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
        lauf(&mut s, 60 * 4, &zielt());
    }
    c.check(s.karte.as_ref().map_or(0, |k| k.gefallen.len()) == k0, || String::from("eine Granate fällt Bäume"));
    Ok(())
}

fn scharf(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "hk69a1", "")?;
    in_der_hand(&mut s, 0);
    lauf(&mut s, 40, &zielt());
    for _ in 0..3 {
        s.tick(&Eingabe { zoom: -1.0, ..zielt() });
    }
    // (on the ground 11 m ahead: it flies some 15 m, less than the 20 m it needs to arm)
    let f = s.figur.position;
    let p = g.ort(f.x, f.z - 11.0);
    zielend(&mut s, 30, |_| p, leer());
    let vorher = zuletzt(&s);
    let braende = s.karte.as_ref().map_or(0, |k| k.braende.len());
    abdruecken(&mut s, p);
    fliegt(&mut s, 3.0);
    lauf(&mut s, 30, &leer());
    let was: Vec<Was> = seit(&s, vorher).iter().map(|v| v.was).collect();
    let ein = seit(&s, vorher).into_iter().find(|v| v.was == Was::Einschlag).map(|v| Vec3::new(v.ort.x - f.x, 0.0, v.ort.z - f.z).length());
    c.check(!was.contains(&Was::Sprengung) && ein.is_some_and(|w| w < GRANATE_40.scharf) && s.karte.as_ref().map_or(0, |k| k.braende.len()) == braende, || format!("nah vor der Mündung: {was:?}, aufgeschlagen {ein:?} m weit"));
    Ok(())
}

/// a Leopard 2 100 m down the range, its side or its front to the player (who kneels), the Panzerfaust at the eye on a point of it -> the game
/// after the shot
fn leopard_beschiessen(g: &Arc<Gelaende>, gier: f64, punkt: fn(&Ziel) -> Vec3) -> Result<Spiel, String> {
    let mut s = spiel(g, "panzerfaust_3", "")?;
    let f = s.figur.position;
    // (a Wolf far off first: the vehicle the player was in last is the first one, and a hit on that one he reads of anyway)
    let weit = g.ort(f.x + 300.0, f.z + 200.0);
    s.panzer_dazu(Art::Jeep, (weit, 0.0), (weit, 0.0));
    let o = g.ort(f.x, f.z - 100.0);
    s.panzer_dazu(Art::Leopard, (o, gier), (o, gier));
    in_der_hand(&mut s, 0);
    lauf(&mut s, 60, &Eingabe { ducken: true, ..Eingabe::default() });
    // (held over by the reticle's mark for 100 m)
    let hebung = game2_core::werfer::hebung(&PANZERFAUST_3, PANZERFAUST_3.v0, 100.0).unwrap_or(0.0);
    let mitte = |s: &Spiel| s.gefecht.as_ref().map_or(Vec3::ZERO, |g| punkt(&g.panzer[1].als_ziel(&s.sim))) + Vec3::new(0.0, 100.0 * hebung, 0.0);
    zielend(&mut s, 40, mitte, Eingabe { ducken: true, ..Eingabe::default() });
    let p = mitte(&s);
    ziel(&mut s, p);
    s.tick(&Eingabe { mg: true, feuer: true, halten: true, ducken: true, ..Eingabe::default() });
    fliegt(&mut s, 3.0);
    Ok(s)
}

/// the sides of the hull and the turret go through; the turret's front beside the gun (its wedges) stops it.  Only noted: the gun's mantlet
/// (420 mm) goes through, and the nose of the hull (480 mm at 45 degrees: 679 mm against its 700 and the dice of beschuss.rs, 0.93 to 1.07)
/// three shots in four
fn panzerfaust(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let (seite, front) = (core::f64::consts::FRAC_PI_2, core::f64::consts::PI);
    let wanne: fn(&Ziel) -> Vec3 = |z| z.wanne_mitte();
    let turm: fn(&Ziel) -> Vec3 = |z| z.turm_mitte();
    let keil: fn(&Ziel) -> Vec3 = |z| z.iso(Gruppe::Turm).transform_point(z.bau.turm_mitte + Vec3::new(0.9, 0.05, 0.0));
    for (wo, gier, punkt, soll) in [
        ("die Wannenseite", seite, wanne, Some(true)),
        ("die Turmseite", seite, turm, Some(true)),
        ("die Turmfront neben der Kanone", front, keil, Some(false)),
        ("die Blende", front, turm, None),
        ("die Bugnase", front, wanne, None),
    ] {
        let s = leopard_beschiessen(g, gier, punkt)?;
        let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
        let durch = gf.vorfaelle.iter().any(|v| v.was == Was::Durchschlag && v.panzer == Some(1));
        let m = gf.meldung.as_ref();
        c.note(&format!("Panzerfaust auf {wo} des Leopard 2 in 100 m: {:?}, {} ({:.0} mm wirksam, {:.0}°)", m.map(|m| m.ausgang), m.map_or(String::new(), |m| m.platte.clone()), m.map_or(0.0, |m| m.wirksam), m.map_or(0.0, |m| m.winkel)));
        c.check(soll.is_none_or(|x| durch == x) && m.is_some_and(|m| !m.auf_mich && m.zu_fuss && m.art == Art::Leopard && soll.is_none_or(|x| (m.ausgang == Ausgang::Durchschlagen) == x)), || format!("auf {wo}: durch {durch}, gemeldet {:?}", m.map(|m| m.ausgang)));
        c.check(gf.an, || format!("der Treffer auf {wo} weckt die Besatzungen nicht"));
        c.check(sch(&s).schuesse == 1 && sch(&s).fach().is_some_and(|f| f.magazin == 0), || format!("auf {wo}: {} Schuss", sch(&s).schuesse));
    }
    Ok(())
}

fn rueckstrahl(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "panzerfaust_3", "")?;
    in_der_hand(&mut s, 0);
    let f = s.figur.position;
    let p = g.ort(f.x, f.z - 200.0) + Vec3::new(0.0, 1.0, 0.0);
    // ---- lying: the tube does not fire, a hint says why
    s.tick(&Eingabe { hinlegen: true, ..Eingabe::default() });
    lauf(&mut s, 120, &leer());
    zielend(&mut s, 40, |_| p, leer());
    abdruecken(&mut s, p);
    lauf(&mut s, 5, &zielt());
    let hinweis = s.meldung.as_ref().map_or(String::new(), |m| m.text.clone());
    c.check(sch(&s).schuesse == 0 && rund(&s).is_none() && hinweis.starts_with("Liegend geht das nicht"), || format!("liegend: {} Schuss, Hinweis {hinweis:?}", sch(&s).schuesse));
    // ---- kneeling it fires; the blast leaves the tube's end behind the shoulder, backwards
    s.tick(&Eingabe { hinlegen: true, ..Eingabe::default() });
    lauf(&mut s, 120, &leer());
    zielend(&mut s, 40, |_| p, Eingabe { ducken: true, ..Eingabe::default() });
    let (auge, vorn) = (s.auge(), (p - s.auge()).normalize_or_zero());
    ziel(&mut s, p);
    s.tick(&Eingabe { mg: true, feuer: true, halten: true, ducken: true, ..Eingabe::default() });
    let r = sch(&s).rueckstrahl;
    let hinten = r.map_or(0.0, |r| (r.1 - auge).dot(vorn));
    // (the tube's end behind the eye at its sight, by the weapon's own points)
    let w = waffe(&s)?;
    let soll = w.rueckstrahl.map_or(0.0, |r| r.z) - w.visiere.first().map_or(0.0, |v| v.auge.z);
    c.check(sch(&s).schuesse == 1 && r.is_some_and(|r| r.0 == 1 && r.2.dot(vorn) < -0.99) && soll < -0.2 && (hinten - soll).abs() < 0.1, || format!("kniend: {} Schuss, der Rückstrahl {r:?} ({hinten:.2} m hinter dem Auge)", sch(&s).schuesse));
    c.check(s.haltung.haltung == game2_core::haltung::Haltung::Hocken, || String::from("nicht gekniet"));
    Ok(())
}

/// a helicopter (a Ka-52) that flies across the range 500 m down it, 60 m over the ground, at 30 m/s; the player with the Stinger -> its number
fn mit_hubschrauber(s: &mut Spiel, g: &Arc<Gelaende>) -> Result<usize, String> {
    let o = g.ort(-700.0, BAHN_Z + 60.0);
    s.panzer_dazu(Art::Ka52, (o, 0.0), (o, 0.0));
    s.zielflug(Art::Ka52, 500.0, 60.0, 450.0, 30.0, false).ok_or_else(|| String::from("kein Zielflug"))
}

fn mitte(s: &Spiel, i: usize) -> Vec3 {
    s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[i].als_ziel(&s.sim).wanne_mitte())
}

fn stinger(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "fim_92_stinger", "")?;
    in_der_hand(&mut s, 0);
    let w = waffe(&s)?;
    // ---- into the empty sky: no lock, the trigger launches nothing, a hint
    let f = s.figur.position;
    let himmel = f + Vec3::new(0.0, 300.0, -800.0);
    zielend(&mut s, 60 * 3, |_| himmel, leer());
    abdruecken(&mut s, himmel);
    let hinweis = s.meldung.as_ref().map_or(String::new(), |m| m.text.clone());
    c.check(sch(&s).fang.is_none() && sch(&s).schuesse == 0 && rund(&s).is_none() && hinweis.starts_with("Kein Ziel aufgeschaltet"), || format!("ohne Ziel: {:?}, {} Schuss, Hinweis {hinweis:?}", sch(&s).fang, sch(&s).schuesse));
    // ---- a tank gives no heat to lock on to
    let o = g.ort(f.x + 30.0, f.z - 300.0);
    s.panzer_dazu(Art::Leopard, (o, 0.0), (o, 0.0));
    zielend(&mut s, 60 * 4, |s| mitte(s, 0), leer());
    c.check(sch(&s).fang.is_none(), || format!("aufgeschaltet auf einen Panzer: {:?}", sch(&s).fang));
    // ---- the helicopter: once in the middle the seeker holds it, locked after AUFSCHALTEN
    let h = mit_hubschrauber(&mut s, g)?;
    lauf(&mut s, 60, &leer());
    let (mut takte, mut zu) = (0u32, None);
    for _ in 0..60 * 6 {
        let q = mitte(&s, h);
        ziel(&mut s, q);
        s.tick(&zielt());
        match sch(&s).fang {
            Some(f) if f.ziel == h && f.fest(&w) => {
                zu = Some(takte + 1);
                break;
            }
            Some(f) if f.ziel == h => takte += 1,
            _ => takte = 0,
        }
    }
    let flug = s.gefecht.as_ref().and_then(|g| g.panzer[h].flug.as_ref()).map_or((false, 0.0), |f| (f.luft, f.ueber));
    c.check(zu.is_some_and(|t| (t as f64 * DT - w.aufschalten).abs() < 2.5 * DT), || format!("aufgeschaltet nach {:?} s statt {} s (der Hubschrauber fliegt {}, {:.0} m hoch)", zu.map(|t| t as f64 * DT), w.aufschalten, flug.0, flug.1));
    // ---- launched: it goes for the helicopter and bursts beside it
    let vorher = zuletzt(&s);
    let q = mitte(&s, h);
    abdruecken(&mut s, q);
    let r = rund(&s);
    c.check(r.is_some_and(|r| r.waffe.name == STINGER.name && r.ziel == Some(h)), || format!("der Flugkörper: {:?}", r.map(|r| (r.waffe.name, r.ziel))));
    let (mut knall, mut t) = (None, 0.0);
    while knall.is_none() && t < 6.0 {
        s.tick(&leer());
        t += DT;
        knall = seit(&s, vorher).into_iter().find(|v| v.was == Was::Sprengung && v.zu_fuss).map(|v| (v.ort - mitte(&s, h)).length());
    }
    lauf(&mut s, 30, &leer());
    let p = &s.gefecht.as_ref().ok_or("kein Gefecht")?.panzer[h];
    c.note(&format!("Stinger auf die Ka-52: nach {t:.2} s platzt er {:.1} m von ihrer Mitte, ihr bleibt {:.2}, {}", knall.unwrap_or(-1.0), p.schaden.struktur, if p.zerstoert() { "sie stürzt ab" } else { "sie fliegt weiter" }));
    c.check(knall.is_some_and(|k| k < STINGER.naehe + p.bau.halb.x + 1.0) && (p.schaden.struktur < 0.9 || p.zerstoert()) && s.gefecht.as_ref().is_some_and(|g| g.meldung.as_ref().is_some_and(|m| m.art == Art::Ka52)), || format!("kein Treffer: Knall {knall:?}, Struktur {:.2}", p.schaden.struktur));
    // ---- the jet throws its flares when a missile comes; each group of them takes it away by the missile's dice (four in ten, as in the
    // fight): of four missiles with other numbers some follow a flare and leave the jet whole
    let mut gelockt = Vec::new();
    for vorweg in 0..4u32 {
        let (fest, fackeln, koeder, heil) = luftkampf(g, &w, vorweg)?;
        c.check(fest && fackeln > 0 && (!koeder || heil), || format!("Täuschkörper: aufgeschaltet {fest}, {fackeln} Fackeln, gelockt {koeder}, der Jet heil {heil}"));
        gelockt.push(koeder);
    }
    c.note(&format!("Stinger auf den Jet, der Täuschkörper wirft: gelockt {gelockt:?}"));
    c.check(gelockt.iter().any(|k| *k), || format!("kein Täuschkörper lockt einen von vier Flugkörpern: {gelockt:?}"));
    Ok(())
}

/// the jet flies across the range 900 m down it and throws flares when a missile comes; the Stinger locks on to it and fires (`vorweg` shells
/// of nobody before it: the missile's number is another) -> locked, the most flares in the air, the missile followed one, the jet whole
fn luftkampf(g: &Arc<Gelaende>, w: &game2_core::handwaffen::Handwaffe, vorweg: u32) -> Result<(bool, usize, bool, bool), String> {
    let mut s = spiel(g, "fim_92_stinger", "")?;
    in_der_hand(&mut s, 0);
    let o = g.ort(-900.0, BAHN_Z + 80.0);
    s.panzer_dazu(Art::Eurofighter, (o, 0.0), (o, 0.0));
    let j = s.zielflug(Art::Eurofighter, 900.0, 300.0, 1800.0, 150.0, true).ok_or("kein Zielflug des Jets")?;
    if let Some(gf) = s.gefecht.as_mut() {
        for _ in 0..vorweg {
            gf.abfeuern(GRANATE_40, o + Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, -1.0, 0.0), false, None);
        }
    }
    lauf(&mut s, 30, &leer());
    let mut fest = false;
    for _ in 0..60 * 5 {
        let q = mitte(&s, j);
        ziel(&mut s, q);
        s.tick(&zielt());
        if sch(&s).fang.is_some_and(|f| f.ziel == j && f.fest(w)) {
            fest = true;
            break;
        }
    }
    let q = mitte(&s, j);
    abdruecken(&mut s, q);
    let r = rund(&s).filter(|r| r.waffe.name == STINGER.name).ok_or("der Flugkörper auf den Jet fliegt nicht")?;
    let (mut koeder, mut fackeln) = (false, 0usize);
    for _ in 0..60 * 6 {
        s.tick(&leer());
        let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
        fackeln = fackeln.max(gf.fackeln.len());
        match gf.geschosse.iter().find(|x| x.nr == r.nr) {
            Some(x) => koeder |= x.koeder.is_some(),
            None => break,
        }
    }
    let heil = s.gefecht.as_ref().is_some_and(|gf| gf.panzer[j].schaden.struktur == 1.0);
    Ok((fest, fackeln, koeder, heil))
}

/// R with the round fired: the next one in the file's time -> the joints over the reload (each the farthest it went) and its ticks
fn nachladen(s: &mut Spiel) -> (Vec<f64>, u32) {
    s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
    let mut weit = sch(s).gelenke();
    let mut takte = 0;
    while sch(s).laden.is_some() && takte < 60 * 30 {
        for (a, b) in weit.iter_mut().zip(sch(s).gelenke()) {
            *a = a.max(b);
        }
        s.tick(&leer());
        takte += 1;
    }
    (weit, takte)
}

fn laden(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for (datei, teile) in [("hk69a1", &["lauf"][..]), ("panzerfaust_3", &["rohr", "geschoss"][..]), ("fim_92_stinger", &["rohr", "rakete", "batterie"][..]), ("rgw_90", &["rohr", "geschoss"][..]), ("rpg_29", &["rohr", "geschoss"][..]), ("9k338_igla_s", &["rohr", "rakete", "batterie"][..]), ("m320_glm", &["lauf"][..]), ("gp_25", &["geschoss"][..]), ("rpg_7w", &["geschoss"][..]), ("fgm_148_javelin", &["rohr", "rakete", "batterie"][..]), ("nlaw", &["rohr", "geschoss"][..]), ("starstreak_hvm", &["rohr", "rakete", "batterie"][..])] {
        let mut s = spiel(g, datei, "")?;
        in_der_hand(&mut s, 0);
        let w = waffe(&s)?;
        // (a full one: R does nothing)
        s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
        c.check(sch(&s).laden.is_none(), || format!("{datei}: lädt voll nach"));
        // (fired: down the range, the Stinger at the helicopter it locked on to)
        let f = s.figur.position;
        let p = g.ort(f.x, f.z - 150.0) + Vec3::new(0.0, 1.0, 0.0);
        let h = if w.aufschalten > 0.0 { Some(mit_hubschrauber(&mut s, g)?) } else { None };
        let wohin = |s: &Spiel| h.map_or(p, |h| mitte(s, h));
        zielend(&mut s, 60 * 4, wohin, leer());
        let q = wohin(&s);
        abdruecken(&mut s, q);
        lauf(&mut s, 30, &leer());
        let f0 = *sch(&s).fach().ok_or("kein Fach")?;
        let nach = sch(&s).gelenke();
        let weg: Vec<&str> = w.gelenke.iter().zip(&nach).filter(|(j, v)| **v > j.bis + WEG).map(|(j, _)| j.name.as_str()).collect();
        let (weit, takte) = nachladen(&mut s);
        let f1 = *sch(&s).fach().ok_or("kein Fach")?;
        c.check(f0.magazin == 0 && f1.magazin == 1 && f1.vorrat + 1 == f0.vorrat && (takte as f64 * DT - w.nachladen[1]).abs() < 0.05, || format!("{datei}: {} -> {} geladen, {} -> {} dabei, {:.2} s statt {}", f0.magazin, f1.magazin, f0.vorrat, f1.vorrat, takte as f64 * DT, w.nachladen[1]));
        for t in teile {
            let k = w.gelenke.iter().position(|j| j.name == *t).ok_or_else(|| format!("{datei}: kein Gelenk {t}"))?;
            // (the barrel tips to its stop; what is taken off goes out of sight; all is back at rest after)
            let soll = if *t == "lauf" { weit[k] >= w.gelenke[k].bis - 1e-9 } else { weit[k] > w.gelenke[k].bis + WEG };
            c.check(soll && sch(&s).gelenke()[k] == 0.0, || format!("{datei}: {t} bis {:.3} beim Nachladen, danach {:.3}", weit[k], sch(&s).gelenke()[k]));
        }
        // (the round goes with the shot)
        let rund_weg = ["geschoss", "rakete"].iter().all(|n| w.gelenk(n).is_none() || weg.contains(n));
        c.check(rund_weg, || format!("{datei}: nach dem Schuss noch am Rohr: {weg:?}"));
        // (all carried is gone: R does nothing more)
        if f1.vorrat == 0 {
            s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
            c.check(sch(&s).laden.is_none(), || format!("{datei}: lädt ohne Vorrat"));
        }
    }
    Ok(())
}

/// the grenade on its way, by its place among them
fn geworfen(s: &Spiel) -> Option<game2_core::wurf::Geworfen> {
    s.gefecht.as_ref().and_then(|g| g.wuerfe.iter().flatten().next().copied())
}

fn wuerfe(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use game2_core::wurf::{weite, HOCH, WUERFE};
    let taste = |k: u8| Eingabe { waffe: Some(k), ..Eingabe::default() };
    let mut s = spiel(g, "g95", "")?;
    in_der_hand(&mut s, 0);
    c.check(sch(&s).granaten == [WUERFE[0].vorrat, WUERFE[1].vorrat], || format!("zu Anfang {:?} Granaten", sch(&s).granaten));
    // ---- level over the range: the weapon goes down, the grenade leaves, it comes down, bounces, lies, bursts four seconds after the throw
    let f = s.figur.position;
    let eben = |s: &Spiel| s.auge() + Vec3::new(0.0, 0.0, -60.0);
    zielend(&mut s, 5, eben, leer());
    let (p, vorher) = (eben(&s), zuletzt(&s));
    ziel(&mut s, p);
    s.tick(&taste(3));
    let (mut tief, mut t, mut erster, mut liegt, mut schuss) = (1.0f64, 0.0, None, None, false);
    while t < 8.0 && !seit(&s, vorher).iter().any(|v| v.was == Was::Sprengung) {
        // (the trigger held all the while: no shot before the weapon is up again)
        let n = sch(&s).schuesse;
        s.tick(&Eingabe { halten: true, ..leer() });
        schuss |= sch(&s).schuesse > n && sch(&s).wurf.is_some();
        tief = tief.min(sch(&s).gezogen);
        if let Some(w) = geworfen(&s) {
            t += DT;
            if erster.is_none() && w.v.y > 0.0 && w.ort.y < f.y + 0.4 {
                erster = Some((w.ort.z - f.z).abs());
            }
            if w.liegt && liegt.is_none() {
                liegt = Some(((w.ort.z - f.z).abs(), w.ort.y - g.hoehe(w.ort.x, w.ort.z), t));
            }
        }
    }
    let soll = weite(HOCH, 1.6);
    let knall = seit(&s, vorher).into_iter().find(|v| v.was == Was::Sprengung);
    c.note(&format!("Handgranate: kommt {:.1} m weit auf (gerechnet {soll:.1}), liegt bei {:?}, platzt nach {t:.2} s", erster.unwrap_or(0.0), liegt));
    c.check(tief <= 0.0 && !schuss && sch(&s).gezogen >= 1.0, || format!("die Waffe beim Wurf: {tief:.2} unten, geschossen {schuss}, danach {:.2}", sch(&s).gezogen));
    c.check(erster.is_some_and(|w| (w - soll).abs() < 3.0), || format!("die Handgranate kommt {erster:?} m weit auf, gerechnet {soll:.1}"));
    c.check(liegt.is_some_and(|l| l.0 > soll && l.0 < soll + 14.0 && l.1 > 0.0 && l.1 < 0.12), || format!("sie liegt bei {liegt:?}"));
    c.check(knall.is_some_and(|v| v.zu_fuss) && (t - WUERFE[0].zuender).abs() < 0.05, || format!("sie platzt nach {t:.2} s"));
    c.check(sch(&s).granaten[0] == WUERFE[0].vorrat - 1 && geworfen(&s).is_none(), || format!("danach {:?}", sch(&s).granaten));
    // ---- all of them, and then none any more; a second one only after the first has left the hand
    for _ in 0..12 {
        s.tick(&taste(3));
        lauf(&mut s, 25, &leer());
    }
    let n = s.gefecht.as_ref().map_or(0, |g| g.geworfen);
    c.check(sch(&s).granaten[0] == 0 && n == WUERFE[0].vorrat, || format!("{n} geworfen, noch {}", sch(&s).granaten[0]));
    // ---- the smoke grenade: clouds where it lies, one after the other, and then it is over
    s.tick(&taste(4));
    lauf(&mut s, 60, &leer());
    let (mut wolken, mut neben, mut dauer) = (0usize, 0.0f64, 0.0);
    for k in 0..60 * 70 {
        s.tick(&leer());
        let Some(g) = s.gefecht.as_ref() else { break };
        wolken = wolken.max(g.nebel.len());
        if let (Some(w), Some(n)) = (geworfen(&s), g.nebel.last()) {
            neben = neben.max(Vec3::new(w.ort.x - n.ort.x, 0.0, w.ort.z - n.ort.z).length());
        }
        if !g.nebel.is_empty() {
            dauer = k as f64 * DT;
        }
    }
    c.note(&format!("Nebelhandgranate: bis {wolken} Wolken zugleich, {neben:.1} m neben ihr, {dauer:.0} s lang"));
    c.check((2..=4).contains(&wolken) && neben < 6.0 && dauer > 40.0 && dauer < 60.0 && geworfen(&s).is_none(), || format!("{wolken} Wolken, {neben:.1} m, {dauer:.0} s"));
    // ---- off a tank's side: it comes back, does not go through
    let mut s = spiel(g, "g95", "")?;
    let f = s.figur.position;
    let o = g.ort(f.x, f.z - 9.0);
    s.panzer_dazu(Art::Leopard, (o, core::f64::consts::FRAC_PI_2), (o, core::f64::consts::FRAC_PI_2));
    lauf(&mut s, 60, &leer());
    let q = s.gefecht.as_ref().and_then(|g| g.panzer.last()).map(|p| p.lage(&s.sim).pos).ok_or("kein Leopard")?;
    let vor = Vec3::Z;
    let p = s.gefecht.as_ref().and_then(|g| g.panzer.last()).map(|p| p.als_ziel(&s.sim).wanne_mitte()).ok_or("kein Leopard")?;
    ziel(&mut s, p);
    s.tick(&taste(3));
    let (mut durch, mut zurueck) = (false, false);
    for _ in 0..60 * 4 {
        s.tick(&leer());
        if let Some(w) = geworfen(&s) {
            let x = (w.ort - q).dot(vor);
            durch |= x < 0.0 && w.ort.y < q.y + 1.2;
            zurueck |= x > 1.0 && w.v.dot(vor) > 0.3;
        }
    }
    c.check(!durch && zurueck, || format!("die Handgranate an der Wanne: durch {durch}, zurück {zurueck}"));
    Ok(())
}

fn stadt(c: &mut Ctx) -> Result<(), String> {
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    let mut s = Spiel::neu(orte.clone(), Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), &game2_core::welt::nutzdinge_nachbau());
    game2_core::welt::nachbau(&mut s.sim, &orte);
    c.check(s.zielflug(Art::Ka52, 500.0, 60.0, 450.0, 30.0, false).is_none() && s.schuetze.is_none() && s.gefecht.is_none(), || String::from("in der Stadt fliegt ein Ziel, oder es gibt Waffen"));
    Ok(())
}
