// bild_land/haeuser/zellen -- the nearer town: squares of 100 m (100 to a kilometre), made on the queue's threads (../schlange.rs), put up mesh by mesh
//
//   middle    all of a kilometre at once, when the eye comes within MITTE of it; the kilometre's far mesh goes when they are there
//   near      a square by itself within NAH; its middle one goes meanwhile

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::Vec3;
use render3d::{Instance, InstanceId, MaterialId, MeshId, Renderer, Scene, Transform};
use rt::sync::SpinLock;

use super::form::Bauplatz;
use super::modelle::{Modelle, Stelle, Zustand};
use super::{stoffe, Stufe};
use crate::bild_land::schlange::{Art, Blick, Schlange, Strom, Zeitmass};
use crate::bild_land::{netz_hin, ringe, Stoff, Welt, KACHEL};
use crate::bild_weite::{self as weite, Netz};
use game2_core::land_boden::Landfall;

/// squares a side of a kilometre
pub const TEILE: i32 = 10;
const SEITE: f64 = KACHEL / TEILE as f64;
/// from here on nearer: (there, gone again)
const MITTE: [f64; 2] = [1900.0, 2400.0];
const NAH: [f64; 2] = [155.0, 215.0];
/// so far away the middle stage has its dormers, balconies, chimneys; farther than the second it goes on without them (a dormer is less than two
/// texels there), at half its memory
const FEIN: [f64; 2] = [720.0, 980.0];

/// `--haus-stufen NEAR,MIDDLE`: other distances (m), to see whether one notices where a stage begins
fn weiten() -> [[f64; 2]; 2] {
    let v: Vec<f64> = crate::arg("--haus-stufen").map(|a| a.split(',').filter_map(|z| z.parse().ok()).collect()).unwrap_or_default();
    match v[..] {
        [n, m] => [[n, n * NAH[1] / NAH[0]], [m, m * MITTE[1] / MITTE[0]]],
        _ => [NAH, MITTE],
    }
}
/// faces narrower than this share their corners (form.rs `kleine`): near by, in the middle distance (m)
pub const KLEIN: [f32; 2] = [0.08, 1.45];
/// things and trees put in or taken out in a picture
const DINGE_JE_BILD: usize = 500;

pub type Teil = (Stoff, Netz);
/// a square: its number, the middle its points are about, its meshes, what stands there
type Fertig = ((i32, i32), [f64; 2], Vec<Teil>, Vec<Stelle>);

#[derive(Default)]
struct Platz {
    um: [f64; 2],
    teile: Vec<(MeshId, Stoff, Option<InstanceId>)>,
    /// where things stand; they are in the scene as `ids` as long as they are shown
    stellen: Vec<Stelle>,
    ids: Vec<InstanceId>,
    /// how many of `stellen` are in
    drin: usize,
    /// vertices (for the measurements)
    punkte: usize,
}

#[derive(Default)]
struct Kilometer {
    /// with all it has (FEIN)
    fein: bool,
    /// how many of its squares are still to be put up
    fehlt: usize,
    zellen: Vec<((i32, i32), Platz)>,
}

pub struct Zellen {
    /// from where on: (there, gone)
    nah_ab: [f64; 2],
    mitte_ab: [f64; 2],
    modelle: Option<Modelle>,
    mitte: BTreeMap<(i32, i32), Kilometer>,
    nah: BTreeMap<(i32, i32), Platz>,
    /// (when each was begun, what it is)
    strom_mitte: Strom<(u64, Vec<Fertig>)>,
    strom_nah: Strom<(u64, Fertig)>,
    /// made, not yet put up; the one that is just being put up
    warten: Vec<(bool, Fertig)>,
    gerade: Option<(bool, (i32, i32), Platz, Vec<Teil>)>,
    /// for the measurements: vertices now, the longest a kilometre and a square took (µs)
    pub punkte: usize,
    pub laengste: Arc<SpinLock<[u64; 2]>>,
    /// the longest it held a picture up: what goes, meshes put up, things put in (µs)
    pub haelt: [u64; 3],
    /// vertices put up so far
    pub hinauf: usize,
    /// the trees that lie: which way, since when; the things run over; how many of them and of the walls there were the last time
    liegt: BTreeMap<(i32, i32), ([f64; 2], f64)>,
    platt: BTreeSet<(i32, i32)>,
    platt_zahl: usize,
    /// those of them that fell over (lamps, signs): which way, since when
    gekippt: BTreeMap<(i32, i32), ([f64; 2], f64)>,
    /// squares, kilometres whose walls are no longer as they were made: they are made anew, the old ones stay until
    /// then; since when (µs: one that was begun before that is out of date already)
    alt_nah: BTreeMap<(i32, i32), u64>,
    alt_mitte: BTreeMap<(i32, i32), u64>,
}

fn ab(v: f64) -> i32 {
    let i = v as i32;
    if (i as f64) > v { i - 1 } else { i }
}

/// a tree by its place, to tenths of a metre (as game2_core land_boden.rs has it)
pub fn stelle(p: (f32, f32)) -> (i32, i32) {
    let z = |v: f32| ab(v as f64 * 10.0 + 0.5);
    (z(p.0), z(p.1))
}

impl Default for Zellen {
    fn default() -> Zellen {
        let [nah_ab, mitte_ab] = weiten();
        Zellen { nah_ab, mitte_ab, modelle: None, mitte: BTreeMap::new(), nah: BTreeMap::new(), strom_mitte: Strom::neu(Art::Ort, 0), strom_nah: Strom::neu(Art::OrtNah, 0), warten: Vec::new(), gerade: None, punkte: 0, laengste: Arc::new(SpinLock::new([0; 2])), haelt: [0; 3], hinauf: 0, liegt: BTreeMap::new(), platt: BTreeSet::new(), platt_zahl: 0, gekippt: BTreeMap::new(), alt_nah: BTreeMap::new(), alt_mitte: BTreeMap::new() }
    }
}

/// a kilometre's squares in the middle stage
fn mitte_bauen(w: &Welt, i: i32, k: i32, fein: bool) -> Vec<Fertig> {
    let stufe = if fein { Stufe::Mittel } else { Stufe::Weit };
    let e = w.ecke(i, k);
    let mut v: Vec<Fertig> = (0..TEILE * TEILE).map(|n| {
        let (a, b) = (n % TEILE, n / TEILE);
        ((i * TEILE + a, k * TEILE + b), [e[0] + (a as f64 + 0.5) * SEITE, e[1] + (b as f64 + 0.5) * SEITE], Vec::new(), Vec::new())
    }).collect();
    let mut plaetze: Vec<Bauplatz> = v.iter().map(|z| Bauplatz::sparsam(z.1, KLEIN[1])).collect();
    for &(o, h) in &w.an(i, k).haeuser {
        super::haus(w, &mut plaetze[in_zelle(w, i, k, o, h) as usize], o as usize, h as usize, stufe);
    }
    let zelle = |x: f64, z: f64| { let n = |v: f64| ((v / SEITE) as i32).clamp(0, TEILE - 1); (n(z - e[1]) * TEILE + n(x - e[0])) as usize };
    for (n, p) in plaetze.iter_mut().enumerate() {
        super::zaeune(w, p, i, k, stufe, &|x, z| zelle(x, z) == n);
    }
    // (about each square's own middle)
    let ohne = ohne();
    super::stellen(w, i, k, [0.0; 2], true, &|_, _| true, &mut |x, z, mut s| {
        if ohne[if s.was.0 >= 100 { 1 } else { 0 }] {
            return;
        }
        let q = &mut v[zelle(x, z)];
        (s.ort[0], s.ort[2]) = ((x - q.1[0]) as f32, (z - q.1[1]) as f32);
        q.3.push(s);
    });
    for (z, p) in v.iter_mut().zip(plaetze) {
        z.2 = fertig(p);
    }
    v.retain(|z| !z.2.is_empty() || !z.3.is_empty());
    v
}

/// (for the measurements) what a kilometre costs on this one thread: the middle stage, its most expensive near square; for each how
/// long it took (µs), its vertices, its indices
pub fn messen(w: &Welt, i: i32, k: i32) -> [(u64, usize, usize); 3] {
    let summe = |t: u64, v: &[Fertig]| (plat::time_us() - t, v.iter().flat_map(|f| &f.2).map(|m| m.1.0.len()).sum(), v.iter().flat_map(|f| &f.2).map(|m| m.1.3.len()).sum());
    let t = plat::time_us();
    let mitte = summe(t, &mitte_bauen(w, i, k, true));
    let t = plat::time_us();
    let weit = summe(t, &mitte_bauen(w, i, k, false));
    let nah = (0..TEILE * TEILE).map(|n| { let t = plat::time_us(); summe(t, &[nah_bauen(w, (i * TEILE + n % TEILE, k * TEILE + n / TEILE))]) }).max().unwrap_or_default();
    [mitte, nah, weit]
}

/// (for tests) a kilometre's buildings and fences as one sees them from near by: meshes about [f64; 2]
pub fn proben(w: &Welt, i: i32, k: i32) -> Vec<([f64; 2], Vec<Teil>)> {
    (0..TEILE * TEILE).map(|n| { let f = nah_bauen(w, (i * TEILE + n % TEILE, k * TEILE + n / TEILE)); (f.1, f.2) }).collect()
}

/// (without a card: t_malen.rs) a square near by, a kilometre's squares in the middle stage: each its middle, its meshes, what stands there
#[allow(clippy::type_complexity)]
pub fn nah_malen(w: &Welt, z: (i32, i32)) -> ([f64; 2], Vec<Teil>, Vec<Stelle>) {
    let f = nah_bauen(w, z);
    (f.1, f.2, f.3)
}

#[allow(clippy::type_complexity)]
pub fn mitte_malen(w: &Welt, i: i32, k: i32) -> Vec<((i32, i32), [f64; 2], Vec<Teil>, Vec<Stelle>)> {
    mitte_bauen(w, i, k, true)
}

/// (without the game: t_hausbild.rs) the squares near by that reach within `r` of a place, how far the near stage reaches
pub fn nah_um(w: &Welt, o: Vec3, r: f64) -> Vec<(i32, i32)> {
    let e = w.ecke(0, 0);
    let weg = |z: (i32, i32)| { let d = |p: f64, q: f64| (q - p).max(p - q - SEITE).max(0.0); let (x, y) = (d(o.x, e[0] + z.0 as f64 * SEITE), d(o.z, e[1] + z.1 as f64 * SEITE)); physics::math::sqrt(x * x + y * y) };
    if r <= 0.0 { Vec::new() } else { ringe(o, r + 10.0, SEITE).filter(|z| weg(*z) < r && !w.an(z.0 / TEILE, z.1 / TEILE).leer()).collect() }
}

pub fn nah_weit() -> f64 {
    weiten()[0][0]
}

/// (for tests) its fences and walls alone: one belongs to the square its first point lies in and may reach far into the next
pub fn zaeune_proben(w: &Welt, i: i32, k: i32) -> ([f64; 2], Vec<Teil>) {
    let e = w.ecke(i, k);
    let um = [e[0] + 500.0, e[1] + 500.0];
    let mut p = Bauplatz::neu(um);
    super::zaeune(w, &mut p, i, k, Stufe::Nah, &|_, _| true);
    (um, fertig(p))
}

/// (for the measurements) how many vertices a kilometre's fences have in the middle stage
pub fn zaeune_kosten(w: &Welt, i: i32, k: i32) -> usize {
    let mut p = Bauplatz::sparsam(w.ecke(i, k), KLEIN[1]);
    super::zaeune(w, &mut p, i, k, Stufe::Mittel, &|_, _| true);
    p.teile.iter().map(|t| t.1.0.len()).sum()
}

fn in_zelle(w: &Welt, i: i32, k: i32, o: u32, h: u32) -> i32 {
    let e = w.ecke(i, k);
    let ort = &w.l.orte[o as usize];
    let h = &ort.bestand.haeuser[h as usize];
    let n = |v: f64| ((v / SEITE) as i32).clamp(0, TEILE - 1);
    n((ort.z + h.z) as f64 - e[1]) * TEILE + n((ort.x + h.x) as f64 - e[0])
}

/// a square near by
fn nah_bauen(w: &Welt, z: (i32, i32)) -> Fertig {
    let (i, k) = (z.0.div_euclid(TEILE), z.1.div_euclid(TEILE));
    let (a, b) = (z.0.rem_euclid(TEILE), z.1.rem_euclid(TEILE));
    let e = w.ecke(i, k);
    let um = [e[0] + (a as f64 + 0.5) * SEITE, e[1] + (b as f64 + 0.5) * SEITE];
    let mut p = Bauplatz::sparsam(um, KLEIN[0]);
    for &(o, h) in &w.an(i, k).haeuser {
        if in_zelle(w, i, k, o, h) == b * TEILE + a {
            super::haus(w, &mut p, o as usize, h as usize, Stufe::Nah);
        }
    }
    let hier = |x: f64, y: f64| ((x - e[0]) / SEITE) as i32 == a && ((y - e[1]) / SEITE) as i32 == b;
    super::zaeune(w, &mut p, i, k, Stufe::Nah, &hier);
    super::netze(w, &mut p, i, k, &hier);
    let mut st = Vec::new();
    let ohne = ohne();
    super::stellen(w, i, k, um, false, &hier, &mut |_, _, s| if !ohne[0] { st.push(s) });
    (z, um, fertig(p), st)
}

/// (for the measurements) `--haus-ohne dinge,baeume,spuren`
fn ohne() -> [bool; 3] {
    let a = crate::arg("--haus-ohne").unwrap_or_default();
    ["dinge", "baeume", "spuren"].map(|n| a.split(',').any(|t| t == n))
}

fn fertig(p: Bauplatz) -> Vec<Teil> {
    let mut t = p.teile;
    if ohne()[2] {
        t.retain(|t| t.0 != super::stoffe::SPUREN);
    }
    t.retain(|t| !t.1.3.is_empty());
    for t in &mut t {
        weite::richten(&mut t.1);
    }
    t
}

/// (as they go to the card: walls and roofs of a square in one)
fn gebuendelt(mut v: Vec<Fertig>) -> Vec<Fertig> {
    for f in &mut v {
        f.2 = stoffe::buendeln(core::mem::take(&mut f.2));
    }
    v
}

impl Zellen {
    /// is the middle stage of a kilometre there (its far one is not needed)
    pub fn da(&self, z: (i32, i32)) -> bool {
        self.mitte.get(&z).is_some_and(|m| m.fehlt == 0)
    }

    /// the same, and all that stands there is in the scene (its trees: until then the wood's blocks have them, ../wald/waldung.rs)
    pub fn ganz_da(&self, z: (i32, i32)) -> bool {
        self.mitte.get(&z).is_some_and(|m| m.fehlt == 0 && m.zellen.iter().all(|(_, p)| p.drin == p.stellen.len()))
    }

    /// (for the measurements)
    pub fn fehlt(&self, w: &Welt, auge: Vec3, hoch: f64, v: &mut crate::t_laden::Fehlt) {
        use crate::bild_land::zaehlen;
        let h = (hoch - 12.0).max(0.0);
        v.push(("Häuser, mittlere Stufe", zaehlen(auge, KACHEL, self.mitte_ab[0], h, &|z| w.an(z.0, z.1).leer() || self.da(z))));
        v.push(("Häuser, nahe Stufe", zaehlen(auge, SEITE, self.nah_ab[0], h, &|z| w.an(z.0 / TEILE, z.1 / TEILE).leer() || self.nah.contains_key(&z))));
    }

    pub fn wartet(&self) -> usize {
        self.strom_mitte.warten.len() + self.strom_nah.warten.len() + self.warten.len() + self.gerade.is_some() as usize
    }

    pub fn stand(&self) -> alloc::string::String {
        let l = *self.laengste.lock();
        alloc::format!("Ort: {} km² und {} Zellen nah, {:.1} Mio. Punkte ({:.0} MB), längster Bau {:.0} ms je km² (Fernbild und Boden {:.0}, höchstens {:.1} MB), {:.0} ms je Zelle; hielt höchstens auf: {:?} µs (fort, hinauf, zeigen)", self.mitte.len(), self.nah.len(), self.punkte as f64 / 1e6, self.punkte as f64 * 34.5 / 1e6, l[0] as f64 / 1000.0, super::FERNZEIT.load(core::sync::atomic::Ordering::Relaxed) as f64 / 1000.0, super::FERNPUNKTE.load(core::sync::atomic::Ordering::Relaxed) as f64 * 35.0 / 1e6, l[1] as f64 / 1000.0, self.haelt)
    }

    fn weg_damit(r: &mut Renderer, s: &mut Scene, p: Platz, punkte: &mut usize) -> gpu::Result<()> {
        for (m, _, da) in p.teile {
            if let Some(id) = da {
                s.remove(id)?;
            }
            *punkte -= r.mesh_info(m).map_or(0, |i| i.vertices as usize);
            r.remove_mesh(m)?;
        }
        for id in p.ids {
            s.remove(id)?;
        }
        Ok(())
    }

    /// (for the measurements)
    pub fn autos_zeigen(&self, r: &mut Renderer, wie: f32) -> gpu::Result<()> {
        self.modelle.as_ref().map_or(Ok(()), |m| m.autos_zeigen(r, wie))
    }

    /// the cars' meshes (../autos)
    pub fn autonetze(&self) -> Option<&crate::bild_land::autos::Netze> {
        self.modelle.as_ref().map(|m| &m.autos)
    }

    /// the models themselves (once)
    pub fn laden(&mut self, r: &mut Renderer, baeume: Arc<super::super::baeume::Baeume>) -> gpu::Result<()> {
        let t = plat::time_us();
        let m = Modelle::neu(r, baeume)?;
        crate::out(&alloc::format!("  Dinge der Orte: {} Dreiecke in den Modellen, {:.1} s\n", m.dreiecke, (plat::time_us() - t) as f64 / 1e6));
        self.modelle = Some(m);
        Ok(())
    }

    /// one that is in the scene somewhere about (x, z) as it is now
    fn stellen(&self, s: &mut Scene, w: &Welt, x: f64, z: f64, baum: bool, nr: (i32, i32), wie: Zustand) -> gpu::Result<()> {
        let Some(m) = &self.modelle else { return Ok(()) };
        let e = w.ecke(0, 0);
        let q = (ab((x - e[0]) / SEITE), ab((z - e[1]) / SEITE));
        for p in self.mitte.get(&km_von(q)).and_then(|k| k.zellen.iter().find(|c| c.0 == q)).map(|c| &c.1).into_iter().chain(self.nah.get(&q)) {
            let Some(n) = p.stellen.iter().position(|t| t.nr == nr && (t.was.0 >= 100) == baum).filter(|n| *n < p.drin) else { continue };
            let vor: usize = p.stellen[..n].iter().map(|t| m.zahl(t)).sum();
            let t = m.lage(p.um, &p.stellen[n], wie);
            for &id in p.ids.iter().skip(vor).take(m.zahl(&p.stellen[n])) {
                s.set_transform(id, &t)?;
            }
        }
        Ok(())
    }

    /// what fell and what was run over: `faelle` the trees, those that fall just now among them; `platt` place, a wall's piece or a thing, its number,
    /// the piece's
    pub fn gefallen(&mut self, s: &mut Scene, w: &Welt, faelle: &[Landfall], platt: &[(u16, bool, u32, u32)], gekippt: &[(u16, u32, [f64; 2], f64)]) -> gpu::Result<()> {
        // ---- (a new game: they stand again)
        if faelle.is_empty() && !self.liegt.is_empty() {
            for nr in core::mem::take(&mut self.liegt).into_keys() {
                self.stellen(s, w, nr.0 as f64 * 0.1, nr.1 as f64 * 0.1, true, nr, Zustand::Steht)?;
            }
        }
        for f in faelle {
            let nr = stelle((f.stamm.x, f.stamm.z));
            if self.liegt.get(&nr).is_some_and(|l| l.1 > 2.0) && f.seit > 2.0 {
                continue;
            }
            self.liegt.insert(nr, (f.hin, f.seit));
            self.stellen(s, w, f.stamm.x as f64, f.stamm.z as f64, true, nr, Zustand::Gefallen(f.hin, f.seit))?;
        }
        // ---- lamps and signs that fall just now
        if gekippt.is_empty() {
            self.gekippt.clear();
        }
        for &(o, n, hin, seit) in gekippt {
            let nr = (o as i32, n as i32);
            if seit > 2.2 && self.gekippt.get(&nr).is_some_and(|k| k.1 > 2.1) {
                continue;
            }
            self.gekippt.insert(nr, (hin, seit));
            let (ort, d) = (&w.l.orte[o as usize], &w.l.orte[o as usize].bestand.dinge[n as usize]);
            self.stellen(s, w, (ort.x + d.x) as f64, (ort.z + d.z) as f64, false, nr, Zustand::Gefallen(hin, seit))?;
        }
        if platt.len() == self.platt_zahl {
            return Ok(());
        }
        self.platt_zahl = platt.len();
        // ---- things
        let neu: BTreeSet<(i32, i32)> = platt.iter().filter(|p| !p.1).map(|p| (p.0 as i32, p.2 as i32)).collect();
        let vorher = core::mem::replace(&mut self.platt, neu.clone());
        for nr in vorher.symmetric_difference(&neu) {
            let o = &w.l.orte[nr.0 as usize];
            let d = &o.bestand.dinge[nr.1 as usize];
            let wie = if !neu.contains(nr) { Zustand::Steht } else { self.gekippt.get(nr).map_or(Zustand::Platt, |k| Zustand::Gefallen(k.0, k.1)) };
            self.stellen(s, w, (o.x + d.x) as f64, (o.z + d.z) as f64, false, *nr, wie)?;
        }
        // ---- walls: their squares anew
        let neu: Arc<BTreeSet<(u16, u32, u32)>> = Arc::new(platt.iter().filter(|p| p.1).map(|p| (p.0, p.2, p.3)).collect());
        let vorher = core::mem::replace(&mut *w.platt.lock(), neu.clone());
        let e = w.ecke(0, 0);
        for q in vorher.symmetric_difference(&neu) {
            let o = &w.l.orte[q.0 as usize];
            // (a wall belongs to the square of its first point)
            let Some(p) = o.bestand.zaeune[q.1 as usize].punkte.first() else { continue };
            let z = (ab(((o.x + p.0) as f64 - e[0]) / SEITE), ab(((o.z + p.1) as f64 - e[1]) / SEITE));
            let jetzt = plat::time_us();
            self.alt_nah.insert(z, jetzt);
            self.alt_mitte.insert(km_von(z), jetzt);
        }
        Ok(())
    }

    /// the things of a square into the scene, or out of it, as many as `rest` allows
    fn dinge(modelle: &Option<Modelle>, zustand: &dyn Fn(&Stelle) -> Zustand, s: &mut Scene, stoffe: &[Vec<MaterialId>], p: &mut Platz, an: bool, rest: &mut usize) -> gpu::Result<()> {
        let Some(m) = modelle else { return Ok(()) };
        if an {
            while p.drin < p.stellen.len() && *rest > 0 {
                let st = p.stellen[p.drin];
                m.setzen(s, stoffe, p.um, &st, zustand(&st), &mut p.ids)?;
                p.drin += 1;
                *rest -= 1;
            }
        } else {
            while *rest > 0 && let Some(id) = p.ids.pop() {
                s.remove(id)?;
                p.drin = 0;
                *rest -= 1;
            }
        }
        Ok(())
    }

    fn zeigen(s: &mut Scene, stoffe: &[Vec<MaterialId>], p: &mut Platz, an: bool) -> gpu::Result<()> {
        for (mesh, stoff, da) in &mut p.teile {
            if an && da.is_none() {
                *da = Some(s.add(Instance { mesh: *mesh, material: stoffe[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([p.um[0], 0.0, p.um[1]]) })?);
            } else if let (false, Some(id)) = (an, *da) {
                s.remove(id)?;
                *da = None;
            }
        }
        Ok(())
    }

    /// `sofort`: everything at once
    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Arc<Welt>, material: &[Vec<MaterialId>], sch: &Schlange, b: &Blick, sofort: bool, zeit: &Zeitmass) -> gpu::Result<()> {
        // (as if one were a little lower: what stands there is higher than the ground)
        let b = Blick { hoch: (b.hoch - 12.0).max(0.0), ..*b };
        let auge = b.auge;
        let km = |z: (i32, i32)| { let e = w.ecke(z.0, z.1); b.weg(e[0], e[1], KACHEL) };
        let e = w.ecke(0, 0);
        let zelle = |z: (i32, i32)| b.weg(e[0] + z.0 as f64 * SEITE, e[1] + z.1 as f64 * SEITE, SEITE);
        let uhr = plat::time_us();
        // ---- what is too far goes
        let fort: Vec<(i32, i32)> = self.nah.keys().copied().filter(|z| zelle(*z) > self.nah_ab[1]).collect();
        for z in fort {
            if let Some(p) = self.nah.remove(&z) {
                Self::weg_damit(r, s, p, &mut self.punkte)?;
            }
        }
        let fort: Vec<(i32, i32)> = self.mitte.keys().copied().filter(|z| km(*z) > self.mitte_ab[1]).collect();
        for z in fort {
            if let Some(m) = self.mitte.remove(&z) {
                for (_, p) in m.zellen {
                    Self::weg_damit(r, s, p, &mut self.punkte)?;
                }
            }
        }
        self.haelt[0] = self.haelt[0].max(plat::time_us() - uhr);
        // ---- what is wanted: storeys and dormers a metre large, then windows and beams (a wall that was run over at once)
        // (which of them with all it has: those near by; one that has it keeps it a while)
        let fein = |z: &(i32, i32), m: Option<&Kilometer>| km(*z) < FEIN[if m.is_some_and(|m| m.fein) { 1 } else { 0 }];
        let mitte_da = |z: &(i32, i32)| self.mitte.get(z).is_some_and(|m| m.fehlt > 0 || !self.alt_mitte.contains_key(z) && m.fein == fein(z, Some(m))) || self.warten.iter().any(|f| !f.0 && km_von(f.1.0) == *z) || self.gerade.as_ref().is_some_and(|g| !g.0 && km_von(g.1) == *z);
        let soll_mitte: Vec<((i32, i32), f32)> = ringe(auge, self.mitte_ab[0] + 1500.0, KACHEL).filter(|z| !w.an(z.0, z.1).leer() && !mitte_da(z)).filter_map(|z| { let o = w.ecke(z.0, z.1); (b.weg_bald(o[0], o[1], KACHEL, 4.0) < self.mitte_ab[0]).then(|| { let m = self.mitte.get(&z); ((z.0, 2 * z.1 + fein(&z, m) as i32), if self.alt_mitte.contains_key(&z) { 500.0 } else { b.fehlt(o[0], o[1], KACHEL, if m.is_some() { 0.7 } else { 2.5 }) }) }) }).collect();
        let nah_da = |z: &(i32, i32)| (self.nah.contains_key(z) && !self.alt_nah.contains_key(z)) || self.warten.iter().any(|f| f.0 && f.1.0 == *z) || self.gerade.as_ref().is_some_and(|g| g.0 && g.1 == *z);
        let soll_nah: Vec<((i32, i32), f32)> = ringe(auge, self.nah_ab[0] + 200.0, SEITE).filter(|z| !w.an(z.0 / TEILE, z.1 / TEILE).leer() && !nah_da(z)).filter_map(|z| { let o = [e[0] + z.0 as f64 * SEITE, e[1] + z.1 as f64 * SEITE]; (b.weg_bald(o[0], o[1], SEITE, 2.0) < self.nah_ab[0]).then(|| (z, if self.alt_nah.contains_key(&z) { 500.0 } else { b.fehlt(o[0], o[1], SEITE, 0.35) })) }).collect();
        self.alt_mitte.retain(|z, _| self.mitte.contains_key(z));
        self.alt_nah.retain(|z, _| self.nah.contains_key(z));
        {
            let (w1, l1, w2, l2) = (w.clone(), self.laengste.clone(), w.clone(), self.laengste.clone());
            self.strom_mitte.weiter(sch, soll_mitte, sofort, move |z| {
                let t = plat::time_us();
                let b = gebuendelt(mitte_bauen(&w1, z.0, z.1.div_euclid(2), z.1.rem_euclid(2) == 1));
                let mut l = l1.lock();
                l[0] = l[0].max(plat::time_us() - t);
                (t, b)
            });
            self.strom_nah.weiter(sch, soll_nah, sofort, move |z| {
                let t = plat::time_us();
                let mut b = nah_bauen(&w2, z);
                b.2 = stoffe::buendeln(b.2);
                let mut l = l2.lock();
                l[1] = l[1].max(plat::time_us() - t);
                (t, b)
            });
        }
        for (z, (t, v)) in self.strom_mitte.warten.drain(..) {
            let (z, ist_fein) = ((z.0, z.1.div_euclid(2)), z.1.rem_euclid(2) == 1);
            if self.alt_mitte.get(&z).is_some_and(|a| *a < t) {
                self.alt_mitte.remove(&z);
            }
            self.mitte.entry(z).or_insert(Kilometer { fein: ist_fein, fehlt: v.len(), zellen: Vec::new() }).fein = ist_fein;
            self.warten.extend(v.into_iter().map(|f| (false, f)));
        }
        for (z, (t, f)) in self.strom_nah.warten.drain(..) {
            if self.alt_nah.get(&z).is_some_and(|a| *a < t) {
                self.alt_nah.remove(&z);
            }
            self.warten.push((true, f));
        }
        // ---- up with it: the near ones first, no more than a picture bears
        let uhr = plat::time_us();
        self.warten.sort_by_key(|f| !f.0);
        let messen = crate::flag("--messen-punkte");
        while zeit.frei() {
            // (a square mesh by mesh: a large one lasts several pictures)
            if self.gerade.is_none() {
                if self.warten.is_empty() {
                    break;
                }
                let (nah, (z, um, teile, stellen)) = self.warten.remove(0);
                self.gerade = Some((nah, z, Platz { um, stellen, ..Platz::default() }, teile));
            }
            let Some((nah, z, mut p, mut teile)) = self.gerade.take() else { break };
            // (gone again while it was made)
            if if nah { zelle(z) > self.nah_ab[1] } else { !self.mitte.contains_key(&km_von(z)) } {
                Self::weg_damit(r, s, p, &mut self.punkte)?;
                continue;
            }
            if let Some((stoff, m)) = teile.pop() {
                let mesh = netz_hin(r, &m)?;
                // (the sun's shadows far away are made from above: only roofs count)
                if stoffe::dach(stoff) {
                    r.set_far_caster(mesh, true)?;
                }
                p.teile.push((mesh, stoff, None));
                self.punkte += m.0.len();
                p.punkte += m.0.len();
                if messen {
                    crate::out(&alloc::format!("    P {} {} {} {} {}\n", if nah { "nah" } else { "mitte" }, stoff.0, stoff.1, m.0.len(), m.3.len()));
                }
                self.hinauf += m.0.len();
            }
            if !teile.is_empty() {
                self.gerade = Some((nah, z, p, teile));
            } else if nah {
                Self::zeigen(s, material, &mut p, true)?;
                if let Some(alt) = self.nah.insert(z, p) {
                    Self::weg_damit(r, s, alt, &mut self.punkte)?;
                }
            } else if let Some(m) = self.mitte.get_mut(&km_von(z)) {
                if let Some(q) = m.zellen.iter_mut().find(|q| q.0 == z) {
                    let mut alt = core::mem::replace(&mut q.1, p);
                    // (what stands there stays where it is)
                    if alt.stellen.len() == q.1.stellen.len() {
                        (q.1.ids, q.1.drin) = (core::mem::take(&mut alt.ids), alt.drin);
                    }
                    Self::weg_damit(r, s, alt, &mut self.punkte)?;
                } else {
                    m.zellen.push((z, p));
                    m.fehlt = m.fehlt.saturating_sub(1);
                }
            }
        }
        if !sofort {
            self.haelt[1] = self.haelt[1].max(plat::time_us() - uhr);
        }
        let uhr = plat::time_us();
        // ---- a middle square is shown when all of its kilometre are there and no near one stands in its place
        let mut rest = if sofort { usize::MAX } else if zeit.frei() { DINGE_JE_BILD } else { DINGE_JE_BILD / 5 };
        let (liegt, platt, gekippt) = (&self.liegt, &self.platt, &self.gekippt);
        let zustand = |t: &Stelle| if t.was.0 >= 100 { liegt.get(&t.nr).map_or(Zustand::Steht, |l| Zustand::Gefallen(l.0, l.1)) } else if platt.contains(&t.nr) { gekippt.get(&t.nr).map_or(Zustand::Platt, |k| Zustand::Gefallen(k.0, k.1)) } else { Zustand::Steht };
        for p in self.nah.values_mut() {
            Self::dinge(&self.modelle, &zustand, s, material, p, true, &mut rest)?;
        }
        for m in self.mitte.values_mut() {
            for (z, p) in &mut m.zellen {
                Self::zeigen(s, material, p, m.fehlt == 0 && !self.nah.contains_key(z))?;
                Self::dinge(&self.modelle, &zustand, s, material, p, m.fehlt == 0, &mut rest)?;
            }
        }
        if !sofort {
            self.haelt[2] = self.haelt[2].max(plat::time_us() - uhr);
        }
        Ok(())
    }
}

fn km_von(z: (i32, i32)) -> (i32, i32) {
    (z.0.div_euclid(TEILE), z.1.div_euclid(TEILE))
}
