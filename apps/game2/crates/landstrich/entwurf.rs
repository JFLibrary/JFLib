//! From a seed to a ground plan: which land it is above all, what else lies in it, which rivers cross it.

use crate::flusslauf::{weit, P};
use crate::landschaft::{Baustein, Ende, Form, Gestein, Grundplan, Meer, Mulde, Plan, Wunsch};
use crate::math::{cos, sin};
use crate::noise::sqrt_fast;
use crate::rng::Rng;
use crate::{vom_platz, OST, RAND, X0, X1, Z0, Z1};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

const PI: f32 = core::f32::consts::PI;
const M: f32 = 44_000.0;

struct Zeichner<'a> {
    r: RefCell<&'a mut Rng>,
    n: u32,
    p: Plan,
}

fn einheit(a: f32) -> P {
    (cos(a), sin(a))
}

/// a place on the rim: x on the north (seite -1) or south edge
fn kante(x: f32, seite: f32) -> P {
    (x, if seite < 0.0 { Z0 - RAND } else { Z1 + RAND })
}

/// the plan of a seed.  Sixteen seeds in a row are sixteen lands
pub fn entwerfen(seed: u64, r: &mut Rng, salz: u32) -> Plan {
    let art = Grundplan::ALLE[((seed ^ (seed >> 32)) % 16) as usize];
    let mut ebenen = [[0.0f32; 5]; 2];
    for e in &mut ebenen {
        let a = PI * 0.5 + r.range_f32(-0.9, 0.9);
        *e = [r.range_f32(4300.0, 5600.0), r.range_f32(1900.0, 8500.0), cos(a), sin(a), r.range_f32(1.0, 1.9)];
    }
    let p = Plan { art, neben: Vec::new(), salz, grund: [30.0, 0.0, 0.0, 14.0], huegel: [r.range_f32(55.0, 150.0), r.range_f32(-0.22, 0.12)], steine: Vec::new(), fluesse: Vec::new(), meer: None, kegel: Vec::new(), maare: Vec::new(), mulden: Vec::new(), ebenen, stauseen: 0, teiche: 0 };
    let mut z = Zeichner { r: RefCell::new(r), n: 0, p };
    z.zeichnen();
    z.p
}

impl Zeichner<'_> {
    fn w(&self, a: f32, b: f32) -> f32 {
        self.r.borrow_mut().range_f32(a, b)
    }

    fn ja(&self, p: f32) -> bool {
        self.r.borrow_mut().chance(p)
    }

    fn vz(&self) -> f32 {
        if self.ja(0.5) { 1.0 } else { -1.0 }
    }

    /// a .. b, both of them too
    fn zahl(&self, a: usize, b: usize) -> usize {
        a + (self.r.borrow_mut().next_u64() % (b - a + 1) as u64) as usize
    }

    #[allow(clippy::too_many_arguments)]
    fn stein(&mut self, art: Form, x: f32, z: f32, winkel: f32, l: f32, b: f32, hoch: f32, p: [f32; 4], gestein: Gestein) {
        self.n += 1;
        self.p.steine.push(Baustein { art, x, z, hin: einheit(winkel), l, b, hoch, p, salz: self.p.salz.wrapping_add(self.n.wrapping_mul(0x9E37_79B1)), gestein });
    }

    fn fels(&self) -> Gestein {
        [Gestein::Granit, Gestein::Schiefer, Gestein::Sandstein, Gestein::Kalk][self.zahl(0, 3)]
    }

    fn fluss(&mut self, von: P, ueber: Vec<P>, nach: Ende, halb: [f32; 2], spiel: f32, alter: f32, aue: f32) -> usize {
        self.p.fluesse.push(Wunsch { von, ueber, nach, halb, spiel, alter, aue, gefaelle: [0.00025, 0.004], kies: 0.0, platz: None, kanal: false });
        self.p.fluesse.len() - 1
    }

    /// from edge to edge through the middle third
    fn quer(&mut self, halb: [f32; 2], spiel: f32, alter: f32, aue: f32, ueber: Vec<P>) -> usize {
        let s = self.vz();
        let (a, b) = (self.w(16_000.0, 72_000.0), self.w(16_000.0, 72_000.0));
        self.fluss(kante(a, s), ueber, Ende::Ort(kante(b, -s)), halb, spiel, alter, aue)
    }

    /// something more, off the main thing: what makes two regions of one kind differ
    fn zutat(&mut self, f: Form, x: f32, z: f32) {
        self.p.neben.push(f);
        let a = self.w(0.0, 2.0 * PI);
        let g = self.fels();
        match f {
            Form::Massiv => { let (l, b, h, p) = (self.w(6500.0, 11_000.0), self.w(4200.0, 7000.0), self.w(260.0, 620.0), [self.w(-0.4, 0.4), self.w(0.0, 0.8), self.w(0.2, 1.0), 0.0]); self.stein(f, x, z, a, l, b, h, p, g) }
            Form::Kaemme => { let (l, b, h, je) = (self.w(10_000.0, 17_000.0), self.w(5000.0, 8500.0), self.w(190.0, 360.0), self.w(2300.0, 3800.0)); self.stein(f, x, z, a, l, b, h, [je, 0.0, 0.0, 0.0], g) }
            Form::Stufe => { let (l, h, t, k) = (self.w(15_000.0, 24_000.0), self.w(90.0, 190.0), self.w(9000.0, 15_000.0), self.w(0.7, 1.1)); self.stein(f, x, z, a, l, l, h, [t, k, 0.6, 0.0], Gestein::Kalk) }
            Form::Schild => {
                let (k, m) = (self.zahl(4, 12), self.zahl(0, 4));
                self.kegel(x, z, 9000.0, k);
                self.maare(x, z, 9000.0, m);
            }
            Form::Kuppen => {
                let (l, b, h) = (self.w(9000.0, 15_000.0), self.w(6500.0, 11_000.0), self.w(9.0, 17.0));
                self.stein(f, x, z, a, l, b, h, [0.0; 4], Gestein::Geschiebe);
                let n = self.zahl(1, 4);
                self.rinnen(x, z, l, b, a, a, n);
            }
            Form::Tafel => { let (l, b, h, p) = (self.w(6500.0, 11_000.0), self.w(5000.0, 8000.0), self.w(120.0, 240.0), [self.w(520.0, 900.0), self.w(0.15, 0.6), 0.0, 0.0]); self.stein(f, x, z, a, l, b, h, p, Gestein::Sandstein) }
            Form::Rumpf => { let (l, b, h, p) = (self.w(9000.0, 15_000.0), self.w(7000.0, 11_000.0), self.w(140.0, 300.0), [if self.ja(0.4) { 1.0 } else { 0.0 }, self.w(-2.6, -1.7), 0.0, 0.0]); self.stein(f, x, z, a, l, b, h, p, if p[0] > 0.5 { Gestein::Kalk } else { Gestein::Schiefer }) }
            Form::Huegel => { let (l, b, h, p) = (self.w(9000.0, 17_000.0), self.w(7000.0, 12_000.0), self.w(60.0, 150.0), [self.w(1800.0, 3400.0), self.w(0.0, 0.8), 0.0, 0.0]); self.stein(f, x, z, a, l, b, h, p, Gestein::Loess) }
            Form::Moor => { let (l, b) = (self.w(4000.0, 9000.0), self.w(2500.0, 5200.0)); self.stein(f, x, z, a, l, b, 0.0, [0.0; 4], Gestein::Torf);
                // (dark pools in it)
                for _ in 0..self.zahl(2, 6) {
                    let (u, v, r) = (self.w(-0.6, 0.6) * l, self.w(-0.6, 0.6) * b, self.w(110.0, 330.0));
                    let (c, si) = einheit(a);
                    self.mulde(x + c * u - si * v, z + si * u + c * v, self.w(0.0, PI), r, r * self.w(0.6, 0.95), 3.2);
                }
            }
            Form::Duenen => { let (l, b, h) = (self.w(7000.0, 14_000.0), self.w(4500.0, 8000.0), self.w(9.0, 18.0)); self.stein(f, x, z, a, l, b, h, [0.0; 4], Gestein::Sand) }
            Form::Loess => { let (l, b, h) = (self.w(12_000.0, 20_000.0), self.w(9000.0, 14_000.0), self.w(8.0, 25.0)); self.stein(f, x, z, a, l, b, h, [0.0; 4], Gestein::Loess) }
            Form::Ruecken => { let (l, b, h) = (self.w(9000.0, 18_000.0), self.w(2500.0, 4200.0), self.w(150.0, 320.0)); self.stein(f, x, z, a, l, b, h, [0.0; 4], g) }
            Form::Senke => { let (l, b, h) = (self.w(8000.0, 14_000.0), self.w(5000.0, 9000.0), self.w(20.0, 50.0)); self.stein(f, x, z, a, l, b, h, [0.0; 4], g) }
            Form::Graben | Form::Alpen | Form::Bogen | Form::Sander | Form::Ring => {}
        }
    }

    /// young volcanoes round a place
    fn kegel(&mut self, x: f32, z: f32, weite: f32, zahl: usize) {
        let ziel = self.p.kegel.len() + zahl;
        for _ in 0..zahl * 8 {
            if self.p.kegel.len() >= ziel {
                break;
            }
            let (a, d, r) = (self.w(0.0, 2.0 * PI), weite * sqrt_fast(self.w(0.0, 1.0)), self.w(480.0, 1500.0));
            let (kx, kz) = (x + d * cos(a), z + 0.8 * d * sin(a));
            if vom_platz(kx, kz) < 9500.0 || self.p.kegel.iter().any(|k| weit((k[0], k[1]), (kx, kz)) < 1.05 * (k[2] + r)) || !(X0..X1).contains(&kx) || !(Z0..Z1).contains(&kz) {
                continue;
            }
            let k = [kx, kz, r, r * self.w(0.17, 0.36), self.w(0.0, 1.0)];
            self.p.kegel.push(k);
        }
    }

    fn maare(&mut self, x: f32, z: f32, weite: f32, zahl: usize) {
        let ziel = self.p.maare.len() + zahl;
        for _ in 0..zahl * 12 {
            if self.p.maare.len() >= ziel {
                break;
            }
            let (kx, kz, r) = (x + self.w(-weite, weite), z + self.w(-weite, weite), self.w(210.0, 560.0));
            let nah = |k: P, w: f32| weit(k, (kx, kz)) < w;
            if vom_platz(kx, kz) < 9000.0 || self.p.kegel.iter().any(|k| nah((k[0], k[1]), k[2] + r + 200.0)) || self.p.maare.iter().any(|k| nah((k[0], k[1]), 2.4 * (k[2] + r))) || !(X0..X1).contains(&kx) || !(Z0..Z1).contains(&kz) {
                continue;
            }
            self.p.maare.push([kx, kz, r, 24.0 + 0.09 * r]);
        }
    }

    /// a hollow of the ice, if it lies free
    #[allow(clippy::too_many_arguments)]
    fn mulde(&mut self, x: f32, z: f32, a: f32, l: f32, b: f32, tief: f32) -> bool {
        if vom_platz(x, z) < 8000.0 + l || !(X0 + 0.6 * l..X1 - 0.6 * l).contains(&x) || !(Z0 + 0.6 * l..Z1 - 0.6 * l).contains(&z) {
            return false;
        }
        if self.p.mulden.iter().any(|m| weit((m.x, m.z), (x, z)) < 0.62 * (m.l + l) + 0.5 * (m.b + b) + 300.0) {
            return false;
        }
        self.n += 1;
        self.p.mulden.push(Mulde { x, z, hin: einheit(a), l, b, tief, salz: self.p.salz.wrapping_add(self.n.wrapping_mul(0x85EB_CA77)) });
        true
    }

    /// long narrow lakes side by side, the water under the ice cut them; now and then a broad one
    #[allow(clippy::too_many_arguments)]
    fn rinnen(&mut self, x: f32, z: f32, l: f32, b: f32, lage: f32, a: f32, zahl: usize) {
        let (c, s) = einheit(lage);
        let mut da = 0;
        for _ in 0..zahl * 14 {
            if da >= zahl {
                break;
            }
            let (u, v) = (self.w(-l, l), self.w(-b, b));
            let (px, pz) = (x + c * u - s * v, z + s * u + c * v);
            let breit = self.ja(0.3);
            let (hl, hb) = if breit { (self.w(1200.0, 3400.0), self.w(0.45, 0.85)) } else { (self.w(900.0, 3800.0), self.w(0.09, 0.2)) };
            let (w, t) = (a + self.w(-0.35, 0.35) + if self.ja(0.15) { 0.5 * PI } else { 0.0 }, self.w(9.0, 26.0));
            da += usize::from(self.mulde(px, pz, w, hl, hl * hb, t));
        }
    }

    /// free ground for one more thing: far from the airfields and from what is there already
    fn platz(&self, r: f32) -> P {
        let mut best = (f32::MIN, (M, 0.0));
        for _ in 0..60 {
            let p = (self.w(X0 + 3000.0, X1 - 3000.0), self.w(Z0 + 2000.0, Z1 - 2000.0));
            let mut d = (vom_platz(p.0, p.1) - 9000.0 - 0.7 * r).min(9000.0);
            if d < 0.0 || self.p.meer.is_some_and(|m| m.seite * p.1 > m.z - 9000.0) {
                continue;
            }
            for s in self.p.steine.iter().filter(|s| !s.weit()) {
                d = d.min(weit(p, (s.x, s.z)) - 0.8 * sqrt_fast(s.l * s.b) - 0.8 * r);
            }
            for s in self.p.steine.iter().filter(|s| s.art == Form::Alpen) {
                d = d.min(-((p.1 - s.z) * s.hin.0 - (p.0 - s.x) * s.hin.1) - r);
            }
            let v = d + self.w(0.0, 6000.0);
            if v > best.0 {
                best = (v, p);
            }
        }
        best.1
    }

    fn zutaten(&mut self, zahl: usize, aus: &[Form]) {
        let mut da = aus.to_vec();
        for _ in 0..zahl {
            if da.is_empty() {
                break;
            }
            let i = self.zahl(0, da.len() - 1);
            let f = da.remove(i);
            let p = self.platz(8000.0);
            self.zutat(f, p.0, p.1);
        }
    }

    fn zeichnen(&mut self) {
        let mx = M + self.w(-7000.0, 7000.0);
        let mz = self.w(-9000.0, 9000.0);
        let a = self.w(-0.6, 0.6);
        let fels = self.fels();
        let kipp = |z: &Self, v: f32| [z.w(-v, v), z.w(-v, v)];
        match self.p.art {
            Grundplan::Kaemme => {
                let k = kipp(self, 0.7);
                self.p.grund = [self.w(30.0, 120.0), k[0], k[1], self.w(10.0, 30.0)];
                let laengs = self.ja(0.55);
                let w = if laengs { a } else { 0.5 * PI + 0.8 * a };
                let (l, b) = if laengs { (self.w(24_000.0, 32_000.0), self.w(10_000.0, 16_000.0)) } else { (self.w(24_000.0, 30_000.0), self.w(14_000.0, 23_000.0)) };
                let (h, je) = (self.w(270.0, 560.0), self.w(2700.0, 5400.0));
                self.stein(Form::Kaemme, mx, mz, w, l, b, h, [je, 0.0, 0.0, 0.0], fels);
                let (hb, d) = (self.w(26.0, 60.0), self.w(-6000.0, 6000.0));
                let i = self.quer([0.7 * hb, hb], self.halb_spiel(5.0), 0.8, 13.0 * hb, vec![(mx + d, mz)]);
                self.p.fluesse[i].gefaelle = [0.0004, 0.004];
                if self.ja(0.6) {
                    let (s, x) = (self.vz(), self.w(18_000.0, 70_000.0));
                    self.fluss(kante(x, s), vec![], Ende::Fluss(i), [12.0, 20.0], 5.0, 0.8, 380.0);
                }
                let n = self.zahl(1, 3);
                self.zutaten(n, &[Form::Loess, Form::Huegel, Form::Moor, Form::Massiv, Form::Schild, Form::Tafel]);
                (self.p.stauseen, self.p.teiche) = (self.zahl(1, 3), self.zahl(3, 8));
            }
            Grundplan::Massiv => {
                let k = kipp(self, 0.9);
                self.p.grund = [self.w(20.0, 110.0), k[0], k[1], self.w(14.0, 34.0)];
                let (l, b, h) = (self.w(15_000.0, 22_000.0), self.w(10_500.0, 15_500.0), self.w(680.0, 1250.0));
                let p = [self.w(-0.4, 0.4), self.w(0.1, 0.9), self.w(0.3, 1.0), 0.0];
                let w = self.w(0.0, PI);
                let stein = if fels == Gestein::Kalk { Gestein::Granit } else { fels };
                match self.zahl(0, 3) {
                    0 | 1 => self.stein(Form::Massiv, mx, mz, w, l, b, h, p, stein),
                    2 => {
                        // (two of them, a gate between)
                        let t = self.vz() * self.w(4000.0, 11_000.0);
                        self.stein(Form::Massiv, self.w(25_000.0, 31_000.0), t, w, 0.68 * l, 0.72 * b, 0.9 * h, p, stein);
                        self.stein(Form::Massiv, self.w(57_000.0, 64_000.0), -t, w + self.w(0.5, 2.5), 0.72 * l, 0.68 * b, 0.75 * h, [-p[0], p[2], p[1], 0.0], Gestein::Schiefer);
                    }
                    _ => {
                        // (a long range across the land)
                        let a = self.vz() * self.w(0.25, 0.75);
                        self.stein(Form::Massiv, mx, mz * 0.5, a, 33_000.0, 0.55 * b, 0.85 * h, [p[0] * 1.5, p[1], p[2], 0.0], stein);
                    }
                }
                if self.ja(0.7) {
                    let (hb, s, seite) = (self.w(24.0, 55.0), self.vz(), self.vz());
                    let x = mx + seite * (l + 7000.0);
                    let x = x.clamp(13_000.0, 75_000.0);
                    self.fluss(kante(x, s), vec![], Ende::Ort(kante(x + self.w(-6000.0, 6000.0), -s)), [0.7 * hb, hb], 6.0, 0.9, 16.0 * hb);
                }
                let n = self.zahl(1, 3);
                self.zutaten(n, &[Form::Loess, Form::Huegel, Form::Ruecken, Form::Rumpf, Form::Stufe, Form::Moor, Form::Schild]);
                (self.p.stauseen, self.p.teiche) = (self.zahl(3, 7), self.zahl(3, 9));
            }
            Grundplan::Stufenland => {
                let s = self.vz();
                self.p.grund = [self.w(20.0, 70.0), self.w(-0.4, 0.4), 0.0, self.w(12.0, 24.0)];
                let (h, t, zack) = (self.w(170.0, 340.0), self.w(22_000.0, 34_000.0), self.w(0.9, 1.35));
                let w = 0.8 * a + if s < 0.0 { PI } else { 0.0 };
                self.stein(Form::Stufe, M, -s * self.w(-2000.0, 6000.0), w, 60_000.0, 60_000.0, h, [t, zack, 0.75, 0.0], Gestein::Kalk);
                let mut weg = 0.0;
                for _ in 0..self.zahl(1, 2) {
                    weg += self.w(9000.0, 13_000.0);
                    let (h2, t2, z2) = (self.w(55.0, 120.0), self.w(9000.0, 13_000.0), self.w(0.7, 1.2));
                    let (c, si) = einheit(w);
                    let z0 = self.p.steine[0].z;
                    self.stein(Form::Stufe, M + si * weg, z0 - c * weg, w + self.w(-0.12, 0.12), 60_000.0, 60_000.0, h2, [t2, z2, 0.2, 0.0], Gestein::Sandstein);
                }
                let (hb, d) = (self.w(24.0, 50.0), self.w(5000.0, 8000.0));
                let (c, si) = einheit(w);
                let von = kante(self.w(12_000.0, 34_000.0), -s);
                let nach = kante(self.w(54_000.0, 76_000.0), -s);
                let (von, nach) = if self.ja(0.5) { (von, nach) } else { (nach, von) };
                self.fluss(von, vec![(M + si * d, self.p.steine[0].z - c * d)], Ende::Ort(nach), [0.6 * hb, hb], 6.0, 1.0, 17.0 * hb);
                if self.ja(0.5) {
                    let x = self.w(24_000.0, 64_000.0);
                    self.fluss(kante(x, s), vec![], Ende::Fluss(0), [11.0, 18.0], 4.0, 0.8, 260.0);
                }
                let n = self.zahl(0, 2);
                self.zutaten(n, &[Form::Loess, Form::Schild, Form::Huegel, Form::Moor]);
                (self.p.stauseen, self.p.teiche) = (self.zahl(0, 2), self.zahl(3, 8));
            }
            Grundplan::Graben => {
                let boden = self.w(-22.0, 12.0);
                self.p.grund = [self.w(40.0, 130.0), 0.0, 0.0, self.w(14.0, 30.0)];
                let w = 0.5 * PI + self.w(-0.55, 0.55);
                let (b, h, h2, t) = (self.w(6000.0, 10_500.0), self.w(420.0, 1000.0), self.w(380.0, 950.0), self.w(14_000.0, 23_000.0));
                let (s, hb0) = (self.vz(), self.w(60.0, 120.0));
                if self.ja(0.35) {
                    let (wl, bl) = (self.w(-0.10, 0.10), self.w(9000.0, 12_000.0));
                    self.stein(Form::Graben, M, self.w(-2500.0, 2500.0), wl, 80_000.0, bl, 0.9 * h, [0.9 * h2, 15_000.0, 14.0, 0.0], fels);
                    // (its river comes in through one side, follows the floor and breaks out through the other)
                    let (x1, x2) = (self.w(17_000.0, 30_000.0), self.w(58_000.0, 71_000.0));
                    let (x1, x2) = if self.ja(0.5) { (x1, x2) } else { (x2, x1) };
                    self.fluss(kante(x1, -s), vec![(x1, -s * 6000.0), (x2, s * 5000.0)], Ende::Ort(kante(x2, s)), [0.5 * hb0, 0.7 * hb0], 8.0, 1.6, 1500.0);
                    let n = self.zahl(0, 2);
                    self.zutaten(n, &[Form::Schild, Form::Moor, Form::Duenen]);
                    (self.p.stauseen, self.p.teiche) = (self.zahl(3, 7), self.zahl(2, 5));
                    self.platzfluesse();
                    return;
                }
                self.stein(Form::Graben, mx, 0.0, w, 60_000.0, b, h, [h2, t, boden, -0.35 * s], fels);
                let hb = hb0;
                let (c, si) = einheit(w);
                let e = |u: f32| (mx + c * u, (si * u).clamp(Z0 - RAND, Z1 + RAND));
                let u = 33_000.0 / si;
                self.fluss(e(-s * u), vec![(mx, 0.0)], Ende::Ort(e(s * u)), [0.85 * hb, hb], self.w(7.0, 10.0), self.w(1.3, 3.0), (24.0 * hb).min(0.45 * b));
                for _ in 0..self.zahl(1, 2) {
                    let (x, s2) = (mx + self.vz() * self.w(16_000.0, 26_000.0), self.vz());
                    self.fluss(kante(x.clamp(12_000.0, 76_000.0), s2), vec![], Ende::Fluss(0), [11.0, 19.0], 4.0, 0.8, 320.0);
                }
                if self.ja(0.6) {
                    let k = self.zahl(3, 9);
                    let d = self.w(-14_000.0, 14_000.0);
                    self.kegel(mx + 0.3 * b, d, 0.6 * b, k);
                    self.p.neben.push(Form::Schild);
                }
                (self.p.stauseen, self.p.teiche) = (self.zahl(2, 5), self.zahl(2, 6));
            }
            Grundplan::Vulkanland => {
                let k = kipp(self, 0.8);
                self.p.grund = [self.w(60.0, 170.0), k[0], k[1], self.w(20.0, 44.0)];
                let (l, b, h) = (self.w(14_000.0, 20_000.0), self.w(12_000.0, 17_000.0), self.w(480.0, 780.0));
                let w = self.w(0.0, PI);
                self.stein(Form::Schild, mx, mz, w, l, b, h, [0.0; 4], Gestein::Basalt);
                let (z1, m1) = (self.zahl(12, 26), self.zahl(6, 13));
                let p = self.platz(9000.0);
                self.kegel(p.0, p.1, 13_000.0, z1);
                self.maare(p.0, p.1, 13_000.0, m1);
                self.kegel(mx, mz, 9000.0, 4);
                if self.ja(0.8) {
                    let hb = self.w(20.0, 46.0);
                    self.quer([0.7 * hb, hb], 5.0, 0.9, 13.0 * hb, vec![]);
                }
                let n = self.zahl(1, 2);
                self.zutaten(n, &[Form::Huegel, Form::Rumpf, Form::Loess, Form::Tafel, Form::Ruecken]);
                (self.p.stauseen, self.p.teiche) = (self.zahl(1, 3), self.zahl(4, 9));
            }
            Grundplan::Hochgebirge => {
                let s = if self.ja(0.65) { 1.0 } else { -1.0 };
                self.p.grund = [self.w(70.0, 170.0), self.w(-0.5, 0.5), s * self.w(2.0, 5.0), self.w(16.0, 34.0)];
                let front = self.w(9500.0, 15_000.0);
                let w = 0.4 * a + if s < 0.0 { PI } else { 0.0 };
                let (h, vor) = (self.w(1250.0, 1800.0), self.w(4500.0, 9000.0));
                self.stein(Form::Alpen, M, s * front, w, 80_000.0, 80_000.0, h, [vor, 0.0, 0.0, 0.0], Gestein::Kalk);
                // ---- glaciers came out of its valleys: a tongue's basin, moraines round it
                let zahl = self.zahl(2, 4);
                let mut zungen = Vec::new();
                for k in 0..zahl {
                    let x = 12_000.0 + 64_000.0 * (k as f32 + self.w(0.25, 0.75)) / zahl as f32;
                    let (c, si) = einheit(w);
                    let zf = s * front + (x - M) * si / c;
                    let (r, mh) = (self.w(6500.0, 11_500.0), self.w(45.0, 90.0));
                    let zz = zf + s * 0.15 * r;
                    let n = self.zahl(2, 3) as f32;
                    self.stein(Form::Bogen, x, zz, -s * 0.5 * PI + self.w(-0.2, 0.2), r, self.w(700.0, 1300.0), mh, [n, 0.05, 8.0, 0.0], Gestein::Geschiebe);
                    let (l, b, t) = (self.w(0.38, 0.62) * r, self.w(900.0, 2300.0), self.w(45.0, 120.0));
                    if self.ja(0.85) {
                        self.mulde(x, zz - s * 0.32 * r, 0.5 * PI + self.w(-0.3, 0.3), l, b, t);
                    }
                    zungen.push(x);
                }
                self.p.neben.push(Form::Bogen);
                // ---- the river of the foreland, those that come out of the mountains
                let hb = self.w(45.0, 90.0);
                let (e1, e2) = (self.w(9000.0, 26_000.0), self.w(60_000.0, 78_000.0));
                let (e1, e2) = if self.ja(0.5) { (e1, e2) } else { (e2, e1) };
                let mitte = -s * self.w(8000.0, 14_000.0);
                self.fluss(kante(e1, -s), vec![(M, mitte)], Ende::Ort(kante(e2, -s)), [0.7 * hb, hb], 7.0, 1.0, 20.0 * hb);
                for _ in 0..self.zahl(1, 2) {
                    let mut x = self.w(14_000.0, 74_000.0);
                    for _ in 0..12 {
                        if zungen.iter().all(|z| (z - x).abs() > 6500.0) {
                            break;
                        }
                        x = self.w(14_000.0, 74_000.0);
                    }
                    let b = self.w(22.0, 40.0);
                    let i = self.fluss((x, s * (front + 1500.0)), vec![], Ende::Fluss(0), [0.5 * b, b], 4.0, 0.75, 16.0 * b);
                    self.p.fluesse[i].kies = 1.0;
                    self.p.fluesse[i].gefaelle = [0.0012, 0.012];
                }
                let n = self.zahl(0, 2);
                self.zutaten(n, &[Form::Moor, Form::Huegel, Form::Loess, Form::Schild]);
                (self.p.stauseen, self.p.teiche) = (self.zahl(2, 4), self.zahl(1, 4));
            }
            Grundplan::Seenplatte => {
                self.p.huegel = [self.w(20.0, 55.0), self.w(0.1, 0.35)];
                let s = self.vz();
                self.p.grund = [self.w(38.0, 70.0), self.w(-0.3, 0.3), -s * self.w(0.2, 0.7), self.w(10.0, 20.0)];
                // ---- the ice came from one side: moraines across the land, hummocks and lakes behind them, sand before them
                let (r, h, d) = (self.w(30_000.0, 48_000.0), self.w(55.0, 120.0), self.w(-3000.0, 12_000.0));
                let zm = -s * (r - d);
                let n = self.zahl(2, 4) as f32;
                self.stein(Form::Bogen, mx, zm, s * 0.5 * PI, r, self.w(1100.0, 1900.0), h, [n, 0.25, self.w(9.0, 16.0), 0.0], Gestein::Geschiebe);
                let kz = -s * 12_000.0;
                let hk = self.w(9.0, 17.0);
                self.stein(Form::Kuppen, mx, kz, 0.5 * a, 36_000.0, 15_000.0, hk, [0.0; 4], Gestein::Geschiebe);
                let z1 = self.zahl(22, 38);
                self.rinnen(mx, kz, 34_000.0, 13_000.0, 0.0, 0.5 * PI + 0.5 * a, z1);
                for _ in 0..self.zahl(2, 5) {
                    for _ in 0..12 {
                        let (x, z, l, b) = (self.w(14_000.0, 74_000.0), kz + self.w(-11_000.0, 12_000.0), self.w(3200.0, 6500.0), self.w(0.45, 0.8));
                        let (w, t) = (self.w(0.0, PI), self.w(9.0, 24.0));
                        if self.mulde(x, z, w, l, l * b, t) {
                            break;
                        }
                    }
                }
                if self.ja(0.6) {
                    let hb = self.w(16.0, 40.0);
                    let zq = s * self.w(14_000.0, 20_000.0);
                    self.fluss(kante(self.w(12_000.0, 30_000.0), s), vec![(M, zq)], Ende::Ort(kante(self.w(58_000.0, 76_000.0), s)), [0.7 * hb, hb], 7.0, 1.0, 1700.0);
                }
                let n = self.zahl(0, 2);
                self.zutaten(n, &[Form::Moor, Form::Duenen, Form::Moor]);
                self.p.teiche = self.zahl(0, 3);
            }
            Grundplan::Boerde => {
                self.p.huegel = [self.w(25.0, 60.0), self.w(0.05, 0.3)];
                let k = kipp(self, 0.5);
                self.p.grund = [self.w(15.0, 60.0), k[0], k[1], self.w(10.0, 22.0)];
                let (w, h) = (self.w(0.0, PI), self.w(10.0, 24.0));
                self.stein(Form::Loess, mx, mz, w, 46_000.0, 34_000.0, h, [0.0; 4], Gestein::Loess);
                if self.ja(0.7) {
                    let hb = self.w(16.0, 38.0);
                    self.quer([0.6 * hb, hb], 6.0, 1.1, 14.0 * hb, vec![]);
                }
                let n = self.zahl(2, 4);
                self.zutaten(n, &[Form::Ruecken, Form::Huegel, Form::Massiv, Form::Moor, Form::Senke, Form::Rumpf, Form::Duenen, Form::Kuppen]);
                self.p.teiche = self.zahl(1, 4);
            }
            Grundplan::Stromland => {
                self.p.huegel = [self.w(35.0, 90.0), self.w(0.0, 0.25)];
                self.p.grund = [self.w(4.0, 26.0), self.w(-0.3, 0.3), self.w(-0.3, 0.3), self.w(8.0, 20.0)];
                let hb = self.w(120.0, 240.0);
                let i = self.quer([0.8 * hb, hb], self.w(6.0, 9.0), self.w(1.9, 3.6), (24.0 * hb).min(5200.0), vec![(mx, mz)]);
                self.p.fluesse[i].gefaelle = [0.00012, 0.0006];
                let hb2 = self.w(26.0, 60.0);
                let (x, s) = (self.w(14_000.0, 74_000.0), self.vz());
                self.fluss(kante(x, s), vec![], Ende::Fluss(i), [0.7 * hb2, hb2], 8.0, self.w(1.4, 2.6), 22.0 * hb2);
                let n = self.zahl(2, 4);
                self.zutaten(n, &[Form::Duenen, Form::Moor, Form::Huegel, Form::Ruecken, Form::Rumpf, Form::Loess, Form::Massiv]);
                self.p.teiche = self.zahl(0, 3);
            }
            Grundplan::Kueste => {
                self.p.huegel = [self.w(30.0, 80.0), self.w(0.0, 0.25)];
                let s = if self.ja(0.65) { -1.0 } else { 1.0 };
                let kz = self.w(15_500.0, 22_000.0);
                self.p.meer = Some(Meer { seite: s, z: kz, y: 0.0, haff: if self.ja(0.5) { self.w(3200.0, 6200.0) } else { 0.0 }, buchten: self.w(0.45, 2.1), salz: self.p.salz ^ 0x5EA });
                self.p.grund = [self.w(14.0, 30.0), self.w(-0.2, 0.2), -s * self.w(0.2, 0.9), self.w(8.0, 18.0)];
                let hb = self.w(48.0, 130.0);
                let (x1, x2) = (self.w(16_000.0, 72_000.0), self.w(24_000.0, 64_000.0));
                let i = self.fluss(kante(x1, -s), vec![(x2, s * (kz - 6000.0))], Ende::Meer, [0.6 * hb, hb], 6.0, 1.1, (20.0 * hb).min(3200.0));
                self.p.fluesse[i].gefaelle = [0.0001, 0.0008];
                let n = self.zahl(2, 4);
                self.zutaten(n, &[Form::Moor, Form::Duenen, Form::Huegel, Form::Kuppen, Form::Ruecken, Form::Massiv, Form::Moor]);
                self.p.teiche = self.zahl(0, 2);
            }
            Grundplan::Heide => {
                self.p.huegel = [self.w(20.0, 50.0), self.w(0.1, 0.3)];
                let k = kipp(self, 0.35);
                self.p.grund = [self.w(18.0, 44.0), k[0], k[1], self.w(8.0, 16.0)];
                let s = self.vz();
                let (r, h) = (self.w(22_000.0, 38_000.0), self.w(50.0, 105.0));
                self.stein(Form::Bogen, mx, -s * (r - self.w(-4000.0, 8000.0)), s * 0.5 * PI, r, self.w(1500.0, 2600.0), h, [1.0, 0.45, 2.0, 0.0], Gestein::Sand);
                for f in [Form::Duenen, Form::Moor, Form::Moor, Form::Duenen, Form::Moor] {
                    let p = self.platz(5000.0);
                    self.zutat(f, p.0, p.1);
                }
                let hb = self.w(14.0, 34.0);
                self.quer([0.6 * hb, hb], 9.0, self.w(1.5, 2.8), 24.0 * hb, vec![]);
                if self.ja(0.5) {
                    self.zutaten(1, &[Form::Kuppen, Form::Huegel, Form::Loess]);
                }
                self.p.teiche = self.zahl(1, 4);
            }
            Grundplan::Sandstein => {
                let k = kipp(self, 0.8);
                self.p.grund = [self.w(50.0, 140.0), k[0], k[1], self.w(16.0, 34.0)];
                let (l, b, h, w) = (self.w(16_000.0, 24_000.0), self.w(10_000.0, 14_500.0), self.w(230.0, 420.0), self.w(0.0, PI));
                let p = [self.w(560.0, 1150.0), self.w(0.2, 0.75), 0.0, 0.0];
                self.stein(Form::Tafel, mx, mz, w, l, b, h, p, Gestein::Sandstein);
                let hb = self.w(28.0, 60.0);
                let i = self.quer([0.8 * hb, hb], 3.0, 0.7, 5.0 * hb, vec![(mx, mz)]);
                self.p.fluesse[i].gefaelle = [0.0003, 0.003];
                let z = self.zahl(3, 7);
                self.kegel(mx, mz, 1.3 * l, z);
                self.p.neben.push(Form::Schild);
                let n = self.zahl(1, 2);
                self.zutaten(n, &[Form::Massiv, Form::Ruecken, Form::Huegel, Form::Loess, Form::Rumpf]);
                (self.p.stauseen, self.p.teiche) = (self.zahl(1, 3), self.zahl(2, 7));
            }
            Grundplan::Karst => {
                let k = kipp(self, 0.8);
                self.p.grund = [self.w(40.0, 120.0), k[0], k[1], self.w(14.0, 30.0)];
                let (l, b, h, w) = (self.w(23_000.0, 32_000.0), self.w(13_000.0, 19_000.0), self.w(230.0, 430.0), self.w(-0.7, 0.7));
                self.stein(Form::Rumpf, mx, 0.6 * mz, w, l, b, h, [1.0, self.w(-1.9, -1.2), 0.0, 0.0], Gestein::Kalk);
                let hb = self.w(18.0, 40.0);
                let i = self.quer([0.8 * hb, hb], 5.0, 0.9, 7.0 * hb, vec![(mx, 0.6 * mz)]);
                self.p.fluesse[i].gefaelle = [0.0005, 0.004];
                let n = self.zahl(1, 3);
                self.zutaten(n, &[Form::Massiv, Form::Huegel, Form::Schild, Form::Loess, Form::Stufe, Form::Tafel]);
                self.p.teiche = self.zahl(0, 3);
            }
            Grundplan::Rumpfland => {
                let k = kipp(self, 0.6);
                self.p.grund = [self.w(30.0, 90.0), k[0], k[1], self.w(12.0, 26.0)];
                let (l, b, h, w) = (self.w(25_000.0, 33_000.0), self.w(16_000.0, 22_000.0), self.w(330.0, 520.0), self.w(-0.5, 0.5));
                self.stein(Form::Rumpf, mx, 0.5 * mz, w, l, b, h, [0.0, self.w(-1.5, -0.7), 0.0, 0.0], Gestein::Schiefer);
                let zahl = self.zahl(1, 3);
                let q = self.w(0.0, PI);
                for i in 0..zahl {
                    let (d, l2, b2, h2) = ((i as f32 - 0.5 * (zahl - 1) as f32) * 8500.0, self.w(9000.0, 17_000.0), self.w(2000.0, 3200.0), self.w(170.0, 320.0));
                    self.stein(Form::Ruecken, mx - sin(q) * d, 0.5 * mz + cos(q) * d, q + self.w(-0.1, 0.1), l2, b2, h2, [0.0; 4], Gestein::Granit);
                }
                self.p.neben.push(Form::Ruecken);
                let hb = self.w(50.0, 95.0);
                let i = self.quer([0.85 * hb, hb], 4.5, 1.0, 3.4 * hb, vec![(mx, 0.5 * mz)]);
                self.p.fluesse[i].gefaelle = [0.0003, 0.002];
                let hb2 = self.w(24.0, 44.0);
                let (x, s) = (self.w(14_000.0, 74_000.0), self.vz());
                let j = self.fluss(kante(x, s), vec![(0.5 * (x + mx), s * 9000.0)], Ende::Fluss(i), [0.8 * hb2, hb2], 9.0, 1.3, 4.0 * hb2);
                self.p.fluesse[j].gefaelle = [0.0004, 0.003];
                let n = self.zahl(0, 2);
                self.zutaten(n, &[Form::Schild, Form::Loess, Form::Huegel]);
                (self.p.stauseen, self.p.teiche) = (self.zahl(3, 7), self.zahl(3, 8));
            }
            Grundplan::Becken => {
                self.p.grund = [self.w(10.0, 60.0), self.w(-0.3, 0.3), self.w(-0.3, 0.3), self.w(8.0, 20.0)];
                let (l, b, h) = (self.w(24_000.0, 29_000.0), self.w(16_000.0, 21_000.0), self.w(480.0, 980.0));
                let tor = self.vz() * 0.5 * PI + self.w(-0.8, 0.8);
                let p = [self.w(0.24, 0.38), tor, self.w(0.80, 0.93), 0.0];
                self.stein(Form::Ring, M, 0.3 * mz, 0.0, l, b, h, p, fels);
                self.stein(Form::Loess, M, 0.3 * mz, 0.0, 0.66 * l, 0.66 * b, 12.0, [0.0; 4], Gestein::Loess);
                let c0 = (M, 0.3 * mz);
                let aus = (c0.0 + l * cos(tor), c0.1 + b * sin(tor));
                let hb = self.w(34.0, 70.0);
                let q = (c0.0 - 0.75 * l * cos(tor + 0.5), c0.1 - 0.75 * b * sin(tor + 0.5));
                let ende = kante((aus.0 + self.w(-5000.0, 5000.0)).clamp(14_000.0, 74_000.0), if sin(tor) > 0.0 { 1.0 } else { -1.0 });
                let i = self.fluss(q, vec![c0, aus], Ende::Ort(ende), [6.0, hb], 6.0, 1.0, 15.0 * hb);
                for k in 0..self.zahl(1, 3) {
                    let t = tor + [1.3, -1.35, 2.3][k] + self.w(-0.2, 0.2);
                    self.fluss((c0.0 + 0.8 * l * cos(t), c0.1 + 0.8 * b * sin(t)), vec![], Ende::Fluss(i), [4.0, 14.0], 5.0, 0.9, 420.0);
                }
                if self.ja(0.65) {
                    let (x, z, w, ml) = (c0.0 + self.w(-7000.0, 7000.0), c0.1 + self.w(-4000.0, 4000.0), self.w(0.0, PI), self.w(3500.0, 7500.0));
                    let (mb, t) = (self.w(0.3, 0.6) * ml, self.w(7.0, 18.0));
                    self.mulde(x, z, w, ml, mb, t);
                }
                let n = self.zahl(0, 2);
                self.zutaten(n, &[Form::Schild, Form::Tafel, Form::Huegel, Form::Moor]);
                (self.p.stauseen, self.p.teiche) = (self.zahl(2, 6), self.zahl(4, 9));
            }
            Grundplan::Huegelland => {
                let k = kipp(self, 0.9);
                self.p.grund = [self.w(30.0, 80.0), k[0], k[1], self.w(12.0, 26.0)];
                let (h, w, p) = (self.w(120.0, 230.0), self.w(0.0, PI), [self.w(2300.0, 5000.0), self.w(0.1, 0.95), 0.0, 0.0]);
                self.stein(Form::Huegel, mx, 0.4 * mz, w, 36_000.0, 26_000.0, h, p, if self.ja(0.6) { Gestein::Loess } else { Gestein::Ton });
                let (hb, s) = (self.w(16.0, 34.0), self.vz());
                for k in 0..self.zahl(1, 2) {
                    let x = 20_000.0 + 30_000.0 * k as f32 + self.w(0.0, 18_000.0);
                    let x2 = (x + self.w(-9000.0, 9000.0)).clamp(14_000.0, 74_000.0);
                    self.fluss(kante(x, -s), vec![], Ende::Ort(kante(x2, s)), [0.6 * hb, hb], 6.0, 1.0, 14.0 * hb);
                }
                let n = self.zahl(1, 2);
                self.zutaten(n, &[Form::Schild, Form::Ruecken, Form::Massiv, Form::Tafel, Form::Moor, Form::Rumpf]);
                (self.p.stauseen, self.p.teiche) = (self.zahl(0, 2), self.zahl(5, 11));
            }
        }
        self.platzfluesse();
        // ---- a canal through the lowland, from the region's edge to a river
        let oft = match self.p.art {
            Grundplan::Boerde | Grundplan::Heide => 0.7,
            Grundplan::Stromland | Grundplan::Kueste | Grundplan::Graben | Grundplan::Seenplatte => 0.5,
            Grundplan::Huegelland | Grundplan::Becken | Grundplan::Stufenland => 0.25,
            _ => 0.1,
        };
        if self.ja(oft) {
            let s = self.p.meer.map_or(self.vz(), |m| -m.seite);
            let (x, hb) = (self.w(14_000.0, 74_000.0), self.w(13.0, 21.0));
            let i = self.fluss(kante(x, s), vec![], Ende::Fluss(0), [hb, hb], 0.0, 0.0, hb + 20.0);
            self.p.fluesse[i].kanal = true;
        }
    }

    /// how far a river may swing: seldom less than half of what it could
    fn halb_spiel(&self, v: f32) -> f32 {
        v * self.w(0.6, 1.2)
    }

    /// the rivers past the airfields: they come from the north, leave to the south, and end where the land lets them
    fn platzfluesse(&mut self) {
        let haupt = self.p.fluesse.len();
        for k in 0..2 {
            let ox = if k == 0 { 0.0 } else { OST };
            let innen = if k == 0 { 1.0 } else { -1.0 };
            let nord = self.p.meer.is_some_and(|m| m.seite < 0.0);
            // ---- where it comes from: over the northern edge, or it rises on the way
            let von = if nord { (ox + innen * self.w(3000.0, 9000.0), -self.w(10_500.0, 13_500.0)) } else if self.ja(0.7) { kante(ox + innen * self.w(-2000.0, 13_000.0), -1.0) } else { (ox + innen * self.w(4000.0, 17_000.0), -self.w(15_000.0, 24_000.0)) };
            let quelle = von.1 > Z0;
            let nach = match self.p.meer {
                Some(_) if haupt > 0 && self.ja(0.5) => Ende::Fluss(0),
                Some(_) => Ende::Meer,
                None if haupt > 0 && self.ja(0.45) => Ende::Fluss(0),
                None => Ende::Ort(kante(ox + innen * self.w(-4000.0, 14_000.0), 1.0)),
            };
            let halb = [if quelle { 5.0 } else { self.w(8.0, 11.0) }, self.w(15.0, 24.0)];
            let (sp, al, aue) = (self.w(4.0, 9.0), self.w(0.7, 1.3), self.w(260.0, 700.0));
            let i = self.fluss(von, vec![], nach, halb, sp, al, aue);
            self.p.fluesse[i].platz = Some(k);
            self.p.fluesse[i].gefaelle = [0.00012, 0.006];
        }
    }
}
