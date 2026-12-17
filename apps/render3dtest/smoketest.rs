// smoketest -- (engine wave 1) render3dtest --smoke-sheets DIR: the pictures of the puffs (render3d's smoke_sheet.rs) as PNGs, a file per kind

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;

use crate::tests::{out, T};

fn layers_of(t: &mut T, dev: &Device, tex: &Texture) -> Option<Vec<u8>> {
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
