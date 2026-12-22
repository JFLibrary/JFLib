// bild_tal -- (the terrain wave) the valley round the town in the scene (game2_core tal.rs says where everything is)
//
//   das_tal   the valley worked out once, its rows on every core; the collision takes the same one (landstrasse.rs)
//   Teile     the ground (render3d's terrain: meadow, corn, field, wood by their weights, each place in its own colour), the roads, the
//             ballast with its sleepers and rails, the river outside the town, the mouths of the tunnels, the trees and bushes with their far
//             pictures, pieces of wood on the hills beyond, reeds; grass, flowers, corn and roots as fields (render3d's plants)
//
// The models are content/landschaft (content/modelle.txt: tal_*); what is not baked yet is left out, the ground gets plain colours.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::gelaende::Gelaende;
use game2_core::tal::{self, Art, Band, Bandstoff, Boden, Tal, Werk, HALB, N, RASTER};
use physics::math::sincos;
use physics::{Quat, Vec3};
use render3d::impostor::ImpostorBake;
use render3d::{Detail, Instance, Lod, Material, MaterialDesc, MaterialId, MeshData, MeshId, PlantKind, PlantLevel, PlantMask, Quality, Renderer, Scene, TerrainDesc, TerrainLayer, TerrainSource, TextureData, TextureId, Transform};

use crate::bild_munster::{fernbild, Netz};
use crate::fuhrpark::{Gruppierung, Lader, Modell, Vorrat};
use crate::kraut;
use crate::welt::Welt;

fn fehler(x: gpu::GpuError) -> String {
    format!("Tal: {x}")
}

/// the valley, its rows worked out on every core (once in a run of the program)
pub fn das_tal() -> Option<Arc<Tal>> {
    tal::das_tal(|| {
        let g = Arc::new(Gelaende::eingebaut().ok()?);
        let w = Werk::neu(g);
        let fertig = rt::sync::SpinLock::new(Vec::with_capacity(Werk::REIHEN));
        let ganz = plat::parallel_for(Werk::REIHEN, &|k, _| {
            let r = w.reihe(k);
            fertig.lock().push((k, r));
        });
        let mut reihen = core::mem::take(&mut *fertig.lock());
        if ganz.is_err() || reihen.len() != Werk::REIHEN {
            return Some(Arc::new(Tal::neu(w.gelaende().clone())));
        }
        reihen.sort_unstable_by_key(|x| x.0);
        Some(Arc::new(Tal::aus(w, reihen.into_iter().map(|x| x.1).collect())))
    })
}

/// the terrain's samples
struct Quelle(Arc<Tal>);

impl Quelle {
    fn jede(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, mut f: impl FnMut(usize, Boden)) {
        let (w, h) = (w as usize, h as usize);
        for k in 0..h {
            for i in 0..w {
                f(k * w + i, self.0.bild(level, (x0 + i as i64) << level, (z0 + k as i64) << level));
            }
        }
    }
}

impl TerrainSource for Quelle {
    fn samples(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, heights: &mut [f32], weights: &mut [[u8; 4]]) {
        self.jede(level, x0, z0, w, h, |k, b| (heights[k], weights[k]) = (b.h, b.g));
    }

    fn tints(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, tints: &mut [[u8; 4]]) {
        self.jede(level, x0, z0, w, h, |k, b| tints[k] = b.ton);
    }
}

pub struct Teile {
    quelle: Quelle,
}

/// the ground's layers: their names in tal_boden, metres a tile, what their colours are multiplied by, plain colours without a bake
const SCHICHTEN: [(&str, f32, [f32; 3]); 4] = [
    ("boden wiese", 5.0, [0.170, 0.235, 0.075]),
    ("boden korn", 5.0, [0.420, 0.310, 0.125]),
    ("boden acker", 5.0, [0.205, 0.150, 0.098]),
    ("boden wald", 6.0, [0.160, 0.125, 0.070]),
];

/// metres a tile of the bands' materials (content/landschaft/material.jfs)
const KACHEL: [(&str, f64); 5] = [("kies", 0.6), ("schotter", 0.4), ("schwelle", 1.0), ("schiene", 1.0), ("flusswasser", 7.0)];

/// a kind of tree: its models, the colours its leaves come in, below which share of the view's height its far picture takes over, how
/// much darker that is than its leaves (what a crown shades itself)
struct Sorte {
    art: Art,
    name: &'static str,
    toene: &'static [[f32; 3]],
    fern: f32,
    dunkel: [f32; 3],
}

const SORTEN: [Sorte; 10] = [
    Sorte { art: Art::Buche, name: "buche", toene: &[[1.0, 1.0, 1.0], [0.84, 0.92, 0.80], [1.14, 1.06, 0.86]], fern: 0.16, dunkel: [0.55, 0.58, 0.52] },
    Sorte { art: Art::Eiche, name: "eiche", toene: &[[1.0, 1.0, 1.0], [1.12, 1.02, 0.84]], fern: 0.16, dunkel: [0.55, 0.58, 0.52] },
    Sorte { art: Art::Fichte, name: "fichte", toene: &[[1.0, 1.0, 1.0], [0.86, 0.94, 0.90]], fern: 0.16, dunkel: [0.50, 0.54, 0.52] },
    Sorte { art: Art::Birke, name: "birke", toene: &[[1.0, 1.0, 1.0]], fern: 0.16, dunkel: [0.60, 0.62, 0.56] },
    Sorte { art: Art::Linde, name: "linde", toene: &[[1.0, 1.0, 1.0]], fern: 0.16, dunkel: [0.56, 0.60, 0.52] },
    Sorte { art: Art::Apfel, name: "apfel", toene: &[[1.0, 1.0, 1.0], [1.10, 1.02, 0.90]], fern: 0.13, dunkel: [0.58, 0.62, 0.55] },
    Sorte { art: Art::Birne, name: "birne", toene: &[[1.0, 1.0, 1.0]], fern: 0.13, dunkel: [0.58, 0.62, 0.55] },
    Sorte { art: Art::Weide, name: "weide", toene: &[[1.0, 1.0, 1.0]], fern: 0.16, dunkel: [0.60, 0.62, 0.58] },
    Sorte { art: Art::Pappel, name: "pappel", toene: &[[1.0, 1.0, 1.0]], fern: 0.16, dunkel: [0.56, 0.60, 0.54] },
    Sorte { art: Art::Busch, name: "busch", toene: &[[1.0, 1.0, 1.0], [0.82, 0.90, 0.80], [1.16, 1.04, 0.80]], fern: 0.09, dunkel: [0.62, 0.64, 0.58] },
];

/// the coarser models a broadleaved tree brings along (content/landschaft/baeume.jfs: their parts' names begin so), below which share of the
/// view's height each takes over
const STUFEN: [(&str, f32); 2] = [("m1 ", 0.40), ("m2 ", 0.26)];
const NAH: &str = "nah";

/// what people have set up (content/landschaft/kleines.jfs): its models' names, how many there are (0: one without a number), below which
/// share of the view's height its far picture takes over (0: it has none), how dark that is
const GESTELLT: [(Art, &str, usize, f32, [f32; 3]); 5] = [
    (Art::Heuhaufen, "heu", 0, 0.05, [0.92, 0.92, 0.92]),
    (Art::Garben, "garben", 0, 0.08, [0.80, 0.80, 0.80]),
    (Art::Mast, "mast", 0, 0.0, [1.0; 3]),
    (Art::Haus, "haus", 4, 0.0, [1.0; 3]),
    (Art::Kirche, "kirche", 0, 0.0, [1.0; 3]),
];

/// the groups of a tree's model
const BAUM: &[&str] = &[NAH, STUFEN[0].0, STUFEN[1].0];

/// models a kind has at most
const MODELLE: usize = 3;

/// the colours the pieces of wood beyond the valley come in
const WALDTOENE: [[f32; 3]; 4] = [[1.0, 1.0, 1.0], [0.84, 0.92, 0.84], [1.12, 1.06, 0.88], [0.94, 1.02, 0.96]];
/// how much darker their far pictures are
const WALDDUNKEL: [f32; 3] = [0.55, 0.58, 0.52];
/// gone below this share of the view's height
const WEG: f32 = 0.0032;

struct Holer<'a> {
    welt: &'a Welt,
    v: Vorrat,
    r: &'a mut Renderer,
}

impl Holer<'_> {
    /// a model of the valley's and its groups (their parts' names begin so; none: all of it "alles"): the document, per group its meshes with
    /// the number of their materials
    fn modell(&mut self, name: &str, gruppen: &'static [&'static str]) -> Result<Option<(gltf::Document, Vec<Vec<(MeshId, usize)>>)>, String> {
        let voll = format!("tal_{name}");
        if !self.welt.hat_modell(&voll) {
            return Ok(None);
        }
        let g: Gruppierung = Arc::new(move |n: &str| if gruppen.is_empty() { Some(String::from("alles")) } else if gruppen == BAUM {
            Some(String::from(STUFEN.iter().find(|s| n.starts_with(s.0)).map_or(NAH, |s| s.0)))
        } else { gruppen.iter().find(|g| n.starts_with(**g)).map(|g| String::from(*g)) });
        let mut l = Lader::neu(vec![(self.welt.modell_ordner(&voll), Some(g))]);
        let Some(f) = l.naechstes()? else { return Ok(None) };
        let m = Modell::neu(self.r, &mut self.v, &f)?;
        let aus = if gruppen.is_empty() { &["alles"][..] } else { gruppen }.iter().map(|g| m.gruppen.iter().filter(|x| x.name == *g).flat_map(|x| x.teile.iter().copied()).collect()).collect();
        Ok(Some((f.doc, aus)))
    }

    /// the coarser models take over by and by: each part of the near one has its like in them by its material
    fn stufen(&mut self, g: &[Vec<(MeshId, usize)>]) -> Result<(), String> {
        let radius = |r: &Renderer, m: MeshId| r.cull_sphere(m).map_or(0.0, |x| x.1);
        let gross = g[0].iter().map(|x| radius(self.r, x.0)).fold(0.0, f64::max).max(1e-6);
        for &(mesh, stoff) in &g[0] {
            // (all its parts at the same distance)
            let anteil = (radius(self.r, mesh) / gross) as f32;
            let l: Vec<Lod> = STUFEN.iter().zip(&g[1..]).filter_map(|(s, teile)| teile.iter().find(|t| t.1 == stoff).map(|t| Lod { mesh: Some(t.0), below: s.1 * anteil })).collect();
            if !l.is_empty() {
                self.r.set_lods(mesh, &l).map_err(fehler)?;
            }
        }
        Ok(())
    }

    fn stoff(&mut self, doc: &gltf::Document, k: usize, ton: [f32; 3]) -> Result<MaterialId, String> {
        self.v.stoff(self.r, &doc.materials[k], ton).map_err(fehler)
    }


    /// the far picture takes a tree's place below `unter`: it belongs to its largest part, the others end there (as bild_munster.rs does it)
    fn fern(&mut self, teile: &[MeshId], imp: MeshId, unter: f32) -> Result<(), String> {
        let radius = |r: &Renderer, m: MeshId| r.cull_sphere(m).map_or(0.0, |x| x.1);
        let Some(krone) = teile.iter().copied().max_by(|a, b| radius(self.r, *a).total_cmp(&radius(self.r, *b))) else { return Ok(()) };
        let gross = radius(self.r, krone).max(1e-6);
        for &mesh in teile {
            let alt: Vec<Lod> = self.r.lods(mesh).to_vec();
            // (at the same distance, a little later: they overlap rather than leave a gap)
            let bei = if mesh == krone { unter } else { (0.92 * unter as f64 * radius(self.r, mesh) / gross) as f32 };
            let mut neu: Vec<Lod> = alt.iter().filter(|l| l.mesh.is_some() && l.below > bei * 1.05).cloned().collect();
            neu.push(Lod { mesh: (mesh == krone).then_some(imp), below: bei });
            if mesh == krone {
                neu.push(Lod { mesh: None, below: WEG });
            }
            self.r.set_lods(mesh, &neu).map_err(fehler)?;
        }
        Ok(())
    }
}

/// the far picture of a model.  The textures in its glTF are a texel each (welt.py): the baked ones stand in, small ones do
fn fernbild_von(ordner: &str, dunkel: [f32; 3]) -> Option<ImpostorBake> {
    const TEXEL: u32 = 256;
    let mut doc = gltf::load(&plat::read_file(&format!("{ordner}/model.glb"))?, &mut |_| None, &gltf::Limits::DEFAULT).ok()?;
    // (its near model alone: not the coarser ones beside it)
    doc.meshes.retain(|m| !STUFEN.iter().any(|s| m.name.starts_with(s.0)));
    let welche: Vec<usize> = doc.materials.iter().filter_map(|m| doc.textures.get(m.base_color_texture?.texture)?.image).collect();
    for k in welche {
        let Some(b) = crate::welt::bild_in(ordner, k, true) else { continue };
        let l = (0..b.levels.len()).find(|&l| b.size >> l <= TEXEL)?;
        let n = b.size >> l;
        let px = if b.format == render3d::TexelFormat::Rgba8 { b.levels[l].clone() } else { render3d::bc7_to_rgba(&b.levels[l], n)? };
        let i = doc.images.get_mut(k)?;
        (i.width, i.height, i.rgba) = (n, n, px);
    }
    fernbild(&doc, dunkel)
}

/// the far pictures of all these models, worked out beside each other
fn fernbilder(welt: &Welt, namen: &[(String, [f32; 3])]) -> Vec<Option<ImpostorBake>> {
    let fertig = rt::sync::SpinLock::new(Vec::new());
    let eins = |k: usize| {
        let name = format!("tal_{}", namen[k].0);
        let b = if welt.hat_modell(&name) { fernbild_von(&welt.modell_ordner(&name), namen[k].1) } else { None };
        fertig.lock().push((k, b));
    };
    let ganz = plat::parallel_for(namen.len(), &|k, _| eins(k)).is_ok();
    if !ganz {
        fertig.lock().clear();
        (0..namen.len()).for_each(eins);
    }
    let mut v = core::mem::take(&mut *fertig.lock());
    v.sort_unstable_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// one of so many by a number 0 .. 1, another digit of it for each question
fn aus(los: f64, frage: f64, zahl: usize) -> usize {
    let q = los * frage;
    (((q - q as i64 as f64) * zahl as f64) as usize).min(zahl.saturating_sub(1))
}

/// a strip in the scene, cut into pieces of `stueck` rows, each a mesh about its own middle
fn band(r: &mut Renderer, s: &mut Scene, b: &Band, stoff: MaterialId, kachel: f64, stueck: usize) -> gpu::Result<()> {
    let reihen = b.punkte.len() / b.breit;
    // (the normals across the cuts: worked out once for all of it)
    let p = |i: usize, k: usize| b.punkte[i * b.breit + k].0;
    let mut von = 0;
    while von + 1 < reihen {
        let bis = (von + stueck).min(reihen - 1);
        let m = p((von + bis) / 2, b.breit / 2);
        let (mut pos, mut nor, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        // (the length starts anew in each piece, at a whole tile: 32 bits keep the grains of gravel in their places)
        let l0 = ((b.punkte[von * b.breit].1[1] / kachel) as i64) as f64;
        for i in von..=bis {
            for k in 0..b.breit {
                let q = p(i, k) - m;
                pos.push([q.x as f32, q.y as f32, q.z as f32]);
                let n = (p(i, (k + 1).min(b.breit - 1)) - p(i, k.saturating_sub(1))).cross(p((i + 1).min(reihen - 1), k) - p(i.saturating_sub(1), k)).normalize_or_zero();
                nor.push([n.x as f32, n.y as f32, n.z as f32]);
                let [v, l] = b.punkte[i * b.breit + k].1;
                uv.push([(v / kachel) as f32, (l / kachel - l0) as f32]);
            }
            if i > von {
                let o = ((i - von) * b.breit) as u32;
                let n = b.breit as u32;
                for k in 0..n - 1 {
                    let (a, b, c, d) = (o - n + k, o - n + k + 1, o + k, o + k + 1);
                    ix.extend([a, b, c, b, d, c]);
                }
            }
        }
        let mesh = r.add_mesh(&MeshData { positions: &pos, normals: &nor, uvs: &uv, indices: &ix })?;
        s.add(Instance { mesh, material: stoff, transform: Transform::at([m.x, m.y, m.z]) })?;
        von = bis;
    }
    Ok(())
}

/// the ripples of slow water as a normal map that joins itself on every side: many small waves, most of them across the stream
fn wellen(r: &mut Renderer) -> gpu::Result<TextureId> {
    const GROSS: usize = 256;
    let mut rng = base::rng::Pcg32::derive(41, 77);
    let mut wellen = Vec::new();
    for _ in 0..30 {
        // (whole waves over the tile: along the stream more of them than across)
        let (a, b) = ((rng.f64() * 13.0) as i64 - 6, (rng.f64() * 17.0) as i64 + 2);
        let l = physics::math::sqrt((a * a + b * b) as f64);
        wellen.push((a as f64, b as f64, 0.55 / physics::math::sqrt(l) / l, rng.f64() * core::f64::consts::TAU));
    }
    let mut px = Vec::with_capacity(GROSS * GROSS * 4);
    for y in 0..GROSS {
        for x in 0..GROSS {
            let (u, v) = (x as f64 / GROSS as f64, y as f64 / GROSS as f64);
            let (mut du, mut dv) = (0.0, 0.0);
            for &(a, b, hoch, phase) in &wellen {
                let c = sincos(core::f64::consts::TAU * (a * u + b * v) + phase).1 * hoch;
                (du, dv) = (du + a * c, dv + b * c);
            }
            let n = Vec3::new(-0.10 * du, -0.10 * dv, 1.0).normalize_or_zero();
            px.extend([n.x, n.y, n.z].map(|c| (127.5 + 127.5 * c + 0.5) as u8));
            px.push(255);
        }
    }
    r.add_texture(&TextureData { width: GROSS as u32, height: GROSS as u32, rgba: &px, srgb: false, nearest: false })
}

/// the river: dark clear water over its bed, the sky in its ripples
fn flusswasser(r: &mut Renderer) -> gpu::Result<MaterialId> {
    let t = wellen(r)?;
    let kachel = render3d::TextureRef { texture: t, sampling: render3d::Sampling::LINEAR };
    let mut m = Material::color(0.034, 0.046, 0.034);
    (m.base_color[3], m.roughness, m.normal_texture, m.normal_scale) = (0.86, 0.09, Some(kachel), 0.8);
    let mut d = MaterialDesc::new(m);
    d.blend = true;
    let mut fein = Detail::new(3.37);
    (fein.normal, fein.normal_scale, fein.fade) = (Some(kachel), 0.6, [10.0, 45.0]);
    d.detail = Some(fein);
    r.add_material_desc(&d)
}

/// boxes and prisms laid out as one mesh about a place
#[derive(Default)]
struct Netzbau {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    i: Vec<u32>,
}

impl Netzbau {
    /// a face of four corners round it, the UV in metres along its first edge and across
    fn flaeche(&mut self, e: [Vec3; 4], u0: f64) {
        let n = (e[1] - e[0]).cross(e[3] - e[0]).normalize_or_zero();
        let (l, h) = ((e[1] - e[0]).length(), (e[3] - e[0]).length());
        let o = self.p.len() as u32;
        for (q, uv) in e.iter().zip([[0.0, 0.0], [l, 0.0], [l, h], [0.0, h]]) {
            self.p.push([q.x as f32, q.y as f32, q.z as f32]);
            self.n.push([n.x as f32, n.y as f32, n.z as f32]);
            self.uv.push([(uv[0] + u0) as f32, (uv[1] + 0.37 * u0) as f32]);
        }
        self.i.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
    }

    fn hin(self, r: &mut Renderer, s: &mut Scene, stoff: MaterialId, ort: Vec3, weg: f32) -> gpu::Result<()> {
        if self.i.is_empty() {
            return Ok(());
        }
        let mesh = r.add_mesh(&MeshData { positions: &self.p, normals: &self.n, uvs: &self.uv, indices: &self.i })?;
        if weg > 0.0 {
            r.set_lods(mesh, &[Lod { mesh: None, below: weg }])?;
        }
        s.add(Instance { mesh, material: stoff, transform: Transform::at([ort.x, ort.y, ort.z]) })?;
        Ok(())
    }
}

fn aufgerundet(x: f64) -> i64 {
    let i = x as i64;
    if (i as f64) < x { i + 1 } else { i }
}

/// the sleepers and rails outside the town's cells (as content/welt/gleise.jfs lays them within)
fn gleise(r: &mut Renderer, s: &mut Scene, w: &Werk, schwelle: MaterialId, schiene: MaterialId) -> gpu::Result<()> {
    const STUECK: f64 = 48.0;
    let [nord, sued] = tal::PORTAL_Z.map(|p| p.0);
    for (von, bis) in [(nord - tal::PORTAL_TIEF - 0.5, -405.0), (tal::ZELLEN[0][3], sued + tal::PORTAL_TIEF + 0.5)] {
        let mut a = von;
        while a < bis - 0.01 {
            let b = if bis - a < 1.5 * STUECK { bis } else { a + STUECK };
            let (mx, my) = w.gleis(0.5 * (a + b));
            let ort = Vec3::new(mx, my, 0.5 * (a + b));
            let (mut holz, mut eisen) = (Netzbau::default(), Netzbau::default());
            for off in tal::GLEISE {
                // ---- the sleepers
                let (k0, k1) = (aufgerundet(a / 0.65), aufgerundet(b / 0.65));
                for k in k0..k1 {
                    let z = k as f64 * 0.65;
                    let (x, y) = w.gleis(z);
                    let (x1, _) = w.gleis(z + 1.0);
                    let hin = Vec3::new(x1 - x, 0.0, 1.0).normalize_or_zero();
                    let quer = Vec3::new(hin.z, 0.0, -hin.x);
                    let m = Vec3::new(x, y, z) + quer * off - ort;
                    let (l, h) = (quer * 1.3, hin * 0.13);
                    let auf = Vec3::new(0.0, 0.16, 0.0);
                    let e = [m - l - h, m + l - h, m + l + h, m - l + h];
                    let u = (k % 17) as f64 * 0.71;
                    holz.flaeche([e[3] + auf, e[2] + auf, e[1] + auf, e[0] + auf], u);
                    for i in 0..4 {
                        let (p, q) = (e[i], e[(i + 1) % 4]);
                        holz.flaeche([q, p, p + auf, q + auf], u + 0.3 * i as f64);
                    }
                }
                // ---- the rails: foot, web, head
                for seite in [-1.0, 1.0] {
                    let q = off + seite * (0.5 * 1.435 + 0.035);
                    const PROFIL: [[f64; 2]; 11] = [[-0.035, 0.16], [-0.035, 0.18], [-0.01, 0.18], [-0.01, 0.30], [-0.032, 0.30], [-0.032, 0.33], [0.032, 0.33], [0.032, 0.30], [0.01, 0.30], [0.01, 0.18], [0.035, 0.18]];
                    let n = ((b - a) / 8.0) as usize + 1;
                    let punkt = |i: usize, p: [f64; 2]| {
                        let z = a + (b - a) * i as f64 / n as f64;
                        let (x, y) = w.gleis(z);
                        let (x1, _) = w.gleis(z + 1.0);
                        let hin = Vec3::new(x1 - x, 0.0, 1.0).normalize_or_zero();
                        Vec3::new(x, y + p[1], z) + Vec3::new(hin.z, 0.0, -hin.x) * (q + p[0]) - ort
                    };
                    for i in 0..n {
                        for k in 0..PROFIL.len() - 1 {
                            eisen.flaeche([punkt(i + 1, PROFIL[k]), punkt(i, PROFIL[k]), punkt(i, PROFIL[k + 1]), punkt(i + 1, PROFIL[k + 1])], 0.0);
                        }
                    }
                }
            }
            holz.hin(r, s, schwelle, ort, 0.012)?;
            eisen.hin(r, s, schiene, ort, 0.008)?;
            a = b;
        }
    }
    Ok(())
}

/// what grows on the valley's ground: meadow grass, tall and short, two kinds of flowers, corn with poppies, roots, ferns in the woods
fn kraut_arten(r: &mut Renderer) -> gpu::Result<Vec<PlantKind>> {
    let stoff = |r: &mut Renderer, c: [f32; 3]| {
        let mut d = MaterialDesc::new(Material { roughness: 0.95, ..Material::color(c[0], c[1], c[2]) });
        d.double_sided = true;
        r.add_material_desc(&d)
    };
    let weiss = stoff(r, [1.0; 3])?;
    let (gelb, creme, rot, stiele) = (stoff(r, [0.88, 0.62, 0.05])?, stoff(r, [0.82, 0.80, 0.74])?, stoff(r, [0.72, 0.045, 0.02])?, stoff(r, [0.13, 0.19, 0.05])?);
    let mut out = Vec::new();
    // ---- short grass, everywhere on the meadows and the verges, thin in the woods
    let nah = kraut::halme(r, 16, 0.15, 0.24, 0.010, 3, 101)?;
    let weit = kraut::halme(r, 7, 0.17, 0.24, 0.028, 1, 102)?;
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 9.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 0.24);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.24, 1.0, 14.0, 110.0, 2.8);
    (a.layers, a.from, a.to) = ([1.0, 0.0, 0.10, 0.22], 0.10, 0.75);
    (a.size, a.sway, a.foot, a.soft) = ([0.65, 1.35], 0.13, 0.36, 0.65);
    (a.tints, a.through, a.ground, a.land, a.seed) = ([[0.165, 0.245, 0.080], [0.29, 0.335, 0.130]], 0.6, 0.92, 1.0, 211);
    out.push(a);
    // ---- the hay that is not cut yet: taller, in patches, with its panicles
    let nah = kraut::halme(r, 18, 0.22, 0.62, 0.009, 4, 103)?;
    let weit = kraut::halme(r, 8, 0.25, 0.62, 0.028, 2, 104)?;
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 12.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 0.62);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.52, 0.95, 18.0, 150.0, 2.4);
    (a.layers, a.from, a.to) = ([1.0, 0.0, 0.0, 0.0], 0.55, 0.95);
    (a.size, a.sway, a.foot, a.soft, a.patch, a.patches) = ([0.6, 1.2], 0.30, 0.42, 0.6, 26.0, 0.55);
    (a.tints, a.through, a.ground, a.land, a.seed) = ([[0.22, 0.28, 0.10], [0.44, 0.39, 0.20]], 0.6, 0.92, 1.0, 212);
    out.push(a);
    // ---- daisies and buttercups
    for (k, farbe, hoch, gross, blaetter) in [(0u32, creme, 0.34, 0.045, 7), (1, gelb, 0.30, 0.035, 5)] {
        let (kopf, stiel) = kraut::blueten(r, 6, 0.18, hoch, gross, blaetter, 107 + k as u64)?;
        let mut a = PlantKind::new(vec![PlantLevel::new(&[(kopf, farbe), (stiel, stiele)], 0.0)], hoch as f32);
        (a.spacing, a.density, a.full, a.reach, a.grow) = (0.62, 0.75, 20.0, 75.0, 1.9);
        (a.layers, a.from, a.to) = ([1.0, 0.0, 0.0, 0.0], 0.5, 0.95);
        (a.size, a.sway, a.foot, a.soft, a.patch, a.patches, a.seed) = ([0.75, 1.2], 0.18, 0.3, 0.7, 11.0, 0.34, 221 + k);
        (a.tints, a.through, a.ground, a.upright) = ([[0.9; 3], [1.0; 3]], 0.4, 0.7, 0.7);
        out.push(a);
    }
    // ---- corn: the ears over their straws
    let stroh = stoff(r, [0.92, 0.94, 0.80])?;
    let (an, hn) = kraut::korn(r, 13, 0.20, 1.12, 0.12, 0.011, 4, 111)?;
    let (am, hm) = kraut::korn(r, 7, 0.21, 1.12, 0.14, 0.020, 2, 112)?;
    let (af, _) = kraut::korn(r, 5, 0.24, 1.12, 0.20, 0.040, 2, 113)?;
    let hf = kraut::halme(r, 5, 0.24, 1.10, 0.06, 1, 114)?;
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(an, weiss), (hn, stroh)], 9.0), PlantLevel::new(&[(am, weiss), (hm, stroh)], 32.0), PlantLevel::new(&[(af, weiss), (hf, stroh)], 0.0)], 1.2);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.34, 1.0, 34.0, 240.0, 2.2);
    (a.layers, a.from, a.to) = ([0.0, 1.0, 0.0, 0.0], 0.45, 0.75);
    (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.82, 1.06], 0.22, 0.62, 0.45, 0.95);
    (a.tints, a.through, a.ground, a.land, a.lies, a.seed) = ([[0.47, 0.345, 0.135], [0.60, 0.455, 0.20]], 0.45, 0.95, 1.0, 0.9, 231);
    out.push(a);
    // ---- poppies among it
    let (kopf, stiel) = kraut::blueten(r, 4, 0.25, 1.05, 0.075, 4, 121)?;
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(kopf, rot), (stiel, stiele)], 0.0)], 1.05);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.95, 0.55, 40.0, 120.0, 1.9);
    (a.layers, a.from, a.to) = ([0.10, 1.0, 0.0, 0.0], 0.35, 0.8);
    (a.size, a.sway, a.foot, a.soft, a.patch, a.patches, a.seed) = ([0.8, 1.1], 0.24, 0.3, 0.6, 14.0, 0.20, 241);
    (a.tints, a.through, a.ground, a.upright) = ([[0.85; 3], [1.0; 3]], 0.5, 0.5, 0.95);
    out.push(a);
    // ---- roots and potatoes: broad leaves
    let nah = kraut::halme(r, 15, 0.17, 0.36, 0.085, 3, 131)?;
    let weit = kraut::halme(r, 7, 0.19, 0.34, 0.15, 1, 132)?;
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 16.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 0.36);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.46, 0.97, 34.0, 200.0, 2.0);
    (a.layers, a.from, a.to) = ([0.0, 0.0, 1.0, 0.0], 0.75, 0.95);
    (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.7, 1.2], 0.06, 0.55, 0.45, 0.8);
    (a.tints, a.through, a.ground, a.seed) = ([[0.115, 0.215, 0.075], [0.19, 0.30, 0.105]], 0.45, 0.8, 251);
    out.push(a);
    // ---- ferns under the trees
    let nah = kraut::halme(r, 9, 0.12, 0.62, 0.13, 4, 141)?;
    let weit = kraut::halme(r, 5, 0.12, 0.60, 0.20, 2, 142)?;
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 14.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 0.62);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (1.15, 0.75, 34.0, 110.0, 1.5);
    (a.layers, a.from, a.to) = ([0.0, 0.0, 0.0, 1.0], 0.6, 0.95);
    (a.size, a.sway, a.foot, a.soft, a.patch, a.patches, a.upright) = ([0.6, 1.25], 0.10, 0.45, 0.5, 19.0, 0.42, 0.6);
    (a.tints, a.through, a.ground, a.seed) = ([[0.12, 0.22, 0.065], [0.21, 0.31, 0.095]], 0.55, 0.6, 261);
    out.push(a);
    Ok(out)
}

impl Teile {
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt, t: &Arc<Tal>, q: &Quality) -> Result<Teile, String> {
        let t0 = plat::time_us();
        let mut uhr = Vec::new();
        let mut zeit = |was: &str| uhr.push(format!("{was} {:.2}", (plat::time_us() - t0) as f64 / 1e6));
        let mut v = Vorrat::default();
        (v.mindestens, v.verblassen) = (1024, true);
        let mut h = Holer { welt, v, r };
        // ---- the ground
        let mut stoffe = Vec::new();
        match h.modell("boden", &["boden wiese", "boden korn", "boden acker", "boden wald"])? {
            Some((doc, g)) if g.iter().all(|n| !n.is_empty()) => {
                for (n, x) in g.iter().zip(SCHICHTEN) {
                    // (its texture's own mean taken out: from afar it is the colour that is meant)
                    let roh = h.stoff(&doc, n[0].1, [1.0; 3])?;
                    let m = h.r.mean_color(roh);
                    if crate::flag("--tal-farben") {
                        crate::out(&format!("  {}: Mittel {m:.3?}, gemeint {:.3?}\n", x.0, x.2));
                    }
                    stoffe.push(h.stoff(&doc, n[0].1, core::array::from_fn(|k| (x.2[k] / m[k].max(0.01)).clamp(0.2, 4.0)))?);
                }
            }
            _ => {
                for x in SCHICHTEN {
                    stoffe.push(h.r.add_material(&Material { roughness: 0.95, ..Material::color(x.2[0], x.2[1], x.2[2]) }).map_err(fehler)?);
                }
            }
        }
        (h.v.mindestens, h.v.verblassen) = (512, false);
        let mut d = TerrainDesc::new(TerrainLayer::new(stoffe[0], SCHICHTEN[0].1));
        // (a metre between two samples: in the town's cells the ground goes down under what is built there to the metre)
        (d.spacing, d.levels) = (1.0, 8);
        for k in 1..4 {
            d.layers[k] = Some(TerrainLayer::new(stoffe[k], SCHICHTEN[k].1));
        }
        (d.sharpness, d.normals, d.triplanar, d.tints) = (0.16, true, false, true);
        s.set_terrain(Some(&d.for_class(q.class))).map_err(fehler)?;
        zeit("Boden");
        // ---- the roads, the ballast, the river; sleepers and rails; the tunnels' mouths
        const STOFFE: &[&str] = &["stoff kies", "stoff schotter", "stoff schwelle", "stoff schiene", "stoff flusswasser"];
        let mut baender = Vec::new();
        match h.modell("stoffe", STOFFE)? {
            Some((doc, g)) if g.iter().all(|n| !n.is_empty()) => {
                for n in &g {
                    baender.push(h.stoff(&doc, n[0].1, [1.0; 3])?);
                }
            }
            _ => {
                for c in [[0.42, 0.34, 0.24], [0.24, 0.23, 0.22], [0.10, 0.07, 0.05], [0.30, 0.28, 0.27], [0.05, 0.07, 0.06]] {
                    baender.push(h.r.add_material(&Material { roughness: 0.9, ..Material::color(c[0], c[1], c[2]) }).map_err(fehler)?);
                }
            }
        }
        baender[4] = flusswasser(h.r).map_err(fehler)?;
        for b in t.baender() {
            let k = match b.stoff {
                Bandstoff::Kies => 0,
                Bandstoff::Schotter => 1,
                Bandstoff::Fluss => 4,
            };
            band(h.r, s, &b, baender[k], KACHEL[k].1, if b.stoff == Bandstoff::Fluss { 6 } else { 30 }).map_err(fehler)?;
        }
        gleise(h.r, s, &t.werk, baender[2], baender[3]).map_err(fehler)?;
        if let Some((doc, g)) = h.modell("portal", &[])? {
            for p in &t.werk.portale {
                let gier = physics::math::atan2(p.hin * p.schraeg, p.hin);
                for &(mesh, k) in &g[0] {
                    let material = h.stoff(&doc, k, [1.0; 3])?;
                    h.r.set_far_caster(mesh, true).map_err(fehler)?;
                    s.add(Instance { mesh, material, transform: crate::fuhrpark::transform(&physics::Iso::new(Vec3::new(p.x, p.y, p.z), Quat::from_axis_angle(Vec3::Y, gier)), [1.0; 3]) }).map_err(fehler)?;
                }
            }
        }
        zeit("Wege, Bahn, Fluss");
        // ---- trees and bushes: per kind, model and colour its parts
        let ohne = crate::arg("--baeume").as_deref() == Some("aus");
        let namen: Vec<(String, [f32; 3])> = SORTEN.iter().flat_map(|so| (1..=MODELLE).map(move |k| (format!("{}{k}", so.name), so.dunkel))).chain((1..=2).map(|k| (format!("wald{k}"), WALDDUNKEL)))
            .chain(GESTELLT.iter().filter(|g| g.3 > 0.0).map(|g| (String::from(g.1), g.4))).collect();
        let mut bilder = if ohne { Vec::new() } else { fernbilder(welt, &namen) };
        let mut fernbild = |r: &mut Renderer, name: &str| -> Result<Option<MeshId>, String> {
            namen.iter().position(|n| n.0 == name).and_then(|k| bilder.get_mut(k)?.take()).map(|b| r.add_impostor_tinted(&b).map_err(fehler)).transpose()
        };
        zeit("Fernbilder");
        let mut sorten: Vec<Option<Vec<Vec<Netz>>>> = vec![None; Art::ALLE.len()];
        for so in SORTEN.iter().filter(|_| !ohne) {
            let mut modelle = Vec::new();
            for k in 1..=MODELLE {
                let name = format!("{}{k}", so.name);
                let Some((doc, g)) = h.modell(&name, BAUM)? else { break };
                let meshes: Vec<MeshId> = g[0].iter().map(|x| x.0).collect();
                h.stufen(&g)?;
                if let Some(imp) = fernbild(h.r, &name)? {
                    h.fern(&meshes, imp, so.fern)?;
                }
                for &m in &meshes {
                    h.r.set_far_caster(m, true).map_err(fehler)?;
                }
                let mut toene = Vec::new();
                for ton in so.toene {
                    let mut n = Netz::new();
                    for &(mesh, k) in &g[0] {
                        let holz = doc.materials[k].name.starts_with("rinde");
                        n.push((mesh, h.stoff(&doc, k, if holz { [1.0; 3] } else { *ton })?));
                    }
                    toene.push(n);
                }
                modelle.push(toene);
            }
            if !modelle.is_empty() {
                sorten[so.art as usize] = Some(modelle);
            }
        }
        for &(art, was, zahl, unter, _) in GESTELLT.iter().filter(|_| !ohne) {
            let mut modelle = Vec::new();
            for k in 0..zahl.max(1) {
                let name = if zahl == 0 { String::from(was) } else { format!("{was}{}", k + 1) };
                let Some((doc, g)) = h.modell(&name, &[])? else { break };
                let meshes: Vec<MeshId> = g[0].iter().map(|x| x.0).collect();
                match if unter > 0.0 { fernbild(h.r, &name)? } else { None } {
                    Some(imp) => h.fern(&meshes, imp, unter)?,
                    None => {
                        for &m in &meshes {
                            h.r.set_lods(m, &[Lod { mesh: None, below: if unter > 0.0 { WEG } else { 0.0008 } }]).map_err(fehler)?;
                        }
                    }
                }
                let mut n = Netz::new();
                for &(mesh, k) in &g[0] {
                    h.r.set_far_caster(mesh, true).map_err(fehler)?;
                    n.push((mesh, h.stoff(&doc, k, [1.0; 3])?));
                }
                modelle.push(vec![n]);
            }
            if !modelle.is_empty() {
                sorten[art as usize] = Some(modelle);
            }
        }
        // (the reeds: clumps of tall blades, brown heads on some)
        let mut schilf = Vec::new();
        for (k, c) in [[0.20, 0.25, 0.075], [0.27, 0.27, 0.10], [0.16, 0.22, 0.07]].into_iter().enumerate() {
            let mut d = MaterialDesc::new(Material { roughness: 0.9, ..Material::color(c[0], c[1], c[2]) });
            d.double_sided = true;
            let material = h.r.add_material_desc(&d).map_err(fehler)?;
            let mesh = kraut::halme(h.r, 34, 0.75, 2.2, 0.030, 4, 301 + k as u64).map_err(fehler)?;
            let grob = kraut::halme(h.r, 16, 0.80, 2.2, 0.075, 2, 311 + k as u64).map_err(fehler)?;
            h.r.set_lods(mesh, &[Lod { mesh: Some(grob), below: 0.10 }, Lod { mesh: None, below: 0.006 }]).map_err(fehler)?;
            schilf.push(vec![vec![(mesh, material)]]);
        }
        if !ohne {
            sorten[Art::Schilf as usize] = Some(schilf);
        }
        zeit("Modelle der Bäume");
        let mut zahl = 0usize;
        for b in t.gewaechse.iter().chain(&t.werk.doerfer()) {
            let Some(m) = &sorten[b.art as usize] else { continue };
            let toene = &m[aus(b.los, 1.0, m.len())];
            let n = &toene[aus(b.los, 37.0, toene.len())];
            let (g, hoch) = (b.gross as f32, (b.gross * (0.94 + 0.12 * aus(b.los, 211.0, 100) as f64 / 100.0)) as f32);
            let (sn, cs) = sincos(0.5 * b.gier);
            let transform = Transform { pos: [b.ort.x, b.ort.y, b.ort.z], rot: [0.0, sn as f32, 0.0, cs as f32], scale: [g, hoch, g] };
            for &(mesh, material) in n {
                s.add(Instance { mesh, material, transform }).map_err(fehler)?;
                zahl += 1;
            }
        }
        zeit("Bäume");
        // ---- the woods beyond, in pieces: far pictures alone
        let mut stuecke = Vec::new();
        for k in 1..=2 {
            let name = format!("wald{k}");
            if ohne || !welt.hat_modell(&format!("tal_{name}")) {
                continue;
            }
            if let Some(imp) = fernbild(h.r, &name)? {
                h.r.set_lods(imp, &[Lod { mesh: None, below: WEG }]).map_err(fehler)?;
                h.r.set_far_caster(imp, true).map_err(fehler)?;
                stuecke.push(imp);
            }
        }
        if !stuecke.is_empty() {
            let mut toene = Vec::new();
            for c in WALDTOENE {
                toene.push(h.r.add_material(&Material { roughness: 0.9, ..Material::color(c[0], c[1], c[2]) }).map_err(fehler)?);
            }
            for b in t.werk.waldstuecke() {
                // (firs in groups of their own, as in the valley)
                let tanne = game2_core::munster::rausch(b.ort.x, b.ort.z, 210.0, 510) > 0.58;
                let mesh = stuecke[(tanne as usize).min(stuecke.len() - 1)];
                let (sn, cs) = sincos(0.5 * b.gier);
                let g = b.gross as f32;
                s.add(Instance { mesh, material: toene[aus(b.los, 1.0, toene.len())], transform: Transform { pos: [b.ort.x, b.ort.y - 0.6, b.ort.z], rot: [0.0, sn as f32, 0.0, cs as f32], scale: [g, g * (0.9 + 0.2 * aus(b.los, 53.0, 100) as f32 / 100.0), g] } }).map_err(fehler)?;
                zahl += 1;
            }
        }
        zeit("Wald dahinter");
        // ---- what grows by itself on the ground
        if crate::arg("--pflanzen").as_deref() != Some("aus") {
            let arten = kraut_arten(h.r).map_err(fehler)?;
            s.set_plants(&arten).map_err(fehler)?;
            s.set_plant_share(q.plants).map_err(fehler)?;
            let maske: Vec<[u8; 2]> = t.kraut.iter().map(|&k| [k, 0]).collect();
            s.set_plant_mask(Some(&PlantMask::new([-HALB, -HALB], RASTER, N as u32, N as u32, &maske))).map_err(fehler)?;
        }
        zeit("Kraut");
        crate::out(&format!("  Tal: {} Gewächse, {zahl} Instanzen, {} Dreiecke in den Modellen, {:.1} MB Texturen; s: {}\n", t.gewaechse.len(), h.v.dreiecke, h.v.texel as f64 / 1e6, uhr.join(", ")));
        Ok(Teile { quelle: Quelle(t.clone()) })
    }

    /// after the camera is set, before the scene is prepared
    pub fn boden(&mut self, s: &mut Scene) -> gpu::Result<()> {
        s.update_terrain(&self.quelle).map(|_| ())
    }
}

/// how far the land's heights reach from the lowest to the highest (what the far shadows must hold)
pub fn hoehen(t: &Tal) -> [f64; 2] {
    let [a, b] = t.tiefste_hoechste();
    [a - 4.0, b + 34.0]
}
