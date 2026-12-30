// feuerauftrag -- (the region) orders to fire at an area: the crews of the howitzers drive forward over roads and farm tracks, take their places in a
// field, lay, fire together in high arcs, change their place after a while, take on shells elsewhere and go on
//
//   Feuerauftrag   an order: where, how wide, how many rounds, whose
//   Raum           a field where some guns stand side by side: found by throws of the dice, looked at step by step
//   Dienst         one gun on duty: what it does, its way, its place
//   Netz           the roads about the area as those crews know them (panzer_ki.rs, Strassen); what lies on a street makes it dear, so they drive round
//                  heaps of rubble and craters
//   Artillerie     all of it (Gefecht::feuer): `befehlen`, `tick` once a tick before anybody moves, `auftrag` what a gun's crew does now
//   Bomber         a plane that flies over the area by turns and lets its bombs fall there
//
// Rules of a game, no more: a gun hits about the place it is told, wider the farther that is; where it stands follows from what looks right and leaves
// the others room.  Without an order nothing here does anything.  Everything is counted in ticks and drawn from the order's number: the same game
// twice is the same.  Only one thing that takes long is done in a tick (a step of a search, one gun's way).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;

use base::rng::Pcg32;
use landstrich::orte::OrtArt;
use landstrich::typen::{Decke, Frucht};
use landstrich::wege::{Art as Wegart, Kante, KEINER};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Simulation, Vec3};

use crate::bauart::Art;
use crate::flugplatz::Land;
use crate::gefecht::{Gefecht, Geschoss};
use crate::land_boden::{auf_karte, im_land};
use crate::munster::Gelaende;
use crate::panzer::{Auftrag, Panzer};
use crate::panzer_ki::Strassen;
use crate::spiel::{Modus, Spiel, DT, TAKTE};
use crate::startplatz::{self, Startplatz};
use crate::waffen::{Flug, Waffe, LENKBOMBE};
use crate::zerstoerung::auflage::Auflage;
use crate::zerstoerung::raffer::Einschlag;

type P = [f64; 2];

/// an order without an end
pub const DAUER: u32 = u32::MAX;
/// so far from the area's middle a battery stands, so far it may stand and still fire (m)
const FERNE: P = [2500.0, 4300.0];
const REICHT: P = [900.0, 5600.0];
/// from one gun to the next (m)
const ABSTAND: f64 = 48.0;
/// so many places a field has
const PLAETZE: usize = 7;
/// after so many throws without a field it is content with less
const SCHWER: u32 = 1200;
/// half of the box of roads round an area (m)
const NETZ: f64 = 7000.0;
/// how fast they drive on a road, on a bridge, over a field (m/s)
const TEMPO: [f64; 3] = [12.5, 6.5, 5.0];
/// a gun waits at most so long for the others before the first round from a new place (ticks)
const WARTEN: u32 = 45 * TAKTE;
/// how many places within an area are fired at again and again; so many rounds until all guns go on to the next ones
const HERDE: u32 = 10;
const WEITER: u32 = 90;

fn weit(a: P, b: P) -> f64 {
    let (x, z) = (a[0] - b[0], a[1] - b[1]);
    sqrt(x * x + z * z)
}

/// the yaw from one place to another (as everywhere: -Z at 0)
fn gier(von: P, nach: P) -> f64 {
    atan2(-(nach[0] - von[0]), -(nach[1] - von[1]))
}

fn wrap(w: f64) -> f64 {
    game::camera::wrap_angle(w)
}

fn flach(v: Vec3) -> P {
    [v.x, v.z]
}

/// a gun that can be told where to fire and to drive there, or stands ready beside its lorry
pub fn geschuetz(p: &Panzer) -> bool {
    p.bau.w.haubitze && !p.zerstoert() && !p.wasser.verloren() && p.zivil.is_none()
}

/// it cannot drive: it fires from where it stands
fn steht_fest(p: &Panzer) -> bool {
    p.bau.gezogen.is_some()
}

// ---- the orders

#[derive(Clone, Debug)]
pub struct Feuerauftrag {
    pub nr: u32,
    pub seite: u8,
    /// the area: its middle, half its width (m)
    pub ziel: P,
    pub halb: f64,
    /// rounds that are still to be fired (DAUER: on and on), fired so far
    pub schuss: u32,
    pub gefeuert: u32,
    /// the way from the area to where its guns come from
    pub her: P,
    /// the player asked for it: he is told how it goes
    pub gerufen: bool,
    land: Land,
    /// what has been found for it so far, the one that is looked for
    raeume: Vec<Raum>,
    suche: Option<Suche>,
    wuerfe: u32,
    gesagt: u8,
}

/// a place for one gun
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stellung {
    pub ort: P,
    /// the way to its target
    pub gier: f64,
    /// where it leaves the road: the street, its point
    strasse: (usize, usize),
    ab: P,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Raum {
    pub mitte: P,
    /// shells wait here, nobody fires
    pub nachschub: bool,
    pub plaetze: Vec<(Stellung, Option<usize>)>,
    /// since when the first gun is ready, whether they have begun
    bereit: Option<u32>,
    feuer: bool,
}

/// a search under way: which throw, the field that is looked at just now
#[derive(Clone, Debug, PartialEq)]
struct Suche {
    nachschub: bool,
    /// about here (None: about the area)
    um: Option<P>,
    wurf: u32,
    feld: Option<(P, usize, Vec<Stellung>)>,
    /// the place whose ways are looked at for trunks, how many pieces of them are done
    pruefen: Option<(Stellung, usize)>,
    /// what it did so far, a unit is some microseconds
    arbeit: u32,
}

/// so much of it in a tick
const ARBEIT: u32 = 90;
/// so long may the way to the next field be (m), so much longer with each throw that found none
const UMWEG: P = [2600.0, 4.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tut {
    /// it has no place yet
    Sucht,
    /// it has one and asks for the way
    Plant,
    Faehrt,
    /// it stands there and lays
    Richtet,
    Feuert,
    /// it makes ready to leave
    Packt,
    /// it takes on shells
    Laedt,
}

#[derive(Clone, Debug)]
pub struct Dienst {
    /// Gefecht::panzer
    pub wer: usize,
    pub auftrag: u32,
    pub tun: Tut,
    /// it does not drive (a gun without its lorry)
    fest: bool,
    pub stellung: Option<Stellung>,
    /// where it drives; how fast each point may be passed
    pub weg: Vec<P>,
    tempo: Vec<f32>,
    pub am: usize,
    /// rounds it still fires from here, how many salvos so far
    pub salve: u32,
    salven: u32,
    seit: u32,
    /// where the next round goes
    schuss: Option<Vec3>,
    merkt: f64,
    fest_seit: u32,
    zurueck: u32,
    dreht: f64,
    wartet: u32,
    wieder: (u32, P),
    /// streets it was stuck in
    meiden: Vec<usize>,
    strassen: Vec<usize>,
    /// it is put down at this point of its way (Gefecht does that)
    pub(crate) springt: Option<usize>,
    /// how often it was stuck, had to be helped on (the tests)
    pub klemmte: u32,
    pub geholfen: u32,
    pub angekommen: u32,
}

impl Dienst {
    fn neu(wer: usize, auftrag: u32, fest: bool) -> Dienst {
        Dienst { wer, auftrag, tun: if fest { Tut::Richtet } else { Tut::Sucht }, fest, stellung: None, weg: Vec::new(), tempo: Vec::new(), am: 0, salve: 0, salven: 0, seit: 0, schuss: None, merkt: 0.0, fest_seit: 0, zurueck: 0, dreht: 0.0, wartet: 0, wieder: (0, [0.0; 2]), meiden: Vec::new(), strassen: Vec::new(), springt: None, klemmte: 0, geholfen: 0, angekommen: 0 }
    }

    /// where its next round goes (the tests)
    pub fn zielt(&self) -> Option<Vec3> {
        self.schuss
    }

    fn jetzt(&mut self, t: Tut) {
        (self.tun, self.seit) = (t, 0);
    }
}

/// what the player is told (spiel.rs)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Funk {
    Faehrt,
    Feuer,
    Fertig,
}

/// an order as the map shows it: where, how wide, the rounds still to come (None: no end), those fired, its guns, whether they all still drive
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lage {
    pub ziel: P,
    pub halb: f64,
    pub offen: Option<u32>,
    pub gefeuert: u32,
    pub geschuetze: usize,
    pub faehrt: bool,
    pub gerufen: bool,
}

// ---- the roads

#[derive(Clone, Debug)]
pub struct Netz {
    pub kasten: [f64; 4],
    pub strassen: Strassen,
    /// each street's number in Wegenetz::kanten, what it costs without rubble
    pub nummer: Vec<u32>,
    grund: Vec<f64>,
    /// the streets by the damage's tiles, those whose tiles changed
    kacheln: BTreeMap<(i32, i32), Vec<u32>>,
    offen: BTreeSet<u32>,
    lauf: u32,
    bruecken: Vec<P>,
    /// whether a street hangs together with the most of them: from the others one gets nowhere
    haupt: Vec<bool>,
}

/// a crew drives there
fn befahrbar(k: &Kante) -> bool {
    k.knoten[0] != KEINER && k.knoten[1] != KEINER && !k.gesperrt && k.strasse() && k.unter.is_empty() && !matches!(k.art, Wegart::Autobahn | Wegart::Rampe | Wegart::Waldweg) && k.profil.halb >= 1.4 && k.lang() > 0.5
}

/// how dear a street is against a good road
fn langsam(k: &Kante) -> f64 {
    match k.art {
        Wegart::Haupt | Wegart::Neben => 1.0,
        Wegart::Weg => 1.25,
        Wegart::Feldweg => 1.7,
        _ => 1.5,
    }
}

/// what lies on a street makes it so much longer (m): a heap or a crater one drives over slowly; more than that, nobody goes there who has another way
pub fn belag(a: &Auflage, k: &Kante) -> f64 {
    let lang = k.lang();
    let n = (lang / 2.5) as usize + 1;
    let mut m = 0.0f64;
    for i in 0..=n {
        let s = lang * i as f32 / n as f32;
        let hoch = [-0.55f32, 0.0, 0.55].iter().map(|q| { let p = k.ort(s, q * k.profil.halb); a.an((p.0 + k.um.0) as f64, (p.1 + k.um.1) as f64).abs() }).fold(0.0, f64::max);
        m += if hoch > 0.8 { 700.0 } else if hoch > 0.4 { 90.0 } else if hoch > 0.15 { 8.0 } else { 0.0 };
    }
    m.min(9000.0)
}

/// which streets belong to the piece of the net with the most metres
fn groesstes(knoten: usize, linien: &[(usize, usize, Vec<P>)]) -> Vec<bool> {
    let mut zu: Vec<usize> = (0..knoten).collect();
    fn ganz_oben(zu: &mut [usize], mut k: usize) -> usize {
        while zu[k] != k {
            zu[k] = zu[zu[k]];
            k = zu[k];
        }
        k
    }
    for (a, b, _) in linien {
        let (a, b) = (ganz_oben(&mut zu, *a), ganz_oben(&mut zu, *b));
        zu[a.max(b)] = a.min(b);
    }
    let wo: Vec<usize> = linien.iter().map(|l| ganz_oben(&mut zu, l.0)).collect();
    let mut lang = alloc::vec![0.0f64; knoten];
    for (k, l) in wo.iter().zip(linien) {
        lang[*k] += l.2.windows(2).map(|w| weit(w[0], w[1])).sum::<f64>();
    }
    let best = (0..knoten).max_by(|a, b| lang[*a].total_cmp(&lang[*b])).unwrap_or(0);
    wo.iter().map(|k| *k == best).collect()
}

impl Netz {
    pub fn neu(land: Land, mitte: P, halb: f64) -> Netz {
        let w = &land.0.wege;
        let kasten = [mitte[0] - halb, mitte[1] - halb, mitte[0] + halb, mitte[1] + halb];
        let alle: BTreeSet<u32> = w.korb.kasten(kasten.map(|v| v as f32)).into_iter().map(|n| w.stuecke[n as usize].0).collect();
        let mut knoten: Vec<P> = Vec::new();
        let mut nr: BTreeMap<u32, usize> = BTreeMap::new();
        let (mut linien, mut nummer, mut faktor) = (Vec::new(), Vec::new(), Vec::new());
        for e in alle {
            let k = &w.kanten[e as usize];
            if !befahrbar(k) {
                continue;
            }
            let [a, b] = k.knoten.map(|q| *nr.entry(q).or_insert_with(|| { let q = &w.knoten[q as usize]; knoten.push([(q.um.0 + q.p.0) as f64, (q.um.1 + q.p.1) as f64]); knoten.len() - 1 }));
            let n = (k.lang() / 16.0) as usize + 1;
            linien.push((a, b, (0..=n).map(|i| { let p = k.ort(k.lang() * i as f32 / n as f32, 0.0); [(p.0 + k.um.0) as f64, (p.1 + k.um.1) as f64] }).collect()));
            nummer.push(e);
            faktor.push(langsam(k));
        }
        let haupt = groesstes(knoten.len(), &linien);
        let mut strassen = Strassen::mit_linien(knoten, linien);
        let mut grund = Vec::with_capacity(nummer.len());
        let mut kacheln: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
        for i in 0..nummer.len() {
            let (p, lang) = strassen.strasse(i);
            let s = crate::zerstoerung::auflage::SEITE as f64;
            let da: BTreeSet<(i32, i32)> = p.iter().map(|q| [q[0], q[1]].map(|v| landstrich::noise::floor_i((v / s) as f32))).map(|q| (q[0], q[1])).collect();
            for t in da {
                kacheln.entry(t).or_default().push(i as u32);
            }
            grund.push(lang * (faktor[i] - 1.0));
        }
        for (i, g) in grund.iter().enumerate() {
            strassen.verteuern(i, *g);
        }
        let drin = |p: P| p[0] > kasten[0] && p[0] < kasten[2] && p[1] > kasten[1] && p[1] < kasten[3];
        let bruecken = land.0.bruecken().iter().chain(&w.bruecken).flat_map(|b| b.linie.iter().map(|q| [q.0 .0 as f64, q.0 .1 as f64])).filter(|p| drin(*p)).collect();
        Netz { kasten, strassen, nummer, grund, kacheln, offen: BTreeSet::new(), lauf: 0, bruecken, haupt }
    }

    /// what the damage did to the streets since this was asked last: at most so many streets anew
    pub fn belegen(&mut self, land: Land, a: &Auflage, hoechstens: usize) {
        if a.lauf() != self.lauf {
            for t in a.seit(self.lauf) {
                self.offen.extend(self.kacheln.get(&t).into_iter().flatten());
            }
            self.lauf = a.lauf();
        }
        for _ in 0..hoechstens {
            let Some(i) = self.offen.pop_first() else { break };
            let i = i as usize;
            let k = &land.0.wege.kanten[self.nummer[i] as usize];
            self.strassen.verteuern(i, self.grund[i] + belag(a, k));
        }
    }

    /// the way from one place to a gun's place: the line in the lane one drives in, how fast each point may be passed, the streets
    fn weg(&self, land: Land, von: P, st: &Stellung, meiden: &[usize]) -> Option<(Vec<P>, Vec<f32>, Vec<usize>)> {
        let an = self.strassen.naechste(von)?;
        let kette = self.strassen.kette((an.0, an.1), st.strasse, meiden);
        if kette.is_empty() {
            return None;
        }
        let route: Vec<(u32, bool)> = kette.iter().map(|k| (self.nummer[k.0], k.1)).collect();
        let linie: Vec<P> = land.0.wege.linie(&route, 6.0).into_iter().map(|p| [p.0 as f64, p.1 as f64]).collect();
        // (the first street from where it stands on, the last as far as it leaves it.  Its own end, not the same place where the way comes by it again)
        let grenze = |i: usize| self.strassen.strasse(kette[i].0).1 + 30.0;
        let nah = |q: P, l: &mut dyn Iterator<Item = (usize, &P)>, bis: f64| -> usize {
            let (mut best, mut lang, mut alt) = ((f64::MAX, 0), 0.0, None::<P>);
            for (i, p) in l {
                lang += alt.map_or(0.0, |a| weit(a, *p));
                alt = Some(*p);
                if lang > bis {
                    break;
                }
                let d = weit(*p, q);
                if d < best.0 {
                    best = (d, i);
                }
            }
            best.1
        };
        let a = nah(von, &mut linie.iter().enumerate(), grenze(0));
        let b = nah(st.ab, &mut linie.iter().enumerate().rev(), grenze(kette.len() - 1));
        let mut weg: Vec<P> = if a <= b { linie[a..=b].to_vec() } else { linie[b..=a].iter().rev().copied().collect() };
        // (out of the field to the road; a few metres of the road before it and behind it are left out: it takes the corner)
        while weg.len() > 2 && weit(weg[0], von) < 9.0 {
            weg.remove(0);
        }
        let mut tempo: Vec<f32> = weg.iter().map(|p| if self.bruecken.iter().any(|b| (b[0] - p[0]).abs() < 9.0 && (b[1] - p[1]).abs() < 9.0) { TEMPO[1] } else { TEMPO[0] } as f32).collect();
        if weit(weg[0], von) > 14.0 {
            let v = gerade(von, weg[0], 6.0);
            for t in tempo.iter_mut().take(3) {
                *t = TEMPO[2] as f32;
            }
            tempo.splice(0..0, v.iter().map(|_| TEMPO[2] as f32));
            weg.splice(0..0, v);
        }
        // ---- over the field: in from behind, so that it stands with its front to the target
        let hinter = st.hinter();
        for t in tempo.iter_mut().rev().take(3) {
            *t = TEMPO[2] as f32;
        }
        let ab = weg[weg.len() - 1];
        for q in gerade(ab, hinter, 5.0).into_iter().chain(gerade(hinter, st.ort, 5.0)) {
            weg.push(q);
            tempo.push(TEMPO[2] as f32);
        }
        weg.push(st.ort);
        tempo.push(TEMPO[2] as f32);
        Some((weg, tempo, kette.iter().map(|k| k.0).collect()))
    }
}

/// where one watches a battery from: at an end of its row, a little behind it, off the ways its guns come, nothing between him and the next ones -> his
/// place, what he looks at: the row on one side of the picture, the town (`m`) on the other
fn zuschauer(g: &Gelaende, land: Land, r: &Raum, m: P) -> (Vec3, Vec3) {
    let w = gier(r.mitte, m);
    let (s, c) = sincos(w);
    let hier = |quer: f64, hinter: f64| [r.mitte[0] + c * quer + s * hinter, r.mitte[1] - s * quer + c * hinter];
    let neben = |p: P| { let d = [p[0] - r.mitte[0], p[1] - r.mitte[1]]; d[0] * c - d[1] * s };
    let weg = |q: &Stellung, p: P| zur_strecke(p, q.hinter(), q.ort).min(zur_strecke(p, q.raus(), q.hinter()));
    let enden = r.plaetze.iter().map(|q| neben(q.0.ort)).fold([0.0f64; 2], |e, x| [e[0].min(x), e[1].max(x)]);
    // (to its muzzle one looks over the crops, not through a hedge)
    let sieht = |p: P, q: P| gerade(p, q, 8.0).into_iter().all(|x| offen(g, land, x) && niedrig(land, x)) && (0..).map_while(|n| stamm_frei(land, p, q, 1.0, n)).all(|f| f);
    let hoch = |p: P, y: f64| Vec3::new(p[0], g.hoehe(p[0], p[1]) + y, p[1]);
    for streng in [true, false] {
        for k in 0..42u32 {
            let auf = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
            let quer = if auf > 0.0 { enden[1] } else { enden[0] } + auf * (24.0 + 8.0 * f64::from(k / 6));
            let p = hier(quer, [16.0, 28.0, 6.0][(k / 2 % 3) as usize]);
            if !offen(g, land, p) || !niedrig(land, p) || r.plaetze.iter().any(|q| weg(&q.0, p) < 14.0) {
                continue;
            }
            let mut nah: Vec<P> = r.plaetze.iter().map(|q| q.0.ort).collect();
            nah.sort_by(|a, b| weit(*a, p).total_cmp(&weit(*b, p)));
            if streng && !nah.iter().take(2).all(|q| sieht(p, *q)) {
                continue;
            }
            // (its middle between the two: 38 degrees off the town, towards the guns)
            let (sb, cb) = sincos(w + auf * 0.66);
            let y = g.hoehe(p[0], p[1]);
            return (hoch(p, 0.05), Vec3::new(p[0] - sb * 400.0, y + 20.0, p[1] - cb * 400.0));
        }
    }
    // (no such place: behind them, where it is open)
    let orte = || (0..24).map(|k| (26.0 + 6.0 * f64::from(k / 2), if k % 2 == 0 { 0.45 } else { -0.45 })).map(|(d, q)| hier(q * d, d)).filter(|p| offen(g, land, *p) && r.plaetze.iter().all(|q| weit(q.0.ort, *p) > 14.0));
    let von = orte().find(|p| niedrig(land, *p)).or_else(|| orte().next()).unwrap_or(r.mitte);
    (hoch(von, 0.05), hoch(m, 12.0))
}

/// how far a place is from a straight line's piece
fn zur_strecke(p: P, a: P, b: P) -> f64 {
    let (d, l) = ([b[0] - a[0], b[1] - a[1]], weit(a, b).max(1e-6));
    let t = clamp(((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (l * l), 0.0, 1.0);
    weit(p, [a[0] + d[0] * t, a[1] + d[1] * t])
}

/// a straight line's points, its end not with them
fn gerade(a: P, b: P, je: f64) -> Vec<P> {
    let n = (weit(a, b) / je) as usize + 1;
    (0..n).map(|i| { let t = i as f64 / n as f64; [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t] }).collect()
}

impl Raum {
    /// the free place that is taken next: whose way in nobody stands in who is there, then the one that stands in the fewest others' ways
    fn naechster_platz(&self, ausser: Option<Stellung>) -> Option<usize> {
        let im_weg = |ort: P, q: &Stellung| zur_strecke(ort, q.raus(), q.hinter()).min(zur_strecke(ort, q.hinter(), q.ort)) < IM_WEG;
        let zahl = |k: usize| {
            let st = &self.plaetze[k].0;
            let andere = || self.plaetze.iter().enumerate().filter(move |q| q.0 != k).map(|q| q.1);
            let zu = andere().filter(|q| q.1.is_some() && im_weg(q.0.ort, st)).count();
            (zu, andere().filter(|q| q.1.is_none() && im_weg(st.ort, &q.0)).count(), k)
        };
        (0..self.plaetze.len()).filter(|&k| self.plaetze[k].1.is_none() && Some(self.plaetze[k].0) != ausser).min_by_key(|&k| zahl(k))
    }
}

/// a gun that stands so near to another one's way holds it up (m)
const IM_WEG: f64 = 9.0;

/// so far behind its place it turns towards the target
const ANLAUF: f64 = 30.0;

impl Stellung {
    fn hinter(&self) -> P {
        let (s, c) = sincos(self.gier);
        [self.ort[0] + s * ANLAUF, self.ort[1] + c * ANLAUF]
    }

    /// just off the road
    fn raus(&self) -> P {
        let hinter = self.hinter();
        let l = weit(self.ab, hinter);
        [self.ab[0] + (hinter[0] - self.ab[0]) * 4.0 / l, self.ab[1] + (hinter[1] - self.ab[1]) * 4.0 / l]
    }

    /// no trunk stands in piece `n` of its ways: the last bit to its place, then from the road to there; None: they have no such piece
    fn stamm_frei(&self, land: Land, n: usize) -> Option<bool> {
        let hinter = self.hinter();
        let erste = (ANLAUF / STUECK) as usize + 1;
        if n < erste { stamm_frei(land, hinter, self.ort, 3.2, n).or(Some(true)) } else { stamm_frei(land, self.raus(), hinter, 2.6, n - erste) }
    }
}

// ---- where a gun may stand

/// nothing grows there over which one could not look
fn niedrig(land: Land, p: P) -> bool {
    land.0.fluren.feld(p[0] as f32, p[1] as f32).is_none_or(|f| !matches!(f.frucht, Frucht::Mais | Frucht::Sonnenblumen | Frucht::Raps | Frucht::Roggen))
}

/// open dry ground, nothing built, no wood, no poles and fruit trees
fn offen(g: &Gelaende, land: Land, p: P) -> bool {
    let (x, z) = (p[0] as f32, p[1] as f32);
    let l = land.0;
    !matches!(l.fluren.decke(x, z), Decke::Laubwald | Decke::Nadelwald | Decke::Mischwald | Decke::Ort | Decke::Wasser | Decke::Moor | Decke::Fels) && g.wasser(p[0], p[1]) <= 0.0
        && l.dach(x, z) == 0.0
        && l.fluren.feld(x, z).is_none_or(|f| !matches!(f.frucht, Frucht::Wein | Frucht::Hopfen | Frucht::Obstwiese))
}

/// a way straight over the land: dry, not steep, no house in it (its trunks: `stamm_frei`)
fn frei(g: &Gelaende, land: Land, a: P, b: P, halb: f64) -> bool {
    let l = weit(a, b);
    if l < 0.5 {
        return true;
    }
    let h = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
    let n = (l / 3.0) as usize + 1;
    let mut alt: Option<f64> = None;
    for i in 0..=n {
        let t = l * i as f64 / n as f64;
        let m = [a[0] + h[0] * t, a[1] + h[1] * t];
        let y = g.hoehe(m[0], m[1]);
        if alt.is_some_and(|v| (y - v).abs() > 0.30 * l / n as f64) {
            return false;
        }
        alt = Some(y);
        for s in [-halb, halb] {
            let q = [m[0] - h[1] * s, m[1] + h[0] * s];
            if (g.hoehe(q[0], q[1]) - y).abs() > 0.34 * halb || g.wasser(q[0], q[1]) > 0.0 || land.0.dach(q[0] as f32, q[1] as f32) > 0.0 {
                return false;
            }
        }
    }
    true
}

/// so long is a piece of a way whose trunks are asked for at once (m): what grows in a box is worked out anew each time, a whole way's box took
/// some ten milliseconds
const STUECK: f64 = 20.0;

/// no trunk stands in piece `n` of a straight way; None: it has no such piece
fn stamm_frei(land: Land, a: P, b: P, halb: f64, n: usize) -> Option<bool> {
    let l = weit(a, b);
    let von = n as f64 * STUECK;
    if l < 0.5 || von >= l {
        return None;
    }
    let h = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
    let bis = (von + STUECK).min(l);
    let (p, q) = ([a[0] + h[0] * von, a[1] + h[1] * von], [a[0] + h[0] * bis, a[1] + h[1] * bis]);
    let r = (halb + 1.0) as f32;
    let k = [p[0].min(q[0]) as f32 - r, p[1].min(q[1]) as f32 - r, p[0].max(q[0]) as f32 + r, p[1].max(q[1]) as f32 + r];
    Some(land.0.staemme(k).iter().all(|s| {
        let d = [s.x as f64 - a[0], s.z as f64 - a[1]];
        let t = d[0] * h[0] + d[1] * h[1];
        t < -halb || t > l + halb || (d[0] * h[1] - d[1] * h[0]).abs() > halb + 0.8
    }))
}

/// a gun's place at `ort` that looks at `ziel`, but for the trunks on its ways
fn stellung(g: &Gelaende, land: Land, netz: &Netz, ort: P, ziel: P) -> Option<Stellung> {
    let gi = gier(ort, ziel);
    let mut st = Stellung { ort, gier: gi, strasse: (0, 0), ab: ort };
    let hinter = st.hinter();
    let y = g.hoehe(ort[0], ort[1]);
    let (s, c) = sincos(gi);
    for (a, b) in [(0.0, 0.0), (9.0, 0.0), (-9.0, 0.0), (0.0, 9.0), (0.0, -9.0), (6.0, 6.0), (-6.0, 6.0), (6.0, -6.0), (-6.0, -6.0), (0.0, 16.0)] {
        let p = [ort[0] + c * a - s * b, ort[1] - s * a - c * b];
        if !offen(g, land, p) || (g.hoehe(p[0], p[1]) - y).abs() > 1.0 {
            return None;
        }
    }
    if !offen(g, land, hinter) || !frei(g, land, hinter, ort, 3.2) {
        return None;
    }
    // ---- the road it comes from
    let (e, j, d) = netz.strassen.naechste(hinter)?;
    if !(16.0..190.0).contains(&d) {
        return None;
    }
    let k = &land.0.wege.kanten[netz.nummer[e] as usize];
    // (off the main roads: guard rails; not off a bridge; not out of a street)
    if k.ort != KEINER || matches!(k.art, Wegart::Haupt) || !k.hoch.is_empty() || !netz.haupt[e] {
        return None;
    }
    let (p, _) = netz.strassen.strasse(e);
    (st.strasse, st.ab) = ((e, j), p[j]);
    // (not in the junction itself)
    if j == 0 || j + 1 == p.len() {
        return None;
    }
    frei(g, land, st.raus(), hinter, 2.6).then_some(st)
}

impl Suche {
    fn neu(nachschub: bool, um: Option<P>) -> Suche {
        Suche { nachschub, um, wurf: 0, feld: None, pruefen: None, arbeit: 0 }
    }

    /// one step -> the field, once it has places for so many
    fn schritt(&mut self, g: &Gelaende, land: Land, netz: &Netz, a: &Feuerauftrag, zahl: usize, belegt: &[P]) -> Option<Raum> {
        if let Some((mitte, k, mut da)) = self.feld.take() {
            // ---- a field: one of its places after the other, the middle one first
            let w = gier(mitte, a.ziel);
            let (s, c) = sincos(w);
            let quer = ABSTAND * (k as f64 / 2.0 + 0.5).floor_() * if k.is_multiple_of(2) { 1.0 } else { -1.0 };
            // (no straight row)
            let vor = [0.0, 9.0, -6.0, 4.0, 12.0, -3.0, 7.0][k % 7];
            let ort = [mitte[0] + c * quer - s * vor, mitte[1] - s * quer - c * vor];
            self.arbeit += if self.pruefen.is_some() { 40 } else { 15 };
            match self.pruefen.take() {
                Some((st, n)) => match st.stamm_frei(land, n) {
                    Some(true) => {
                        (self.pruefen, self.feld) = (Some((st, n + 1)), Some((mitte, k, da)));
                        return None;
                    }
                    Some(false) => {}
                    None => da.push(st),
                },
                None => {
                    if belegt.iter().all(|b| weit(*b, ort) > ABSTAND - 4.0) && let Some(st) = stellung(g, land, netz, ort, a.ziel) {
                        (self.pruefen, self.feld) = (Some((st, 0)), Some((mitte, k, da)));
                        return None;
                    }
                }
            }
            if k == 0 && da.is_empty() {
                return None;
            }
            if k + 1 < PLAETZE {
                self.feld = Some((mitte, k + 1, da));
                return None;
            }
            // (the longer it looks the less it asks for)
            let soll = zahl.min(PLAETZE - 1).saturating_sub(self.wurf as usize / 450).max(1);
            if da.len() < soll {
                return None;
            }
            return Some(Raum { mitte, nachschub: self.nachschub, plaetze: da.into_iter().map(|s| (s, None)).collect(), bereit: None, feuer: false });
        }
        self.arbeit += 3;
        for _ in 0..3 {
            self.wurf += 1;
            let mut w = Pcg32::derive(0x4665_6C64 ^ u64::from(a.nr) << 32, u64::from(a.wuerfe) << 20 | u64::from(self.wurf));
            let grund = atan2(a.her[1], a.her[0]);
            // (where there is hardly any room: from the sides too)
            let schwer = self.wurf > SCHWER;
            let auf = if schwer { 2.1 } else { 0.75 + 0.6 * (self.wurf as f64 / 300.0).min(1.0) } * (2.0 * w.f64() - 1.0);
            let m = match self.um {
                // (not far from the last one)
                Some(u) if self.wurf < 400 => {
                    let (s, c) = sincos(core::f64::consts::TAU * w.f64());
                    let d = 280.0 + 1100.0 * w.f64();
                    [u[0] + d * c, u[1] + d * s]
                }
                _ => {
                    let (s, c) = sincos(grund + auf);
                    let d = if self.nachschub { 4600.0 + 1300.0 * w.f64() } else { FERNE[0] + (FERNE[1] - FERNE[0]) * w.f64() };
                    [a.ziel[0] + d * c, a.ziel[1] + d * s]
                }
            };
            let d = weit(m, a.ziel);
            let hier = im_land(m[0], m[1], 900.0) && !auf_karte(m[0], m[1]) && if self.nachschub { d < 6300.0 } else { d > a.halb + 1500.0 && d < REICHT[1] - 500.0 };
            // (on its side of the area)
            let seite = (m[0] - a.ziel[0]) * a.her[0] + (m[1] - a.ziel[1]) * a.her[1];
            if hier && seite > if schwer { -0.5 } else { 0.15 } * d && (schwer || niedrig(land, m)) && offen(g, land, m) && !in_der_stadt(land, m) {
                self.feld = Some((m, 0, Vec::new()));
                return None;
            }
        }
        None
    }
}

trait Ganz {
    fn floor_(self) -> f64;
}

impl Ganz for f64 {
    fn floor_(self) -> f64 {
        self as i64 as f64
    }
}

/// no battery stands within a town or close to a village
fn in_der_stadt(land: Land, p: P) -> bool {
    let (x, z) = (p[0] as f32, p[1] as f32);
    land.0.ortskorb.kasten([x - 60.0, z - 60.0, x + 60.0, z + 60.0]).into_iter().any(|n| {
        let o = &land.0.orte[n as usize];
        [(0.0, 0.0), (60.0, 0.0), (-60.0, 0.0), (0.0, 60.0), (0.0, -60.0)].iter().any(|d| o.bebaut(x + d.0, z + d.1)) || matches!(o.art, OrtArt::Platz | OrtArt::Stuetzpunkt) && (o.x - x) * (o.x - x) + (o.z - z) * (o.z - z) < o.radius * o.radius
    })
}

// ---- the whole of it

#[derive(Clone, Debug, Default)]
pub struct Artillerie {
    pub auftraege: Vec<Feuerauftrag>,
    pub dienst: Vec<Dienst>,
    pub bomber: Vec<Bomber>,
    /// planes that fly for an order whenever they are not in the air: which, for which order, where they come from
    flieger: Vec<(usize, u32, P)>,
    netze: Vec<Arc<Netz>>,
    nr: u32,
    uhr: u32,
    /// where the player is: nobody is helped on before his eyes
    pub auge: P,
    /// ... he himself, on his own feet: they stop before him
    pub(crate) figur: Option<P>,
    /// where everybody on the ground is in this tick: who, half his length
    andere: Vec<(usize, P, f64)>,
    pub funk: Vec<Funk>,
    /// how many times a gun could not come to its place (the tests)
    pub vergebens: u32,
}

impl Artillerie {
    pub fn ruht(&self) -> bool {
        self.dienst.is_empty() && self.bomber.is_empty() && self.flieger.is_empty()
    }

    /// this vehicle is on duty (its shells wake nobody's crews)
    pub fn schiesst(&self, wer: usize) -> bool {
        self.dienst.iter().any(|d| d.wer == wer) || self.bomber.iter().any(|b| b.flug.panzer == wer)
    }

    fn netz(&mut self, land: Land, ziel: P) -> usize {
        let drin = |k: &[f64; 4]| ziel[0] - k[0] > NETZ - 1500.0 && k[2] - ziel[0] > NETZ - 1500.0 && ziel[1] - k[1] > NETZ - 1500.0 && k[3] - ziel[1] > NETZ - 1500.0;
        if let Some(i) = self.netze.iter().position(|n| drin(&n.kasten)) {
            return i;
        }
        // (one that no order needs any more goes)
        let auftraege = &self.auftraege;
        self.netze.retain(|n| auftraege.iter().any(|a| a.ziel[0] > n.kasten[0] && a.ziel[0] < n.kasten[2] && a.ziel[1] > n.kasten[1] && a.ziel[1] < n.kasten[3]));
        self.netze.push(Arc::new(Netz::neu(land, ziel, NETZ)));
        self.netze.len() - 1
    }

    /// an order: at an area, so many rounds, from the side `her`; its first field is looked for at once -> its number (None: there is no place for a gun)
    #[allow(clippy::too_many_arguments)]
    pub fn befehlen(&mut self, g: &Gelaende, seite: u8, ziel: P, halb: f64, schuss: u32, zahl: usize, her: P, gerufen: bool) -> Option<u32> {
        let land = g.land?;
        self.nr += 1;
        let l = sqrt(her[0] * her[0] + her[1] * her[1]).max(1e-6);
        let mut a = Feuerauftrag { nr: self.nr, seite, ziel, halb, schuss, gefeuert: 0, her: [her[0] / l, her[1] / l], gerufen, land, raeume: Vec::new(), suche: Some(Suche::neu(false, None)), wuerfe: 0, gesagt: 0 };
        let n = self.netz(land, ziel);
        let netz = self.netze[n].clone();
        if zahl > 0 {
            let belegt = self.belegt();
            let mut s = a.suche.take()?;
            for _ in 0..40_000 {
                if let Some(r) = s.schritt(g, land, &netz, &a, zahl, &belegt) {
                    a.raeume.push(r);
                    break;
                }
            }
            a.wuerfe += 1;
            if a.raeume.is_empty() {
                return None;
            }
        } else {
            a.suche = None;
        }
        self.auftraege.push(a);
        Some(self.nr)
    }

    /// a side's orders as its map shows them
    pub fn lage(&self, seite: u8) -> Vec<Lage> {
        self.auftraege.iter().filter(|a| a.seite == seite).map(|a| {
            let hat = || self.dienst.iter().filter(|d| d.auftrag == a.nr);
            Lage { ziel: a.ziel, halb: a.halb, offen: (a.schuss != DAUER).then_some(a.schuss), gefeuert: a.gefeuert, geschuetze: hat().count(), faehrt: hat().all(|d| matches!(d.tun, Tut::Sucht | Tut::Plant | Tut::Faehrt)), gerufen: a.gerufen }
        }).collect()
    }

    pub fn raum(&self, auftrag: u32) -> Option<&Raum> {
        self.auftraege.iter().find(|a| a.nr == auftrag)?.raeume.last()
    }

    /// the places guns have or will have
    fn belegt(&self) -> Vec<P> {
        self.auftraege.iter().flat_map(|a| &a.raeume).flat_map(|r| &r.plaetze).map(|p| p.0.ort).chain(self.dienst.iter().filter_map(|d| d.stellung.map(|s| s.ort))).collect()
    }

    /// a gun takes an order over; `gleich`: it fires from where it stands
    pub fn dazu(&mut self, wer: usize, auftrag: u32, fest: bool, gleich: Option<P>) {
        self.dienst.retain(|d| d.wer != wer);
        let mut d = Dienst::neu(wer, auftrag, fest);
        if let (Some(o), Some(a)) = (gleich, self.auftraege.iter().find(|a| a.nr == auftrag)) {
            d.stellung = Some(Stellung { ort: o, gier: gier(o, a.ziel), strasse: (usize::MAX, 0), ab: o });
            d.tun = Tut::Richtet;
        }
        self.dienst.push(d);
        self.dienst.sort_by_key(|d| d.wer);
    }

    /// a field's place that is taken by what does not drive
    fn platz_weg(&mut self, auftrag: u32, ort: P) {
        for r in self.auftraege.iter_mut().filter(|a| a.nr == auftrag).flat_map(|a| &mut a.raeume) {
            r.plaetze.retain(|p| p.0.ort != ort);
        }
    }

    /// so many vehicles one behind the other from a way's beginning on (the first one is the farthest along); None: not before the player's eyes, none on a
    /// bridge (it would stand under it)
    fn kolonne(&self, netz: &Netz, weg: &[P], zahl: usize) -> Option<Vec<(P, f64)>> {
        if weg.iter().take_while(|p| weit(**p, weg[0]) < 34.0 * zahl as f64).any(|p| weit(*p, self.auge) < 350.0) {
            return None;
        }
        let mut aus = Vec::new();
        let (mut s, mut naechste) = (0.0, 0.0);
        for w in weg.windows(2) {
            if s >= naechste && aus.len() < zahl {
                aus.push((w[0], gier(w[0], w[1])));
                naechste += 34.0;
            }
            s += weit(w[0], w[1]);
        }
        aus.reverse();
        (aus.len() == zahl && aus.iter().all(|(p, _)| netz.bruecken.iter().all(|b| weit(*b, *p) > 25.0))).then_some(aus)
    }

    /// where so many guns begin their way to an order's first field: on a road behind it, one behind the other, not before the player's eyes -> each its
    /// place and its yaw, the first of them ahead
    pub fn anmarsch(&self, land: Land, auftrag: u32, zahl: usize) -> Vec<(P, f64)> {
        let Some(a) = self.auftraege.iter().find(|a| a.nr == auftrag) else { return Vec::new() };
        let (Some(r), Some(netz)) = (a.raeume.last(), self.netz_von(a.ziel)) else { return Vec::new() };
        let Some(st) = r.plaetze.first().map(|p| p.0) else { return Vec::new() };
        let kolonne = 34.0 * zahl as f64;
        let mut v: Vec<(bool, f64, P)> = Vec::new();
        for i in (0..netz.strassen.zahl()).filter(|&i| netz.haupt[i]) {
            let (p, lang) = netz.strassen.strasse(i);
            let m = p[p.len() / 2];
            let d = weit(m, r.mitte);
            let k = &land.0.wege.kanten[netz.nummer[i] as usize];
            if lang < 60.0 || k.ort != KEINER || !(480.0 + kolonne..3800.0 + kolonne).contains(&d) || weit(m, self.auge) < 500.0 || in_der_stadt(land, m) {
                continue;
            }
            // (from behind the field; where no road is there, from beside it)
            v.push((weit(m, a.ziel) < weit(r.mitte, a.ziel), (d - 750.0 - kolonne).abs(), m));
        }
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        // (a long way round: they come into the picture on its last part)
        let mut umweg: Option<(f64, Vec<P>)> = None;
        for (.., von) in v.into_iter().step_by(2).take(40) {
            let Some((weg, ..)) = netz.weg(land, von, &st, &[]) else { continue };
            let lang: f64 = weg.windows(2).map(|w| weit(w[0], w[1])).sum();
            if lang > 6500.0 + kolonne {
                if umweg.as_ref().is_none_or(|u| lang < u.0) {
                    umweg = Some((lang, weg));
                }
                continue;
            }
            if lang >= kolonne + 300.0 && let Some(k) = self.kolonne(netz, &weg, zahl) {
                return k;
            }
        }
        if let Some((mut lang, weg)) = umweg {
            for k in 0..weg.len() - 1 {
                if (kolonne + 900.0..5000.0 + kolonne).contains(&lang) && k % 8 == 0 && weg[k..].iter().take_while(|p| weit(**p, weg[k]) < kolonne).all(|p| !in_der_stadt(land, *p)) && let Some(k) = self.kolonne(netz, &weg[k..], zahl) {
                    return k;
                }
                lang -= weit(weg[k], weg[k + 1]);
            }
        }
        Vec::new()
    }

    pub fn netz_von(&self, ziel: P) -> Option<&Arc<Netz>> {
        self.netze.iter().find(|n| ziel[0] > n.kasten[0] + 2000.0 && ziel[0] < n.kasten[2] - 2000.0 && ziel[1] > n.kasten[1] + 2000.0 && ziel[1] < n.kasten[3] - 2000.0)
    }

    /// all vehicles stand where they began again: the guns set out anew
    pub fn von_vorn(&mut self) {
        for d in &mut self.dienst {
            let fest = d.fest;
            *d = Dienst::neu(d.wer, d.auftrag, fest);
        }
        for a in &mut self.auftraege {
            for r in &mut a.raeume {
                (r.bereit, r.feuer) = (None, false);
                for p in &mut r.plaetze {
                    p.1 = None;
                }
            }
        }
        self.bomber.clear();
    }

    /// a gun has no duty any more
    fn entlassen(&mut self, wer: usize) {
        self.dienst.retain(|d| d.wer != wer);
        for p in self.auftraege.iter_mut().flat_map(|a| &mut a.raeume).flat_map(|r| &mut r.plaetze).filter(|p| p.1 == Some(wer)) {
            p.1 = None;
        }
    }

    /// once a tick, before anybody moves
    pub(crate) fn tick(&mut self, sim: &Simulation, panzer: &mut [Panzer], g: &Gelaende, schaden: Option<&Auflage>, ich: Option<usize>, geschosse: &[Geschoss]) {
        let Some(land) = g.land else { return };
        self.uhr = self.uhr.wrapping_add(1);
        // ---- who is there no more: lost, or the player sits in it
        let weg: Vec<usize> = self.dienst.iter().filter(|d| panzer.get(d.wer).is_none_or(|p| !geschuetz(p)) || ich == Some(d.wer)).map(|d| d.wer).collect();
        for w in weg {
            self.entlassen(w);
        }
        // ---- orders that are done
        for i in (0..self.auftraege.len()).rev() {
            let a = &self.auftraege[i];
            let nr = a.nr;
            let haben = self.dienst.iter().any(|d| d.auftrag == nr);
            let fliegt = geschosse.iter().any(|q| self.dienst.iter().any(|d| d.wer == q.von && d.auftrag == nr));
            if haben && (a.schuss > 0 || fliegt) || self.flieger.iter().any(|b| b.1 == nr) {
                continue;
            }
            if a.gerufen {
                self.funk.push(Funk::Fertig);
            }
            self.dienst.retain(|d| d.auftrag != nr);
            self.auftraege.remove(i);
        }
        if self.dienst.is_empty() {
            return;
        }
        self.andere.clear();
        self.andere.extend(panzer.iter().enumerate().filter(|(_, p)| p.fracht.is_none() && !p.flug.as_ref().is_some_and(|f| f.luft)).map(|(i, p)| (i, flach(p.lage(sim).pos), p.bau.halb.z)));
        self.andere.extend(self.figur.map(|p| (usize::MAX, p, 1.0)));
        if self.uhr.is_multiple_of(15) && let Some(s) = schaden {
            for n in &mut self.netze {
                if s.lauf() != n.lauf || !n.offen.is_empty() {
                    Arc::make_mut(n).belegen(land, s, 12);
                }
            }
        }
        // ---- the shells of those that take some on
        if self.uhr.is_multiple_of(TAKTE) {
            for d in self.dienst.iter_mut().filter(|d| d.tun == Tut::Laedt) {
                if !panzer[d.wer].munition_nehmen() {
                    d.jetzt(Tut::Sucht);
                }
            }
        }
        // ---- the guns of a field begin together
        for a in &mut self.auftraege {
            for r in a.raeume.iter_mut().filter(|r| !r.feuer && !r.nachschub) {
                let da: Vec<&Dienst> = r.plaetze.iter().filter_map(|p| p.1).filter_map(|w| self.dienst.iter().find(|d| d.wer == w)).collect();
                if da.iter().any(|d| d.tun == Tut::Feuert) {
                    let seit = *r.bereit.get_or_insert(self.uhr);
                    r.feuer = da.iter().all(|d| d.tun == Tut::Feuert) || self.uhr.wrapping_sub(seit) > WARTEN;
                }
            }
        }
        self.sagen();
        // ---- one thing that takes long, the two kinds by turns
        if self.uhr.is_multiple_of(2) || !self.weg_suchen(sim, panzer, land) {
            self.plaetze_suchen(sim, panzer, g, land);
        }
    }

    fn sagen(&mut self) {
        for a in self.auftraege.iter_mut().filter(|a| a.gerufen && a.gesagt < 2) {
            let feuert = a.gefeuert > 0;
            if a.gesagt == 0 {
                a.gesagt = 1;
                if !feuert && self.dienst.iter().any(|d| d.auftrag == a.nr && matches!(d.tun, Tut::Sucht | Tut::Plant | Tut::Faehrt)) {
                    self.funk.push(Funk::Faehrt);
                }
            } else if feuert {
                a.gesagt = 2;
                self.funk.push(Funk::Feuer);
            }
        }
    }

    /// guns without a place get one: a free one in their order's fields, else the search for the next field goes on a step
    fn plaetze_suchen(&mut self, sim: &Simulation, panzer: &[Panzer], g: &Gelaende, land: Land) {
        for i in 0..self.dienst.len() {
            let d = &self.dienst[i];
            if d.tun != Tut::Sucht || d.fest {
                continue;
            }
            let (wer, nr) = (d.wer, d.auftrag);
            let nachschub = panzer[wer].granaten() < 4;
            let Some(ai) = self.auftraege.iter().position(|a| a.nr == nr) else { continue };
            // (it leaves the place it had)
            let hatte = d.stellung;
            let a = &mut self.auftraege[ai];
            // (there is hardly room about that town: the places of a field that fires already will do)
            let lange = a.suche.as_ref().is_some_and(|s| s.wurf > SCHWER);
            let frei = a.raeume.iter_mut().find(|r| r.nachschub == nachschub && (nachschub || !r.feuer || lange)).and_then(|r| r.naechster_platz(hatte).map(|k| &mut r.plaetze[k]));
            if let Some(p) = frei {
                p.1 = Some(wer);
                let st = p.0;
                for q in a.raeume.iter_mut().flat_map(|r| &mut r.plaetze).filter(|q| q.1 == Some(wer) && q.0 != st) {
                    q.1 = None;
                }
                let d = &mut self.dienst[i];
                d.stellung = Some(st);
                d.jetzt(Tut::Plant);
                continue;
            }
            // (fields that are done with)
            if a.suche.is_none() {
                a.raeume.retain(|r| r.nachschub && !nachschub || r.plaetze.iter().any(|p| p.1.is_some()));
            }
            let um = if nachschub { None } else { Some(flach(panzer[wer].lage(sim).pos)).filter(|p| (REICHT[0]..REICHT[1]).contains(&weit(*p, a.ziel))) };
            if a.suche.is_none() {
                a.wuerfe += 1;
            }
            // (as many places as there are guns that want one, some more for those that come after them)
            let zahl = self.dienst.iter().filter(|d| d.auftrag == nr && !d.fest && matches!(d.tun, Tut::Sucht | Tut::Packt)).count().max(3);
            let Some(netz) = self.netz_von(self.auftraege[ai].ziel).cloned() else { continue };
            let belegt = self.belegt();
            let a = &mut self.auftraege[ai];
            let mut s = a.suche.take().filter(|s| s.nachschub == nachschub).unwrap_or_else(|| Suche::neu(nachschub, um));
            let (von, bis) = (flach(panzer[wer].lage(sim).pos), s.arbeit + ARBEIT);
            while s.arbeit < bis {
                let Some(r) = s.schritt(g, land, &netz, a, zahl, &belegt) else { continue };
                // (a field across the river is no next field: the way there is not to be much longer than need be, unless there is no other)
                s.arbeit += ARBEIT;
                let weg = netz.weg(land, von, &r.plaetze[0].0, &[]).map(|w| w.0.windows(2).map(|p| weit(p[0], p[1])).sum::<f64>());
                if weg.is_some_and(|l| l < UMWEG[0] + UMWEG[1] * f64::from(s.wurf)) || s.wurf > 2 * SCHWER {
                    a.raeume.push(r);
                    return;
                }
            }
            a.suche = Some(s);
            return;
        }
    }

    /// a gun that has a place gets its way there -> one did
    fn weg_suchen(&mut self, sim: &Simulation, panzer: &[Panzer], land: Land) -> bool {
        let Some(i) = self.dienst.iter().position(|d| d.tun == Tut::Plant && d.seit > 20 * (d.wer as u32 % 8)) else { return false };
        let (nr, wer) = (self.dienst[i].auftrag, self.dienst[i].wer);
        let Some(netz) = self.auftraege.iter().find(|a| a.nr == nr).and_then(|a| self.netz_von(a.ziel)).cloned() else { return false };
        let von = flach(panzer[wer].lage(sim).pos);
        let d = &mut self.dienst[i];
        let weg = d.stellung.and_then(|s| netz.weg(land, von, &s, &d.meiden));
        match weg {
            Some((weg, tempo, strassen)) => {
                (d.weg, d.tempo, d.strassen, d.am, d.wieder) = (weg, tempo, strassen, 0, (0, von));
                d.jetzt(Tut::Faehrt);
            }
            None => {
                self.vergebens += 1;
                d.meiden.clear();
                // (that place is not to be reached: it is nobody's)
                let ort = d.stellung.map(|s| s.ort);
                d.jetzt(Tut::Sucht);
                for r in self.auftraege.iter_mut().flat_map(|a| &mut a.raeume) {
                    r.plaetze.retain(|p| Some(p.0.ort) != ort);
                }
            }
        }
        true
    }

    /// what the crew of gun `wer` does in this tick (None: it has no order)
    pub(crate) fn auftrag(&mut self, sim: &Simulation, p: &Panzer, wer: usize, g: &Gelaende) -> Option<Auftrag> {
        let i = self.dienst.iter().position(|d| d.wer == wer)?;
        let mut d = core::mem::replace(&mut self.dienst[i], Dienst::neu(wer, 0, false));
        let a = self.handeln(sim, p, &mut d, g);
        self.dienst[i] = d;
        Some(a)
    }

    fn handeln(&mut self, sim: &Simulation, p: &Panzer, d: &mut Dienst, g: &Gelaende) -> Auftrag {
        d.seit += 1;
        let halt = Auftrag { bremse: true, ..Auftrag::default() };
        let Some(ai) = self.auftraege.iter().position(|a| a.nr == d.auftrag) else { return halt };
        match d.tun {
            Tut::Sucht | Tut::Plant | Tut::Laedt => halt,
            Tut::Faehrt => {
                let (a, da) = d.fahren(sim, p, &self.andere, self.auge);
                if da {
                    d.angekommen += 1;
                    d.meiden.clear();
                    let laedt = self.auftraege[ai].raeume.iter().any(|r| r.nachschub && r.plaetze.iter().any(|q| q.1 == Some(d.wer)));
                    d.jetzt(if laedt { Tut::Laedt } else { Tut::Richtet });
                }
                a
            }
            Tut::Packt => {
                if d.seit > 4 * TAKTE {
                    d.jetzt(Tut::Sucht);
                }
                // (the gun down as for driving)
                Auftrag { richten: Some([0.0, 0.10]), ..halt }
            }
            Tut::Richtet | Tut::Feuert => {
                let a = &mut self.auftraege[ai];
                let l = p.lage(sim);
                let hier = flach(l.pos);
                if d.tun == Tut::Richtet && d.seit == 1 {
                    // (so many from here: what is left shared out)
                    let mut w = Pcg32::derive(0x5361_6C76 ^ u64::from(a.nr) << 32, u64::from(a.gefeuert) << 8 | d.wer as u64);
                    d.salve = 14 + (w.f64() * 7.0) as u32;
                    d.salven = d.salven.wrapping_add(1);
                    d.schuss = None;
                }
                if a.schuss == 0 {
                    return Auftrag { richten: Some([0.0, 0.10]), ..halt };
                }
                if p.granaten() == 0 || d.salve == 0 {
                    if d.fest {
                        // (its lorry brings it more: after a rest it goes on)
                        if d.seit > 40 * TAKTE {
                            d.jetzt(Tut::Richtet);
                        }
                        return halt;
                    }
                    d.stellung = d.stellung.filter(|s| s.strasse.0 != usize::MAX);
                    d.jetzt(Tut::Packt);
                    return halt;
                }
                let ziel = *d.schuss.get_or_insert_with(|| { let p = a.naechster(hier, d.wer); Vec3::new(p[0], g.hoehe(p[0], p[1]), p[1]) });
                let (q, _, _) = p.bogen(&l, ziel);
                let schwenk = p.bau.w.schwenk;
                let mut tun = Auftrag { bogen: Some(ziel), ..halt };
                if !d.fest && schwenk < core::f64::consts::PI && q[0].abs() > schwenk - 0.03 {
                    // (its gun does not reach round there: the hull turns, on its wheels in a small circle)
                    tun = Auftrag { vor: 0.16, seite: -clamp(2.0 * q[0], -1.0, 1.0), ..Auftrag::default() };
                    if d.seit > 25 * TAKTE {
                        d.stellung = d.stellung.filter(|s| s.strasse.0 != usize::MAX);
                        d.jetzt(Tut::Packt);
                    }
                    return tun;
                }
                let liegt = wrap(q[0] - p.turm).abs() < 0.006 && (q[1] - p.rohr).abs() < 0.006 && p.geladen() >= 1.0;
                if d.tun == Tut::Richtet {
                    if liegt {
                        d.jetzt(Tut::Feuert);
                    } else if d.seit > 60 * TAKTE && !d.fest {
                        // (it cannot lay here: another place)
                        d.jetzt(Tut::Packt);
                    }
                    return tun;
                }
                let los = a.raeume.iter().find(|r| r.plaetze.iter().any(|q| q.1 == Some(d.wer))).is_none_or(|r| r.feuer);
                if liegt && los && p.steht_fest() && p.tempo(sim).abs() < 0.2 {
                    tun.feuer = true;
                    d.salve -= 1;
                    d.schuss = None;
                    a.gefeuert += 1;
                    if a.schuss != DAUER {
                        a.schuss -= 1;
                    }
                }
                tun
            }
        }
    }
}


impl Feuerauftrag {
    /// a place within the area that is fired at: of some throws the one with the most built about it
    fn herd(&self, n: u32) -> P {
        let mut w = Pcg32::derive(0x4865_7264 ^ u64::from(self.nr) << 32, u64::from(n));
        let mut best = (0, self.ziel);
        for _ in 0..6 {
            let (s, c) = sincos(core::f64::consts::TAU * w.f64());
            let d = 0.85 * self.halb * sqrt(w.f64());
            let p = [self.ziel[0] + d * c, self.ziel[1] + d * s];
            let (x, z) = (p[0] as f32, p[1] as f32);
            let zahl: usize = self.land.0.ortskorb.an(x, z).iter().map(|&n| self.land.0.orte[n as usize].haeuser_bei(x, z).len()).sum();
            if zahl.min(8) > best.0 {
                best = (zahl.min(8), p);
            }
        }
        best.1
    }

    /// the places its next rounds are meant for: until the guns go on to others
    pub fn zielstellen(&self) -> [P; 3] {
        let teil = self.gefeuert / WEITER;
        let (zahl, alt) = (if self.halb < 200.0 { 3 } else { HERDE }, teil.is_multiple_of(2));
        [0, 1, 2].map(|k| { let n = teil / 2 * 3 + k; self.herd(if alt { n % zahl } else { zahl + n }) })
    }

    /// where the next round of a gun goes: about one of the places, wider the farther it flies
    fn naechster(&self, von: P, wer: usize) -> P {
        let mut w = Pcg32::derive(0x4572_7374 ^ u64::from(self.nr) << 32, u64::from(self.gefeuert) << 8 | wer as u64);
        // (now and then all of them go on to other places: three at a time)
        // (every other time the ones that matter most, else new ones: in weeks all of the area gets its share)
        let teil = self.gefeuert / WEITER;
        let n = teil / 2 * 3 + (w.f64() * 3.0) as u32;
        let (zahl, alt) = (if self.halb < 200.0 { 3 } else { HERDE }, teil.is_multiple_of(2));
        let h = self.herd(if alt { n % zahl } else { zahl + n });
        let streut = (0.016 * weit(von, self.ziel) + 0.06 * self.halb) * if alt { 1.5 } else { 1.0 };
        for _ in 0..6 {
            // (two throws each: most near the place)
            let o = [0, 1].map(|_| (w.f64() + w.f64() + w.f64() - 1.5) * streut);
            let p = [h[0] + o[0], h[1] + o[1]];
            if weit(p, self.ziel) < self.halb {
                return p;
            }
        }
        h
    }
}

// ---- driving

impl Dienst {
    /// along its way: into bends as fast as they let it, on the brake for whoever stands before it, back where it is stuck -> what the crew does,
    /// whether it is there
    fn fahren(&mut self, sim: &Simulation, p: &Panzer, andere: &[(usize, P, f64)], auge: P) -> (Auftrag, bool) {
        let mut a = Auftrag { richten: Some([0.0, 0.08]), ..Auftrag::default() };
        let l = p.lage(sim);
        let hier = flach(l.pos);
        let v = p.tempo(sim);
        let n = self.weg.len();
        if n == 0 {
            a.bremse = true;
            return (a, true);
        }
        let rest = weit(hier, self.weg[n - 1]);
        let vorn = l.rot.rotate(Vec3::Z);
        let schaut = atan2(-vorn.x, -vorn.z);
        // ---- there: at its place, or just past it
        if self.am + 2 >= n && (rest < 1.2 || rest < 7.0 && (self.weg[n - 1][0] - hier[0]) * vorn.x + (self.weg[n - 1][1] - hier[1]) * vorn.z < 0.0) {
            a.bremse = true;
            return (a, v.abs() < 0.3);
        }
        // ---- the point that lies a little ahead of it (near a bridge or off the road not so far)
        let eng = self.tempo[self.am.min(n - 1)] < TEMPO[0] as f32;
        let vor = if eng { 5.5 + 0.40 * v.abs() } else { 9.0 + 0.55 * v.abs() };
        while self.am + 1 < n && weit(self.weg[self.am], hier) < vor {
            self.am += 1;
        }
        // (a point beside it that its wheels do not turn round to: on to the next one that lies ahead, else it would circle about it)
        while self.am + 1 < n {
            let p = self.weg[self.am];
            let quer = wrap(gier(hier, p) - schaut).abs();
            if weit(p, hier) > 15.0 || quer < 1.1 {
                break;
            }
            self.am += 1;
        }
        let ziel = self.weg[self.am];
        // ---- how fast: what the next points allow, their bends, its place at the end
        let reise = 0.75 * p.bau.w.vor;
        let mut bis = (self.tempo[self.am] as f64).min(reise);
        let mut lang = weit(hier, ziel);
        for j in self.am..n {
            if lang > 100.0 {
                break;
            }
            let bremst = |v2: f64| sqrt(v2 + 2.0 * 1.6 * (lang - 7.0).max(0.0));
            let t = self.tempo[j] as f64;
            bis = bis.min(bremst(t * t));
            if j + 2 < n {
                let (l0, l1) = (weit(self.weg[j], self.weg[j + 1]), weit(self.weg[j + 1], self.weg[j + 2]));
                let k = wrap(gier(self.weg[j + 1], self.weg[j + 2]) - gier(self.weg[j], self.weg[j + 1])).abs();
                let radius = 0.5 * (l0 + l1).max(6.0) / k.max(1e-3);
                bis = bis.min(bremst((2.4 * radius).max(9.0)));
                lang += l0;
            }
        }
        if self.am + 3 >= n {
            bis = bis.min(sqrt(2.0 * 0.9 * (rest - 0.6).max(0.05)).max(0.8));
        }
        // ---- the wheel
        let mut ab = wrap(gier(hier, ziel) - schaut);
        self.merkt = if ab.abs() > 0.6 { 0.0 } else { clamp(self.merkt + 1.6 * ab * DT, -0.4, 0.4) };
        ab += self.merkt;
        if ab.abs() > 0.5 {
            bis = bis.min(4.0);
        }
        // ---- whoever is in the way: behind him; two who wait for each other: the one with the higher number goes back a little
        let (mut halt, mut mensch, mut hinten) = (false, false, false);
        let (hx, hz) = (p.bau.halb.x + 0.7, p.bau.halb.z);
        for &(w, o, halb) in andere {
            if w == self.wer {
                continue;
            }
            let (x, z) = (o[0] - hier[0], o[1] - hier[1]);
            if x.abs() > 60.0 || z.abs() > 60.0 {
                continue;
            }
            let voraus = x * vorn.x + z * vorn.z;
            let quer = (x * vorn.z - z * vorn.x).abs();
            if w == usize::MAX {
                // (a man on foot: it goes round him in time, stops before him, does not back into him)
                let an = voraus - hz;
                if (-2.0..28.0).contains(&an) && quer < hx + 3.0 {
                    let um = atan2(hx + 3.4 - quer, an.max(4.0));
                    ab = if x * vorn.z - z * vorn.x > 0.0 { ab.min(-um) } else { ab.max(um) };
                    bis = bis.min(3.0);
                }
                mensch = an > -1.0 && an < 3.0 + 0.5 * v.max(0.0) + v * v / 4.0 && quer < hx + 0.6;
                hinten = voraus < 0.0 && -voraus < hz + 6.0 && quer < hx + 1.0;
                continue;
            }
            if voraus > 0.0 && quer < hx + 1.8 && voraus < hz + halb + 4.0 + 0.5 * v.max(0.0) + v * v / 4.0 {
                halt = true;
            }
        }
        if self.zurueck > 0 {
            self.zurueck -= 1;
            if hinten {
                a.bremse = true;
                return (a, false);
            }
            a.vor = -1.0;
            a.seite = self.dreht;
            return (a, false);
        }
        if mensch {
            // (after a while back a little, and round him)
            self.wartet += 1;
            a.bremse = true;
            if self.wartet > 4 * TAKTE {
                (self.wartet, self.zurueck, self.dreht) = (0, 120, if self.dreht > 0.0 { -0.6 } else { 0.6 });
            }
            return (a, false);
        }
        if halt {
            self.wartet += 1;
            a.bremse = true;
            if self.wartet > (9 + 5 * (self.wer as u32 % 5)) * TAKTE {
                // (it stands there for good, or waits as well)
                (self.wartet, self.zurueck, self.dreht) = (0, 110, if self.wer.is_multiple_of(2) { 0.6 } else { -0.6 });
                self.haengt(hier, auge, andere);
            }
            return (a, false);
        }
        self.wartet = self.wartet.saturating_sub(2);
        a.vor = if v < bis { 1.0 } else if v > bis + 2.0 { -0.6 } else { 0.0 };
        a.bremse = v > bis + 5.0;
        a.seite = clamp(-2.6 * ab, -1.0, 1.0);
        // ---- stuck
        if v.abs() < 0.3 && a.vor > 0.0 {
            self.fest_seit += 1;
            if self.fest_seit > 3 * TAKTE {
                self.fest_seit = 0;
                self.klemmte += 1;
                let gleich = weit(self.wieder.1, hier) < 15.0;
                self.wieder = (if gleich { self.wieder.0 + 1 } else { 0 }, hier);
                (self.zurueck, self.dreht) = (150, if eng && self.wieder.0 < 2 { 0.0 } else if self.wieder.0.is_multiple_of(2) { 0.7 } else { -0.7 });
                if self.wieder.0 >= 3 {
                    self.haengt(hier, auge, andere);
                }
            }
        } else {
            self.fest_seit = 0;
        }
        (a, false)
    }

    /// it does not get on there: another way round, and if that was tried already, on past what holds it where the player cannot see it
    fn haengt(&mut self, hier: P, auge: P, andere: &[(usize, P, f64)]) {
        // (the street it is in just now: the one whose turn it is by its way)
        let teil = self.am as f64 / self.weg.len().max(1) as f64;
        if let Some(&s) = self.strassen.get((teil * self.strassen.len() as f64) as usize) && self.meiden.len() < 12 && !self.meiden.contains(&s) && self.strassen.len() > 2 {
            self.meiden.push(s);
            self.jetzt(Tut::Plant);
            return;
        }
        let frei = |q: P| andere.iter().all(|o| o.0 == self.wer || weit(o.1, q) > 14.0);
        let weiter = (self.am + 2..(self.am + 14).min(self.weg.len())).find(|&k| weit(self.weg[k], hier) > 14.0 && frei(self.weg[k]));
        if let Some(k) = weiter.filter(|_| weit(hier, auge) > 350.0) {
            self.springt = Some(k);
        }
    }
}

// ---- from the air

/// a bomb that falls as it is let go
const BOMBE: Waffe = Waffe { name: "Bombe 227 kg", flug: Flug::Geschoss, reichweite: 0.0, naehe: 0.0, ..LENKBOMBE };
/// bombs a plane has for one flight over the area; ticks from one to the next; how far beyond the area it turns (m), how high it flies over it
const BOMBEN: u32 = 4;
const TAKT_BOMBE: u32 = 14;
const HINAUS: f64 = 5200.0;
const FLUGHOEHE: f64 = 750.0;

/// a plane that flies over an order's area by turns, each time over another place in it; beyond it takes new bombs aboard (as if from its airfield)
#[derive(Clone, Debug)]
pub struct Bomber {
    pub flug: crate::werfer::Zielflug,
    pub auftrag: u32,
    hoehe: f64,
    da: u32,
    pause: u32,
    pub ueberfluege: u32,
    pub gefallen: u32,
}

impl Bomber {
    /// the next line over the area: from where it is on over one of its places
    fn linie(&mut self, a: &Feuerauftrag, von: P) {
        let h = a.herd(self.ueberfluege * 3 + 1);
        let l = weit(von, h).max(1.0);
        let hin = [(h[0] - von[0]) / l, (h[1] - von[1]) / l];
        let b = [h[0] + hin[0] * HINAUS, h[1] + hin[1] * HINAUS];
        let rand = |v: f64, lo: f32, hi: f32| clamp(v, lo as f64 + 3500.0, hi as f64 - 3500.0);
        let b = [rand(b[0], landstrich::X0, landstrich::X1), rand(b[1], landstrich::Z0, landstrich::Z1)];
        (self.flug.a, self.flug.b, self.flug.nach_b) = (Vec3::new(von[0], self.hoehe, von[1]), Vec3::new(b[0], self.hoehe, b[1]), true);
        (self.da, self.pause) = (BOMBEN, 0);
        self.ueberfluege += 1;
    }
}

impl Artillerie {
    pub fn bomber_dazu(&mut self, wer: usize, auftrag: u32, von: Vec3, tempo: f64) {
        let Some(a) = self.auftraege.iter().find(|a| a.nr == auftrag) else { return };
        let mut b = Bomber { flug: crate::werfer::Zielflug { panzer: wer, a: von, b: von, nach_b: true, tempo, fackeln: true }, auftrag, hoehe: von.y, da: 0, pause: 0, ueberfluege: 0, gefallen: 0 };
        b.linie(a, flach(von));
        self.bomber.push(b);
    }

    /// what a bomber's pilot does; the bomb that falls just now
    pub(crate) fn pilot(&mut self, sim: &Simulation, p: &mut Panzer, wer: usize, geschosse: &[Geschoss], g: &Gelaende) -> Option<(Auftrag, Option<(Vec3, Vec3)>)> {
        let k = self.bomber.iter().position(|b| b.flug.panzer == wer)?;
        let b = &mut self.bomber[k];
        let Some(a) = self.auftraege.iter_mut().find(|a| a.nr == b.auftrag) else { self.bomber.remove(k); return None };
        let l = p.lage(sim);
        let v = sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
        let tun = b.flug.auftrag(p, sim, geschosse);
        if !b.flug.nach_b {
            b.linie(a, flach(l.pos));
        }
        b.pause = b.pause.saturating_sub(1);
        // ---- where a bomb let go now would fall
        let hoch = l.pos.y - g.hoehe(a.ziel[0], a.ziel[1]);
        let mut faellt = None;
        if b.da > 0 && b.pause == 0 && hoch > 150.0 {
            let t = (v.y + sqrt((v.y * v.y + 2.0 * 9.81 * hoch).max(0.0))) / 9.81;
            let ort = [l.pos.x + v.x * t, l.pos.z + v.z * t];
            let h = a.herd((b.ueberfluege - 1) * 3 + 1);
            let tempo = sqrt(v.x * v.x + v.z * v.z).max(1.0);
            // (so that the middle one of them meets the place)
            let voraus = ((h[0] - ort[0]) * v.x + (h[1] - ort[1]) * v.z) / tempo;
            if voraus < 0.5 * BOMBEN as f64 * TAKT_BOMBE as f64 * DT * tempo && weit(ort, a.ziel) < a.halb {
                b.da -= 1;
                b.pause = TAKT_BOMBE;
                b.gefallen += 1;
                a.gefeuert += 1;
                let mut w = Pcg32::derive(0x426F_6D62 ^ u64::from(a.nr) << 32, u64::from(b.ueberfluege) << 8 | u64::from(b.da));
                let streut = Vec3::new(w.f64() - 0.5, 0.0, w.f64() - 0.5) * 3.0;
                faellt = Some((l.pos - l.rot.rotate(Vec3::Y) * 1.6, v + streut));
            }
        }
        Some((tun, faellt))
    }
}

impl Gefecht {
    /// the crew of vehicle `i` has an order to fire (None: it has none)
    pub(crate) fn feuer_auftrag(&mut self, sim: &mut Simulation, i: usize) -> Option<Auftrag> {
        if self.feuer.ruht() || !self.feuer.schiesst(i) {
            return None;
        }
        let g = self.wasser.clone()?;
        if self.panzer[i].flug.is_some() {
            let (a, bombe) = self.feuer.pilot(sim, &mut self.panzer[i], i, &self.geschosse, &g)?;
            if let Some((ort, v)) = bombe {
                self.fallen_lassen(BOMBE, i, ort, v);
            }
            return Some(a);
        }
        let a = self.feuer.auftrag(sim, &self.panzer[i], i, &g);
        self.panzer[i].ruht = false;
        // (past what holds it, where nobody sees that)
        if let Some(d) = self.feuer.dienst.iter_mut().find(|d| d.wer == i) && let Some(k) = d.springt.take() && k + 1 < d.weg.len() {
            let (o, w) = (d.weg[k], gier(d.weg[k], d.weg[k + 1]));
            (d.am, d.geholfen, d.zurueck, d.fest_seit, d.wieder.0) = (k, d.geholfen + 1, 0, 0, 0);
            let p = &self.panzer[i];
            let iso = crate::panzer::lage_von(Vec3::new(o[0], g.hoehe(o[0], o[1]) + 0.12, o[1]), w);
            sim.set_iso(p.koerper, physics::Iso::new(iso.transform_point(p.bau.mitte), iso.rot));
            sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
        }
        a
    }

    /// once a tick before that
    pub(crate) fn feuer_tick(&mut self, sim: &Simulation, ich: Option<usize>) {
        if self.feuer.auftraege.is_empty() {
            return;
        }
        let Some(g) = self.wasser.clone() else { return };
        self.feuer.tick(sim, &mut self.panzer, &g, self.truemmer.as_ref().map(|t| &t.auflage), ich, &self.geschosse);
    }

    /// planes that are to fly and do not: into the air some way off, one after the other
    pub(crate) fn flieger_starten(&mut self, sim: &mut Simulation, ich: Option<usize>) {
        if self.feuer.flieger.is_empty() {
            return;
        }
        let Some(g) = self.wasser.clone() else { return };
        let panzer = &self.panzer;
        self.feuer.flieger.retain(|f| panzer.get(f.0).is_some_and(|p| !p.zerstoert() && p.jet().is_some()) && ich != Some(f.0));
        let da = &self.feuer.flieger;
        self.feuer.bomber.retain(|b| da.iter().any(|f| f.0 == b.flug.panzer));
        for n in 0..self.feuer.flieger.len() {
            let (i, nr, von) = self.feuer.flieger[n];
            if self.feuer.uhr < (20 + 45 * n as u32) * TAKTE || self.feuer.bomber.iter().any(|b| b.flug.panzer == i) {
                continue;
            }
            let Some(a) = self.feuer.auftraege.iter().find(|a| a.nr == nr) else { continue };
            // (over the highest ground of its way)
            let hoechste = (0..=24).map(|k| { let t = k as f64 / 12.0; g.hoehe(von[0] + (a.ziel[0] - von[0]) * t, von[1] + (a.ziel[1] - von[1]) * t) }).fold(f64::MIN, f64::max);
            let y = (g.hoehe(a.ziel[0], a.ziel[1]) + FLUGHOEHE).max(hoechste + 350.0);
            let (ort, tempo) = (Vec3::new(von[0], y, von[1]), 190.0);
            let d = Vec3::new(a.ziel[0] - von[0], 0.0, a.ziel[1] - von[1]).normalize_or_zero();
            let p = &mut self.panzer[i];
            let l = crate::panzer::lage_von(ort, atan2(-d.x, -d.z));
            sim.set_iso(p.koerper, physics::Iso::new(l.transform_point(p.bau.mitte), l.rot));
            sim.set_velocity(p.koerper, d * tempo, Vec3::ZERO);
            sim.set_gravity_scale(p.koerper, 1.0);
            (p.ruhig, p.ruht) = (0, false);
            if let Some(f) = p.flug.as_mut() {
                f.in_der_luft();
                f.hoehe = Some(y);
                if let Some(j) = f.jet.as_mut() {
                    (j.hebel, j.gas, j.fahrwerk, j.unten, j.boden, j.ziel, j.oben) = (0.7, [0.7; 2], 0.0, false, false, d, Vec3::Y);
                }
            }
            self.feuer.bomber_dazu(i, nr, ort, tempo);
        }
    }
}

// ---- the game's side of it

/// what the player asks for on the map: half the area's width (m), the rounds, how many guns
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menge {
    Wenig,
    Viel,
}

impl Menge {
    pub fn masse(self) -> (f64, u32, usize) {
        match self {
            Menge::Wenig => (120.0, 12, 2),
            Menge::Viel => (280.0, 72, 6),
        }
    }
}

/// so far from the area's edge the player has to be (m)
pub const SICHER: f64 = 250.0;

impl Spiel {
    /// the player wants fire at a place: the free guns of his side take it over.  Those that reach it from where they stand fire at once, the others drive
    /// forward out of the next hinterland -> how many guns, or why not
    pub fn feuer_anfordern(&mut self, ziel: P, menge: Menge) -> Result<usize, &'static str> {
        let (halb, schuss, zahl) = menge.masse();
        let boden = self.karte.as_ref().map(|k| k.gelaende.clone()).filter(|g| g.land.is_some()).ok_or("Feuer anfordern geht nur im Landstrich.")?;
        let Some(land) = boden.land else { return Err("Feuer anfordern geht nur im Landstrich.") };
        if !im_land(ziel[0], ziel[1], 1500.0) || auf_karte(ziel[0], ziel[1]) || auf_karte(ziel[0] + halb, ziel[1] + halb) || auf_karte(ziel[0] - halb, ziel[1] - halb) {
            return Err("Dorthin wird nicht geschossen: Übungsplatz oder Rand des Landstrichs.");
        }
        let auge = flach(self.fokus());
        if weit(auge, ziel) < halb + SICHER {
            return Err("Zu nah an Ihnen: Wählen Sie ein Ziel, das weiter weg liegt.");
        }
        let ich = (self.modus == Modus::ImPanzer).then(|| self.gefecht.as_ref().map(|g| g.mein)).flatten();
        let her = self.her(ziel);
        let g = self.gefecht.as_mut().ok_or("Ihre Seite hat hier keine Geschütze.")?;
        let seite = g.seite;
        g.feuer.auge = auge;
        let frei: Vec<usize> = (0..g.panzer.len()).filter(|&i| geschuetz(&g.panzer[i]) && g.panzer[i].seite == seite && Some(i) != ich && !g.feuer.dienst.iter().any(|d| d.wer == i) && g.panzer[i].fracht.is_none() && g.panzer[i].zug.as_ref().is_none_or(|z| z.an.is_none())).collect();
        if frei.is_empty() {
            return Err(if g.feuer.dienst.is_empty() { "Ihre Seite hat hier keine Geschütze." } else { "Alle Geschütze haben schon einen Auftrag." });
        }
        // ---- those that need not drive
        let mut da: Vec<(f64, usize)> = frei.iter().copied().filter_map(|i| {
            let p = &g.panzer[i];
            let l = p.lage(&self.sim);
            let d = weit(flach(l.pos), ziel);
            let v = l.rot.rotate(Vec3::Z);
            let quer = wrap(gier(flach(l.pos), ziel) - atan2(-v.x, -v.z)).abs();
            let dreht = p.bau.w.schwenk >= core::f64::consts::PI || p.bau.w.wenden > 0.0 && steht_fest(p) || quer < p.bau.w.schwenk - 0.05;
            // (a mortar does not reach so far)
            let bis = if p.bau.w.rohr[0] > 0.6 { 2500.0 } else { REICHT[1] };
            ((REICHT[0].max(halb + 300.0)..bis).contains(&d) && dreht && p.granaten() > 3).then_some((d, i))
        }).collect();
        da.sort_by(|a, b| a.0.total_cmp(&b.0));
        da.truncate(zahl);
        let mut fahren: Vec<usize> = frei.iter().copied().filter(|i| !steht_fest(&g.panzer[*i]) && !da.iter().any(|d| d.1 == *i)).collect();
        // (those last that would vanish beside him)
        fahren.sort_by_key(|i| weit(flach(g.panzer[*i].lage(&self.sim).pos), auge) < 200.0);
        fahren.truncate(zahl - da.len());
        // (some are there already: the others stay where they are)
        let fahren = if da.len() * 2 >= zahl { Vec::new() } else { fahren };
        if da.is_empty() && fahren.is_empty() {
            return Err("Kein Geschütz Ihrer Seite reicht bis dorthin.");
        }
        let nr = g.feuer.befehlen(&boden, seite, ziel, halb, schuss, fahren.len(), her, true);
        // (those that would have to drive find no field: the others do it alone)
        let (nr, fahren) = match nr {
            Some(n) => (n, fahren),
            None if !da.is_empty() => (g.feuer.befehlen(&boden, seite, ziel, halb, schuss, 0, her, true).ok_or("Dort ist kein Platz für Geschütze.")?, Vec::new()),
            None => return Err("In Reichweite dieses Ziels ist kein Platz für Geschütze."),
        };
        for (_, i) in &da {
            let p = &g.panzer[*i];
            let ort = flach(p.lage(&self.sim).pos);
            g.feuer.dazu(*i, nr, steht_fest(p), Some(ort));
        }
        let zahl = da.len() + self.vorfahren(land, nr, &fahren);
        if zahl == 0 {
            return Err("In Reichweite dieses Ziels ist kein Platz für Geschütze.");
        }
        Ok(zahl)
    }

    /// guns of an order set out: on a road behind its field -> how many
    pub fn vorfahren(&mut self, land: Land, auftrag: u32, wer: &[usize]) -> usize {
        let Some(g) = self.gefecht.as_ref() else { return 0 };
        let mut orte = Vec::new();
        for n in (1..=wer.len()).rev() {
            orte = g.feuer.anmarsch(land, auftrag, n);
            if !orte.is_empty() {
                break;
            }
        }
        for (&i, &(o, w)) in wer.iter().zip(&orte) {
            let y = crate::land_boden::fest(land, o[0], o[1]) + 0.08;
            self.versetzen(i, Vec3::new(o[0], y, o[1]), w);
            if let Some(g) = self.gefecht.as_mut() {
                g.panzer[i].ruht = false;
                g.panzer[i].ruhig = 0;
                g.feuer.dazu(i, auftrag, false, None);
            }
        }
        orte.len()
    }

    /// the way from a place to where the player's side is at home there: its nearest barracks that is not close by
    fn her(&self, ziel: P) -> P {
        let seite = self.gefecht.as_ref().map_or(0, |g| g.seite);
        let grund = if seite == 0 { [-1.0, 0.0] } else { [1.0, 0.0] };
        let k = self.karte.as_ref().and_then(|k| k.kasernen.as_ref());
        k.and_then(|k| k.liste.iter().filter(|q| q.seite == Some(seite)).map(|q| (weit([q.fahne.x, q.fahne.z], ziel), [q.fahne.x - ziel[0], q.fahne.z - ziel[1]])).filter(|q| q.0 > 2500.0).min_by(|a, b| a.0.total_cmp(&b.0))).map_or(grund, |q| q.1)
    }

    /// a battle for a town: guns of both sides stand before it and fire at the other one's half, on and on; planes come now and then.  `hat`: the models
    /// there are; `platz`: where one begins (looked for with `werk`'s hands), `sonne`: which way the sun stands -> where one watches from, what he looks at.  The vehicles come last: the
    /// numbers of the others stay
    pub fn stadtgefecht(&mut self, ort: usize, platz: Startplatz, sonne: P, werk: &landstrich::Werk, hat: &dyn Fn(Art) -> bool) -> Result<(Vec3, Vec3), &'static str> {
        let boden = self.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Land")?;
        let land = boden.land.ok_or("kein Land")?;
        let o = land.0.orte.get(ort).ok_or("keine Stadt")?;
        let m = [o.x as f64, o.z as f64];
        let haelften = haelften(land, ort).ok_or("keine Stadt")?;
        // (the guns come first: the others' numbers may be wanted by who stands there)
        let mut raeume = [0; 2];
        for seite in [0u8, 1] {
            // (the half that is the other's, a part of its own with it: the front is in the town)
            let (ziel, halb, her) = haelften[seite as usize];
            if self.gefecht.is_none() {
                self.gefecht_anlegen();
            }
            let g = self.gefecht.as_mut().ok_or("kein Gefecht")?;
            raeume[seite as usize] = g.feuer.befehlen(&boden, seite, ziel, halb, DAUER, 5, her, false).ok_or("Vor der Stadt ist kein Platz für Geschütze.")?;
        }
        // ---- where one watches: beside the guns of the player's side
        let g = self.gefecht.as_ref().ok_or("kein Gefecht")?;
        let meine = usize::from(g.seite.min(1));
        let stand = zuschauer(&boden, land, g.feuer.raum(raeume[meine]).ok_or("kein Platz")?, m);
        // ---- ... or where one sees the town (there is no such place: beside the guns)
        let anfang = self.gefechtsanfang(ort, platz, sonne, werk);
        let blau = [Art::Pzh2000, Art::As90, Art::Pzh2000, Art::Caesar, Art::M109A7];
        let rot = [Art::MstaS; 5];
        for (seite, arten) in [blau, rot].into_iter().enumerate() {
            let mut wer = Vec::new();
            for a in arten.into_iter().filter(|a| hat(*a)) {
                wer.push(self.hinzu(a, seite as u8));
            }
            // ---- two of them are there already and fire at once (those next to him), the others drive up
            let mut plaetze: Vec<Stellung> = self.gefecht.as_ref().and_then(|g| g.feuer.raum(raeume[seite])).map_or(Vec::new(), |r| r.plaetze.iter().map(|p| p.0).collect());
            let da = plaetze.len().saturating_sub(2).min(2).min(wer.len());
            if seite == meine {
                let von = flach(stand.0);
                plaetze.sort_by(|a, b| weit(a.ort, von).total_cmp(&weit(b.ort, von)));
            }
            for (&i, st) in wer.iter().zip(&plaetze[..da]) {
                self.versetzen(i, Vec3::new(st.ort[0], boden.hoehe(st.ort[0], st.ort[1]) + 0.08, st.ort[1]), st.gier);
                let Some(g) = self.gefecht.as_mut() else { break };
                (g.panzer[i].ruht, g.panzer[i].ruhig) = (false, 0);
                g.feuer.dazu(i, raeume[seite], false, Some(st.ort));
                g.feuer.platz_weg(raeume[seite], st.ort);
            }
            self.vorfahren(land, raeume[seite], &wer[da..]);
        }
        // ---- a towed gun on a free place of blue's first field, ready to fire
        let frei = self.gefecht.as_ref().and_then(|g| g.feuer.raum(raeume[0])).map(|r| r.plaetze.iter().map(|p| p.0).skip(3).take(2).collect::<Vec<_>>()).unwrap_or_default();
        for st in frei.into_iter().filter(|_| hat(Art::Feldhaubitze)) {
            let o = (Vec3::new(st.ort[0], boden.hoehe(st.ort[0], st.ort[1]) + 0.05, st.ort[1]), st.gier);
            self.panzer_dazu(Art::Feldhaubitze, o, o);
            let Some(g) = self.gefecht.as_mut() else { break };
            g.partei(0);
            let i = g.panzer.len() - 1;
            g.panzer[i].hinstellen(true);
            g.feuer.dazu(i, raeume[0], true, Some(st.ort));
            g.feuer.platz_weg(raeume[0], st.ort);
        }
        // ---- a plane for each side: it stands at its airfield until it is its turn
        for (seite, a) in [Art::Eurofighter, Art::Su35S].into_iter().enumerate().filter(|a| hat(a.1)) {
            let her = if seite == 0 { -1.0 } else { 1.0 };
            let von = [m[0] + her * 6500.0, clamp(m[1] + 2400.0 * her, landstrich::Z0 as f64 + 4000.0, landstrich::Z1 as f64 - 4000.0)];
            let i = self.hinzu(a, seite as u8);
            if let Some(g) = self.gefecht.as_mut() {
                g.panzer[i].ruht = true;
                g.feuer.flieger.push((i, raeume[seite], von));
            }
        }
        Ok(anfang.unwrap_or(stand))
    }

    /// where one begins in the battle that goes on for a town, as the town is now (None: beside the guns, or there is no such place) -> where one
    /// stands, what one looks at
    pub fn gefechtsanfang(&self, ort: usize, platz: Startplatz, sonne: P, werk: &landstrich::Werk) -> Option<(Vec3, Vec3)> {
        let k = self.karte.as_ref()?;
        let land = k.gelaende.land?;
        let gebiete = haelften(land, ort)?.map(|h| (h.0, h.1));
        let stellen = self.zielstellen(&gebiete.map(|h| h.0));
        startplatz::suchen(land, werk, k.land_boden.as_ref(), ort, platz, &startplatz::Beschossen { gebiete: &gebiete, stellen: &stellen }, sonne)
    }

    /// the places the next rounds of the orders at these areas are meant for
    pub fn zielstellen(&self, gebiete: &[P]) -> Vec<P> {
        self.gefecht.as_ref().map_or(Vec::new(), |g| g.feuer.auftraege.iter().filter(|a| gebiete.contains(&a.ziel)).flat_map(|a| a.zielstellen()).collect())
    }

    /// the weeks before the game (`vorkampf`) are over: the town as they left it -> how many buildings are damaged
    pub fn umkaempft(&mut self, v: Vorkampf) -> usize {
        let Vorkampf { z, alle, orte } = v;
        let n = z.haeuser().count();
        let Some(b) = self.karte.as_mut().and_then(|k| k.land_boden.as_mut()) else { return 0 };
        b.umkaempft(&mut self.sim, z, alle.iter().zip(&orte).map(|(e, o)| (*o, e.ladung, e.nr)));
        // ---- the cars in its streets
        let mut still = Vec::new();
        self.autos.wochen();
        for (e, o) in alle.iter().zip(&orte) {
            let c = crate::autos::dritte_wurzel(e.ladung);
            self.autos.beschuss(&mut self.sim, Some(b), *o, -Vec3::Y, clamp(5.5 * c, 2.0, 45.0).min(16.0), clamp(c, 0.3, 1.5), &mut still);
            still.clear();
        }
        self.autos.ausgebrannt(&mut self.sim, b);
        n
    }

    /// one more vehicle for a side, put up at the airfields' edge until it is moved -> its number
    fn hinzu(&mut self, a: Art, seite: u8) -> usize {
        // (on the side's own airfield: there the ground is always there)
        let x = if seite == 0 { 0.0 } else { crate::flugplatz::OST };
        let n = self.gefecht.as_ref().map_or(0, |g| g.panzer.len());
        let o = (Vec3::new(x + 300.0 + 9.0 * (n % 12) as f64, 0.0, 700.0 + 14.0 * (n / 12) as f64), 0.0);
        let y = self.karte.as_ref().map_or(0.0, |k| k.gelaende.hoehe(o.0.x, o.0.z)) + 0.05;
        let o = (Vec3::new(o.0.x, y, o.0.z), o.1);
        self.panzer_dazu(a, o, o);
        let Some(g) = self.gefecht.as_mut() else { return 0 };
        g.partei(seite);
        g.panzer.len() - 1
    }

    /// (each tick) what the guns let the player know
    pub(crate) fn feuer_melden(&mut self) {
        let auge = flach(self.fokus());
        let figur = (self.modus == Modus::ZuFuss).then(|| flach(self.figur.position));
        let Some(g) = self.gefecht.as_mut() else { return };
        (g.feuer.auge, g.feuer.figur) = (auge, figur);
        let Some(f) = (!g.feuer.funk.is_empty()).then(|| g.feuer.funk.remove(0)) else { return };
        self.melde(match f {
            Funk::Faehrt => "Artillerie: Wir fahren vor.",
            Funk::Feuer => "Artillerie: Erste Salve ist unterwegs.",
            Funk::Fertig => "Artillerie: Auftrag ausgeführt.",
        }, Vec::new());
    }
}

/// weeks of fire on a town as they were worked out: the damage, what came down, where each of them went off
pub struct Vorkampf {
    pub z: crate::zerstoerung::Zerstoerung,
    pub alle: Vec<Einschlag>,
    pub orte: Vec<Vec3>,
}

/// so many shells of both sides on a town, a bomb now and then, all at once and on many hands: before a game begins (Spiel::umkaempft)
pub fn vorkampf(land: Land, werk: &landstrich::Werk, ort: usize, zahl: u32) -> Vorkampf {
    let alle = beschuss(land, ort, zahl);
    let (z, orte) = crate::zerstoerung::raffer::raffen(land, werk, &alle);
    Vorkampf { z, alle, orte }
}

/// the halves of a town the two sides fire at: the middle of each, how wide; which way the guns come from
pub fn haelften(land: Land, ort: usize) -> Option<[(P, f64, P); 2]> {
    let o = land.0.orte.get(ort)?;
    let (m, r) = ([o.x as f64, o.z as f64], o.gebaut() as f64);
    Some([-1.0, 1.0].map(|her| ([m[0] - her * 0.30 * r, m[1]], 0.62 * r, [her, 0.0])))
}

/// what comes down on a town in weeks, both sides' by turns
pub fn beschuss(land: Land, ort: usize, zahl: u32) -> Vec<Einschlag> {
    let Some(h) = haelften(land, ort) else { return Vec::new() };
    let mut a: Vec<Feuerauftrag> = h.iter().enumerate().map(|(s, q)| Feuerauftrag { nr: 900 + s as u32, seite: s as u8, ziel: q.0, halb: q.1, schuss: DAUER, gefeuert: 0, her: q.2, gerufen: false, land, raeume: Vec::new(), suche: None, wuerfe: 0, gesagt: 0 }).collect();
    (0..zahl).map(|n| {
        let a = &mut a[n as usize % 2];
        let mut w = Pcg32::derive(0x576F_6368, u64::from(n / 400) << 8 | u64::from(a.seite));
        // (another place of the guns every few hundred rounds)
        let (s, c) = sincos(1.2 * (w.f64() - 0.5));
        let von = [a.ziel[0] + 3800.0 * (a.her[0] * c - a.her[1] * s), a.ziel[1] + 3800.0 * (a.her[0] * s + a.her[1] * c)];
        let ort = a.naechster(von, n as usize % 6);
        a.gefeuert += 1;
        let bombe = n % 40 == 39;
        let w = if bombe { BOMBE } else if a.seite == 0 { crate::waffen::PZH_155 } else { crate::waffen::MSTA_152 };
        Einschlag { ort, von, ladung: w.ladung, kaliber: w.kaliber, verzug: w.verzug, nr: n + 1 }
    }).collect()
}

/// the town a battle is fought for: of those near the line between the two sides the one with the most houses (its number in Landstrich::orte)
pub fn gefechtsstadt(land: Land) -> Option<usize> {
    let l = land.0;
    let mitte = landstrich::MITTE;
    let wert = |o: &landstrich::orte::Ort| o.bestand.haeuser.len() as f32 - 0.05 * (o.x - mitte).abs();
    l.orte.iter().enumerate().filter(|(_, o)| o.art == OrtArt::Stadt).max_by(|a, b| wert(a.1).total_cmp(&wert(b.1))).map(|o| o.0)
}
