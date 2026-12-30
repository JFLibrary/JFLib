//! What makes a place different from all others: how old it is, what it lives on, how one builds there.

use super::boden::Boden;
use super::geo::*;
use super::gesicht::{self, Gesicht, Toene, Wand};
use super::Auftrag;
use crate::noise::hash2;
use crate::orte::OrtArt;
use crate::rng::Rng;
use crate::typen::*;

/// how a part of the country builds
#[derive(Clone, Copy, Debug)]
pub struct Bauweise {
    /// walls of old houses: plaster, timber frame, brick, sandstone, rubble, wood, shingles
    pub alt: [f32; 7],
    /// a roof's height by half its span: old, new
    pub steil: [f32; 2],
    /// how many roofs are red (the rest: slate, dark tiles)
    pub rot: f32,
    /// how many old houses turn their gable to the street
    pub giebel: f32,
    /// farms: four sides, three sides, hook, one long house, scattered
    pub hof: [f32; 5],
    /// half-hipped roofs
    pub krueppel: f32,
}

const WEISEN: [Bauweise; 7] = [
    // brick by the sea
    Bauweise { alt: [0.15, 0.08, 0.72, 0.0, 0.02, 0.03, 0.0], steil: [1.15, 0.85], rot: 0.82, giebel: 0.6, hof: [0.05, 0.15, 0.15, 0.55, 0.10], krueppel: 0.35 },
    // timber frames in the middle
    Bauweise { alt: [0.28, 0.58, 0.05, 0.03, 0.03, 0.0, 0.03], steil: [1.12, 0.9], rot: 0.86, giebel: 0.55, hof: [0.12, 0.40, 0.34, 0.06, 0.08], krueppel: 0.12 },
    // plaster in the south
    Bauweise { alt: [0.84, 0.08, 0.0, 0.03, 0.02, 0.03, 0.0], steil: [0.92, 0.7], rot: 0.9, giebel: 0.5, hof: [0.36, 0.28, 0.20, 0.10, 0.06], krueppel: 0.08 },
    // wood and flat gables below the mountains
    Bauweise { alt: [0.42, 0.0, 0.0, 0.0, 0.08, 0.50, 0.0], steil: [0.52, 0.45], rot: 0.55, giebel: 0.8, hof: [0.04, 0.08, 0.18, 0.62, 0.08], krueppel: 0.05 },
    // the east: plaster, large yards
    Bauweise { alt: [0.70, 0.08, 0.18, 0.0, 0.04, 0.0, 0.0], steil: [0.98, 0.8], rot: 0.78, giebel: 0.3, hof: [0.44, 0.34, 0.12, 0.02, 0.08], krueppel: 0.4 },
    // slate in the highlands
    Bauweise { alt: [0.30, 0.34, 0.0, 0.0, 0.10, 0.04, 0.22], steil: [1.05, 0.85], rot: 0.12, giebel: 0.45, hof: [0.06, 0.22, 0.44, 0.20, 0.08], krueppel: 0.15 },
    // sandstone and wine
    Bauweise { alt: [0.40, 0.26, 0.0, 0.26, 0.08, 0.0, 0.0], steil: [1.05, 0.85], rot: 0.8, giebel: 0.62, hof: [0.14, 0.34, 0.44, 0.02, 0.06], krueppel: 0.1 },
];

/// how a town looks after a war (houses out of 1000 that are hit)
#[derive(Clone, Copy, Debug)]
pub struct Charakter {
    pub typ: Ortstyp,
    pub gross: bool,
    pub weise: Bauweise,
    /// how far (share of the radius) closed blocks reach, how far what was built before the war
    pub gruender: f32,
    pub zwischen: f32,
    /// what it lives on, each 0 .. 1: works, trade, spa, learning, port, army
    pub werke: f32,
    pub handel: f32,
    pub kur: f32,
    pub lehre: f32,
    pub hafen: f32,
    pub heer: f32,
    /// how much was built after the war in slabs and towers
    pub platte: f32,
    /// how straight its streets are (0: they wander .. 1: laid out with a ruler)
    pub plan: f32,
    /// trees in its streets
    pub gruen: f32,
    /// houses hit (0 .. 0.08)
    pub schaden: f32,
    /// the old centre's radius
    pub kern: f32,
    /// where the works' smoke goes: works lie on that side, villas on the other
    pub wind: P,
    pub salz: u32,
    /// (a town) what its kind makes of it; the tones of its own roofs
    pub g: Option<Gesicht>,
    pub dach: Toene,
    /// one storey's height and one slope for all its closed blocks (Gesicht::gleich)
    pub mass: (f32, f32),
    /// the way its bars and grid run (Plan::anlage)
    pub achse: P,
}

/// one of several by their weights
pub fn waehle<T: Copy>(rng: &mut Rng, v: &[(T, f32)]) -> T {
    let sum: f32 = v.iter().map(|x| x.1.max(0.0)).sum();
    let mut r = rng.next_f32() * sum;
    for x in v {
        r -= x.1.max(0.0);
        if r <= 0.0 {
            return x.0;
        }
    }
    v[v.len() - 1].0
}

pub fn bauweise(gegend: u32) -> Bauweise {
    WEISEN[(hash2(gegend as i32, 5, 0x51) % 7) as usize]
}

/// water near the middle: (how far, how wide it is about there, its farther side)
pub fn am_wasser(b: &Boden, r: f32) -> Option<(f32, f32, P)> {
    let mut best: Option<(f32, f32, P)> = None;
    for i in 0..48 {
        let d = richtung(i as f32 * core::f32::consts::TAU / 48.0);
        let (mut ab, mut bis) = (0.0, 0.0);
        let mut s = 0.0;
        while s < r {
            if b.wasser(mal(d, s)) < 0.0 {
                if ab == 0.0 {
                    ab = s.max(1.0);
                }
                bis = s;
            } else if ab > 0.0 {
                break;
            }
            s += 0.5 * b.je;
        }
        if ab > 0.0 {
            let w = (ab, bis - ab, mal(d, bis + b.je));
            if best.is_none_or(|q| w.0 + 0.6 * w.1 < q.0 + 0.6 * q.1) {
                best = Some(w);
            }
        }
    }
    best
}

/// the highest place within r over the middle: (where, how much higher)
pub fn huegel(b: &Boden, r: f32) -> (P, f32) {
    let h0 = b.hoehe((0.0, 0.0));
    let mut best = ((0.0, 0.0), 0.0f32, f32::MIN);
    for i in 0..32 {
        for k in 2..10 {
            let p = mal(richtung(i as f32 * core::f32::consts::TAU / 32.0), r * k as f32 / 9.0);
            if b.wasser(p) < 40.0 {
                continue;
            }
            let h = b.hoehe(p) - h0;
            // (near and steep up is worth more than far and high)
            let wert = h - 0.012 * laenge(p);
            if wert > best.2 {
                best = (p, h, wert);
            }
        }
    }
    (best.0, best.1)
}

impl Charakter {
    pub fn neu(a: &Auftrag, b: &Boden, rng: &mut Rng) -> Charakter {
        let gross = a.art == OrtArt::Grossstadt;
        let wasser = am_wasser(b, if gross { 700.0 } else { 380.0 });
        let breit = wasser.map_or(0.0, |w| w.1);
        let (_, hoch) = huegel(b, if gross { 750.0 } else { 340.0 });
        let bahn = !a.bahn.is_empty();
        let ja = |x: bool, w: f32| if x { w } else { 0.0 };
        use Ortstyp::*;
        let typ = a.typ.filter(|t| Ortstyp::STAEDTE.contains(t)).unwrap_or_else(|| waehle(rng, &[
            (Mauerstadt, 1.3),
            (Marktstrasse, ja(!gross, 1.2)),
            (Doppelstadt, ja(breit > 14.0, 2.2)),
            (Burgstadt, ja(hoch > 16.0, 2.6)),
            (Residenz, 0.9),
            (Planstadt, 0.7),
            (Hafenstadt, ja(breit > 45.0, 2.0)),
            (Zechenstadt, ja(bahn, 0.8)),
            (Werkstadt, 0.6),
            (Eisenbahnstadt, ja(bahn, 1.0)),
            (Kurort, ja(!gross, 0.8)),
            (Universitaetsstadt, 0.8),
            (Bergstadt, ja(hoch > 22.0, 1.8)),
            (Wiederaufbau, if gross { 1.0 } else { 0.4 }),
            (Garnisonsstadt, ja(!gross, 0.6)),
            (Bischofsstadt, 0.9),
            (Festungsstadt, 0.6),
            (Doerferstadt, if gross { 0.7 } else { 0.3 }),
            (Metropole, ja(gross, 1.5)),
            (Blockstadt, ja(gross, 1.2)),
            (Gartenstadt, ja(!gross, 0.6)),
        ]));
        let z = |rng: &mut Rng, a: f32, b: f32| rng.range_f32(a, b);
        let stadt = matches!(a.art, OrtArt::Grossstadt | OrtArt::Stadt);
        let g = stadt.then(|| gesicht::gesicht(typ, gross, a.nte, (a.seed >> 23) as u8, rng));
        let kern = if gross { (z(rng, 0.155, 0.18) * a.radius / crate::orte::AUSLAUF * g.map_or(1.0, |g| g.kern)).clamp(150.0, 640.0) } else { (z(rng, 0.25, 0.32) * a.radius / crate::orte::AUSLAUF * g.map_or(1.0, |g| g.kern)).clamp(95.0, 400.0) };
        let quote = |v: super::viertel::Viertel| g.map_or(0.0, |g| g.quoten.iter().filter(|q| q.0 == v).map(|q| q.1).sum::<f32>());
        let werke = quote(super::viertel::Viertel::Industrie);
        let mut c = Charakter {
            typ,
            gross,
            weise: bauweise(a.gegend),
            gruender: if gross { z(rng, 0.34, 0.46) } else { z(rng, 0.34, 0.46) },
            zwischen: 0.0,
            werke: if werke > 0.09 { 1.0 } else { z(rng, 0.1, 0.4) },
            handel: z(rng, 0.1, 0.7),
            kur: 0.0,
            lehre: if gross { z(rng, 0.2, 0.6) } else { z(rng, 0.0, 0.3) },
            hafen: 0.0,
            heer: z(rng, 0.0, 0.3),
            platte: 0.0,
            plan: g.map_or(0.3, |g| g.plan),
            gruen: g.map_or(0.5, |g| g.gruen),
            schaden: if rng.chance(0.4) { z(rng, 0.004, 0.05) } else { 0.0 },
            kern,
            wind: richtung(z(rng, -0.9, 0.9)),
            salz: rng.next_u64() as u32,
            g,
            dach: 0,
            mass: (z(rng, 3.3, 3.7), z(rng, 0.62, 0.8)),
            achse: (1.0, 0.0),
        };
        c.zwischen = c.gruender + z(rng, 0.10, 0.26);
        // (one or two of its world's first tones are its own; a village: three of the reds)
        let alle = g.map_or(0xFF, |g| g.farben.dach[0].0);
        while c.dach.count_ones() < if stadt { 2 } else { 3 }.min(alle.count_ones()) {
            c.dach |= 1 << gesicht::einer(alle, rng);
        }
        match typ {
            Hafenstadt => { c.hafen = 1.0; c.handel = 0.9; }
            Universitaetsstadt => c.lehre = 1.0,
            Kurort => c.kur = 1.0,
            Garnisonsstadt => c.heer = 1.0,
            Wiederaufbau => c.platte = 1.0,
            _ => {}
        }
        c
    }

    fn aus(v: &[Wand], rng: &mut Rng) -> (Fassade, u8) {
        let mut r = rng.next_f32() * v.iter().map(|w| w.2).sum::<f32>();
        let mut best = v[0];
        for w in v {
            best = *w;
            r -= w.2;
            if r <= 0.0 {
                break;
            }
        }
        (best.0, gesicht::einer(best.1, rng))
    }

    /// a wall as this town has them and its colour: 0 old houses, 1 closed blocks, 2 estates (None: a village, the houses' own way)
    pub fn wand(&self, was: u8, rng: &mut Rng) -> Option<(Fassade, u8)> {
        self.g.map(|g| Self::aus(match was { 0 => g.farben.alt, 1 => g.farben.block, _ => g.farben.neu }, rng))
    }

    /// brick is what one builds of here; most walls are plastered
    pub fn nord(&self) -> bool {
        self.g.map_or(self.weise.alt[2] > 0.3, |g| matches!(g.farben.alt[0].0, Fassade::Backstein | Fassade::Klinker))
    }

    pub fn gleich(&self) -> bool {
        self.g.is_some_and(|g| g.gleich)
    }

    pub fn alte_wand(&self, rng: &mut Rng) -> Fassade {
        use Fassade::*;
        const F: [Fassade; 7] = [Putz, Fachwerk, Backstein, Sandstein, Bruchstein, Holz, Schindeln];
        let mut r = rng.next_f32();
        for (f, w) in F.iter().zip(self.weise.alt) {
            r -= w;
            if r <= 0.0 {
                return *f;
            }
        }
        Putz
    }

    /// a roof's colour: 0 .. 7 red to brown, 8 .. 15 grey to black (as the pictures read it: the lower three bits 0 is dark)
    pub fn dachfarbe(&self, rng: &mut Rng) -> u8 {
        if let Some(g) = &self.g {
            let mut r = rng.next_f32() * g.farben.dach.iter().map(|d| d.1).sum::<f32>();
            for (i, d) in g.farben.dach.iter().enumerate() {
                r -= d.1;
                if r <= 0.0 {
                    return gesicht::einer(if i == 0 { self.dach } else { d.0 }, rng);
                }
            }
            return gesicht::einer(self.dach, rng);
        }
        let v = (rng.next_u64() & 7) as u8;
        if rng.chance(self.weise.rot) { gesicht::einer(self.dach, rng) } else { 8 + v }
    }
}
