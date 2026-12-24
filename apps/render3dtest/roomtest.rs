// roomtest -- (GAME2, the region's houses) render3dtest --test rooms: what a town's walls and windows are drawn with (docs/RENDER3D.md "Fenster mit Räumen").
// A family of materials (Renderer::add_material_family) in one mesh against the same faces in meshes of their own; a window (MaterialDesc::rooms): its
// frame a surface like any other, its pane a room that a lamp lights; the years on a wall (Detail::weather):
// a texture that says nothing changes nothing, a light one lightens; refusals.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{family_normal, Camera, Detail, Instance, Material, MaterialDesc, MeshData, Renderer, RendererDesc, Rooms, Sampling, Scene, SkyLight, Sun, TextureData, TextureId, TextureRef, Tonemap, Transform, Weather};

use crate::common::*;
use crate::looktest::floats;
use crate::tests::{on_levels, shot, T};

const W: u32 = 240;
const H: u32 = 80;

/// upright faces a metre and a half apart, facing +z, 1 x 1 m: a normal's length, the whole parts of its uv
fn wall(faces: &[(f32, [f32; 2])], at: usize) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let (mut p, mut n, mut u, mut i) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (k, (len, whole)) in faces.iter().enumerate() {
        let x = ((k + at) as f32 - 1.0) * 1.5;
        let e = p.len() as u32;
        for (a, b) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            p.push([x + a, b, 0.0]);
            n.push([0.0, 0.0, *len]);
            u.push([whole[0] + 0.004 + 0.992 * (a + 0.5), whole[1] + 0.004 + 0.992 * (0.5 - b)]);
        }
        i.extend([e, e + 1, e + 2, e, e + 2, e + 3]);
    }
    (p, n, u, i)
}

pub fn rooms(t: &mut T) {
    // ---- without a GPU: a window's number is whole, no two are the same, a family's lengths are four to the number
    let mut all = Vec::new();
    for seed in [0u8, 1, 255] {
        for kind in [0u8, 6, 15] {
            for lamp in [false, true] {
                for cloth in [None, Some(0u8), Some(7)] {
                    all.push(Rooms::code(seed, kind, lamp, cloth));
                }
            }
        }
    }
    let whole = all.iter().all(|c| *c == (*c as u32) as f32 && *c >= 8192.0);
    all.sort_unstable_by(f32::total_cmp);
    all.dedup();
    t.ok(whole && all.len() == 54, &format!("54 kinds of windows have {} numbers of their own, whole ones", all.len()));
    t.ok((0..=30).all(|k| family_normal(k + 1).max(4.0) >= family_normal(k)) && family_normal(0) == 1.0 && family_normal(3) == 64.0, "family_normal is 4 to the number");
    t.ok(Rooms::metres(1.0) == 15.0 && Rooms::metres(9.0) == 63.0 && Rooms::metres(0.0) == 0.0, "Rooms::metres: sixteenths less one, up to four metres");
    on_levels(t, &mut |t, dev, level| { let _ = rooms_on(t, dev, level); });
}

fn texture(t: &mut T, r: &mut Renderer, n: u32, px: &[u8], nearest: bool) -> Option<TextureRef> {
    let texture: TextureId = t.res(r.add_texture(&TextureData { width: n, height: n, rgba: px, srgb: false, nearest }), "add_texture")?;
    Some(TextureRef { texture, sampling: if nearest { Sampling::NEAREST } else { Sampling::LINEAR } })
}

/// the mean of 8 x 8 pixels about the point x of the wall (y: up from its middle) as the camera sees it
fn at(img: &[f32], cam: &Camera, x: f64, y: f64) -> [f64; 3] {
    let (s, c) = crate::cpu::sincos(cam.fov_y * 0.5);
    let ty = s / c;
    let (dx, dy) = ((x - cam.eye[0]) / 4.0, (y - cam.eye[1]) / 4.0);
    let (px, py) = (((dx / (ty * cam.aspect) + 1.0) * 0.5 * W as f64) as usize, ((1.0 - dy / ty) * 0.5 * H as f64) as usize);
    let mut m = [0.0; 3];
    for j in 0..8 {
        for i in 0..8 {
            let o = ((py + j - 4) * W as usize + px + i - 4) * 4;
            for k in 0..3 {
                m[k] += img[o + k] as f64 / 64.0;
            }
        }
    }
    m
}

fn rooms_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut r = t.res(Renderer::new(dev, &RendererDesc::new(Format::Rgba32Float)), "Renderer::new")?;
    let mut off = t.res(Off::new(dev, W, H, Format::Rgba32Float), "target")?;
    let v = Camera::look_at([0.0, 0.0, 4.0], [0.0; 3], [0.0, 1.0, 0.0], 0.32, W as f64 / H as f64, 0.05, f64::INFINITY);
    let mut bild = |t: &mut T, r: &mut Renderer, teile: &[(render3d::MeshId, render3d::MaterialId)], sonne: bool| -> Option<Vec<f32>> {
        let mut s = t.res(Scene::new(r), "Scene::new")?;
        for (mesh, material) in teile {
            t.res(s.add(Instance { mesh: *mesh, material: *material, transform: Transform::at([0.0; 3]) }), "add")?;
        }
        s.set_tonemap(Tonemap::None);
        s.set_sun(&Sun { direction: [0.2, 0.5, 0.8], color: [if sonne { 2.0 } else { 0.0 }; 3], ambient: [0.0; 3] });
        t.res(s.set_sky_light(Some(&SkyLight::new([0.3, 0.35, 0.45], [0.1, 0.1, 0.1]))), "set_sky_light")?;
        s.set_camera(&v);
        shot(t, dev, &mut off, r, &mut s, "rooms").map(|b| floats(&b))
    };
    // ---- a family in one mesh, the same faces in meshes of their own
    let farben = [Material::color(0.7, 0.1, 0.1), Material { roughness: 0.4, ..Material::color(0.1, 0.6, 0.15) }, Material { metallic: 0.6, ..Material::color(0.15, 0.2, 0.8) }];
    let mut descs: Vec<MaterialDesc> = farben.iter().map(|m| MaterialDesc::new(*m)).collect();
    // (numbers 0, 4 and 9 of ten)
    let stelle = [0usize, 4, 9];
    let mut zehn: Vec<MaterialDesc> = (0..10).map(|_| MaterialDesc::new(Material::color(1.0, 1.0, 1.0))).collect();
    for (k, s) in stelle.iter().enumerate() {
        zehn[*s] = descs[k];
    }
    let familie = t.res(r.add_material_family(&zehn), "add_material_family")?;
    let g = wall(&stelle.map(|s| (family_normal(s as u32), [0.0; 2])), 0);
    let mesh = |t: &mut T, r: &mut Renderer, g: &(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>)| t.res(r.add_mesh(&MeshData { positions: &g.0, normals: &g.1, uvs: &g.2, indices: &g.3 }), "add_mesh");
    let eins = mesh(t, &mut r, &g)?;
    let mut einzeln = Vec::new();
    for (k, d) in descs.iter().enumerate() {
        let m = t.res(r.add_material_desc(d), "add_material_desc")?;
        einzeln.push((mesh(t, &mut r, &wall(&[(1.0, [0.0; 2])], k))?, m));
    }
    let a = bild(t, &mut r, &[(eins, familie[0])], true)?;
    let b = bild(t, &mut r, &einzeln, true)?;
    let weit = a.iter().zip(&b).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    let bunt = at(&a, &v, -1.5, 0.0)[0] > 3.0 * at(&a, &v, -1.5, 0.0)[1] && at(&a, &v, 0.0, 0.0)[1] > 2.0 * at(&a, &v, 0.0, 0.0)[0];
    t.ok(weit < 2e-3 && bunt, &format!("{level}: three materials of a family of ten in one mesh against three meshes: at most {weit:.5} off"));
    // ---- a window: a frame of grey about a pane, the room behind it
    let n = 64usize;
    let rand = |i: usize| { let (x, y) = (i % n, i / n); x < 16 || x >= 48 || y < 16 || y >= 48 };
    let tafel: Vec<u8> = (0..n * n).flat_map(|i| if rand(i) { [128u8, 128, 128, 255] } else { [0; 4] }).collect();
    let tafel = texture(t, &mut r, n as u32, &tafel, true)?;
    let innen = texture(t, &mut r, 8, &[160u8, 160, 160, 255].repeat(64), true)?;
    let mut d = MaterialDesc::new(Material { base_color_texture: Some(tafel), roughness: 0.9, emissive: [0.5; 3], ..Material::color(1.0, 1.0, 1.0) });
    d.rooms = Some(Rooms { inside: innen, cells: [1, 1], storeys: false, weather: None });
    let fenster = t.res(r.add_material_desc(&d), "a window's material")?;
    let m = Rooms::metres(1.0);
    let g = wall(&[(Rooms::code(3, 0, false, None), [m; 2]), (Rooms::code(3, 0, true, None), [m; 2]), (Rooms::code(90, 0, false, None), [m; 2])], 0);
    let netz = mesh(t, &mut r, &g)?;
    let q = bild(t, &mut r, &[(netz, fenster)], false)?;
    let (rahmen, hell, dunkel) = ([-1.5f64, 0.0, 1.5].map(|x| at(&q, &v, x - 0.40, 0.0)[1]), at(&q, &v, 0.0, 0.0)[1], at(&q, &v, -1.5, 0.0)[1]);
    let gleich = (rahmen[0] - rahmen[1]).abs().max((rahmen[1] - rahmen[2]).abs());
    t.ok(gleich < 2e-3 && rahmen[0] > 0.02, &format!("{level}: a window's frame is lit as a wall, whatever its room: {:.4} {:.4} {:.4}", rahmen[0], rahmen[1], rahmen[2]));
    t.ok(hell > 2.0 * dunkel && dunkel < rahmen[0] && dunkel > 0.0, &format!("{level}: behind the pane a dark room ({dunkel:.4}), one with a lamp ({hell:.4})"));
    t.ok(q.iter().all(|v| v.is_finite()), &format!("{level}: every pixel of the windows is a number"));
    // ---- the years: a texture that says nothing, one that is light
    let mut werte = Vec::new();
    for (was, stark) in [([128u8, 128, 0, 0], 0.0f32), ([128, 128, 0, 0], 1.0), ([255, 128, 0, 0], 1.0)] {
        let jahre = texture(t, &mut r, 4, &was.repeat(16), false)?;
        let mut de = Detail::new(1.0);
        de.weather = Some(Weather { texture: jahre, strength: stark });
        let mut d = MaterialDesc::new(Material { roughness: 1.0, ..Material::color(0.4, 0.4, 0.4) });
        d.detail = Some(de);
        let m = t.res(r.add_material_desc(&d), "a wall's material")?;
        let netz = mesh(t, &mut r, &wall(&[(1.0, [0.0; 2])], 1))?;
        let q = bild(t, &mut r, &[(netz, m)], false)?;
        werte.push(at(&q, &v, 0.0, 0.0)[1]);
    }
    t.ok((werte[1] / werte[0] - 1.0).abs() < 0.01 && werte[2] > 1.15 * werte[0], &format!("{level}: years that say nothing {:.4} of {:.4}, light patches {:.4}", werte[1], werte[0], werte[2]));
    // ---- refusals
    descs.truncate(1);
    let zu_viele = vec![MaterialDesc::new(Material::color(1.0, 1.0, 1.0)); 32];
    let mut zwei = [MaterialDesc::new(Material::color(1.0, 1.0, 1.0)); 2];
    zwei[1].double_sided = true;
    let mut leer = d;
    leer.rooms = Some(Rooms { inside: innen, cells: [0, 1], storeys: false, weather: None });
    let faelle = [("a family of one", r.add_material_family(&descs).is_err()), ("of 32", r.add_material_family(&zu_viele).is_err()), ("with a double-sided one", r.add_material_family(&zwei).is_err()),
                  ("with a window", r.add_material_family(&[zehn[0], d]).is_err()), ("a sheet of no cells", r.add_material_desc(&leer).is_err())];
    let falsch: Vec<&str> = faelle.iter().filter(|f| !f.1).map(|f| f.0).collect();
    t.ok(falsch.is_empty(), &format!("{level}: refused: a family of one, of 32, with a double-sided one, with a window; a sheet of no cells (not refused: {falsch:?})"));
    Some(())
}
