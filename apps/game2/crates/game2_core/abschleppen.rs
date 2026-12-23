// abschleppen -- (Munster) the recovery lorry: the lift arm at its tail goes under another vehicle's front axle, raises it and tows it away on its
// own rear wheels; the winch beside it pulls out what is stuck (content/fahrzeuge/FAHRZEUG.md, "Der Bergewagen"; t_abschleppen.rs).  Nothing here
// knows a certain vehicle: whose file has a HUBARM lifts, what has wheels of its own and is not too heavy is lifted
//
//   Hubbau        what the file says of the arm: its joints, how long, how thick, what its fork carries; where the fork is with the joints so,
//                 how they stand for the fork to be there
//   Hubarm        its state (Panzer::hubarm): folded up, out and low, reaching for an axle, lifting, carrying, setting down; the winch's rope
//   Nein          why a vehicle is not lifted
//   Anfahrt       the way to the nearest vehicle: how far back, how far to which side, how askew (the hint, the display)
//   impl Gefecht  the keys (hubarm_taste, hubarm_kuppeln) and the ticks: hubarme_vor (before the vehicles'), hubarme (after them)
//
// On the fork hangs the front axle by a ball joint of lib/physics: the towed one turns about it in a bend and over a crest, its rear wheels roll
// on the ground and carry the rest.  Its weight is real: it lies on the lorry's tail, whose rear springs carry it, takes weight from the front axles
// and pushes from behind in a full brake.  Secured, its brakes work with the lorry's, as a trailer's do; a wreck's do not.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Filter, Iso, Joint, JointId, JointKind, Quat, Shape, Simulation, Vec3};

use crate::bauart::{Antrieb, Bauart, Gelenk, Teil, ACHSEN};
use crate::daten::Daten;
use crate::gefecht::Gefecht;
use crate::panzer::{hin, Befehl, Ende, Panzer, Platz, VORN};
use crate::spiel::DT;
use crate::umfeld::{Laut, LautArt};
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_LADUNG, EBENE_PANZER, EBENE_TUER, EBENE_WELT};

const GRAD: f64 = core::f64::consts::PI / 180.0;
const VIERTEL: f64 = core::f64::consts::FRAC_PI_2;

/// so high it lifts the wheels (m), how fast (m/s), how fast the fork comes up to the axle
pub const HUB: f64 = 0.28;
const HEBT: f64 = 0.10;
const NAEHERT: f64 = 0.08;
/// what the axle is beside the fork goes away in so long while it is lifted (s)
const RUECKT: f64 = 1.6;
/// low it stays so far over the ground (m)
const UEBER: f64 = 0.04;
/// how far beside the axle's middle the fork may be (m), how askew the lorry may stand (radians) for it to go under
pub const DANEBEN: f64 = 0.24;
pub const SCHRAEG: f64 = 13.0 * GRAD;
/// so far the two bend at most, so far one leans against the other
pub const KNICK: f64 = 58.0 * GRAD;
const NEIGT: f64 = 10.0 * GRAD;
/// the arm leans down at most (its joint's stop), up
const TIEF: f64 = 6.0 * GRAD;
const HOCH: f64 = 5.0 * GRAD;
/// from here on it is told what is behind it (m from the fork to a hull)
const SEHEN: f64 = 9.0;
/// with the arm out it goes no faster, with something on it neither (m/s)
const SCHRITT: f64 = 2.2;
pub const SCHLEPPT: f64 = 15.0;
/// a towed wheel's resistance, a flat one's; how hard the fork's bolt resists the turning (its share of the weight on it, a third of a metre)
const ROLLT: f64 = 0.018;
const PLATT: f64 = 0.13;
const REIBT: f64 = 0.25 * 0.33;
/// the winch: how far its rope reaches (m), how fast it pulls (m/s), how hard (N), so near it brings it
pub const SEIL_LANG: f64 = 30.0;
const SEIL_TEMPO: f64 = 0.35;
pub const SEIL_KRAFT: f64 = 2.4e5;
const SEIL_NAH: f64 = 3.0;
/// what the wedges before the wheels hold where the lorry stands (the tyres alone would creep): so much of the weight
const KEILE: f64 = 0.72;
/// over a rise and through a dip the arm goes along so that the towed one's wheels stay so high over the ground (m), so fast (m/s)
const HOEHE: [f64; 2] = [0.14, 0.42];
const FOLGT: f64 = 1.20;
/// where the field ends in which the axle may be: who has stopped there may be so far beyond (m)
const RAND: f64 = 0.04;
/// what the arm's way and the fork's place feel for, what it lies over
const FEST: u32 = EBENE_WELT | EBENE_TUER | EBENE_PANZER | EBENE_AUTO | EBENE_DECK | EBENE_LADUNG;
const BODEN: u32 = EBENE_WELT | EBENE_TUER | EBENE_DECK;

/// what the model's file says of a lift arm
#[derive(Clone, Debug)]
pub struct Hubbau {
    /// its joints: the slide on the mast, the arm on its bolt (90 degrees: level, to the rear), the arm's section, the fork
    pub schlitten: usize,
    pub arm: usize,
    pub schuss: usize,
    pub brille: usize,
    /// the bolt with the slide up (the vehicle's frame), from it to the fork's middle with the section in
    pub bolzen: Vec3,
    pub lang: f64,
    /// so far over the arm's middle line the fork bears; the arm's half width and height; how far behind the origin the vehicle reaches
    pub auflage: f64,
    pub dick: [f64; 2],
    pub heck: f64,
    /// the section is out at least so far while it carries: before that the towed one's corners would meet the tail
    pub frei: f64,
    /// what its fork carries (kg); the eyes for the chains that hold the axle on it (the fork's frame)
    pub traegt: f64,
    pub ketten: Vec<Vec3>,
}

impl Hubbau {
    pub(crate) fn lesen(d: &Daten, gelenke: &[Gelenk]) -> Result<Option<Hubbau>, String> {
        let Some(g) = d.get("HUBARM") else { return Ok(None) };
        let z = |n: &str| g.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("HUBARM: {n} fehlt"));
        let nach = |n: &str| {
            let name = g.get(n).and_then(|v| v.text()).ok_or_else(|| format!("HUBARM: {n} fehlt"))?;
            gelenke.iter().position(|g| g.name == name).ok_or_else(|| format!("HUBARM: das Gelenk {name} gibt es nicht"))
        };
        let (schlitten, arm, schuss, brille) = (nach("schlitten")?, nach("arm")?, nach("schuss")?, nach("brille")?);
        let mut ketten = Vec::new();
        for k in g.get("ketten").and_then(|v| v.liste()).unwrap_or(&[]) {
            let [x, y, z] = k.zahlen::<3>().ok_or("HUBARM: ketten: [x, y, z] erwartet")?;
            ketten.push(Vec3::new(x, y, z));
        }
        Ok(Some(Hubbau {
            schlitten,
            arm,
            schuss,
            brille,
            bolzen: gelenke[schlitten].ort + gelenke[arm].ort,
            lang: gelenke[schuss].ort.y + gelenke[brille].ort.y,
            auflage: z("auflage")?,
            dick: g.get("dick").and_then(|v| v.zahlen::<2>()).ok_or("HUBARM: dick: [halbe Breite, halbe Höhe] erwartet")?,
            heck: z("heck")?,
            frei: z("frei")?,
            traegt: z("traegt")?,
            ketten,
        }))
    }

    /// where the fork bears (the vehicle's frame) with the slide, the arm, its section so
    pub fn gabel(&self, s: [f64; 3]) -> Vec3 {
        let (sn, cs) = sincos(s[1] - VIERTEL);
        let r = self.lang + s[2];
        Vec3::new(self.bolzen.x, self.bolzen.y - s[0] - r * sn + self.auflage * cs, self.bolzen.z - r * cs - self.auflage * sn)
    }

    /// how the slide, the arm and its section stand for the fork to bear at this height, so far behind the bolt, leaning down by `neigt`; the arm
    /// leans more or less than that where the slide does not reach
    pub fn stellung(&self, b: &Bauart, y: f64, weit: f64, neigt: f64) -> [f64; 3] {
        let (s, r) = (&b.gelenke[self.schlitten], &b.gelenke[self.schuss]);
        let mut n = clamp(neigt, -HOCH, TIEF);
        let (mut weg, mut lang) = (0.0, weit);
        for _ in 0..8 {
            let (sn, cs) = sincos(n);
            lang = (weit - self.auflage * sn) / cs;
            weg = self.bolzen.y - y + self.auflage * cs - lang * sn;
            let fehlt = weg - clamp(weg, s.von, s.bis);
            if fehlt.abs() < 1e-5 {
                break;
            }
            n = clamp(n + fehlt / lang, -HOCH, TIEF);
        }
        [clamp(weg, s.von, s.bis), n + VIERTEL, clamp(lang - self.lang, r.von, r.bis)]
    }

    /// from where to where behind the bolt an axle may be for the fork to go under it
    pub fn reicht(&self, b: &Bauart) -> [f64; 2] {
        [self.lang + self.frei, self.lang + b.gelenke[self.schuss].bis - 0.03]
    }
}

/// what the arm does
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// folded up at the tail, or on its way there
    #[default]
    Ein,
    /// out and low, or on its way there
    Aus,
    /// under the axle and up to it
    Greift,
    Hebt,
    /// the axle is chained to the fork: it drives
    Traegt,
    Senkt,
}

/// a lift arm's state
#[derive(Clone, Debug, Default)]
pub struct Hubarm {
    pub phase: Phase,
    /// whom it reaches for or has on it
    pub an: Option<usize>,
    gelenk: Option<JointId>,
    /// it lies where it is wanted: low, or under the axle
    pub liegt: bool,
    /// what the axle was beside the fork as it took it (the vehicle's frame), how much of that is left (1 .. 0)
    versatz: (Vec3, f64),
    /// where the fork bears: how high (the vehicle's frame), how far behind the bolt, how it leans; how high it was when it met the axle
    hoch: f64,
    weit: f64,
    neigt: f64,
    traf: f64,
    /// how high the wheels were when it was up
    soll: f64,
    /// how high the towed one's front wheels are over the ground (m), what lies on the fork now (kg), what the whole of it weighs
    pub gehoben: f64,
    pub kg: f64,
    pub ganz: f64,
    /// which way it points against the lorry (radians, + to the left)
    pub winkel: f64,
    /// the winch: how much rope is out (m), it pulls, how long that has done nothing (s), its pull now (N)
    pub seil: f64,
    pub zieht: bool,
    klemmt: f64,
    pub zug: f64,
    /// its beacons were wanted in the last tick
    blinkt: bool,
}

impl Hubarm {
    pub(crate) fn neu(b: &Bauart) -> Option<Box<Hubarm>> {
        b.hubarm.as_ref().map(|_| Default::default())
    }

    /// the lorry stands meanwhile
    pub fn arbeitet(&self) -> bool {
        matches!(self.phase, Phase::Greift | Phase::Hebt | Phase::Senkt) || self.zieht
    }

    /// something lies on its fork
    pub fn beladen(&self) -> bool {
        matches!(self.phase, Phase::Hebt | Phase::Traegt | Phase::Senkt)
    }
}

/// why a vehicle is not lifted
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nein {
    /// it has tracks, it flies, it is a trailer, it has forks ahead
    Kette,
    Fliegt,
    Anhaenger,
    Gabel,
    /// what would lie on the fork, what may (kg)
    Schwer(f64, f64),
    /// burnt out: it stands on its rims and does not roll any more
    Ausgebrannt,
    Besetzt,
    /// it hangs on something or is tied down; something hangs on it; it stands on outriggers
    Fest,
    Zieht,
    Gestuetzt,
    Seite,
    /// its back is towards the arm
    Heck,
    /// its axle is higher or lower than the fork gets
    Hoehe,
}

impl Nein {
    pub fn text(self) -> &'static str {
        match self {
            Nein::Kette => "Der Hubarm hebt nur Radfahrzeuge: Dieses hat Ketten.",
            Nein::Fliegt => "Luftfahrzeuge schleppt der Hubarm nicht.",
            Nein::Anhaenger => "Ein Anhänger gehört an einen Haken, nicht auf den Hubarm.",
            Nein::Gabel => "Vorn sind seine Gabeln im Weg.",
            Nein::Schwer(..) => "Zu schwer für den Hubarm.",
            Nein::Ausgebrannt => "Es ist ausgebrannt: Auf den Felgen rollt es nicht mehr.",
            Nein::Besetzt => "In diesem Fahrzeug sitzt noch jemand.",
            Nein::Fest => "Es hängt noch an etwas anderem: Erst dort lösen.",
            Nein::Zieht => "Erst seinen Anhänger abhängen.",
            Nein::Gestuetzt => "Es steht noch auf seinen Stützen.",
            Nein::Seite => "Es liegt auf der Seite.",
            Nein::Heck => "Der Hubarm greift nur die Vorderachse: Von vorn heranfahren.",
            Nein::Hoehe => "Der Boden ist hier zu uneben: Die Hubbrille kommt nicht an die Achse.",
        }
    }
}

/// the way to the vehicle behind the arm
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anfahrt {
    pub wer: usize,
    pub grund: Option<Nein>,
    /// so far it still has to go back (+) or ahead (-) until the axle is in reach, so far its tail has to the left (+), so askew they stand
    pub rest: f64,
    /// how far the axle is behind the arm's bolt
    pub weit: f64,
    pub seite: f64,
    pub winkel: f64,
    /// what would lie on the fork, what the whole weighs (kg); the middle of its front axle in the world
    pub kg: f64,
    pub ganz: f64,
    pub achse: Vec3,
    pub passt: bool,
}

/// where the fork takes a vehicle: under the middle of its front axle
pub fn aufnahme(b: &Bauart) -> Vec3 {
    Vec3::new(0.0, b.rolle_y - 0.16 * b.rolle_r - 0.02, b.achsen[0])
}

/// the middle of the axles it stands on once its front is lifted: of four the two behind, else all but the first
fn hintere(b: &Bauart) -> f64 {
    let n = b.n();
    let v = if n >= 4 { n / 2 } else { 1 };
    b.achsen[v..n].iter().sum::<f64>() / (n - v) as f64
}

/// how the load on the arm goes on the lorry's axles: the springs behind are so much stiffer as they carry more (air springs do that); the front
/// ones are relieved.  `last`: how heavy (N), where (z)
pub(crate) fn unter_dem_hubarm(b: &Bauart, last: [f64; 2]) -> [f64; ACHSEN] {
    let mut f = [1.0; ACHSEN];
    let n = b.n();
    if n < 2 {
        return f;
    }
    let halb = 0.5 * (b.achsen[0] + b.achsen[n - 1]);
    let mitte = |hinten: bool| {
        let v: Vec<f64> = b.achsen[..n].iter().copied().filter(|&z| (z < halb) == hinten).collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    let (vorn, hinten) = (mitte(false), mitte(true));
    let eigen = b.w.masse * 9.81 * (vorn - b.mitte.z) / (vorn - hinten);
    let dazu = last[0] * (vorn - last[1]) / (vorn - hinten);
    for (f, &z) in f.iter_mut().zip(&b.achsen[..n]) {
        if z < halb {
            *f = 1.0 + dazu / eigen;
        }
    }
    f
}

fn sanft(u: f64) -> f64 {
    u * u * (3.0 - 2.0 * u)
}

impl Panzer {
    /// who drives it holds it with the brake: its arm or its winch works
    pub fn hubarm_haelt(&self) -> bool {
        self.hubarm.as_ref().is_some_and(|h| h.arbeitet())
    }

    /// its motor is dead, a tyre flat: it waits for the recovery lorry that takes it to the workshop, and does again when all are put up anew
    pub fn liegenbleiben(&mut self) {
        (self.panne, self.panne_da) = (true, true);
        for (m, t) in self.bau.module.iter().zip(self.schaden.teile.iter_mut()) {
            if m.teil == Teil::Motor {
                *t = 0.0;
            }
        }
        self.schaden.reifen |= 1;
    }

    /// the slide, the arm, its section
    fn hubstand(&self, h: &Hubbau) -> [f64; 3] {
        [self.gelenke[h.schlitten], self.gelenke[h.arm], self.gelenke[h.schuss]]
    }

    /// what lies on its front axle (kg): so much its fork has to carry
    fn vorderlast(&self, sim: &Simulation) -> f64 {
        let b = &self.bau;
        let hinten = hintere(b);
        let schwer = sim.mass(self.koerper).map_or(b.mitte.z, |m| m.center.z + b.mitte.z);
        (self.gewicht() * (schwer - hinten) / (b.achsen[0] - hinten)).max(0.0)
    }

    /// how high its front wheels are over where they stand on the ground (m)
    fn vorn_ueber(&self, sim: &Simulation) -> f64 {
        let (b, l) = (&self.bau, self.lage(sim));
        let f = Filter::mask(BODEN).excluding(self.koerper);
        let mut s = 0.0;
        for k in 0..2 {
            let x = if k == 0 { b.spur_je[0] } else { -b.spur_je[0] };
            let o = l.transform_point(Vec3::new(x, b.rolle_y, b.achsen[0]));
            let platt = if self.schaden.reifen & 1 << k != 0 { 0.20 * b.rolle_r } else { 0.0 };
            let boden = sim.world().ray_cast(o + Vec3::Y * 0.4, -Vec3::Y, 4.0, &f).map_or(o.y - 3.0, |(_, h)| h.point.y);
            s += 0.5 * (o.y - boden - b.rolle_r + platt);
        }
        s
    }
}

impl Gefecht {
    /// who has this one on its lift arm
    pub fn geschleppt_von(&self, k: usize) -> Option<usize> {
        self.panzer.iter().position(|p| p.hubarm.as_ref().is_some_and(|h| h.an == Some(k) && h.beladen()))
    }

    // ---- the keys

    /// the key for the arm: out, in again; a rope that hangs on something comes off
    pub fn hubarm_taste(&mut self, sim: &Simulation, i: usize) -> Option<&'static str> {
        let p = self.panzer.get(i)?;
        let (h, hb) = (p.hubarm.as_ref()?, p.bau.hubarm.as_ref()?);
        let (phase, v) = (h.phase, p.tempo(sim).abs());
        if p.zerstoert() {
            return None;
        }
        let mut neu = phase;
        let was = if self.seil.is_some_and(|s| s.0 == i) {
            self.seil = None;
            if let Some(h) = self.panzer[i].hubarm.as_mut() {
                h.zieht = false;
            }
            return Some("Seil ausgehängt.");
        } else if p.kran_haelt() {
            "Erst den Kran einpacken (B)."
        } else if v > 0.7 {
            "Den Hubarm erst im Stand bewegen."
        } else {
            match phase {
                Phase::Ein if self.hubarm_frei(sim, i, hb) => {
                    neu = Phase::Aus;
                    "Der Hubarm klappt aus …"
                }
                Phase::Ein => "Hinter dem Wagen ist kein Platz für den Hubarm.",
                Phase::Aus if self.hubarm_frei(sim, i, hb) => {
                    neu = Phase::Ein;
                    "Der Hubarm klappt ein …"
                }
                Phase::Aus => "Erst ein Stück vorfahren: Über der Hubbrille steht noch etwas.",
                Phase::Greift => {
                    neu = Phase::Aus;
                    "Abgebrochen."
                }
                _ => "Erst absetzen (V).",
            }
        };
        if let Some(h) = self.panzer[i].hubarm.as_mut().filter(|_| neu != phase) {
            (h.phase, h.an, h.liegt) = (neu, None, false);
        }
        Some(was)
    }

    /// nothing is where the arm swings up and down
    fn hubarm_frei(&self, sim: &Simulation, i: usize, hb: &Hubbau) -> bool {
        let p = &self.panzer[i];
        let (von, bis) = (hb.bolzen.z - 0.30, hb.bolzen.z - hb.lang - 0.45);
        let halb = Vec3::new(0.36, 1.20, 0.5 * (von - bis));
        let wo = p.lage(sim).mul(&Iso::at(Vec3::new(hb.bolzen.x, 0.75 + halb.y, 0.5 * (von + bis))));
        let mut c = Vec::new();
        sim.world().contacts(&Shape::cuboid(halb), &wo, 0.0, &Filter::mask(FEST).excluding(p.koerper), &mut c);
        c.iter().all(|(_, c)| c.depth < 0.02)
    }

    /// the key for the hook: with the arm out an axle up or down, with the arm in the winch's rope
    pub(crate) fn hubarm_kuppeln(&mut self, sim: &Simulation, i: usize) {
        let Some(phase) = self.panzer[i].hubarm.as_ref().map(|h| h.phase) else { return };
        let v = self.panzer[i].tempo(sim).abs();
        let mut neu = phase;
        let mut an = self.panzer[i].hubarm.as_ref().and_then(|h| h.an);
        let was = match phase {
            Phase::Ein => {
                self.ansage = Some(self.winde_am_heck(sim, i));
                return;
            }
            Phase::Aus => match self.anfahrt(sim, i) {
                _ if v > 0.3 => "Zum Anheben erst anhalten.",
                None => "Hinter dem Hubarm steht nichts: Rückwärts an die Vorderachse heranfahren.",
                Some(a) if a.passt => {
                    (neu, an) = (Phase::Greift, Some(a.wer));
                    "Die Hubbrille fährt unter die Achse …"
                }
                Some(Anfahrt { grund: Some(n), .. }) => n.text(),
                Some(a) if a.winkel.abs() > SCHRAEG => "Zu schräg: Gerade von vorn heranfahren.",
                Some(a) if a.rest > 0.0 => "Noch zu weit weg: Weiter zurück.",
                Some(a) if a.rest < 0.0 => "Zu nah: Ein Stück vorfahren.",
                Some(_) => "Zu weit daneben: Die Hubbrille muss unter die Mitte der Achse.",
            },
            Phase::Greift => {
                (neu, an) = (Phase::Aus, None);
                "Abgebrochen."
            }
            Phase::Hebt => {
                neu = Phase::Senkt;
                "Er wird wieder abgesetzt …"
            }
            Phase::Traegt if v > 0.3 => "Zum Absetzen erst anhalten.",
            Phase::Traegt => {
                neu = Phase::Senkt;
                "Er wird abgesetzt …"
            }
            Phase::Senkt => {
                neu = Phase::Hebt;
                "Er wird wieder angehoben …"
            }
        };
        self.ansage = Some(was);
        if let Some(h) = self.panzer[i].hubarm.as_mut().filter(|_| neu != phase) {
            (h.phase, h.an, h.liegt) = (neu, an, false);
        }
    }

    /// what the driver's other keys do: the beacons; the crane stands up only with the arm folded and nothing on the rope
    pub(crate) fn hubarm_tasten(&mut self, b: &mut Befehl) {
        let faehrt = |p: &Panzer| p.platz != Platz::Richtschuetze && !p.kran_haelt();
        let seil = self.seil.is_some_and(|s| s.0 == self.mein);
        let Some(p) = self.panzer.get_mut(self.mein) else { return };
        if b.nebel && faehrt(p) {
            p.leuchtet = !p.leuchtet;
            b.nebel = false;
        }
        if (b.arbeit || b.nebel) && !p.kran_haelt() && (seil || p.hubarm.as_ref().is_some_and(|h| h.phase != Phase::Ein)) {
            (b.arbeit, b.nebel) = (false, false);
            self.ansage = Some(if seil { "Erst das Seil der Winde aushängen (T)." } else { "Erst den Hubarm einklappen (T)." });
        }
    }

    // ---- up to a vehicle

    /// why the fork does not take this one, wherever it stands
    fn hebt_nicht(&self, sim: &Simulation, i: usize, k: usize, hb: &Hubbau) -> Option<Nein> {
        let p = &self.panzer[k];
        let b = &p.bau;
        let kg = p.vorderlast(sim);
        Some(if b.luft.is_some() {
            Nein::Fliegt
        } else if b.gezogen.is_some() {
            Nein::Anhaenger
        } else if b.antrieb != Antrieb::Rad {
            Nein::Kette
        } else if b.gabel.is_some() {
            Nein::Gabel
        } else if p.schaden.ende.is_some_and(|e| e.ende == Ende::Ausgebrannt) {
            Nein::Ausgebrannt
        } else if self.an && !p.zerstoert() && !b.art.wartet() {
            Nein::Besetzt
        } else if p.fracht.is_some() || p.am_haken || self.geschleppt_von(k).is_some_and(|s| s != i) || self.winde.is_some_and(|w| w.last == k || w.zug == k) {
            Nein::Fest
        } else if self.am_haken(k).is_some() || p.hubarm.as_ref().is_some_and(|h| h.phase != Phase::Ein) {
            Nein::Zieht
        } else if p.kran_haelt() {
            Nein::Gestuetzt
        } else if p.lage(sim).rot.rotate(Vec3::Y).y < 0.75 {
            Nein::Seite
        } else if kg > hb.traegt {
            Nein::Schwer(kg, hb.traegt)
        } else {
            return None;
        })
    }

    /// which way one points in the frame of another: to the left, up (radians)
    fn weist(&self, sim: &Simulation, l: &Iso, k: usize) -> [f64; 2] {
        let d = l.rot.inverse_rotate(self.panzer[k].lage(sim).rot.rotate(VORN));
        [atan2(d.x, d.z), atan2(d.y, sqrt(d.x * d.x + d.z * d.z))]
    }

    /// the vehicle nearest behind the arm, and how it goes to it
    pub fn anfahrt(&self, sim: &Simulation, i: usize) -> Option<Anfahrt> {
        let p = self.panzer.get(i)?;
        let hb = p.bau.hubarm.as_ref()?;
        let l = p.lage(sim);
        let spitze = l.transform_point(hb.bolzen - Vec3::new(0.0, 0.0, hb.lang));
        // ---- the hull nearest to the fork (over the ground)
        let mut best: Option<(f64, usize)> = None;
        for (k, q) in self.panzer.iter().enumerate() {
            if k == i || q.fracht.is_some_and(|f| f.0 == i) || q.flug.as_ref().is_some_and(|f| f.luft) {
                continue;
            }
            let a = q.lage(sim).inverse_transform_point(spitze) - q.bau.mitte;
            let (x, z) = ((a.x.abs() - q.bau.halb.x).max(0.0), (a.z.abs() - q.bau.halb.z).max(0.0));
            let d = sqrt(x * x + z * z);
            // (behind it, not beside it)
            if d < SEHEN && a.y.abs() < 4.0 && l.inverse_transform_point(q.lage(sim).transform_point(q.bau.mitte)).z < hb.heck && best.is_none_or(|b| d < b.0) {
                best = Some((d, k));
            }
        }
        let (_, k) = best?;
        let q = &self.panzer[k];
        let achse = q.lage(sim).transform_point(aufnahme(&q.bau));
        let a = l.inverse_transform_point(achse);
        let [winkel, _] = self.weist(sim, &l, k);
        let [von, bis] = hb.reicht(&p.bau);
        let weit = hb.bolzen.z - a.z;
        // (from too far it is led to a hand's breadth into its reach)
        let rand = if p.tempo(sim).abs() < 0.15 { RAND } else { 0.0 };
        let rest = if weit > bis + rand { weit - bis + 0.20 } else if weit < von - rand { weit - von - 0.10 } else { 0.0 };
        let grund = self.hebt_nicht(sim, i, k, hb).or_else(|| {
            if winkel.abs() > VIERTEL {
                return Some(Nein::Heck);
            }
            let s = hb.stellung(&p.bau, a.y, clamp(weit, von, bis), 0.0);
            let unten = self.hub_tief(sim, i, &l, hb, clamp(weit, von, bis));
            (rest == 0.0 && ((hb.gabel(s).y - a.y).abs() > 0.02 || unten > a.y + 0.01 || a.y + 0.6 * HUB > hb.gabel([0.0, VIERTEL, s[2]]).y)).then_some(Nein::Hoehe)
        });
        let ruht = q.tempo(sim).abs() < 0.3;
        Some(Anfahrt { wer: k, grund, rest, weit, seite: a.x, winkel, kg: q.vorderlast(sim), ganz: q.gewicht(), achse, passt: grund.is_none() && rest == 0.0 && a.x.abs() < DANEBEN && winkel.abs() < SCHRAEG && ruht })
    }

    /// how low the fork may lie so far behind the bolt (the vehicle's frame): the arm a hand's breadth over the ground all along
    fn hub_tief(&self, sim: &Simulation, i: usize, l: &Iso, hb: &Hubbau, weit: f64) -> f64 {
        let f = Filter::mask(BODEN).excluding(self.panzer[i].koerper);
        let unten = hb.bolzen.y - self.panzer[i].bau.gelenke[hb.schlitten].bis;
        let auf = |z: f64| {
            let o = l.transform_point(Vec3::new(hb.bolzen.x, 0.9, hb.bolzen.z - z));
            sim.world().ray_cast(o, -Vec3::Y, 2.6, &f).map_or(-1.0, |(_, h)| l.inverse_transform_point(h.point).y) + UEBER + hb.dick[1]
        };
        // (in its middle it is as high as the mean of its ends)
        auf(weit).max(auf(weit + 0.25)).max(2.0 * auf(0.5 * weit) - unten) + hb.auflage
    }

    // ---- the ticks

    /// before the vehicles' own: how fast one with its arm out or with a load drives
    pub(crate) fn hubarme_vor(&mut self) {
        for p in self.panzer.iter_mut() {
            let Some(h) = &p.hubarm else { continue };
            let hoechst = match h.phase {
                Phase::Ein if p.bau.hubarm.as_ref().is_none_or(|b| p.gelenke[b.arm] < 0.5) => f64::INFINITY,
                Phase::Traegt => SCHLEPPT,
                _ => SCHRITT,
            };
            p.schritt = p.schritt.min(hoechst);
            // (the beacons go on by themselves as soon as it blocks the way, off again after it)
            let blinkt = hoechst.is_finite() || h.zieht;
            if blinkt != h.blinkt {
                p.leuchtet = blinkt;
            }
            if let Some(h) = p.hubarm.as_mut() {
                h.blinkt = blinkt;
            }
        }
    }

    /// after them, before the physics' step: every arm on its way, what it carries
    pub(crate) fn hubarme(&mut self, sim: &mut Simulation) {
        for p in self.panzer.iter_mut() {
            (p.am_hubarm, p.mitbremse, p.hublast) = (false, 0.0, [0.0; 2]);
        }
        for i in 0..self.panzer.len() {
            let Some(mut h) = self.panzer[i].hubarm.take() else { continue };
            let bau = self.panzer[i].bau.clone();
            if let Some(hb) = &bau.hubarm {
                self.hubarm_tick(sim, i, &bau, hb, &mut h);
            }
            self.panzer[i].hubarm = Some(h);
        }
    }

    /// (another fight, everything back at its place) nothing lies on any arm but on the player's
    pub(crate) fn hubarme_leeren(&mut self, sim: &mut Simulation, ausser: Option<usize>) {
        for i in (0..self.panzer.len()).filter(|&i| Some(i) != ausser) {
            if let Some(mut h) = self.panzer[i].hubarm.take() {
                self.vom_hubarm(sim, &mut h);
                self.panzer[i].hubarm = Some(h);
            }
        }
    }

    /// it lets go of what lies on it
    fn vom_hubarm(&mut self, sim: &mut Simulation, h: &mut Hubarm) {
        if let Some(j) = h.gelenk.take() {
            sim.remove_joint(j);
        }
        if let Some(p) = h.an.take().and_then(|k| self.panzer.get_mut(k)) {
            (p.am_hubarm, p.mitbremse, p.geschleppt, p.ruhig) = (false, 0.0, false, 0);
        }
        (h.gehoben, h.kg, h.ganz, h.liegt) = (0.0, 0.0, 0.0, false);
        if h.phase != Phase::Ein {
            h.phase = Phase::Aus;
        }
    }

    fn hubarm_sagt(&mut self, i: usize, was: &'static str) {
        if i == self.mein {
            self.ansage = Some(was);
        }
    }

    fn hubarm_tick(&mut self, sim: &mut Simulation, i: usize, bau: &Bauart, hb: &Hubbau, h: &mut Hubarm) {
        if self.panzer[i].zerstoert() || self.panzer[i].fracht.is_some() || self.schirme.haelt(self.panzer[i].koerper) {
            self.vom_hubarm(sim, h);
            h.zieht = false;
            return;
        }
        let l = self.panzer[i].lage(sim);
        self.winde_tick(sim, i, h);
        let geh = |p: &mut Panzer, k: usize, soll: f64, mal: f64| {
            p.gelenke[k] = hin(p.gelenke[k], soll, bau.gelenke[k].tempo * mal * DT);
            (p.gelenke[k] - soll).abs() < 2e-3
        };
        let stellen = |p: &mut Panzer, s: [f64; 3], mal: f64| geh(p, hb.schlitten, s[0], mal) & geh(p, hb.arm, s[1], mal) & geh(p, hb.schuss, s[2], mal);
        match h.phase {
            Phase::Ein => {
                // (in and up first, then it swings up to the tail)
                let p = &mut self.panzer[i];
                let kurz = geh(p, hb.schuss, 0.0, 1.0) & geh(p, hb.schlitten, bau.gelenke[hb.schlitten].ruhe, 1.0) & geh(p, hb.brille, 0.0, 1.0);
                h.liegt = geh(p, hb.arm, if kurz { bau.gelenke[hb.arm].ruhe } else { p.gelenke[hb.arm].min(VIERTEL) }, 1.0) && kurz;
            }
            Phase::Aus => {
                let tief = self.hub_tief(sim, i, &l, hb, hb.lang);
                let p = &mut self.panzer[i];
                geh(p, hb.brille, 0.0, 1.0);
                h.liegt = if p.gelenke[hb.arm] < 80.0 * GRAD && !h.liegt {
                    geh(p, hb.arm, VIERTEL, 1.0);
                    false
                } else {
                    // (its section in before it leans on anything)
                    stellen(p, hb.stellung(bau, tief, hb.lang, 0.0), 1.0)
                };
                (h.an, h.kg, h.gehoben) = (None, 0.0, 0.0);
            }
            Phase::Greift => self.hubarm_greift(sim, i, bau, hb, h, &l, &stellen, &geh),
            Phase::Hebt | Phase::Traegt | Phase::Senkt => self.hubarm_traegt(sim, i, bau, hb, h, &l, &stellen, &geh),
        }
    }

    /// low under the axle, then up to it
    #[allow(clippy::too_many_arguments)]
    fn hubarm_greift(&mut self, sim: &mut Simulation, i: usize, bau: &Bauart, hb: &Hubbau, h: &mut Hubarm, l: &Iso, stellen: &impl Fn(&mut Panzer, [f64; 3], f64) -> bool, geh: &impl Fn(&mut Panzer, usize, f64, f64) -> bool) {
        let Some(k) = h.an.filter(|&k| k < self.panzer.len()) else {
            h.phase = Phase::Aus;
            return;
        };
        let q = &self.panzer[k];
        let a = l.inverse_transform_point(q.lage(sim).transform_point(aufnahme(&q.bau)));
        let weit = hb.bolzen.z - a.z;
        let [von, bis] = hb.reicht(bau);
        if self.hebt_nicht(sim, i, k, hb).is_some() || q.tempo(sim).abs() > 0.3 || weit < von - 2.0 * RAND || weit > bis + 2.0 * RAND || a.x.abs() > DANEBEN + 0.05 {
            (h.phase, h.an, h.liegt) = (Phase::Aus, None, false);
            self.hubarm_sagt(i, "Das Fahrzeug hat sich bewegt: Noch einmal heranfahren.");
            return;
        }
        let [winkel, nick] = self.weist(sim, l, k);
        h.winkel = winkel;
        let tief = self.hub_tief(sim, i, l, hb, weit);
        let p = &mut self.panzer[i];
        let gerade = geh(p, hb.brille, clamp(winkel, bau.gelenke[hb.brille].von, bau.gelenke[hb.brille].bis), 0.5);
        if !h.liegt {
            h.liegt = stellen(p, hb.stellung(bau, tief.min(a.y - 0.03), weit, 0.0), 1.0) && gerade;
            (h.hoch, h.weit, h.neigt) = (hb.gabel(p.hubstand(hb)).y, weit, p.gelenke[hb.arm] - VIERTEL);
            return;
        }
        h.hoch = (h.hoch + NAEHERT * DT).min(a.y + 0.01);
        h.neigt = hin(h.neigt, clamp(nick, 0.0, TIEF), 0.03 * DT);
        stellen(p, hb.stellung(bau, h.hoch, weit, h.neigt), 1.0);
        let g = hb.gabel(p.hubstand(hb));
        if g.y < a.y - 2e-3 {
            return;
        }
        // ---- it bears: the axle hangs on it where it is, what it is beside goes away as it is lifted
        (h.phase, h.liegt, h.hoch, h.traf, h.weit, h.versatz) = (Phase::Hebt, false, g.y, g.y, weit, (a - g, 1.0));
        let ort = l.transform_point(g);
        p.laute.push(Laut { art: LautArt::Gurt, ort });
        self.panzer[k].ruhig = 0;
        self.hubarm_traegt(sim, i, bau, hb, h, l, stellen, geh);
    }

    /// up, down, or as it is while it drives
    #[allow(clippy::too_many_arguments)]
    fn hubarm_traegt(&mut self, sim: &mut Simulation, i: usize, bau: &Bauart, hb: &Hubbau, h: &mut Hubarm, l: &Iso, stellen: &impl Fn(&mut Panzer, [f64; 3], f64) -> bool, geh: &impl Fn(&mut Panzer, usize, f64, f64) -> bool) {
        let Some(k) = h.an.filter(|&k| k < self.panzer.len() && self.panzer[k].fracht.is_none() && !self.panzer[k].am_haken) else {
            self.vom_hubarm(sim, h);
            return;
        };
        let nach = aufnahme(&self.panzer[k].bau);
        let lk = self.panzer[k].lage(sim);
        // ---- it has torn off
        let anker = |p: &Panzer, h: &Hubarm| hb.gabel(p.hubstand(hb)) + h.versatz.0 * sanft(h.versatz.1);
        if h.gelenk.is_some() && (l.transform_point(anker(&self.panzer[i], h)) - lk.transform_point(nach)).length() > 0.40 {
            self.vom_hubarm(sim, h);
            self.hubarm_sagt(i, "Das Fahrzeug ist vom Hubarm gerutscht.");
            return;
        }
        let [winkel, nick] = self.weist(sim, l, k);
        h.winkel = winkel;
        geh(&mut self.panzer[i], hb.brille, clamp(winkel, bau.gelenke[hb.brille].von, bau.gelenke[hb.brille].bis), 2.0);
        h.gehoben = self.panzer[k].vorn_ueber(sim);
        // ---- the slide and the arm
        let mut fest = h.gelenk.is_some() && h.phase == Phase::Traegt;
        let folgt = if h.phase == Phase::Traegt { h.folgt() } else { 0.0 };
        if folgt != 0.0 {
            let grenze = |weg: f64, n: f64| hb.gabel([weg, VIERTEL + n, h.weit - hb.lang]).y;
            let (tief, hoch) = (grenze(bau.gelenke[hb.schlitten].bis, clamp(h.neigt, 0.0, TIEF)), grenze(bau.gelenke[hb.schlitten].von, -HOCH));
            h.hoch = clamp(h.hoch + folgt * DT, tief, hoch);
            stellen(&mut self.panzer[i], hb.stellung(bau, h.hoch, h.weit, h.neigt), 4.0);
            fest = false;
        }
        if h.phase != Phase::Traegt {
            let oben = h.traf + HUB;
            let hoechst = hb.gabel([bau.gelenke[hb.schlitten].von, VIERTEL + clamp(h.neigt, 0.0, TIEF), h.weit - hb.lang]).y;
            let ziel = if h.phase == Phase::Hebt { oben.min(hoechst) } else { f64::NEG_INFINITY };
            h.hoch = hin(h.hoch, ziel, HEBT * DT);
            h.neigt = hin(h.neigt, clamp(nick, 0.0, TIEF), 0.05 * DT);
            stellen(&mut self.panzer[i], hb.stellung(bau, h.hoch, h.weit, h.neigt), 1.0);
            h.versatz.1 = (h.versatz.1 - DT / RUECKT).max(0.0);
            // (back on its wheels, or the arm is as low as it gets: they carry it)
            let unten = hb.stellung(bau, h.hoch, h.weit, h.neigt);
            if h.phase == Phase::Senkt && (h.gehoben < 0.004 || hb.gabel(unten).y > h.hoch + 0.02) {
                self.vom_hubarm(sim, h);
                let ort = l.transform_point(hb.gabel(self.panzer[i].hubstand(hb)));
                self.panzer[i].laute.push(Laut { art: LautArt::Gurt, ort });
                self.hubarm_sagt(i, "Abgesetzt. Ein Stück vorfahren, dann den Hubarm einklappen (T).");
                return;
            }
            if h.phase == Phase::Hebt && h.hoch >= ziel - 1e-6 && h.versatz.1 == 0.0 {
                (h.phase, h.soll) = (Phase::Traegt, h.gehoben);
                let ort = l.transform_point(hb.gabel(self.panzer[i].hubstand(hb)));
                self.panzer[i].laute.push(Laut { art: LautArt::Gurt, ort });
                self.hubarm_sagt(i, "Angehoben und gesichert. Langsam anfahren.");
            }
            fest = false;
        }
        // ---- the ball on which it turns
        if !fest {
            if let Some(j) = h.gelenk.take() {
                sim.remove_joint(j);
            }
            let quer = |s: f64| Quat::from_axis_angle(Vec3::Y, s * VIERTEL);
            let kind = if h.phase == Phase::Traegt { JointKind::Ball { cone: Some(KNICK), twist: Some((-NEIGT, NEIGT)) } } else { JointKind::BALL };
            let frame_a = Iso::new(anker(&self.panzer[i], h) - bau.mitte, quer(1.0));
            let frame_b = Iso::new(nach - self.panzer[k].bau.mitte, quer(1.0));
            h.gelenk = sim.add_joint_local(Joint { a: self.panzer[i].koerper, b: self.panzer[k].koerper, frame_a, frame_b, kind, collide_connected: false, user: 0 }).ok();
        }
        // ---- its weight on the tail, its brakes
        let teil = clamp(h.gehoben / self.panzer[k].bau.ruhe.max(0.03), 0.0, 1.0);
        (h.kg, h.ganz) = (self.panzer[k].vorderlast(sim) * teil, self.panzer[k].gewicht());
        let p = &self.panzer[i];
        let (v, fahrt, leer) = (p.tempo(sim), p.fahrt, p.ruhig > 60);
        let p = &mut self.panzer[i];
        p.hublast = [h.kg * 9.81, hb.bolzen.z - h.weit];
        p.last = h.ganz;
        let q = &mut self.panzer[k];
        q.am_hubarm = true;
        q.fahrt = v;
        q.mitbremse = if q.zerstoert() { 0.0 } else if v.abs() < 0.15 && fahrt == 0.0 { 3.0 } else { clamp((v.abs() - fahrt.abs() - 0.06) * 9.0, 0.0, 6.0) };
        // (parked, with nobody in the lorry, both are held where they stand: panzer.rs)
        (q.geschleppt, q.ruhig) = if leer { (false, 61) } else { (true, 0) };
        // ---- both stand where they stand, on a slope too
        self.verkeilt(sim, i, i, Vec3::ZERO);
        self.verkeilt(sim, i, k, Vec3::ZERO);
        // ---- the fork's bolt rubs: it swings less
        let (ki, kk) = (self.panzer[i].koerper, self.panzer[k].koerper);
        if let (Some(a), Some(b), Some(m)) = (sim.velocity(ki), sim.velocity(kk), sim.mass(kk)) {
            let up = l.rot.rotate(Vec3::Y);
            let w = (b.1 - a.1).dot(up);
            let halt = REIBT * h.kg * 9.81 * DT;
            let j = up * clamp(-w * m.inertia.at(1, 1) * 0.5, -halt, halt);
            sim.apply_angular_impulse(kk, j);
            sim.apply_angular_impulse(ki, -j);
        }
    }

    /// while the lorry `i` stands on its brakes the one of number `k`, itself or what it tows, does not creep down a slope or after a rope that
    /// pulls at it with `zug` (N)
    pub(crate) fn verkeilt(&self, sim: &mut Simulation, i: usize, k: usize, zug: Vec3) {
        let (p, q) = (&self.panzer[i], &self.panzer[k]);
        if p.fahrt.abs() > 0.05 || p.tempo(sim).abs() > 0.3 || p.ruhig > 60 {
            return;
        }
        let (l, m) = (p.lage(sim), q.gewicht());
        let up = l.rot.rotate(Vec3::Y);
        let f = zug - Vec3::Y * (9.81 * m);
        let f = f - up * f.dot(up);
        let haelt = (KEILE * m * 9.81 / f.length().max(1.0)).min(1.0);
        sim.apply_impulse(q.koerper, f * (-haelt * DT), q.lage(sim).pos);
    }

    // ---- the winch at the tail

    /// its key: the rope on what stands behind, then it pulls, stands
    fn winde_am_heck(&mut self, sim: &Simulation, i: usize) -> &'static str {
        if self.panzer[i].kran_haelt() && self.panzer[i].platz == Platz::Richtschuetze {
            return "Die Winde bedient der Fahrer.";
        }
        if self.seil.is_some_and(|s| s.0 == i) {
            let Some(h) = self.panzer[i].hubarm.as_mut() else { return "" };
            (h.zieht, h.klemmt) = (!h.zieht, 0.0);
            return if h.zieht { "Die Winde zieht." } else { "Die Winde hält." };
        }
        let Some((k, weit)) = self.winde_reicht(sim, i) else { return "Hinter dem Wagen ist nichts, woran das Seil der Winde reicht." };
        self.seil = Some((i, k));
        let ort = self.panzer[i].lage(sim).pos;
        self.panzer[i].laute.push(Laut { art: LautArt::Gurt, ort });
        if let Some(h) = self.panzer[i].hubarm.as_mut() {
            (h.seil, h.zieht, h.klemmt) = (weit + 0.15, false, 0.0);
        }
        "Seil eingehängt. V: Die Winde zieht."
    }

    /// whom the winch's rope reaches: the nearest one behind the tail -> which one, how far
    pub fn winde_reicht(&self, sim: &Simulation, i: usize) -> Option<(usize, f64)> {
        let p = self.panzer.get(i)?;
        let von = p.bau.seil.filter(|_| p.bau.hubarm.is_some())?;
        let l = p.lage(sim);
        let a = l.transform_point(von);
        (0..self.panzer.len()).filter(|&k| k != i && self.panzer[k].fracht.is_none() && !self.panzer[k].flug.as_ref().is_some_and(|f| f.luft)).filter_map(|k| {
            let q = l.inverse_transform_point(self.haken(sim, k, a)) - von;
            (q.z < 0.0 && q.x.abs() < 1.2 - 0.8 * q.z && q.length() < SEIL_LANG).then_some((k, q.length()))
        }).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn winde_tick(&mut self, sim: &Simulation, i: usize, h: &mut Hubarm) {
        let Some((_, k)) = self.seil.filter(|s| s.0 == i) else {
            (h.zieht, h.zug) = (false, 0.0);
            return;
        };
        let Some((a, b)) = self.seil_enden(sim) else { return };
        let weit = (b - a).length();
        h.zug = h.zugkraft(weit, 0.0, self.panzer[k].bau.w.masse);
        if !h.zieht {
            return;
        }
        if weit < SEIL_NAH {
            h.zieht = false;
            self.hubarm_sagt(i, "Es steht am Heck. T: Seil aushängen.");
        } else if h.zug < 0.95 * SEIL_KRAFT {
            h.seil = (h.seil - SEIL_TEMPO * DT).max(SEIL_NAH - 1.2);
            h.klemmt = 0.0;
        } else {
            h.klemmt += DT;
            if h.klemmt > 5.0 {
                h.zieht = false;
                self.hubarm_sagt(i, "Die Winde schafft es nicht: Etwas hält es fest.");
            }
        }
    }
}

impl Hubarm {
    /// how fast the arm goes up or down while it carries (m/s): fast where the wheels would touch the ground or hang high, slowly back to where they were
    fn folgt(&self) -> f64 {
        let (tief, hoch, ab) = (HOEHE[0] - self.gehoben, self.gehoben - HOEHE[1], self.soll - self.gehoben);
        if tief > 0.0 {
            (8.0 * tief).min(FOLGT)
        } else if hoch > 0.0 {
            -(8.0 * hoch).min(FOLGT)
        } else if ab.abs() > 0.03 {
            clamp(ab, -0.06, 0.06)
        } else {
            0.0
        }
    }

    /// how hard the rope pulls that is stretched to this length at this speed
    pub(crate) fn zugkraft(&self, weit: f64, rate: f64, masse: f64) -> f64 {
        if weit <= self.seil { 0.0 } else { {
            let m = masse.max(12.0e3);
            clamp(9.0 * m * (weit - self.seil) + 3.0 * m * rate, 0.0, SEIL_KRAFT)
        } }
    }
}

/// what the towed one's wheel holds against its rolling (N s): its share of the weight on it, the brakes that work with the lorry's (m/s²)
pub(crate) fn rollt_mit(luftlos: bool, grenze: f64, masse: f64, bremse: f64) -> f64 {
    (if luftlos { PLATT } else { ROLLT }) * grenze + bremse * masse * DT
}

/// what the player wants of an arm that works: nothing but the brake
pub(crate) fn gehalten() -> Befehl {
    Befehl { bremse: true, ..Befehl::default() }
}

impl Gefecht {
    /// the chains that hold the axle on the fork, from its eyes round the axle beside it: whose, both ends in its frame
    pub fn hubketten(&self, sim: &Simulation) -> Vec<(usize, [Vec3; 2])> {
        let mut v = Vec::new();
        for (i, p) in self.panzer.iter().enumerate() {
            let (Some(h), Some(hb)) = (&p.hubarm, &p.bau.hubarm) else { continue };
            let Some(q) = h.an.filter(|_| h.phase == Phase::Traegt).and_then(|k| self.panzer.get(k)) else { continue };
            let g = crate::panzer::gelenk_iso(&p.bau, &p.lage(sim), p.turm, p.rohr, &p.gelenke, hb.brille);
            let (l, mein) = (q.lage(sim), p.lage(sim));
            let a = aufnahme(&q.bau);
            for o in &hb.ketten {
                let s = o.x.signum();
                v.push((i, [l.transform_point(a + Vec3::new(s * (o.x.abs() + 0.10), 0.14 * q.bau.rolle_r + 0.08, 0.0)), g.transform_point(*o)].map(|p| mein.inverse_transform_point(p))));
            }
        }
        v
    }
}
