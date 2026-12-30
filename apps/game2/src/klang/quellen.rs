// klang/quellen -- (wave 5) what sounds as long as it is there, computed while it plays: a loop of samples would repeat after
// some seconds, and a motor's revolutions, a tram's speed or the number of people talking change all the time
//
//   Art          what it is and its numbers of the moment (they glide: a frame may change them as it likes)
//   Quelle       its state on the audio thread: block() fills 64 samples, mono, about 0.1 to 0.5 loud at the numbers it is
//                made for (klang.rs sets how loud it is heard)
//
// The noise of each comes from a seed of its own (the source's id).  Only + - x /: the same samples on every target.

use super::misch::{zwischen, BLOCK};
use super::synth::{sanft, sinus, Bank, Grund, Resonator, Stimmband, Ton, RATE, VOKALE};

const SR: f64 = RATE as f64;

/// water
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wasser {
    /// the river: broad and low, it gurgles along the bank
    Fluss,
    /// the market's fountain: jets into a basin
    Brunnen,
    /// the weir of the mill race
    Wehr,
}

/// a source and its numbers
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Art {
    /// a car's motor of 1912, four cylinders: revolutions a minute, the throttle 0 .. 1
    Motor { drehzahl: f64, gas: f64 },
    /// (the region) a car of today: the motor's turns a minute, the throttle, how fast its tyres roll (m/s), 0 a small one .. 1 a heavy lorry
    Auto { drehzahl: f64, gas: f64, tempo: f64, schwer: f64 },
    /// its wheels on the road: the speed (m/s), what it rolls on
    Rollen { tempo: f64, grund: Grund },
    /// the tram: the speed, its motors' load 0 .. 1
    Bahn { tempo: f64, last: f64 },
    /// (Munster) a helicopter: how many blades go by a second, how hard they pull 0 .. 1
    Rotor { schlaege: f64, last: f64 },
    /// a small drone's propellers: how many blades go by a second, how hard they pull 0 .. 1
    Drohne { ton: f64, last: f64 },
    /// a jet's engines: how fast they turn, their push, the afterburner (each 0 .. 1)
    Strahl { dreht: f64, schub: f64, nb: f64 },
    /// hooves and iron tyres: the speed
    Gespann { tempo: f64 },
    /// people talking: how many
    Gemurmel { leute: u32 },
    /// wind: 0 .. 1
    Wind { staerke: f64 },
    Wasser(Wasser),
    /// the mill's wheel
    Muehlrad,
    /// a clock: its tick (0 small, 1 middle, 2 large), the seconds from tick to tock
    Uhr { groesse: u8, periode: f64 },
    /// a steam engine: the speed, how much steam it blows off 0 .. 1
    Lok { tempo: f64, dampf: f64 },
    /// the musical box: how fast it turns (1: as it should; 0: it stands)
    Spieluhr { tempo: f64 },
    /// the toy's clockwork: how fast it runs down (1: wound up)
    Spielwerk { tempo: f64 },
}

/// a fast noise of its own (xorshift64*), -1 .. 1
#[derive(Clone, Debug)]
struct Zufall(u64);

impl Zufall {
    fn neu(id: u64) -> Zufall {
        let mut z = id.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Zufall((z ^ (z >> 31)) | 1)
    }
    fn roh(&mut self) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    /// -1 .. 1
    fn r(&mut self) -> f64 {
        self.roh() as i32 as f64 * (1.0 / 2_147_483_648.0)
    }
    /// lo .. hi
    fn z(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.roh() as f64 * (1.0 / 4_294_967_296.0)
    }
}

/// sounds of the bank a source strikes itself, to the sample (ticks, hooves, the comb's teeth)
#[derive(Clone, Copy, Debug)]
struct Anschlag {
    platz: usize,
    variante: u32,
    ort: f64,
    schritt: f64,
    g: f32,
    /// samples into the block before it begins
    ab: usize,
}

#[derive(Clone, Debug)]
struct Schlagwerk {
    v: [Option<Anschlag>; 10],
}

impl Schlagwerk {
    fn neu() -> Schlagwerk {
        Schlagwerk { v: [None; 10] }
    }

    fn schlage(&mut self, t: Ton, variante: u32, hoehe: f64, g: f64, ab: usize) {
        let a = Some(Anschlag { platz: t.platz(), variante, ort: 0.0, schritt: hoehe, g: g as f32, ab });
        // (a free place, else the one that is farthest on)
        let k = self.v.iter().position(|x| x.is_none()).unwrap_or_else(|| (0..self.v.len()).max_by(|&a, &b| self.v[a].map_or(0.0, |x| x.ort).total_cmp(&self.v[b].map_or(0.0, |x| x.ort))).unwrap_or(0));
        self.v[k] = a;
    }

    fn block(&mut self, bank: &Bank, out: &mut [f32; BLOCK]) {
        for p in self.v.iter_mut() {
            let Some(a) = p else { continue };
            let s = bank.klang_bei(a.platz, a.variante);
            let mut aus = false;
            for o in out.iter_mut().skip(a.ab) {
                let k = a.ort as usize;
                if k + 1 >= s.len() {
                    aus = true;
                    break;
                }
                *o += a.g * zwischen(s, k, (a.ort - k as f64) as f32);
                a.ort += a.schritt;
            }
            a.ab = 0;
            if aus {
                *p = None;
            }
        }
    }
}

/// one who talks: syllables with pauses, the pitch wanders, the vowels change
#[derive(Clone, Debug)]
struct Sprecher {
    band: Stimmband,
    grund: f64,
    groesse: f64,
    f0: f64,
    f: [f64; 2],
    l: f64,
    soll: (f64, [f64; 2], f64),
    bis: i32,
    rede: i32,
}

/// the musical box's tune: "O du lieber Augustin" (a Viennese folk song, printed around 1800), in the eighths of its 3/4
/// bars: (when, semitones above the comb's tone), a lower voice with it
const WEISE: [(u16, i8); 41] = [
    (0, 7), (3, 9), (4, 7), (5, 5), (6, 4), (6, -8), (8, 0), (10, 0), (12, 2), (12, -5), (14, -5), (16, -5), (18, 4), (18, -8), (20, 0), (22, 0), (24, 7), (24, -8), (27, 9), (28, 7), (29, 5), (30, 4), (30, -8),
    (32, 0), (34, 0), (36, 2), (36, -5), (38, -5), (40, -5), (42, 0), (42, -12), (45, 4), (46, 7), (48, 2), (48, -5), (50, -5), (52, -5), (54, 4), (54, -8), (56, 0), (58, 0),
];
const WEISE_LANG: f64 = 66.0;

/// 2^(n/12) for a semitone (by the twelfth root, multiplied up: no pow)
fn halbton(n: i8) -> f64 {
    let (mut y, r) = (1.0, if n < 0 { 1.0 / 1.059_463_094_359_295_3 } else { 1.059_463_094_359_295_3 });
    for _ in 0..n.unsigned_abs() {
        y *= r;
    }
    y
}

/// a source on the audio thread
#[derive(Clone, Debug)]
pub struct Quelle {
    pub art: Art,
    z: Zufall,
    /// its numbers gliding after those of `art`
    a: f64,
    b: f64,
    ph: [f64; 3],
    n: [i64; 3],
    e: [f64; 4],
    r: [Resonator; 4],
    /// levels that wander and where they go
    w: [f64; 2],
    wz: [f64; 2],
    frist: [i32; 2],
    schlag: Schlagwerk,
    reden: [Option<Sprecher>; 5],
    neu: bool,
}

/// the numbers of a source that glide
fn zahlen(a: &Art) -> (f64, f64) {
    match *a {
        Art::Motor { drehzahl, gas } => (drehzahl.clamp(0.0, 4000.0), gas.clamp(0.0, 1.0)),
        Art::Auto { drehzahl, gas, .. } => (drehzahl.clamp(0.0, 9000.0), gas.clamp(0.0, 1.0)),
        Art::Rollen { tempo, .. } | Art::Gespann { tempo } => (tempo.abs().min(40.0), 0.0),
        Art::Bahn { tempo, last } => (tempo.abs().min(30.0), last.abs().min(1.0)),
        Art::Gemurmel { leute } => (leute as f64, 0.0),
        Art::Rotor { schlaege, last } => (schlaege.clamp(0.0, 40.0), last.clamp(0.0, 1.0)),
        Art::Drohne { ton, last } => (ton.clamp(0.0, 900.0), last.clamp(0.0, 1.0)),
        Art::Strahl { dreht, schub, nb } => (dreht.clamp(0.0, 1.0) * (0.34 + 0.66 * schub.clamp(0.0, 1.0)), nb.clamp(0.0, 1.0)),
        Art::Wind { staerke } => (staerke.clamp(0.0, 1.0), 0.0),
        Art::Wasser(_) | Art::Muehlrad => (1.0, 0.0),
        Art::Uhr { periode, .. } => (periode.max(0.05), 0.0),
        Art::Lok { tempo, dampf } => (tempo.abs().min(40.0), dampf.clamp(0.0, 1.0)),
        Art::Spieluhr { tempo } | Art::Spielwerk { tempo } => (tempo.clamp(0.0, 2.0), 0.0),
    }
}

impl Quelle {
    pub fn neu(art: Art, id: u64) -> Quelle {
        let (a, b) = zahlen(&art);
        let mut z = Zufall::neu(id);
        let ph = [z.z(0.0, 1.0), z.z(0.0, 1.0), 0.0];
        Quelle {
            art,
            z,
            a,
            b,
            ph,
            n: [0; 3],
            e: [0.0; 4],
            r: [Resonator::default(); 4],
            w: [0.5; 2],
            wz: [0.5; 2],
            frist: [0; 2],
            schlag: Schlagwerk::neu(),
            reden: [None, None, None, None, None],
            neu: true,
        }
    }

    /// the same kind of source (its numbers may differ)
    pub fn gleich(&self, a: &Art) -> bool {
        core::mem::discriminant(&self.art) == core::mem::discriminant(a) && if let (Art::Wasser(x), Art::Wasser(y)) = (&self.art, a) { x == y } else { true }
    }

    /// the next 64 samples
    pub fn block(&mut self, bank: &Bank, out: &mut [f32; BLOCK]) {
        out.fill(0.0);
        let (a, b) = zahlen(&self.art);
        let k = if matches!(self.art, Art::Uhr { .. }) { 1.0 } else { 0.04 };
        self.a += (a - self.a) * k;
        self.b += (b - self.b) * k;
        // a wandering level: a new one every second or two, approached over a third of a second
        for i in 0..2 {
            self.frist[i] -= BLOCK as i32;
            if self.frist[i] <= 0 {
                self.frist[i] = self.z.z(0.6 * SR, 2.4 * SR) as i32;
                self.wz[i] = self.z.z(0.0, 1.0);
            }
            self.w[i] += (self.wz[i] - self.w[i]) * 0.0035;
        }
        match self.art {
            Art::Motor { .. } => self.motor(out),
            Art::Auto { tempo, schwer, .. } => self.auto(out, tempo, schwer),
            Art::Rollen { grund, .. } => self.rollen(out, grund),
            Art::Bahn { .. } => self.bahn(out),
            Art::Gespann { .. } => self.gespann(bank, out),
            Art::Rotor { .. } => self.rotor(out),
            Art::Drohne { .. } => self.drohne(out),
            Art::Strahl { .. } => self.strahl(out),
            Art::Gemurmel { leute } => self.gemurmel(out, leute),
            Art::Wind { .. } => self.wind(out),
            Art::Wasser(w) => self.wasser(out, w),
            Art::Muehlrad => self.muehlrad(out),
            Art::Uhr { groesse, .. } => self.uhr(bank, out, groesse),
            Art::Lok { .. } => self.lok(out),
            Art::Spieluhr { .. } => self.spieluhr(bank, out),
            Art::Spielwerk { .. } => self.spielwerk(out),
        }
        self.neu = false;
    }

    /// a jet: the compressor sings and hisses while it idles, with the push the torn air behind it rumbles over it; the afterburner crackles
    fn strahl(&mut self, out: &mut [f32; BLOCK]) {
        let (a, nb) = (self.a, self.b);
        let laut = a * a;
        let hell = 1900.0 + 2300.0 * a;
        let ab = 1.0 - 62.0 / SR;
        for o in out.iter_mut() {
            let x = self.z.r();
            // (two tones of the compressor, a little apart)
            for (p, f) in self.ph[..2].iter_mut().zip([hell, 1.013 * hell + 6.0]) {
                *p += f / SR;
                *p -= (*p >= 1.0) as u8 as f64;
            }
            let ton = sinus(self.ph[0]) + 0.7 * sinus(self.ph[1]);
            let singen = 0.030 * ton * a * (1.0 - 0.75 * laut);
            let zischen = self.r[3].band(x, 3300.0 + 1500.0 * a, 0.5) * (0.05 * a + 0.05 * laut);
            let grollen = 2.1 * self.r[0].band(x, 64.0 + 34.0 * a, 0.45) + 1.2 * self.r[1].band(x, 210.0 + 120.0 * a, 0.45);
            // (the afterburner's crackle: blows of the air, none like the other)
            if self.z.z(0.0, 1.0) < 0.0035 + 0.006 * nb {
                self.e[0] = self.z.z(0.35, 1.2);
            }
            self.e[0] *= ab;
            let knattern = self.r[2].band(self.e[0] * x, 340.0, 0.5) * 2.6 * nb;
            let schwankt = 0.86 + 0.28 * self.w[0];
            *o = (singen + zischen + schwankt * (laut * (0.55 + 0.95 * nb) * grollen + knattern)) as f32;
        }
    }

    /// the blades: a soft blow each time one goes by, no two alike, the air they tear; the turbine's whine over it
    fn rotor(&mut self, out: &mut [f32; BLOCK]) {
        let (f, last) = (self.a.max(0.5), self.b);
        let schnell = (f / 18.0).min(1.3);
        let ab = 1.0 - 34.0 / SR;
        for o in out.iter_mut() {
            self.ph[0] += f / SR;
            if self.ph[0] >= 1.0 {
                self.ph[0] -= 1.0;
                self.e[0] = self.z.z(0.82, 1.08) * (0.55 + 0.45 * last);
            }
            let x = self.z.r();
            self.e[0] *= ab;
            let schlag = self.e[0] * self.e[0];
            // (the turbine: two tones that beat against each other, and its hiss)
            for (p, f) in self.ph[1..].iter_mut().zip([1650.0 * schnell + 40.0 * last, 1672.0 * schnell + 43.0 * last]) {
                *p += f / SR;
                *p -= (*p >= 1.0) as u8 as f64;
            }
            let ton = physics::math::sin(self.ph[1] * core::f64::consts::TAU) + 0.8 * physics::math::sin(self.ph[2] * core::f64::consts::TAU);
            let dumpf = 2.4 * self.r[0].band(schlag * (0.6 + 0.6 * x), 46.0, 0.6) + 1.3 * self.r[1].band(schlag * x, 118.0, 0.5);
            let luft = self.r[2].band(x, 520.0 + 260.0 * last, 0.45) * (0.10 + 0.34 * schlag);
            let zischen = self.r[3].band(x, 4300.0, 0.6) * 0.035 * schnell;
            *o = (dumpf + luft + zischen + 0.010 * ton * schnell) as f32;
        }
    }

    /// three propellers' hum that beats against itself, higher and harder with the load; their wind
    fn drohne(&mut self, out: &mut [f32; BLOCK]) {
        let (f, last) = (self.a.max(20.0) * (1.0 + 0.10 * self.b), self.b);
        let laut = (f / 60.0).min(1.0);
        for o in out.iter_mut() {
            let x = self.z.r();
            let mut t = 0.0;
            for (p, k) in self.ph.iter_mut().zip([1.0, 1.0137, 0.9871]) {
                *p += f * k / SR;
                *p -= (*p >= 1.0) as u8 as f64;
                t += sinus(*p) + 0.45 * sinus(2.0 * *p) + 0.30 * sinus(3.0 * *p) + 0.16 * sinus(5.0 * *p);
            }
            let summt = 0.10 * t * (0.65 + 0.35 * last) * (1.0 + 0.25 * x * last);
            let luft = self.r[0].band(x, 900.0 + 5.0 * f, 0.6) * (0.10 + 0.16 * last);
            *o = (laut * (summt + luft)) as f32;
        }
    }

    /// four cylinders, two firings a turn, none quite like the other; the exhaust's pipe, the valves, the gears
    fn motor(&mut self, out: &mut [f32; BLOCK]) {
        const ZYL: [f64; 4] = [1.0, 0.84, 0.95, 0.78];
        let (n, gas) = (self.a.max(120.0), self.b);
        let f = n / 30.0;
        let ab = 1.0 / (1.0 + 1000.0 / ((4.6 + 4.2 * gas) * SR));
        for o in out.iter_mut() {
            self.ph[0] += f / SR * (1.0 + 0.012 * (self.w[0] - 0.5));
            if self.ph[0] >= 1.0 {
                self.ph[0] -= 1.0;
                self.n[0] += 1;
                let g = ZYL[(self.n[0] & 3) as usize];
                self.e[0] = g * (0.5 + 0.5 * gas) * self.z.z(0.88, 1.06);
                self.e[1] = 1.0;
            }
            if self.ph[0] >= 0.5 && self.n[1] != self.n[0] {
                self.n[1] = self.n[0];
                self.e[1] = 0.7;
            }
            let x = self.z.r();
            let puls = self.e[0] * (0.55 + 0.75 * x);
            self.e[0] *= ab;
            self.e[1] *= 0.9965;
            let auspuff = 1.5 * self.r[0].band(puls, 68.0, 0.5) + 1.2 * self.r[1].band(puls, 142.0, 0.45) + 0.8 * self.r[2].band(puls, 330.0 + 480.0 * gas + 0.1 * n, 0.5);
            let ventile = self.e[1] * self.e[1] * self.r[3].band(x, 2900.0, 0.5) * 0.11;
            self.ph[1] += n * 0.31 / SR;
            self.ph[1] -= self.ph[1] as i64 as f64;
            let raeder = 0.014 * sinus(self.ph[1]) * (n / 1500.0).min(1.2);
            *o = (1.7 * auspuff + ventile + raeder) as f32;
        }
    }

    /// a motor of today behind its silencers: a small one two firings a turn, a lorry's diesel three that knock; the tyres' rush over the road
    fn auto(&mut self, out: &mut [f32; BLOCK], tempo: f64, schwer: f64) {
        const ZYL: [f64; 6] = [1.0, 0.91, 0.97, 0.88, 0.95, 0.90];
        let (n, gas) = (self.a.max(60.0), self.b);
        let f = n / if schwer > 0.35 { 20.0 } else { 30.0 };
        let ab = 1.0 / (1.0 + 1000.0 / ((3.4 + 3.0 * gas + 3.0 * schwer) * SR));
        self.e[3] += (tempo.abs().min(60.0) - self.e[3]) * 0.04;
        let v = self.e[3];
        let (tief, mitte) = (92.0 - 34.0 * schwer, 210.0 - 60.0 * schwer);
        let last = 0.34 + 0.66 * gas;
        for o in out.iter_mut() {
            self.ph[0] += f / SR * (1.0 + 0.006 * (self.w[0] - 0.5));
            if self.ph[0] >= 1.0 {
                self.ph[0] -= 1.0;
                self.n[0] += 1;
                self.e[0] = ZYL[(self.n[0] % 6) as usize] * last * self.z.z(0.94, 1.03);
                self.e[1] = 1.0;
            }
            let x = self.z.r();
            let puls = self.e[0] * (0.8 + 0.35 * x);
            self.e[0] *= ab;
            self.e[1] *= 0.994;
            let auspuff = 1.35 * self.r[0].band(puls, tief + 0.012 * n, 0.55) + 0.9 * self.r[1].band(puls, mitte + 0.055 * n + 130.0 * gas, 0.5);
            // (a diesel knocks; the intake's hiss with the throttle)
            let nagelt = self.e[1] * self.e[1] * self.r[2].band(x, 1900.0 - 500.0 * schwer, 0.5) * (0.05 + 0.13 * schwer);
            let saugt = self.r[3].band(x, 900.0 + 0.22 * n, 0.7) * (0.02 + 0.10 * gas) * (n / 4000.0).min(1.3);
            // (the tyres: a rush that grows with the speed)
            let g = (v / 26.0).min(1.5);
            self.ph[2] += (x - self.ph[2]) * (0.10 + 0.0035 * v).min(0.4);
            *o = (1.5 * auspuff + nagelt + saugt + 0.42 * g * g.min(1.0) * self.ph[2]) as f32;
        }
    }

    /// solid wheels over stones: a rumble that follows the bumps, the body rattles
    fn rollen(&mut self, out: &mut [f32; BLOCK], grund: Grund) {
        let v = self.a;
        let (weit, rau, hell) = match grund {
            Grund::Pflaster => (0.13, 1.0, 620.0),
            Grund::Platten => (0.6, 0.35, 420.0),
            Grund::Kies => (0.05, 0.8, 1900.0),
            Grund::Gras => (0.4, 0.3, 300.0),
            Grund::Holz => (0.2, 0.9, 340.0),
        };
        let g = (v / 9.0).min(1.3) * rau;
        for o in out.iter_mut() {
            self.ph[0] += v / weit / SR;
            if self.ph[0] >= 1.0 {
                self.ph[0] -= self.ph[0] as i64 as f64;
                self.e[0] = self.z.z(0.3, 1.0);
                if self.z.z(0.0, 1.0) < 0.06 {
                    self.e[1] = self.z.z(0.3, 1.0);
                }
            }
            self.e[0] *= 0.9992;
            self.e[1] *= 0.9975;
            let x = self.z.r();
            let tief = self.r[0].tief(x, 95.0 + 9.0 * v, 0.9) * (0.45 + 0.9 * self.e[0]);
            let stein = self.r[1].band(x, hell, 0.8) * self.e[0] * 0.55;
            let klapper = self.r[2].band(x * self.e[1], 1250.0, 0.12) * 0.7;
            *o = (g * (1.9 * tief + stein + klapper)) as f32;
        }
    }

    /// iron on iron: the rumble, the joints of the rails under two axles, the motors' gears sing
    fn bahn(&mut self, out: &mut [f32; BLOCK]) {
        let v = self.a;
        let last = self.b;
        let g = (v / 7.0).min(1.4);
        let f = 46.0 * v + 18.0;
        for o in out.iter_mut() {
            let x = self.z.r();
            // joints every 12 m, the axles 1.8 m apart
            self.ph[0] += v / SR;
            let d = self.ph[0];
            if self.n[0] == 0 && d >= 10.2 {
                self.n[0] = 1;
                self.e[0] = 1.0;
            }
            if d >= 12.0 {
                self.ph[0] -= 12.0;
                self.n[0] = 0;
                self.e[0] = 0.85;
            }
            self.e[0] *= 0.9986;
            let roll = 1.5 * self.r[0].tief(x, 130.0 + 8.0 * v, 0.8) + 0.35 * self.r[1].band(x, 820.0, 0.7) * (0.6 + 0.6 * self.w[0]);
            let s = self.e[0] * self.e[0];
            let stoss = 1.3 * self.r[2].band(x * s, 260.0, 0.3) + 0.8 * self.r[3].band(x * s, 1150.0, 0.25);
            self.ph[1] += f / SR;
            self.ph[1] -= self.ph[1] as i64 as f64;
            let p = self.ph[1];
            let heulen = (0.035 + 0.12 * last) * (v / 3.0).min(1.0) * (sinus(p) + 0.55 * sinus(2.0 * p) + 0.3 * sinus(3.0 * p) + 0.2 * sinus(5.0 * p));
            *o = (g * roll + g.min(1.0) * stoss + heulen) as f32;
        }
    }

    /// a walk has four beats a stride, a trot two pairs; the wheels' iron tyres grind over the stones
    fn gespann(&mut self, bank: &Bank, out: &mut [f32; BLOCK]) {
        let v = self.a;
        let trab = v > 2.4;
        let schritt = if trab { 2.5 } else { 1.65 };
        let schlaege: [f64; 4] = if trab { [0.0, 0.035, 0.5, 0.535] } else { [0.0, 0.27, 0.5, 0.77] };
        let vorher = self.ph[0];
        let zu = v / schritt * BLOCK as f64 / SR;
        let jetzt = vorher + zu;
        if v > 0.15 {
            for (i, s) in schlaege.iter().enumerate() {
                // (its beat lies in this block, in this stride or the next)
                for s in [*s, *s + 1.0] {
                    if s >= vorher && s < jetzt {
                        let ab = ((s - vorher) / zu * BLOCK as f64) as usize;
                        let (var, h, g) = (self.z.roh() % 6, self.z.z(0.93, 1.07) * if i & 1 == 0 { 1.0 } else { 0.94 }, self.z.z(0.26, 0.46));
                        self.schlag.schlage(Ton::Huf, var, h, g, ab.min(BLOCK - 1));
                    }
                }
            }
        }
        self.ph[0] = if jetzt >= 1.0 { jetzt - 1.0 } else { jetzt };
        let g = (v / 3.0).min(1.3);
        for o in out.iter_mut() {
            self.ph[1] += v / 0.12 / SR;
            if self.ph[1] >= 1.0 {
                self.ph[1] -= self.ph[1] as i64 as f64;
                self.e[0] = self.z.z(0.2, 1.0);
            }
            self.e[0] *= 0.9988;
            let x = self.z.r();
            let eisen = self.r[0].band(x, 760.0, 0.8) * self.e[0] * 0.42 + self.r[1].tief(x, 150.0, 0.8) * (0.3 + 0.6 * self.e[0]) * 0.8;
            // (the body creaks as the road sways it)
            let k = self.w[0] - 0.5;
            let knarr = self.r[2].band(x * k * k, 540.0, 0.06) * 0.5;
            *o = (g * (eisen + knarr)) as f32;
        }
        self.schlag.block(bank, out);
    }

    /// up to five voices one could almost follow, the others a murmur behind them
    fn gemurmel(&mut self, out: &mut [f32; BLOCK], leute: u32) {
        let n = (leute as usize).min(5);
        for i in 0..5 {
            if i >= n {
                self.reden[i] = None;
                continue;
            }
            if self.reden[i].is_none() {
                let frau = self.z.z(0.0, 1.0) < 0.5;
                let grund = if frau { self.z.z(175.0, 235.0) } else { self.z.z(92.0, 138.0) };
                let warten = self.z.z(0.0, 1.5 * SR) as i32;
                self.reden[i] = Some(Sprecher { band: Stimmband::neu(), grund, groesse: if frau { 1.15 } else { self.z.z(0.94, 1.04) }, f0: grund, f: [500.0, 1500.0], l: 0.0, soll: (grund, [500.0, 1500.0], 0.0), bis: warten, rede: 0 });
            }
        }
        let g = 1.7 / physics::math::sqrt(n.max(1) as f64);
        for s in self.reden.iter_mut().flatten() {
            s.bis -= BLOCK as i32;
            if s.bis <= 0 {
                if s.rede <= 0 {
                    // a pause, then a sentence of some syllables
                    s.rede = self.z.z(4.0, 17.0) as i32;
                    s.bis = self.z.z(0.35 * SR, 2.6 * SR) as i32;
                    s.soll.2 = 0.0;
                } else {
                    s.rede -= 1;
                    s.bis = self.z.z(0.07 * SR, 0.2 * SR) as i32;
                    let v = VOKALE[(self.z.roh() % 7) as usize];
                    // (the melody falls towards the end of a sentence)
                    let fall = 0.86 + 0.026 * s.rede.min(8) as f64;
                    // (every few syllables a consonant shuts the mouth)
                    let laut = if self.z.z(0.0, 1.0) < 0.22 { 0.12 } else { self.z.z(0.55, 1.0) };
                    s.soll = (s.grund * fall * self.z.z(0.92, 1.14), [v.0 * s.groesse, v.1 * s.groesse], laut);
                }
            }
            s.f0 += (s.soll.0 - s.f0) * 0.035;
            for k in 0..2 {
                s.f[k] += (s.soll.1[k] - s.f[k]) * 0.045;
            }
            let l0 = s.l;
            s.l += (s.soll.2 - s.l) * 0.06;
            for (i, o) in out.iter_mut().enumerate() {
                let l = l0 + (s.l - l0) * (i + 1) as f64 / BLOCK as f64;
                let y = s.band.probe(s.f0, s.f, self.z.r());
                *o += (g * l * y) as f32;
            }
        }
        // the many behind them: noise in the band of speech, its level wandering at the pace of syllables
        let viele = ((leute as f64 - 3.0) / 14.0).clamp(0.0, 1.0);
        if viele > 0.0 {
            for o in out.iter_mut() {
                self.ph[0] += 1.0;
                if self.ph[0] >= 0.11 * SR {
                    self.ph[0] = self.z.z(0.0, 0.05 * SR);
                    self.e[0] = self.z.z(0.25, 1.0);
                    self.e[1] = self.z.z(380.0, 720.0);
                }
                self.e[2] += (self.e[0] - self.e[2]) * 0.0009;
                self.e[3] += (self.e[1] - self.e[3]) * 0.0009;
                let x = self.z.r();
                let y = self.r[0].band(x, self.e[3].max(200.0), 0.3) + 0.4 * self.r[1].band(x, 1500.0, 0.35);
                *o += (viele * self.e[2] * y * 0.9) as f32;
            }
        }
    }

    /// wind in roofs and trees: two bands that wander, gusts
    fn wind(&mut self, out: &mut [f32; BLOCK]) {
        let s = self.a;
        let boe = 0.35 + 0.65 * self.w[0] * self.w[0];
        let (f0, f1) = (150.0 + 260.0 * self.w[0] * s, 420.0 + 620.0 * self.w[1] * s);
        for o in out.iter_mut() {
            let x = self.z.r();
            // (a first low pass takes the hiss off)
            self.e[0] += (x - self.e[0]) * 0.22;
            let y = 1.5 * self.r[0].band(self.e[0], f0, 0.55) + 0.75 * self.r[1].band(self.e[0], f1, 0.35) + 0.5 * self.r[2].tief(self.e[0], 110.0, 0.9);
            *o = (s * boe * 1.7 * y) as f32;
        }
    }

    /// moving water: noise whose bands wander, and bubbles (a short tone that rises as a bubble closes)
    fn wasser(&mut self, out: &mut [f32; BLOCK], w: Wasser) {
        let (tief, hell, gt, gh, rate, b0, b1, bg) = match w {
            Wasser::Fluss => (420.0, 1300.0, 0.95, 0.4, 5.0, 320.0, 900.0, 0.17),
            Wasser::Brunnen => (900.0, 2900.0, 0.24, 0.55, 34.0, 700.0, 2600.0, 0.15),
            Wasser::Wehr => (700.0, 2100.0, 1.1, 0.75, 7.0, 260.0, 700.0, 0.12),
        };
        let (a, b) = (0.75 + 0.5 * self.w[0], 0.6 + 0.8 * self.w[1]);
        for o in out.iter_mut() {
            let x = self.z.r();
            let y = gt * a * self.r[0].tief(x, tief * (0.85 + 0.3 * self.w[1]), 0.9) + gh * b * self.r[1].band(x, hell, 0.9);
            // two bubbles may sound at once
            let mut blase = 0.0;
            for k in 0..2 {
                if self.e[k] < 0.004 && self.z.z(0.0, 1.0) < rate / (2.0 * SR) {
                    self.e[k] = self.z.z(0.3, 1.0);
                    self.e[k + 2] = self.z.z(b0, b1);
                    self.ph[k] = 0.0;
                }
                if self.e[k] >= 0.004 {
                    self.ph[k] += self.e[k + 2] / SR;
                    self.ph[k] -= self.ph[k] as i64 as f64;
                    self.e[k + 2] *= 1.0 + 7.0 / SR;
                    blase += self.e[k] * sinus(self.ph[k]);
                    self.e[k] *= 1.0 - if matches!(w, Wasser::Brunnen) { 95.0 } else { 42.0 } / SR;
                }
            }
            *o = (0.42 * (y + bg * blase * 2.0)) as f32;
        }
    }

    /// the wheel: its boards slap into the water by turns, the axle groans once a round
    fn muehlrad(&mut self, out: &mut [f32; BLOCK]) {
        for o in out.iter_mut() {
            self.ph[0] += 1.35 / SR;
            if self.ph[0] >= 1.0 {
                self.ph[0] -= 1.0;
                self.n[0] += 1;
                self.e[0] = self.z.z(0.7, 1.0);
                if self.n[0] % 9 == 0 {
                    self.e[1] = 1.0;
                }
            }
            self.e[0] *= 0.99985;
            self.e[1] *= 0.99996;
            let x = self.z.r();
            let s = self.e[0] * self.e[0];
            let patsch = 0.8 * self.r[0].tief(x, 300.0 + 1500.0 * s, 0.8) * (0.14 + s) + 0.22 * self.r[1].band(x, 2600.0, 0.8) * (0.1 + 0.7 * s);
            self.ph[1] += 27.0 / SR;
            let stoss = if self.ph[1] >= 1.0 {
                self.ph[1] -= 1.0;
                1.0
            } else {
                0.0
            };
            let aechz = self.r[2].band(stoss * 30.0 * self.e[1], 196.0, 0.05) + 0.5 * self.r[3].band(stoss * 30.0 * self.e[1], 410.0, 0.05);
            *o = (1.3 * patsch + 0.4 * aechz) as f32;
        }
    }

    /// tick, tock, to the sample
    fn uhr(&mut self, bank: &Bank, out: &mut [f32; BLOCK], groesse: u8) {
        let t = match groesse {
            0 => Ton::TickKlein,
            1 => Ton::TickMittel,
            _ => Ton::TickGross,
        };
        if self.neu {
            // (each clock at a beat of its own)
            self.n[0] = self.z.z(0.0, self.a * SR) as i64;
        }
        // (n[0]: samples until the next)
        if self.n[0] < BLOCK as i64 {
            let ab = self.n[0].max(0) as usize;
            self.n[1] += 1;
            let g = 0.5 * self.z.z(0.94, 1.0);
            self.schlag.schlage(t, (self.n[1] & 1) as u32, 1.0, g, ab);
            // (no clock stands quite level: the tock comes a little late)
            let hinkt = if self.n[1] & 1 == 0 { 0.012 } else { -0.012 };
            self.n[0] += (self.a * (1.0 + hinkt) * SR) as i64;
        }
        self.n[0] -= BLOCK as i64;
        self.schlag.block(bank, out);
    }

    /// four beats of steam a turn of the wheels, its hiss, the train behind it
    fn lok(&mut self, out: &mut [f32; BLOCK]) {
        let (v, dampf) = (self.a, self.b);
        for o in out.iter_mut() {
            self.ph[0] += v / 1.15 / SR;
            if self.ph[0] >= 1.0 {
                self.ph[0] -= 1.0;
                self.n[0] += 1;
                self.e[0] = if self.n[0] & 3 == 0 { 1.0 } else { self.z.z(0.65, 0.85) };
            }
            self.e[0] *= 1.0 - (9.0 + 2.2 * v) / SR;
            let x = self.z.r();
            let puff = self.e[0] * (0.95 * self.r[0].band(x, 430.0, 0.8) + 1.3 * self.r[1].tief(x, 170.0, 0.8));
            let zisch = dampf * 0.3 * self.r[2].band(x, 5200.0, 1.2) * (0.75 + 0.5 * self.w[0]);
            let zug = (v / 14.0).min(1.0) * 0.6 * self.r[3].tief(x, 120.0, 0.9);
            *o = ((0.35 + 0.65 * dampf.max(0.25)) * puff + zisch + zug) as f32;
        }
    }

    fn spieluhr(&mut self, bank: &Bank, out: &mut [f32; BLOCK]) {
        // (an eighth lasts 0.21 s)
        let zu = self.a * BLOCK as f64 / (0.21 * SR);
        let (von, bis) = (self.ph[2], self.ph[2] + zu);
        if zu > 1e-6 {
            for &(t, h) in &WEISE {
                for t in [t as f64, t as f64 + WEISE_LANG] {
                    if t >= von && t < bis {
                        let ab = ((t - von) / zu * BLOCK as f64) as usize;
                        let g = if h < 0 { 0.2 } else { 0.3 } * self.z.z(0.9, 1.0);
                        self.schlag.schlage(Ton::Zunge, 0, halbton(h), g, ab.min(BLOCK - 1));
                    }
                }
            }
        }
        self.ph[2] = if bis >= WEISE_LANG { bis - WEISE_LANG } else { bis };
        // the drum's train and the fan that brakes it
        for o in out.iter_mut() {
            let x = self.z.r();
            *o = (0.012 * self.a.min(1.0) * self.r[0].band(x, 2300.0, 0.5)) as f32;
        }
        self.schlag.block(bank, out);
    }

    /// a toy's spring lets go: teeth against teeth, quick and bright, the fan hums
    fn spielwerk(&mut self, out: &mut [f32; BLOCK]) {
        let v = self.a;
        let g = sanft(v * 2.0);
        for o in out.iter_mut() {
            self.ph[0] += 96.0 * v / SR * (1.0 + 0.06 * (self.w[0] - 0.5));
            if self.ph[0] >= 1.0 {
                self.ph[0] -= 1.0;
                self.n[0] += 1;
                self.e[0] = if self.n[0] % 7 == 0 { 1.0 } else { self.z.z(0.5, 0.8) };
            }
            self.e[0] *= 0.988;
            let x = self.z.r();
            let zahn = self.r[0].band(x * self.e[0], 1900.0, 0.3) + 0.7 * self.r[1].band(x * self.e[0], 3600.0, 0.3) + 0.5 * self.r[2].band(self.e[0], 620.0, 0.2);
            self.ph[1] += 210.0 * v / SR;
            self.ph[1] -= self.ph[1] as i64 as f64;
            *o = (g * (1.5 * zahn + 0.012 * sinus(self.ph[1]))) as f32;
        }
    }
}
