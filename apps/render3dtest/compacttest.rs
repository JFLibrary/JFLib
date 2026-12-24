// compacttest -- render3dtest --test compact (GAME2 L3, B8; docs/RENDER3D.md "Ecken in 16 Byte"): vertices in 16 bytes.
//
//   on the CPU      what CompactVertices makes comes back within its bounds, on every grid, mirrored alike, the axes exact; what does not
//                   fit is refused; center_uvs moves whole parts by whole numbers and changes no difference
//   pictures        a scene of every kind of list (opaque, MASK, blended, double-sided, mirrored, levels, 32-bit indices, shadows; straight
//                   into the target and by the passes in linear light with the anti-aliasing over time) in three forms: 32 bytes with the
//                   values the compact form has, 16 bytes, every second mesh 16 bytes.  The depth is the same bit for bit, the colour to a step
//   seams           a ball cut into pieces, each a mesh of its own with uv of its own: no hole at any seam, near and far; what a grid of
//                   its own per mesh would do, counted beside it
//   thin            a sticker 1 mm to 50 micrometres over a slanted wall covers it wholly, as with 32 bytes
//   pools           odd counts, growth, trim, removal in any order, places used again, levels over compact vertices, refusals

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Camera, CompactGrid, CompactVertices, Instance, Material, MeshData, MeshId, Renderer, Scene, Sun, Transform, center_uvs};

use crate::common::*;
use crate::compactscene::{Form, pack, scene_of, uneven};
use crate::cpu;
use crate::tests::{T, on_levels, read_depth, shot};

pub fn compact(t: &mut T) {
    bounds(t);
    parts(t);
    on_levels(t, &mut |t, dev, level| {
        let _ = pictures(t, dev, level);
        let _ = seams(t, dev, level);
        let _ = thin(t, dev, level);
        let _ = pools(t, dev, level);
    });
}

// ---------------------------------------------------------------- on the CPU

/// the angle between two directions in degrees (small ones: by the sine)
fn angle(a: [f32; 3], b: [f32; 3]) -> f64 {
    let (a, b) = (cpu::norm(a.map(|v| v as f64)), cpu::norm(b.map(|v| v as f64)));
    let c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    cpu::sqrt(c[0] * c[0] + c[1] * c[1] + c[2] * c[2]) * 180.0 / core::f64::consts::PI
}

fn bounds(t: &mut T) {
    let mut rng = Rng(2024);
    let n = 200_000;
    let nrm: Vec<[f32; 3]> = (0..n).map(|_| loop {
        let v = [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)];
        let l = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        if l > 1e-4 && l <= 1.0 {
            break cpu::norm(v).map(|x| x as f32);
        }
    }).collect();
    let mut worst = 0.0f64;
    for (reach, e) in [(8.0f64, 17), (16.0, 16), (32.0, 15), (64.0, 14)] {
        for (far, te) in [(1.0f64, 16), (2.0, 15), (4.0, 14), (8.0, 13)] {
            // (the coarsest places go with the two coarser steps of uv alone)
            let te = if e == 14 { te.min(14) } else { te };
            let (a, b) = (reach * 0.999, far * 0.999);
            let pos: Vec<[f32; 3]> = (0..n).map(|_| [rng.range(-a, a) as f32, rng.range(-a, a) as f32, rng.range(-a, a) as f32]).collect();
            let uv: Vec<[f32; 2]> = (0..n).map(|_| [rng.range(-b, b) as f32, rng.range(-b, b) as f32]).collect();
            let Some(grid) = CompactGrid::of(&pos) else {
                t.ok(false, &format!("a grid up to {reach}"));
                continue;
            };
            let Some(v) = CompactVertices::new(&pos, &nrm, &uv, grid) else {
                t.ok(false, &format!("vertices up to {reach}, uv up to {far}"));
                continue;
            };
            let (mut dp, mut dt, mut dn) = (0.0f64, 0.0f64, 0.0f64);
            for i in 0..n {
                let (p, q, s) = v.vertex(i);
                for c in 0..3 {
                    dp = dp.max((p[c] as f64 - pos[i][c] as f64).abs());
                }
                for c in 0..2 {
                    dt = dt.max((s[c] as f64 - uv[i][c] as f64).abs());
                }
                dn = dn.max(angle(q, nrm[i]));
            }
            worst = worst.max(dn);
            let (sp, st) = (1.0 / (1u64 << e) as f64, 1.0 / (1u64 << te) as f64);
            t.ok(grid.step() as f64 == sp && v.uv_step() as f64 == st && v.grid() == grid && dp <= sp * 0.500_001 && dt <= st * 0.500_001 && dn <= 0.0075,
                 &format!("up to {reach}, uv up to {far}: steps 2^-{e} and 2^-{te}, {n} vertices off by at most {:.2} micrometres an axis, {:.4} texels of 1024, {dn:.4} degrees",
                          dp * 1e6, dt * 1024.0));
        }
    }
    t.ok(worst > 0.006, &format!("(the normals' worst case was among them: {worst:.4} degrees)"));
    // the axes are exact, the corners of the map fold right, a mirror image has the mirrored values
    let g = CompactGrid::holding(5.0);
    let (Some(g), axes) = (g, [[1.0f32, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]]) else { return };
    let zero = [[0.0f32; 2]; 6];
    let back: Vec<[f32; 3]> = CompactVertices::new(&axes, &axes, &zero, g).map_or(Vec::new(), |v| (0..6).map(|i| v.vertex(i).1).collect());
    t.ok(back == axes, &format!("the six axes as normals come back exactly: {back:?}"));
    let some = &nrm[..5000];
    let at: Vec<[f32; 3]> = some.iter().map(|p| p.map(|v| v * 4.999)).collect();
    let uv0 = vec![[0.5f32; 2]; some.len()];
    let mirror = |v: &[[f32; 3]]| -> Vec<[f32; 3]> { v.iter().map(|p| [p[0], p[1], -p[2]]).collect() };
    let (a, b) = (CompactVertices::new(&at, some, &uv0, g), CompactVertices::new(&mirror(&at), &mirror(some), &uv0, g));
    let same = a.zip(b).is_some_and(|(a, b)| (0..a.len()).all(|i| {
        let ((p, n, _), (q, m, _)) = (a.vertex(i), b.vertex(i));
        p == [q[0], q[1], -q[2]] && angle(n, [m[0], m[1], -m[2]]) <= 0.009
    }));
    t.ok(same, "a mirror image: the same places mirrored, exactly");
    // what does not fit
    let (p, n, u) = ([[1.0f32, 2.0, 3.0]; 3], [[0.0f32, 1.0, 0.0]; 3], [[0.5f32; 2]; 3]);
    let no = |p: &[[f32; 3]], n: &[[f32; 3]], u: &[[f32; 2]]| CompactVertices::new(p, n, u, g).is_none();
    let with = |k: usize, v: f32| { let mut q = p; q[1][k] = v; q };
    let cases = [("a place beyond the grid", no(&with(0, 8.001), &n, &u)), ("a place that is not a number", no(&with(2, f32::NAN), &n, &u)), ("one without end", no(&with(1, f32::NEG_INFINITY), &n, &u)),
                 ("uv beyond 8", no(&p, &n, &[[0.5; 2], [0.0, -8.01], [0.0; 2]])), ("uv not a number", no(&p, &n, &[[0.5; 2], [f32::NAN, 0.0], [0.0; 2]])),
                 ("a normal of length 0", no(&p, &[n[0], [0.0; 3], n[0]], &u)), ("a normal of length 1.01", no(&p, &[n[0], [0.0, 1.01, 0.0], n[0]], &u)), ("a normal not a number", no(&p, &[n[0], [f32::NAN; 3], n[0]], &u)),
                 ("no vertices", no(&[], &[], &[])), ("too few normals", no(&p, &n[..2], &u)), ("the rest as it is", !no(&p, &n, &u))];
    for (what, right) in cases {
        t.ok(right, &format!("CompactVertices::new: {what}"));
    }
    let none = [CompactGrid::holding(64.1), CompactGrid::holding(f32::NAN), CompactGrid::of(&with(0, f32::INFINITY)), CompactGrid::of(&with(0, f32::NAN))];
    t.ok(none.iter().all(|g| g.is_none()) && CompactGrid::of(&[]).map(|g| g.step()) == Some(1.0 / 131_072.0), "CompactGrid: beyond 64 or not a number: none; no places: the finest");
}

/// center_uvs
fn parts(t: &mut T) {
    // three balls in one mesh far apart in uv, one of them joined to the next by a level's triangle
    let b = ball(8, 12);
    let n = b.pos.len() as u32;
    let mut uv: Vec<[f32; 2]> = Vec::new();
    let mut idx = Vec::new();
    for (k, at) in [[40.25f32, -17.5], [41.4, -17.3], [-103.3, 5.75]].into_iter().enumerate() {
        uv.extend(b.uv.iter().map(|t| [t[0] * 1.7 + at[0], t[1] * 0.9 + at[1]]));
        idx.extend(b.idx.iter().map(|i| i + k as u32 * n));
    }
    let before = uv.clone();
    let level = [5u32, n + 5, n + 6];
    center_uvs(&mut uv, &[&idx, &level]);
    let whole = before.iter().zip(&uv).all(|(a, b)| (0..2).all(|c| { let d = a[c] as f64 - b[c] as f64; d == cpu::floor(d) }));
    let move_of = |i: u32| [0, 1].map(|c| before[i as usize][c] as f64 - uv[i as usize][c] as f64);
    let one = |a: u32, b: u32| (a..b).all(|i| move_of(i) == move_of(a));
    let far = uv.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
    t.ok(whole && one(0, 2 * n) && one(2 * n, 3 * n) && move_of(0) != move_of(2 * n) && far <= 2.0,
         &format!("center_uvs: parts moved by whole numbers {:?} and {:?} (two joined by a level's triangle go together), at most {far} from 0", move_of(0), move_of(2 * n)));
    let mut odd = vec![[7.25f32, -3.0], [0.0, 1.0e9], [2.6, 0.5]];
    center_uvs(&mut odd, &[&[0, 1, 9]]);
    t.ok(odd == [[0.25, 0.0], [0.0, 1.0e9], [-0.4000001, -0.5]] || odd[0] == [0.25, 0.0] && odd[1] == [0.0, 1.0e9],
         &format!("center_uvs: indices out of range passed over, what is too large stays: {odd:?}"));
}

// ---------------------------------------------------------------- pictures

fn pictures(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    for linear in [false, true] {
        let what = if linear { "in linear light, over time" } else { "straight into the target" };
        let mut seen: Vec<Vec<(Vec<u8>, Vec<f32>)>> = Vec::new();
        let mut rooms = Vec::new();
        for form in [Form::Twin, Form::Compact, Form::Mixed, Form::Nudged] {
            let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
            let (mut s, ids) = t.res(scene_of(&mut r, form, linear), "the scene")?;
            let mut off = t.res(Off::new(dev, GALLERY_W, GALLERY_H, Format::Rgba8Unorm), "target")?;
            let mut frames = Vec::new();
            for f in 0..if linear { 6 } else { 1 } {
                // (what moves goes through the motion pass, which reads the same vertices)
                for (k, id) in ids.iter().enumerate().filter(|x| linear && x.0 % 5 == 0) {
                    let mut tr = t.res(s.transform(*id), "transform")?;
                    tr.pos[k / 5 % 3] += 0.05 * f as f64;
                    t.res(s.set_transform(*id, &tr), "set_transform")?;
                }
                let img = shot(t, dev, &mut off, &mut r, &mut s, what)?;
                frames.push((img, read_depth(t, dev, &off)?));
            }
            rooms.push(r.pool_use()[0].0);
            seen.push(frames);
        }
        for (form, name) in [(1, "16 bytes"), (2, "every second mesh")] {
            for (f, (a, b)) in seen[0].iter().zip(&seen[form]).enumerate() {
                let (n, m) = diff(&a.0, &b.0);
                // (the normal's last place: a root on the CPU, one on the GPU.  Where the light's edge runs through a pixel that decides which
                // side it is on, in linear light and over time by several steps: how much of it, the same scene with nudged normals says)
                let beyond = |x: &[u8]| a.0.chunks_exact(4).zip(x.chunks_exact(4)).filter(|(p, q)| (0..3).any(|k| p[k].abs_diff(q[k]) > 2)).count();
                let (some, few) = (beyond(&b.0), beyond(&seen[3][f].0));
                let deep = a.1.iter().zip(&b.1).filter(|(x, y)| x.to_bits() != y.to_bits()).count();
                let drawn = a.0.chunks_exact(4).filter(|p| p[0..3] != CLEAR8).count();
                t.ok(deep == 0 && n <= 600 && some <= 3 * few + 12 && (linear || m <= 2) && drawn > 30_000,
                     &format!("{level}: {name}, {what}, frame {f}: against 32 bytes with the same values {deep} depths differ, {n} pixels by at most {m}, {some} by more than 2 (normals off by their last place: {few}; {drawn} drawn)"));
            }
        }
        t.ok(rooms[1] * 2 >= rooms[0] && rooms[1] * 2 <= rooms[0] + 20 && rooms[2] < rooms[0] && rooms[2] > rooms[1],
             &format!("{level}: vertices of 32 bytes in the pool: {} full, {} compact, {} mixed", rooms[0], rooms[1], rooms[2]));
    }
    Some(())
}

// ---------------------------------------------------------------- seams and thin gaps

const SEAM: u32 = 512;

/// the pixels of a picture that show the clear colour though `whole` shows a surface there and on all sides
fn holes(whole: &[u8], got: &[u8]) -> (u32, u32) {
    let w = SEAM as usize;
    let clear = |img: &[u8], x: usize, y: usize| img[(y * w + x) * 4..][..3] == CLEAR8;
    let (mut inside, mut n) = (0, 0);
    for y in 1..w - 1 {
        for x in 1..w - 1 {
            if (0..9).all(|k| !clear(whole, x + k % 3 - 1, y + k / 3 - 1)) {
                inside += 1;
                n += clear(got, x, y) as u32;
            }
        }
    }
    (inside, n)
}

fn seams(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    // a hollow ball (a surface with nothing behind it but its other side, which is culled), stretched off every grid; its triangles dealt
    // out to seven meshes at random, so nearly every edge is a seam
    let whole = uneven(ball(96, 128), [3.4567, 3.2109, 3.6543], 1.0);
    let mut rng = Rng(77_123);
    let mut pieces: Vec<Geo> = (0..7).map(|_| Geo { pos: Vec::new(), nrm: Vec::new(), uv: Vec::new(), idx: Vec::new() }).collect();
    for tri in whole.idx.chunks_exact(3) {
        let k = rng.below(7) as usize;
        let g = &mut pieces[k];
        for &i in tri {
            g.idx.push(g.pos.len() as u32);
            g.pos.push(whole.pos[i as usize]);
            g.nrm.push(whole.nrm[i as usize]);
            // (uv of its own per piece: other steps in each)
            g.uv.push(whole.uv[i as usize].map(|v| v * (0.7 + k as f32)));
        }
    }
    let grid = CompactGrid::of(&whole.pos)?;
    // (one of the pieces stays at 32 bytes, its uv beyond the grids: its places on the grid all the same)
    for t in pieces[6].uv.iter_mut() {
        t[0] += 40.0;
    }
    let mut off = t.res(Off::new(dev, SEAM, SEAM, Format::Rgba8Unorm), "target")?;
    for (dist, what) in [(4.4, "near"), (9.0, "a few metres away"), (60.0, "far")] {
        let cam = Camera::look_at([0.3 * dist, 0.2 * dist, 0.93 * dist], [0.0; 3], [0.0, 1.0, 0.0], if dist > 20.0 { 0.14 } else { 0.9 }, 1.0, 0.05, f64::INFINITY);
        let mut draw = |t: &mut T, geos: &[Geo], how: u32| -> Option<Vec<u8>> {
            let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
            let mut s = t.res(Scene::new(&r), "Scene::new")?;
            let m = t.res(r.add_material(&Material { emissive: [1.0; 3], ..Material::color(1.0, 1.0, 1.0) }), "add_material")?;
            s.set_camera(&cam);
            for (k, g) in geos.iter().enumerate() {
                let (mesh, pos) = match how {
                    0 => (r.add_mesh(&g.data()), [0.0; 3]),
                    1 => (match CompactVertices::new(&g.pos, &g.nrm, &g.uv, grid) {
                        Some(v) => r.add_compact_mesh(&v, &g.idx),
                        None => r.add_mesh(&Geo { pos: g.pos.iter().map(|p| grid.nearest(*p)).collect(), ..g.clone() }.data()),
                    }, [0.0; 3]),
                    // (what this does not do: each mesh on a grid that begins at a corner of its own, a third of a millimetre wide)
                    _ => {
                        let (at, step) = ([0.000_11, -0.000_07, 0.000_13].map(|v| v * k as f32), 1.0 / 3072.0);
                        let round = |v: f32, a: f32| (cpu::floor(((v - a) / step) as f64 + 0.5) as f32) * step + a;
                        let own = Geo { pos: g.pos.iter().map(|p| [round(p[0], at[0]), round(p[1], at[1]), round(p[2], at[2])]).collect(), ..g.clone() };
                        (r.add_mesh(&own.data()), [0.0; 3])
                    }
                };
                let mesh = t.res(mesh, "a piece")?;
                t.res(s.add(Instance { mesh, material: m, transform: Transform::at(pos) }), "add")?;
            }
            shot(t, dev, &mut off, &mut r, &mut s, what)
        };
        let full = draw(t, core::slice::from_ref(&whole), 0)?;
        let (cut, compact, wrong) = (draw(t, &pieces, 0)?, draw(t, &pieces, 1)?, draw(t, &pieces, 2)?);
        t.ok((0..7).all(|k| CompactVertices::new(&pieces[k].pos, &pieces[k].nrm, &pieces[k].uv, grid).is_some() == (k < 6)), "(six of the pieces in 16 bytes, one in 32 on their grid)");
        let (inside, a) = holes(&full, &cut);
        let (b, c) = (holes(&full, &compact).1, holes(&full, &wrong).1);
        t.ok(inside > 40_000 && a == 0 && b == 0, &format!("{level}: a ball in 7 pieces, {what}: {b} holes at its seams in {inside} pixels (32 bytes {a}; a grid of its own per piece: {c})"));
    }
    Some(())
}

fn thin(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    // a wall 6 m wide, slanted off every axis, 5 m from the model's origin; on it a sticker of many triangles
    let turn = quat(cpu::norm([0.37, 0.81, -0.45]), 0.713);
    let spin = |p: [f64; 3]| -> [f64; 3] {
        let q = turn.map(|v| v as f64);
        let c = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let u = [q[0], q[1], q[2]];
        let k = c(u, p);
        let l = c(u, [k[0] + q[3] * p[0], k[1] + q[3] * p[1], k[2] + q[3] * p[2]]);
        [p[0] + 2.0 * l[0], p[1] + 2.0 * l[1], p[2] + 2.0 * l[2]]
    };
    let normal = spin([0.0, 0.0, 1.0]);
    let grid_of = |size: f64, cells: u32, over: f64| -> Geo {
        let mut g = Geo { pos: Vec::new(), nrm: Vec::new(), uv: Vec::new(), idx: Vec::new() };
        for j in 0..=cells {
            for i in 0..=cells {
                let (x, y) = ((i as f64 / cells as f64 - 0.5) * size, (j as f64 / cells as f64 - 0.5) * size);
                let p = spin([x + 0.377, y - 0.511, over]);
                g.pos.push([(p[0] + 1.234_5) as f32, (p[1] + 1.777_7) as f32, (p[2] - 2.345_6) as f32]);
                g.nrm.push(normal.map(|v| v as f32));
                g.uv.push([i as f32 / cells as f32, j as f32 / cells as f32]);
            }
        }
        for j in 0..cells {
            for i in 0..cells {
                let a = j * (cells + 1) + i;
                g.idx.extend_from_slice(&[a, a + 1, a + cells + 2, a, a + cells + 2, a + cells + 1]);
            }
        }
        g
    };
    let wall = grid_of(6.0, 3, 0.0);
    let mid = spin([0.377, -0.511, 0.0]);
    let mid = [mid[0] + 1.234_5, mid[1] + 1.777_7, mid[2] - 2.345_6];
    let mut off = t.res(Off::new(dev, SEAM, SEAM, Format::Rgba8Unorm), "target")?;
    for over in [0.001, 0.0003, 0.0001, 0.00005] {
        let sticker = grid_of(1.0, 37, over);
        let mut count = |t: &mut T, compact: bool, dist: f64| -> Option<u32> {
            let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
            let mut s = t.res(Scene::new(&r), "Scene::new")?;
            let side = spin([0.6, 0.35, 0.72]);
            s.set_camera(&Camera::look_at([mid[0] + side[0] * dist, mid[1] + side[1] * dist, mid[2] + side[2] * dist], mid, [0.0, 1.0, 0.0], 1.2 / dist, 1.0, 0.1, f64::INFINITY));
            let grid = CompactGrid::of(wall.pos.iter().chain(&sticker.pos))?;
            for (g, c) in [(&wall, [0.0f32, 0.0, 1.0]), (&sticker, [1.0, 0.0, 0.0])] {
                let mesh = if compact { pack(g, grid).and_then(|v| r.add_compact_mesh(&v, &g.idx)) } else { r.add_mesh(&g.data()) };
                let mesh = t.res(mesh, "a mesh")?;
                let m = t.res(r.add_material(&Material { emissive: c, ..Material::color(0.0, 0.0, 0.0) }), "add_material")?;
                t.res(s.add(Instance { mesh, material: m, transform: Transform::at([0.0; 3]) }), "add")?;
            }
            let img = shot(t, dev, &mut off, &mut r, &mut s, "a sticker")?;
            Some(img.chunks_exact(4).filter(|p| p[0] > 128).count() as u32)
        };
        for dist in [1.5, 12.0] {
            let (a, b) = (count(t, false, dist)?, count(t, true, dist)?);
            t.ok(a > 20_000 && a.abs_diff(b) * 1000 <= a, &format!("{level}: a sticker {} micrometres over a wall, {dist} m away: {b} pixels of it, {a} with 32 bytes", (over * 1e6) as u32));
        }
    }
    Some(())
}

// ---------------------------------------------------------------- the pools

fn pools(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let g = uneven(ball(6, 9), [1.1, 0.9, 1.3], 1.0);
    let v = t.res(pack(&g, CompactGrid::of(&g.pos)?), "pack")?;
    let odd = uneven(prism(5, 0.7), [1.0; 3], 1.0);
    let cut = Geo { pos: odd.pos[..49].to_vec(), nrm: odd.nrm[..49].to_vec(), uv: odd.uv[..49].to_vec(), idx: odd.idx.chunks_exact(3).filter(|x| x.iter().all(|&i| i < 49)).flatten().copied().collect() };
    let w = t.res(pack(&cut, CompactGrid::of(&cut.pos)?), "pack")?;
    // a full mesh, one of an even and one of an odd number of vertices, a full one behind them
    let a = t.res(r.add_mesh(&g.data()), "add_mesh")?;
    let b = t.res(r.add_compact_mesh(&v, &g.idx), "add_compact_mesh")?;
    let c = t.res(r.add_compact_mesh(&w, &cut.idx), "add_compact_mesh")?;
    let d = t.res(r.add_mesh(&g.data()), "add_mesh")?;
    let n = g.pos.len() as u32;
    let at = |r: &Renderer, m: MeshId| r.mesh_info(m).map_or(0, |i| i.base_vertex);
    t.ok(!r.is_compact(a) && r.is_compact(b) && r.is_compact(c) && !r.is_compact(d) && at(&r, b) & 0xfff_ffff == 2 * n && at(&r, c) & 0xfff_ffff == 2 * (n + n / 2) && at(&r, d) == n + n / 2 + 25
             && r.pool_use()[0].0 == 2 * n + n / 2 + 25,
         &format!("{level}: {n} full, {n} compact, 49 compact, {n} full vertices: {} of 32 bytes; the base vertices {:#x} {:#x} {:#x} {:#x}", r.pool_use()[0].0, at(&r, a), at(&r, b), at(&r, c), at(&r, d)));
    let (i, k) = (r.mesh_info(a)?, r.mesh_info(b)?);
    t.ok(i.center == k.center && i.radius == k.radius && i.vertices == k.vertices && i.indices == k.indices && i.wide == k.wide, &format!("{level}: the same sphere and counts in either form"));
    // refusals
    let bad = |x: Result<MeshId>| matches!(x, Err(GpuError::Invalid(_)));
    t.ok(bad(r.add_compact_mesh(&v, &[])) && bad(r.add_compact_mesh(&v, &[0, 1])) && bad(r.add_compact_mesh(&v, &[0, 1, n])), &format!("{level}: indices none, not in threes, out of range: Invalid"));
    // a level over compact vertices: the vertices stay until the last one goes, then their place is used again, by either form
    let half: Vec<u32> = g.idx[..g.idx.len() / 6 * 3].to_vec();
    let lv = t.res(r.add_mesh_level(b, &MeshData { indices: &half, ..g.data() }), "add_mesh_level")?;
    t.ok(r.is_compact(lv) && at(&r, lv) == at(&r, b), &format!("{level}: a level over compact vertices is one"));
    let place = at(&r, b) & 0xfff_ffff;
    t.res(r.remove_mesh(b), "remove_mesh")?;
    t.res(dev.wait_idle(), "wait_idle")?;
    let probe = t.res(r.add_compact_mesh(&v, &g.idx), "add_compact_mesh")?;
    let first = at(&r, probe) & 0xfff_ffff;
    t.res(r.remove_mesh(probe), "remove_mesh")?;
    t.res(r.remove_mesh(lv), "remove_mesh")?;
    t.res(dev.wait_idle(), "wait_idle")?;
    let again = t.res(r.add_mesh(&MeshData { positions: &g.pos[..n as usize / 2], normals: &g.nrm[..n as usize / 2], uvs: &g.uv[..n as usize / 2], indices: &[0, 1, 2] }), "add_mesh")?;
    t.ok(first != place && at(&r, again) * 2 == place, &format!("{level}: their place comes free with the level ({place}): not before ({first}), then for {} full vertices ({})", n / 2, at(&r, again)));
    // growing and shrinking keep what is there: the picture before, after 200 more meshes, after they went and a trim
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    let m = t.res(r.add_material(&Material { roughness: 0.5, ..Material::color(0.9, 0.6, 0.3) }), "add_material")?;
    s.set_camera(&Camera::look_at([1.0, 2.0, 9.0], [0.0; 3], [0.0, 1.0, 0.0], 0.9, 1.0, 0.1, f64::INFINITY));
    s.set_sun(&Sun::DEFAULT);
    for (k, mesh) in [a, c, d].into_iter().enumerate() {
        t.res(s.add(Instance { mesh, material: m, transform: Transform::at([k as f64 * 2.6 - 2.6, 0.0, 0.0]) }), "add")?;
    }
    let mut off = t.res(Off::new(dev, 256, 256, Format::Rgba8Unorm), "target")?;
    let one = shot(t, dev, &mut off, &mut r, &mut s, "before")?;
    let big = uneven(ball(40, 50), [1.0; 3], 1.0);
    let bv = t.res(pack(&big, CompactGrid::of(&big.pos)?), "pack")?;
    let before = r.pool_use()[0];
    let mut more = Vec::new();
    for k in 0..200 {
        more.push(t.res(if k % 3 == 0 { r.add_mesh(&big.data()) } else { r.add_compact_mesh(&bv, &big.idx) }, "one more")?);
    }
    let grown = r.pool_use()[0];
    let two = shot(t, dev, &mut off, &mut r, &mut s, "grown")?;
    for k in 0..more.len() {
        t.res(r.remove_mesh(more[k * 77 % 200]), "remove_mesh")?;
    }
    t.res(dev.wait_idle(), "wait_idle")?;
    t.res(r.add_mesh(&plate().data()), "add_mesh")?;
    t.res(r.trim_to(16, 16, 16), "trim_to")?;
    let small = r.pool_use()[0];
    let three = shot(t, dev, &mut off, &mut r, &mut s, "trimmed")?;
    let drawn = one.chunks_exact(4).filter(|p| p[0..3] != CLEAR8).count();
    t.ok(diff(&one, &two).0 == 0 && diff(&one, &three).0 == 0 && drawn > 5000 && grown.1 > before.1 && small.1 < grown.1 && small.0 - small.2 == before.0 - before.2 + 4,
         &format!("{level}: the same picture ({drawn} pixels drawn) with the pool at {before:?}, grown to {grown:?} by 200 meshes, trimmed to {small:?} after they went"));
    Some(())
}
