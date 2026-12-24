// landtest -- (GAME2, the region) what a land of many kilometres asks of render3d: waters as sheets one within the other (Scene::set_water_sheet),
// a map from above laid on a terrain (Scene::set_ground_map), boxes in which a terrain is open (Scene::set_terrain_holes); docs/RENDER3D.md
// "Wasserblätter", "Bodenkarte", "Löcher im Gelände".
//
//   sheets     two sheets that meet show the picture of one map; sent up in pieces the old picture stays until all of the new one is there;
//              taken away again the picture from before; what is refused
//   holes      a box is open, all round it the terrain as it was; without one the picture from before; what is refused
//   ground     the map: the colour of each place at every height of the eye, whatever level shows it; tiles that are missing or half there; the ring
//              after a way; no share: the layers' picture; its normals, its heights' shadows; materials near by, none from afar; what is refused
//   blocks     the packed blocks against img_dds's decoder

use alloc::format;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Camera, GroundCrowns, GroundMap, GroundMaterial, GroundTexels, GroundTile, GroundTracks, Instance, Material, Sampling, Sun, TerrainDesc, TerrainHole, TerrainLayer, TextureData, TextureRef, Transform, Water, WaterCell, WaterDetail, WaterKind, WaterSheet, GROUND_KINDS, GROUND_TILE, TERRAIN_HOLES_MAX, WATER_SHEETS};

use crate::airtest::{Lab, Pic, bare, look, matte, norm, ray};
use crate::common::*;
use crate::terraintest::{Fed, Samples};
use crate::tests::{T, on_levels, out};

const W: u32 = 128;
const H: u32 = 96;
const ASPECT: f64 = W as f64 / H as f64;

fn lab(t: &mut T, dev: &Device) -> Option<Lab> {
    let mut l = Lab::new(t, dev, W, H)?;
    let mut a = bare(0.0);
    (a.rayleigh, a.ozone) = (0.0, 0.0);
    t.res(l.s.set_air(Some(&a)), "set_air")?;
    l.s.set_sun(&Sun { direction: norm([0.3, 0.8, 0.2]), color: [1.0; 3], ambient: [0.2; 3] });
    Some(l)
}

/// how far two pictures are apart at most
fn apart(a: &Pic, b: &Pic) -> f32 {
    a.px.iter().zip(&b.px).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

// ---------------------------------------------------------------- waters

/// a calm water at height 0: its corner, a cell's edge, how many
fn map(corner: [f64; 2], cell: f64, size: [u32; 2]) -> Water {
    let mut w = Water::new(corner, cell, size);
    w.cells.iter_mut().for_each(|c| *c = WaterCell::at(0.0));
    (w.look.waves, w.look.wind, w.look.foam) = (0.0, 0.0, 0.0);
    w.detail = WaterDetail::new(24, 0);
    w
}

fn sheets(t: &mut T, dev: &Device) -> Option<()> {
    let mut l = lab(t, dev)?;
    let plate = t.res(l.r.add_mesh(&plate().data()), "mesh")?;
    let bright = t.res(l.r.add_material(&matte(0.8)), "material")?;
    for (pos, half) in [([0.0, -1.5, 0.0], 60.0), ([-3.0, 0.4, -4.0], 1.5), ([9.0, -0.3, -9.0], 3.0)] {
        t.res(l.s.add(Instance { mesh: plate, material: bright, transform: Transform { pos, rot: quat([1.0, 0.0, 0.0], -0.5 * core::f64::consts::PI), scale: [half, half, 1.0] } }), "add")?;
    }
    l.s.set_camera(&look([0.0, 5.0, 16.0], norm([0.05, -0.32, -1.0]), 60.0, ASPECT));
    let before = l.pic(t, "without water")?;
    // ---- one map, and the same water as a fine sheet with a coarse one round it
    let one = map([-64.0, -64.0], 2.0, [64, 64]);
    t.res(l.s.set_water(Some(&one)), "set_water")?;
    let want = l.pic(t, "one map")?;
    t.res(l.s.set_water(None), "set_water")?;
    let kinds = [WaterKind::of(&one.look); 4];
    let fine = Arc::new(t.res(WaterSheet::new(&map([-16.0, -16.0], 1.0, [32, 32]), &kinds, &[]), "a fine sheet")?);
    let coarse = Arc::new(t.res(WaterSheet::new(&map([-64.0, -64.0], 4.0, [32, 32]), &kinds, &[]), "a coarse sheet")?);
    t.ok(fine.pieces() < 16 && coarse.pieces() < 16 && fine.area() == [-16.0, -16.0, 16.0, 16.0], &format!("a flat water in few pieces: {} and {}", fine.pieces(), coarse.pieces()));
    t.res(l.s.set_water_sheet(1, Some(coarse.clone()), true), "set_water_sheet")?;
    t.res(l.s.set_water_sheet(0, Some(fine), true), "set_water_sheet")?;
    let two = l.pic(t, "two sheets")?;
    let d = apart(&two, &want);
    t.ok(l.s.water_sheets_coming() == 0 && apart(&want, &before) > 0.05 && d < 1.0 / 255.0, &format!("two sheets that meet show the picture of one map: at most {d:.6} apart"));
    // ---- a large one goes up in pieces: the old picture until then
    let mut big = map([-512.0, -512.0], 1.0, [1024, 1024]);
    big.cells.iter_mut().for_each(|c| c.level = -0.5);
    let big = Arc::new(t.res(WaterSheet::new(&big, &kinds, &[]), "a large sheet")?);
    t.res(l.s.set_water_sheet(1, None, false), "set_water_sheet")?;
    let small = l.pic(t, "the fine sheet alone")?;
    t.res(l.s.set_water_sheet(0, Some(big.clone()), false), "set_water_sheet")?;
    let (mut same, mut frames) = (0, 0);
    while frames < 60 {
        let p = l.pic(t, "while it comes")?;
        if l.s.water_sheets_coming() == 0 {
            break;
        }
        (same, frames) = (same + u32::from(p.px == small.px), frames + 1);
    }
    let after = l.pic(t, "it is there")?;
    t.res(l.s.set_water_sheet(0, Some(big), true), "set_water_sheet")?;
    let once = l.pic(t, "all at once")?;
    t.ok(frames >= 2 && same == frames && after.px == once.px && after.px != small.px, &format!("twenty megabytes in pieces: {frames} frames the old picture ({same} of them byte for byte), then the one it has when all goes at once"));
    // ---- its edge goes over into the ground: far from it nothing changes, at it the ground shows
    let wide = |m: f64| -> Option<Arc<WaterSheet>> { let mut w = map([-512.0, -512.0], 1.0, [1024, 1024]); w.cells.iter_mut().for_each(|c| c.level = -0.5); WaterSheet::new(&w, &kinds, &[]).ok().map(|s| Arc::new(s.fading(m))) };
    t.res(l.s.set_water_sheet(0, Some(wide(400.0)?), true), "set_water_sheet")?;
    let far = l.pic(t, "a fading edge far away")?;
    let small = |m: f64| WaterSheet::new(&map([-16.0, -16.0], 1.0, [32, 32]), &kinds, &[]).ok().map(|s| Arc::new(s.fading(m)));
    let mut wet = [0.0f32; 2];
    for (w, m) in wet.iter_mut().zip([0.0, 16.0]) {
        t.res(l.s.set_water_sheet(0, Some(small(m)?), true), "set_water_sheet")?;
        let p = l.pic(t, "a small sheet")?;
        *w = p.px.iter().zip(&before.px).map(|(a, b)| (a - b).abs()).sum::<f32>() / p.px.len() as f32;
    }
    // (the lower half: up at the horizon one sees as far as the edge)
    let half = far.px.len() / 2;
    let d = far.px[half..].iter().zip(&once.px[half..]).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    t.ok(d < 1e-4 && wet[1] > 0.0 && wet[1] < 0.62 * wet[0], &format!("a sheet fades over its edge into the ground: far from it the picture is {d:.6} apart, a small one is {:.3} of itself", wet[1] / wet[0].max(1e-9)));
    // ---- a coarse sheet's shore runs between its cells: beside one whose cells are sixteen times as fine
    let ufer = |cell: f64, n: u32| {
        let mut w = map([-32.0, -32.0], cell, [n, n]);
        for (i, c) in w.cells.iter_mut().enumerate() {
            let x = -32.0 + ((i % n as usize) as f64 + 0.5) * cell;
            let d = (x - 1.3) / (0.7 * cell);
            if d > 2.1 {
                *c = WaterCell::DRY;
            } else if d > -1.0 {
                c.deep = (-0.75 * d - 0.75) as f32;
            }
        }
        WaterSheet::new(&w, &kinds, &[]).map(Arc::new)
    };
    let (genau, grob) = (t.res(ufer(0.25, 256), "a fine shore")?, t.res(ufer(4.0, 16), "a coarse shore")?);
    t.res(l.s.set_water_sheet(0, Some(genau), true), "set_water_sheet")?;
    let want = l.pic(t, "a fine shore")?;
    t.res(l.s.set_water_sheet(0, Some(grob), true), "set_water_sheet")?;
    let p = l.pic(t, "a coarse shore")?;
    let wrong = p.px.iter().zip(&want.px).filter(|(a, b)| (*a - *b).abs() > 0.03).count();
    t.ok(wrong * 100 < p.px.len(), &format!("a sheet of cells of 4 m has its shore where one of 25 cm has it: {wrong} of {} pixels differ", p.px.len()));
    // ---- away again; refused
    t.res(l.s.set_water_sheet(0, None, false), "set_water_sheet")?;
    let gone = l.pic(t, "gone")?;
    t.ok(gone.px == before.px, "taken away again: the picture from before, byte for byte");
    let ok = |r: Result<()>| matches!(r, Err(GpuError::Invalid(_)));
    let nan = [WaterKind::new([f32::NAN, 0.1, 0.1], [0.1; 3]); 4];
    let bad = [ok(l.s.set_water_sheet(WATER_SHEETS, None, false)), ok(WaterSheet::new(&one, &kinds, &[[0; 4]; 7]).map(|_| ())), ok(WaterSheet::new(&one, &nan, &[]).map(|_| ()))];
    t.ok(bad == [true; 3], &format!("a number too large, shares for other cells, a kind that is no number are refused: {bad:?}"));
    Some(())
}

// ---------------------------------------------------------------- the terrain

struct Waves;

impl Samples for Waves {
    fn sample(&self, k: u32, x: i64, z: i64) -> (f32, [u8; 4]) {
        let (x, z) = ((x << k) as f64, (z << k) as f64);
        ((1.5 * geom::height::noise2(x / 9.0, z / 9.0, 3)) as f32, [255, 0, 0, 0])
    }
    fn top(&self) -> f64 {
        4.0
    }
}

fn holes(t: &mut T, dev: &Device) -> Option<()> {
    let cam: Camera = look([2.0, 60.0, 1.0], [0.0, -1.0, 0.0], 60.0, ASPECT);
    let mut none = lab(t, dev)?;
    none.s.set_camera(&cam);
    let behind = none.pic(t, "no terrain")?;
    let mut l = lab(t, dev)?;
    let ground = t.res(l.r.add_material(&matte(0.6)), "material")?;
    let mut desc = TerrainDesc::new(TerrainLayer::new(ground, 4.0));
    (desc.block, desc.levels) = (14, 5);
    t.res(l.s.set_terrain(Some(&desc)), "set_terrain")?;
    l.s.set_camera(&cam);
    t.res(l.s.update_terrain(&Fed(&Waves)), "update_terrain")?;
    let all = l.pic(t, "the terrain")?;
    // (where a pixel's ray meets the ground's middle height; the land is within 1.5 m of it, some 2.5 m to the side at the picture's edge)
    let orte = plain(&cam);
    let gleich = |a: &Pic, b: &Pic, i: usize| a.px[4 * i..4 * i + 3] == b.px[4 * i..4 * i + 3];
    let nah = |a: &Pic, b: &Pic, i: usize| (0..3).all(|k| (a.px[4 * i + k] - b.px[4 * i + k]).abs() < 1e-3);
    // ---- an open box, turned by 30 degrees
    let hole = TerrainHole { middle: [10.0, 0.0, 5.0], axes: [[0.8660254037844387, 0.0, 0.5], [0.0, 1.0, 0.0], [-0.5, 0.0, 0.8660254037844387]], half: [12.0, 3.0, 6.0] };
    t.res(l.s.set_terrain_holes(&[hole]), "set_terrain_holes")?;
    let p = l.pic(t, "an open box")?;
    let (mut n, mut wrong) = ([0u32; 2], 0u32);
    for (i, o) in orte.iter().enumerate() {
        let d = [o[0] - 10.0, o[1] - 5.0];
        let (a, b) = ((d[0] * hole.axes[0][0] + d[1] * hole.axes[0][2]).abs(), (d[0] * hole.axes[2][0] + d[1] * hole.axes[2][2]).abs());
        let (drin, aus) = (a < 12.0 - 2.0 && b < 6.0 - 2.0, a > 12.0 + 2.0 || b > 6.0 + 2.0);
        if drin || aus {
            n[usize::from(aus)] += 1;
            wrong += u32::from(if aus { !nah(&p, &all, i) } else { !gleich(&p, &behind, i) });
        }
    }
    t.ok(wrong == 0 && n[0] > 200 && n[1] > 6000, &format!("a box of 24 x 12 m is open: {} pixels in it, {} beside it, {wrong} wrong", n[0], n[1]));
    // ---- away again; refused
    t.res(l.s.set_terrain_holes(&[]), "set_terrain_holes")?;
    let p = l.pic(t, "no hole")?;
    t.ok(p.px == all.px, "without a hole the picture from before, byte for byte");
    let bad = [l.s.set_terrain_holes(&vec![hole; TERRAIN_HOLES_MAX + 1]), l.s.set_terrain_holes(&[TerrainHole { half: [1.0, 0.0, 1.0], ..hole }]), none.s.set_terrain_holes(&[hole])].iter().filter(|r| matches!(r, Err(GpuError::Invalid(_)))).count();
    t.ok(bad == 3, &format!("too many holes, one without an extent, a scene without a terrain are refused: {bad} of 3"));
    Some(())
}

/// for each pixel the place on y = 0 its ray meets
fn plain(cam: &Camera) -> Vec<[f64; 2]> {
    (0..W * H).map(|i| { let r = ray(cam, W, H, i % W, i / W); let s = -cam.eye[1] / r[1]; [cam.eye[0] + r[0] * s, cam.eye[2] + r[2] * s] }).collect()
}

// ---------------------------------------------------------------- the map

struct Flat;

impl Samples for Flat {
    fn sample(&self, _: u32, _: i64, _: i64) -> (f32, [u8; 4]) {
        (0.0, [255, 0, 0, 0])
    }
    fn top(&self) -> f64 {
        1.0
    }
}

type Fleck<'a> = dyn Fn(f64, f64, f64) -> ([f32; 4], [f32; 4]) + 'a;

/// a tile of a level, each texel asked for in its middle: `f(x, z, spacing)` -> colour, shape
fn tile(m: &GroundMap, level: u32, at: [i64; 2], blocks: bool, f: &Fleck<'_>, what: &dyn Fn(f64, f64) -> [u8; 4]) -> GroundTile {
    let je = m.spacing * (1u64 << level) as f64;
    let o = [at[0] as f64 * m.tile(level), at[1] as f64 * m.tile(level)];
    let (color, shape): (Vec<[f32; 4]>, Vec<[f32; 4]>) = (0..GROUND_TILE * GROUND_TILE).map(|i| f(o[0] + ((i % GROUND_TILE) as f64 + 0.5) * je, o[1] + ((i / GROUND_TILE) as f64 + 0.5) * je, je)).unzip();
    let w: Vec<[u8; 4]> = (0..GROUND_KINDS * GROUND_KINDS).map(|i| what(o[0] + ((i % GROUND_KINDS) as f64 + 0.5) * 2.0 * je, o[1] + ((i / GROUND_KINDS) as f64 + 0.5) * 2.0 * je)).collect();
    GroundTile::pack(&GroundTexels { color: &color, shape: &shape, what: (level < m.kinds).then_some(&w) }, blocks)
}

/// every tile of the map about the eye that `da` wants
#[allow(clippy::too_many_arguments)]
fn legen(t: &mut T, l: &mut Lab, m: &GroundMap, eye: [f64; 2], now: bool, f: &Fleck<'_>, what: &dyn Fn(f64, f64) -> [u8; 4], da: &dyn Fn(u32, [i64; 2]) -> bool) -> Option<usize> {
    let blocks = l.r.compressed_textures();
    let mut n = 0;
    for k in 0..m.levels {
        let half = m.tiles as i64 / 2;
        let first = [0, 1].map(|a| render3d_floor(eye[a] / m.tile(k) + 0.5) - half);
        t.res(l.s.move_ground(k, first), "move_ground")?;
        for i in 0..m.tiles as i64 * m.tiles as i64 {
            let at = [first[0] + i % m.tiles as i64, first[1] + i / m.tiles as i64];
            if da(k, at) {
                let p = tile(m, k, at, blocks, f, what);
                if !t.res(l.s.put_ground_tile(k, at, &p, now), "put_ground_tile")? {
                    // (the frame takes no more)
                    l.pic(t, "between")?;
                    t.res(l.s.put_ground_tile(k, at, &p, now), "put_ground_tile")?;
                }
                t.res(l.s.fade_ground_tile(k, at, 1.0), "fade_ground_tile")?;
                n += 1;
            }
        }
    }
    Some(n)
}

fn render3d_floor(v: f64) -> i64 {
    let i = v as i64;
    if i as f64 > v { i - 1 } else { i }
}

fn ground(t: &mut T, dev: &Device) -> Option<()> {
    let mut l = lab(t, dev)?;
    let layer = t.res(l.r.add_material(&Material { roughness: 0.95, ..Material::color(0.6, 0.6, 0.6) }), "material")?;
    let mut desc = TerrainDesc::new(TerrainLayer::new(layer, 4.0));
    (desc.block, desc.levels) = (14, 9);
    t.res(l.s.set_terrain(Some(&desc)), "set_terrain")?;
    let above = |x: f64, y: f64, z: f64| -> Camera { look([x, y, z], [0.0, -1.0, 0.0], 60.0, ASPECT) };
    let nichts = |_: f64, _: f64| [0u8; 4];
    let feed = |t: &mut T, l: &mut Lab, c: &Camera| { l.s.set_camera(c); t.res(l.s.update_terrain(&Fed(&Flat)), "update_terrain") };
    let cam = above(2.0, 30.0, 1.0);
    feed(t, &mut l, &cam)?;
    let plain_pic = l.pic(t, "the layers")?;
    // ---- a share of 0: the layers' picture
    let mut m = GroundMap::new(0.25, 5);
    m.tiles = 4;
    t.res(l.s.set_ground_map(&l.r, Some(&m)), "set_ground_map")?;
    let p = l.pic(t, "an empty map")?;
    t.ok(apart(&p, &plain_pic) < 1e-3, &format!("a map with nothing in it shows the layers: at most {:.5} apart", apart(&p, &plain_pic)));
    legen(t, &mut l, &m, [2.0, 1.0], true, &|_, _, _| ([0.0; 4], [0.0; 4]), &nichts, &|_, _| true)?;
    let p = l.pic(t, "no share")?;
    t.ok(apart(&p, &plain_pic) < 1e-3, &format!("tiles without a share show the layers: at most {:.5} apart", apart(&p, &plain_pic)));
    // ---- the colour of each place, from every height the same: waves of some 40 m, what a level's texels cannot hold left out
    let farbe = |x: f64, z: f64| -> [f64; 3] { let w = |v: f64, je: f64| physics::math::sincos(v / je * core::f64::consts::TAU).0; [0.30 + 0.18 * w(x + 0.4 * z, 96.0), 0.26 + 0.14 * w(z - 0.2 * x, 130.0), 0.12 + 0.05 * w(x, 210.0)] };
    let bunt = |x: f64, z: f64, _: f64| -> ([f32; 4], [f32; 4]) { let c = farbe(x, z); ([c[0] as f32, c[1] as f32, c[2] as f32, 1.0], [0.0; 4]) };
    legen(t, &mut l, &m, [2.0, 1.0], true, &bunt, &nichts, &|_, _| true)?;
    let mut far = 0.0f64;
    let mut heights = Vec::new();
    // (what the light makes of a white ground: one number a channel, taken from the picture of the layers' 0.6)
    let mitte = 4 * (W * H / 2 + W / 2) as usize;
    let licht: Vec<f64> = (0..3).map(|k| plain_pic.px[mitte + k] as f64 / 0.6).collect();
    for y in [3.0, 9.0, 25.0, 60.0, 110.0, 200.0] {
        let c = above(2.0, y, 1.0);
        feed(t, &mut l, &c)?;
        let p = l.pic(t, "the colours")?;
        let mut most = 0.0f64;
        for (i, o) in plain(&c).iter().enumerate() {
            let f = farbe(o[0], o[1]);
            for k in 0..3 {
                most = most.max((p.px[4 * i + k] as f64 / licht[k] - f[k]).abs());
            }
        }
        heights.push(format!("{y:.0} m {most:.4}"));
        far = far.max(most);
    }
    // (a texel of the coarsest level is 4 m, the waves turn within 96)
    t.ok(far < 0.03, &format!("each pixel has its place's colour, from low and from high (of 0.1 to 0.5, at most apart): {}", heights.join(", ")));
    // ---- the finest tiles missing, half there: no other colour
    let c = above(2.0, 12.0, 1.0);
    feed(t, &mut l, &c)?;
    let whole = l.pic(t, "whole")?;
    let first = |k: u32| [render3d_floor(2.0 / m.tile(k) + 0.5), render3d_floor(1.0 / m.tile(k) + 0.5)];
    for weight in [0.0, 0.5] {
        for k in 0..2u32 {
            for i in 0..16 {
                let f = first(k);
                t.res(l.s.fade_ground_tile(k, [f[0] - 2 + i % 4, f[1] - 2 + i / 4], weight), "fade_ground_tile")?;
            }
        }
        let p = l.pic(t, "without the finest")?;
        t.ok(apart(&p, &whole) < 0.012, &format!("the finest tiles count {weight}: the next coarser level fills in, at most {:.4} apart", apart(&p, &whole)));
    }
    // ---- a red tile among them shows where it lies, half of it half as much
    let rot = tile(&m, 1, [0, 0], l.r.compressed_textures(), &|_, _, _| ([0.8, 0.0, 0.0, 1.0], [0.0; 4]), &nichts);
    t.res(l.s.put_ground_tile(1, [0, 0], &rot, false), "put_ground_tile")?;
    let mut seen = [0.0f64; 2];
    // (from where the second level's texels are a pixel's)
    let c = above(30.0, 60.0, 30.0);
    feed(t, &mut l, &c)?;
    for (n, weight) in [0.5f32, 1.0].into_iter().enumerate() {
        t.res(l.s.fade_ground_tile(1, [0, 0], weight), "fade_ground_tile")?;
        let p = l.pic(t, "a red tile")?;
        let q = plain(&c).iter().position(|o| (o[0] - 32.0).abs() < 0.5 && (o[1] - 32.0).abs() < 0.5)?;
        let f = farbe(32.0, 32.0);
        seen[n] = (p.px[4 * q] as f64 / licht[0] - f[0]) / (0.8 - f[0]);
    }
    t.ok((seen[0] - 0.5).abs() < 0.05 && (seen[1] - 1.0).abs() < 0.03, &format!("a tile that counts half shows half: {:.3} and {:.3}", seen[0], seen[1]));
    // ---- far away and back again: the ring's places are used anew; put in pieces, not at once
    let weg = [1000.0, -700.0];
    let n = legen(t, &mut l, &m, weg, false, &bunt, &nichts, &|_, _| true)?;
    let c = above(weg[0], 40.0, weg[1]);
    feed(t, &mut l, &c)?;
    let p = l.pic(t, "elsewhere")?;
    let mut most = 0.0f64;
    for (i, o) in plain(&c).iter().enumerate() {
        let f = farbe(o[0], o[1]);
        for k in 0..3 {
            most = most.max((p.px[4 * i + k] as f64 / licht[k] - f[k]).abs());
        }
    }
    t.ok(n == 80 && most < 0.03, &format!("1200 m on, {n} tiles, some a frame: each place its colour, at most {most:.4} apart"));
    // ---- its normals: a face turned to the sun, one away from it
    let sonne = norm([0.3, 0.8, 0.2]);
    let schief = |x: f64, _: f64, _: f64| -> ([f32; 4], [f32; 4]) { ([0.4, 0.4, 0.4, 1.0], [if x < weg[0] { 0.35 } else { -0.35 }, 0.0, 0.0, 0.0]) };
    legen(t, &mut l, &m, weg, true, &schief, &nichts, &|_, _| true)?;
    let p = l.pic(t, "two slopes")?;
    let q = |o: [f64; 2]| plain(&c).iter().position(|p| (p[0] - o[0]).abs() < 0.4 && (p[1] - o[1]).abs() < 0.4).map(|i| p.px[4 * i] as f64);
    let (a, b) = (q([weg[0] - 9.0, weg[1]])?, q([weg[0] + 9.0, weg[1]])?);
    let hell = |nx: f64| { let ny = physics::math::sqrt(1.0f64 - nx * nx); (nx * sonne[0] + ny * sonne[1]) / core::f64::consts::PI };
    let (ha, hb) = (hell(0.35), hell(-0.35));
    // (the ambient light is the same on both but for the horizon's part)
    t.ok(a > b && ((a - b) / 0.4 - (ha - hb)).abs() < 0.06 * (ha - hb) + 0.02, &format!("a slope towards the sun, one away: {a:.4} and {b:.4}, the light says {:.4} between them", 0.4 * (ha - hb)));
    // ---- heights throw shadows
    let mut m2 = m;
    m2.shadows = [1.0, 2.0];
    t.res(l.s.set_ground_map(&l.r, Some(&m2)), "set_ground_map")?;
    let klotz = |x: f64, z: f64, _: f64| -> ([f32; 4], [f32; 4]) { let hoch = (x - weg[0]).abs() < 4.0 && (z - weg[1]).abs() < 12.0; ([0.4, 0.4, 0.4, 1.0], [0.0, 0.0, if hoch { 12.0 } else { 0.0 }, 0.0]) };
    legen(t, &mut l, &m2, weg, true, &klotz, &nichts, &|_, _| true)?;
    let p = l.pic(t, "a block's shadow")?;
    let q = |o: [f64; 2]| plain(&c).iter().position(|p| (p[0] - o[0]).abs() < 0.4 && (p[1] - o[1]).abs() < 0.4).map(|i| p.px[4 * i] as f64);
    let (sonnig, schatten, dahinter) = (q([weg[0] + 9.0, weg[1]])?, q([weg[0] - 6.0, weg[1]])?, q([weg[0] - 14.0, weg[1]])?);
    t.ok(schatten < 0.62 * sonnig && (dahinter / sonnig - 1.0).abs() < 0.02, &format!("a block of 12 m: {sonnig:.4} in the sun, {schatten:.4} behind it, {dahinter:.4} beyond its shadow"));
    // ---- woods from beside: lighter with the sun behind the eye than towards it; ground is not
    let mut hell = [[0.0f64; 2]; 2];
    for (mit, hell) in hell.iter_mut().enumerate() {
        let mut m4 = m;
        m4.crowns = (mit == 1).then_some(GroundCrowns { through: 0.5, side: [0.02, 0.05, 0.01], from: [10.0, 20.0] });
        t.res(l.s.set_ground_map(&l.r, Some(&m4)), "set_ground_map")?;
        legen(t, &mut l, &m4, weg, true, &|_, _, _| ([0.1, 0.2, 0.05, 1.0], [0.0, 0.0, 12.0, 0.0]), &nichts, &|_, _| true)?;
        for (h, s) in hell.iter_mut().zip([1.0, -1.0]) {
            // (the sun stands towards +x, +z)
            let c = look([weg[0] + 180.0 * s, 60.0, weg[1] + 120.0 * s], norm([-180.0 * s, -60.0, -120.0 * s]), 12.0, ASPECT);
            feed(t, &mut l, &c)?;
            let p = l.pic(t, "a wood")?;
            *h = p.px[4 * ((H / 2 * W + W / 2) as usize) + 1] as f64;
        }
    }
    let r = hell.map(|h| h[0] / h[1].max(1e-6));
    t.ok((r[0] - 1.0).abs() < 0.08 && r[1] > 1.2, &format!("a wood with the sun behind and against it: {:.3} times as bright, as mere ground {:.3}", r[1], r[0]));
    // ---- materials: a pattern near by, none from afar; the ragged edge between two
    let mut px = vec![255u8; 128 * 128 * 4];
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        p[..3].fill(if (i % 128 / 16 + i / 128 / 16) % 2 == 0 { 220 } else { 90 });
        p[3] = 128;
    }
    let tx = t.res(l.r.add_texture(&TextureData { width: 128, height: 128, rgba: &px, srgb: true, nearest: false }), "texture")?;
    let karo = t.res(l.r.add_material(&Material { roughness: 0.95, ..Material::textured(TextureRef { texture: tx, sampling: Sampling::LINEAR }) }), "material")?;
    let mut m3 = m;
    m3.kinds = 3;
    m3.materials[1] = Some(GroundMaterial::new(karo, 4.0));
    t.res(l.s.set_ground_map(&l.r, Some(&m3)), "set_ground_map")?;
    let grau = |_: f64, _: f64, _: f64| ([0.3, 0.3, 0.3, 1.0], [0.0; 4]);
    legen(t, &mut l, &m3, weg, true, &grau, &|x, _| [u8::from(x < weg[0]), 0, 0, 0], &|_, _| true)?;
    let mut streut = Vec::new();
    let mut mittel = Vec::new();
    for y in [6.0, 900.0] {
        let c = above(weg[0], y, weg[1]);
        feed(t, &mut l, &c)?;
        let p = l.pic(t, "a pattern")?;
        for links in [true, false] {
            let v: Vec<f64> = plain(&c).iter().enumerate().filter(|(_, o)| (o[0] < weg[0] - 0.1 * y * 0.1) == links && (o[0] - weg[0]).abs() > 1.0).map(|(i, _)| p.px[4 * i] as f64 / licht[0]).collect();
            let s = v.iter().sum::<f64>() / v.len() as f64;
            mittel.push(s);
            streut.push(physics::math::sqrt(v.iter().map(|v| (v - s) * (v - s)).sum::<f64>() / v.len() as f64));
        }
    }
    t.ok(streut[0] > 0.03 && streut[1] < 0.004 && streut[2] < 0.004 && streut[3] < 0.004 && mittel.iter().all(|m| (m - 0.3).abs() < 0.05), &format!("a material's pattern near by only, its mean the map's colour: spread {streut:.4?}, means {mittel:.4?}"));
    // ---- a track over a plain map: where it lies the ground is darker, beside it nothing changes; from high above its coarser levels say the same
    t.res(l.s.set_ground_map(&l.r, Some(&m)), "set_ground_map")?;
    legen(t, &mut l, &m, [2.0, 1.0], true, &grau, &nichts, &|_, _| true)?;
    let mut spur = GroundTracks::new(0.125, 5);
    spur.relief = 0.0;
    let mut werte = Vec::new();
    for y in [6.0, 60.0] {
        let c = above(2.0, y, 1.0);
        feed(t, &mut l, &c)?;
        t.res(l.s.set_ground_tracks(None), "set_ground_tracks")?;
        let ohne = l.pic(t, "no track")?;
        t.res(l.s.set_ground_tracks(Some(&spur)), "set_ground_tracks")?;
        for k in 0..spur.levels {
            let tile = spur.tile(k);
            let first = [2.0, 1.0].map(|v| render3d_floor(v / tile + 0.5) - render3d::TRACK_TILES as i64 / 2);
            t.res(l.s.move_tracks(k, first), "move_tracks")?;
            // (along x, from z = 0 to z = 2: in one row of tiles)
            for i in 0..render3d::TRACK_TILES as i64 {
                let v: Vec<[u8; 4]> = (0..GROUND_TILE * GROUND_TILE).map(|q| { let je = tile / GROUND_TILE as f64; let z = (q / GROUND_TILE) as f64 * je; let c = ((2.0f64.min(z + je) - z) / je).clamp(0.0, 1.0) * 0.62; [(128.0 + 127.0 * c) as u8, 128, (255.0 * c) as u8, 0] }).collect();
                t.res(l.s.put_tracks(k, [first[0] + i, 0], [0; 2], [GROUND_TILE as u32; 2], &v), "put_tracks")?;
            }
        }
        let mit = l.pic(t, "a track")?;
        let (mut innen, mut n, mut aussen) = (0.0f64, 0, 0.0f32);
        for (i, o) in plain(&c).iter().enumerate() {
            let (a, b) = (mit.px[4 * i], ohne.px[4 * i]);
            if o[1] > 0.3 && o[1] < 1.7 {
                (innen, n) = (innen + (a / b) as f64, n + 1);
            } else if o[1] < -0.02 * y - 0.3 || o[1] > 2.3 + 0.02 * y {
                aussen = aussen.max((a - b).abs());
            }
        }
        werte.push((innen / n.max(1) as f64, aussen));
        l.s.clear_tracks();
        let wieder = l.pic(t, "the track is gone")?;
        werte.push((f64::from(wieder.px == ohne.px), 0.0));
    }
    t.ok(werte[0].0 < 0.9 && werte[0].0 > 0.4 && (werte[2].0 - werte[0].0).abs() < 0.06 && werte[0].1 < 1e-5 && werte[2].1 < 1e-5 && werte[1].0 == 1.0 && werte[3].0 == 1.0,
         &format!("a track on the ground: {:.3} as light from 6 m, {:.3} from 60 m; beside it {:.6} and {:.6} apart; cleared, the picture from before ({} {})", werte[0].0, werte[2].0, werte[0].1, werte[2].1, werte[1].0, werte[3].0));
    t.res(l.s.set_ground_tracks(None), "set_ground_tracks")?;
    // ---- plants that close over the ground: its light comes after them (hdr.rs `late`).  A hole somewhere far off makes it come before them as ever: the same
    // picture but for what grazes the ground
    {
        legen(t, &mut l, &m, [2.0, 1.0], true, &grau, &|_, _| [0, 0, 255, 0], &|_, _| true)?;
        let (p, n) = ([[-0.2, 0.0, 0.0], [0.2, 0.0, 0.0], [0.2, 0.5, 0.0], [-0.2, 0.5, 0.0]], [[0.0, 1.0, 0.0]; 4]);
        let mesh = t.res(l.r.add_mesh(&render3d::MeshData { positions: &p, normals: &n, uvs: &[[0.0; 2]; 4], indices: &[0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2] }), "add_mesh")?;
        let stoff = t.res(l.r.add_material(&Material { roughness: 1.0, ..Material::color(0.05, 0.6, 0.1) }), "add_material")?;
        let mut a = render3d::PlantKind::new(vec![render3d::PlantLevel::new(&[(mesh, stoff)], 0.0)], 0.5);
        (a.spacing, a.density, a.full, a.reach, a.grow, a.broad, a.sway) = (0.4, 0.9, 12.0, 60.0, 1.0, 0.2, 0.0);
        (a.from, a.to, a.steepest) = (-1.0, 0.0, 4.0);
        t.res(l.s.set_plants(&[a]), "set_plants")?;
        let c = look([0.0, 2.0, 0.0], norm([20.0, -4.0, 7.0]), 60.0, ASPECT);
        feed(t, &mut l, &c)?;
        let nachher = l.pic(t, "the ground after its plants")?;
        let felder = l.s.plant_stats().cells;
        t.res(l.s.set_terrain_holes(&[TerrainHole { middle: [0.0, -900.0, 9000.0], axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], half: [1.0; 3] }]), "set_terrain_holes")?;
        let vorher = l.pic(t, "the ground before its plants")?;
        t.res(l.s.set_terrain_holes(&[]), "set_terrain_holes")?;
        let (mut anders, mut gruen) = (0, 0);
        for (a, b) in nachher.px.chunks_exact(4).zip(vorher.px.chunks_exact(4)) {
            anders += usize::from((0..3).any(|k| (a[k] - b[k]).abs() > 1e-4));
            gruen += usize::from(b[1] > 1.5 * b[0]);
        }
        t.ok(anders * 200 <= nachher.px.len() / 4 && gruen > 800 && felder >= 48, &format!("the ground's light after its plants: {anders} of {} pixels differ, {gruen} show plants ({felder} squares)", nachher.px.len() / 4));
        t.res(l.s.set_plants(&[]), "set_plants")?;
    }
    t.res(l.s.set_ground_map(&l.r, Some(&m3)), "set_ground_map")?;
    // ---- refused; away again
    let bad = |r: Result<()>| u32::from(matches!(r, Err(GpuError::Invalid(_))));
    let mut n = 0;
    for (tiles, levels, kinds) in [(5, 5, 0), (4, 13, 0), (4, 5, 6)] {
        let mut f = m;
        (f.tiles, f.levels, f.kinds) = (tiles, levels, kinds);
        n += bad(l.s.set_ground_map(&l.r, Some(&f)));
    }
    n += bad(l.s.move_ground(5, [0; 2])) + bad(l.s.fade_ground_tile(7, [0; 2], 1.0));
    let falsch = tile(&m, 0, [0, 0], l.r.compressed_textures(), &grau, &nichts);
    n += bad(l.s.put_ground_tile(0, [0, 0], &falsch, true).map(|_| ()));
    t.ok(n == 6, &format!("tiles, levels, kinds out of range, a tile without its kinds are refused: {n} of 6"));
    t.res(l.s.set_ground_map(&l.r, None), "set_ground_map")?;
    feed(t, &mut l, &cam)?;
    let p = l.pic(t, "no map")?;
    t.ok(p.px == plain_pic.px && l.s.ground_map().is_none(), "without a map the picture from before, byte for byte");
    Some(())
}

/// the packed blocks as the GPU reads them
fn blocks(t: &mut T) {
    let w = |i: u64, k: u64| (((i * 0x9E37_79B9_7F4A_7C15 + k * 0xD1B5_4A32_D192_ED03) ^ (i * 77 + k) << 23) >> 40) as f32 / 16_777_216.0;
    let (mut c7, mut c4) = ([0.0f32; 2], 0.0f32);
    const N: u64 = 3000;
    for n in 0..N {
        // (two colours with something between them, a little noise: what ground looks like)
        let (a, b): ([f32; 3], [f32; 3]) = (core::array::from_fn(|k| 40.0 + 150.0 * w(n, k as u64)), core::array::from_fn(|k| 40.0 + 150.0 * w(n, 7 + k as u64)));
        let nah = if n % 3 == 0 { 0.06 } else { 0.4 };
        let p: [[u8; 4]; 16] = core::array::from_fn(|i| { let s = w(n * 16 + i as u64, 20) * nah; let mut q = [255u8; 4]; for k in 0..3 { q[k] = (a[k] + (b[k] - a[k]) * s + 3.0 * w(n * 16 + i as u64, 30 + k as u64)) as u8; } q });
        let v: [f32; 16] = core::array::from_fn(|i| 255.0 * (w(n, 50) * 0.9 + 0.1 * w(n * 16 + i as u64, 51)));
        let (b7, b4) = render3d::ground_blocks(&p, &v);
        let Some(q) = render3d::bc7_to_rgba(&b7, 4) else { t.ok(false, "a block of BC7 decodes"); return };
        for i in 0..16 {
            for k in 0..3 {
                let d = (q[4 * i + k] as f32 - p[i][k] as f32).abs();
                c7 = [c7[0] + d * d, c7[1].max(d)];
            }
            if q[4 * i + 3] < 254 {
                c7[1] = 255.0;
            }
        }
        // (BC4 by hand: the values between its two ends)
        let bits = u64::from_le_bytes(b4) >> 16;
        let (e0, e1) = (b4[0] as f32, b4[1] as f32);
        for (i, v) in v.iter().enumerate() {
            let x = (bits >> (3 * i)) & 7;
            let d = match x { 0 => e0, 1 => e1, x => (e0 * (8 - x) as f32 + e1 * (x - 1) as f32) / 7.0 };
            c4 = c4.max((d - v).abs() - (e0 - e1) / 13.9);
        }
    }
    let rms = physics::math::sqrt(c7[0] as f64 / (N * 48) as f64);
    t.ok(rms < 3.0 && c7[1] < 40.0 && c4 < 0.02, &format!("blocks of ground: BC7 {rms:.2} of 255 off (root of the mean square), at most {:.0}; BC4 never more than half a step", c7[1]));
}

pub fn region(t: &mut T) {
    blocks(t);
    on_levels(t, &mut |t, dev, level| {
        out(&format!(" {level}"));
        sheets(t, dev);
        holes(t, dev);
        ground(t, dev);
    });
}
