// militaer -- (military wave 1) the military part's own start: the start page's "Militär" opens a home screen in the vehicles' style (dark,
// olive, plain), where the player chooses what he takes along, the map and where he begins; Starten loads the training area, Zurück goes back
// to the start page.  The keyboard: Tab or the arrows up and down from row to row, left and right on a choice, Enter or Space acts, Esc goes
// back.  A pad: the cross the same, A acts, B goes back, Start starts.
//
//   Waffe, waffen   what one can take along: the weapons' own files (game2_core handwaffen.rs, Handwaffe::alle); carrying and firing them
//                   on foot: game2_core schuetze.rs (military wave 2)
//   Wahl            what the player chose, kept in config://militaer.ini (a script's run: mem://) as lines "key=value": haupt and zweit the
//                   weapons' ids (zweit=keine: none), karte, standort (hof flugplatz heliport waldrand fahrzeug gegenseite raeumbahn), fahrzeug the
//                   model's name of the vehicle (arten.rs)
//   ROLLEN          (the model list) what he is: his outfit (content/militaer/soldat.jfs rolle=)
//   NATIONEN        whose uniform he wears on the blue side (nation=); the red side has its own
//   Standort        where a game begins: the barracks yard, beside the jet on the airfield, between the helicopters, at a forest's edge, in a
//                   vehicle, with the red side in the north (then the player plays red: switching vehicles stays on it, the map shows red)
//   Heim            the home screen: its state and its drawing
//   aufstellen      the player at the place chosen, once the vehicles stand (app.rs: munster_hinstellen)
//   knopf, platz    a button of the military screens, a place that acts like one and is drawn by its caller

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::munster::{Gelaende, HALB, HOF, PADS};
use game2_core::spiel::Spiel;
use game2_core::startplatz::Startplatz;
use gfx::Surface;
use physics::math::sincos;
use physics::Vec3;
use ui::*;

use crate::luft::{HIMMEL, Tageszeit, Wetter};
use crate::texte::{fuell, t};

/// a weapon one can take along
#[derive(Clone, Debug, PartialEq)]
pub struct Waffe {
    /// its file's name (content/waffen/ID.jfs)
    pub id: &'static str,
    pub name: String,
    /// its kind (a text of the window), its calibre ("5,56 × 45 mm", "110 mm (Gefechtskopf)": what is in brackets is a text of the window), its
    /// length (m)
    pub art: String,
    pub munition: String,
    pub laenge: f64,
    /// its shelf in the armoury (a text of the window): its kind, those with a suppressor together
    pub fach: String,
}

/// the weapons in the inventory's order, as their files say (none if a file is broken: game2 --test waffen finds that)
pub fn waffen() -> Vec<Waffe> {
    game2_core::handwaffen::Handwaffe::alle()
        .unwrap_or_default()
        .into_iter()
        .map(|w| Waffe { id: w.datei, name: w.name, fach: if w.gedaempft { String::from("Mit Schalldämpfer") } else { w.art.clone() }, art: w.art, munition: w.kaliber, laenge: w.laenge })
        .collect()
}

/// a number as the language writes it ("0,89", "0.89")
fn zahl(s: &str) -> String {
    if ui::i18n::language_code() == "de" { String::from(s) } else { s.replace(',', ".") }
}

/// the calibre and the word in brackets after it ("110 mm", "Gefechtskopf")
fn kaliber(m: &str) -> (&str, Option<&str>) {
    match m.split_once(" (") {
        Some((k, w)) => (k, Some(w.trim_end_matches(')'))),
        None => (m, None),
    }
}

impl Waffe {
    /// what is under its name: kind, ammunition, length
    pub fn zeile(&self) -> String {
        let (k, w) = kaliber(&self.munition);
        let m = w.map_or_else(|| zahl(k), |w| format!("{} ({})", zahl(k), t(w)));
        format!("{}  ·  {}  ·  {} m", t(&self.art), m, zahl(&format!("{:.2}", self.laenge).replace('.', ",")))
    }
}

/// the texts of the window the list brings: its kinds and the words in brackets after the calibres (texte.rs FENSTER has the others;
/// t_menu asks)
pub fn texte() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for w in waffen() {
        v.push(w.art.clone());
        v.push(w.fach.clone());
        if let (_, Some(x)) = kaliber(&w.munition) {
            v.push(String::from(x));
        }
    }
    v.sort();
    v.dedup();
    v
}

/// (the model list) what the player is on foot: the file's word (soldat.jfs rolle=), its name, what one sees
pub const ROLLEN: [(&str, &str, &str); 9] = [
    ("schuetze", "Schütze", "Helm, Weste, Magazintaschen"),
    ("mg", "MG- und Panzerabwehrschütze", "Gurttaschen, Rucksack für Munition"),
    ("praezision", "Präzisionsschütze", "Entfernungsmesser, Funkgerät"),
    ("pionier", "Pionier", "Werkzeug, Drahtrolle"),
    ("sanitaeter", "Sanitäter", "Sanitätsrucksack"),
    ("fuehrer", "Führer", "Funkgerät mit Antenne, Kartentasche"),
    ("panzer", "Panzerbesatzung", "Kombination, Sprechhaube"),
    ("pilot", "Hubschrauberpilot", "Fliegerkombination, Kniebrett"),
    ("pilot_jet", "Jetpilot", "Helm mit Visier, Sauerstoffmaske"),
];

/// whose uniform the blue side's soldier wears: the file's word (soldat.jfs nation=), its name
pub const NATIONEN: [(&str, &str); 5] = [("de", "Deutschland"), ("us", "USA"), ("gb", "Großbritannien"), ("fr", "Frankreich"), ("ua", "Ukraine")];

/// where a game on the training area begins
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standort {
    Hof,
    Flugplatz,
    Heliport,
    Schiessbahn,
    Waldrand,
    Fahrzeug,
    Gegenseite,
    /// (military round 3) the clearing lane, between the two tanks that clear it
    Raeumbahn,
    /// (water) the paved bank of the river, between the ramps and the test ditch
    Uferplatz,
    /// the containers' yard, between the hook lorry and the row of containers (containerplatz.rs)
    Containerplatz,
    /// (the region) the yard of the barracks at its east end; one of the barracks one's own side holds in this round (Runde)
    Ost,
    Kaserne,
    /// (the region) both sides' guns stand before a town and fire at it (game2_core/feuerauftrag.rs): beside those of one's own
    Gefecht,
}

/// (the region) how long the battle's town was fought over before one comes: the file's word, its name, the line under it, how many shells came down
pub const STADT: [(&str, &str, &str, u32); 3] = [
    ("heil", "Noch unversehrt", "Die ersten Granaten fallen, wenn Sie da sind", 0),
    ("tage", "Seit Tagen umkämpft", "3 000 Einschläge vorher, dauert einige Sekunden", 3000),
    ("wochen", "Seit Wochen umkämpft", "20 000 Einschläge vorher, dauert bis zu einer Minute", 20_000),
];

/// ... where in that battle one begins: the file's word, its name, the line under it
pub const START: [(&str, &str, &str, Startplatz); 3] = [
    ("mitte", "Mitten in der Stadt", "Auf einem Gehweg: Dort schlägt es ein", Startplatz::Mitte),
    ("rand", "Am Stadtrand", "Wo die Stadt anfängt, Blick hinein", Startplatz::Rand),
    ("geschuetze", "Bei den Geschützen", "Neben der eigenen Artillerie, einige Kilometer weit weg", Startplatz::Geschuetze),
];

impl Standort {
    pub const ALLE: [Standort; 13] = [Standort::Hof, Standort::Flugplatz, Standort::Heliport, Standort::Schiessbahn, Standort::Waldrand, Standort::Fahrzeug, Standort::Gegenseite, Standort::Raeumbahn, Standort::Uferplatz, Standort::Containerplatz, Standort::Ost, Standort::Kaserne, Standort::Gefecht];

    /// there only with a region round the training area
    pub fn nur_land(self) -> bool {
        matches!(self, Standort::Ost | Standort::Kaserne | Standort::Gefecht)
    }

    /// its word in the file
    pub fn wort(self) -> &'static str {
        ["hof", "flugplatz", "heliport", "schiessbahn", "waldrand", "fahrzeug", "gegenseite", "raeumbahn", "uferplatz", "containerplatz", "ost", "kaserne", "gefecht"][self as usize]
    }

    /// its name and the line under it (German keys)
    pub fn name(self) -> &'static str {
        ["Kasernenhof", "Flugplatz", "Hubschrauberlandeplatz", "Schießbahn der Infanterie", "Waldrand", "Im Fahrzeug", "Gegenseite", "Räumbahn", "Uferplatz", "Containerplatz", "Kaserne Ost", "Eigene Kaserne", "Gefecht um eine Stadt"][self as usize]
    }

    pub fn text(self) -> &'static str {
        [
            "Bei den Hallen, alle Fahrzeuge in der Nähe",
            "Neben dem Eurofighter auf dem Vorfeld",
            "Zwischen den Hubschraubern",
            "Am Schützenstand, Scheiben bis 300 m",
            "Zu Fuß am Rand eines Kiefernwalds",
            "Gleich in dem Fahrzeug, das unten gewählt ist",
            "Bei den roten Fahrzeugen im Norden: Sie spielen Rot",
            "Zwei Felder mit Übungsminen, die Räumpanzer bereit",
            "Am Fluss: Rampen ins Wasser, daneben der Testgraben",
            "Container-LKW und Heber, Container und Pritschen",
            "88 km weiter östlich: Sie spielen Rot",
            "Nach dem ersten Start: Orte der eigenen Seite",
            "Beide Seiten beschießen eine Stadt, Sie sind dabei",
        ][self as usize]
    }
}

/// what the player chose on the home screen
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wahl {
    pub haupt: String,
    /// "": none
    pub zweit: String,
    /// (the model list) one of ROLLEN, of NATIONEN
    pub rolle: String,
    pub nation: String,
    /// "munster", or "landstrich": the region round it
    pub karte: String,
    /// (the region) its seed
    pub samen: u64,
    /// (the region) the sky one begins under: one of luft::HIMMEL
    pub himmel: String,
    pub standort: Standort,
    pub fahrzeug: String,
    /// (the region) Standort::Gefecht: one of STADT
    pub stadt: String,
    /// ... one of START
    pub start: String,
    /// (the region) Standort::Kaserne: which (its number in the round's list), whose side it is on (not in the file: a round ends with the program)
    pub kaserne: Option<(usize, u8)>,
}

/// (the region) a round in one land: who holds its barracks now.  It goes on while the program runs, whatever one does in between
#[derive(Clone, Debug, PartialEq)]
pub struct Runde {
    pub samen: u64,
    /// the side the player played last
    pub seite: u8,
    pub kasernen: Vec<Stadtkaserne>,
}

/// (the region) a barracks as the home screen shows it
#[derive(Clone, Debug, PartialEq)]
pub struct Stadtkaserne {
    pub name: String,
    pub ort: [f64; 2],
    pub seite: Option<u8>,
    /// one of the two at the airfields: whose it was at first (there one begins by the other places of the list)
    pub haupt: Option<u8>,
}

impl Runde {
    /// as a game leaves it
    pub fn von(s: &Spiel) -> Option<Runde> {
        let k = s.karte.as_ref()?;
        let samen = k.gelaende.land?.0.seed;
        let liste = &k.kasernen.as_ref()?.liste;
        Some(Runde { samen, seite: s.gefecht.as_ref().map_or(0, |g| g.seite), kasernen: liste.iter().map(|q| Stadtkaserne { name: q.name.clone(), ort: [q.fahne.x, q.fahne.z], seite: q.seite, haupt: q.haupt.then_some(u8::from(q.fahne.x > 0.5 * game2_core::flugplatz::OST)) }).collect() })
    }

    /// those the player took: their numbers
    pub fn eigene(&self) -> Vec<usize> {
        self.kasernen.iter().enumerate().filter(|(_, k)| k.seite == Some(self.seite) && k.haupt != Some(self.seite)).map(|(n, _)| n).collect()
    }
}

impl Default for Wahl {
    fn default() -> Wahl {
        let w = waffen();
        Wahl {
            haupt: String::from(w.first().map_or("", |w| w.id)),
            zweit: String::from(w.get(7).map_or("", |w| w.id)),
            rolle: String::from(ROLLEN[0].0),
            nation: String::from(NATIONEN[0].0),
            karte: String::from("munster"),
            samen: crate::app::SAMEN,
            himmel: String::from(HIMMEL[0].1),
            standort: Standort::Hof,
            fahrzeug: String::from("leopard"),
            stadt: String::from(STADT[0].0),
            start: String::from(START[0].0),
            kaserne: None,
        }
    }
}

impl Wahl {
    /// from the file's lines; what is missing or unknown stays as a new player's
    pub fn lesen(text: &str) -> Wahl {
        let mut w = Wahl::default();
        let liste = waffen();
        let gibt = |id: &str| liste.iter().any(|x| x.id == id);
        for z in text.lines() {
            let Some((k, v)) = z.trim().split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "haupt" if gibt(v) => w.haupt = String::from(v),
                "zweit" if v == "keine" => w.zweit.clear(),
                "zweit" if gibt(v) => w.zweit = String::from(v),
                "rolle" if ROLLEN.iter().any(|r| r.0 == v) => w.rolle = String::from(v),
                "nation" if NATIONEN.iter().any(|n| n.0 == v) => w.nation = String::from(v),
                "karte" if v == "munster" || v == "landstrich" => w.karte = String::from(v),
                "samen" => w.samen = v.parse().ok().filter(|s| *s > 0 && *s < 1_000_000).unwrap_or(w.samen),
                "himmel" if HIMMEL.iter().any(|h| h.1 == v) => w.himmel = String::from(v),
                "standort" => w.standort = Standort::ALLE.into_iter().find(|s| s.wort() == v).unwrap_or(w.standort),
                "stadt" if STADT.iter().any(|s| s.0 == v) => w.stadt = String::from(v),
                "start" if START.iter().any(|s| s.0 == v) => w.start = String::from(v),
                "fahrzeug" if Art::ALLE.iter().any(|a| a.datei() == v) => w.fahrzeug = String::from(v),
                _ => {}
            }
        }
        if w.zweit == w.haupt {
            w.zweit.clear();
        }
        w
    }

    pub fn schreiben(&self) -> String {
        format!("haupt={}\nzweit={}\nrolle={}\nnation={}\nkarte={}\nstandort={}\nfahrzeug={}\nsamen={}\nhimmel={}\nstadt={}\nstart={}\n", self.haupt, if self.zweit.is_empty() { "keine" } else { &self.zweit }, self.rolle, self.nation, self.karte, self.standort.wort(), self.fahrzeug, self.samen, self.himmel, self.stadt, self.start)
    }

    /// what the file says (none: a new player's)
    pub fn laden(datei: &str) -> Wahl {
        plat::read_file(datei).map_or_else(Wahl::default, |b| Wahl::lesen(&String::from_utf8_lossy(&b)))
    }

    /// the soldier's model: his uniform (the red side has one), his outfit (munster_soldat_…)
    pub fn uniform(&self) -> String {
        format!("{}_{}", if wahl_seite(self) == 1 { "ru" } else { &self.nation }, self.rolle)
    }

    /// the region is chosen
    pub fn land(&self) -> bool {
        self.karte == "landstrich"
    }

    fn samen_weiter(&mut self, um: i32) {
        self.samen = (self.samen as i64 + i64::from(um)).clamp(1, 999_999) as u64;
    }

    /// (the region) the sky chosen: its name, the time of day, the weather
    pub fn himmel(&self) -> &'static (&'static str, &'static str, Tageszeit, Wetter) {
        HIMMEL.iter().find(|h| h.1 == self.himmel).unwrap_or(&HIMMEL[0])
    }

    fn himmel_weiter(&mut self, um: i32) {
        let n = HIMMEL.iter().position(|h| h.1 == self.himmel).unwrap_or(0) as i32;
        self.himmel = String::from(HIMMEL[(n + um).rem_euclid(HIMMEL.len() as i32) as usize].1);
    }

    /// (the region) the battle for a town is chosen
    pub fn gefecht(&self) -> bool {
        self.land() && self.standort == Standort::Gefecht
    }

    pub fn stadt(&self) -> &'static (&'static str, &'static str, &'static str, u32) {
        STADT.iter().find(|s| s.0 == self.stadt).unwrap_or(&STADT[0])
    }

    /// ... the shells that came down there before
    pub fn einschlaege(&self) -> u32 {
        if self.gefecht() { self.stadt().3 } else { 0 }
    }

    fn stadt_weiter(&mut self, um: i32) {
        let n = STADT.iter().position(|s| s.0 == self.stadt).unwrap_or(0) as i32;
        self.stadt = String::from(STADT[(n + um).rem_euclid(STADT.len() as i32) as usize].0);
    }

    pub fn start(&self) -> &'static (&'static str, &'static str, &'static str, Startplatz) {
        START.iter().find(|s| s.0 == self.start).unwrap_or(&START[0])
    }

    fn start_weiter(&mut self, um: i32) {
        let n = START.iter().position(|s| s.0 == self.start).unwrap_or(0) as i32;
        self.start = String::from(START[(n + um).rem_euclid(START.len() as i32) as usize].0);
    }

    /// the vehicle chosen
    pub fn art(&self) -> Option<Art> {
        Art::ALLE.into_iter().find(|a| a.datei() == self.fahrzeug)
    }
}

/// the red side's kinds and how many of each stand on the training area (app.rs munster_hinstellen); all others are blue
pub const ROT: [(&str, usize); 4] = [("t_90m", 6), ("bmp_3", 5), ("ka_52", 2), ("mi_28n", 2)];

/// on whose side a kind fights on the training area
pub fn seite(a: Art) -> u8 {
    u8::from(ROT.iter().any(|r| r.0 == a.datei()))
}

/// the side a choice plays
pub fn wahl_seite(w: &Wahl) -> u8 {
    match w.standort {
        Standort::Gegenseite => 1,
        Standort::Ost if w.land() => 1,
        Standort::Kaserne if w.land() => w.kaserne.map_or(0, |k| k.1),
        Standort::Fahrzeug => w.art().map_or(0, seite),
        _ => 0,
    }
}

// ---- where the player begins

/// the edge of a forest, found the same way every time: from the barracks westwards the first open place before trees, so that a pine wood
/// stands 15 to 40 m before the player -> the place, the point he looks at
pub fn waldrand(g: &Gelaende) -> ([f64; 2], [f64; 2]) {
    let w = game2_core::munster::wald;
    // (a spiral round a place west of the barracks; at each place the eight directions)
    for k in 0..4000 {
        let (s, c) = sincos(k as f64 * 2.4);
        let r = 6.0 * physics::math::sqrt(k as f64);
        let (x, z) = (-420.0 + r * c, 560.0 + r * s);
        if w(x, z) > 0.08 || g.steil(x, z) > 0.12 || g.beton_da(x, z) || g.boden(x, z)[2] > 120 {
            continue;
        }
        for j in 0..8 {
            let (sj, cj) = sincos(j as f64 * core::f64::consts::FRAC_PI_4);
            let vorn = |d: f64| (x + sj * d, z - cj * d);
            let dicht = [(15.0, 0.25), (28.0, 0.5), (45.0, 0.6)].iter().all(|&(d, min)| {
                let (a, b) = vorn(d);
                w(a, b) > min
            });
            // (and trees there indeed, not a road through it)
            let (a, b) = vorn(30.0);
            let baeume = g.baeume.iter().filter(|t| t.art == 0 && (t.ort.x - a).abs() < 16.0 && (t.ort.z - b).abs() < 16.0).count();
            if dicht && baeume >= 6 {
                let (a, b) = vorn(30.0);
                return ([x, z], [a, b]);
            }
        }
    }
    ([-420.0, 560.0], [-420.0, 520.0])
}

/// the figure at a place, looking at a point
pub fn hinstellen(s: &mut Spiel, ort: Vec3, ziel: Vec3) {
    s.figur = physics::CharacterState::new(ort);
    s.kamera_setzen();
    let (gier, nick) = s.blick_auf(ziel);
    s.kamera.yaw = gier;
    s.kamera.pitch = nick;
    s.gier = gier;
    s.kamera_setzen();
}

/// the player at the place chosen, the vehicles standing already: on foot there, or in the vehicle; the side he plays
pub fn aufstellen(s: &mut Spiel, wahl: &Wahl) {
    let Some(g) = s.karte.as_ref().map(|k| k.gelaende.clone()) else { return };
    let seite = wahl_seite(wahl);
    if let Some(gf) = s.gefecht.as_mut() {
        gf.seite = seite;
    }
    let boden = |x: f64, z: f64| Vec3::new(x, g.hoehe(x, z) + 0.02, z);
    let auge = |o: Vec3| o + Vec3::new(0.0, 1.5, 0.0);
    match wahl.standort {
        // (where munster_orte puts him; to the battle app.rs brings him, it knows the models there are)
        Standort::Hof | Standort::Gefecht => {}
        Standort::Ost => {
            if g.land.is_some() {
                let ost = game2_core::flugplatz::OST;
                hinstellen(s, boden(ost - 8.0, 742.0), auge(boden(ost - 8.0, 800.0)));
            }
        }
        Standort::Kaserne => {
            if let Some((nr, _)) = wahl.kaserne {
                s.an_kaserne(nr, wahl.art());
            }
        }
        Standort::Flugplatz => {
            let [x, z, _] = game2_core::flugplatz::STAND;
            hinstellen(s, boden(x + 4.0, z + 14.0), auge(boden(x, z)));
        }
        Standort::Heliport => {
            let (a, b) = (PADS[1], PADS[7]);
            let m = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
            hinstellen(s, boden(m[0], m[1]), auge(boden(PADS[2][0], PADS[2][1])));
        }
        Standort::Schiessbahn => {
            let [x, z] = game2_core::schiessbahn::START;
            hinstellen(s, boden(x, z), auge(boden(x, z + 40.0)));
        }
        Standort::Waldrand => {
            let ([x, z], [a, b]) = waldrand(&g);
            hinstellen(s, boden(x, z), auge(boden(a, b)));
        }
        Standort::Fahrzeug => {
            let n = s.gefecht.as_ref().and_then(|gf| gf.panzer.iter().find(|p| Some(p.bau.art) == wahl.art()).map(|p| p.nr));
            if let Some(n) = n {
                s.benutzen(&format!("panzer:{n}"));
            }
        }
        Standort::Raeumbahn => {
            let [x, z, _] = game2_core::raeumbahn::FUSS;
            hinstellen(s, boden(x, z), auge(boden(x, game2_core::raeumbahn::START)));
        }
        Standort::Uferplatz => {
            let [x, z] = game2_core::fluss::FUSS;
            hinstellen(s, boden(x, z), auge(boden(x + 60.0, z)));
        }
        Standort::Containerplatz => {
            let [x, z, a, b] = crate::containerplatz::FUSS;
            hinstellen(s, boden(x, z), auge(boden(a, b)));
        }
        Standort::Gegenseite => {
            // (south of the red vehicles that stand in the north, the middle of their row before him)
            let rot: Vec<Vec3> = s.gefecht.as_ref().map_or(Vec::new(), |gf| gf.panzer.iter().filter(|p| p.seite == 1 && p.flug.is_none()).map(|p| p.lage(&s.sim).pos).filter(|o| o.z < 0.0).collect());
            if !rot.is_empty() {
                let m = rot.iter().fold(Vec3::ZERO, |a, &b| a + b) * (1.0 / rot.len() as f64);
                let [x, z] = g.freier_platz(m.x, m.z + 24.0);
                hinstellen(s, boden(x, z), auge(boden(m.x, m.z)));
            }
        }
    }
}

/// where each place is on the map (in a vehicle: the barracks, where the vehicles stand), for the home screen's picture
pub fn orte(g: &Gelaende) -> [[f64; 2]; Standort::ALLE.len()] {
    let [x, z, _] = game2_core::flugplatz::STAND;
    let (a, b) = (PADS[1], PADS[7]);
    [[-8.0, 742.0], [x + 4.0, z + 14.0], [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])], game2_core::schiessbahn::START, waldrand(g).0, [0.5 * (HOF[0] + HOF[2]), 0.5 * (HOF[1] + HOF[3])], [100.0, -936.0], [game2_core::raeumbahn::FUSS[0], game2_core::raeumbahn::FUSS[1]], game2_core::fluss::FUSS, [crate::containerplatz::FUSS[0], crate::containerplatz::FUSS[1]], [0.0; 2], [0.0; 2], [0.0; 2]]
}

// ---- the buttons of the military screens

const AMBER: u32 = 0xFFFF_B347;
const SCHRIFT: u32 = 0xFFEE_EEE4;
const SCHRIFT2: u32 = 0xFFA6_AC98;
const PLATTE: u32 = 0xE814_1813;
const RAHMEN: u32 = 0x5A8C_9670;

/// a place that acts as a button and is drawn by its caller: its events, its record for scripts and screen readers; `fokus`: it takes the
/// keyboard (not on the map, whose keys stay the game's)
pub fn platz(ui: &mut Ui, id: u32, label: &str, r: [i32; 4], fokus: bool) -> u32 {
    ui.next_rect_px(r[0], r[1], r[2], r[3]);
    ui.place(r[2], r[3]);
    let ev = ui.behave(id, if fokus { HB_FOCUS } else { 0 });
    ui.sem(K_BUTTON, id, Some(label), 0);
    ev
}

/// the plate of a row: darker at rest, lighter under the pointer and when chosen, an amber edge with the keyboard on it
fn zeile_malen(ui: &mut Ui, r: [i32; 4], ev: u32, an: bool) {
    let fuell = if an { 0xD03A_4430 } else if ev & (EV_HOVER | EV_HELD) != 0 { 0xB032_3A2B } else { 0x9024_2A20 };
    ui.draw_color(fuell);
    ui.draw_rrect(r[0], r[1], r[2], r[3], ui.dp(4));
    if an {
        ui.draw_color(AMBER);
        ui.draw_rrect(r[0], r[1] + ui.dp(4), ui.dp(3), r[3] - ui.dp(8), ui.dp(1));
    }
    if ui.focus_ring(ev) || ev & EV_FOCUS != 0 && ev & EV_HOVER == 0 && an {
        ui.draw_color(AMBER);
        ui.draw_frame(r[0], r[1], r[2], r[3], ui.dp(4), ui.dp(2).max(1));
    }
}

fn schrift(ui: &mut Ui, x: i32, y: i32, s: &str, px: i32, fett: bool, farbe: u32) {
    ui.draw_color(farbe);
    ui.draw_text(x, y, s, ((px as u32) << 16) | if fett { FONT_BOLD } else { FONT_REG });
}

/// a button of the military screens: the label in the middle, a coloured dot before it, the chosen one lit
pub fn knopf(ui: &mut Ui, id: u32, label: &str, r: [i32; 4], an: bool, farbe: Option<u32>, fokus: bool) -> u32 {
    let ev = platz(ui, id, label, r, fokus);
    zeile_malen(ui, r, ev, an);
    let px = ui.dp(14);
    ui.ts_font(TS_BODY);
    let tw = ui.text.width(label);
    let punkt = if farbe.is_some() { ui.dp(14) } else { 0 };
    let x = r[0] + (r[2] - tw - punkt) / 2 + punkt;
    let y = r[1] + r[3] / 2 + px * 36 / 100;
    if let Some(f) = farbe {
        ui.draw_color(0xFF10_1410);
        ui.draw_circle((x - ui.dp(10)) << 8, (r[1] + r[3] / 2) << 8, ui.dp(5) << 8, 0);
        ui.draw_color(f);
        ui.draw_circle((x - ui.dp(10)) << 8, (r[1] + r[3] / 2) << 8, ui.dp(4) << 8, 0);
    }
    schrift(ui, x, y, label, px, an, if an { 0xFFFF_FFFF } else { SCHRIFT });
    ev
}

/// a choice from a list: a little triangle at each end, the name, a line under it; a click on the left third the one before, else the next
fn waehler(ui: &mut Ui, id: u32, label: &str, r: [i32; 4], name: &str, zeile: &str, aus: bool) -> (u32, i32) {
    let ev = platz(ui, id, label, r, true);
    zeile_malen(ui, r, ev, false);
    let e = ui.dp(100) as f64 / 100.0;
    let farbe = if aus { 0x90A6_AC98 } else { AMBER };
    let mitte = (r[1] + r[3] / 2) as f64;
    for (x, k) in [(r[0] as f64 + 16.0 * e, -1.0), ((r[0] + r[2]) as f64 - 16.0 * e, 1.0)] {
        let (a, b, c) = ([x + k * 5.0 * e, mitte], [x - k * 4.0 * e, mitte - 7.0 * e], [x - k * 4.0 * e, mitte + 7.0 * e]);
        ui.draw_color(farbe);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            ui.draw_line((p[0] * 256.0) as i32, (p[1] * 256.0) as i32, (q[0] * 256.0) as i32, (q[1] * 256.0) as i32, (2.0 * e * 256.0) as i32);
        }
    }
    let x = r[0] + ui.dp(34);
    let zwei = !zeile.is_empty();
    let y = if zwei { r[1] + r[3] / 2 - ui.dp(3) } else { r[1] + r[3] / 2 + ui.dp(6) };
    schrift(ui, x, y, name, ui.dp(17), true, if aus { SCHRIFT2 } else { SCHRIFT });
    if zwei {
        schrift(ui, x, y + ui.dp(19), zeile, ui.dp(12), false, SCHRIFT2);
    }
    let mut um = 0;
    if ev & EV_ACT != 0 {
        // (a click on its left third goes back; Enter and Space forward)
        let (mx, _) = ui.mouse();
        um = if ui.released() & (1 << BTN_LEFT) != 0 && mx >= r[0] && mx < r[0] + r[2] / 3 { -1 } else { 1 };
    }
    if ev & EV_FOCUS != 0 {
        if ui.key(VK_LEFT) {
            um = -1;
        }
        if ui.key(VK_RIGHT) {
            um = 1;
        }
    }
    (ev, um)
}

/// a choice of one of several: a ring, filled when chosen, its name, a line under it
fn auswahl(ui: &mut Ui, id: u32, r: [i32; 4], name: &str, zeile: &str, an: bool) -> u32 {
    let ev = platz(ui, id, name, r, true);
    zeile_malen(ui, r, ev, an);
    let e = ui.dp(100) as f64 / 100.0;
    let (cx, cy) = (r[0] as f64 + 20.0 * e, (r[1] + r[3] / 2) as f64);
    ui.draw_color(if an { AMBER } else { 0xC0A6_AC98 });
    ui.draw_circle((cx * 256.0) as i32, (cy * 256.0) as i32, (7.0 * e * 256.0) as i32, (1.6 * e * 256.0) as i32);
    if an {
        ui.draw_circle((cx * 256.0) as i32, (cy * 256.0) as i32, (3.6 * e * 256.0) as i32, 0);
    }
    let x = r[0] + ui.dp(38);
    if zeile.is_empty() {
        schrift(ui, x, r[1] + r[3] / 2 + ui.dp(5), name, ui.dp(15), true, if an { 0xFFFF_FFFF } else { SCHRIFT });
        return ev;
    }
    schrift(ui, x, r[1] + r[3] / 2 - ui.dp(3), name, ui.dp(15), true, if an { 0xFFFF_FFFF } else { SCHRIFT });
    schrift(ui, x, r[1] + r[3] / 2 + ui.dp(14), zeile, ui.dp(12), false, SCHRIFT2);
    ev
}

/// a card: its plate, its name in amber capitals, a line under it -> where its content begins
fn karte(ui: &mut Ui, r: [i32; 4], name: &str) -> i32 {
    ui.draw_color(PLATTE);
    ui.draw_rrect(r[0], r[1], r[2], r[3], ui.dp(6));
    ui.draw_color(RAHMEN);
    ui.draw_frame(r[0], r[1], r[2], r[3], ui.dp(6), ui.dp(1).max(1));
    schrift(ui, r[0] + ui.dp(16), r[1] + ui.dp(26), &name.to_uppercase(), ui.dp(14), true, AMBER);
    ui.draw_color(0x50FF_B347);
    ui.draw_rect(r[0] + ui.dp(16), r[1] + ui.dp(36), r[2] - ui.dp(32), ui.dp(1).max(1));
    r[1] + ui.dp(48)
}

/// behind the military screens: dark olive with the faint grid of a map table
pub fn hintergrund(ui: &mut Ui, w: i32, h: i32) {
    const OBEN: [f64; 3] = [30.0, 36.0, 27.0];
    const UNTEN: [f64; 3] = [13.0, 16.0, 12.0];
    let n = 32;
    for k in 0..n {
        let u = k as f64 / (n - 1) as f64;
        let c = [0, 1, 2].map(|i| (OBEN[i] + (UNTEN[i] - OBEN[i]) * u) as u32);
        ui.draw_color(0xFF00_0000 | c[0] << 16 | c[1] << 8 | c[2]);
        let (a, b) = (h * k / n, h * (k + 1) / n);
        ui.draw_rect(0, a, w, b - a);
    }
    let je = ui.dp(64).max(8);
    ui.draw_color(0x12C8_D2B4);
    for x in (je / 2..w).step_by(je as usize) {
        ui.draw_rect(x, 0, 1, h);
    }
    for y in (je / 2..h).step_by(je as usize) {
        ui.draw_rect(0, y, w, 1);
    }
}

/// a dark plate in the military style (the loading screen)
pub fn tafel(ui: &mut Ui, r: [i32; 4]) {
    ui.draw_color(PLATTE);
    ui.draw_rrect(r[0], r[1], r[2], r[3], ui.dp(8));
    ui.draw_color(RAHMEN);
    ui.draw_frame(r[0], r[1], r[2], r[3], ui.dp(8), ui.dp(1).max(1));
}

// ---- the home screen

const ID_HAUPT: u32 = 200;
const ID_ZWEIT: u32 = 201;
const ID_KARTE: u32 = 202;
const ID_ROLLE: u32 = 203;
const ID_FACH: u32 = 204;
const ID_NATION: u32 = 205;
const ID_LAND: u32 = 206;
const ID_SAMEN: u32 = 207;
const ID_RUNDE: u32 = 208;
const ID_HIMMEL: u32 = 209;
pub const ID_ORT: u32 = 210;
const ID_FAHRZEUG: u32 = 225;
const ID_STADT: u32 = 226;
const ID_START: u32 = 227;
pub const ID_STARTEN: u32 = 230;
const ID_ZURUECK: u32 = 231;
/// the armoury's weapons, by their number in the list
const ID_WAFFE: u32 = 400;
/// the rows in their order for the arrows and the pad's cross
pub const REIHE: [u32; 14 + Standort::ALLE.len()] = reihe();

/// (every place of the list has its row)
const fn reihe() -> [u32; 14 + Standort::ALLE.len()] {
    let n = Standort::ALLE.len();
    let mut r = [0; 14 + Standort::ALLE.len()];
    [r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7], r[8], r[9 + n], r[10 + n], r[11 + n], r[12 + n], r[13 + n]] = [ID_NATION, ID_ROLLE, ID_HAUPT, ID_ZWEIT, ID_KARTE, ID_LAND, ID_SAMEN, ID_HIMMEL, ID_RUNDE, ID_FAHRZEUG, ID_STADT, ID_START, ID_ZURUECK, ID_STARTEN];
    let mut i = 0;
    while i < n {
        r[9 + i] = ID_ORT + i as u32;
        i += 1;
    }
    r
}

/// what the home screen asks of the window
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aktion {
    Nichts,
    /// a choice changed (a click to hear)
    Klick,
    Starten,
    Zurueck,
}

/// what the pad did this frame on a screen: the cross up and down (-1, 1), left and right, A, B, Start
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pad {
    pub hoch: i8,
    pub quer: i8,
    pub a: bool,
    pub b: bool,
    pub start: bool,
}

/// the home screen
pub struct Heim {
    pub wahl: Wahl,
    datei: &'static str,
    liste: Vec<Waffe>,
    /// the armoury's shelf that is open (Waffe::fach), and whether a click there is for the second weapon
    fach: String,
    zweit: bool,
    /// the vehicles the training area has
    pub fahrzeuge: Vec<Art>,
    /// the map's picture, its version; where the places are on it
    vorschau: Option<(Rc<Surface>, u32)>,
    orte: Option<[[f64; 2]; Standort::ALLE.len()]>,
    /// (the region) the round that runs, the land's picture (its seed, the picture, its version)
    pub runde: Option<Runde>,
    /// it was ended: the game that is still there says nothing about the next one
    pub runde_neu: bool,
    pub landbild: Option<(u64, Rc<Surface>, u32)>,
}

impl Heim {
    pub fn neu(datei: &'static str) -> Heim {
        let (mut wahl, liste) = (Wahl::laden(datei), waffen());
        // (a round's barracks are gone with it)
        if wahl.standort == Standort::Kaserne {
            wahl.standort = Standort::Hof;
        }
        let fach = liste.iter().find(|w| w.id == wahl.haupt).map_or(String::new(), |w| w.fach.clone());
        Heim { wahl, datei, liste, fach, zweit: false, fahrzeuge: Vec::new(), vorschau: None, orte: None, runde: None, runde_neu: false, landbild: None }
    }

    /// (the region) the round in the land that is chosen
    fn runde_hier(&self) -> Option<&Runde> {
        self.runde.as_ref().filter(|r| self.wahl.land() && r.samen == self.wahl.samen)
    }

    /// the next of one's own barracks (`um`: 0 the one chosen, or the first)
    fn kaserne_weiter(&mut self, um: i32) -> bool {
        let Some((eigene, seite)) = self.runde_hier().map(|r| (r.eigene(), r.seite)).filter(|e| !e.0.is_empty()) else { return false };
        let k = self.wahl.kaserne.and_then(|w| eigene.iter().position(|e| *e == w.0));
        let k = k.map_or(0, |k| (k as i32 + um).rem_euclid(eigene.len() as i32) as usize);
        self.wahl.kaserne = Some((eigene[k], seite));
        self.wahl.standort = Standort::Kaserne;
        true
    }

    /// what is chosen can be begun: a place there is on this map and in this round
    fn gilt(&mut self) {
        let geht = match self.wahl.standort {
            Standort::Ost | Standort::Gefecht => self.wahl.land(),
            Standort::Kaserne => self.runde_hier().is_some_and(|r| self.wahl.kaserne.is_some_and(|k| r.eigene().contains(&k.0))),
            _ => true,
        };
        if !geht {
            (self.wahl.standort, self.wahl.kaserne) = (Standort::Hof, None);
        }
    }

    /// the vehicles there are (the baked ones); the one chosen stays if it is among them
    pub fn fahrzeuge(&mut self, da: Vec<Art>) {
        if !da.is_empty() && !da.iter().any(|a| a.datei() == self.wahl.fahrzeug) {
            self.wahl.fahrzeug = String::from(da[0].datei());
        }
        self.fahrzeuge = da;
    }

    /// the map's picture once there is a ground
    pub fn braucht_vorschau(&self) -> bool {
        self.vorschau.is_none()
    }

    pub fn vorschau(&mut self, g: &Gelaende, grund: &crate::spielerkarte::Grund) {
        self.vorschau = Some((crate::spielerkarte::uebersicht(g, grund, 512), 1));
        self.orte = Some(orte(g));
    }

    fn sichern(&self) {
        plat::write_file(self.datei, self.wahl.schreiben().as_bytes());
    }

    fn waffe(&self, id: &str) -> Option<&Waffe> {
        self.liste.iter().find(|w| w.id == id)
    }

    /// the next weapon of a slot (um: 1 or -1); the second may be none, never the main one's
    fn weiter(&mut self, zweit: bool, um: i32) {
        let mut ids: Vec<&str> = self.liste.iter().map(|w| w.id).collect();
        if zweit {
            ids.insert(0, "");
        }
        let jetzt = if zweit { self.wahl.zweit.clone() } else { self.wahl.haupt.clone() };
        let anderer = if zweit { self.wahl.haupt.clone() } else { self.wahl.zweit.clone() };
        let n = ids.len() as i32;
        let mut k = ids.iter().position(|i| *i == jetzt).unwrap_or(0) as i32;
        for _ in 0..n {
            k = (k + um).rem_euclid(n);
            if ids[k as usize] != anderer || ids[k as usize].is_empty() {
                break;
            }
        }
        let neu = String::from(ids[k as usize]);
        self.nehmen(zweit, neu);
    }

    /// a weapon into a slot, its shelf open; the one the other slot has: the two change places
    fn nehmen(&mut self, zweit: bool, id: String) {
        if let Some(w) = self.liste.iter().find(|w| w.id == id) {
            self.fach = w.fach.clone();
        }
        self.zweit = zweit;
        let (hier, dort) = if zweit { (&mut self.wahl.zweit, &mut self.wahl.haupt) } else { (&mut self.wahl.haupt, &mut self.wahl.zweit) };
        if *dort == id && !(hier.is_empty() && zweit) {
            core::mem::swap(hier, dort);
        } else if *dort != id || id.is_empty() {
            *hier = id;
        }
    }

    /// the armoury in the rest of the first card: one shelf at a time, its weapons to click -> whether something was taken
    fn kammer(&mut self, ui: &mut Ui, [x, y, b, h]: [i32; 4]) -> bool {
        let mut faecher: Vec<&str> = Vec::new();
        for w in &self.liste {
            if !faecher.contains(&w.fach.as_str()) {
                faecher.push(&w.fach);
            }
        }
        // (as many columns as it takes; the fullest shelf says how many, so that nothing moves from one to the next)
        let zh = ui.dp(22);
        let kopf = ui.dp(20) + ui.dp(32);
        let meiste = faecher.iter().map(|f| self.liste.iter().filter(|w| w.fach == *f).count()).max().unwrap_or(0);
        let zeilen = ((h - kopf) / zh).max(0) as usize;
        if zeilen == 0 || meiste.div_ceil(zeilen) > 3 || faecher.is_empty() {
            return false;
        }
        let spalten = meiste.div_ceil(zeilen).max(1);
        schrift(ui, x, y + ui.dp(13), &t("Waffenkammer"), ui.dp(12), true, SCHRIFT2);
        let wohin = t(if self.zweit { "ein Klick: als Zweitwaffe" } else { "ein Klick: als Hauptwaffe" });
        let breit = crate::app::text_w(&wohin, ui.dp(12));
        schrift(ui, x + b - breit, y + ui.dp(13), &wohin, ui.dp(12), false, SCHRIFT2);
        let nr = faecher.iter().position(|f| *f == self.fach).unwrap_or(0);
        let name = t(faecher[nr]);
        let (_, um) = waehler(ui, ID_FACH, &format!("{}: {}", t("Waffenkammer"), name), [x, y + ui.dp(20), b, ui.dp(28)], &name, "", false);
        let offen = String::from(faecher[(nr as i32 + um).rem_euclid(faecher.len() as i32) as usize]);
        let sb = b / spalten as i32;
        let mut genommen = None;
        for (i, (k, wf)) in self.liste.iter().enumerate().filter(|(_, w)| w.fach == faecher[nr]).enumerate() {
            let r = [x + (i / zeilen) as i32 * sb, y + kopf + (i % zeilen) as i32 * zh, sb - ui.dp(4), zh - ui.dp(3)];
            let marke = if wf.id == self.wahl.haupt { "1" } else if wf.id == self.wahl.zweit { "2" } else { "" };
            let ev = platz(ui, ID_WAFFE + k as u32, &wf.name, r, true);
            zeile_malen(ui, r, ev, !marke.is_empty());
            if !marke.is_empty() {
                schrift(ui, r[0] + ui.dp(5), r[1] + ui.dp(14), marke, ui.dp(12), true, AMBER);
            }
            schrift(ui, r[0] + ui.dp(18), r[1] + ui.dp(14), &wf.name, ui.dp(if spalten < 3 { 13 } else { 12 }), !marke.is_empty(), SCHRIFT);
            if ev & EV_ACT != 0 {
                genommen = Some(String::from(wf.id));
            }
        }
        self.fach = offen;
        if let Some(id) = genommen {
            self.nehmen(self.zweit, id);
            return true;
        }
        false
    }

    fn rolle_weiter(&mut self, um: i32) {
        let k = ROLLEN.iter().position(|r| r.0 == self.wahl.rolle).unwrap_or(0) as i32;
        self.wahl.rolle = String::from(ROLLEN[(k + um).rem_euclid(ROLLEN.len() as i32) as usize].0);
    }

    /// (the red side has its own: nothing to choose there)
    fn nation_weiter(&mut self, um: i32) {
        if wahl_seite(&self.wahl) == 0 {
            let k = NATIONEN.iter().position(|n| n.0 == self.wahl.nation).unwrap_or(0) as i32;
            self.wahl.nation = String::from(NATIONEN[(k + um).rem_euclid(NATIONEN.len() as i32) as usize].0);
        }
    }

    fn fahrzeug_weiter(&mut self, um: i32) {
        let n = self.fahrzeuge.len() as i32;
        if n == 0 {
            return;
        }
        let k = self.fahrzeuge.iter().position(|a| a.datei() == self.wahl.fahrzeug).unwrap_or(0) as i32;
        self.wahl.fahrzeug = String::from(self.fahrzeuge[(k + um).rem_euclid(n) as usize].datei());
    }

    /// the screen over the whole window -> what the window is to do
    pub fn zeichnen(&mut self, ui: &mut Ui, w: i32, h: i32, pad: Pad) -> Aktion {
        let e = ui.dp(100) as f64 / 100.0;
        let mut aktion = Aktion::Nichts;
        let mut geaendert = false;
        self.gilt();
        hintergrund(ui, w, h);
        let rand = ui.dp(28).min(w / 30).max(ui.dp(10));
        let breit = (w - 2 * rand).min(ui.dp(1360));
        let x0 = (w - breit) / 2;
        let spalt = ui.dp(18);
        let kb = (breit - 2 * spalt) / 3;
        let pad_x = ui.dp(16);
        // (the cards as high as the highest content, the map's picture as wide as its card; all of it in the middle of the window's height)
        let (kopf, fuss) = (ui.dp(76), ui.dp(52));
        let noetig = ui.dp(if self.wahl.land() { 660 } else { 560 }).max(ui.dp(148) + kb - 2 * pad_x).max(ui.dp(464));
        let kh = noetig.min(h - 2 * rand - kopf - ui.dp(14) - fuss).max(ui.dp(200));
        let anfang = ((h - kopf - kh - ui.dp(14) - fuss) / 2).max(rand);
        // ---- the head
        schrift(ui, x0, anfang + ui.dp(30), &t("Militär").to_uppercase(), ui.dp(30), true, SCHRIFT);
        ui.next_rect_px(x0, anfang + ui.dp(40), breit, ui.dp(22));
        ui.text(TS_BODY | TX_SECONDARY, &t("Ausrüstung, Karte und Standort wählen, dann Starten."));
        // ---- three cards
        let oben = anfang + kopf;
        // AUSRÜSTUNG
        let k = [x0, oben, kb, kh];
        let mut y = karte(ui, k, &t("Ausrüstung"));
        let iw = kb - 2 * pad_x;
        // (whose uniform, in the line of the heading; what he is)
        let links = ui.dp(78);
        ui.next_rect_px(x0 + pad_x, y + ui.dp(4), links, ui.dp(18));
        ui.text(TS_CAPTION | TX_SECONDARY, &t("Soldat"));
        let rot = wahl_seite(&self.wahl) == 1;
        let nation = t(if rot { "Russland" } else { NATIONEN.iter().find(|n| n.0 == self.wahl.nation).unwrap_or(&NATIONEN[0]).1 });
        let (_, um) = waehler(ui, ID_NATION, &format!("{}: {}", t("Uniform"), nation), [x0 + pad_x + links, y, iw - links, ui.dp(26)], &nation, "", rot);
        if um != 0 {
            self.nation_weiter(um);
            geaendert = true;
        }
        y += ui.dp(30);
        let r = ROLLEN.iter().find(|r| r.0 == self.wahl.rolle).unwrap_or(&ROLLEN[0]);
        let (titel, was) = (t(r.1), t(r.2));
        let (_, um) = waehler(ui, ID_ROLLE, &format!("{}: {}", t("Soldat"), titel), [x0 + pad_x, y, iw, ui.dp(56)], &titel, &was, false);
        if um != 0 {
            self.rolle_weiter(um);
            geaendert = true;
        }
        y += ui.dp(56) + ui.dp(12);
        for (zweit, id, name) in [(false, ID_HAUPT, "Hauptwaffe"), (true, ID_ZWEIT, "Zweitwaffe")] {
            ui.next_rect_px(x0 + pad_x, y, iw, ui.dp(18));
            ui.text(TS_CAPTION | TX_SECONDARY, &t(name));
            y += ui.dp(20);
            let id_w = if zweit { self.wahl.zweit.clone() } else { self.wahl.haupt.clone() };
            let (titel, zeile) = match self.waffe(&id_w) {
                Some(w) => (w.name.clone(), w.zeile()),
                None => (t("keine"), String::new()),
            };
            let label = format!("{}: {}", t(name), titel);
            let (_, um) = waehler(ui, id, &label, [x0 + pad_x, y, iw, ui.dp(56)], &titel, &zeile, false);
            if um != 0 {
                self.weiter(zweit, um);
                geaendert = true;
            }
            y += ui.dp(56) + ui.dp(12);
        }
        // the note: what comes next
        let note = t("Zu Fuß: 1 und 2 die Waffen, 3 die Hände, R nachladen. Die Wahl wird gespeichert.");
        let nh = ui.dp(54);
        ui.draw_color(0x40FF_B347);
        ui.draw_rect(x0 + pad_x, y + ui.dp(2), ui.dp(3), nh - ui.dp(4));
        ui.next_rect_px(x0 + pad_x + ui.dp(12), y, iw - ui.dp(12), nh);
        ui.text(TS_CAPTION | TX_WRAP, &note);
        y += nh + ui.dp(14);
        // the armoury below, as much of the card as is left
        geaendert |= self.kammer(ui, [x0 + pad_x, y, iw, oben + kh - ui.dp(10) - y]);
        // KARTE
        let kx = x0 + kb + spalt;
        let mut y = karte(ui, [kx, oben, kb, kh], &t("Karte"));
        if auswahl(ui, ID_KARTE, [kx + pad_x, y, iw, ui.dp(50)], &t("Truppenübungsplatz Munster"), &t("Lüneburger Heide  ·  2,5 × 2,5 km"), !self.wahl.land()) & EV_ACT != 0 {
            geaendert |= self.wahl.land();
            self.wahl.karte = String::from("munster");
            aktion = Aktion::Klick;
        }
        y += ui.dp(50) + ui.dp(6);
        // ---- the region round it: its seed says which land it is
        if auswahl(ui, ID_LAND, [kx + pad_x, y, iw, ui.dp(50)], &t("Landstrich"), &t("100 × 60 km  ·  zwei Flugplätze, Städte, Dörfer"), self.wahl.land()) & EV_ACT != 0 {
            geaendert |= !self.wahl.land();
            self.wahl.karte = String::from("landstrich");
            aktion = Aktion::Klick;
        }
        y += ui.dp(50) + ui.dp(6);
        let zahl = format!("{}", self.wahl.samen);
        let (_, um) = waehler(ui, ID_SAMEN, &format!("{}: {zahl}", t("Startwert")), [kx + pad_x, y, iw, ui.dp(44)], &zahl, &t("Startwert: jeder ist ein anderes Land"), !self.wahl.land());
        if um != 0 {
            self.wahl.samen_weiter(um);
            geaendert = true;
        }
        y += ui.dp(44) + ui.dp(6);
        let name = t(self.wahl.himmel().0);
        let (_, um) = waehler(ui, ID_HIMMEL, &format!("{}: {name}", t("Himmel")), [kx + pad_x, y, iw, ui.dp(44)], &name, &t("Tageszeit und Wetter beim Start"), !self.wahl.land());
        if um != 0 {
            self.wahl.himmel_weiter(um);
            geaendert = true;
        }
        y += ui.dp(44) + ui.dp(10);
        let bild_w = iw.min(oben + kh - y - ui.dp(40)).max(ui.dp(60));
        let bx = kx + (kb - bild_w) / 2;
        if !(self.wahl.land() && self.landbild.as_ref().is_some_and(|l| l.0 == self.wahl.samen)) {
            ui.draw_color(0xFF0C_0E0A);
            ui.draw_rect(bx - 1, y - 1, bild_w + 2, bild_w + 2);
        }
        // (the land's own picture once it was made: its barracks on it)
        let land = self.landbild.as_ref().filter(|l| self.wahl.land() && l.0 == self.wahl.samen);
        let k = crate::landkarte::GANZ;
        let lw = iw.min((bild_w as f32 * (k[2] - k[0]) / (k[3] - k[1])) as i32);
        let lh = (lw as f32 * (k[3] - k[1]) / (k[2] - k[0])) as i32;
        match &self.vorschau {
            _ if land.is_some() => {
                let Some((_, b, ver)) = land else { return aktion };
                let (bx, ly) = (kx + (kb - lw) / 2, y + (bild_w - lh) / 2);
                ui.draw_color(0xFF0C_0E0A);
                ui.draw_rect(bx - 1, ly - 1, lw + 2, lh + 2);
                ui.draw_image(b, *ver, bx, ly, lw, lh);
                let k = crate::landkarte::GANZ.map(f64::from);
                for (n, q) in self.runde_hier().iter().flat_map(|r| r.kasernen.iter().enumerate()) {
                    let p = [bx as f64 + (q.ort[0] - k[0]) / (k[2] - k[0]) * lw as f64, ly as f64 + (q.ort[1] - k[1]) / (k[3] - k[1]) * lh as f64];
                    crate::landkarte::flagge(ui, p, if self.wahl.standort == Standort::Kaserne && self.wahl.kaserne.is_some_and(|w| w.0 == n) { 1.5 * e } else { 0.8 * e }, q.seite);
                }
            }
            Some((b, ver)) => ui.draw_image(b, *ver, bx, y, bild_w, bild_w),
            None => {
                ui.next_rect_px(bx, y + bild_w / 2 - ui.dp(10), bild_w, ui.dp(20));
                ui.text(TS_CAPTION | TX_SECONDARY | TX_CENTER, &t("Die Karte wird gezeichnet …"));
            }
        }
        if let Some(orte) = self.orte.filter(|_| land.is_none()) {
            let k = bild_w as f64 / (2.0 * (HALB + 240.0));
            let p = |o: [f64; 2]| [bx as f64 + (o[0] + HALB + 240.0) * k, y as f64 + (o[1] + HALB + 240.0) * k];
            let gewaehlt = self.wahl.standort as usize;
            for (i, o) in orte.iter().enumerate().filter(|(i, _)| *i != gewaehlt && Standort::ALLE[*i] != Standort::Fahrzeug).chain(core::iter::once((gewaehlt, &orte[gewaehlt]))).filter(|(i, _)| !Standort::ALLE[*i].nur_land()) {
                let q = p(*o);
                let an = i == gewaehlt;
                let r = if an { 6.5 } else { 4.5 } * e;
                ui.draw_color(0xFF10_1410);
                ui.draw_circle((q[0] * 256.0) as i32, (q[1] * 256.0) as i32, ((r + 2.0 * e) * 256.0) as i32, 0);
                ui.draw_color(if an { AMBER } else if Standort::ALLE[i] == Standort::Gegenseite { 0xFFE0_6050 } else { 0xFFE8_E8DE });
                ui.draw_circle((q[0] * 256.0) as i32, (q[1] * 256.0) as i32, (r * 256.0) as i32, 0);
                if an {
                    let name = t(Standort::ALLE[i].name());
                    let px = ui.dp(12);
                    let tw = crate::app::text_w(&name, px);
                    let tx = (q[0] as i32 - tw / 2).clamp(bx + ui.dp(6), bx + bild_w - tw - ui.dp(10));
                    let ty = if q[1] as i32 - ui.dp(32) > y { q[1] as i32 - ui.dp(30) } else { q[1] as i32 + ui.dp(12) };
                    ui.draw_color(0xD810_1410);
                    ui.draw_rrect(tx - ui.dp(5), ty - ui.dp(2), tw + ui.dp(12), ui.dp(18), ui.dp(3));
                    schrift(ui, tx, ty + ui.dp(12), &name, px, true, AMBER);
                }
            }
        }
        ui.next_rect_px(kx + pad_x, y + bild_w + ui.dp(8), iw, ui.dp(18));
        let zahl = |r: &Runde| { let n = |s: Option<u8>| r.kasernen.iter().filter(|k| k.seite == s).count(); [n(Some(0)), n(Some(1)), n(None)] };
        match self.runde_hier().map(zahl) {
            Some(zahl) => {
                // (the round: how it stands, to begin it anew)
                ui.text(TS_CAPTION | TX_SECONDARY, &fuell(&t("Die Runde läuft: Blau {}, Rot {}, frei {}"), &zahl.map(|n| format!("{n}"))));
                let kw = ui.dp(112);
                if knopf(ui, ID_RUNDE, &t("Neue Runde"), [kx + kb - pad_x - kw, y + bild_w + ui.dp(4), kw, ui.dp(26)], false, None, true) & EV_ACT != 0 {
                    (self.runde, self.runde_neu) = (None, true);
                    aktion = Aktion::Klick;
                }
            }
            None => {
                ui.text(TS_CAPTION | TX_SECONDARY, &t(if land.is_some() { "Das Land ist noch da: Es beginnt sofort." } else if self.wahl.land() { "Das Land entsteht beim Start: ein bis zwei Minuten." } else { "Weitere Karten folgen." }));
            }
        }
        // STANDORT
        let sx = kx + kb + spalt;
        let mut y = karte(ui, [sx, oben, kb, kh], &t("Standort"));
        let orte: Vec<(usize, Standort)> = Standort::ALLE.into_iter().enumerate().filter(|(_, o)| self.wahl.land() || !o.nur_land()).collect();
        // (below the list: the vehicle, or the two rows of the battle for a town)
        let weitraeumig = self.wahl.land() && kh >= ui.dp(600);
        // (the region has two more: in a low window without the lines under their names)
        let zh = ui.dp(48).min((kh - ui.dp(48) - ui.dp(if weitraeumig { 142 } else { 130 })) / orte.len() as i32).max(ui.dp(if self.wahl.land() { 24 } else { 38 }));
        let knapp = zh < ui.dp(38);
        for (i, o) in orte {
            // (one's own barracks: a list to go through)
            if o == Standort::Kaserne && self.runde_hier().is_some_and(|r| !r.eigene().is_empty()) {
                let an = self.wahl.standort == o;
                let (name, n, alle) = self.runde_hier().map_or((String::new(), 0, 0), |r| {
                    let eigene = r.eigene();
                    let k = self.wahl.kaserne.and_then(|w| eigene.iter().position(|e| *e == w.0)).unwrap_or(0);
                    (crate::landkarte::kasernenname(&r.kasernen[eigene[k]].name), k + 1, eigene.len())
                });
                let zeile = fuell(&t("{} von {} eigenen: dort beginnen"), &[format!("{n}"), format!("{alle}")]);
                let (ev, um) = waehler(ui, ID_ORT + i as u32, &name, [sx + pad_x, y, iw, zh - ui.dp(4)], &name, if knapp { "" } else { &zeile }, !an);
                if um != 0 || ev & EV_ACT != 0 {
                    geaendert |= self.kaserne_weiter(if an { um } else { 0 });
                }
                y += zh;
                continue;
            }
            if auswahl(ui, ID_ORT + i as u32, [sx + pad_x, y, iw, zh - ui.dp(4)], &t(o.name()), &if knapp { String::new() } else { t(o.text()) }, self.wahl.standort == o) & EV_ACT != 0 && self.wahl.standort != o && o != Standort::Kaserne {
                self.wahl.standort = o;
                geaendert = true;
            }
            y += zh;
        }
        y += ui.dp(6);
        let gefecht = self.wahl.gefecht();
        if !gefecht {
            ui.next_rect_px(sx + pad_x, y, iw, ui.dp(18));
            ui.text(TS_CAPTION | TX_SECONDARY, &t("Fahrzeug"));
            y += ui.dp(20);
        }
        let art = self.wahl.art();
        let name = art.map_or(String::new(), |a| String::from(a.name()));
        let farbe = art.map_or(0, seite);
        let zeile = t(if farbe == 1 { "Rote Seite" } else { "Blaue Seite" });
        let im = self.wahl.standort == Standort::Fahrzeug;
        let feld = [sx + pad_x, y, iw, ui.dp(52)];
        // (in the battle for a town: how it is when one comes, where one begins)
        let (ev, um) = if gefecht {
            let hoch = ui.dp(if weitraeumig { 48 } else { 42 });
            let (stadt, start) = (self.wahl.stadt(), self.wahl.start());
            for (id, was, name, zeile) in [(ID_STADT, "Die Stadt", stadt.1, stadt.2), (ID_START, "Startplatz", start.1, start.2)] {
                let titel = format!("{}: {}", t(was), t(name));
                let (_, um) = waehler(ui, id, &titel, [sx + pad_x, y, iw, hoch], &titel, &t(zeile), false);
                if um != 0 {
                    if id == ID_STADT { self.wahl.stadt_weiter(um) } else { self.wahl.start_weiter(um) }
                    geaendert = true;
                }
                y += hoch + ui.dp(3);
            }
            (0, 0)
        } else {
            waehler(ui, ID_FAHRZEUG, &format!("{}: {}", t("Fahrzeug"), name), feld, &name, &zeile, !im)
        };
        if um != 0 {
            self.fahrzeug_weiter(um);
            self.wahl.standort = Standort::Fahrzeug;
            geaendert = true;
        } else if ev & EV_ACT != 0 && !im {
            self.wahl.standort = Standort::Fahrzeug;
            geaendert = true;
        }
        y += if gefecht { ui.dp(5) } else { ui.dp(52) + ui.dp(10) };
        let rot = wahl_seite(&self.wahl) == 1;
        ui.draw_color(if rot { 0xFFC8_4A3C } else { 0xFF4A_7CC8 });
        ui.draw_rect(sx + pad_x, y + ui.dp(3), ui.dp(10), ui.dp(10));
        ui.next_rect_px(sx + pad_x + ui.dp(18), y - ui.dp(2), iw - ui.dp(18), ui.dp(40));
        ui.text(TS_CAPTION | TX_WRAP, &t(if rot { "Sie spielen Rot: Die Karte zeigt nur Rot, Bild auf und ab bleiben bei Rot." } else { "Sie spielen Blau: Die Karte zeigt nur Blau." }));
        // ---- the foot: back, what is chosen, start
        let fy = oben + kh + ui.dp(14);
        if knopf(ui, ID_ZURUECK, &t("Zurück"), [x0, fy + ui.dp(4), ui.dp(150), ui.dp(44)], false, None, true) & EV_ACT != 0 {
            aktion = Aktion::Zurueck;
        }
        let sw = ui.dp(220);
        let sr = [x0 + breit - sw, fy, sw, ui.dp(52)];
        let ev = platz(ui, ID_STARTEN, &t("Starten"), sr, true);
        ui.draw_color(if ev & (EV_HOVER | EV_HELD) != 0 { 0xFFFF_C46A } else { 0xFFE8_A23C });
        ui.draw_rrect(sr[0], sr[1], sr[2], sr[3], ui.dp(5));
        if ui.focus_ring(ev) {
            ui.draw_color(0xFFFF_FFFF);
            ui.draw_frame(sr[0] - ui.dp(3), sr[1] - ui.dp(3), sr[2] + ui.dp(6), sr[3] + ui.dp(6), ui.dp(7), ui.dp(2));
        }
        let st = t("Starten").to_uppercase();
        let px = ui.dp(18);
        let tw = crate::app::text_w(&st, px);
        schrift(ui, sr[0] + (sw - tw) / 2, sr[1] + sr[3] / 2 + ui.dp(7), &st, px, true, 0xFF14_1610);
        if ev & EV_ACT != 0 {
            aktion = Aktion::Starten;
        }
        let haupt = self.waffe(&self.wahl.haupt).map_or(t("keine"), |w| w.name.clone());
        let zweit = self.waffe(&self.wahl.zweit).map_or(t("keine"), |w| w.name.clone());
        let wo = match self.runde_hier().zip(self.wahl.kaserne).filter(|_| self.wahl.standort == Standort::Kaserne) {
            Some((r, k)) => crate::landkarte::kasernenname(&r.kasernen[k.0].name),
            None if im => format!("{} ({})", t(Standort::Fahrzeug.name()), name),
            None => t(self.wahl.standort.name()),
        };
        let mx = x0 + ui.dp(170);
        let mw = breit - ui.dp(170) - sw - ui.dp(20);
        ui.next_rect_px(mx, fy + ui.dp(4), mw, ui.dp(22));
        ui.text(TS_BODY_STRONG | TX_CENTER, &fuell(&if self.wahl.land() { t("{} und {}  ·  Munster  ·  {}").replace("Munster", &t("Landstrich")) } else { t("{} und {}  ·  Munster  ·  {}") }, &[haupt, zweit, wo]));
        ui.next_rect_px(mx, fy + ui.dp(28), mw, ui.dp(20));
        ui.text(TS_CAPTION | TX_SECONDARY | TX_CENTER, &t("Tab, Pfeile, Enter  ·  Pad: Kreuz, A, B  ·  Esc: zurück"));
        // ---- the arrows up and down and the pad's cross from row to row; the pad's left and right, A, B, Start
        let fokus = ui.focused();
        let wo_k = REIHE.iter().position(|&i| i == fokus);
        let mut schritt = pad.hoch as i32;
        if wo_k.is_some() {
            if ui.key(VK_UP) {
                schritt = -1;
            }
            if ui.key(VK_DOWN) {
                schritt = 1;
            }
        }
        if schritt != 0 {
            // (past the rows that are not there)
            let da = |id: u32| match id {
                ID_RUNDE => self.runde_hier().is_some(),
                ID_STADT | ID_START => self.wahl.gefecht(),
                ID_FAHRZEUG => !self.wahl.gefecht(),
                f if (ID_ORT..ID_ORT + Standort::ALLE.len() as u32).contains(&f) => self.wahl.land() || !Standort::ALLE[(f - ID_ORT) as usize].nur_land(),
                _ => true,
            };
            let mut k = wo_k.map_or(REIHE.len() - 1, |k| (k as i32 + schritt).rem_euclid(REIHE.len() as i32) as usize);
            while !da(REIHE[k]) {
                k = (k as i32 + schritt.signum()).rem_euclid(REIHE.len() as i32) as usize;
            }
            ui.focus(REIHE[k]);
        }
        if pad.quer != 0 {
            match fokus {
                ID_HAUPT | ID_ZWEIT => self.weiter(fokus == ID_ZWEIT, pad.quer as i32),
                ID_ROLLE => self.rolle_weiter(pad.quer as i32),
                ID_NATION => self.nation_weiter(pad.quer as i32),
                ID_FAHRZEUG => {
                    self.fahrzeug_weiter(pad.quer as i32);
                    self.wahl.standort = Standort::Fahrzeug;
                }
                ID_SAMEN => self.wahl.samen_weiter(pad.quer as i32),
                ID_STADT => self.wahl.stadt_weiter(pad.quer as i32),
                ID_START => self.wahl.start_weiter(pad.quer as i32),
                ID_HIMMEL => self.wahl.himmel_weiter(pad.quer as i32),
                f if f == ID_ORT + Standort::Kaserne as u32 => geaendert |= self.kaserne_weiter(pad.quer as i32),
                _ => {}
            }
            geaendert |= matches!(fokus, ID_HAUPT | ID_ZWEIT | ID_ROLLE | ID_NATION | ID_FAHRZEUG | ID_STADT | ID_START | ID_SAMEN | ID_HIMMEL);
        }
        if pad.a {
            match fokus {
                ID_HAUPT | ID_ZWEIT => {
                    self.weiter(fokus == ID_ZWEIT, 1);
                    geaendert = true;
                }
                ID_ROLLE => {
                    self.rolle_weiter(1);
                    geaendert = true;
                }
                ID_NATION => {
                    self.nation_weiter(1);
                    geaendert = true;
                }
                ID_FAHRZEUG => {
                    self.wahl.standort = Standort::Fahrzeug;
                    geaendert = true;
                }
                f if (ID_ORT..ID_ORT + Standort::ALLE.len() as u32).contains(&f) => {
                    let o = Standort::ALLE[(f - ID_ORT) as usize];
                    if o == Standort::Kaserne {
                        geaendert |= self.kaserne_weiter(0);
                    } else {
                        self.wahl.standort = o;
                        geaendert = true;
                    }
                }
                ID_KARTE | ID_LAND => {
                    self.wahl.karte = String::from(if fokus == ID_LAND { "landstrich" } else { "munster" });
                    geaendert = true;
                }
                ID_RUNDE => (self.runde, self.runde_neu) = (None, true),
                ID_ZURUECK => aktion = Aktion::Zurueck,
                ID_STARTEN => aktion = Aktion::Starten,
                _ => {}
            }
        }
        if pad.b {
            aktion = Aktion::Zurueck;
        }
        if pad.start {
            aktion = Aktion::Starten;
        }
        if geaendert {
            self.sichern();
            if aktion == Aktion::Nichts {
                aktion = Aktion::Klick;
            }
        }
        aktion
    }
}

/// the vehicles' kinds the player can begin in: those there are, the jet too
pub fn fahrzeuge(hat: impl Fn(Art) -> bool) -> Vec<Art> {
    Art::ALLE.into_iter().filter(|a| hat(*a) && !a.nachlaeufer()).collect()
}
