// geraete -- (wave 5) the devices on the workshop's bench and the customers who bring them, from their data files
// (apps/game2/content/spiel/geraete/geraete.jfs, the scripts of the models read the same one; kunden.jfs)
//
//   Geraet       a device: its measures on the bench, the two views of it (at work, running), its parts from outside in, its
//                wheels with the speeds their teeth give, what swings, the faults it can have
//   Teil         what the hands take: the tool for it, where it is, what lies over it, where it goes out
//   Fehler       a fault: the part, its kind, the words for it, the spare part with its notes (the first one fits)
//   Kunde        a job: whose, which device with which faults, what they pay and how, the quest that tells it
//   Daten        both files read and checked; eingebaut() the built-in ones

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::Vec3;

use crate::daten::{Daten as Datei, Wert};

pub const GERAETE_JFS: &str = include_str!("../../content/spiel/geraete/geraete.jfs");
pub const KUNDEN_JFS: &str = include_str!("../../content/spiel/geraete/kunden.jfs");

/// the tools in the order of their numbers (the German key of each name)
pub const WERKZEUGE: [&str; 5] = ["Hand", "Schraubenzieher", "Pinzette", "Zange", "Pinsel"];
pub const HAND: u8 = 0;
pub const PINSEL: u8 = 4;

/// where the things beside the devices stand in the model (content/spiel/geraete/alle.jfs, sachen.jfs: PLATZ): name, x
pub const SACHEN: [(&str, f64); 7] = [("unterlage", -2.0), ("schraubenzieher", -1.4), ("pinzette", -1.3), ("zange", -1.2), ("pinsel", -1.1), ("zettel", -0.9), ("feld", -0.7)];

/// what is wrong with a part
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schaden {
    /// broken, bent, worn: out with it, another one in
    Kaputt,
    /// it is not there: another one in
    Fehlt,
    /// the brush
    Schmutz,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Teil {
    pub id: String,
    /// its name (German key)
    pub name: String,
    pub werkzeug: u8,
    /// its middle and how far around it one hits it (the device's frame and metres)
    pub ort: Vec3,
    pub r: f64,
    /// the parts over it (a bit each): they must be out before it can be touched
    pub ueber: u32,
    /// the part it sits on and goes with
    pub mit: Option<u8>,
    /// the way out
    pub weg: Vec3,
}

/// a wheel: its axis, its speed in degrees a beat (continuous devices: a second)
#[derive(Clone, Debug, PartialEq)]
pub struct Rad {
    pub id: String,
    pub ort: Vec3,
    pub um: Vec3,
    pub grad: f64,
}

/// what swings to and fro: its axis, its amplitude in degrees
#[derive(Clone, Debug, PartialEq)]
pub struct Schwinger {
    pub id: String,
    pub ort: Vec3,
    pub um: Vec3,
    pub grad: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fehler {
    pub id: String,
    pub teil: u8,
    pub art: Schaden,
    /// what one sees (German key)
    pub befund: String,
    /// the spare part's name, the form of its note with two "{}" (German keys), the notes: the first one fits
    pub ersatz: String,
    pub form: String,
    pub zettel: Vec<[f64; 2]>,
}

/// what it sounds like when it runs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Klangart {
    /// a clock: 0 a watch, 1 a clock of the house
    Uhr(u8),
    Spieluhr,
    Spielwerk,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Geraet {
    pub id: String,
    pub name: String,
    /// where it stands in the model (x, z)
    pub platz: [f64; 2],
    /// metres on the bench per metre of the model
    pub mass: f64,
    /// its size seen from the room against that on the bench (1; a pocket watch lies there large)
    pub echt: f64,
    /// the view when it runs: what the camera looks at, from how far (bench metres), how steeply (degrees)
    pub mitte: Vec3,
    pub abstand: f64,
    pub hoch: f64,
    /// the view at work
    pub werk: Vec3,
    pub nah: f64,
    pub werkhoch: f64,
    /// how it is turned when it runs (degrees about y: a clock shows its dial)
    pub zeigt: f64,
    /// it turns over then (a pocket watch has its dial below)
    pub kippt: bool,
    pub klang: Klangart,
    /// seconds a beat; it moves on without beats
    pub takt: f64,
    pub stetig: bool,
    pub teile: Vec<Teil>,
    pub raeder: Vec<Rad>,
    pub schwingt: Vec<Schwinger>,
    pub fehler: Vec<Fehler>,
}

impl Geraet {
    pub fn teil(&self, id: &str) -> Option<u8> {
        self.teile.iter().position(|t| t.id == id).map(|k| k as u8)
    }

    /// the parts that have this one over them
    pub fn darunter(&self, i: u8) -> u32 {
        self.teile.iter().enumerate().filter(|(_, t)| t.ueber & (1 << i) != 0).fold(0, |m, (k, _)| m | 1 << k)
    }
}

/// how a customer pays
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zahlt {
    /// when the piece is fetched
    Gleich,
    /// with the next customer
    Spaeter,
    /// part of it in kind (Kunde::ware)
    Ware,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kunde {
    /// its name in the story: the quest, the flags ID.heil and ID.geholt
    pub id: String,
    /// who it is (German key)
    pub wer: String,
    pub geraet: u8,
    pub fehler: Vec<u8>,
    /// Pfennig
    pub lohn: i64,
    pub zahlt: Zahlt,
    /// an item of dinge.txt
    pub ware: String,
    /// seconds until it is fetched, until the next one comes
    pub holt: f64,
    pub dann: f64,
    /// what happens in the story when the device is open, a spare part is taken, it runs again (effects)
    pub offen: String,
    pub genommen: String,
    pub heil: String,
    /// brought by a person of the town and carried back by the player (no letter on the counter, no shelf)
    pub bote: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Daten {
    pub geraete: Vec<Geraet>,
    pub kunden: Vec<Kunde>,
}

fn v3(w: &Wert, f: &str, wo: &str) -> Result<Vec3, String> {
    let a = w.get(f).and_then(|v| v.zahlen::<3>()).ok_or_else(|| format!("{wo}: {f} ist kein [x, y, z]"))?;
    Ok(Vec3::new(a[0], a[1], a[2]))
}

fn zahl(w: &Wert, f: &str, wo: &str) -> Result<f64, String> {
    w.get(f).and_then(|v| v.zahl()).filter(|z| z.is_finite()).ok_or_else(|| format!("{wo}: {f} fehlt"))
}

fn text(w: &Wert, f: &str, wo: &str) -> Result<String, String> {
    w.get(f).and_then(|v| v.text()).map(String::from).ok_or_else(|| format!("{wo}: {f} fehlt"))
}

fn liste<'a>(w: &'a Wert, f: &str, wo: &str) -> Result<&'a [Wert], String> {
    w.get(f).and_then(|v| v.liste()).ok_or_else(|| format!("{wo}: {f} fehlt"))
}

fn wahr(w: &Wert, f: &str) -> bool {
    matches!(w.get(f), Some(Wert::Bool(true)))
}

fn geraet(w: &Wert) -> Result<Geraet, String> {
    let id = text(w, "id", "ein Gerät")?;
    let wo = format!("geraete.jfs, {id}");
    let namen: Vec<String> = liste(w, "teile", &wo)?.iter().map(|t| text(t, "id", &wo)).collect::<Result<_, _>>()?;
    if namen.len() > 24 {
        return Err(format!("{wo}: {} Teile", namen.len()));
    }
    let nr = |n: &str| namen.iter().position(|x| x == n).map(|k| k as u8).ok_or_else(|| format!("{wo}: kein Teil „{n}“"));
    let mut teile = Vec::new();
    for t in liste(w, "teile", &wo)? {
        let tid = text(t, "id", &wo)?;
        let two = format!("{wo} {tid}");
        let mut ueber = 0;
        for u in liste(t, "ueber", &two)? {
            ueber |= 1 << nr(u.text().unwrap_or(""))?;
        }
        let werkzeug = zahl(t, "werkzeug", &two)?;
        if !(0.0..WERKZEUGE.len() as f64).contains(&werkzeug) {
            return Err(format!("{two}: werkzeug {werkzeug}"));
        }
        let mit = match t.get("mit").and_then(|m| m.text()) {
            Some(m) => Some(nr(m)?),
            None => None,
        };
        teile.push(Teil { id: tid, name: text(t, "name", &two)?, werkzeug: werkzeug as u8, ort: v3(t, "ort", &two)?, r: zahl(t, "r", &two)?, ueber, mit, weg: v3(t, "weg", &two)? });
    }
    // the wheels: the first turns once, each other by the teeth of the one that drives it and its own pinion; then all of
    // them so that the named one has its degrees a beat
    let mut raeder: Vec<Rad> = Vec::new();
    let mut zaehne: Vec<f64> = Vec::new();
    for r in liste(w, "raeder", &wo)? {
        let rid = text(r, "id", &wo)?;
        let rwo = format!("{wo} Rad {rid}");
        let an = text(r, "an", &rwo)?;
        let mal = if an.is_empty() {
            1.0
        } else {
            let k = raeder.iter().position(|x| x.id == an).ok_or_else(|| format!("{rwo}: kein Rad „{an}“ davor"))?;
            let trieb = zahl(r, "trieb", &rwo)?;
            if !(trieb >= 1.0) {
                return Err(format!("{rwo}: trieb {trieb}"));
            }
            -raeder[k].grad * zaehne[k].max(1.0) / trieb
        };
        raeder.push(Rad { id: rid, ort: v3(r, "ort", &rwo)?, um: v3(r, "um", &rwo)?, grad: mal });
        zaehne.push(zahl(r, "z", &rwo)?);
    }
    let bezug = text(w, "bezug", &wo)?;
    let k = raeder.iter().find(|r| r.id == bezug).map(|r| r.grad).ok_or_else(|| format!("{wo}: bezug „{bezug}“"))?;
    let k = zahl(w, "grad", &wo)? / k;
    for r in raeder.iter_mut() {
        r.grad *= k;
    }
    let mut schwingt = Vec::new();
    for s in liste(w, "schwingt", &wo)? {
        schwingt.push(Schwinger { id: text(s, "id", &wo)?, ort: v3(s, "ort", &wo)?, um: v3(s, "um", &wo)?, grad: zahl(s, "grad", &wo)? });
    }
    let mut fehler = Vec::new();
    for f in liste(w, "fehler", &wo)? {
        let fid = text(f, "id", &wo)?;
        let fwo = format!("{wo} Fehler {fid}");
        let art = match text(f, "art", &fwo)?.as_str() {
            "bruch" | "verbogen" | "abgenutzt" => Schaden::Kaputt,
            "fehlt" => Schaden::Fehlt,
            "schmutz" => Schaden::Schmutz,
            a => return Err(format!("{fwo}: art „{a}“")),
        };
        let zettel: Vec<[f64; 2]> = liste(f, "zettel", &fwo)?.iter().map(|z| z.zahlen::<2>().ok_or_else(|| format!("{fwo}: ein Zettel ist kein [a, b]"))).collect::<Result<_, _>>()?;
        if (art == Schaden::Schmutz) != zettel.is_empty() || !zettel.is_empty() && zettel.len() != FAECHER {
            return Err(format!("{fwo}: {} Zettel", zettel.len()));
        }
        // (several look alike, none is the same)
        if zettel.iter().enumerate().any(|(i, a)| zettel[..i].contains(a)) {
            return Err(format!("{fwo}: zwei gleiche Zettel"));
        }
        fehler.push(Fehler { id: fid, teil: nr(&text(f, "teil", &fwo)?)?, art, befund: text(f, "befund", &fwo)?, ersatz: text(f, "ersatz", &fwo)?, form: text(f, "form", &fwo)?, zettel });
    }
    let klang = match text(w, "klang", &wo)?.as_str() {
        "uhr_klein" => Klangart::Uhr(0),
        "uhr_mittel" => Klangart::Uhr(1),
        "spieluhr" => Klangart::Spieluhr,
        "spielwerk" => Klangart::Spielwerk,
        k => return Err(format!("{wo}: klang „{k}“")),
    };
    let platz = w.get("platz").and_then(|p| p.zahlen::<2>()).ok_or_else(|| format!("{wo}: platz fehlt"))?;
    Ok(Geraet {
        name: text(w, "name", &wo)?,
        platz,
        mass: zahl(w, "mass", &wo)?,
        echt: w.get("echt").and_then(|v| v.zahl()).unwrap_or(1.0),
        mitte: v3(w, "mitte", &wo)?,
        abstand: zahl(w, "abstand", &wo)?,
        hoch: zahl(w, "hoch", &wo)?,
        werk: v3(w, "werk", &wo)?,
        nah: zahl(w, "nah", &wo)?,
        werkhoch: zahl(w, "werkhoch", &wo)?,
        zeigt: zahl(w, "zeigt", &wo)?,
        kippt: wahr(w, "kippt"),
        klang,
        takt: zahl(w, "takt", &wo)?,
        stetig: wahr(w, "stetig"),
        teile,
        raeder,
        schwingt,
        fehler,
        id,
    })
}

/// the spare parts laid out at once
pub const FAECHER: usize = 4;

fn kunde(w: &Wert, geraete: &[Geraet]) -> Result<Kunde, String> {
    let id = text(w, "id", "ein Kunde")?;
    let wo = format!("kunden.jfs, {id}");
    let g = text(w, "geraet", &wo)?;
    let geraet = geraete.iter().position(|x| x.id == g).ok_or_else(|| format!("{wo}: kein Gerät „{g}“"))?;
    let mut fehler = Vec::new();
    for f in liste(w, "fehler", &wo)? {
        let n = f.text().unwrap_or("");
        fehler.push(geraete[geraet].fehler.iter().position(|x| x.id == n).ok_or_else(|| format!("{wo}: {g} hat keinen Fehler „{n}“"))? as u8);
    }
    let zahlt = match text(w, "zahlt", &wo)?.as_str() {
        "gleich" => Zahlt::Gleich,
        "spaeter" => Zahlt::Spaeter,
        "ware" => Zahlt::Ware,
        z => return Err(format!("{wo}: zahlt „{z}“")),
    };
    Ok(Kunde {
        wer: text(w, "wer", &wo)?,
        geraet: geraet as u8,
        fehler,
        lohn: zahl(w, "lohn", &wo)? as i64,
        zahlt,
        ware: w.get("ware").and_then(|v| v.text()).map(String::from).unwrap_or_default(),
        holt: zahl(w, "holt", &wo)?,
        dann: zahl(w, "dann", &wo)?,
        offen: text(w, "offen", &wo)?,
        genommen: text(w, "genommen", &wo)?,
        heil: text(w, "heil", &wo)?,
        bote: wahr(w, "bote"),
        id,
    })
}

impl Daten {
    pub fn eingebaut() -> Result<Daten, String> {
        Daten::lesen(GERAETE_JFS, KUNDEN_JFS)
    }

    pub fn lesen(g: &str, k: &str) -> Result<Daten, String> {
        let d = Datei::lesen(g).map_err(|e| format!("geraete.jfs: {e}"))?;
        let geraete: Vec<Geraet> = d.get("geraete").and_then(|v| v.liste()).ok_or("geraete.jfs: geraete fehlt")?.iter().map(geraet).collect::<Result<_, _>>()?;
        let d = Datei::lesen(k).map_err(|e| format!("kunden.jfs: {e}"))?;
        let kunden: Vec<Kunde> = d.get("kunden").and_then(|v| v.liste()).ok_or("kunden.jfs: kunden fehlt")?.iter().map(|w| kunde(w, &geraete)).collect::<Result<_, _>>()?;
        if geraete.is_empty() || kunden.is_empty() {
            return Err(String::from("geraete.jfs, kunden.jfs: leer"));
        }
        Ok(Daten { geraete, kunden })
    }

    /// every text the player can read (German keys), for the catalogue's check
    pub fn texte(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        let mut dazu = |s: &str| {
            if !s.is_empty() && !v.iter().any(|x| x == s) {
                v.push(String::from(s));
            }
        };
        for g in &self.geraete {
            dazu(&g.name);
            for t in &g.teile {
                dazu(&t.name);
            }
            for f in &g.fehler {
                dazu(&f.befund);
                dazu(&f.ersatz);
                dazu(&f.form);
            }
        }
        for k in &self.kunden {
            dazu(&k.wer);
        }
        v
    }
}
