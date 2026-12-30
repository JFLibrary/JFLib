// landstrich/aufbau/raeume -- what is inside of a building: what each wing is for, its rooms, stairs, inner doors, how one gets from wing to wing and in from
// outside, its furniture.
//
//   Zweck, zweck   what a kind of building is inside
//   planen         where everything is, before the outer walls are made: doors nobody drew are put into them here
//   bauen          the sheets for it, the stairs, rooms, furniture
//
// A wing's plan comes from grundriss.rs.  Here the wings are cut where they stand in each other, joined by doors, and everything nobody can get to is left
// out: a storey without stairs has no floor.  So each room there is can be walked into.

use alloc::vec::Vec;

use super::fassade::{hoehe, Art, Plan};
use super::grundriss::{self, frei, grenzwand, ort, Auftrag, Eck, Eingang, Grund, Schacht, Stock, Zimmer, Zwischen, TUER, VOR_TUER, WEGE};
use super::moebel::{self, Stueck};
use super::tafeln::{self, Bau, Gestalt, Lage, Offen};
use super::{bauart, fassade::Loch, lage, Bauart, Fuell, Moebel, Raum, Raumart, Rolle, Sohle, Treppe, ZUVIEL};
use crate::kirchenbau::{self, wand, Form, Oeffnung, Teil};
use crate::math::sqrt;
use crate::typen::{merkmal, Bestand, Dachform, Haus, Hausart, Trakt, P};

/// what a building is inside
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zweck {
    /// a hall with stairs, a few rooms, a loft
    Wohnen,
    /// flats left and right of the stairs, a shop, a taproom, a counter below
    Stadthaus,
    /// the same storey many times: a corridor, stairs, flats or offices
    Hoch,
    /// a corridor with rooms on both sides
    Amt,
    /// one room up to the roof (a department store: one on each floor)
    Saal,
    /// a hall with gates
    Halle,
    /// open floors on posts, one over the other
    Boden,
    /// a barn, a stable, a shed, a garage
    Hof,
    /// floors one over the other, stairs along the wall
    Turm,
    Bunker,
    Kirche,
    /// open by itself: decks, a stand, a roof on posts
    Offen,
    /// nobody gets in
    Voll,
}

pub fn zweck(h: Hausart) -> Zweck {
    use Hausart as H;
    match h {
        H::Wohnhaus | H::Doppelhaus | H::Reihenhaus | H::Bauernhaus | H::Forsthaus | H::Villa | H::Berghuette | H::Jagdhuette | H::Wache => Zweck::Wohnen,
        H::Stadthaus | H::Laden | H::Gasthof | H::Hotel | H::Bank | H::Post | H::Mehrfamilienhaus | H::Zeile => Zweck::Stadthaus,
        H::Hochhaus | H::Punkthaus | H::Plattenbau | H::Buero => Zweck::Hoch,
        H::Rathaus | H::Schule | H::Krankenhaus | H::Universitaet | H::Polizei | H::Feuerwehr | H::Museum | H::Unterkunft | H::Kommandohaus | H::Schloss | H::Kloster | H::Theater => Zweck::Amt,
        H::Markthalle | H::Sporthalle | H::Schwimmbad | H::Supermarkt | H::Kaufhaus | H::Bahnhof => Zweck::Saal,
        H::Kirche | H::Kapelle => Zweck::Kirche,
        H::Halle | H::Fabrik | H::Lager | H::Werkstatt | H::Fahrzeughalle | H::Gueterhalle | H::Lokschuppen | H::Kraftwerk | H::Saegewerk => Zweck::Halle,
        H::Hafenspeicher => Zweck::Boden,
        H::Scheune | H::Stall | H::Schuppen | H::Garage | H::Gewaechshaus | H::Wassermuehle => Zweck::Hof,
        H::Burg | H::Stadttor | H::Mauerturm | H::Aussichtsturm | H::Wasserturm | H::Stellwerk | H::Windmuehle => Zweck::Turm,
        H::Munitionsbunker => Zweck::Bunker,
        H::Parkhaus | H::Stadion | H::Tankstelle | H::Bahnsteigdach | H::Bergstation | H::Ruine => Zweck::Offen,
        H::Silo | H::Tank | H::Schlot | H::Gasometer | H::Kuehlturm | H::Kran | H::Windrad | H::Sendemast | H::Foerderturm | H::Umspannwerk | H::Biogas | H::Steinbruch => Zweck::Voll,
    }
}

/// what one wing of it is: a house's garage is a garage, a factory's office an office
fn fuer_trakt(h: &Haus, t: &Trakt, g: Gestalt) -> Zweck {
    use Hausart as H;
    let z = zweck(h.art);
    match (z, g) {
        (_, Gestalt::Turm | Gestalt::Dreh) => return Zweck::Turm,
        (Zweck::Kirche, Gestalt::Kasten) => return Zweck::Wohnen,
        (_, Gestalt::Kirche | Gestalt::Kirchrund) => return Zweck::Kirche,
        (Zweck::Wohnen | Zweck::Stadthaus, _) if t.hat(merkmal::TORE) && t.geschosse < 2 => return Zweck::Hof,
        _ => {}
    }
    let klein = t.hoch < 4.0 && !t.hat(merkmal::TORE);
    match h.art {
        H::Halle | H::Fabrik | H::Lager | H::Werkstatt | H::Kraftwerk | H::Saegewerk if klein && (t.geschosse > 1 || t.breit * t.tief < 260.0) => Zweck::Amt,
        H::Halle | H::Fabrik | H::Lager | H::Werkstatt if t.geschosse > 1 => Zweck::Boden,
        H::Feuerwehr if t.hat(merkmal::TORE) => Zweck::Halle,
        H::Feuerwehr | H::Kommandohaus if t.breit < 7.0 && t.tief < 7.0 => Zweck::Turm,
        H::Theater if !t.hat(merkmal::TUER) => Zweck::Saal,
        H::Supermarkt if t.hat(merkmal::TORE) => Zweck::Halle,
        H::Bahnhof | H::Schwimmbad if t.geschosse > 1 => Zweck::Amt,
        H::Tankstelle if t.ab < 0.05 => Zweck::Stadthaus,
        H::Bergstation => Zweck::Halle,
        _ => z,
    }
}

/// what its rooms are (a hall, the others, a shop, the room behind it), how broad (m)
fn raumarten(h: Hausart, z: Zweck, t: &Trakt) -> ([Raumart; 4], f32) {
    use Hausart as H;
    use Raumart as R;
    let laden = match h { H::Gasthof | H::Hotel => R::Gastraum, H::Bank | H::Post => R::Buero, _ => R::Laden };
    let hinten = if h == H::Gasthof { R::Kueche } else { R::Lager };
    match z {
        Zweck::Wohnen | Zweck::Stadthaus => match h {
            H::Wache => ([R::Buero, R::Buero, R::Laden, R::Lager], 4.4),
            H::Kirche | H::Kapelle => ([R::Saal; 4], 9.0),
            H::Berghuette => ([R::Flur, R::Schlafen, R::Gastraum, R::Kueche], 4.6),
            _ => ([R::Flur, R::Wohnen, laden, hinten], 4.4),
        },
        Zweck::Hoch => ([R::Flur, if h == H::Buero { R::Buero } else { R::Wohnen }, R::Laden, R::Lager], if h == H::Buero { 5.2 } else { 4.8 }),
        Zweck::Amt => {
            let (r, je) = match h {
                H::Schule | H::Universitaet => (R::Klasse, 8.0),
                H::Krankenhaus | H::Unterkunft | H::Kloster => (R::Schlafen, 5.0),
                H::Museum | H::Schloss | H::Theater => (R::Saal, 7.0),
                H::Feuerwehr => (R::Schlafen, 4.6),
                _ => (R::Buero, 5.0),
            };
            ([R::Flur, r, laden, R::Lager], je)
        }
        Zweck::Saal => {
            let r = match h { H::Supermarkt | H::Kaufhaus => R::Laden, _ => R::Saal };
            ([R::Flur, r, r, r], 9.0)
        }
        Zweck::Kirche => ([R::Saal; 4], 9.0),
        Zweck::Halle => {
            let r = match h { H::Lager | H::Gueterhalle | H::Supermarkt => R::Lager, _ => R::Halle };
            ([R::Flur, r, r, r], 9.0)
        }
        Zweck::Boden => ([R::Flur, R::Lager, R::Lager, R::Lager], 9.0),
        Zweck::Turm => ([R::Flur, if h == H::Kommandohaus || h == H::Stellwerk { R::Buero } else { R::Treppenhaus }, R::Lager, R::Lager], 9.0),
        Zweck::Bunker => ([R::Gewoelbe; 4], 9.0),
        Zweck::Hof | Zweck::Offen | Zweck::Voll => ([R::Flur, if h == H::Gewaechshaus || h == H::Wassermuehle && !t.hat(merkmal::TORE) { R::Lager } else { R::Stall }, R::Lager, R::Lager], 9.0),
    }
}

/// a wing's inside
struct Feld {
    trakt: usize,
    zweck: Zweck,
    /// what is free inside of its walls
    eck: Eck,
    /// its floors' edges (they lie in the walls)
    platte: Eck,
    /// its floors over the building's; the last one: the ceiling of the topmost storey
    hoehen: Vec<f32>,
    /// the topmost of its rooms is a loft
    boden: bool,
    /// what stands in it: the building's towers
    steht: Vec<Eck>,
    grund: Grund,
    /// walls on the edge of another wing
    grenzen: Vec<Zwischen>,
    /// its roof is its ceiling: no floor under it
    offen: bool,
    /// where the stairs of the wing below come up through its lowest floor
    loch: Option<Eck>,
    /// the ramps behind its gates
    schraeg: Schraeg,
    /// ways through another wing's wall: on which height, what has to stay free before and behind it
    durch: Vec<(f32, Eck)>,
}

/// ramps behind the gates of a wing's front: so deep a strip (from its outer face), each from .. to along u, how far its foot lies under the floor
#[derive(Clone, Debug, Default)]
struct Schraeg {
    tief: f32,
    rampen: Vec<([f32; 2], f32)>,
}

/// how steep such a ramp is where there is room, how steep it may be
const RAMPE: [f32; 2] = [0.16, 0.34];
/// so far in from the outer face the floor is as low as the gate's sill
const SCHWELLE: f32 = 0.45;

impl Feld {
    /// storey s: its floor, how high it is
    fn boden_bei(&self, s: usize) -> f32 {
        self.hoehen[s]
    }

    /// what has to stay free on a storey: stairs, what stands there, posts
    fn sperren(&self, s: usize, v: &mut Vec<Eck>) {
        v.extend(self.steht.iter().copied());
        v.extend(self.grund.schaechte.iter().filter(|q| q.von <= s && s <= q.bis).map(|q| q.eck));
        // (behind stairs as broad as their hall nobody gets)
        for q in self.grund.schaechte.iter().filter(|q| q.von <= s && s <= q.bis) {
            let Some(z) = self.am_schacht(s, q).map(|z| self.grund.stock[s].zimmer[z].eck) else { continue };
            let hoch = q.hin & 1 == 0;
            let neben = if hoch { (q.eck.von.0 - z.von.0).max(z.bis.0 - q.eck.bis.0) } else { (q.eck.von.1 - z.von.1).max(z.bis.1 - q.eck.bis.1) };
            if neben < 0.68 {
                v.push(match q.hin { 0 => Eck { von: (z.von.0, q.eck.bis.1), bis: z.bis }, 1 => Eck { von: (q.eck.bis.0, z.von.1), bis: z.bis }, 2 => Eck { von: z.von, bis: (z.bis.0, q.eck.von.1) }, _ => Eck { von: z.von, bis: (q.eck.von.0, z.bis.1) } });
            }
        }
        if let Some(q) = self.grund.stock.get(s) {
            v.extend(q.pfosten.iter().map(|p| Eck::neu([p.0 - 0.2, p.0 + 0.2], [p.1 - 0.2, p.1 + 0.2])));
        }
    }

    /// the room of a storey one steps on some stairs from
    fn am_schacht(&self, s: usize, q: &Schacht) -> Option<usize> {
        [-0.3f32, -0.1, -0.55, -0.8].iter().find_map(|w| self.zimmer(s, q.ort(*w, 0.0)))
    }

    /// the room at a place of a storey
    fn zimmer(&self, s: usize, p: P) -> Option<usize> {
        self.grund.stock.get(s)?.zimmer.iter().position(|z| z.eck.hat(p, -0.02))
    }
}

/// what is inside of a building
#[derive(Default)]
pub(super) struct Riss {
    felder: Vec<Feld>,
    /// floors where a bay stands open to the room behind it: the bay's wing, the wing it belongs to
    buchten: Vec<(usize, usize)>,
}

/// a door, a gate one can use: not shut, no gate before it (a gate lies over a door in the same bay)
fn brauchbar(v: &[Offen], q: usize) -> bool {
    let l = v[q].loch;
    let m = 0.5 * (l.x[0] + l.x[1]);
    matches!(l.was, Fuell::Tuer | Fuell::Tor) && !v[q].zu && !v[..q].iter().any(|o| o.loch.x[0] < m && o.loch.x[1] > m && o.loch.y[0] < l.y[0] + 1.0 && o.loch.y[1] > l.y[0] + 0.5)
}

/// a rectangle of one wing's frame in another's (their walls run the same ways)
fn hinueber(von: &Trakt, nach: &Trakt, e: &Eck) -> Eck {
    let q = [e.von, e.bis].map(|p| { let w = ort(von, p); nach.innen(w.0, w.1) });
    Eck::neu([q[0].0, q[1].0], [q[0].1, q[1].1])
}

fn gleichlaufend(a: &Trakt, b: &Trakt) -> bool {
    let c = (a.hin.0 * b.hin.0 + a.hin.1 * b.hin.1).abs();
    c < 0.02 || c > 0.98
}

/// a wing's rectangle
fn ganz(t: &Trakt) -> Eck {
    Eck::neu([-0.5 * t.breit, 0.5 * t.breit], [-0.5 * t.tief, 0.5 * t.tief])
}

/// is a place of the plan in a wing
fn innerhalb(t: &Trakt, p: P) -> bool {
    let (u, v) = t.innen(p.0, p.1);
    if t.hat(merkmal::RUND) { u * u + v * v < 0.25 * t.breit * t.breit } else { u.abs() < 0.5 * t.breit && v.abs() < 0.5 * t.tief }
}

/// the largest rectangle that is left beside another one, on which side it was cut
fn rest(e: &Eck, weg: &Eck) -> (Eck, usize) {
    let v = [
        (Eck { bis: (e.bis.0, e.bis.1.min(weg.von.1)), ..*e }, 0),
        (Eck { bis: (e.bis.0.min(weg.von.0), e.bis.1), ..*e }, 1),
        (Eck { von: (e.von.0, e.von.1.max(weg.bis.1)), ..*e }, 2),
        (Eck { von: (e.von.0.max(weg.bis.0), e.von.1), ..*e }, 3),
    ];
    v.into_iter().max_by(|a, b| a.0.flaeche().total_cmp(&b.0.flaeche())).unwrap_or((*e, 0))
}

/// what is left on the other side of it
fn gegenueber(e: &Eck, weg: &Eck, seite: usize) -> (Eck, usize) {
    match seite {
        2 => (Eck { bis: (e.bis.0, e.bis.1.min(weg.von.1)), ..*e }, 0),
        3 => (Eck { bis: (e.bis.0.min(weg.von.0), e.bis.1), ..*e }, 1),
        0 => (Eck { von: (e.von.0, e.von.1.max(weg.bis.1)), ..*e }, 2),
        _ => (Eck { von: (e.von.0.max(weg.bis.0), e.von.1), ..*e }, 3),
    }
}

/// a place along wall n of a wing (kirchenbau::wand) as u or v of its frame, and the other way round
fn laengs(n: usize, a: f32) -> f32 {
    if matches!(n, 0 | 3) { -a } else { a }
}

/// the one wing that stands in the front of an open hall with gates (a farm's middle wing in its stable's): which, from .. to along that front.  Beside it
/// the hall goes on up to its gates
fn vor_toren(h: &Haus, teile: &[Trakt], was: &[Gestalt], i: usize) -> Option<(usize, [f32; 2])> {
    let t = &teile[i];
    if t.ab > 0.05 || t.geschosse != 1 || !t.hat(merkmal::TORE) || was[i] != Gestalt::Kasten || !matches!(fuer_trakt(h, t, was[i]), Zweck::Saal | Zweck::Halle | Zweck::Hof | Zweck::Bunker) {
        return None;
    }
    let g = ganz(t);
    let mut da = None;
    for (k, q) in teile.iter().enumerate() {
        if k == i || (q.ab - t.ab).abs() > 0.05 || !tafeln::steht(was, k) {
            continue;
        }
        let l = tafeln::lage(teile, i, k);
        if l == Lage::Fern {
            continue;
        }
        if !gleichlaufend(t, q) {
            return None;
        }
        let weg = hinueber(q, t, &ganz(q));
        if !weg.trifft(&g, 0.25) {
            continue;
        }
        if da.is_some() || k > i || l != Lage::Tief || tafeln::turm(teile, was, k) || rest(&g, &weg).1 != 0 {
            return None;
        }
        da = Some((k, [weg.von.0.max(g.von.0), weg.bis.0.min(g.bis.0)]));
    }
    da
}

/// a farmhouse with its gates in its gable, as high as a storey and a half: the threshing floor behind them takes the front of the house, up to its eaves, the
/// rooms begin behind it.  Where its back wall stands (v): between the windows on both sides
fn tenne(h: &Haus, teile: &[Trakt], was: &[Gestalt], offen: &[Vec<Offen>; 4]) -> Option<f32> {
    let t = &teile[0];
    if teile.len() > 1 || t.geschosse < 2 || t.tief < 15.0 || was[0] != Gestalt::Kasten || fuer_trakt(h, t, was[0]) != Zweck::Wohnen || !(0..offen[0].len()).any(|q| offen[0][q].loch.was == Fuell::Tor && brauchbar(&offen[0], q)) {
        return None;
    }
    let fenster: Vec<[f32; 2]> = [1usize, 3].iter().flat_map(|n| offen[*n].iter().map(|o| { let x = o.loch.x.map(|x| laengs(*n, x)); [x[0].min(x[1]) - 0.2, x[0].max(x[1]) + 0.2] })).collect();
    let soll = 0.05 * t.tief;
    let weit = |q: &[f32; 2]| soll.clamp(q[0], q[1]);
    frei(&fenster, -0.12 * t.tief, 0.2 * t.tief).iter().map(weit).min_by(|p, q| (p - soll).abs().total_cmp(&(q - soll).abs()))
}

/// where along a wing's front others stand, in it or right before it: from .. to
fn vorne(teile: &[Trakt], was: &[Gestalt], i: usize) -> Vec<[f32; 2]> {
    let t = &teile[i];
    let g = ganz(t);
    let da = teile.iter().enumerate().filter(|(k, q)| *k != i && (q.ab - t.ab).abs() < 0.05 && tafeln::steht(was, *k) && gleichlaufend(t, q) && tafeln::lage(teile, i, *k) != Lage::Fern);
    da.map(|(_, q)| hinueber(q, t, &ganz(q))).filter(|w| w.bis.1 > g.bis.1 + 0.3 && w.von.1 > g.von.1 + 1.0 && w.bis.0 > g.von.0 && w.von.0 < g.bis.0).map(|w| [w.von.0, w.bis.0]).collect()
}

/// the space a wing has, cut where a wing before it stands: the larger part.  `anders`: the part on the other side of this wing (a cross has two arms)
fn raum(teile: &[Trakt], was: &[Gestalt], i: usize, dick: f32, anders: Option<usize>, tore: Option<(usize, [f32; 2])>) -> Option<(Eck, Eck, Vec<Eck>, Vec<Zwischen>)> {
    let t = &teile[i];
    let g = ganz(t);
    let (mut e, mut platte) = (Eck { von: (g.von.0 + dick, g.von.1 + dick), bis: (g.bis.0 - dick, g.bis.1 - dick) }, Eck { von: (g.von.0 + 0.06, g.von.1 + 0.06), bis: (g.bis.0 - 0.06, g.bis.1 - 0.06) });
    if t.hat(merkmal::RUND) {
        // (the square inside of its circle)
        let r = 0.5 * t.breit.min(t.tief) - dick;
        let oben = match was[i] { Gestalt::Dreh => 0.68, _ => 1.0 };
        let q = 0.7071 * r * oben;
        e = Eck::neu([-q, q], [-q, q]);
        platte = Eck::neu([-r * oben, r * oben], [-r * oben, r * oben]);
    }
    let (mut steht, mut grenzen) = (Vec::new(), Vec::new());
    if matches!(was[i], Gestalt::Kirche | Gestalt::Kirchrund) {
        return if anders.is_some() { None } else { Some((e, platte, steht, grenzen)) };
    }
    let mut dort = anders.is_none();
    for (k, q) in teile.iter().enumerate() {
        // (two on one roof may stand in each other too)
        if k == i || (q.ab - t.ab).abs() > 0.05 || !tafeln::steht(was, k) || !gleichlaufend(t, q) {
            continue;
        }
        let turm = tafeln::turm(teile, was, k);
        if k > i && !turm || tafeln::turm(teile, was, i) && !turm {
            continue;
        }
        let l = tafeln::lage(teile, i, k);
        if l == Lage::Fern {
            continue;
        }
        let weg = hinueber(q, t, &ganz(q));
        if !weg.trifft(&e, 0.05) {
            continue;
        }
        let (neu, seite) = rest(&e, &weg);
        if turm && neu.flaeche() < 0.8 * e.flaeche() {
            // (it stands in the room)
            steht.push(weg);
            continue;
        }
        let (neu, seite) = if anders == Some(k) {
            dort = true;
            let (neu, seite) = gegenueber(&e, &weg, seite);
            if neu.breit() < 2.6 || neu.tief() < 2.6 {
                return None;
            }
            (neu, seite)
        } else {
            (neu, seite)
        };
        e = neu;
        // (the other one's floors begin so far behind its face)
        const RAND: f32 = 0.06;
        platte = match seite {
            0 => Eck { bis: (platte.bis.0, weg.von.1 + RAND), ..platte },
            1 => Eck { bis: (weg.von.0 + RAND, platte.bis.1), ..platte },
            2 => Eck { von: (platte.von.0, weg.bis.1 - RAND), ..platte },
            _ => Eck { von: (weg.bis.0 - RAND, platte.von.1), ..platte },
        };
        if e.breit() < 1.3 || e.tief() < 1.3 {
            return None;
        }
        // ---- a tower at a corner has its own walls; beside it, where the wing goes on without a plan, the rooms need one
        if turm && l == Lage::Tief {
            let d = 0.5 * grundriss::DICK[0];
            let (quer, bei, von, bis, frei) = match seite {
                0 => (false, e.bis.1 + d, e.von.0, e.bis.0, [weg.von.0, weg.bis.0]),
                1 => (true, e.bis.0 + d, e.von.1, e.bis.1, [weg.von.1, weg.bis.1]),
                2 => (false, e.von.1 - d, e.von.0, e.bis.0, [weg.von.0, weg.bis.0]),
                _ => (true, e.von.0 - d, e.von.1, e.bis.1, [weg.von.1, weg.bis.1]),
            };
            for [a, z] in [[von, bis.min(frei[0])], [von.max(frei[1]), bis]] {
                if z - a > 0.3 {
                    grenzen.push(grenzwand(quer, bei, a, z));
                }
            }
        }
        if l == Lage::Tief && !turm {
            // ---- neither has a wall there: one of its own
            let d = 0.5 * grundriss::DICK[0];
            if let Some((_, [lo, hi])) = tore.filter(|q| q.0 == k && seite == 0) {
                // (round it alone: along its back, at its sides up to the front.  A gap nobody gets through is shut)
                e.bis.1 -= 2.0 * d;
                let [links, rechts] = [lo - e.von.0 > 1.0, e.bis.0 - hi > 1.0];
                grenzen.push(grenzwand(false, e.bis.1 + d, if links { lo } else { e.von.0 }, if rechts { hi } else { e.bis.0 }));
                for (da, bei) in [(links, lo + d), (rechts, hi - d)] {
                    if da {
                        grenzen.push(grenzwand(true, bei, e.bis.1 + 2.0 * d, g.bis.1 - dick));
                    }
                }
                continue;
            }
            grenzen.push(match seite {
                0 => { e.bis.1 -= 2.0 * d; grenzwand(false, e.bis.1 + d, e.von.0, e.bis.0) }
                1 => { e.bis.0 -= 2.0 * d; grenzwand(true, e.bis.0 + d, e.von.1, e.bis.1) }
                2 => { e.von.1 += 2.0 * d; grenzwand(false, e.von.1 - d, e.von.0, e.bis.0) }
                _ => { e.von.0 += 2.0 * d; grenzwand(true, e.von.0 - d, e.von.1, e.bis.1) }
            });
        }
    }
    (dort && e.breit() > 1.3 && e.tief() > 1.3).then_some((e, platte, steht, grenzen))
}

pub(super) fn planen(b: &Bestand, haus: usize, was: &[Gestalt], offen: &mut [[Vec<Offen>; 4]]) -> Riss {
    let h = &b.haeuser[haus];
    let teile = b.teile(h);
    let mut r = Riss::default();
    if matches!(zweck(h.art), Zweck::Voll) || matches!(h.art, Hausart::Parkhaus | Hausart::Stadion | Hausart::Bahnsteigdach) {
        return r;
    }
    // ---- a door, a gate with the next building's wall right before all of it stays shut: neither of the two walls is drawn there (wand.rs)
    let null = b.lage.null(haus);
    for (i, t) in teile.iter().enumerate().filter(|t| t.1.ab < 0.05) {
        for (n, v) in offen[i].iter_mut().enumerate() {
            let w = wand(t, n);
            for o in v.iter_mut().filter(|o| matches!(o.loch.was, Fuell::Tuer | Fuell::Tor) && o.loch.y[0] < 1.0) {
                let l = o.loch;
                o.zu |= [l.x[0] + 0.1, 0.5 * (l.x[0] + l.x[1]), l.x[1] - 0.1].iter().all(|x| { let q = w.ort(*x, 0.3); lage::fremdes(b, haus, q.0, q.1) > null + l.y[0] + 1.5 });
            }
        }
    }
    // ---- gates that lie lower than the floor: a ramp behind them, where there is no room for one they stay shut
    let mut schraeg: Vec<Schraeg> = alloc::vec![Schraeg::default(); teile.len()];
    for (i, t) in teile.iter().enumerate() {
        if t.ab > 0.05 || was[i] != Gestalt::Kasten {
            continue;
        }
        let z = fuer_trakt(h, t, was[i]);
        let boden = lager(t, z);
        let halb = tenne(h, teile, was, &offen[i]);
        let weit = halb.is_some() || matches!(z, Zweck::Halle | Zweck::Hof | Zweck::Boden | Zweck::Saal | Zweck::Bunker);
        let platz = halb.map_or(t.tief - 0.8, |v| 0.5 * t.tief - v - 0.8);
        // (a hall that a street's bend left two metres of has no room for one)
        let weit = weit && 0.72 * platz >= 1.2;
        let mut v: Vec<([f32; 2], f32)> = Vec::new();
        let zahl = offen[i][0].iter().filter(|o| o.loch.was == Fuell::Tor).count() as f32;
        for o in offen[i][0].iter_mut().filter(|o| o.loch.was == Fuell::Tor) {
            let d = boden - o.loch.y[0];
            if d < 0.12 {
                continue;
            }
            if d > RAMPE[1] * if weit { 0.72 * platz } else { 0.0 } {
                o.zu = true;
                continue;
            }
            let (m, halb) = (laengs(0, 0.5 * (o.loch.x[0] + o.loch.x[1])), 0.5 * t.breit / zahl);
            v.push(([m - halb, m + halb], d));
        }
        // (behind a wing at this front, where its door is, the floor stays level; a gate right behind that wing stays shut)
        let vorn = if v.is_empty() { Vec::new() } else { vorne(teile, was, i) };
        if !vorn.is_empty() {
            for [lo, hi] in vorn {
                for (q, _) in &mut v {
                    // (the longer one of what is left on both sides)
                    let (links, rechts) = ([q[0], q[1].min(lo)], [q[0].max(hi), q[1]]);
                    *q = if links[1] - links[0] > rechts[1] - rechts[0] { links } else { rechts };
                }
            }
            v.retain(|(q, _)| q[1] - q[0] > 0.8);
            for o in offen[i][0].iter_mut().filter(|o| o.loch.was == Fuell::Tor && boden - o.loch.y[0] >= 0.12) {
                let m = [laengs(0, o.loch.x[0]), laengs(0, o.loch.x[1])];
                o.zu |= !v.iter().any(|(q, _)| m[0].max(m[1]).min(q[1]) - m[0].min(m[1]).max(q[0]) > 0.8);
            }
        }
        v.sort_by(|p, q| p.0[0].total_cmp(&q.0[0]));
        if let Some(d) = v.iter().map(|q| q.1).max_by(f32::total_cmp) {
            schraeg[i] = Schraeg { tief: (d / RAMPE[0]).clamp(1.2, 0.72 * platz) + SCHWELLE, rampen: v };
        }
    }
    let schraeg = &schraeg;
    vor_tuermen(teile, was, offen);
    let verbunden = boegen_alle(h.art, teile, was, offen);
    // ---- the wings on others first where they have stairs of their own: the lower one's have to lie under them
    let mut reihe: Vec<usize> = (0..teile.len()).collect();
    reihe.sort_by(|p, q| teile[*q].ab.total_cmp(&teile[*p].ab).then(p.cmp(q)));
    let mut fertig: Vec<Option<Feld>> = (0..teile.len()).map(|_| None).collect();
    let mut wunsch: Vec<Option<(Eck, usize)>> = alloc::vec![None; teile.len()];
    let mut spaeter: Vec<(usize, usize)> = Vec::new();
    // (more than one part of a wing)
    let mut arme: Vec<Feld> = Vec::new();
    for &i in &reihe {
        let t = &teile[i];
        if !matches!(was[i], Gestalt::Kasten | Gestalt::Rund | Gestalt::Kirche | Gestalt::Kirchrund | Gestalt::Turm | Gestalt::Dreh) || t.breit < 1.5 || t.tief < 1.5 || tafeln::keil(teile, i) {
            continue;
        }
        if t.ab > 0.05 {
            // ---- on which one it stands: only where that one's roof is flat can one come up into it
            let unter = (0..teile.len()).find(|&k| k != i && teile[k].ab < 0.05 && was[k] == Gestalt::Kasten && matches!(teile[k].dach, Dachform::Flach | Dachform::Ohne) && (teile[k].traufe() - t.ab).abs() < 0.6 && gleichlaufend(t, &teile[k]) && ganz(&teile[k]).hat(teile[k].innen(t.x, t.z), 0.5));
            let Some(k) = unter else { continue };
            if t.hat(merkmal::FENSTERLOS) || was[i] != Gestalt::Kasten {
                continue;
            }
            if t.geschosse > 1 {
                let st = bauart(&teile[k], h.art).dick();
                let innen = { let g = ganz(&teile[k]); let d = st[0] + st[1]; Eck { von: (g.von.0 + d, g.von.1 + d), bis: (g.bis.0 - d, g.bis.1 - d) } };
                let Some(f) = feld(b, haus, was, offen, schraeg, i, Wunsch { unter: Some((hinueber(&teile[k], t, &innen), hoehe(&teile[k]))), ..Wunsch::default() }) else { continue };
                if let Some(s) = f.grund.schaechte.first() {
                    wunsch[k] = Some((hinueber(t, &teile[k], &s.eck), richtung(t, &teile[k], s.hin)));
                    fertig[i] = Some(f);
                }
            } else {
                spaeter.push((i, k));
            }
            continue;
        }
        let ueber = spaeter.iter().find(|q| q.1 == i).map(|q| hinueber(&teile[q.0], t, &{ let g = ganz(&teile[q.0]); Eck { von: (g.von.0 + 0.6, g.von.1 + 0.6), bis: (g.bis.0 - 0.6, g.bis.1 - 0.6) } }));
        let halb = tenne(h, teile, was, &offen[i]);
        fertig[i] = feld(b, haus, was, offen, schraeg, i, Wunsch { schacht: wunsch[i], ueber, tenne: halb.map(|v| (v, false)), ..Wunsch::default() });
        if halb.is_some() {
            arme.extend(feld(b, haus, was, offen, schraeg, i, Wunsch { tenne: halb.map(|v| (v, true)), ..Wunsch::default() }));
        }
        // (the stairs of one below may not find room: the wing on it stays shut)
        if let (Some((eck, _)), Some(f)) = (wunsch[i], &fertig[i]) {
            let da = f.grund.schaechte.iter().any(|s| s.eck.mitte().0 - eck.mitte().0 < 0.1 && s.eck == eck);
            if !da {
                for k in 0..teile.len() {
                    if teile[k].ab > 0.05 && (teile[k].ab - t.traufe()).abs() < 0.6 {
                        fertig[k] = None;
                    }
                }
            }
        }
    }
    for (i, k) in spaeter {
        let Some(s) = fertig[k].as_ref().and_then(|f| f.grund.schaechte.iter().find(|s| s.bis + 1 == f.hoehen.len()).copied()) else { continue };
        let (loch, vor) = (hinueber(&teile[k], &teile[i], &s.eck), hinueber(&teile[k], &teile[i], &s.vor(1.0)));
        let g = ganz(&teile[i]);
        if g.fasst(&loch) && g.fasst(&vor) {
            fertig[i] = feld(b, haus, was, offen, schraeg, i, Wunsch { loch: Some((loch, richtung(&teile[k], &teile[i], s.hin))), ..Wunsch::default() });
        }
    }
    // ---- a wing another one stands across has a part on either side of it
    for i in (0..teile.len()).filter(|i| teile[*i].ab < 0.05 && was[*i] == Gestalt::Kasten) {
        for k in (0..teile.len()).filter(|k| *k != i) {
            arme.extend(feld(b, haus, was, offen, schraeg, i, Wunsch { anders: Some(k), ..Wunsch::default() }));
        }
    }
    r.felder = fertig.into_iter().flatten().chain(arme).collect();
    // ---- bays: open to the room behind them, their floors are its floors
    for i in 0..teile.len() {
        if teile[i].ab < 0.05 && tafeln::steht(was, i) && !r.felder.iter().any(|f| f.trakt == i) && !matches!(was[i], Gestalt::Kirche | Gestalt::Kirchrund) {
            if let Some(k) = (0..i).find(|&k| r.felder.iter().any(|f| f.trakt == k) && tafeln::lage(teile, i, k) == Lage::Tief) {
                r.buchten.push((i, k));
            }
        }
    }
    verbinden(b, haus, was, &mut r, offen, &verbunden);
    r
}

/// a way (WEGE) of one wing in another's frame
fn richtung(von: &Trakt, nach: &Trakt, hin: usize) -> usize {
    let (a, o) = (ort(von, (0.0, 0.0)), ort(von, WEGE[hin]));
    let q = nach.innen(nach.x + o.0 - a.0, nach.z + o.1 - a.1);
    WEGE.iter().position(|w| (q.0 - w.0).abs() + (q.1 - w.1).abs() < 0.1).unwrap_or(0)
}

/// what the other wings ask of one
#[derive(Clone, Copy, Default)]
struct Wunsch {
    /// stairs that have to be there, which way they go
    schacht: Option<(Eck, usize)>,
    /// the inside of a small wing on its flat roof
    ueber: Option<Eck>,
    /// the inside of the one below, how high its storeys are
    unter: Option<(Eck, f32)>,
    /// where the stairs of the one below come up
    loch: Option<(Eck, usize)>,
    /// the part on the other side of a wing that cuts it
    anders: Option<usize>,
    /// (tenne) a wall across it: where; the threshing floor before it or the rooms behind it
    tenne: Option<(f32, bool)>,
}

/// its floor over the building's: behind a loading ramp it lies as high as that
fn lager(t: &Trakt, z: Zweck) -> f32 {
    if t.hat(merkmal::RAMPE) && t.ab < 0.05 && matches!(z, Zweck::Halle | Zweck::Boden | Zweck::Hof) && hoehe(t) > 3.3 { 1.1 } else { 0.0 }
}

/// one wing's inside
/// does another wing stand on this one (a theatre's fly tower): its hall has a ceiling, else that one's underside would hang in the roof
fn aufgesetzt(teile: &[Trakt], i: usize) -> bool {
    let t = &teile[i];
    teile.iter().enumerate().any(|(k, q)| k != i && q.ab > 2.0 && q.ab > t.traufe() - 1.5 && q.ab < t.traufe() + t.dachhoch && q.breit * q.tief > 0.15 * t.breit * t.tief && { let (u, v) = t.innen(q.x, q.z); u.abs() < 0.4 * t.breit && v.abs() < 0.4 * t.tief })
}

fn feld(b: &Bestand, haus: usize, was: &[Gestalt], offen: &[[Vec<Offen>; 4]], schraeg: &[Schraeg], i: usize, wunsch: Wunsch) -> Option<Feld> {
    let h = &b.haeuser[haus];
    let teile = b.teile(h);
    let t = &teile[i];
    let st = bauart(t, h.art);
    let d = st.dick();
    let tore = vor_toren(h, teile, was, i);
    let (mut eck, mut platte, steht, mut grenzen) = raum(teile, was, i, d[0] + d[1], wunsch.anders, tore)?;
    let mut z = fuer_trakt(h, t, was[i]);
    // (its loft goes on over the threshing floor)
    let oben = eck;
    if let Some((bei, vorn)) = wunsch.tenne {
        let d = 0.5 * grundriss::DICK[0];
        if vorn {
            z = Zweck::Hof;
            (eck.von.1, platte.von.1) = (bei + d, bei);
        } else {
            (eck.bis.1, platte.bis.1) = (bei - d, bei);
            grenzen.push(grenzwand(false, bei, eck.von.0, eck.bis.0));
        }
    }
    let wurf = h.wurf ^ (i as u32).wrapping_mul(7919);
    let hoch = hoehe(t);
    // ---- its floors
    let mut hoehen: Vec<f32> = (0..=t.geschosse).map(|g| t.ab + g as f32 * hoch).collect();
    if z == Zweck::Kirche {
        let turm = matches!(kirchenbau::teil(teile, i), Teil::Turm);
        hoehen = alloc::vec![0.0, t.traufe()];
        if turm {
            let n = ((t.traufe() / 3.9) as usize).max(1);
            hoehen = (0..=n).map(|k| t.traufe() * k as f32 / n as f32).collect();
            z = Zweck::Turm;
        } else if kirchenbau::teil(teile, i) == Teil::Reiter {
            return None;
        }
    } else if z == Zweck::Turm && matches!(was[i], Gestalt::Turm | Gestalt::Dreh) {
        // (between its slits)
        let oben = if was[i] == Gestalt::Turm { tafeln::schaft(h, t) } else { t.traufe() * if h.art == Hausart::Wasserturm { 0.60 } else { 1.0 } };
        // (no higher than stairs have room for)
        let stock = t.hoch.clamp(2.6, 3.8).min((eck.breit().min(eck.tief()) - 1.74) / 0.64).max(2.25);
        hoehen = alloc::vec![0.0];
        while hoehen[hoehen.len() - 1] + stock + 1.9 < oben {
            hoehen.push(if hoehen.len() == 1 { stock.min(2.65) } else { hoehen[hoehen.len() - 1] + stock });
        }
        hoehen.push(oben);
    }
    if t.ab < 0.05 {
        hoehen[0] = lager(t, z);
    }
    if wunsch.tenne.is_some_and(|q| q.1) {
        hoehen = alloc::vec![hoehen[0], t.traufe()];
    }
    if hoehen.windows(2).any(|w| w[1] - w[0] < 1.95) && hoehen.len() > 2 || hoehen[hoehen.len() - 1] - hoehen[0] < 1.95 {
        if hoehen.len() < 3 {
            return None;
        }
        hoehen = alloc::vec![hoehen[0], hoehen[hoehen.len() - 1]];
    }
    // ---- windows, doors on its four sides
    let mut fenster: [Vec<[f32; 2]>; 4] = Default::default();
    let mut tueren = Vec::new();
    let laden = t.hat(merkmal::LADEN) && !matches!(z, Zweck::Saal | Zweck::Halle);
    if !t.hat(merkmal::RUND) {
        let g = ganz(t);
        for (n, v) in offen[i].iter().enumerate() {
            // (a side that was cut has none)
            let aussen = match n { 0 => g.bis.1 - eck.bis.1, 1 => g.bis.0 - eck.bis.0, 2 => eck.von.1 - g.von.1, _ => eck.von.0 - g.von.0 };
            if aussen > d[0] + d[1] + 0.1 {
                continue;
            }
            for (q, o) in v.iter().enumerate() {
                let l = &o.loch;
                let x = [laengs(n, l.x[0]), laengs(n, l.x[1])];
                let x = [x[0].min(x[1]), x[0].max(x[1])];
                match l.was {
                    Fuell::Tuer | Fuell::Tor | Fuell::Leer if l.y[0] < hoehen[0] + 0.7 && (l.was == Fuell::Leer || brauchbar(v, q)) => tueren.push(Eingang { seite: n, bei: 0.5 * (x[0] + x[1]), halb: 0.5 * (x[1] - x[0]), tor: l.was == Fuell::Tor }),
                    Fuell::Scheibe if !(laden && n == 0 && l.y[0] < hoehen[0] + 0.05) => fenster[n].push(x),
                    _ => {}
                }
            }
        }
    }
    // (a wing that stands in this one, flush with its side, has its own windows there: no wall ends at them either)
    for (k, q) in teile.iter().enumerate().filter(|(k, q)| *k != i && (q.ab - t.ab).abs() < 0.05 && !t.hat(merkmal::RUND) && !q.hat(merkmal::RUND) && gleichlaufend(t, q) && tafeln::lage(teile, i, *k) == Lage::Tief) {
        let g = ganz(t);
        for (n, v) in offen[k].iter().enumerate() {
            let w = wand(q, n);
            for l in v.iter().map(|o| &o.loch).filter(|l| l.was == Fuell::Scheibe) {
                let [a, b] = l.x.map(|x| { let p = w.ort(x, 0.0); t.innen(p.0, p.1) });
                let neben = |p: P| [g.bis.1 - p.1, g.bis.0 - p.0, p.1 - g.von.1, p.0 - g.von.0];
                let (x, y) = (neben(a), neben(b));
                for m in (0..4).filter(|m| x[*m].abs() < 0.4 && y[*m].abs() < 0.4) {
                    let (p, r) = if m & 1 == 0 { (a.0, b.0) } else { (a.1, b.1) };
                    fenster[m].push([p.min(r), p.max(r)]);
                }
            }
        }
    }
    // ---- a loft where the roof is steep and somebody could want one
    let dachboden = matches!(t.dach, Dachform::Sattel | Dachform::Walm | Dachform::Krueppelwalm | Dachform::Mansarde | Dachform::Zelt) && t.dachhoch > 2.3 && matches!(z, Zweck::Wohnen | Zweck::Stadthaus | Zweck::Amt | Zweck::Boden) && t.ab < 0.05 && eck.flaeche() > 34.0;
    let (arten, je) = raumarten(h.art, z, t);
    let strip = (!schraeg[i].rampen.is_empty()).then(|| Eck { von: (eck.von.0, 0.5 * t.tief - schraeg[i].tief), bis: eck.bis });
    let mut a = Auftrag { t, eck, hoehen: &hoehen, boden: dachboden, fenster, tueren, steht, schraeg: strip, schacht: wunsch.schacht.or(wunsch.loch), je, laden, arten, wurf, ueber: wunsch.ueber, unter: wunsch.unter };
    // ---- its plan
    let posten = match z {
        Zweck::Saal if h.art == Hausart::Kaufhaus => [7.0, 9.0],
        Zweck::Saal if matches!(h.art, Hausart::Sporthalle | Hausart::Schwimmbad | Hausart::Theater) => [0.0, 0.0],
        Zweck::Boden => [5.2, 7.5],
        Zweck::Saal => [7.5, 14.0],
        Zweck::Halle => [7.5, 15.0],
        Zweck::Wohnen | Zweck::Stadthaus | Zweck::Hoch | Zweck::Amt => [6.0, 8.5],
        _ => [0.0, 0.0],
    };
    let grund = match z {
        Zweck::Wohnen | Zweck::Stadthaus => {
            let quer = eck.breit() > if laden { 17.0 } else { 14.6 } && eck.breit() > 1.15 * eck.tief();
            let gebaut = if quer { grundriss::flur(&a).or_else(|| grundriss::diele(&a)) } else { grundriss::diele(&a).or_else(|| grundriss::flur(&a)) };
            gebaut.unwrap_or_else(|| grundriss::offen(&a, posten, true))
        }
        Zweck::Hoch | Zweck::Amt => {
            let gebaut = if eck.breit() > 10.5 { grundriss::flur(&a).or_else(|| grundriss::diele(&a)) } else { grundriss::diele(&a).or_else(|| grundriss::flur(&a)) };
            gebaut.unwrap_or_else(|| grundriss::offen(&a, posten, true))
        }
        _ => {
            a.boden = z == Zweck::Boden && dachboden;
            grundriss::offen(&a, posten, false)
        }
    };
    let mut f = Feld { trakt: i, zweck: z, eck, platte, boden: false, steht: core::mem::take(&mut a.steht), grund, grenzen, offen: matches!(z, Zweck::Saal | Zweck::Halle | Zweck::Hof | Zweck::Kirche | Zweck::Bunker) && wunsch.tenne.is_none() && !aufgesetzt(teile, i), loch: None, schraeg: schraeg[i].clone(), hoehen: Vec::new(), durch: Vec::new() };
    if let Some((l, _)) = wunsch.loch {
        // (they end here)
        let vor = f.grund.schaechte.iter().find(|s| s.eck == l)?.vor(1.0);
        f.grund.schaechte.clear();
        f.steht.extend([l, vor]);
        f.loch = Some(l);
    }
    // ---- the loft is a storey more
    let n = hoehen.len() - 1;
    if t.ab < 0.05 && dachboden && f.grund.schaechte.iter().any(|s| s.bis == n) {
        // (as far as one can stand up in it)
        let steil = t.dachhoch / (0.5 * if t.laengs { t.tief } else { t.breit });
        let ein = |rand: f32| ((1.5 / steil) - rand).max(0.0);
        let mut e = oben;
        let rundum = matches!(t.dach, Dachform::Walm | Dachform::Zelt | Dachform::Mansarde);
        let weg = ein(d[0] + d[1]).min(0.35 * if t.laengs { e.tief() } else { e.breit() });
        if t.laengs || rundum {
            (e.von.1, e.bis.1) = (e.von.1 + weg, e.bis.1 - weg);
        }
        if !t.laengs || rundum {
            (e.von.0, e.bis.0) = (e.von.0 + weg, e.bis.0 - weg);
        }
        f.grund.stock.push(Stock { zimmer: alloc::vec![Zimmer { art: Raumart::Dachboden, eck: e, da: false }], ..Stock::default() });
        f.boden = true;
    }
    // ---- a tower that stands across a corridor, a loft: one before it, one behind it
    for s in &mut f.grund.stock {
        for w in &f.steht {
            // (no walls in it)
            let waende = core::mem::take(&mut s.waende);
            for q in waende {
                let ([a, b], [lo, hi]) = if q.quer { ([w.von.0, w.bis.0], [w.von.1, w.bis.1]) } else { ([w.von.1, w.bis.1], [w.von.0, w.bis.0]) };
                if q.bei < a || q.bei > b || q.von > hi || q.bis < lo {
                    s.waende.push(q);
                    continue;
                }
                for (von, bis) in [(q.von, lo), (hi, q.bis)] {
                    if bis - von > 0.15 {
                        s.waende.push(Zwischen { von, bis, offen: q.offen.iter().copied().filter(|o| o[1] > von && o[0] < bis).map(|o| [o[0].max(von), o[1].min(bis), o[2]]).collect(), ..q.clone() });
                    }
                }
            }
            let Some(k) = s.zimmer.iter().position(|z| w.trifft(&z.eck, 0.0)) else { continue };
            let z = s.zimmer[k].eck;
            let quer = z.breit() >= z.tief();
            let neben = if quer { (w.von.1 - z.von.1).max(z.bis.1 - w.bis.1) } else { (w.von.0 - z.von.0).max(z.bis.0 - w.bis.0) };
            if neben > 0.7 {
                continue;
            }
            let teile = if quer { [Eck { bis: (w.von.0, z.bis.1), ..z }, Eck { von: (w.bis.0, z.von.1), ..z }] } else { [Eck { bis: (z.bis.0, w.von.1), ..z }, Eck { von: (z.von.0, w.bis.1), ..z }] };
            let art = s.zimmer.remove(k).art;
            s.zimmer.extend(teile.into_iter().filter(|e| e.breit() > 1.0 && e.tief() > 1.0).map(|eck| Zimmer { art, eck, da: false }));
        }
    }
    benennen(h, z, &mut f, wurf);
    f.hoehen = hoehen;
    Some(f)
}

/// which room is what: in homes a kitchen and a bath on each floor, the largest one to live in
fn benennen(h: &Haus, z: Zweck, f: &mut Feld, wurf: u32) {
    let heim = matches!(z, Zweck::Wohnen | Zweck::Stadthaus | Zweck::Hoch) && !matches!(h.art, Hausart::Buero | Hausart::Wache);
    for (g, s) in f.grund.stock.iter_mut().enumerate() {
        let schacht = f.grund.schaechte.iter().map(|q| q.eck).collect::<Vec<_>>();
        for q in s.zimmer.iter_mut() {
            // (a room with stairs in it is a hall as long as it is no more than that)
            if q.art == Raumart::Wohnen && q.eck.flaeche() < 16.0 && schacht.iter().any(|c| q.eck.fasst(c)) {
                q.art = Raumart::Flur;
            }
        }
        if !heim {
            // (a small one on each floor for washing, an office's one for its papers)
            let n = s.zimmer.iter().filter(|q| matches!(q.art, Raumart::Buero | Raumart::Klasse | Raumart::Schlafen)).count();
            if n >= 5 && z != Zweck::Turm {
                if let Some(q) = s.zimmer.iter_mut().filter(|q| matches!(q.art, Raumart::Buero | Raumart::Klasse | Raumart::Schlafen)).min_by(|p, q| p.eck.flaeche().total_cmp(&q.eck.flaeche())) {
                    q.art = Raumart::Bad;
                }
            }
            if h.art == Hausart::Schule || h.art == Hausart::Universitaet {
                for q in s.zimmer.iter_mut().filter(|q| q.art == Raumart::Klasse && q.eck.flaeche() < 26.0) {
                    q.art = Raumart::Buero;
                }
            }
            continue;
        }
        let mut v: Vec<usize> = (0..s.zimmer.len()).filter(|k| s.zimmer[*k].art == Raumart::Wohnen).collect();
        v.sort_by(|p, q| s.zimmer[*q].eck.flaeche().total_cmp(&s.zimmer[*p].eck.flaeche()).then(p.cmp(q)));
        // (a house of one family sleeps upstairs, in a town house each floor is a home)
        let familie = z == Zweck::Wohnen;
        let n = v.len();
        for (k, q) in v.into_iter().enumerate() {
            let art = if familie && g > 0 {
                if n > 1 && k + 1 == n { Raumart::Bad } else { Raumart::Schlafen }
            } else if n == 1 {
                if g == 0 || !familie { Raumart::Wohnen } else { Raumart::Schlafen }
            } else if k + 1 == n && n > 2 {
                Raumart::Bad
            } else if k == 0 || !familie && k % 5 == 4 {
                Raumart::Wohnen
            } else if k % 4 == 1 {
                Raumart::Kueche
            } else {
                Raumart::Schlafen
            };
            s.zimmer[q].art = if h.art == Hausart::Hotel || h.art == Hausart::Gasthof && g > 0 { if art == Raumart::Bad { art } else { Raumart::Schlafen } } else { art };
        }
    }
    let _ = wurf;
}

// ---- churches: their wings are one room, joined by arches

pub(super) fn boegen_alle(art: Hausart, teile: &[Trakt], was: &[Gestalt], offen: &mut [[Vec<Offen>; 4]]) -> Vec<(usize, usize)> {
    if art == Hausart::Markthalle || was.iter().any(|w| matches!(w, Gestalt::Kirche | Gestalt::Kirchrund)) { boegen(art, teile, was, offen) } else { Vec::new() }
}

fn boegen(art: Hausart, teile: &[Trakt], was: &[Gestalt], offen: &mut [[Vec<Offen>; 4]]) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    // (a low choir is built like a vestry: the apse at its end tells it)
    let chor = |i: usize| was.contains(&Gestalt::Kirche) && was[i] == Gestalt::Kasten && teile[i].breit > 2.8 && (0..teile.len()).any(|k| was[k] == Gestalt::Kirchrund && tafeln::nah(&teile[i], &teile[k]));
    // (a market hall's aisles too)
    let markt = |i: usize| art == Hausart::Markthalle && was[i] == Gestalt::Kasten;
    let kirche = |i: usize| (markt(i) || matches!(was[i], Gestalt::Kirche | Gestalt::Kirchrund) || chor(i)) && teile[i].ab < 0.05;
    for i in 0..teile.len() {
        for k in 0..i {
            if !kirche(i) || !kirche(k) || !gleichlaufend(&teile[i], &teile[k]) {
                continue;
            }
            let l = tafeln::lage(teile, i, k);
            if l == Lage::Fern {
                continue;
            }
            let (ti, tk) = (tafeln::turm(teile, was, i), tafeln::turm(teile, was, k));
            let oben = teile[i].traufe().min(teile[k].traufe());
            let mut da = false;
            // ---- the walls that stand between them: the first one's where they touch, a tower's always
            for (w, o, steht) in [(k, i, tk || !ti && l == Lage::An), (i, k, ti)] {
                if !steht || teile[w].hat(merkmal::RUND) {
                    continue;
                }
                let e = hinueber(&teile[o], &teile[w], &ganz(&teile[o]));
                let g = ganz(&teile[w]);
                for n in 0..4 {
                    // (is the other one right before this side)
                    let vor = match n { 0 => [g.bis.1, e.von.1, e.bis.1], 1 => [g.bis.0, e.von.0, e.bis.0], 2 => [-g.von.1, -e.bis.1, -e.von.1], _ => [-g.von.0, -e.bis.0, -e.von.0] };
                    if vor[1] > vor[0] + 0.12 || vor[2] < vor[0] + 0.5 {
                        continue;
                    }
                    let (lo, hi) = if n & 1 == 0 { (g.von.0.max(e.von.0), g.bis.0.min(e.bis.0)) } else { (g.von.1.max(e.von.1), g.bis.1.min(e.bis.1)) };
                    let (lo, hi) = (lo + 0.75, hi - 0.75);
                    if hi - lo < 0.9 {
                        continue;
                    }
                    let turm = tafeln::turm(teile, was, w);
                    let zahl = if turm || hi - lo < 5.6 { 1 } else { ((hi - lo) / 4.4 + 0.5) as usize };
                    let feld = (hi - lo) / zahl as f32;
                    let halb = (0.5 * (feld - if zahl > 1 { 1.0 } else { 0.0 })).min(if turm { 1.0 } else { 2.6 });
                    let scheitel = (oben - 0.7).min(if turm { 3.4 } else { 7.5 }).max(2.2);
                    let kaempfer = scheitel - halb;
                    for q in 0..zahl {
                        let x = laengs(n, lo + (q as f32 + 0.5) * feld);
                        let o = if kaempfer > 1.5 { Oeffnung { x, halb, unten: 0.0, kaempfer, form: Form::Rund } } else { Oeffnung { x, halb, unten: 0.0, kaempfer: scheitel, form: Form::Gerade } };
                        offen[w][n].insert(0, Offen::von(o, Fuell::Leer));
                        da = true;
                    }
                }
            }
            if da || l == Lage::Tief {
                v.push((k, i));
            }
        }
    }
    v
}

// ---- doors: from room to room, from wing to wing, from outside

#[derive(Clone, Copy, PartialEq, Debug)]
struct Ort {
    feld: usize,
    stock: usize,
    zimmer: usize,
}

/// a place for a door in a line from lo to hi of a wing's frame: `frei_da`: is one free there; the nearest to `soll`
fn stelle(lo: f32, hi: f32, soll: f32, frei_da: &dyn Fn(f32) -> bool) -> Option<f32> {
    let (lo, hi) = (lo + TUER.0 + 0.1, hi - TUER.0 - 0.1);
    if hi < lo {
        return None;
    }
    let n = ((hi - lo) / 0.15) as usize + 1;
    (0..=n).map(|k| lo + (hi - lo) * k as f32 / n as f32).filter(|p| frei_da(*p)).min_by(|p, q| (p - soll).abs().total_cmp(&(q - soll).abs()))
}

/// the space before and behind a door in a wall: along it at p, the wall's two faces
fn vor_tuer(quer: bool, p: f32, faces: [f32; 2]) -> [Eck; 2] {
    let l = [p - TUER.0, p + TUER.0];
    [[faces[0] - VOR_TUER, faces[0]], [faces[1], faces[1] + VOR_TUER]].map(|f| if quer { Eck::neu(f, l) } else { Eck::neu(l, f) })
}

fn verbinden(b: &Bestand, haus: usize, was: &[Gestalt], r: &mut Riss, offen: &mut [[Vec<Offen>; 4]], verbunden: &[(usize, usize)]) {
    let h = &b.haeuser[haus];
    let teile = b.teile(h);
    let mut neu: Vec<Ort> = Vec::new();
    // (is there one no other building stands before)
    let mut frei = false;
    let null = b.lage.null(haus);
    // ---- who has a door or a gate of its own
    for f in 0..r.felder.len() {
        let i = r.felder[f].trakt;
        for n in 0..4 {
            for q in 0..offen[i][n].len() {
                let l = offen[i][n][q].loch;
                if !brauchbar(&offen[i][n], q) || l.y[0] > r.felder[f].hoehen[0] + 0.7 {
                    continue;
                }
                // (the room begins farther in: another wing cut it there)
                let (g, e) = (ganz(&teile[i]), r.felder[f].eck);
                if !teile[i].hat(merkmal::RUND) && match n { 0 => g.bis.1 - e.bis.1, 1 => g.bis.0 - e.bis.0, 2 => e.von.1 - g.von.1, _ => e.von.0 - g.von.0 } > 0.75 {
                    continue;
                }
                // (another wing stands before it)
                let w = wand(&teile[i], n);
                let m = 0.5 * (l.x[0] + l.x[1]);
                let halb = if l.was == Fuell::Tuer { (0.5 * (l.x[1] - l.x[0]) - 0.1).max(0.0) } else { 0.0 };
                if [(0.0f32, 0.05f32), (0.0, 0.6), (-halb, 0.05), (halb, 0.05), (-halb, 0.6), (halb, 0.6)].iter().any(|(a, b)| { let p = w.ort(m + a, *b); (0..teile.len()).any(|k| k != i && teile[k].ab < 0.05 && tafeln::steht(was, k) && innerhalb(&teile[k], p)) }) {
                    continue;
                }
                let a = laengs(n, m);
                // (a tower stands right behind it: on through that one's wall)
                let o = match dahinter(teile, was, i, n, a) {
                    Some((k, _, _, p)) => r.felder.iter().enumerate().filter(|q| q.1.trakt == k).find_map(|(feld, q)| Some(Ort { feld, stock: 0, zimmer: q.zimmer(0, teile[k].innen(p.0, p.1))? })),
                    None => hinter(&r.felder[f], f, n, a),
                };
                if let Some(o) = o {
                    betreten(r, &mut neu, o);
                    frei = frei || [0.35f32, 0.7, 1.05].iter().all(|weit| { let q = w.ort(m, *weit); lage::davor(b, haus, i, q.0, q.1) < null + l.y[0] + 0.6 });
                }
            }
        }
        // (round ones: their door looks to the front)
        if teile[i].hat(merkmal::RUND) && (teile[i].hat(merkmal::TUER) || matches!(was[i], Gestalt::Turm | Gestalt::Dreh)) && teile[i].ab < 0.05 {
            frei = true;
            betreten(r, &mut neu, Ort { feld: f, stock: 0, zimmer: 0 });
        }
    }
    for runde in 0..40 {
        ausbreiten(teile, r, &mut neu, verbunden);
        // ---- from wing to wing: a storey nobody gets to, beside one somebody is in
        let mut da = false;
        for f in 0..r.felder.len() {
            for s in 0..r.felder[f].grund.stock.len() {
                if r.felder[f].grund.stock[s].zimmer.iter().any(|z| z.da) || r.felder[f].grund.stock[s].zimmer.is_empty() {
                    continue;
                }
                if let Some(o) = zum_nachbarn(teile, was, r, offen, f, s, false) {
                    betreten(r, &mut neu, o);
                    da = true;
                    break;
                }
            }
            if da {
                break;
            }
        }
        // ---- out of a tower into what lies behind it
        if !da {
            for f in 0..r.felder.len() {
                if !tafeln::turm(teile, was, r.felder[f].trakt) && r.felder[f].zweck != Zweck::Turm {
                    continue;
                }
                let o = (0..r.felder[f].grund.stock.len()).filter(|s| r.felder[f].grund.stock[*s].zimmer.iter().any(|z| z.da)).collect::<Vec<_>>().into_iter().find_map(|s| zum_nachbarn(teile, was, r, offen, f, s, true));
                if let Some(o) = o {
                    betreten(r, &mut neu, o);
                    da = true;
                    break;
                }
            }
        }
        if da {
            continue;
        }
        // ---- a wing nobody gets into: a door from outside
        for f in 0..r.felder.len() {
            if r.felder[f].grund.stock[0].zimmer.iter().any(|z| z.da) || teile[r.felder[f].trakt].ab > 0.05 {
                continue;
            }
            if let Some(o) = von_aussen(b, haus, &r.felder[f], f, offen) {
                empfang(&mut r.felder[f], o.zimmer);
                betreten(r, &mut neu, o);
                da = true;
                break;
            }
        }
        if !da || runde > 38 {
            break;
        }
    }
    // ---- all its doors behind another building, a stable at the back of a barn: one more, beside them
    if !frei {
        for f in 0..r.felder.len() {
            let da = r.felder[f].grund.stock.first().is_some_and(|s| s.zimmer.iter().any(|z| z.da));
            if da && teile[r.felder[f].trakt].ab < 0.05 && let Some(o) = von_aussen(b, haus, &r.felder[f], f, offen) {
                empfang(&mut r.felder[f], o.zimmer);
                break;
            }
        }
    }
    // ---- behind a threshing floor: a way out of the rooms that does not lead through it
    if let [f, tenne] = &mut r.felder[..] && f.trakt == tenne.trakt && f.zweck == Zweck::Wohnen && tenne.zweck == Zweck::Hof {
        if f.grund.stock.first().is_some_and(|s| s.zimmer.iter().any(|z| z.da)) {
            if let Some(o) = von_aussen(b, haus, f, 0, offen) {
                empfang(f, o.zimmer);
            }
        }
    }
    // ---- what nobody gets to is not there
    for f in &mut r.felder {
        if f.grund.stock.iter().all(|s| !s.zimmer.iter().any(|z| z.da)) {
            f.grund = Grund::default();
        }
    }
}

fn betreten(r: &mut Riss, neu: &mut Vec<Ort>, o: Ort) {
    let z = &mut r.felder[o.feld].grund.stock[o.stock].zimmer[o.zimmer];
    if !z.da {
        z.da = true;
        neu.push(o);
    }
}

/// the room behind a place of a wing's outer wall on the ground
fn hinter(f: &Feld, nr: usize, n: usize, a: f32) -> Option<Ort> {
    let e = &f.eck;
    let p = match n { 0 => (a, e.bis.1 - 0.4), 1 => (e.bis.0 - 0.4, a), 2 => (a, e.von.1 + 0.4), _ => (e.von.0 + 0.4, a) };
    Some(Ort { feld: nr, stock: 0, zimmer: f.zimmer(0, p)? })
}

/// the tower that stands right behind a place of wing i's outer wall on the ground: which one, which of its walls, where along that, a stride into it
fn dahinter(teile: &[Trakt], was: &[Gestalt], i: usize, n: usize, a: f32) -> Option<(usize, usize, f32, P)> {
    let (t, e) = (&teile[i], ganz(&teile[i]));
    (0..teile.len()).filter(|&k| k != i && !tafeln::turm(teile, was, i) && tafeln::turm(teile, was, k) && was[k] == Gestalt::Kasten && gleichlaufend(t, &teile[k])).find_map(|k| {
        let g = hinueber(&teile[k], t, &ganz(&teile[k]));
        let (aus, an, drin) = match n { 0 => (e.bis.1 - g.bis.1, (a, g.bis.1), (a, g.bis.1 - 1.1)), 1 => (e.bis.0 - g.bis.0, (g.bis.0, a), (g.bis.0 - 1.1, a)), 2 => (g.von.1 - e.von.1, (a, g.von.1), (a, g.von.1 + 1.1)), _ => (g.von.0 - e.von.0, (g.von.0, a), (g.von.0 + 1.1, a)) };
        if !(0.0..1.1).contains(&aus) || !g.hat(drin, 0.95) && !g.hat(drin, 0.6) {
            return None;
        }
        let (seite, w, p) = (richtung(t, &teile[k], n), ort(t, an), ort(t, drin));
        let (u, v) = teile[k].innen(w.0, w.1);
        Some((k, seite, laengs(seite, if seite & 1 == 0 { u } else { v }), p))
    })
}

/// a door before a tower: the tower's wall behind it is open too, its own door there leads nowhere
fn vor_tuermen(teile: &[Trakt], was: &[Gestalt], offen: &mut [[Vec<Offen>; 4]]) {
    for i in 0..teile.len() {
        if teile[i].ab > 0.05 || was[i] != Gestalt::Kasten {
            continue;
        }
        for n in 0..4 {
            for q in 0..offen[i][n].len() {
                let l = offen[i][n][q].loch;
                if l.was != Fuell::Tuer || !brauchbar(&offen[i][n], q) || l.y[0] > 0.7 {
                    continue;
                }
                let Some((k, seite, x, _)) = dahinter(teile, was, i, n, laengs(n, 0.5 * (l.x[0] + l.x[1]))) else { continue };
                let halb = TUER.0.max(0.5 * (l.x[1] - l.x[0]));
                for o in offen[k][seite].iter_mut().filter(|o| matches!(o.loch.was, Fuell::Tuer | Fuell::Tor) && o.loch.y[0] < 0.7) {
                    o.zu = true;
                }
                offen[k][seite].insert(0, Offen { loch: Loch { was: Fuell::Leer, x: [x - halb, x + halb], y: [0.0, l.y[1].clamp(TUER.1, 2.9)], tief: 0.0 }, bogen: None, neu: false, zu: false });
            }
        }
    }
}

/// from the rooms somebody just came into on: through doors, up and down stairs, under arches
fn ausbreiten(teile: &[Trakt], r: &mut Riss, neu: &mut Vec<Ort>, verbunden: &[(usize, usize)]) {
    let mut spaet: Vec<Ort> = Vec::new();
    loop {
        // (halls first: a room is entered from the hall where it can be)
        let Some(o) = neu.pop().or_else(|| if spaet.is_empty() { None } else { Some(spaet.remove(0)) }) else { return };
        let art = r.felder[o.feld].grund.stock[o.stock].zimmer[o.zimmer].art;
        let halle = matches!(art, Raumart::Flur | Raumart::Treppenhaus);
        let andere = neu.iter().chain(spaet.iter()).any(|q| q.feld == o.feld && q.stock == o.stock && matches!(r.felder[q.feld].grund.stock[q.stock].zimmer[q.zimmer].art, Raumart::Flur | Raumart::Treppenhaus));
        if !halle && andere {
            spaet.push(o);
            continue;
        }
        // ---- stairs in it
        let eck = r.felder[o.feld].grund.stock[o.stock].zimmer[o.zimmer].eck;
        let schaechte: Vec<Schacht> = r.felder[o.feld].grund.schaechte.iter().copied().filter(|s| s.von <= o.stock && o.stock <= s.bis && r.felder[o.feld].am_schacht(o.stock, s) == Some(o.zimmer)).collect();
        for s in schaechte {
            for g in s.von..=s.bis {
                let f = &r.felder[o.feld];
                if g < f.grund.stock.len() {
                    if let Some(z) = f.am_schacht(g, &s) {
                        betreten(r, neu, Ort { feld: o.feld, stock: g, zimmer: z });
                    }
                }
            }
            // (up through a flat roof into the wing on it)
            let f = &r.felder[o.feld];
            if s.bis + 1 == f.hoehen.len() && !f.boden {
                let (y, t) = (f.hoehen[s.bis], f.trakt);
                let oben: Vec<Ort> = r.felder.iter().enumerate().filter(|(k, q)| *k != o.feld && q.trakt != t && (q.hoehen[0] - y).abs() < 0.6 && q.hoehen[0] > 0.5).map(|(k, _)| Ort { feld: k, stock: 0, zimmer: 0 }).collect();
                let p = ort(&teile[t], s.ort(-0.4, 0.0));
                for q in oben {
                    if let Some(z) = r.felder[q.feld].zimmer(0, teile[r.felder[q.feld].trakt].innen(p.0, p.1)) {
                        betreten(r, neu, Ort { zimmer: z, ..q });
                    }
                }
            }
        }
        // ---- arches
        let trakt = r.felder[o.feld].trakt;
        for (a, b) in verbunden {
            let ziel = if *a == trakt { *b } else if *b == trakt { *a } else { continue };
            if o.stock == 0 {
                if let Some(k) = r.felder.iter().position(|f| f.trakt == ziel && !f.grund.stock.is_empty()) {
                    betreten(r, neu, Ort { feld: k, stock: 0, zimmer: 0 });
                }
            }
        }
        // ---- its walls: openings that are there, doors to rooms nobody is in yet
        let mut sperren = Vec::new();
        r.felder[o.feld].sperren(o.stock, &mut sperren);
        for w in 0..r.felder[o.feld].grund.stock[o.stock].waende.len() {
            let s = &r.felder[o.feld].grund.stock[o.stock];
            let wd = &s.waende[w];
            let d = 0.5 * wd.dick();
            let quer = wd.quer;
            let (vorn, seite) = if quer { ((eck.bis.0 - (wd.bei - d)).abs(), (eck.von.0 - (wd.bei + d)).abs()) } else { ((eck.bis.1 - (wd.bei - d)).abs(), (eck.von.1 - (wd.bei + d)).abs()) };
            if vorn > 0.08 && seite > 0.08 {
                continue;
            }
            let (l0, l1) = if quer { (eck.von.1, eck.bis.1) } else { (eck.von.0, eck.bis.0) };
            // (into a flat's kitchen from its own hall, not from the house's corridor)
            let gang = art == Raumart::Flur && r.felder[o.feld].zweck == Zweck::Hoch && eck.breit().max(eck.tief()) > 7.0;
            let nachbarn: Vec<(usize, f32, f32)> = s.zimmer.iter().enumerate().filter(|(k, z)| *k != o.zimmer && !z.da && !(gang && z.art == Raumart::Kueche) && {
                if quer { if vorn < 0.08 { (z.eck.von.0 - (wd.bei + d)).abs() < 0.08 } else { (z.eck.bis.0 - (wd.bei - d)).abs() < 0.08 } } else if vorn < 0.08 { (z.eck.von.1 - (wd.bei + d)).abs() < 0.08 } else { (z.eck.bis.1 - (wd.bei - d)).abs() < 0.08 }
            }).map(|(k, z)| if quer { (k, z.eck.von.1.max(l0).max(wd.von), z.eck.bis.1.min(l1).min(wd.bis)) } else { (k, z.eck.von.0.max(l0).max(wd.von), z.eck.bis.0.min(l1).min(wd.bis)) }).collect();
            for (k, lo, hi) in nachbarn {
                let wd = &r.felder[o.feld].grund.stock[o.stock].waende[w];
                if hi - lo < 1.0 {
                    continue;
                }
                // (an opening that is there already)
                if wd.offen.iter().any(|q| q[0] > lo - 0.1 && q[1] < hi + 0.1) {
                    betreten(r, neu, Ort { zimmer: k, ..o });
                    continue;
                }
                let faces = [wd.bei - d, wd.bei + d];
                let frei_da = |p: f32| {
                    let v = vor_tuer(quer, p, faces);
                    !sperren.iter().any(|q| v.iter().any(|e| q.trifft(e, 0.02))) && !wd.offen.iter().any(|q| q[0] < p + 0.7 && q[1] > p - 0.7)
                };
                if let Some(p) = stelle(lo, hi, 0.5 * (lo + hi), &frei_da) {
                    r.felder[o.feld].grund.stock[o.stock].waende[w].offen.push([p - TUER.0, p + TUER.0, TUER.1]);
                    betreten(r, neu, Ort { zimmer: k, ..o });
                }
            }
        }
    }
}

/// a door from a storey nobody is in to another wing's room somebody is in, on the same height.  `hinaus`: the other way round, from a tower somebody is in to a
/// room of the wing it stands in where nobody is
fn zum_nachbarn(teile: &[Trakt], was: &[Gestalt], r: &mut Riss, offen: &mut [[Vec<Offen>; 4]], f: usize, s: usize, hinaus: bool) -> Option<Ort> {
    let a = &r.felder[f];
    if s >= a.hoehen.len() || a.boden && s + 1 == a.grund.stock.len() {
        return None;
    }
    let (ta, y) = (a.trakt, a.boden_bei(s));
    if tafeln::rundlich(was[ta]) {
        return None;
    }
    let mut best: Option<(f32, usize, usize, f32, usize, usize, usize)> = None;
    for (k, q) in r.felder.iter().enumerate() {
        if k == f || !gleichlaufend(&teile[ta], &teile[q.trakt]) || teile[q.trakt].hat(merkmal::RUND) || teile[ta].hat(merkmal::RUND) {
            continue;
        }
        let Some(m) = (0..q.grund.stock.len().min(q.hoehen.len())).find(|m| (q.boden_bei(*m) - y).abs() < 0.26 && !(q.boden && m + 1 == q.grund.stock.len())) else { continue };
        let e = hinueber(&teile[q.trakt], &teile[ta], &q.eck);
        let (mut sa, mut sb) = (Vec::new(), Vec::new());
        a.sperren(s, &mut sa);
        q.sperren(m, &mut sb);
        // (this wing is a tower that stands in the other's room)
        let g = ganz(&teile[ta]);
        let im_raum = hinueber(&teile[ta], &teile[q.trakt], &g);
        let turm = q.steht.iter().any(|x| x.fasst(&im_raum) && im_raum.fasst(x));
        if hinaus && !turm {
            continue;
        }
        if turm {
            sb.retain(|x| !(x.fasst(&im_raum) && im_raum.fasst(x)));
        }
        for seite in 0..4 {
            let quer = seite & 1 == 1;
            // (from this wing's inner face to the other one's)
            let faces = if turm { match seite { 0 => [a.eck.bis.1, g.bis.1], 1 => [a.eck.bis.0, g.bis.0], 2 => [g.von.1, a.eck.von.1], _ => [g.von.0, a.eck.von.0] } } else { match seite { 0 => [a.eck.bis.1, e.von.1], 1 => [a.eck.bis.0, e.von.0], 2 => [e.bis.1, a.eck.von.1], _ => [e.bis.0, a.eck.von.0] } };
            if !(-0.05..=1.5).contains(&(faces[1] - faces[0])) {
                continue;
            }
            let (lo, hi) = if quer { (a.eck.von.1.max(e.von.1), a.eck.bis.1.min(e.bis.1)) } else { (a.eck.von.0.max(e.von.0), a.eck.bis.0.min(e.bis.0)) };
            let raeume = |p: f32| -> Option<(usize, usize)> {
                let v = vor_tuer(quer, p, faces);
                let (hier, dort) = if matches!(seite, 0 | 1) { (v[0], v[1]) } else { (v[1], v[0]) };
                let dort = hinueber(&teile[ta], &teile[q.trakt], &dort);
                if sa.iter().any(|x| x.trifft(&hier, 0.02)) || sb.iter().any(|x| x.trifft(&dort, 0.02)) {
                    return None;
                }
                let z = a.grund.stock[s].zimmer.iter().position(|z| z.da == hinaus && z.eck.fasst(&hier))?;
                let w = q.grund.stock[m].zimmer.iter().position(|z| z.da != hinaus && z.eck.fasst(&dort))?;
                Some((z, w))
            };
            let soll = 0.5 * (lo + hi);
            if let Some(p) = stelle(lo, hi, soll, &|p| raeume(p).is_some()) {
                let (z, w) = raeume(p)?;
                // (rather from a hall)
                let mehr = if q.grund.stock[m].zimmer[w].art == Raumart::Flur { 0.0 } else { 3.0 } + if a.grund.stock[s].zimmer[z].art == Raumart::Flur { 0.0 } else { 1.0 };
                if best.is_none_or(|b| mehr < b.0) {
                    best = Some((mehr, k, seite, p, z, m, w));
                }
            }
        }
    }
    let (_, k, seite, p, z, m, dort) = best?;
    let tb = r.felder[k].trakt;
    let yb = r.felder[k].boden_bei(m);
    let loch = |x: f32| Offen { loch: Loch { was: Fuell::Leer, x: [x - TUER.0, x + TUER.0], y: [y.min(yb), y.max(yb) + TUER.1], tief: 0.0 }, bogen: None, neu: false, zu: false };
    // ---- through every wall between them: theirs, a bay's that stands there, the one on the edge
    let hin = WEGE[seite];
    let innen = { let e = &r.felder[f].eck; match seite { 0 => (p, e.bis.1), 1 => (e.bis.0, p), 2 => (p, e.von.1), _ => (e.von.0, p) } };
    // (its own outer face, where the wing was not cut)
    let bis = { let e = hinueber(&teile[tb], &teile[ta], &r.felder[k].eck); let g = { let (g, i) = (ganz(&teile[ta]), &r.felder[f].eck); let nah = |a: f32, b: f32| if (a - b).abs() > 0.75 { b } else { a }; Eck { von: (nah(g.von.0, i.von.0), nah(g.von.1, i.von.1)), bis: (nah(g.bis.0, i.bis.0), nah(g.bis.1, i.bis.1)) } }; let raus = match seite { 0 => e.von.1.max(g.bis.1), 1 => e.von.0.max(g.bis.0), 2 => -e.bis.1.min(g.von.1), _ => -e.bis.0.min(g.von.0) }; raus - (innen.0 * hin.0 + innen.1 * hin.1) };
    let (von, nach) = (ort(&teile[ta], innen), ort(&teile[ta], (innen.0 + hin.0, innen.1 + hin.1)));
    let hin = (nach.0 - von.0, nach.1 - von.1);
    for (i, t) in teile.iter().enumerate() {
        if t.hat(merkmal::RUND) || !gleichlaufend(t, &teile[ta]) {
            continue;
        }
        for n in 0..4 {
            let w = wand(t, n);
            let d = (w.m.0 - von.0, w.m.1 - von.1);
            let (weit, a) = (d.0 * hin.0 + d.1 * hin.1, -(d.0 * w.u.0 + d.1 * w.u.1));
            if (w.aus.0 * hin.0 + w.aus.1 * hin.1).abs() > 0.9 && weit > -0.1 && weit < bis.max(0.0) + 0.1 && a.abs() < w.halb + TUER.0 - 0.02 {
                // (one that ends in the way: that piece of it)
                let mut o = loch(a);
                o.loch.x = o.loch.x.map(|x| x.clamp(-w.halb, w.halb));
                offen[i][n].insert(0, o);
            }
        }
    }
    let frei = [(-0.95, -TUER.0 - 0.05), (bis.max(0.0) + 0.95, TUER.0 + 0.05)].map(|(weit, quer)| (von.0 + weit * hin.0 - quer * hin.1, von.1 + weit * hin.1 + quer * hin.0));
    for (nr, g) in r.felder.iter_mut().enumerate() {
        let t = &teile[g.trakt];
        if !gleichlaufend(t, &teile[ta]) {
            continue;
        }
        if nr == f || nr == k {
            let q = frei.map(|p| t.innen(p.0, p.1));
            g.durch.push((if nr == f { y } else { yb }, Eck::neu([q[0].0, q[1].0], [q[0].1, q[1].1])));
        }
        let q = t.innen(von.0 + 0.5 * bis.max(0.0) * hin.0, von.1 + 0.5 * bis.max(0.0) * hin.1);
        let laengs = (t.hin.0 * hin.0 + t.hin.1 * hin.1).abs() > 0.5;
        let hoehe = if g.trakt == ta { y } else if g.trakt == tb { yb } else { continue };
        for w in g.grenzen.iter_mut().filter(|w| w.quer != laengs) {
            let (bei, ab) = if w.quer { (q.1, q.0) } else { (q.0, q.1) };
            if bei > w.von - 0.1 && bei < w.bis + 0.1 && (ab - w.bei).abs() < 0.8 {
                w.offen.push([bei - TUER.0, bei + TUER.0, hoehe]);
            }
        }
    }
    Some(if hinaus { Ort { feld: k, stock: m, zimmer: dort } } else { Ort { feld: f, stock: s, zimmer: z } })
}

/// one does not come in from outside through a bedroom or a bath: that room and the kitchen (else the living room) change what they are
fn empfang(f: &mut Feld, zimmer: usize) {
    let Some(s) = f.grund.stock.first_mut() else { return };
    let art = s.zimmer[zimmer].art;
    if !matches!(art, Raumart::Schlafen | Raumart::Bad) {
        return;
    }
    if let Some(k) = [Raumart::Kueche, Raumart::Wohnen].iter().find_map(|w| s.zimmer.iter().position(|z| z.art == *w)) {
        s.zimmer[zimmer].art = s.zimmer[k].art;
        s.zimmer[k].art = art;
    }
}

/// a door into a wing that has none: where no neighbour stands, no wall, no stairs behind it, rather between two windows, rather at its back, rather into a hall
/// or a kitchen
fn von_aussen(b: &Bestand, haus: usize, f: &Feld, nr: usize, offen: &mut [[Vec<Offen>; 4]]) -> Option<Ort> {
    let h = &b.haeuser[haus];
    let t = &b.teile(h)[f.trakt];
    let null = b.lage.null(haus);
    if t.hat(merkmal::RUND) {
        // (a round one by itself: a door in its front; a drum over a roof has none)
        let r = 0.5 * t.breit.min(t.tief);
        let vorn = ort(t, (0.0, r + 0.6));
        if r < 1.6 || b.teile(h).iter().enumerate().any(|(k, q)| k != f.trakt && q.ab < 0.05 && (innerhalb(q, (t.x, t.z)) || innerhalb(q, vorn))) || lage::davor(b, haus, f.trakt, vorn.0, vorn.1) > null + 0.4 {
            return None;
        }
        let loch = Loch { was: Fuell::Tuer, x: [-TUER.0, TUER.0], y: [f.hoehen[0], f.hoehen[0] + TUER.1], tief: 0.0 };
        offen[f.trakt][0].insert(0, Offen { loch, bogen: None, neu: true, zu: false });
        return Some(Ort { feld: nr, stock: 0, zimmer: 0 });
    }
    let mut sperren = Vec::new();
    f.sperren(0, &mut sperren);
    let g = ganz(t);
    let mut best: Option<(f32, usize, f32, Ort)> = None;
    for n in [2usize, 0, 1, 3] {
        let w = wand(t, n);
        let e = &f.eck;
        let (lo, hi, innen, aussen) = match n { 0 => (e.von.0, e.bis.0, e.bis.1, g.bis.1), 1 => (e.von.1, e.bis.1, e.bis.0, g.bis.0), 2 => (e.von.0, e.bis.0, e.von.1, g.von.1), _ => (e.von.1, e.bis.1, e.von.0, g.von.0) };
        if (aussen - innen).abs() > 0.75 {
            continue;
        }
        let fenster: Vec<[f32; 2]> = offen[f.trakt][n].iter().filter(|o| o.loch.y[0] < f.hoehen[0] + 2.2 && o.loch.y[1] > f.hoehen[0]).map(|o| { let x = [laengs(n, o.loch.x[0]), laengs(n, o.loch.x[1])]; [x[0].min(x[1]), x[0].max(x[1])] }).collect();
        for (ohne, preis) in [(true, 0.0f32), (false, 6.0)] {
            let pfeiler = if ohne { frei(&fenster, lo, hi) } else { alloc::vec![[lo, hi]] };
            for q in pfeiler {
                let raeume = |p: f32| -> Option<usize> {
                    let quer = n & 1 == 1;
                    let v = vor_tuer(quer, p, [innen, innen]);
                    let hier = if matches!(n, 0 | 1) { v[0] } else { v[1] };
                    // (nothing before it outside)
                    let a = laengs(n, p);
                    if [-0.6f32, 0.0, 0.6].iter().any(|d| [0.3f32, 1.2].iter().any(|weit| { let q = w.ort(a + d, *weit); lage::davor(b, haus, f.trakt, q.0, q.1) > null + f.hoehen[0] + 0.4 })) || sperren.iter().any(|x| x.trifft(&hier, 0.02)) {
                        return None;
                    }
                    f.grund.stock[0].zimmer.iter().position(|z| z.eck.fasst(&hier))
                };
                if let Some(p) = stelle(q[0], q[1], 0.5 * (q[0] + q[1]), &|p| raeume(p).is_some()) {
                    let z = raeume(p)?;
                    let art = f.grund.stock[0].zimmer[z].art;
                    let kosten = preis + match art { Raumart::Flur => 0.0, Raumart::Kueche => 0.8, Raumart::Wohnen => 1.6, Raumart::Bad => 2.6, _ => 2.0 } + if n == 2 { 0.0 } else { 0.7 };
                    if best.is_none_or(|b| kosten < b.0) {
                        best = Some((kosten, n, p, Ort { feld: nr, stock: 0, zimmer: z }));
                    }
                }
            }
        }
    }
    let (_, n, p, o) = best?;
    let x = laengs(n, p);
    let hoch = (f.hoehen[1] - f.hoehen[0] - 0.15).min(TUER.1);
    offen[f.trakt][n].insert(0, Offen { loch: Loch { was: Fuell::Tuer, x: [x - TUER.0, x + TUER.0], y: [f.hoehen[0], f.hoehen[0] + hoch], tief: 0.0 }, bogen: None, neu: true, zu: false });
    Some(o)
}

// ---- an open tower of beams: flights to and fro between its legs, a landing at the end of each, up to its platform

/// its flights: to which side of its middle they go (1, -1), how far beside the middle, from .. to, how far along they go
struct Lauf {
    s: f32,
    z: f32,
    unten: f32,
    oben: f32,
    lang: f32,
}

/// as the picture draws them (one for every three metres); the last one ends at the platform.  `t`: the tower
fn laeufe(t: &Trakt, plattform: f32) -> Vec<Lauf> {
    let (r, h) = (0.5 * t.breit, t.traufe());
    let zahl = ((h / 3.0) as usize).max(1);
    let mut v = Vec::new();
    for k in 0..zahl {
        let (unten, oben) = (h * k as f32 / zahl as f32, h * (k + 1) as f32 / zahl as f32);
        if unten > plattform - 0.3 {
            break;
        }
        let ende = oben.min(plattform);
        let s = if k & 1 == 0 { 1.0 } else { -1.0 };
        v.push(Lauf { s, z: -0.48 * s, unten, oben: ende, lang: 1.24 * r * (ende - unten) / (oben - unten) });
    }
    v
}

/// where the platform is open for whoever comes up
pub(super) fn turmloch(t: &Trakt, plattform: f32) -> Vec<Eck> {
    let v = laeufe(t, plattform);
    let r = 0.5 * t.breit;
    let Some(l) = v.last() else { return Vec::new() };
    let lane = |z: f32| if z > 0.0 { [0.0, 0.95] } else { [-0.95, 0.0] };
    let am = -l.s * 0.62 * r;
    let mut aus = alloc::vec![Eck::neu([-l.s * 1.2 * r, am + l.s * l.lang], lane(l.z))];
    if v.len() > 1 {
        // (as far back over the flight before it as a man on it would knock his head)
        let vor = &v[v.len() - 2];
        let kopf = (2.05 - (plattform - 0.2 - vor.oben)) * vor.lang / (vor.oben - vor.unten) + 0.3;
        aus.push(Eck::neu([-l.s * 1.2 * r, l.s * (kopf - 0.62 * r).clamp(0.0, 0.62 * r)], lane(-l.z)));
    }
    aus
}

fn balkenturm(x: &mut Bau) {
    let t = x.teile[0];
    let Some(oben) = x.teile.iter().find(|q| q.ab > 0.05).copied() else { return };
    let platte = oben.ab + 0.4;
    let r = 0.5 * t.breit;
    let v = laeufe(&t, platte);
    let b = 0.29 * r;
    for (k, l) in v.iter().enumerate() {
        // (the first one goes on into the ground)
        let tiefer = if k == 0 { 0.6 } else { 0.0 };
        let mehr = tiefer * l.lang / (l.oben - l.unten);
        let p = ort(&t, (-l.s * (0.62 * r + mehr), l.z));
        let hin = (-t.hin.1 * l.s, t.hin.0 * l.s);
        x.a.treppen.push(Treppe { trakt: 0, geschoss: k as u8, fuss: [p.0, l.unten - tiefer, p.1], hin, breit: 0.84, lang: l.lang + mehr, hoch: l.oben - l.unten + tiefer, glatt: false });
        if k + 1 < v.len() {
            let e = ort(&t, (l.s * (0.62 * r + 2.0 * b), 0.95));
            let (u, w) = ([t.hin.1 * l.s, 0.0, -t.hin.0 * l.s], [-t.hin.0 * l.s, 0.0, -t.hin.1 * l.s]);
            // (u x v looks up on either side)
            let e = if l.s > 0.0 { e } else { ort(&t, (l.s * (0.62 * r + 2.0 * b), -0.95)) };
            let mut q = tafeln::leer(Rolle::Decke, Bauart::Holz, 0, k + 1, [e.0, l.oben, e.1], u, w);
            q.dick = [0.02, 0.08];
            x.a.neu(q, &tafeln::linien(2.0 * b, &[], x.je), &tafeln::linien(1.9, &[], x.je));
        }
    }
}

/// its platform is a room that looks out on four sides
fn plattform(x: &mut Bau) {
    let t = x.teile[0];
    let Some(oben) = x.teile.iter().find(|q| q.ab > 0.05).copied() else { return };
    let platte = oben.ab + 0.4;
    let (a, c) = (0.5 * oben.breit, 0.5 * oben.tief);
    let plaetze = (0..4).map(|n| {
        let w = WEGE[n];
        let (o, z) = (ort(&oben, (w.0 * (a - 0.45), w.1 * (c - 0.45))), ort(&oben, (w.0 * a, w.1 * c)));
        let l = sqrt((z.0 - o.0) * (z.0 - o.0) + (z.1 - o.1) * (z.1 - o.1));
        ([o.0, platte, o.1], ((z.0 - o.0) / l, (z.1 - o.1) / l))
    }).collect();
    let nr = x.teile.iter().position(|q| q.ab > 0.05).unwrap_or(0);
    x.a.raeume.push(Raum { art: Raumart::Flur, trakt: nr as u8, geschoss: 0, von: (-a, -c), bis: (a, c), unten: platte, oben: t.traufe(), plaetze });
}

// ---- the sheets for it

/// a storey somebody gets to: the Feld, the storey, its floor, how high it is
pub(super) type Belegt = (usize, usize, f32, f32);

/// floors, inner walls, posts, stairs; the storeys that have rooms
pub(super) fn bauen(x: &mut Bau, r: &Riss) -> Vec<Belegt> {
    let mut zimmer = Vec::new();
    if x.was[0] == Gestalt::Platte && x.h.art == Hausart::Aussichtsturm {
        balkenturm(x);
    }
    // ---- a wing over a passage nobody gets up to: its underside
    for i in 0..x.teile.len() {
        let t = x.teile[i];
        if t.ab > 0.05 && x.was[i] == Gestalt::Kasten && !r.felder.iter().any(|f| f.trakt == i && !f.grund.stock.is_empty()) {
            let e = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|e| { let q = t.ecke(e.0, e.1); [q.0, t.ab + 0.02, q.1] });
            x.flaeche(i, Rolle::Decke, decke(x.h, &t, Zweck::Wohnen), &e, [0.0, 1.0, 0.0], Fuell::Stoff);
        }
    }
    for (i, t) in x.teile.iter().enumerate() {
        if t.ab < 0.05 && (tafeln::steht(&x.was, i) || matches!(x.was[i], Gestalt::Dreh | Gestalt::Ruine | Gestalt::Rohbau(_))) {
            // ---- (the strip behind its gates in pieces: ramps, floor between them)
            let g = ganz(t);
            let leer = Schraeg::default();
            let s = r.felder.iter().find(|f| f.trakt == i).map_or(&leer, |f| &f.schraeg);
            let ab = g.bis.1 - s.tief;
            let mut neu = |von: P, bis: P, oben: f32| if bis.0 > von.0 + 0.02 && bis.1 > von.1 + 0.02 { x.a.sohlen.push(Sohle { trakt: i as u8, von, bis, oben }) };
            neu(g.von, (g.bis.0, ab), 0.0);
            let mut u = g.von.0;
            for (q, d) in &s.rampen {
                neu((u, ab), (q[0], g.bis.1), 0.0);
                neu((q[0], g.bis.1 - SCHWELLE), (q[1], g.bis.1), -d);
                u = q[1];
                let o = ort(t, (0.5 * (q[0] + q[1]), g.bis.1 - SCHWELLE));
                x.a.treppen.push(Treppe { trakt: i as u8, geschoss: 0, fuss: [o.0, -d, o.1], hin: (-t.hin.0, -t.hin.1), breit: q[1] - q[0], lang: s.tief - SCHWELLE, hoch: *d, glatt: true });
            }
            neu((u, ab), g.bis, 0.0);
        }
    }
    for (k, f) in r.felder.iter().enumerate() {
        if x.a.fuell.len() > ZUVIEL && x.je < 3.9 {
            return zimmer;
        }
        einbauen(x, k, f, &mut zimmer);
    }
    for &(i, k) in &r.buchten {
        if let Some(f) = r.felder.iter().find(|f| f.trakt == k) {
            bucht(x, i, f);
        }
    }
    zimmer
}

/// the rooms, what stands in them
pub(super) fn einrichten(x: &mut Bau, r: &Riss, zimmer: &[Belegt]) {
    if x.was[0] == Gestalt::Platte && x.h.art == Hausart::Aussichtsturm {
        plattform(x);
    }
    let mut vorher: Vec<(usize, Vorlage)> = Vec::new();
    for &(k, s, y, hoch) in zimmer {
        moeblieren(x, k, &r.felder[k], s, y, hoch, &mut vorher);
    }
}

/// what a storey's furniture went by, and what came of it: the same storey two floors up gets the same (rooms: which, what stands in them)
struct Vorlage {
    hoch: f32,
    frei: Vec<Eck>,
    fest: Vec<Eck>,
    tueren: Vec<P>,
    fenster: [Vec<[f32; 2]>; 4],
    zimmer: Vec<Zimmer>,
    stuecke: Vec<(usize, Stueck)>,
}

/// how a building's floors are made
fn decke(h: &Haus, t: &Trakt, z: Zweck) -> Bauart {
    let st = bauart(t, h.art);
    if matches!(st, Bauart::Beton | Bauart::Glasbau) || t.geschosse > 5 || matches!(z, Zweck::Hoch | Zweck::Saal) || t.traufe() > 4.0 && h.wurf.is_multiple_of(3) && !matches!(st, Bauart::Holz | Bauart::Fachwerk) { Bauart::Beton } else { Bauart::Holz }
}

fn einbauen(x: &mut Bau, nr: usize, f: &Feld, zimmer: &mut Vec<Belegt>) {
    let (h, i) = (x.h, f.trakt);
    let t = x.teile[i];
    let st = bauart(&t, h.art);
    let deckenart = decke(h, &t, f.zweck);
    let dick = deckenart.dick();
    let da = |s: usize| f.grund.stock.get(s).is_some_and(|q| q.zimmer.iter().any(|z| z.da));
    let n = f.hoehen.len() - 1;
    let auf = |p: P, y: f32| { let q = ort(&t, p); [q.0, y, q.1] };
    let (vorn, quer) = ([t.hin.0, 0.0, t.hin.1], [-t.hin.1, 0.0, t.hin.0]);
    let minus = |v: [f32; 3]| v.map(|x| -x);
    // ---- floors: over the ground, wherever somebody gets to; a ceiling under a roof that is not the ceiling itself
    for s in 0..=n {
        let y = f.hoehen[s];
        let schraeg = !matches!(t.dach, Dachform::Ohne | Dachform::Flach);
        let noetig = if s == 0 { y > 0.5 && (t.ab > 0.05 || y < 1.5) } else if s < n || f.boden { da(s) } else { schraeg && !f.offen && x.was[i] == Gestalt::Kasten };
        if !noetig {
            continue;
        }
        let p = &f.platte;
        // (stairs of the wing below come up through the lowest one)
        let loecher: Vec<Eck> = f.grund.schaechte.iter().filter(|q| q.von < s && s <= q.bis || s == 0 && t.ab > 0.05).map(|q| q.eck).chain(f.loch.filter(|_| s == 0)).chain(f.steht.iter().copied().filter(|_| t.ab < 0.05)).collect();
        // (from its right front corner to the left and to the back: u x v looks up)
        let lx: Vec<f32> = loecher.iter().flat_map(|q| [p.bis.0 - q.von.0, p.bis.0 - q.bis.0]).collect();
        let ly: Vec<f32> = loecher.iter().flat_map(|q| [p.bis.1 - q.von.1, p.bis.1 - q.bis.1]).collect();
        let (lx, ly) = (tafeln::linien(p.breit(), &lx, x.je), tafeln::linien(p.tief(), &ly, x.je));
        let nr = x.a.neu(tafeln::leer(Rolle::Decke, deckenart, i, s, auf(p.bis, y), minus(quer), minus(vorn)), &lx, &ly);
        let q = x.a.tafeln[nr];
        let rund = t.hat(merkmal::RUND);
        for b in 0..q.nv() {
            for a in 0..q.nu() {
                let m = x.a.mitte(&q, a, b);
                let o = (p.bis.0 - m[0], p.bis.1 - m[1]);
                if loecher.iter().any(|l| l.hat(o, 0.0)) || rund && sqrt(o.0 * o.0 + o.1 * o.1) > 0.5 * p.breit() {
                    x.a.fuell[q.nr(a, b)] = Fuell::Leer;
                }
            }
        }
    }
    // ---- walls, posts, stairs, rooms storey by storey
    let traegt = match st { Bauart::Beton => st, Bauart::Holz | Bauart::Leicht => Bauart::Holz, Bauart::Blech | Bauart::Glasbau => Bauart::Beton, Bauart::Fachwerk => st, _ => Bauart::Ziegel };
    for (s, stock) in f.grund.stock.iter().enumerate() {
        if !da(s) {
            continue;
        }
        let y = f.hoehen[s];
        // (up to the next floor there is)
        let mut hoch = (s + 1..=n).find(|k| *k == n || da(*k)).map_or(t.traufe() + t.dachhoch - y, |k| f.hoehen[k] - y);
        let decke_da = s < n && !(f.offen && (s + 1..n).all(|k| !da(k)));
        if decke_da {
            hoch -= dick[0] + dick[1];
        }
        let grenzen: Vec<Zwischen> = f.grenzen.iter().map(|w| Zwischen { offen: w.offen.iter().filter(|o| (o[2] - y).abs() < 0.3).map(|o| [o[0], o[1], TUER.1]).collect(), ..w.clone() }).collect();
        if s < n {
            for w in stock.waende.iter().chain(&grenzen) {
                // (one before a hall goes on past the floor between two storeys: from there one would see its edge)
                let voll = if w.grenze && decke_da && s + 1 < n { hoch + dick[0] + dick[1] } else { hoch };
                wand_innen(x, i, s, w, y, if w.hoch > 0.0 { w.hoch.min(voll) } else { voll }, if w.traegt { traegt } else { Bauart::Leicht });
            }
        }
        for p in &stock.pfosten {
            let oben = if f.offen && s + 1 == n { t.traufe() - y } else { hoch };
            x.stuetze(i, *p, [y, y + oben], 0.15, if matches!(deckenart, Bauart::Beton) || st == Bauart::Blech { Bauart::Beton } else { Bauart::Holz });
        }
        for q in f.grund.schaechte.iter().filter(|q| q.von <= s && s < q.bis) {
            let h = f.hoehen[s + 1] - y;
            let lauf = q.lang() - q.podest;
            let hin = WEGE[q.hin];
            let hin = { let (a, e) = (ort(&t, (0.0, 0.0)), ort(&t, hin)); (e.0 - a.0, e.1 - a.1) };
            let b = 0.5 * q.breit() - 0.03;
            let mut neu = |p: P, y: f32, hin: P, breit: f32, lang: f32, hoch: f32| x.a.treppen.push(Treppe { trakt: i as u8, geschoss: s as u8, fuss: auf(p, y), hin, breit, lang, hoch, glatt: false });
            neu(q.ort(0.0, q.links * 0.25 * q.breit()), y, hin, b, lauf, 0.5 * h);
            neu(q.ort(lauf, 0.0), y + 0.5 * h, hin, q.breit(), q.podest, 0.0);
            neu(q.ort(lauf, -q.links * 0.25 * q.breit()), y + 0.5 * h, (-hin.0, -hin.1), b, lauf, 0.5 * h);
        }
        zimmer.push((nr, s, y, hoch));
    }
}

fn wand_innen(x: &mut Bau, i: usize, s: usize, w: &Zwischen, y: f32, hoch: f32, st: Bauart) {
    let t = x.teile[i];
    let d = 0.5 * w.dick();
    let auf = |p: P| { let q = ort(&t, p); [q.0, y, q.1] };
    let l = w.bis - w.von;
    if l < 0.2 || hoch < 0.3 {
        return;
    }
    // (u x up looks to the right of a wall across, to the back of one along the wing)
    let (o, u) = if w.quer { (auf((w.bei + d, w.von)), [t.hin.0, 0.0, t.hin.1]) } else { (auf((w.von, w.bei - d)), [-t.hin.1, 0.0, t.hin.0]) };
    let hart: Vec<f32> = w.offen.iter().flat_map(|q| [q[0] - w.von, q[1] - w.von]).collect();
    let auf: Vec<f32> = w.offen.iter().map(|q| q[2]).collect();
    let mut blatt = tafeln::leer(Rolle::Innen, st, i, s, o, u, [0.0, 1.0, 0.0]);
    blatt.dick = [0.02, w.dick() - 0.02];
    let (lx, ly) = (tafeln::linien(l, &hart, x.je), tafeln::linien(hoch, &auf, x.je));
    let n = x.a.neu(blatt, &lx, &ly);
    let q = x.a.tafeln[n];
    for b in 0..q.nv() {
        for a in 0..q.nu() {
            let m = x.a.mitte(&q, a, b);
            if w.offen.iter().any(|o| m[0] + w.von > o[0] && m[0] + w.von < o[1] && m[1] < o[2]) {
                x.a.fuell[q.nr(a, b)] = Fuell::Leer;
            }
        }
    }
}

/// the rooms of a storey with what stands in them
fn moeblieren(x: &mut Bau, nr: usize, f: &Feld, s: usize, y: f32, hoch: f32, vorher: &mut Vec<(usize, Vorlage)>) {
    let stock = &f.grund.stock[s];
    let (h, i) = (x.h, f.trakt);
    let t = x.teile[i];
    let mut stuecke: Vec<Stueck> = Vec::new();
    let mut alle: Vec<(usize, Stueck)> = Vec::new();
    // ---- what has to stay free: stairs, doors, gates' lanes
    let mut frei: Vec<Eck> = Vec::new();
    f.sperren(s, &mut frei);
    frei.extend(f.grund.schaechte.iter().filter(|q| q.von <= s && s <= q.bis).map(|q| q.vor(1.05)));
    for w in stock.waende.iter().chain(&f.grenzen) {
        let d = 0.5 * w.dick();
        for o in w.offen.iter().filter(|o| !w.grenze || (o[2] - y).abs() < 0.3) {
            let l = [o[0] - 0.05, o[1] + 0.05];
            let q = [w.bei - d - 0.95, w.bei + d + 0.95];
            frei.push(if w.quer { Eck::neu(q, l) } else { Eck::neu(l, q) });
        }
    }
    frei.extend(f.durch.iter().filter(|q| (q.0 - y).abs() < 0.3).map(|q| q.1));
    if s == 0 && !f.schraeg.rampen.is_empty() {
        frei.push(Eck { von: (f.eck.von.0, 0.5 * t.tief - f.schraeg.tief), bis: f.eck.bis });
    }
    let mut fest: Vec<Eck> = Vec::new();
    f.sperren(s, &mut fest);
    let mut tueren: Vec<P> = Vec::new();
    for w in stock.waende.iter().chain(&f.grenzen) {
        let d = 0.5 * w.dick() + 0.35;
        for o in w.offen.iter().filter(|o| !w.grenze || (o[2] - y).abs() < 0.3) {
            let m = 0.5 * (o[0] + o[1]);
            tueren.extend(if w.quer { [(w.bei - d, m), (w.bei + d, m)] } else { [(m, w.bei - d), (m, w.bei + d)] });
        }
    }
    tueren.extend(f.grund.schaechte.iter().filter(|q| q.von <= s && s <= q.bis).map(|q| q.ort(-0.4, 0.0)));
    for (_, q) in f.durch.iter().filter(|q| (q.0 - y).abs() < 0.3) {
        // (both its ends: one of them is in this wing)
        let (m, quer) = (q.mitte(), q.breit() > q.tief());
        tueren.extend(if quer { [(q.von.0 + 0.6, m.1), (q.bis.0 - 0.6, m.1)] } else { [(m.0, q.von.1 + 0.6), (m.0, q.bis.1 - 0.6)] });
    }
    let mut fenster: [Vec<[f32; 2]>; 4] = Default::default();
    let e = f.eck;
    if !t.hat(merkmal::RUND) {
        for n in 0..4 {
            for o in &x.offen[i][n] {
                let l = &o.loch;
                if l.y[0] > y + 2.0 || l.y[1] < y + 0.2 {
                    continue;
                }
                let q = [laengs(n, l.x[0]), laengs(n, l.x[1])];
                let q = [q[0].min(q[1]), q[0].max(q[1])];
                if l.was == Fuell::Scheibe {
                    fenster[n].push(q);
                    continue;
                }
                let weit = match l.was { Fuell::Tor => if n & 1 == 0 { e.tief() } else { e.breit() }.min(16.0), _ => 1.1 };
                let m = 0.5 * (q[0] + q[1]);
                tueren.push(match n { 0 => (m, e.bis.1 - 0.35), 1 => (e.bis.0 - 0.35, m), 2 => (m, e.von.1 + 0.35), _ => (e.von.0 + 0.35, m) });
                frei.push(match n { 0 => Eck::neu(q, [e.bis.1 - weit, e.bis.1]), 1 => Eck::neu([e.bis.0 - weit, e.bis.0], q), 2 => Eck::neu(q, [e.von.1, e.von.1 + weit]), _ => Eck::neu([e.von.0, e.von.0 + weit], q) });
            }
        }
    }
    // ---- a front of loggias: they lie in the rooms behind it, as deep as the picture has them
    let loggien: Vec<Eck> = match Plan::von(h, x.teile, i) {
        p if p.felder(0.5 * t.breit, 0, ((y - t.ab) / t.hoch + 0.5).max(0.0) as u32).0 == Art::Loggia => {
            fenster[0].iter().map(|q| Eck::neu([q[0] - 0.06, q[1] + 0.06], [0.5 * t.tief - p.rueckt(Art::Loggia) - 0.10, e.bis.1 + 0.02]))
                // (none where the stairs go up: one could not get past it)
                .filter(|q| q.tief() > 0.3 && !stock.zimmer.iter().any(|z| z.art == Raumart::Treppenhaus && z.eck.hat(q.mitte(), 0.0))).collect()
        }
        _ => Vec::new(),
    };
    fest.extend(&loggien);
    let vorlage = vorher.iter().filter(|v| v.0 == nr).rev().nth(1).map(|v| &v.1).filter(|v| (v.hoch - hoch).abs() < 0.01 && v.frei == frei && v.fest == fest && v.tueren == tueren && v.fenster == fenster && v.zimmer == stock.zimmer);
    let kirche = f.zweck == Zweck::Kirche || f.zweck == Zweck::Wohnen && matches!(h.art, Hausart::Kirche | Hausart::Kapelle);
    for (k, z) in stock.zimmer.iter().enumerate().filter(|z| z.1.da) {
        let nr = x.a.raeume.len() as u16;
        let oben = if s + 1 == f.hoehen.len() { t.traufe() + 0.6 * t.dachhoch } else { y + hoch };
        // ---- somebody at each window, looking out
        let mut plaetze = Vec::new();
        for n in 0..4 {
            for q in &fenster[n] {
                let a = 0.5 * (q[0] + q[1]);
                let vor = if n == 0 && !loggien.is_empty() { e.bis.1 - loggien[0].von.1 + 0.4 } else { 0.5 };
                let p = match n { 0 => (a, e.bis.1 - vor), 1 => (e.bis.0 - 0.5, a), 2 => (a, e.von.1 + 0.5), _ => (e.von.0 + 0.5, a) };
                if plaetze.len() < 12 && z.eck.hat(p, 0.25) && !frei.iter().any(|f| f.hat(p, 0.0)) {
                    let (o, b) = (ort(&t, p), ort(&t, (p.0 + WEGE[n].0, p.1 + WEGE[n].1)));
                    plaetze.push(([o.0, y, o.1], (b.0 - o.0, b.1 - o.1)));
                }
            }
        }
        x.a.raeume.push(Raum { art: z.art, trakt: i as u8, geschoss: s as u8, von: z.eck.von, bis: z.eck.bis, unten: y, oben, plaetze });
        if let Some(v) = vorlage {
            stuecke.extend(v.stuecke.iter().filter(|q| q.0 == k).map(|q| q.1));
        } else if kirche && !matches!(kirchenbau::teil(x.teile, i), Teil::Schiff | Teil::Rundbau) {
            // (an altar in the choir, nothing in the aisles)
            if !matches!(kirchenbau::teil(x.teile, i), Teil::Seitenschiff | Teil::Querschiff | Teil::Apsis | Teil::Turm) && z.eck.breit() > 2.6 && z.eck.tief() > 2.4 && x.teile.iter().any(|q| q.hat(merkmal::RUND) && tafeln::nah(&t, q)) {
                let m = z.eck.mitte();
                stuecke.push(Stueck { art: moebel::ALTAR, ort: m, auf: 0.0, hin: 0, halb: moebel::MOEBEL[moebel::ALTAR as usize].halb });
            }
        } else {
            // (which way it looks: away from its front, a church's nave to the choir, a class away from its door)
            let vorn = if z.eck.breit() > 1.2 * z.eck.tief() && !kirche { 1 + 2 * (h.wurf >> (k & 7) & 1) as usize } else { 2 };
            let ab = stuecke.len();
            let nach = |n: usize| { let r = match n { 0 => (e.bis.1 - z.eck.bis.1).abs(), 1 => (e.bis.0 - z.eck.bis.0).abs(), 2 => (e.von.1 - z.eck.von.1).abs(), _ => (e.von.0 - z.eck.von.0).abs() }; if r < 0.1 { fenster[n].clone() } else { Vec::new() } };
            for q in loggien.iter().filter(|q| z.eck.hat(q.mitte(), 0.0)) {
                stuecke.push(Stueck { art: moebel::LOGGIA, ort: q.mitte(), auf: 0.0, hin: 2, halb: [0.5 * q.breit(), 0.5 * hoch, 0.5 * q.tief()] });
            }
            let mut leer = moebel::Leer { haus: h.art, art: z.art, eck: z.eck, hoch, frei: frei.clone(), fest: fest.clone(), tueren: tueren.iter().copied().filter(|p| z.eck.hat(*p, 0.0)).collect(), fenster: core::array::from_fn(nach), geschoss: s, wurf: h.wurf ^ (k as u32 * 131 + s as u32 * 7717 + i as u32 * 31), stuecke: &mut stuecke, ab, wege: 0 };
            moebel::einrichten(&mut leer, vorn);
        }
        for q in stuecke.drain(..) {
            setze(x, &t, nr, &q, y);
            alle.push((k, q));
        }
    }
    vorher.push((nr, Vorlage { hoch, frei, fest, tueren, fenster, zimmer: stock.zimmer.clone(), stuecke: alle }));
    // ---- rails round what is open in this floor
    if s > 0 {
        let mut v = Vec::new();
        for q in f.grund.schaechte.iter().filter(|q| q.von < s && s <= q.bis) {
            let zu = |p: P| {
                let nah = |a: f32, b: f32| (a - b).abs() < 0.3;
                nah(p.0, e.von.0) || nah(p.0, e.bis.0) || nah(p.1, e.von.1) || nah(p.1, e.bis.1) || stock.waende.iter().any(|w| { let g = w.eck(); p.0 > g.von.0 - 0.3 && p.0 < g.bis.0 + 0.3 && p.1 > g.von.1 - 0.3 && p.1 < g.bis.1 + 0.3 })
            };
            moebel::gelaender(q, s, &zu, &mut v);
        }
        let nr = x.a.raeume.len().max(1) as u16 - 1;
        for q in v {
            setze(x, &t, nr, &q, y);
        }
    }
}

fn setze(x: &mut Bau, t: &Trakt, raum: u16, q: &Stueck, y: f32) {
    let o = ort(t, q.ort);
    let w = WEGE[q.hin];
    let b = ort(t, (q.ort.0 + w.0, q.ort.1 + w.1));
    x.a.moebel.push(Moebel { art: q.art, raum, ort: [o.0, y + q.auf, o.1], hin: (b.0 - o.0, b.1 - o.1), halb: q.halb });
}

/// a bay's floors: at the heights of the wing it is open to, beside that one's; the ceiling over its uppermost rooms too, where its own roof begins
fn bucht(x: &mut Bau, i: usize, f: &Feld) {
    let (t, w) = (x.teile[i], x.teile[f.trakt]);
    let art = decke(x.h, &w, f.zweck);
    let traufe = t.ab + t.geschosse as f32 * hoehe(&t);
    let n = if t.hat(merkmal::RUND) { 12 } else { 4 };
    for s in 1..f.hoehen.len() {
        let y = f.hoehen[s];
        let da = f.grund.stock.get(s).is_some_and(|q| q.zimmer.iter().any(|z| z.da));
        let decke_oben = (y - traufe).abs() <= 0.3 && t.dach != Dachform::Flach && !t.hat(merkmal::RUND);
        if y > traufe - 0.3 && !decke_oben || !da && !decke_oben {
            continue;
        }
        let y = y.min(traufe);
        let ecken: Vec<[f32; 3]> = (0..n).map(|k| {
            let q = if n == 4 { [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][k] } else { let a = core::f32::consts::TAU * k as f32 / n as f32; (0.97 * crate::math::sin(a), 0.97 * crate::math::cos(a)) };
            let p = t.ecke(q.0, q.1);
            [p.0, y, p.1]
        }).collect();
        if let Some(nr) = x.flaeche(i, Rolle::Decke, art, &ecken, [0.0, 1.0, 0.0], Fuell::Stoff) {
            let q = x.a.tafeln[nr];
            x.a.tafeln[nr].geschoss = s as u8;
            for b in 0..q.nv() {
                for a in 0..q.nu() {
                    let m = x.a.mitte(&q, a, b);
                    let o = q.ort(m[0], m[1], 0.0);
                    let p = w.innen(o[0], o[2]);
                    if f.platte.hat(p, 0.0) {
                        x.a.fuell[q.nr(a, b)] = Fuell::Leer;
                    }
                }
            }
        }
    }
}
