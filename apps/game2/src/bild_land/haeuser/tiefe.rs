// bild_land/haeuser/tiefe -- what gives a front its depth: how far its windows lie back, what stands out of it, what hangs over it.
// (Its flat traces, its small things: zierde.rs.  Called from wand.rs and dach.rs; each function is one part of a front and asks for nothing but the
// wing and the wall's frame, so another one is a function here and a line there.)
//
//   rueckt            how far back a window lies
//   traufgesims       the cornice under the eaves, on brackets at houses of 1890
//   fugen             the courses of a ground floor of dressed stone
//   strassenbalkon    balconies of iron and stone to the street
//   sparren, rinne    a roof's edge: rafters' ends, the gutter

use landstrich::typen::{merkmal, Dachform, Fassade, Hausart};

use super::dach::{hat_giebel, Dach};
use super::farben;
use super::fenster::{masse, Art};
use super::form::{wuerfel, Bauplatz, Muster, Rahmen};
use super::stoffe::GLATT;
use super::wand::Fluegel;
use super::Stufe;

/// how far the foot of a house stands out (m)
pub const SOCKEL_VOR: f32 = 0.08;

impl Fluegel<'_> {
    /// how far back a window of this kind lies in its wall (m)
    pub fn rueckt(&self, art: Art) -> f32 {
        match art {
            Art::Hoch => 0.27,
            Art::Klein | Art::Stall => if matches!(self.t.fassade, Fassade::Bruchstein | Fassade::Sandstein) { 0.32 } else { 0.21 },
            Art::Platte | Art::Band => 0.13,
            Art::Loggia => 1.10,
            _ => 0.17,
        }
    }

    /// how high something may reach that stands `vor` before the wall under this roof's eaves
    fn unter_dach(&self, vor: f32, y1: f32) -> f32 {
        let t = self.t;
        let k = self.r.laengs(t.laengs);
        let steigt = match t.dach {
            Dachform::Sattel | Dachform::Krueppelwalm | Dachform::Walm | Dachform::Zelt => t.dachhoch / k.b.max(0.5),
            Dachform::Pult => t.dachhoch / (2.0 * self.r.b).max(0.5),
            Dachform::Mansarde => 0.6,
            _ => 0.0,
        };
        y1 - 0.13 - vor * steigt
    }

    /// is it a front with ornament: a town house's of 1890
    fn reich(&self) -> bool {
        self.stil.art == Art::Hoch && matches!(self.t.fassade, Fassade::Putz | Fassade::Backstein | Fassade::Klinker | Fassade::Sandstein)
    }

    /// the cornice under the eaves: a board at a plain house; at a rich one two steps on brackets
    pub fn traufgesims(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, y1: f32) {
        let t = self.t;
        if hat_giebel(t, n) || t.dach == Dachform::Ohne || s.a < 1.5 {
            return;
        }
        if !self.reich() {
            if matches!(self.stil.art, Art::Klein | Art::Zwei) && matches!(t.fassade, Fassade::Putz | Fassade::Backstein | Fassade::Klinker | Fassade::Sandstein) {
                let o = self.unter_dach(0.12, y1);
                self.leiste(bp, s, [-s.a, s.a], [o - 0.20, o], 0.12, farben::STEIN_HELL);
            }
            return;
        }
        let f = if self.haus.wurf & 0x700 == 0 { farben::WEISS } else { farben::STEIN_HELL };
        // (under a flat roof there is room for a broad one)
        let weit: f32 = if t.dach == Dachform::Flach { 0.42 } else { 0.20 };
        let o = self.unter_dach(weit, y1);
        // (no lower than the frames of the highest windows)
        let (art, zahl) = self.felder(s, n, t.geschosse as u32 - 1);
        let mass = masse(art);
        let unten = y1 - (1.0 - mass.oben) * self.hoch + 0.15;
        if o - unten < 0.08 {
            return;
        }
        self.leiste(bp, s, [-s.a, s.a], [(o - 0.17).max(unten), o], weit, f);
        if o - 0.17 > unten + 0.06 {
            self.leiste(bp, s, [-s.a, s.a], [(o - 0.29).max(unten), o - 0.17], 0.6 * weit, f);
        }
        if n != 0 {
            return;
        }
        // ---- its brackets: two on each pier between the windows, one where it is narrow
        let feld = 2.0 * s.a / zahl as f32;
        let hw = (mass.halb * feld).min(mass.halb * mass.feld * 1.12);
        let pfeiler = feld - 2.0 * hw - 0.34;
        let m = Muster::Farbe(f);
        for i in 0..2 * (zahl + 1) {
            let mitte = -s.a + (i / 2) as f32 * feld;
            let seite = if i & 1 == 0 { -1.0f32 } else { 1.0 };
            let x = mitte + seite * if pfeiler > 0.62 { 0.27 * pfeiler } else { 0.0 };
            if pfeiler < 0.22 || pfeiler <= 0.62 && i & 1 == 1 || x.abs() > s.a - 0.09 {
                continue;
            }
            let (x0, x1, v) = (x - 0.08, x + 0.08, 0.55 * weit + 0.02);
            // (its face runs back downwards)
            let (oben, unten) = ((o - 0.17).min(o - 0.29).max(unten), o - 0.66);
            bp.wand(GLATT, m, &[s.p(x0, unten, 0.02), s.p(x1, unten, 0.02), s.p(x1, oben, v), s.p(x0, oben, v)], s.d(0.0, -0.4, 0.9), &[[0.0; 2]; 4]);
            for (x, d) in [(x0, -1.0f32), (x1, 1.0)] {
                bp.wand(GLATT, m, &[s.p(x, unten, 0.0), s.p(x, oben, v), s.p(x, oben, 0.0)], s.d(d, 0.0, 0.0), &[[0.0; 2]; 3]);
            }
        }
    }

    /// the courses of a rich house's ground floor: dark joints round its windows and its door
    #[allow(clippy::too_many_arguments)]
    pub fn fugen(&self, bp: &mut Bauplatz, s: &Rahmen, [zahl, tuer]: [u32; 2], hw: f32, [y0, y1]: [f32; 2], [fu, fo]: [f32; 2]) {
        if !self.reich() || self.t.geschosse < 3 || wuerfel(self.haus.wurf, 610) > 0.55 {
            return;
        }
        let feld = 2.0 * s.a / zahl as f32;
        let m = Muster::Farbe(farben::SOCKEL);
        let (halb, hoch) = self.tuermass(self.hoch);
        let mut y = y0 + 0.84;
        while y < y1 - 0.16 {
            // (from the last hole's edge to the next one's)
            let mut ab = -s.a;
            for i in 0..=zahl {
                let x = -s.a + (i as f32 + 0.5) * feld;
                let loch = if i == zahl { Some(0.0) } else if i == tuer { (y < y0 + hoch + 0.24).then_some(halb + 0.20) } else { (y > fu - 0.17 && y < fo + 0.32).then_some(hw + 0.25) };
                let Some(l) = loch else { continue };
                let bis = if i == zahl { s.a } else { x - l };
                if bis - ab > 0.05 {
                    bp.wand(GLATT, m, &[s.p(ab, y, 0.007), s.p(bis, y, 0.007), s.p(bis, y + 0.035, 0.007), s.p(ab, y + 0.035, 0.007)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
                }
                ab = x + l;
            }
            y += 0.42;
        }
    }

    /// balconies to the street, one over the other in one bay, on brackets of stone behind iron: at some town houses of 1890
    pub fn strassenbalkon(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, y0: f32) {
        let t = self.t;
        if n != 0 || self.haus.art != Hausart::Stadthaus || !self.reich() || t.geschosse < 3 || t.ab > 0.05 || t.hat(merkmal::ERKER) || wuerfel(self.haus.wurf, 611) > 0.24 {
            return;
        }
        let zahl = self.felder(s, n, 1).1;
        if zahl < 3 {
            return;
        }
        let (x, _) = self.achse(s, n, zahl / 2);
        let hb = (s.a / zahl as f32 + 0.12).min(1.35);
        let k = [(x - hb).max(-s.a), (x + hb).min(s.a)];
        const VOR: f32 = 0.92;
        let stein = farben::STEIN_HELL;
        for g in 1..(t.geschosse as i32 - 1).min(4) {
            let y = y0 + g as f32 * self.hoch + 0.12;
            if self.stufe != Stufe::Nah {
                // (its slab and its rail as one tray)
                let m = Muster::Farbe(farben::STAHL_DUNKEL);
                self.stueck(bp, s, (GLATT, m), k, [y - 0.14, y + 0.95], VOR);
                bp.wand(GLATT, Muster::Farbe(farben::STEIN), &[s.p(k[0], y - 0.14, 0.0), s.p(k[1], y - 0.14, 0.0), s.p(k[1], y - 0.14, VOR), s.p(k[0], y - 0.14, VOR)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
                continue;
            }
            self.leiste(bp, s, k, [y - 0.16, y], VOR, stein);
            for e in [k[0] + 0.12, k[1] - 0.30] {
                let m = Muster::Farbe(stein);
                let (e1, u, v) = (e + 0.18, y - 0.62, 0.72);
                bp.wand(GLATT, m, &[s.p(e, u, 0.05), s.p(e1, u, 0.05), s.p(e1, y - 0.16, v), s.p(e, y - 0.16, v)], s.d(0.0, -0.7, 0.7), &[[0.0; 2]; 4]);
                for (x, d) in [(e, -1.0f32), (e1, 1.0)] {
                    bp.wand(GLATT, m, &[s.p(x, u, 0.0), s.p(x, y - 0.16, v), s.p(x, y - 0.16, 0.0)], s.d(d, 0.0, 0.0), &[[0.0; 2]; 3]);
                }
            }
            let f = farben::STAHL_DUNKEL;
            let e = [s.p(k[0] + 0.05, y, 0.0), s.p(k[0] + 0.05, y, VOR - 0.05), s.p(k[1] - 0.05, y, VOR - 0.05), s.p(k[1] - 0.05, y, 0.0)];
            super::zaun::blatt(bp, &e, 3, 1.6, 0.04, 0.95);
            let hoch = |p: [f32; 3], h: f32| [p[0], p[1] + h, p[2]];
            for w in e.windows(2) {
                bp.stab(GLATT, f, hoch(w[0], 0.97), hoch(w[1], 0.97), 0.055);
            }
            for p in [e[1], e[2]] {
                bp.stab(GLATT, f, p, hoch(p, 1.02), 0.05);
            }
            self.auf_balkon(bp, s, k, y - 0.05, VOR, g as u32 * 7 + 3);
        }
    }

    /// a bay's middle along the wall, half its window's breadth: for whatever is set over, under or before a window
    pub fn achse(&self, s: &Rahmen, n: usize, i: u32) -> (f32, f32) {
        let (art, zahl) = self.felder(s, n, 1);
        let (m, feld) = (masse(art), 2.0 * s.a / zahl as f32);
        (-s.a + (i as f32 + 0.5) * feld, (m.halb * feld).min(m.halb * m.feld * 1.12))
    }
}

impl Dach<'_> {
    /// rafters' ends under the eaves of old houses, barns and huts: along both sides of the frame k, which falls `steigt` on its way out to `ue`
    pub fn sparren(&self, bp: &mut Bauplatz, k: &Rahmen, ue: f32, steigt: f32, y: f32, lb: f32) {
        let alt = matches!(self.fenster, Art::Klein | Art::Stall) || matches!(self.art, Hausart::Scheune | Hausart::Stall | Hausart::Bauernhaus | Hausart::Forsthaus | Hausart::Berghuette | Hausart::Jagdhuette);
        if !alt || ue < 0.3 || k.a < 1.6 {
            return;
        }
        let zahl = ((2.0 * k.a / 0.9) as i32).clamp(2, 40);
        for s in [1.0f32, -1.0] {
            for i in 0..=zahl {
                let a = -k.a + 0.08 + (2.0 * k.a - 0.16) * i as f32 / zahl as f32;
                bp.stab(GLATT, farben::HOLZ_DUNKEL, k.p(a, y - 0.20, s * (lb - 0.02)), k.p(a, y - 0.20 - (ue - 0.06) * steigt, s * (lb + ue - 0.06)), 0.13);
            }
        }
    }

    /// the gutter: half a pipe before the eaves from a0 to a1
    pub fn rinne(&self, bp: &mut Bauplatz, k: &Rahmen, [a0, a1]: [f32; 2], b: f32, y: f32) {
        bp.rohr(GLATT, farben::ZINK, k.p(a0, y, b), k.p(a1, y, b), [0.075, 0.075], 6);
    }
}
