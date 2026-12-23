//! What covers the land between the places.  It lies in parishes (the land of a village, a hamlet, a manor), each with its own way of
//! cutting its fields: a raster of blocks, turned as the road or the slope there runs, tracks between them, each block in strips with
//! their crops.  Woods, meadows, heath and bog are blocks too, so that a wood ends where a field begins; its edge is frayed when one asks
//! (`decke`).  First the blocks and the woods (the forest roads need them), after roads and places the fields and the tracks.

use crate::form::Feld;
use crate::gelaende::{Hoehenstufe, Landschaft};
use crate::geo;
use crate::math::sqrt;
use crate::netz::{Netz, Planer};
use crate::noise::{fbm, floor_i, grad, rand01, sin_cos, smooth, sqrt_fast};
use crate::orte::{Ort, OrtArt};
use crate::rng::Rng;
use crate::typen::*;
use crate::wasser::Wasser;
use crate::{vom_platz, Verzeichnis, Werk, RAND, X0, X1, Z0, Z1};
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// the raster of what covers the ground (m)
pub const JE: f32 = 12.5;

/// a parish
#[derive(Clone, Debug)]
pub struct Gemarkung {
    pub mitte: P,
    pub ecken: Vec<P>,
    /// the way its blocks' long sides run
    pub dreh: P,
    /// a block's sides (m), a strip's width
    pub block: (f32, f32),
    pub streifen: f32,
    pub samen: u32,
    /// what it sows most: a mixture's number
    pub mischung: u8,
}

struct Block {
    ecken: Vec<P>,
    decke: Decke,
    gemarkung: u32,
    wurf: u32,
}

#[derive(Default)]
pub struct Fluren {
    pub gemarkungen: Vec<Gemarkung>,
    bloecke: Vec<Block>,
    pub felder: Vec<Feldstueck>,
    pub punkte: Vec<P>,
    /// the fields by squares of 100 m
    pub korb: Verzeichnis,
    pub pfade: Vec<Pfad>,
    /// the tracks' pieces (track, point) by squares of 100 m
    pub pfadstuecke: Vec<(u32, u32)>,
    pub pfadkorb: Verzeichnis,
    nx: usize,
    nz: usize,
    raster: Vec<u8>,
    salz: u32,
}

fn weit(a: P, b: P) -> f32 {
    sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

impl Fluren {
    /// the parishes, their blocks, what covers each
    pub fn neu(f: &Feld, w: &Wasser, l: &Landschaft, orte: &[Ort], netz: &Planer, salz: u32, werk: &Werk) -> Fluren {
        let mut sitze: Vec<(P, bool)> = orte.iter().filter(|o| o.art != OrtArt::Platz && o.art <= OrtArt::Weiler).map(|o| ((o.x, o.z), true)).collect();
        // ---- between them manors, commons, forests of the state
        let mut rng = Rng::new(((salz as u64) << 20) ^ 0x3F1A_55C7);
        const G: f32 = 1500.0;
        let (gx, gz) = (((X1 - X0 + 2.0 * RAND) / G) as i32 + 1, ((Z1 - Z0 + 2.0 * RAND) / G) as i32 + 1);
        let nr = |p: P| ((floor_i((p.1 - Z0 + RAND) / G).clamp(0, gz - 1)) * gx + floor_i((p.0 - X0 + RAND) / G).clamp(0, gx - 1)) as usize;
        let mut korb: Vec<Vec<u32>> = vec![Vec::new(); (gx * gz) as usize];
        for (i, s) in sitze.iter().enumerate() {
            korb[nr(s.0)].push(i as u32);
        }
        let nah = |korb: &[Vec<u32>], sitze: &[(P, bool)], p: P, r: f32| {
            let (a, b) = (nr(p) as i32 % gx, nr(p) as i32 / gx);
            let q = (r / G) as i32 + 1;
            (b - q..=b + q).any(|j| (a - q..=a + q).any(|i| i >= 0 && j >= 0 && i < gx && j < gz && korb[(j * gx + i) as usize].iter().any(|&s| weit(sitze[s as usize].0, p) < r)))
        };
        for _ in 0..9000 {
            let p = (rng.range_f32(X0 - RAND, X1 + RAND), rng.range_f32(Z0 - RAND, Z1 + RAND));
            if !nah(&korb, &sitze, p, 1450.0 + 500.0 * grad(p.0 / 7000.0, p.1 / 7000.0, salz ^ 0x3B1)) {
                korb[nr(p)].push(sitze.len() as u32);
                sitze.push((p, false));
            }
        }
        // ---- their borders: half way to every neighbour; the way they cut their land
        let n = sitze.len();
        let gemarkungen: Vec<Gemarkung> = werk.alle(n, &|i| {
            let m = sitze[i].0;
            let r = 5200.0;
            let mut p = vec![(m.0 - r, m.1 - r), (m.0 + r, m.1 - r), (m.0 + r, m.1 + r), (m.0 - r, m.1 + r)];
            let (a, b) = (nr(m) as i32 % gx, nr(m) as i32 / gx);
            for j in b - 5..=b + 5 {
                for k in a - 5..=a + 5 {
                    if k < 0 || j < 0 || k >= gx || j >= gz {
                        continue;
                    }
                    for &s in &korb[(j * gx + k) as usize] {
                        if s as usize == i {
                            continue;
                        }
                        let q = sitze[s as usize].0;
                        p = geo::halb(&p, (q.0 - m.0, q.1 - m.1), 0.5 * (q.0 * q.0 + q.1 * q.1 - m.0 * m.0 - m.1 * m.1));
                    }
                }
            }
            let samen = crate::noise::hash2(m.0 as i32, m.1 as i32, salz ^ 0x3C1);
            let mut r = Rng::new(samen as u64 ^ 0x5D1F);
            // (along the road that goes by, else along the slope, else as the country lies)
            let (hx, hz) = (f.spline(m.0 + 250.0, m.1) - f.spline(m.0 - 250.0, m.1), f.spline(m.0, m.1 + 250.0) - f.spline(m.0, m.1 - 250.0));
            let steil = sqrt(hx * hx + hz * hz) / 500.0;
            let dreh = match netz.richtung(m, 900.0) {
                Some(d) if r.chance(0.7) => d,
                _ if steil > 0.03 => { let l = sqrt(hx * hx + hz * hz); (-hz / l, hx / l) }
                _ => { let (s, c) = sin_cos(3.0 * grad(m.0 / 9000.0, m.1 / 9000.0, salz ^ 0x3C2)); (c, s) }
            };
            let g = l.boden(m.0, m.1).guete;
            // (large fields on rich level land, narrow strips where the land was always divided among all heirs)
            let art = r.next_f32();
            let gross = (0.55 + 1.1 * g) * (1.0 - 3.0 * steil.min(0.2));
            let (block, streifen) = if art < 0.16 { ((r.range_f32(300.0, 480.0), r.range_f32(110.0, 190.0)), r.range_f32(16.0, 38.0)) } else if art < 0.62 { ((r.range_f32(280.0, 520.0) * gross.max(0.6), r.range_f32(130.0, 260.0) * gross.max(0.6)), r.range_f32(45.0, 110.0)) } else { ((r.range_f32(420.0, 900.0) * gross.max(0.6), r.range_f32(230.0, 460.0) * gross.max(0.6)), r.range_f32(110.0, 320.0)) };
            Gemarkung { mitte: m, ecken: p, dreh, block, streifen, samen, mischung: (r.next_u64() % 6) as u8 }
        });
        // ---- the blocks
        let nahe = Verzeichnis::neu(&orte.iter().map(|o| { let r = o.radius + 900.0; [o.x - r, o.z - r, o.x + r, o.z + r] }).collect::<Vec<_>>());
        // (rich lowland has its woods too: where the soil alone would leave hardly any, the best of what is there stays wood)
        let mut schwelle = 0.12;
        for s in [0.12f32, 0.04, -0.04, -0.12, -0.20, -0.28] {
            schwelle = s;
            let teile: Vec<(u32, u32)> = werk.alle(n.div_ceil(5), &|i| {
                let g = &gemarkungen[i * 5];
                let v = zerlegen(g);
                let wald = v.iter().filter(|(e, wurf)| bedecken(f, w, l, orte, &nahe, salz, geo::mitte(e), *wurf, s).wald()).map(|(e, _)| geo::flaeche(e).abs()).sum::<f32>();
                ((wald / 1.0e4) as u32, (v.iter().map(|(e, _)| geo::flaeche(e).abs()).sum::<f32>() / 1.0e4) as u32)
            });
            let (wald, alles) = teile.iter().fold((0u64, 1u64), |a, t| (a.0 + t.0 as u64, a.1 + t.1 as u64));
            if wald * 100 > alles * 19 {
                break;
            }
        }
        let bloecke: Vec<Vec<Block>> = werk.alle(n, &|i| {
            let g = &gemarkungen[i];
            let mut v = Vec::new();
            for (ecken, wurf) in zerlegen(g) {
                let m = geo::mitte(&ecken);
                if m.0 < X0 - RAND || m.0 > X1 + RAND || m.1 < Z0 - RAND || m.1 > Z1 + RAND {
                    continue;
                }
                let decke = bedecken(f, w, l, orte, &nahe, salz, m, wurf, schwelle);
                v.push(Block { ecken, decke, gemarkung: i as u32, wurf });
            }
            v
        });
        let bloecke: Vec<Block> = bloecke.into_iter().flatten().collect();
        // ---- the raster
        let (nx, nz) = (((X1 - X0 + 2.0 * RAND) / JE) as usize, ((Z1 - Z0 + 2.0 * RAND) / JE) as usize);
        let raster: Vec<AtomicU8> = (0..nx * nz).map(|_| AtomicU8::new(0)).collect();
        (werk.viele)(bloecke.len().div_ceil(256), &|t| {
            for b in &bloecke[t * 256..((t + 1) * 256).min(bloecke.len())] {
                let k = geo::kasten(&b.ecken);
                let i = |v: f32, o: f32, n: usize| floor_i((v - o + RAND) / JE).clamp(0, n as i32 - 1) as usize;
                for z in i(k[1], Z0, nz)..=i(k[3], Z0, nz) {
                    for x in i(k[0], X0, nx)..=i(k[2], X0, nx) {
                        if geo::drin(&b.ecken, (x as f32 + 0.5) * JE + X0 - RAND, (z as f32 + 0.5) * JE + Z0 - RAND) {
                            raster[z * nx + x].store(b.decke as u8, Relaxed);
                        }
                    }
                }
            }
        });
        Fluren { gemarkungen, bloecke, nx, nz, raster: raster.into_iter().map(|a| a.into_inner()).collect(), salz, ..Fluren::default() }
    }

    /// the coarse cover as the raster has it
    #[inline]
    fn grob(&self, x: f32, z: f32) -> Decke {
        let i = floor_i((x - X0 + RAND) / JE).clamp(0, self.nx as i32 - 1) as usize;
        let k = floor_i((z - Z0 + RAND) / JE).clamp(0, self.nz as i32 - 1) as usize;
        Decke::aus(self.raster[k * self.nx + i])
    }

    /// what covers a place; the woods' edges are frayed
    #[inline]
    pub fn decke(&self, x: f32, z: f32) -> Decke {
        let (a, b) = (grad(x / 37.0, z / 37.0, self.salz ^ 0x3D1), grad(x / 37.0, z / 37.0, self.salz ^ 0x3D2));
        self.grob(x + 13.0 * a, z + 13.0 * b)
    }

    /// after the roads and the places: the fields in their blocks, the tracks between them
    pub fn bestellen(&mut self, f: &Feld, w: &Wasser, l: &Landschaft, orte: &[Ort], netz: &Netz, werk: &Werk) {
        // ---- the places' ground, the water
        let ringe = Ortsraender::neu(orte);
        let raster: Vec<AtomicU8> = core::mem::take(&mut self.raster).into_iter().map(AtomicU8::new).collect();
        for o in orte.iter().filter(|o| o.art != OrtArt::Platz) {
            // (inside its outline nothing is field or wood, even where no plot lies)
            for fl in o.bestand.flaechen.iter().map(|f| &f.ecken).chain(core::iter::once(&o.bestand.umriss)).filter(|e| e.len() > 2) {
                let p: Vec<P> = fl.iter().map(|q| (q.0 + o.x, q.1 + o.z)).collect();
                let k = geo::kasten(&p);
                let i = |v: f32, o: f32, n: usize| floor_i((v - o + RAND) / JE).clamp(0, n as i32 - 1) as usize;
                let vieleck = |x: f32, z: f32| {
                    let mut innen = false;
                    for i in 0..p.len() {
                        let (a, b) = (p[i], p[(i + 1) % p.len()]);
                        if (a.1 <= z) != (b.1 <= z) && x < a.0 + (b.0 - a.0) * (z - a.1) / (b.1 - a.1) {
                            innen = !innen;
                        }
                    }
                    innen
                };
                for z in i(k[1], Z0, self.nz)..=i(k[3], Z0, self.nz) {
                    for x in i(k[0], X0, self.nx)..=i(k[2], X0, self.nx) {
                        if vieleck((x as f32 + 0.5) * JE + X0 - RAND, (z as f32 + 0.5) * JE + Z0 - RAND) {
                            raster[z * self.nx + x].store(Decke::Ort as u8, Relaxed);
                        }
                    }
                }
            }
        }
        let nx = self.nx;
        (werk.viele)(self.nz, &|z| {
            for x in 0..nx {
                let (px, pz) = ((x as f32 + 0.5) * JE + X0 - RAND, (z as f32 + 0.5) * JE + Z0 - RAND);
                if w.nass(px, pz, 0.0) {
                    raster[z * nx + x].store(Decke::Wasser as u8, Relaxed);
                } else if w.wallfuss(px, pz).is_some() {
                    // (grass on dykes and dams: roots would open them)
                    raster[z * nx + x].store(Decke::Wiese as u8, Relaxed);
                }
            }
        });
        self.raster = raster.into_iter().map(|a| a.into_inner()).collect();
        // ---- block by block the fields; parish by parish the tracks
        let ich = &*self;
        let felder: Vec<Vec<(Vec<P>, Frucht, P)>> = werk.alle(ich.bloecke.len(), &|i| ich.felder(&ich.bloecke[i], l, &ringe));
        let wege: Vec<Vec<Pfad>> = werk.alle(ich.gemarkungen.len(), &|i| ich.wege(&ich.gemarkungen[i], f, w, netz, &ringe));
        let mut kaesten = Vec::new();
        for (p, frucht, reihe) in felder.into_iter().flatten() {
            kaesten.push(geo::kasten(&p));
            self.felder.push(Feldstueck { erster: self.punkte.len() as u32, zahl: p.len() as u8, frucht, reihe });
            self.punkte.extend(p);
        }
        self.korb = Verzeichnis::mit(100.0, &kaesten);
        self.pfade = wege.into_iter().flatten().collect();
        let mut kaesten = Vec::new();
        for (n, p) in self.pfade.iter().enumerate() {
            for (i, q) in p.punkte.windows(2).enumerate() {
                self.pfadstuecke.push((n as u32, i as u32 + 1));
                kaesten.push([q[0].0.min(q[1].0) - 6.0, q[0].1.min(q[1].1) - 6.0, q[0].0.max(q[1].0) + 6.0, q[0].1.max(q[1].1) + 6.0]);
            }
        }
        self.pfadkorb = Verzeichnis::mit(100.0, &kaesten);
        self.bloecke = Vec::new();
    }

    pub fn ecken(&self, f: &Feldstueck) -> &[P] {
        &self.punkte[f.erster as usize..f.erster as usize + f.zahl as usize]
    }

    /// the field a place lies in
    pub fn feld(&self, x: f32, z: f32) -> Option<&Feldstueck> {
        self.korb.an(x, z).iter().map(|&n| &self.felder[n as usize]).find(|f| geo::drin(self.ecken(f), x, z))
    }

    /// how far the edge of the nearest track is (f32::MAX: none within some 6 m)
    pub fn pfad(&self, x: f32, z: f32) -> f32 {
        let mut best = f32::MAX;
        for &n in self.pfadkorb.an(x, z) {
            let (p, i) = self.pfadstuecke[n as usize];
            let p = &self.pfade[p as usize];
            let (a, b) = (p.punkte[i as usize - 1], p.punkte[i as usize]);
            best = best.min(sqrt_fast(crate::lot(x, z, a.0, a.1, b.0, b.1)[0]) - p.klasse.halb());
        }
        best
    }

    /// a block in its strips
    fn felder(&self, b: &Block, l: &Landschaft, ringe: &Ortsraender) -> Vec<(Vec<P>, Frucht, P)> {
        let g = &self.gemarkungen[b.gemarkung as usize];
        let mut out = Vec::new();
        let m = geo::mitte(&b.ecken);
        let mut r = Rng::new(b.wurf as u64 ^ 0x77AA_1290);
        let eins = match b.decke {
            Decke::Feld => None,
            Decke::Wiese => Some(match r.next_f32() { v if v < 0.45 => Frucht::Wiese, v if v < 0.75 => Frucht::Weide, v if v < 0.93 => Frucht::Heu, _ => Frucht::Obstwiese }),
            Decke::Heide => Some(Frucht::Heide),
            Decke::Moor => Some(Frucht::Moor),
            Decke::Kahlschlag => Some(Frucht::Brache),
            _ => return out,
        };
        let ganz = geo::schmaler(&b.ecken, 2.6);
        if ganz.len() < 3 || geo::flaeche(&ganz).abs() < 500.0 {
            return out;
        }
        if let Some(frucht) = eins {
            if let Some(p) = ringe.davor(ganz) {
                out.push((p, frucht, g.dreh));
            }
            return out;
        }
        // (the strips lie across the block's long side, their rows run along them)
        let (lang, quer) = (g.dreh, (-g.dreh.1, g.dreh.0));
        let rand = |n: P| ganz.iter().map(|p| p.0 * n.0 + p.1 * n.1).fold((f32::MAX, f32::MIN), |s, v| (s.0.min(v), s.1.max(v)));
        let laengs = r.chance(0.45);
        let (ueber, reihe) = if laengs { (quer, lang) } else { (lang, quer) };
        let (lo, hi) = rand(ueber);
        let n = (((hi - lo) / g.streifen + 0.5) as i32).clamp(1, 24);
        let gut = l.boden(m.0, m.1).guete;
        let mut von = lo;
        let mut vorher = None;
        for i in 0..n {
            let bis = if i + 1 == n { hi } else { lo + (hi - lo) * (i as f32 + 0.72 + 0.56 * r.next_f32()) / n as f32 };
            let mut p = geo::halb(&geo::halb(&ganz, ueber, bis - if i + 1 == n { 0.0 } else { 0.25 }), (-ueber.0, -ueber.1), -von);
            von = bis;
            let mut frucht = saat(g.mischung, gut, &mut r);
            if Some(frucht) == vorher {
                frucht = saat(g.mischung, gut, &mut r);
            }
            vorher = Some(frucht);
            if p.len() >= 3 && geo::flaeche(&p).abs() > 200.0 {
                p.truncate(12);
                if let Some(p) = ringe.davor(p) {
                    out.push((p, frucht, reihe));
                }
            }
        }
        out
    }

    /// the tracks along the lines of a parish's raster, where they lead through open land; through a wood rides
    fn wege(&self, g: &Gemarkung, f: &Feld, w: &Wasser, netz: &Netz, ringe: &Ortsraender) -> Vec<Pfad> {
        let mut out = Vec::new();
        let (lang, quer) = (g.dreh, (-g.dreh.1, g.dreh.0));
        let mut linie = |a: P, b: P, chance_wald: f32, wurf: u32| {
            let l = weit(a, b);
            let n = (l / 18.0) as usize + 1;
            let schneise = crate::noise::unit(wurf, 1) < chance_wald;
            let mut teil: Vec<P> = Vec::new();
            let mut im_wald = false;
            let mut ab = |teil: &mut Vec<P>, wald: bool| {
                if teil.len() > 3 {
                    out.push(Pfad { klasse: if wald { Klasse::Waldweg } else { Klasse::Feldweg }, punkte: core::mem::take(teil) });
                }
                teil.clear();
            };
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let (x, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                // (not ruled with a ruler)
                let p = (x + 3.0 * grad(x / 90.0, z / 90.0, self.salz ^ 0x3E1), z + 3.0 * grad(x / 90.0, z / 90.0, self.salz ^ 0x3E2));
                let d = self.grob(p.0, p.1);
                let wald = d.wald();
                let da = p.0 > X0 - RAND && p.0 < X1 + RAND && p.1 > Z0 - RAND && p.1 < Z1 + RAND && vom_platz(p.0, p.1) > 2300.0 && match d {
                    Decke::Wasser | Decke::Moor | Decke::Ort | Decke::Fels => false,
                    _ if wald => schneise && f.neigung(p.0, p.1, 25.0) < 0.13,
                    _ => f.neigung(p.0, p.1, 25.0) < 0.2,
                } && !ringe.drin(p) && !w.fluss(p.0, p.1).is_some_and(|q| q[0] < 2.0 && q[2] > 1.2);
                if !da || wald != im_wald {
                    if da && !teil.is_empty() {
                        teil.push(p);
                    }
                    ab(&mut teil, im_wald);
                }
                im_wald = wald;
                if da {
                    teil.push(p);
                }
            }
            ab(&mut teil, im_wald);
        };
        let (zeilen, spalten) = linien(g);
        for (nr, (n, d, ende)) in zeilen.iter().map(|v| (quer, *v, lang)).chain(spalten.iter().map(|v| (lang, *v, quer))).enumerate() {
            // (where the line enters the parish and leaves it)
            let mut s: Vec<f32> = Vec::new();
            let p = &g.ecken;
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                let (da, db) = (n.0 * a.0 + n.1 * a.1 - d, n.0 * b.0 + n.1 * b.1 - d);
                if (da < 0.0) != (db < 0.0) {
                    let t = da / (da - db);
                    let q = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    s.push(q.0 * ende.0 + q.1 * ende.1);
                }
            }
            if s.len() < 2 {
                continue;
            }
            let (lo, hi) = s.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
            let wurf = crate::noise::hash2(nr as i32, 7, g.samen ^ 0x3F1);
            // (every row has a track, of the lines across every second one)
            if nr >= zeilen.len() && wurf & 1 == 0 {
                continue;
            }
            let o = |v: f32| (n.0 * d + ende.0 * v, n.1 * d + ende.1 * v);
            linie(o(lo), o(hi), if nr < zeilen.len() { 0.55 } else { 0.25 }, wurf);
        }
        // (along the parish's border, on one side of it only: the one with the smaller number would do; the hash of the edge decides)
        for i in 0..g.ecken.len() {
            let (a, b) = (g.ecken[i], g.ecken[(i + 1) % g.ecken.len()]);
            let m = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
            let h = crate::noise::hash2((m.0 / 4.0) as i32, (m.1 / 4.0) as i32, self.salz ^ 0x3F2);
            let seite = (b.1 - a.1) > 0.0 || (b.1 - a.1) == 0.0 && b.0 > a.0;
            if seite && h % 100 < 55 {
                linie(a, b, 0.4, h);
            }
        }
        let _ = netz;
        out
    }
}

/// how far the places are built up: their outlines on the region's ground
struct Ortsraender {
    korb: Verzeichnis,
    ringe: Vec<Vec<P>>,
}

impl Ortsraender {
    fn neu(orte: &[Ort]) -> Ortsraender {
        let ringe: Vec<Vec<P>> = orte.iter().filter(|o| o.bestand.umriss.len() > 2).map(|o| o.bestand.umriss.iter().map(|p| (p.0 + o.x, p.1 + o.z)).collect()).collect();
        Ortsraender { korb: Verzeichnis::neu(&ringe.iter().map(|r| geo::kasten(r)).collect::<Vec<_>>()), ringe }
    }

    fn drin(&self, p: P) -> bool {
        self.korb.an(p.0, p.1).iter().any(|&n| crate::siedlung::geo::drin(&self.ringe[n as usize], p))
    }

    /// what of a field lies before the houses: cut along the outline's edge where it reaches in deepest, some times over
    fn davor(&self, mut p: Vec<P>) -> Option<Vec<P>> {
        let k = geo::kasten(&p);
        let m = ((k[0] + k[2]) * 0.5, (k[1] + k[3]) * 0.5);
        let mut nahe: Vec<u32> = Vec::new();
        for q in p.iter().copied().chain([m, (k[0], k[1]), (k[2], k[1]), (k[0], k[3]), (k[2], k[3])]) {
            for &n in self.korb.an(q.0, q.1) {
                if !nahe.contains(&n) {
                    nahe.push(n);
                }
            }
        }
        for n in nahe {
            let ring = &self.ringe[n as usize];
            for runde in 0..6 {
                // (its corners, points along its sides, its middle; the outline's own corners inside it)
                let mut tief = (1.0f32, (0.0f32, 0.0f32), 0.0f32);
                let mut pruefen = |q: P| {
                    let mut nah = (f32::MAX, 0usize);
                    for i in 0..ring.len() {
                        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                        let d = crate::lot(q.0, q.1, a.0, a.1, b.0, b.1)[0];
                        if d < nah.0 {
                            nah = (d, i);
                        }
                    }
                    let (a, b) = (ring[nah.1], ring[(nah.1 + 1) % ring.len()]);
                    let l = weit(a, b).max(0.01);
                    // (the outline is positive: its inside lies to the left; the side before it is where n . p is larger)
                    let aus = ((b.1 - a.1) / l, -(b.0 - a.0) / l);
                    let t = sqrt_fast(nah.0) + 0.01;
                    if t > tief.0 {
                        tief = (t, aus, aus.0 * a.0 + aus.1 * a.1);
                    }
                };
                for i in 0..p.len() {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    let n = (weit(a, b) / 14.0) as usize + 1;
                    for j in 0..n {
                        let t = j as f32 / n as f32;
                        let q = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                        if crate::siedlung::geo::drin(ring, q) {
                            pruefen(q);
                        }
                    }
                }
                let mitte = geo::mitte(&p);
                if crate::siedlung::geo::drin(ring, mitte) {
                    pruefen(mitte);
                }
                if tief.0 <= 1.0 {
                    // (a corner of the outline that reaches into it from outside: cut there, square to the way to its middle)
                    let Some(q) = ring.iter().copied().find(|q| geo::drin(&p, q.0, q.1)) else { break };
                    let l = weit(q, mitte).max(0.01);
                    let aus = ((mitte.0 - q.0) / l, (mitte.1 - q.1) / l);
                    tief = (2.0, aus, aus.0 * q.0 + aus.1 * q.1);
                }
                if runde == 5 {
                    return None;
                }
                p = geo::halb(&p, (-tief.1.0, -tief.1.1), -(tief.2 + 2.5));
                if p.len() < 3 || geo::flaeche(&p).abs() < 250.0 {
                    return None;
                }
            }
        }
        p.truncate(14);
        Some(p)
    }
}

/// the lines of a parish's raster: across `dreh` (rows), along it (columns), as distances from the origin
fn linien(g: &Gemarkung) -> (Vec<f32>, Vec<f32>) {
    let (lang, quer) = (g.dreh, (-g.dreh.1, g.dreh.0));
    let mut r = Rng::new(g.samen as u64 ^ 0x1B2C_90AF);
    let mut eine = |n: P, je: f32| {
        let (lo, hi) = g.ecken.iter().map(|p| p.0 * n.0 + p.1 * n.1).fold((f32::MAX, f32::MIN), |s, v| (s.0.min(v), s.1.max(v)));
        let mut v = Vec::new();
        let mut d = lo + je * r.range_f32(0.2, 1.0);
        while d < hi - 25.0 {
            v.push(d);
            d += je * r.range_f32(0.68, 1.34);
        }
        v
    };
    (eine(quer, g.block.1), eine(lang, g.block.0))
}

/// a parish's blocks, each with a number of its own
fn zerlegen(g: &Gemarkung) -> Vec<(Vec<P>, u32)> {
    let (lang, quer) = (g.dreh, (-g.dreh.1, g.dreh.0));
    let (zeilen, spalten) = linien(g);
    let mut out = Vec::new();
    let mut rest = g.ecken.clone();
    for (i, z) in zeilen.iter().copied().chain(core::iter::once(f32::MAX)).enumerate() {
        let reihe = if z < f32::MAX { geo::halb(&rest, quer, z) } else { rest.clone() };
        if z < f32::MAX {
            rest = geo::halb(&rest, (-quer.0, -quer.1), -z);
        }
        let mut r = reihe;
        for (k, s) in spalten.iter().copied().chain(core::iter::once(f32::MAX)).enumerate() {
            // (the columns of a row stand a little beside those of the next)
            let s = if s < f32::MAX { s + 0.22 * g.block.0 * (rand01(i as i32, k as i32, g.samen) - 0.5) * if g.streifen > 60.0 { 1.0 } else { 0.3 } } else { s };
            let b = if s < f32::MAX { geo::halb(&r, lang, s) } else { r.clone() };
            if s < f32::MAX {
                r = geo::halb(&r, (-lang.0, -lang.1), -s);
            }
            if b.len() >= 3 && geo::flaeche(&b).abs() > 900.0 {
                out.push((b, crate::noise::hash2(i as i32, k as i32, g.samen ^ 0x3A7)));
            }
            if r.len() < 3 {
                break;
            }
        }
        if rest.len() < 3 {
            break;
        }
    }
    out
}

/// what a block is: by slope, height, soil, wet, how near a place or a river is
#[allow(clippy::too_many_arguments)]
fn bedecken(f: &Feld, w: &Wasser, l: &Landschaft, orte: &[Ort], nahe: &Verzeichnis, salz: u32, m: P, wurf: u32, schwelle: f32) -> Decke {
    let (x, z) = m;
    let los = crate::noise::unit(wurf, 0);
    if vom_platz(x, z) < 2500.0 {
        return Decke::Nadelwald;
    }
    let mut nah = f32::MAX;
    for &n in nahe.an(x, z) {
        let o = &orte[n as usize];
        if o.art != OrtArt::Platz {
            nah = nah.min(weit((o.x, o.z), m) - o.gebaut());
        }
    }
    let h = f.spline(x, z);
    let steil = f.neigung(x, z, 90.0);
    let fluss = w.fluss(x, z);
    let aue = fluss.map_or(f32::MAX, |q| q[0]);
    let see = w.see(x, z).map_or(f32::MAX, |s| s.0);
    let boden = l.boden(x, z);
    let g = boden.guete;
    let wurf2 = crate::noise::unit(wurf, 2);
    // ---- where nothing grows: walls, the heights above the trees
    if steil > 0.95 || boden.stufe == Hoehenstufe::Fels && (steil > 0.38 || h > 1620.0 + 120.0 * grad(x / 1100.0, z / 1100.0, salz ^ 0x385)) {
        return Decke::Fels;
    }
    if boden.stufe >= Hoehenstufe::Almen && boden.wald < 0.35 + 0.3 * los {
        return if steil > 0.62 { Decke::Fels } else { Decke::Wiese };
    }
    // ---- the bogs, the heath (part of both is wood)
    if boden.moor > 0.42 && nah > 60.0 {
        return if wurf2 < 0.24 { if los < 0.5 { Decke::Laubwald } else { Decke::Nadelwald } } else if boden.moor < 0.62 && los < 0.5 { Decke::Wiese } else { Decke::Moor };
    }
    // ---- the woods: where men took nothing for their fields (what the land offers), in large pieces; they leave the villages room
    let arm = fbm(x / 5600.0, z / 5600.0, salz ^ 0x386, 3);
    let mut wald = 1.15 * (boden.wald - 0.40) + 0.80 * arm + 0.27 * grad(x / 1500.0, z / 1500.0, salz ^ 0x387) + 1.6 * (steil - 0.10).max(0.0) + 0.14 * (los - 0.5);
    let platz = 420.0 + 1.3 * (h - 90.0).clamp(0.0, 300.0);
    wald -= 0.80 * (1.0 - smooth(40.0, platz, nah.min(1.0e6)));
    wald -= 0.35 * (1.0 - smooth(30.0, 170.0, aue.min(1.0e6)));
    // (and a copse here and there in the fields)
    if (wald > schwelle || wurf2 < 0.017 && nah > 260.0) && (nah > 120.0 || steil > 0.3) {
        // (on dunes heath between the pines)
        if boden.heide > 0.45 && grad(x / 2100.0, z / 2100.0, salz ^ 0x38A) > 0.12 {
            return Decke::Heide;
        }
        if wurf2 > 0.965 && steil < 0.5 {
            return Decke::Kahlschlag;
        }
        let nadel = 0.45 * fbm(x / 3600.0, z / 3600.0, salz ^ 0x388, 2) + 0.0013 * (h - 260.0).clamp(-160.0, 420.0) + 0.45 * (0.42 - g) + 0.35 * boden.heide + 0.16 * (wurf2 - 0.5);
        return if nadel > 0.10 { Decke::Nadelwald } else if nadel > -0.05 { Decke::Mischwald } else { Decke::Laubwald };
    }
    if see < 130.0 {
        return if los < 0.4 { Decke::Laubwald } else { Decke::Wiese };
    }
    if boden.heide > 0.40 && nah > 260.0 && grad(x / 3300.0, z / 3300.0, salz ^ 0x38A) > -0.05 {
        return Decke::Heide;
    }
    if aue < 150.0 && los < 0.85 || steil > 0.10 || nah < 90.0 && los < 0.7 {
        return Decke::Wiese;
    }
    // (more grass where it is high or wet)
    if los < 0.10 + 0.0012 * (h - 120.0).clamp(0.0, 640.0) + 0.16 * (0.5 - g).max(0.0) + 0.7 * (boden.naesse - 0.45).max(0.0) { Decke::Wiese } else { Decke::Feld }
}

/// a crop out of a parish's mixture
fn saat(mischung: u8, g: f32, r: &mut Rng) -> Frucht {
    use Frucht as F;
    let v = r.next_f32();
    let liste: &[(f32, F)] = match mischung {
        0 => &[(0.34, F::Weizen), (0.18, F::Gerste), (0.16, F::Mais), (0.12, F::Raps), (0.08, F::Rueben), (0.08, F::Stoppel), (0.04, F::Acker)],
        1 => &[(0.26, F::Roggen), (0.16, F::Hafer), (0.16, F::Kartoffeln), (0.18, F::Mais), (0.10, F::Klee), (0.08, F::Acker), (0.06, F::Brache)],
        2 => &[(0.30, F::Mais), (0.24, F::Weizen), (0.14, F::Klee), (0.12, F::Wiese), (0.10, F::Stoppel), (0.10, F::Acker)],
        3 => &[(0.28, F::Weizen), (0.22, F::Rueben), (0.16, F::Raps), (0.12, F::Gerste), (0.10, F::Sonnenblumen), (0.12, F::Acker)],
        4 => &[(0.24, F::Gerste), (0.20, F::Raps), (0.16, F::Weizen), (0.12, F::Sonnenblumen), (0.10, F::Hafer), (0.10, F::Stoppel), (0.08, F::Brache)],
        _ => &[(0.18, F::Weizen), (0.14, F::Kartoffeln), (0.12, F::Kohl), (0.12, F::Mais), (0.10, F::Roggen), (0.08, F::Spargel), (0.08, F::Rueben), (0.08, F::Klee), (0.10, F::Acker)],
    };
    let mut summe = 0.0;
    for &(p, f) in liste {
        summe += p;
        if v < summe {
            // (sugar beet and wheat want good soil)
            return if g < 0.25 && matches!(f, F::Rueben | F::Weizen) { F::Roggen } else { f };
        }
    }
    F::Weizen
}
