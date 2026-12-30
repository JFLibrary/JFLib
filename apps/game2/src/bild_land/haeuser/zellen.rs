// bild_land/haeuser/zellen -- the nearer town: squares of 100 m (100 to a kilometre), made on the queue's threads (../schlange.rs), put up mesh by mesh
//
//   middle    all of a kilometre at once, when the eye comes within MITTE of it; the kilometre's far mesh goes when they are there
//   near      a square by itself within NAH; its middle one goes meanwhile
//
// A building that was hit goes its own way near by (kaputt.rs); in the middle distance its square is made anew.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::Vec3;
use render3d::{Instance, InstanceId, MaterialId, MeshId, Renderer, Scene, Transform};
use rt::sync::SpinLock;

use super::form::Bauplatz;
use super::kaputt::{kurz, Kaputt, Karte, Kurz, Marke};
use super::modelle::{Modelle, Stelle, Zustand};
use super::{stoffe, Stufe};
use crate::bild_land::schlange::{Art, Blick, Schlange, Strom, Zeitmass};
use crate::bild_land::{ringe, Stoff, Welt, KACHEL};
use crate::bild_weite::{self as weite, Netz};
use game2_core::land_boden::Landfall;
use game2_core::zerstoerung::HausNr;

/// squares a side of a kilometre
pub const TEILE: i32 = 10;
pub const SEITE: f64 = KACHEL / TEILE as f64;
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
/// (of a middle square) from so many vertices on a material gets a mesh of its own (stoffe::aufteilen)
const GROSS: usize = 1200;
/// (gebuendelt) so many damaged buildings in a kilometre
const VIELE: usize = 24;
/// things and trees put in or taken out in a picture
const DINGE_JE_BILD: usize = 500;

pub type Teil = (Stoff, Netz);
/// a square: its number, the middle its points are about, its meshes, what stands there
type Fertig = ((i32, i32), [f64; 2], Vec<Teil>, Vec<Stelle>);
/// the same as it goes to the card: over which height its points are, then its meshes in their short form
type Oben = ((i32, i32), [f64; 2], f64, Vec<(Stoff, Kurz)>, Vec<Stelle>);

/// (away from the picture's thread: the short form of a full square takes milliseconds)
fn nach_oben(w: &Welt, (z, um, teile, stellen): Fertig) -> Oben {
    // (its heights over its middle: only there a short vertex has them)
    let hoch = if teile.iter().any(|t| t.0.0 == stoffe::EINZELN) { w.l.hoehe(um[0] as f32, um[1] as f32) } else { 0.0 };
    (z, um, hoch as f64, teile.into_iter().map(|t| kurz(t, hoch)).collect(), stellen)
}

#[derive(Default)]
pub struct Platz {
    pub um: [f64; 2],
    /// what the heights of its points are over
    pub hoch: f64,
    pub teile: Vec<(MeshId, Stoff, Option<InstanceId>)>,
    /// (near by) where its buildings lie in its meshes
    pub marken: Vec<Marke>,
    /// where things stand; they are in the scene as `ids` as long as they are shown
    stellen: Vec<Stelle>,
    ids: Vec<InstanceId>,
    /// how many of `stellen` are in
    drin: usize,
    /// vertices (for the measurements)
    pub punkte: usize,
    /// which of `stellen` are boats, the first of each one's instances
    boote: Vec<(usize, usize)>,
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
    strom_mitte: Strom<(u64, Vec<Oben>)>,
    strom_nah: Strom<(u64, Oben, Vec<Marke>)>,
    /// single squares of the middle stage whose buildings changed
    strom_zelle: Strom<(u64, Oben)>,
    /// (of near squares on their way) their marks; those that are up but wait for their damaged buildings
    marken: BTreeMap<(i32, i32), Vec<Marke>>,
    halbe: Vec<((i32, i32), Platz)>,
    /// the buildings that are not whole any more
    pub kaputt: Kaputt,
    /// made, not yet put up; the one that is just being put up
    warten: Vec<(bool, Oben)>,
    gerade: Option<(bool, (i32, i32), Platz, Vec<(Stoff, Kurz)>)>,
    /// for the measurements: vertices now, the longest a kilometre and a square took (µs)
    pub punkte: usize,
    pub laengste: Arc<SpinLock<[u64; 2]>>,
    /// the longest it held a picture up: what goes, meshes put up, things put in (µs)
    pub haelt: [u64; 3],
    /// vertices put up so far
    pub hinauf: usize,
    /// the trees that lie: which way, since when; the things run over; how many of them and of the walls there were the last time
    liegt: BTreeMap<(i32, i32), ([f64; 2], f64)>,
    /// those without their crowns
    kahl: Arc<super::super::stuempfe::Entkront>,
    platt: BTreeSet<(i32, i32)>,
    platt_zahl: usize,
    liste: Arc<game2_core::land_boden::Liste>,
    /// those of them whose place is a crater now: nothing of them is there; pieces of walls whose square knows of the crater there
    loch: BTreeSet<(i32, i32)>,
    loch_zaun: BTreeSet<(u16, u32, u32)>,
    /// those of them that fell over (lamps, signs): which way, since when
    gekippt: BTreeMap<(i32, i32), ([f64; 2], f64)>,
    /// near squares whose walls are no longer as they were made: they are made anew, the old ones stay until then; since when
    /// (µs: one that was begun before that is out of date already).  Farther off: Kaputt::alt
    alt_nah: BTreeMap<(i32, i32), u64>,
}

/// (gefallen) one that fell lies: its time from then on
const LIEGT: f64 = 9.0;

/// what is in one of two lists alone or differs in them; both are in the order of `nr`
pub fn unterschied<T: PartialEq, K: Ord>(a: &[T], b: &[T], nr: impl Fn(&T) -> K, mut f: impl FnMut(&T)) {
    let (mut i, mut k) = (0, 0);
    while i < a.len() || k < b.len() {
        let wie = match (a.get(i), b.get(k)) {
            (Some(p), Some(q)) => nr(p).cmp(&nr(q)),
            (Some(_), None) => core::cmp::Ordering::Less,
            _ => core::cmp::Ordering::Greater,
        };
        match wie {
            core::cmp::Ordering::Less => f(&a[i]),
            core::cmp::Ordering::Greater => f(&b[k]),
            core::cmp::Ordering::Equal if a[i] != b[k] => f(&b[k]),
            core::cmp::Ordering::Equal => {}
        }
        i += usize::from(wie.is_le());
        k += usize::from(wie.is_ge());
    }
}

fn ding_zustand(loch: &BTreeSet<(i32, i32)>, platt: &BTreeSet<(i32, i32)>, gekippt: &BTreeMap<(i32, i32), ([f64; 2], f64)>, nr: &(i32, i32)) -> Zustand {
    if loch.contains(nr) { Zustand::Fort } else if platt.contains(nr) { gekippt.get(nr).map_or(Zustand::Platt, |k| Zustand::Gefallen(k.0, k.1)) } else { Zustand::Steht }
}

/// where the ground is so much lower than it was (m) a thing is gone
pub const LOCH: f32 = -0.30;

pub fn ab(v: f64) -> i32 {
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
        Zellen { nah_ab, mitte_ab, kahl: Arc::default(), loch: BTreeSet::new(), loch_zaun: BTreeSet::new(), modelle: None, mitte: BTreeMap::new(), nah: BTreeMap::new(), strom_mitte: Strom::neu(Art::Ort, 0), strom_nah: Strom::neu(Art::OrtNah, 0), strom_zelle: Strom::neu(Art::OrtZelle, 0), marken: BTreeMap::new(), halbe: Vec::new(), kaputt: Kaputt::default(), warten: Vec::new(), gerade: None, punkte: 0, laengste: Arc::new(SpinLock::new([0; 2])), haelt: [0; 3], hinauf: 0, liegt: BTreeMap::new(), platt: BTreeSet::new(), platt_zahl: 0, liste: Arc::default(), gekippt: BTreeMap::new(), alt_nah: BTreeMap::new() }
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
    let kaputt = w.schaden.lock().clone();
    let mut wund = [false; (TEILE * TEILE) as usize];
    for &(o, h) in &w.an(i, k).haeuser {
        let n = in_zelle(w, i, k, o, h) as usize;
        wund[n] |= kaputt.contains_key(&(o as u16, h));
        super::haus_jetzt(w, &mut plaetze[n], o as usize, h as usize, stufe, &kaputt);
    }
    let zelle = |x: f64, z: f64| { let n = |v: f64| ((v / SEITE) as i32).clamp(0, TEILE - 1); (n(z - e[1]) * TEILE + n(x - e[0])) as usize };
    for (n, p) in plaetze.iter_mut().enumerate() {
        super::zaeune(w, p, i, k, stufe, &|x, z| zelle(x, z) == n);
    }
    // (about each square's own middle)
    let ohne = ohne();
    super::stellen(w, i, k, [0.0; 2], true, &|_, _| true, &mut |x, z, mut s| {
        if ohne[usize::from(s.ist_baum())] {
            return;
        }
        let q = &mut v[zelle(x, z)];
        (s.ort[0], s.ort[2]) = ((x - q.1[0]) as f32, (z - q.1[1]) as f32);
        q.3.push(s);
    });
    for ((z, p), wund) in v.iter_mut().zip(plaetze).zip(wund) {
        z.2 = fertig(p);
        if wund {
            z.2.iter_mut().for_each(|t| schweissen(&mut t.1));
        }
    }
    v.retain(|z| !z.2.is_empty() || !z.3.is_empty());
    v
}

/// one of a kilometre's squares in the middle stage by itself: something in it was hit
fn zelle_bauen(w: &Welt, z: (i32, i32), fein: bool) -> Fertig {
    let stufe = if fein { Stufe::Mittel } else { Stufe::Weit };
    let (i, k) = km_von(z);
    let (a, b) = (z.0.rem_euclid(TEILE), z.1.rem_euclid(TEILE));
    let e = w.ecke(i, k);
    let um = [e[0] + (a as f64 + 0.5) * SEITE, e[1] + (b as f64 + 0.5) * SEITE];
    let mut p = Bauplatz::sparsam(um, KLEIN[1]);
    let kaputt = w.schaden.lock().clone();
    for &(o, h) in &w.an(i, k).haeuser {
        if in_zelle(w, i, k, o, h) == b * TEILE + a {
            super::haus_jetzt(w, &mut p, o as usize, h as usize, stufe, &kaputt);
        }
    }
    let zelle = |x: f64, y: f64| { let n = |v: f64| ((v / SEITE) as i32).clamp(0, TEILE - 1); n(y - e[1]) * TEILE + n(x - e[0]) == b * TEILE + a };
    super::zaeune(w, &mut p, i, k, stufe, &zelle);
    let ohne = ohne();
    let mut st = Vec::new();
    super::stellen(w, i, k, [0.0; 2], true, &|_, _| true, &mut |x, y, mut s| {
        if !ohne[usize::from(s.ist_baum())] && zelle(x, y) {
            (s.ort[0], s.ort[2]) = ((x - um[0]) as f32, (y - um[1]) as f32);
            st.push(s);
        }
    });
    let mut teile = fertig(p);
    teile.iter_mut().for_each(|t| schweissen(&mut t.1));
    (z, um, teile, st)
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
    nah_mit(w, z).0
}

/// (whole triangles, an even number of them: a part of a mesh with short indices goes in pairs)
fn auffuellen(m: &mut Netz, von: usize) {
    if (m.3.len() - von) % 6 != 0 && let Some(&i) = m.3.last() {
        m.3.extend([i; 3]);
    }
}

/// ... and where each building lies in its meshes as they go to the card.  The damaged ones are left out
fn nah_mit(w: &Welt, z: (i32, i32)) -> (Fertig, Vec<Marke>) {
    let (i, k) = (z.0.div_euclid(TEILE), z.1.div_euclid(TEILE));
    let (a, b) = (z.0.rem_euclid(TEILE), z.1.rem_euclid(TEILE));
    let e = w.ecke(i, k);
    let um = [e[0] + (a as f64 + 0.5) * SEITE, e[1] + (b as f64 + 0.5) * SEITE];
    let mut p = Bauplatz::sparsam(um, KLEIN[0]);
    let kaputt = w.schaden.lock().clone();
    let mut marken: Vec<Marke> = Vec::new();
    for &(o, h) in &w.an(i, k).haeuser {
        let nr: HausNr = (o as u16, h);
        if in_zelle(w, i, k, o, h) != b * TEILE + a || kaputt.get(&nr).is_some_and(|s| super::kaputt::zaehlt(s, true)) {
            continue;
        }
        let vor: Vec<usize> = p.teile.iter().map(|t| t.1.3.len()).collect();
        super::haus(w, &mut p, o as usize, h as usize, Stufe::Nah);
        let mut stuecke = Vec::new();
        for (n, t) in p.teile.iter_mut().enumerate() {
            let von = vor.get(n).copied().unwrap_or(0);
            if t.1.3.len() > von {
                auffuellen(&mut t.1, von);
                stuecke.push((t.0, von as u32, (t.1.3.len() - von) as u32));
            }
        }
        marken.push(Marke { nr, stuecke });
    }
    let hier = |x: f64, y: f64| ((x - e[0]) / SEITE) as i32 == a && ((y - e[1]) / SEITE) as i32 == b;
    super::zaeune(w, &mut p, i, k, Stufe::Nah, &hier);
    super::netze(w, &mut p, i, k, &hier);
    let mut st = Vec::new();
    let ohne = ohne();
    super::stellen(w, i, k, um, false, &hier, &mut |_, _, s| if !ohne[0] { st.push(s) });
    p.teile.iter_mut().for_each(|t| auffuellen(&mut t.1, 0));
    let teile = fertig(p);
    // (stoffe::buendeln puts them one after the other into one mesh)
    let mut o = 0u32;
    let ab: Vec<(Stoff, u32)> = teile.iter().filter(|t| stoffe::FAMILIE.contains(&t.0)).map(|t| { let a = o; o += t.1.3.len() as u32; (t.0, a) }).collect();
    for q in marken.iter_mut().flat_map(|m| &mut m.stuecke) {
        if let Some(a) = ab.iter().find(|a| a.0 == q.0) {
            (q.0, q.1) = (stoffe::BAU, q.1 + a.1);
        }
    }
    ((z, um, teile, st), marken)
}

/// (for the measurements) `--haus-ohne dinge,baeume,spuren`
fn ohne() -> [bool; 3] {
    let a = crate::arg("--haus-ohne").unwrap_or_default();
    ["dinge", "baeume", "spuren"].map(|n| a.split(',').any(|t| t == n))
}

/// corners that are the same in all they say become one, those no triangle has go: damaged houses are made tile by tile, each piece with corners of its own, and
/// what fell out of them (halt::absturz) left its corners behind.  The triangles stay as they are, in their order
pub fn schweissen(m: &mut Netz) {
    let n = m.0.len();
    if n < 64 {
        return;
    }
    // (-0 and 0 are one)
    let wort = |i: usize| {
        let (p, q, t) = (m.0[i], m.1[i], m.2[i]);
        [p[0], p[1], p[2], q[0], q[1], q[2], t[0], t[1]].map(|v| (v + 0.0).to_bits())
    };
    let maske = (2 * n).next_power_of_two() - 1;
    let mut fach: Vec<u32> = alloc::vec![u32::MAX; maske + 1];
    let mut neu: Vec<u32> = alloc::vec![u32::MAX; n];
    let mut alt: Vec<u32> = Vec::with_capacity(n);
    for i in &mut m.3 {
        let k = *i as usize;
        if neu[k] == u32::MAX {
            let w = wort(k);
            let mut h = w.iter().fold(0u32, |h, v| (h ^ v).wrapping_mul(0x9E37_79B1).rotate_left(13));
            h ^= h >> 15;
            let mut f = h as usize & maske;
            neu[k] = loop {
                match fach[f] {
                    u32::MAX => {
                        fach[f] = alt.len() as u32;
                        alt.push(k as u32);
                        break fach[f];
                    }
                    da if wort(alt[da as usize] as usize) == w => break da,
                    _ => f = f + 1 & maske,
                }
            };
        }
        *i = neu[k];
    }
    m.0 = alt.iter().map(|k| m.0[*k as usize]).collect();
    m.1 = alt.iter().map(|k| m.1[*k as usize]).collect();
    m.2 = alt.iter().map(|k| m.2[*k as usize]).collect();
}

pub fn fertig(p: Bauplatz) -> Vec<Teil> {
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
fn gebuendelt(w: &Welt, (i, k): (i32, i32), mut v: Vec<Fertig>) -> Vec<Fertig> {
    // (once many buildings are hit its squares are made of more: the large materials by themselves, in the short form)
    let karte = w.schaden.lock().clone();
    let viele = !karte.is_empty() && w.an(i, k).haeuser.iter().filter(|h| karte.contains_key(&(h.0 as u16, h.1))).nth(VIELE).is_some();
    let ab = if viele { GROSS } else { usize::MAX };
    for f in &mut v {
        f.2 = stoffe::aufteilen(core::mem::take(&mut f.2), ab);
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
        self.strom_mitte.warten.len() + self.strom_nah.warten.len() + self.warten.len() + self.gerade.is_some() as usize + self.strom_zelle.warten.len() + self.halbe.len() + self.kaputt.wartet()
    }

    pub fn stand(&self) -> alloc::string::String {
        let l = *self.laengste.lock();
        let k = self.kaputt.zahlen();
        alloc::format!("getroffen {} Häuser, {} mit eigenem Netz ({} fein, {:.2} Mio. Punkte); Ort: {} km² und {} Zellen nah, {:.1} Mio. Punkte ({:.0} MB), längster Bau {:.0} ms je km² (Fernbild und Boden {:.0}, höchstens {:.1} MB), {:.0} ms je Zelle; hielt höchstens auf: {:?} µs (fort, hinauf, zeigen)", k[0], k[1], k[2], k[3] as f64 / 1e6, self.mitte.len(), self.nah.len(), self.punkte as f64 / 1e6, self.punkte as f64 * 34.5 / 1e6, l[0] as f64 / 1000.0, super::FERNZEIT.load(core::sync::atomic::Ordering::Relaxed) as f64 / 1000.0, super::FERNPUNKTE.load(core::sync::atomic::Ordering::Relaxed) as f64 * 35.0 / 1e6, l[1] as f64 / 1000.0, self.haelt)
    }

    /// what the game has of damage (zerstoerung)
    pub fn truemmer(&mut self, w: &Welt, stand: &(u32, Arc<Karte>)) {
        self.kaputt.stand(w, stand, &mut self.alt_nah);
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
            let Some(n) = p.stellen.iter().position(|t| t.nr == nr && t.ist_baum() == baum).filter(|n| *n < p.drin) else { continue };
            let vor: usize = p.stellen[..n].iter().map(|t| m.zahl(t)).sum();
            let t = m.lage(p.um, &p.stellen[n], wie);
            for (k, &id) in p.ids.iter().skip(vor).take(m.zahl(&p.stellen[n])).enumerate() {
                s.set_transform(id, &t)?;
                if let Some(mesh) = m.netz(&p.stellen[n], k, wie) {
                    s.set_mesh(id, mesh)?;
                }
            }
        }
        Ok(())
    }

    /// the boats about the eye as they rock just now (nobody sees it from farther off)
    pub fn schaukeln(&self, s: &mut Scene, w: &Welt, auge: Vec3, t: f64) -> gpu::Result<()> {
        const WEIT: f64 = 240.0;
        let Some(m) = &self.modelle else { return Ok(()) };
        let e = w.ecke(0, 0);
        for k in ringe(auge, WEIT, KACHEL).filter_map(|k| self.mitte.get(&k)) {
            for (z, p) in k.zellen.iter().filter(|c| !c.1.boote.is_empty()) {
                let weg = |a: f64, o: f64, n: i32| { let d = a - (o + n as f64 * SEITE); (-d).max(d - SEITE).max(0.0) };
                if weg(auge.x, e[0], z.0).max(weg(auge.z, e[1], z.1)) > WEIT {
                    continue;
                }
                for &(n, erste) in p.boote.iter().filter(|b| b.0 < p.drin) {
                    let st = &p.stellen[n];
                    if self.platt.contains(&st.nr) {
                        continue;
                    }
                    let q = m.schaukeln(p.um, st, t);
                    for &id in p.ids.iter().skip(erste).take(m.zahl(st)) {
                        s.set_transform(id, &q)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// trees that have no crown any more
    pub fn entkront(&mut self, s: &mut Scene, w: &Welt, neu: &Arc<super::super::stuempfe::Entkront>) -> gpu::Result<()> {
        if Arc::ptr_eq(&self.kahl, neu) || self.kahl.is_empty() && neu.is_empty() {
            return Ok(());
        }
        let alt = core::mem::replace(&mut self.kahl, neu.clone());
        for (nr, (t, ..)) in neu.iter().filter(|n| !alt.contains_key(n.0)) {
            self.stellen(s, w, t.x as f64, t.z as f64, true, *nr, Zustand::Fort)?;
        }
        // (a new game)
        for (nr, (t, ..)) in alt.iter().filter(|n| !neu.contains_key(n.0)) {
            self.stellen(s, w, t.x as f64, t.z as f64, true, *nr, Zustand::Steht)?;
        }
        Ok(())
    }

    /// how a thing of a place is just now
    fn ding_zustand(&self, nr: &(i32, i32)) -> Zustand {
        ding_zustand(&self.loch, &self.platt, &self.gekippt, nr)
    }

    /// what fell and what is down: `faelle` the trees, those that fall just now among them; of the places' walls and things `liste` what lies, `faellt` what
    /// falls just now
    pub fn gefallen(&mut self, s: &mut Scene, w: &Welt, faelle: &[Landfall], liste: &Arc<game2_core::land_boden::Liste>, faellt: &[(u16, u32, [f64; 2], f64)]) -> gpu::Result<()> {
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
            if self.kahl.contains_key(&nr) {
                continue;
            }
            self.stellen(s, w, f.stamm.x as f64, f.stamm.z as f64, true, nr, Zustand::Gefallen(f.hin, f.seit))?;
        }
        // ---- lamps and signs that fall just now
        for &(o, n, hin, seit) in faellt {
            let nr = (o as i32, n as i32);
            self.gekippt.insert(nr, (hin, seit));
            self.platt.insert(nr);
            let (ort, d) = (&w.l.orte[o as usize], &w.l.orte[o as usize].bestand.dinge[n as usize]);
            self.stellen(s, w, (ort.x + d.x) as f64, (ort.z + d.z) as f64, false, nr, Zustand::Gefallen(hin, seit))?;
        }
        if Arc::ptr_eq(liste, &self.liste) {
            return Ok(());
        }
        let vorher = core::mem::replace(&mut self.liste, liste.clone());
        self.platt_zahl = liste.platt.len();
        // ---- things: those that are no longer as they were (both lists are in order: only what is in one of them is looked at)
        let ding = |p: &(u16, bool, u32, u32)| (!p.1).then_some((p.0 as i32, p.2 as i32));
        let mut anders: BTreeSet<(i32, i32)> = BTreeSet::new();
        let mut waende: Vec<(u16, u32, u32)> = Vec::new();
        unterschied(&vorher.platt, &liste.platt, |p| (!p.1, p.0, p.2, p.3), |p| match ding(p) {
            Some(n) => { anders.insert(n); }
            None => waende.push((p.0, p.2, p.3)),
        });
        unterschied(&vorher.gekippt, &liste.gekippt, |k| (k.0, k.1), |k| { anders.insert((k.0 as i32, k.1 as i32)); });
        anders.extend(self.gekippt.iter().filter(|k| k.1.1 < LIEGT).map(|k| *k.0));
        let erde = w.erde();
        for nr in anders {
            let (o, n) = (nr.0 as u16, nr.1 as u32);
            let da = liste.platt.binary_search_by_key(&(true, o, n, 0), |p| (!p.1, p.0, p.2, p.3)).is_ok();
            let gekippt = liste.gekippt.binary_search_by_key(&(o, n), |k| (k.0, k.1)).ok().map(|k| (liste.gekippt[k].2, LIEGT)).or_else(|| faellt.iter().find(|f| (f.0, f.1) == (o, n)).map(|f| (f.2, f.3)));
            let gefallen = |k: Option<([f64; 2], f64)>| k.map(|k| (k.0, k.1 >= 2.2));
            let alt = match gekippt {
                Some(k) => self.gekippt.insert(nr, k),
                None => self.gekippt.remove(&nr),
            };
            let war = if da { !self.platt.insert(nr) } else { self.platt.remove(&nr) };
            if war == da && gefallen(alt) == gefallen(gekippt) {
                continue;
            }
            let ort = &w.l.orte[nr.0 as usize];
            let d = &ort.bestand.dinge[nr.1 as usize];
            let (x, z) = ((ort.x + d.x) as f64, (ort.z + d.z) as f64);
            if !da {
                self.loch.remove(&nr);
            } else if erde.hub(x, z) < LOCH {
                self.loch.insert(nr);
            }
            self.stellen(s, w, x, z, false, nr, self.ding_zustand(&nr))?;
        }
        // ---- walls: their squares anew
        if !waende.is_empty() {
            *w.platt.lock() = Arc::new(liste.platt.iter().filter(|p| p.1).map(|p| (p.0, p.2, p.3)).collect());
        }
        let e = w.ecke(0, 0);
        for q in waende {
            let o = &w.l.orte[q.0 as usize];
            // (a wall belongs to the square of its first point)
            let Some(p) = o.bestand.zaeune[q.1 as usize].punkte.first() else { continue };
            let z = (ab(((o.x + p.0) as f64 - e[0]) / SEITE), ab(((o.z + p.1) as f64 - e[1]) / SEITE));
            let jetzt = plat::time_us();
            self.alt_nah.insert(z, jetzt);
            self.kaputt.zeiten.insert(z, jetzt);
            self.kaputt.alt.insert(z);
        }
        Ok(())
    }

    /// the ground changed in these places (erde.rs): what lay there and now has a hole under it is gone
    pub fn grund_neu(&mut self, s: &mut Scene, w: &Welt, felder: &[super::super::erde::Feld]) -> gpu::Result<()> {
        if felder.is_empty() || self.platt_zahl == 0 {
            return Ok(());
        }
        let e = w.erde();
        let drin = |x: f64, z: f64| felder.iter().any(|f| x > f[0] as f64 && z > f[1] as f64 && x < f[2] as f64 && z < f[3] as f64);
        let ort = |nr: &(i32, i32)| { let o = &w.l.orte[nr.0 as usize]; let d = &o.bestand.dinge[nr.1 as usize]; ((o.x + d.x) as f64, (o.z + d.z) as f64) };
        let neu: Vec<((i32, i32), (f64, f64))> = self.platt.iter().filter(|n| !self.loch.contains(n)).map(|n| (*n, ort(n))).filter(|n| drin(n.1.0, n.1.1) && e.hub(n.1.0, n.1.1) < LOCH).collect();
        for (nr, (x, z)) in neu {
            self.loch.insert(nr);
            self.stellen(s, w, x, z, false, nr, Zustand::Fort)?;
        }
        // ---- pieces of walls: their squares once more
        let (ecke, jetzt) = (w.ecke(0, 0), plat::time_us());
        let platt = w.platt.lock().clone();
        self.loch_zaun.retain(|q| platt.contains(q));
        for q in platt.iter().filter(|q| !self.loch_zaun.contains(q)).copied().collect::<Vec<_>>() {
            let o = &w.l.orte[q.0 as usize];
            let p = &o.bestand.zaeune[q.1 as usize].punkte;
            let (n, i) = ((q.2 >> 8) as usize, q.2 & 255);
            let (Some(a), Some(b), Some(c)) = (p.get(n), p.get(n + 1), p.first()) else { continue };
            let t = (i as f32 + 0.5) / game2_core::land_boden::stuecke(&o.bestand.zaeune[q.1 as usize], n) as f32;
            let (x, z) = ((o.x + a.0 + (b.0 - a.0) * t) as f64, (o.z + a.1 + (b.1 - a.1) * t) as f64);
            if drin(x, z) && !(-0.12..0.35).contains(&e.hub(x, z)) {
                self.loch_zaun.insert(q);
                let z = (ab(((o.x + c.0) as f64 - ecke[0]) / SEITE), ab(((o.z + c.1) as f64 - ecke[1]) / SEITE));
                self.alt_nah.insert(z, jetzt);
                self.kaputt.zeiten.insert(z, jetzt);
                self.kaputt.alt.insert(z);
            }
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
                weg_damit(r, s, p, &mut self.punkte)?;
            }
        }
        let nah_ab = self.nah_ab[1];
        self.kaputt.fort(r, s, &|z| zelle(z) > nah_ab, &mut self.punkte)?;
        let fort: Vec<(i32, i32)> = self.mitte.keys().copied().filter(|z| km(*z) > self.mitte_ab[1]).collect();
        for z in fort {
            if let Some(m) = self.mitte.remove(&z) {
                for (_, p) in m.zellen {
                    weg_damit(r, s, p, &mut self.punkte)?;
                }
            }
        }
        self.haelt[0] = self.haelt[0].max(plat::time_us() - uhr);
        // ---- what is wanted: storeys and dormers a metre large, then windows and beams (a wall that was run over at once)
        // (which of them with all it has: those near by; one that has it keeps it a while)
        let fein = |z: &(i32, i32), m: Option<&Kilometer>| km(*z) < FEIN[if m.is_some_and(|m| m.fein) { 1 } else { 0 }];
        let mitte_da = |z: &(i32, i32)| self.mitte.get(z).is_some_and(|m| m.fehlt > 0 || m.fein == fein(z, Some(m))) || self.warten.iter().any(|f| !f.0 && km_von(f.1.0) == *z) || self.gerade.as_ref().is_some_and(|g| !g.0 && km_von(g.1) == *z);
        let soll_mitte: Vec<((i32, i32), f32)> = ringe(auge, self.mitte_ab[0] + 1500.0, KACHEL).filter(|z| !w.an(z.0, z.1).leer() && !mitte_da(z)).filter_map(|z| { let o = w.ecke(z.0, z.1); (b.weg_bald(o[0], o[1], KACHEL, 4.0) < self.mitte_ab[0]).then(|| { let m = self.mitte.get(&z); ((z.0, 2 * z.1 + fein(&z, m) as i32), b.fehlt(o[0], o[1], KACHEL, if m.is_some() { 0.7 } else { 2.5 })) }) }).collect();
        let nah_da = |z: &(i32, i32)| (self.nah.contains_key(z) && !self.alt_nah.contains_key(z)) || self.halbe.iter().any(|h| h.0 == *z) || self.warten.iter().any(|f| f.0 && f.1.0 == *z) || self.gerade.as_ref().is_some_and(|g| g.0 && g.1 == *z);
        let soll_nah: Vec<((i32, i32), f32)> = ringe(auge, self.nah_ab[0] + 200.0, SEITE).filter(|z| !w.an(z.0 / TEILE, z.1 / TEILE).leer() && !nah_da(z)).filter_map(|z| { let o = [e[0] + z.0 as f64 * SEITE, e[1] + z.1 as f64 * SEITE]; (b.weg_bald(o[0], o[1], SEITE, 2.0) < self.nah_ab[0]).then(|| (z, if self.alt_nah.contains_key(&z) { 500.0 } else { b.fehlt(o[0], o[1], SEITE, 0.35) })) }).collect();
        // (single squares of it whose buildings changed: those that are there)
        let soll_zelle: Vec<((i32, i32), f32)> = self.kaputt.alt.iter().filter_map(|z| {
            let m = self.mitte.get(&km_von(*z)).filter(|m| m.fehlt == 0)?;
            let o = [e[0] + z.0 as f64 * SEITE, e[1] + z.1 as f64 * SEITE];
            (!self.warten.iter().any(|f| !f.0 && f.1.0 == *z) && !self.gerade.as_ref().is_some_and(|g| !g.0 && g.1 == *z)).then(|| ((z.0, z.1 * 2 + i32::from(m.fein)), b.fehlt(o[0], o[1], SEITE, 6.0)))
        }).collect();
        self.kaputt.wollen(w, sch, &b, self.nah_ab[0], sofort);
        self.alt_nah.retain(|z, _| self.nah.contains_key(z));
        {
            let (w1, l1, w2, l2) = (w.clone(), self.laengste.clone(), w.clone(), self.laengste.clone());
            self.strom_mitte.weiter(sch, soll_mitte, sofort, move |z| {
                let t = plat::time_us();
                let b: Vec<Oben> = gebuendelt(&w1, (z.0, z.1.div_euclid(2)), mitte_bauen(&w1, z.0, z.1.div_euclid(2), z.1.rem_euclid(2) == 1)).into_iter().map(|f| nach_oben(&w1, f)).collect();
                let mut l = l1.lock();
                l[0] = l[0].max(plat::time_us() - t);
                (t, b)
            });
            self.strom_nah.weiter(sch, soll_nah, sofort, move |z| {
                let t = plat::time_us();
                let (mut b, marken) = nah_mit(&w2, z);
                b.2 = stoffe::buendeln(b.2);
                let mut l = l2.lock();
                l[1] = l[1].max(plat::time_us() - t);
                (t, nach_oben(&w2, b), marken)
            });
            let w3 = w.clone();
            self.strom_zelle.weiter(sch, soll_zelle, sofort, move |z| {
                let t = plat::time_us();
                let mut b = zelle_bauen(&w3, (z.0, z.1.div_euclid(2)), z.1.rem_euclid(2) == 1);
                b.2 = stoffe::aufteilen(b.2, GROSS);
                (t, nach_oben(&w3, b))
            });
        }
        for (z, (t, v)) in self.strom_mitte.warten.drain(..) {
            let (z, ist_fein) = ((z.0, z.1.div_euclid(2)), z.1.rem_euclid(2) == 1);
            self.mitte.entry(z).or_insert(Kilometer { fein: ist_fein, fehlt: v.len(), zellen: Vec::new() }).fein = ist_fein;
            // (squares that were hit since it was begun)
            let dazu: Vec<(i32, i32)> = self.kaputt.zeiten.range((z.0 * TEILE, i32::MIN)..((z.0 + 1) * TEILE, i32::MIN)).filter(|q| km_von(*q.0) == z).map(|q| (*q.0, *q.1)).filter(|q| { if q.1 < t { self.kaputt.alt.remove(&q.0); } q.1 >= t }).map(|q| q.0).collect();
            self.kaputt.alt.extend(dazu);
            self.warten.extend(v.into_iter().map(|f| (false, f)));
        }
        for (z, (t, f)) in self.strom_zelle.warten.drain(..) {
            let z = (z.0, z.1.div_euclid(2));
            if self.kaputt.zeiten.get(&z).is_none_or(|a| *a < t) {
                self.kaputt.alt.remove(&z);
            }
            if self.mitte.get(&km_von(z)).is_some_and(|m| m.fehlt == 0 && m.zellen.iter().any(|q| q.0 == z)) {
                self.warten.push((false, f));
            }
        }
        for (z, (t, f, marken)) in self.strom_nah.warten.drain(..) {
            self.marken.insert(z, marken);
            if self.alt_nah.get(&z).is_some_and(|a| *a < t) {
                self.alt_nah.remove(&z);
            }
            self.warten.push((true, f));
        }
        // ---- up with it: the near ones first, no more than a picture bears
        let uhr = plat::time_us();
        self.warten.sort_by_key(|f| !f.0);
        let messen = crate::flag("--messen-punkte");
        {
            let nah = &self.nah;
            self.kaputt.setzen(r, s, w, material, &|z| nah.get(z), zeit, sofort, &mut self.punkte)?;
        }
        // (for the measurements: what of it held a picture up)
        let mut seit = uhr;
        let mut runde = |name: &'static str| { let j = plat::time_us(); crate::stoppuhr::dazu(name, (j - seit) as u32); seit = j; };
        runde("o.haus");
        while zeit.frei() {
            // (a square mesh by mesh: a large one lasts several pictures)
            if self.gerade.is_none() {
                if self.warten.is_empty() {
                    break;
                }
                let (nah, (z, um, hoch, teile, stellen)) = self.warten.remove(0);
                self.gerade = Some((nah, z, Platz { um, hoch, boote: self.modelle.as_ref().map_or_else(Vec::new, |m| m.boote(&stellen)), stellen, ..Platz::default() }, teile));
            }
            let Some((nah, z, mut p, mut teile)) = self.gerade.take() else { break };
            // (gone again while it was made)
            if if nah { zelle(z) > self.nah_ab[1] } else { !self.mitte.contains_key(&km_von(z)) } {
                weg_damit(r, s, p, &mut self.punkte)?;
                continue;
            }
            if let Some((stoff, m)) = teile.pop() {
                let (mesh, zahl) = m.hin(r)?;
                // (the sun's shadows far away are made from above: only roofs count)
                if stoffe::dach(stoff) {
                    r.set_far_caster(mesh, true)?;
                }
                p.teile.push((mesh, stoff, None));
                self.punkte += zahl;
                p.punkte += zahl;
                if messen {
                    crate::out(&alloc::format!("    P {} {} {} {} {}\n", if nah { "nah" } else { "mitte" }, stoff.0, stoff.1, zahl, r.mesh_info(mesh).map_or(0, |i| i.indices)));
                }
                self.hinauf += zahl;
            }
            if !teile.is_empty() {
                self.gerade = Some((nah, z, p, teile));
            } else if nah {
                p.marken = self.marken.remove(&z).unwrap_or_default();
                self.halbe.push((z, p));
            } else if let Some(m) = self.mitte.get_mut(&km_von(z)) {
                if let Some(q) = m.zellen.iter_mut().find(|q| q.0 == z) {
                    let mut alt = core::mem::replace(&mut q.1, p);
                    // (what stands there stays where it is)
                    if alt.stellen.len() == q.1.stellen.len() {
                        (q.1.ids, q.1.drin) = (core::mem::take(&mut alt.ids), alt.drin);
                    }
                    weg_damit(r, s, alt, &mut self.punkte)?;
                } else {
                    m.zellen.push((z, p));
                    m.fehlt = m.fehlt.saturating_sub(1);
                }
            }
        }
        runde("o.quadrat");
        // ---- a near square is shown as soon as its damaged buildings are there, all in one picture
        for (z, mut p) in core::mem::take(&mut self.halbe) {
            if zelle(z) > self.nah_ab[1] {
                weg_damit(r, s, p, &mut self.punkte)?;
            } else if !self.kaputt.bereit(&z) {
                self.halbe.push((z, p));
            } else {
                zeigen(s, material, &mut p, true)?;
                self.kaputt.dazu(r, s, material, &z, &p, &mut self.punkte)?;
                if let Some(alt) = self.nah.insert(z, p) {
                    weg_damit(r, s, alt, &mut self.punkte)?;
                }
            }
        }
        if !sofort {
            self.haelt[1] = self.haelt[1].max(plat::time_us() - uhr);
        }
        runde("o.nah");
        let uhr = plat::time_us();
        self.kaputt.drehen(s)?;
        // ---- a middle square is shown when all of its kilometre are there and no near one stands in its place
        let mut rest = if sofort { usize::MAX } else if zeit.frei() { DINGE_JE_BILD } else { DINGE_JE_BILD / 5 };
        let (kahl, liegt, platt, gekippt, loch) = (&self.kahl, &self.liegt, &self.platt, &self.gekippt, &self.loch);
        let zustand = |t: &Stelle| if t.ist_baum() && kahl.contains_key(&t.nr) { Zustand::Fort } else if t.ist_baum() { liegt.get(&t.nr).map_or(Zustand::Steht, |l| Zustand::Gefallen(l.0, l.1)) } else { ding_zustand(loch, platt, gekippt, &t.nr) };
        for p in self.nah.values_mut() {
            Self::dinge(&self.modelle, &zustand, s, material, p, true, &mut rest)?;
        }
        for m in self.mitte.values_mut() {
            for (z, p) in &mut m.zellen {
                zeigen(s, material, p, m.fehlt == 0 && !self.nah.contains_key(z))?;
                Self::dinge(&self.modelle, &zustand, s, material, p, m.fehlt == 0, &mut rest)?;
            }
        }
        if !sofort {
            self.haelt[2] = self.haelt[2].max(plat::time_us() - uhr);
        }
        runde("o.dinge");
        Ok(())
    }
}

pub fn weg_damit(r: &mut Renderer, s: &mut Scene, p: Platz, punkte: &mut usize) -> gpu::Result<()> {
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

pub fn zeigen(s: &mut Scene, stoffe: &[Vec<MaterialId>], p: &mut Platz, an: bool) -> gpu::Result<()> {
    for (mesh, stoff, da) in &mut p.teile {
        if an && da.is_none() {
            *da = Some(s.add(Instance { mesh: *mesh, material: stoffe[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([p.um[0], p.hoch, p.um[1]]) })?);
        } else if let (false, Some(id)) = (an, *da) {
            s.remove(id)?;
            *da = None;
        }
    }
    Ok(())
}

fn km_von(z: (i32, i32)) -> (i32, i32) {
    (z.0.div_euclid(TEILE), z.1.div_euclid(TEILE))
}
