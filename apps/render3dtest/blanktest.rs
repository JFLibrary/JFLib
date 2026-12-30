// blanktest -- render3dtest --test blank (game 2, the region; docs/RENDER3D.md): a part of a mesh goes (Renderer::blank_indices)
//
//   picture    twelve cubes in one mesh over a plate, with the sun's shadows: some of them blanked is the picture of a mesh without them, byte for
//              byte, with 16-bit and with 32-bit indices, also when the last triangles of an odd count go; a frame that was sent before still
//              shows them all; so does the next one only what is left, without anything said again
//   pools      blanked and removed before a frame came: the next mesh in that place is whole; growing the pool keeps what is blank
//   refusals   no such mesh, outside of it, parts of triangles, odd places of 16-bit indices

use alloc::format;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Camera, Instance, Material, MeshData, MeshId, Renderer, Scene, Shadows, Sun, Transform};

use crate::common::*;
use crate::tests::{T, on_levels, shot};

pub fn blank(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        for wide in [false, true] {
            let _ = picture(t, dev, level, wide);
        }
        let _ = refusals(t, dev, level);
    });
}

const W: u32 = 240;
const H: u32 = 180;

/// the cubes that go
const WEG: [usize; 4] = [2, 3, 7, 11];

/// twelve cubes side by side and behind each other (those `da` names), one triangle more at the end; `wide`: so many vertices nobody uses that the
/// indices take 32 bits
fn reihe(da: &dyn Fn(usize) -> bool, wide: bool, mehr: bool) -> Geo {
    let mut g = Geo { pos: Vec::new(), nrm: Vec::new(), uv: Vec::new(), idx: Vec::new() };
    for k in 0..12 {
        let c = cube();
        let at = g.pos.len() as u32;
        let (x, z) = ((k % 4) as f32 * 2.6 - 3.9, (k / 4) as f32 * 3.1 - 3.1);
        g.pos.extend(c.pos.iter().map(|p| [p[0] * 0.8 + x, p[1] * (0.5 + 0.1 * k as f32), p[2] * 0.8 + z]));
        g.nrm.extend(&c.nrm);
        g.uv.extend(&c.uv);
        if da(k) {
            g.idx.extend(c.idx.iter().map(|i| i + at));
        }
    }
    let at = g.pos.len() as u32;
    g.pos.extend([[-5.0, 2.0, 0.0], [-4.0, 2.0, 0.0], [-4.5, 3.0, 0.0]]);
    g.nrm.extend([[0.0, 0.0, 1.0]; 3]);
    g.uv.extend([[0.0; 2]; 3]);
    if mehr {
        g.idx.extend([at, at + 1, at + 2]);
    }
    if wide {
        let n = (1 << 16) + 9;
        g.pos.resize(n, [0.0; 3]);
        g.nrm.resize(n, [0.0, 1.0, 0.0]);
        g.uv.resize(n, [0.0; 2]);
    }
    g
}

fn scene(t: &mut T, r: &mut Renderer, mesh: MeshId) -> Option<Scene> {
    let mut s = t.res(Scene::new(r), "Scene::new")?;
    s.set_camera(&Camera::look_at([5.0, 7.0, 12.0], [0.0; 3], [0.0, 1.0, 0.0], 0.8, W as f64 / H as f64, 0.1, f64::INFINITY));
    s.set_sun(&Sun::DEFAULT);
    t.res(s.set_shadows(Some(&Shadows { cascades: 2, size: 1024, distance: 60.0, ..Shadows::DEFAULT })), "set_shadows")?;
    let boden = Geo { pos: [[-12.0, -1.0, 12.0], [12.0, -1.0, 12.0], [12.0, -1.0, -12.0], [-12.0, -1.0, -12.0]].to_vec(), nrm: [[0.0, 1.0, 0.0]; 4].to_vec(), uv: [[0.0; 2]; 4].to_vec(), idx: [0, 1, 2, 0, 2, 3].to_vec() };
    let boden = t.res(r.add_mesh(&boden.data()), "add_mesh")?;
    let (a, b) = (t.res(r.add_material(&Material { roughness: 0.6, ..Material::color(0.8, 0.5, 0.3) }), "add_material")?, t.res(r.add_material(&Material { roughness: 0.9, ..Material::color(0.4, 0.6, 0.4) }), "add_material")?);
    t.res(s.add(Instance { mesh, material: a, transform: Transform::at([0.0; 3]) }), "add")?;
    t.res(s.add(Instance { mesh: boden, material: b, transform: Transform::at([0.0; 3]) }), "add")?;
    Some(s)
}

fn picture(t: &mut T, dev: &Device, level: &str, wide: bool) -> Option<()> {
    let bits = if wide { 32 } else { 16 };
    // what it has to be: a mesh without them, and one with all of it
    let mut soll = Vec::new();
    for ganz in [true, false] {
        let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
        let g = reihe(&|k| ganz || !WEG.contains(&k), wide, ganz);
        let m = t.res(r.add_mesh(&g.data()), "add_mesh")?;
        let mut s = scene(t, &mut r, m)?;
        let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
        soll.push(shot(t, dev, &mut off, &mut r, &mut s, "what it has to be")?);
    }
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let g = reihe(&|_| true, wide, true);
    let m = t.res(r.add_mesh(&g.data()), "add_mesh")?;
    let info = r.mesh_info(m)?;
    t.ok(info.wide == wide && info.indices % 2 == 1, &format!("{level}: {} indices of {bits} bits", info.indices));
    let mut s = scene(t, &mut r, m)?;
    let mut off = [t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?, t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?, t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?];
    // (the first frame goes out, nobody waits for it; then the cubes go)
    let mut last = t.res(off[0].submit(&mut r, &mut s), "a frame before")?;
    for k in WEG {
        t.res(r.blank_indices(m, k as u32 * 36, 36), "blank_indices")?;
    }
    t.res(r.blank_indices(m, 12 * 36, 3), "blank_indices of the last triangle")?;
    t.res(r.blank_indices(m, 0, 0), "blank_indices of nothing")?;
    for o in &mut off[1..] {
        last = t.res(o.submit(&mut r, &mut s), "a frame after")?;
    }
    if !t.res(dev.wait(last, 60_000_000_000), "wait")? {
        t.ok(false, &format!("{level}: the GPU did not finish within 60 s"));
        return None;
    }
    let bild = [t.res(off[0].read(), "read")?, t.res(off[1].read(), "read")?, t.res(off[2].read(), "read")?];
    let (alt, neu, noch) = (diff(&bild[0], &soll[0]), diff(&bild[1], &soll[1]), diff(&bild[2], &soll[1]));
    let anders = diff(&soll[0], &soll[1]).0;
    t.ok(alt.0 == 0 && neu.0 == 0 && noch.0 == 0 && anders > 2000, &format!("{level}: {bits} bits: the frame before whole, the next two without four cubes and a triangle ({} {} {} pixels off, {anders} between the two)", alt.0, neu.0, noch.0));
    // ---- gone before a frame came: what gets its place is whole.  (the pool grows on the way: what is blank stays blank)
    let probe = t.res(r.add_mesh(&g.data()), "add_mesh")?;
    let platz = r.mesh_info(probe)?.first_index;
    t.res(r.blank_indices(probe, 0, 36 * 12), "blank_indices")?;
    t.res(r.remove_mesh(probe), "remove_mesh")?;
    t.res(dev.wait_idle(), "wait_idle")?;
    let neu = t.res(r.add_mesh(&g.data()), "add_mesh")?;
    let gleich = r.mesh_info(neu)?.first_index == platz;
    let before = r.pool_use()[if wide { 2 } else { 1 }].1;
    for _ in 0..if wide { 8 } else { 40 } {
        t.res(r.add_mesh(&g.data()), "add_mesh")?;
    }
    let grown = r.pool_use()[if wide { 2 } else { 1 }].1;
    let mut s2 = scene(t, &mut r, neu)?;
    let ganz = shot(t, dev, &mut off[0], &mut r, &mut s2, "the next mesh in its place")?;
    let rest = shot(t, dev, &mut off[1], &mut r, &mut s, "grown")?;
    t.ok(gleich && grown > before && diff(&ganz, &soll[0]).0 == 0 && diff(&rest, &soll[1]).0 == 0,
         &format!("{level}: {bits} bits: the next mesh in a blanked one's place is whole, the pool grown from {before} to {grown} keeps what is blank"));
    Some(())
}

fn refusals(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let schmal = t.res(r.add_mesh(&reihe(&|_| true, false, true).data()), "add_mesh")?;
    let breit = t.res(r.add_mesh(&reihe(&|_| true, true, true).data()), "add_mesh")?;
    let weg = t.res(r.add_mesh(&MeshData { indices: &[0, 1, 2], ..cube().data() }), "add_mesh")?;
    t.res(r.remove_mesh(weg), "remove_mesh")?;
    let n = r.mesh_info(schmal)?.indices;
    let mut bad = |m: MeshId, first: u32, count: u32| matches!(r.blank_indices(m, first, count), Err(GpuError::Invalid(_)));
    t.ok(bad(weg, 0, 3) && bad(schmal, n - 3, 6) && bad(schmal, u32::MAX - 2, 6) && bad(schmal, 1, 3) && bad(schmal, 0, 4), &format!("{level}: a mesh that went, outside of one, parts of triangles: Invalid"));
    t.ok(bad(schmal, 3, 6) && bad(schmal, 0, 3) && !bad(schmal, n - 3, 3) && !bad(breit, 3, 3) && !bad(schmal, 6, 6), &format!("{level}: 16-bit indices in even places and counts but at the end, 32-bit ones anywhere"));
    Some(())
}
