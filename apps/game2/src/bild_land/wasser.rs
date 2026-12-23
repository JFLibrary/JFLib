// bild_land/wasser -- rivers, streams, lakes, the sea
//
//   Karten   the waters as render3d draws them (docs/RENDER3D.md "Wasser"): three sheets of cells one within the other about the eye, 2.5 m, 20 m
//            and 80 m a cell, made anew on the pool's threads when the eye has gone far enough, sent up in pieces.  Their surface lies at its true
//            height; the beds are the ground's (near by the terrain's, from afar the fields' sheets as untergrund.rs fits them)
//   bauen    what the sheets do not show: streams too narrow for the far view's ground, as bands over it

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::flugplatz::{platz, KRONEN};
use game2_core::munster::{stufe, Gelaende};
use landstrich::seen::Seeart;
use landstrich::wasser::Gewaesser;
use physics::math::{clamp, sincos, sqrt};
use physics::Vec3;
use render3d::{GpuClass, Scene, Water, WaterCell, WaterDetail, WaterKind, WaterSheet};
use rt::sync::SpinLock;

use super::untergrund::BREIT;
use super::wege::stoffe::fleck;
use super::{band, offen, Bau, Stoff, Stoffbild, Wann, Welt};

const M: u8 = 4;
const BACH: Stoff = Stoff(M, 0);

pub fn stoffe() -> Vec<Stoffbild> {
    // ---- a stream from the air: dark water between two banks with reeds and earth, its edges torn
    const N: usize = 256;
    let ufer = |u: f64, v: f64| {
        let d = (u - 0.5).abs() * 2.0;
        d + 0.16 * fleck(u, v, [3, 24], 1300) + 0.10 * fleck(u, v, [8, 90], 1301)
    };
    let mut s = Stoffbild::malen(N, |u, v, _, _| {
        let d = ufer(u, v);
        let q = 1.0 + 0.5 * fleck(u, v, [20, 200], 1302) + 0.3 * fleck(u, v, [5, 40], 1303);
        let wasser = [0.205 + 0.05 * fleck(u, v, [3, 30], 1304), 0.255 + 0.05 * fleck(u, v, [3, 30], 1304), 0.265];
        let gruen = [0.33 * q, 0.375 * q, 0.20 * q];
        let erde = [0.36 * q, 0.31 * q, 0.235 * q];
        let k = stufe(0.50, 0.60, d);
        let bank = { let t = stufe(0.62, 0.80, d + 0.5 * fleck(u, v, [4, 30], 1305)); core::array::from_fn::<f64, 3, _>(|i| erde[i] + (gruen[i] - erde[i]) * t) };
        core::array::from_fn(|i| wasser[i] + (bank[i] - wasser[i]) * k)
    });
    let mut glanz = vec![255u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (u, v) = ((x as f64 + 0.5) / N as f64, 1.0 - (y as f64 + 0.5) / N as f64);
            let d = ufer(u, v);
            s.rgba[(y * N + x) * 4 + 3] = (clamp(0.5 + (0.90 - d + 0.2 * fleck(u, v, [12, 120], 1306)) * 6.0, 0.0, 1.0) * 255.0) as u8;
            let rau = 0.10 + 0.85 * stufe(0.48, 0.60, d);
            glanz[(y * N + x) * 4 + 1] = (rau * 255.0) as u8;
            glanz[(y * N + x) * 4 + 2] = 0;
        }
    }
    (s.maske, s.glanz) = (true, Some((N, glanz)));
    let mut v = vec![s];
    v.extend(super::ufer::stoffe());
    v
}

/// a stream from afar: the ground's water without its bed, over the fields
pub fn bauen(w: &Welt, b: &mut Bau, i: i32, k: i32) {
    let l = w.l;
    super::ufer::grob(w, b, i, k);
    for &(s, q) in &w.an(i, k).baeche {
        let st = &l.wasser.baeche[s as usize];
        let q = q as usize;
        if st.halb[q].max(st.halb[q - 1]) > BREIT {
            continue;
        }
        // (its water in the picture's middle half)
        let h = [st.halb[q - 1], st.halb[q]].map(|h| 1.9 * h.max(0.45) as f64);
        band(b, BACH, Wann::Fern, &st.punkte, q, h, 24.0, 0.0, 24.0, &|x, z, _| offen(l, x, z) + 0.45);
    }
}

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

const BLAETTER: [Blatt; 3] = [
    Blatt { zelle: 2.5, n: 1024, raster: 160.0, weit: 330.0 },
    Blatt { zelle: 20.0, n: 1024, raster: 640.0, weit: 2400.0 },
    Blatt { zelle: 80.0, n: 1024, raster: 2560.0, weit: 9000.0 },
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
}

/// what a lake is: shares of the four kinds
fn see_art(a: Seeart) -> [u8; 4] {
    match a {
        Seeart::Meer => [0, 0, 0, 255],
        Seeart::See => [120, 50, 0, 85],
        Seeart::Maar | Seeart::Bergsee => [0, 235, 0, 20],
        Seeart::Moorsee => [40, 0, 215, 0],
        Seeart::Altarm => [200, 0, 55, 0],
        Seeart::Stausee => [90, 125, 0, 40],
        Seeart::Teich => [235, 0, 20, 0],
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

/// the cells of rows of squares `t0 .. t1` of a sheet
fn zellen(w: &Welt, munster: &Water, a: &Auftrag, t: usize) -> Streifen {
    let l = w.l;
    let b = &BLAETTER[a.nr];
    let (n, je) = (b.n, b.zelle);
    let mut c = vec![WaterCell::DRY; n * T];
    let mut art = vec![[0u8; 4]; n * T];
    // (wet as far as a cell's corner)
    let rand = if a.nr == 2 { 0.0 } else { 0.71 * je };
    let halb = 0.7072 * T as f64 * je;
    let schmal = [0.0, BREIT, 32.0][a.nr];
    for s in 0..n / T {
        let m = [a.ecke[0] + (s as f64 + 0.5) * T as f64 * je, a.ecke[1] + (t as f64 + 0.5) * T as f64 * je];
        // (beyond the region's edge the land is mirrored, its sea with it)
        let spiegel = |p: [f64; 2]| [super::gespiegelt(p[0], super::X0, super::X1), super::gespiegelt(p[1], super::Z0, super::Z1)];
        let wahr = m;
        let m = spiegel(m);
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
            let [x, z] = spiegel([x, z]);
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
                let e = { let (a, b) = ((st.b.0 - st.a.0) as f64, (st.b.1 - st.a.1) as f64); let l = sqrt(a * a + b * b).max(0.01); [(a / l) as f32, (b / l) as f32] };
                let z = l.wasser.zelle(fx, fz);
                let band = &l.wasser.baender[la.band as usize];
                c[k] = WaterCell { flow: [e[0] * v, e[1] * v], foam: schaum(la.schaum, la.tempo, x, z_(fz)), deep: z.map_or(0.05, |z| z.tief).max(0.0), ..WaterCell::at(y as f64) };
                let klar = if la.kiesbett { 200.0 } else { (255.0 * stufe(0.75, 1.7, la.tempo as f64)).max(120.0 * stufe(0.3, 0.9, la.hang as f64 - 0.5)) };
                let mut q = match band.art { Gewaesser::Graben => [95.0, 0.0, 160.0, 0.0], _ => [255.0 - klar, klar, 0.0, 0.0] };
                // (towards an airfield as brown as its own river: that comes out of the heath)
                let braun = 125.0 * stufe(3600.0, 1700.0, u.abs().max(zz.abs()));
                (q[0], q[2]) = (q[0] - braun.min(q[0]), q[2] + braun);
                if let Some((_, nr)) = see {
                    let m = see_art(l.wasser.seen[nr as usize].art);
                    let t = (tief_in / 260.0).min(1.0);
                    for (a, b) in q.iter_mut().zip(m) {
                        *a += (b as f64 - *a) * t;
                    }
                }
                art[k] = q.map(|v| v as u8);
                nass = true;
                let _ = d;
            } else if let Some((d, nr)) = see {
                let se = &l.wasser.seen[nr as usize];
                let meer = se.art == Seeart::Meer;
                let z = l.wasser.zelle(fx, fz);
                // (the wind drives it; the sea breaks on its shore)
                let wind = if meer { 0.55 } else { 0.10 };
                let brandung = if meer && a.nr == 0 { 0.55 * stufe(-16.0, -1.0, d as f64) } else { 0.0 };
                c[k] = WaterCell { flow: [0.8 * wind, 0.35 * wind], foam: brandung as f32, deep: z.map_or(0.1, |z| z.tief).max(0.0), ..WaterCell::at(se.y as f64) };
                art[k] = see_art(se.art);
                nass = true;
            }
        }
        // ---- what stands around it, for the square as a whole
        if !nass || a.nr == 2 || see < -900.0 || platznah {
            continue;
        }
        let y = l.wasser.see(m[0] as f32, m[1] as f32).filter(|s| s.0 < 0.0).map(|s| s.1).or(l.wasser.fluss(m[0] as f32, m[1] as f32).map(|f| f[1])).unwrap_or(0.0) as f64;
        let reicht = if a.nr == 0 { 170.0 } else { 420.0 };
        let mut himmel = [0.0f32; 8];
        for (r, h) in himmel.iter_mut().enumerate() {
            let (sn, cs) = sincos(r as f64 * core::f64::consts::FRAC_PI_4);
            let mut d = if a.nr == 0 { 6.0 } else { 60.0 };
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
    ((s as f64 + schnell) * (0.25 + 1.3 * stufe(0.35, 0.75, fleck))) as f32
}

type Ablage = Arc<SpinLock<(Vec<Streifen>, Option<WaterSheet>)>>;

pub struct Karten {
    /// where each sheet's middle is (None: not made yet)
    mitte: [Option<[f64; 2]>; 3],
    /// the airfields' own water, two metres a cell
    munster: Arc<Water>,
    klasse: GpuClass,
    /// at work: which, its strips, or being put together
    arbeit: plat::Job,
    fertigen: plat::Job,
    im_bau: Option<(usize, [f64; 2])>,
    fuegt: bool,
    ablage: Ablage,
    hindernisse: Arc<Vec<Hindernis>>,
    /// for the measurements: the longest a sheet took (µs), how many
    pub laengste: u64,
    pub zahl: u32,
    t0: u64,
}

impl Karten {
    pub fn neu(g: &Gelaende, klasse: GpuClass, hindernisse: Vec<Hindernis>) -> Karten {
        Karten { mitte: [None; 3], munster: Arc::new(crate::bild_wasser::karte(g, klasse)), klasse, arbeit: plat::Job::new(), fertigen: plat::Job::new(), im_bau: None, fuegt: false, ablage: Arc::new(SpinLock::new((Vec::new(), None))), hindernisse: Arc::new(hindernisse), laengste: 0, zahl: 0, t0: 0 }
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

    fn blatt(w: &Welt, a: &Auftrag, klasse: GpuClass, hindernisse: &[Hindernis], teile: Vec<Streifen>) -> Option<WaterSheet> {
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
        let _ = w;
        WaterSheet::new(&k, &arten(), &art).ok()
    }

    /// after the squares: the sheets about the eye (`hoch`: over the ground)
    pub fn setzen(&mut self, s: &mut Scene, w: &Arc<Welt>, auge: Vec3, hoch: f64, sofort: bool) -> gpu::Result<()> {
        let ecke = |nr: usize, m: [f64; 2]| { let h = 0.5 * BLAETTER[nr].n as f64 * BLAETTER[nr].zelle; [m[0] - h, m[1] - h] };
        let reihen = |nr: usize| BLAETTER[nr].n / T;
        if sofort {
            while let Some((nr, m)) = self.im_bau.is_none().then(|| self.soll(auge, hoch)).flatten() {
                let a = Auftrag { nr, ecke: ecke(nr, m) };
                let teile = SpinLock::new(Vec::new());
                let _ = plat::parallel_for(reihen(nr), &|t, _| {
                    let z = zellen(w, &self.munster, &a, t);
                    teile.lock().push(z);
                });
                let teile = core::mem::take(&mut *teile.lock());
                if let Some(b) = Karten::blatt(w, &a, self.klasse, &self.hindernisse, teile) {
                    s.set_water_sheet(nr, Some(Arc::new(b)), true)?;
                }
                self.mitte[nr] = Some(m);
                self.zahl += 1;
            }
            return Ok(());
        }
        match self.im_bau {
            None => {
                // (one at a time, and none while the last one goes up)
                let Some((nr, m)) = self.soll(auge, hoch).filter(|_| s.water_sheets_coming() == 0) else { return Ok(()) };
                let (w, mu, ab) = (w.clone(), self.munster.clone(), self.ablage.clone());
                let a = Auftrag { nr, ecke: ecke(nr, m) };
                self.arbeit.set(reihen(nr) as u64, move |t, _| {
                    let z = zellen(&w, &mu, &a, t);
                    ab.lock().0.push(z);
                });
                if self.arbeit.start() {
                    (self.im_bau, self.fuegt, self.t0) = (Some((nr, m)), false, plat::time_us());
                }
            }
            Some((nr, m)) if !self.fuegt => {
                if self.arbeit.done() {
                    let teile = core::mem::take(&mut self.ablage.lock().0);
                    let teile = SpinLock::new(teile);
                    let (w, ab, h, klasse) = (w.clone(), self.ablage.clone(), self.hindernisse.clone(), self.klasse);
                    self.fertigen.set(1, move |_, _| {
                        let t = core::mem::take(&mut *teile.lock());
                        let b = Karten::blatt(&w, &Auftrag { nr, ecke: ecke(nr, m) }, klasse, &h, t);
                        ab.lock().1 = b;
                    });
                    self.fuegt = self.fertigen.start();
                }
            }
            Some((nr, m)) => {
                if self.fertigen.done() {
                    let b = self.ablage.lock().1.take();
                    if let Some(b) = b {
                        s.set_water_sheet(nr, Some(Arc::new(b)), false)?;
                    }
                    self.mitte[nr] = Some(m);
                    self.im_bau = None;
                    self.zahl += 1;
                    self.laengste = self.laengste.max(plat::time_us() - self.t0);
                }
            }
        }
        Ok(())
    }
}
