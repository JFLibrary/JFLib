// landstrich/aufbau/fassade -- the plan of a wing's front: what kind of windows it has, how many bays, where its windows, doors, gates and shop panes are,
// how far they lie back in the wall.  One plan for the picture (game2 bild_land/haeuser/wand.rs) and for the sheets (tafeln.rs), so what one looks
// through is what one can shoot and climb through.
//
//   Art, masse       the kinds of windows, their measures as shares of a storey's bay; `art` which kind a wing has
//   geschlossen      has a wing four closed walls on its plan's edge
//   schwelle         where a gate's sill lies on sloping ground, how long the drive up to it is
//   Davor            what stands before a wall: it has no windows there
//   schornsteine     a wing's chimneys
//   Plan             a wing's front: `felder` bays, `tuermass`, `tormass`, `ladenmass` measures, `balkon_an`, `rueckt`; `loecher`: all openings of a storey
//
// Along a wall a runs from its middle to the right as one stands before it (kirchenbau::wand); heights are what the caller counts them from.

use alloc::vec::Vec;

use super::Fuell;
use crate::typen::{merkmal, Dachform, Fassade, Haus, Hausart, Trakt};

/// what kind of windows a storey has
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Art {
    /// small casements with bars: villages, old streets
    Klein,
    /// tall ones with a light at the top: 1870 .. 1914
    Hoch,
    /// broad ones of two wings: 1920 .. 1970
    Zwei,
    /// one large pane and a narrow wing, grey frames
    Modern,
    /// one band from end to end
    Band,
    /// a slab's: between joints
    Platte,
    /// the same with a loggia every other bay
    Loggia,
    /// glass all over
    Glas,
    /// tall windows of many small panes under a flat arch
    Werk,
    /// a high strip of clear sheet
    Blech,
    /// tall, round at the top
    Kirche,
    /// small and high up: stables, barns
    Stall,
    /// a tower's: slits, on top openings for the bells
    Turm,
    Ohne,
}

/// as shares of a bay and a storey: half its breadth, its lower and its upper edge; a bay's breadth (m)
#[derive(Clone, Copy, Debug)]
pub struct Masse {
    pub feld: f32,
    pub halb: f32,
    pub unten: f32,
    pub oben: f32,
}

pub fn masse(a: Art) -> Masse {
    let m = |feld, halb, unten, oben| Masse { feld, halb, unten, oben };
    match a {
        Art::Klein => m(2.2, 0.215, 0.31, 0.71),
        Art::Hoch => m(2.35, 0.235, 0.235, 0.79),
        Art::Zwei => m(2.9, 0.25, 0.33, 0.79),
        Art::Modern => m(3.0, 0.235, 0.30, 0.81),
        Art::Band => m(3.0, 0.485, 0.30, 0.77),
        Art::Platte => m(3.3, 0.27, 0.33, 0.82),
        Art::Loggia => m(3.3, 0.44, 0.05, 0.86),
        Art::Glas => m(3.0, 0.485, 0.25, 0.96),
        Art::Werk => m(4.2, 0.33, 0.24, 0.80),
        Art::Blech => m(6.0, 0.40, 0.72, 0.88),
        Art::Kirche => m(4.4, 0.17, 0.22, 0.82),
        Art::Stall => m(3.0, 0.15, 0.50, 0.70),
        Art::Turm | Art::Ohne => m(3.0, 0.0, 0.5, 0.5),
    }
}

/// what kind of windows a wing has
pub fn art(h: Hausart, t: &Trakt, wurf: u32) -> Art {
    use Hausart as H;
    let flach = t.dach == Dachform::Flach;
    let nach_hoehe = |alt: bool| {
        if t.hoch > 3.15 { Art::Hoch } else if alt || t.hoch < 2.70 || t.fassade == Fassade::Fachwerk { Art::Klein } else if t.hat(merkmal::SOLAR) || flach || (t.hoch > 2.74 && t.hoch < 2.76 && wurf & 0x30 == 0) { Art::Modern } else if (2.7..2.9).contains(&t.hoch) && t.fassade != Fassade::Bruchstein { Art::Zwei } else { Art::Klein }
    };
    // (as broad as deep, of several low storeys: a tower)
    let turm = (t.breit - t.tief).abs() < 0.02 && t.geschosse >= 2 && matches!(h, H::Kirche | H::Kapelle | H::Kloster | H::Burg | H::Stadttor | H::Mauerturm | H::Ruine);
    if t.hat(merkmal::FENSTERLOS) {
        return Art::Ohne;
    }
    if turm {
        return Art::Turm;
    }
    match h {
        H::Kirche | H::Kapelle => if t.hoch > 3.9 { Art::Kirche } else { Art::Klein },
        H::Kloster => if t.hoch > 5.0 { Art::Kirche } else { Art::Klein },
        H::Scheune | H::Stall | H::Schuppen | H::Garage | H::Silo | H::Saegewerk | H::Umspannwerk | H::Burg | H::Stadttor | H::Mauerturm | H::Munitionsbunker | H::Wassermuehle if t.geschosse < 2 || h == H::Burg => Art::Stall,
        H::Gewaechshaus => Art::Glas,
        H::Halle | H::Lager | H::Werkstatt | H::Gueterhalle | H::Fahrzeughalle | H::Lokschuppen | H::Fabrik | H::Kraftwerk | H::Steinbruch | H::Biogas => {
            if t.fassade == Fassade::Glas { Art::Glas } else if t.fassade == Fassade::Blech { Art::Blech } else if t.hoch >= 4.0 { Art::Werk } else if t.hoch > 3.15 && !flach { Art::Hoch } else { Art::Zwei }
        }
        H::Hafenspeicher => Art::Klein,
        H::Plattenbau => if wurf & 3 == 0 { Art::Zwei } else { Art::Platte },
        H::Hochhaus | H::Punkthaus | H::Zeile => match t.fassade { Fassade::Glas => Art::Glas, Fassade::Platte => Art::Platte, _ => Art::Zwei },
        H::Buero | H::Krankenhaus | H::Universitaet | H::Schule | H::Post | H::Polizei | H::Feuerwehr | H::Bank | H::Museum | H::Hotel | H::Bahnhof | H::Theater | H::Rathaus => match t.fassade {
            Fassade::Glas => Art::Glas,
            Fassade::Beton | Fassade::Platte => Art::Band,
            Fassade::Putz | Fassade::Klinker if flach && matches!(h, H::Buero | H::Schule | H::Universitaet | H::Krankenhaus) => Art::Band,
            _ if t.hoch > 5.2 => Art::Kirche,
            _ => nach_hoehe(false),
        },
        H::Supermarkt | H::Tankstelle | H::Kaufhaus | H::Parkhaus | H::Markthalle | H::Sporthalle | H::Schwimmbad | H::Stadion => match t.fassade {
            Fassade::Glas => Art::Glas,
            Fassade::Blech => Art::Blech,
            Fassade::Beton | Fassade::Klinker | Fassade::Putz if t.hoch < 5.5 => Art::Band,
            _ => Art::Werk,
        },
        H::Schloss => Art::Hoch,
        _ => nach_hoehe(matches!(h, H::Bauernhaus | H::Gasthof | H::Berghuette | H::Forsthaus | H::Jagdhuette)),
    }
}

/// a storey's height as it is built
pub fn hoehe(t: &Trakt) -> f32 {
    t.hoch.max(if t.ab > 0.05 { 0.1 } else { 1.8 })
}

/// has a wing four closed walls on its plan's edge, up to its eaves?  Not what burnt, what is being built, what is open, round, or a church
pub fn geschlossen(h: &Haus, t: &Trakt) -> bool {
    use Hausart as H;
    t.ab < 0.05 && !t.hat(merkmal::ZERSTOERT) && !t.hat(merkmal::RUND) && !crate::ruinen::steht_offen(h.art, t) && crate::rohbau::Stand::von(h.art, t).is_none()
        && !matches!(h.art, H::Kirche | H::Kapelle | H::Burg | H::Mauerturm | H::Stadttor | H::Wasserturm | H::Aussichtsturm | H::Ruine | H::Parkhaus | H::Bahnsteigdach | H::Stadion | H::Gewaechshaus | H::Kran | H::Foerderturm | H::Sendemast | H::Windrad | H::Windmuehle | H::Kuehlturm | H::Schlot | H::Gasometer | H::Tank | H::Silo | H::Biogas)
}

/// the steepest drive up to a gate, the longest (m)
pub const STEIL: f32 = 0.12;
const AUFFAHRT: f32 = 4.0;

/// where a gate's sill lies and how long the drive up to it is.  y: the house's floor; `grund`: the ground so far before the gate.  A sill as high as the floor
/// where a drive no steeper than `STEIL` reaches it; on a slope that falls away faster the gate sits lower in its wall, at the ground
pub fn schwelle(y: f32, grund: &dyn Fn(f32) -> f32) -> (f32, f32) {
    let mut best = (grund(0.1) + 0.03, 0.0);
    for i in 1..=8 {
        let l = AUFFAHRT * i as f32 / 8.0;
        let h = grund(l) + STEIL * l;
        if h > best.0 + 0.02 {
            best = (h, l);
        }
        if best.0 >= y {
            break;
        }
    }
    // (the ground stands higher than the floor: the gate begins there)
    if best.1 == 0.0 { best } else { (best.0.min(y), best.1) }
}

/// how high something else stands before a place of a wall: (along it, so far before it) -> its eaves, f32::MIN where nothing does
pub type Vor<'a> = &'a dyn Fn(f32, f32) -> f32;

/// what stands right before a wall: the lowest and the highest of it, at how many of the places one looks at something does
#[derive(Clone, Copy, Debug)]
pub struct Davor {
    pub lo: f32,
    pub hi: f32,
    pub daran: i32,
    pub zahl: i32,
}

/// a: half the wall's length, y0: its foot
pub fn davor(a: f32, y0: f32, f: Vor) -> Davor {
    let (mut lo, mut hi, mut daran) = (f32::MAX, f32::MIN, 0);
    let k = if a > 9.0 { 5 } else { 3 };
    for i in 0..k {
        let h = f((i as f32 / (k - 1) as f32 - 0.5) * 1.8 * a, 0.28);
        (lo, hi, daran) = (lo.min(h), hi.max(h), daran + i32::from(h > y0 + 1.0));
    }
    Davor { lo, hi, daran, zahl: k }
}

/// an opening of a wall: what is in it, from .. to along the wall and up, how far back what fills it lies (less than 0: before the wall)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loch {
    pub was: Fuell,
    pub x: [f32; 2],
    pub y: [f32; 2],
    pub tief: f32,
}

/// a shop's front: how many bays, a bay's breadth, the top of its panes, half a post, in which bay its door is
#[derive(Clone, Copy, Debug)]
pub struct Ladenmass {
    pub zahl: i32,
    pub feld: f32,
    pub oben: f32,
    pub pfosten: f32,
    pub eingang: i32,
}

/// how far a shop's panes lie back (m)
pub const LADENTIEF: f32 = 0.30;

/// a wing's front
#[derive(Clone, Copy, Debug)]
pub struct Plan<'a> {
    pub t: &'a Trakt,
    pub haus: &'a Haus,
    pub art: Art,
    /// a storey's height (`hoehe`)
    pub hoch: f32,
    /// which of its walls show themselves to a street
    pub schau: [bool; 4],
}

impl<'a> Plan<'a> {
    /// of wing i of a building.  (A small one over another has windows like those below it)
    pub fn von(haus: &'a Haus, teile: &'a [Trakt], i: usize) -> Plan<'a> {
        let t = &teile[i];
        let wie = if t.ab > 2.0 && i > 0 && haus.art != Hausart::Kran { Trakt { hoch: teile[0].hoch, ..*t } } else { *t };
        Plan { t, haus, art: art(haus.art, &wie, haus.wurf), hoch: hoehe(t), schau: [true, false, false, false] }
    }

    /// which windows storey g of wall n has, how many bays.  a: half the wall's length
    pub fn felder(&self, a: f32, n: usize, g: u32) -> (Art, u32) {
        let art = match self.art {
            Art::Platte if self.t.hat(merkmal::BALKONE) && n == 0 && g > 0 && self.haus.wurf & 1 == 0 => Art::Loggia,
            a => a,
        };
        let zahl = ((2.0 * a / masse(art).feld + 0.35) as i32).max(1) as u32;
        (art, zahl)
    }

    /// half a window's breadth in a bay so broad
    pub fn halb(art: Art, feld: f32) -> f32 {
        let m = masse(art);
        (m.halb * feld).min(m.halb * m.feld * 1.12)
    }

    /// a bay's middle along the wall, half its window's breadth: for whatever is set over, under or before a window
    pub fn achse(&self, a: f32, n: usize, i: u32) -> (f32, f32) {
        let (art, zahl) = self.felder(a, n, 1);
        let feld = 2.0 * a / zahl as f32;
        (-a + (i as f32 + 0.5) * feld, Plan::halb(art, feld))
    }

    /// half a door's breadth, its height, in a storey so high
    pub fn tuermass(&self, h: f32) -> (f32, f32) {
        match self.art {
            Art::Kirche => (1.3, 3.4f32.min(0.45 * h)),
            Art::Turm => (0.95, 2.7f32.min(0.4 * h)),
            Art::Hoch => (0.72, 2.75f32.min(0.84 * h)),
            Art::Band | Art::Glas | Art::Platte | Art::Loggia | Art::Zwei if h > 3.0 || self.t.geschosse > 2 => (0.85, 2.35f32.min(0.86 * h)),
            _ => (0.55, 2.12f32.min(0.86 * h)),
        }
    }

    /// the front's gates: how many, half their breadth, their height
    pub fn tormass(&self, a: f32) -> (u32, f32, f32) {
        use Hausart as H;
        let l = 2.0 * a;
        let h = self.t.geschosse as f32 * self.hoch;
        let z = |je: f32, hoechstens: u32| ((l / je) as u32).clamp(1, hoechstens);
        match self.haus.art {
            H::Garage => (z(3.2, 12), (0.42 * l).min(1.22), 2.15f32.min(h - 0.2)),
            H::Scheune | H::Stall | H::Schuppen | H::Bauernhaus | H::Forsthaus | H::Wassermuehle | H::Saegewerk => (z(13.0, 2), (0.30 * l).min(1.9), (0.74 * h).clamp(2.0, 4.0)),
            H::Fahrzeughalle | H::Feuerwehr => (z(5.6, 16), (0.42 * l).min(2.1), (0.80 * h).clamp(2.4, 4.4)),
            H::Lokschuppen => (1, (0.36 * l).min(2.3), (0.86 * h).min(5.2)),
            H::Gueterhalle => (z(8.0, 8), 1.6, (0.62 * h).min(3.2)),
            // (under a second storey no higher than the first: its floor runs across right behind them)
            _ => (z(14.0, 7), (0.30 * l).min(2.0), (0.70 * h).clamp(2.2, 4.4).min(if self.t.geschosse > 1 { (self.hoch - 0.35 - if self.t.hat(merkmal::RAMPE) { 1.1 } else { 0.0 }).max(2.0) } else { f32::MAX })),
        }
    }

    /// the middle of gate i of so many
    pub fn tor(a: f32, i: u32, zahl: u32) -> f32 {
        -a + (i as f32 + 0.5) * 2.0 * a / zahl as f32
    }

    /// does the front have its gates
    pub fn hat_tore(&self, a: f32) -> bool {
        self.t.hat(merkmal::TORE) && a > 0.9
    }

    /// is x behind one of the front's gates or right beside it
    pub fn im_tor(&self, a: f32, x: f32) -> bool {
        let (zahl, halb, _) = self.tormass(a);
        (0..zahl).any(|i| (Plan::tor(a, i, zahl) - x).abs() < halb + 0.9)
    }

    /// a gate's sill, how long the drive up to it is (`y0`: the house's floor; `grund`: the ground at a place along the front, so far before it).  A loading ramp
    /// has the gates over it; rails run into an engine shed as they lie
    pub fn torschwelle(&self, x: f32, halb: f32, y0: f32, grund: &dyn Fn(f32, f32) -> f32) -> (f32, f32) {
        if self.t.hat(merkmal::RAMPE) {
            (y0 + 1.1, 0.0)
        } else if self.haus.art == Hausart::Lokschuppen {
            (grund(x, 0.2).min(y0) + 0.03, 0.0)
        } else {
            schwelle(y0, &|l| [-halb, 0.0, halb].iter().map(|q| grund(x + q, l)).fold(f32::MIN, f32::max))
        }
    }

    /// how far back a window of this kind lies in its wall (m)
    pub fn rueckt(&self, art: Art) -> f32 {
        match art {
            Art::Hoch => 0.27,
            // (in a timbered wall it stands nearly at its face)
            Art::Klein | Art::Stall => if matches!(self.t.fassade, Fassade::Bruchstein | Fassade::Sandstein) { 0.32 } else if self.t.fassade == Fassade::Fachwerk { 0.055 } else { 0.21 },
            Art::Platte | Art::Band => 0.13,
            Art::Loggia => 1.10,
            _ => 0.17,
        }
    }

    /// is the wall n a front with ornament: a town house's of 1890 to the street
    pub fn reich(&self, n: usize) -> bool {
        self.schau[n & 3] && self.art == Art::Hoch && matches!(self.t.fassade, Fassade::Putz | Fassade::Backstein | Fassade::Klinker | Fassade::Sandstein)
    }

    /// (the wall, the first storey, every so many bays, the first of them) where a house has its balconies; a: half its front's length
    pub fn balkone(&self, a: f32) -> Option<(usize, u32, u32, u32)> {
        let t = self.t;
        let (art, zahl) = self.felder(a, 0, 1);
        // (to the street at slabs and towers, to the yard at the others)
        let vorn = matches!(self.haus.art, Hausart::Plattenbau | Hausart::Zeile | Hausart::Hochhaus | Hausart::Punkthaus) && self.haus.wurf & 2 == 0;
        let je = if zahl > 4 { 3 } else { 2 };
        (t.hat(merkmal::BALKONE) && art != Art::Loggia && zahl >= 2).then(|| (if vorn { 0 } else { 2 }, u32::from(t.geschosse > 1), je, (self.haus.wurf >> 17) % je.min(zahl)))
    }

    /// in which bay of its front a town house has balconies to the street
    pub fn strassenbalkone(&self, a: f32, n: usize) -> Option<u32> {
        let t = self.t;
        let zahl = self.felder(a, n, 1).1;
        (n == 0 && self.haus.art == Hausart::Stadthaus && self.reich(0) && t.geschosse >= 3 && t.ab <= 0.05 && !t.hat(merkmal::ERKER) && wuerfel(self.haus.wurf, 611) <= 0.24 && zahl >= 3).then_some(zahl / 2)
    }

    /// is there a balcony before a bay (its window is a door)
    pub fn balkon_an(&self, a: f32, n: usize, g: u32, i: u32) -> bool {
        self.balkone(a).is_some_and(|(wand, ab, je, i0)| n == wand && g >= ab && i >= i0 && (i - i0) % je == 0) || self.strassenbalkone(a, n).is_some_and(|q| i == q && g >= 1 && (g as i32) < (self.t.geschosse as i32 - 1).min(4))
    }

    /// how a shop's front is parted, its storey from y0 to y1
    pub fn ladenmass(&self, a: f32, [y0, y1]: [f32; 2]) -> Ladenmass {
        let zahl = ((2.0 * a / 4.0 + 0.5) as i32).max(1);
        let feld = 2.0 * a / zahl as f32;
        let h = y1 - y0;
        let k = self.haus.wurf >> 7;
        Ladenmass { zahl, feld, oben: y0 + (0.77 * h).min(3.1), pfosten: (0.10 * feld).min(0.28), eingang: (k >> 6) as i32 % zahl }
    }

    /// (is another house so close before wall n that it has no windows, has it windows); y: its foot, its eaves
    pub fn fenster(&self, a: f32, n: usize, [y0, y1]: [f32; 2], d: &Davor, vor: Vor) -> (bool, bool) {
        let brand = d.lo > y1 - 0.4;
        // (a wall at a neighbour's: no windows)
        // (a great house stands by itself: a tower at one corner of such a side leaves the rest its windows)
        let einzeln = 3 * d.daran <= d.zahl && matches!(self.haus.art, Hausart::Schloss | Hausart::Kloster | Hausart::Rathaus | Hausart::Universitaet | Hausart::Schule | Hausart::Krankenhaus | Hausart::Hotel | Hausart::Museum | Hausart::Theater | Hausart::Bahnhof | Hausart::Villa);
        let angebaut = brand || n & 1 == 1 && (d.hi > y0 + 1.0 && !einzeln || vor(0.0, 1.9) > y0 + 0.6 * (y1 - y0));
        (angebaut, !matches!(self.art, Art::Ohne | Art::Turm) && !angebaut && 2.0 * a > 2.4)
    }

    /// is there a window in the bay about x of storey g: none behind a gate, none where another wing begins.  hw: half its breadth, fu: its sill, y0: the storey's foot
    #[allow(clippy::too_many_arguments)]
    pub fn fenster_da(&self, a: f32, [n, g]: [u32; 2], x: f32, hw: f32, fu: f32, [y0, h]: [f32; 2], unten: f32, vor: Vor) -> bool {
        let tore = n == 0 && g == 0 && self.t.hat(merkmal::TORE);
        !(tore && y0 + h * unten < y0 + 4.6 && self.im_tor(a, x)) && [x - hw, x + hw].iter().all(|x| vor(*x, 0.28) < fu)
    }

    /// in which bay of storey g of wall n the front door is: the middle one, or the nearest to it beside a gate.  A front that is all gates has none, one
    /// goes in through them
    pub fn tuer_im_feld(&self, n: usize, g: u32, zahl: u32) -> Option<u32> {
        if n != 0 || g != 0 || !self.t.hat(merkmal::TUER) || self.t.ab >= 0.05 {
            return None;
        }
        let (a, mitte) = (0.5 * self.t.breit, zahl / 2);
        if !self.hat_tore(a) {
            return Some(mitte);
        }
        let ((tore, halb, _), tuer) = (self.tormass(a), self.tuermass(self.hoch).0);
        let frei = |i: u32| { let x = -a + (i as f32 + 0.5) * 2.0 * a / zahl as f32; x.abs() + tuer < a && (0..tore).all(|k| (Plan::tor(a, k, tore) - x).abs() > halb + tuer + 0.15) };
        (0..zahl).filter(|i| frei(*i)).min_by_key(|i| i.abs_diff(mitte))
    }

    /// a balcony's door: half its breadth, its foot over the storey's
    pub fn balkontuer(hw: f32) -> (f32, f32) {
        (hw.min(0.62), 0.13)
    }

    /// all openings of storey g of a wall that has windows, as the picture cuts them; y: the storey's foot and top.  Those of the gates: `tore`
    pub fn loecher(&self, a: f32, n: usize, g: u32, [y0, y1]: [f32; 2], vor: Vor, v: &mut Vec<Loch>) {
        if n == 0 && g == 0 && self.t.hat(merkmal::LADEN) {
            let l = self.ladenmass(a, [y0, y1]);
            for i in 0..l.zahl {
                let x = -a + i as f32 * l.feld;
                let q = [x + l.pfosten, x + l.feld - l.pfosten];
                let mut ab = q[0];
                if i == l.eingang {
                    ab = q[0] + 1.05f32.min(0.4 * (q[1] - q[0]));
                    v.push(Loch { was: Fuell::Tuer, x: [q[0], ab], y: [y0, l.oben], tief: LADENTIEF });
                }
                v.push(Loch { was: Fuell::Scheibe, x: [ab, q[1]], y: [y0, l.oben], tief: LADENTIEF });
            }
            return;
        }
        let (art, zahl) = self.felder(a, n, g);
        let m = masse(art);
        let h = y1 - y0;
        let feld = 2.0 * a / zahl as f32;
        let hw = Plan::halb(art, feld);
        let (fu, fo) = (y0 + m.unten * h, y0 + m.oben * h);
        let tuer = self.tuer_im_feld(n, g, zahl);
        // (some have the wall in one, their windows right before it: glued is glued, one looks through all the same)
        let davor = matches!(art, Art::Kirche | Art::Blech | Art::Glas) || art == Art::Band && self.t.fassade == Fassade::Glas;
        let tief = if davor { 0.0 } else if art == Art::Werk { 0.25 } else { self.rueckt(art) };
        for i in 0..zahl {
            let x = -a + (i as f32 + 0.5) * feld;
            if tuer == Some(i) {
                let (halb, hoch) = self.tuermass(h);
                v.push(Loch { was: Fuell::Tuer, x: [x - halb, x + halb], y: [y0, y0 + hoch], tief: if davor || art == Art::Werk { 0.0 } else { tief.min(0.2) } });
            } else if !self.fenster_da(a, [n as u32, g], x, hw, fu, [y0, h], m.unten, vor) {
                continue;
            } else if !davor && art != Art::Werk && self.balkon_an(a, n, g, i) {
                let (hb, u) = Plan::balkontuer(hw);
                v.push(Loch { was: Fuell::Scheibe, x: [x - hb, x + hb], y: [y0 + u, fo], tief });
            } else {
                v.push(Loch { was: Fuell::Scheibe, x: [x - hw, x + hw], y: [fu, fo], tief });
            }
        }
    }

    /// the front's gates; y0: the house's floor, `grund`: the ground before it (torschwelle)
    pub fn tore(&self, a: f32, y0: f32, grund: &dyn Fn(f32, f32) -> f32, v: &mut Vec<Loch>) {
        if !self.hat_tore(a) {
            return;
        }
        let (zahl, halb, hoch) = self.tormass(a);
        for i in 0..zahl {
            let x = Plan::tor(a, i, zahl);
            let schwelle = self.torschwelle(x, halb, y0, grund).0;
            v.push(Loch { was: Fuell::Tor, x: [x - halb, x + halb], y: [schwelle - 0.05, schwelle + hoch], tief: 0.0 });
        }
    }
}

/// a chimney: along the ridge and across it from the roof's middle, half its sides that way; its foot over the eaves, how much more than half a metre it stands
/// over the ridge
#[derive(Clone, Copy, Debug)]
pub struct Schornstein {
    pub a: f32,
    pub b: f32,
    pub halb: [f32; 2],
    pub fuss: f32,
    pub mehr: f32,
}

/// the chimneys of a wing; `wurf`: the wing's own throw
pub fn schornsteine(t: &Trakt, wurf: u32) -> Vec<Schornstein> {
    let (la, lb) = if t.laengs { (0.5 * t.breit, 0.5 * t.tief) } else { (0.5 * t.tief, 0.5 * t.breit) };
    let h = t.dachhoch;
    if !t.hat(merkmal::SCHORNSTEIN) || !matches!(t.dach, Dachform::Sattel | Dachform::Walm | Dachform::Krueppelwalm | Dachform::Mansarde) || la <= 2.5 {
        return Vec::new();
    }
    let w = |n: u32| wuerfel(wurf, 20 + n);
    let zahl = if la > 9.0 { 2 + (w(3) * 2.0) as u32 } else { 1 + (w(3) * 1.4) as u32 };
    (0..zahl).map(|i| {
        let a = ((i as f32 + 0.25 + 0.5 * w(4 + i)) / zahl as f32 - 0.5) * 1.7 * (la - 0.6);
        let b = (w(9 + i) - 0.5) * 0.5 * lb;
        Schornstein { a, b, halb: [0.38 + 0.25 * w(12), 0.28], fuss: if t.dach == Dachform::Mansarde { 0.68 * h } else { h * (1.0 - b.abs() / lb) - 0.4 }, mehr: 0.5 * w(13) }
    }).collect()
}

/// a throw of a building's: 0 .. 1 (the picture's form.rs `wuerfel`)
pub fn wuerfel(n: u32, k: u32) -> f32 {
    let mut h = n ^ k.wrapping_mul(0x9E37_79B9);
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
    ((h ^ (h >> 16)) & 0xFF_FFFF) as f32 / 16_777_216.0
}
