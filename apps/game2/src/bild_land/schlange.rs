// bild_land/schlange -- one queue for everything of the land that is still to be made: whoever is free takes what one would miss most
//
// Each kind of thing (Art) says in every picture anew what it lacks and how much that matters (`wollen`): so many pixels wide is what is missing there
// (Blick::fehlt), now or where one will be in a moment.  Workers (threads of their own) take the most pressing one of all kinds, one after the other;
// nothing waits for a batch.  What is no longer wanted is never begun.  What is made waits until its owner fetches it (`fertig`).
//
//   Blick     where the eye is, looks, flies
//   Schlange  the queue
//   Strom     a kind's end of it: its things, by number
//   Zeitmass  how long putting things into the scene may take in this picture

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::any::Any;
use core::marker::PhantomData;
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use physics::math::sqrt;
use physics::Vec3;
use rt::sync::SpinLock;

/// a square's place, in its kind's own squares
pub type Nr = (i32, i32);

/// the kinds of things that are made
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Art {
    /// tiles of the land's map: a level each (../karte), its number plus this
    Karte = 0,
    Quadrat = 12,
    Wege,
    Ort,
    OrtNah,
    Feines,
    Baeume,
    Dach,
    Kleines,
    Wasser,
    WasserBlatt,
    /// blocks of woods and single trees far away
    Horste,
    /// what stands on fields and at the woods' edges (wald/kleines.rs)
    Hohes,
    /// a building that was hit, near by; a square of a place in the middle stage with such ones (haeuser/kaputt.rs)
    Truemmer,
    OrtZelle,
    /// rubble and craters: tiles of it (erde.rs), its meshes (schuttnetz.rs), the holes in a kilometre's streets (krater_land.rs)
    Erde,
    Schutt,
    Loecher,
}
const ARTEN: usize = 30;

impl Art {
    /// a level of the map
    pub fn nr(self, stufe: u32) -> usize {
        self as usize + if self == Art::Karte { stufe as usize } else { 0 }
    }
}

type Ware = Box<dyn Any + Send>;
type Macher = Arc<dyn Fn(Nr) -> Ware + Send + Sync>;

#[derive(Default)]
struct Fach {
    /// what is wanted, the most pressing last
    offen: Vec<(f32, Nr)>,
    macher: Option<Macher>,
    im_bau: BTreeSet<Nr>,
    fertig: Vec<(Nr, Ware)>,
}

#[derive(Default)]
struct Innen {
    faecher: Vec<Fach>,
    /// what nobody needs any longer (Schlange::frei)
    alt: Vec<Ware>,
    /// (for the measurements) things made, how long that took together (µs)
    zahl: [u32; ARTEN],
    dauer: [u64; ARTEN],
}

impl Innen {
    /// the most pressing thing of all
    fn nimm(&mut self) -> Option<(usize, Nr, Macher)> {
        let n = (0..self.faecher.len()).filter_map(|n| self.faecher[n].offen.last().map(|o| (n, o.0))).max_by(|a, b| a.1.total_cmp(&b.1))?.0;
        let f = &mut self.faecher[n];
        let (_, nr) = f.offen.pop()?;
        f.im_bau.insert(nr);
        Some((n, nr, f.macher.clone()?))
    }
}

pub struct Schlange {
    innen: Arc<SpinLock<Innen>>,
    /// set: the workers end
    ende: Arc<AtomicBool>,
    arbeiter: Vec<plat::Thread>,
}

/// makes the most pressing thing; false: there is none
fn eins(i: &SpinLock<Innen>) -> bool {
    // (freed outside of the lock)
    let alt = i.lock().alt.pop();
    if alt.is_some() {
        return true;
    }
    let a = i.lock().nimm();
    let Some((n, nr, f)) = a else { return false };
    let t = plat::time_us();
    let w = f(nr);
    // (the last one who has it frees what it was made with: not while the lock is held)
    drop(f);
    let mut i = i.lock();
    i.zahl[n] += 1;
    i.dauer[n] += plat::time_us() - t;
    i.faecher[n].im_bau.remove(&nr);
    i.faecher[n].fertig.push((nr, w));
    true
}

impl Schlange {
    pub fn neu() -> Schlange {
        let innen = Arc::new(SpinLock::new(Innen { faecher: (0..ARTEN).map(|_| Fach::default()).collect(), ..Innen::default() }));
        let ende = Arc::new(AtomicBool::new(false));
        // threads of their own.  They look by themselves whether there is something to do: to wake a thread costs the one who does it his own turn when all
        // cores are taken.  Not below the picture's priority: one that starves while it holds a lock (the allocator's, say) would hold the picture up
        // until the system takes pity on it, for two and a half seconds on a machine that has other work
        let n = (plat::cpu_count() as usize * 3 / 4).max(1);
        let arbeiter = (0..n).filter_map(|_| {
            let (i, e) = (innen.clone(), ende.clone());
            plat::thread_spawn(0x20_0000, Box::new(move || {
                let mut leer = 0u32;
                while !e.load(Relaxed) {
                    if eins(&i) {
                        leer = 0;
                    } else {
                        leer += 1;
                        plat::sleep_ms(if leer < 400 { 2 } else { 10 });
                    }
                }
            }))
        }).collect();
        Schlange { innen, ende, arbeiter }
    }

    /// (after all have said what they want)
    pub fn los(&self) {
        // (where there are no threads: one thing a picture)
        if self.arbeiter.is_empty() {
            eins(&self.innen);
        }
    }

    /// the lock for the picture's own thread.  It never waits long: who holds it may have been put aside by the system for a fiftieth of a second (more
    /// programs than cores).  None: then everything stays as it was, and the next picture asks again
    fn kurz(&self) -> Option<rt::sync::Guard<'_, Innen>> {
        for _ in 0..400 {
            if let Some(g) = self.innen.try_lock() {
                return Some(g);
            }
            core::hint::spin_loop();
        }
        None
    }

    /// a worker frees that: to give a kilometre's meshes back to the system takes longer than a picture has
    pub fn frei(&self, w: impl Send + 'static) {
        let w: Ware = Box::new(w);
        if let Some(mut i) = self.kurz() {
            i.alt.push(w);
        }
    }

    /// (for the measurements) things of all kinds that wait or are being made
    pub fn wartet(&self) -> usize {
        self.innen.lock().faecher.iter().map(|f| f.offen.len() + f.im_bau.len() + f.fertig.len()).sum()
    }

    /// (for the measurements) for each kind how many were made, how long one took (ms)
    pub fn stand(&self) -> alloc::string::String {
        let i = self.innen.lock();
        let name = |n: usize| match n { n if n < Art::Quadrat as usize => alloc::format!("Karte {n}"), n => alloc::string::String::from(["Quadrat", "Wege", "Ort", "Ort nah", "Feines", "Bäume", "Dach", "Kleines", "Wasser", "Wasserblatt", "Waldstücke", "Hohes", "Trümmer", "Ortszelle", "Erde", "Schutt", "Löcher"][n - Art::Quadrat as usize]) };
        (0..ARTEN).filter(|n| i.zahl[*n] > 0).map(|n| alloc::format!("{} {} zu {:.1} ms", name(n), i.zahl[n], i.dauer[n] as f64 / 1000.0 / i.zahl[n] as f64)).collect::<Vec<_>>().join(", ")
    }
}

impl Drop for Schlange {
    fn drop(&mut self) {
        // (whoever is at something finishes it)
        self.ende.store(true, Relaxed);
        for t in self.arbeiter.drain(..) {
            t.join();
        }
    }
}

/// a kind's end of the queue
pub struct Strom<T: Send + 'static> {
    fach: usize,
    /// made, not yet put into the scene
    pub warten: Vec<(Nr, T)>,
    t: PhantomData<T>,
}

impl<T: Send + 'static> Strom<T> {
    pub fn neu(a: Art, stufe: u32) -> Strom<T> {
        Strom { fach: a.nr(stufe), warten: Vec::new(), t: PhantomData }
    }

    /// what is wanted now, with how much each matters (Blick::fehlt); what is on its way may be among it.  `sofort`: all of it at once
    pub fn weiter(&mut self, sch: &Schlange, mut soll: Vec<(Nr, f32)>, sofort: bool, f: impl Fn(Nr) -> T + Send + Sync + 'static) {
        let hat = |warten: &Vec<(Nr, T)>, n: Nr| warten.iter().any(|w| w.0 == n);
        if sofort {
            // (what somebody is at just now comes first)
            loop {
                let mut i = sch.innen.lock();
                i.faecher[self.fach].offen.clear();
                if i.faecher[self.fach].im_bau.is_empty() {
                    break;
                }
                drop(i);
                plat::sleep_ms(1);
            }
            let neu = core::mem::take(&mut sch.innen.lock().faecher[self.fach].fertig);
            self.nehmen(neu);
            soll.retain(|s| !hat(&self.warten, s.0));
            let fertig = SpinLock::new(Vec::new());
            let _ = plat::parallel_for(soll.len(), &|n, _| {
                let t = f(soll[n].0);
                fertig.lock().push((soll[n].0, t));
            });
            self.warten.append(&mut fertig.lock());
            return;
        }
        self.holen(sch);
        soll.retain(|s| s.1 > 0.0 && !hat(&self.warten, s.0));
        soll.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        let mut neu: Vec<(f32, Nr)> = soll.into_iter().map(|s| (s.1, s.0)).collect();
        let macher: Macher = Arc::new(move |n| Box::new(f(n)) as Ware);
        // (made and freed outside of the lock: nobody waits for that)
        let Some(mut i) = sch.kurz() else { return };
        let fach = &mut i.faecher[self.fach];
        let (im_bau, fertig) = (&fach.im_bau, &fach.fertig);
        neu.retain(|s| !im_bau.contains(&s.1) && !fertig.iter().any(|f| f.0 == s.1));
        core::mem::swap(&mut fach.offen, &mut neu);
        let alt = fach.macher.replace(macher);
        drop(i);
        drop((neu, alt));
    }

    fn holen(&mut self, sch: &Schlange) {
        let Some(neu) = sch.kurz().map(|mut i| core::mem::take(&mut i.faecher[self.fach].fertig)) else { return };
        self.nehmen(neu);
    }

    fn nehmen(&mut self, neu: Vec<(Nr, Ware)>) {
        self.warten.extend(neu.into_iter().filter_map(|(n, w)| w.downcast::<T>().ok().map(|w| (n, *w))));
    }
}

/// what the eye sees, where it goes
#[derive(Clone, Copy, Debug)]
pub struct Blick {
    pub auge: Vec3,
    pub hin: Vec3,
    /// metres a second
    pub tempo: Vec3,
    /// over the ground
    pub hoch: f64,
    /// how wide a pixel is at a distance of one
    pub pixel: f64,
}

/// so many seconds ahead one looks for what will be needed
const VORAUS: [f64; 4] = [0.0, 1.5, 3.5, 7.0];

impl Blick {
    /// from the eye to a square (its corner, its side; its height against the ground under the eye), the nearest point of it
    pub fn weg(&self, x: f64, z: f64, seite: f64) -> f64 {
        self.weg_von(self.auge, x, z, seite, self.hoch)
    }

    fn weg_von(&self, a: Vec3, x: f64, z: f64, seite: f64, hoch: f64) -> f64 {
        let (p, q) = ((x - a.x).max(a.x - x - seite).max(0.0), (z - a.z).max(a.z - z - seite).max(0.0));
        sqrt(p * p + q * q + hoch * hoch)
    }

    /// how many pixels wide something of `gross` m in a square looks that is missing there: from here, or a little less from where one is soon
    pub fn fehlt(&self, x: f64, z: f64, seite: f64, gross: f64) -> f32 {
        let mut best = 0.0f64;
        for t in VORAUS {
            let a = self.auge + self.tempo * t;
            let hoch = (self.hoch + self.tempo.y * t).max(2.0);
            let d = self.weg_von(a, x, z, seite, hoch).max(2.0);
            // (what lies behind one matters less, but one may turn round)
            let (mx, mz) = (x + 0.5 * seite - a.x, z + 0.5 * seite - a.z);
            let m = sqrt(mx * mx + mz * mz).max(1.0);
            let vorn = (mx * self.hin.x + mz * self.hin.z) / m;
            let k = if d < 0.75 * seite || vorn > 0.35 { 1.0 } else { 0.45 };
            best = best.max(k * gross / (d * self.pixel) / (1.0 + 0.35 * t));
        }
        best as f32
    }

    /// the nearest one comes to a square within the next `s` seconds
    pub fn weg_bald(&self, x: f64, z: f64, seite: f64, s: f64) -> f64 {
        (0..=4).map(|i| { let t = s * i as f64 / 4.0; self.weg_von(self.auge + self.tempo * t, x, z, seite, (self.hoch + self.tempo.y * t).max(2.0)) }).fold(f64::MAX, f64::min)
    }
}

/// how long this picture may still take to put things up
pub struct Zeitmass {
    bis: u64,
}

impl Zeitmass {
    /// `us` microseconds from now; `sofort`: without end
    pub fn neu(us: u64, sofort: bool) -> Zeitmass {
        Zeitmass { bis: if sofort { u64::MAX } else { plat::time_us() + us } }
    }

    /// nothing goes up in this picture
    pub fn halt() -> Zeitmass {
        Zeitmass { bis: 0 }
    }

    pub fn frei(&self) -> bool {
        self.bis == u64::MAX || plat::time_us() < self.bis
    }
}
