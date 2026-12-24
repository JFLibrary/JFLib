//! From a seed to a ground plan: which land it is above all, what else lies in it, which rivers cross it.
//!
//! A land is made of several landscapes, each of a kind and with bounds of its own: ranges of 12 to 40 km with gates between them, single hills before
//! them, plateaus, hill country, plains of loess, heaths, bogs, groups of lakes.  It is also a field of play: two sides, west and east, each behind its own
//! barracks.  So many plans are drawn for a seed and judged (`urteil`): the one is taken whose two halves are worth most nearly the same, though they
//! never look alike.

use crate::flusslauf::{weit, P};
use crate::landschaft::{Baustein, Ende, Form, Gestein, Grundplan, Meer, Mulde, Plan, Raum, Raumart, Wunsch};
use crate::math::{cos, sin};
use crate::noise::sqrt_fast;
use crate::rng::Rng;
use crate::{tiefe, vom_platz, Werk, MITTE, OST, RAND, ROT, X0, X1, Z0, Z1};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

const PI: f32 = core::f32::consts::PI;
const M: f32 = MITTE;
/// so many plans are drawn for a seed
const ENTWUERFE: usize = 150;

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

/// so deep in a side's land (m before its barracks; `s`: -1 west, 1 east)
fn vor(s: f32, tief: f32) -> f32 {
    if s < 0.0 { tief } else { OST - tief }
}

/// the plan of a seed.  Sixteen seeds in a row are sixteen lands
pub fn entwerfen(seed: u64, r: &mut Rng, salz: u32, werk: &Werk) -> Plan {
    let art = Grundplan::ALLE[((seed ^ (seed >> 32)) % 16) as usize];
    let wurf = r.next_u64();
    let plaene = werk.alle(ENTWUERFE, &|n| {
        let mut r = Rng::new(wurf ^ (n as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let p = einer(art, &mut r, salz);
        (urteil(&p).wert, p)
    });
    // (the first of the best: the same on every machine)
    let mut wahl: Vec<(f32, usize)> = plaene.iter().enumerate().map(|(n, p)| (p.0, n)).collect();
    wahl.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    // ---- those few with their rivers: as much water to cross on the one side as on the other, as far to the city in the middle
    let mut best = (f32::MIN, wahl.first().map_or(0, |w| w.1));
    wahl.truncate(56);
    let werte = werk.alle(wahl.len(), &|i| {
        let (w, n) = wahl[i];
        let p = &plaene[n].1;
        let mut lang = [0.0f32; 2];
        // (each plan on a hand of its own)
        let eine = Werk { uhr: &|| 0, melde: &|_, _| {}, viele: &|n, f| (0..n).for_each(f), kisten: &|k| k.into_iter().for_each(|f| f()) };
        for f in crate::stroeme::fluesse(p, &eine).iter().filter(|f| !f.kanal) {
            for (i, q) in f.leit.windows(2).enumerate() {
                if tiefe(q[0].0) > 2500.0 && q[0].1.abs() < Z1 && (q[0].0 - M).abs() > 2500.0 {
                    lang[usize::from(q[0].0 > M)] += weit(q[0], q[1]) * (0.6 + 0.012 * f.leit_halb[i].min(60.0));
                }
            }
        }
        let ab = |a: f32, b: f32| 2.0 * (a - b).abs() / (a + b).max(1.0);
        let [strasse, bahn] = zur_mitte(p);
        w - 40.0 * ab(lang[0], lang[1]) - 70.0 * (ab(strasse[0], strasse[1]) - 0.02).max(0.0) - 70.0 * (ab(bahn[0], bahn[1]) - 0.02).max(0.0) - 0.5 * ((p.mitte.0 - M) / 1500.0) * ((p.mitte.0 - M) / 1500.0)
    });
    for (wert, w) in werte.into_iter().zip(&wahl) {
        if wert > best.0 {
            best = (wert, w.1);
        }
    }
    let mut plaene = plaene;
    plaene.swap_remove(best.1).1
}

/// how far it is from each main barracks to the great city's basin, round the mountains of the plan, by road and by rail (m): a net of 1.4 km, where the land
/// rises a metre costs more, in the mountains much more, for a train most
fn zur_mitte(p: &Plan) -> [[f32; 2]; 2] {
    const JE: f32 = 1400.0;
    let (nx, nz) = (((X1 - X0) / JE) as usize + 1, ((Z1 - Z0) / JE) as usize + 1);
    let ort = |k: usize| ((k % nx) as f32 * JE + X0, (k / nx) as f32 * JE + Z0);
    let kosten: Vec<[f32; 2]> = (0..nx * nz).map(|k| {
        let (x, z) = ort(k);
        // (hills between two of its nodes count too)
        let (mut hebt, mut berg) = (0.0f32, 0.0f32);
        for d in [(0.0, 0.0), (470.0, 230.0), (-230.0, 470.0), (-470.0, -230.0), (230.0, -470.0)] {
            let s = p.stelle(x + d.0, z + d.1);
            (hebt, berg) = (hebt + 0.2 * s.hebt, berg + 0.2 * s.berg);
        }
        if p.kueste(x, z) < 0.0 || crate::jenseits(x) { [60.0; 2] } else { [1.0 + (hebt / 90.0).min(3.5) + 3.0 * berg, 1.0 + (hebt / 32.0).min(9.0) + 7.0 * berg] }
    }).collect();
    let nr = |p: P| { let i = |v: f32, o: f32, n: usize| (((v - o) / JE + 0.5).max(0.0) as usize).min(n - 1); i(p.1, Z0, nz) * nx + i(p.0, X0, nx) };
    let ziel = nr(p.mitte);
    [0usize, 1].map(|art| [0.0f32, OST].map(|ox| {
        // (what the way there costs, how long it is)
        let mut d = vec![(f32::MAX, 0.0f32); nx * nz];
        let mut haufen = alloc::collections::BinaryHeap::new();
        let a = nr((ox, 2400.0));
        d[a] = (0.0, 0.0);
        haufen.push(core::cmp::Reverse((0u32, a)));
        while let Some(core::cmp::Reverse((w, k))) = haufen.pop() {
            if k == ziel {
                break;
            }
            if w > d[k].0.to_bits() {
                continue;
            }
            let (i, j) = ((k % nx) as i32, (k / nx) as i32);
            for (a, b) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))).filter(|q| *q != (0, 0)) {
                let (u, v) = (i + a, j + b);
                if u < 0 || v < 0 || u >= nx as i32 || v >= nz as i32 {
                    continue;
                }
                let n = v as usize * nx + u as usize;
                let l = JE * if a != 0 && b != 0 { 1.414 } else { 1.0 };
                let neu = d[k].0 + 0.5 * l * (kosten[k][art] + kosten[n][art]);
                if neu < d[n].0 {
                    d[n] = (neu, d[k].1 + l);
                    haufen.push(core::cmp::Reverse((neu.to_bits(), n)));
                }
            }
        }
        d[ziel].1
    }))
}

fn einer(art: Grundplan, r: &mut Rng, salz: u32) -> Plan {
    let mut ebenen = [[0.0f32; 5]; 2];
    for e in &mut ebenen {
        let a = PI * 0.5 + r.range_f32(-0.9, 0.9);
        *e = [r.range_f32(4300.0, 5600.0), r.range_f32(1900.0, 7000.0), cos(a), sin(a), r.range_f32(1.0, 1.7)];
    }
    // ---- where the great city will lie; the lesser bases: north and south of each main barracks, never as far on the one side as on the other
    let mitte = (M + r.range_f32(-3000.0, 3000.0), r.range_f32(-4300.0, 4300.0));
    let mut stuetzen = [(0.0, 0.0); 4];
    for (k, s) in stuetzen.iter_mut().enumerate() {
        let west = k < 2;
        let nord = k % 2 == 0;
        let t = r.range_f32(-150.0, 1500.0);
        *s = (if west { t } else { OST - t }, r.range_f32(15_500.0, 21_500.0) * if nord { -1.0 } else { 1.0 });
    }
    let p = Plan {
        art, neben: Vec::new(), salz, grund: [30.0, 0.0, 0.0, 14.0], raeume: Vec::new(), steine: Vec::new(), fluesse: Vec::new(), meer: None, kegel: Vec::new(), maare: Vec::new(),
        mulden: Vec::new(), ebenen, stauseen: 0, teiche: 0, mitte, stuetzen,
    };
    let mut z = Zeichner { r: RefCell::new(r), n: 0, p };
    z.zeichnen();
    z.p
}

/// what a plan is worth as a field of play
#[derive(Clone, Copy, Debug, Default)]
pub struct Urteil {
    pub wert: f32,
    /// west and east: the share of mountains, of hills, of poor wet ground, of level dry ground
    pub berg: [f32; 2],
    pub huegel: [f32; 2],
    pub nass: [f32; 2],
    pub eben: [f32; 2],
    /// how much of the land belongs to no landscape of its own, how many of these there are
    pub leer: f32,
    pub arten: usize,
}

/// how much the two halves of a plan differ in what counts, how much of it is nothing in particular
pub fn urteil(p: &Plan) -> Urteil {
    const JE: f32 = 1300.0;
    let mut n = [0.0f32; 2];
    let mut u = Urteil::default();
    let mut leer = 0.0;
    let mut arten = [0u32; 26];
    let mut je = vec![[0u32; 2]; p.steine.len()];
    let mut z = Z0 + 900.0;
    while z < Z1 {
        let mut x = ROT[0];
        while x < ROT[1] {
            let s = p.stelle(x, z);
            let k = usize::from(x > M);
            n[k] += 1.0;
            let see = p.kueste(x, z) < 0.0;
            let hoch = s.hebt + 0.35 * s.kuppig;
            if see {
                u.nass[k] += 1.0;
            } else if s.berg > 0.30 {
                u.berg[k] += 1.0;
            } else if hoch > 46.0 {
                u.huegel[k] += 1.0;
            } else if s.moor > 0.4 || p.mulden.iter().any(|m| weit((m.x, m.z), (x, z)) < 0.8 * sqrt_fast(m.l * m.b)) {
                u.nass[k] += 1.0;
            } else {
                u.eben[k] += 1.0;
            }
            match p.naturraum(x, z) {
                Some(i) => { arten[p.steine[i].art as usize] += 1; je[i][k] += 1; }
                None if !see => {
                    leer += 1.0;
                    if let Some(r) = p.raum(x, z) {
                        arten[18 + r.art as usize] += 1;
                    }
                }
                None => {}
            }
            x += JE;
        }
        z += JE;
    }
    let alle = n[0] + n[1];
    for k in 0..2 {
        for v in [&mut u.berg, &mut u.huegel, &mut u.nass, &mut u.eben] {
            v[k] /= n[k].max(1.0);
        }
    }
    u.leer = leer / alle.max(1.0);
    u.arten = arten.iter().filter(|a| **a as f32 > 0.022 * alle).count();
    let ab = |v: [f32; 2]| (v[0] - v[1]).abs();
    let mitten = |v: [f32; 2]| 0.5 * (v[0] + v[1]);
    // (as unlike as an eye takes for alike: some hundredths)
    let quer = |v: f32, t: f32| (v / t) * (v / t);
    let mut w = -1.3 * quer(ab(u.berg), 0.030) - 0.6 * quer(ab(u.huegel), 0.06) - 0.8 * quer(ab(u.nass), 0.035) - 0.9 * quer(ab(u.eben), 0.05);
    // (each side needs ground for ten towns; mountains a share one sees, not all of it)
    for k in 0..2 {
        w -= 60.0 * (0.36 - u.eben[k]).max(0.0) + 40.0 * (u.berg[k] - 0.34).max(0.0);
    }
    w -= 60.0 * (berg_soll(p.art) - mitten(u.berg)).max(0.0);
    w -= 14.0 * (u.leer - 0.74).max(0.0) + 1.6 * (6.0 - u.arten as f32).max(0.0);
    // (one landscape alone never takes half of the land)
    for v in &je {
        w -= 30.0 * ((v[0] + v[1]) as f32 / alle.max(1.0) - 0.34).max(0.0);
    }
    u.wert = w;
    u
}

/// so much of a land of that kind is to be mountains at least
fn berg_soll(a: Grundplan) -> f32 {
    match a {
        Grundplan::Kaemme | Grundplan::Massiv | Grundplan::Hochgebirge | Grundplan::Rumpfland | Grundplan::Becken => 0.17,
        Grundplan::Graben | Grundplan::Vulkanland | Grundplan::Sandstein | Grundplan::Karst => 0.13,
        Grundplan::Stufenland | Grundplan::Huegelland => 0.10,
        Grundplan::Boerde | Grundplan::Stromland => 0.07,
        Grundplan::Kueste | Grundplan::Heide | Grundplan::Seenplatte => 0.04,
    }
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

    /// the land's main river: from edge to edge, through the great city's basin.  `schraeg`: how far it comes from one side and leaves on the other
    fn hauptfluss(&mut self, halb: [f32; 2], spiel: f32, alter: f32, aue: f32, schraeg: f32) -> usize {
        let s = self.vz();
        let q = self.vz() * schraeg;
        let (a, b) = (self.p.mitte.0 + q + self.w(-7000.0, 7000.0), self.p.mitte.0 - q + self.w(-7000.0, 7000.0));
        let m = self.p.mitte;
        let klemm = |x: f32| x.clamp(13_000.0, OST - 13_000.0);
        self.fluss(kante(klemm(a), s), vec![m], Ende::Ort(kante(klemm(b), -s)), halb, spiel, alter, aue)
    }

    /// a lesser river in the land of each side: one of them runs into the main river, the other too, or it finds its own way out
    fn nebenfluesse(&mut self, haupt: usize, halb: [f32; 2], aue: f32) {
        for s in [-1.0f32, 1.0] {
            let t = self.w(14_000.0, 32_000.0);
            // (none rises in the sea)
            let seite = self.p.meer.map_or(self.vz(), |m| -m.seite);
            let gleich = self.w(0.85, 1.15);
            let halb = [halb[0] * gleich, halb[1] * gleich];
            let x = vor(s, t);
            if self.ja(0.62) {
                let mitte = (vor(s, t + self.w(-3000.0, 9000.0)), seite * self.w(5000.0, 15_000.0));
                self.fluss(kante(x, seite), vec![mitte], Ende::Fluss(haupt), halb, self.w(4.0, 8.0), self.w(0.8, 1.6), aue);
            } else {
                let x2 = vor(s, (t + self.w(-9000.0, 9000.0)).clamp(11_000.0, 34_000.0));
                let nach = if self.p.meer.is_some() { Ende::Meer } else { Ende::Ort(kante(x2, -seite)) };
                self.fluss(kante(x, seite), vec![], nach, halb, self.w(4.0, 8.0), self.w(0.8, 1.6), aue);
            }
        }
    }

    /// a range: `m` its middle, `lang` from end to end; in parts with gates between them, each part a little beside the line of the one before; before it
    /// single hills
    #[allow(clippy::too_many_arguments)]
    fn zug(&mut self, art: Form, m: P, winkel: f32, lang: f32, breit: f32, hoch: f32, g: Gestein) {
        let mut u = -0.5 * lang;
        let mut quer = 0.0;
        let bogen = self.w(-0.45, 0.45);
        let steil = self.w(-0.4, 0.4);
        let mut n = 0;
        while u < 0.5 * lang - 4200.0 && n < 5 {
            let rest = 0.5 * lang - u;
            let teil = if rest < 17_000.0 { rest } else { self.w(10_000.0, 21_000.0).min(rest - 6000.0) };
            let w = winkel + bogen * (u + 0.5 * teil) / lang + self.w(-0.10, 0.10);
            let (c, s) = einheit(winkel);
            let mitte = u + 0.5 * teil;
            let p = (m.0 + c * mitte - s * quer, m.1 + s * mitte + c * quer);
            let (h, b) = (hoch * self.w(0.62, 1.12), breit * self.w(0.72, 1.18));
            let l = 0.5 * teil;
            match art {
                Form::Kaemme => { let je = self.w(1900.0, 3600.0); self.stein(art, p.0, p.1, w, l, b, h, [je, 0.0, 0.0, 0.0], g) }
                Form::Ruecken => self.stein(art, p.0, p.1, w + if steil < 0.0 { PI } else { 0.0 }, l, 0.62 * b, h, [0.0; 4], g),
                Form::Rumpf => { let hart = self.w(-1.6, -0.8); self.stein(art, p.0, p.1, w, 1.05 * l, 1.25 * b, 0.8 * h, [0.0, hart, 0.0, 0.0], g) }
                Form::Tafel => { let q = [self.w(520.0, 980.0), self.w(0.15, 0.65), 0.0, 0.0]; self.stein(art, p.0, p.1, w, l, b, h, q, Gestein::Sandstein) }
                _ => { let q = [steil, self.w(0.0, 0.7), self.w(0.35, 1.0), 0.0]; self.stein(Form::Massiv, p.0, p.1, w, 1.08 * l, b, h, q, g) }
            }
            u += teil + self.w(-600.0, 3600.0);
            quer += self.w(-0.55, 0.55) * breit;
            n += 1;
        }
        self.vorberge(m, winkel, lang, breit, hoch, g);
    }

    /// single hills before a range
    fn vorberge(&mut self, m: P, winkel: f32, lang: f32, breit: f32, hoch: f32, g: Gestein) {
        let (c, s) = einheit(winkel);
        for _ in 0..self.zahl(1, 3) {
            let (u, v) = (self.w(-0.55, 0.55) * lang, self.vz() * breit * self.w(1.5, 2.6));
            let (l, b, h) = (self.w(1300.0, 3000.0), self.w(900.0, 1900.0), (hoch * self.w(0.25, 0.55)).clamp(90.0, 380.0));
            let p = (m.0 + c * u - s * v, m.1 + s * u + c * v);
            if tiefe(p.0) > 6500.0 && p.1.abs() < Z1 {
                let w = winkel + self.w(-0.6, 0.6);
                self.stein(Form::Massiv, p.0, p.1, w, l, b, h, [self.w(-0.4, 0.4), self.w(0.0, 0.4), self.w(0.0, 0.5), 0.0], g);
            }
        }
    }

    /// something more, off the main thing: what makes two regions of one kind differ
    fn zutat(&mut self, f: Form, x: f32, z: f32) {
        self.p.neben.push(f);
        let a = self.w(0.0, 2.0 * PI);
        let g = self.fels();
        match f {
            Form::Massiv => { let (l, b, h, p) = (self.w(5500.0, 9500.0), self.w(3800.0, 6200.0), self.w(260.0, 620.0), [self.w(-0.4, 0.4), self.w(0.0, 0.8), self.w(0.2, 1.0), 0.0]); self.stein(f, x, z, a, l, b, h, p, g) }
            Form::Kaemme => { let (l, b, h, je) = (self.w(8000.0, 13_000.0), self.w(4000.0, 6500.0), self.w(190.0, 360.0), self.w(1900.0, 3200.0)); self.stein(f, x, z, a, l, b, h, [je, 0.0, 0.0, 0.0], g) }
            Form::Stufe => { let (l, h, t, k) = (self.w(11_000.0, 17_000.0), self.w(90.0, 190.0), self.w(7000.0, 12_000.0), self.w(0.6, 1.0)); self.stein(f, x, z, a, l, l, h, [t, k, 0.6, 0.0], Gestein::Kalk) }
            Form::Schild => {
                let (k, m) = (self.zahl(5, 13), self.zahl(0, 3));
                self.kegel(x, z, 8000.0, k);
                self.maare(x, z, 8000.0, m);
            }
            Form::Kuppen => { let (l, b, h) = (self.w(7000.0, 11_000.0), self.w(5000.0, 8000.0), self.w(9.0, 17.0)); self.stein(f, x, z, a, l, b, h, [0.0; 4], Gestein::Geschiebe) }
            Form::Bogen => self.zunge(x, z, a, false),
            Form::Tafel => { let (l, b, h, p) = (self.w(5500.0, 9500.0), self.w(4200.0, 7000.0), self.w(120.0, 240.0), [self.w(520.0, 900.0), self.w(0.15, 0.6), 0.0, 0.0]); self.stein(f, x, z, a, l, b, h, p, Gestein::Sandstein) }
            Form::Rumpf => { let (l, b, h, p) = (self.w(7500.0, 12_000.0), self.w(5500.0, 9000.0), self.w(150.0, 320.0), [if self.ja(0.4) { 1.0 } else { 0.0 }, self.w(-2.4, -1.5), 0.0, 0.0]); self.stein(f, x, z, a, l, b, h, p, if p[0] > 0.5 { Gestein::Kalk } else { Gestein::Schiefer }) }
            Form::Huegel => { let (l, b, h, p) = (self.w(8000.0, 14_000.0), self.w(6000.0, 10_000.0), self.w(70.0, 170.0), [self.w(1700.0, 3400.0), self.w(0.0, 0.9), 0.0, 0.0]); let g = if self.ja(0.6) { Gestein::Loess } else { Gestein::Ton }; self.stein(f, x, z, a, l, b, h, p, g) }
            Form::Moor => {
                let (l, b) = (self.w(3500.0, 7500.0), self.w(2200.0, 4600.0));
                self.stein(f, x, z, a, l, b, 0.0, [0.0; 4], Gestein::Torf);
                // (a dark pool in it, two at most)
                for _ in 0..self.zahl(0, 2) {
                    let (u, v, r) = (self.w(-0.5, 0.5) * l, self.w(-0.5, 0.5) * b, self.w(170.0, 420.0));
                    let (c, si) = einheit(a);
                    let q = r * self.w(0.6, 0.95);
                    self.mulde(x + c * u - si * v, z + si * u + c * v, self.w(0.0, PI), r, q, 3.2);
                }
            }
            Form::Duenen => { let (l, b, h) = (self.w(6000.0, 11_000.0), self.w(4000.0, 7000.0), self.w(9.0, 18.0)); self.stein(f, x, z, a, l, b, h, [0.0; 4], Gestein::Sand) }
            Form::Loess => { let (l, b, h) = (self.w(9000.0, 15_000.0), self.w(7000.0, 11_000.0), self.w(8.0, 25.0)); self.stein(f, x, z, a, l, b, h, [0.0; 4], Gestein::Loess) }
            Form::Ruecken => { let (l, h) = (self.w(13_000.0, 26_000.0), self.w(170.0, 360.0)); let b = self.w(3200.0, 5200.0); self.zug(f, (x, z), a, l, b, h, g) }
            Form::Senke => { let (l, b, h) = (self.w(7000.0, 12_000.0), self.w(4500.0, 8000.0), self.w(20.0, 50.0)); self.stein(f, x, z, a, l, b, h, [0.0; 4], g) }
            Form::Graben | Form::Alpen | Form::Sander | Form::Ring => {}
        }
    }

    /// what a tongue of the ice left: a basin, its moraines round it, sand before them.  `a`: the way the ice went
    fn zunge(&mut self, x: f32, z: f32, a: f32, seen: bool) {
        let (r, b, h) = (self.w(6500.0, 12_500.0), self.w(650.0, 1150.0), self.w(40.0, 95.0));
        let (c, s) = einheit(a);
        let n = self.zahl(1, 3) as f32;
        let (weite, kuppen) = (self.w(-0.35, 0.25), self.w(4.0, 11.0));
        self.stein(Form::Bogen, x - 0.45 * r * c, z - 0.45 * r * s, a, r, b, h, [n, weite, kuppen, 0.0], Gestein::Geschiebe);
        if seen {
            let zahl = self.zahl(4, 8);
            self.seengruppe(x - 0.30 * r * c, z - 0.30 * r * s, a, 0.62 * r, zahl);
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
            if tiefe(kx) < 7000.0 || weit((kx, kz), self.p.mitte) < 5200.0 + r || self.p.kegel.iter().any(|k| weit((k[0], k[1]), (kx, kz)) < 1.05 * (k[2] + r)) || !(Z0..Z1).contains(&kz) {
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
            if tiefe(kx) < 7000.0 || nah(self.p.mitte, 6000.0) || self.p.kegel.iter().any(|k| nah((k[0], k[1]), k[2] + r + 200.0)) || self.p.maare.iter().any(|k| nah((k[0], k[1]), 2.4 * (k[2] + r))) || !(Z0..Z1).contains(&kz) {
                continue;
            }
            self.p.maare.push([kx, kz, r, 24.0 + 0.09 * r]);
        }
    }

    /// may a hollow of the ice lie there
    fn mulde_frei(&self, x: f32, z: f32, l: f32, b: f32) -> bool {
        tiefe(x) > 6000.0 + l && z.abs() < Z1 - 600.0 - 0.6 * l && weit((x, z), self.p.mitte) > 5200.0 + l && !self.p.mulden.iter().any(|m| weit((m.x, m.z), (x, z)) < 0.66 * (m.l + l) + 0.6 * (m.b + b) + 420.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn mulde_hin(&mut self, x: f32, z: f32, a: f32, l: f32, b: f32, tief: f32, dazu: bool) {
        self.n += 1;
        let gruppe = self.p.mulden.last().map_or(0, |m| m.gruppe + u16::from(!dazu));
        self.p.mulden.push(Mulde { x, z, hin: einheit(a), l, b, tief, salz: self.p.salz.wrapping_add(self.n.wrapping_mul(0x85EB_CA77)), gruppe });
    }

    /// a hollow of the ice, if it lies free
    fn mulde(&mut self, x: f32, z: f32, a: f32, l: f32, b: f32, tief: f32) -> bool {
        let frei = self.mulde_frei(x, z, l, b);
        if frei {
            self.mulde_hin(x, z, a, l, b, tief, false);
        }
        frei
    }

    /// a large lake: a basin, arms that reach out of it, now and then an island
    fn grosser_see(&mut self, x: f32, z: f32, a: f32, l: f32) -> bool {
        let (b, t) = (l * self.w(0.34, 0.62), self.w(12.0, 30.0));
        if !self.mulde_frei(x, z, 1.25 * l, b) {
            return false;
        }
        self.mulde_hin(x, z, a, l, b, t, false);
        let (c, s) = einheit(a);
        for _ in 0..self.zahl(1, 3) {
            let phi = self.w(0.0, 2.0 * PI);
            let (u, v) = (0.80 * l * cos(phi), 0.80 * b * sin(phi));
            let (l2, w) = (l * self.w(0.38, 0.75), a + self.w(-0.7, 0.7) + if self.ja(0.3) { 0.5 * PI } else { 0.0 });
            let b2 = l2 * self.w(0.20, 0.42);
            self.mulde_hin(x + c * u - s * v, z + s * u + c * v, w, l2, b2, t * self.w(0.45, 0.9), true);
        }
        if l > 1900.0 && self.ja(0.6) {
            let (u, v) = (self.w(-0.4, 0.4) * l, self.w(-0.3, 0.3) * b);
            let r = self.w(150.0, 340.0);
            // (a hill in it: an island)
            self.mulde_hin(x + c * u - s * v, z + s * u + c * v, self.w(0.0, PI), r, 0.7 * r, -1.5 * t, true);
        }
        true
    }

    /// lakes along an old channel of the ice's water: one or two large ones, some small, land between them; the channel leads what flows out of one on to the next
    fn seengruppe(&mut self, x: f32, z: f32, a: f32, weite: f32, zahl: usize) {
        let (c, s) = einheit(a);
        let ort = |u: f32, v: f32| (x + c * u - s * v, z + s * u + c * v);
        let gross = 1 + usize::from(zahl > 5 && self.ja(0.6));
        let mut da = 0;
        for _ in 0..20 {
            if da >= gross {
                break;
            }
            let (u, v) = (self.w(-0.7, 0.7) * weite, self.w(-0.35, 0.35) * weite);
            let p = ort(u, v);
            let (w, l) = (a + self.w(-0.4, 0.4), if da == 0 { self.w(1900.0, 3700.0) } else { self.w(1300.0, 2200.0) });
            da += usize::from(self.grosser_see(p.0, p.1, w, l));
        }
        // (the small ones: long and narrow in the channel, round ones beside it; most of them not far from the large ones)
        for _ in 0..zahl * 10 {
            if da >= zahl {
                break;
            }
            let rinne = self.ja(0.62);
            let (u, v) = (self.w(-1.25, 1.25) * weite, self.w(-1.0, 1.0) * if rinne { 0.30 * weite } else { 0.75 * weite });
            let p = ort(u, v);
            let l = if self.ja(0.35) { self.w(700.0, 1700.0) } else { self.w(260.0, 700.0) };
            let (b, w) = if rinne { (l * self.w(0.13, 0.26), a + self.w(-0.3, 0.3)) } else { (l * self.w(0.45, 0.8), self.w(0.0, PI)) };
            let t = self.w(5.0, 16.0);
            da += usize::from(self.mulde(p.0, p.1, w, l, b.max(110.0), t));
        }
    }

    /// the landscapes between the mountains: four in the land of each side, one or two on the line between them.  `aus`: which kinds this land has, how much of
    /// each; no kind comes twice on one side as long as there are others
    fn landschaften(&mut self, aus: &[(Raumart, f32)]) {
        let mut plaetze: Vec<(f32, P)> = Vec::new();
        for s in [-1.0f32, 1.0] {
            for (t, z) in [(13_000.0, -16_500.0), (13_500.0, 15_500.0), (30_000.0, -17_500.0), (30_500.0, 16_500.0)] {
                plaetze.push((s, (vor(s, t + self.w(-4500.0, 4500.0)), z + self.w(-6500.0, 6500.0))));
            }
        }
        plaetze.push((0.0, (M + self.w(-4000.0, 4000.0), self.w(-7000.0, 7000.0))));
        for (s, p) in plaetze {
            let da: Vec<Raumart> = self.p.raeume.iter().filter(|r| (r.x < M) == (p.0 < M)).map(|r| r.art).collect();
            // (the city's own: open, good land)
            let mitte = |a: Raumart| s != 0.0 || matches!(a, Raumart::Boerde | Raumart::Gaeu | Raumart::Niederung);
            let mut summe = 0.0;
            let gewicht: Vec<f32> = aus.iter().map(|&(a, g)| if !mitte(a) { 0.0 } else { g * [1.0, 0.16, 0.03, 0.01, 0.0][da.iter().filter(|d| **d == a).count().min(4)] }).collect();
            summe += gewicht.iter().sum::<f32>();
            let mut los = self.w(0.0, 1.0) * summe;
            let mut art = Raumart::Gaeu;
            for (&(a, _), g) in aus.iter().zip(&gewicht) {
                los -= g;
                if los <= 0.0 && *g > 0.0 {
                    art = a;
                    break;
                }
            }
            self.n += 1;
            let (w, stark, weite) = (self.w(0.0, PI), self.w(0.72, 1.3), self.w(0.86, 1.18));
            self.p.raeume.push(Raum { art, x: p.0, z: p.1, hin: einheit(w), stark, weit: weite, salz: self.p.salz.wrapping_add(self.n.wrapping_mul(0xC2B2_AE35)) });
        }
    }

    /// free ground for one more thing: far from the airfields and from what is there already.  `s`: in the land of that side (0: anywhere)
    fn platz(&self, r: f32, s: f32) -> P {
        let mut best = (f32::MIN, (M, 0.0));
        for _ in 0..70 {
            let p = (if s == 0.0 { self.w(9000.0, OST - 9000.0) } else { vor(s, self.w(9000.0, 38_000.0)) }, self.w(Z0 + 1500.0, Z1 - 1500.0));
            let mut d = (vom_platz(p.0, p.1) - 7500.0 - 0.8 * r).min(9000.0).min(weit(p, self.p.mitte) - 6000.0 - 0.7 * r);
            if self.p.kueste(p.0, p.1) < 5500.0 {
                continue;
            }
            for q in self.p.steine.iter().filter(|q| q.l > 3200.0) {
                // (how far outside of it, roughly)
                let (dx, dz) = (p.0 - q.x, p.1 - q.z);
                let (u, v) = (dx * q.hin.0 + dz * q.hin.1, dz * q.hin.0 - dx * q.hin.1);
                d = d.min(match q.art {
                    Form::Alpen => if u.abs() < q.l { -v - r } else { 5000.0 },
                    Form::Graben => 4000.0 - 9000.0 * q.anteil(p.0, p.1),
                    Form::Stufe => if u.abs() < q.l { (v.max(-v - 4000.0)).min(6000.0) - if v > 0.0 { 0.6 * q.p[0] } else { 0.0 } } else { 5000.0 },
                    _ => { let e = sqrt_fast(u * u / (q.l * q.l) + v * v / (q.b * q.b)).max(0.01); let laenge = sqrt_fast(dx * dx + dz * dz); laenge * (1.0 - 1.0 / e) - 0.75 * r }
                });
            }
            for q in &self.p.kegel {
                d = d.min(weit(p, (q[0], q[1])) - 0.6 * r);
            }
            for q in &self.p.mulden {
                d = d.min(weit(p, (q.x, q.z)) - 0.5 * r);
            }
            let v = d + self.w(0.0, 5000.0);
            if v > best.0 {
                best = (v, p);
            }
        }
        best.1
    }

    /// things more, turn by turn in the land of the one side and of the other
    fn zutaten(&mut self, zahl: usize, aus: &[Form]) {
        let mut s = self.vz();
        let mut da = aus.to_vec();
        for _ in 0..zahl {
            if da.is_empty() {
                da = aus.to_vec();
            }
            let i = self.zahl(0, da.len() - 1);
            let f = da.remove(i);
            let r = match f { Form::Loess | Form::Huegel => 9000.0, Form::Moor => 4500.0, _ => 7000.0 };
            let p = self.platz(r, s);
            self.zutat(f, p.0, p.1);
            s = -s;
        }
    }

    fn zeichnen(&mut self) {
        let fels = self.fels();
        let kipp = |z: &Self, v: f32| [z.w(-v, v), z.w(-v, v)];
        // (the way the land runs: its ranges follow it, more or less)
        let lauf = match self.zahl(0, 3) { 0 => self.w(-0.35, 0.35), 1 => self.w(0.45, 1.05), 2 => -self.w(0.45, 1.05), _ => 0.5 * PI + self.w(-0.35, 0.35) };
        let s = self.vz();
        let oben = self.vz();
        (self.p.stauseen, self.p.teiche) = (self.zahl(1, 2), self.zahl(1, 3));
        {
            use Raumart as R;
            let aus: &[(R, f32)] = match self.p.art {
                Grundplan::Kaemme => &[(R::Gaeu, 1.0), (R::Huegelland, 1.2), (R::Waldberge, 0.9), (R::Platte, 0.7), (R::Niederung, 0.6), (R::Boerde, 0.5)],
                Grundplan::Massiv => &[(R::Gaeu, 1.0), (R::Huegelland, 1.2), (R::Waldberge, 0.8), (R::Boerde, 0.8), (R::Niederung, 0.6), (R::Platte, 0.5)],
                Grundplan::Stufenland => &[(R::Gaeu, 1.4), (R::Huegelland, 1.0), (R::Platte, 1.0), (R::Boerde, 0.8), (R::Niederung, 0.5), (R::Waldberge, 0.5)],
                Grundplan::Graben => &[(R::Gaeu, 1.2), (R::Huegelland, 1.2), (R::Platte, 0.9), (R::Waldberge, 0.7), (R::Boerde, 0.7), (R::Niederung, 0.5)],
                Grundplan::Vulkanland => &[(R::Huegelland, 1.2), (R::Waldberge, 0.9), (R::Gaeu, 1.0), (R::Platte, 1.0), (R::Boerde, 0.5), (R::Niederung, 0.5)],
                Grundplan::Hochgebirge => &[(R::Moraenen, 1.4), (R::Gaeu, 1.0), (R::Huegelland, 1.1), (R::Niederung, 1.0), (R::Platte, 0.5), (R::Boerde, 0.4)],
                Grundplan::Seenplatte => &[(R::Moraenen, 1.6), (R::Heide, 1.0), (R::Gaeu, 1.0), (R::Huegelland, 0.7), (R::Niederung, 0.8), (R::Boerde, 0.4)],
                Grundplan::Boerde => &[(R::Boerde, 1.8), (R::Gaeu, 1.2), (R::Huegelland, 0.9), (R::Niederung, 0.9), (R::Heide, 0.4), (R::Waldberge, 0.4)],
                Grundplan::Stromland => &[(R::Niederung, 1.5), (R::Gaeu, 1.0), (R::Heide, 0.8), (R::Boerde, 0.9), (R::Huegelland, 0.8), (R::Moraenen, 0.5)],
                Grundplan::Kueste => &[(R::Moraenen, 1.2), (R::Niederung, 1.2), (R::Heide, 1.0), (R::Gaeu, 0.9), (R::Huegelland, 0.6), (R::Boerde, 0.4)],
                Grundplan::Heide => &[(R::Heide, 1.8), (R::Moraenen, 1.0), (R::Niederung, 1.2), (R::Gaeu, 0.7), (R::Boerde, 0.5), (R::Huegelland, 0.6)],
                Grundplan::Sandstein => &[(R::Huegelland, 1.2), (R::Gaeu, 1.0), (R::Waldberge, 1.0), (R::Platte, 0.9), (R::Heide, 0.4), (R::Boerde, 0.5), (R::Niederung, 0.4)],
                Grundplan::Karst => &[(R::Platte, 1.4), (R::Gaeu, 1.1), (R::Huegelland, 1.0), (R::Waldberge, 0.6), (R::Boerde, 0.6), (R::Niederung, 0.5)],
                Grundplan::Rumpfland => &[(R::Waldberge, 1.1), (R::Huegelland, 1.2), (R::Gaeu, 0.9), (R::Platte, 0.8), (R::Boerde, 0.6), (R::Niederung, 0.5)],
                Grundplan::Becken => &[(R::Gaeu, 1.2), (R::Boerde, 1.0), (R::Niederung, 1.0), (R::Huegelland, 1.0), (R::Waldberge, 0.5), (R::Heide, 0.4)],
                Grundplan::Huegelland => &[(R::Huegelland, 1.8), (R::Gaeu, 1.3), (R::Waldberge, 0.9), (R::Platte, 0.6), (R::Boerde, 0.5), (R::Niederung, 0.5)],
            };
            self.landschaften(aus);
        }
        match self.p.art {
            Grundplan::Kaemme => {
                let k = kipp(self, 0.7);
                self.p.grund = [self.w(40.0, 130.0), k[0], k[1], self.w(12.0, 30.0)];
                let (l1, b1, h1) = (self.w(27_000.0, 40_000.0), self.w(5000.0, 7800.0), self.w(340.0, 620.0));
                let p = (vor(s, self.w(18_000.0, 31_000.0)), oben * self.w(5000.0, 16_000.0));
                self.zug(Form::Kaemme, p, lauf, l1, b1, h1, fels);
                let (l2, b2, h2) = (self.w(24_000.0, 36_000.0), self.w(4800.0, 7400.0), self.w(320.0, 560.0));
                let p = (vor(-s, self.w(18_000.0, 31_000.0)), -oben * self.w(4000.0, 16_000.0));
                let w = lauf + self.w(-0.3, 0.3);
                self.zug(Form::Kaemme, p, w, l2, b2, h2, fels);
                let hb = self.w(28.0, 60.0);
                let (sp, q) = (self.halb_spiel(5.0), self.w(4000.0, 20_000.0));
                let i = self.hauptfluss([0.7 * hb, hb], sp, 0.8, 13.0 * hb, q);
                self.p.fluesse[i].gefaelle = [0.0004, 0.004];
                self.nebenfluesse(i, [11.0, 18.0], 340.0);
                let n = self.zahl(3, 4);
                self.zutaten(n, &[Form::Ruecken, Form::Moor, Form::Schild, Form::Tafel]);
                self.p.stauseen = self.zahl(1, 3);
            }
            Grundplan::Massiv => {
                let k = kipp(self, 0.9);
                self.p.grund = [self.w(30.0, 120.0), k[0], k[1], self.w(14.0, 32.0)];
                // ---- the high one on this side, a longer, lower range on that
                let (l, b, h) = (self.w(10_500.0, 14_500.0), self.w(7500.0, 10_000.0), self.w(780.0, 1250.0));
                let q = [self.w(-0.4, 0.4), self.w(0.1, 0.9), self.w(0.3, 1.0), 0.0];
                let stein = if fels == Gestein::Kalk { Gestein::Granit } else { fels };
                let p = (vor(s, self.w(19_000.0, 27_000.0)), oben * self.w(4000.0, 15_000.0));
                self.stein(Form::Massiv, p.0, p.1, lauf, l, b, h, q, stein);
                self.vorberge(p, lauf, 2.0 * l, b, h, stein);
                let (l2, b2, h2) = (self.w(28_000.0, 40_000.0), self.w(5200.0, 7600.0), self.w(440.0, 760.0));
                let p = (vor(-s, self.w(19_000.0, 28_000.0)), -oben * self.w(4000.0, 14_000.0));
                let w = lauf + self.w(-0.5, 0.5);
                self.zug(Form::Massiv, p, w, l2, b2, h2, Gestein::Schiefer);
                let hb = self.w(26.0, 56.0);
                let q = self.w(4000.0, 22_000.0);
                let i = self.hauptfluss([0.7 * hb, hb], 6.0, 0.9, 16.0 * hb, q);
                self.nebenfluesse(i, [11.0, 18.0], 320.0);
                let n = self.zahl(3, 4);
                self.zutaten(n, &[Form::Ruecken, Form::Rumpf, Form::Stufe, Form::Moor, Form::Schild]);
                self.p.stauseen = self.zahl(2, 4);
            }
            Grundplan::Stufenland => {
                self.p.grund = [self.w(30.0, 80.0), self.w(-0.4, 0.4), 0.0, self.w(12.0, 24.0)];
                // ---- the great scarp across the middle of the land, a lesser one before it; both of them end somewhere
                let (h, t, zack) = (self.w(180.0, 330.0), self.w(13_000.0, 20_000.0), self.w(0.9, 1.3));
                let w = 0.55 * lauf.clamp(-0.9, 0.9) + if oben < 0.0 { PI } else { 0.0 };
                let (x, z) = (M + self.w(-6000.0, 6000.0), oben * self.w(8000.0, 13_000.0));
                let l = self.w(25_000.0, 32_000.0);
                self.stein(Form::Stufe, x, z, w, l, l, h, [t, zack, 0.75, 0.0], Gestein::Kalk);
                let (c, si) = einheit(w);
                let weg = self.w(17_000.0, 23_000.0);
                let (h2, t2, z2, l2) = (self.w(60.0, 130.0), self.w(6500.0, 9500.0), self.w(0.7, 1.2), self.w(14_000.0, 22_000.0));
                let u = s * self.w(6000.0, 16_000.0);
                let w2 = w + self.w(-0.25, 0.25);
                self.stein(Form::Stufe, x + si * weg + c * u, z - c * weg + si * u, w2, l2, l2, h2, [t2, z2, 0.2, 0.0], Gestein::Sandstein);
                let (hb, q) = (self.w(26.0, 52.0), self.w(6000.0, 24_000.0));
                let i = self.hauptfluss([0.6 * hb, hb], 6.0, 1.0, 17.0 * hb, q);
                self.nebenfluesse(i, [11.0, 17.0], 260.0);
                let n = self.zahl(3, 4);
                self.zutaten(n, &[Form::Massiv, Form::Schild, Form::Moor, Form::Ruecken]);
            }
            Grundplan::Graben => {
                let boden = self.w(-12.0, 14.0);
                self.p.grund = [self.w(60.0, 150.0), 0.0, 0.0, self.w(16.0, 30.0)];
                // ---- the rift along the line between the two sides, its river on its floor; its shoulders are ranges with gates between them
                let w = 0.5 * PI + self.w(-0.32, 0.32);
                let (b, h, t) = (self.w(6500.0, 9500.0), self.w(520.0, 980.0), self.w(12_000.0, 17_000.0));
                let h2 = h * self.w(0.82, 1.2);
                let (hb, m) = (self.w(60.0, 115.0), self.p.mitte);
                self.stein(Form::Graben, m.0, m.1, w, 60_000.0, b, h, [h2, t, boden, -0.35 * oben], fels);
                let (c, si) = einheit(w);
                let e = |z: f32| (m.0 + c * (z - m.1) / si, z);
                let (sp, al) = (self.w(7.0, 10.0), self.w(1.3, 3.0));
                self.fluss(e(-oben * (Z1 + RAND)), vec![m], Ende::Ort(e(oben * (Z1 + RAND))), [0.85 * hb, hb], sp, al, (24.0 * hb).min(0.42 * b));
                self.nebenfluesse(0, [11.0, 18.0], 300.0);
                if self.ja(0.6) {
                    let (k, d) = (self.zahl(3, 8), self.vz() * self.w(12_000.0, 22_000.0));
                    self.kegel(e(m.1 + d).0, m.1 + d, 0.6 * b, k);
                    self.p.neben.push(Form::Schild);
                }
                let n = self.zahl(3, 5);
                self.zutaten(n, &[Form::Stufe, Form::Moor, Form::Tafel]);
                self.p.stauseen = self.zahl(1, 4);
            }
            Grundplan::Vulkanland => {
                let k = kipp(self, 0.8);
                self.p.grund = [self.w(70.0, 180.0), k[0], k[1], self.w(20.0, 40.0)];
                // ---- an old volcano, wide and low, on this side; a chain of young ones and maars on that, on an old plateau
                let (l, b, h) = (self.w(9500.0, 13_500.0), self.w(8500.0, 11_500.0), self.w(480.0, 760.0));
                let p = (vor(s, self.w(19_000.0, 27_000.0)), oben * self.w(3000.0, 14_000.0));
                self.stein(Form::Schild, p.0, p.1, lauf, l, b, h, [0.0; 4], Gestein::Basalt);
                self.kegel(p.0, p.1, 1.5 * l, 6);
                let q = (vor(-s, self.w(18_000.0, 28_000.0)), -oben * self.w(3000.0, 14_000.0));
                let (l2, b2, h2) = (self.w(10_000.0, 14_500.0), self.w(7000.0, 9500.0), self.w(260.0, 420.0));
                self.stein(Form::Rumpf, q.0, q.1, lauf, l2, b2, h2, [0.0, self.w(-1.7, -0.9), 0.0, 0.0], Gestein::Schiefer);
                let (k1, m1) = (self.zahl(12, 22), self.zahl(3, 7));
                self.kegel(q.0, q.1, 1.15 * l2, k1);
                self.maare(q.0, q.1, 0.9 * l2, m1);
                self.p.neben.push(Form::Schild);
                let (hb, q) = (self.w(24.0, 50.0), self.w(3000.0, 20_000.0));
                let i = self.hauptfluss([0.7 * hb, hb], 5.0, 0.9, 13.0 * hb, q);
                self.nebenfluesse(i, [10.0, 17.0], 280.0);
                let n = self.zahl(3, 4);
                self.zutaten(n, &[Form::Tafel, Form::Ruecken, Form::Moor, Form::Massiv]);
                self.p.stauseen = self.zahl(0, 2);
            }
            Grundplan::Hochgebirge => {
                let so = if self.ja(0.65) { 1.0 } else { -1.0 };
                self.p.grund = [self.w(80.0, 180.0), self.w(-0.5, 0.5), so * self.w(1.5, 4.0), self.w(16.0, 32.0)];
                let front = self.w(12_500.0, 17_500.0);
                let w = 0.22 * lauf.clamp(-1.0, 1.0) + if so < 0.0 { PI } else { 0.0 };
                let (h, vorland) = (self.w(1250.0, 1750.0), self.w(4000.0, 7500.0));
                let (x, l) = (M + self.w(-5000.0, 5000.0), self.w(25_000.0, 33_000.0));
                self.stein(Form::Alpen, x, so * front, w, l, l, h, [vorland, 0.0, 0.0, 0.0], Gestein::Kalk);
                // ---- glaciers came out of its valleys, one on each side: a tongue's basin with its lake, moraines round it
                let (c, si) = einheit(w);
                for q in [-1.0f32, 1.0] {
                    let x = vor(q, self.w(18_000.0, 31_000.0));
                    let zf = so * front + (x - M) * si / c;
                    let r = self.w(6000.0, 9500.0);
                    let zz = zf - so * 0.10 * r;
                    let n = self.zahl(1, 3) as f32;
                    let mh = self.w(45.0, 90.0);
                    self.stein(Form::Bogen, x, zz, -so * 0.5 * PI + self.w(-0.2, 0.2), r, self.w(650.0, 1100.0), mh, [n, 0.0, 6.0, 0.0], Gestein::Geschiebe);
                    let (l, w) = (self.w(0.34, 0.52) * r, 0.5 * PI + self.w(-0.3, 0.3));
                    self.grosser_see(x, zz - so * 0.40 * r, w, l);
                    if self.ja(0.7) {
                        let zahl = self.zahl(1, 3);
                        self.seengruppe_klein(x, zz - so * 0.45 * r, w, 0.7 * r, zahl);
                    }
                }
                self.p.neben.push(Form::Bogen);
                // ---- the river of the foreland, one of gravel out of the mountains on each side
                let hb = self.w(45.0, 85.0);
                let (e1, e2) = (self.w(13_000.0, 28_000.0), self.w(60_000.0, 75_000.0));
                let (e1, e2) = if self.ja(0.5) { (e1, e2) } else { (e2, e1) };
                let m = self.p.mitte;
                self.fluss(kante(e1, -so), vec![m], Ende::Ort(kante(e2, -so)), [0.7 * hb, hb], 7.0, 1.0, 20.0 * hb);
                for q in [-1.0f32, 1.0] {
                    let x = vor(q, self.w(31_000.0, 38_000.0));
                    let b = self.w(20.0, 34.0);
                    let i = self.fluss((x, so * (front + 1500.0)), vec![], Ende::Fluss(0), [0.5 * b, b], 4.0, 0.75, 16.0 * b);
                    self.p.fluesse[i].kies = 1.0;
                    self.p.fluesse[i].gefaelle = [0.0012, 0.012];
                }
                let n = self.zahl(3, 4);
                self.zutaten(n, &[Form::Moor, Form::Ruecken, Form::Rumpf]);
                self.p.stauseen = self.zahl(1, 3);
            }
            Grundplan::Seenplatte => {
                self.p.grund = [self.w(38.0, 70.0), self.w(-0.3, 0.3), oben * self.w(0.2, 0.6), self.w(12.0, 22.0)];
                // ---- the ice came from the one side and left tongues, each with its lakes; the rest is hills, heath, a ridge
                let eis = -oben * 0.5 * PI;
                let mut seite = s;
                for k in 0..self.zahl(2, 4) {
                    let p = if k < 2 { (vor(seite, self.w(17_000.0, 30_000.0)), oben * self.w(1500.0, 15_000.0)) } else { self.platz(8000.0, seite) };
                    let a = eis + self.w(-0.5, 0.5);
                    self.zunge(p.0, p.1, a, true);
                    seite = -seite;
                }
                self.p.neben.push(Form::Kuppen);
                let (hb, q) = (self.w(18.0, 38.0), self.w(4000.0, 20_000.0));
                let i = self.hauptfluss([0.7 * hb, hb], 7.0, 1.0, 700.0, q);
                let p = (vor(s, self.w(16_000.0, 30_000.0)), -oben * self.w(13_000.0, 20_000.0));
                let (l2, h2, b2) = (self.w(18_000.0, 28_000.0), self.w(170.0, 330.0), self.w(3800.0, 5600.0));
                self.zug(Form::Ruecken, p, 0.4 * lauf.clamp(-0.8, 0.8), l2, b2, h2, fels);
                let p = self.platz(7000.0, -s);
                self.zutat(if self.ja(0.5) { Form::Massiv } else { Form::Rumpf }, p.0, p.1);
                self.nebenfluesse(i, [9.0, 14.0], 260.0);
                let n = self.zahl(2, 3);
                self.zutaten(n, &[Form::Moor, Form::Duenen]);
                (self.p.stauseen, self.p.teiche) = (0, self.zahl(0, 1));
            }
            Grundplan::Boerde => {
                let k = kipp(self, 0.5);
                self.p.grund = [self.w(20.0, 70.0), k[0], k[1], self.w(12.0, 22.0)];
                // ---- the plain of loess, broad, in the middle; a range at its one edge, a second lower one far from it
                let (l, b, h) = (self.w(17_000.0, 24_000.0), self.w(10_000.0, 14_000.0), self.w(12.0, 26.0));
                self.stein(Form::Loess, M + self.w(-6000.0, 6000.0), oben * self.w(0.0, 6000.0), 0.3 * lauf, 0.7 * l, 0.7 * b, h, [0.0; 4], Gestein::Loess);
                let (l1, b1, h1) = (self.w(22_000.0, 34_000.0), self.w(5000.0, 7600.0), self.w(420.0, 820.0));
                let p = (vor(s, self.w(20_000.0, 32_000.0)), oben * self.w(16_000.0, 22_000.0));
                self.zug(Form::Massiv, p, 0.4 * lauf.clamp(-0.7, 0.7), l1, b1, h1, fels);
                let (l2, b2, h2) = (self.w(18_000.0, 30_000.0), self.w(3800.0, 5600.0), self.w(190.0, 360.0));
                let p = (vor(-s, self.w(18_000.0, 30_000.0)), -oben * self.w(11_000.0, 20_000.0));
                self.zug(Form::Ruecken, p, lauf, l2, b2, h2, Gestein::Kalk);
                let (hb, q) = (self.w(20.0, 42.0), self.w(5000.0, 24_000.0));
                let i = self.hauptfluss([0.6 * hb, hb], 6.0, 1.1, 14.0 * hb, q);
                self.nebenfluesse(i, [9.0, 15.0], 280.0);
                let n = self.zahl(3, 4);
                self.zutaten(n, &[Form::Moor, Form::Rumpf, Form::Duenen, Form::Massiv, Form::Bogen]);
            }
            Grundplan::Stromland => {
                self.p.grund = [self.w(12.0, 34.0), self.w(-0.3, 0.3), self.w(-0.3, 0.3), self.w(10.0, 22.0)];
                let hb = self.w(110.0, 200.0);
                let (sp, al, q) = (self.w(6.0, 9.0), self.w(1.9, 3.4), self.w(0.0, 16_000.0));
                let i = self.hauptfluss([0.8 * hb, hb], sp, al, (22.0 * hb).min(4200.0), q);
                self.p.fluesse[i].gefaelle = [0.00012, 0.0006];
                let b2 = self.w(18.0, 34.0);
                self.nebenfluesse(i, [0.7 * b2, b2], 22.0 * b2);
                for (q, o) in [(s, oben), (-s, -oben)] {
                    let p = (vor(q, self.w(15_000.0, 27_000.0)), o * self.w(8000.0, 19_000.0));
                    let (l, b, h) = (self.w(18_000.0, 30_000.0), self.w(4600.0, 7000.0), self.w(220.0, 480.0));
                    let f = [Form::Massiv, Form::Rumpf, Form::Ruecken, Form::Tafel][self.zahl(0, 3)];
                    let w = lauf + self.w(-0.4, 0.4);
                    self.zug(f, p, w, l, b, h, fels);
                }
                let n = self.zahl(3, 4);
                self.zutaten(n, &[Form::Duenen, Form::Moor]);
                (self.p.stauseen, self.p.teiche) = (0, self.zahl(0, 2));
            }
            Grundplan::Kueste => {
                let so = if self.ja(0.65) { -1.0 } else { 1.0 };
                let kz = self.w(19_500.0, 24_500.0);
                self.p.meer = Some(Meer { seite: so, z: kz, y: 0.0, haff: if self.ja(0.5) { self.w(2600.0, 4600.0) } else { 0.0 }, buchten: self.w(0.45, 1.7), salz: self.p.salz ^ self.r.borrow_mut().next_u64() as u32 });
                self.p.grund = [self.w(16.0, 34.0), self.w(-0.2, 0.2), -so * self.w(0.3, 1.0), self.w(9.0, 18.0)];
                let hb = self.w(48.0, 110.0);
                let (x1, m) = (M + self.w(-20_000.0, 20_000.0), self.p.mitte);
                let i = self.fluss(kante(x1, -so), vec![m], Ende::Meer, [0.6 * hb, hb], 6.0, 1.1, (20.0 * hb).min(2600.0));
                self.p.fluesse[i].gefaelle = [0.0001, 0.0008];
                self.nebenfluesse(i, [10.0, 17.0], 420.0);
                // ---- inland a range on this side, on that a lower one
                for (q, h) in [(s, self.w(260.0, 520.0)), (-s, self.w(200.0, 400.0))] {
                    let p = (vor(q, self.w(17_000.0, 29_000.0)), -so * self.w(11_000.0, 20_000.0));
                    let (l, b) = (self.w(17_000.0, 28_000.0), self.w(4400.0, 6600.0));
                    let f = [Form::Massiv, Form::Ruecken, Form::Rumpf][self.zahl(0, 2)];
                    let w = lauf + self.w(-0.4, 0.4);
                    self.zug(f, p, w, l, b, h, fels);
                }
                let n = self.zahl(3, 4);
                self.zutaten(n, &[Form::Moor, Form::Duenen, Form::Bogen, Form::Moor]);
                (self.p.stauseen, self.p.teiche) = (0, self.zahl(0, 2));
            }
            Grundplan::Heide => {
                let k = kipp(self, 0.35);
                self.p.grund = [self.w(22.0, 50.0), k[0], k[1], self.w(9.0, 17.0)];
                // ---- two old arcs of moraines, one on each side, heath and dunes before them, bogs between
                for q in [s, -s] {
                    let p = (vor(q, self.w(17_000.0, 29_000.0)), oben * self.w(-6000.0, 12_000.0));
                    let (r, h, b) = (self.w(9000.0, 14_000.0), self.w(60.0, 120.0), self.w(1300.0, 2300.0));
                    let a = -oben * 0.5 * PI + self.w(-0.7, 0.7);
                    self.stein(Form::Bogen, p.0, p.1, a, r, b, h, [1.0, self.w(-0.1, 0.4), 2.0, 0.0], Gestein::Sand);
                    let p = self.platz(6000.0, q);
                    self.zutat(Form::Duenen, p.0, p.1);
                    let p = self.platz(5000.0, q);
                    self.zutat(Form::Moor, p.0, p.1);
                }
                let (l, b, h) = (self.w(18_000.0, 28_000.0), self.w(4000.0, 6000.0), self.w(180.0, 360.0));
                let p = (M + s * self.w(-9000.0, 9000.0), -oben * self.w(17_000.0, 22_000.0));
                let f = if self.ja(0.5) { Form::Ruecken } else { Form::Massiv };
                self.zug(f, p, 0.3 * lauf.clamp(-0.8, 0.8), l, b, h, fels);
                let (hb, sp, q) = (self.w(16.0, 36.0), self.w(1.4, 2.6), self.w(4000.0, 22_000.0));
                let i = self.hauptfluss([0.6 * hb, hb], 9.0, sp, 24.0 * hb, q);
                self.nebenfluesse(i, [8.0, 13.0], 300.0);
                let n = self.zahl(2, 3);
                self.zutaten(n, &[Form::Moor, Form::Rumpf]);
                (self.p.stauseen, self.p.teiche) = (0, self.zahl(1, 3));
            }
            Grundplan::Sandstein => {
                let k = kipp(self, 0.8);
                self.p.grund = [self.w(60.0, 150.0), k[0], k[1], self.w(16.0, 32.0)];
                for (q, o) in [(s, oben), (-s, -oben)] {
                    let p = (vor(q, self.w(18_000.0, 29_000.0)), o * self.w(3000.0, 14_000.0));
                    let (l, b, h) = (self.w(21_000.0, 31_000.0), self.w(6000.0, 8800.0), self.w(230.0, 420.0));
                    let w = lauf + self.w(-0.5, 0.5);
                    self.zug(Form::Tafel, p, w, l, b, h, Gestein::Sandstein);
                    let z = self.zahl(1, 4);
                    self.kegel(p.0, p.1, 1.6 * b, z);
                }
                self.p.neben.push(Form::Schild);
                let (hb, q) = (self.w(30.0, 60.0), self.w(6000.0, 26_000.0));
                let i = self.hauptfluss([0.8 * hb, hb], 3.0, 0.7, 6.0 * hb, q);
                self.p.fluesse[i].gefaelle = [0.0003, 0.003];
                self.nebenfluesse(i, [11.0, 17.0], 200.0);
                let n = self.zahl(3, 4);
                self.zutaten(n, &[Form::Massiv, Form::Ruecken, Form::Rumpf, Form::Moor]);
                self.p.stauseen = self.zahl(1, 2);
            }
            Grundplan::Karst => {
                let k = kipp(self, 0.8);
                self.p.grund = [self.w(50.0, 130.0), k[0], k[1], self.w(14.0, 30.0)];
                for (q, o) in [(s, oben), (-s, -oben)] {
                    let p = (vor(q, self.w(18_000.0, 28_000.0)), o * self.w(3000.0, 13_000.0));
                    let (l, b, h) = (self.w(11_000.0, 16_500.0), self.w(7500.0, 10_500.0), self.w(230.0, 430.0));
                    let (w, hart) = (lauf + self.w(-0.4, 0.4), self.w(-1.9, -1.2));
                    self.stein(Form::Rumpf, p.0, p.1, w, l, b, h, [1.0, hart, 0.0, 0.0], Gestein::Kalk);
                    self.vorberge(p, w, 2.0 * l, b, h, Gestein::Kalk);
                }
                let (hb, q) = (self.w(22.0, 44.0), self.w(9000.0, 26_000.0));
                let i = self.hauptfluss([0.8 * hb, hb], 5.0, 0.9, 7.0 * hb, q);
                self.p.fluesse[i].gefaelle = [0.0005, 0.004];
                self.nebenfluesse(i, [10.0, 16.0], 220.0);
                let n = self.zahl(3, 5);
                self.zutaten(n, &[Form::Massiv, Form::Schild, Form::Stufe, Form::Ruecken]);
                self.p.stauseen = self.zahl(0, 1);
            }
            Grundplan::Rumpfland => {
                let k = kipp(self, 0.6);
                self.p.grund = [self.w(40.0, 110.0), k[0], k[1], self.w(12.0, 26.0)];
                // ---- three blocks of an old highland, valleys between them and cut into them, long backs on their tops
                for (n, q) in [s, -s, 0.0].into_iter().enumerate() {
                    let p = if n < 2 { (vor(q, self.w(17_000.0, 26_000.0)), oben * q * s * self.w(4000.0, 13_000.0)) } else { (M + self.w(-7000.0, 7000.0), oben * self.vz() * self.w(17_000.0, 21_000.0)) };
                    let (l, b, h) = if n < 2 { (self.w(11_000.0, 16_000.0), self.w(7000.0, 10_000.0), self.w(330.0, 540.0)) } else { (self.w(9000.0, 13_000.0), self.w(5000.0, 7000.0), self.w(280.0, 440.0)) };
                    let (w, hart) = (lauf + self.w(-0.35, 0.35), self.w(-1.5, -0.7));
                    self.stein(Form::Rumpf, p.0, p.1, w, l, b, h, [0.0, hart, 0.0, 0.0], Gestein::Schiefer);
                    let (l2, b2, h2, v) = (self.w(0.6, 0.95) * l, self.w(1800.0, 2900.0), self.w(170.0, 330.0), self.w(-0.4, 0.4) * b);
                    let (c, si) = einheit(w);
                    self.stein(Form::Ruecken, p.0 - si * v, p.1 + c * v, w + self.w(-0.1, 0.1), l2, b2, h2, [0.0; 4], Gestein::Granit);
                }
                self.p.neben.push(Form::Ruecken);
                let (hb, q) = (self.w(48.0, 88.0), self.w(6000.0, 26_000.0));
                let i = self.hauptfluss([0.85 * hb, hb], 4.5, 1.0, 5.0 * hb, q);
                self.p.fluesse[i].gefaelle = [0.0003, 0.002];
                let b2 = self.w(18.0, 30.0);
                self.nebenfluesse(i, [0.8 * b2, b2], 6.0 * b2);
                let n = self.zahl(2, 4);
                self.zutaten(n, &[Form::Schild, Form::Moor]);
                self.p.stauseen = self.zahl(2, 4);
            }
            Grundplan::Becken => {
                self.p.grund = [self.w(25.0, 80.0), self.w(-0.3, 0.3), self.w(-0.3, 0.3), self.w(10.0, 22.0)];
                // ---- ranges of many kinds round a broad basin, wide gates between them
                let (rx, rz) = (self.w(25_000.0, 29_000.0), self.w(16_500.0, 20_500.0));
                let ab = self.w(0.0, 2.0 * PI);
                let n = self.zahl(4, 5);
                for k in 0..n {
                    let a = ab + 2.0 * PI * (k as f32 + self.w(-0.16, 0.16)) / n as f32;
                    let q = self.w(0.86, 1.12);
                    let p = (M + q * rx * cos(a), q * rz * sin(a));
                    let hin = crate::math::atan2(rz * cos(a), -rx * sin(a));
                    let (l, b, h) = (self.w(14_000.0, 23_000.0), self.w(4400.0, 7200.0), self.w(300.0, 900.0));
                    let f = [Form::Massiv, Form::Kaemme, Form::Rumpf, Form::Massiv, Form::Ruecken][self.zahl(0, 4)];
                    let g = self.fels();
                    self.zug(f, p, hin + self.w(-0.2, 0.2), l, b, h, g);
                }
                let (hb, q) = (self.w(32.0, 66.0), self.w(3000.0, 20_000.0));
                let i = self.hauptfluss([0.6 * hb, hb], 6.0, 1.0, 15.0 * hb, q);
                self.nebenfluesse(i, [10.0, 17.0], 380.0);
                if self.ja(0.7) {
                    let (q, w, l) = (self.vz(), self.w(0.0, PI), self.w(1700.0, 3200.0));
                    let (x, z) = (vor(q, self.w(24_000.0, 33_000.0)), self.w(-9000.0, 9000.0));
                    self.grosser_see(x, z, w, l);
                }
                let n = self.zahl(1, 3);
                self.zutaten(n, &[Form::Schild, Form::Moor]);
                self.p.stauseen = self.zahl(1, 3);
            }
            Grundplan::Huegelland => {
                let k = kipp(self, 0.9);
                self.p.grund = [self.w(40.0, 95.0), k[0], k[1], self.w(12.0, 26.0)];
                for (q, o) in [(s, oben), (-s, -oben), (s, -oben)] {
                    let p = if self.p.steine.is_empty() || q != s { (vor(q, self.w(15_000.0, 27_000.0)), o * self.w(3000.0, 14_000.0)) } else { self.platz(9000.0, q) };
                    let (h, w, z) = (self.w(110.0, 220.0), lauf + self.w(-0.8, 0.8), [self.w(1900.0, 4600.0), self.w(0.1, 0.95), 0.0, 0.0]);
                    let g = if self.ja(0.6) { Gestein::Loess } else { Gestein::Ton };
                    let (l, b) = (self.w(12_000.0, 17_000.0), self.w(8000.0, 12_000.0));
                    self.stein(Form::Huegel, p.0, p.1, w, l, b, h, z, g);
                }
                for q in [s, -s] {
                    let p = self.platz(6500.0, q);
                    let f = [Form::Massiv, Form::Ruecken, Form::Kaemme][self.zahl(0, 2)];
                    let (l, b, h, w, g) = (self.w(15_000.0, 27_000.0), self.w(4200.0, 6400.0), self.w(260.0, 520.0), lauf + self.w(-0.4, 0.4), self.fels());
                    self.zug(f, p, w, l, b, h, g);
                }
                let (hb, q) = (self.w(22.0, 40.0), self.w(3000.0, 24_000.0));
                let i = self.hauptfluss([0.6 * hb, hb], 6.0, 1.0, 14.0 * hb, q);
                self.nebenfluesse(i, [10.0, 16.0], 280.0);
                let n = self.zahl(1, 3);
                self.zutaten(n, &[Form::Schild, Form::Tafel, Form::Moor, Form::Rumpf]);
                self.p.teiche = self.zahl(2, 4);
            }
        }
        // ---- the lesser bases stay clear of the sea
        if let Some(m) = self.p.meer {
            let p = self.p.clone();
            for q in self.p.stuetzen.iter_mut().filter(|q| q.1 * m.seite > 0.0) {
                for _ in 0..60 {
                    if (0..8).all(|i| { let (c, s) = einheit(i as f32 * 0.25 * PI); p.kueste(q.0 + 1500.0 * c, q.1 + 1500.0 * s) > 1900.0 }) || q.1.abs() < 9500.0 {
                        break;
                    }
                    q.1 -= 250.0 * m.seite;
                }
            }
        }
        // ---- a lake in a valley here and there, where the land has none of its own
        let eigene = self.p.mulden.iter().filter(|m| m.tief > 0.0 && m.l > 600.0).count();
        if eigene < 2 && self.ja(0.85) {
            let mut q = self.vz();
            for _ in 0..self.zahl(1, 2) {
                let (l, w) = (self.w(800.0, 2300.0), self.w(0.0, PI));
                for _ in 0..12 {
                    let p = self.platz(3000.0, q);
                    if self.grosser_see(p.0, p.1, w, l) {
                        break;
                    }
                }
                q = -q;
            }
        }
        self.platzfluesse();
        // ---- a canal through the lowland, from the region's edge to the main river
        let oft = match self.p.art {
            Grundplan::Boerde | Grundplan::Heide => 0.6,
            Grundplan::Stromland | Grundplan::Kueste | Grundplan::Graben => 0.4,
            Grundplan::Huegelland | Grundplan::Becken | Grundplan::Stufenland | Grundplan::Seenplatte => 0.2,
            _ => 0.1,
        };
        if self.ja(oft) {
            let s = self.p.meer.map_or(self.vz(), |m| -m.seite);
            let (x, hb) = (M + self.w(-24_000.0, 24_000.0), self.w(13.0, 21.0));
            let i = self.fluss(kante(x, s), vec![], Ende::Fluss(0), [hb, hb], 0.0, 0.0, hb + 20.0);
            self.p.fluesse[i].kanal = true;
        }
    }

    /// some small lakes round a place, no large one
    fn seengruppe_klein(&mut self, x: f32, z: f32, a: f32, weite: f32, zahl: usize) {
        let (c, s) = einheit(a);
        let mut da = 0;
        for _ in 0..zahl * 12 {
            if da >= zahl {
                break;
            }
            let (u, v, l) = (self.w(-1.0, 1.0) * weite, self.w(-0.8, 0.8) * weite, self.w(280.0, 1100.0));
            let (b, w, t) = ((l * self.w(0.2, 0.7)).max(120.0), a + self.w(-0.6, 0.6), self.w(5.0, 14.0));
            da += usize::from(self.mulde(x + c * u - s * v, z + s * u + c * v, w, l, b, t));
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
            let von = if nord { (ox + innen * self.w(3000.0, 9000.0), -self.w(10_500.0, 13_500.0)) } else if self.ja(0.7) { kante(ox + innen * self.w(3500.0, 13_000.0), -1.0) } else { (ox + innen * self.w(4000.0, 15_000.0), -self.w(13_000.0, 24_000.0)) };
            let quelle = von.1 > Z0;
            let nach = match self.p.meer {
                Some(_) if haupt > 0 && self.ja(0.5) => Ende::Fluss(0),
                Some(_) => Ende::Meer,
                None if haupt > 0 && self.ja(0.35) => Ende::Fluss(0),
                None => Ende::Ort(kante(ox + innen * self.w(3000.0, 14_000.0), 1.0)),
            };
            let halb = [if quelle { 5.0 } else { self.w(8.0, 11.0) }, self.w(15.0, 22.0)];
            let (sp, al, aue) = (self.w(4.0, 9.0), self.w(0.7, 1.3), self.w(260.0, 600.0));
            let i = self.fluss(von, vec![], nach, halb, sp, al, aue);
            self.p.fluesse[i].platz = Some(k);
            self.p.fluesse[i].gefaelle = [0.00012, 0.006];
        }
    }
}

const _: () = assert!(X0 < 0.0 && X1 > OST);
