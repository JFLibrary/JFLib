// stadtplan -- (wave 5, part 2) the town's plan the player has in the pocket: M (a pad: Back) unfolds it over the middle of the window,
// the game runs on behind it; M or Esc folds it again.  Drawn as such a plan was printed then: paper, the blocks of houses in one
// colour, the tram's line in red, the names of the streets; on it where the player is and where the errand or the passenger wants to go.
// The same data tells the name of the street one is in (fahrten_hud.rs).
//
//   Plan        content/spiel/stadtplan.jfs (tools/karte.py), read once
//   Plan::malen     a rectangle of the ground as a picture
//   Plan::strasse_bei   the street, lane or square at a point
//   Stadtplan   the plan in a game: unfolded or not, its picture for this size of the window

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::daten::{Daten, Wert};
use game2_core::spiel::{Modus, Spiel};
use gfx::{Surface, FMT_XRGB};
use physics::math::{sincos, sqrt};
use physics::Vec3;
use ui::*;

use crate::app::App2;
use crate::texte::t;

const STADTPLAN_JFS: &str = include_str!("../content/spiel/stadtplan.jfs");

type Zug = Vec<[f64; 2]>;

struct Strasse {
    name: String,
    breite: f64,
    gasse: bool,
    punkte: Zug,
}

struct Flaeche {
    name: String,
    art: String,
    ring: Zug,
}

pub struct Plan {
    /// all the map can show [x0, z0, x1, z1]
    rahmen: [f64; 4],
    strassen: Vec<Strasse>,
    plaetze: Vec<Flaeche>,
    bloecke: Vec<Flaeche>,
    bauten: Vec<Flaeche>,
    gruen: Vec<Flaeche>,
    wasser: Vec<Flaeche>,
    fluss: (String, Zug),
    bruecken: Vec<Strasse>,
    mauern: Vec<Zug>,
    bahn: Zug,
    eisenbahn: Zug,
}

/// the town without the country round it: what is shown while everything that matters is inside
const STADT: [f64; 4] = [-900.0, -330.0, 480.0, 300.0];

// ---- the colours of the print
const fn rgb(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}
const PAPIER: [f32; 3] = rgb(0xEFE6CF);
const WIESE: [f32; 3] = rgb(0xD9DDB6);
const ACKER: [f32; 3] = rgb(0xE8DFBC);
const GARTEN: [f32; 3] = rgb(0xCBD3A4);
const WALD: [f32; 3] = rgb(0xB3C092);
const WASSER: [f32; 3] = rgb(0xA8C6CF);
const UFER: [f32; 3] = rgb(0x6E95A3);
const BLOCK: [f32; 3] = rgb(0xDDBE96);
const BLOCK_RAND: [f32; 3] = rgb(0xA9875F);
const STRASSE: [f32; 3] = rgb(0xFBF6E8);
const STRASSE_RAND: [f32; 3] = rgb(0xBFAE8D);
const BAU: [f32; 3] = rgb(0x9C4A36);
const BAU_RAND: [f32; 3] = rgb(0x5E2A1E);
const MAUER: [f32; 3] = rgb(0x6A5846);
const BAHN: [f32; 3] = rgb(0xB5382A);
const GLEIS: [f32; 3] = rgb(0x3A332C);
const TINTE: u32 = 0xFF3F_3025;

fn punkte(w: &Wert) -> Option<Zug> {
    w.liste()?.iter().map(|p| p.zahlen::<2>()).collect()
}

/// the distance of a point from a segment
fn abstand(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dz * dz;
    let k = if l > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l).clamp(0.0, 1.0) } else { 0.0 };
    let (x, z) = (p[0] - a[0] - k * dx, p[1] - a[1] - k * dz);
    sqrt(x * x + z * z)
}

fn im_ring(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut drin = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            drin = !drin;
        }
    }
    drin
}

/// a sheet of pixels with areas and lines on it, their edges soft
struct Blatt {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
}

impl Blatt {
    fn auf(&mut self, x: usize, y: usize, farbe: [f32; 3], a: f32) {
        let p = &mut self.px[y * self.w + x];
        for i in 0..3 {
            p[i] += (farbe[i] - p[i]) * a.clamp(0.0, 1.0);
        }
    }

    /// an area (even-odd), four lines a pixel, their ends exact
    fn flaeche(&mut self, ring: &[[f64; 2]], farbe: [f32; 3]) {
        const N: usize = 4;
        let (lo, hi) = ring.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p[1]), b.max(p[1])));
        let (y0, y1) = ((lo.max(0.0)) as usize, (hi.max(0.0) as usize + 1).min(self.h));
        let mut deckt = alloc::vec![0.0f32; self.w];
        for y in y0..y1 {
            deckt.fill(0.0);
            for k in 0..N {
                let z = y as f64 + (k as f64 + 0.5) / N as f64;
                let mut xs: Vec<f64> = Vec::new();
                for i in 0..ring.len() {
                    let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                    if (a[1] > z) != (b[1] > z) {
                        xs.push(a[0] + (z - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                    }
                }
                xs.sort_by(f64::total_cmp);
                for s in xs.chunks_exact(2) {
                    let (a, b) = (s[0].clamp(0.0, self.w as f64), s[1].clamp(0.0, self.w as f64));
                    for (x, d) in deckt.iter_mut().enumerate().take((b as usize + 1).min(self.w)).skip(a as usize) {
                        *d += ((b.min(x as f64 + 1.0) - a.max(x as f64)).max(0.0) / N as f64) as f32;
                    }
                }
            }
            for x in 0..self.w {
                if deckt[x] > 0.0 {
                    self.auf(x, y, farbe, deckt[x]);
                }
            }
        }
    }

    /// a line `halb` px to each side of its middle; `strich`: only every other piece of so many px
    fn zug(&mut self, p: &[[f64; 2]], halb: f64, farbe: [f32; 3], strich: Option<f64>) {
        let mut weit = 0.0;
        // (the nearest of its pieces counts, so that they do not darken each other where they meet)
        let r = halb + 1.0;
        let kasten = p.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |k, q| [k[0].min(q[0] - r), k[1].min(q[1] - r), k[2].max(q[0] + r), k[3].max(q[1] + r)]);
        let von = |v: f64, n: usize| (v.max(0.0) as usize).min(n);
        let (x0, y0, x1, y1) = (von(kasten[0], self.w), von(kasten[1], self.h), von(kasten[2] + 1.0, self.w), von(kasten[3] + 1.0, self.h));
        let b = x1.saturating_sub(x0);
        let mut deckt = alloc::vec![0.0f32; b * y1.saturating_sub(y0)];
        for s in p.windows(2) {
            let (dx, dz) = (s[1][0] - s[0][0], s[1][1] - s[0][1]);
            let l = sqrt(dx * dx + dz * dz).max(1e-9);
            let (a0, b0) = (von(s[0][0].min(s[1][0]) - r, x1).max(x0), von(s[0][1].min(s[1][1]) - r, y1).max(y0));
            let (a1, b1) = (von(s[0][0].max(s[1][0]) + r + 1.0, x1), von(s[0][1].max(s[1][1]) + r + 1.0, y1));
            for y in b0..b1 {
                for x in a0..a1 {
                    let q = [x as f64 + 0.5, y as f64 + 0.5];
                    if let Some(n) = strich {
                        let k = weit + ((q[0] - s[0][0]) * dx + (q[1] - s[0][1]) * dz) / l;
                        if (k / n) as i64 % 2 != 0 {
                            continue;
                        }
                    }
                    let d = (halb - abstand(q, s[0], s[1]) + 0.5).clamp(0.0, 1.0) as f32;
                    let z = &mut deckt[(y - y0) * b + x - x0];
                    *z = z.max(d);
                }
            }
            weit += l;
        }
        for (i, d) in deckt.iter().enumerate() {
            if *d > 0.0 {
                self.auf(x0 + i % b, y0 + i / b, farbe, *d);
            }
        }
    }

    fn rand(&mut self, ring: &[[f64; 2]], halb: f64, farbe: [f32; 3]) {
        let mut p = ring.to_vec();
        p.extend(ring.first());
        self.zug(&p, halb, farbe, None);
    }
}

impl Plan {
    pub fn lesen() -> Result<Plan, String> {
        const F: &str = "stadtplan.jfs";
        let d = Daten::lesen(STADTPLAN_JFS).map_err(|e| alloc::format!("{F}: {e}"))?;
        let fehlt = |n: &str| alloc::format!("{F}: {n} fehlt oder ist falsch");
        let liste = |n: &str| d.get(n).and_then(|w| w.liste()).ok_or_else(|| fehlt(n));
        let name = |w: &Wert| String::from(w.get("name").and_then(|v| v.text()).unwrap_or(""));
        let strassen = |n: &str| -> Result<Vec<Strasse>, String> {
            liste(n)?.iter().map(|w| Some(Strasse { name: name(w), breite: w.get("breite")?.zahl()?, gasse: matches!(w.get("gasse"), Some(Wert::Bool(true))), punkte: punkte(w.get("punkte")?)? })).collect::<Option<_>>().ok_or_else(|| fehlt(n))
        };
        let flaechen = |n: &str| -> Result<Vec<Flaeche>, String> {
            liste(n)?.iter().map(|w| Some(Flaeche { name: name(w), art: String::from(w.get("art").and_then(|v| v.text()).unwrap_or("")), ring: punkte(w.get("ring")?)? })).collect::<Option<_>>().ok_or_else(|| fehlt(n))
        };
        let zug = |n: &str| d.get(n).and_then(punkte).ok_or_else(|| fehlt(n));
        // (the river: its middle and its widths make the area)
        let f = d.get("fluss").ok_or_else(|| fehlt("fluss"))?;
        let mitte = f.get("punkte").and_then(punkte).ok_or_else(|| fehlt("fluss.punkte"))?;
        let breiten: Vec<f64> = f.get("breiten").and_then(|w| w.liste()).ok_or_else(|| fehlt("fluss.breiten"))?.iter().filter_map(|w| w.zahl()).collect();
        if breiten.len() != mitte.len() || mitte.len() < 2 {
            return Err(fehlt("fluss.breiten"));
        }
        let seite = |i: usize, s: f64| {
            let (a, b) = (mitte[i.saturating_sub(1)], mitte[(i + 1).min(mitte.len() - 1)]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l = sqrt(dx * dx + dz * dz).max(1e-9);
            [mitte[i][0] - dz / l * 0.5 * breiten[i] * s, mitte[i][1] + dx / l * 0.5 * breiten[i] * s]
        };
        let ring: Zug = (0..mitte.len()).map(|i| seite(i, 1.0)).chain((0..mitte.len()).rev().map(|i| seite(i, -1.0))).collect();
        Ok(Plan {
            rahmen: d.get("rahmen").and_then(|w| w.zahlen::<4>()).ok_or_else(|| fehlt("rahmen"))?,
            strassen: strassen("strassen")?,
            plaetze: flaechen("plaetze")?,
            bloecke: flaechen("bloecke")?,
            bauten: flaechen("bauten")?,
            gruen: flaechen("gruen")?,
            wasser: flaechen("wasser")?,
            fluss: (name(f), ring),
            bruecken: strassen("bruecken")?,
            mauern: liste("mauern")?.iter().map(|w| w.get("punkte").and_then(punkte)).collect::<Option<_>>().ok_or_else(|| fehlt("mauern"))?,
            bahn: zug("bahn")?,
            eisenbahn: zug("eisenbahn")?,
        })
    }

    /// the name of the street, lane or square at a point of the ground ("" in the fields)
    pub fn strasse_bei(&self, p: Vec3) -> &str {
        let q = [p.x, p.z];
        if let Some(f) = self.plaetze.iter().find(|f| im_ring(&f.ring, q)) {
            return &f.name;
        }
        let mut best = (1.5, "");
        for s in &self.strassen {
            let d = s.punkte.windows(2).map(|w| abstand(q, w[0], w[1])).fold(f64::INFINITY, f64::min) - 0.5 * s.breite;
            // (where two meet the wider one's name holds)
            let d = d + if s.gasse { 0.5 } else { 0.0 };
            if d < best.0 {
                best = (d, &s.name);
            }
        }
        best.1
    }

    /// the town in a picture `w` px wide (game2 --fahrten-bilder)
    pub fn probe(&self, w: usize) -> Rc<Surface> {
        self.malen(STADT, w, (w as f64 * (STADT[3] - STADT[1]) / (STADT[2] - STADT[0])) as usize)
    }

    /// a rectangle of the ground [x0, z0, x1, z1] as a picture of `w` px
    fn malen(&self, a: [f64; 4], w: usize, h: usize) -> Rc<Surface> {
        let m = w as f64 / (a[2] - a[0]);
        let px = |p: &[[f64; 2]]| -> Zug { p.iter().map(|q| [(q[0] - a[0]) * m, (q[1] - a[1]) * m]).collect() };
        let mut b = Blatt { w, h, px: alloc::vec![PAPIER; w * h] };
        for f in &self.gruen {
            b.flaeche(&px(&f.ring), match f.art.as_str() {
                "forest" => WALD,
                "field" => ACKER,
                "meadow" => WIESE,
                _ => GARTEN,
            });
        }
        for r in self.wasser.iter().map(|f| &f.ring).chain([&self.fluss.1]) {
            let r = px(r);
            b.flaeche(&r, WASSER);
            b.rand(&r, 0.5, UFER);
        }
        for f in &self.bloecke {
            let r = px(&f.ring);
            b.flaeche(&r, BLOCK);
            b.rand(&r, 0.6, BLOCK_RAND);
        }
        for s in &self.mauern {
            b.zug(&px(s), (1.6 * m).max(1.2), MAUER, None);
        }
        // the streets: all their edges, then all their surfaces (so that they run into each other)
        for (rand, farbe) in [(1.0, STRASSE_RAND), (0.0, STRASSE)] {
            for s in self.strassen.iter().chain(&self.bruecken) {
                b.zug(&px(&s.punkte), (0.5 * s.breite * m).max(0.9) + rand, farbe, None);
            }
            if rand > 0.0 {
                for f in &self.plaetze {
                    b.rand(&px(&f.ring), rand, farbe);
                }
            }
        }
        for f in &self.plaetze {
            b.flaeche(&px(&f.ring), STRASSE);
        }
        for f in &self.bauten {
            let r = px(&f.ring);
            b.flaeche(&r, BAU);
            b.rand(&r, 0.7, BAU_RAND);
        }
        b.zug(&px(&self.bahn), 1.1, BAHN, None);
        let e = px(&self.eisenbahn);
        b.zug(&e, 2.4, GLEIS, None);
        b.zug(&e, 1.4, PAPIER, Some(9.0));
        // (the paper: a little grain, darker towards its edges, where it was folded)
        let mut z = 0x9E37_79B9u32;
        let mut s = Surface::new(w as i32, h as i32, FMT_XRGB);
        let stride = s.stride as usize;
        for y in 0..h {
            for x in 0..w {
                z ^= z << 13;
                z ^= z >> 17;
                z ^= z << 5;
                let korn = ((z >> 24) as f32 / 255.0 - 0.5) * 0.02;
                let rand = x.min(w - 1 - x).min(y).min(h - 1 - y) as f32 / (0.05 * h as f32);
                let (dx, dy) = ((x as f32 - w as f32 / 3.0).abs().min((x as f32 - w as f32 * 2.0 / 3.0).abs()), (y as f32 - h as f32 * 0.5).abs());
                let falz = if dx.min(dy) < 1.2 { 0.05 } else { 0.0 };
                let k = 1.0 + korn - falz - 0.10 * (1.0 - rand.min(1.0));
                let c = b.px[y * w + x].map(|v| ((v * k).clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
                s.px[y * stride + 4 * x..y * stride + 4 * x + 4].copy_from_slice(&[c[2], c[1], c[0], 255]);
            }
        }
        Rc::new(s)
    }
}

/// the plan in a game
#[derive(Default)]
pub struct Stadtplan {
    pub offen: bool,
    plan: Option<Rc<Plan>>,
    /// the picture for a size and a piece of the ground
    bild: Option<([i32; 4], bool, Rc<Surface>)>,
    ver: u32,
}

/// how wide a name is on the plan (near enough to place it)
fn breite(s: &str, px: i32, fett: bool) -> f64 {
    s.chars().count() as f64 * px as f64 * if fett { 0.52 } else { 0.465 }
}

fn fx(v: f64) -> i32 {
    (v * 256.0) as i32
}

impl Stadtplan {
    pub fn plan(&mut self) -> Rc<Plan> {
        self.plan.get_or_insert_with(|| Rc::new(Plan::lesen().unwrap_or_else(|e| panic!("{e}")))).clone()
    }

    /// where the plan lies in the window (w, h), and the ground it shows
    fn lage(&self, ui: &Ui, w: i32, h: i32, weit: bool) -> ([i32; 4], [f64; 4]) {
        let a = if weit { self.plan.as_ref().map_or(STADT, |p| p.rahmen) } else { STADT };
        let rand = ui.dp(34);
        let (bw, bh) = ((w - 2 * rand) as f64, (h - 2 * rand - ui.dp(60)) as f64);
        let m = (bw / (a[2] - a[0])).min(bh / (a[3] - a[1]));
        let (pw, ph) = (((a[2] - a[0]) * m) as i32, ((a[3] - a[1]) * m) as i32);
        ([(w - pw) / 2, (h - ph) / 2, pw, ph], a)
    }

    /// over the picture of the game; `ziel`: where the errand or the passenger wants to go and what it is called there
    pub fn zeichnen(&mut self, ui: &mut Ui, w: i32, h: i32, s: &Spiel, ziel: Option<(Vec3, String)>) {
        let plan = self.plan();
        let hier = s.fokus();
        let drin = |p: Vec3| p.x > STADT[0] && p.x < STADT[2] && p.z > STADT[1] && p.z < STADT[3];
        let weit = !drin(hier) || ziel.as_ref().is_some_and(|z| !drin(z.0));
        let (f, a) = self.lage(ui, w, h, weit);
        if f[2] < 80 || f[3] < 80 {
            return;
        }
        if self.bild.as_ref().is_none_or(|b| b.0 != f || b.1 != weit) {
            self.ver += 1;
            self.bild = Some((f, weit, plan.malen(a, f[2] as usize, f[3] as usize)));
        }
        let Some((_, _, bild)) = &self.bild else { return };
        let e = ui.dp(100) as f64 / 100.0;
        let rand = ui.dp(10);
        ui.draw_color(0x6000_0000);
        ui.draw_rrect(f[0] - rand + ui.dp(4), f[1] - rand + ui.dp(5), f[2] + 2 * rand, f[3] + 2 * rand, ui.dp(3));
        ui.draw_color(0xFFEF_E6CF);
        ui.draw_rrect(f[0] - rand, f[1] - rand, f[2] + 2 * rand, f[3] + 2 * rand, ui.dp(3));
        ui.draw_image(bild, self.ver, f[0], f[1], f[2], f[3]);
        ui.draw_color(TINTE);
        ui.draw_frame(f[0] - 1, f[1] - 1, f[2] + 2, f[3] + 2, 0, 1);
        let m = f[2] as f64 / (a[2] - a[0]);
        let punkt = |x: f64, z: f64| [f[0] as f64 + (x - a[0]) * m, f[1] as f64 + (z - a[1]) * m];
        ui.draw_clip(f[0], f[1], f[2], f[3]);
        // ---- the names: each where it finds room, the goal's first
        let mut belegt: Vec<[f64; 4]> = Vec::new();
        let titel = t("Plan von Gerbersheim");
        let tpx = (22.0 * e) as i32;
        let tb = breite(&titel, tpx, true);
        belegt.push([f[0] as f64, f[1] as f64, tb + 40.0 * e, 46.0 * e]);
        // (the line that says how to fold it)
        belegt.push([(f[0] + f[2]) as f64 - 250.0 * e, (f[1] + f[3]) as f64 - 48.0 * e, 250.0 * e, 48.0 * e]);
        let ich = punkt(hier.x, hier.z);
        belegt.push([ich[0] - 13.0 * e, ich[1] - 13.0 * e, 26.0 * e, 26.0 * e]);
        let zielpunkt = ziel.as_ref().map(|z| (punkt(z.0.x, z.0.z), z.1.clone()));
        let ganz = [f[0] as f64, f[1] as f64, f[2] as f64, f[3] as f64];
        let frei = |belegt: &[[f64; 4]], k: [f64; 4]| {
            k[0] >= ganz[0] + 2.0 && k[1] >= ganz[1] + 2.0 && k[0] + k[2] <= ganz[0] + ganz[2] - 2.0 && k[1] + k[3] <= ganz[1] + ganz[3] - 2.0
                && !belegt.iter().any(|b| k[0] < b[0] + b[2] && b[0] < k[0] + k[2] && k[1] < b[1] + b[3] && b[1] < k[1] + k[3])
        };
        let mut worte: Vec<(String, [f64; 4], i32, bool, u32)> = Vec::new();
        if let Some((p, name)) = &zielpunkt {
            let px = (14.0 * e) as i32;
            let (bw, bh) = (breite(name, px, true) + 12.0 * e, 20.0 * e);
            belegt.push([p[0] - 9.0 * e, p[1] - 26.0 * e, 18.0 * e, 30.0 * e]);
            let k = [[12.0 * e, -26.0 * e], [-12.0 * e - bw, -26.0 * e], [-0.5 * bw, 8.0 * e], [-0.5 * bw, -48.0 * e]].map(|d| [p[0] + d[0], p[1] + d[1], bw, bh]);
            let k = k.into_iter().find(|k| frei(&belegt, *k)).unwrap_or(k[0]);
            belegt.push(k);
            worte.push((name.clone(), k, px, true, 0xFF9C_2A1C));
        }
        let mut dazu = |name: &str, stellen: &[[f64; 2]], px: f64, fett: bool| {
            let n = (px * e) as i32;
            let (bw, bh) = (breite(name, n, fett) + 6.0 * e, 1.35 * px * e);
            if let Some(k) = stellen.iter().map(|q| {
                let p = punkt(q[0], q[1]);
                [p[0] - 0.5 * bw, p[1] - 0.5 * bh, bw, bh]
            }).find(|k| frei(&belegt, *k)) {
                belegt.push(k);
                worte.push((String::from(name), k, n, fett, TINTE));
            }
        };
        let mitte = |r: &[[f64; 2]]| {
            let (lo, hi) = r.iter().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
            [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1])]
        };
        for p in &plan.plaetze {
            let c = mitte(&p.ring);
            dazu(&p.name, &[c, [c[0], c[1] + 18.0], [c[0], c[1] - 18.0]], 12.0, true);
        }
        for p in &plan.bauten {
            let c = mitte(&p.ring);
            let ab = 14.0 / m;
            dazu(&p.name, &[[c[0], c[1] + ab], [c[0], c[1] - ab], [c[0], c[1] + 2.0 * ab], [c[0], c[1] - 2.0 * ab]], 11.0, true);
        }
        // (a street's name on its longest straight pieces; the wide ones first)
        let entlang = |p: &Zug| -> Zug {
            let l: Vec<f64> = p.windows(2).map(|w| sqrt((w[1][0] - w[0][0]) * (w[1][0] - w[0][0]) + (w[1][1] - w[0][1]) * (w[1][1] - w[0][1]))).collect();
            let ganz: f64 = l.iter().sum();
            [0.5, 0.35, 0.65, 0.2, 0.8, 0.42, 0.58].iter().map(|k| {
                let mut rest = k * ganz;
                for (i, d) in l.iter().enumerate() {
                    if rest <= *d {
                        let u = rest / d.max(1e-9);
                        return [p[i][0] + (p[i + 1][0] - p[i][0]) * u, p[i][1] + (p[i + 1][1] - p[i][1]) * u];
                    }
                    rest -= d;
                }
                p[p.len() - 1]
            }).collect()
        };
        for gasse in [false, true] {
            for x in plan.strassen.iter().filter(|x| x.gasse == gasse) {
                dazu(&x.name, &entlang(&x.punkte), if gasse { 10.0 } else { 11.5 }, false);
            }
        }
        dazu(&plan.fluss.0, &[[32.0, -180.0], [45.0, 200.0], [31.0, -110.0]], 13.0, true);
        for x in plan.gruen.iter().filter(|x| matches!(x.art.as_str(), "park" | "cemetery" | "meadow" | "forest")) {
            dazu(&x.name, &[mitte(&x.ring)], 11.0, false);
        }
        for (name, k, px, fett, farbe) in &worte {
            let schrift = ((*px as u32) << 16) | if *fett { FONT_BOLD } else { FONT_REG };
            // (the text's place is its line: a third of its size below the middle)
            let (x, y) = ((k[0] + 0.5 * (k[2] - breite(name, *px, *fett))) as i32, (k[1] + 0.5 * k[3] + 0.35 * *px as f64) as i32);
            if *farbe == TINTE {
                // (the paper's colour around the letters, so that a street under them does not disturb)
                ui.draw_color(0xB0F8_F2E0);
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1)] {
                    ui.draw_text(x + dx, y + dy, name, schrift);
                }
            } else {
                ui.draw_color(0xF0FB_F6E8);
                ui.draw_rrect(k[0] as i32, k[1] as i32, k[2] as i32, k[3] as i32, ui.dp(3));
            }
            ui.draw_color(*farbe);
            ui.draw_text(x, y, name, schrift);
        }
        // ---- the goal: a pin
        if let Some((p, _)) = &zielpunkt {
            let r = 6.0 * e;
            ui.draw_color(0xFF5E_1A10);
            ui.draw_line(fx(p[0]), fx(p[1]), fx(p[0]), fx(p[1] - 14.0 * e), fx(2.0 * e));
            for (radius, farbe) in [(r, 0xFF5E_1A10u32), (r - 1.3 * e, 0xFFC4_3A28)] {
                ui.draw_color(farbe);
                ui.draw_circle(fx(p[0]), fx(p[1] - 18.0 * e), fx(radius), 0);
            }
        }
        // ---- the player: an arrow the way he looks (the car: the way it stands)
        let gier = if s.modus == Modus::ImAuto { game2_core::spiel::gier_von_iso(&s.auto_lage()) } else { s.gier };
        let (si, co) = sincos(gier);
        let (vor, quer) = ([-si, -co], [co, -si]);
        let eck = |v: f64, q: f64| [ich[0] + (vor[0] * v + quer[0] * q) * e, ich[1] + (vor[1] * v + quer[1] * q) * e];
        for (breit, farbe) in [(5.0, 0xFFFB_F6E8u32), (2.6, 0xFF1F_3F7A)] {
            ui.draw_color(farbe);
            let (spitze, l, r, k) = (eck(10.0, 0.0), eck(-7.0, -6.5), eck(-7.0, 6.5), eck(-3.5, 0.0));
            for (x, y) in [(spitze, l), (l, k), (k, r), (r, spitze), (spitze, k)] {
                ui.draw_line(fx(x[0]), fx(x[1]), fx(y[0]), fx(y[1]), fx(breit * e));
            }
        }
        // ---- the title
        ui.draw_color(0xE0FB_F6E8);
        ui.draw_rect(f[0], f[1], (tb + 30.0 * e) as i32, (40.0 * e) as i32);
        ui.draw_color(TINTE);
        ui.draw_text(f[0] + ui.dp(14), f[1] + ui.dp(27), &titel, ((tpx as u32) << 16) | FONT_BOLD);
        ui.draw_unclip();
        App2::block(ui, f[0] + f[2] - ui.dp(10), f[1] + f[3] - ui.dp(42), 2, &[t("M: den Plan zusammenfalten")], false);
    }
}

