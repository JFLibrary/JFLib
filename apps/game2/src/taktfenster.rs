// taktfenster -- (2026-12-16) game2 --takt-fenster [FILE]: the pacing of the pictures in a real window, measured (tests/takt.uis, the suite's
// window on the test monitor; no game, no sound, no input).  Pictures that cost the GPU about what the town does go through a
// swapchain of their own (mailbox, as the game's) for six seconds as the game's loop drew before this round (a wait of 1 ms, which
// Windows may end at its clock's next tick only, each picture of the moment it was begun at) and for six seconds through takt.rs.  Of every
// picture are kept the moment it shows and when the GPU had finished it (handed over, or the picture before it finished, whichever
// was later, plus the GPU's own time of it); which refresh of the display it was first seen at follows from the compositor's clock
// (plat::refresh_clock) as in t_takt.rs: the newest finished picture at each refresh.  Where the clock is not this display's (a second
// monitor with another rate), the mean over sixteen places of its refreshes.  Printed, and written to FILE (the suite
// shows no output of a test that passes): pictures a second, how uneven the steps of the motion are, the largest.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use gpu::{ColorAttachment, CommandEncoder, Device, SubmitId, Swapchain, Timestamps};

use crate::app::display;
use crate::out;
use crate::takt::Takt;

const DAUER_US: u64 = 6_000_000;
/// what a picture is to cost the GPU (us), about the town on an RTX 2070 SUPER: so many render passes over the whole target
const GPU_US: f64 = 7_000.0;
const PLAETZE: usize = 6;

/// a picture: the moment it shows, begun, handed to the GPU, finished, the GPU's time (us)
#[derive(Clone, Copy, Default)]
struct Aufnahme {
    zeigt: f64,
    begonnen: f64,
    ab: f64,
    fertig: f64,
    gpu: f64,
}

struct Last {
    dev: Device,
    sc: Swapchain,
    bild: gpu::Texture,
    ts: Timestamps,
    platz: usize,
    durchgaenge: usize,
    laeuft: Vec<(usize, Aufnahme, SubmitId)>,
    fertig: Vec<Aufnahme>,
}

impl Last {
    /// what the GPU has finished since the last look -> its pictures' costs (us: the CPU's, the GPU's)
    fn sammeln(&mut self) -> Vec<(f64, f64)> {
        let mut neu = Vec::new();
        while let Some(&(k, mut a, id)) = self.laeuft.first() {
            if !self.dev.is_done(id) {
                break;
            }
            self.laeuft.remove(0);
            a.gpu = self.ts.read_ms(2 * k as u32, 2).map_or(0.0, |t| (t[1] - t[0]) * 1000.0);
            a.fertig = a.ab.max(self.fertig.last().map_or(0.0, |v| v.fertig)) + a.gpu;
            neu.push((a.ab - a.begonnen, a.gpu));
            self.fertig.push(a);
        }
        neu
    }

    fn zeichnen(&mut self, zeigt: f64) -> gpu::Result<()> {
        let begonnen = plat::time_us() as f64;
        // (two pictures in flight, as the game's)
        while self.laeuft.len() >= 2 {
            self.dev.wait(self.laeuft[0].2, 1_000_000_000)?;
            self.sammeln();
        }
        let Some(frame) = self.sc.acquire()? else { return Ok(()) };
        self.platz = (self.platz + 1) % PLAETZE;
        let k = 2 * self.platz as u32;
        let mut e: CommandEncoder = self.dev.encoder()?;
        e.reset_timestamps(&self.ts, k, 2);
        e.timestamp(&self.ts, k);
        for i in 0..self.durchgaenge {
            let c = ColorAttachment { view: self.bild.view(), load: gpu::Load::Clear, clear: [i as f32 * 0.01, 0.2, 0.3, 1.0], store: true, before: gpu::Layout::Undefined, after: gpu::Layout::Sampled };
            e.begin_render(&gpu::RenderPassDesc { color: &[c], depth: None });
            e.end_render();
            e.texture_barrier(&self.bild, gpu::Layout::Sampled, gpu::Layout::ColorTarget);
            e.texture_barrier(&self.bild, gpu::Layout::ColorTarget, gpu::Layout::Sampled);
        }
        // (its colour goes with the moment shown)
        let x = (zeigt * 1e-6) as f32;
        let c = ColorAttachment { view: self.sc.view(&frame), load: gpu::Load::Clear, clear: [0.1, 0.2 + 0.1 * (x - (x as i32) as f32), 0.3, 1.0], store: true, before: gpu::Layout::Undefined, after: gpu::Layout::Present };
        e.begin_render(&gpu::RenderPassDesc { color: &[c], depth: None });
        e.end_render();
        e.timestamp(&self.ts, k + 1);
        let cmd = e.finish()?;
        let id = self.sc.present(frame, [cmd])?;
        self.laeuft.push((self.platz, Aufnahme { zeigt, begonnen, ab: plat::time_us() as f64, ..Aufnahme::default() }, id));
        Ok(())
    }

    /// one way for DAUER_US -> its pictures
    fn weg(&mut self, takt: Option<&mut Takt>) -> gpu::Result<Vec<Aufnahme>> {
        self.fertig.clear();
        let mut takt = takt;
        plat::precise_wait(takt.is_some());
        let beginn = plat::time_us();
        let mut anzeige = 0;
        loop {
            let now = plat::time_us();
            if now >= beginn + DAUER_US {
                break;
            }
            let neu = self.sammeln();
            let mut warten = 1;
            match takt.as_deref_mut() {
                Some(t) => {
                    neu.iter().for_each(|&(cpu, gpu)| t.gebraucht(cpu, gpu));
                    if now >= anzeige {
                        anzeige = now + 500_000;
                        let (p, m) = display();
                        t.anzeige(p, m);
                    }
                    if let Some(zeigt) = t.faellig(now) {
                        self.zeichnen(zeigt as f64)?;
                    }
                    warten = t.warten(plat::time_us());
                }
                None => self.zeichnen(now as f64)?,
            }
            plat::wait(plat::time_us() + u64::from(warten) * 1000);
            while plat::evq_pop().is_some() {}
        }
        plat::precise_wait(false);
        self.dev.wait_idle()?;
        self.sammeln();
        Ok(core::mem::take(&mut self.fertig))
    }
}

/// the results of one way, from its pictures and the refreshes' clock
fn auswerten(name: &str, b: &[Aufnahme], periode: f64, moment: f64) -> String {
    if b.len() < 60 || periode <= 0.0 {
        return format!("  takt {name}: nur {} Bilder\n", b.len());
    }
    let b = &b[20.min(b.len() / 2)..];
    if moment <= 0.0 {
        // (nobody knows when this display takes its pictures: the mean over sixteen places of its refreshes)
        let (mut e, mut g) = (0.0, 0.0f64);
        for i in 0..16 {
            let z = gesehen(b, periode, 1.0 + periode * f64::from(i) / 16.0);
            (e, g) = (e + z.0 / 16.0, g.max(z.1));
        }
        return zeile(name, b, periode, &format!("{e:.2} ms daneben im Mittel über ihre Lage (größter {g:.1})"));
    }
    let z = gesehen(b, periode, moment);
    zeile(name, b, periode, &format!("{:.2} ms daneben (größter {:.1}); {} Bilder gesehen bei {} Wechseln, {} ohne neues", z.0, z.1, z.2, z.3, z.4))
}

/// what a display that takes its pictures at `moment` and every `periode` shows of them: the steps' error (root mean square, largest; ms),
/// pictures seen, refreshes, refreshes without a new one
fn gesehen(b: &[Aufnahme], periode: f64, moment: f64) -> (f64, f64, u32, u32, u32) {
    let (von, bis) = (b[0].fertig, b[b.len() - 1].fertig);
    let mut v = moment + (((von - moment) / periode) as i64 as f64) * periode;
    let (mut quadrat, mut groesster, mut n, mut wechsel, mut doppelt) = (0.0f64, 0.0f64, 0u32, 0u32, 0u32);
    let mut letztes: Option<(usize, f64)> = None;
    let mut k = 0;
    while v < bis {
        wechsel += 1;
        let mut da = None;
        while k < b.len() && b[k].fertig <= v {
            da = Some(k);
            k += 1;
        }
        match da {
            Some(i) => {
                if let Some((vor, seit)) = letztes {
                    let e = ((b[i].zeigt - b[vor].zeigt) - (v - seit)) / 1000.0;
                    quadrat += e * e;
                    groesster = groesster.max(e.abs());
                    n += 1;
                }
                letztes = Some((i, v));
            }
            None => doppelt += 1,
        }
        v += periode;
    }
    (physics::math::sqrt(quadrat / f64::from(n.max(1))), groesster, n, wechsel, doppelt)
}

fn zeile(name: &str, b: &[Aufnahme], periode: f64, schritte: &str) -> String {
    let mitte = |f: &dyn Fn(&Aufnahme) -> f64| {
        let mut x: Vec<f64> = b.iter().map(f).collect();
        x.sort_by(|a, b| a.total_cmp(b));
        x[x.len() / 2] / 1000.0
    };
    format!("  takt {name}: {} Bilder, {:.1} je Sekunde, Anzeige {:.2} Hz; die Schritte der Bewegung {schritte}; CPU {:.2} ms, GPU {:.2} ms\n",
            b.len(), (b.len() - 1) as f64 * 1e6 / (b[b.len() - 1].begonnen - b[0].begonnen), 1e6 / periode, mitte(&|a| a.ab - a.begonnen), mitte(&|a| a.gpu))
}

fn messen(fenster: i32) -> Result<String, String> {
    let e = |x: gpu::GpuError| format!("{x}");
    let inst = gpu::Instance::with(&gpu::InstanceDesc { app_name: "game2", validate: false }).map_err(e)?;
    let adapter = inst.adapter().map_err(e)?;
    let dev = adapter.create_device(&gpu::DeviceDesc::DEFAULT).map_err(e)?;
    if !dev.features().swapchain {
        return Ok(String::from("  takt: dieses Gerät zeigt nichts in Fenstern\n"));
    }
    let flaeche = gpu::Surface::new(&inst, fenster).map_err(e)?;
    let sc = dev.create_swapchain(&flaeche, &gpu::SwapchainDesc { present: gpu::PresentMode::Mailbox, ..gpu::SwapchainDesc::DEFAULT }).map_err(e)?;
    let bild = dev.create_texture(&gpu::TextureDesc::d2(2560, 1440, gpu::Format::Rgba16Float, gpu::TextureUsage::COLOR_TARGET | gpu::TextureUsage::SAMPLED)).map_err(e)?;
    let Ok(ts) = dev.create_timestamps(2 * PLAETZE as u32) else { return Ok(String::from("  takt: dieses Gerät misst keine Zeiten\n")) };
    let mut l = Last { dev, sc, bild, ts, platz: 0, durchgaenge: 100, laeuft: Vec::new(), fertig: Vec::new() };
    // (how many passes cost what they are to)
    for _ in 0..8 {
        l.zeichnen(plat::time_us() as f64).map_err(e)?;
    }
    l.dev.wait_idle().map_err(e)?;
    l.sammeln();
    let mitte = {
        let mut x: Vec<f64> = l.fertig.iter().map(|a| a.gpu).collect();
        x.sort_by(|a, b| a.total_cmp(b));
        x.get(x.len() / 2).copied().unwrap_or(0.0)
    };
    l.durchgaenge = (100.0 * GPU_US / mitte.max(1.0)).clamp(2.0, 2_000.0) as usize;
    let mut text = String::new();
    let vorher = l.weg(None).map_err(e)?;
    let (p, m) = display();
    text.push_str(&auswerten("vorher", &vorher, p, m));
    let mut takt = Takt::default();
    let jetzt = l.weg(Some(&mut takt)).map_err(e)?;
    let (p, m) = display();
    text.push_str(&auswerten("jetzt", &jetzt, p, m));
    Ok(text)
}

pub fn run() -> i32 {
    if let Err(e) = gpu::Instance::new().and_then(|i| i.adapter().map(|_| ())) {
        // (no usable GPU is no failure, another error is one)
        let none = matches!(e, gpu::GpuError::NoLoader | gpu::GpuError::NoAdapter | gpu::GpuError::Disabled | gpu::GpuError::Unsupported(_));
        out(&format!("{} game2 --takt-fenster: {e}\n", if none { "SKIP" } else { "FAIL" }));
        return if none { 0 } else { 1 };
    }
    let w = plat::win_create("Takt", 800, 450, plat::PWF_SYSFRAME, plat::PW_NOOWNER, plat::PW_DEFAULT, plat::PW_DEFAULT);
    if w < 0 {
        out("game2 --takt-fenster: kein Fenster\n");
        return 1;
    }
    plat::win_show(w, if plat::env("jfgui_TEST_NOACTIVATE").is_some() { plat::PWS_SHOWNA } else { plat::PWS_SHOW });
    plat::wait(plat::time_us() + 150_000);
    while plat::evq_pop().is_some() {}
    let r = messen(w);
    plat::win_destroy(w);
    match r {
        Ok(t) => {
            out(&t);
            if let Some(datei) = crate::arg("--takt-fenster").filter(|d| !d.starts_with("--")) {
                plat::write_file(&datei, t.as_bytes());
            }
            0
        }
        Err(e) => {
            out(&format!("FAIL game2 --takt-fenster: {e}\n"));
            1
        }
    }
}
