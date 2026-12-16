// taktfenster -- (2026-12-16) game2 --takt-fenster --auto-close 14000: the pacing of the pictures in a real window, measured (tests/
// takt.uis, the suite's window on the test monitor; no game, no sound, no input).  A view that costs the GPU about what the town
// does is drawn for six seconds as the window drew before this round (a timer of 1 ms, each picture of the moment it was begun at)
// and for six seconds through takt.rs.  Of every picture are kept the moment it shows and when the GPU had finished it (handed over,
// or the picture before it finished, whichever was later, plus the GPU's own time of it); which refresh of the display it was first seen at follows from the compositor's clock
// (plat::refresh_clock) as in t_takt.rs: the newest finished picture at each refresh.  Printed: pictures a second, how uneven the
// steps of the motion are, the largest, refreshes that showed a picture again although a new one was due.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use gpu::{ColorAttachment, CommandEncoder, Device, SubmitId, Timestamps};
use ui::*;

use crate::app::{display, TIMER_FRAME};
use crate::out;
use crate::takt::Takt;

const DAUER_US: u64 = 6_000_000;
const ID: u32 = 100;
/// render passes over the whole target and its copies, enough for some milliseconds of the GPU
const DURCHGAENGE: usize = 60;

/// a picture: the moment it shows, begun, handed to the GPU, finished (us)
#[derive(Clone, Copy, Default)]
struct Aufnahme {
    zeigt: f64,
    begonnen: f64,
    ab: f64,
    fertig: f64,
    gpu: f64,
}

/// the load: clears of a large image, again and again
#[derive(Default)]
struct Last {
    bild: Option<gpu::Texture>,
    ts: Option<Timestamps>,
    dev: Option<Device>,
    platz: usize,
    laeuft: Vec<(usize, Aufnahme, SubmitId)>,
    jetzt: Aufnahme,
    fertig: Vec<Aufnahme>,
}

const PLAETZE: usize = 6;

impl Last {
    /// what the GPU has finished since the last look -> its pictures' costs (us: the CPU's, the GPU's)
    fn sammeln(&mut self) -> Vec<(f64, f64)> {
        let mut neu = Vec::new();
        let (Some(dev), Some(ts)) = (self.dev.clone(), self.ts.clone()) else { return neu };
        while let Some(&(k, mut a, id)) = self.laeuft.first() {
            if !dev.is_done(id) {
                break;
            }
            self.laeuft.remove(0);
            a.gpu = ts.read_ms(2 * k as u32, 2).map_or(0.0, |t| (t[1] - t[0]) * 1000.0);
            a.fertig = a.ab.max(self.fertig.last().map_or(0.0, |v| v.fertig)) + a.gpu;
            neu.push((a.ab - a.begonnen, a.gpu));
            self.fertig.push(a);
        }
        neu
    }
}

impl GpuContent for Last {
    fn attach(&mut self, dev: &Device) -> gpu::Result<()> {
        self.bild = Some(dev.create_texture(&gpu::TextureDesc::d2(2560, 1440, gpu::Format::Rgba16Float, gpu::TextureUsage::COLOR_TARGET | gpu::TextureUsage::SAMPLED))?);
        self.ts = dev.create_timestamps(2 * PLAETZE as u32).ok();
        self.dev = Some(dev.clone());
        Ok(())
    }

    fn detach(&mut self) {
        *self = Last { fertig: core::mem::take(&mut self.fertig), ..Last::default() };
    }

    fn draw<'a>(&'a mut self, e: &mut CommandEncoder<'a>, target: ColorAttachment<'a>, _size: (u32, u32)) -> gpu::Result<()> {
        self.platz = (self.platz + 1) % PLAETZE;
        let k = 2 * self.platz as u32;
        if let Some(t) = &self.ts {
            e.reset_timestamps(t, k, 2);
            e.timestamp(t, k);
        }
        if let Some(b) = &self.bild {
            for i in 0..DURCHGAENGE {
                let c = ColorAttachment { view: b.view(), load: gpu::Load::Clear, clear: [i as f32 * 0.01, 0.2, 0.3, 1.0], store: true, before: gpu::Layout::Undefined, after: gpu::Layout::Sampled };
                e.begin_render(&gpu::RenderPassDesc { color: &[c], depth: None });
                e.end_render();
                e.texture_barrier(b, gpu::Layout::Sampled, gpu::Layout::ColorTarget);
                e.texture_barrier(b, gpu::Layout::ColorTarget, gpu::Layout::Sampled);
            }
        }
        // (a bar that moves with the moment shown)
        let x = (self.jetzt.zeigt * 1e-6) as f32;
        e.begin_render(&gpu::RenderPassDesc { color: &[ColorAttachment { clear: [0.1, 0.2 + 0.1 * (x - (x as i32) as f32), 0.3, 1.0], ..target }], depth: None });
        e.end_render();
        if let Some(t) = &self.ts {
            e.timestamp(t, k + 1);
        }
        Ok(())
    }

    fn submitted(&mut self, id: SubmitId) {
        self.jetzt.ab = plat::time_us() as f64;
        let a = self.jetzt;
        self.laeuft.push((self.platz, a, id));
    }
}

struct Probe {
    last: Rc<RefCell<Last>>,
    takt: Takt,
    beginn: u64,
    neu: bool,
    ver: u32,
    anzeige: u64,
    uhr: (f64, f64),
    text: String,
}

/// the results of one way, from its pictures and the refreshes' clock
fn auswerten(name: &str, b: &[Aufnahme], periode: f64, moment: f64) -> String {
    if b.len() < 60 || periode <= 0.0 {
        return format!("  takt {name}: nur {} Bilder\n", b.len());
    }
    let b = &b[20..];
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
    let mitte = |f: &dyn Fn(&Aufnahme) -> f64| {
        let mut x: Vec<f64> = b.iter().map(f).collect();
        x.sort_by(|a, b| a.total_cmp(b));
        x[x.len() / 2] / 1000.0
    };
    format!("  takt {name}: {} Bilder, {:.1} je Sekunde, Anzeige {:.2} Hz; die Schritte der Bewegung {:.2} ms daneben (größter {:.1}); {n} Bilder gesehen bei {wechsel} Wechseln, {doppelt} ohne neues; CPU {:.2} ms, GPU {:.2} ms\n",
                 b.len(), (b.len() - 1) as f64 * 1e6 / (b[b.len() - 1].begonnen - b[0].begonnen), 1e6 / periode, physics::math::sqrt(quadrat / f64::from(n.max(1))), groesster,
            mitte(&|a| a.ab - a.begonnen), mitte(&|a| a.gpu))
}

impl App for Probe {
    fn frame(&mut self, ui: &mut Ui) {
        let now = plat::time_us();
        if self.beginn == 0 {
            self.beginn = now;
        }
        let neu = now >= self.beginn + DAUER_US;
        for (cpu, gpu) in self.last.borrow_mut().sammeln() {
            self.takt.gebraucht(cpu, gpu);
        }
        if now >= self.anzeige {
            self.anzeige = now + 500_000;
            self.uhr = display();
            self.takt.anzeige(self.uhr.0, self.uhr.1);
        }
        if neu != self.neu {
            self.neu = neu;
            self.schreiben("vorher");
            plat::precise_wait(true);
        }
        let zeigt = if self.neu { self.takt.faellig(now) } else { Some(now) };
        if let Some(t) = zeigt {
            self.ver = self.ver.wrapping_add(1);
            self.last.borrow_mut().jetzt = Aufnahme { zeigt: t as f64, begonnen: now as f64, ..Aufnahme::default() };
        }
        let (w, h) = (ui.fb().w, ui.fb().h);
        ui.next_rect_px(0, 0, w, h);
        ui.canvas_label("Takt");
        let _ = ui.gpu_view(ID, &self.last, self.ver);
        ui.timer(TIMER_FRAME, if self.neu { self.takt.warten(now) } else { 1 });
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        match id {
            UIC_TIMER if arg == TIMER_FRAME => ui.invalidate(),
            UIC_EXIT => self.schreiben("jetzt"),
            _ => return false,
        }
        true
    }
}

impl Probe {
    /// the pictures so far as the results of one way; the next way begins with none
    fn schreiben(&mut self, name: &str) {
        let b = core::mem::take(&mut self.last.borrow_mut().fertig);
        self.text.push_str(&auswerten(name, &b, self.uhr.0, self.uhr.1));
        if name == "jetzt" {
            out(&self.text);
            // (the suite shows no output of a test that passes)
            plat::write_file("build/game2_takt.txt", self.text.as_bytes());
        }
    }
}

pub fn run() -> i32 {
    let p = Probe { last: Rc::default(), takt: Takt::default(), beginn: 0, neu: false, ver: 0, anzeige: 0, uhr: (0.0, 0.0), text: String::new() };
    const DESC: AppDesc = AppDesc { title: "Takt", flags: AF_RESIZABLE | AF_GPU_3D | AF_DARK, w: 800, h: 450, min_w: 320, min_h: 200, ..AppDesc::NONE };
    ui::launch(&DESC, p, &style::STYLE)
}
