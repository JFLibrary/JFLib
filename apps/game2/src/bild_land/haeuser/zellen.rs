// bild_land/haeuser/zellen -- the nearer town: squares of 200 m (25 to a kilometre), made on the pool's threads, put up a few meshes a picture
//
//   middle    all 25 of a kilometre at once, when the eye comes within MITTE of it; the kilometre's far mesh goes when they are there
//   near      a square by itself within NAH; its middle one goes meanwhile

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::sqrt;
use physics::Vec3;
use render3d::{Instance, InstanceId, MaterialId, MeshId, Renderer, Scene, Transform};
use rt::sync::SpinLock;

use super::form::Bauplatz;
use super::modelle::{Modelle, Stelle, Zustand};
use super::{stoffe, Stufe};
use crate::bild_land::{netz_hin, Stoff, Welt, KACHEL};
use crate::bild_weite::{self as weite, Netz};
use game2_core::land_boden::Landfall;

/// squares a side of a kilometre
pub const TEILE: i32 = 5;
const SEITE: f64 = KACHEL / TEILE as f64;
/// from here on nearer: (there, gone again)
const MITTE: [f64; 2] = [1900.0, 2400.0];
const NAH: [f64; 2] = [155.0, 215.0];

/// `--haus-stufen NEAR,MIDDLE`: other distances (m), to see whether one notices where a stage begins
fn weiten() -> [[f64; 2]; 2] {
    let v: Vec<f64> = crate::arg("--haus-stufen").map(|a| a.split(',').filter_map(|z| z.parse().ok()).collect()).unwrap_or_default();
    match v[..] {
        [n, m] => [[n, n * NAH[1] / NAH[0]], [m, m * MITTE[1] / MITTE[0]]],
        _ => [NAH, MITTE],
    }
}
/// vertices put up in a picture
const JE_BILD: usize = 16_000;
/// things and trees put in or taken out in a picture
const DINGE_JE_BILD: usize = 500;

/// a kilometre's grounds go by the number of its first square, so much further down
const BODEN: i32 = 1 << 20;
/// (they are shown within NAH of mod.rs: there before that)
const BODEN_NAH: [f64; 2] = [700.0, 950.0];

type Teil = (Stoff, Netz);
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
    /// at work: a kilometre, a square
    arbeit_mitte: plat::Job,
    arbeit_nah: plat::Job,
    im_bau_mitte: Vec<(i32, i32)>,
    im_bau_nah: Vec<(i32, i32)>,
    fertig: Arc<SpinLock<Vec<(bool, Fertig)>>>,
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
    /// squares, kilometres whose walls are no longer as they were made: they are made anew, the old ones stay until then
    alt_nah: BTreeSet<(i32, i32)>,
    alt_mitte: BTreeSet<(i32, i32)>,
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
        Zellen { nah_ab, mitte_ab, modelle: None, mitte: BTreeMap::new(), nah: BTreeMap::new(), arbeit_mitte: plat::Job::new(), arbeit_nah: plat::Job::new(), im_bau_mitte: Vec::new(), im_bau_nah: Vec::new(), fertig: Arc::new(SpinLock::new(Vec::new())), warten: Vec::new(), gerade: None, punkte: 0, laengste: Arc::new(SpinLock::new([0; 2])), haelt: [0; 3], hinauf: 0, liegt: BTreeMap::new(), platt: BTreeSet::new(), platt_zahl: 0, alt_nah: BTreeSet::new(), alt_mitte: BTreeSet::new() }
    }
}

/// a kilometre's squares in the middle stage
fn mitte_bauen(w: &Welt, i: i32, k: i32) -> Vec<Fertig> {
    let e = w.ecke(i, k);
    let mut v: Vec<Fertig> = (0..TEILE * TEILE).map(|n| {
        let (a, b) = (n % TEILE, n / TEILE);
        ((i * TEILE + a, k * TEILE + b), [e[0] + (a as f64 + 0.5) * SEITE, e[1] + (b as f64 + 0.5) * SEITE], Vec::new(), Vec::new())
    }).collect();
    let mut plaetze: Vec<Bauplatz> = v.iter().map(|z| Bauplatz::neu(z.1)).collect();
    for &(o, h) in &w.an(i, k).haeuser {
        super::haus(w, &mut plaetze[in_zelle(w, i, k, o, h) as usize], o as usize, h as usize, Stufe::Mittel);
    }
    let zelle = |x: f64, z: f64| { let n = |v: f64| ((v / SEITE) as i32).clamp(0, TEILE - 1); (n(z - e[1]) * TEILE + n(x - e[0])) as usize };
    for (n, p) in plaetze.iter_mut().enumerate() {
        super::zaeune(w, p, i, k, Stufe::Mittel, &|x, z| zelle(x, z) == n);
    }
    // (about each square's own middle)
    super::stellen(w, i, k, [0.0; 2], true, &|_, _| true, &mut |x, z, mut s| {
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

/// (for the measurements) what a kilometre costs on this one thread: the middle stage, its grounds near by, its most expensive near square; for each
/// how long it took (µs), its vertices, its indices
pub fn messen(w: &Welt, i: i32, k: i32) -> [(u64, usize, usize); 3] {
    let summe = |t: u64, v: &[Fertig]| (plat::time_us() - t, v.iter().flat_map(|f| &f.2).map(|m| m.1.0.len()).sum(), v.iter().flat_map(|f| &f.2).map(|m| m.1.3.len()).sum());
    let t = plat::time_us();
    let mitte = summe(t, &mitte_bauen(w, i, k));
    let t = plat::time_us();
    let boden = summe(t, &[nah_bauen(w, (i * TEILE, BODEN + k * TEILE))]);
    let nah = (0..TEILE * TEILE).map(|n| { let t = plat::time_us(); summe(t, &[nah_bauen(w, (i * TEILE + n % TEILE, k * TEILE + n / TEILE))]) }).max().unwrap_or_default();
    [mitte, boden, nah]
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
    if z.1 >= BODEN {
        let (i, k) = km_von(z);
        let b = super::grund_nah(w, i, k);
        return (z, b.um, fertig(b), Vec::new());
    }
    let (i, k) = (z.0.div_euclid(TEILE), z.1.div_euclid(TEILE));
    let (a, b) = (z.0.rem_euclid(TEILE), z.1.rem_euclid(TEILE));
    let e = w.ecke(i, k);
    let um = [e[0] + (a as f64 + 0.5) * SEITE, e[1] + (b as f64 + 0.5) * SEITE];
    let mut p = Bauplatz::neu(um);
    for &(o, h) in &w.an(i, k).haeuser {
        if in_zelle(w, i, k, o, h) == b * TEILE + a {
            super::haus(w, &mut p, o as usize, h as usize, Stufe::Nah);
        }
    }
    let hier = |x: f64, y: f64| ((x - e[0]) / SEITE) as i32 == a && ((y - e[1]) / SEITE) as i32 == b;
    super::zaeune(w, &mut p, i, k, Stufe::Nah, &hier);
    let mut st = Vec::new();
    super::stellen(w, i, k, um, false, &hier, &mut |_, _, s| st.push(s));
    (z, um, fertig(p), st)
}

fn fertig(p: Bauplatz) -> Vec<Teil> {
    let mut t = p.teile;
    t.retain(|t| !t.1.3.is_empty());
    for t in &mut t {
        weite::richten(&mut t.1);
    }
    t
}

/// from the eye to a square (its corner, its side)
fn weg(auge: Vec3, x: f64, z: f64, seite: f64, hoch: f64) -> f64 {
    let (a, b) = ((x - auge.x).max(auge.x - x - seite).max(0.0), (z - auge.z).max(auge.z - z - seite).max(0.0));
    let h = (hoch - 12.0).max(0.0);
    sqrt(a * a + b * b + h * h)
}

impl Zellen {
    /// is the middle stage of a kilometre there (its far one is not needed)
    pub fn da(&self, z: (i32, i32)) -> bool {
        self.mitte.get(&z).is_some_and(|m| m.fehlt == 0)
    }

    /// has it grounds of its own (until they are there the far ones stay)
    pub fn boden_fehlt(&self, w: &Welt, z: (i32, i32)) -> bool {
        !w.an(z.0, z.1).flaechen.is_empty() && !self.nah.contains_key(&(z.0 * TEILE, BODEN + z.1 * TEILE))
    }

    pub fn wartet(&self) -> usize {
        self.im_bau_mitte.len() + self.im_bau_nah.len() + self.warten.len() + self.gerade.is_some() as usize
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
    pub fn gefallen(&mut self, s: &mut Scene, w: &Welt, faelle: &[Landfall], platt: &[(u16, bool, u32, u32)]) -> gpu::Result<()> {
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
            self.stellen(s, w, (o.x + d.x) as f64, (o.z + d.z) as f64, false, *nr, if neu.contains(nr) { Zustand::Platt } else { Zustand::Steht })?;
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
            self.alt_nah.insert(z);
            self.alt_mitte.insert(km_von(z));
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

    /// `hoch`: the eye over the ground; `sofort`: everything at once; `zu_fuss`: of which kilometres the ground itself is shown
    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Arc<Welt>, material: &[Vec<MaterialId>], auge: Vec3, hoch: f64, sofort: bool, zu_fuss: &dyn Fn((i32, i32)) -> bool) -> gpu::Result<()> {
        let km = |z: (i32, i32)| { let e = w.ecke(z.0, z.1); weg(auge, e[0], e[1], KACHEL, hoch) };
        // (the grounds of a kilometre as one walks on them: a square by itself with a number of its own)
        let zelle = |z: (i32, i32)| { if z.1 >= BODEN { return if km(km_von(z)) < BODEN_NAH[0] { 0.0 } else if km(km_von(z)) < BODEN_NAH[1] { 0.5 * (self.nah_ab[0] + self.nah_ab[1]) } else { f64::MAX }; } let e = w.ecke(0, 0); weg(auge, e[0] + z.0 as f64 * SEITE, e[1] + z.1 as f64 * SEITE, SEITE, hoch) };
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
        // ---- what is wanted, the nearest first
        let e = w.ecke(0, 0);
        let liste = |je: f64, weit: f64, nx: i32, nz: i32, weg: &dyn Fn((i32, i32)) -> f64, da: &dyn Fn((i32, i32)) -> bool| {
            let n = (weit / je) as i32 + 1;
            let (i, k) = (((auge.x - e[0]) / je) as i32, ((auge.z - e[1]) / je) as i32);
            let mut v: Vec<((i32, i32), f64)> = Vec::new();
            for b in (k - n).max(0)..=(k + n).min(nz - 1) {
                for a in (i - n).max(0)..=(i + n).min(nx - 1) {
                    let d = weg((a, b));
                    if d < weit && !da((a, b)) {
                        v.push(((a, b), d));
                    }
                }
            }
            v.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
            v.into_iter().map(|x| x.0).collect::<Vec<_>>()
        };
        let soll_mitte = liste(KACHEL, self.mitte_ab[0], w.nx, w.nz, &km, &|z| self.mitte.get(&z).is_some_and(|m| m.fehlt > 0 || !self.alt_mitte.contains(&z)) || self.im_bau_mitte.contains(&z) || self.warten.iter().any(|f| !f.0 && km_von(f.1.0) == z) || w.an(z.0, z.1).leer());
        let soll_nah = liste(SEITE, self.nah_ab[0], w.nx * TEILE, w.nz * TEILE, &zelle, &|z| (self.nah.contains_key(&z) && !self.alt_nah.contains(&z)) || self.im_bau_nah.contains(&z) || self.warten.iter().any(|f| f.0 && f.1.0 == z) || self.gerade.as_ref().is_some_and(|g| g.0 && g.1 == z) || w.an(z.0 / TEILE, z.1 / TEILE).leer());
        let mut soll_nah = soll_nah;
        for z in liste(KACHEL, BODEN_NAH[0], w.nx, w.nz, &km, &|z| { let b = (z.0 * TEILE, BODEN + z.1 * TEILE); self.nah.contains_key(&b) || self.im_bau_nah.contains(&b) || self.warten.iter().any(|f| f.0 && f.1.0 == b) || self.gerade.as_ref().is_some_and(|g| g.0 && g.1 == b) || w.an(z.0, z.1).flaechen.is_empty() }) {
            soll_nah.insert(0, (z.0 * TEILE, BODEN + z.1 * TEILE));
        }
        // (whoever is made now is made of the walls as they stand)
        let begonnen = |alt: &mut BTreeSet<(i32, i32)>, v: &[(i32, i32)]| if !alt.is_empty() { alt.retain(|z| !v.contains(z)) };
        if sofort {
            // (what was begun comes first)
            while !self.im_bau_mitte.is_empty() || !self.im_bau_nah.is_empty() {
                if self.arbeit_mitte.done() { self.im_bau_mitte.clear(); }
                if self.arbeit_nah.done() { self.im_bau_nah.clear(); }
                plat::sleep_ms(1);
            }
            begonnen(&mut self.alt_mitte, &soll_mitte);
            begonnen(&mut self.alt_nah, &soll_nah);
            let (aus, laengste) = (&self.fertig, &self.laengste);
            let _ = plat::parallel_for(soll_mitte.len() + soll_nah.len(), &|n, _| {
                let t = plat::time_us();
                if n < soll_mitte.len() {
                    let (i, k) = soll_mitte[n];
                    let v = mitte_bauen(w, i, k);
                    aus.lock().extend(v.into_iter().map(|f| (false, f)));
                } else {
                    let f = nah_bauen(w, soll_nah[n - soll_mitte.len()]);
                    aus.lock().push((true, f));
                }
                let mut l = laengste.lock();
                let q = (n >= soll_mitte.len()) as usize;
                l[q] = l[q].max(plat::time_us() - t);
            });
            let neu = core::mem::take(&mut *self.fertig.lock());
            for z in soll_mitte {
                let fehlt = neu.iter().filter(|f| !f.0 && km_von(f.1.0) == z).count();
                self.mitte.entry(z).or_insert(Kilometer { fehlt, zellen: Vec::new() });
            }
            self.warten.extend(neu);
        } else {
            if self.im_bau_mitte.is_empty() || self.arbeit_mitte.done() {
                let neu: Vec<_> = { let mut f = self.fertig.lock(); let (a, b) = core::mem::take(&mut *f).into_iter().partition(|x| !x.0); *f = b; a };
                for z in self.im_bau_mitte.drain(..) {
                    let fehlt = neu.iter().filter(|f| km_von(f.1.0) == z).count();
                    self.mitte.entry(z).or_insert(Kilometer { fehlt, zellen: Vec::new() });
                }
                self.warten.extend(neu);
                let v: Vec<(i32, i32)> = soll_mitte.into_iter().take(4).collect();
                if !v.is_empty() {
                    begonnen(&mut self.alt_mitte, &v);
                    let (w, f, a, l) = (w.clone(), self.fertig.clone(), v.clone(), self.laengste.clone());
                    self.arbeit_mitte.set(v.len() as u64, move |n, _| {
                        let t = plat::time_us();
                        let b = mitte_bauen(&w, a[n].0, a[n].1);
                        f.lock().extend(b.into_iter().map(|f| (false, f)));
                        let mut l = l.lock();
                        l[0] = l[0].max(plat::time_us() - t);
                    });
                    if self.arbeit_mitte.start() {
                        self.im_bau_mitte = v;
                    }
                }
            }
            if self.im_bau_nah.is_empty() || self.arbeit_nah.done() {
                self.im_bau_nah.clear();
                let neu: Vec<_> = { let mut f = self.fertig.lock(); let (a, b) = core::mem::take(&mut *f).into_iter().partition(|x| x.0); *f = b; a };
                self.warten.extend(neu);
                let v: Vec<(i32, i32)> = soll_nah.into_iter().take(6).collect();
                if !v.is_empty() {
                    begonnen(&mut self.alt_nah, &v);
                    let (w, f, a, l) = (w.clone(), self.fertig.clone(), v.clone(), self.laengste.clone());
                    self.arbeit_nah.set(v.len() as u64, move |n, _| {
                        let t = plat::time_us();
                        let b = nah_bauen(&w, a[n]);
                        f.lock().push((true, b));
                        let mut l = l.lock();
                        l[1] = l[1].max(plat::time_us() - t);
                    });
                    if self.arbeit_nah.start() {
                        self.im_bau_nah = v;
                    }
                }
            }
        }
        // ---- up with it: the near ones first, no more than a picture bears
        let uhr = plat::time_us();
        self.warten.sort_by_key(|f| !f.0);
        let mut platz = if sofort { usize::MAX } else { JE_BILD };
        let messen = crate::flag("--messen-punkte");
        while platz > 0 {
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
                if z.1 < BODEN && stoffe::dach(stoff) {
                    r.set_far_caster(mesh, true)?;
                }
                p.teile.push((mesh, stoff, None));
                self.punkte += m.0.len();
                p.punkte += m.0.len();
                if messen {
                    crate::out(&alloc::format!("    P {} {} {} {} {}\n", if z.1 >= BODEN { "boden" } else if nah { "nah" } else { "mitte" }, stoff.0, stoff.1, m.0.len(), m.3.len()));
                }
                self.hinauf += m.0.len();
                platz = platz.saturating_sub(m.0.len());
            }
            if !teile.is_empty() {
                self.gerade = Some((nah, z, p, teile));
            } else if nah {
                if z.1 < BODEN {
                    Self::zeigen(s, material, &mut p, true)?;
                }
                if let Some(alt) = self.nah.insert(z, p) {
                    Self::weg_damit(r, s, alt, &mut self.punkte)?;
                }
            } else if let Some(m) = self.mitte.get_mut(&km_von(z)) {
                if let Some(q) = m.zellen.iter_mut().find(|q| q.0 == z) {
                    let alt = core::mem::replace(&mut q.1, p);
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
        let mut rest = if sofort { usize::MAX } else { DINGE_JE_BILD };
        let (liegt, platt) = (&self.liegt, &self.platt);
        let zustand = |t: &Stelle| if t.was.0 >= 100 { liegt.get(&t.nr).map_or(Zustand::Steht, |l| Zustand::Gefallen(l.0, l.1)) } else if platt.contains(&t.nr) { Zustand::Platt } else { Zustand::Steht };
        for (z, p) in &mut self.nah {
            if z.1 >= BODEN {
                Self::zeigen(s, material, p, zu_fuss(km_von(*z)))?;
            } else {
                Self::dinge(&self.modelle, &zustand, s, material, p, true, &mut rest)?;
            }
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
    let k = if z.1 >= BODEN { z.1 - BODEN } else { z.1 };
    (z.0.div_euclid(TEILE), k.div_euclid(TEILE))
}
