// bild_munster -- (Munster) the training area in the heath in the scene (game2_core munster.rs says where everything is)
//
//   Stand     what a picture needs of it: the trees that fall, the targets, the earth that was moved, what blasts threw up and blackened
//   Teile     the ground (render3d's terrain: heather, grass, sand, earth by their weights), the slabs of concrete, the pool, the trees with
//             their levels and far pictures, the buildings, the targets; heather, grass and flowers as fields (kraut.rs); the clods and the
//             black places of the craters (bild_krater.rs)
//
// The models are baked apart from the town's (content/modelle_munster.txt, tools/munster.py); what is not there yet is drawn as a plain shape.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::{self, Brand, Brocken, Fall, Gelaende, HOF, PAD, PADS, PFLANZEN, RASTER, STRASSE_B};
use game2_core::spiel::{Spiel, DT};
use physics::math::{clamp, sincos, sqrt};
use physics::{Iso, Quat, Vec3};
use render3d::impostor::{bake, ImpostorPart};
use render3d::{Instance, InstanceId, Lod, Material, MaterialDesc, MaterialId, MeshData, MeshId, PlantKind, PlantLevel, Quality, Renderer, Scene, TerrainDesc, TerrainLayer, TerrainSource, TextureData};

use crate::fuhrpark::{transform, Gruppierung, Lader, Modell, Vorrat};
use crate::kraut::{self, Maske};
use crate::welt::Welt;

#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub gefallen: Vec<Fall>,
    /// where each target stands, how far it has folded
    pub scheiben: Vec<(Vec3, f64)>,
    pub erde: Arc<munster::Erde>,
    /// the clods in the air, the black places of the craters
    pub brocken: Vec<Brocken>,
    pub braende: Vec<Brand>,
    /// pallets, boxes, drums (bild_ladung.rs)
    pub ladung: Vec<crate::bild_ladung::Lage>,
    /// containers and flat racks (bild_container.rs)
    pub container: crate::bild_container::Stand,
    /// which of them the player has in his hands
    pub traegt: Option<usize>,
    /// the small drones that are set up, their open boxes (bild_drohnen.rs)
    pub drohnen: Vec<crate::bild_ladung::Lage>,
    /// hand grenades on their way (wurf.rs)
    pub wuerfe: Vec<crate::bild_ladung::Lage>,
    /// the infantry's range (bild_schiessbahn.rs)
    pub schiessbahn: crate::bild_schiessbahn::Stand,
    /// the practice mines, the clearing lines (bild_raeumen.rs)
    pub raeumen: crate::bild_raeumen::Stand,
    /// (the region) the flags of its barracks (bild_fahnen.rs)
    pub fahnen: crate::bild_fahnen::Stand,
    /// (the region) its trees that fell, the walls and things run over (land_boden.rs)
    pub land_faelle: Vec<game2_core::land_boden::Landfall>,
    pub land_liegt: alloc::sync::Arc<game2_core::land_boden::Liste>,
    /// lamps, signs that fell over: place, number, which way, since when
    pub land_faellt: Vec<(u16, u32, [f64; 2], f64)>,
    pub land_entkront: alloc::sync::Arc<crate::bild_land::stuempfe::Entkront>,
    /// its buildings that took damage (zerstoerung::Zerstoerung::bild)
    pub land_schaden: (u32, Arc<crate::bild_land::haeuser::kaputt::Karte>),
    /// what falls off them just now, at which moment; what came down (zerstoerung::Zerstoerung)
    /// rubble and craters (Zerstoerung::boden_bild)
    pub land_boden: (Arc<game2_core::zerstoerung::auflage::Auflage>, Arc<Vec<game2_core::zerstoerung::Krater>>),
    pub land_fallen: (Vec<game2_core::zerstoerung::Fallstueck>, f64),
    pub land_staub: Vec<game2_core::zerstoerung::Staub>,
    /// those one can go into now, their doors that are not shut
    pub land_betreten: crate::bild_land::haeuser::kaputt::Betreten,
    /// rails, posts, signs beside the roads
    pub land_rand: Arc<game2_core::land_boden::Rand>,
    /// (the region) the cars that were touched (bild_land/autos)
    pub autos: Vec<crate::bild_land::autos::Lage>,
    /// (water) what stirs it, the tick
    pub wasser: crate::bild_wasser::Stand,
    pub takt: u64,
    /// where the player walks (his feet; None: he does not)
    pub zu_fuss: Option<Vec3>,
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let Some(k) = &s.karte else { return Stand::default() };
        let (land_liegt, land_faellt) = k.land_boden.as_ref().map_or_else(Default::default, |b| b.umgelegt());
        Stand { land_entkront: k.land_boden.as_ref().map_or_else(Default::default, |l| l.entkront.clone()), land_boden: k.land_boden.as_ref().map_or_else(Default::default, |l| l.zerstoerung.boden_bild()), land_fallen: k.land_boden.as_ref().map_or_else(Default::default, |l| (l.zerstoerung.stuecke.clone(), l.zerstoerung.takt() as f64)), land_staub: k.land_boden.as_ref().map_or_else(Vec::new, |l| l.zerstoerung.staub.clone()), land_betreten: k.land_boden.as_ref().map_or_else(Vec::new, |l| l.betretene()), land_schaden: k.land_boden.as_ref().map_or_else(Default::default, |l| l.zerstoerung.bild()), autos: crate::bild_land::autos::stand(s), gefallen: k.gefallen.clone(), scheiben: k.scheiben.iter().map(|s| (s.ort, s.klappt)).collect(), erde: k.erde.clone(), brocken: k.brocken.clone(), braende: k.braende.clone(), ladung: crate::bild_ladung::stand(s), fahnen: crate::bild_fahnen::Stand::von(s), land_faelle: k.land_boden.as_ref().map_or(Vec::new(), |b| b.gefallen.clone()), land_liegt, land_faellt, land_rand: k.land_boden.as_ref().map_or_else(Default::default, |b| b.rand.clone()), container: crate::bild_container::Stand::von(s), traegt: s.drohnen.traegt, drohnen: crate::bild_drohnen::stand(s), wuerfe: crate::bild_ladung::wuerfe(s), schiessbahn: crate::bild_schiessbahn::Stand::von(s), raeumen: crate::bild_raeumen::Stand::von(s), wasser: crate::bild_wasser::Stand::von(s), takt: s.takt, zu_fuss: (s.modus == game2_core::spiel::Modus::ZuFuss && s.luft == 0).then_some(s.figur.position) }
    }

    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        let mut out = b.clone();
        out.land_fallen.1 -= 1.0 - k;
        crate::bild_land::haeuser::kaputt::zwischen(&a.land_betreten, &mut out.land_betreten, k as f32);
        for (x, y) in out.scheiben.iter_mut().zip(&a.scheiben) {
            *x = (y.0.lerp(x.0, k), y.1 + (x.1 - y.1) * k);
        }
        crate::bild_ladung::zwischen(&a.ladung, &mut out.ladung, k);
        crate::bild_container::Stand::zwischen(&a.container, &mut out.container, k);
        crate::bild_land::autos::zwischen(&a.autos, &mut out.autos, k);
        crate::bild_ladung::zwischen(&a.wuerfe, &mut out.wuerfe, k);
        crate::bild_ladung::zwischen(&a.drohnen, &mut out.drohnen, k);
        out.schiessbahn = crate::bild_schiessbahn::Stand::zwischen(&a.schiessbahn, &b.schiessbahn, k);
        crate::bild_raeumen::Stand::zwischen(&a.raeumen, &mut out.raeumen, k);
        // (a clod a part of a tick back on its way)
        let t = DT * (1.0 - k);
        for x in out.brocken.iter_mut() {
            x.ort = x.ort - x.v * t - Vec3::new(0.0, 4.905 * t * t, 0.0);
            x.seit -= t;
        }
        out
    }
}

/// the ground as the renderer asks for it
struct Quelle(Arc<Gelaende>, Arc<munster::Erde>);

impl TerrainSource for Quelle {
    fn samples(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, heights: &mut [f32], weights: &mut [[u8; 4]]) {
        let s = 1i64 << level;
        for j in 0..h as i64 {
            for i in 0..w as i64 {
                let n = (j * w as i64 + i) as usize;
                let (x, z) = ((x0 + i) * s, (z0 + j) * s);
                (heights[n], weights[n]) = self.0.bild(x, z);
                // (what was dug away or heaped up: bare earth)
                let m = (munster::N as i64 - 1) / 2;
                if self.1.stand > 0 && (-m..=m).contains(&x) && (-m..=m).contains(&z) {
                    let d = self.1.an((x + m) as usize, (z + m) as usize);
                    if d != 0.0 {
                        heights[n] += d;
                        let k = (d.abs() * 6.0).min(1.0);
                        for (a, b) in weights[n].iter_mut().zip([0.0, 0.0, 110.0, 145.0]) {
                            *a = (*a as f32 + (b - *a as f32) * k) as u8;
                        }
                    }
                }
            }
        }
    }
}

pub(crate) type Netz = Vec<(MeshId, MaterialId)>;

/// the dry grass a little warmer and greener than it was made
const STROH: [f32; 3] = [0.94, 0.93, 0.80];
const BAUM_FERN: f32 = 0.16;

struct Baumbild {
    inst: Vec<InstanceId>,
    ort: Vec3,
    gier: f64,
    gross: f32,
}

pub struct Teile {
    quelle: Quelle,
    baeume: Vec<Baumbild>,
    /// which of them the last picture had lying, how far
    gefallen: usize,
    scheiben: Vec<[Vec<InstanceId>; 3]>,
    /// where heather and grass grow (render3d's plants)
    maske: Maske,
    /// what vehicles, men and shells pressed flat (spuren.rs); the eye of this picture, how wide a pixel is at a distance of one
    spuren: crate::spuren::Spuren,
    blick: (Vec3, f64),
    /// ((water) under the links of a floating bridge the reeds lie flat)
    ponton: crate::ponton_spuren::Spuren,
    flugplatz: crate::bild_flugplatz::Teile,
    weite: Option<crate::bild_weite::Weite>,
    /// (the region) the land between the two airfields
    land: Option<(crate::bild_land::Teile, crate::bild_land::Quelle)>,
    ost: bool,
    /// squares of the land come in at once (a script's run, pictures)
    pub sofort: bool,
    krater: crate::bild_krater::Krater,
    ladung: crate::bild_ladung::Teile,
    container: crate::bild_container::Teile,
    wuerfe: crate::bild_ladung::Teile,
    drohnen: crate::bild_ladung::Teile,
    schiessbahn: crate::bild_schiessbahn::Teile,
    raeumen: crate::bild_raeumen::Teile,
    fahnen: Option<crate::bild_fahnen::Teile>,
    /// (water) and the tick of the last picture
    wasser: crate::bild_wasser::Teile,
    takt: u64,
    /// the loads whose platforms have pressed down what grew under them
    lasten: Vec<u32>,
}

fn fehler(x: gpu::GpuError) -> String {
    format!("Munster: {x}")
}

/// a body turned about y: rings of [radius, height]
fn drehteil(profil: &[[f64; 2]], n: usize, farbe: f32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let (mut p, mut q, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (k, r) in profil.iter().enumerate() {
        let (a, b) = (profil[k.saturating_sub(1)], profil[(k + 1).min(profil.len() - 1)]);
        let (dr, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = sqrt(dr * dr + dy * dy).max(1e-9);
        for i in 0..=n {
            let (s, c) = sincos(i as f64 * core::f64::consts::TAU / n as f64);
            p.push([(r[0] * c) as f32, r[1] as f32, (r[0] * s) as f32]);
            q.push([(c * dy / l) as f32, (-dr / l) as f32, (s * dy / l) as f32]);
            uv.push([farbe, 0.5]);
        }
    }
    let e = n as u32 + 1;
    for k in 0..profil.len() as u32 - 1 {
        for i in 0..n as u32 {
            let a = k * e + i;
            ix.extend([a, a + e, a + 1, a + 1, a + e, a + e + 1]);
        }
    }
    (p, q, uv, ix)
}

/// a plain shape for a model that is not baked: a trunk with a crown, a box
fn ersatz(r: &mut Renderer, name: &str) -> gpu::Result<Netz> {
    let mut stoff = |c: [f32; 3]| r.add_material(&Material { roughness: 0.95, ..Material::color(c[0], c[1], c[2]) });
    let (gruen, holz, grau, lila, stroh) = (stoff([0.05, 0.09, 0.045])?, stoff([0.16, 0.10, 0.07])?, stoff([0.42, 0.41, 0.38])?, stoff([0.22, 0.07, 0.16])?, stoff([0.36, 0.30, 0.15])?);
    let mut dreh = |profil: &[[f64; 2]], n: usize| {
        let (p, q, uv, ix) = drehteil(profil, n, 0.5);
        r.add_mesh(&MeshData { positions: &p, normals: &q, uvs: &uv, indices: &ix })
    };
    Ok(match name {
        "kiefer" => vec![(dreh(&[[0.22, -0.3], [0.16, 10.0], [0.0, 14.0]], 7)?, holz), (dreh(&[[0.0, 9.5], [2.6, 10.5], [2.9, 12.0], [1.6, 14.5], [0.0, 16.0]], 9)?, gruen)],
        "birke" => vec![(dreh(&[[0.14, -0.3], [0.08, 9.0], [0.0, 11.0]], 7)?, grau), (dreh(&[[0.0, 3.0], [1.8, 5.0], [1.9, 8.0], [0.0, 12.0]], 9)?, gruen)],
        "wacholder" => vec![(dreh(&[[0.5, -0.1], [0.6, 1.0], [0.4, 2.2], [0.0, 3.2]], 8)?, gruen)],
        "heide" => vec![(dreh(&[[0.9, -0.05], [0.8, 0.22], [0.0, 0.38]], 7)?, lila)],
        // (nothing where the fence is not baked)
        "zaun" => Vec::new(),
        "gras" => vec![(dreh(&[[0.5, -0.05], [0.35, 0.25], [0.0, 0.42]], 6)?, stroh)],
        _ => vec![(dreh(&[[2.0, 0.0], [2.0, 2.0], [0.0, 2.4]], 4)?, grau)],
    })
}

/// the models of the map as they are asked for
struct Holer<'a> {
    welt: &'a Welt,
    v: Vorrat,
    r: &'a mut Renderer,
}

impl Holer<'_> {
    fn gruppen(&mut self, name: &str, gruppen: &'static [&'static str]) -> Result<Option<Vec<Netz>>, String> {
        self.gruppen_getoent(name, gruppen, &|_| [1.0; 3])
    }

    /// a model cut into `n` pieces: which one a part belongs to is told by its name
    fn stuecke(&mut self, name: &str, n: usize, wohin: impl Fn(&str) -> usize + Send + Sync + 'static) -> Result<Option<Vec<Netz>>, String> {
        let voll = format!("munster_{name}");
        if !self.welt.hat_munster(&voll) {
            return Ok(None);
        }
        let g: Gruppierung = Arc::new(move |t: &str| Some(format!("{}", wohin(t))));
        let mut l = Lader::neu(vec![(self.welt.munster_ordner(&voll), Some(g))]);
        let Some(f) = l.naechstes()? else { return Ok(None) };
        crate::fuhrpark::platz(self.r, 1, 1).map_err(|x| format!("{voll}: {x}"))?;
        let m = Modell::neu(self.r, &mut self.v, &f)?;
        let mut out = vec![Netz::new(); n];
        for x in &m.gruppen {
            let Some(k) = x.name.parse::<usize>().ok().filter(|k| *k < n) else { continue };
            for &(mesh, s) in &x.teile {
                out[k].push((mesh, self.v.stoff(self.r, &f.doc.materials[s], [1.0; 3]).map_err(fehler)?));
            }
        }
        Ok(Some(out))
    }

    /// the same with a colour on each material (by its name)
    fn gruppen_getoent(&mut self, name: &str, gruppen: &'static [&'static str], ton: &dyn Fn(&str) -> [f32; 3]) -> Result<Option<Vec<Netz>>, String> {
        let voll = format!("munster_{name}");
        if !self.welt.hat_munster(&voll) {
            return Ok(None);
        }
        let g: Gruppierung = Arc::new(move |n: &str| if gruppen.is_empty() { Some(String::from("alles")) } else { gruppen.iter().find(|g| n.starts_with(**g)).map(|g| String::from(*g)) });
        let mut l = Lader::neu(vec![(self.welt.munster_ordner(&voll), Some(g))]);
        let Some(f) = l.naechstes()? else { return Ok(None) };
        crate::fuhrpark::platz(self.r, 1, 1).map_err(|x| format!("{voll}: {x}"))?;
        let m = Modell::neu(self.r, &mut self.v, &f)?;
        let mut out = Vec::new();
        for g in if gruppen.is_empty() { &["alles"][..] } else { gruppen } {
            let mut n = Netz::new();
            for x in m.gruppen.iter().filter(|x| x.name == *g) {
                for &(mesh, k) in &x.teile {
                    n.push((mesh, self.v.stoff(self.r, &f.doc.materials[k], ton(&f.doc.materials[k].name)).map_err(fehler)?));
                }
            }
            out.push(n);
        }
        Ok(Some(out))
    }

    /// a model in one piece, its plain shape where it is not baked
    fn ganz(&mut self, name: &str) -> Result<Netz, String> {
        match self.gruppen(name, &[])? {
            Some(mut v) => Ok(v.remove(0)),
            None => ersatz(self.r, name).map_err(fehler),
        }
    }

    /// name, name1, name2 ...: the variants there are (none: the plain shape)
    fn varianten(&mut self, name: &str, ton: [f32; 3]) -> Result<Vec<Netz>, String> {
        let mut v = Vec::new();
        for k in 0..6 {
            let n = if k == 0 { String::from(name) } else { format!("{name}{k}") };
            if let Some(mut g) = self.gruppen_getoent(&n, &[], &|_| ton)? {
                v.push(g.remove(0));
            }
        }
        if v.is_empty() && !name.ends_with("_fern") {
            v.push(ersatz(self.r, name).map_err(fehler)?);
        }
        Ok(v)
    }

    /// a tree: its parts with their coarser levels (Modell::neu made them), far away the pictures of all of it
    fn baum(&mut self, name: &str) -> Result<Vec<Netz>, String> {
        let mut v = Vec::new();
        for k in 0..6 {
            let n = if k == 0 { format!("munster_{name}") } else { format!("munster_{name}{k}") };
            if !self.welt.hat_munster(&n) {
                continue;
            }
            let netz = self.ganz(n.trim_start_matches("munster_"))?;
            let ordner = self.welt.munster_ordner(&n);
            if let Some(imp) = fern_lesen(&ordner).or_else(|| fern_rechnen(&ordner, name)).filter(|_| name != "zaun") {
                let imp = self.r.add_impostor(&imp).map_err(fehler)?;
                self.fern(&netz, imp)?;
            }
            v.push(netz);
        }
        if v.is_empty() {
            v.push(ersatz(self.r, name).map_err(fehler)?);
        }
        Ok(v)
    }

    /// the far picture takes a tree's place: it belongs to its largest part, the others end there
    fn fern(&mut self, netz: &Netz, imp: MeshId) -> Result<(), String> {
        let radius = |r: &Renderer, m: MeshId| r.cull_sphere(m).map_or(0.0, |x| x.1);
        let Some(krone) = netz.iter().map(|n| n.0).max_by(|a, b| radius(self.r, *a).total_cmp(&radius(self.r, *b))) else { return Ok(()) };
        let mut gross = 1.0;
        for (erst, (mesh, _)) in core::iter::once((true, &(krone, netz[0].1))).chain(netz.iter().filter(|n| n.0 != krone).map(|n| (false, n))) {
            let alt: Vec<Lod> = self.r.lods(*mesh).to_vec();
            let setzen = |r: &mut Renderer, unter: f32| {
                let mut neu: Vec<Lod> = alt.iter().filter(|l| l.mesh.is_some() && l.below > unter * 1.05).cloned().collect();
                neu.push(Lod { mesh: erst.then_some(imp), below: unter });
                if erst {
                    neu.push(Lod { mesh: None, below: 0.0035 });
                }
                r.set_lods(*mesh, &neu).map_err(fehler)
            };
            if erst {
                setzen(self.r, BAUM_FERN)?;
                gross = radius(self.r, *mesh).max(1e-6);
            } else {
                // (at the same distance, a little later: they overlap rather than leave a gap)
                let k = radius(self.r, *mesh) / gross;
                setzen(self.r, (0.92 * BAUM_FERN as f64 * k) as f32)?;
            }
        }
        Ok(())
    }
}

/// the far pictures of a tree, worked out from its model
fn fern_rechnen(ordner: &str, name: &str) -> Option<render3d::impostor::ImpostorBake> {
    let doc = gltf::load(&plat::read_file(&format!("{ordner}/model.glb"))?, &mut |_| None, &gltf::Limits::DEFAULT).ok()?;
    // (the far picture has no shade of its own in it: darker by what the crown shades itself near by)
    let dunkel = match name {
        n if n.starts_with("kiefer") => [0.34, 0.40, 0.36],
        n if n.starts_with("birke") => [0.50, 0.55, 0.50],
        _ => [0.55; 3],
    };
    fernbild(&doc, dunkel)
}

const FERN: &str = "fern.bin";

/// game2 --modell-fertig munster_kiefer1: a tree's far pictures worked out once and written beside its model
pub fn fern_schreiben(ordner: &str, name: &str) -> Result<usize, String> {
    let b = fern_rechnen(ordner, name.trim_start_matches("munster_")).ok_or_else(|| format!("{name}: kein Fernbild"))?;
    let mut o: Vec<u8> = Vec::new();
    for v in [b.frames, b.size] {
        o.extend(v.to_le_bytes());
    }
    for v in b.center.iter().chain([&b.radius]) {
        o.extend(v.to_le_bytes());
    }
    o.extend(&b.albedo);
    o.extend(&b.normal);
    if plat::write_file(&format!("{ordner}/{FERN}"), &o) { Ok(o.len()) } else { Err(format!("{ordner}: lässt sich nicht schreiben")) }
}

fn fern_lesen(ordner: &str) -> Option<render3d::impostor::ImpostorBake> {
    let b = plat::read_file(&format!("{ordner}/{FERN}"))?;
    let u = |k: usize| b.get(k..k + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let f = |k: usize| u(k).map(f32::from_bits);
    let (frames, size) = (u(0)?, u(4)?);
    let n = (frames as usize).checked_mul(size as usize)?.checked_pow(2)?.checked_mul(4)?;
    if b.len() != 24 + 2 * n {
        return None;
    }
    Some(render3d::impostor::ImpostorBake { frames, size, center: [f(8)?, f(12)?, f(16)?], radius: f(20)?, albedo: b[24..24 + n].to_vec(), normal: b[24 + n..].to_vec() })
}

/// the far pictures of a model
pub(crate) fn fernbild(doc: &gltf::Document, dunkel: [f32; 3]) -> Option<render3d::impostor::ImpostorBake> {
    let mut parts: Vec<ImpostorPart> = Vec::new();
    for p in doc.meshes.iter().flat_map(|m| &m.primitives) {
        let mat = p.material.and_then(|k| doc.materials.get(k));
        let tex = mat.and_then(|x| x.base_color_texture).and_then(|t| doc.textures.get(t.texture)).and_then(|t| t.image).and_then(|i| doc.images.get(i));
        parts.push(ImpostorPart {
            positions: &p.positions,
            normals: &p.normals,
            uvs: &p.uvs,
            indices: &p.indices,
            base_color: mat.map_or([1.0; 4], |x| { let c = x.base_color_factor; [c[0] * dunkel[0], c[1] * dunkel[1], c[2] * dunkel[2], c[3]] }),
            texture: tex.filter(|i| !i.rgba.is_empty()).map(|i| TextureData { width: i.width, height: i.height, rgba: &i.rgba, srgb: true, nearest: true }),
            alpha_cutoff: mat.filter(|x| x.alpha_mode == gltf::AlphaMode::Mask).map(|x| x.alpha_cutoff),
        });
    }
    bake(&parts, 8, 96)
}

/// the slabs of concrete: the roads as bands over the ground, the vehicle park as one plate
fn beton(r: &mut Renderer, s: &mut Scene, g: &Gelaende, stoff: MaterialId, pads: bool) -> gpu::Result<()> {
    let mut lege = |p: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, ix: Vec<u32>, ort: Vec3| -> gpu::Result<()> {
        let mut n = vec![Vec3::ZERO; p.len()];
        for t in ix.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(p[i as usize]));
            let w = (b - a).cross(c - a);
            for &i in t {
                n[i as usize] += w;
            }
        }
        let n: Vec<[f32; 3]> = n.into_iter().map(|v| { let v = v.normalize_or_zero(); [v.x as f32, v.y as f32, v.z as f32] }).collect();
        let mesh = r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &uv, indices: &ix })?;
        s.add(Instance { mesh, material: stoff, transform: transform(&Iso::at(ort), [1.0; 3]) })?;
        Ok(())
    };
    for linie in &g.beton {
        // (points every 2 m along it)
        let mut q: Vec<[f64; 2]> = vec![linie[0]];
        for w in linie.windows(2) {
            let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let l = sqrt(dx * dx + dz * dz);
            let n = (l / 2.0) as usize + 1;
            for i in 1..=n {
                let t = i as f64 / n as f64;
                q.push([w[0][0] + dx * t, w[0][1] + dz * t]);
            }
        }
        // pieces of 100 points: each a mesh about its own middle
        let mut weg = 0.0;
        for k in (0..q.len() - 1).step_by(100) {
            let ende = (k + 100).min(q.len() - 1);
            let m = q[(k + ende) / 2];
            let ort = Vec3::new(m[0], 0.0, m[1]);
            let (mut p, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new());
            for i in k..=ende {
                let (a, b) = (q[i.saturating_sub(1)], q[(i + 1).min(q.len() - 1)]);
                let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
                let l = sqrt(dx * dx + dz * dz).max(1e-9);
                let quer = [-dz / l, dx / l];
                if i > k {
                    weg += sqrt((q[i][0] - q[i - 1][0]) * (q[i][0] - q[i - 1][0]) + (q[i][1] - q[i - 1][1]) * (q[i][1] - q[i - 1][1]));
                }
                // (its two edges go down into the ground)
                for (v, tief) in [(-STRASSE_B - 0.06, 0.16), (-STRASSE_B, 0.0), (0.0, 0.0), (STRASSE_B, 0.0), (STRASSE_B + 0.06, 0.16)] {
                    let (x, z) = (q[i][0] + quer[0] * v, q[i][1] + quer[1] * v);
                    p.push([(x - ort.x) as f32, (g.hoehe(x, z) + 0.004 - tief) as f32, (z - ort.z) as f32]);
                    uv.push([((v + STRASSE_B) / 4.0) as f32, (weg / 4.0) as f32]);
                }
                if i > k {
                    let o = 5 * (i - k) as u32;
                    for j in 0..4 {
                        let (a, b, c, d) = (o - 5 + j, o - 4 + j, o + j, o + 1 + j);
                        ix.extend([a, b, c, b, d, c]);
                    }
                }
            }
            lege(p, uv, ix, ort)?;
        }
    }
    // (water: the paved bank, its ramps, the places before the ditch's crossings)
    for q in game2_core::fluss::platten() {
        let (p, uv, ix, ort) = crate::bild_wasser::platte(g, q);
        lege(p, uv, ix, ort)?;
    }
    let mut platte = |x0: f64, z0: f64, x1: f64, z1: f64| {
        let ort = Vec3::new(0.5 * (x0 + x1), 0.0, 0.5 * (z0 + z1));
        let y = g.hoehe(ort.x, ort.z) as f32;
        // (four slabs at a time, each four turned or mirrored by its place: no crack comes back in rows)
        let (mut p, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new());
        let (hx, hz) = (0.5 * (x1 - x0), 0.5 * (z1 - z0));
        let (nx, nz) = ((2.0 * hx / 4.0 + 0.999) as i64, (2.0 * hz / 4.0 + 0.999) as i64);
        for k in 0..nz {
            for i in 0..nx {
                let wurf = (munster::rausch(i as f64 + 0.5, k as f64 + 0.5, 1.0, 77) * 4096.0) as u32;
                let o = p.len() as u32;
                for (a, b) in [(0.0f64, 0.0f64), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    let (x, z) = ((4.0 * (i as f64 + a)).min(2.0 * hx), (4.0 * (k as f64 + b)).min(2.0 * hz));
                    let (mut u, mut v) = (x / 4.0 - i as f64, z / 4.0 - k as f64);
                    if wurf & 1 != 0 {
                        (u, v) = (v, u);
                    }
                    if wurf & 2 != 0 {
                        u = 1.0 - u;
                    }
                    if wurf & 4 != 0 {
                        v = 1.0 - v;
                    }
                    p.push([(x - hx) as f32, y, (z - hz) as f32]);
                    uv.push([u as f32, v as f32]);
                }
                ix.extend([o, o + 2, o + 1, o, o + 3, o + 2]);
            }
        }
        lege(p, uv, ix, ort)
    };
    platte(HOF[0], HOF[1], HOF[2], HOF[3])?;
    if pads {
        for p in PADS {
            platte(p[0] - PAD, p[1] - PAD, p[0] + PAD, p[1] + PAD)?;
        }
    }
    Ok(())
}

/// (the region) how much the windows of its places shine at a time of day
/// a lamp in a room (candela, before bild_rauch.rs takes the long exposure of the evening into account)
const LAMPE: f32 = 14.0;

/// the light of a lamp in a room
pub fn lampenlicht(p: [f64; 3]) -> render3d::Light {
    render3d::Light::point(p, [1.0, 0.74, 0.46], LAMPE, Some(6.5))
}

pub fn fensterlicht(zeit: crate::luft::Tageszeit) -> f32 {
    match zeit { crate::luft::Tageszeit::Daemmerung => 0.055, crate::luft::Tageszeit::Nacht => 0.085, crate::luft::Tageszeit::Abend => 0.10, _ => 0.0 }
}

impl Teile {
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt, g: &Arc<Gelaende>, q: &Quality) -> Result<Teile, String> {
        let t0 = plat::time_us();
        let mut uhr = Vec::new();
        let mut zeit = |was: &str| uhr.push(format!("{was} {:.1}", (plat::time_us() - t0) as f64 / 1e6));
        let mut v = Vorrat::default();
        v.mindestens = 1024;
        let mut h = Holer { welt, v, r };
        // (the region: what is put in from here on stands at both airfields)
        let vorher = if g.land.is_some() { s.instances().map(|x| x.0.slot).collect() } else { alloc::collections::BTreeSet::new() };
        // ---- the ground
        // (lighter than they are: from afar the ground alone stands for what grows on it)
        let ton = |n: &str| match n {
            "boden_heide" => [2.25, 2.05, 2.5],
            "boden_gras" => [1.95, 2.2, 2.8],
            "boden_sand" => [1.45; 3],
            "boden_erde" => [0.85, 1.05, 0.95],
            _ => [1.0; 3],
        };
        h.v.verblassen = true;
        let schichten = h.gruppen_getoent("boden", &["boden heide", "boden gras", "boden sand", "boden erde", "boden beton"], &ton)?;
        (h.v.mindestens, h.v.verblassen) = (512, false);
        let stoffe: Vec<MaterialId> = match schichten.filter(|g| g.iter().all(|n| !n.is_empty())) {
            Some(g) => g.iter().map(|n| n[0].1).collect(),
            None => {
                let mut v = Vec::new();
                for c in [[0.20, 0.11, 0.15], [0.26, 0.25, 0.11], [0.52, 0.44, 0.30], [0.12, 0.09, 0.06], [0.44, 0.43, 0.40]] {
                    v.push(h.r.add_material(&Material { roughness: 0.95, ..Material::color(c[0], c[1], c[2]) }).map_err(fehler)?);
                }
                v
            }
        };
        let mut d = TerrainDesc::new(TerrainLayer::new(stoffe[0], 6.0));
        d.spacing = RASTER;
        d.levels = 7;
        for k in 1..4 {
            d.layers[k] = Some(TerrainLayer::new(stoffe[k], [0.0, 4.0, 4.0, 4.0][k]));
        }
        (d.sharpness, d.normals, d.triplanar) = (0.16, true, false);
        // (from a jet far outside the map it is still there)
        d.levels += 1;
        // (over a region from high up: to where the haze takes it)
        if g.land.is_some() {
            d.levels = 10;
        }
        s.set_terrain(Some(&d.for_class(q.class))).map_err(fehler)?;
        // ---- the concrete, the pads
        let pad = h.gruppen("hpad", &[])?;
        beton(h.r, s, g, stoffe[4], pad.is_none()).map_err(fehler)?;
        // ---- the streets of the barracks (bild_kaserne.rs)
        h.v.verblassen = true;
        let belag = h.gruppen("belag", &crate::bild_kaserne::TEILE)?.filter(|g| g.iter().all(|n| !n.is_empty()));
        h.v.verblassen = false;
        crate::bild_kaserne::neu(h.r, s, stoffe[4], belag.map(|g| g.iter().map(|n| n[0].1).collect())).map_err(fehler)?;
        let stelle = |s: &mut Scene, n: &Netz, i: &Iso, gross: f32| -> Result<Vec<InstanceId>, String> {
            n.iter().map(|&(mesh, material)| s.add(Instance { mesh, material, transform: transform(i, [gross; 3]) }).map_err(fehler)).collect()
        };
        if let Some(n) = pad {
            for p in PADS {
                stelle(s, &n[0], &Iso::at(g.ort(p[0], p[1]) - Vec3::new(0.0, munster::PLATTE, 0.0)), 1.0)?;
            }
        }
        // ---- (water) the river, the ditch and the pool
        s.set_water(Some(&crate::bild_wasser::karte(g, q.class))).map_err(fehler)?;
        zeit("Wasser");
        // ---- the far shadows
        // (what throws its shadow as far as one sees: the woods, the houses; the ground does by itself.  The land is drawn with fewer
        // points far away, its shadows' maps then say a little less than the ground does: FarShadows::bias)
        let [tief, hoch] = g.tiefste_hoechste();
        // (a region goes higher: its hills, its towers)
        let [tief, hoch] = g.land.map_or([tief, hoch], |l| l.0.feld.v.iter().fold([tief, hoch], |a, v| [a[0].min(*v as f64), a[1].max(*v as f64 + 60.0)]));
        s.set_far_shadows(crate::szene::ferne_schatten(tief - 4.0, hoch + 32.0, q).as_ref()).map_err(fehler)?;
        zeit("Boden");
        // ---- the land as far as a jet sees it, the airfield
        let weite = if g.land.is_none() { Some(crate::bild_weite::neu(h.r, s, g).map_err(fehler)?) } else { None };
        let flugplatz = crate::bild_flugplatz::neu(h.r, s, stoffe[4]).map_err(fehler)?;
        zeit("weites Land");
        crate::ledger::art(h.r, "Boden, Flugplatz, weites Land");
        // ---- the trees
        // (in the region the airfields' pines, birches and junipers are the same as all round them: bild_land/baeume)
        let mut landbaeume = match g.land {
            Some(_) => Some(crate::bild_land::wald::waldung::baeume(h.r).map_err(fehler)?),
            None => None,
        };
        // (each kind's variants, how large they are against the size the map gives)
        let mut kinder: Vec<Vec<(Netz, f64)>> = Vec::new();
        for (name, _, hoch) in PFLANZEN {
            if let Some(v) = landbaeume.as_ref().and_then(|b| b.vom_platz(name, hoch as f32)) {
                kinder.push(v.into_iter().map(|(n, k)| (n, k as f64)).collect());
                continue;
            }
            let arten = h.baum(name)?;
            for &(mesh, _) in arten.iter().flatten() {
                h.r.set_far_caster(mesh, true).map_err(fehler)?;
            }
            kinder.push(arten.into_iter().map(|n| (n, 1.0)).collect());
        }
        let mut baeume = Vec::with_capacity(g.baeume.len());
        for (k, b) in g.baeume.iter().chain(&g.ferne).enumerate() {
            let arten = &kinder[b.art as usize];
            let (n, mal) = &arten[(k * 7 + (b.gier * 10.0) as usize) % arten.len()];
            let gross = (b.gross * mal) as f32;
            let inst = stelle(s, n, &Iso::new(b.ort, Quat::from_axis_angle(Vec3::Y, b.gier)), gross)?;
            if k < g.baeume.len() {
                baeume.push(Baumbild { inst, ort: b.ort, gier: b.gier, gross });
            }
        }
        zeit("Bäume");
        crate::ledger::art(h.r, "Pflanzen");
        // ---- what men built (each kind once; the boards of the lanes with their numbers)
        let mut haeuser: Vec<(String, Netz)> = Vec::new();
        let mut bahn = 0;
        for b in &g.bauten {
            // (the drones fly: bild_drohnen.rs)
            if b.art.starts_with("drohne") {
                continue;
            }
            let mut name = String::from(b.art);
            if b.art == "bahnschild" {
                bahn += 1;
                name = format!("bahnschild{bahn}");
            }
            let k = match haeuser.iter().position(|x| x.0 == name) {
                Some(k) => k,
                None => {
                    let n = h.ganz(&name)?;
                    for &(mesh, _) in &n {
                        h.r.set_far_caster(mesh, true).map_err(fehler)?;
                    }
                    haeuser.push((name, n));
                    haeuser.len() - 1
                }
            };
            stelle(s, &haeuser[k].1, &Iso::new(b.ort, Quat::from_axis_angle(Vec3::Y, b.gier)), 1.0)?;
        }
        // ---- what lies in the armoury's shelter (the hand weapons: bild_handwaffe.rs)
        let ausgabe = game2_core::waffenausgabe::lage(g);
        for &(name, [x, y, z], grad) in game2_core::waffenausgabe::GERAET {
            if let Some(n) = h.gruppen(name, &[])? {
                stelle(s, &n[0], &ausgabe.mul(&Iso::new(Vec3::new(x, y, z), Quat::from_axis_angle(Vec3::Y, grad.to_radians()))), 1.0)?;
            }
        }
        // ---- the targets: the foot, the board, under the moving ones the trolley on its rails
        let mut arten = Vec::new();
        for n in ["scheibe_panzer", "scheibe_seite", "scheibe_rund", "scheibe_lkw"] {
            let g = h.gruppen(n, &["fuss", "klapp"])?;
            arten.push(match g {
                Some(g) => g,
                None => vec![Vec::new(), ersatz(h.r, n).map_err(fehler)?],
            });
        }
        let (wagen, schiene) = (h.gruppen("laufwagen", &[])?, h.gruppen("schiene", &[])?);
        let mut scheiben = Vec::new();
        // (a game's targets stand where a new game's do: the same list)
        for (art, ort, fahrt) in munster::scheiben(g) {
            let mut x = [Vec::new(), Vec::new(), Vec::new()];
            for k in 0..2 {
                x[k] = stelle(s, &arten[art as usize][k], &Iso::at(ort), 1.0)?;
            }
            if let Some([a, b, _]) = fahrt {
                if let Some(w) = &wagen {
                    x[2] = stelle(s, &w[0], &Iso::at(ort), 1.0)?;
                }
                if let Some(n) = &schiene {
                    let mut q = a - 5.0;
                    while q < b + 5.0 {
                        stelle(s, &n[0], &Iso::at(g.ort(q + 5.0, ort.z)), 1.0)?;
                        q += 10.0;
                    }
                }
            }
            scheiben.push(x);
        }
        // ---- the infantry's range
        let mut modelle = Vec::new();
        for n in crate::bild_schiessbahn::MODELLE {
            modelle.push(h.gruppen(n, &["fuss", "klapp"])?);
        }
        let gleis = h.gruppen("schiessschiene", &[])?.map(|mut g| g.remove(0));
        let schiessbahn = crate::bild_schiessbahn::Teile::neu(h.r, s, g, modelle, gleis).map_err(fehler)?;
        zeit("Bauten");
        crate::ledger::art(h.r, "Bauten und Dinge");
        // ---- (the region) all of it once more for the airfield in the east, then the land between them
        let mut land = match g.land.zip(landbaeume.take()) {
            Some((l, landbaeume)) => {
                let n = crate::bild_land::verdoppeln(s, &vorher).map_err(fehler)?;
                let jung = crate::bild_land::vorwald::Vorwald::neu(s, g, &kinder).map_err(fehler)?;
                crate::out(&format!("  der Platz im Osten: {n} Dinge; {} junge Bäume am Waldrand\n", jung.zahl()));
                let mut t = crate::bild_land::Teile::neu(h.r, s, g, l, q.class, landbaeume).map_err(fehler)?;
                t.vorwald = Some(jung);
                let getroffen = t.getroffen();
                Some((t, crate::bild_land::Quelle { g: g.clone(), erde: Arc::default(), land: l, getroffen }))
            }
            None => None,
        };
        zeit("Landstrich");
        crate::ledger::art(h.r, "Landstrich");
        // ---- heather, grass and flowers as fields, as dense as the GPU can
        let maske = Maske::neu(g);
        let krater = crate::bild_krater::Krater::neu(h.r).map_err(fehler)?;
        // ---- what a forklift lifts
        let mut arten = Vec::new();
        for x in &game2_core::ladung::SORTEN {
            arten.push(match h.gruppen(x.datei, &[])? {
                Some(mut g) => g.remove(0),
                None => crate::bild_ladung::ersatz(h.r, x.halb).map_err(fehler)?,
            });
        }
        let ladung = crate::bild_ladung::Teile::neu(arten);
        let container = crate::bild_container::Teile::neu(crate::bild_container::Modelle::neu(|n, halb| match h.gruppen(n, &[])? {
            Some(mut g) => Ok(g.remove(0)),
            None => crate::bild_ladung::ersatz(h.r, halb).map_err(fehler),
        })?);
        let mut arten = Vec::new();
        for x in &game2_core::wurf::WUERFE {
            arten.push(match h.gruppen(&alloc::format!("munster_{}", x.datei), &[])? {
                Some(mut g) => g.remove(0),
                None => crate::bild_ladung::ersatz(h.r, x.halb).map_err(fehler)?,
            });
        }
        let wuerfe = crate::bild_ladung::Teile::neu(arten);
        let mut arten = Vec::new();
        let modelle = game2_core::drohnenflug::Modell::alle()?;
        let mut fliegt = Vec::new();
        for (a, m) in game2_core::drohnenflug::ARTEN.iter().zip(&modelle) {
            // (the stand, the drone, each joint that moves, its loads: the TB2's four bombs)
            let n = 2 + m.bewegte().count() + m.lasten;
            let mut st = match h.stuecke(a.bau, n, crate::bild_drohnen::wohin(m))? {
                Some(st) => st,
                None => {
                    let mut st = vec![Netz::new(); n];
                    st[0] = crate::bild_ladung::ersatz(h.r, Vec3::new(0.4, 0.2, 0.3)).map_err(fehler)?;
                    st
                }
            };
            for &(mesh, _) in st.iter().take(2).flatten() {
                h.r.set_far_caster(mesh, true).map_err(fehler)?;
            }
            fliegt.extend(st.drain(1..));
            arten.append(&mut st);
        }
        for n in crate::bild_drohnen::kisten() {
            arten.push(match h.gruppen(&n, &[])? {
                Some(mut g) => g.remove(0),
                None => crate::bild_ladung::ersatz(h.r, Vec3::new(0.4, 0.2, 0.3)).map_err(fehler)?,
            });
        }
        arten.append(&mut fliegt);
        let drohnen = crate::bild_ladung::Teile::neu(arten);
        let mine = h.gruppen("raeummine", &[])?.map(|mut g| g.remove(0));
        let raeumen = crate::bild_raeumen::Teile::neu(h.r, mine).map_err(fehler)?;
        let fahnen = if g.land.is_some() { Some(crate::bild_fahnen::Teile::neu(h.r).map_err(fehler)?) } else { None };
        let spuren = crate::spuren::Spuren::neu(s, &game2_core::bauart::Bauart::mit_zivilen()?).map_err(fehler)?;
        crate::ledger::art(h.r, "Bauten und Dinge");
        // (`--pflanzen aus`: none, for comparisons)
        if q.plants > 0.0 && crate::arg("--pflanzen").as_deref() != Some("aus") {
            match &mut land {
                Some((t, _)) => t.krauten(h.r).map_err(fehler)?,
                None => s.set_plants(&kraut_arten(&mut h)?).map_err(fehler)?,
            }
            s.set_plant_share(q.plants).map_err(fehler)?;
            maske.anfangs(s).map_err(fehler)?;
        }
        zeit("Kraut");
        crate::ledger::art(h.r, "Pflanzen");
        crate::out(&format!("  Munster: {} Bäume, {} dahinter, {} Dreiecke in den Modellen, {:.1} MB Texturen; s: {}\n", g.baeume.len(), g.ferne.len(), h.v.dreiecke, h.v.texel as f64 / 1e6, uhr.join(", ")));
        Ok(Teile { quelle: Quelle(g.clone(), Arc::default()), baeume, gefallen: 0, scheiben, flugplatz, weite, land, ost: false, sofort: false, maske, spuren, blick: (Vec3::ZERO, 0.001), ponton: crate::ponton_spuren::Spuren::neu()?, krater, ladung, container, wuerfe, drohnen, schiessbahn, raeumen, fahnen, wasser: Default::default(), takt: 0, lasten: Vec::new() })
    }

    /// (the region) the lamps that burn in its buildings about the eye, as lights
    pub fn lampen(&self, auge: Vec3, zeit: crate::luft::Tageszeit) -> Vec<render3d::Light> {
        let Some((l, _)) = self.land.as_ref().filter(|_| fensterlicht(zeit) > 0.0) else { return Vec::new() };
        l.lampen(auge).into_iter().map(lampenlicht).collect()
    }

    /// (the region) the windows of its places by the time of day
    pub fn abend(&mut self, r: &mut Renderer, zeit: crate::luft::Tageszeit) -> gpu::Result<()> {
        match &mut self.land {
            Some((t, _)) => t.abend(r, fensterlicht(zeit)),
            None => Ok(()),
        }
    }

    /// (the region; for the measurements) how much was put up so far
    pub fn land_hinauf(&self) -> usize {
        self.land.as_ref().map_or(0, |l| l.0.hinauf())
    }

    /// (the region) Teile::kaputte_fehlen
    pub fn kaputte_fehlen(&self, auge: Vec3, umkreis: f64) -> usize {
        self.land.as_ref().map_or(0, |l| l.0.kaputte_fehlen(auge, umkreis))
    }

    pub fn land_wartet(&self) -> usize {
        self.land.as_ref().map_or(0, |l| l.0.wartet())
    }

    /// (the region; for the measurements)
    pub fn land_zeiten(&self) -> Option<[u64; 10]> {
        self.land.as_ref().map(|l| l.0.zeiten)
    }

    pub fn land_fehlt(&self) -> Option<crate::t_laden::Fehlt> {
        self.land.as_ref().map(|l| l.0.fehlt())
    }

    /// (the region) the lamps of the cars somebody drives
    pub fn autolichter(&mut self, st: &[crate::bild_land::autos::Lage], auge: Vec3, dunkel: f32) -> Vec<render3d::Light> {
        self.land.as_mut().map(|l| l.0.autolichter(st, auge, dunkel)).unwrap_or_default()
    }

    pub fn autos_zeigen(&self, r: &mut Renderer, wie: f32) -> gpu::Result<()> {
        self.land.as_ref().map_or(Ok(()), |l| l.0.autos_zeigen(r, wie))
    }

    pub fn autos_stand(&self) -> Option<String> {
        self.land.as_ref().map(|l| l.0.autos_stand())
    }

    pub fn land_stand(&self) -> Option<String> {
        self.land.as_ref().map(|l| format!("{}; {}", l.0.stand(), self.spuren.stand()))
    }

    /// after the camera is set, before the scene is prepared
    pub fn boden(&mut self, s: &mut Scene) -> gpu::Result<()> {
        if let Some((_, q)) = &mut self.land {
            if q.erde.stand != self.quelle.1.stand {
                q.erde = self.quelle.1.clone();
            }
            return s.update_terrain(&*q).map(|_| ());
        }
        s.update_terrain(&self.quelle).map(|_| ())
    }

    /// what grows lies flat where the vehicles drove (and stays so), where somebody walked, where a shell burst (spuren.rs); after setzen
    pub fn spuren(&mut self, s: &mut Scene, g: &crate::bild_panzer::Gefechtsbild, st: &Stand) -> gpu::Result<()> {
        self.ponton.tick(&mut self.maske, g);
        self.maske.nachsenden(s)?;
        // (a drop platform presses down what grows under it)
        for a in g.abwuerfe.iter().filter(|a| a.ladung.plattform && a.phase == game2_core::fallschirm::Phase::Liegt) {
            if self.lasten.contains(&a.nr) {
                continue;
            }
            let l = a.ladung.halb.z;
            self.lasten.push(a.nr);
            self.spuren.druecken(a.platte.transform_point(Vec3::new(0.0, 0.0, -l)), a.platte.transform_point(Vec3::new(0.0, 0.0, l)), a.ladung.halb.x, false);
        }
        for b in st.braende.iter().filter(|b| b.liegt && !b.beton) {
            self.spuren.loch(b.nr, b.ort, b.r);
        }
        let fahrzeuge: Vec<(usize, Iso, bool)> = g.panzer.iter().map(|p| (p.art, p.lage, p.luft)).collect();
        for (o, r, hin) in self.spuren.fahren(&self.quelle.0, &fahrzeuge) {
            if let Some((t, _)) = &mut self.land {
                t.ueberfahren(s, o.x, o.z, r, hin)?;
            }
        }
        let leute: Vec<Option<Vec3>> = core::iter::once(st.zu_fuss).chain(g.leute.iter().map(|l| Some(l.2.ort))).collect();
        self.spuren.gehen(&self.quelle.0, &leute, st.takt as f64 * DT);
        let (auge, pixel) = self.blick;
        let hoch = (auge.y - self.quelle.0.hoehe(auge.x, auge.z)).max(1.0);
        self.spuren.setzen(s, auge, hoch, pixel, self.sofort)
    }

    /// `hin`: which way the eye looks, `pixel`: how wide a pixel is at a distance of one
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, st: &Stand, auge: Vec3, hin: Vec3, pixel: f64) -> gpu::Result<()> {
        self.blick = (auge, pixel);
        // (a new game: what was rolled flat stands again)
        if st.takt < self.takt {
            self.spuren.leeren(s);
            self.lasten.clear();
            if let Some((t, _)) = &mut self.land {
                t.aufrichten(s)?;
            }
        }
        self.flugplatz.setzen(s, auge)?;
        if let Some(w) = &mut self.weite {
            w.setzen(s, auge)?;
        }
        if let Some((t, _)) = &mut self.land {
            crate::stoppuhr::runde("m.weite");
            t.setzen(r, s, auge, hin, pixel, self.sofort, &st.land_faelle)?;
            crate::stoppuhr::runde("m.land");
            // (what grows on the airfields' ground: the one mask lies over the nearer of them)
            let ost = game2_core::flugplatz::platz(auge.x) > 0.0;
            if ost != self.ost {
                self.ost = ost;
                if !s.plants().is_empty() {
                    self.maske.anfangs_bei(s, if ost { game2_core::flugplatz::OST } else { 0.0 })?;
                }
            }
        }
        crate::stoppuhr::runde("m.maske");
        self.ladung.setzen(s, &st.ladung)?;
        self.container.setzen(s, &st.container)?;
        // (a container presses down what grows under it: nothing comes up through its floor)
        for (l, h) in self.container.aufgesetzt(|x, z| self.quelle.0.hoehe(x, z)) {
            for k in 0..=(2.0 * h.z) as usize {
                for x in [-h.x, 0.0, h.x] {
                    let o = l.transform_point(Vec3::new(x, 0.0, (k as f64 - h.z).min(h.z)));
                    self.maske.setzen(o.x, o.z, 0.85, |q| *q = [q[0].min(40), 255]);
                }
            }
            self.maske.nachsenden(s)?;
            // (out in the land there is no mask)
            if l.pos.x.abs().max(l.pos.z.abs()) > munster::HALB {
                self.spuren.druecken(l.transform_point(Vec3::new(0.0, 0.0, -h.z)), l.transform_point(Vec3::new(0.0, 0.0, h.z)), h.x, true);
            }
        }
        self.wuerfe.setzen(s, &st.wuerfe)?;
        self.drohnen.setzen(s, &st.drohnen)?;
        self.schiessbahn.setzen(r, s, &st.schiessbahn)?;
        self.raeumen.setzen(s, &st.raeumen)?;
        if let Some(f) = &mut self.fahnen {
            f.setzen(s, &st.fahnen, st.takt, auge)?;
        }
        crate::stoppuhr::runde("m.dinge");
        if let Some((l, _)) = &mut self.land {
            l.gefallen(s, &st.land_faelle, &st.land_liegt, &st.land_faellt)?;
            l.entkront(r, s, &st.land_entkront, &st.land_faelle)?;
            crate::stoppuhr::runde("m.gefallen");
            l.truemmer(&st.land_schaden, &st.land_betreten, &st.land_boden);
            l.fallen(r, s, &st.land_fallen, auge)?;
            crate::stoppuhr::runde("m.truemmer");
            l.rand(&st.land_rand);
            l.autos(r, s, &st.autos, auge, false)?;
            crate::stoppuhr::runde("m.autos");
            l.schaukeln(s, auge, st.takt as f64 * DT)?;
            crate::stoppuhr::runde("m.boote");
        }
        self.wasser.setzen(s, &st.wasser, st.takt, self.takt)?;

        self.takt = st.takt;
        // ---- the earth that was moved: the ground there anew, nothing grows on it, a black place on it is laid again
        if st.erde.stand != self.quelle.1.stand {
            let alt = if st.erde.stand < self.quelle.1.stand { 0 } else { self.quelle.1.stand };
            let vorher = core::mem::replace(&mut self.quelle.1, st.erde.clone());
            let m = (munster::N as f64 - 1.0) / 2.0;
            let ort = |i: u16| (i as f64 - m) * RASTER;
            // (what changed since the last picture; after a new game, or when more changed than the spur keeps: all that is not as it was)
            let orte = (alt > 0).then(|| st.erde.seit(alt)).flatten().unwrap_or_else(|| {
                let mut o = vorher.alle();
                o.extend(st.erde.alle());
                o
            });
            // (the ground anew block by block: two craters far apart are not one large rectangle)
            let mut bloecke: Vec<(u16, u16)> = orte.iter().map(|&(i, k)| (i / 32, k / 32)).collect();
            bloecke.sort_unstable();
            bloecke.dedup();
            for (bi, bk) in bloecke {
                let (x0, z0) = (ort(bi * 32), ort(bk * 32));
                s.invalidate_terrain([x0 - 2.0 * RASTER, z0 - 2.0 * RASTER], [x0 + 33.0 * RASTER, z0 + 33.0 * RASTER]);
            }
            // (nothing grows where it is dug out or deep under earth; through a thin layer it does, thinner)
            for &(i, k) in &orte {
                let d = st.erde.an(i as usize, k as usize).abs() as f64;
                let bleibt = (255.0 * (1.0 - munster::stufe(0.03, 0.15, d))) as u8;
                if bleibt < 250 {
                    self.maske.setzen(ort(i), ort(k), if d > 0.15 { 1.3 } else { 0.71 }, |q| q[0] = q[0].min(bleibt));
                }
            }
            self.maske.nachsenden(s)?;
            // (in the region the land's map lies over the ground's layers: what was dug is bare there by its track)
            if self.land.is_some() {
                for &(i, k) in orte.iter().filter(|o| st.erde.an(o.0 as usize, o.1 as usize).abs() > 0.06) {
                    self.spuren.graben((i, k), ort(i), ort(k));
                }
            }
            self.krater.geaendert(&orte);
        }
        self.krater.setzen(r, s, &self.quelle.0, &self.quelle.1, &st.brocken, &st.braende)?;
        // ---- the trees that fall: over their foot, faster and faster, a little rebound
        let alt = self.gefallen.min(st.gefallen.len());
        for (k, f) in st.gefallen.iter().enumerate() {
            if k < alt && f.seit > 4.0 {
                continue;
            }
            let b = &self.baeume[f.baum];
            let t = f.seit;
            let u = clamp(t / 1.5, 0.0, 1.0);
            let w = if t < 1.5 { 86.0 * u * u * u } else { 86.0 - 5.0 * physics::math::sin(clamp((t - 1.5) / 0.45, 0.0, 1.0) * core::f64::consts::PI) };
            let achse = Vec3::Y.cross(Vec3::new(f.hin[0], 0.0, f.hin[1])).normalize_or_zero();
            let i = Iso::new(b.ort + Vec3::new(0.0, 0.12 * u, 0.0), Quat::from_axis_angle(achse, w * core::f64::consts::PI / 180.0).mul(Quat::from_axis_angle(Vec3::Y, b.gier)));
            for &id in &b.inst {
                s.set_transform(id, &transform(&i, [b.gross; 3]))?;
            }
        }
        // (a new game: they stand again)
        if st.gefallen.is_empty() && self.gefallen > 0 {
            for b in &self.baeume {
                for &id in &b.inst {
                    s.set_transform(id, &transform(&Iso::new(b.ort, Quat::from_axis_angle(Vec3::Y, b.gier)), [b.gross; 3]))?;
                }
            }
        }
        self.gefallen = st.gefallen.len();
        // ---- the targets
        for (x, &(ort, klappt)) in self.scheiben.iter().zip(&st.scheiben) {
            let auf = if x[2].is_empty() { Vec3::ZERO } else { Vec3::new(0.0, 0.5, 0.0) };
            let kipp = Quat::from_axis_angle(Vec3::X, -klappt * 86.0 * core::f64::consts::PI / 180.0);
            for (ids, i) in [(&x[0], Iso::at(ort + auf)), (&x[1], Iso::new(ort + auf, kipp)), (&x[2], Iso::at(ort))] {
                for &id in ids {
                    s.set_transform(id, &transform(&i, [1.0; 3]))?;
                }
            }
        }
        Ok(())
    }
}

/// what grows on the heath: the heather in cushions as it was modelled (near with its spikes, far the cushions alone), dry grass the same way,
/// small tufts and flowers between them
fn kraut_arten(h: &mut Holer) -> Result<Vec<PlantKind>, String> {
    let (heide, heide_fern) = (h.varianten("heide", [1.0; 3])?, h.varianten("heide_fern", [1.0; 3])?);
    let (gras, gras_fern) = (h.varianten("gras", STROH)?, h.varianten("gras_fern", STROH)?);
    let stufe = |n: &Netz, bis: f32| PlantLevel::new(&n[..n.len().min(2)], bis);
    // (a mesh's coarser levels: Modell::neu made them)
    let grob = |r: &Renderer, (mesh, stoff): (MeshId, MaterialId), k: usize| (r.lods(mesh).iter().filter_map(|l| l.mesh).nth(k).unwrap_or(mesh), stoff);
    let mut out = Vec::new();
    for (k, n) in heide.iter().enumerate().take(2) {
        let mut l = vec![stufe(n, 11.0)];
        // (far away the cushions alone, coarser and coarser)
        if let Some(f) = heide_fern.get(k) {
            l.push(stufe(f, 62.0));
            l.push(PlantLevel::new(&[grob(h.r, f[0], 0)], 120.0));
            l.push(PlantLevel::new(&[grob(h.r, f[0], 1)], 0.0));
        }
        let mut a = PlantKind::new(l, 0.48);
        (a.spacing, a.density, a.full, a.reach, a.grow) = (2.2, 1.0, 65.0, 320.0, 2.0);
        (a.layers, a.from, a.to) = ([1.0, 0.0, 0.0, 0.0], 0.22, 0.48);
        (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.85, 1.2], 0.10, 0.25, 0.45, 0.1);
        (a.tints, a.through, a.ground, a.shadow, a.seed) = ([[1.22, 1.36, 1.30], [1.42, 1.50, 1.28]], 0.25, 0.9, Some(1), 11 + k as u32);
        out.push(a);
    }
    if let Some(n) = gras.first() {
        let mut l = vec![stufe(n, 10.0)];
        if let Some(f) = gras_fern.first() {
            l.push(stufe(f, 70.0));
            l.push(PlantLevel::new(&[grob(h.r, f[0], 0)], 0.0));
        }
        let mut a = PlantKind::new(l, 0.5);
        (a.spacing, a.density, a.full, a.reach, a.grow) = (1.9, 0.95, 55.0, 260.0, 1.9);
        (a.layers, a.from, a.to) = ([0.0, 1.0, 0.0, 0.35], 0.15, 0.6);
        (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.75, 1.2], 0.22, 0.26, 0.5, 0.3);
        a.tints = [[1.16, 1.28, 1.32], [1.58, 1.62, 1.74]];
        (a.patch, a.patches, a.ground, a.shadow, a.seed) = (13.0, 0.8, 0.9, Some(1), 31);
        out.push(a);
    }
    // ---- made here: tufts, flowers
    let mut stoff = |c: [f32; 3]| -> Result<MaterialId, String> {
        let mut d = MaterialDesc::new(Material { roughness: 0.95, ..Material::color(c[0], c[1], c[2]) });
        d.double_sided = true;
        h.r.add_material_desc(&d).map_err(fehler)
    };
    let (gruen, gelb, weiss, stiele, halm) = (stoff([1.0; 3])?, stoff([0.90, 0.62, 0.04])?, stoff([0.80, 0.78, 0.70])?, stoff([0.16, 0.19, 0.06])?, stoff([0.19, 0.26, 0.10])?);
    let nah = kraut::halme(h.r, 14, 0.15, 0.32, 0.011, 3, 1).map_err(fehler)?;
    let weit = kraut::halme(h.r, 7, 0.16, 0.32, 0.026, 1, 2).map_err(fehler)?;
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, gruen)], 9.0), PlantLevel::new(&[(weit, gruen)], 0.0)], 0.34);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.27, 0.95, 13.0, 110.0, 2.6);
    (a.layers, a.from, a.to) = ([0.10, 1.0, 0.25, 0.30], 0.12, 0.8);
    (a.size, a.sway, a.foot, a.soft) = ([0.6, 1.25], 0.16, 0.55, 0.6);
    (a.tints, a.through, a.ground, a.seed) = ([[0.155, 0.185, 0.060], [0.34, 0.29, 0.12]], 0.5, 0.9, 51);
    out.push(a);
    // (young heather: single spikes in the gaps)
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, gruen)], 9.0), PlantLevel::new(&[(weit, gruen)], 0.0)], 0.34);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.42, 0.9, 14.0, 100.0, 2.4);
    (a.layers, a.from, a.to) = ([1.0, 0.0, 0.0, 0.0], 0.10, 0.45);
    (a.size, a.sway, a.foot, a.soft) = ([0.55, 1.1], 0.12, 0.6, 0.5);
    (a.tints, a.through, a.ground, a.seed) = ([[0.36, 0.14, 0.24], [0.52, 0.24, 0.36]], 0.35, 0.9, 61);
    out.push(a);
    // ((water) reeds: in stands along the river's edge, a foot deep in it up to a foot above it; not on the walls of a ditch)
    let (nah, weit) = (kraut::schilf(h.r, 9, 0.30, 2.1, true, 3).map_err(fehler)?, kraut::schilf(h.r, 5, 0.32, 2.1, false, 4).map_err(fehler)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, gruen)], 24.0), PlantLevel::new(&[(weit, gruen)], 0.0)], 2.2);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.42, 0.95, 60.0, 420.0, 2.4);
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], -1.0, 0.0, 0.9);
    a.near = 1.3;
    a.heights = [(game2_core::fluss::SPIEGEL - 0.36) as f32, (game2_core::fluss::SPIEGEL + 0.34) as f32];
    (a.size, a.sway, a.foot, a.soft, a.upright, a.lies) = ([0.62, 1.1], 0.55, 0.55, 0.25, 1.0, 0.9);
    (a.patch, a.patches, a.through, a.ground, a.shadow, a.seed) = (26.0, 0.62, 0.45, 0.35, Some(1), 71);
    a.tints = [[0.100, 0.150, 0.045], [0.235, 0.225, 0.095]];
    out.push(a);
    // (made elsewhere, content/vorlagen_munster.txt, where it is baked)
    let gebaut = |h: &mut Holer, name: &str| -> Result<Option<Netz>, String> { if h.welt.hat_munster(&format!("munster_{name}")) { Ok(Some(h.ganz(name)?)) } else { Ok(None) } };
    // (the floor of the wood, where it is baked: ferns and herbs in patches, where the ground is a wood's)
    if let (Some(n), Some(f)) = (gebaut(h, "waldboden")?, gebaut(h, "waldboden_fern")?) {
        let mut a = PlantKind::new(vec![stufe(&n, 14.0), stufe(&f, 0.0)], 0.7);
        (a.spacing, a.density, a.full, a.reach, a.grow) = (2.3, 0.9, 40.0, 170.0, 1.7);
        // (not on the bare earth of the open heath: there the heather and the sand between count against it)
        (a.layers, a.from, a.to) = ([-1.5, -0.4, -1.0, 1.0], 0.45, 0.70);
        (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.7, 1.15], 0.12, 0.45, 0.72, 0.4);
        (a.patch, a.patches, a.through, a.ground, a.seed) = (19.0, 0.55, 0.45, 0.7, 81);
        a.tints = [[0.80, 0.86, 0.80], [1.25, 1.14, 1.15]];
        out.push(a);
    }
    // (with the wood's floor, which makes eight, the flowers are one kind, each between yellow and white, on as much of the land and as close as both were)
    let eine = out.len() + 2 > 8;
    for (k, farbe) in [(0u32, gelb), (1, weiss)].into_iter().take(if eine { 1 } else { 2 }) {
        let (kopf, stiel) = kraut::blueten(h.r, 5, 0.14, 0.36, 0.05, 5, 7 + k as u64).map_err(fehler)?;
        let (farbe, stiele) = if eine { (gruen, halm) } else { (farbe, stiele) };
        let mut a = PlantKind::new(vec![PlantLevel::new(&[(kopf, farbe), (stiel, stiele)], 0.0)], 0.36);
        (a.spacing, a.density, a.full, a.reach, a.grow) = (if eine { 0.75 } else { 0.8 }, 0.7, 18.0, 60.0, 1.8);
        (a.layers, a.from, a.to) = ([0.4, 1.0, 0.1, 0.1], 0.15, 0.8);
        (a.size, a.sway, a.foot, a.soft, a.patch, a.patches, a.seed) = ([0.7, 1.15], 0.18, 0.3, 0.7, 7.0, if eine { 0.5 } else { 0.28 }, if eine { 72 } else { 71 + k });
        (a.tints, a.through, a.ground) = (if eine { [[0.90, 0.62, 0.04], [0.80, 0.78, 0.70]] } else { [[0.95, 0.95, 0.95], [1.0, 1.0, 1.0]] }, 0.4, 0.8);
        out.push(a);
    }
    Ok(out)
}
