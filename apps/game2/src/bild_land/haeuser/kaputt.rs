// bild_land/haeuser/kaputt -- the buildings that are no longer whole: near by each has a mesh of its own (truemmer.rs), and its square goes on without it
//
//   Kaputt     which there are (as the game has them: zerstoerung), by squares of 100 m; their own meshes; which squares are to be made anew
//   Marke      where a building's triangles lie in the meshes of its square: they are taken out (Renderer::blank_indices) in the very picture in which its own
//              mesh comes, so that it is never there twice and never missing
//
// A wall that a neighbour hid is not in the pictures of a town (mod.rs `verdeckt`).  Once that neighbour is open those beside it get a mesh of their own too, with
// the wall (`nackt`).
//
// A building somebody is in or before (Betreten) has a mesh of its own, too: the same front, its rooms behind it, its doors' leaves by themselves.
//
// A whole town costs nothing here.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::zerstoerung::werk::Werk;
use game2_core::zerstoerung::{HausNr, Klasse, Schaden};
use render3d::{CompactGrid, CompactVertices, MaterialId, MeshId, Renderer, Scene, Transform};

use super::form::Bauplatz;
use super::truemmer::{self, Lage};
use super::zellen::{self, Platz, Teil, SEITE};
use super::{feuer, schnitt, stoffe, tueren, Stufe};
use crate::bild_land::schlange::{Art, Blick, Schlange, Strom, Zeitmass};
use crate::bild_land::{netz_hin, Stoff, Welt};

pub type Karte = BTreeMap<HausNr, Arc<Schaden>>;
/// the buildings one can go into now: of each its doors that are not shut (Aufbau::tueren, how far open: radians)
pub type Betreten = Vec<(HausNr, Vec<(u16, f32)>)>;

/// between two ticks: how far the doors are open
pub fn zwischen(a: &Betreten, b: &mut Betreten, k: f32) {
    for (nr, offen) in b {
        if let Some((_, vorher)) = a.iter().find(|q| q.0 == *nr) {
            for (t, w) in offen {
                let v = vorher.iter().find(|q| q.0 == *t).map_or(0.0, |q| q.1);
                *w = v + (*w - v) * k;
            }
        }
    }
}

/// how much of a building its own mesh has: without its rooms, with them, with doors that swing
const SCHLICHT: u8 = 0;
const RAEUME: u8 = 1;
const TUEREN: u8 = 2;

/// so near its edges are made brick by brick and its rooms are there: (from, until) in metres to its middle
const FEIN: [f64; 2] = [46.0, 58.0];
/// so many of them at most
const FEINE: usize = 12;
/// buildings put up in a picture at most
const JE_BILD: usize = 2;

#[derive(Clone, Debug)]
pub struct Marke {
    pub nr: HausNr,
    pub stuecke: Vec<(Stoff, u32, u32)>,
}

struct Neu {
    lauf: u32,
    fein: u8,
    um: [f64; 2],
    /// its floor: what its points are about
    hoch: f64,
    teile: Vec<(Stoff, Kurz)>,
    /// its doors: which, their hinge (over `um`, its height), which way, how far up, their meshes about the hinge
    fluegel: Vec<(tueren::Fluegel, Vec<(Stoff, Kurz)>)>,
    /// where a lamp burns in the evening
    lampen: Vec<[f64; 3]>,
}

/// a mesh as it goes up: 16 bytes a corner where its values allow it, else as it came
pub enum Kurz {
    Klein(CompactVertices, Vec<u32>),
    Voll(crate::bild_weite::Netz),
}

/// from so many vertices on a material gets a mesh of its own farther off (stoffe::aufteilen)
const GROSS: usize = 700;

/// its heights are to be over `hoch`
pub fn kurz((stoff, mut m): Teil, hoch: f32) -> (Stoff, Kurz) {
    // (in a bundle, in a window a normal's length says something, and only the long form has it.  Its patterns lie a few centimetres aside: not for what one
    // stands before)
    if stoff.0 != stoffe::EINZELN {
        m.0.iter_mut().for_each(|p| p[1] -= hoch);
        return (stoff, Kurz::Voll(m));
    }
    (stoff, kompakt(m, hoch))
}

/// 16 bytes a corner, if it can be: its texture repeats, a normal is a way and nothing else
pub fn kompakt(mut m: crate::bild_weite::Netz, hoch: f32) -> Kurz {
    m.0.iter_mut().for_each(|p| p[1] -= hoch);
    let n: Vec<_> = m.1.iter().map(|n| super::form::einheit(*n)).collect();
    let mut uv = m.2.clone();
    render3d::center_uvs(&mut uv, &[&m.3]);
    match CompactGrid::of(&m.0).and_then(|g| CompactVertices::new(&m.0, &n, &uv, g)) {
        Some(v) => Kurz::Klein(v, m.3),
        None => Kurz::Voll(m),
    }
}

impl Kurz {
    pub fn hin(&self, r: &mut Renderer) -> gpu::Result<(MeshId, usize)> {
        Ok(match self {
            Kurz::Klein(v, i) => {
                crate::bild_land::raum(r, v.len().div_ceil(2), i.len())?;
                (r.add_compact_mesh(v, i)?, v.len())
            }
            Kurz::Voll(m) => (netz_hin(r, m)?, m.0.len()),
        })
    }
}

/// a door's leaf in the scene
struct Fluegel {
    tuer: u16,
    sinn: f32,
    hub: f32,
    platz: Platz,
    /// how far open it is shown (none: not turned yet)
    winkel: Option<f32>,
}

struct Einzel {
    lauf: u32,
    fein: u8,
    zelle: (i32, i32),
    platz: Platz,
    fluegel: Vec<Fluegel>,
    lampen: Vec<[f64; 3]>,
}

impl Einzel {
    fn zeigen(&mut self, s: &mut Scene, material: &[Vec<MaterialId>]) -> gpu::Result<()> {
        zellen::zeigen(s, material, &mut self.platz, true)?;
        for f in &mut self.fluegel {
            zellen::zeigen(s, material, &mut f.platz, true)?;
        }
        Ok(())
    }

    fn weg(self, r: &mut Renderer, s: &mut Scene, punkte: &mut usize) -> gpu::Result<()> {
        for f in self.fluegel {
            zellen::weg_damit(r, s, f.platz, punkte)?;
        }
        zellen::weg_damit(r, s, self.platz, punkte)
    }
}

/// its meshes up, not shown yet
fn hinauf(r: &mut Renderer, (um, hoch): ([f64; 2], f64), teile: &[(Stoff, Kurz)], punkte: &mut usize) -> gpu::Result<Platz> {
    let mut p = Platz::default();
    (p.um, p.hoch) = (um, hoch);
    for (stoff, m) in teile {
        let (mesh, zahl) = m.hin(r)?;
        if stoffe::dach(*stoff) {
            r.set_far_caster(mesh, true)?;
        }
        p.teile.push((mesh, *stoff, None));
        *punkte += zahl;
        p.punkte += zahl;
    }
    Ok(p)
}

pub struct Kaputt {
    lauf: u32,
    pub karte: Arc<Karte>,
    in_zelle: BTreeMap<(i32, i32), Vec<HausNr>>,
    /// whole ones beside an open one: which state of the damage opened it last
    nackt: BTreeMap<HausNr, u32>,
    /// those one can go into
    betreten: Betreten,
    da: BTreeMap<HausNr, Einzel>,
    strom: Strom<Option<Neu>>,
    warten: Vec<(HausNr, Neu)>,
    /// when something changed last in a square (µs): what was begun before that does not have it
    pub zeiten: BTreeMap<(i32, i32), u64>,
    /// squares whose middle stage is out of date
    pub alt: BTreeSet<(i32, i32)>,
}

impl Default for Kaputt {
    fn default() -> Kaputt {
        Kaputt { lauf: 0, karte: Arc::default(), in_zelle: BTreeMap::new(), nackt: BTreeMap::new(), betreten: Vec::new(), da: BTreeMap::new(), strom: Strom::neu(Art::Truemmer, 0), warten: Vec::new(), zeiten: BTreeMap::new(), alt: BTreeSet::new() }
    }
}

/// the square a building stands in
pub fn zelle_von(w: &Welt, nr: HausNr) -> (i32, i32) {
    let e = w.ecke(0, 0);
    let o = &w.l.orte[nr.0 as usize];
    let h = &o.bestand.haeuser[nr.1 as usize];
    (zellen::ab(((o.x + h.x) as f64 - e[0]) / SEITE), zellen::ab(((o.z + h.z) as f64 - e[1]) / SEITE))
}

/// do two buildings of a place touch (a hand between them at most)
fn beruehrt(b: &landstrich::typen::Bestand, p: usize, q: usize) -> bool {
    let nah = |a: &landstrich::typen::Trakt, b: &landstrich::typen::Trakt| {
        // (two rectangles apart along one of their four directions)
        let d = (b.x - a.x, b.z - a.z);
        [a.hin, (-a.hin.1, a.hin.0), b.hin, (-b.hin.1, b.hin.0)].iter().all(|e| {
            let halb = |t: &landstrich::typen::Trakt| 0.5 * (t.tief * (t.hin.0 * e.0 + t.hin.1 * e.1).abs() + t.breit * (t.hin.0 * e.1 - t.hin.1 * e.0).abs());
            (d.0 * e.0 + d.1 * e.1).abs() < halb(a) + halb(b) + 0.12
        })
    };
    b.teile(&b.haeuser[p]).iter().any(|t| b.teile(&b.haeuser[q]).iter().any(|u| nah(t, u)))
}

fn mitte(w: &Welt, nr: HausNr) -> [f64; 2] {
    let o = &w.l.orte[nr.0 as usize];
    let h = &o.bestand.haeuser[nr.1 as usize];
    [(o.x + h.x) as f64, (o.z + h.z) as f64]
}

/// how far its nearest wall is
fn vor_der_tuer(w: &Welt, nr: HausNr, b: &Blick) -> f64 {
    let o = &w.l.orte[nr.0 as usize];
    let auge = ((b.auge.x - o.x as f64) as f32, (b.auge.z - o.z as f64) as f32);
    o.bestand.teile(&o.bestand.haeuser[nr.1 as usize]).iter().map(|t| {
        let (u, v) = t.innen(auge.0, auge.1);
        let (u, v) = (u.clamp(-0.5 * t.breit, 0.5 * t.breit), v.clamp(-0.5 * t.tief, 0.5 * t.tief));
        b.weg((o.x + t.x - t.hin.1 * u + t.hin.0 * v) as f64, (o.z + t.z + t.hin.0 * u + t.hin.1 * v) as f64, 0.0)
    }).fold(f64::MAX, f64::min)
}

/// is anything of it seen from near by, from farther off
pub fn zaehlt(s: &Schaden, nah: bool) -> bool {
    s.stand.iter().any(|b| *b != 0) || nah && (!s.fern.is_empty() || feuer::verkohlt(s))
}

/// can one look through it at the wall of the one beside it
pub fn offen(s: &Schaden) -> bool {
    s.klasse >= Klasse::DachWeg
}

/// its own mesh.  `lauf`: the state of the damage it is made for
fn bauen(w: &Welt, nr: HausNr, lauf: u32, fein: u8) -> Option<Neu> {
    let s = w.schaden.lock().get(&nr).cloned();
    let um = mitte(w, nr);
    let mut p = Bauplatz::sparsam(um, zellen::KLEIN[0]);
    let betreten = fein == TUEREN;
    let (fluegel, lampen) = match s.filter(|s| zaehlt(s, true)) {
        Some(s) => truemmer::haus(w, &mut p, &schnitt::geerdet(Werk::mit(Land(w.l), nr, Some(&s))), Lage { betreten, ..Lage::von(Land(w.l), nr, &s, fein != SCHLICHT) }),
        None if betreten => truemmer::haus(w, &mut p, &Werk::neu(Land(w.l), nr), Lage { innen: true, betreten, ..Lage::default() }),
        None => {
            super::haus(w, &mut p, nr.0 as usize, nr.1 as usize, Stufe::Nah);
            Default::default()
        }
    };
    let hoch = w.ortsbild[nr.0 as usize].null[nr.1 as usize][0];
    let fluegel = fluegel.into_iter().map(|mut f| { let t = core::mem::take(&mut f.teile); (f, stoffe::aufteilen(t, usize::MAX).into_iter().map(|t| kurz(t, 0.0)).collect()) }).collect();
    let lampen = lampen.into_iter().map(|l| [um[0] + l[0] as f64, l[1] as f64, um[1] + l[2] as f64]).collect();
    let mut teile = zellen::fertig(p);
    teile.iter_mut().for_each(|t| zellen::schweissen(&mut t.1));
    Some(Neu { lauf, fein, um, hoch: hoch as f64, teile: stoffe::aufteilen(teile, if fein == SCHLICHT { GROSS } else { usize::MAX }).into_iter().map(|t| kurz(t, hoch)).collect(), fluegel, lampen })
}

impl Kaputt {
    /// what the game has now
    pub fn stand(&mut self, w: &Welt, (lauf, karte): &(u32, Arc<Karte>), alt_nah: &mut BTreeMap<(i32, i32), u64>) {
        if *lauf == self.lauf && Arc::ptr_eq(karte, &self.karte) {
            return;
        }
        self.lauf = *lauf;
        let vorher = core::mem::replace(&mut self.karte, karte.clone());
        *w.schaden.lock() = karte.clone();
        let jetzt = plat::time_us();
        for (nr, s) in karte.iter() {
            let a = vorher.get(nr);
            if a.is_some_and(|a| Arc::ptr_eq(a, s) || a.lauf == s.lauf) {
                continue;
            }
            let z = zelle_von(w, *nr);
            self.eintragen(z, *nr);
            if offen(s) && a.is_none_or(|a| !offen(a)) {
                let b = &w.l.orte[nr.0 as usize].bestand;
                for n in b.lage.nachbarn(nr.1 as usize) {
                    // (those that touch it)
                    let (n, z) = ((nr.0, *n), zelle_von(w, (nr.0, *n)));
                    if beruehrt(b, nr.1 as usize, n.1 as usize) {
                        self.nackt.insert(n, *lauf);
                        self.eintragen(z, n);
                        self.zeiten.insert(z, jetzt);
                        self.alt.insert(z);
                    }
                }
            }
            // (panes that burst far off are seen from near by only)
            if a.is_none_or(|a| a.stand != s.stand || a.klasse != s.klasse || feuer::verkohlt(a) != feuer::verkohlt(s) || feuer::russig(*nr, a) != feuer::russig(*nr, s)) && zaehlt(s, false) {
                self.zeiten.insert(z, jetzt);
                self.alt.insert(z);
            }
        }
        // (a new game: they stand again)
        let mut wieder: Vec<HausNr> = vorher.keys().filter(|n| !karte.contains_key(n)).copied().collect();
        if !wieder.is_empty() {
            // (what stands beside one that still lies open)
            let beide = core::mem::take(&mut self.nackt);
            for (n, l) in beide {
                let b = &w.l.orte[n.0 as usize].bestand;
                if b.lage.nachbarn(n.1 as usize).iter().any(|k| karte.get(&(n.0, *k)).is_some_and(|s| offen(s)) && beruehrt(b, n.1 as usize, *k as usize)) {
                    self.nackt.insert(n, l);
                } else if !karte.contains_key(&n) {
                    wieder.push(n);
                }
            }
        }
        for nr in &wieder {
            let z = zelle_von(w, *nr);
            if let Some(v) = self.in_zelle.get_mut(&z) {
                v.retain(|n| n != nr);
            }
            self.zeiten.insert(z, jetzt);
            self.alt.insert(z);
            alt_nah.insert(z, jetzt);
        }
    }

    pub fn leer(&self) -> bool {
        self.karte.is_empty() && self.da.is_empty() && self.nackt.is_empty()
    }

    /// which buildings one can go into now, how far their doors are open
    pub fn betreten(&mut self, w: &Welt, liste: &Betreten) {
        for (nr, _) in liste {
            // (from now on it keeps a mesh of its own: what is in its square's mesh stays blank)
            if !self.nackt.contains_key(nr) {
                self.nackt.insert(*nr, 0);
                self.eintragen(zelle_von(w, *nr), *nr);
            }
        }
        if self.betreten.len() != liste.len() || self.betreten.iter().zip(liste).any(|(a, b)| a != b) {
            self.betreten = liste.clone();
        }
    }

    /// the leaves as the game has them
    pub fn drehen(&mut self, s: &mut Scene) -> gpu::Result<()> {
        for (nr, offen) in &self.betreten {
            let Some(e) = self.da.get_mut(nr) else { continue };
            for f in &mut e.fluegel {
                let soll = offen.iter().find(|o| o.0 == f.tuer).map_or(0.0, |o| o.1);
                if f.winkel == Some(soll) || f.winkel.is_none() && soll == 0.0 || f.platz.teile.iter().all(|t| t.2.is_none()) {
                    continue;
                }
                f.winkel = Some(soll);
                let (rot, hub) = tueren::lage(f.sinn, f.hub, soll);
                for id in f.platz.teile.iter().filter_map(|t| t.2) {
                    s.set_transform(id, &Transform { rot, ..Transform::at([f.platz.um[0], f.platz.hoch + hub, f.platz.um[1]]) })?;
                }
            }
        }
        Ok(())
    }

    /// (in the evening) the lamps that burn in the buildings with rooms, the nearest first
    pub fn lampen(&self, auge: [f64; 3], weit: f64, zahl: usize) -> Vec<[f64; 3]> {
        let weg = |p: &[f64; 3]| (0..3).map(|k| (p[k] - auge[k]) * (p[k] - auge[k])).sum::<f64>();
        let mut v: Vec<[f64; 3]> = self.da.values().flat_map(|e| &e.lampen).filter(|p| weg(p) < weit * weit).copied().collect();
        v.sort_unstable_by(|a, b| weg(a).total_cmp(&weg(b)));
        v.truncate(zahl);
        v
    }

    fn eintragen(&mut self, z: (i32, i32), nr: HausNr) {
        let v = self.in_zelle.entry(z).or_default();
        if !v.contains(&nr) {
            v.push(nr);
        }
    }

    /// is it to have a mesh of its own: which state of the damage that shows
    fn soll(&self, nr: &HausNr) -> Option<u32> {
        let s = self.karte.get(nr).filter(|s| zaehlt(s, true)).map(|s| s.lauf);
        s.max(self.nackt.get(nr).copied())
    }

    /// those of a square that are to have a mesh of their own
    fn hier(&self, z: &(i32, i32)) -> impl Iterator<Item = HausNr> + '_ {
        self.in_zelle.get(z).into_iter().flatten().copied().filter(|n| self.soll(n).is_some())
    }

    /// are all of them made: only then a square may be shown without them
    pub fn bereit(&self, z: &(i32, i32)) -> bool {
        self.in_zelle.is_empty() || self.hier(z).all(|n| self.da.contains_key(&n))
    }

    /// what is wanted: the damaged ones of the squares near by.  `nah`: is a square there or on its way
    pub fn wollen(&mut self, w: &Arc<Welt>, sch: &Schlange, b: &Blick, weit: f64, sofort: bool) {
        if self.leer() && self.strom.warten.is_empty() {
            return;
        }
        let e = w.ecke(0, 0);
        let mut soll: Vec<(f64, HausNr)> = Vec::new();
        for z in crate::bild_land::ringe(b.auge, weit + 200.0, SEITE).filter(|z| self.in_zelle.contains_key(z)) {
            let o = [e[0] + z.0 as f64 * SEITE, e[1] + z.1 as f64 * SEITE];
            if b.weg_bald(o[0], o[1], SEITE, 4.0) < weit {
                soll.extend(self.hier(&z).map(|n| { let m = mitte(w, n); (b.weg(m[0], m[1], 0.0), n) }));
            }
        }
        soll.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let betreten = |nr: &HausNr| self.betreten.iter().any(|b| b.0 == *nr);
        // (the nearest by their walls: the middle of the one whose rubble one stands on may be farther than a shed's behind it)
        let mut nahe: Vec<(f64, HausNr)> = soll.iter().take_while(|q| q.0 < 120.0).filter(|q| betreten(&q.1) || self.karte.get(&q.1).is_some_and(|s| zaehlt(s, true))).map(|q| (vor_der_tuer(w, q.1, b), q.1)).collect();
        nahe.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let fein: BTreeMap<HausNr, u8> = nahe.iter().filter(|q| q.0 < FEIN[usize::from(self.da.get(&q.1).is_some_and(|d| d.fein != SCHLICHT))]).take(FEINE).map(|q| (q.1, if betreten(&q.1) { TUEREN } else { RAEUME })).collect();
        let stufe = |nr: &HausNr| fein.get(nr).copied().unwrap_or(SCHLICHT);
        let wunsch: Vec<((i32, i32), f32)> = soll.iter().filter(|q| {
            let Some(jetzt) = self.soll(&q.1) else { return false };
            let passt = |lauf: u32, f: u8| lauf == jetzt && f == stufe(&q.1);
            !self.da.get(&q.1).is_some_and(|d| passt(d.lauf, d.fein)) && !self.warten.iter().any(|n| n.0 == q.1 && passt(n.1.lauf, n.1.fein))
        }).map(|q| ((q.1.0 as i32, q.1.1 as i32), b.fehlt(mitte(w, q.1)[0], mitte(w, q.1)[1], 0.0, if self.da.contains_key(&q.1) { 5.0 } else { 12.0 }))).collect();
        let laeufe: BTreeMap<HausNr, u32> = wunsch.iter().map(|q| (q.0.0 as u16, q.0.1 as u32)).filter_map(|n| Some((n, self.soll(&n)?))).collect();
        let (w, fein) = (w.clone(), Arc::new((fein, laeufe)));
        self.strom.weiter(sch, wunsch, sofort, move |n| { let nr = (n.0 as u16, n.1 as u32); bauen(&w, nr, *fein.1.get(&nr)?, fein.0.get(&nr).copied().unwrap_or(SCHLICHT)) });
        for (n, neu) in self.strom.warten.drain(..) {
            let nr = (n.0 as u16, n.1 as u32);
            if let Some(neu) = neu {
                self.warten.retain(|q| q.0 != nr);
                self.warten.push((nr, neu));
            }
        }
    }

    /// up with those that are made; one whose square is shown takes its place in this picture.  `platz`: a square that is shown
    #[allow(clippy::too_many_arguments)]
    pub fn setzen<'a>(&mut self, r: &mut Renderer, s: &mut Scene, w: &Welt, material: &[Vec<MaterialId>], platz: &dyn Fn(&(i32, i32)) -> Option<&'a Platz>, zeit: &Zeitmass, sofort: bool, punkte: &mut usize) -> gpu::Result<()> {
        let mut zahl = 0;
        while !self.warten.is_empty() && zeit.frei() && (sofort || zahl < JE_BILD) {
            let (nr, neu) = self.warten.remove(0);
            if self.soll(&nr).is_none() {
                continue;
            }
            zahl += 1;
            let zelle = zelle_von(w, nr);
            let mut e = Einzel { lauf: neu.lauf, fein: neu.fein, zelle, platz: hinauf(r, (neu.um, neu.hoch), &neu.teile, punkte)?, fluegel: Vec::new(), lampen: neu.lampen };
            for (f, teile) in &neu.fluegel {
                let platz = hinauf(r, ([neu.um[0] + f.angel[0] as f64, neu.um[1] + f.angel[2] as f64], f.angel[1] as f64), teile, punkte)?;
                e.fluegel.push(Fluegel { tuer: f.tuer, sinn: f.sinn, hub: f.hub, platz, winkel: None });
            }
            if let Some(q) = platz(&zelle) {
                herausnehmen(r, s, material, q, nr)?;
                e.zeigen(s, material)?;
            }
            if let Some(alt) = self.da.insert(nr, e) {
                alt.weg(r, s, punkte)?;
            }
        }
        Ok(())
    }

    /// a square comes into the picture: its damaged buildings with it
    pub fn dazu(&mut self, r: &mut Renderer, s: &mut Scene, material: &[Vec<MaterialId>], z: &(i32, i32), p: &Platz, punkte: &mut usize) -> gpu::Result<()> {
        if self.in_zelle.is_empty() {
            return Ok(());
        }
        let hier: Vec<HausNr> = self.hier(z).collect();
        for nr in &hier {
            if let Some(e) = self.da.get_mut(nr) {
                herausnehmen(r, s, material, p, *nr)?;
                e.zeigen(s, material)?;
            }
        }
        // (those that stand again are in the square's own mesh)
        let fort: Vec<HausNr> = self.da.iter().filter(|e| e.1.zelle == *z && !hier.contains(e.0)).map(|e| *e.0).collect();
        for nr in fort {
            if let Some(e) = self.da.remove(&nr) {
                e.weg(r, s, punkte)?;
            }
        }
        Ok(())
    }

    /// a square is too far: `weg` says so
    pub fn fort(&mut self, r: &mut Renderer, s: &mut Scene, weg: &dyn Fn((i32, i32)) -> bool, punkte: &mut usize) -> gpu::Result<()> {
        let fort: Vec<HausNr> = self.da.iter().filter(|e| weg(e.1.zelle)).map(|e| *e.0).collect();
        for nr in fort {
            if let Some(e) = self.da.remove(&nr) {
                e.weg(r, s, punkte)?;
            }
        }
        Ok(())
    }

    /// (for the measurements) buildings with a mesh of their own, how many of them with their rooms, their vertices
    pub fn zahlen(&self) -> [usize; 4] {
        [self.karte.len(), self.da.len(), self.da.values().filter(|e| e.fein != SCHLICHT).count(), self.da.values().map(|e| e.platz.punkte).sum()]
    }

    pub fn wartet(&self) -> usize {
        self.warten.len() + self.strom.warten.len()
    }
}

/// a building's triangles out of its square's meshes
fn herausnehmen(r: &mut Renderer, s: &mut Scene, material: &[Vec<MaterialId>], p: &Platz, nr: HausNr) -> gpu::Result<()> {
    if crate::flag("--ohne-ausblenden") {
        return Ok(());
    }
    for m in p.marken.iter().filter(|m| m.nr == nr) {
        for (stoff, von, zahl) in &m.stuecke {
            if let Some(t) = p.teile.iter().find(|t| t.1 == *stoff) {
                r.blank_indices(t.0, *von, *zahl)?;
                // (a mesh that throws far shadows changed: the scene looks at that mesh's instance alone when it is among what changed, else at every one
                // there is, 50 ms in a town)
                if let Some(id) = t.2 {
                    s.set_material(id, material[stoff.0 as usize][stoff.1 as usize])?;
                }
            }
        }
    }
    Ok(())
}
