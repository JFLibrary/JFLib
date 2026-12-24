// temporaltest -- (GAME2 wave 5) the anti-aliasing over time, the textures' filter and the normals' spread (lib/render3d
// temporal.rs, look.rs, texture.rs; docs/RENDER3D.md "Zeitliche Kantenglättung"), against the mean of many pictures shifted by
// parts of a pixel (Scene::set_subpixel: what a pixel's square really holds):
//   temporal   a still picture of thin bars and a textured floor settles to the mean of 64 samples a pixel (nearer than FXAA
//              and than no anti-aliasing); while the camera walks, what its error changes from frame to frame (the flicker) is
//              at most 0.6 of FXAA's, and standing still the bars do not shimmer; a box that crosses the picture leaves nothing behind and stays as sharp as a still one
//              (and without its motion it does not: the test can tell); a swinging wire stays whole and single;
//              the view swinging round someone near by several degrees a frame (2026-12-23: every outline fell into stairs, all of the picture did
//              with few frames a second) shows edges as smooth as FXAA's, and the clouds' edges no pattern of dots;
//              running past open ground and thickets the picture is as right and as calm as FXAA's (2026-12-23: the ground flickered 2.7 times as
//              much, what was seen between blades was of another place);
//              thin bars stay while the view turns by several pixels a frame (2026-12-22: they came and went, all that moved on the screen
//              was taken for uncovered); the sky that a near post uncovers is clean; what breathes (some hundredths of a pixel a frame) has a
//              calm outline, and what it uncovers as the eye goes by it is as clean as behind what stands still; a posed figure likewise, with its joints; a viewmodel that kicks
//              (a weapon in automatic fire) is solid, and what it uncovers is clean, as it kicks and as the view turns behind it; a cut starts
//              anew; another scene in between, a lost frame and another size do not mix histories; what the API refuses
//   filter     a floor seen at a slant: with 8 samples along it the stripes far away keep their contrast as the mean of many
//              samples has it; a normal map's far levels reflect as much of the sun as its near ones with set_normal_spread
// On Voll and Basis.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Air, Antialias, Camera, CloudBody, Clouds, Instance, InstanceId, Material, Renderer, Sampling, Scene, SkyLight, Sun, Temporal, TextureData, TextureRef, Tonemap, Transform, Viewmodel};

use crate::common::*;
use crate::cpu;
use crate::skinlimb;
use crate::tests::{T, on_levels, shot};

const W: u32 = 320;
const H: u32 = 180;

fn grey(p: &[u8]) -> f64 {
    0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64
}

fn greys(img: &[u8]) -> Vec<f64> {
    img.chunks_exact(4).map(grey).collect()
}

/// the mean of the absolute differences (steps of 255) over the pixels `keep` says
fn off_by(a: &[f64], b: &[f64], keep: &dyn Fn(usize) -> bool) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for i in 0..a.len() {
        if keep(i) {
            s += (a[i] - b[i]).abs();
            n += 1.0;
        }
    }
    s / f64::max(n, 1.0)
}

struct World {
    r: Renderer,
    s: Scene,
    off: Off,
    cube: render3d::MeshId,
    red: render3d::MaterialId,
}

/// a floor of noise, thin bars before a light sky, a sun and a sky light
fn world(t: &mut T, dev: &Device) -> Option<World> {
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    t.res(r.set_size(W, H), "set_size")?;
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    let off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
    let tex = t.res(r.add_texture(&TextureData { width: 64, height: 64, rgba: &noise_rgba(64, 64, 5), srgb: false, nearest: false }), "texture")?;
    let floor = t.res(r.add_material(&Material::textured(TextureRef { texture: tex, sampling: Sampling::LINEAR })), "material")?;
    let dark = t.res(r.add_material(&Material::color(0.02, 0.02, 0.03)), "material")?;
    let red = t.res(r.add_material(&Material::color(0.8, 0.1, 0.05)), "material")?;
    let cube = t.res(r.add_mesh(&cube().data()), "mesh")?;
    let mut uv = plate();
    for q in uv.uv.iter_mut() {
        *q = [q[0] * 10.0, q[1] * 10.0];
    }
    let plate = t.res(r.add_mesh(&uv.data()), "mesh")?;
    // (the plate faces +z: laid down, 40 m a side)
    let down = quat([1.0, 0.0, 0.0], -core::f64::consts::FRAC_PI_2);
    t.res(s.add(Instance { mesh: plate, material: floor, transform: Transform { pos: [0.0, 0.0, -10.0], rot: down, scale: [20.0, 20.0, 1.0] } }), "floor")?;
    for k in 0..9 {
        let x = k as f64 * 0.7 - 2.8;
        // posts of 2 cm, and bars across them a little askew
        t.res(s.add(Instance { mesh: cube, material: dark, transform: Transform { pos: [x, 1.2, -6.0 - k as f64], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01, 1.2, 0.01] } }), "post")?;
        t.res(s.add(Instance { mesh: cube, material: dark, transform: Transform { pos: [0.0, 1.4 + 0.14 * k as f64, -8.0], rot: quat([0.0, 0.0, 1.0], 0.06 * (k as f64 - 4.0)), scale: [4.0, 0.008, 0.008] } }), "bar")?;
    }
    s.set_camera(&eye(0.0));
    s.set_sun(&Sun { direction: [0.4, 0.8, 0.5], color: [1.5; 3], ambient: [0.0; 3] });
    t.res(s.set_sky_light(Some(&SkyLight::new([0.3, 0.35, 0.4], [0.1; 3]))), "sky light")?;
    s.set_tonemap(Tonemap::None);
    Some(World { r, s, off, cube, red })
}

fn eye(z: f64) -> Camera {
    Camera::look_at([0.1, 1.6, 1.0 - z], [0.0, 1.5, -10.0 - z], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.05, f64::INFINITY)
}

/// the mean of n x n pictures shifted over the pixel
fn mean(t: &mut T, dev: &Device, w: &mut World, n: u32) -> Option<Vec<f64>> {
    let aa = w.s.antialias();
    w.s.set_antialias(Antialias::None);
    let mut sum = vec![0.0; (W * H) as usize];
    for k in 0..n * n {
        let p = [((k % n) as f64 + 0.5) / n as f64 - 0.5, ((k / n) as f64 + 0.5) / n as f64 - 0.5];
        w.s.set_subpixel(Some(p));
        let img = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "a shifted picture")?;
        for (a, b) in sum.iter_mut().zip(greys(&img)) {
            *a += b / (n * n) as f64;
        }
    }
    w.s.set_subpixel(None);
    w.s.set_antialias(aa);
    Some(sum)
}

fn plain(sharpness: f32) -> Temporal {
    let mut p = Temporal::new();
    p.sharpness = sharpness;
    p.mip_bias = 0.0;
    p.mip_moving = 0.0;
    // (the reference is the mean of each pixel's square)
    p.filter = 50.0;
    p
}

pub fn temporal(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        // (--part swinging,clouds: only these)
        let part = plat::arg_value("--part");
        type Part = fn(&mut T, &Device, &str);
        let parts: [(&str, Part); 12] = [("still", still_and_walk), ("turning", turning), ("swinging", swinging), ("clouds", clouds_turn), ("thicket", thicket), ("moving", moving),
                                         ("passing", passing), ("breathing", breathing), ("arms", arms), ("wire", wire), ("posed", posed), ("histories", histories)];
        for (_, f) in parts.iter().filter(|p| part.as_ref().is_none_or(|q| q.split(',').any(|n| n == p.0))) {
            f(t, dev, level);
        }
    });
}

fn still_and_walk(t: &mut T, dev: &Device, level: &str) {
    let Some(mut w) = world(t, dev) else { return };
    let Some(want) = mean(t, dev, &mut w, 8) else { return };
    let all = |_: usize| true;
    let Some(none) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "none") else { return };
    w.s.set_antialias(Antialias::Fxaa);
    let Some(fxaa) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "fxaa") else { return };
    w.s.set_antialias(Antialias::Temporal);
    t.res(w.s.set_temporal(&plain(0.0)), "set_temporal");
    let mut img = Vec::new();
    for _ in 0..64 {
        let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "temporal") else { return };
        img = i;
    }
    t.ok(w.s.look_path() == 2, &format!("{level}: drawn in linear light (path {})", w.s.look_path()));
    let (e0, e1, e2) = (off_by(&greys(&none), &want, &all), off_by(&greys(&fxaa), &want, &all), off_by(&greys(&img), &want, &all));
    // (bars a third of a pixel wide: the colours around a pixel hold them in some frames only)
    t.ok(e2 < 0.65 * e1 && e2 < 0.65 * e0, &format!("{level}: still, 64 frames: {e2:.3} steps from the mean of 64 samples (none {e0:.3}, FXAA {e1:.3}; at most 0.65 of either)"));
    // and it stands: what a pixel changes over a turn of the samples
    let (mut lo, mut hi) = (greys(&img), greys(&img));
    for _ in 0..16 {
        let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "temporal") else { return };
        for (k, g) in greys(&i).into_iter().enumerate() {
            (lo[k], hi[k]) = (lo[k].min(g), hi[k].max(g));
        }
        img = i;
    }
    let moved = lo.iter().zip(&hi).map(|(a, b)| b - a).sum::<f64>() / lo.len() as f64;
    let much = lo.iter().zip(&hi).filter(|(a, b)| *b - *a > 16.0).count();
    t.ok(moved < 1.5 && much < lo.len() / 250, &format!("{level}: still: a pixel moves by {moved:.3} steps over 16 frames, {much} by more than 16"));
    // sharpened it is farther from the soft mean, but not by much
    t.res(w.s.set_temporal(&plain(1.0)), "set_temporal");
    let Some(sharp) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "sharpened") else { return };
    let e3 = off_by(&greys(&sharp), &want, &all);
    let (n, _) = diff(&sharp, &img);
    t.ok(n > 1000 && e3 < 4.0 * e0, &format!("{level}: the sharpening changes {n} pixels, {e3:.3} steps from the mean"));
    // walking: 2 cm a frame
    let steps = 10usize;
    let mut refs = Vec::new();
    for k in 0..steps {
        w.s.set_camera(&eye(0.02 * k as f64));
        let Some(m) = mean(t, dev, &mut w, 5) else { return };
        refs.push(m);
    }
    let mut flicker = Vec::new();
    for aa in [Antialias::Fxaa, Antialias::Temporal] {
        w.s.set_antialias(aa);
        t.res(w.s.set_temporal(&plain(0.0)), "set_temporal");
        w.s.set_temporal_cut();
        let mut errs: Vec<Vec<f64>> = Vec::new();
        for k in -24i32..steps as i32 {
            w.s.set_camera(&eye(0.02 * k as f64));
            let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "walking") else { return };
            if k >= 0 {
                errs.push(greys(&i).iter().zip(&refs[k as usize]).map(|(a, b)| a - b).collect());
            }
        }
        // (the mean over 9 x 9 pixels: a picture that is only softer has the same light there as its reference, wherever its things
        // have moved to; one that misses a bar in one frame and has it in the next has not)
        let errs: Vec<Vec<f64>> = errs.iter().map(|e| means(e, 4)).collect();
        let mut f = 0.0;
        for k in 2..steps {
            f += (0..errs[0].len()).map(|i| (errs[k - 2][i] - 2.0 * errs[k - 1][i] + errs[k][i]).abs()).sum::<f64>() * 0.5;
        }
        flicker.push(f / (steps - 2) as f64 / errs[0].len() as f64);
    }
    t.ok(flicker[1] < 0.6 * flicker[0], &format!("{level}: walking, the flicker beside the mean of 25 samples: {:.3} steps, FXAA {:.3} (at most 0.6 of it)", flicker[1], flicker[0]));
}

/// the view turns by five pixels a frame, by a part of a pixel more or less each time as a hand's does: bars a third of a pixel wide are
/// there in every picture, though each picture's samples miss half of them
fn turning(t: &mut T, dev: &Device, level: &str) {
    let Some(mut w) = world(t, dev) else { return };
    let look = |k: i32| {
        let a = 0.0303 * k as f64 + 0.0011 * (k * 7 % 5) as f64;
        let (x, z) = (a - 0.5 * a * a * a / 3.0, 1.0 - 0.5 * a * a);
        Camera::look_at([0.1, 1.6, 1.0], [0.1 + 10.0 * x, 1.7, 1.0 - 10.0 * z], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.05, f64::INFINITY)
    };
    let steps = 10usize;
    let mut refs = Vec::new();
    for k in 0..steps {
        w.s.set_camera(&look(k as i32 - 5));
        let Some(m) = mean(t, dev, &mut w, 5) else { return };
        refs.push(m);
    }
    // the bars' dark, summed up over the columns of a stretch of the picture above the floor: how much of the reference's is there
    let part = |g: &[f64]| (0..H as usize / 2 - 4).flat_map(|y| (60..W as usize - 60).map(move |x| y * W as usize + x)).map(|i| g[i]).collect::<Vec<f64>>();
    let mut ways = Vec::new();
    for aa in [Antialias::Fxaa, Antialias::Temporal] {
        w.s.set_antialias(aa);
        t.res(w.s.set_temporal(&plain(0.0)), "set_temporal");
        w.s.set_temporal_cut();
        let mut errs: Vec<Vec<f64>> = Vec::new();
        for k in -16i32..steps as i32 {
            w.s.set_camera(&look(k - 5));
            let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "turning") else { return };
            if k >= 0 {
                errs.push(means(&greys(&i).iter().zip(&refs[k as usize]).map(|(a, b)| a - b).collect::<Vec<f64>>(), 2));
            }
        }
        let n = part(&errs[0]).len() as f64;
        ways.push(errs.iter().map(|e| part(e).iter().map(|v| v.abs()).sum::<f64>() / n).sum::<f64>() / steps as f64);
    }
    t.ok(ways[1] < 0.7 * ways[0], &format!("{level}: turning, thin bars {:.3} steps from the mean of 25 samples in squares of 5 pixels, FXAA {:.3} (at most 0.7 of it; 0.79 when all that moves on the screen counted as uncovered)", ways[1], ways[0]));
}

/// (2026-12-23) the view swings round someone who stands near, four degrees a picture and more, as a quick turn of the mouse does at 40 pictures a
/// second: he stays in the middle, everything behind him goes by.  Most pixels at an outline have no history of use then; they showed the one place
/// of their square that the frame's shift hit, stairs along every edge.  Held against the mean of 25 samples a pixel, where a single sample is wrong
fn swinging(t: &mut T, dev: &Device, level: &str) {
    let Some(mut w) = world(t, dev) else { return };
    // someone: a trunk, a head, two arms askew; trees farther off
    let q = |a: f64| quat([0.0, 0.0, 1.0], a);
    let mut parts = vec![([0.0, 1.0, -2.0], q(0.03), [0.22, 0.42, 0.14]), ([0.0, 1.62, -2.0], q(0.2), [0.11, 0.14, 0.11]), ([-0.32, 1.02, -2.0], q(-0.16), [0.06, 0.36, 0.06]), ([0.32, 1.02, -2.0], q(0.21), [0.06, 0.36, 0.06])];
    for k in 0..14 {
        let a = 0.45 * k as f64;
        parts.push(([14.0 * cpu::sincos(a).0, 2.0, -2.0 - 14.0 * cpu::sincos(a).1], q(0.05 * (k % 5) as f64 - 0.1), [0.5 + 0.1 * (k % 3) as f32, 2.0, 0.3]));
    }
    for (pos, rot, scale) in parts {
        if t.res(w.s.add(Instance { mesh: w.cube, material: w.red, transform: Transform { pos, rot, scale } }), "a part").is_none() {
            return;
        }
    }
    let round = |k: i32| {
        let a = 0.075 * k as f64 + 0.004 * (k * 7 % 5) as f64;
        Camera::look_at([3.0 * cpu::sincos(a).0, 1.7, -2.0 + 3.0 * cpu::sincos(a).1], [0.0, 1.45, -2.0], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.05, f64::INFINITY)
    };
    let steps = 6usize;
    let (mut refs, mut edges) = (Vec::new(), Vec::new());
    for k in 0..steps {
        w.s.set_camera(&round(k as i32 - 3));
        let Some(m) = mean(t, dev, &mut w, 5) else { return };
        w.s.set_antialias(Antialias::None);
        let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "a single sample") else { return };
        // (above the floor's horizon and on whoever stands there: the floor's noise is no outline)
        edges.push(greys(&i).iter().zip(&m).map(|(a, b)| (a - b).abs() > 12.0).collect::<Vec<bool>>());
        refs.push(m);
    }
    let shots = plat::arg_value("--thicket-shots").filter(|_| level == "Voll");
    let (mut wrong, mut gones) = (Vec::new(), Vec::new());
    for (name, aa) in [("none", Antialias::None), ("fxaa", Antialias::Fxaa), ("game", Antialias::Temporal)] {
        w.s.set_antialias(aa);
        t.res(w.s.set_temporal(&Temporal::new()), "set_temporal");
        w.s.set_temporal_cut();
        let (mut sum, mut left) = (0.0, 0usize);
        for k in -16i32..steps as i32 {
            w.s.set_camera(&round(k - 3));
            let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "swinging") else { return };
            if let Some(d) = shots.as_ref().filter(|_| k == 3) {
                t.ok(plat::write_file(&format!("{d}/swing_{name}.png"), &crate::looktest::png(&i, W, H)), "write");
            }
            if k >= 0 {
                let (g, r) = (greys(&i), &refs[k as usize]);
                sum += off_by(&g, r, &|n| edges[k as usize][n]);
                // what is seen where nothing like it is
                {
                    let gone = |n: usize| {
                        let (x, y, w) = (n % W as usize, n / W as usize, W as usize);
                        if x == 0 || x + 1 == w || y == 0 || y >= H as usize / 2 {
                            return false;
                        }
                        // (a thin bar half a pixel aside is there: the pixels around it in the reference)
                        let around = || (0..9).map(|q| r[(y + q / 3 - 1) * w + x + q % 3 - 1]);
                        g[n] > around().fold(0.0, f64::max) + 8.0 || g[n] < around().fold(255.0, f64::min) - 8.0
                    };
                    left += (0..g.len()).filter(|&n| gone(n)).count();
                    if let Some(d) = shots.as_ref().filter(|_| k == 3 && aa == Antialias::Temporal) {
                        let px: Vec<u8> = (0..g.len()).flat_map(|n| if gone(n) { [255, 0, 0, 255] } else { [r[n] as u8, r[n] as u8, r[n] as u8, 255] }).collect();
                        t.ok(plat::write_file(&format!("{d}/swing_gone.png"), &crate::looktest::png(&px, W, H)), "write");
                    }
                }
            }
        }
        wrong.push(sum / steps as f64);
        gones.push(left);
    }
    t.ok(wrong[2] < 1.1 * wrong[1], &format!("{level}: the view swings round someone, the outlines {:.2} steps from the mean of 25 samples, FXAA {:.2} (at most 1.1 of it), without anti-aliasing {:.2}", wrong[2], wrong[1], wrong[0]));
    t.ok(gones[2] as f64 <= 1.2 * gones[1] as f64, &format!("{level}: the view swings round someone, {} pixels of {steps} pictures show what is nowhere near, FXAA {} (at most 1.2 times as many), without anti-aliasing {}", gones[2], gones[1], gones[0]));
}

/// (2026-12-23) the sky while the view turns by four degrees a picture: the clouds as smooth as those of who looks at them for a while.  Each pixel
/// had noise of its own for its steps through them, for the frames to average: turning, their edges were a pattern of dots
const DOTS: f64 = 1.0;

fn clouds_turn(t: &mut T, dev: &Device, level: &str) {
    // (and those with a body, which have a mean over time of their own: air_body.rs)
    for (name, body) in [("the clouds", None), ("clouds with a body", Some(CloudBody::new()))] {
        clouds_turned(t, dev, level, name, body);
    }
    clouds_flown(t, dev, level);
}

/// one flies past clouds with a body, 5 m a picture (as a jet does) and 20 m (the free camera): they lie where they lie for who stands there.
/// Their mean over time once went by the light within them instead of by their skin: they came a picture late
const FLOWN: f64 = 3.2;

fn clouds_flown(t: &mut T, dev: &Device, level: &str) {
    for speed in [5.0, 20.0] {
        let Some(mut w) = world(t, dev) else { return };
        let mut a = Air::new([3.0, 2.9, 2.7]);
        let mut c = Clouds::new(0.6);
        (c.height, c.thickness, c.body) = (1300.0, 1400.0, Some(CloudBody::new()));
        a.clouds = Some(c);
        if t.res(w.s.set_air(Some(&a)), "set_air").is_none() {
            return;
        }
        w.s.set_antialias(Antialias::Temporal);
        let look = |k: f64| Camera::look_at([0.0, 2100.0, -k * speed], [0.0, 2080.0, -k * speed - 100.0], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.05, f64::INFINITY);
        let mut got = Vec::new();
        // (standing there; standing where one was a picture before; flying)
        for (n, flies) in [(0.0, 0.0), (-1.0, 0.0), (0.0, 1.0)] {
            w.s.set_temporal_cut();
            let mut img = Vec::new();
            for k in -24..=0 {
                w.s.set_camera(&look(n + flies * k as f64));
                let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "clouds flown past") else { return };
                img = i;
            }
            if let Some(d) = plat::arg_value("--thicket-shots").filter(|_| level == "Voll") {
                t.ok(plat::write_file(&format!("{d}/flown_{speed}_{}.png", got.len()), &crate::looktest::png(&img, W, H)), "write");
            }
            got.push(greys(&img));
        }
        // (below the horizon's crowd of tiny ones; what a blur of one pixel leaves of the difference)
        let from = W as usize * (H as usize * 11 / 20);
        let apart = |a: &[f64], b: &[f64]| { let d = soft(&a.iter().zip(b).map(|(a, b)| a - b).collect::<Vec<f64>>()); d[from..].iter().map(|v| v.abs()).sum::<f64>() / (d.len() - from) as f64 };
        let (off, late) = (apart(&got[2], &got[0]), apart(&got[1], &got[0]));
        // single bright pixels: what a cloud leaves behind where it stood
        let w = W as usize;
        let dots = (from / w + 1..H as usize - 1).flat_map(|y| (1..w - 1).map(move |x| (x, y)))
            .filter(|&(x, y)| { let g = &got[2]; let v = g[y * w + x]; (0..9).filter(|k| *k != 4).all(|k| v > 25.0 + g[(y + k / 3 - 1) * w + x + k % 3 - 1]) }).count();
        t.ok(late > 0.3 && off < FLOWN && dots == 0, &format!("{level}: flying past clouds with a body, {speed} m a picture: {off:.2} steps from what one sees standing there (at most {FLOWN}; a picture late: {late:.2}), {dots} single bright pixels"));
    }
}

fn clouds_turned(t: &mut T, dev: &Device, level: &str, name: &str, body: Option<CloudBody>) {
    let Some(mut w) = world(t, dev) else { return };
    let mut a = Air::new([3.0, 2.9, 2.7]);
    let mut c = Clouds::new(0.4);
    if body.is_some() {
        (c.height, c.thickness) = (1300.0, 1400.0);
    }
    c.body = body;
    a.clouds = Some(c);
    if t.res(w.s.set_air(Some(&a)), "set_air").is_none() {
        return;
    }
    w.s.set_antialias(Antialias::Temporal);
    let mut p = Temporal::new();
    p.sharpness = 0.0;
    t.res(w.s.set_temporal(&p), "set_temporal");
    let look = |k: i32| {
        let a = 0.07 * k as f64;
        Camera::look_at([0.0, 2.0, 0.0], [cpu::sincos(a).0, 2.55, -cpu::sincos(a).1], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.05, f64::INFINITY)
    };
    let shots = plat::arg_value("--thicket-shots").filter(|_| level == "Voll");
    let mut got = Vec::new();
    for (n, turns) in [false, true].into_iter().enumerate() {
        w.s.set_temporal_cut();
        let mut img = Vec::new();
        for k in -32..=0 {
            w.s.set_camera(&look(if turns { k } else { 0 }));
            let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "the sky") else { return };
            img = i;
        }
        if let Some(d) = &shots {
            t.ok(plat::write_file(&format!("{d}/clouds_{}{n}.png", if body.is_some() { "body_" } else { "" }), &crate::looktest::png(&img, W, H)), "write");
        }
        got.push(greys(&img));
    }
    // a chessboard's share of what the two differ by, in the upper half of the picture
    let d: Vec<f64> = got[1].iter().zip(&got[0]).map(|(a, b)| a - b).collect();
    let w = W as usize;
    let at = |x: usize, y: usize| d[y * w + x];
    let (mut sum, mut n) = (0.0, 0.0);
    for y in 1..H as usize / 2 {
        for x in 1..w - 1 {
            sum += (at(x, y) - 0.5 * (at(x - 1, y) + at(x + 1, y)) - 0.5 * (at(x, y - 1) + at(x, y + 1)) + 0.25 * (at(x - 1, y - 1) + at(x + 1, y - 1) + at(x - 1, y + 1) + at(x + 1, y + 1))).abs();
            n += 1.0;
        }
    }
    // how much of their fine detail is left in the half of the picture that has seen the clouds for longest
    let fine = |g: &[f64]| (1..H as usize / 2).flat_map(|y| (1..w / 2).map(move |x| (x, y))).map(|(x, y)| (g[y * w + x] - 0.25 * (g[y * w + x - 1] + g[y * w + x + 1] + g[(y - 1) * w + x] + g[(y + 1) * w + x])).abs()).sum::<f64>();
    let left = fine(&got[1]) / fine(&got[0]).max(1e-9);
    t.ok(left > 0.6, &format!("{level}: {name} while the view turns keep {:.0} % of their fine detail (at least 60)", 100.0 * left));
    t.ok(sum / n < DOTS, &format!("{level}: {name} while the view turns: a pattern of dots of {:.3} steps beside who looks at them for a while (at most {DOTS})", sum / n));
}

/// a after b
fn mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
     a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]]
}

/// a picture's values blurred a little (1 2 1 in both directions): what of an error is left is light in the wrong place, not softness
fn soft(e: &[f64]) -> Vec<f64> {
    let (w, h) = (W as usize, H as usize);
    let at = |x: isize, y: isize| e[y.clamp(0, h as isize - 1) as usize * w + x.clamp(0, w as isize - 1) as usize];
    let mut o = vec![0.0; e.len()];
    for y in 0..h as isize {
        for x in 0..w as isize {
            let mut s = 0.0;
            for (j, b) in [(-1, 0.25), (0, 0.5), (1, 0.25)] {
                for (i, a) in [(-1, 0.25), (0, 0.5), (1, 0.25)] {
                    s += a * b * at(x + i, y + j);
                }
            }
            o[y as usize * w + x as usize] = s;
        }
    }
    o
}

/// (2026-12-23, the user: what moves is smeared and flickers) one runs past open ground, a thicket, a dense one, 8 cm a picture: hundreds of
/// thin blades one behind the other, each on a way of its own over the picture, all of them uncovering what is behind them all the time.
/// Every picture is held against the one of who stands at its place: how much of the fine detail is there, what is wrong in it after a blur, and
/// by how much that changes from picture to picture (the flicker).  At least as good as FXAA in all three, which has no history to go wrong:
/// with the textures a level too fine, eight frames and the sharpening at full strength while moving the ground flickered 2.7 times as much
fn thicket(t: &mut T, dev: &Device, level: &str) {
    for (name, blades, fine_least, ghosts_most, flicker_most) in [("open ground", 0, 90.0, 0.9, 1.15), ("a thicket", 400, 88.0, 0.9, 1.0), ("a dense thicket", 1400, 86.0, 1.05, 1.12)] {
        run_past(t, dev, level, name, blades, fine_least, ghosts_most, flicker_most);
    }
}

/// `--thicket "name=value,..;.."`: the same with other settings (aa=fxaa|none, Temporal's fields), `--thicket-shots DIR`: a picture of each
#[allow(clippy::too_many_arguments)]
fn run_past(t: &mut T, dev: &Device, level: &str, name: &str, blades: usize, fine_least: f64, ghosts_most: f64, flicker_most: f64) {
    let Some(mut w) = world(t, dev) else { return };
    let mut seed = 0x2F6E_2B1Du32;
    let mut dice = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f64 / 4_294_967_296.0
    };
    let mut kinds = Vec::new();
    for c in [[0.05, 0.10, 0.03], [0.35, 0.33, 0.12], [0.14, 0.20, 0.06], [0.30, 0.12, 0.22]] {
        let Some(m) = t.res(w.r.add_material(&Material::color(c[0], c[1], c[2])), "material") else { return };
        kinds.push(m);
    }
    for k in 0..blades {
        let (x, z) = (dice() * 16.0 - 8.0, -0.6 - 9.0 * dice());
        let (h, lean, turn) = (0.25 + 0.35 * dice(), 0.5 * dice() - 0.25, 3.1 * dice());
        let rot = mul(quat([0.0, 0.0, 1.0], lean), quat([0.0, 1.0, 0.0], turn));
        let blade = Instance { mesh: w.cube, material: kinds[k % kinds.len()], transform: Transform { pos: [x, 0.9 * h, z], rot, scale: [0.02, h as f32, 0.006] } };
        if t.res(w.s.add(blade), "blade").is_none() {
            return;
        }
    }
    let run = |k: i32| {
        let x = 0.08 * k as f64;
        Camera::look_at([x, 1.5, 1.0], [x, 0.7, -4.0], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.05, f64::INFINITY)
    };
    let shots = plat::arg_value("--thicket-shots").filter(|_| level == "Voll");
    let steps = 6usize;
    // (the reference: the same place looked at for 64 frames, so nothing but the motion is told apart)
    let mut refs = Vec::new();
    w.s.set_antialias(Antialias::Temporal);
    t.res(w.s.set_temporal(&plain(0.0)), "set_temporal");
    for k in 0..steps {
        w.s.set_camera(&run(k as i32 - 3));
        w.s.set_temporal_cut();
        let mut img = Vec::new();
        for _ in 0..64 {
            let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "standing") else { return };
            img = i;
        }
        if let Some(d) = shots.as_ref().filter(|_| k == 3) {
            t.ok(plat::write_file(&format!("{d}/{blades}_reference.png"), &crate::looktest::png(&img, W, H)), "write");
        }
        refs.push(greys(&img));
    }
    let fine = |g: &[f64]| g.iter().zip(soft(g)).map(|(a, b)| (a - b).abs()).sum::<f64>();
    let mut way = |t: &mut T, file: &str, aa: Antialias, set: &Temporal| -> Option<(f64, f64, f64)> {
        w.s.set_antialias(aa);
        t.res(w.s.set_temporal(set), "set_temporal");
        w.s.set_temporal_cut();
        let (mut sharp, mut whole, mut ghost) = (0.0, 0.0, Vec::new());
        for k in -24i32..steps as i32 {
            w.s.set_camera(&run(k - 3));
            let i = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "running")?;
            if let Some(d) = shots.as_ref().filter(|_| k == 3) {
                t.ok(plat::write_file(&format!("{d}/{blades}_{file}.png"), &crate::looktest::png(&i, W, H)), "write");
            }
            if k >= 0 {
                let (g, r) = (greys(&i), &refs[k as usize]);
                sharp += fine(&g);
                whole += fine(r);
                ghost.push(soft(&g.iter().zip(r).map(|(a, b)| a - b).collect::<Vec<f64>>()));
            }
        }
        let n = (ghost.len() * ghost[0].len()) as f64;
        let error = ghost.iter().flatten().map(|v| v.abs()).sum::<f64>() / n;
        // (what changes from picture to picture at a place of the screen: all runs by, so nothing of an error stays where it is)
        let flick = ghost.windows(2).map(|p| p[0].iter().zip(&p[1]).map(|(a, b)| (a - b).abs()).sum::<f64>()).sum::<f64>() / (n - ghost[0].len() as f64);
        Some((sharp / whole * 100.0, error, flick))
    };
    let game = Temporal::new();
    for part in plat::arg_value("--thicket").iter().flat_map(|s| s.split(';')) {
        let (mut p, mut aa) = (game, Antialias::Temporal);
        for q in part.split(',') {
            let Some((n, v)) = q.split_once('=') else { continue };
            let f = v.parse::<f32>().unwrap_or(0.0);
            match n {
                "still" => p.still = f as u32,
                "moving" => p.moving = f as u32,
                "phases" => p.phases = f as u32,
                "clamp" => p.clamp = f,
                "sharpness" => p.sharpness = f,
                "mip_bias" => p.mip_bias = f,
                "mip_moving" => p.mip_moving = f,
                "filter" => p.filter = f,
                "row_still" => p.row_still = f as u32,
                "row_moving" => p.row_moving = f as u32,
                "aa" => aa = if v == "fxaa" { Antialias::Fxaa } else { Antialias::None },
                _ => {}
            }
        }
        if let Some((a, b, c)) = way(t, &part.replace(['=', ','], "_"), aa, &p) {
            plat::write_stdout(format!("  {level} {name}, {part:<40} fine {a:.1} %  wrong {b:.2}  flicker {c:.2}\n").as_bytes());
        }
    }
    let (Some(f), Some(g)) = (way(t, "fxaa", Antialias::Fxaa, &game), way(t, "game", Antialias::Temporal, &game)) else { return };
    t.ok(g.0 > fine_least && g.0 < 125.0, &format!("{level}: running past {name}, {:.1} % of the fine detail of who stands there (at least {fine_least}, at most 125; FXAA {:.1})", g.0, f.0));
    t.ok(g.1 < ghosts_most * f.1, &format!("{level}: running past {name}, {:.2} steps wrong after a blur, FXAA {:.2} (at most {ghosts_most} of it)", g.1, f.1));
    t.ok(g.2 < flicker_most * f.2, &format!("{level}: running past {name}, flicker {:.2} steps, FXAA {:.2} (at most {flicker_most} of it)", g.2, f.2));
}

/// the means over squares of 2 r + 1 pixels (at the borders over what is there)
fn means(e: &[f64], r: usize) -> Vec<f64> {
    let (w, h) = (W as usize, H as usize);
    let line = |n: usize, get: &dyn Fn(usize) -> f64, put: &mut dyn FnMut(usize, f64)| {
        for i in 0..n {
            let (a, b) = (i.saturating_sub(r), (i + r).min(n - 1));
            put(i, (a..=b).map(get).sum::<f64>() / (b - a + 1) as f64);
        }
    };
    let mut a = vec![0.0; e.len()];
    for y in 0..h {
        line(w, &|x| e[y * w + x], &mut |x, v| a[y * w + x] = v);
    }
    let mut b = vec![0.0; e.len()];
    for x in 0..w {
        line(h, &|y| a[y * w + x], &mut |y, v| b[y * w + x] = v);
    }
    b
}

/// the box's place in frame k (k 0: where it is looked at)
fn box_at(k: i32) -> Transform {
    Transform { pos: [0.4 + 0.06 * k as f64, 0.5, -3.0], rot: quat([0.0, 1.0, 0.0], 0.05 * k as f64), scale: [0.25, 0.5, 0.25] }
}

fn moving(t: &mut T, dev: &Device, level: &str) {
    let Some(mut w) = world(t, dev) else { return };
    w.s.set_antialias(Antialias::Temporal);
    t.res(w.s.set_temporal(&plain(0.0)), "set_temporal");
    let add = |t: &mut T, w: &mut World, k: i32| t.res(w.s.add(Instance { mesh: w.cube, material: w.red, transform: box_at(k) }), "box");
    // still where it will be: what the moving one should look like
    let Some(mut id) = add(t, &mut w, 0) else { return };
    let mut want = Vec::new();
    for _ in 0..48 {
        let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "a still box") else { return };
        want = i;
    }
    let want = greys(&want);
    let red = |p: &[u8]| p[0] as i32 > 2 * p[1] as i32 + 20;
    let mut results = Vec::new();
    for told in [true, false] {
        w.s.set_temporal_cut();
        let mut img = Vec::new();
        for k in -30..=0 {
            if told {
                t.res(w.s.set_transform(id, &box_at(k)), "set_transform");
            } else {
                // (the same picture without its motion: another instance in every frame)
                t.res(w.s.remove(id), "remove");
                let Some(n) = add(t, &mut w, k) else { return };
                id = n;
            }
            let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "a moving box") else { return };
            img = i;
        }
        let st = w.s.temporal_stats();
        t.ok(st.movers == told as u32, &format!("{level}: {} in the motion image", st.movers));
        // the box and what it has just passed: the pixels a red box was at in the frames before, and is at now
        let g = greys(&img);
        let boxed: Vec<bool> = img.chunks_exact(4).map(red).collect();
        let near = |i: usize| {
            let (x, y) = (i % W as usize, i / W as usize);
            (80..250).contains(&x) && (60..170).contains(&y)
        };
        let trail = off_by(&g, &want, &|i| near(i) && !boxed[i]);
        let inside = off_by(&g, &want, &|i| near(i) && boxed[i]);
        results.push((trail, inside));
    }
    let ((a, b), (c, d)) = (results[0], results[1]);
    t.ok(a < 1.6, &format!("{level}: what the box passed is {a:.3} steps from a still picture (at most 1.6; without its motion {c:.3})"));
    t.ok(b < 2.5 && b < 0.8 * d, &format!("{level}: the box itself {b:.3} steps (at most 2.5; without its motion {d:.3})"));
}

/// the eye goes by a near post: the sky it uncovers is clean (the sky stays where it is in the picture while the post runs over it)
fn passing(t: &mut T, dev: &Device, level: &str) {
    let Some(mut w) = world(t, dev) else { return };
    w.s.set_antialias(Antialias::Temporal);
    t.res(w.s.set_temporal(&plain(0.0)), "set_temporal");
    let post = Transform { pos: [0.35, 1.8, -1.2], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.05, 1.5, 0.05] };
    if t.res(w.s.add(Instance { mesh: w.cube, material: w.red, transform: post }), "post").is_none() {
        return;
    }
    let side = |k: i32| {
        let x = 0.1 + 0.02 * k as f64;
        Camera::look_at([x, 1.6, 1.0], [x - 0.1, 2.2, -10.0], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.05, f64::INFINITY)
    };
    let mut pictures = Vec::new();
    for way in [0i32, 1] {
        w.s.set_temporal_cut();
        let mut img = Vec::new();
        for k in -32..=0 {
            w.s.set_camera(&side(k * way));
            let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "passing") else { return };
            img = i;
        }
        pictures.push(greys(&img));
    }
    // the rows above the bars, where there is nothing but the post and the sky
    let n = (0..28 * W as usize).filter(|&i| (pictures[0][i] - pictures[1][i]).abs() > 24.0).count();
    t.ok(n <= 28, &format!("{level}: the sky beside a near post one walks by: {n} pixels off by more than 24 steps (at most one a row)"));
}

/// (2026-12-22) the viewmodel, a weapon in automatic fire: it kicks every five frames, by some ten pixels.  It is solid (what it had covered showed
/// through it, for as long as it went on), and the sky it uncovers is clean, as is the sky beside a still one when the view turns behind it
fn arms(t: &mut T, dev: &Device, level: &str) {
    let Some(mut w) = world(t, dev) else { return };
    w.s.set_antialias(Antialias::Temporal);
    t.res(w.s.set_temporal(&plain(0.0)), "set_temporal");
    t.res(w.s.set_viewmodel(Some(&Viewmodel::new(1.0, 0.01, 6.0))), "set_viewmodel");
    let arm = |k: i32| {
        let a = [0.0, 1.0, 0.6, 0.3, 0.1][k.rem_euclid(5) as usize];
        Transform { pos: [0.1 + 0.02 * a, 0.19 + 0.02 * a, -0.5 + 0.05 * a], rot: quat([1.0, 0.0, 0.0], 0.1 * a), scale: [0.04, 0.03, 0.1] }
    };
    let look = |k: i32| {
        let a = 0.02 * k as f64;
        let (x, z) = (a - a * a * a / 6.0, 1.0 - 0.5 * a * a);
        Camera::look_at([0.1, 1.6, 1.0], [0.1 + 10.0 * x, 1.5, 1.0 - 10.0 * z], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.05, f64::INFINITY)
    };
    let add = |t: &mut T, w: &mut World, k: i32| t.res(w.s.add_viewmodel(Instance { mesh: w.cube, material: w.red, transform: arm(k) }), "add_viewmodel");
    // how it looks at each of its places when all stands; the last picture without it
    let mut still = Vec::new();
    for k in 0..6 {
        let id = if k < 5 { add(t, &mut w, k) } else { None };
        w.s.set_camera(&look(0));
        w.s.set_temporal_cut();
        let mut img = Vec::new();
        for _ in 0..24 {
            let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "a still viewmodel") else { return };
            img = i;
        }
        still.push(greys(&img));
        if let Some(id) = id {
            t.res(w.s.remove(id), "remove");
        }
    }
    // the pixels it is at in picture k, grown by r (r < 0: shrunk)
    let at = |k: usize, r: i32| -> Vec<bool> {
        let m: Vec<bool> = still[k].iter().zip(&still[5]).map(|(a, b)| (a - b).abs() > 10.0).collect();
        let all = |i: usize, want: bool| {
            let (x, y) = ((i % W as usize) as i32, (i / W as usize) as i32);
            (-r.abs()..=r.abs()).any(|b| (-r.abs()..=r.abs()).any(|a| {
                let (x, y) = ((x + a).clamp(0, W as i32 - 1), (y + b).clamp(0, H as i32 - 1));
                m[y as usize * W as usize + x as usize] == want
            }))
        };
        (0..m.len()).map(|i| if r < 0 { !all(i, false) } else { all(i, true) }).collect()
    };
    for (way, what) in ["kicking", "still, the view turning"].iter().enumerate() {
        let place = |k: i32| if way == 0 { k.rem_euclid(5) } else { 0 };
        let mut runs: Vec<Vec<Vec<f64>>> = Vec::new();
        for with in [true, false] {
            let id = if with { add(t, &mut w, place(-30)) } else { None };
            w.s.set_temporal_cut();
            let mut last = Vec::new();
            for k in -30..5 {
                if let Some(id) = id {
                    t.res(w.s.set_transform(id, &arm(place(k))), "set_transform");
                }
                w.s.set_camera(&look(if way == 0 { 0 } else { k }));
                let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "a viewmodel") else { return };
                if k >= 0 {
                    last.push(greys(&i));
                }
            }
            let movers = w.s.temporal_stats().movers;
            t.ok(movers == (with && way == 0) as u32, &format!("{level}: the viewmodel {what}: {movers} in the motion image"));
            if let Some(id) = id {
                t.res(w.s.remove(id), "remove");
            }
            runs.push(last);
        }
        let (mut inside, mut beside, mut whole) = (0.0, 0, 0);
        for k in 0..5 {
            let p = place(k as i32) as usize;
            let (own, around) = (at(p, -1), at(p, 2));
            whole += own.iter().filter(|b| **b).count();
            inside += off_by(&runs[0][k], &still[p], &|i| own[i]) / 5.0;
            // the rows above the bars, where there is nothing but it and the sky
            beside += (0..28 * W as usize).filter(|&i| !around[i] && (runs[0][k][i] - runs[1][k][i]).abs() > 10.0).count();
        }
        t.ok(whole > 5 * 300, &format!("{level}: the viewmodel {what}: {whole} pixels of it in five pictures"));
        t.ok(inside < 2.0, &format!("{level}: the viewmodel {what} is {inside:.3} steps from a still one's picture (at most 2)"));
        t.ok(beside <= 20, &format!("{level}: the sky beside the viewmodel {what}: {beside} pixels of five pictures off by more than 10 steps (at most 20)"));
    }
}

/// (2026-12-22) a board that breathes before the floor, by some hundredths of a pixel a frame: its outline is as calm as a still one's (at the
/// outline the nearest of the 3 x 3 pixels was the board in one frame and the floor in the next, and each change threw the pixel's history
/// away); and the floor it uncovers as the eye goes by is as near to a settled picture as behind a still one
fn breathing(t: &mut T, dev: &Device, level: &str) {
    let Some(mut w) = world(t, dev) else { return };
    w.s.set_antialias(Antialias::Temporal);
    t.res(w.s.set_temporal(&plain(0.0)), "set_temporal");
    let at = |k: i32, much: f64| {
        let x = 0.35 + 0.002 * much * crate::cpu::sincos(0.2 * k as f64).0;
        Transform { pos: [x, 0.7, -1.4], rot: quat([0.0, 0.0, 1.0], 0.13), scale: [0.3, 0.7, 0.05] }
    };
    let Some(id) = t.res(w.s.add(Instance { mesh: w.cube, material: w.red, transform: at(0, 0.0) }), "board") else { return };
    let red = |p: &[u8]| p[0] as i32 > 2 * p[1] as i32 + 20;
    // what lies within two pixels outside of the board, and within twelve
    let around = |b: &[bool], n: i32| -> Vec<bool> {
        (0..(W * H) as i32).map(|i| {
            let (x, y) = (i % W as i32, i / W as i32);
            !b[i as usize] && y > 70 && (-n..=n).any(|j| (-n..=n).any(|l| {
                let (u, v) = (x + l, y + j);
                (0..W as i32).contains(&u) && (0..H as i32).contains(&v) && b[(v * W as i32 + u) as usize]
            }))
        }).collect()
    };
    let mut calm = Vec::new();
    for much in [0.0, 1.0] {
        w.s.set_temporal_cut();
        let mut rows: Vec<Vec<f64>> = Vec::new();
        let mut boxed = vec![false; (W * H) as usize];
        for k in -48..34 {
            t.res(w.s.set_transform(id, &at(k, much)), "set_transform");
            let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "breathing") else { return };
            if k >= 0 {
                for (b, p) in boxed.iter_mut().zip(i.chunks_exact(4)) {
                    *b |= red(p);
                }
                rows.push(greys(&i));
            }
        }
        let ring = around(&boxed, 2);
        let (mut sum, mut n) = (0.0, 0.0);
        for f in rows.windows(3) {
            for i in (0..ring.len()).filter(|&i| ring[i]) {
                sum += (0.5 * (f[0][i] + f[2][i]) - f[1][i]).abs();
                n += 1.0;
            }
        }
        calm.push(sum / f64::max(n, 1.0));
    }
    t.ok(calm[1] < 1.5 * calm[0] + 0.05, &format!("{level}: beside a board that breathes a pixel changes by {:.3} steps a frame, beside a still one by {:.3} (at most half as much again and 0.05)", calm[1], calm[0]));
    // the eye goes by
    let side = |k: i32| {
        let x = 0.1 + 0.02 * k as f64;
        Camera::look_at([x, 1.6, 1.0], [x, 1.0, -5.0], [0.0, 1.0, 0.0], 1.0, W as f64 / H as f64, 0.05, f64::INFINITY)
    };
    t.res(w.s.set_transform(id, &at(0, 0.0)), "set_transform");
    w.s.set_camera(&side(0));
    w.s.set_temporal_cut();
    let Some(want) = mean(t, dev, &mut w, 5) else { return };
    let mut off = Vec::new();
    for much in [0.0, 1.0] {
        w.s.set_temporal_cut();
        let mut img = Vec::new();
        for k in -32..=0 {
            t.res(w.s.set_transform(id, &at(k, much)), "set_transform");
            w.s.set_camera(&side(k));
            let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "going by") else { return };
            img = i;
        }
        let boxed: Vec<bool> = img.chunks_exact(4).map(red).collect();
        let ring = around(&boxed, 12);
        off.push(off_by(&greys(&img), &want, &|i| ring[i]));
    }
    t.ok(off[1] < 1.1 * off[0], &format!("{level}: what a breathing board uncovers is {:.3} steps from the mean of 25 samples, behind a still one {:.3}", off[1], off[0]));
}

/// a wire of 2.4 cm before the sky, a pixel wide, swinging by a pixel and a half a frame: neither smeared nor doubled
fn wire(t: &mut T, dev: &Device, level: &str) {
    let Some(mut w) = world(t, dev) else { return };
    w.s.set_antialias(Antialias::Temporal);
    t.res(w.s.set_temporal(&plain(0.0)), "set_temporal");
    let at = |k: i32| Transform { pos: [0.1, 2.7 + 0.035 * k as f64, -3.0], rot: quat([0.0, 0.0, 1.0], 0.1 + 0.004 * k as f64), scale: [3.0, 0.012, 0.012] };
    let Some(id) = t.res(w.s.add(Instance { mesh: w.cube, material: w.red, transform: at(0) }), "wire") else { return };
    let mut still = Vec::new();
    for _ in 0..48 {
        let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "a still wire") else { return };
        still = i;
    }
    w.s.set_temporal_cut();
    let mut img = Vec::new();
    for k in -30..=0 {
        t.res(w.s.set_transform(id, &at(k)), "set_transform");
        let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "a swinging wire") else { return };
        img = i;
    }
    // how dark each column is against the sky: the wire's light is all there, and within two pixels of where the still one is
    let (a, b) = (greys(&still), greys(&img));
    let (wd, rows) = (W as usize, 0..70usize);
    let (mut missing, mut far, mut n) = (0.0f64, 0.0f64, 0.0);
    for x in (20..300).step_by(4) {
        let sky = a[x].max(b[x]);
        let dark = |g: &[f64], y: usize| (sky - g[y * wd + x]).max(0.0);
        let Some(mid) = rows.clone().max_by(|&p, &q| dark(&a, p).total_cmp(&dark(&a, q))) else { continue };
        let whole: f64 = (mid.saturating_sub(2)..mid + 3).map(|y| dark(&a, y)).sum();
        let here: f64 = (mid.saturating_sub(2)..mid + 3).map(|y| dark(&b, y)).sum();
        let behind: f64 = rows.clone().filter(|&y| y + 2 < mid).map(|y| (dark(&b, y) - dark(&a, y)).max(0.0)).sum::<f64>() + (mid + 3..70).map(|y| (dark(&b, y) - dark(&a, y)).max(0.0)).sum::<f64>();
        missing += (whole - here) / whole.max(1.0);
        far += behind / whole.max(1.0);
        n += 1.0;
    }
    t.ok((missing / n).abs() < 0.15 && far / n < 0.15, &format!("{level}: a swinging wire has {:.0} % of the still one's dark, {:.0} % of it elsewhere (at least 85, at most 15)", 100.0 - 100.0 * missing / n, 100.0 * far / n));
}

fn posed(t: &mut T, dev: &Device, level: &str) {
    let Some(mut w) = world(t, dev) else { return };
    w.s.set_antialias(Antialias::Temporal);
    t.res(w.s.set_temporal(&plain(0.0)), "set_temporal");
    let limb = skinlimb::limb(16, 24);
    let Some(skinned) = t.res(w.r.add_skinned_mesh(&limb.geo.data(), &limb.data()), "add_skinned_mesh") else { return };
    let Some(mesh) = t.res(w.r.add_posed_mesh(skinned), "add_posed_mesh") else { return };
    let Some(id) = t.res(w.s.add(Instance { mesh, material: w.red, transform: Transform { pos: [0.0, 0.2, -3.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.6; 3] } }), "limb") else { return };
    let pose = |k: i32| skinlimb::palette(&skinlimb::limb_pose([0.03 * k as f64, 0.05 * k as f64, 0.0, 0.0], [1.0; 3]));
    let still = |t: &mut T, w: &mut World, id: InstanceId| -> Option<Vec<f64>> {
        t.res(w.s.set_joints(id, &pose(0)), "set_joints")?;
        let mut img = Vec::new();
        for _ in 0..48 {
            img = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "a still limb")?;
        }
        Some(greys(&img))
    };
    let Some(want) = still(t, &mut w, id) else { return };
    w.s.set_temporal_cut();
    let mut img = Vec::new();
    for k in -20..=0 {
        t.res(w.s.set_joints(id, &pose(k)), "set_joints");
        let Some(i) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "a moving limb") else { return };
        img = i;
    }
    let st = w.s.temporal_stats();
    t.ok(st.movers == 1 && st.vertices as usize == limb.geo.pos.len(), &format!("{level}: the limb in the motion image with its {} vertices of the last frame ({} kept)", limb.geo.pos.len(), st.vertices));
    let g = greys(&img);
    let e = off_by(&g, &want, &|i| (90..240).contains(&(i % W as usize)));
    t.ok(e < 1.6, &format!("{level}: a limb bending by its joints: {e:.3} steps from a still one (at most 1.6)"));
    // held still it is no mover any more
    t.res(w.s.set_joints(id, &pose(0)), "set_joints");
    let _ = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "held");
    t.ok(w.s.temporal_stats().movers == 0, &format!("{level}: the same joints again: nothing moved"));
}

fn histories(t: &mut T, dev: &Device, level: &str) {
    let Some(mut w) = world(t, dev) else { return };
    // off: the old picture byte for byte, whatever was on before
    let Some(old) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "before") else { return };
    w.s.set_antialias(Antialias::Temporal);
    t.res(w.s.set_temporal(&plain(0.5)), "set_temporal");
    let Some(first) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "first") else { return };
    for _ in 0..7 {
        let _ = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "more");
    }
    // a cut: the first frame again (the shifts begin anew with the anti-aliasing, not with a cut: switched off and on)
    w.s.set_antialias(Antialias::None);
    let Some(again) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "off") else { return };
    let (n, m) = diff(&old, &again);
    t.ok(n == 0, &format!("{level}: off again, the old picture: {n} pixels differ (largest {m})"));
    w.s.set_antialias(Antialias::Temporal);
    let Some(second) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "first again") else { return };
    let (n, m) = diff(&first, &second);
    t.ok(n == 0, &format!("{level}: on again, its first frame: {n} pixels differ (largest {m})"));
    // another scene on the same target in between does not leak into this one's history
    let Some(mut other) = t.res(Scene::new(&w.r), "Scene::new") else { return };
    other.set_camera(&eye(0.0));
    other.set_antialias(Antialias::Temporal);
    t.res(other.add(Instance { mesh: w.cube, material: w.red, transform: Transform { pos: [0.0, 1.5, -2.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [3.0, 3.0, 0.1] } }), "a wall");
    let _ = shot(t, dev, &mut w.off, &mut w.r, &mut other, "the other scene");
    let Some(img) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "back") else { return };
    // (the floor's noise has some red of its own)
    let count = |i: &[u8]| i.chunks_exact(4).filter(|p| p[0] as i32 > 2 * p[1] as i32 + 40).count();
    let reds = count(&img).saturating_sub(count(&second) + 40);
    t.ok(reds == 0, &format!("{level}: after another scene's frame none of it is in the picture ({reds} pixels)"));
    // a frame that never went out
    t.res(w.s.prepare(&mut w.r), "prepare");
    let Some(img) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "after a lost frame") else { return };
    t.ok(off_by(&greys(&img), &greys(&old), &|_| true) < 12.0, &format!("{level}: after a frame that never went out the picture is there"));
    // what it refuses
    let mut bad = Temporal::new();
    bad.phases = 1;
    t.ok(matches!(w.s.set_temporal(&bad), Err(GpuError::Invalid(_))), "set_temporal: one phase = Invalid");
    bad = Temporal::new();
    bad.clamp = f32::NAN;
    t.ok(matches!(w.s.set_temporal(&bad), Err(GpuError::Invalid(_))), "set_temporal: no number = Invalid");
    t.res(w.r.set_size(W / 2, H), "set_size");
    let refused = w.off.submit(&mut w.r, &mut w.s);
    t.ok(matches!(refused, Err(GpuError::Invalid(_))), &format!("{level}: a target of another size than Renderer::set_size = Invalid"));
    t.res(w.r.set_size(W, H), "set_size");
    let again = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "the right size");
    t.ok(again.is_some(), &format!("{level}: and with the right size it draws again"));
}

/// the filter along slanted textures, the normals' spread
pub fn filter(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        let Some(mut r) = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new") else { return };
        t.res(r.set_size(W, H), "set_size");
        let Some(mut s) = t.res(Scene::new(&r), "Scene::new") else { return };
        let Some(off) = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target") else { return };
        // stripes along the view (a texel's columns black and white in turns, 8 wide)
        let stripes: Vec<u8> = (0..128u32 * 128).flat_map(|i| { let v = if (i % 128) / 8 % 2 == 0 { 230 } else { 10 }; [v, v, v, 255] }).collect();
        let Some(tex) = t.res(r.add_texture(&TextureData { width: 128, height: 128, rgba: &stripes, srgb: false, nearest: false }), "texture") else { return };
        let Some(m) = t.res(r.add_material(&Material::textured(TextureRef { texture: tex, sampling: Sampling::LINEAR })), "material") else { return };
        let mut uv = plate();
        for q in uv.uv.iter_mut() {
            *q = [q[0] * 4.0, q[1] * 40.0];
        }
        let Some(plate_id) = t.res(r.add_mesh(&uv.data()), "mesh") else { return };
        let Some(cube_id) = t.res(r.add_mesh(&cube().data()), "mesh") else { return };
        let Some(red) = t.res(r.add_material(&Material::color(0.8, 0.1, 0.05)), "material") else { return };
        let down = quat([1.0, 0.0, 0.0], -core::f64::consts::FRAC_PI_2);
        t.res(s.add(Instance { mesh: plate_id, material: m, transform: Transform { pos: [0.0, 0.0, -38.0], rot: down, scale: [4.0, 40.0, 1.0] } }), "floor");
        s.set_camera(&Camera::look_at([0.0, 0.9, 1.0], [0.0, 0.5, -10.0], [0.0, 1.0, 0.0], 0.6, W as f64 / H as f64, 0.05, f64::INFINITY));
        s.set_sun(&Sun { direction: [0.0, 1.0, 0.0], color: [0.0; 3], ambient: [1.0; 3] });
        s.set_tonemap(Tonemap::None);
        let mut w = World { r, s, off, cube: cube_id, red };
        // (finer levels: what the floor really has there)
        w.s.set_texture_bias(-3.0);
        let Some(want) = mean(t, dev, &mut w, 8) else { return };
        w.s.set_texture_bias(0.0);
        let Some(tri) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "trilinear") else { return };
        let most = t.res(w.r.set_anisotropy(8), "set_anisotropy").unwrap_or(1);
        let Some(ani) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "8 samples") else { return };
        t.ok(w.r.anisotropy() == most, &format!("{level}: anisotropy {most}"));
        if most > 1 {
            // the rows where the floor is some 8 to 30 m away: what the picture lacks of the stripes' contrast
            let spread = |g: &[f64]| {
                let mut sum = 0.0;
                for y in 88..104usize {
                    let row = &g[y * W as usize + 100..y * W as usize + 220];
                    let m = row.iter().sum::<f64>() / row.len() as f64;
                    sum += row.iter().map(|v| (v - m).abs()).sum::<f64>() / row.len() as f64;
                }
                sum / 16.0
            };
            let (a, b, c) = (spread(&want), spread(&greys(&tri)), spread(&greys(&ani)));
            // (lavapipe takes such a sampler and filters as before: only not worse there)
            let soft = render3d::Quality::of(dev).class == render3d::GpuClass::Software;
            t.ok(if soft { c > 0.9 * b } else { c > 1.5 * b && c > 0.5 * a }, &format!("{level}: the stripes far away: {c:.1} steps of contrast with {most} samples, {b:.1} trilinear, {a:.1} with 64 samples a pixel"));
        }
        t.res(w.r.set_anisotropy(1), "set_anisotropy");
        let Some(back) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "trilinear again") else { return };
        let (n, _) = diff(&tri, &back);
        t.ok(n == 0 || DERIVATIVES_VARY, &format!("{level}: with 1 the picture from before: {n} pixels differ"));
        spread(t, dev, level);
    });
}

/// a rough wall of a normal map, so far away that a pixel holds many of its bumps: the sun's highlight on it
fn spread(t: &mut T, dev: &Device, level: &str) {
    let Some(mut r) = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new") else { return };
    t.res(r.set_size(W, H), "set_size");
    let Some(mut s) = t.res(Scene::new(&r), "Scene::new") else { return };
    let Some(off) = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target") else { return };
    let Some(tex) = t.res(r.add_texture(&TextureData { width: 256, height: 256, rgba: &bump_map(256, 3), srgb: false, nearest: false }), "normals") else { return };
    let mut m = Material::color(0.1, 0.1, 0.1);
    m.roughness = 0.25;
    m.normal_texture = Some(TextureRef { texture: tex, sampling: Sampling::LINEAR });
    let Some(m) = t.res(r.add_material(&m), "material") else { return };
    let mut uv = plate();
    for q in uv.uv.iter_mut() {
        *q = [q[0] * 30.0, q[1] * 30.0];
    }
    let Some(plate_id) = t.res(r.add_mesh(&uv.data()), "mesh") else { return };
    t.res(s.add(Instance { mesh: plate_id, material: m, transform: Transform { pos: [0.0, 0.0, -12.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [6.0, 6.0, 1.0] } }), "wall");
    s.set_camera(&Camera::look_at([0.0; 3], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 0.6, W as f64 / H as f64, 0.05, f64::INFINITY));
    s.set_sun(&Sun { direction: [0.0, 0.0, 1.0], color: [1.0; 3], ambient: [0.0; 3] });
    s.set_tonemap(Tonemap::None);
    let mut w = World { r, s, off, cube: plate_id, red: m };
    // what a pixel holds: finer levels, 144 samples
    w.s.set_texture_bias(-3.0);
    let Some(want) = mean(t, dev, &mut w, 12) else { return };
    w.s.set_texture_bias(0.0);
    let Some(a) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "as before") else { return };
    w.s.set_normal_spread(true);
    let Some(b) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "with the spread") else { return };
    let all = |_: usize| true;
    let (ea, eb) = (off_by(&greys(&a), &want, &all), off_by(&greys(&b), &want, &all));
    t.ok(eb < 0.85 * ea, &format!("{level}: the highlight on far bumps: {eb:.2} steps from 144 samples a pixel with the normals' spread, {ea:.2} without"));
    w.s.set_normal_spread(false);
    let Some(c) = shot(t, dev, &mut w.off, &mut w.r, &mut w.s, "off again") else { return };
    let (n, _) = diff(&a, &c);
    t.ok(n == 0 || DERIVATIVES_VARY, &format!("{level}: off again: {n} pixels differ"));
}
