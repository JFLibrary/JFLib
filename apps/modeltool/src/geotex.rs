// geotex -- (GAME2 before wave 5, S33) modeltool --texturen: the generated textures of a world, each made once (README, "Der
// Vorrat").  The bake of a cell used to make all of its scene's textures anew, only to find by their texels that the world had
// them: three quarters of the time of the town's scripts.
//
//   modeltool --texturen [--tex N] [--bc7 schnell|normal|gruendlich|aus] --textur ORT=SCHLUESSEL [--textur ...]
//        per texture (the generator's key, texgen::TexSpec::key) its three maps at N texels (1024 unless set) as they come out
//        of the scene's glTF, encoded as a bake of the scene would, into ORT.farbe.ktx2, ORT.normale.ktx2, ORT.orm.ktx2, and last
//        ORT.txt, what they are (geodatei::TexDatei): a texture without its .txt is not finished

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::geodatei::{KARTEN, TexDatei, TexKarte, arg, args_of, hex, write_whole};
use crate::host::{MaterialDef, Model, Part};
use crate::out;
use crate::texgen::{TexCache, TexSpec};
use crate::texkern::DocTextures;
use crate::texquelle::TexSource;

/// the glTF of a model with this one texture: its images are the maps as every scene has them (export_rich writes them as PNG,
/// the reader decodes them)
pub fn doc_of(spec: &TexSpec, tex: usize, cache: &mut TexCache) -> Result<(gltf::Document, bool), String> {
    let mesh = geom::cuboid(1.0, 1.0, 1.0).map_err(|e| String::from(e.message()))?;
    let m = MaterialDef { name: String::from("textur"), color: [1.0; 3], roughness: 1.0, metallic: 0.0, texture: Some(spec.clone()), alpha: 1.0 };
    let model = Model { name: String::from("textur"), parts: vec![Part { name: String::from("teil"), mesh, material: 0, own_uv: false, skin: None }], materials: vec![m], ..Model::default() };
    let glb = crate::export_rich::glb(&model, cache, tex)?;
    let doc = gltf::load(&glb, &mut |_| None, &gltf::Limits::DEFAULT).map_err(|e| format!("das glTF: {e:?}"))?;
    if doc.images.len() != 3 {
        return Err(format!("{} Bilder statt drei", doc.images.len()));
    }
    let cutout = doc.materials.first().is_some_and(|m| m.alpha_mode == gltf::AlphaMode::Mask);
    Ok((doc, cutout))
}

/// a texture's three files and what they are
pub fn make(spec: &TexSpec, tex: usize, bc7: Option<u32>) -> Result<(TexDatei, [Vec<u8>; 3]), String> {
    let mut cache = TexCache::new();
    let (doc, cutout) = doc_of(spec, tex, &mut cache)?;
    let mut d = TexDatei { spec: spec.key(), size: doc.images[0].width, cutout, karten: Default::default() };
    let mut files: [Vec<u8>; 3] = Default::default();
    let mut t = DocTextures::new(bc7);
    for k in 0..3 {
        let im = &doc.images[k];
        let mut texels = Vec::with_capacity(im.rgba.len() + 8);
        texels.extend_from_slice(&im.width.to_le_bytes());
        texels.extend_from_slice(&im.height.to_le_bytes());
        texels.extend_from_slice(&im.rgba);
        // (the colour is sRGB, the others linear; the glTF's one sampler is linear)
        let key = t.key(&doc, k, k == 0, false)?;
        let (fnv, bytes) = t.file()?;
        d.karten[k] = TexKarte { texel: hex(&crypto::sha2::sha256(&texels)), key, fnv, sha: hex(&crypto::sha2::sha256(&bytes)), len: bytes.len() as u64 };
        files[k] = bytes;
    }
    Ok((d, files))
}

/// modeltool --texturen ...: 0, 1 a texture could not be made, 2 usage or a file not written
pub fn command(args: &[String]) -> i32 {
    let tex = arg(args, "--tex").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1024).clamp(16, 2048).next_power_of_two();
    let Some(bc7) = crate::texkern::bc7_level(arg(args, "--bc7").unwrap_or("normal")) else {
        out("modeltool: --bc7 schnell, normal, gruendlich oder aus\n");
        return 2;
    };
    for x in args_of(args, "--textur") {
        let Some((ort, spec)) = x.split_once('=').and_then(|(o, k)| TexSpec::parse(k).map(|s| (o, s))) else {
            out(&format!("modeltool: --textur ORT=SCHLUESSEL, nicht {x}\n"));
            return 2;
        };
        let t0 = plat::time_us();
        let (d, files) = match make(&spec, tex, bc7) {
            Ok(x) => x,
            Err(e) => {
                out(&format!("modeltool: die Textur {}: {e}\n", spec.kind));
                return 1;
            }
        };
        for (n, b) in KARTEN.iter().zip(&files) {
            if let Err(e) = write_whole(&format!("{ort}.{n}.ktx2"), b) {
                out(&format!("modeltool: {e}\n"));
                return 2;
            }
        }
        if let Err(e) = write_whole(&format!("{ort}.txt"), d.encode().as_bytes()) {
            out(&format!("modeltool: {e}\n"));
            return 2;
        }
        out(&format!("Textur {} ({} Texel): {:.1} MB in {:.2} s\n", spec.kind, d.size, files.iter().map(|b| b.len()).sum::<usize>() as f64 / 1e6, (plat::time_us() - t0) as f64 / 1e6));
    }
    0
}
