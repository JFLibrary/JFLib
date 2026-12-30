// bild_land/autos -- the cars that were left behind (game2_core autos.rs) in the picture
//
//   stoffe      what they are made of; tafel: the picture with their small things
//   laden       a kind as its script made it: three to five stages, a burnt one
//   knautsch    one that was driven over or pushed, bent by its state
//   fahren      one that somebody drives or drove, part by part
//   taue        the ropes the boats lie at, how these rock
//   Netze       every kind on the graphics card once: a car nobody touched is a few instances of these (haeuser/modelle.rs puts them up)
//   Autos       those that were touched: where they are now, each its own meshes as soon as it is bent; near ones follow the tick, far ones now and then

pub mod fahren;
pub mod knautsch;
pub mod laden;
mod packen;
pub mod stoffe;
pub mod tafel;
pub mod taue;

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::autos::{Delle, Nr, Wagenart};
use game2_core::spiel::Spiel;
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Lod, MaterialId, MeshId, Renderer, Scene, Transform};

use self::knautsch::Formbar;
use self::laden::Autonetz;
use self::stoffe::Teilstoff;
use super::netz_hin;
use crate::fuhrpark::transform;

/// a touched one as a picture needs it
#[derive(Clone, Debug)]
pub struct Lage {
    pub nr: Nr,
    pub art: Wagenart,
    pub farbe: u8,
    pub lage: Iso,
    pub delle: Arc<Delle>,
    /// somebody drives it or drove it: how what moves on it stands
    pub haltung: Option<Arc<game2_core::gefahren::Haltung>>,
}

pub fn stand(s: &Spiel) -> Vec<Lage> {
    s.autos.wagen.iter().map(|(nr, w)| Lage { nr: *nr, art: w.art, farbe: w.farbe, lage: w.lage, delle: w.delle.clone(), haltung: w.haltung.clone() }).collect()
}

/// between two ticks
pub fn zwischen(a: &[Lage], b: &mut [Lage], k: f64) {
    for x in b {
        if let Ok(i) = a.binary_search_by(|y| y.nr.cmp(&x.nr)) {
            let y = &a[i];
            if y.lage != x.lage {
                x.lage = Iso::new(y.lage.pos.lerp(x.lage.pos, k), nlerp(y.lage.rot, x.lage.rot, k));
            }
            if let Some((a, b)) = y.haltung.as_ref().zip(x.haltung.as_mut()) {
                *b = fahren::zwischen(a, b, k);
            }
        }
    }
}

fn nlerp(a: Quat, b: Quat, k: f64) -> Quat {
    let s = if a.dot(b) < 0.0 { -1.0 } else { 1.0 };
    let m = |x: f64, y: f64| x + (y * s - x) * k;
    Quat::new(m(a.x, b.x), m(a.y, b.y), m(a.z, b.z), m(a.w, b.w)).normalize()
}

/// as many stages as a kind has at most
pub const STUFEN: usize = 5;
/// from where on a stage gives way to the next (a share of the view's height): of a kind with three, of one with five; from where on it is gone
const WECHSEL: [&[f32]; 2] = [&[0.20, 0.048], &[0.26, 0.10, 0.036, 0.0115]];
fn wechsel(stufen: usize) -> &'static [f32] {
    WECHSEL[usize::from(stufen > 3)]
}
/// the same for those that are bent (m)
fn grenzen(stufen: usize) -> &'static [f64] {
    if stufen > 3 { &[38.0, 100.0, 280.0] } else { &[55.0, 190.0] }
}
const WEG: f32 = 0.0036;
/// how softly
const BLENDE: f32 = 0.18;

/// a kind on the card: per material its mesh with the coarser ones behind it
pub struct Art {
    pub teile: Vec<(MeshId, Teilstoff)>,
    pub netz: Arc<Autonetz>,
}

pub struct Netze {
    pub arten: Vec<Option<Art>>,
    pub dreiecke: [usize; STUFEN],
    pub punkte: usize,
    /// (for the measurements: haeuser/modelle.rs autos_zeigen) which coarser ones each near one has
    pub stufen: Vec<(MeshId, Vec<Lod>)>,
    /// what is kept in the main memory to bend them (bytes)
    pub speicher: usize,
}

fn radius(p: &[[f32; 3]]) -> f32 {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for q in p {
        for k in 0..3 {
            (lo[k], hi[k]) = (lo[k].min(q[k]), hi[k].max(q[k]));
        }
    }
    let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    0.5 * physics::math::sqrt((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) as f64) as f32
}

impl Netze {
    /// `ordner`: where the baked models lie (None: none are there)
    pub fn neu(r: &mut Renderer, ordner: Option<&str>) -> gpu::Result<Netze> {
        let gelesen = rt::sync::SpinLock::new(Vec::new());
        if let Some(o) = ordner {
            let _ = plat::parallel_for(Wagenart::ALLE.len(), &|n, _| {
                let a = Autonetz::lesen(o, Wagenart::ALLE[n]);
                gelesen.lock().push((n, a));
            });
        }
        let mut gelesen = core::mem::take(&mut *gelesen.lock());
        gelesen.sort_unstable_by_key(|g| g.0);
        let mut out = Netze { arten: Vec::new(), dreiecke: [0; STUFEN], punkte: 0, stufen: Vec::new(), speicher: 0 };
        for n in 0..Wagenart::ALLE.len() {
            let a = gelesen.get_mut(n).and_then(|g| g.1.take());
            let a = match a {
                Some(mut a) => {
                    let teile = out.hin(r, &a)?;
                    out.speicher += a.raeumen();
                    Some(Art { teile, netz: Arc::new(a) })
                }
                None => None,
            };
            out.arten.push(a);
        }
        Ok(out)
    }

    fn hin(&mut self, r: &mut Renderer, a: &Autonetz) -> gpu::Result<Vec<(MeshId, Teilstoff)>> {
        let stufen: Vec<_> = (0..a.anzahl()).map(|s| a.ganz(s)).collect();
        for (n, s) in stufen.iter().enumerate() {
            self.dreiecke[n] += s.iter().map(|t| t.1.3.len() / 3).sum::<usize>();
            self.punkte += s.iter().map(|t| t.1.0.len()).sum::<usize>();
        }
        let ganz = stufen[0].iter().map(|t| radius(&t.1.0)).fold(0.01f32, f32::max);
        let mut out = Vec::new();
        for (stoff, n) in &stufen[0] {
            let nah = netz_hin(r, n)?;
            let k = radius(&n.0) / ganz;
            let mut l = Vec::new();
            // (glass, grained plastic have no coarser ones: from there on they belong to the parts)
            for (s, &unter) in wechsel(stufen.len()).iter().enumerate().map(|(n, u)| (n + 1, u)) {
                let mesh = match stufen[s].iter().find(|t| t.0 == *stoff) { Some(t) => Some(netz_hin(r, &t.1)?), None => None };
                if let Some(m) = mesh {
                    r.set_lod_band(m, BLENDE)?;
                }
                l.push(Lod { mesh, below: unter * k });
                if mesh.is_none() {
                    break;
                }
            }
            if l.last().is_some_and(|l| l.mesh.is_some()) {
                l.push(Lod { mesh: None, below: WEG * k });
            }
            r.set_lods(nah, &l)?;
            r.set_lod_band(nah, BLENDE)?;
            self.stufen.push((nah, l));
            out.push((nah, *stoff));
        }
        Ok(out)
    }

    pub fn stand(&self) -> String {
        alloc::format!("{}; {:?} Dreiecke in den Stufen, {:.1} MB Netze, {:.1} MB zum Verformen im Hauptspeicher", laden::stand(self.arten.iter().flatten().count()), self.dreiecke, self.punkte as f64 * 40.0 / 1e6, self.speicher as f64 / 1e6)
    }
}

/// one that was touched
struct Eines {
    ids: Vec<(InstanceId, MeshId)>,
    /// its own meshes (else those of its kind)
    eigen: bool,
    /// the state its meshes were made of, the stage, how burnt, when
    nr: u32,
    stufe: usize,
    brand: bool,
    wann: u64,
    lage: Iso,
    /// (near by) what its meshes are bent from, as long as it goes on
    form: Option<Formbar>,
}

#[derive(Default)]
pub struct Autos {
    da: BTreeMap<Nr, Eines>,
    bild: u64,
    /// (measurements) how long the last picture's bending took, the longest; how many meshes were made (µs)
    pub zeit: [u64; 2],
    pub gemacht: usize,
    /// ... all pictures in which something was bent: how long, how many
    alle: u64,
    bilder: u64,
    pub fahrende: fahren::Fahrende,
}

/// so many are bent in a picture at most: of those near by, of others (the rest waits its turn: a thirtieth of a second for two at once)
const JE_BILD: [usize; 2] = [1, 2];
/// nearer than this one is bent with every tick that changes it (m)
const NAH: f64 = 60.0;
/// pieces of the folds' noise worked out ahead in a picture, for one that was touched but is still whole
const VORAUS: usize = 4;

/// a car's own number for its folds
fn wuerfel(nr: Nr) -> u32 {
    (nr.0 as u32) << 16 ^ nr.1.wrapping_mul(0x9E37_79B9)
}

impl Autos {
    fn weg(r: &mut Renderer, s: &mut Scene, e: Eines) -> gpu::Result<()> {
        for (id, m) in e.ids {
            s.remove(id)?;
            if e.eigen {
                r.remove_mesh(m)?;
            }
        }
        Ok(())
    }

    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, netze: &Netze, material: &[MaterialId], st: &[Lage], auge: Vec3, sofort: bool) -> gpu::Result<()> {
        self.bild += 1;
        let uhr = plat::time_us();
        // ---- a new game: they stand where they were
        let fort: Vec<Nr> = self.da.keys().copied().filter(|n| st.binary_search_by(|l| l.nr.cmp(n)).is_err()).collect();
        for n in fort {
            if let Some(e) = self.da.remove(&n) {
                Self::weg(r, s, e)?;
            }
        }
        self.fahrende.raeumen(r, s, st)?;
        // ---- each stands there, whole at first; those that have to be bent anew: how near, since when
        let mut dran: Vec<(bool, u64, usize, usize, bool)> = Vec::new();
        for (n, l) in st.iter().enumerate() {
            let Some(a) = netze.arten[l.art as usize].as_ref() else { continue };
            let weit = (l.lage.pos - auge).length();
            // ---- one that is driven, or was
            if let Some(h) = &l.haltung {
                let stufe = grenzen(a.netz.anzahl()).iter().filter(|g| weit > **g).count();
                if self.fahrende.setzen(r, s, netze, material, l, h, weit, stufe)? {
                    if let Some(e) = self.da.remove(&l.nr) {
                        Self::weg(r, s, e)?;
                    }
                    continue;
                }
            }
            let t = transform(&l.lage, [1.0; 3]);
            let brand = l.delle.brand > 0.55;
            let heil = l.delle.heil() && !brand;
            if self.da.get(&l.nr).is_none_or(|a| a.eigen && heil) {
                if let Some(e) = self.da.remove(&l.nr) {
                    Self::weg(r, s, e)?;
                }
                let mut ids = Vec::new();
                for &(mesh, stoff) in &a.teile {
                    let m = stoffe::stoff(stoff, l.farbe, false, false);
                    ids.push((s.add(Instance { mesh, material: material[m.1 as usize], transform: t })?, mesh));
                }
                let form = (weit < NAH).then(|| Formbar::anfangen(a.netz.biegen(0, false).0, wuerfel(l.nr), true));
                self.da.insert(l.nr, Eines { ids, eigen: false, nr: 0, stufe: 0, brand: false, wann: 0, lage: l.lage, form });
            }
            let Some(e) = self.da.get_mut(&l.nr) else { continue };
            if e.lage != l.lage {
                e.lage = l.lage;
                for &(id, _) in &e.ids {
                    s.set_transform(id, &t)?;
                }
            }
            if heil {
                if let Some(f) = e.form.as_mut() {
                    f.weiter(VORAUS);
                }
                continue;
            }
            // (a little farther back to the coarser one than on to the finer)
            let stufe = grenzen(a.netz.anzahl()).iter().enumerate().filter(|(n, g)| weit > **g * if e.stufe > *n { 0.88 } else { 1.0 }).count();
            let bald = if !e.eigen || e.stufe != stufe || e.brand != brand { 0 } else if e.nr != l.delle.nr { if weit < NAH { 0 } else if weit < 200.0 { 4 } else { 20 } } else { u64::MAX };
            if bald != u64::MAX && self.bild - e.wann >= bald {
                dran.push((weit >= NAH, e.wann, n, stufe, brand));
            } else if e.form.is_some() && self.bild - e.wann > 240 {
                e.form = None;
            }
        }
        dran.sort_unstable();
        let mut gemacht = [0; 2];
        for (fern, _, n, stufe, brand) in dran {
            if !sofort && gemacht[usize::from(fern)] >= JE_BILD[usize::from(fern)] {
                continue;
            }
            gemacht[usize::from(fern)] += 1;
            let l = &st[n];
            let (Some(a), Some(vorher)) = (netze.arten[l.art as usize].as_ref(), self.da.get_mut(&l.nr)) else { continue };
            let (teile, leer) = a.netz.biegen(stufe, brand);
            let mut form = vorher.form.take().filter(|f| f.passt(&teile)).unwrap_or_else(|| Formbar::anfangen(teile.clone(), wuerfel(l.nr), stufe == 0));
            form.weiter(usize::MAX);
            let neu = knautsch::verformen(&a.netz, l.art, &form, &l.delle, brand, leer);
            let t = transform(&l.lage, [1.0; 3]);
            let mut ids = Vec::new();
            for (stoff, n) in &neu {
                let mesh = netz_hin(r, n)?;
                r.set_lods(mesh, &[Lod { mesh: None, below: WEG }])?;
                let m = stoffe::stoff(*stoff, l.farbe, true, brand && !matches!(*stoff, Teilstoff::Glas | Teilstoff::Klar));
                ids.push((s.add(Instance { mesh, material: material[m.1 as usize], transform: t })?, mesh));
            }
            let neu = Eines { ids, eigen: true, nr: l.delle.nr, stufe, brand, wann: self.bild, lage: l.lage, form: Some(form) };
            if let Some(e) = self.da.insert(l.nr, neu) {
                Self::weg(r, s, e)?;
            }
        }
        let gemacht = gemacht[0] + gemacht[1];
        self.gemacht += gemacht;
        self.zeit[0] = plat::time_us() - uhr;
        self.zeit[1] = self.zeit[1].max(self.zeit[0]);
        if gemacht > 0 {
            self.alle += self.zeit[0];
            self.bilder += 1;
        }
        Ok(())
    }

    /// (for the measurements)
    pub fn stand(&self) -> String {
        alloc::format!("{} berührte Autos, {} Netze verformt, im Mittel {} µs in einem Bild, höchstens {}", self.da.len(), self.gemacht, self.alle / self.bilder.max(1), self.zeit[1])
    }
}

/// nothing to be seen of it: a touched one's place among the land's things
pub const FORT: Transform = Transform { pos: [0.0, -4000.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.001; 3] };
