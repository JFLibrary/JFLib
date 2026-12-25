// mitschnitt -- (2026-12-23, the user: whatever moves is smeared and flickers) game2 --mitschnitt DIR: the game in its real window, driven by
// itself, its pictures kept as the window's swapchain gets them.
//
// The offscreen checks (ruhe*.rs, bewegung.rs) wait for every picture before they draw the next, with one clock and one size.  The window has
// two pictures on their way at once, its own clock (takt.rs), other work of the UI's device between them, pictures that are held back.  This
// runs all of that: the app begins a game on the training area (--stadt: in the town, where the story begins), puts the player on the heath, walks, turns and shoots as
// the phases say (PHASEN; no real input is taken or made, the pointer is never caught, no sound: it needs --stumm), and of each phase keeps so many pictures
// in a row (the scene draws into textures of ours then; the window shows nothing of them) with the moments they show, where the camera was
// and what they cost.  Written as DIR/PHASE_NN.png and DIR/zeiten.txt when all phases are through; then the app ends.
//
// Of all pictures of the phases it says how many there were a second and what they cost (--bilder-je 0: only that, nothing is kept and nothing slows it).
//
//   jfgui_TEST_MONITOR=3 jfgui_TEST_NOACTIVATE=1 game2 --mitschnitt DIR --stumm [--size 1280x720] [--bilder-je 12]
//   --landstrich [SEED] --ort feld|dorf|strasse|strom   out there in the region (bewegung.rs, ort)
//   and with it what the CPU's part of a picture is made of (stoppuhr.rs): DIR/teile.txt
//   (from a folder with game2-munster and game2-stadt beside the program, as the player's)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use gpu::{Access, Buffer, BufferDesc, BufferUsage, ColorAttachment, CommandEncoder, DataLayout, Device, Layout, Load, MemoryKind, Texture, TextureDesc, TextureRegion, TextureUsage};
use physics::Vec3;

/// what the player does for a while (s), from when on its pictures are kept
#[derive(Clone, Copy)]
pub(crate) struct Phase {
    pub name: &'static str,
    pub dauer: f64,
    pub ab: f64,
    /// ahead, aside, at a run; the view turns (degrees a second); a weapon in the hands (0 none), fires
    pub vor: f64,
    pub seite: f64,
    pub laufen: bool,
    pub grad: f64,
    pub waffe: bool,
    pub feuer: bool,
}

const RUHE: Phase = Phase { name: "steht", dauer: 3.0, ab: 2.0, vor: 0.0, seite: 0.0, laufen: false, grad: 0.0, waffe: false, feuer: false };
pub(crate) const PHASEN: [Phase; 7] = [
    RUHE,
    Phase { name: "schwenk", grad: 60.0, ..RUHE },
    Phase { name: "geht", vor: 1.0, ..RUHE },
    Phase { name: "rennt", vor: 1.0, laufen: true, grad: 20.0, ..RUHE },
    Phase { name: "seitwaerts", seite: 1.0, laufen: true, ..RUHE },
    Phase { name: "gewehr", waffe: true, vor: 1.0, grad: 30.0, ..RUHE },
    Phase { name: "feuer", waffe: true, feuer: true, ..RUHE },
];
/// where the player stands at first and what he looks at
pub(crate) const HEIDE: [f64; 2] = [-150.0, 430.0];
pub(crate) const WALD: [f64; 3] = [-400.0, 25.0, 100.0];

/// a kept picture
struct Bild {
    phase: usize,
    rb: Buffer,
    zeile: String,
}

/// the scene's part: textures of its own and what was read back
pub(crate) struct Kamera {
    dir: String,
    je: usize,
    /// the phase whose pictures are kept now, how many of them there are
    pub phase: Option<usize>,
    ziele: Vec<(Texture, core::cell::Cell<bool>)>,
    bilder: Vec<Bild>,
    groesse: (u32, u32),
    pub dev: Option<Device>,
    letzte: u64,
    /// what every picture of a phase cost, kept or not, and where the last one's clock stands
    kosten: Vec<Kosten>,
    zuletzt: u64,
    /// what the pace knew and did, a line a picture (takt.txt)
    takte: String,
    /// (stoppuhr.rs) the parts of every picture of a phase
    teile: Vec<(usize, Vec<(&'static str, u32)>)>,
}

/// a picture of the window (us): since the one before, the game's ticks, the app's part besides before it is drawn, the scene's
/// preparing, the recording, all of the CPU until it is handed over; the GPU's time of one some pictures before
#[derive(Clone, Copy, Default)]
struct Kosten {
    phase: usize,
    seit: f32,
    spiel: f32,
    app: f32,
    szene: f32,
    zeichnen: f32,
    cpu: f32,
    gpu: f32,
}

impl Kamera {
    pub fn neu() -> Option<Kamera> {
        let dir = crate::arg("--mitschnitt")?;
        crate::stoppuhr::anstellen();
        let je = crate::arg("--bilder-je").and_then(|v| v.parse().ok()).unwrap_or(12);
        Some(Kamera { dir, je, phase: None, ziele: Vec::new(), bilder: Vec::new(), groesse: (0, 0), dev: None, letzte: 0, kosten: Vec::new(), zuletzt: 0, takte: String::new(), teile: Vec::new() })
    }

    pub fn fertig(&self, phase: usize) -> bool {
        self.bilder.iter().filter(|b| b.phase == phase).count() >= self.je
    }

    /// (Szene::submitted) a picture is handed over: when it was begun, its drawing, its preparing done, its recording done (us), the GPU's last time
    pub fn kosten(&mut self, [a, b, c, d]: [u64; 4], (spiel, _): (f64, u32), gpu: f64) {
        let (e, us) = (plat::time_us(), |x: u64, y: u64| y.saturating_sub(x) as f32);
        let seit = us(core::mem::replace(&mut self.zuletzt, a), a);
        // (a phase's first picture comes after a pause of its own)
        if let Some(phase) = self.phase.filter(|_| a != 0) {
            self.teile.push((phase, crate::stoppuhr::nimm()));
            self.kosten.push(Kosten { phase, seit, spiel: spiel as f32, app: us(a, b) - spiel as f32, szene: us(b, c), zeichnen: us(c, d), cpu: us(a, e), gpu: gpu as f32 });
        }
    }

    /// (App2::takten) what a picture cost, what the pace makes of it
    pub fn takt(&mut self, jetzt: u64, k: &crate::szene::Bildkosten, uhr: &crate::takt::Takt) {
        let name = self.phase.map_or("", |p| PHASEN[p].name);
        self.takte.push_str(&format!("{:10} {name:10} CPU {:6.0} GPU {:6.0} Spiel {:6.0} in {}  |  {}\n", jetzt / 1000, k.cpu, k.gpu, k.spiel, k.takte, uhr.stand()));
    }

    /// the phases' pictures a second and costs, a line each: median and 95th percentile
    fn kosten_text(&self) -> String {
        let mut text = String::new();
        for (n, p) in PHASEN.iter().enumerate() {
            let k: Vec<Kosten> = self.kosten.iter().filter(|k| k.phase == n).skip(1).copied().collect();
            if k.is_empty() {
                continue;
            }
            let q = |f: fn(&Kosten) -> f32| {
                let mut v: Vec<f32> = k.iter().map(f).collect();
                v.sort_unstable_by(f32::total_cmp);
                format!("{:5.1} /{:5.1}", v[v.len() / 2] * 1e-3, v[(v.len() - 1) * 95 / 100] * 1e-3)
            };
            let ganz: f32 = k.iter().map(|k| k.seit).sum();
            text.push_str(&format!("{:<11}{:5.1} Bilder/s in {:3}  ms (Median / 95 %): Abstand {}  Spiel {}  App {}  Szene {}  Zeichnen {}  CPU {}  GPU {}\n", p.name, k.len() as f32 * 1e6 / ganz.max(1.0), k.len(),
                                  q(|k| k.seit), q(|k| k.spiel), q(|k| k.app), q(|k| k.szene), q(|k| k.zeichnen), q(|k| k.cpu), q(|k| k.gpu)));
        }
        text
    }

    /// the CPU's parts of the phases' pictures (ms): the mean, the median, the 95th percentile; the largest first
    fn teile_text(&self) -> String {
        let mut text = String::new();
        for (n, p) in PHASEN.iter().enumerate() {
            let b: Vec<&Vec<(&'static str, u32)>> = self.teile.iter().filter(|t| t.0 == n).skip(1).map(|t| &t.1).collect();
            if b.is_empty() {
                continue;
            }
            let mut namen: Vec<&'static str> = Vec::new();
            for t in b.iter().flat_map(|t| t.iter()) {
                if !namen.contains(&t.0) {
                    namen.push(t.0);
                }
            }
            let mut zeilen: Vec<(f32, String)> = Vec::new();
            for name in namen {
                let mut v: Vec<u32> = b.iter().map(|t| t.iter().find(|x| x.0 == name).map_or(0, |x| x.1)).collect();
                v.sort_unstable();
                let mittel = v.iter().map(|x| *x as f32).sum::<f32>() / v.len() as f32 * 1e-3;
                zeilen.push((mittel, format!("  {name:<20}{mittel:7.2} {:7.2} {:7.2}\n", v[v.len() / 2] as f32 * 1e-3, v[(v.len() - 1) * 95 / 100] as f32 * 1e-3)));
            }
            zeilen.sort_by(|a, b| b.0.total_cmp(&a.0));
            text.push_str(&format!("{} ({} Bilder): Mittel, Median, 95 % in ms\n", p.name, b.len()));
            for z in zeilen.iter().filter(|z| z.0 >= 0.01) {
                text.push_str(&z.1);
            }
        }
        text
    }

    /// (Szene::draw, before it records) a picture of ours is due -> its number
    pub fn nimm(&mut self, (w, h): (u32, u32), zeile: String) -> gpu::Result<Option<usize>> {
        let Some(phase) = self.phase else { return Ok(None) };
        if self.je == 0 || self.fertig(phase) {
            return Ok(None);
        }
        let Some(dev) = self.dev.clone() else { return Ok(None) };
        if self.groesse != (w, h) {
            self.groesse = (w, h);
            self.ziele.clear();
            for _ in 0..3 {
                self.ziele.push((dev.create_texture(&TextureDesc::d2(w, h, ui::GPU_VIEW_FORMAT, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC))?, core::cell::Cell::new(false)));
            }
        }
        let jetzt = plat::time_us();
        let seit = jetzt.saturating_sub(core::mem::replace(&mut self.letzte, jetzt));
        let rb = dev.create_buffer(&BufferDesc { size: stride(w) as u64 * h as u64, usage: BufferUsage::NONE, memory: MemoryKind::Readback })?;
        self.bilder.push(Bild { phase, rb, zeile: format!("{} seit {:6} us  {zeile}", PHASEN[phase].name, seit) });
        Ok(Some(self.bilder.len() - 1))
    }

    /// the picture's own target instead of the window's
    pub fn ziel<'a>(&'a self, n: usize) -> ColorAttachment<'a> {
        let (t, used) = &self.ziele[n % 3];
        ColorAttachment { view: t.view(), load: Load::Clear, clear: [0.0; 4], store: true, before: if used.replace(true) { Layout::CopySrc } else { Layout::Undefined }, after: Layout::CopySrc }
    }

    pub fn kopie<'a>(&'a self, e: &mut CommandEncoder<'a>, n: usize) {
        let (w, h) = self.groesse;
        e.copy_texture_to_buffer(TextureRegion::mip(&self.ziele[n % 3].0, 0), &self.bilder[n].rb, DataLayout { offset: 0, bytes_per_row: stride(w), rows_per_image: h });
        e.barrier(Access::COPY_WRITE, Access::HOST_READ);
    }

    /// all of it into files
    pub fn schreiben(&mut self) {
        let Some(dev) = self.dev.take() else { return };
        let _ = dev.wait_idle();
        let (w, h) = self.groesse;
        let mut text = String::new();
        let mut roh = alloc::vec![0u8; stride(w) as usize * h as usize];
        let mut je = [0usize; PHASEN.len()];
        for b in self.bilder.drain(..) {
            if b.rb.read(0, &mut roh[..]).is_err() {
                continue;
            }
            let n = je[b.phase];
            je[b.phase] += 1;
            let px: Vec<u8> = (0..h as usize).flat_map(|y| roh[y * stride(w) as usize..][..w as usize * 4].iter().copied()).collect();
            let datei = format!("{}/{}_{n:02}.png", self.dir, PHASEN[b.phase].name);
            plat::write_file(&datei, &img_png::encode(&px, w as usize, h as usize, w as usize * 4, false));
            text.push_str(&format!("{n:02} {}\n", b.zeile));
        }
        let kosten = self.kosten_text();
        crate::out(&kosten);
        plat::write_file(&format!("{}/takt.txt", self.dir), self.takte.as_bytes());
        plat::write_file(&format!("{}/teile.txt", self.dir), self.teile_text().as_bytes());
        plat::write_file(&format!("{}/zeiten.txt", self.dir), format!("{kosten}\n{text}").as_bytes());
        crate::out(&format!("game2: der Mitschnitt liegt in {}\n", self.dir));
    }
}

fn stride(w: u32) -> u32 {
    (w * 4).div_ceil(256) * 256
}

/// the app's part: which phase it is in
pub(crate) struct Regie {
    pub phase: usize,
    pub uhr: f64,
    pub begonnen: bool,
}

impl Regie {
    pub fn neu() -> Option<Regie> {
        crate::arg("--mitschnitt")?;
        Some(Regie { phase: 0, uhr: -4.0, begonnen: false })
    }

    pub fn jetzt(&self) -> Option<&'static Phase> {
        PHASEN.get(self.phase).filter(|_| self.uhr >= 0.0)
    }
}

/// the player on the heath
pub(crate) fn hinstellen(s: &mut game2_core::spiel::Spiel) {
    let Some(gel) = s.karte.as_ref().map(|k| k.gelaende.clone()) else { return };
    let (ort, ziel) = match crate::bewegung::ort(&gel) {
        Ok(o) => o.unwrap_or((HEIDE, Vec3::new(WALD[0], WALD[1], WALD[2]))),
        Err(e) => {
            crate::out(&format!("game2 --mitschnitt: {e}\n"));
            return;
        }
    };
    s.figur = physics::CharacterState::new(gel.ort(ort[0], ort[1]) + Vec3::new(0.0, 0.05, 0.0));
    s.kamera_setzen();
    let (gier, nick) = s.blick_auf(ziel);
    (s.kamera.yaw, s.kamera.pitch, s.gier) = (gier, nick, gier);
    s.kamera_setzen();
}
