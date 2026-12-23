// bild_land/grund -- the ground one stands on beyond the terrain's four layers: what colour it has at each place (needles, leaves, moss, a field's
// crop as it looks from afar), what grows there by itself (render3d's GroundPaint), and the plants that do (render3d's plants: grass, tall grass,
// flowers, ferns, bilberries, fallen leaves, heather, reeds)
//
//   W_..       what grows: the numbers in the paint
//   Farbgrund  the paint about the eye: strips worked out on the pool's threads as it moves
//   kraut      the kinds of plants

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use landstrich::baeume::{Alter, Bestaende, Waldboden};
use landstrich::landschaft::Gestein;
use landstrich::noise::{grad, hash2, unit};
use landstrich::typen::{Decke, Frucht};
use landstrich::wasser::Ufer;
use physics::math::sqrt;
use physics::Vec3;
use render3d::{GroundPaint, GroundTexel, Material, MaterialDesc, MaterialId, MeshData, MeshId, PlantKind, PlantLevel, Renderer, Scene, GROUND_LEVELS};
use rt::sync::SpinLock;

use super::baeume::blatt;
use super::{am_platz, felder, haeuser, Welt};
use crate::kraut;

/// (nothing of its own: an airfield, a place's grounds)
const W_KEINES: u8 = 0;
const W_WIESE: u8 = 1;
const W_WEIDE: u8 = 2;
const W_RAIN: u8 = 3;
const W_NADELN: u8 = 4;
const W_LAUB: u8 = 5;
const W_FARN: u8 = 6;
const W_BEEREN: u8 = 7;
const W_WALDGRAS: u8 = 8;
const W_BRUCH: u8 = 9;
const W_HEIDE: u8 = 10;
const W_MOOR: u8 = 11;
const W_ACKER: u8 = 12;
const W_BRACHE: u8 = 13;
const W_ALM: u8 = 14;
const W_FELS: u8 = 15;
const W_SCHILF: u8 = 16;
const W_WOLLGRAS: u8 = 17;

/// texels a side, metres apart, so many at a time a square moves on
const N: i64 = 1024;
const ABSTAND: [f64; GROUND_LEVELS] = [1.0, 4.0];
const SCHRITT: i64 = 16;

type Rechteck = [i64; 4];
type Fertig = Arc<SpinLock<Vec<(Rechteck, Vec<GroundTexel>)>>>;

struct Quadrat {
    gueltig: Option<Rechteck>,
    /// what is being worked out: the square it is to be then
    ziel: Option<Rechteck>,
    arbeit: plat::Job,
    fertig: Fertig,
    teile: usize,
}

pub struct Farbgrund {
    quadrate: Vec<Quadrat>,
    da: bool,
}

impl Default for Farbgrund {
    fn default() -> Farbgrund {
        Farbgrund { quadrate: (0..GROUND_LEVELS).map(|_| Quadrat { gueltig: None, ziel: None, arbeit: plat::Job::new(), fertig: Arc::new(SpinLock::new(Vec::new())), teile: 0 }).collect(), da: false }
    }
}

/// a rectangle without another: what of `neu` is not in `alt`
fn ohne(neu: Rechteck, alt: Option<Rechteck>) -> Vec<Rechteck> {
    let Some(a) = alt.filter(|a| a[0] < neu[2] && a[2] > neu[0] && a[1] < neu[3] && a[3] > neu[1]) else { return vec![neu] };
    let mut v = Vec::new();
    let (z0, z1) = (neu[1].max(a[1]), neu[3].min(a[3]));
    for r in [[neu[0], neu[1], neu[2], z0], [neu[0], z1, neu[2], neu[3]], [neu[0], z0, a[0].max(neu[0]), z1], [a[2].min(neu[2]), z0, neu[2], z1]] {
        if r[0] < r[2] && r[1] < r[3] {
            v.push(r);
        }
    }
    v
}

/// in pieces no larger than 64 x 64
fn zerlegt(v: Vec<Rechteck>) -> Vec<Rechteck> {
    let mut out = Vec::new();
    for r in v {
        let mut z = r[1];
        while z < r[3] {
            let ze = (z + 64).min(r[3]);
            let mut x = r[0];
            while x < r[2] {
                let xe = (x + 64).min(r[2]);
                out.push([x, z, xe, ze]);
                x = xe;
            }
            z = ze;
        }
    }
    out
}

fn rechnen(w: &Welt, je: f64, r: Rechteck) -> Vec<GroundTexel> {
    let k = [(r[0] as f64 * je) as f32 - 2.0, (r[1] as f64 * je) as f32 - 2.0, (r[2] as f64 * je) as f32 + 2.0, (r[3] as f64 * je) as f32 + 2.0];
    let mut b = Bestaende::neu(w.l, k);
    let mut v = Vec::with_capacity(((r[2] - r[0]) * (r[3] - r[1])) as usize);
    for z in r[1]..r[3] {
        for x in r[0]..r[2] {
            v.push(ort(w, &mut b, x as f64 * je, z as f64 * je));
        }
    }
    v
}

impl Farbgrund {
    /// `tief`: the eye is low enough to see the ground itself
    pub fn setzen(&mut self, s: &mut Scene, w: &Arc<Welt>, auge: Vec3, tief: bool, sofort: bool) -> gpu::Result<()> {
        if !tief {
            return Ok(());
        }
        if !self.da {
            self.da = true;
            s.set_ground_paint(Some(&GroundPaint::new(N as u32, ABSTAND)))?;
        }
        for (k, q) in self.quadrate.iter_mut().enumerate() {
            let je = ABSTAND[k];
            // ---- what is ready goes up
            if q.ziel.is_some() && q.arbeit.done() && q.fertig.lock().len() == q.teile {
                for (r, t) in core::mem::take(&mut *q.fertig.lock()) {
                    s.paint_ground(k as u32, [r[0], r[1]], [(r[2] - r[0]) as u32, (r[3] - r[1]) as u32], &t)?;
                }
                q.gueltig = q.ziel.take();
                s.show_ground_paint(k as u32, q.gueltig)?;
            }
            // ---- where it should be
            let mitte = |v: f64| { let i = (v / je) as i64; i - i.rem_euclid(SCHRITT) };
            let (mx, mz) = (mitte(auge.x), mitte(auge.z));
            let soll = [mx - N / 2, mz - N / 2, mx + N / 2, mz + N / 2];
            if q.gueltig == Some(soll) || q.ziel.is_some() && !sofort {
                continue;
            }
            if q.ziel.is_some() {
                while !q.arbeit.done() {
                    plat::sleep_ms(1);
                }
                q.fertig.lock().clear();
                q.ziel = None;
            }
            let teile = zerlegt(ohne(soll, q.gueltig));
            if sofort {
                let fertig = SpinLock::new(Vec::new());
                let _ = plat::parallel_for(teile.len(), &|n, _| {
                    let t = rechnen(w, je, teile[n]);
                    fertig.lock().push((teile[n], t));
                });
                for (r, t) in fertig.lock().drain(..) {
                    s.paint_ground(k as u32, [r[0], r[1]], [(r[2] - r[0]) as u32, (r[3] - r[1]) as u32], &t)?;
                }
                q.gueltig = Some(soll);
                s.show_ground_paint(k as u32, q.gueltig)?;
                continue;
            }
            let (w, f) = (w.clone(), q.fertig.clone());
            (q.teile, q.ziel) = (teile.len(), Some(soll));
            q.arbeit.set(teile.len() as u64, move |n, _| {
                let t = rechnen(&w, je, teile[n]);
                f.lock().push((teile[n], t));
            });
            if !q.arbeit.start() {
                q.ziel = None;
            }
        }
        Ok(())
    }
}

/// a colour (sRGB 0 .. 1) as the paint keeps it: the root of the linear one
fn wurzelfarbe(c: [f64; 3]) -> [u8; 3] {
    c.map(|v| {
        let v = v.clamp(0.0, 1.0);
        let l = if v <= 0.04045 { v / 12.92 } else { landstrich::math::powf(((v + 0.055) / 1.055) as f32, 2.4) as f64 };
        (sqrt(l) * 255.0 + 0.5) as u8
    })
}

/// what a place is: its colour, what grows on it
fn ort(w: &Welt, b: &mut Bestaende, x: f64, z: f64) -> GroundTexel {
    let l = w.l;
    let (fx, fz) = (x as f32, z as f32);
    let nichts = GroundTexel { grow: 255, near: 255, ..GroundTexel::default() };
    let kahl = GroundTexel { kind: W_ACKER, ..nichts };
    if am_platz(x, z) {
        return nichts;
    }
    let weg = (w.plan.nah(x, z)).min(l.netz.nah(fx, fz, 0.0) as f64);
    if weg < 0.35 {
        return GroundTexel { grow: 0, ..kahl };
    }
    if haeuser::bewuchs(w, x, z).is_some() {
        return nichts;
    }
    let h = hash2((x * 2.0) as i32, (z * 2.0) as i32, 0x6A1);
    let korn = 0.06 * (unit(h, 0) as f64 - 0.5);
    let r = |je: f32, s: u32| 0.5 + 0.7 * grad(fx / je, fz / je, l.salz ^ s) as f64;
    let malen = |c: [f64; 3], kind: u8, grow: f64, near: f64, fleck: f64| {
        let f = 1.0 + korn + fleck * (0.55 * (r(7.0, 0x6A2) - 0.5) + 0.65 * (r(31.0, 0x6A3) - 0.5) + 0.6 * (r(130.0, 0x6A4) - 0.5));
        GroundTexel { color: wurzelfarbe(c.map(|v| v * f)), share: 255, kind, grow: (grow.clamp(0.0, 1.0) * 255.0) as u8, near: (near.clamp(0.0, 1.0) * 255.0) as u8 }
    };
    // ---- beside water: reeds, gravel
    if let Some((art, d, _)) = l.wasser.ufer(fx, fz) {
        if d < 0.3 {
            return if d > -2.6 && art == Ufer::Schilf { malen([0.30, 0.31, 0.20], W_SCHILF, 1.0, 1.0, 0.2) } else { malen([0.36, 0.34, 0.28], W_ACKER, 0.0, 1.0, 0.3) };
        }
        if d < 3.5 {
            return match art {
                Ufer::Schilf => malen([0.34, 0.38, 0.22], W_SCHILF, (1.0 - d as f64 / 4.0) * 1.2, 1.0, 0.3),
                Ufer::Kies | Ufer::Fels => malen([0.56, 0.54, 0.49], W_FELS, 0.4, 1.0, 0.35),
                Ufer::Sand => malen([0.66, 0.59, 0.45], W_FELS, 0.3, 1.0, 0.15),
                _ => malen([0.36, 0.43, 0.22], W_RAIN, 1.0, 1.0, 0.3),
            };
        }
    }
    let pfad = l.fluren.pfad(fx, fz);
    if pfad < 0.0 {
        // (two ruts, grass between them)
        return if pfad > -0.5 || pfad < -1.35 { malen([0.42, 0.45, 0.26], W_WEIDE, 0.7, 1.0, 0.3) } else { malen([0.50, 0.43, 0.32], W_ACKER, 0.0, 1.0, 0.25) };
    }
    let d = l.fluren.decke(fx, fz);
    if d.wald() {
        let (b, schneise, offen) = b.an(l, fx, fz, d);
        if schneise || offen && b.alter > Alter::Dickung || weg < 1.6 {
            return malen([0.365, 0.405, 0.245], if schneise { W_WALDGRAS } else { W_WIESE }, 0.9, 1.0, 0.35);
        }
        let dicht = match b.alter { Alter::Altholz => 1.0, Alter::Baumholz => 0.8, Alter::Stangen => 0.35, Alter::Dickung => 0.15, Alter::Kultur => 1.0 };
        let moos = ((r(9.0, 0x6B1) - 0.52) * 4.0).clamp(0.0, 1.0);
        let misch = |a: [f64; 3], b: [f64; 3], t: f64| core::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
        let gruen = [0.262, 0.305, 0.150];
        return match b.boden {
            Waldboden::Nadeln => malen(misch([0.330, 0.258, 0.190], gruen, 0.30 * moos), W_NADELN, dicht, 1.0, 0.35),
            Waldboden::Laub => malen(misch([0.400, 0.300, 0.205], gruen, 0.18 * moos), W_LAUB, dicht, 1.0, 0.30),
            Waldboden::Farn => malen(misch([0.315, 0.252, 0.180], gruen, 0.10 + 0.75 * moos), W_FARN, dicht, 1.0, 0.35),
            Waldboden::Beeren => malen(misch([0.305, 0.243, 0.175], gruen, 0.10 + 0.75 * moos), W_BEEREN, dicht, 1.0, 0.35),
            Waldboden::Gras => malen(misch([0.38, 0.33, 0.24], [0.355, 0.40, 0.235], 0.40 + 0.60 * moos), W_WALDGRAS, dicht, 1.0, 0.35),
            Waldboden::Bruch => {
                let pfuetze = r(5.5, 0x6B2) < 0.20;
                if pfuetze { malen([0.13, 0.12, 0.09], W_BRUCH, 0.0, 1.0, 0.2) } else { malen(misch([0.25, 0.215, 0.16], [0.28, 0.335, 0.18], 0.25 + 0.6 * moos), W_BRUCH, 1.0, 1.0, 0.35) }
            }
        };
    }
    if weg < 1.8 {
        return malen([0.41, 0.46, 0.26], W_RAIN, 1.0, 1.0, 0.25);
    }
    let hoehe = l.feld.spline(fx, fz);
    match d {
        Decke::Kahlschlag => return malen(if r(3.0, 0x6B3) > 0.6 { [0.42, 0.36, 0.25] } else { [0.39, 0.42, 0.22] }, W_BRACHE, 0.8, 1.0, 0.4),
        Decke::Fels => {
            let g = l.landschaft.boden(fx, fz).gestein;
            let c = match g { Gestein::Kalk => [0.60, 0.59, 0.55], Gestein::Sandstein => [0.56, 0.43, 0.34], Gestein::Schiefer => [0.38, 0.39, 0.40], Gestein::Basalt => [0.32, 0.31, 0.30], _ => [0.50, 0.49, 0.46] };
            let gras = r(8.0, 0x6B4) > 0.66;
            return if gras { malen([0.38, 0.42, 0.24], W_ALM, 0.8, 1.0, 0.3) } else { malen(c, W_FELS, 0.5, 1.0, 0.35) };
        }
        Decke::Ort | Decke::Wasser => return nichts,
        _ => {}
    }
    let Some(f) = l.fluren.feld(fx, fz) else {
        return malen([0.40, 0.46, 0.25], if hoehe > 1150.0 { W_ALM } else { W_RAIN }, 1.0, 1.0, 0.25);
    };
    // (a crop ends some metres before water: grass there)
    if felder::halme::bau(f.frucht).is_some() && l.wasser.nass(fx, fz, 3.4) {
        return malen([0.40, 0.46, 0.25], W_RAIN, 1.0, 1.0, 0.25);
    }
    let c = felder::mittel(f.frucht as usize);
    match f.frucht {
        Frucht::Wiese | Frucht::Klee | Frucht::Obstwiese => malen(c, if hoehe > 1150.0 { W_ALM } else { W_WIESE }, 1.0, 1.0, 0.22),
        Frucht::Weide => malen(c, if hoehe > 1150.0 { W_ALM } else { W_WEIDE }, 1.0, 1.0, 0.28),
        Frucht::Heu => malen(c, W_WEIDE, 0.7, 1.0, 0.15),
        Frucht::Brache => malen(c, W_BRACHE, 1.0, 1.0, 0.35),
        Frucht::Heide => {
            let sand = r(23.0, 0x6B5) > 0.80;
            if sand { malen([0.64, 0.57, 0.44], W_FELS, 0.15, 1.0, 0.12) } else { malen([0.37, 0.31, 0.25], W_HEIDE, 1.0, 1.0, 0.3) }
        }
        Frucht::Moor => {
            let q = r(17.0, 0x6B6);
            // (hollows full of brown water, moss at their edges, pale grass with cotton grass, heather where it is drier)
            if q < 0.20 {
                malen([0.075, 0.075, 0.070], W_ACKER, 0.0, 1.0, 0.05)
            } else if q < 0.27 {
                malen([0.36, 0.40, 0.16], W_ACKER, 0.0, 1.0, 0.25)
            } else if q < 0.66 {
                malen([0.42, 0.40, 0.24], W_WOLLGRAS, 1.0, 1.0, 0.3)
            } else {
                malen([0.33, 0.29, 0.20], W_MOOR, 1.0, 1.0, 0.3)
            }
        }
        Frucht::Stoppel => malen(c, W_ACKER, 0.12, 1.0, 0.12),
        Frucht::Acker => malen(c, W_ACKER, 0.05, 1.0, 0.14),
        // (what stands close hides its ground, what stands in rows lets one see the earth)
        Frucht::Weizen | Frucht::Gerste | Frucht::Roggen | Frucht::Hafer | Frucht::Raps => malen(c, W_ACKER, 0.05, 0.75, 0.12),
        _ => malen(c, W_ACKER, 0.10, 0.0, 0.14),
    }
}

// ---- what grows by itself

/// fallen leaves: `zahl` of them within `weit` of the middle, each so long, bent along its rib, a little off the ground
fn streu(r: &mut Renderer, zahl: usize, weit: f32, lang: f32, salz: u32) -> gpu::Result<MeshId> {
    use landstrich::math::{cos, sin};
    let mut m = crate::bild_weite::Netz::default();
    for i in 0..zahl as u32 {
        let w = |k: u32| haeuser::form::wuerfel(salz * 977 + i, 830 + k);
        let (d, q, dreh, lb) = (weit * landstrich::math::sqrt(w(0)), core::f32::consts::TAU * w(1), core::f32::consts::TAU * w(2), lang * (0.75 + 0.5 * w(3)));
        let (x, z, y) = (d * cos(q), d * sin(q), 0.006 + 0.028 * w(4));
        let (c, s, auf) = (cos(dreh), sin(dreh), 0.6 * (w(5) - 0.4));
        let (bx, bz) = (-s * 0.52 * lb, c * 0.52 * lb);
        let k = m.0.len() as u32;
        // (its two ends, its two sides, which stand up a little)
        m.0.extend([[x - c * lb, y, z - s * lb], [x + c * lb, y + auf * lb, z + s * lb], [x + bx, y + 0.30 * lb, z + bz], [x - bx, y + 0.22 * lb, z - bz]]);
        m.1.extend([[0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.35 * s, 0.9, -0.35 * c], [-0.35 * s, 0.9, 0.35 * c]]);
        m.2.extend([[0.5, 0.5]; 4]);
        m.3.extend([k, k + 2, k + 1, k, k + 1, k + 3]);
    }
    super::netz_hin(r, &m)
}

/// cards with a field of the twigs' picture on them, each from its foot outwards: (its turn, how far it leans, length, breadth)
fn faecher(r: &mut Renderer, feld: u8, zahl: usize, laenge: f32, breite: f32, neigt: [f32; 2], stuecke: usize, salz: u32) -> gpu::Result<MeshId> {
    use landstrich::math::{cos, sin};
    let w = |k: usize, q: u32| haeuser::form::wuerfel(salz * 97 + k as u32, 60 + q);
    let (mut p, mut n, mut uv, mut ix): (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) = Default::default();
    for k in 0..zahl {
        let a = (k as f32 + 0.6 * w(k, 0)) / zahl as f32 * core::f32::consts::TAU;
        let l = laenge * (0.75 + 0.45 * w(k, 1));
        let auf = neigt[0] + (neigt[1] - neigt[0]) * w(k, 2);
        let o = p.len() as u32;
        for s in 0..=stuecke {
            let t = s as f32 / stuecke as f32;
            // (it arches: steep at its foot, level or hanging at its end)
            let (weg, y) = (l * (0.35 * t + 0.65 * t * t) * cos(auf), l * (sin(auf) + 0.35) * (t - 0.62 * t * t));
            let (c, si) = (cos(a), sin(a));
            for q in [-0.5f32, 0.5] {
                let b = q * breite * l / laenge;
                p.push([c * weg - si * b, y - 0.10 * b.abs() * t, si * weg + c * b]);
                n.push([0.35 * c, 0.9, 0.35 * si]);
                uv.push([(feld % 4) as f32 * 0.25 + 0.25 * (0.02 + 0.96 * (q + 0.5)), (feld / 4) as f32 * 0.25 + 0.25 * (0.98 - 0.96 * t)]);
            }
        }
        for s in 0..stuecke as u32 {
            let i = o + 2 * s;
            ix.extend([i, i + 1, i + 3, i, i + 3, i + 2]);
        }
    }
    r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &uv, indices: &ix })
}

/// the kinds of plants of the region; `platz`: the airfields' (heather comes from them), `blaetter`: a material with the twigs' picture
pub fn kraut_arten(r: &mut Renderer, platz: &[PlantKind], blaetter: MaterialId) -> gpu::Result<Vec<PlantKind>> {
    let stoff = |r: &mut Renderer, c: [f32; 3]| -> gpu::Result<MaterialId> {
        let mut d = MaterialDesc::new(Material { roughness: 0.95, ..Material::color(c[0], c[1], c[2]) });
        d.double_sided = true;
        r.add_material_desc(&d)
    };
    let auf = |v: &[u8]| v.iter().fold(0u32, |s, k| s | 1 << k);
    let (weiss, stiele) = (stoff(r, [1.0; 3])?, stoff(r, [0.12, 0.17, 0.05])?);
    let mut out = Vec::new();
    // ---- grass: short and close; on pastures, verges, in the light of a wood
    let (nah, mitte, weit) = (kraut::halme(r, 16, 0.17, 0.26, 0.010, 3, 301)?, kraut::halme(r, 8, 0.18, 0.26, 0.020, 2, 302)?, kraut::halme(r, 5, 0.20, 0.27, 0.040, 1, 303)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 8.0), PlantLevel::new(&[(mitte, weiss)], 26.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 0.27);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.26, 0.97, 13.0, 120.0, 2.7);
    // (in a place, where it is mown or paved, the ground's shares stay below that: haeuser::bewuchs)
    (a.layers, a.from, a.to, a.steepest) = ([0.3, 1.0, 0.2, 0.3], 0.13, 0.36, 1.3);
    (a.size, a.sway, a.foot, a.soft) = ([0.55, 1.25], 0.12, 0.55, 0.65);
    (a.tints, a.through, a.ground, a.seed) = ([[0.125, 0.190, 0.052], [0.215, 0.258, 0.095]], 0.5, 0.92, 401);
    a.on = auf(&[W_KEINES, W_WEIDE, W_RAIN, W_WIESE, W_BRACHE, W_ALM, W_WALDGRAS]);
    out.push(a);
    // ---- tall grass with its ears: meadows before they are mown, clearings
    let (nah, mitte, weit) = (kraut::halme(r, 13, 0.20, 0.62, 0.012, 4, 311)?, kraut::halme(r, 7, 0.22, 0.62, 0.026, 2, 312)?, kraut::halme(r, 5, 0.26, 0.60, 0.050, 1, 313)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 9.0), PlantLevel::new(&[(mitte, weiss)], 32.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 0.62);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.36, 0.96, 20.0, 190.0, 2.6);
    (a.layers, a.from, a.to, a.steepest) = ([0.5, 1.0, 0.5, 0.5], 0.04, 0.30, 1.3);
    (a.size, a.sway, a.foot, a.soft) = ([0.50, 1.15], 0.28, 0.55, 0.6);
    (a.tints, a.through, a.ground, a.shadow, a.seed) = ([[0.150, 0.215, 0.066], [0.330, 0.315, 0.145]], 0.5, 0.92, Some(2), 411);
    (a.patch, a.patches) = (15.0, 0.92);
    // (and the pale moor grass, the sedges of a carr, the grass of light woods)
    a.on = auf(&[W_WIESE, W_RAIN, W_BRACHE, W_WALDGRAS, W_BRUCH, W_FELS, W_WOLLGRAS]);
    out.push(a);
    // ---- flowers: daisies, buttercups, yarrow
    let (kopf, stiel) = kraut::blueten(r, 6, 0.16, 0.44, 0.045, 6, 321)?;
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(kopf, weiss), (stiel, stiele)], 0.0)], 0.44);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.75, 0.75, 20.0, 80.0, 1.9);
    (a.layers, a.from, a.to) = ([0.5, 1.0, 0.5, 0.5], 0.04, 0.3);
    (a.size, a.sway, a.foot, a.soft, a.patch, a.patches, a.seed) = ([0.6, 1.2], 0.20, 0.3, 0.7, 9.0, 0.62, 421);
    (a.tints, a.through, a.ground) = ([[0.78, 0.76, 0.66], [0.80, 0.52, 0.05]], 0.4, 0.75);
    a.on = auf(&[W_WIESE, W_ALM, W_BRACHE, W_RAIN, W_WOLLGRAS]);
    out.push(a);
    // ---- ferns: a funnel of fronds
    let (nah, weit) = (faecher(r, blatt::F_FARN, 9, 0.85, 0.34, [0.55, 1.05], 4, 331)?, faecher(r, blatt::F_FARN, 5, 0.90, 0.46, [0.5, 0.95], 2, 332)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, blaetter)], 16.0), PlantLevel::new(&[(weit, blaetter)], 0.0)], 0.6);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.95, 0.85, 26.0, 130.0, 1.8);
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.4);
    (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.55, 1.15], 0.05, 0.30, 0.75, 0.6);
    (a.tints, a.through, a.ground, a.shadow, a.seed) = ([[0.80, 0.86, 0.76], [1.12, 1.10, 0.90]], 0.45, 0.8, Some(1), 431);
    (a.patch, a.patches) = (13.0, 0.80);
    a.on = auf(&[W_FARN]);
    out.push(a);
    // ---- bilberries and what else stays low and dark under trees
    let (nah, weit) = (faecher(r, blatt::F_BUSCH, 9, 0.36, 0.34, [0.75, 1.35], 2, 341)?, faecher(r, blatt::F_BUSCH, 4, 0.40, 0.48, [0.7, 1.2], 1, 342)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, blaetter)], 14.0), PlantLevel::new(&[(weit, blaetter)], 0.0)], 0.32);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.42, 0.95, 19.0, 110.0, 2.2);
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.4);
    (a.size, a.sway, a.foot, a.soft) = ([0.55, 1.15], 0.03, 0.35, 0.75);
    (a.tints, a.through, a.ground, a.seed) = ([[0.66, 0.74, 0.62], [0.95, 0.95, 0.80]], 0.3, 0.85, 441);
    (a.patch, a.patches) = (9.0, 0.85);
    a.on = auf(&[W_BEEREN, W_MOOR]);
    out.push(a);
    // ---- last year's leaves under beeches and oaks, right before the eye
    let (nah, weit) = (streu(r, 26, 0.36, 0.040, 351)?, streu(r, 9, 0.36, 0.062, 352)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 9.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 0.06);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.42, 1.0, 13.0, 48.0, 1.7);
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.4);
    (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.7, 1.3], 0.0, 0.0, 0.5, 0.0);
    (a.tints, a.through, a.ground, a.seed) = ([[0.105, 0.058, 0.028], [0.300, 0.180, 0.085]], 0.15, 0.9, 451);
    a.on = auf(&[W_LAUB]);
    out.push(a);
    // ---- heather: the training area's own cushions
    if let Some(h) = platz.first() {
        let mut a = h.clone();
        a.on = auf(&[W_HEIDE, W_MOOR]);
        (a.layers, a.from, a.to, a.density, a.seed) = ([1.0; 4], 0.0, 0.1, 0.92, 461);
        (a.patch, a.patches) = (30.0, 0.85);
        out.push(a);
    }
    // ---- reeds along still water
    let (nah, weit) = (kraut::schilf(r, 9, 0.30, 2.1, true, 3)?, kraut::schilf(r, 5, 0.32, 2.1, false, 4)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 24.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 2.2);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.42, 0.95, 60.0, 420.0, 2.4);
    (a.layers, a.from, a.to, a.steepest, a.near) = ([1.0; 4], -1.0, 0.0, 0.9, 1.3);
    (a.size, a.sway, a.foot, a.soft, a.upright, a.lies) = ([0.62, 1.1], 0.55, 0.55, 0.25, 1.0, 0.9);
    (a.patch, a.patches, a.through, a.ground, a.shadow, a.seed) = (26.0, 0.80, 0.45, 0.35, Some(1), 471);
    a.tints = [[0.100, 0.150, 0.045], [0.235, 0.225, 0.095]];
    a.on = auf(&[W_SCHILF]);
    out.push(a);
    Ok(out)
}
