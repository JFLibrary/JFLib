// bild_land/wasser -- rivers, streams, lakes, the sea
//
//   Karten   the waters as render3d draws them (docs/RENDER3D.md "Wasser"): two sheets of cells one within the other about the eye, 2.5 m and 20 m
//            a cell (beyond some 8 km the land's map shows them), made anew on the queue's threads when the eye has gone far enough, sent up in pieces.  Their surface lies at its true
//            height; the beds are the ground's

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::flugplatz::{platz, KRONEN};
use game2_core::munster::{stufe, Gelaende};
use landstrich::seen::Seeart;
use landstrich::wasser::Gewaesser;
use physics::math::{sincos, sqrt};
use physics::Vec3;
use render3d::{GpuClass, Scene, Water, WaterCell, WaterDetail, WaterKind, WaterSheet};
use rt::sync::SpinLock;

use super::schlange::{Art, Blick, Schlange, Strom};
use super::{Bau, Stoffbild, Welt};

pub fn stoffe() -> Vec<Stoffbild> {
    super::ufer::stoffe()
}

/// running water no broader than twice this has no mesh of its bank, and shows in the finest sheet only: beyond that on the land's map
pub const BREIT: f32 = 2.2;

/// what is there only near by: reeds, stones, gravel
pub fn fein(w: &Welt, b: &mut Bau, z: &super::feines::Zelle) {
    super::ufer::fein(w, b, z);
}

// ---- the sheets

/// the sheets: a cell's edge (m), how many a side, the centre's grid (whole pieces of the next one), how far the eye goes from it
struct Blatt {
    zelle: f64,
    n: usize,
    raster: f64,
    weit: f64,
}

const BLAETTER: [Blatt; 2] = [
    Blatt { zelle: 2.5, n: 1024, raster: 160.0, weit: 330.0 },
    Blatt { zelle: 20.0, n: 1024, raster: 640.0, weit: 1900.0 },
];
/// cells a side of the squares that are looked at as a whole
const T: usize = 8;

/// the kinds of water (render3d WaterKind): the lowland's river; clear water of the mountains; a bog's, brown as tea; the sea
fn arten() -> [WaterKind; 4] {
    [
        WaterKind::new([0.98, 0.56, 0.72], [0.029, 0.046, 0.039]),
        WaterKind::new([0.56, 0.190, 0.185], [0.023, 0.056, 0.053]).moving(1.25, 0.9, 0.0),
        WaterKind::new([1.5, 2.5, 4.2], [0.030, 0.019, 0.009]).moving(0.5, 0.8, 0.0),
        WaterKind::new([0.66, 0.235, 0.215], [0.014, 0.046, 0.052]).moving(0.5, 1.9, 1.0),
    ]
    // (all of it would blind one who flies towards the sun over a land of lakes)
    .map(|k| k.glittering(0.35))
}

/// what a lake is: shares of the four kinds
fn see_art(s: &landstrich::seen::See) -> [u8; 4] {
    match s.art {
        // (a large one is a lake like others, a little darker)
        Seeart::Moorsee if s.braun() < 0.99 => {
            let (t, a, b) = (s.braun(), [40.0f32, 0.0, 215.0, 0.0], [130.0f32, 50.0, 0.0, 75.0]);
            core::array::from_fn(|k| (b[k] + (a[k] - b[k]) * t) as u8)
        }
        Seeart::Meer => [0, 0, 0, 255],
        Seeart::See => [120, 50, 0, 85],
        Seeart::Maar | Seeart::Bergsee => [0, 235, 0, 20],
        Seeart::Moorsee => [40, 0, 215, 0],
        Seeart::Altarm => [200, 0, 55, 0],
        Seeart::Stausee => [90, 125, 0, 40],
        Seeart::Teich | Seeart::Weiher => [235, 0, 20, 0],
        Seeart::Zierbecken => [170, 65, 0, 20],
    }
}

/// what stands in the current and throws it up: where, half its width, how far its wake goes
pub struct Hindernis {
    pub ort: [f64; 2],
    pub halb: f64,
    pub weit: f64,
}

/// the part of a sheet one task makes: its rows of squares
type Streifen = (usize, Vec<WaterCell>, Vec<[u8; 4]>);

struct Auftrag {
    nr: usize,
    ecke: [f64; 2],
}

/// WaterCell::deep so that the water ends right at the shore, not at a cell's edge: between a cell in it and one beside it (`d` m outside the shore)
/// render3d finds the place where 1 + deep is a quarter
fn saum(d: f32, tief: f32, je: f64) -> f32 {
    let innen = -d / (0.7 * je as f32);
    if innen >= 1.0 { tief.max(0.0) } else { 0.75 * innen - 0.75 + tief.clamp(0.0, 3.0) * innen.max(0.0) }
}

/// the cells of rows of squares `t0 .. t1` of a sheet
fn zellen(w: &Welt, munster: &Water, a: &Auftrag, t: usize) -> Streifen {
    let l = w.l;
    let b = &BLAETTER[a.nr];
    let (n, je) = (b.n, b.zelle);
    let mut c = vec![WaterCell::DRY; n * T];
    let mut art = vec![[0u8; 4]; n * T];
    // (one cell more than there is water in: `saum` says where it ends between them)
    let rand = 1.42 * je;
    let halb = 0.7072 * T as f64 * je;
    let schmal = [0.0, 6.0][a.nr];
    for s in 0..n / T {
        let m = [a.ecke[0] + (s as f64 + 0.5) * T as f64 * je, a.ecke[1] + (t as f64 + 0.5) * T as f64 * je];
        // (beyond the region's edge it goes on as it is there: the sea, a river)
        let wahr = m;
        let m = super::im_land(m[0], m[1]);
        let platznah = { let u = m[0] - platz(m[0]); u.abs().max(m[1].abs()) < 1700.0 + halb };
        // ---- is there any water near by?  (running water is known up to 64 m from its bank)
        let see = l.wasser.see(m[0] as f32, m[1] as f32).map_or(f64::MAX, |s| s.0 as f64);
        let fluss = l.wasser.fluss(m[0] as f32, m[1] as f32).map_or(f64::MAX, |s| s[0] as f64);
        let grob = halb + rand > 60.0;
        if !platznah && see > halb + rand && (fluss > halb + rand && !grob) {
            continue;
        }
        let mut nass = false;
        for q in 0..T * T {
            let k = (q / T) * n + s * T + q % T;
            let (x, z) = (wahr[0] + ((q % T) as f64 - 0.5 * T as f64 + 0.5) * je, wahr[1] + ((q / T) as f64 - 0.5 * T as f64 + 0.5) * je);
            let [x, z] = super::im_land(x, z);
            let u = x - platz(x);
            // ---- on an airfield's own map: its river, its ditches
            if u.abs().max(z.abs()) < 1690.0 {
                let (i, j) = ((u - munster.corner[0]) / munster.cell, (z - munster.corner[1]) / munster.cell);
                if i >= 0.0 && j >= 0.0 && i < munster.size[0] as f64 && j < munster.size[1] as f64 {
                    c[k] = munster.cells[j as usize * munster.size[0] as usize + i as usize];
                    nass |= !c[k].level.is_nan();
                }
                continue;
            }
            let (fx, fz, zz) = (x as f32, z as f32, z);
            let see = l.wasser.see_nr(fx, fz).filter(|s| (s.0 as f64) < rand);
            let lauf = l.wasser.lauf(fx, fz).filter(|q| (q.2[0] as f64) < rand && q.0.halb[0].max(q.0.halb[1]) > schmal);
            let tief_in = see.map_or(0.0, |s| -s.0 as f64);
            if let Some((st, la, [d, t, s])) = lauf && tief_in < 260.0 {
                let y = st.y[0] + (st.y[1] - st.y[0]) * t;
                // (fastest where it is deepest: towards the outer bank)
                let mitte = s.clamp(-1.0, 1.0) - 0.35 * la.bogen;
                let v = la.tempo * (1.0 - 0.8 * (mitte * mitte).min(1.0)) * if tief_in > 0.0 { (1.0 - tief_in as f32 / 260.0).max(0.0) } else { 1.0 };
                // (a fast current foams along its banks: in a brook of three metres that is all of it, and its banks are both there)
                let schmal = 1.0 - stufe(1.2, 4.5, st.halb[0].max(st.halb[1]) as f64) as f32;
                let v = v.min(3.0 - 2.5 * schmal);
                let e = { let (a, b) = ((st.b.0 - st.a.0) as f64, (st.b.1 - st.a.1) as f64); let l = sqrt(a * a + b * b).max(0.01); [(a / l) as f32, (b / l) as f32] };
                let z = l.wasser.zelle(fx, fz);
                let band = &l.wasser.baender[la.band as usize];
                c[k] = WaterCell { flow: [e[0] * v, e[1] * v], foam: schaum(la.schaum, la.tempo, x, z_(fz)) * (1.0 - 0.6 * schmal), deep: saum(d, z.map_or(0.05, |z| z.tief), je), ..WaterCell::at(y as f64) };
                let klar = if la.kiesbett { 200.0 } else { (255.0 * stufe(0.75, 1.7, la.tempo as f64)).max(120.0 * stufe(0.3, 0.9, la.hang as f64 - 0.5)) };
                let mut q = match band.art { Gewaesser::Graben => [95.0, 0.0, 160.0, 0.0], _ => [255.0 - klar, klar, 0.0, 0.0] };
                // (towards an airfield as brown as its own river: that comes out of the heath)
                let braun = 125.0 * stufe(3600.0, 1700.0, u.abs().max(zz.abs()));
                (q[0], q[2]) = (q[0] - braun.min(q[0]), q[2] + braun);
                if let Some((_, nr)) = see {
                    let m = see_art(&l.wasser.seen[nr as usize]);
                    let t = (tief_in / 260.0).min(1.0);
                    for (a, b) in q.iter_mut().zip(m) {
                        *a += (b as f64 - *a) * t;
                    }
                }
                art[k] = q.map(|v| v as u8);
                nass = true;
            } else if let Some((d, nr)) = see {
                let se = &l.wasser.seen[nr as usize];
                let meer = se.art == Seeart::Meer;
                let z = l.wasser.zelle(fx, fz);
                // (the wind drives it; the sea breaks on its shore)
                let wind = if meer { 0.55 } else if se.art.im_ort() { 0.05 } else { 0.10 };
                let brandung = if meer && a.nr == 0 { 0.55 * stufe(-16.0, -1.0, d as f64) } else { 0.0 };
                c[k] = WaterCell { flow: [0.8 * wind, 0.35 * wind], foam: brandung as f32, deep: saum(d, z.map_or(0.1, |z| z.tief), je), ..WaterCell::at(se.y as f64) };
                art[k] = see_art(se);
                nass = true;
            }
        }
        // ---- what stands around it, for the square as a whole
        if !nass || see < -900.0 || platznah {
            continue;
        }
        // (from the middle of its water: seen from the square's own middle, which may lie ashore, every shore would be a wall)
        let nasse = || (0..T * T).filter(|q| { let c = &c[(q / T) * n + s * T + q % T]; !c.level.is_nan() && c.deep >= 0.0 });
        let zahl = nasse().count();
        if zahl == 0 {
            continue;
        }
        let mitte = nasse().fold([0.0f64; 2], |s, q| [s[0] + (q % T) as f64 / zahl as f64, s[1] + (q / T) as f64 / zahl as f64]);
        let Some(q) = nasse().min_by_key(|q| { let (x, z) = ((q % T) as f64 - mitte[0], (q / T) as f64 - mitte[1]); ((x * x + z * z) * 1000.0) as u32 }) else { continue };
        let y = c[(q / T) * n + s * T + q % T].level;
        let m = super::im_land(wahr[0] + ((q % T) as f64 - 0.5 * T as f64 + 0.5) * je, wahr[1] + ((q / T) as f64 - 0.5 * T as f64 + 0.5) * je);
        let reicht = if a.nr == 0 { 170.0 } else { 420.0 };
        let mut himmel = [0.0f32; 8];
        for (r, h) in himmel.iter_mut().enumerate() {
            let (sn, cs) = sincos(r as f64 * core::f64::consts::FRAC_PI_4);
            let mut d = if a.nr == 0 { 6.0 } else { 30.0 };
            while d < reicht {
                let (x, z) = (m[0] + cs * d, m[1] + sn * d);
                let wald = if l.fluren.decke(x as f32, z as f32).wald() { KRONEN } else { 0.0 };
                // (over the water itself there is nothing)
                let nass = l.wasser.fluss(x as f32, z as f32).is_some_and(|f| f[0] < 0.0) || l.wasser.see(x as f32, z as f32).is_some_and(|s| s.0 < 0.0);
                let hoch = if nass { 0.0 } else { l.wasser.bett(x as f32, z as f32, l.feld.spline(x as f32, z as f32)) as f64 + wald - y };
                if hoch > 0.0 {
                    *h = h.max((hoch / sqrt(hoch * hoch + d * d)) as f32);
                }
                d = d * 1.35 + 2.0;
            }
        }
        for q in 0..T * T {
            c[(q / T) * n + s * T + q % T].skyline = himmel;
        }
    }
    (t, c, art)
}

fn z_(z: f32) -> f64 {
    z as f64
}

/// how white it is by itself: where it falls, in patches (some stones lie higher than others)
fn schaum(s: f32, tempo: f32, x: f64, z: f64) -> f32 {
    if s < 0.01 && tempo < 0.9 {
        return 0.0;
    }
    let fleck = game2_core::munster::rausch(x, z, 5.0, 71);
    let schnell = 0.16 * stufe(0.9, 1.8, tempo as f64);
    // (never a white sheet: water is to be seen between it)
    ((s as f64 + schnell) * (0.25 + 1.3 * stufe(0.35, 0.75, fleck))).min(0.35 + 0.3 * fleck) as f32
}

pub struct Karten {
    /// where each sheet's middle is (None: not made yet)
    mitte: [Option<[f64; 2]>; BLAETTER.len()],
    /// the airfields' own water, two metres a cell
    munster: Arc<Water>,
    klasse: GpuClass,
    /// which sheet is being made; its rows, those that are there; then the whole of it
    im_bau: Option<(usize, [f64; 2])>,
    strom: Strom<Streifen>,
    da: Vec<Streifen>,
    ganz: Strom<Option<Arc<WaterSheet>>>,
    fuegt: Option<Arc<SpinLock<Vec<Streifen>>>>,
    hindernisse: Arc<Vec<Hindernis>>,
    /// for the measurements: the longest a sheet took (µs), how many
    pub laengste: u64,
    pub zahl: u32,
    t0: u64,
}

impl Karten {
    pub fn neu(g: &Gelaende, klasse: GpuClass, hindernisse: Vec<Hindernis>) -> Karten {
        Karten { mitte: [None; BLAETTER.len()], munster: Arc::new(crate::bild_wasser::karte(g, klasse)), klasse, im_bau: None, strom: Strom::neu(Art::Wasser, 0), da: Vec::new(), ganz: Strom::neu(Art::WasserBlatt, 0), fuegt: None, hindernisse: Arc::new(hindernisse), laengste: 0, zahl: 0, t0: 0 }
    }

    /// (for the measurements) sheets that do not lie about the eye
    pub fn fehlt(&self, auge: Vec3, hoch: f64) -> usize {
        usize::from(self.soll(auge, hoch).is_some())
    }

    /// what the eye wants next: the finest first, if one is near enough to see it
    fn soll(&self, auge: Vec3, hoch: f64) -> Option<(usize, [f64; 2])> {
        for (nr, b) in BLAETTER.iter().enumerate() {
            let fern = self.mitte[nr].is_none_or(|m| (m[0] - auge.x).abs().max((m[1] - auge.z).abs()) > b.weit);
            if fern && (nr > 0 || hoch < 900.0 || self.mitte[0].is_none()) {
                let f = |v: f64| { let r = v / b.raster; let i = r as i64 as f64; (if i > r { i - 1.0 } else { i }) * b.raster };
                return Some((nr, [f(auge.x + 0.5 * b.raster), f(auge.z + 0.5 * b.raster)]));
            }
        }
        None
    }

    fn blatt(a: &Auftrag, klasse: GpuClass, hindernisse: &[Hindernis], teile: Vec<Streifen>) -> Option<WaterSheet> {
        let b = &BLAETTER[a.nr];
        let mut k = Water::new(a.ecke, b.zelle, [8, 8]);
        k.size = [b.n as u32; 2];
        k.cells = Vec::with_capacity(b.n * b.n);
        let mut art = Vec::with_capacity(b.n * b.n);
        let mut teile = teile;
        teile.sort_unstable_by_key(|t| t.0);
        for (_, c, s) in teile {
            k.cells.extend(c);
            art.extend(s);
        }
        (k.look, k.detail) = (crate::bild_wasser::aussehen(), WaterDetail::for_class(klasse));
        // ---- what stands around the water was worked out square by square (`zellen`): between their middles it goes over evenly, else the woods' mirror
        // images would end along straight steps
        let m = b.n / T;
        let von: Vec<Option<[f32; 8]>> = (0..m * m).map(|q| (0..T * T).map(|i| &k.cells[(q / m * T + i / T) * b.n + q % m * T + i % T]).find(|c| !c.level.is_nan()).map(|c| c.skyline)).collect();
        for (i, c) in k.cells.iter_mut().enumerate().filter(|c| !c.1.level.is_nan()) {
            let u = [i % b.n, i / b.n].map(|v| (v as f32 + 0.5) / T as f32 - 0.5);
            let a = u.map(|u| u.max(0.0) as usize);
            let f = [(u[0] - a[0] as f32).max(0.0), (u[1] - a[1] as f32).max(0.0)];
            let (mut summe, mut teil) = ([0.0f32; 8], 0.0f32);
            for (x, z, w) in [(0, 0, (1.0 - f[0]) * (1.0 - f[1])), (1, 0, f[0] * (1.0 - f[1])), (0, 1, (1.0 - f[0]) * f[1]), (1, 1, f[0] * f[1])] {
                if let Some(h) = von[(a[1] + z).min(m - 1) * m + (a[0] + x).min(m - 1)].filter(|_| w > 0.0) {
                    summe.iter_mut().zip(h).for_each(|(s, h)| *s += w * h);
                    teil += w;
                }
            }
            if teil > 0.0 {
                c.skyline = summe.map(|s| s / teil);
            }
        }
        // ---- wakes behind what stands in the current
        if a.nr == 0 {
            for h in hindernisse {
                let (i, j) = (((h.ort[0] - a.ecke[0]) / b.zelle), ((h.ort[1] - a.ecke[1]) / b.zelle));
                let r = ((h.weit + 2.0 * h.halb) / b.zelle) as i32 + 1;
                if i < 0.0 || j < 0.0 || i >= b.n as f64 || j >= b.n as f64 {
                    continue;
                }
                let f = k.cells[j as usize * b.n + i as usize].flow;
                let v = sqrt((f[0] * f[0] + f[1] * f[1]) as f64);
                let e = [f[0] as f64 / v.max(1e-3), f[1] as f64 / v.max(1e-3)];
                for q in (j as i32 - r).max(0)..=(j as i32 + r).min(b.n as i32 - 1) {
                    for p in (i as i32 - r).max(0)..=(i as i32 + r).min(b.n as i32 - 1) {
                        let c = &mut k.cells[q as usize * b.n + p as usize];
                        if c.level.is_nan() {
                            continue;
                        }
                        let (dx, dz) = (a.ecke[0] + (p as f64 + 0.5) * b.zelle - h.ort[0], a.ecke[1] + (q as f64 + 0.5) * b.zelle - h.ort[1]);
                        let (lang, quer) = (dx * e[0] + dz * e[1], (dx * e[1] - dz * e[0]).abs());
                        if lang > -h.halb - b.zelle && lang < h.weit && quer < h.halb + 0.6 * b.zelle + 0.10 * lang.max(0.0) {
                            c.foam = c.foam.max((0.55 * stufe(0.12, 0.8, v) * stufe(h.weit, 0.0, lang)) as f32);
                        }
                    }
                }
            }
        }
        WaterSheet::new(&k, &arten(), &art).map(|b| if a.nr + 1 == BLAETTER.len() { b.fading(2200.0) } else { b }).inspect_err(|e| crate::out(&alloc::format!("  ein Wasserblatt fehlt: {e}\n"))).ok()
    }

    /// after the squares: the sheets about the eye
    pub fn setzen(&mut self, s: &mut Scene, w: &Arc<Welt>, sch: &Schlange, b: &Blick, sofort: bool) -> gpu::Result<()> {
        let ecke = |nr: usize, m: [f64; 2]| { let h = 0.5 * BLAETTER[nr].n as f64 * BLAETTER[nr].zelle; [m[0] - h, m[1] - h] };
        let reihen = |nr: usize| BLAETTER[nr].n / T;
        if sofort {
            // (what was on its way is of no use any more)
            self.strom.weiter(sch, Vec::new(), false, |_| (0, Vec::new(), Vec::new()));
            self.ganz.weiter(sch, Vec::new(), false, |_| None);
            (self.im_bau, self.fuegt) = (None, None);
            self.da.clear();
            while let Some((nr, m)) = self.soll(b.auge, b.hoch) {
                let a = Auftrag { nr, ecke: ecke(nr, m) };
                let teile = SpinLock::new(Vec::new());
                let _ = plat::parallel_for(reihen(nr), &|t, _| {
                    let z = zellen(w, &self.munster, &a, t);
                    teile.lock().push(z);
                });
                let teile = core::mem::take(&mut *teile.lock());
                if let Some(b) = Karten::blatt(&a, self.klasse, &self.hindernisse, teile) {
                    s.set_water_sheet(nr, Some(Arc::new(b)), true)?;
                }
                self.mitte[nr] = Some(m);
                self.zahl += 1;
            }
            return Ok(());
        }
        // ---- the next one: one at a time, and none while the last one goes up.  (A jump makes the one that is under way useless)
        let will = self.soll(b.auge, b.hoch);
        if self.im_bau.is_some_and(|(nr, m)| (m[0] - b.auge.x).abs().max((m[1] - b.auge.z).abs()) > 2.0 * BLAETTER[nr].weit) {
            (self.im_bau, self.fuegt) = (None, None);
        }
        if self.im_bau.is_none() && let Some((nr, m)) = will.filter(|_| s.water_sheets_coming() == 0) {
            (self.im_bau, self.t0) = (Some((nr, m)), plat::time_us());
            self.da.clear();
        }
        let Some((nr, m)) = self.im_bau else { return Ok(()) };
        // (each row's number says which sheet it is for: its corner's place)
        let marke = |t: usize| (((m[0] / BLAETTER[nr].raster) as i32) * 4 + nr as i32, ((m[1] / BLAETTER[nr].raster) as i32) * 256 + t as i32);
        if self.fuegt.is_none() {
            let da = &self.da;
            // (a lake without its water in the next hundred metres is as wide as a cell; far away less)
            let eile = (BLAETTER[nr].zelle / (([60.0, 1300.0][nr]) * b.pixel)) as f32;
            let soll = (0..reihen(nr)).filter(|t| !da.iter().any(|d| d.0 == *t)).map(|t| (marke(t), eile)).collect();
            let (w, mu) = (w.clone(), self.munster.clone());
            let a = Auftrag { nr, ecke: ecke(nr, m) };
            let basis = marke(0).1;
            self.strom.weiter(sch, soll, false, move |n| zellen(&w, &mu, &a, (n.1 - basis) as usize));
            for (n, z) in self.strom.warten.drain(..) {
                if n == marke(z.0) {
                    self.da.push(z);
                }
            }
            if self.da.len() < reihen(nr) {
                return Ok(());
            }
            self.fuegt = Some(Arc::new(SpinLock::new(core::mem::take(&mut self.da))));
        }
        let Some(teile) = self.fuegt.clone() else { return Ok(()) };
        let (h, klasse) = (self.hindernisse.clone(), self.klasse);
        self.ganz.weiter(sch, vec![(marke(0), 50.0)], false, move |_| {
            let t = core::mem::take(&mut *teile.lock());
            Karten::blatt(&Auftrag { nr, ecke: ecke(nr, m) }, klasse, &h, t).map(Arc::new)
        });
        while let Some((n, b)) = self.ganz.warten.pop() {
            if n == marke(0) {
                if let Some(b) = b {
                    s.set_water_sheet(nr, Some(b), false)?;
                }
                (self.mitte[nr], self.im_bau, self.fuegt) = (Some(m), None, None);
                self.zahl += 1;
                self.laengste = self.laengste.max(plat::time_us() - self.t0);
            }
        }
        Ok(())
    }
}
