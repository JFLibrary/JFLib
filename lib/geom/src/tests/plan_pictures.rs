// pictures of plan for review: streets grey (junctions darker), blocks in pale colours, parcels outlined (corner
// parcels a shade darker, yard land hatched pale), centre lines thin, nodes marked (crossings red, junctions
// orange, dead ends blue), water blue, bridge decks brown.  Drawn with lib/gfx's rasterizer into PNG files in
// the folder named by the environment variable GEOM_PLAN_PICTURES (nothing happens without it):
//
//   GEOM_PLAN_PICTURES=C:\pictures cargo test -p jflib-geom --lib plan_pictures

extern crate std;

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use gfx::path::Path;
use gfx::raster::Raster;
use gfx::{Dc, FMT_XRGB, RULE_NONZERO, Surface};

use crate::plan::*;

const PI: f64 = core::f64::consts::PI;

struct Canvas {
    sf: Surface,
    dc: Dc,
    ras: Raster,
    path: Path,
    lo: Pt,
    scale: f64,
    h: i32,
}

impl Canvas {
    fn new(lo: Pt, hi: Pt, px_per_m: f64) -> Canvas {
        let w = ((hi[0] - lo[0]) * px_per_m).ceil() as i32 + 1;
        let h = ((hi[1] - lo[1]) * px_per_m).ceil() as i32 + 1;
        let sf = Surface::new(w, h, FMT_XRGB);
        let mut dc = Dc::new(w, h);
        dc.begin(&sf);
        let mut c = Canvas { sf, dc, ras: Raster::default(), path: Path::default(), lo, scale: px_per_m, h };
        c.dc.clear(&mut c.sf, 0xFFF3_F0E6);
        c
    }

    fn px(&self, p: Pt) -> (f32, f32) {
        (((p[0] - self.lo[0]) * self.scale) as f32, (self.h as f64 - (p[1] - self.lo[1]) * self.scale) as f32)
    }

    fn fill(&mut self, contours: &[Vec<Pt>], argb: u32) {
        self.path.begin(&self.dc);
        for c in contours {
            for (i, &p) in c.iter().enumerate() {
                let (x, y) = self.px(p);
                if i == 0 { self.path.move_f(x, y) } else { self.path.line_f(x, y) }
            }
            self.path.close();
        }
        self.dc.set_color(argb);
        self.path.fill(&mut self.ras, &self.dc, &mut self.sf, RULE_NONZERO);
    }

    fn line(&mut self, pts: &[Pt], closed: bool, width_px: f32, argb: u32) {
        if pts.len() < 2 {
            return;
        }
        self.path.begin(&self.dc);
        for (i, &p) in pts.iter().enumerate() {
            let (x, y) = self.px(p);
            if i == 0 { self.path.move_f(x, y) } else { self.path.line_f(x, y) }
        }
        if closed {
            self.path.close();
        }
        self.dc.set_color(argb);
        self.path.stroke(&mut self.ras, &self.dc, &mut self.sf, (width_px * 256.0) as i32, gfx::JOIN_ROUND | (gfx::CAP_ROUND << 4));
    }

    fn ring(&mut self, p: Pt, r_px: f64, width_px: f32, argb: u32) {
        let r = r_px / self.scale;
        let pts: Vec<Pt> = (0..24).map(|i| {
            let t = 2.0 * PI * i as f64 / 24.0;
            [p[0] + r * t.cos(), p[1] + r * t.sin()]
        }).collect();
        self.line(&pts, true, width_px, argb);
    }

    fn save(&self, dir: &str, name: &str) {
        let png = img_png::encode(&self.sf.px, self.sf.w as usize, self.sf.h as usize, self.sf.stride as usize, false);
        let path = std::format!("{}/{}", dir.trim_end_matches(['/', '\\']), name);
        std::fs::write(&path, png).unwrap();
        std::println!("wrote {path}");
    }
}

const PALE: [u32; 8] = [0xFFE6_D9B8, 0xFFD3_E2C0, 0xFFE8_CFC4, 0xFFCF_DCE6, 0xFFE4_E0C0, 0xFFD8_CFE4, 0xFFC8_E0D8, 0xFFEC_DCC8];

fn darker(c: u32) -> u32 {
    let f = |s: u32| ((((c >> s) & 255) * 85) / 100) << s;
    0xFF00_0000 | f(16) | f(8) | f(0)
}

// one plan: water, blocks with parcels, streets, centre lines, nodes, bridges
fn draw(c: &mut Canvas, net: &Network, st: &Streets, blocks: &[Block], water: &[Vec<Vec<Pt>>], parcels_too: bool) {
    for w in water {
        c.fill(w, 0xFF9C_C4E4);
    }
    for (i, b) in blocks.iter().enumerate() {
        let col = PALE[i % PALE.len()];
        c.fill(&b.contours, col);
        if parcels_too {
            let po = ParcelOptions { seed: i as u64 + 7, ..ParcelOptions::default() };
            let pr = parcels(b, &po).unwrap();
            // what is drawn holds: every parcel in its block, none with a defect
            let lim = crate::plan::parcels::limits(&po);
            for p in &pr.parcels {
                let inside = overlap_area(&p.contours, &b.contours).unwrap();
                assert!((inside - p.area).abs() <= 1e-6 * (1.0 + p.area), "a parcel outside its block: {} of {}", inside, p.area);
                assert_eq!(crate::plan::parcels::defect(&p.contours, &lim), None);
            }
            for r in &pr.rest {
                c.fill(r, 0xFFF7_F5EE);
            }
            for p in &pr.parcels {
                if p.corner {
                    c.fill(&p.contours, darker(col));
                }
                for ring in &p.contours {
                    c.line(ring, true, 1.0, 0xFF60_5848);
                }
                for f in &p.fronts {
                    c.line(&f.points, false, 2.0, 0xFF8A_4A2A);
                }
            }
        }
    }
    for p in &st.pieces {
        let col = match p.owner {
            Owner::Edge(_) => 0xFFB4_B4B4,
            Owner::Node(_) => 0xFF94_9494,
        };
        c.fill(&p.contours, col);
    }
    for p in &st.pieces {
        for ring in &p.contours {
            c.line(ring, true, 0.6, 0xFF70_7070);
        }
    }
    for e in &net.edges {
        c.line(&e.points, false, 0.8, 0xFFFF_FFFF);
    }
    for n in &net.nodes {
        let col = match n.kind {
            NodeKind::Crossing => 0xFFD0_2020,
            NodeKind::Junction => 0xFFE0_8010,
            NodeKind::End => 0xFF20_50C0,
            NodeKind::Joint => 0xFF40_A040,
        };
        c.ring(n.point, 5.0, 2.0, col);
    }
}

fn region(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vec<Pt>> {
    vec![vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]]
}

fn scene(dir: &str, name: &str, lines: &[Line], reg: Vec<Vec<Pt>>, water: Vec<Vec<Vec<Pt>>>, px_per_m: f64) {
    scene_view(dir, name, lines, reg, water, px_per_m, None);
}

// the same with a view box [x0, y0, x1, y1] (a close-up); None: the region's box
fn scene_view(dir: &str, name: &str, lines: &[Line], reg: Vec<Vec<Pt>>, water: Vec<Vec<Vec<Pt>>>, px_per_m: f64, view: Option<[f64; 4]>) {
    let o = Options::default();
    let net = Network::build(lines, &o).unwrap();
    let st = net.streets().unwrap();
    // the land: the region without the water
    let mut ops = vec![crate::region::Operand::closed(reg.clone())];
    for w in &water {
        ops.push(crate::region::Operand::closed(w.clone()));
    }
    let land: Vec<Vec<Pt>> = crate::region::difference(&ops, crate::region::FillRule::NonZero).unwrap().into_iter().map(|c| c.points).collect();
    let b = st.blocks(&net, Some(&land)).unwrap();
    let bb = reg[0].iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| {
        [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
    });
    let bb = view.unwrap_or(bb);
    let mut c = Canvas::new([bb[0], bb[1]], [bb[2], bb[3]], px_per_m);
    draw(&mut c, &net, &st, &b.blocks, &water, true);
    if !water.is_empty() {
        for br in bridges(&net, &st, &water).unwrap() {
            c.fill(&br.deck, 0xFFA0_7040);
            c.line(&[br.from, br.to], false, 3.0, 0xFF50_3010);
        }
    }
    let mut note = String::new();
    for i in net.issues.iter().chain(st.issues.iter()).chain(b.issues.iter()) {
        note.push_str(&i.message());
        note.push('\n');
    }
    if !note.is_empty() {
        std::println!("{name}:\n{note}");
    }
    c.save(dir, name);
}

#[test]
fn plan_pictures() {
    let Ok(dir) = std::env::var("GEOM_PLAN_PICTURES") else { return };
    let deg = |a: f64, r: f64, o: Pt| [o[0] + r * (a * PI / 180.0).cos(), o[1] + r * (a * PI / 180.0).sin()];
    // 1: a cross, a T, a Y at 30 degrees, a dead end, rounded corners
    let lines = vec![
        Line::new(vec![[0.0, 60.0], [220.0, 60.0]], 9.0).with_radius(4.0),
        Line::new(vec![[60.0, 0.0], [60.0, 140.0]], 8.0).with_radius(4.0),
        Line::new(vec![[140.0, 60.0], [140.0, 140.0]], 6.0).with_radius(3.0),
        Line::new(vec![[140.0, 140.0], deg(75.0, 70.0, [140.0, 140.0])], 6.0).with_radius(3.0),
        Line::new(vec![[140.0, 140.0], deg(105.0, 70.0, [140.0, 140.0])], 6.0).with_radius(3.0),
        Line::new(vec![[190.0, 60.0], [190.0, 20.0]], 5.0).with_radius(2.0),
    ];
    scene(&dir, "plan_cross_t_y.png", &lines, region(0.0, 0.0, 220.0, 220.0), Vec::new(), 4.0);
    // 1b: a staggered junction (side streets 4 m apart: one junction) beside two T-junctions 15 m apart
    let lines = vec![
        Line::new(vec![[0.0, 50.0], [160.0, 50.0]], 10.0).with_radius(4.0),
        Line::new(vec![[40.0, 50.0], [40.0, 100.0]], 6.0).with_radius(3.0),
        Line::new(vec![[44.0, 50.0], [44.0, 0.0]], 6.0).with_radius(3.0),
        Line::new(vec![[105.0, 50.0], [105.0, 100.0]], 6.0).with_radius(3.0),
        Line::new(vec![[120.0, 50.0], [120.0, 0.0]], 6.0).with_radius(3.0),
    ];
    scene(&dir, "plan_staggered.png", &lines, region(0.0, 0.0, 160.0, 100.0), Vec::new(), 6.0);
    // 2: a grid of 3 x 3 blocks with parcels
    let mut grid = Vec::new();
    for i in 0..4 {
        let c = 50.0 * i as f64;
        grid.push(Line::new(vec![[-20.0, c], [170.0, c]], 8.0).with_radius(3.0));
        grid.push(Line::new(vec![[c, -20.0], [c, 170.0]], 8.0).with_radius(3.0));
    }
    scene(&dir, "plan_grid.png", &grid, region(-20.0, -20.0, 170.0, 170.0), Vec::new(), 4.0);
    // 3: a ring road with radial streets, a curved street, varying widths
    let ring: Vec<Pt> = (0..72).map(|i| deg(5.0 * i as f64, 90.0, [120.0, 120.0])).collect();
    let mut lines = vec![Line::new(ring, 10.0).ring().with_radius(4.0)];
    for a in [20.0, 140.0, 260.0] {
        lines.push(Line::new(vec![deg(a, 90.0, [120.0, 120.0]), deg(a, 30.0, [120.0, 120.0])], 6.0).with_radius(3.0));
    }
    let curve: Vec<Pt> = (0..=30).map(|i| deg(200.0 + 2.0 * i as f64, 160.0, [260.0, 240.0])).collect();
    lines.push(Line::new(curve, 7.0).with_widths((0..=30).map(|i| 5.0 + 4.0 * i as f64 / 30.0).collect()).with_radius(3.0));
    scene(&dir, "plan_ring_curve.png", &lines, region(0.0, 0.0, 240.0, 240.0), Vec::new(), 3.5);
    let ring_lines = lines.clone();
    // 4: a river with two bridges and a street along its bank
    let river = Network::build(&[Line::new(vec![[-10.0, 70.0], [80.0, 90.0], [160.0, 70.0], [250.0, 95.0]], 22.0)], &Options::default())
        .unwrap()
        .streets()
        .unwrap()
        .outline()
        .unwrap();
    let lines = vec![
        Line::new(vec![[60.0, 0.0], [60.0, 200.0]], 8.0).with_radius(3.0),
        Line::new(vec![[150.0, 0.0], [190.0, 200.0]], 7.0).with_radius(3.0),
        Line::new(vec![[0.0, 30.0], [240.0, 30.0]], 6.0).with_radius(3.0),
        Line::new(vec![[0.0, 150.0], [240.0, 160.0]], 6.0).with_radius(3.0),
    ];
    scene(&dir, "plan_river_bridges.png", &lines, region(0.0, 0.0, 240.0, 200.0), vec![river], 4.0);
    // 5: a random network
    let mut s = 0x1912u64;
    let mut rnd = |a: f64, b: f64| {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        a + (b - a) * ((s.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64)
    };
    let mut lines = Vec::new();
    for _ in 0..9 {
        let (mut x, mut y, mut d) = (rnd(0.0, 240.0), rnd(0.0, 240.0), rnd(0.0, 2.0 * PI));
        let mut pts = vec![[x, y]];
        for _ in 0..3 {
            let l = rnd(30.0, 90.0);
            x += l * d.cos();
            y += l * d.sin();
            d += rnd(-0.5, 0.5);
            pts.push([x, y]);
        }
        let w = rnd(4.0, 9.0);
        lines.push(Line::new(pts, w).with_radius(rnd(1.0, 5.0)));
    }
    scene(&dir, "plan_random.png", &lines, region(0.0, 0.0, 240.0, 240.0), Vec::new(), 3.5);
    // close-ups: the cluster of crossings, the top left
    scene_view(&dir, "plan_random_zoom1.png", &lines, region(0.0, 0.0, 240.0, 240.0), Vec::new(), 10.0, Some([0.0, 95.0, 100.0, 160.0]));
    scene_view(&dir, "plan_random_zoom2.png", &lines, region(0.0, 0.0, 240.0, 240.0), Vec::new(), 10.0, Some([0.0, 160.0, 100.0, 240.0]));
    scene_view(&dir, "plan_ring_zoom.png", &ring_lines, region(0.0, 0.0, 240.0, 240.0), Vec::new(), 8.0, Some([30.0, 60.0, 130.0, 170.0]));
}
