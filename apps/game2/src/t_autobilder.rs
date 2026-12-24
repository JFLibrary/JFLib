// t_autobilder -- (the region) game2 --autos-bilder DIR [--zivil DIR] [--nur bogen,film,wracks]: the cars that were left behind by themselves, on a plain, in the
// light of the region: no land, no town, so it needs little of the card and is quick
//
//   bogen     each kind that is baked: from four sides near by, from 60 m; its paints
//   film      a battle tank drives over one, lengthwise, across, askew: twelve moments each (the tank as plain boxes: its tracks, its hull)
//   wracks    what is left of each kind
//   stufen    a kind where one stage gives way to the next, before and after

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
        let stoffe = crate::bild_land::stoffe_hin(&mut r, &stoffe::stoffe(), &mut Vec::new()).map_err(text)?;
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
            self.dev.wait(id, 20_000_000_000)?;
        }
        let mut raw = alloc::vec![0u8; self.rb.size() as usize];
        self.rb.read(0, &mut raw)?;
        Ok((0..H as usize).flat_map(|y| raw[y * self.stride as usize..y * self.stride as usize + (B * 4) as usize].iter().copied()).collect())
    }

    /// a whole car
    fn auto(&mut self, a: Wagenart, farbe: u8, l: &Iso) -> gpu::Result<Vec<InstanceId>> {
        let mut ids = Vec::new();
        if let Some(q) = &self.netze.arten[a as usize] {
            for &(mesh, was) in &q.teile {
                let m = stoffe::stoff(was, farbe, false, false);
                ids.push(self.s.add(Instance { mesh, material: self.stoffe[m.1 as usize], transform: crate::fuhrpark::transform(l, [1.0; 3]) })?);
            }
        }
        Ok(ids)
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
    let nur = crate::arg("--nur").unwrap_or_else(|| String::from("bogen,film,wracks,stufen"));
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
            "film" => film(&mut w, dir, &arten),
            "wracks" => wracks(&mut w, dir, &arten),
            "stufen" => stufen(&mut w, dir, &arten),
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
        let farbe = [0u8, 5, 8, 2, 3, 10, 13, 1, 12, 11, 4, 7, 9, 6][n % 14];
        let ids = w.auto(a, farbe, &Iso::IDENTITY).map_err(text)?;
        let g = (m.halb[2] / 2.2).max(m.halb[1] / 1.5);
        let ziel = Vec3::new(0.0, 0.46 * m.halb[1], 0.0);
        let mut b = Bogen { spalten: 3, bilder: Vec::new() };
        for (o, grad) in [([3.4, 1.55, 4.3], 38.0), ([-3.7, 1.75, 4.1], 38.0), ([3.6, 1.70, -4.2], 38.0), ([-3.5, 1.5, -4.4], 38.0), ([2.0, 1.62, 2.6], 46.0), ([42.0, 12.0, 41.0], 38.0 * 0.32)] {
            let nah = if o[0] > 30.0 { 1.0 } else { g };
            b.bilder.push(w.bild(Vec3::new(o[0], if nah == 1.0 { o[1] } else { o[1] * (0.6 + 0.4 * g) }, o[2]) * 1.0 + Vec3::new(o[0], 0.0, o[2]) * (nah - 1.0), if o[1] == 1.62 { Vec3::new(0.3, 0.5 * m.halb[1], 0.45 * m.halb[2]) } else { ziel }, grad, 20).map_err(text)?);
        }
        b.schreiben(&format!("{dir}/bogen-{}.png", m.name))?;
        w.weg(&ids).map_err(text)?;
        crate::out(&format!("  bogen-{}: {:?} Dreiecke\n", m.name, w.netze.arten[a as usize].as_ref().map(|q| q.netz.zahl)));
    }
    // ---- every paint
    let Some(a) = dabei(w, arten).first().copied() else { return Ok(()) };
    let mut ids = Vec::new();
    for f in 0..14u8 {
        let l = Iso::new(Vec3::new((f % 7) as f64 * 2.9 - 8.7, 0.0, if f < 7 { 0.0 } else { -7.0 }), Quat::from_axis_angle(Vec3::Y, 0.35));
        ids.extend(w.auto(a, f, &l).map_err(text)?);
    }
    let b = Bogen { spalten: 1, bilder: alloc::vec![w.bild(Vec3::new(1.0, 4.6, 15.5), Vec3::new(0.0, 0.0, -3.0), 40.0, 20).map_err(text)?] };
    b.schreiben(&format!("{dir}/lacke.png"))?;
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

fn stufen(w: &mut Bank, dir: &str, arten: &Option<Vec<String>>) -> Result<(), String> {
    for a in dabei(w, arten) {
        let m = a.mass();
        let ids = w.auto(a, 3, &Iso::IDENTITY).map_err(text)?;
        let mut b = Bogen { spalten: 4, bilder: Vec::new() };
        // (seen as large at each distance)
        for weit in [20.0f64, 30.0, 38.0, 48.0, 90.0, 130.0, 165.0, 220.0] {
            let k = weit / 6.8;
            let g = 2.0 * physics::math::atan2(0.42 * m.halb[2].max(m.halb[1]) / 2.2 * 5.6 / 6.8, k).to_degrees();
            b.bilder.push(w.bild(Vec3::new(4.2 * k, 1.6 * k, 5.0 * k), Vec3::new(0.0, 0.45 * m.halb[1], 0.0), g, 24).map_err(text)?);
        }
        b.schreiben(&format!("{dir}/stufen-{}.png", m.name))?;
        w.weg(&ids).map_err(text)?;
    }
    Ok(())
}
