// erzaehlung -- (wave 5, the story) the data of the six chapters: what kapitel.rs plays and the window shows, read from
// apps/game2/content/spiel/geschichte (kapitel_orte.jfs, zeichen.jfs, kassenbuch.jfs, the timelines film_*.txt)
//
//   orte          the story's places by name; `nil`: named, but not built yet (the castle: whoever builds it writes the point)
//   leute         the people of the story: what they say (a dialog), how they look, where they stand while which condition holds
//   dinge         things to use at a place (a dialog each)
//   ausloeser     circles on the ground that set something when the player comes there
//   filme         the cutscenes: lib/game's timelines, whom their figures show, when it is black, and (bezug) the place their
//                 coordinates count from
//   besuch        how a customer walks into the workshop (its house frame)
//   zeichen, seiten, notizen   the great-uncle's marks, the pages of his cash book, the player's notebook
//
// probleme() is the content's check: every text file against the items, quests and timelines there are, every place a name uses.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::cutscene::Timeline;
use game::story::{Cond, Effects, Known, Problem, Refs, Story};
use physics::Vec3;

use crate::daten::{Daten, Wert};
use crate::gelaende::Gelaende;
use crate::orte::{gier_von, Ort};
use crate::passanten::{Art, Haltung};
use crate::zug::Gleis;

pub const ORTE_JFS: &str = include_str!("../../content/spiel/geschichte/kapitel_orte.jfs");
pub const ZEICHEN_JFS: &str = include_str!("../../content/spiel/geschichte/zeichen.jfs");
pub const KASSENBUCH_JFS: &str = include_str!("../../content/spiel/geschichte/kassenbuch.jfs");
/// the cutscenes' timelines, in the order a save numbers them
pub const FILME: [(&str, &str); 4] = [
    ("ankunft", include_str!("../../content/spiel/geschichte/film_ankunft.txt")),
    ("onkel", include_str!("../../content/spiel/geschichte/film_onkel.txt")),
    ("nachtfuhre", include_str!("../../content/spiel/geschichte/film_nachtfuhre.txt")),
    ("stadtfest", include_str!("../../content/spiel/geschichte/film_stadtfest.txt")),
];

/// the chapters' quests, in their order
pub const KAPITEL: [&str; 6] = ["kapitel1", "kapitel2", "kapitel3", "kapitel4", "kapitel5", "kapitel6"];

/// where somebody stands while a condition holds
#[derive(Clone, Debug)]
pub struct Stelle {
    pub wenn: Option<Cond>,
    /// a named place, or a point of its own
    pub name: Option<String>,
    pub ort: Option<Ort>,
}

/// a person of the story
#[derive(Clone, Debug)]
pub struct Mensch {
    pub name: String,
    pub hinweis: String,
    pub dialog: String,
    pub art: Art,
    pub aussehen: u32,
    pub haltung: Haltung,
    pub stellen: Vec<Stelle>,
}

/// something to use at a named place
#[derive(Clone, Debug)]
pub struct Ding {
    pub name: String,
    pub ort: String,
    pub hinweis: String,
    pub dialog: String,
    pub wenn: Option<Cond>,
}

/// a circle on the ground
#[derive(Clone, Debug)]
pub struct Ausloeser {
    pub name: String,
    pub ort: String,
    pub radius: f64,
    pub wenn: Cond,
    pub tut: Effects,
}

/// whom a figure of a timeline shows
#[derive(Clone, Debug)]
pub struct Darsteller {
    pub figur: String,
    pub art: Art,
    pub aussehen: u32,
}

/// a cutscene
#[derive(Clone, Debug)]
pub struct Filmdaten {
    pub name: String,
    pub tl: Timeline,
    /// its coordinates count from this place (turned with its view); None: the town's own
    pub bezug: Option<String>,
    /// the player's figure is seen from this tick on
    pub held_ab: u32,
    /// black: from, to, the ticks it takes to become so before and to clear after
    pub schwarz: Vec<[u32; 4]>,
    pub darsteller: Vec<Darsteller>,
}

/// a mark of the great-uncle in a part of a device
#[derive(Clone, Debug)]
pub struct Zeichen {
    pub kunde: String,
    pub teil: String,
    pub tag: String,
    pub notiz: String,
}

/// a line of the cash book
#[derive(Clone, Debug)]
pub struct Eintrag {
    pub tag: String,
    pub text: String,
    pub ein: i64,
    pub aus: i64,
    pub nachts: bool,
    pub strich: bool,
}

/// a double page of the cash book
#[derive(Clone, Debug)]
pub struct Seite {
    pub monat: String,
    pub zeilen: Vec<Eintrag>,
}

/// a line of the player's notebook
#[derive(Clone, Debug)]
pub struct Notiz {
    pub gruppe: String,
    pub wenn: Cond,
    pub text: String,
}

/// how a customer comes in: ways in the workshop's house frame [x, z] from the street to the counter, who comes for which device
#[derive(Clone, Debug)]
pub struct Besuch {
    pub wege: Vec<Vec<[f64; 2]>>,
    /// from this point of each way on it is inside (counted from the end)
    pub leute: Vec<(String, Art, u32)>,
}

/// the story's data
#[derive(Clone, Debug)]
pub struct Erzaehlung {
    pub orte: Vec<(String, Option<Ort>)>,
    pub leute: Vec<Mensch>,
    pub dinge: Vec<Ding>,
    pub ausloeser: Vec<Ausloeser>,
    pub filme: Vec<Filmdaten>,
    pub zeichen: Vec<Zeichen>,
    pub seiten: Vec<Seite>,
    pub notizen: Vec<Notiz>,
    pub besuch: Besuch,
    pub gleis: Gleis,
}

fn text(w: &Wert, n: &str, wo: &str) -> Result<String, String> {
    w.get(n).and_then(|v| v.text()).map(String::from).ok_or_else(|| format!("{wo}: {n} fehlt"))
}

fn zahl(w: &Wert, n: &str) -> Option<f64> {
    w.get(n).and_then(|v| v.zahl())
}

fn wenn(w: &Wert, wo: &str) -> Result<Option<Cond>, String> {
    match w.get("wenn").and_then(|v| v.text()) {
        None | Some("") => Ok(None),
        Some(t) => Cond::parse(t).map(Some).map_err(|e| format!("{wo}: wenn: {e}")),
    }
}

fn ort(w: &Wert, wo: &str) -> Result<Ort, String> {
    let p = w.get("ort").and_then(|v| v.zahlen::<3>()).ok_or_else(|| format!("{wo}: ort [x, y, z] fehlt"))?;
    let b = w.get("blick").and_then(|v| v.zahlen::<2>()).ok_or_else(|| format!("{wo}: blick [dx, dz] fehlt"))?;
    Ok(Ort { ort: Vec3::new(p[0], p[1], p[2]), gier: gier_von(b[0], b[1]) })
}

fn art(w: &Wert, wo: &str) -> Result<(Art, u32), String> {
    let a = match text(w, "art", wo)?.as_str() {
        "arbeiter" => Art::Arbeiter,
        "buerger" => Art::Buerger,
        "dame" => Art::Dame,
        "magd" => Art::Magd,
        "alter" => Art::Alter,
        "alte" => Art::Alte,
        "junge" => Art::Junge,
        "maedchen" => Art::Maedchen,
        x => return Err(format!("{wo}: die Art „{x}“ gibt es nicht")),
    };
    Ok((a, zahl(w, "aussehen").unwrap_or(0.0) as u32))
}

fn liste<'a>(d: &'a Daten, n: &str) -> Result<&'a [Wert], String> {
    d.get(n).and_then(|v| v.liste()).ok_or_else(|| format!("{n} fehlt"))
}

impl Erzaehlung {
    /// the built-in files
    pub fn eingebaut(gelaende: &Arc<Gelaende>) -> Result<Erzaehlung, String> {
        let mut e = Erzaehlung::lesen(ORTE_JFS, gelaende).map_err(|e| format!("kapitel_orte.jfs: {e}"))?;
        let z = Daten::lesen(ZEICHEN_JFS).map_err(|e| format!("zeichen.jfs: {e}"))?;
        for w in liste(&z, "zeichen")? {
            e.zeichen.push(Zeichen { kunde: text(w, "kunde", "zeichen")?, teil: text(w, "teil", "zeichen")?, tag: text(w, "tag", "zeichen")?, notiz: text(w, "notiz", "zeichen")? });
        }
        let k = Daten::lesen(KASSENBUCH_JFS).map_err(|e| format!("kassenbuch.jfs: {e}"))?;
        for w in liste(&k, "seiten")? {
            let mut zeilen = Vec::new();
            for q in w.get("zeilen").and_then(|v| v.liste()).ok_or("kassenbuch.jfs: zeilen fehlt")? {
                let ja = |n: &str| q.get(n) == Some(&Wert::Bool(true));
                zeilen.push(Eintrag { tag: text(q, "tag", "kassenbuch")?, text: text(q, "text", "kassenbuch")?, ein: zahl(q, "ein").unwrap_or(0.0) as i64, aus: zahl(q, "aus").unwrap_or(0.0) as i64, nachts: ja("nachts"), strich: ja("strich") });
            }
            e.seiten.push(Seite { monat: text(w, "monat", "kassenbuch")?, zeilen });
        }
        Ok(e)
    }

    /// kapitel_orte.jfs and the timelines it names (the file gives heights over the flat plan, here every place lies on the ground;
    /// a timeline of the town's own coordinates stays as it is: kapitel.rs lifts its points as it shows them)
    pub fn lesen(src: &str, gelaende: &Arc<Gelaende>) -> Result<Erzaehlung, String> {
        let d = Daten::lesen(src)?;
        let ort = |w: &Wert, wo: &str| ort(w, wo).map(|o| Ort { ort: gelaende.welt(o.ort), ..o });
        let mut orte = Vec::new();
        for (n, w) in d.get("orte").and_then(|v| v.felder()).ok_or("orte fehlt")? {
            orte.push((n.clone(), if *w == Wert::Nil { None } else { Some(ort(w, n)?) }));
        }
        let mut leute = Vec::new();
        for w in liste(&d, "leute")? {
            let name = text(w, "name", "leute")?;
            let (art, aussehen) = art(w, &name)?;
            let haltung = match w.get("haltung").and_then(|v| v.text()).unwrap_or("steht") {
                "steht" => Haltung::Steht,
                "wartet" => Haltung::Wartet,
                "schaut" => Haltung::Schaut,
                "sitzt" => Haltung::Sitzt,
                "fegt" => Haltung::Fegt,
                x => return Err(format!("{name}: die Haltung „{x}“ gibt es nicht")),
            };
            let mut stellen = Vec::new();
            for q in w.get("stellen").and_then(|v| v.liste()).ok_or_else(|| format!("{name}: stellen fehlt"))? {
                let n = q.get("bei").and_then(|v| v.text()).map(String::from);
                stellen.push(Stelle { wenn: wenn(q, &name)?, ort: if n.is_none() { Some(ort(q, &name)?) } else { None }, name: n });
            }
            leute.push(Mensch { hinweis: text(w, "hinweis", &name)?, dialog: text(w, "dialog", &name)?, name, art, aussehen, haltung, stellen });
        }
        let mut dinge = Vec::new();
        for w in liste(&d, "dinge")? {
            let name = text(w, "name", "dinge")?;
            dinge.push(Ding { ort: text(w, "bei", &name)?, hinweis: text(w, "hinweis", &name)?, dialog: text(w, "dialog", &name)?, wenn: wenn(w, &name)?, name });
        }
        let mut ausloeser = Vec::new();
        for w in liste(&d, "ausloeser")? {
            let name = text(w, "name", "ausloeser")?;
            let tut = Effects::parse(&text(w, "tut", &name)?).map_err(|e| format!("{name}: tut: {e}"))?;
            ausloeser.push(Ausloeser { ort: text(w, "bei", &name)?, radius: zahl(w, "radius").ok_or_else(|| format!("{name}: radius fehlt"))?, wenn: wenn(w, &name)?.unwrap_or_else(Cond::always), tut, name });
        }
        let mut filme = Vec::new();
        for (name, src) in FILME {
            let tl = Timeline::parse(src).map_err(|e| format!("film_{name}.txt: {e}"))?;
            let w = liste(&d, "filme")?.iter().find(|w| w.get("name").and_then(|v| v.text()) == Some(name)).ok_or_else(|| format!("filme: {name} fehlt"))?;
            let mut schwarz = Vec::new();
            for q in w.get("schwarz").and_then(|v| v.liste()).unwrap_or(&[]) {
                let z = q.zahlen::<4>().ok_or_else(|| format!("{name}: schwarz [von, bis, vorher, nachher]"))?;
                schwarz.push([z[0] as u32, z[1] as u32, z[2] as u32, z[3] as u32]);
            }
            let mut darsteller = Vec::new();
            for q in w.get("darsteller").and_then(|v| v.liste()).unwrap_or(&[]) {
                let (art, aussehen) = art(q, name)?;
                darsteller.push(Darsteller { figur: text(q, "figur", name)?, art, aussehen });
            }
            filme.push(Filmdaten { name: String::from(name), tl, bezug: w.get("bezug").and_then(|v| v.text()).map(String::from), held_ab: zahl(w, "held_ab").unwrap_or(0.0) as u32, schwarz, darsteller });
        }
        let mut notizen = Vec::new();
        for w in liste(&d, "notizen")? {
            notizen.push(Notiz { gruppe: text(w, "gruppe", "notizen")?, wenn: wenn(w, "notizen")?.unwrap_or_else(Cond::always), text: text(w, "text", "notizen")? });
        }
        let b = d.get("besuch").ok_or("besuch fehlt")?;
        let mut wege = Vec::new();
        for q in b.get("wege").and_then(|v| v.liste()).ok_or("besuch.wege fehlt")? {
            let w: Option<Vec<[f64; 2]>> = q.liste().map(|l| l.iter().filter_map(|p| p.zahlen::<2>()).collect());
            wege.push(w.filter(|w| w.len() >= 3).ok_or("besuch.wege: drei Punkte [x, z]")?);
        }
        let mut gaeste = Vec::new();
        for q in b.get("leute").and_then(|v| v.liste()).ok_or("besuch.leute fehlt")? {
            let (a, n) = art(q, "besuch")?;
            gaeste.push((text(q, "kunde", "besuch")?, a, n));
        }
        let gleis = Gleis::lesen(&d, gelaende)?;
        Ok(Erzaehlung { orte, leute, dinge, ausloeser, filme, zeichen: Vec::new(), seiten: Vec::new(), notizen, besuch: Besuch { wege, leute: gaeste }, gleis })
    }

    /// a named place (None: it is not built yet, or there is no such name)
    pub fn ort(&self, name: &str) -> Option<Ort> {
        self.orte.iter().find(|(n, _)| n == name).and_then(|(_, o)| *o)
    }

    /// the point of a place, for tests and for whoever builds it
    pub fn setze_ort(&mut self, name: &str, ort: Ort) -> bool {
        match self.orte.iter_mut().find(|(n, _)| n == name) {
            Some(o) => {
                o.1 = Some(ort);
                true
            }
            None => false,
        }
    }

    /// every text of it the player can read (the window's catalogue has a row for each): the cutscenes' lines, what the hints say, the
    /// marks, the cash book, the notebook
    pub fn texte(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for f in &self.filme {
            v.extend(f.tl.texts.iter().map(|c| c.text.text.clone()));
        }
        v.extend(self.leute.iter().map(|l| l.hinweis.clone()));
        v.extend(self.dinge.iter().map(|d| d.hinweis.clone()));
        v.push(String::from("Die Zeichen"));
        v.extend(self.zeichen.iter().map(|z| z.notiz.clone()));
        for s in &self.seiten {
            v.push(s.monat.clone());
            v.extend(s.zeilen.iter().map(|z| z.text.clone()));
        }
        for n in &self.notizen {
            v.push(n.gruppe.clone());
            v.push(n.text.clone());
        }
        v.retain(|t| !t.is_empty());
        v
    }

    /// the name over a cutscene's line: that of the person's own talk.  (An id may mean somebody else in another file: at the workshop's
    /// counter `rat` is the town hall's usher, in the story the mayor.)  The player's figure is „Sie“; None: nobody has this id
    pub fn sprecher<'a>(&self, dialoge: &'a [(String, game::story::Dialog)], id: &str) -> Option<&'a str> {
        let id = if id == "held" { "du" } else { id };
        let eigen = self.leute.iter().find(|m| m.name == id).map_or("", |m| m.dialog.as_str());
        let von = |d: &'a game::story::Dialog| d.speakers.iter().find(|q| q.id == id).and_then(|q| q.name.as_ref()).map(|n| n.text.as_str());
        dialoge.iter().find(|(n, _)| n == eigen).and_then(|(_, d)| von(d)).or_else(|| dialoge.iter().find_map(|(_, d)| von(d)))
    }

    pub fn film(&self, name: &str) -> Option<usize> {
        self.filme.iter().position(|f| f.name == name)
    }

    /// where a person's place is
    pub fn stelle(&self, s: &Stelle) -> Option<Ort> {
        match &s.name {
            Some(n) => self.ort(n),
            None => s.ort,
        }
    }

    /// what the content's check finds: the timelines, the places' names, the conditions
    pub fn probleme(&self, story: &Story, dialoge: &[(String, game::story::Dialog)]) -> Vec<String> {
        let namen: Vec<&str> = self.filme.iter().map(|f| f.name.as_str()).collect();
        let known = Known::of(story).with_timelines(&namen);
        let mut out = Vec::new();
        for f in &self.filme {
            for p in f.tl.problems(&known) {
                out.push(format!("film_{}.txt: {p}", f.name));
            }
            for n in f.tl.texts.iter().filter_map(|c| c.speaker.as_ref()) {
                if self.sprecher(dialoge, n).is_none() {
                    out.push(format!("film_{}.txt: niemand heißt „{n}“", f.name));
                }
            }
            for d in &f.darsteller {
                if !f.tl.figures.contains(&d.figur) {
                    out.push(format!("filme: {}: keine Figur „{}“ in der Zeitleiste", f.name, d.figur));
                }
            }
            for n in f.tl.figures.iter().filter(|n| *n != "held") {
                if !f.darsteller.iter().any(|d| d.figur == *n) {
                    out.push(format!("filme: {}: wer „{n}“ ist, fehlt", f.name));
                }
            }
        }
        let da = |n: &str| self.orte.iter().any(|(m, _)| m == n);
        let hat = |n: &str| dialoge.iter().any(|(m, _)| m == n);
        let mut namen: Vec<(String, String)> = Vec::new();
        let mut ps: Vec<Problem> = Vec::new();
        let mut cond = |c: &Cond| {
            let mut r = Refs::default();
            c.refs(&mut r);
            known.check(&r, 0, &mut ps);
        };
        for m in &self.leute {
            if !hat(&m.dialog) {
                out.push(format!("leute: {}: kein Gespräch „{}“", m.name, m.dialog));
            }
            for s in &m.stellen {
                if let Some(n) = &s.name {
                    namen.push((m.name.clone(), n.clone()));
                }
                if let Some(c) = &s.wenn {
                    cond(c);
                }
            }
        }
        for x in &self.dinge {
            namen.push((x.name.clone(), x.ort.clone()));
            if !hat(&x.dialog) {
                out.push(format!("dinge: {}: kein Gespräch „{}“", x.name, x.dialog));
            }
            if let Some(c) = &x.wenn {
                cond(c);
            }
        }
        for a in &self.ausloeser {
            namen.push((a.name.clone(), a.ort.clone()));
            cond(&a.wenn);
        }
        for n in &self.notizen {
            cond(&n.wenn);
        }
        for f in &self.filme {
            if let Some(b) = &f.bezug {
                namen.push((f.name.clone(), b.clone()));
            }
        }
        for p in ps {
            out.push(format!("kapitel_orte.jfs: {}", p.message));
        }
        for (wer, n) in namen {
            if !da(&n) {
                out.push(format!("kapitel_orte.jfs: {wer}: der Ort „{n}“ steht nicht in orte"));
            }
        }
        out
    }
}
