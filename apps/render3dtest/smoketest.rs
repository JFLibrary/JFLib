// smoketest -- (engine wave 1) smoke, dust and fire (render3d's smoke.rs, smoke_sheet.rs, effects.rs)
//   render3dtest --smoke-sheets DIR [--tile N] [--frames N]   the pictures of the puffs as PNGs, a file per kind
//   render3dtest --smoke-shots DIR [--nur NAME,..] [--res WxH] [--wind X,Z] [--eye X,Y,Z] [--plain] [--single]   the ready-made effects over
//                                                             time in a small scene, a sheet of twelve moments each (a frame every 1/60 s,
//                                                             as a game draws them); --single: each moment as a picture besides
//   the test group is pufftest.rs's

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;

use crate::tests::{out, T};

/// the pictures of an array of textures (their finest level), one after the other
pub fn layers_of(t: &mut T, dev: &Device, tex: &Texture) -> Option<Vec<u8>> {
    let (w, h, n) = (tex.width(), tex.height(), tex.layers());
    let row = (w * 4).next_multiple_of(256);
    let size = row as u64 * h as u64 * n as u64;
    let rb = t.res(dev.create_buffer(&BufferDesc { size, usage: BufferUsage::NONE, memory: MemoryKind::Readback }), "read-back")?;
    let mut e = t.res(dev.encoder(), "encoder")?;
    e.texture_barrier(tex, Layout::Sampled, Layout::CopySrc);
    e.copy_texture_to_buffer(TextureRegion::mip(tex, 0), &rb, DataLayout { offset: 0, bytes_per_row: row, rows_per_image: 0 });
    e.texture_barrier(tex, Layout::CopySrc, Layout::Sampled);
    e.barrier(Access::COPY_WRITE, Access::HOST_READ);
    let c = t.res(e.finish(), "finish")?;
    let id = t.res(dev.queue().submit([c]), "submit")?;
    t.res(dev.wait(id, 20_000_000_000), "wait")?;
    let mut raw = vec![0u8; size as usize];
    t.res(rb.read(0, &mut raw), "read")?;
    let mut v = Vec::with_capacity((w * h * n * 4) as usize);
    for r in raw.chunks_exact(row as usize) {
        v.extend_from_slice(&r[..w as usize * 4]);
    }
    Some(v)
}

/// a renderer's sheets of every kind
fn sheets_of(dev: &Device, tile: u32, frames: u32) -> gpu::Result<(Texture, Texture)> {
    let mut r = render3d::Renderer::new(dev, &render3d::RendererDesc::new(Format::Rgba8Srgb))?;
    let mut s = render3d::Scene::new(&r)?;
    let mut d = render3d::SmokeDetail::new();
    (d.tile, d.frames) = (tile, frames);
    s.set_smoke(Some(&d))?;
    for k in render3d::Sheet::ALL {
        let mut e = render3d::Emitter::new(1);
        e.puff = Some(render3d::Puff::new(k));
        s.add_emitter(&e)?;
    }
    s.prepare(&mut r)?;
    let Some([a, b, _]) = r.smoke_sheets() else { return Err(GpuError::Invalid("no sheets")) };
    Ok((a.clone(), b.clone()))
}

/// the sheets lit by a sun from the upper right, a row per variant in light smoke, then in dark smoke
pub fn smoke_sheets(dir: &str) -> i32 {
    let mut t = T { fails: 0, validate: false, inst: None };
    let Some(g) = crate::tests::setup(&mut t) else { return 0 };
    let Some(dev) = t.res(g.adapter.create_device(&DeviceDesc::DEFAULT), "device") else { return 1 };
    let tile = plat::arg_value("--tile").and_then(|v| v.parse().ok()).unwrap_or(128);
    let frames = plat::arg_value("--frames").and_then(|v| v.parse().ok()).unwrap_or(24);
    let t0 = plat::time_us();
    let Some((a, b)) = t.res(sheets_of(&dev, tile, frames), "sheets") else { return 1 };
    let t1 = plat::time_us();
    let _ = dev.wait_idle();
    let t2 = plat::time_us();
    out(&format!("sheets: {:.1} ms on the CPU, {:.1} ms with the GPU; {:.1} MB", (t1 - t0) as f64 / 1e3, (t2 - t0) as f64 / 1e3, (a.width() * a.height() * a.layers() * 4) as f64 * 2.25 * 1.333 / 1e6));
    let (Some(pa), Some(pb)) = (layers_of(&mut t, &dev, &a), layers_of(&mut t, &dev, &b)) else { return 1 };
    let n = tile as usize;
    let sq = |v: u8| { let x = v as f32 / 255.0; x * x };
    for (k, name) in ["smoke", "wisp", "dust", "fire", "blast", "spray"].into_iter().enumerate() {
        let cols = 8usize.min(frames as usize);
        let (w, h) = (cols * n, 4 * n);
        let mut img = vec![255u8; w * h * 4];
        for row in 0..4 {
            for col in 0..cols {
                let f = (col * (frames as usize - 1)) / (cols - 1);
                let layer = (k * 2 + row % 2) * frames as usize + f;
                for y in 0..n {
                    for x in 0..n {
                        let i = (layer * n * n + y * n + x) * 4;
                        let (p, q) = (&pa[i..i + 4], &pb[i..i + 4]);
                        let l = [0.40f32, 0.42, 0.18];
                        let sun = l[0] * sq(p[0]) + l[1] * sq(p[1]) + l[2] * sq(q[2]);
                        let amb = 0.32 * sq(p[1]) + 0.12 * sq(q[1]) + 0.22 * 0.25 * (sq(p[0]) + sq(q[0]) + sq(p[2]) + sq(q[2])) * 2.0;
                        let al = p[3] as f32 / 255.0;
                        let heat = q[3] as f32 / 255.0;
                        let dark = row >= 2;
                        let alb = if dark { [0.10, 0.095, 0.09] } else { [0.80, 0.79, 0.77] };
                        let bg = [0.28 + 0.1 * y as f32 / n as f32, 0.38, 0.55 - 0.2 * y as f32 / n as f32];
                        for ch in 0..3 {
                            let e = if k == 3 || k == 4 { [9.0, 9.0 * heat, 8.0 * heat * heat * heat][ch] * heat * heat * heat * [1.0, 0.42, 0.10][ch] } else { 0.0 };
                            let a2 = if k == 3 { al * 0.35 } else { al };
                            let c = bg[ch] * (1.0 - a2) + al * (alb[ch] * (sun * 1.0 + amb) + e);
                            let c = c / (1.0 + 0.25 * c);
                            let o = ((row * n + y) * w + col * n + x) * 4 + 2 - ch;
                            img[o] = crate::cpu::srgb_encode(c as f64);
                        }
                    }
                }
            }
        }
        let file = format!("{dir}/{name}.png");
        t.ok(plat::write_file(&file, &img_png::encode(&img, w, h, w * 4, false)), &file);
    }
    (t.fails > 0) as i32
}

// ---------------------------------------------------------------- the effects over time

use render3d::effects::{Dose, Effect, Effects, Source};
use render3d::{Camera, Instance, Light, Material, Quality, Renderer, RendererDesc, Scene, Shadows, SkyLight, Sun, Tonemap, Transform};

/// open ground, a house of 8 x 5 x 6 m with a chimney (its top at CHIMNEY), a wall, a post, a crate, in the morning
pub const CHIMNEY: [f64; 3] = [-5.0, 7.6, -7.0];

pub fn yard(r: &mut Renderer, q: &Quality, aspect: f64) -> gpu::Result<Scene> {
    let mut s = Scene::new(r)?;
    let cube = r.add_mesh(&crate::common::cube().data())?;
    let mut thing = |s: &mut Scene, c: [f32; 3], at: [f64; 3], size: [f32; 3]| -> gpu::Result<()> {
        let mut m = Material::color(c[0], c[1], c[2]);
        m.roughness = 0.9;
        let material = r.add_material(&m)?;
        s.add(Instance { mesh: cube, material, transform: Transform { scale: size.map(|v| v * 0.5), ..Transform::at(at) } })?;
        Ok(())
    };
    thing(&mut s, [0.20, 0.23, 0.09], [0.0, -0.5, 0.0], [400.0, 1.0, 400.0])?;
    thing(&mut s, [0.62, 0.55, 0.42], [-7.0, 2.5, -8.0], [8.0, 5.0, 6.0])?;
    thing(&mut s, [0.42, 0.16, 0.10], [-7.0, 5.4, -8.0], [8.6, 0.8, 6.6])?;
    thing(&mut s, [0.35, 0.18, 0.13], [-5.0, 6.6, -7.0], [0.6, 2.0, 0.6])?;
    thing(&mut s, [0.50, 0.48, 0.45], [7.0, 1.0, -6.0], [6.0, 2.0, 0.3])?;
    thing(&mut s, [0.30, 0.22, 0.14], [2.6, 2.0, 1.6], [0.14, 4.0, 0.14])?;
    thing(&mut s, [0.40, 0.28, 0.16], [-2.4, 0.5, 0.6], [1.0, 1.0, 1.0])?;
    let sun = [0.5, 0.55, 0.67];
    s.set_sun(&Sun { direction: sun, color: [3.3, 3.1, 2.8], ambient: [0.2; 3] });
    s.set_shadows(Some(&Shadows { distance: 60.0, cascades: 3, split: 0.63, ..Shadows::DEFAULT }))?;
    let mut sky = SkyLight::new([0.30, 0.37, 0.50], [0.20, 0.17, 0.12]);
    sky.glow = [0.07, 0.05, 0.035];
    s.set_sky_light(Some(&sky))?;
    s.set_soft_shadows(q.soft_shadows.as_ref())?;
    s.set_ao(q.ao.map(|mut a| { a.half = true; a }).as_ref())?;
    s.set_bloom(q.bloom.as_ref())?;
    s.set_tonemap(Tonemap::Neutral);
    s.set_antialias(q.antialias);
    s.set_camera(&Camera::look_at([0.0, 2.4, 13.0], [0.0, 3.0, 0.0], [0.0, 1.0, 0.0], 0.96, aspect, 0.1, f64::INFINITY));
    Ok(s)
}

fn sheet_of(dir: &str, name: &str, shots: &[Vec<u8>], w: usize, h: usize) -> bool {
    let (cols, rows) = (4, shots.len().div_ceil(4));
    let (cw, ch) = (w / 2, h / 2);
    let mut img = vec![255u8; cols * cw * rows * ch * 4];
    for (i, s) in shots.iter().enumerate() {
        let (ox, oy) = (i % cols * cw, i / cols * ch);
        for y in 0..ch {
            for x in 0..cw {
                let o = ((oy + y) * cols * cw + ox + x) * 4;
                for c in 0..3 {
                    let a = |dx: usize, dy: usize| s[((2 * y + dy) * w + 2 * x + dx) * 4 + c] as u32;
                    img[o + 2 - c] = ((a(0, 0) + a(1, 0) + a(0, 1) + a(1, 1) + 2) / 4) as u8;
                }
            }
        }
    }
    plat::write_file(&format!("{dir}/{name}.png"), &img_png::encode(&img, cols * cw, rows * ch, cols * cw * 4, false))
}

pub fn smoke_shots(dir: &str) -> i32 {
    let mut t = T { fails: 0, validate: false, inst: None };
    let Some(g) = crate::tests::setup(&mut t) else { return 0 };
    let Some(dev) = t.res(g.adapter.create_device(&DeviceDesc::DEFAULT), "device") else { return 1 };
    let pair = |a: &str| plat::arg_value(a).and_then(|r| { let mut p = r.split(['x', ',']).filter_map(|x| x.parse::<f64>().ok()); Some((p.next()?, p.next()?)) });
    let (w, h) = pair("--res").map_or((1280, 720), |r| (r.0 as u32, r.1 as u32));
    let wind = pair("--wind").map_or([1.6f32, 0.4], |w| [w.0 as f32, w.1 as f32]);
    let only = plat::arg_value("--nur");
    let q = Quality::of(&dev);
    let detail = q.smoke.filter(|_| !plat::args().iter().any(|a| a == "--plain"));
    let dt = 1.0 / 60.0;
    // name, effect, where, which way, size, the first and the last moment (s), how long it ran before
    let up = [0.0, 1.0, 0.0];
    let list: [(&str, Effect, [f64; 3], [f64; 3], f64, [f64; 2], f64); 19] = [
        ("chimney", Effect::Chimney, CHIMNEY, up, 1.0, [0.0, 8.0], 10.0), ("fire", Effect::Fire, [0.0, 0.1, 0.0], up, 1.2, [0.0, 2.0], 7.0),
        ("smoke", Effect::Smoke, [0.0, 0.2, 0.0], up, 1.0, [0.0, 6.0], 6.0), ("steam", Effect::Steam, [0.0, 1.0, 5.0], up, 1.0, [0.0, 1.5], 2.0),
        ("dust", Effect::Dust, [0.0, 0.3, 3.0], [-1.0, 0.6, 0.0], 1.0, [0.0, 2.0], 3.0), ("exhaust", Effect::Exhaust, [0.0, 1.4, 5.0], [-1.0, 0.5, 0.0], 1.0, [0.0, 1.5], 2.0),
        ("spray", Effect::Spray, [0.0, 1.5, 6.5], up, 1.0, [0.0, 1.0], 1.5), ("screen", Effect::Screen, [0.0, 2.0, -4.0], up, 1.0, [0.0, 9.0], 0.0),
        ("trail", Effect::Trail, [0.0, 3.0, 0.0], up, 1.0, [0.05, 3.0], 0.0), ("jet", Effect::Jet, [0.0, 1.5, 6.0], [-1.0, 0.0, 0.0], 1.0, [0.0, 0.4], 0.4),
        ("wash", Effect::Wash, [0.0, 0.2, 0.0], [-1.0, 0.1, 0.0], 1.0, [0.0, 2.0], 3.0), ("flare", Effect::Flare, [0.0, 1.0, 0.0], up, 1.0, [0.0, 1.0], 2.0),
        ("explosion", Effect::Explosion, [0.0, 0.1, 0.0], up, 1.0, [0.017, 5.0], 0.0), ("muzzle", Effect::Muzzle, [-3.0, 1.8, 4.0], [1.0, 0.0, 0.0], 1.2, [0.017, 1.6], 0.0),
        ("shot", Effect::Shot, [-1.0, 1.5, 9.5], [1.0, 0.0, 0.0], 1.0, [0.017, 0.5], 0.0), ("earth", Effect::Earth, [0.0, 0.0, 4.0], [0.2, 1.0, 0.1], 1.0, [0.017, 3.0], 0.0),
        ("steel", Effect::Steel, [0.0, 1.5, 5.0], [0.4, 0.5, 0.8], 1.0, [0.017, 1.5], 0.0), ("blow", Effect::Blow, [0.0, 0.1, 3.0], up, 1.5, [0.017, 1.8], 0.0), ("chip", Effect::Chip, [0.0, 1.5, 9.5], [0.0, 0.4, 1.0], 1.0, [0.017, 0.8], 0.0)];
    for (name, x, at, dir_of, size, [from, to], before) in list {
        if only.as_ref().is_some_and(|n| !n.split(',').any(|n| n == name)) {
            continue;
        }
        let Some(mut r) = t.res(Renderer::new(&dev, &RendererDesc::new(Format::Rgba8Unorm)), "Renderer::new") else { return 1 };
        let Some(mut s) = t.res(yard(&mut r, &q, w as f64 / h as f64), "the yard") else { return 1 };
        s.set_wind(wind);
        // (--eye X,Y,Z: from there, level, along -z: from within a cloud)
        let eye = plat::arg_value("--eye").map(|e| e.split(',').filter_map(|x| x.parse::<f64>().ok()).collect::<Vec<_>>()).filter(|e| e.len() == 3).map_or([0.0, 2.4, 13.0], |e| [e[0], e[1], e[2]]);
        if eye != [0.0, 2.4, 13.0] {
            s.set_camera(&Camera::look_at(eye, [eye[0], eye[1], eye[2] - 10.0], [0.0, 1.0, 0.0], 0.96, w as f64 / h as f64, 0.1, f64::INFINITY));
        }
        let _ = r.set_size(w, h);
        let _ = s.set_particles(4096);
        let Some(mut fx) = t.res(Effects::new(&mut s, detail.as_ref(), &[x]), "Effects::new") else { return 1 };
        let Some(mut off) = t.res(crate::common::Off::new(&dev, w, h, Format::Rgba8Unorm), "target") else { return 1 };
        let mut src = Source::new(x);
        let mut shots = Vec::new();
        let mut k = 0u32;
        let mut place = at;
        // (early moments closer together where something happens once)
        let once = before == 0.0 && from > 0.0;
        for i in 0..12 {
            let u = i as f64 / 11.0;
            let m = before + from + (to - from) * if once { u * u } else { u };
            let mut img = None;
            let want = (m / dt + 0.5) as u32;
            while k <= want || img.is_none() {
                s.set_time(1.0 + k as f64 * dt);
                let mut d = Dose::towards(place, dir_of).sized(size).over_ground(0.0);
                if x == Effect::Trail {
                    let last = place;
                    place = [-30.0 + 45.0 * k as f64 * dt, 2.0 + 4.0 * k as f64 * dt, -6.0 + 6.0 * k as f64 * dt];
                    d = Dose::new(place);
                    d.from = (k > 0).then_some(last);
                    if k == 0 || place[0] > 60.0 {
                        d.strength = 0.0;
                    }
                }
                if once && x != Effect::Trail {
                    if k == 0 {
                        t.res(fx.once(&mut s, x, &d), "once");
                    }
                } else {
                    t.res(fx.run(&mut s, &mut src, &d, dt), "run");
                }
                let lights: Vec<Light> = t.res(fx.frame(&mut s, dt, eye, 8), "frame").unwrap_or_default();
                t.res(s.set_lights(&lights), "lights");
                let last = k >= want;
                if last {
                    img = crate::tests::shot_clear(&mut t, &dev, &mut off, &mut r, &mut s, name, [0.45, 0.62, 0.86, 1.0]);
                    if img.is_none() {
                        return 1;
                    }
                } else if t.res(off.submit_clear(&mut r, &mut s, [0.45, 0.62, 0.86, 1.0]), name).is_none() {
                    return 1;
                }
                k += 1;
            }
            if let (true, Some(i)) = (plat::args().iter().any(|a| a == "--single"), &img) {
                let bgra: Vec<u8> = i.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
                let file = format!("{dir}/{name}_{:02}.png", shots.len());
                t.ok(plat::write_file(&file, &img_png::encode(&bgra, w as usize, h as usize, w as usize * 4, false)), &file);
            }
            shots.extend(img);
        }
        t.ok(sheet_of(dir, name, &shots, w as usize, h as usize), &format!("{dir}/{name}.png"));
    }
    (t.fails > 0) as i32
}
