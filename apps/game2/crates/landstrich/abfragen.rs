//! Quick questions of the game's solid ground (game2_core land_boden.rs): what carries, stands or hangs somewhere.  They ask what the other files
//! made and make nothing themselves; whoever changes how that is kept changes the answer here.

use crate::typen::{Bruecke, Klasse, Stamm, P};
use crate::Landstrich;
use alloc::vec::Vec;

/// a piece of a railway's ballast: from a to b, how high it is there, half its width
#[derive(Clone, Copy, Debug)]
pub struct Gleisbett {
    pub a: P,
    pub b: P,
    pub y: [f32; 2],
    pub halb: f32,
}

impl Gleisbett {
    /// its surface over a place, if it lies there
    pub fn hoehe(&self, x: f32, z: f32) -> Option<f32> {
        let q = crate::lot(x, z, self.a.0, self.a.1, self.b.0, self.b.1);
        (q[0] <= self.halb * self.halb).then(|| self.y[0] + (self.y[1] - self.y[0]) * q[1])
    }
}

/// a lesser base's runway: its two ends, half its width, its height
#[derive(Clone, Copy, Debug)]
pub struct Landebahn {
    pub enden: [P; 2],
    pub halb: f32,
    pub y: f32,
    /// the base (its number in Landstrich::orte)
    pub ort: usize,
}

impl Landstrich {
    /// the runways of the lesser bases (those at the main barracks belong to the game's own map)
    pub fn landebahnen(&self) -> Vec<Landebahn> {
        use crate::siedlung::stuetzpunkt::BAHN;
        self.orte.iter().enumerate().filter(|(_, o)| o.art == crate::orte::OrtArt::Stuetzpunkt).map(|(ort, o)| {
            let m = o.lager_ort((BAHN[0], 0.0));
            Landebahn { enden: [-1.0f32, 1.0].map(|s| o.lager_ort((BAHN[0], s * BAHN[1]))), halb: BAHN[2], y: self.hoehe(m.0, m.1), ort }
        }).collect()
    }

    /// the trunks that stand in a box [x0, z0, x1, z1] (the lower edges with it, the upper ones not): the woods', the rows' along roads, streams and
    /// fields (baeume.rs; the picture draws the same ones).  A place's own trees are in its Bestand; both kinds stand, fall and stop a vehicle the
    /// same way
    pub fn staemme(&self, k: [f32; 4]) -> Vec<Stamm> {
        crate::baeume::staemme(self, k)
    }

    /// the railways' ballast that touches a box (without what lies on bridges and in tunnels: those are bodies of their own; the roads and streets:
    /// Landstrich::wege)
    pub fn gleisbetten(&self, k: [f32; 4]) -> Vec<Gleisbett> {
        self.netz
            .korb
            .kasten(k)
            .into_iter()
            .map(|n| &self.netz.stuecke[n as usize])
            .filter(|t| t.klasse == Klasse::Bahn && !t.bruecke && !t.tunnel)
            .map(|t| Gleisbett { a: t.a, b: t.b, y: t.y, halb: t.halb })
            .filter(|f| f.a.0.min(f.b.0) - f.halb < k[2] && f.a.0.max(f.b.0) + f.halb > k[0] && f.a.1.min(f.b.1) - f.halb < k[3] && f.a.1.max(f.b.1) + f.halb > k[1])
            .collect()
    }

    /// the surface of a road, a street, a pavement over a place
    pub fn fahrbahn(&self, x: f32, z: f32) -> Option<f32> {
        self.wege.an(x, z).map(|s| if s.y.is_nan() { self.hoehe(x, z) + crate::wege::HUB } else { s.y } + s.hoch)
    }

    /// every bridge, those that are blown up with their gap (netz.rs)
    pub fn bruecken(&self) -> &[Bruecke] {
        &self.netz.bruecken
    }

    /// the bridges of the places' own streets (Bestand::bruecken), with heights and piers (bruecken::ortsbruecke)
    pub fn ortsbruecken(&self) -> Vec<Bruecke> {
        // (worked out once, when the net of ways is made: the ground at their ends fits the streets after that)
        if !self.wege.bruecken.is_empty() {
            return self.wege.bruecken.clone();
        }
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
