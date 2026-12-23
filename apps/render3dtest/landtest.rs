// landtest -- (GAME2, the region) what a land of many kilometres asks of render3d: waters as sheets one within the other (Scene::set_water_sheet),
// a terrain that is left out where other meshes stand in for it (Scene::set_terrain_cut); docs/RENDER3D.md "Wasserblätter", "Schnitt im Gelände".
//
//   sheets     two sheets that meet show the picture of one map; sent up in pieces the old picture stays until all of the new one is there;
//              taken away again the picture from before; what is refused
//   cut        hidden squares show what is behind the terrain, a kept rectangle and all outside the terrain as it was, a box is open; without a
//              cut the picture from before byte for byte; what is refused

use alloc::format;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Camera, Instance, Sun, TerrainCut, TerrainDesc, TerrainHole, TerrainLayer, Transform, Water, WaterCell, WaterDetail, WaterKind, WaterSheet, WATER_SHEETS};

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

fn cut(t: &mut T, dev: &Device) -> Option<()> {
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
    let orte: Vec<[f64; 2]> = (0..W * H).map(|i| { let r = ray(&cam, W, H, i % W, i / W); let s = -60.0 / r[1]; [2.0 + r[0] * s, 1.0 + r[2] * s] }).collect();
    let gleich = |a: &Pic, b: &Pic, i: usize| a.px[4 * i..4 * i + 3] == b.px[4 * i..4 * i + 3];
    let whole = TerrainCut { corner: [-512.0, -512.0], edge: 64.0, size: [16, 16], hidden: vec![true; 256], keep: Vec::new(), holes: Vec::new() };
    t.res(l.s.set_terrain_cut(Some(&whole)), "set_terrain_cut")?;
    let p = l.pic(t, "all hidden")?;
    t.ok((0..orte.len()).all(|i| gleich(&p, &behind, i) && !gleich(&all, &behind, i)), "every square hidden: nothing of the terrain is left");
    // ---- one half hidden by its squares, a rectangle kept in it
    let half = TerrainCut { hidden: (0..256).map(|i| i % 16 < 8).collect(), keep: vec![[-20.0, -10.0, -8.0, 12.0]], ..whole.clone() };
    t.res(l.s.set_terrain_cut(Some(&half)), "set_terrain_cut")?;
    let p = l.pic(t, "a half hidden")?;
    let (mut n, mut wrong) = ([0u32; 2], 0u32);
    for (i, o) in orte.iter().enumerate() {
        let weit = |v: f64, k: f64| (v - k).abs() > 2.6;
        let innen = |r: f64| o[0] > -20.0 + r && o[0] < -8.0 - r && o[1] > -10.0 + r && o[1] < 12.0 - r;
        let klar = weit(o[0], 0.0) && (innen(2.6) || !innen(-2.6));
        if klar {
            let da = o[0] > 0.0 || innen(0.0);
            n[usize::from(da)] += 1;
            wrong += u32::from(!gleich(&p, if da { &all } else { &behind }, i));
        }
    }
    t.ok(wrong == 0 && n[0] > 1500 && n[1] > 4000, &format!("hidden to the west, a rectangle kept there: {} pixels without, {} with the terrain, {wrong} wrong", n[0], n[1]));
    // ---- an open box, turned by 30 degrees
    let hole = TerrainHole { middle: [10.0, 0.0, 5.0], axes: [[0.8660254037844387, 0.0, 0.5], [0.0, 1.0, 0.0], [-0.5, 0.0, 0.8660254037844387]], half: [12.0, 3.0, 6.0] };
    let open = TerrainCut { hidden: vec![false; 256], keep: Vec::new(), holes: vec![hole], ..whole.clone() };
    t.res(l.s.set_terrain_cut(Some(&open)), "set_terrain_cut")?;
    let p = l.pic(t, "an open box")?;
    let (mut n, mut wrong) = ([0u32; 2], 0u32);
    for (i, o) in orte.iter().enumerate() {
        let d = [o[0] - 10.0, o[1] - 5.0];
        let (a, b) = ((d[0] * hole.axes[0][0] + d[1] * hole.axes[0][2]).abs(), (d[0] * hole.axes[2][0] + d[1] * hole.axes[2][2]).abs());
        let (drin, aus) = (a < 12.0 - 2.0 && b < 6.0 - 2.0, a > 12.0 + 2.0 || b > 6.0 + 2.0);
        if drin || aus {
            n[usize::from(aus)] += 1;
            wrong += u32::from(!gleich(&p, if aus { &all } else { &behind }, i));
        }
    }
    t.ok(wrong == 0 && n[0] > 200 && n[1] > 6000, &format!("a box of 24 x 12 m is open: {} pixels in it, {} beside it, {wrong} wrong", n[0], n[1]));
    // ---- away again; refused
    t.res(l.s.set_terrain_cut(None), "set_terrain_cut")?;
    let p = l.pic(t, "no cut")?;
    t.ok(p.px == all.px, "without a cut the picture from before, byte for byte");
    let bad = [TerrainCut { hidden: vec![true; 255], ..whole.clone() }, TerrainCut { holes: vec![hole; 9], ..open.clone() }, TerrainCut { keep: vec![[0.0; 4]; 3], ..whole.clone() }, TerrainCut { edge: 0.0, ..whole.clone() }];
    let n = bad.iter().filter(|c| matches!(l.s.set_terrain_cut(Some(c)), Err(GpuError::Invalid(_)))).count();
    let ohne = matches!(none.s.set_terrain_cut(Some(&whole)), Err(GpuError::Invalid(_)));
    t.ok(n == bad.len() && ohne, &format!("cuts out of range are refused: {n} of {}; a scene without a terrain refuses any", bad.len()));
    Some(())
}

pub fn region(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        out(&format!(" {level}"));
        sheets(t, dev);
        cut(t, dev);
    });
}
