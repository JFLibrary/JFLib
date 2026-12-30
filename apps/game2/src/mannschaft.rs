// mannschaft -- (2026-12-25) the soldiers' models in the picture: the player's, and the men of the crews, each in his side's uniform and in the
// dress of his place (until then the crews sat there in the town figure's clothes, dyed olive, and only the player wore a uniform)
//
//   Soldatenmodell   a baked soldier (munster_soldat_NATION_ROLLE) on the GPU.  He is baked in about a hundred pieces (a pocket, a buckle, ..),
//                    all on one skeleton: here those of one material become one mesh, so a man is some seventeen draws, not a hundred
//   Stoffe           the pictures that are up already, by their file: the soldiers of a nation share cloth, skin and boots
//   Mannschaft       the crews' men: three dresses a side (Aufgabe), of each as many figures as were ever needed at once.  A figure stays with
//                    the man it was in the picture before, so that nothing smears when another comes nearer; who is not needed goes under the
//                    ground once and costs nothing from then on
//
// Blue wears the nation the player chose (militaer.rs NATIONEN; German while he plays red), red the Russian one.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use anim::Rig;
use game2_core::fahrer::{Fahrer, FahrerDaten};
use game2_core::gang::{Gang, GangDaten};
use game_render3d::{skin_bones, SkinnedFigure, SkinnedPart};
use physics::{Iso, Quat, Vec3};
use render3d::{Material, MaterialDesc, MaterialId, Renderer, Scene, TextureData, TextureRef};

use crate::szene::{sitzen, Figur3, Figurbild};
use crate::welt::Welt;

/// what one of a crew does: his dress goes by it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aufgabe {
    /// at a gun, in a lorry or an open car, a passenger: camouflage, helmet, vest
    Schuetze,
    /// in a tank, at a desk: overall and headset
    Panzer,
    /// at a plane's or a helicopter's controls
    Flieger,
}

impl Aufgabe {
    pub const ALLE: [Aufgabe; 3] = [Aufgabe::Schuetze, Aufgabe::Panzer, Aufgabe::Flieger];

    /// the baked model's word for it (soldat.jfs rolle=)
    pub fn wort(self) -> &'static str {
        match self {
            Aufgabe::Schuetze => "schuetze",
            Aufgabe::Panzer => "panzer",
            Aufgabe::Flieger => "pilot",
        }
    }
}

/// one of a crew: whose man he is and which of them, his side, his dress
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insasse {
    pub panzer: usize,
    pub nr: usize,
    pub seite: u8,
    pub aufgabe: Aufgabe,
}

/// the nation whose uniform a side wears, by the player's (`uniform`: "us_mg")
pub fn nation(uniform: &str, seite: u8) -> &str {
    match uniform.split('_').next() {
        _ if seite == 1 => "ru",
        None | Some("" | "ru") => "de",
        Some(n) => n,
    }
}

/// the models of the crews' dresses, by side and Aufgabe
pub fn modelle(uniform: &str) -> Vec<String> {
    (0..2).flat_map(|s| Aufgabe::ALLE.map(|a| format!("munster_soldat_{}_{}", nation(uniform, s), a.wort()))).collect()
}

/// the soldiers' pictures that are up already: the file, as a colour or as data, the texture
#[derive(Default)]
pub struct Stoffe {
    bilder: Vec<(String, bool, TextureRef)>,
}

impl Stoffe {
    fn bild(&mut self, r: &mut Renderer, doc: &gltf::Document, ordner: &str, t: &Option<gltf::TextureRef>, srgb: bool) -> gpu::Result<Option<TextureRef>> {
        let Some((nr, img)) = t.and_then(|t| doc.textures.get(t.texture)).and_then(|x| x.image).and_then(|i| doc.images.get(i).map(|b| (i, b))) else { return Ok(None) };
        if img.width == 0 {
            return Ok(None);
        }
        let datei = crate::welt::bild_datei(ordner, nr, srgb);
        if let Some(x) = self.bilder.iter().find(|x| x.0 == datei && x.1 == srgb) {
            return Ok(Some(x.2));
        }
        let id = match crate::welt::bild_in(ordner, nr, srgb) {
            Some(b) => b.with_levels(|l| r.add_texture_levels(l))?,
            None => r.add_texture(&TextureData { width: img.width, height: img.height, rgba: &img.rgba, srgb, nearest: false })?,
        };
        let t = TextureRef { texture: id, sampling: render3d::Sampling::LINEAR };
        self.bilder.push((datei, srgb, t));
        Ok(Some(t))
    }

    fn material(&mut self, r: &mut Renderer, doc: &gltf::Document, ordner: &str, m: &gltf::Material) -> gpu::Result<MaterialId> {
        let mut mat = Material::color(1.0, 1.0, 1.0);
        mat.base_color = m.base_color_factor;
        mat.metallic = m.metallic_factor;
        mat.roughness = m.roughness_factor;
        mat.normal_scale = m.normal_scale;
        mat.occlusion_strength = m.occlusion_strength;
        mat.emissive = m.emissive_factor;
        mat.base_color_texture = self.bild(r, doc, ordner, &m.base_color_texture, true)?;
        mat.metallic_roughness_texture = self.bild(r, doc, ordner, &m.metallic_roughness_texture, false)?;
        mat.normal_texture = self.bild(r, doc, ordner, &m.normal_texture, false)?;
        mat.occlusion_texture = self.bild(r, doc, ordner, &m.occlusion_texture, false)?;
        let mut d = MaterialDesc::new(mat);
        d.double_sided = m.double_sided;
        r.add_material_desc(&d)
    }
}

/// the skinned pieces of a document that hang on one skin joined by their material: one mesh, a primitive a material, under the first of
/// their nodes (a skinned piece's place comes from its joints alone).  Nothing changes where there are several skins or morph targets
pub fn verbinden(doc: &mut gltf::Document) {
    let haut: Vec<(usize, usize)> = doc.rigs.iter().filter_map(|r| Some((r.node, r.skin?))).filter(|x| doc.nodes.get(x.0).is_some_and(|n| n.mesh.is_some())).collect();
    let Some(&(erster, skin)) = haut.first() else { return };
    if haut.iter().any(|x| x.1 != skin) || !doc.morphs.is_empty() {
        return;
    }
    let mut neu: Vec<(gltf::Primitive, gltf::VertexSkin)> = Vec::new();
    for &(n, _) in &haut {
        let Some(m) = doc.nodes[n].mesh else { continue };
        for vs in doc.vertex_skins.iter().filter(|v| v.mesh == m) {
            let Some(p) = doc.meshes.get(m).and_then(|x| x.primitives.get(vs.primitive)) else { continue };
            let k = neu.iter().position(|(q, s)| q.material == p.material && s.sets == vs.sets).unwrap_or(neu.len());
            if k == neu.len() {
                neu.push((gltf::Primitive { material: p.material, has_uvs: p.has_uvs, ..Default::default() }, gltf::VertexSkin { mesh: doc.meshes.len(), primitive: k, sets: vs.sets, ..Default::default() }));
            }
            let (q, s) = &mut neu[k];
            let ab = q.positions.len() as u32;
            q.positions.extend_from_slice(&p.positions);
            q.normals.extend_from_slice(&p.normals);
            q.uvs.extend_from_slice(&p.uvs);
            q.indices.extend(p.indices.iter().map(|i| i + ab));
            s.joints.extend_from_slice(&vs.joints);
            s.weights.extend_from_slice(&vs.weights);
        }
    }
    for &(n, _) in &haut {
        doc.nodes[n].mesh = None;
    }
    doc.nodes[erster].mesh = Some(doc.meshes.len());
    let (primitives, skins) = neu.into_iter().unzip();
    doc.meshes.push(gltf::Mesh { name: String::from("figur"), primitives });
    doc.vertex_skins = skins;
}

/// a baked soldier on the GPU: his skeleton, his pieces
pub struct Soldatenmodell {
    pub rig: Rig,
    teile: Vec<SkinnedPart>,
    bones: Vec<usize>,
    ib: Vec<[f64; 16]>,
}

impl Soldatenmodell {
    pub fn laden(r: &mut Renderer, st: &mut Stoffe, welt: &Welt, name: &str) -> Result<Soldatenmodell, String> {
        Ok(Soldatenmodell::laden_mit(r, st, welt, name)?.0)
    }

    /// the same with what his arms before the camera are cut from (bild_arme.rs): his document, joined, and its materials as they are up
    pub fn laden_mit(r: &mut Renderer, st: &mut Stoffe, welt: &Welt, name: &str) -> Result<(Soldatenmodell, gltf::Document, Vec<MaterialId>), String> {
        let ordner = welt.munster_ordner(name);
        let mut doc = crate::welt::glb_wenn_da(&ordner)?.ok_or_else(|| format!("{ordner}: kein Modell"))?;
        verbinden(&mut doc);
        let e = |x: gpu::GpuError| format!("{name}: {x}");
        // (the materials alone: the pieces go up once, skinned)
        let mut imp = render3d::gltf::Imported::default();
        for m in &doc.materials {
            imp.materials.push(st.material(r, &doc, &ordner, m).map_err(e)?);
        }
        let skins = render3d::gltf::upload_skins(r, &doc, &imp, None).map_err(e)?;
        let rig = Rig::from_skin(&doc, 0).map_err(|x| format!("{name}: {x:?}"))?;
        let teile = skins.nodes.iter().flat_map(|n| n.parts.iter().map(|&(mesh, material)| SkinnedPart { mesh, material })).collect();
        let modell = Soldatenmodell { teile, bones: skin_bones(&rig, &doc.skins[0]), ib: doc.skins[0].inverse_bind.clone(), rig };
        Ok((modell, doc, imp.materials))
    }

    /// one more man of this model
    pub fn figur(&self, r: &mut Renderer, s: &mut Scene) -> gpu::Result<Figur3> {
        let pose = self.rig.skeleton.rest_pose();
        let mut model = Vec::new();
        self.rig.skeleton.model(&pose, &mut model);
        let fig = SkinnedFigure::add(r, s, self.teile.clone(), self.bones.clone(), self.ib.clone(), &game::Transform::at(unten()), &model)?;
        Ok(Figur3 { fig, tmp: [pose.clone(), pose.clone()], pose, model })
    }
}

/// where a figure is that nobody is to see
fn unten() -> Vec3 {
    Vec3::new(0.0, -300.0, 0.0)
}

/// a dress: the model, the gait and the seat on its skeleton, its figures with the man each is (None: under the ground)
struct Kleid {
    modell: Soldatenmodell,
    gang: Gang,
    fahrer: Fahrer,
    figuren: Vec<(Option<Insasse>, Figur3)>,
}

/// how one of a crew is to be seen
pub enum Lage {
    /// his seat's place
    Sitzt(Iso),
    Steht(game2_core::anhaenger::Mann),
}

impl Lage {
    pub fn ort(&self) -> Vec3 {
        match self {
            Lage::Sitzt(i) => i.pos,
            Lage::Steht(m) => m.ort,
        }
    }
}

/// the `n` men nearest to the eye, whether they sit or stand: on a full yard the ones in the lorries alone would take every place, and nobody stood at the
/// gun before one
pub fn naechste(mut alle: Vec<(Insasse, Lage)>, auge: Vec3, n: usize) -> Vec<(Insasse, Lage)> {
    alle.sort_by(|a, b| (a.1.ort() - auge).length().total_cmp(&(b.1.ort() - auge).length()));
    alle.truncate(n);
    alle
}

pub struct Mannschaft {
    /// by side, then by Aufgabe
    kleider: Vec<Kleid>,
}

impl Mannschaft {
    /// the six dresses are baked
    pub fn gebacken(welt: &Welt, uniform: &str) -> bool {
        modelle(uniform).iter().all(|n| welt.hat_munster(n))
    }

    pub fn laden(r: &mut Renderer, st: &mut Stoffe, welt: &Welt, uniform: &str, gd: &GangDaten, fd: &FahrerDaten) -> Result<Mannschaft, String> {
        let mut kleider = Vec::new();
        for n in modelle(uniform) {
            let modell = Soldatenmodell::laden(r, st, welt, &n)?;
            kleider.push(Kleid { gang: Gang::neu(gd, &modell.rig.skeleton)?, fahrer: Fahrer::neu(fd, &modell.rig.skeleton)?, figuren: Vec::new(), modell });
        }
        Ok(Mannschaft { kleider })
    }

    /// the men of this picture; `gang`: how one who walks is seen, on his dress's gait
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, leute: &[(Insasse, Lage)], gang: &dyn Fn(&game2_core::anhaenger::Mann, &Gang) -> Figurbild) -> gpu::Result<()> {
        let je = Aufgabe::ALLE.len();
        for (k, kl) in self.kleider.iter_mut().enumerate() {
            let hier = |w: &Insasse| usize::from(w.seite.min(1)) * je + w.aufgabe as usize == k;
            // (who is gone leaves his figure to the others)
            for (wer, f) in kl.figuren.iter_mut().filter(|x| x.0.is_some()) {
                if !leute.iter().any(|(w, _)| Some(*w) == *wer) {
                    *wer = None;
                    f.fig.update(s, &game::Transform::at(unten()), &f.model)?;
                }
            }
            for (w, lage) in leute.iter().filter(|x| hier(&x.0)) {
                let n = match kl.figuren.iter().position(|x| x.0 == Some(*w)).or_else(|| kl.figuren.iter().position(|x| x.0.is_none())) {
                    Some(n) => n,
                    None => {
                        kl.figuren.push((None, kl.modell.figur(r, s)?));
                        kl.figuren.len() - 1
                    }
                };
                kl.figuren[n].0 = Some(*w);
                let (f, sk, basis) = (&mut kl.figuren[n].1, &kl.modell.rig.skeleton, kl.modell.rig.base.rot);
                match lage {
                    Lage::Sitzt(platz) => sitzen(f, &kl.fahrer, sk, basis, s, platz, 0.0)?,
                    Lage::Steht(m) => {
                        let b = gang(m, &kl.gang);
                        let hoch = b.gang.pose(&kl.gang, sk, &mut f.pose, &mut f.tmp);
                        sk.model(&f.pose, &mut f.model);
                        let rot = Quat::from_axis_angle(Vec3::Y, b.gier + core::f64::consts::PI).mul(basis);
                        f.fig.update(s, &game::Transform::new(b.ort + Vec3::new(0.0, hoch, 0.0), rot), &f.model)?;
                    }
                }
            }
        }
        Ok(())
    }
}
