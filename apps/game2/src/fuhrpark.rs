// fuhrpark -- (wave 5) the vehicles' models on the GPU: a glTF document of content/modelle.txt with its hundred parts made into a few
// meshes, as many as move by themselves
//
//   Vorrat     the materials and textures the models share: every script takes them from the same palette, so a name is a material
//              whatever document it comes from; textures go up at the size a vehicle needs (TEXEL; the bake has 1024)
//   Modell     a document's groups: what moves together (a wheel set, a gate, the body) by the names of its parts, each group one mesh
//              per material in the model's frame, with levels of detail (lib/geom's simplify) and not drawn at all when it is a few
//              pixels.  A skinned figure is bent into its file's pose on the CPU once (a driver: he sits as he sits)
//   Lader      reads the models' files beside each other on threads, no more than a few at once.  ((foundation round) their textures lie
//              beside them ready for the GPU, welt::bild_in: of a texture of 1024 texels only the levels up go that a vehicle needs.  A
//              world baked without them has them as PNGs in the file, a figure's a good hundred MB once they are decoded)
//   Haut       a skinned document that moves (the horse): its parts merged by material, its skeleton; tier() makes one of it
//   Gefaehrt   a model's instances in the scene; setzen puts each group where it is, weg() takes them out of sight

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game_render3d::{skin_bones, SkinnedFigure, SkinnedPart};
use physics::{Iso, Quat, Vec3};
use rt::sync::SpinLock;
use render3d::{Instance, InstanceId, Lod, Material, MaterialDesc, MaterialId, MeshData, MeshId, Renderer, Scene, SkinData, TextureData, TextureRef, Transform};

/// the textures' edge: materials that cover much of a vehicle, and the rest
const TEXEL: u32 = 512;
const TEXEL_KLEIN: u32 = 256;
const GROSS: [&str; 8] = ["bahn_rot", "bahn_hell", "eiche_hell", "lack_farbe", "fell", "wagenholz", "wagenbrett", "eiche"];

/// the levels of detail: the share of a group's triangles, the largest error (m), shown below this share of the view's height
const STUFEN: [(f64, f64, f32); 2] = [(0.30, 0.006, 0.28), (0.07, 0.03, 0.085)];
/// a group is not drawn below this share of the view's height (at 1080 lines about 5 pixels)
const WEG: f32 = 0.005;

/// (experiment) a model or a material of a tank, by its name
fn ist_panzer(name: &str) -> bool {
    game2_core::bauart::Art::ALLE.iter().any(|a| name.strip_prefix(a.datei()).is_some_and(|r| r.is_empty() || r.starts_with('_')))
}

/// a material by its name and its tint
struct Stoff {
    name: String,
    tint: [f32; 3],
    id: MaterialId,
}

#[derive(Default)]
pub struct Vorrat {
    stoffe: Vec<Stoff>,
    /// a material's textures by its name: base colour, normals, roughness and occlusion
    texturen: Vec<(String, [Option<TextureRef>; 4])>,
    /// no texture smaller than this (the ground of Munster)
    pub mindestens: u32,
    /// the textures lose their pattern with the distance: what repeats every few metres shows as a weave from the air
    pub verblassen: bool,
    /// bytes of the textures put up, triangles of the meshes at full detail (the measurement)
    pub texel: u64,
    pub dreiecke: u64,
}

/// an image at half the size until its edge is at most n (the mean of four texels)
fn kleiner(img: &gltf::Image, n: u32) -> (u32, u32, Vec<u8>) {
    let (mut w, mut h, mut p) = (img.width, img.height, img.rgba.clone());
    while w > n && h > n && w % 2 == 0 && h % 2 == 0 {
        let (w2, h2) = (w / 2, h / 2);
        let mut q = vec![0u8; (w2 * h2 * 4) as usize];
        for y in 0..h2 as usize {
            for x in 0..w2 as usize {
                for c in 0..4 {
                    let a = |dx: usize, dy: usize| p[((2 * y + dy) * w as usize + 2 * x + dx) * 4 + c] as u32;
                    q[(y * w2 as usize + x) * 4 + c] = ((a(0, 0) + a(1, 0) + a(0, 1) + a(1, 1) + 2) / 4) as u8;
                }
            }
        }
        (w, h, p) = (w2, h2, q);
    }
    (w, h, p)
}

/// the coarser levels of a texture drawn towards its mean colour, the smallest almost all the way
fn verblassen(b: &mut render3d::ktx2::Ktx2) {
    if b.format != render3d::TexelFormat::Bc7 {
        return;
    }
    let Some(mitte) = b.levels.last().and_then(|l| render3d::bc7_to_rgba(l, 1)) else { return };
    for (k, l) in b.levels.iter_mut().enumerate() {
        let n = b.size >> k;
        // (texels a side: what is left of the pattern)
        let rest = match n {
            512.. => continue,
            256 => 0.80,
            128 => 0.55,
            64 => 0.32,
            32 => 0.18,
            _ => 0.10,
        };
        let Some(mut p) = render3d::bc7_to_rgba(l, n) else { return };
        for t in p.chunks_exact_mut(4) {
            for (a, m) in t.iter_mut().zip(&mitte) {
                *a = (*m as f32 + (*a as f32 - *m as f32) * rest + 0.5) as u8;
            }
        }
        if let Some(neu) = render3d::rgba_to_bc7(&p, n, 0) {
            *l = neu;
        }
    }
}

impl Vorrat {
    fn textur(&mut self, r: &mut Renderer, doc: &gltf::Document, ordner: &str, t: &Option<gltf::TextureRef>, n: u32, srgb: bool) -> gpu::Result<Option<TextureRef>> {
        let Some((nr, img)) = t.and_then(|t| doc.textures.get(t.texture)).and_then(|x| x.image).and_then(|i| doc.images.get(i).map(|b| (i, b))) else { return Ok(None) };
        if let Some(mut b) = crate::welt::bild_in(ordner, nr, srgb) {
            let ab = (0..b.levels.len()).find(|&l| b.size >> l <= n).unwrap_or(0);
            b.levels.drain(..ab);
            b.size >>= ab;
            if self.verblassen {
                verblassen(&mut b);
            }
            self.texel += b.levels.iter().map(|l| l.len() as u64).sum::<u64>();
            let id = b.with_levels(|l| r.add_texture_levels(l))?;
            return Ok(Some(TextureRef { texture: id, sampling: render3d::Sampling::LINEAR }));
        }
        if img.width == 0 || img.rgba.is_empty() {
            return Ok(None);
        }
        let (w, h, p) = kleiner(img, n);
        self.texel += p.len() as u64 * 4 / 3;
        let id = r.add_texture(&TextureData { width: w, height: h, rgba: &p, srgb, nearest: false })?;
        Ok(Some(TextureRef { texture: id, sampling: render3d::Sampling::LINEAR }))
    }

    /// the textures of a document's materials, those that are not there yet
    pub fn texturen(&mut self, r: &mut Renderer, doc: &gltf::Document, ordner: &str) -> gpu::Result<()> {
        for m in &doc.materials {
            if self.texturen.iter().any(|t| t.0 == m.name) {
                continue;
            }
            let n = if GROSS.contains(&m.name.as_str()) { TEXEL } else { TEXEL_KLEIN };
            // (experiment: a tank's paint covers some metres, its track and steel are seen from close by)
            let n = if m.name.starts_with("panzer_") {
                TEXEL
            } else if ist_panzer(&m.name) {
                if m.name.ends_with("_tarn") || m.name.ends_with("_lack") { 2 * TEXEL } else { TEXEL }
            } else {
                n
            };
            let n = n.max(self.mindestens);
            let t = [
                self.textur(r, doc, ordner, &m.base_color_texture, n, true)?,
                self.textur(r, doc, ordner, &m.normal_texture, n, false)?,
                self.textur(r, doc, ordner, &m.metallic_roughness_texture, n / 2, false)?,
                None,
            ];
            // (modeltool packs occlusion, roughness and metal into one picture)
            let t = [t[0], t[1], t[2], if m.occlusion_texture.is_some() { t[2] } else { None }];
            self.texturen.push((m.name.clone(), t));
        }
        Ok(())
    }

    /// a material, its colour times `tint` (its textures are up: texturen)
    pub fn stoff(&mut self, r: &mut Renderer, m: &gltf::Material, tint: [f32; 3]) -> gpu::Result<MaterialId> {
        if let Some(s) = self.stoffe.iter().find(|s| s.name == m.name && s.tint == tint) {
            return Ok(s.id);
        }
        let tex = self.texturen.iter().find(|t| t.0 == m.name).map_or([None; 4], |t| t.1);
        let mut mat = Material::color(1.0, 1.0, 1.0);
        let c = m.base_color_factor;
        mat.base_color = [c[0] * tint[0], c[1] * tint[1], c[2] * tint[2], c[3]];
        mat.metallic = m.metallic_factor;
        mat.roughness = m.roughness_factor;
        mat.normal_scale = m.normal_scale;
        mat.occlusion_strength = m.occlusion_strength;
        mat.base_color_texture = tex[0];
        mat.normal_texture = tex[1];
        mat.metallic_roughness_texture = tex[2];
        mat.occlusion_texture = tex[3];
        // (experiment: leaves and blossom cut out of cards)
        mat.alpha_cutoff = (m.alpha_mode == gltf::AlphaMode::Mask).then_some(m.alpha_cutoff);
        let mut d = MaterialDesc::new(mat);
        d.double_sided = m.double_sided;
        d.blend = m.alpha_mode == gltf::AlphaMode::Blend;
        let id = r.add_material_desc(&d)?;
        self.stoffe.push(Stoff { name: m.name.clone(), tint, id });
        Ok(id)
    }
}

/// a group's triangles of one material
#[derive(Clone, Default)]
struct Roh {
    stoff: usize,
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    ix: Vec<u32>,
}

/// what moves together: its name, its meshes with their material of the document
pub struct Gruppe {
    pub name: String,
    pub teile: Vec<(MeshId, usize)>,
}

pub struct Modell {
    pub gruppen: Vec<Gruppe>,
}

fn mal(m: &[f64; 16], p: [f32; 3], w: f64) -> Vec3 {
    let (x, y, z) = (p[0] as f64, p[1] as f64, p[2] as f64);
    Vec3::new(m[0] * x + m[4] * y + m[8] * z + m[12] * w, m[1] * x + m[5] * y + m[9] * z + m[13] * w, m[2] * x + m[6] * y + m[10] * z + m[14] * w)
}

fn f32s(v: Vec3) -> [f32; 3] {
    [v.x as f32, v.y as f32, v.z as f32]
}

/// points at the same place are one (the collapses follow the surface across the vertices of its seams)
fn punkte(p: &[[f32; 3]]) -> Vec<u32> {
    let mut ord: Vec<u32> = (0..p.len() as u32).collect();
    let key = |i: u32| p[i as usize].map(|v| v.to_bits());
    ord.sort_unstable_by(|&a, &b| key(a).cmp(&key(b)).then(a.cmp(&b)));
    let mut out = vec![0u32; p.len()];
    let mut k = 0;
    for (i, &v) in ord.iter().enumerate() {
        if i > 0 && key(v) != key(ord[i - 1]) {
            k += 1;
        }
        out[v as usize] = k;
    }
    out
}

/// which group a part belongs to, by its name (None: the part is left out)
pub type Gruppierung = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// a group's triangles of one material with their levels of detail (shown below which share of the view)
struct FertigTeil {
    voll: Roh,
    stufen: Vec<(Roh, f32)>,
}

/// a model's file read and its groups made, without the GPU: what a thread does
pub struct Fertig {
    pub doc: gltf::Document,
    /// where it was read (its textures lie there)
    pub ordner: String,
    gruppen: Vec<(String, Vec<FertigTeil>)>,
}

impl Fertig {
    /// (experiment) a group's triangles at full detail
    pub fn dreiecke(&self, name: &str) -> Vec<[[f32; 3]; 3]> {
        let teile = self.gruppen.iter().filter(|g| g.0 == name).flat_map(|g| &g.1);
        teile.flat_map(|t| t.voll.ix.chunks_exact(3).map(|i| [t.voll.p[i[0] as usize], t.voll.p[i[1] as usize], t.voll.p[i[2] as usize]])).collect()
    }

    /// (experiment) another group: one's mirror image, front to back
    pub fn spiegeln(&mut self, von: &str, name: &str) {
        let Some(g) = self.gruppen.iter().find(|g| g.0 == von) else { return };
        let um = |r: &Roh| Roh {
            stoff: r.stoff,
            p: r.p.iter().map(|p| [p[0], p[1], -p[2]]).collect(),
            n: r.n.iter().map(|p| [p[0], p[1], -p[2]]).collect(),
            uv: r.uv.clone(),
            ix: r.ix.chunks_exact(3).flat_map(|i| [i[0], i[2], i[1]]).collect(),
        };
        let teile = g.1.iter().map(|t| FertigTeil { voll: um(&t.voll), stufen: t.stufen.iter().map(|(r, u)| (um(r), *u)).collect() }).collect();
        self.gruppen.push((String::from(name), teile));
    }
}

/// (experiment) a model's groups with their levels as they were worked out once, beside the model (tools/panzer.py has them written)
const FERTIG: &str = "fertig.bin";
const KOPF: &[u8; 8] = b"JFFERT01";

fn roh_schreiben(r: &Roh, o: &mut Vec<u8>) {
    for n in [r.stoff, r.p.len(), r.ix.len()] {
        o.extend((n as u32).to_le_bytes());
    }
    for v in r.p.iter().chain(&r.n).flatten().chain(r.uv.iter().flatten()) {
        o.extend(v.to_le_bytes());
    }
    for i in &r.ix {
        o.extend(i.to_le_bytes());
    }
}

struct Leser<'a>(&'a [u8]);

impl Leser<'_> {
    fn nimm(&mut self, n: usize) -> Option<&[u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn u(&mut self) -> Option<u32> {
        self.nimm(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f<const N: usize>(&mut self, n: usize) -> Option<Vec<[f32; N]>> {
        let b = self.nimm(n.checked_mul(4 * N)?)?;
        Some(b.chunks_exact(4 * N).map(|c| core::array::from_fn(|i| f32::from_le_bytes([c[4 * i], c[4 * i + 1], c[4 * i + 2], c[4 * i + 3]]))).collect())
    }

    fn roh(&mut self) -> Option<Roh> {
        let (stoff, n, m) = (self.u()? as usize, self.u()? as usize, self.u()? as usize);
        let (p, q, uv) = (self.f::<3>(n)?, self.f::<3>(n)?, self.f::<2>(n)?);
        let ix: Vec<u32> = self.nimm(m.checked_mul(4)?)?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        ix.iter().all(|&i| (i as usize) < n).then_some(Roh { stoff, p, n: q, uv, ix })
    }
}

/// the groups written by `fertig_schreiben` (None: not there or not whole)
fn fertig_lesen(ordner: &str) -> Option<Vec<(String, Vec<FertigTeil>)>> {
    let b = plat::read_file(&format!("{ordner}/{FERTIG}"))?;
    let mut l = Leser(&b);
    if l.nimm(8)? != KOPF {
        return None;
    }
    let mut gruppen = Vec::new();
    for _ in 0..l.u()? {
        let n = l.u()? as usize;
        let name = String::from(core::str::from_utf8(l.nimm(n)?).ok()?);
        let mut teile = Vec::new();
        for _ in 0..l.u()? {
            let voll = l.roh()?;
            let mut stufen = Vec::new();
            for _ in 0..l.u()? {
                let unter = f32::from_bits(l.u()?);
                stufen.push((l.roh()?, unter));
            }
            teile.push(FertigTeil { voll, stufen });
        }
        gruppen.push((name, teile));
    }
    Some(gruppen)
}

/// game2 --modell-fertig: the groups of one model with their levels worked out and written beside it -> bytes
pub fn fertig_schreiben(ordner: &str, gruppe: &Gruppierung) -> Result<usize, String> {
    let doc = crate::welt::glb_wenn_da(ordner)?.ok_or_else(|| format!("{ordner}: kein Modell"))?;
    let gruppen = Modell::rechnen(&doc, gruppe);
    let mut o: Vec<u8> = KOPF.to_vec();
    o.extend((gruppen.len() as u32).to_le_bytes());
    for (name, teile) in &gruppen {
        o.extend((name.len() as u32).to_le_bytes());
        o.extend(name.as_bytes());
        o.extend((teile.len() as u32).to_le_bytes());
        for t in teile {
            roh_schreiben(&t.voll, &mut o);
            o.extend((t.stufen.len() as u32).to_le_bytes());
            for (r, unter) in &t.stufen {
                o.extend(unter.to_bits().to_le_bytes());
                roh_schreiben(r, &mut o);
            }
        }
    }
    if plat::write_file(&format!("{ordner}/{FERTIG}"), &o) { Ok(o.len()) } else { Err(format!("{ordner}: lässt sich nicht schreiben")) }
}

type Fach = Arc<SpinLock<Option<Result<Option<Fertig>, String>>>>;

/// how many files are read at once, at most
const NEBENEINANDER: usize = 3;

/// the models' files read beside each other, taken one after the other in their order
pub struct Lader {
    auftraege: Vec<(String, Option<Gruppierung>)>,
    laufend: Vec<Fach>,
    weiter: usize,
}

impl Lader {
    /// the models' folders and how their parts are grouped (None: the document alone)
    pub fn neu(auftraege: Vec<(String, Option<Gruppierung>)>) -> Lader {
        let mut l = Lader { auftraege, laufend: Vec::new(), weiter: 0 };
        l.anstossen();
        l
    }

    fn anstossen(&mut self) {
        while self.laufend.len() < NEBENEINANDER && self.weiter < self.auftraege.len() {
            let (pfad, gruppe) = self.auftraege[self.weiter].clone();
            self.weiter += 1;
            let fach: Fach = Arc::new(SpinLock::new(None));
            let f = fach.clone();
            let arbeit = move || {
                let d = crate::welt::glb_wenn_da(&pfad).map(|d| d.map(|doc| Fertig { gruppen: gruppe.as_ref().map_or(Vec::new(), |g| fertig_lesen(&pfad).unwrap_or_else(|| Modell::rechnen(&doc, g))), doc, ordner: pfad.clone() }));
                *f.lock() = Some(d);
            };
            // (without threads it is done here)
            if plat::thread_spawn(2 << 20, Box::new(arbeit.clone())).is_none() {
                arbeit();
            }
            self.laufend.push(fach);
        }
    }

    /// the next one, once it is read (None: this world has no such file)
    pub fn naechstes(&mut self) -> Result<Option<Fertig>, String> {
        if self.laufend.is_empty() {
            return Ok(None);
        }
        let fach = self.laufend.remove(0);
        loop {
            if let Some(d) = fach.lock().take() {
                self.anstossen();
                return d;
            }
            plat::sleep_ms(1);
        }
    }
}

impl Modell {
    /// a document's parts grouped by `gruppe`, with their levels of detail
    fn rechnen(doc: &gltf::Document, gruppe: &Gruppierung) -> Vec<(String, Vec<FertigTeil>)> {
        let mut roh: Vec<(String, Vec<Roh>)> = Vec::new();
        for i in doc.instances(None) {
            let Some(g) = gruppe(&doc.nodes[i.node].name) else { continue };
            let Some(pr) = doc.meshes.get(i.mesh).and_then(|m| m.primitives.get(i.primitive)) else { continue };
            let k = match roh.iter().position(|x| x.0 == g) {
                Some(k) => k,
                None => {
                    roh.push((g, Vec::new()));
                    roh.len() - 1
                }
            };
            let stoff = pr.material.unwrap_or(0);
            let liste = &mut roh[k].1;
            let t = match liste.iter().position(|x| x.stoff == stoff) {
                Some(t) => t,
                None => {
                    liste.push(Roh { stoff, ..Roh::default() });
                    liste.len() - 1
                }
            };
            let z = &mut liste[t];
            let base = z.p.len() as u32;
            // (a skinned part: the pose its joints' nodes have)
            let haut = doc.rigs.iter().find(|x| x.node == i.node).and_then(|x| x.skin).and_then(|s| doc.skins.get(s)).zip(doc.vertex_skins.iter().find(|s| s.mesh == i.mesh && s.primitive == i.primitive));
            for (q, (p, n)) in pr.positions.iter().zip(&pr.normals).enumerate() {
                let (wp, wn) = match haut {
                    Some((skin, vs)) => {
                        let (mut a, mut b) = (Vec3::ZERO, Vec3::ZERO);
                        for s in 0..vs.sets {
                            let (js, ws) = (vs.joints[q * vs.sets + s], vs.weights[q * vs.sets + s]);
                            for c in 0..4 {
                                if ws[c] > 0.0 {
                                    let j = js[c] as usize;
                                    let welt = &doc.nodes[skin.joints[j]].world;
                                    let ib = &skin.inverse_bind[j];
                                    a += mal(welt, f32s(mal(ib, *p, 1.0)), 1.0) * ws[c] as f64;
                                    b += mal(welt, f32s(mal(ib, *n, 0.0)), 0.0) * ws[c] as f64;
                                }
                            }
                        }
                        (a, b)
                    }
                    None => (mal(&i.world, *p, 1.0), mal(&i.world, *n, 0.0)),
                };
                z.p.push(f32s(wp));
                z.n.push(f32s(wn.normalize_or_zero()));
                z.uv.push(pr.uvs[q]);
            }
            z.ix.extend(pr.indices.iter().map(|k| base + k));
        }
        let mut gruppen = Vec::new();
        for (name, liste) in roh {
            let mut teile = Vec::new();
            for z in liste {
                let mut stufen = Vec::new();
                let dreiecke = z.ix.len() / 3;
                let g = geom::Mesh {
                    positions: z.p.iter().map(|p| geom::Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)).collect(),
                    normals: z.n.iter().map(|p| geom::Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)).collect(),
                    uvs: z.uv.iter().map(|u| [u[0] as f64, u[1] as f64]).collect(),
                    points: punkte(&z.p),
                    indices: z.ix.clone(),
                };
                let mut vor = dreiecke;
                // (experiment: cards of leaves are not joined into fewer: their far picture comes early)
                let karten = doc.materials.get(z.stoff).is_some_and(|m| ["kiefer_", "birke_", "wacholder_", "heide_", "gras_"].iter().any(|p| m.name.starts_with(p)));
                for (anteil, fehler, unter) in STUFEN {
                    if dreiecke < 150 || karten {
                        break;
                    }
                    let mut o = geom::simplify::Options::new((dreiecke as f64 * anteil) as usize);
                    o.max_error = fehler;
                    o.drop_below = fehler * 3.0;
                    let Ok(s) = geom::simplify::simplify(&g, &o) else { break };
                    let n = s.mesh.indices.len() / 3;
                    if n == 0 || n * 5 > vor * 4 {
                        continue;
                    }
                    stufen.push((Roh { stoff: z.stoff, p: s.mesh.positions_f32(), n: s.mesh.normals_f32(), uv: s.mesh.uvs_f32(), ix: s.mesh.indices.clone() }, unter));
                    vor = n;
                }
                teile.push(FertigTeil { voll: z, stufen });
            }
            gruppen.push((name, teile));
        }
        gruppen
    }

    /// what a Lader read, its textures and meshes onto the GPU -> the model and its materials
    pub fn neu(r: &mut Renderer, v: &mut Vorrat, f: &Fertig) -> Result<Modell, String> {
        let e = |x: gpu::GpuError| format!("{x}");
        v.texturen(r, &f.doc, &f.ordner).map_err(e)?;
        let mut gruppen = Vec::new();
        // (experiment: a tank's groups are from a link of 73 cm to a hull of 7 m; the shares of STUFEN and WEG are those of a car of 4 m)
        let klein = f.ordner.rsplit('/').next().is_some_and(ist_panzer);
        for (name, liste) in &f.gruppen {
            let mut teile = Vec::new();
            let ecken = || liste.iter().flat_map(|t| t.voll.p.iter());
            let lang = (0..3).map(|k| ecken().map(|p| p[k]).fold(f32::MIN, f32::max) - ecken().map(|p| p[k]).fold(f32::MAX, f32::min)).fold(0.0, f32::max);
            let massstab = if klein { (lang / 4.0).min(1.0) } else { 1.0 };
            for t in liste {
                v.dreiecke += t.voll.ix.len() as u64 / 3;
                let mut netz = |z: &Roh| r.add_mesh(&MeshData { positions: &z.p, normals: &z.n, uvs: &z.uv, indices: &z.ix }).map_err(e);
                let voll = netz(&t.voll)?;
                let mut lods: Vec<Lod> = Vec::new();
                for (z, unter) in &t.stufen {
                    lods.push(Lod { mesh: Some(netz(z)?), below: *unter * massstab });
                }
                lods.push(Lod { mesh: None, below: WEG * massstab });
                r.set_lods(voll, &lods).map_err(e)?;
                teile.push((voll, t.voll.stoff));
            }
            gruppen.push(Gruppe { name: name.clone(), teile });
        }
        Ok(Modell { gruppen })
    }
}

/// a skinned model that moves: its meshes per material of the document, its skeleton
pub struct Haut {
    pub rig: anim::Rig,
    teile: Vec<(MeshId, usize)>,
    bones: Vec<usize>,
    inverse_bind: Vec<[f64; 16]>,
}

impl Haut {
    pub fn neu(r: &mut Renderer, v: &mut Vorrat, f: &Fertig) -> Result<Haut, String> {
        let doc = &f.doc;
        v.texturen(r, doc, &f.ordner).map_err(|e| format!("{e}"))?;
        let rig = anim::Rig::from_skin(doc, 0).map_err(|e| format!("{e:?}"))?;
        // per material: the triangles, the joints and weights
        let mut roh: Vec<(Roh, Vec<[u16; 4]>, Vec<[f32; 4]>)> = Vec::new();
        for i in doc.instances(None) {
            let Some(pr) = doc.meshes.get(i.mesh).and_then(|m| m.primitives.get(i.primitive)) else { continue };
            let Some(vs) = doc.vertex_skins.iter().find(|s| s.mesh == i.mesh && s.primitive == i.primitive) else { return Err(format!("{}: ein Teil ohne Gewichte", doc.nodes[i.node].name)) };
            let stoff = pr.material.unwrap_or(0);
            let t = match roh.iter().position(|x| x.0.stoff == stoff) {
                Some(t) => t,
                None => {
                    roh.push((Roh { stoff, ..Roh::default() }, Vec::new(), Vec::new()));
                    roh.len() - 1
                }
            };
            let z = &mut roh[t];
            let base = z.0.p.len() as u32;
            z.0.p.extend_from_slice(&pr.positions);
            z.0.n.extend_from_slice(&pr.normals);
            z.0.uv.extend_from_slice(&pr.uvs);
            z.0.ix.extend(pr.indices.iter().map(|k| base + k));
            for q in 0..pr.positions.len() {
                let (j, w) = vs.strongest(q);
                z.1.push(j);
                z.2.push(w);
            }
        }
        let joints = doc.skins[0].joints.len() as u32;
        let mut teile = Vec::new();
        for (z, j, w) in &roh {
            v.dreiecke += z.ix.len() as u64 / 3;
            let m = r.add_skinned_mesh(&MeshData { positions: &z.p, normals: &z.n, uvs: &z.uv, indices: &z.ix }, &SkinData { joints: j, weights: w, joint_count: joints }).map_err(|e| format!("{e}"))?;
            teile.push((m, z.stoff));
        }
        let bones = skin_bones(&rig, &doc.skins[0]);
        Ok(Haut { rig, teile, bones, inverse_bind: doc.skins[0].inverse_bind.clone() })
    }

    /// one of them in the scene, at rest under the ground
    pub fn tier(&self, r: &mut Renderer, s: &mut Scene, stoff: &mut dyn FnMut(&mut Renderer, usize) -> gpu::Result<MaterialId>) -> gpu::Result<SkinnedFigure> {
        let mut parts = Vec::new();
        for &(mesh, k) in &self.teile {
            parts.push(SkinnedPart { mesh, material: stoff(r, k)? });
        }
        let mut model = Vec::new();
        self.rig.skeleton.model(&self.rig.skeleton.rest_pose(), &mut model);
        SkinnedFigure::add(r, s, parts, self.bones.clone(), self.inverse_bind.clone(), &game::Transform::at(Vec3::new(0.0, -60.0, 0.0)), &model)
    }
}

/// a model in the scene
pub struct Gefaehrt {
    /// per group of the model its instances
    inst: Vec<Vec<InstanceId>>,
    weg: bool,
}

/// out of sight: under the ground
const UNTEN: Transform = Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

pub fn transform(i: &Iso, scale: [f32; 3]) -> Transform {
    let q = i.rot;
    Transform { pos: i.pos.to_array(), rot: [q.x as f32, q.y as f32, q.z as f32, q.w as f32], scale }
}

impl Gefaehrt {
    /// `stoff`: the document's material -> the renderer's
    pub fn neu(s: &mut Scene, m: &Modell, stoff: &mut dyn FnMut(usize) -> gpu::Result<MaterialId>) -> gpu::Result<Gefaehrt> {
        let mut inst = Vec::new();
        for g in &m.gruppen {
            let mut v = Vec::new();
            for &(mesh, k) in &g.teile {
                v.push(s.add(Instance { mesh, material: stoff(k)?, transform: UNTEN })?);
            }
            inst.push(v);
        }
        Ok(Gefaehrt { inst, weg: true })
    }

    /// each group where `wo` says (its name -> placement and scale in the world; None: out of sight)
    pub fn setzen(&mut self, s: &mut Scene, m: &Modell, wo: &mut dyn FnMut(&str) -> Option<(Iso, [f32; 3])>) -> gpu::Result<()> {
        for (g, v) in m.gruppen.iter().zip(&self.inst) {
            let t = wo(&g.name).map_or(UNTEN, |(i, k)| transform(&i, k));
            for &id in v {
                s.set_transform(id, &t)?;
            }
        }
        self.weg = false;
        Ok(())
    }

    pub fn weg(&mut self, s: &mut Scene) -> gpu::Result<()> {
        if !self.weg {
            for &id in self.inst.iter().flatten() {
                s.set_transform(id, &UNTEN)?;
            }
            self.weg = true;
        }
        Ok(())
    }
}

/// a turn about a point of the model's frame
pub fn um(p: Vec3, q: Quat) -> Iso {
    Iso::at(p).mul(&Iso::new(Vec3::ZERO, q)).mul(&Iso::at(-p))
}
