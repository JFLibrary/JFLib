// bild_land/haeuser/ruine -- what is left of a building: walls broken off with their layers open (bruch.rs), plaster inside, ends of floors, rafters where
// the walls still carry them, rubble with bricks and beams in it.  Up to where each wall stands: landstrich::ruinen, the same for the bodies.
//
//   Fluegel::ruine     a wing
//   haufen             a heap of rubble, sand, earth: any material
//   truemmer           single bricks about a place

use alloc::vec::Vec;

use landstrich::kirchenbau::{Form, Oeffnung};
use landstrich::ruinen::{self, an, tiefste, Haufen, DICK};
use landstrich::typen::{merkmal, Hausart, Trakt};

use super::bogen::{self, Kleid};
use super::bruch::{self, Bauart};
use super::farben;
use super::form::{einheit, kreuz, minus, wuerfel, Bauplatz, Muster, Rahmen, V};
use super::stoffe::{self, BALKEN, GLATT, TRUEMMER, ZIEGEL};
use super::wand::Fluegel;
use super::Stufe;

/// a heap on the ground: its middle (y its foot), a direction, half its length along it and across, its height
pub fn haufen(bp: &mut Bauplatz, o: V, u: (f32, f32), [a, b]: [f32; 2], hoch: f32, (st, m): Kleid, salz: u32, nah: bool) {
    let (n, k) = if nah { (14usize, 5usize) } else { (8, 2) };
    let ort = |i: usize, j: usize| -> V {
        let i = i % n;
        let (s, c) = landstrich::math::sin_cos(i as f32 * core::f32::consts::TAU / n as f32);
        let t = j as f32 / k as f32;
        let w = |q: u32| wuerfel(salz, q) - 0.5;
        // (its edge runs in and out, its slope is no even one)
        let r = t * (1.0 + 0.34 * w(i as u32)) + if j > 0 && j < k { 0.10 * w((40 + i * 7 + j) as u32) } else { 0.0 };
        let h = hoch * (1.0 - t * t * (1.6 - 0.6 * t)).max(0.0) * (1.0 + 0.45 * if j == 0 { 0.0 } else { w((90 + i * 5 + j) as u32) }) - if j == k { 0.12 } else { 0.0 };
        let (x, z) = (r * c * a + 0.18 * a * w(300) * (1.0 - t), r * s * b + 0.18 * b * w(301) * (1.0 - t));
        [o[0] + u.0 * x - u.1 * z, o[1] + h, o[2] + u.1 * x + u.0 * z]
    };
    let f = match m { Muster::Farbe(f) | Muster::Meter(f) => f };
    let muster = matches!(m, Muster::Meter(_));
    let netz = bp.netz(st);
    let anf = netz.0.len() as u32;
    for j in 0..=k {
        for i in 0..n {
            let p = ort(i, j);
            let nn = if j == 0 { [0.0, 1.0, 0.0] } else {
                let q = einheit(kreuz(minus(ort(i + 1, j), ort(i + n - 1, j)), minus(ort(i, j - 1), p)));
                if q[1] < 0.0 { [-q[0], -q[1], -q[2]] } else { q }
            };
            netz.0.push(p);
            netz.1.push(nn);
            // (from above: its pattern as wide as a field is, so over it turned back and forth)
            let v = (p[2] - o[2]) * u.0 - (p[0] - o[0]) * u.1 + 60.0;
            let v = v - (v / 9.0) as i32 as f32 * 9.0;
            let v = if v > 4.5 { 9.0 - v } else { v };
            netz.2.push(if muster { f.an((p[0] - o[0]) * u.0 + (p[2] - o[2]) * u.1 + 20.0, v) } else { f.mitte(p[0]) });
        }
    }
    let nr = |i: usize, j: usize| anf + (j * n + i % n) as u32;
    for j in 0..k {
        for i in 0..n {
            let (a, b, c, d) = (nr(i, j), nr(i + 1, j), nr(i + 1, j + 1), nr(i, j + 1));
            // (seen from above)
            if j > 0 { netz.3.extend([a, b, c]); }
            netz.3.extend([a, c, d]);
        }
    }
}

/// single pieces about a place: bricks, lumps of wall, a few beams; within a circle of r, the ground's height over it by `y`
pub fn truemmer(bp: &mut Bauplatz, o: V, r: f32, y: &dyn Fn(f32, f32) -> f32, ziegel: Muster, salz: u32) {
    let w = |k: u32| wuerfel(salz ^ 0x71C3, k);
    for i in 0..16 {
        let (s, c) = landstrich::math::sin_cos(w(7 * i) * core::f32::consts::TAU);
        let d = r * landstrich::math::sqrt(w(7 * i + 1));
        let (x, z) = (d * c, d * s);
        let (s, c) = landstrich::math::sin_cos(w(7 * i + 2) * 6.283);
        let gross = w(7 * i + 3) < 0.25;
        let k = if gross { [0.14 + 0.18 * w(7 * i + 4), 0.10 + 0.13 * w(7 * i + 5), 0.22] } else { [0.12, 0.057, 0.07] };
        // (one lies aslant: its box leans to one side)
        let h = y(x, z);
        let m = [o[0] + x, o[1] + h - 0.02, o[2] + z];
        let kipp = 0.5 * (w(7 * i + 6) - 0.5);
        let e = |p: f32, q: f32, t: f32| [m[0] + c * k[0] * p - s * k[1] * q, m[1] + t * k[2] + (p * kipp * k[0]).max(-0.05), m[2] + s * k[0] * p + c * k[1] * q];
        let st = if gross { super::stoffe::BRUCH } else { ZIEGEL };
        for (a, b, n) in [((-1.0, 1.0), (1.0, 1.0), [-s, 0.0, c]), ((1.0, -1.0), (-1.0, -1.0), [s, 0.0, -c]), ((1.0, 1.0), (1.0, -1.0), [c, 0.0, s]), ((-1.0, -1.0), (-1.0, 1.0), [-c, 0.0, -s])] {
            bp.wand(st, ziegel, &[e(a.0, a.1, -0.3), e(b.0, b.1, -0.3), e(b.0, b.1, 1.0), e(a.0, a.1, 1.0)], n, &[[0.0, 0.0], [k[0] * 2.0, 0.0], [k[0] * 2.0, k[2]], [0.0, k[2]]]);
        }
        bp.wand(st, ziegel, &[e(-1.0, 1.0, 1.0), e(1.0, 1.0, 1.0), e(1.0, -1.0, 1.0), e(-1.0, -1.0, 1.0)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [k[0] * 2.0, 0.0], [k[0] * 2.0, k[1] * 2.0], [0.0, k[1] * 2.0]]);
    }
}

/// a line with few places: from afar
fn grob(l: &[[f32; 2]], n: usize) -> Vec<[f32; 2]> {
    let (Some(a), Some(e)) = (l.first(), l.last()) else { return Vec::new() };
    (0..=n).map(|i| { let x = a[0] + (e[0] - a[0]) * i as f32 / n as f32; [x, an(l, x)] }).collect()
}

/// a line from x0 to x1 only
fn stueck(l: &[[f32; 2]], x0: f32, x1: f32) -> Vec<[f32; 2]> {
    let mut v = alloc::vec![[x0, an(l, x0)]];
    v.extend(l.iter().filter(|p| p[0] > x0 + 0.01 && p[0] < x1 - 0.01));
    v.push([x1, an(l, x1)]);
    v
}

impl Fluegel<'_> {
    /// what is left of a wing that burnt, or was a castle; `verdeckt(side)`: up to where closed neighbours hide all of a wall from outside
    pub fn ruine(&self, bp: &mut Bauplatz, teile: &[Trakt], i: usize, verdeckt: &dyn Fn(usize) -> f32) {
        let t = self.t;
        let rest = ruinen::rest(self.haus, teile, i);
        let (nah, fern) = (self.stufe == Stufe::Nah, self.stufe == Stufe::Fern);
        let y = self.null;
        let art = bruch::bauart(t, self.haus.art);
        let sch = bruch::schichten(t.fassade, art);
        let rund = t.hat(merkmal::RUND);
        let farbe = if t.farbe > 15 { farben::wand(t.fassade, t.farbe & 15, self.haus.wurf >> 3) } else { self.fach() };
        let k = |s, c| -> Kleid { if nah { (s, Muster::Meter(c)) } else { (GLATT, Muster::Farbe(c)) } };
        let kleid = k(stoffe::wandstoff(t.fassade), farbe);
        let kern = sch.iter().max_by(|a, b| a.tief.total_cmp(&b.tief)).map_or(farben::KAMIN, |s| match s.muster { Muster::Farbe(f) | Muster::Meter(f) => f });
        let ecken = bogen::vieleck(self.r.a.min(self.r.b), rest.seiten.len());
        for (n, w) in rest.seiten.iter().enumerate() {
            let s = if rund { bogen::seite(&self.r, &ecken, n) } else { self.r.seite(n) };
            // (where another wing's walls stand higher nobody sees it)
            let linie = if fern { grob(&w.linie, if rund { 1 } else { 3 }) } else if nah { w.linie.clone() } else { grob(&w.linie, if rund { 2 } else { ((0.65 * s.a) as usize).clamp(3, 6) }) };
            let loecher: Vec<(Oeffnung, f32)> = if fern { Vec::new() } else { w.loecher.iter().filter(|o| !self.knapp && tiefste(&linie, o.x - o.halb, o.x + o.halb) > o.scheitel() + 0.1).map(|o| (*o, 0.0)).collect() };
            // (farther off: a party wall behind a house that stands has no outside, nor beams on it)
            let zu = !nah && !fern && !rund && loecher.is_empty() && verdeckt(n) > y + w.linie.iter().chain(&linie).fold(f32::MIN, |a, p| a.max(p[1])) - 0.01;
            if !zu {
                bogen::wand_mit(bp, &s, y, kleid, self.tief - y, &linie, &loecher, 0.0, nah);
            }
            // ---- from inside: the same line, seen the other way round
            let si = Rahmen { o: s.p(0.0, 0.0, -DICK), u: (-s.u.0, -s.u.1), v: (-s.v.0, -s.v.1), ..s };
            let a1 = if rund { s.a * (1.0 - DICK / self.r.a.max(0.5)) } else { s.a - DICK };
            let mut gegen: Vec<[f32; 2]> = stueck(&linie, -a1, a1).iter().map(|p| [-p[0], p[1]]).collect();
            gegen.reverse();
            let gl: Vec<(Oeffnung, f32)> = loecher.iter().map(|(o, m)| (Oeffnung { x: -o.x, ..*o }, *m)).collect();
            bogen::wand_mit(bp, &si, y, kleid, -0.1, &gegen, &gl, 0.0, nah);
            let gerade = loecher.iter().all(|(o, _)| o.form == Form::Gerade);
            if !nah && gerade && !loecher.is_empty() {
                let (Muster::Farbe(f) | Muster::Meter(f)) = k(super::stoffe::WERKSTEIN, farben::STEIN).1;
                bogen::laibungen_weit(bp, &s, y, &loecher, &linie, DICK, f);
            }
            for (o, _) in &loecher {
                let l: Kleid = k(super::stoffe::WERKSTEIN, farben::STEIN);
                if !nah && gerade {
                    continue;
                }
                bogen::gewaende(bp, &s, y, o, &[[0.0, 0.0], [0.0, -DICK]], l, nah);
                let (st, m) = l;
                bp.wand(st, m, &[s.p(o.x - o.halb, y + o.unten, 0.0), s.p(o.x + o.halb, y + o.unten, 0.0), s.p(o.x + o.halb, y + o.unten, -DICK), s.p(o.x - o.halb, y + o.unten, -DICK)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0 * o.halb, 0.0], [2.0 * o.halb, DICK], [0.0, DICK]]);
            }
            if art == Bauart::Fachwerk && !zu && !fern && !self.knapp && !rund {
                self.fachwerkreste(bp, &s, &linie, &loecher);
            }
            // ---- where it broke
            let kante = if rund || n & 1 == 0 { linie.clone() } else { stueck(&linie, -s.a + DICK, s.a - DICK) };
            if nah {
                let zug: Vec<[f32; 2]> = kante.iter().rev().map(|p| [p[0], y + p[1]]).collect();
                bruch::kante(bp, &s, &zug, &sch, self.wurf ^ (n as u32) << 7);
                if self.haus.art == Hausart::Ruine && wuerfel(self.wurf, 610 + n as u32) < 0.55 && s.a > 1.5 {
                    let (x, h) = ((wuerfel(self.wurf, 620 + n as u32) - 0.5) * 1.2 * s.a, 1.0 + 2.4 * wuerfel(self.wurf, 630 + n as u32));
                    super::zierde::efeu(bp, &s, [x - 0.6 * h, x + 0.6 * h], [y - 0.2, y + h.min(tiefste(&linie, x - 0.3 * h, x + 0.3 * h).max(0.5))], n & 1 == 0);
                }
            } else {
                bogen::kante_weit(bp, &s, y, &kante, DICK, kern);
            }
        }
        if rund {
            // (its ground)
            let p: Vec<V> = ecken.iter().map(|c| self.r.p(0.92 * c[0], y + 0.05, 0.92 * c[1])).collect();
            let f = k(TRUEMMER, farben::GRASNARBE);
            for w in 1..p.len() - 1 {
                bp.wand(f.0, f.1, &[p[0], p[w], p[w + 1]], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0, 0.0], [1.0, 2.0]]);
            }
            return;
        }
        self.schutt(bp, &rest, k(TRUEMMER, farben::GRASNARBE));
    }

    /// the same from farther off: a post on each side of its windows in one piece from the ground up, a rail at each floor
    fn fachwerk_weit(&self, bp: &mut Bauplatz, s: &Rahmen, linie: &[[f32; 2]], loecher: &[(Oeffnung, f32)]) {
        let m = Muster::Farbe(self.balkenfach());
        let y = self.null;
        let mut brett = |x: [f32; 2], h: [f32; 2]| bp.wand(GLATT, m, &[s.p(x[0], y + h[0], 0.022), s.p(x[1], y + h[0], 0.022), s.p(x[1], y + h[1], 0.022), s.p(x[0], y + h[1], 0.022)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
        let mut pfosten: Vec<f32> = alloc::vec![-s.a + 0.09, s.a - 0.09];
        // (in its gable too)
        let mut riegel: Vec<f32> = (0..=self.t.geschosse).map(|g| g as f32 * self.hoch).collect();
        riegel.push((self.t.geschosse as f32 + 0.8) * self.hoch);
        for (o, _) in loecher {
            pfosten.extend([o.x - o.halb - 0.09, o.x + o.halb + 0.09]);
        }
        // (a wall without windows: one every so often)
        if loecher.is_empty() {
            let zahl = ((s.a / 1.25) as usize).max(1);
            pfosten.extend((1..zahl).map(|i| -s.a + 2.0 * s.a * i as f32 / zahl as f32));
        }
        for v in [&mut pfosten, &mut riegel] {
            v.sort_unstable_by(f32::total_cmp);
            v.dedup_by(|a, b| (*a - *b).abs() < 0.45);
        }
        for x in pfosten {
            let oben = tiefste(linie, (x - 0.09).max(-s.a), (x + 0.09).min(s.a));
            if oben > 0.4 {
                brett([x - 0.09, x + 0.09], [0.0, oben]);
            }
        }
        for h in riegel {
            // (as far as the wall stands there)
            let mut von: Option<f32> = None;
            for w in linie.windows(2) {
                let steht = w[0][1].min(w[1][1]) > h + 0.18;
                match (steht, von) {
                    (true, None) => von = Some(w[0][0]),
                    (false, Some(a)) => {
                        brett([a, w[0][0]], [h, h + 0.18]);
                        von = None;
                    }
                    _ => {}
                }
            }
            if let (Some(a), Some(e)) = (von, linie.last()) {
                brett([a, e[0]], [h, h + 0.18]);
            }
        }
    }

    /// the timber of a wall as far as it stands: posts beside its windows and between them, rails, braces at the corners
    fn fachwerkreste(&self, bp: &mut Bauplatz, s: &Rahmen, linie: &[[f32; 2]], loecher: &[(Oeffnung, f32)]) {
        if self.stufe != Stufe::Nah {
            return self.fachwerk_weit(bp, s, linie, loecher);
        }
        let f = Muster::Meter(self.balkenfach());
        let (t, y) = (self.t, self.null);
        const VOR: f32 = super::tiefe::BALKEN_VOR;
        let brett = |bp: &mut Bauplatz, p: [[f32; 2]; 4], n: [f32; 2]| {
            // (its face, the two edges one sees)
            let l = landstrich::math::sqrt((p[1][0] - p[0][0]) * (p[1][0] - p[0][0]) + (p[1][1] - p[0][1]) * (p[1][1] - p[0][1]));
            let e = |q: [f32; 2], b: f32| s.p(q[0], y + q[1], b);
            bp.wand(BALKEN, f, &p.map(|q| e(q, VOR)), s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [l, 0.0], [l, 0.18], [0.0, 0.18]]);
            for (a, b, z) in [(p[0], p[1], -1.0f32), (p[3], p[2], 1.0)] {
                bp.wand(BALKEN, f, &[e(a, 0.0), e(b, 0.0), e(b, VOR), e(a, VOR)], s.d(z * n[0], z * n[1], 0.0), &[[0.0, 0.0], [l, 0.0], [l, VOR], [0.0, VOR]]);
            }
        };
        let zahl = ((2.0 * s.a / 1.25) as usize).max(2);
        // (its gable too, in storeys a little lower)
        let voll = t.geschosse as f32 * self.hoch;
        let giebel = if linie.iter().any(|p| p[1] > voll + 0.4) { (t.dachhoch / 2.3) as usize + 1 } else { 0 };
        for g in 0..t.geschosse as usize + giebel {
            let im_giebel = g >= t.geschosse as usize;
            let (y0, y1) = if im_giebel { let k = (g - t.geschosse as usize) as f32; (voll + 2.3 * k, voll + 2.3 * (k + 1.0)) } else { (g as f32 * self.hoch, (g + 1) as f32 * self.hoch) };
            let mut orte: Vec<f32> = (0..=zahl).map(|i| -s.a + 0.09 + (2.0 * s.a - 0.18) * i as f32 / zahl as f32).collect();
            // (none through a window: beside it)
            let hier: Vec<&Oeffnung> = loecher.iter().map(|o| &o.0).filter(|o| o.unten < y1 && o.scheitel() > y0).collect();
            orte.retain(|x| !hier.iter().any(|o| (x - o.x).abs() < o.halb + 0.45));
            for o in &hier {
                orte.extend([o.x - o.halb - 0.09, o.x + o.halb + 0.09]);
            }
            orte.sort_unstable_by(f32::total_cmp);
            for x in &orte {
                let oben = tiefste(linie, (x - 0.1).max(-s.a), (x + 0.1).min(s.a)).min(y1);
                // (here and there a post stands on where the clay round it fell: charred, split at its end)
                let w = |k: u32| wuerfel(self.wurf, 3000 + 31 * g as u32 + 7 * k + ((x + s.a) * 9.0) as u32);
                if oben > y0 + 0.02 && oben < y1 - 0.25 && w(1) < 0.38 {
                    let l = (0.35 + 1.5 * w(2)).min(y1 - oben);
                    let neigt = 0.10 * (w(3) - 0.5) * l;
                    let (a, e) = (s.p(*x, y + oben - 0.35, -0.09), s.p(x + neigt, y + oben + l, -0.09));
                    let f = if w(4) < 0.6 { farben::RUSS } else { farben::HOLZ_DUNKEL };
                    bp.stab(BALKEN, f, a, e, 0.16);
                    bp.stab(GLATT, f, s.p(x + neigt - 0.035, y + oben + l - 0.02, -0.07), s.p(x + 1.3 * neigt - 0.04, y + oben + l + 0.10 + 0.22 * w(5), -0.07), 0.07);
                }
                if oben > y0 + 0.3 {
                    brett(bp, [[x + 0.09, y0], [x + 0.09, oben], [x - 0.09, oben], [x - 0.09, y0]], [-1.0, 0.0]);
                }
            }
            for w in orte.windows(2) {
                let (a, e) = (w[0] + 0.09, w[1] - 0.09);
                if e - a < 0.12 {
                    continue;
                }
                let steht = tiefste(linie, a, e);
                let offen = hier.iter().find(|o| o.x > a && o.x < e);
                let riegel: [f32; 3] = match offen { Some(o) => [y0, o.unten - 0.18, o.scheitel()], None => [y0, y0 + 0.52 * self.hoch, y0 + 0.52 * self.hoch] };
                for h in &riegel[..if offen.is_some() { 3 } else { 2 }] {
                    if *h + 0.18 < steht {
                        brett(bp, [[a, *h], [e, *h], [e, h + 0.18], [a, h + 0.18]], [0.0, 1.0]);
                    }
                }
                if offen.is_none() && (a < -s.a + 0.4 || e > s.a - 0.4) && steht > y1 - 0.05 {
                    let d = if a < -s.a + 0.4 { 1.0f32 } else { -1.0 };
                    let (u, o) = if d > 0.0 { (a, e) } else { (e, a) };
                    let q = 0.10 * d;
                    brett(bp, [[u - q, y0 + 0.18], [o - q, y1 - 0.02], [o + q, y1 - 0.02], [u + q, y0 + 0.18]], [d, 0.0]);
                }
            }
        }
    }

    /// the ground inside, the rubble on it and before its walls
    fn schutt(&self, bp: &mut Bauplatz, rest: &ruinen::Rest, k: Kleid) {
        let (r, y) = (&self.r, self.null);
        let nah = self.stufe == Stufe::Nah;
        let (a, b) = (r.a - DICK, r.b - DICK);
        // (in pieces no larger than a colour's field)
        let n = if nah { (2.0 * b / 4.0) as usize + 1 } else { 1 };
        for i in 0..n {
            let (z0, z1) = (-b + 2.0 * b * i as f32 / n as f32, -b + 2.0 * b * (i + 1) as f32 / n as f32);
            bp.wand(k.0, k.1, &[r.p(-a, y + 0.06, z0), r.p(a, y + 0.06, z0), r.p(a, y + 0.06, z1), r.p(-a, y + 0.06, z1)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, z1 - z0], [0.0, z1 - z0]]);
        }
        let t = self.t;
        let m = [r.o[0] - t.x, 0.0, r.o[2] - t.z];
        for (j, h) in ruinen::haufen(t, rest).iter().enumerate() {
            let Haufen { m: p, u, halb, hoch } = *h;
            let innen = j == 0;
            let o = [m[0] + p.0, if innen { y } else { self.tief.max(y - 1.2) }, m[2] + p.1];
            haufen(bp, o, u, halb, hoch + if innen { 0.0 } else { y - o[1] }, k, self.wurf ^ j as u32, nah);
            if nah {
                let hoehe = |x: f32, z: f32| -> f32 {
                    let (u0, v0) = (x * u.0 + z * u.1, z * u.0 - x * u.1);
                    let q = landstrich::math::sqrt((u0 / halb[0]) * (u0 / halb[0]) + (v0 / halb[1]) * (v0 / halb[1])).min(1.0);
                    (hoch * (1.0 - q * q * (1.6 - 0.6 * q))).max(0.02)
                };
                let ziegel = match bruch::bauart(t, self.haus.art) { Bauart::Stein => Muster::Meter(self.fach()), Bauart::Beton => Muster::Meter(farben::BETON), _ => Muster::Meter(farben::KAMIN) };
                truemmer(bp, [o[0], y, o[2]], 0.9 * halb[0].min(halb[1]), &hoehe, ziegel, self.wurf ^ 77 ^ j as u32);
            }
        }
    }
}
