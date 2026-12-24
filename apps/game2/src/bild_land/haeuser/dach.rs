// bild_land/haeuser/dach -- roofs of every form over a wing: their slopes with what hangs over, the gables, verges and eaves near by, dormers,
// chimneys, what stands on a flat roof
//
// In a roof's frame a runs along the ridge, b across it; the eaves lie at `t`, the ridge `h` above them.

use landstrich::typen::{merkmal, Dachform, Hausart, Trakt};

use super::farben::{self, Fach};
use super::fenster::{self, Art};
use super::{raeume, rahmen};
use super::form::{einheit, kreuz, minus, punkt, wuerfel, wurzel, Bauplatz, Muster, Rahmen, V};
use super::stoffe::{self, BIBER, DACHZIEGEL, FALZ, GLATT, KIESDACH, SCHIEFER, TAFEL};
use super::wand::Bild;
use super::Stufe;
use crate::bild_land::Stoff;

/// what a roof is laid on
pub struct Dach<'a> {
    pub t: &'a Trakt,
    pub art: Hausart,
    /// the wing's own frame (y from the region's zero)
    pub r: Rahmen,
    /// the eaves' height, the ridge above them
    pub traufe: f32,
    pub hoch: f32,
    pub stufe: Stufe,
    /// (of the middle one) without what is small (Stufe::Weit)
    pub knapp: bool,
    pub wurf: u32,
    /// the walls: their material, their colour
    pub wand: (Stoff, Muster),
    /// how the wing's windows look (its dormers')
    pub fenster: Art,
    pub farbe: u8,
    /// which of its four sides (Rahmen::seite) stands free
    pub frei: [bool; 4],
    /// on which of them one sees its gable: a neighbour may stand there and be lower, or its roof run another way
    pub giebel: [bool; 4],
}

/// where a gable's edge runs over one of the four sides: (share of its half breadth, height over the eaves), from its end to its middle
pub type Giebel = &'static [(f32, f32)];

/// the outline of a roof's end as shares of (half the span, the ridge's height)
pub fn giebel(d: Dachform) -> Giebel {
    match d {
        Dachform::Sattel => &[(1.0, 0.0), (0.0, 1.0)],
        Dachform::Krueppelwalm => &[(1.0, 0.0), (0.42, 0.58)],
        Dachform::Mansarde => &[(1.0, 0.0), (0.70, 0.68), (0.0, 1.0)],
        Dachform::Tonne => &[(1.0, 0.0), (0.94, 0.34), (0.77, 0.64), (0.50, 0.866), (0.17, 0.985), (0.0, 1.0)],
        _ => &[],
    }
}

/// does the roof end in a gable on that side
pub fn hat_giebel(t: &Trakt, seite: usize) -> bool {
    !giebel(t.dach).is_empty() && (seite & 1 == 1) == t.laengs
}

/// a mansard that runs all round: both its ends stand free, it is long enough; then it has no gables
pub fn rundum(t: &Trakt, r: &Rahmen, frei: [bool; 4]) -> bool {
    let k = r.laengs(t.laengs);
    t.dach == Dachform::Mansarde && k.a > 0.8 * k.b && if t.laengs { frei[1] && frei[3] } else { frei[0] && frei[2] }
}

pub fn dachstoff(t: &Trakt) -> Stoff {
    let k = t.dachfarbe & 15;
    if k < 8 { DACHZIEGEL } else if k < 12 { SCHIEFER } else { FALZ }
}

impl Dach<'_> {
    fn fach(&self) -> Fach {
        farben::dach(self.t.dachfarbe, self.wurf >> 5)
    }

    /// what it is laid with: old towns have plain tiles as often as pantiles.  (The middle distance has the same: they fade where it does)
    fn muster(&self) -> (Stoff, Muster) {
        let s = match dachstoff(self.t) {
            DACHZIEGEL if matches!(self.fenster, Art::Klein | Art::Hoch | Art::Kirche | Art::Turm) && self.wurf >> 21 & 1 == 0 => BIBER,
            s => s,
        };
        if self.stufe == Stufe::Nah || self.stufe == Stufe::Mittel && !self.knapp { (s, Muster::Meter(self.fach())) } else { (GLATT, Muster::Farbe(self.fach())) }
    }

    /// the tiles along a hip, from its foot to the ridge: in the frame k (a, height, b)
    fn grat(&self, bp: &mut Bauplatz, k: &Rahmen, a: V, e: V) {
        if self.stufe == Stufe::Nah {
            bp.rohr(GLATT, farben::dach(self.t.dachfarbe, (self.wurf >> 5) + 1), k.p(a[0], a[1] + 0.02, a[2]), k.p(e[0], e[1] + 0.02, e[2]), [0.10, 0.10], 5);
        }
    }

    /// a slope: its corners in the frame k (a, height, b)
    fn schraege(&self, bp: &mut Bauplatz, k: &Rahmen, p: &[V]) {
        let w: [V; 8] = core::array::from_fn(|i| { let q = p[i.min(p.len() - 1)]; k.p(q[0], q[1], q[2]) });
        let w = &w[..p.len().min(8)];
        let mut n = einheit(kreuz(minus(w[1], w[0]), minus(w[2], w[0])));
        if n[1] < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        let quer = if n[1] > 0.999 { [k.u.0, 0.0, k.u.1] } else { einheit(kreuz([0.0, 1.0, 0.0], n)) };
        let auf = kreuz(n, quer);
        let auf = if auf[1] < 0.0 { [-auf[0], -auf[1], -auf[2]] } else { auf };
        let q: [[f32; 2]; 8] = core::array::from_fn(|i| { let d = minus(w[i.min(w.len() - 1)], w[0]); [punkt(d, quer) + self.wurf as f32 * 1e-8, punkt(d, auf)] });
        let (s, m) = self.muster();
        bp.wand(s, m, w, n, &q[..w.len()]);
    }

    pub fn bauen(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let (k, y, h) = (self.r.laengs(t.laengs), self.traufe, self.hoch);
        let nah = self.stufe == Stufe::Nah;
        let klein = self.r.a.min(self.r.b) < 2.2;
        let ue = if self.stufe == Stufe::Fern { 0.35 } else if klein { 0.20 } else { 0.42 };
        // (over a gable that stands free; a neighbour's wall ends it)
        let ende = if t.laengs { [self.frei[3], self.frei[1]] } else { [self.frei[2], self.frei[0]] };
        let og = ende.map(|f| if f { if klein { 0.12 } else { 0.28 } } else { 0.0 });
        let (la, lb) = (k.a, k.b);
        if t.hat(merkmal::RUND) {
            return self.rund(bp);
        }
        if h < 0.25 && !matches!(t.dach, Dachform::Flach | Dachform::Ohne) {
            return self.flach(bp);
        }
        match t.dach {
            Dachform::Ohne => {}
            Dachform::Flach => self.flach(bp),
            Dachform::Sattel => {
                let steigt = h / lb;
                for s in [1.0f32, -1.0] {
                    self.schraege(bp, &k, &[[-la - og[0], y - ue * steigt, s * (lb + ue)], [la + og[1], y - ue * steigt, s * (lb + ue)], [la + og[1], y + h, 0.0], [-la - og[0], y + h, 0.0]]);
                }
                if nah {
                    self.raender(bp, &k, og, ue, steigt, y, y + h, lb);
                }
                self.first(bp, &k, -la - og[0], la + og[1], y + h);
            }
            Dachform::Krueppelwalm => {
                let steigt = h / lb;
                // (the gable is cut at 58 % of its height, the small slope runs in as far as the large ones are steep)
                let (hk, bk) = (0.58 * h, 0.42 * lb);
                let ein = (0.42 * h / steigt * 0.8).min(0.45 * la);
                for s in [1.0f32, -1.0] {
                    self.schraege(bp, &k, &[[-la - og[0], y - ue * steigt, s * (lb + ue)], [la + og[1], y - ue * steigt, s * (lb + ue)], [la + og[1], y + hk, s * bk], [la - ein, y + h, 0.0], [-la + ein, y + h, 0.0], [-la - og[0], y + hk, s * bk]]);
                    let e = if s > 0.0 { la + og[1] } else { -la - og[0] };
                    self.schraege(bp, &k, &[[e, y + hk, -bk], [e, y + hk, bk], [s * (la - ein), y + h, 0.0]]);
                    for q in [1.0f32, -1.0] {
                        self.grat(bp, &k, [e, y + hk, q * bk], [s * (la - ein), y + h, 0.0]);
                    }
                }
                if nah {
                    self.raender(bp, &k, og, ue, steigt, y, y + hk, lb);
                }
                self.first(bp, &k, -la + ein, la - ein, y + h);
            }
            Dachform::Walm | Dachform::Zelt => {
                let ein = if t.dach == Dachform::Zelt { la } else { (lb * 0.92).min(la) };
                let steigt = h / lb;
                let (steil, e) = (h / ein, ue * steigt);
                let ua = e / steil;
                for s in [1.0f32, -1.0] {
                    self.schraege(bp, &k, &[[-la - ua, y - e, s * (lb + ue)], [la + ua, y - e, s * (lb + ue)], [la - ein, y + h, 0.0], [-la + ein, y + h, 0.0]]);
                    self.schraege(bp, &k, &[[s * (la + ua), y - e, -lb - ue], [s * (la + ua), y - e, lb + ue], [s * (la - ein), y + h, 0.0]]);
                    for q in [1.0f32, -1.0] {
                        self.grat(bp, &k, [s * (la + ua), y - e, q * (lb + ue)], [s * (la - ein), y + h, 0.0]);
                    }
                }
                if nah {
                    self.traufen(bp, &k, [la + ua, lb + ue], [la, lb], y - e);
                }
                if ein < la - 0.3 {
                    self.first(bp, &k, -la + ein, la - ein, y + h);
                } else if t.dach == Dachform::Zelt && h > 3.0 && self.stufe != Stufe::Fern {
                    let o = k.p(0.0, y + h - 0.2, 0.0);
                    bp.rohr(GLATT, farben::KUPFER, o, [o[0], o[1] + 0.9, o[2]], [0.05, 0.02], 4);
                }
            }
            Dachform::Mansarde => {
                let (bk, hk) = (0.70 * lb, 0.68 * h);
                // (all round where both its ends stand free, else with gables)
                let rund = rundum(t, &self.r, self.frei);
                let ea = if rund { 0.30 * lb } else { 0.0 };
                let f = ue * 0.5;
                for s in [1.0f32, -1.0] {
                    self.schraege(bp, &k, &[[-la - if rund { f } else { og[0] }, y - 0.1, s * (lb + f)], [la + if rund { f } else { og[1] }, y - 0.1, s * (lb + f)], [la - ea + if rund { 0.0 } else { og[1] }, y + hk, s * bk], [-la + ea - if rund { 0.0 } else { og[0] }, y + hk, s * bk]]);
                    if rund {
                        let ein = (la - ea).min(bk);
                        self.schraege(bp, &k, &[[s * (la + f), y - 0.1, -lb - f], [s * (la + f), y - 0.1, lb + f], [s * (la - ea), y + hk, bk], [s * (la - ea), y + hk, -bk]]);
                        self.schraege(bp, &k, &[[-la + ea, y + hk, s * bk], [la - ea, y + hk, s * bk], [la - ea - ein, y + h, 0.0], [-la + ea + ein, y + h, 0.0]]);
                        self.schraege(bp, &k, &[[s * (la - ea), y + hk, -bk], [s * (la - ea), y + hk, bk], [s * (la - ea - ein), y + h, 0.0]]);
                        for q in [1.0f32, -1.0] {
                            self.grat(bp, &k, [s * (la + f), y - 0.1, q * (lb + f)], [s * (la - ea), y + hk, q * bk]);
                            self.grat(bp, &k, [s * (la - ea), y + hk, q * bk], [s * (la - ea - ein), y + h, 0.0]);
                        }
                    } else {
                        self.schraege(bp, &k, &[[-la - og[0], y + hk, s * bk], [la + og[1], y + hk, s * bk], [la + og[1], y + h, 0.0], [-la - og[0], y + h, 0.0]]);
                    }
                }
                if nah {
                    self.traufen(bp, &k, [la + if rund { f } else { og[1] }, lb + f], [la, lb], y - 0.1);
                    // (sheet over the break)
                    let a = la - ea;
                    for s in [1.0f32, -1.0] {
                        bp.rohr(GLATT, farben::ZINK, k.p(-a - if rund { 0.0 } else { og[0] }, y + hk, s * bk), k.p(a + if rund { 0.0 } else { og[1] }, y + hk, s * bk), [0.07, 0.07], 5);
                        if rund {
                            bp.rohr(GLATT, farben::ZINK, k.p(s * a, y + hk, -bk), k.p(s * a, y + hk, bk), [0.07, 0.07], 5);
                        }
                    }
                }
            }
            Dachform::Pult => {
                // (it falls to the front, whichever way its longer side runs)
                let r = self.r;
                let (a, b) = (r.a, r.b);
                let s = h / (2.0 * b);
                let o = if self.frei[1] || self.frei[3] { 0.15 } else { 0.0 };
                self.schraege(bp, &r, &[[-a - o, y - ue * s, b + ue], [a + o, y - ue * s, b + ue], [a + o, y + h + 0.15 * s, -b - 0.15], [-a - o, y + h + 0.15 * s, -b - 0.15]]);
                let (st, m) = self.wand;
                if self.frei[2] {
                    let w = r.seite(2);
                    bp.wand(st, m, &[w.p(-w.a, y, 0.0), w.p(w.a, y, 0.0), w.p(w.a, y + h, 0.0), w.p(-w.a, y + h, 0.0)], w.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * w.a, 0.0], [2.0 * w.a, h], [0.0, h]]);
                }
                for (n, vorn) in [(1usize, 1.0f32), (3, -1.0)] {
                    let w = r.seite(n);
                    bp.wand(st, m, &[w.p(-w.a, y, 0.0), w.p(w.a, y, 0.0), w.p(-vorn * w.a, y + h, 0.0)], w.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * w.a, 0.0], [w.a - vorn * w.a, h]]);
                }
                if nah {
                    let w = r.seite(0);
                    let m = Muster::Farbe(farben::ZINK);
                    bp.wand(GLATT, m, &[w.p(-w.a - o, y - ue * s - 0.13, ue), w.p(w.a + o, y - ue * s - 0.13, ue), w.p(w.a + o, y - ue * s, ue), w.p(-w.a - o, y - ue * s, ue)], w.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
                    bp.wand(GLATT, Muster::Farbe(farben::HOLZ_GRAU), &[w.p(-w.a, y - ue * s - 0.13, ue), w.p(w.a, y - ue * s - 0.13, ue), w.p(w.a, y - 0.05, -0.05), w.p(-w.a, y - 0.05, -0.05)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
                }
            }
            Dachform::Shed => {
                // (teeth from the front to the back, each with its panes to the back)
                let r = self.r;
                let n = ((2.0 * r.b / 7.0) as usize).max(1);
                let je = 2.0 * r.b / n as f32;
                let (st, m) = self.wand;
                for i in 0..n {
                    let (v, z) = (r.b - i as f32 * je, r.b - (i + 1) as f32 * je);
                    self.schraege(bp, &r, &[[-r.a, y, v], [r.a, y, v], [r.a, y + h, z + 0.12 * je], [-r.a, y + h, z + 0.12 * je]]);
                    let q = [r.p(r.a, y, z), r.p(-r.a, y, z), r.p(-r.a, y + h, z + 0.12 * je), r.p(r.a, y + h, z + 0.12 * je)];
                    bp.wand(GLATT, Muster::Farbe(farben::GLAS_HELL), &q, r.d(0.0, 0.2, -1.0), &[[0.0, 0.0], [2.0 * r.a, 0.0], [2.0 * r.a, 0.0], [0.0, 0.0]]);
                    if nah {
                        // (their bars)
                        let zahl = (2.0 * r.a / 1.6) as usize;
                        for s in 0..=zahl {
                            let a = -r.a + 2.0 * r.a * s as f32 / zahl.max(1) as f32;
                            bp.stab(GLATT, farben::STAHL_DUNKEL, r.p(a, y, z - 0.02), r.p(a, y + h, z + 0.12 * je - 0.02), 0.07);
                        }
                    }
                    for s in [-1.0f32, 1.0] {
                        bp.wand(st, m, &[r.p(s * r.a, y, v), r.p(s * r.a, y, z), r.p(s * r.a, y + h, z + 0.12 * je)], r.d(s, 0.0, 0.0), &[[0.0, 0.0], [je, 0.0], [je, h]]);
                    }
                }
            }
            Dachform::Tonne => {
                let g = giebel(Dachform::Tonne);
                let o = [og[0] * 0.5, og[1] * 0.5];
                for s in [1.0f32, -1.0] {
                    for w in g.windows(2) {
                        let (a, e) = (w[0], w[1]);
                        self.schraege(bp, &k, &[[-la - o[0], y + a.1 * h, s * a.0 * lb], [la + o[1], y + a.1 * h, s * a.0 * lb], [la + o[1], y + e.1 * h, s * e.0 * lb], [-la - o[0], y + e.1 * h, s * e.0 * lb]]);
                    }
                }
            }
            Dachform::Kuppel => {
                self.gesims(bp, y);
                self.kuppel(bp, 8, 1.0);
            }
        }
        // ---- the gables
        for (n, da) in self.giebel.into_iter().enumerate() {
            let g = giebel(t.dach);
            if g.is_empty() || !hat_giebel(t, n) || !da || rundum(t, &self.r, self.frei) {
                continue;
            }
            let w = self.r.seite(n);
            let mut p: [V; 12] = [[0.0; 3]; 12];
            let mut q = [[0.0f32; 2]; 12];
            let mut z = 0;
            for (a, hh) in g.iter().map(|x| (-x.0, x.1)).chain(g.iter().rev().filter(|x| x.0 > 0.0).map(|x| (x.0, x.1))) {
                // (a finger into the wall below: no light between them)
                p[z] = w.p(a * w.a, if hh == 0.0 { y - 0.012 } else { y + hh * h }, 0.0);
                q[z] = [(a + 1.0) * w.a, hh * h];
                z += 1;
            }
            let (st, m) = self.wand;
            if t.hat(merkmal::ZIERGIEBEL) && self.stufe != Stufe::Fern && t.dach == Dachform::Sattel {
                self.ziergiebel(bp, &w, h);
            } else {
                bp.wand(st, m, &p[..z], w.d(0.0, 0.0, 1.0), &q[..z]);
            }
        }
        if self.stufe != Stufe::Fern {
            self.aufbauten(bp, &k);
        }
    }

    /// the ridge's tiles
    fn first(&self, bp: &mut Bauplatz, k: &Rahmen, a0: f32, a1: f32, y: f32) {
        if self.stufe == Stufe::Nah && a1 - a0 > 1.0 {
            let f = farben::dach(self.t.dachfarbe, (self.wurf >> 5) + 1);
            // (half round, its ends closed)
            bp.rohr(GLATT, f, k.p(a0, y - 0.02, 0.0), k.p(a1, y - 0.02, 0.0), [0.125, 0.125], 6);
            for (a, d) in [(a0, -1.0f32), (a1, 1.0)] {
                let e: [V; 5] = core::array::from_fn(|i| { let w = i as f32 * core::f32::consts::FRAC_PI_4; k.p(a, y - 0.02 + 0.125 * landstrich::math::sin(w), 0.125 * landstrich::math::cos(w)) });
                bp.wand(GLATT, Muster::Farbe(f), &e, k.d(d, 0.0, 0.0), &[[0.0; 2]; 5]);
            }
        }
    }

    /// near by a gable roof has a thickness: the boards along its verges, the gutters, the eaves from below
    #[allow(clippy::too_many_arguments)]
    fn raender(&self, bp: &mut Bauplatz, k: &Rahmen, og: [f32; 2], ue: f32, steigt: f32, y: f32, oben: f32, lb: f32) {
        let la = k.a;
        let brett = Muster::Farbe(if matches!(self.fenster, Art::Modern | Art::Zwei) { farben::WEISS } else { farben::HOLZ_DUNKEL });
        let (yu, bo) = (y - ue * steigt, lb - (oben - y) / steigt);
        const D: f32 = 0.20;
        self.sparren(bp, k, ue, steigt, y, lb);
        for s in [1.0f32, -1.0] {
            // (the gutter, the board behind it, the underside)
            let (a0, a1) = (-la - og[0], la + og[1]);
            self.rinne(bp, k, [a0, a1], s * (lb + ue + 0.07), yu - 0.05);
            bp.wand(GLATT, brett, &[k.p(a0, yu - 0.13, s * (lb + ue + 0.05)), k.p(a1, yu - 0.13, s * (lb + ue + 0.05)), k.p(a1, y - 0.10, s * (lb - 0.05)), k.p(a0, y - 0.10, s * (lb - 0.05))], [0.0, -1.0, 0.0], &[[0.0, 0.0], [a1 - a0, 0.0], [a1 - a0, 0.0], [0.0, 0.0]]);
            for (e, o) in [(-1.0f32, og[0]), (1.0, og[1])] {
                if o <= 0.0 {
                    continue;
                }
                let a = e * (la + o);
                bp.wand(GLATT, brett, &[k.p(a, yu - D, s * (lb + ue)), k.p(a, yu + 0.02, s * (lb + ue)), k.p(a, oben + 0.02, s * bo), k.p(a, oben - D, s * bo)], k.d(e, 0.0, 0.0), &[[0.0; 2]; 4]);
                bp.wand(GLATT, brett, &[k.p(a, yu - D + 0.05, s * (lb + ue)), k.p(e * la, yu - D + 0.05, s * (lb + ue)), k.p(e * la, oben - D + 0.05, s * bo), k.p(a, oben - D + 0.05, s * bo)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
            }
        }
        // (where the gable is cut off: the board and the underside of the small slope)
        for (e, o) in [(-1.0f32, og[0]), (1.0, og[1])] {
            if o > 0.0 && bo > 0.05 {
                let a = e * (la + o);
                bp.wand(GLATT, brett, &[k.p(a, oben - D, -bo), k.p(a, oben - D, bo), k.p(a, oben + 0.02, bo), k.p(a, oben + 0.02, -bo)], k.d(e, 0.0, 0.0), &[[0.0; 2]; 4]);
                bp.wand(GLATT, brett, &[k.p(a, oben - D + 0.05, -bo), k.p(a, oben - D + 0.05, bo), k.p(e * la, oben - D + 0.05, bo), k.p(e * la, oben - D + 0.05, -bo)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
            }
        }
    }

    /// eaves all round: the gutter and the underside
    fn traufen(&self, bp: &mut Bauplatz, k: &Rahmen, aussen: [f32; 2], innen: [f32; 2], y: f32) {
        for n in 0..4 {
            let w = Rahmen { a: aussen[0], b: aussen[1], ..*k }.seite(n);
            let ein = if n & 1 == 1 { aussen[0] - innen[0] } else { aussen[1] - innen[1] } + 0.05;
            bp.rohr(GLATT, farben::ZINK, w.p(-w.a, y - 0.05, 0.05), w.p(w.a, y - 0.05, 0.05), [0.075, 0.075], 6);
            bp.wand(GLATT, Muster::Farbe(farben::STEIN_HELL), &[w.p(-w.a, y - 0.12, 0.03), w.p(w.a, y - 0.12, 0.03), w.p(w.a - ein, y - 0.12, -ein), w.p(-w.a + ein, y - 0.12, -ein)], [0.0, -1.0, 0.0], &[[0.0, 0.0], [2.0 * w.a, 0.0], [2.0 * w.a, 0.0], [0.0, 0.0]]);
        }
    }

    /// a board of stone round the wing's top
    fn gesims(&self, bp: &mut Bauplatz, y: f32) {
        let r = &self.r;
        bp.kasten(GLATT, Muster::Farbe(farben::STEIN_HELL), [r.o[0], y - 0.25, r.o[2]], r.u, r.v, [r.a + 0.22, r.b + 0.22], [0.0, 0.40], self.stufe == Stufe::Nah);
    }

    /// a dome over the wing: `n` sides; high ones are onions
    fn kuppel(&self, bp: &mut Bauplatz, n: usize, weit: f32) {
        let r = self.r.a.min(self.r.b) * weit;
        let h = self.hoch.max(0.2);
        let f = if self.t.dachfarbe & 1 == 0 { farben::KUPFER } else { self.fach() };
        let o = self.r.p(0.0, self.traufe + 0.10, 0.0);
        if h > 1.55 * r {
            const Z: [[f32; 2]; 12] = [[1.02, 0.0], [0.98, 0.05], [1.15, 0.14], [1.20, 0.25], [1.06, 0.38], [0.72, 0.51], [0.40, 0.61], [0.25, 0.69], [0.24, 0.77], [0.36, 0.82], [0.27, 0.88], [0.03, 1.0]];
            let p = Z.map(|z| [z[0] * r, z[1] * h]);
            bp.dreh(GLATT, f, o, if self.stufe == Stufe::Fern { &p[2..] } else { &p }, if self.stufe == Stufe::Nah { 16 } else { n });
        } else {
            const S: usize = 6;
            let p: [[f32; 2]; S + 1] = core::array::from_fn(|i| { let w = i as f32 * core::f32::consts::FRAC_PI_2 / S as f32; [r * landstrich::math::cos(w).max(0.0), h * landstrich::math::sin(w)] });
            bp.dreh(GLATT, f, o, &p, if self.stufe == Stufe::Nah { 24 } else { (2 * n).max(12) });
            if h > 4.0 && self.stufe != Stufe::Fern {
                // (a lantern on it)
                let l = [o[0], o[1] + 0.97 * h, o[2]];
                bp.dreh(GLATT, farben::STEIN_HELL, l, &[[0.16 * r, 0.0], [0.16 * r, 0.28 * r]], 8);
                bp.dreh(GLATT, f, [l[0], l[1] + 0.28 * r, l[2]], &[[0.21 * r, 0.0], [0.12 * r, 0.10 * r], [0.0, 0.24 * r]], 8);
            }
        }
    }

    fn rund(&self, bp: &mut Bauplatz) {
        let r = self.r.a.min(self.r.b);
        let n = if self.stufe == Stufe::Nah { 20 } else { 12 };
        let o = self.r.p(0.0, self.traufe, 0.0);
        match self.t.dach {
            // (open: its wall's top and its inside)
            Dachform::Ohne => bp.dreh(GLATT, farben::STEIN, o, &[[r, 0.0], [r - 0.6, 0.0], [r - 0.6, -3.0], [0.0, -3.0]], n),
            Dachform::Kuppel => self.kuppel(bp, n / 2, 1.02),
            Dachform::Flach | Dachform::Shed | Dachform::Pult | Dachform::Tonne => {
                bp.dreh(GLATT, if self.art == Hausart::Tank { farben::STAHL_HELL } else { farben::BETON }, o, &[[r * 1.01, -0.25], [r * 1.01, 0.05], [0.0, 0.05 + 0.10 * r]], n);
            }
            _ => bp.dreh(GLATT, self.fach(), o, &[[r + 0.35, -0.25], [0.0, self.hoch]], n),
        }
    }

    /// a flat roof: its parapet, gravel or felt, what stands on it
    fn flach(&self, bp: &mut Bauplatz) {
        let (r, y) = (&self.r, self.traufe);
        let gross = 4.0 * r.a * r.b;
        let nah = self.stufe == Stufe::Nah;
        let blech = matches!(self.art, Hausart::Halle | Hausart::Lager | Hausart::Fabrik | Hausart::Supermarkt | Hausart::Fahrzeughalle);
        let belag = if blech { farben::dach(12 + (self.wurf >> 9 & 1) as u8, self.wurf >> 5) } else if self.wurf & 0x300 == 0 { farben::BITUMEN } else { farben::KIES };
        let fein = nah || self.stufe == Stufe::Mittel && !self.knapp && gross >= 60.0;
        let stoff = if fein { KIESDACH } else { GLATT };
        let muster = |f| if fein { Muster::Meter(f) } else { Muster::Farbe(f) };
        let platte = |bp: &mut Bauplatz, a: f32, b: f32, y: f32| {
            // (in strips: a colour's field is 4.5 m wide)
            bp.wand(stoff, muster(belag), &[r.p(-a, y, -b), r.p(a, y, -b), r.p(a, y, b), r.p(-a, y, b)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 2.0 * b], [0.0, 2.0 * b]]);
        };
        if self.stufe == Stufe::Fern {
            return platte(bp, r.a, r.b, y + 0.2);
        }
        if gross < 60.0 || self.t.ab > 0.1 {
            // (a shed's, a porch's: a slab that stands over a little)
            bp.kasten(GLATT, Muster::Farbe(if self.t.ab > 0.1 { farben::STAHL } else { farben::BITUMEN }), r.p(0.0, y - 0.02, 0.0), r.u, r.v, [r.a + 0.14, r.b + 0.14], [0.0, 0.16], nah);
            return;
        }
        let (hoch, dick) = (if gross > 900.0 { 0.65 } else { 0.50 }, 0.28);
        let (st, m) = self.wand;
        if self.knapp {
            // (far off: the wall goes on to the parapet's top, the roof lies there)
            for n in 0..4 {
                let w = r.seite(n);
                bp.wand(st, m, &[w.p(-w.a, y, 0.0), w.p(w.a, y, 0.0), w.p(w.a, y + hoch, 0.0), w.p(-w.a, y + hoch, 0.0)], w.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * w.a, 0.0], [2.0 * w.a, hoch], [0.0, hoch]]);
            }
            return platte(bp, r.a, r.b, y + hoch);
        }
        for n in 0..4 {
            let w = r.seite(n);
            let o = |a: f32, h: f32, b: f32| w.p(a, y + h, b);
            bp.wand(st, m, &[o(-w.a, 0.0, 0.0), o(w.a, 0.0, 0.0), o(w.a, hoch, 0.0), o(-w.a, hoch, 0.0)], w.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * w.a, 0.0], [2.0 * w.a, hoch], [0.0, hoch]]);
            let z = Muster::Farbe(if self.fenster == Art::Hoch { farben::STEIN_HELL } else { farben::ZINK });
            let v = if nah { 0.04 } else { 0.0 };
            bp.wand(GLATT, z, &[o(-w.a - v, hoch, v), o(w.a + v, hoch, v), o(w.a - dick, hoch, -dick), o(-w.a + dick, hoch, -dick)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0 * w.a, 0.0], [2.0 * w.a, 0.0], [0.0, 0.0]]);
            bp.wand(GLATT, Muster::Farbe(farben::BETON_DUNKEL), &[o(-w.a + dick, hoch, -dick), o(w.a - dick, hoch, -dick), o(w.a - dick, 0.08, -dick), o(-w.a + dick, 0.08, -dick)], w.d(0.0, 0.0, -1.0), &[[0.0, 0.0], [2.0 * w.a, 0.0], [2.0 * w.a, 0.0], [0.0, 0.0]]);
            if nah {
                bp.wand(GLATT, z, &[o(-w.a - v, hoch - 0.12, v), o(w.a + v, hoch - 0.12, v), o(w.a + v, hoch, v), o(-w.a - v, hoch, v)], w.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * w.a, 0.0], [2.0 * w.a, 0.0], [0.0, 0.0]]);
            }
        }
        platte(bp, r.a - dick, r.b - dick, y + 0.08);
        // ---- on it: domes of clear plastic in rows on a hall, ducts and fans on the rest
        let (a, b) = (r.a - 1.8, r.b - 1.8);
        if a < 1.0 || b < 1.0 {
            return;
        }
        let y = y + 0.08;
        if blech && gross > 260.0 {
            let (nx, nz) = (((2.0 * a / 9.0) as usize).clamp(1, 14), ((2.0 * b / 9.0) as usize).clamp(1, 14));
            for i in 0..nx {
                for j in 0..nz {
                    if self.wurf >> 12 & 3 == 0 && j & 1 == 1 {
                        continue;
                    }
                    let o = r.p(((i as f32 + 0.5) / nx as f32 - 0.5) * 2.0 * a, y, ((j as f32 + 0.5) / nz as f32 - 0.5) * 2.0 * b);
                    if nah {
                        bp.kasten(GLATT, Muster::Farbe(farben::STAHL), o, r.u, r.v, [0.95, 0.95], [0.0, 0.30], false);
                    }
                    let q = |s: f32, t: f32, h: f32| [o[0] + r.u.0 * s + r.v.0 * t, o[1] + h, o[2] + r.u.1 * s + r.v.1 * t];
                    bp.wand(GLATT, Muster::Farbe(farben::GLAS_HELL), &[q(-0.85, -0.85, 0.42), q(0.85, -0.85, 0.42), q(0.85, 0.85, 0.42), q(-0.85, 0.85, 0.42)], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
                }
            }
        }
        if !blech {
            self.flachdach(bp, y, [a, b]);
        }
        let zahl = ((gross / 240.0) as u32).clamp(1, 9);
        for i in 0..zahl {
            let w = |k: u32| wuerfel(self.wurf, 40 + 7 * i + k);
            // (beside the panels, where there are some)
            let quer = if !blech && self.sonnenfeld(a, b) { if w(0) < 0.5 { -0.90 } else { 0.90 } } else { 2.0 * w(0) - 1.0 };
            let o = r.p(quer * a, y, (w(1) - 0.5) * 2.0 * b);
            let (g, h) = ([0.4 + 1.1 * w(2), 0.4 + 0.8 * w(3)], 0.5 + 1.1 * w(4));
            if w(5) < 0.30 {
                bp.dreh(GLATT, farben::STAHL_HELL, o, &[[0.28, 0.0], [0.28, 0.75], [0.42, 0.80], [0.0, 1.0]], if nah { 10 } else { 5 });
            } else {
                bp.kasten(GLATT, Muster::Farbe(if w(6) < 0.5 { farben::STAHL_HELL } else { farben::GRAU }), o, r.u, r.v, g, [0.0, h], false);
            }
        }
    }

    /// a gable that shows itself: stepped, or curved, of stone at its edges
    fn ziergiebel(&self, bp: &mut Bauplatz, w: &Rahmen, h: f32) {
        let (st, m) = self.wand;
        let y = self.traufe;
        let n = w.d(0.0, 0.0, 1.0);
        let kante = Muster::Farbe(farben::STEIN_HELL);
        let hoch = h * 1.10 + 0.5;
        // (farther out only the outline: its faces, from the front alone where it is far)
        let nah = self.stufe == Stufe::Nah;
        let seiten: &[(f32, V)] = &[(0.02f32, n), (-0.35, [-n[0], 0.0, -n[2]])][..if self.knapp { 1 } else { 2 }];
        if self.wurf >> 13 & 1 == 0 {
            // ---- steps
            let stufen = ((w.a / if self.knapp { 1.5 } else { 0.75 }) as usize).clamp(3, 8);
            for s in 0..stufen {
                let (a, e) = (w.a * (1.0 - s as f32 / stufen as f32), y + hoch * (s + 1) as f32 / stufen as f32);
                let u = y + hoch * s as f32 / stufen as f32;
                for &(d, nn) in seiten {
                    bp.wand(st, m, &[w.p(-a, u, d), w.p(a, u, d), w.p(a, e, d), w.p(-a, e, d)], nn, &[[w.a - a, u - y], [w.a + a, u - y], [w.a + a, e - y], [w.a - a, e - y]]);
                }
                let innen = a - w.a / stufen as f32;
                for q in [-1.0f32, 1.0].into_iter().filter(|_| nah) {
                    bp.kasten(GLATT, kante, w.p(q * 0.5 * (a + innen.max(0.0)), e, -0.165), w.u, w.v, [0.5 * (a - innen.max(0.0)) + 0.05, 0.25], [-0.02, 0.10], false);
                    bp.wand(st, m, &[w.p(q * a, u, 0.02), w.p(q * a, u, -0.35), w.p(q * a, e, -0.35), w.p(q * a, e, 0.02)], w.d(q, 0.0, 0.0), &[[0.0, 0.0], [0.37, 0.0], [0.37, e - u], [0.0, e - u]]);
                }
            }
        } else {
            // ---- curved: two swings and a round top
            const Z: [(f32, f32); 9] = [(1.0, 0.0), (0.97, 0.16), (0.78, 0.27), (0.66, 0.40), (0.62, 0.55), (0.46, 0.63), (0.34, 0.76), (0.22, 0.92), (0.0, 1.0)];
            for p in Z.windows(2) {
                let (a, e, u, o) = (p[0].0 * w.a, p[1].0 * w.a, y + p[0].1 * hoch, y + p[1].1 * hoch);
                for &(d, nn) in seiten {
                    bp.wand(st, m, &[w.p(-a, u, d), w.p(a, u, d), w.p(e, o, d), w.p(-e, o, d)], nn, &[[w.a - a, u - y], [w.a + a, u - y], [w.a + e, o - y], [w.a - e, o - y]]);
                }
                for q in [-1.0f32, 1.0].into_iter().filter(|_| nah) {
                    let (g0, g1) = (w.p(q * a, u, 0.08), w.p(q * e, o, 0.08));
                    let (h0, h1) = (w.p(q * a, u, -0.40), w.p(q * e, o, -0.40));
                    let nn = einheit(kreuz(minus(g1, g0), minus(h0, g0)));
                    let nn = if nn[1] < 0.0 { [-nn[0], -nn[1], -nn[2]] } else { nn };
                    bp.wand(GLATT, kante, &[g0, g1, h1, h0], nn, &[[0.0; 2]; 4]);
                    let i = |v: V| [v[0], v[1] - 0.16, v[2]];
                    bp.wand(GLATT, kante, &[i(g0), i(g1), g1, g0], n, &[[0.0; 2]; 4]);
                }
            }
            let o = w.p(0.0, y + hoch - 0.05, -0.16);
            if !nah {
                return;
            }
            bp.dreh(GLATT, farben::STEIN_HELL, o, &[[0.12, 0.0], [0.12, 0.25], [0.24, 0.45], [0.16, 0.68], [0.0, 0.78]], 8);
        }
    }

    /// dormers, chimneys, panels for the sun
    fn aufbauten(&self, bp: &mut Bauplatz, k: &Rahmen) {
        let t = self.t;
        let schraeg = matches!(t.dach, Dachform::Sattel | Dachform::Walm | Dachform::Krueppelwalm | Dachform::Mansarde);
        let (y, h) = (self.traufe, self.hoch);
        let nah = self.stufe == Stufe::Nah;
        // (the slope as (across from the eaves, up) of its lower part)
        let (quer, auf) = if t.dach == Dachform::Mansarde { (0.30 * k.b, 0.68 * h) } else { (k.b, h) };
        let w = |n: u32| wuerfel(self.wurf, 20 + n);
        if schraeg {
            self.dachfenster(bp, k, quer, auf);
        }
        if t.hat(merkmal::GAUBEN) && schraeg && auf > 2.2 {
            let ende = if matches!(t.dach, Dachform::Walm) { (0.92 * k.b).min(k.a) * 0.55 } else { 1.2 };
            let lang = 2.0 * (k.a - ende);
            let je = if self.fenster == Art::Hoch { 2.35 } else { 3.3 };
            let zahl = ((lang / je) as usize).min(24);
            let breit = if w(1) < 0.25 && lang > 7.0 && t.dach != Dachform::Mansarde { 1 } else { zahl };
            for s in [1.0f32, -1.0] {
                if breit == 1 && zahl > 2 {
                    // (one long shed dormer)
                    self.gaube(bp, k, 0.0, s, 0.30 * lang, quer, auf, true, if self.knapp { 1 } else { ((0.60 * lang / 1.7) as usize).max(2) });
                    continue;
                }
                if self.knapp {
                    continue;
                }
                for i in 0..zahl {
                    let a = ((i as f32 + 0.5) / zahl as f32 - 0.5) * lang;
                    self.gaube(bp, k, a, s, 0.72, quer, auf, w(2) < 0.3, 1);
                }
            }
        }
        if t.hat(merkmal::SCHORNSTEIN) && schraeg && k.a > 2.5 && !self.knapp {
            let zahl = if k.a > 9.0 { 2 + (w(3) * 2.0) as u32 } else { 1 + (w(3) * 1.4) as u32 };
            for i in 0..zahl {
                let a = ((i as f32 + 0.25 + 0.5 * w(4 + i)) / zahl as f32 - 0.5) * 1.7 * (k.a - 0.6);
                let b = (w(9 + i) - 0.5) * 0.5 * k.b;
                let fuss = y + if t.dach == Dachform::Mansarde { 0.68 * h } else { h * (1.0 - b.abs() / k.b) - 0.4 };
                let f = if self.fenster == Art::Modern { farben::ZINK } else { farben::KAMIN };
                let o = k.p(a, 0.0, b);
                let (g, oben) = ([0.38 + 0.25 * w(12), 0.28], y + h + 0.55 + 0.5 * w(13));
                bp.kasten(if nah { stoffe::ZIEGEL } else { GLATT }, if nah { Muster::Meter(f) } else { Muster::Farbe(f) }, o, k.u, k.v, g, [fuss, oben], false);
                if nah {
                    // (two courses that stand out under its slab, sheet where it comes through the tiles, a pot for each flue)
                    bp.kasten(stoffe::ZIEGEL, Muster::Meter(f), o, k.u, k.v, [g[0] + 0.04, g[1] + 0.04], [oben - 0.22, oben - 0.07], true);
                    bp.kasten(GLATT, Muster::Farbe(farben::BETON), o, k.u, k.v, [g[0] + 0.07, g[1] + 0.07], [oben - 0.07, oben + 0.02], true);
                    let dachhoehe = |b: f32| y + if t.dach == Dachform::Mansarde { h } else { h * (1.0 - b.abs() / k.b) };
                    if t.dach != Dachform::Mansarde {
                        bp.kasten(GLATT, Muster::Farbe(farben::ZINK), o, k.u, k.v, [g[0] + 0.03, g[1] + 0.03], [dachhoehe(b.abs() + g[1]) - 0.1, dachhoehe((b.abs() - g[1]).max(0.0)) + 0.16], false);
                    }
                    let rohre = if g[0] > 0.48 { 2 } else { 1 };
                    for j in 0..rohre {
                        let q = k.p(a + (j as f32 - 0.5 * (rohre - 1) as f32) * 0.55 * g[0] * 2.0 * 0.8, 0.0, b);
                        match (w(14) * 3.0) as u32 {
                            // (a steel pipe with its hat)
                            0 => {
                                bp.rohr(GLATT, farben::STAHL_HELL, [q[0], oben, q[2]], [q[0], oben + 0.55, q[2]], [0.08, 0.08], 6);
                                bp.dreh(GLATT, farben::STAHL_HELL, [q[0], oben + 0.62, q[2]], &[[0.17, 0.0], [0.0, 0.10]], 6);
                            }
                            _ => bp.dreh(GLATT, farben::ORANGE, [q[0], oben + 0.01, q[2]], &[[0.11, 0.0], [0.13, 0.30], [0.09, 0.30]], 7),
                        }
                    }
                }
            }
        }
        if t.hat(merkmal::SOLAR) && schraeg && h > 1.5 {
            // (on the slope that looks more to the south, +z)
            let s = if k.v.1 >= 0.0 { 1.0f32 } else { -1.0 };
            let (n0, n1) = (h / k.b, 1.0);
            let l = wurzel(n0 * n0 + n1 * n1);
            let (nb, ny) = (n0 / l, n1 / l);
            let zahl = ((1.5 * k.a / 1.05) as usize).clamp(2, 12);
            let p = |a: f32, q: f32| { let b = k.b * (1.0 - q); k.p(a, y + h * q + 0.10 * ny, s * (b + 0.10 * nb)) };
            let a0 = -0.5 * zahl as f32 * 1.05;
            for r in 0..2 {
                let (q0, q1) = (0.24 + 0.30 * r as f32, 0.52 + 0.30 * r as f32);
                let e = [p(a0, q0), p(a0 + zahl as f32 * 1.05, q0), p(a0 + zahl as f32 * 1.05, q1), p(a0, q1)];
                if nah {
                    for i in 0..zahl {
                        let (x0, x1) = (a0 + i as f32 * 1.05 + 0.02, a0 + (i + 1) as f32 * 1.05 - 0.02);
                        bp.flaeche(TAFEL, &[p(x0, q0), p(x1, q0), p(x1, q1), p(x0, q1)], k.d(0.0, ny, s * nb), &[fenster::T_SOLAR.an(0.0, 0.0), fenster::T_SOLAR.an(1.0, 0.0), fenster::T_SOLAR.an(1.0, 1.0), fenster::T_SOLAR.an(0.0, 1.0)]);
                    }
                } else {
                    bp.wand(GLATT, Muster::Farbe(farben::SOLAR), &e, k.d(0.0, ny, s * nb), &[[0.0; 2]; 4]);
                }
            }
        }
    }

    /// a dormer at `a` on the slope s: half its breadth; `quer`, `auf` the slope's run and rise; a shed's or a gable's roof
    #[allow(clippy::too_many_arguments)]
    fn gaube(&self, bp: &mut Bauplatz, k: &Rahmen, a: f32, s: f32, halb: f32, quer: f32, auf: f32, schlepp: bool, felder: usize) {
        let nah = self.stufe == Stufe::Nah;
        let steigt = auf / quer;
        let y = self.traufe;
        // (its foot on the slope, its front's height)
        let (hv, u) = (1.35f32, (0.30 * auf).min(0.9));
        let hoch = |b: f32| y + (k.b - b) * steigt;
        let bv = k.b - u / steigt;
        let yv = hoch(bv);
        let yo = yv + hv;
        // (where its roof meets the slope)
        let bh = (bv - hv / steigt).max(k.b - quer);
        let (st, m) = if nah { (GLATT, Muster::Farbe(if self.fenster == Art::Hoch { farben::STEIN_HELL } else { farben::HOLZ_GRAU })) } else { (GLATT, Muster::Farbe(farben::STEIN_HELL)) };
        // (its cheeks: slates, sheet, boards)
        let (ws, wm) = if nah { match self.wurf >> 23 & 3 { 0 => (SCHIEFER, Muster::Meter(farben::dach(9, 0))), 1 => (FALZ, Muster::Meter(farben::ZINK)), 2 => (stoffe::BRETT, Muster::Meter(farben::HOLZ_DUNKEL)), _ => (GLATT, Muster::Farbe(farben::ZINK)) } } else { (st, m) };
        let p = |x: f32, y: f32, b: f32| k.p(a + x, y, s * b);
        for q in [-1.0f32, 1.0] {
            bp.wand(ws, wm, &[p(q * halb, yv, bv), p(q * halb, yo, bv), p(q * halb, yo.min(hoch(bh)), bh)], k.d(q, 0.0, 0.0), &[[0.0, 0.0], [0.0, hv], [bv - bh, hv]]);
        }
        let vorn = k.d(0.0, 0.0, s);
        bp.wand(st, m, &[p(-halb, yv, bv), p(halb, yv, bv), p(halb, yo, bv), p(-halb, yo, bv)], vorn, &[[0.0; 2]; 4]);
        // ---- its windows
        let je = 2.0 * halb / felder as f32;
        for i in 0..felder {
            let m = -halb + (i as f32 + 0.5) * je;
            let hw = (0.5 * je - 0.16).min(0.62);
            let e = [p(m - hw, yv + 0.16, bv + 0.02), p(m + hw, yv + 0.16, bv + 0.02), p(m + hw, yo - 0.10, bv + 0.02), p(m - hw, yo - 0.10, bv + 0.02)];
            if nah || !self.knapp {
                let w = |k: u32| wuerfel(self.wurf, 60 + k + i as u32 + (a * 10.0) as i32 as u32);
                let u = stoffe::Bucht { tuch: Some((w(0) * 11.0) as u8).filter(|t| *t < 8), an: w(200) < 0.34, samen: (w(400) * 256.0) as u8 };
                let art = if self.fenster == Art::Hoch { Art::Zwei } else { self.fenster };
                let z = Bild::raum(rahmen::fenster(match art { Art::Klein | Art::Zwei | Art::Modern => art, _ => Art::Zwei }, self.farbe, false), [2.0 * hw, yo - yv - 0.26], raeume::WOHNEN, u);
                // (seen from before it: its left is where the way along the ridge comes from on that side)
                let (l, r) = if k.d(1.0, 0.0, 0.0)[0] * s * k.d(0.0, 0.0, 1.0)[2] - k.d(1.0, 0.0, 0.0)[2] * s * k.d(0.0, 0.0, 1.0)[0] > 0.0 { (0.0, 1.0) } else { (1.0, 0.0) };
                bp.flaeche(z.stoff(), &e, z.normale(vorn), &[z.an(l, 0.0), z.an(r, 0.0), z.an(r, 1.0), z.an(l, 1.0)]);
            } else {
                bp.wand(GLATT, Muster::Farbe(farben::GLAS), &e, vorn, &[[0.0; 2]; 4]);
            }
        }
        if nah {
            // (a sill before its windows, a board at each corner)
            let q = [[0.0f32; 2]; 4];
            bp.wand(GLATT, Muster::Farbe(farben::ZINK), &[p(-halb - 0.05, yv + 0.13, bv + 0.10), p(halb + 0.05, yv + 0.13, bv + 0.10), p(halb + 0.05, yv + 0.16, bv), p(-halb - 0.05, yv + 0.16, bv)], [0.0, 0.95, 0.3], &q);
            bp.wand(GLATT, Muster::Farbe(farben::ZINK), &[p(-halb - 0.05, yv + 0.07, bv + 0.10), p(halb + 0.05, yv + 0.07, bv + 0.10), p(halb + 0.05, yv + 0.13, bv + 0.10), p(-halb - 0.05, yv + 0.13, bv + 0.10)], vorn, &q);
        }
        // ---- its roof
        let (o, v) = (halb + 0.12, bv + 0.16);
        if schlepp {
            let zurueck = (bh - 0.35 * (bh - (k.b - quer))).max(0.05);
            let yh = hoch(zurueck).max(yo + 0.12) + 0.03;
            self.schraege_welt(bp, &[p(-o, yo + 0.02, v), p(o, yo + 0.02, v), p(o, yh, zurueck), p(-o, yh, zurueck)]);
            bp.wand(GLATT, Muster::Farbe(farben::ZINK), &[p(-o, yo - 0.10, v), p(o, yo - 0.10, v), p(o, yo + 0.03, v), p(-o, yo + 0.03, v)], vorn, &[[0.0; 2]; 4]);
        } else {
            let g = 0.62;
            let hinten = ((yo + g - y) / steigt).min(k.b - 0.05);
            let (b1, b2) = (bh - 0.05, (k.b - hinten).max(0.02));
            for q in [-1.0f32, 1.0] {
                self.schraege_welt(bp, &[p(q * o, yo - 0.05, v), p(0.0, yo + g, v), p(0.0, yo + g, b2), p(q * o, yo - 0.05, b1)]);
            }
            bp.wand(st, m, &[p(-halb, yo, bv), p(halb, yo, bv), p(0.0, yo + g - 0.05, bv)], vorn, &[[0.0; 2]; 3]);
        }
    }

    fn schraege_welt(&self, bp: &mut Bauplatz, w: &[V]) {
        let mut n = einheit(kreuz(minus(w[1], w[0]), minus(w[2], w[0])));
        if n[1] < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        let quer = if n[1] > 0.999 { [1.0, 0.0, 0.0] } else { einheit(kreuz([0.0, 1.0, 0.0], n)) };
        let auf = kreuz(n, quer);
        let auf = if auf[1] < 0.0 { [-auf[0], -auf[1], -auf[2]] } else { auf };
        let q: [[f32; 2]; 4] = core::array::from_fn(|i| { let d = minus(w[i.min(w.len() - 1)], w[0]); [punkt(d, quer), punkt(d, auf)] });
        let (s, m) = self.muster();
        bp.wand(s, m, w, n, &q[..w.len()]);
    }
}
