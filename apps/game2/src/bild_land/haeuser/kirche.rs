// bild_land/haeuser/kirche -- churches and chapels: each wing with its style's windows, buttresses, doors, a tower with its bells, its clock, its spire.
// What is where: landstrich::kirchenbau, the same for the bodies.  Here is how it looks: near by with reveals, tracery, quoins, cornices all round, in
// the middle distance the same axes as plain dark panes, far off walls, roofs, spires.
//
//   trakt        a wing of a church; -> it is drawn
//   seite        a wall with all it has; `giebel` its top where a roof ends at it
//   turm, turmseite, helm, haube     a tower; `reiter` one that rides on a ridge
//   portal       a door in its steps

use alloc::vec::Vec;

use landstrich::kirchenbau::{self as plan, Baustil, Form, Helm, Oeffnung, Portal, Teil};
use landstrich::math::{cos, sin};
use landstrich::typen::{merkmal, Dachform, Fassade, Hausart, Trakt};

use super::bogen::{self, Kleid};
use super::dach::{dachstoff, Dach};
use super::farben::{self, Fach};
use super::fenster::{Art, T_KIRCHTUER};
use super::form::{einheit, wuerfel, Bauplatz, Muster, Rahmen, V};
use super::rahmen::Zelle;
use super::stoffe::{self, BIBER, BRETT, BRUCH, DACHZIEGEL, FALZ, GLATT, PUTZ, QUADER, SCHALUNG, WERKSTEIN, ZIEGEL};
use super::wand::{Bild, Fluegel};
use super::Stufe;

struct Kirche<'a> {
    f: &'a Fluegel<'a>,
    teile: &'a [Trakt],
    i: usize,
    t: &'a Trakt,
    stil: Baustil,
    nah: bool,
    fern: bool,
    /// its wall; what is dressed or white on it; the blocks of its corners; its roof
    wand: Kleid,
    stein: Kleid,
    ecke: Kleid,
    dach: Kleid,
    /// the eaves over the floor, the lowest ground
    hoch: f32,
    fuss: f32,
}

/// a tower's roof from its eaves to its tip: (how far from its middle, how high over the walls' top).  Its foot is flatter and runs out over the cornice
/// (`schlicht`: far off, straight)
pub fn dachlinie(helm: Helm, a: f32, h: f32, schlicht: bool) -> Vec<[f32; 2]> {
    let ue = if schlicht { 0.25 } else { 0.42 };
    let e = [a + ue, 0.02];
    match helm {
        _ if schlicht && helm != Helm::Achteck => alloc::vec![e, [0.0, h]],
        Helm::Achteck => alloc::vec![e, [0.86 * e[0], 0.055 * h], [0.0, h]],
        _ => {
            let x = (0.10 * a).clamp(0.15, 0.6);
            alloc::vec![e, [a - x, 0.02 + (ue + x) * (0.8 * h / a).min(0.62)], [0.0, h]]
        }
    }
}

/// at which height such a line is so far from its middle
fn an_linie(l: &[[f32; 2]], x: f32) -> f32 {
    let i = l.windows(2).position(|w| x >= w[1][0]).unwrap_or(l.len() - 2);
    let (p, q) = (l[i], l[i + 1]);
    p[1] + (q[1] - p[1]) * (p[0] - x) / (p[0] - q[0]).max(1e-4)
}

/// the cornice under a tower's roof: (out of the wall, over the walls' top) from below
fn gesims(stil: Baustil, nah: bool) -> &'static [[f32; 2]] {
    match (nah, stil) {
        (false, _) => &[[0.0, -0.48], [0.24, -0.20], [0.24, -0.02], [0.0, 0.0]],
        (_, Baustil::Barock) => &[[0.0, -0.80], [0.06, -0.77], [0.06, -0.58], [0.10, -0.54], [0.10, -0.36], [0.18, -0.30], [0.30, -0.24], [0.30, -0.12], [0.36, -0.08], [0.36, 0.0], [0.0, 0.05]],
        _ => &[[0.0, -0.50], [0.06, -0.46], [0.10, -0.34], [0.18, -0.28], [0.28, -0.20], [0.28, -0.04], [0.0, 0.02]],
    }
}

/// the cornice of an apse, a round tower: its roof runs straight out over it, so it sits as much lower as that falls
fn gesims_rund(steigt: f32, nah: bool) -> Vec<[f32; 2]> {
    let p: &[[f32; 2]] = if nah { &[[0.0, -0.42], [0.06, -0.38], [0.10, -0.28], [0.20, -0.22], [0.20, -0.10], [0.0, -0.06]] } else { &[[0.0, -0.36], [0.18, -0.20], [0.18, -0.08], [0.0, -0.06]] };
    // (under a steep one less broad)
    let breit = (1.65 / steigt.max(0.1)).min(1.0);
    let tiefer = p.iter().map(|q| q[1] + 0.02 + q[0] * breit * steigt).fold(0.0f32, f32::max);
    p.iter().map(|q| [q[0] * breit, q[1] - tiefer]).collect()
}

/// how far a tower's, an apse's cornice comes through its roof (m; not above 0: it lies under it)
pub fn gesims_im_dach(t: &Trakt) -> f32 {
    let (helm, a) = (plan::helm(t), 0.5 * t.breit.min(t.tief));
    if t.hat(merkmal::RUND) {
        let steigt = t.dachhoch / a;
        return if t.dach == Dachform::Kuppel { 0.0 } else { [true, false].into_iter().flat_map(|nah| gesims_rund(steigt, nah)).map(|q| q[1] + q[0] * steigt).fold(f32::MIN, f32::max) };
    }
    if !matches!(helm, Helm::Zelt | Helm::Achteck | Helm::Sattel) || a < 0.5 || t.dachhoch < 0.3 {
        return 0.0;
    }
    // (a saddle's slopes fall across its ridge; a square tower is as deep as broad)
    let l = dachlinie(helm, a, t.dachhoch, false);
    [true, false].into_iter().flat_map(|nah| gesims(Baustil::von(t), nah)).map(|q| q[1] - an_linie(&l, a + q[0])).fold(f32::MIN, f32::max)
}

pub fn trakt(f: &Fluegel, bp: &mut Bauplatz, teile: &[Trakt], i: usize) -> bool {
    let t = f.t;
    // (a town hall's, a palace's small tower on the ridge is one of these too)
    let reiter = t.ab > 4.0 && t.breit < 4.7 && (t.breit - t.tief).abs() < 0.3 && matches!(t.dach, Dachform::Zelt | Dachform::Kuppel) && matches!(f.haus.art, Hausart::Rathaus | Hausart::Schloss | Hausart::Schule | Hausart::Bahnhof | Hausart::Hotel | Hausart::Universitaet | Hausart::Kloster | Hausart::Gasthof);
    // (and a round one with its dome or its cone)
    let rund = t.hat(merkmal::RUND) && t.ab < 0.05 && matches!(f.haus.art, Hausart::Museum | Hausart::Schloss | Hausart::Rathaus | Hausart::Theater | Hausart::Universitaet);
    let sakral = matches!(f.haus.art, Hausart::Kirche | Hausart::Kapelle | Hausart::Kloster);
    let reiter = reiter || rund;
    let da = match f.haus.art {
        Hausart::Kirche | Hausart::Kapelle => true,
        Hausart::Kloster => i == 0 || reiter,
        _ => reiter,
    };
    // (its cloister, its vestry are houses like others)
    if !da || t.hat(merkmal::ZERSTOERT) || !reiter && f.haus.art != Hausart::Kloster && plan::teil(teile, i) == Teil::Anbau {
        return false;
    }
    let (nah, fern) = (f.stufe == Stufe::Nah, f.stufe == Stufe::Fern);
    let mittel = f.stufe == Stufe::Mittel && !f.knapp;
    let muster = nah || mittel;
    let stil = if sakral { Baustil::von(t) } else { Baustil::Barock };
    let hell = f.haus.wurf >> 3;
    // (a church's panels are plastered: no bright red ones)
    let farbe = if t.fassade == Fassade::Fachwerk { t.farbe & 7 } else { t.farbe & 15 };
    let k = |s, c: Fach| -> Kleid { if muster { (s, Muster::Meter(c)) } else { (GLATT, Muster::Farbe(c)) } };
    // (a wall's pattern is gone before the middle distance begins: wand.rs `stoff`)
    let kw = |s, c: Fach| -> Kleid { if mittel { (s, Muster::Farbe(c)) } else { k(s, c) } };
    let wandfach = if fern { farben::wand_fern(t.fassade, farbe, false) } else { farben::wand(t.fassade, farbe, hell) };
    let ziegel = matches!(t.fassade, Fassade::Backstein | Fassade::Klinker);
    let stein = match stil {
        Baustil::Barock => kw(PUTZ, if f.haus.wurf & 0x300 == 0 { farben::BEIGE } else { farben::WEISS }),
        // (glazed bricks, nearly black)
        Baustil::Backsteingotisch => kw(ZIEGEL, farben::wand(Fassade::Klinker, 4, hell)),
        Baustil::Nachkrieg => kw(SCHALUNG, farben::BETON),
        _ if t.fassade == Fassade::Sandstein => kw(WERKSTEIN, farben::wand(t.fassade, t.farbe & 15, hell + 2)),
        _ => kw(WERKSTEIN, if f.haus.wurf & 0x400 == 0 { farben::STEIN_HELL } else { farben::STEIN }),
    };
    let dachk = {
        let c = farben::dach(t.dachfarbe, hell >> 2);
        match dachstoff(t) { DACHZIEGEL => k(BIBER, c), s => k(s, c) }
    };
    let c = Kirche { f, teile, i, t, stil, nah, fern, wand: kw(stoffe::wandstoff(t.fassade), wandfach), stein, ecke: if ziegel || stil == Baustil::Barock { stein } else { kw(WERKSTEIN, if t.fassade == Fassade::Sandstein { farben::wand(t.fassade, t.farbe & 15, hell + 1) } else { farben::STEIN_HELL }) }, dach: dachk, hoch: t.traufe(), fuss: f.tief - f.null };
    match plan::teil(teile, i) {
        Teil::Turm => c.turm(bp),
        Teil::Reiter => c.reiter(bp),
        Teil::Apsis | Teil::Rundbau => c.rund(bp),
        _ => c.schiff(bp),
    }
    true
}

impl Kirche<'_> {
    fn w(&self, k: u32) -> f32 {
        wuerfel(self.f.haus.wurf ^ 0x5A17, k)
    }

    fn null(&self) -> f32 {
        self.f.null
    }

    /// all of its clothes only as colours: small faces share their corners
    fn glatt(&self, k: Kleid) -> Kleid {
        (GLATT, Muster::Farbe(bogen::farbe(k)))
    }

    /// is a wing's wall free for its roof
    fn bedeckt(&self, w: &plan::Wand, a: f32) -> f32 {
        plan::bedeckt(self.teile, self.i, w.ort(a, 0.3))
    }

    // ---- naves, choirs, aisles, transepts

    fn schiff(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let giebelform = matches!(t.dach, Dachform::Sattel);
        let mut frei = [true; 4];
        // (which gables rise over the roof: with a coping of stone, in brick towns in steps)
        let mut hebt = [false; 4];
        for n in 0..4 {
            let (s, w) = (self.f.r.seite(n), plan::wand(t, n));
            let hoch: Vec<f32> = (0..7).map(|k| self.bedeckt(&w, (k as f32 / 3.0 - 1.0) * 0.96 * s.a)).collect();
            frei[n] = hoch[3] < self.hoch - 0.4;
            let quer = if t.laengs { n & 1 == 1 } else { n & 1 == 0 };
            let ganz = hoch.iter().all(|h| *h > self.hoch - 0.1);
            let mut oben: Vec<[f32; 2]> = alloc::vec![[-s.a, self.hoch], [s.a, self.hoch]];
            if quer && giebelform {
                // (does the same roof go on behind it: the choir's five sides)
                let first = hoch[3] > t.first() - 0.35;
                if first {
                    frei[n] = false;
                    if ganz { continue; }
                }
                hebt[n] = !first && !self.fern && matches!(self.stil, Baustil::Gotisch | Baustil::Neugotisch | Baustil::Backsteingotisch) && (hoch[3] < t.first() - 1.5);
                oben = self.giebellinie(s.a, hebt[n] && self.stil == Baustil::Backsteingotisch);
                if hebt[n] {
                    for p in &mut oben[1..] { if self.stil != Baustil::Backsteingotisch { p[1] += 0.45; } }
                    if self.stil != Baustil::Backsteingotisch { oben[0][1] += 0.45; }
                }
            } else if t.dach == Dachform::Pult && n != 0 {
                oben = match n { 1 => alloc::vec![[-s.a, self.hoch], [s.a, t.first()]], 2 => alloc::vec![[-s.a, t.first()], [s.a, t.first()]], _ => alloc::vec![[-s.a, t.first()], [s.a, self.hoch]] };
                if n == 2 && hoch[3] > t.first() - 0.2 { continue; }
            } else if ganz {
                continue;
            }
            self.seite(bp, &s, n, &oben, quer);
            if hebt[n] {
                self.ortgang(bp, &s, &oben);
                if self.nah {
                    let y = oben.iter().map(|p| p[1]).fold(0.0, f32::max);
                    if self.stil == Baustil::Backsteingotisch { } else { bogen::spitze(bp, &Rahmen { o: s.p(0.0, 0.0, -0.2), ..s }, self.null() + y - 0.1, 1.25, self.krone(false), bogen::farbe(self.stein), bogen::farbe(self.stein), true); }
                }
            }
        }
        self.pfeiler(bp);
        let d = Dach { t, art: self.f.haus.art, r: self.f.r, traufe: self.null() + self.hoch, wand_hoch: self.hoch, hoch: t.dachhoch, stufe: self.f.stufe, knapp: self.f.knapp, wurf: self.f.wurf, wand: self.wand, fenster: Art::Kirche, farbe: self.f.stil.farbe, frei: core::array::from_fn(|n| frei[n] && !hebt[n]), giebel: [false; 4], zu: [false; 4] };
        d.bauen(bp);
        if self.nah {
            self.fallrohre(bp, &frei);
        }
    }

    /// the line a gable's wall ends at, from the left to the right
    fn giebellinie(&self, a: f32, stufen: bool) -> Vec<[f32; 2]> {
        let (y, h) = (self.hoch, self.t.dachhoch);
        if !stufen {
            return alloc::vec![[-a, y], [0.0, y + h], [a, y]];
        }
        let n = ((h / 1.5) as usize).clamp(3, 9);
        let je = a / (n as f32 + 0.5);
        let mut p = Vec::new();
        for i in 0..=n {
            let (x0, x1) = (-a + i as f32 * je, if i == n { 0.0 } else { -a + (i + 1) as f32 * je });
            let o = y + h * (1.0 - x1.abs() / a) + 0.55;
            p.push([x0, o]);
            p.push([if i == n { 0.5 * je } else { x1 }, o]);
        }
        for i in (0..n).rev() {
            let (o, x1) = (p[2 * i][1], a - i as f32 * je);
            p.push([x1 - je, o]);
            p.push([x1, o]);
        }
        p
    }

    /// a gable that rises over the roof: its back, slabs on its edge
    fn ortgang(&self, bp: &mut Bauplatz, s: &Rahmen, p: &[[f32; 2]]) {
        const TIEF: f32 = 0.46;
        let y0 = self.null();
        let (h, a) = (self.t.dachhoch, s.a);
        let dach = |x: f32| self.hoch + h * (1.0 - x.abs() / a) - 0.15;
        let (st, m) = self.wand;
        for w in p.windows(2) {
            let (u, v) = (w[0], w[1]);
            if (v[0] - u[0]).abs() < 1e-3 {
                // (a step's upright side)
                let d = if (v[1] > u[1]) == (v[0] <= 0.0) { -1.0 } else { 1.0 };
                let (lo, hi) = (u[1].min(v[1]), u[1].max(v[1]));
                bp.wand(st, m, &[s.p(u[0], y0 + lo, 0.0), s.p(u[0], y0 + lo, -TIEF), s.p(u[0], y0 + hi, -TIEF), s.p(u[0], y0 + hi, 0.0)], s.d(d, 0.0, 0.0), &[[0.0, lo + 60.0], [TIEF, lo + 60.0], [TIEF, hi + 60.0], [0.0, hi + 60.0]]);
                continue;
            }
            // (from behind; over the ridge in two)
            let x = if u[0] < 0.0 && v[0] > 0.0 { alloc::vec![u[0], 0.0, v[0]] } else { alloc::vec![u[0], v[0]] };
            for q in x.windows(2) {
                let o = |x: f32| u[1] + (v[1] - u[1]) * (x - u[0]) / (v[0] - u[0]);
                bp.wand(st, m, &[s.p(q[0], y0 + dach(q[0]), -TIEF), s.p(q[1], y0 + dach(q[1]), -TIEF), s.p(q[1], y0 + o(q[1]), -TIEF), s.p(q[0], y0 + o(q[0]), -TIEF)], s.d(0.0, 0.0, -1.0), &[[q[0], dach(q[0]) + 60.0], [q[1], dach(q[1]) + 60.0], [q[1], o(q[1]) + 60.0], [q[0], o(q[0]) + 60.0]]);
            }
            // ---- its slab
            let l = super::form::wurzel((v[0] - u[0]) * (v[0] - u[0]) + (v[1] - u[1]) * (v[1] - u[1]));
            let nn = [-(v[1] - u[1]) / l, (v[0] - u[0]) / l];
            let (d, vor) = (if self.nah { 0.11 } else { 0.04 }, 0.07);
            let e = |q: [f32; 2], o: f32, b: f32| s.p(q[0] + nn[0] * o, y0 + q[1] + nn[1] * o, b);
            let q = |a: f32| [[0.0, 0.0], [l, 0.0], [l, a], [0.0, a]];
            let (st, m) = self.stein;
            bp.wand(st, m, &[e(u, d, vor), e(v, d, vor), e(v, d, -TIEF - vor), e(u, d, -TIEF - vor)], s.d(nn[0], nn[1], 0.0), &q(TIEF + 2.0 * vor));
            bp.wand(st, m, &[e(u, -0.02, vor), e(v, -0.02, vor), e(v, d, vor), e(u, d, vor)], s.d(0.0, 0.0, 1.0), &q(d));
            bp.wand(st, m, &[e(u, -0.02, -TIEF - vor), e(v, -0.02, -TIEF - vor), e(v, d, -TIEF - vor), e(u, d, -TIEF - vor)], s.d(0.0, 0.0, -1.0), &q(d));
            if self.nah {
                bp.wand(st, m, &[e(u, -0.02, vor), e(v, -0.02, vor), e(v, -0.02, 0.0), e(u, -0.02, 0.0)], s.d(-nn[0], -nn[1], 0.0), &q(vor));
                for (c, g) in [(u, -1.0f32), (v, 1.0)] {
                    bp.wand(st, m, &[e(c, -0.02, vor), e(c, d, vor), e(c, d, -TIEF - vor), e(c, -0.02, -TIEF - vor)], s.d(g * nn[1], -g * nn[0], 0.0), &q(d));
                }
            }
        }
    }

    /// one of a wing's walls up to a line; `giebel`: it ends in one
    fn seite(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, oben: &[[f32; 2]], giebel: bool) {
        let fenster = plan::fenster(self.teile, self.i, n);
        let tuer = if n == 0 { plan::portal(self.teile, self.i) } else { None };
        self.wandfeld(bp, s, oben, &fenster);
        if self.fern {
            return;
        }
        if let Some(p) = &tuer {
            self.portal(bp, s, p);
        }
        if self.f.knapp {
            return;
        }
        self.sockel(bp, s, tuer.as_ref(), 0.62, 0.11);
        // ---- strips between the windows, the row of arches or the cornice under the eaves
        let t = self.t;
        let pult_hoch = t.dach == Dachform::Pult && n != 0;
        let frei = |a: f32| self.bedeckt(&plan::wand(t, n), a);
        let zahl = plan::felder(self.stil, 2.0 * s.a, self.hoch);
        let auf = self.hoch - if self.stil == Baustil::Barock { 0.62 } else { 0.34 };
        if matches!(self.stil, Baustil::Romanisch | Baustil::Barock) && !pult_hoch && self.hoch > 4.0 {
            let (b, vor) = if self.stil == Baustil::Barock { ((0.055 * self.hoch + 0.12).min(0.75), 0.11) } else { ((0.035 * self.hoch + 0.15).min(0.6), 0.09) };
            let raster: Vec<usize> = if giebel { alloc::vec![0, zahl] } else { (0..=zahl).collect() };
            for i in raster {
                let x = (-s.a + 2.0 * s.a * i as f32 / zahl as f32).max(-s.a + 0.5 * b).min(s.a - 0.5 * b);
                let ab = frei(x);
                if ab > auf - 1.0 {
                    continue;
                }
                let von = if ab > 0.3 { ab + 0.05 } else { 0.62 };
                let kleid = if self.stil == Baustil::Barock { self.stein } else { self.wand };
                bogen::lisene(bp, s, self.null(), [x - 0.5 * b, x + 0.5 * b], [von, auf], vor, kleid, false);
                if self.nah && self.stil == Baustil::Barock {
                    // (its foot, its head)
                    for (y, h, v) in [(von, 0.30, 0.05), (auf - 0.34, 0.12, 0.05), (auf - 0.16, 0.16, 0.09)] {
                        bogen::lisene(bp, s, self.null(), [x - 0.5 * b - v, x + 0.5 * b + v], [y, y + h], vor + v, self.glatt(self.stein), true);
                    }
                }
            }
            if self.nah && self.stil == Baustil::Romanisch && !giebel && frei(0.0) < auf - 1.5 {
                let je = 2.0 * s.a / zahl as f32;
                for i in 0..zahl {
                    let (a, e) = (-s.a + je * i as f32 + 0.5 * b, -s.a + je * (i + 1) as f32 - 0.5 * b);
                    if frei(0.5 * (a + e)) < auf - 1.0 {
                        bogen::rundbogenfries(bp, s, self.null(), [a, e], auf, 0.52, vor, self.wand);
                    }
                }
            }
        }
        if !pult_hoch && frei(0.0) < self.hoch - 0.5 {
            let y = self.null() + self.hoch;
            self.gesims(bp, s, y, giebel);
        }
        if giebel && self.nah && self.stil == Baustil::Backsteingotisch && t.dachhoch > 3.0 {
            self.blenden(bp, s);
        }
        if self.nah && !matches!(self.stil, Baustil::Barock | Baustil::Romanisch) && !matches!(t.fassade, Fassade::Backstein | Fassade::Klinker | Fassade::Beton) && !pult_hoch {
            self.ecken(bp, s, n, [0.6, self.hoch - 0.34]);
        }
    }

    /// white fields with pointed tops, sunk into a gable of brick
    fn blenden(&self, bp: &mut Bauplatz, s: &Rahmen) {
        let (h, a) = (self.t.dachhoch, s.a);
        let je = (0.16 * a + 0.45).min(1.5);
        let zahl = ((2.0 * a - 1.2) / je) as i32;
        let weiss: Kleid = (PUTZ, Muster::Meter(farben::WEISS));
        for i in 0..zahl {
            let x = (i as f32 - 0.5 * (zahl - 1) as f32) * je;
            let dach = self.hoch + h * (1.0 - (x.abs() + 0.5 * je) / a);
            let o = Oeffnung { x, halb: 0.30 * je, unten: self.hoch + 0.55, kaempfer: dach - 0.55 * je - 0.25, form: Form::Spitz(1.0) };
            if o.kaempfer < o.unten + 0.5 {
                continue;
            }
            bogen::fuellung(bp, s, self.null(), &o, 0.0, 0.020, weiss, false);
            bogen::gewaende(bp, s, self.null(), &o, &[[0.12, 0.0], [0.12, 0.05], [0.0, 0.05], [0.0, 0.020]], self.glatt(self.stein), false);
        }
    }

    /// a wall with its holes near by, in the middle distance with dark panes on it
    fn wandfeld(&self, bp: &mut Bauplatz, s: &Rahmen, oben: &[[f32; 2]], fenster: &[Oeffnung]) {
        let y = self.null();
        if !self.nah {
            bogen::wand(bp, s, y, self.wand, self.fuss, oben, &[], 0.0);
            if self.fern {
                return;
            }
            for o in fenster {
                // (the surround: a larger one of stone behind it)
                if !self.f.knapp {
                    bogen::fuellung(bp, s, y, o, if self.stil == Baustil::Barock { 0.22 } else { 0.18 }, 0.045, self.glatt(self.stein), false);
                }
                bogen::fuellung(bp, s, y, o, 0.0, 0.09, (GLATT, Muster::Farbe(farben::GLAS)), false);
            }
            return;
        }
        let stufen = self.gewaendeform();
        let mehr = stufen[0][0];
        let loecher: Vec<(Oeffnung, f32)> = fenster.iter().map(|o| (*o, mehr)).collect();
        bogen::wand(bp, s, y, self.wand, self.fuss, oben, &loecher, 0.0);
        for o in fenster {
            self.fenster(bp, s, o, stufen);
        }
    }

    /// how a window's surround steps back into the wall: (so much larger than its glass, before the wall)
    fn gewaendeform(&self) -> &'static [[f32; 2]] {
        match self.stil {
            Baustil::Romanisch => &[[0.30, 0.0], [0.30, 0.012], [0.17, 0.012], [0.17, -0.10], [0.0, -0.44]],
            Baustil::Gotisch => &[[0.32, 0.0], [0.32, 0.015], [0.21, 0.015], [0.17, -0.06], [0.13, -0.08], [0.13, -0.14], [0.0, -0.38]],
            Baustil::Backsteingotisch => &[[0.27, 0.0], [0.27, -0.12], [0.14, -0.12], [0.14, -0.24], [0.0, -0.24], [0.0, -0.36]],
            Baustil::Barock => &[[0.24, 0.0], [0.24, 0.05], [0.16, 0.05], [0.14, 0.085], [0.05, 0.085], [0.0, 0.04], [0.0, -0.26]],
            Baustil::Neugotisch => &[[0.26, 0.0], [0.26, 0.05], [0.14, 0.05], [0.10, -0.06], [0.0, -0.26]],
            Baustil::Nachkrieg => &[[0.10, 0.0], [0.10, 0.05], [0.0, 0.05], [0.0, -0.22]],
        }
    }

    fn fenster(&self, bp: &mut Bauplatz, s: &Rahmen, o: &Oeffnung, stufen: &[[f32; 2]]) {
        let y = self.null();
        let glas = stufen[stufen.len() - 1][1];
        // (dressed stone: cut-stone joints round the arch)
        bogen::gewaende(bp, s, y, o, stufen, self.stein, true);
        if o.form != Form::Kreis {
            bogen::sohle(bp, s, y, o, if self.stil == Baustil::Barock { 0.24 } else { 0.05 }, -glas, 0.10, self.stein);
        }
        let lichter = match o.form { Form::Kreis => 1, Form::Spitz(_) => if o.halb < 0.50 { 1 } else if o.halb < 1.15 { 2 } else if o.halb < 1.65 { 3 } else { 4 }, _ => 1 };
        let zelle = Zelle(6 + u8::from(self.w(1) < 0.55 || self.stil.spitz()), 4);
        bogen::scheibe(bp, s, y, o, glas, Bild::holz(zelle), lichter, true);
        match o.form {
            Form::Kreis => bogen::masswerk(bp, s, y, o, if o.halb > 1.6 { 12 } else { 8 }, glas, self.stein),
            Form::Spitz(_) if lichter > 1 => bogen::masswerk(bp, s, y, o, lichter, glas, self.stein),
            _ => {
                // ---- iron bars that hold the lead
                let eisen: Kleid = (GLATT, Muster::Farbe(farben::STAHL_DUNKEL));
                let zahl = ((o.kaempfer - o.unten) / 0.75) as usize + 1;
                for i in 1..=zahl {
                    let h = o.unten + (o.kaempfer - o.unten) * i as f32 / zahl as f32;
                    bogen::stabzug(bp, s, y, &[[o.x - o.halb, h], [o.x + o.halb, h]], 0.022, [glas, glas + 0.05], eisen);
                }
                if o.halb > 0.42 {
                    bogen::stabzug(bp, s, y, &[[o.x, o.unten], [o.x, o.scheitel()]], 0.026, [glas, glas + 0.06], eisen);
                }
            }
        }
        if self.stil == Baustil::Barock && o.form == Form::Rund {
            // (a keystone; a moulding over it that follows the arch at large ones)
            let (a, e) = (y + o.scheitel() - 0.04, y + o.scheitel() + 0.36);
            let g = self.glatt(self.stein);
            for (x, d) in [(-1.0f32, 0.15f32), (1.0, 0.15)] {
                bp.wand(g.0, g.1, &[s.p(o.x + x * 0.10, a, 0.0), s.p(o.x + x * 0.10, a, d), s.p(o.x + x * 0.15, e, d + 0.03), s.p(o.x + x * 0.15, e, 0.0)], s.d(x, -0.1, 0.0), &[[0.0; 2]; 4]);
            }
            bp.wand(g.0, g.1, &[s.p(o.x - 0.10, a, 0.15), s.p(o.x + 0.10, a, 0.15), s.p(o.x + 0.15, e, 0.18), s.p(o.x - 0.15, e, 0.18)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
            bp.wand(g.0, g.1, &[s.p(o.x - 0.15, e, 0.18), s.p(o.x + 0.15, e, 0.18), s.p(o.x + 0.15, e, 0.0), s.p(o.x - 0.15, e, 0.0)], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
        }
    }

    /// the foot of its walls: a course that stands out, its top falls outwards
    fn sockel(&self, bp: &mut Bauplatz, s: &Rahmen, tuer: Option<&Portal>, hoch: f32, vor: f32) {
        let kleid: Kleid = if !self.nah { self.glatt(self.stein) } else if self.stil == Baustil::Barock || self.t.fassade == Fassade::Backstein { (BRUCH, Muster::Meter(farben::STEIN)) } else { (QUADER, Muster::Meter(bogen::farbe(self.ecke))) };
        let teile: Vec<[f32; 2]> = match tuer {
            Some(p) => { let b = p.o.halb + 0.17 * p.stufen as f32 + 0.30; alloc::vec![[-s.a - vor, p.o.x - b], [p.o.x + b, s.a + vor]] }
            None => alloc::vec![[-s.a - vor, s.a + vor]],
        };
        for k in teile {
            if k[1] - k[0] > 0.1 {
                bogen::lisene(bp, s, self.null(), k, [self.fuss, hoch], vor, kleid, false);
                let g = self.stein;
                let y = self.null() + hoch;
                bp.wand(g.0, g.1, &[s.p(k[0], y, vor), s.p(k[1], y, vor), s.p(k[1].min(s.a), y + vor * 1.3, 0.0), s.p(k[0].max(-s.a), y + vor * 1.3, 0.0)], einheit(s.d(0.0, 0.6, 0.8)), &[[k[0], 0.0], [k[1], 0.0], [k[1], 0.2], [k[0], 0.2]]);
            }
        }
    }

    /// the cornice under the eaves of one wall
    fn gesims(&self, bp: &mut Bauplatz, s: &Rahmen, y: f32, giebel: bool) {
        // (under a gable a string course, elsewhere it carries the eaves: no farther out than the roof hangs over)
        let steil = 2.0 * self.t.dachhoch / if self.t.laengs { self.t.tief } else { self.t.breit };
        let o = if giebel { y + 0.05 } else { y - 0.10 - 0.22 * steil.min(1.6) };
        let p: &[[f32; 2]] = match (self.nah, self.stil) {
            (false, _) => &[[0.0, -0.26], [0.18, -0.10], [0.18, 0.0], [0.0, 0.04]],
            (_, Baustil::Barock) => &[[0.0, -0.56], [0.05, -0.54], [0.05, -0.40], [0.09, -0.36], [0.09, -0.22], [0.15, -0.17], [0.22, -0.13], [0.22, -0.03], [0.0, 0.03]],
            _ => &[[0.0, -0.30], [0.06, -0.26], [0.10, -0.17], [0.20, -0.12], [0.20, -0.02], [0.0, 0.04]],
        };
        let f = bogen::farbe(self.stein);
        self.f.profil(bp, s, [-s.a, s.a], o, p, f, true);
    }

    /// blocks at a wall's right corner, where no other wing hides it
    fn ecken(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, [von, bis]: [f32; 2]) {
        let t = self.t;
        let w = plan::wand(t, n);
        // (before this wall, and round its corner)
        let ab = plan::bedeckt(self.teile, self.i, w.ort(s.a - 0.15, 0.3)).max(plan::bedeckt(self.teile, self.i, w.ort(s.a + 0.3, -0.3)));
        let von = von.max(if ab > 0.3 { ab + 0.1 } else { 0.0 });
        if bis - von > 1.0 {
            bogen::eckquader(bp, s, self.null(), [von, bis], [0.62, 0.36], 0.42, self.ecke, self.f.wurf ^ n as u32);
        }
    }

    fn pfeiler(&self, bp: &mut Bauplatz) {
        if self.fern || self.f.knapp {
            return;
        }
        let y = self.null();
        for p in plan::pfeiler(self.teile, self.i) {
            let m = self.f.r.o;
            let o = [m[0] + p.ort.0 - self.t.x, 0.0, m[2] + p.ort.1 - self.t.z];
            let s = Rahmen { o, u: (p.hin.1, -p.hin.0), v: p.hin, a: p.halb, b: 0.0 };
            bogen::pfeiler(bp, &s, y, p.halb, p.vor, [self.fuss, p.hoch], p.stufen, self.wand, self.stein, self.nah);
            let Some(an) = p.bogen else { continue };
            // ---- over an aisle's roof an arch to the nave's wall; a pinnacle on its pier
            let weit = self.t.tief + 0.1;
            let k = 0.55 * p.halb;
            bogen::fiale(bp, s.p(0.0, y + p.hoch - 0.4, 0.5 * p.vor - 0.1), s.u, 0.62 * p.halb, [1.5, 3.4], self.stein, self.nah);
            bp.kasten(self.wand.0, self.wand.1, s.p(0.0, y, -0.55 * p.vor), s.u, s.v, [p.halb, 0.6 * p.vor], [0.5 * p.hoch, p.hoch], false);
            let n = if self.nah { 8 } else { 3 };
            let (a, e) = (p.hoch - 0.5, an);
            let ort = |t: f32, o: f32| { let b = -weit * t; let u = a - 1.7 + (e - a + 0.8) * sin(t * core::f32::consts::FRAC_PI_2); let g = a + 0.3 + (e - a) * t; s.p(0.0, 0.0, b).into_iter().enumerate().map(|(i, v)| if i == 1 { y + u + (g - u) * o } else { v }).collect::<Vec<f32>>() };
            let v3 = |v: Vec<f32>, q: f32| -> V { [v[0] + s.u.0 * q, v[1], v[2] + s.u.1 * q] };
            for i in 0..n {
                let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                let l = weit * (t1 - t0);
                for d in [-1.0f32, 1.0] {
                    bp.wand(self.wand.0, self.wand.1, &[v3(ort(t0, 0.0), d * k), v3(ort(t1, 0.0), d * k), v3(ort(t1, 1.0), d * k), v3(ort(t0, 1.0), d * k)], s.d(d, 0.0, 0.0), &[[weit * t0, 60.0], [weit * t0 + l, 60.0], [weit * t0 + l, 61.5], [weit * t0, 61.5]]);
                }
                bp.wand(self.stein.0, self.stein.1, &[v3(ort(t0, 1.0), -k - 0.05), v3(ort(t0, 1.0), k + 0.05), v3(ort(t1, 1.0), k + 0.05), v3(ort(t1, 1.0), -k - 0.05)], einheit(s.d(0.0, 1.0, 0.6)), &[[0.0, 0.0], [2.0 * k, 0.0], [2.0 * k, l], [0.0, l]]);
                bp.wand(self.stein.0, self.stein.1, &[v3(ort(t0, 0.0), -k), v3(ort(t0, 0.0), k), v3(ort(t1, 0.0), k), v3(ort(t1, 0.0), -k)], einheit(s.d(0.0, -1.0, 0.3)), &[[0.0, 0.0], [2.0 * k, 0.0], [2.0 * k, l], [0.0, l]]);
            }
        }
    }

    /// pipes down from the gutters, at the ends of the long walls
    fn fallrohre(&self, bp: &mut Bauplatz, frei: &[bool; 4]) {
        let t = self.t;
        for n in 0..4 {
            let laengs = if t.laengs { n & 1 == 0 } else { n & 1 == 1 };
            if !laengs || !frei[n] || t.dach == Dachform::Pult && n != 0 {
                continue;
            }
            let (s, w) = (self.f.r.seite(n), plan::wand(t, n));
            for d in [-1.0f32, 1.0] {
                let x = d * (s.a - 0.72);
                let ab = self.bedeckt(&w, x);
                if ab > self.hoch - 1.5 {
                    continue;
                }
                // (below the roof's edge, that hangs lower the steeper it is)
                let kante = self.hoch - 0.46 * 2.0 * t.dachhoch / if t.laengs { t.tief } else { t.breit } - 0.10;
                let (u, o) = (self.null() + if ab > 0.3 { ab } else { self.fuss + 0.2 }, self.null() + kante - 0.38);
                bp.rohr(GLATT, farben::ZINK, s.p(x, u, 0.20), s.p(x, o, 0.20), [0.055, 0.055], 7);
                bp.rohr(GLATT, farben::ZINK, s.p(x, o, 0.20), s.p(x, o + 0.36, 0.44), [0.055, 0.075], 7);
                let mut y = u + 0.8;
                while y < o {
                    bp.rohr(GLATT, farben::STAHL, s.p(x, y, 0.20), s.p(x, y + 0.04, 0.20), [0.075, 0.075], 7);
                    y += 2.0;
                }
            }
        }
    }

    // ---- doors

    fn portal(&self, bp: &mut Bauplatz, s: &Rahmen, p: &Portal) {
        let (y, o) = (self.null(), &p.o);
        if !self.nah {
            bogen::fuellung(bp, s, y, o, 0.0, 0.06, (GLATT, Muster::Farbe(farben::TUER_BRAUN)), false);
            if p.stufen > 0 && !self.f.knapp {
                bogen::gewaende(bp, s, y, o, &[[0.45, 0.0], [0.45, p.vor * 0.7], [0.0, 0.07]], self.glatt(self.stein), false);
            }
            return;
        }
        const JE: f32 = 0.17;
        let n = p.stufen;
        // ---- the leaves up to the springing, over them a stone or panes
        let k = [o.x - o.halb, o.x + o.halb];
        self.f.bild(bp, s, k, [y, y + o.kaempfer], 0.03, Bild::Tafel(T_KIRCHTUER));
        let kopf = Oeffnung { unten: o.kaempfer, ..*o };
        if o.stich() > 0.05 {
            bogen::fuellung(bp, s, y, &kopf, 0.0, 0.05, self.stein, true);
            self.f.leiste(bp, s, k, [y + o.kaempfer - 0.10, y + o.kaempfer + 0.12], 0.12, bogen::farbe(self.stein));
            // (a round field in it, a cross)
            let r = 0.42 * o.stich();
            if r > 0.25 {
                let q = Oeffnung { x: o.x, halb: r, unten: 0.0, kaempfer: o.kaempfer + 0.12 + 1.05 * r, form: Form::Kreis };
                bogen::gewaende(bp, s, y, &q, &[[0.05, 0.05], [0.05, 0.12], [0.0, 0.12], [-0.05, 0.055]], self.stein, true);
                for (a, b) in [([0.11 * r, 0.62 * r], 0.0f32), ([0.42 * r, 0.11 * r], 0.14 * r)] {
                    self.f.leiste(bp, s, [o.x - a[0], o.x + a[0]], [y + q.kaempfer + b - a[1], y + q.kaempfer + b + a[1]], 0.10, farben::GOLD);
                }
            }
        }
        if n == 0 {
            // (a slab over it on two posts)
            self.f.leiste(bp, s, [k[0] - 0.8, k[1] + 0.8], [y + o.kaempfer + 0.15, y + o.kaempfer + 0.33], 2.2, farben::BETON);
            for x in [k[0] - 0.65, k[1] + 0.65] {
                bp.rohr(GLATT, farben::STAHL_DUNKEL, s.p(x, y - 0.1, 2.0), s.p(x, y + o.kaempfer + 0.15, 2.0), [0.05, 0.05], 8);
            }
        } else {
            let mut stufen: Vec<[f32; 2]> = alloc::vec![[JE * n as f32, p.vor]];
            for i in 0..n {
                let (m, t) = (JE * (n - i) as f32, p.vor - (p.vor - 0.05) * (i + 1) as f32 / n as f32);
                stufen.push([m, t]);
                stufen.push([m - JE, t]);
            }
            bogen::gewaende(bp, s, y, o, &stufen, self.stein, true);
            // ---- the block it is cut into: its face with the hole, its sides, its top
            let mehr = JE * n as f32;
            let b = o.halb + mehr + 0.28;
            let r = Oeffnung { halb: o.halb + mehr, kaempfer: o.kaempfer, ..*o };
            let oben = r.scheitel() + 0.30;
            let block = if self.stil == Baustil::Barock { self.stein } else if self.stil == Baustil::Backsteingotisch { self.wand } else { self.ecke };
            let linie = if p.giebel { alloc::vec![[o.x - b, o.kaempfer + 0.5], [o.x, o.kaempfer + 0.5 + 1.87 * b], [o.x + b, o.kaempfer + 0.5]] } else { alloc::vec![[o.x - b, oben], [o.x + b, oben]] };
            bogen::wand(bp, s, y, block, self.fuss, &linie, &[(*o, mehr)], p.vor);
            let e = |x: f32, h: f32, t: f32| s.p(x, y + h, t);
            for (x, d) in [(o.x - b, -1.0f32), (o.x + b, 1.0)] {
                let h = linie[0][1];
                bp.wand(block.0, block.1, &[e(x, self.fuss, 0.0), e(x, self.fuss, p.vor), e(x, h, p.vor), e(x, h, 0.0)], s.d(d, 0.0, 0.0), &[[0.0, self.fuss + 60.0], [p.vor, self.fuss + 60.0], [p.vor, h + 60.0], [0.0, h + 60.0]]);
            }
            let f = bogen::farbe(self.stein);
            if p.giebel {
                // (slabs up its slopes, a flower of stone on its tip)
                for w in linie.windows(2) {
                    let (u, v) = (w[0], w[1]);
                    let l = super::form::wurzel((v[0] - u[0]) * (v[0] - u[0]) + (v[1] - u[1]) * (v[1] - u[1]));
                    let nn = [-(v[1] - u[1]) / l, (v[0] - u[0]) / l];
                    let q = |c: [f32; 2], o: f32, b: f32| s.p(c[0] + nn[0] * o, y + c[1] + nn[1] * o, b);
                    let z = |a: f32| [[0.0, 0.0], [l, 0.0], [l, a], [0.0, a]];
                    let (st, m) = self.stein;
                    bp.wand(st, m, &[q(u, 0.12, p.vor + 0.08), q(v, 0.12, p.vor + 0.08), q(v, 0.12, 0.0), q(u, 0.12, 0.0)], s.d(nn[0], nn[1], 0.0), &z(p.vor));
                    bp.wand(st, m, &[q(u, 0.0, p.vor + 0.08), q(v, 0.0, p.vor + 0.08), q(v, 0.12, p.vor + 0.08), q(u, 0.12, p.vor + 0.08)], s.d(0.0, 0.0, 1.0), &z(0.12));
                    bp.wand(st, m, &[q(u, 0.0, p.vor + 0.08), q(v, 0.0, p.vor + 0.08), q(v, 0.0, p.vor), q(u, 0.0, p.vor)], s.d(-nn[0], -nn[1], 0.0), &z(0.08));
                }
                let t = s.p(o.x, y + linie[1][1], 0.5 * p.vor);
                bp.dreh(GLATT, f, t, &[[0.05, -0.1], [0.07, 0.18], [0.19, 0.28], [0.12, 0.40], [0.16, 0.50], [0.0, 0.68]], 8);
                // (a small ring in the gable)
                let r = 0.20 * b;
                bogen::gewaende(bp, s, y, &Oeffnung { x: o.x, halb: r, unten: 0.0, kaempfer: o.scheitel() + mehr + 1.5 * r + 0.12, form: Form::Kreis }, &[[0.07, p.vor], [0.07, p.vor + 0.05], [0.0, p.vor + 0.05], [-0.05, p.vor]], self.glatt(self.stein), true);
            } else {
                let q = Rahmen { o: s.p(0.0, 0.0, p.vor), ..*s };
                self.f.profil(bp, &q, [o.x - b - 0.05, o.x + b + 0.05], y + oben, &[[0.0, -0.22], [0.05, -0.18], [0.08, -0.08], [0.15, -0.04], [0.15, 0.06], [0.0, 0.10]], f, true);
                bp.wand(self.stein.0, self.stein.1, &[e(o.x - b - 0.05, oben + 0.05, p.vor + 0.15), e(o.x + b + 0.05, oben + 0.05, p.vor + 0.15), e(o.x + b + 0.05, oben + 0.32, 0.0), e(o.x - b - 0.05, oben + 0.32, 0.0)], einheit(s.d(0.0, 1.0, 0.35)), &[[0.0, 0.0], [2.0 * b, 0.0], [2.0 * b, p.vor], [0.0, p.vor]]);
            }
            // ---- a thin column in each of its corners
            if self.stil != Baustil::Barock {
                for i in 1..n {
                    let (m, t) = (JE * (n - i) as f32 - 0.075, p.vor - (p.vor - 0.05) * i as f32 / n as f32 + 0.075);
                    for d in [-1.0f32, 1.0] {
                        let x = o.x + d * (o.halb + m + 0.075);
                        let a = |h: f32| s.p(x - d * 0.075, y + h, t);
                        bp.rohr(GLATT, f, a(0.32), a(o.kaempfer - 0.24), [0.055, 0.055], 8);
                        bp.dreh(GLATT, f, a(0.0), &[[0.10, 0.0], [0.10, 0.16], [0.075, 0.24], [0.085, 0.30], [0.055, 0.34]], 8);
                        bp.dreh(GLATT, f, a(o.kaempfer - 0.28), &[[0.055, 0.0], [0.075, 0.04], [0.06, 0.07], [0.11, 0.22], [0.11, 0.30]], 8);
                    }
                }
            }
        }
        self.stufen(bp, s, o, p.vor);
    }

    /// steps before a door down to the ground
    fn stufen(&self, bp: &mut Bauplatz, s: &Rahmen, o: &Oeffnung, vor: f32) {
        let unter = (-self.fuss - 0.45).clamp(0.0, 1.8);
        let zahl = (unter / 0.16 + 0.6) as i32;
        for i in 0..zahl {
            let (h, v) = (self.null() - 0.01 - 0.16 * i as f32, vor + 0.65 + 0.32 * i as f32);
            let b = o.halb + 0.5 + 0.32 * i as f32;
            let (x, y) = ([o.x - b, o.x + b], [if i + 1 == zahl { h - 0.6 } else { h - 0.16 }, h]);
            let (st, m) = self.stein;
            let q = |a: f32, c: f32| [[0.0, 0.0], [a, 0.0], [a, c], [0.0, c]];
            bp.wand(st, m, &[s.p(x[0], y[0], v), s.p(x[1], y[0], v), s.p(x[1], y[1], v), s.p(x[0], y[1], v)], s.d(0.0, 0.0, 1.0), &q(2.0 * b, y[1] - y[0]));
            bp.wand(st, m, &[s.p(x[0], y[1], v), s.p(x[1], y[1], v), s.p(x[1], y[1], 0.0), s.p(x[0], y[1], 0.0)], [0.0, 1.0, 0.0], &q(2.0 * b, v));
            for (x, d) in [(x[0], -1.0f32), (x[1], 1.0)] {
                bp.wand(st, m, &[s.p(x, y[0], 0.0), s.p(x, y[0], v), s.p(x, y[1], v), s.p(x, y[1], 0.0)], s.d(d, 0.0, 0.0), &q(v, y[1] - y[0]));
            }
        }
    }

    // ---- round ones

    fn rund(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let n = plan::seiten(self.stil);
        let r = &self.f.r;
        let a = r.a.min(r.b);
        let ecken = bogen::vieleck(a, n);
        let y = self.null();
        let glatt = n > 8;
        let bedeckt: Vec<f32> = (0..n).map(|k| self.bedeckt(&plan::rundwand(t, k, n), 0.0)).collect();
        for k in 0..n {
            if bedeckt[k] > self.hoch - 0.05 {
                continue;
            }
            let s = bogen::seite(r, &ecken, k);
            let tuer = (k == 0 && t.hat(merkmal::TUER)).then(|| { let h = (0.72 * s.a).clamp(0.55, 1.0); Portal { o: Oeffnung { x: 0.0, halb: h, unten: 0.0, kaempfer: 2.15, form: if self.stil.spitz() { Form::Spitz(1.0) } else { Form::Rund } }, vor: 0.30, stufen: 1, giebel: false } });
            let fenster: Vec<Oeffnung> = if t.hat(merkmal::FENSTERLOS) { Vec::new() } else { plan::rundfenster(self.teile, self.i, k).into_iter().collect() };
            self.wandfeld(bp, &s, &[[-s.a, self.hoch], [s.a, self.hoch]], &fenster);
            if self.fern {
                continue;
            }
            if let Some(p) = &tuer {
                self.portal(bp, &s, p);
            }
        }
        let da = |k: usize| bedeckt[k] < self.hoch - 0.5;
        if !self.fern && !self.f.knapp {
            // ---- its foot, its cornice, all round
            let unten = |k: usize| bedeckt[k] < 0.5 && !(k == 0 && t.hat(merkmal::TUER));
            bogen::umlauf(bp, r, &ecken, y, &[[0.11, self.fuss], [0.11, 0.62], [0.0, 0.76]], if self.nah { (QUADER, Muster::Meter(bogen::farbe(self.ecke))) } else { self.glatt(self.stein) }, &unten);
            let p = &gesims_rund(if t.dach == Dachform::Kuppel { 0.0 } else { t.dachhoch / a }, self.nah);
            bogen::umlauf(bp, r, &ecken, y + self.hoch, p, self.glatt(self.stein), &da);
            if self.nah && self.stil == Baustil::Romanisch {
                for k in (0..n).filter(|k| da(*k)) {
                    let s = bogen::seite(r, &ecken, k);
                    bogen::rundbogenfries(bp, &s, y, [-s.a, s.a], self.hoch - 0.40, 0.5, 0.07, self.wand);
                    if k % 4 == 1 {
                        bogen::lisene(bp, &s, y, [-0.16, 0.16], [0.7, self.hoch - 0.40], 0.10, self.wand, false);
                    }
                }
            }
            if self.nah && self.stil == Baustil::Barock {
                for k in (0..n).filter(|k| k % 2 == 1 && da(*k)) {
                    let s = bogen::seite(r, &ecken, k);
                    let b = (0.45 * s.a).min(0.32);
                    bogen::lisene(bp, &s, y, [-b, b], [0.7, self.hoch - 0.40], 0.09, self.stein, false);
                    bogen::lisene(bp, &s, y, [-b - 0.06, b + 0.06], [self.hoch - 0.72, self.hoch - 0.46], 0.15, self.glatt(self.stein), true);
                }
            }
        }
        self.pfeiler(bp);
        // ---- its roof
        let (yt, h) = (y + self.hoch, t.dachhoch);
        let ue = if self.fern { 0.2 } else { 0.32 };
        if t.dach == Dachform::Kuppel {
            let kupfer = self.kupfer();
            let mut p: Vec<[f32; 2]> = alloc::vec![[a + ue, -0.10], [a + ue, 0.0], [a + 0.05, 0.12]];
            let teile = if self.nah { 9 } else { 5 };
            p.extend((0..=teile).map(|i| { let w = i as f32 * core::f32::consts::FRAC_PI_2 / teile as f32; [a * 1.02 * cos(w).max(0.0), 0.12 + (h - 0.12) * sin(w)] }));
            // (it ends at its lantern)
            let laterne = h > 2.4;
            let l = 0.17 * a;
            if laterne {
                p.retain(|q| q[0] > l || q[1] < 0.2);
                p.push([l, h * 0.985]);
            }
            bp.drehen(kupfer.0, kupfer.1, r.p(0.0, yt, 0.0), &p, if self.nah { 32 } else { 14 });
            if laterne && !self.fern {
                self.laterne(bp, r, yt + 0.97 * h, l, 2.3 * l, kupfer);
                bogen::spitze(bp, r, yt + 0.97 * h + 4.4 * l, 1.5, self.krone(false), farben::GOLD, farben::STAHL_DUNKEL, self.nah);
            } else if !self.fern {
                bogen::spitze(bp, r, yt + h, 1.3, self.krone(false), farben::GOLD, farben::STAHL_DUNKEL, self.nah);
            }
            return;
        }
        let k = if h > 0.05 { (a + ue) / a } else { 1.0 };
        let steigt = h / a;
        let spitze = r.p(0.0, yt + h, 0.0);
        if glatt {
            bp.drehen(self.dach.0, self.dach.1, r.p(0.0, yt, 0.0), &[[a + ue, -ue * steigt], [0.0, h]], if self.nah { 24 } else { 12 });
        } else {
            for i in 0..n {
                let (p, q) = (ecken[i], ecken[(i + 1) % n]);
                // (inside of the choir its box has the roof)
                if bedeckt[i] > self.hoch + 0.4 {
                    continue;
                }
                let e = |c: [f32; 2]| r.p(c[0] * k, yt - ue * steigt, c[1] * k);
                bogen::dachflaeche(bp, &[e(p), e(q), spitze], self.dach);
                if self.nah {
                    bp.rohr(GLATT, bogen::farbe(self.dach), e(p), spitze, [0.10, 0.10], 5);
                }
            }
        }
        if self.nah {
            // (the gutter)
            for i in (0..n).filter(|i| da(*i)) {
                let (p, q) = (ecken[i], ecken[(i + 1) % n]);
                let e = |c: [f32; 2]| r.p(c[0] * (k + 0.012), yt - ue * steigt - 0.05, c[1] * (k + 0.012));
                bp.rohr(GLATT, farben::ZINK, e(p), e(q), [0.075, 0.075], 6);
                bp.wand(GLATT, Muster::Farbe(farben::HOLZ_DUNKEL), &[r.p(p[0] * k, yt - ue * steigt - 0.02, p[1] * k), r.p(q[0] * k, yt - ue * steigt - 0.02, q[1] * k), r.p(q[0], yt - 0.06, q[1]), r.p(p[0], yt - 0.06, p[1])], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
            }
        }
        if plan::teil(self.teile, self.i) == Teil::Rundbau && !self.fern {
            bogen::spitze(bp, r, yt + h - 0.1, 1.6, self.krone(false), farben::GOLD, farben::STAHL_DUNKEL, self.nah);
        }
    }

    /// copper with its seams: green, brown, or slates if its roof is of them
    fn kupfer(&self) -> Kleid {
        let k = self.dach.0;
        let f = match self.t.dachfarbe & 15 { 8.. => bogen::farbe(self.dach), _ if self.w(7) < 0.70 => farben::KUPFER, _ => farben::BRONZE };
        if k == GLATT { (GLATT, Muster::Farbe(f)) } else { (if self.t.dachfarbe & 15 >= 8 && self.t.dachfarbe & 15 < 12 { stoffe::SCHIEFER } else { FALZ }, Muster::Meter(f)) }
    }

    /// posts in a ring, dark between them, a small onion on them
    fn laterne(&self, bp: &mut Bauplatz, r: &Rahmen, y: f32, a: f32, h: f32, kupfer: Kleid) {
        let o = r.p(0.0, y, 0.0);
        let f = bogen::farbe(self.stein);
        bp.dreh(GLATT, f, o, &[[1.18 * a, -0.05], [1.18 * a, 0.10 * h], [a, 0.14 * h]], 16);
        bp.dreh(GLATT, farben::STAHL_DUNKEL, o, &[[0.62 * a, 0.10 * h], [0.62 * a, 0.86 * h]], 8);
        let n = if self.nah { 8 } else { 4 };
        for i in 0..n {
            let w = i as f32 * core::f32::consts::TAU / n as f32;
            let (c, s) = (0.90 * a * cos(w), 0.90 * a * sin(w));
            bp.rohr(GLATT, f, [o[0] + c, y + 0.10 * h, o[2] + s], [o[0] + c, y + 0.86 * h, o[2] + s], [0.13 * a, 0.12 * a], if self.nah { 7 } else { 3 });
        }
        bp.dreh(GLATT, f, o, &[[1.02 * a, 0.78 * h], [1.02 * a, 0.86 * h], [1.30 * a, 0.92 * h], [1.30 * a, 0.97 * h]], 16);
        let p = [[1.28, 0.0], [1.02, 0.22], [1.16, 0.45], [1.10, 0.72], [0.62, 1.05], [0.24, 1.30], [0.10, 1.62], [0.0, 2.05]].map(|q| [q[0] * a, 0.97 * h + q[1] * a]);
        bp.drehen(kupfer.0, kupfer.1, o, &p, if self.nah { 16 } else { 8 });
    }

    // ---- towers

    fn turm(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let r = &self.f.r;
        let y = self.null();
        if self.stil == Baustil::Nachkrieg {
            return self.glockenturm(bp);
        }
        let gurte = plan::gurte(t);
        let ecken = [[-r.a, r.b], [r.a, r.b], [r.a, -r.b], [-r.a, -r.b]];
        let mut frei = [0.0f32; 4];
        let sattel = plan::helm(t) == Helm::Sattel;
        for n in 0..4 {
            let (s, w) = (r.seite(n), plan::wand(t, n));
            let hoch: Vec<f32> = (0..5).map(|k| self.bedeckt(&w, (0.5 * k as f32 - 1.0) * 0.96 * s.a)).collect();
            frei[n] = hoch.iter().fold(f32::MAX, |a, b| a.min(*b));
            let oben = alloc::vec![[-s.a, self.hoch], [s.a, self.hoch]];
            self.turmseite(bp, &s, n, &oben, &gurte, hoch.iter().fold(0.0f32, |a, b| a.max(*b)));
        }
        if !self.fern && !self.f.knapp {
            // ---- cornices all round (the frame's sides: 0 the front, 1, 2 behind, 3)
            let seite = |i: usize| [0usize, 1, 2, 3][i];
            let g: &[[f32; 2]] = if self.nah { &[[0.0, -0.16], [0.05, -0.14], [0.08, -0.05], [0.14, 0.0], [0.14, 0.07], [0.0, 0.20]] } else { &[[0.0, -0.14], [0.12, 0.0], [0.12, 0.08], [0.0, 0.16]] };
            let kleid = if self.nah && matches!(self.stein.0, WERKSTEIN | ZIEGEL) { self.stein } else { self.glatt(self.stein) };
            for h in &gurte {
                bogen::umlauf(bp, r, &ecken, y + h, g, kleid, &|i| frei[seite(i)] < h - 0.3);
            }
            let k = gesims(self.stil, self.nah);
            bogen::umlauf(bp, r, &ecken, y + self.hoch, k, kleid, &|_| true);
            let fuss: Kleid = if self.nah { if matches!(t.fassade, Fassade::Backstein | Fassade::Putz) { (BRUCH, Muster::Meter(farben::STEIN)) } else { (QUADER, Muster::Meter(bogen::farbe(self.ecke))) } } else { self.glatt(self.stein) };
            let tuer = plan::portal(self.teile, self.i);
            bogen::umlauf(bp, r, &ecken, y, &[[0.14, self.fuss], [0.14, 0.95], [0.0, 1.14]], fuss, &|i| frei[seite(i)] < 0.5 && !(seite(i) == 0 && tuer.is_some()));
            if let (Some(p), true) = (&tuer, frei[0] < 0.5) {
                self.sockel(bp, &r.seite(0), Some(p), 0.95, 0.14);
            }
        }
        self.pfeiler(bp);
        let linie = dachlinie(plan::helm(t), r.a, t.dachhoch, self.fern || self.f.knapp);
        let yt = y + self.hoch;
        match plan::helm(t) {
            Helm::Achteck => self.achteck(bp, yt, &linie, t.dachhoch),
            Helm::Haube => self.haube(bp, yt, r.a, t.dachhoch),
            Helm::Sattel => self.satteldach(bp),
            Helm::Flach => {}
            Helm::Zelt => {
                let h = t.dachhoch;
                let e = |i: usize, q: [f32; 2]| { let c = ecken[i & 3]; r.p(c[0] * q[0] / r.a, yt + q[1], c[1] * q[0] / r.a) };
                let s = r.p(0.0, yt + h, 0.0);
                for i in 0..4 {
                    for q in linie.windows(2).take(linie.len() - 2) {
                        bogen::dachflaeche(bp, &[e(i, q[0]), e(i + 1, q[0]), e(i + 1, q[1]), e(i, q[1])], self.dach);
                        if self.nah {
                            bp.rohr(GLATT, bogen::farbe(self.dach), e(i, q[0]), e(i, q[1]), [0.11, 0.11], 6);
                        }
                    }
                    let u = linie[linie.len() - 2];
                    bogen::dachflaeche(bp, &[e(i, u), e(i + 1, u), s], self.dach);
                    if self.nah {
                        bp.rohr(GLATT, bogen::farbe(self.dach), e(i, u), s, [0.11, 0.08], 6);
                    }
                }
                self.unter_dach(bp, linie[0][0], yt + linie[0][1]);
                // (its little windows lie on it: how far out it is at a share of its height)
                let u = linie[linie.len() - 2];
                self.gauben(bp, yt, &|t| u[0] * (1.0 - t) * h / (h - u[1]), h);
            }
        }
        if !self.fern && !sattel && plan::helm(t) != Helm::Haube && plan::helm(t) != Helm::Flach {
            let g = (0.06 * t.dachhoch + 1.0).min(2.6);
            bogen::spitze(bp, r, yt + t.dachhoch - 0.15, g, self.krone(self.w(3) < 0.5), farben::GOLD, farben::STAHL_DUNKEL, self.nah);
        }
    }

    /// the eaves of a pyramid from below, their gutter
    fn unter_dach(&self, bp: &mut Bauplatz, a: f32, y: f32) {
        if !self.nah {
            return;
        }
        let r = Rahmen { a, b: a, ..self.f.r };
        for n in 0..4 {
            let s = r.seite(n);
            let e = a - self.f.r.a + 0.05;
            bp.rohr(GLATT, farben::ZINK, s.p(-s.a, y - 0.04, 0.06), s.p(s.a, y - 0.04, 0.06), [0.075, 0.075], 6);
            bp.wand(BRETT, Muster::Meter(farben::HOLZ_DUNKEL), &[s.p(-s.a, y - 0.01, 0.0), s.p(s.a, y - 0.01, 0.0), s.p(s.a - e, y - 0.01, -e), s.p(-s.a + e, y - 0.01, -e)], [0.0, -1.0, 0.0], &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a - e, e], [e, e]]);
        }
    }

    /// one side of a tower
    fn turmseite(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, oben: &[[f32; 2]], gurte: &[f32], ueber: f32) {
        let t = self.t;
        let y = self.null();
        let z = plan::turm(self.teile, self.i, n);
        let tuer = if n == 0 { plan::portal(self.teile, self.i) } else { None };
        // (all of it hidden: a wing that is higher)
        if !self.nah {
            bogen::wand(bp, s, y, self.wand, self.fuss, oben, &[], 0.0);
            if self.fern {
                return;
            }
            for o in z.glocken.iter().chain(&z.fenster) {
                if !self.f.knapp {
                    bogen::fuellung(bp, s, y, o, 0.15, 0.045, self.glatt(self.stein), false);
                }
                bogen::fuellung(bp, s, y, o, 0.0, 0.09, (GLATT, Muster::Farbe(farben::STAHL_DUNKEL)), false);
            }
            if let Some(p) = &tuer {
                self.portal(bp, s, p);
            }
            if let Some([m, r]) = z.uhr {
                self.uhr(bp, s, m, r, n);
            }
            return;
        }
        let form = self.gewaendeform();
        // (round ones that share a column stand closer than their surrounds are broad)
        let gekuppelt = self.stil == Baustil::Romanisch && z.glocken.len() > 1;
        let schall: &[[f32; 2]] = if gekuppelt { &[[0.05, 0.0], [0.05, -0.08], [0.0, -0.08], [0.0, -0.50]] } else { form };
        let schmal: &[[f32; 2]] = &[[0.13, 0.0], [0.13, 0.02], [0.10, 0.02], [0.0, -0.34]];
        let loecher: Vec<(Oeffnung, f32)> = z.glocken.iter().map(|o| (*o, schall[0][0])).chain(z.fenster.iter().map(|o| (*o, schmal[0][0]))).collect();
        bogen::wand(bp, s, y, self.wand, self.fuss, oben, &loecher, 0.0);
        for o in &z.glocken {
            let tief = schall[schall.len() - 1][1];
            bogen::gewaende(bp, s, y, o, schall, self.stein, true);
            bogen::sohle(bp, s, y, o, if gekuppelt { 0.02 } else { 0.05 }, -tief, 0.09, self.stein);
            self.schallbretter(bp, s, o, tief);
            if matches!(o.form, Form::Spitz(_)) && o.halb > 0.62 {
                bogen::masswerk(bp, s, y, o, 2, tief + 0.10, self.stein);
            }
        }
        if gekuppelt {
            for w in z.glocken.windows(2).filter(|w| w[1].x - w[0].x < 2.0 * w[0].halb + 0.4) {
                // (the column between two: base, shaft, a cube for a capital)
                let (x, o) = (0.5 * (w[0].x + w[1].x), &w[0]);
                let f = bogen::farbe(self.stein);
                let c = |h: f32| s.p(x, y + h, -0.16);
                bp.dreh(GLATT, f, c(o.unten), &[[0.15, 0.0], [0.15, 0.08], [0.10, 0.16]], 10);
                bp.rohr(GLATT, f, c(o.unten + 0.14), c(o.kaempfer - 0.26), [0.085, 0.078], 10);
                bp.dreh(GLATT, f, c(o.kaempfer - 0.30), &[[0.08, 0.0], [0.10, 0.05], [0.16, 0.20], [0.17, 0.30]], 10);
            }
            // (a great arch round each pair)
            let paare: Vec<&[Oeffnung]> = if z.glocken.len() == 4 { z.glocken.chunks(2).collect() } else { alloc::vec![&z.glocken[..]] };
            for p in paare {
                let (a, e) = (p[0].x - p[0].halb, p[p.len() - 1].x + p[0].halb);
                let g = Oeffnung { x: 0.5 * (a + e), halb: 0.5 * (e - a) + 0.05, unten: p[0].unten, kaempfer: p[0].kaempfer - 0.05, form: Form::Rund };
                if g.scheitel() + 0.3 < self.hoch - 0.6 {
                    bogen::gewaende(bp, s, y, &g, &[[0.24, 0.0], [0.24, 0.07], [0.06, 0.07], [0.06, 0.0]], self.stein, true);
                }
            }
        }
        for o in &z.fenster {
            bogen::gewaende(bp, s, y, o, schmal, self.stein, true);
            bogen::sohle(bp, s, y, o, 0.03, 0.34, 0.06, self.stein);
            bogen::fuellung(bp, s, y, o, 0.0, -0.34, (GLATT, Muster::Farbe(farben::GLAS)), true);
        }
        if let Some(p) = &tuer {
            self.portal(bp, s, p);
        }
        if let Some([m, r]) = z.uhr {
            self.uhr(bp, s, m, r, n);
        }
        // ---- strips, arches, white fields, blocks: what fills its storeys
        let mut von = if ueber > 0.5 { ueber + 0.1 } else { 1.15 };
        let raender: Vec<f32> = gurte.iter().copied().chain([self.hoch - 0.30]).collect();
        for (g, &bis) in raender.iter().enumerate() {
            if bis - von < 1.0 {
                continue;
            }
            let b = (0.095 * t.breit).clamp(0.34, 0.85);
            match self.stil {
                Baustil::Romanisch => {
                    let v = 0.09;
                    for x in [-s.a + 0.5 * b, s.a - 0.5 * b] {
                        bogen::lisene(bp, s, y, [x - 0.5 * b, x + 0.5 * b], [von, bis - 0.12], v, self.wand, false);
                    }
                    bogen::rundbogenfries(bp, s, y, [-s.a + b, s.a - b], bis - 0.14, 0.55, v, self.wand);
                }
                Baustil::Barock => {
                    for x in [-s.a + 0.5 * b, s.a - 0.5 * b] {
                        bogen::lisene(bp, s, y, [x - 0.5 * b, x + 0.5 * b], [von, bis - 0.12], 0.09, self.stein, false);
                        for (h, d, v) in [(von, 0.34, 0.05), (bis - 0.52, 0.10, 0.04), (bis - 0.34, 0.20, 0.08)] {
                            bogen::lisene(bp, s, y, [(x - 0.5 * b - v).max(-s.a), (x + 0.5 * b + v).min(s.a)], [h, h + d], 0.09 + v, self.glatt(self.stein), true);
                        }
                    }
                }
                Baustil::Backsteingotisch => {
                    // (where nothing else is: a row of white niches)
                    let belegt = z.glocken.iter().any(|o| o.unten < bis && o.scheitel() > von) || z.uhr.is_some_and(|u| u[0] + u[1] > von && u[0] - u[1] < bis) || g == 0 && tuer.is_some();
                    let zahl = ((2.0 * s.a - 1.0) / 1.25) as i32;
                    for i in 0..zahl {
                        let x = (i as f32 - 0.5 * (zahl - 1) as f32) * 1.25;
                        let o = Oeffnung { x, halb: 0.36, unten: von + 0.55, kaempfer: bis - 1.25, form: Form::Spitz(1.0) };
                        let frei = !belegt || z.uhr.is_none_or(|u| (u[0] - o.kaempfer).abs() > 90.0) && !z.glocken.iter().any(|q| q.scheitel() > von && (q.x - x).abs() < q.halb + 0.8) && !(g == 0 && tuer.is_some());
                        if !frei || o.kaempfer < o.unten + 0.6 || z.fenster.iter().any(|q| (q.x - x).abs() < 0.8 && q.unten < o.scheitel() && q.scheitel() > o.unten) || z.uhr.is_some_and(|u| u[0] + u[1] > o.unten && u[0] - u[1] < o.scheitel()) {
                            continue;
                        }
                        bogen::fuellung(bp, s, y, &o, 0.0, 0.015, (PUTZ, Muster::Meter(farben::WEISS)), true);
                        bogen::gewaende(bp, s, y, &o, &[[0.13, 0.0], [0.13, 0.05], [0.0, 0.05], [0.0, 0.015]], self.glatt(self.stein), true);
                    }
                }
                _ => {}
            }
            von = bis + 0.22;
        }
        if matches!(self.stil, Baustil::Gotisch | Baustil::Neugotisch) || self.stil == Baustil::Romanisch && t.fassade == Fassade::Bruchstein {
            // (blocks at its corners up to its cornice, where no buttress stands)
            let auf = plan::pfeiler(self.teile, self.i).iter().map(|p| p.hoch).fold(0.0, f32::max);
            let von = [1.15, auf + 0.1, if ueber > 0.5 { ueber + 0.1 } else { 0.0 }].into_iter().fold(0.0, f32::max);
            if self.hoch - 0.5 - von > 1.0 && self.stil != Baustil::Romanisch {
                bogen::eckquader(bp, s, y, [von, self.hoch - 0.5], [0.70, 0.42], 0.46, self.ecke, self.f.wurf ^ (n as u32) << 5);
            }
        }
    }

    /// slanting boards in an opening before the bells, the dark behind them
    fn schallbretter(&self, bp: &mut Bauplatz, s: &Rahmen, o: &Oeffnung, tief: f32) {
        let y = self.null();
        bogen::fuellung(bp, s, y, o, 0.0, tief, (GLATT, Muster::Farbe(farben::SCHWARZ)), true);
        let je = 0.27;
        let mut h = o.unten + 0.10;
        let f = if self.w(5) < 0.5 { farben::HOLZ_GRAU } else { farben::HOLZ_DUNKEL };
        while h + je < o.scheitel() - 0.12 {
            // (as long as the arch is broad there)
            let b = if h + 0.2 < o.kaempfer { o.halb } else {
                let z = bogen::zug(o, 0.0, 10);
                z.iter().filter(|p| p[1] >= h + 0.2).map(|p| (p[0] - o.x).abs()).fold(0.0, f32::max)
            };
            if b > 0.12 {
                let (a, e) = (o.x - b, o.x + b);
                let m = Muster::Farbe(f);
                bp.wand(GLATT, m, &[s.p(a, y + h, tief + 0.30), s.p(e, y + h, tief + 0.30), s.p(e, y + h + 0.24, tief + 0.06), s.p(a, y + h + 0.24, tief + 0.06)], einheit(s.d(0.0, 1.0, 1.0)), &[[a, 0.0], [e, 0.0], [e, 0.3], [a, 0.3]]);
                bp.wand(GLATT, m, &[s.p(a, y + h - 0.03, tief + 0.28), s.p(e, y + h - 0.03, tief + 0.28), s.p(e, y + h, tief + 0.30), s.p(a, y + h, tief + 0.30)], s.d(0.0, -0.5, 0.85), &[[a, 0.0], [e, 0.0], [e, 0.03], [a, 0.03]]);
            }
            h += je;
        }
    }

    /// (what is no church has no cross)
    fn krone(&self, hahn: bool) -> bogen::Krone {
        if !matches!(self.f.haus.art, Hausart::Kirche | Hausart::Kapelle | Hausart::Kloster) { bogen::Krone::Fahne } else if hahn { bogen::Krone::Hahn } else { bogen::Krone::Kreuz }
    }

    /// a clock on a wall: its ring, its face, the hours, its hands
    fn uhr(&self, bp: &mut Bauplatz, s: &Rahmen, y: f32, r: f32, n: usize) {
        let o = s.p(0.0, self.null() + y, 0.0);
        let e = |w: f32, k: f32, b: f32| -> V { let (sn, cs) = landstrich::math::sin_cos(w); let q = s.p(k * sn, 0.0, b); [q[0], o[1] + k * cs, q[2]] };
        let vorn = s.d(0.0, 0.0, 1.0);
        let blatt = [farben::WEISS, farben::SCHWARZ, farben::BLAU, farben::STOFF_HELL][(self.w(11) * 4.0) as usize & 3];
        let zeichen = if blatt == farben::SCHWARZ || blatt == farben::BLAU { farben::GOLD } else { farben::SCHWARZ };
        let zahl = if self.nah { 28 } else { 10 };
        let b = if self.nah { 0.07 } else { 0.09 };
        let p: Vec<V> = (0..zahl).map(|i| e(i as f32 * core::f32::consts::TAU / zahl as f32, r, b)).collect();
        let z = blatt.mitte(3.0 + n as f32);
        bp.flaeche(GLATT, &p, vorn, &alloc::vec![z; zahl]);
        if self.nah {
            let q = Oeffnung { x: 0.0, halb: r, unten: 0.0, kaempfer: y, form: Form::Kreis };
            bogen::gewaende(bp, s, self.null(), &q, &[[0.20, 0.0], [0.20, 0.09], [0.13, 0.13], [0.09, 0.12]], self.glatt(self.stein), true);
            bogen::gewaende(bp, s, self.null(), &q, &[[0.09, 0.12], [0.07, 0.15], [0.02, 0.15], [0.0, 0.07]], (GLATT, Muster::Farbe(farben::GOLD)), true);
        } else if !self.f.knapp {
            let q = Oeffnung { x: 0.0, halb: r, unten: 0.0, kaempfer: y, form: Form::Kreis };
            bogen::gewaende(bp, s, self.null(), &q, &[[0.16, 0.05], [0.16, 0.12], [0.0, 0.12]], (GLATT, Muster::Farbe(farben::GOLD)), false);
        }
        if self.f.knapp {
            return;
        }
        // (a stroke along a ray: from k0 to k1 of its radius, so thick)
        let mut strich = |w: f32, k0: f32, k1: f32, d: [f32; 2], b: f32| {
            let (sn, cs) = landstrich::math::sin_cos(w);
            let q = |k: f32, d: f32| -> V { let (x, h) = (k * r * sn + d * r * cs, k * r * cs - d * r * sn); let v = s.p(x, 0.0, b); [v[0], o[1] + h, v[2]] };
            bp.wand(GLATT, Muster::Farbe(zeichen), &[q(k0, -d[0]), q(k0, d[0]), q(k1, d[1]), q(k1, -d[1])], vorn, &[[0.0; 2]; 4]);
        };
        if self.nah {
            for i in 0..12 {
                let w = i as f32 * core::f32::consts::TAU / 12.0;
                strich(w, if i % 3 == 0 { 0.70 } else { 0.76 }, 0.92, if i % 3 == 0 { [0.045, 0.055] } else { [0.028, 0.034] }, b + 0.012);
            }
        }
        // (ten to two, on all its sides the same)
        strich(-0.963, -0.10, 0.55, [0.065, 0.040], b + 0.035);
        strich(1.0472, -0.16, 0.84, [0.045, 0.022], b + 0.055);
        if self.nah {
            let p: Vec<V> = (0..8).map(|i| e(i as f32 * core::f32::consts::TAU / 8.0, 0.075 * r, b + 0.065)).collect();
            bp.flaeche(GLATT, &p, vorn, &[zeichen.mitte(1.0); 8]);
        }
    }

    /// a spire of eight faces: at its foot flatter, small faces lead over to the square; gables and pinnacles at one of 1880
    fn achteck(&self, bp: &mut Bauplatz, y: f32, linie: &[[f32; 2]], h: f32) {
        let a = linie[0][0];
        let r = &self.f.r;
        let k = |i: usize, f: f32| -> [f32; 2] { let c = bogen::vieleck(1.0, 8)[i & 7]; [c[0] * f, c[1] * f] };
        // ---- (height as a share, its breadth): the foot swings out
        let knick = [0, 1, 2].map(|i| [linie[i][1] / h, linie[i][0] / a]);
        let e = |i: usize, g: [f32; 2]| -> V { let c = k(i, a * g[1]); r.p(c[0], y + h * g[0], c[1]) };
        let s = r.p(0.0, y + h, 0.0);
        for i in 0..8 {
            if self.fern {
                bogen::dachflaeche(bp, &[e(i, knick[0]), e(i + 1, knick[0]), s], self.dach);
                continue;
            }
            bogen::dachflaeche(bp, &[e(i, knick[0]), e(i + 1, knick[0]), e(i + 1, knick[1]), e(i, knick[1])], self.dach);
            bogen::dachflaeche(bp, &[e(i, knick[1]), e(i + 1, knick[1]), s], self.dach);
            if self.nah {
                let f = bogen::farbe(self.dach);
                bp.rohr(GLATT, f, e(i, knick[0]), e(i, knick[1]), [0.10, 0.10], 6);
                bp.rohr(GLATT, f, e(i, knick[1]), s, [0.10, 0.05], 6);
            }
        }
        // ---- the corners of the square
        for i in 0..4 {
            let c = [[-1.0f32, 1.0f32], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]][i];
            let unten = y + h * knick[0][0];
            let eck = r.p(c[0] * a, unten, c[1] * a);
            // (the two of the eight that lie next to it)
            let mut nahe: Vec<usize> = (0..8).collect();
            nahe.sort_by(|p, q| { let d = |i: usize| { let v = e(i, knick[0]); (v[0] - eck[0]) * (v[0] - eck[0]) + (v[2] - eck[2]) * (v[2] - eck[2]) }; d(*p).total_cmp(&d(*q)) });
            let (p, q) = (e(nahe[0], knick[0]), e(nahe[1], knick[0]));
            let hoch = 0.17f32;
            let g = 0.86 * (1.0 - (hoch - 0.055) / 0.945) * a * 0.72;
            let auf = r.p(c[0] * g, y + h * hoch, c[1] * g);
            bogen::dachflaeche(bp, &[eck, p, auf], self.dach);
            bogen::dachflaeche(bp, &[eck, q, auf], self.dach);
            if self.nah {
                bp.rohr(GLATT, bogen::farbe(self.dach), eck, auf, [0.09, 0.05], 6);
            }
            if self.stil == Baustil::Neugotisch && !self.f.knapp && !self.fern {
                let m = self.f.r.a - 0.12;
                bogen::fiale(bp, r.p(c[0] * m, y - 0.02, c[1] * m), r.u, 0.085 * self.f.r.a + 0.10, [0.28 * self.f.r.a + 0.4, 0.9 * self.f.r.a + 0.6], self.stein, self.nah);
            }
        }
        self.unter_dach(bp, a, y + h * knick[0][0]);
        if self.stil == Baustil::Neugotisch && !self.f.knapp && !self.fern {
            // ---- a gable over each side
            for n in 0..4 {
                let w = self.f.r.seite(n);
                let (b, g) = (0.58 * w.a, 1.05 * w.a);
                let q = |x: f32, h: f32, b: f32| w.p(x, y + h, b);
                let (st, m) = self.wand;
                bp.wand(st, m, &[q(-b, -0.05, 0.03), q(b, -0.05, 0.03), q(0.0, g, 0.03)], w.d(0.0, 0.0, 1.0), &[[0.0, 60.0], [2.0 * b, 60.0], [b, 60.0 + g]]);
                for d in [-1.0f32, 1.0] {
                    let l = super::form::wurzel(b * b + g * g);
                    let nn = [d * g / l, b / l];
                    let c = |x: f32, h: f32, o: f32, t: f32| q(d * x + nn[0] * o, h + nn[1] * o, t);
                    let (st, m) = self.stein;
                    let z = |a: f32| [[0.0, 0.0], [l, 0.0], [l, a], [0.0, a]];
                    bp.wand(st, m, &[c(b, 0.0, 0.10, 0.16), c(0.0, g, 0.10, 0.16), c(0.0, g, 0.10, -0.62 * w.a), c(b, 0.0, 0.10, -0.62 * w.a)], w.d(nn[0], nn[1], 0.0), &z(1.0));
                    bp.wand(st, m, &[c(b, 0.0, -0.10, 0.16), c(0.0, g, -0.10, 0.16), c(0.0, g, 0.10, 0.16), c(b, 0.0, 0.10, 0.16)], w.d(0.0, 0.0, 1.0), &z(0.2));
                }
                if self.nah {
                    let o = Oeffnung { x: 0.0, halb: 0.20 * w.a, unten: 0.0, kaempfer: self.hoch + 0.36 * g, form: Form::Kreis };
                    let v = Rahmen { o: w.p(0.0, 0.0, 0.03), ..w };
                    bogen::fuellung(bp, &v, self.null(), &o, 0.0, 0.012, (GLATT, Muster::Farbe(farben::STAHL_DUNKEL)), true);
                    bogen::gewaende(bp, &v, self.null(), &o, &[[0.12, 0.0], [0.12, 0.07], [0.04, 0.07], [0.0, 0.012]], self.stein, true);
                    bogen::spitze(bp, &Rahmen { o: w.p(0.0, 0.0, -0.05), ..w }, y + g + 0.1, 0.9, self.krone(false), bogen::farbe(self.stein), bogen::farbe(self.stein), true);
                }
            }
            return;
        }
        self.gauben(bp, y, &|t| 0.86 * a * (1.0 - (t - 0.055) / 0.945), h);
    }

    /// small dormers with a hatch on a spire's faces, a third of the way up; higher ones by turns
    fn gauben(&self, bp: &mut Bauplatz, y: f32, weit: &dyn Fn(f32) -> f32, h: f32) {
        let a = weit(0.06);
        if !self.nah || h < 5.0 || a < 2.0 {
            return;
        }
        for (reihe, t) in [0.24f32, 0.56].into_iter().enumerate() {
            if reihe == 1 && h < 13.0 {
                break;
            }
            for n in 0..4 {
                let s = Rahmen { a, b: a, ..self.f.r }.seite(n);
                // (where the face lies at its height)
                let ab = weit(t) - a;
                let g = (0.30 + 0.018 * h) * (1.0 - 0.35 * reihe as f32);
                let q = |x: f32, k: f32, b: f32| s.p(x, y + h * t + k, ab + b);
                let vor = 0.16;
                let hinten = -(2.4 * g) * a / h - 0.03;
                bp.wand(GLATT, Muster::Farbe(farben::HOLZ_DUNKEL), &[q(-g, 0.0, vor), q(g, 0.0, vor), q(0.0, 2.0 * g, vor)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 3]);
                bp.wand(GLATT, Muster::Farbe(farben::SCHWARZ), &[q(-0.42 * g, 0.14 * g, vor + 0.012), q(0.42 * g, 0.14 * g, vor + 0.012), q(0.42 * g, 0.84 * g, vor + 0.012), q(-0.42 * g, 0.84 * g, vor + 0.012)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
                for d in [-1.0f32, 1.0] {
                    bogen::dachflaeche(bp, &[q(d * g * 1.25, -0.20 * g, vor + 0.12), q(0.0, 2.15 * g, vor + 0.12), q(0.0, 2.15 * g, hinten)], self.dach);
                }
            }
        }
    }

    /// an onion on a square tower: a skirt that turns the square to a round, the bulge, a lantern
    fn haube(&self, bp: &mut Bauplatz, y: f32, a: f32, h: f32) {
        let r = &self.f.r;
        let kupfer = self.kupfer();
        let n = if self.nah { 32 } else if self.fern { 8 } else { 16 };
        let hoch = h > 2.1 * a;
        // (radius, height, how round)
        const Z: [[f32; 3]; 15] = [[1.13, -0.02, 0.0], [1.13, 0.0, 0.0], [1.02, 0.03, 0.10], [0.84, 0.09, 0.6], [0.76, 0.14, 1.0], [0.76, 0.17, 1.0], [0.90, 0.21, 1.0], [1.00, 0.27, 1.0], [0.97, 0.33, 1.0], [0.82, 0.40, 1.0], [0.60, 0.46, 1.0], [0.42, 0.51, 1.0], [0.33, 0.56, 1.0], [0.30, 0.60, 1.0], [0.0, 0.605, 1.0]];
        const K: [[f32; 3]; 13] = [[1.13, -0.03, 0.0], [1.13, 0.0, 0.0], [1.00, 0.04, 0.2], [0.98, 0.10, 0.8], [1.06, 0.20, 1.0], [1.06, 0.30, 1.0], [0.92, 0.44, 1.0], [0.62, 0.58, 1.0], [0.38, 0.68, 1.0], [0.24, 0.78, 1.0], [0.14, 0.88, 1.0], [0.05, 0.98, 1.0], [0.0, 1.0, 1.0]];
        let ringe: Vec<[f32; 3]> = if hoch { &Z[..] } else { &K[..] }.iter().map(|q| [q[0] * a, q[1] * h, q[2]]).collect();
        bogen::schale(bp, r, y, &ringe, n, kupfer);
        if self.nah {
            // (its underside)
            for i in 0..4 {
                let s = Rahmen { a: 1.13 * a, b: 1.13 * a, ..*r }.seite(i);
                bp.wand(GLATT, Muster::Farbe(farben::STEIN_HELL), &[s.p(-s.a, y - 0.02 * h, 0.0), s.p(s.a, y - 0.02 * h, 0.0), s.p(r.a, y - 0.02 * h, -0.14 * a), s.p(-r.a, y - 0.02 * h, -0.14 * a)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
            }
        }
        if hoch {
            let l = 0.24 * a;
            if self.fern {
                bp.dreh(GLATT, bogen::farbe(kupfer), r.p(0.0, y, 0.0), &[[l, 0.6 * h], [l, 0.76 * h], [0.0, h]], 5);
                return;
            }
            let hl = 0.19 * h;
            self.laterne(bp, r, y + 0.60 * h, l, hl, kupfer);
            bogen::spitze(bp, r, y + 0.60 * h + 0.97 * hl + 1.95 * l, (0.16 * h).clamp(1.3, 2.4), self.krone(false), farben::GOLD, farben::STAHL_DUNKEL, self.nah);
        } else if !self.fern {
            bogen::spitze(bp, r, y + h - 0.05, 1.5, self.krone(false), farben::GOLD, farben::STAHL_DUNKEL, self.nah);
        }
    }

    /// a tower with a saddle: gables on two sides, in brick towns in steps
    fn satteldach(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let k = self.f.r.laengs(t.laengs);
        let steile = self.stil == Baustil::Backsteingotisch;
        for n in 0..4 {
            let quer = if t.laengs { n & 1 == 1 } else { n & 1 == 0 };
            if !quer {
                continue;
            }
            let s = self.f.r.seite(n);
            let mut p = self.giebellinie(s.a, steile);
            if !steile && !self.fern {
                p.iter_mut().for_each(|q| q[1] += 0.40);
            }
            // (over the wall that is there)
            let null = Rahmen { ..s };
            let mut oben = p.clone();
            if let (Some(a), true) = (oben.first_mut(), !steile) { a[1] = a[1].max(self.hoch); }
            bogen::wand(bp, &null, self.null(), self.wand, self.hoch - 0.02, &oben, &[], 0.0);
            if self.fern {
                continue;
            }
            self.ortgang(bp, &s, &p);
            if self.nah && !steile {
                // (the stone at each foot of the gable that the slabs lean on; it stands on the cornice)
                for q in [p[0], p[p.len() - 1]] {
                    let (innen, aussen) = (s.a - 0.30, q[0].abs().max(s.a) + 0.10);
                    if q[1] > self.hoch + 0.08 {
                        let d = if q[0] < 0.0 { -1.0 } else { 1.0 };
                        bp.kasten(self.stein.0, self.stein.1, s.p(0.5 * d * (innen + aussen), self.null(), -0.20), s.u, s.v, [0.5 * (aussen - innen), 0.32], [self.hoch - 0.02, q[1] + 0.04], true);
                    }
                }
            }
            if self.nah {
                if steile {
                    self.blenden(bp, &s);
                } else {
                    let o = Oeffnung { x: 0.0, halb: 0.09 * t.breit, unten: self.hoch + 0.10 * t.dachhoch + 0.3, kaempfer: self.hoch + 0.42 * t.dachhoch + 0.2, form: Form::Rund };
                    bogen::fuellung(bp, &s, self.null(), &o, 0.0, 0.015, (GLATT, Muster::Farbe(farben::SCHWARZ)), true);
                    bogen::gewaende(bp, &s, self.null(), &o, &[[0.16, 0.0], [0.16, 0.07], [0.04, 0.07], [0.0, 0.015]], self.stein, true);
                }
                let y = p.iter().map(|q| q[1]).fold(0.0, f32::max);
                if n < 2 {
                    bogen::spitze(bp, &Rahmen { o: s.p(0.0, 0.0, -0.23), ..s }, self.null() + y + 0.05, 1.5, self.krone(self.w(3) < 0.5), farben::GOLD, farben::STAHL_DUNKEL, true);
                }
            }
        }
        let (y, h) = (self.null() + self.hoch, t.dachhoch);
        let linie = dachlinie(Helm::Sattel, k.b, h, self.fern || self.f.knapp);
        for s in [1.0f32, -1.0] {
            let p = |x: f32, q: [f32; 2]| k.p(x * (k.a - 0.4), y + q[1], s * q[0]);
            for q in linie.windows(2) {
                bogen::dachflaeche(bp, &[p(-1.0, q[0]), p(1.0, q[0]), p(1.0, q[1]), p(-1.0, q[1])], self.dach);
            }
            if self.nah {
                let (b, yr) = (linie[0][0], y + linie[0][1]);
                bp.rohr(GLATT, farben::ZINK, k.p(-k.a, yr - 0.04, s * (b + 0.06)), k.p(k.a, yr - 0.04, s * (b + 0.06)), [0.075, 0.075], 6);
                bp.wand(BRETT, Muster::Meter(farben::HOLZ_DUNKEL), &[k.p(-k.a, yr - 0.01, s * b), k.p(k.a, yr - 0.01, s * b), k.p(k.a, yr - 0.01, s * (k.b - 0.05)), k.p(-k.a, yr - 0.01, s * (k.b - 0.05))], [0.0, -1.0, 0.0], &[[0.0, 0.0], [2.0 * k.a, 0.0], [2.0 * k.a, b - k.b], [0.0, b - k.b]]);
            }
        }
        if self.nah {
            bp.rohr(GLATT, bogen::farbe(self.dach), k.p(-k.a + 0.4, y + h - 0.02, 0.0), k.p(k.a - 0.4, y + h - 0.02, 0.0), [0.13, 0.13], 6);
        }
    }

    /// 1960: four posts of concrete, slabs between them, bells one sees, louvres on two sides
    fn glockenturm(&self, bp: &mut Bauplatz) {
        let r = &self.f.r;
        let (y, h) = (self.null(), self.hoch);
        let boden = h - (1.5 * self.t.breit).min(0.40 * h);
        if self.fern || self.f.knapp {
            bp.kasten(self.wand.0, self.wand.1, r.p(0.0, 0.0, 0.0), r.u, r.v, [r.a, r.b], [self.f.tief, y + h], false);
            return;
        }
        let kleid = self.wand;
        // ---- closed up to the bells
        bp.kasten(kleid.0, kleid.1, r.p(0.0, 0.0, 0.0), r.u, r.v, [r.a - 0.10, r.b - 0.10], [self.f.tief, y + boden], false);
        let d = 0.21;
        for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            bp.kasten(self.stein.0, self.stein.1, r.p(a * (r.a - d), 0.0, b * (r.b - d)), r.u, r.v, [d, d], [self.f.tief, y + h], false);
        }
        for h in [boden, boden + 0.5 * (h - boden), h - 0.30] {
            bp.kasten(self.stein.0, self.stein.1, r.p(0.0, y + h, 0.0), r.u, r.v, [r.a - 0.03, r.b - 0.03], [0.0, 0.26], true);
        }
        bp.kasten(self.stein.0, self.stein.1, r.p(0.0, y + h, 0.0), r.u, r.v, [r.a + 0.12, r.b + 0.12], [0.0, 0.16], true);
        for (n, g) in [(0usize, 1.0f32), (1, 0.72)] {
            // (a bell under each slab)
            let o = r.p(0.0, y + boden + (0.5 + 0.5 * n as f32) * (h - boden) - 0.30 - 1.55 * g, 0.0);
            let k = 0.30 * r.a * g + 0.12;
            bp.dreh(GLATT, farben::BRONZE, o, &[[k * 1.30, 0.0], [k * 1.08, 0.22 * g], [k * 0.80, 0.62 * g], [k * 0.66, 0.95 * g], [k * 0.40, 1.08 * g], [0.0, 1.12 * g]], if self.nah { 18 } else { 8 });
            bp.dreh(GLATT, farben::SCHWARZ, o, &[[k * 1.30, 0.0], [0.0, 0.3]], 8);
            bp.stab(GLATT, farben::STAHL_DUNKEL, [o[0], o[1] + 1.05 * g, o[2]], [o[0], o[1] + 1.6 * g, o[2]], 0.10);
        }
        if self.nah {
            for n in [1usize, 3] {
                let s = r.seite(n);
                let zahl = ((h - boden) / 0.36) as i32;
                for i in 0..zahl {
                    let u = y + boden + 0.35 + 0.36 * i as f32;
                    bp.wand(GLATT, Muster::Farbe(farben::BETON_DUNKEL), &[s.p(-s.a + 2.0 * d, u, -0.08), s.p(s.a - 2.0 * d, u, -0.08), s.p(s.a - 2.0 * d, u + 0.22, -0.30), s.p(-s.a + 2.0 * d, u + 0.22, -0.30)], einheit(s.d(0.0, 1.0, 1.0)), &[[0.0; 2]; 4]);
                }
            }
        }
        bogen::spitze(bp, r, y + h + 0.1, 3.2, self.krone(false), farben::STAHL_HELL, farben::STAHL, self.nah);
    }

    /// a small tower that rides on a ridge: clad in the roof's stuff, louvres, a spire
    fn reiter(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let r = &self.f.r;
        let (y0, y1) = (self.null() + t.ab, self.null() + t.traufe());
        let blech = if self.dach.0 == GLATT { self.dach } else { (if self.w(9) < 0.5 { stoffe::SCHINDEL } else { self.dach.0 }, self.dach.1) };
        bp.kasten(blech.0, blech.1, r.p(0.0, 0.0, 0.0), r.u, r.v, [r.a, r.b], [y0, y1], false);
        let a = r.a + 0.18;
        let h = t.dachhoch;
        let spitze = r.p(0.0, y1 + h, 0.0);
        let k = bogen::vieleck(1.0, 8);
        for i in 0..8 {
            let e = |i: usize, f: f32, y: f32| { let c = k[i & 7]; r.p(c[0] * f, y, c[1] * f) };
            bogen::dachflaeche(bp, &[e(i, a, y1 - 0.10), e(i + 1, a, y1 - 0.10), e(i + 1, 0.80 * a, y1 + 0.07 * h), e(i, 0.80 * a, y1 + 0.07 * h)], self.dach);
            bogen::dachflaeche(bp, &[e(i, 0.80 * a, y1 + 0.07 * h), e(i + 1, 0.80 * a, y1 + 0.07 * h), spitze], self.dach);
            if self.nah {
                bp.rohr(GLATT, bogen::farbe(self.dach), e(i, 0.80 * a, y1 + 0.07 * h), spitze, [0.045, 0.025], 5);
            }
        }
        if self.fern {
            return;
        }
        // (the roof's corners over the square)
        bp.kasten(GLATT, Muster::Farbe(bogen::farbe(self.dach)), r.p(0.0, 0.0, 0.0), r.u, r.v, [r.a + 0.10, r.b + 0.10], [y1 - 0.16, y1 - 0.02], true);
        for n in 0..4 {
            let s = r.seite(n);
            let hoch = y1 - y0;
            let hh = (0.52 * hoch).min(3.4 * s.a);
            let o = Oeffnung { x: 0.0, halb: 0.46 * s.a, unten: t.traufe() - 0.35 - hh, kaempfer: 0.0, form: if self.stil.spitz() { Form::Spitz(1.0) } else { Form::Rund } };
            let o = Oeffnung { kaempfer: t.traufe() - 0.30 - o.stich(), ..o };
            if t.hat(merkmal::UHR) && !self.f.knapp {
                let r = (0.66 * s.a).min(0.36 * hoch);
                self.uhr(bp, &s, t.traufe() - 0.34 - r, r, n);
                continue;
            }
            if o.kaempfer < o.unten + 0.1 {
                continue;
            }
            bogen::fuellung(bp, &s, self.null(), &o, 0.0, 0.02, (GLATT, Muster::Farbe(farben::SCHWARZ)), self.nah);
            if self.nah {
                bogen::gewaende(bp, &s, self.null(), &o, &[[0.07, 0.0], [0.07, 0.10], [0.0, 0.10], [0.0, 0.02]], (GLATT, Muster::Farbe(farben::HOLZ_DUNKEL)), true);
                let mut u = o.unten + 0.05;
                while u + 0.16 < o.kaempfer {
                    let q = |x: f32, h: f32, b: f32| s.p(x, self.null() + h, b);
                    bp.wand(GLATT, Muster::Farbe(farben::HOLZ_GRAU), &[q(-o.halb, u, 0.09), q(o.halb, u, 0.09), q(o.halb, u + 0.13, 0.025), q(-o.halb, u + 0.13, 0.025)], einheit(s.d(0.0, 0.6, 1.0)), &[[0.0; 2]; 4]);
                    u += 0.16;
                }
            }
        }
        bogen::spitze(bp, r, y1 + h - 0.08, (0.10 * h + 0.7).min(1.8), self.krone(self.w(13) < 0.35), farben::GOLD, farben::STAHL_DUNKEL, self.nah);
    }
}
