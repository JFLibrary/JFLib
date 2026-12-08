// pictures -- `animtest --pictures DIR`: the demo figure offscreen through render3d (the cartoon material and outlines of
// game 1, the sun's shadows), PNG files to look at and judge the technique (no test, no reference):
//
//   gehen.png      walk: 8 frames of a cycle from the side (top row) and from the front (bottom row), in place
//   laufen.png     run: the same
//   extras.png     idle twice, wave twice, the turn halfway and at its end, the feet planted on a step (IK), the head
//                  looking at a point up left (look-at with limits)
//   bewegung.png   the walker of the checksum from above-behind: the machine walking, running, turning and waving
//                  over the uneven ground, 8 moments
//
// Each picture is drawn at twice its size and averaged down (render3d has no MSAA).  The shared GPU parts (a device,
// an offscreen target, the box mesh, the figure's parts) are used by the figure group and the measurement too.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use anim::{Pose, Transform, Vec3, Wrap};
use game_render3d::{Figure, FigurePart};
use gpu::*;
use render3d::{Camera, Material, MaterialDesc, MaterialId, MeshData, MeshId, Outline, Renderer, RendererDesc, Scene, Shadows, Sun, Toon};

use crate::figure::{self, Walker};
use crate::out;

/// a device of the first adapter -> Err(why not) when there is no GPU (the callers SKIP)
pub fn device() -> core::result::Result<(Device, String), String> {
    let inst = gpu::Instance::with(&InstanceDesc { app_name: "animtest", validate: false }).map_err(|e| format!("{e}"))?;
    let adapter = inst.adapter().map_err(|e| format!("{e}"))?;
    let name = adapter.info().name.clone();
    let dev = adapter.create_device(&DeviceDesc::DEFAULT).map_err(|e| format!("{e}"))?;
    Ok((dev, name))
}

/// an offscreen colour and depth target with a read-back buffer
pub struct Off {
    w: u32,
    h: u32,
    stride: u32,
    color: Texture,
    depth: Texture,
    rb: Buffer,
    used: bool,
}

/// the background, linear rgb
const CLEAR: [f32; 4] = [0.72, 0.80, 0.88, 1.0];

impl Off {
    pub fn new(dev: &Device, w: u32, h: u32) -> Result<Off> {
        let stride = (w * 4).div_ceil(256) * 256;
        Ok(Off {
            w,
            h,
            stride,
            color: dev.create_texture(&TextureDesc::d2(w, h, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC))?,
            depth: dev.create_texture(&TextureDesc::d2(w, h, Format::Depth32Float, TextureUsage::DEPTH_TARGET | TextureUsage::SAMPLED))?,
            rb: dev.create_buffer(&BufferDesc { size: stride as u64 * h as u64, usage: BufferUsage::NONE, memory: MemoryKind::Readback })?,
            used: false,
        })
    }

    /// draw the scene, wait for the GPU, return the pixels (RGBA rows)
    pub fn shot(&mut self, r: &mut Renderer, s: &mut Scene) -> Result<Vec<u8>> {
        s.prepare(r)?;
        self.draw(r, s)?;
        let mut raw = vec![0u8; self.rb.size() as usize];
        self.rb.read(0, &mut raw)?;
        let mut img = Vec::with_capacity((self.w * self.h * 4) as usize);
        for y in 0..self.h as usize {
            img.extend_from_slice(&raw[y * self.stride as usize..y * self.stride as usize + (self.w * 4) as usize]);
        }
        Ok(img)
    }

    /// record and submit a frame of a prepared scene (Scene::prepare), wait for the GPU
    pub fn draw(&mut self, r: &mut Renderer, s: &mut Scene) -> Result<()> {
        self.draw_timed(r, s).map(|_| ())
    }

    /// (GAME2 wave 2a) draw -> the microseconds of recording (up to the submit) and of the submit and the wait
    pub fn draw_timed(&mut self, r: &mut Renderer, s: &mut Scene) -> Result<(u64, u64)> {
        let t0 = plat::time_us();
        let dev = r.device().clone();
        let mut e = dev.encoder()?;
        let color = ColorAttachment { view: self.color.view(), load: Load::Clear, clear: CLEAR, store: true,
                                      before: if self.used { Layout::CopySrc } else { Layout::Undefined }, after: Layout::CopySrc };
        let depth = DepthAttachment { view: self.depth.view(), load: Load::Clear, clear: render3d::DEPTH_CLEAR, store: true,
                                      before: if self.used { Layout::Sampled } else { Layout::Undefined }, after: Layout::Sampled };
        r.record(&mut e, s, color, Some(depth))?;
        e.copy_texture_to_buffer(TextureRegion::mip(&self.color, 0), &self.rb, DataLayout { offset: 0, bytes_per_row: self.stride, rows_per_image: 0 });
        e.barrier(Access::COPY_WRITE, Access::HOST_READ);
        let cmd = e.finish()?;
        let t1 = plat::time_us();
        let id = dev.queue().submit([cmd])?;
        s.submitted(id);
        self.used = true;
        if !dev.wait(id, 20_000_000_000)? {
            return Err(GpuError::Unsupported("the GPU did not finish within 20 s"));
        }
        Ok((t1 - t0, plat::time_us() - t1))
    }
}

/// the cube -0.5 ..= 0.5, four vertices per face
pub fn cube(r: &mut Renderer) -> Result<MeshId> {
    let mut pos = Vec::new();
    let mut nrm = Vec::new();
    let mut idx = Vec::new();
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
    ];
    for (n, u, v) in faces {
        let base = pos.len() as u32;
        for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push([0.5 * (n[0] + a * u[0] + b * v[0]), 0.5 * (n[1] + a * u[1] + b * v[1]), 0.5 * (n[2] + a * u[2] + b * v[2])]);
            nrm.push(n);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let uv = vec![[0.0f32; 2]; pos.len()];
    r.add_mesh(&MeshData { positions: &pos, normals: &nrm, uvs: &uv, indices: &idx })
}

/// sRGB to linear by a cubic fit (within half a percent: enough for pictures)
fn srgb(c: f64) -> f32 {
    let c = c.clamp(0.0, 1.0);
    (c * (c * (c * 0.305306011 + 0.682171111) + 0.012522878)) as f32
}

/// a cartoon material of an sRGB colour (game 1's look: four soft bands, a rim)
pub fn toon_material(r: &mut Renderer, c: [f64; 3]) -> Result<MaterialId> {
    let mut m = Material::color(srgb(c[0]), srgb(c[1]), srgb(c[2]));
    m.roughness = 0.8;
    m.metallic = 0.0;
    let mut d = MaterialDesc::new(m);
    let mut t = Toon::new(4);
    t.softness = 0.5;
    t.rim = 0.2;
    t.rim_width = 0.35;
    d.toon = Some(t);
    r.add_material_desc(&d)
}

/// the demo figure's parts as FigureParts: the box mesh scaled to each part's size, a material per part
pub fn figure_parts(r: &mut Renderer, cube: MeshId) -> Result<Vec<FigurePart>> {
    let mut out = Vec::new();
    for p in figure::parts() {
        let material = toon_material(r, p.color)?;
        out.push(FigurePart { mesh: cube, material, bone: p.bone, offset: Transform::at(p.centre).scaled(p.size) });
    }
    Ok(out)
}

/// 2 x 2 box filter
pub fn down(px: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (ow, oh) = (w / 2, h / 2);
    let mut o = vec![0u8; (ow * oh * 4) as usize];
    for y in 0..oh {
        for x in 0..ow {
            for ch in 0..4 {
                let mut s = 0u32;
                for dy in 0..2 {
                    for dx in 0..2 {
                        s += px[(((y * 2 + dy) * w + x * 2 + dx) * 4 + ch) as usize] as u32;
                    }
                }
                o[((y * ow + x) * 4 + ch) as usize] = ((s + 2) / 4) as u8;
            }
        }
    }
    o
}

/// RGBA rows as a PNG (img_png takes B, G, R, x)
pub fn png(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut bgrx = Vec::with_capacity(rgba.len());
    for p in rgba.chunks_exact(4) {
        bgrx.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    img_png::encode(&bgrx, w as usize, h as usize, w as usize * 4, false)
}

/// cells of w x h side by side, `cols` a row, a 4-pixel seam
pub fn sheet(cells: &[Vec<u8>], w: u32, h: u32, cols: u32) -> (Vec<u8>, u32, u32) {
    let rows = (cells.len() as u32).div_ceil(cols);
    let seam = 4u32;
    let (sw, sh) = (cols * w + (cols - 1) * seam, rows * h + (rows - 1) * seam);
    let mut img = vec![50u8; (sw * sh * 4) as usize];
    for (i, cell) in cells.iter().enumerate() {
        let (ox, oy) = ((i as u32 % cols) * (w + seam), (i as u32 / cols) * (h + seam));
        for y in 0..h {
            let src = &cell[(y * w * 4) as usize..((y + 1) * w * 4) as usize];
            let at = (((oy + y) * sw + ox) * 4) as usize;
            img[at..at + src.len()].copy_from_slice(src);
        }
    }
    (img, sw, sh)
}

/// a camera: `view` 0 the side (from the figure's left, +X), 1 the front (+Z), 2 three-quarter, 3 from above behind a
/// figure facing `heading`
fn camera(view: u32, centre: Vec3, heading: f64, aspect: f64) -> Camera {
    let c = centre.to_array();
    match view {
        0 | 1 => {
            let eye = if view == 0 { [c[0] + 10.0, c[1], c[2]] } else { [c[0], c[1], c[2] + 10.0] };
            let mut cam = Camera::look_at(eye, c, [0.0, 1.0, 0.0], 0.5, aspect, 0.1, 30.0);
            cam.ortho = Some(2.3);
            cam
        }
        2 => Camera::look_at([c[0] + 2.4, c[1] + 0.7, c[2] + 3.0], [c[0], c[1] - 0.02, c[2]], [0.0, 1.0, 0.0], 0.6, aspect, 0.1, 100.0),
        _ => {
            let back = anim::turn_y(Vec3::new(-2.0, 2.4, -4.6), heading);
            Camera::look_at([c[0] + back.x, c[1] + back.y, c[2] + back.z], [c[0], c[1] - 0.3, c[2]], [0.0, 1.0, 0.0], 0.65, aspect, 0.1, 200.0)
        }
    }
}

struct Studio {
    r: Renderer,
    off: Off,
    cube: MeshId,
    parts: Vec<FigurePart>,
    ground: MaterialId,
    step: MaterialId,
    w: u32,
    h: u32,
}

impl Studio {
    fn new(dev: &Device, w: u32, h: u32) -> Result<Studio> {
        let mut r = Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm))?;
        r.set_size(w * 2, h * 2)?;
        let off = Off::new(dev, w * 2, h * 2)?;
        let cube = cube(&mut r)?;
        let parts = figure_parts(&mut r, cube)?;
        let ground = toon_material(&mut r, [0.55, 0.62, 0.45])?;
        let step = toon_material(&mut r, [0.62, 0.55, 0.48])?;
        Ok(Studio { r, off, cube, parts, ground, step, w, h })
    }

    /// one picture of the figure posed by `model` at `place`, with boxes (centre, size) as ground
    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, place: &game::Transform, model: &[Transform], boxes: &[(Vec3, Vec3, bool)], view: u32, centre: Vec3, heading: f64) -> Result<Vec<u8>> {
        let mut s = Scene::new(&self.r)?;
        let fig = Figure::add(&mut s, self.parts.clone(), place, model)?;
        for &(c, size, step) in boxes {
            let t = render3d::Transform { pos: c.to_array(), rot: [0.0, 0.0, 0.0, 1.0], scale: [size.x as f32, size.y as f32, size.z as f32] };
            s.add(render3d::Instance { mesh: self.cube, material: if step { self.step } else { self.ground }, transform: t })?;
        }
        s.set_camera(&camera(view, centre, heading, self.w as f64 / self.h as f64));
        s.set_sun(&Sun { direction: [0.4, 0.9, 0.6], color: [0.8 * core::f32::consts::PI; 3], ambient: [0.3; 3] });
        s.set_shadows(Some(&Shadows { cascades: 2, size: 2048, distance: 30.0, split: 0.5, reach: 30.0 }))?;
        s.set_outline(Some(&Outline::new(3, [0.05, 0.05, 0.07, 1.0])))?;
        let big = self.off.shot(&mut self.r, &mut s)?;
        fig.remove(&mut s)?;
        Ok(down(&big, self.w * 2, self.h * 2))
    }
}

fn ground_slab() -> (Vec3, Vec3, bool) {
    (Vec3::new(0.0, -0.05, 0.0), Vec3::new(6.0, 0.1, 6.0), false)
}

/// the frames of a looping clip sampled in place (root held over the origin), drawn from the side and the front
fn cycle_sheet(st: &mut Studio, clip: usize, frames: u32) -> Result<(Vec<u8>, u32, u32)> {
    let sk = figure::skeleton();
    let clips = figure::clips();
    let c = &clips[clip];
    let mut pose = Pose::default();
    let mut model = Vec::new();
    let mut cells = Vec::new();
    for view in 0..2 {
        for k in 0..frames {
            c.sample(&sk, c.duration() * k as f64 / frames as f64, Wrap::Loop, &mut pose);
            sk.model(&pose, &mut model);
            cells.push(st.draw(&game::Transform::IDENTITY, &model, &[ground_slab()], view, Vec3::new(0.0, 0.95, 0.0), 0.0)?);
        }
    }
    Ok(sheet(&cells, st.w, st.h, frames))
}

fn extras(st: &mut Studio) -> Result<(Vec<u8>, u32, u32)> {
    let sk = figure::skeleton();
    let clips = figure::clips();
    let mut pose = Pose::default();
    let mut model = Vec::new();
    let mut cells = Vec::new();
    let centre = Vec3::new(0.0, 0.95, 0.0);
    // idle at 0 and 1.3 s, wave on top of idle at 0 and 0.4 s (the forearm at its two ends; three-quarter view)
    let mut layer = Pose::default();
    let mask = anim::Mask::subtree(&sk, figure::UPPER_ARM_R);
    for (t, wave) in [(0.0, false), (1.3, false), (0.0, true), (0.4, true)] {
        clips[figure::IDLE].sample(&sk, t, Wrap::Loop, &mut pose);
        if wave {
            clips[figure::WAVE].sample(&sk, t, Wrap::Loop, &mut layer);
            anim::blend::blend_masked(&mut pose, &layer, 1.0, &mask);
        }
        sk.model(&pose, &mut model);
        cells.push(st.draw(&game::Transform::IDENTITY, &model, &[ground_slab()], 2, centre, 0.0)?);
    }
    // the turn: the figure moved by its root motion (halfway, at the end)
    for t in [0.45, 0.9] {
        let c = &clips[figure::TURN];
        let m = c.root_motion(0.0, t, Wrap::Clamp);
        c.sample(&sk, t, Wrap::Clamp, &mut pose);
        sk.model(&pose, &mut model);
        let place = game::Transform::new(m.translation, anim::from_yaw(m.yaw));
        cells.push(st.draw(&place, &model, &[ground_slab()], 2, centre, 0.0)?);
    }
    // IK: standing with the left foot on a step 20 cm high (the walker's foot planting on a box)
    let mut w = Walker::new();
    w.plant = false;
    w.step(1.0 / 60.0);
    let mut pose = w.pose.clone();
    let mut model = w.model.clone();
    let lift = 0.2;
    sk.model(&pose, &mut model);
    let a = model[figure::FOOT_L].pos;
    let knee = model[figure::LOWER_LEG_L].pos;
    let _ = anim::ik::two_bone(&sk, &mut pose, &mut model, anim::ik::TwoBone { upper: figure::UPPER_LEG_L, lower: figure::LOWER_LEG_L, end: figure::FOOT_L },
                               Vec3::new(a.x, a.y + lift, a.z), knee + Vec3::new(0.0, 0.0, 1.0), 1.0);
    let step = (Vec3::new(0.25, lift * 0.5, 0.05), Vec3::new(0.4, lift, 0.6), true);
    cells.push(st.draw(&game::Transform::IDENTITY, &model, &[ground_slab(), step], 2, centre, 0.0)?);
    // the look: the head (and a little of the torso) toward a point up left, within 70 / 35 degrees
    clips[figure::IDLE].sample(&sk, 0.0, Wrap::Loop, &mut pose);
    sk.model(&pose, &mut model);
    let head = anim::ik::LookAt { bone: figure::HEAD, forward: Vec3::Z, up: Vec3::Y, max_yaw: 1.22, max_pitch: 0.61 };
    let torso = anim::ik::LookAt { bone: figure::TORSO, forward: Vec3::Z, up: Vec3::Y, max_yaw: 0.44, max_pitch: 0.17 };
    let _ = anim::ik::look_chain(&sk, &mut pose, &mut model, &[(torso, 0.3), (head, 1.0)], Vec3::new(2.0, 2.6, 1.0), 1.0);
    cells.push(st.draw(&game::Transform::IDENTITY, &model, &[ground_slab()], 2, centre, 0.0)?);
    Ok(sheet(&cells, st.w, st.h, 4))
}

/// the checksum's walker from above behind at 8 moments of its 20 s
fn motion(st: &mut Studio) -> Result<(Vec<u8>, u32, u32)> {
    let mut w = Walker::new();
    let mut cells = Vec::new();
    let marks = [60, 150, 240, 330, 420, 540, 690, 900];
    let mut k = 0;
    for step in 0..=900 {
        crate::checksum::script(&mut w, step);
        w.step(1.0 / 60.0);
        if marks.get(k) == Some(&step) {
            k += 1;
            let place = game::Transform::new(w.pos, anim::from_yaw(w.heading));
            // the ground under the figure: columns of 1 m along the uneven ground, in a chequer
            let mut boxes = Vec::new();
            for i in -6..=6 {
                for j in -6..=6 {
                    let (x, z) = (anim::floor(w.pos.x) + i as f64, anim::floor(w.pos.z) + j as f64);
                    let g = figure::ground(x + 0.5, z + 0.5);
                    boxes.push((Vec3::new(x + 0.5, g - 0.5, z + 0.5), Vec3::new(1.0, 1.0, 1.0), (i + j) % 2 == 0));
                }
            }
            cells.push(st.draw(&place, &w.model, &boxes, 3, w.pos + Vec3::new(0.0, 0.95, 0.0), w.heading)?);
        }
    }
    Ok(sheet(&cells, st.w, st.h, 4))
}

pub fn run(dir: &str) -> i32 {
    let (dev, name) = match device() {
        Ok(d) => d,
        Err(e) => {
            out(&format!("animtest --pictures: keine GPU: {e}\n"));
            return 1;
        }
    };
    out(&format!("animtest --pictures: {name}\n"));
    let res = (|| -> Result<Vec<(&'static str, (Vec<u8>, u32, u32))>> {
        let mut st = Studio::new(&dev, 192, 280)?;
        let walk = cycle_sheet(&mut st, figure::WALK, 8)?;
        let run = cycle_sheet(&mut st, figure::RUN, 8)?;
        let mut wide = Studio::new(&dev, 320, 280)?;
        let ex = extras(&mut wide)?;
        let mo = motion(&mut wide)?;
        Ok(vec![("gehen.png", walk), ("laufen.png", run), ("extras.png", ex), ("bewegung.png", mo)])
    })();
    match res {
        Ok(files) => {
            let mut failed = 0;
            for (file, (img, w, h)) in files {
                let path = format!("{}/{}", dir.trim_end_matches(['/', '\\']), file);
                if plat::write_file(&path, &png(&img, w, h)) {
                    out(&format!("  {path} ({w} x {h})\n"));
                } else {
                    out(&format!("  {path}: nicht geschrieben\n"));
                    failed += 1;
                }
            }
            if failed > 0 { 1 } else { 0 }
        }
        Err(e) => {
            out(&format!("animtest --pictures: {e}\n"));
            1
        }
    }
}
