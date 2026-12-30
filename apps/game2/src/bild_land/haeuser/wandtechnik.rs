//! What a wall without windows has all the same: a steel door with its lamp and its warning, louvres that let the heat out, a band of glass blocks in a high
//! one, pipes and trays along it.  Transformer houses, a pit's shaft hall, pump houses, boiler houses.

use alloc::vec::Vec;

use landstrich::typen::{merkmal, Hausart};

use super::farben;
use super::form::{wuerfel, Bauplatz, Muster, Rahmen};
use super::stoffe::{BETON, GLATT, WELLE};
use super::wand::Fluegel;
use super::Stufe;

impl Fluegel<'_> {
    fn ist_technik(&self) -> bool {
        self.t.ab < 0.05 && !self.t.hat(merkmal::RUND) && matches!(self.haus.art, Hausart::Umspannwerk | Hausart::Foerderturm | Hausart::Kraftwerk | Hausart::Steinbruch | Hausart::Biogas | Hausart::Sendemast | Hausart::Gasometer | Hausart::Halle | Hausart::Fabrik | Hausart::Saegewerk | Hausart::Wasserturm | Hausart::Bergstation)
    }

    /// (a wall `s`, its side n, from y0 to y1, that has no windows)
    pub(super) fn technik(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, [y0, y1]: [f32; 2]) {
        if !self.ist_technik() || y1 - y0 < 2.1 || s.a < 0.8 || self.stufe == Stufe::Fern || self.knapp {
            return;
        }
        let nah = self.stufe == Stufe::Nah;
        let z = |k: u32| wuerfel(self.wurf ^ 0x7EC4, k + 8 * n as u32);
        let mut platz: Vec<[f32; 2]> = Vec::new();
        // ---- the door
        if n == 0 && !self.t.hat(merkmal::TORE) && !self.t.hat(merkmal::TUER) {
            let halb = if s.a > 2.2 { 0.95f32 } else { 0.50 };
            let x = (z(0) - 0.5) * 2.0 * (s.a - halb - 0.5).max(0.0);
            let hoch = 2.05f32.min(y1 - y0 - 0.15);
            let f = [farben::STAHL, farben::GRAU, farben::GRUEN, farben::STAHL_DUNKEL][(z(1) * 4.0) as usize & 3];
            self.leiste(bp, s, [x - halb - 0.08, x + halb + 0.08], [y0 - 0.02, y0 + hoch + 0.08], 0.05, farben::STAHL_DUNKEL);
            for (a, e) in if halb > 0.6 { [(x - halb, x - 0.01), (x + 0.01, x + halb)] } else { [(x - halb, x + halb), (x, x)] } {
                if e - a < 0.1 {
                    continue;
                }
                bp.kasten(if nah { WELLE } else { GLATT }, if nah { Muster::Meter(f) } else { Muster::Farbe(f) }, s.p(0.5 * (a + e), y0, 0.05), s.u, s.v, [0.5 * (e - a), 0.03], [0.0, hoch], false);
                if nah {
                    // (slits below and above, a handle)
                    for h in [0.16f32, hoch - 0.42] {
                        self.lamellen(bp, s, [a + 0.10, e - 0.10], [y0 + h, y0 + h + 0.26], 0.085, 4);
                    }
                    bp.stab(GLATT, farben::SILBER, s.p(e - 0.09, y0 + 0.92, 0.12), s.p(e - 0.09, y0 + 1.16, 0.12), 0.03);
                }
            }
            if nah {
                // (a warning: a yellow triangle; a lamp in its cage; the step)
                let m = |a: f32, b: f32| s.p(x - 0.5 * halb + a, y0 + 1.46 + b, 0.088);
                bp.wand(GLATT, Muster::Farbe(farben::SCHWARZ), &[m(-0.13, -0.07), m(0.13, -0.07), m(0.0, 0.16)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 3]);
                let m = |a: f32, b: f32| s.p(x - 0.5 * halb + a, y0 + 1.46 + b, 0.092);
                bp.wand(GLATT, Muster::Farbe(farben::GELB), &[m(-0.10, -0.053), m(0.10, -0.053), m(0.0, 0.125)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 3]);
                bp.kasten(GLATT, Muster::Farbe(farben::SCHWARZ), s.p(x, y0 + hoch + 0.20, 0.07), s.u, s.v, [0.11, 0.07], [0.0, 0.09], true);
                bp.kasten(GLATT, Muster::Farbe(farben::WEISS), s.p(x, y0 + hoch + 0.15, 0.07), s.u, s.v, [0.09, 0.05], [0.0, 0.05], true);
                // (steps, as many as its sill is high)
                let stufen = (((y0 - self.null) / 0.19) as usize + 1).min(5);
                for i in 0..stufen {
                    let tiefe = 0.5 * (0.70 + 0.29 * i as f32);
                    bp.kasten(BETON, Muster::Meter(farben::BETON), s.p(x, 0.0, tiefe), s.u, s.v, [halb + 0.25, tiefe], [self.tief, y0 - 0.03 - 0.18 * i as f32], false);
                }
            }
            platz.push([x - halb - 0.3, x + halb + 0.3]);
        }
        let frei = |p: &[[f32; 2]], a: f32, e: f32| p.iter().all(|q| e < q[0] || a > q[1]);
        // ---- louvres: one for every five metres or so
        let zahl = ((s.a / 2.4) as usize).clamp(1, 6);
        let je = 2.0 * s.a / zahl as f32;
        for i in 0..zahl {
            if z(20 + i as u32) > 0.62 {
                continue;
            }
            let x = -s.a + je * (i as f32 + 0.5);
            let halb = (0.30 * je).min(0.85);
            let (u, o) = if y1 - y0 > 4.6 { (2.6f32, 3.7) } else { (y1 - y0 - 0.95, y1 - y0 - 0.30) };
            if u < 0.4 || !frei(&platz, x - halb, x + halb) {
                continue;
            }
            if nah {
                self.leiste(bp, s, [x - halb - 0.06, x + halb + 0.06], [y0 + u - 0.06, y0 + o + 0.06], 0.045, farben::STAHL);
                self.lamellen(bp, s, [x - halb, x + halb], [y0 + u, y0 + o], 0.05, ((o - u) / 0.11) as usize);
            } else {
                self.stueck(bp, s, (GLATT, Muster::Farbe(farben::STAHL_DUNKEL)), [x - halb, x + halb], [y0 + u, y0 + o], 0.02);
            }
        }
        // ---- a high one: panes all along under its eaves
        if y1 - y0 > 6.5 && s.a > 1.5 {
            let (u, o) = (y1 - 2.1, y1 - 0.9);
            let (a, e) = (-s.a + 0.7, s.a - 0.7);
            self.stueck(bp, s, (GLATT, Muster::Farbe(farben::GLAS)), [a, e], [u, o], 0.03);
            let felder = (((e - a) / 1.1) as usize).max(1);
            if nah {
                for i in 0..=felder {
                    let x = a + (e - a) * i as f32 / felder as f32;
                    bp.stab(GLATT, farben::STAHL_HELL, s.p(x, u, 0.05), s.p(x, o, 0.05), 0.06);
                }
                for h in [u, 0.5 * (u + o), o] {
                    bp.stab(GLATT, farben::STAHL_HELL, s.p(a, h, 0.05), s.p(e, h, 0.05), 0.06);
                }
            }
        }
        // ---- cables out of the ground into a duct of zinc sheet, a strap over it now and then
        if nah && n != 0 && s.a > 1.6 && z(40) < 0.5 {
            let x = s.a - 0.55;
            let unten = y0 + 0.45;
            for (d, r) in [(0.0f32, 0.022f32), (0.06, 0.016), (0.11, 0.016)] {
                bp.rohr(GLATT, farben::SCHWARZ, s.p(x + d, self.tief, 0.05), s.p(x + d, unten + 0.05, 0.05), [r, r], 5);
            }
            bp.kasten(GLATT, Muster::Farbe(farben::STAHL_HELL), s.p(x + 0.05, 0.0, 0.05), s.u, s.v, [0.10, 0.05], [unten, y1 - 0.25], true);
            for i in 0..((y1 - 0.4 - unten) / 1.3) as usize {
                bp.kasten(GLATT, Muster::Farbe(farben::STAHL), s.p(x + 0.05, unten + 0.3 + 1.3 * i as f32, 0.055), s.u, s.v, [0.14, 0.055], [0.0, 0.04], true);
            }
        }
    }

    /// slats that slope outwards, dark between them
    fn lamellen(&self, bp: &mut Bauplatz, s: &Rahmen, [a, e]: [f32; 2], [u, o]: [f32; 2], b: f32, zahl: usize) {
        let zahl = zahl.clamp(2, 14);
        self.stueck(bp, s, (GLATT, Muster::Farbe(farben::SCHWARZ)), [a, e], [u, o], b);
        let je = (o - u) / zahl as f32;
        for i in 0..zahl {
            let y = u + je * i as f32;
            let p = |x: f32, h: f32, v: f32| s.p(x, y + h, b + v);
            bp.wand(GLATT, Muster::Farbe(farben::STAHL_HELL), &[p(a, 0.12 * je, 0.045), p(e, 0.12 * je, 0.045), p(e, 0.86 * je, 0.004), p(a, 0.86 * je, 0.004)], super::form::einheit(s.d(0.0, 0.05, 0.10)), &[[0.0; 2]; 4]);
        }
    }
}
