// klang/misch -- (wave 5) the mixing desk of game 2's sound: what the device's thread asks for its samples, and what the
// tests and `game2 --klang` render without a device
//
//   Pult         the voices that run (a sound of the Bank, once, with a pitch of its own), the sources that last (quellen.rs:
//                motors, hooves, water, a crowd, clocks), a light reverb, the buses, the ceiling.  post() takes what the game
//                wants since the last time, mischen() fills interleaved stereo at 48 kHz
//   Post         the game's side of it: the sounds to start, and the Stand: where every moving voice and every source is
//                heard from now on, the volumes, whether the world runs
//   Ziel         how something is heard: the gains left and right, a low pass (walls, distance), its share of the reverb
//
// The mixer of plat::audio plays a voice at its own rate and changes its gains from one buffer to the next (docs/
// GAMECORE.md, "Raumklang"): a motor, a tram or a clock needs a pitch that moves and gains that glide, so game 2 mixes for
// itself and gives the device the sum (plat::audio::Stream).  Every gain, every cut and every parameter glides over about
// 25 ms, whatever the frames bring.
//
// The ceiling: the sum passes a limiter that looks 5 ms ahead.  For every sample the gain that keeps it under DECKE, the
// smallest of these over the next 5 ms, let go again slowly, then averaged over 5 ms: the average never exceeds what any
// sample in its window allows, so nothing passes DECKE, and nothing is cut off.  In the game's scenes it does not act (the
// group "klang" watches it); it is there for what nobody thought of.
//
// Only + - x /: the same samples on every target.

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use super::quellen::{Art, Quelle};
use super::synth::{Bank, Ton, RATE};

/// the loudest sample that leaves the desk
pub const DECKE: f32 = 0.95;
/// frames mixed at once
pub const BLOCK: usize = 64;
/// the voices at most (the director chooses: klang.rs)
pub const STIMMEN_MAX: usize = 40;

/// how something is heard
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ziel {
    pub links: f32,
    pub rechts: f32,
    /// a low pass (Hz; from 16000 on it is open)
    pub grenz: f32,
    /// its share of the reverb
    pub hall: f32,
}

impl Ziel {
    /// in the middle, open, dry
    pub fn mitte(g: f32) -> Ziel {
        Ziel { links: g * 0.707, rechts: g * 0.707, grenz: 16_000.0, hall: 0.0 }
    }

    pub fn laut(&self) -> f32 {
        self.links.max(self.rechts)
    }
}

/// the volumes' buses
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schiene {
    /// what the player does and what happens to them, the bench, the menu
    Geraeusche,
    /// the town around
    Umgebung,
}

/// a sound to start
#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub id: u64,
    pub ton: Ton,
    pub variante: u32,
    /// its pitch (1: as computed)
    pub hoehe: f32,
    pub schiene: Schiene,
    /// it belongs to the world: it stands still with it (the menu's does not)
    pub welt: bool,
    pub ziel: Ziel,
    /// frames until it begins
    pub verzug: u32,
}

/// a source that lasts as long as it is named
#[derive(Clone, Copy, Debug)]
pub struct QuellStand {
    pub id: u64,
    pub art: Art,
    pub schiene: Schiene,
    pub ziel: Ziel,
}

/// what holds until the next one
#[derive(Clone, Debug, Default)]
pub struct Stand {
    /// the voices that run and how they are heard now (one not named keeps its last)
    pub ziele: Vec<(u64, Ziel)>,
    pub quellen: Vec<QuellStand>,
    /// the volumes: all, the surroundings, the noises
    pub gesamt: f32,
    pub umgebung: f32,
    pub geraeusche: f32,
    /// false: the world fades out and stands still (the pause, another window in front)
    pub welt: bool,
    /// how live the place is (0: a meadow .. 1: a hall)
    pub raum: f32,
}

/// the game's wishes since the desk last looked
#[derive(Clone, Debug, Default)]
pub struct Post {
    pub starts: Vec<Start>,
    pub stand: Option<Stand>,
    /// a Stand the desk is done with, on its way back (its lists' memory is used again: the audio thread frees nothing)
    pub leer: Option<Stand>,
}

struct Stimme {
    id: u64,
    platz: usize,
    variante: u32,
    ort: f64,
    schritt: f64,
    warten: u32,
    schiene: Schiene,
    welt: bool,
    ziel: Ziel,
    ist: Ziel,
    tp: [f32; 2],
}

struct Laufend {
    id: u64,
    quelle: Quelle,
    schiene: Schiene,
    ziel: Ziel,
    ist: Ziel,
    tp: [f32; 2],
    /// no longer named: it fades out
    geht: bool,
}

/// the share a glide goes per block (25 ms)
const GLATT: f32 = 0.052;

fn gleite(ist: &Ziel, z: &Ziel) -> Ziel {
    let k = |a: f32, b: f32| a + (b - a) * GLATT;
    Ziel { links: k(ist.links, z.links), rechts: k(ist.rechts, z.rechts), grenz: k(ist.grenz, z.grenz), hall: k(ist.hall, z.hall) }
}

/// the coefficient of a one pole low pass
fn pol(grenz: f32) -> f32 {
    if grenz >= 15_500.0 {
        return 1.0;
    }
    // (x / (1 + x) with x = 2 pi f / rate: the one pole's bilinear-like share, stable for every f)
    let x = core::f32::consts::TAU * grenz.max(30.0) / RATE as f32;
    x / (1.0 + x)
}

// ---------------------------------------------------------------- the reverb

/// four delays that feed each other (a Householder mix), each with a low pass: the houses' answer, the workshop's walls
struct Hall {
    leitung: [Vec<f32>; 4],
    k: [usize; 4],
    tp: [f32; 4],
    raum: f32,
}

const LEITUNG: [usize; 4] = [1433, 1867, 2251, 2687];

impl Hall {
    fn neu() -> Hall {
        Hall { leitung: LEITUNG.map(|n| vec![0.0; n]), k: [0; 4], tp: [0.0; 4], raum: 0.3 }
    }

    /// a sample in, left and right out
    fn probe(&mut self, x: f32) -> (f32, f32) {
        let mut d = [0.0f32; 4];
        for i in 0..4 {
            d[i] = self.leitung[i][self.k[i]];
        }
        let s = 0.5 * (d[0] + d[1] + d[2] + d[3]);
        let g = 0.42 + 0.4 * self.raum;
        for i in 0..4 {
            let y = (d[i] - s) * g;
            self.tp[i] += (y - self.tp[i]) * 0.42;
            // (a whisper of a constant keeps the numbers out of the denormals' range)
            self.leitung[i][self.k[i]] = x + self.tp[i] + 1e-12;
            self.k[i] = if self.k[i] + 1 == self.leitung[i].len() { 0 } else { self.k[i] + 1 };
        }
        (0.6 * (d[0] - d[2]), 0.6 * (d[1] - d[3]))
    }
}

// ---------------------------------------------------------------- the ceiling

/// frames the limiter looks ahead
const VOR: usize = 240;

/// (see the module header)
struct Decke {
    /// the delayed sum
    puffer: Vec<(f32, f32)>,
    k: usize,
    /// the smallest gains of the window, rising: (frame, gain)
    klein: alloc::collections::VecDeque<(u64, f32)>,
    n: u64,
    halten: f32,
    /// the last VOR held gains and their sum
    mittel: Vec<f32>,
    summe: f64,
    /// the smallest gain since somebody asked
    tiefst: f32,
}

impl Decke {
    fn neu() -> Decke {
        Decke { puffer: vec![(0.0, 0.0); VOR], k: 0, klein: alloc::collections::VecDeque::with_capacity(VOR + 1), n: 0, halten: 1.0, mittel: vec![1.0; VOR], summe: VOR as f64, tiefst: 1.0 }
    }

    fn probe(&mut self, l: f32, r: f32) -> (f32, f32) {
        let p = l.abs().max(r.abs());
        let g = if p > DECKE { DECKE / p } else { 1.0 };
        while self.klein.back().is_some_and(|b| b.1 >= g) {
            self.klein.pop_back();
        }
        self.klein.push_back((self.n, g));
        while self.klein.front().is_some_and(|b| b.0 + VOR as u64 <= self.n) {
            self.klein.pop_front();
        }
        let m = self.klein.front().map_or(1.0, |b| b.1);
        // (let go over a quarter of a second)
        self.halten = m.min(self.halten + 1.0 / (0.25 * RATE as f32));
        self.summe += self.halten as f64 - self.mittel[self.k] as f64;
        self.mittel[self.k] = self.halten;
        let (a, b) = core::mem::replace(&mut self.puffer[self.k], (l, r));
        self.k = if self.k + 1 == VOR { 0 } else { self.k + 1 };
        // (the sum anew once a round: no rounding adds up)
        if self.k == 0 {
            self.summe = self.mittel.iter().map(|x| *x as f64).sum();
        }
        self.n += 1;
        let v = (self.summe / VOR as f64) as f32;
        self.tiefst = self.tiefst.min(v);
        (a * v, b * v)
    }
}

// ---------------------------------------------------------------- the desk

/// the mixing desk (see the module header)
pub struct Pult {
    bank: Arc<Bank>,
    stimmen: Vec<Stimme>,
    quellen: Vec<Laufend>,
    hall: Hall,
    decke: Decke,
    soll: [f32; 3],
    ist: [f32; 3],
    welt: bool,
    welt_ist: f32,
    raum: f32,
    /// what is mixed and not yet fetched
    rest: [f32; 2 * BLOCK],
    rest_k: usize,
}

impl Pult {
    pub fn neu(bank: Arc<Bank>) -> Pult {
        Pult {
            bank,
            stimmen: Vec::with_capacity(STIMMEN_MAX + 8),
            quellen: Vec::with_capacity(32),
            hall: Hall::neu(),
            decke: Decke::neu(),
            soll: [1.0; 3],
            ist: [0.0; 3],
            welt: true,
            welt_ist: 0.0,
            raum: 0.3,
            rest: [0.0; 2 * BLOCK],
            rest_k: 2 * BLOCK,
        }
    }

    /// what the game wants from now on (its lists are emptied, their memory stays with the game)
    pub fn post(&mut self, p: &mut Post) {
        for s in p.starts.drain(..) {
            if self.stimmen.len() >= STIMMEN_MAX + 8 {
                break;
            }
            self.stimmen.push(Stimme {
                id: s.id,
                platz: s.ton.platz(),
                variante: s.variante,
                ort: 0.0,
                schritt: (s.hoehe as f64).clamp(0.1, 8.0),
                warten: s.verzug,
                schiene: s.schiene,
                welt: s.welt,
                ziel: s.ziel,
                ist: s.ziel,
                tp: [0.0; 2],
            });
        }
        let Some(st) = p.stand.take() else { return };
        for (id, z) in &st.ziele {
            if let Some(v) = self.stimmen.iter_mut().find(|v| v.id == *id) {
                v.ziel = *z;
            }
        }
        for q in self.quellen.iter_mut() {
            q.geht = true;
        }
        for q in &st.quellen {
            match self.quellen.iter_mut().find(|l| l.id == q.id && l.quelle.gleich(&q.art)) {
                Some(l) => {
                    l.quelle.art = q.art;
                    l.ziel = q.ziel;
                    l.schiene = q.schiene;
                    l.geht = false;
                }
                None => {
                    // (it fades in from nothing)
                    let ist = Ziel { links: 0.0, rechts: 0.0, ..q.ziel };
                    self.quellen.push(Laufend { id: q.id, quelle: Quelle::neu(q.art, q.id), schiene: q.schiene, ziel: q.ziel, ist, tp: [0.0; 2], geht: false });
                }
            }
        }
        for q in self.quellen.iter_mut().filter(|q| q.geht) {
            (q.ziel.links, q.ziel.rechts) = (0.0, 0.0);
        }
        self.soll = [st.gesamt.clamp(0.0, 1.0), st.umgebung.clamp(0.0, 1.0), st.geraeusche.clamp(0.0, 1.0)];
        self.welt = st.welt;
        self.raum = st.raum.clamp(0.0, 1.0);
        p.leer = Some(st);
    }

    /// the voices and sources that run
    pub fn laeuft(&self) -> (usize, usize) {
        (self.stimmen.len(), self.quellen.len())
    }

    /// the smallest gain of the ceiling since the last call (1: it did not act)
    pub fn gedrueckt(&mut self) -> f32 {
        core::mem::replace(&mut self.decke.tiefst, 1.0)
    }

    /// the next samples, left and right by turns
    pub fn mischen(&mut self, out: &mut [f32]) {
        let mut k = 0;
        while k < out.len() {
            if self.rest_k >= 2 * BLOCK {
                self.block();
                self.rest_k = 0;
            }
            let n = (out.len() - k).min(2 * BLOCK - self.rest_k);
            out[k..k + n].copy_from_slice(&self.rest[self.rest_k..self.rest_k + n]);
            k += n;
            self.rest_k += n;
        }
    }

    fn block(&mut self) {
        let (mut l, mut r, mut h) = ([0.0f32; BLOCK], [0.0f32; BLOCK], [0.0f32; BLOCK]);
        let mut mono = [0.0f32; BLOCK];
        let vorher = self.ist;
        for i in 0..3 {
            self.ist[i] += (self.soll[i] - self.ist[i]) * GLATT;
        }
        let w0 = self.welt_ist;
        // (the world's fade: an eighth of a second)
        let ziel = if self.welt { 1.0 } else { 0.0 };
        let schritt = BLOCK as f32 / (0.125 * RATE as f32);
        self.welt_ist = if w0 < ziel { (w0 + schritt).min(ziel) } else { (w0 - schritt).max(ziel) };
        let w1 = self.welt_ist;
        let steht = w0 == 0.0 && w1 == 0.0;
        let bus = |s: Schiene| if s == Schiene::Umgebung { 1 } else { 2 };
        let ist = self.ist;
        let mut dazu = |mono: &[f32; BLOCK], a: Ziel, b: Ziel, tp: &mut [f32; 2], s: Schiene, welt: bool| {
            let (wa, wb) = if welt { (w0, w1) } else { (1.0, 1.0) };
            let (ka, kb) = (vorher[bus(s)] * wa, ist[bus(s)] * wb);
            let p = pol(b.grenz);
            let inv = 1.0 / BLOCK as f32;
            let (la, lb, ra, rb) = (a.links * ka, b.links * kb, a.rechts * ka, b.rechts * kb);
            let hm = 0.5 * (a.hall + b.hall);
            for i in 0..BLOCK {
                let mut x = mono[i];
                if p < 1.0 {
                    tp[0] += (x - tp[0]) * p;
                    tp[1] += (tp[0] - tp[1]) * p;
                    x = tp[1];
                }
                let u = (i + 1) as f32 * inv;
                let (gl, gr) = (la + (lb - la) * u, ra + (rb - ra) * u);
                l[i] += x * gl;
                r[i] += x * gr;
                h[i] += x * (gl + gr) * hm;
            }
        };
        // the voices
        let bank = self.bank.clone();
        self.stimmen.retain_mut(|v| {
            if v.welt && steht {
                return true;
            }
            let s = bank.klang_bei(v.platz, v.variante);
            let mut lebt = true;
            for m in mono.iter_mut() {
                if v.warten > 0 {
                    v.warten -= 1;
                    *m = 0.0;
                    continue;
                }
                let k = v.ort as usize;
                if k + 1 >= s.len() {
                    *m = 0.0;
                    lebt = false;
                    continue;
                }
                *m = zwischen(s, k, (v.ort - k as f64) as f32);
                v.ort += v.schritt;
            }
            let neu = gleite(&v.ist, &v.ziel);
            dazu(&mono, v.ist, neu, &mut v.tp, v.schiene, v.welt);
            v.ist = neu;
            lebt
        });
        // the sources
        self.quellen.retain_mut(|q| {
            if steht {
                return !q.geht;
            }
            let neu = gleite(&q.ist, &q.ziel);
            // (one that cannot be heard stands still)
            if neu.laut() > 1e-5 || q.ist.laut() > 1e-5 {
                q.quelle.block(&bank, &mut mono);
                dazu(&mono, q.ist, neu, &mut q.tp, q.schiene, true);
            }
            q.ist = neu;
            !(q.geht && q.ist.laut() < 1e-4)
        });
        // the reverb, the volume, the ceiling
        self.hall.raum += (self.raum - self.hall.raum) * 0.01;
        for i in 0..BLOCK {
            let (a, b) = self.hall.probe(h[i]);
            let u = (i + 1) as f32 / BLOCK as f32;
            let g = vorher[0] + (ist[0] - vorher[0]) * u;
            let (x, y) = self.decke.probe((l[i] + a) * g, (r[i] + b) * g);
            self.rest[2 * i] = x;
            self.rest[2 * i + 1] = y;
        }
    }
}

/// a sample between two (the cubic through four of them)
pub fn zwischen(s: &[f32], k: usize, u: f32) -> f32 {
    let b = s[k];
    if u == 0.0 {
        return b;
    }
    let a = if k > 0 { s[k - 1] } else { b };
    let c = s.get(k + 1).copied().unwrap_or(0.0);
    let d = s.get(k + 2).copied().unwrap_or(0.0);
    let k1 = 0.5 * (c - a);
    let k2 = a - 2.5 * b + 2.0 * c - 0.5 * d;
    let k3 = 0.5 * (d - a) + 1.5 * (b - c);
    ((k3 * u + k2) * u + k1) * u + b
}
