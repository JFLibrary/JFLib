// klang -- (wave 5) the town's sound: what happens in the game (its events, the sounds that happen once: Spiel::laute), what
// sounds as long as it is there (Spiel::dauerlaute) and the place itself (the market, the church, the birds), all of it
// computed, no recordings
//
//   synth.rs     the sounds that happen once (steps, the door, bells, birds, ..): computed at the start
//   quellen.rs   the sources that last (motors, the tram, hooves, water, a crowd, clocks): computed while they sound
//   misch.rs     the mixing desk: voices with a pitch of their own, gains that glide, a reverb, the buses, the ceiling
//   karte.rs     the ground under the feet and the places that sound, from the plan
//   regie.rs     who decides what is heard, from the game's frame to the desk's Post
//   dateien.rs   `game2 --klang DIR`: every sound and six scenes as WAV files, for the user's ears
//   Klang        the window's side: bild(..) once a frame with what the ticks since the last frame brought
//
// The device.  Computing the sounds (0.3 s) and opening the device (tens of milliseconds) happen on a thread of the task
// pool, begun with the window's first frame; no frame waits for either.  The device's thread asks the desk for its samples
// (plat::audio's Stream::open_fill) and takes the game's Post from a mailbox on the way; the game puts one there each frame
// and never waits (a Post nobody fetched is replaced, sounds that waited half a second are dropped: nothing sounds late).
// Without a device the thread tries again after 5 s, then 10, .. 60; the frames notice nothing.
//
// stumm: nothing is computed, started or opened (every script's run, every test, offscreen pictures, --stumm).  In the pause
// and while another window has the focus the world fades out within an eighth of a second and stands still.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::View;
use game2_core::geraete::Klangart;
use game2_core::spiel::{Ereignis, Modus, Spiel};
use game2_core::umfeld::{Dauerlaut, Laut};
use physics::Vec3;
use plat::audio::{AudioError, Config, Stream};
use rt::sync::SpinLock;

pub mod dateien;
pub mod karte;
pub mod misch;
pub mod quellen;
pub mod regie;
pub mod synth;

use karte::Karte;
use misch::{Post, Pult, Stand};
pub use regie::Lautstaerken;
use quellen::Art;
use regie::{Hoerbild, Regie, Wagenklang};
use synth::{Bank, RATE};

/// what the ticks since the last frame brought
#[derive(Clone, Debug, Default)]
pub struct Gehoert {
    pub ereignisse: Vec<Ereignis>,
    pub laute: Vec<Laut>,
}

impl Gehoert {
    /// after a tick
    pub fn nimm(&mut self, s: &Spiel) {
        self.ereignisse.extend_from_slice(&s.ereignisse);
        self.laute.extend_from_slice(&s.laute);
    }
}

/// what a frame of the window gives beside the game
#[derive(Clone, Copy, Debug)]
pub struct Rahmen {
    /// the game runs and its window has the focus
    pub laeuft: bool,
    pub abend: bool,
    pub ohr: View,
    /// the figure's gait as the picture shows it: the phase, the speed it plays at
    pub gang: (f64, f64),
}

/// where the game leaves its Post for the device's thread
#[derive(Default)]
struct Kasten {
    post: Post,
    /// frames since somebody fetched it
    alt: u32,
}

/// frames a Post may wait before its sounds are too late (half a second)
const ZU_SPAET: u32 = 30;

type Strom = Arc<SpinLock<Option<Stream>>>;

/// what fills the device's buffers
pub type Fuellung = Box<dyn FnMut(&mut [f32]) -> bool + Send>;

/// how the device is opened (the tests give one that has none: no test ever opens a device)
pub type Oeffner = fn(Fuellung) -> Result<Stream, AudioError>;

fn lautsprecher(f: Fuellung) -> Result<Stream, AudioError> {
    Stream::open_fill(&Config { rate: RATE, channels: 2, latency_ms: 60, name: "" }, f)
}

pub struct Klang {
    pub stumm: bool,
    pub vol: Lautstaerken,
    regie: Option<Regie>,
    post: Post,
    dauer: Vec<Dauerlaut>,
    kasten: Arc<SpinLock<Kasten>>,
    bank: Arc<SpinLock<Option<Arc<Bank>>>>,
    strom: Strom,
    oeffnen: Oeffner,
    /// the tries so far (the tests)
    pub versuche: u32,
    /// the thread that computes and opens; the pause before the next try after a refusal (s)
    arbeit: Option<plat::task::Blocking<()>>,
    warten: f64,
    pause: f64,
    hat_bank: bool,
    /// the message shown last (its end): another one is heard
    meldung: u64,
    /// the game heard last: its ticks run on (a new one begins anew)
    takt: u64,
}

impl Klang {
    pub fn neu(stumm: bool) -> Klang {
        Klang::mit(stumm, lautsprecher)
    }

    pub fn mit(stumm: bool, oeffnen: Oeffner) -> Klang {
        Klang {
            stumm,
            oeffnen,
            versuche: 0,
            vol: Lautstaerken::default(),
            regie: None,
            post: Post::default(),
            dauer: Vec::new(),
            kasten: Arc::new(SpinLock::new(Kasten::default())),
            bank: Arc::new(SpinLock::new(None)),
            strom: Arc::new(SpinLock::new(None)),
            arbeit: None,
            warten: 0.0,
            pause: 5.0,
            hat_bank: false,
            meldung: 0,
            takt: 0,
        }
    }

    /// the thread that computes the sounds (once) and opens the device: begun, looked after, begun again after a refusal
    fn geraet(&mut self, dt: f64) {
        if !self.hat_bank {
            if let Some(b) = self.bank.try_lock().and_then(|b| b.clone()) {
                if let Some(r) = self.regie.as_mut() {
                    r.bank(b);
                }
                self.hat_bank = true;
            }
        }
        if let Some(a) = self.arbeit.as_ref() {
            if !a.is_done() {
                return;
            }
            let da = self.strom.lock().is_some();
            self.arbeit = None;
            if da {
                self.pause = 5.0;
                self.warten = f64::INFINITY;
            } else {
                self.warten = self.pause;
                self.pause = (self.pause * 2.0).min(60.0);
            }
            return;
        }
        self.warten -= dt;
        if self.warten > 0.0 {
            return;
        }
        self.versuche += 1;
        let (kasten, bank, strom, oeffnen) = (self.kasten.clone(), self.bank.clone(), self.strom.clone(), self.oeffnen);
        self.arbeit = Some(plat::task::spawn_blocking(move || {
            let alt = bank.lock().clone();
            let b = match alt {
                Some(b) => b,
                None => {
                    let b = Arc::new(Bank::rechnen());
                    *bank.lock() = Some(b.clone());
                    b
                }
            };
            let mut pult = Pult::neu(b);
            let mut post = Post::default();
            let s = oeffnen(Box::new(move |buf| {
                // (the game holds it for a moment only; if it does just now, the next buffer fetches it)
                if let Some(mut k) = kasten.try_lock() {
                    core::mem::swap(&mut k.post, &mut post);
                    k.alt = 0;
                }
                pult.post(&mut post);
                pult.mischen(buf);
                true
            }));
            if let Ok(s) = s {
                *strom.lock() = Some(s);
            }
        }));
    }

    /// the thread computes or opens now (the tests)
    pub fn arbeitet(&self) -> bool {
        self.arbeit.as_ref().is_some_and(|a| !a.is_done())
    }

    /// a click of the menu
    pub fn klick(&mut self) {
        if self.stumm {
            return;
        }
        if let Some(r) = self.regie.as_mut() {
            r.klick(&mut self.post);
        }
    }

    /// a frame: `spiel` None in the start menu
    pub fn bild(&mut self, spiel: Option<&Spiel>, r: &Rahmen, dt: f64, neu: &mut Gehoert) {
        if self.stumm {
            neu.ereignisse.clear();
            neu.laute.clear();
            return;
        }
        if self.regie.is_none() {
            self.regie = Karte::eingebaut().map(|k| Regie::neu(k, plat::task::now_us()));
        }
        self.geraet(dt);
        let Some(regie) = self.regie.as_mut() else { return };
        match spiel {
            Some(s) => {
                if s.takt < self.takt {
                    // (another game: what still sounds is of the one before)
                    regie.leeren();
                }
                self.takt = s.takt;
                self.dauer.clear();
                s.dauerlaute(&mut self.dauer);
                let bis = s.meldung.as_ref().map_or(0, |m| m.bis);
                let gemeldet = bis > self.meldung;
                self.meldung = bis;
                let h = hoerbild(s, r, &self.dauer, neu, gemeldet);
                regie.bild(&h, &self.vol, dt, &mut self.post);
            }
            None => {
                // (the start menu: silent but for its clicks)
                if self.takt > 0 {
                    regie.leeren();
                    self.takt = 0;
                }
                let mut st = self.post.stand.take().or_else(|| self.post.leer.take()).unwrap_or_default();
                st.leeren();
                st.gesamt = Lautstaerken::gain(self.vol.gesamt);
                st.geraeusche = Lautstaerken::gain(self.vol.geraeusche);
                self.post.stand = Some(st);
            }
        }
        neu.ereignisse.clear();
        neu.laute.clear();
        // into the mailbox
        let mut k = self.kasten.lock();
        k.alt += 1;
        if k.alt > ZU_SPAET {
            k.post.starts.clear();
            self.post.starts.clear();
        }
        k.post.starts.append(&mut self.post.starts);
        core::mem::swap(&mut k.post.stand, &mut self.post.stand);
        if let Some(l) = k.post.leer.take() {
            self.post.leer = Some(l);
        }
    }

    /// the volumes as the settings' file keeps them
    pub fn einstellungen(&self) -> String {
        format!("gesamt={}\numgebung={}\ngeraeusche={}\n", self.vol.gesamt, self.vol.umgebung, self.vol.geraeusche)
    }

    /// read from it (lines it does not know are left out, numbers out of range clamped)
    pub fn einstellen(&mut self, text: &str) {
        for z in text.lines() {
            let Some((name, wert)) = z.split_once('=') else { continue };
            let Ok(w) = wert.trim().parse::<i32>() else { continue };
            let w = w.clamp(0, 100);
            match name.trim() {
                "gesamt" => self.vol.gesamt = w,
                "umgebung" => self.vol.umgebung = w,
                "geraeusche" => self.vol.geraeusche = w,
                _ => {}
            }
        }
    }
}

impl Stand {
    /// nothing named any more (its lists keep their memory)
    pub fn leeren(&mut self) {
        self.ziele.clear();
        self.quellen.clear();
        self.welt = false;
    }
}

/// what a game gives to hear in this frame
pub fn hoerbild<'a>(s: &'a Spiel, r: &Rahmen, dauer: &'a [Dauerlaut], neu: &'a Gehoert, gemeldet: bool) -> Hoerbild<'a> {
    let faehrt = s.modus == Modus::ImAuto;
    let wagen = faehrt.then(|| {
        let l = s.auto_lage();
        let v = s.sim.vehicle(s.wagen.fahrzeug);
        Wagenklang {
            ort: l.pos,
            tempo: s.auto_tempo(),
            drehzahl: v.map_or(0.0, |v| v.rpm()),
            gas: v.map_or(0.0, |v| v.input().throttle),
            bremse: v.map_or(0.0, |v| v.input().brake),
            gang: s.wagen.gang,
        }
    });
    let bank = game2_core::reparatur::ort_der_werkbank(&s.orte);
    Hoerbild {
        ohr: r.ohr,
        abend: r.abend,
        laeuft: r.laeuft,
        figur: (!faehrt && !s.am_werk()).then_some((s.figur.position, r.gang.0, r.gang.1)),
        luft: (!s.figur.grounded).then_some(s.figur.velocity.y),
        wagen,
        werkstatt: &s.orte.werkstatt,
        tuer: s.tuer.auf,
        ereignisse: &neu.ereignisse,
        laute: &neu.laute,
        dauer,
        meldung: gemeldet,
        bank: s.werkbank.as_ref().and_then(|b| b.klang()).map(|(k, takt, tempo)| match k {
            Klangart::Uhr(groesse) => Art::Uhr { groesse, periode: takt },
            Klangart::Spieluhr => Art::Spieluhr { tempo },
            Klangart::Spielwerk => Art::Spielwerk { tempo },
        }),
        bankort: bank + Vec3::new(0.0, 0.05, 0.0),
            heide: s.karte.is_some(),
    }
}
