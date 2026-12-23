// bilder -- pictures of game 2 offscreen (--bilder DIR), the measurement of a frame (--bench), the group bild: the scripted play
// of game2_core (ablauf.rs) in the baked world, drawn as the window draws it (szene.rs: render3d at the GPU's Quality),
// without the HUD (the window's scripts take those shots: tests/*.uis)
//
//   --bilder DIR   at the play's marks: the market over the figure's shoulder (the start), the same with the town hall behind
//                  (orte.jfs: anchor rathaus_portal), the open door (behind the figure, and from the market; before wave 5
//                  near under the eaves and at the steps and plinth, for the ambient occlusion), the workshop
//                  inside (behind the figure, and from the corridor), the figure at the bench, the figure walking into the
//                  Hafnergasse to the car (the camera between the lane's walls), the car on the square (behind it while it
//                  drives), (S18) the driver at the wheel from outside (from his door, through the windscreen, from the back
//                  seat, his hands on the wheel; once straight ahead, once while the play steers), each morning and
//                  evening, 1920 x 1080 (--res WxH)
//   --bankbilder DIR   (wave 5) the workshop's bench from the player's seat: every device closed, a part on its way out, opened
//                  with its spare parts laid out, running, morning and evening; the counter with a letter, the shelf
//   --bench        (messung.rs) the frame's time: the quarter loading, three views, the scripted play
//   bild           the scene offscreen at 480 x 270 (SKIP without a GPU or the baked world): every cell shown, the door's leaves
//                  found in their cell; the camera over the shoulder: the figure's chest left of the picture's middle (kamera.rs:
//                  the pivot right of the head) and not the sky's colour there, the picture's middle beside it not the
//                  figure's

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::ablauf::{self, Spieler};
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
        Ok(self.frame_zeiten(dev, v, read)?.0)
    }

    /// (L1, im_bild.rs) a frame, not read back -> µs of the scene's prepare, of record and finish, of submit and the wait for the GPU
    pub fn frame_teile(&mut self, dev: &Device, v: &mut Szene) -> gpu::Result<[u64; 3]> {
        let t0 = plat::time_us();
        v.prepare(self.w, self.h)?;
        let t1 = plat::time_us();
        let mut e = dev.encoder()?;
        let color = ColorAttachment { view: self.color.view(), load: Load::Clear, clear: [0.0; 4], store: true, before: if self.used { Layout::CopySrc } else { Layout::Undefined }, after: Layout::CopySrc };
        v.record(&mut e, color)?;
        let cmd = e.finish()?;
        let t2 = plat::time_us();
        let id = dev.queue().submit([cmd])?;
        v.submitted_as(id);
        self.used = true;
        if !dev.wait(id, 20_000_000_000)? {
            return Err(GpuError::Invalid("the GPU did not finish within 20 s"));
        }
        Ok([t1 - t0, t2 - t1, plat::time_us() - t2])
    }

    /// (engine wave 1; t_rauch.rs) a frame between two stamps -> the GPU's time of it (ms)
    pub fn frame_gpu(&mut self, dev: &Device, v: &mut Szene, ts: &gpu::Timestamps) -> gpu::Result<f64> {
        v.prepare(self.w, self.h)?;
        let mut e = dev.encoder()?;
        e.reset_timestamps(ts, 0, 2);
        e.timestamp(ts, 0);
        let color = ColorAttachment { view: self.color.view(), load: Load::Clear, clear: [0.0; 4], store: true, before: if self.used { Layout::CopySrc } else { Layout::Undefined }, after: Layout::CopySrc };
        v.record(&mut e, color)?;
        e.timestamp(ts, 1);
        let cmd = e.finish()?;
        let id = dev.queue().submit([cmd])?;
        v.submitted_as(id);
        self.used = true;
        if !dev.wait(id, 20_000_000_000)? {
            return Err(GpuError::Invalid("the GPU did not finish within 20 s"));
        }
        let t = ts.read_ms(0, 2)?;
        Ok(t[1] - t[0])
    }

    /// the same -> the picture, the microseconds of the scene's prepare (cells, figures, render3d's prepare) and of the rest
    /// (record, submit, the wait for the GPU, the read back)
    pub fn frame_zeiten(&mut self, dev: &Device, v: &mut Szene, read: bool) -> gpu::Result<(Option<Vec<u8>>, u64, u64)> {
        let t0 = plat::time_us();
        v.prepare(self.w, self.h)?;
        let t1 = plat::time_us();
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
            return Ok((None, t1 - t0, plat::time_us() - t1));
        }
        let mut raw = vec![0u8; self.rb.size() as usize];
        self.rb.read(0, &mut raw)?;
        let mut img = Vec::with_capacity((self.w * self.h * 4) as usize);
        for y in 0..self.h as usize {
            img.extend_from_slice(&raw[y * self.stride as usize..y * self.stride as usize + (self.w * 4) as usize]);
        }
        Ok((Some(img), t1 - t0, plat::time_us() - t1))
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
pub struct Studio {
    pub dev: Device,
    pub s: Spiel,
    pub sz: Szene,
    pub off: Off,
    pub vorher: Moment,
    pub gang: Gangwerk,
    pub leute: Vec<Gangwerk>,
    /// (military wave 2) the training area's soldier: his limbs' playback (t_soldat_bilder.rs steps it)
    pub soldat: game2_core::soldat::Soldatwerk,
    /// (2026-12-16; ruhe.rs, trials) other settings of the anti-aliasing over time
    pub werte: Option<render3d::Temporal>,
}

impl Studio {
    pub fn neu(w: u32, h: u32) -> Result<Studio, String> {
        let dir = crate::welt::ordner().ok_or("keine gebackene Welt (python apps/game2/tools/welt.py)")?;
        let welt = Arc::new(Welt::laden(&dir)?);
        let (s, _) = crate::t_spiel::welt_spiel(&welt)?;
        let mut sz = Szene::neu(Some(welt.clone()), s.orte.clone(), None)?;
        let dev = device()?;
        sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
        let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
        // every cell around the market, their textures up (in frames: laden() gives Frames offscreen)
        let fokus = s.orte.start.ort;
        let t0 = plat::time_us();
        for k in 0..4000 {
            sz.streamen(fokus);
            off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
            // ((before wave 5, S22) every cell the streamer holds: in the quarter's world its four, in the whole town those
            // around the start)
            if sz.alles_da(fokus) {
                out(&format!("  die Welt: {} Zellen gezeigt nach {} Bildern, {:.1} s\n", sz.stats.cells, k + 1, (plat::time_us() - t0) as f64 / 1e6));
                break;
            }
        }
        let vorher = Moment::von(&s);
        let leute = vec![Gangwerk::default(); s.leute.len()];
        Ok(Studio { dev, s, sz, off, vorher, gang: Gangwerk::default(), leute, soldat: Default::default(), werte: None })
    }

    /// (Munster) the same on the training area
    pub fn munster(w: u32, h: u32) -> Result<Studio, String> {
        let dir = crate::welt::ordner().ok_or("keine gebackene Welt (python apps/game2/tools/welt.py)")?;
        let welt = Arc::new(Welt::laden(&dir)?);
        let g = crate::app::munster_gelaende();
        let orte = game2_core::orte::Orte::eingebaut()?;
        let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
        crate::app::munster_hinstellen(&mut s, |a| crate::leicht(a) && welt.hat_munster(a.datei()));
        let mut sz = Szene::munster(welt, s.orte.clone(), g)?;
        sz.uniform = crate::arg("--uniform").unwrap_or_else(|| String::from("de_schuetze"));
        let dev = device()?;
        sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
        let off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
        let vorher = Moment::von(&s);
        Ok(Studio { dev, s, sz, off, vorher, gang: Gangwerk::default(), leute: Vec::new(), soldat: Default::default(), werte: None })
    }

    /// the picture now from the game's state (the gaits stepped by a tick)
    pub fn bild(&mut self, zeit: Tageszeit) {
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
        self.sz.bild.leben = crate::szene::LebenBild::von(&self.s);
        self.vorher = jetzt;
    }

    /// a tick of the game and the picture of it (not read back)
    pub fn tick(&mut self, e: &game2_core::spiel::Eingabe, zeit: Tageszeit) -> Result<(), String> {
        self.s.tick(e);
        self.bild(zeit);
        self.off.frame(&self.dev, &mut self.sz, false).map_err(|e| format!("{e}"))?;
        Ok(())
    }

    /// a frame of the picture now, not read back
    pub fn zeichnen(&mut self) -> Result<(), String> {
        self.off.frame(&self.dev, &mut self.sz, false).map_err(|e| format!("{e}"))?;
        Ok(())
    }

    /// `n` frames of the picture now (the exposure settles), the last one read back
    pub fn bild_lesen(&mut self, n: u32) -> Result<Vec<u8>, String> {
        self.schuss(n)
    }

    fn schuss(&mut self, n: u32) -> Result<Vec<u8>, String> {
        for _ in 0..n {
            self.off.frame(&self.dev, &mut self.sz, false).map_err(|e| format!("{e}"))?;
        }
        self.off.frame(&self.dev, &mut self.sz, true).map_err(|e| format!("{e}"))?.ok_or_else(|| String::from("kein Bild"))
    }
}

pub fn speichern(dir: &str, name: &str, img: &[u8], w: u32, h: u32) -> bool {
    let path = format!("{dir}/{name}.png");
    let ok = plat::write_file(&path, &img_png::encode(img, w as usize, h as usize, w as usize * 4, false));
    out(&format!("  {} {path}\n", if ok { "ok  " } else { "FEHLER" }));
    ok
}

pub fn aufloesung() -> (u32, u32) {
    crate::arg("--res").and_then(|r| {
        let (a, b) = r.split_once('x')?;
        Some((a.parse().ok()?, b.parse().ok()?))
    }).unwrap_or((1920, 1080))
}

/// (S18) the driver's pictures: name, eye and target in the car's model frame (front +z, the driver on the right at x =
/// -0.32), the vertical field of view (degrees)
const FAHRER_KAMERAS: [(&str, [f64; 3], [f64; 3], f64); 4] = [
    ("seite", [-2.0, 1.75, 0.55], [-0.32, 1.32, 0.05], 40.0),
    ("vorn", [-0.75, 2.0, 2.7], [-0.32, 1.38, 0.1], 34.0),
    ("hinten", [0.35, 2.35, -1.7], [-0.32, 1.32, 0.3], 40.0),
    ("haende", [-0.95, 1.9, 0.95], [-0.32, 1.45, 0.22], 30.0),
];

/// the driver from fixed cameras around the car (morning and evening) -> the pictures that failed
fn fahrer_bilder(st: &mut Studio, dir: &str, w: u32, h: u32, name: &str, kameras: &[(&str, [f64; 3], [f64; 3], f64)]) -> u32 {
    let mut fehler = 0;
    for &(k, eye, ziel, fov) in kameras {
        for zeit in [Tageszeit::Morgen, Tageszeit::Abend] {
            st.bild(zeit);
            let m = st.sz.bild.auto.mul(&crate::szene::auto_koerper());
            kamera(st, m.transform_point(Vec3::new(eye[0], eye[1], eye[2])), m.transform_point(Vec3::new(ziel[0], ziel[1], ziel[2])));
            let alt = st.sz.bild.fov;
            st.sz.bild.fov = fov * core::f64::consts::PI / 180.0;
            match st.schuss(12) {
                Ok(img) => {
                    if !speichern(dir, &format!("{name}_{k}_{}", if zeit == Tageszeit::Morgen { "morgen" } else { "abend" }), &img, w, h) {
                        fehler += 1;
                    }
                }
                Err(_) => fehler += 1,
            }
            st.sz.bild.fov = alt;
        }
    }
    fehler
}

/// (S28, before wave 5) the view markt_rathaus turned by this much to the left about its eye (degrees): in the baked quarter
/// the arm of the contact-wire pole at (-176.0, -19.6) stood at the right edge against the sky, its mast just outside the
/// picture (beyond the quarter nothing is built); turned, pole and arm are out of the picture, and the town hall, the
/// half-timbered house to its left and the two figures stay in it
const RATHAUS_DREHUNG: f64 = 4.0;

/// the target `ziel` turned about the vertical through `eye` by `grad` degrees (positive: to the left as the eye sees it)
fn gedreht(eye: Vec3, ziel: Vec3, grad: f64) -> Vec3 {
    let v = ziel - eye;
    let (s, c) = physics::math::sincos(grad * core::f64::consts::PI / 180.0);
    eye + Vec3::new(v.x * c + v.z * s, v.y, v.z * c - v.x * s)
}

/// a fixed camera (eye, target in the market) for a picture.  (Before wave 5) up at right angles to the view, as render3d's
/// Camera wants it: with the world's up, a view down or up was drawn as if it looked nearly level (the pictures of S18
/// showed it, 26 degrees down drawn level; the workshop from the corridor looked 11 degrees down)
fn kamera(st: &mut Studio, eye: Vec3, ziel: Vec3) {
    st.sz.bild.ansicht = ansicht(eye, ziel);
}

/// the view of kamera
pub fn ansicht(eye: Vec3, ziel: Vec3) -> game::View {
    let f = (ziel - eye).normalize_or_zero();
    let rechts = f.cross(Vec3::Y).normalize_or_zero();
    let up = if rechts == Vec3::ZERO { Vec3::Y } else { rechts.cross(f) };
    game::View { eye, forward: f, up }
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
    // the pictures at the marks and a few ticks after some of them (the car once it moves), and in the lane on the way to it
    let mut nach_auto: Option<u64> = None;
    let mut gasse = false;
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
                        // ((S28) turned RATHAUS_DREHUNG to the left: the pole at the quarter's edge out of the picture)
                        let eye = f - d * 5.0 + Vec3::new(0.0, 2.0, 0.0);
                        aufnahmen.push(("markt_rathaus", Some((eye, gedreht(eye, r + Vec3::new(0.0, 8.0, 0.0), RATHAUS_DREHUNG)))));
                    }
                }
                "tuer" => {
                    aufnahmen.push(("tuer_offen", None));
                    // the open door from the market: 9 m in front of the house, a little to the left
                    aufnahmen.push(("werkstatt_tuer_vom_markt", Some((ws.welt(Vec3::new(2.4, 1.7, 9.0)), ws.welt(Vec3::new(4.15, 1.9, 0.0))))));
                    // (S19, the ambient occlusion) near: up under the eaves of the house, and the steps and the plinth where
                    // they meet the pavement
                    aufnahmen.push(("werkstatt_traufe", Some((ws.welt(Vec3::new(6.0, 1.7, 2.6)), ws.welt(Vec3::new(5.2, 8.0, 0.0))))));
                    aufnahmen.push(("werkstatt_sockel", Some((ws.welt(Vec3::new(6.4, 1.1, 2.2)), ws.welt(Vec3::new(4.6, 0.2, 0.0))))));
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
        // (walking into the lane: 3 m before the car's middle, on foot)
        let a = orte.auto.ort;
        if !gasse && st.s.modus == game2_core::spiel::Modus::ZuFuss && p.marken.iter().any(|m| m.0 == "schulden") && Vec3::new(st.s.ort().x - a.x, 0.0, st.s.ort().z - a.z).length() < 3.0 {
            gasse = true;
            for zeit in [Tageszeit::Morgen, Tageszeit::Abend] {
                st.bild(zeit);
                match st.schuss(12) {
                    Ok(img) => {
                        if !speichern(&dir, &format!("hafnergasse_{}", if zeit == Tageszeit::Morgen { "morgen" } else { "abend" }), &img, w, h) {
                            fehler += 1;
                        }
                    }
                    Err(_) => fehler += 1,
                }
            }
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
            fehler += fahrer_bilder(&mut st, &dir, w, h, "fahrer", &FAHRER_KAMERAS);
        }
        // (S18) while the play steers to the right (game2_core ablauf.rs: half throttle, 0.4 to the right, 120 ticks after
        // 240 straight): the hands on the turned wheel
        if nach_auto.is_some_and(|t| st.s.takt == t + 180) {
            fehler += fahrer_bilder(&mut st, &dir, w, h, "fahrer_lenkt", &FAHRER_KAMERAS[1..4]);
        }
    }
    if let Some(f) = &p.fehler {
        out(&format!("game2 --bilder: das Spiel scheitert: {f}\n"));
        return 1;
    }
    if fehler == 0 { 0 } else { 1 }
}

/// (wave 5) the player sits at the bench with this device and these faults: the camera is over it
fn an_die_bank(st: &mut Studio, d: &Arc<game2_core::geraete::Daten>, geraet: usize, fehler: &[u8]) {
    use game2_core::reparatur::{Laden, Werkbank};
    let w = st.s.orte.werkstatt;
    st.s.figur = physics::CharacterState::new(w.welt(Vec3::new(6.2, 0.28, -3.95)));
    let (gier, nick) = st.s.blick_auf(w.welt(Vec3::new(7.0, 1.35, -3.95)));
    (st.s.kamera.yaw, st.s.kamera.pitch) = (gier, nick);
    st.s.kamera_setzen();
    let e = st.s.werkbank.as_ref().map(|b| b.letter());
    let mut b = Werkbank::neu(d.clone());
    b.set_letter(e.flatten());
    b.auflegen(1, geraet as u8, fehler);
    (b.laden, b.an, b.blende) = (Laden::Bank, true, 1.0);
    st.s.werkbank = Some(b);
}

/// `game2 --bankbilder DIR` -> exit code
pub fn bank(dir: &str) -> i32 {
    use game2_core::ablauf::Handwerker;
    use game2_core::reparatur::{Laden, Tat, Werkbank};
    use game2_core::spiel::Eingabe;
    let dir = String::from(dir.trim_end_matches(['/', '\\']));
    let (w, h) = aufloesung();
    let d = match game2_core::geraete::Daten::eingebaut() {
        Ok(d) => Arc::new(d),
        Err(e) => {
            out(&format!("game2 --bankbilder: {e}\n"));
            return 1;
        }
    };
    let mut st = match Studio::neu(w, h) {
        Ok(s) => s,
        Err(e) => {
            out(&format!("game2 --bankbilder: {e}\n"));
            return 1;
        }
    };
    st.s.einrichten(d.clone());
    let nur = crate::arg("--nur").unwrap_or_default();
    let fehler = core::cell::Cell::new(0);
    let foto = |st: &mut Studio, name: &str, zeiten: &[Tageszeit]| {
        for &zeit in zeiten {
            st.bild(zeit);
            st.vorher = Moment::von(&st.s);
            st.bild(zeit);
            match st.schuss(14) {
                Ok(img) => fehler.set(fehler.get() + !speichern(&dir, &format!("{name}_{}", if zeit == Tageszeit::Morgen { "morgen" } else { "abend" }), &img, w, h) as i32),
                Err(x) => {
                    out(&format!("  {name}: {x}\n"));
                    fehler.set(fehler.get() + 1);
                }
            }
        }
    };
    const BEIDE: [Tageszeit; 2] = [Tageszeit::Morgen, Tageszeit::Abend];
    const FRUEH: [Tageszeit; 1] = [Tageszeit::Morgen];
    for (g, x) in d.geraete.iter().enumerate() {
        if !nur.is_empty() && !nur.split(',').any(|n| n == x.id) {
            continue;
        }
        // (the first fault, and the dirt where there is some)
        let mut f: Vec<u8> = vec![0];
        if let Some(k) = x.fehler.iter().position(|f| f.art == game2_core::geraete::Schaden::Schmutz) {
            f.push(k as u8);
        }
        an_die_bank(&mut st, &d, g, &f);
        foto(&mut st, &format!("{}_1_zu", x.id), &BEIDE);
        let hand = Handwerker { zeiger: false, erst_falsch: false };
        let (mut heraus, mut offen, mut hinein, mut takte) = (0, false, false, 0);
        while takte < 60 * 240 {
            takte += 1;
            let Some(b) = st.s.werkbank.as_ref() else { break };
            // (once it runs the hands rest: winding again would start it anew)
            let e = Eingabe { bank: if b.lauf.is_some() { Default::default() } else { hand.eingabe(b) }, ..Eingabe::default() };
            st.s.tick(&e);
            let Some(b) = st.s.werkbank.as_ref() else { break };
            let (tut, laeuft) = (b.tut, b.lauf.is_some_and(|l| l > 3.35));
            let ausgelegt = b.arbeit.as_ref().is_some_and(|a| a.faecher.is_some() && a.hand.is_none()) && b.wahl != game2_core::reparatur::Wahl::Nichts;
            match tut {
                // the second part on its way out, in the middle of it
                Some(t) if matches!(t.tat, Tat::Heraus(_)) && t.t == t.dauer * 3 / 5 => {
                    heraus += 1;
                    if heraus == 2 {
                        foto(&mut st, &format!("{}_2_heraus", x.id), &FRUEH);
                    }
                }
                Some(t) if matches!(t.tat, Tat::Hinein(_)) && t.t == t.dauer * 2 / 5 && !hinein => {
                    hinein = true;
                    foto(&mut st, &format!("{}_4_hinein", x.id), &FRUEH);
                }
                None if !offen && ausgelegt => {
                    offen = true;
                    foto(&mut st, &format!("{}_3_offen", x.id), &BEIDE);
                }
                _ => {}
            }
            if laeuft {
                foto(&mut st, &format!("{}_5_laeuft", x.id), &BEIDE);
                break;
            }
        }
        if takte >= 60 * 240 {
            out(&format!("  {}: nicht repariert\n", x.id));
            fehler.set(fehler.get() + 1);
        }
    }
    // the counter with a letter, the shelf, the bench seen from the room
    if nur.is_empty() || nur.contains("laden") {
        let ws = st.s.orte.werkstatt;
        let mut b = Werkbank::neu(d.clone());
        (b.kunde, b.stueck, b.laden) = (1, 1, Laden::Theke);
        st.s.werkbank = Some(b);
        st.bild(Tageszeit::Morgen);
        for (name, laden, eye, ziel) in [("theke", Laden::Theke, [3.3, 1.75, -1.6], [2.1, 1.3, -2.5]), ("regal", Laden::Regal(u64::MAX), [4.0, 1.7, -5.2], [3.9, 1.65, -7.2])] {
            if let Some(b) = st.s.werkbank.as_mut() {
                b.laden = laden;
            }
            for zeit in BEIDE {
                st.bild(zeit);
                st.vorher = Moment::von(&st.s);
                st.bild(zeit);
                kamera(&mut st, ws.welt(Vec3::from(eye)), ws.welt(Vec3::from(ziel)));
                match st.schuss(14) {
                    Ok(img) => fehler.set(fehler.get() + !speichern(&dir, &format!("{name}_{}", if zeit == Tageszeit::Morgen { "morgen" } else { "abend" }), &img, w, h) as i32),
                    Err(_) => fehler.set(fehler.get() + 1),
                }
            }
        }
    }
    if fehler.get() == 0 { 0 } else { 1 }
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
    // ((before wave 5, S22) the cells the streamer holds: the quarter's four, or those of the whole town around the start)
    let n = st.sz.zellen_geladen();
    c.check(n > 0 && st.sz.stats.cells == n && st.sz.stats.waiting == 0, || format!("{} von {n} Zellen gezeigt, {} warten", st.sz.stats.cells, st.sz.stats.waiting));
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
