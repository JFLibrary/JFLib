// motionsheet -- (GAME2 quality round 2) the inspection sheet of the motion check (Bewegungsbogen): for each group of
// findings a tile with a caption (its number, the kind, the pose, mm or %, the bones) and two views from one camera:
// the figure at rest and in the pose, light grey with the finding's region orange, the bones the pose turns drawn
// over it as bones in blue (for a finding of the weights at rest the bones it names), and a red ring at the worst
// place (where it lies at rest and in the pose).  The camera looks at the place along the surface's normal there,
// slightly from above, at a distance that frames the region in both views.  Twelve tiles to a page
// (bewegungsbogen_1.png, _2.png, ...), at most MAX_SHOWN groups (the list bewegung.txt has every finding).  Drawn
// offscreen through render3d at twice the size and averaged down, like the fit check's sheet (fitsheet.rs).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::{Mesh, Vec3};
use gpu::*;
use render3d::{Camera, Instance, MaterialId, MeshId, Renderer, RendererDesc, Scene, Sun, Transform};
use ui::Style;

use crate::fitsheet::{SUPER, down, mat, project, ring};
use crate::host::Model;
use crate::motion::{Body, Finding, Kind, Outcome};
use crate::motiongeom::{gv, pv};
use crate::motionreport as rep;
use crate::render::{Off, png, upload};

/// one view of a tile
const VW: u32 = 420;
const VH: u32 = 300;
/// the caption above the views
const CAP: u32 = 58;
const COLS: u32 = 2;
const ROWS: u32 = 6;
/// the groups drawn at most
pub const MAX_SHOWN: usize = 240;
const FOV: f64 = 40.0;
const BLUE: [u8; 3] = [30, 90, 235];

/// the body's surface in a pose as a mesh with flat normals (points: the posed points)
fn surface(b: &Body, pts: &[Vec3], only: Option<&[bool]>, lift: f64) -> Mesh {
    let mut pos = Vec::new();
    for t in &b.tris {
        if let Some(mask) = only {
            if !t.iter().any(|&c| mask[c as usize]) {
                continue;
            }
        }
        let c = [pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]];
        let n = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or_zero() * lift;
        pos.extend_from_slice(&[c[0] + n, c[1] + n, c[2] + n]);
    }
    let idx: Vec<u32> = (0..pos.len() as u32).collect();
    Mesh::from_triangles(pos, idx).map(|m| m.flat()).unwrap_or_default()
}

/// a filled disc of radius r (pixels) in colour c
fn disc(img: &mut [u8], w: u32, h: u32, cx: f64, cy: f64, r: f64, c: [u8; 3]) {
    let reach = (r + 1.0) as i64;
    for y in (cy as i64 - reach)..=(cy as i64 + reach) {
        for x in (cx as i64 - reach)..=(cx as i64 + reach) {
            if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
                continue;
            }
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            let cover = (r + 0.5 - geom::math::sqrt(dx * dx + dy * dy)).clamp(0.0, 1.0);
            if cover > 0.0 {
                let at = ((y as u32 * w + x as u32) * 4) as usize;
                for k in 0..3 {
                    img[at + k] = (img[at + k] as f64 * (1.0 - cover) + c[k] as f64 * cover + 0.5) as u8;
                }
            }
        }
    }
}

/// a solid line `width` pixels wide
fn stroke(img: &mut [u8], w: u32, h: u32, a: (f64, f64), b: (f64, f64), width: f64, c: [u8; 3]) {
    let len = geom::math::sqrt((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1));
    let n = (len * 2.0) as usize + 1;
    for k in 0..=n {
        let t = k as f64 / n as f64;
        disc(img, w, h, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, width * 0.5, c);
    }
}

/// a bone as drawn by modelling tools: a long diamond from its head to its tail, outlined, with a dot at the head
fn bone(img: &mut [u8], cam: &Camera, head: Vec3, tail: Vec3) {
    let (Some(h), Some(t)) = (project(cam, VW, VH, head), project(cam, VW, VH, tail)) else { return };
    let (dx, dy) = (t.0 - h.0, t.1 - h.1);
    let len = geom::math::sqrt(dx * dx + dy * dy);
    if len < 1.0 {
        disc(img, VW, VH, h.0, h.1, 3.0, BLUE);
        return;
    }
    let (nx, ny) = (-dy / len, dx / len);
    let wdt = (len * 0.12).clamp(2.0, 9.0);
    let m = (h.0 + dx * 0.18, h.1 + dy * 0.18);
    let s1 = (m.0 + nx * wdt, m.1 + ny * wdt);
    let s2 = (m.0 - nx * wdt, m.1 - ny * wdt);
    for (a, b) in [(h, s1), (s1, t), (t, s2), (s2, h)] {
        stroke(img, VW, VH, a, b, 2.2, BLUE);
    }
    disc(img, VW, VH, h.0, h.1, 3.5, BLUE);
}

/// the caption of a group shown by finding n (0-based) of `count`
fn caption(model: &Model, o: &Outcome, g: usize, n: usize, count: usize, range: (f64, f64), poses: &[String], f: &Finding) -> [String; 3] {
    let k = f.kind;
    let list = if poses.len() > 3 { format!("{} und {} weiteren", poses[..3].join(", "), poses.len() - 3) } else { poses.join(", ") };
    let many = if count > 1 { format!("   ({} mal in {}, {} bis {}; gezeigt Nr. {})", count, list, rep::amount(k, range.0), rep::amount(k, range.1), n + 1) } else { format!("   (Nr. {})", n + 1) };
    let pose = &o.poses[f.show];
    let head = format!("{}  {}  {}  in {}{}", g, k.text(), rep::amount(k, f.amount), o.poses[f.pose].name, many);
    let region = if k == Kind::Penetrates { model.parts[f.region as usize].name.clone() } else { format!("{} ({})", rep::bone(o, f.body, f.region), model.parts[f.part as usize].name) };
    let blue: Vec<String> = blue_bones(o, f).iter().map(|&b| o.bodies[f.body].names[b].clone()).collect();
    let shown = if blue.len() > 5 { format!("{} und {} weitere", blue[..5].join(", "), blue.len() - 5) } else { blue.join(", ") };
    let mut who = format!("orange: {}; blau (bewegt): {}", region, if blue.is_empty() { String::from("-") } else { shown });
    let culprits: Vec<String> = f.bones.iter().filter(|b| b.1 > 0.0).map(|(j, w)| format!("{} {} %", rep::bone(o, f.body, *j), rep::pct(*w))).collect();
    if !culprits.is_empty() && matches!(k, Kind::Drift | Kind::Lag | Kind::Leak) {
        who.push_str(&format!("; Gewichte: {}", culprits.join(", ")));
    }
    if let Some(b) = f.other {
        let other = if k == Kind::Penetrates { model.parts[b as usize].name.clone() } else { rep::bone(o, f.body, b) };
        who.push_str(&format!("; in: {}", other));
    }
    let r = |x: f64| geom::fnum(geom::math::floor(x * 1000.0 + 0.5) / 1000.0);
    [head, who, format!("links Ruhe, rechts {} ({}); rot: die Stelle bei ({}, {}, {}) m", pose.name, pose.title, r(f.at.x), r(f.at.y), r(f.at.z))]
}

/// the bones a tile draws blue: those the shown pose turns (for a finding at rest in the pose its sheet shows: those
/// it names, and what the pose turns of them)
fn blue_bones(o: &Outcome, f: &Finding) -> Vec<usize> {
    let p = &o.poses[f.show];
    let mut v: Vec<usize> = p.moved.clone();
    if f.kind.at_rest() {
        v.retain(|&b| f.bones.iter().any(|x| x.0 as usize == b) || b == f.region as usize);
        for x in &f.bones {
            if !v.contains(&(x.0 as usize)) {
                v.push(x.0 as usize);
            }
        }
        v.sort_unstable();
    }
    v
}

/// where a finding lies in the pose its tile shows: a finding of the weights at rest at its point as that pose moves
/// it
fn pose_place(o: &Outcome, f: &Finding) -> Vec3 {
    if f.kind.at_rest() { o.posed[f.show][f.point as usize] } else { f.at_pose }
}

/// the camera of a tile: the targets of the two views (at rest, in the pose), the direction to the eye and its
/// distance.  One camera: the same direction and distance for both; one target too, unless the place moves farther
/// than the view reaches (a hand raised to the cap): then each view looks at its own place.
fn camera_of(o: &Outcome, f: &Finding) -> ([Vec3; 2], Vec3, f64, f64) {
    let b = &o.bodies[f.body];
    let posed = &o.posed[f.show];
    let at_pose = pose_place(o, f);
    // the region's extent near the place, in each view
    let mut ext = [(f.at, f.at), (at_pose, at_pose)];
    for &v in &f.points {
        for (k, (p, c)) in [(b.pos[v as usize], f.at), (posed[v as usize], at_pose)].into_iter().enumerate() {
            if (p - c).length() < 0.35 {
                ext[k].0 = ext[k].0.min(p);
                ext[k].1 = ext[k].1.max(p);
            }
        }
    }
    let size = (ext[0].1 - ext[0].0).length().max((ext[1].1 - ext[1].0).length());
    // the normal at the place: the faces around its point, in the pose and at rest
    let mut n = Vec3::ZERO;
    for t in &b.tris {
        if t.contains(&f.point) {
            for pts in [posed.as_slice(), b.pos.as_slice()] {
                let c = [pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]];
                n = n + (c[1] - c[0]).cross(c[2] - c[0]).normalize_or_zero();
            }
        }
    }
    let up = Vec3::new(0.0, 1.0, 0.0);
    let mut d = (n.normalize_or_zero() + up * 0.35).normalize_or_zero();
    if d.length_sq() == 0.0 {
        d = Vec3::new(0.3, 0.4, 1.0).normalize_or_zero();
    }
    let moved = (at_pose - f.at).length();
    let mut reach = (size * 0.6).clamp(0.08, 1.2);
    let targets = if moved < reach {
        reach = (reach + moved * 0.5).min(1.2);
        let m = (f.at + at_pose) * 0.5;
        [m, m]
    } else {
        [f.at, at_pose]
    };
    let half = geom::math::sin_cos_deg(FOV * 0.5);
    (targets, d, reach / (half.0 / half.1), reach)
}

/// Draw the sheet's pages into `dir` (ending in "/"): bewegungsbogen_N.png; their names.  Err with the reason when
/// there is no GPU.
pub fn write(dir: &str, model: &Model, o: &Outcome) -> core::result::Result<Vec<String>, String> {
    if o.findings.is_empty() {
        return Ok(Vec::new());
    }
    let inst = gpu::Instance::with(&InstanceDesc { app_name: "modeltool", validate: false }).map_err(|e| format!("keine GPU: {e}"))?;
    let adapter = inst.adapter().map_err(|e| format!("keine GPU: {e}"))?;
    let dev = adapter.create_device(&DeviceDesc::DEFAULT).map_err(|e| format!("GPU: {e}"))?;
    let pages = draw(&dev, model, o).map_err(|e| format!("Zeichnen: {e}"))?;
    let mut names = Vec::new();
    for (k, page) in pages.iter().enumerate() {
        let n = format!("bewegungsbogen_{}.png", k + 1);
        let _ = plat::write_file(&format!("{dir}{n}"), page);
        names.push(n);
    }
    Ok(names)
}

/// the bones' heads and tails in a pose (world)
fn bones_posed(b: &Body, pose: &anim::Pose) -> Vec<(Vec3, Vec3)> {
    let mut tf = Vec::new();
    b.sk.model(pose, &mut tf);
    (0..b.names.len())
        .map(|j| {
            let h = gv(tf[j].pos);
            let t = h + gv(tf[j].rot.rotate(pv(b.ltail[j] - b.lhead[j])));
            (b.obj.place.apply(h), b.obj.place.apply(t))
        })
        .collect()
}

fn draw(dev: &Device, model: &Model, o: &Outcome) -> Result<Vec<Vec<u8>>> {
    let (w, h) = (VW * SUPER, VH * SUPER);
    let mut r = Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm))?;
    r.set_size(w, h)?;
    let mut off = Off::new(dev, w, h)?;
    let grey = mat(&mut r, [0.8, 0.8, 0.78], 1.0)?;
    let orange = mat(&mut r, [0.98, 0.5, 0.08], 1.0)?;
    let sun = Sun { direction: [0.45, 0.8, 0.55], color: [2.4, 2.35, 2.2], ambient: [0.55; 3] };
    let st = &style::STYLE;
    let mut text = text::Text::new(st.fonts(), st.font_names());
    // the surfaces of the poses the tiles show, each once: (pose index or usize::MAX for a body's rest, the mesh)
    let mut meshes: Vec<((usize, usize), Option<MeshId>)> = Vec::new();
    let gs = rep::groups(o);
    let shown = gs.len().min(MAX_SHOWN);
    let tile_w = VW * 2 + 6;
    let tile_h = CAP + VH;
    let gap = 10u32;
    let page_w = COLS * tile_w + (COLS + 1) * gap;
    let per_page = (COLS * ROWS) as usize;
    let mut pages = Vec::new();
    let mut k0 = 0;
    while k0 < shown {
        let count = (shown - k0).min(per_page);
        let rows = (count as u32).div_ceil(COLS);
        let page_h = rows * tile_h + (rows + 1) * gap;
        let mut page = vec![255u8; (page_w * page_h * 4) as usize];
        for px in page.chunks_exact_mut(4) {
            px.copy_from_slice(&[226, 228, 232, 255]);
        }
        for t in 0..count {
            let grp = &gs[k0 + t];
            let f = &o.findings[grp.shown];
            let b = &o.bodies[f.body];
            let (targets, dir, dist, reach) = camera_of(o, f);
            let mut mask = vec![false; b.pos.len()];
            for &v in &f.points {
                mask[v as usize] = true;
            }
            let blue = blue_bones(o, f);
            let mut views: Vec<Vec<u8>> = Vec::new();
            for posed in [false, true] {
                let target = targets[posed as usize];
                let eye = target + dir * dist;
                let cam = Camera::look_at(eye.into(), target.into(), if geom::math::abs(dir.y) > 0.95 { [0.0, 0.0, -1.0] } else { [0.0, 1.0, 0.0] }, FOV * core::f64::consts::PI / 180.0, VW as f64 / VH as f64, (dist * 0.02).max(0.004), dist * 60.0 + 50.0);
                let key = (f.body, if posed { f.show } else { usize::MAX });
                let pts: &[Vec3] = if posed { &o.posed[f.show] } else { &b.pos };
                let id = match meshes.iter().find(|m| m.0 == key) {
                    Some(m) => m.1,
                    None => {
                        let id = upload(&mut r, &surface(b, pts, None, 0.0))?;
                        meshes.push((key, id));
                        id
                    }
                };
                let lift = (dist * 0.0015).clamp(0.0002, 0.002);
                let hi_id = upload(&mut r, &surface(b, pts, Some(&mask), lift))?;
                let mut scene = Scene::new(&r)?;
                let place = |m: MaterialId, id: Option<MeshId>, scene: &mut Scene| -> Result<()> {
                    if let Some(id) = id {
                        scene.add(Instance { mesh: id, material: m, transform: Transform::at([0.0; 3]) })?;
                    }
                    Ok(())
                };
                place(grey, id, &mut scene)?;
                place(orange, hi_id, &mut scene)?;
                scene.set_camera(&cam);
                scene.set_sun(&sun);
                let big = off.shot_clear(&mut r, &mut scene, [0.62, 0.72, 0.84, 1.0])?;
                let mut img = down(&big, w, h);
                // the bones, at rest or posed
                let ends = if posed { bones_posed(b, &o.poses[f.show].pose) } else { b.head.iter().zip(&b.tail).map(|(&x, &y)| (x, y)).collect() };
                // (the bones near the place: a turned spine does not cross the close-up of a finger)
                for &j in &blue {
                    if crate::motiongeom::seg_dist(target, ends[j].0, ends[j].1).0 < 1.5 * reach {
                        bone(&mut img, &cam, ends[j].0, ends[j].1);
                    }
                }
                let at = if posed { pose_place(o, f) } else { f.at };
                if let Some(a) = project(&cam, VW, VH, at) {
                    ring(&mut img, VW, VH, a.0, a.1, 11.0, 3.0, [235, 30, 30]);
                }
                views.push(img);
            }
            let (col, row) = (t as u32 % COLS, t as u32 / COLS);
            let (ox, oy) = (gap + col * (tile_w + gap), gap + row * (tile_h + gap));
            for (v, img) in views.iter().enumerate() {
                let x0 = ox + v as u32 * (VW + 6);
                for y in 0..VH {
                    let src = &img[(y * VW * 4) as usize..((y + 1) * VW * 4) as usize];
                    let at = (((oy + CAP + y) * page_w + x0) * 4) as usize;
                    page[at..at + src.len()].copy_from_slice(src);
                }
            }
            let lines = caption(model, o, k0 + t + 1, grp.shown, grp.members.len(), rep::range_of(o, grp), &rep::group_poses(o, grp), f);
            let mut sf = gfx::Surface::new(tile_w as i32, CAP as i32, gfx::FMT_XRGB);
            let mut dc = gfx::Dc::new(tile_w as i32, CAP as i32);
            dc.begin(&sf);
            dc.clear(&mut sf, 0xFFFF_FFFF);
            dc.set_color(0xFF10_1010);
            text.set_font(text::FONT_BOLD, 14 << 8);
            text.draw(&mut dc, &mut sf, 6, 17, lines[0].as_bytes());
            text.set_font(text::FONT_REG, 13 << 8);
            text.draw(&mut dc, &mut sf, 6, 35, lines[1].as_bytes());
            dc.set_color(0xFF50_5050);
            text.draw(&mut dc, &mut sf, 6, 52, lines[2].as_bytes());
            dc.end();
            for y in 0..CAP {
                for x in 0..tile_w {
                    let s = (y as i32 * sf.stride + x as i32 * 4) as usize;
                    let at = (((oy + y) * page_w + ox + x) * 4) as usize;
                    page[at] = sf.px[s + 2];
                    page[at + 1] = sf.px[s + 1];
                    page[at + 2] = sf.px[s];
                    page[at + 3] = 255;
                }
            }
        }
        pages.push(png(&page, page_w, page_h));
        k0 += count;
    }
    Ok(pages)
}
