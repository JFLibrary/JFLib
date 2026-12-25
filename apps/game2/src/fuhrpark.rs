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
//              world baked without them has them as PNGs in the file, a figure's a good hundred MB once they are decoded).  ((L3, B8) and it
//              makes the vertices the graphics card gets there: 16 bytes each where a mesh allows it, else 32 as before; what hits a
//              vehicle, its files and the physics keep the exact ones.  game2 --ecken32: all in 32 bytes, to compare)
//   Haut       a skinned document that moves (the horse): its parts merged by material, its skeleton; tier() makes one of it
//   Gefaehrt   a model's instances in the scene; setzen puts each group where it is, weg() takes them out of sight
//   MipStrom   (L1, docs/ENGINE_LEISTUNG.md "Im Speicher"; (L2, R2) game2 --mip-strom, off by default: 143 of Munster's 270 still
//              pictures came out a few steps apart, docs/ENGINE_LEISTUNG.md "Umsetzung L2: Speicher") the textures of a
//              Vorrat only as large as the screen needs them: each goes up at BASIS texels, larger once a model that uses it is so near
//              that its texels would be seen (the texels per metre of its meshes' UVs against the pixels per metre at the model's
//              distance), one level finer than that, and early for what comes nearer; smaller again when it has been far for a while.
//              The larger levels are read from the file on a thread, put up within a budget a frame, in the texture's place
//              (Renderer::replace_texture_levels: its id and the materials stay).  A run that draws only now and then (the pictures,
//              the tests) reads them at once: its picture shows what the wishes asked for, not how fast it came

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game_render3d::{skin_bones, SkinnedFigure, SkinnedPart};
use physics::{Iso, Quat, Vec3};
use rt::sync::SpinLock;
use render3d::{CompactGrid, CompactVertices, Instance, InstanceId, Lod, Material, MaterialDesc, MaterialId, MeshData, MeshId, Renderer, Scene, SkinData, TextureData, TextureId, TextureRef, Transform};

/// (L3, B8) what 16 bytes a vertex do to the models (game2 --ecken)
pub mod ecken;

/// the textures' edge: materials that cover much of a vehicle, and the rest
const TEXEL: u32 = 512;
const TEXEL_KLEIN: u32 = 256;
const GROSS: [&str; 8] = ["bahn_rot", "bahn_hell", "eiche_hell", "lack_farbe", "fell", "wagenholz", "wagenbrett", "eiche"];

/// the levels of detail: the share of a group's triangles, the largest error (m), shown below this share of the view's height
const STUFEN: [(f64, f64, f32); 2] = [(0.30, 0.006, 0.28), (0.07, 0.03, 0.085)];
/// a group is not drawn below this share of the view's height (at 1080 lines about 5 pixels)
pub(crate) const WEG: f32 = 0.005;

/// (Munster) a model or a material of a tank, by its name
fn ist_panzer(name: &str) -> bool {
    game2_core::bauart::Art::ALLE.iter().any(|a| name.strip_prefix(a.datei()).is_some_and(|r| r.is_empty() || r.starts_with('_')))
}

/// (Munster) a material of what grows there, by its name: its cards of leaves are not joined into fewer, its textures (pictures of whole twigs,
/// four and more of them on one) go up as large as they are baked (tools/teilen.py: PFLANZEN, keep in step)
fn pflanze(name: &str) -> bool {
    ["kiefer_", "birke_", "wacholder_", "heide_", "gras_", "pflanze_"].iter().any(|p| name.starts_with(p))
}
const TEXEL_PFLANZE: u32 = 2048;

/// (Munster) a material of a model made elsewhere (content/waffen/vorlage.jfs), by its name: one picture over all of a weapon that is seen from
/// a hand's breadth (tools/teilen.py: VORLAGE, keep in step)
fn vorlage(name: &str) -> bool {
    name.starts_with("vorlage_")
}
const TEXEL_VORLAGE: u32 = 1024;
/// the levels of detail of a weapon with it, 50,000 triangles: how far the surface may be off (m).  Each is shown where that is less than UNSICHTBAR lines of a
/// view of 1080
const STUFEN_VORLAGE: [f64; 5] = [0.0003, 0.0008, 0.0022, 0.006, 0.016];
const UNSICHTBAR: f64 = 0.7;

/// (Munster) a node that is lettering, by its name.  A part that is lettering for the most of it gets its levels by the same measure: STUFEN are those of a car
/// of 4 m, on a sign of 60 cm their first one lost the dots of an Ü from six metres on, the second whole letters
fn beschriftung(node: &str) -> bool {
    ["schrift", "nummer", "zahl", "ziffer"].iter().any(|w| node.contains(w))
}
/// two places of its picture look alike whose colours differ by at most this (0 .. 255): no level keeps the seam between them
const GLEICH: f64 = 32.0;

/// a material by its name and its tint
struct Stoff {
    name: String,
    tint: [f32; 3],
    id: MaterialId,
    desc: MaterialDesc,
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
    /// (L1) the textures streamed by their size (None: each at its size, as before)
    pub strom: Option<MipStrom>,
    /// (L1) per material of `texturen` the streamed entry of each of its four textures
    strom_nr: Vec<[Option<usize>; 4]>,
    /// (L1) the entry the last texture made (textur)
    strom_neu: Option<usize>,
    /// (L2) the pictures a document's new materials take, read and unpacked beside each other before they go up (texturen)
    vorab: Vec<((usize, bool), Option<render3d::ktx2::Ktx2>)>,
    /// (L2, R1) the textures up by their file, as large as they went up: a picture two materials of other names take (a wreck's
    /// and its vehicle's, since part 1 one file in the world's `texturen`) goes up once; its bytes
    dateien: Vec<(String, u32, bool, TextureRef, u64)>,
    /// (the measurement) pictures that found their texture up already, their bytes
    pub geteilt: (u32, u64),
    /// (the measurement; L3, B8) the vertices that went up in 16 and in 32 bytes, the meshes of the latter
    pub ecken: [u64; 3],
}

/// (L1) the smallest size a streamed texture has on the GPU (render3d's smallest class)
const BASIS: u32 = 128;
/// (L2, R2) a wish asks for this many times the texels the screen needs (one level finer; two did not keep every still picture of
/// Munster the same either: what differs is not only the level)
const FEINER: u32 = 2;
/// (L1) texture bytes put up a frame at most, and files read at once
const STROM_BYTES: u64 = 6 << 20;
const STROM_FAEDEN: usize = 4;
/// (L1) frames a texture waits, wanted at half its size or less, before it goes smaller
const STROM_KLEINER: u32 = 120;

/// (L1) a streamed texture
pub struct MipEintrag {
    ordner: String,
    nr: usize,
    srgb: bool,
    verblassen: bool,
    /// the size it may come to (the Vorrat's choice for its material), the size it has on the GPU now
    pub voll: u32,
    pub jetzt: u32,
    id: TextureId,
    /// the UV's units per metre of the meshes that use it (the largest; 0: not known, it stays at BASIS until one says)
    pub dichte: f32,
    /// this frame's wish (0: nobody near), the frames it has wanted half of `jetzt` or less
    gewollt: u32,
    klein: u32,
    /// a file being read for it (the size)
    unterwegs: Option<u32>,
}

type Strahl = Arc<SpinLock<Option<Option<render3d::ktx2::Ktx2>>>>;

/// (L1) the streamed textures of a Vorrat and what is on its way
#[derive(Default)]
pub struct MipStrom {
    /// (L2) read and put up in the frame that wishes it (a run that draws only now and then), not on threads within a budget
    pub sofort: bool,
    pub eintraege: Vec<MipEintrag>,
    laufend: Vec<(usize, u32, Strahl)>,
    /// (the measurement) textures put up larger and smaller, their bytes, the frames that had to leave one for the next
    pub groesser: u64,
    pub kleiner: u64,
    pub hoch_bytes: u64,
    pub vertagt: u64,
}

impl MipStrom {
    /// bytes the streamed textures take on the GPU now (their levels; the arrays they lie in are larger)
    pub fn bytes(&self) -> u64 {
        self.eintraege.iter().map(|e| ktx_bytes(e.jetzt)).sum()
    }

    /// what they would take, each at its full size
    pub fn voll_bytes(&self) -> u64 {
        self.eintraege.iter().map(|e| ktx_bytes(e.voll)).sum()
    }

    /// how many are at less than their full size
    pub fn kleiner_als_voll(&self) -> usize {
        self.eintraege.iter().filter(|e| e.jetzt < e.voll).count()
    }

    /// a wish for entry k: `size` texels a side (rounded up to a power of two and (L2) one level finer, BASIS ..= its full size)
    pub fn wunsch(&mut self, k: usize, size: f64) {
        let Some(e) = self.eintraege.get_mut(k) else { return };
        let n = if size <= (BASIS / FEINER) as f64 { BASIS } else { FEINER * (size.min(4096.0) as u32).next_power_of_two() };
        e.gewollt = e.gewollt.max(n.min(e.voll));
    }
}

impl MipStrom {
    /// (L2) entry k's texture from now on these levels (faded first where its Vorrat fades): in its place, the materials that
    /// name it as they are (Renderer::replace_texture_levels)
    fn setzen(st: &mut MipStrom, r: &mut Renderer, k: usize, mut b: render3d::ktx2::Ktx2) -> gpu::Result<()> {
        let e = &mut st.eintraege[k];
        if e.verblassen {
            verblassen(&mut b);
        }
        b.with_levels(|l| r.replace_texture_levels(e.id, l))?;
        if b.size > e.jetzt {
            st.groesser += 1;
        } else {
            st.kleiner += 1;
        }
        st.hoch_bytes += ktx_bytes(b.size);
        (e.jetzt, e.klein) = (b.size, 0);
        Ok(())
    }
}

/// the bytes of a BC7 texture of n texels a side with all its levels
fn ktx_bytes(n: u32) -> u64 {
    let mut b = 0u64;
    let mut k = n.max(1);
    loop {
        let blocks = k.div_ceil(4) as u64;
        b += blocks * blocks * 16;
        if k == 1 {
            return b;
        }
        k /= 2;
    }
}

/// a KTX2's levels from `size` texels down (all of them when it is smaller)
fn ab(mut b: render3d::ktx2::Ktx2, size: u32) -> render3d::ktx2::Ktx2 {
    let ab = (0..b.levels.len()).find(|&l| b.size >> l <= size).unwrap_or(0);
    b.levels.drain(..ab);
    b.size >>= ab;
    b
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

/// a material's base colour picture at 512 texels a side or less, as RGBA8 (from the model's folder of pictures, else from its file)
fn farbe_klein(doc: &gltf::Document, ordner: &str, stoff: usize) -> Option<(usize, Vec<u8>)> {
    let nr = doc.textures.get(doc.materials.get(stoff)?.base_color_texture?.texture)?.image?;
    if let Some(b) = crate::welt::bild_in(ordner, nr, true) {
        let k = (0..b.levels.len()).find(|k| b.size >> k <= 512)?;
        let n = (b.size >> k).max(1);
        let p = if b.format == render3d::TexelFormat::Bc7 { render3d::bc7_to_rgba(&b.levels[k], n)? } else { b.levels[k].clone() };
        return Some((n as usize, p));
    }
    let img = doc.images.get(nr).filter(|i| i.width > 0 && i.width == i.height && !i.rgba.is_empty())?;
    let (w, _, p) = kleiner(img, 512);
    Some((w as usize, p))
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
        // ((L2, R1) the same file at the same size up already: that texture.  Not where its levels change after the upload: the
        // streamed ones (MipStrom) and the faded ones are each a texture of their own.  (L3, B1) asked before the file is read: of a
        // bake whose vehicles share their relief most of the pictures are up already)
        let datei = (self.strom.is_none() && !self.verblassen).then(|| crate::welt::bild_datei(ordner, nr, srgb));
        if let Some(d) = &datei {
            if let Some(x) = self.dateien.iter().find(|x| &x.0 == d && x.1 == n && x.2 == srgb) {
                self.geteilt.0 += 1;
                self.geteilt.1 += x.4;
                return Ok(Some(x.3));
            }
        }
        // ((L2) read already beside the others, texturen; a second material with the same picture reads it again)
        let b = match self.vorab.iter().position(|x| x.0 == (nr, srgb)) {
            Some(k) => self.vorab.swap_remove(k).1,
            None => crate::welt::bild_in(ordner, nr, srgb),
        };
        if let Some(b) = b {
            let voll = b.size.min(n.next_power_of_two());
            // ((L1) streamed: at BASIS first, the entry says where it comes from; a texture of BASIS or less as it is)
            let strom = self.strom.is_some() && voll > BASIS && b.format == render3d::TexelFormat::Bc7;
            let mut b = ab(b, if strom { BASIS } else { n });
            if self.verblassen {
                verblassen(&mut b);
            }
            let bytes = b.levels.iter().map(|l| l.len() as u64).sum::<u64>();
            self.texel += bytes;
            let id = b.with_levels(|l| r.add_texture_levels(l))?;
            if let (true, Some(st)) = (strom, self.strom.as_mut()) {
                st.eintraege.push(MipEintrag { ordner: String::from(ordner), nr, srgb, verblassen: self.verblassen, voll, jetzt: b.size, id, dichte: 0.0, gewollt: 0, klein: 0, unterwegs: None });
                self.strom_neu = Some(st.eintraege.len() - 1);
            }
            let t = TextureRef { texture: id, sampling: render3d::Sampling::LINEAR };
            if let Some(d) = datei {
                self.dateien.push((d, n, srgb, t, bytes));
            }
            return Ok(Some(t));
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
    /// (L2) `schon`: pictures a Lader read already on its thread (Fertig::bilder)
    fn texturen_mit(&mut self, r: &mut Renderer, doc: &gltf::Document, ordner: &str, schon: Vec<((usize, bool), Option<render3d::ktx2::Ktx2>)>) -> gpu::Result<()> {
        // ((L2) the pictures of the materials that are new, read and unpacked on threads first: textur takes them from there)
        let bild = |t: &Option<gltf::TextureRef>| t.and_then(|t| doc.textures.get(t.texture)).and_then(|x| x.image);
        let mut welche: Vec<(usize, bool)> = Vec::new();
        let mut neue: Vec<&str> = Vec::new();
        for m in &doc.materials {
            if self.texturen.iter().any(|t| t.0 == m.name) || neue.contains(&m.name.as_str()) {
                continue;
            }
            neue.push(&m.name);
            for (t, srgb) in [(&m.base_color_texture, true), (&m.normal_texture, false), (&m.metallic_roughness_texture, false)] {
                if let Some(i) = bild(t).filter(|i| !welche.contains(&(*i, srgb))) {
                    welche.push((i, srgb));
                }
            }
        }
        let mut fehlt: Vec<(usize, bool)> = welche.into_iter().filter(|w| !schon.iter().any(|x| x.0 == *w)).collect();
        // ((L3, B1) nor those another model brought up)
        if !fehlt.is_empty() && !self.dateien.is_empty() && self.strom.is_none() && !self.verblassen {
            let mut namen = crate::welt::bild_dateien(ordner, &fehlt).into_iter();
            fehlt.retain(|w| namen.next().is_none_or(|d| !self.dateien.iter().any(|x| x.0 == d && x.2 == w.1)));
        }
        let gelesen = crate::welt::bilder_in(ordner, &fehlt);
        self.vorab = schon;
        self.vorab.extend(fehlt.into_iter().zip(gelesen));
        let r = self.texturen_vorab(r, doc, ordner);
        self.vorab.clear();
        r
    }

    fn texturen_vorab(&mut self, r: &mut Renderer, doc: &gltf::Document, ordner: &str) -> gpu::Result<()> {
        for m in &doc.materials {
            if self.texturen.iter().any(|t| t.0 == m.name) {
                continue;
            }
            let n = if GROSS.contains(&m.name.as_str()) { TEXEL } else { TEXEL_KLEIN };
            // (Munster: a tank's paint covers some metres, its track and steel are seen from close by.  A vehicle by its folder too:
            // the materials of some are named shorter than their kind's file, `boxer_tarn` in gtk_boxer, and were loaded at a quarter
            // of their size, L1 18.12.2026)
            let n = if m.name.starts_with("panzer_") {
                TEXEL
            } else if ist_panzer(&m.name) || ordner.rsplit('/').next().is_some_and(ist_panzer) {
                if m.name.ends_with("_tarn") || m.name.ends_with("_lack") { 2 * TEXEL } else { TEXEL }
            } else {
                n
            };
            let n = if pflanze(&m.name) { TEXEL_PFLANZE } else if vorlage(&m.name) { TEXEL_VORLAGE } else { n.max(self.mindestens) };
            let mut nr = [None; 4];
            let mut eine = |v: &mut Vorrat, t: &Option<gltf::TextureRef>, n: u32, srgb: bool, k: usize| {
                v.strom_neu = None;
                let x = v.textur(r, doc, ordner, t, n, srgb);
                nr[k] = v.strom_neu.take();
                x
            };
            let t = [eine(self, &m.base_color_texture, n, true, 0)?, eine(self, &m.normal_texture, n, false, 1)?, eine(self, &m.metallic_roughness_texture, n / 2, false, 2)?, None];
            // (modeltool packs occlusion, roughness and metal into one picture)
            let t = [t[0], t[1], t[2], if m.occlusion_texture.is_some() { t[2] } else { None }];
            if m.occlusion_texture.is_some() {
                nr[3] = nr[2];
            }
            self.texturen.push((m.name.clone(), t));
            self.strom_nr.push(nr);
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
        // (Munster: leaves and blossom cut out of cards)
        mat.alpha_cutoff = (m.alpha_mode == gltf::AlphaMode::Mask).then_some(m.alpha_cutoff);
        let mut d = MaterialDesc::new(mat);
        d.double_sided = m.double_sided;
        d.blend = m.alpha_mode == gltf::AlphaMode::Blend;
        let id = r.add_material_desc(&d)?;
        self.stoffe.push(Stoff { name: m.name.clone(), tint, id, desc: d });
        Ok(id)
    }

    /// a material's name and what it was made of (the thermal picture lights it up and puts it back: bild_panzer.rs)
    pub fn beschreibung(&self, id: MaterialId) -> Option<(&str, MaterialDesc)> {
        self.stoffe.iter().find(|s| s.id == id).map(|s| (s.name.as_str(), s.desc))
    }

    /// (L1) the streamed entries of a material of the renderer's (empty: none, or not this Vorrat's)
    pub fn eintraege_von(&self, id: MaterialId) -> Vec<usize> {
        let Some(st) = self.stoffe.iter().find(|s| s.id == id) else { return Vec::new() };
        let Some(k) = self.texturen.iter().position(|t| t.0 == st.name) else { return Vec::new() };
        let mut v: Vec<usize> = self.strom_nr.get(k).map_or(Vec::new(), |n| n.iter().flatten().copied().collect());
        v.sort_unstable();
        v.dedup();
        v
    }

    /// (L1) the UV's density of a material's meshes (units per metre) for its streamed entries: the largest one counts
    fn dichte(&mut self, name: &str, d: f32) {
        let Some(k) = self.texturen.iter().position(|t| t.0 == name) else { return };
        let (Some(nr), Some(st)) = (self.strom_nr.get(k).copied(), self.strom.as_mut()) else { return };
        for e in nr.into_iter().flatten() {
            if let Some(e) = st.eintraege.get_mut(e) {
                e.dichte = e.dichte.max(d);
            }
        }
    }

    /// (L1) once a frame, after the wishes (MipStrom::wunsch): what came from the files goes up (within STROM_BYTES), the materials
    /// that name it take the new texture, the old one goes; what is wanted larger or (for a while) smaller is asked for
    pub fn stroemen(&mut self, r: &mut Renderer) -> gpu::Result<()> {
        let Some(st) = self.strom.as_mut() else { return Ok(()) };
        // ---- what has come
        let mut bytes = 0u64;
        let mut k = 0;
        while k < st.laufend.len() {
            let fertig = st.laufend[k].2.lock().take();
            let Some(b) = fertig else {
                k += 1;
                continue;
            };
            let (e, size, _) = st.laufend.remove(k);
            st.eintraege[e].unterwegs = None;
            let Some(b) = b else { continue };
            if bytes > 0 && bytes + ktx_bytes(size) > STROM_BYTES {
                // (the next frame: put back as if it had just come)
                let fach: Strahl = Arc::new(SpinLock::new(Some(Some(b))));
                st.eintraege[e].unterwegs = Some(size);
                st.laufend.insert(k, (e, size, fach));
                st.vertagt += 1;
                break;
            }
            bytes += ktx_bytes(b.size);
            MipStrom::setzen(st, r, e, b)?;
        }
        // ---- what is wanted: larger at once, smaller after a while
        let mut neu: Vec<(usize, u32)> = Vec::new();
        for (k, e) in st.eintraege.iter_mut().enumerate() {
            let w = e.gewollt.max(BASIS);
            e.gewollt = 0;
            e.klein = if w * 2 <= e.jetzt { e.klein + 1 } else { 0 };
            if e.unterwegs.is_none() && (w > e.jetzt || e.klein >= STROM_KLEINER) {
                neu.push((k, w));
            }
        }
        // ((L1) --mip-grundstufe: nothing larger, ever (what the base level alone looks like))
        if crate::flag("--mip-grundstufe") {
            neu.clear();
        }
        // (the largest wish first: what is nearest)
        neu.sort_unstable_by(|a, b| (b.1 as i64 - st.eintraege[b.0].jetzt as i64).cmp(&(a.1 as i64 - st.eintraege[a.0].jetzt as i64)));
        // ((L2) a run that draws now and then: read and up at once, every wish)
        if st.sofort {
            for (k, w) in neu {
                let e = &st.eintraege[k];
                if let Some(b) = crate::welt::bild_in(&e.ordner, e.nr, e.srgb).map(|b| ab(b, w)).filter(|b| b.size == w) {
                    MipStrom::setzen(st, r, k, b)?;
                }
            }
            return Ok(());
        }
        for (k, w) in neu {
            if st.laufend.len() >= STROM_FAEDEN {
                break;
            }
            let e = &mut st.eintraege[k];
            e.unterwegs = Some(w);
            let (ordner, nr, srgb) = (e.ordner.clone(), e.nr, e.srgb);
            let fach: Strahl = Arc::new(SpinLock::new(None));
            let f = fach.clone();
            let arbeit = move || {
                let b = crate::welt::bild_in(&ordner, nr, srgb).map(|b| ab(b, w)).filter(|b| b.size == w);
                *f.lock() = Some(b);
            };
            if plat::thread_spawn(1 << 20, Box::new(arbeit.clone())).is_none() {
                arbeit();
            }
            st.laufend.push((k, w, fach));
        }
        Ok(())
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

/// a group's triangles of one material with their levels of detail: each a list of triangles over the full level's vertices
/// (lib/geom's simplify collapses onto vertices that are there), and below which share of the view it is shown
struct FertigTeil {
    voll: Roh,
    stufen: Vec<(Vec<u32>, f32)>,
    /// how many vertices of the levels the full one did not have (added to it; none so far)
    fremd: usize,
    /// (L3, B8) the vertices as the graphics card gets them, in 16 bytes each (None: in 32, `voll`'s own)
    klein: Option<CompactVertices>,
    /// ((L3, B8) of a mesh that stays at 32 bytes beside others of 16) its places on their grid, as the graphics card gets them: its edges
    /// meet theirs as before.  Empty: `voll`'s own.  `voll` keeps the exact ones (Fertig::dreiecke and the like)
    rund: Vec<[f32; 3]>,
}

impl FertigTeil {
    /// from levels with vertices of their own: each is looked up in the full level by its bits
    fn aus(mut voll: Roh, stufen: &[(Roh, f32)]) -> FertigTeil {
        let key = |r: &Roh, i: usize| -> Option<[u32; 8]> {
            let (p, n, t) = (r.p.get(i)?, r.n.get(i)?, r.uv.get(i)?);
            Some([p[0], p[1], p[2], n[0], n[1], n[2], t[0], t[1]].map(f32::to_bits))
        };
        let mut nach: Vec<([u32; 8], u32)> = if stufen.is_empty() { Vec::new() } else { (0..voll.p.len()).filter_map(|i| Some((key(&voll, i)?, i as u32))).collect() };
        nach.sort_unstable();
        let (mut neu, mut fremd) = (Vec::with_capacity(stufen.len()), 0);
        for (z, unter) in stufen {
            let ix = z.ix.iter().filter_map(|&i| {
                let k = key(z, i as usize)?;
                Some(match nach.binary_search_by(|x| x.0.cmp(&k)) {
                    Ok(at) => nach[at].1,
                    Err(at) => {
                        fremd += 1;
                        let j = voll.p.len() as u32;
                        voll.p.push(z.p[i as usize]);
                        voll.n.push(z.n[i as usize]);
                        voll.uv.push(z.uv[i as usize]);
                        nach.insert(at, (k, j));
                        j
                    }
                })
            });
            neu.push((ix.collect(), *unter));
        }
        FertigTeil { voll, stufen: neu, fremd, klein: None, rund: Vec::new() }
    }

    /// the vertices in the order in which the levels need them, the coarsest first: a level's lie together, and a level
    /// that uses fewer than 65536 has indices of 16 bits whatever the full one has.  The triangles stay as they are
    fn ordnen(&mut self) {
        const JETZT: u32 = u32::MAX - 1;
        let n = self.voll.p.len();
        let (mut nach, mut von) = (vec![u32::MAX; n], Vec::with_capacity(n));
        let listen = self.stufen.iter().rev().map(|s| &s.0[..]).chain([&self.voll.ix[..]]);
        for ix in listen {
            // (within a level in the order they had: marked first, then taken in one go)
            for &i in ix {
                if let Some(z) = nach.get_mut(i as usize).filter(|z| **z == u32::MAX) {
                    *z = JETZT;
                }
            }
            for (i, z) in nach.iter_mut().enumerate().filter(|x| *x.1 == JETZT) {
                *z = von.len() as u32;
                von.push(i);
            }
        }
        // (what no triangle uses, at the end: the mesh's sphere holds it too)
        for (i, z) in nach.iter_mut().enumerate().filter(|x| *x.1 == u32::MAX) {
            *z = von.len() as u32;
            von.push(i);
        }
        let v = &mut self.voll;
        v.p = von.iter().map(|&i| v.p[i]).collect();
        v.n = von.iter().map(|&i| v.n[i]).collect();
        v.uv = von.iter().map(|&i| v.uv[i]).collect();
        for i in v.ix.iter_mut().chain(self.stufen.iter_mut().flat_map(|s| &mut s.0)) {
            *i = nach[*i as usize];
        }
    }
}

/// (L3, B8) a model's vertices in 16 bytes each, where a mesh's values allow it (render3d's compact.rs: a place off by 4 to 31 micrometres an
/// axis at most, the finer the smaller the model).  One grid for the whole model: places that are the same in two of its meshes stay the same,
/// no seam opens.  The uv of a part count its metres from the model's middle and more: each connected part goes to the texture's first repeat,
/// which changes nothing in the picture (these textures all repeat) and leaves finer steps.  Plants stay as they are: their leaves have their
/// shade in u's whole numbers (render3d's Leaves), and they are few
fn verkleinern(gruppen: &mut [(String, Vec<FertigTeil>)], doc: &gltf::Document) {
    if gruppen.iter().flat_map(|g| &g.1).any(|t| doc.materials.get(t.voll.stoff).is_some_and(|m| pflanze(&m.name))) {
        return;
    }
    let Some(raster) = CompactGrid::of(gruppen.iter().flat_map(|g| &g.1).flat_map(|t| &t.voll.p)) else { return };
    for t in gruppen.iter_mut().flat_map(|g| &mut g.1) {
        let listen: Vec<&[u32]> = core::iter::once(&t.voll.ix[..]).chain(t.stufen.iter().map(|s| &s.0[..])).collect();
        render3d::center_uvs(&mut t.voll.uv, &listen);
        t.klein = CompactVertices::new(&t.voll.p, &t.voll.n, &t.voll.uv, raster);
        if t.klein.is_none() {
            t.rund = t.voll.p.iter().map(|p| raster.nearest(*p)).collect();
        }
    }
}

/// a model's file read and its groups made, without the GPU: what a thread does
pub struct Fertig {
    pub doc: gltf::Document,
    /// where it was read (its textures lie there)
    pub ordner: String,
    gruppen: Vec<(String, Vec<FertigTeil>)>,
    /// (L2) the pictures of its materials whose names no model before it in its Lader had, read and unpacked on the Lader's
    /// thread (Vorrat::texturen takes them)
    bilder: SpinLock<Vec<((usize, bool), Option<render3d::ktx2::Ktx2>)>>,
}

impl Fertig {
    /// (Munster) every part's material, its places at full detail and its coarser levels: below which share of the view's height one takes over, the places
    /// its triangles still have
    pub fn stufen(&self) -> impl Iterator<Item = (&str, &[[f32; 3]], Vec<(f32, Vec<[f32; 3]>)>)> + '_ {
        self.gruppen.iter().flat_map(|g| &g.1).filter_map(|t| {
            let orte = |ix: &[u32]| ix.iter().filter_map(|&i| t.voll.p.get(i as usize).copied()).collect();
            Some((self.doc.materials.get(t.voll.stoff)?.name.as_str(), t.voll.p.as_slice(), t.stufen.iter().map(|(ix, unter)| (*unter, orte(ix))).collect()))
        })
    }

    /// (Munster) a group's triangles at full detail
    pub fn dreiecke(&self, name: &str) -> Vec<[[f32; 3]; 3]> {
        let teile = self.gruppen.iter().filter(|g| g.0 == name).flat_map(|g| &g.1);
        teile.flat_map(|t| t.voll.ix.chunks_exact(3).map(|i| [t.voll.p[i[0] as usize], t.voll.p[i[1] as usize], t.voll.p[i[2] as usize]])).collect()
    }

    /// (the display's small pictures, hud_mini.rs) the triangles of a group (None: of all) at full detail: the material's name, the corners,
    /// the normal
    pub fn je_dreieck(&self, name: Option<&str>, f: &mut dyn FnMut(&str, [[f32; 3]; 3], [f32; 3])) {
        for t in self.gruppen.iter().filter(|g| name.is_none_or(|n| g.0 == n)).flat_map(|g| &g.1) {
            let stoff = self.doc.materials.get(t.voll.stoff).map_or("", |m| m.name.as_str());
            for i in t.voll.ix.chunks_exact(3) {
                let k = [i[0] as usize, i[1] as usize, i[2] as usize];
                let n = core::array::from_fn(|a| (t.voll.n[k[0]][a] + t.voll.n[k[1]][a] + t.voll.n[k[2]][a]) / 3.0);
                f(stoff, k.map(|k| t.voll.p[k]), n);
            }
        }
    }

    /// (military round 3) every group's triangles at full detail by their material: the group's name, the material's number in `doc`
    pub fn netze(&self) -> Vec<(String, usize, Vec<[[f32; 3]; 3]>)> {
        let dreieck = |v: &Roh, i: &[u32]| [v.p[i[0] as usize], v.p[i[1] as usize], v.p[i[2] as usize]];
        self.gruppen.iter().flat_map(|g| g.1.iter().map(move |t| (g.0.clone(), t.voll.stoff, t.voll.ix.chunks_exact(3).map(|i| dreieck(&t.voll, i)).collect()))).collect()
    }

    /// (Munster) another group: one's mirror image, front to back
    pub fn spiegeln(&mut self, von: &str, name: &str) {
        let Some(g) = self.gruppen.iter().find(|g| g.0 == von) else { return };
        let dreh = |ix: &[u32]| -> Vec<u32> { ix.chunks_exact(3).flat_map(|i| [i[0], i[2], i[1]]).collect() };
        let um = |r: &Roh| Roh {
            stoff: r.stoff,
            p: r.p.iter().map(|p| [p[0], p[1], -p[2]]).collect(),
            n: r.n.iter().map(|p| [p[0], p[1], -p[2]]).collect(),
            uv: r.uv.clone(),
            ix: dreh(&r.ix),
        };
        let teile = g.1.iter().map(|t| {
            let voll = um(&t.voll);
            let klein = t.klein.as_ref().and_then(|k| CompactVertices::new(&voll.p, &voll.n, &voll.uv, k.grid()));
            FertigTeil { voll, stufen: t.stufen.iter().map(|(r, u)| (dreh(r), *u)).collect(), fremd: 0, klein, rund: t.rund.iter().map(|p| [p[0], p[1], -p[2]]).collect() }
        }).collect();
        self.gruppen.push((String::from(name), teile));
    }
}

/// (Munster) a model's groups with their levels as they were worked out once, beside the model (tools/munster.py has them written)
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

/// (L2) the same as version 3 of lib/game's cell file (cellfile/levels.rs): each group's meshes with their values' exact bits,
/// their levels as triangles over the full level's vertices, Zstandard; a tenth of fertig.bin.  Read on the Lader's thread
const FERTIG3: &str = "fertig.cell";

/// the groups written by `fertig_schreiben` (None: not there or not whole); (L2) version 3 first, a fertig.bin of a bake
/// from before as it was
fn fertig_lesen(ordner: &str) -> Option<Vec<(String, Vec<FertigTeil>)>> {
    if let Some(b) = plat::read_file(&format!("{ordner}/{FERTIG3}")) {
        return fertig3_lesen(&b);
    }
    fertig_bin_lesen(ordner)
}

/// (L2) the groups of a fertig.cell
fn fertig3_lesen(b: &[u8]) -> Option<Vec<(String, Vec<FertigTeil>)>> {
    let mut lc = game::cellfile::LeveledCell::decode(b).ok()?;
    let mut netze: Vec<Option<game::cellfile::CellMesh>> = lc.cell.meshes.into_iter().map(Some).collect();
    let mut gruppen = Vec::with_capacity(lc.groups.len());
    for g in lc.groups {
        let mut teile = Vec::with_capacity(g.parts.len());
        for p in g.parts {
            // (each mesh in one part)
            let m = netze.get_mut(p.mesh as usize)?.take()?;
            let n = m.positions.len();
            if m.normals.len() != n || m.uvs.len() != n {
                return None;
            }
            let stufen: Vec<(Vec<u32>, f32)> = lc.levels.get_mut(p.mesh as usize)?.drain(..).map(|l| (l.indices, l.below)).collect();
            if m.indices.iter().chain(stufen.iter().flat_map(|s| &s.0)).any(|&i| i as usize >= n) {
                return None;
            }
            teile.push(FertigTeil { voll: Roh { stoff: p.material as usize, p: m.positions, n: m.normals, uv: m.uvs, ix: m.indices }, stufen, fremd: 0, klein: None, rund: Vec::new() });
        }
        gruppen.push((g.name, teile));
    }
    Some(gruppen)
}

/// (L2) the groups as a fertig.cell -> its bytes and how many vertices of the levels the full level did not have (they are
/// added to it; lib/geom's simplify collapses onto vertices that are there, so none so far)
fn fertig3_bytes(gruppen: &[(String, Vec<FertigTeil>)]) -> Result<(Vec<u8>, usize), String> {
    use game::cellfile::{CellCodec, CellData, CellMesh, CompactOptions, GroupPart, LevelOptions, LeveledCell, MeshLevel, ModelGroup};
    let mut lc = LeveledCell::new(CellData::new(game::cells::CellId::new(0, 0), 1.0));
    let mut fremd = 0usize;
    for (name, teile) in gruppen {
        let mut parts = Vec::new();
        for t in teile {
            let v = &t.voll;
            let voll = CellMesh { positions: v.p.clone(), normals: v.n.clone(), uvs: v.uv.clone(), indices: v.ix.clone() };
            let levels = t.stufen.iter().map(|(ix, unter)| MeshLevel { below: *unter, indices: ix.clone() }).collect();
            fremd += t.fremd;
            parts.push(GroupPart { mesh: lc.cell.meshes.len() as u32, material: v.stoff as u32 });
            lc.cell.meshes.push(voll);
            lc.levels.push(levels);
        }
        lc.groups.push(ModelGroup { name: name.clone(), parts });
    }
    let o = LevelOptions { compact: CompactOptions { codec: CellCodec::Zstd(19), ..CompactOptions::default() }, exact: true };
    Ok((lc.encode(&o).map_err(|e| format!("{e}"))?, fremd))
}

/// the groups of a fertig.bin (a bake from before L2)
fn fertig_bin_lesen(ordner: &str) -> Option<Vec<(String, Vec<FertigTeil>)>> {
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
            teile.push(FertigTeil::aus(voll, &stufen));
        }
        gruppen.push((name, teile));
    }
    Some(gruppen)
}

/// game2 --modell-fertig: the groups of one model with their levels worked out and written beside it -> bytes.  (L2) As a
/// fertig.cell (version 3); a model baked before, whose glTF has kept only its materials, has its fertig.bin made into one
/// (tools/munster.py removes the fertig.bin then).  Prints the vertices of the levels the full level did not have
pub fn fertig_schreiben(ordner: &str, gruppe: &Gruppierung) -> Result<usize, String> {
    let doc = crate::welt::glb_wenn_da(ordner)?.ok_or_else(|| format!("{ordner}: kein Modell"))?;
    let gruppen = if doc.meshes.is_empty() {
        fertig_bin_lesen(ordner).ok_or_else(|| format!("{ordner}: weder Netze noch {FERTIG}"))?
    } else {
        Modell::rechnen(&doc, gruppe, ordner)
    };
    let (b, fremd) = fertig3_bytes(&gruppen)?;
    if fremd > 0 {
        crate::out(&format!("{ordner}: {fremd} Ecken der Stufen nicht in der vollen Stufe (angehängt)\n"));
    }
    // (what is drawn of it at rest from so far away: each part's level by its own share of the view's height, at the eye's 55 degrees)
    let gross = |t: &FertigTeil| t.voll.p.iter().fold(None, |k: Option<([f32; 3], [f32; 3])>, p| Some(k.map_or((*p, *p), |(a, b)| ([0, 1, 2].map(|i| a[i].min(p[i])), [0, 1, 2].map(|i| b[i].max(p[i]))))))
        .map_or(0.0, |(a, b)| Vec3::new((b[0] - a[0]) as f64, (b[1] - a[1]) as f64, (b[2] - a[2]) as f64).length() as f32);
    let teile: Vec<(f32, &FertigTeil)> = gruppen.iter().flat_map(|(_, t)| t).map(|t| (gross(t), t)).collect();
    let aus = |weit: f32| teile.iter().map(|(b, t)| t.stufen.iter().rev().find(|(_, unter)| *unter > b / (1.041 * weit)).map_or(t.voll.ix.len(), |(ix, _)| ix.len()) / 3).sum::<usize>();
    let z: Vec<String> = [0.3, 1.0, 3.0, 10.0, 30.0, 100.0].iter().map(|m| format!("{} aus {m} m", aus(*m))).collect();
    crate::out(&format!("{ordner}: Dreiecke {}\n", z.join(", ")));
    if plat::write_file(&format!("{ordner}/{FERTIG3}"), &b) { Ok(b.len()) } else { Err(format!("{ordner}: lässt sich nicht schreiben")) }
}

/// (before L2) the groups as fertig.bin (game2 --modell-fertig --fertig-bin: what bakes before L2 have) -> bytes
pub fn fertig_bin_schreiben(ordner: &str, gruppe: &Gruppierung) -> Result<usize, String> {
    let doc = crate::welt::glb_wenn_da(ordner)?.ok_or_else(|| format!("{ordner}: kein Modell"))?;
    let gruppen = Modell::rechnen(&doc, gruppe, ordner);
    let mut o: Vec<u8> = KOPF.to_vec();
    o.extend((gruppen.len() as u32).to_le_bytes());
    for (name, teile) in &gruppen {
        o.extend((name.len() as u32).to_le_bytes());
        o.extend(name.as_bytes());
        o.extend((teile.len() as u32).to_le_bytes());
        for t in teile {
            roh_schreiben(&t.voll, &mut o);
            o.extend((t.stufen.len() as u32).to_le_bytes());
            for (ix, unter) in &t.stufen {
                o.extend(unter.to_bits().to_le_bytes());
                // (there each level has vertices of its own)
                let v = &t.voll;
                let mut da = ix.clone();
                da.sort_unstable();
                da.dedup();
                let von = |i: &u32| *i as usize;
                let nach = |i: &u32| da.binary_search(i).unwrap_or(0) as u32;
                roh_schreiben(&Roh { stoff: v.stoff, p: da.iter().map(|i| v.p[von(i)]).collect(), n: da.iter().map(|i| v.n[von(i)]).collect(), uv: da.iter().map(|i| v.uv[von(i)]).collect(), ix: ix.iter().map(nach).collect() }, &mut o);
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
    /// (L2) the names of the materials whose pictures a thread reads already (a Lader of one model reads none: its Vorrat knows
    /// which it has); (L3, B1) the files a thread reads already: a picture many models share is read once
    namen: Arc<SpinLock<(Vec<String>, Vec<String>)>>,
}

impl Lader {
    /// the models' folders and how their parts are grouped (None: the document alone)
    pub fn neu(auftraege: Vec<(String, Option<Gruppierung>)>) -> Lader {
        let mut l = Lader { auftraege, laufend: Vec::new(), weiter: 0, namen: Arc::new(SpinLock::new((Vec::new(), Vec::new()))) };
        l.anstossen();
        l
    }

    fn anstossen(&mut self) {
        while self.laufend.len() < NEBENEINANDER && self.weiter < self.auftraege.len() {
            let (pfad, gruppe) = self.auftraege[self.weiter].clone();
            self.weiter += 1;
            let fach: Fach = Arc::new(SpinLock::new(None));
            let f = fach.clone();
            let namen = (self.auftraege.len() > 1).then(|| self.namen.clone());
            let arbeit = move || {
                let d = crate::welt::glb_wenn_da(&pfad).map(|d| {
                    d.map(|doc| {
                        // ((L2) the pictures of the materials no model before had, read and unpacked here, beside the main thread)
                        let mut welche: Vec<(usize, bool)> = Vec::new();
                        if let Some(namen) = &namen {
                            let mut n = namen.lock();
                            for m in &doc.materials {
                                if n.0.contains(&m.name) {
                                    continue;
                                }
                                n.0.push(m.name.clone());
                                for (t, srgb) in [(&m.base_color_texture, true), (&m.normal_texture, false), (&m.metallic_roughness_texture, false)] {
                                    if let Some(i) = t.and_then(|t| doc.textures.get(t.texture)).and_then(|x| x.image).filter(|i| !welche.contains(&(*i, srgb))) {
                                        welche.push((i, srgb));
                                    }
                                }
                            }
                            drop(n);
                            let mut dateien = crate::welt::bild_dateien(&pfad, &welche).into_iter();
                            let mut n = namen.lock();
                            welche.retain(|_| dateien.next().is_none_or(|d| !n.1.contains(&d) && { n.1.push(d); true }));
                        }
                        let gelesen = crate::welt::bilder_in(&pfad, &welche);
                        let bilder = SpinLock::new(welche.into_iter().zip(gelesen).collect());
                        let mut gruppen = gruppe.as_ref().map_or(Vec::new(), |g| fertig_lesen(&pfad).unwrap_or_else(|| Modell::rechnen(&doc, g, &pfad)));
                        gruppen.iter_mut().flat_map(|g| &mut g.1).for_each(FertigTeil::ordnen);
                        if !crate::flag("--ecken32") {
                            verkleinern(&mut gruppen, &doc);
                        }
                        Fertig { gruppen, doc, ordner: pfad.clone(), bilder }
                    })
                });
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

/// (the terrain wave) a model read with no coarser levels worked out: it brings its own, or a far picture takes over early
pub fn roh_lesen(ordner: &str, gruppe: &Gruppierung) -> Result<Option<Fertig>, String> {
    Ok(crate::welt::glb_wenn_da(ordner)?.map(|doc| Fertig { gruppen: Modell::rechnen_mit(&doc, gruppe, ordner, false), doc, ordner: String::from(ordner), bilder: SpinLock::new(Vec::new()) }))
}

/// (military round 3) room for the next models before they need it, `da` of `von` of them being up: what grows by itself doubles and holds the
/// old and the new for a moment -- with 258 vehicles on the training area that were 6.1 GB on the card while it loaded, 3.9 GB afterwards.
/// From a quarter on what is up says how much it will be (an eighth more stays for the ground and for play: Renderer::trim leaves that much),
/// before that and beyond it half as much again.  Only for a world that is put up at once (the town reserves what its cells need: szene.rs)
pub fn platz(r: &mut Renderer, da: usize, von: usize) -> gpu::Result<()> {
    let soll = |hat: u32, platz: u32, rand: u32| {
        if hat == 0 || platz.saturating_sub(hat) >= rand {
            return 0;
        }
        let knapp = hat + hat / 10 + rand;
        match da < von {
            true if da * 4 >= von => ((hat as f64 * von as f64 / da as f64 * 1.12) as u32).max(knapp),
            true => hat + hat / 2 + 2 * rand,
            false => knapp,
        }
    };
    let p = r.pool_use();
    r.reserve_meshes(soll(p[0].0, p[0].1, 500_000), soll(p[1].0, p[1].1, 1_500_000), soll(p[2].0, p[2].1, 1_500_000))?;
    for (groesse, farbe, hat, platz, _) in r.texture_classes() {
        r.reserve_textures(groesse, farbe, soll(hat, platz, if groesse < 1024 { 32 } else { 16 }))?;
    }
    Ok(())
}

impl Modell {
    /// a document's parts grouped by `gruppe`, with their levels of detail
    fn rechnen(doc: &gltf::Document, gruppe: &Gruppierung, ordner: &str) -> Vec<(String, Vec<FertigTeil>)> {
        Modell::rechnen_mit(doc, gruppe, ordner, true)
    }

    fn rechnen_mit(doc: &gltf::Document, gruppe: &Gruppierung, ordner: &str, groeber: bool) -> Vec<(String, Vec<FertigTeil>)> {
        // (the colours of the materials whose levels ask for them: a side's texels and the picture)
        let mut farben: Vec<Option<Option<(usize, Vec<u8>)>>> = vec![None; doc.materials.len()];
        let mut roh: Vec<(String, Vec<Roh>)> = Vec::new();
        // (of each part: how many of its indices are lettering)
        let mut schrift: Vec<Vec<usize>> = Vec::new();
        for i in doc.instances(None) {
            let Some(g) = gruppe(&doc.nodes[i.node].name) else { continue };
            let Some(pr) = doc.meshes.get(i.mesh).and_then(|m| m.primitives.get(i.primitive)) else { continue };
            let k = match roh.iter().position(|x| x.0 == g) {
                Some(k) => k,
                None => {
                    roh.push((g, Vec::new()));
                    schrift.push(Vec::new());
                    roh.len() - 1
                }
            };
            let stoff = pr.material.unwrap_or(0);
            let liste = &mut roh[k].1;
            let t = match liste.iter().position(|x| x.stoff == stoff) {
                Some(t) => t,
                None => {
                    liste.push(Roh { stoff, ..Roh::default() });
                    schrift[k].push(0);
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
            schrift[k][t] += if beschriftung(&doc.nodes[i.node].name) { pr.indices.len() } else { 0 };
        }
        let mut gruppen = Vec::new();
        let ist_munster = ordner.rsplit('/').next().is_some_and(|n| n.starts_with("munster_"));
        for ((name, liste), schrift) in roh.into_iter().zip(schrift) {
            let mut teile = Vec::new();
            for (z, schrift) in liste.into_iter().zip(schrift) {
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
                // (Munster: cards of leaves are not joined into fewer: their far picture comes early)
                let karten = doc.materials.get(z.stoff).is_some_and(|m| pflanze(&m.name));
                // (and our own sight on such a weapon by the same measure: a mesh of its own, small as it is)
                let waffe = doc.materials.iter().any(|m| vorlage(&m.name));
                let fein = waffe || ist_munster && schrift * 2 > z.ix.len();
                if fein {
                    let b = g.bounds().map_or(0.0, |b| (b.max - b.min).length());
                    let farbe = farben[z.stoff].get_or_insert_with(|| waffe.then(|| farbe_klein(doc, ordner, z.stoff)).flatten());
                    let bild = farbe.as_ref().map(|(n, rgba)| geom::simplify::Picture { n: *n, rgba, alike: GLEICH });
                    for ab in STUFEN_VORLAGE {
                        let mut o = geom::simplify::Options::new(4);
                        o.max_distance = ab;
                        // (and nothing across the slots of a handguard)
                        o.two_sided = true;
                        // (a piece that is gone is off by half of itself)
                        o.drop_below = 2.0 * ab;
                        let Ok(s) = geom::simplify::simplify_across_seams(&g, &o, 2.0 * ab, bild.as_ref()) else { break };
                        let n = s.mesh.indices.len() / 3;
                        if n == 0 {
                            break;
                        }
                        if n * 5 > vor * 4 {
                            continue;
                        }
                        let unter = (UNSICHTBAR * b / (1080.0 * ab)).min(4.0) as f32;
                        // (lettering is not drawn at all below WEG, a weapon's part below its share of that)
                        if unter <= if waffe { 0.1 * WEG } else { WEG } {
                            break;
                        }
                        // (on something large even this one is good at any distance: it takes the finer one's place)
                        if stufen.last().is_some_and(|s: &(Roh, f32)| s.1 <= unter) {
                            stufen.pop();
                        }
                        stufen.push((Roh { stoff: z.stoff, p: s.mesh.positions_f32(), n: s.mesh.normals_f32(), uv: s.mesh.uvs_f32(), ix: s.mesh.indices.clone() }, unter));
                        vor = n;
                    }
                }
                for (anteil, fehler, unter) in STUFEN {
                    if dreiecke < 150 || karten || fein || !groeber {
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
                teile.push(FertigTeil::aus(z, &stufen));
            }
            gruppen.push((name, teile));
        }
        gruppen
    }

    /// what a Lader read, its textures and meshes onto the GPU -> the model and its materials
    pub fn neu(r: &mut Renderer, v: &mut Vorrat, f: &Fertig) -> Result<Modell, String> {
        let e = |x: gpu::GpuError| format!("{x}");
        let schon = core::mem::take(&mut *f.bilder.lock());
        v.texturen_mit(r, &f.doc, &f.ordner, schon).map_err(e)?;
        let mut gruppen = Vec::new();
        // (Munster: a tank's groups are from a link of 73 cm to a hull of 7 m; the shares of STUFEN and WEG are those of a car of 4 m)
        let klein = f.ordner.rsplit('/').next().is_some_and(ist_panzer);
        // (Munster: a weapon after J4FF's model goes as a whole, its sight not before its barrel)
        let laenge = |teile: &mut dyn Iterator<Item = &FertigTeil>| {
            let mut k = [(f32::MAX, f32::MIN); 3];
            teile.flat_map(|t| &t.voll.p).for_each(|p| (0..3).for_each(|i| k[i] = (k[i].0.min(p[i]), k[i].1.max(p[i]))));
            k.iter().map(|(a, b)| b - a).fold(0.0, f32::max)
        };
        let ganz = f.doc.materials.iter().any(|m| vorlage(&m.name)).then(|| laenge(&mut f.gruppen.iter().flat_map(|g| &g.1)));
        for (name, liste) in &f.gruppen {
            let mut teile = Vec::new();
            let ecken = || liste.iter().flat_map(|t| t.voll.p.iter());
            let lang = (0..3).map(|k| ecken().map(|p| p[k]).fold(f32::MIN, f32::max) - ecken().map(|p| p[k]).fold(f32::MAX, f32::min)).fold(0.0, f32::max);
            let massstab = if klein { (lang / 4.0).min(1.0) } else { 1.0 };
            for t in liste {
                // ((L1) the streamed textures: how many units of the UV a metre of this mesh has)
                if v.strom.is_some() {
                    if let Some(m) = f.doc.materials.get(t.voll.stoff) {
                        v.dichte(&m.name, uv_dichte(&t.voll));
                    }
                }
                v.dreiecke += t.voll.ix.len() as u64 / 3;
                // (the levels take the full one's vertices: half of what the vehicles' meshes took were copies of them)
                let z = &t.voll;
                let orte = if t.rund.is_empty() { &z.p } else { &t.rund };
                let netz = |ix| MeshData { positions: orte, normals: &z.n, uvs: &z.uv, indices: ix };
                let voll = match &t.klein {
                    Some(k) => r.add_compact_mesh(k, &z.ix),
                    None => r.add_mesh(&netz(&z.ix)),
                }.map_err(e)?;
                v.ecken[usize::from(t.klein.is_none())] += z.p.len() as u64;
                v.ecken[2] += u64::from(t.klein.is_none());
                let mut lods: Vec<Lod> = Vec::new();
                for (ix, unter) in t.stufen.iter().filter(|_| !(ganz.is_some() && crate::flag("--waffen-voll"))) {
                    lods.push(Lod { mesh: Some(r.add_mesh_level(voll, &netz(ix)).map_err(e)?), below: *unter * massstab });
                }
                let weg = ganz.map_or(massstab, |g| laenge(&mut core::iter::once(t)) / g.max(1e-3));
                lods.push(Lod { mesh: None, below: WEG * weg });
                r.set_lods(voll, &lods).map_err(e)?;
                teile.push((voll, t.voll.stoff));
            }
            gruppen.push(Gruppe { name: name.clone(), teile });
        }
        Ok(Modell { gruppen })
    }
}

/// (L1) the units of the UV per metre of a mesh: the root of its triangles' area in the UV over their area in space (0: none)
fn uv_dichte(z: &Roh) -> f32 {
    let (mut a_uv, mut a_w) = (0.0f64, 0.0f64);
    for i in z.ix.chunks_exact(3) {
        let (p, q) = (|k: usize| z.p[i[k] as usize], |k: usize| z.uv[i[k] as usize]);
        let (a, b, c) = (p(0), p(1), p(2));
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]].map(|x| x as f64);
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]].map(|x| x as f64);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        a_w += 0.5 * physics::math::sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]);
        let (s, t, w) = (q(0), q(1), q(2));
        a_uv += 0.5 * (((t[0] - s[0]) * (w[1] - s[1]) - (w[0] - s[0]) * (t[1] - s[1])) as f64).abs();
    }
    if a_w > 1e-9 { physics::math::sqrt(a_uv / a_w) as f32 } else { 0.0 }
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
        let schon = core::mem::take(&mut *f.bilder.lock());
        v.texturen_mit(r, doc, &f.ordner, schon).map_err(|e| format!("{e}"))?;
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
