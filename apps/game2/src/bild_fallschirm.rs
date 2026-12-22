// bild_fallschirm -- (Munster) what a dropped load hangs on and stands on (game2_core's fallschirm.rs says where each one is): the main canopies
// with their lines, the small one that pulls it out, the slings, the drop platform with its cushions; canopies that sink down and lie there
//
//   Fallschirme   the meshes they share, the instances of every load on its way or tied down in a plane that flies
//   Eins          one load's: its canopies (dome, lines, the cloth as it lies), its small canopy, its slings, its platform
//
// Everything is made here, nothing is baked: a dome of gores and panels one metre high over a rim of one metre, scaled as it fills (narrow and
// long first: the cloth is always as long); the platform out of beams, at the load's own size.  A canopy that comes down sinks together, and the
// cloth as it lies comes up through it.  In the end all of it sinks into the ground.

use alloc::vec;
use alloc::vec::Vec;

use game2_core::fallschirm::{oeffnung, schirm_r, schirme, Abwurf, Phase, Wer, LIEGT, POLSTER, VERGEHT};
use game2_core::munster::{stufe, Gelaende};
use physics::math::{atan2, clamp, sin, sincos, sqrt};
use physics::{Iso, Quat, Vec3};
use render3d::effects::{Dose, Effect};
use render3d::{Instance, InstanceId, Material, MaterialDesc, MaterialId, MeshData, MeshId, Renderer, Scene, Transform};

use crate::bild_panzer::Gefechtsbild;
use crate::bild_rauch::{boden_staub, Rauch};
use crate::fuhrpark::transform;

type Netz = Vec<(MeshId, MaterialId)>;
type Stueck = Vec<InstanceId>;

const UNTEN: Transform = Transform { pos: [0.0, -900.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };
const TAU: f64 = core::f64::consts::TAU;
/// a canopy's gores, the panels of each from the rim to the hole
const BAHNEN: usize = 28;
const FELDER: usize = 8;
/// the small canopy's line (m), its radius; when the main ones begin to come out (s after the load is free)
const LEINE: f64 = 21.0;
const KLEIN_R: f64 = 2.1;
const HERAUS: f64 = 0.65;
/// the folds of the cloth on the ground (m)
const HOCH: f64 = 0.62;
/// how long a canopy takes to come down (s)
const SINKT: f64 = 5.0;

/// a mesh being made
#[derive(Default)]
struct Bau {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    ix: Vec<u32>,
}

impl Bau {
    fn punkt(&mut self, p: Vec3, n: Vec3) -> u32 {
        self.p.push([p.x as f32, p.y as f32, p.z as f32]);
        self.n.push([n.x as f32, n.y as f32, n.z as f32]);
        self.p.len() as u32 - 1
    }

    fn viereck(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.ix.extend([a, b, c, a, c, d]);
    }

    fn fertig(&self, r: &mut Renderer) -> gpu::Result<MeshId> {
        r.add_mesh(&MeshData { positions: &self.p, normals: &self.n, uvs: &vec![[0.0; 2]; self.p.len()], indices: &self.ix })
    }
}

/// which of the four cloths a panel is of: every fourth gore olive, the others sand, some washed out, here and there a new one
fn ton(bahn: usize, feld: usize) -> usize {
    let h = (bahn * 7919 + feld * 104_729 + bahn * feld * 31) % 97;
    match (bahn % 4, h) {
        (_, 0..3) => 3,
        (0, _) => 1,
        (_, 3..30) => 2,
        _ => 0,
    }
}

pub struct Fallschirme {
    kuppel: Netz,
    leinen: Netz,
    tuch: Netz,
    klein: Netz,
    /// one metre each: a line along y, a beam, a cushion that hangs down from its upper face
    gurt: Netz,
    balken: Netz,
    holz: Netz,
    sack: Netz,
    eins: Vec<(Wer, u32, Eins)>,
}

struct Eins {
    haupt: Vec<[Stueck; 3]>,
    klein: [Stueck; 2],
    gurte: Vec<Stueck>,
    platte: Vec<Stueck>,
    zurr: Vec<Stueck>,
    saecke: Vec<Stueck>,
    liegt: bool,
}

/// the dome: four cloths and the seams
fn kuppel(r: &mut Renderer, stoffe: &[MaterialId; 4], naht: MaterialId) -> gpu::Result<Netz> {
    const FEIN: usize = 4;
    let mut tuch: [Bau; 4] = Default::default();
    let mut n = Bau::default();
    // (from the rim, drawn in a little, up to the hole; between two lines the cloth bulges, its hem hangs in a bow)
    let auf = |feld: f64| (-0.20 + 1.66 * feld / FELDER as f64, feld);
    let ort = |bahn: f64, feld: f64, mehr: f64| {
        let (w, _) = auf(feld);
        let (s, c) = sincos(w);
        let q = bahn - (bahn as i64) as f64;
        let bauch = sin(core::f64::consts::PI * q);
        let unten = 1.0 - feld / FELDER as f64;
        let rad = c * (1.0 + 0.050 * bauch * (0.35 + 0.65 * unten)) + mehr;
        let hoch = s + 0.055 * bauch * if feld < 0.01 { 1.0 } else { 0.0 } + mehr * s;
        let (sa, ca) = sincos(bahn * TAU / BAHNEN as f64);
        // (across a gore the cloth turns away to both sides)
        let kipp = 0.42 * (q - 0.5) * (0.4 + 0.6 * unten);
        let (sk, ck) = sincos(bahn * TAU / BAHNEN as f64 + kipp);
        (Vec3::new(rad * ca, hoch, rad * sa), Vec3::new(c * ck, s, c * sk).normalize_or_zero())
    };
    for bahn in 0..BAHNEN {
        for feld in 0..FELDER {
            let b = &mut tuch[ton(bahn, feld)];
            let mut reihen = [[0u32; FEIN + 1]; 3];
            for (k, reihe) in reihen.iter_mut().enumerate() {
                for (j, x) in reihe.iter_mut().enumerate() {
                    // (just inside the gore: at its edge the bulge is that of this one, not the next one's)
                    let (p, q) = ort(bahn as f64 + (j as f64 / FEIN as f64).min(0.9999), feld as f64 + 0.5 * k as f64, 0.0);
                    *x = b.punkt(p, q);
                }
            }
            for k in 0..2 {
                for j in 0..FEIN {
                    b.viereck(reihen[k][j], reihen[k + 1][j], reihen[k + 1][j + 1], reihen[k][j + 1]);
                }
            }
        }
        // ---- the seams: along the gore's edge, across at every panel, outside and inside
        for seite in [0.004, -0.004] {
            let mut vor: Option<(u32, u32)> = None;
            for k in 0..=2 * FELDER {
                let f = 0.5 * k as f64;
                let breit = 0.050 / (1.0 + 0.25 * f);
                let a = ort(bahn as f64, f, seite);
                let quer = Vec3::Y.cross(a.0).normalize_or_zero() * (0.13 * breit);
                let e = (n.punkt(a.0 - quer, a.1), n.punkt(a.0 + quer, a.1));
                if let Some(v) = vor {
                    n.viereck(v.0, e.0, e.1, v.1);
                }
                vor = Some(e);
            }
            for feld in [0usize, 1, 3, 5, 7, FELDER] {
                let hoch = if feld == 0 { 0.10 } else { 0.022 };
                for j in 0..FEIN {
                    let q = [(j, 0.0), (j, hoch), (j + 1, hoch), (j + 1, 0.0)].map(|(j, h)| {
                        let f = if feld == FELDER { feld as f64 - h } else { feld as f64 + h };
                        let o = ort(bahn as f64 + (j as f64 / FEIN as f64).min(0.9999), f, seite);
                        n.punkt(o.0, o.1)
                    });
                    n.viereck(q[0], q[1], q[2], q[3]);
                }
            }
        }
    }
    let mut v = Netz::new();
    for (b, m) in tuch.iter().zip(stoffe).filter(|(b, _)| !b.ix.is_empty()) {
        v.push((b.fertig(r)?, *m));
    }
    v.push((n.fertig(r)?, naht));
    Ok(v)
}

/// the lines: from one point to a rim of one metre, one metre up
fn leinen(r: &mut Renderer, stoff: MaterialId) -> gpu::Result<Netz> {
    let mut b = Bau::default();
    for g in 0..BAHNEN {
        let (s, c) = sincos(g as f64 * TAU / BAHNEN as f64);
        let (aus, um) = (Vec3::new(c, 0.0, s), Vec3::new(-s, 0.0, c));
        let rand = aus * 0.982 + Vec3::new(0.0, 1.0, 0.0);
        for (d, n) in [(um, aus), (aus, um)] {
            let d = d * 0.0016;
            let q = [b.punkt(-d, n), b.punkt(rand - d, n), b.punkt(rand + d, n), b.punkt(d, n)];
            b.viereck(q[0], q[1], q[2], q[3]);
        }
    }
    Ok(vec![(b.fertig(r)?, stoff)])
}

/// how the cloth lies: a ragged round of one metre, in folds one metre high
fn falten(w: f64, u: f64) -> Vec3 {
    let rand = 0.86 + 0.10 * sin(3.0 * w + 0.7) + 0.07 * sin(5.0 * w + 2.0) + 0.04 * sin(11.0 * w);
    let (s, c) = sincos(w + 0.10 * sin(7.0 * u + 2.0 * w));
    // (creases: sharp above, round below; over them a few wide bulges where air is still under it)
    let grat = |x: f64| { let q = sin(x).abs(); (1.0 - q) * (1.0 - q) };
    let innen = (u * 2.5).min(1.0);
    let falte = 0.24 * grat(9.5 * w + 4.0 * u + 1.3 * sin(3.0 * u)) * innen + 0.20 * grat(8.0 * u + 2.2 * sin(3.0 * w)) + 0.13 * grat(16.0 * w - 7.0 * u + sin(5.0 * w)) * innen * u;
    let beule = 0.22 * sin(4.0 * u + 2.0 * sin(w)) + 0.16 * sin(3.0 * w + 5.0 * u);
    let h = (0.66 + falte + beule) * (1.0 - stufe(0.86, 1.0, u));
    Vec3::new(c * u * rand, h - 0.25 * stufe(0.88, 1.0, u), s * u * rand)
}

fn tuch(r: &mut Renderer, stoffe: &[MaterialId; 4]) -> gpu::Result<Netz> {
    const TEIL: usize = 5;
    let mut teile: [Bau; 4] = Default::default();
    for bahn in 0..BAHNEN {
        for feld in 0..FELDER {
            let b = &mut teile[ton(bahn, FELDER - 1 - feld)];
            let mut ecken = [[0u32; TEIL + 1]; 5];
            for (k, reihe) in ecken.iter_mut().enumerate() {
                for (j, x) in reihe.iter_mut().enumerate() {
                    let w = (bahn as f64 + j as f64 / TEIL as f64) * TAU / BAHNEN as f64;
                    let u = (feld as f64 + 0.25 * k as f64) / FELDER as f64;
                    let p = falten(w, u);
                    let e = 0.006;
                    let (dw, du) = (falten(w + e, u.max(0.02)) - falten(w - e, u.max(0.02)), falten(w, (u + e).max(0.03)) - falten(w, (u - e).max(0.02)));
                    // (the height is a third of a metre or so: the normal of the cloth as it is scaled then)
                    let m = |v: Vec3| Vec3::new(9.0 * v.x, HOCH * v.y, 9.0 * v.z);
                    let n = m(dw).cross(m(du)).normalize_or_zero();
                    let n = if n.y < 0.0 { -n } else { n };
                    // (the renderer turns it back by the scale)
                    let n = Vec3::new(n.x * 9.0, n.y * HOCH, n.z * 9.0).normalize_or_zero();
                    *x = b.punkt(p, n);
                }
            }
            for k in 0..4 {
                for j in 0..TEIL {
                    b.viereck(ecken[k][j], ecken[k][j + 1], ecken[k + 1][j + 1], ecken[k + 1][j]);
                }
            }
        }
    }
    let mut v = Netz::new();
    for (b, m) in teile.iter().zip(stoffe).filter(|(b, _)| !b.ix.is_empty()) {
        v.push((b.fertig(r)?, *m));
    }
    Ok(v)
}

/// a beam of one metre about its middle (y: 0 .. 1 with `steht`)
fn quader(r: &mut Renderer, steht: bool) -> gpu::Result<MeshId> {
    let mut b = Bau::default();
    let um = Vec3::new(0.0, if steht { 0.5 } else { 0.0 }, 0.0);
    for (n, u) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::X), (Vec3::new(0.0, 0.0, 1.0), Vec3::X)] {
        for n in [n, -n] {
            let v = n.cross(u);
            let q = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(a, c)| b.punkt(um + n * 0.5 + u * a + v * c, n));
            b.viereck(q[0], q[1], q[2], q[3]);
        }
    }
    b.fertig(r)
}

/// a cushion: one metre across and along, its upper face at 0, its lower one at -1, its sides round and drawn in by two straps
fn kissen(r: &mut Renderer) -> gpu::Result<MeshId> {
    const N: usize = 20;
    const M: usize = 10;
    let mut b = Bau::default();
    let ort = |i: f64, k: f64| {
        let (s, c) = sincos(i * TAU / N as f64);
        let (sk, ck) = sincos((k / M as f64 - 0.5) * core::f64::consts::PI);
        // (nearly a box: the roots make its corners)
        let eck = |v: f64| if v < 0.0 { -sqrt(-v) } else { sqrt(v) };
        let rad = eck(ck.max(0.0));
        Vec3::new(0.5 * rad * eck(c), 0.5 * eck(sk) - 0.5, 0.5 * rad * eck(s))
    };
    for k in 0..=M {
        for i in 0..=N {
            let (i, k) = (i as f64, k as f64);
            let n = (ort(i, k + 0.05) - ort(i, k - 0.05)).cross(ort(i + 0.05, k) - ort(i - 0.05, k)).normalize_or_zero();
            let p = ort(i, k);
            let aus = Vec3::new(p.x, p.y + 0.5, p.z);
            b.punkt(p, if n.dot(aus) < 0.0 { -n } else if n == Vec3::ZERO { aus.normalize_or_zero() } else { n });
        }
    }
    for k in 0..M as u32 {
        for i in 0..N as u32 {
            let a = k * (N as u32 + 1) + i;
            b.viereck(a, a + N as u32 + 1, a + N as u32 + 2, a + 1);
        }
    }
    b.fertig(r)
}

fn hin(s: &mut Scene, n: &[(MeshId, MaterialId)]) -> gpu::Result<Stueck> {
    n.iter().map(|&(mesh, material)| s.add(Instance { mesh, material, transform: UNTEN })).collect()
}

fn leg(s: &mut Scene, t: &Stueck, x: &Transform) -> gpu::Result<()> {
    for &id in t {
        s.set_transform(id, x)?;
    }
    Ok(())
}

/// a frame at `o` whose y points along `y`, its x as near to `x` as that allows
fn rahmen(o: Vec3, y: Vec3, x: Vec3) -> Iso {
    let y = y.normalize_or_zero();
    let q = Quat::from_rotation_arc(Vec3::Y, y);
    let (hier, soll) = (q.rotate(Vec3::X), x - y * x.dot(y));
    if soll.length() < 0.05 {
        return Iso::new(o, q);
    }
    Iso::new(o, Quat::from_axis_angle(y, atan2(y.dot(hier.cross(soll)), hier.dot(soll))).mul(q))
}

/// a beam from a to b, so thick
fn stange(a: Vec3, b: Vec3, dick: f64) -> Transform {
    let d = b - a;
    transform(&rahmen(a, d, Vec3::X), [dick as f32, d.length().max(1e-3) as f32, dick as f32])
}

impl Fallschirme {
    pub fn neu(r: &mut Renderer) -> gpu::Result<Fallschirme> {
        let mut stoff = |c: [f32; 3], rau: f32, doppelt: bool| {
            let mut d = MaterialDesc::new(Material { roughness: rau, ..Material::color(c[0], c[1], c[2]) });
            d.double_sided = doppelt;
            r.add_material_desc(&d)
        };
        // (the pilot's sand and its lines; olive where his is red)
        let stoffe = [stoff([0.50, 0.48, 0.38], 0.95, true)?, stoff([0.235, 0.245, 0.145], 0.95, true)?, stoff([0.56, 0.545, 0.455], 0.95, true)?, stoff([0.42, 0.385, 0.27], 0.95, true)?];
        let naht = stoff([0.30, 0.29, 0.21], 0.95, true)?;
        let leine = stoff([0.30, 0.29, 0.25], 0.95, true)?;
        let gurt = stoff([0.24, 0.235, 0.16], 0.90, false)?;
        let alu = stoff([0.27, 0.275, 0.255], 0.62, false)?;
        let holz = stoff([0.33, 0.245, 0.145], 0.88, false)?;
        let sack = stoff([0.20, 0.195, 0.135], 0.92, false)?;
        let (k, l, t) = (kuppel(r, &stoffe, naht)?, leinen(r, leine)?, tuch(r, &stoffe)?);
        let klein = crate::bild_jet::fallschirm(r)?;
        let (steht, mitte, kissen) = (quader(r, true)?, quader(r, false)?, kissen(r)?);
        Ok(Fallschirme { kuppel: k, leinen: l, tuch: t, klein, gurt: vec![(steht, gurt)], balken: vec![(mitte, alu)], holz: vec![(mitte, holz)], sack: vec![(kissen, sack)], eins: Vec::new() })
    }

    fn dazu(&self, s: &mut Scene, masse: f64, halb: Vec3, plattform: bool, faellt: bool) -> gpu::Result<Eins> {
        let n = |s: &mut Scene, netz: &Netz, k: usize| (0..k).map(|_| hin(s, netz)).collect::<gpu::Result<Vec<_>>>();
        let reihen = kissenreihen(halb);
        Ok(Eins {
            haupt: (0..if faellt { schirme(masse) } else { 0 }).map(|_| Ok([hin(s, &self.kuppel)?, hin(s, &self.leinen)?, hin(s, &self.tuch)?])).collect::<gpu::Result<Vec<_>>>()?,
            klein: if faellt { [hin(s, &self.klein)?, hin(s, &self.gurt)?] } else { [Vec::new(), Vec::new()] },
            // (a pallet: up its sides, then to the point; a platform: straight to it)
            gurte: n(s, &self.gurt, if !faellt { 0 } else if plattform { 4 } else { 8 })?,
            // (the plate of wood; the rails, the beams across)
            platte: if plattform {
                let mut v = n(s, &self.holz, 1)?;
                v.extend(n(s, &self.balken, 2 + QUER)?);
                v
            } else {
                Vec::new()
            },
            zurr: n(s, &self.gurt, if plattform { 8 } else { 0 })?,
            saecke: n(s, &self.sack, if faellt { 2 * reihen } else { 0 })?,
            liegt: false,
        })
    }

    /// every load's canopies, slings and platform where the picture says
    pub fn setzen(&mut self, s: &mut Scene, rauch: &mut Rauch, gel: &Gelaende, g: &Gefechtsbild) -> gpu::Result<()> {
        let da = |w: Wer, nr: u32| if nr == 0 { g.verzurrt.iter().any(|v| v.0 == w) } else { g.abwuerfe.iter().any(|a| a.nr == nr) };
        for (w, nr, e) in core::mem::take(&mut self.eins) {
            if da(w, nr) {
                self.eins.push((w, nr, e));
            } else {
                for id in e.alle() {
                    s.remove(id)?;
                }
            }
        }
        for (w, halb) in &g.verzurrt {
            let Wer::Fahrzeug(k) = *w else { continue };
            let Some(fuss) = g.panzer.get(k).map(|p| p.lage) else { continue };
            let i = self.nummer(s, *w, 0, 0.0, *halb, true, false)?;
            self.eins[i].2.plattform(s, &fuss, *halb, 0.0, 0.0, 1.0)?;
        }
        for a in &g.abwuerfe {
            let i = self.nummer(s, a.wer, a.nr, a.ladung.masse, a.ladung.halb, a.ladung.plattform, true)?;
            let fuss = match a.wer {
                Wer::Fahrzeug(k) => g.panzer.get(k).map(|p| p.lage),
                Wer::Stueck(_) => None,
            };
            let fuss = fuss.unwrap_or_else(|| Iso::new(a.lage.transform_point(Vec3::new(0.0, -a.ladung.hoch, 0.0)), a.lage.rot));
            let e = &mut self.eins[i].2;
            if a.phase == Phase::Liegt && !e.liegt {
                e.liegt = true;
                if a.zeit < 1.0 {
                    let o = a.platte.pos;
                    let (ton, _) = boden_staub(gel, o.x, o.z);
                    let l = a.ladung.halb;
                    for (x, z) in [(l.x, l.z), (-l.x, l.z), (l.x, -l.z), (-l.x, -l.z), (l.x, 0.0), (-l.x, 0.0)] {
                        let p = a.platte.transform_point(Vec3::new(x, 0.1, z));
                        rauch.fx.once(s, Effect::Dust, &Dose::towards(p.to_array(), (p - o).normalize_or_zero().to_array()).over_ground(o.y).sized(1.5).strong(1.6).tinted(ton))?;
                    }
                }
            }
            e.setzen(s, gel, a, &fuss)?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn nummer(&mut self, s: &mut Scene, w: Wer, nr: u32, masse: f64, halb: Vec3, plattform: bool, faellt: bool) -> gpu::Result<usize> {
        if let Some(i) = self.eins.iter().position(|e| (e.0, e.1) == (w, nr)) {
            return Ok(i);
        }
        let e = self.dazu(s, masse, halb, plattform, faellt)?;
        self.eins.push((w, nr, e));
        Ok(self.eins.len() - 1)
    }
}

/// the platform's beams across; how many rows of cushions
const QUER: usize = 5;

fn kissenreihen(halb: Vec3) -> usize {
    ((2.0 * halb.z / 1.5) as usize).clamp(1, 7)
}

/// how the canopies stand over the load: each one's lean, its direction round it, the lines' length
fn stehen(n: usize, i: usize, r: f64) -> (f64, f64, f64) {
    // (seven and more: one in the middle)
    let ring = if n >= 7 { n - 1 } else { n };
    let weit = if ring < 2 { 0.0 } else { 0.97 * r / sin(core::f64::consts::PI / ring as f64) };
    let lang = (2.5 * r).max(weit / 0.66);
    let innen = n == 1 || n >= 7 && i == n - 1;
    let schraeg = if innen { 0.0 } else { weit / lang };
    (schraeg, i as f64 * TAU / ring as f64, lang)
}

impl Eins {
    fn alle(self) -> Vec<InstanceId> {
        let v = self.haupt.into_iter().flatten().chain(self.klein).chain(self.gurte).chain(self.platte).chain(self.zurr).chain(self.saecke);
        v.flatten().collect()
    }

    /// the platform under it: its cushions so full, so much of it in the ground already, its straps `fest`
    fn plattform(&self, s: &mut Scene, fuss: &Iso, halb: Vec3, voll: f64, weg: f64, fest: f64) -> gpu::Result<()> {
        let an = |o: Vec3, g: Vec3| transform(&fuss.mul(&Iso::at(o - Vec3::new(0.0, weg, 0.0))), [g.x as f32, g.y as f32, g.z as f32]);
        let (b, l) = (halb.x + 0.05, halb.z + 0.10);
        for (k, t) in self.platte.iter().enumerate() {
            let x = match k {
                0 => an(Vec3::new(0.0, -0.015, 0.0), Vec3::new(2.0 * b, 0.09, 2.0 * l)),
                1 | 2 => an(Vec3::new(if k == 1 { b + 0.035 } else { -b - 0.035 }, 0.015, 0.0), Vec3::new(0.07, 0.23, 2.0 * l + 0.08)),
                _ => {
                    let q = (k - 3) as f64 / (QUER - 1) as f64 * 2.0 - 1.0;
                    an(Vec3::new(0.0, -0.09, q * (l - 0.06)), Vec3::new(2.0 * b, 0.10, 0.16))
                }
            };
            leg(s, t, &x)?;
        }
        for (k, t) in self.zurr.iter().enumerate() {
            let (x, i) = (if k % 2 == 0 { 1.0 } else { -1.0 }, k / 2);
            let z = [-0.78, -0.30, 0.30, 0.78][i.min(3)] * halb.z;
            let von = fuss.transform_point(Vec3::new(x * (b + 0.02), 0.10, z));
            let nach = fuss.transform_point(Vec3::new(x * (halb.x - 0.04), 0.35 + 0.32 * halb.y, z * 0.86));
            leg(s, t, &if fest > 0.0 { stange(von, nach, 0.045) } else { UNTEN })?;
        }
        let reihen = kissenreihen(halb);
        for (k, t) in self.saecke.iter().enumerate() {
            let (x, i) = (if k % 2 == 0 { 0.5 } else { -0.5 }, k / 2);
            let je = 2.0 * l / reihen as f64;
            let z = -l + (i as f64 + 0.5) * je;
            // (as they empty they go flat and spread)
            let platt = 1.0 + 0.10 * (1.0 - voll);
            leg(s, t, &if voll > 0.02 { an(Vec3::new(x * b, -0.12, z), Vec3::new(0.94 * b * platt, POLSTER * voll - 0.10 * (1.0 - voll) + 0.06, 0.88 * je * platt)) } else { UNTEN })?;
        }
        Ok(())
    }

    fn setzen(&mut self, s: &mut Scene, gel: &Gelaende, a: &Abwurf, fuss: &Iso) -> gpu::Result<()> {
        let l = &a.ladung;
        let unten = matches!(a.phase, Phase::Liegt);
        let zeit = if unten { a.zeit } else { 0.0 };
        let weg = 0.9 * clamp((zeit - LIEGT) / VERGEHT, 0.0, 1.0);
        // ---- the platform: under the load in the air, where it came down afterwards
        let platte = if unten { a.platte } else { *fuss };
        self.plattform(s, &platte, l.halb, a.polster, weg, if unten && zeit > 0.4 { 0.0 } else { 1.0 })?;
        // ---- the way the air pulls
        let hinauf = if a.phase == Phase::Liegt || a.v.length() < 1.0 { Vec3::Y } else { (-a.v).normalize_or_zero() };
        let hinauf = if a.phase == Phase::SetztAuf { Vec3::Y } else { hinauf };
        let r = schirm_r(l.masse);
        let n = self.haupt.len();
        // ---- the slings: from the platform's corners to one point, which comes down beside it at last; at a pallet up its sides first
        let dach = l.hoch + l.halb.y;
        let heraus = if a.phase == Phase::Rollt { 0.0 } else { stufe(HERAUS, HERAUS + 0.5, a.frei) };
        let hoch = dach + 0.3 + (3.0 + 0.75 * l.halb.z) * heraus;
        let faellt = stufe(0.0, 2.2, zeit);
        let seite = a.liegen.first().zip(a.liegen.last()).map_or(Vec3::X, |(x, y)| { let m = (*x + *y) * 0.5 - platte.pos; Vec3::new(m.x, 0.0, m.z).normalize_or_zero() });
        let knoten_oben = fuss.transform_point(Vec3::new(0.0, dach, 0.0)) + hinauf * (hoch - dach);
        let knoten = knoten_oben.lerp(platte.pos + seite * (l.halb.z + 1.0) + Vec3::new(0.0, 0.08 - weg, 0.0), faellt);
        let knoten = if unten && faellt < 1.0 { knoten + Vec3::new(0.0, 1.2 * sin(core::f64::consts::PI * faellt), 0.0) } else { knoten };
        for (k, t) in self.gurte.iter().enumerate() {
            let (raus, dick) = if l.plattform { (0.08, 0.055) } else { (0.015, 0.035) };
            let e = Vec3::new(if k & 1 == 0 { l.halb.x + raus } else { -l.halb.x - raus }, 0.12, if k & 2 == 0 { 0.86 * l.halb.z } else { -0.86 * l.halb.z });
            let schulter = fuss.transform_point(Vec3::new(e.x, l.hoch + l.schulter, e.z));
            let an = heraus > 0.02 && !(unten && faellt >= 0.55);
            let (von, nach) = if l.plattform { (fuss.transform_point(e), knoten) } else if k < 4 { (schulter, knoten) } else { (fuss.transform_point(e), schulter) };
            leg(s, t, &if an { stange(von, nach, dick) } else { UNTEN })?;
        }
        // ---- the main canopies
        let mut spitze = None;
        for (i, [kuppel, leinen, tuch]) in self.haupt.iter().enumerate() {
            let u = stufe(0.0, 1.0, oeffnung(n, i, a.frei));
            let (schraeg, um, lang) = stehen(n, i, r);
            let uhr = a.frei + zeit * f64::from(u8::from(unten));
            let atmet = 1.0 + 0.022 * u * sin(1.9 * uhr + 1.7 * i as f64) + 0.10 * u * sin(3.3 * uhr) * clamp(1.0 - (a.frei - 4.2) * 0.5, 0.0, 1.0);
            let auf = (0.075 + 0.925 * u) * atmet;
            let (rad, stoff) = (r * auf, 1.16 * r);
            let gross = sqrt((stoff * stoff - rad * rad).max(0.30 * r * r));
            // (where it hangs, leaning out from the others, circling slowly)
            let w = um + 0.35 * a.nr as f64 + 0.05 * sin(0.7 * uhr + i as f64);
            let quer = rahmen(Vec3::ZERO, hinauf, Vec3::X).rot;
            let (sw, cw) = sincos(w);
            let lehnt = schraeg * (0.12 + 0.88 * u) + 0.02 * sin(0.9 * uhr + 2.0 * i as f64);
            let d = (hinauf * sqrt(1.0 - lehnt * lehnt) + quer.rotate(Vec3::new(cw, 0.0, sw)) * lehnt).normalize_or_zero();
            let oben = knoten_oben + d * (lang * heraus.max(0.02));
            let drehung = Vec3::new(sw, 0.0, -cw);
            if heraus < 0.05 {
                for t in [kuppel, leinen, tuch] {
                    leg(s, t, &UNTEN)?;
                }
                continue;
            }
            if !unten {
                let x = rahmen(oben, d, drehung);
                leg(s, kuppel, &transform(&x, [rad as f32, gross as f32, rad as f32]))?;
                let von = rahmen(knoten_oben, d, drehung);
                leg(s, leinen, &transform(&von, [rad as f32, (oben - knoten_oben).length() as f32, rad as f32]))?;
                leg(s, tuch, &UNTEN)?;
                if i == n - 1 {
                    spitze = Some((oben + d * gross, d));
                }
                continue;
            }
            // ---- it comes down: without its load it sinks together, leans over and lies there
            let da = a.liegen.get(i).copied().unwrap_or(oben);
            let p = clamp((zeit - 0.12 * i as f64) / SINKT, 0.0, 1.0);
            let (seit, tief) = (stufe(0.0, 1.0, p), p * (0.45 + 0.55 * p));
            // (over the ground as it lies there, if that is what it came down on)
            let h = |x: f64, z: f64| gel.hoehe(da.x + x, da.z + z);
            let (mitte, quer, laengs) = (h(0.0, 0.0), h(0.7 * r, 0.0) - h(-0.7 * r, 0.0), h(0.0, 0.7 * r) - h(0.0, -0.7 * r));
            let frei = (mitte - da.y).abs() < 0.8;
            let boden_auf = if frei { Vec3::new(-quer, 1.4 * r, -laengs).normalize_or_zero() } else { Vec3::Y };
            let boden = da + Vec3::new(0.0, 0.03 * i as f64 - weg, 0.0);
            let o = Vec3::new(oben.x + (boden.x - oben.x) * seit, oben.y + (boden.y - oben.y) * tief, oben.z + (boden.z - oben.z) * seit);
            let hin = Vec3::new(boden.x - platte.pos.x, 0.0, boden.z - platte.pos.z).normalize_or_zero();
            let kippt = sin(core::f64::consts::PI * p) * 0.55;
            let y = (d.lerp(boden_auf, seit) + hin * kippt).normalize_or_zero();
            // (first it only empties and gets narrower to one side, then it folds up on the ground)
            let schmal = sin(core::f64::consts::PI * p);
            let flach = gross * (1.0 - 0.25 * schmal) * (1.0 - stufe(0.45, 1.0, p)) + 0.05 * r;
            // (the cloth as it lies comes up as the dome goes flat)
            let liegt = stufe(0.80, 1.0, p);
            let x = rahmen(o - Vec3::new(0.0, 0.9 * liegt, 0.0), y, drehung);
            let breit = r * atmet * (1.0 - 0.22 * liegt);
            leg(s, kuppel, &if liegt < 1.0 { transform(&x, [(breit * (1.0 - 0.34 * schmal)) as f32, flach as f32, (breit * (1.0 - 0.10 * schmal)) as f32]) } else { UNTEN })?;
            let dreh = Quat::from_rotation_arc(Vec3::Y, boden_auf).mul(Quat::from_axis_angle(Vec3::Y, 1.9 * i as f64 + a.nr as f64));
            leg(s, tuch, &if liegt > 0.0 { transform(&Iso::new(boden - Vec3::new(0.0, 1.1 * HOCH * (1.0 - liegt), 0.0), dreh), [(1.04 * r) as f32, HOCH as f32, (1.04 * r) as f32]) } else { UNTEN })?;
            // ---- its lines hold the skirt as long as it is up, at last they lie flat between the load and the cloth
            let schlaff = stufe(0.70, 1.0, p);
            let nach = o.lerp(boden - hin * (0.72 * r) + Vec3::new(0.0, 0.05, 0.0), schlaff);
            let v = rahmen(knoten, nach - knoten, hin.cross(Vec3::Y));
            leg(s, leinen, &transform(&v, [(breit * (1.0 - 0.22 * schmal) * (1.0 - 0.35 * schlaff)) as f32, (nach - knoten).length().max(0.1) as f32, (breit * (1.0 - 0.22 * schmal) * (1.0 - 0.985 * schlaff)) as f32]))?;
        }
        // ---- the small canopy: behind the load, later over the main ones
        let steht = if a.phase == Phase::Rollt { stufe(0.05, 0.65, a.zeit) } else { 1.0 };
        let hinten = fuss.transform_point(a.achtern() + Vec3::new(0.0, 0.30, 0.0));
        let (von, d, lang, gross) = match spitze.filter(|_| a.frei > HERAUS + 0.2) {
            Some((o, d)) => (o, (hinauf + d).normalize_or_zero(), 4.5 + (LEINE - 4.5) * clamp(1.0 - (a.frei - HERAUS - 0.2) * 1.2, 0.0, 1.0), 0.72),
            None => (hinten, hinauf, LEINE * (0.18 + 0.82 * steht), steht),
        };
        let d = (d + Vec3::new(0.03 * sin(5.1 * a.zeit), 0.03 * sin(4.3 * a.zeit), 0.0)).normalize_or_zero();
        let da = !unten && steht > 0.02;
        // (its own lines are the upper half of the way)
        let ring = von + d * (0.5 * lang);
        let breit = 2.0 * KLEIN_R * gross * (0.15 + 0.85 * steht * steht);
        leg(s, &self.klein[0], &if da { transform(&rahmen(ring, d, Vec3::X), [breit as f32, (0.5 * lang).min(2.6 * KLEIN_R) as f32, breit as f32]) } else { UNTEN })?;
        leg(s, &self.klein[1], &if da { stange(von, ring, 0.05) } else { UNTEN })
    }
}

