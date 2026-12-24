// bild_land/haeuser/tiefe -- what gives a front its depth: how far its windows lie back, what stands out of it, what hangs over it.
// (Its flat traces, its small things: zierde.rs.  Called from wand.rs and dach.rs; each function is one part of a front and asks for nothing but the
// wing and the wall's frame, so another one is a function here and a line there.)
//
//   rueckt            how far back a window lies
//   zier              how a house of 1890 shows itself: one way for all its windows
//   profil            a moulding along a wall, of any outline: half the points of a box and it looks like stone
//   gewaende          a rich window's surround, its sill on brackets, what stands over it: a gable, an arch, a cornice, a keystone
//   schlicht          a plain window's sill, a band of paint or bricks about it, the box of its roller shutter
//   gurte, ecken      the courses between storeys, the blocks at the corners
//   portal            a town house's door
//   traufgesims       the cornice under the eaves, on brackets at houses of 1890
//   strassenbalkon    balconies of iron and stone to the street
//   sparren, rinne    a roof's edge: rafters' ends, the gutter

use landstrich::typen::{merkmal, Dachform, Fassade, Hausart};

use super::dach::{hat_giebel, Dach};
use super::farben::{self, Fach};
use super::fenster::{masse, Art};
use super::form::{wuerfel, wurzel, Bauplatz, Muster, Rahmen, V};
use super::stoffe::{BOSSE, GLATT};
use super::wand::Fluegel;
use super::Stufe;

/// how far the foot of a house stands out (m)
pub const SOCKEL_VOR: f32 = 0.08;
/// how far a surround of stone, a timber stands out of the wall
pub const GEWAENDE_VOR: f32 = 0.06;
pub const BALKEN_VOR: f32 = 0.022;
/// how broad a surround is
const GEWAENDE: f32 = 0.14;

/// how a house of 1890 shows itself
#[derive(Clone, Copy, Debug)]
pub struct Zier {
    /// what stands over the windows of its first floor: 0 gables and arches by turns, 1 cornices on a frieze, 2 keystones, 3 nothing
    pub kopf: u8,
    /// its ground floor is of large blocks, its corners are, how many courses run round it
    pub bosse: bool,
    pub ecken: bool,
    pub gurte: u8,
}

/// a course between two storeys, a cornice over a window: outlines for `profil`
const GURT: [[f32; 2]; 8] = [[0.0, -0.17], [0.045, -0.15], [0.055, -0.05], [0.09, 0.0], [0.14, 0.025], [0.14, 0.09], [0.10, 0.12], [0.0, 0.17]];
const GESIMS: [[f32; 2]; 6] = [[0.0, 0.0], [0.06, 0.02], [0.10, 0.075], [0.17, 0.09], [0.17, 0.13], [0.0, 0.17]];

impl Fluegel<'_> {
    /// how far back a window of this kind lies in its wall (m)
    pub fn rueckt(&self, art: Art) -> f32 {
        match art {
            Art::Hoch => 0.27,
            // (in a timbered wall it stands nearly at its face)
            Art::Klein | Art::Stall => if matches!(self.t.fassade, Fassade::Bruchstein | Fassade::Sandstein) { 0.32 } else if self.t.fassade == Fassade::Fachwerk { 0.055 } else { 0.21 },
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

    /// is the wall n a front with ornament: a town house's of 1890 to the street
    pub(super) fn reich(&self, n: usize) -> bool {
        self.schau[n & 3] && self.stil.art == Art::Hoch && matches!(self.t.fassade, Fassade::Putz | Fassade::Backstein | Fassade::Klinker | Fassade::Sandstein)
    }

    /// the cornice under the eaves: a board at a plain house; at a rich one two steps on brackets
    pub fn traufgesims(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, y1: f32) {
        let t = self.t;
        if hat_giebel(t, n) || t.dach == Dachform::Ohne || s.a < 1.5 {
            return;
        }
        if !self.reich(n) {
            if matches!(self.stil.art, Art::Klein | Art::Zwei | Art::Hoch) && matches!(t.fassade, Fassade::Putz | Fassade::Backstein | Fassade::Klinker | Fassade::Sandstein) {
                let o = self.unter_dach(0.12, y1);
                self.profil(bp, s, [-s.a, s.a], o, &[[0.0, -0.20], [0.05, -0.18], [0.07, -0.10], [0.12, -0.06], [0.12, 0.0], [0.0, 0.0]], farben::STEIN_HELL, false);
            }
            return;
        }
        let f = self.stein();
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
        let k = ((o - unten) / 0.30).min(1.0);
        self.profil(bp, s, [-s.a, s.a], o, &[[0.0, -0.30 * k], [0.45 * weit, -0.28 * k], [0.55 * weit, -0.20 * k], [0.60 * weit, -0.17 * k], [0.90 * weit, -0.16 * k], [weit, -0.10 * k], [weit, -0.02], [0.0, 0.0]], f, true);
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

    /// the colour of its dressed stone
    pub(super) fn stein(&self) -> Fach {
        if self.haus.wurf & 0x700 == 0 { farben::WEISS } else if self.haus.wurf & 0x700 == 0x100 { farben::BEIGE } else { farben::STEIN_HELL }
    }

    pub fn zier(&self, n: usize) -> Zier {
        if !self.reich(n) {
            return Zier { kopf: 3, bosse: false, ecken: false, gurte: 0 };
        }
        let w = |k: u32| wuerfel(self.haus.wurf, k);
        let putz = self.t.fassade == Fassade::Putz;
        Zier {
            kopf: [0, 1, 0, 2, 1, 3, 2, 1][(w(612) * 8.0) as usize & 7],
            bosse: matches!(self.t.fassade, Fassade::Putz | Fassade::Sandstein) && self.t.geschosse >= 3 && w(610) < 0.55,
            ecken: putz && w(613) < 0.30,
            gurte: if w(614) < 0.45 { 2 } else { 1 },
        }
    }

    /// a moulding before the wall from x0 to x1: its outline from below, (how far out, how high).  Where it bends little it looks round, else it has an edge
    #[allow(clippy::too_many_arguments)]
    pub(super) fn profil(&self, bp: &mut Bauplatz, s: &Rahmen, [x0, x1]: [f32; 2], y: f32, p: &[[f32; 2]], f: Fach, enden: bool) {
        let n = p.len();
        if n < 2 || x1 - x0 < 0.01 {
            return;
        }
        // (each face looks to the right of its way up)
        let nr = |i: usize| -> [f32; 2] { let (dx, dy) = (p[i + 1][0] - p[i][0], p[i + 1][1] - p[i][1]); let l = wurzel(dx * dx + dy * dy).max(1e-6); [dy / l, -dx / l] };
        let m = bp.netz(GLATT);
        let uv = [f.mitte(x0 + s.a), f.mitte(x1 + s.a)];
        let mut alt: Option<u32> = None;
        for i in 0..n {
            let (vor, nach) = ((i > 0).then(|| nr(i - 1)), (i + 1 < n).then(|| nr(i)));
            let rund = match (vor, nach) { (Some(a), Some(b)) => a[0] * b[0] + a[1] * b[1] > 0.55, _ => true };
            let mut ecke = |q: [f32; 2]| -> u32 {
                let k = m.0.len() as u32;
                for (x, u) in [(x0, uv[0]), (x1, uv[1])] {
                    m.0.push(s.p(x, y + p[i][1], p[i][0]));
                    m.1.push(s.d(0.0, q[1], q[0]));
                    m.2.push(u);
                }
                k
            };
            let mitte = |a: [f32; 2], b: [f32; 2]| { let q = [a[0] + b[0], a[1] + b[1]]; let l = wurzel(q[0] * q[0] + q[1] * q[1]).max(1e-6); [q[0] / l, q[1] / l] };
            let (unten, oben) = match (vor, nach) {
                (Some(a), Some(b)) if rund => { let k = ecke(mitte(a, b)); (k, k) }
                (Some(a), Some(b)) => (ecke(a), ecke(b)),
                (Some(a), None) => { let k = ecke(a); (k, k) }
                (None, Some(b)) => { let k = ecke(b); (k, k) }
                _ => return,
            };
            if let Some(a) = alt {
                // (richten turns them to their normals)
                m.3.extend([a, a + 1, unten + 1, a, unten + 1, unten]);
            }
            alt = Some(oben);
        }
        if enden {
            let q = Muster::Farbe(f);
            for (x, d) in [(x0, -1.0f32), (x1, 1.0)] {
                let mut e: [V; 12] = [[0.0; 3]; 12];
                let k = n.min(12);
                for i in 0..k {
                    e[i] = s.p(x, y + p[i][1], p[i][0]);
                }
                bp.wand(GLATT, q, &e[..k], s.d(d, 0.0, 0.0), &[[0.0; 2]; 12][..k]);
            }
        }
    }

    /// a sill of stone: it falls outwards, a drip under it; `vor` before the wall
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sohlbank(&self, bp: &mut Bauplatz, s: &Rahmen, k: [f32; 2], fu: f32, vor: f32, f: Fach, enden: bool) {
        let d = 0.05 + 0.4 * vor;
        self.profil(bp, s, [k[0] - 0.06, k[1] + 0.06], fu, &[[0.0, -d], [vor, -0.75 * d], [vor, -0.018], [0.0, 0.012]], f, enden);
    }

    /// a rich house's window: k from .. to, its sill and lintel; [wall, storey, bay]; the storey's top
    pub(super) fn gewaende(&self, bp: &mut Bauplatz, s: &Rahmen, k: [f32; 2], [fu, fo]: [f32; 2], [n, g, i]: [u32; 3], y1: f32) {
        const B: f32 = GEWAENDE;
        const V: f32 = GEWAENDE_VOR;
        let (z, f) = (self.zier(n as usize), self.stein());
        let m = Muster::Farbe(f);
        let q = [[0.0f32; 2]; 4];
        if g == 0 && z.bosse {
            // (blocks need no frame: a keystone, a flat arch of three)
            let x = 0.5 * (k[0] + k[1]);
            self.keil(bp, s, x, [fo - 0.005, fo + 0.34], [0.10, 0.15], 0.075, f);
            self.sohlbank(bp, s, k, fu, 0.12, f, true);
            return;
        }
        // ---- the frame: its face, its outer edges (the inner ones are the reveal's)
        let ohr = if z.kopf == 2 { 0.06 } else { 0.0 };
        for (x, d) in [(k[0], -1.0f32), (k[1], 1.0)] {
            let (a, e) = (x.min(x + d * B), x.max(x + d * B));
            bp.wand(GLATT, m, &[s.p(a, fu, V), s.p(e, fu, V), s.p(e, fo + B, V), s.p(a, fo + B, V)], s.d(0.0, 0.0, 1.0), &q);
            let o = x + d * B;
            bp.wand(GLATT, m, &[s.p(o, fu, 0.0), s.p(o, fu, V), s.p(o, fo + B, V), s.p(o, fo + B, 0.0)], s.d(d, 0.0, 0.0), &q);
            if ohr > 0.0 {
                // (it widens at its top)
                self.leiste(bp, s, [o.min(o + d * ohr), o.max(o + d * ohr)], [fo - 0.10, fo + B], V, f);
            }
        }
        bp.wand(GLATT, m, &[s.p(k[0], fo, V), s.p(k[1], fo, V), s.p(k[1], fo + B, V), s.p(k[0], fo + B, V)], s.d(0.0, 0.0, 1.0), &q);
        bp.wand(GLATT, m, &[s.p(k[0] - B, fo + B, V), s.p(k[1] + B, fo + B, V), s.p(k[1] + B, fo + B, 0.0), s.p(k[0] - B, fo + B, 0.0)], [0.0, 1.0, 0.0], &q);
        // ---- the sill, on two brackets where it shows
        self.sohlbank(bp, s, [k[0] - B, k[1] + B], fu, 0.15, f, true);
        let schau = g == 1 && self.t.geschosse > 2;
        if schau && z.kopf < 2 {
            for x in [k[0] - 0.5 * B, k[1] + 0.5 * B] {
                self.konsole(bp, s, x, [fu - 0.36, fu - 0.10], 0.055, 0.10, f);
            }
        }
        // ---- what stands over it
        let (a, e, o) = (k[0] - B, k[1] + B, fo + B);
        let platz = y1 - 0.14 - o;
        match z.kopf {
            0 if schau && platz > 0.34 => {
                self.verdachung(bp, s, [a - 0.09, e + 0.09], o + 0.10, i & 1 == 1, (platz - 0.16).min(0.36), f);
            }
            0 | 1 if g >= 1 && platz > 0.30 && (schau || g == 2 || z.kopf == 1) => {
                self.leiste(bp, s, [a + 0.02, e - 0.02], [o, o + 0.11], 0.035, f);
                self.profil(bp, s, [a - 0.08, e + 0.08], o + 0.11, &GESIMS, f, true);
            }
            2 => self.keil(bp, s, 0.5 * (k[0] + k[1]), [fo - 0.01, fo + B + 0.10], [0.085, 0.125], V + 0.05, f),
            _ => {}
        }
    }

    /// a keystone: broader at its top
    #[allow(clippy::too_many_arguments)]
    fn keil(&self, bp: &mut Bauplatz, s: &Rahmen, x: f32, [u, o]: [f32; 2], [bu, bo]: [f32; 2], vor: f32, f: Fach) {
        let m = Muster::Farbe(f);
        let q = [[0.0f32; 2]; 4];
        let v = vor * 0.8;
        bp.wand(GLATT, m, &[s.p(x - bu, u, v), s.p(x + bu, u, v), s.p(x + bo, o, vor), s.p(x - bo, o, vor)], s.d(0.0, 0.0, 1.0), &q);
        for d in [-1.0f32, 1.0] {
            bp.wand(GLATT, m, &[s.p(x + d * bu, u, 0.0), s.p(x + d * bu, u, v), s.p(x + d * bo, o, vor), s.p(x + d * bo, o, 0.0)], s.d(d, 0.0, 0.0), &q);
        }
        bp.wand(GLATT, m, &[s.p(x - bo, o, vor), s.p(x + bo, o, vor), s.p(x + bo, o, 0.0), s.p(x - bo, o, 0.0)], [0.0, 1.0, 0.0], &q);
        bp.wand(GLATT, m, &[s.p(x - bu, u, v), s.p(x + bu, u, v), s.p(x + bu, u, 0.0), s.p(x - bu, u, 0.0)], [0.0, -1.0, 0.0], &q);
    }

    /// a bracket: it swings out from its foot to its top
    #[allow(clippy::too_many_arguments)]
    fn konsole(&self, bp: &mut Bauplatz, s: &Rahmen, x: f32, [u, o]: [f32; 2], halb: f32, vor: f32, f: Fach) {
        let h = o - u;
        self.profil(bp, s, [x - halb, x + halb], u, &[[0.0, 0.0], [0.35 * vor, 0.12 * h], [0.45 * vor, 0.45 * h], [0.9 * vor, 0.75 * h], [vor, h]], f, true);
    }

    /// over a window of the first floor a gable, or an arch, on a moulding: from a to e, its foot at y, `hoch`
    #[allow(clippy::too_many_arguments)]
    fn verdachung(&self, bp: &mut Bauplatz, s: &Rahmen, [a, e]: [f32; 2], y: f32, bogen: bool, hoch: f32, f: Fach) {
        let m = Muster::Farbe(f);
        const V: f32 = 0.17;
        // (what carries it, its lower moulding)
        self.leiste(bp, s, [a + 0.10, e - 0.10], [y - 0.10, y], 0.04, f);
        self.profil(bp, s, [a, e], y, &[[0.0, 0.0], [0.07, 0.01], [0.13, 0.05], [V, 0.065], [V, 0.085]], f, true);
        let u = y + 0.085;
        let (mitte, halb) = (0.5 * (a + e), 0.5 * (e - a));
        // ---- its upper edge: a strip that stands as far out, its underside, its back
        const N: usize = 7;
        let punkte = if bogen { N } else { 3 };
        let ort = |i: usize, d: f32| -> [f32; 2] {
            let t = 2.0 * i as f32 / (punkte - 1) as f32 - 1.0;
            let h = if bogen { hoch * (1.0 - t * t) } else { hoch * (1.0 - t.abs()) };
            [mitte + t * (halb - 1.6 * d), u + (h * (1.0 - 0.8 * d) - d).max(0.0)]
        };
        for i in 0..punkte - 1 {
            let (p, r, ip, ir) = (ort(i, 0.0), ort(i + 1, 0.0), ort(i, 0.075), ort(i + 1, 0.075));
            let (dx, dy) = (r[0] - p[0], r[1] - p[1]);
            let l = wurzel(dx * dx + dy * dy).max(1e-5);
            let n = s.d(-dy / l, dx / l, 0.0);
            bp.wand(GLATT, m, &[s.p(ip[0], ip[1], V), s.p(ir[0], ir[1], V), s.p(r[0], r[1], V), s.p(p[0], p[1], V)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
            bp.wand(GLATT, m, &[s.p(p[0], p[1], V), s.p(r[0], r[1], V), s.p(r[0], r[1], 0.0), s.p(p[0], p[1], 0.0)], n, &[[0.0; 2]; 4]);
            bp.wand(GLATT, m, &[s.p(ip[0], ip[1], V), s.p(ir[0], ir[1], V), s.p(ir[0], ir[1], 0.05), s.p(ip[0], ip[1], 0.05)], [-n[0], -n[1], -n[2]], &[[0.0; 2]; 4]);
        }
        // (its field lies back)
        let mut feld = [[0.0f32; 3]; 12];
        for (i, p) in feld.iter_mut().enumerate().take(punkte) {
            let q = ort(i, 0.075);
            *p = s.p(q[0], q[1], 0.05);
        }
        bp.wand(GLATT, m, &feld[..punkte], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 12][..punkte]);
    }

    /// a plain window: its sill, in some houses a band about it, a roller shutter's box
    pub(super) fn schlicht(&self, bp: &mut Bauplatz, s: &Rahmen, art: Art, k: [f32; 2], [fu, fo]: [f32; 2]) {
        let w = |n: u32| wuerfel(self.haus.wurf, 630 + n);
        self.sohlbank(bp, s, k, fu, if art == Art::Stall { 0.06 } else { 0.085 }, if art == Art::Klein { farben::STEIN } else { farben::STEIN_HELL }, true);
        let putz = self.t.fassade == Fassade::Putz;
        if putz && art != Art::Stall && w(0) < 0.42 {
            self.fasche(bp, s, k, [fu, fo], 0.11, if w(1) < 0.6 { farben::WEISS } else { farben::STEIN_HELL });
        }
    }

    /// a band about a window, painted or of smoother plaster: a finger thick
    pub(super) fn fasche(&self, bp: &mut Bauplatz, s: &Rahmen, k: [f32; 2], [fu, fo]: [f32; 2], b: f32, f: Fach) {
        let m = bp.netz(GLATT);
        let o = m.0.len() as u32;
        // (one strip of three pieces: eight corners)
        for (x, i) in [(k[0] - b, k[0]), (k[1] + b, k[1])] {
            m.0.extend([s.p(x, fu, 0.012), s.p(i, fu, 0.012), s.p(i, fo, 0.012), s.p(x, fo + b, 0.012)]);
        }
        m.1.extend([s.d(0.0, 0.0, 1.0); 8]);
        m.2.extend([f.mitte(k[0] + s.a); 8]);
        m.3.extend([0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6, 3, 2, 6, 3, 6, 7].map(|i| i + o));
    }

    /// the courses round a rich house: over its ground floor, under its last storey
    pub(super) fn gurte(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, y0: f32, laden: bool) {
        let t = self.t;
        let (z, f) = (self.zier(n), self.stein());
        if !self.reich(n) {
            return;
        }
        if t.geschosse > 1 && !laden {
            self.profil(bp, s, [-s.a, s.a], y0 + self.hoch, &GURT, f, false);
        }
        if z.gurte > 1 && t.geschosse > 3 {
            self.profil(bp, s, [-s.a, s.a], y0 + (t.geschosse as f32 - 1.0) * self.hoch, &GURT.map(|p| [0.7 * p[0], 0.7 * p[1]]), f, false);
        }
        // ---- blocks at the corners: one strip of them
        if z.ecken && s.a > 2.5 {
            let (u, o) = (y0 + if laden || z.bosse { self.hoch + 0.19 } else { 0.48 }, y0 + t.geschosse as f32 * self.hoch - 0.48);
            const V: f32 = 0.045;
            for d in [-1.0f32, 1.0] {
                let (a, e) = ((d * s.a).min(d * (s.a - 0.55)), (d * s.a).max(d * (s.a - 0.55)));
                self.stueck(bp, s, (BOSSE, Muster::Meter(f)), [a, e], [u, o], V);
                let i = d * (s.a - 0.55);
                bp.wand(GLATT, Muster::Farbe(f), &[s.p(i, u, 0.0), s.p(i, u, V), s.p(i, o, V), s.p(i, o, 0.0)], s.d(-d, 0.0, 0.0), &[[0.0; 2]; 4]);
            }
        }
    }

    /// the same front in the middle distance: its courses, its corners, the cornice, the gables over its windows, the frame of its door as faces alone
    pub(super) fn zier_fern(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, [y0, y1]: [f32; 2]) {
        let t = self.t;
        let (z, f) = (self.zier(n), self.stein());
        let laden = n == 0 && t.hat(merkmal::LADEN);
        let band = |bp: &mut Bauplatz, k: [f32; 2], y: [f32; 2], vor: f32| self.stueck(bp, s, (GLATT, Muster::Farbe(f)), k, y, vor);
        if t.geschosse > 1 && !laden {
            band(bp, [-s.a, s.a], [y0 + self.hoch - 0.12, y0 + self.hoch + 0.12], 0.10);
        }
        if z.gurte > 1 && t.geschosse > 3 {
            let y = y0 + (t.geschosse as f32 - 1.0) * self.hoch;
            band(bp, [-s.a, s.a], [y - 0.08, y + 0.08], 0.07);
        }
        if t.dach != Dachform::Ohne && !hat_giebel(t, n) {
            band(bp, [-s.a, s.a], [y1 - 0.42, y1 - 0.12], 0.14);
        }
        if z.ecken && s.a > 2.5 {
            for d in [-1.0f32, 1.0] {
                band(bp, [(d * s.a).min(d * (s.a - 0.55)), (d * s.a).max(d * (s.a - 0.55))], [y0 + if laden || z.bosse { self.hoch } else { 0.48 }, y1 - 0.42], 0.05);
            }
        }
        if z.kopf == 0 && t.geschosse > 2 {
            // (what the picture has over every window already is their foot)
            let (art, zahl) = self.felder(s, n, 1);
            let m = Muster::Farbe(f);
            for i in 0..zahl {
                let (x, hw) = self.achse(s, n, i);
                let y = y0 + self.hoch * (1.0 + masse(art).oben) + 0.24;
                let b = hw + GEWAENDE + 0.09;
                bp.wand(GLATT, m, &[s.p(x - b, y, 0.12), s.p(x + b, y, 0.12), s.p(x, y + 0.36, 0.12)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 3]);
            }
        }
        if n == 0 && t.hat(merkmal::TUER) && !laden {
            let (halb, hoch) = self.tuermass(self.hoch);
            let (x, _) = self.achse(s, 0, self.felder(s, 0, 0).1 / 2);
            band(bp, [x - halb - 0.28, x + halb + 0.28], [y0, y0 + hoch + 0.36], 0.04);
        }
    }

    /// a town house's door: a pillar at each side, a beam and a cornice on them; k from .. to, its sill and top
    pub(super) fn portal(&self, bp: &mut Bauplatz, s: &Rahmen, k: [f32; 2], [y0, y1]: [f32; 2]) {
        let f = self.stein();
        let w = |n: u32| wuerfel(self.haus.wurf, 640 + n);
        for (i, d) in [(0usize, -1.0f32), (1, 1.0)] {
            let (a, e) = (k[i].min(k[i] + d * 0.26), k[i].max(k[i] + d * 0.26));
            self.leiste(bp, s, [a, e], [y0 + 0.20, y1 + 0.02], 0.10, f);
            self.leiste(bp, s, [a - 0.03, e + 0.03], [y0 - 0.02, y0 + 0.22], 0.15, f);
            // (its head)
            self.profil(bp, s, [a - 0.03, e + 0.03], y1 - 0.08, &[[0.10, 0.0], [0.13, 0.03], [0.15, 0.09], [0.15, 0.13]], f, true);
        }
        let (a, e) = (k[0] - 0.29, k[1] + 0.29);
        self.leiste(bp, s, [a, e], [y1 + 0.05, y1 + 0.24], 0.11, f);
        if y1 + 0.75 < y0 + self.hoch + 0.55 && w(0) < 0.45 && self.t.geschosse > 1 {
            self.verdachung(bp, s, [a - 0.06, e + 0.06], y1 + 0.24, w(1) < 0.5, 0.30, f);
        } else {
            self.profil(bp, s, [a - 0.07, e + 0.07], y1 + 0.24, &GESIMS, f, true);
        }
    }

    /// in which bay of its front a town house has balconies to the street
    pub(super) fn strassenbalkone(&self, s: &Rahmen, n: usize) -> Option<u32> {
        let t = self.t;
        let zahl = self.felder(s, n, 1).1;
        (n == 0 && self.haus.art == Hausart::Stadthaus && self.reich(0) && t.geschosse >= 3 && t.ab <= 0.05 && !t.hat(merkmal::ERKER) && wuerfel(self.haus.wurf, 611) <= 0.24 && zahl >= 3).then_some(zahl / 2)
    }

    /// balconies to the street, one over the other in one bay, on brackets of stone behind iron: at some town houses of 1890
    pub fn strassenbalkon(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, y0: f32) {
        let t = self.t;
        let Some(feld) = self.strassenbalkone(s, n) else { return };
        let zahl = self.felder(s, n, 1).1;
        let (x, _) = self.achse(s, n, feld);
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
