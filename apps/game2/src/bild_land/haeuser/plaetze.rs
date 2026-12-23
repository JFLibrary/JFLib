// bild_land/haeuser/plaetze -- what is painted or laid on a ground: the lines of a pitch and of tennis courts, the bays of a car park, the rim of
// a pool, the landing place of the barracks.  Each is a narrow ground of its own over the other (flaechen::legen)

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::siedlung::geo::{drin, kasten};
use landstrich::typen::{Grund, P};

use super::farben::{self, Fach};
use super::flaechen::{legen, Lage, Netzboden};
use super::form::wurzel;
use crate::bild_weite::Netz;

/// strips of one colour on the grid
pub struct Strich<'a, 'b> {
    pub m: &'a mut Netz,
    pub b: &'a mut Netzboden<'b>,
    pub hub: f32,
    pub seite: f32,
    pub um: f32,
    pub farbe: Fach,
}

impl Strich<'_, '_> {
    pub fn flaeche(&mut self, p: &[P]) {
        legen(self.m, self.b, p, self.hub, Lage { o: (0.0, 0.0), u: (1.0, 0.0), mal: 0.0, fest: Some(self.farbe.mitte(3.0)) }, self.seite, self.um);
    }

    pub fn linie(&mut self, a: P, b: P, breit: f32) {
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let l = wurzel(dx * dx + dz * dz);
        if l < 0.01 {
            return;
        }
        let (nx, nz) = (-dz / l * 0.5 * breit, dx / l * 0.5 * breit);
        self.flaeche(&[(a.0 + nx, a.1 + nz), (b.0 + nx, b.1 + nz), (b.0 - nx, b.1 - nz), (a.0 - nx, a.1 - nz)]);
    }

    fn ring(&mut self, m: P, r: f32, breit: f32, n: usize) {
        let e = |i: usize, r: f32| { let w = i as f32 * core::f32::consts::TAU / n as f32; (m.0 + r * cos(w), m.1 + r * sin(w)) };
        for i in 0..n {
            self.flaeche(&[e(i, r - 0.5 * breit), e(i + 1, r - 0.5 * breit), e(i + 1, r + 0.5 * breit), e(i, r + 0.5 * breit)]);
        }
    }
}

/// is there something to draw on it
pub fn hat(g: Grund) -> bool {
    matches!(g, Grund::Sportplatz | Grund::Tennisplatz | Grund::Parkplatz | Grund::Becken)
}

/// what belongs on a ground `p` of this kind; `breit`: how broad a line is
pub fn zeichnen(s: &mut Strich, art: Grund, p: &[P], breit: f32) {
    if p.len() < 3 {
        return;
    }
    let k = kasten(p);
    let v = (-k.u.1, k.u.0);
    let o = |a: f32, b: f32| (k.m.0 + k.u.0 * a + v.0 * b, k.m.1 + k.u.1 * a + v.1 * b);
    let rechteck = |s: &mut Strich, a0: f32, a1: f32, b0: f32, b1: f32| {
        for (x, y) in [((a0, b0), (a1, b0)), ((a1, b0), (a1, b1)), ((a1, b1), (a0, b1)), ((a0, b1), (a0, b0))] {
            s.linie(o(x.0, x.1), o(y.0, y.1), breit);
        }
    };
    match art {
        Grund::Sportplatz if p.len() == 4 => {
            let (a, b) = (0.5 * k.lang - 0.03 * k.lang, 0.5 * k.kurz - 0.04 * k.kurz);
            rechteck(s, -a, a, -b, b);
            s.linie(o(0.0, -b), o(0.0, b), breit);
            // (as large as the pitch allows)
            let g = (k.lang / 105.0).min(k.kurz / 68.0);
            s.ring(o(0.0, 0.0), 9.15 * g, breit, 24);
            if k.lang > 50.0 {
                for q in [-1.0f32, 1.0] {
                    for (tief, halb) in [(16.5 * g, 20.15 * g), (5.5 * g, 9.16 * g)] {
                        let (x0, x1) = (q * a, q * (a - tief));
                        s.linie(o(x0, -halb), o(x1, -halb), breit);
                        s.linie(o(x1, -halb), o(x1, halb), breit);
                        s.linie(o(x1, halb), o(x0, halb), breit);
                    }
                }
            }
        }
        Grund::Tennisplatz => {
            // ---- as many courts as go beside each other, each 10.97 x 23.77
            let quer = k.kurz >= 30.0;
            let (lang, tief) = if quer { (k.lang, k.kurz) } else { (k.kurz, k.lang) };
            let zahl = (lang / 17.5) as i32;
            if tief < 28.0 || zahl < 1 {
                return;
            }
            let je = lang / zahl as f32;
            for i in 0..zahl {
                let x = (i as f32 + 0.5) * je - 0.5 * lang;
                let q = |a: f32, b: f32| if quer { o(x + a, b) } else { o(b, x + a) };
                let (w, h) = (5.485, 11.885);
                for (a, b) in [((-w, -h), (w, -h)), ((w, -h), (w, h)), ((w, h), (-w, h)), ((-w, h), (-w, -h)), ((-4.115, -h), (-4.115, h)), ((4.115, -h), (4.115, h)), ((-4.115, -6.4), (4.115, -6.4)), ((-4.115, 6.4), (4.115, 6.4)), ((0.0, -6.4), (0.0, 6.4)), ((-w - 0.9, 0.0), (w + 0.9, 0.0))] {
                    s.linie(q(a.0, a.1), q(b.0, b.1), breit * 0.7);
                }
            }
        }
        Grund::Parkplatz => {
            // (as the crate parks the cars: siedlung/viertel.rs parkplatz)
            let reihen = ((k.kurz / 8.2) as i32).max(1);
            let plaetze = (k.lang / 2.7) as i32;
            for r in 0..reihen {
                let y = ((r as f32 + 0.5) / reihen as f32 - 0.5) * k.kurz;
                for i in 0..=plaetze {
                    let x = i as f32 * 2.7 - 0.5 * k.lang;
                    let (a, b) = (o(x, y - 2.5), o(x, y + 2.5));
                    if drin(p, a) && drin(p, b) {
                        s.linie(a, b, breit);
                    }
                }
            }
        }
        Grund::Becken => {
            // ---- its rim; lanes where one swims
            if p.len() == 4 && k.lang > 20.0 && k.kurz > 10.0 {
                let bahnen = (k.kurz / 2.5) as i32;
                let f = core::mem::replace(&mut s.farbe, farben::BLAU);
                for i in 1..bahnen {
                    let y = (i as f32 / bahnen as f32 - 0.5) * k.kurz;
                    s.linie(o(-0.5 * k.lang + 1.0, y), o(0.5 * k.lang - 1.0, y), breit);
                }
                s.farbe = f;
            }
            let f = core::mem::replace(&mut s.farbe, farben::STEIN_HELL);
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                // (each a little longer: they meet at the corners)
                let (dx, dz) = (b.0 - a.0, b.1 - a.1);
                let k = 0.38 / wurzel(dx * dx + dz * dz).max(0.1);
                s.linie((a.0 - dx * k, a.1 - dz * k), (b.0 + dx * k, b.1 + dz * k), 0.8);
            }
            s.farbe = f;
        }
        _ => {}
    }
}

/// where a helicopter comes down: a ring, an H
pub fn landeplatz(s: &mut Strich, m: P, r: f32) {
    s.ring(m, 0.50 * r, 0.45, 28);
    for x in [-1.0f32, 1.0] {
        s.linie((m.0 + x * 0.13 * r, m.1 - 0.2 * r), (m.0 + x * 0.13 * r, m.1 + 0.2 * r), 0.8);
    }
    s.linie((m.0 - 0.13 * r, m.1), (m.0 + 0.13 * r, m.1), 0.8);
}

/// a pitch's nets, a court's: upright sheets (from, to), how high
pub fn netze(art: Grund, p: &[P]) -> Vec<(P, P, f32)> {
    let mut out = Vec::new();
    if art == Grund::Tennisplatz && p.len() >= 3 {
        let k = kasten(p);
        let v = (-k.u.1, k.u.0);
        let quer = k.kurz >= 30.0;
        let (lang, tief) = if quer { (k.lang, k.kurz) } else { (k.kurz, k.lang) };
        let zahl = if tief < 28.0 { 0 } else { (lang / 17.5) as i32 };
        for i in 0..zahl {
            let x = (i as f32 + 0.5) * lang / zahl as f32 - 0.5 * lang;
            let o = |a: f32| { let (a, b) = if quer { (x + a, 0.0) } else { (0.0, x + a) }; (k.m.0 + k.u.0 * a + v.0 * b, k.m.1 + k.u.1 * a + v.1 * b) };
            out.push((o(-6.4), o(6.4), 1.0));
        }
    }
    out
}
