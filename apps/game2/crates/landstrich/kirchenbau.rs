//! Churches: what their wings are, what their walls have, worked out from the wings alone (Bestand::trakte), so that the picture, the bodies and whoever
//! takes such a wall apart have the same axes, buttresses, doors.  Nothing here draws.
//!
//!   Baustil      how one was built: it stands in the upper four bits of its wings' `farbe` (siedlung/haus.rs `kirche`)
//!   teil         what a wing is: nave, choir, apse, aisle, transept, tower ...
//!   fenster      a wall's windows; `portal` its door; `turm` a side of a tower: openings for the bells, the clock, small windows; `gurte` its cornices
//!   pfeiler      its buttresses, solid ones: land_boden.rs has them as bodies
//!
//! Heights are over the building's floor, places along a wall from its middle to the right as one stands before it.

use crate::math::sqrt;
use crate::typen::*;
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Baustil {
    /// thick walls, small round windows high up, strips and rows of little arches, a round apse
    Romanisch = 1,
    /// buttresses, tall pointed windows with tracery, a choir of five sides of eight, a steep spire
    Gotisch,
    /// the same in brick: white fields sunk into the walls, stepped gables
    Backsteingotisch,
    /// plaster in two colours, pilasters, an onion with a lantern
    Barock,
    /// 1880: sharp and regular, gables and pinnacles at the spire's foot
    Neugotisch,
    /// after the war: a plain hall, a tower of concrete one looks through
    Nachkrieg,
}

impl Baustil {
    pub fn von(t: &Trakt) -> Baustil {
        use Baustil::*;
        match t.farbe >> 4 {
            1 => Romanisch,
            2 => Gotisch,
            3 => Backsteingotisch,
            4 => Barock,
            5 => Neugotisch,
            6 => Nachkrieg,
            // (a chapel nobody said it of)
            _ => match t.fassade {
                Fassade::Bruchstein => Romanisch,
                Fassade::Sandstein => Gotisch,
                Fassade::Backstein => Neugotisch,
                Fassade::Klinker | Fassade::Beton | Fassade::Glas | Fassade::Platte | Fassade::Blech => Nachkrieg,
                _ => Barock,
            },
        }
    }

    /// a colour with this style in it
    pub fn in_farbe(self, farbe: u8) -> u8 {
        farbe & 15 | (self as u8) << 4
    }

    pub fn spitz(self) -> bool {
        matches!(self, Baustil::Gotisch | Baustil::Backsteingotisch | Baustil::Neugotisch)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Teil {
    Schiff,
    Chor,
    /// round or of several sides, at the end of a choir or a nave
    Apsis,
    Seitenschiff,
    Querschiff,
    Turm,
    /// a small one that rides on a roof
    Reiter,
    /// a round one over the crossing, a chapel that is nothing but round
    Rundbau,
    Anbau,
}

/// what wing i of a church is
pub fn teil(t: &[Trakt], i: usize) -> Teil {
    let (x, s) = (&t[i], &t[0]);
    if x.ab > 0.05 {
        return Teil::Reiter;
    }
    if x.hat(merkmal::RUND) {
        return if i == 0 || x.traufe() > s.traufe() + 1.0 { Teil::Rundbau } else { Teil::Apsis };
    }
    if (x.breit - x.tief).abs() < 0.02 && x.geschosse >= 2 {
        return Teil::Turm;
    }
    if i == 0 {
        return Teil::Schiff;
    }
    if x.hat(merkmal::ARKADE) || x.dach == Dachform::Flach || x.hoch < 3.9 {
        return Teil::Anbau;
    }
    if x.dach == Dachform::Pult {
        return Teil::Seitenschiff;
    }
    if x.laengs && x.breit > s.breit + 1.0 { Teil::Querschiff } else { Teil::Chor }
}

/// how an opening ends at its top
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    Gerade,
    /// round all over: its springing is its middle, its foot does not count
    Kreis,
    Rund,
    /// a flat arch, so high as a share of half its breadth
    Flach(f32),
    /// two arcs, their radius as a share of its breadth (1: a triangle of equal sides fits under it)
    Spitz(f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Oeffnung {
    pub x: f32,
    /// half its breadth
    pub halb: f32,
    pub unten: f32,
    /// where its arch begins
    pub kaempfer: f32,
    pub form: Form,
}

impl Oeffnung {
    /// how high its arch is over the springing
    pub fn stich(&self) -> f32 {
        match self.form {
            Form::Gerade => 0.0,
            Form::Kreis | Form::Rund => self.halb,
            Form::Flach(k) => k * self.halb,
            Form::Spitz(k) => { let r = 2.0 * self.halb * k; let c = r - self.halb; sqrt((r * r - c * c).max(0.0)) }
        }
    }

    pub fn scheitel(&self) -> f32 {
        self.kaempfer + self.stich()
    }
}

/// one of a wing's four walls: its middle, along it to the right as one stands before it, outwards, half its length
#[derive(Clone, Copy, Debug)]
pub struct Wand {
    pub m: P,
    pub u: P,
    pub aus: P,
    pub halb: f32,
}

impl Wand {
    pub fn ort(&self, a: f32, b: f32) -> P {
        (self.m.0 + self.u.0 * a + self.aus.0 * b, self.m.1 + self.u.1 * a + self.aus.1 * b)
    }
}

/// 0 the front, 1 the right side, 2 the back, 3 the left side (as the picture's frames have it)
pub fn wand(t: &Trakt, n: usize) -> Wand {
    let (v, u) = (t.hin, (-t.hin.1, t.hin.0));
    let neg = |p: P| (-p.0, -p.1);
    let (a, b) = (0.5 * t.breit, 0.5 * t.tief);
    let (aus, laengs, tief, halb) = match n & 3 { 0 => (v, neg(u), b, a), 1 => (u, v, a, b), 2 => (neg(v), u, b, a), _ => (neg(u), neg(v), a, b) };
    Wand { m: (t.x + aus.0 * tief, t.z + aus.1 * tief), u: laengs, aus, halb }
}

/// how high a wing's roof is over a place, None beside it
pub fn dach_ueber(t: &Trakt, p: P) -> Option<f32> {
    let (u, v) = t.innen(p.0, p.1);
    let (a, b) = (0.5 * t.breit, 0.5 * t.tief);
    if t.hat(merkmal::RUND) {
        let r = sqrt(u * u + v * v);
        return (r < a + 0.04).then(|| t.traufe() + t.dachhoch * (1.0 - r / a).max(0.0));
    }
    if u.abs() > a + 0.04 || v.abs() > b + 0.04 {
        return None;
    }
    let (la, lc, x, y) = if t.laengs { (a, b, u, v) } else { (b, a, v, u) };
    let quer = (1.0 - y.abs() / lc).max(0.0);
    let k = match t.dach {
        Dachform::Flach | Dachform::Ohne => 0.0,
        Dachform::Pult => 0.5 - 0.5 * v / b,
        Dachform::Zelt | Dachform::Kuppel => quer.min(1.0 - x.abs() / la).max(0.0),
        Dachform::Walm => quer.min((la - x.abs()) / lc.min(la)).max(0.0),
        _ => quer,
    };
    Some(t.traufe() + k * t.dachhoch)
}

/// how high other wings of the building stand before a place (0: nothing does)
pub fn bedeckt(t: &[Trakt], i: usize, p: P) -> f32 {
    t.iter().enumerate().filter(|(k, q)| *k != i && q.ab < 0.05).filter_map(|(_, q)| dach_ueber(q, p)).fold(0.0, f32::max)
}

/// how many sides a round wing has
pub fn seiten(stil: Baustil) -> usize {
    match stil { Baustil::Gotisch | Baustil::Backsteingotisch | Baustil::Neugotisch => 8, Baustil::Nachkrieg => 12, _ => 16 }
}

/// side i of a round wing of n sides (their middles stand half its breadth from its own; the first looks to its front)
pub fn rundwand(t: &Trakt, i: usize, n: usize) -> Wand {
    let a = 0.5 * t.breit;
    let w = i as f32 * core::f32::consts::TAU / n as f32;
    let (s, c) = crate::math::sin_cos(w);
    let u = (-t.hin.1, t.hin.0);
    let aus = (u.0 * s + t.hin.0 * c, u.1 * s + t.hin.1 * c);
    let halb = a * crate::math::sin(core::f32::consts::PI / n as f32) / crate::math::cos(core::f32::consts::PI / n as f32);
    Wand { m: (t.x + aus.0 * a, t.z + aus.1 * a), u: (aus.1, -aus.0), aus, halb }
}

/// the bays of a long wall: how many
pub fn felder(stil: Baustil, lang: f32, hoch: f32) -> usize {
    let feld = match stil {
        Baustil::Romanisch => 3.2 + 0.10 * hoch,
        Baustil::Barock => 3.4 + 0.16 * hoch,
        Baustil::Nachkrieg => 2.4,
        _ => 3.1 + 0.15 * hoch,
    };
    ((lang / feld + 0.35) as usize).max(1)
}

/// a window of this style in a bay so wide, in a wall so high, over what stands before it
fn eines(stil: Baustil, x: f32, feld: f32, hoch: f32, ueber: f32) -> Option<Oeffnung> {
    let (halb, unten, form) = match stil {
        Baustil::Romanisch => ((0.075 * feld + 0.12 + 0.012 * hoch).min(0.8), 0.50 * hoch, Form::Rund),
        Baustil::Gotisch | Baustil::Backsteingotisch => ((0.20 * feld).min(1.9), (0.24 * hoch).max(1.7), Form::Spitz(1.0)),
        Baustil::Neugotisch => ((0.155 * feld).min(1.4), (0.27 * hoch).max(1.8), Form::Spitz(1.15)),
        Baustil::Barock => ((0.17 * feld).min(1.3), (0.30 * hoch).max(1.9), Form::Rund),
        Baustil::Nachkrieg => ((0.18 * feld).min(0.5), 0.16 * hoch, Form::Gerade),
    };
    let unten = if ueber > unten - 0.35 { ueber + 0.45 } else { unten };
    let mut o = Oeffnung { x, halb, unten, kaempfer: 0.0, form };
    let oben = match stil {
        // (small ones: three times as high as broad)
        Baustil::Romanisch => (unten + 4.4 * halb).min(0.88 * hoch - 0.2),
        _ => hoch - 0.10 * hoch - 0.35,
    };
    // (a low strip of wall over an aisle: the window grows narrower with it)
    if oben - unten < 2.6 * halb {
        o.halb = (oben - unten) / 2.6;
    }
    o.kaempfer = oben - o.stich();
    (o.halb > 0.22 && o.kaempfer > unten + 0.25).then_some(o)
}

/// a wall's windows: none where another wing stands before it, over an aisle the short ones that light the nave
pub fn fenster(t: &[Trakt], i: usize, n: usize) -> Vec<Oeffnung> {
    let (x, stil) = (&t[i], Baustil::von(&t[i]));
    let (w, hoch) = (wand(x, n), x.traufe());
    let mut v = Vec::new();
    let was = teil(t, i);
    if matches!(was, Teil::Turm | Teil::Reiter | Teil::Rundbau | Teil::Apsis | Teil::Anbau) || x.hat(merkmal::FENSTERLOS) {
        return v;
    }
    let frei = |o: &Oeffnung| [-1.0f32, 0.0, 1.0].iter().map(|k| bedeckt(t, i, w.ort(o.x + k * (o.halb + 0.25), 0.3))).fold(0.0, f32::max);
    let laengs = if x.laengs { n & 1 == 0 } else { n & 1 == 1 };
    let tuer = portal(t, i).filter(|_| n == 0);
    // ---- a gable's wall: a rose or a tall window over the door, one on each side of a tower
    if !laengs {
        // (this wall's own breadth: a transept's gables look to the sides)
        let breit = 2.0 * w.halb;
        let mitte = bedeckt(t, i, w.ort(0.0, 0.3));
        if mitte > 0.6 * hoch {
            let rand = (0..40).map(|k| 0.05 * (k + 1) as f32 * 0.5 * w.halb).find(|a| bedeckt(t, i, w.ort(*a, 0.3)) < 0.5).unwrap_or(w.halb);
            let feld = w.halb - rand;
            if feld > 2.0 {
                for k in [-1.0f32, 1.0] {
                    v.extend(eines(stil, k * (rand + 0.5 * feld), feld.min(5.0), hoch, 0.0).filter(|o| frei(o) < 0.5));
                }
            }
            return v;
        }
        let ueber = mitte.max(tuer.map_or(0.0, |p| p.o.scheitel() + if p.giebel { 1.9 * p.o.halb } else { 0.9 }));
        let gross = stil.spitz() || stil == Baustil::Romanisch;
        if gross && (tuer.is_some() || was == Teil::Querschiff) && hoch - ueber > 0.42 * breit.min(9.0) && breit > 7.0 {
            // (a rose, higher than the side windows' middle)
            let r = (0.17 * breit).min(0.42 * (hoch - ueber)).min(3.4);
            v.push(Oeffnung { x: 0.0, halb: r, unten: 0.0, kaempfer: ueber + 0.5 * (hoch - ueber) + 0.15 * r, form: Form::Kreis });
        } else {
            v.extend(eines(stil, 0.0, (0.34 * breit).clamp(2.6, 7.0), hoch, ueber));
        }
        let seit = 0.5 * w.halb + 0.13 * breit.min(14.0);
        if breit > 9.0 {
            for k in [-1.0f32, 1.0] {
                // (as far out as leaves half a metre of wall beside it, not into the one in the middle)
                let innen = v.first().map_or(0.0, |o| o.halb);
                v.extend(eines(stil, k * seit, 0.30 * breit.min(18.0), hoch, 0.0).map(|o| Oeffnung { x: k * seit.min(w.halb - o.halb - 0.5), ..o }).filter(|o| frei(o) < 0.5 && o.x.abs() > innen + o.halb + 0.4));
            }
        }
        return v;
    }
    let zahl = felder(stil, 2.0 * w.halb, hoch);
    let feld = 2.0 * w.halb / zahl as f32;
    for k in 0..zahl {
        let a = -w.halb + feld * (k as f32 + 0.5);
        let ueber = frei(&Oeffnung { x: a, halb: 0.2 * feld, unten: 0.0, kaempfer: 0.0, form: Form::Gerade });
        v.extend(eines(stil, a, feld, hoch, ueber));
    }
    if let Some(p) = tuer {
        v.retain(|o| (o.x - p.o.x).abs() > o.halb + p.o.halb + 0.9 || o.unten > p.o.scheitel() + 0.8);
    }
    v
}

/// the windows of one side of a round wing
pub fn rundfenster(t: &[Trakt], i: usize, k: usize) -> Option<Oeffnung> {
    let (x, stil) = (&t[i], Baustil::von(&t[i]));
    let n = seiten(stil);
    let w = rundwand(x, k, n);
    // (every other side of a round one, off its axis none)
    if n == 16 && k % 2 == 1 || bedeckt(t, i, w.ort(0.0, 0.3)) > 0.3 * x.traufe() || x.hat(merkmal::TUER) && k == 0 {
        return None;
    }
    let feld = if n == 16 { 4.2 * w.halb } else { 2.0 * w.halb };
    eines(stil, 0.0, feld.clamp(2.0, 6.0), x.traufe(), 0.0).map(|mut o| { o.halb = o.halb.min(0.62 * w.halb); let oben = x.traufe() * 0.9 - 0.35; o.kaempfer = o.kaempfer.max(oben.min(o.kaempfer + 9.0) - o.stich()).min(oben - o.stich()); o })
}

#[derive(Clone, Copy, Debug)]
pub struct Portal {
    pub o: Oeffnung,
    /// its block stands so far out of the wall, its steps, a gable over it
    pub vor: f32,
    pub stufen: usize,
    pub giebel: bool,
}

/// the door in the middle of a wing's front
pub fn portal(t: &[Trakt], i: usize) -> Option<Portal> {
    let x = &t[i];
    let w = wand(x, 0);
    if !x.hat(merkmal::TUER) || x.ab > 0.05 || bedeckt(t, i, w.ort(0.0, 0.3)) > 0.5 {
        return None;
    }
    let stil = Baustil::von(x);
    let gross = x.breit.max(0.6 * x.traufe());
    let halb = (0.095 * gross + 0.10).clamp(0.62, 1.7).min(0.24 * x.breit);
    let hoch = (0.24 * x.traufe()).max(2.05).min((1.15 + 1.9 * halb).max(2.05));
    let form = match stil { Baustil::Romanisch | Baustil::Barock => Form::Rund, Baustil::Nachkrieg => Form::Gerade, _ => Form::Spitz(1.0) };
    let stufen = match stil { Baustil::Nachkrieg => 0, Baustil::Barock => 1, _ => if gross > 14.0 { 4 } else if gross > 8.0 { 3 } else { 2 } };
    let o = Oeffnung { x: 0.0, halb, unten: 0.0, kaempfer: hoch, form };
    Some(Portal { o, vor: if stufen == 0 { 0.0 } else { (0.10 + 0.17 * stufen as f32).min(0.75) }, stufen, giebel: matches!(stil, Baustil::Gotisch | Baustil::Neugotisch) && gross > 6.5 })
}

/// where a tower's cornices run; the last one under the floor of the bells
pub fn gurte(t: &Trakt) -> Vec<f32> {
    let h = glockenboden(t);
    let zahl = ((h / (1.25 * t.breit) + 0.4) as usize).max(1);
    (1..=zahl).map(|k| h * k as f32 / zahl as f32).collect()
}

/// the floor of the bells
pub fn glockenboden(t: &Trakt) -> f32 {
    let h = t.traufe();
    // (a low one: rather a small belfry than none)
    h - (0.85 * t.breit + 1.7).max(3.0).min(0.36 * h)
}

#[derive(Clone, Debug, Default)]
pub struct Turmseite {
    /// openings for the bells, small windows below, the clock: its middle, its radius
    pub glocken: Vec<Oeffnung>,
    pub fenster: Vec<Oeffnung>,
    pub uhr: Option<[f32; 2]>,
}

/// side n of a tower
pub fn turm(t: &[Trakt], i: usize, n: usize) -> Turmseite {
    let (x, stil) = (&t[i], Baustil::von(&t[i]));
    let w = wand(x, n);
    let ueber = bedeckt(t, i, w.ort(0.0, 0.3)).max(bedeckt(t, i, w.ort(0.6 * w.halb, 0.3))).max(bedeckt(t, i, w.ort(-0.6 * w.halb, 0.3)));
    let (hoch, boden) = (x.traufe(), glockenboden(x));
    let mut s = Turmseite::default();
    let (unten, oben) = (boden + 0.45, hoch - 0.95);
    let b = x.breit;
    // ---- the bells': how many, half how broad, what is between two of them
    let (zahl, halb, luecke, form) = match stil {
        Baustil::Romanisch => if b > 7.0 { (4, 0.058 * b, 0.0, Form::Rund) } else { (2, 0.075 * b, 0.0, Form::Rund) },
        Baustil::Gotisch => if b > 7.2 { (2, 0.115 * b, 0.10 * b, Form::Spitz(1.0)) } else { (1, 0.165 * b, 0.0, Form::Spitz(1.0)) },
        Baustil::Backsteingotisch => if b > 7.2 { (3, 0.070 * b, 0.07 * b, Form::Spitz(1.0)) } else { (2, 0.080 * b, 0.09 * b, Form::Spitz(1.0)) },
        Baustil::Neugotisch => (2, 0.085 * b, 0.075 * b, Form::Spitz(1.15)),
        Baustil::Barock => (1, 0.155 * b, 0.0, Form::Rund),
        Baustil::Nachkrieg => (0, 0.0, 0.0, Form::Gerade),
    };
    // (small round ones share a column: a hand between them)
    let je = 2.0 * halb + if luecke > 0.0 { luecke } else { 0.24 };
    for k in 0..zahl {
        let mitte = (k as f32 - 0.5 * (zahl - 1) as f32) * je + if zahl == 4 { if k < 2 { -0.05 * b } else { 0.05 * b } } else { 0.0 };
        let mut o = Oeffnung { x: mitte, halb, unten: unten.max(ueber + 0.4), kaempfer: 0.0, form };
        let hoechstens = o.unten + halb * if stil == Baustil::Romanisch { 5.4 } else { 7.5 };
        o.kaempfer = oben.min(hoechstens) - o.stich();
        if o.kaempfer > o.unten + 0.5 {
            s.glocken.push(o);
        }
    }
    // ---- the clock on the wall under them, whole, a hand from the cornice
    let r = (0.155 * b).clamp(0.60, 1.55).min(0.20 * boden);
    let y = boden - 0.45 - r;
    if x.hat(merkmal::UHR) && y - r > ueber + 0.25 {
        s.uhr = Some([y, r]);
    }
    // ---- small windows, one a storey
    let g = gurte(x);
    let mut von = 0.0f32;
    let tuer = portal(t, i).filter(|_| n == 0).map_or(0.0, |p| p.o.scheitel() + if p.giebel { 2.0 * p.o.halb } else { 0.9 });
    let schmal = 0.030 * b + 0.06;
    for e in g {
        let m = von + 0.46 * (e - von);
        let o = Oeffnung { x: 0.0, halb: schmal, unten: m - 3.4 * schmal, kaempfer: m + 2.2 * schmal, form: if form == Form::Gerade { Form::Gerade } else { form } };
        if o.unten > ueber.max(tuer) + 0.3 && s.uhr.is_none_or(|u| o.scheitel() + 0.3 < u[0] - u[1]) && !x.hat(merkmal::FENSTERLOS) {
            s.fenster.push(o);
        }
        von = e;
    }
    s
}

/// a buttress: the middle of its foot at the wall, outwards, half its breadth, how far it stands out, how high it is, in how many steps
#[derive(Clone, Copy, Debug)]
pub struct Pfeiler {
    pub ort: P,
    pub hin: P,
    pub halb: f32,
    pub vor: f32,
    pub hoch: f32,
    pub stufen: usize,
    /// on an aisle of a great church: it goes on over the aisle's roof and holds an arch against the nave's wall, so high
    pub bogen: Option<f32>,
}

/// the buttresses of wing i
pub fn pfeiler(t: &[Trakt], i: usize) -> Vec<Pfeiler> {
    let (x, stil) = (&t[i], Baustil::von(&t[i]));
    let was = teil(t, i);
    let mut v = Vec::new();
    if !stil.spitz() || x.ab > 0.05 || matches!(was, Teil::Reiter | Teil::Anbau | Teil::Rundbau) {
        return v;
    }
    let hoch = x.traufe();
    if hoch < 4.6 {
        return v;
    }
    let mut dazu = |ort: P, hin: P, halb: f32, vor: f32, h: f32, bogen: Option<f32>| {
        // (none in another wing, none before one's window)
        let an = |b: f32, a: f32| (ort.0 + hin.0 * b - hin.1 * a, ort.1 + hin.1 * b + hin.0 * a);
        if [(0.15, 0.0), (vor, halb), (vor, -halb), (0.5 * vor, 0.0)].iter().any(|q| bedeckt(t, i, an(q.0, q.1)) > 0.5) {
            return;
        }
        v.push(Pfeiler { ort, hin, halb, vor, hoch: h, stufen: if h > 9.0 { 3 } else { 2 }, bogen });
    };
    if was == Teil::Turm {
        // ---- two at each corner, square to each other
        let (halb, vor) = ((0.062 * x.breit).clamp(0.30, 0.62), (0.13 * x.breit).clamp(0.55, 1.5));
        for n in 0..4 {
            let w = wand(x, n);
            for s in [-1.0f32, 1.0] {
                dazu(w.ort(s * (w.halb - halb), 0.0), w.aus, halb, vor, if stil == Baustil::Neugotisch { 0.80 } else { 0.62 } * glockenboden(x), None);
            }
        }
        return v;
    }
    let (halb, vor) = ((0.028 * hoch + 0.14).clamp(0.26, 0.60), (0.075 * hoch + 0.22).clamp(0.55, 1.7));
    if was == Teil::Apsis {
        let n = seiten(stil);
        for k in 0..n {
            let w = rundwand(x, k, n);
            let (o, m) = (w.ort(w.halb, 0.0), (x.x, x.z));
            let (dx, dz) = (o.0 - m.0, o.1 - m.1);
            let l = sqrt(dx * dx + dz * dz).max(1e-3);
            dazu(o, (dx / l, dz / l), halb, vor, 0.84 * hoch, None);
        }
        return v;
    }
    for n in 0..4 {
        let w = wand(x, n);
        let laengs = if x.laengs { n & 1 == 0 } else { n & 1 == 1 };
        // (an aisle has them at its low side)
        if was == Teil::Seitenschiff && n != 0 {
            continue;
        }
        if !laengs && was != Teil::Seitenschiff {
            // (a gable: at its corners)
            if n == 0 || was == Teil::Querschiff || was == Teil::Chor {
                for s in [-1.0f32, 1.0] {
                    dazu(w.ort(s * (w.halb - halb), 0.0), w.aus, halb, vor, 0.80 * hoch, None);
                }
            }
            continue;
        }
        let zahl = felder(stil, 2.0 * w.halb, hoch);
        for k in 0..=zahl {
            let a = (-w.halb + 2.0 * w.halb * k as f32 / zahl as f32).max(-w.halb + halb).min(w.halb - halb);
            let hinten = &t[0];
            let bogen = (was == Teil::Seitenschiff && hinten.traufe() > 1.8 * hoch && k > 0 && k < zahl).then(|| 0.80 * hinten.traufe());
            dazu(w.ort(a, 0.0), w.aus, halb, vor, if bogen.is_some() { 1.55 * hoch } else { 0.82 * hoch }, bogen);
        }
    }
    v
}

/// a tower's roof
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Helm {
    /// four faces
    Zelt,
    /// eight faces, at the corners of its foot small ones that lead over to four
    Achteck,
    Sattel,
    Haube,
    Flach,
}

pub fn helm(t: &Trakt) -> Helm {
    match t.dach {
        Dachform::Kuppel => Helm::Haube,
        Dachform::Sattel | Dachform::Krueppelwalm | Dachform::Walm => Helm::Sattel,
        Dachform::Flach | Dachform::Ohne | Dachform::Pult => Helm::Flach,
        _ => if t.dachhoch > 1.30 * t.breit { Helm::Achteck } else { Helm::Zelt },
    }
}
