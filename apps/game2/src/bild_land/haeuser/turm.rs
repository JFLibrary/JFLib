// bild_land/haeuser/turm -- towers of stone that are no church's: a castle's, a town wall's, a gate's two with the arch between them; water towers;
// those one climbs for the view.
//
//   trakt         a wing that is such a tower; -> it is drawn
//   wehrturm      battered foot, corner stones, slits, a parapet on brackets or a gallery of timber, its roof
//   zinnen        a parapet with its gaps along a wall
//   torbogen      the passage between a gate's towers (landstrich::vorbau)

use alloc::vec::Vec;

use landstrich::kirchenbau::{Form, Oeffnung};
use landstrich::math::{cos, sin};
use landstrich::typen::{merkmal, Dachform, Fassade, Hausart, Trakt};
use landstrich::vorbau;

use super::bogen::{self, Kleid};
use super::dach::dachstoff;
use super::farben::{self, Fach};
use super::form::{einheit, wuerfel, Bauplatz, Muster, Rahmen, V};
use super::stoffe::{BALKEN, BETON, BIBER, BRETT, DACHZIEGEL, GLATT, PLATTENBLECH, QUADER, SCHINDEL, WERKSTEIN};
use super::wand::Fluegel;
use super::Stufe;

const TAU: f32 = core::f32::consts::TAU;

struct Turm<'a> {
    f: &'a Fluegel<'a>,
    t: &'a Trakt,
    nah: bool,
    fern: bool,
    rund: bool,
    /// half its breadth, its foot under the floor
    a: f32,
    fuss: f32,
    wand: Kleid,
    stein: Kleid,
    dach: Kleid,
    /// how many sides a round one has
    n: usize,
}

pub fn trakt(f: &Fluegel, bp: &mut Bauplatz, teile: &[Trakt], i: usize) -> bool {
    let t = f.t;
    let turm = (t.breit - t.tief).abs() < 0.02 && (t.geschosse >= 2 || t.traufe() > 7.0);
    let was = match f.haus.art {
        Hausart::Burg | Hausart::Mauerturm | Hausart::Stadttor if turm && t.ab < 0.05 => 0,
        Hausart::Wasserturm if t.ab < 0.05 => 1,
        Hausart::Aussichtsturm if turm && i == 0 && !matches!(t.fassade, Fassade::Holz | Fassade::Blech) => 2,
        Hausart::Aussichtsturm if t.ab > 0.05 => 3,
        _ => return false,
    };
    let (nah, fern) = (f.stufe == Stufe::Nah, f.stufe == Stufe::Fern);
    let muster = nah || f.stufe == Stufe::Mittel && !f.knapp;
    let k = |s, c: Fach| -> Kleid { if muster { (s, Muster::Meter(c)) } else { (GLATT, Muster::Farbe(c)) } };
    let stein = { let c = if f.haus.wurf & 0x40 == 0 { farben::STEIN } else { farben::STEIN_HELL }; if nah || !muster { k(WERKSTEIN, c) } else { (WERKSTEIN, Muster::Farbe(c)) } };
    let dach = { let c = farben::dach(t.dachfarbe, f.haus.wurf >> 5); match dachstoff(t) { DACHZIEGEL => k(BIBER, c), s => k(s, c) } };
    let x = Turm { f, t, nah, fern, rund: t.hat(merkmal::RUND) || was == 1, a: f.r.a.min(f.r.b), fuss: f.tief - f.null, wand: f.stoff(), stein, dach, n: if nah { 24 } else if fern { 8 } else { 14 } };
    match was {
        0 => x.wehrturm(bp),
        1 => x.wasserturm(bp),
        2 => x.aussicht(bp),
        _ => x.plattform(bp, teile),
    }
    if i == 0 {
        if let Some(b) = vorbau::torbogen(f.haus.art, teile) {
            torbogen(f, bp, &b, x.wand, x.stein);
        }
    }
    true
}

/// a parapet along a wall's top: solid so high, then teeth with gaps; `s`: its outer face, from x0 to x1, y over the floor; so thick
#[allow(clippy::too_many_arguments)]
pub fn zinnen(bp: &mut Bauplatz, s: &Rahmen, null: f32, [x0, x1]: [f32; 2], y: f32, dick: f32, wand: Kleid, stein: Kleid, nah: bool) {
    let (st, m) = wand;
    let (br, zahn) = (0.95f32, 0.85f32);
    let l = x1 - x0;
    let o = s.p(0.5 * (x0 + x1), null + y, -0.5 * dick);
    bp.kasten(st, m, o, s.u, s.v, [0.5 * l, 0.5 * dick], [0.0, br], true);
    let n = ((l / 2.0) as usize).max(1);
    let je = l / n as f32;
    for i in 0..n {
        // (a tooth at each end: half ones there)
        let (a, e) = (x0 + je * i as f32 + 0.30 * je, x0 + je * (i + 1) as f32 - 0.30 * je);
        for (a, e) in if i == 0 { [(x0, x0 + 0.22 * je), (a, e)] } else { [(a, e), (0.0, 0.0)] } {
            zahn_stein(bp, s, null + y + br, [a, e], zahn, dick, wand, stein, nah);
        }
    }
    zahn_stein(bp, s, null + y + br, [x1 - 0.22 * je, x1], zahn, dick, wand, stein, nah);
}

#[allow(clippy::too_many_arguments)]
fn zahn_stein(bp: &mut Bauplatz, s: &Rahmen, y: f32, [a, e]: [f32; 2], h: f32, dick: f32, (st, m): Kleid, stein: Kleid, nah: bool) {
    if e - a < 0.05 {
        return;
    }
    let o = s.p(0.5 * (a + e), y, -0.5 * dick);
    // (from afar only its colour: its faces share their corners)
    let (st, m) = if nah { (st, m) } else { (GLATT, Muster::Farbe(bogen::farbe((st, m)))) };
    bp.kasten(st, m, o, s.u, s.v, [0.5 * (e - a), 0.5 * dick], [0.0, h], !nah);
    if nah {
        // (its cap: a slab that falls to both sides)
        let (b, c) = (0.5 * (e - a) + 0.05, 0.5 * dick + 0.06);
        let p = |x: f32, h1: f32, z: f32| s.p(0.5 * (a + e) + x, y + h + h1, -0.5 * dick + z);
        for d in [-1.0f32, 1.0] {
            bp.wand(stein.0, stein.1, &[p(-b, 0.02, d * c), p(b, 0.02, d * c), p(b, 0.18, 0.0), p(-b, 0.18, 0.0)], einheit(s.d(0.0, c, 0.16 * d)), &[[0.0, 0.0], [2.0 * b, 0.0], [2.0 * b, c], [0.0, c]]);
            bp.wand(stein.0, stein.1, &[p(-b, -0.06, d * c), p(b, -0.06, d * c), p(b, 0.02, d * c), p(-b, 0.02, d * c)], s.d(0.0, 0.0, d), &[[0.0, 0.0], [2.0 * b, 0.0], [2.0 * b, 0.08], [0.0, 0.08]]);
            bp.wand(stein.0, stein.1, &[p(d * b, -0.06, -c), p(d * b, -0.06, c), p(d * b, 0.02, c), p(d * b, 0.18, 0.0), p(d * b, 0.02, -c)], s.d(d, 0.0, 0.0), &[[0.0; 2], [2.0 * c, 0.0], [2.0 * c, 0.08], [c, 0.24], [0.0, 0.08]]);
        }
        bp.wand(GLATT, Muster::Farbe(bogen::farbe(stein)), &[p(-b, -0.06, -c), p(b, -0.06, -c), p(b, -0.06, c), p(-b, -0.06, c)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
    }
}

impl Turm<'_> {
    fn w(&self, k: u32) -> f32 {
        // (a gate's two towers are alike)
        wuerfel(self.f.haus.wurf ^ 0x7A3, k)
    }

    fn glatt(&self, k: Kleid) -> Kleid {
        (GLATT, Muster::Farbe(bogen::farbe(k)))
    }

    /// a frame before direction i of n on its outside
    fn vor(&self, i: usize, n: usize, a: f32) -> Rahmen {
        let w = i as f32 * TAU / n as f32;
        let r = &self.f.r;
        let aus = r.d(sin(w), 0.0, cos(w));
        let o = r.o;
        let v = (aus[0], aus[2]);
        Rahmen { o: [o[0] + v.0 * a, 0.0, o[2] + v.1 * a], u: (v.1, -v.0), v, a, b: a }
    }

    /// a moulding all round, its profile (out of the wall, up) from below
    fn ring(&self, bp: &mut Bauplatz, y: f32, a: f32, p: &[[f32; 2]], k: Kleid) {
        let r = &self.f.r;
        if self.rund {
            let q: Vec<[f32; 2]> = p.iter().map(|q| [a + q[0], q[1]]).collect();
            bp.drehen(k.0, k.1, r.p(0.0, self.f.null + y, 0.0), &q, self.n);
        } else {
            let b = a - self.a;
            let (x, z) = (r.a + b, r.b + b);
            bogen::umlauf(bp, r, &[[-x, z], [x, z], [x, -z], [-x, -z]], self.f.null + y, p, k, &|_| true);
        }
    }

    /// the shaft from its foot to `hoch`, with a batter at its foot; `loecher`: for a square one the slits of each side
    fn schaft(&self, bp: &mut Bauplatz, hoch: f32, anzug: f32, loecher: &dyn Fn(usize) -> Vec<Oeffnung>) {
        let (y, r) = (self.f.null, &self.f.r);
        let fuss = [[anzug, self.fuss], [anzug, 0.25], [0.0, 1.7]];
        if self.rund {
            let p: Vec<[f32; 2]> = if self.fern { alloc::vec![[self.a, self.fuss], [self.a, hoch]] } else { alloc::vec![[self.a + anzug, self.fuss], [self.a + anzug, 0.25], [self.a, 1.7], [self.a, hoch]] };
            bp.drehen(self.wand.0, self.wand.1, r.p(0.0, y, 0.0), &p, self.n);
            return;
        }
        for n in 0..4 {
            let s = r.seite(n);
            let l: Vec<(Oeffnung, f32)> = if self.nah { loecher(n).into_iter().map(|o| (o, 0.0)).collect() } else { Vec::new() };
            bogen::wand(bp, &s, y, self.wand, if self.fern { self.fuss } else { 0.3 }, &[[-s.a, hoch], [s.a, hoch]], &l, 0.0);
            for (o, _) in &l {
                bogen::gewaende(bp, &s, y, o, &[[0.16, 0.0], [0.16, 0.035], [0.03, 0.035], [0.0, 0.0], [-0.02, -0.34]], self.stein, true);
                bogen::fuellung(bp, &s, y, o, 0.0, -0.34, (GLATT, Muster::Farbe(farben::SCHWARZ)), true);
            }
        }
        if !self.fern {
            self.ring(bp, 0.0, self.a, &fuss, if self.nah { (QUADER, self.stein.1) } else { self.stein });
        }
        if self.nah {
            for n in 0..4 {
                bogen::eckquader(bp, &r.seite(n), y, [1.7, hoch], [0.66, 0.40], 0.36, self.stein, self.f.wurf ^ n as u32);
            }
        }
    }

    /// a slit or a small window before a round wall: a frame of dressed stone, dark in it
    fn scharte(&self, bp: &mut Bauplatz, s: &Rahmen, o: &Oeffnung) {
        bogen::fuellung(bp, s, self.f.null, o, 0.0, 0.03, (GLATT, Muster::Farbe(farben::SCHWARZ)), self.nah);
        if self.nah {
            bogen::gewaende(bp, s, self.f.null, o, &[[0.17, -0.10], [0.17, 0.07], [0.03, 0.07], [0.0, 0.03]], self.stein, true);
            bogen::sohle(bp, s, self.f.null, o, 0.04, 0.0, 0.10, self.glatt(self.stein));
        }
    }

    /// a door with a pointed arch, its planks with bands of iron
    fn pforte(&self, bp: &mut Bauplatz, s: &Rahmen, y: f32) {
        let o = Oeffnung { x: 0.0, halb: 0.58, unten: y, kaempfer: y + 1.55, form: Form::Spitz(0.8) };
        let holz = if self.nah { (BRETT, Muster::Meter(farben::HOLZ_DUNKEL)) } else { (GLATT, Muster::Farbe(farben::HOLZ_DUNKEL)) };
        bogen::fuellung(bp, s, self.f.null, &o, 0.0, 0.02, holz, self.nah);
        if self.nah {
            bogen::gewaende(bp, s, self.f.null, &o, &[[0.30, -0.10], [0.30, 0.14], [0.12, 0.14], [0.0, 0.02]], self.stein, true);
            for h in [0.35f32, 1.25] {
                bp.stab(GLATT, farben::STAHL_DUNKEL, s.p(-0.52, self.f.null + y + h, 0.035), s.p(0.40, self.f.null + y + h, 0.035), 0.07);
            }
            bp.kasten(self.stein.0, self.stein.1, s.p(0.0, self.f.null + y, 0.35), s.u, s.v, [1.0, 0.45], [-0.5, -0.02], false);
        }
    }

    fn wehrturm(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let (y, h) = (self.f.null, t.traufe());
        let a = self.a;
        // 0: a parapet, its roof inside of it; 1: the roof on the wall; 2: a gallery of timber under the roof
        let form = if t.dach == Dachform::Ohne { 0 } else { match self.w(1) { v if v < 0.40 => 0, v if v < 0.72 => 1, _ => 2 } };
        let hk = match form { 0 => h - 0.5, 1 => h, _ => h - 2.3 };
        // ---- slits: one to each storey, each to another side
        let stock = t.hoch.max(2.6);
        let zahl = (((hk - 3.4) / stock) as usize).max(1);
        let schlitz = |g: usize| Oeffnung { x: 0.0, halb: if g + 1 == zahl { 0.22 } else { 0.10 }, unten: 3.0 + g as f32 * stock, kaempfer: 3.0 + g as f32 * stock + if g + 1 == zahl { 0.75 } else { 1.05 }, form: if g + 1 == zahl { Form::Rund } else { Form::Gerade } };
        let an = |g: usize, n: usize| (g * 3 + (self.f.wurf & 3) as usize + n) % 4 < if g + 1 == zahl { 4 } else { 2 };
        self.schaft(bp, hk, 0.24, &|n| (0..zahl).filter(|g| an(*g, n)).map(schlitz).filter(|o| o.scheitel() < hk - 0.5).collect());
        if !self.fern && (self.rund || !self.nah) {
            for g in 0..zahl {
                for n in (0..4).filter(|n| an(g, *n)) {
                    let o = schlitz(g);
                    if o.scheitel() < hk - 0.5 {
                        self.scharte(bp, &self.vor(n, 4, a), &o);
                    }
                }
            }
        }
        if !self.fern && !self.f.knapp {
            for q in [0.36f32, 0.70] {
                if q * hk > 4.0 {
                    self.ring(bp, q * hk, a, &[[0.0, -0.16], [0.10, -0.10], [0.10, 0.02], [0.0, 0.10]], self.glatt(self.stein));
                }
            }
            // (its door looks into the yard)
            let hinten = matches!(self.f.haus.art, Hausart::Mauerturm | Hausart::Stadttor);
            self.pforte(bp, &self.vor(if hinten { 2 } else { 0 }, 4, a + if self.rund { 0.02 } else { 0.0 } + 0.16), 0.0);
        }
        let dach_ab = match form {
            0 => {
                self.kranz(bp, hk, 0.42);
                if t.dach == Dachform::Ohne {
                    // (one stands on it)
                    self.deckel(bp, hk + 0.12, a + 0.05, (BETON, farben::STEIN));
                    return;
                }
                self.deckel(bp, hk + 0.12, a + 0.05, (BETON, farben::STEIN));
                (hk + 0.35, a - 0.30, h + t.dachhoch)
            }
            1 => {
                if !self.fern {
                    self.ring(bp, h, a, &[[0.0, -0.46], [0.10, -0.40], [0.14, -0.26], [0.26, -0.16], [0.26, -0.04], [0.0, 0.0]], self.glatt(self.stein));
                }
                (h - 0.12, a + 0.42, h + t.dachhoch)
            }
            _ => {
                self.wehrgang(bp, hk, h);
                (h - 0.14, a + 0.95, h + t.dachhoch)
            }
        };
        self.helm(bp, dach_ab.0, dach_ab.1, dach_ab.2);
        if form == 1 && !self.fern && !self.f.knapp && t.dachhoch > 3.0 {
            for n in 0..4 {
                let k = 0.34f32;
                self.gaube(bp, &self.vor(n, 4, (a + 0.42) * (1.0 - k)), y + h - 0.12 + k * (t.dachhoch + 0.12));
            }
        }
    }

    /// a floor of slabs on it
    fn deckel(&self, bp: &mut Bauplatz, y: f32, a: f32, (s, f): (crate::bild_land::Stoff, Fach)) {
        let m = if self.nah { Muster::Meter(f) } else { Muster::Farbe(f) };
        let s = if self.nah { s } else { GLATT };
        let o = self.f.r.p(0.0, self.f.null + y, 0.0);
        if self.rund {
            bp.drehen(s, m, o, &[[a, 0.0], [0.0, 0.02]], self.n);
        } else {
            let r = Rahmen { a, b: a, ..self.f.r };
            bp.wand(s, m, &[r.p(-a, o[1], -a), r.p(a, o[1], -a), r.p(a, o[1], a), r.p(-a, o[1], a)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 2.0 * a], [0.0, 2.0 * a]]);
        }
    }

    /// a parapet that stands out on brackets, with its gaps
    fn kranz(&self, bp: &mut Bauplatz, y: f32, vor: f32) {
        let null = self.f.null;
        let a = self.a + vor;
        let dick = 0.38f32;
        if self.fern {
            self.ring(bp, y, self.a, &[[0.0, -0.4], [vor, 0.0], [vor, 1.5], [vor - dick, 1.5], [vor - dick, 0.0]], self.wand);
            return;
        }
        if self.nah {
            // (brackets: two stones, the upper one longer)
            let zahl = ((TAU * self.a / 0.85) as usize).max(8);
            let mut stein = |s: &Rahmen, x: f32| {
                for (l, h0, h1) in [(0.5 * vor + 0.02, -0.62f32, -0.30f32), (vor + 0.02, -0.30, 0.0)] {
                    bp.kasten(GLATT, Muster::Farbe(bogen::farbe(self.stein)), s.p(x, null + y, 0.5 * l), s.u, s.v, [0.13, 0.5 * l + 0.03], [h0, h1], true);
                }
            };
            if self.rund {
                for i in 0..zahl {
                    stein(&self.vor(i, zahl, self.a - 0.02), 0.0);
                }
            } else {
                for n in 0..4 {
                    let s = self.f.r.seite(n);
                    let je = ((2.0 * s.a / 0.85) as usize).max(3);
                    for i in 0..=je {
                        stein(&s, (-s.a + 0.13) + (2.0 * s.a - 0.26) * i as f32 / je as f32);
                    }
                }
            }
        }
        self.ring(bp, y, self.a, &[[-0.05, -0.02], [vor, 0.0]], self.glatt(self.stein));
        if self.rund {
            self.ring(bp, y, a, &[[0.0, 0.0], [0.0, 0.95], [-dick, 0.95], [-dick, 0.0]], self.wand);
            let zahl = ((TAU * a / 2.0) as usize).max(6);
            for i in 0..zahl {
                let s = self.vor(i, zahl, a * cos(0.5 / a));
                zahn_stein(bp, &s, null + y + 0.95, [-0.55, 0.55], 0.85, dick, self.wand, self.stein, self.nah);
            }
        } else {
            for n in 0..4 {
                let s = Rahmen { a: self.f.r.a + vor, b: self.f.r.b + vor, ..self.f.r }.seite(n);
                // (each side to its corner; two of them between the others)
                let x = if n & 1 == 0 { s.a } else { s.a - dick };
                zinnen(bp, &s, null, [-x, x], y, dick, self.wand, self.stein, self.nah);
            }
        }
    }

    /// a gallery of planks that hangs out over the wall, struts under it, hatches
    fn wehrgang(&self, bp: &mut Bauplatz, y0: f32, y1: f32) {
        let null = self.f.null;
        let vor = 0.62f32;
        let a = self.a + vor;
        let holz = if self.nah { (BRETT, Muster::Meter(farben::HOLZ_DUNKEL)) } else { (GLATT, Muster::Farbe(farben::HOLZ_DUNKEL)) };
        let n = if self.rund { 12 } else { 4 };
        let r = Rahmen { a, b: a, ..self.f.r };
        let ecken = if self.rund { bogen::vieleck(a, n) } else { alloc::vec![[-a, a], [a, a], [a, -a], [-a, -a]] };
        for i in 0..n {
            let s = bogen::seite(&r, &ecken, i);
            bogen::wand(bp, &s, null, holz, y0, &[[-s.a, y1], [s.a, y1]], &[], 0.0);
            if self.fern {
                continue;
            }
            // (posts, a sill and a plate)
            for x in if self.rund { &[-1.0f32][..] } else { &[-1.0f32, -0.33, 0.33, 1.0][..] } {
                let x = x * (s.a - 0.05);
                bp.stab(if self.nah { BALKEN } else { GLATT }, farben::HOLZ_DUNKEL, s.p(x, null + y0, 0.02), s.p(x, null + y1, 0.02), 0.18);
                if self.nah {
                    bp.stab(BALKEN, farben::HOLZ_DUNKEL, s.p(x, null + y0 - 1.15, -vor - 0.02), s.p(x, null + y0 - 0.04, -0.05), 0.15);
                    bp.stab(BALKEN, farben::HOLZ_DUNKEL, s.p(x, null + y0 - 0.06, -vor - 0.1), s.p(x, null + y0 - 0.06, 0.18), 0.17);
                }
            }
            for h in [y0 + 0.06, y0 + 0.95, y1 - 0.08] {
                bp.stab(if self.nah { BALKEN } else { GLATT }, farben::HOLZ_DUNKEL, s.p(-s.a, null + h, 0.03), s.p(s.a, null + h, 0.03), 0.15);
            }
            let luken = if self.rund { 1 } else { 3 };
            for k in 0..luken {
                let x = (k as f32 - 0.5 * (luken - 1) as f32) * 0.66 * s.a;
                let (b, u, o) = (0.24f32.min(0.4 * s.a), null + y0 + 1.12, null + y0 + 1.72);
                bp.wand(GLATT, Muster::Farbe(farben::SCHWARZ), &[s.p(x - b, u, 0.012), s.p(x + b, u, 0.012), s.p(x + b, o, 0.012), s.p(x - b, o, 0.012)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
                if self.nah {
                    // (its shutter is pushed up)
                    for d in [1.0f32, -1.0] {
                        bp.wand(BRETT, Muster::Meter(farben::HOLZ), &[s.p(x - b, o - 0.25, 0.36), s.p(x + b, o - 0.25, 0.36), s.p(x + b, o + 0.03, 0.03), s.p(x - b, o + 0.03, 0.03)], einheit(s.d(0.0, d, 0.8 * d)), &[[0.0, 0.0], [2.0 * b, 0.0], [2.0 * b, 0.45], [0.0, 0.45]]);
                    }
                }
            }
        }
        self.ring(bp, y0, self.a, &[[-0.05, -0.05], [vor, -0.05]], (GLATT, Muster::Farbe(farben::HOLZ_DUNKEL)));
    }

    /// its roof: a cone or a pyramid from `y` at `a` from the middle up to `spitze` (over the floor)
    fn helm(&self, bp: &mut Bauplatz, y: f32, a: f32, spitze: f32) {
        let (r, null) = (&self.f.r, self.f.null);
        let h = spitze - y;
        let o = r.p(0.0, null + y, 0.0);
        if self.t.dach == Dachform::Kuppel {
            let p: Vec<[f32; 2]> = (0..=6).map(|i| { let w = i as f32 * 0.25 * TAU / 6.0; [a * cos(w).max(0.0), h * sin(w)] }).collect();
            bp.drehen(self.dach.0, self.dach.1, o, &p, self.n);
        } else if self.rund {
            // (it curves out a little at its foot)
            bp.drehen(self.dach.0, self.dach.1, o, &[[a, 0.0], [0.80 * a, 0.15 * h], [0.0, h]], self.n);
        } else {
            let e = |x: f32, z: f32, k: f32, q: f32| r.p(x * a * k, null + y + q * h, z * a * k);
            for (p, q) in [((-1.0f32, 1.0f32), (1.0f32, 1.0f32)), ((1.0, 1.0), (1.0, -1.0)), ((1.0, -1.0), (-1.0, -1.0)), ((-1.0, -1.0), (-1.0, 1.0))] {
                bogen::dachflaeche(bp, &[e(p.0, p.1, 1.0, 0.0), e(q.0, q.1, 1.0, 0.0), e(q.0, q.1, 0.80, 0.15), e(p.0, p.1, 0.80, 0.15)], self.dach);
                bogen::dachflaeche(bp, &[e(p.0, p.1, 0.80, 0.15), e(q.0, q.1, 0.80, 0.15), e(0.0, 0.0, 0.0, 1.0)], self.dach);
                if self.nah {
                    bp.rohr(GLATT, bogen::farbe(self.dach), e(p.0, p.1, 1.0, 0.0), e(p.0, p.1, 0.80, 0.15), [0.10, 0.10], 5);
                    bp.rohr(GLATT, bogen::farbe(self.dach), e(p.0, p.1, 0.80, 0.15), e(0.0, 0.0, 0.0, 1.0), [0.10, 0.07], 5);
                }
            }
        }
        if !self.fern {
            // (dark under it)
            let unten = r.p(0.0, null + y - 0.02, 0.0);
            if self.rund {
                bp.dreh(GLATT, farben::HOLZ_DUNKEL, unten, &[[0.0, 0.0], [a, 0.0]], self.n);
            } else {
                bp.wand(GLATT, Muster::Farbe(farben::HOLZ_DUNKEL), &[r.p(-a, unten[1], -a), r.p(a, unten[1], -a), r.p(a, unten[1], a), r.p(-a, unten[1], a)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
            }
            bogen::spitze(bp, r, null + spitze - 0.1, 1.5, if self.w(5) < 0.4 { bogen::Krone::Hahn } else { bogen::Krone::Fahne }, farben::GOLD, farben::STAHL_DUNKEL, self.nah);
        }
    }

    /// a small dormer with a steep roof on a cone: s before it, its sill at y
    fn gaube(&self, bp: &mut Bauplatz, s: &Rahmen, y: f32) {
        let (b, h, d) = (0.42f32, 0.80f32, 0.95f32);
        let holz = (GLATT, Muster::Farbe(farben::HOLZ_DUNKEL));
        bp.wand(holz.0, holz.1, &[s.p(-b, y - 0.3, 0.05), s.p(b, y - 0.3, 0.05), s.p(b, y + h, 0.05), s.p(0.0, y + h + 0.62, 0.05), s.p(-b, y + h, 0.05)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 5]);
        for x in [-1.0f32, 1.0] {
            bp.wand(self.dach.0, self.dach.1, &[s.p(x * b, y - 0.3, 0.05), s.p(x * b, y + h, 0.05), s.p(x * b, y + h, -d)], s.d(x, 0.0, 0.0), &[[0.0, 0.0], [0.0, h], [d, h]]);
            bogen::dachflaeche(bp, &[s.p(x * (b + 0.10), y + h - 0.13, 0.20), s.p(0.0, y + h + 0.66, 0.20), s.p(0.0, y + h + 0.66, -d - 0.5), s.p(x * (b + 0.10), y + h - 0.13, -d)], self.dach);
        }
        bp.wand(GLATT, Muster::Farbe(farben::SCHWARZ), &[s.p(-0.24, y + 0.02, 0.07), s.p(0.24, y + 0.02, 0.07), s.p(0.24, y + 0.66, 0.07), s.p(-0.24, y + 0.66, 0.07)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
    }

    // ---- water towers

    fn wasserturm(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let (null, h, r) = (self.f.null, t.traufe(), self.a);
        let o = self.f.r.p(0.0, null, 0.0);
        let (u, m) = (0.60 * h, 0.72 * h);
        let (r0, r1) = (0.76 * r, 0.66 * r);
        // its head: 0 bricks like its shaft, 1 iron plates with rivets, 2 shingles
        let kopf: Kleid = match (self.w(2) * 3.0) as i32 {
            _ if self.wand.0 == GLATT && !matches!(self.wand.1, Muster::Meter(_)) => if self.w(2) < 0.34 { self.wand } else { (GLATT, Muster::Farbe(farben::STAHL)) },
            0 => self.wand,
            1 => (PLATTENBLECH, Muster::Meter(farben::STAHL)),
            _ => (SCHINDEL, Muster::Meter(farben::HOLZ_GRAU)),
        };
        bp.drehen(self.wand.0, self.wand.1, o, &[[r0 + 0.16, self.fuss], [r0 + 0.16, 0.7], [r0, 0.9], [r1, u]], self.n);
        bp.drehen(self.wand.0, self.wand.1, o, &[[r1, u], [r1 + 0.35 * (r - r1), u + 0.45 * (m - u)], [r, m]], self.n);
        bp.drehen(kopf.0, kopf.1, o, &[[r, m], [r, h]], self.n);
        let dach_y = o[1] + h;
        bp.drehen(self.dach.0, self.dach.1, [o[0], dach_y, o[2]], &[[r + 0.42, -0.14], [0.62 * r, 0.62 * t.dachhoch], [0.24 * r, 0.92 * t.dachhoch]], self.n);
        // ---- a lantern on it
        let ly = 0.90 * t.dachhoch;
        bp.dreh(GLATT, farben::HOLZ_DUNKEL, [o[0], dach_y, o[2]], &[[0.20 * r, ly - 0.2], [0.20 * r, ly + 0.9]], if self.nah { 12 } else { 6 });
        bp.drehen(self.dach.0, self.dach.1, [o[0], dach_y, o[2]], &[[0.30 * r, ly + 0.82], [0.0, ly + 1.7]], if self.nah { 12 } else { 6 });
        if self.fern {
            return;
        }
        let stein = self.glatt(self.stein);
        for (y, a) in [(0.0f32, r1), (0.0, r)].iter().enumerate().map(|(i, q)| (if i == 0 { u } else { m }, q.1)) {
            bp.dreh(GLATT, bogen::farbe(stein), [o[0], o[1] + y, o[2]], &[[a, -0.22], [a + 0.14, -0.10], [a + 0.14, 0.08], [a, 0.18]], self.n);
        }
        bp.dreh(GLATT, farben::HOLZ_DUNKEL, [o[0], dach_y, o[2]], &[[r, -0.16], [r + 0.42, -0.15]], self.n);
        if self.f.knapp {
            return;
        }
        // ---- strips up the shaft, windows between them where its stair is, a door, windows round its head
        let zahl = 8usize;
        for i in 0..zahl {
            let s = self.vor(2 * i + 1, 2 * zahl, 0.0);
            if self.nah {
                let q = |x: f32, y: f32, v: f32| { let k = ((y - 0.9) / (u - 0.9)).clamp(0.0, 1.0); s.p(x, null + y, r0 + (r1 - r0) * k + v) };
                for (a, b, n) in [((-0.24f32, 0.10f32), (0.24f32, 0.10f32), (0.0f32, 1.0f32)), ((-0.24, -0.12), (-0.24, 0.10), (-1.0, 0.0)), ((0.24, 0.10), (0.24, -0.12), (1.0, 0.0))] {
                    let l = (b.0 - a.0).abs() + (b.1 - a.1).abs();
                    bp.wand(self.wand.0, self.wand.1, &[q(a.0, 0.8, a.1), q(b.0, 0.8, b.1), q(b.0, u - 0.2, b.1), q(a.0, u - 0.2, a.1)], s.d(n.0, 0.0, n.1), &[[0.0, 0.0], [l, 0.0], [l, u - 1.0], [0.0, u - 1.0]]);
                }
            }
            let s = self.vor(i, zahl, 0.0);
            let fenster = Oeffnung { x: 0.0, halb: 0.36, unten: m + 0.30 * (h - m), kaempfer: m + 0.62 * (h - m), form: Form::Rund };
            self.lichtloch(bp, &Rahmen { o: s.p(0.0, 0.0, r * 0.998), ..s }, &fenster);
        }
        let stock = 3.6f32;
        for g in 1..((u - 1.5) / stock) as usize {
            let y = 1.2 + g as f32 * stock;
            let s = self.vor((g * 2) % zahl, zahl, 0.0);
            let a = r0 + (r1 - r0) * (y - 0.9) / (u - 0.9);
            self.lichtloch(bp, &Rahmen { o: s.p(0.0, 0.0, a + 0.005), ..s }, &Oeffnung { x: 0.0, halb: 0.30, unten: y, kaempfer: y + 1.0, form: Form::Rund });
        }
        self.pforte(bp, &self.vor(0, 4, r0 + 0.17), 0.0);
        if self.nah {
            let ecken = bogen::vieleck(r1, 24);
            for i in 0..24 {
                let s = bogen::seite(&self.f.r, &ecken, i);
                bogen::rundbogenfries(bp, &s, null, [-s.a, s.a], u - 0.24, 0.5, 0.10, self.glatt(self.wand));
            }
        }
        bogen::spitze(bp, &self.f.r, dach_y + ly + 1.6, 1.4, if self.w(6) < 0.5 { bogen::Krone::Hahn } else { bogen::Krone::Fahne }, farben::GOLD, farben::STAHL_DUNKEL, self.nah);
    }

    /// a window with bars before a round wall
    fn lichtloch(&self, bp: &mut Bauplatz, s: &Rahmen, o: &Oeffnung) {
        bogen::fuellung(bp, s, self.f.null, o, 0.0, 0.035, (GLATT, Muster::Farbe(farben::GLAS)), self.nah);
        if self.nah {
            bogen::gewaende(bp, s, self.f.null, o, &[[0.14, -0.12], [0.14, 0.08], [0.0, 0.08], [0.0, 0.035]], self.glatt(self.stein), true);
            let n = self.f.null;
            bp.stab(GLATT, farben::WEISS, s.p(o.x, n + o.unten, 0.045), s.p(o.x, n + o.scheitel(), 0.045), 0.045);
            for k in [0.34f32, 0.68] {
                let y = n + o.unten + k * (o.kaempfer - o.unten + 0.1);
                bp.stab(GLATT, farben::WEISS, s.p(o.x - o.halb, y, 0.045), s.p(o.x + o.halb, y, 0.045), 0.035);
            }
            bogen::sohle(bp, s, n, o, 0.05, 0.0, 0.12, self.glatt(self.stein));
        }
    }

    // ---- towers for the view

    fn aussicht(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let (null, h, a) = (self.f.null, t.traufe(), self.a);
        let ohne = t.dach == Dachform::Ohne;
        // (its platform: einzel.rs)
        let boden = h - 2.4;
        let licht = |g: usize| Oeffnung { x: 0.0, halb: 0.26, unten: 3.5 + 2.9 * g as f32, kaempfer: 3.5 + 2.9 * g as f32 + 1.0, form: Form::Rund };
        let zahl = (((boden - 5.1) / 2.9 + 1.0) as usize).max(1);
        self.schaft(bp, boden, 0.20, &|n| (0..zahl).filter(|g| (g + n) % 2 == 0).map(licht).filter(|o| o.scheitel() < boden - 0.6).collect());
        if !self.fern {
            if self.rund || !self.nah {
                for g in 0..zahl {
                    for n in (0..4).filter(|n| (g + n) % 2 == 0) {
                        let o = licht(g);
                        if o.scheitel() < boden - 0.6 {
                            self.scharte(bp, &self.vor(n, 4, a), &o);
                        }
                    }
                }
            }
            if !self.f.knapp {
                self.pforte(bp, &self.vor(0, 4, a + 0.17), 0.0);
                self.ring(bp, 0.5 * boden, a, &[[0.0, -0.16], [0.09, -0.10], [0.09, 0.02], [0.0, 0.10]], self.glatt(self.stein));
            }
        }
        if ohne {
            return;
        }
        // ---- above the platform the stair's head, posts round it, the roof
        let o = self.f.r.p(0.0, null, 0.0);
        let k = 0.42 * a;
        if self.rund {
            bp.drehen(self.wand.0, self.wand.1, o, &[[k, boden], [k, h]], self.n);
        } else {
            for n in 0..4 {
                let s = Rahmen { a: k, b: k, ..self.f.r }.seite(n);
                bogen::wand(bp, &s, null, self.wand, boden, &[[-s.a, h], [s.a, h]], &[], 0.0);
            }
        }
        if !self.fern {
            let n = if self.rund { 8 } else { 4 };
            for i in 0..n {
                let s = if self.rund { self.vor(i, n, a - 0.12) } else { self.vor(2 * i + 1, 8, (a - 0.14) * 1.4142) };
                let holz = if self.nah { BALKEN } else { GLATT };
                bp.stab(holz, farben::HOLZ_DUNKEL, s.p(0.0, null + boden, 0.0), s.p(0.0, null + h, 0.0), 0.20);
                if self.nah {
                    for d in [-1.0f32, 1.0] {
                        bp.stab(BALKEN, farben::HOLZ_DUNKEL, s.p(0.0, null + h - 0.75, 0.0), s.p(0.6 * d, null + h - 0.08, if self.rund { 0.0 } else { -0.6 }), 0.12);
                    }
                }
            }
        }
        self.helm(bp, h - 0.10, a + 0.85, h + t.dachhoch);
    }

    /// the platform of a tower for the view: a slab on brackets, a rail round it
    fn plattform(&self, bp: &mut Bauplatz, teile: &[Trakt]) {
        let t = self.t;
        let null = self.f.null;
        let kern = &teile[0];
        let y = null + t.ab;
        let rund = kern.hat(merkmal::RUND);
        let (a, innen) = (self.a, 0.5 * kern.breit);
        let stein = !matches!(kern.fassade, Fassade::Holz | Fassade::Blech);
        let r = &self.f.r;
        let (st, m): Kleid = match (stein, self.nah) { (true, true) => (BETON, Muster::Meter(farben::STEIN)), (true, false) => (GLATT, Muster::Farbe(farben::STEIN)), (false, true) => (BRETT, Muster::Meter(farben::HOLZ_GRAU)), _ => (GLATT, Muster::Farbe(farben::HOLZ_GRAU)) };
        let n = if self.nah { 24 } else { 12 };
        if rund {
            bp.drehen(st, m, r.p(0.0, y, 0.0), &[[innen - 0.1, 0.10], [a, 0.14], [a, 0.40], [0.0, 0.42]], n);
        } else {
            bp.kasten(st, m, r.p(0.0, y, 0.0), r.u, r.v, [a, a], [0.12, 0.40], true);
        }
        if self.fern {
            return;
        }
        let ecken = if rund { bogen::vieleck(a - 0.06, 12) } else { let q = a - 0.06; alloc::vec![[-q, q], [q, q], [q, -q], [-q, -q]] };
        let oben = y + 0.40;
        let zinne = stein && kern.dach == Dachform::Ohne;
        for i in 0..ecken.len() {
            let s = bogen::seite(r, &ecken, i);
            if zinne {
                zinnen(bp, &s, 0.0, [-s.a, s.a], oben, 0.30, (self.f.stoff().0, self.f.stoff().1), self.stein, self.nah);
            } else {
                for h in if self.nah { &[0.12f32, 1.10][..] } else { &[1.05f32][..] } {
                    bp.stab(GLATT, farben::STAHL_DUNKEL, s.p(-s.a, oben + h, 0.0), s.p(s.a, oben + h, 0.0), if *h > 1.0 { 0.06 } else { 0.035 });
                }
                let zahl = if self.nah { (2.0 * s.a / 0.14) as usize } else { (2.0 * s.a / 1.5) as usize };
                for k in 0..=zahl {
                    let x = -s.a + 2.0 * s.a * k as f32 / zahl.max(1) as f32;
                    let dick = if self.nah && k % 10 != 0 { 0.016 } else { 0.05 };
                    bp.stab(GLATT, farben::STAHL_DUNKEL, s.p(x, oben, 0.0), s.p(x, oben + 1.10, 0.0), dick);
                }
            }
            if self.nah {
                // (what carries it)
                let zahl = if rund { 1 } else { 4 };
                for k in 0..zahl {
                    let x = (k as f32 - 0.5 * (zahl - 1) as f32) * 0.5 * s.a;
                    let tief = a - innen;
                    if stein {
                        for (l, h0, h1) in [(0.55f32, -0.50f32, -0.18f32), (0.95, -0.18, 0.14)] {
                            bp.kasten(GLATT, Muster::Farbe(bogen::farbe(self.stein)), s.p(x, y, -tief * (1.0 - 0.5 * l)), s.u, s.v, [0.15, 0.5 * l * tief + 0.05], [h0, h1], true);
                        }
                    } else {
                        bp.stab(BALKEN, farben::HOLZ, s.p(x, y - 1.0, -tief - 0.05), s.p(x, y + 0.12, -0.10), 0.13);
                    }
                }
            }
        }
    }
}

/// the arch between a gate's two towers: its two faces, the vault, a parapet, the grating that hangs in it
fn torbogen(f: &Fluegel, bp: &mut Bauplatz, b: &vorbau::Torbogen, wand: Kleid, stein: Kleid) {
    let (nah, fern) = (f.stufe == Stufe::Nah, f.stufe == Stufe::Fern);
    let null = f.null;
    // (the plan's places are the place's, the wing's frame knows where it lies)
    let ort = |a: f32, d: f32| -> V { let p = b.wand.ort(a, d); let q = (p.0 - f.t.x, p.1 - f.t.z); [f.r.o[0] + q.0, 0.0, f.r.o[2] + q.1] };
    let vorn = Rahmen { o: ort(0.0, 0.0), u: b.wand.u, v: b.wand.aus, a: b.wand.halb, b: 0.0 };
    let hinten = Rahmen { o: ort(0.0, -b.dick), u: (-b.wand.u.0, -b.wand.u.1), v: (-b.wand.aus.0, -b.wand.aus.1), a: b.wand.halb, b: 0.0 };
    let fuss = f.tief - null;
    let o = Oeffnung { unten: fuss, ..b.weg };
    for (i, s) in [vorn, hinten].iter().enumerate() {
        bogen::wand_mit(bp, s, null, wand, fuss, &[[-s.a, b.oben], [s.a, b.oben]], &[(o, 0.0)], 0.0, nah);
        if fern {
            continue;
        }
        // (its arch of dressed stones, a string course over it)
        bogen::gewaende(bp, s, null, &o, &[[0.48, 0.0], [0.48, 0.07], [0.05, 0.07], [0.0, 0.0]], stein, nah);
        bogen::lisene(bp, s, null, [-s.a, s.a], [b.oben - 0.16, b.oben + 0.04], 0.12, (GLATT, Muster::Farbe(bogen::farbe(stein))), true);
        zinnen(bp, s, null, [-s.a, s.a], b.oben, if i == 0 { 0.45 } else { 0.30 }, wand, stein, nah);
    }
    // ---- the vault
    bogen::gewaende(bp, &vorn, null, &o, &[[0.0, 0.0], [0.0, -b.dick]], wand, nah);
    let p = |a: f32, d: f32| { let q = ort(a, d); [q[0], null + b.oben + 0.02, q[2]] };
    let h = b.wand.halb;
    bp.wand(wand.0, wand.1, &[p(-h, 0.0), p(h, 0.0), p(h, -b.dick), p(-h, -b.dick)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0 * h, 0.0], [2.0 * h, b.dick], [0.0, b.dick]]);
    if !nah {
        return;
    }
    // (iron-shod points under the crown; both wings of its door lie against the sides)
    let zahl = (1.3 * o.halb / 0.28) as i32;
    for i in -zahl / 2..=zahl / 2 {
        let x = i as f32 * 0.28;
        let k = x / o.halb;
        let rand = o.kaempfer + o.stich() * landstrich::math::sqrt((1.0 - k * k).max(0.0));
        let q = |y: f32| { let e = ort(x, -0.9); [e[0], null + y, e[2]] };
        bp.stab(BALKEN, farben::HOLZ_DUNKEL, q(rand + 0.1), q(o.scheitel() - 0.75), 0.09);
        bp.rohr(GLATT, farben::STAHL_DUNKEL, q(o.scheitel() - 0.75), q(o.scheitel() - 0.98), [0.05, 0.004], 5);
    }
    for s in [-1.0f32, 1.0] {
        let blatt = o.halb.min(2.3);
        let q = |d: f32, y: f32, i: f32| { let e = ort(s * (o.halb - i), -1.3 - d); [e[0], null + y, e[2]] };
        let l = blatt.min(b.dick - 1.5);
        if l < 0.6 {
            continue;
        }
        let innen = { let u = b.wand.u; [-s * u.0, 0.0, -s * u.1] };
        bp.wand(BRETT, Muster::Meter(farben::HOLZ_DUNKEL), &[q(0.0, 0.05, 0.10), q(l, 0.05, 0.10), q(l, 3.9, 0.10), q(0.0, 3.9, 0.10)], innen, &[[0.0, 0.0], [0.0, l], [3.85, l], [3.85, 0.0]]);
        for h in [0.7f32, 1.9, 3.2] {
            bp.stab(GLATT, farben::STAHL_DUNKEL, q(0.02, h, 0.12), q(l - 0.05, h, 0.12), 0.09);
        }
    }
}
