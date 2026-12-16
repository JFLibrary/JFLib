// glbbilder -- (GAME2 foundation round, S35) modeltool --glb-bilder: a model's pictures as textures that go onto the GPU as they are
// (docs/GAMECORE.md "Nah und fern"): a game that reads a .glb with its PNGs decodes half a gigabyte of texels, makes their levels
// and encodes them at every start
//
//   modeltool --glb-bilder ORDNER --glb DATEI.glb [--bc7 normal]
//        ORDNER gets N_farbe.ktx2 for picture N where a material takes it as a colour, N_daten.ktx2 where it takes it as data (normals,
//        roughness): render3d's levels in BC7, what Renderer::add_texture would make of the picture but with the encoder's better
//        mode, as the town's textures; and liste.txt, the names, written last.  A picture that is no square of 128 to 2048 texels is
//        left out (the list does not name it: the game takes the .glb's own)

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::geodatei::{arg, write_whole};
use crate::out;
use crate::texkern::{DocTextures, bc7_level};
use crate::texquelle::TexSource;
use crate::umgebung::auf_allen_kernen;

/// the pictures a document's materials use: (picture, as a colour)
fn benutzt(doc: &gltf::Document) -> Vec<(usize, bool)> {
    let mut s = BTreeSet::new();
    for m in &doc.materials {
        for (t, farbe) in [(&m.base_color_texture, true), (&m.emissive_texture, true), (&m.metallic_roughness_texture, false), (&m.normal_texture, false), (&m.occlusion_texture, false)] {
            if let Some(i) = t.as_ref().and_then(|t| doc.textures.get(t.texture)).and_then(|t| t.image) {
                s.insert((i, farbe));
            }
        }
    }
    s.into_iter().collect()
}

fn machen(dir: &str, args: &[String]) -> Result<(), String> {
    let f = arg(args, "--glb").ok_or("--glb DATEI fehlt")?;
    let b = plat::read_file(f).ok_or_else(|| format!("kann {f} nicht lesen"))?;
    let doc = gltf::load(&b, &mut |_| None, &gltf::Limits::DEFAULT).map_err(|e| format!("{f}: {e:?}"))?;
    let bc7 = bc7_level(arg(args, "--bc7").unwrap_or("normal")).ok_or("--bc7 schnell, normal, gruendlich oder aus")?;
    let dir = dir.trim_end_matches(['/', '\\']);
    if !plat::mkdir(dir) {
        return Err(format!("kann den Ordner {dir} nicht anlegen"));
    }
    let gut = |i: usize| doc.images.get(i).is_some_and(|b| b.width == b.height && b.width.is_power_of_two() && (128..=2048).contains(&b.width));
    let alle: Vec<(usize, bool)> = benutzt(&doc).into_iter().filter(|x| gut(x.0)).collect();
    let (d, a) = (Arc::new(doc), Arc::new(alle.clone()));
    let gemacht = auf_allen_kernen(alle.len(), move |k| {
        let mut t = DocTextures::new(bc7);
        t.key(&d, a[k].0, a[k].1, false).and_then(|_| t.file()).map(|x| x.1)
    });
    let (mut liste, mut bytes) = (String::new(), 0);
    for ((i, farbe), g) in alle.iter().zip(gemacht) {
        let g = g.map_err(|e| format!("{f}: Bild {i}: {e}"))?;
        let name = format!("{i}_{}.ktx2", if *farbe { "farbe" } else { "daten" });
        write_whole(&format!("{dir}/{name}"), &g)?;
        bytes += g.len();
        liste.push_str(&name);
        liste.push('\n');
    }
    write_whole(&format!("{dir}/liste.txt"), liste.as_bytes())?;
    out(&format!("{f}: {} Texturen, {:.1} MB\n", alle.len(), bytes as f64 / 1e6));
    Ok(())
}

/// modeltool --glb-bilder ORDNER ...: 0, 2 what is wrong
pub fn command(dir: &str, args: &[String]) -> i32 {
    match machen(dir, args) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            2
        }
    }
}
