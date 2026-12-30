// bild_land/haeuser/werkbau -- the walls of works, engine sheds, halls of brick: tall windows with bars set into real holes under flat arches of bricks on
// edge, strips of wall between the bays, a cornice of teeth under the roof.
//
//   werkgeschoss     a storey of such a wall, near by

use alloc::vec::Vec;

use landstrich::kirchenbau::{Form, Oeffnung};
use landstrich::typen::{merkmal, Fassade};

use super::bogen::{self, Kleid};
use super::dach::hat_giebel;
use super::farben;
use super::fenster::{masse, Art};
use super::form::{Bauplatz, Muster, Rahmen};
use super::stoffe::{GLATT, WERKSTEIN, ZIEGEL};
use super::wand::Fluegel;

impl Fluegel<'_> {
    /// `da`: is there a window in bay i
    #[allow(clippy::too_many_arguments)]
    pub(super) fn werkgeschoss(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, g: u32, [y0, y1]: [f32; 2], zahl: u32, tuer: Option<u32>, da: &dyn Fn(u32) -> bool) {
        let t = self.t;
        let wand = self.stoff();
        let h = y1 - y0;
        let m = masse(Art::Werk);
        let feld = 2.0 * s.a / zahl as f32;
        let hw = (m.halb * feld).min(m.halb * m.feld * 1.12);
        let ziegel = matches!(t.fassade, Fassade::Backstein | Fassade::Klinker);
        let x = |i: u32| -s.a + (i as f32 + 0.5) * feld;
        let stich = 0.30f32;
        let loch = |i: u32| Oeffnung { x: x(i), halb: hw, unten: m.unten * h, kaempfer: m.oben * h - stich * hw, form: Form::Flach(stich) };
        let fenster: Vec<(u32, Oeffnung)> = (0..zahl).filter(|i| tuer != Some(*i) && da(*i)).map(|i| (i, loch(i))).collect();
        let loecher: Vec<(Oeffnung, f32)> = fenster.iter().map(|q| (q.1, 0.0)).collect();
        bogen::wand(bp, s, y0, wand, 0.0, &[[-s.a, h], [s.a, h]], &loecher, 0.0);
        // ---- each window: its reveal, its bars, the arch over it, a sill
        let rand: Kleid = if ziegel { (ZIEGEL, Muster::Meter(farben::KAMIN)) } else { (GLATT, Muster::Farbe(if t.fassade == Fassade::Beton { farben::BETON_DUNKEL } else { farben::STEIN })) };
        for (i, o) in &fenster {
            bogen::gewaende(bp, s, y0, o, &[[0.0, 0.0], [0.0, -0.26]], (GLATT, Muster::Farbe(bogen::farbe(wand))), true);
            let b = self.fenster(Art::Werk, [2.0 * hw, o.scheitel() - o.unten], self.bucht(n, g, *i));
            bogen::scheibe_ganz(bp, s, y0, o, -0.25, b, true);
            let kopf = Oeffnung { unten: o.kaempfer - 0.02, ..*o };
            bogen::gewaende(bp, s, y0, &kopf, &[[0.27, 0.0], [0.27, 0.035], [0.0, 0.035], [0.0, 0.0]], rand, true);
            bogen::sohle(bp, s, y0, o, 0.04, 0.24, 0.10, (GLATT, Muster::Farbe(farben::STEIN)));
        }
        if let Some(i) = tuer {
            self.tuer(bp, s, x(i), y0, h, 0.03);
        }
        if !matches!(t.fassade, Fassade::Backstein | Fassade::Klinker | Fassade::Putz) || h < 3.8 {
            return;
        }
        // ---- strips between the bays; the topmost storey has the cornice
        let tore = n == 0 && g == 0 && t.hat(merkmal::TORE);
        let letzte = g + 1 == t.geschosse as u32;
        let giebel = hat_giebel(t, n);
        let fuss = if g == 0 { 0.0 } else { 0.10 };
        let oben = if letzte && !giebel { h - 0.62 } else { h };
        let b = (0.5 * feld - hw - 0.32).clamp(0.12, 0.34);
        for i in 0..=zahl {
            let q = (-s.a + i as f32 * feld).max(-s.a + b).min(s.a - b);
            // (two windows of a wide hall share one)
            if i != 0 && i != zahl && (i % if feld < 3.4 { 2 } else { 1 } != 0 || tore && self.im_tor(s, q)) || tuer.is_some_and(|d| (x(d) - q).abs() < b + 0.9) {
                continue;
            }
            bogen::lisene(bp, s, y0, [q - b, q + b], [fuss, oben], 0.11, wand, false);
            if g == 0 {
                bogen::lisene(bp, s, y0, [q - b - 0.04, q + b + 0.04], [-0.3, 0.42], 0.16, (WERKSTEIN, Muster::Meter(farben::STEIN)), true);
            }
        }
        if letzte && !giebel {
            // (a band out to the strips' face, teeth under it, a slab on it)
            bogen::lisene(bp, s, y0, [-s.a, s.a], [oben, h - 0.06], 0.11, wand, false);
            let je = if ziegel { 0.40 } else { 0.8 };
            let zahl = (2.0 * s.a / je) as usize;
            for i in 0..zahl {
                let q = -s.a + 2.0 * s.a * (i as f32 + 0.5) / zahl as f32;
                bp.kasten(GLATT, Muster::Farbe(bogen::farbe(wand)), s.p(q, y0 + oben, 0.05), s.u, s.v, [0.25 * je, 0.055], [-0.20, 0.0], true);
            }
            bogen::lisene(bp, s, y0, [-s.a, s.a], [h - 0.20, h - 0.08], 0.19, (GLATT, Muster::Farbe(if ziegel { farben::KAMIN } else { farben::STEIN })), true);
        } else if !letzte {
            bogen::lisene(bp, s, y0, [-s.a, s.a], [h - 0.12, h + 0.10], 0.15, (GLATT, Muster::Farbe(if ziegel { farben::KAMIN } else { farben::STEIN })), true);
        }
    }
}
