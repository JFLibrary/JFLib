// spuren -- what vehicles, soldiers and shells leave on soft ground: heather, corn, tall grass lie where tracks and wheels really went, stalk by stalk in the
// way they went, and from the air one sees the same track (render3d's GroundTracks).  A thing of the picture alone: nothing of it is in the game's state
//
//   Strich     a strip somebody pressed down: from a to b, so wide; straight ahead it only grows longer, in a turn there is a new one every two degrees
//   Lager      all of them, by squares of 64 m; when there are many, old ones are put together
//   Rolle      where a track or a wheel is just now, the strip it draws
//   Spuren     the windows of texels about the eye (seven levels, 12 cm to 8 m a texel), what is drawn into them, what goes up
//
// A man's way through the corn stands up again in a minute and a half; it is drawn over the rest when a rectangle goes up and is in no window's memory.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::bauart::{Antrieb, Bauart};
use game2_core::munster::Gelaende;
use physics::math::{atan2, clamp, sqrt};
use physics::{Iso, Vec3};
use render3d::{GroundTracks, Scene, GROUND_TILE, TRACK_TILES};

/// the finest texel (m), the levels
const FEIN: f64 = 0.125;
const STUFEN: usize = 7;
const N: usize = GROUND_TILE;
/// a square of the store (m)
const FELD: f64 = 64.0;
/// how flat one pass presses (render3d: 0.6 is flat, 1 is bare soil), what each further one adds, how flat a man's way is at first
const FLACH: f32 = 0.62;
const DAZU: f32 = 0.07;
const TRITT: f32 = 0.34;
/// a man's way stands up again within so long (s), in so many steps
const AUF: f64 = 95.0;
const SCHRITTE: u32 = 12;
/// so many strips are kept: beyond the first number old ones are put together, beyond the second the oldest go
const VIELE: usize = 60_000;
const ZU_VIELE: usize = 110_000;
/// drawing tiles that came into a window may take so long in a picture (µs)
const MASS: u64 = 1500;

/// what pressed: tracks and wheels; a hull that went over it (what is taller than its clearance bends); a man; a shell's hole
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Art {
    Flach,
    Wanne,
    Mensch,
    Loch,
}

#[derive(Clone, Copy, Debug)]
struct Strich {
    a: [f32; 2],
    b: [f32; 2],
    halb: f32,
    /// how flat (Mensch: the time it was made, s)
    stark: f32,
    art: Art,
    /// whose pass it is: another one on the same ground wears it a little more
    gang: u8,
    /// it went from b to a
    zurueck: bool,
}

impl Strich {
    fn kasten(&self) -> [f64; 4] {
        let h = self.halb as f64 + if self.art == Art::Loch { 0.6 * self.halb as f64 } else { 0.05 };
        [self.a[0].min(self.b[0]) as f64 - h, self.a[1].min(self.b[1]) as f64 - h, self.a[0].max(self.b[0]) as f64 + h, self.a[1].max(self.b[1]) as f64 + h]
    }

    /// the way it went (a unit), how long it is
    fn weg(&self) -> ([f32; 2], f32) {
        let (x, z) = (self.b[0] - self.a[0], self.b[1] - self.a[1]);
        let l = landstrich::math::sqrt(x * x + z * z);
        if l < 1e-4 { ([1.0, 0.0], 0.0) } else { ([x / l, z / l], l) }
    }
}

fn ganz(v: f64) -> i64 {
    let i = v as i64;
    if (i as f64) > v { i - 1 } else { i }
}

/// the strips by the squares they reach into
#[derive(Default)]
struct Lager {
    v: Vec<Strich>,
    feld: BTreeMap<(i32, i32), Vec<u32>>,
}

fn felder(k: [f64; 4]) -> impl Iterator<Item = (i32, i32)> {
    let f = |v: f64| ganz(v / FELD) as i32;
    let (x0, z0, x1, z1) = (f(k[0]), f(k[1]), f(k[2]), f(k[3]));
    (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
}

impl Lager {
    fn dazu(&mut self, s: Strich) -> u32 {
        let n = self.v.len() as u32;
        self.v.push(s);
        self.nennen(n, s.kasten());
        n
    }

    fn nennen(&mut self, n: u32, k: [f64; 4]) {
        for q in felder(k) {
            let v = self.feld.entry(q).or_default();
            // (one that grows is among the last; named twice does not matter: an() sorts that out)
            if !v.iter().rev().take(48).any(|m| *m == n) {
                v.push(n);
            }
        }
    }

    /// the strips that may reach into a box, in the order they were made
    fn an(&self, k: [f64; 4]) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        // (a large box: the squares there are, not those it has)
        let f = |v: f64| ganz(v / FELD) as i32;
        let (x0, z0, x1, z1) = (f(k[0]), f(k[1]), f(k[2]), f(k[3]));
        if ((x1 - x0) as i64 + 1) * ((z1 - z0) as i64 + 1) > self.feld.len() as i64 {
            for (q, v) in &self.feld {
                if q.0 >= x0 && q.0 <= x1 && q.1 >= z0 && q.1 <= z1 {
                    out.extend(v);
                }
            }
        } else {
            for q in felder(k) {
                if let Some(v) = self.feld.get(&q) {
                    out.extend(v);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out.retain(|&n| { let q = self.v[n as usize].kasten(); q[0] < k[2] && q[2] > k[0] && q[1] < k[3] && q[3] > k[1] });
        out
    }

    /// old strips that follow each other nearly straight become one; if there still are too many the oldest go.  `offen`: the numbers that are still being
    /// drawn (they come out as they are now)
    fn aufraeumen(&mut self, offen: &mut [&mut Option<u32>]) {
        let halten: alloc::collections::BTreeSet<u32> = offen.iter().filter_map(|o| **o).collect();
        let alt = self.v.len() * 2 / 3;
        let mut neu: Vec<Strich> = Vec::with_capacity(self.v.len());
        let mut wohin: BTreeMap<u32, u32> = BTreeMap::new();
        // (the last strip of each pass and kind, where it lies now: the next of it may go on where that ends)
        let mut letzte: BTreeMap<(u8, u8, u8), usize> = BTreeMap::new();
        let weg = if self.v.len() > ZU_VIELE { self.v.len() - ZU_VIELE * 4 / 5 } else { 0 };
        for (n, s) in self.v.iter().enumerate() {
            let da = halten.contains(&(n as u32));
            if n < weg && !da && s.art != Art::Loch {
                continue;
            }
            let schluessel = (s.gang, s.art as u8, (s.halb * 50.0) as u8);
            if n < alt && !da && s.art != Art::Loch && let Some(&i) = letzte.get(&schluessel) {
                let v = neu[i];
                let ((d, l), (e, _)) = (v.weg(), s.weg());
                let quer = |p: [f32; 2]| ((p[0] - v.a[0]) * d[1] - (p[1] - v.a[1]) * d[0]).abs();
                let laengs = |p: [f32; 2]| (p[0] - v.a[0]) * d[0] + (p[1] - v.a[1]) * d[1];
                if v.zurueck == s.zurueck && d[0] * e[0] + d[1] * e[1] > 0.995 && quer(s.a) < 0.16 && quer(s.b) < 0.16 && laengs(s.a) > -0.5 && laengs(s.a) < l + 0.5 && l < 120.0 {
                    let t = laengs(s.b).max(l);
                    neu[i].b = [v.a[0] + d[0] * t, v.a[1] + d[1] * t];
                    neu[i].stark = v.stark.max(s.stark);
                    continue;
                }
            }
            letzte.insert(schluessel, neu.len());
            if da {
                wohin.insert(n as u32, neu.len() as u32);
            }
            neu.push(*s);
        }
        for o in offen {
            **o = o.and_then(|n| wohin.get(&n).copied());
        }
        *self = Lager::default();
        for s in neu {
            self.dazu(s);
        }
    }
}

/// a tile of a window as it is without the ways of men: the way times how flat (-1 .. 1), how flat, how much brushed, whose pass was the last
struct Kachel {
    v: Vec<[f32; 4]>,
    gang: Vec<u8>,
}

impl Kachel {
    fn neu() -> Kachel {
        Kachel { v: vec![[0.0; 4]; N * N], gang: vec![0; N * N] }
    }
}

/// a strip into the texels of a tile: `f(texel, how much of it is covered, the way it went)`.  `ecke`: the tile's corner, `je`: a texel (m) -> the rectangle it
/// touched [x0, z0, x1, z1)
fn strich(s: &Strich, ecke: [f64; 2], je: f32, f: &mut dyn FnMut(usize, f32, [f32; 2])) -> Option<[usize; 4]> {
    let k = s.kasten();
    let m = 1.0 / je as f64;
    let grenze = |v: f64, o: f64, plus: f64| clamp(((v - o) * m + plus) as i64 as f64, 0.0, N as f64) as usize;
    let q = [grenze(k[0], ecke[0], -0.5), grenze(k[1], ecke[1], -0.5), grenze(k[2], ecke[0], 1.5), grenze(k[3], ecke[1], 1.5)];
    if q[0] >= q[2] || q[1] >= q[3] || k[2] < ecke[0] || k[3] < ecke[1] {
        return None;
    }
    let (d, l) = s.weg();
    let a = [(s.a[0] as f64 - ecke[0]) as f32, (s.a[1] as f64 - ecke[1]) as f32];
    let w = 0.5 * je;
    // (how much of a texel's breadth lies between two lines)
    let teil = |von: f32, bis: f32, p: f32| ((bis.min(p + w) - von.max(p - w)) / je).clamp(0.0, 1.0);
    let hin = if s.zurueck { [-d[0], -d[1]] } else { d };
    for z in q[1]..q[3] {
        // (the part of the row that may lie in the strip)
        let (mut von, mut bis) = (q[0], q[2]);
        if s.art != Art::Loch && d[1].abs() > 0.02 {
            let r = s.halb + je;
            let m = (z as f32 + 0.5) * je - a[1];
            let (u, v) = ((m * d[0] - r) / d[1], (m * d[0] + r) / d[1]);
            let (u, v) = ((u.min(v) + a[0]) / je - 1.0, (u.max(v) + a[0]) / je + 1.0);
            von = von.max(u.max(0.0) as usize);
            bis = bis.min(v.clamp(0.0, N as f32) as usize + 1);
        }
        for x in von..bis {
            let p = [(x as f32 + 0.5) * je - a[0], (z as f32 + 0.5) * je - a[1]];
            let (c, weg) = if s.art == Art::Loch {
                let r = landstrich::math::sqrt(p[0] * p[0] + p[1] * p[1]).max(1e-3);
                (((1.5 * s.halb - r) / je + 0.5).clamp(0.0, 1.0), [p[0] / r, p[1] / r])
            } else {
                (teil(-s.halb, s.halb, p[0] * d[1] - p[1] * d[0]) * teil(0.0, l, p[0] * d[0] + p[1] * d[1]), hin)
            };
            if c > 0.004 {
                f(z * N + x, c, weg);
            }
        }
    }
    Some(q)
}

/// a strip of the store into a tile's memory
fn eindruecken(k: &mut Kachel, s: &Strich, ecke: [f64; 2], je: f32) -> Option<[usize; 4]> {
    let grob = je > 2.0 * s.halb;
    let mitte = [(s.a[0] as f64 - ecke[0]) as f32, (s.a[1] as f64 - ecke[1]) as f32];
    strich(s, ecke, je, &mut |i, c, w| {
        let t = &mut k.v[i];
        if s.art == Art::Wanne {
            // (the way it went counts for what bends under it too)
            if t[2] < 0.05 {
                (t[0], t[1]) = (t[0] + (w[0] * 0.5 - t[0]) * c, t[1] + (w[1] * 0.5 - t[1]) * c);
            }
            t[3] = t[3].max(c * s.stark);
            return;
        }
        let mut stark = s.stark;
        if s.art == Art::Loch {
            // (bare in the middle, what stood about it lies outwards)
            let p = [(i % N) as f32 * je + 0.5 * je - mitte[0], (i / N) as f32 * je + 0.5 * je - mitte[1]];
            let r = landstrich::math::sqrt(p[0] * p[0] + p[1] * p[1]) / s.halb;
            stark = 1.0 - (1.0 - 0.45) * ((r - 0.75) / 0.6).clamp(0.0, 1.0);
        }
        // (where one went before it is worn a little more; on coarse texels the two sides of a vehicle add up)
        let ziel = if grob { (t[2] + stark * c).min(stark.max(t[2])) } else { (stark * c).max(t[2]) };
        let noch = if t[2] > 0.5 && k.gang[i] != s.gang && s.art == Art::Flach { DAZU * c } else { 0.0 };
        t[2] = (ziel + noch).min(1.0);
        if c > 0.3 {
            k.gang[i] = s.gang;
        }
        (t[0], t[1]) = (t[0] + (w[0] * t[2] - t[0]) * c, t[1] + (w[1] * t[2] - t[1]) * c);
    })
}

/// a man's way: how flat it still is (0: it stands again)
fn tritt(alter: f64) -> f32 {
    let k = 1.0 - clamp(alter / AUF, 0.0, 1.0);
    (k * SCHRITTE as f64 + 0.999) as u32 as f32 / SCHRITTE as f32
}

/// what one contact of a vehicle with the ground draws
#[derive(Default, Clone, Copy)]
struct Rolle {
    offen: Option<u32>,
}

/// what is known of a vehicle since the last picture
#[derive(Default, Clone)]
struct Fahrzeug {
    ort: Option<Vec3>,
    gier: f64,
    rollen: Vec<Rolle>,
    gang: u8,
    /// (metres since its pass began)
    weit: f64,
}

/// a kind's contacts: (how far from its middle, from z to z, half its breadth), its hull (half as broad as what is free between its sides, from z to z,
/// how strongly it brushes)
struct Fahrwerk {
    /// half as broad as it is with its hull
    breit: f64,
    sohlen: Vec<([f64; 2], [f64; 2], f64)>,
    wanne: Option<(f64, [f64; 2], f32)>,
}

impl Fahrwerk {
    fn von(b: &Bauart) -> Fahrwerk {
        let mut sohlen = Vec::new();
        let n = b.achsen.len();
        if n == 0 || b.spur <= 0.0 && b.spur_je.iter().all(|s| *s <= 0.0) {
            return Fahrwerk { breit: 0.0, sohlen, wanne: None };
        }
        let halb = 0.5 * b.breite;
        if b.antrieb == Antrieb::Kette {
            let (a, z) = b.achsen.iter().fold((f64::MAX, f64::MIN), |s, v| (s.0.min(*v), s.1.max(*v)));
            for x in [-b.spur, b.spur] {
                sohlen.push(([x, x], [a - 0.12, z + 0.12], halb));
            }
        } else {
            // (in a turn the wheels between the first and the last go between their ways)
            let mut achsen = vec![0];
            if n > 1 {
                achsen.push(n - 1);
            }
            for i in achsen {
                let x = b.spur_je.get(i).copied().unwrap_or(b.spur);
                for x in [-x, x] {
                    sohlen.push(([x, x], [b.achsen[i] - 0.17, b.achsen[i] + 0.17], halb));
                }
            }
        }
        let innen = b.spur - halb;
        let wanne = (innen > 0.25).then(|| (innen, [b.mitte.z - b.halb.z, b.mitte.z + b.halb.z], 0.9));
        Fahrwerk { breit: (b.spur + halb).max(b.halb.x), sohlen, wanne }
    }
}

struct Stufe {
    anfang: Option<[i64; 2]>,
    /// what lies in the window: its texels, whether the GPU has the tile, what changed since [x0, z0, x1, z1)
    da: BTreeMap<(i64, i64), (Kachel, bool, Option<[usize; 4]>)>,
    /// tiles that came in and were not looked at yet
    offen: Vec<(i64, i64)>,
}

pub struct Spuren {
    fahrwerke: Vec<Fahrwerk>,
    lager: Lager,
    fahrzeuge: Vec<Fahrzeug>,
    /// the men's ways: the strips (their time in `stark`), where each was last
    maenner: Vec<Strich>,
    waren: Vec<Option<Vec3>>,
    stufen: Vec<Stufe>,
    /// more strips than this: old ones are put together
    voll: usize,
    loecher: Vec<u32>,
    gegraben: alloc::collections::BTreeSet<(u16, u16)>,
    gang: u8,
    /// (s) the men's clock at the last look, their step then
    uhr: f64,
    an: bool,
}

/// is the ground there soft (grass, corn, heath, soil)?
pub fn weich(g: &Gelaende, x: f64, z: f64) -> bool {
    if g.beton_da(x - game2_core::flugplatz::platz(x), z) && z.abs() < game2_core::munster::HALB && (x - game2_core::flugplatz::platz(x)).abs() < game2_core::munster::HALB {
        return false;
    }
    let Some(l) = g.land else { return true };
    let l = l.0;
    let (fx, fz) = (x as f32, z as f32);
    if (x - game2_core::flugplatz::platz(x)).abs().max(z.abs()) < game2_core::munster::HALB {
        return true;
    }
    l.wege.an(fx, fz).is_none() && l.fluren.pfad(fx, fz) > 1.0 && !l.wasser.nass(fx, fz, 0.2) && gruen(l, fx, fz)
}

/// (within a place) on what one stands: grass, a garden, a field; not a yard, not a pavement
fn gruen(l: &landstrich::Landstrich, x: f32, z: f32) -> bool {
    use landstrich::typen::Grund as G;
    if l.fluren.decke(x, z) != landstrich::typen::Decke::Ort {
        return true;
    }
    for o in l.orte.iter().filter(|o| (o.x - x).abs() < o.radius + 60.0 && (o.z - z).abs() < o.radius + 60.0) {
        let (u, v) = (x - o.x, z - o.z);
        // (the later over the earlier)
        if let Some(f) = o.bestand.flaechen.iter().rev().find(|f| landstrich::geo::drin(&f.ecken, u, v)) {
            return matches!(f.art, G::Rasen | G::Park | G::Garten | G::Wiese | G::Obst | G::Brache | G::Friedhof | G::Sportplatz | G::Spielplatz | G::Nutzgarten | G::Acker);
        }
    }
    true
}

impl Spuren {
    pub fn neu(s: &mut Scene, arten: &[Arc<Bauart>]) -> gpu::Result<Spuren> {
        let mut d = GroundTracks::new(FEIN, STUFEN as u32);
        d.relief = 0.05;
        // (--ohne-spuren: for comparisons)
        let an = !crate::flag("--ohne-spuren") && s.terrain().is_some();
        if an {
            s.set_ground_tracks(Some(&d))?;
        }
        Ok(Spuren { an, ..Spuren::ohne_bild(arten) })
    }

    /// what is kept of them alone (tests)
    pub fn ohne_bild(arten: &[Arc<Bauart>]) -> Spuren {
        Spuren { fahrwerke: arten.iter().map(|b| Fahrwerk::von(b)).collect(), lager: Lager::default(), fahrzeuge: Vec::new(), maenner: Vec::new(), waren: Vec::new(), stufen: (0..STUFEN).map(|_| Stufe { anfang: None, da: BTreeMap::new(), offen: Vec::new() }).collect(), voll: VIELE, loecher: Vec::new(), gegraben: Default::default(), gang: 0, uhr: 0.0, an: true }
    }

    /// (a new game) everything stands again
    pub fn leeren(&mut self, s: &mut Scene) {
        (self.lager, self.voll) = (Lager::default(), VIELE);
        self.fahrzeuge.clear();
        self.maenner.clear();
        self.waren.clear();
        self.loecher.clear();
        self.gegraben.clear();
        for t in &mut self.stufen {
            (t.anfang, t.da, t.offen) = (None, BTreeMap::new(), Vec::new());
        }
        s.clear_tracks();
    }

    fn je(k: usize) -> f64 {
        FEIN * (1u64 << k) as f64
    }

    /// a new strip into the windows that hold it
    fn zeichnen(&mut self, s: &Strich) {
        let b = s.kasten();
        for (k, t) in self.stufen.iter_mut().enumerate() {
            let Some(a) = t.anfang else { continue };
            let je = Spuren::je(k);
            let seite = N as f64 * je;
            let (x0, x1) = (ganz((b[0] - je) / seite).max(a[0]), ganz((b[2] + je) / seite).min(a[0] + TRACK_TILES as i64 - 1));
            let (z0, z1) = (ganz((b[1] - je) / seite).max(a[1]), ganz((b[3] + je) / seite).min(a[1] + TRACK_TILES as i64 - 1));
            for z in z0..=z1 {
                for x in x0..=x1 {
                    // (one that waits to be looked at finds it in the store)
                    if t.offen.contains(&(x, z)) {
                        continue;
                    }
                    let q = t.da.entry((x, z)).or_insert_with(|| (Kachel::neu(), false, None));
                    if let Some(r) = eindruecken(&mut q.0, s, [x as f64 * seite, z as f64 * seite], je as f32) {
                        q.2 = Some(q.2.map_or(r, |o| [o[0].min(r[0]), o[1].min(r[1]), o[2].max(r[2]), o[3].max(r[3])]));
                    }
                }
            }
        }
    }

    /// the rectangle a man's way covers goes up anew
    fn anstossen(&mut self, s: &Strich) {
        let b = s.kasten();
        for (k, t) in self.stufen.iter_mut().enumerate() {
            let Some(a) = t.anfang else { continue };
            let je = Spuren::je(k);
            // (from high above one does not see it)
            if je > 1.1 {
                continue;
            }
            let seite = N as f64 * je;
            let (x0, x1) = (ganz((b[0] - je) / seite).max(a[0]), ganz((b[2] + je) / seite).min(a[0] + TRACK_TILES as i64 - 1));
            let (z0, z1) = (ganz((b[1] - je) / seite).max(a[1]), ganz((b[3] + je) / seite).min(a[1] + TRACK_TILES as i64 - 1));
            for z in z0..=z1 {
                for x in x0..=x1 {
                    if t.offen.contains(&(x, z)) {
                        continue;
                    }
                    let q = t.da.entry((x, z)).or_insert_with(|| (Kachel::neu(), false, None));
                    if let Some(r) = strich(s, [x as f64 * seite, z as f64 * seite], je as f32, &mut |_, _, _| {}) {
                        q.2 = Some(q.2.map_or(r, |o| [o[0].min(r[0]), o[1].min(r[1]), o[2].max(r[2]), o[3].max(r[3])]));
                    }
                }
            }
        }
    }

    fn dazu(&mut self, s: Strich) -> u32 {
        self.zeichnen(&s);
        self.lager.dazu(s)
    }

    /// a contact's strip as it is now: the one it draws grows on when it goes straight ahead, else a new one begins
    #[allow(clippy::too_many_arguments)]
    fn rolle(&mut self, offen: Option<u32>, hinten: Vec3, vorn: Vec3, halb: f64, stark: f32, art: Art, gang: u8, zurueck: bool) -> Option<u32> {
        let (a, b) = ([hinten.x as f32, hinten.z as f32], [vorn.x as f32, vorn.z as f32]);
        if let Some(n) = offen && let Some(s) = self.lager.v.get(n as usize).copied() && s.zurueck == zurueck && s.art == art && s.gang == gang && (s.stark - stark).abs() < 0.03 {
            let (d, l) = s.weg();
            let quer = |p: [f32; 2]| ((p[0] - s.a[0]) * d[1] - (p[1] - s.a[1]) * d[0]).abs();
            let laengs = |p: [f32; 2]| (p[0] - s.a[0]) * d[0] + (p[1] - s.a[1]) * d[1];
            if quer(a) < 0.035 && quer(b) < 0.035 && l < 90.0 {
                let (t0, t1) = (laengs(a).min(0.0), laengs(b).max(l));
                if t1 - l < 0.02 && t0 > -0.02 {
                    return offen;
                }
                let neu = Strich { a: [s.a[0] + d[0] * t0, s.a[1] + d[1] * t0], b: [s.a[0] + d[0] * t1, s.a[1] + d[1] * t1], ..s };
                self.lager.v[n as usize] = neu;
                self.lager.nennen(n, neu.kasten());
                // (only what came on is drawn)
                if t1 > l {
                    self.zeichnen(&Strich { a: [s.a[0] + d[0] * l, s.a[1] + d[1] * l], b: neu.b, ..s });
                }
                if t0 < 0.0 {
                    self.zeichnen(&Strich { a: neu.a, b: s.a, ..s });
                }
                return offen;
            }
        }
        Some(self.dazu(Strich { a, b, halb: halb as f32, stark, art, gang, zurueck }))
    }

    /// something lay down flat on the ground: from a to b, `halb` to each side; `kahl`: nothing grows on under it
    pub fn druecken(&mut self, a: Vec3, b: Vec3, halb: f64, kahl: bool) {
        self.gang = self.gang.wrapping_add(1);
        let s = Strich { a: [a.x as f32, a.z as f32], b: [b.x as f32, b.z as f32], halb: halb as f32, stark: if kahl { 0.97 } else { FLACH }, art: Art::Flach, gang: self.gang, zurueck: false };
        self.dazu(s);
    }

    /// the ground was dug there (a point of the training area's raster)
    pub fn graben(&mut self, nr: (u16, u16), x: f64, z: f64) {
        if self.gegraben.insert(nr) {
            let p = [x as f32, z as f32];
            self.dazu(Strich { a: p, b: p, halb: 0.70, stark: 1.0, art: Art::Loch, gang: 0, zurueck: false });
        }
    }

    /// a shell burst there
    pub fn loch(&mut self, nr: u32, ort: Vec3, r: f64) {
        if self.loecher.contains(&nr) || r < 0.4 {
            return;
        }
        self.loecher.push(nr);
        let p = [ort.x as f32, ort.z as f32];
        self.dazu(Strich { a: p, b: p, halb: (0.72 * r) as f32, stark: 1.0, art: Art::Loch, gang: 0, zurueck: false });
    }

    /// where the vehicles are now: each its kind, its place, whether it is in the air -> those that went on since: where, how far to each side they reach,
    /// which way they went
    pub fn fahren(&mut self, g: &Gelaende, panzer: &[(usize, Iso, bool)]) -> Vec<(Vec3, f64, [f64; 2])> {
        let mut weiter = Vec::new();
        if !self.an {
            return weiter;
        }
        self.fahrzeuge.resize(panzer.len(), Fahrzeug::default());
        for (i, (art, lage, luft)) in panzer.iter().enumerate() {
            let Some(w) = self.fahrwerke.get(*art).filter(|w| !w.sohlen.is_empty()) else { continue };
            let hier = lage.transform_point(Vec3::ZERO);
            // (nor what is carried, flies, falls under its canopies or swims)
            if *luft || hier.y > g.hoehe(hier.x, hier.z) + 1.2 {
                self.fahrzeuge[i] = Fahrzeug::default();
                continue;
            }
            let vor = lage.rot.rotate(Vec3::Z);
            let gier = atan2(vor.x, vor.z);
            let mut f = core::mem::take(&mut self.fahrzeuge[i]);
            let dreht = f.ort.map_or(0.0, |_| game::camera::wrap_angle(gier - f.gier));
            let weg = f.ort.map_or(Vec3::ZERO, |o| hier - o);
            let weit = sqrt(weg.x * weg.x + weg.z * weg.z);
            if f.ort.is_some() && weit < 0.35 && dreht.abs() < 0.035 {
                self.fahrzeuge[i] = f;
                continue;
            }
            // (a jump is another place, not a way)
            if weit > 12.0 || f.ort.is_none() {
                self.gang = self.gang.wrapping_add(1).max(1);
                f = Fahrzeug { gang: self.gang, ..Fahrzeug::default() };
            }
            f.weit += weit;
            if weit > 0.05 && f.ort.is_some() {
                weiter.push((hier, w.breit, [weg.x / weit, weg.z / weit]));
            }
            let zurueck = weg.x * vor.x + weg.z * vor.z < -0.01;
            // (one that turns on the spot tears the ground open)
            let scharf = clamp((dreht.abs() / (weit + 0.30) - 0.10) * 2.2, 0.0, 1.0) as f32;
            let stark = FLACH + 0.24 * scharf * if w.sohlen.len() == 2 { 1.0 } else { 0.4 };
            let sohlen: Vec<([f64; 2], [f64; 2], f64, f32, Art)> = w.sohlen.iter().map(|s| (s.0, s.1, s.2, stark, Art::Flach)).chain(w.wanne.iter().map(|w| ([0.0; 2], w.1, w.0, w.2, Art::Wanne))).collect();
            f.rollen.resize(sohlen.len(), Rolle::default());
            // (fast ones go some metres between two pictures: the strip reaches back to where it was)
            let alt = f.ort.unwrap_or(hier);
            for (n, (x, z, halb, stark, art)) in sohlen.into_iter().enumerate() {
                let hinten = lage.transform_point(Vec3::new(x[0], 0.0, z[0]));
                let vorn = lage.transform_point(Vec3::new(x[1], 0.0, z[1]));
                if !weich(g, vorn.x, vorn.z) && !weich(g, hinten.x, hinten.z) {
                    f.rollen[n].offen = None;
                    continue;
                }
                let mut hinten = hinten;
                let mut vorn = vorn;
                let lang = z[1] - z[0];
                if weit > 0.8 * lang && f.rollen[n].offen.is_some() {
                    // (a wheel's way since then: from where it was)
                    let r = alt + (if zurueck { vorn } else { hinten } - hier);
                    if zurueck { vorn = r } else { hinten = r }
                }
                f.rollen[n].offen = self.rolle(f.rollen[n].offen, hinten, vorn, halb, stark, art, f.gang, zurueck);
            }
            (f.ort, f.gier) = (Some(hier), gier);
            self.fahrzeuge[i] = f;
        }
        if self.lager.v.len() > self.voll {
            let mut offen: Vec<&mut Option<u32>> = self.fahrzeuge.iter_mut().flat_map(|f| f.rollen.iter_mut().map(|r| &mut r.offen)).collect();
            self.lager.aufraeumen(&mut offen);
            // (not again before a good many more have come)
            self.voll = VIELE.max(self.lager.v.len() + self.lager.v.len() / 4).min(ZU_VIELE);
        }
        weiter
    }

    /// where men walk now (each always at the same place of the list), `uhr`: the game's clock (s)
    pub fn gehen(&mut self, g: &Gelaende, leute: &[Option<Vec3>], uhr: f64) {
        if !self.an {
            return;
        }
        self.waren.resize(leute.len(), None);
        for (i, p) in leute.iter().enumerate() {
            let Some(p) = p else {
                self.waren[i] = None;
                continue;
            };
            let Some(alt) = self.waren[i] else {
                self.waren[i] = Some(*p);
                continue;
            };
            let d = *p - alt;
            let weit = sqrt(d.x * d.x + d.z * d.z);
            if weit < 0.45 {
                continue;
            }
            self.waren[i] = Some(*p);
            if weit > 4.0 || !weich(g, p.x, p.z) {
                continue;
            }
            let s = Strich { a: [alt.x as f32, alt.z as f32], b: [p.x as f32, p.z as f32], halb: 0.21, stark: uhr as f32, art: Art::Mensch, gang: i as u8, zurueck: false };
            self.maenner.push(s);
            self.anstossen(&s);
        }
        // ---- what stands up again: each step of it goes up anew
        let vorher = self.uhr;
        self.uhr = uhr;
        let mut neu: Vec<Strich> = Vec::new();
        self.maenner.retain(|s| {
            let (a, b) = (tritt(vorher - s.stark as f64), tritt(uhr - s.stark as f64));
            if a != b {
                neu.push(*s);
            }
            b > 0.0
        });
        for s in neu {
            self.anstossen(&s);
        }
    }

    /// the windows follow the eye; what changed goes up.  `pixel`: how wide a pixel is at a distance of one, `hoch`: the eye over the ground
    pub fn setzen(&mut self, s: &mut Scene, auge: Vec3, hoch: f64, pixel: f64, sofort: bool) -> gpu::Result<()> {
        if !self.an {
            return Ok(());
        }
        let bis = if sofort { u64::MAX } else { plat::time_us() + MASS };
        for k in (0..STUFEN).rev() {
            let je = Spuren::je(k);
            let seite = N as f64 * je;
            let t = &mut self.stufen[k];
            // (a window whose texels are finer than a third of a pixel from up here waits)
            if hoch * pixel > 3.0 * je && k + 1 < STUFEN {
                if t.anfang.is_some() {
                    (t.anfang, t.da, t.offen) = (None, BTreeMap::new(), Vec::new());
                    // (nothing of it counts any more: its window goes where nobody is)
                    s.move_tracks(k as u32, [1 << 40, 1 << 40])?;
                }
                continue;
            }
            let mitte = [auge.x / seite, auge.z / seite];
            let n = TRACK_TILES as i64;
            if t.anfang.is_none_or(|a| (0..2).any(|i| (mitte[i] - (a[i] + n / 2) as f64).abs() > 0.8)) {
                let neu = mitte.map(|m| ganz(m + 0.5) - n / 2);
                let innen = |a: [i64; 2], q: (i64, i64)| q.0 >= a[0] && q.1 >= a[1] && q.0 < a[0] + n && q.1 < a[1] + n;
                s.move_tracks(k as u32, neu)?;
                t.da.retain(|q, _| innen(neu, *q));
                t.offen.retain(|q| innen(neu, *q));
                for z in 0..n {
                    for x in 0..n {
                        let q = (neu[0] + x, neu[1] + z);
                        if !t.anfang.is_some_and(|a| innen(a, q)) {
                            t.offen.push(q);
                        }
                    }
                }
                t.anfang = Some(neu);
            }
            // ---- what came in, the nearest first
            t.offen.sort_unstable_by(|a, b| {
                let w = |q: &(i64, i64)| { let (x, z) = (q.0 as f64 + 0.5 - mitte[0], q.1 as f64 + 0.5 - mitte[1]); x * x + z * z };
                w(b).total_cmp(&w(a))
            });
            while let Some(&q) = t.offen.last() {
                if plat::time_us() > bis {
                    break;
                }
                t.offen.pop();
                let ecke = [q.0 as f64 * seite, q.1 as f64 * seite];
                let kasten = [ecke[0] - je, ecke[1] - je, ecke[0] + seite + je, ecke[1] + seite + je];
                let v = self.lager.an(kasten);
                let mensch = je < 1.1 && self.maenner.iter().any(|m| { let b = m.kasten(); b[0] < kasten[2] && b[2] > kasten[0] && b[1] < kasten[3] && b[3] > kasten[1] });
                if v.is_empty() && !mensch {
                    continue;
                }
                let mut b = Kachel::neu();
                for n in v {
                    eindruecken(&mut b, &self.lager.v[n as usize], ecke, je as f32);
                }
                t.da.insert(q, (b, false, Some([0, 0, N, N])));
            }
            // ---- what changed
            for (q, (b, oben, neu)) in &mut t.da {
                let Some(mut r) = neu.take() else { continue };
                if !*oben {
                    r = [0, 0, N, N];
                    *oben = true;
                }
                let (w, h) = (r[2] - r[0], r[3] - r[1]);
                if w == 0 || h == 0 {
                    continue;
                }
                let mut v: Vec<[f32; 4]> = (r[1]..r[3]).flat_map(|z| b.v[z * N + r[0]..z * N + r[2]].iter().copied()).collect();
                // (the men's ways over it)
                if je < 1.1 {
                    let ecke = [q.0 as f64 * seite, q.1 as f64 * seite];
                    let kasten = [ecke[0] + r[0] as f64 * je, ecke[1] + r[1] as f64 * je, ecke[0] + r[2] as f64 * je, ecke[1] + r[3] as f64 * je];
                    for m in &self.maenner {
                        let k = m.kasten();
                        if k[0] > kasten[2] || k[2] < kasten[0] || k[1] > kasten[3] || k[3] < kasten[1] {
                            continue;
                        }
                        let stark = TRITT * tritt(self.uhr - m.stark as f64);
                        strich(m, ecke, je as f32, &mut |i, c, weg| {
                            let (x, z) = (i % N, i / N);
                            if x < r[0] || z < r[1] || x >= r[2] || z >= r[3] {
                                return;
                            }
                            let t = &mut v[(z - r[1]) * w + x - r[0]];
                            if stark * c > t[2] {
                                *t = [weg[0] * stark * c, weg[1] * stark * c, stark * c, t[3].max(c * stark * 2.0)];
                            }
                        });
                    }
                }
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                let hin = |v: f32| (128.5 + v.clamp(-1.0, 1.0) * 127.0) as u8;
                let v: Vec<[u8; 4]> = v.into_iter().map(|t| [hin(t[0]), hin(t[1]), byte(t[2]), byte(t[3])]).collect();
                s.put_tracks(k as u32, [q.0, q.1], [r[0] as u32, r[1] as u32], [w as u32, h as u32], &v)?;
            }
        }
        Ok(())
    }

    /// (for the measurements) how many strips there are, how many tiles, their bytes in memory
    pub fn stand(&self) -> alloc::string::String {
        let kacheln: usize = self.stufen.iter().map(|s| s.da.len()).sum();
        alloc::format!("Spuren: {} Striche, {} von Leuten, {} Kacheln, {:.1} MB", self.lager.v.len(), self.maenner.len(), kacheln, (kacheln * N * N * 17 + self.lager.v.len() * 48) as f64 / 1e6)
    }

    /// (tests) the strips there are, those of men; how flat it is at a place on the finest level (without the men's ways), how much brushed
    pub fn zahl(&self) -> [usize; 2] {
        [self.lager.v.len(), self.maenner.len()]
    }

    pub fn flach(&self, x: f64, z: f64) -> [f32; 2] {
        let p = Strich { a: [x as f32, z as f32], b: [x as f32, z as f32], halb: 0.01, stark: 0.0, art: Art::Flach, gang: 0, zurueck: false };
        let mut b = Kachel::neu();
        let seite = N as f64 * FEIN;
        let q = [ganz(x / seite) as f64 * seite, ganz(z / seite) as f64 * seite];
        for n in self.lager.an(p.kasten()) {
            eindruecken(&mut b, &self.lager.v[n as usize], q, FEIN as f32);
        }
        let t = b.v[((z - q[1]) / FEIN) as usize * N + ((x - q[0]) / FEIN) as usize];
        [t[2], t[3]]
    }
}
