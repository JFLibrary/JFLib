// landstrich/aufbau/grundriss -- the plan of one wing's inside: where its walls, its stairs, its posts stand, so that no wall ends at a window and every room
// can be got at.  raeume.rs says what a wing is for, joins the wings, puts the doors in.
//
//   Eck        a rectangle in the wing's frame (Trakt::innen: along the front, towards the front)
//   Schacht    stairs of two flights and a landing, one place through all storeys
//   Auftrag    what a plan has to respect: the space, the windows, the doors, what stands in the way
//   diele      a hall from the front to the back with the stairs at its end, rooms on both sides: houses, town houses
//   flur       a corridor along the wing, rooms on one or both sides, a hall behind the door: schools, offices, barracks
//   offen      one room a storey, posts where it is broad: halls, barns, towers, small houses
//
// All three try the places a wall could stand at (between two windows) and take the best; the same house gives the same plan each time.

use alloc::vec::Vec;

use crate::kirchenbau::dach_ueber;
use crate::typen::{Trakt, P};

use super::Raumart;

/// half a door's breadth, its height; the space it needs before and behind it
pub const TUER: (f32, f32) = (0.475, 2.05);
pub const VOR_TUER: f32 = 0.85;
/// how thick a wall that carries is, one that only parts rooms
pub const DICK: [f32; 2] = [0.24, 0.10];
/// how high one has to stand
pub const KOPF: f32 = 1.92;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eck {
    pub von: P,
    pub bis: P,
}

impl Eck {
    pub fn neu(u: [f32; 2], v: [f32; 2]) -> Eck {
        Eck { von: (u[0].min(u[1]), v[0].min(v[1])), bis: (u[0].max(u[1]), v[0].max(v[1])) }
    }

    pub fn breit(&self) -> f32 {
        self.bis.0 - self.von.0
    }

    pub fn tief(&self) -> f32 {
        self.bis.1 - self.von.1
    }

    pub fn flaeche(&self) -> f32 {
        self.breit().max(0.0) * self.tief().max(0.0)
    }

    pub fn mitte(&self) -> P {
        (0.5 * (self.von.0 + self.bis.0), 0.5 * (self.von.1 + self.bis.1))
    }

    /// is a place in it, so far from its edges
    pub fn hat(&self, p: P, rand: f32) -> bool {
        p.0 > self.von.0 + rand && p.0 < self.bis.0 - rand && p.1 > self.von.1 + rand && p.1 < self.bis.1 - rand
    }

    pub fn trifft(&self, o: &Eck, rand: f32) -> bool {
        self.von.0 < o.bis.0 - rand && self.bis.0 > o.von.0 + rand && self.von.1 < o.bis.1 - rand && self.bis.1 > o.von.1 + rand
    }

    /// is another one in it (they may touch)
    pub fn fasst(&self, o: &Eck) -> bool {
        o.von.0 > self.von.0 - 0.02 && o.bis.0 < self.bis.0 + 0.02 && o.von.1 > self.von.1 - 0.02 && o.bis.1 < self.bis.1 + 0.02
    }
}

/// the four ways of the plan: to the front, to the right (u), to the back, to the left
pub const WEGE: [P; 4] = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];

/// stairs: two flights beside each other, the first away from the edge where one steps on them, a landing at its end, the second back
#[derive(Clone, Copy, Debug)]
pub struct Schacht {
    pub eck: Eck,
    /// which way the first flight goes (WEGE)
    pub hin: usize,
    /// on which side of its middle the first flight lies (1, -1)
    pub links: f32,
    /// a landing's length
    pub podest: f32,
    /// it joins these storeys and all between them
    pub von: usize,
    pub bis: usize,
}

/// breadth, length, a landing's length of stairs for a storey so high (each flight goes half of it, 34 degrees steep); `eng`: as narrow, as steep (38) as a figure
/// still climbs them
pub fn schachtmass(h: f32, eng: bool) -> (f32, f32, f32) {
    if eng { (1.64, 0.80 + 0.640 * h, 0.80) } else { (2.0, 1.0 + 0.741 * h, 1.0) }
}

impl Schacht {
    /// a place so far behind the edge one steps on, so far beside the middle
    pub fn ort(&self, s: f32, q: f32) -> P {
        let (d, m) = (WEGE[self.hin], self.eck.mitte());
        let halb = 0.5 * self.lang();
        (m.0 + d.0 * (s - halb) - d.1 * q, m.1 + d.1 * (s - halb) + d.0 * q)
    }

    pub fn lang(&self) -> f32 {
        if self.hin & 1 == 0 { self.eck.tief() } else { self.eck.breit() }
    }

    pub fn breit(&self) -> f32 {
        if self.hin & 1 == 0 { self.eck.breit() } else { self.eck.tief() }
    }

    /// the floor before the stairs, so deep
    pub fn vor(&self, weit: f32) -> Eck {
        let (a, b) = (self.ort(-weit, -0.5 * self.breit()), self.ort(0.0, 0.5 * self.breit()));
        Eck::neu([a.0, b.0], [a.1, b.1])
    }

    /// is there room for a head from the floor at `y` (over the building's) up to the next one, `h` higher, under the wing's roof
    pub fn kopffrei(&self, t: &Trakt, y: f32, h: f32) -> bool {
        let (lauf, q) = (self.lang() - self.podest, 0.25 * self.breit());
        // (over his head, over his shoulders)
        let da = |s: f32, q: f32, auf: f32| {
            [(0.0f32, 0.0f32, KOPF), (0.3, 0.0, KOPF - 0.08), (-0.3, 0.0, KOPF - 0.08), (0.0, 0.3, KOPF - 0.08), (0.0, -0.3, KOPF - 0.08)].iter().all(|d| { let p = self.ort(s + d.0, q + d.1); dach_ueber(t, ort(t, p)).is_some_and(|h| h - 0.26 > y + auf + d.2) })
        };
        (0..=4).all(|k| { let s = 0.25 * k as f32; da(s * lauf, self.links * q, 0.5 * h * s) && da(s * lauf, -self.links * q, h * (1.0 - 0.5 * s)) })
            && da(self.lang() - 0.42, self.links * q, 0.5 * h) && da(self.lang() - 0.42, -self.links * q, 0.5 * h)
            && da(-0.35, -self.links * q, h) && da(-0.7, -self.links * q, h)
    }
}

/// a place of a wing's frame in the place's own metres
pub fn ort(t: &Trakt, p: P) -> P {
    (t.x - t.hin.1 * p.0 + t.hin.0 * p.1, t.z + t.hin.0 * p.0 + t.hin.1 * p.1)
}

/// a wall inside: along v at u = `bei` (`quer`) or along u at v = `bei`, from .. to
#[derive(Clone, Debug)]
pub struct Zwischen {
    pub quer: bool,
    pub bei: f32,
    pub von: f32,
    pub bis: f32,
    pub traegt: bool,
    /// it stands on the edge of another wing, whose own wall is not there
    pub grenze: bool,
    /// no higher than this (m; 0: up to the ceiling)
    pub hoch: f32,
    /// from .. to along it, how high
    pub offen: Vec<[f32; 3]>,
}

impl Zwischen {
    fn neu(quer: bool, bei: f32, von: f32, bis: f32, traegt: bool) -> Zwischen {
        Zwischen { quer, bei, von, bis, traegt, grenze: false, hoch: 0.0, offen: Vec::new() }
    }

    pub fn dick(&self) -> f32 {
        DICK[usize::from(!self.traegt)]
    }

    pub fn eck(&self) -> Eck {
        let d = 0.5 * self.dick();
        if self.quer { Eck::neu([self.bei - d, self.bei + d], [self.von, self.bis]) } else { Eck::neu([self.von, self.bis], [self.bei - d, self.bei + d]) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Zimmer {
    pub art: Raumart,
    pub eck: Eck,
    /// somebody can get there
    pub da: bool,
}

impl Zimmer {
    fn neu(art: Raumart, eck: Eck) -> Zimmer {
        Zimmer { art, eck, da: false }
    }
}

/// one storey's plan
#[derive(Clone, Debug, Default)]
pub struct Stock {
    pub zimmer: Vec<Zimmer>,
    pub waende: Vec<Zwischen>,
    pub pfosten: Vec<P>,
}

#[derive(Clone, Debug, Default)]
pub struct Grund {
    pub schaechte: Vec<Schacht>,
    pub stock: Vec<Stock>,
}

/// a door or a gate of the wing's outer walls on the ground: which side, where along u (front, back) or v (its sides), half its breadth
#[derive(Clone, Copy, Debug)]
pub struct Eingang {
    pub seite: usize,
    pub bei: f32,
    pub halb: f32,
    pub tor: bool,
}

pub struct Auftrag<'a> {
    pub t: &'a Trakt,
    /// what is free inside of its walls
    pub eck: Eck,
    /// its floors over the building's, the last one is the ceiling of the topmost storey
    pub hoehen: &'a [f32],
    /// over the topmost one there may be a loft
    pub boden: bool,
    /// where windows are: on each side, along u (front, back) or v (the sides), in any storey
    pub fenster: [Vec<[f32; 2]>; 4],
    pub tueren: Vec<Eingang>,
    /// what stands in the way (towers of the building, chimneys)
    pub steht: Vec<Eck>,
    /// the ramps behind its gates: nothing stands on them
    pub schraeg: Option<Eck>,
    /// stairs of the wing on it, which have to begin in this one: where, which way
    pub schacht: Option<(Eck, usize)>,
    /// how broad rooms should be
    pub je: f32,
    /// a shop behind the front
    pub laden: bool,
    /// what the rooms are: a hall, the others, the shop, the room behind it
    pub arten: [Raumart; 4],
    pub wurf: u32,
    /// the inside of a small wing on its flat roof: the stairs should come up there
    pub ueber: Option<Eck>,
    /// the inside of the wing under this one: its stairs go on down through it, so far apart are the floors there
    pub unter: Option<(Eck, f32)>,
}

/// the free pieces of a line between what is taken
pub fn frei(belegt: &[[f32; 2]], lo: f32, hi: f32) -> Vec<[f32; 2]> {
    let mut b: Vec<[f32; 2]> = belegt.to_vec();
    b.sort_unstable_by(|p, q| p[0].total_cmp(&q[0]));
    let (mut v, mut ab) = (Vec::new(), lo);
    for q in b {
        if q[0] > ab + 0.02 {
            v.push([ab, q[0].min(hi)]);
        }
        ab = ab.max(q[1]);
        if ab >= hi {
            return v;
        }
    }
    v.push([ab, hi]);
    v
}

/// where a wall can stand in them: in the middle of a narrow pier, anywhere in a broad one
fn stellen(frei: &[[f32; 2]], lo: f32, hi: f32) -> Vec<f32> {
    let mut v = Vec::new();
    for q in frei {
        let l = q[1] - q[0];
        if l < 0.7 {
            v.push(0.5 * (q[0] + q[1]));
        } else {
            let n = ((l - 0.4) / 0.35) as usize;
            v.extend((0..=n).map(|k| q[0] + 0.2 + (l - 0.4) * k as f32 / n.max(1) as f32));
        }
    }
    v.retain(|x| *x > lo + 0.5 && *x < hi - 0.5);
    v
}

/// the one nearest to a place, no farther than `weit`
fn naechste(v: &[f32], x: f32, weit: f32) -> Option<f32> {
    v.iter().copied().filter(|q| (q - x).abs() <= weit).min_by(|p, q| (p - x).abs().total_cmp(&(q - x).abs()))
}

/// so many rooms along a length
fn zahl(l: f32, je: f32) -> usize {
    ((l / je + 0.45) as usize).max(1)
}

impl Auftrag<'_> {
    /// how many storeys it has, without the loft
    fn stockwerke(&self) -> usize {
        self.hoehen.len() - 1
    }

    /// the highest storey
    fn stock_hoch(&self) -> f32 {
        self.hoehen.windows(2).map(|w| w[1] - w[0]).fold(self.unter.map_or(0.0, |u| u.1), f32::max)
    }

    /// free on both of two sides across from each other
    fn beide(&self, a: usize, b: usize, lo: f32, hi: f32) -> Vec<f32> {
        let mut v = self.fenster[a].clone();
        v.extend_from_slice(&self.fenster[b]);
        stellen(&frei(&v, lo, hi), lo, hi)
    }

    fn seite(&self, a: usize, lo: f32, hi: f32) -> Vec<f32> {
        stellen(&frei(&self.fenster[a], lo, hi), lo, hi)
    }

    /// the doors' space inside, as rectangles
    fn vor_tueren(&self, weit: f32) -> Vec<Eck> {
        self.tueren.iter().map(|d| {
            let (l, r) = (d.bei - d.halb, d.bei + d.halb);
            match d.seite {
                0 => Eck::neu([l, r], [self.eck.bis.1 - weit, self.eck.bis.1]),
                1 => Eck::neu([self.eck.bis.0 - weit, self.eck.bis.0], [l, r]),
                2 => Eck::neu([l, r], [self.eck.von.1, self.eck.von.1 + weit]),
                _ => Eck::neu([self.eck.von.0, self.eck.von.0 + weit], [l, r]),
            }
        }).collect()
    }

    /// can stairs stand here: nothing in their way, no door behind them; what speaks against it (less is better)
    fn schacht_passt(&self, s: &Schacht) -> Option<f32> {
        let vor = s.vor(0.9);
        if !self.eck.fasst(&s.eck) || !self.eck.fasst(&vor) || self.steht.iter().chain(&self.schraeg).any(|q| q.trifft(&s.eck, 0.0) || q.trifft(&s.vor(0.7), 0.0)) {
            return None;
        }
        if self.unter.is_some_and(|u| !u.0.fasst(&s.eck) || !u.0.fasst(&vor)) {
            return None;
        }
        if self.vor_tueren(1.0).iter().any(|q| q.trifft(&s.eck, 0.02)) {
            return None;
        }
        // (behind a gate stands what drives in)
        let tor = self.tueren.iter().filter(|d| d.tor).count() > 0 && self.vor_tueren(5.5).iter().zip(&self.tueren).any(|(q, d)| d.tor && q.trifft(&s.eck, 0.02));
        let h = self.hoehen;
        // (up to the loft one needs a head's room under the slope)
        let n = h.len() - 1;
        let hinauf = match self.ueber { Some(e) => e.fasst(&s.eck) && e.fasst(&s.vor(0.8)), None => !self.boden || s.kopffrei(self.t, h[n - 1], h[n] - h[n - 1]) };
        Some(if tor { 30.0 } else { 0.0 } + if hinauf { 0.0 } else { 8.0 })
    }

    /// up to which storey stairs go: to the loft where it can be got at
    fn bis(&self, s: &Schacht) -> usize {
        let (n, h) = (self.stockwerke(), self.hoehen);
        if self.schacht.is_some() || self.ueber.is_some_and(|e| e.fasst(&s.eck) && e.fasst(&s.vor(0.8))) || self.boden && s.kopffrei(self.t, h[n - 1], h[n] - h[n - 1]) { n } else { n - 1 }
    }

    fn treppen_noetig(&self) -> bool {
        self.stockwerke() > 1 || self.schacht.is_some() || self.ueber.is_some()
    }
}

/// walls across a piece of the plan: `quer` they run along v.  `ab`, `bis`: the piece's ends along the way it is parted; the rooms' edges there
fn teilen(orte: &[f32], ab: f32, bis: f32, je: f32) -> Vec<f32> {
    let n = zahl(bis - ab, je);
    let mut v: Vec<f32> = Vec::new();
    for k in 1..n {
        let soll = ab + (bis - ab) * k as f32 / n as f32;
        let vorher = v.last().copied().unwrap_or(ab);
        let klein = (0.5 * je).clamp(1.7, 2.6);
        if let Some(x) = orte.iter().copied().filter(|x| *x > vorher + klein && *x < bis - klein && (x - soll).abs() < 0.55 * je).min_by(|p, q| (p - soll).abs().total_cmp(&(q - soll).abs())) {
            v.push(x);
        }
    }
    v
}

/// the rooms of a column or a row between its cuts, the thin walls at the cuts.  `quer`: the walls run along v, the piece is parted along u
fn zellen(s: &mut Stock, art: Raumart, eck: Eck, schnitte: &[f32], quer: bool) {
    let d = 0.5 * DICK[1];
    let (lo, hi) = if quer { (eck.von.0, eck.bis.0) } else { (eck.von.1, eck.bis.1) };
    let mut ab = lo;
    for (k, x) in schnitte.iter().copied().chain([hi]).enumerate() {
        let ende = if k == schnitte.len() { hi } else { x - d };
        s.zimmer.push(Zimmer::neu(art, if quer { Eck { von: (ab, eck.von.1), bis: (ende, eck.bis.1) } } else { Eck { von: (eck.von.0, ab), bis: (eck.bis.0, ende) } }));
        if k < schnitte.len() {
            s.waende.push(if quer { Zwischen::neu(true, x, eck.von.1, eck.bis.1, false) } else { Zwischen::neu(false, x, eck.von.0, eck.bis.0, false) });
        }
        ab = x + d;
    }
}

/// a hall from the front to the back, its stairs at the back, rooms left and right of it
pub fn diele(a: &Auftrag) -> Option<Grund> {
    let e = a.eck;
    let ([u0, u1], [v0, v1]) = ([e.von.0, e.bis.0], [e.von.1, e.bis.1]);
    let (h, noetig) = (a.stock_hoch(), a.treppen_noetig() || a.boden);
    let (d, zwei) = (0.5 * DICK[0], a.stockwerke() > 1);
    if u1 - u0 < 4.4 || v1 - v0 < 4.8 {
        return None;
    }
    // ---- where its two walls can stand (a shop's front has no piers: there they end behind the shop)
    let mut orte: Vec<f32> = a.beide(0, 2, u0, u1);
    if let Some((s, _)) = a.schacht {
        orte.extend([s.von.0 - d, s.bis.0 + d]);
    }
    orte.extend([u0, u1]);
    orte.sort_unstable_by(f32::total_cmp);
    let haustuer = a.tueren.iter().find(|q| q.seite == 0 && !q.tor).filter(|_| !a.laden);
    let mut best: Option<(f32, f32, f32, Option<Schacht>)> = None;
    for eng in [false, true] {
        let (sb, sl, podest) = schachtmass(h, eng);
        for &c1 in &orte {
            for &c2 in orte.iter().filter(|c| **c > c1) {
                let (lo, hi) = (if c1 == u0 { u0 } else { c1 + d }, if c2 == u1 { u1 } else { c2 - d });
                let w = hi - lo;
                if w > 4.8 || w < if noetig { sb - 0.01 } else { 1.25 } || c1 == u0 && c2 == u1 {
                    continue;
                }
                if haustuer.is_some_and(|q| q.bei - q.halb < lo - 0.12 || q.bei + q.halb > hi + 0.12) {
                    continue;
                }
                let (links, rechts) = (c1 - d - u0, u1 - c2 - d);
                let seite = |s: f32| if s < 0.0 { 6.0 } else if s < 1.7 { 60.0 } else if s < 2.5 { 14.0 } else if s > 6.4 { 2.0 * (s - 6.4) } else { 0.0 };
                let mut p = if eng { 4.0 } else { 0.0 } + 5.0 * (w - 2.3).max(0.0) + seite(links) + seite(rechts) + 0.4 * (links - rechts).abs();
                if a.steht.iter().any(|q| q.trifft(&Eck::neu([lo, hi], [v0, v1]), 0.0)) {
                    p += 12.0;
                }
                if best.is_some_and(|b| p >= b.0) {
                    continue;
                }
                // ---- its stairs: at the back, a little away from it where the roof is low there
                let mut treppe = None;
                if noetig {
                    let mut gut: Option<(f32, Schacht)> = None;
                    let mut probe = |s: Schacht, mehr: f32| {
                        if let Some(q) = a.schacht_passt(&s) {
                            let q = q + mehr;
                            if gut.is_none_or(|g| q < g.0) {
                                gut = Some((q, s));
                            }
                        }
                    };
                    for links in [1.0f32, -1.0] {
                        if let Some((eck, hin)) = a.schacht {
                            if eck.von.0 > lo - 0.02 && eck.bis.0 < hi + 0.02 {
                                probe(Schacht { eck, hin, links, podest, von: 0, bis: 0 }, 0.0);
                            }
                            continue;
                        }
                        for ein in [0.0f32, 0.5, 1.0, 1.6, 2.2] {
                            for x in [lo, hi - sb] {
                                probe(Schacht { eck: Eck::neu([x, x + sb], [v0 + ein, v0 + ein + sl]), hin: 2, links, podest, von: 0, bis: 0 }, 2.0 * ein);
                            }
                        }
                    }
                    if gut.is_none() && (zwei || a.schacht.is_some()) {
                        continue;
                    }
                    p += gut.map_or(10.0, |g| g.0);
                    treppe = gut.map(|g| g.1);
                }
                if best.is_none_or(|b| p < b.0) {
                    best = Some((p, c1, c2, treppe));
                }
            }
        }
    }
    let (_, c1, c2, treppe) = best?;
    let treppe = treppe.map(|s| Schacht { bis: a.bis(&s), ..s }).filter(|s| s.bis > 0);
    let (lo, hi) = (if c1 == u0 { u0 } else { c1 + d }, if c2 == u1 { u1 } else { c2 - d });
    // (from here on to the front the hall is free)
    let frei_ab = treppe.map_or(v0, |s| s.eck.bis.1);
    let mut g = Grund { schaechte: treppe.into_iter().collect(), stock: Vec::new() };
    for stock in 0..a.stockwerke() {
        let mut s = Stock::default();
        let mut oben = v1;
        if a.laden && stock == 0 {
            // ---- the shop: all along the front, as deep as the stairs leave it
            let ab = frei_ab + 1.25 + d;
            let soll = ab.max(v0 + 0.38 * (v1 - v0));
            // (its back wall between two windows of the sides, if there is such a place)
            let wand = naechste(&a.beide(1, 3, ab - 0.5, v1 - 2.3), soll, 2.4).unwrap_or(soll);
            if v1 - wand < 2.6 {
                s.zimmer.push(Zimmer::neu(a.arten[2], e));
                g.stock.push(s);
                continue;
            }
            s.waende.push(Zwischen::neu(false, wand, u0, u1, true));
            s.zimmer.push(Zimmer::neu(a.arten[2], Eck::neu([u0, u1], [wand + d, v1])));
            oben = wand - d;
        }
        s.zimmer.push(Zimmer::neu(a.arten[0], Eck::neu([lo, hi], [v0, oben])));
        for (rand, c, seite) in [(u0, c1, 3usize), (u1, c2, 1)] {
            if rand == c {
                continue;
            }
            s.waende.push(Zwischen::neu(true, c, v0, oben, true));
            let innen = if rand < c { c - d } else { c + d };
            let spalte = Eck::neu([rand, innen], [v0, oben]);
            // ---- very broad: two columns
            let n = if spalte.breit() > 7.4 { zahl(spalte.breit(), 5.2) } else { 1 };
            let schnitte = teilen(&a.beide(0, 2, spalte.von.0, spalte.bis.0), spalte.von.0, spalte.bis.0, spalte.breit() / n as f32);
            let mut ab = spalte.von.0;
            for (k, x) in schnitte.iter().copied().chain([spalte.bis.0]).enumerate() {
                let letzte = k == schnitte.len();
                let bis = if letzte { x } else { x - 0.5 * DICK[1] };
                let mut orte = a.seite(seite, v0, oben);
                orte.retain(|x| frei_ab <= v0 + 0.1 || *x > frei_ab + 1.2 || *x < frei_ab - 1.5);
                let je = if stock == 0 && a.laden { oben - v0 } else { a.je };
                zellen(&mut s, if a.laden && stock == 0 { a.arten[3] } else { a.arten[1] }, Eck::neu([ab, bis], [v0, oben]), &teilen(&orte, v0, oben, je), false);
                if !letzte {
                    s.waende.push(Zwischen::neu(true, x, v0, oben, false));
                }
                ab = x + 0.5 * DICK[1];
            }
        }
        g.stock.push(s);
    }
    Some(g)
}

/// deeper than this (m) no room is in a flat: a hall, a kitchen lie between it and the corridor
const TIEFE_WOHNUNG: f32 = 7.2;

/// flats of a deep block, a piece of a storey between its corridor and its front: rooms at the windows, behind them halls and kitchens.  `hinter`: at its back
fn wohnung(a: &Auftrag, s: &mut Stock, eck: Eck, hinter: bool) {
    let (l, r) = (eck.von.0, eck.bis.0);
    let d = 0.5 * DICK[1];
    let vorn = (0.56 * eck.tief()).clamp(4.2, 5.8);
    let soll = if hinter { eck.von.1 + vorn } else { eck.bis.1 - vorn };
    // (at the block's end it ends between two windows)
    let ende = if l < a.eck.von.0 + 0.05 { Some(3) } else if r > a.eck.bis.0 - 0.05 { Some(1) } else { None };
    let bei = ende.and_then(|n| naechste(&a.seite(n, eck.von.1, eck.bis.1), soll, 1.7)).unwrap_or(soll);
    let (aussen, innen) = if hinter { ([eck.von.1, bei - d], [bei + d, eck.bis.1]) } else { ([bei + d, eck.bis.1], [eck.von.1, bei - d]) };
    // ---- between the windows; where the front is glass all over at its bars
    let seite = if hinter { 2 } else { 0 };
    let mut orte = a.seite(seite, l, r);
    if teilen(&orte, l, r, JE_WOHNUNG).len() + 1 < zahl(r - l, JE_WOHNUNG) {
        orte.extend(a.fenster[seite].iter().flat_map(|f| *f).filter(|x| *x > l + 0.5 && *x < r - 0.5));
        orte.sort_unstable_by(f32::total_cmp);
    }
    let schnitte = teilen(&orte, l, r, JE_WOHNUNG);
    zellen(s, Raumart::Wohnen, Eck::neu([l, r], aussen), &schnitte, true);
    s.waende.push(Zwischen::neu(false, bei, l, r, false));
    let ab = s.zimmer.len();
    zellen(s, Raumart::Flur, Eck::neu([l, r], innen), &schnitte, true);
    // (every other one a kitchen: one comes into the next room through its neighbour's hall as well)
    for z in s.zimmer[ab..].iter_mut().skip(1).step_by(2) {
        z.art = Raumart::Kueche;
    }
}

/// how broad a flat's rooms are (m)
const JE_WOHNUNG: f32 = 4.4;

/// a corridor along the wing, rooms on one side of it or on both, stairs in a room of their own beside it, a hall between it and the front door
pub fn flur(a: &Auftrag) -> Option<Grund> {
    let e = a.eck;
    let ([u0, u1], [v0, v1]) = ([e.von.0, e.bis.0], [e.von.1, e.bis.1]);
    let (tief, breit, h) = (v1 - v0, u1 - u0, a.stock_hoch());
    let d = 0.5 * DICK[0];
    if tief < 5.2 || breit < 8.0 {
        return None;
    }
    let noetig = a.treppen_noetig() || a.boden;
    let eng = false;
    let (sb, sl, podest) = schachtmass(h, eng);
    let mut orte = a.beide(1, 3, v0, v1);
    if let Some((s, _)) = a.schacht {
        orte.extend([s.von.1 - d, s.bis.1 + d]);
    }
    orte.extend([v0, v1]);
    orte.sort_unstable_by(f32::total_cmp);
    // ---- the corridor
    let mut best: Option<(f32, f32, f32, bool)> = None;
    for &c1 in &orte {
        for &c2 in orte.iter().filter(|c| **c > c1) {
            let (lo, hi) = (if c1 == v0 { v0 } else { c1 + d }, if c2 == v1 { v1 } else { c2 - d });
            let (w, vorn, hinten) = (hi - lo, v1 - c2 - d, c1 - d - v0);
            if !(1.5..=3.6).contains(&w) || c1 == v0 && c2 == v1 {
                continue;
            }
            let zone = |s: f32| if s < 0.0 { if tief > 9.4 { 9.0 } else { 0.0 } } else if s < 2.0 { 80.0 } else if s < 3.2 { 12.0 } else { 0.0 };
            let mut p = 3.0 * (w - 2.0).abs() + zone(vorn) + zone(hinten) + if vorn > 0.0 && hinten > 0.0 { 0.5 * (vorn - hinten).abs() } else { 0.0 };
            // ---- on which side its stairs have room
            let hinter = hinten >= sl - 0.01;
            if let Some((s, hin)) = a.schacht {
                let passt = hin == 2 && s.bis.1 <= c1 - d + 0.03 && s.bis.1 > c1 - d - 1.2 || hin == 0 && s.von.1 >= c2 + d - 0.03 && s.von.1 < c2 + d + 1.2;
                if !passt {
                    continue;
                }
                if best.is_none_or(|b| p < b.0) {
                    best = Some((p, c1, c2, hin == 2));
                }
                continue;
            }
            if noetig && !hinter && vorn < sl - 0.01 {
                p += 70.0;
            }
            if best.is_none_or(|b| p < b.0) {
                best = Some((p, c1, c2, hinter));
            }
        }
    }
    let (p, c1, c2, hinten) = best?;
    if p > 60.0 {
        return None;
    }
    let tuer = a.tueren.iter().find(|q| q.seite == 0 && !q.tor);
    // ---- the rooms' cuts on both sides: first what is fixed (stairs, the hall behind the door), between it as many as fit
    let zone = |hinter: bool| if hinter { Eck::neu([u0, u1], [v0, c1 - d]) } else { Eck::neu([u0, u1], [c2 + d, v1]) };
    let dl = 0.5 * DICK[1];
    let mut fest: [Vec<([f32; 2], Raumart)>; 2] = [Vec::new(), Vec::new()];
    let vorne = c2 < v1;
    if let (Some(q), true, false) = (tuer, vorne, a.laden) {
        let mut stellen = a.seite(0, u0, u1);
        stellen.extend([u0, u1]);
        let l = stellen.iter().copied().filter(|x| *x < q.bei - q.halb - 0.15 && (*x == u0 || *x > u0 + 2.0)).min_by(|p, r| ((q.bei - p) - 1.9).abs().total_cmp(&((q.bei - r) - 1.9).abs())).unwrap_or(u0);
        let r = stellen.iter().copied().filter(|x| *x > q.bei + q.halb + 0.15 && (*x == u1 || *x < u1 - 2.0)).min_by(|p, r| ((p - q.bei) - 1.9).abs().total_cmp(&((r - q.bei) - 1.9).abs())).unwrap_or(u1);
        fest[0].push(([l, r], Raumart::Flur));
    }
    let mut g = Grund::default();
    if noetig {
        let ziel: Vec<f32> = if a.schacht.is_some() { Vec::new() } else if breit > 34.0 { alloc::vec![u0 + 0.16 * breit, u1 - 0.16 * breit] } else { alloc::vec![tuer.map_or(0.5 * (u0 + u1), |q| q.bei + if a.wurf & 64 == 0 { 0.16 } else { -0.16 } * breit)] };
        if let Some((eck, hin)) = a.schacht {
            let s = [1.0f32, -1.0].map(|links| Schacht { eck, hin, links, podest, von: 0, bis: a.stockwerke() });
            let s = s.into_iter().find(|s| a.schacht_passt(s).is_some())?;
            fest[usize::from(hin == 2)].push(([(eck.von.0 - dl).max(u0), (eck.bis.0 + dl).min(u1)], Raumart::Treppenhaus));
            g.schaechte.push(s);
        }
        for z in ziel {
            let q = usize::from(hinten);
            let platz = zone(hinten);
            if platz.tief() < sl - 0.01 {
                break;
            }
            // (two piers with room for it between them, near where it should be)
            let mut stellen = a.seite(if hinten { 2 } else { 0 }, u0, u1);
            stellen.extend([u0, u1]);
            stellen.sort_unstable_by(f32::total_cmp);
            let mut gut: Option<(f32, f32, f32, Schacht)> = None;
            for &x in &stellen {
                for &y in stellen.iter().filter(|y| **y > x + sb) {
                    let (lo, hi) = (if x == u0 { x } else { x + dl }, if y == u1 { y } else { y - dl });
                    if hi - lo < sb || hi - lo > sb + 2.6 || fest[q].iter().any(|f| f.0[0] < y - 0.02 && f.0[1] > x + 0.02) {
                        continue;
                    }
                    // (no sliver beside it)
                    if [x - u0, u1 - y].iter().any(|r| *r > 0.01 && *r < 2.0) || fest[q].iter().any(|f| { let r = (f.0[0] - y).max(x - f.0[1]); r > 0.01 && r < 1.9 }) {
                        continue;
                    }
                    for links in [1.0f32, -1.0] {
                        for ein in [0.0f32, 0.6, 1.2, 1.8] {
                            let m = 0.5 * (lo + hi);
                            let v = if hinten { [v0 + ein, v0 + ein + sl] } else { [v1 - ein - sl, v1 - ein] };
                            if ein > 0.0 && v[1] - v[0] + ein > platz.tief() {
                                continue;
                            }
                            let s = Schacht { eck: Eck::neu([m - 0.5 * sb, m + 0.5 * sb], v), hin: if hinten { 2 } else { 0 }, links, podest, von: 0, bis: 0 };
                            let mehr = (m - z).abs() + 1.5 * (hi - lo - sb) + ein;
                            if gut.is_some_and(|g| mehr >= g.0) {
                                continue;
                            }
                            let Some(p) = a.schacht_passt(&s) else { continue };
                            let p = p + mehr;
                            if gut.is_none_or(|g| p < g.0) {
                                gut = Some((p, x, y, s));
                            }
                        }
                    }
                }
            }
            if let Some((_, x, y, s)) = gut {
                fest[q].push(([x, y], Raumart::Treppenhaus));
                g.schaechte.push(Schacht { bis: a.bis(&s), ..s });
            }
        }
        if g.schaechte.is_empty() && a.stockwerke() > 1 {
            return None;
        }
        g.schaechte.retain(|s| s.bis > 0);
    }
    for stock in 0..a.stockwerke() {
        let mut s = Stock::default();
        s.zimmer.push(Zimmer::neu(a.arten[0], Eck::neu([u0, u1], [if c1 == v0 { v0 } else { c1 + d }, if c2 == v1 { v1 } else { c2 - d }])));
        for hinter in [false, true] {
            let c = if hinter { c1 } else { c2 };
            if c == if hinter { v0 } else { v1 } {
                continue;
            }
            let z = zone(hinter);
            let mut wand = Zwischen::neu(false, c, u0, u1, true);
            if a.laden && !hinter && stock == 0 {
                s.zimmer.push(Zimmer::neu(a.arten[2], z));
                s.waende.push(wand);
                continue;
            }
            // ---- what is fixed, then what is between
            let mut f: Vec<([f32; 2], Raumart)> = fest[usize::from(hinter)].iter().copied().filter(|f| f.1 != Raumart::Flur || stock == 0).collect();
            f.sort_unstable_by(|p, q| p.0[0].total_cmp(&q.0[0]));
            let orte = a.seite(if hinter { 2 } else { 0 }, u0, u1);
            let je = a.je.max(0.62 * z.tief());
            let mut ab = u0;
            for ([x, y], art) in f.iter().copied().chain([([u1, u1], Raumart::Flur)]) {
                if x > ab + 0.02 {
                    let (l, r) = (if ab == u0 { ab } else { ab + dl }, if x == u1 { x } else { x - dl });
                    let eck = Eck::neu([l, r], [z.von.1, z.bis.1]);
                    if a.arten[1] == Raumart::Wohnen && z.tief() > TIEFE_WOHNUNG {
                        wohnung(a, &mut s, eck, hinter);
                    } else {
                        zellen(&mut s, a.arten[1], eck, &teilen(&orte, l, r, je), true);
                    }
                }
                if x == u1 {
                    break;
                }
                for k in [x, y] {
                    if k > u0 + 0.01 && k < u1 - 0.01 && !s.waende.iter().any(|w| w.quer && (w.bei - k).abs() < 0.02 && w.von == z.von.1) {
                        s.waende.push(Zwischen::neu(true, k, z.von.1, z.bis.1, art == Raumart::Treppenhaus));
                    }
                }
                let q = [if x == u0 { x } else { x + dl }, if y == u1 { y } else { y - dl }];
                s.zimmer.push(Zimmer::neu(art, Eck::neu(q, [z.von.1, z.bis.1])));
                // (wide open to the corridor)
                let (m, halb) = (0.5 * (q[0] + q[1]), (0.5 * (q[1] - q[0]) - 0.15).min(if art == Raumart::Treppenhaus { 0.95 } else { 1.4 }));
                wand.offen.push([m - halb, m + halb, 2.25]);
                ab = y;
            }
            s.waende.push(wand);
        }
        g.stock.push(s);
    }
    Some(g)
}

/// one room a storey, stairs along a wall, posts where it is broad (`pfosten`: so far apart, from which breadth on; 0: none); small houses get one wall across
pub fn offen(a: &Auftrag, pfosten: [f32; 2], teilbar: bool) -> Grund {
    let e = a.eck;
    let h = a.stock_hoch();
    let mut g = Grund::default();
    if a.treppen_noetig() || a.boden {
        let mut best: Option<(f32, Schacht)> = None;
        for eng in [false, true] {
            if best.is_some() {
                break;
            }
            let (sb, sl, podest) = schachtmass(h, eng);
            let mut probe = |s: Schacht, mehr: f32| {
                if best.is_some_and(|b| mehr >= b.0) {
                    return;
                }
                if let Some(p) = a.schacht_passt(&s) {
                    // (rather not before a window)
                    let vor = |n: usize, r: [f32; 2], nah: bool| if nah { a.fenster[n].iter().filter(|w| w[0] < r[1] && w[1] > r[0]).count() as f32 } else { 0.0 };
                    let (u, v) = ([s.eck.von.0, s.eck.bis.0], [s.eck.von.1, s.eck.bis.1]);
                    let p = p + mehr + vor(0, u, v[1] > e.bis.1 - 0.3) + vor(2, u, v[0] < e.von.1 + 0.3) + vor(1, v, u[1] > e.bis.0 - 0.3) + vor(3, v, u[0] < e.von.0 + 0.3);
                    if best.is_none_or(|b| p < b.0) {
                        best = Some((p, s));
                    }
                }
            };
            for links in [1.0f32, -1.0] {
                if let Some((eck, hin)) = a.schacht {
                    probe(Schacht { eck, hin, links, podest, von: 0, bis: 0 }, 0.0);
                    continue;
                }
                for hin in 0..4 {
                    let (b, l) = if hin & 1 == 0 { (sb, sl) } else { (sl, sb) };
                    if b > e.breit() || l > e.tief() {
                        continue;
                    }
                    let weit = [e.breit() - b, e.tief() - l];
                    for (k, x) in [0.0f32, 1.0, 0.5, 0.25, 0.75].into_iter().enumerate() {
                        for (m, z) in [0.0f32, 1.0, 0.5, 0.25, 0.75].into_iter().enumerate() {
                            let (u, v) = (e.von.0 + x * weit[0], e.von.1 + z * weit[1]);
                            // (in a corner, along a wall, in the middle only where the roof asks for it)
                            let mehr = (if k > 1 { 1.0 } else { 0.0 }) + if m > 1 { 1.0 } else { 0.0 } + if k > 1 && m > 1 { 4.0 } else { 0.0 } + if hin == 0 { 0.4 } else { 0.0 };
                            probe(Schacht { eck: Eck::neu([u, u + b], [v, v + l]), hin, links, podest, von: 0, bis: 0 }, mehr);
                        }
                    }
                }
            }
        }
        if let Some((_, s)) = best {
            let s = Schacht { bis: a.bis(&s), ..s };
            if s.bis > 0 {
                g.schaechte.push(s);
            }
        }
    }
    let raster = |orte: &mut Vec<P>, je: f32, ab: f32| {
        let n = |l: f32| if l < ab { 1 } else { zahl(l, je).max(2) };
        let (n, m) = (n(e.breit()), n(e.tief()));
        // (rows along the longer way: a hall of one bay has none)
        for i in 1..n.max(2) {
            for k in 1..m.max(2) {
                if n == 1 && m == 1 || n == 1 && e.breit() < ab || m == 1 && e.tief() < ab {
                    continue;
                }
                orte.push((e.von.0 + e.breit() * i as f32 / n as f32, e.von.1 + e.tief() * k as f32 / m as f32));
            }
        }
    };
    let mut posten = Vec::new();
    if pfosten[0] > 0.0 {
        raster(&mut posten, pfosten[0], pfosten[1]);
    }
    for stock in 0..a.stockwerke() {
        let mut s = Stock::default();
        let art = if a.laden && stock == 0 { a.arten[2] } else { a.arten[1] };
        let frei: Vec<Eck> = g.schaechte.iter().flat_map(|s| [s.eck, s.vor(1.0)]).chain(a.steht.iter().copied()).collect();
        // ---- a small house: a wall across the longer way
        let quer = e.breit() >= e.tief();
        let l = if quer { e.breit() } else { e.tief() };
        let mut schnitte: Vec<f32> = Vec::new();
        if teilbar && l > 5.0 && e.flaeche() > 21.0 {
            let (lo, hi) = if quer { (e.von.0, e.bis.0) } else { (e.von.1, e.bis.1) };
            let orte = if quer { a.beide(0, 2, lo, hi) } else { a.beide(1, 3, lo, hi) };
            let tueren = if stock == 0 { a.vor_tueren(1.0) } else { Vec::new() };
            let passt = |x: &f32| {
                let w = Zwischen::neu(quer, *x, if quer { e.von.1 } else { e.von.0 }, if quer { e.bis.1 } else { e.bis.0 }, false).eck();
                *x > lo + 2.0 && *x < hi - 2.0 && !frei.iter().chain(&tueren).any(|q| q.trifft(&w, 0.0))
            };
            let gut: Vec<f32> = orte.into_iter().filter(|x| passt(x)).collect();
            if art == Raumart::Wohnen && e.flaeche() > 46.0 {
                // (a lean-to behind a whole row of houses: as many rooms as it takes)
                schnitte = teilen(&gut, lo, hi, (24.0 / if quer { e.tief() } else { e.breit() }).max(4.5));
            } else {
                let soll = lo + if a.wurf & 32 == 0 { 0.6 } else { 0.4 } * (hi - lo);
                schnitte.extend(naechste(&gut, soll, 0.3 * l));
            }
        }
        zellen(&mut s, art, e, &schnitte, quer);
        // (none before a door, in a gate's lane, on the stairs)
        let bahn = if stock == 0 { a.tueren.iter().zip(a.vor_tueren(e.tief().max(e.breit()))).map(|(d, q)| if d.tor { q } else { Eck::neu([0.0, 0.0], [0.0, 0.0]) }).chain(a.vor_tueren(1.4)).chain(a.schraeg).collect::<Vec<_>>() } else { Vec::new() };
        s.pfosten = posten.iter().copied().filter(|p| { let q = Eck::neu([p.0 - 0.2, p.0 + 0.2], [p.1 - 0.2, p.1 + 0.2]); !frei.iter().chain(&bahn).any(|f| f.trifft(&q, 0.0)) && schnitte.is_empty() }).collect();
        g.stock.push(s);
    }
    g
}

/// a wall on the edge of another wing, whose own is not there
pub fn grenzwand(quer: bool, bei: f32, von: f32, bis: f32) -> Zwischen {
    Zwischen { grenze: true, ..Zwischen::neu(quer, bei, von, bis, true) }
}
