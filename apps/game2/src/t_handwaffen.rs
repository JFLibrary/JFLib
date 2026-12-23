// t_handwaffen -- (Munster, military wave 2) game2 --test handwaffen: the player's weapons on foot (game2_core schuetze.rs)
//
//   voll       each weapon as it is taken along: its rounds in the weapon and carried, its ways to fire, the empty hands
//   ziehen     1, 2, 3 and the wheel: the weapon comes up in its time, the other goes away first; in a vehicle the hands are empty
//   kadenz     each weapon that fires: "einzel" once a press, "dauer" at its rate while held, "sicher" nothing; B the next way
//   laden      R: the magazine out and a full one in within the file's time, the charging handle only when it was empty, the MG5's cover
//              and belt; empty a click; what is carried runs out; R with empty hands puts everything back as ever
//   sicht      first person with a weapon, F3 over the shoulder, aiming always through the sight; the scope narrows the view; the recoil
//              throws the view up and it settles
//   blick      (2026-12-23) what a shot does to the picture: four pictures a tick as the window draws them, with and without the shots.  A burst
//              lifts the view, it does not shake; a tank gun pushes the picture once and it settles; an automatic cannon leaves it alone
//   bahn       a shot at a target of the range folds it and counts, one beside the next one does not; the bullet falls on its way
//   panzer     a bullet stops at a tank's armour: sparks, no harm, no crew wakes; a bullet into a trunk fells no tree
//   haltung    (merged with the soldier) kneeling and lying steady the weapon (spread and sway) and lower the eye, lying it is before
//              the body; the soldier holds the weapon in the hands and aims as the player does
//   stadt      in the town nothing of it: no weapons, the keys do what they did
//
// The launchers fire in their own group (t_werfer.rs, game2 --test werfer).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::gefecht::{Was, ZU_FUSS};
use game2_core::handwaffen::Handwaffe;
use game2_core::munster::{Gelaende, BAHN_Z};
use game2_core::schuetze::{patrone, Schuetze, WEG};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::{CharacterState, Vec3};

use crate::t_panzer::lauf;
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    voll(c);
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        ziehen(c, &g)?;
        kadenz(c, &g)?;
        laden(c, &g)?;
        sicht(c, &g)?;
        blick(c, &g)?;
        haltung(c, &g)?;
        bahn(c, &g)?;
        panzer(c, &g)?;
        stadt(c)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

/// a game on the training area with two weapons, the player standing on the range's firing line
pub(crate) fn spiel(g: &Arc<Gelaende>, haupt: &str, zweit: &str) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    s.bewaffnen(haupt, zweit)?;
    stellen(&mut s, g, -640.0);
    Ok(s)
}

/// the player on the firing line at x, looking down the range
pub(crate) fn stellen(s: &mut Spiel, g: &Gelaende, x: f64) {
    s.figur = CharacterState::new(g.ort(x, BAHN_Z) + Vec3::new(0.0, 0.05, 0.0));
    s.kamera.yaw = 0.0;
    s.kamera.pitch = 0.0;
    s.gier = 0.0;
    s.kamera_setzen();
    lauf(s, 10, &Eingabe::default());
}

/// a slot in the hands, all the way up
pub(crate) fn in_der_hand(s: &mut Spiel, k: u8) {
    s.tick(&Eingabe { waffe: Some(k), ..Eingabe::default() });
    lauf(s, 90, &Eingabe::default());
}

pub(crate) fn sch(s: &Spiel) -> &Schuetze {
    s.schuetze.as_ref().expect("bewaffnet")
}

/// the shots fired in all
fn schuesse(s: &Spiel) -> u32 {
    sch(s).schuesse
}

fn voll(c: &mut Ctx) {
    let waffen = match Handwaffe::alle() {
        Ok(w) => Arc::new(w),
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    // (the user's numbers as the files hold them: magazine, carried besides, the ways to fire, the rate)
    let soll: &[(&str, u32, u32, &[&str], f64)] = &[
        ("g95", 30, 6, &["sicher", "einzel", "dauer"], 850.0),
        ("g36", 30, 6, &["sicher", "einzel", "dauer"], 750.0),
        ("m4a1", 30, 6, &["sicher", "einzel", "dauer"], 800.0),
        ("mp7a2", 40, 4, &["sicher", "einzel", "dauer"], 950.0),
        ("mg5", 120, 2, &["sicher", "dauer"], 800.0),
        ("g28", 20, 5, &["sicher", "einzel"], 60.0),
        ("hk69a1", 1, 11, &["sicher", "einzel"], 6.0),
        ("panzerfaust_3", 1, 1, &["sicher", "einzel"], 0.0),
        ("fim_92_stinger", 1, 1, &["sicher", "einzel"], 0.0),
        ("ak_12", 30, 6, &["sicher", "einzel", "dauer"], 700.0),
        ("pkp_petscheneg", 100, 3, &["sicher", "dauer"], 650.0),
        ("p8", 15, 2, &["sicher", "einzel"], 300.0),
        ("m870", 7, 4, &["sicher", "einzel"], 60.0),
        ("m1014", 7, 4, &["sicher", "einzel"], 240.0),
        ("g95sd", 30, 6, &["sicher", "einzel", "dauer"], 850.0),
        ("mp7sd", 40, 4, &["sicher", "einzel", "dauer"], 950.0),
        ("rgw_90", 1, 1, &["sicher", "einzel"], 0.0),
        ("rpg_29", 1, 1, &["sicher", "einzel"], 0.0),
        ("9k338_igla_s", 1, 1, &["sicher", "einzel"], 0.0),
        ("hk416_f", 30, 6, &["sicher", "einzel", "dauer"], 850.0),
        ("ak_74m", 30, 6, &["sicher", "einzel", "dauer"], 650.0),
        ("l85a3", 30, 6, &["sicher", "einzel", "dauer"], 700.0),
        ("hk416_f_sd", 30, 6, &["sicher", "einzel", "dauer"], 850.0),
        ("m4a1_sd", 30, 6, &["sicher", "einzel", "dauer"], 800.0),
        ("ak_12_sd", 30, 6, &["sicher", "einzel", "dauer"], 700.0),
        ("l85a3_sd", 30, 6, &["sicher", "einzel", "dauer"], 700.0),
        ("maljuk_sd", 30, 6, &["sicher", "einzel", "dauer"], 660.0),
        ("mk_18_cqbr", 30, 4, &["sicher", "einzel", "dauer"], 850.0),
        ("pp_2000", 44, 4, &["sicher", "einzel", "dauer"], 700.0),
        ("aks_74u", 30, 4, &["sicher", "einzel", "dauer"], 700.0),
        ("l22a2", 30, 4, &["sicher", "einzel", "dauer"], 700.0),
        ("hk416_f_c", 30, 4, &["sicher", "einzel", "dauer"], 850.0),
        ("m240b", 100, 3, &["sicher", "dauer"], 650.0),
        ("pkm", 100, 3, &["sicher", "dauer"], 700.0),
        ("l7a2_gpmg", 100, 3, &["sicher", "dauer"], 750.0),
        ("mag_58", 100, 3, &["sicher", "dauer"], 800.0),
        ("m110a1", 20, 5, &["sicher", "einzel"], 60.0),
        ("swdm", 10, 8, &["sicher", "einzel"], 60.0),
        ("uar_10", 20, 5, &["sicher", "einzel"], 60.0),
        ("l129a1", 20, 6, &["sicher", "einzel"], 60.0),
        ("scar_h_pr", 20, 5, &["sicher", "einzel"], 60.0),
        ("saiga_12k", 8, 4, &["sicher", "einzel"], 240.0),
        ("m17", 17, 2, &["sicher", "einzel"], 300.0),
        ("mp_443_gratsch", 17, 2, &["sicher", "einzel"], 300.0),
        ("fort_17", 13, 2, &["sicher", "einzel"], 300.0),
        ("l131a1", 17, 2, &["sicher", "einzel"], 300.0),
        ("glock_17_fr", 17, 2, &["sicher", "einzel"], 300.0),
        ("m320_glm", 1, 11, &["sicher", "einzel"], 7.0),
        ("l123a3", 1, 11, &["sicher", "einzel"], 7.0),
        ("hk269_f", 1, 11, &["sicher", "einzel"], 7.0),
        ("gp_34", 1, 10, &["sicher", "einzel"], 5.0),
        ("gp_25", 1, 10, &["sicher", "einzel"], 5.0),
        ("at4_cs", 1, 1, &["sicher", "einzel"], 0.0),
        ("fgm_148_javelin", 1, 1, &["sicher", "einzel"], 0.0),
        ("rpg_7w", 1, 3, &["sicher", "einzel"], 5.0),
        ("nlaw", 1, 1, &["sicher", "einzel"], 0.0),
        ("piorun", 1, 1, &["sicher", "einzel"], 0.0),
        ("starstreak_hvm", 1, 1, &["sicher", "einzel"], 0.0),
    ];
    for &(datei, magazin, vorrat, feuer, kadenz) in soll {
        let s = Schuetze::neu(waffen.clone(), [datei, ""]);
        let Some(f) = s.faecher[0] else {
            c.check(false, || format!("{datei}: nicht im ersten Fach"));
            continue;
        };
        let w = &waffen[f.waffe];
        c.check(w.magazin == magazin && w.vorrat == vorrat && w.feuer == feuer && w.kadenz == kadenz, || format!("{datei}: {} Schuss, {} Magazine dazu, {:?}, {} je Minute", w.magazin, w.vorrat, w.feuer, w.kadenz));
        // (full: a closed bolt one in the chamber and the rest under it, all the magazines carried; the first way that fires)
        c.check(f.geladen() == magazin && f.lauf == (patrone(w).is_some() && !w.gurt) && f.vorrat == vorrat * magazin && f.art == 1, || format!("{datei}: {} geladen (im Lauf {}), {} dabei, Art {}", f.geladen(), f.lauf, f.vorrat, f.art));
        c.check(s.faecher[1].is_none() && s.hand.is_none(), || format!("{datei}: kein zweites Fach, die Hände leer"));
        // (a cartridge for the rifles, a round of their own for the three launchers: werfer.rs)
        c.check(patrone(w).is_some() == (kadenz >= 60.0) && game2_core::werfer::geschoss(w).is_some() == (kadenz < 60.0), || format!("{datei}: eine Patrone nur für die Gewehre, ein Geschoss nur für die Werfer"));
    }
    let s = Schuetze::neu(waffen, ["g36", "g36"]);
    c.check(s.faecher[0].is_some() && s.faecher[1].is_some(), || String::from("dieselbe Waffe zweimal"));
}

fn ziehen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "g95", "mg5")?;
    let w95 = sch(&s).waffen.iter().find(|w| w.datei == "g95").map(|w| w.masse).unwrap_or(0.0);
    s.tick(&Eingabe { waffe: Some(0), ..Eingabe::default() });
    // (0.35 s + 0.05 s per kg)
    let t = ((0.35 + 0.05 * w95) / DT) as u32;
    lauf(&mut s, t - 2, &Eingabe::default());
    c.check(sch(&s).hand == Some(0) && sch(&s).gezogen < 1.0 && !sch(&s).bereit(), || format!("die G95 nach {} Takten schon oben: {:.2}", t - 2, sch(&s).gezogen));
    lauf(&mut s, 3, &Eingabe::default());
    c.check(sch(&s).bereit(), || format!("die G95 nicht oben: {:.2}", sch(&s).gezogen));
    // (2: the G95 goes away first, then the MG5 comes)
    s.tick(&Eingabe { waffe: Some(1), ..Eingabe::default() });
    lauf(&mut s, 10, &Eingabe::default());
    c.check(sch(&s).hand == Some(0) && sch(&s).soll == Some(1) && sch(&s).gezogen < 1.0, || String::from("die G95 geht nicht erst weg"));
    lauf(&mut s, 90, &Eingabe::default());
    c.check(sch(&s).hand == Some(1) && sch(&s).bereit(), || String::from("das MG5 kommt nicht"));
    // (the wheel down: the next one, the hands; up again: back)
    s.tick(&Eingabe { zoom: -1.0, ..Eingabe::default() });
    lauf(&mut s, 120, &Eingabe::default());
    c.check(sch(&s).hand.is_none() && !s.bewaffnet(), || format!("das Mausrad: {:?}", sch(&s).hand));
    s.tick(&Eingabe { zoom: 1.0, ..Eingabe::default() });
    lauf(&mut s, 120, &Eingabe::default());
    c.check(sch(&s).hand == Some(1), || format!("das Mausrad zurück: {:?}", sch(&s).hand));
    // (the wheel does not zoom the camera on foot here)
    let arm = s.kamera.distance;
    s.tick(&Eingabe { zoom: 1.0, ..Eingabe::default() });
    c.check(s.kamera.distance == arm, || String::from("das Mausrad zoomt zu Fuß"));
    // (3: the empty hands; into a vehicle: nothing in them, and not again when getting out)
    in_der_hand(&mut s, 2);
    c.check(sch(&s).hand.is_none(), || String::from("3: die Hände nicht leer"));
    in_der_hand(&mut s, 0);
    let o = (s.figur.position + Vec3::new(6.0, 0.0, 0.0), 0.0);
    s.panzer_dazu(Art::Leopard, o, o);
    s.tick(&Eingabe { wechsel: 1, ..Eingabe::default() });
    lauf(&mut s, 5, &Eingabe::default());
    c.check(s.modus == Modus::ImPanzer && sch(&s).hand.is_none() && sch(&s).gezogen == 0.0, || String::from("im Fahrzeug eine Waffe in der Hand"));
    s.panzer_aussteigen();
    lauf(&mut s, 5, &Eingabe::default());
    c.check(s.modus == Modus::ZuFuss && sch(&s).hand.is_none(), || String::from("nach dem Aussteigen eine Waffe in der Hand"));
    Ok(())
}

fn kadenz(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let dauer = [("g95", true), ("g36", true), ("m4a1", true), ("mp7a2", true), ("mg5", false), ("g28", false), ("ak_12", true), ("pkp_petscheneg", false), ("p8", false), ("m870", false), ("m1014", false), ("g95sd", true), ("mp7sd", true),
        ("hk416_f", true), ("ak_74m", true), ("l85a3", true), ("hk416_f_sd", true), ("m4a1_sd", true), ("ak_12_sd", true), ("l85a3_sd", true), ("maljuk_sd", true), ("mk_18_cqbr", true), ("pp_2000", true), ("aks_74u", true), ("l22a2", true), ("hk416_f_c", true), ("m240b", false), ("pkm", false), ("l7a2_gpmg", false), ("mag_58", false),
        ("m110a1", false), ("swdm", false), ("uar_10", false), ("l129a1", false), ("scar_h_pr", false), ("saiga_12k", false), ("m17", false), ("mp_443_gratsch", false), ("fort_17", false), ("l131a1", false), ("glock_17_fr", false)];
    for (datei, zweite) in dauer {
        let mut s = spiel(g, datei, "")?;
        in_der_hand(&mut s, 0);
        let w = sch(&s).waffe().cloned().ok_or("keine Waffe")?;
        let feuer = |s: &mut Spiel, n: u32| lauf(s, n, &Eingabe { halten: true, ..Eingabe::default() });
        // ---- the first way: held for two seconds
        let vor = schuesse(&s);
        feuer(&mut s, 120);
        let n = schuesse(&s) - vor;
        let soll = if w.feuer[1] == "dauer" { (2.0 * w.kadenz / 60.0) as u32 } else { 1 };
        c.check(n.abs_diff(soll) <= 1, || format!("{datei}, {}: {n} Schuss in 2 s gehalten statt {soll}", w.feuer[1]));
        lauf(&mut s, 30, &Eingabe::default());
        // ---- single shots: one a press, never faster than the rate
        if w.feuer[1] == "einzel" {
            let vor = schuesse(&s);
            for _ in 0..5 {
                s.tick(&Eingabe { feuer: true, halten: true, ..Eingabe::default() });
                lauf(&mut s, 9, &Eingabe::default());
            }
            let n = schuesse(&s) - vor;
            // (a press every ten ticks; the next one that finds the weapon ready again fires)
            let takte = (60.0 / w.kadenz / DT - 1e-6) as u32 + 1;
            let soll = 1 + 40 / (10 * takte.div_ceil(10));
            c.check(n == soll, || format!("{datei}: {n} Schuss aus 5 Drücken in 50 Takten statt {soll}"));
        }
        // ---- B: the next way (to automatic where there is one, else round to "sicher"), with a full magazine
        s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
        lauf(&mut s, 60 * 8, &Eingabe::default());
        s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
        let art = sch(&s).fach().map_or(0, |f| f.art);
        if zweite {
            c.check(w.feuer[art] == "dauer", || format!("{datei}: B gibt {}", w.feuer[art]));
            let vor = schuesse(&s);
            feuer(&mut s, 120);
            let n = schuesse(&s) - vor;
            let soll = (2.0 * w.kadenz / 60.0) as u32;
            c.check(n.abs_diff(soll) <= 1, || format!("{datei}, Dauerfeuer: {n} Schuss in 2 s statt {soll}"));
            s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
        }
        c.check(sch(&s).fach().is_some_and(|f| f.art == 0), || format!("{datei}: B kommt nicht auf \"sicher\""));
        let vor = schuesse(&s);
        lauf(&mut s, 5, &Eingabe { feuer: true, halten: true, ..Eingabe::default() });
        c.check(schuesse(&s) == vor, || format!("{datei}: gesichert schießt sie"));
        // (the bolt runs with each shot: back and forward again within its cycle)
        s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
        lauf(&mut s, 60, &Eingabe::default());
        s.tick(&Eingabe { feuer: true, halten: true, ..Eingabe::default() });
        // (a pump gun's by hand, a moment later)
        let pumpe = w.gelenk("vorderschaft").is_some();
        lauf(&mut s, if pumpe { 27 } else { 1 }, &Eingabe::default());
        let k = w.gelenke.iter().position(|j| j.name == "verschluss").ok_or("kein Verschluss")?;
        let hinten = sch(&s).gelenke()[k];
        lauf(&mut s, if pumpe { 20 } else { 10 }, &Eingabe::default());
        let vorn = sch(&s).gelenke()[k];
        c.check(hinten > 0.3 * w.gelenke[k].bis && vorn.abs() < 1e-9, || format!("{datei}: der Verschluss {hinten:.3} nach dem Schuss, {vorn:.3} danach"));
    }
    Ok(())
}

fn laden(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "g95", "mg5")?;
    in_der_hand(&mut s, 0);
    let w = sch(&s).waffe().cloned().ok_or("keine Waffe")?;
    let gelenk = |n: &str| w.gelenke.iter().position(|j| j.name == n).unwrap_or(0);
    let (mag, hebel, versch) = (gelenk("magazin"), gelenk("ladehebel"), gelenk("verschluss"));
    // ---- five shots, R: out and in within 2.4 s, the charging handle stays, one in the chamber and a full magazine
    for _ in 0..5 {
        s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
        lauf(&mut s, 6, &Eingabe::default());
    }
    let f = *sch(&s).fach().ok_or("kein Fach")?;
    c.check(f.geladen() == 25 && f.vorrat == 180, || format!("nach 5 Schuss {} / {}", f.geladen(), f.vorrat));
    s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
    let mut weit = 0.0f64;
    let mut griff = 0.0f64;
    let mut takte = 0;
    while sch(&s).laden.is_some() && takte < 600 {
        let j = sch(&s).gelenke();
        weit = weit.max(j[mag]);
        griff = griff.max(j[hebel]);
        s.tick(&Eingabe::default());
        takte += 1;
    }
    let f = *sch(&s).fach().ok_or("kein Fach")?;
    c.check((takte as f64 * DT - w.nachladen[0]).abs() < 0.05, || format!("nachladen mit einer im Lauf: {:.2} s statt {}", takte as f64 * DT, w.nachladen[0]));
    c.check(weit > w.gelenke[mag].bis + WEG, || format!("das Magazin kommt nicht heraus: höchstens {weit:.3} m"));
    c.check(griff == 0.0 && sch(&s).gelenke()[mag] == 0.0, || format!("der Ladehebel geht ({griff:.3}), oder das Magazin sitzt nicht ({:.3})", sch(&s).gelenke()[mag]));
    c.check(f.geladen() == 31 && f.lauf && f.vorrat == 174, || format!("nach dem Nachladen {} / {} (im Lauf {})", f.geladen(), f.vorrat, f.lauf));
    // ---- empty: the bolt stays back, a press clicks, R takes longer and the charging handle goes
    lauf(&mut s, 60 * 4, &Eingabe { feuer: true, ..Eingabe::default() });
    let f = *sch(&s).fach().ok_or("kein Fach")?;
    let klicks = sch(&s).klicks;
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    c.check(f.geladen() == 0 && sch(&s).klicks == klicks + 1 && sch(&s).gelenke()[versch] == w.gelenke[versch].bis, || format!("leer: {} geladen, {} Klicks, der Verschluss bei {:.3}", f.geladen(), sch(&s).klicks - klicks, sch(&s).gelenke()[versch]));
    s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
    let (mut griff, mut takte) = (0.0f64, 0);
    while sch(&s).laden.is_some() && takte < 600 {
        griff = griff.max(sch(&s).gelenke()[hebel]);
        s.tick(&Eingabe::default());
        takte += 1;
    }
    let f = *sch(&s).fach().ok_or("kein Fach")?;
    c.check((takte as f64 * DT - w.nachladen[1]).abs() < 0.05 && griff > 0.9 * w.gelenke[hebel].bis, || format!("leer nachladen: {:.2} s statt {}, der Ladehebel bis {griff:.3}", takte as f64 * DT, w.nachladen[1]));
    c.check(f.geladen() == 30 && f.lauf && sch(&s).gelenke()[versch] == 0.0, || format!("nach dem Nachladen aus leer {} geladen, Verschluss {:.3}", f.geladen(), sch(&s).gelenke()[versch]));
    // ---- all that is carried, then R does nothing
    for _ in 0..12 {
        lauf(&mut s, 60 * 3, &Eingabe { feuer: true, ..Eingabe::default() });
        s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
        lauf(&mut s, 60 * 4, &Eingabe::default());
    }
    let f = *sch(&s).fach().ok_or("kein Fach")?;
    let gesamt = schuesse(&s);
    c.check(f.geladen() == 0 && f.vorrat == 0 && sch(&s).laden.is_none() && gesamt == 210, || format!("alles verschossen: {} / {}, {gesamt} Schuss in allem statt 210", f.geladen(), f.vorrat));
    // ---- R with a weapon in the hands puts nothing back; with empty hands it does
    c.check(!s.meldung.as_ref().is_some_and(|m| m.text.starts_with("Alle Fahrzeuge")), || String::from("R mit der Waffe stellt alles auf"));
    in_der_hand(&mut s, 2);
    s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
    lauf(&mut s, 2, &Eingabe::default());
    let o = (g.ort(-600.0, BAHN_Z), 0.0);
    s.panzer_dazu(Art::Jeep, o, o);
    s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
    c.check(s.meldung.as_ref().is_some_and(|m| m.text.starts_with("Alle Fahrzeuge")), || String::from("R mit leeren Händen stellt nichts auf"));
    // ---- the MG5: the cover up, the belt out and in, the cover down, in its 7 s
    let mut s = spiel(g, "mg5", "")?;
    in_der_hand(&mut s, 0);
    let w = sch(&s).waffe().cloned().ok_or("kein MG5")?;
    let (deckel, gurt) = (w.gelenke.iter().position(|j| j.name == "deckel").ok_or("kein Deckel")?, w.gelenke.iter().position(|j| j.name == "gurt").ok_or("kein Gurt")?);
    lauf(&mut s, 30, &Eingabe { halten: true, ..Eingabe::default() });
    s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
    let (mut auf, mut weg, mut takte) = (0.0f64, false, 0);
    while sch(&s).laden.is_some() && takte < 900 {
        let j = sch(&s).gelenke();
        auf = auf.max(j[deckel]);
        weg |= j[gurt] > w.gelenke[gurt].bis + WEG;
        s.tick(&Eingabe::default());
        takte += 1;
    }
    let f = *sch(&s).fach().ok_or("kein Fach")?;
    c.check((auf - w.gelenke[deckel].bis).abs() < 1e-9 && weg && sch(&s).gelenke()[deckel] == 0.0, || format!("MG5: der Deckel bis {auf:.0}°, der Gurt heraus {weg}"));
    c.check((takte as f64 * DT - 7.0).abs() < 0.05 && f.geladen() == 120 && f.vorrat + 120 + schuesse(&s) == 360, || format!("MG5 nachladen: {:.2} s, {} / {} nach {} Schuss", takte as f64 * DT, f.geladen(), f.vorrat, schuesse(&s)));
    Ok(())
}

fn sicht(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "g95", "g28")?;
    c.check(!s.ich_sicht() && !s.kamera_nah, || String::from("mit leeren Händen nicht über die Schulter"));
    in_der_hand(&mut s, 0);
    let v = s.ansicht();
    c.check(s.ich_sicht() && s.kamera_nah && (v.eye - s.auge()).length() < 1e-9, || format!("mit der Waffe nicht aus dem Auge: {:.3} m daneben", (v.eye - s.auge()).length()));
    // ((2026-12-22) between two ticks the picture's view turns with the mouse at once: about the eye, not about the shoulder it had before)
    let m = crate::szene::Moment::von(&s);
    let (gedreht, um) = crate::szene::Moment::blick(&m, &m, 0.0, s.kamera.yaw + 0.6, s.kamera.pitch);
    c.check(m.schulter == 0.0 && (gedreht.eye - v.eye).length() < 1e-9 && (um - v.eye).length() < 1e-9, || format!("beim Umsehen mit der Waffe wandert das Auge {:.3} m", (gedreht.eye - v.eye).length()));
    // (F3: over the shoulder; the right button: to the eye all the same)
    s.tick(&Eingabe { platz: Some(2), ..Eingabe::default() });
    lauf(&mut s, 120, &Eingabe::default());
    let weit = (s.ansicht().eye - s.auge()).length();
    c.check(!s.ich_sicht() && weit > 1.0, || format!("F3: {weit:.2} m vom Auge"));
    let m = crate::szene::Moment::von(&s);
    c.check(m.schulter > 0.1, || format!("F3: die Schulter {:.2} m neben dem Kopf", m.schulter));
    lauf(&mut s, 30, &Eingabe { mg: true, ..Eingabe::default() });
    c.check(s.ich_sicht() && sch(&s).zielen >= 1.0, || String::from("zielen über die Schulter geht nicht ans Auge"));
    s.tick(&Eingabe { platz: Some(0), ..Eingabe::default() });
    lauf(&mut s, 30, &Eingabe::default());
    c.check(s.ich_sicht() && sch(&s).zielen == 0.0, || String::from("F1 und loslassen"));
    // (the G28's scope narrows the view six times)
    let feld = crate::szene::FELD;
    in_der_hand(&mut s, 1);
    let vorher = s.blickfeld(feld);
    lauf(&mut s, 60, &Eingabe { mg: true, ..Eingabe::default() });
    let jetzt = s.blickfeld(feld);
    c.check((vorher - feld).abs() < 1e-12 && (jetzt * 6.0 - feld).abs() < 1e-9, || format!("das Zielfernrohr: {:.2}° statt {:.2}°", jetzt.to_degrees(), (feld / 6.0).to_degrees()));
    // (a shot throws the view up; it settles in half a second, a little of it stays in the view)
    lauf(&mut s, 60, &Eingabe { mg: true, ..Eingabe::default() });
    let nick = s.kamera.pitch;
    let ruhig = s.blick_versatz();
    s.tick(&Eingabe { mg: true, feuer: true, halten: true, ..Eingabe::default() });
    lauf(&mut s, 3, &Eingabe { mg: true, ..Eingabe::default() });
    let hoch = s.blick_versatz()[1] - ruhig[1];
    let w = sch(&s).waffe().cloned().ok_or("keine G28")?;
    let kick = Schuetze::rueckstoss(&w);
    lauf(&mut s, 30, &Eingabe { mg: true, ..Eingabe::default() });
    let rest = sch(&s).rueck[1].abs();
    let bleibt = s.kamera.pitch - nick;
    c.check(hoch > 0.4 * kick && rest < 0.05 * kick && bleibt > 0.2 * kick && bleibt < 0.4 * kick, || format!("der Rückstoß: {hoch:.4} hoch, nach 0,5 s {rest:.5}, im Blick bleiben {bleibt:.4} (Stoß {kick:.4})"));
    c.note(&format!("Rückstoß je Schuss: G28 {:.2}°", kick.to_degrees()));
    Ok(())
}

/// the pictures' views of `takte` ticks, four a tick as the window makes them (app::zwischenbild), and how many pixels of a picture 1440 high a
/// radian is in them
fn blicke(s: &mut Spiel, takte: usize, e: &Eingabe) -> Vec<(game::camera::View, f64)> {
    use crate::szene::{Bild, LebenBild, Moment};
    let mut bild = Bild::neu(&s.orte);
    let (mut vorher, mut leben) = (Moment::von(s), [LebenBild::von(s), LebenBild::von(s)]);
    let mut v = Vec::new();
    for _ in 0..takte {
        s.tick(e);
        let jetzt = Moment::von(s);
        leben.swap(0, 1);
        leben[1] = LebenBild::von(s);
        for k in 0..4 {
            let m = (&vorher, &jetzt, k as f64 / 4.0);
            bild.setzen(s, m.0, m.1, m.2, Default::default(), &[]);
            crate::app::zwischenbild(&mut bild, s, m, &leben, [0.0; 2], (0.0, 0.0));
            let (hs, hc) = physics::math::sincos(0.5 * bild.fov);
            v.push((bild.ansicht, 720.0 * hc / hs));
        }
        vorher = jetzt;
    }
    v
}

/// how often a curve turns round (by more than `rauh`)
fn wenden(x: &[f64], rauh: f64) -> usize {
    let (mut n, mut auf, mut aussen) = (0, true, x[0]);
    for &v in x {
        if auf == (v > aussen) && v != aussen {
            aussen = v;
        } else if (v - aussen).abs() > rauh {
            (n, auf, aussen) = (n + 1, !auf, v);
        }
    }
    n
}

fn blick(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let ruhig = Eingabe::default();
    let gier = |v: &game::camera::View| physics::math::atan2(v.forward.x, v.forward.z);
    // ---- a burst from the hip: what is left of the view's way without its climb (the mean over a shot and a half to both sides)
    let mut wege = Vec::new();
    for feuert in [false, true] {
        let mut s = spiel(g, "g36", "")?;
        s.tick(&Eingabe { waffe: Some(0), ..ruhig });
        lauf(&mut s, 90, &Eingabe { arbeit: false, ..ruhig });
        let vorher = schuesse(&s);
        let v = blicke(&mut s, 80, &Eingabe { feuer: feuert, halten: feuert, ..ruhig });
        c.check((schuesse(&s) - vorher > 10) == feuert, || format!("blick: {} Schüsse in 80 Takten", schuesse(&s) - vorher));
        wege.push(v);
    }
    let auf: Vec<f64> = wege[1].iter().zip(&wege[0]).map(|((a, px), (b, _))| (a.forward.y - b.forward.y) * px).collect();
    let quer: Vec<f64> = wege[1].iter().zip(&wege[0]).map(|((a, px), (b, _))| game::camera::wrap_angle(gier(a) - gier(b)) * px).collect();
    let zittern = |x: &[f64]| {
        let n = 30;
        (n + 60..x.len() - n).map(|i| (x[i] - x[i - n..=i + n].iter().sum::<f64>() / (2 * n + 1) as f64).abs()).fold(0.0f64, f64::max)
    };
    let (a, b, sprung) = (zittern(&auf), zittern(&quer), auf.windows(2).map(|p| (p[1] - p[0]).abs()).fold(0.0f64, f64::max));
    c.note(&format!("Dauerfeuer G36: das Bild zittert um {a:.1} px hoch und {b:.1} px quer (1440 Zeilen), der größte Schritt von Bild zu Bild {sprung:.1} px, nach 1,3 s steht es {:.0} px höher", auf[auf.len() - 1]));
    c.check(a < 2.0 && b < 2.0 && sprung < 2.0 && auf[auf.len() - 1] > 5.0, || format!("Dauerfeuer: {a:.2} px hoch, {b:.2} px quer, Schritt {sprung:.2} px, am Ende {:.1} px", auf[auf.len() - 1]));
    // ---- from a vehicle: a tank gun, an automatic cannon
    for (art, schwer) in [(Art::Leopard, true), (Art::Puma, false)] {
        let mut wege = Vec::new();
        for feuert in [false, true] {
            // (the gunner's seat: his sight)
            let mut s = crate::t_panzer::besetzt_mit(art)?;
            s.tick(&Eingabe { platz: Some(1), ..ruhig });
            lauf(&mut s, 240, &ruhig);
            let v = blicke(&mut s, 60, &Eingabe { feuer: feuert, halten: feuert && !schwer, ..ruhig });
            let nr = s.panzer().and_then(|p| p.schuss).map_or(0, |x| x.nr);
            c.check((nr > 0) == feuert, || format!("blick: {} schoss {nr} mal", art.name()));
            wege.push(v);
        }
        let auf: Vec<f64> = wege[1].iter().zip(&wege[0]).map(|((a, px), (b, _))| (a.forward.y - b.forward.y) * px).collect();
        let ort: Vec<f64> = wege[1].iter().zip(&wege[0]).map(|((a, _), (b, _))| (a.eye - b.eye).length()).collect();
        let (hoch, weg, n) = (auf.iter().fold(0.0f64, |m, x| m.max(x.abs())), ort.iter().fold(0.0f64, |m, x| m.max(*x)), wenden(&auf, 0.5));
        let sprung = ort.windows(2).map(|p| (p[1] - p[0]).abs()).fold(0.0f64, f64::max);
        c.note(&format!("Schuss des {}: das Bild geht um {hoch:.1} px hoch, das Auge um {:.1} cm weg ({:.1} cm von Bild zu Bild), {n} Umkehren", art.name(), weg * 100.0, sprung * 100.0));
        c.check(hoch < if schwer { 12.0 } else { 1.5 } && n <= 2 && sprung < 0.02, || format!("Schuss des {}: {hoch:.1} px, {n} Umkehren, {:.1} cm von Bild zu Bild", art.name(), sprung * 100.0));
    }
    Ok(())
}

fn haltung(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use game2_core::haltung::Haltung;
    use game2_core::schuetze::{Ruhe, AUGE, AUGE_LIEGEND, AUGE_VOR, RUHE_SCHWANKEN, RUHE_STREUUNG};
    let mut s = spiel(g, "mg5", "g28")?;
    c.check(s.soldat_waffe.is_none() && s.ruhe() == Ruhe::STEHEN && s.augenhoehe() == AUGE, || String::from("stehend mit leeren Händen"));
    in_der_hand(&mut s, 0);
    let mg5 = game2_core::soldat::waffe_nr("mg5");
    c.check(mg5.is_some() && s.soldat_waffe == mg5 && !s.soldat_zielt, || format!("der Soldat hält {:?} statt des MG5", s.soldat_waffe));
    lauf(&mut s, 30, &Eingabe { mg: true, ..Eingabe::default() });
    c.check(s.soldat_zielt, || String::from("der Soldat zielt nicht, wenn der Spieler zielt"));
    lauf(&mut s, 30, &Eingabe::default());
    let stehend = s.auge();
    // (kneeling: Ctrl held)
    lauf(&mut s, 60, &Eingabe { ducken: true, ..Eingabe::default() });
    let r = s.ruhe();
    let tiefer = stehend.y - s.auge().y;
    c.check(s.haltung.haltung == Haltung::Hocken && r.streuung == RUHE_STREUUNG[1] && r.schwanken == RUHE_SCHWANKEN[1] && (tiefer - 0.42).abs() < 0.02, || {
        format!("kniend: {:?}, Streuung {:.2}, Schwanken {:.2}, das Auge {tiefer:.2} m tiefer", s.haltung.haltung, r.streuung, r.schwanken)
    });
    lauf(&mut s, 60, &Eingabe::default());
    // (lying: Z; the eye before the body along it)
    s.tick(&Eingabe { hinlegen: true, ..Eingabe::default() });
    lauf(&mut s, 120, &Eingabe::default());
    let r = s.ruhe();
    let a = s.auge() - s.figur.position;
    let vor = Vec3::new(a.x, 0.0, a.z).length();
    c.check(s.haltung.haltung == Haltung::Liegen && r.streuung == RUHE_STREUUNG[2] && r.schwanken == RUHE_SCHWANKEN[2], || format!("liegend: {:?}, Streuung {:.2}", s.haltung.haltung, r.streuung));
    c.check(a.y < 0.5 && (vor - (AUGE_VOR + AUGE_LIEGEND)).abs() < 0.05 && s.soldat_waffe == mg5, || format!("liegend das Auge {:.2} m hoch, {vor:.2} m vor dem Ort", a.y));
    // (what it is for: lying, the same single shots of the G28 spread less to the side than standing; the dice are the shots' numbers,
    // so both see the same, and each shot is aimed anew after the recoil settled; a little up, 300 m down the range, for the ground before the
    // firing line rises to the lying eye's height 25 m on)
    let streuung = |c: &mut Ctx, s: &mut Spiel| -> f64 {
        in_der_hand(s, 1);
        let ziel = s.auge() + Vec3::new(0.0, 6.0, -300.0);
        let mut weit: f64 = 0.0;
        for _ in 0..12 {
            // (a second between the shots: the recoil settles, the G28's rate lets the next one go)
            let (gier, nick) = s.ziel_auf(ziel);
            (s.kamera.yaw, s.kamera.pitch) = (gier, nick);
            lauf(s, 60, &Eingabe::default());
            let (gier, nick) = s.ziel_auf(ziel);
            (s.kamera.yaw, s.kamera.pitch) = (gier, nick);
            // (the new bullet by its number: older ones may land in the same tick)
            let vor = s.gefecht.as_ref().and_then(|g| g.geschosse.iter().map(|b| b.nr).max()).unwrap_or(0);
            s.tick(&Eingabe { feuer: true, halten: true, ..Eingabe::default() });
            match s.gefecht.as_ref().and_then(|g| g.geschosse.iter().filter(|b| b.von == ZU_FUSS && b.nr > vor).max_by_key(|b| b.nr)) {
                Some(b) => weit = weit.max((b.v.x / b.v.length()).abs()),
                None => {
                    c.check(false, || String::from("der G28 ging kein Schuss los"));
                }
            }
            s.tick(&Eingabe::default());
        }
        weit
    };
    let liegend = streuung(c, &mut s);
    let mut t = spiel(g, "mg5", "g28")?;
    let steh = streuung(c, &mut t);
    c.check(liegend > 0.0 && liegend < 0.8 * steh, || format!("die G28 streut liegend {:.2} mrad zur Seite, stehend {:.2}", liegend * 1e3, steh * 1e3));
    Ok(())
}

/// a shot at a point after the sight came up and steadied -> whether it counted on the range, how many hits in all
fn schiessen(s: &mut Spiel, ziel: Vec3) -> u32 {
    let (gier, nick) = s.ziel_auf(ziel);
    (s.kamera.yaw, s.kamera.pitch) = (gier, nick);
    lauf(s, 40, &Eingabe { mg: true, ..Eingabe::default() });
    // (the sway: aimed where it is at the trigger's moment)
    let (gier, nick) = s.ziel_auf(ziel);
    let v = s.blick_versatz();
    (s.kamera.yaw, s.kamera.pitch) = (gier + v[0], nick - v[1]);
    s.tick(&Eingabe { mg: true, feuer: true, halten: true, ..Eingabe::default() });
    lauf(s, 60, &Eingabe { mg: true, ..Eingabe::default() });
    s.karte.as_ref().map_or(0, |k| k.treffer)
}

fn bahn(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "g95", "")?;
    in_der_hand(&mut s, 0);
    let scheiben: Vec<(usize, Vec3)> = s.karte.as_ref().ok_or("keine Karte")?.scheiben.iter().enumerate().filter(|(_, x)| x.art == 2).map(|(i, x)| (i, x.ort)).collect();
    c.check(scheiben.len() == 4, || format!("{} runde Scheiben", scheiben.len()));
    let (i, z) = scheiben[1];
    stellen(&mut s, g, z.x);
    in_der_hand(&mut s, 0);
    // (beside it: 3 m to the side of the round target, half a metre wide)
    let n = schiessen(&mut s, z + Vec3::new(3.0, 1.3, 0.0));
    c.check(n == 0 && s.karte.as_ref().is_some_and(|k| k.scheiben[i].steht), || format!("ein Schuss 3 m daneben zählt: {n} Treffer"));
    let n = schiessen(&mut s, z + Vec3::new(0.0, 1.3, 0.0));
    let k = s.karte.as_ref().ok_or("keine Karte")?;
    let weit = (z - s.figur.position).length();
    let wo: Vec<String> = s.gefecht.as_ref().map_or(Vec::new(), |g| g.vorfaelle.iter().map(|v| format!("{:?} {:.1} {:.1} {:.1}", v.was, v.ort.x, v.ort.y, v.ort.z)).collect());
    c.check(n == 1 && !k.scheiben[i].steht && k.punkte >= 2, || format!("der Schuss auf die Scheibe in {weit:.0} m zählt nicht: {n} Treffer, {} Punkte; Scheibe {z:?}, ich {:?}, {wo:?}", k.punkte, s.figur.position));
    lauf(&mut s, 60, &Eingabe::default());
    c.check(s.karte.as_ref().is_some_and(|k| k.scheiben[i].klappt > 0.5), || String::from("die Scheibe klappt nicht um"));
    // (the bullet flies with the fight's shells: it takes its time and falls)
    let (gier, nick) = s.ziel_auf(z + Vec3::new(0.0, 60.0, -400.0));
    (s.kamera.yaw, s.kamera.pitch) = (gier, nick);
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    let b = s.gefecht.as_ref().and_then(|g| g.geschosse.iter().rev().find(|x| x.von == ZU_FUSS).copied()).ok_or("keine Kugel in der Luft")?;
    lauf(&mut s, 30, &Eingabe::default());
    let b2 = s.gefecht.as_ref().and_then(|g| g.geschosse.iter().find(|x| x.nr == b.nr).copied()).ok_or("die Kugel ist fort")?;
    let w = sch(&s).waffe().map_or(0.0, |w| w.v0);
    c.check((b.v.length() - w).abs() < 1.0 && b2.v.y < b.v.y - 4.5 && (b2.ort - b.ort).length() > 0.45 * w, || format!("die Kugel: {:.0} m/s, nach 0,5 s {:.1} m/s langsamer nach oben, {:.0} m weiter", b.v.length(), b.v.y - b2.v.y, (b2.ort - b.ort).length()));
    Ok(())
}

fn panzer(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, "mg5", "")?;
    in_der_hand(&mut s, 0);
    let z = s.figur.position + Vec3::new(0.0, 0.0, -40.0);
    let o = (g.ort(z.x, z.z), 0.0);
    s.panzer_dazu(Art::Leopard, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    let p = s.gefecht.as_ref().and_then(|g| g.panzer.first()).map(|p| (p.lage(&s.sim).pos, p.schaden.struktur)).ok_or("kein Leopard")?;
    let vorher = s.gefecht.as_ref().and_then(|g| g.vorfaelle.last()).map_or(0, |v| v.nr);
    let ziel = p.0 + Vec3::new(0.0, 1.2, 0.0);
    let (gier, nick) = s.ziel_auf(ziel);
    (s.kamera.yaw, s.kamera.pitch) = (gier, nick);
    lauf(&mut s, 30, &Eingabe { mg: true, ..Eingabe::default() });
    lauf(&mut s, 45, &Eingabe { mg: true, halten: true, ..Eingabe::default() });
    lauf(&mut s, 30, &Eingabe::default());
    let g2 = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    let treffer: Vec<Was> = g2.vorfaelle.iter().filter(|v| v.nr > vorher && v.panzer == Some(0)).map(|v| v.was).collect();
    let durch = treffer.iter().filter(|w| matches!(w, Was::Durchschlag)).count();
    let leo = g2.panzer.first().ok_or("kein Leopard")?;
    c.check(treffer.len() >= 5 && durch == 0, || format!("auf den Leopard: {} Treffer, {durch} durch ({treffer:?})", treffer.len()));
    // (where they met it, to the last bit: the same on every machine)
    let mut summe = 0xcbf2_9ce4_8422_2325u64;
    for v in g2.vorfaelle.iter().filter(|v| v.nr > vorher) {
        for x in [v.ort.x, v.ort.y, v.ort.z] {
            summe = (summe ^ x.to_bits()).wrapping_mul(0x0100_0000_01b3);
        }
    }
    c.note(&format!("die Garbe auf den Leopard: {} Treffer, Summe {summe:016x}", treffer.len()));
    c.check(leo.schaden.struktur == p.1 && leo.schaden.kette == [0.0, 0.0] && !g2.an, || format!("der Leopard nimmt Schaden ({:.3} statt {:.3}), seine Kette reißt, oder die Besatzungen wachen auf ({})", leo.schaden.struktur, p.1, g2.an));
    // ---- a trunk: the bullets meet it, it stands (a pine or a birch with no other trunk on the way from 12 m east of it)
    let (baum, stand) = {
        let k = s.karte.as_ref().ok_or("keine Karte")?;
        let f = s.figur.position;
        let mut nahe: Vec<Vec3> = k.gelaende.baeume.iter().filter(|b| b.art < 2).map(|b| b.ort).filter(|o| (*o - f).length() > 15.0).collect();
        nahe.sort_by(|a, b| (*a - f).length().total_cmp(&(*b - f).length()));
        let frei = |b: Vec3| {
            let von = b + Vec3::new(12.0, 0.0, 0.0);
            k.gelaende.baeume.iter().all(|x| x.ort == b || x.ort.x < b.x - 1.0 || x.ort.x > von.x + 1.0 || (x.ort.z - b.z).abs() > 1.5)
        };
        let b = nahe.into_iter().take(400).find(|b| frei(*b)).ok_or("kein Baum für sich")?;
        (b, g.ort(b.x + 12.0, b.z))
    };
    s.figur = CharacterState::new(stand + Vec3::new(0.0, 0.05, 0.0));
    lauf(&mut s, 5, &Eingabe::default());
    let vorher = s.gefecht.as_ref().and_then(|g| g.vorfaelle.last()).map_or(0, |v| v.nr);
    let gefallen = s.karte.as_ref().map_or(0, |k| k.gefallen.len());
    let (gier, nick) = s.ziel_auf(baum + Vec3::new(0.0, 1.3, 0.0));
    (s.kamera.yaw, s.kamera.pitch) = (gier, nick);
    lauf(&mut s, 30, &Eingabe { mg: true, ..Eingabe::default() });
    lauf(&mut s, 30, &Eingabe { mg: true, halten: true, ..Eingabe::default() });
    lauf(&mut s, 20, &Eingabe::default());
    let am_stamm = s.gefecht.as_ref().map_or(0, |g| g.vorfaelle.iter().filter(|v| v.nr > vorher && v.was == Was::Einschlag && (Vec3::new(v.ort.x, 0.0, v.ort.z) - Vec3::new(baum.x, 0.0, baum.z)).length() < 0.6).count());
    c.check(am_stamm >= 3 && s.karte.as_ref().map_or(0, |k| k.gefallen.len()) == gefallen, || format!("in den Stamm: {am_stamm} Einschläge, gefallen {}", s.karte.as_ref().map_or(0, |k| k.gefallen.len()) - gefallen));
    Ok(())
}

fn stadt(c: &mut Ctx) -> Result<(), String> {
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    let mut s = Spiel::neu(orte.clone(), Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), &game2_core::welt::nutzdinge_nachbau());
    game2_core::welt::nachbau(&mut s.sim, &orte);
    let arm = s.kamera.distance;
    for e in [Eingabe { waffe: Some(0), ..Eingabe::default() }, Eingabe { feuer: true, halten: true, mg: true, ..Eingabe::default() }, Eingabe { zuruecksetzen: true, nachladen: true, arbeit: true, ..Eingabe::default() }, Eingabe { zoom: 1.0, ..Eingabe::default() }] {
        lauf(&mut s, 20, &e);
    }
    c.check(s.schuetze.is_none() && s.gefecht.is_none() && !s.ich_sicht() && !s.bewaffnet(), || String::from("in der Stadt eine Waffe"));
    c.check(s.kamera.distance < arm, || String::from("in der Stadt zoomt das Mausrad nicht mehr"));
    Ok(())
}
