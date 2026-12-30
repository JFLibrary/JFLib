// tasten -- (Munster) what the keys, the mouse and a pad do where the player sits now: the few he needs at once (shown for some seconds when he
// comes to the seat) and all of them (Tab held); ecken.rs draws both.  A kind of vehicle is never asked for by its name: what it has decides.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::anhaenger::Stellung;
use game2_core::bauart::Nutzen;
use game2_core::panzer::{Panzer, Platz};
use game2_core::spiel::{Modus, Spiel};

use crate::hud::Griff;
use crate::texte::t;

/// the keys of a seat
pub struct Blatt {
    /// which seat and work it is: another one shows its first keys again
    pub rolle: String,
    pub titel: String,
    pub kurz: Vec<Griff>,
    pub alle: Vec<Griff>,
}

/// the keys 1 to n
fn ziffern(n: usize) -> &'static str {
    ["", "1", "1 2", "1 2 3", "1 2 3 4", "1 2 3 4 5", "1 … 6", "1 … 7", "1 … 8"].get(n).copied().unwrap_or("1 … 9")
}

/// what a vehicle's seats are called in the order of their keys (F1, F2, F3, ...; "" where there is none)
pub fn plaetze(p: &Panzer) -> Vec<&'static str> {
    let mut v = drei(p).to_vec();
    if p.hat_platz(Platz::Beobachter) {
        v.push("Beobachter");
    }
    v
}

/// the three every vehicle may have
fn drei(p: &Panzer) -> [&'static str; 3] {
    if p.pegasus().is_some() {
        return crate::pegasus_hud::PLAETZE;
    }
    if p.bau.lastanhaenger() {
        return ["", "", "Von außen"];
    }
    if p.flug.is_some() {
        return ["Pilot", if p.jet().is_some() { "" } else { "Waffenoffizier" }, "Von außen"];
    }
    if p.zug.is_some() {
        return ["Geschützführer", "Richtschütze", "Von außen"];
    }
    if p.bau.kran.is_some() {
        return ["Fahrer", "Kranführer", "Von außen"];
    }
    // (who has no gun to lay sees it from outside, and nobody is a commander there)
    if p.bau.gabel.is_some() || p.bau.sattel || p.zivil.is_some() {
        return ["Fahrer", "", "Von außen"];
    }
    ["Fahrer", "Richtschütze", "Kommandant"]
}

/// the pad's Y in a vehicle that swims makes it ready for the water, unless there is something at its hook or right behind it: then it is V
pub fn schwimmknopf(s: &Spiel) -> bool {
    let (Some(p), Some(g)) = (s.panzer(), s.gefecht.as_ref()) else { return false };
    let haengt = || g.panzer.iter().any(|q| !q.bau.nachlaeufer() && q.zug.as_ref().is_some_and(|z| z.an == Some(g.mein)));
    p.bau.schwimmer() && !haengt() && g.kuppelhinweis(&s.sim, None).is_none()
}

pub fn blatt(s: &Spiel) -> Blatt {
    let mut b = match s.panzer().filter(|_| s.modus == Modus::ImPanzer) {
        Some(p) => im_fahrzeug(s, p),
        None => zu_fuss(s),
    };
    // ---- what goes everywhere
    let g = s.gefecht.as_ref();
    if s.karte.is_some() {
        b.alle.push(Griff::neu("M", "Zurück", "Karte"));
    }
    match g {
        Some(g) if !g.an => b.alle.push(Griff::neu("G", "", "Gefecht beginnen")),
        // (on foot with a weapon the key reloads it)
        Some(_) if s.modus == Modus::ImPanzer || s.schuetze.as_ref().is_none_or(|w| w.waffe().is_none()) => b.alle.push(Griff::neu("R", "", "alle neu aufstellen")),
        _ => {}
    }
    b.alle.push(Griff::neu("Esc", "Start", "Pause"));
    b
}

/// ((military wave 3) what the keys do while the field glasses are up)
fn am_glas() -> Vec<Griff> {
    alloc::vec![Griff::neu("maus-rad", "kreuz-v", "8- oder 15-fach"), Griff::neu("N", "LS_drücken", "Fernglas weg")]
}

fn zu_fuss(s: &Spiel) -> Blatt {
    let waffe = s.schuetze.as_ref().and_then(|w| w.waffe());
    let mut alle = alloc::vec![Griff::neu("W A S D", "LS", "gehen"), Griff::neu("maus", "RS", "umsehen"), Griff::neu("Umschalt", "", "laufen"), Griff::neu("Strg", "RS_drücken", "knien"), Griff::neu("Z", "kreuz-u", "hinlegen, aufstehen"), Griff::neu("Leertaste", "B", "springen")];
    let ein = Griff::neu("Bild_ab", "", "gleich in ein Fahrzeug");
    let (rolle, kurz) = match (waffe, s.schuetze.as_ref()) {
        (Some(w), Some(sch)) => {
            let zielen = Griff::neu("maus-r", "LT", if w.aufschalten > 0.0 { "zielen und aufschalten" } else { "zielen" });
            let laden = Griff::neu("R", "X", if w.rueckstrahl.is_some() { "neues Rohr" } else { "nachladen" });
            alle.extend([Griff::neu("maus-l", "RT", "Feuer"), zielen.clone(), laden.clone(), Griff::neu("B", "", "Feuerart")]);
            if sch.klappvisier().is_some() {
                alle.push(Griff::neu("maus-rad", "", "beim Zielen: Entfernung"));
            } else if w.visiere.len() > 1 {
                alle.push(Griff::neu("maus-rad", "", "beim Zielen: anderes Visier"));
            }
            (format!("waffe {}", w.datei), alloc::vec![zielen, laden, Griff::neu("B", "", "Feuerart")])
        }
        _ => (String::from("hand"), alloc::vec![ein.clone(), Griff::neu("Umschalt", "", "laufen"), Griff::neu("Strg", "RS_drücken", "knien"), Griff::neu("Z", "kreuz-u", "hinlegen, aufstehen")]),
    };
    if s.schuetze.is_some() {
        alle.push(Griff::neu("1 2 3", "Y", "Waffe wechseln"));
        alle.push(Griff::neu("4 5", "", "Granate werfen"));
        alle.push(Griff::neu("F1 F3", "", "Sicht: Auge, Schulter"));
    }
    let (mut rolle, mut kurz) = (rolle, kurz);
    // (the hand control of a drone: its keys only)
    if let Some(g) = s.gesteuerte() {
        let (kurz, alle) = crate::drohnen_hud::griffe(g);
        return Blatt { rolle: format!("drohne {}", g.art().name), titel: t(g.art().name), kurz, alle };
    }
    // (both hands on a box: what they do with it, nothing else)
    if let Some(d) = s.getragene() {
        let kurz = if s.drohnen.vorschau.is_some() {
            alloc::vec![Griff::neu("maus-l", "RT", "aufstellen"), Griff::neu("maus-rad", "", "drehen"), Griff::neu("maus-r", "LT", "Umriss weg")]
        } else {
            alloc::vec![Griff::neu("maus-l", "RT", "Platz zeigen"), Griff::neu("E", "A", "abstellen, einladen")]
        };
        let mut alle = alloc::vec![Griff::neu("W A S D", "LS", "gehen"), Griff::neu("maus", "RS", "umsehen"), Griff::neu("Strg", "RS_drücken", "knien")];
        alle.extend(kurz.iter().cloned());
        alle.push(Griff::wort(t("Mit der Kiste in den Händen geht kein Rennen und keine Waffe.")));
        return Blatt { rolle: format!("kiste {}", s.drohnen.vorschau.is_some()), titel: t(d.name), kurz, alle };
    }
    if s.glas.gewollt {
        (rolle, kurz) = (String::from("fernglas"), am_glas());
        alle.extend(kurz.iter().cloned());
        alle.push(Griff::wort(t("Kniend und liegend ist das Fernglas ruhiger.")));
    } else {
        alle.push(Griff::neu("N", "LS_drücken", "Fernglas"));
    }
    alle.push(Griff::neu("E", "A", "einsteigen, benutzen"));
    alle.push(ein);
    Blatt { rolle, titel: t("Zu Fuß"), kurz, alle }
}

fn im_fahrzeug(s: &Spiel, p: &Panzer) -> Blatt {
    let platz = p.platz;
    let luft = p.flug.as_ref().is_some_and(|f| f.luft);
    let jet = p.jet();
    let aussen = platz == Platz::Kommandant;
    let raus = Griff::neu("E", "A", "aussteigen");
    let umsehen = Griff::neu("maus", "RS", "umsehen");
    let feuer = Griff::neu("maus-l", "RB", "Feuer");
    let zoom = Griff::neu("maus-rad", "kreuz-v", "Zoom");
    let viele = p.waffen.len() > 1;
    let mut titel = t(plaetze(p).get(platz.nr()).copied().unwrap_or(""));
    let mut art = "";
    let mut kurz: Vec<Griff>;
    let mut alle: Vec<Griff> = Vec::new();
    let mut nebel = true;
    if let Some((_, k)) = p.pegasus() {
        nebel = platz != Platz::Richtschuetze && !k.bahn.an;
        if platz == Platz::Richtschuetze {
            kurz = alloc::vec![Griff::neu("W S", "", "Fund wählen"), Griff::neu("maus-l", "RB", "halten: abhören"), Griff::neu("1 2 3", "", "benennen"), Griff::neu("B", "", "auf die Karte")];
            alle.extend(kurz.iter().cloned());
            alle.extend([Griff::neu("T", "LS_drücken", if game2_core::awacs::gehoer(p.bau.art).radar { "Funk, Radar, Luftziele" } else { "Funk, Radar" }), Griff::neu("A D", "", "Himmelsviertel"), Griff::neu("V", "Y", "Kreis, Rennbahn"), Griff::neu("F2", "", "nächstes Pult")]);
        } else if p.kreist() {
            art = " kreist";
            titel = t("Autopilot");
            kurz = alloc::vec![Griff::neu("V", "Y", "selbst fliegen"), Griff::neu("F2", "X", "ans Pult")];
            alle.extend([Griff::neu("W S", "RT LT", "Höhe"), Griff::neu("A D", "LS", "Radius"), umsehen]);
            alle.extend(kurz.iter().cloned());
            alle.push(Griff::neu("M", "Zurück", "den Kreis auf die Karte setzen"));
        } else {
            kurz = fliegen();
            kurz.push(Griff::neu("V", "Y", "Autopilot"));
            alle.extend(kurz.iter().cloned());
            alle.extend([Griff::neu("Leertaste", "B", "bremsen"), Griff::neu("T", "LS_drücken", "Fahrwerk; am Boden Tür und Treppe"), Griff::neu("B", "", "Anflughilfe"), Griff::neu("maus-r", "LB", "umsehen"), Griff::neu("E", "A", "aufstehen")]);
        }
    } else if let Some(j) = jet {
        if p.laderaum().is_some() && luft {
            art = " luft";
            kurz = fliegen();
            kurz.push(Griff::neu("V", "Y", "Rampe"));
            alle.extend(kurz.iter().cloned());
            alle.extend([Griff::neu("maus-l", "RB", "Last abwerfen, gehalten: alle nacheinander"), Griff::neu("Leertaste", "B", "bremsen"), Griff::neu("T", "LS_drücken", "Fahrwerk"), Griff::neu("B", "", "Anflughilfe")]);
        } else if j.schweben {
            art = " schwebt";
            kurz = alloc::vec![
                Griff::neu("Leertaste", "B", "steigen"),
                Griff::neu("Umschalt", "LB", "sinken"),
                Griff::neu("W S", "RT LT", "vor, zurück"),
                Griff::neu("A D", "LS", "seitwärts"),
                Griff::neu("V", "Y", "weiterfliegen"),
            ];
            alle.extend(kurz.iter().cloned());
            alle.extend([Griff::neu("maus", "RS", "wohin die Nase zeigt"), feuer, Griff::neu("T", "LS_drücken", "Fahrwerk; am Boden Haube")]);
        } else {
            kurz = fliegen();
            if !p.waffen.is_empty() {
                kurz.push(feuer);
            }
            alle.extend(kurz.iter().cloned());
            alle.push(Griff::neu("Leertaste", "B", "bremsen"));
            alle.push(Griff::neu("T", "LS_drücken", if p.waffen.is_empty() { "Fahrwerk; am Boden Rampe und Türen" } else { "Fahrwerk; am Boden Haube" }));
            alle.push(Griff::neu("B", "", "Anflughilfe"));
            if j.w.schwebt {
                alle.push(Griff::neu("V", "Y", "schweben"));
            } else if j.schirm_da {
                alle.push(Griff::neu("V", "Y", "Bremsschirm"));
            }
            if !luft {
                kurz.push(raus.clone());
            }
        }
        // (hanging on the nozzle the pad's LB lets it down)
        alle.extend([Griff::neu("maus-r", if j.schweben { "" } else { "LB" }, "umsehen"), if luft { Griff::neu("E", "A", "zweimal: Schleudersitz") } else { raus }]);
        if luft && p.waffen.is_empty() {
            alle.pop();
        }
    } else if p.flug.is_some() {
        if platz == Platz::Richtschuetze {
            kurz = alloc::vec![Griff::neu("W A S D", "LS", "Visier"), feuer, zoom];
            alle.extend(kurz.iter().cloned());
            alle.extend([Griff::neu("Leertaste", "B", "steigen"), Griff::neu("Umschalt", "LB", "sinken")]);
        } else {
            kurz = alloc::vec![Griff::neu("Leertaste", "B", "steigen"), Griff::neu("Umschalt", "LB", "sinken"), Griff::neu("W S", "RT LT", "vor, zurück"), Griff::neu("A D", "LS", "drehen")];
            alle.extend(kurz.iter().cloned());
            alle.extend([Griff::neu("maus", "RS", "zielen"), feuer]);
        }
        alle.push(raus);
        if s.gefecht.as_ref().is_some_and(|g| g.an) {
            alle.push(Griff::wort(t("Unter 20 m entdeckt der Gegner einen erst aus der Nähe.")));
        }
    } else if let Some(z) = &p.zug {
        art = match (z.an.is_some(), z.stellung) {
            _ if p.bau.lastanhaenger() => " pritsche",
            (true, _) => " haken",
            (_, Stellung::Feuer) => " feuer",
            (_, Stellung::Fahrt) => " fahrt",
            _ => " wechselt",
        };
        let weg = Griff::neu("E", "A", "weggehen");
        kurz = match art {
            " pritsche" => {
                let tief = p.tief.is_some();
                let mut v = if tief { crate::slt_hud::tasten(s, p) } else { alloc::vec![Griff::neu("T", "LS_drücken", "Bordwände")] };
                if z.an.is_some() {
                    v.push(Griff::neu("V", "Y", if tief { "absatteln" } else { "abhängen" }));
                }
                v
            }
            " haken" => alloc::vec![Griff::neu("V", "Y", "abhängen")],
            " feuer" if platz == Platz::Richtschuetze => geschuetz(p),
            " feuer" => alloc::vec![Griff::neu("B", "", "Feuerleitkarte"), Griff::neu("A D", "LS", "das Geschütz drehen"), Griff::neu("T", "LS_drücken", "fahrbereit machen")],
            " fahrt" => alloc::vec![Griff::neu("T", "LS_drücken", "in Stellung gehen"), Griff::neu("A D", "LS", "das Geschütz drehen")],
            _ => Vec::new(),
        };
        if platz != Platz::Richtschuetze || art != " feuer" {
            kurz.push(weg.clone());
            alle.extend(kurz.iter().cloned());
            alle.push(umsehen);
        } else {
            alle.extend(kurz.iter().cloned());
            alle.extend(auf_fund(s, p));
            alle.push(weg);
        }
        if z.an.is_none() && matches!(art, " pritsche" | " fahrt") {
            alle.push(Griff::wort(t(if p.tief.is_some() { "Zum Aufsatteln mit der Zugmaschine rückwärts darunterfahren, dann V." } else { "Zum Anhängen mit einem Lkw davor fahren, dann V." })));
        }
    } else if let Some(f) = &p.zivil {
        // (a civil car: gefahren.rs)
        art = if p.arbeitet { " arm" } else { " zivil" };
        if p.arbeitet {
            titel = t(arbeit(p)[1]);
            kurz = alloc::vec![Griff::neu("W S", "RT LT", if p.arme().len() > 1 { "das gewählte Gelenk" } else { arbeit(p)[0] })];
            if p.arme().len() > 1 {
                kurz.push(Griff::neu(ziffern(p.arme().len()), "kreuz-h", "Gelenk wählen"));
            }
            kurz.extend([Griff::neu("B", "", "fahren"), umsehen]);
            alle.extend(kurz.iter().cloned());
        } else {
            kurz = alloc::vec![Griff::neu("W A S D", "RT LT LS", "fahren"), Griff::neu("X", "RS_drücken", if f.licht { "Licht aus" } else { "Licht an" }), Griff::neu("H", "", "hupen")];
            alle.extend(kurz.iter().cloned());
            alle.extend([umsehen, Griff::neu("Leertaste", "B", "bremsen")]);
            if !p.arme().is_empty() {
                kurz.push(Griff::neu("B", "", arbeit(p)[0]));
                alle.push(Griff::neu("B", "", arbeit(p)[0]));
            }
        }
        kurz.push(raus.clone());
        alle.push(raus);
        if p.bau.gelenke.iter().any(|g| g.nutzen == Nutzen::Auf) {
            alle.push(Griff::neu("T", "LS_drücken", "Türen und Klappen"));
        }
    } else if p.arbeitet {
        art = " arm";
        titel = t(if p.bau.gabel.is_some() { "Gabel" } else { "Am Arm" });
        kurz = if p.bau.gabel.is_some() {
            alloc::vec![Griff::neu("W S", "RT LT", "das gewählte Gelenk"), Griff::neu("A D", "LS", "Gabel zur Seite"), Griff::neu("1", "", "heben"), Griff::neu("2", "", "neigen"), Griff::neu("3", "", "Zinken"), Griff::neu("B", "", "wieder fahren")]
        } else {
            alloc::vec![Griff::neu("W S", "RT LT", "das gewählte Gelenk"), Griff::neu("A D", "LS", "drehen"), Griff::neu(ziffern(p.arme().len()), "kreuz-h", "Gelenk wählen"), Griff::neu("B", "", "wieder fahren")]
        };
        alle.extend(kurz.iter().cloned());
        alle.push(umsehen);
    } else if p.bau.kran.is_some() && (platz == Platz::Richtschuetze || p.am_kranhebel()) {
        (art, kurz, alle) = crate::kran_hud::tasten(p);
        alle.extend([umsehen, raus]);
    } else if platz == Platz::Richtschuetze {
        if p.bau.w.haubitze {
            kurz = geschuetz(p);
            alle.extend(kurz.iter().cloned());
            alle.extend(auf_fund(s, p));
        } else {
            kurz = alloc::vec![Griff::neu("W A S D", "LS", "zielen")];
            if !p.waffen.is_empty() {
                kurz.push(feuer);
            }
            if p.bau.w.mg_vorrat > 0 {
                kurz.push(Griff::neu("maus-r", "LB", "Turm-MG"));
            }
            kurz.push(zoom);
            alle.extend(kurz.iter().cloned());
            alle.extend(p.mast.as_ref().map(|m| Griff::neu("B", "kreuz-h", if m.gewollt { "Mast einfahren" } else { "Mast ausfahren" })));
        }
        alle.push(raus);
    } else {
        kurz = alloc::vec![Griff::neu("W A S D", "RT LT LS", "fahren"), umsehen];
        if platz == Platz::Fahrer && p.bau.bug_mg.is_some() {
            kurz.push(Griff::neu("maus-r", "LB", "Bug-MG"));
        }
        let mast = p.mast.as_ref().map(|m| Griff::neu("B", "kreuz-h", if m.gewollt { "Mast einfahren" } else { "Mast ausfahren" }));
        if let Some(m) = mast.clone().filter(|_| platz == Platz::Beobachter) {
            art = if p.mast_haelt() { " mast" } else { " kopf" };
            kurz = alloc::vec![m, Griff::neu("maus", "RS", "Kopf schwenken"), zoom, Griff::neu("N", "LS_drücken", "Wärmebild"), Griff::neu("W A S D", "RT LT LS", "fahren")];
        } else if platz == Platz::Beobachter {
            if s.glas.gewollt {
                art = " fernglas";
                kurz = am_glas();
                kurz.insert(0, Griff::neu("W A S D", "RT LT LS", "fahren"));
            } else {
                kurz.push(Griff::neu("N", "LS_drücken", "Fernglas"));
            }
        }
        kurz.extend(mast.filter(|_| platz != Platz::Beobachter));
        // (it swims: other keys come first)
        if p.bau.schwimmer() && platz != Platz::Beobachter {
            let treibt = p.treibt();
            if treibt {
                art = " schwimmt";
                kurz[0] = Griff::neu("W A S D", "RT LT LS", "schwimmen");
            }
            if !p.schwimmen.bereit || !treibt {
                kurz.push(Griff::neu("Z", if schwimmknopf(s) { "Y" } else { "" }, if p.schwimmen.bereit { "wieder fahrbereit machen" } else { "schwimmbereit machen" }));
            }
        }
        kurz.push(raus);
        alle.extend(kurz.iter().cloned());
        alle.push(Griff::neu("Leertaste", "B", "bremsen"));
        if platz == Platz::Fahrer && p.bau.bug_mg.is_some() {
            alle.push(Griff::neu("maus-rad", "kreuz-v", "Zielfernrohr des MGs"));
        }
        if p.bau.gabel.is_some() {
            kurz.insert(2, Griff::neu("B", "", "Gabel bewegen"));
            alle.push(Griff::neu("B", "", "Gabel bewegen"));
        } else if !p.arme().is_empty() && !p.bau.w.haubitze {
            alle.push(Griff::neu("B", "", "am Arm arbeiten"));
        }
        if p.bau.kran.is_some() {
            kurz.insert(2, Griff::neu("B", if p.hubarm.is_some() && !p.kran_haelt() { "" } else { "RS_drücken" }, if p.kran_haelt() { "einpacken" } else { "Stützen ausfahren" }));
            alle.push(kurz[2].clone());
        }
        let ponton = p.ponton.as_ref();
        if ponton.is_some_and(|q| q.schwimmt) {
            art = " schwimmt";
            kurz = alloc::vec![Griff::neu("W A S D", "RT LT LS", "fahren, drehen"), Griff::neu("Umschalt A D", "", "seitwärts"), Griff::neu("B", "", "Schwimmkörper"), Griff::neu("V", "Y", "koppeln, lösen"), Griff::neu("T", "LS_drücken", "Rampen")];
            if p.bau.ponton.as_ref().is_some_and(|a| a.boot) {
                art = " boot";
                kurz.remove(2);
                kurz[2] = Griff::neu("V", "Y", "Glied fassen, lösen");
            }
            alle.splice(..1, kurz.iter().cloned());
        }
        if p.bau.ladegestell.is_some() {
            kurz.insert(1, Griff::neu("B", "", "Glied ab- und aufladen"));
            alle.push(Griff::neu("B", "", "Glied ab- und aufladen"));
        }
        if p.bau.ladegestell.is_some() || p.bau.ponton.as_ref().is_some_and(|a| a.boot) {
            alle.extend([Griff::neu("1", "", "Fähre bauen lassen"), Griff::neu("2", "", "Fähre abbauen lassen")]);
        } else if ponton.is_some() {
            alle.extend([Griff::neu("1", "", "Brücke bauen lassen"), Griff::neu("2", "", "Brücke abbauen lassen")]);
        }
        if let Some((wie, k, v)) = crate::container_hud::tasten(s, p) {
            if wie.is_empty() {
                kurz.splice(2..2, k);
            } else {
                (art, kurz) = (wie, k);
            }
            alle.extend(v);
        }
        // (abschlepp_hud.rs) the recovery lorry's lift arm, its winch
        let bergen = crate::abschlepp_hud::tasten(s);
        for (k, g) in bergen.iter().take(2).enumerate() {
            kurz.insert(2 + k, g.clone());
        }
        alle.extend(bergen);
        if p.raeumt() {
            alle.push(Griff::neu("V", "Y", "halten: Räumschnur"));
        }
        if (p.bau.seil.is_some() || p.bau.haken.is_some()) && p.hubarm.is_none() {
            alle.push(Griff::neu("V", if schwimmknopf(s) { "" } else { "Y" }, if p.bau.sattel { "aufsatteln, absatteln" } else { "anhängen, abhängen" }));
        }
        let mut tief = crate::slt_hud::tasten(s, p);
        let sani = crate::sanitaet_hud::tasten(s, p);
        kurz.splice(2..2, sani.iter().cloned());
        if tief.is_empty() {
            tief = sani;
        }
        let rampen = tief.iter().any(|g| g.tasten == "T");
        // (on a low-loader's deck the key is for the chains, whatever it does elsewhere)
        for l in [&mut kurz, &mut alle] {
            l.retain(|g| !tief.iter().any(|x| x.tasten == g.tasten));
        }
        alle.extend(tief);
        if p.bau.bruecke.is_some() {
            alle.push(Griff::neu("V", "Y", "Brücke ablegen, aufnehmen"));
        }
        if p.bau.w.haubitze {
            alle.push(Griff::neu("B", "", "Feuerleitkarte"));
        }
        if p.bau.gelenke.iter().any(|g| g.nutzen == Nutzen::Auf) && !rampen && !ponton.is_some_and(|q| q.schwimmt) && p.hubarm.is_none() {
            // (the observer's stick is for the field glasses)
            alle.push(Griff::neu("T", if platz == Platz::Beobachter { "" } else { "LS_drücken" }, "Türen und Luken"));
        }
    }
    // ---- what of it every seat has
    if viele && !p.arbeitet && (platz == Platz::Richtschuetze || p.flug.is_some()) {
        alle.push(Griff::neu(ziffern(p.waffen.len()), "kreuz-h", "Waffe wechseln"));
    }
    if p.nebel > 0 && nebel && (!p.bau.nebel.is_empty() || jet.is_some()) {
        alle.push(Griff::neu("X", "RS_drücken", if jet.is_some() { "Täuschkörper" } else { "Nebel" }));
    }
    if aussen && p.flug.is_none() {
        alle.push(Griff::neu("maus-rad", "kreuz-v", "Abstand"));
    }
    let sitze: Vec<usize> = plaetze(p).iter().enumerate().filter(|(_, n)| !n.is_empty()).map(|(i, _)| i).collect();
    if let Some(k) = match sitze.as_slice() {
        [0, 1, 2, 3] => Some("F1 F2 F3 F4"),
        [0, 1, 2] => Some("F1 F2 F3"),
        [0, 2] => Some("F1 F3"),
        _ => None,
    } {
        alle.push(Griff::neu(k, "X", "Platz wechseln"));
    }
    if aussen && !luft && s.gefecht.as_ref().is_some_and(|g| g.panzer.len() > 1) {
        alle.push(Griff::neu("Bild_auf Bild_ab", "", "anderes Fahrzeug"));
    }
    Blatt { rolle: format!("{} {}{art}", p.bau.art.nr(), platz.nr()), titel: format!("{}  ·  {titel}", t(p.bau.art.name())), kurz, alle }
}

/// what moves on a civil car while one works with it: [what its key says, the sheet's title, the title above its joints]; an arm is only what has a boom
pub fn arbeit(p: &Panzer) -> [&'static str; 3] {
    let da = |n: &str| p.arme().iter().any(|&k| p.bau.gelenke[k].name == n);
    // (the first that fits: a crane has its supports, a wheeled excavator its blade besides the boom)
    for (n, w) in [
        ("ausleger", ["am Arm arbeiten", "Am Arm", "Arm"]),
        ("mulde", ["Mulde kippen", "Mulde", "Mulde"]),
        ("schaufel", ["Schaufel bewegen", "Schaufel", "Schaufel"]),
        ("schild", ["Schild bewegen", "Schild", "Schild"]),
        ("gabel", ["Gabel bewegen", "Gabel", "Gabel"]),
        ("schneidwerk", ["Schneidwerk bewegen", "Schneidwerk", "Schneidwerk"]),
        ("rahmen", ["Hubwerk bewegen", "Hubwerk", "Hubwerk"]),
        ("trommel", ["Trommel drehen", "Trommel", "Trommel"]),
        ("stuetzen", ["Stützen bewegen", "Stützen", "Stützen"]),
    ] {
        if da(n) {
            return w;
        }
    }
    ["", "", ""]
}

/// a civil car's joint as one reads it
pub fn arbeitsgelenk(p: &Panzer, k: usize) -> &'static str {
    match p.bau.gelenke[k].name.as_str() {
        "oberwagen" => "Oberwagen drehen",
        "ausleger" => "Ausleger",
        "stiel" => "Stiel",
        "loeffel" => "Löffel",
        "kran" => "Teleskop",
        "stuetzen" => "Stützen",
        "mulde" => "Mulde",
        "hubarm" => "Hubarm",
        "schaufel" => "Schaufel",
        "schild" => "Schild",
        "mast" => "Mast neigen",
        "gabel" => "Gabel heben",
        "rahmen" => "Hubwerk",
        "schneidwerk" => "Schneidwerk",
        "trommel" => "Trommel",
        // (a combine's pipe that empties its tank; what a bulldozer drags through the ground)
        "rohr" if arbeit(p)[2] == "Schild" => "Aufreißer",
        "rohr" => "Abtankrohr",
        _ => "",
    }
}

/// a plane's stick and throttle
fn fliegen() -> Vec<Griff> {
    alloc::vec![Griff::neu("maus", "RS", "wohin es fliegt"), Griff::neu("W S", "RT LT", "Schub"), Griff::neu("A D", "LS", "rollen")]
}

/// a howitzer's gunner, at the barrel or over the map
fn geschuetz(p: &Panzer) -> Vec<Griff> {
    let karte = p.feuerleit.is_some();
    alloc::vec![
        Griff::neu("maus-l", "RB", "Feuer"),
        Griff::neu("W A S D", "LS", if karte { "Ziel verschieben" } else { "Rohr richten" }),
        Griff::neu("maus-rad", "kreuz-v", "Zoom"),
        Griff::neu("B", "", if karte { "Karte schließen" } else { "Feuerleitkarte" }),
    ]
}

/// (over the map) the digits lay it on what the scouting planes found
fn auf_fund(s: &Spiel, p: &Panzer) -> Option<Griff> {
    let n = crate::pegasus_hud::ziffern(s);
    (p.feuerleit.is_some() && n > 0).then(|| Griff::neu(ziffern(n), "", "auf einen Fund richten"))
}
