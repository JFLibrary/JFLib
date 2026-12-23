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
    pub gestein: Gestein,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Form {
    Massiv, Kaemme, Stufe, Graben, Schild, Alpen, Bogen, Kuppen, Sander, Tafel, Rumpf, Huegel, Ring, Moor, Duenen, Loess, Senke, Ruecken,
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
    pub tief: f32,
    pub salz: u32,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub art: Grundplan,
    pub neben: Vec<Form>,
    pub salz: u32,
    /// the ground between the mountains: its height in the middle, how it leans (m per km along x, along z), its waves (m)
    pub grund: [f32; 4],
    /// hill country between plains: how high, how much of the land (-0.3: nearly all, 0.4: here and there)
    pub huegel: [f32; 2],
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
}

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
            gestein: Gestein::Schwemmland,
        };
        // ---- hills here, a plain there
        let hue = smooth(self.huegel[1], self.huegel[1] + 0.45, fbm(x / 20_000.0, z / 20_000.0, s ^ 0x16, 3));
        if hue > 0.0 {
            let form = ridged(x / 5600.0, z / 5600.0, s ^ 0x17, 3);
            o.h += self.huegel[0] * hue * (0.22 + 0.30 * form);
            o.hebt += self.huegel[0] * hue * (0.16 + 0.38 * form);
            o.weich += 0.25 * hue;
            o.steil += 0.12 * hue;
            if hue > 0.4 {
                o.gestein = if fbm(x / 13_000.0, z / 13_000.0, s ^ 0x18, 2) > 0.0 { Gestein::Ton } else { Gestein::Sandstein };
            }
            o.loess = 0.7 * hue * smooth(-0.1, 0.3, fbm(x / 11_000.0, z / 11_000.0, s ^ 0x19, 2));
        }
        for b in &self.steine {
            b.wirken(x, z, 1.0 - eben, &mut o);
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
                for v in [&mut o.kuppig, &mut o.berg, &mut o.sand, &mut o.duene, &mut o.moor, &mut o.karst] {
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
        // ---- the airfields: even land that its river laid down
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
        (u, v, sqrt_fast(u * u / (self.l * self.l) + v * v / (self.b * self.b)))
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
        let r = 2.1 * self.l.max(self.b) + 6000.0;
        if (x - self.x).abs() > r || (z - self.z).abs() > r {
            return;
        }
        match self.art {
            Form::Massiv => {
                // (p0: steeper on one side; p1: how flat its top is; p2: how much it is ridges)
                let (_, v, q) = self.rund(x, z, 1.0);
                let q = q * (1.0 + self.p[0] * v / self.b / q.max(0.2));
                let w = (1.0 - smooth(0.35 + 0.35 * self.p[1], 1.08, q)) * frei;
                let vor = (1.0 - smooth(0.75, 1.75, q)) * frei;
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
                let (a, b) = ((u / self.l).abs(), (v / self.b).abs());
                let w = (1.0 - smooth(0.62, 1.12, a)) * (1.0 - smooth(0.70, 1.15, b)) * frei;
                let vor = (1.0 - smooth(0.8, 1.6, a)) * (1.0 - smooth(0.85, 1.7, b)) * frei;
                if vor <= 0.0 {
                    return;
                }
                // (p0: from ridge to ridge; the bands bend along their way, one ends, another begins)
                let t = v / self.p[0] + 0.55 * grad(u / 15_000.0, v / 26_000.0, s ^ 1) + 0.16 * grad(u / 5200.0, v / 5200.0, s ^ 2);
                let band = floor_i(t + 0.5);
                let c = 1.0 - 2.0 * (t - band as f32).abs();
                let da = smooth(-0.42, 0.05, grad(u / 11_000.0, band as f32 * 3.7 + 0.5, s ^ 3) + 0.30) * (0.72 + 0.28 * rand01(band, 7, s));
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
                let u = dx * self.hin.0 + dz * self.hin.1;
                let v = dz * self.hin.0 - dx * self.hin.1 + 2600.0 * grad(u / 24_000.0, 0.5, s);
                let recht = v > 0.0;
                // (its faults come in pieces, one beside the other)
                let st = u / 9000.0 + if recht { 31.4 } else { 0.0 };
                let sprung = 1500.0 * (rand01(floor_i(st), 3, s) - 0.5) * smooth(0.0, 0.12, st - floor_i(st) as f32) + 700.0 * grad(u / 3600.0, if recht { 4.5 } else { 9.5 }, s ^ 1) + 260.0 * grad(x / 1100.0, z / 1100.0, s ^ 2);
                let d = v.abs() - self.b - sprung;
                let hoch = if recht { self.p[0] } else { self.hoch };
                let auf = smooth(-300.0, 1500.0, d);
                let weg = 1.0 - smooth(0.06, 1.0, d / self.p[1]);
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
                let (_, _, q) = self.rund(x, z, 1.0);
                let q = q + 0.16 * fbm(x / 9000.0, z / 9000.0, s ^ 1, 3);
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
                if t > 1.6 {
                    return;
                }
                let c = (u / self.l * cos(self.p[1]) + v / self.b * sin(self.p[1])) / q.max(0.1);
                let tor = 1.0 - 0.80 * smooth(self.p[2], 1.0, c);
                let un = 0.28 + 0.95 * smooth(-0.42, 0.5, fbm(u / (0.62 * self.l), v / (0.62 * self.b), s ^ 1, 2));
                let w = (1.0 - smooth(0.25, 1.05, t)) * tor * frei;
                let vor = (1.0 - smooth(0.6, 1.6, t)) * tor * frei;
                let kamm = ridged(x / 6200.0, z / 6200.0, s ^ 2, 3);
                let hoch = self.hoch * un;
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
