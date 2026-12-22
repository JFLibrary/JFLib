// nebel -- (Munster, smoke 2026-12-22) the smoke that hides: what the launchers' and the soldier's smoke grenades leave, and the column over a
// burning wreck.  The crews' eyes, the missiles' seekers and the picture take the same cloud from here: what the player cannot see through,
// nobody sees through
//
//   Nebelwolke   where a grenade's pieces burn on the ground, since when, how the ground slopes there
//   staerke      how much smoke comes off them at a moment: unevenly, so the cloud tears open downwind of a weak one
//   Saeule       a wreck's column: where it burns, since when, how large
//   Nebelbild    the clouds of a tick as balls (Ballen) that go with the wind as the picture's puffs do; `dichte`: how much smoke lies between
//                two places (an optical depth), `verdeckt`: too much to see through
//   Wirbel       what stirs it: the air under a rotor, a vehicle that drives through; Wirbelfeld keeps them while the air calms down
//
// The way of the smoke is render3d's (smoke.rs place: a drag towards the wind, more wind higher up, gusts that travel with it), in the same
// closed form with the same numbers, so that a cloud's balls lie where its puffs are.  The numbers of Effect::Wall and Effect::Pyre that count
// for it stand in Fahne::NEBEL and Fahne::saeule; `game2 --test nebel` holds both against each other, the picture against `dichte`.

use alloc::vec::Vec;
use core::f64::consts::TAU;

use physics::math::{clamp, sin, sincos, sqrt};
use physics::{Iso, Vec3};

use crate::bauart::Bauart;
use crate::panzer::{Ende, Untergang};
use crate::spiel::DT;

/// the wind over the training area near the ground (m/s, towards +x and +z), how much more of it a metre higher up (a share), how restless it is
/// (render3d's Gusts)
pub const WIND: [f64; 2] = [3.2, 1.6];
pub const STEIGT: f64 = 0.03;
pub const BOEEN: f64 = 1.0;

/// a grenade's pieces burn so long (s), the smoke of the last of them is gone after so long
pub const BRENNT: f64 = 18.0;
pub const DAUER: f64 = BRENNT + LEBEN;

/// how large the picture draws a grenade's smoke (Effect::Wall)
pub const GROSS: f64 = 1.5;
/// and how high above the ground it comes out
pub const QUELLE: f64 = 2.4;
/// so long after its birth the last of it is gone (s)
pub const LEBEN: f64 = 11.8;
/// a ball of the rule stands for the smoke of so many seconds
const SCHRITT: f64 = 1.25;
/// the smoke of a ball as an optical depth times its radius squared at the moment it is densest
const MENGE: f64 = 49.0;

/// how smoke goes: its drag, its share of the wind, how fast it rises in the end and at first (m/s), how high over its source it is born, how long
/// it lives, how wide it is at first, by how much and how fast it widens
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fahne {
    pub zug: f64,
    pub anteil: f64,
    pub auftrieb: f64,
    pub anfangs: f64,
    pub hoch: f64,
    pub leben: f64,
    pub breit: [f64; 3],
}

impl Fahne {
    /// Effect::Wall at the size GROSS, run QUELLE above the ground.  (How wide, how dense: fitted to 4800 lines of sight in the picture, t_nebel.rs --werte)
    pub const NEBEL: Fahne = Fahne { zug: 0.55, anteil: 0.9, auftrieb: 0.36, anfangs: 1.31, hoch: 3.2, leben: LEBEN, breit: [5.1, 12.1, 0.10] };

    /// Effect::Pyre at a size: lengths by the size, speeds and times by its root
    pub fn saeule(gross: f64) -> Fahne {
        let w = sqrt(gross);
        let leben = 17.0 * w;
        Fahne { zug: 0.26, anteil: 1.0, auftrieb: 1.615, anfangs: 5.55 * w, hoch: 0.25 * gross, leben, breit: [1.3 * gross, 8.6 * gross, 5.8 / leben] }
    }

    fn breite(&self, alt: f64) -> f64 {
        self.breit[0] + self.breit[1] * (1.0 - exp(-self.breit[2] * alt))
    }
}

/// from this optical depth on nobody sees through (a seventh of the light behind it comes through; in the picture still less)
pub const ZU: f64 = 1.9;

/// where a smoke grenade's pieces burn on the ground
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nebelwolke {
    pub ort: Vec3,
    /// since when (s)
    pub seit: f64,
    /// how the ground slopes there along x and z (None: not looked at yet)
    pub hang: Option<[f64; 2]>,
}

impl Nebelwolke {
    pub fn neu(ort: Vec3) -> Nebelwolke {
        Nebelwolke { ort, seit: 0.0, hang: None }
    }
}

/// a salvo of a vehicle's smoke launchers (the tube's mouth, its turn to the left, its rise): out of which mouth, towards where (rad).  With
/// tubes on both sides it closes the front: eight clouds evenly over what they reach, up to 45 degrees to each side
pub fn salve(rohre: &[(Vec3, f64, f64)]) -> Vec<(Vec3, f64)> {
    const WEIT: f64 = 45.0 * core::f64::consts::PI / 180.0;
    let n = rohre.len();
    let (von, bis) = rohre.iter().fold((0.0f64, 0.0f64), |a, r| (a.0.min(r.1), a.1.max(r.1)));
    let vorn = von < 0.0 && bis > 0.0 && n >= 4;
    let viele = if vorn { 8 } else { n.min(8) };
    let mut v: Vec<(Vec3, f64)> = (0..viele).map(|i| rohre[i * n / viele]).map(|r| (r.0, r.1)).collect();
    if vorn {
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (von, bis) = (von.max(-WEIT), bis.min(WEIT));
        for (i, x) in v.iter_mut().enumerate() {
            x.1 = von + (bis - von) * i as f64 / (viele - 1) as f64;
        }
    }
    v
}

/// how much smoke comes off a grenade's pieces so long after its burst, against the middle (0: none any more): a burst, then unevenly, each cloud in
/// its own way and for its own time (two thirds of BRENNT to all of it), so that a wall tears open here while it still stands there
pub fn staerke(ort: Vec3, seit: f64) -> f64 {
    if !(0.0..BRENNT).contains(&seit) {
        return 0.0;
    }
    // (the place in tenths of a metre: the same number wherever it is worked out)
    let mut h = (ort.x * 10.0) as i64 as u64 ^ ((ort.z * 10.0) as i64 as u64).rotate_left(29);
    let mut zahl = || {
        h = (h ^ (h >> 31)).wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x1234_5678_9ABC_DEF1);
        ((h >> 40) as f64) / (1u64 << 24) as f64
    };
    let (a, b, lang) = (zahl(), zahl(), 4.6 + 2.2 * zahl());
    let brennt = BRENNT * (0.64 + 0.36 * zahl());
    // (the longer it burns the more unevenly)
    let reisst = clamp((seit - 4.0) / 4.0, 0.0, 1.0);
    let uneben = clamp(1.0 + (0.50 + 0.70 * reisst) * sin(TAU * (seit / lang + a)) + 0.32 * sin(TAU * (seit / (0.43 * lang) + b)), 0.0, 1.8);
    // (all of it at first: the wall is there at once; at the end it burns down)
    let k = clamp((seit - 1.2) / 1.8, 0.0, 1.0);
    (2.2 * (1.0 - k) + uneben * k) * clamp((brennt - seit) / 2.5, 0.0, 1.0)
}

/// a wreck's column of smoke
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saeule {
    /// where it comes out
    pub ort: Vec3,
    /// since when it burns (s)
    pub seit: f64,
    pub gross: f64,
}

/// how much smoke comes off a burning wreck so long after its end, against the most of it: it burns out within a minute and a half, its smoke stands
/// longer
pub fn saeule_stark(seit: f64) -> f64 {
    clamp(1.0 - (seit - 60.0) / 170.0, 0.0, 1.0)
}

/// how large a vehicle's column is, where it comes out of its wreck (without its turret: out of the hull)
fn saeule_gross(b: &Bauart) -> f64 {
    clamp(0.4 * sqrt(b.halb.x * b.halb.z), 0.55, 1.15)
}

fn brandherd(b: &Bauart, l: &Iso, ohne_turm: bool) -> Vec3 {
    let [x, z] = b.kuppel;
    l.transform_point(if ohne_turm { Vec3::new(0.0, b.dach - 0.3, b.turm_z) } else { Vec3::new(0.5 * x, b.kuppel_y - 0.2, b.turm_z + 0.5 * z) })
}

/// the column over a vehicle that burns out (None: it does not, it is still coming down, all of its smoke is gone)
pub fn saeule(b: &Bauart, l: &Iso, ende: Option<&Untergang>) -> Option<Saeule> {
    let e = ende.filter(|e| e.ende == Ende::Ausgebrannt && (e.wrack || b.luft.is_none()) && e.seit < 260.0)?;
    Some(Saeule { ort: brandherd(b, l, e.turm_ab.is_some()), seit: e.seit, gross: saeule_gross(b) })
}

/// a ball of smoke: its middle, its radius, the optical depth through its middle
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ballen {
    pub ort: Vec3,
    pub r: f64,
    pub dicht: f64,
    /// a column's: denser in its middle, thinner towards its rim
    pub kern: bool,
}

/// the clouds of a tick
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nebelbild {
    pub ballen: Vec<Ballen>,
    /// per cloud a ball round all of its balls (its middle, its radius) and up to which of them they are its own
    wolken: Vec<(Vec3, f64, usize)>,
}

/// e^x for x <= 0, by arithmetic alone (the same on every platform)
fn exp(x: f64) -> f64 {
    let x = x.max(-40.0) / 64.0;
    let mut s = 1.0 + x * (1.0 + x * (0.5 + x * (1.0 / 6.0 + x * (1.0 / 24.0 + x * (1.0 / 120.0 + x / 720.0)))));
    for _ in 0..6 {
        s *= s;
    }
    s
}

/// the next whole number below
fn ganz(x: f64) -> f64 {
    let i = x as i64 as f64;
    if i > x { i - 1.0 } else { i }
}

/// how far the gusts have carried what goes with a wind of 1 m/s until a moment of the clock (m): along the wind, across it (render3d's
/// smoke::gusts: how often in 2^32 microseconds, which share of the wind, where they begin)
pub fn boeen(t: f64) -> [f64; 2] {
    const RUNDE: f64 = 4294.967296;
    let welle = |v: [(f64, f64, f64); 3]| v.iter().map(|&(n, anteil, wo)| {
        let u = n * (t / RUNDE);
        anteil * RUNDE / (TAU * n) * sin(TAU * (u - ganz(u)) + wo)
    }).sum::<f64>();
    [welle([(204.0, 0.20, 0.0), (380.0, 0.15, 1.9), (704.0, 0.10, 4.1)]), welle([(253.0, 0.20, 0.7), (494.0, 0.15, 3.0), (877.0, 0.09, 5.2)])]
}

/// so much later than at the origin the gusts come to a place (s; render3d's smoke::gust_delay)
pub fn verzug(o: Vec3) -> f64 {
    let [x, z] = WIND;
    (o.x * x + o.z * z + 0.6 * (o.z * x - o.x * z)) / (x * x + z * z)
}

/// where the smoke is that left a place so long ago.  `uhr`: the clock now (s)
pub fn zieht(f: &Fahne, o: Vec3, alt: f64, uhr: f64) -> Vec3 {
    let t = uhr - verzug(o);
    zieht_bis(f, o, alt, t, boeen(t))
}

/// `t`: the gusts' moment at o now, `bis`: how far they have carried what there is
fn zieht_bis(f: &Fahne, o: Vec3, alt: f64, t: f64, bis: [f64; 2]) -> Vec3 {
    let (e, w) = (exp(-f.zug * alt), [WIND[0] * f.anteil, WIND[1] * f.anteil]);
    let u = (1.0 - e) / f.zug;
    let b = (f.anfangs - f.auftrieb) / f.zug;
    let hoch = f.auftrieb * alt + b * (1.0 - e);
    // (the wind grows with the height it has risen: a closed form of its own)
    let mehr = STEIGT * (f.auftrieb * (0.5 * alt * alt - alt / f.zug + u / f.zug) + b * (alt - 2.0 * u + alt * e));
    let weit = alt - u + mehr.max(0.0);
    let von = boeen(t - alt);
    let (l, q) = (weit + BOEEN * (1.0 - e) * (bis[0] - von[0]), BOEEN * (1.0 - e) * (bis[1] - von[1]));
    o + Vec3::new(w[0] * l - w[1] * q, hoch, w[1] * l + w[0] * q)
}

/// the ages (as a share of its life) at which a column's balls lie: close together where it is thin and fast
const ALTER: [f64; 12] = [0.012, 0.035, 0.065, 0.10, 0.145, 0.20, 0.27, 0.35, 0.45, 0.57, 0.72, 0.88];
/// how dense a column's ball is at first (an optical depth)
const SAEULE_DICHT: f64 = 1.52;

impl Nebelbild {
    /// the clouds at a moment of the clock (s), among what stirs them
    pub fn neu(nebel: &[Nebelwolke], saeulen: &[Saeule], uhr: f64, wirbel: &[Wirbel]) -> Nebelbild {
        let mut b = Nebelbild::default();
        for w in nebel {
            let (erster, f) = (b.ballen.len(), Fahne::NEBEL);
            let hang = w.hang.unwrap_or([0.0; 2]);
            let quelle = w.ort + Vec3::new(0.0, f.hoch, 0.0);
            let t = uhr - verzug(quelle);
            let bis_jetzt = boeen(t);
            let n = (BRENNT / SCHRITT + 0.999) as usize;
            for k in 0..n {
                // (the smoke of the seconds from k to k + 1; of those that are not over yet what has come)
                let (von, bis) = (k as f64 * SCHRITT, ((k + 1) as f64 * SCHRITT).min(w.seit));
                if bis <= von {
                    break;
                }
                let als = 0.5 * (von + bis);
                let alt = w.seit - als;
                if alt >= f.leben {
                    continue;
                }
                let r = f.breite(alt);
                let dicht = MENGE * staerke(w.ort, als) * (bis - von) / SCHRITT * bleibt(alt, f.leben) / (r * r);
                let mut o = getrieben(zieht_bis(&f, quelle, alt, t, bis_jetzt), wirbel);
                // (it lies on the ground)
                let unten = w.ort.y + hang[0] * (o.x - w.ort.x) + hang[1] * (o.z - w.ort.z) + 0.46 * r;
                o.y = o.y.max(unten);
                b.ballen.push(Ballen { ort: o, r, dicht, kern: false });
            }
            b.fertig(erster);
        }
        for w in saeulen {
            // (its source lasts: a ball for each age, wherever the wind has carried what is so old now)
            let (erster, f) = (b.ballen.len(), Fahne::saeule(w.gross));
            let quelle = w.ort + Vec3::new(0.0, f.hoch, 0.0);
            let t = uhr - verzug(quelle);
            let bis_jetzt = boeen(t);
            for a in ALTER {
                let alt = a * f.leben;
                if alt < w.seit {
                    let dicht = SAEULE_DICHT * saeule_stark(w.seit - alt) * bleibt(alt, f.leben);
                    let o = getrieben(zieht_bis(&f, quelle, alt, t, bis_jetzt), wirbel);
                    b.ballen.push(Ballen { ort: o, r: f.breite(alt), dicht, kern: true });
                }
            }
            b.fertig(erster);
        }
        b
    }

    /// a cloud's balls are there
    fn fertig(&mut self, erster: usize) {
        if self.ballen.len() > erster {
            let eigene = &self.ballen[erster..];
            let mitte = eigene.iter().fold(Vec3::ZERO, |s, x| s + x.ort) * (1.0 / eigene.len() as f64);
            let r = eigene.iter().map(|x| (x.ort - mitte).length() + x.r).fold(0.0, f64::max);
            self.wolken.push((mitte, r, self.ballen.len()));
        }
    }

    /// how much smoke lies between two places: the optical depth
    pub fn dichte(&self, a: Vec3, b: Vec3) -> f64 {
        let w = b - a;
        let lang = w.length();
        if lang < 1e-6 {
            return 0.0;
        }
        let d = w * (1.0 / lang);
        // (how near the line comes to a ball: along it from a, off it squared)
        let nah = |m: Vec3| {
            let v = m - a;
            let s = v.dot(d);
            (s, v.dot(v) - s * s)
        };
        let (mut summe, mut erster) = (0.0, 0);
        for &(m, r, bis) in &self.wolken {
            let (s, q2) = nah(m);
            if q2 < r * r && s > -r && s < lang + r {
                for x in &self.ballen[erster..bis] {
                    let (s, q2) = nah(x.ort);
                    if q2 < x.r * x.r {
                        // (as much of the ball as lies between the two; towards its rim it is thinner)
                        let halb = sqrt(x.r * x.r - q2);
                        let drin = (s + halb).min(lang) - (s - halb).max(0.0);
                        if drin > 0.0 {
                            let dick = 1.0 - q2 / (x.r * x.r);
                            summe += x.dicht * if x.kern { dick * dick } else { dick } * drin / (2.0 * halb);
                        }
                    }
                }
            }
            erster = bis;
        }
        summe
    }

    /// nobody sees from one place to the other
    pub fn verdeckt(&self, a: Vec3, b: Vec3) -> bool {
        !self.ballen.is_empty() && self.dichte(a, b) >= ZU
    }

    /// a place is in the smoke or close to it
    pub fn nahe(&self, p: Vec3, rand: f64) -> bool {
        self.wolken.iter().any(|&(m, r, _)| (p - m).length() < r + rand)
    }
}

/// how much of the smoke is left after so long
fn bleibt(alt: f64, leben: f64) -> f64 {
    let g = clamp((alt / leben - 0.21) / 0.79, 0.0, 1.0);
    clamp(alt / 0.5, 0.0, 1.0) * (1.0 - g * g * (3.0 - 2.0 * g))
}

fn getrieben(o: Vec3, wirbel: &[Wirbel]) -> Vec3 {
    wirbel.iter().fold(o, |o, w| w.treibt(o))
}

// ---------------------------------------------------------------- what stirs it

/// the most of them at once (render3d's smoke::STIRS_MAX)
pub const WIRBEL: usize = 24;

/// air that something has set in motion: over its foot it drives the smoke apart (render3d's Stir)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wirbel {
    pub nr: u32,
    /// its foot on the ground, the hole's radius and height at its full strength
    pub ort: Vec3,
    pub r: f64,
    pub hoch: f64,
    /// how far it turns and lifts the smoke, how far it takes it along (x, z)
    pub dreh: f64,
    pub hub: f64,
    pub mit: [f64; 2],
    /// 0 .. 1
    pub stark: f64,
    /// whose it is while that one is near
    von: usize,
}

impl Wirbel {
    /// one at its full strength, half as high again as wide
    pub fn neu(ort: Vec3, r: f64) -> Wirbel {
        Wirbel { nr: 0, ort, r, hoch: 1.5 * r, dreh: 0.0, hub: 0.0, mit: [0.0; 2], stark: 1.0, von: usize::MAX }
    }

    /// between two ticks
    pub fn zwischen(a: &Wirbel, b: &Wirbel, k: f64) -> Wirbel {
        Wirbel { ort: a.ort.lerp(b.ort, k), stark: a.stark + (b.stark - a.stark) * k, ..*b }
    }

    /// where it drives what is at p (render3d's Stir::drives)
    pub fn treibt(&self, p: Vec3) -> Vec3 {
        let d = p - self.ort;
        let h = clamp(d.y / self.hoch, 0.0, 1.0);
        let r2 = self.r * self.r * self.stark * (1.0 - h * h) * (1.0 - h * h);
        let weit2 = d.x * d.x + d.z * d.z + 1e-6;
        let w = r2 / (weit2 + r2);
        if w < 1e-4 {
            return p;
        }
        let aus = sqrt(1.0 + r2 / weit2);
        let (si, co) = if self.dreh == 0.0 { (0.0, 1.0) } else { sincos(self.dreh * self.stark * w) };
        let k = self.stark * w;
        Vec3::new(self.ort.x + (d.x * co - d.z * si) * aus + self.mit[0] * k, p.y + self.hub * k, self.ort.z + (d.x * si + d.z * co) * aus + self.mit[1] * k)
    }
}

/// something that stirs the air in this tick: which vehicle, where on the ground, how far and how strongly it would in the end
#[derive(Clone, Copy, Debug)]
pub struct Ruehrt {
    pub wer: usize,
    pub ort: Vec3,
    pub r: f64,
    pub hoch: f64,
    pub dreh: f64,
    pub hub: f64,
    pub mit: [f64; 2],
    pub stark: f64,
}

impl Ruehrt {
    /// the air under a rotor of this radius so high above the ground (`ort`), turning that way: it runs off over the ground to twice as far
    pub fn rotor(wer: usize, ort: Vec3, ueber: f64, r: f64, sinn: f64, stark: f64) -> Ruehrt {
        Ruehrt { wer, ort, r: 2.0 * r, hoch: (ueber + 7.0).max(13.0), dreh: 0.6 * sinn, hub: 2.5, mit: [0.0; 2], stark }
    }

    /// a vehicle so wide that drives through
    pub fn fahrzeug(wer: usize, ort: Vec3, breit: f64, tempo: Vec3) -> Ruehrt {
        Ruehrt { wer, ort, r: 0.5 * breit + 3.6, hoch: 8.0, dreh: 0.0, hub: 0.9, mit: [0.35 * tempo.x, 0.35 * tempo.z], stark: clamp(tempo.length() / 7.0, 0.0, 1.0) }
    }
}

/// the stirred air of all of them: each lies where it was stirred, grows while its vehicle is there, goes off with the wind and calms down.  A
/// vehicle on its way leaves one after the other
#[derive(Clone, Debug, Default)]
pub struct Wirbelfeld {
    pub liste: Vec<Wirbel>,
    nr: u32,
}

/// how fast it grows, how fast it calms down (a second)
const WAECHST: f64 = 2.6;
const VERGEHT: f64 = 0.42;

impl Wirbelfeld {
    pub fn leeren(&mut self) {
        self.liste.clear();
    }

    pub fn tick(&mut self, ruehrt: &[Ruehrt]) {
        let flach = |a: Vec3, b: Vec3| sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z));
        for w in self.liste.iter_mut() {
            // (what is still under its vehicle stays there, else the wind takes it along)
            let soll = ruehrt.iter().filter(|q| q.wer == w.von).map(|q| q.stark * clamp(1.5 - flach(q.ort, w.ort) / w.r, 0.0, 1.0)).fold(0.0, f64::max);
            if soll > w.stark {
                w.stark = (w.stark + WAECHST * DT).min(soll);
            } else {
                w.stark += (soll - w.stark) * VERGEHT * DT / 0.6;
                w.stark = (w.stark - 0.03 * DT).max(soll.min(w.stark));
            }
            if soll <= 0.0 {
                w.ort += Vec3::new(WIND[0], 0.0, WIND[1]) * (0.8 * DT);
            }
        }
        self.liste.retain(|w| w.stark > 0.004 || ruehrt.iter().any(|q| q.wer == w.von && flach(q.ort, w.ort) < 0.9 * w.r));
        for q in ruehrt.iter().filter(|q| q.stark > 0.05) {
            if self.liste.len() < WIRBEL && !self.liste.iter().any(|w| w.von == q.wer && flach(q.ort, w.ort) < 0.9 * w.r) {
                self.nr += 1;
                self.liste.push(Wirbel { nr: self.nr, ort: q.ort, r: q.r, hoch: q.hoch, dreh: q.dreh, hub: q.hub, mit: q.mit, stark: 0.0, von: q.wer });
            }
        }
    }
}
