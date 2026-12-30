// t_autobilder -- (the region) game2 --autos-bilder DIR [--zivil DIR] [--nur bogen,film,wracks]: the cars that were left behind by themselves, on a plain, in the
// light of the region: no land, no town, so it needs little of the card and is quick
//
//   bogen     each kind that is baked: from its five sides near by, one lamp, from a first floor's window, from 60 m; its paints
//   innen     what its driver sees, what one sees through the open door; by night with its lamps on
//   fahrer    each kind as somebody drives it (game2_core gefahren.rs): getting in, in a bend, braking, by night; what he sees from its seat
//   dellen    (not by itself) one that was driven into a wall and drives on
//   gesicht   (not by itself) each kind's face and tail, near: grille, lamps, plates, whatever could be taken for somebody's sign
//   spiegel   (not by itself) from each driver's seat: ahead, at the mirrors; by day, by night
//   alle      the sheet of the fleet: each kind from its five sides
//   vergleich some of them beside a lorry of the army (--neben NAME), from the front and from behind
//   platz     a car park with all of them: from 6 m high, from 30 m, from 150 m, by night
//   film      a battle tank drives over one, lengthwise, across, askew: twelve moments each (the tank as plain boxes: its tracks, its hull)
//   wracks    what is left of each kind
//   stufen    a kind where one stage gives way to the next, before and after
//   dinge     (not by itself) the plain things of a place (bild_land/haeuser/dinge.rs), --art NAME,.. of Dingart: each variant from three sides

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::autos::Wagenart;
use game2_core::bauart::Art;
use game2_core::spiel::Eingabe;
use gpu::{Access, Buffer, BufferDesc, BufferUsage, ColorAttachment, DataLayout, Device, Format, Layout, Load, MemoryKind, Texture, TextureDesc, TextureRegion, TextureUsage};
use physics::{Iso, Quat, Vec3};
use render3d::{Camera, Instance, InstanceId, Material, MaterialId, MeshData, MeshId, Quality, Renderer, RendererDesc, Scene, TextureData, TextureRef, Transform};

use crate::bild_land::autos::{self, stoffe, Netze};
use crate::t_panzer::X;

const B: u32 = 800;
const H: u32 = 450;

struct Bank {
    dev: Device,
    r: Renderer,
    s: Scene,
    farbe: Texture,
    rb: Buffer,
    stride: u32,
    benutzt: bool,
    stoffe: Vec<MaterialId>,
    netze: Netze,
    autos: autos::Autos,
    kasten: MeshId,
    kette: MaterialId,
    wanne: MaterialId,
}

fn text(x: gpu::GpuError) -> String {
    format!("{x}")
}

/// a box a metre large about the origin
fn wuerfel() -> crate::bild_weite::Netz {
    let mut n = autos::laden::LEER;
    for a in 0..3 {
        for s in [-1.0f32, 1.0] {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            let p = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(u, v): (f32, f32)| { let mut q = [0.0f32; 3]; (q[a], q[b], q[c]) = (0.5 * s, 0.5 * u * s, 0.5 * v); q });
            let mut nn = [0.0f32; 3];
            nn[a] = s;
            autos::laden::dazu(&mut n, &p, &[nn; 4], &[[0.0; 2]; 4], &[0, 1, 2, 0, 2, 3]);
        }
    }
    n
}

impl Bank {
    fn neu() -> Result<Bank, String> {
        let dev = crate::bilder::device()?;
        let mut desc = RendererDesc::new(Format::Rgba8Unorm);
        desc.compressed_textures = true;
        let mut r = Renderer::new(&dev, &desc).map_err(text)?;
        let mut s = Scene::new(&r).map_err(text)?;
        let q = Quality::of(&dev);
        crate::szene::einstellen(&mut s, &q, &crate::luft::licht(crate::luft::Ort::Land, crate::luft::Tageszeit::Morgen, crate::luft::Wetter::Klar)).map_err(text)?;
        // (asphalt: grey, a grain)
        let n = 256usize;
        let mut p = alloc::vec![255u8; n * n * 4];
        for y in 0..n {
            for x in 0..n {
                let k = game2_core::munster::wurf(x as i64, y as i64, 77);
                let g = game2_core::munster::wurf(x as i64 / 16, y as i64 / 16, 78);
                let v = 78.0 + 34.0 * k + 8.0 * g;
                p[(y * n + x) * 4..(y * n + x) * 4 + 3].copy_from_slice(&[v as u8, v as u8, (v * 1.01) as u8]);
            }
        }
        let t = r.add_texture(&TextureData { width: n as u32, height: n as u32, rgba: &p, srgb: true, nearest: false }).map_err(text)?;
        let mut m = Material::textured(TextureRef { texture: t, sampling: render3d::Sampling::LINEAR });
        m.roughness = 0.95;
        let m = r.add_material(&m).map_err(text)?;
        let g = 3000.0f32;
        let u = 2.0 * g / 1.6;
        let boden = r.add_mesh(&MeshData { positions: &[[-g, 0.0, -g], [g, 0.0, -g], [g, 0.0, g], [-g, 0.0, g]], normals: &[[0.0, 1.0, 0.0]; 4], uvs: &[[0.0, 0.0], [u, 0.0], [u, u], [0.0, u]], indices: &[0, 2, 1, 0, 3, 2] }).map_err(text)?;
        s.add(Instance { mesh: boden, material: m, transform: Transform::at([0.0; 3]) }).map_err(text)?;
        let vorher = r.texture_bytes();
        let stoffe = crate::bild_land::stoffe_hin(&mut r, &stoffe::stoffe(), &mut Vec::new()).map_err(text)?;
        crate::out(&format!("  Stoffe: {:.1} MB auf der Karte\n", (r.texture_bytes() - vorher) as f64 / 1e6));
        let ordner = crate::arg("--zivil").or_else(crate::welt::munster);
        let netze = Netze::neu(&mut r, ordner.as_deref()).map_err(text)?;
        crate::out(&format!("  Autos: {}\n", netze.stand()));
        let k = wuerfel();
        let kasten = crate::bild_land::netz_hin(&mut r, &k).map_err(text)?;
        let kette = r.add_material(&Material { roughness: 0.7, metallic: 0.3, ..Material::color(0.05, 0.05, 0.05) }).map_err(text)?;
        let wanne = r.add_material(&Material { roughness: 0.8, ..Material::color(0.09, 0.10, 0.06) }).map_err(text)?;
        let stride = (B * 4).div_ceil(256) * 256;
        let farbe = dev.create_texture(&TextureDesc::d2(B, H, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC)).map_err(text)?;
        let rb = dev.create_buffer(&BufferDesc { size: stride as u64 * H as u64, usage: BufferUsage::NONE, memory: MemoryKind::Readback }).map_err(text)?;
        Ok(Bank { dev, r, s, farbe, rb, stride, benutzt: false, stoffe, netze, autos: Default::default(), kasten, kette, wanne })
    }

    fn bild(&mut self, auge: Vec3, ziel: Vec3, grad: f64, bilder: u32) -> gpu::Result<Vec<u8>> {
        self.s.set_temporal_cut();
        let cam = Camera::look_at([auge.x, auge.y, auge.z], [ziel.x, ziel.y, ziel.z], [0.0, 1.0, 0.0], grad.to_radians(), B as f64 / H as f64, 0.1, f64::INFINITY);
        for k in 0..bilder {
            self.r.set_size(B, H)?;
            self.s.set_camera(&cam);
            self.s.wait_slot()?;
            self.s.prepare(&mut self.r)?;
            let mut e = self.dev.encoder()?;
            let color = ColorAttachment { view: self.farbe.view(), load: Load::Clear, clear: [0.0, 0.0, 0.0, 1.0], store: true, before: if self.benutzt { Layout::CopySrc } else { Layout::Undefined }, after: Layout::CopySrc };
            self.r.record(&mut e, &self.s, color, None)?;
            if k + 1 == bilder {
                e.copy_texture_to_buffer(TextureRegion::mip(&self.farbe, 0), &self.rb, DataLayout { offset: 0, bytes_per_row: self.stride, rows_per_image: 0 });
                e.barrier(Access::COPY_WRITE, Access::HOST_READ);
            }
            let cmd = e.finish()?;
            let id = self.dev.queue().submit([cmd])?;
            self.s.submitted(id);
            self.benutzt = true;
            self.dev.wait(id, 60_000_000_000)?;
        }
        let mut raw = alloc::vec![0u8; self.rb.size() as usize];
        self.rb.read(0, &mut raw)?;
        Ok((0..H as usize).flat_map(|y| raw[y * self.stride as usize..y * self.stride as usize + (B * 4) as usize].iter().copied()).collect())
    }

    /// a whole car
    fn auto(&mut self, a: Wagenart, farbe: u8, l: &Iso) -> gpu::Result<Vec<InstanceId>> {
        let mut ids = Vec::new();
        // (a boat stands on the plain with its keel)
        let tief = a.mass().tief;
        let l = &Iso::new(l.pos + Vec3::new(0.0, if tief > 0.0 { tief + 0.06 } else { 0.0 }, 0.0), l.rot);
        if let Some(q) = &self.netze.arten[a as usize] {
            for &(mesh, was) in &q.teile {
                let m = stoffe::stoff(was, farbe, false, false);
                ids.push(self.s.add(Instance { mesh, material: self.stoffe[m.1 as usize], transform: crate::fuhrpark::transform(l, [1.0; 3]) })?);
            }
        }
        Ok(ids)
    }

    /// a car somebody drives: part by part, its doors on the left open by so many radians, its lamps on
    fn auto_nah(&mut self, a: Wagenart, farbe: u8, l: &Iso, auf: f64, licht: bool) -> gpu::Result<Vec<InstanceId>> {
        use autos::laden::{Gruppe, Licht};
        let mut ids = Vec::new();
        let ordner = crate::arg("--zivil").or_else(crate::welt::munster);
        let teile = ordner.and_then(|o| autos::laden::nah(&o, a)).unwrap_or_default();
        // (the front left door's edge)
        let (z, x) = teile.iter().filter(|t| t.gruppe == Gruppe::Tuer(0)).flat_map(|t| &t.netz.0).fold((f32::MIN, 0.0f32), |a, q| (a.0.max(q[2]), a.1.max(if q[1] < 0.9 { q[0] } else { 0.0 })));
        for t in teile {
            let mesh = crate::bild_land::netz_hin(&mut self.r, &t.netz)?;
            let an = matches!(t.gruppe, Gruppe::Licht(Licht::Abblend | Licht::Tag | Licht::Schluss | Licht::Tacho | Licht::Dach)) && licht;
            let m = if an { stoffe::LEUCHTET } else { stoffe::stoff(t.stoff, farbe, false, false) };
            let mut o = *l;
            if let (Gruppe::Tuer(0) | Gruppe::Scheibe(4), true) = (t.gruppe, auf > 0.0) {
                let an = Vec3::new(x as f64 - 0.02, 0.0, z as f64);
                o = l.mul(&Iso::new(an, Quat::from_axis_angle(Vec3::Y, -auf))).mul(&Iso::new(-an, Quat::IDENTITY));
            }
            ids.push(self.s.add(Instance { mesh, material: self.stoffe[m.1 as usize], transform: crate::fuhrpark::transform(&o, [1.0; 3]) })?);
        }
        Ok(ids)
    }

    fn tageszeit(&mut self, z: crate::luft::Tageszeit) -> Result<(), String> {
        let q = Quality::of(&self.dev);
        crate::szene::einstellen(&mut self.s, &q, &crate::luft::licht(crate::luft::Ort::Land, z, crate::luft::Wetter::Klar)).map_err(text)
    }

    fn weg(&mut self, ids: &[InstanceId]) -> gpu::Result<()> {
        for i in ids {
            self.s.remove(*i)?;
        }
        Ok(())
    }
}

/// several pictures as one
struct Bogen {
    spalten: usize,
    bilder: Vec<Vec<u8>>,
}

impl Bogen {
    fn schreiben(&self, pfad: &str) -> Result<(), String> {
        let (b, h) = (B as usize, H as usize);
        let z = self.bilder.len().div_ceil(self.spalten);
        let breit = self.spalten * (b + 4);
        let mut p = alloc::vec![0u8; breit * z * (h + 4) * 4];
        for (n, q) in self.bilder.iter().enumerate() {
            let (x, y) = (n % self.spalten * (b + 4), n / self.spalten * (h + 4));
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
}

pub fn run(dir: &str) -> i32 {
    let nur = crate::arg("--nur").unwrap_or_else(|| String::from("bogen,innen,platz,film,wracks,stufen"));
    let arten: Option<Vec<String>> = crate::arg("--art").map(|a| a.split(',').map(String::from).collect());
    let mut w = match Bank::neu() {
        Ok(w) => w,
        Err(e) => {
            crate::out(&format!("{e}\n"));
            return 1;
        }
    };
    for n in nur.split(',') {
        let r = match n {
            "bogen" => bogen(&mut w, dir, &arten),
            "fahrer" => fahrer(&mut w, dir, &arten),
            "dellen" => dellen(&mut w, dir, &arten),
            "innen" => innen(&mut w, dir, &arten),
            "gesicht" => gesicht(&mut w, dir, &arten),
            "spiegel" => spiegel(&mut w, dir, &arten),
            "vergleich" => vergleich(&mut w, dir, &arten),
            "alle" => alle(&mut w, dir, &arten),
            "platz" => platz(&mut w, dir, &arten),
            "film" => film(&mut w, dir, &arten),
            "wracks" => wracks(&mut w, dir, &arten),
            "stufen" => stufen(&mut w, dir, &arten),
            "dinge" => dinge(&mut w, dir, &arten),
            _ => Err(format!("unbekannt: {n}")),
        };
        if let Err(e) = r {
            crate::out(&format!("{n}: {e}\n"));
            return 1;
        }
    }
    0
}

fn dabei(w: &Bank, arten: &Option<Vec<String>>) -> Vec<Wagenart> {
    Wagenart::ALLE.into_iter().filter(|a| w.netze.arten[*a as usize].is_some() && arten.as_ref().is_none_or(|v| v.iter().any(|n| a.mass().name.contains(n.as_str())))).collect()
}

fn bogen(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    for (n, a) in dabei(w, arten).into_iter().enumerate() {
        let m = a.mass();
        let farbe = game2_core::autos::farbe_wie(a, [0u8, 5, 8, 2, 3, 10, 13, 1, 12, 11, 4, 7, 9, 6][n % 14]);
        let ids = w.auto(a, farbe, &Iso::IDENTITY).map_err(text)?;
        let g = (m.halb[2] / 2.2).max(m.halb[1] / 1.5);
        let ziel = Vec3::new(0.0, 0.46 * m.halb[1], 0.0);
        let mut b = Bogen { spalten: 3, bilder: Vec::new() };
        for (o, grad) in [([3.4, 1.55, 4.3], 38.0), ([3.6, 1.70, -4.2], 38.0), ([6.0, 1.3, 0.1], 38.0), ([0.1, 1.3, 5.6], 38.0), ([-0.1, 1.4, -5.6], 38.0), ([-3.5, 1.5, -4.4], 38.0), ([2.0, 1.62, 2.6], 46.0), ([-3.4, 6.1, 5.2], 38.0), ([42.0, 12.0, 41.0], 38.0 * 0.32)] {
            let nah = if o[0] > 30.0 { 1.0 } else { g };
            b.bilder.push(w.bild(Vec3::new(o[0], if nah == 1.0 { o[1] } else { o[1] * (0.6 + 0.4 * g) }, o[2]) * 1.0 + Vec3::new(o[0], 0.0, o[2]) * (nah - 1.0), if o[1] == 1.62 { Vec3::new(0.3, 0.5 * m.halb[1], 0.45 * m.halb[2]) } else { ziel }, grad, 20).map_err(text)?);
        }
        b.schreiben(&format!("{dir}/bogen-{}.png", m.name))?;
        w.weg(&ids).map_err(text)?;
        crate::out(&format!("  bogen-{}: {:?} Dreiecke\n", m.name, w.netze.arten[a as usize].as_ref().map(|q| q.netz.zahl.clone())));
    }
    // ---- every paint
    let Some(a) = dabei(w, arten).first().copied() else { return Ok(()) };
    let mut ids = Vec::new();
    for f in 0..game2_core::autos::FARBEN {
        let l = Iso::new(Vec3::new((f % 9) as f64 * 2.6 - 10.4, 0.0, (f / 9) as f64 * -7.0), Quat::from_axis_angle(Vec3::Y, 0.35));
        ids.extend(w.auto(a, f, &l).map_err(text)?);
    }
    let b = Bogen { spalten: 1, bilder: alloc::vec![w.bild(Vec3::new(1.0, 4.6, 15.5), Vec3::new(0.0, 0.0, -3.0), 40.0, 20).map_err(text)?] };
    b.schreiben(&format!("{dir}/lacke.png"))?;
    w.weg(&ids).map_err(text)
}

/// the driven cars of a game as they are now, their lamps lit; the plain lies about nought
fn hin(w: &mut Bank, s: &game2_core::spiel::Spiel, auge: Vec3, dunkel: f32) -> Result<(), String> {
    let mut st = versetzt(autos::stand(s));
    for l in &mut st {
        if let Some(h) = l.haltung.as_mut() {
            if let Some(a) = alloc::sync::Arc::make_mut(h).auflieger.as_mut() {
                a.pos.x -= X;
            }
        }
    }
    w.autos.fahrende.dunkel = dunkel > 0.5;
    w.autos.setzen(&mut w.r, &mut w.s, &w.netze, &w.stoffe, &st, auge, true).map_err(text)?;
    let l = autos::fahren::lichter(&st, &w.autos.fahrende, auge, dunkel);
    w.s.set_lights(&l).map_err(text)
}

fn fahrer(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    use crate::luft::Tageszeit;
    const NICHTS: Eingabe = crate::t_jet::NICHTS;
    let null = Vec3::new(X, 0.0, 0.0);
    for (n, a) in dabei(w, arten).into_iter().filter(|a| a.texte().is_some()).enumerate() {
        let m = a.mass();
        let mut b = Bogen { spalten: 3, bilder: Vec::new() };
        let (mut s, nr) = crate::t_gefahren::steht(a, null, 0.0)?;
        if let Some(q) = s.autos.wagen.get_mut(&nr) {
            q.farbe = [0u8, 5, 8, 2, 3, 10, 9, 4, 6][n % 9];
        }
        if !s.wagen_einsteigen(nr) {
            return Err(format!("{}: niemand kommt hinein", m.name));
        }
        // ---- getting in: the driver's door
        for _ in 0..34 {
            s.tick(&NICHTS);
        }
        let g = (m.halb[2] / 2.2).max(m.halb[1] / 1.5);
        let von = |s: &game2_core::spiel::Spiel, x: f64, y: f64, z: f64| { let l = s.autos.wagen[&nr].lage; let o = Iso::new(l.pos - null, l.rot); (o.transform_point(Vec3::new(x * g, y * (0.6 + 0.4 * g), z * g)), o.transform_point(Vec3::new(0.0, 0.42 * m.halb[1], 0.0))) };
        let aussen = |w: &mut Bank, s: &game2_core::spiel::Spiel, b: &mut Bogen, x: f64, y: f64, z: f64, dunkel: f32| -> Result<(), String> {
            let (auge, ziel) = von(s, x, y, z);
            hin(w, s, auge, dunkel)?;
            b.bilder.push(w.bild(auge, ziel, 40.0, if dunkel > 0.0 { 40 } else { 20 }).map_err(text)?);
            Ok(())
        };
        let sitz = |w: &mut Bank, s: &game2_core::spiel::Spiel, b: &mut Bogen, dunkel: f32| -> Result<(), String> {
            let v = s.ansicht();
            let auge = v.eye - null;
            hin(w, s, auge, dunkel)?;
            b.bilder.push(w.bild(auge, auge + v.forward, 62.0, if dunkel > 0.0 { 40 } else { 20 }).map_err(text)?);
            Ok(())
        };
        aussen(w, &s, &mut b, 3.6, 1.6, 3.2, 0.0)?;
        // ---- in a bend
        let voll = s.panzer().map_or(5.0, |p| p.bau.w.vor);
        for t in 0..420 {
            s.tick(&Eingabe { vor: if t < 240 { 0.8 } else { 0.25 }, seite: if t < 200 { 0.0 } else { -1.0 }, ..NICHTS });
        }
        aussen(w, &s, &mut b, 3.4, 1.4, 4.2, 0.0)?;
        s.tick(&Eingabe { platz: Some(0), ..NICHTS });
        for _ in 0..60 {
            s.tick(&Eingabe { vor: 0.5, seite: -1.0, ..NICHTS });
        }
        sitz(w, &s, &mut b, 0.0)?;
        // ---- straight on, fast
        for _ in 0..900 {
            s.tick(&Eingabe { vor: 0.9, ..NICHTS });
        }
        sitz(w, &s, &mut b, 0.0)?;
        // (down at the wheel and the gauges; to the other side)
        s.tick(&Eingabe { vor: 0.6, blick_y: 0.42, ..NICHTS });
        s.tick(&Eingabe { vor: 0.6, ..NICHTS });
        sitz(w, &s, &mut b, 0.0)?;
        s.tick(&Eingabe { vor: 0.6, blick_y: -0.36, blick_x: 1.05, ..NICHTS });
        s.tick(&Eingabe { vor: 0.6, ..NICHTS });
        sitz(w, &s, &mut b, 0.0)?;
        s.tick(&Eingabe { blick_x: -1.05, blick_y: 0.02, ..NICHTS });
        // ---- it brakes, its lamps on; by night
        s.tick(&Eingabe { nebel: true, ..NICHTS });
        for _ in 0..24 {
            s.tick(&Eingabe { vor: -1.0, ..NICHTS });
        }
        aussen(w, &s, &mut b, -3.4, 1.7, -4.2, 0.0)?;
        w.tageszeit(Tageszeit::Nacht)?;
        sitz(w, &s, &mut b, 1.0)?;
        aussen(w, &s, &mut b, 3.6, 1.5, 4.6, 1.0)?;
        w.tageszeit(Tageszeit::Morgen)?;
        b.schreiben(&format!("{dir}/fahrer-{}.png", m.name))?;
        crate::out(&format!("  fahrer-{}: bis {:.0} km/h; {}\n", m.name, 3.6 * voll, w.autos.fahrende.stand()));
        w.autos.setzen(&mut w.r, &mut w.s, &w.netze, &w.stoffe, &[], null, true).map_err(text)?;
        w.s.set_lights(&[]).map_err(text)?;
    }
    Ok(())
}

fn dellen(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    const NICHTS: Eingabe = crate::t_jet::NICHTS;
    let null = Vec3::new(X, 0.0, 0.0);
    for a in dabei(w, arten).into_iter().filter(|a| a.texte().is_some()) {
        let m = a.mass();
        let mut b = Bogen { spalten: 3, bilder: Vec::new() };
        for kmh in [20.0, 40.0, 70.0] {
            let (mut s, nr) = crate::t_gefahren::drin(a)?;
            if let Some(q) = s.autos.wagen.get_mut(&nr) {
                q.farbe = 10;
            }
            let z = -m.halb[2] - 6.0;
            game2_core::welt::kiste(&mut s.sim, Vec3::new(X - 20.0, 0.0, z - 2.0), Vec3::new(X - 0.2, 5.0, z));
            crate::t_gefahren::schub(&mut s, kmh / 3.6);
            for t in 0..240 {
                s.tick(&Eingabe { vor: if t < 90 { 0.3 } else { -0.6 }, seite: if t < 90 { 0.0 } else { 1.0 }, ..NICHTS });
            }
            let l = s.autos.wagen[&nr].lage;
            let o = Iso::new(l.pos - null, l.rot);
            for (x, y, z) in [(3.4, 1.5, 4.3), (-3.6, 1.7, 3.4), (0.3, 1.2, 5.6)] {
                let auge = o.transform_point(Vec3::new(x, y, z) * (m.halb[2] / 2.2).max(m.halb[1] / 1.5));
                hin(w, &s, auge, 0.0)?;
                b.bilder.push(w.bild(auge, o.transform_point(Vec3::new(0.0, 0.45 * m.halb[1], 0.3 * m.halb[2])), 40.0, 20).map_err(text)?);
            }
            w.autos.setzen(&mut w.r, &mut w.s, &w.netze, &w.stoffe, &[], null, true).map_err(text)?;
        }
        b.schreiben(&format!("{dir}/dellen-{}.png", m.name))?;
    }
    Ok(())
}

/// where a kind's driver has the eyes: (in its frame) over the seat behind its steering wheel
fn auge(ordner: &str, a: Wagenart) -> Option<Vec3> {
    let l = autos::laden::nah(ordner, a)?.into_iter().find(|t| t.gruppe == autos::laden::Gruppe::Lenkrad)?;
    let n = l.netz.0.len().max(1) as f64;
    let m = l.netz.0.iter().fold(Vec3::ZERO, |s, p| s + Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)) * (1.0 / n);
    Some(m + Vec3::new(0.0, 0.385, -0.52))
}

fn innen(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    let ordner = crate::arg("--zivil").or_else(crate::welt::munster).unwrap_or_default();
    for (n, a) in dabei(w, arten).into_iter().enumerate() {
        let Some(o) = auge(&ordner, a) else { continue };
        let farbe = game2_core::autos::farbe_wie(a, [0u8, 5, 8, 2, 3, 10][n % 6]);
        let mut b = Bogen { spalten: 2, bilder: Vec::new() };
        let ids = w.auto_nah(a, farbe, &Iso::IDENTITY, 0.0, false).map_err(text)?;
        for (ziel, grad) in [(Vec3::new(-0.06, -0.14, 1.0), 66.0), (Vec3::new(-0.30, -0.62, 0.72), 58.0), (Vec3::new(-0.75, -0.30, -0.35), 74.0)] {
            b.bilder.push(w.bild(o, o + ziel, grad, 20).map_err(text)?);
        }
        w.weg(&ids).map_err(text)?;
        let ids = w.auto_nah(a, farbe, &Iso::IDENTITY, 1.10, false).map_err(text)?;
        b.bilder.push(w.bild(Vec3::new(2.5, 1.45, o.z - 0.55), Vec3::new(0.2, 0.72, o.z + 0.10), 50.0, 20).map_err(text)?);
        w.weg(&ids).map_err(text)?;
        w.tageszeit(crate::luft::Tageszeit::Nacht)?;
        let ids = w.auto_nah(a, farbe, &Iso::IDENTITY, 0.0, true).map_err(text)?;
        b.bilder.push(w.bild(Vec3::new(3.2, 1.5, 4.6), Vec3::new(0.0, 0.6, 0.4), 40.0, 40).map_err(text)?);
        b.bilder.push(w.bild(o, o + Vec3::new(-0.06, -0.22, 1.0), 66.0, 40).map_err(text)?);
        w.weg(&ids).map_err(text)?;
        w.tageszeit(crate::luft::Tageszeit::Morgen)?;
        b.schreiben(&format!("{dir}/innen-{}.png", a.mass().name))?;
    }
    Ok(())
}

/// beside a vehicle of the army, as its model is baked
fn vergleich(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    let name = crate::arg("--neben").unwrap_or_else(|| String::from("pickup_doppel"));
    let ordner = format!("{}/{name}", crate::arg("--armee").or_else(crate::welt::munster).unwrap_or_default());
    let art = Art::ALLE.into_iter().find(|a| a.datei() == name).ok_or_else(|| format!("--neben {name}: gibt es nicht"))?;
    let bau = game2_core::bauart::Bauart::lesen(art)?;
    let f = crate::fuhrpark::Lader::neu(alloc::vec![(ordner.clone(), Some(crate::bild_panzer::gruppierung(&bau)))]).naechstes()?.ok_or_else(|| format!("{ordner}: kein Modell"))?;
    let mut v = crate::fuhrpark::Vorrat::default();
    let modell = crate::fuhrpark::Modell::neu(&mut w.r, &mut v, &f)?;
    let r = &mut w.r;
    let mut da = crate::fuhrpark::Gefaehrt::neu(&mut w.s, &modell, &mut |k| v.stoff(r, &f.doc.materials[k], [1.0; 3])).map_err(text)?;
    da.setzen(&mut w.s, &modell, &mut |_| Some((Iso::IDENTITY, [1.0; 3]))).map_err(text)?;
    let mut x = 0.0;
    let mut wagen = Vec::new();
    for (n, a) in dabei(w, arten).into_iter().take(6).enumerate() {
        let s = if n % 2 == 0 { 1.0 } else { -1.0 };
        if n % 2 == 0 { x += 1.45 + a.mass().halb[0] + if n == 0 { 0.5 } else { 0.0 } }
        wagen.extend(w.auto(a, [0u8, 5, 8, 3, 2, 10][n], &Iso::new(Vec3::new(s * x, 0.0, 0.0), Quat::IDENTITY)).map_err(text)?);
        if n % 2 == 1 { x += a.mass().halb[0] }
    }
    let mut b = Bogen { spalten: 2, bilder: Vec::new() };
    for (o, z) in [([4.6, 1.9, 7.4], [0.0, 0.7, 0.0]), ([4.8, 2.1, -7.2], [0.0, 0.7, 0.0]), ([1.4, 1.5, 4.9], [1.2, 0.7, 1.2]), ([-0.4, 4.8, 8.4], [0.0, 0.4, 0.0])] {
        b.bilder.push(w.bild(Vec3::new(o[0], o[1], o[2]), Vec3::new(z[0], z[1], z[2]), 42.0, 24).map_err(text)?);
    }
    b.schreiben(&format!("{dir}/vergleich.png"))?;
    w.weg(&wagen).map_err(text)?;
    da.weg(&mut w.s).map_err(text)
}

/// each kind's face and its tail, near
fn gesicht(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    for (nr, gruppe) in dabei(w, arten).chunks(5).enumerate() {
        let mut b = Bogen { spalten: 4, bilder: Vec::new() };
        for (k, &a) in gruppe.iter().enumerate() {
            let m = a.mass();
            let ids = w.auto(a, game2_core::autos::farbe_wie(a, [0u8, 5, 8, 2, 3, 10, 13, 1, 12, 11][(nr * 5 + k) % 10]), &Iso::IDENTITY).map_err(text)?;
            // (as far off as it is broad; what lies on the water stands on its keel here)
            let (b0, h) = (m.halb[0].max(0.62 * m.halb[1]), 0.72 * m.halb[1].min(1.35) + if m.tief > 0.0 { m.tief } else { 0.0 });
            for (x, s) in [(0.10, 1.0), (1.55, 1.0), (-0.10, -1.0), (-1.55, -1.0)] {
                let ziel = Vec3::new(0.12 * x * b0, h, s * m.halb[2]);
                b.bilder.push(w.bild(ziel + Vec3::new(x * b0, 0.42 * b0, s * (3.5 - 0.5 * x.abs()) * b0), ziel, 36.0, 20).map_err(text)?);
            }
            w.weg(&ids).map_err(text)?;
        }
        b.schreiben(&format!("{dir}/gesicht-{nr}.png"))?;
        crate::out(&format!("  gesicht-{nr}: {}\n", gruppe.iter().map(|a| a.mass().name).collect::<Vec<_>>().join(", ")));
    }
    Ok(())
}

/// where a kind's mirrors are, in its frame: on the left, in the middle, on the right
fn spiegelorte(ordner: &str, a: Wagenart) -> [Option<Vec3>; 3] {
    let feld = autos::tafel::nr("ziv_spiegel").map(|n| autos::tafel::plaetze()[n].map(|v| v as f32 / autos::tafel::SEITE as f32)).unwrap_or_default();
    let mut s = [(Vec3::ZERO, 0.0f64); 3];
    for t in autos::laden::nah(ordner, a).unwrap_or_default() {
        for (p, u) in t.netz.0.iter().zip(&t.netz.2).filter(|_| t.stoff == autos::stoffe::Teilstoff::Teile) {
            if u[0] >= feld[0] && u[0] <= feld[0] + feld[2] && u[1] >= feld[1] && u[1] <= feld[1] + feld[3] {
                let q = &mut s[if p[0] > 0.2 { 0 } else if p[0] < -0.2 { 2 } else { 1 }];
                *q = (q.0 + Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64), q.1 + 1.0);
            }
        }
    }
    s.map(|(p, n)| (n > 0.0).then(|| p * (1.0 / n)))
}

/// what each driver sees from the seat: ahead, the mirror on the left, the one in the middle or on the right; ahead and at the left one by night
fn spiegel(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    use crate::luft::Tageszeit;
    const NICHTS: Eingabe = crate::t_jet::NICHTS;
    let ordner = crate::arg("--zivil").or_else(crate::welt::munster).unwrap_or_default();
    let null = Vec3::new(X, 0.0, 0.0);
    let mit: Vec<(Wagenart, [Option<Vec3>; 3])> = dabei(w, arten).into_iter().filter(|a| a.texte().is_some()).map(|a| (a, spiegelorte(&ordner, a))).filter(|q| q.1.iter().any(|o| o.is_some())).collect();
    for (nr, gruppe) in mit.chunks(6).enumerate() {
        let mut b = Bogen { spalten: 5, bilder: Vec::new() };
        for &(a, orte) in gruppe {
            let (mut s, k) = crate::t_gefahren::steht(a, null, 0.0)?;
            if !s.wagen_einsteigen(k) {
                return Err(format!("{}: niemand kommt hinein", a.mass().name));
            }
            s.tick(&Eingabe { platz: Some(0), ..NICHTS });
            for _ in 0..200 {
                s.tick(&NICHTS);
            }
            let l = s.autos.wagen[&k].lage;
            let o = Iso::new(l.pos - null, l.rot);
            let auge = s.ansicht().eye - null;
            let vorn = auge + o.rot.rotate(Vec3::new(0.0, -0.10, 1.0));
            let am = |p: Option<Vec3>| p.map_or(vorn, |p| o.transform_point(p));
            let links = am(orte[0].or(orte[2]));
            for (ziel, grad, nacht) in [(vorn, 84.0, false), (links, 34.0, false), (am(orte[1].or(orte[2])), 30.0, false), (vorn, 84.0, true), (links, 34.0, true)] {
                w.tageszeit(if nacht { Tageszeit::Nacht } else { Tageszeit::Morgen })?;
                hin(w, &s, auge, if nacht { 1.0 } else { 0.0 })?;
                b.bilder.push(w.bild(auge, ziel, grad, if nacht { 40 } else { 20 }).map_err(text)?);
            }
            w.tageszeit(Tageszeit::Morgen)?;
            w.autos.setzen(&mut w.r, &mut w.s, &w.netze, &w.stoffe, &[], null, true).map_err(text)?;
            w.s.set_lights(&[]).map_err(text)?;
        }
        b.schreiben(&format!("{dir}/spiegel-{nr}.png"))?;
        crate::out(&format!("  spiegel-{nr}: {}\n", gruppe.iter().map(|a| a.0.mass().name).collect::<Vec<_>>().join(", ")));
    }
    Ok(())
}

/// all kinds in a row, each from its five sides, small: the sheet of the whole fleet
fn alle(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    let v = dabei(w, arten);
    for (nr, gruppe) in v.chunks(6).enumerate() {
        let mut b = Bogen { spalten: 5, bilder: Vec::new() };
        for (k, &a) in gruppe.iter().enumerate() {
            let ids = w.auto(a, ((nr * 6 + k) * 5 % game2_core::autos::FARBEN as usize) as u8, &Iso::IDENTITY).map_err(text)?;
            let m = a.mass();
            let weit = m.halb[2].max(1.6 * m.halb[1]) + 1.9;
            let ziel = Vec3::new(0.0, 0.42 * m.halb[1], 0.0);
            for (x, y, z) in [(0.62, 0.32, 1.0), (-0.62, 0.36, -1.0), (1.35, 0.20, 0.02), (0.02, 0.18, 1.25), (0.5, 0.95, 0.75)] {
                b.bilder.push(w.bild(Vec3::new(x * weit * 1.35, y * weit + 0.4, z * weit * 1.35), ziel, 27.0, 20).map_err(text)?);
            }
            w.weg(&ids).map_err(text)?;
        }
        b.schreiben(&format!("{dir}/alle-{nr}.png"))?;
    }
    Ok(())
}

/// a car park: rows of all kinds in all paints
fn platz(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    let v: Vec<Wagenart> = dabei(w, arten).into_iter().filter(|a| !a.mass().gross).collect();
    if v.is_empty() { return Ok(()) }
    let mut ids = Vec::new();
    let z = |i: usize, k: u64| game2_core::munster::wurf(i as i64, 5, k);
    for i in 0..220usize {
        let (r, s) = (i / 22, i % 22);
        if z(i, 1) < 0.12 { continue }
        let a = v[(z(i, 2) * v.len() as f64) as usize % v.len()];
        let farbe = (z(i, 3) * game2_core::autos::FARBEN as f64) as u8;
        // (two rows nose to nose, a lane, two rows)
        let l = Iso::new(Vec3::new((s as f64 - 10.5) * 2.55 + 0.2 * (z(i, 4) - 0.5), 0.0, -((r / 2) as f64) * 16.4 - (r % 2) as f64 * 5.4), Quat::from_axis_angle(Vec3::Y, if (r % 2 == 0) != (z(i, 5) < 0.3) { core::f64::consts::PI } else { 0.0 } + 0.03 * (z(i, 6) - 0.5)));
        ids.extend(w.auto(a, farbe, &l).map_err(text)?);
    }
    let mut b = Bogen { spalten: 2, bilder: Vec::new() };
    for (o, zi, grad) in [([9.0, 6.0, 11.0], [-3.0, 0.4, -4.0], 50.0), ([1.6, 1.7, 5.4], [-3.5, 0.6, -1.0], 60.0), ([14.0, 9.0, 27.0], [0.0, 0.0, -8.0], 44.0), ([60.0, 34.0, 130.0], [0.0, 0.0, -20.0], 24.0)] {
        b.bilder.push(w.bild(Vec3::new(o[0], o[1], o[2]), Vec3::new(zi[0], zi[1], zi[2]), grad, 24).map_err(text)?);
    }
    w.tageszeit(crate::luft::Tageszeit::Abend)?;
    b.bilder.push(w.bild(Vec3::new(9.0, 6.0, 11.0), Vec3::new(-3.0, 0.4, -4.0), 50.0, 40).map_err(text)?);
    w.tageszeit(crate::luft::Tageszeit::Nacht)?;
    b.bilder.push(w.bild(Vec3::new(9.0, 6.0, 11.0), Vec3::new(-3.0, 0.4, -4.0), 50.0, 40).map_err(text)?);
    w.tageszeit(crate::luft::Tageszeit::Morgen)?;
    b.schreiben(&format!("{dir}/platz.png"))?;
    w.weg(&ids).map_err(text)
}

/// the tank as boxes: its tracks, its hull, its turret
fn klotz(w: &mut Bank, l: &Iso, ids: &mut Vec<InstanceId>) -> gpu::Result<()> {
    if ids.is_empty() {
        for k in 0..8 {
            ids.push(w.s.add(Instance { mesh: w.kasten, material: if k < 6 { w.kette } else { w.wanne }, transform: Transform::at([0.0; 3]) })?);
        }
    }
    let teile: [([f64; 3], [f32; 3], f64); 8] = [
        ([1.39, 0.42, 0.0], [0.635, 0.84, 5.0], 0.0), ([-1.39, 0.42, 0.0], [0.635, 0.84, 5.0], 0.0),
        ([1.39, 0.62, 2.95], [0.635, 0.55, 1.2], -0.62), ([-1.39, 0.62, 2.95], [0.635, 0.55, 1.2], -0.62),
        ([1.39, 0.62, -2.95], [0.635, 0.55, 1.2], 0.62), ([-1.39, 0.62, -2.95], [0.635, 0.55, 1.2], 0.62),
        ([0.0, 1.1, 0.0], [3.4, 0.8, 7.2], 0.0), ([0.0, 1.9, -0.3], [2.5, 0.75, 4.4], 0.0),
    ];
    for (id, (o, g, nick)) in ids.iter().zip(teile) {
        let i = l.mul(&Iso::new(Vec3::new(o[0], o[1], o[2]), Quat::from_axis_angle(Vec3::X, nick)));
        w.s.set_transform(*id, &crate::fuhrpark::transform(&i, g))?;
    }
    Ok(())
}

const LAGEN: [(&str, f64, f64); 3] = [("laengs", 0.0, 1.25), ("quer", 90.0, 0.4), ("schraeg", 35.0, 0.6)];

fn versetzt(mut v: Vec<autos::Lage>) -> Vec<autos::Lage> {
    for l in &mut v {
        l.lage.pos.x -= X;
    }
    v
}

fn film(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    for a in dabei(w, arten).into_iter().filter(|a| !a.mass().gross) {
        for (name, grad, seit) in LAGEN {
            let mut s = crate::t_autos::aufbau(Art::Leopard, a, 4.0, grad, seit)?;
            for q in s.autos.wagen.values_mut() {
                q.farbe = 10;
            }
            crate::t_autos::anschieben(&mut s, 25.0 / 3.6);
            let mut b = Bogen { spalten: 4, bilder: Vec::new() };
            let mut tank = Vec::new();
            let ort = s.autos.wagen.values().next().map_or(Vec3::ZERO, |q| q.lage.pos) - Vec3::new(X, 0.0, 0.0);
            let mut laengste = 0;
            for _ in 0..12 {
                for _ in 0..13 {
                    s.tick(&Eingabe { vor: 0.55, ..crate::t_jet::NICHTS });
                    let st = versetzt(autos::stand(&s));
                    w.autos.setzen(&mut w.r, &mut w.s, &w.netze, &w.stoffe, &st, ort + Vec3::new(6.0, 2.0, 3.0), true).map_err(text)?;
                    laengste = laengste.max(w.autos.zeit[0]);
                }
                let mut l = crate::t_panzer::lage(&s);
                l.pos.x -= X;
                klotz(w, &l, &mut tank).map_err(text)?;
                b.bilder.push(w.bild(ort + Vec3::new(6.6, 2.6, -4.6), ort + Vec3::new(0.0, 0.5, 0.4), 44.0, 10).map_err(text)?);
            }
            b.schreiben(&format!("{dir}/film-{}-{name}.png", a.mass().name))?;
            crate::out(&format!("  film-{}-{name}: ein Bild lang höchstens {laengste} µs zu verformen\n", a.mass().name));
            // ---- what is left, near by, from two sides
            let mut b = Bogen { spalten: 2, bilder: Vec::new() };
            for _ in 0..200 {
                s.tick(&Eingabe { vor: 1.0, ..crate::t_jet::NICHTS });
            }
            let st = versetzt(autos::stand(&s));
            w.autos.setzen(&mut w.r, &mut w.s, &w.netze, &w.stoffe, &st, ort + Vec3::new(4.0, 2.0, 3.0), true).map_err(text)?;
            w.weg(&tank).map_err(text)?;
            let o = st.first().map_or(ort, |l| l.lage.pos);
            for q in [Vec3::new(3.6, 1.9, 3.6), Vec3::new(-3.4, 2.4, -3.9), Vec3::new(0.5, 6.0, 1.5), Vec3::new(2.4, 1.0, -2.6)] {
                b.bilder.push(w.bild(o + q, o + Vec3::new(0.0, 0.3, 0.0), 46.0, 20).map_err(text)?);
            }
            b.schreiben(&format!("{dir}/rest-{}-{name}.png", a.mass().name))?;
            w.autos.setzen(&mut w.r, &mut w.s, &w.netze, &w.stoffe, &[], ort, true).map_err(text)?;
        }
    }
    Ok(())
}

fn wracks(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    let mut b = Bogen { spalten: 3, bilder: Vec::new() };
    for (n, a) in dabei(w, arten).into_iter().enumerate() {
        for k in 0..3 {
            // (pushed by a lorry, hit by a shell, burnt out)
            let mut s = crate::t_autos::aufbau(if k == 0 { Art::LkwHx } else { Art::Leopard }, a, 5.0, [25.0, 60.0, 60.0][k], 0.5)?;
            for q in s.autos.wagen.values_mut() {
                q.farbe = [0, 3, 8, 5, 2, 12][n % 6];
            }
            let ort = s.autos.wagen.values().next().map_or(Vec3::ZERO, |q| q.lage.pos);
            if k == 0 {
                crate::t_autos::anschieben(&mut s, 45.0 / 3.6);
            } else {
                let game2_core::spiel::Spiel { autos, sim, laute, .. } = &mut s;
                autos.beschuss(sim, None, ort + if k == 1 { Vec3::new(3.0, 0.1, 2.5) } else { Vec3::new(0.6, 0.6, 0.5) }, Vec3::Z, 7.0, 1.0, laute);
            }
            for _ in 0..if k == 2 { 60 * 45 } else { 200 } {
                s.tick(&crate::t_jet::NICHTS);
            }
            let st = versetzt(autos::stand(&s));
            let o = st.first().map_or(ort, |l| l.lage.pos);
            w.autos.setzen(&mut w.r, &mut w.s, &w.netze, &w.stoffe, &st, o + Vec3::new(4.0, 2.0, 3.0), true).map_err(text)?;
            let g = (a.mass().halb[2] / 2.2).max(1.0);
            b.bilder.push(w.bild(o + Vec3::new(3.6 * g, 2.1, 3.9 * g), o + Vec3::new(0.0, 0.5, 0.0), 42.0, 20).map_err(text)?);
            w.autos.setzen(&mut w.r, &mut w.s, &w.netze, &w.stoffe, &[], ort, true).map_err(text)?;
        }
    }
    b.schreiben(&format!("{dir}/wracks.png"))
}

/// what still stands about as a plain shape of dinge.rs
fn dinge(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    use crate::bild_land::haeuser::{dinge, modelle};
    let stoffe = crate::bild_land::stoffe_hin(&mut w.r, &(crate::bild_land::STOFFE[0])(), &mut Vec::new()).map_err(text)?;
    let mut b = Bogen { spalten: 6, bilder: Vec::new() };
    for a in modelle::DINGE {
        let name = format!("{a:?}").to_lowercase();
        if !arten.as_ref().is_some_and(|v| v.contains(&name)) {
            continue;
        }
        for v in 0..dinge::zahl(a) {
            let m = dinge::modell(a, v);
            let mut ids = Vec::new();
            let mut r = 0.5f32;
            for (s, n) in &m.nah {
                r = n.0.iter().fold(r, |r, q| r.max(q[0].abs()).max(q[2].abs()).max(0.7 * q[1]));
                let Some(&material) = stoffe.get(s.1 as usize).filter(|_| s.0 == 0) else { continue };
                let mesh = crate::bild_land::netz_hin(&mut w.r, n).map_err(text)?;
                ids.push(w.s.add(Instance { mesh, material, transform: Transform::at([0.0; 3]) }).map_err(text)?);
            }
            crate::out(&format!("  {name} {v}: {} Dreiecke, {r:.1} m\n", m.nah.iter().map(|n| n.1.3.len() / 3).sum::<usize>()));
            let r = r as f64;
            for (x, y, z) in [(1.5, 0.9, 2.1), (-1.7, 1.0, -1.9), (0.7, 2.4, 0.9)] {
                b.bilder.push(w.bild(Vec3::new(x * r, y * r + 0.6, z * r), Vec3::new(0.0, 0.25 * r, 0.0), 42.0, 12).map_err(text)?);
            }
            w.weg(&ids).map_err(text)?;
        }
    }
    b.schreiben(&format!("{dir}/dinge.png"))
}

/// a picture's middle, `f` times as large, every point a square
fn lupe(p: &[u8], f: usize) -> Vec<u8> {
    let (b, h) = (B as usize, H as usize);
    let (x0, y0) = ((b - b / f) / 2, (h - h / f) / 2);
    (0..h).flat_map(|y| (0..b).flat_map(move |x| { let i = ((y0 + y / f) * b + x0 + x / f) * 4; [i, i + 1, i + 2, i + 3] })).map(|i| p.get(i).copied().unwrap_or(0)).collect()
}

/// where one stage gives way to the next: at that distance the finer one, the coarser one, the picture's own points enlarged.  What differs there is what one
/// may see change
fn stufen(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    use render3d::Lod;
    let alle = w.netze.stufen.clone();
    let mal = |w: &mut Bank, wie: f32| -> gpu::Result<()> {
        for (m, l) in &alle {
            w.r.set_lods(*m, &l.iter().map(|l| Lod { mesh: l.mesh, below: if l.mesh.is_some() { l.below * wie } else { l.below } }).collect::<Vec<_>>())?;
        }
        Ok(())
    };
    for a in dabei(w, arten) {
        let m = a.mass();
        let ids = w.auto(a, 3, &Iso::IDENTITY).map_err(text)?;
        let mut b = Bogen { spalten: 2, bilder: Vec::new() };
        for (weit, f) in [(15.3f64, 2), (39.8, 5), (110.0, 13), (346.0, 40)] {
            let k = weit * m.halb[2] / 2.14 / 6.73;
            for wie in [0.72f32, 1.38] {
                mal(w, wie).map_err(text)?;
                let p = w.bild(Vec3::new(4.2 * k, 1.6 * k, 5.0 * k), Vec3::new(0.0, 0.45 * m.halb[1], 0.0), 60.0, 24).map_err(text)?;
                b.bilder.push(lupe(&p, f));
            }
        }
        mal(w, 1.0).map_err(text)?;
        b.schreiben(&format!("{dir}/stufen-{}.png", m.name))?;
        w.weg(&ids).map_err(text)?;
    }
    Ok(())
}
