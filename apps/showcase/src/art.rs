// art -- the pictures the gallery draws itself: the banner of the start page, the tiles of the
// pages and the landscape the effects and the image viewer work on.  All of it is drawn with
// gfx (gradients, paths) at render time or once into a surface; there is no picture file.

use alloc::rc::Rc;
use alloc::vec::Vec;

use gfx::gradient::{grad_span, Grad, GF_DITHER, GR_NONE, GT_LINEAR};
use gfx::{Dc, Surface, FMT_PARGB, FMT_XRGB, RULE_EVENODD, RULE_NONZERO};
use ui::*;

pub const INDIGO: u32 = 0xFF3F_48CC;
pub const BLUE: u32 = 0xFF00_A2E8;
pub const GREEN: u32 = 0xFF22_B14C;
pub const ORANGE: u32 = 0xFFFF_7F27;

fn fx(v: f64) -> i32 {
    (v * 256.0) as i32
}

/// a five-pointed star around (cx, cy), radius r, turned by `turn` degrees
fn star(g: &mut Gfx, cx: f64, cy: f64, r: f64, turn: f64) {
    g.text.path.begin(g.dc);
    for i in 0..10 {
        let (s, c) = deg_sincos(turn - 90.0 + i as f64 * 36.0);
        let k = if i % 2 == 0 { r } else { r * 0.42 };
        let (x, y) = (fx(cx + c * k), fx(cy + s * k));
        if i == 0 {
            g.text.path.move_fx(x, y);
        } else {
            g.text.path.line_fx(x, y);
        }
    }
    g.text.path.close();
    g.text.path.fill(&mut g.text.ras, g.dc, g.sf, RULE_NONZERO);
}

/// the banner of the start page: the three shapes of the JFLib logo on its indigo, slowly
/// moving.  `t` is the time in ms; with reduced motion it stays 0.
pub struct Shapes {
    pub t: core::cell::Cell<u32>,
    /// the page behind the banner and the radius of its corners (px)
    pub page: core::cell::Cell<(u32, i32)>,
    /// without the three shapes in front
    pub calm: core::cell::Cell<bool>,
}

impl Draw for Shapes {
    fn draw(&self, g: &mut Gfx, r: [i32; 4]) {
        let t = self.t.get() as f64 / 1000.0;
        let (x, y, w, h) = (r[0] as f64, r[1] as f64, r[2] as f64, r[3] as f64);
        g.dc.set_color(INDIGO);
        g.dc.fill(g.sf, r[0], r[1], r[2], r[3]);
        // large quiet shapes behind
        g.dc.set_color(0x14FF_FFFF);
        star(g, x + w * 0.62, y + h * 1.02, h * 0.62, t * 2.0);
        g.shapes().fill_circle_fx(fx(x + w * 0.99), fx(y + h * 0.05), fx(h * 0.52));
        if !self.calm.get() {
            // the logo's three, each on a slow path of its own
            let u = h * 0.19;
            let bob = |p: f64| deg_sincos(t * 24.0 + p).0 * h * 0.025;
            let sq = [x + w - u * 5.4, y + h * 0.2 + bob(0.0)];
            g.dc.set_color(BLUE);
            g.shapes().fill_rrect(sq[0] as i32, sq[1] as i32, (u * 1.75) as i32, (u * 1.75) as i32, (u * 0.35) as i32);
            g.dc.set_color(GREEN);
            g.shapes().fill_circle_fx(fx(x + w - u * 2.1), fx(y + h * 0.37 + bob(120.0)), fx(u * 0.9));
            g.dc.set_color(ORANGE);
            star(g, x + w - u * 3.3, y + h * 0.73 + bob(240.0), u * 1.05, deg_sincos(t * 18.0).0 * 8.0);
        }
        // round corners: what lies between the rectangle and the rounded one takes the page's colour
        let (page, rad) = self.page.get();
        if rad > 0 {
            g.dc.set_color(page);
            g.text.path.begin(g.dc);
            g.text.path.rect_fx(r[0] << 8, r[1] << 8, r[2] << 8, r[3] << 8);
            g.text.path.rrect_fx(r[0] << 8, r[1] << 8, r[2] << 8, r[3] << 8, rad << 8);
            g.text.path.fill(&mut g.text.ras, g.dc, g.sf, RULE_EVENODD);
        }
    }
}

/// the picture of a page's tile: its group's colour and one of the logo's shapes, large and
/// cut off, a different one from tile to tile; the page's icon goes on top (ui.draw_icon)
pub struct Tile {
    pub rgb: u32,
    pub k: u32,
    pub dark: bool,
}

impl Draw for Tile {
    fn draw(&self, g: &mut Gfx, r: [i32; 4]) {
        let base = 0xFF00_0000 | self.rgb;
        let (x, y, w, h) = (r[0] as f64, r[1] as f64, r[2] as f64, r[3] as f64);
        g.dc.set_color(if self.dark { color_mix(base, 0xFF00_0000, 90) } else { base });
        g.dc.fill(g.sf, r[0], r[1], r[2], r[3]);
        g.dc.set_color(0x26FF_FFFF);
        match self.k % 3 {
            0 => {
                let s = h * 1.15;
                g.shapes().fill_rrect((x + w - s * 0.72) as i32, (y - s * 0.18) as i32, s as i32, s as i32, (s * 0.2) as i32);
            }
            1 => g.shapes().fill_circle_fx(fx(x + w - h * 0.25), fx(y + h * 0.75), fx(h * 0.72)),
            _ => star(g, x + w - h * 0.35, y + h * 0.62, h * 0.85, 12.0 * self.k as f64),
        }
    }
}

fn gradient(sf: &mut Surface, y0: i32, y1: i32, a: u32, b: u32) {
    let g = Grad { typ: GT_LINEAR, repeat: GR_NONE, flags: GF_DITHER, col_a: a, col_b: b, sx: 0.0, sy: y0 as f64, ex: 0.0, ey: y1 as f64 };
    let (w, stride) = (sf.w as usize, sf.stride as usize);
    for y in y0.max(0)..y1.min(sf.h) {
        grad_span(&mut sf.px[y as usize * stride..][..w * 4], 0, y, &g);
    }
}

/// a sunset over hills and water, w x h, always the same picture
pub fn landscape(w: i32, h: i32) -> Surface {
    let mut sf = Surface::new(w, h, FMT_XRGB);
    let (wf, hf) = (w as f64, h as f64);
    let sea = (hf * 0.66) as i32;
    gradient(&mut sf, 0, sea, 0xFF2B_3A8C, 0xFFFF_A65C);
    gradient(&mut sf, sea, h, 0xFFE8_8752, 0xFF1E_2A63);
    let mut dc = Dc::new(w, h);
    let mut path = gfx::path::Path::default();
    let mut ras = gfx::raster::Raster::default();
    // the sun and its halo
    let (cx, cy, r) = (wf * 0.64, hf * 0.47, hf * 0.085);
    for i in 0..=22 {
        // the halo: many faint discs, each smaller than the last; then the sun
        let k = 4.0 - 3.0 * (i as f64 / 22.0);
        let a = if i == 22 { 0xFFu32 } else { 7 };
        dc.set_color(a << 24 | if a == 0xFF { 0xFFF3_D6 } else { 0xFFE2_A8 });
        path.begin(&dc);
        path.ellipse_fx(fx(cx), fx(cy), fx(r * k), fx(r * k));
        path.fill(&mut ras, &dc, &mut sf, RULE_NONZERO);
    }
    // ridges from the back to the front: sums of a few sines
    let ridges: [(f64, f64, [f64; 3], u32); 3] = [
        (0.52, 0.075, [2.1, 5.3, 11.0], 0xFF8A_5A8E),
        (0.585, 0.06, [1.6, 4.1, 9.0], 0xFF56_4684),
        (0.64, 0.045, [2.7, 6.3, 13.0], 0xFF2E_3266),
    ];
    for (i, (base, amp, f, c)) in ridges.iter().enumerate() {
        dc.set_color(*c);
        path.begin(&dc);
        path.move_fx(0, sea << 8);
        let n = 160;
        for k in 0..=n {
            let u = k as f64 / n as f64;
            let p = i as f64 * 70.0 + 20.0;
            let s = |q: f64, ph: f64| deg_sincos(u * 180.0 * q + ph).0;
            let y = base - amp * (0.55 * s(f[0], p) + 0.3 * s(f[1], p * 2.0) + 0.15 * s(f[2], p * 3.0));
            path.line_fx(fx(u * wf), fx(y * hf));
        }
        path.line_fx(w << 8, sea << 8);
        path.close();
        path.fill(&mut ras, &dc, &mut sf, RULE_NONZERO);
    }
    // the sun on the water: short bars, wider towards the viewer
    let mut rng = crate::kit::Rng(77);
    for i in 0..46 {
        let v = i as f64 / 46.0;
        let y = sea as f64 + v * v * (hf - sea as f64) + 2.0;
        let bw = r * (0.4 + 1.9 * v) * (0.35 + 0.65 * rng.unit());
        let x = cx + (rng.unit() - 0.5) * r * (0.6 + 2.2 * v) - bw / 2.0;
        dc.set_color((0x90 - (v * 90.0) as u32) << 24 | 0xFFE4_B0);
        path.begin(&dc);
        path.rrect_fx(fx(x), fx(y), fx(bw), fx(1.2 + 2.4 * v), fx(0.6 + 1.2 * v));
        path.fill(&mut ras, &dc, &mut sf, RULE_NONZERO);
    }
    // a sailing boat
    let (bx, by, s) = (wf * 0.3, hf * 0.8, hf * 0.012);
    let poly = |pts: &[(f64, f64)], c: u32, dc: &mut Dc, path: &mut gfx::path::Path, ras: &mut gfx::raster::Raster, sf: &mut Surface| {
        dc.set_color(c);
        path.begin(dc);
        for (k, p) in pts.iter().enumerate() {
            let (x, y) = (fx(bx + p.0 * s), fx(by + p.1 * s));
            if k == 0 { path.move_fx(x, y) } else { path.line_fx(x, y) }
        }
        path.close();
        path.fill(ras, dc, sf, RULE_NONZERO);
    };
    poly(&[(-7.0, 0.0), (8.0, 0.0), (5.0, 3.4), (-5.0, 3.4)], 0xFF1A_1C3A, &mut dc, &mut path, &mut ras, &mut sf);
    poly(&[(0.4, -1.0), (0.4, -17.0), (8.4, -1.0)], 0xFFFF_F6E6, &mut dc, &mut path, &mut ras, &mut sf);
    poly(&[(-0.6, -1.0), (-0.6, -14.0), (-6.4, -1.0)], 0xFFFF_7F27, &mut dc, &mut path, &mut ras, &mut sf);
    sf
}

/// an empty canvas of one colour
pub fn blank(w: i32, h: i32, argb: u32) -> Surface {
    let mut sf = Surface::new(w, h, FMT_PARGB);
    let mut dc = Dc::new(w, h);
    dc.set_color(argb);
    dc.fill(&mut sf, 0, 0, w, h);
    sf
}

struct Bit {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    /// 0 square, 1 circle, 2 star
    k: u32,
    r: f64,
    turn: f64,
    spin: f64,
}

/// bouncing shapes with gravity, stepped in fixed 1/120 s so that every machine shows the same
pub struct Physics {
    bits: core::cell::RefCell<Vec<Bit>>,
    size: core::cell::Cell<(f64, f64)>,
    glow: bool,
}

impl Physics {
    pub fn new(n: usize) -> Rc<Physics> {
        let mut r = crate::kit::Rng(4242);
        let bits = (0..n)
            .map(|i| Bit {
                x: 0.05 + 0.9 * r.unit(),
                y: 0.05 + 0.5 * r.unit(),
                vx: (r.unit() - 0.5) * 0.7,
                vy: (r.unit() - 0.5) * 0.4,
                k: i as u32 % 3,
                r: 7.0 + 13.0 * r.unit(),
                turn: r.unit() * 360.0,
                spin: (r.unit() - 0.5) * 240.0,
            })
            .collect();
        Rc::new(Physics { bits: core::cell::RefCell::new(bits), size: core::cell::Cell::new((640.0, 260.0)), glow: true })
    }

    /// ms further; `at`: the pointer (px in the scene), it pushes the shapes away
    pub fn step(&self, ms: u32, at: Option<(f64, f64)>) {
        let (w, h) = self.size.get();
        let dt = 1.0 / 120.0;
        for _ in 0..(ms.min(100) * 120 / 1000).max(1) {
            for b in self.bits.borrow_mut().iter_mut() {
                b.vy += 0.9 * dt;
                if let Some((mx, my)) = at {
                    let (dx, dy) = (b.x * w - mx, b.y * h - my);
                    let d2 = dx * dx + dy * dy;
                    if d2 < 90.0 * 90.0 && d2 > 1.0 {
                        let f = 2600.0 / d2.max(300.0);
                        b.vx += dx / w * f * dt * 8.0;
                        b.vy += dy / h * f * dt * 8.0;
                    }
                }
                b.x += b.vx * dt;
                b.y += b.vy * dt;
                b.turn += b.spin * dt;
                let (rx, ry) = (b.r / w, b.r / h);
                if b.x < rx || b.x > 1.0 - rx {
                    b.x = b.x.clamp(rx, 1.0 - rx);
                    b.vx = -b.vx * 0.92;
                    b.spin = -b.spin;
                }
                if b.y > 1.0 - ry {
                    b.y = 1.0 - ry;
                    // the floor gives some of the energy back, so that the scene never dies
                    b.vy = -(b.vy * 0.86).max(0.55 + 0.03 * b.r);
                }
                if b.y < ry {
                    b.y = ry;
                    b.vy = -b.vy * 0.8;
                }
            }
        }
    }
}

impl Draw for Physics {
    fn draw(&self, g: &mut Gfx, r: [i32; 4]) {
        self.size.set((r[2] as f64, r[3] as f64));
        g.dc.set_color(0xFF12_131A);
        g.dc.fill(g.sf, r[0], r[1], r[2], r[3]);
        for b in self.bits.borrow().iter() {
            let (x, y) = (r[0] as f64 + b.x * r[2] as f64, r[1] as f64 + b.y * r[3] as f64);
            let c = [BLUE, GREEN, ORANGE][b.k as usize];
            if self.glow {
                g.dc.set_color(0x2200_0000 | (c & 0xFF_FFFF));
                g.shapes().fill_circle_fx(fx(x), fx(y), fx(b.r * 1.7));
            }
            g.dc.set_color(c);
            match b.k {
                0 => {
                    g.text.path.begin(g.dc);
                    for i in 0..4 {
                        let (s, co) = deg_sincos(b.turn + 45.0 + i as f64 * 90.0);
                        let (px, py) = (fx(x + co * b.r * 1.15), fx(y + s * b.r * 1.15));
                        if i == 0 { g.text.path.move_fx(px, py) } else { g.text.path.line_fx(px, py) }
                    }
                    g.text.path.close();
                    g.text.path.fill(&mut g.text.ras, g.dc, g.sf, RULE_NONZERO);
                }
                1 => g.shapes().fill_circle_fx(fx(x), fx(y), fx(b.r)),
                _ => star(g, x, y, b.r * 1.25, b.turn),
            }
        }
    }
}
