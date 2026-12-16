// ledger -- (foundation round, S35) game2 --speicher: what the game holds, loaded at the market as behind the loading screen: the files on the
// disk, the process's memory (its collision, the data of the cells, what the models are), the GPU's (textures by size, the mesh
// pools, targets), and what one frame there draws.  Kept for good: what the town costs is a number one can look at
//
//   game2 --speicher [--welt WELT] [--ohne-gpu] [--res WxH]

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::welt::Zellkoerper;

use crate::bilder::{aufloesung, device, Off};
use crate::out;
use crate::szene::{Szene, Tageszeit};
use crate::welt::Welt;

fn mb(x: u64) -> f64 {
    x as f64 / 1e6
}

/// working set and private bytes
fn prozess() -> (u64, u64) {
    let (_, ws, pr) = plat::win_test_usage();
    (ws, pr)
}

/// a document's triangles and its pictures' bytes in memory
fn dokument(d: &gltf::Document) -> (u64, u64, u64) {
    let (mut t, mut b) = (0u64, 0u64);
    for p in d.meshes.iter().flat_map(|m| &m.primitives) {
        t += p.indices.len() as u64 / 3;
        b += (p.positions.capacity() * 12 + p.normals.capacity() * 12 + p.uvs.capacity() * 8 + p.indices.capacity() * 4) as u64;
    }
    (t, b, d.images.iter().map(|i| i.rgba.capacity() as u64).sum())
}

fn laufen() -> Result<(), String> {
    let dir = crate::welt::ordner().ok_or("keine gebackene Welt (python apps/game2/tools/welt.py)")?;
    let p0 = prozess();
    let t0 = plat::time_us();
    let welt = Arc::new(Welt::laden(&dir)?);
    let p1 = prozess();
    out(&format!("  die Welt {dir}: gelesen in {:.2} s, der Prozess {:.0} -> {:.0} MB im Arbeitsspeicher, {:.0} -> {:.0} MB privat\n", (plat::time_us() - t0) as f64 / 1e6, mb(p0.0), mb(p1.0), mb(p0.1), mb(p1.1)));
    for (n, p) in [("nah", &welt.nah), ("fern", &welt.fern), ("koll", &welt.koll)] {
        let s = |f: &dyn Fn(&game::cellfile::PackCell) -> u64| p.cells.iter().map(f).sum::<u64>();
        out(&format!("  {n:<5} {:>5} Zellen zu {:>3} m: {:>6.1} MB, {:>6} Instanzen, {:>9} Dreiecke, {:>9} Ecken, {:>8} Dreiecke Kollision, {} Materialien, {} Texturen\n",
            p.cells.len(), p.cell_size, mb(s(&|c| c.bytes)), s(&|c| c.counts.instances as u64), s(&|c| c.counts.instance_triangles), s(&|c| c.counts.vertices), s(&|c| c.counts.collision_triangles), p.materials.len(), p.textures.len()));
    }
    for (n, d) in [("Werkstatt", &welt.werkstatt), ("Figur", &welt.figur), ("Wagen", &welt.auto)] {
        let (t, b, i) = dokument(d);
        out(&format!("  {n:<10} {t:>8} Dreiecke, {:>5.1} MB Netze, {:>5.1} MB Bilder im Speicher\n", mb(b), mb(i)));
    }
    // ---- the game's side: the collision of the whole town
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    let inhalt = Arc::new(game2_core::inhalt::Inhalt::eingebaut()?);
    let innen = crate::welt::Innen::aus(&welt.werkstatt, &orte)?;
    let mut s = game2_core::spiel::Spiel::neu(orte.clone(), inhalt, &innen.nutz);
    let mut zk = Zellkoerper::neu();
    let fokus = orte.start.ort;
    let mut sz = Szene::mit_laden(Some(welt.clone()), orte, None, game::Loading::Background)?;
    let gpu = if crate::flag("--ohne-gpu") { None } else { Some(device()?) };
    let (w, h) = aufloesung();
    let mut off = None;
    let t0 = plat::time_us();
    let c0 = plat::win_test_usage().0;
    if let Some(dev) = &gpu {
        sz.attach_to(dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
        off = Some(Off::new(dev, w, h).map_err(|e| format!("{e}"))?);
        out(&format!("  das Gerät, die Modelle und ihre Texturen in {:.2} s\n", (plat::time_us() - t0) as f64 / 1e6));
    }
    sz.bild.zeit = Tageszeit::Morgen;
    crate::app::beginnen(&sz, &mut zk, &mut s.sim);
    sz.schnell(true);
    let mut bereit = None;
    let mut bilder = 0u32;
    while !sz.geladen(fokus) && plat::time_us() - t0 < 240_000_000 {
        let ev = sz.streamen(fokus);
        crate::app::ereignisse(&ev, &sz, &mut zk, &mut s.sim);
        if bereit.is_none() && sz.bereit() {
            bereit = Some(plat::time_us() - t0);
        }
        match (&gpu, &mut off) {
            (Some(dev), Some(o)) => {
                o.frame(dev, &mut sz, false).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
                bilder += 1;
            }
            _ if sz.bereit() => break,
            _ => plat::sleep_ms(1),
        }
    }
    out(&format!("  geladen am Markt in {:.2} s ({:.2} s CPU, {bilder} Bilder), die Kollision nach {:.2} s: {} Stücke nah, {} Blöcke fern\n", (plat::time_us() - t0) as f64 / 1e6, (plat::win_test_usage().0 - c0) as f64 / 1e6, bereit.unwrap_or(0) as f64 / 1e6, sz.stats.cells, sz.stats.fern));
    sz.schnell(false);
    if let (Some(dev), Some(o)) = (&gpu, &mut off) {
        for _ in 0..120 {
            sz.streamen(fokus);
            o.frame(dev, &mut sz, false).map_err(|e| format!("{e}"))?;
        }
    }
    let summe = |f: &dyn Fn(&crate::szene::Strom) -> &game::Streamer| sz.strom.as_ref().map_or(0, |s| f(s).live().iter().filter_map(|&id| f(s).cell(id)).map(|c| c.memory_bytes() as u64).sum::<u64>());
    out(&format!("  im Speicher: die Kollision der ganzen Stadt {:.1} MB, von den nahen Stücken {:.1} MB, von den Stellvertretern {:.1} MB\n", mb(summe(&|s| &s.koll)), mb(summe(&|s| &s.nah)), mb(summe(&|s| &s.fern))));
    let p2 = prozess();
    out(&format!("  der Prozess jetzt: {:.0} MB im Arbeitsspeicher, {:.0} MB privat (Windows zählt dort auch, was der Treiber für die Grafikkarte hält)\n", mb(p2.0), mb(p2.1)));
    if let Some(dev) = &gpu {
        let (t, m, platz) = sz.gpu_speicher();
        out(&format!("  auf der Grafikkarte: {:.0} MB im Ganzen, darin {:.0} MB Texturen, {:.0} MB Netze in {:.0} MB Platz, der Rest Ziele, Schatten, Listen\n", mb(dev.memory_reserved()), mb(t), mb(m), mb(platz)));
        let reihen: Vec<String> = sz.textur_klassen().iter().map(|(n, srgb, zahl, platz, b)| format!("{n}{} {zahl}/{platz} ({:.0} MB)", if *srgb { " sRGB" } else { "" }, mb(*b))).collect();
        out(&format!("  Texturen nach Größe (belegt/Platz): {}\n", reihen.join(", ")));
        out(&format!("  {} Instanzen in der Szene\n", sz.instanzen()));
        if let Some(o) = &mut off {
            if let Some(sc) = sz.scene_mut() {
                sc.set_stats(true);
            }
            for _ in 0..60 {
                o.frame(dev, &mut sz, false).map_err(|e| format!("{e}"))?;
            }
            crate::messung::ein_bild(&mut sz);
        }
    }
    Ok(())
}

pub fn run() -> i32 {
    match laufen() {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --speicher: {e}\n"));
            1
        }
    }
}
