// sheet -- the plan's checks as pictures, like modeltool's inspection sheets (Prüfbogen): for each finding a tile with
// a caption (its number as in pruefung.txt, the rule, the text, the place) and a close-up of the plan around the place,
// the plan pale, the thing the finding is about orange, the other one involved blue, the place ringed red.  Twelve tiles
// to a page (pruefbogen_1.png, _2.png, ...); befunde.png shows the whole plan with every place ringed and numbered.
// Drawn on the CPU path of render2d, so the pictures are the same bytes on every target (they are not part of any
// checksum).  Also the views of the plan's pictures: the world, the town, the market.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use render2d::{Space, Style, Unit};
use ui::Style as _;

use crate::checks::{self, Finding, Report};
use crate::draw::{self, Drawing};
use crate::geo::*;
use crate::model::*;

/// one tile's view and caption (px)
const VW: u32 = 560;
const VH: u32 = 380;
const CAP: u32 = 58;
const COLS: u32 = 2;
const ROWS: u32 = 6;
const GAP: u32 = 10;
/// how pale the rest of the plan is (of 255 towards white)
const DIM: u32 = 150;
/// the tiles drawn at most (the list names every finding)
pub const MAX_SHOWN: usize = 240;

/// the market's centre (the first square of kind market; else the middle of the plan)
pub fn market_centre(p: &Plan) -> P {
    match p.of(Kind::Square).find(|s| s.sub == 1) {
        Some(m) => centroid(&m.pts),
        None => {
            let b = p.bounds();
            [0.5 * (b[0] + b[2]), 0.5 * (b[1] + b[3])]
        }
    }
}

/// a view's box and title: the world, the town (what is built within 800 m of the market, parks, cemeteries and
/// meadows within 450 m), the old town (its lanes and the market, 30 m around), the market (its square and 70 m
/// around), all (the plan's box), or a box of its own ("x0,y0,x1,y1")
pub fn view_box(p: &Plan, view: &str) -> Option<([f64; 4], &'static str)> {
    let grow = |b: [f64; 4], m: f64| [b[0] - m, b[1] - m, b[2] + m, b[3] + m];
    match view {
        "world" => Some((p.world, "die Welt")),
        "all" => Some((p.bounds(), "der ganze Plan")),
        // the old town: its lanes and the market, 30 m around
        "oldtown" => {
            let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for it in p.items.iter().filter(|i| i.kind == Kind::Lane || i.kind == Kind::Square && i.sub == 1) {
                let r = it.reach();
                b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])];
            }
            if b[0] > b[2] {
                return None;
            }
            Some((grow(b, 30.0), "die Altstadt"))
        }
        "market" => {
            let m = p.of(Kind::Square).find(|s| s.sub == 1)?;
            Some((grow(m.bounds(), 70.0), "der Markt"))
        }
        "town" => {
            let c = market_centre(p);
            let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for it in &p.items {
                let built = matches!(it.kind, Kind::Parcel | Kind::Special | Kind::Square | Kind::Lane) || it.kind == Kind::Street && it.sub != 2;
                let green = it.kind == Kind::Green && matches!(it.sub, 0 | 2 | 3);
                let d = dist(centroid(&it.pts), c);
                if !(built && d <= 800.0 || green && d <= 450.0) {
                    continue;
                }
                let r = it.reach();
                b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])];
            }
            if b[0] > b[2] {
                return None;
            }
            Some((grow(b, 30.0), "die Stadt"))
        }
        // a box of its own: "x0,y0,x1,y1" (metres)
        _ => {
            let v: Vec<f64> = view.split(',').map(|s| s.trim().parse::<f64>()).collect::<Result<_, _>>().ok()?;
            if v.len() != 4 || !v.iter().all(|x| x.is_finite()) || v[2] <= v[0] || v[3] <= v[1] {
                return None;
            }
            Some(([v[0], v[1], v[2], v[3]], "Ausschnitt"))
        }
    }
}

fn red() -> Style {
    let mut s = Style::new(0xFFEB_1E1E);
    s.width = 3.0;
    s.unit = Unit::Px;
    s
}

/// the drawing of a plan for the sheets: pale, with the world
fn pale(p: &Plan) -> gpu::Result<Drawing> {
    let mut d = Drawing::new()?;
    d.dim = DIM;
    d.world(p.world, false)?;
    d.build(p)?;
    Ok(d)
}

/// a finding's close-up: the two things highlighted (orange, blue), the place ringed
fn close_up(d: &mut Drawing, f: &Finding) -> Vec<u8> {
    let s = &mut d.s;
    s.clear_highlights(render2d::HL_SELECTED | render2d::HL_HOVER);
    for e in d.entities(f.b) {
        let _ = d.s.set_highlight(e, render2d::HL_SELECTED);
    }
    for e in d.entities(f.a) {
        let _ = d.s.set_highlight(e, render2d::HL_HOVER);
    }
    let half = (2.6 * f.r).max(30.0);
    let cam = draw::fit([f.at[0] - half, f.at[1] - half, f.at[0] + half, f.at[1] + half], (VW, VH), 0.0);
    let ov = d.s.overlay();
    ov.clear();
    ov.circle(f.at, f.r, Space::Drawing, &red());
    let _ = d.furniture(&cam, (VW, VH), "");
    let img = draw::image(&mut d.s, &cam, VW, VH);
    d.s.overlay().clear();
    img
}

/// the sheets' pages as PNG files' bytes
pub fn pages(p: &Plan, rep: &Report) -> gpu::Result<Vec<Vec<u8>>> {
    let mut d = pale(p)?;
    let st = &style::STYLE;
    let mut text = text::Text::new(st.fonts(), st.font_names());
    let tile_w = VW;
    let tile_h = CAP + VH;
    let page_w = COLS * tile_w + (COLS + 1) * GAP;
    let shown = rep.findings.len().min(MAX_SHOWN);
    let per = (COLS * ROWS) as usize;
    let mut out = Vec::new();
    let mut k0 = 0usize;
    while k0 < shown {
        let count = (shown - k0).min(per);
        let rows = (count as u32).div_ceil(COLS);
        let page_h = rows * tile_h + (rows + 1) * GAP;
        let mut page = alloc::vec![0xE8u8; (page_w * page_h * 4) as usize];
        for t in 0..count {
            let f = &rep.findings[k0 + t];
            let img = close_up(&mut d, f);
            let (col, row) = (t as u32 % COLS, t as u32 / COLS);
            let (ox, oy) = (GAP + col * (tile_w + GAP), GAP + row * (tile_h + GAP));
            for y in 0..VH {
                let src = &img[(y * VW * 4) as usize..((y + 1) * VW * 4) as usize];
                let at = (((oy + CAP + y) * page_w + ox) * 4) as usize;
                page[at..at + src.len()].copy_from_slice(src);
            }
            let name = |id: u32| p.get(id).map_or(String::new(), checks::label);
            let mut l3 = format!("x {} m, y {} m", crate::format::shown(f.at[0]), crate::format::shown(f.at[1]));
            if f.a != 0 {
                l3.push_str(&format!("   orange: {}", name(f.a)));
            }
            if f.b != 0 {
                l3.push_str(&format!("   blau: {}", name(f.b)));
            }
            let lines = [format!("{}. {}", k0 + t + 1, f.rule.title()), clip(&f.text, 86), clip(&l3, 92)];
            let mut sf = gfx::Surface::new(tile_w as i32, CAP as i32, gfx::FMT_XRGB);
            let mut dc = gfx::Dc::new(tile_w as i32, CAP as i32);
            dc.begin(&sf);
            dc.clear(&mut sf, 0xFFFF_FFFF);
            dc.set_color(0xFF10_1010);
            text.set_font(text::FONT_BOLD, 14 << 8);
            text.draw(&mut dc, &mut sf, 6, 17, lines[0].as_bytes());
            text.set_font(text::FONT_REG, 12 << 8);
            text.draw(&mut dc, &mut sf, 6, 35, lines[1].as_bytes());
            dc.set_color(0xFF50_5050);
            text.draw(&mut dc, &mut sf, 6, 52, lines[2].as_bytes());
            dc.end();
            for y in 0..CAP {
                let s0 = (y as i32 * sf.stride) as usize;
                let at = (((oy + y) * page_w + ox) * 4) as usize;
                page[at..at + (tile_w * 4) as usize].copy_from_slice(&sf.px[s0..s0 + (tile_w * 4) as usize]);
            }
        }
        if let Some(b) = draw::png(&page, page_w, page_h) {
            out.push(b);
        }
        k0 += count;
    }
    Ok(out)
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return String::from(s);
    }
    let mut o: String = s.chars().take(n - 1).collect();
    o.push('…');
    o
}

/// the whole plan with every finding's place ringed and numbered
pub fn overview(p: &Plan, rep: &Report, w: u32, h: u32) -> gpu::Result<Vec<u8>> {
    let mut d = pale(p)?;
    let cam = draw::fit(p.bounds(), (w, h), 0.02);
    let font = d.s.add_font(draw::FONT, 0)?;
    let ts = d.s.add_text_style(&render2d::TextStyle::new(font))?;
    let rs = d.s.add_style(&Style::new(0xFFEB_1E1E))?;
    let lay = d.l.furniture;
    let ov = d.s.overlay();
    ov.clear();
    for f in &rep.findings {
        ov.circle(f.at, (12.0 * cam.scale).max(f.r), Space::Drawing, &red());
    }
    for (k, f) in rep.findings.iter().enumerate() {
        let s = format!("{}", k + 1);
        let mut t = render2d::Text::new(&s, ts, [f.at[0] + (12.0 * cam.scale).max(f.r) + 2.0 * cam.scale, f.at[1]]);
        t.height = Some(11.0 * cam.scale);
        t.valign = render2d::VAlign::Middle;
        d.s.insert(lay, rs, &render2d::Shape::Text(t))?;
    }
    let title = format!("{} – {} Befunde", p.name, rep.findings.len());
    d.furniture(&cam, (w, h), &title)?;
    Ok(draw::image(&mut d.s, &cam, w, h))
}

/// the inspection sheets of a plan into a folder: pruefbogen_N.png (the sheets of an earlier run go first: a plan with
/// fewer findings leaves none behind) and befunde.png; the number of pictures written (0: none could be)
pub fn write(p: &Plan, rep: &Report, dir: &str) -> usize {
    let mut n = 0;
    for k in 1..=(MAX_SHOWN / (COLS * ROWS) as usize + 1) {
        let f = format!("{dir}/pruefbogen_{k}.png");
        if plat::file_exists(&f) == 1 {
            let _ = plat::delete(&f);
        }
    }
    if let Ok(pg) = pages(p, rep) {
        for (k, b) in pg.iter().enumerate() {
            n += plat::write_file(&format!("{dir}/pruefbogen_{}.png", k + 1), b) as usize;
        }
    }
    if let Some(b) = overview(p, rep, 1600, 1200).ok().and_then(|img| draw::png(&img, 1600, 1200)) {
        n += plat::write_file(&format!("{dir}/befunde.png"), &b) as usize;
    }
    n
}

/// gamecad --pruefen PLAN --out DIR
pub fn cli(plan: &str, dir: &str) -> i32 {
    let p = match crate::load(plan) {
        Ok(p) => p,
        Err(e) => {
            crate::out(&format!("{e}\n"));
            return 1;
        }
    };
    let rep = checks::check(&p);
    if !plat::mkdir(dir) {
        crate::out(&format!("{dir}: der Ordner lässt sich nicht anlegen\n"));
        return 1;
    }
    let list = checks::listing(&p, &rep);
    crate::out(&list);
    let mut ok = plat::write_file(&format!("{dir}/pruefung.txt"), list.as_bytes());
    ok &= write(&p, &rep, dir) > 0;
    if !ok {
        crate::out(&format!("{dir}: nicht alles geschrieben\n"));
        return 1;
    }
    if rep.findings.is_empty() { 0 } else { 3 }
}
