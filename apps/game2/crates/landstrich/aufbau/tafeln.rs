// landstrich/aufbau/tafeln -- a building's outside as sheets: every wing's walls with the front's own windows, doors, gates (fassade.rs, kirchenbau.rs),
// its gables, its roof, what sticks out of it; ruins and shells as far as they stand.
//
//   zerlegen     all of a building: its outside first, then what is inside (raeume.rs)
//   gestalt      what a wing is taken apart as
//   oeffnungen   what is open in a wing's four walls
//   giebel       the outline of a roof's end; `rundum` a mansard that runs all round
//   Offen        an opening with its arch
//
// A sheet's lines are the edges of what is open in it, its storeys, its eaves; between them as many as leave no tile broader than the building's edge length.
// No tile is narrower than SCHMAL: of two edges closer to each other the more important one stays.

use alloc::vec::Vec;

use super::fassade::{self, hoehe, Art, Loch, Plan};
use super::{bauart, lage, raeume, Aufbau, Bauart, Fuell, Rolle, Tafel, Tuer, KANTE, ZUVIEL};
use crate::kirchenbau::{self, dach_ueber, Baustil, Form, Helm, Oeffnung, Teil, Wand};
use crate::math::{atan2, ceil, cos, sin, sqrt};
use crate::rohbau::{self, Stand};
use crate::ruinen;
use crate::typen::{merkmal, Bestand, Dachform, Fassade, Haus, Hausart, Trakt, P};

/// no tile is narrower than this (m)
pub const SCHMAL: f32 = 0.18;

const TAU: f32 = core::f32::consts::TAU;
const HOCH: [f32; 3] = [0.0, 1.0, 0.0];

/// what a wing is taken apart as
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gestalt {
    /// four walls with the front's plan, a roof
    Kasten,
    /// a round house, a round tower
    Rund,
    /// a church's wing with four walls; a round one (its apse, a dome's drum)
    Kirche,
    Kirchrund,
    /// a castle's, a town wall's tower: slits, a small door
    Turm,
    /// a body turned about its axis: chimneys, silos, tanks, cooling towers, windmills
    Dreh,
    /// a roof on posts
    Platte,
    /// decks one over the other, open at their sides
    Decks,
    /// a stadium's stand
    Rang,
    /// a mast of lattice, a trestle
    Mast,
    /// what still stands of it; a shell
    Ruine,
    Rohbau(Stand),
    /// nothing one takes apart: a crane's jib, a rotor, what fell with the wing below it
    Fehlt,
}

pub fn gestalt(h: &Haus, teile: &[Trakt], i: usize) -> Gestalt {
    use Hausart as H;
    let t = &teile[i];
    let rund = t.hat(merkmal::RUND);
    if t.hat(merkmal::ZERSTOERT) && !ruinen::steht_offen(h.art, t) {
        return Gestalt::Fehlt;
    }
    if let Some(s) = Stand::von(h.art, t) {
        return Gestalt::Rohbau(s);
    }
    if ruinen::steht_offen(h.art, t) {
        return Gestalt::Ruine;
    }
    let turm = (t.breit - t.tief).abs() < 0.02 && (t.geschosse >= 2 || t.traufe() > 7.0);
    match h.art {
        H::Kirche | H::Kapelle | H::Kloster | H::Rathaus | H::Schloss | H::Schule | H::Bahnhof | H::Hotel | H::Universitaet | H::Gasthof | H::Museum | H::Theater if kirchlich(h, teile, i) => if rund { Gestalt::Kirchrund } else { Gestalt::Kirche },
        H::Burg | H::Mauerturm | H::Stadttor if turm && t.ab < 0.05 => Gestalt::Turm,
        H::Aussichtsturm if i == 0 && matches!(t.fassade, Fassade::Holz | Fassade::Blech) => Gestalt::Platte,
        H::Aussichtsturm if t.ab > 0.05 => Gestalt::Platte,
        H::Aussichtsturm if turm && i == 0 => Gestalt::Turm,
        H::Tankstelle if t.ab > 0.5 => Gestalt::Platte,
        H::Bahnsteigdach => Gestalt::Platte,
        H::Parkhaus if !rund => Gestalt::Decks,
        H::Stadion => Gestalt::Rang,
        H::Foerderturm | H::Kran => Gestalt::Mast,
        H::Sendemast if !rund => Gestalt::Mast,
        H::Kuehlturm | H::Schlot | H::Gasometer | H::Tank | H::Silo | H::Biogas | H::Windrad | H::Windmuehle | H::Wasserturm if t.ab < 0.05 => Gestalt::Dreh,
        H::Windrad if i > 0 => Gestalt::Fehlt,
        _ if t.breit < 0.6 || t.tief < 0.6 || t.geschosse == 0 => Gestalt::Fehlt,
        _ => if rund { Gestalt::Rund } else { Gestalt::Kasten },
    }
}

/// a half ball's outline, an onion's where it is higher: (radius, height) from its foot at `y` to its top
fn kuppelzug(y: f32, r: f32, h: f32) -> Vec<[f32; 2]> {
    let h = h.max(0.2);
    if h > 1.55 * r {
        const Z: [[f32; 2]; 8] = [[1.0, 0.0], [1.17, 0.18], [1.06, 0.38], [0.72, 0.51], [0.36, 0.63], [0.25, 0.74], [0.33, 0.84], [0.0, 1.0]];
        return Z.iter().map(|z| [z[0] * r, y + z[1] * h]).collect();
    }
    let teile = if r > 6.0 { 9 } else { 4 };
    (0..=teile).map(|k| { let w = k as f32 * 0.25 * TAU / teile as f32; [r * cos(w).max(0.0), y + h * sin(w)] }).collect()
}

/// a church tower's: over its square top at `y`, half as broad as that
fn haubenzug(y: f32, a: f32, h: f32) -> Vec<[f32; 2]> {
    const Z: [[f32; 2]; 9] = [[1.02, 0.02], [0.78, 0.12], [0.90, 0.21], [1.00, 0.30], [0.84, 0.42], [0.45, 0.54], [0.24, 0.62], [0.24, 0.78], [0.0, 1.0]];
    const K: [[f32; 2]; 7] = [[1.02, 0.02], [0.98, 0.08], [1.06, 0.25], [0.92, 0.44], [0.62, 0.58], [0.30, 0.72], [0.0, 1.0]];
    if h > 2.1 * a { &Z[..] } else { &K[..] }.iter().map(|z| [z[0] * a, y + z[1] * h]).collect()
}

/// the dome on a wing with straight walls or a round one, as its sheets have it: its outline (radius, height over the building's floor) from its foot to its
/// top, how many sides it has.  None: it has none, or one that belongs to a tower's gallery, a tank
pub fn kuppel(h: &Haus, teile: &[Trakt], i: usize) -> Option<(Vec<[f32; 2]>, usize)> {
    let t = &teile[i];
    if t.dach != Dachform::Kuppel || t.dachhoch < 0.3 {
        return None;
    }
    let (r, traufe) = (0.5 * t.breit.min(t.tief), t.traufe());
    match gestalt(h, teile, i) {
        Gestalt::Kirche if matches!(kirchenbau::teil(teile, i), Teil::Turm | Teil::Reiter) => Some((haubenzug(traufe, r, t.dachhoch), 8)),
        Gestalt::Kirche | Gestalt::Kasten => Some((kuppelzug(traufe + 0.10, r, t.dachhoch), 12)),
        Gestalt::Rund | Gestalt::Kirchrund => Some((kuppelzug(traufe + 0.12, 1.02 * r, t.dachhoch - 0.12), 12)),
        _ => None,
    }
}

/// is a wing drawn as a church's: all of a church but its vestry, small towers on other buildings' ridges, their round wings
fn kirchlich(h: &Haus, teile: &[Trakt], i: usize) -> bool {
    use Hausart as H;
    let t = &teile[i];
    let reiter = t.ab > 4.0 && t.breit < 4.7 && (t.breit - t.tief).abs() < 0.3 && matches!(t.dach, Dachform::Zelt | Dachform::Kuppel) && matches!(h.art, H::Rathaus | H::Schloss | H::Schule | H::Bahnhof | H::Hotel | H::Universitaet | H::Kloster | H::Gasthof)
        || t.hat(merkmal::RUND) && t.ab < 0.05 && matches!(h.art, H::Museum | H::Schloss | H::Rathaus | H::Theater | H::Universitaet);
    let da = match h.art {
        H::Kirche | H::Kapelle => true,
        H::Kloster => i == 0 || reiter,
        _ => reiter,
    };
    da && (reiter || h.art == H::Kloster || kirchenbau::teil(teile, i) != Teil::Anbau)
}

/// an opening, with the arch over it
#[derive(Clone, Copy, Debug)]
pub struct Offen {
    pub loch: Loch,
    pub bogen: Option<Oeffnung>,
    /// a door the plan of the rooms put there
    pub neu: bool,
    /// a gate nobody can use
    pub zu: bool,
}

impl Offen {
    fn gerade(loch: Loch) -> Offen {
        Offen { loch, bogen: None, neu: false, zu: false }
    }

    pub fn von(o: Oeffnung, was: Fuell) -> Offen {
        let unten = if o.form == Form::Kreis { o.kaempfer - o.halb } else { o.unten };
        Offen { loch: Loch { was, x: [o.x - o.halb, o.x + o.halb], y: [unten, o.scheitel()], tief: 0.2 }, bogen: (o.form != Form::Gerade).then_some(o), neu: false, zu: false }
    }

    /// is a place of the wall in it
    pub fn darin(&self, x: f32, y: f32) -> bool {
        let l = &self.loch;
        if x < l.x[0] || x > l.x[1] || y < l.y[0] || y > l.y[1] {
            return false;
        }
        let Some(o) = self.bogen else { return true };
        let auf = y - o.kaempfer;
        if auf <= 0.0 && o.form != Form::Kreis {
            return true;
        }
        let halb = match o.form {
            Form::Gerade => o.halb,
            Form::Kreis | Form::Rund => sqrt((o.halb * o.halb - auf * auf).max(0.0)),
            Form::Flach(k) => { let q = auf / (k * o.halb).max(1e-3); o.halb * sqrt((1.0 - q * q).max(0.0)) }
            Form::Spitz(k) => { let r = 2.0 * o.halb * k; sqrt((r * r - auf * auf).max(0.0)) - (r - o.halb) }
        };
        (x - o.x).abs() < halb
    }
}

/// what is open in the four walls of a wing (its front, its right, back, left side; heights over the building's floor), as its picture has it
pub fn oeffnungen(b: &Bestand, haus: usize, i: usize) -> [Vec<Offen>; 4] {
    let h = &b.haeuser[haus];
    let teile = b.teile(h);
    let t = &teile[i];
    match gestalt(h, teile, i) {
        Gestalt::Kasten => core::array::from_fn(|n| kasten_offen(b, haus, i, n)),
        Gestalt::Kirche => core::array::from_fn(|n| {
            let mut v: Vec<Offen> = Vec::new();
            match kirchenbau::teil(teile, i) {
                Teil::Turm if Baustil::von(t) != Baustil::Nachkrieg => {
                    let s = kirchenbau::turm(teile, i, n);
                    v.extend(s.glocken.into_iter().chain(s.fenster).map(|o| Offen::von(o, Fuell::Scheibe)));
                }
                Teil::Turm | Teil::Reiter => {}
                _ => v.extend(kirchenbau::fenster(teile, i, n).into_iter().map(|o| Offen::von(o, Fuell::Scheibe))),
            }
            if n == 0 && t.ab < 0.05 {
                v.extend(kirchenbau::portal(teile, i).map(|p| Offen::von(p.o, Fuell::Tuer)));
            }
            v
        }),
        Gestalt::Turm => {
            // (bild_land/haeuser/turm.rs `wehrturm`, `aussicht`)
            let hinten = matches!(h.art, Hausart::Mauerturm | Hausart::Stadttor);
            let tuer = Offen::von(Oeffnung { x: 0.0, halb: 0.58, unten: 0.0, kaempfer: 1.55, form: Form::Spitz(0.8) }, Fuell::Tuer);
            if h.art == Hausart::Aussichtsturm {
                let boden = t.traufe() - 2.4;
                let zahl = (((boden - 5.1) / 2.9 + 1.0) as usize).max(1);
                let licht = |g: usize| Oeffnung { x: 0.0, halb: 0.26, unten: 3.5 + 2.9 * g as f32, kaempfer: 4.5 + 2.9 * g as f32, form: Form::Rund };
                return core::array::from_fn(|n| (0..zahl).filter(|g| (g + n) % 2 == 0).map(licht).filter(|o| o.scheitel() < boden - 0.6).map(|o| Offen::von(o, Fuell::Scheibe)).chain((n == 0).then_some(tuer)).collect());
            }
            let hk = turmform(h, t).1;
            let stock = t.hoch.max(2.6);
            let zahl = (((hk - 3.4) / stock) as usize).max(1);
            core::array::from_fn(|n| {
                let schlitz = |g: usize| { let (oben, u) = (g + 1 == zahl, 3.0 + g as f32 * stock); Oeffnung { x: 0.0, halb: if oben { 0.22 } else { 0.10 }, unten: u, kaempfer: u + if oben { 0.75 } else { 1.05 }, form: if oben { Form::Rund } else { Form::Gerade } } };
                let an = |g: &usize| (g * 3 + (haus_wurf(h, i) & 3) as usize + n) % 4 < if g + 1 == zahl { 4 } else { 2 };
                (0..zahl).filter(an).map(schlitz).filter(|o| o.scheitel() < hk - 0.5).map(|o| Offen::von(o, Fuell::Scheibe)).chain((n == if hinten { 2 } else { 0 }).then_some(tuer)).collect()
            })
        }
        _ => Default::default(),
    }
}

/// the arches that join a building's wings (churches, market halls): in which wing's wall (kirchenbau::wand)
pub fn durchgaenge(b: &Bestand, haus: usize) -> Vec<(usize, usize, Offen)> {
    let h = &b.haeuser[haus];
    let teile = b.teile(h);
    let was: Vec<Gestalt> = (0..teile.len()).map(|i| gestalt(h, teile, i)).collect();
    let mut offen: Vec<[Vec<Offen>; 4]> = alloc::vec![Default::default(); teile.len()];
    raeume::boegen_alle(h.art, teile, &was, &mut offen);
    offen.into_iter().enumerate().flat_map(|(i, v)| v.into_iter().enumerate().flat_map(move |(n, v)| v.into_iter().map(move |o| (i, n, o)))).collect()
}

fn kasten_offen(b: &Bestand, haus: usize, i: usize, n: usize) -> Vec<Offen> {
    let h = &b.haeuser[haus];
    let teile = b.teile(h);
    let t = &teile[i];
    let (p, w) = (Plan::von(h, teile, i), kirchenbau::wand(t, n));
    let null = b.lage.null(haus);
    let (y0, y1) = (null + t.ab, null + t.ab + t.geschosse as f32 * p.hoch);
    let vor = |a: f32, weit: f32| { let q = w.ort(a, weit); lage::davor(b, haus, i, q.0, q.1) };
    let d = fassade::davor(w.halb, y0, &vor);
    let (angebaut, fenster) = p.fenster(w.halb, n, [y0, y1], &d, &vor);
    let mut v: Vec<Loch> = Vec::new();
    // (the storeys all of whose wall something hides)
    let ab = if d.lo > y0 { (((d.lo - y0) / p.hoch + 0.05) as i32).clamp(0, t.geschosse as i32 - 1) } else { 0 };
    for g in ab..t.geschosse as i32 {
        let laden = n == 0 && g == 0 && t.hat(merkmal::LADEN);
        if fenster || laden {
            p.loecher(w.halb, n, g as u32, [y0 + g as f32 * p.hoch, y0 + (g + 1) as f32 * p.hoch], &vor, &mut v);
        }
    }
    if n == 0 && t.ab < 0.05 && ab == 0 && p.hat_tore(w.halb) {
        let (zahl, halb, hoch) = p.tormass(w.halb);
        // (its gates are the next so many after those of the wings before it)
        let vorher: usize = teile[..i].iter().enumerate().filter(|q| q.1.hat(merkmal::TORE)).map(|(k, q)| { let (p, a) = (Plan::von(h, teile, k), 0.5 * q.breit); if p.hat_tore(a) { p.tormass(a).0 as usize } else { 0 } }).sum();
        for k in 0..zahl {
            let x = Plan::tor(w.halb, k, zahl);
            let schwelle = b.lage.schwellen(haus).get(vorher + k as usize).map_or_else(|| p.torschwelle(x, halb, y0, &|_, _| y0 - 0.15).0, |s| s.0);
            v.push(Loch { was: Fuell::Tor, x: [x - halb, x + halb], y: [schwelle, schwelle + hoch], tief: 0.0 });
        }
    }
    if !fenster && !angebaut && ab == 0 {
        technik(&p, haus_wurf(h, i), n, w.halb, [y0, y1], &mut v);
    }
    // (a gate lies before a door in the same bay)
    v.sort_by_key(|l| l.was != Fuell::Tor);
    v.into_iter().map(|l| Offen::gerade(Loch { y: l.y.map(|y| y - null), ..l })).collect()
}

/// how a castle's, a town wall's tower ends (0: a parapet, its roof inside of it, 1: the roof on the wall, 2: a gallery of timber under the roof), up to where its
/// shaft goes
fn turmform(h: &Haus, t: &Trakt) -> (u8, f32) {
    let f = if t.dach == Dachform::Ohne { 0 } else { match fassade::wuerfel(h.wurf ^ 0x7A3, 1) { v if v < 0.40 => 0, v if v < 0.72 => 1, _ => 2 } };
    (f, match f { 0 => t.traufe() - 0.5, 1 => t.traufe(), _ => t.traufe() - 2.3 })
}

/// a wing's own throw (the picture's)
fn haus_wurf(h: &Haus, i: usize) -> u32 {
    h.wurf ^ (i as u32).wrapping_mul(0x9E37_79B9)
}

/// the steel door and the band of panes of a wall without windows (the picture's wandtechnik.rs)
fn technik(p: &Plan, wurf: u32, n: usize, a: f32, [y0, y1]: [f32; 2], v: &mut Vec<Loch>) {
    use Hausart as H;
    let t = p.t;
    let da = t.ab < 0.05 && !t.hat(merkmal::RUND) && matches!(p.haus.art, H::Umspannwerk | H::Foerderturm | H::Kraftwerk | H::Steinbruch | H::Biogas | H::Sendemast | H::Gasometer | H::Halle | H::Fabrik | H::Saegewerk | H::Wasserturm | H::Bergstation);
    if !da || y1 - y0 < 2.1 || a < 0.8 {
        return;
    }
    if n == 0 && !t.hat(merkmal::TORE) && !t.hat(merkmal::TUER) {
        let halb = if a > 2.2 { 0.95f32 } else { 0.50 };
        let x = (fassade::wuerfel(wurf ^ 0x7EC4, 0) - 0.5) * 2.0 * (a - halb - 0.5).max(0.0);
        v.push(Loch { was: Fuell::Tuer, x: [x - halb, x + halb], y: [y0, y0 + 2.05f32.min(y1 - y0 - 0.15)], tief: 0.0 });
    }
    if y1 - y0 > 6.5 && a > 1.5 {
        v.push(Loch { was: Fuell::Scheibe, x: [0.7 - a, a - 0.7], y: [y1 - 2.1, y1 - 0.9], tief: 0.0 });
    }
}

/// where a gable's edge runs over one of the four sides: (share of its half breadth, share of the ridge's height), from its end to its middle
pub fn giebel(d: Dachform) -> &'static [(f32, f32)] {
    match d {
        Dachform::Sattel => &[(1.0, 0.0), (0.0, 1.0)],
        Dachform::Krueppelwalm => &[(1.0, 0.0), (0.42, 0.58)],
        Dachform::Mansarde => &[(1.0, 0.0), (0.70, 0.68), (0.0, 1.0)],
        Dachform::Tonne => &[(1.0, 0.0), (0.94, 0.34), (0.77, 0.64), (0.50, 0.866), (0.17, 0.985), (0.0, 1.0)],
        _ => &[],
    }
}

/// how high a gable is at a share of its half breadth, as a share of the ridge's height
fn giebel_an(d: Dachform, a: f32) -> f32 {
    let g = giebel(d);
    for w in g.windows(2) {
        if a >= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * ((w[0].0 - a) / (w[0].0 - w[1].0)).clamp(0.0, 1.0);
        }
    }
    g.last().map_or(0.0, |q| q.1)
}

/// lines over a length: its ends, as many of the hard ones as leave SCHMAL between two (the first ones first), between them none farther apart than `je`
pub(super) fn linien(l: f32, hart: &[f32], je: f32) -> Vec<f32> {
    let mut v: Vec<f32> = alloc::vec![0.0, l];
    for &h in hart {
        if h > SCHMAL && h < l - SCHMAL && v.iter().all(|x| (x - h).abs() >= SCHMAL) {
            v.push(h);
        }
    }
    v.sort_unstable_by(f32::total_cmp);
    let mut out = Vec::with_capacity(2 * v.len() + (l / je) as usize);
    for w in v.windows(2) {
        let d = w[1] - w[0];
        let n = ceil(d / je - 0.01).max(1.0) as usize;
        out.extend((0..n).map(|k| w[0] + d * k as f32 / n as f32));
    }
    out.push(l);
    out
}

pub(super) fn leer(rolle: Rolle, bauart: Bauart, trakt: usize, geschoss: usize, o: [f32; 3], u: [f32; 3], v: [f32; 3]) -> Tafel {
    Tafel { rolle, bauart, trakt: trakt as u8, geschoss: geschoss as u8, o, u, v, dick: bauart.dick(), x: (0, 0), y: (0, 0), erste: 0 }
}

fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn kreuz(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn punkt(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn einheit(a: [f32; 3]) -> [f32; 3] {
    let l = sqrt(punkt(a, a)).max(1e-9);
    a.map(|x| x / l)
}

/// how two wings of a building lie to each other
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Lage {
    Fern,
    /// one touches the other or stands in it up to a metre: the first one's wall is the wall between them
    An,
    /// they cross: no wall inside of the other
    Tief,
}

/// a wing that stands askew to its house under a flat roof closes the wedge between that and the next one at a bend or a corner (siedlung/reihe.rs): a front
/// alone, nobody goes in, and the house keeps its walls behind it
pub(super) fn keil(teile: &[Trakt], i: usize) -> bool {
    let (t, q) = (&teile[i], &teile[0]);
    let c = (t.hin.0 * q.hin.0 + t.hin.1 * q.hin.1).abs();
    i > 0 && t.dach == Dachform::Flach && !t.hat(merkmal::RUND) && !q.hat(merkmal::RUND) && (0.02..0.98).contains(&c)
}

/// how wing i lies to wing k
pub(super) fn lage(teile: &[Trakt], i: usize, k: usize) -> Lage {
    let (t, q) = (&teile[i], &teile[k]);
    if t.hat(merkmal::RUND) || q.hat(merkmal::RUND) {
        let (r, d) = (0.5 * (t.breit.max(t.tief) + q.breit.max(q.tief)), sqrt((t.x - q.x) * (t.x - q.x) + (t.z - q.z) * (t.z - q.z)));
        return if d > r + 6.0 { Lage::Fern } else { Lage::Tief };
    }
    let (mut u, mut v) = ([f32::MAX, f32::MIN], [f32::MAX, f32::MIN]);
    for e in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
        let p = t.ecke(e.0, e.1);
        let p = q.innen(p.0, p.1);
        u = [u[0].min(p.0), u[1].max(p.0)];
        v = [v[0].min(p.1), v[1].max(p.1)];
    }
    let d = (u[1].min(0.5 * q.breit) - u[0].max(-0.5 * q.breit)).min(v[1].min(0.5 * q.tief) - v[0].max(-0.5 * q.tief));
    if d < -0.08 { Lage::Fern } else if d < 1.0 || keil(teile, i) || keil(teile, k) { Lage::An } else { Lage::Tief }
}

/// a tower keeps its walls where it stands in another wing
pub(super) fn turm(teile: &[Trakt], was: &[Gestalt], i: usize) -> bool {
    let t = &teile[i];
    matches!(was[i], Gestalt::Kirche | Gestalt::Kasten | Gestalt::Turm) && t.ab < 0.05 && (t.breit - t.tief).abs() < 0.3 && t.traufe() > 1.4 * t.breit && teile.len() > 1
}

/// do two wings touch (the second one round)
pub(super) fn nah(t: &Trakt, q: &Trakt) -> bool {
    let (u, v) = t.innen(q.x, q.z);
    let (du, dv) = ((u.abs() - 0.5 * t.breit).max(0.0), (v.abs() - 0.5 * t.tief).max(0.0));
    sqrt(du * du + dv * dv) < 0.5 * q.breit + 0.1
}

/// is a wing a body with walls
pub(super) fn steht(was: &[Gestalt], k: usize) -> bool {
    matches!(was[k], Gestalt::Kasten | Gestalt::Rund | Gestalt::Kirche | Gestalt::Kirchrund | Gestalt::Turm)
}

pub(super) fn rundlich(g: Gestalt) -> bool {
    matches!(g, Gestalt::Rund | Gestalt::Kirchrund | Gestalt::Dreh)
}

/// where the shaft of a tower that is no church's ends
pub(super) fn schaft(h: &Haus, t: &Trakt) -> f32 {
    if h.art == Hausart::Aussichtsturm { t.traufe() - 2.4 } else { turmform(h, t).1 }
}

pub(super) struct Bau<'a> {
    pub b: &'a Bestand,
    pub haus: usize,
    pub h: &'a Haus,
    pub teile: &'a [Trakt],
    pub was: Vec<Gestalt>,
    /// what is open in each wing's walls
    pub offen: Vec<[Vec<Offen>; 4]>,
    /// the longest side of a tile
    pub je: f32,
    pub a: Aufbau,
}

pub fn zerlegen(b: &Bestand, haus: usize, innen: bool, moebel: bool) -> Aufbau {
    let h = &b.haeuser[haus];
    let teile = b.teile(h);
    let was: Vec<Gestalt> = (0..teile.len()).map(|i| gestalt(h, teile, i)).collect();
    let mut offen: Vec<[Vec<Offen>; 4]> = (0..teile.len()).map(|i| oeffnungen(b, haus, i)).collect();
    let plan = raeume::planen(b, haus, &was, &mut offen);
    let mut je = KANTE;
    loop {
        let mut x = Bau { b, haus, h, teile, was: was.clone(), offen: offen.clone(), je, a: Aufbau::default() };
        // (too many of them already: the next grid)
        let zuviel = |x: &Bau| x.a.fuell.len() > ZUVIEL && je < 3.9;
        for i in 0..teile.len() {
            if !zuviel(&x) {
                x.aussen(i);
            }
        }
        if zuviel(&x) {
            je *= 2.0;
            continue;
        }
        let aussen = (x.a.tafeln.len(), x.a.fuell.len());
        let zimmer = raeume::bauen(&mut x, &plan);
        if zuviel(&x) {
            je *= 2.0;
            continue;
        }
        if innen && moebel {
            raeume::einrichten(&mut x, &plan, &zimmer);
        }
        let mut a = x.a;
        if !innen {
            // (its outside's tiles have the same numbers either way)
            a.tafeln.truncate(aussen.0);
            a.fuell.truncate(aussen.1);
            a.tueren.retain(|t| (t.tafel as usize) < aussen.0);
            (a.treppen, a.raeume, a.moebel) = Default::default();
        }
        a.stuetzen = tragende(&a, je);
        return a;
    }
}

impl Bau<'_> {
    /// how far a place lies inside a wing's plan (less than 0: beside it)
    pub fn tiefe(&self, k: usize, p: P) -> f32 {
        let q = &self.teile[k];
        let (u, v) = q.innen(p.0, p.1);
        if q.hat(merkmal::RUND) {
            return 0.5 * q.breit - sqrt(u * u + v * v);
        }
        (0.5 * q.breit - u.abs()).min(0.5 * q.tief - v.abs())
    }

    fn lage(&self, i: usize, k: usize) -> Lage {
        lage(self.teile, i, k)
    }

    /// a tower keeps its walls where it stands in another wing
    fn turm(&self, i: usize) -> bool {
        turm(self.teile, &self.was, i)
    }

    fn steht(&self, k: usize) -> bool {
        steht(&self.was, k)
    }

    /// is a place of wing i's wall (looking to `aus`) inside another wing, which has its own wall there or none is needed
    fn wand_drin(&self, i: usize, nah: &[usize], p: [f32; 3], aus: P) -> bool {
        nah.iter().any(|&k| {
            let q = &self.teile[k];
            if p[1] < q.ab - 0.02 {
                return false;
            }
            let d = self.tiefe(k, (p[0], p[2]));
            if d < -0.08 {
                return false;
            }
            let innen = self.tiefe(k, (p[0] + 0.3 * aus.0, p[2] + 0.3 * aus.1)) > d + 0.05;
            let da = d > 0.06 || innen;
            if !da || p[1] > dach_ueber(q, (p[0], p[2])).unwrap_or(q.traufe()) - 0.05 {
                return false;
            }
            self.turm(k) || match self.lage(i, k) { Lage::Fern => false, Lage::An => i > k, Lage::Tief => d > 0.06 }
        })
    }

    /// the wings that stand and reach a circle on the plan, without wing i
    fn nahe(&self, i: usize, m: P, r: f32) -> Vec<usize> {
        (0..self.teile.len()).filter(|&k| {
            let q = &self.teile[k];
            let (d, w) = ((q.x - m.0) * (q.x - m.0) + (q.z - m.1) * (q.z - m.1), r + 1.0 + 0.5 * sqrt(q.breit * q.breit + q.tief * q.tief));
            k != i && d < w * w && self.steht(k)
        }).collect()
    }

    /// is a place of a roof under another wing's
    fn dach_drin(&self, nah: &[usize], p: [f32; 3]) -> bool {
        nah.iter().any(|&k| {
            let q = &self.teile[k];
            p[1] > q.ab - 0.02 && self.tiefe(k, (p[0], p[2])) > 0.06 && dach_ueber(q, (p[0], p[2])).is_some_and(|y| p[1] < y - 0.15)
        })
    }

    /// a wall from y0 to its eaves at y1, over them as far as `oben` says at a place along it (from its middle); `stock` its storeys' lines over y0
    #[allow(clippy::too_many_arguments)]
    fn wand(&mut self, i: usize, bauart: Bauart, w: &Wand, [y0, y1]: [f32; 2], stock: &[f32], loecher: &[Offen], oben: &dyn Fn(f32) -> f32, knicke: &[f32]) -> usize {
        let l = 2.0 * w.halb;
        let ueber = knicke.iter().map(|a| oben(*a)).fold(0.0, f32::max);
        let hoch = y1 - y0 + ueber;
        // ---- the lines: storeys, doors, windows
        let mut y: Vec<f32> = stock.to_vec();
        if ueber > SCHMAL {
            y.push(y1 - y0);
        }
        let mut x: Vec<f32> = Vec::new();
        for tuer in [true, false] {
            for o in loecher.iter().filter(|o| matches!(o.loch.was, Fuell::Tuer | Fuell::Tor | Fuell::Leer) == tuer) {
                x.extend(o.loch.x.map(|x| x + w.halb));
                if tuer && o.loch.was != Fuell::Leer && o.loch.x[1] - o.loch.x[0] > 1.3 {
                    x.push(0.5 * (o.loch.x[0] + o.loch.x[1]) + w.halb);
                }
                y.extend(o.loch.y.map(|y| y - y0));
                y.extend(o.bogen.map(|b| b.kaempfer - y0));
            }
        }
        let e = w.ort(-w.halb, 0.0);
        let n = self.a.neu(leer(Rolle::Aussen, bauart, i, 0, [e.0, y0, e.1], [w.u.0, 0.0, w.u.1], HOCH), &linien(l, &x, self.je), &linien(hoch, &y, self.je));
        let q = self.a.tafeln[n];
        // ---- the openings, the first one on top
        let (nu, nv) = (q.nu(), q.nv());
        let mx: Vec<f32> = (0..nu).map(|m| self.a.mitte(&q, m, 0)[0] - w.halb).collect();
        let my: Vec<f32> = (0..nv).map(|j| y0 + self.a.mitte(&q, 0, j)[1]).collect();
        for o in loecher.iter().rev() {
            let (i0, i1) = (mx.partition_point(|x| *x < o.loch.x[0]), mx.partition_point(|x| *x <= o.loch.x[1]));
            let (j0, j1) = (my.partition_point(|y| *y < o.loch.y[0]), my.partition_point(|y| *y <= o.loch.y[1]));
            for (j, y) in my.iter().enumerate().take(j1).skip(j0) {
                for (m, x) in mx.iter().enumerate().take(i1).skip(i0) {
                    if o.darin(*x, *y) {
                        self.a.fuell[q.nr(m, j)] = o.loch.was;
                    }
                }
            }
        }
        // ---- where another wing stands before it, over its gable's edge there is none
        let mut nah = self.nahe(i, w.m, w.halb);
        if self.turm(i) {
            nah.retain(|k| self.turm(*k));
        }
        let kante: Vec<f32> = mx.iter().map(|a| oben(*a)).collect();
        for (j, auf) in my.iter().enumerate() {
            let drueber = auf - y1;
            if drueber <= 0.0 && nah.is_empty() {
                continue;
            }
            for m in 0..nu {
                if drueber > 0.0 && drueber > kante[m] || !nah.is_empty() && self.wand_drin(i, &nah, q.ort(mx[m] + w.halb, auf - y0, 0.0), w.aus) {
                    self.a.fuell[q.nr(m, j)] = Fuell::Leer;
                }
            }
        }
        for o in loecher.iter().filter(|o| matches!(o.loch.was, Fuell::Tuer | Fuell::Tor) && !o.zu) {
            self.tuer(n, o, w.halb, y0);
        }
        n
    }

    /// the leaves of a door in a sheet: one, of a broad one two
    fn tuer(&mut self, n: usize, o: &Offen, halb: f32, y0: f32) {
        let t = self.a.tafeln[n];
        let (lx, ly) = (self.a.linien_x(&t), self.a.linien_y(&t));
        let hier = |l: &[f32], von: f32, bis: f32| { let m = |k: usize| 0.5 * (l[k] + l[k + 1]); let i = (0..l.len() - 1).find(|k| m(*k) > von); let e = (0..l.len() - 1).rev().find(|k| m(*k) < bis); Some((i?, e? + 1)).filter(|q| q.1 > q.0) };
        let (Some(i), Some(j)) = (hier(lx, o.loch.x[0] + halb, o.loch.x[1] + halb), hier(ly, o.loch.y[0] - y0, o.loch.y[1] - y0)) else { return };
        if self.a.fuell[t.nr(i.0, j.0)] != o.loch.was {
            return;
        }
        let tor = o.loch.was == Fuell::Tor;
        let mitte = halb + 0.5 * (o.loch.x[0] + o.loch.x[1]);
        let teilung = (i.0 + 1..i.1).min_by(|p, q| (lx[*p] - mitte).abs().total_cmp(&(lx[*q] - mitte).abs()));
        let neu = |i: (usize, usize), am_ende: bool| Tuer { tafel: n as u16, i: (i.0 as u16, i.1 as u16), j: (j.0 as u16, j.1 as u16), am_ende, tor, neu: o.neu };
        match teilung.filter(|_| lx[i.1] - lx[i.0] > 1.3) {
            Some(m) => self.a.tueren.extend([neu((i.0, m), false), neu((m, i.1), true)]),
            None => self.a.tueren.push(neu(i, false)),
        }
    }

    /// a flat piece of a roof: its corners, the first two along the edge it begins at; it looks more or less to `hinaus`
    pub fn flaeche(&mut self, i: usize, rolle: Rolle, bauart: Bauart, p: &[[f32; 3]], hinaus: [f32; 3], was: Fuell) -> Option<usize> {
        let mut p: Vec<[f32; 3]> = p.to_vec();
        let normale = |p: &[[f32; 3]]| p.windows(2).skip(1).map(|w| kreuz(minus(w[0], p[0]), minus(w[1], p[0]))).fold([0.0f32; 3], |s, n| [s[0] + n[0], s[1] + n[1], s[2] + n[2]]);
        if punkt(normale(&p), hinaus) < 0.0 {
            p.reverse();
            p.rotate_right(2);
        }
        let n = einheit(normale(&p));
        let d = minus(p[1], p[0]);
        if punkt(d, d) < 0.01 || punkt(n, n) < 0.5 {
            return None;
        }
        let u = einheit(d);
        let v = kreuz(n, u);
        let e: Vec<[f32; 2]> = p.iter().map(|q| { let d = minus(*q, p[0]); [punkt(d, u), punkt(d, v)] }).collect();
        let von = |k: usize| e.iter().map(|q| q[k]).fold(f32::MAX, f32::min);
        let bis = |k: usize| e.iter().map(|q| q[k]).fold(f32::MIN, f32::max);
        let (x0, y0, l, h) = (von(0), von(1), bis(0) - von(0), bis(1) - von(1));
        if l < 0.05 || h < 0.05 {
            return None;
        }
        let o = [0, 1, 2].map(|k| p[0][k] + u[k] * x0 + v[k] * y0);
        let geschoss = self.teile[i].geschosse as usize;
        // (a flat roof ends where a wing stands on it: that one's floor is no roof)
        let (mut hu, mut hv) = (Vec::new(), Vec::new());
        if rolle == Rolle::Dach && n[1] > 0.99 {
            for q in self.teile.iter().filter(|q| q.ab > 0.05 && (q.ab - o[1]).abs() < 0.6 && !q.hat(merkmal::RUND)) {
                let e = [(-1.0, -1.0), (1.0, 1.0)].map(|e| { let e = q.ecke(e.0, e.1); let d = minus([e.0, p[0][1], e.1], p[0]); [punkt(d, u) - x0, punkt(d, v) - y0] });
                if (q.hin.0 * u[0] + q.hin.1 * u[2]).abs() < 0.02 || (q.hin.0 * v[0] + q.hin.1 * v[2]).abs() < 0.02 {
                    hu.extend(e.map(|e| e[0]));
                    hv.extend(e.map(|e| e[1]));
                }
            }
        }
        let nr = self.a.neu(leer(rolle, bauart, i, geschoss, o, u, v), &linien(l, &hu, self.je), &linien(h, &hv, self.je));
        let t = self.a.tafeln[nr];
        let nah = if self.was[i] == Gestalt::Platte { Vec::new() } else { let m = t.ort(0.5 * l, 0.5 * h, 0.0); self.nahe(i, (m[0], m[2]), 0.5 * sqrt(l * l + h * h)) };
        for j in 0..t.nv() {
            for m in 0..t.nu() {
                let [x, y] = self.a.mitte(&t, m, j);
                let (x, y) = (x + x0, y + y0);
                // (even and odd)
                let mut drin = false;
                for k in 0..e.len() {
                    let (a, b) = (e[k], e[(k + 1) % e.len()]);
                    if (a[1] > y) != (b[1] > y) && x < a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) {
                        drin = !drin;
                    }
                }
                let ort = t.ort(x - x0, y - y0, 0.0);
                // (a tower's platform goes through its shaft: it is the floor up there)
                self.a.fuell[t.nr(m, j)] = if drin && !self.dach_drin(&nah, ort) { was } else { Fuell::Leer };
            }
        }
        Some(nr)
    }

    /// a body turned about a wing's axis: its outline from below (radius, height over the building's floor), of n sides, the first to the front
    fn mantel(&mut self, i: usize, rolle: Rolle, bauart: Bauart, umriss: &[[f32; 2]], n: usize) -> Vec<usize> {
        let t = self.teile[i];
        let halb = core::f32::consts::PI / n as f32;
        // (as far inside of the round as outside)
        let k = if n <= 8 { 1.0 } else { 2.0 / (1.0 + 1.0 / cos(halb)) };
        let mut v = Vec::new();
        for w in umriss.windows(2) {
            let (a, e) = (w[0], w[1]);
            if (a[0] - e[0]).abs() + (a[1] - e[1]).abs() < 0.12 {
                continue;
            }
            for s in 0..n {
                let mitte = s as f32 * TAU / n as f32;
                let p = |r: f32, y: f32, dw: f32| { let q = r * k / cos(halb); let w = mitte + dw; let (x, z) = (q * sin(w), q * cos(w)); [t.x - t.hin.1 * x + t.hin.0 * z, y, t.z + t.hin.0 * x + t.hin.1 * z] };
                let aus = { let q = p(1.0, 0.0, 0.0); [q[0] - t.x, 0.0, q[2] - t.z] };
                // (steep ones look out, flat ones up)
                let auf = if (e[1] - a[1]).abs() < 1e-3 { 1.0 } else { (a[0] - e[0]) / (e[1] - a[1]).abs() };
                let hinaus = [aus[0], auf, aus[2]];
                let mut ecken = alloc::vec![p(a[0], a[1], -halb), p(a[0], a[1], halb)];
                if e[0] > 0.02 { ecken.extend([p(e[0], e[1], halb), p(e[0], e[1], -halb)]) } else { ecken.push([t.x, e[1], t.z]) }
                // (a cone that stands on its tip begins at its broad end)
                if a[0] < 0.02 {
                    ecken = alloc::vec![p(e[0], e[1], halb), p(e[0], e[1], -halb), [t.x, a[1], t.z]];
                }
                v.extend(self.flaeche(i, rolle, bauart, &ecken, hinaus, Fuell::Stoff));
            }
        }
        v
    }

    /// the outside of a wing
    fn aussen(&mut self, i: usize) {
        let t = self.teile[i];
        let (st, traufe) = (bauart(&t, self.h.art), t.ab + t.geschosse as f32 * hoehe(&t));
        let offen = core::mem::take(&mut self.offen[i]);
        match self.was[i] {
            Gestalt::Fehlt => {}
            Gestalt::Kasten | Gestalt::Kirche | Gestalt::Turm if self.was[i] != Gestalt::Turm || !t.hat(merkmal::RUND) => {
                let stock: Vec<f32> = (1..t.geschosse as usize).map(|g| g as f32 * hoehe(&t)).collect();
                let rundum = rundum(self.b, self.haus, i);
                let (brust, schaft) = (self.brust(i), self.was[i] == Gestalt::Turm);
                let hk = if schaft { self.schaft(i) } else { traufe };
                for (n, offen) in offen.iter().enumerate() {
                    let w = kirchenbau::wand(&t, n);
                    let quer = (n & 1 == 1) == t.laengs;
                    let h = t.dachhoch;
                    let oben = |a: f32| -> f32 {
                        let q = (a / w.halb).clamp(-1.0, 1.0);
                        match t.dach {
                            _ if h < 0.25 || t.dach == Dachform::Flach || schaft => brust,
                            Dachform::Pult => match n { 0 => 0.0, 1 => h * (0.5 - 0.5 * q), 2 => h, _ => h * (0.5 + 0.5 * q) },
                            Dachform::Shed if n & 1 == 1 => {
                                let je = 2.0 * w.halb / zaehne(&t) as f32;
                                // (from the front backwards)
                                let v = if n == 1 { w.halb - a } else { w.halb + a } / je;
                                h * ((v - v as usize as f32) / 0.88).min(1.0)
                            }
                            _ if quer && !rundum => h * giebel_an(t.dach, q.abs()),
                            _ => 0.0,
                        }
                    };
                    let knicke: Vec<f32> = (0..=40).map(|k| w.halb * (0.05 * k as f32 - 1.0)).collect();
                    // (down to the lowest gate's sill, where one lies lower than the floor)
                    let fuss = offen.iter().filter(|o| o.loch.was == Fuell::Tor).map(|o| o.loch.y[0]).fold(t.ab, f32::min);
                    let stock: Vec<f32> = if fuss < t.ab - 0.05 { stock.iter().map(|y| y + t.ab - fuss).chain([t.ab - fuss]).collect() } else { stock.clone() };
                    self.wand(i, st, &w, [if fuss < t.ab - 0.05 { fuss } else { t.ab }, hk], &stock, offen, &oben, &knicke);
                }
                if matches!(self.was[i], Gestalt::Kirche) && matches!(kirchenbau::teil(self.teile, i), Teil::Turm | Teil::Reiter) || self.was[i] == Gestalt::Turm {
                    self.helm(i, traufe);
                } else {
                    self.dach(i, traufe, rundum);
                }
            }
            Gestalt::Rund | Gestalt::Kirchrund | Gestalt::Turm => self.rund(i, st, traufe, &offen[0]),
            Gestalt::Dreh => self.dreh(i, st, traufe),
            Gestalt::Platte => self.platte(i, traufe),
            Gestalt::Decks => self.decks(i, st),
            Gestalt::Rang => self.rang(i, st, traufe),
            Gestalt::Mast => self.mast(i, st, traufe),
            Gestalt::Ruine => {
                let rest = ruinen::rest(self.h, self.teile, i);
                for s in &rest.seiten {
                    self.stehend(i, st, s, 0.0);
                }
            }
            Gestalt::Rohbau(s) => self.rohbau(i, s),
            _ => {}
        }
        self.offen[i] = offen;
        self.schornsteine(i, traufe);
    }

    /// how high the wall goes on over a flat roof
    fn brust(&self, i: usize) -> f32 {
        let t = &self.teile[i];
        let f = t.breit * t.tief;
        if t.dach != Dachform::Flach || self.was[i] != Gestalt::Kasten || f < 60.0 || t.ab > 0.1 { 0.0 } else if f > 900.0 { 0.65 } else { 0.50 }
    }

    /// what is left of a wall, what is laid of it
    fn stehend(&mut self, i: usize, st: Bauart, s: &ruinen::Seite, y0: f32) {
        let w = &s.wand;
        let hoch = s.linie.iter().map(|p| p[1]).fold(0.0, f32::max);
        if hoch < 0.2 || w.halb < 0.1 {
            return;
        }
        let v: Vec<Offen> = s.loecher.iter().map(|o| Offen::von(*o, Fuell::Leer)).collect();
        let oben = |a: f32| ruinen::an(&s.linie, a) - y0 - 0.01;
        self.wand(i, st, w, [y0, y0 + 0.01], &[], &v, &oben, &s.linie.iter().map(|p| p[0]).collect::<Vec<_>>());
    }

    fn rohbau(&mut self, i: usize, s: Stand) {
        let t = self.teile[i];
        for q in rohbau::waende(self.h.wurf, &t, s) {
            self.stehend(i, Bauart::Ziegel, &q, 0.0);
        }
        for (g, y) in rohbau::decken(&t, s).into_iter().enumerate() {
            let p = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|e| { let q = t.ecke(e.0, e.1); [q.0, y, q.1] });
            if let Some(n) = self.flaeche(i, Rolle::Decke, Bauart::Beton, &p, HOCH, Fuell::Stoff) {
                self.a.tafeln[n].geschoss = g as u8 + 1;
            }
        }
        for (p, u, o, dick) in rohbau::stuetzen(&t, s) {
            self.stuetze(i, p, [u, o], if dick { 0.20 } else { 0.05 }, if dick { Bauart::Beton } else { Bauart::Blech });
        }
    }

    /// a post at a place of the wing's frame (along its front, towards it), from .. to, half as thick
    pub fn stuetze(&mut self, i: usize, p: P, [u, o]: [f32; 2], halb: f32, st: Bauart) {
        let t = self.teile[i];
        if o - u < 0.1 {
            return;
        }
        // (a sheet lies in its outer face, that one looks to the front)
        let q = (p.0 + halb, p.1 + halb);
        let e = (t.x - t.hin.1 * q.0 + t.hin.0 * q.1, t.z + t.hin.0 * q.0 + t.hin.1 * q.1);
        let mut s = leer(Rolle::Stuetze, st, i, 0, [e.0, u, e.1], [t.hin.1, 0.0, -t.hin.0], HOCH);
        s.dick = [0.02, 2.0 * halb - 0.02];
        self.a.neu(s, &[0.0, 2.0 * halb], &linien(o - u, &[], self.je));
    }

    fn rund(&mut self, i: usize, st: Bauart, traufe: f32, vorn: &[Offen]) {
        let t = self.teile[i];
        let r = 0.5 * t.breit.min(t.tief);
        let kirche = self.was[i] == Gestalt::Kirchrund;
        let n = if kirche { kirchenbau::seiten(if matches!(self.h.art, Hausart::Kirche | Hausart::Kapelle | Hausart::Kloster) { Baustil::von(&t) } else { Baustil::Barock }) } else if r > 5.0 { 24 } else { 12 };
        let halb = core::f32::consts::PI / n as f32;
        let k = if kirche { 1.0 } else { 2.0 / (1.0 + 1.0 / cos(halb)) };
        let stock: Vec<f32> = (1..t.geschosse as usize).map(|g| g as f32 * hoehe(&t)).collect();
        // ---- windows on four sides, as broad as they are seen from the axis
        let mut fenster: Vec<(f32, f32, [f32; 2], Fuell)> = Vec::new();
        let p = Plan::von(self.h, self.teile, i);
        if !kirche && !matches!(p.art, Art::Ohne) && self.was[i] == Gestalt::Rund {
            let m = fassade::masse(p.art);
            for g in 0..t.geschosse as usize {
                let y = t.ab + g as f32 * p.hoch;
                if p.art == Art::Turm {
                    fenster.push((0.25 * TAU * (g % 4) as f32, 0.16 / r, [y + 0.35 * p.hoch, y + 0.35 * p.hoch + 1.0], Fuell::Scheibe));
                    continue;
                }
                let hw = (m.halb * m.feld).min(0.42 * r);
                fenster.extend((0..4).map(|q| (0.25 * TAU * q as f32, atan2(hw, r), [y + m.unten * p.hoch, y + m.oben * p.hoch], Fuell::Scheibe)));
            }
        }
        if self.was[i] == Gestalt::Turm {
            for (q, o) in oeffnungen(self.b, self.haus, i).iter().enumerate() {
                fenster.extend(o.iter().map(|o| (0.25 * TAU * q as f32, atan2(o.loch.x[1], r), o.loch.y, o.loch.was)));
            }
        }
        for s in 0..n {
            let w = kirchenbau::rundwand(&Trakt { breit: 2.0 * r * k, tief: 2.0 * r * k, ..t }, s, n);
            let mitte = s as f32 * TAU / n as f32;
            let mut v: Vec<Offen> = Vec::new();
            for (um, weit, y, was) in &fenster {
                // (its two edges in this side's own metres)
                let mut d = um - mitte;
                while d > 0.5 * TAU { d -= TAU; }
                while d < -0.5 * TAU { d += TAU; }
                let (a, e) = (d - weit, d + weit);
                if e > -halb && a < halb {
                    let an = |w: f32| { let w = w.clamp(-halb, halb); r * k * sin(w) / cos(w) };
                    v.push(Offen::gerade(Loch { was: *was, x: [an(a), an(e)], y: *y, tief: 0.0 }));
                }
            }
            if kirche {
                v.extend(kirchenbau::rundfenster(self.teile, i, s).filter(|_| !t.hat(merkmal::FENSTERLOS)).map(|o| Offen::von(o, Fuell::Scheibe)));
                if s == 0 && t.hat(merkmal::TUER) {
                    let halb = (0.72 * w.halb).clamp(0.55, 1.0);
                    v.push(Offen::von(Oeffnung { x: 0.0, halb, unten: 0.0, kaempfer: 2.15, form: Form::Rund }, Fuell::Tuer));
                }
            }
            // (a door the plan of rooms made: it looks to the front)
            if s == 0 {
                v.splice(0..0, vorn.iter().filter(|o| o.neu).copied());
            }
            let hk = if self.was[i] == Gestalt::Turm { self.schaft(i) } else { traufe };
            self.wand(i, st, &w, [t.ab, hk], &stock, &v, &|_| 0.0, &[0.0]);
        }
        // ---- its roof
        let h = t.dachhoch;
        if self.was[i] == Gestalt::Turm {
            return self.helm(i, traufe);
        }
        let holz = if st == Bauart::Beton || st == Bauart::Blech { st } else { Bauart::Holz };
        match t.dach {
            Dachform::Ohne => {}
            Dachform::Kuppel => self.kuppel(i, holz, traufe + 0.12, 1.02 * r, h - 0.12, if r > 6.0 { 24 } else { n.min(16) }),
            Dachform::Flach | Dachform::Shed | Dachform::Pult | Dachform::Tonne => { self.mantel(i, Rolle::Dach, Bauart::Beton, &[[r, traufe + 0.05], [0.0, traufe + 0.05 + 0.10 * r]], n); }
            // (its eaves stand over a little, lower than the wall's top)
            _ => { let u = if kirche { 0.0 } else { -0.25 + 0.35 * (h + 0.25) / (r + 0.35) }; self.mantel(i, Rolle::Dach, holz, &[[r, traufe + u], [0.0, traufe + h]], n.min(16)); }
        }
    }

    /// a dome over a circle: a half ball, an onion where it is higher
    fn kuppel(&mut self, i: usize, st: Bauart, y: f32, r: f32, h: f32, n: usize) {
        self.mantel(i, Rolle::Dach, st, &kuppelzug(y, r, h), if h.max(0.2) > 1.55 * r { n.min(8) } else { n });
    }

    /// a tower's roof
    fn helm(&mut self, i: usize, traufe: f32) {
        let t = self.teile[i];
        let (a, h) = (0.5 * t.breit.min(t.tief), t.dachhoch);
        let rund = t.hat(merkmal::RUND);
        let st = if t.fassade == Fassade::Beton { Bauart::Beton } else { Bauart::Holz };
        let n = if rund { 12 } else { 4 };
        if self.was[i] == Gestalt::Turm {
            return self.turmdach(i, traufe, st);
        }
        if kirchenbau::helm(&t) == Helm::Sattel {
            return self.dach(i, traufe, false);
        }
        if h < 0.3 || matches!(t.dach, Dachform::Flach | Dachform::Ohne | Dachform::Pult) {
            let e = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|e| { let q = t.ecke(e.0, e.1); [q.0, traufe + 0.08, q.1] });
            if rund { self.mantel(i, Rolle::Dach, Bauart::Beton, &[[a, traufe], [0.0, traufe + 0.1]], n); } else { self.flaeche(i, Rolle::Dach, Bauart::Beton, &e, HOCH, Fuell::Stoff); }
            return;
        }
        // (the bells' ceiling: what is round or has eight sides stands on it)
        if kirchenbau::teil(self.teile, i) != Teil::Reiter {
            let e = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|e| { let q = t.ecke(e.0, e.1); [q.0, traufe, q.1] });
            self.flaeche(i, Rolle::Decke, Bauart::Holz, &e, HOCH, Fuell::Stoff);
        }
        let spitz = kirchenbau::helm(&t) == Helm::Achteck || kirchenbau::teil(self.teile, i) == Teil::Reiter;
        if t.dach == Dachform::Kuppel && !rund {
            self.mantel(i, Rolle::Dach, st, &haubenzug(traufe, a, h), 8);
        } else if t.dach == Dachform::Kuppel {
            self.kuppel(i, st, traufe, a, h, n.max(8));
        } else if spitz {
            // (from the square to eight sides: its foot covers the corners)
            self.mantel(i, Rolle::Dach, st, &[[0.93 * a, traufe + 0.045 * h], [0.0, traufe + h]], 8);
        } else {
            // (its foot runs out flatter over the cornice: kirche.rs `dachlinie`)
            let x = (0.10 * a).clamp(0.15, 0.6);
            let s = (0.8 * h / a).min(0.62);
            self.mantel(i, Rolle::Dach, st, &[[a, traufe + 0.02 + 0.42 * s], [a - x, traufe + 0.02 + (0.42 + x) * s], [0.0, traufe + h]], n);
        }
    }

    /// where the shaft of a tower that is no church's ends
    fn schaft(&self, i: usize) -> f32 {
        schaft(self.h, &self.teile[i])
    }

    /// what is on the shaft of such a tower: a floor, a parapet or a gallery that stands out, its roof
    fn turmdach(&mut self, i: usize, traufe: f32, st: Bauart) {
        let t = self.teile[i];
        let (a, spitze) = (0.5 * t.breit.min(t.tief), traufe + t.dachhoch);
        let n = if t.hat(merkmal::RUND) { 12 } else { 4 };
        let hk = self.schaft(i);
        let boden = |x: &mut Bau, y: f32, a: f32| { let q = x.mantel(i, Rolle::Decke, if st == Bauart::Beton { st } else { Bauart::Holz }, &[[a, y], [0.0, y]], n); for q in q { x.a.tafeln[q].geschoss = t.geschosse; } };
        // (from .. to of its roof: height, how far out)
        let (y, b) = if self.h.art == Hausart::Aussichtsturm {
            if t.dach == Dachform::Ohne {
                return;
            }
            self.mantel(i, Rolle::Aussen, bauart(&t, self.h.art), &[[0.42 * a, hk], [0.42 * a, traufe]], n);
            for k in 0..4 {
                let w = (k as f32 + 0.5) * 0.25 * TAU;
                let r = if n == 4 { 1.4142 * (a - 0.14) } else { a - 0.12 };
                self.stuetze(i, (r * sin(w), r * cos(w)), [hk, traufe], 0.10, Bauart::Holz);
            }
            // (a beam round their heads)
            self.mantel(i, Rolle::Aussen, Bauart::Holz, &[[a - 0.05, traufe - 0.35], [a - 0.05, traufe - 0.10]], n);
            (traufe - 0.10, a + 0.85)
        } else {
            match turmform(self.h, &t).0 {
                0 => {
                    boden(self, hk + 0.12, a);
                    self.mantel(i, Rolle::Aussen, bauart(&t, self.h.art), &[[a + 0.42, hk], [a + 0.42, hk + 0.95]], n);
                    if t.dach == Dachform::Ohne {
                        return;
                    }
                    (hk + 0.35, a - 0.30)
                }
                1 => (traufe - 0.12, a + 0.42),
                _ => {
                    boden(self, hk, a);
                    self.mantel(i, Rolle::Aussen, Bauart::Holz, &[[a + 0.62, hk], [a + 0.62, traufe]], n);
                    (traufe - 0.14, a + 0.95)
                }
            }
        };
        if spitze - y < 0.4 {
            boden(self, traufe, a);
        } else if t.dach == Dachform::Kuppel {
            self.kuppel(i, st, y, b, spitze - y, n.max(8));
        } else {
            self.mantel(i, Rolle::Dach, st, &[[b, y], [0.80 * b, y + 0.15 * (spitze - y)], [0.0, spitze]], n);
        }
    }

    /// a stadium's stand: its steps as a slope, its back, its ends, the roof over the upper rows
    fn rang(&mut self, i: usize, st: Bauart, h: f32) {
        let t = self.teile[i];
        let (a, b) = (0.5 * t.breit, 0.5 * t.tief);
        let ort = |u: f32, y: f32, v: f32| [t.x - t.hin.1 * u + t.hin.0 * v, y, t.z + t.hin.0 * u + t.hin.1 * v];
        self.wand(i, st, &kirchenbau::wand(&t, 2), [0.0, h], &[], &[], &|_| 0.0, &[0.0]);
        for n in [1usize, 3] {
            let w = kirchenbau::wand(&t, n);
            let hoch = |a: f32| { let v = if n == 1 { a } else { -a }; (1.0 + (h - 2.6) * ((b - v) / (1.72 * b)).clamp(0.0, 1.0)) - 0.5 };
            self.wand(i, st, &w, [0.0, 0.5], &[], &[], &hoch, &[-b, b]);
        }
        self.flaeche(i, Rolle::Decke, Bauart::Beton, &[ort(-a, 1.0, b), ort(a, 1.0, b), ort(a, h - 1.6, -0.72 * b), ort(-a, h - 1.6, -0.72 * b)], HOCH, Fuell::Stoff);
        self.flaeche(i, Rolle::Dach, Bauart::Blech, &[ort(-a, h + 3.5, -b), ort(a, h + 3.5, -b), ort(a, h + 5.1, 0.55 * b), ort(-a, h + 5.1, 0.55 * b)], HOCH, Fuell::Stoff);
        let zahl = ((2.0 * a / 9.0) as usize).max(1);
        for k in 0..=zahl {
            self.stuetze(i, ((k as f32 / zahl as f32 * 2.0 - 1.0) * (a - 0.4), 0.3 - b), [h, h + 3.4], 0.25, Bauart::Beton);
        }
    }

    /// four legs; under a pit's trestle its hall, on a crane's portal the cabin
    fn mast(&mut self, i: usize, st: Bauart, traufe: f32) {
        let t = self.teile[i];
        let (a, b) = (0.5 * t.breit, 0.5 * t.tief);
        let kran = self.h.art == Hausart::Kran;
        if kran && i > 0 {
            return;
        }
        let hoch = if kran { 9.0 } else { traufe };
        for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let k = if kran { 0.9 } else if self.h.art == Hausart::Foerderturm { 0.5 } else { 0.8 };
            self.stuetze(i, (x * k * a, z * k * b), [t.ab, hoch], if kran { 0.3 } else { 0.15 }, Bauart::Blech);
        }
        if self.h.art == Hausart::Foerderturm && i == 0 {
            let offen = oeffnungen(self.b, self.haus, i);
            for (n, o) in offen.iter().enumerate() {
                self.wand(i, st, &kirchenbau::wand(&t, n), [0.0, 7.0], &[], o, &|_| 0.0, &[0.0]);
            }
            let e = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|e| { let q = t.ecke(e.0, e.1); [q.0, 7.0, q.1] });
            self.flaeche(i, Rolle::Dach, Bauart::Blech, &e, HOCH, Fuell::Stoff);
        }
        if kran {
            let ort = |u: f32, y: f32, v: f32| [t.x - t.hin.1 * u + t.hin.0 * v, y, t.z + t.hin.0 * u + t.hin.1 * v];
            self.flaeche(i, Rolle::Decke, Bauart::Blech, &[ort(-2.4, 9.9, 2.4), ort(2.4, 9.9, 2.4), ort(2.4, 9.9, -2.4), ort(-2.4, 9.9, -2.4)], HOCH, Fuell::Stoff);
        }
    }

    /// a wing's roof over its four walls
    fn dach(&mut self, i: usize, y: f32, rundum: bool) {
        let t = self.teile[i];
        let h = t.dachhoch;
        let (la, lb) = if t.laengs { (0.5 * t.breit, 0.5 * t.tief) } else { (0.5 * t.tief, 0.5 * t.breit) };
        let ort = |u: f32, y: f32, v: f32| [t.x - t.hin.1 * u + t.hin.0 * v, y, t.z + t.hin.0 * u + t.hin.1 * v];
        // (along the ridge, across it)
        let p = |a: f32, y: f32, b: f32| if t.laengs { ort(a, y, b) } else { ort(b, y, a) };
        let st = bauart(&t, self.h.art);
        let halle = t.geschosse <= 1 && t.breit * t.tief > 220.0 && !matches!(self.was[i], Gestalt::Kirche);
        let glas = st == Bauart::Glasbau && self.h.art == Hausart::Gewaechshaus;
        let stoff = if glas { Bauart::Glasbau } else if st == Bauart::Blech || halle || matches!(t.dach, Dachform::Tonne | Dachform::Shed) { Bauart::Blech } else { Bauart::Holz };
        let f = if glas { Fuell::Scheibe } else { Fuell::Stoff };
        if t.dach == Dachform::Ohne {
            return;
        }
        if t.dach == Dachform::Flach || h < 0.25 {
            // (a small one is a slab that stands over its walls)
            let (y, ein) = if self.brust(i) > 0.0 { (y + 0.08, 0.10) } else { (y + 0.14, 0.0) };
            let (la, lb) = (la - ein, lb - ein);
            let e = [p(-la, y, lb), p(la, y, lb), p(la, y, -lb), p(-la, y, -lb)];
            let stoff = if glas { Bauart::Glasbau } else if st == Bauart::Blech { st } else if st == Bauart::Holz || st == Bauart::Leicht { Bauart::Holz } else { Bauart::Beton };
            self.flaeche(i, Rolle::Dach, stoff, &e, HOCH, f);
            return;
        }
        let mut hang = |e: &[[f32; 3]]| { self.flaeche(i, Rolle::Dach, stoff, e, HOCH, f); };
        for s in [1.0f32, -1.0] {
            match t.dach {
                Dachform::Sattel => hang(&[p(-la, y, s * lb), p(la, y, s * lb), p(la, y + h, 0.0), p(-la, y + h, 0.0)]),
                Dachform::Krueppelwalm => {
                    let (hk, bk) = (0.58 * h, 0.42 * lb);
                    let ein = (0.42 * lb * 0.8).min(0.45 * la);
                    hang(&[p(-la, y, s * lb), p(la, y, s * lb), p(la, y + hk, s * bk), p(la - ein, y + h, 0.0), p(ein - la, y + h, 0.0), p(-la, y + hk, s * bk)]);
                    hang(&[p(s * la, y + hk, -bk), p(s * la, y + hk, bk), p(s * (la - ein), y + h, 0.0)]);
                }
                Dachform::Walm | Dachform::Zelt => {
                    let ein = if t.dach == Dachform::Zelt { la } else { (lb * 0.92).min(la) };
                    if la - ein > 0.02 { hang(&[p(-la, y, s * lb), p(la, y, s * lb), p(la - ein, y + h, 0.0), p(ein - la, y + h, 0.0)]) } else { hang(&[p(-la, y, s * lb), p(la, y, s * lb), p(0.0, y + h, 0.0)]) }
                    hang(&[p(s * la, y, -lb), p(s * la, y, lb), p(s * (la - ein), y + h, 0.0)]);
                }
                Dachform::Mansarde => {
                    let (bk, hk) = (0.70 * lb, 0.68 * h);
                    let ea = if rundum { 0.30 * lb } else { 0.0 };
                    hang(&[p(-la, y, s * lb), p(la, y, s * lb), p(la - ea, y + hk, s * bk), p(ea - la, y + hk, s * bk)]);
                    if rundum {
                        let ein = (la - ea).min(bk);
                        hang(&[p(s * la, y, -lb), p(s * la, y, lb), p(s * (la - ea), y + hk, bk), p(s * (la - ea), y + hk, -bk)]);
                        if la - ea - ein > 0.02 { hang(&[p(ea - la, y + hk, s * bk), p(la - ea, y + hk, s * bk), p(la - ea - ein, y + h, 0.0), p(ea + ein - la, y + h, 0.0)]) } else { hang(&[p(ea - la, y + hk, s * bk), p(la - ea, y + hk, s * bk), p(0.0, y + h, 0.0)]) }
                        hang(&[p(s * (la - ea), y + hk, -bk), p(s * (la - ea), y + hk, bk), p(s * (la - ea - ein), y + h, 0.0)]);
                    } else {
                        hang(&[p(-la, y + hk, s * bk), p(la, y + hk, s * bk), p(la, y + h, 0.0), p(-la, y + h, 0.0)]);
                    }
                }
                Dachform::Tonne => {
                    for w in giebel(Dachform::Tonne).windows(2) {
                        let (a, e) = (w[0], w[1]);
                        hang(&[p(-la, y + a.1 * h, s * a.0 * lb), p(la, y + a.1 * h, s * a.0 * lb), p(la, y + e.1 * h, s * e.0 * lb), p(-la, y + e.1 * h, s * e.0 * lb)]);
                    }
                }
                _ => {}
            }
        }
        let (a, b) = (0.5 * t.breit, 0.5 * t.tief);
        match t.dach {
            Dachform::Pult => hang(&[ort(-a, y, b), ort(a, y, b), ort(a, y + h, -b), ort(-a, y + h, -b)]),
            Dachform::Shed => {
                let n = zaehne(&t);
                let je = 2.0 * b / n as f32;
                for k in 0..n {
                    let (v, z) = (b - k as f32 * je, b - (k + 1) as f32 * je);
                    hang(&[ort(-a, y, v), ort(a, y, v), ort(a, y + h, z + 0.12 * je), ort(-a, y + h, z + 0.12 * je)]);
                }
                for k in 0..n {
                    let z = b - (k + 1) as f32 * je;
                    self.flaeche(i, Rolle::Dach, Bauart::Glasbau, &[ort(a, y, z), ort(-a, y, z), ort(-a, y + h, z + 0.12 * je), ort(a, y + h, z + 0.12 * je)], [-t.hin.0, 0.2, -t.hin.1], Fuell::Scheibe);
                }
            }
            Dachform::Kuppel => {
                if let Some(q) = self.flaeche(i, Rolle::Decke, Bauart::Holz, &[ort(-a, y, b), ort(a, y, b), ort(a, y, -b), ort(-a, y, -b)], HOCH, Fuell::Stoff) {
                    self.a.tafeln[q].geschoss = t.geschosse;
                }
                self.kuppel(i, stoff, y + 0.10, a.min(b), h, 12);
            }
            _ => {}
        }
    }

    /// chimneys, silos, tanks, cooling towers, mills, water towers: their picture's outline (sonder.rs, turm.rs `wasserturm`)
    fn dreh(&mut self, i: usize, st: Bauart, y1: f32) {
        use Hausart as H;
        let t = self.teile[i];
        let (r, h) = (0.5 * t.breit.min(t.tief), y1 - t.ab);
        let n = if r > 9.0 { 24 } else if r > 4.5 { 16 } else { 12 };
        let blech = if st == Bauart::Glasbau { Bauart::Blech } else { st };
        let mut mantel: Vec<[f32; 2]> = Vec::new();
        let mut dach: Vec<[f32; 2]> = Vec::new();
        match self.h.art {
            H::Kuehlturm => {
                let form = |q: f32| { let w = (q - 0.78) / 0.78; [r * (0.60 + 0.40 * w * w), h * (0.07 + 0.93 * q)] };
                mantel.extend((0..=6).map(|k| form(k as f32 / 6.0)));
            }
            H::Schlot => {
                let oben = if h > 90.0 { 0.72 } else { 0.66 };
                mantel.extend([[r, 0.0], [r * oben, h]]);
            }
            H::Gasometer => {
                let hh = h * (0.45 + 0.5 * fassade::wuerfel(self.h.wurf, 3));
                mantel.extend([[0.94 * r, 0.0], [0.94 * r, 0.5 * hh], [0.92 * r, 0.5 * hh + 0.01], [0.92 * r, hh]]);
                dach.extend([[0.92 * r, hh], [0.60 * r, hh + 0.10 * r], [0.0, hh + 0.15 * r]]);
            }
            H::Windrad => mantel.extend([[r, 0.0], [0.86 * r, 0.4 * h], [0.55 * r, h]]),
            H::Windmuehle => {
                mantel.extend([[r, 0.0], [0.66 * r, h]]);
                dach.extend([[0.73 * r, h], [0.72 * r, h + 0.8], [0.60 * r, h + 1.7], [0.36 * r, h + 2.5], [0.0, h + 2.9]]);
            }
            H::Wasserturm => {
                let (u, m) = (0.60 * h, 0.72 * h);
                mantel.extend([[0.76 * r, 0.0], [0.66 * r, u], [r, m], [r, h]]);
                let d = t.dachhoch;
                dach.extend([[r, h - 0.14 + 0.42 * (0.62 * d + 0.14) / (0.38 * r + 0.42)], [0.62 * r, h + 0.62 * d], [0.24 * r, h + 0.92 * d], [0.0, h + 0.98 * d]]);
            }
            _ => {
                mantel.extend([[r, 0.0], [r, h]]);
                if self.h.art == H::Biogas {
                    let y = t.dachhoch.max(0.3 * r);
                    dach.extend((0..=6).map(|k| { let w = k as f32 * 0.25 * TAU / 6.0; [(r + 0.08) * cos(w).max(0.0), h + y * sin(w)] }));
                } else if t.dach == Dachform::Kuppel && t.dachhoch > 0.3 {
                    let y = t.dachhoch;
                    dach.extend([[r, h], [0.92 * r, h + 0.38 * y], [0.70 * r, h + 0.71 * y], [0.38 * r, h + 0.92 * y], [0.0, h + y]]);
                } else {
                    dach.extend([[r, h], [0.0, h + 0.08 * r]]);
                }
            }
        }
        let auf = |v: Vec<[f32; 2]>| v.into_iter().map(|p| [p[0], p[1] + t.ab]).collect::<Vec<_>>();
        let waende = self.mantel(i, Rolle::Aussen, blech, &auf(mantel), n);
        // (a mill's, a water tower's door looks to the front)
        if matches!(self.h.art, H::Windmuehle | H::Wasserturm | H::Windrad) {
            if let Some(&w) = waende.first() {
                self.a.tafeln[w].geschoss = 0;
                let q = self.a.tafeln[w];
                let mitte = 0.5 * self.a.linien_x(&q)[q.nu()];
                // (a mill's wall leans: a head has to pass under it)
                let hoch = if self.h.art == H::Windmuehle { 2.25 } else { 1.95 };
                let o = Offen::gerade(Loch { was: Fuell::Tuer, x: [mitte - 0.52, mitte + 0.52], y: [0.0, hoch], tief: 0.0 });
                for j in 0..q.nv() {
                    for m in 0..q.nu() {
                        let [x, y] = self.a.mitte(&q, m, j);
                        if o.darin(x, y) && self.a.fuell[q.nr(m, j)] == Fuell::Stoff {
                            self.a.fuell[q.nr(m, j)] = Fuell::Tuer;
                        }
                    }
                }
                self.tuer(w, &o, 0.0, 0.0);
            }
        }
        let stoff = if blech == Bauart::Blech || blech == Bauart::Beton { blech } else { Bauart::Holz };
        self.mantel(i, Rolle::Dach, stoff, &auf(dach), n);
    }

    /// a roof on posts: over pumps, over a platform; a tower of timber
    fn platte(&mut self, i: usize, traufe: f32) {
        let t = self.teile[i];
        let (a, b) = (0.5 * t.breit, 0.5 * t.tief);
        match self.h.art {
            Hausart::Tankstelle => {
                for x in [-0.66f32, 0.0, 0.66] {
                    for z in [-0.45f32, 0.45] {
                        self.stuetze(i, (x * a, z * b), [0.0, t.ab], 0.14, Bauart::Blech);
                    }
                }
                let e = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|e| { let q = t.ecke(e.0, e.1); [q.0, t.ab + 0.9, q.1] });
                if let Some(n) = self.flaeche(i, Rolle::Dach, Bauart::Blech, &e, HOCH, Fuell::Stoff) {
                    self.a.tafeln[n].dick = [0.05, 0.85];
                }
            }
            Hausart::Bahnsteigdach => {
                // (two wings that rise from a row of posts)
                let ort = |u: f32, y: f32, v: f32| [t.x - t.hin.1 * u + t.hin.0 * v, y, t.z + t.hin.0 * u + t.hin.1 * v];
                for x in [-0.66f32, 0.0, 0.66] {
                    self.stuetze(i, (x * a, 0.0), [0.0, 3.6], 0.13, Bauart::Blech);
                }
                for s in [1.0f32, -1.0] {
                    self.flaeche(i, Rolle::Dach, Bauart::Blech, &[ort(-a, 3.7, 0.0), ort(a, 3.7, 0.0), ort(a, 4.15, s * b), ort(-a, 4.15, s * b)], HOCH, Fuell::Stoff);
                }
            }
            _ => {
                if t.ab < 0.05 {
                    // (a tower of beams: its four legs, a landing at each storey)
                    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        self.stuetze(i, (x * 1.15 * a, z * 1.15 * b), [0.0, traufe], 0.17, Bauart::Holz);
                    }
                    if t.dach != Dachform::Ohne {
                        self.mantel(i, Rolle::Dach, Bauart::Holz, &[[a + 1.4, traufe], [0.0, traufe + t.dachhoch]], 4);
                    }
                } else {
                    // (its platform, open where the stairs come up)
                    let loecher = if self.was[0] == Gestalt::Platte { super::raeume::turmloch(&self.teile[0], t.ab + 0.4) } else { Vec::new() };
                    let lx: Vec<f32> = loecher.iter().flat_map(|q| [a - q.von.0, a - q.bis.0]).collect();
                    let ly: Vec<f32> = loecher.iter().flat_map(|q| [b - q.von.1, b - q.bis.1]).collect();
                    let (lx, ly) = (linien(2.0 * a, &lx, self.je), linien(2.0 * b, &ly, self.je));
                    let e = t.ecke(1.0, 1.0);
                    let n = self.a.neu(leer(Rolle::Decke, Bauart::Holz, i, 0, [e.0, t.ab + 0.4, e.1], [t.hin.1, 0.0, -t.hin.0], [-t.hin.0, 0.0, -t.hin.1]), &lx, &ly);
                    let q = self.a.tafeln[n];
                    for j in 0..q.nv() {
                        for m in 0..q.nu() {
                            let p = self.a.mitte(&q, m, j);
                            if loecher.iter().any(|l| l.hat((a - p[0], b - p[1]), 0.0)) {
                                self.a.fuell[q.nr(m, j)] = Fuell::Leer;
                            }
                        }
                    }
                }
            }
        }
    }

    /// a car park's decks on their columns, a rail wall round each
    fn decks(&mut self, i: usize, st: Bauart) {
        let t = self.teile[i];
        let (a, b, h) = (0.5 * t.breit, 0.5 * t.tief, hoehe(&t));
        let (n, m) = (((2.0 * a / 7.5) as usize).max(1), ((2.0 * b / 7.5) as usize).max(1));
        for g in 1..=t.geschosse as usize {
            let y = t.ab + g as f32 * h;
            let e = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|e| { let q = t.ecke(e.0, e.1); [q.0, y, q.1] });
            if let Some(q) = self.flaeche(i, if g == t.geschosse as usize { Rolle::Dach } else { Rolle::Decke }, Bauart::Beton, &e, HOCH, Fuell::Stoff) {
                self.a.tafeln[q].geschoss = g as u8;
                self.a.tafeln[q].dick = [0.05, 0.30];
            }
            for x in 0..=n {
                for z in 0..=m {
                    self.stuetze(i, ((x as f32 / n as f32 * 2.0 - 1.0) * (a - 0.35), (z as f32 / m as f32 * 2.0 - 1.0) * (b - 0.35)), [y - h, y - 0.35], 0.22, Bauart::Beton);
                }
            }
        }
        for n in 0..4 {
            let w = kirchenbau::wand(&t, n);
            for g in 1..=t.geschosse as usize {
                let y = t.ab + g as f32 * h;
                self.wand(i, st, &w, [y - 0.35, y + 1.0], &[], &[], &|_| 0.0, &[0.0]);
            }
        }
    }

    /// its chimneys: what of them stands over the roof
    fn schornsteine(&mut self, i: usize, traufe: f32) {
        let t = self.teile[i];
        if !matches!(self.was[i], Gestalt::Kasten) {
            return;
        }
        for s in fassade::schornsteine(&t, haus_wurf(self.h, i)) {
            // (along the ridge, across it: Rahmen::laengs)
            let (q, u) = if t.laengs { ((s.a, s.b), (-t.hin.1, t.hin.0)) } else { ((-s.b, s.a), t.hin) };
            let m = (t.x - t.hin.1 * q.0 + t.hin.0 * q.1, t.z + t.hin.0 * q.0 + t.hin.1 * q.1);
            // (it lies in one of its broad faces: u x up looks out)
            let aus = (-u.1, u.0);
            let e = (m.0 - u.0 * s.halb[0] + aus.0 * s.halb[1], m.1 - u.1 * s.halb[0] + aus.1 * s.halb[1]);
            let (y0, y1) = (traufe + s.fuss, traufe + t.dachhoch + 0.55 + s.mehr);
            let mut k = leer(Rolle::Kamin, Bauart::Ziegel, i, t.geschosse as usize, [e.0, y0, e.1], [u.0, 0.0, u.1], HOCH);
            k.dick = [0.03, 2.0 * s.halb[1] - 0.03];
            let mitte = [m.0, 0.5 * (y0 + y1), m.1];
            if !self.dach_drin(&self.nahe(i, (mitte[0], mitte[2]), 0.0), mitte) {
                self.a.neu(k, &linien(2.0 * s.halb[0], &[], self.je), &linien(y1 - y0, &[], self.je));
            }
        }
    }
}

/// how many teeth a sawtooth roof has
fn zaehne(t: &Trakt) -> usize {
    ((t.tief / 7.0) as usize).max(1)
}

/// a mansard that runs all round: both its ends stand free, it is long enough; then it has no gables
pub fn rundum(b: &Bestand, haus: usize, i: usize) -> bool {
    let h = &b.haeuser[haus];
    let teile = b.teile(h);
    let t = &teile[i];
    let (la, lb) = if t.laengs { (0.5 * t.breit, 0.5 * t.tief) } else { (0.5 * t.tief, 0.5 * t.breit) };
    if t.dach != Dachform::Mansarde || la <= 0.8 * lb {
        return false;
    }
    let null = b.lage.null(haus);
    let y1 = null + t.ab + t.geschosse as f32 * hoehe(t);
    (0..4).filter(|n| (n & 1 == 1) == t.laengs).all(|n| {
        let w = kirchenbau::wand(t, n);
        let d = fassade::davor(w.halb, null + t.ab, &|a, weit| { let q = w.ort(a, weit); lage::davor(b, haus, i, q.0, q.1) });
        let p = w.ort(0.0, 0.3);
        d.lo < y1 - 0.4 && !teile.iter().enumerate().any(|(k, q)| k != i && (q.ab > 2.0) != (t.ab > 2.0) && (q.traufe() - t.traufe()).abs() < 0.3 && { let (u, v) = q.innen(p.0, p.1); u.abs() < 0.5 * q.breit && v.abs() < 0.5 * q.tief })
    })
}

/// which tile carries which: floors on the walls and posts under them, roofs on walls or on the roof below them, a chimney on the roof, a wall that begins
/// on another wing on what is under it
fn tragende(a: &Aufbau, je: f32) -> Vec<[u32; 2]> {
    let mut v = Vec::new();
    // (each sheet's box)
    let kasten: Vec<[[f32; 3]; 2]> = a.tafeln.iter().map(|t| {
        let (l, h) = (a.linien_x(t)[t.nu()], a.linien_y(t)[t.nv()]);
        let e = [t.ort(0.0, 0.0, 0.0), t.ort(l, 0.0, 0.0), t.ort(0.0, h, 0.0), t.ort(l, h, 0.0)];
        [[0, 1, 2].map(|k| e.iter().map(|p| p[k]).fold(f32::MAX, f32::min)), [0, 1, 2].map(|k| e.iter().map(|p| p[k]).fold(f32::MIN, f32::max))]
    }).collect();
    // (what finds nothing below it leans on whatever touches it, a chimney beside a hip on the nearest slope: the second try)
    for (n, t, not) in a.tafeln.iter().enumerate().flat_map(|(n, t)| [(n, t, false), (n, t, true)]) {
        let (nu, nv) = (t.nu(), t.nv());
        let bis = t.erste + (nu * nv) as u32;
        if not && (!matches!(t.rolle, Rolle::Dach | Rolle::Decke | Rolle::Kamin) || v.iter().rev().take_while(|s: &&[u32; 2]| s[0] >= t.erste).any(|s| s[0] < bis)) {
            continue;
        }
        let wand = matches!(t.rolle, Rolle::Aussen | Rolle::Innen);
        // (a wall on the ground carries itself)
        let boden = matches!(t.rolle, Rolle::Aussen | Rolle::Innen | Rolle::Stuetze) && kasten[n][0][1] < 0.05;
        // (a landing hangs on the legs beside it)
        let haengt = if not && t.rolle == Rolle::Decke { 3.6 } else { 0.0 };
        let nah: Vec<usize> = (0..a.tafeln.len()).filter(|&m| {
            let w = &a.tafeln[m];
            let traegt = match t.rolle {
                Rolle::Decke if not => w.trakt != t.trakt && matches!(w.rolle, Rolle::Dach | Rolle::Decke) || matches!(w.rolle, Rolle::Aussen | Rolle::Stuetze),
                Rolle::Decke => matches!(w.rolle, Rolle::Aussen | Rolle::Stuetze) || w.rolle == Rolle::Innen && w.bauart != Bauart::Leicht,
                Rolle::Dach => matches!(w.rolle, Rolle::Aussen | Rolle::Stuetze | Rolle::Dach | Rolle::Decke) || w.rolle == Rolle::Innen && w.bauart != Bauart::Leicht,
                Rolle::Kamin => w.rolle == Rolle::Dach,
                _ => matches!(w.rolle, Rolle::Aussen | Rolle::Decke | Rolle::Dach) || w.rolle == Rolle::Innen && w.bauart != Bauart::Leicht,
            };
            m != n && traegt && !(wand && w.rolle == Rolle::Aussen && w.trakt == t.trakt) && (0..3).all(|k| kasten[m][0][k] < kasten[n][1][k] + je + 0.3 + if k != 1 { haengt } else { 0.0 } && kasten[m][1][k] > kasten[n][0][k] - je - if k != 1 { 0.3 + haengt } else if not && t.rolle == Rolle::Kamin { 9.0 } else { 1.5 }) && (kasten[m][0][1] < kasten[n][0][1] - 0.01 || t.rolle == Rolle::Kamin || not)
        }).collect();
        let innen = nah.iter().any(|m| matches!(a.tafeln[*m].rolle, Rolle::Stuetze | Rolle::Innen));
        if nah.is_empty() || boden && wand && !(0..nu * nv).any(|k| k >= nu && a.fuell[t.erste as usize + k] != Fuell::Leer && a.fuell[t.erste as usize + k - nu] == Fuell::Leer) {
            continue;
        }
        for j in 0..nv {
            for i in 0..nu {
                let nr = t.nr(i, j);
                if a.fuell[nr] == Fuell::Leer {
                    continue;
                }
                let fehlt = |di: i32, dj: i32| { let (p, q) = (i as i32 + di, j as i32 + dj); p < 0 || q < 0 || p >= nu as i32 || q >= nv as i32 || a.fuell[t.nr(p as usize, q as usize)] == Fuell::Leer };
                let suche = match t.rolle {
                    Rolle::Decke => true,
                    Rolle::Dach => innen || fehlt(-1, 0) || fehlt(1, 0) || fehlt(0, -1) || fehlt(0, 1),
                    _ => fehlt(0, -1) && !(boden && j == 0),
                };
                if !suche {
                    continue;
                }
                let m = a.mitte(t, i, j);
                let ort = t.ort(m[0], m[1], 0.0);
                let mut dach: Option<(f32, u32)> = None;
                for &w in &nah {
                    let w = &a.tafeln[w];
                    let (lx, ly) = (a.linien_x(w), a.linien_y(w));
                    let (lang, hoch) = (lx[lx.len() - 1], ly[ly.len() - 1]);
                    let [x, y, tief] = w.darin(ort);
                    let dick = w.dick[0] + w.dick[1];
                    if w.v[1] > 0.99 {
                        // ---- on a wall, a post: it stands under it (a tile's middle lies half a tile beside it)
                        if tief < -0.55 * je - 0.05 - haengt || tief > dick + 0.55 * je + 0.05 + haengt || x < -0.6 * je - haengt || x > lang + 0.6 * je + haengt || y < 0.2 || y > hoch + 0.6 * je + if t.rolle == Rolle::Dach || not { 1.2 } else { 0.45 } {
                            continue;
                        }
                        let unter = if t.v[1] > 0.99 { 0.5 * (a.linien_y(t)[j + 1] - a.linien_y(t)[j]) + 0.1 } else { 0.3 };
                        if let Some((p, q)) = a.kachel(w, x.clamp(0.01, lang - 0.01), (y - unter).clamp(0.01, hoch - 0.01)) {
                            if a.fuell[w.nr(p, q)] != Fuell::Leer {
                                v.push([nr as u32, w.nr(p, q) as u32]);
                            }
                        }
                    } else if not || !matches!(t.rolle, Rolle::Decke) {
                        // ---- on a roof, a floor: the nearest tile that lies lower
                        // (a chimney's foot is under the roof, beside a hip over it)
                        let kamin = t.rolle == Rolle::Kamin && not;
                        if tief.abs() > 0.9 * je + if kamin { 9.0 } else { 0.5 } || x < -je || y < -je || x > lang + je || y > hoch + je {
                            continue;
                        }
                        let Some((p, q)) = a.kachel(w, x.clamp(0.01, lang - 0.01), y.clamp(0.01, hoch - 0.01)) else { continue };
                        // (at a hip the tile right there is the other slope's)
                        let voll = |p: usize, q: usize| p < w.nu() && q < w.nv() && a.fuell[w.nr(p, q)] != Fuell::Leer;
                        let (p, q) = [(p, q), (p + 1, q), (p.wrapping_sub(1), q), (p, q + 1), (p, q.wrapping_sub(1))].into_iter().find(|k| voll(k.0, k.1)).unwrap_or((p, q));
                        let k = w.nr(p, q);
                        let m = a.mitte(w, p, q);
                        let d = minus(ort, w.ort(m[0], m[1], 0.0));
                        let weit = punkt(d, d);
                        if a.fuell[k] != Fuell::Leer && (d[1] > -0.02 || t.rolle == Rolle::Kamin || not) && weit < if kamin { 400.0 } else if not { 6.0 } else { 2.6 } * je * je + 0.3 && dach.is_none_or(|b| weit < b.0) {
                            dach = Some((weit, k as u32));
                        }
                    }
                }
                v.extend(dach.map(|d| [nr as u32, d.1]));
            }
        }
    }
    v
}
