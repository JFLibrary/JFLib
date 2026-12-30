// bild_land/karte/malen -- a tile of the land's map (render3d's GroundMap): from the same data the near meshes are made of, whatever its texels' size,
// 6 cm or 64 m.  Everything is painted one over the other, as it lies on the land:
//
//   grund      grass, heath, moor, rock; the fields with their crops, their tractors' ways
//   wald       near by the floor of the woods, from the air their crowns, tree by tree (up to 2 m a texel), then stand by stand
//   wasser     shores, beds; from the air the water
//   orte       a place's grounds; pfade, wege, bahn: tracks, roads and streets with their sides and lines, the railway
//   haeuser    from the air roofs and the trees of the places; near by nothing grows under them (garten.rs)
//   form       which way each place faces: the ground's slope and what stands on it
//
// Each thing covers a texel by its share of it (pinsel.rs), waves finer than a texel are left out, and what a level leaves out it keeps in the mean: so
// all levels have one colour at a place.

use alloc::vec::Vec;

use game2_core::flugplatz::{self, FLUR_AB};
use game2_core::munster::{self, stufe};
use landstrich::baeume::{Alter, Bestaende, Waldboden, Wuchs};
use landstrich::landschaft::Gestein;
use landstrich::noise::{floor_i, grad, hash2, smooth, sqrt_fast, unit};
use landstrich::seen::Seeart;
use landstrich::typen::{merkmal, Dachform, Decke, Feldstueck, Frucht, Grund, Klasse};
use landstrich::wasser::Ufer;
use landstrich::wege::{Art, Kante};
use render3d::{GroundTexels, GroundTile, GROUND_KINDS, GROUND_TILE};

use super::belaege;
use super::farben::{self, krone, kronenradius, Toene, DUNKEL};
use super::garten;
use super::heide::Heide;
use super::pinsel::{lin, linie, linien, mal, misch, Blatt, Farbe, Was, N, P, RAND};
use crate::bild_land::grund::*;
use crate::bild_land::haeuser::{self, stoffe as hs};
use crate::bild_land::wege::stoffe as ws;
use crate::bild_land::{boden, felder, vorwald, Welt, X0, X1, Z0, Z1};

/// the materials' numbers (stoffe.rs has their textures in this order)
pub const S_WIESE: u8 = 1;
pub const S_RASEN: u8 = 2;
pub const S_ERDE: u8 = 3;
pub const S_ACKER: u8 = 4;
/// the soil under a crop: near by one sees it, from afar the crop
pub const S_FRUCHT: u8 = 5;
pub const S_STOPPEL: u8 = 6;
pub const S_SAND: u8 = 7;
pub const S_KIES: u8 = 8;
pub const S_LAUB: u8 = 9;
pub const S_NADELN: u8 = 10;
pub const S_FELS: u8 = 11;
pub const S_ASPHALT: u8 = 12;
pub const S_PFLASTER: u8 = 13;
pub const S_BETON: u8 = 14;
pub const S_MOOR: u8 = 15;

/// from this texel on one sees woods from above, crown by crown; from the second on stand by stand
const KRONEN_AB: f32 = 0.75;
const BESTAND_AB: f32 = 3.0;
/// from this texel on the water's face is painted, not its bed
const WASSER_AB: f32 = 1.5;

/// so much grass lies between a road's side and a field (m)
const SAUM: f32 = 1.2;

/// from this texel on an airfield's own woods are on the map
const PLATZ_KARTE: f32 = 0.4;

/// a tile ready to be packed
pub struct Bild {
    pub farbe: Vec<[f32; 4]>,
    pub form: Vec<[f32; 4]>,
    pub was: Vec<[u8; 4]>,
}

impl Bild {
    pub fn packen(&self, arten: bool, bloecke: bool) -> GroundTile {
        GroundTile::pack(&GroundTexels { color: &self.farbe, shape: &self.form, what: arten.then_some(&self.was) }, bloecke)
    }
}

fn reihe(r: P) -> u8 {
    let w = physics::math::atan2(r.1 as f64, r.0 as f64) / core::f64::consts::PI;
    ((w - crate::bild_land::wege::floor(w)) * 256.0) as i32 as u8
}

/// scorched leaves against green ones (as ../baeume has them near by)
const VERSENGT: Farbe = [2.05, 0.98, 0.66];

struct Maler<'a> {
    w: &'a Welt,
    t: &'a Toene,
    b: Blatt,
    /// waves of 3, 8, 31, 130, 700 m over all of it
    r3: Vec<f32>,
    r8: Vec<f32>,
    r31: Vec<f32>,
    r130: Vec<f32>,
    r700: Vec<f32>,
    decke: Vec<Decke>,
    /// (where a wood's crowns are painted) the floor's texels stay as they were
    nur_platz: bool,
    /// (while a field is painted) which of its beds a texel lies in
    kopf: Vec<u32>,
    /// `--flecken`: lawns with bare blotches, to see the check fail (t_innen.rs)
    flecken: bool,
}

/// tile (i, k) of a level whose texels are `je` m
pub fn malen(w: &Welt, t: &Toene, je: f64, kachel: [i64; 2]) -> Bild {
    let seite = GROUND_TILE as f64 * je;
    let ecke = [kachel[0] as f64 * seite - RAND as f64 * je, kachel[1] as f64 * seite - RAND as f64 * je];
    let b = Blatt::neu(ecke, je as f32);
    let k = b.kasten(0.0);
    let s = w.l.salz;
    let mut m = Maler { r3: b.wellen(3.1, s ^ 0x6A1), r8: b.wellen(8.3, s ^ 0x6A2), r31: b.wellen(31.0, s ^ 0x6A3), r130: b.wellen(130.0, s ^ 0x6A4), r700: b.wellen(700.0, s ^ 0x6A5), w, t, b, decke: Vec::new(), nur_platz: false, kopf: alloc::vec![0; N * N], flecken: crate::flag("--flecken") };
    let aussen = |k: [f32; 4]| k[2] as f64 <= X0 || k[0] as f64 >= X1 || k[3] as f64 <= Z0 || k[1] as f64 >= Z1;
    // (on an airfield's own map nothing is painted: it has its own ground)
    let platz = flugplatz::platz(0.5 * (k[0] + k[2]) as f64) as f32;
    m.nur_platz = w.platz.is_none() && (je as f32) < PLATZ_KARTE && k[0] - platz > -(FLUR_AB as f32) + 30.0 && k[2] - platz < FLUR_AB as f32 - 30.0 && k[1] > -(FLUR_AB as f32) + 30.0 && k[3] < FLUR_AB as f32 - 30.0;
    if !m.nur_platz {
        if !aussen(k) {
            m.grund();
            m.felder();
            m.wald();
            m.wasser(false);
            m.orte();
            // (a place's ponds after its grounds: they lie in them)
            m.wasser(true);
            m.pfade();
            m.wege();
            m.bahn();
            m.unter_haeusern();
            super::truemmer::schutt(w, &mut m.b);
            m.haeuser();
        }
        m.draussen();
        m.platz();
    }
    m.fertig()
}

/// a piece of an edge of the net of ways (Landstrich::wege) in a tile: its ends (m from the tile's corner), how far along the edge both are
struct Strecke<'a> {
    k: &'a Kante,
    a: P,
    b: P,
    s: [f32; 2],
}

/// so far from an airfield's middle its own trees stand
const PLATZWALD: f64 = landstrich::baeume::PLATZ_AB as f64;

/// beyond the region's edge: green country without end, woods and meadows.  How much of a place is wood (0 .. 1), how far outside it lies (m)
pub fn aussen(salz: u32, x: f32, z: f32) -> Option<(f32, f32)> {
    let d = (X0 as f32 - x).max(x - X1 as f32).max(Z0 as f32 - z).max(z - Z1 as f32);
    if d <= 0.0 {
        return None;
    }
    let g = grad(x / 5200.0, z / 5200.0, salz ^ 0x7F1) + 0.50 * grad(x / 1900.0, z / 1900.0, salz ^ 0x7F2) + 0.26 * grad(x / 610.0, z / 610.0, salz ^ 0x7F3) + 0.10 * grad(x / 190.0, z / 190.0, salz ^ 0x7F4);
    // (the hills far out are all wood)
    Some((smooth(0.17, 0.21, g + smooth(90.0, 260.0, crate::bild_land::kamm(salz, x as f64, z as f64))), d))
}

/// a soil's bare colour by what it came from (sRGB)
fn boden_farbe(g: Gestein) -> [f64; 3] {
    match g {
        Gestein::Loess => [0.55, 0.44, 0.31],
        Gestein::Sand => [0.60, 0.52, 0.39],
        Gestein::Kalk => [0.60, 0.53, 0.43],
        Gestein::Ton => [0.46, 0.38, 0.30],
        Gestein::Sandstein => [0.55, 0.40, 0.31],
        Gestein::Basalt => [0.38, 0.33, 0.28],
        Gestein::Schwemmland => [0.44, 0.37, 0.28],
        _ => [0.50, 0.42, 0.33],
    }
}

impl<'a> Maler<'a> {
    #[inline]
    fn setzen(&mut self, i: usize, c: Farbe, a: f32, w: Was) {
        self.b.mische(i, c, a);
        if a > 0.5 {
            self.b.was[i] = w;
        }
    }

    // ---------------------------------------------------------------- the open ground

    fn grund(&mut self) {
        let l = self.w.l;
        let gras = [lin([0.415, 0.490, 0.270]), lin([0.485, 0.520, 0.305]), lin([0.370, 0.450, 0.230])];
        let matte = [lin([0.445, 0.460, 0.290]), lin([0.385, 0.435, 0.235])];
        // (what the rock is, how steep it is, how high it lies: at some points of the tile, between them it runs from one to the other; its neighbour has the same at
        // the edge between them.  One stone a tile, and the mountains were a chequerboard)
        const G: usize = 8;
        let mut stein: Vec<(Farbe, f32, f32)> = Vec::new();
        for k in 0..=G {
            for j in 0..=G {
                let m = self.b.ort((RAND + k * (N - 2 * RAND) / G) * N + RAND + j * (N - 2 * RAND) / G);
                let hoch = l.feld.spline(m.0, m.1);
                // (only where there is rock at all: a soil takes its time)
                let c = if hoch > 700.0 || l.fluren.decke(m.0, m.1) == Decke::Fels {
                    match l.landschaft.boden(m.0, m.1).gestein { Gestein::Kalk => [0.60, 0.59, 0.55], Gestein::Sandstein => [0.56, 0.43, 0.34], Gestein::Schiefer => [0.38, 0.39, 0.40], Gestein::Basalt => [0.32, 0.31, 0.30], _ => [0.50, 0.49, 0.46] }
                } else {
                    [0.50, 0.49, 0.46]
                };
                stein.push((lin(c), l.feld.neigung(m.0, m.1, 15.0), hoch));
            }
        }
        let zwischen = |i: usize| -> (Farbe, f32, f32) {
            let q = |n: usize| (n as f32 - RAND as f32).max(0.0) * G as f32 / (N - 2 * RAND) as f32;
            let (u, v) = (q(i % N), q(i / N));
            let (j, k) = ((u as usize).min(G - 1), (v as usize).min(G - 1));
            let (s, t) = (u - j as f32, v - k as f32);
            let e = |a: usize, b: usize| &stein[b * (G + 1) + a];
            let (p, q) = ((e(j, k), e(j + 1, k)), (e(j, k + 1), e(j + 1, k + 1)));
            let m = |a: f32, b: f32, t: f32| a + (b - a) * t;
            (misch(misch(p.0 .0, p.1 .0, s), misch(q.0 .0, q.1 .0, s), t), m(m(p.0 .1, p.1 .1, s), m(q.0 .1, q.1 .1, s), t), m(m(p.0 .2, p.1 .2, s), m(q.0 .2, q.1 .2, s), t))
        };
        let heide = Heide::neu(l.salz, self.b.je);
        let mut v = Vec::with_capacity(N * N);
        for i in 0..N * N {
            let (x, z) = self.b.ort(i);
            let (a, b, c, e) = (self.r8[i], self.r31[i], self.r130[i], self.r3[i]);
            // (a wood's floor does not end along a line: it frays over a step or two)
            let d = if self.b.je < 3.0 { l.fluren.decke(x + 1.1 * e + 1.3 * a, z + 1.1 * e - 1.3 * a) } else { l.fluren.decke(x, z) };
            v.push(d);
            let korn = self.b.korn(i, 0x6A6) - 0.5;
            // ---- heath and bog: they run out into the grass about them, tuft by tuft
            let wild = if matches!(d, Decke::Heide | Decke::Moor | Decke::Wiese | Decke::Feld | Decke::Fels) { l.fluren.decke(x + 11.0 * b + 5.0 * a + 2.5 * e + 3.0 * korn, z - 11.0 * b + 5.0 * a - 2.5 * e + 3.0 * (self.b.korn(i, 0x6A7) - 0.5)) } else { d };
            if wild == Decke::Heide || d == Decke::Heide && wild.wald() {
                let (c, w) = heide.an(x, z, e, a, korn);
                self.b.farbe[i] = c;
                self.b.was[i] = w;
                self.b.hoch[i] = 0.25;
                continue;
            }
            if wild == Decke::Moor || d == Decke::Moor && wild.wald() {
                let (c, w, nass) = self.moor(i, korn);
                self.b.farbe[i] = c;
                self.b.was[i] = w;
                self.b.nass[i] = nass;
                continue;
            }
            // (so does the turf of the heights into the stones)
            let d = if matches!(d, Decke::Wiese | Decke::Fels) && matches!(wild, Decke::Wiese | Decke::Fels) { wild } else { d };
            let hell = 1.0 + 0.10 * a + 0.10 * b + 0.06 * c + 0.07 * e + 0.05 * korn;
            // (between dry and lush: broad swathes first, or the whole country has the same spots)
            let t = 0.95 * self.r700[i] + 0.40 * c + 0.40 * b;
            let f = misch(gras[0], if t > 0.0 { gras[1] } else { gras[2] }, t.abs().min(1.0));
            // (up there it is short and tawny)
            let (stein_da, steil, hoch) = if matches!(d, Decke::Fels | Decke::Wiese) { zwischen(i) } else { ([0.0; 3], 0.0, 0.0) };
            let turf = misch(matte[0], matte[1], smooth(-0.5, 0.5, b + 0.5 * c));
            let f = misch(f, turf, 0.85 * smooth(950.0, 1400.0, hoch));
            let (c, w) = match d {
                Decke::Fels => {
                    // (turf in every hollow that holds some earth, the more the flatter it is; it thins out into the stones)
                    let gruen = smooth(-0.10, 0.85, 0.42 * c + 0.40 * b + 0.30 * a + 0.16 * e + 0.55 * (1.0 - smooth(0.12, 0.50, steil)));
                    let stein = mal(stein_da, 1.0 + 0.10 * a + 0.12 * e + 0.10 * b + 0.10 * c + 0.05 * korn);
                    let c = misch(stein, mal(turf, hell), 0.92 * gruen);
                    (c, if gruen > 0.5 { Was { stoff: S_WIESE, kraut: W_ALM, dicht: (90.0 + 140.0 * gruen) as u8, reihe: 0 } } else { Was { stoff: S_FELS, kraut: W_FELS, dicht: 120, reihe: 0 } })
                }
                Decke::Kahlschlag => {
                    // (felled last winter it is half earth and brushwood; a planted piece and a storm's have grass all over by now)
                    let kahl = if l.fluren.lichtung(x, z).is_some_and(|q| q.art == landstrich::lichtungen::Lichtart::Kahlschlag) { 0.30 } else { 0.72 };
                    if e + a + 0.5 * b > kahl { (mal(lin([0.42, 0.365, 0.255]), hell), Was { stoff: S_ERDE, kraut: W_BRACHE, dicht: 200, reihe: 0 }) } else { (mal(lin([0.40, 0.43, 0.235]), hell), Was { stoff: S_WIESE, kraut: W_BRACHE, dicht: 230, reihe: 0 }) }
                }
                _ => (mal(f, hell), Was { stoff: S_WIESE, kraut: if hoch > 1150.0 + 40.0 * b { W_ALM } else { W_RAIN }, dicht: 255, reihe: 0 }),
            };
            self.b.farbe[i] = c;
            self.b.was[i] = w;
        }
        self.decke = v;
    }

    /// a bog: cushions of heather and sedge, moss, between them dark pools.  The pools lie together where it is wettest; dry heather, pale grass and green
    /// moss take turns in broad swathes, and towards the fields it is a wet meadow: no cloth with a cut edge, seen from the air
    fn moor(&self, i: usize, korn: f32) -> (Farbe, Was, f32) {
        let (r3, r8, r31, r130) = (self.r3[i], self.r8[i], self.r31[i], self.r130[i]);
        let q = self.b.ort(i);
        let hell = 1.0 + 0.10 * r31 + 0.13 * r130 + 0.09 * r8 + 0.07 * r3 + 0.05 * korn;
        let salz = self.w.l.salz;
        let naesse = smooth(-0.15, 0.55, 0.9 * r130 + 0.6 * self.r700[i] + 0.25 * r31);
        let k = 0.5 + 0.7 * grad(q.0 / 17.0, q.1 / 17.0, salz ^ 0x6B6) + 0.10 * r3;
        // (how much of it is another kind of ground 32 m from here)
        let rand = [(32.0f32, 0.0f32), (-32.0, 0.0), (0.0, 32.0), (0.0, -32.0)].iter().filter(|d| matches!(self.w.l.fluren.decke(q.0 + d.0 + 9.0 * r31, q.1 + d.1 + 9.0 * r8), Decke::Feld | Decke::Wiese)).count() as f32 / 4.0;
        let gras = Was { stoff: S_MOOR, kraut: W_WOLLGRAS, dicht: 255, reihe: 0 };
        let (trocken, blass, moos) = (lin([0.425, 0.372, 0.265]), lin([0.525, 0.495, 0.325]), lin([0.400, 0.462, 0.235]));
        let grund = misch(misch(blass, trocken, smooth(0.05, 0.55, -r130 + 0.5 * r31)), moos, 0.75 * smooth(0.0, 0.8, r31 + 0.8 * r130));
        let grund = misch(grund, lin([0.41, 0.49, 0.265]), 0.85 * smooth(0.10, 0.75, rand));
        // (from 0.04 to 0.24 of it is pools; a coarse texel has their share)
        let teich = 0.10 + 0.13 * naesse - 0.10 * rand;
        let schwarz = lin([0.105, 0.110, 0.095]);
        let (c, w, nass) = if self.b.je > 6.0 {
            (misch(grund, schwarz, 0.05 + 0.13 * naesse * (1.0 - rand)), gras, 0.10 * naesse)
        } else if k < teich {
            (schwarz, Was { stoff: S_MOOR, kraut: W_ACKER, dicht: 0, reihe: 0 }, 1.0)
        } else if k < teich + 0.07 {
            (misch(grund, moos, 0.8), gras, 0.5)
        } else if k < 0.66 || rand > 0.4 {
            (grund, gras, 0.0)
        } else {
            (misch(grund, trocken, 0.7), Was { stoff: S_MOOR, kraut: W_MOOR, dicht: 255, reihe: 0 }, 0.0)
        };
        (mal(c, if nass > 0.9 { 1.0 } else { hell }), w, nass)
    }

    fn felder(&mut self) {
        let l = self.w.l;
        for n in l.fluren.korb.kasten(self.b.kasten(0.0)) {
            let f = l.fluren.felder[n as usize];
            // (heath and bog are no pieces with straight edges: grund() has painted them where they grow)
            if matches!(f.frucht, Frucht::Heide | Frucht::Moor) {
                continue;
            }
            let e: Vec<P> = l.fluren.ecken(&f).iter().map(|p| self.b.an(p.0, p.1)).collect();
            self.feld(n, &f, &e);
        }
    }

    /// a field: its crop from above
    fn feld(&mut self, n: u32, f: &Feldstueck, e: &[P]) {
        use Frucht as F;
        let je = self.b.je;
        let nr = f.frucht as usize;
        let a = felder::aussehen(nr);
        let h = hash2(n as i32, 3, 0x6C1);
        // (the plants near by take their colour from here: felder/pflanzen.rs)
        let ton = felder::beete::TOENE[(h >> 7) as usize % felder::beete::TOENE.len()];
        let hell = 0.94 + 0.12 * unit(h, 3);
        let ton: Farbe = core::array::from_fn(|k| ton[k] * hell);
        let mal3 = |c: Farbe| -> Farbe { core::array::from_fn(|k| c[k] * ton[k]) };
        let m = e.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / e.len() as f32, s.1 + p.1 / e.len() as f32));
        let mo = ((self.b.ecke[0] + m.0 as f64) as f32, (self.b.ecke[1] + m.1 as f64) as f32);
        let erde = lin(boden_farbe(self.w.l.landschaft.boden(mo.0, mo.1).gestein));
        let (mittel, unten, oben) = (mal3(lin(felder::mittel(nr))), mal3(lin(a.0)), mal3(lin(a.1)));
        let getreide = nr <= F::Hafer as usize;
        let befahren = landstrich::feldbau::befahren(f.frucht);
        let fleckig = a.4 as f32;
        let r = reihe(f.reihe);
        let was = match f.frucht {
            F::Wiese | F::Obstwiese => Was { stoff: S_WIESE, kraut: W_WIESE, dicht: 255, reihe: r },
            F::Klee => Was { stoff: S_WIESE, kraut: W_WEIDE, dicht: 255, reihe: r },
            F::Weide => Was { stoff: S_WIESE, kraut: W_WEIDE, dicht: 255, reihe: r },
            F::Heu => Was { stoff: S_RASEN, kraut: W_WEIDE, dicht: 170, reihe: r },
            F::Brache => Was { stoff: S_WIESE, kraut: W_BRACHE, dicht: 255, reihe: r },
            F::Stoppel => Was { stoff: S_STOPPEL, kraut: W_FRUCHT, dicht: 255, reihe: r },
            F::Acker => Was { stoff: S_ACKER, kraut: W_ACKER, dicht: 12, reihe: r },
            // (under corn and rape one sees no soil, straw and dead leaves lie there)
            F::Weizen | F::Gerste | F::Roggen | F::Hafer | F::Raps => Was { stoff: S_STOPPEL, kraut: W_FRUCHT, dicht: 255, reihe: r },
            _ => Was { stoff: S_FRUCHT, kraut: W_FRUCHT, dicht: 255, reihe: r },
        };
        let hoch = match f.frucht { F::Mais => 2.2, F::Sonnenblumen => 1.8, F::Weizen | F::Gerste | F::Hafer => 0.8, F::Roggen | F::Raps => 1.25, F::Hopfen => 4.0, F::Wein => 1.4, _ => 0.1 };
        let [alle, spurweite, rad] = felder::beete::GASSE;
        // ---- its beds: first the whole field with the rows of its middle, then the headlands over it, each with its own (landstrich feldbau; from so high
        // that a lane is no more than a shade the middle does for all)
        let um: Vec<P> = e.iter().map(|p| (p.0 - m.0, p.1 - m.1)).collect();
        let beete = landstrich::feldbau::beete(&um, f.reihe, befahren && je < 5.0);
        let mut punkte: Vec<(usize, f32, u32)> = Vec::new();
        self.b.vieleck(e, &mut |i, c| punkte.push((i, c, 0)));
        if beete.len() > 1 {
            let drauf = &mut self.kopf;
            for (nr, b) in beete.iter().enumerate().skip(1) {
                let p: Vec<P> = b.ecken.iter().map(|p| (p.0 + m.0, p.1 + m.1)).collect();
                self.b.vieleck(&p, &mut |i, c| if c > 0.5 { drauf[i] = nr as u32; });
            }
            for p in &mut punkte {
                p.2 = core::mem::take(&mut drauf[p.0]);
            }
        }
        // (it ends at a motorway's bank)
        let l = self.w.l;
        punkte.retain(|&(i, _, _)| { let (x, z) = self.b.ort(i); !l.fluren.rain(x, z) });
        // (its edges, for the furrow along them)
        let kanten: Vec<([f32; 4], [f32; 4])> = if je < 1.0 { (0..e.len()).map(|i| { let (a, b) = (e[i], e[(i + 1) % e.len()]); ([a.0, a.1, b.0, b.1], [a.0.min(b.0) - 1.2, a.1.min(b.1) - 1.2, a.0.max(b.0) + 1.2, a.1.max(b.1) + 1.2]) }).filter(|k| self.b.trifft(k.1)).collect() } else { Vec::new() };
        let bestellt = was.kraut == W_FRUCHT;
        for (i, deckt, bett) in punkte {
            let p = self.b.mitte(i);
            // (across the rows)
            let bett = &beete[bett as usize];
            let quer = landstrich::feldbau::quer(bett.hin, (p.0 - m.0, p.1 - m.1));
            let (r8, r31, r130, r3) = (self.r8[i], self.r31[i], self.r130[i], self.r3[i]);
            let gross = 0.55 * r31 + 0.65 * r130 + 0.4 * self.r700[i];
            let korn = self.b.korn(i, 0x6A6) - 0.5;
            let mut g = 1.0 + fleckig * (0.9 * gross + 0.55 * r8 + 0.4 * r3) + 0.05 * korn;
            let mut c = mittel;
            match f.frucht {
                F::Wiese | F::Weide | F::Klee | F::Obstwiese | F::Brache => {
                    let k = (0.9 * r31 + 0.7 * r8 + 0.5 * r130).clamp(-1.0, 1.0);
                    let lebt = if k > 0.0 { oben } else { unten };
                    c = misch(mittel, lebt, k.abs() * 0.75);
                    if f.frucht == F::Weide {
                        // (cattle leave what they do not like in darker tufts, trodden earth at the gate and the trough)
                        let horst = smooth(0.30, 0.55, r8 + 0.6 * r3);
                        c = misch(c, mal(oben, 0.62), 0.5 * horst);
                    }
                    if f.frucht == F::Wiese {
                        // (mown to and fro: strips that lie this way and that)
                        g *= 1.0 + 0.055 * if je > 6.0 { 0.0 } else if floor_i(quer / 9.0) & 1 == 0 { 1.0 } else { -1.0 };
                    }
                    if f.frucht == F::Brache && r31 + r8 > 0.45 {
                        c = misch(c, erde, 0.45);
                    }
                }
                F::Heu => {
                    let s = linien(quer, 6.0, 1.3, je);
                    c = misch(unten, oben, s);
                    g *= 1.0 + if je > 5.0 { 0.0 } else if floor_i(quer / 8.0) & 1 == 0 { 0.045 } else { -0.035 };
                }
                F::Stoppel => g *= 1.0 + if je > 5.0 { 0.0 } else if floor_i(quer / 8.0) & 1 == 0 { 0.045 } else { -0.035 },
                F::Acker => {
                    // (its own soil; darker where it is damp; each way of the plough)
                    let b = misch(mal3(erde), mittel, 0.35);
                    // (through the haze a bare field turned to purple: a little of the red goes)
                    c = [0.95 * b[0], 1.03 * b[1], 0.96 * b[2]];
                    let feucht = smooth(0.15, 0.75, -r130 - 0.7 * r31);
                    g *= 1.0 - 0.24 * feucht + if je > 2.0 { 0.0 } else if floor_i(quer / 3.0) & 1 == 0 { 0.045 } else { -0.045 };
                }
                F::Wein | F::Hopfen => {
                    let alle = if f.frucht == F::Wein { 2.0 } else { 3.0 };
                    c = misch(unten, oben, linien(quer, alle, alle * a.3 as f32, je));
                }
                _ => {}
            }
            // ---- rows wide enough to be told apart from a roof's height
            if matches!(f.frucht, F::Mais | F::Sonnenblumen | F::Rueben | F::Kartoffeln | F::Kohl) {
                c = misch(unten, oben, (linien(quer, 0.75, 0.75 * a.3 as f32, je) + 0.30 * r3).clamp(0.0, 1.0));
            }
            if befahren {
                // ---- the two wheels, every 24 m; in corn a swath laid down by the rain
                let v = quer - bett.gasse;
                let spur = if bett.kopf && v.abs() > 6.0 { 0.0 } else { linien(v - spurweite, alle, 2.0 * rad, je) + linien(v + spurweite, alle, 2.0 * rad, je) };
                c = misch(c, misch(unten, erde, 0.5), 0.75 * spur);
                if getreide {
                    let liegt = smooth(0.42, 0.62, r31 + 0.35 * r8);
                    g *= 1.0 + 0.09 * liegt;
                }

            }
            let mut was = was;
            if bett.kopf {
                was.reihe = reihe(bett.hin);
            }
            if bestellt && je < 1.0 {
                let d = sqrt_fast(kanten.iter().filter(|k| p.0 > k.1[0] && p.1 > k.1[1] && p.0 < k.1[2] && p.1 < k.1[3]).map(|k| landstrich::lot(p.0, p.1, k.0[0], k.0[1], k.0[2], k.0[3])[0]).fold(4.0, f32::min));
                let furche = 1.0 - smooth(0.22, 0.42 + 0.5 * je, d + 0.10 * r3);
                if furche > 0.0 {
                    c = misch(c, mal3(erde), 0.85 * furche);
                    if furche > 0.5 {
                        was.stoff = S_ERDE;
                    }
                }
            }
            self.b.mische(i, mal(c, g), deckt);
            if deckt > 0.5 {
                self.b.was[i] = was;
                self.b.hoch[i] = hoch;
                self.b.nass[i] = 0.0;
            }
        }
    }

    // ---------------------------------------------------------------- the woods

    fn wald(&mut self) {
        let l = self.w.l;
        let je = self.b.je;
        let da = self.decke.iter().any(|d| d.wald());
        let oben = je > KRONEN_AB;
        if da {
            let mut b = Bestaende::neu(l, self.b.kasten(2.0));
            let gruen = lin([0.262, 0.305, 0.150]);
            for i in 0..N * N {
                let d = self.decke[i];
                if !d.wald() {
                    continue;
                }
                let (x, z) = self.b.ort(i);
                let (b, offen) = b.an(l, x, z, d);
                let (r8, r31, r3) = (self.r8[i], self.r31[i], self.r3[i]);
                let hell = 1.0 + 0.16 * r8 + 0.12 * r31 + 0.12 * r3 + 0.10 * (self.b.korn(i, 0x6A6) - 0.5);
                if offen && b.alter > Alter::Dickung {
                    self.b.farbe[i] = mal(lin([0.365, 0.405, 0.245]), hell);
                    self.b.was[i] = Was { stoff: S_WIESE, kraut: W_WALDGRAS, dicht: 230, reihe: 0 };
                    continue;
                }
                // (the trees about an airfield are its own, not the region's: seen from above they are a stand too)
                if je > BESTAND_AB || oben && (x as f64 - flugplatz::platz(x as f64)).abs().max((z as f64).abs()) < PLATZWALD {
                    // ---- the stand as a whole; its crowns still make it uneven
                    let (c, _) = farben::bestandsfarbe(&b);
                    let k = if je > BESTAND_AB { 0.5 * (self.b.korn(i, 0x6D1) + self.b.korn(i, 0x6D2)) - 0.5 } else { grad(x / 4.6, z / 4.6, l.salz ^ 0x6D7) };
                    let uneben = (10.0 / je).min(1.0);
                    self.b.farbe[i] = mal(c, farben::KRONENSCHATTEN * (1.0 + 0.10 * self.r130[i] + 0.10 * r31 + 0.75 * k * uneben));
                    self.b.hoch[i] = b.dach() * (0.92 + 0.20 * k * uneben);
                    self.b.was[i] = Was { stoff: 0, kraut: W_ACKER, dicht: 0, reihe: 0 };
                    continue;
                }
                let dicht = match b.alter { Alter::Altholz | Alter::Kultur => 255, Alter::Baumholz => 204, Alter::Stangen => 90, Alter::Dickung => 38 };
                let moos = ((r8 * 0.7 + 0.5 - 0.52) * 4.0).clamp(0.0, 1.0);
                let f = |c: [f64; 3], t: f32| misch(lin(c), gruen, t);
                let (c, stoff, kraut, nass) = match b.boden {
                    Waldboden::Nadeln => (f([0.330, 0.258, 0.190], 0.30 * moos), S_NADELN, W_NADELN, 0.0),
                    Waldboden::Laub => (f([0.400, 0.300, 0.205], 0.18 * moos), S_LAUB, W_LAUB, 0.0),
                    Waldboden::Farn => (f([0.315, 0.252, 0.180], 0.10 + 0.75 * moos), if moos > 0.6 { S_MOOR } else { S_LAUB }, W_FARN, 0.0),
                    Waldboden::Beeren => (f([0.305, 0.243, 0.175], 0.10 + 0.75 * moos), if moos > 0.6 { S_MOOR } else { S_NADELN }, W_BEEREN, 0.0),
                    Waldboden::Gras => (misch(lin([0.38, 0.33, 0.24]), lin([0.355, 0.40, 0.235]), 0.40 + 0.60 * moos), S_WIESE, W_WALDGRAS, 0.0),
                    Waldboden::Bruch => if r8 * 0.7 + 0.5 < 0.20 { (lin([0.13, 0.12, 0.09]), S_MOOR, W_ACKER, 0.95) } else { (misch(lin([0.25, 0.215, 0.16]), lin([0.28, 0.335, 0.18]), 0.25 + 0.6 * moos), S_MOOR, W_BRUCH, 0.1) },
                };
                // (seen from the air it lies in the crowns' shade)
                self.b.farbe[i] = if !oben {
                    mal(c, hell)
                } else {
                    let (ganz, deckt) = farben::bestandsfarbe(&b);
                    let c = misch(misch(mal(c, 0.55), DUNKEL, 0.55), mal(c, 0.85 * hell), farben::lichte(deckt));
                    // (between the thin trunks of a young stand one sees its lower boughs, not the ground)
                    if b.alter <= Alter::Stangen { misch(c, mal(ganz, farben::KRONENSCHATTEN), 0.45) } else { c }
                };
                self.b.nass[i] = nass;
                self.b.was[i] = Was { stoff, kraut, dicht: if nass > 0.5 { 0 } else { dicht }, reihe: 0 };
            }
        }
        if !oben || je > BESTAND_AB {
            return;
        }
        // ---- every single tree: hedges and avenues and lone ones too
        let mut v: Vec<landstrich::baeume::Baum> = Vec::new();
        landstrich::baeume::im_kasten(l, self.b.kasten(9.0), &mut |b| v.push(b));
        let kahl = self.w.kahl.lock().clone();
        for t in v {
            let r = kronenradius(t.art, t.wuchs, t.hoch);
            let rest = if kahl.is_empty() { None } else { kahl.get(&haeuser::zellen::stelle((t.x, t.z))).map(|k| k.2) };
            if rest.is_none_or(|r| r == game2_core::land_boden::Baumrest::Braun) {
                self.baum(self.b.an(t.x, t.z), t.art, t.hoch, r, t.wurf, rest.is_some());
            }
        }
    }

    /// a crown from above: lit as its dome stands, higher crowns over lower ones; `braun`: its leaves are scorched
    fn baum(&mut self, o: P, art: landstrich::typen::Baumart, hoch: f32, r: f32, wurf: u32, braun: bool) {
        let spitz = if art.nadel() && art != landstrich::typen::Baumart::Kiefer { 0.80 } else { 0.42 };
        let ton = farben::TOENE[(wurf >> 9 & 3) as usize];
        let c = krone(art);
        let hell = 0.90 + 0.22 * unit(wurf.wrapping_mul(0x9E37_79B9), 2);
        let c: Farbe = core::array::from_fn(|k| c[k] * ton[k] * hell * if braun { VERSENGT[k] } else { 1.0 });
        let mut v: Vec<(usize, f32, f32)> = Vec::new();
        self.b.scheibe(o, r, &mut |i, a, q, _| v.push((i, a, q)));
        for (i, a, q) in v {
            let y = hoch * (1.0 - spitz * q * q);
            if y < self.b.hoch[i] {
                continue;
            }
            // (its rim hangs in its own shade)
            self.b.mische(i, mal(c, 1.06 - 0.42 * q * q + 0.24 * (self.b.korn(i, 0x6D3) - 0.5)), a);
            self.b.hoch[i] += (y - self.b.hoch[i]) * a;
            self.b.nass[i] *= 1.0 - a;
            if a > 0.5 {
                self.b.was[i] = Was { stoff: 0, ..self.b.was[i] };
            }
        }
    }

    // ---------------------------------------------------------------- waters

    /// `weiher`: the ponds of the places, else all others
    fn wasser(&mut self, weiher: bool) {
        let l = self.w.l;
        let je = self.b.je;
        // ---- is there any?  (running water is known up to 64 m from its bank, a lake farther)
        let halb = 0.7072 * N as f32 * je;
        let m = self.b.ort(N * N / 2 + N / 2);
        let see = if weiher {
            let k = self.b.kasten(8.0);
            l.wasser.weiher().iter().any(|s| s.kasten[2] > k[0] && s.kasten[0] < k[2] && s.kasten[3] > k[1] && s.kasten[1] < k[3])
        } else {
            l.wasser.see(m.0, m.1).map_or(f32::MAX, |s| s.0) < halb + 60.0
        };
        let fluss = if weiher { false } else if halb < 60.0 { l.wasser.fluss(m.0, m.1).is_some_and(|f| f[0] < halb + 8.0) } else { !l.wasser.korb.kasten(self.b.kasten(8.0)).is_empty() };
        if !see && !fluss {
            return;
        }
        let von_oben = je > WASSER_AB;
        for i in 0..N * N {
            let (x, z) = self.b.ort(i);
            let f = if fluss { l.wasser.lauf(x, z) } else { None };
            let s = if !see { None } else if weiher { l.wasser.weiher_nr(x, z) } else { l.wasser.see_nr(x, z) };
            if weiher && s.is_none() {
                continue;
            }
            // (a basin has no shore: its bed goes on under the kerb, beyond that lies what the place has laid)
            let becken = weiher && s.is_some_and(|s| l.wasser.seen[s.1 as usize].art == Seeart::Zierbecken);
            let (df, ds) = (f.map_or(f32::MAX, |f| f.2[0]), s.map_or(f32::MAX, |s| if becken { s.0 - 0.35 } else { s.0 }));
            let d = df.min(ds);
            // (a stream narrower than a texel: its share of it)
            let breite = f.map_or(f32::MAX, |f| f.0.halb[0] + f.0.halb[1]);
            let deckt = if ds < df { (0.5 - ds / je).clamp(0.0, 1.0) } else { ((0.5 - df / je).clamp(0.0, 1.0)).min((breite / je).min(1.0)).max(if df < 0.0 { (breite / je).min(1.0) } else { 0.0 }) };
            let (r8, r31, r3) = (self.r8[i], self.r31[i], self.r3[i]);
            // ---- the shore
            if d < 26.0 && deckt < 1.0 && !becken {
                let art = if (d < 12.0 || l.wasser.kiesbett(x, z)) && !l.kais.stein(x, z, 0.5) { l.wasser.ufer(x, z).map(|u| u.0) } else { None };
                let meer = s.is_some_and(|s| s.0 < 40.0 && l.wasser.seen[s.1 as usize].art == Seeart::Meer);
                let q = 1.0 + 0.16 * r8 + 0.14 * r3;
                let (breit, c, w, feucht) = match art {
                    Some(Ufer::Sand) => (if meer { 24.0 } else { 6.0 }, mal(lin([0.70, 0.63, 0.48]), q), Was { stoff: S_SAND, kraut: W_FELS, dicht: 40, reihe: 0 }, 0.0),
                    Some(Ufer::Kies) => (if l.wasser.kiesbett(x, z) { 30.0 } else { 4.5 }, mal(lin([0.58, 0.56, 0.51]), q), Was { stoff: S_KIES, kraut: W_FELS, dicht: 60, reihe: 0 }, 0.0),
                    Some(Ufer::Fels) => (3.5, mal(lin([0.50, 0.49, 0.46]), q), Was { stoff: S_FELS, kraut: W_FELS, dicht: 60, reihe: 0 }, 0.0),
                    Some(Ufer::Schilf) => (3.6, mal(lin([0.36, 0.39, 0.22]), q), Was { stoff: S_MOOR, kraut: W_SCHILF, dicht: 255, reihe: 0 }, 0.35),
                    Some(Ufer::Mauer) => (1.2, mal(lin([0.58, 0.57, 0.54]), q), Was { stoff: S_BETON, kraut: W_ACKER, dicht: 0, reihe: 0 }, 0.0),
                    Some(_) => (2.2, mal(lin([0.37, 0.43, 0.22]), q), Was { stoff: S_WIESE, kraut: W_RAIN, dicht: 255, reihe: 0 }, 0.15),
                    None => (0.0, [0.0; 3], Was::default(), 0.0),
                };
                // (no line drawn with a ruler: it goes in and out)
                let rand = d + 0.22 * breit * (r8 + 0.6 * r3);
                let a = if breit > 0.0 { (1.0 - (rand - 0.6 * breit) / (0.4 * breit).max(0.8 * je)).clamp(0.0, 1.0) * (breit / je).min(1.0) } else { 0.0 };
                if a > 0.0 {
                    // (wet as far as the last wave came)
                    let naesse = (1.0 - d / 0.7).clamp(0.0, 1.0);
                    self.setzen(i, mal(c, 1.0 - 0.45 * naesse), a, w);
                    self.b.nass[i] += (0.55 * naesse + feucht * 0.5 - self.b.nass[i]) * a;
                    if a > 0.5 && !von_oben {
                        self.b.hoch[i] = 0.0;
                    }
                }
            }
            if deckt <= 0.0 {
                continue;
            }
            let tief = l.wasser.zelle(x, z).map_or(0.3, |z| z.tief).max(0.05);
            if von_oben {
                // ---- from the air: the bottom shows where it is shallow, below that the water's own colour
                let see = s.filter(|s| s.0 < df).map(|s| &l.wasser.seen[s.1 as usize]);
                let braun = see.map_or(0.0, |s| s.braun());
                let (klar, eigen) = match see.map(|s| s.art) {
                    Some(Seeart::Meer) => (3.2, lin([0.115, 0.235, 0.275])),
                    Some(Seeart::Bergsee | Seeart::Maar) => (4.5, lin([0.100, 0.235, 0.255])),
                    Some(Seeart::Moorsee) => (1.8 - 1.1 * braun, misch(lin([0.125, 0.205, 0.205]), lin([0.125, 0.105, 0.075]), braun)),
                    Some(Seeart::Stausee) => (2.4, lin([0.125, 0.225, 0.220])),
                    Some(Seeart::Teich | Seeart::Altarm | Seeart::Weiher | Seeart::Zierbecken) => (0.9, lin([0.165, 0.205, 0.125])),
                    Some(Seeart::See) => (1.8, lin([0.125, 0.205, 0.205])),
                    None => if f.is_some_and(|f| f.1.kiesbett) { (2.4, lin([0.165, 0.265, 0.250])) } else { (1.1, lin([0.165, 0.205, 0.165])) },
                };
                let grund = if f.is_some_and(|f| f.1.kiesbett) { lin([0.50, 0.48, 0.42]) } else { lin([0.40, 0.36, 0.26]) };
                let k = 1.0 - landstrich::math::exp(-1.6 * tief / klar);
                let c = misch(grund, eigen, k);
                self.b.mische(i, mal(c, 1.0 + 0.05 * r31 + 0.06 * self.r130[i]), deckt);
                self.b.nass[i] += (1.0 - self.b.nass[i]) * deckt;
                self.b.hoch[i] *= 1.0 - deckt;
                if deckt > 0.5 {
                    self.b.was[i] = Was { stoff: 0, kraut: W_ACKER, dicht: 0, reihe: 0 };
                }
            } else {
                // ---- its bed: the water itself lies over it
                let schilf = -d < 2.6 && l.wasser.ufer(x, z).is_some_and(|u| u.0 == Ufer::Schilf) && !l.kais.stein(x, z, 0.9);
                let (c, w) = if schilf { (lin([0.30, 0.31, 0.20]), Was { stoff: S_MOOR, kraut: W_SCHILF, dicht: 255, reihe: 0 }) } else { (lin([0.36, 0.34, 0.28]), Was { stoff: S_KIES, kraut: W_ACKER, dicht: 0, reihe: 0 }) };
                self.setzen(i, mal(c, 1.0 + 0.2 * r8 + 0.2 * r3), deckt, w);
                self.b.nass[i] += (0.6 - self.b.nass[i]) * deckt;
                self.b.hoch[i] = 0.0;
            }
        }
    }

    // ---------------------------------------------------------------- the places

    fn orte(&mut self) {
        let w = self.w;
        let l = w.l;
        let je = self.b.je;
        for o in w.orte.kasten(self.b.kasten(0.0)) {
            let ort = &l.orte[o as usize];
            let an = |b: &Blatt, p: &P| b.an(ort.x + p.0, ort.z + p.1);
            // ---- what no ground covers: short grass
            if ort.bestand.umriss.len() > 2 {
                let p: Vec<P> = ort.bestand.umriss.iter().map(|p| an(&self.b, p)).collect();
                self.flaeche(&p, Grund::Rasen, 0.96, 0, None);
            }
            let k = self.b.kasten(0.0);
            let mut beete: Option<garten::Beete> = None;
            // (their numbers: the later over the earlier)
            for (n, f) in ort.bestand.flaechen.iter().enumerate() {
                let q = landstrich::geo::kasten(&f.ecken);
                // (a pond is a water: painted as all of them are)
                if f.art == Grund::Teich || ort.x + q[2] < k[0] || ort.x + q[0] > k[2] || ort.z + q[3] < k[1] || ort.z + q[1] > k[3] || f.ecken.len() < 3 {
                    continue;
                }
                let p: Vec<P> = f.ecken.iter().map(|p| an(&self.b, p)).collect();
                if f.art == Grund::Garten && beete.is_none() && je < garten::BEETE_BIS {
                    beete = Some(garten::Beete::neu(w, o as usize, &self.b, &self.r3));
                }
                self.flaeche(&p, f.art, 1.0, hash2(o as i32, n as i32, 0x6C9), beete.as_ref());
                if je < 1.2 || matches!(f.art, Grund::Startbahn | Grund::Vorfeld) && je < 5.0 {
                    self.striche(f.art, &p);
                }
            }
            if let (Some(k), true) = (&ort.bestand.kaserne, je < 2.0) {
                let (m, r) = k.landeplatz;
                let mut v = Vec::new();
                haeuser::plaetze::landeplatz(an(&self.b, &m), r, &mut |a, b, breit, c| v.push((a, b, breit, c)));
                self.linien(&v);
            }
        }
    }

    /// a ground of a place
    fn flaeche(&mut self, p: &[P], art: Grund, hell: f32, salz: u32, beete: Option<&garten::Beete>) {
        use Grund as G;
        let je = self.b.je;
        let c0 = self.t.an(haeuser::flaechen::belag(art));
        let (o, u) = haeuser::flaechen::richtung(p);
        let r = reihe(u);
        let w = |stoff, kraut, dicht| Was { stoff, kraut, dicht, reihe: r };
        let was = match art {
            G::Rasen | G::Park | G::Garten | G::Sportplatz | G::Friedhof | G::Spielplatz => w(S_RASEN, W_KEINES, 0),
            G::Wiese | G::Obst => w(S_WIESE, W_WIESE, 235),
            G::Brache => w(S_WIESE, W_BRACHE, 190),
            G::Nutzgarten | G::Acker => w(S_ACKER, W_ACKER, 0),
            G::Hof | G::Lagerplatz => w(S_ERDE, W_ACKER, 0),
            G::Pflaster | G::Platten | G::Verbund | G::Badplatten => w(S_PFLASTER, W_ACKER, 0),
            G::Asphalt | G::Parkplatz | G::Exerzierplatz | G::Startbahn => w(S_ASPHALT, W_ACKER, 0),
            G::Beton | G::Landeplatz | G::Klaerbecken | G::Ladezone | G::Vorfeld => w(S_BETON, W_ACKER, 0),
            G::Kies | G::Gleisschotter | G::Tennisplatz | G::Abraum => w(S_KIES, W_ACKER, 0),
            G::Teich | G::Becken => w(0, W_ACKER, 0),
        };
        let gruen = matches!(art, G::Rasen | G::Park | G::Garten | G::Wiese | G::Obst | G::Brache | G::Friedhof);
        let mut v: Vec<(usize, f32)> = Vec::new();
        self.b.vieleck(p, &mut |i, c| v.push((i, c)));
        let erde = lin([0.44, 0.38, 0.29]);
        let flecken = self.flecken && matches!(art, G::Garten | G::Park);
        let mehr = belaege::hat(art);
        // (how far its edge is: asked for only where it shows)
        let kanten: Vec<(P, P)> = if mehr && je < 1.3 { (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).filter(|k| { let r = belaege::RAND_BIS; self.b.trifft([k.0.0.min(k.1.0) - r, k.0.1.min(k.1.1) - r, k.0.0.max(k.1.0) + r, k.0.1.max(k.1.1) + r]) }).collect() } else { Vec::new() };
        for (i, a) in v {
            let (r3, r8, r31) = (self.r3[i], self.r8[i], self.r31[i]);
            let korn = self.b.korn(i, 0x6A6) - 0.5;
            let mut c = c0;
            let mut was = was;
            let mut g = hell * if gruen { 1.0 + 0.10 * r8 + 0.11 * r31 + 0.07 * r3 + 0.05 * korn } else { 1.0 + 0.07 * r8 + 0.06 * r31 + 0.05 * r3 + 0.04 * korn };
            let q = self.b.mitte(i);
            let (dx, dz) = (q.0 - o.0, q.1 - o.1);
            let (s, t) = (dx * u.0 + dz * u.1, dz * u.0 - dx * u.1);
            match art {
                // ---- a garden: a lawn as it was mown, beds along its walls and fences
                G::Garten | G::Park if je < 4.0 => {
                    garten::rasen(&mut c, &mut g, &mut was, (s, t), salz, je, (r3, r8));
                    if let Some(b) = beete.filter(|_| art == G::Garten).map(|b| b.an(i)).filter(|b| b.da > 0.0) {
                        let (f, w) = garten::beet(&b, je, r3, korn);
                        c = misch(c, f, b.da);
                        if b.da > 0.5 {
                            was = w;
                        }
                    }
                    if flecken {
                        c = misch(c, erde, 0.85 * smooth(0.36, 0.44, r8 + 0.35 * r3));
                    }
                }
                // ---- vegetables: rows
                G::Nutzgarten => {
                    c = misch(mal(erde, 0.9), lin([0.33, 0.43, 0.21]), linien(t, 1.67, 1.05, je) * (0.75 + 0.5 * r3).clamp(0.0, 1.0));
                }
                G::Acker => g *= 1.0,
                G::Sportplatz => g *= 1.0 + if je > 4.0 { 0.0 } else if floor_i(s / 5.0) & 1 == 0 { -0.05 } else { 0.06 },
                // (crushed brick, dry and dull; swept in long bows)
                G::Tennisplatz => {
                    c = misch(c, lin([0.560, 0.385, 0.295]), 0.62);
                    g *= 1.0 + 0.06 * r3 - 0.05 * linien(s + 0.8 * r8, 2.4, 0.9, je);
                }
                // ---- graves in rows, gravel between
                G::Friedhof if je < 4.0 => {
                    let weg = linien(s, 10.0, 0.9, je).max(linien(t, 20.0, 1.2, je));
                    c = misch(c, lin([0.620, 0.590, 0.525]), weg);
                    c = misch(c, lin([0.52, 0.51, 0.49]), linien(t, 2.4, 0.5, je) * linien(s, 1.7, 0.8, je) * 0.8 * (1.0 - weg));
                }
                // ---- trodden earth: grass comes in at its edges and wherever nobody drives
                G::Hof | G::Lagerplatz => {
                    let k = smooth(0.30, 0.52, r8 + 0.5 * r3 + 0.3 * r31);
                    c = misch(c, self.t.an(hs::RASEN), 0.85 * k);
                    if k > 0.5 {
                        was = Was { stoff: S_WIESE, kraut: W_RAIN, dicht: 120, reihe: r };
                    }
                }
                G::Landeplatz if je < 2.0 => g *= 1.0 - 0.30 * linien(s, 5.0, 0.05, je).max(linien(t, 5.0, 0.05, je)),
                // ---- spoil: dark, birches and grass where it has lain longest
                G::Abraum => {
                    c = misch(mal(c, 0.55), self.t.an(hs::WIESE), 0.8 * smooth(0.25, 0.5, r31 + 0.6 * r8));
                }
                _ => {}
            }
            // (what is paved gets dirty where nobody walks)
            if matches!(art, G::Pflaster | G::Asphalt | G::Beton | G::Parkplatz | G::Exerzierplatz | G::Startbahn | G::Landeplatz) {
                g *= 1.0 - 0.10 * smooth(0.2, 0.8, r8 + 0.6 * r31);
            }
            let mut nass = 0.0;
            if mehr {
                let rand = kanten.iter().map(|k| landstrich::lot(q.0, q.1, k.0.0, k.0.1, k.1.0, k.1.1)[0]).fold(belaege::RAND_BIS * belaege::RAND_BIS, f32::min);
                let (x, z) = self.b.ort(i);
                belaege::an(art, &belaege::Stelle { s, t, welt: (x, z), r3, r8, r31, korn, je, rand: sqrt_fast(rand) }, &mut c, &mut g, &mut was, &mut nass);
            }
            self.setzen(i, mal(c, g), a, was);
            self.b.nass[i] += (nass - self.b.nass[i]) * a;
            if a > 0.5 {
                self.b.hoch[i] = 0.0;
            }
        }
    }

    /// the lines of a pitch, the bays of a car park
    fn striche(&mut self, art: Grund, p: &[P]) {
        let mut v = Vec::new();
        haeuser::plaetze::striche(art, p, &mut |a, b, breit, c| v.push((a, b, breit, c)));
        self.linien(&v);
    }

    fn linien(&mut self, v: &[(P, P, f32, [f64; 3])]) {
        for &(a, b, breit, c) in v {
            let c = lin(c);
            let mut q: Vec<(usize, f32)> = Vec::new();
            self.b.streifen(a, b, 0.5 * breit, false, &mut |i, c, _, _| q.push((i, c)));
            for (i, k) in q {
                self.b.mische(i, c, 0.92 * k);
            }
        }
    }

    // ---------------------------------------------------------------- ways

    /// the tracks that follow the ground: two ruts, grass between them
    fn pfade(&mut self) {
        let l = self.w.l;
        let je = self.b.je;
        let gras = lin([0.42, 0.46, 0.25]);
        for n in l.fluren.pfadkorb.kasten(self.b.kasten(2.0)) {
            let (p, q) = l.fluren.pfadstuecke[n as usize];
            let pf = &l.fluren.pfade[p as usize];
            let (a, b) = (pf.punkte[q as usize - 1], pf.punkte[q as usize]);
            let (a, b) = (self.b.an(a.0, a.1), self.b.an(b.0, b.1));
            let erde = if pf.klasse == Klasse::Waldweg { lin([0.44, 0.37, 0.28]) } else { lin([0.545, 0.475, 0.355]) };
            // (along a farm track a strip of grass the plough leaves)
            let mut saum: Vec<(usize, f32)> = Vec::new();
            self.b.streifen(a, b, pf.klasse.halb() + 0.7, true, &mut |i, c, _, _| saum.push((i, c)));
            self.saeumen(saum, lin([0.420, 0.480, 0.265]));
            let mut v: Vec<(usize, f32, f32)> = Vec::new();
            self.b.streifen(a, b, pf.klasse.halb(), true, &mut |i, c, _, d| v.push((i, c, d)));
            for (i, c, d) in v {
                let (r3, r8) = (self.r3[i], self.r8[i]);
                // (the ruts: worn wider here, overgrown there)
                let breit = 0.62 + 0.18 * r8;
                let spur = (linie(d - 0.78, breit, je) + linie(d + 0.78, breit, je)).min(1.0) * (0.92 + 0.35 * r3).clamp(0.25, 1.0);
                let f = misch(mal(gras, 1.0 + 0.12 * r8), mal(erde, 1.0 + 0.12 * r8 + 0.10 * r3), spur);
                self.setzen(i, f, c, if spur > 0.5 { Was { stoff: S_ERDE, kraut: W_ACKER, dicht: 0, reihe: 0 } } else { Was { stoff: S_WIESE, kraut: W_WEIDE, dicht: 178, reihe: 0 } });
                if c > 0.5 {
                    self.b.hoch[i] = 0.0;
                    // (after rain water stands in a rut)
                    if spur > 0.7 && r8 + 0.5 * r3 < -0.62 && je < 0.6 {
                        self.b.nass[i] = 0.92;
                        self.b.farbe[i] = mal(self.b.farbe[i], 0.42);
                    }
                }
            }
        }
    }

    /// the pieces of the net's edges that reach the tile, those that yield first: the only place that knows how the net keeps them.  From high up they
    /// go through the junctions, else those are painted for themselves
    fn strecken(&self, grob: bool) -> Vec<Strecke<'a>> {
        let netz = &self.w.l.wege;
        let je = self.b.je;
        let kasten = self.b.kasten(1.0);
        let mut kanten: Vec<u32> = netz.korb.kasten(kasten).into_iter().map(|n| netz.stuecke[n as usize].0).collect();
        kanten.sort_unstable();
        kanten.dedup();
        kanten.sort_by_key(|&k| core::cmp::Reverse(netz.kanten[k as usize].rang));
        let mut v = Vec::new();
        for e in kanten {
            let k = &netz.kanten[e as usize];
            let r = k.breit();
            let (von, bis) = if grob { (0.0, k.lang()) } else { (k.ab[0], k.lang() - k.ab[1]) };
            let mut q = 0;
            while q + 1 < k.punkte.len() {
                // (no shorter than some texels)
                let mut z = q + 1;
                while z + 1 < k.punkte.len() && k.s[z] - k.s[q] < 1.5 * je {
                    z += 1;
                }
                let (s0, s1) = (k.s[q].max(von), k.s[z].min(bis));
                q = z;
                if s1 - s0 < 1e-3 {
                    continue;
                }
                let (a, b) = (k.ort(s0, 0.0), k.ort(s1, 0.0));
                let (a, b) = ((a.0 + k.um.0, a.1 + k.um.1), (b.0 + k.um.0, b.1 + k.um.1));
                if a.0.max(b.0) + r < kasten[0] || a.0.min(b.0) - r > kasten[2] || a.1.max(b.1) + r < kasten[1] || a.1.min(b.1) - r > kasten[3] {
                    continue;
                }
                // (on a bridge, in a tunnel it is not on the ground; from high up one sees the bridge)
                let m = 0.5 * (s0 + s1);
                if k.oben(m) && (!grob || k.gesperrt || k.unter.iter().any(|u| m > u[0] && m < u[1])) {
                    continue;
                }
                v.push(Strecke { k, a: self.b.an(a.0, a.1), b: self.b.an(b.0, b.1), s: [s0, s1] });
            }
        }
        v
    }

    /// roads and streets as the meshes near by have them (../wege/belag.rs, from the same net): first all their sides, then the ways themselves, the
    /// lesser ones first, then their lines
    fn wege(&mut self) {
        let je = self.b.je;
        let netz = &self.w.l.wege;
        let grob = je > 3.0;
        let teile = self.strecken(grob);
        let knoten: Vec<u32> = if grob { Vec::new() } else { netz.knotenkorb.kasten(self.b.kasten(1.0)).into_iter().filter(|&n| netz.form(n as usize).zahl() > 0).collect() };
        let platten = self.t.an(ws::PLATTEN);
        let rasen = self.t.an(hs::RASEN);
        let bord = lin([0.60, 0.59, 0.56]);
        // ---- a field ends some way before a road: grass lies between them
        let saum = lin([0.420, 0.480, 0.265]);
        let mut gras: Vec<(usize, f32)> = Vec::new();
        for t in &teile {
            let [halb, seite] = t.k.breite(0.5 * (t.s[0] + t.s[1]));
            self.b.streifen(t.a, t.b, halb + seite + SAUM, true, &mut |i, a, _, _| gras.push((i, a)));
        }
        for &n in &knoten {
            let kn = &netz.knoten[n as usize];
            let m = (kn.um.0 + kn.p.0, kn.um.1 + kn.p.1);
            let p: Vec<P> = netz.form(n as usize).rand().iter().map(|p| self.b.an(m.0 + p[0], m.1 + p[1])).collect();
            for i in 0..p.len() {
                self.b.streifen(p[i], p[(i + 1) % p.len()], SAUM + 1.4, true, &mut |i, a, _, _| gras.push((i, a)));
            }
        }
        self.saeumen(gras, saum);
        // ---- pavements with their kerbs, strips of green, verges
        for t in &teile {
            let p = &t.k.profil;
            let [halb, seite] = t.k.breite(0.5 * (t.s[0] + t.s[1]));
            if seite < 0.1 {
                continue;
            }
            let mut v: Vec<(usize, f32, f32)> = Vec::new();
            self.b.streifen(t.a, t.b, halb + seite, true, &mut |i, c, _, d| v.push((i, c, d)));
            let (c, w) = (platten, Was { stoff: S_PFLASTER, kraut: W_ACKER, dicht: 0, reihe: reihe((t.b.0 - t.a.0, t.b.1 - t.a.1)) });
            for (i, a, d) in v {
                if !p.bord {
                    self.bankett(i, (d.abs() - halb) / seite, a);
                    continue;
                }
                let mut f = mal(c, 1.0 + 0.08 * self.r8[i] + 0.06 * self.r3[i]);
                if p.gruen > 0.3 {
                    f = misch(f, rasen, linie(d.abs() - halb - 0.5 * (p.gruen + 0.16), p.gruen - 0.16, je));
                }
                f = misch(f, bord, linie(d.abs() - halb - 0.08, 0.16, je));
                self.weg(i, f, a, w);
            }
        }
        // (round the junctions' corners)
        for &n in &knoten {
            let kn = &netz.knoten[n as usize];
            let an = |p: &[f32; 3]| self.b.an(kn.um.0 + kn.p.0 + p[0], kn.um.1 + kn.p.1 + p[1]);
            let ecken: Vec<(Vec<P>, bool)> = netz.form(n as usize).ecken().map(|e| (e.innen.iter().map(an).chain(e.aussen.iter().rev().map(an)).collect(), e.bord)).collect();
            for (p, gehweg) in ecken {
                let mut v: Vec<(usize, f32)> = Vec::new();
                self.b.vieleck(&p, &mut |i, a| v.push((i, a)));
                for (i, a) in v {
                    if gehweg {
                        self.weg(i, mal(platten, 1.0 + 0.08 * self.r8[i] + 0.06 * self.r3[i]), a, Was { stoff: S_PFLASTER, kraut: W_ACKER, dicht: 0, reihe: 0 });
                    } else {
                        // (its inner half is the way's edge, its outer one where the land begins)
                        let q = self.b.mitte(i);
                        let ab = |l: &[P]| sqrt_fast(l.windows(2).map(|w| landstrich::lot(q.0, q.1, w[0].0, w[0].1, w[1].0, w[1].1)[0]).fold(f32::MAX, f32::min));
                        let (innen, aussen) = p.split_at(p.len() / 2);
                        let (u, o) = (ab(innen), ab(aussen));
                        self.bankett(i, u / (u + o).max(0.01), a);
                    }
                }
                if gehweg && je < 0.8 {
                    let n = p.len() / 2;
                    for q in 1..n {
                        let mut v: Vec<(usize, f32)> = Vec::new();
                        self.b.streifen(p[q - 1], p[q], 0.09, true, &mut |i, a, _, _| v.push((i, a)));
                        for (i, a) in v {
                            self.b.mische(i, bord, a);
                        }
                    }
                }
            }
        }
        // ---- what one drives on
        let stein = self.t.an(ws::PFLASTER);
        for t in &teile {
            let k = t.k;
            let p = &k.profil;
            let halb = k.breite(0.5 * (t.s[0] + t.s[1]))[0];
            let (stoff, kraut) = weg_aus(k.art);
            let c = self.t.an(stoff);
            let mut v: Vec<(usize, f32, f32, f32)> = Vec::new();
            self.b.streifen(t.a, t.b, halb, true, &mut |i, c, s, d| v.push((i, c, s, d)));
            let w = Was { stoff: kraut, kraut: W_ACKER, dicht: 0, reihe: reihe((t.b.0 - t.a.0, t.b.1 - t.a.1)) };
            // (darker where the tyres run)
            let glatt = matches!(k.art, Art::Autobahn | Art::Haupt | Art::Neben | Art::Rampe | Art::Strich | Art::Asphalt);
            let auto = k.art == Art::Autobahn;
            let parkt = k.parkstreifen();
            for (i, a, s, d) in v {
                let mitte = if auto { (d.abs() - 7.2).abs() } else { (d.abs() - 0.5 * halb).abs() };
                let g = 1.0 + 0.06 * self.r8[i] + 0.05 * self.r31[i] + 0.05 * self.r3[i] - if glatt && je < 1.5 { 0.05 * (1.0 - (mitte - 0.75).abs()).clamp(0.0, 1.0) } else { 0.0 };
                let mut c = c;
                // (parked cars stand on stones where the street is asphalt)
                if glatt {
                    let breit = p.parken[usize::from(d <= 0.0)];
                    if breit > 0.1 && parkt.iter().any(|z| t.s[0] + s > z[0] && t.s[0] + s < z[1]) {
                        c = misch(c, stein, linie(d.abs() - halb + 0.5 * breit, breit, je));
                    }
                }
                c = mal(c, g);
                // (green between a motorway's two ways, between a great street's two)
                if auto {
                    c = misch(c, rasen, linie(d, 0.25 * halb, je));
                } else if p.mitte > 0.05 {
                    let s = t.s[0] + s;
                    if { let g = k.gruen(); s > g[0] && s < g[1] } {
                        c = misch(c, rasen, linie(d, 2.0 * p.mitte, je));
                    }
                }
                self.weg(i, c, a, w);
            }
        }
        for &n in &knoten {
            let kn = &netz.knoten[n as usize];
            // (as belag::knoten has it)
            let art = netz.belag(n as usize);
            let (stoff, kraut) = weg_aus(match art { Art::Autobahn | Art::Rampe | Art::Haupt | Art::Neben | Art::Weg | Art::Strich => Art::Asphalt, a => a });
            let c = self.t.an(stoff);
            let m = (kn.um.0 + kn.p.0, kn.um.1 + kn.p.1);
            let p: Vec<P> = netz.form(n as usize).rand().iter().map(|p| self.b.an(m.0 + p[0], m.1 + p[1])).collect();
            let mut v: Vec<(usize, f32)> = Vec::new();
            self.b.vieleck(&p, &mut |i, a| v.push((i, a)));
            for (i, a) in v {
                self.weg(i, mal(c, 1.0 + 0.06 * self.r8[i] + 0.05 * self.r31[i] + 0.05 * self.r3[i]), a, Was { stoff: kraut, kraut: W_ACKER, dicht: 0, reihe: 0 });
            }
            if kn.insel > 0.0 {
                for (r, c, stoff) in [(kn.insel + 1.5, stein, S_PFLASTER), (kn.insel, bord, S_PFLASTER), (kn.insel - 0.16, rasen, S_RASEN)] {
                    let mut v: Vec<(usize, f32)> = Vec::new();
                    self.b.scheibe(self.b.an(m.0, m.1), r, &mut |i, a, _, _| v.push((i, a)));
                    for (i, a) in v {
                        self.weg(i, c, a, Was { stoff, kraut: W_ACKER, dicht: 0, reihe: 0 });
                    }
                }
            }
        }
        // ---- their paint, as far as one could see it
        if je > 1.2 {
            return;
        }
        let weiss = lin([0.80, 0.80, 0.77]);
        for t in &teile {
            let k = t.k;
            let p = &k.profil;
            if !matches!(k.art, Art::Autobahn | Art::Haupt | Art::Neben | Art::Rampe | Art::Strich) {
                continue;
            }
            let halb = k.breite(0.5 * (t.s[0] + t.s[1]))[0];
            // (which of its pictures lies there near by)
            let bild = crate::bild_land::wege::belag::bild(k, 0.5 * (t.s[0] + t.s[1]));
            let mut v: Vec<(usize, f32, f32)> = Vec::new();
            self.b.streifen(t.a, t.b, halb, false, &mut |i, _, s, d| v.push((i, s, d)));
            for (i, s, d) in v {
                let s = t.s[0] + s + k.anfang;
                let takt = |lang: f32, frei: f32| { let t = (s / (lang + frei)) - floor_i(s / (lang + frei)) as f32; f32::from(t < lang / (lang + frei)) };
                let weiss_da = match k.art {
                    // (as the picture of its surface has them, stoffe.rs, stretched to its breadth)
                    Art::Autobahn => { let m = halb / 14.0; linie(d.abs() - 2.35 * m, 0.2, je).max(linie(d.abs() - 10.14 * m, 0.28, je)).max(linie(d.abs() - 6.25 * m, 0.16, je) * takt(6.0, 12.0)) }
                    Art::Haupt => linie(d.abs() - halb + 0.375, 0.14, je).max(linie(d, 0.14, je) * if bild == Some(ws::HAUPT_DURCH) { 1.0 } else { takt(4.0, 8.0) }),
                    Art::Neben if bild == Some(ws::NEBEN_MITTE) => linie(d, 0.15, je) * takt(4.0, 8.0),
                    Art::Neben => linie(d.abs() - halb + 0.35, 0.15, je),
                    Art::Rampe => linie(d.abs() - halb + 0.445, 0.165, je),
                    _ if p.mitte > 0.05 => linie(d.abs() - p.mitte - 0.22, 0.12, je).max(linie(d.abs() - 0.5 * (p.mitte + 0.25 + halb - 0.2), 0.12, je) * takt(3.0, 6.0)),
                    _ => linie(d - 0.5 * (p.parken[1] - p.parken[0]), 0.12, je) * takt(3.0, 6.0),
                };
                self.b.mische(i, weiss, 0.9 * weiss_da);
            }
        }
        // (where those on foot cross)
        for t in &teile {
            let k = t.k;
            for z in k.zebra.iter().filter(|z| { let m = 0.5 * (z[0] + z[1]); m >= t.s[0] && m < t.s[1] }) {
                let halb = k.breite(z[0])[0].min(k.breite(z[1])[0]);
                let mut x = -halb + 0.35;
                while x + 0.5 < halb - 0.1 {
                    if !(k.profil.mitte > 0.05 && x + 0.5 > -k.profil.mitte && x < k.profil.mitte && z[0] > k.gruen()[0] && z[1] < k.gruen()[1]) {
                        let p: Vec<P> = [(z[0], x), (z[0], x + 0.5), (z[1], x + 0.5), (z[1], x)].iter().map(|q| { let p = k.ort(q.0, q.1); self.b.an(k.um.0 + p.0, k.um.1 + p.1) }).collect();
                        let mut v: Vec<(usize, f32)> = Vec::new();
                        self.b.vieleck(&p, &mut |i, a| v.push((i, a)));
                        for (i, a) in v {
                            self.b.mische(i, weiss, 0.9 * a);
                        }
                    }
                    x += 1.0;
                }
            }
        }
    }

    /// grass where a crop would stand right beside a way
    fn saeumen(&mut self, gras: Vec<(usize, f32)>, c: Farbe) {
        for (i, a) in gras {
            if self.b.was[i].kraut == W_FRUCHT || self.b.je > 1.5 && self.b.hoch[i] > 0.3 && self.b.hoch[i] < 2.5 {
                let hell = 1.0 + 0.10 * self.r8[i] + 0.09 * self.r3[i];
                self.b.mische(i, mal(c, hell), a);
                if a > 0.5 {
                    self.b.was[i] = Was { stoff: S_WIESE, kraut: W_RAIN, dicht: 255, reihe: 0 };
                    self.b.hoch[i] = 0.1;
                }
            }
        }
    }

    /// a country road's verge, `t` of the way from the asphalt (0) to where the land begins (1): gravel, earth with tufts in it, grass; none of them ends along
    /// a line, the grass comes to the asphalt here and there
    fn bankett(&mut self, i: usize, t: f32, a: f32) {
        let je = self.b.je;
        let (x, z) = self.b.ort(i);
        let fein = if je < 0.5 { 0.55 * grad(x / 0.62, z / 0.62, 0x6B1) + 0.45 * grad(x / 0.21, z / 0.21, 0x6B2) + 0.25 * (self.b.korn(i, 0x6B3) - 0.5) } else { 0.0 };
        let u = t + 0.34 * self.r3[i] + 0.20 * self.r8[i] + 0.42 * fein;
        let (kies, gras) = (smooth(0.62, 0.40, u), smooth(0.58, 0.80, u));
        let hell = 1.0 + 0.10 * self.r8[i] + 0.10 * self.r3[i] + 0.16 * fein;
        let c = misch(misch(lin([0.47, 0.41, 0.315]), lin([0.565, 0.540, 0.490]), kies), lin([0.425, 0.475, 0.270]), gras);
        let was = if gras > 0.5 {
            Was { stoff: S_WIESE, kraut: W_RAIN, dicht: 235, reihe: 0 }
        } else if kies > 0.5 {
            Was { stoff: S_KIES, kraut: W_RAIN, dicht: 45, reihe: 0 }
        } else {
            Was { stoff: S_ERDE, kraut: W_RAIN, dicht: 150, reihe: 0 }
        };
        self.weg(i, mal(c, hell), a, was);
    }

    /// a way's own ground at a texel: dry, nothing stands on it
    fn weg(&mut self, i: usize, c: Farbe, a: f32, w: Was) {
        self.setzen(i, c, a, w);
        self.b.nass[i] *= 1.0 - a;
        if a > 0.5 {
            self.b.hoch[i] = 0.0;
        }
    }

    fn bahn(&mut self) {
        let je = self.b.je;
        let schotter = self.t.an(ws::SCHOTTER);
        // (each track as the meshes near by have it: ../wege/schienen.rs)
        let mut gleise: Vec<(P, P)> = Vec::new();
        let k = self.b.kasten(8.0);
        let zelle = crate::bild_land::feines::zelle;
        let (z0, z1) = (zelle(k[0] as f64, k[1] as f64), zelle(k[2] as f64, k[3] as f64));
        for z in (z0.1 - 1..=z1.1 + 1).flat_map(|b| (z0.0 - 1..=z1.0 + 1).map(move |a| (a, b))) {
            for &(n, q) in self.w.schienen.korb.get(&z).map_or(&[][..], |v| &v[..]) {
                for t in self.w.schienen.von_oben(n as usize, q as usize, je > 3.0) {
                    let [a, b] = t.map(|p| self.b.an(p[0] as f32, p[1] as f32));
                    gleise.push((a, b));
                }
            }
        }
        for (a, b) in gleise {
            let mut v: Vec<(usize, f32, f32, f32)> = Vec::new();
            self.b.streifen(a, b, 2.5, false, &mut |i, c, s, d| v.push((i, c, s, d)));
            for (i, c, s, d) in v {
                let mut f = mal(schotter, 1.0 + 0.14 * self.r3[i] + 0.10 * self.r8[i]);
                if je < 0.8 {
                    f = misch(f, lin([0.40, 0.375, 0.34]), linien(s, 0.6, 0.26, je) * linie(d, 2.5, je));
                }
                f = misch(f, lin([0.56, 0.52, 0.48]), (linie(d - 0.753, 0.075, je) + linie(d + 0.753, 0.075, je)).min(1.0));
                self.setzen(i, f, c, Was { stoff: S_KIES, kraut: W_ACKER, dicht: 0, reihe: 0 });
                self.b.nass[i] *= 1.0 - c;
                if c > 0.5 {
                    self.b.hoch[i] = 0.0;
                }
            }
        }
    }

    // ---------------------------------------------------------------- what stands in the places

    /// near by, where the houses are no part of the map: nothing grows under their floors, up to the outer face of their walls, under drives, steps, porches
    fn unter_haeusern(&mut self) {
        let w = self.w;
        // (to see the check fail: t_innen.rs)
        if self.b.je >= KRONEN_AB || crate::flag("--gras-im-haus") {
            return;
        }
        let k = self.b.kasten(0.0);
        let weit = self.b.kasten(8.0);
        for o in w.orte.kasten(weit) {
            let mut da: Vec<(u32, f32)> = Vec::new();
            let mut nah: Vec<game2_core::zerstoerung::HausNr> = Vec::new();
            garten::grundrisse(w, o as usize, weit, &mut |nr, u| {
                // (between the kinds' texels it thins out over a foot: behind a thin wall none may be left of that)
                let mehr = (0.32 - u.dick).max(0.0);
                match u.rund {
                    Some((m, r)) => self.b.scheibe(self.b.an(m.0, m.1), r + mehr, &mut |i, a, _, _| da.push((i as u32, a))),
                    None => self.b.vieleck(&u.weiter(mehr).map(|e| self.b.an(e.0, e.1)), &mut |i, a| da.push((i as u32, a))),
                }
                if nah.last() != Some(&nr) {
                    nah.push(nr);
                }
            });
            // (farther off nobody tells a step from the grass on it)
            if self.b.je < 0.3 {
                for nr in nah {
                    for p in garten::platten(w, nr).iter() {
                        let q = [p[0], p[1], p[2], p[3]];
                        if q.iter().all(|q| q.0 < k[0]) || q.iter().all(|q| q.0 > k[2]) || q.iter().all(|q| q.1 < k[1]) || q.iter().all(|q| q.1 > k[3]) {
                            continue;
                        }
                        self.b.vieleck(&q.map(|e| self.b.an(e.0, e.1)), &mut |i, a| da.push((i as u32, a)));
                    }
                }
            }
            for (i, a) in da {
                if a > 0.5 {
                    let q = &mut self.b.was[i as usize];
                    (q.kraut, q.dicht) = (W_ACKER, 0);
                }
            }
        }
    }

    fn haeuser(&mut self) {
        let w = self.w;
        let l = w.l;
        let je = self.b.je;
        if je < KRONEN_AB {
            return;
        }
        let k = self.b.kasten(12.0);
        let (kaputt, erde, kahl) = (w.schaden.lock().clone(), w.erde(), w.kahl.lock().clone());
        let mut brand: Vec<(u32, &game2_core::zerstoerung::Schaden)> = Vec::new();
        for o in w.orte.kasten(k) {
            let ort = &l.orte[o as usize];
            brand.clear();
            for (h, haus) in ort.bestand.haeuser.iter().enumerate() {
                if ort.x + haus.x < k[0] - haus.r || ort.x + haus.x > k[2] + haus.r || ort.z + haus.z < k[1] - haus.r || ort.z + haus.z > k[3] + haus.r {
                    continue;
                }
                let schaden = if kaputt.is_empty() { None } else { kaputt.get(&(o as u16, h as u32)).filter(|s| s.klasse != game2_core::zerstoerung::Klasse::Heil) };
                brand.extend(schaden.filter(|s| s.klasse >= game2_core::zerstoerung::Klasse::Ausgebrannt).map(|s| (h as u32, &**s)));
                for t in ort.bestand.teile(haus) {
                    let ecken = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| { let e = t.ecke(a, b); self.b.an(ort.x + e.0, ort.z + e.1) });
                    let flach = matches!(t.dach, Dachform::Flach | Dachform::Ohne | Dachform::Shed);
                    let wurf = haus.wurf ^ (h as u32) << 3;
                    let c = if t.dach == Dachform::Flach { if wurf & 0x300 == 0 { haeuser::farben::DACH_BITUMEN } else { haeuser::farben::DACH_KIES } } else { haeuser::farben::dachfarbe(t.dachfarbe) };
                    let c = mal(lin(c), 0.94 + 0.12 * unit(wurf, 1));
                    let (hin, mx, mz) = (t.hin, ort.x + t.x, ort.z + t.z);
                    let m = self.b.an(mx, mz);
                    let mut v: Vec<(usize, f32)> = Vec::new();
                    if t.hat(merkmal::RUND) {
                        self.b.scheibe(m, 0.5 * t.breit, &mut |i, a, _, _| v.push((i, a)));
                    } else {
                        self.b.vieleck(&ecken, &mut |i, a| v.push((i, a)));
                    }
                    for (i, a) in v {
                        let q = self.b.mitte(i);
                        let (dx, dz) = (q.0 - m.0, q.1 - m.1);
                        let (u, v) = (dz * hin.0 - dx * hin.1, dx * hin.0 + dz * hin.1);
                        // (its ridge along the front or across it)
                        let s = if t.laengs { v.abs() / (0.5 * t.tief) } else { u.abs() / (0.5 * t.breit) };
                        let y = t.traufe() + if flach { 0.0 } else { t.dachhoch * (1.0 - s).clamp(0.0, 1.0) };
                        let (c, y) = schaden.map_or((c, y), |s| super::truemmer::dach(s, wurf, (u, v), (0.5 * t.breit, 0.5 * t.tief), (c, y, t.traufe()), je));
                        if y < self.b.hoch[i] {
                            continue;
                        }
                        self.b.mische(i, mal(c, 1.0 + 0.10 * (self.b.korn(i, 0x6D4) - 0.5)), a);
                        self.b.hoch[i] += (y - self.b.hoch[i]) * a;
                        self.b.nass[i] *= 1.0 - a;
                        if a > 0.5 {
                            self.b.was[i] = Was { stoff: 0, kraut: W_ACKER, dicht: 0, reihe: 0 };
                        }
                    }
                }
            }
            for (n, t) in ort.bestand.baeume.iter().enumerate() {
                if ort.x + t.x < k[0] || ort.x + t.x > k[2] || ort.z + t.z < k[1] || ort.z + t.z > k[3] || w.ortsbild[o as usize].fehlt(n as u32) || super::truemmer::kahl(&erde.schicht, ort.x + t.x, ort.z + t.z) {
                    continue;
                }
                // (what fire left of it: a bare one is next to nothing from above)
                let rest = kahl.get(&haeuser::zellen::stelle((ort.x + t.x, ort.z + t.z))).map(|k| k.2).max(brand.iter().filter_map(|(h, s)| game2_core::land_boden::versengt(&ort.bestand, *h as usize, s, t.x, t.z)).max());
                if rest.is_some_and(|r| r > game2_core::land_boden::Baumrest::Braun) {
                    continue;
                }
                let p = self.b.an(ort.x + t.x, ort.z + t.z);
                self.baum(p, t.art, t.hoch, kronenradius(t.art, Wuchs::Frei, t.hoch), (n as u32).wrapping_mul(0x9E37_79B1), rest.is_some());
            }
        }
    }

    // ---------------------------------------------------------------- the edges of the region's own map

    /// beyond the region: green, wood here and there
    fn draussen(&mut self) {
        let salz = self.w.l.salz;
        let k = self.b.kasten(0.0);
        if k[0] as f64 >= X0 && k[2] as f64 <= X1 && k[1] as f64 >= Z0 && k[3] as f64 <= Z1 {
            return;
        }
        let gras = [lin([0.415, 0.485, 0.260]), lin([0.480, 0.510, 0.300])];
        let wald = mal(krone(landstrich::typen::Baumart::Fichte), 0.86);
        let laub = mal(krone(landstrich::typen::Baumart::Buche), 0.86);
        let uneben = (10.0 / self.b.je).min(1.0);
        for i in 0..N * N {
            let (x, z) = self.b.ort(i);
            let Some((w, d)) = aussen(salz, x, z) else { continue };
            // (the sea and the rivers go on as they are at the edge)
            let r = crate::bild_land::im_land(x as f64, z as f64).map(|v| v as f32);
            let meer = self.w.l.wasser.see_nr(r[0], r[1]).is_some_and(|s| s.0 < 0.0 && self.w.l.wasser.seen[s.1 as usize].art == landstrich::seen::Seeart::Meer);
            // (rivers and lakes are lost among the hills)
            // (a ditch would be a line drawn with a ruler out there)
            if meer || d < 6500.0 && self.w.l.wasser.nass(r[0], r[1], 0.0) && self.w.l.wasser.lauf(r[0], r[1]).is_none_or(|q| q.0.halb[0] > 9.0) {
                self.b.farbe[i] = lin(if meer { [0.115, 0.235, 0.275] } else { [0.165, 0.205, 0.165] });
                (self.b.hoch[i], self.b.nass[i], self.b.was[i]) = (0.0, 1.0, Was { stoff: 0, kraut: W_ACKER, dicht: 0, reihe: 0 });
                continue;
            }
            let (r31, r130, r700) = (self.r31[i], self.r130[i], self.r700[i]);
            let k = 0.5 * (self.b.korn(i, 0x6D1) + self.b.korn(i, 0x6D2)) - 0.5;
            // (pastures and meadows, some mown: broad patches, none like the one beside it)
            let weit = grad(x / 2700.0, z / 2700.0, salz ^ 0x7F5);
            let wiese = mal(misch(gras[0], gras[1], (0.5 + 0.7 * r700 + 0.5 * weit + 0.3 * r130).clamp(0.0, 1.0)), 1.0 + 0.10 * r31 + 0.12 * r130 + 0.14 * weit);
            let baeume = mal(misch(wald, laub, smooth(-0.45, 0.45, r700 + 0.8 * weit + 0.3 * r130)), farben::KRONENSCHATTEN * (1.0 + 0.12 * r130 + 0.75 * k * uneben));
            self.b.farbe[i] = misch(wiese, baeume, w);
            self.b.hoch[i] = 19.0 * w * (0.92 + 0.2 * k * uneben);
            self.b.nass[i] = 0.0;
            self.b.was[i] = Was { stoff: if w > 0.5 { S_LAUB } else { S_WIESE }, kraut: W_WEIDE, dicht: if w > 0.5 { 0 } else { 255 }, reihe: 0 };
        }
    }

    /// on an airfield's own map its own ground shows
    fn platz(&mut self) {
        let eigen = self.w.platz.clone();
        let heide = Heide::neu(self.w.l.salz, self.b.je);
        for i in 0..N * N {
            let (x, z) = self.b.ort(i);
            let r = (x as f64 - flugplatz::platz(x as f64)).abs().max((z as f64).abs());
            if r >= FLUR_AB {
                continue;
            }
            let da = stufe(FLUR_AB - 26.0, FLUR_AB, r) as f32;
            if let Some(g) = &eigen {
                self.platzboden(g, &heide, i, x, z, da);
                continue;
            }
            self.b.anteil[i] = da;
            // (its woods are painted from half a metre a texel on: from the air their few trees alone would leave the ground bare, and it has to be the
            // same wood as the region's round it)
            if self.b.je < PLATZ_KARTE {
                continue;
            }
            let wald = smooth(0.42, 0.66, vorwald::wald(x as f64 - flugplatz::platz(x as f64), z as f64) as f32);
            if wald <= 0.0 {
                continue;
            }
            let je = self.b.je;
            let k = if je > BESTAND_AB { 0.5 * (self.b.korn(i, 0x6D1) + self.b.korn(i, 0x6D2)) - 0.5 } else { grad(x / 4.6, z / 4.6, self.w.l.salz ^ 0x6D7) };
            let uneben = (10.0 / je).min(1.0);
            let c = mal(farben::platzwald(), 1.0 + 0.10 * self.r130[i] + 0.10 * self.r31[i] + 0.75 * k * uneben);
            let teil = wald * (1.0 - da) / (wald * (1.0 - da) + da).max(1e-3);
            self.b.farbe[i] = misch(self.b.farbe[i], c, teil);
            self.b.nass[i] *= 1.0 - teil;
            if teil > 0.5 {
                self.b.was[i] = Was { stoff: 0, kraut: W_ACKER, dicht: 0, reihe: 0 };
                self.b.hoch[i] = if je > KRONEN_AB { 11.0 * wald * (0.94 + 0.30 * k * uneben) } else { 0.0 };
            }
            self.b.anteil[i] = da + (1.0 - da) * wald;
        }
    }

    /// an airfield's ground as the region's is painted: its heath the same heath, short grass, sand, earth; its woods; the banks of its river
    fn platzboden(&mut self, g: &munster::Gelaende, heide: &Heide, i: usize, x: f32, z: f32, da: f32) {
        let je = self.b.je;
        let (px, pz) = (x as f64, z as f64);
        let u = px - flugplatz::platz(px);
        let (r3, r8, r31, r130) = (self.r3[i], self.r8[i], self.r31[i], self.r130[i]);
        let korn = self.b.korn(i, 0x6A6) - 0.5;
        // ---- what grows there: heather, grass, sand, earth, between the points of its raster
        let mut w = [0.0f32; 4];
        if je < 1.5 {
            let (a, b) = (landstrich::noise::floor_i(u as f32), landstrich::noise::floor_i(z));
            let (s, t) = (u as f32 - a as f32, z - b as f32);
            for (p, q, k) in [(0, 0, (1.0 - s) * (1.0 - t)), (1, 0, s * (1.0 - t)), (0, 1, (1.0 - s) * t), (1, 1, s * t)] {
                let v = g.boden((a + p) as f64 + 0.01, (b + q) as f64 + 0.01);
                for n in 0..4 {
                    w[n] += k * v[n] as f32 / 255.0;
                }
            }
        } else {
            w = g.boden(u, pz).map(|v| v as f32 / 255.0);
        }
        // (what is most of it wins, its border frays)
        let v = [w[0] + 0.10 * r3 + 0.08 * korn, w[1], w[2] + 0.06 * r3, w[3] - 0.06 * r3];
        let top = v.iter().fold(0.0f32, |a, b| a.max(*b));
        let v = v.map(|v| (v - top + 0.22).max(0.0));
        let alle = v.iter().sum::<f32>().max(1e-4);
        let hell = 1.0 + 0.10 * r8 + 0.09 * r3 + 0.07 * r31 + 0.06 * korn;
        let kurz = mal(misch(lin([0.455, 0.475, 0.275]), lin([0.520, 0.505, 0.325]), smooth(-0.4, 0.4, r130 + 0.7 * r31 + 0.4 * r8)), hell);
        let (hc, hw) = heide.an(x, z, r3, r8, korn);
        let teile = [hc, kurz, mal(lin([0.620, 0.545, 0.415]), hell), mal(lin([0.420, 0.350, 0.255]), hell)];
        let mut c = [0.0f32; 3];
        for (t, v) in teile.iter().zip(v) {
            for k in 0..3 {
                c[k] += t[k] * v / alle;
            }
        }
        let meist = (0..4).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap_or(1);
        let mut was = [hw, Was { stoff: S_WIESE, kraut: W_RAIN, dicht: 245, reihe: 0 }, Was { stoff: S_SAND, kraut: W_FELS, dicht: 40, reihe: 0 }, Was { stoff: S_ERDE, kraut: W_BRACHE, dicht: 90, reihe: 0 }][meist];
        let (mut hoch, mut nass) = (0.1, 0.0);
        // ---- its woods: from above their crowns, near by needles and what grows in the half light
        let wald = smooth(0.42, 0.66, vorwald::wald(u, pz) as f32);
        if wald > 0.0 {
            if je < PLATZ_KARTE {
                let moos = ((r8 * 0.7 - 0.02) * 4.0).clamp(0.0, 1.0);
                c = misch(c, mal(misch(lin([0.325, 0.255, 0.185]), lin([0.262, 0.305, 0.150]), 0.10 + 0.6 * moos), hell), wald);
                if wald > 0.5 {
                    was = Was { stoff: S_NADELN, kraut: if moos > 0.45 { W_BEEREN } else { W_NADELN }, dicht: 200, reihe: 0 };
                }
            } else {
                let k = if je > BESTAND_AB { 0.5 * (self.b.korn(i, 0x6D1) + self.b.korn(i, 0x6D2)) - 0.5 } else { grad(x / 4.6, z / 4.6, self.w.l.salz ^ 0x6D7) };
                let uneben = (10.0 / je).min(1.0);
                c = misch(c, mal(farben::platzwald(), 1.0 + 0.10 * r130 + 0.10 * r31 + 0.75 * k * uneben), wald);
                if wald > 0.5 {
                    was = Was { stoff: 0, kraut: W_ACKER, dicht: 0, reihe: 0 };
                    hoch = if je > KRONEN_AB { 11.0 * wald * (0.94 + 0.30 * k * uneben) } else { 0.0 };
                }
            }
        }
        // ---- its river: reeds in the shallows, its bed under the water
        if u > 640.0 && let Some(s) = g.spiegel(px, pz) {
            let tief = s - g.hoehe(px, pz);
            if tief > -0.30 {
                c = misch(c, lin([0.33, 0.33, 0.24]), stufe(-0.30, 0.05, tief) as f32);
                nass = 0.5 * stufe(-0.20, 0.10, tief) as f32;
                was = if tief < 0.45 { Was { stoff: S_MOOR, kraut: W_SCHILF, dicht: 160, reihe: 0 } } else { Was { stoff: S_KIES, kraut: W_ACKER, dicht: 0, reihe: 0 } };
                hoch = 0.0;
            }
        }
        // (towards the region's own ground)
        self.b.farbe[i] = misch(c, self.b.farbe[i], da);
        self.b.nass[i] = nass + (self.b.nass[i] - nass) * da;
        self.b.anteil[i] = 1.0;
        if da < 0.5 {
            self.b.was[i] = was;
            self.b.hoch[i] = hoch;
        }
    }

    // ---------------------------------------------------------------- how it stands

    fn fertig(self) -> Bild {
        let l = self.w.l;
        let b = &self.b;
        let je = b.je;
        if self.nur_platz {
            return Bild { farbe: alloc::vec![[0.1, 0.13, 0.05, 0.0]; GROUND_TILE * GROUND_TILE], form: alloc::vec![[0.0; 4]; GROUND_TILE * GROUND_TILE], was: alloc::vec![[0, W_KEINES, 255, 0]; GROUND_KINDS * GROUND_KINDS] };
        }
        // ---- the ground's slope: on a raster no finer than the ground is
        let g = if je < 1.0 { (1.0 / je + 0.5) as usize } else { 1 };
        let schritt = g as f32 * je;
        let hoehe = |x: f64, z: f64| -> f32 {
            let r = crate::bild_land::im_land(x, z);
            let h = if je > 6.0 { l.feld.spline(r[0] as f32, r[1] as f32) } else { boden(l, r[0], r[1]) as f32 };
            if r == [x, z] { h } else { crate::bild_land::draussen(l, x, z, r, h as f64) as f32 }
        };
        // (rubble and craters lean as well)
        let erde = self.w.erde();
        let da = je < 3.0 && { let k = b.kasten(4.0); erde.trifft(k.map(|v| v as f64), 2.0) };
        let hoehe = |x: f64, z: f64| if da { hoehe(x, z) + erde.hub(x, z) } else { hoehe(x, z) };
        let n = N / g + 4;
        let ort = |i: usize| [b.ecke[0] + ((i % n) as f64 - 1.0) * schritt as f64, b.ecke[1] + ((i / n) as f64 - 1.0) * schritt as f64];
        let h: Vec<f32> = (0..n * n).map(|i| { let p = ort(i); hoehe(p[0], p[1]) }).collect();
        // (over at least 2 m: what is smaller the terrain itself does not have)
        let q = if schritt < 1.5 { 1 } else { 0 };
        let steigung = |i: usize, k: usize| -> [f32; 2] {
            let (i, k) = (i.clamp(1, n - 2), k.clamp(1, n - 2));
            let _ = q;
            [(h[k * n + i + 1] - h[k * n + i - 1]) / (2.0 * schritt), (h[(k + 1) * n + i] - h[(k - 1) * n + i]) / (2.0 * schritt)]
        };
        let minmod = |a: f32, b: f32| if a * b <= 0.0 { 0.0 } else if a.abs() < b.abs() { a } else { b };
        let oben = je > KRONEN_AB;
        let mut farbe = Vec::with_capacity(GROUND_TILE * GROUND_TILE);
        let mut form = Vec::with_capacity(GROUND_TILE * GROUND_TILE);
        for y in RAND..N - RAND {
            for x in RAND..N - RAND {
                let i = y * N + x;
                // (a texel's middle on that raster: its first point lies one step before the corner)
                let (u, v) = ((x as f32 + 0.5) / g as f32 + 1.0, (y as f32 + 0.5) / g as f32 + 1.0);
                let (a, c) = (u as usize, v as usize);
                let (s, t) = (u - a as f32, v - c as f32);
                let (p, q, r, w) = (steigung(a, c), steigung(a + 1, c), steigung(a, c + 1), steigung(a + 1, c + 1));
                let m = |k: usize| (p[k] * (1.0 - s) + q[k] * s) * (1.0 - t) + (r[k] * (1.0 - s) + w[k] * s) * t;
                let (mut gx, mut gz) = (m(0), m(1));
                let nass = b.nass[i].clamp(0.0, 1.0);
                if oben {
                    // ---- what stands there: as its own top leans, not the step at its edge
                    let e = 1.0 / je;
                    let o = |i: usize| b.hoch[i];
                    let (dx, dz) = (minmod(o(i + 1) - o(i), o(i) - o(i - 1)) * e, minmod(o(i + N) - o(i), o(i) - o(i - N)) * e);
                    let k = 1.0 / (1.0 + 0.6 * (dx.abs() + dz.abs()));
                    (gx, gz) = (gx + dx * k, gz + dz * k);
                }
                // (water lies level)
                (gx, gz) = (gx * (1.0 - nass), gz * (1.0 - nass));
                let l = 1.0 / sqrt_fast(1.0 + gx * gx + gz * gz);
                form.push([-gx * l, -gz * l, b.hoch[i], nass]);
                let f = b.farbe[i];
                farbe.push([f[0], f[1], f[2], b.anteil[i]]);
            }
        }
        // ---- the kinds: of four texels what most of them have, as dense as it is in them together (the plants stand up to a line between them, not to a
        // stair of texels: plants.wgsl plant_map)
        let was = (0..GROUND_KINDS * GROUND_KINDS).map(|i| {
            let (x, y) = (RAND + 2 * (i % GROUND_KINDS), RAND + 2 * (i / GROUND_KINDS));
            let o = [y * N + x, y * N + x + 1, (y + 1) * N + x, (y + 1) * N + x + 1];
            let v = o.map(|i| if b.anteil[i] < 0.5 { Was { stoff: 0, kraut: W_KEINES, dicht: 255, reihe: 0 } } else { b.was[i] });
            let w = v[3];
            if v.iter().all(|q| *q == w) {
                return [w.stoff, w.kraut, w.dicht, w.reihe];
            }
            let summe = |k: u8| v.iter().filter(|q| q.kraut == k).map(|q| q.dicht as u32 + 1).sum::<u32>();
            let kraut = v.iter().map(|q| q.kraut).max_by_key(|k| (summe(*k), *k == w.kraut)).unwrap_or(w.kraut);
            let dicht = v.iter().filter(|q| q.kraut == kraut).map(|q| q.dicht as u32).sum::<u32>() / 4;
            let stoff = v.iter().max_by_key(|a| (v.iter().filter(|q| q.stoff == a.stoff).count(), a.stoff == w.stoff)).map_or(w, |q| *q);
            [stoff.stoff, kraut, dicht as u8, stoff.reihe]
        }).collect();
        Bild { farbe, form, was }
    }
}

/// what a way is made of: the material of its mesh, the map's
fn weg_aus(a: Art) -> (crate::bild_land::Stoff, u8) {
    match a {
        Art::Autobahn | Art::Rampe => (ws::RAMPE, S_ASPHALT),
        Art::Haupt => (ws::HAUPT_DURCH, S_ASPHALT),
        Art::Neben => (ws::NEBEN_RAND, S_ASPHALT),
        Art::Weg => (ws::WEG, S_KIES),
        Art::Feldweg => (ws::SPUR, S_ERDE),
        Art::Waldweg => (ws::WALDWEG, S_KIES),
        Art::Strich => (ws::STRICH, S_ASPHALT),
        Art::Asphalt => (ws::ASPHALT, S_ASPHALT),
        Art::Pflaster => (ws::PFLASTER, S_PFLASTER),
        Art::Kopfstein => (ws::KOPFSTEIN, S_PFLASTER),
        Art::Platten => (ws::PLATTEN, S_PFLASTER),
        Art::Kies => (ws::KIES, S_KIES),
        Art::Erde => (ws::ERDE, S_ERDE),
    }
}
