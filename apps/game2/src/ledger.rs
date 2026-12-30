// ledger -- (foundation round, S35) game2 --speicher: what the game holds, loaded at the market as behind the loading screen: the files on the
// disk, the process's memory (its collision, the data of the cells, what the models are), the GPU's (textures by size, the mesh
// pools, targets), and what one frame there draws.  Kept for good: what the town costs is a number one can look at
//
//   game2 --speicher [--welt WELT] [--ohne-gpu] [--res WxH]
//   game2 --speicher --uebungsplatz [--res WxH]   (L1, 2026-12-18) the training area: loaded as the window loads it, the renderer's textures and
//                                           meshes after each part (posten: lines with '#'), then on the heath, at the yard, in the air and
//                                           in a fight, what the process and the GPU hold there.  tools/proc_memory.py beside it splits the
//                                           process's memory by kind (docs/ENGINE_LEISTUNG.md, "Im Speicher")
//                                           (L3, J1) and by kind: the vehicles, their wrecks, the map's things, its plants, the ground, the
//                                           region (--landstrich [SEED] with it), what is neither texture nor mesh
//   game2 --speicher --uebungsplatz --fahrt DIR [--mip-strom]   (L1; L2: a fourth strip, flying) towards the vehicles on foot, by car,
//                                           in a jump and flying, every few frames into DIR (apps/game2/tools/mipvergleich.py compares two)

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::welt::Zellkoerper;

use crate::bilder::{aufloesung, device, Off};
use physics::Vec3;
use crate::out;
use crate::szene::{Szene, Tageszeit};
use crate::welt::Welt;

fn mb(x: u64) -> f64 {
    x as f64 / 1e6
}

/// working set and private bytes
pub(crate) fn prozess() -> (u64, u64) {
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

/// (L1) a line only in game2 --speicher (the parts of loading: tools/proc_memory.py samples the process at each line)
pub fn zeile(text: &str) {
    if crate::flag("--speicher") {
        crate::out(&format!("{text}\n"));
        // (the probe reads the line when it comes: a moment for it to sample before the next part allocates)
        plat::sleep_ms(30);
    }
}

/// (L1) bytes of the renderer's mesh pools in use (vertices 32 bytes, indices 2 or 4)
pub fn netze(r: &render3d::Renderer) -> u64 {
    let p = r.pool_use();
    p[0].0 as u64 * 32 + p[1].0 as u64 * 2 + p[2].0 as u64 * 4
}

/// (L3, J1) what lies on the GPU by its kind: per kind the bytes of its textures and of its meshes, in the order they came; what was
/// there at the last call
#[derive(Default)]
struct Bestand {
    vorher: [u64; 2],
    arten: Vec<(&'static str, [u64; 2])>,
}

static BESTAND: rt::sync::SpinLock<Bestand> = rt::sync::SpinLock::new(Bestand { vorher: [0; 2], arten: Vec::new() });

/// bytes in use on the GPU: the textures' layers, the meshes (what growing left empty in the arrays and pools is not in it)
fn belegt(r: &render3d::Renderer) -> [u64; 2] {
    [r.texture_classes().iter().map(|&(_, _, zahl, platz, b)| b / platz.max(1) as u64 * zahl as u64).sum(), netze(r)]
}

/// (L3, J1; only game2 --speicher) what has come onto the GPU since the last call is of this kind
pub fn art(r: &render3d::Renderer, art: &'static str) {
    if !crate::flag("--speicher") {
        return;
    }
    let jetzt = belegt(r);
    BESTAND.lock().dazu(art, jetzt);
}

impl Bestand {
    fn dazu(&mut self, art: &'static str, jetzt: [u64; 2]) {
        let neu = [0, 1].map(|k| jetzt[k].saturating_sub(self.vorher[k]));
        self.vorher = jetzt;
        match self.arten.iter_mut().find(|a| a.0 == art) {
            Some(a) => a.1 = [a.1[0] + neu[0], a.1[1] + neu[1]],
            None => self.arten.push((art, neu)),
        }
    }

    /// the list's lines: each kind, what has come since loading, what is empty, what is neither texture nor mesh (`geraet`: the
    /// device's blocks and the part of them the CPU sees; `platz`: the arrays and the pools with their room)
    fn zeilen(&self, jetzt: [u64; 2], platz: [u64; 2], geraet: [u64; 2]) -> Vec<String> {
        let mut v: Vec<String> = self.arten.iter().filter(|a| a.1 != [0; 2]).map(|(n, b)| format!("{n:<34} {:>7.1} MB Texturen {:>7.1} MB Netze", mb(b[0]), mb(b[1]))).collect();
        let summe = [0, 1].map(|k| self.arten.iter().map(|a| a.1[k]).sum::<u64>());
        let seit = [0, 1].map(|k| (jetzt[k] as f64 - summe[k] as f64) / 1e6);
        v.push(format!("{:<34} {:>7.1} MB Texturen {:>7.1} MB Netze", "seit dem Laden dazu", seit[0], seit[1]));
        v.push(format!("{:<34} {:>7.1} MB Texturen {:>7.1} MB Netze", "leerer Platz in Feldern und Becken", mb(platz[0].saturating_sub(jetzt[0])), mb(platz[1].saturating_sub(jetzt[1]))));
        v.push(format!("{:<34} {:>7.1} MB, dazu {:.1} MB, die die CPU sieht", "Ziele, Schatten, Felder, Listen", mb(geraet[0].saturating_sub(geraet[1] + platz[0] + platz[1])), mb(geraet[1])));
        v
    }
}

/// (L1) what the renderer holds after a part of loading, and the process
pub fn posten(r: &render3d::Renderer, was: &str) {
    if crate::flag("--speicher") {
        art(r, "Figuren, Waffen und der Rest");
        let (ws, pr) = prozess();
        let p = r.pool_use();
        let platz = p[0].1 as u64 * 32 + p[1].1 as u64 * 2 + p[2].1 as u64 * 4;
        zeile(&format!("  # nach {was}: {} Texturen in {:.1} MB Arrays, Netze {:.1} MB in {:.1} MB Platz, {} Meshes, {} Materialien; der Prozess {:.0} MB im Arbeitsspeicher, {:.0} MB privat",
            r.texture_count(), mb(r.texture_bytes()), mb(netze(r)), mb(platz), r.mesh_count(), r.material_count(), mb(ws), mb(pr)));
        // (what bild_land::PLATZ is made of)
        zeile(&format!("  #   im Netzbecken: {} Ecken, {} und {} Indizes", p[0].0, p[1].0, p[2].0));
    }
}

fn laufen() -> Result<(), String> {
    if crate::flag("--uebungsplatz") {
        return munster();
    }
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
        out(&format!("  auf der Grafikkarte: {:.0} MB im Ganzen, darin {:.0} MB Texturen, {:.0} MB Netze in {:.0} MB Platz, der Rest Ziele, Schatten, Listen; {:.0} MB davon für die CPU sichtbar (L1)\n", mb(dev.memory_reserved()), mb(t), mb(m), mb(platz), mb(dev.memory_reserved_host())));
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

/// what the GPU holds now (render3d's count and the allocator's blocks) and the process
pub fn stand(was: &str, sz: &Szene, dev: &gpu::Device) {
    let (t, m, platz) = sz.gpu_speicher();
    let (ws, pr) = prozess();
    out(&format!("  {was}: der Prozess {:.0} MB im Arbeitsspeicher, {:.0} MB privat; die Grafikkarte {:.0} MB in Blöcken (davon {:.0} MB für die CPU sichtbar), {:.0} MB Texturen, {:.0} MB Netze in {:.0} MB Platz; {} Instanzen\n", mb(ws), mb(pr), mb(dev.memory_reserved()), mb(dev.memory_reserved_host()), mb(t), mb(m), mb(platz), sz.instanzen()));
    // ((L2) what the system lets the GPU use, and what rt's allocator holds)
    let h = rt::heap::stats();
    let b = dev.memory_budget().map_or(String::from("unbekannt"), |b| format!("{:.0} MB, davon belegt {:.0} MB", mb(b.budget), mb(b.usage)));
    out(&format!("    Budget der Grafikkarte: {b}; der Heap {:.0} MB vom System (kleine Blöcke {:.0} MB in Gebrauch in {:.0} MB Stücken, Seiten {:.0} MB, vorgehalten {:.0} MB)\n", mb(h.from_system()), mb(h.small_in_use()), mb(h.small_chunks), mb(h.runs), mb(h.runs_cached)));
    // ((L3, J1) the same by kind)
    if let Some(jetzt) = sz.renderer().map(belegt) {
        for z in BESTAND.lock().zeilen(jetzt, [t, platz], [dev.memory_reserved(), dev.memory_reserved_host()]) {
            out(&format!("    {z}\n"));
        }
    }
    if let Some((jetzt, voll)) = sz.waffen_strom() {
        out(&format!("    Texturen der Handwaffen: {:.1} MB statt {:.0} MB\n", mb(jetzt), mb(voll)));
    }
    if let Some(m) = sz.mip_stand() {
        out(&format!("    Mip-Strom: {} Texturen der Fahrzeuge, {} kleiner als voll, {:.0} MB statt {:.0} MB; {} größer, {} kleiner gemacht, {:.0} MB hochgeladen, {} Bilder vertagt\n", m[2], m[3], mb(m[0]), mb(m[1]), m[4], m[5], mb(m[6]), m[7]));
    }
}

/// (L1) an RGBA picture at half its size (the mean of four pixels)
fn halb(img: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (w2, h2) = (w as usize / 2, h as usize / 2);
    let mut o = alloc::vec![0u8; w2 * h2 * 4];
    for y in 0..h2 {
        for x in 0..w2 {
            for c in 0..4 {
                let a = |dx: usize, dy: usize| img[((2 * y + dy) * w as usize + 2 * x + dx) * 4 + c] as u32;
                o[(y * w2 + x) * 4 + c] = ((a(0, 0) + a(1, 0) + a(0, 1) + a(1, 1) + 2) / 4) as u8;
            }
        }
    }
    o
}

/// (L1) game2 --speicher --uebungsplatz
fn munster() -> Result<(), String> {
    use crate::bilder::ansicht;
    use game2_core::spiel::Eingabe;
    let t0 = plat::time_us();
    let c0 = plat::win_test_usage().0;
    let zeit = || ((plat::time_us() - t0) as f64 / 1e6, (plat::win_test_usage().0 - c0) as f64 / 1e6);
    let dir = crate::welt::ordner().ok_or("keine gebackene Welt (python apps/game2/tools/welt.py)")?;
    let welt = Arc::new(Welt::laden(&dir)?);
    if welt.munster.is_none() {
        return Err(String::from("kein Übungsplatz (python apps/game2/tools/munster.py)"));
    }
    let (s1, c1) = zeit();
    zeile(&format!("  # die Welt der Stadt gelesen ({s1:.2} s, {c1:.2} s CPU)"));
    let g = crate::app::munster_gelaende();
    let (s1, c1) = zeit();
    zeile(&format!("  # das Gelände gerechnet ({s1:.2} s, {c1:.2} s CPU)"));
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = game2_core::spiel::Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    crate::app::munster_hinstellen(&mut s, |a| welt.hat_munster(a.datei()));
    let (s1, c1) = zeit();
    zeile(&format!("  # das Spiel aufgestellt ({s1:.2} s, {c1:.2} s CPU)"));
    let mut sz = Szene::munster(welt, s.orte.clone(), g.clone())?;
    let dev = device()?;
    sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
    let (w, h) = aufloesung();
    let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
    let (s1, c1) = zeit();
    out(&format!("  geladen in {s1:.2} s ({c1:.2} s CPU)\n"));
    let mut vorher = crate::szene::Moment::von(&s);
    // ---- (L1, --fahrt DIR) towards the vehicles at the yard: on foot, by car, in one jump; every few frames at half size into DIR
    //      (NAME_FRAME.rgba, tools: apps/game2/tools/mipvergleich.py) with the streamed textures' state
    if let Some(dir) = crate::arg("--fahrt") {
        stand("nach dem Laden", &sz, &dev);
        let auf = |x: f64, z: f64, hoch: f64| g.ort(x, z) + Vec3::new(0.0, hoch, 0.0);
        let (x0, z0) = (game2_core::munster::HOF[0] + 30.0 + 80.0, 766.0);
        let ziel = auf(x0, z0, 1.3);
        // (name, frames, every n-th saved, the eye at frame k)
        type Weg<'a> = (&'a str, u32, u32, &'a dyn Fn(u32) -> Vec3);
        let gehen = |k: u32| auf(x0 + 3.0, z0 + 36.0 - 1.5 * k as f64 / 60.0, 1.7);
        let fahren = |k: u32| { let t = k as f64 / 60.0; auf(x0 + 60.0 - 2.5 * t, z0 + 250.0 - 12.0 * t, 2.2) };
        let sprung = |k: u32| if k < 90 { auf(x0 + 500.0, z0 + 600.0, 2.0) } else { auf(x0 + 2.0, z0 + 7.0, 1.7) };
        // ((L2) flying: from 700 m out at 60 m/s, 80 m up, low over the vehicles to 20 m above them)
        let fliegen = |k: u32| { let t = k as f64 / 60.0; let x = x0 + 120.0 - 5.0 * t; let z = z0 + 700.0 - 60.0 * t; Vec3::new(x, g.ort(x, z).y + (80.0 - 6.0 * t).max(20.0), z) };
        let wege: [Weg; 4] = [("gehen", 1200, 15, &gehen), ("fahren", 1200, 15, &fahren), ("sprung", 330, 4, &sprung), ("fliegen", 660, 15, &fliegen)];
        for (name, n, jedes, auge) in wege {
            for k in 0..n {
                s.tick(&Eingabe::default());
                let jetzt = crate::szene::Moment::von(&s);
                sz.bild.setzen(&s, &vorher, &jetzt, 1.0, game2_core::gang::Gangwerk::default(), &[]);
                sz.bild.leben = crate::szene::LebenBild::von(&s);
                sz.bild.zeit = Tageszeit::Morgen;
                vorher = jetzt;
                sz.bild.im_panzer = false;
                let a = auge(k);
                sz.bild.ansicht = ansicht(a, if name == "sprung" && k < 90 { ziel + Vec3::new(0.0, 0.0, -300.0) } else { ziel });
                let lesen = k % jedes == 0 && (name != "sprung" || k >= 88);
                if let Some(img) = off.frame(&dev, &mut sz, lesen).map_err(|e| format!("{e}"))? {
                    let _ = plat::write_file(&format!("{dir}/{name}_{k:04}.rgba"), &halb(&img, w, h));
                }
                if k % 300 == 0 || (name == "sprung" && (88..100).contains(&k)) {
                    let m = sz.mip_stand().unwrap_or_default();
                    out(&format!("  # {name} {k}: {:.1} m vor dem Fahrzeug, Mip-Strom {:.0} MB, {} kleiner als voll, {} größer gemacht\n", (a - ziel).length(), mb(m[0]), m[3], m[4]));
                }
            }
            stand(&format!("nach {name}"), &sz, &dev);
        }
        let _ = plat::write_file(&format!("{dir}/groesse.txt"), format!("{} {}\n", w / 2, h / 2).as_bytes());
        return Ok(());
    }
    let mut bilder = |sz: &mut Szene, s: &mut game2_core::spiel::Spiel, n: u32, auge: Option<(Vec3, Vec3)>, gehen: Vec3| -> Result<(), String> {
        for k in 0..n {
            s.tick(&Eingabe::default());
            let jetzt = crate::szene::Moment::von(s);
            sz.bild.setzen(s, &vorher, &jetzt, 1.0, game2_core::gang::Gangwerk::default(), &[]);
            sz.bild.leben = crate::szene::LebenBild::von(s);
            sz.bild.zeit = Tageszeit::Morgen;
            vorher = jetzt;
            if let Some((a, z)) = auge {
                let weg = gehen * (k as f64 / 60.0);
                sz.bild.im_panzer = false;
                sz.bild.ansicht = ansicht(a + weg, z + weg);
            }
            off.frame(&dev, sz, false).map_err(|e| format!("{e}"))?;
        }
        Ok(())
    };
    bilder(&mut sz, &mut s, 60, None, Vec3::ZERO)?;
    let (s1, c1) = zeit();
    out(&format!("  das erste Bild nach {s1:.2} s ({c1:.2} s CPU)\n"));
    stand("nach dem Laden", &sz, &dev);
    let reihen: Vec<String> = sz.textur_klassen().iter().map(|(n, srgb, zahl, platz, b)| format!("{n}{} {zahl}/{platz} ({:.0} MB)", if *srgb { " sRGB" } else { "" }, mb(*b))).collect();
    out(&format!("  Texturen nach Größe (belegt/Platz): {}\n", reihen.join(", ")));
    // ---- the places of t_munster's pictures
    let auf = |x: f64, z: f64, hoch: f64| g.ort(x, z) + Vec3::new(0.0, hoch, 0.0);
    let orte: [(&str, Vec3, Vec3, Vec3); 5] = [
        ("auf der Heide", auf(-200.0, -300.0, 1.7), auf(-190.0, -360.0, 0.8), Vec3::ZERO),
        ("über die Heide gefahren", auf(-200.0, -300.0, 2.2), auf(-200.0, -340.0, 1.0), Vec3::new(0.0, 0.0, -12.0)),
        ("am Hof", auf(-60.0, 735.0, 1.7), auf(40.0, 800.0, 1.5), Vec3::ZERO),
        ("über dem Hof", auf(-30.0, 700.0, 9.0), auf(30.0, 850.0, 0.0), Vec3::ZERO),
        ("in der Luft", Vec3::new(150.0, 160.0, -60.0), Vec3::new(-150.0, 10.0, -560.0), Vec3::new(0.0, 0.0, -60.0)),
    ];
    for (n, a, z, v) in orte {
        bilder(&mut sz, &mut s, 240, Some((a, z)), v)?;
        stand(n, &sz, &dev);
    }
    // ---- a fight: 72 s of it without pictures, then over the shoulder of somebody in it
    s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
    crate::t_panzer::lauf(&mut s, 60 * 72, &Eingabe::default());
    let blick = s.gefecht.as_ref().and_then(|q| q.panzer.iter().find(|p| !p.zerstoert() && p.flug.is_none()).map(|p| p.lage(&s.sim)));
    let (a, z) = blick.map_or((auf(0.0, 0.0, 5.0), auf(0.0, -50.0, 0.0)), |l| (l.transform_point(Vec3::new(-6.0, 4.5, -12.0)), l.transform_point(Vec3::new(0.0, 1.0, 30.0))));
    bilder(&mut sz, &mut s, 240, Some((a, z)), Vec3::ZERO)?;
    let kaputt = s.gefecht.as_ref().map_or(0, |q| q.panzer.iter().filter(|p| p.zerstoert()).count());
    stand(&format!("im Gefecht ({kaputt} zerstört)"), &sz, &dev);
    if let Some(sc) = sz.scene_mut() {
        sc.set_stats(true);
    }
    bilder(&mut sz, &mut s, 60, Some((a, z)), Vec3::ZERO)?;
    crate::messung::ein_bild(&mut sz);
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

/// (group daten) the list by kind: what comes between two calls is the kind's, a kind named twice has one line, and the lines add up to what the
/// device has reserved
pub fn pruefen(c: &mut crate::Ctx) {
    const M: u64 = 1_000_000;
    let mut b = Bestand::default();
    for (art, jetzt) in [("Boden", [10 * M, 2 * M]), ("Dinge", [30 * M, 5 * M]), ("Boden", [31 * M, 5 * M]), ("Wracks", [31 * M, 9 * M]), ("nichts", [31 * M, 9 * M])] {
        b.dazu(art, jetzt);
    }
    let da = [("Boden", [11 * M, 2 * M]), ("Dinge", [20 * M, 3 * M]), ("Wracks", [0, 4 * M]), ("nichts", [0, 0])];
    c.check(b.arten == da, || format!("ledger: {:?}", b.arten));
    // (one MB of textures more since, arrays of 40 and pools of 12, a device with 100, of which the CPU sees 8)
    let z = b.zeilen([32 * M, 9 * M], [40 * M, 12 * M], [100 * M, 8 * M]);
    let zahl = |s: &str| s.split_whitespace().filter_map(|w| w.trim_end_matches(',').parse::<f64>().ok()).sum::<f64>();
    let summe: f64 = z.iter().map(|z| zahl(z)).sum();
    c.check(z.len() == 6 && (summe - 100.0).abs() < 0.05, || format!("ledger: die Zeilen ergeben {summe:.1} statt 100 MB: {z:?}"));
}
