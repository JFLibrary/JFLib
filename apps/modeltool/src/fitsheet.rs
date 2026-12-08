// fitsheet -- (GAME2 quality round) the inspection sheet of the fit check (Prüfbogen): for each finding a tile with
// a caption (its number as in pruefung.txt, the kind, the depth or gap, the two parts, the place) and two close-ups
// from the same camera: the pieces as they stand (every other piece light grey, glass translucent, the finding's
// piece orange, the other one blue) and the same with only the two pieces, the other one translucent ("Röntgen"), so
// what lies inside a wall shows.  The place is marked with a red ring (and the point it refers to with a yellow one)
// drawn over the picture, so it shows where it lies hidden too.  The camera looks at the place from the side of the
// fewest pieces in between (rays from the place to 18 candidate eyes) at a distance that frames the pieces involved.
// A tile per group of findings (the same kind between parts of the same names: one construction's defect, repeated
// at every window), shown by its deepest; twelve to a page (pruefbogen_1.png, _2.png, ...), at most MAX_SHOWN groups
// (the list has every finding).  Drawn
// offscreen through render3d at twice the size and averaged down; pictures are not part of any checksum.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::{Mesh, Vec3};
use gpu::*;
use render3d::{Camera, Instance, Material, MaterialDesc, MaterialId, MeshId, Renderer, RendererDesc, Scene, Sun, Transform};
use ui::Style;

use crate::export::srgb_to_linear;
use crate::fit::{Finding, Kind, Outcome, Piece};
use crate::fitgeom::Tree;
use crate::host::Model;
use crate::render::{Off, png, upload};

/// drawn at this many times the size
pub(crate) const SUPER: u32 = 2;
/// one view of a tile
const VW: u32 = 420;
const VH: u32 = 300;
/// the caption above the views
const CAP: u32 = 58;
/// tiles per page: columns and rows
const COLS: u32 = 2;
const ROWS: u32 = 6;
/// the groups drawn at most (the list names every finding)
pub const MAX_SHOWN: usize = 240;
/// the field of view of the close-ups (degrees)
const FOV: f64 = 40.0;

/// a piece as a mesh with flat normals
fn piece_mesh(p: &Piece) -> Mesh {
    let mut pos = Vec::with_capacity(p.mesh.tris.len() * 3);
    for t in &p.mesh.tris {
        pos.extend_from_slice(t);
    }
    let idx: Vec<u32> = (0..pos.len() as u32).collect();
    Mesh::from_triangles(pos, idx).map(|m| m.flat()).unwrap_or_default()
}

pub(crate) fn mat(r: &mut Renderer, c: [f64; 3], alpha: f64) -> Result<MaterialId> {
    let mut m = Material::color(srgb_to_linear(c[0]) as f32, srgb_to_linear(c[1]) as f32, srgb_to_linear(c[2]) as f32);
    m.roughness = 0.85;
    let mut d = MaterialDesc::new(m);
    if alpha < 1.0 {
        d.material.base_color[3] = alpha as f32;
        d.blend = true;
        d.double_sided = true;
    }
    r.add_material_desc(&d)
}

/// the largest extent of a box
fn extent(lo: Vec3, hi: Vec3) -> f64 {
    let s = hi - lo;
    s.x.max(s.y).max(s.z)
}

/// where a tile looks from and how far it frames: (target, eye)
fn camera_of(f: &Finding, pieces: &[Piece], tree: &Tree) -> (Vec3, Vec3) {
    let a = &pieces[f.piece_a as usize];
    let target = if f.kind == Kind::Floats { (f.at + f.to) * 0.5 } else { f.at };
    let ext_a = extent(a.lo(), a.hi());
    let reach = match f.kind {
        Kind::Penetrates => (f.amount * 5.0).max(ext_a.min(1.2) * 0.5),
        Kind::Floats => ((f.at - f.to).length() * 3.0).max(ext_a.min(1.2) * 0.6),
        // (from outside the piece it lies in: as far again as it lies deep)
        Kind::Hidden => (ext_a * 0.8).max((f.to - f.at).length() * 2.0 + ext_a * 0.5),
        Kind::Coincident => ext_a * 0.8,
        Kind::FreeEnd => ext_a.min(1.0) * 0.5,
        Kind::Open => f.amount * 1.2,
    }
    .clamp(0.12, 2.5);
    let half = geom::math::sin_cos_deg(FOV * 0.5);
    let dist = reach / (half.0 / half.1);
    // the candidate directions: eight around at 25 and 55 degrees up, from straight above, and the same four
    // slightly below; the one with the fewest pieces between the place and the eye (the two of the finding do not
    // count), then the first
    let mut dirs: Vec<Vec3> = Vec::new();
    for el in [25.0, 55.0, -15.0] {
        let n = if el < 0.0 { 4 } else { 8 };
        for k in 0..n {
            let az = 20.0 + 360.0 * k as f64 / n as f64;
            let (sa, ca) = geom::math::sin_cos_deg(az);
            let (se, ce) = geom::math::sin_cos_deg(el);
            dirs.push(Vec3::new(sa * ce, se, ca * ce));
        }
    }
    dirs.push(Vec3::new(0.05, 1.0, 0.05).normalize_or_zero());
    let skip = |c: u32| c == f.piece_a || Some(c) == f.piece_b;
    let mut best = (usize::MAX, dirs[0]);
    let mut cand: Vec<u32> = Vec::new();
    for d in &dirs {
        let eye = target + *d * dist;
        let start = target + *d * (reach * 0.15).min(0.05);
        tree.query(start.min(eye), start.max(eye), &mut cand);
        let mut hits = 0;
        for &c in &cand {
            if skip(c) {
                continue;
            }
            if pieces[c as usize].mesh.ray_hit(start, *d, dist).is_some() {
                hits += 1;
            }
        }
        if hits < best.0 {
            best = (hits, *d);
        }
    }
    (target, target + best.1 * dist)
}

/// a point on the screen of a camera (pixels of a view w x h); None behind it
pub(crate) fn project(c: &Camera, w: u32, h: u32, p: Vec3) -> Option<(f64, f64)> {
    let (eye, f, u) = (Vec3::from(c.eye), Vec3::from(c.forward), Vec3::from(c.up));
    let r = f.cross(u);
    let d = p - eye;
    let z = d.dot(f);
    if z <= 1e-6 {
        return None;
    }
    let t = geom::math::sin_cos_deg(c.fov_y * 90.0 / core::f64::consts::PI);
    let ty = t.0 / t.1;
    let sx = d.dot(r) / (z * ty * c.aspect);
    let sy = d.dot(u) / (z * ty);
    Some(((sx + 1.0) * 0.5 * w as f64, (1.0 - sy) * 0.5 * h as f64))
}

/// a ring of radius r (pixels), `width` thick, in colour c over an RGBA image w x h
pub(crate) fn ring(img: &mut [u8], w: u32, h: u32, cx: f64, cy: f64, r: f64, width: f64, c: [u8; 3]) {
    let reach = (r + width + 1.0) as i64;
    for y in (cy as i64 - reach)..=(cy as i64 + reach) {
        for x in (cx as i64 - reach)..=(cx as i64 + reach) {
            if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
                continue;
            }
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            let d = geom::math::sqrt(dx * dx + dy * dy);
            let cover = (width * 0.5 + 0.5 - geom::math::abs(d - r)).clamp(0.0, 1.0);
            if cover > 0.0 {
                let at = ((y as u32 * w + x as u32) * 4) as usize;
                for k in 0..3 {
                    img[at + k] = (img[at + k] as f64 * (1.0 - cover) + c[k] as f64 * cover + 0.5) as u8;
                }
            }
        }
    }
}

/// a line from (x0, y0) to (x1, y1), dashed, in colour c
fn line(img: &mut [u8], w: u32, h: u32, a: (f64, f64), b: (f64, f64), c: [u8; 3]) {
    let len = geom::math::sqrt((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1));
    let n = (len as usize).max(1);
    for k in 0..=n {
        if (k / 4) % 2 == 1 {
            continue;
        }
        let t = k as f64 / n as f64;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (px, py) = (x as i64 + dx, y as i64 + dy);
            if px >= 0 && py >= 0 && px < w as i64 && py < h as i64 {
                let at = ((py as u32 * w + px as u32) * 4) as usize;
                img[at..at + 3].copy_from_slice(&c);
            }
        }
    }
}

/// a box filter of SUPER x SUPER
pub(crate) fn down(px: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (ow, oh) = (w / SUPER, h / SUPER);
    let mut out = vec![0u8; (ow * oh * 4) as usize];
    for y in 0..oh {
        for x in 0..ow {
            for ch in 0..4 {
                let mut s = 0u32;
                for dy in 0..SUPER {
                    for dx in 0..SUPER {
                        s += px[(((y * SUPER + dy) * w + x * SUPER + dx) * 4 + ch) as usize] as u32;
                    }
                }
                out[((y * ow + x) * 4 + ch) as usize] = ((s + SUPER * SUPER / 2) / (SUPER * SUPER)) as u8;
            }
        }
    }
    out
}

/// the caption's lines of a group shown by finding `n` (1-based, as in pruefung.txt): group g of `count` findings from
/// `range` mm
fn caption(model: &Model, g: usize, n: usize, count: usize, range: (f64, f64), f: &Finding) -> [String; 3] {
    let mm = |x: f64| format!("{}", geom::math::floor(x * 1000.0 + 0.5) as i64);
    let many = if count > 1 { format!("   ({} mal, {} bis {} mm; gezeigt: Nr. {})", count, mm(range.0), mm(range.1), n) } else { format!("   (Nr. {})", n) };
    let name = |p: u32| format!("{} ({})", model.parts[p as usize].name, p + 1);
    let a = name(f.a);
    let b = f.b.map(name).unwrap_or_else(|| String::from(if f.kind == Kind::Floats { "Boden" } else { "" }));
    let head = match f.kind {
        Kind::Penetrates => format!("{}  durchdringt  {} mm tief{}", g, mm(f.amount), many),
        Kind::Floats => format!("{}  schwebt  {} mm Abstand{}", g, mm(f.amount), many),
        Kind::Hidden => format!("{}  verdeckt  {} mm unter der Oberfläche{}", g, mm(f.amount), many),
        Kind::Coincident => format!("{}  deckungsgleich{}", g, many),
        Kind::FreeEnd => format!("{}  Ende frei  ({} mm lang){}", g, mm(f.amount), many),
        Kind::Open => format!("{}  Öffnung leer  ({} mm){}", g, mm(f.amount), many),
    };
    let rule = f.limit.as_ref().map(|(d, _)| format!(", erlaubt {} mm", mm(*d))).unwrap_or_default();
    let who = match (f.kind, f.b.is_some() || f.kind == Kind::Floats) {
        (Kind::Penetrates, _) => format!("orange {}  in  blau {}{}", a, b, rule),
        (Kind::Floats, _) => {
            let more = if f.members.len() > 1 { format!(" (+{} Stücke)", f.members.len() - 1) } else { String::new() };
            format!("orange {}{}  zu  blau {}", a, more, b)
        }
        (Kind::Hidden | Kind::Coincident, _) => format!("orange {}  in  blau {}", a, b),
        (Kind::FreeEnd, _) => format!("orange {}  endet vor  blau {}", a, b),
        _ => format!("orange {}", a),
    };
    let r = |x: f64| geom::fnum(geom::math::floor(x * 1000.0 + 0.5) / 1000.0);
    [head, who, format!("bei ({}, {}, {}) m; rot: die Stelle, gelb: der Bezugspunkt", r(f.at.x), r(f.at.y), r(f.at.z))]
}

/// Draw the sheet's pages into `dir` (ending in "/"): pruefbogen_N.png; their names.  Err with the reason when there is
/// no GPU.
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
        let n = format!("pruefbogen_{}.png", k + 1);
        let _ = plat::write_file(&format!("{dir}{n}"), page);
        names.push(n);
    }
    Ok(names)
}

fn draw(dev: &Device, model: &Model, o: &Outcome) -> Result<Vec<Vec<u8>>> {
    let (w, h) = (VW * SUPER, VH * SUPER);
    let mut r = Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm))?;
    r.set_size(w, h)?;
    let mut off = Off::new(dev, w, h)?;
    let grey = mat(&mut r, [0.78, 0.78, 0.76], 1.0)?;
    let glass = mat(&mut r, [0.7, 0.8, 0.88], 0.3)?;
    let orange = mat(&mut r, [0.98, 0.5, 0.08], 1.0)?;
    let blue = mat(&mut r, [0.15, 0.42, 0.95], 1.0)?;
    let blue_xray = mat(&mut r, [0.15, 0.42, 0.95], 0.35)?;
    // every piece once
    let mut ids: Vec<Option<MeshId>> = Vec::with_capacity(o.pieces.len());
    for p in &o.pieces {
        ids.push(upload(&mut r, &piece_mesh(p))?);
    }
    let see_through: Vec<bool> = o.pieces.iter().map(|p| p.parts.iter().any(|&q| model.materials[model.parts[q as usize].material].alpha < 1.0)).collect();
    let boxes: Vec<(Vec3, Vec3)> = o.pieces.iter().map(|p| (p.lo(), p.hi())).collect();
    let tree = Tree::new(&boxes);
    let sun = Sun { direction: [0.45, 0.8, 0.55], color: [2.4, 2.35, 2.2], ambient: [0.55; 3] };
    let st = &style::STYLE;
    let mut text = text::Text::new(st.fonts(), st.font_names());
    // a tile per group of findings (one construction's defect, repeated), shown by its deepest
    let gs = crate::fit::groups(model, o);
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
            let n = grp.shown;
            let f = &o.findings[n];
            let (target, eye) = camera_of(f, &o.pieces, &tree);
            let dist = (eye - target).length();
            let cam = Camera::look_at(eye.into(), target.into(), if geom::math::abs((eye - target).normalize_or_zero().y) > 0.95 { [0.0, 0.0, -1.0] } else { [0.0, 1.0, 0.0] }, FOV * core::f64::consts::PI / 180.0, VW as f64 / VH as f64, (dist * 0.02).max(0.005), dist * 60.0 + 50.0);
            let mut views: Vec<Vec<u8>> = Vec::new();
            for xray in [false, true] {
                let mut scene = Scene::new(&r)?;
                for (i, id) in ids.iter().enumerate() {
                    let Some(id) = *id else { continue };
                    let i = i as u32;
                    let m = if i == f.piece_a || (f.kind == Kind::Floats && f.members.contains(&i)) {
                        orange
                    } else if Some(i) == f.piece_b {
                        if xray { blue_xray } else { blue }
                    } else if xray {
                        continue;
                    } else if see_through[i as usize] {
                        glass
                    } else {
                        grey
                    };
                    scene.add(Instance { mesh: id, material: m, transform: Transform::at([0.0; 3]) })?;
                }
                scene.set_camera(&cam);
                scene.set_sun(&sun);
                let big = off.shot_clear(&mut r, &mut scene, if xray { [0.16, 0.17, 0.2, 1.0] } else { [0.62, 0.72, 0.84, 1.0] })?;
                let mut img = down(&big, w, h);
                // the place and the point it refers to
                let pa = project(&cam, VW, VH, f.at);
                let pb = if (f.to - f.at).length() > 1e-6 { project(&cam, VW, VH, f.to) } else { None };
                if let (Some(a), Some(b)) = (pa, pb) {
                    line(&mut img, VW, VH, a, b, [250, 230, 40]);
                }
                if let Some(b) = pb {
                    ring(&mut img, VW, VH, b.0, b.1, 6.0, 2.0, [250, 230, 40]);
                }
                if let Some(a) = pa {
                    ring(&mut img, VW, VH, a.0, a.1, 11.0, 3.0, [235, 30, 30]);
                }
                views.push(img);
            }
            // the tile: caption, then the two views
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
            let lines = caption(model, k0 + t + 1, n + 1, grp.members.len(), crate::fit::range_of(o, grp), f);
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
