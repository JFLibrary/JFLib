// texte -- the window's texts (German, their own keys; the English column in locales/ui.tsv) and the story's: what the group
// "menu" checks (every text in the catalogue, its characters in the app's fonts)
//
//   t(s)        a text of the window in the current language (ui::i18n::t)
//   fuell(s, w) a text with its "{}" filled in order
//   geld(p)     money as the HUD shows it: "3,50 M" in German, "3.50 M" in English
//   FENSTER     every text the window shows itself (menus, HUD, hints of the core)

use alloc::string::String;
use alloc::vec::Vec;

/// the app's catalogue for texts that are not 'static (the story's, read from files)
static KATALOG: rt::sync::SpinLock<Option<ui::i18n::Catalog>> = rt::sync::SpinLock::new(None);

/// the catalogue's text
pub const UI_TSV: &str = include_str!("locales/ui.tsv");

/// a text in the current language (the German text when the catalogue lacks it)
pub fn t(s: &str) -> String {
    let mut k = KATALOG.lock();
    if k.is_none() {
        *k = Some(ui::i18n::Catalog::from_tsv(UI_TSV));
    }
    match k.as_ref() {
        Some(c) => String::from(c.tr(s)),
        None => String::from(s),
    }
}

/// "{}" filled in order
pub fn fuell(s: &str, werte: &[String]) -> String {
    let mut out = String::new();
    let mut rest = s;
    let mut i = 0;
    while let Some(k) = rest.find("{}") {
        out.push_str(&rest[..k]);
        out.push_str(werte.get(i).map_or("", |w| w.as_str()));
        i += 1;
        rest = &rest[k + 2..];
    }
    out.push_str(rest);
    out
}

/// a translated text with its values; money in the values ("3,50 M") follows the language's decimal sign
pub fn meldung(text: &str, werte: &[String]) -> String {
    let en = ui::i18n::language_code() != "de";
    let w: Vec<String> = werte.iter().map(|v| if en && v.ends_with(" M") { v.replace(',', ".") } else { v.clone() }).collect();
    let w: Vec<String> = w.iter().map(|v| t(v)).collect();
    fuell(&t(text), &w)
}

/// money: Pfennig as "M,PP M" (English "M.PP M")
pub fn geld(p: i64) -> String {
    let sep = if ui::i18n::language_code() == "de" { ',' } else { '.' };
    alloc::format!("{} M", game::story::format_money(p, sep))
}

/// the window's own texts and the hints of game2_core
pub const FENSTER: &[&str] = &[
    // (experiment) the tanks
    "W A S D: Ziel verschieben  ·  linke Maustaste: Feuer  ·  Mausrad: Zoom  ·  B: Karte schließen",
    "In die PzH 2000 steigen",
    "PzH 2000",
    "In den Gepard steigen",
    "Gepard",
    "In die Mi-28N steigen",
    "Mi-28N",
    "In die Mi-24 steigen",
    "Mi-24",
    "In den BMP-3 steigen",
    "BMP-3",
    "Die Besatzung des Bergepanzers repariert …",
    "Munition wird aufgefüllt …",
    "Fertig: weiter geht es.",
    "In den LKW steigen",
    "LKW HX",
    "Die Brücke liegt nicht auf: beide Enden brauchen festen Boden.",
    "Dort trägt nichts die Brücke.",
    "Zum Aufnehmen gerade und dicht vor ein Ende der Brücke fahren.",
    "Der Arm fährt zur Brücke …",
    "Zum Ablegen erst anhalten.",
    "Abgebrochen.",
    "Die Brücke fährt aus …",
    "In den Apache steigen",
    "AH-64E Apache",
    "In den HMMWV steigen",
    "HMMWV",
    "In den Skyranger steigen",
    "Skyranger 35",
    "In den Wolf steigen",
    "Wolf",
    "In den Tigre HAD steigen",
    "Tigre HAD",
    "In den UH Tiger steigen",
    "UH Tiger",
    "In den T-90M steigen",
    "T-90M",
    "Die Brücke liegt.",
    "Erst den Arm ganz ablegen: beide Enden der Brücke müssen aufliegen.",
    "Zum Aufnehmen mit ausgefahrenem Arm an die Brücke fahren.",
    "Brücke aufgenommen.",
    "Das Seil ist gerissen.",
    "Zum Anhängen näher heranfahren.",
    "Angehängt. Langsam anfahren.",
    "Abgehängt.",
    "V: Brücke ablegen, aufnehmen",
    "V: anhängen, abhängen",
    "B: am Arm arbeiten",
    "W S: das gewählte Gelenk  ·  A D: drehen  ·  1 bis 9: Gelenk wählen  ·  B: wieder fahren",
    "B: Feuerleitkarte",
    "X: Nebel ({})",
    "richtet ...",
    "gerichtet",
    "{} m  ·  Flugzeit {} s",
    "In den Boxer steigen",
    "Boxer",
    "Treffer auf {} m: +{}",
    "weitester Treffer: {} m",
    "{} Treffer  ·  {} Punkte",
    "Schießbahn 7",
    "Alle Fahrzeuge stehen wieder auf dem Platz.",
    "Das Gefecht beginnt: Die anderen kommen von Norden.",
    "Das Gefecht ist vorbei: Rot hat gewonnen. R stellt alle wieder auf.",
    "Das Gefecht ist vorbei: Blau hat gewonnen. R stellt alle wieder auf.",
    "Der Übungsplatz wird geladen …",
    "Truppenübungsplatz Munster",
    "In den Puma steigen",
    "Puma",
    "{} Reifen platt",
    "T: Türen und Luken",
    "1 bis {}: Waffe",
    "W S: vor, zurück  ·  A D: drehen  ·  Leertaste: steigen  ·  Umschalt: sinken  ·  Maus: zielen  ·  linke Maustaste: Feuer  ·  E: aussteigen",
    "W A S D: Visier  ·  linke Maustaste: Feuer  ·  Mausrad: Zoom  ·  Leertaste, Umschalt: steigen, sinken",
    "erfasst ...",
    "Ziel erfasst",
    "Leertaste: abheben",
    "Der Rotor läuft hoch.",
    "Höher geht es nicht.",
    "Sinkt zu schnell!",
    "Heckrotor ausgefallen! Schnell fliegen oder landen.",
    "Kein Antrieb! Kurz über dem Boden hochziehen.",
    "Rotor berührt etwas!",
    "Von außen",
    "Waffenoffizier",
    "Pilot",
    "Erst landen.",
    "In die Ka-52 steigen",
    "Ka-52",
    "Cockpit",
    "Heckrotor",
    "Rotorkopf",
    "Schturm",
    "Wichr",
    "Ataka",
    "Hellfire",
    "HOT 3",
    "TOW",
    "Spike",
    "Raketen",
    "MG5",
    "12,7-mm-MG",
    "12,7-mm-Bordkanone",
    "30-mm-Bordkanone",
    "35-mm-Flak",
    "2 x 35-mm-Flak",
    "100-mm-Kanone",
    "25-mm-Maschinenkanone",
    "30-mm-Maschinenkanone",
    "155-mm-Haubitze",
    "125-mm-Kanone",
    "Sprenggranate",
    "Splitter",
    "In den Sherman steigen",
    "In den Leopard 2 steigen",
    "In den Abrams steigen",
    "76-mm-Kanone",
    "120-mm-Kanone",
    "zerstört",
    "W A S D: fahren  ·  Maus: umsehen  ·  E: aussteigen",
    "Das Gefecht beginnt: Die anderen Panzer sind irgendwo in der Stadt.",
    "Das Gefecht beginnt. Steigen Sie in einen Panzer, oder sehen Sie zu.",
    "Das Gefecht ist vorbei: Tiger und Leopard haben gewonnen. R stellt alle Panzer wieder auf.",
    "Das Gefecht ist vorbei: Sherman und Abrams haben gewonnen. R stellt alle Panzer wieder auf.",
    "Alle Panzer stehen wieder auf dem Markt.",
    "{}: ausgebrannt",
    "{}: außer Gefecht",
    "E: aussteigen  ·  R: alle Panzer neu aufstellen",
    "Feuer! Die Besatzung löscht.",
    "Feuer! Nichts mehr zum Löschen da.",
    "Linke Kette gerissen",
    "Rechte Kette gerissen",
    "wird geflickt, {} s",
    "{} ausgefallen",
    "Bereitschaftsmunition abgebrannt, Nachladen dauert länger",
    "Zum Flicken anhalten.",
    "G: Gefecht beginnen",
    "Gefecht: {} gegen {}  ·  R: alle neu aufstellen",
    "Abgeprallt",
    "Nicht durchschlagen",
    "Kette getroffen",
    "Durchschlag",
    "Wir sind getroffen",
    "brennt aus",
    "außer Gefecht",
    "Kette gerissen",
    "Motor",
    "Getriebe",
    "Kraftstofftank",
    "Munition",
    "Turmdrehkranz",
    "Kanone",
    "Zieloptik",
    "In den Tiger steigen",
    "Fahrer",
    "Richtschütze",
    "Kommandant",
    "8,8-cm-Kanone",
    "Turm-MG",
    "Bug-MG",
    "bereit",
    "leer",
    "lädt, {} s",
    "neuer Gurt, {} s",
    "Maus: umsehen und zielen  ·  rechte Maustaste: Bug-MG  ·  Mausrad: durch das Zielfernrohr des MGs  ·  E: aussteigen",
    "W A S D: Kanone richten  ·  linke Maustaste: Kanone  ·  rechte Maustaste: Turm-MG  ·  Mausrad: Zoom",
    "Maus: umsehen  ·  Mausrad: Abstand  ·  W A S D: fahren  ·  E: aussteigen",
    "Im Panzer: F1 Fahrer, F2 Richtschütze, F3 Kommandant, W A S D fahren (beim Richtschützen: die Kanone richten), linke Maustaste Kanone, rechte Maustaste MG, Mausrad Zoom, G Gefecht beginnen, R Panzer neu aufstellen, E aussteigen",
    "Spiel 2",
    "Eine Kleinstadt im Sommer 1912",
    "Neues Spiel",
    "Spiel laden",
    "Beenden",
    "Weiterspielen",
    "Speichern",
    "Laden",
    "Hauptmenü",
    "Pause",
    "Gespeichert.",
    "Geladen.",
    "Kein Spielstand.",
    "Der Spielstand lässt sich nicht lesen.",
    "Die Stadt wird geladen …",
    "Gerbersheim wird geladen …",
    "Ohne gebackene Welt: der Nachbau aus Kisten (python apps/game2/tools/welt.py)",
    "W A S D gehen, Umschalt laufen, Leertaste springen, Maus oder Pfeile: umsehen, E benutzen, Esc Pause",
    "Im Wagen: W Gas, S Bremse und rückwärts, A D lenken, Leertaste Handbremse, H Hupe, E aussteigen",
    "Weiter",
    // (wave 5) the volumes
    "Maus",
    "Lautstärke",
    "Umgebung",
    "Geräusche",
    "stumm",
    "{} km/h",
    "Gang {}",
    "rückwärts",
    "Leerlauf",
    // game2_core: hints, messages
    "Werkstatt aufschließen",
    "Tür öffnen",
    "Tür schließen",
    "Einsteigen",
    "Aussteigen",
    "Mit Herrn Hagedorn sprechen",
    "Mit Kutscher Lindner sprechen",
    "Ansprechen",
    "Werkbank benutzen",
    "Schubladen durchsuchen",
    "Kassenbuch lesen",
    "Sie schließen die Werkstatt auf.",
    "Abgeschlossen.",
    "Die Tür lässt sich nicht schließen, solange jemand in ihr steht.",
    "Erst anhalten.",
    "Hier kann man nicht aussteigen.",
    "Das geht nicht.",
    "Neuer Auftrag: {}",
    "Auftrag erledigt: {}",
    "Sie erhalten {}.",
    "Sie zahlen {}.",
    "Erhalten: {}",
    // (wave 5) the workshop's bench (its devices, parts and customers: geraete.rs Daten::texte)
    "Den Zettel lesen",
    "Schrauben, Federn, Räder und Zeiger, alles fein sortiert.",
    "Hand",
    "Schraubenzieher",
    "Pinzette",
    "Zange",
    "Pinsel",
    "Schubladen",
    "Aufziehen",
    "Aufstehen",
    "mit der Hand",
    "mit dem Schraubenzieher",
    "mit der Pinzette",
    "mit der Zange",
    "mit dem Pinsel",
    "herausnehmen",
    "einsetzen",
    "abbürsten",
    "Neues Teil aus den Schubladen",
    "Dieses Teil nehmen",
    "Gesucht: {}",
    "Dafür braucht es: {}",
    "Darüber liegt noch: {}",
    "Erst gehört an seinen Platz: {}",
    "Hier gehört ein neues Teil hin. Es liegt in den Schubladen.",
    "Es fehlt kein neues Teil.",
    "So läuft es nicht an: Es ist noch nicht alles heil und an seinem Platz.",
    "Alles ist heil und an seinem Platz. Jetzt aufziehen!",
    "Dieses Teil passt nicht. Die Maße stehen auf den Zetteln.",
    "Sauber: {}",
    "Es läuft wieder!",
    "Das Stück steht im Regal, bis es geholt wird.",
    "{} zahlt die alte Rechnung: {}.",
    "Ein Kunde war da: Auf der Ladentheke liegt ein Zettel.",
    "{} hat das Stück geholt und zahlt beim nächsten Mal {}.",
    "{} hat das Stück geholt und zahlt {}.",
];
