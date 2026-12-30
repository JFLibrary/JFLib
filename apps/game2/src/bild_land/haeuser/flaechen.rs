// bild_land/haeuser/flaechen -- the grounds of a place: polygons of any shape, what each is made of, which lies at a spot.  The land's map paints them
// (../karte); nothing of them is a mesh
//
//   belag         what a ground is made of
//   Flaechenkorb  a place's grounds by where they lie

use alloc::vec;
use alloc::vec::Vec;

use landstrich::typen::{Flaeche, Grund, P};
use landstrich::Landstrich;

use super::form::wurzel;
use super::stoffe;
use crate::bild_land::Stoff;

/// what a ground is made of
pub fn belag(g: Grund) -> Stoff {
    match g {
        Grund::Rasen | Grund::Park | Grund::Spielplatz => stoffe::RASEN,
        Grund::Garten => stoffe::GARTEN,
        Grund::Nutzgarten => stoffe::NUTZGARTEN,
        Grund::Wiese | Grund::Obst | Grund::Brache => stoffe::WIESE,
        Grund::Sportplatz => stoffe::SPORT,
        Grund::Tennisplatz => stoffe::ASCHE,
        Grund::Friedhof => stoffe::FRIEDHOF,
        Grund::Pflaster => stoffe::PFLASTER,
        Grund::Platten | Grund::Verbund | Grund::Badplatten => stoffe::PLATTEN,
        Grund::Asphalt | Grund::Parkplatz | Grund::Exerzierplatz | Grund::Startbahn => stoffe::ASPHALT,
        Grund::Hof | Grund::Lagerplatz => stoffe::ERDE,
        Grund::Kies => stoffe::KIES,
        Grund::Beton | Grund::Landeplatz | Grund::Klaerbecken | Grund::Ladezone | Grund::Vorfeld => stoffe::BETONPLATTE,
        Grund::Gleisschotter | Grund::Abraum => stoffe::SCHOTTER,
        Grund::Teich => stoffe::WASSER,
        Grund::Becken => stoffe::BECKEN,
        Grund::Acker => stoffe::ACKER,
    }
}

/// the way of its longest side
pub fn richtung(p: &[P]) -> (P, P) {
    let mut best = (0.0f32, (0.0, 0.0), (1.0, 0.0));
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let d = (b.0 - a.0, b.1 - a.1);
        let l = wurzel(d.0 * d.0 + d.1 * d.1);
        if l > best.0 {
            best = (l, a, (d.0 / l, d.1 / l));
        }
    }
    (best.1, best.2)
}

/// what a place's ground is at (x, z) about its middle (the last one that lies there)
pub fn grund_an(l: &Landstrich, ort: usize, korb: &Flaechenkorb, x: f32, z: f32) -> Option<Grund> {
    let b = &l.orte[ort].bestand;
    korb.an(x, z).iter().rev().find(|&&n| landstrich::siedlung::geo::drin(&b.flaechen[n as usize].ecken, (x, z))).map(|&n| b.flaechen[n as usize].art)
}

/// a place's grounds by squares of 24 m
#[derive(Default)]
pub struct Flaechenkorb {
    x0: f32,
    z0: f32,
    nx: i32,
    nz: i32,
    ab: Vec<u32>,
    was: Vec<u32>,
}

const KORB: f32 = 24.0;

impl Flaechenkorb {
    pub fn neu(f: &[Flaeche]) -> Flaechenkorb {
        let mut k = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let kasten: Vec<[f32; 4]> = f.iter().map(|f| landstrich::geo::kasten(&f.ecken)).collect();
        for q in &kasten {
            k = [k[0].min(q[0]), k[1].min(q[1]), k[2].max(q[2]), k[3].max(q[3])];
        }
        if f.is_empty() {
            return Flaechenkorb::default();
        }
        let (nx, nz) = (((k[2] - k[0]) / KORB) as i32 + 1, ((k[3] - k[1]) / KORB) as i32 + 1);
        let i = |v: f32, o: f32, n: i32| (((v - o) / KORB) as i32).clamp(0, n - 1);
        let mut zahl = vec![0u32; (nx * nz) as usize + 1];
        let alle = |g: &mut dyn FnMut(usize, u32)| {
            for (n, q) in kasten.iter().enumerate() {
                for b in i(q[1], k[1], nz)..=i(q[3], k[1], nz) {
                    for a in i(q[0], k[0], nx)..=i(q[2], k[0], nx) {
                        g((b * nx + a) as usize, n as u32);
                    }
                }
            }
        };
        alle(&mut |k, _| zahl[k] += 1);
        let mut sum = 0;
        for z in &mut zahl {
            let n = *z;
            *z = sum;
            sum += n;
        }
        let ab = zahl.clone();
        let mut was = vec![0u32; sum as usize];
        alle(&mut |k, n| {
            was[zahl[k] as usize] = n;
            zahl[k] += 1;
        });
        Flaechenkorb { x0: k[0], z0: k[1], nx, nz, ab, was }
    }

    pub fn an(&self, x: f32, z: f32) -> &[u32] {
        let (a, b) = (landstrich::noise::floor_i((x - self.x0) / KORB), landstrich::noise::floor_i((z - self.z0) / KORB));
        if a < 0 || b < 0 || a >= self.nx || b >= self.nz {
            return &[];
        }
        let k = (b * self.nx + a) as usize;
        &self.was[self.ab[k] as usize..self.ab[k + 1] as usize]
    }
}
