// celltest -- (GAME2 wave 3a) the tests "cells" and "compressed": a streamed world against one big scene, the drawing
// origin's rebase, the terrain on the same origin; BC7 textures on the GPU against BC7 decoded on the CPU, the KTX2 container
//
//   cells       a world of 5 x 5 cells of 16 m (boxes of several sizes and materials, two textures through the pack) written
//               as lib/game's cell files into mem://, streamed around a camera that flies across it (lib/game's Streamer,
//               game_render3d's CellScene, Loading::Frames) with the origin moving in steps of 16 m (Origin, follow): each
//               frame against the same boxes added to one scene directly (positions on a grid of 1/64 m, exact in both
//               frames): the same pixels; a frame with the origin set somewhere else: the same pixels; the terrain of wave 1c
//               drawn at two origins: the same pixels; cells going away take their instances, meshes and textures along
//   compressed  KTX2: BC7 and RGBA8, sRGB and linear, written and read back; every truncation, flipped bits, forged lengths:
//               refused or read without a panic.  On a device with BC textures: textures as BC7 blocks on a renderer with
//               compressed textures and the same blocks decoded on the CPU (a renderer without): the same pixels, 12 of one
//               class (the arrays grow: blocks copied); RGBA8 levels against add_texture: the same pixels; add_texture into
//               BC7 arrays (encoded on the CPU) close to it; texture_bytes a quarter; what add_texture_levels refuses

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game::assets::Loading;
use game::cellfile::{CellData, CellInstance, CellMesh, Pack, PackCell, PackMaterial, PackTexture, TexSlot, cell_path, texture_path};
use game::cells::{CellEvent, Grid, Origin, StreamParams, Streamer};
use game_render3d::cells::{CellScene, follow};
use gpu::*;
use render3d::ktx2::{Ktx2, Ktx2Error};
use render3d::{Camera, Instance, Material, MaterialDesc, MeshData, Renderer, Scene, Sun, TexelFormat, TextureData, TextureLevels, TextureRef, Transform};

use crate::common::{Off, Rng, diff, linear_desc};
use crate::tests::{T, on_levels, out, shot};

const DIR: &str = "mem://render3dtest/cells/";
const CELL: f64 = 16.0;

/// a box of size (w, h, d) with its lower corner at `at`, on a grid of 1/1024 m (exact in f32 relative to any whole
/// metre within 8 km), with uv in metres: positions, normals, uv, indices
fn boxmesh(at: [f64; 3], size: [f64; 3]) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let q = |v: f64| (v * 1024.0) as i64 as f64 / 1024.0;
    let lo = [q(at[0]), q(at[1]), q(at[2])];
    let hi = [q(at[0] + size[0]), q(at[1] + size[1]), q(at[2] + size[2])];
    let (mut p, mut n, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // the six faces: normal axis, sign
    for (axis, sign) in [(0usize, 1.0f64), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0), (2, -1.0)] {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let base = p.len() as u32;
        let c = if sign > 0.0 { hi[axis] } else { lo[axis] };
        for (a, b) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let mut x = [0.0f64; 3];
            x[axis] = c;
            x[u] = if a == 0 { lo[u] } else { hi[u] };
            x[v] = if b == 0 { lo[v] } else { hi[v] };
            p.push([x[0] as f32, x[1] as f32, x[2] as f32]);
            let mut nn = [0.0f32; 3];
            nn[axis] = sign as f32;
            n.push(nn);
            uv.push([x[u] as f32, x[v] as f32]);
        }
        // counter-clockwise from outside
        if sign > 0.0 {
            ix.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        } else {
            ix.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
    (p, n, uv, ix)
}

/// a texture of 128 texels: a checker with noise (sRGB) or a bumpy normal map (linear)
fn texels(kind: usize) -> Vec<u8> {
    let mut rng = Rng(40 + kind as u32);
    let mut px = vec![0u8; 128 * 128 * 4];
    for y in 0..128 {
        for x in 0..128 {
            let o = (y * 128 + x) * 4;
            let r = rng.next() as u8;
            if kind == 0 {
                let c = if (x / 16 + y / 16) % 2 == 0 { 200 } else { 70 };
                px[o..o + 4].copy_from_slice(&[(c as u8).saturating_add(r % 30), (c as u8 / 2).saturating_add(r % 20), 60 + r % 40, 255]);
            } else {
                px[o..o + 4].copy_from_slice(&[128 + (r % 40), 128 - (r % 40), 230, 255]);
            }
        }
    }
    px
}

/// the boxes of the world: (lower corner, size, material 0 ..= 2) on 80 x 80 m around the origin; each box's faces a
/// little off the others' (k / 256 m: no two boxes share a plane, whose pixels the order of drawing would decide)
fn boxes() -> Vec<([f64; 3], [f64; 3], u32)> {
    let mut rng = Rng(41);
    let mut v = vec![([-40.0, -0.5, -40.0], [80.0, 0.5, 80.0], 0)];
    for k in 0..120 {
        let off = k as f64 / 256.0 + 1.0 / 1024.0;
        let x = (rng.below(76 * 4) as f64) / 4.0 - 38.0 + off;
        let z = (rng.below(76 * 4) as f64) / 4.0 - 38.0 + off;
        let s = [0.5 + (rng.below(12) as f64) / 4.0 + off, 0.5 + (rng.below(24) as f64) / 4.0 + off, 0.5 + (rng.below(12) as f64) / 4.0 + off];
        v.push(([x, 0.0, z], s, 1 + (k % 2) as u32));
    }
    v
}

/// the world's cells and pack in mem:// (RGBA8 textures through KTX2) -> the pack
fn write_world() -> Pack {
    let grid = Grid::new(CELL).unwrap();
    let mut cells: Vec<CellData> = Vec::new();
    for (k, (at, size, mat)) in boxes().iter().enumerate() {
        // the ground plate in 25 pieces of a cell each, every other box whole in the cell of its centre
        let pieces: Vec<([f64; 3], [f64; 3])> = if k == 0 {
            (0..25).map(|i| ([-40.0 + (i % 5) as f64 * CELL, -0.5, -40.0 + (i / 5) as f64 * CELL], [CELL, 0.5, CELL])).collect()
        } else {
            vec![(*at, *size)]
        };
        for (a, s) in pieces {
            let centre = game::Vec3::new(a[0] + s[0] / 2.0, a[1] + s[1] / 2.0, a[2] + s[2] / 2.0);
            let id = grid.cell_of(centre);
            let o = grid.origin(id);
            let (p, n, uv, ix) = boxmesh(a, s);
            let local: Vec<[f32; 3]> = p.iter().map(|q| [(q[0] as f64 - o.x) as f32, q[1], (q[2] as f64 - o.z) as f32]).collect();
            let cell = match cells.iter_mut().find(|c| c.id == id) {
                Some(c) => c,
                None => {
                    cells.push(CellData::new(id, CELL));
                    cells.last_mut().unwrap()
                }
            };
            let mesh = cell.meshes.len() as u32;
            cell.meshes.push(CellMesh { positions: local, normals: n, uvs: uv, indices: ix });
            cell.instances.push(CellInstance { mesh, material: *mat, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
        }
    }
    cells.sort_by_key(|c| c.id);
    let mut pack = Pack::new(CELL);
    pack.textures.push(PackTexture { name: String::from("karo"), srgb: true });
    pack.textures.push(PackTexture { name: String::from("beulen"), srgb: false });
    for (k, srgb) in [(0usize, true), (1, false)] {
        let levels = render3d::mip_chain(&TextureData { width: 128, height: 128, rgba: &texels(k), srgb, nearest: false });
        let b = Ktx2 { format: TexelFormat::Rgba8, srgb, size: 128, levels }.write().unwrap();
        plat::write_file(&format!("{DIR}{}", texture_path(&pack.textures[k].name)), &b);
    }
    pack.materials.push(PackMaterial::color("boden", [0.4, 0.45, 0.35, 1.0]));
    let mut m = PackMaterial::color("karo", [1.0; 4]);
    m.base_color_texture = TexSlot::linear(0);
    m.normal_texture = TexSlot::linear(1);
    pack.materials.push(m);
    let mut m = PackMaterial::color("blau", [0.2, 0.3, 0.8, 1.0]);
    m.roughness = 0.4;
    pack.materials.push(m);
    for c in &cells {
        let b = c.encode();
        plat::write_file(&format!("{DIR}{}", cell_path(c.id)), &b);
        pack.cells.push(PackCell { id: c.id, bytes: b.len() as u64, counts: c.counts(), bounds: c.bounds() });
    }
    plat::write_file(&format!("{DIR}world.pack"), &pack.encode());
    pack
}

/// the same boxes in one scene, added directly (add_texture, add_material_desc, world positions)
fn big_scene(t: &mut T, r: &mut Renderer) -> Option<Scene> {
    let mut s = t.res(Scene::new(r), "big scene")?;
    let t0 = t.res(r.add_texture(&TextureData { width: 128, height: 128, rgba: &texels(0), srgb: true, nearest: false }), "texture")?;
    let t1 = t.res(r.add_texture(&TextureData { width: 128, height: 128, rgba: &texels(1), srgb: false, nearest: false }), "texture")?;
    let lin = render3d::Sampling::LINEAR;
    let mut karo = Material::color(1.0, 1.0, 1.0);
    karo.base_color_texture = Some(TextureRef { texture: t0, sampling: lin });
    karo.normal_texture = Some(TextureRef { texture: t1, sampling: lin });
    let mut blau = Material::color(0.2, 0.3, 0.8);
    blau.roughness = 0.4;
    let mats = [
        t.res(r.add_material_desc(&MaterialDesc::new(Material::color(0.4, 0.45, 0.35))), "material")?,
        t.res(r.add_material_desc(&MaterialDesc::new(karo)), "material")?,
        t.res(r.add_material_desc(&MaterialDesc::new(blau)), "material")?,
    ];
    for (k, (at, size, mat)) in boxes().iter().enumerate() {
        let pieces: Vec<([f64; 3], [f64; 3])> = if k == 0 {
            (0..25).map(|i| ([-40.0 + (i % 5) as f64 * CELL, -0.5, -40.0 + (i / 5) as f64 * CELL], [CELL, 0.5, CELL])).collect()
        } else {
            vec![(*at, *size)]
        };
        for (a, sz) in pieces {
            let (p, n, uv, ix) = boxmesh(a, sz);
            let mesh = t.res(r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &uv, indices: &ix }), "mesh")?;
            t.res(s.add(Instance { mesh, material: mats[*mat as usize], transform: Transform::at([0.0; 3]) }), "instance")?;
        }
    }
    Some(s)
}

fn sun() -> Sun {
    Sun { direction: [0.4, 0.8, 0.45], color: [2.5, 2.4, 2.2], ambient: [0.25, 0.27, 0.3] }
}

/// the test "cells"
pub fn cells(t: &mut T) {
    let pack = write_world();
    on_levels(t, &mut |t, dev, level| {
        let _ = streamed(t, dev, level, &pack);
        let _ = terrain_origin(t, dev, level);
    });
}

fn streamed(t: &mut T, dev: &Device, level: &str, pack: &Pack) -> Option<()> {
    let (w, h) = (320u32, 180u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let mut rb = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
    let mut big = big_scene(t, &mut rb)?;
    let mut rs = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
    let mut s = t.res(Scene::new(&rs), "scene")?;
    big.set_sun(&sun());
    s.set_sun(&sun());
    // what is visible lies within 20 m (the far plane), what is loaded within 20 + a cell
    let p = StreamParams { load_radius: 40.0, unload_radius: 56.0, requests_per_update: 6, shows_per_update: 6, show_triangles: u64::MAX };
    let mut st = Streamer::new(pack, DIR, p, Loading::Frames { budget_us: u64::MAX });
    let mut cs = CellScene::new(pack, DIR, Loading::Frames { budget_us: u64::MAX }, &rs);
    let mut origin = Origin::new(16.0);
    let (mut worst, mut worst_at, mut frames, mut hidden) = (0u32, 0usize, 0usize, 0usize);
    let aspect = w as f64 / h as f64;
    for k in 0..48 {
        // along a curve across the world, 1.7 m up, looking ahead and down
        let u = k as f64 / 47.0;
        let eye = [-30.0 + 60.0 * u, 1.7 + 4.0 * u, -25.0 + 50.0 * u * u];
        let at = [eye[0] + 6.0, 0.5, eye[2] + 8.0 - 10.0 * u];
        let cam = Camera::look_at(eye, at, [0.0, 1.0, 0.0], 1.0, aspect, 0.1, 20.0);
        // stream until the cells around the eye are in the scene (Frames: in one or two updates)
        for _ in 0..4 {
            for e in st.update(&[game::Vec3::from(eye)]) {
                if matches!(e, CellEvent::Hide(_)) {
                    hidden += 1;
                }
                t.res(cs.apply(&e, &st, &mut rs, &mut s), "CellScene::apply")?;
            }
            t.res(cs.update(&st, &mut rs, &mut s), "CellScene::update")?;
        }
        origin.update(game::Vec3::from(eye));
        follow(&origin, &mut s);
        big.set_origin(origin.at().to_array());
        s.set_camera(&cam);
        big.set_camera(&cam);
        let a = shot(t, dev, &mut off, &mut rs, &mut s, "streamed")?;
        let b = shot(t, dev, &mut off, &mut rb, &mut big, "big")?;
        let (n, _) = diff(&a, &b);
        if n > worst {
            worst = n;
            worst_at = k;
        }
        frames += 1;
    }
    t.ok(worst == 0, &format!("{level}: the streamed world against one big scene over {frames} frames: at most {worst} pixels differ (frame {worst_at})"));
    t.ok(hidden >= 4 && origin.rebases() >= 3, &format!("{level}: {hidden} cells hidden, {} rebases on the way", origin.rebases()));
    let shown = st.live().iter().filter(|id| cs.is_shown(**id)).count();
    t.ok(shown == st.live().len() && rs.mesh_count() as usize == st.live().iter().map(|id| st.cell(*id).map_or(0, |c| c.data.meshes.len())).sum::<usize>(),
         &format!("{level}: {} meshes on the renderer for the {shown} live cells' meshes", rs.mesh_count()));
    // a rebase: the origin a step or more away (the camera on the grid, so its position is exact relative to each): the same
    // picture.  (An origin kilometres from the camera loses the precision near it that it is there for: the test coords)
    let cam = Camera::look_at([5.0, 3.0, 7.0], [12.0, 0.5, 14.0], [0.0, 1.0, 0.0], 1.0, aspect, 0.1, 20.0);
    s.set_camera(&cam);
    let keep = s.origin();
    s.set_origin([0.0; 3]);
    let before = shot(t, dev, &mut off, &mut rs, &mut s, "before")?;
    let mut most = (0u32, 0u8);
    for o in [[16.0, 0.0, -16.0], [-32.0, 16.0, 48.0], [512.0, -64.0, -768.0]] {
        s.set_origin(o);
        let after = shot(t, dev, &mut off, &mut rs, &mut s, "after")?;
        let d = diff(&before, &after);
        most = (most.0.max(d.0), most.1.max(d.1));
    }
    s.set_origin(keep);
    // (the fragments' positions relative to the origin are interpolated at its magnitudes: the shading may round a code value
    // differently, nothing more)
    t.ok(most.1 <= 1 && most.0 * 100 <= w * h, &format!("{level}: the origin moved by 1, 3 and 48 steps: {} of {} pixels differ, by at most {} (at most 1 % by 1)", most.0, w * h, most.1));
    // everything hidden: the instances, meshes, materials and textures go
    for id in st.live() {
        t.res(cs.hide(id, &mut rs, &mut s), "hide")?;
    }
    t.res(cs.update(&st, &mut rs, &mut s), "update")?;
    t.ok(rs.mesh_count() == 0 && rs.texture_count() == 0 && rs.material_count() == 0 && s.len() == 0,
         &format!("{level}: after hiding every cell {} meshes, {} textures, {} materials, {} instances", rs.mesh_count(), rs.texture_count(), rs.material_count(), s.len()));
    Some(())
}

/// a gently rolling terrain
struct Rolling;

impl render3d::TerrainSource for Rolling {
    fn samples(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, heights: &mut [f32], weights: &mut [[u8; 4]]) {
        let s = (1i64 << level) as f64;
        for j in 0..h as usize {
            for i in 0..w as usize {
                let (x, z) = ((x0 + i as i64) as f64 * s, (z0 + j as i64) as f64 * s);
                let hgt = 2.0 * physics::math::sin(x * 0.05) * physics::math::cos(z * 0.04) + 0.01 * (x - z);
                // (heights on a grid of 1/256 m: exact relative to any origin of whole metres)
                heights[j * w as usize + i] = ((hgt * 256.0) as i64 as f64 / 256.0) as f32;
                weights[j * w as usize + i] = [255, 0, 0, 0];
            }
        }
    }
}

/// the terrain of wave 1c follows the scene's origin: two origins, the same picture
fn terrain_origin(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let (w, h) = (320u32, 180u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
    let mut s = t.res(Scene::new(&r), "scene")?;
    let m = t.res(r.add_material_desc(&MaterialDesc::new(Material::color(0.35, 0.5, 0.25))), "material")?;
    let mut d = render3d::TerrainDesc::new(render3d::TerrainLayer::new(m, 4.0));
    d.origin = [-2048.0, 0.0, -2048.0];
    t.res(s.set_terrain(Some(&d)), "set_terrain")?;
    s.set_sun(&sun());
    let mut shots = Vec::new();
    for o in [[0.0, 0.0, 0.0], [512.0, -16.0, -1024.0], [-4096.0, 0.0, 4096.0]] {
        s.set_origin(o);
        s.set_camera(&Camera::look_at([10.0, 6.0, 20.0], [40.0, 0.0, -30.0], [0.0, 1.0, 0.0], 1.0, w as f64 / h as f64, 0.1, f64::INFINITY));
        t.res(s.update_terrain(&Rolling), "update_terrain")?;
        shots.push(shot(t, dev, &mut off, &mut r, &mut s, "terrain")?);
    }
    let (n1, m1) = diff(&shots[0], &shots[1]);
    let (n2, m2) = diff(&shots[0], &shots[2]);
    let sky = shots[0].chunks_exact(4).filter(|p| p[..3] == crate::common::CLEAR8).count();
    // (a GPU draws it exactly; llvmpipe rounds a few pixels by a code value: at most 0.1 % by 1 there)
    let exact = render3d::Quality::of(dev).class != render3d::GpuClass::Software;
    let ok = if exact { n1 == 0 && n2 == 0 } else { m1.max(m2) <= 1 && n1.max(n2) * 1000 <= w * h };
    t.ok(ok && sky < (w * h) as usize / 2, &format!("{level}: the terrain at three origins: {n1} and {n2} pixels differ (largest {m1}, {m2}); {sky} pixels of sky"));
    Some(())
}

// ---------------------------------------------------------------- compressed

/// the test "compressed"
pub fn compressed(t: &mut T) {
    ktx2_files(t);
    on_levels(t, &mut |t, dev, level| {
        let _ = bc7_pictures(t, dev, level);
    });
}

fn ktx2_files(t: &mut T) {
    let mut rng = Rng(42);
    let mut ok = true;
    for (format, srgb, size) in [(TexelFormat::Bc7, true, 128u32), (TexelFormat::Bc7, false, 256), (TexelFormat::Rgba8, true, 128), (TexelFormat::Rgba8, false, 128)] {
        let levels: Vec<Vec<u8>> = (0..TextureLevels::level_count(size)).map(|k| (0..TextureLevels::level_bytes(size, k, format)).map(|_| rng.next() as u8).collect()).collect();
        let k = Ktx2 { format, srgb, size, levels };
        // ((L2) and the same packed with Zstandard: each level a stream of its own, without padding)
        for (zstd, b) in [(false, k.write().unwrap()), (true, k.write_zstd(3).unwrap())] {
            let format = if zstd { alloc::format!("{format:?} Zstandard") } else { alloc::format!("{format:?}") };
            ok &= Ktx2::read(&b).as_ref() == Ok(&k);
            // the levels from the smallest, aligned; the identifier; the vkFormat
            ok &= b[..12] == render3d::ktx2::IDENTIFIER;
            let mut cut_taken = 0;
            for n in 0..b.len() {
                if Ktx2::read(&b[..n]).is_ok() {
                    cut_taken += 1;
                }
            }
            t.ok(cut_taken == 0, &format!("KTX2 {format} sRGB {srgb}: {cut_taken} truncations read"));
            // flipped bits: no panic; in the header and the index they are refused (in the texels they make another texture: the
            // container has no checksum)
            let index_end = 80 + 24 * k.levels.len();
            let mut head_taken = 0;
            for _ in 0..3000 {
                let mut f = b.clone();
                let at = rng.below(f.len() as u32) as usize;
                f[at] ^= 1 << rng.below(8);
                let r = Ktx2::read(&f);
                if at < index_end && at >= 12 && r.is_ok() && r.as_ref() != Ok(&k) {
                    // (bytes of the header that are not checked: none but... the kvd's)
                    head_taken += 1;
                }
            }
            t.ok(head_taken == 0, &format!("KTX2 {format}: {head_taken} flipped header bits read as another texture"));
        }
    }
    t.ok(ok, "KTX2: four textures written and read back, plain and packed");
    // ((L2) what repeats packs: much smaller, the same texture back)
    let flach = Ktx2 { format: TexelFormat::Bc7, srgb: false, size: 256, levels: (0..9).map(|i| vec![3u8; TextureLevels::level_bytes(256, i, TexelFormat::Bc7)]).collect() };
    let (roh, z) = (flach.write().unwrap(), flach.write_zstd(19).unwrap());
    t.ok(z.len() * 20 < roh.len() && Ktx2::read(&z).as_ref() == Ok(&flach), &format!("KTX2 Zstandard: {} bytes for {}, read back", z.len(), roh.len()));
    // forged: a level's offset beyond the file, a length off by one, a 3D texture, another format, a cube
    let k = Ktx2 { format: TexelFormat::Bc7, srgb: true, size: 128, levels: (0..8).map(|i| vec![7u8; TextureLevels::level_bytes(128, i, TexelFormat::Bc7)]).collect() };
    let b = k.write().unwrap();
    let put32 = |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    let put64 = |b: &mut Vec<u8>, at: usize, v: u64| b[at..at + 8].copy_from_slice(&v.to_le_bytes());
    let cases: Vec<(&str, Vec<u8>, Ktx2Error)> = vec![
        ("an offset beyond the file", { let mut f = b.clone(); put64(&mut f, 80, 1 << 40); f }, Ktx2Error::Layout),
        ("a level moved by 16 bytes", { let mut f = b.clone(); let at = u64::from_le_bytes([f[80], f[81], f[82], f[83], f[84], f[85], f[86], f[87]]); put64(&mut f, 80, at + 16); f }, Ktx2Error::Layout),
        ("a length off by one", { let mut f = b.clone(); put64(&mut f, 88, 16385); f }, Ktx2Error::Layout),
        ("3D", { let mut f = b.clone(); put32(&mut f, 28, 4); f }, Ktx2Error::Shape),
        ("a cube", { let mut f = b.clone(); put32(&mut f, 36, 6); f }, Ktx2Error::Shape),
        ("BC1", { let mut f = b.clone(); put32(&mut f, 12, 131); f }, Ktx2Error::Format(131)),
        ("100 texels", { let mut f = b.clone(); put32(&mut f, 20, 100); put32(&mut f, 24, 100); f }, Ktx2Error::Shape),
        ("plain levels said to be Zstandard", { let mut f = b.clone(); put32(&mut f, 44, 2); f }, Ktx2Error::Layout),
        ("BasisLZ", { let mut f = b.clone(); put32(&mut f, 44, 1); f }, Ktx2Error::Shape),
        ("the descriptor says linear", { let mut f = b.clone(); let d = u32::from_le_bytes([f[48], f[49], f[50], f[51]]) as usize; f[d + 14] = 1; f }, Ktx2Error::Layout),
        ("one level missing", { let mut f = b.clone(); put32(&mut f, 40, 7); f }, Ktx2Error::Shape),
    ];
    for (what, f, want) in cases {
        let r = Ktx2::read(&f);
        t.ok(r.as_ref().err() == Some(&want), &format!("KTX2 {what}: {r:?}", r = r.as_ref().map(|_| "read")));
    }
    t.ok(Ktx2 { size: 100, ..k.clone() }.write().is_none(), "KTX2: no file of 100 texels");
}

/// the textured plates of the BC7 pictures: 12 textures of 128 texels (class 0: the array grows twice), each on a plate
fn bc7_pictures(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    if !dev.features().texture_bc {
        out(&format!("  SKIP {level}: the device has no BC textures (the CPU's decoding alone)"));
    }
    let (w, h) = (384u32, 256u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let mut d = linear_desc(Format::Rgba8Unorm);
    d.compressed_textures = true;
    let mut rc = t.res(Renderer::new(dev, &d), "compressed renderer")?;
    let mut rp = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "plain renderer")?;
    let mut ra = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "add_texture renderer")?;
    t.ok(rc.compressed_textures() == dev.features().texture_bc && !rp.compressed_textures(), &format!("{level}: compressed_textures as the device allows"));
    // twelve textures: their texels, their levels, BC7 blocks
    let mut srcs = Vec::new();
    for k in 0..12usize {
        let mut rng = Rng(50 + k as u32);
        let mut px = vec![0u8; 128 * 128 * 4];
        for y in 0..128 {
            for x in 0..128 {
                let o = (y * 128 + x) * 4;
                let r = rng.next() as u8;
                let band = ((x + 2 * y + 7 * k) / (6 + k)) % 3;
                px[o..o + 4].copy_from_slice(&[[230u8, 40, 90][band].wrapping_add(r % 16), [60u8, 200, 120][(band + k) % 3], (k * 20) as u8, 255]);
            }
        }
        srcs.push(px);
    }
    let levels: Vec<Vec<Vec<u8>>> = srcs.iter().map(|px| render3d::mip_chain(&TextureData { width: 128, height: 128, rgba: px, srgb: true, nearest: false })).collect();
    let blocks: Vec<Vec<Vec<u8>>> = levels.iter().map(|ls| ls.iter().enumerate().map(|(i, l)| render3d::rgba_to_bc7(l, (128 >> i).max(1), img_dds_normal()).unwrap()).collect()).collect();
    let mut scenes = Vec::new();
    for which in 0..4 {
        // 0: BC7 on the compressed renderer, 1: BC7 decoded on the CPU, 2: RGBA8 levels, 3: add_texture
        let r: &mut Renderer = match which {
            0 => &mut rc,
            1 | 2 => &mut rp,
            _ => &mut ra,
        };
        let mut s = t.res(Scene::new(r), "scene")?;
        s.set_sun(&Sun { direction: [0.0, 0.0, 1.0], color: [0.0; 3], ambient: [1.0; 3] });
        for k in 0..12 {
            let id = match which {
                0 | 1 => {
                    let refs: Vec<&[u8]> = blocks[k].iter().map(|b| b.as_slice()).collect();
                    t.res(r.add_texture_levels(&TextureLevels { size: 128, format: TexelFormat::Bc7, srgb: true, levels: &refs }), "add_texture_levels BC7")?
                }
                2 => {
                    let refs: Vec<&[u8]> = levels[k].iter().map(|b| b.as_slice()).collect();
                    t.res(r.add_texture_levels(&TextureLevels { size: 128, format: TexelFormat::Rgba8, srgb: true, levels: &refs }), "add_texture_levels RGBA8")?
                }
                _ => t.res(r.add_texture(&TextureData { width: 128, height: 128, rgba: &srcs[k], srgb: true, nearest: false }), "add_texture")?,
            };
            let mut m = Material::color(1.0, 1.0, 1.0);
            m.base_color_texture = Some(TextureRef { texture: id, sampling: render3d::Sampling::LINEAR });
            let mat = t.res(r.add_material(&m), "material")?;
            // a plate facing the camera, 4 x 3 of them, uv over one repeat (a plate under 64 pixels: a coarser level too)
            let (cx, cy) = ((k % 4) as f32 * 1.1 - 1.65, (k / 4) as f32 * 1.1 - 1.1);
            let sz = if k % 3 == 0 { 0.5f32 } else { 1.0 };
            let pos = [[cx - sz / 2.0, cy - sz / 2.0, 0.0], [cx + sz / 2.0, cy - sz / 2.0, 0.0], [cx + sz / 2.0, cy + sz / 2.0, 0.0], [cx - sz / 2.0, cy + sz / 2.0, 0.0]];
            let mesh = t.res(r.add_mesh(&MeshData { positions: &pos, normals: &[[0.0, 0.0, 1.0]; 4], uvs: &[[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], indices: &[0, 1, 2, 0, 2, 3] }), "mesh")?;
            t.res(s.add(Instance { mesh, material: mat, transform: Transform::at([0.0; 3]) }), "instance")?;
        }
        s.set_camera(&Camera::look_at([0.0, 0.0, 3.4], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.9, w as f64 / h as f64, 0.1, 100.0));
        scenes.push(s);
    }
    let mut shots = Vec::new();
    for (which, s) in scenes.iter_mut().enumerate() {
        let r: &mut Renderer = match which {
            0 => &mut rc,
            1 | 2 => &mut rp,
            _ => &mut ra,
        };
        shots.push(shot(t, dev, &mut off, r, s, "plates")?);
    }
    let (n01, m01) = diff(&shots[0], &shots[1]);
    let (n23, m23) = diff(&shots[2], &shots[3]);
    let (n12, m12) = diff(&shots[1], &shots[2]);
    if dev.features().texture_bc {
        // (BC7 decodes exactly: a GPU's hardware gives img_dds's texels; llvmpipe's sRGB of BC7 rounds a code value differently)
        let exact = render3d::Quality::of(dev).class != render3d::GpuClass::Software;
        t.ok(if exact { n01 == 0 } else { m01 <= 1 }, &format!("{level}: BC7 on the GPU and decoded on the CPU: {n01} pixels differ (largest {m01})"));
        // (an array's bytes are rounded down after times 4 / 3: a quarter within 4 bytes)
        t.ok((rc.texture_bytes() * 4).abs_diff(ra.texture_bytes()) <= 4, &format!("{level}: texture_bytes BC7 {} = a quarter of RGBA8 {}", rc.texture_bytes(), ra.texture_bytes()));
    }
    t.ok(n23 == 0, &format!("{level}: RGBA8 levels against add_texture: {n23} pixels differ (largest {m23})"));
    t.ok(n12 > 0 && m12 < 64, &format!("{level}: BC7 against its source: {n12} pixels differ, by at most {m12}"));
    // add_texture into BC7 arrays (encoded on the CPU, the fast mode): close to the RGBA8 picture
    if dev.features().texture_bc {
        let mut s = t.res(Scene::new(&rc), "scene")?;
        s.set_sun(&Sun { direction: [0.0, 0.0, 1.0], color: [0.0; 3], ambient: [1.0; 3] });
        let id = t.res(rc.add_texture(&TextureData { width: 128, height: 128, rgba: &srcs[1], srgb: true, nearest: false }), "add_texture into BC7")?;
        let info = rc.texture_info(id);
        t.ok(info.is_some_and(|i| i.class == 0 && !i.resampled), &format!("{level}: add_texture into BC7 arrays: {info:?}"));
    }
    // refusals
    let bad: [(&str, u32, usize, usize); 3] = [("100 texels", 100, 7, 0), ("a level missing", 128, 7, 0), ("a short level", 128, 8, 1)];
    for (what, size, n, short) in bad {
        let lv: Vec<Vec<u8>> = (0..n as u32).map(|k| vec![0u8; TextureLevels::level_bytes(size.next_power_of_two(), k, TexelFormat::Bc7) - if k == 0 { short } else { 0 }]).collect();
        let refs: Vec<&[u8]> = lv.iter().map(|b| b.as_slice()).collect();
        let r = rp.add_texture_levels(&TextureLevels { size, format: TexelFormat::Bc7, srgb: false, levels: &refs });
        t.ok(matches!(r, Err(GpuError::Invalid(_))), &format!("{level}: add_texture_levels refuses {what}"));
    }
    Some(())
}

/// img_dds's normal level (render3dtest does not name img_dds: its value, 2)
fn img_dds_normal() -> u32 {
    2
}
