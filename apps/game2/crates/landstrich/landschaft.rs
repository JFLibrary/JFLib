//! The ground plan of a region: which lands meet in it and how, before any water ran.  A plan is a list of building stones (a massif, ridges side by
//! side, a scarp with its outliers, a rift, volcanoes, a high mountain front, moraines, table mountains, ...), each with its own place, direction,
//! size and height, and of the rivers it wants (entwurf.rs draws it from the seed).  form.rs lets the water work on it.

use crate::flusslauf::{misch, P};
use crate::math::{cos, exp, sin};
use crate::noise::{fbm, floor_i, grad, rand01, ridged, smooth, sqrt_fast};
use crate::{EBEN_Y, OST};
use alloc::vec::Vec;

/// what a region is above all
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Grundplan {
    /// ridges side by side, long valleys between them, rivers that break through
    Kaemme,
    /// one great massif, its valleys like a star
    Massiv,
    /// a long scarp with its outliers, a tableland behind it
    Stufenland,
    /// a broad rift between two mountain edges
    Graben,
    /// an old volcano, cones, maars
    Vulkanland,
    /// high mountains along one edge, their foreland with long lakes
    Hochgebirge,
    /// moraines and hundreds of lakes
    Seenplatte,
    /// hardly any relief, the best soil
    Boerde,
    /// a mighty river and what it left
    Stromland,
    /// the sea at one edge, marsh behind dykes
    Kueste,
    /// sand, dunes, bogs
    Heide,
    /// table mountains and gorges
    Sandstein,
    /// a dry tableland of limestone
    Karst,
    /// an even highland, winding valleys cut deep into it
    Rumpfland,
    /// a basin in a ring of mountains
    Becken,
    /// hills and valleys side by side
    Huegelland,
}

impl Grundplan {
    /// in the order the seeds take them: neighbours are far apart
    pub const ALLE: [Grundplan; 16] = [
        Grundplan::Kaemme, Grundplan::Kueste, Grundplan::Vulkanland, Grundplan::Stromland, Grundplan::Hochgebirge, Grundplan::Heide, Grundplan::Graben, Grundplan::Boerde,
        Grundplan::Massiv, Grundplan::Seenplatte, Grundplan::Stufenland, Grundplan::Huegelland, Grundplan::Rumpfland, Grundplan::Becken, Grundplan::Sandstein, Grundplan::Karst,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Grundplan::Kaemme => "Kammgebirge",
            Grundplan::Massiv => "Massiv",
            Grundplan::Stufenland => "Schichtstufenland",
            Grundplan::Graben => "Grabenland",
            Grundplan::Vulkanland => "Vulkanland",
            Grundplan::Hochgebirge => "Hochgebirgsrand",
            Grundplan::Seenplatte => "Seenplatte",
            Grundplan::Boerde => "Börde",
            Grundplan::Stromland => "Stromland",
            Grundplan::Kueste => "Küstenland",
            Grundplan::Heide => "Heide und Moor",
            Grundplan::Sandstein => "Sandsteinland",
            Grundplan::Karst => "Karsthochland",
            Grundplan::Rumpfland => "Rumpfhochland",
            Grundplan::Becken => "Beckenland",
            Grundplan::Huegelland => "Hügelland",
        }
    }
}

/// what lies under the soil
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Gestein {
    /// gravel, sand and loam the rivers brought
    Schwemmland,
    Sand,
    /// till: what the ice left, loam with stones
    Geschiebe,
    Loess,
    Ton,
    Kalk,
    Sandstein,
    Schiefer,
    Granit,
    Basalt,
    Torf,
}

impl Gestein {
    pub const ALLE: [Gestein; 11] = [Gestein::Schwemmland, Gestein::Sand, Gestein::Geschiebe, Gestein::Loess, Gestein::Ton, Gestein::Kalk, Gestein::Sandstein, Gestein::Schiefer, Gestein::Granit, Gestein::Basalt, Gestein::Torf];
}

/// a place before the water came
#[derive(Clone, Copy, Debug)]
pub struct Stelle {
    /// the old surface (m)
    pub h: f32,
    /// so much it rises while the water cuts it (m)
    pub hebt: f32,
    /// how easily it is cut, as a logarithm (0: loam, -2.3: hard rock)
    pub weich: f32,
    /// the steepest its slopes stay
    pub steil: f32,
    /// hummocks and hollows the ice left (m)
    pub kuppig: f32,
    /// dunes (m)
    pub duene: f32,
    /// glaciers lay here (0 .. 1)
    pub eis: f32,
    /// it swallows its streams (0 .. 1)
    pub karst: f32,
    pub sand: f32,
    pub loess: f32,
    pub moor: f32,
    /// mountains, not hills (0 .. 1)
    pub berg: f32,
    /// a low plain whose ground is wet: meadows, willows, ditches (0 .. 1)
    pub nieder: f32,
    pub gestein: Gestein,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Form {
    Massiv, Kaemme, Stufe, Graben, Schild, Alpen, Bogen, Kuppen, Sander, Tafel, Rumpf, Huegel, Ring, Moor, Duenen, Loess, Senke, Ruecken,
}

/// what a landscape between the mountains is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Raumart {
    /// a level plain of loess: large fields, hardly a wood
    Boerde,
    /// low swells of loess and clay: fields, orchards, copses on the tops
    Gaeu,
    /// hills with woods on them, valleys between
    Huegelland,
    /// low mountains, wooded all over
    Waldberge,
    /// what the ice left: short swells and hollows of till
    Moraenen,
    /// sand, dunes, pines
    Heide,
    /// low and wet: meadows
    Niederung,
    /// high level land, its streams cut deep into it
    Platte,
}

impl Raumart {
    pub const ALLE: [Raumart; 8] = [Raumart::Boerde, Raumart::Gaeu, Raumart::Huegelland, Raumart::Waldberge, Raumart::Moraenen, Raumart::Heide, Raumart::Niederung, Raumart::Platte];
}

/// a landscape: all that lies nearer to its middle than to any other's
#[derive(Clone, Copy, Debug)]
pub struct Raum {
    pub art: Raumart,
    pub x: f32,
    pub z: f32,
    /// the way its hills run
    pub hin: P,
    /// how high its hills are (1: as its kind's are)
    pub stark: f32,
    /// farther from its middle than others it still wins (1: as they)
    pub weit: f32,
    pub salz: u32,
}

/// one of the things a plan is made of
#[derive(Clone, Copy, Debug)]
pub struct Baustein {
    pub art: Form,
    pub x: f32,
    pub z: f32,
    /// the way it runs
    pub hin: P,
    /// half as long, half as wide
    pub l: f32,
    pub b: f32,
    pub hoch: f32,
    pub p: [f32; 4],
    pub salz: u32,
    pub gestein: Gestein,
}

/// where a river of the plan ends
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ende {
    Ort(P),
    /// in the river of that number
    Fluss(usize),
    Meer,
}

/// a river the plan asks for
#[derive(Clone, Debug)]
pub struct Wunsch {
    pub von: P,
    pub ueber: Vec<P>,
    pub nach: Ende,
    /// half as wide: where it begins, where it ends
    pub halb: [f32; 2],
    /// how far it swings to each side (in widths), how long it has done so
    pub spiel: f32,
    pub alter: f32,
    /// half its flood plain (m)
    pub aue: f32,
    /// how much it falls at least, at most
    pub gefaelle: [f32; 2],
    /// a wide bed of gravel with many arms (0 .. 1)
    pub kies: f32,
    /// it goes past this airfield (0: west, 1: east)
    pub platz: Option<usize>,
    /// men dug it: straight, level from lock to lock
    pub kanal: bool,
}

/// the sea: north or south of a line
#[derive(Clone, Copy, Debug)]
pub struct Meer {
    /// -1: in the north, 1: in the south
    pub seite: f32,
    /// so far from the middle its shore lies
    pub z: f32,
    pub y: f32,
    /// a spit of sand before a lagoon: so far out (0: none)
    pub haff: f32,
    /// how ragged its shore is
    pub buchten: f32,
    pub salz: u32,
}

/// a hollow the ice made: long and narrow, or broad
#[derive(Clone, Copy, Debug)]
pub struct Mulde {
    pub x: f32,
    pub z: f32,
    pub hin: P,
    pub l: f32,
    pub b: f32,
    /// how deep (< 0: a hill in a lake, an island)
    pub tief: f32,
    pub salz: u32,
    /// hollows of one number are one lake
    pub gruppe: u16,
}

impl Mulde {
    /// how far from its middle (1: its edge); it winds a little
    pub fn q(&self, x: f32, z: f32) -> f32 {
        let (dx, dz) = (x - self.x, z - self.z);
        let (b, s) = (self.b, self.salz);
        let w = |q: u32| 0.62 * b * grad(x / (1.5 * b), z / (1.5 * b), s ^ q) + 0.30 * b * grad(x / (0.55 * b), z / (0.55 * b), s ^ q ^ 1) + 0.10 * b * grad(x / (0.2 * b), z / (0.2 * b), s ^ q ^ 5);
        let (dx, dz) = (dx + w(0), dz + w(2));
        let u = dx * self.hin.0 + dz * self.hin.1;
        let v = dz * self.hin.0 - dx * self.hin.1 + 0.16 * self.l * grad(u / (0.8 * self.l), 0.5, s ^ 4) * (1.0 - b / self.l);
        sqrt_fast(u * u / (self.l * self.l) + v * v / (b * b))
    }
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub art: Grundplan,
    pub neben: Vec<Form>,
    pub salz: u32,
    /// the ground between the mountains: its height in the middle, how it leans (m per km along x, along z), its waves (m)
    pub grund: [f32; 4],
    /// the landscapes that fill the land between its mountains
    pub raeume: Vec<Raum>,
    pub steine: Vec<Baustein>,
    pub fluesse: Vec<Wunsch>,
    pub meer: Option<Meer>,
    /// young volcanoes: [x, z, radius, height, kind 0 .. 1]
    pub kegel: Vec<[f32; 5]>,
    /// craters with water: [x, z, radius, depth]
    pub maare: Vec<[f32; 4]>,
    pub mulden: Vec<Mulde>,
    /// the airfields' plains: [even up to here, so broad it turns into the land, the way it is long (x, z), so much longer]
    pub ebenen: [[f32; 5]; 2],
    /// how many lakes behind dams it may have, how many chains of ponds
    pub stauseen: usize,
    pub teiche: usize,
    /// the basin on the line between the two sides where its great city lies, the main river in it
    pub mitte: P,
    /// the lesser bases: west north, west south, east north, east south
    pub stuetzen: [P; 4],
}

/// so far round a lesser base's middle its ground is level (m); so far the land takes to it
pub const STUETZE: [f32; 2] = [880.0, 1500.0];

/// 0 .. 1 .. 0 round zero
pub fn glocke(t: f32) -> f32 {
    let q = 1.0 - (t * t).min(1.0);
    q * q
}

impl Plan {
    /// how much a place belongs to an airfield's plain (1: all, 0: not)
    pub fn eben(&self, x: f32, z: f32) -> f32 {
        let mut w = 0.0f32;
        for (e, ox) in self.ebenen.iter().zip([0.0, OST]) {
            let (dx, dz) = (x - ox, z);
            if dx.abs() > 30_000.0 {
                continue;
            }
            let (u, v) = ((dx * e[2] + dz * e[3]) / e[4], dz * e[2] - dx * e[3]);
            let d = sqrt_fast(u * u + v * v) + 1900.0 * grad(x / 6100.0, z / 6100.0, self.salz ^ 0x11) + 700.0 * grad(x / 2300.0, z / 2300.0, self.salz ^ 0x12);
            w = w.max(1.0 - smooth(e[0], e[0] + e[1], d));
        }
        w
    }

    /// how much the mountains keep off a place (1: all of them): the great city's basin, the bases, the green land behind the barracks
    pub fn ruhig(&self, x: f32, z: f32) -> f32 {
        let hinten = 1.0 - smooth(-4000.0, 600.0, crate::tiefe(x));
        let nah = |p: P, r: f32| (x - p.0).abs() < r && (z - p.1).abs() < r;
        if !nah(self.mitte, 11_000.0) && !self.stuetzen.iter().any(|&p| nah(p, 6000.0)) {
            return hinten;
        }
        let w = 1700.0 * grad(x / 4700.0, z / 4700.0, self.salz ^ 0x21) + 600.0 * grad(x / 1700.0, z / 1700.0, self.salz ^ 0x22);
        let weg = |p: P| sqrt_fast((x - p.0) * (x - p.0) + (z - p.1) * (z - p.1));
        let mut r = hinten.max(1.0 - smooth(3000.0, 7800.0, weg(self.mitte) + w));
        for &p in &self.stuetzen {
            r = r.max(1.0 - smooth(1500.0, 4200.0, weg(p) + 0.45 * w));
        }
        r
    }

    /// how much a place belongs to each of the landscapes between the mountains (their sum is 1): (its number, how much)
    fn anteile(&self, x: f32, z: f32) -> [(usize, f32); 3] {
        let s = self.salz;
        let (wx, wz) = (x + 5200.0 * grad(x / 14_000.0, z / 14_000.0, s ^ 0x25) + 1900.0 * grad(x / 4700.0, z / 4700.0, s ^ 0x26) + 500.0 * grad(x / 1500.0, z / 1500.0, s ^ 0x29), z + 5200.0 * grad(x / 14_000.0, z / 14_000.0, s ^ 0x27) + 1900.0 * grad(x / 4700.0, z / 4700.0, s ^ 0x28) + 500.0 * grad(x / 1500.0, z / 1500.0, s ^ 0x2A));
        let mut nah = [(0usize, f32::MAX); 3];
        for (n, r) in self.raeume.iter().enumerate() {
            let d = sqrt_fast((wx - r.x) * (wx - r.x) + (wz - r.z) * (wz - r.z)) / r.weit;
            let mut neu = (n, d);
            for v in &mut nah {
                if neu.1 < v.1 {
                    core::mem::swap(v, &mut neu);
                }
            }
        }
        let erster = nah[0].1;
        let mut summe = 0.0;
        for v in &mut nah {
            v.1 = if v.1 < f32::MAX { 1.0 - smooth(0.0, 3600.0, v.1 - erster) } else { 0.0 };
            summe += v.1;
        }
        nah.map(|v| (v.0, v.1 / summe.max(0.01)))
    }

    /// the landscapes a place lies in or near the border of: which, how much it is each one's (their sum is 1)
    pub fn raeume_an(&self, x: f32, z: f32) -> impl Iterator<Item = (Raumart, f32)> + '_ {
        self.anteile(x, z).into_iter().filter(|a| a.1 > 0.0).filter_map(|(n, w)| self.raeume.get(n).map(|r| (r.art, w)))
    }

    /// the landscape between the mountains a place lies in
    pub fn raum(&self, x: f32, z: f32) -> Option<&Raum> {
        self.raeume.get(self.anteile(x, z)[0].0)
    }

    /// which of its mountains or other singular lands a place belongs to (its number in `steine`): the one that counts most there
    pub fn naturraum(&self, x: f32, z: f32) -> Option<usize> {
        let mut best = (0.30f32, None);
        for (n, b) in self.steine.iter().enumerate() {
            let w = b.anteil(x, z);
            if w > best.0 {
                best = (w, Some(n));
            }
        }
        best.1
    }

    /// how far the sea's shore is (> 0: land)
    pub fn kueste(&self, x: f32, z: f32) -> f32 {
        let Some(m) = self.meer else { return f32::MAX };
        let s = m.salz;
        m.z - m.seite * z + 5200.0 * grad(x / 21_000.0, 1.5, s) + m.buchten * (2600.0 * fbm(x / 7500.0, z / 7500.0, s ^ 1, 3) + 420.0 * grad(x / 1300.0, z / 1300.0, s ^ 2))
    }

    pub fn stelle(&self, x: f32, z: f32) -> Stelle {
        let s = self.salz;
        let eben = self.eben(x, z);
        let g = &self.grund;
        let welle = fbm(x / 17_000.0, z / 17_000.0, s ^ 0x14, 3);
        let mut o = Stelle {
            h: g[0] + (g[1] * (x - 44_000.0) + g[2] * z) * 0.001 + g[3] * welle,
            hebt: 6.0 + g[3] * (0.55 + 0.6 * fbm(x / 6200.0, z / 6200.0, s ^ 0x15, 3)).max(0.1),
            weich: -0.6,
            steil: 0.09,
            kuppig: 0.0,
            duene: 0.0,
            eis: 0.0,
            karst: 0.0,
            sand: 0.0,
            loess: 0.0,
            moor: 0.0,
            berg: 0.0,
            nieder: 0.0,
            gestein: Gestein::Schwemmland,
        };
        let ruhig = self.ruhig(x, z);
        // ---- the landscapes: each its own hills, soil, wetness; they pass into each other over some kilometres
        for (n, w) in self.anteile(x, z) {
            if w > 0.0 && let Some(r) = self.raeume.get(n) {
                r.wirken(x, z, w * (1.0 - 0.8 * ruhig), &mut o);
            }
        }
        let frei = (1.0 - eben) * (1.0 - 0.95 * ruhig);
        for b in &self.steine {
            b.wirken(x, z, frei, &mut o);
        }
        if ruhig > 0.0 {
            // (level enough for a city, a runway)
            let k = 1.0 - ruhig;
            o.steil = misch(0.07, o.steil, k);
            o.hebt *= misch(0.35, 1.0, k);
            for v in [&mut o.kuppig, &mut o.duene, &mut o.moor, &mut o.karst, &mut o.berg] {
                *v *= k;
            }
            o.nieder *= 0.5 + 0.5 * k;
        }
        if let Some(m) = self.meer {
            // (the land comes down to the sea; the marsh is as high as the tide once was)
            let d = self.kueste(x, z);
            let marsch = 5200.0 + 2600.0 * grad(x / 9000.0, z / 9000.0, m.salz ^ 5);
            let k = 1.0 - smooth(marsch * 0.55, marsch * 1.25, d);
            if k > 0.0 {
                let flach = m.y + 1.2 + 0.5 * grad(x / 700.0, z / 700.0, m.salz ^ 6);
                // (the spit: a line of dunes along the smooth shore, inlets in it)
                let aussen = m.z - m.seite * z + 5200.0 * grad(x / 21_000.0, 1.5, m.salz) + m.haff;
                let nehrung = if m.haff > 0.0 {
                    let breit = 420.0 + 260.0 * grad(x / 5200.0, 2.5, m.salz ^ 7);
                    let tor = smooth(-0.40, -0.30, grad(x / 12_000.0, 6.5, m.salz ^ 8));
                    (1.0 - smooth(0.55 * breit, breit, (aussen + 160.0 * grad(x / 1900.0, z / 1900.0, m.salz ^ 9)).abs())) * tor
                } else {
                    0.0
                };
                let grund = if d > 0.0 { flach } else { m.y - 0.5 - 7.0 * smooth(0.0, 5200.0, -d) - 1.6 * smooth(0.0, 300.0, -d) };
                o.h = misch(o.h, grund, k);
                o.hebt *= 1.0 - k;
                o.steil = misch(o.steil, 0.02, k);
                for v in [&mut o.kuppig, &mut o.berg, &mut o.sand, &mut o.duene, &mut o.moor, &mut o.karst, &mut o.loess] {
                    *v *= 1.0 - k;
                }
                if k > 0.5 {
                    o.gestein = Gestein::Ton;
                }
                if nehrung > 0.0 && d < 0.0 {
                    o.h = misch(o.h, m.y + 3.6, nehrung);
                    o.duene = 6.0 * smooth(0.5, 1.0, nehrung);
                    (o.sand, o.gestein) = (nehrung, if nehrung > 0.5 { Gestein::Sand } else { o.gestein });
                }
            }
        }
        // ---- the airfields: even land that its river laid down; towards them the whole land sinks (or they lie in a pit)
        if o.h > EBEN_Y {
            o.h = EBEN_Y + (o.h - EBEN_Y) * misch(0.16, 1.0, smooth(4000.0, 21_000.0, crate::vom_platz(x, z)));
        }
        let k = 1.0 - eben;
        o.h = misch(EBEN_Y, o.h, k);
        o.steil = misch(0.05, o.steil, k);
        o.weich = misch(-5.0, o.weich, smooth(0.0, 0.6, k));
        for v in [&mut o.hebt, &mut o.karst, &mut o.eis, &mut o.berg] {
            *v *= k;
        }
        for v in [&mut o.kuppig, &mut o.duene, &mut o.moor] {
            *v *= smooth(0.0, 0.7, k);
        }
        o
    }

    /// the plan in a line
    pub fn beschreibung(&self) -> alloc::string::String {
        let mut t = alloc::string::String::from(self.art.name());
        for f in &self.neben {
            t.push_str(match f {
                Form::Massiv => " + Bergstock", Form::Kaemme => " + Kämme", Form::Stufe => " + Stufe", Form::Graben => " + Graben", Form::Schild => " + Vulkane", Form::Alpen => " + Hochgebirge",
                Form::Bogen => " + Endmoräne", Form::Kuppen => " + Seen", Form::Sander => " + Sander", Form::Tafel => " + Tafelberge", Form::Rumpf => " + Hochfläche", Form::Huegel => " + Hügel",
                Form::Ring => " + Ring", Form::Moor => " + Moor", Form::Duenen => " + Dünen", Form::Loess => " + Löss", Form::Senke => " + Senke", Form::Ruecken => " + Rücken",
            });
        }
        t
    }
}

/// a place gets harder (or softer), its slopes stand so steep
fn hart(o: &mut Stelle, w: f32, weich: f32, steil: f32) {
    let w = w.clamp(0.0, 1.0);
    o.weich = misch(o.weich, weich, w);
    o.steil = misch(o.steil, steil, w);
}

impl Raum {
    /// `w`: how much the place is its own.  What it adds, it adds by that share
    fn wirken(&self, x: f32, z: f32, w: f32, o: &mut Stelle) {
        let s = self.salz;
        let t = self.stark;
        let (u, v) = ((x - self.x) * self.hin.0 + (z - self.z) * self.hin.1, (z - self.z) * self.hin.0 - (x - self.x) * self.hin.1);
        let weich = |o: &mut Stelle, weich: f32, steil: f32| { o.weich += w * (weich + 0.6); o.steil += w * (steil - 0.09); };
        // (its rock: that of the greater share)
        let stein = |o: &mut Stelle, g: Gestein| if w > 0.5 { o.gestein = g; };
        match self.art {
            Raumart::Boerde => {
                o.h += w * 7.0 * fbm(x / 9500.0, z / 9500.0, s, 2);
                o.hebt += w * 5.0;
                weich(o, -0.3, 0.06);
                o.loess = o.loess.max(0.95 * w);
                stein(o, Gestein::Loess);
            }
            Raumart::Gaeu => {
                let form = ridged(u / 7600.0, v / 4600.0, s, 3);
                o.h += w * t * 62.0 * (0.25 + 0.36 * form);
                o.hebt += w * t * 62.0 * (0.20 + 0.42 * form);
                weich(o, -0.05, 0.15);
                o.loess = o.loess.max(w * (0.35 + 0.5 * smooth(-0.2, 0.3, fbm(x / 8000.0, z / 8000.0, s ^ 1, 2))));
                stein(o, if grad(x / 7000.0, z / 7000.0, s ^ 2) > 0.1 { Gestein::Ton } else { Gestein::Loess });
            }
            Raumart::Huegelland => {
                let reihe = 0.5 + 0.5 * cos(core::f32::consts::TAU * (v / 3300.0 + 0.8 * grad(u / 7000.0, v / 7000.0, s ^ 1)));
                let wild = ridged(x / 5000.0, z / 5000.0, s ^ 2, 3);
                let k = misch(wild, reihe, 0.35);
                o.h += w * t * 135.0 * (0.20 + 0.40 * k);
                o.hebt += w * t * 135.0 * (0.14 + 0.44 * k);
                weich(o, -0.25, 0.24);
                stein(o, if grad(x / 9000.0, z / 9000.0, s ^ 3) > 0.0 { Gestein::Ton } else { Gestein::Sandstein });
            }
            Raumart::Waldberge => {
                let k = ridged(u / 8200.0, v / 5600.0, s, 3);
                o.h += w * t * 230.0 * (0.24 + 0.36 * k);
                o.hebt += w * t * 230.0 * (0.12 + 0.50 * k);
                weich(o, -0.6, 0.34);
                o.berg = o.berg.max(0.28 * w);
                stein(o, if grad(x / 11_000.0, z / 11_000.0, s ^ 3) > 0.0 { Gestein::Sandstein } else { Gestein::Schiefer });
            }
            Raumart::Moraenen => {
                let k = ridged(x / 4300.0, z / 4300.0, s, 3);
                o.h += w * t * 34.0 * k;
                o.hebt += w * 7.0;
                weich(o, -0.8, 0.13);
                o.kuppig = o.kuppig.max(w * t * 5.5 * smooth(-0.4, 0.4, fbm(x / 6000.0, z / 6000.0, s ^ 1, 2)));
                stein(o, Gestein::Geschiebe);
            }
            Raumart::Heide => {
                o.h += w * 11.0 * fbm(x / 7000.0, z / 7000.0, s, 3);
                o.hebt += w * 4.0;
                weich(o, -0.7, 0.10);
                o.sand = o.sand.max(0.9 * w);
                o.duene = o.duene.max(w * t * 8.0 * smooth(-0.1, 0.45, grad(x / 5600.0, z / 5600.0, s ^ 1)));
                stein(o, Gestein::Sand);
            }
            Raumart::Niederung => {
                o.h -= w * 13.0;
                o.hebt *= 1.0 - 0.9 * w;
                weich(o, -0.7, 0.03);
                o.nieder = o.nieder.max(w);
                o.moor = o.moor.max(w * smooth(0.18, 0.42, fbm(x / 6500.0, z / 6500.0, s, 3)));
                stein(o, Gestein::Schwemmland);
            }
            Raumart::Platte => {
                o.h += w * t * 125.0 * (1.0 + 0.22 * fbm(x / 9000.0, z / 9000.0, s, 3));
                o.hebt += w * t * 26.0;
                weich(o, -1.0, 0.42);
                stein(o, if grad(x / 12_000.0, z / 12_000.0, s ^ 3) > -0.1 { Gestein::Kalk } else { Gestein::Ton });
            }
        }
    }
}

impl Baustein {
    /// a place in its own frame (m along it, across it), the frame bent as nature bends things
    pub fn innen(&self, x: f32, z: f32, krumm: f32) -> P {
        let s = self.salz;
        let m = self.b.min(self.l);
        let w = |q: u32| krumm * (0.34 * m * grad(x / (1.3 * m), z / (1.3 * m), s ^ q) + 0.13 * m * grad(x / (0.42 * m), z / (0.42 * m), s ^ q ^ 0x900));
        let (dx, dz) = (x - self.x + w(0x31), z - self.z + w(0x32));
        (dx * self.hin.0 + dz * self.hin.1, dz * self.hin.0 - dx * self.hin.1)
    }

    /// how far from its middle (1: its edge)
    fn rund(&self, x: f32, z: f32, krumm: f32) -> (f32, f32, f32) {
        let (u, v) = self.innen(x, z, krumm);
        // (spurs and bays: nothing that rose is an ellipse)
        let je = 0.75 * self.b.min(self.l) + 900.0;
        let q = sqrt_fast(u * u / (self.l * self.l) + v * v / (self.b * self.b));
        (u, v, (q + 0.34 * krumm.min(1.0) * fbm(x / je, z / je, self.salz ^ 0x3F, 4) * smooth(0.0, 0.6, q)).max(0.0))
    }

    /// The land before a mountain's foot.  `d`: how far from the foot a place lies (m, < 0: on the mountain), `fuss`: where along it (m, two numbers that go
    /// round the mountain as its foot does), `weit`: how far its last hills stand off -> (its spurs, 1 at the foot at most; its hills, 1 at most; how much a
    /// valley comes in there, 0 .. 1)
    fn vorland(&self, x: f32, z: f32, d: f32, fuss: P, weit: f32) -> (f32, f32, f32) {
        let s = self.salz;
        if d > 1.6 * weit {
            return (0.0, 0.0, 0.0);
        }
        // ---- spurs: every two or three kilometres one, bent as they go; this one is short, that one runs out for miles, saddles on its back
        let f = (fuss.0 + 1250.0 * grad(x / 3100.0, z / 3100.0, s ^ 0x61) + 260.0 * grad(x / 900.0, z / 900.0, s ^ 0x62), fuss.1 + 1250.0 * grad(x / 3100.0, z / 3100.0, s ^ 0x63) + 260.0 * grad(x / 900.0, z / 900.0, s ^ 0x64));
        let k = 1.0 - grad(f.0 / 3100.0, f.1 / 3100.0, s ^ 0x65).abs() - 0.35 * grad(f.0 / 1300.0, f.1 / 1300.0, s ^ 0x66).abs();
        let lang = weit * (0.42 + 0.62 * grad(fuss.0 / 5300.0, fuss.1 / 5300.0, s ^ 0x67)).clamp(0.12, 1.0);
        let t = (d / lang).max(0.0);
        let sattel = 0.72 + 0.55 * grad(x / 1250.0, z / 1250.0, s ^ 0x68);
        // (and long stretches have hardly any)
        let ab = 0.46 + 0.30 * grad(fuss.0 / 7300.0, fuss.1 / 7300.0, s ^ 0x6F);
        let sporn = smooth(ab, 0.95, k) * (1.0 - t).max(0.0) * (1.0 - 0.45 * t.min(1.0)) * misch(1.0, sattel.clamp(0.25, 1.15), smooth(0.0, 0.35, t));
        // ---- hills that stand by themselves: fewer, the farther out; round, long, one beside another
        const JE: f32 = 2300.0;
        let (i, j) = (floor_i(x / JE), floor_i(z / JE));
        let mut berg = 0.0f32;
        let da = smooth(-600.0, 500.0, d) * (1.0 - smooth(0.55 * weit, 1.25 * weit, d + 1500.0 * grad(x / 4100.0, z / 4100.0, s ^ 0x69)));
        if da > 0.0 {
            for (a, b) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (i + a, j + b))) {
                if rand01(a, b, s ^ 0x6A) > 0.62 {
                    continue;
                }
                let w = |q: u32| rand01(a, b, s ^ 0x6A ^ (q << 8));
                let m = ((a as f32 + 0.15 + 0.7 * w(1)) * JE, (b as f32 + 0.15 + 0.7 * w(2)) * JE);
                let (si, c) = crate::noise::sin_cos(core::f32::consts::PI * w(3));
                let (dx, dz) = (x - m.0 + 190.0 * grad(x / 720.0, z / 720.0, s ^ 0x6B), z - m.1 + 190.0 * grad(x / 720.0, z / 720.0, s ^ 0x6C));
                let (r, streck) = (420.0 + 560.0 * w(4) * w(4), 1.0 + 0.9 * w(5));
                let (u, v) = ((dx * c + dz * si) / (r * streck), (dz * c - dx * si) / r);
                let q = sqrt_fast(u * u + v * v) + 0.26 * grad(x / 430.0, z / 430.0, s ^ 0x6D);
                berg = berg.max((0.35 + 0.65 * w(6)) * (1.0 - smooth(0.05, 1.0, q)));
            }
        }
        (sporn, berg * da, smooth(0.62, 0.30, k) * (1.0 - smooth(0.2 * weit, 0.8 * weit, d)))
    }

    /// what the land before its foot adds to a place (`hoch`: how high the mountain is, `frei`: how much of it may be there)
    #[allow(clippy::too_many_arguments)]
    fn vorhuegel(&self, x: f32, z: f32, d: f32, fuss: P, weit: f32, hoch: f32, frei: f32, o: &mut Stelle) {
        let (sporn, berg, tal) = self.vorland(x, z, d, fuss, weit);
        // (a swell of the whole land up to the mountain, broken by the valleys that come out of it)
        let saum = (1.0 - smooth(0.0, 0.85 * weit, d + 900.0 * grad(x / 3300.0, z / 3300.0, self.salz ^ 0x6E))) * (1.0 - 0.75 * tal);
        let (hs, hb) = ((0.36 * hoch).clamp(40.0, 250.0), (0.28 * hoch).clamp(42.0, 190.0));
        let v = frei * (hs * sporn).max(hb * berg);
        o.h += 0.45 * v + frei * (0.035 * hoch).min(26.0) * saum;
        o.hebt += 0.62 * v + frei * (0.03 * hoch).min(16.0) * saum;
        let w = frei * smooth(0.06, 0.45, sporn.max(berg));
        hart(o, w, -0.75, 0.31);
        if w > 0.4 && matches!(o.gestein, Gestein::Schwemmland | Gestein::Loess) {
            o.gestein = if self.gestein == Gestein::Granit { Gestein::Schiefer } else { self.gestein };
        }
        o.loess *= 1.0 - 0.8 * w;
        for v in [&mut o.sand, &mut o.moor, &mut o.kuppig, &mut o.duene] {
            *v *= 1.0 - w;
        }
        // (the valley's floor: meadows, no field)
        if tal > 0.0 && d > -400.0 {
            o.nieder = o.nieder.max(0.55 * tal * frei * (1.0 - w));
        }
    }

    /// how far a spur pushes a mountain's foot out, a valley lets it back (in kilometres or so, about -0.6 .. 1): for the forms that have a foot
    fn fusslinie(&self, x: f32, z: f32, fuss: P) -> f32 {
        let (sporn, _, tal) = self.vorland(x, z, 0.0, fuss, 5000.0);
        sporn - 0.6 * tal
    }

    /// how much a place is this one's (0 .. 1): roughly, for whoever counts or names the landscapes
    pub fn anteil(&self, x: f32, z: f32) -> f32 {
        let (dx, dz) = (x - self.x, z - self.z);
        let (u, v) = (dx * self.hin.0 + dz * self.hin.1, dz * self.hin.0 - dx * self.hin.1);
        match self.art {
            Form::Stufe => (1.0 - smooth(0.75 * self.l, 1.1 * self.l, u.abs())) * smooth(-1800.0, 600.0, v) * (1.0 - smooth(0.3, 0.8, v / self.p[0])),
            Form::Graben => 1.0 - smooth(0.4, 0.8, (v.abs() - self.b) / self.p[1]),
            Form::Alpen => smooth(-0.8 * self.p[0], 0.0, v) * (1.0 - smooth(0.8 * self.l, 1.15 * self.l, u.abs())),
            Form::Bogen => {
                let d = sqrt_fast(dx * dx + dz * dz);
                let c = u / d.max(1.0);
                1.2 * (1.0 - smooth(self.l + 2.0 * self.b, self.l + 5.0 * self.b, d)) * smooth(self.p[1] - 0.3, self.p[1] + 0.2, c + 0.9 * (1.0 - smooth(0.0, 0.5 * self.l, d)))
            }
            Form::Kaemme | Form::Sander | Form::Ruecken => (1.0 - smooth(0.85, 1.15, (u / self.l).abs())) * (1.0 - smooth(0.85, 1.25, (v / self.b).abs())),
            _ => 1.0 - smooth(0.8, 1.25, sqrt_fast(u * u / (self.l * self.l) + v * v / (self.b * self.b))),
        }
    }

    /// has it no bounds of its own (a scarp, a mountain front, a rift)
    pub fn weit(&self) -> bool {
        matches!(self.art, Form::Stufe | Form::Graben | Form::Alpen | Form::Bogen | Form::Sander | Form::Loess)
    }

    fn wirken(&self, x: f32, z: f32, frei: f32, o: &mut Stelle) {
        if frei <= 0.0 {
            return;
        }
        let s = self.salz;
        let r = 2.4 * self.l.max(self.b) + 6000.0;
        if (x - self.x).abs() > r || (z - self.z).abs() > r {
            return;
        }
        match self.art {
            Form::Massiv => {
                // (p0: steeper on one side; p1: how flat its top is; p2: how much it is ridges)
                let (u, v, q) = self.rund(x, z, 1.0);
                let q = q * (1.0 + self.p[0] * v / self.b / q.max(0.2));
                // (its foot: where it lies round it)
                let m = self.b.min(self.l);
                let fuss = (u / q.max(0.05), v / q.max(0.05));
                let q = q - if q > 0.4 && q < 1.7 { 1500.0 / m.max(3500.0) * self.fusslinie(x, z, fuss) * smooth(0.45, 0.95, q) * (1.0 - smooth(1.15, 1.6, q)) } else { 0.0 };
                self.vorhuegel(x, z, (q - 1.02) * m, fuss, (900.0 + 7.5 * self.hoch).clamp(1800.0, 6200.0), self.hoch, frei * smooth(0.72, 1.0, q), o);
                let w = (1.0 - smooth(0.35 + 0.35 * self.p[1], 1.08, q)) * frei;
                let vor = (1.0 - smooth(0.75, 2.05, q)) * frei;
                if vor <= 0.0 {
                    return;
                }
                let kamm = ridged(x / 6800.0, z / 6800.0, s ^ 1, 3);
                let klein = ridged(x / 3100.0, z / 3100.0, s ^ 2, 2);
                o.h += self.hoch * (0.09 * vor + 0.42 * w);
                o.hebt += self.hoch * (0.09 * vor * klein + w * misch(0.42, 0.10 + 0.62 * kamm, self.p[2]));
                hart(o, w, -0.5, 0.18 + 0.40 * (self.hoch / 900.0).min(1.0));
                hart(o, 0.6 * vor * (1.0 - w), -0.3, 0.24);
                o.berg = o.berg.max(smooth(0.25, 0.7, w) * smooth(150.0, 420.0, self.hoch));
                if w > 0.3 {
                    o.gestein = self.gestein;
                } else if vor > 0.3 && o.gestein == Gestein::Schwemmland {
                    o.gestein = Gestein::Schiefer;
                }
                o.loess *= 1.0 - w;
                for v in [&mut o.sand, &mut o.moor, &mut o.kuppig, &mut o.duene] {
                    *v *= 1.0 - vor;
                }
            }
            Form::Kaemme => {
                let (u, v) = self.innen(x, z, 0.6);
                let (a, b) = ((u / self.l).abs() + 0.30 * fbm(x / 3900.0, z / 3900.0, s ^ 5, 3), (v / self.b).abs() + 0.32 * fbm(x / 5200.0, z / 5200.0, s ^ 6, 3));
                let w = (1.0 - smooth(0.62, 1.12, a)) * (1.0 - smooth(0.70, 1.15, b)) * frei;
                let vor = (1.0 - smooth(0.8, 1.6, a)) * (1.0 - smooth(0.85, 1.7, b)) * frei;
                let (da, db) = ((a - 0.98) * self.l, (b - 1.0) * self.b);
                let d = if da > 0.0 && db > 0.0 { sqrt_fast(da * da + db * db) } else { da.max(db) };
                self.vorhuegel(x, z, d, (u.clamp(-self.l, self.l), v.clamp(-self.b, self.b)), (900.0 + 9.0 * self.hoch).clamp(1800.0, 5200.0), self.hoch, frei * smooth(-900.0, 100.0, d), o);
                if vor <= 0.0 {
                    return;
                }
                // (p0: from ridge to ridge; the bands bend along their way, one ends, another begins)
                // (nor are they evenly spaced: two close together here, a broad valley there)
                let t = v / self.p[0] + 0.85 * grad(v / (2.7 * self.p[0]), 3.5, s ^ 8) + 0.95 * grad(u / 13_000.0, v / 17_000.0, s ^ 1) + 0.26 * grad(u / 5200.0, v / 5200.0, s ^ 2);
                let band = floor_i(t + 0.5);
                let c = 1.0 - 2.0 * (t - band as f32).abs();
                let da = smooth(-0.30, 0.16, grad(u / 7600.0, band as f32 * 3.7 + 0.5, s ^ 3) + 0.24) * if rand01(band, 9, s) < 0.24 { 0.30 } else { 0.66 + 0.34 * rand01(band, 7, s) };
                let fest = smooth(0.42, 0.78, c) * da;
                let hoch = self.hoch * (0.70 + 0.5 * rand01(band, 5, s) * da);
                o.h += 0.10 * self.hoch * vor + w * hoch * (0.34 + 0.30 * fest);
                o.hebt += w * hoch * (0.10 + 0.24 * fest);
                hart(o, w, misch(0.35, -2.5, fest), misch(0.17, 0.52, fest));
                o.berg = o.berg.max(w * smooth(0.1, 0.5, fest) * smooth(120.0, 380.0, self.hoch));
                if w > 0.3 {
                    o.gestein = if fest > 0.3 { self.gestein } else { Gestein::Ton };
                }
                o.sand *= 1.0 - w;
                for v in [&mut o.moor, &mut o.kuppig, &mut o.duene] {
                    *v *= 1.0 - vor;
                }
                o.loess = o.loess.max(0.7 * w * (1.0 - fest));
            }
            Form::Stufe => {
                // (hin: along the scarp; v > 0: behind it.  p0: how far to its end behind, p1: how ragged, p2: 1 limestone that swallows water)
                let (dx, dz) = (x - self.x, z - self.z);
                let (u, v) = (dx * self.hin.0 + dz * self.hin.1, dz * self.hin.0 - dx * self.hin.1);
                let lang = 1.0 - smooth(0.75 * self.l, 1.1 * self.l, u.abs());
                if lang <= 0.0 {
                    return;
                }
                let e = v + self.p[1] * (3600.0 * grad(u / 13_000.0, 0.5, s) + 2700.0 * grad(x / 6100.0, z / 6100.0, s ^ 1) + 1500.0 * grad(x / 2700.0, z / 2700.0, s ^ 2) + 420.0 * grad(x / 900.0, z / 900.0, s ^ 3));
                let hinten = 1.0 - smooth(0.25, 1.0, v / self.p[0]);
                let auf = smooth(-260.0, 330.0, e) * lang * frei;
                let vorn = (1.0 - smooth(0.0, 5200.0, -e)) * (1.0 - auf) * lang * frei;
                o.h += self.hoch * (auf * hinten + 0.16 * vorn);
                o.hebt += self.hoch * 0.05 * vorn;
                let platte = auf * smooth(0.0, 0.3, hinten);
                hart(o, platte, -2.6, 0.62);
                hart(o, 0.7 * vorn, 0.2, 0.22);
                o.karst = o.karst.max(platte * self.p[2]);
                o.berg = o.berg.max(0.75 * (1.0 - smooth(700.0, 2600.0, (e - 300.0).abs())) * lang * frei * smooth(90.0, 200.0, self.hoch));
                if platte > 0.4 {
                    o.gestein = self.gestein;
                } else if vorn > 0.3 {
                    o.gestein = Gestein::Ton;
                }
                for v in [&mut o.sand, &mut o.kuppig, &mut o.duene, &mut o.moor] {
                    *v *= 1.0 - platte.max(0.6 * vorn);
                }
            }
            Form::Graben => {
                // (hin: along it.  b: half its floor; hoch and p0: its left and right shoulder, p1: how far they fall away, p2: the floor's height, p3: m per km along)
                let (dx, dz) = (x - self.x, z - self.z);
                // (nothing of it is square to its line: neither its gates nor the ends of its ranges)
                let u = dx * self.hin.0 + dz * self.hin.1 + 1500.0 * grad(x / 6100.0, z / 6100.0, s ^ 0x41) + 520.0 * grad(x / 2100.0, z / 2100.0, s ^ 0x42);
                let v = dz * self.hin.0 - dx * self.hin.1 + 2600.0 * grad(u / 24_000.0, 0.5, s) + 1100.0 * grad(u / 9500.0, 1.5, s ^ 0x43);
                let recht = v > 0.0;
                let seite = |a: f32, b: f32| if recht { a } else { b };
                // (its faults come in pieces, one beside the other; bays and spurs between them; broad here, narrow there)
                let st = u / 8200.0 + seite(31.4, 0.0);
                let sprung = 2300.0 * (rand01(floor_i(st), 3, s) - 0.5) * smooth(0.0, 0.2, st - floor_i(st) as f32) * (1.0 - smooth(0.8, 1.0, st - floor_i(st) as f32)) + 1300.0 * grad(u / 14_000.0, seite(3.5, 8.5), s ^ 0x44)
                    + 1000.0 * grad(x / 3900.0, z / 3900.0, s ^ 1) + 480.0 * grad(x / 1500.0, z / 1500.0, s ^ 2) + 170.0 * grad(x / 600.0, z / 600.0, s ^ 0x45);
                let d = v.abs() - self.b - sprung;
                let fuss = (u, seite(self.b, -self.b));
                let d = d + if d.abs() < 4000.0 { 1500.0 * self.fusslinie(x, z, fuss) * (1.0 - smooth(1200.0, 4000.0, d.abs())) } else { 0.0 };
                // (its shoulders are ranges of their own: gates between them, one end lower than the other)
                let un = 0.16 + 1.0 * smooth(-0.34, 0.30, grad(u / 13_500.0, seite(12.5, 22.5), s ^ 5) + 0.35 * grad(u / 5200.0, seite(14.5, 24.5), s ^ 6));
                // (and at least one broad gate in every 30 km of each of them: none is a wall across the whole land)
                let zelle = u / 30_000.0 + rand01(if recht { 5 } else { 6 }, 11, s);
                let tor = (zelle - floor_i(zelle) as f32 - (0.28 + 0.44 * rand01(floor_i(zelle), if recht { 13 } else { 14 }, s))).abs() * 30_000.0;
                let un = un * (0.10 + 0.90 * smooth(1200.0, 7600.0, tor + 2400.0 * grad(x / 5200.0, z / 5200.0, s ^ 9) + 1000.0 * grad(x / 1900.0, z / 1900.0, s ^ 0x46)));
                let hoch = un * if recht { self.p[0] } else { self.hoch };
                let auf = smooth(-500.0, 2100.0, d);
                let weg = 1.0 - smooth(0.06, 1.0, d / (self.p[1] * (0.86 + 0.55 * grad(u / 8800.0, seite(17.5, 27.5), s ^ 0x47)) + 900.0 * grad(x / 3300.0, z / 3300.0, s ^ 0x48)));
                let w = auf * weg * frei;
                let kamm = ridged(x / 6000.0, z / 6000.0, s ^ 3, 3);
                let boden = (1.0 - auf) * frei;
                o.h = misch(o.h, self.p[2] + 3.0 * grad(x / 5200.0, z / 5200.0, s ^ 4) + 0.001 * u * self.p[3], boden);
                o.hebt *= 1.0 - boden;
                o.h += hoch * 0.52 * w;
                o.hebt += hoch * w * (0.12 + 0.52 * kamm);
                hart(o, w, -0.7, 0.20 + 0.36 * w);
                hart(o, boden, -0.8, 0.04);
                o.berg = o.berg.max(smooth(0.25, 0.6, w) * smooth(150.0, 420.0, hoch));
                if w > 0.3 {
                    o.gestein = if recht { self.gestein } else { Gestein::Sandstein };
                } else if auf < 0.3 {
                    o.gestein = Gestein::Schwemmland;
                }
                o.loess = o.loess.max(0.9 * glocke((d - 400.0) / 2600.0) * frei);
                for v in [&mut o.sand, &mut o.kuppig] {
                    *v *= 1.0 - w;
                }
                // (hills before its edge, on its floor)
                if d < 600.0 {
                    let hoch = if recht { self.p[0] } else { self.hoch };
                    self.vorhuegel(x, z, -d, fuss, 3900.0, 0.75 * hoch * (0.30 + 0.70 * un), frei * smooth(-600.0, 200.0, -d), o);
                }
            }
            Form::Schild => {
                let (_, _, q) = self.rund(x, z, 0.7);
                let w = (1.0 - smooth(0.0, 1.25, q)) * frei;
                if w <= 0.0 {
                    return;
                }
                let t = (1.0 - q / 1.25).max(0.0) * frei;
                o.h += self.hoch * (0.55 * t + 0.30 * t * t);
                o.hebt += self.hoch * 0.10 * w;
                hart(o, 1.4 * w, -1.5, 0.34);
                o.berg = o.berg.max(smooth(0.3, 0.7, t) * smooth(200.0, 450.0, self.hoch));
                if w > 0.25 {
                    o.gestein = Gestein::Basalt;
                }
                for v in [&mut o.sand, &mut o.kuppig, &mut o.duene, &mut o.moor] {
                    *v *= 1.0 - w;
                }
            }
            Form::Alpen => {
                // (hin: along its front; v > 0: into the mountains.  p0: how broad the foothills are)
                let (dx, dz) = (x - self.x, z - self.z);
                let (u, v) = (dx * self.hin.0 + dz * self.hin.1, dz * self.hin.0 - dx * self.hin.1);
                let v = v + 3400.0 * grad(u / 17_000.0, 0.5, s) + 1800.0 * grad(x / 6200.0, z / 6200.0, s ^ 1) + 500.0 * grad(x / 1900.0, z / 1900.0, s ^ 2);
                // (the range ends in the west and in the east; it stands back here and there)
                let v = v - 26_000.0 * smooth(0.55 * self.l, 1.15 * self.l, u.abs() + 2600.0 * grad(u / 6000.0, 1.5, s ^ 7));
                let w = smooth(-600.0, 9500.0, v) * frei;
                let wand = smooth(-900.0, 2600.0, v) * frei;
                let vor = smooth(-self.p[0], 0.0, v) * frei;
                if vor <= 0.0 {
                    return;
                }
                let kamm = ridged(x / 9000.0, z / 9000.0, s ^ 3, 3);
                let klein = ridged(x / 3300.0, z / 3300.0, s ^ 4, 3);
                // (long valleys in softer rock run along behind the front)
                let laengs = glocke((v - 7600.0 - 2600.0 * grad(u / 21_000.0, 3.5, s ^ 5)) / 1700.0) * smooth(-0.35, 0.05, grad(u / 16_000.0, 7.5, s ^ 6));
                o.h += self.hoch * (0.05 * vor + 0.10 * wand + 0.16 * w - 0.10 * laengs * wand);
                o.hebt += self.hoch * (0.075 * vor * klein + 0.10 * wand + w * (0.10 + 0.55 * kamm) * (1.0 - 0.75 * laengs));
                hart(o, 0.7 * vor * (1.0 - wand), -0.2, 0.26);
                hart(o, wand, -0.75 + 1.1 * laengs, 0.42 + 0.42 * w);
                o.eis = o.eis.max(wand);
                o.berg = o.berg.max(wand);
                if wand > 0.4 {
                    o.gestein = if kamm > 0.62 || v < 5000.0 { Gestein::Kalk } else { Gestein::Granit };
                } else if vor > 0.4 {
                    o.gestein = Gestein::Sandstein;
                }
                for v in [&mut o.sand, &mut o.kuppig, &mut o.moor] {
                    *v *= 1.0 - wand;
                }
            }
            Form::Bogen => {
                // (moraines of a glacier's edge: rings round a middle.  l: the radius, b: how broad, p0: how many, p1: it reaches so far round (a cosine), p2: hummocks within)
                let (dx, dz) = (x - self.x, z - self.z);
                let d = sqrt_fast(dx * dx + dz * dz);
                let c = (dx * self.hin.0 + dz * self.hin.1) / d.max(1.0);
                let rand = c + 0.30 * fbm(x / 9000.0, z / 9000.0, s ^ 9, 3) + 0.05 * grad(x / 1700.0, z / 1700.0, s ^ 10);
                let da = smooth(self.p[1] - 0.16, self.p[1] + 0.20, rand) * frei;
                if da <= 0.0 {
                    return;
                }
                let lappen = 0.12 * self.l * grad(dx / (0.55 * self.l), dz / (0.55 * self.l), s) + 0.05 * self.l * grad(dx / (0.2 * self.l), dz / (0.2 * self.l), s ^ 1);
                let mut ring = 0.0f32;
                for k in 0..self.p[0] as i32 {
                    let r = self.l + lappen - k as f32 * 2.7 * self.b * (0.8 + 0.4 * rand01(k, 1, s));
                    let t = (d - r) / (self.b * (0.7 + 0.6 * rand01(k, 2, s)));
                    let un = 0.5 + 0.9 * smooth(-0.35, 0.45, fbm(x / 2600.0 + k as f32 * 7.7, z / 2600.0, s ^ 2, 2));
                    ring = ring.max((1.0 - 0.28 * k as f32) * exp(-t * t * if t > 0.0 { 1.0 } else { 0.55 }) * un);
                }
                let innen = 1.0 - smooth(self.l - 1.5 * self.b, self.l + 0.3 * self.b, d - lappen);
                let aussen = smooth(0.0, 1.2 * self.b, d - lappen - self.l);
                o.h += self.hoch * ring * da;
                o.kuppig = o.kuppig.max(da * (0.24 * self.hoch * ring.min(1.0) + self.p[2] * innen));
                let sander = da * aussen * (1.0 - smooth(self.b * 2.0, self.b * 9.0, (d - lappen - self.l) * (1.0 + 0.5 * grad(x / 6100.0, z / 6100.0, s ^ 11))));
                o.h += 0.22 * self.hoch * sander;
                o.sand = o.sand.max(sander);
                hart(o, da * ring.min(1.0), -0.9, 0.24);
                if da > 0.5 {
                    o.gestein = if sander > 0.35 && ring < 0.3 { Gestein::Sand } else if innen > 0.5 || ring > 0.2 { Gestein::Geschiebe } else { o.gestein };
                }
            }
            Form::Kuppen => {
                let (_, _, q) = self.rund(x, z, 1.0);
                let q = q + 0.30 * fbm(x / 4600.0, z / 4600.0, s ^ 12, 3);
                let w = (1.0 - smooth(0.7, 1.1, q)) * frei;
                if w <= 0.0 {
                    return;
                }
                o.kuppig = o.kuppig.max(self.hoch * w * (0.45 + 0.9 * smooth(-0.35, 0.45, fbm(x / 7200.0, z / 7200.0, s ^ 1, 2))));
                hart(o, w, -1.0, 0.16);
                if w > 0.4 && o.gestein != Gestein::Torf {
                    o.gestein = Gestein::Geschiebe;
                }
            }
            Form::Sander => {
                // (hin: the way it falls)
                let (u, v) = self.innen(x, z, 0.6);
                let w = (1.0 - smooth(0.75, 1.1, (u / self.l).abs())) * (1.0 - smooth(0.75, 1.1, (v / self.b).abs())) * frei;
                if w > 0.0 {
                    o.h += self.hoch * w * (0.5 - 0.5 * u / self.l);
                    o.sand = o.sand.max(w);
                    o.kuppig *= 1.0 - 0.9 * w;
                    if w > 0.4 {
                        o.gestein = Gestein::Sand;
                    }
                }
            }
            Form::Tafel => {
                // (p0: from joint to joint, p1: how much of the table is left)
                let (u, v, q) = self.rund(x, z, 1.0);
                let vor = (1.0 - smooth(0.75, 1.55, q)) * frei;
                if vor <= 0.0 {
                    return;
                }
                let rand = 1.0 - q + 0.55 * fbm(x / 4600.0, z / 4600.0, s ^ 1, 3) + 0.16 * grad(x / 1200.0, z / 1200.0, s ^ 2);
                let grenze = 0.42 - 0.40 * self.p[1];
                let auf = smooth(grenze - 0.035, grenze + 0.035, rand) * frei;
                // (an older, higher storey on it)
                let zwei = smooth(grenze + 0.40, grenze + 0.46, rand + 0.35 * grad(x / 2300.0, z / 2300.0, s ^ 3)) * frei;
                // (its joints: two ways, nearly square to each other)
                let (a, b) = (u + 260.0 * grad(x / 3100.0, z / 3100.0, s ^ 4), v + 260.0 * grad(x / 3100.0, z / 3100.0, s ^ 5));
                let fuge = |t: f32, je: f32, q: i32| {
                    let n = floor_i(t / je);
                    let stark = rand01(n, q + 9, s);
                    if stark < 0.35 {
                        return 0.0;
                    }
                    1.0 - smooth(40.0, 110.0 + 90.0 * stark, (t / je - n as f32 - 0.25 - 0.5 * rand01(n, q, s)).abs() * je)
                };
                let f = fuge(a, self.p[0], 1).max(fuge(b, 1.35 * self.p[0], 2));
                o.h += self.hoch * (0.10 * vor + 0.52 * auf + 0.38 * zwei) - 0.35 * self.hoch * f * auf * (1.0 - 0.6 * smooth(grenze + 0.2, grenze + 0.6, rand));
                hart(o, vor, -0.3, 0.26);
                hart(o, auf, misch(-3.2, -0.6, f), 2.6);
                o.berg = o.berg.max(auf * smooth(60.0, 160.0, self.hoch));
                if vor > 0.3 {
                    o.gestein = Gestein::Sandstein;
                }
                o.sand = o.sand.max(0.6 * vor * (1.0 - auf));
                for v in [&mut o.kuppig, &mut o.moor, &mut o.duene] {
                    *v *= 1.0 - vor;
                }
            }
            Form::Rumpf => {
                // (p0: 1 limestone, p1: how hard)
                let (u, v, q) = self.rund(x, z, 1.0);
                let q = q + 0.16 * fbm(x / 9000.0, z / 9000.0, s ^ 1, 3);
                let (m, fuss) = (self.b.min(self.l), (u / q.max(0.05), v / q.max(0.05)));
                let q = q - if q > 0.4 && q < 1.7 { 1400.0 / m.max(3500.0) * self.fusslinie(x, z, fuss) * smooth(0.45, 0.95, q) * (1.0 - smooth(1.15, 1.6, q)) } else { 0.0 };
                self.vorhuegel(x, z, (q - 1.0) * m, fuss, (1000.0 + 10.0 * self.hoch).clamp(1800.0, 5200.0), self.hoch, frei * smooth(0.72, 1.0, q), o);
                let w = (1.0 - smooth(0.72, 1.08, q)) * frei;
                let vor = (1.0 - smooth(0.85, 1.6, q)) * frei;
                if vor <= 0.0 {
                    return;
                }
                // (hills before it)
                o.hebt += 0.16 * self.hoch * vor * (1.0 - w) * ridged(x / 4200.0, z / 4200.0, s ^ 4, 3);
                o.h += 0.10 * self.hoch * vor * (1.0 - w);
                hart(o, 0.6 * vor * (1.0 - w), -0.3, 0.24);
                if w <= 0.0 {
                    return;
                }
                let welle = fbm(x / 9500.0, z / 9500.0, s ^ 2, 3);
                o.h += self.hoch * w * (0.86 + 0.30 * welle);
                o.hebt += self.hoch * w * 0.10 * (1.0 + welle);
                hart(o, w, self.p[1], 0.50);
                o.karst = o.karst.max(self.p[0] * smooth(0.3, 0.8, w));
                o.berg = o.berg.max(0.8 * smooth(0.4, 0.9, w) * smooth(180.0, 420.0, self.hoch));
                if w > 0.35 {
                    o.gestein = self.gestein;
                }
                for v in [&mut o.sand, &mut o.kuppig, &mut o.moor, &mut o.duene] {
                    *v *= 1.0 - w;
                }
            }
            Form::Huegel => {
                // (p0: how far from valley to valley, p1: how much they run side by side)
                let (u, v, q) = self.rund(x, z, 1.0);
                let w = (1.0 - smooth(0.6, 1.15, q)) * frei;
                if w <= 0.0 {
                    return;
                }
                let t = v / self.p[0] + 0.5 * grad(u / 8000.0, v / 8000.0, s ^ 1);
                let reihe = 0.5 + 0.5 * cos(core::f32::consts::TAU * t);
                let wild = ridged(x / (1.6 * self.p[0]), z / (1.6 * self.p[0]), s ^ 2, 3);
                let k = misch(wild, reihe, self.p[1]);
                o.h += self.hoch * w * (0.25 + 0.42 * k);
                o.hebt += self.hoch * w * (0.12 + 0.30 * k);
                hart(o, w, -0.35, 0.22);
                o.loess = o.loess.max(w * smooth(-0.3, 0.3, grad(x / 9000.0, z / 9000.0, s ^ 3)));
                if w > 0.4 {
                    o.gestein = self.gestein;
                }
                for v in [&mut o.kuppig, &mut o.moor, &mut o.duene] {
                    *v *= 1.0 - 0.8 * w;
                }
            }
            Form::Ring => {
                // (mountains round a basin.  p0: how broad the ring is as a share, p1: the way out it leaves (an angle), p2: how narrow (a cosine))
                let (u, v, q) = self.rund(x, z, 1.35);
                let dick = self.p[0] * (1.0 + 0.6 * grad(u / (0.8 * self.l), v / (0.8 * self.b), s ^ 7));
                let t = ((q - 1.0) / dick).abs();
                if t > 3.0 {
                    return;
                }
                let c = (u / self.l * cos(self.p[1]) + v / self.b * sin(self.p[1])) / q.max(0.1);
                let tor = 1.0 - 0.80 * smooth(self.p[2], 1.0, c);
                let un = 0.28 + 0.95 * smooth(-0.42, 0.5, fbm(u / (0.62 * self.l), v / (0.62 * self.b), s ^ 1, 2));
                let w = (1.0 - smooth(0.25, 1.05, t)) * tor * frei;
                let vor = (1.0 - smooth(0.6, 1.6, t)) * tor * frei;
                let kamm = ridged(x / 6200.0, z / 6200.0, s ^ 2, 3);
                let hoch = self.hoch * un;
                let m = self.b.min(self.l);
                self.vorhuegel(x, z, (t - 0.98) * dick * m, (u / q.max(0.05), v / q.max(0.05)), (900.0 + 8.0 * hoch).clamp(1500.0, 5000.0), hoch * tor, frei * smooth(0.7, 1.0, t), o);
                o.h += hoch * (0.08 * vor + 0.36 * w);
                o.hebt += hoch * (0.06 * vor + w * (0.10 + 0.50 * kamm));
                hart(o, w, -0.6, 0.18 + 0.36 * w);
                o.berg = o.berg.max(smooth(0.25, 0.7, w) * smooth(150.0, 420.0, hoch));
                if w > 0.3 {
                    o.gestein = self.gestein;
                }
            }
            Form::Moor => {
                let (_, _, q) = self.rund(x, z, 1.0);
                let q = q + 0.30 * fbm(x / 4600.0, z / 4600.0, s ^ 12, 3);
                let w = (1.0 - smooth(0.75, 1.05, q)) * frei;
                if w > 0.0 {
                    o.moor = o.moor.max(w);
                    for v in [&mut o.kuppig, &mut o.duene, &mut o.sand, &mut o.hebt] {
                        *v *= 1.0 - w;
                    }
                    o.h -= 3.0 * w;
                    hart(o, w, -1.6, 0.03);
                    if w > 0.45 {
                        o.gestein = Gestein::Torf;
                    }
                }
            }
            Form::Duenen => {
                let (_, _, q) = self.rund(x, z, 1.0);
                let q = q + 0.30 * fbm(x / 4600.0, z / 4600.0, s ^ 12, 3);
                let w = (1.0 - smooth(0.65, 1.1, q)) * frei;
                if w > 0.0 {
                    o.duene = o.duene.max(self.hoch * w * smooth(-0.45, 0.35, grad(x / 5200.0, z / 5200.0, s ^ 1)));
                    o.sand = o.sand.max(w);
                    if w > 0.4 {
                        o.gestein = Gestein::Sand;
                    }
                }
            }
            Form::Loess => {
                let (_, _, q) = self.rund(x, z, 1.0);
                let q = q + 0.30 * fbm(x / 4600.0, z / 4600.0, s ^ 12, 3);
                let w = (1.0 - smooth(0.7, 1.1, q)) * frei;
                if w > 0.0 {
                    o.loess = o.loess.max(w);
                    o.h += self.hoch * w * (0.5 + 0.5 * fbm(x / 8200.0, z / 8200.0, s ^ 1, 2));
                    o.sand *= 1.0 - w;
                    if w > 0.4 {
                        o.gestein = Gestein::Loess;
                    }
                }
            }
            Form::Senke => {
                let (_, _, q) = self.rund(x, z, 1.0);
                o.h -= self.hoch * (1.0 - smooth(0.25, 1.15, q)) * frei;
            }
            Form::Ruecken => {
                // (one long back, steeper on one side)
                let (u, v) = self.innen(x, z, 0.8);
                let t = v / self.b;
                let quer = if t < 0.0 { 1.0 - smooth(0.0, 0.55, -t) } else { 1.0 - smooth(0.0, 1.25, t) };
                let w = quer * (1.0 - smooth(0.6, 1.1, (u / self.l).abs())) * frei;
                let (da, db) = ((u / self.l).abs() * self.l - 0.95 * self.l, if t < 0.0 { -t - 0.50 } else { t - 1.05 } * self.b);
                let d = if da > 0.0 && db > 0.0 { sqrt_fast(da * da + db * db) } else { da.max(db) };
                self.vorhuegel(x, z, d, (u.clamp(-self.l, self.l), if t < 0.0 { -self.b } else { self.b }), (900.0 + 9.0 * self.hoch).clamp(1500.0, 4500.0), self.hoch, frei * smooth(-700.0, 100.0, d), o);
                if w <= 0.0 {
                    return;
                }
                let un = 0.65 + 0.5 * grad(u / 6500.0, 0.5, s ^ 1).abs();
                o.h += self.hoch * 0.55 * w * un;
                o.hebt += self.hoch * 0.42 * w * un;
                hart(o, w, -0.9, 0.42);
                o.berg = o.berg.max(smooth(0.2, 0.6, w) * smooth(130.0, 380.0, self.hoch));
                if w > 0.25 {
                    o.gestein = self.gestein;
                }
                for v in [&mut o.sand, &mut o.kuppig, &mut o.moor, &mut o.duene] {
                    *v *= 1.0 - w;
                }
            }
        }
    }
}
