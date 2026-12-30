// bild_land/haeuser/dinge -- what stands about in a place: lamps, benches, cars, containers, wagons, stalls, graves ...  Each kind is a few small
// meshes made here once (its foot at the origin, its front to +z), put into the scene as often as it stands there
//
//   Modell     a kind's shapes: what is drawn near by, what from afar, how small it may get before it goes
//   alle       every kind of Dingart with its variants (colours of cars, sorts of goods)


use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::typen::Dingart;

use super::farben::{self, Fach};
use super::fenster::{self, Tafel};
use super::form::{einheit, plus, wuerfel, Bauplatz, Muster, V};
use super::stoffe::{BALKEN, BETON, BRUCH, GLATT, LACK, TAFEL};
use super::stoffe_anlagen::{LACKIERT, ROSTIG, VERZINKT};
use crate::bild_land::Stoff;
use crate::bild_weite::Netz;

pub struct Modell {
    pub nah: Vec<(Stoff, Netz)>,
    /// from afar (empty: the same)
    pub fern: Vec<(Stoff, Netz)>,
    /// below this share of the view's height it is not drawn, below `wechsel` as from afar
    pub weg: f32,
    pub wechsel: f32,
}

/// how many variants a kind has
pub fn zahl(a: Dingart) -> usize {
    if let Some(n) = super::hofdinge::zahl(a).or_else(|| super::baudinge::zahl(a)).or_else(|| super::technik::zahl(a)).or_else(|| super::technik::maschinen::zahl(a)) {
        return n;
    }
    match a {
        Dingart::Auto => 3 * LACKE.len(),
        Dingart::Lieferwagen | Dingart::Container => 6,
        Dingart::Marktstand | Dingart::Sonnenschirm | Dingart::Gueterwagen | Dingart::Felsblock | Dingart::Grabstein | Dingart::Boot | Dingart::Muellcontainer | Dingart::Fass => 3,
        Dingart::Leitungsmast => 4,
        Dingart::Bank | Dingart::Brunnen | Dingart::Denkmal | Dingart::Strohballen | Dingart::Holzstapel | Dingart::Kesselwagen | Dingart::Wachhaus | Dingart::Schild | Dingart::Laterne => 2,
        _ => 1,
    }
}

/// which variant one is (its throw)
pub fn wahl(a: Dingart, wurf: u16) -> usize {
    match a {
        // (what the crate says with it: 1 a fountain in a basin, 3 a goal, 0 a mast)
        Dingart::Brunnen => (wurf == 1) as usize,
        Dingart::Leitungsmast => (wurf as usize).min(3),
        // (landstrich boote.rs: one that boats are made fast to)
        Dingart::Poller => if wurf >> 15 == 1 { 2 } else { (wurf >> 3) as usize % 2 },
        _ => super::technik::zahl(a).map_or_else(|| (wurf >> 3) as usize % zahl(a), |n| (wurf as usize).min(n - 1)),
    }
}

/// is it large enough to be seen from the air (it comes with the town's middle stage)
pub fn gross(a: Dingart) -> bool {
    use Dingart as D;
    super::hofdinge::gross(a) || super::baudinge::gross(a) || super::technik::gross(a) || matches!(a, D::Auto | D::Lieferwagen | D::Container | D::Laterne | D::Denkmal | D::Brunnen | D::Fahnenmast | D::Traktor | D::Anhaenger | D::Bagger | D::Boot | D::Strohballen | D::Holzstapel | D::Rohre | D::Strommast | D::Leitungsmast | D::Oberleitungsmast
        | D::Gueterwagen | D::Kesselwagen | D::Flachwagen | D::Lokomotive | D::Marktstand | D::Sonnenschirm | D::Haltestelle | D::Hochsitz | D::Felsblock | D::Wachhaus | D::Muellcontainer | D::Schranke | D::Palettenstapel | D::Litfasssaeule | D::Gabelstapler)
}

const LACKE: [Fach; 9] = [farben::SILBER, farben::WEISS, farben::SCHWARZ, farben::STAHL, farben::BLAU, farben::ROT, farben::TUER_GRUEN, farben::BEIGE, farben::WEINROT];

/// a small builder about the origin
pub(in crate::bild_land) struct W {
    pub(super) b: Bauplatz,
    /// near by a colour stands for what it is the colour of: timber has its grain, steel its zinc, paint its chips (`stoff_von`)
    stoffe: bool,
}

/// what has this colour is made of (GLATT: rubber, glass, straw, lamps ... a colour alone)
fn stoff_von(f: Fach) -> Stoff {
    use farben as c;
    match f {
        c::HOLZ | c::HOLZ_DUNKEL | c::HOLZ_GRAU | c::HOLZ_HELL | c::TUER_BRAUN => BALKEN,
        c::STEIN | c::STEIN_HELL | c::SOCKEL | c::FELS | c::BETON | c::BETON_DUNKEL | c::SCHUTT | c::KAMIN => BETON,
        c::STAHL | c::STAHL_HELL | c::ZINK | c::SILBER | c::GRAU => VERZINKT,
        c::ROST => ROSTIG,
        c::ROT | c::BLAU | c::GRUEN | c::GELB | c::ORANGE | c::WEINROT | c::TARN | c::TUER_GRUEN | c::TUER_BLAU | c::TUER_ROT | c::WEISS | c::STAHL_DUNKEL | c::BRONZE | c::KUPFER => LACKIERT,
        _ => GLATT,
    }
}

pub(super) const U: (f32, f32) = (1.0, 0.0);
pub(super) const Z: (f32, f32) = (0.0, 1.0);

impl W {
    pub(super) fn neu() -> W {
        W { b: Bauplatz::neu([0.0; 2]), stoffe: false }
    }

    /// for what one sees near by
    pub(super) fn nah() -> W {
        W { stoffe: true, ..W::neu() }
    }

    /// (in a colour alone, or with its material's pattern in metres)
    fn womit(&self, s: Stoff, f: Fach) -> (Stoff, Muster) {
        match if self.stoffe && s == GLATT { stoff_von(f) } else { GLATT } {
            GLATT => (s, Muster::Farbe(f)),
            t => (t, Muster::Meter(f)),
        }
    }

    pub(super) fn fertig(self) -> Vec<(Stoff, Netz)> {
        let mut t = self.b.teile;
        t.retain(|t| !t.1.3.is_empty());
        for t in &mut t {
            crate::bild_weite::richten(&mut t.1);
        }
        t
    }

    /// a box: its middle (x, z), its size, from y0 to y1
    pub(super) fn kiste(&mut self, f: Fach, [x, z]: [f32; 2], [b, l]: [f32; 2], y: [f32; 2]) {
        let (s, m) = self.womit(GLATT, f);
        self.b.kasten(s, m, [x, 0.0, z], U, Z, [0.5 * b, 0.5 * l], y, true);
    }

    pub(super) fn kiste_aus(&mut self, s: Stoff, f: Fach, [x, z]: [f32; 2], [b, l]: [f32; 2], y: [f32; 2]) {
        let (s, m) = self.womit(s, f);
        self.b.kasten(s, m, [x, 0.0, z], U, Z, [0.5 * b, 0.5 * l], y, true);
    }

    pub(super) fn stab(&mut self, f: Fach, a: V, b: V, d: f32) {
        self.b.stab(self.womit(GLATT, f).0, f, a, b, d);
    }

    pub(super) fn rohr(&mut self, f: Fach, a: V, b: V, r: f32, n: usize) {
        match self.womit(GLATT, f) {
            // (thick enough to see what it is of)
            (s, Muster::Meter(_)) if r > 0.09 && n > 4 => self.rolle(s, f, a, b, r, n),
            (s, _) => self.b.rohr(s, f, a, b, [r, r], n),
        }
    }

    pub(in crate::bild_land) fn dreh(&mut self, f: Fach, o: V, p: &[[f32; 2]], n: usize) {
        match self.womit(GLATT, f) {
            (s, Muster::Meter(_)) if p.iter().any(|q| q[0] > 0.2) => self.walze(s, f, o, p, n),
            (s, _) => self.b.dreh(s, f, o, p, n),
        }
    }

    /// a face in one colour, seen from n
    pub(super) fn flaeche(&mut self, s: Stoff, f: Fach, p: &[V], n: V) {
        match self.womit(s, f) {
            (s, Muster::Meter(_)) => self.platte(s, f, p, n),
            (s, m) => self.b.wand(s, m, p, einheit(n), &[[0.0; 2]; 8][..p.len()]),
        }
    }

    /// both sides
    pub(super) fn blatt(&mut self, f: Fach, p: &[V], n: V) {
        self.flaeche(GLATT, f, p, n);
        self.flaeche(GLATT, f, p, [-n[0], -n[1], -n[2]]);
    }

    pub(super) fn bild(&mut self, t: Tafel, p: [V; 4], n: V) {
        self.b.flaeche(TAFEL, &p, einheit(n), &[t.an(0.0, 0.0), t.an(1.0, 0.0), t.an(1.0, 1.0), t.an(0.0, 1.0)]);
    }

    /// a wheel: its axle along x
    pub(super) fn rad(&mut self, x: f32, y: f32, z: f32, r: f32, b: f32, n: usize) {
        self.rohr(farben::REIFEN, [x - 0.5 * b, y, z], [x + 0.5 * b, y, z], r, n);
        for s in [-1.0f32, 1.0] {
            let p: Vec<V> = (0..n).map(|i| { let w = i as f32 * core::f32::consts::TAU / n as f32; [x + s * 0.5 * b, y + r * sin(w), z + r * cos(w)] }).collect();
            for i in (0..n - 1).step_by(6) {
                let e: Vec<V> = core::iter::once(p[0]).chain((i.max(1)..=(i + 6).min(n - 1)).map(|k| p[k])).collect();
                if e.len() > 2 {
                    self.b.wand(GLATT, Muster::Farbe(farben::REIFEN), &e, [s, 0.0, 0.0], &[[0.0; 2]; 8][..e.len()]);
                }
            }
            let q: Vec<V> = (0..6).map(|i| { let w = i as f32 * core::f32::consts::TAU / 6.0; [x + s * (0.5 * b + 0.006), y + 0.55 * r * sin(w), z + 0.55 * r * cos(w)] }).collect();
            self.b.wand(GLATT, Muster::Farbe(farben::STAHL_HELL), &q, [s, 0.0, 0.0], &[[0.0; 2]; 6]);
        }
    }
}

/// a car's body: sections along its length (z, lower edge, upper edge, half its breadth below and above)
fn karosse(w: &mut W, f: Fach, s: &[[f32; 5]]) {
    for k in s.windows(2) {
        let (a, b) = (k[0], k[1]);
        let n = einheit([0.0, b[0] - a[0], -(b[2] - a[2])]);
        w.flaeche(LACK, f, &[[-a[4], a[2], a[0]], [a[4], a[2], a[0]], [b[4], b[2], b[0]], [-b[4], b[2], b[0]]], if n[1] < 0.0 { [-n[0], -n[1], -n[2]] } else { n });
        for q in [-1.0f32, 1.0] {
            w.flaeche(LACK, f, &[[q * a[3], a[1], a[0]], [q * b[3], b[1], b[0]], [q * b[4], b[2], b[0]], [q * a[4], a[2], a[0]]], [q, 0.12, 0.0]);
        }
        w.flaeche(GLATT, farben::REIFEN, &[[-a[3], a[1], a[0]], [a[3], a[1], a[0]], [b[3], b[1], b[0]], [-b[3], b[1], b[0]]], [0.0, -1.0, 0.0]);
    }
    for (e, z) in [(s[0], -1.0f32), (s[s.len() - 1], 1.0)] {
        w.flaeche(LACK, f, &[[-e[3], e[1], e[0]], [e[3], e[1], e[0]], [e[4], e[2], e[0]], [-e[4], e[2], e[0]]], [0.0, 0.0, z]);
    }
}

/// the glass house of a car: from z0 to z1 at its foot (y0), a0 to a1 at the roof (y1), half as wide
fn kabine(w: &mut W, f: Fach, z: [f32; 2], a: [f32; 2], y: [f32; 2], b: [f32; 2], saeulen: &[f32]) {
    let g = fenster::T_AUTOGLAS;
    let p = |q: f32, oben: bool, z: f32| [q * if oben { b[1] } else { b[0] }, if oben { y[1] } else { y[0] }, z];
    w.bild(g, [p(-1.0, false, z[1]), p(1.0, false, z[1]), p(1.0, true, a[1]), p(-1.0, true, a[1])], [0.0, 0.7, 1.0]);
    w.bild(g, [p(-1.0, false, z[0]), p(1.0, false, z[0]), p(1.0, true, a[0]), p(-1.0, true, a[0])], [0.0, 0.7, -1.0]);
    for q in [-1.0f32, 1.0] {
        w.bild(g, [p(q, false, z[0]), p(q, false, z[1]), p(q, true, a[1]), p(q, true, a[0])], [q, 0.3, 0.0]);
        // (the posts over it)
        let v = |t: f32, h: f32| { let (u, o) = (z[0] + (z[1] - z[0]) * t, a[0] + (a[1] - a[0]) * t); let x = q * (b[0] + (b[1] - b[0]) * h + 0.008); [x, y[0] + (y[1] - y[0]) * h, u + (o - u) * h] };
        for (m, d) in saeulen.iter().map(|s| (*s, 0.022f32)).chain([(0.018, 0.018), (0.982, 0.018)]) {
            w.flaeche(LACK, f, &[v(m - d, 0.0), v(m + d, 0.0), v(m + d, 1.0), v(m - d, 1.0)], [q, 0.3, 0.0]);
        }
    }
    w.flaeche(LACK, f, &[p(-1.03, true, a[0] - 0.03), p(1.03, true, a[0] - 0.03), p(1.03, true, a[1] + 0.03), p(-1.03, true, a[1] + 0.03)], [0.0, 1.0, 0.0]);
}

fn lichter(w: &mut W, vorn: f32, hinten: f32, y: f32, b: f32) {
    for q in [-1.0f32, 1.0] {
        let x = q * b;
        w.flaeche(GLATT, farben::LICHT, &[[x - 0.16, y - 0.07, vorn], [x + 0.16, y - 0.07, vorn], [x + 0.16, y + 0.07, vorn], [x - 0.16, y + 0.07, vorn]], [0.0, 0.0, 1.0]);
        w.flaeche(GLATT, farben::ROT, &[[x - 0.14, y - 0.06, hinten], [x + 0.14, y - 0.06, hinten], [x + 0.14, y + 0.10, hinten], [x - 0.14, y + 0.10, hinten]], [0.0, 0.0, -1.0]);
    }
    for (z, s) in [(vorn + 0.004, 1.0f32), (hinten - 0.004, -1.0)] {
        w.flaeche(GLATT, farben::WEISS, &[[-0.26, y - 0.22, z], [0.26, y - 0.22, z], [0.26, y - 0.11, z], [-0.26, y - 0.11, z]], [0.0, 0.0, s]);
        w.flaeche(GLATT, farben::SCHWARZ, &[[-b - 0.1, y - 0.34, z - 0.002 * s], [b + 0.1, y - 0.34, z - 0.002 * s], [b + 0.1, y - 0.24, z - 0.002 * s], [-b - 0.1, y - 0.24, z - 0.002 * s]], [0.0, 0.0, s]);
    }
}

fn auto(v: usize, fern: bool) -> Vec<(Stoff, Netz)> {
    let mut w = W::neu();
    let f = LACKE[v / 3];
    let raeder = |w: &mut W, z: [f32; 2], x: f32, r: f32| {
        for z in z {
            for q in [-1.0f32, 1.0] {
                w.rad(q * x, r, z, r, 0.2, 12);
            }
        }
    };
    if fern {
        let (h, z0, z1) = [(1.42f32, -0.62f32, 0.20f32), (1.46, -1.55, 0.05), (1.48, -1.90, 0.20)][v % 3];
        let l = [2.2f32, 1.95, 2.3][v % 3];
        w.kiste_aus(LACK, f, [0.0, 0.0], [1.76, 2.0 * l], [0.30, 0.88]);
        let p = |x: f32, y: f32, z: f32| [x, y, z];
        w.flaeche(LACK, farben::GLAS, &[p(-0.8, 0.88, z1 + 0.65), p(0.8, 0.88, z1 + 0.65), p(0.66, h, z1), p(-0.66, h, z1)], [0.0, 0.7, 1.0]);
        w.flaeche(LACK, farben::GLAS, &[p(-0.8, 0.88, z0 - 0.42), p(0.8, 0.88, z0 - 0.42), p(0.66, h, z0), p(-0.66, h, z0)], [0.0, 0.7, -1.0]);
        for q in [-1.0f32, 1.0] {
            w.flaeche(LACK, farben::GLAS, &[p(q * 0.8, 0.88, z0 - 0.42), p(q * 0.8, 0.88, z1 + 0.65), p(q * 0.66, h, z1), p(q * 0.66, h, z0)], [q, 0.3, 0.0]);
        }
        w.flaeche(LACK, f, &[p(-0.68, h, z0), p(0.68, h, z0), p(0.68, h, z1), p(-0.68, h, z1)], [0.0, 1.0, 0.0]);
        w.kiste(farben::REIFEN, [0.0, 0.0], [1.70, 3.3], [0.0, 0.32]);
        return w.fertig();
    }
    match v % 3 {
        0 => {
            karosse(&mut w, f, &[[-2.20, 0.34, 0.74, 0.80, 0.76], [-2.02, 0.26, 0.90, 0.86, 0.80], [-1.05, 0.24, 0.95, 0.88, 0.83], [0.95, 0.24, 0.93, 0.88, 0.83], [1.90, 0.26, 0.76, 0.86, 0.78], [2.20, 0.34, 0.62, 0.78, 0.72]]);
            kabine(&mut w, f, [-1.42, 0.98], [-0.72, 0.24], [0.93, 1.42], [0.80, 0.63], &[0.30, 0.62]);
            raeder(&mut w, [-1.32, 1.36], 0.78, 0.31);
            lichter(&mut w, 2.205, -2.205, 0.64, 0.58);
        }
        1 => {
            karosse(&mut w, f, &[[-1.92, 0.34, 0.80, 0.76, 0.74], [-1.80, 0.26, 0.96, 0.83, 0.79], [0.70, 0.24, 0.94, 0.84, 0.80], [1.62, 0.26, 0.78, 0.82, 0.74], [1.92, 0.34, 0.64, 0.74, 0.68]]);
            kabine(&mut w, f, [-1.82, 0.82], [-1.48, 0.10], [0.95, 1.46], [0.78, 0.62], &[0.46]);
            raeder(&mut w, [-1.20, 1.18], 0.74, 0.30);
            lichter(&mut w, 1.925, -1.925, 0.66, 0.54);
        }
        _ => {
            karosse(&mut w, f, &[[-2.30, 0.34, 0.82, 0.80, 0.77], [-2.18, 0.26, 0.96, 0.87, 0.82], [0.92, 0.24, 0.94, 0.88, 0.83], [1.92, 0.26, 0.78, 0.86, 0.78], [2.25, 0.34, 0.64, 0.78, 0.72]]);
            kabine(&mut w, f, [-2.16, 0.98], [-1.86, 0.24], [0.95, 1.48], [0.81, 0.66], &[0.34, 0.62]);
            raeder(&mut w, [-1.36, 1.36], 0.78, 0.31);
            lichter(&mut w, 2.255, -2.305, 0.66, 0.58);
        }
    }
    w.fertig()
}

fn lieferwagen(v: usize, fern: bool) -> Vec<(Stoff, Netz)> {
    let mut w = W::neu();
    let f = [farben::WEISS, farben::WEISS, farben::GELB, farben::STAHL, farben::BLAU, farben::SILBER][v];
    if fern {
        w.kiste_aus(LACK, f, [0.0, -0.45], [1.96, 4.1], [0.35, 2.38]);
        w.kiste_aus(LACK, f, [0.0, 2.1], [1.9, 1.1], [0.35, 1.15]);
        w.flaeche(LACK, farben::GLAS, &[[-0.9, 1.15, 2.4], [0.9, 1.15, 2.4], [0.85, 2.1, 1.62], [-0.85, 2.1, 1.62]], [0.0, 0.5, 1.0]);
        w.kiste(farben::REIFEN, [0.0, 0.0], [1.86, 4.0], [0.0, 0.36]);
        return w.fertig();
    }
    karosse(&mut w, f, &[[-2.55, 0.40, 2.30, 0.95, 0.90], [-2.45, 0.32, 2.42, 0.99, 0.92], [1.10, 0.30, 2.42, 0.99, 0.92], [1.35, 0.30, 2.28, 0.99, 0.90]]);
    karosse(&mut w, f, &[[1.35, 0.30, 1.22, 0.99, 0.95], [2.20, 0.32, 1.08, 0.97, 0.90], [2.55, 0.40, 0.86, 0.90, 0.84]]);
    kabine(&mut w, f, [1.30, 2.12], [1.26, 1.42], [1.12, 2.24], [0.95, 0.89], &[]);
    for q in [-1.0f32, 1.0] {
        // (the window of the door, the seam of the load's)
        w.bild(fenster::T_AUTOGLAS, [[q * 0.985, 1.25, 0.45], [q * 0.985, 1.25, 1.36], [q * 0.945, 1.95, 1.30], [q * 0.945, 1.95, 0.45]], [q, 0.05, 0.0]);
        w.flaeche(GLATT, farben::STAHL, &[[q * 0.995, 0.5, -0.92], [q * 0.995, 0.5, -0.89], [q * 0.94, 2.25, -0.89], [q * 0.94, 2.25, -0.92]], [q, 0.0, 0.0]);
        for z in [-1.55f32, 1.65] {
            w.rad(q * 0.86, 0.34, z, 0.34, 0.22, 12);
        }
    }
    lichter(&mut w, 2.556, -2.556, 0.80, 0.66);
    w.fertig()
}

/// a wagon's frame: buffers, axles
fn untergestell(w: &mut W, l: f32, f: Fach, fern: bool) {
    w.kiste(f, [0.0, 0.0], [2.5, l], [0.95, 1.20]);
    for q in [-1.0f32, 1.0] {
        if fern {
            w.kiste(farben::STAHL_DUNKEL, [0.0, q * 0.32 * l], [1.7, 1.6], [0.02, 0.96]);
            continue;
        }
        for d in [-0.95f32, 0.95] {
            let z = q * 0.32 * l + d;
            w.rad(-0.75, 0.47, z, 0.46, 0.13, 14);
            w.rad(0.75, 0.47, z, 0.46, 0.13, 14);
            w.rohr(farben::STAHL_DUNKEL, [-0.7, 0.47, z], [0.7, 0.47, z], 0.08, 6);
        }
        w.kiste(farben::STAHL_DUNKEL, [0.95, q * 0.32 * l], [0.12, 2.6], [0.42, 0.80]);
        w.kiste(farben::STAHL_DUNKEL, [-0.95, q * 0.32 * l], [0.12, 2.6], [0.42, 0.80]);
        for x in [-0.87f32, 0.87] {
            w.rohr(farben::STAHL_DUNKEL, [x, 1.04, q * 0.5 * l], [x, 1.04, q * (0.5 * l + 0.45)], 0.10, 8);
            w.rohr(farben::STAHL_DUNKEL, [x, 1.04, q * (0.5 * l + 0.45)], [x, 1.04, q * (0.5 * l + 0.50)], 0.22, 10);
        }
    }
}

pub fn modell(a: Dingart, v: usize) -> Modell {
    if let Some(m) = super::hofdinge::modell(a, v).or_else(|| super::baudinge::modell(a, v)).or_else(|| super::technik::modell(a, v)) {
        return m;
    }
    use Dingart as D;
    let mut w = W::nah();
    if let Some(m) = super::technik::maschinen::modell(a, v) {
        return m;
    }
    let mut fern = Vec::new();
    let (mut weg, mut wechsel) = (0.007f32, 0.0f32);
    let holz = farben::HOLZ;
    let stahl = farben::STAHL_DUNKEL;
    match a {
        D::Auto => return Modell { nah: auto(v, false), fern: auto(v, true), weg: 0.0036, wechsel: 0.045 },
        D::Lieferwagen => return Modell { nah: lieferwagen(v, false), fern: lieferwagen(v, true), weg: 0.0036, wechsel: 0.05 },
        D::Laterne => {
            if v == 0 {
                // (an arm over the street)
                w.b.rohr(GLATT, farben::STAHL, [0.0, -0.3, 0.0], [0.0, 7.2, 0.0], [0.09, 0.055], 8);
                w.b.rohr(GLATT, farben::STAHL, [0.0, 7.2, 0.0], [0.0, 7.6, 1.5], [0.05, 0.04], 6);
                w.kiste(farben::STAHL_HELL, [0.0, 1.75], [0.24, 0.66], [7.52, 7.66]);
                w.flaeche(GLATT, farben::LICHT, &[[-0.1, 7.515, 1.48], [0.1, 7.515, 1.48], [0.1, 7.515, 2.02], [-0.1, 7.515, 2.02]], [0.0, -1.0, 0.0]);
            } else {
                // (an old one with a lantern)
                w.dreh(farben::STAHL_DUNKEL, [0.0, 0.0, 0.0], &[[0.17, -0.2], [0.17, 0.5], [0.07, 0.75], [0.05, 3.3], [0.11, 3.4], [0.05, 3.5]], 8);
                for (r, y) in [(0.13f32, 3.52f32), (0.24, 4.05)] {
                    w.dreh(farben::STAHL_DUNKEL, [0.0, y, 0.0], &[[r, 0.0], [r + 0.02, 0.03], [r, 0.06]], 4);
                }
                w.dreh(farben::LICHT, [0.0, 3.55, 0.0], &[[0.12, 0.0], [0.22, 0.5]], 4);
                w.dreh(farben::STAHL_DUNKEL, [0.0, 4.08, 0.0], &[[0.28, 0.0], [0.05, 0.26], [0.0, 0.4]], 4);
            }
            weg = 0.011;
        }
        D::Bank => {
            for i in 0..4 {
                w.kiste(holz, [0.0, -0.20 + 0.13 * i as f32], [1.8, 0.10], [0.42, 0.46]);
            }
            for i in 0..3 {
                w.flaeche(GLATT, holz, &[[-0.9, 0.56 + 0.13 * i as f32, -0.27 - 0.03 * i as f32], [0.9, 0.56 + 0.13 * i as f32, -0.27 - 0.03 * i as f32], [0.9, 0.66 + 0.13 * i as f32, -0.29 - 0.03 * i as f32], [-0.9, 0.66 + 0.13 * i as f32, -0.29 - 0.03 * i as f32]], [0.0, 0.2, 1.0]);
                w.flaeche(GLATT, holz, &[[-0.9, 0.56 + 0.13 * i as f32, -0.30 - 0.03 * i as f32], [0.9, 0.56 + 0.13 * i as f32, -0.30 - 0.03 * i as f32], [0.9, 0.66 + 0.13 * i as f32, -0.32 - 0.03 * i as f32], [-0.9, 0.66 + 0.13 * i as f32, -0.32 - 0.03 * i as f32]], [0.0, -0.2, -1.0]);
            }
            for x in [-0.7f32, 0.7] {
                let f = if v == 0 { stahl } else { farben::BETON };
                w.kiste(f, [x, 0.0], [if v == 0 { 0.06 } else { 0.18 }, 0.5], [-0.1, 0.42]);
                w.stab(f, [x, 0.4, -0.24], [x, 0.96, -0.36], 0.06);
            }
        }
        D::Brunnen => {
            if v == 1 {
                // (a jet in a basin)
                w.dreh(farben::STEIN_HELL, [0.0; 3], &[[0.5, -0.4], [0.5, 0.5], [0.3, 0.6], [0.0, 0.6]], 10);
                w.dreh(farben::WEISS, [0.0, 0.6, 0.0], &[[0.05, 0.0], [0.12, 2.6], [0.45, 3.4], [0.6, 2.6], [0.5, 0.0]], 8);
            } else {
                let p = [[2.3f32, -0.3], [2.3, 0.62], [2.05, 0.62], [2.05, 0.34], [0.0, 0.34]];
                w.dreh(farben::STEIN, [0.0; 3], &p[..4], 8);
                w.dreh(farben::WASSER, [0.0; 3], &p[3..], 8);
                w.dreh(farben::STEIN_HELL, [0.0; 3], &[[0.42, 0.3], [0.34, 1.3], [0.5, 1.45], [0.95, 1.55], [0.95, 1.68], [0.25, 1.68], [0.20, 2.3], [0.32, 2.5], [0.18, 2.7], [0.24, 3.0], [0.0, 3.3]], 10);
            }
            weg = 0.004;
        }
        D::Denkmal => {
            for (b, y) in [(3.4f32, [-0.3f32, 0.2f32]), (2.6, [0.2, 0.45]), (1.7, [0.45, 0.8]), (1.3, [0.8, 2.7]), (1.6, [2.7, 2.95])] {
                w.kiste(if b == 1.3 { farben::STEIN_HELL } else { farben::STEIN }, [0.0, 0.0], [b, b], y);
            }
            if v == 0 {
                // (a figure in a long coat)
                w.dreh(farben::BRONZE, [0.0, 2.95, 0.0], &[[0.42, 0.0], [0.34, 0.8], [0.26, 1.15], [0.34, 1.55], [0.12, 1.75], [0.16, 1.92], [0.12, 2.12], [0.0, 2.16]], 8);
                w.stab(farben::BRONZE, [0.3, 4.4, 0.0], [0.62, 3.75, 0.35], 0.15);
                w.stab(farben::BRONZE, [-0.3, 4.4, 0.0], [-0.42, 3.6, 0.1], 0.15);
            } else {
                w.dreh(farben::STEIN_HELL, [0.0, 2.95, 0.0], &[[0.55, 0.0], [0.42, 4.6], [0.0, 5.2]], 4);
            }
            weg = 0.004;
        }
        D::Schild => {
            w.rohr(farben::STAHL, [0.0, -0.2, 0.0], [0.0, 2.5, 0.0], 0.035, 6);
            let p: Vec<V> = (0..8).map(|i| { let q = i as f32 * core::f32::consts::FRAC_PI_4 + 0.3927; [0.33 * cos(q), 2.2 + 0.33 * sin(q), 0.045] }).collect();
            let q: Vec<V> = p.iter().map(|q| [q[0] * 0.72, 2.2 + (q[1] - 2.2) * 0.72, 0.05]).collect();
            w.flaeche(GLATT, if v == 0 { farben::ROT } else { farben::BLAU }, &p, [0.0, 0.0, 1.0]);
            w.flaeche(GLATT, farben::WEISS, &q, [0.0, 0.0, 1.0]);
            w.flaeche(GLATT, farben::STAHL_HELL, &p.iter().map(|q| [q[0], q[1], 0.04]).collect::<Vec<_>>(), [0.0, 0.0, -1.0]);
        }
        D::Ortsschild => {
            for x in [-0.75f32, 0.75] {
                w.rohr(farben::STAHL_HELL, [x, -0.2, 0.0], [x, 2.35, 0.0], 0.04, 6);
            }
            w.kiste(farben::GELB, [0.0, 0.0], [1.7, 0.04], [1.55, 2.30]);
            for (x, y, b) in [(0.0f32, 2.02f32, 1.1f32), (-0.1, 1.76, 0.8)] {
                w.kiste(farben::SCHWARZ, [x, 0.022], [b, 0.012], [y - 0.06, y + 0.06]);
            }
        }
        D::Haltestelle => {
            // (a shelter of glass, its sign)
            for x in [-1.9f32, 1.9] {
                for z in [-0.7f32, 0.6] {
                    w.kiste(stahl, [x, z], [0.08, 0.08], [-0.2, 2.4]);
                }
            }
            w.kiste(farben::STAHL, [0.0, 0.0], [4.2, 1.7], [2.4, 2.52]);
            w.blatt(farben::GLAS_HELL, &[[-1.86, 0.25, -0.7], [1.86, 0.25, -0.7], [1.86, 2.2, -0.7], [-1.86, 2.2, -0.7]], [0.0, 0.0, 1.0]);
            w.bild(fenster::T_PLAKAT, [[1.86, 0.4, -0.6], [1.86, 0.4, 0.5], [1.86, 2.1, 0.5], [1.86, 2.1, -0.6]], [-1.0, 0.0, 0.0]);
            w.bild(fenster::T_PLAKAT, [[1.94, 0.4, 0.5], [1.94, 0.4, -0.6], [1.94, 2.1, -0.6], [1.94, 2.1, 0.5]], [1.0, 0.0, 0.0]);
            w.kiste(holz, [-0.3, -0.45], [2.4, 0.36], [0.42, 0.48]);
            w.kiste(stahl, [-0.3, -0.45], [0.1, 0.3], [-0.1, 0.42]);
            w.rohr(farben::STAHL_HELL, [2.7, -0.2, 0.4], [2.7, 2.9, 0.4], 0.04, 6);
            w.kiste(farben::GRUEN, [2.7, 0.4], [0.42, 0.05], [2.45, 2.87]);
            w.kiste(farben::GELB, [2.7, 0.4], [0.30, 0.06], [2.55, 2.77]);
        }
        D::Litfasssaeule => {
            const N: usize = 16;
            for i in 0..N {
                let (a, b) = (i as f32 * core::f32::consts::TAU / N as f32, (i + 1) as f32 * core::f32::consts::TAU / N as f32);
                let t = fenster::T_PLAKAT;
                let (u, v) = ((i % 8) as f32 / 8.0, (i % 8 + 1) as f32 / 8.0);
                w.b.flaeche(TAFEL, &[[0.65 * cos(a), 0.4, 0.65 * sin(a)], [0.65 * cos(b), 0.4, 0.65 * sin(b)], [0.65 * cos(b), 2.75, 0.65 * sin(b)], [0.65 * cos(a), 2.75, 0.65 * sin(a)]], [cos(0.5 * (a + b)), 0.0, sin(0.5 * (a + b))], &[t.an(u, 0.0), t.an(v, 0.0), t.an(v, 1.0), t.an(u, 1.0)]);
            }
            w.dreh(farben::STEIN, [0.0; 3], &[[0.72, -0.2], [0.72, 0.42], [0.64, 0.42]], 16);
            w.dreh(farben::TUER_GRUEN, [0.0, 2.75, 0.0], &[[0.76, 0.0], [0.76, 0.12], [0.42, 0.42], [0.0, 0.62]], 16);
        }
        D::Telefonzelle => {
            w.kiste(farben::GELB, [0.0, 0.0], [0.95, 0.95], [2.05, 2.35]);
            for (x, z) in [(-0.42f32, -0.42f32), (0.42, -0.42), (0.42, 0.42), (-0.42, 0.42)] {
                w.kiste(farben::GELB, [x, z], [0.09, 0.09], [-0.1, 2.05]);
            }
            w.kiste(farben::GLAS, [0.0, 0.0], [0.84, 0.84], [0.1, 2.05]);
        }
        D::Muelleimer => {
            w.dreh(farben::STAHL, [0.0; 3], &[[0.2, 0.15], [0.24, 0.85], [0.19, 0.9], [0.0, 0.9]], 8);
            w.rohr(stahl, [0.0, -0.1, 0.0], [0.0, 0.2, 0.0], 0.04, 5);
        }
        D::Container => {
            let f = [farben::BLAU, farben::ROST, farben::GRUEN, farben::STAHL_HELL, farben::ORANGE, farben::GRAU][v];
            w.kiste(f, [0.0, 0.0], [2.44, 6.06], [0.0, 2.59]);
            // (its ribs, the doors' bars)
            for q in [-1.0f32, 1.0] {
                for i in 0..14 {
                    w.kiste(f, [q * 1.225, -2.75 + 0.42 * i as f32], [0.05, 0.16], [0.15, 2.45]);
                }
                w.stab(farben::STAHL_HELL, [q * 0.4, 0.2, 3.06], [q * 0.4, 2.4, 3.06], 0.05);
            }
            w.kiste(farben::STAHL_DUNKEL, [0.0, 3.03], [0.03, 0.02], [0.1, 2.5]);
            let mut q = W::neu();
            q.kiste(f, [0.0, 0.0], [2.44, 6.06], [0.0, 2.59]);
            fern = q.fertig();
            (weg, wechsel) = (0.0036, 0.05);
        }
        D::Fahnenmast => {
            w.b.rohr(GLATT, farben::WEISS, [0.0, -0.3, 0.0], [0.0, 11.0, 0.0], [0.09, 0.045], 8);
            w.dreh(farben::GOLD, [0.0, 11.0, 0.0], &[[0.0, 0.0], [0.09, 0.09], [0.0, 0.18]], 6);
            w.dreh(farben::BETON, [0.0; 3], &[[0.45, -0.2], [0.45, 0.12], [0.0, 0.12]], 8);
            weg = 0.012;
        }
        D::Boot => {
            let (l, b, h) = [(7.0f32, 2.2f32, 0.9f32), (5.0, 1.6, 0.6), (11.0, 3.0, 1.2)][v];
            let f = [farben::WEISS, farben::HOLZ, farben::TUER_BLAU][v];
            // (its sides in stations from the stern to the bow, open above or decked)
            let st = [(-0.5f32, 0.75f32), (-0.2, 1.0), (0.15, 0.95), (0.38, 0.55), (0.5, 0.02)];
            for k in st.windows(2) {
                let ((za, ba), (zb, bb)) = (k[0], k[1]);
                for q in [-1.0f32, 1.0] {
                    w.blatt(f, &[[q * 0.5 * b * ba * 0.6, -0.25, za * l], [q * 0.5 * b * bb * 0.6, -0.25, zb * l], [q * 0.5 * b * bb, h, zb * l], [q * 0.5 * b * ba, h, za * l]], [q, -0.3, 0.0]);
                }
                w.flaeche(GLATT, farben::HOLZ_GRAU, &[[-0.5 * b * ba, 0.62 * h, za * l], [0.5 * b * ba, 0.62 * h, za * l], [0.5 * b * bb, 0.62 * h, zb * l], [-0.5 * b * bb, 0.62 * h, zb * l]], [0.0, 1.0, 0.0]);
            }
            w.blatt(f, &[[-0.375 * b * 0.6, -0.25, -0.5 * l], [0.375 * b * 0.6, -0.25, -0.5 * l], [0.375 * b, h, -0.5 * l], [-0.375 * b, h, -0.5 * l]], [0.0, 0.0, -1.0]);
            if v != 1 {
                w.kiste(farben::WEISS, [0.0, -0.08 * l], [0.56 * b, 0.28 * l], [0.6 * h, h + 0.95]);
                w.kiste(farben::GLAS, [0.0, -0.08 * l], [0.58 * b, 0.24 * l], [h + 0.35, h + 0.75]);
                w.kiste(farben::STAHL_HELL, [0.0, -0.08 * l], [0.62 * b, 0.32 * l], [h + 0.95, h + 1.02]);
            }
            weg = 0.0036;
        }
        D::Strohballen => {
            if v == 0 {
                // (round ones, three)
                for (x, z, y) in [(-0.7f32, 0.0f32, 0.0f32), (0.75, 0.1, 0.0), (0.0, 0.05, 1.16)] {
                    let t = fenster::T_STROH;
                    const N: usize = 14;
                    for i in 0..N {
                        let (a, b) = (i as f32 * core::f32::consts::TAU / N as f32, (i + 1) as f32 * core::f32::consts::TAU / N as f32);
                        let p = |w: f32, z2: f32| [x + 0.7 * cos(w), y + 0.7 + 0.7 * sin(w), z + z2];
                        w.b.flaeche(TAFEL, &[p(a, -0.6), p(b, -0.6), p(b, 0.6), p(a, 0.6)], [cos(0.5 * (a + b)), sin(0.5 * (a + b)), 0.0], &[t.an(0.0, 0.0), t.an(0.3, 0.0), t.an(0.3, 1.0), t.an(0.0, 1.0)]);
                        for s in [-1.0f32, 1.0] {
                            w.b.flaeche(TAFEL, &[[x, y + 0.7, z + 0.6 * s], p(a, 0.6 * s), p(b, 0.6 * s)], [0.0, 0.0, s], &[t.an(0.5, 0.5), t.an(0.5 + 0.5 * cos(a), 0.5 + 0.5 * sin(a)), t.an(0.5 + 0.5 * cos(b), 0.5 + 0.5 * sin(b))]);
                        }
                    }
                }
            } else {
                for (x, z, y) in [(0.0f32, -0.55f32, 0.0f32), (0.0, 0.55, 0.0), (0.1, 0.0, 0.9)] {
                    let t = fenster::T_STROH;
                    for (n, a, b) in [([1.0, 0.0, 0.0], [0.0, 0.0, 0.5], [0.0, 0.45, 0.0]), ([-1.0, 0.0, 0.0], [0.0, 0.0, 0.5], [0.0, 0.45, 0.0]), ([0.0, 0.0, 1.0], [1.2, 0.0, 0.0], [0.0, 0.45, 0.0]), ([0.0, 0.0, -1.0], [1.2, 0.0, 0.0], [0.0, 0.45, 0.0]), ([0.0, 1.0, 0.0], [1.2, 0.0, 0.0], [0.0, 0.0, 0.5])] {
                        let m = plus([x, y + 0.45, z], [n[0] * 1.2, n[1] * 0.45, n[2] * 0.5]);
                        let p = |s: f32, r: f32| [m[0] + a[0] * s + b[0] * r, m[1] + a[1] * s + b[1] * r, m[2] + a[2] * s + b[2] * r];
                        w.bild(t, [p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], n);
                    }
                }
            }
            weg = 0.004;
        }
        D::Holzstapel => {
            let (l, h) = [(4.0f32, 1.5f32), (2.6, 1.1)][v];
            let t = fenster::T_HOLZSTOSS;
            for s in [-1.0f32, 1.0] {
                w.bild(t, [[-0.5 * l, 0.05, 0.5 * s], [0.0, 0.05, 0.5 * s], [0.0, h, 0.5 * s], [-0.5 * l, h * 0.92, 0.5 * s]], [0.0, 0.0, s]);
                w.bild(t, [[0.0, 0.05, 0.5 * s], [0.5 * l, 0.05, 0.5 * s], [0.5 * l, h * 0.92, 0.5 * s], [0.0, h, 0.5 * s]], [0.0, 0.0, s]);
                w.flaeche(GLATT, farben::HOLZ_DUNKEL, &[[s * 0.5 * l, 0.05, -0.5], [s * 0.5 * l, 0.05, 0.5], [s * 0.5 * l, 0.92 * h, 0.5], [s * 0.5 * l, 0.92 * h, -0.5]], [s, 0.0, 0.0]);
                w.flaeche(GLATT, farben::HOLZ_GRAU, &[[0.0, h + 0.03, -0.58], [0.0, h + 0.03, 0.58], [s * 0.53 * l, 0.92 * h + 0.03, 0.58], [s * 0.53 * l, 0.92 * h + 0.03, -0.58]], [0.1 * s, 1.0, 0.0]);
                w.stab(farben::HOLZ_DUNKEL, [s * 0.52 * l, -0.2, 0.0], [s * 0.52 * l, h + 0.15, 0.0], 0.1);
            }
            weg = 0.005;
        }
        D::Palettenstapel => {
            for i in 0..5 {
                w.kiste(farben::HOLZ_HELL, [0.0, 0.0], [1.2, 0.8], [0.02 + 0.15 * i as f32, 0.05 + 0.15 * i as f32]);
                w.kiste(farben::HOLZ, [0.0, 0.0], [1.15, 0.12], [0.05 + 0.15 * i as f32, 0.14 + 0.15 * i as f32]);
            }
            w.bild(fenster::T_KISTE, [[0.8, 0.05, 0.45], [1.9, 0.05, 0.45], [1.9, 1.0, 0.45], [0.8, 1.0, 0.45]], [0.0, 0.0, 1.0]);
            w.kiste(farben::HOLZ, [1.35, 0.0], [1.1, 0.88], [0.05, 1.0]);
            weg = 0.005;
        }
        D::Fass => {
            let f = [farben::BLAU, farben::ROST, holz][v];
            for (x, z) in [(0.0f32, 0.0f32), (0.62, 0.1), (0.28, 0.55)] {
                w.dreh(f, [x, 0.0, z], &[[0.28, 0.0], [0.29, 0.28], [0.30, 0.30], [0.29, 0.32], [0.29, 0.58], [0.30, 0.60], [0.29, 0.62], [0.28, 0.88], [0.0, 0.86]], 10);
            }
        }
        D::Rohre => {
            for (x, y) in [(-0.9f32, 0.3f32), (-0.3, 0.3), (0.3, 0.3), (0.9, 0.3), (-0.6, 0.82), (0.0, 0.82), (0.6, 0.82), (-0.3, 1.34), (0.3, 1.34)] {
                w.rohr(farben::STAHL, [x, y, -3.0], [x, y, 3.0], 0.29, 10);
                w.rohr(farben::STAHL_DUNKEL, [x, y, -2.98], [x, y, -2.99], 0.24, 10);
            }
            weg = 0.004;
        }
        D::Kabeltrommel => {
            for x in [-0.45f32, 0.45] {
                w.rohr(holz, [x - 0.05, 0.85, 0.0], [x + 0.05, 0.85, 0.0], 0.85, 16);
                for s in [-1.0f32, 1.0] {
                    let p: Vec<V> = (0..8).map(|i| { let q = i as f32 * core::f32::consts::FRAC_PI_4; [x + 0.05 * s, 0.85 + 0.85 * sin(q), 0.85 * cos(q)] }).collect();
                    w.flaeche(GLATT, holz, &p, [s, 0.0, 0.0]);
                }
            }
            w.rohr(farben::SCHWARZ, [-0.4, 0.85, 0.0], [0.4, 0.85, 0.0], 0.5, 12);
        }
        D::Muellcontainer => {
            let f = [farben::GRAU, farben::GRUEN, farben::BLAU][v];
            // ---- a tub that widens upwards, with ribs and a rim; a round lid of two halves, a bar to lift it by; pins for the lorry's arms; castors
            let ecke = |s: [f32; 2], y: f32| { let q = 0.86 + 0.14 * (y - 0.22) / 0.90; [s[0] * 0.67 * q, y, s[1] * 0.50 * q] };
            for (n, s0, s1) in [([0.0f32, -0.1, 1.0], [-1.0f32, 1.0], [1.0f32, 1.0]), ([0.0, -0.1, -1.0], [1.0, -1.0], [-1.0, -1.0]), ([1.0, -0.1, 0.0], [1.0, 1.0], [1.0, -1.0]), ([-1.0, -0.1, 0.0], [-1.0, -1.0], [-1.0, 1.0])] {
                w.flaeche(GLATT, f, &[ecke(s0, 0.22), ecke(s1, 0.22), ecke(s1, 1.12), ecke(s0, 1.12)], n);
                for t in [0.2f32, 0.4, 0.6, 0.8] {
                    let m = |y: f32| { let (a, b) = (ecke(s0, y), ecke(s1, y)); [a[0] + (b[0] - a[0]) * t, y, a[2] + (b[2] - a[2]) * t] };
                    w.stab(f, m(0.26), m(1.04), 0.05);
                }
            }
            w.kiste(f, [0.0, 0.0], [1.42, 1.08], [1.08, 1.15]);
            w.flaeche(GLATT, stahl, &[ecke([-1.0, -1.0], 0.22), ecke([1.0, -1.0], 0.22), ecke([1.0, 1.0], 0.22), ecke([-1.0, 1.0], 0.22)], [0.0, -1.0, 0.0]);
            let deckel = |i: usize| { let t = i as f32 / 6.0; [1.15 + 0.24 * sin(core::f32::consts::PI * (0.12 + 0.80 * t)), 0.54 - 1.08 * t] };
            for i in 0..6 {
                let ([y0, z0], [y1, z1]) = (deckel(i), deckel(i + 1));
                for (x0, x1) in [(-0.71f32, -0.01f32), (0.01, 0.71)] {
                    w.flaeche(GLATT, farben::STAHL_DUNKEL, &[[x0, y0, z0], [x1, y0, z0], [x1, y1, z1], [x0, y1, z1]], [0.0, 0.54, y1 - y0]);
                }
                for (x, n) in [(-0.71f32, -1.0f32), (0.71, 1.0)] {
                    w.flaeche(GLATT, farben::STAHL_DUNKEL, &[[x, 1.14, z0], [x, 1.14, z1], [x, y1, z1], [x, y0, z0]], [n, 0.0, 0.0]);
                }
            }
            w.rohr(stahl, [-0.5, 1.20, 0.60], [0.5, 1.20, 0.60], 0.018, 6);
            for x in [-0.5f32, 0.5] {
                w.stab(stahl, [x, 1.20, 0.60], [x, 1.22, 0.50], 0.03);
            }
            for q in [-1.0f32, 1.0] {
                w.rohr(farben::STAHL_HELL, [q * 0.64, 0.98, 0.0], [q * 0.80, 0.98, 0.0], 0.028, 8);
            }
            for (x, z) in [(-0.50f32, -0.36f32), (0.50, -0.36), (0.50, 0.36), (-0.50, 0.36)] {
                w.rad(x, 0.09, z, 0.09, 0.045, 10);
                w.kiste(farben::STAHL_HELL, [x, z], [0.09, 0.05], [0.09, 0.23]);
            }
            // (from afar: tub and lid)
            let mut q = W::neu();
            q.kiste(f, [0.0, 0.0], [1.32, 0.98], [0.10, 1.14]);
            q.flaeche(GLATT, stahl, &[[-0.7, 1.15, 0.54], [0.7, 1.15, 0.54], [0.7, 1.38, 0.0], [-0.7, 1.38, 0.0]], [0.0, 1.0, 0.4]);
            q.flaeche(GLATT, stahl, &[[-0.7, 1.38, 0.0], [0.7, 1.38, 0.0], [0.7, 1.20, -0.54], [-0.7, 1.20, -0.54]], [0.0, 1.0, -0.3]);
            fern = q.fertig();
            wechsel = 0.030;
            weg = 0.005;
        }
        D::Strommast => {
            // (in a switchyard: a gantry of lattice)
            for x in [-2.2f32, 2.2] {
                for (a, b) in [(-0.35f32, -0.35f32), (0.35, -0.35), (0.35, 0.35), (-0.35, 0.35)] {
                    w.stab(farben::STAHL_HELL, [x + a, -0.2, b], [x + 0.4 * a, 9.0, 0.4 * b], 0.09);
                }
                for i in 0..6 {
                    let (y, z) = (1.4 * i as f32, 1.4 * (i + 1) as f32);
                    w.stab(farben::STAHL_HELL, [x - 0.3, y, 0.3], [x + 0.3, z, 0.3], 0.05);
                    w.stab(farben::STAHL_HELL, [x + 0.3, y, -0.3], [x - 0.3, z, -0.3], 0.05);
                }
            }
            w.kiste(farben::STAHL_HELL, [0.0, 0.0], [5.2, 0.35], [8.7, 9.0]);
            for x in [-1.4f32, 0.0, 1.4] {
                w.dreh(farben::WEINROT, [x, 7.5, 0.0], &[[0.05, 0.0], [0.12, 0.1], [0.06, 0.3], [0.12, 0.5], [0.06, 0.7], [0.12, 0.9], [0.05, 1.2]], 6);
            }
            weg = 0.008;
        }
        D::Leitungsmast => {
            if v == 3 {
                // (a goal: two posts and a bar, its front is the pitch's side)
                for z in [-3.66f32, 3.66] {
                    w.rohr(farben::WEISS, [0.0, -0.1, z], [0.0, 2.44, z], 0.06, 8);
                    w.rohr(farben::WEISS, [0.0, 2.4, z], [-1.6, 0.0, z], 0.03, 5);
                }
                w.rohr(farben::WEISS, [0.0, 2.44, -3.7], [0.0, 2.44, 3.7], 0.06, 8);
                w.rohr(farben::WEISS, [-1.6, 0.03, -3.66], [-1.6, 0.03, 3.66], 0.03, 5);
                // (the front lies along x in the crate: a quarter turn)
                for t in &mut w.b.teile {
                    for p in t.1.0.iter_mut().chain(t.1.1.iter_mut()) {
                        *p = [p[2], p[1], -p[0]];
                    }
                }
                weg = 0.005;
            } else {
                w.b.rohr(GLATT, farben::HOLZ_DUNKEL, [0.0, -0.5, 0.0], [0.0, 9.0, 0.0], [0.15, 0.10], 8);
                w.kiste(farben::HOLZ_DUNKEL, [0.0, 0.12], [2.0, 0.1], [8.2, 8.34]);
                for x in [-0.85f32, 0.0, 0.85] {
                    w.dreh(farben::WEISS, [x, 8.34, 0.12], &[[0.03, 0.0], [0.06, 0.06], [0.03, 0.18], [0.0, 0.2]], 6);
                }
                weg = 0.010;
            }
        }
        D::Oberleitungsmast => {
            w.kiste(farben::STAHL, [0.0, 0.0], [0.24, 0.24], [-0.4, 7.6]);
            w.stab(farben::STAHL, [0.0, 6.9, 0.0], [0.0, 7.2, 3.2], 0.08);
            w.stab(farben::STAHL, [0.0, 5.6, 0.0], [0.0, 7.1, 2.6], 0.06);
            weg = 0.010;
        }
        D::Signal => {
            w.rohr(farben::STAHL, [0.0, -0.3, 0.0], [0.0, 5.4, 0.0], 0.09, 8);
            w.kiste(farben::SCHWARZ, [0.0, 0.12], [0.6, 0.2], [4.2, 5.5]);
            for (y, f) in [(5.2f32, farben::ROT), (4.85, farben::GELB), (4.5, farben::GRUEN)] {
                w.kiste(f, [0.0, 0.23], [0.16, 0.02], [y - 0.08, y + 0.08]);
            }
            w.kiste(farben::WEISS, [0.0, 0.05], [0.24, 0.04], [2.0, 3.6]);
            w.kiste(farben::ROT, [0.0, 0.055], [0.25, 0.04], [2.5, 3.0]);
            weg = 0.008;
        }
        D::Prellbock => {
            for x in [-0.75f32, 0.75] {
                w.stab(stahl, [x, 0.1, -1.6], [x, 1.15, 0.0], 0.16);
                w.stab(stahl, [x, 0.1, 0.0], [x, 1.2, 0.0], 0.16);
            }
            w.kiste(farben::ROT, [0.0, 0.08], [2.4, 0.18], [0.85, 1.25]);
            w.kiste(farben::WEISS, [0.0, 0.09], [0.7, 0.19], [0.86, 1.24]);
        }
        D::Schranke => {
            w.kiste(farben::STAHL_HELL, [0.0, 0.0], [0.4, 0.5], [-0.1, 1.1]);
            for i in 0..8 {
                w.kiste(if i & 1 == 0 { farben::ROT } else { farben::WEISS }, [0.0, 0.3 + 0.75 * (i as f32 + 0.5)], [0.07, 0.75], [0.96, 1.08]);
            }
            weg = 0.006;
        }
        D::Gueterwagen | D::Kesselwagen | D::Flachwagen => {
            let l = 11.4;
            let mut q = W::neu();
            for (w, f) in [(&mut w, false), (&mut q, true)] {
                untergestell(w, l, if a == D::Gueterwagen { farben::STAHL_DUNKEL } else { stahl }, f);
                match a {
                    D::Gueterwagen if v < 2 => {
                        // (boards or steel, an arched roof)
                        let t = fenster::T_WAGGON;
                        let (b, y0, y1) = (1.32f32, 1.2f32, 3.25f32);
                        for s in [-1.0f32, 1.0] {
                            w.bild(t, [[s * b, y0, -0.5 * l + 0.2], [s * b, y0, 0.5 * l - 0.2], [s * b, y1, 0.5 * l - 0.2], [s * b, y1, -0.5 * l + 0.2]], [s, 0.0, 0.0]);
                            w.flaeche(GLATT, farben::ROST, &[[-b, y0, s * (0.5 * l - 0.2)], [b, y0, s * (0.5 * l - 0.2)], [b, y1, s * (0.5 * l - 0.2)], [0.0, y1 + 0.5, s * (0.5 * l - 0.2)], [-b, y1, s * (0.5 * l - 0.2)]], [0.0, 0.0, s]);
                            let z = 0.5 * l - 0.1;
                            for (x0, h0, x1, h1) in [(1.40f32, 0.0f32, 0.95f32, 0.33f32), (0.95, 0.33, 0.0, 0.52)] {
                                w.flaeche(GLATT, farben::GRAU, &[[s * x0, y1 + h0, -z], [s * x1, y1 + h1, -z], [s * x1, y1 + h1, z], [s * x0, y1 + h0, z]], [s * (h1 - h0), x0 - x1, 0.0]);
                            }
                        }
                    }
                    D::Gueterwagen => {
                        // (open, with coal)
                        for (x, z, b, t) in [(-1.35f32, 0.0f32, 0.08f32, l - 0.4), (1.35, 0.0, 0.08, l - 0.4), (0.0, 0.5 * l - 0.24, 2.7, 0.08), (0.0, -0.5 * l + 0.24, 2.7, 0.08)] {
                            w.kiste(farben::ROST, [x, z], [b, t], [1.2, 2.75]);
                        }
                        for s in [-1.0f32, 1.0] {
                            w.flaeche(GLATT, farben::SCHWARZ, &[[s * 1.3, 2.45, -0.5 * l + 0.3], [0.0, 2.95, -0.5 * l + 1.2], [0.0, 2.95, 0.5 * l - 1.2], [s * 1.3, 2.45, 0.5 * l - 0.3]], [s * 0.4, 1.0, 0.0]);
                        }
                    }
                    D::Kesselwagen => {
                        let f2 = [farben::STAHL_HELL, farben::SCHWARZ][v];
                        w.rohr(f2, [0.0, 2.45, -0.5 * l + 0.6], [0.0, 2.45, 0.5 * l - 0.6], 1.2, if f { 10 } else { 18 });
                        for s in [-1.0f32, 1.0] {
                            let e = 0.5 * l - 0.6;
                            w.b.rohr(GLATT, f2, [0.0, 2.45, s * e], [0.0, 2.45, s * (e + 0.25)], [1.2, 0.8], if f { 10 } else { 18 });
                            let p: Vec<V> = (0..8).map(|i| { let q = i as f32 * core::f32::consts::FRAC_PI_4; [0.82 * cos(q), 2.45 + 0.82 * sin(q), s * (e + 0.24)] }).collect();
                            w.flaeche(GLATT, f2, &p, [0.0, 0.0, s]);
                        }
                        if !f {
                            w.dreh(f2, [0.0, 3.6, 0.0], &[[0.4, 0.0], [0.4, 0.35], [0.0, 0.42]], 10);
                            w.kiste(farben::STAHL, [0.0, 0.0], [0.7, 4.0], [3.66, 3.72]);
                        }
                    }
                    _ => {
                        for i in 0..5 {
                            for s in [-1.0f32, 1.0] {
                                w.kiste(stahl, [s * 1.28, -4.4 + 2.2 * i as f32], [0.08, 0.1], [1.2, 2.1]);
                            }
                        }
                        w.kiste(farben::HOLZ_HELL, [0.0, 0.0], [2.2, 9.0], [1.25, 1.95]);
                    }
                }
            }
            fern = q.fertig();
            (weg, wechsel) = (0.0030, 0.08);
        }
        D::Lokomotive => {
            untergestell(&mut w, 13.0, stahl, false);
            w.kiste(farben::WEINROT, [0.0, -1.0], [2.7, 10.6], [1.2, 3.1]);
            w.kiste(farben::WEINROT, [0.0, 4.9], [3.0, 2.6], [1.2, 3.9]);
            w.kiste(farben::GLAS, [0.0, 4.9], [3.04, 2.64], [2.7, 3.45]);
            w.kiste(farben::STAHL, [0.0, -1.0], [1.4, 8.0], [3.1, 3.35]);
            weg = 0.003;
        }
        D::Marktstand => {
            let m = fenster::T_MARKISE[v % 3];
            for (x, z) in [(-1.4f32, -0.9f32), (1.4, -0.9), (1.4, 0.9), (-1.4, 0.9)] {
                w.kiste(holz, [x, z], [0.07, 0.07], [-0.1, if z > 0.0 { 2.1 } else { 2.4 }]);
            }
            for s in [1.0f32, -1.0] {
                w.bild(m, [[-1.65, 2.05, 1.35], [1.65, 2.05, 1.35], [1.65, 2.5, -1.05], [-1.65, 2.5, -1.05]], [0.0, s, 0.2 * s]);
                w.b.flaeche(TAFEL, &[[-1.65, 1.82, 1.35], [1.65, 1.82, 1.35], [1.65, 2.05, 1.35], [-1.65, 2.05, 1.35]], [0.0, 0.0, s], &[m.an(0.0, 0.0), m.an(1.0, 0.0), m.an(1.0, 0.15), m.an(0.0, 0.15)]);
            }
            w.kiste(holz, [0.0, 0.7], [2.7, 0.75], [0.78, 0.85]);
            w.kiste(farben::STOFF_HELL, [0.0, 1.05], [2.7, 0.03], [0.1, 0.8]);
            for i in 0..8 {
                let f = [farben::ROT, farben::GRUEN, farben::ORANGE, farben::GELB, farben::TUER_ROT, farben::HECKE, farben::STROH, farben::WEISS][(i + v * 3) % 8];
                w.kiste(f, [-1.15 + 0.33 * i as f32, 0.7], [0.27, 0.5], [0.85, 0.97 + 0.05 * (i % 3) as f32]);
            }
            weg = 0.004;
        }
        D::Sonnenschirm => {
            let f = [farben::MARKISE, farben::STOFF_HELL, farben::TUER_GRUEN][v];
            w.rohr(holz, [0.0, -0.05, 0.0], [0.0, 2.55, 0.0], 0.025, 6);
            for i in 0..8 {
                let (a, b) = (i as f32 * core::f32::consts::FRAC_PI_4, (i + 1) as f32 * core::f32::consts::FRAC_PI_4);
                let p = [[0.0, 2.6, 0.0], [1.35 * cos(a), 2.12, 1.35 * sin(a)], [1.35 * cos(b), 2.12, 1.35 * sin(b)]];
                w.blatt(f, &p, [cos(0.5 * (a + b)) * 0.4, 0.9, sin(0.5 * (a + b)) * 0.4]);
            }
            w.dreh(farben::STAHL_HELL, [0.0; 3], &[[0.24, 0.0], [0.24, 0.03], [0.03, 0.06], [0.03, 0.70], [0.42, 0.72], [0.42, 0.75], [0.0, 0.75]], 10);
            for (x, z, d) in [(0.0f32, 0.78f32, 1.0f32), (0.0, -0.78, -1.0), (0.78, 0.0, 0.0)] {
                w.kiste(holz, [x, z], [0.40, 0.40], [0.43, 0.46]);
                for (a, b) in [(-0.17f32, -0.17f32), (0.17, -0.17), (0.17, 0.17), (-0.17, 0.17)] {
                    w.kiste(holz, [x + a, z + b], [0.035, 0.035], [0.0, 0.43]);
                }
                if d != 0.0 {
                    w.kiste(holz, [x, z + 0.19 * d], [0.40, 0.03], [0.46, 0.88]);
                } else {
                    w.kiste(holz, [x + 0.19, z], [0.03, 0.40], [0.46, 0.88]);
                }
            }
            weg = 0.004;
        }
        D::Grabstein => {
            let (b, h) = [(0.62f32, 0.85f32), (0.8, 0.6), (0.4, 1.15)][v];
            let f = [farben::STEIN, farben::STAHL_DUNKEL, farben::STEIN_HELL][v];
            if v == 2 {
                w.kiste(f, [0.0, 0.0], [0.5, 0.3], [-0.1, 0.25]);
                w.kiste(f, [0.0, 0.0], [0.13, 0.12], [0.25, h + 0.1]);
                w.kiste(f, [0.0, 0.0], [0.5, 0.12], [h - 0.3, h - 0.17]);
            } else {
                w.kiste(f, [0.0, -0.02], [b, 0.12], [-0.1, h]);
                w.bild(fenster::T_GRAB, [[-0.45 * b, 0.1, 0.045], [0.45 * b, 0.1, 0.045], [0.45 * b, h - 0.06, 0.045], [-0.45 * b, h - 0.06, 0.045]], [0.0, 0.0, 1.0]);
            }
            // (the bed before it: a border, what is planted)
            w.kiste(farben::STEIN, [0.0, 0.95], [0.86, 1.6], [-0.05, 0.07]);
            w.kiste(farben::HECKE, [0.0, 0.95], [0.72, 1.45], [0.0, 0.14]);
            weg = 0.008;
        }
        D::Wegkreuz => {
            w.kiste(farben::STEIN, [0.0, 0.0], [0.7, 0.6], [-0.1, 0.9]);
            w.kiste(farben::HOLZ_DUNKEL, [0.0, 0.0], [0.16, 0.14], [0.9, 3.3]);
            w.kiste(farben::HOLZ_DUNKEL, [0.0, 0.0], [1.3, 0.14], [2.5, 2.66]);
            w.dreh(farben::BRONZE, [0.0, 1.75, 0.09], &[[0.05, 0.0], [0.09, 0.5], [0.05, 0.75], [0.07, 0.85], [0.0, 0.95]], 6);
        }
        D::Bildstock => {
            w.kiste(farben::STEIN, [0.0, 0.0], [0.7, 0.7], [-0.1, 0.4]);
            w.kiste(farben::STEIN_HELL, [0.0, 0.0], [0.42, 0.42], [0.4, 1.7]);
            w.kiste(farben::STEIN_HELL, [0.0, 0.0], [0.75, 0.62], [1.7, 2.5]);
            w.kiste(farben::BLAU, [0.0, 0.312], [0.46, 0.01], [1.82, 2.38]);
            w.dreh(farben::dach(3, 0), [0.0, 2.5, 0.0], &[[0.6, 0.0], [0.0, 0.5]], 4);
        }
        D::Hochsitz => {
            for (x, z) in [(-0.8f32, -0.7f32), (0.8, -0.7), (0.8, 0.7), (-0.8, 0.7)] {
                w.stab(holz, [x * 1.35, -0.2, z * 1.35], [x, 4.80 + 0.2 * z, z], 0.14);
            }
            w.kiste(holz, [0.0, 0.0], [1.7, 1.5], [3.1, 3.2]);
            w.kiste(farben::HOLZ_GRAU, [0.0, 0.0], [1.7, 1.5], [3.2, 4.1]);
            w.flaeche(GLATT, farben::HOLZ_DUNKEL, &[[-1.05, 5.0, 1.0], [1.05, 5.0, 1.0], [1.05, 4.6, -1.0], [-1.05, 4.6, -1.0]], [0.0, 1.0, -0.2]);
            w.flaeche(GLATT, farben::HOLZ_DUNKEL, &[[-1.05, 4.98, 1.0], [1.05, 4.98, 1.0], [1.05, 4.58, -1.0], [-1.05, 4.58, -1.0]], [0.0, -1.0, 0.2]);
            for x in [-0.25f32, 0.25] {
                w.stab(holz, [x, 0.0, -2.0], [x, 3.3, -0.8], 0.08);
            }
            for i in 0..9 {
                let t = i as f32 / 9.0;
                w.stab(holz, [-0.25, 0.35 + 3.0 * t, -1.88 + 1.08 * t], [0.25, 0.35 + 3.0 * t, -1.88 + 1.08 * t], 0.05);
            }
            weg = 0.005;
        }
        D::Futterkrippe => {
            for x in [-0.9f32, 0.9] {
                w.stab(holz, [x, -0.1, 0.0], [x, 1.9, 0.0], 0.1);
            }
            for s in [-1.0f32, 1.0] {
                w.flaeche(GLATT, farben::HOLZ_GRAU, &[[-1.3, 1.5, s * 0.9], [1.3, 1.5, s * 0.9], [1.3, 2.1, 0.0], [-1.3, 2.1, 0.0]], [0.0, 1.0, s * 0.6]);
                w.blatt(farben::STROH, &[[-0.9, 0.5, 0.0], [0.9, 0.5, 0.0], [0.9, 1.15, s * 0.45], [-0.9, 1.15, s * 0.45]], [0.0, 0.5, s]);
            }
        }
        D::Picknicktisch => {
            w.kiste(holz, [0.0, 0.0], [1.8, 0.75], [0.70, 0.75]);
            for z in [-0.72f32, 0.72] {
                w.kiste(holz, [0.0, z], [1.8, 0.28], [0.42, 0.46]);
            }
            for x in [-0.6f32, 0.6] {
                w.stab(holz, [x, 0.0, -0.75], [x, 0.7, -0.15], 0.08);
                w.stab(holz, [x, 0.0, 0.75], [x, 0.7, 0.15], 0.08);
                w.stab(holz, [x, 0.4, -0.75], [x, 0.4, 0.75], 0.07);
            }
        }
        D::Wegweiser => {
            w.stab(holz, [0.0, -0.2, 0.0], [0.0, 2.5, 0.0], 0.12);
            for (i, d) in [0.4f32, 2.6, 4.4].into_iter().enumerate() {
                let y = 2.32 - 0.26 * i as f32;
                let (c, s) = (cos(d), sin(d));
                w.blatt(farben::GELB, &[[0.06 * c, y - 0.09, 0.06 * s], [0.85 * c, y - 0.09, 0.85 * s], [1.0 * c, y, 1.0 * s], [0.85 * c, y + 0.09, 0.85 * s], [0.06 * c, y + 0.09, 0.06 * s]], [-s, 0.0, c]);
            }
        }
        D::Felsblock => {
            // (a ball of eight sides, dented)
            let n = 8;
            let ringe = 5;
            let e = |i: usize, k: usize| {
                let (a, b) = ((i % n) as f32 * core::f32::consts::TAU / n as f32, (k as f32 / ringe as f32 - 0.35) * core::f32::consts::PI * 0.76);
                let r = (0.75 + 0.5 * wuerfel((i % n) as u32 * 7 + k as u32 * 31 + v as u32 * 101, 9)) * if k == ringe { 0.6 } else { 1.0 };
                [r * cos(b) * cos(a) * 1.25, r * sin(b) * 0.9 + 0.1, r * cos(b) * sin(a)]
            };
            for i in 0..n {
                for k in 0..ringe {
                    for t in [[e(i, k), e(i + 1, k), e(i + 1, k + 1)], [e(i, k), e(i + 1, k + 1), e(i, k + 1)]] {
                        let m = plus(plus(t[0], t[1]), t[2]);
                        let mut nn = einheit(super::form::kreuz(super::form::minus(t[1], t[0]), super::form::minus(t[2], t[0])));
                        if super::form::punkt(nn, m) < 0.0 {
                            nn = [-nn[0], -nn[1], -nn[2]];
                        }
                        w.b.wand(BRUCH, Muster::Farbe(farben::FELS), &t, nn, &[[0.0, 0.0], [0.6, 0.0], [0.6, 0.6]]);
                    }
                }
            }
            weg = 0.005;
        }
        D::Panzersperre => {
            // (a hedgehog: three beams through one another)
            let m = [0.0, 0.62, 0.0];
            for d in [[0.75f32, 0.62f32, 0.3f32], [-0.7, 0.62, 0.42], [0.05, 0.62, -0.85]] {
                w.stab(farben::ROST, [m[0] - d[0], m[1] - d[1], m[2] - d[2]], [m[0] + d[0], m[1] + d[1], m[2] + d[2]], 0.16);
            }
        }
        D::Sandsaecke => {
            for r in 0..4 {
                for i in 0..5 - r % 2 {
                    let x = -0.9 + 0.45 * i as f32 + 0.22 * (r % 2) as f32;
                    w.b.kasten(GLATT, Muster::Farbe(farben::SAND_SACK), [x, 0.0, 0.0], U, Z, [0.215, 0.15 + 0.02 * ((i + r) % 2) as f32], [0.19 * r as f32, 0.19 * r as f32 + 0.175], false);
                }
            }
        }
        D::Wachhaus => {
            // (a sentry box in slanting stripes, or a cabin of glass)
            if v == 0 {
                w.kiste(farben::HOLZ_HELL, [0.0, 0.0], [1.1, 1.1], [0.0, 2.3]);
                w.kiste(farben::SCHWARZ, [0.0, 0.54], [0.8, 0.04], [0.05, 2.1]);
                w.dreh(farben::STAHL, [0.0, 2.3, 0.0], &[[0.95, 0.0], [0.0, 0.5]], 4);
            } else {
                w.kiste(farben::TARN, [0.0, 0.0], [2.2, 1.9], [0.0, 1.05]);
                w.kiste(farben::GLAS, [0.0, 0.0], [2.14, 1.84], [1.05, 2.05]);
                w.kiste(farben::TARN, [0.0, 0.0], [2.5, 2.2], [2.05, 2.25]);
            }
        }
        D::Zielscheibe => {
            w.stab(holz, [-0.4, 0.0, 0.0], [-0.4, 1.7, 0.0], 0.06);
            w.stab(holz, [0.4, 0.0, 0.0], [0.4, 1.7, 0.0], 0.06);
            w.kiste(farben::STOFF_HELL, [0.0, 0.0], [1.0, 0.04], [0.7, 1.7]);
        }
        // (the rest: hofdinge.rs)
        _ => {}
    }

    Modell { nah: w.fertig(), fern, weg, wechsel }
}
