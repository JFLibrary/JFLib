// bild_land/karte -- the land's map from above: the ground one sees from the wheel to the horizon (render3d's GroundMap; docs/GAME2.md "Ein Boden aus einem
// Guss").  Eleven levels about the eye, 6 cm to 64 m a texel, each twice as coarse as the one before it, all painted from the same data: a place has one
// colour however far away it is, it only grows sharper.
//
//   pinsel   a tile while it is painted
//   farben   the colours of everything from above, for the map and for the trees
//   malen    a tile from the land's data
//   heide    the heath
//   garten   what lies right about a building: no grass under its floors; lawns, beds
//   ferne    the three coarsest levels, once for the whole region while it is made
//   stoffe   what the ground is made of near by
//   truemmer rubble, craters, roofs that are gone
//   probe    the map as a picture without a GPU: game2 --bodenkarte DIR
//
//   Bodenkarte   which tiles there have to be, on their way through the queue (../schlange.rs), up, faded in; those that were left are kept a while

pub mod belaege;
pub mod farben;
pub mod ferne;
pub mod garten;
pub mod heide;
pub mod malen;
pub mod pinsel;
pub mod probe;
pub mod stoffe;
pub mod truemmer;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::Ordering;

use physics::Vec3;
use render3d::{GroundCrowns, GroundMap, GroundTile, Renderer, Scene, GROUND_TILE};

use super::schlange::{Art, Blick, Nr, Schlange, Strom, Zeitmass};
use super::wege::floor;
use super::Welt;
use farben::Toene;
use ferne::{Ferne, STUFEN as FERNE};

/// the finest texel (m), how many levels, how many of them have kinds (what grows, what it is made of)
const FEIN: f64 = 1.0 / 16.0;
const STUFEN: usize = 11;
const ARTEN: usize = 6;
const N: i64 = 16;
/// a tile fades in over so long (µs)
const BLENDE: u64 = 380_000;
/// so many tiles are kept in memory after one has left them (some 85 kB each)
const BEHALTEN: usize = 3600;

struct Stufe {
    anfang: Option<[i64; 2]>,
    /// what is there: since when (µs; 0: long ago)
    da: BTreeMap<Nr, u64>,
    strom: Strom<(u32, Arc<GroundTile>)>,
    /// tiles over ground that changed since they were painted: from which number of Welt::stempel on they are right, when they went up last (µs)
    anders: BTreeMap<Nr, (u32, u64)>,
}

/// a tile whose ground still changes is painted no more often than that (µs)
const PAUSE: u64 = 350_000;
/// from this level on (2 m a texel) a change waits until a square's houses are at rest (../ferne.rs)
pub const GROB: usize = 5;

pub struct Bodenkarte {
    stufen: Vec<Stufe>,
    ferne: Ferne,
    toene: Arc<Toene>,
    bloecke: bool,
    /// tiles by level and place, when each was asked for the last time
    alt: BTreeMap<(u8, Nr), (u64, Arc<GroundTile>)>,
    bild: u64,
    auge: Vec3,
    neu: bool,
    /// (for the measurements) tiles that went up
    pub hinauf: usize,
}

impl Bodenkarte {
    /// before anything of it is shown: the coarse levels of the whole region, the materials
    pub fn neu(r: &mut Renderer, s: &mut Scene, w: &Welt, toene: Toene) -> gpu::Result<Bodenkarte> {
        let bloecke = r.compressed_textures();
        let t0 = plat::time_us();
        let ferne = Ferne::neu(w, &toene, bloecke);
        let t1 = plat::time_us();
        let mut map = GroundMap::new(FEIN, STUFEN as u32);
        (map.tiles, map.kinds, map.materials) = (N as u32, ARTEN as u32, stoffe::laden(r)?);
        // (the soil between rows: farther off the field is what stands on it, and from above its plants end sooner: plants.wgsl)
        map.own = [20.0, 58.0];
        // (where the cascades end; from 1 m a texel on the map knows trees and houses: malen.rs)
        (map.shadows, map.shadow_level) = ([88.0, 118.0], 4);
        // (woods as their trees are lit: baeume/mod.rs; those fade out from here to there: baeume/horste.rs BIS; where the map is held against them it is as it is behind them)
        map.crowns = Some(GroundCrowns { through: super::baeume::DURCH[0], side: farben::waldrand(), from: if crate::flag("--farben") { [500.0, 700.0] } else { [3300.0, 5300.0] } });
        // (t_feld_bilder.rs holds the crops against their fields' colour, not against the soil one sees between them near by)
        if crate::arg("--felder").is_some_and(|f| f.contains("farben")) {
            map.own = [0.0, 0.01];
        }
        s.set_ground_map(r, Some(&map))?;
        crate::out(&alloc::format!("  die Bodenkarte: {:.1} s für die Ferne ({:.0} MB im Speicher), {:.1} s für den Boden nah; {:.0} MB auf der Karte\n", (t1 - t0) as f64 / 1e6, ferne.bytes as f64 / 1e6, (plat::time_us() - t1) as f64 / 1e6, s.ground_map().map_or(0, |m| m.1) as f64 / 1e6));
        let stufen = (0..STUFEN).map(|k| Stufe { anfang: None, da: BTreeMap::new(), strom: Strom::neu(Art::Karte, k as u32), anders: BTreeMap::new() }).collect();
        Ok(Bodenkarte { stufen, ferne, toene: Arc::new(toene), bloecke, alt: BTreeMap::new(), bild: 0, auge: Vec3::ZERO, neu: true, hinauf: 0 })
    }

    /// a texel of a level (m), a tile
    fn je(k: usize) -> f64 {
        FEIN * (1u64 << k) as f64
    }

    /// so far from the eye a level's texels are of any use: nearer they would be finer than a third of a pixel
    fn weit(k: usize, b: &Blick) -> f64 {
        // (a finer one that is not wanted for its texels is not wanted at all; the coarse ones are always there)
        if k + FERNE >= STUFEN { f64::MAX } else { Bodenkarte::je(k) / (0.30 * b.pixel) }
    }

    pub fn setzen(&mut self, s: &mut Scene, w: &Arc<Welt>, sch: &Schlange, b: &Blick, sofort: bool, zeit: &Zeitmass) -> gpu::Result<()> {
        let jetzt = plat::time_us();
        self.bild += 1;
        // (somewhere else at once: nothing to fade)
        let sprung = self.neu || (b.auge - self.auge).length() > 400.0;
        (self.auge, self.neu) = (b.auge, false);
        let mut platz = if sofort { usize::MAX } else { s.ground_room() };
        // (from coarse to fine: the finer ones lie over them)
        for k in (0..STUFEN).rev() {
            let seite = GROUND_TILE as f64 * Bodenkarte::je(k);
            // ---- the window follows the eye, a little ahead of it where one flies; it moves when the eye is well off its middle
            let voraus = |v: f64| (v * 1.2).clamp(-0.12 * N as f64 * seite, 0.12 * N as f64 * seite);
            let mitte = [(b.auge.x + voraus(b.tempo.x)) / seite, (b.auge.z + voraus(b.tempo.z)) / seite];
            let st = &mut self.stufen[k];
            let soll = mitte.map(|m| floor(m + 0.5) as i64 - N / 2);
            let weg = st.anfang.is_none_or(|a| (0..2).any(|i| (mitte[i] - (a[i] + N / 2) as f64).abs() > 0.80));
            if weg {
                st.anfang = Some(soll);
                s.move_ground(k as u32, soll)?;
                let innen = |n: &Nr| (0..2).all(|i| { let v = [n.0, n.1][i] as i64; v >= soll[i] && v < soll[i] + N });
                st.da.retain(|n, _| innen(n));
                let alt = &mut self.alt;
                st.anders.retain(|n, _| innen(n) || { alt.remove(&(k as u8, *n)); false });
            }
            let Some(a) = st.anfang else { continue };
            // ---- what is missing; what is known already goes up at once
            let weit = Bodenkarte::weit(k, b);
            let mut soll: Vec<(Nr, f32)> = Vec::new();
            let mut sofort_da: Vec<(Nr, Arc<GroundTile>)> = Vec::new();
            for q in 0..N * N {
                let n = ((a[0] + q % N) as i32, (a[1] + q / N) as i32);
                let anders = st.anders.get(&n);
                if st.da.contains_key(&n) && anders.is_none_or(|a| !sofort && jetzt < a.1 + PAUSE) {
                    continue;
                }
                let (x, z) = (n.0 as f64 * seite, n.1 as f64 * seite);
                if b.weg_bald(x, z, seite, 5.0) > weit {
                    continue;
                }
                let stufe = (k + FERNE).checked_sub(STUFEN);
                if let Some(t) = stufe.and_then(|f| self.ferne.an(f, n)) {
                    sofort_da.push((n, t));
                } else if anders.is_some() {
                    soll.push((n, b.fehlt(x, z, seite, 2.0 * Bodenkarte::je(k)).clamp(1.0, 60.0)));
                } else if let Some(t) = self.alt.get_mut(&(k as u8, n)) {
                    t.0 = self.bild;
                    sofort_da.push((n, t.1.clone()));
                } else {
                    // (without it texels twice as large show; the finest matter only right before the wheels)
                    soll.push((n, b.fehlt(x, z, seite, 2.0 * Bodenkarte::je(k)).min(60.0)));
                }
            }
            {
                let (w, t, bloecke) = (w.clone(), self.toene.clone(), self.bloecke);
                st.strom.weiter(sch, soll, sofort, move |n| {
                    let nr = w.stempel.load(Ordering::Acquire);
                    (nr, Arc::new(malen::malen(&w, &t, Bodenkarte::je(k), [n.0 as i64, n.1 as i64]).packen(k < ARTEN, bloecke)))
                });
            }
            // ---- up with them (one whose ground changed takes the old one's place, at once: nothing coarser shows through)
            let mut neu: BTreeSet<Nr> = BTreeSet::new();
            for (n, (nr, t)) in st.strom.warten.drain(..) {
                if let Some(a) = st.anders.get_mut(&n) {
                    a.1 = jetzt;
                    if a.0 <= nr {
                        st.anders.remove(&n);
                    }
                }
                neu.insert(n);
                self.alt.insert((k as u8, n), (self.bild, t.clone()));
                sofort_da.push((n, t));
            }
            for (n, t) in sofort_da {
                if platz == 0 || !zeit.frei() && k + FERNE < STUFEN {
                    break;
                }
                let at = [n.0 as i64, n.1 as i64];
                if at[0] < a[0] || at[1] < a[1] || at[0] >= a[0] + N || at[1] >= a[1] + N || st.da.contains_key(&n) && !neu.contains(&n) {
                    continue;
                }
                let ersatz = st.da.contains_key(&n);
                if !s.put_ground_tile(k as u32, at, &t, sofort)? {
                    platz = 0;
                    break;
                }
                platz = platz.saturating_sub(1);
                self.hinauf += 1;
                st.da.insert(n, if sofort || sprung || ersatz { 0 } else { jetzt });
                if sofort || sprung || ersatz {
                    s.fade_ground_tile(k as u32, at, 1.0)?;
                }
            }
            // ---- those that fade in
            for (n, seit) in st.da.iter_mut().filter(|d| *d.1 != 0) {
                let t = (jetzt.saturating_sub(*seit) as f32 / BLENDE as f32).min(1.0);
                s.fade_ground_tile(k as u32, [n.0 as i64, n.1 as i64], t * t * (3.0 - 2.0 * t))?;
                if t >= 1.0 {
                    *seit = 0;
                }
            }
        }
        // ---- what nobody asked for in a long time goes
        if self.alt.len() > BEHALTEN + BEHALTEN / 8 {
            let mut v: Vec<u64> = self.alt.values().map(|a| a.0).collect();
            v.sort_unstable();
            let grenze = v[v.len() - BEHALTEN];
            self.alt.retain(|_, a| a.0 >= grenze);
        }
        Ok(())
    }

    /// the ground changed there (metres; `stempel`: Welt::stempel after that): the tiles of levels `von` .. `bis` over it are painted again
    pub fn anders(&mut self, f: [i32; 4], stempel: u32, von: usize, bis: usize) {
        for k in von..bis.min(STUFEN - FERNE) {
            let seite = GROUND_TILE as f64 * Bodenkarte::je(k);
            let st = &mut self.stufen[k];
            // (a tile knows two texels of its neighbours)
            let r = 2.0 * Bodenkarte::je(k);
            let an = |v: f64| floor(v / seite) as i32;
            for z in an(f[1] as f64 - r)..=an(f[3] as f64 + r) {
                for x in an(f[0] as f64 - r)..=an(f[2] as f64 + r) {
                    self.alt.remove(&(k as u8, (x, z)));
                    if st.anfang.is_some_and(|a| (0..2).all(|i| { let v = [x, z][i] as i64; v >= a[i] && v < a[i] + N })) {
                        let a = st.anders.entry((x, z)).or_insert((stempel, 0));
                        a.0 = stempel;
                    }
                }
            }
        }
    }

    /// (for the measurements) for each distance the tiles that are missing where their texels would be about a pixel's
    pub fn fehlt(&self, b: &Blick) -> [usize; 3] {
        let mut out = [0; 3];
        for (k, st) in self.stufen.iter().enumerate() {
            let seite = GROUND_TILE as f64 * Bodenkarte::je(k);
            let Some(a) = st.anfang else { continue };
            for q in 0..N * N {
                let n = ((a[0] + q % N) as i32, (a[1] + q / N) as i32);
                let (x, z) = (n.0 as f64 * seite, n.1 as f64 * seite);
                let d = b.weg(x, z, seite);
                if st.da.contains_key(&n) || d * b.pixel > 1.5 * Bodenkarte::je(k) {
                    continue;
                }
                out[2] += 1;
                out[1] += usize::from(d < 3000.0);
                out[0] += usize::from(d < 1000.0);
            }
        }
        out
    }

    pub fn wartet(&self) -> usize {
        self.stufen.iter().map(|s| s.strom.warten.len()).sum()
    }

    pub fn stand(&self) -> alloc::string::String {
        alloc::format!("Bodenkarte: {} Kacheln da, {} im Speicher, {} hinauf", self.stufen.iter().map(|s| s.da.len()).sum::<usize>(), self.alt.len(), self.hinauf)
    }
}
