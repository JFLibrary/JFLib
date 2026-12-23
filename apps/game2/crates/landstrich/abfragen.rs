//! Quick questions of the game's solid ground (game2_core land_boden.rs): what carries, stands or hangs somewhere.  They ask what the other files
//! made and make nothing themselves; whoever changes how that is kept changes the answer here.

use crate::typen::{Bruecke, Stamm, P};
use crate::Landstrich;
use alloc::vec::Vec;

pub use crate::bruecken::GASSENHUB;

/// a piece of a road's or a railway's surface: from a to b, how high it is there, half its width
#[derive(Clone, Copy, Debug)]
pub struct Fahrbahn {
    pub a: P,
    pub b: P,
    pub y: [f32; 2],
    pub halb: f32,
}

impl Fahrbahn {
    /// its surface over a place, if it lies there
    pub fn hoehe(&self, x: f32, z: f32) -> Option<f32> {
        let q = crate::lot(x, z, self.a.0, self.a.1, self.b.0, self.b.1);
        (q[0] <= self.halb * self.halb).then(|| self.y[0] + (self.y[1] - self.y[0]) * q[1])
    }
}

impl Landstrich {
    /// the trunks that stand in a box [x0, z0, x1, z1] (the lower edges with it, the upper ones not): the woods', the rows' along roads, streams and
    /// fields (baeume.rs; the picture draws the same ones).  A place's own trees are in its Bestand; both kinds stand, fall and stop a vehicle the
    /// same way
    pub fn staemme(&self, k: [f32; 4]) -> Vec<Stamm> {
        crate::baeume::staemme(self, k)
    }

    /// the surfaces of the region's roads that touch a box (without those on bridges and in tunnels: those are bodies of their own)
    pub fn fahrbahnen(&self, k: [f32; 4]) -> Vec<Fahrbahn> {
        self.netz
            .korb
            .kasten(k)
            .into_iter()
            .map(|n| &self.netz.stuecke[n as usize])
            .filter(|t| !t.bruecke && !t.tunnel)
            .map(|t| Fahrbahn { a: t.a, b: t.b, y: t.y, halb: t.klasse.halb() })
            .filter(|f| f.a.0.min(f.b.0) - f.halb < k[2] && f.a.0.max(f.b.0) + f.halb > k[0] && f.a.1.min(f.b.1) - f.halb < k[3] && f.a.1.max(f.b.1) + f.halb > k[1])
            .collect()
    }

    /// the road's surface over a place
    pub fn fahrbahn(&self, x: f32, z: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        for &n in self.netz.korb.an(x, z) {
            let t = &self.netz.stuecke[n as usize];
            if t.bruecke || t.tunnel {
                continue;
            }
            if let Some(y) = (Fahrbahn { a: t.a, b: t.b, y: t.y, halb: t.klasse.halb() }).hoehe(x, z) {
                best = Some(best.map_or(y, |b| b.max(y)));
            }
        }
        best
    }

    /// every bridge, those that are blown up with their gap (netz.rs)
    pub fn bruecken(&self) -> &[Bruecke] {
        &self.netz.bruecken
    }

    /// the bridges of the places' own streets (Bestand::bruecken), with heights and piers (bruecken::ortsbruecke)
    pub fn ortsbruecken(&self) -> Vec<Bruecke> {
        self.orte.iter().flat_map(|o| o.bestand.bruecken.iter().filter_map(move |b| crate::bruecken::ortsbruecke(self, o, b))).collect()
    }

    /// how high the crowns stand over a place (0: no wood there, or a road through it): the tallest trees of the stand it lies in
    pub fn kronen(&self, x: f32, z: f32) -> f32 {
        let d = self.fluren.decke(x, z);
        if d.wald() && self.netz.nah(x, z, 0.0) >= 4.0 {
            let b = crate::baeume::bestand(self, x, z, d);
            (b.hoch * (1.0 + b.streut)).max(1.0)
        } else {
            0.0
        }
    }
}
