// landstrich -- a whole region from a seed (docs/GAME2.md "Landstrich"): 100 km from west to east, 60 km from north to south, with
// hills and a mountain range that running water shaped, rivers, lakes, cities with towns and villages around them, roads and
// motorways, fields, meadows and woods.  At its west and its east end the ground is even: there the barracks with their airfield lie.
//
// The idea of a map from a seed comes from another game.  The relief is worn down by running water (form.rs: stream power,
// Braun & Willett 2013) on a field of its own shape.  Everything is integer hashes and plain f32: every machine makes the same land.
//
//   entwurf   from the seed to a ground plan (sixteen kinds of land, mixed); landschaft: the plan's building stones, what each makes of the ground
//   stroeme   the plan's rivers: their way over the land, their level, their bends (flusslauf); canals
//   form      the relief: the rivers pinned, uplift, erosion, slopes that creep; ice, dunes, sinks, flood plains, terraces; the two airfields' plains
//   baeche    the streams traced from the relief; walls that hold lakes back
//   wasser    all water: bands (rivers, arms, streams, ditches), lakes and the sea (seen, umriss), beds, banks, dykes, how it runs
//   gelaende  what the land is like for those who build on it: soil, wetness, rock, woods, peaks, passes, views, names (namen)
//   relief    the bare land as a picture
//   orte      where cities, towns, villages, hamlets lie, their names
//   siedlung  what stands in each: streets, quarters, plots, houses, works, stations, the barracks of the towns
//   netz      motorways, main roads, side roads, routed over the relief, bridges
//   flur      the parcels: fields, meadows, woods, heath
//   karte     the map as a picture
//   baeume    where every tree stands, what lies on the ground of a wood
//   abfragen  what the game's solid ground asks: trunks, road surfaces, bridges, crowns
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod abfragen;
pub mod baeche;
pub mod bahn;
pub mod baeume;
pub mod bruecken;
pub mod entwurf;
pub mod flur;
pub mod flusslauf;
pub mod form;
pub mod gelaende;
pub mod geo;
pub mod karte;
pub mod ladehof;
pub mod landschaft;
pub mod math;
pub mod namen;
pub mod netz;
pub mod noise;
pub mod orte;
pub mod pruefen;
pub mod relief;
pub mod rng;
pub mod seen;
pub mod siedlung;
pub mod stroeme;
pub mod typen;
pub mod umriss;
pub mod wasser;
pub mod wildnis;

use alloc::boxed::Box;
use alloc::vec::Vec;
use form::Feld;

/// the region (m): the west airfield's map has its middle at (0, 0), the east one's at (OST, 0); -z is north
pub const X0: f32 = -6000.0;
pub const X1: f32 = 94_000.0;
pub const Z0: f32 = -30_000.0;
pub const Z1: f32 = 30_000.0;
pub const OST: f32 = 88_000.0;
/// land shaped around it, so that its edge is nothing special
pub const RAND: f32 = 3000.0;
/// the airfields' ground: even up to here from their middle, the region's own from there on
pub const EBEN: [f32; 2] = [3600.0, 7600.0];
pub const EBEN_Y: f32 = 12.0;

/// an index of what lies where: squares of KORB m, each with the numbers of what touches it
pub const KORB: f32 = 250.0;

#[derive(Clone, Debug, Default)]
pub struct Verzeichnis {
    pub nx: usize,
    pub nz: usize,
    je: f32,
    ab: Vec<u32>,
    was: Vec<u32>,
}

impl Verzeichnis {
    /// `kaesten`: for thing n its box [x0, z0, x1, z1]
    pub fn neu(kaesten: &[[f32; 4]]) -> Verzeichnis {
        Verzeichnis::mit(KORB, kaesten)
    }

    /// with squares of `je` m
    pub fn mit(je: f32, kaesten: &[[f32; 4]]) -> Verzeichnis {
        let nx = ((X1 - X0 + 2.0 * RAND) / je) as usize + 1;
        let nz = ((Z1 - Z0 + 2.0 * RAND) / je) as usize + 1;
        let i = |v: f32, o: f32, n: usize| noise::floor_i((v - o + RAND) / je).clamp(0, n as i32 - 1) as usize;
        let mut zahl = alloc::vec![0u32; nx * nz + 1];
        let alle = |f: &mut dyn FnMut(usize, u32)| {
            for (n, k) in kaesten.iter().enumerate() {
                for b in i(k[1], Z0, nz)..=i(k[3], Z0, nz) {
                    for a in i(k[0], X0, nx)..=i(k[2], X0, nx) {
                        f(b * nx + a, n as u32);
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
        let mut was = alloc::vec![0u32; sum as usize];
        alle(&mut |k, n| {
            was[zahl[k] as usize] = n;
            zahl[k] += 1;
        });
        Verzeichnis { nx, nz, je, ab, was }
    }

    /// what touches the square (x, z) lies in
    #[inline]
    pub fn an(&self, x: f32, z: f32) -> &[u32] {
        if self.nx == 0 {
            return &[];
        }
        let a = noise::floor_i((x - X0 + RAND) / self.je).clamp(0, self.nx as i32 - 1) as usize;
        let b = noise::floor_i((z - Z0 + RAND) / self.je).clamp(0, self.nz as i32 - 1) as usize;
        let k = b * self.nx + a;
        &self.was[self.ab[k] as usize..self.ab[k + 1] as usize]
    }

    /// everything in a box, each once
    pub fn kasten(&self, k: [f32; 4]) -> Vec<u32> {
        let mut out = Vec::new();
        if self.nx == 0 {
            return out;
        }
        let mut z = k[1];
        loop {
            let mut x = k[0];
            loop {
                out.extend_from_slice(self.an(x, z));
                if x >= k[2] {
                    break;
                }
                x = (x + self.je).min(k[2]);
            }
            if z >= k[3] {
                break;
            }
            z = (z + self.je).min(k[3]);
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

pub fn point_segment_dist_sq(px: f32, pz: f32, ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let q = lot(px, pz, ax, az, bx, bz);
    q[0]
}

/// a point against a line: [its distance squared, the share of the way from a to b, on which side (> 0: right of it)]
#[inline]
pub fn lot(px: f32, pz: f32, ax: f32, az: f32, bx: f32, bz: f32) -> [f32; 3] {
    let (ex, ez) = (bx - ax, bz - az);
    let l = ex * ex + ez * ez;
    let t = if l > 1e-9 { (((px - ax) * ex + (pz - az) * ez) / l).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cz) = (ax + ex * t - px, az + ez * t - pz);
    [cx * cx + cz * cz, t, ex * (pz - az) - ez * (px - ax)]
}

/// how far from the nearer airfield's middle
pub fn vom_platz(x: f32, z: f32) -> f32 {
    let d = |ox: f32| math::sqrt((x - ox) * (x - ox) + z * z);
    d(0.0).min(d(OST))
}

/// which part of the world a region looks like: its landscapes, its ways of building, its crops, its names
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Zone {
    Mitteleuropa,
    // (later: Russland, Afrika, ...)
}

/// what the caller lends the generator: a clock (µs), an ear for how far it is (0 .. 1, what it does), hands: `viele(n, f)` calls f(0) .. f(n - 1),
/// each once, in any order, maybe at the same time (the results must not depend on it)
pub struct Werk<'a> {
    pub uhr: &'a dyn Fn() -> u64,
    pub melde: &'a dyn Fn(f32, &str),
    pub viele: &'a dyn Fn(usize, &(dyn Fn(usize) + Sync)),
    /// the same for work that owns its place: runs each of them once, on many hands, and comes back when all are done
    pub kisten: &'a dyn for<'b> Fn(Vec<Box<dyn FnOnce() + Send + 'b>>),
}

impl Werk<'_> {
    /// f(0) .. f(n - 1) on many hands; what they give, in their order
    pub fn alle<T: Send>(&self, n: usize, f: &(dyn Fn(usize) -> T + Sync)) -> Vec<T> {
        let mut out: Vec<Option<T>> = Vec::new();
        out.resize_with(n, || None);
        let je = n.div_ceil(400).max(1);
        let kisten: Vec<Box<dyn FnOnce() + Send + '_>> = out.chunks_mut(je).enumerate().map(|(t, platz)| {
            Box::new(move || {
                for (i, p) in platz.iter_mut().enumerate() {
                    *p = Some(f(t * je + i));
                }
            }) as Box<dyn FnOnce() + Send + '_>
        }).collect();
        (self.kisten)(kisten);
        out.into_iter().flatten().collect()
    }
}

/// the land before men came
pub struct Land {
    pub feld: Feld,
    pub wasser: wasser::Wasser,
    pub landschaft: gelaende::Landschaft,
}

impl Land {
    /// `rng`, `salz`: as Landstrich::neu begins them (Land::allein)
    fn neu(seed: u64, zone: Zone, rng: &mut rng::Rng, salz: u32, werk: &Werk, fertig: &mut dyn FnMut(&'static str)) -> Land {
        let melde = werk.melde;
        melde(0.0, "Grundplan");
        let plan = match zone {
            Zone::Mitteleuropa => entwurf::entwerfen(seed, rng, salz),
        };
        let fluesse = stroeme::fluesse(&plan, werk);
        fertig("Flüsse");
        melde(0.02, "Gebirge und Täler");
        let mut roh = form::formen(&plan, fluesse, werk, &|v| melde(0.02 + 0.40 * v, "Gebirge und Täler"));
        fertig("Relief");
        melde(0.42, "Bäche und Seen");
        let mut wasser = wasser::Wasser::neu(&mut roh, &plan, werk);
        fertig("Wasser");
        melde(0.55, "Böden und Gipfel");
        let form::Roh { feld, aue, raster, .. } = roh;
        let landschaft = gelaende::Landschaft::neu(plan, &feld, raster, &aue, &mut wasser, seed, werk);
        fertig("Böden");
        Land { feld, wasser, landschaft }
    }

    /// only the land of a seed: the same as Landstrich::neu makes it
    pub fn allein(seed: u64, zone: Zone, werk: &Werk) -> Land {
        let mut rng = rng::Rng::new(seed ^ SAAT);
        let salz = rng.next_u64() as u32;
        Land::neu(seed, zone, &mut rng, salz, werk, &mut |_| {})
    }
}

const SAAT: u64 = 0x1A4D_57A1_C8E0_2B37;

pub struct Landstrich {
    pub seed: u64,
    pub zone: Zone,
    pub salz: u32,
    pub feld: Feld,
    pub wasser: wasser::Wasser,
    pub landschaft: gelaende::Landschaft,
    pub orte: Vec<orte::Ort>,
    pub netz: netz::Netz,
    pub fluren: flur::Fluren,
    /// the houses' and streets' index: the places' boxes
    pub ortskorb: Verzeichnis,
    /// how long each part took, as the caller's clock says
    pub zeiten: Vec<(&'static str, u64)>,
}

impl Landstrich {
    pub fn neu(seed: u64, zone: Zone, werk: &Werk) -> Landstrich {
        let (uhr, melde) = (werk.uhr, werk.melde);
        let mut zeiten = Vec::new();
        let mut t = uhr();
        let mut fertig = |was: &'static str| {
            let j = uhr();
            zeiten.push((was, j - t));
            t = j;
        };
        let mut rng = rng::Rng::new(seed ^ SAAT);
        let salz = rng.next_u64() as u32;
        let Land { feld, wasser, landschaft } = Land::neu(seed, zone, &mut rng, salz, werk, &mut fertig);
        melde(0.62, "Städte und Dörfer");
        let mut orte = orte::waehlen(&feld, &wasser, &landschaft, &mut rng, salz);
        fertig("Orte");
        melde(0.66, "Straßen");
        let mut fluren;
        let netz = {
            let mut p = netz::Planer::neu(&feld, &wasser, &orte, salz);
            melde(0.67, "Schienen");
            p.bahn(&orte);
            melde(0.69, "Autobahnen");
            p.autobahn(&orte);
            melde(0.71, "Straßen");
            p.landstrassen(&orte);
            fertig("Straßen");
            melde(0.74, "Fluren und Wälder");
            fluren = flur::Fluren::neu(&feld, &wasser, &landschaft, &orte, &p, salz, werk);
            fertig("Fluren");
            melde(0.77, "Waldwege und Hütten");
            let mut einzel = wildnis::einzelplaetze(&feld, &wasser, &landschaft, &fluren, &orte, salz);
            for o in &mut einzel {
                (o.x, o.z) = p.rasten((o.x, o.z));
            }
            wildnis::passstrassen(&mut p, &landschaft, &orte);
            wildnis::waldwege(&mut p, &feld, &wasser, &fluren, &einzel, salz);
            fertig("Waldwege");
            melde(0.80, "Brücken");
            orte.extend(einzel);
            p.fertig(&mut orte)
        };
        fertig("Brücken");
        melde(0.84, "Häuser");
        orte::planen(&mut orte, &feld, &wasser, &netz, seed, zone, werk);
        let hoefe = ladehof::planen(&netz, &feld, &orte);
        orte.extend(hoefe);
        let ortskorb = Verzeichnis::neu(&orte.iter().map(|o| o.kasten()).collect::<Vec<_>>());
        fertig("Häuser");
        melde(0.92, "Felder und Wälder");
        fluren.bestellen(&feld, &wasser, &landschaft, &orte, &netz, werk);
        fertig("Felder");
        melde(1.0, "fertig");
        Landstrich { seed, zone, salz, feld, wasser, landschaft, orte, netz, fluren, ortskorb, zeiten }
    }

    /// the ground without beds and banks: what fields and woods lie on as one sees them from afar
    pub fn offen(&self, x: f32, z: f32) -> f32 {
        let g = self.feld.spline(x, z);
        g + form::fein(x, z, g, self.salz)
    }

    /// the ground without what men did to it
    pub fn roh(&self, x: f32, z: f32) -> f32 {
        let h = self.feld.spline(x, z) + form::fein(x, z, self.feld.spline(x, z), self.salz);
        self.wasser.bett(x, z, h)
    }

    /// the ground: with its river beds and the roads' banks
    pub fn hoehe(&self, x: f32, z: f32) -> f32 {
        let g = self.feld.spline(x, z);
        let h = self.wasser.bett(x, z, g + form::fein(x, z, g, self.salz));
        self.netz.damm(x, z, h)
    }

    /// the height something that flies would touch a thing at: crowns, roofs, the ground, the water
    pub fn hindernis(&self, x: f32, z: f32) -> f32 {
        let h = self.hoehe(x, z);
        let h = self.wasser.spiegel(x, z).map_or(h, |y| y.max(h));
        // (nothing stands on a road)
        if self.netz.nah(x, z, 0.0) < 4.0 {
            return h;
        }
        match self.fluren.decke(x, z) {
            d if d.wald() => h + self.kronen(x, z),
            _ => h + self.dach(x, z),
        }
    }

    /// how high the roof over a place is (0: none)
    pub fn dach(&self, x: f32, z: f32) -> f32 {
        let mut hoch = 0.0f32;
        for &n in self.ortskorb.an(x, z) {
            let o = &self.orte[n as usize];
            for &h in o.haeuser_bei(x, z) {
                for t in o.bestand.teile(&o.bestand.haeuser[h as usize]) {
                    let (u, v) = t.innen(x - o.x, z - o.z);
                    let (a, b) = (2.0 * u / t.breit, 2.0 * v / t.tief);
                    if if t.hat(typen::merkmal::RUND) { a * a + b * b < 1.0 } else { a.abs() < 1.0 && b.abs() < 1.0 } {
                        hoch = hoch.max(t.first());
                    }
                }
            }
        }
        hoch
    }
}

/// how high the wood round the airfields stands (the game's flugplatz.rs KRONEN); elsewhere Landstrich::kronen says it
pub const KRONEN: f32 = 14.0;
