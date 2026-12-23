// bild_tieflader -- (Munster) what a low-loader's crew works with, in the picture (game2_core/tieflader.rs): the chains with their load binders on
// what is tied down, the ropes of the two winches, the beacons on the tractor's roof.
//
//   Geschirr    the meshes (made here), their instances; `setzen` lays them out for a frame
//   lichter     the light the turning mirrors throw
//
// A chain is a row of pieces of eight links, drawn out a little so that a whole number of them fits; from a distance (WEIT) it is one bar.

use alloc::vec::Vec;

use game2_core::bauart::{Bauart, Nutzen};
use game2_core::panzer::{gelenk_iso, Stand};
use physics::math::{clamp, sincos, sqrt};
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Light, LightKind, Material, MaterialDesc, MaterialId, MeshData, MeshId, Renderer, Scene, Transform};

use crate::bild_panzer::Gefechtsbild;
use crate::fuhrpark::transform;

type Netz = (MeshId, MaterialId);

/// under the ground: not to be seen
const UNTEN: Transform = Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };
/// a link's pitch, how many are in a piece (m)
const GLIED: f64 = 0.050;
const GLIEDER: usize = 8;
/// a load binder's length, where it sits: so far from the eye on the trailer (m)
const SPANNER: f64 = 0.46;
const SPANNER_BEI: f64 = 0.16;
/// from here on a chain is a bar (m)
const WEIT: f64 = 32.0;

/// a mesh put together from rings of points
#[derive(Default)]
pub(crate) struct Bau {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    ix: Vec<u32>,
}

impl Bau {
    /// a tube of `r` along points, each with the two directions of its cross-section; `zu`: the last ring meets the first one
    fn schlauch(&mut self, weg: &[(Vec3, Vec3, Vec3)], r: f64, ecken: usize, zu: bool) {
        let erst = self.p.len() as u32;
        for (o, a, b) in weg {
            for i in 0..ecken {
                let (s, c) = sincos(i as f64 * core::f64::consts::TAU / ecken as f64);
                let n = *a * c + *b * s;
                self.p.push((*o + n * r).to_array().map(|v| v as f32));
                self.n.push(n.to_array().map(|v| v as f32));
            }
        }
        let (n, e) = (weg.len() as u32, ecken as u32);
        for k in 0..if zu { n } else { n - 1 } {
            for i in 0..e {
                let (a, b) = (erst + k * e, erst + (k + 1) % n * e);
                let (u, v) = (i, (i + 1) % e);
                self.ix.extend([a + u, a + v, b + u, a + v, b + v, b + u]);
            }
        }
    }

    /// a round bar along z from `z0` to `z1` about (x, y), closed at both ends
    fn stab(&mut self, x: f64, y: f64, z0: f64, z1: f64, r: f64, ecken: usize) {
        let o = |z: f64| (Vec3::new(x, y, z), Vec3::X, Vec3::Y);
        self.schlauch(&[o(z0), o(z1)], r, ecken, false);
        for (z, d) in [(z0, -1.0), (z1, 1.0)] {
            let m = self.p.len() as u32;
            for i in 0..ecken {
                let (s, c) = sincos(i as f64 * core::f64::consts::TAU / ecken as f64);
                self.p.push([(x + r * c) as f32, (y + r * s) as f32, z as f32]);
                self.n.push([0.0, 0.0, d as f32]);
            }
            for i in 1..ecken as u32 - 1 {
                self.ix.extend(if d > 0.0 { [m, m + i, m + i + 1] } else { [m, m + i + 1, m + i] });
            }
        }
    }

    /// a link about the origin, `lang` along z; `quer`: it lies across the one before it
    fn glied(&mut self, z: f64, quer: bool, dick: f64) {
        const N: usize = 14;
        // (half its straight part, the bow's radius: inside it is as long as the pitch)
        let r = 0.0165;
        let gerade = 0.5 * GLIED + 0.5 * dick - r;
        let seite = if quer { Vec3::X } else { Vec3::Y };
        let hoch = if quer { Vec3::Y } else { -Vec3::X };
        let weg: Vec<(Vec3, Vec3, Vec3)> = (0..N).map(|i| {
            let (s, c) = sincos((i as f64 + 0.5) * core::f64::consts::TAU / N as f64);
            let aus = seite * c + Vec3::new(0.0, 0.0, s);
            (Vec3::new(0.0, 0.0, z + if s > 0.0 { gerade } else { -gerade }) + aus * r, aus, hoch)
        }).collect();
        self.schlauch(&weg, 0.5 * dick, 6, true);
    }

    /// a flat convex piece, its corners in a row, seen from where `aus` points
    pub(crate) fn vieleck(&mut self, v: &[Vec3], aus: Vec3) {
        let m = self.p.len() as u32;
        self.p.extend(v.iter().map(|p| p.to_array().map(|x| x as f32)));
        self.n.extend(v.iter().map(|_| aus.to_array().map(|x| x as f32)));
        let links = (v[1] - v[0]).cross(v[2] - v[0]).dot(aus) > 0.0;
        for i in 1..v.len() as u32 - 1 {
            self.ix.extend(if links { [m, m + i, m + i + 1] } else { [m, m + i + 1, m + i] });
        }
    }

    pub(crate) fn kugel(&mut self, r: f64) {
        const N: usize = 16;
        let ring = |k: usize| sincos(core::f64::consts::PI * k as f64 / 10.0);
        let erst = self.p.len() as u32;
        for k in 0..=10 {
            let (s, c) = ring(k);
            for i in 0..N {
                let (a, b) = sincos(i as f64 * core::f64::consts::TAU / N as f64);
                let n = Vec3::new(s * b, c, s * a);
                self.p.push((n * r).to_array().map(|v| v as f32));
                self.n.push(n.to_array().map(|v| v as f32));
            }
        }
        for k in 0..10u32 {
            for i in 0..N as u32 {
                let (a, b) = (erst + k * N as u32, erst + (k + 1) * N as u32);
                let j = (i + 1) % N as u32;
                self.ix.extend([a + i, a + j, b + i, a + j, b + j, b + i]);
            }
        }
    }

    pub(crate) fn netz(&self, r: &mut Renderer) -> gpu::Result<MeshId> {
        r.add_mesh(&MeshData { positions: &self.p, normals: &self.n, uvs: &alloc::vec![[0.0; 2]; self.p.len()], indices: &self.ix })
    }
}

/// the same mesh several times, as many as are asked for
pub(crate) struct Vielfach {
    netz: Netz,
    da: Vec<InstanceId>,
    /// so many of them are above the ground
    an: usize,
}

impl Vielfach {
    pub(crate) fn neu(netz: Netz) -> Vielfach {
        Vielfach { netz, da: Vec::new(), an: 0 }
    }

    pub(crate) fn legen(&mut self, s: &mut Scene, wohin: &[Transform]) -> gpu::Result<()> {
        while self.da.len() < wohin.len() {
            self.da.push(s.add(Instance { mesh: self.netz.0, material: self.netz.1, transform: UNTEN })?);
        }
        for (k, &id) in self.da.iter().enumerate().take(self.an.max(wohin.len())) {
            s.set_transform(id, wohin.get(k).unwrap_or(&UNTEN))?;
        }
        self.an = wohin.len();
        Ok(())
    }
}

pub struct Geschirr {
    kette: Vielfach,
    spanner: Vielfach,
    hebel: Vielfach,
    /// a bar of a metre: a chain far away; a rope
    ferne: Vielfach,
    seil: Vielfach,
    /// a beacon's light: its bulb, the glare when the mirror looks this way
    birne: Vielfach,
    schein: Vielfach,
}

impl Geschirr {
    pub fn neu(r: &mut Renderer) -> gpu::Result<Geschirr> {
        let mut stoff = |c: [f32; 3], metall: f32, rau: f32| r.add_material(&Material { metallic: metall, roughness: rau, ..Material::color(c[0], c[1], c[2]) });
        let (stahl, rot, seil) = (stoff([0.20, 0.20, 0.20], 0.7, 0.45)?, stoff([0.42, 0.055, 0.035], 0.0, 0.45)?, stoff([0.10, 0.10, 0.098], 0.7, 0.42)?);
        let mut kette = Bau::default();
        for k in 0..GLIEDER {
            kette.glied((k as f64 + 0.5 - 0.5 * GLIEDER as f64) * GLIED, k % 2 == 1, 0.013);
        }
        // (the binder: a sleeve, a screw with an eye at each end; its handle, red)
        let mut spanner = Bau::default();
        spanner.stab(0.0, 0.0, -0.13, 0.13, 0.021, 12);
        spanner.stab(0.0, 0.0, -0.5 * SPANNER, 0.5 * SPANNER, 0.012, 10);
        spanner.stab(0.0, 0.0, -0.03, 0.03, 0.034, 14);
        let mut hebel = Bau::default();
        hebel.stab(0.036, 0.0, -0.03, 0.27, 0.011, 8);
        let mut stab = Bau::default();
        stab.stab(0.0, 0.0, -0.5, 0.5, 1.0, 8);
        let (mut birne, mut schein) = (Bau::default(), Bau::default());
        birne.kugel(1.0);
        schein.kugel(1.0);
        let gluehen = r.add_material(&Material { roughness: 1.0, emissive: [9.0, 3.4, 0.35], ..Material::color(0.02, 0.01, 0.0) })?;
        let mut hell = Material::color(0.0, 0.0, 0.0);
        (hell.base_color[3], hell.roughness, hell.emissive) = (0.04, 1.0, [3.2, 1.25, 0.12]);
        let mut hell = MaterialDesc::new(hell);
        hell.blend = true;
        let hell = r.add_material_desc(&hell)?;
        let stange = stab.netz(r)?;
        Ok(Geschirr {
            kette: Vielfach::neu((kette.netz(r)?, stahl)),
            spanner: Vielfach::neu((spanner.netz(r)?, stahl)),
            hebel: Vielfach::neu((hebel.netz(r)?, rot)),
            ferne: Vielfach::neu((stange, stahl)),
            seil: Vielfach::neu((stange, seil)),
            birne: Vielfach::neu((birne.netz(r)?, gluehen)),
            schein: Vielfach::neu((schein.netz(r)?, hell)),
        })
    }

    pub fn setzen(&mut self, s: &mut Scene, g: &Gefechtsbild, bau: &[alloc::sync::Arc<Bauart>], auge: Vec3) -> gpu::Result<()> {
        let (mut kette, mut spanner, mut ferne) = (Vec::new(), Vec::new(), Vec::new());
        for (k, enden) in &g.ketten {
            let Some(st) = g.panzer.get(*k) else { continue };
            let [oben, unten] = enden.map(|p| st.lage.transform_point(p));
            let d = oben - unten;
            let lang = d.length();
            if lang < 0.05 {
                continue;
            }
            let n = d * (1.0 / lang);
            if (0.5 * (oben + unten) - auge).length() > WEIT {
                ferne.push(stange(unten, oben, 0.014));
                continue;
            }
            let i = |z: f64| Iso::new(unten + n * z, entlang(n, st.lage.rot.rotate(Vec3::X)));
            // (a short one has no room for the binder)
            let sitzt = lang > SPANNER_BEI + SPANNER + 0.10;
            let mut stueck = |von: f64, bis: f64| {
                let ganz = GLIED * GLIEDER as f64;
                let zahl = ((bis - von) / ganz + 0.5) as usize;
                let zahl = zahl.max(1);
                let je = (bis - von) / zahl as f64;
                kette.extend((0..zahl).map(|q| transform(&i(von + (q as f64 + 0.5) * je), [1.0, 1.0, (je / ganz) as f32])));
            };
            if sitzt {
                stueck(0.0, SPANNER_BEI);
                stueck(SPANNER_BEI + SPANNER, lang);
                spanner.push(transform(&i(SPANNER_BEI + 0.5 * SPANNER), [1.0; 3]));
            } else {
                stueck(0.0, lang);
            }
        }
        let seile: Vec<Transform> = g.windenseile.iter().map(|&(a, b)| stange(a, b, 0.013)).collect();
        // ---- the beacons
        let (mut birnen, mut scheine) = (Vec::new(), Vec::new());
        for (o, dahin) in leuchten(g, bau) {
            let zu = (auge - o).normalize_or_zero();
            let trifft = clamp((dahin.dot(zu) - 0.80) / 0.20, 0.0, 1.0);
            birnen.push(transform(&Iso::at(o), [0.030, 0.045, 0.030]));
            scheine.push(transform(&Iso::at(o), [(0.075 + 0.10 * trifft * trifft) as f32; 3]));
        }
        self.kette.legen(s, &kette)?;
        self.spanner.legen(s, &spanner)?;
        self.hebel.legen(s, &spanner)?;
        self.ferne.legen(s, &ferne)?;
        self.seil.legen(s, &seile)?;
        self.birne.legen(s, &birnen)?;
        self.schein.legen(s, &scheine)
    }
}

/// z along `n`, x as near to `quer` as it goes
fn entlang(n: Vec3, quer: Vec3) -> Quat {
    let erst = Quat::from_rotation_arc(Vec3::new(0.0, 0.0, 1.0), n);
    let x = (quer - n * quer.dot(n)).normalize_or_zero();
    let da = erst.rotate(Vec3::X);
    Quat::from_axis_angle(n, physics::math::atan2(da.cross(x).dot(n), da.dot(x))).mul(erst)
}

/// a round bar from here to there
fn stange(a: Vec3, b: Vec3, r: f64) -> Transform {
    let d = b - a;
    let l = d.length();
    if l < 1e-6 {
        return UNTEN;
    }
    transform(&Iso::new((a + b) * 0.5, Quat::from_rotation_arc(Vec3::new(0.0, 0.0, 1.0), d * (1.0 / l))), [r as f32, r as f32, l as f32])
}

/// the beacons that are on: where, which way the mirror looks
fn leuchten<'a>(g: &'a Gefechtsbild, bau: &'a [alloc::sync::Arc<Bauart>]) -> impl Iterator<Item = (Vec3, Vec3)> + 'a {
    g.panzer.iter().filter(|st| st.leuchtet).flat_map(move |st| spiegel(&bau[st.art], st))
}

fn spiegel(b: &Bauart, st: &Stand) -> Vec<(Vec3, Vec3)> {
    b.gelenke.iter().enumerate().filter(|(_, x)| x.nutzen == Nutzen::Leuchte).map(|(k, _)| {
        let i = gelenk_iso(b, &st.lage, st.turm, st.rohr, &st.gelenke, k);
        (i.transform_point(Vec3::new(0.0, 0.02, 0.0)), i.rot.rotate(Vec3::new(0.0, 0.0, 1.0)))
    }).collect()
}

/// what the beacons throw on what stands about: a beam each that goes round
pub fn lichter(b: &Bauart, st: &Stand, auge: Vec3) -> Vec<Light> {
    let weit = (st.lage.pos - auge).length();
    if !st.leuchtet || weit > 160.0 {
        return Vec::new();
    }
    let k = clamp((160.0 - weit) / 40.0, 0.0, 1.0);
    let alle = spiegel(b, st);
    // (more than two share it: the recovery lorry's four stand right before its own cab and body)
    let teil = (2.0 / alle.len() as f64).min(1.0);
    let k = k * teil * teil;
    alle.into_iter().map(|(o, d)| {
        let d = d - Vec3::new(0.0, 0.22, 0.0);
        let d = d * (1.0 / sqrt(d.dot(d)));
        Light { kind: LightKind::Spot { inner: 0.22, outer: 0.62 }, direction: d.to_array(), ..Light::point((o + d * 0.12).to_array(), [1.0, 0.52, 0.10], (240.0 * k) as f32, Some(32.0)) }
    }).collect()
}
