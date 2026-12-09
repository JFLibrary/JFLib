// bilder -- pictures of game 2 offscreen (--bilder DIR), the measurement of a frame (--bench), the group bild: the scripted play
// of game2_core (ablauf.rs) in the baked world, drawn as the window draws it (szene.rs: render3d at the GPU's Quality),
// without the HUD (the window's scripts take those shots: tests/*.uis)
//
//   --bilder DIR   at the play's marks: the market in the third person (the start), the same with the town hall behind
//                  (orte.jfs: anchor rathaus_portal), the open door (behind the figure, and from the market), the workshop
//                  inside (behind the figure, and from the corridor), the figure at the bench, the car on the square (behind
//                  it while it drives), each morning and evening, 1920 x 1080 (--res WxH)
//   --bench        the GPU's time per frame at 1920 x 1080 in three views (the market behind the figure, the workshop, behind the
//                  car), 240 frames after 60, median and 95th percentile (render3d's timestamps), morning
//   bild           the scene offscreen at 480 x 270 (SKIP without a GPU or the baked world): every cell shown, the door's leaves
//                  found in their cell; the camera over the shoulder: the figure's chest left of the picture's middle (kamera.rs:
//                  the pivot right of the head) and not the sky's colour there, the picture's middle beside it not the
//                  figure's

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::ablauf::{self, Schritt, Spieler};
use game2_core::gang::Gangwerk;
use game2_core::spiel::{Spiel, DT};
use gpu::{Access, Buffer, BufferDesc, BufferUsage, ColorAttachment, DataLayout, Device, DeviceDesc, GpuError, Layout, Load, MemoryKind, Texture, TextureDesc, TextureRegion, TextureUsage};
use physics::Vec3;

use crate::szene::{Moment, Szene, Tageszeit};
use crate::welt::Welt;
use crate::{out, Ctx};

/// an offscreen target: the view's format, read back row by row
pub struct Off {
    pub w: u32,
    pub h: u32,
    stride: u32,
    color: Texture,
    rb: Buffer,
    used: bool,
}

impl Off {
    pub fn new(dev: &Device, w: u32, h: u32) -> gpu::Result<Off> {
        let stride = (w * 4).div_ceil(256) * 256;
        Ok(Off {
            w,
            h,
            stride,
            color: dev.create_texture(&TextureDesc::d2(w, h, ui::GPU_VIEW_FORMAT, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC))?,
            rb: dev.create_buffer(&BufferDesc { size: stride as u64 * h as u64, usage: BufferUsage::NONE, memory: MemoryKind::Readback })?,
            used: false,
        })
    }

    /// one frame of the scene; `read`: copy it back and wait (rows without padding, RGBA)
    pub fn frame(&mut self, dev: &Device, v: &mut Szene, read: bool) -> gpu::Result<Option<Vec<u8>>> {
        v.prepare(self.w, self.h)?;
        let mut e = dev.encoder()?;
        let color = ColorAttachment { view: self.color.view(), load: Load::Clear, clear: [0.0; 4], store: true, before: if self.used { Layout::CopySrc } else { Layout::Undefined }, after: Layout::CopySrc };
        v.record(&mut e, color)?;
        if read {
            e.copy_texture_to_buffer(TextureRegion::mip(&self.color, 0), &self.rb, DataLayout { offset: 0, bytes_per_row: self.stride, rows_per_image: 0 });
            e.barrier(Access::COPY_WRITE, Access::HOST_READ);
        }
        let cmd = e.finish()?;
        let id = dev.queue().submit([cmd])?;
        v.submitted_as(id);
        self.used = true;
        if !dev.wait(id, 20_000_000_000)? {
            return Err(GpuError::Invalid("the GPU did not finish within 20 s"));
        }
        if !read {
            return Ok(None);
        }
        let mut raw = vec![0u8; self.rb.size() as usize];
        self.rb.read(0, &mut raw)?;
        let mut img = Vec::with_capacity((self.w * self.h * 4) as usize);
        for y in 0..self.h as usize {
            img.extend_from_slice(&raw[y * self.stride as usize..y * self.stride as usize + (self.w * 4) as usize]);
        }
        Ok(Some(img))
    }
}

pub fn device() -> Result<Device, String> {
    let inst = gpu::Instance::with(&gpu::InstanceDesc { app_name: "game2", validate: false }).map_err(|e| format!("{e}"))?;
    let adapter = inst.adapter().map_err(|e| format!("{e}"))?;
    let dev = adapter.create_device(&DeviceDesc::DEFAULT).map_err(|e| format!("{e}"))?;
    out(&format!("  GPU: {}, level {:?}\n", adapter.info().name, dev.level()));
    Ok(dev)
}

/// a game in the baked world and its scene on a device, every cell shown and its textures up
struct Studio {
    dev: Device,
    s: Spiel,
    sz: Szene,
    off: Off,
    vorher: Moment,
    gang: Gangwerk,
    leute: Vec<Gangwerk>,
}

impl Studio {
    fn neu(w: u32, h: u32) -> Result<Studio, String> {
        let dir = crate::welt::ordner().ok_or("keine gebackene Welt (python apps/game2/tools/welt.py)")?;
        let welt = Arc::new(Welt::laden(&dir)?);
        let (s, _) = crate::t_spiel::welt_spiel(&welt)?;
        let mut sz = Szene::neu(Some(welt.clone()), s.orte.clone(), None)?;
        let dev = device()?;
        sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
        let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
        // every cell around the market, their textures up (in frames: laden() gives Frames offscreen)
        let fokus = s.orte.start.ort;
        let n = welt.pack.cells.len() as u32;
        let t0 = plat::time_us();
        for k in 0..4000 {
            sz.streamen(fokus);
            off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
            if sz.stats.cells >= n && sz.stats.waiting == 0 && sz.bereit(fokus, 200.0) {
                out(&format!("  die Welt: {} Zellen gezeigt nach {} Bildern, {:.1} s\n", sz.stats.cells, k + 1, (plat::time_us() - t0) as f64 / 1e6));
                break;
            }
        }
        let vorher = Moment::von(&s);
        let leute = vec![Gangwerk::default(); s.leute.len()];
        Ok(Studio { dev, s, sz, off, vorher, gang: Gangwerk::default(), leute })
    }

    /// the picture now from the game's state (the gaits stepped by a tick)
    fn bild(&mut self, zeit: Tageszeit) {
        let jetzt = Moment::von(&self.s);
        let g = self.sz.gang_takt().clone();
        self.gang.step(&g, if self.s.modus == game2_core::spiel::Modus::ZuFuss { self.s.tempo() } else { 0.0 }, DT);
        for l in self.leute.iter_mut() {
            l.step(&g, 0.0, DT);
        }
        let (vorher, gang) = (self.vorher, self.gang);
        let leute = self.leute.clone();
        self.sz.bild.setzen(&self.s, &vorher, &jetzt, 1.0, gang, &leute);
        self.sz.bild.zeit = zeit;
        self.vorher = jetzt;
    }

    /// a tick of the game and the picture of it (not read back)
    fn tick(&mut self, e: &game2_core::spiel::Eingabe, zeit: Tageszeit) -> Result<(), String> {
        self.s.tick(e);
        self.bild(zeit);
        self.off.frame(&self.dev, &mut self.sz, false).map_err(|e| format!("{e}"))?;
        Ok(())
    }

    /// `n` frames of the picture now (the exposure settles), the last one read back
    fn schuss(&mut self, n: u32) -> Result<Vec<u8>, String> {
        for _ in 0..n {
            self.off.frame(&self.dev, &mut self.sz, false).map_err(|e| format!("{e}"))?;
        }
        self.off.frame(&self.dev, &mut self.sz, true).map_err(|e| format!("{e}"))?.ok_or_else(|| String::from("kein Bild"))
    }
}

fn speichern(dir: &str, name: &str, img: &[u8], w: u32, h: u32) -> bool {
    let path = format!("{dir}/{name}.png");
    let ok = plat::write_file(&path, &img_png::encode(img, w as usize, h as usize, w as usize * 4, false));
    out(&format!("  {} {path}\n", if ok { "ok  " } else { "FEHLER" }));
    ok
}

fn aufloesung() -> (u32, u32) {
    crate::arg("--res").and_then(|r| {
        let (a, b) = r.split_once('x')?;
        Some((a.parse().ok()?, b.parse().ok()?))
    }).unwrap_or((1920, 1080))
}

/// a fixed camera (eye, target in the market) for a picture
fn kamera(st: &mut Studio, eye: Vec3, ziel: Vec3) {
    let f = (ziel - eye).normalize_or_zero();
    st.sz.bild.ansicht = game::View { eye, forward: f, up: Vec3::Y };
}

pub fn run(dir: &str) -> i32 {
    let dir = String::from(dir.trim_end_matches(['/', '\\']));
    let (w, h) = aufloesung();
    let mut st = match Studio::neu(w, h) {
        Ok(s) => s,
        Err(e) => {
            out(&format!("game2 --bilder: {e}\n"));
            return 1;
        }
    };
    let schritte = ablauf::geschichte(&st.s.orte);
    let mut p = Spieler::neu(schritte);
    let mut fehler = 0;
    let mut gesehen = 0;
    let orte = st.s.orte.clone();
    let ws = orte.werkstatt;
    // the pictures at the marks and a few ticks after some of them (the car once it moves)
    let mut nach_auto: Option<u64> = None;
    while !p.fertig() && st.s.takt < 6 * 3600 {
        let e = p.eingabe(&st.s);
        while gesehen < p.marken.len() {
            let m = p.marken[gesehen].0;
            gesehen += 1;
            let mut aufnahmen: Vec<(&str, Option<(Vec3, Vec3)>)> = Vec::new();
            match m {
                "auftrag" => {
                    aufnahmen.push(("markt_lindner", None));
                    // the figure and the coachman with the town hall behind them: from 5 m behind the figure, away from
                    // the town hall's portal, 2 m high, towards the portal 8 m up (its roof turret in the picture)
                    if let Some(r) = orte.anker("rathaus_portal") {
                        let f = st.s.ort();
                        let d = Vec3::new(r.x - f.x, 0.0, r.z - f.z).normalize_or_zero();
                        aufnahmen.push(("markt_rathaus", Some((f - d * 5.0 + Vec3::new(0.0, 2.0, 0.0), r + Vec3::new(0.0, 8.0, 0.0)))));
                    }
                }
                "tuer" => {
                    aufnahmen.push(("tuer_offen", None));
                    // the open door from the market: 9 m in front of the house, a little to the left
                    aufnahmen.push(("werkstatt_tuer_vom_markt", Some((ws.welt(Vec3::new(2.4, 1.7, 9.0)), ws.welt(Vec3::new(4.15, 1.9, 0.0))))));
                }
                "drinnen" => aufnahmen.push(("werkstatt_hinter_der_figur", None)),
                "repariert" => {
                    aufnahmen.push(("werkbank_figur", None));
                    aufnahmen.push(("werkstatt_vom_flur", Some((ws.welt(Vec3::new(4.15, 1.95, -1.15)), ws.welt(Vec3::new(4.3, 1.0, -5.8))))));
                    aufnahmen.push(("werkstatt_ecke", Some((ws.welt(Vec3::new(1.2, 2.2, -6.9)), ws.welt(Vec3::new(6.0, 0.9, -2.6))))));
                    aufnahmen.push(("werkstatt_pult", Some((ws.welt(Vec3::new(2.9, 1.8, -2.4)), ws.welt(Vec3::new(0.9, 1.25, -4.1))))));
                }
                "schulden" => aufnahmen.push(("markt_hagedorn", None)),
                "auto" => nach_auto = Some(st.s.takt + 150),
                _ => {}
            }
            for (name, cam) in aufnahmen {
                for zeit in [Tageszeit::Morgen, Tageszeit::Abend] {
                    st.bild(zeit);
                    if let Some((eye, ziel)) = cam {
                        kamera(&mut st, eye, ziel);
                    }
                    match st.schuss(12) {
                        Ok(img) => {
                            if !speichern(&dir, &format!("{name}_{}", if zeit == Tageszeit::Morgen { "morgen" } else { "abend" }), &img, w, h) {
                                fehler += 1;
                            }
                        }
                        Err(x) => {
                            out(&format!("  {name}: {x}\n"));
                            fehler += 1;
                        }
                    }
                }
            }
        }
        if p.fertig() {
            break;
        }
        if let Err(x) = st.tick(&e, Tageszeit::Morgen) {
            out(&format!("game2 --bilder: {x}\n"));
            return 1;
        }
        if nach_auto.is_some_and(|t| st.s.takt == t) {
            for zeit in [Tageszeit::Morgen, Tageszeit::Abend] {
                st.bild(zeit);
                match st.schuss(12) {
                    Ok(img) => {
                        if !speichern(&dir, &format!("auto_fahrt_{}", if zeit == Tageszeit::Morgen { "morgen" } else { "abend" }), &img, w, h) {
                            fehler += 1;
                        }
                    }
                    Err(_) => fehler += 1,
                }
            }
        }
    }
    if let Some(f) = &p.fehler {
        out(&format!("game2 --bilder: das Spiel scheitert: {f}\n"));
        return 1;
    }
    if fehler == 0 { 0 } else { 1 }
}

/// --bench: the GPU's time per frame in three views
pub fn bench() -> i32 {
    let (w, h) = aufloesung();
    let mut st = match Studio::neu(w, h) {
        Ok(s) => s,
        Err(e) => {
            out(&format!("game2 --bench: {e}\n"));
            return 1;
        }
    };
    if let Some(q) = st.sz.quality() {
        out(&format!("  Messung: {w} x {h}, Klasse {:?}, 240 Bilder nach 60, Morgen\n", q.class));
    }
    // the views: behind the figure on the market (the start), in the workshop, behind the car on the square
    let schritte = ablauf::geschichte(&st.s.orte);
    let mut p = Spieler::neu(schritte);
    let mut gesehen = 0;
    let mut ansichten: Vec<(&str, Moment)> = Vec::new();
    while !p.fertig() && st.s.takt < 6 * 3600 {
        let e = p.eingabe(&st.s);
        while gesehen < p.marken.len() {
            let m = p.marken[gesehen].0;
            gesehen += 1;
            if matches!(m, "auftrag" | "drinnen" | "gefahren") {
                ansichten.push((m, Moment::von(&st.s)));
            }
        }
        if p.fertig() {
            break;
        }
        st.s.tick(&e);
        let _ = Schritt::Warte(0);
    }
    for (name, m) in ansichten {
        st.sz.bild.setzen(&st.s, &m, &m, 1.0, Gangwerk::default(), &[]);
        st.sz.bild.zeit = Tageszeit::Morgen;
        if let Some(sc) = st.sz.scene_mut() {
            sc.set_stats(true);
            let _ = sc.take_stats();
        }
        for _ in 0..300 {
            if st.off.frame(&st.dev, &mut st.sz, false).is_err() {
                return 1;
            }
        }
        let Some(sc) = st.sz.scene_mut() else { return 1 };
        sc.collect_stats();
        let stats = sc.take_stats();
        sc.set_stats(false);
        // (the first 60 frames of the view warm up: its exposure settles)
        let mut t: Vec<f64> = stats.iter().skip(60).filter_map(|x| x.stamps.map(|a| a[3] - a[0])).collect();
        t.sort_by(|a, b| a.total_cmp(b));
        if t.is_empty() {
            out(&format!("  {name}: keine Zeitstempel\n"));
            continue;
        }
        let (med, p95) = (t[t.len() / 2], t[(t.len() * 95 / 100).min(t.len() - 1)]);
        out(&format!("  {name:<9} GPU {med:6.2} ms Median, {p95:6.2} ms 95. Perzentil ({:.0} Bilder/s), {} Instanzen\n", 1000.0 / med, st.sz.instanzen()));
    }
    0
}

/// the group bild
pub fn test(c: &mut Ctx) {
    if crate::welt::ordner().is_none() {
        c.skip("keine gebackene Welt (python apps/game2/tools/welt.py)");
        return;
    }
    let mut st = match Studio::neu(480, 270) {
        Ok(s) => s,
        Err(e) if e.contains("GPU") || e.contains("adapter") || e.contains("Vulkan") => {
            c.skip(&e);
            return;
        }
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let n = st.sz.welt.as_ref().map_or(0, |w| w.pack.cells.len() as u32);
    c.check(st.sz.stats.cells == n && st.sz.stats.waiting == 0, || format!("{} von {n} Zellen gezeigt, {} warten", st.sz.stats.cells, st.sz.stats.waiting));
    st.bild(Tageszeit::Morgen);
    let img = st.schuss(6);
    c.check(st.sz.stats.tuer_teile >= 5, || format!("{} Teile der Türflügel in ihrer Zelle gefunden", st.sz.stats.tuer_teile));
    match img {
        Ok(img) => {
            // the figure's chest (1.25 m over its feet) where the view puts it: left of the middle, not the sky's colour
            let (w, h) = (480usize, 270usize);
            let v = st.sz.bild.ansicht;
            let brust = st.s.ort() + Vec3::new(0.0, 1.25, 0.0) - v.eye;
            let (x, y, z) = (brust.dot(v.right()), brust.dot(v.up), brust.dot(v.forward));
            let (s, co) = physics::math::sincos(0.5 * st.sz.bild.fov);
            let t = s / co;
            let px_x = ((x / (z * t * w as f64 / h as f64) + 1.0) * 0.5 * w as f64) as i64;
            let px_y = ((1.0 - y / (z * t)) * 0.5 * h as f64) as i64;
            c.check(z > 1.0 && px_x > w as i64 / 4 && px_x < w as i64 * 47 / 100 && px_y > 0 && px_y < h as i64, || format!("die Brust der Figur bei Pixel ({px_x}, {px_y}), {z:.2} m vor dem Auge: nicht links der Bildmitte"));
            let px = |x: usize, y: usize| &img[(y * w + x) * 4..(y * w + x) * 4 + 3];
            let himmel = px(w / 2, 2);
            let fig = px(px_x.clamp(0, w as i64 - 1) as usize, px_y.clamp(0, h as i64 - 1) as usize);
            let d: i32 = fig.iter().zip(himmel).map(|(a, b)| (*a as i32 - *b as i32).abs()).sum();
            c.check(d > 40, || format!("die Figur nicht zu sehen: {fig:?} gegen den Himmel {himmel:?}"));
            c.note(&format!("die Brust der Figur bei Pixel ({px_x}, {px_y}) von {w} x {h}"));
        }
        Err(e) => {
            c.check(false, || e);
        }
    }
}
