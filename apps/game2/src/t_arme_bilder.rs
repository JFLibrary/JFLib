// t_arme_bilder -- (2026-12-29) game2 --arme-bilder DIR [--nur g95,mg5] [--uniform us_mg] [--res WxH]: the player's own hands on his weapons as he sees
// them (bild_arme.rs), on a plain in the morning's light: no training area is loaded, so all 58 weapons take a few minutes and little of the card
//
//   arme_NAME        a sheet: at the hip, aimed, drawn half up, then a reload from empty at eight moments of its time
//   arme_uniform_X   the first weapon at the hip and aimed in each of the uniforms (--uniformen)
//   arme_fernglas    the field glasses on their way up
//   --uebersicht     eight weapons on a sheet (arme_alle_1 ..), a row each: at the hip, aimed, four moments of the reload
//   --einzeln        each picture of a sheet a file of its own, as large as --res says
//   --messen         what a frame costs with the arms and without them, weapon at the hip and aimed (prepare on the CPU, the GPU's time)
//   --ohne-arme      the pictures without them
//   --armhaltung F   the hands of that file instead of the built-in one's

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::handwaffen::DATEIEN;
use game2_core::soldat::{Haltungen, SoldatDaten};
use game2_core::spiel::{Eingabe, Spiel};
use gpu::{Access, Buffer, BufferDesc, BufferUsage, ColorAttachment, DataLayout, Device, Format, Layout, Load, MemoryKind, Texture, TextureDesc, TextureRegion, TextureUsage};
use physics::Vec3;
use render3d::{Camera, Instance, Material, MeshData, Quality, Renderer, RendererDesc, Scene, TextureData, TextureRef, Transform};

use crate::bild_arme::Arme;
use crate::bild_handwaffe::{Stand, Teile};
use crate::mannschaft::{Soldatenmodell, Stoffe};
use crate::welt::Welt;

fn text(x: gpu::GpuError) -> String {
    format!("{x}")
}

struct Buehne {
    dev: Device,
    r: Renderer,
    s: Scene,
    waffen: Teile,
    s2: Spiel,
    farbe: Texture,
    rb: Buffer,
    stride: u32,
    b: u32,
    h: u32,
    benutzt: bool,
}

impl Buehne {
    fn neu(b: u32, h: u32) -> Result<Buehne, String> {
        let dir = crate::welt::ordner().ok_or("keine gebackene Welt (--welt)")?;
        let welt = Welt::laden(&dir)?;
        let dev = crate::bilder::device()?;
        let mut desc = RendererDesc::new(Format::Rgba8Unorm);
        desc.compressed_textures = true;
        let mut r = Renderer::new(&dev, &desc).map_err(text)?;
        let mut s = Scene::new(&r).map_err(text)?;
        let q = Quality::of(&dev);
        crate::szene::einstellen(&mut s, &q, &crate::luft::licht(crate::luft::Ort::Land, crate::luft::Tageszeit::Morgen, crate::luft::Wetter::Klar)).map_err(text)?;
        // (grass from afar: a dull green with a grain)
        let n = 128usize;
        let mut p = alloc::vec![255u8; n * n * 4];
        for (k, q) in p.chunks_exact_mut(4).enumerate() {
            let v = 0.8 + 0.4 * game2_core::munster::wurf((k % n) as i64, (k / n) as i64, 77);
            q[..3].copy_from_slice(&[(92.0 * v) as u8, (98.0 * v) as u8, (62.0 * v) as u8]);
        }
        let t = r.add_texture(&TextureData { width: n as u32, height: n as u32, rgba: &p, srgb: true, nearest: false }).map_err(text)?;
        let m = r.add_material(&Material { roughness: 0.95, ..Material::textured(TextureRef { texture: t, sampling: render3d::Sampling::LINEAR }) }).map_err(text)?;
        let g = 3000.0f32;
        let boden = r.add_mesh(&MeshData { positions: &[[-g, 0.0, -g], [g, 0.0, -g], [g, 0.0, g], [-g, 0.0, g]], normals: &[[0.0, 1.0, 0.0]; 4], uvs: &[[0.0, 0.0], [g, 0.0], [g, g], [0.0, g]], indices: &[0, 2, 1, 0, 3, 2] }).map_err(text)?;
        s.add(Instance { mesh: boden, material: m, transform: Transform::at([0.0; 3]) }).map_err(text)?;
        let mut waffen = Teile::neu(&mut r, &mut s, &welt)?;
        waffen.arme = arme(&mut r, &mut s, &welt, &crate::arg("--uniform").unwrap_or_else(|| String::from("de_schuetze")))?;
        let s2 = spiel()?;
        let stride = (b * 4).div_ceil(256) * 256;
        let farbe = dev.create_texture(&TextureDesc::d2(b, h, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC)).map_err(text)?;
        let rb = dev.create_buffer(&BufferDesc { size: stride as u64 * h as u64, usage: BufferUsage::NONE, memory: MemoryKind::Readback }).map_err(text)?;
        Ok(Buehne { dev, r, s, waffen, s2, farbe, rb, stride, b, h, benutzt: false })
    }

    /// `n` frames of a state -> the last one's pixels (RGBA) if `lesen`
    fn bild(&mut self, st: &Stand, n: u32, lesen: bool) -> Result<Vec<u8>, String> {
        let auge = Vec3::new(0.0, 1.66, 0.0);
        let ansicht = crate::bilder::ansicht(auge, auge + Vec3::new(0.0, 0.0, -10.0));
        let gel = self.s2.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
        self.s.set_temporal_cut();
        let cam = Camera::look_at(auge.to_array(), [0.0, auge.y, -10.0], [0.0, 1.0, 0.0], crate::szene::FELD, self.b as f64 / self.h as f64, 0.1, f64::INFINITY);
        for k in 0..n {
            self.r.set_size(self.b, self.h).map_err(text)?;
            self.s.set_camera(&cam);
            self.waffen.setzen(&mut self.s, None, &gel, st, &ansicht, None).map_err(text)?;
            self.waffen.strom(&mut self.r, st, auge, self.h as f64, true).map_err(text)?;
            self.s.wait_slot().map_err(text)?;
            self.s.prepare(&mut self.r).map_err(text)?;
            let mut e = self.dev.encoder().map_err(text)?;
            let color = ColorAttachment { view: self.farbe.view(), load: Load::Clear, clear: [0.0, 0.0, 0.0, 1.0], store: true, before: if self.benutzt { Layout::CopySrc } else { Layout::Undefined }, after: Layout::CopySrc };
            self.r.record(&mut e, &self.s, color, None).map_err(text)?;
            if lesen && k + 1 == n {
                e.copy_texture_to_buffer(TextureRegion::mip(&self.farbe, 0), &self.rb, DataLayout { offset: 0, bytes_per_row: self.stride, rows_per_image: 0 });
                e.barrier(Access::COPY_WRITE, Access::HOST_READ);
            }
            let cmd = e.finish().map_err(text)?;
            let id = self.dev.queue().submit([cmd]).map_err(text)?;
            self.s.submitted(id);
            self.benutzt = true;
            self.dev.wait(id, 60_000_000_000).map_err(text)?;
        }
        if !lesen {
            return Ok(Vec::new());
        }
        let mut raw = alloc::vec![0u8; self.rb.size() as usize];
        self.rb.read(0, &mut raw).map_err(text)?;
        let zeile = (self.b * 4) as usize;
        Ok((0..self.h as usize).flat_map(|y| raw[y * self.stride as usize..y * self.stride as usize + zeile].iter().copied()).collect())
    }
}

/// the arms of a uniform (None: --ohne-arme)
fn arme(r: &mut Renderer, s: &mut Scene, welt: &Welt, uniform: &str) -> Result<Option<Arme>, String> {
    if crate::flag("--ohne-arme") {
        return Ok(None);
    }
    let (modell, doc, stoffe) = Soldatenmodell::laden_mit(r, &mut Stoffe::default(), welt, &format!("munster_soldat_{uniform}"))?;
    let haltungen = Haltungen::neu(&SoldatDaten::eingebaut()?, &modell.rig.skeleton)?;
    let a = Arme::neu(r, s, &doc, &stoffe, &modell.rig, &haltungen, &game2_core::handwaffen::Handwaffe::alle()?)?;
    crate::out(&format!("  die Arme ({uniform}): {} Dreiecke, {:.0} kB\n", a.kosten.0, a.kosten.1 as f64 / 1e3));
    Ok(Some(a))
}

/// pictures side by side, `spalten` in a row
fn bogen(pfad: &str, spalten: usize, b: usize, h: usize, bilder: &[Vec<u8>]) -> Result<(), String> {
    let z = bilder.len().div_ceil(spalten);
    let breit = spalten * (b + 4);
    let mut p = alloc::vec![0u8; breit * z * (h + 4) * 4];
    for (n, q) in bilder.iter().enumerate() {
        let (x, y) = (n % spalten * (b + 4), n / spalten * (h + 4));
        for j in 0..h {
            let ab = ((y + j) * breit + x) * 4;
            p[ab..ab + b * 4].copy_from_slice(&q[j * b * 4..(j + 1) * b * 4]);
        }
    }
    for q in p.chunks_exact_mut(4) {
        q.swap(0, 2);
        q[3] = 255;
    }
    if plat::write_file(pfad, &img_png::encode(&p, breit, z * (h + 4), breit * 4, false)) { Ok(()) } else { Err(format!("{pfad}: lässt sich nicht schreiben")) }
}

/// the moments of a reload that are shown (shares of its time)
const MOMENTE: [f64; 8] = [0.06, 0.14, 0.24, 0.50, 0.62, 0.74, 0.81, 0.92];

/// a weapon's states with their names: hip, aimed, half drawn, the reload from empty
pub fn zustaende(s: &mut Spiel, name: &str) -> Result<Vec<(String, Stand)>, String> {
    s.bewaffnen(name, "")?;
    let ruhig = Eingabe::default();
    let mut out = Vec::new();
    // (the weapon alone: the game around it stands)
    let ticken = |s: &mut Spiel, n: u32, e: &Eingabe| {
        if let Some(sch) = s.schuetze.as_mut() {
            for _ in 0..n {
                sch.tick(e, true, None);
            }
        }
    };
    let stand = |s: &Spiel| Stand { ich: true, ..Stand::von(s) };
    ticken(s, 1, &Eingabe { waffe: Some(0), ..ruhig });
    while s.schuetze.as_ref().is_some_and(|x| x.gezogen < 0.6) {
        ticken(s, 1, &ruhig);
    }
    out.push((String::from("ziehen"), stand(s)));
    ticken(s, 120, &ruhig);
    out.insert(0, (String::from("huefte"), stand(s)));
    // (a magnifying sight's picture covers the weapon at the eye: shown just before)
    ticken(s, 90, &Eingabe { mg: true, ..ruhig });
    let mut ziel = stand(s);
    let fern = s.schuetze.as_ref().and_then(|x| x.waffe()).is_some_and(|w| w.visiere[0].vergroesserung > 1.0);
    ziel.zielen = if fern { 0.9 * crate::bild_handwaffe::OKULAR } else { 1.0 };
    out.insert(1, (String::from("ziel"), ziel));
    ticken(s, 90, &ruhig);
    // ---- empty, then a reload
    if let Some(f) = s.schuetze.as_mut().and_then(|x| x.faecher[0].as_mut()) {
        (f.magazin, f.lauf) = (0, false);
    }
    ticken(s, 1, &Eingabe { nachladen: true, zuruecksetzen: true, ..ruhig });
    for m in MOMENTE {
        let mut n = 0;
        while s.schuetze.as_ref().and_then(|x| x.laden).is_some_and(|l| l.seit / l.dauer < m) && n < 2000 {
            ticken(s, 1, &ruhig);
            n += 1;
        }
        out.push((format!("laden_{:02.0}", m * 100.0), stand(s)));
    }
    Ok(out)
}

pub fn run(dir: &str) -> i32 {
    match lauf(dir.trim_end_matches(['/', '\\'])) {
        Ok(()) => 0,
        Err(e) => {
            crate::out(&format!("game2 --arme-bilder: {e}\n"));
            1
        }
    }
}

fn lauf(dir: &str) -> Result<(), String> {
    let gross = crate::arg("--res").is_some();
    let (b, h) = if gross {
        crate::bilder::aufloesung()
    } else if crate::flag("--uebersicht") {
        (400, 225)
    } else {
        (800, 450)
    };
    let t0 = plat::time_us();
    let mut w = Buehne::neu(b, h)?;
    crate::out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let will = |n: &str| nur.as_ref().is_none_or(|l| l.iter().any(|x| x == n));
    let (mut reihen, mut blatt) = (Vec::new(), 0);
    for &(name, _) in DATEIEN.iter().filter(|d| will(d.0)) {
        let zust = zustaende(&mut w.s2, name)?;
        if crate::flag("--uebersicht") {
            for wort in ["huefte", "ziel", "laden_14", "laden_62", "laden_74", "laden_81"] {
                if let Some((_, st)) = zust.iter().find(|z| z.0 == wort) {
                    reihen.push(w.bild(st, 16, true)?);
                }
            }
            crate::out(&format!("  {} Zeile {}: {name}\n", blatt + 1, reihen.len() / 6));
            if reihen.len() == 48 {
                blatt += 1;
                bogen(&format!("{dir}/arme_alle_{blatt}.png"), 6, b as usize, h as usize, &core::mem::take(&mut reihen))?;
            }
            continue;
        }
        if crate::flag("--messen") {
            messen(&mut w, name, &zust)?;
            continue;
        }
        let mut alle = Vec::new();
        for (wort, st) in &zust {
            let p = w.bild(st, 16, true)?;
            if crate::flag("--einzeln") {
                bogen(&format!("{dir}/arme_{name}_{wort}.png"), 1, b as usize, h as usize, core::slice::from_ref(&p))?;
            }
            alle.push(p);
        }
        if !crate::flag("--einzeln") {
            bogen(&format!("{dir}/arme_{name}.png"), 4, b as usize, h as usize, &alle)?;
        }
        crate::out(&format!("  ok   arme_{name}\n"));
    }
    if !reihen.is_empty() {
        bogen(&format!("{dir}/arme_alle_{}.png", blatt + 1), 6, b as usize, h as usize, &reihen)?;
    }
    if will("fernglas") {
        let mut alle = Vec::new();
        for auf in [0.15, 0.35, 0.55, 0.72] {
            let glas = crate::bild_fernglas::Stand { da: true, auf: auf * game2_core::fernglas::AM_AUGE, mal: 1.0, zu_fuss: true, ..Default::default() };
            alle.push(w.bild(&Stand { ich: true, glas, ..Default::default() }, 16, true)?);
        }
        bogen(&format!("{dir}/arme_fernglas.png"), 2, b as usize, h as usize, &alle)?;
    }
    if crate::flag("--uniformen") {
        uniformen(&mut w, dir)?;
    }
    Ok(())
}

/// the first weapon in each uniform, at the hip and in a reload
fn uniformen(w: &mut Buehne, dir: &str) -> Result<(), String> {
    let welt = Welt::laden(&crate::welt::ordner().ok_or("keine Welt")?)?;
    let zust = zustaende(&mut w.s2, "g95")?;
    let nationen = ["de", "us", "gb", "fr", "ua", "ru"];
    let rollen: &[&str] = if crate::flag("--rollen") { &["schuetze", "mg", "praezision", "pionier", "sanitaeter", "fuehrer", "panzer", "pilot", "pilot_jet"] } else { &["schuetze"] };
    for rolle in rollen {
        let mut alle = Vec::new();
        for n in nationen {
            if let Some(mut alt) = w.waffen.arme.take() {
                alt.setzen(&mut w.s, None).map_err(text)?;
            }
            w.waffen.arme = arme(&mut w.r, &mut w.s, &welt, &format!("{n}_{rolle}"))?;
            for wort in ["huefte", "laden_74"] {
                let st = &zust.iter().find(|z| z.0 == wort).ok_or("kein Zustand")?.1;
                alle.push(w.bild(st, 16, true)?);
            }
        }
        bogen(&format!("{dir}/arme_uniform_{rolle}.png"), 4, w.b as usize, w.h as usize, &alle)?;
        crate::out(&format!("  ok   arme_uniform_{rolle}\n"));
    }
    Ok(())
}

/// the frame's time with the arms and without them, by turns
fn messen(w: &mut Buehne, name: &str, zust: &[(String, Stand)]) -> Result<(), String> {
    for (wort, st) in zust.iter().take(2) {
        let mut zeit = [Vec::new(), Vec::new()];
        for runde in 0..12 {
            for (k, z) in zeit.iter_mut().enumerate() {
                let weg = if k == 1 { w.waffen.arme.take() } else { None };
                let mut weg = weg;
                if let Some(a) = weg.as_mut() {
                    a.setzen(&mut w.s, None).map_err(text)?;
                }
                // (the first frames after a change settle)
                w.bild(st, 6, false)?;
                let t0 = plat::time_us();
                w.bild(st, 60, false)?;
                if runde > 0 {
                    z.push((plat::time_us() - t0) as f64 / 60.0);
                }
                if weg.is_some() {
                    w.waffen.arme = weg;
                }
            }
        }
        let mitte = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        let (mit, ohne) = (mitte(&mut zeit[0]), mitte(&mut zeit[1]));
        crate::out(&format!("  {name} {wort}: {mit:.0} µs mit, {ohne:.0} µs ohne die Arme ({:+.0} µs)\n", mit - ohne));
    }
    Ok(())
}

/// (t_arme.rs) a game for the states of every weapon
pub fn spiel() -> Result<Spiel, String> {
    let gel: Arc<game2_core::munster::Gelaende> = crate::app::munster_gelaende();
    crate::t_handwaffen::spiel(&gel, DATEIEN[0].0, "")
}
