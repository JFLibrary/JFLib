// fahrten -- (wave 5, part 2) the errands: the board beside the workshop's door, goods fetched at one place and brought to
// another, on foot, with the car or with the tram, in the town and over land
//
//   Daten      content/spiel/fahrten_orte.jfs: the goods, the places with the person who stands there, the errands with their pay
//   Fahrten    the state: which notes hang on the board (a queue shuffled once from the seed: what was done goes to its end, so two
//              hours bring nothing twice in a row), the errand that runs, where its goods are (at the place, in the hands, on the
//              car's back seat), the people who stand at the places of it, the taxi rides (taxi.rs)
//   Zettel     what the window writes about the errand that runs
//   Gestalt    a person of this part as the window draws it (bild_leute.rs draws them among the town's people)
//
// What is said comes from content/spiel/geschichte/fahrten.txt; the dialog's events ("bote.NAME", "bote.hand", "bote.fertig",
// "bote.zurueck") come back through Spiel::geschichte.  The goods are one thing with one place at any time: they cannot get lost.
//
// Off until Spiel::fahrten_an (the window in the whole town, the tests); a section of its own in a save ("FAHR", a save without it
// begins anew), its share of the checksum only once an errand or a ride has begun.
//
// The people who stand at the places are fixed capsules, for the traffic and the town's people obstacles like the player's figure.
// They come when the note is taken and go when nobody sees them.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::interact::Usable;
use game::save::{Reader, SaveError, Writer};
use game::story::{CounterOp, Effect, Effects, Facts, Story};
use game::{Entity, Pose, Transform, World};
use physics::math::{atan2, clamp, sincos};
use physics::{BodyId, Iso, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::ablauf::Summe;
use crate::daten::{Daten as Datei, Wert};
use crate::gelaende::Gelaende;
use crate::netz::Netz;
use crate::orte::{gier_von, Orte};
use crate::passanten::Art;
use crate::schicht::Schicht;
use crate::spiel::{gier_von_iso, Ereignis, Modus, Spiel, AUTO_HOCH, DT, KOPF, REICHWEITE};
use crate::taxi::Taxi;
use crate::umfeld::{Art as Hinderart, Hindernis};
use crate::welt::EBENE_LEUTE;

/// the data file as built in
pub const ORTE_JFS: &str = include_str!("../../content/spiel/fahrten_orte.jfs");

/// how the figure carries a thing
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halten {
    /// before the chest, on both forearms
    Vorn,
    /// by its handle in the right hand
    Korb,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ware {
    pub name: String,
    pub halten: Halten,
    /// width, height, depth (m)
    pub masse: Vec3,
}

/// a place where something is fetched or brought, and who stands there
#[derive(Clone, Debug, PartialEq)]
pub struct Stelle {
    pub name: String,
    /// how the note and the map call it (German, its own key)
    pub schild: String,
    pub ort: Vec3,
    pub gier: f64,
    pub art: Art,
    pub aussehen: u32,
    pub land: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Botengang {
    pub name: String,
    pub titel: String,
    pub ware: u8,
    pub von: u8,
    pub nach: u8,
    /// Pfennig
    pub lohn: i64,
}

/// a kerb where somebody waits for a car, or wants to go (taxi.rs)
#[derive(Clone, Debug, PartialEq)]
pub struct Halt {
    pub schild: String,
    /// what the passenger says
    pub wunsch: String,
    pub ort: Vec3,
    pub gier: f64,
    /// before the shop's door behind it
    pub tuer: Vec3,
}

/// the file
#[derive(Clone, Debug, PartialEq)]
pub struct Daten {
    /// the board's middle in the workshop's house frame
    pub tafel: Vec3,
    pub waren: Vec<Ware>,
    pub stellen: Vec<Stelle>,
    pub boten: Vec<Botengang>,
    pub halte: Vec<Halt>,
    /// (schicht.rs) the man who sets the trams off at the station, at the castle: his place among `stellen`
    pub aufsicht: [usize; 2],
}

/// the words for the kinds of people in the data files
pub fn art_von(name: &str) -> Option<Art> {
    Some(match name {
        "arbeiter" => Art::Arbeiter,
        "buerger" => Art::Buerger,
        "dame" => Art::Dame,
        "magd" => Art::Magd,
        "alter" => Art::Alter,
        "alte" => Art::Alte,
        "junge" => Art::Junge,
        "maedchen" => Art::Maedchen,
        _ => return None,
    })
}

impl Daten {
    pub fn eingebaut(gelaende: &Gelaende) -> Result<Daten, String> {
        Daten::lesen(ORTE_JFS, gelaende)
    }

    /// (the file gives heights over the flat plan, here every place lies on the ground)
    pub fn lesen(src: &str, gelaende: &Gelaende) -> Result<Daten, String> {
        const F: &str = "fahrten_orte.jfs";
        let d = Datei::lesen(src).map_err(|e| format!("{F}: {e}"))?;
        let liste = |n: &str| d.get(n).and_then(|v| v.liste()).ok_or_else(|| format!("{F}: {n} fehlt"));
        let text = |w: &Wert, n: &str| w.get(n).and_then(|v| v.text()).map(String::from).ok_or_else(|| format!("{F}: {n} fehlt"));
        let p3 = |w: &Wert, n: &str| w.get(n).and_then(|v| v.zahlen::<3>()).map(|p| Vec3::new(p[0], p[1], p[2])).ok_or_else(|| format!("{F}: {n} [x, y, z] fehlt"));
        let tafel = p3(d.get("tafel").ok_or_else(|| format!("{F}: tafel fehlt"))?, "ort")?;
        let mut waren = Vec::new();
        for w in liste("waren")? {
            let halten = match text(w, "halten")?.as_str() {
                "vorn" => Halten::Vorn,
                "korb" => Halten::Korb,
                h => return Err(format!("{F}: halten: „{h}“ kennt das Spiel nicht")),
            };
            waren.push(Ware { name: text(w, "name")?, halten, masse: p3(w, "masse")? });
        }
        let mut stellen: Vec<Stelle> = Vec::new();
        for s in liste("stellen")? {
            let name = text(s, "name")?;
            let b = s.get("blick").and_then(|v| v.zahlen::<2>()).filter(|b| b[0] != 0.0 || b[1] != 0.0).ok_or_else(|| format!("{F}: {name}: blick [dx, dz] fehlt"))?;
            let wer = text(s, "wer")?;
            let art = art_von(&wer).ok_or_else(|| format!("{F}: {name}: wer „{wer}“"))?;
            let aussehen = s.get("aussehen").and_then(|v| v.zahl()).ok_or_else(|| format!("{F}: {name}: aussehen fehlt"))? as u32;
            stellen.push(Stelle { schild: text(s, "schild")?, ort: gelaende.welt(p3(s, "ort")?), gier: gier_von(b[0], b[1]), art, aussehen, land: matches!(s.get("land"), Some(Wert::Bool(true))), name });
        }
        let mut boten: Vec<Botengang> = Vec::new();
        for b in liste("botengaenge")? {
            let name = text(b, "name")?;
            let finde = |was: &str, l: Option<usize>| l.map(|i| i as u8).ok_or_else(|| format!("{F}: {name}: {was} gibt es nicht"));
            let (w, v, n) = (text(b, "ware")?, text(b, "von")?, text(b, "nach")?);
            let ware = finde(&w, waren.iter().position(|x| x.name == w))?;
            let von = finde(&v, stellen.iter().position(|x| x.name == v))?;
            let nach = finde(&n, stellen.iter().position(|x| x.name == n))?;
            let lohn = b.get("lohn").and_then(|v| v.zahl()).ok_or_else(|| format!("{F}: {name}: lohn fehlt"))? as i64;
            boten.push(Botengang { titel: text(b, "titel")?, name, ware, von, nach, lohn });
        }
        let mut halte = Vec::new();
        for h in liste("halte")? {
            let schild = text(h, "schild")?;
            let p2 = |n: &str| h.get(n).and_then(|v| v.zahlen::<2>()).ok_or_else(|| format!("{F}: {schild}: {n} [x, z] fehlt"));
            let (o, b, t) = (p2("ort")?, p2("blick")?, p2("tuer")?);
            halte.push(Halt { wunsch: text(h, "wunsch")?, ort: gelaende.welt(Vec3::new(o[0], 0.0, o[1])), gier: gier_von(b[0], b[1]), tuer: gelaende.welt(Vec3::new(t[0], 0.0, t[1])), schild });
        }
        if halte.len() > 200 || stellen.len() > 200 || boten.is_empty() || boten.len() > 100 {
            return Err(format!("{F}: zu viele Orte oder keine Botengänge"));
        }
        let mut aufsicht = [0; 2];
        let namen = liste("aufsicht")?;
        for (k, a) in aufsicht.iter_mut().enumerate() {
            *a = namen.get(k).and_then(|w| w.text()).and_then(|n| stellen.iter().position(|s| s.name == n)).ok_or_else(|| format!("{F}: aufsicht: zwei Namen aus stellen"))?;
        }
        Ok(Daten { tafel, waren, stellen, boten, halte, aufsicht })
    }

    /// an errand over land: one of its two places lies outside the town
    pub fn ueber_land(&self, b: usize) -> bool {
        let b = &self.boten[b];
        self.stellen[b.von as usize].land || self.stellen[b.nach as usize].land
    }

    /// every text of the file the player can read (for the catalogue's check)
    pub fn texte(&self) -> Vec<String> {
        self.stellen.iter().map(|s| s.schild.clone()).chain(self.boten.iter().map(|b| b.titel.clone())).chain(self.halte.iter().flat_map(|h| [h.schild.clone(), h.wunsch.clone()])).collect()
    }
}

/// where the goods of the errand are
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wo {
    /// still at the place where they are fetched
    Dort,
    Hand,
    Wagen,
}

/// the errand that runs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lauf {
    pub bote: u8,
    pub wo: Wo,
}

/// a person at a place of the errand
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    pub stelle: u8,
    pub gier: f64,
    /// the tick of its greeting (0: it has not greeted yet)
    pub gruss: u64,
    koerper: BodyId,
    ding: Entity,
}

/// what a person of this part does, for the picture
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tut {
    Steht,
    /// raises an arm since a tick
    Gruesst(u64),
    /// metres a second, metres walked
    Geht(f64, f64),
    /// the arm up since a tick, as long as the car is near
    Winkt(u64),
    /// 0 stands .. 1 sits in a car
    Sitzt(f64),
    /// into a door: 1 still there .. 0 gone; the tick
    Verschwindet(f64, u64),
}

/// a person of this part as the window draws it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gestalt {
    pub nr: u32,
    pub art: Art,
    pub aussehen: u32,
    pub ort: Vec3,
    pub gier: f64,
    pub tut: Tut,
}

/// the numbers of this part's people begin here (the town's own are below)
pub const NUMMER: u32 = 1_000_000;

/// what the window writes about the errand that runs
#[derive(Clone, Debug, PartialEq)]
pub struct Zettel {
    pub titel: String,
    /// "Abholen: {}" or "Bringen: {}" and the place's name
    pub schritt: &'static str,
    pub schild: String,
    pub ziel: Vec3,
    pub lohn: i64,
}

/// the goods' place on the back seat: the middle of their underside in the car's model frame (front +z, its right side is -x; the
/// passenger sits on the right, towards the pavement)
pub const WARE_SITZ: Vec3 = Vec3::new(0.28, 0.905, -1.17);

/// the model frame of the car from its chassis' placement (the chassis looks along -z, its middle AUTO_HOCH over the ground)
pub fn auto_modell(l: &Iso) -> Iso {
    l.mul(&Iso::new(Vec3::new(0.0, -AUTO_HOCH, 0.0), Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI)))
}

/// people greet the player who comes within this many metres
const GRUSS_WEIT: f64 = 11.0;
/// they are gone when the player is this far, or nearer when he does not look there
const WEG_WEIT: f64 = 70.0;
const WEG_UNGESEHEN: f64 = 28.0;
/// how many notes of the town hang at once (and one over land)
const ZETTEL_STADT: usize = 2;

/// a step of a seeded generator (splitmix64)
pub fn wuerfel(z: &mut u64) -> u64 {
    *z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut x = *z;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// the state (see the module header)
#[derive(Clone)]
pub struct Fahrten {
    pub daten: Arc<Daten>,
    /// the roads, for the way and for where the taxi's guests stand
    pub netz: Arc<Netz>,
    /// an errand or a ride has begun once: from then on it counts in the checksum
    pub begonnen: bool,
    zufall: u64,
    /// every errand once: the first ones hang on the board
    pub folge: Vec<u8>,
    pub lauf: Option<Lauf>,
    pub leute: Vec<Person>,
    pub taxi: Taxi,
    /// the shift on the tram (schicht.rs)
    pub schicht: Schicht,
    e_ware: Entity,
}

/// what a save holds of it
pub struct Gelesen {
    begonnen: bool,
    zufall: u64,
    folge: Vec<u8>,
    lauf: Option<Lauf>,
    leute: Vec<(u8, f64, u64)>,
    taxi: crate::taxi::Gelesen,
    schicht: Schicht,
}

fn weit2(a: Vec3, b: Vec3) -> f64 {
    let (dx, dz) = (a.x - b.x, a.z - b.z);
    dx * dx + dz * dz
}

impl Fahrten {
    fn neu(daten: Arc<Daten>, netz: Arc<Netz>, orte: &Orte, dinge: &mut World) -> Fahrten {
        let w = &orte.werkstatt;
        let t = daten.tafel;
        dinge.spawn_with((Pose::new(Transform::new(w.welt(t), w.drehung())), Usable::boxed(Vec3::ZERO, Vec3::new(0.34, 0.46, 0.10), "Die Tafel lesen", "fahrten:tafel").with_reach(REICHWEITE)));
        let mut u = Usable::boxed(Vec3::ZERO, Vec3::new(1.02, 0.5, 0.62), "Den Sack vom Wagen nehmen", "fahrten:nehmen").with_reach(REICHWEITE);
        u.enabled = false;
        // (before the car's own box, which holds it)
        u.priority = 1;
        let e_ware = dinge.spawn_with((Pose::at(Vec3::ZERO), u));
        let mut f = Fahrten { folge: Vec::new(), begonnen: false, zufall: 0x1912_0708, lauf: None, leute: Vec::new(), taxi: Taxi::neu(), schicht: Schicht::neu(), e_ware, netz, daten };
        f.mischen();
        f
    }

    /// the queue as a new game has it.  The two short ones on the market come first: the first errand is one on foot
    fn mischen(&mut self) {
        let n = self.daten.boten.len();
        let mut v: Vec<u8> = (0..n as u8).collect();
        for i in (3..n).rev() {
            let k = 2 + (wuerfel(&mut self.zufall) % (i as u64 - 1)) as usize;
            v.swap(i, k);
        }
        self.folge = v;
    }

    /// which notes hang now: the first two of the town, the first over land
    pub fn zettel_an(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self.folge.iter().copied().filter(|&b| !self.daten.ueber_land(b as usize)).take(ZETTEL_STADT).collect();
        out.extend(self.folge.iter().copied().find(|&b| self.daten.ueber_land(b as usize)));
        out
    }

    /// may the player take errands and rides: the story opens them (`fahrten.frei`, at the end of its first chapter)
    pub fn frei(story: &Story) -> bool {
        story.flag("fahrten.frei")
    }

    /// the errand that runs, for the window
    pub fn zettel(&self) -> Option<Zettel> {
        let l = self.lauf?;
        let b = &self.daten.boten[l.bote as usize];
        let s = &self.daten.stellen[if l.wo == Wo::Dort { b.von } else { b.nach } as usize];
        Some(Zettel { titel: b.titel.clone(), schritt: if l.wo == Wo::Dort { "Abholen: {}" } else { "Bringen: {}" }, schild: s.schild.clone(), ziel: s.ort, lohn: b.lohn })
    }

    /// the goods the player has: which, and whether in the hands or on the car
    pub fn ware(&self) -> Option<(u8, Wo)> {
        self.lauf.filter(|l| l.wo != Wo::Dort).map(|l| (self.daten.boten[l.bote as usize].ware, l.wo))
    }

    /// the goods in the player's hands
    pub fn in_haenden(&self) -> Option<&Ware> {
        self.ware().filter(|w| w.1 == Wo::Hand).map(|w| &self.daten.waren[w.0 as usize])
    }

    /// the place on the car where goods lie (the middle of their underside, their front along the car)
    pub fn ware_im_wagen(&self, auto: &Iso) -> Iso {
        auto_modell(auto).mul(&Iso::at(WARE_SITZ))
    }

    /// where the goods stand while they wait: beside their owner
    pub fn ware_am_boden(&self, b: usize) -> Iso {
        let s = &self.daten.stellen[self.daten.boten[b].von as usize];
        let rot = Quat::from_axis_angle(Vec3::Y, s.gier + core::f64::consts::PI);
        let (p, g) = (s.ort + rot.rotate(Vec3::new(-0.52, 0.0, 0.12)), &self.netz.gelaende);
        Iso::new(g.welt(Vec3::new(p.x, g.ueber(s.ort), p.z)), rot)
    }

    /// the people of this part in the order of their numbers
    pub fn gestalten(&self, auto: &Iso, bahn: Option<&crate::bahn::Masse>, takt: u64) -> Vec<Gestalt> {
        let mut out: Vec<Gestalt> = Vec::new();
        for p in &self.leute {
            let s = &self.daten.stellen[p.stelle as usize];
            let gruesst = p.gruss != 0 && takt < p.gruss + 150;
            out.push(Gestalt { nr: NUMMER + p.stelle as u32, art: s.art, aussehen: s.aussehen, ort: s.ort, gier: p.gier, tut: if gruesst { Tut::Gruesst(p.gruss) } else { Tut::Steht } });
        }
        self.taxi.gestalten(auto, takt, &mut out);
        if let Some(m) = bahn {
            self.schicht.gestalten(m, &mut out);
        }
        out.sort_by_key(|g| g.nr);
        out
    }

    /// what the traffic and the town's people see of them
    pub fn hindernisse(&self, out: &mut Vec<Hindernis>) {
        for p in &self.leute {
            let s = &self.daten.stellen[p.stelle as usize];
            out.push(Hindernis { art: Hinderart::Figur, nr: 1 + p.stelle as u32, ort: s.ort, gier: p.gier, halb: [0.28, 0.28], tempo: Vec3::ZERO });
        }
        self.taxi.hindernisse(out);
    }

    fn hinstellen(&mut self, stelle: u8, gier: Option<f64>, gruss: u64, sim: &mut Simulation, dinge: &mut World) {
        if self.leute.iter().any(|p| p.stelle == stelle) {
            return;
        }
        let s = &self.daten.stellen[stelle as usize];
        let Ok(koerper) = sim.add(RigidBody::fixed(Shape::capsule(0.62, 0.28), Iso::at(s.ort + Vec3::new(0.0, 0.9, 0.0))).with_layers(EBENE_LEUTE, u32::MAX)) else { return };
        let mut u = Usable::sphere(Vec3::new(0.0, 1.3, 0.0), 0.5, "Ansprechen", &format!("fahrten:person:{stelle}")).with_reach(REICHWEITE).with_body(koerper);
        u.enabled = false;
        let ding = dinge.spawn_with((Pose::at(s.ort), u));
        self.leute.push(Person { stelle, gier: gier.unwrap_or(s.gier), gruss, koerper, ding });
        self.leute.sort_by_key(|p| p.stelle);
    }

    fn wegnehmen(p: &Person, sim: &mut Simulation, dinge: &mut World) {
        sim.remove(p.koerper);
        dinge.despawn(p.ding);
    }

    /// a note taken: the errand runs, the two people stand there
    fn nehmen(&mut self, b: usize, sim: &mut Simulation, dinge: &mut World) {
        self.begonnen = true;
        self.lauf = Some(Lauf { bote: b as u8, wo: Wo::Dort });
        // (the others make room for new ones: each of them a few places back; this one to the end)
        let an = self.zettel_an();
        for x in an {
            let Some(i) = self.folge.iter().position(|&y| y == x) else { continue };
            let x = self.folge.remove(i);
            let k = if x as usize == b { self.folge.len() } else { (i + 4).min(self.folge.len()) };
            self.folge.insert(k, x);
        }
        let g = &self.daten.boten[b];
        let (von, nach) = (g.von, g.nach);
        self.hinstellen(von, None, 0, sim, dinge);
        self.hinstellen(nach, None, 0, sim, dinge);
    }

    pub fn schreiben(&self, w: &mut Writer) {
        w.bool(self.begonnen);
        w.u64(self.zufall);
        w.u32(self.folge.len() as u32);
        for &b in &self.folge {
            w.u8(b);
        }
        match self.lauf {
            Some(l) => {
                w.bool(true);
                w.u8(l.bote);
                w.u8(match l.wo {
                    Wo::Dort => 0,
                    Wo::Hand => 1,
                    Wo::Wagen => 2,
                });
            }
            None => w.bool(false),
        }
        w.u32(self.leute.len() as u32);
        for p in &self.leute {
            w.u8(p.stelle);
            w.f64(p.gier);
            w.u64(p.gruss);
        }
        self.taxi.schreiben(w);
        self.schicht.schreiben(w);
    }

    pub fn lesen(r: &mut Reader<'_>, d: &Daten) -> Result<Gelesen, SaveError> {
        let begonnen = r.bool()?;
        let zufall = r.u64()?;
        let mut folge = Vec::new();
        for _ in 0..r.count(1)? {
            let b = r.u8()?;
            if b as usize >= d.boten.len() || folge.contains(&b) {
                return Err(r.malformed("folge"));
            }
            folge.push(b);
        }
        // (errands added since the save hang at the end)
        for b in 0..d.boten.len() as u8 {
            if !folge.contains(&b) {
                folge.push(b);
            }
        }
        let lauf = if r.bool()? {
            let bote = r.u8()?;
            if bote as usize >= d.boten.len() {
                return Err(r.malformed("botengang"));
            }
            let wo = match r.u8()? {
                0 => Wo::Dort,
                1 => Wo::Hand,
                2 => Wo::Wagen,
                _ => return Err(r.malformed("ware")),
            };
            Some(Lauf { bote, wo })
        } else {
            None
        };
        let mut leute = Vec::new();
        for _ in 0..r.count(17)? {
            let s = r.u8()?;
            if s as usize >= d.stellen.len() {
                return Err(r.malformed("stelle"));
            }
            leute.push((s, r.finite()?, r.u64()?));
        }
        let taxi = Taxi::lesen(r, d)?;
        let schicht = Schicht::lesen(r)?;
        Ok(Gelesen { begonnen, zufall, folge, lauf, leute, taxi, schicht })
    }

    /// (a save from before the hills) its places from the flat plan onto the ground
    pub fn heben(g: &mut Gelesen, gelaende: &Gelaende) {
        Taxi::heben(&mut g.taxi, gelaende);
    }

    /// a save's state laid over it; None: as a new game has it
    pub fn uebernehmen(&mut self, g: Option<Gelesen>, sim: &mut Simulation, dinge: &mut World) {
        for p in core::mem::take(&mut self.leute) {
            Fahrten::wegnehmen(&p, sim, dinge);
        }
        match g {
            Some(g) => {
                (self.begonnen, self.zufall, self.folge, self.lauf) = (g.begonnen, g.zufall, g.folge, g.lauf);
                for (s, gier, gruss) in g.leute {
                    self.hinstellen(s, Some(gier), gruss, sim, dinge);
                }
                self.taxi.uebernehmen(g.taxi, sim);
                self.schicht = g.schicht;
            }
            None => {
                (self.begonnen, self.zufall, self.lauf) = (false, 0x1912_0708, None);
                self.mischen();
                self.taxi.weg(sim);
                self.taxi = Taxi::neu();
                self.schicht = Schicht::neu();
            }
        }
    }

    /// its share of the checksum (nothing before the first errand or ride)
    pub fn summe(&self, s: &mut Summe) {
        if !self.begonnen {
            return;
        }
        s.u(self.zufall);
        s.bytes(&self.folge);
        s.u(self.lauf.map_or(0, |l| 1 + l.bote as u64 * 4 + l.wo as u64));
        for p in &self.leute {
            s.u(p.stelle as u64);
            s.f(p.gier);
            s.u(p.gruss);
        }
        self.taxi.summe(s);
        self.schicht.summe(s);
    }
}

/// the words for a thing's kind: fetch it, hand it over, onto the back seat, off it
pub fn worte(ware: &str) -> [&'static str; 4] {
    match ware {
        "sack" => ["Den Sack abholen", "Den Sack übergeben", "Den Sack auf die Rückbank legen", "Den Sack vom Wagen nehmen"],
        "korb" => ["Den Korb abholen", "Den Korb übergeben", "Den Korb auf die Rückbank stellen", "Den Korb vom Wagen nehmen"],
        "uhr" => ["Die Uhr abholen", "Die Uhr übergeben", "Die Uhr auf die Rückbank stellen", "Die Uhr vom Wagen nehmen"],
        _ => ["Die Kiste abholen", "Die Kiste übergeben", "Die Kiste auf die Rückbank stellen", "Die Kiste vom Wagen nehmen"],
    }
}

fn setze(dinge: &mut World, e: Entity, enabled: bool, prompt: &str, action: Option<&str>) {
    if let Some(mut u) = dinge.get_mut::<Usable>(e) {
        if u.enabled != enabled {
            u.enabled = enabled;
        }
        if u.prompt != prompt {
            u.prompt = String::from(prompt);
        }
        if let Some(a) = action {
            if u.action != a {
                u.action = String::from(a);
            }
        }
    }
}

impl Spiel {
    /// (the window's scripts) where one stands before the board (0), before whoever has the goods of the errand taken (1) or gets
    /// them (2), before the tramway's man at the station (3), and what one looks at there; both kinds of work are open then
    pub fn fahrten_vor(&mut self, was: u32) -> Option<(Vec3, Vec3)> {
        for m in ["fahrten.frei", "schicht.frei"] {
            self.story.state.flags.insert(String::from(m));
        }
        let f = self.fahrten.as_ref()?;
        let st = match was {
            0 => {
                let (o, t) = (&self.orte.werkstatt, f.daten.tafel);
                return Some((o.welt(Vec3::new(t.x, 0.0, 1.5)), o.welt(t)));
            }
            1 | 2 => {
                let b = &f.daten.boten[f.lauf?.bote as usize];
                if was == 1 { b.von } else { b.nach }
            }
            _ => f.daten.aufsicht[0] as u8,
        };
        let p = &f.daten.stellen[st as usize];
        let (si, co) = sincos(p.gier);
        Some((p.ort + Vec3::new(-si, 0.0, -co) * 1.3, p.ort + Vec3::new(0.0, 1.35, 0.0)))
    }

    /// (wave 5, part 2) the errands and the taxi rides from now on (in the whole town)
    pub fn fahrten_an(&mut self, daten: Arc<Daten>, netz: Arc<Netz>) {
        if self.fahrten.is_none() {
            let orte = self.orte.clone();
            // (the road over land where the town has no cell)
            crate::landstrasse::boden(&mut self.sim);
            // (the board on its two posts)
            let w = &orte.werkstatt;
            let platz = Iso::new(w.welt(Vec3::new(daten.tafel.x, 0.95, daten.tafel.z)), w.drehung());
            let _ = self.sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(0.33, 0.95, 0.03)), platz).with_layers(crate::welt::EBENE_WELT, u32::MAX));
            self.fahrten = Some(Fahrten::neu(daten, netz, &orte, &mut self.dinge));
        }
    }

    /// has the figure its hands full
    pub fn haende_voll(&self) -> bool {
        self.fahrten.as_ref().is_some_and(|f| f.in_haenden().is_some())
    }

    /// (4a) the people at the places, what can be used, the rides
    pub(crate) fn fahrten_tick(&mut self) {
        let Some(mut f) = self.fahrten.take() else { return };
        let takt = self.takt;
        let zu_fuss = self.modus == Modus::ZuFuss;
        let ich = self.fokus();
        let v = self.ansicht();
        let frei = Fahrten::frei(&self.story);
        // ---- the people: they turn to the player, greet, go when nobody sees it; the two of the tram are there as the player comes
        let bahn_frei = f.schicht.stand != crate::schicht::Stand::Keine || Schicht::frei(&self.story);
        let an_der_bahn = |f: &Fahrten, s: u8| bahn_frei && f.daten.aufsicht.contains(&(s as usize)) && weit2(ich, f.daten.stellen[s as usize].ort) < crate::schicht::AUFSICHT_WEIT * crate::schicht::AUFSICHT_WEIT;
        for k in f.daten.aufsicht {
            if an_der_bahn(&f, k as u8) {
                f.hinstellen(k as u8, None, 0, &mut self.sim, &mut self.dinge);
            }
        }
        let gebraucht = |f: &Fahrten, s: u8| {
            an_der_bahn(f, s) || f.lauf.is_some_and(|l| {
                let b = &f.daten.boten[l.bote as usize];
                b.nach == s || b.von == s && l.wo == Wo::Dort
            })
        };
        let mut k = 0;
        while k < f.leute.len() {
            let mut p = f.leute[k];
            let s = &f.daten.stellen[p.stelle as usize];
            let d2 = weit2(ich, s.ort);
            let n = gebraucht(&f, p.stelle);
            if !n && self.gespraech.is_none() {
                let hin = s.ort - v.eye;
                if d2 > WEG_WEIT * WEG_WEIT || d2 > WEG_UNGESEHEN * WEG_UNGESEHEN && hin.dot(v.forward) < 0.0 {
                    Fahrten::wegnehmen(&p, &mut self.sim, &mut self.dinge);
                    f.leute.remove(k);
                    continue;
                }
            }
            if n && p.gruss == 0 && d2 < GRUSS_WEIT * GRUSS_WEIT {
                p.gruss = takt.max(1);
            }
            let ziel = if d2 < 5.0 * 5.0 { atan2(s.ort.x - ich.x, s.ort.z - ich.z) } else { s.gier };
            let max = 2.5 * DT;
            p.gier = game::camera::wrap_angle(p.gier + clamp(game::camera::wrap_angle(ziel - p.gier), -max, max));
            f.leute[k] = p;
            k += 1;
        }
        // ---- what can be used
        let lage = self.auto_lage();
        let ware = f.lauf.map(|l| worte(&f.daten.waren[f.daten.boten[l.bote as usize].ware as usize].name));
        for p in &f.leute {
            let abrechnen = f.schicht.stand == crate::schicht::Stand::Fertig;
            let bahn = (f.daten.aufsicht.contains(&(p.stelle as usize)) && (bahn_frei || abrechnen)).then_some(if abrechnen { "Abrechnen" } else { "Ansprechen" });
            let was = bahn.or_else(|| f.lauf.zip(ware).and_then(|(l, w)| {
                let b = &f.daten.boten[l.bote as usize];
                match l.wo {
                    Wo::Dort if b.von == p.stelle => Some(w[0]),
                    Wo::Hand if b.nach == p.stelle => Some(w[1]),
                    Wo::Wagen if b.nach == p.stelle => Some("Ansprechen"),
                    _ => None,
                }
            }));
            setze(&mut self.dinge, p.ding, was.is_some(), was.unwrap_or("Ansprechen"), None);
        }
        let (hand, geladen) = (f.lauf.is_some_and(|l| l.wo == Wo::Hand), f.lauf.is_some_and(|l| l.wo == Wo::Wagen));
        let w = ware.unwrap_or(worte("kiste"));
        setze(&mut self.dinge, self.e_auto, zu_fuss, if hand { w[2] } else { "Einsteigen" }, Some(if hand { "fahrten:laden" } else { "auto" }));
        setze(&mut self.dinge, f.e_ware, zu_fuss && geladen, w[3], None);
        if geladen {
            let i = f.ware_im_wagen(&lage);
            if let Some(mut p) = self.dinge.get_mut::<Pose>(f.e_ware) {
                p.now = Transform::new(i.pos + Vec3::new(0.0, 0.05, 0.0), lage.rot);
                p.prev = p.now;
            }
        }
        // ---- the taxi rides
        let in_schicht = f.schicht.laeuft();
        self.fahrten = Some(f);
        self.taxi_tick(frei && !in_schicht);
        self.schicht_tick();
        // (who comes to the workshop's door for the first time since the board has notes)
        if frei && zu_fuss && takt % 30 == 0 && self.gespraech.is_none() && self.meldung.is_none() && !self.story.flag("tafel.gesehen") {
            let t = self.orte.werkstatt.welt(self.fahrten.as_ref().map_or(Vec3::ZERO, |f| f.daten.tafel));
            if weit2(t, self.figur.position) < 9.0 * 9.0 {
                self.story_tun(alloc::vec![Effect::Set(String::from("tafel.gesehen"))]);
                self.melde("An der Tafel neben der Tür hängen Zettel.", Vec::new());
            }
        }
    }

    /// effects of the game's own on the story
    pub(crate) fn story_tun(&mut self, list: Vec<Effect>) -> bool {
        self.story.apply_or_report(&Effects { list })
    }

    /// a press of "use" on a thing of this part ("fahrten:" is off the action)
    pub(crate) fn fahrten_benutzen(&mut self, aktion: &str) {
        let Some(f) = self.fahrten.as_ref() else { return };
        if aktion == "tafel" {
            self.ereignisse.push(Ereignis::Buch);
            let (rede, an) = match f.lauf {
                None => (0, f.zettel_an()),
                Some(l) => (if l.wo == Wo::Dort { 1 } else { 2 }, Vec::new()),
            };
            // (the notes as marks of the story: the answers ask for them)
            let namen: Vec<(String, bool)> = f.daten.boten.iter().enumerate().map(|(i, b)| (format!("tafel.{}", b.name), an.contains(&(i as u8)))).collect();
            let mut fx: Vec<Effect> = Vec::new();
            for (n, an) in namen {
                if self.story.flag(&n) != an {
                    fx.push(if an { Effect::Set(n) } else { Effect::Clear(n) });
                }
            }
            self.story_tun(fx);
            self.fahrten_reden(rede, None);
            return;
        }
        if aktion == "laden" || aktion == "nehmen" {
            let hin = aktion == "laden";
            let l = self.auto_lage();
            if self.auto_tempo().abs() > 1.0 {
                return;
            }
            self.figur.velocity = Vec3::ZERO;
            // (it turns to the car)
            let d = l.pos - self.figur.position;
            self.gier = atan2(-d.x, -d.z);
            if let Some(x) = self.fahrten.as_mut().and_then(|f| f.lauf.as_mut()) {
                x.wo = if hin { Wo::Wagen } else { Wo::Hand };
            }
            return;
        }
        let Some(s) = aktion.strip_prefix("person:").and_then(|s| s.parse::<u8>().ok()) else { return };
        if f.daten.aufsicht.contains(&(s as usize)) {
            return self.schicht_reden(s as usize);
        }
        let Some(l) = f.lauf else { return };
        let b = &f.daten.boten[l.bote as usize];
        let nr = (l.bote as i64 + 1) * 10;
        let ort = f.daten.stellen.get(s as usize).map(|s| s.ort);
        match l.wo {
            Wo::Dort if b.von == s => self.fahrten_reden(nr + 1, ort),
            Wo::Hand if b.nach == s => self.fahrten_reden(nr + 2, ort),
            Wo::Wagen if b.nach == s => self.melde("Die Ware steht noch im Wagen.", Vec::new()),
            _ => {}
        }
    }

    /// the dialog of fahrten.txt at the place its counter says; the figure turns to who speaks
    pub(crate) fn fahrten_reden(&mut self, rede: i64, ort: Option<Vec3>) {
        self.story_tun(alloc::vec![Effect::Counter(String::from("bote.rede"), CounterOp::Set, rede)]);
        self.reden("fahrten");
        if let Some(o) = ort {
            let d = o - self.figur.position;
            self.gier = atan2(-d.x, -d.z);
        }
    }

    /// an event of the dialog
    pub fn fahrten_ereignis(&mut self, name: &str) {
        if let Some(was) = name.strip_prefix("schicht.") {
            return self.schicht_ereignis(was);
        }
        let Some(was) = name.strip_prefix("bote.") else { return };
        let Some(mut f) = self.fahrten.take() else { return };
        match (was, f.lauf) {
            ("hand", Some(l)) if l.wo == Wo::Dort => f.lauf = Some(Lauf { wo: Wo::Hand, ..l }),
            ("fertig", Some(l)) if l.wo == Wo::Hand => {
                let b = &f.daten.boten[l.bote as usize];
                let mut fx = alloc::vec![Effect::Earn(b.lohn), Effect::Counter(String::from("fahrten.zahl"), CounterOp::Add, 1)];
                let s = &f.daten.stellen[b.nach as usize];
                if s.land {
                    fx.push(Effect::Set(format!("fahrt.{}", s.name)));
                }
                f.lauf = None;
                self.story_tun(fx);
                self.ereignisse.push(Ereignis::AuftragFertig);
            }
            ("zurueck", Some(l)) if l.wo == Wo::Dort => {
                // (the note hangs again, as the first)
                if let Some(i) = f.folge.iter().position(|&b| b == l.bote) {
                    let b = f.folge.remove(i);
                    f.folge.insert(0, b);
                }
                f.lauf = None;
                self.melde("Der Zettel hängt wieder an der Tafel.", Vec::new());
            }
            (n, None) => {
                if let Some(b) = f.daten.boten.iter().position(|b| b.name == n) {
                    f.nehmen(b, &mut self.sim, &mut self.dinge);
                    self.ereignisse.push(Ereignis::AuftragNeu);
                    let von = f.daten.stellen[f.daten.boten[b].von as usize].schild.clone();
                    self.melde("Abholen: {}", alloc::vec![von]);
                }
            }
            _ => {}
        }
        self.fahrten = Some(f);
    }

    /// (speicher.rs) a save's errands laid over the game's
    pub(crate) fn fahrten_uebernehmen(&mut self, g: Option<Gelesen>) {
        if let Some(f) = self.fahrten.as_mut() {
            f.uebernehmen(g, &mut self.sim, &mut self.dinge);
        }
    }
}

/// where the car's front looks and the ground point under its middle
pub fn auto_boden(l: &Iso) -> (Vec3, f64) {
    (Vec3::new(l.pos.x, l.pos.y - AUTO_HOCH, l.pos.z), gier_von_iso(l))
}

/// (the head's height is the same for everybody the player talks to)
pub const AUGEN: f64 = KOPF;
