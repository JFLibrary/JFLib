// zellstufe -- (GAME2 before wave 5, S33) modeltool --zellteil: what a script built (geo.rs) into cells, the second stage of a
// bake (README, "Der Vorrat")
//
//   modeltool --zellteil ORDNER --geo DATEI [--geo-umgebung DATEI] --texturliste DATEI [--zelle M] [--eine-zelle X,Z] [--zusammen B]
//             [--einzeln X0,Y0,Z0,X1,Y1,Z1 ...] [--stufen] [--grenzen-offen] [--zellformat 1|2] [--normalen 8] [--lz4 | --zstd N]
//        bakes the .geo file as `modeltool SKRIPT.jfs --zellen` bakes the script (zellkern.rs) into a piece of a world: ORDNER/
//        teil.pack (the piece's own pack: its materials and textures in the order this scene has them, its cells), texturen.txt (a
//        line per texture of the pack: name, sRGB or not, the source's key, the file's hashes and length, the file), the cells
//        and their levels under cells/, bericht.txt (what the bake says).  --geo-umgebung: what another run built counts for the
//        collision's active edges only.  --texturliste: "ORT\tSCHLUESSEL" a line, where geotex.rs put the textures
//
// The piece knows nothing of the world it goes into: weltbau.rs numbers its materials and textures there.  So it depends on the
// two .geo files, the texels of its textures, the options and this program's code (stufen.rs: its sources), nothing else.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game::cellfile::cell_path;

use crate::geodatei::{Geo, KARTEN, TexDatei, arg, write_whole};
use crate::out;
use crate::texquelle::TexSource;
use crate::zellkern::{bake_doc_from, lod_path, options, summary};

/// the textures of a bake made before: per image of the document the store's texture and its map
struct Fertig {
    /// per image: (which of `texturen`, which map)
    images: Vec<(usize, usize)>,
    texturen: Vec<(String, TexDatei)>,
    last: u64,
}

impl TexSource for Fertig {
    fn same(&mut self, _: &gltf::Document, a: usize, b: usize) -> bool {
        let t = |i: usize| &self.texturen[self.images[i].0].1.karten[self.images[i].1].texel;
        t(a) == t(b)
    }

    fn key(&mut self, _: &gltf::Document, image: usize, srgb: bool, nearest: bool) -> Result<u128, String> {
        let (t, k) = self.images[image];
        // (geotex.rs makes a texture's colour in sRGB, its normals and the rest linear, with a linear sampler)
        if srgb != (k == 0) || nearest {
            return Err(format!("{} in einem anderen Farbraum oder ungefiltert", KARTEN[k]));
        }
        let m = &self.texturen[t].1.karten[k];
        self.last = m.fnv;
        Ok(m.key)
    }

    fn file(&mut self) -> Result<(u64, Vec<u8>), String> {
        Ok((self.last, Vec::new()))
    }
}

/// the document the glTF of this model gives when it is read again (export_rich::glb, gltf::load), its images without texels:
/// the checks compare the two
pub fn document(g: Geo, texturen: &[(String, TexDatei)]) -> Result<(gltf::Document, Vec<(usize, usize)>), String> {
    let mut doc = gltf::Document { version: String::from("2.0"), ..gltf::Document::default() };
    let mut images = Vec::new();
    for m in &g.materials {
        let mut d = gltf::Material {
            name: m.name.clone(),
            base_color_factor: [m.color[0], m.color[1], m.color[2], m.alpha],
            metallic_factor: m.metallic,
            roughness_factor: m.roughness,
            ..gltf::Material::default()
        };
        if !m.texture.is_empty() {
            let t = texturen.iter().position(|t| t.1.spec == m.texture).ok_or_else(|| format!("{}: die Textur {} fehlt in der Liste", m.name, m.texture))?;
            let tex = &texturen[t].1;
            let first = doc.images.len();
            for k in 0..3 {
                images.push((t, k));
                doc.images.push(gltf::Image { name: String::new(), width: tex.size, height: tex.size, rgba: Vec::new() });
                doc.textures.push(gltf::Texture { name: String::new(), image: Some(first + k), sampler: gltf::Sampler::DEFAULT });
            }
            let at = |k: usize| Some(gltf::TextureRef { texture: first + k, tex_coord: 0 });
            d.base_color_factor = [1.0, 1.0, 1.0, m.alpha];
            d.metallic_factor = 1.0;
            d.roughness_factor = 1.0;
            d.base_color_texture = at(0);
            d.normal_texture = at(1);
            d.metallic_roughness_texture = at(2);
            d.occlusion_texture = at(2);
            if tex.cutout {
                if m.alpha < 1.0 {
                    return Err(format!("{}: eine Textur, die ausschneidet, auf einem durchsichtigen Material", m.name));
                }
                d.alpha_mode = gltf::AlphaMode::Mask;
            }
        }
        if m.alpha < 1.0 {
            d.alpha_mode = gltf::AlphaMode::Blend;
            d.double_sided = true;
        }
        doc.materials.push(d);
    }
    let n = g.parts.len();
    for (i, p) in g.parts.into_iter().enumerate() {
        doc.meshes.push(gltf::Mesh {
            name: p.name.clone(),
            primitives: vec![gltf::Primitive { positions: p.positions, normals: p.normals, uvs: p.uvs, indices: p.indices, material: Some(p.material as usize), flat_normals: false, has_uvs: true }],
        });
        doc.nodes.push(gltf::Node { name: p.name, mesh: Some(i), children: Vec::new(), parent: None, local: gltf::IDENTITY, world: gltf::IDENTITY, light: None });
    }
    doc.scenes.push(gltf::SceneDef { name: g.name, nodes: (0..n).collect() });
    doc.scene = Some(0);
    Ok((doc, images))
}

/// --texturliste: "ORT\tSCHLUESSEL" a line -> (ORT, what ORT.txt says)
pub fn texturliste(text: &str) -> Result<Vec<(String, TexDatei)>, String> {
    let mut v = Vec::new();
    for l in text.lines() {
        let Some((ort, spec)) = l.split_once('\t') else { continue };
        let t = plat::read_file(&format!("{ort}.txt")).and_then(|b| String::from_utf8(b).ok()).ok_or_else(|| format!("kann {ort}.txt nicht lesen"))?;
        let d = TexDatei::decode(&t).map_err(|e| format!("{ort}.txt: {e}"))?;
        if d.spec != spec {
            return Err(format!("{ort}.txt ist eine andere Textur"));
        }
        v.push((String::from(ort), d));
    }
    Ok(v)
}

/// (foundation round) in a world without a collision the plates that are only walked on are nothing but a place, the one of the paving
/// on them: no face of theirs lifts or hides another
pub fn platten_leeren(g: &mut Geo) {
    let platte: Vec<bool> = g.parts.iter().map(|p| crate::zellkern::only_collision(g, p)).collect();
    for (p, _) in g.parts.iter_mut().zip(platte).filter(|(_, x)| *x) {
        p.indices.clear();
    }
}

fn bake(dir: &str, args: &[String]) -> Result<(), String> {
    let t0 = plat::time_us();
    let read = |f: &str| plat::read_file(f).ok_or_else(|| format!("kann {f} nicht lesen"));
    let geo = |f: &str| Geo::decode(&read(f)?).map_err(|e| format!("{f}: {e}"));
    let o = options(args)?;
    let mut g = geo(arg(args, "--geo").ok_or("--geo DATEI fehlt")?)?;
    let liste = read(arg(args, "--texturliste").ok_or("--texturliste DATEI fehlt")?)?;
    let texturen = texturliste(&String::from_utf8(liste).map_err(|_| "--texturliste: kein UTF-8")?)?;
    let beweglich = |p: &[[f32; 3]]| o.merge.is_some_and(|m| m.kept(&p.iter().map(|q| q.map(|x| x as f64)).collect::<Vec<_>>()));
    if o.no_collision {
        platten_leeren(&mut g);
    }
    // ((foundation round, S35) near pieces: two materials' surfaces in one plane a step apart, as the levels of detail needed it, and
    // nothing in them that nobody sees)
    let ebenen = o.piece.map(|_| crate::umgebung::trennen_geo(&mut g, &beweglich));
    let gesehen = o.piece.map(|_| {
        let t = plat::time_us();
        let durch: Vec<bool> = g.materials.iter().map(|m| m.alpha < 1.0 || texturen.iter().any(|t| t.1.spec == m.texture && t.1.cutout)).collect();
        (crate::verborgen::weglassen(&mut g, &durch, &beweglich), plat::time_us() - t)
    });
    let context: Vec<(Vec<[f32; 3]>, Vec<u32>)> = match arg(args, "--geo-umgebung") {
        Some(f) => geo(f)?.parts.into_iter().map(|p| (p.positions, p.indices)).collect(),
        None => Vec::new(),
    };
    let skinned = g.skinned as usize;
    let (doc, images) = document(g, &texturen)?;
    let read_us = plat::time_us() - t0;
    let mut tex = Fertig { images, texturen, last: 0 };
    let mut b = bake_doc_from(&doc, &context, &o, None, &mut tex)?;
    b.report.skinned += skinned;
    drop(doc);
    let dir = dir.trim_end_matches(['/', '\\']);
    for sub in ["", "/cells"] {
        if !plat::mkdir(&format!("{dir}{sub}")) {
            return Err(format!("kann den Ordner {dir}{sub} nicht anlegen"));
        }
    }
    for (id, bytes) in &b.cells {
        write_whole(&format!("{dir}/{}", cell_path(*id)), bytes)?;
    }
    for (id, bytes, _) in &b.lods {
        write_whole(&format!("{dir}/{}", lod_path(*id)), bytes)?;
    }
    // the pack's textures with their files in the store, found by the source's key
    let mut t = String::new();
    for p in &b.pack.textures {
        let (_, key) = b.sources.by_name.get(&p.name).ok_or_else(|| format!("{} ohne Quelle", p.name))?;
        let key = key.ok_or_else(|| format!("{} ohne Schlüssel", p.name))?;
        let (ort, k, m) = tex.texturen.iter().flat_map(|(o, d)| d.karten.iter().enumerate().map(move |(k, m)| (o, k, m))).find(|(_, _, m)| m.key == key).ok_or("eine Textur ohne Datei")?;
        t.push_str(&format!("{}\t{}\t{:032x}\t{:016x}\t{}\t{}\t{ort}.{}.ktx2\n", p.name, p.srgb as u8, key, m.fnv, m.sha, m.len, KARTEN[k]));
    }
    write_whole(&format!("{dir}/texturen.txt"), t.as_bytes())?;
    let s = summary(&b, dir);
    write_whole(&format!("{dir}/bericht.txt"), s.as_bytes())?;
    // (last: a piece without its pack is not finished)
    write_whole(&format!("{dir}/teil.pack"), &b.pack.encode())?;
    out(&s);
    if let Some(((a, b), us)) = gesehen {
        out(&format!("  {} von {a} Dreiecken sieht niemand ({:.1} s)\n", a - b, us as f64 / 1e6));
    }
    if let Some(e) = ebenen {
        out(&format!("  Flächen zweier Materialien in einer Ebene: {} Paare, {:.1} m²; {} Flächen {:.0} mm davor gesetzt\n", e.paare, e.flaeche, e.gehoben, crate::umgebung::HUB * 1000.0));
    }
    out(&format!("  gelesen in {:.1} s, gebacken in {:.1} s, zusammen {:.1} s\n", read_us as f64 / 1e6, b.report.total_us as f64 / 1e6, (plat::time_us() - t0) as f64 / 1e6));
    Ok(())
}

/// modeltool --zellteil ORDNER ...: 0, 2 what is wrong
pub fn command(dir: &str, args: &[String]) -> i32 {
    match bake(dir, args) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            2
        }
    }
}
