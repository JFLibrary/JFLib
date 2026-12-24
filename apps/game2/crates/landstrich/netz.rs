//! The ways of the region as they lie: lines with heights of their own, banks, cuttings, bridges, tunnels, level crossings.
//!
//!   gitter     who is joined with whom, by which way over the relief
//!   trassen    that as lines: junctions, long bends, where they come into the places
//!   netz       their heights, what they cross; what the ground is beside them (damm)
//!   anschluss  the motorways' slip roads and crossings
//!
//! `wege` puts them together with the places' streets: whoever draws a road or drives on it asks there.

use crate::form::Feld;
use crate::math::{ceil, sqrt};
use crate::noise::{floor_i, rand01, smooth, sqrt_fast};
use crate::orte::Ort;
use crate::typen::{Bruecke, Brueckenart, Tunnel, P};
use crate::wasser::Wasser;
use crate::{lot, Verzeichnis, OST, RAND, X0, X1, Z0, Z1};
use alloc::vec;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

pub use crate::gitter::Planer;
pub use crate::typen::Klasse;

/// a way before it has its heights
#[derive(Clone, Debug, Default)]
pub struct Linie {
    pub klasse: Klasse,
    pub p: Vec<P>,
    /// the junctions on it: which point, which junction (their numbers go over all ways of the region: Netz::knoten)
    pub knoten: Vec<(u32, u32)>,
    /// a railway's tracks: 1 or 2
    pub gleise: u8,
    /// a slip road
    pub rampe: bool,
    /// it begins, it ends as a wedge so long: beside a motorway, whose edge its own lies on
    pub keil: [f32; 2],
    /// so high it lies at some of its points, whatever the ground does
    pub fest: Vec<(u32, f32)>,
}

impl Linie {
    /// half as wide as its surface is
    pub fn halb(&self) -> f32 {
        halb(self.klasse, self.gleise, self.rampe)
    }
}

/// half a slip road: one lane with its hard strips; half the ballast of two tracks
pub const RAMPE_HALB: f32 = 3.0;
pub const ZWEIGLEISIG_HALB: f32 = 4.9;

fn halb(k: Klasse, gleise: u8, rampe: bool) -> f32 {
    if rampe { RAMPE_HALB } else if k == Klasse::Bahn && gleise > 1 { ZWEIGLEISIG_HALB } else { k.halb() }
}

#[derive(Clone, Debug)]
pub struct Strasse {
    pub klasse: Klasse,
    /// half as wide as its surface is
    pub halb: f32,
    pub gleise: u8,
    /// the junctions on it: which point, which junction
    pub knoten: Vec<(u32, u32)>,
    pub punkte: Vec<P>,
    /// its surface
    pub y: Vec<f32>,
    /// on a bridge
    pub bruecke: Vec<bool>,
    /// in a tunnel: the ground over it is as if it were not there
    pub tunnel: Vec<bool>,
    /// a slip road of a motorway (one lane)
    pub rampe: bool,
    /// it begins, it ends as a wedge so long, edge to edge with the motorway
    pub keil: [f32; 2],
}

/// a tunnel's mouth: where, which way into the mountain, half the tunnel, whose
pub(crate) struct Mund {
    pub ort: P,
    pub rein: P,
    pub halb: f32,
    pub strasse: u32,
}

impl Mund {
    /// would something so wide to each side lie in the cutting before it, or on its portal
    pub fn davor(&self, p: P, halb: f32) -> bool {
        let (u, d) = (self.rein, (p.0 - self.ort.0, p.1 - self.ort.1));
        let (rein, quer) = (d.0 * u.0 + d.1 * u.1, (d.0 * u.1 - d.1 * u.0).abs());
        rein > -14.0 - halb && rein < 5.0 + halb && quer < self.halb + 3.4 + halb
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Stueck {
    pub a: P,
    pub b: P,
    pub y: [f32; 2],
    pub klasse: Klasse,
    /// half as wide as its surface is there
    pub halb: f32,
    pub bruecke: bool,
    pub tunnel: bool,
    /// of Netz::strassen
    pub strasse: u32,
    /// a tunnel begins where it begins (a), where it ends (b): the ground beyond is the hill's
    pub mund: [bool; 2],
}

/// a road crosses the railway on one level: where, the road's way, its height, half its width
#[derive(Clone, Copy, Debug)]
pub struct Uebergang {
    pub ort: P,
    pub hin: P,
    pub y: f32,
    pub halb: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Netz {
    pub strassen: Vec<Strasse>,
    pub stuecke: Vec<Stueck>,
    pub korb: Verzeichnis,
    pub bruecken: Vec<Bruecke>,
    pub tunnel: Vec<Tunnel>,
    pub uebergaenge: Vec<Uebergang>,
    /// how many junctions the ways have (Strasse::knoten); for each place its ways in (as Ort::einfahrten): which way inwards, which junction
    pub knoten: u32,
    pub ein: Vec<Vec<(P, u32)>>,
}

const KLASSEN: [Klasse; 7] = [Klasse::Autobahn, Klasse::Haupt, Klasse::Neben, Klasse::Weg, Klasse::Feldweg, Klasse::Waldweg, Klasse::Bahn];

pub(crate) fn weit(a: P, b: P) -> f32 {
    sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

/// how far a way's bed lies under its surface (as far as a street lies over its ground: one goes on in the other)
const BETT: f32 = crate::bruecken::GASSENHUB;

/// where a barracks' road leaves the wood round its map, where its loading yard lies
pub fn tor(o: &Ort) -> P {
    (o.x + 120.0, o.z + 2060.0)
}

/// where the training area's own road ends, at its map's edge, and how high it lies there (game2_core/munster.rs: AUSFAHRT)
pub const AUSFAHRT: P = (120.0, 1280.0);
const AUSFAHRT_Y: f32 = 12.70;

pub fn ladehof(o: &Ort) -> P {
    (o.x - 900.0, o.z + 2750.0)
}

/// while the ways get their heights: where which piece lies, how high each junction
struct Lage {
    raster: Raster,
    y: Vec<f32>,
    /// so high each junction lies at least (Netz::hoch_genug)
    hoch: Vec<f32>,
}

/// what is there already, by squares
pub(crate) struct Raster {
    pub(crate) v: Vec<Vec<u32>>,
    nx: i32,
    nz: i32,
}

const RASTER: f32 = 200.0;

impl Raster {
    fn neu() -> Raster {
        let (nx, nz) = (((X1 - X0 + 2.0 * RAND) / RASTER) as i32 + 1, ((Z1 - Z0 + 2.0 * RAND) / RASTER) as i32 + 1);
        Raster { v: vec![Vec::new(); (nx * nz) as usize], nx, nz }
    }

    pub(crate) fn zellen(&self, k: [f32; 4]) -> impl Iterator<Item = usize> + use<> {
        let i = |v: f32, o: f32, n: i32| floor_i((v - o + RAND) / RASTER).clamp(0, n - 1);
        let (a, b, c, d, nx) = (i(k[0], X0, self.nx), i(k[1], Z0, self.nz), i(k[2], X0, self.nx), i(k[3], Z0, self.nz), self.nx);
        (b..=d).flat_map(move |z| (a..=c).map(move |x| (z * nx + x) as usize))
    }
}

/// where two lines cross: the shares of both ways
pub(crate) fn kreuzt(a: P, b: P, c: P, d: P) -> Option<(f32, f32)> {
    let (r, s) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1));
    let k = r.0 * s.1 - r.1 * s.0;
    if k.abs() < 1e-6 {
        return None;
    }
    let q = (c.0 - a.0, c.1 - a.1);
    let (t, u) = ((q.0 * s.1 - q.1 * s.0) / k, (q.0 * r.1 - q.1 * r.0) / k);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

impl Netz {
    /// the heights: along the ground, not steeper than the class allows, over water, over what is better, level with what they meet
    pub(crate) fn hoehen(&mut self, f: &Feld, w: &Wasser, salz: u32, mut linien: Vec<Linie>, werk: &crate::Werk) {
        // (the railway first, it cannot give way; then the better before the lesser, the longer before the shorter)
        let rang = |k: Klasse| if k == Klasse::Bahn { 0 } else { 1 + k as u8 };
        linien.sort_by(|a, b| rang(a.klasse).cmp(&rang(b.klasse)).then(b.p.len().cmp(&a.p.len())));
        // (one that ends on another of its kind comes after that one: the one that goes through has the height, the other comes up or down to it)
        let mut i = 0;
        while i < linien.len() {
            ohne_schleifen(&mut linien[i]);
            if let Some(l) = teilen(&mut linien[i], &mut self.knoten) {
                linien.insert(i + 1, l);
            }
            i += 1;
        }
        let linien = ordnen(linien);
        // (the ground under all of them: the slow part, on many hands)
        let mut punkte: Vec<Option<Dicht>> = werk.alle(linien.len(), &|i| Some(dicht(f, salz, &linien[i])));
        let mut lage = Lage { raster: Raster::neu(), y: vec![f32::NAN; self.knoten as usize], hoch: Vec::new() };
        let mut rampen_da = false;
        let mut gefordert = false;
        let mut i = 0;
        while i < linien.len() || !rampen_da {
            // (when the main roads lie, the motorways' slip roads)
            if !rampen_da && (i >= linien.len() || rang(linien[i].klasse) > rang(Klasse::Haupt)) {
                rampen_da = true;
                let (neu, hoehen) = self.anschluesse(w, &lage.raster);
                lage.y.resize(self.knoten as usize, f32::NAN);
                for (k, y) in hoehen {
                    lage.y[k as usize] = y;
                }
                for l in &neu {
                    self.legen(f, w, salz, &mut lage, l);
                }
                continue;
            }
            // (when the motorways lie: how high the junctions right beside them have to be, so that the roads get over from there)
            if !gefordert && rang(linien[i].klasse) > rang(Klasse::Autobahn) {
                gefordert = true;
                lage.hoch = self.hoch_genug(&linien[i..], &lage.raster);
            }
            if let Some(d) = punkte[i].take().filter(|_| !zu_steile_schiene(&linien, i, &lage.y)) {
                self.legen_auf(f, w, salz, &mut lage, &linien[i], d, true);
            }
            i += 1;
        }
        self.verzeichnen();
        self.wo_platz_ist();
        self.verzeichnen();
        self.kreuzungen_ergaenzen();
        self.sackgassen();
        self.verzeichnen();
        self.luecken();
        self.pfeiler_frei(&|_, _| false);
    }

    /// for each junction so near to where one of these roads crosses a motorway that it could not climb over it from the ground: how high it lies at least
    fn hoch_genug(&self, linien: &[Linie], raster: &Raster) -> Vec<f32> {
        let mut hoch = vec![f32::MIN; self.knoten as usize];
        for l in linien.iter().filter(|l| l.klasse.strasse() && !l.rampe) {
            let mut weg = 0.0f32;
            let mut ueber: Vec<(f32, f32)> = Vec::new();
            let mut s = vec![0.0f32];
            for w in l.p.windows(2) {
                let (a, b) = (w[0], w[1]);
                let je = weit(a, b);
                for z in raster.zellen([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                    for &t in &raster.v[z] {
                        let t = &self.stuecke[t as usize];
                        if t.klasse == Klasse::Autobahn && !t.tunnel && !t.bruecke && let Some((q, u)) = kreuzt(a, b, t.a, t.b) {
                            ueber.push((weg + q * je, t.y[0] + (t.y[1] - t.y[0]) * u + 6.4));
                        }
                    }
                }
                weg += je;
                s.push(weg);
            }
            for &(i, k) in &l.knoten {
                for &(q, y) in &ueber {
                    let d = (s[i as usize] - q).abs();
                    // (right at a road's end there is no bridge: legen)
                    if d < 150.0 && d > 14.0 && q > 26.0 && weg - q > 26.0 {
                        let h = &mut hoch[k as usize];
                        *h = h.max(y - 0.8 * l.klasse.steil() * (d - 14.0));
                    }
                }
            }
        }
        hoch
    }

    /// a side road that leads nowhere is a forest road: nobody builds more to a place where nothing is
    fn sackgassen(&mut self) {
        let mut arme: BTreeMap<u32, u32> = BTreeMap::new();
        for s in &self.strassen {
            for k in &s.knoten {
                *arme.entry(k.1).or_default() += 1;
            }
        }
        let orte: alloc::collections::BTreeSet<u32> = self.ein.iter().flatten().map(|e| e.1).collect();
        let mut neu: Vec<Strasse> = Vec::new();
        let mut fort: Vec<P> = Vec::new();
        for s in self.strassen.iter_mut().filter(|s| matches!(s.klasse, Klasse::Neben | Klasse::Weg) && !s.rampe) {
            for hinten in [false, true] {
                let n = s.punkte.len();
                let e = if hinten { n - 1 } else { 0 };
                let lose = s.punkte[e].1.abs() < Z1 && s.knoten.iter().find(|k| k.0 as usize == e).is_none_or(|k| arme[&k.1] < 2 && !orte.contains(&k.1));
                if !lose {
                    continue;
                }
                // (back to where another road leaves it, or all of it)
                let da = s.knoten.iter().filter(|k| k.0 as usize != e && (arme[&k.1] > 1 || orte.contains(&k.1))).map(|k| k.0 as usize);
                let bis = if hinten { da.max() } else { da.min() };
                let bis = bis.unwrap_or(if hinten { 0 } else { n - 1 });
                let (a, b) = (e.min(bis), e.max(bis));
                if b - a < 2 {
                    continue;
                }
                let teil = |s: &Strasse, a: usize, b: usize| Strasse {
                    punkte: s.punkte[a..=b].to_vec(),
                    y: s.y[a..=b].to_vec(),
                    bruecke: s.bruecke[a..=b].to_vec(),
                    tunnel: s.tunnel[a..=b].to_vec(),
                    knoten: s.knoten.iter().filter(|k| (a..=b).contains(&(k.0 as usize))).map(|k| (k.0 - a as u32, k.1)).collect(),
                    ..s.clone()
                };
                // (with a bridge or a tunnel on it: nobody builds that to nowhere, it is not there at all)
                let mit_bruecke = s.bruecke[a..=b].contains(&true) || s.tunnel[a..=b].contains(&true);
                if mit_bruecke && b - a < n - 1 {
                    fort.extend(&s.punkte[a..=b]);
                }
                let wald = Strasse { klasse: Klasse::Waldweg, halb: halb(Klasse::Waldweg, 1, false), ..teil(s, a, b) };
                if a == 0 && b == n - 1 {
                    if !mit_bruecke {
                        *s = wald;
                    }
                    break;
                }
                if !mit_bruecke {
                    neu.push(wald);
                }
                *s = if hinten { teil(s, 0, a) } else { teil(s, b, n - 1) };
            }
        }
        self.strassen.extend(neu);
        self.bruecken.retain(|b| !matches!(b.klasse, Klasse::Neben | Klasse::Weg) || !fort.contains(&b.linie[b.linie.len() / 2].0));
        self.tunnel.retain(|t| !matches!(t.klasse, Klasse::Neben | Klasse::Weg) || !fort.contains(&t.linie[t.linie.len() / 2].0));
    }

    /// more ways: the roads out of the places between their last houses and the region's (Bestand::landwege)
    pub(crate) fn anhaengen(&mut self, f: &Feld, w: &Wasser, salz: u32, linien: Vec<Linie>) {
        let mut lage = Lage { raster: Raster::neu(), y: vec![f32::NAN; self.knoten as usize], hoch: Vec::new() };
        for (nr, t) in self.stuecke.iter().enumerate() {
            for z in lage.raster.zellen([t.a.0.min(t.b.0), t.a.1.min(t.b.1), t.a.0.max(t.b.0), t.a.1.max(t.b.1)]) {
                lage.raster.v[z].push(nr as u32);
            }
        }
        for s in &self.strassen {
            for &(p, k) in &s.knoten {
                lage.y[k as usize] = s.y[p as usize];
            }
        }
        for l in &ordnen(linien) {
            self.legen(f, w, salz, &mut lage, l);
            // (a place's own lane: a deep cutting at the worst)
            if let Some(s) = self.strassen.last_mut().filter(|s| matches!(s.klasse, Klasse::Weg | Klasse::Waldweg | Klasse::Feldweg)) {
                s.tunnel.fill(false);
            }
        }
        self.verzeichnen();
        if self.muender_frei() {
            self.verzeichnen();
        }
        self.pfeiler_frei(&|_, _| false);
    }

    /// No hill stands over a tunnel where a road lies right beside it in a cutting as deep as it is itself (a place's way out that crosses the rails before its
    /// mouth): it begins farther in, or is none -> has one changed
    fn muender_frei(&mut self) -> bool {
        let mut kuerzer: Vec<(usize, usize, usize)> = Vec::new();
        for (n, t) in self.tunnel.iter().enumerate() {
            let neben = |&(p, y): &(P, f32)| self.korb.an(p.0, p.1).iter().map(|&i| &self.stuecke[i as usize]).any(|s| {
                let q = lot(p.0, p.1, s.a.0, s.a.1, s.b.0, s.b.1);
                let r = t.halb + s.halb + 6.0;
                s.strasse != t.strasse && !s.tunnel && !s.bruecke && q[0] < r * r && (s.y[0] + (s.y[1] - s.y[0]) * q[1] - y).abs() < 6.0
            });
            let z = t.linie.len();
            let (mut a, mut b) = (0, z);
            if t.anfang {
                a = (0..z.min(16)).rev().find(|&i| neben(&t.linie[i])).map_or(0, |i| i + 1);
            }
            if t.ende {
                b = (z.saturating_sub(16)..z).find(|&i| neben(&t.linie[i])).unwrap_or(z);
            }
            if a > 0 || b < z {
                kuerzer.push((n, a, b));
            }
        }
        for &(n, a, b) in kuerzer.iter().rev() {
            let (von, z) = (self.tunnel[n].linie[0].0, self.tunnel[n].linie.len());
            let s = &mut self.strassen[self.tunnel[n].strasse as usize];
            let Some(ab) = s.punkte.iter().position(|p| *p == von) else { continue };
            let weg = b < a + 5;
            for i in (0..z).filter(|&i| weg || i < a || i >= b) {
                if let Some(u) = s.tunnel.get_mut(ab + i) {
                    *u = false;
                }
            }
            if weg { self.tunnel.remove(n); } else { self.tunnel[n].linie = self.tunnel[n].linie[a..b].to_vec(); }
        }
        !kuerzer.is_empty()
    }

    /// the pieces of all ways in turn (a slip road's junction may have made two of one), and where they lie
    pub(crate) fn verzeichnen(&mut self) {
        self.stuecke.clear();
        for (nr, s) in self.strassen.iter().enumerate() {
            let n = s.punkte.len();
            for i in 1..n {
                let u = |k: usize| k < n && s.tunnel[k];
                self.stuecke.push(Stueck { a: s.punkte[i - 1], b: s.punkte[i], y: [s.y[i - 1], s.y[i]], klasse: s.klasse, halb: s.halb, bruecke: s.bruecke[i] && s.bruecke[i - 1], tunnel: u(i) && u(i - 1), strasse: nr as u32, mund: [i > 1 && u(i - 1) && u(i - 2), u(i) && u(i + 1)] });
            }
        }
        self.korb = Verzeichnis::mit(100.0, &self.stuecke.iter().map(|t| kasten(t, damm_weit(t.klasse) + 2.0)).collect::<Vec<_>>());
        // ---- where ways join on a bridge
        for nr in 0..self.bruecken.len() {
            let offen = self.offen(&self.bruecken[nr]);
            if offen.iter().any(|o| !o.is_empty()) && matches!(self.bruecken[nr].art, Brueckenart::Fachwerk | Brueckenart::Stahlbogen) {
                self.bruecken[nr].art = Brueckenart::Balken;
            }
            self.bruecken[nr].offen = offen;
        }
        // ---- which tunnels meet
        let kaesten: Vec<[f32; 4]> = self.tunnel.iter().map(|t| { let k = crate::geo::kasten(&t.linie.iter().map(|p| p.0).collect::<Vec<_>>()); [k[0] - t.halb, k[1] - t.halb, k[2] + t.halb, k[3] + t.halb] }).collect();
        for i in 0..self.tunnel.len() {
            let t = &self.tunnel[i];
            let v = (0..self.tunnel.len() as u32).filter(|&j| {
                let (a, b, u) = (kaesten[i], kaesten[j as usize], &self.tunnel[j as usize]);
                j as usize != i && a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3] && t.linie.windows(2).any(|w| (0..4).any(|k| { let f = k as f32 / 4.0; u.drin((w[0].0 .0 + (w[1].0 .0 - w[0].0 .0) * f, w[0].0 .1 + (w[1].0 .1 - w[0].0 .1) * f), w[0].1 + (w[1].1 - w[0].1) * f + 1.0, -t.halb - 0.5) }))
            }).collect();
            self.tunnel[i].trifft = v;
        }
        for i in 0..self.tunnel.len() {
            let t = &self.tunnel[i];
            let offen = !t.trifft.is_empty() || t.linie.windows(2).any(|w| {
                let l = weit(w[0].0, w[1].0).max(0.01);
                let u = ((w[1].0 .0 - w[0].0 .0) / l, (w[1].0 .1 - w[0].0 .1) / l);
                (0..4).any(|k| [-1.0f32, 1.0].iter().any(|z| {
                    let (f, q) = (k as f32 / 4.0 * l, z * (t.halb + 0.6));
                    self.ohne_wand(i, (w[0].0 .0 + u.0 * f - u.1 * q, w[0].0 .1 + u.1 * f + u.0 * q), w[0].1 + (w[1].1 - w[0].1) * f / l + 1.0)
                }))
            });
            self.tunnel[i].offen = offen;
        }
    }

    /// a place of a tunnel's wall (its number) at a height: does another one's hollow lie there, or another way?  Then the wall is not there
    pub fn ohne_wand(&self, nr: usize, p: P, y: f32) -> bool {
        let t = &self.tunnel[nr];
        t.trifft.iter().any(|&k| self.tunnel[k as usize].drin(p, y, 0.0)) || self.korb.an(p.0, p.1).iter().any(|&n| {
            let s = &self.stuecke[n as usize];
            let l = lot(p.0, p.1, s.a.0, s.a.1, s.b.0, s.b.1);
            let r = s.halb + 1.0;
            let h = y - (s.y[0] + (s.y[1] - s.y[0]) * l[1]);
            s.strasse != t.strasse && l[0] < r * r && h > -2.0 && h < 5.6
        })
    }

    /// how far beside the bed of the nearest railway on the ground a place is (m; f32::MAX: none near)
    pub(crate) fn neben_gleis(&self, x: f32, z: f32) -> f32 {
        self.korb.an(x, z).iter().map(|&t| &self.stuecke[t as usize]).filter(|t| t.klasse == Klasse::Bahn && !t.bruecke && !t.tunnel).map(|t| sqrt_fast(lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1)[0]) - t.halb).fold(f32::MAX, f32::min)
    }

    /// the tunnels' mouths
    pub(crate) fn muender(&self) -> Vec<Mund> {
        self.tunnel.iter().flat_map(|t| {
            let n = t.linie.len();
            [(t.anfang, t.linie[0].0, t.linie[1].0), (t.ende, t.linie[n - 1].0, t.linie[n - 2].0)].into_iter().filter(|m| m.0).map(|(_, m, drin)| {
                let l = weit(m, drin).max(0.01);
                Mund { ort: m, rein: ((drin.0 - m.0) / l, (drin.1 - m.1) / l), halb: t.halb, strasse: t.strasse }
            })
        }).collect()
    }

    /// where a road goes over another as high as that one is (between two points of the grid) both get a junction
    fn kreuzungen_ergaenzen(&mut self) {
        let mut neu: Vec<(usize, usize, P)> = Vec::new();
        let gut = |s: &Strasse| s.klasse.strasse() && s.klasse != Klasse::Autobahn && !s.rampe;
        for (nr, s) in self.strassen.iter().enumerate().filter(|s| gut(s.1)) {
            for i in 1..s.punkte.len() {
                let (a, b) = (s.punkte[i - 1], s.punkte[i]);
                for t in self.korb.kasten([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                    let t = &self.stuecke[t as usize];
                    let o = &self.strassen[t.strasse as usize];
                    if t.strasse as usize <= nr || t.tunnel || s.tunnel[i] || !gut(o) {
                        continue;
                    }
                    let Some((q, u)) = kreuzt(a, b, t.a, t.b) else { continue };
                    let p = (a.0 + (b.0 - a.0) * q, a.1 + (b.1 - a.1) * q);
                    let (ya, yb) = (s.y[i - 1] + (s.y[i] - s.y[i - 1]) * q, t.y[0] + (t.y[1] - t.y[0]) * u);
                    // (they meet there already: at a junction of both)
                    let schon = s.knoten.iter().any(|k| weit(s.punkte[k.0 as usize], p) < 40.0 && o.knoten.iter().any(|x| x.1 == k.1));
                    if (ya - yb).abs() < 1.2 && !schon {
                        neu.push((nr, t.strasse as usize, p));
                    }
                }
            }
        }
        for (a, b, p) in neu {
            let vor = self.knoten;
            let (ka, q, y) = self.knoten_auf(a, p);
            let mitte = self.knoten;
            let (kb, _, _) = self.knoten_auf(b, q);
            // (one number for both: a new one gives way)
            let (wo, alt, zu) = if kb >= mitte { (b, kb, ka) } else if ka >= vor { (a, ka, kb) } else { continue };
            for k in self.strassen[wo].knoten.iter_mut().filter(|k| k.1 == alt) {
                k.1 = zu;
            }
            // (at one height)
            let s = &mut self.strassen[wo];
            if let Some(k) = s.knoten.iter().find(|k| k.1 == zu).map(|k| k.0 as usize).filter(|_| wo == b) {
                s.y[k] = y;
            }
        }
    }

    /// lanes, forest roads and tracks end where there is no room for them: before the cutting at a tunnel's mouth, where another way goes over them or under
    /// them too low
    pub(crate) fn wo_platz_ist(&mut self) {
        let mut neu: Vec<Strasse> = Vec::new();
        let mut fort: Vec<P> = Vec::new();
        let muender = self.muender();
        for nr in 0..self.strassen.len() {
            let s = &self.strassen[nr];
            if !matches!(s.klasse, Klasse::Waldweg | Klasse::Feldweg | Klasse::Weg) || muender.iter().any(|m| m.strasse as usize == nr) {
                continue;
            }
            let zu: Vec<bool> = s.punkte.iter().zip(&s.y).enumerate().map(|(i, (p, y))| {
                s.tunnel[i] || i > 0 && s.tunnel[i - 1] || i + 1 < s.punkte.len() && s.tunnel[i + 1] || muender.iter().any(|m| m.davor(*p, s.halb)) || self.korb.an(p.0, p.1).iter().any(|&t| {
                    let t = &self.stuecke[t as usize];
                    let l = lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1);
                    let r = t.halb + s.halb + 1.0;
                    let h = (t.y[0] + (t.y[1] - t.y[0]) * l[1] - y).abs();
                    // (nor does one leave another inside a mountain)
                    t.strasse as usize != nr && l[0] < r * r && if t.tunnel { h < 8.4 } else { h > 1.2 && h < 4.2 }
                })
            }).collect();
            if !zu.contains(&true) {
                continue;
            }
            // (a bridge goes as a whole)
            let mut zu = zu;
            let n = zu.len();
            for i in (1..n).chain((0..n - 1).rev()) {
                let vor = if s.bruecke[i] { [i.wrapping_sub(1), i + 1] } else { continue };
                zu[i] |= vor.iter().any(|&k| k < n && s.bruecke[k] && zu[k]);
            }
            // (nor does it cross a railway only to end right behind it: then it ends before)
            let gleis: Vec<bool> = s.punkte.iter().map(|p| self.korb.an(p.0, p.1).iter().any(|&t| {
                let t = &self.stuecke[t as usize];
                let r = t.halb + s.halb + 9.0;
                t.klasse == Klasse::Bahn && lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1)[0] < r * r
            })).collect();
            let enden: Vec<(usize, bool)> = (1..n).filter(|&i| zu[i] != zu[i - 1]).map(|i| if zu[i] { (i - 1, false) } else { (i, true) }).collect();
            for (ende, vor) in enden {
                let (mut i, mut lang, mut bis) = (ende, 0.0, None);
                while lang < 70.0 && !zu[i] {
                    if gleis[i] {
                        bis = Some(i);
                    }
                    let k = if vor { i + 1 } else { i.wrapping_sub(1) };
                    if k >= n {
                        break;
                    }
                    lang += weit(s.punkte[i], s.punkte[k]);
                    i = k;
                }
                if let Some(b) = bis {
                    for k in b.min(ende)..=b.max(ende) {
                        zu[k] = true;
                    }
                }
            }
            // (its parts between: the first keeps the number)
            let mut teile: Vec<Strasse> = Vec::new();
            let mut a = 0;
            while a < zu.len() {
                let e = (a..zu.len()).find(|&i| zu[i]).unwrap_or(zu.len());
                if e > a + 4 {
                    teile.push(Strasse {
                        punkte: s.punkte[a..e].to_vec(),
                        y: s.y[a..e].to_vec(),
                        bruecke: s.bruecke[a..e].to_vec(),
                        tunnel: s.tunnel[a..e].to_vec(),
                        knoten: s.knoten.iter().filter(|k| (a..e).contains(&(k.0 as usize))).map(|k| (k.0 - a as u32, k.1)).collect(),
                        ..s.clone()
                    });
                } else {
                    fort.extend(&s.punkte[a..e]);
                }
                a = (e..zu.len()).find(|&i| !zu[i]).unwrap_or(zu.len());
            }
            fort.extend((0..n).filter(|&i| zu[i]).map(|i| s.punkte[i]));
            if teile.is_empty() {
                self.strassen[nr].punkte.clear();
                continue;
            }
            self.strassen[nr] = teile.remove(0);
            neu.append(&mut teile);
        }
        self.strassen.append(&mut neu);
        // (those of which nothing is left go; a tunnel says which road it is of)
        let mut wohin = Vec::with_capacity(self.strassen.len());
        let mut n = 0u32;
        for s in &self.strassen {
            wohin.push(n);
            n += u32::from(!s.punkte.is_empty());
        }
        self.strassen.retain(|s| !s.punkte.is_empty());
        for t in &mut self.tunnel {
            t.strasse = wohin[t.strasse as usize];
        }
        self.bruecken.retain(|b| !matches!(b.klasse, Klasse::Waldweg | Klasse::Feldweg | Klasse::Weg) || !fort.contains(&b.linie[b.linie.len() / 2].0));
    }

    /// where another road lies beside a road's bridge as high as its deck (on its right, on its left)
    fn offen(&self, b: &Bruecke) -> [Vec<[f32; 2]>; 2] {
        let mut v: [Vec<[f32; 2]>; 2] = Default::default();
        let m = b.linie[b.linie.len() / 2].0;
        let eigen = self.korb.an(m.0, m.1).iter().map(|&t| &self.stuecke[t as usize]).find(|t| t.klasse == b.klasse && (t.a == m || t.b == m)).map(|t| t.strasse);
        if !b.klasse.strasse() || eigen.is_none() {
            return v;
        }
        let lang = b.lang();
        let n = (lang / 0.5) as usize + 1;
        for i in 0..=n {
            let s = lang * i as f32 / n as f32;
            let (p, y, hin) = b.an(s);
            for (seite, z) in [(0, 1.0f32), (1, -1.0)] {
                let q = z * (b.halb - 0.2);
                let p = (p.0 - hin.1 * q, p.1 + hin.0 * q);
                let da = self.korb.an(p.0, p.1).iter().any(|&t| {
                    let t = &self.stuecke[t as usize];
                    let l = lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1);
                    Some(t.strasse) != eigen && !t.tunnel && t.klasse.strasse() && l[0] < (t.halb + 0.3) * (t.halb + 0.3) && (t.y[0] + (t.y[1] - t.y[0]) * l[1] - y).abs() < 1.5
                });
                if da {
                    match v[seite].last_mut() {
                        Some(o) if s - o[1] < 2.0 => o[1] = s,
                        _ => v[seite].push([s, s]),
                    }
                }
            }
        }
        v
    }

    /// a deck whose last point lies on another road ends at that one's edge
    fn ab_rand(&self, raster: &Raster, deck: &mut Vec<(P, f32)>) {
        let Some(&(q, y)) = deck.last() else { return };
        let auf = raster.zellen([q.0, q.1, q.0, q.1]).flat_map(|z| &raster.v[z]).map(|&t| &self.stuecke[t as usize]).find(|t| {
            let l = lot(q.0, q.1, t.a.0, t.a.1, t.b.0, t.b.1);
            t.klasse.strasse() && !t.tunnel && l[0] < 1.0 && (t.y[0] + (t.y[1] - t.y[0]) * l[1] - y).abs() < 0.6
        });
        let Some(t) = auf else { return };
        let l = weit(t.a, t.b).max(0.01);
        let u = ((t.b.0 - t.a.0) / l, (t.b.1 - t.a.1) / l);
        let quer = |p: P| ((p.0 - t.a.0) * u.1 - (p.1 - t.a.1) * u.0).abs();
        let r = t.halb + 0.6;
        // (never more than a few of its points: beside the other for longer it stays as it is)
        let Some(i) = (1..deck.len().min(4)).find(|i| quer(deck[deck.len() - 1 - i].0) > r) else { return };
        let (innen, aussen) = (deck[deck.len() - i], deck[deck.len() - 1 - i]);
        let (a, b) = (quer(innen.0), quer(aussen.0));
        let k = ((r - a) / (b - a).max(0.01)).clamp(0.0, 1.0);
        deck.truncate(deck.len() - i);
        deck.push(((innen.0 .0 + (aussen.0 .0 - innen.0 .0) * k, innen.0 .1 + (aussen.0 .1 - innen.0 .1) * k), innen.1 + (aussen.1 - innen.1) * k));
    }

    /// a junction on a way that lies already: its number, where, how high
    pub(crate) fn knoten_auf(&mut self, strasse: usize, p: P) -> (u32, P, f32) {
        let nr = self.knoten;
        let s = &mut self.strassen[strasse];
        let mut l = Linie { p: core::mem::take(&mut s.punkte), knoten: core::mem::take(&mut s.knoten), ..Linie::default() };
        let (alt, mut zahl) = (l.p.len(), nr);
        let (k, q) = crate::trassen::knoten_auf(&mut l, p, &mut zahl);
        self.knoten = zahl;
        s.punkte = l.p;
        s.knoten = l.knoten;
        let i = s.punkte.iter().position(|x| *x == q).unwrap_or(0);
        if s.punkte.len() > alt {
            // (its height, what it is there: between its neighbours)
            let t = weit(s.punkte[i - 1], q) / weit(s.punkte[i - 1], s.punkte[i + 1]).max(0.01);
            let y = s.y[i - 1] + (s.y[i] - s.y[i - 1]) * t;
            s.y.insert(i, y);
            let (b, u) = (s.bruecke[i - 1] && s.bruecke[i], s.tunnel[i - 1] && s.tunnel[i]);
            s.bruecke.insert(i, b);
            s.tunnel.insert(i, u);
        }
        (k, q, s.y[i])
    }

    /// no pier stands on a way below its bridge: beside it, or between a motorway's two halves (`auch`: what else is in the way of one at a place under
    /// a deck so high)
    pub(crate) fn pfeiler_frei(&mut self, auch: &dyn Fn(P, f32) -> bool) {
        let mut neu: Vec<(usize, Vec<f32>)> = Vec::new();
        for (nr, b) in self.bruecken.iter().enumerate().filter(|b| b.1.luecke.is_none() && !b.1.pfeiler.is_empty()) {
            let frei = |s: f32| {
                let (p, y, hin) = b.an(s);
                [-1.0f32, -0.5, 0.0, 0.5, 1.0].iter().all(|q| {
                    let q = q * (0.72 * b.halb + 0.3);
                    let p = (p.0 - hin.1 * q, p.1 + hin.0 * q);
                    !auch(p, y) && self.korb.an(p.0, p.1).iter().all(|&t| {
                        let t = &self.stuecke[t as usize];
                        let l = lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1);
                        let d = sqrt_fast(l[0]);
                        let h = y - (t.y[0] + (t.y[1] - t.y[0]) * l[1]);
                        t.tunnel || h < 2.5 || d > t.halb + 0.5 + b.fuss(h) || t.klasse == Klasse::Autobahn && d < 0.7
                    })
                })
            };
            if b.pfeiler.iter().all(|&s| frei(s)) {
                continue;
            }
            let lang = b.lang();
            let feld = lang / (b.pfeiler.len() + 1) as f32;
            let mut v: Vec<f32> = b.pfeiler.iter().copied().filter(|&s| frei(s)).collect();
            // (new ones where a span has become too long, near its middle)
            for _ in 0..24 {
                let mut x = vec![0.0];
                x.extend(&v);
                x.push(lang);
                let platz = |w: &[f32]| { let (a, b) = (w[0], w[1]); let m = 0.5 * (a + b); (0..(0.5 * (b - a) - 5.0).max(0.0) as i32).flat_map(|d| [m + d as f32, m - d as f32]).find(|&s| frei(s)) };
                let Some(s) = x.windows(2).filter(|w| w[1] - w[0] > 1.45 * feld).find_map(platz) else { break };
                v.push(s);
                v.sort_unstable_by(f32::total_cmp);
            }
            neu.push((nr, v));
        }
        for (nr, v) in neu {
            self.bruecken[nr].pfeiler = v;
        }
    }

    /// no bridge is blown up where another way lies on it (two that meet on it, or right before it): that one would still carry over the gap
    fn luecken(&mut self) {
        let mut heil = Vec::new();
        for (nr, b) in self.bruecken.iter().enumerate() {
            let Some([von, bis]) = b.luecke else { continue };
            let m = b.linie[b.linie.len() / 2].0;
            let Some(eigen) = self.korb.an(m.0, m.1).iter().find(|&&t| { let t = &self.stuecke[t as usize]; t.klasse == b.klasse && (t.a == m || t.b == m) }).map(|&t| self.stuecke[t as usize].strasse) else { continue };
            let mut weg = 0.0;
            for w in b.linie.windows(2) {
                let l = weit(w[0].0, w[1].0);
                let m = ((w[0].0.0 + w[1].0.0) * 0.5, (w[0].0.1 + w[1].0.1) * 0.5);
                let y = 0.5 * (w[0].1 + w[1].1);
                if weg + l > von && weg < bis && self.korb.an(m.0, m.1).iter().any(|&t| {
                    let t = &self.stuecke[t as usize];
                    let q = lot(m.0, m.1, t.a.0, t.a.1, t.b.0, t.b.1);
                    let r = t.halb + b.halb;
                    t.strasse != eigen && !t.tunnel && q[0] < r * r && (t.y[0] + (t.y[1] - t.y[0]) * q[1] - y).abs() < 3.0
                }) {
                    heil.push(nr);
                    break;
                }
                weg += l;
            }
        }
        for nr in heil {
            self.bruecken[nr].luecke = None;
        }
    }

    /// (a place's own road out: it never goes through a tunnel)
    fn legen(&mut self, f: &Feld, w: &Wasser, salz: u32, lage: &mut Lage, linie: &Linie) {
        self.legen_auf(f, w, salz, lage, linie, dicht(f, salz, linie), false);
    }

    fn legen_auf(&mut self, f: &Feld, w: &Wasser, salz: u32, lage: &mut Lage, linie: &Linie, (p, wurde, grund): Dicht, bohren: bool) {
        let (klasse, rampe) = (linie.klasse, linie.rampe);
        let halb_eigen = linie.halb();
        let knoten: Vec<(u32, u32)> = linie.knoten.iter().map(|k| (wurde[k.0 as usize], k.1)).collect();
        let raster = &mut lage.raster;
        let n = p.len();
        if n < 2 {
            return;
        }
        let mut weg = vec![0.0f32; n];
        for i in 1..n {
            weg[i] = weg[i - 1] + weit(p[i], p[i - 1]);
        }
        let steil = klasse.steil();
        let mut y: Vec<f32> = grund.iter().map(|g| g + if klasse == Klasse::Waldweg { 0.08 } else { 0.25 }).collect();
        // ---- even: the mean over a stretch that is long where the class is
        let lang = match klasse { Klasse::Bahn => 26, Klasse::Autobahn => 20, Klasse::Haupt => 7, Klasse::Neben => 4, _ => 2 };
        for _ in 0..3 {
            let mut summe = vec![0.0f64; n + 1];
            for i in 0..n {
                summe[i + 1] = summe[i] + y[i] as f64;
            }
            for (i, v) in y.iter_mut().enumerate() {
                let r = lang.min(i).min(n - 1 - i);
                *v = ((summe[i + r + 1] - summe[i - r]) / (2 * r + 1) as f64) as f32;
            }
        }
        // ---- not too steep: half way between the lowest line over all of it and the highest one under it (as much is cut as is filled;
        // where it stays far below the ground a tunnel comes of it, far above it a viaduct)
        // (a forest road on stilts is nonsense: rather steeper then)
        let (mut s, hoechstens) = match klasse { Klasse::Bahn => (1.15f32, 100.0f32), Klasse::Autobahn => (1.15, 30.0), Klasse::Haupt => (1.3, 18.0), Klasse::Neben => (1.4, 7.0), Klasse::Waldweg => (1.9, 4.0), _ => (1.5, 6.0) };
        // (a railway rather cuts than stands on pillars)
        let hebung = match klasse { Klasse::Bahn => 0.38, Klasse::Waldweg => 0.36, _ => 0.5 };
        // (three in a hundred and no more for a train)
        // (a forest road where the mountain is too steep for it: rather a cutting than steeper than a lorry climbs)
        let am_steilsten = if klasse == Klasse::Bahn { BAHN_STEIL / steil } else if klasse >= Klasse::Weg { 0.235 / steil } else { f32::MAX };
        s = s.min(am_steilsten);
        let roh = y.clone();
        for _ in 0..6 {
            let (oben, unten) = (kegel(&roh, &weg, s * steil, true), kegel(&roh, &weg, s * steil, false));
            for i in 0..n {
                y[i] = unten[i] + hebung * (oben[i] - unten[i]);
            }
            // (steeper still where a forest road would else stand on a viaduct)
            let hoch = (0..n).map(|i| y[i] - grund[i]).fold(0.0f32, f32::max);
            let doch = klasse == Klasse::Waldweg && hoch > 9.0;
            if s >= am_steilsten && !doch || hoch < hoechstens {
                break;
            }
            s = if doch { 1.3 * s } else { (1.3 * s).min(am_steilsten) };
        }
        // (the great ones: the line that costs least to build, all of it in view.  What it must keep to it hears in a second go)
        // (beyond the region's edge nobody bores one)
        let mut drinnen: Vec<bool> = p.iter().map(|p| bohren && p.1.abs() < Z1 - 60.0).collect();
        // (nor do roads meet inside a mountain)
        if klasse.strasse() && klasse != Klasse::Autobahn {
            for &(i, _) in &knoten {
                for j in (0..n).filter(|&j| (weg[j] - weg[i as usize]).abs() < 42.0) {
                    drinnen[j] = false;
                }
            }
        }
        let gross = matches!(klasse, Klasse::Bahn | Klasse::Autobahn | Klasse::Haupt | Klasse::Neben) && !rampe && n > 24;
        let schon: Vec<(usize, f32)> = knoten.iter().filter(|k| !lage.y[k.1 as usize].is_nan()).map(|k| (k.0 as usize, lage.y[k.1 as usize])).collect();
        if gross {
            s = match klasse { Klasse::Bahn => am_steilsten, Klasse::Autobahn => 1.3, Klasse::Haupt => 1.8, _ => 1.85 };
            y = crate::gradiente::gradiente(&weg, &grund, s * steil, crate::gradiente::kosten(klasse), &schon, &[], &drinnen);
        }
        let s = s;
        // ---- what it crosses: water, better ways
        let mut ueber = vec![0u8; n];
        let mut mindest: Vec<(usize, f32)> = Vec::new();
        let mut fest: Vec<(usize, f32)> = Vec::new();
        let mut schranken: Vec<(usize, Uebergang)> = Vec::new();
        let mut hoch_ueber: Vec<usize> = Vec::new();
        // (where it goes under a viaduct: which point, how high that one is, how far to both sides)
        let mut unter: Vec<(usize, f32, f32)> = Vec::new();
        for i in 0..n {
            if let Some([d, ys, halb]) = w.fluss(p[i].0, p[i].1) {
                // (deep under a stream is a tunnel)
                if y[i] < ys - 9.0 {
                    continue;
                }
                if halb > 1.5 && d < 3.0 + 0.12 * halb {
                    ueber[i] |= 1;
                    mindest.push((i, ys + if halb > 40.0 { 6.0 } else { 1.7 + 0.06 * halb }));
                } else if halb <= 1.5 && d < 3.0 {
                    mindest.push((i, ys + 0.8));
                }
            }
        }
        for i in 1..n {
            let (a, b) = (p[i - 1], p[i]);
            let mut gesehen: Vec<u32> = Vec::new();
            for z in raster.zellen([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                for &t in &raster.v[z] {
                    if gesehen.contains(&t) {
                        continue;
                    }
                    gesehen.push(t);
                    let s = self.stuecke[t as usize];
                    let Some((q, u)) = kreuzt(a, b, s.a, s.b) else { continue };
                    let ys = s.y[0] + (s.y[1] - s.y[0]) * u;
                    // (over a tunnel lies the mountain; and it goes through one itself, far below)
                    let k = if q < 0.5 { i - 1 } else { i };
                    if s.tunnel && grund[k] > ys + 7.5 && y[k] > ys + UEBER_TUNNEL || y[k] < ys - 9.0 && grund[k] > y[k] + 9.0 {
                        continue;
                    }
                    // (under a viaduct)
                    if s.bruecke && y[k] < ys - 6.0 && grund[k] < ys - 6.0 {
                        unter.push((k, ys, s.halb + 9.0));
                        continue;
                    }
                    let ende = rampe || weg[i] < 26.0 || weg[n - 1] - weg[i] < 26.0;
                    let hoch = match s.klasse {
                        Klasse::Autobahn if !ende => Some(6.4),
                        // (right before a town there is no room for ramps: a level crossing)
                        // (a slip road: it runs beside a motorway the way goes over anyhow)
                        _ if s.klasse != Klasse::Bahn && !ende && klasse != Klasse::Bahn && self.strassen[s.strasse as usize].rampe => Some(6.0),
                        Klasse::Bahn if klasse <= Klasse::Haupt && !ende && (klasse == Klasse::Bahn || weg[i].min(weg[n - 1] - weg[i]) > 190.0) => Some(7.2),
                        _ => None,
                    };
                    // (through the mountain itself: over the other's roof)
                    if let Some(h) = hoch.map(|h: f32| if s.tunnel { h.max(UEBER_TUNNEL) } else { h }) {
                        hoch_ueber.push(k);
                        // (how far the deck goes: the other's width, more where they cross at a sharp angle)
                        let (r, v) = ((b.0 - a.0, b.1 - a.1), (s.b.0 - s.a.0, s.b.1 - s.a.1));
                        let sinus = ((r.0 * v.1 - r.1 * v.0).abs() / (weit(a, b) * weit(s.a, s.b)).max(0.01)).max(0.3);
                        let halb = (s.halb + 5.0) / sinus;
                        for j in 0..n {
                            if (weg[j] - weg[k]).abs() < halb {
                                ueber[j] |= 2;
                                mindest.push((j, ys + h));
                            }
                        }
                    } else {
                        if s.klasse == Klasse::Bahn && klasse != Klasse::Bahn {
                            let l = weit(a, b).max(0.01);
                            schranken.push((k, Uebergang { ort: (a.0 + (b.0 - a.0) * q, a.1 + (b.1 - a.1) * q), hin: ((b.0 - a.0) / l, (b.1 - a.1) / l), y: ys, halb: halb_eigen }));
                        } else {
                            fest.push((k, ys));
                        }
                    }
                }
            }
        }
        // (a crossing just before a motorway's bridge: the road is up already, it goes over the railway too)
        let mut eben: Vec<(usize, Uebergang)> = Vec::new();
        for (k, u) in schranken {
            // (not where it must be down at a junction right behind the rails: up there it could not come)
            let unten = knoten.iter().any(|q| !lage.y[q.1 as usize].is_nan() && lage.y[q.1 as usize] < u.y + 4.0 && (weg[q.0 as usize] - weg[k]).abs() < 7.6 / (1.3 * s * steil));
            if !unten && hoch_ueber.iter().any(|&h| (weg[h] - weg[k]).abs() < 230.0) {
                for j in 0..n {
                    if (weg[j] - weg[k]).abs() < 9.0 {
                        ueber[j] |= 2;
                        mindest.push((j, u.y + 7.2));
                    }
                }
            } else {
                // (level over the rails: the points before and behind them)
                fest.extend([(k, u.y), (if k + 1 < n { k + 1 } else { k }, u.y), (k.saturating_sub(1), u.y)]);
                eben.push((k, u));
            }
        }
        // (its ends on another way lie at that one's height)
        if !rampe {
            for k in [0, n - 1] {
                let q = p[k];
                if [0.0, OST].iter().any(|ox| weit(q, (ox + AUSFAHRT.0, AUSFAHRT.1)) < 0.5) {
                    fest.push((k, AUSFAHRT_Y + BETT));
                    continue;
                }
                let mut best = (14.0f32 * 14.0, 0.0);
                for z in raster.zellen([q.0 - 14.0, q.1 - 14.0, q.0 + 14.0, q.1 + 14.0]) {
                    for &t in &raster.v[z] {
                        let s = &self.stuecke[t as usize];
                        let l = lot(q.0, q.1, s.a.0, s.a.1, s.b.0, s.b.1);
                        if l[0] < best.0 && !s.tunnel && s.klasse != Klasse::Autobahn && (s.klasse == Klasse::Bahn) == (klasse == Klasse::Bahn) {
                            best = (l[0], s.y[0] + (s.y[1] - s.y[0]) * l[1]);
                        }
                    }
                }
                if best.0 < 14.0 * 14.0 {
                    fest.push((k, best.1));
                } else if klasse != Klasse::Bahn && klasse != Klasse::Autobahn {
                    // (where a place's street takes over, on the ground; first in the list: what it crosses matters more)
                    let mut h = y[k].clamp(grund[k] - 0.4, grund[k] + 0.6);
                    // (right beside a railway on its bank: so high that the street, which goes on over the rails there, can climb to them)
                    let gleis = raster.zellen([q.0 - 45.0, q.1 - 45.0, q.0 + 45.0, q.1 + 45.0]).flat_map(|z| &raster.v[z]).map(|&t| &self.stuecke[t as usize]).filter(|t| t.klasse == Klasse::Bahn && !t.tunnel && !t.bruecke).map(|t| {
                        let l = lot(q.0, q.1, t.a.0, t.a.1, t.b.0, t.b.1);
                        (sqrt_fast(l[0]), t.y[0] + (t.y[1] - t.y[0]) * l[1])
                    }).min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((d, g)) = gleis.filter(|g| g.0 < 45.0 && (g.1 - h).abs() < 7.0) {
                        h = h.clamp(g - 0.08 * (d - 4.0).max(0.0), g + 0.08 * (d - 4.0).max(0.0));
                    }
                    fest.insert(0, (k, h));
                }
            }
        }
        // (at a junction exactly as high as what lies there already)
        for &(i, k) in &knoten {
            let y = lage.y[k as usize];
            if !y.is_nan() {
                fest.push((i as usize, y));
            }
        }
        fest.extend(linie.fest.iter().map(|x| (wurde[x.0 as usize] as usize, x.1)));
        for &(i, k) in &knoten {
            if let Some(&h) = lage.hoch.get(k as usize).filter(|h| **h > f32::MIN && lage.y[k as usize].is_nan()) {
                mindest.push((i as usize, h));
            }
        }
        // (up to where it must be at least, and down again on both sides; if that lifts it into a viaduct it was to pass under, over that one too)
        loop {
            if gross {
                y = crate::gradiente::gradiente(&weg, &grund, s * steil, crate::gradiente::kosten(klasse), &fest, &mindest, &drinnen);
            }
            let mut m = vec![f32::MIN; n];
            for &(i, h) in &mindest {
                m[i] = m[i].max(h);
            }
            let auf = kegel(&m, &weg, if gross { s } else { 0.75 * s } * steil, true);
            let Some(q) = unter.iter().position(|&(k, ys, _)| y[k].max(auf[k]) > ys - 5.4) else {
                for (v, h) in y.iter_mut().zip(auf) {
                    *v = v.max(h);
                }
                break;
            };
            let (k, ys, halb) = unter.swap_remove(q);
            hoch_ueber.push(k);
            for j in 0..n {
                if (weg[j] - weg[k]).abs() < halb {
                    ueber[j] |= 2;
                    mindest.push((j, ys + 6.4));
                }
            }
        }
        // (a line leaves another at a narrow angle: as long as it lies beside it, it lies as high)
        if klasse == Klasse::Bahn {
            let mut neben: Vec<(usize, f32)> = Vec::new();
            for &(i, k) in knoten.iter().filter(|k| !lage.y[k.1 as usize].is_nan()) {
                for j in (0..n).filter(|&j| j != i as usize && (weg[j] - weg[i as usize]).abs() < 320.0 && !mindest.iter().any(|m| m.0 == j)) {
                    let q = p[j];
                    let da = raster.zellen([q.0 - 14.0, q.1 - 14.0, q.0 + 14.0, q.1 + 14.0]).flat_map(|z| &raster.v[z]).map(|&t| &self.stuecke[t as usize]).filter(|t| t.klasse == Klasse::Bahn).map(|t| {
                        let l = lot(q.0, q.1, t.a.0, t.a.1, t.b.0, t.b.1);
                        (l[0], t.y[0] + (t.y[1] - t.y[0]) * l[1])
                    }).min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((_, h)) = da.filter(|d| d.0 < 14.0 * 14.0 && (d.1 - lage.y[k as usize]).abs() < 14.0) {
                        neben.push((j, h));
                    }
                }
            }
            let wo = fest.len() - knoten.iter().filter(|k| !lage.y[k.1 as usize].is_nan()).count().min(fest.len());
            fest.splice(wo..wo, neben);
        }
        // (level over the rails before all else: they cannot give way)
        if klasse != Klasse::Bahn {
            fest.extend(eben.iter().map(|e| (e.0, e.1.y)));
        }
        // (two that no road can both reach: the later one gives way)
        let mut gilt: Vec<(usize, f32)> = Vec::new();
        for &(i, m) in fest.iter().rev() {
            // (a train climbs three in a hundred and not a bit more)
            let (luft, mal) = if klasse == Klasse::Bahn { (0.002, 0.97 * s) } else { (0.05, if gross { s } else { 1.35 * s }) };
            if gilt.iter().all(|&(k, h)| (h - m).abs() < luft + mal * steil * (weg[k] - weg[i]).abs()) {
                gilt.push((i, m));
            }
        }
        // (through every one of them exactly: between the cones that stand on them and hang from them; smooth where they were cut)
        if !gilt.is_empty() {
            let (mut u, mut o) = (vec![f32::MIN; n], vec![f32::MAX; n]);
            for &(i, m) in &gilt {
                (u[i], o[i]) = (m, m);
            }
            for (k, neigung) in if gross { [s; 3] } else { [0.9 * s, 1.1 * s, 1.4 * s] }.into_iter().enumerate() {
                let (u, o) = (kegel(&u, &weg, neigung * steil, true), kegel(&o, &weg, neigung * steil, false));
                for i in 0..n {
                    y[i] = y[i].min(o[i]).max(u[i]);
                }
                for _ in 0..if k < 2 { 6 } else { 0 } {
                    let alt = y.clone();
                    for i in 1..n - 1 {
                        y[i] = 0.5 * alt[i] + 0.25 * (alt[i - 1] + alt[i + 1]);
                    }
                }
                if gross && k < 2 {
                    let (o, u) = (kegel(&y, &weg, s * steil, true), kegel(&y, &weg, s * steil, false));
                    y = o.iter().zip(u).map(|(a, b)| 0.5 * (a + b)).collect();
                }
            }
        }
        // (at a junction exactly as high, whatever its own ground says)
        for &(i, k) in &knoten {
            let d = lage.y[k as usize] - y[i as usize];
            if !d.is_nan() && d.abs() > 0.02 && klasse != Klasse::Bahn {
                // (as far as to the rails it crosses, no farther)
                let gleis = eben.iter().map(|e| (weg[e.0] - weg[i as usize]).abs()).fold(f32::MAX, f32::min);
                let weit = (d.abs() / 0.09).max(30.0).min((gleis - 13.0).max(7.0));
                for j in 0..n {
                    let q = (weg[j] - weg[i as usize]).abs();
                    if q < weit {
                        y[j] += d * (1.0 - smooth(0.0, weit, q));
                    }
                }
            }
        }
        // (whoever comes to a road that is there already comes to it level: a junction has no sill)
        for &(i, k) in &knoten {
            let (i, h) = (i as usize, lage.y[k as usize]);
            if h.is_nan() || (y[i] - h).abs() > 0.02 {
                continue;
            }
            for j in 0..n {
                let d = (weg[j] - weg[i]).abs();
                if klasse != Klasse::Bahn && d < 38.0 && (d < 1.0 || !fest.iter().any(|f| f.0 == j)) {
                    y[j] = h + (y[j] - h) * smooth(12.5, 38.0, d);
                }
            }
        }
        // (where it could not come down to the rails it goes over them)
        for (k, u) in eben {
            if y[k] - u.y > 2.5 {
                for j in 0..n {
                    if (weg[j] - weg[k]).abs() < 8.0 {
                        ueber[j] |= 2;
                    }
                }
            } else {
                self.uebergaenge.push(u);
            }
        }
        // ---- the tunnels: where a cutting would be too deep, and only as long as there is a mountain over all of its width.  A lane, a forest road never has one:
        // it ends before (wo_platz_ist)
        let deckung = match klasse { Klasse::Autobahn => 9.5, Klasse::Bahn => 9.0, _ => 8.4 };
        let klein = matches!(klasse, Klasse::Weg | Klasse::Waldweg | Klasse::Feldweg);
        let mut unter = vec![false; n];
        let berg: Vec<f32> = (0..n).map(|i| {
            if !drinnen[i] {
                return f32::MIN;
            }
            if grund[i] - y[i] < 0.8 * deckung {
                return grund[i] - y[i];
            }
            let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(n - 1)]);
            let l = weit(a, b).max(0.01);
            [0.0f32, 1.0, -1.0].iter().map(|q| {
                let q = q * (halb_eigen + 1.5) / l;
                let (x, z) = (p[i].0 - (b.1 - a.1) * q, p[i].1 + (b.0 - a.0) * q);
                w.bett(x, z, crate::form::genau(f, x, z, salz))
            }).fold(f32::MAX, f32::min) - y[i]
        }).collect();
        let mut i = 0;
        while i < n {
            if berg[i] < deckung {
                i += 1;
                continue;
            }
            let a = i;
            let mut b = i;
            while b + 1 < n && (b + 1..(b + 4).min(n)).any(|k| berg[k] > deckung) && berg[b + 1] > crate::wege::pruefen::DECKUNG + 0.3 {
                b += 1;
            }
            i = b + 1;
            // (a lane that people live at does not end there: an open cutting, however deep)
            if weg[b] - weg[a] < if klein { 0.0 } else { 58.0 } || rampe || klasse == Klasse::Weg {
                continue;
            }
            for k in a..=b {
                unter[k] = true;
                ueber[k] = 0;
            }
            if !klein {
                self.tunnel.push(Tunnel { klasse, linie: (a..=b).map(|k| (p[k], y[k])).collect(), halb: halb_eigen + 0.9, strasse: self.strassen.len() as u32, anfang: a > 0, ende: b + 1 < n, trifft: Vec::new(), offen: false });
            }
        }
        // ---- the bridges: over what lies below, on to where the ground comes up to them; over a deep valley too
        let taeler = matches!(klasse, Klasse::Autobahn | Klasse::Haupt | Klasse::Bahn);
        // (so high a bank is; what is higher stands on piers.  Its reach: damm)
        let bank = damm_hoch(klasse);
        for i in 0..n {
            if y[i] - grund[i] > bank {
                ueber[i] |= 4;
            }
        }
        let mut auf = vec![false; n];
        let mut i = 0;
        while i < n {
            if ueber[i] == 0 {
                i += 1;
                continue;
            }
            let (mut a, mut b) = (i, i);
            while b + 1 < n && (ueber[b + 1] != 0 || b + 2 < n && ueber[b + 2] != 0) {
                b += 1;
            }
            i = b + 1;
            let weiter = if taeler { 6 } else { 2 };
            // (over a valley alone from bank to bank)
            let bis = if ueber[a..=b].iter().all(|u| u & 3 == 0) { 0.45 * bank } else { 1.6 };
            for _ in 0..weiter {
                if a > 0 && y[a - 1] - grund[a - 1] > bis { a -= 1; }
                if b + 1 < n && y[b + 1] - grund[b + 1] > bis { b += 1; }
            }
            (a, b) = (a.saturating_sub(1), (b + 1).min(n - 1));
            let alles = ueber[a..=b].iter().fold(0, |s, u| s | u);
            if weg[b] - weg[a] < 4.0 {
                continue;
            }
            for v in &mut auf[a..=b] {
                *v = true;
            }
            // (where it leaves another road its deck begins at that one's edge)
            let mut deck: Vec<(P, f32)> = (a..=b).map(|k| (p[k], y[k])).collect();
            for ende in [a == 0, b == n - 1] {
                deck.reverse();
                if ende && klasse.strasse() && !rampe {
                    self.ab_rand(raster, &mut deck);
                }
            }
            if deck.len() < 2 {
                continue;
            }
            self.bruecken.push(bruecke(klasse, deck, alles, (a..=b).map(|k| y[k] - grund[k]).fold(0.0, f32::max), rampe, halb_eigen, salz));
        }
        // ---- into the net
        for i in 1..n {
            let nr = self.stuecke.len() as u32;
            let (a, b) = (p[i - 1], p[i]);
            self.stuecke.push(Stueck { a, b, y: [y[i - 1], y[i]], klasse, halb: halb_eigen, bruecke: auf[i] && auf[i - 1], tunnel: unter[i] && unter[i - 1], strasse: self.strassen.len() as u32, mund: [i > 1 && unter[i - 1] && unter[i - 2], i + 1 < n && unter[i] && unter[i + 1]] });
            for z in raster.zellen([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                raster.v[z].push(nr);
            }
        }
        for &(i, k) in &knoten {
            if lage.y[k as usize].is_nan() {
                lage.y[k as usize] = y[i as usize];
            }
        }
        self.strassen.push(Strasse { klasse, halb: halb_eigen, gleise: linie.gleise.max(1), knoten, punkte: p, y, bruecke: auf, tunnel: unter, rampe, keil: linie.keil });
    }

    /// where main roads cross a motorway: slip roads; where two motorways cross: a clover leaf -> line, its heights at both ends
    /// how far the edge of the nearest way is (f32::MAX: none within some 20 m)
    pub fn nah(&self, x: f32, z: f32, _weit: f32) -> f32 {
        let mut best = f32::MAX;
        for &n in self.korb.an(x, z) {
            let t = &self.stuecke[n as usize];
            if t.tunnel {
                continue;
            }
            best = best.min(sqrt_fast(lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1)[0]) - t.halb);
        }
        best
    }

    /// the ground with the ways' banks and cuttings (`bach`: how far a brook's edge is there, f32::MAX: far)
    pub fn damm(&self, x: f32, z: f32, h: f32, bach: &dyn Fn() -> f32) -> f32 {
        // (the better way rules where two lie: a lane on its bridge leaves the motorway's ground alone)
        let mut best: Option<(Klasse, f32, f32, u32)> = None;
        // (the nearest of another road: between two that meet the corner is even too, as round as wheels ask for)
        let mut zweite: Option<(f32, f32, u32, Klasse)> = None;
        // (under a bridge's deck the ground stays below it: a slope at its end does not come up through it)
        let mut unter = f32::MAX;
        let hier = self.korb.an(x, z);
        // (over a tunnel no cutting beside it takes the hill away: so high it stays)
        let mut dach = f32::MIN;
        // (whose tunnel's mouth it lies behind: that road's cutting ends there, behind it stands the hill)
        let hinter = hier.iter().map(|&n| &self.stuecke[n as usize]).find(|t| !t.tunnel && (t.mund[0] || t.mund[1]) && {
            let (m, von) = if t.mund[1] { (t.b, t.a) } else { (t.a, t.b) };
            let l = weit(m, von).max(0.01);
            let u = ((m.0 - von.0) / l, (m.1 - von.1) / l);
            let (rein, quer) = ((x - m.0) * u.0 + (z - m.1) * u.1, (x - m.0) * u.1 - (z - m.1) * u.0);
            rein > 0.0 && rein < 46.0 && quer.abs() < 40.0
        }).map(|t| t.strasse);
        for &n in hier {
            let t = &self.stuecke[n as usize];
            if t.tunnel {
                let q = lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1);
                if q[0] < (t.halb + 3.0) * (t.halb + 3.0) {
                    dach = dach.max(t.y[0] + (t.y[1] - t.y[0]) * q[1] + 7.9);
                }
                continue;
            }
            if Some(t.strasse) == hinter {
                continue;
            }
            let q = lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1);
            if t.bruecke {
                let d = sqrt_fast(q[0]) - t.halb;
                if d < 2.0 && q[1] > 0.0 && q[1] < 1.0 {
                    unter = unter.min(t.y[0] + (t.y[1] - t.y[0]) * q[1] - 0.30 + 0.4 * d.max(0.0));
                }
                continue;
            }
            // (its cutting ends at a tunnel's mouth: behind it stands the hill)
            if t.mund[0] && q[1] <= 0.0 || t.mund[1] && q[1] >= 1.0 {
                continue;
            }
            let d = sqrt_fast(q[0]) - t.halb - if t.klasse == Klasse::Waldweg { 0.4 } else { 0.8 };
            if d < damm_weit(t.klasse) {
                let y = t.y[0] + (t.y[1] - t.y[0]) * q[1];
                // (on whose own surface it lies; then the better)
                let da = |b: (Klasse, f32, f32, u32)| if (d <= -0.8) != (b.1 <= -0.8) { d <= -0.8 } else if d <= 0.0 && b.1 <= 0.0 { t.klasse < b.0 || (t.klasse == b.0 && d < b.1) } else { d < b.1 };
                if best.is_none_or(da) {
                    if let Some(b) = best && b.3 != t.strasse && zweite.is_none_or(|z| b.1 < z.0 || z.2 == t.strasse) {
                        zweite = Some((b.1, b.2, b.3, b.0));
                    }
                    best = Some((t.klasse, d, y, t.strasse));
                } else if best.is_some_and(|b| b.3 != t.strasse) && zweite.is_none_or(|z| d < z.0) {
                    zweite = Some((d, y, t.strasse, t.klasse));
                }
            }
        }
        let Some((klasse, d, y, wer)) = best else { return h.min(unter) };
        let (mut d, mut y) = (d, y - BETT);
        if let Some((e, v, _, andere)) = zweite.filter(|z| z.2 != wer && d > 0.0 && (z.1 - BETT - y).abs() < 1.2) {
            let rund = if klasse <= Klasse::Neben { 26.0 } else { 12.0 };
            // (it ends where the other one's reach does, not at a step there)
            let k = (rund - (e - d)).max(0.0) / rund * smooth(damm_weit(andere), damm_weit(andere) - 7.0, e);
            y += (v - BETT - y) * 0.5 * k;
            d -= 0.25 * rund * k * k;
        }
        if d <= 0.0 {
            return y.min(unter);
        }
        let reicht = damm_weit(klasse);
        let g = smooth(0.66 * reicht, reicht, d);
        let mut a = boeschung(klasse, d, y, h, bach);
        // (a slip road beside its motorway: two banks in one, the higher one is what one sees.  Else the ground jumped where the one's round edge met the other's
        // straight one)
        if let Some((e, v, _, andere)) = zweite.filter(|z| z.2 != wer && z.0 > 0.0 && (z.3 == Klasse::Autobahn) != (klasse == Klasse::Autobahn) && (z.1 - BETT - y).abs() < 1.2) {
            let b = boeschung(andere, e, v - BETT, h, bach);
            if b > a {
                a += (b - a) * smooth(0.0, 0.6, b - h);
            }
        }
        (a + (h - a) * g).max(dach.min(h)).min(unter)
    }
}

/// what a way's bank or cutting makes of the ground h, d m beside its edge, which lies at y
fn boeschung(klasse: Klasse, d: f32, y: f32, h: f32, bach: &dyn Fn() -> f32) -> f32 {
    let frei = BOESCHUNG * d;
    // (a great road's bank: its edge is round, so that nothing long sits down on it; at its foot a trough for the water)
    let (rund, mulde) = match klasse { Klasse::Autobahn => (5.6, 0.36), Klasse::Haupt => (2.6, 0.0), _ => (0.0, 0.0) };
    let hinab = if d < rund { 0.5 * BOESCHUNG * d * d / rund } else { frei - 0.5 * BOESCHUNG * rund };
    let mut a = h.clamp(y - hinab, y + frei);
    if mulde > 0.0 && h < y + 0.2 {
        let t = (hinab - (y - h)) / BOESCHUNG + 0.2;
        let mut s = if t > 0.0 && t < MULDE_BREIT { 4.0 * t * (MULDE_BREIT - t) / (MULDE_BREIT * MULDE_BREIT) } else { 0.0 };
        s *= s;
        // (a brook close behind it: the trough runs into it, no ridge stands between the two)
        if t > 0.5 * MULDE_BREIT && d < 26.0 {
            let k = smooth(9.0, 5.5, bach()) * smooth(26.0, 20.0, d);
            s = s.max(k * (1.0 + 0.09 * (t - 0.5 * MULDE_BREIT)));
        }
        a -= mulde * s * smooth(0.2, 0.9, y - h);
    }
    a
}

/// a line's points, no farther than 10 m from each other; which of them each of its own became; the ground at each
type Dicht = (Vec<P>, Vec<u32>, Vec<f32>);

fn dicht(f: &Feld, salz: u32, linie: &Linie) -> Dicht {
    let roh = &linie.p;
    let mut p: Vec<P> = vec![roh[0]];
    let mut wurde: Vec<u32> = vec![0];
    for t in roh.windows(2) {
        let l = weit(t[0], t[1]);
        let n = (l / 10.0) as usize + 1;
        if l > 0.05 {
            for i in 1..n {
                let s = i as f32 / n as f32;
                p.push((t[0].0 + (t[1].0 - t[0].0) * s, t[0].1 + (t[1].1 - t[0].1) * s));
            }
            p.push(t[1]);
        }
        wurde.push(p.len() as u32 - 1);
    }
    let grund = p.iter().map(|&q| crate::form::genau(f, q.0, q.1, salz)).collect();
    (p, wurde, grund)
}

/// A piece of railway between two others that lie already, one so much higher than the other that no train climbs from here to there: the third side of a
/// triangle.  Where both hang together by another way too it is not built
fn zu_steile_schiene(linien: &[Linie], i: usize, y: &[f32]) -> bool {
    let l = &linien[i];
    let n = l.p.len() as u32 - 1;
    let ende = |p: u32| l.knoten.iter().find(|k| k.0 == p).map(|k| k.1);
    let (Some(a), Some(b)) = (ende(0), ende(n)) else { return false };
    let lang: f32 = l.p.windows(2).map(|w| weit(w[0], w[1])).sum();
    if l.klasse != Klasse::Bahn || a == b || !((y[a as usize] - y[b as usize]).abs() > 0.80 * BAHN_STEIL * lang) {
        return false;
    }
    // ---- from the one junction to the other over the rest of the railway
    let (mut da, mut stapel) = (alloc::collections::BTreeSet::from([a]), vec![a]);
    while let Some(k) = stapel.pop() {
        for (_, o) in linien.iter().enumerate().filter(|o| o.0 != i && o.1.klasse == Klasse::Bahn && o.1.knoten.iter().any(|x| x.1 == k)) {
            stapel.extend(o.knoten.iter().map(|x| x.1).filter(|x| da.insert(*x)));
        }
    }
    da.contains(&b)
}

/// a train climbs so much at most
pub const BAHN_STEIL: f32 = 0.030;

/// how steep banks and cuttings are (29 degrees: grass holds, all that has tracks or six wheels climbs it)
pub const BOESCHUNG: f32 = 0.55;
/// so broad the trough at a motorway's foot is (m)
const MULDE_BREIT: f32 = 5.0;

/// so high a way's bank is at most (m): over a deeper hollow it stands on piers
fn damm_hoch(k: Klasse) -> f32 {
    match k { Klasse::Bahn => 13.0, Klasse::Autobahn => 11.0, _ => 9.0 }
}

/// so far beside a way (m) its banks and cuttings reach
fn damm_weit(k: Klasse) -> f32 {
    match k { Klasse::Bahn | Klasse::Autobahn => 34.0, Klasse::Haupt => 26.0, _ => 22.0 }
}

/// so far over a tunnel's floor another way passes: its hollow, its roof, the other's floor
const UEBER_TUNNEL: f32 = 9.6;

/// a line that crosses itself within some kilometres goes straight on there, if no other way meets it on the loop
fn ohne_schleifen(l: &mut Linie) {
    // ---- twice through the same junction
    l.knoten.sort_unstable();
    let mut n = 0;
    while n + 1 < l.knoten.len() {
        let (a, b) = (l.knoten[n], l.knoten[n + 1]);
        if a.1 == b.1 && b.0 > a.0 && b.0 - a.0 < 400 && l.fest.is_empty() {
            l.p.drain(a.0 as usize + 1..=b.0 as usize);
            l.knoten.remove(n + 1);
            for k in &mut l.knoten[n + 1..] {
                k.0 -= b.0 - a.0;
            }
        } else {
            n += 1;
        }
    }
    let mut i = 1;
    while i < l.p.len() {
        let (a, b) = (l.p[i - 1], l.p[i]);
        let k = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
        let treffer = (i + 2..l.p.len().min(i + 400)).rev().find_map(|j| {
            let (c, d) = (l.p[j - 1], l.p[j]);
            if c.0.max(d.0) < k[0] || c.0.min(d.0) > k[2] || c.1.max(d.1) < k[1] || c.1.min(d.1) > k[3] {
                return None;
            }
            kreuzt(a, b, c, d).map(|(t, _)| (j, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)))
        });
        if let Some((j, q)) = treffer && l.fest.is_empty() && !l.knoten.iter().any(|k| (i..j).contains(&(k.0 as usize))) {
            // (points i .. j - 1 are the loop: the crossing takes their place)
            l.p.splice(i..j, [q]);
            for k in l.knoten.iter_mut().filter(|k| k.0 as usize >= j) {
                k.0 -= (j - i) as u32 - 1;
            }
        }
        i += 1;
    }
}

/// a line that comes through one junction twice is two, parted on the way round: who comes to a junction finds its height there -> the second one
fn teilen(l: &mut Linie, nummern: &mut u32) -> Option<Linie> {
    let (a, b) = l.knoten.iter().enumerate().find_map(|(n, x)| l.knoten[..n].iter().find(|y| y.1 == x.1 && x.0 > y.0 + 1).map(|y| (y.0, x.0)))?;
    let mitte = (a + b) / 2;
    let (m, nr) = l.knoten.iter().copied().filter(|k| k.0 > a && k.0 < b).min_by_key(|k| k.0.abs_diff(mitte)).unwrap_or_else(|| {
        *nummern += 1;
        l.knoten.push((mitte, *nummern - 1));
        (mitte, *nummern - 1)
    });
    let mut z = Linie { klasse: l.klasse, p: l.p[m as usize..].to_vec(), knoten: vec![(0, nr)], gleise: l.gleise, rampe: l.rampe, keil: [0.0, l.keil[1]], fest: Vec::new() };
    z.knoten.extend(l.knoten.iter().filter(|k| k.0 > m).map(|k| (k.0 - m, k.1)));
    z.fest.extend(l.fest.iter().filter(|k| k.0 >= m).map(|k| (k.0 - m, k.1)));
    l.p.truncate(m as usize + 1);
    l.knoten.retain(|k| k.0 <= m);
    l.fest.retain(|k| k.0 <= m);
    l.keil[1] = 0.0;
    Some(z)
}

/// sorted lines (the better class first): within a class a line that ends on another one after it, else as they were
fn ordnen(linien: Vec<Linie>) -> Vec<Linie> {
    // (whose pieces lie where)
    let mut wo: Vec<(u32, u32)> = Vec::new();
    let mut stuecke: Vec<[f32; 4]> = Vec::new();
    for (n, l) in linien.iter().enumerate() {
        for (i, w) in l.p.windows(2).enumerate() {
            wo.push((n as u32, i as u32));
            stuecke.push([w[0].0.min(w[1].0) - 4.0, w[0].1.min(w[1].1) - 4.0, w[0].0.max(w[1].0) + 4.0, w[0].1.max(w[1].1) + 4.0]);
        }
    }
    let korb = Verzeichnis::mit(200.0, &stuecke);
    // ---- on which other line of its class does each end
    let auf: Vec<[Option<u32>; 2]> = linien.iter().enumerate().map(|(n, l)| {
        [l.p[0], l.p[l.p.len() - 1]].map(|e| {
            korb.an(e.0, e.1).iter().map(|&t| wo[t as usize]).filter(|&(m, i)| {
                let o = &linien[m as usize];
                let (a, b) = (o.p[i as usize], o.p[i as usize + 1]);
                // (inside of it: where two ends meet neither is the other's)
                m as usize != n && o.klasse == l.klasse && lot(e.0, e.1, a.0, a.1, b.0, b.1)[0] < 9.0 && weit(e, o.p[0]) > 12.0 && weit(e, o.p[o.p.len() - 1]) > 12.0
            }).map(|q| q.0).next()
        })
    }).collect();
    // ---- first those it waits for (a ring of them: whoever is met twice does not wait)
    let mut stand = vec![0u8; linien.len()];
    let mut folge: Vec<usize> = Vec::with_capacity(linien.len());
    for n in 0..linien.len() {
        let mut stapel = vec![(n, 0usize)];
        while let Some((k, i)) = stapel.pop() {
            if i == 0 {
                if stand[k] != 0 {
                    continue;
                }
                stand[k] = 1;
            }
            if i < 2 {
                stapel.push((k, i + 1));
                if let Some(m) = auf[k][i].filter(|&m| stand[m as usize] == 0) {
                    stapel.push((m as usize, 0));
                }
            } else {
                stand[k] = 2;
                folge.push(k);
            }
        }
    }
    let mut linien: Vec<Option<Linie>> = linien.into_iter().map(Some).collect();
    folge.into_iter().filter_map(|k| linien[k].take()).collect()
}

/// `oben`: the lowest line over all the heights that is nowhere steeper than s; else the highest one under them
pub(crate) fn kegel(y: &[f32], weg: &[f32], s: f32, oben: bool) -> Vec<f32> {
    let v = if oben { 1.0 } else { -1.0 };
    let mut o: Vec<f32> = y.iter().map(|h| v * h).collect();
    for i in 1..o.len() {
        o[i] = o[i].max(o[i - 1] - s * (weg[i] - weg[i - 1]));
    }
    for i in (1..o.len()).rev() {
        o[i - 1] = o[i - 1].max(o[i] - s * (weg[i] - weg[i - 1]));
    }
    for h in &mut o {
        *h *= v;
    }
    o
}

/// what stands there: by what it carries, how long it is, what lies below (bits: 1 water, 2 a way, 4 a valley), how high it is; some are blown up
fn bruecke(klasse: Klasse, linie: Vec<(P, f32)>, unten: u8, hoch: f32, rampe: bool, halb: f32, salz: u32) -> Bruecke {
    let l: f32 = linie.windows(2).map(|w| weit(w[0].0, w[1].0)).sum();
    let m = linie[linie.len() / 2].0;
    let wurf = |n: u32| rand01(m.0 as i32, m.1 as i32, salz ^ 0x2E0 ^ n);
    let wasser = unten & 1 == 1;
    let w = wurf(1);
    let art = match klasse {
        Klasse::Waldweg | Klasse::Feldweg if l < 26.0 => if w < 0.55 { Brueckenart::Holz } else { Brueckenart::Platte },
        _ if l < 13.0 => if w < 0.35 && klasse != Klasse::Autobahn && !rampe { Brueckenart::Steinbogen } else { Brueckenart::Platte },
        Klasse::Bahn => if w < 0.42 { Brueckenart::Steinbogen } else if w < 0.8 { Brueckenart::Fachwerk } else { Brueckenart::Balken },
        Klasse::Autobahn => if wasser && l > 150.0 && w < 0.4 { Brueckenart::Schraegseil } else { Brueckenart::Balken },
        _ if !wasser => Brueckenart::Balken,
        _ if l > 170.0 => if w < 0.35 { Brueckenart::Stahlbogen } else if w < 0.55 { Brueckenart::Schraegseil } else if w < 0.75 { Brueckenart::Fachwerk } else { Brueckenart::Balken },
        _ if l > 34.0 => if w < 0.30 { Brueckenart::Fachwerk } else if w < 0.62 { Brueckenart::Steinbogen } else if w < 0.72 { Brueckenart::Stahlbogen } else { Brueckenart::Balken },
        _ => if w < 0.5 { Brueckenart::Steinbogen } else { Brueckenart::Balken },
    };
    // (no span longer than a bridge layer's bridge reaches, but where cables or an arch carry it)
    // (a truss, an arch stands straight beside each span: in a bend it would cut through the way)
    let gerade = (1..linie.len().saturating_sub(1)).all(|i| {
        let (a, b) = (linie[i.saturating_sub(3)].0, linie[(i + 3).min(linie.len() - 1)].0);
        lot(linie[i].0 .0, linie[i].0 .1, a.0, a.1, b.0, b.1)[0] < 0.12 * 0.12
    });
    let art = if !gerade && matches!(art, Brueckenart::Fachwerk | Brueckenart::Stahlbogen) { Brueckenart::Balken } else { art };
    let feld = match art { Brueckenart::Platte | Brueckenart::Holz => 24.0, Brueckenart::Steinbogen => if hoch > 34.0 { (0.44 * hoch).min(30.0) } else { 15.0 }, Brueckenart::Balken => 21.0, Brueckenart::Fachwerk => 42.0, Brueckenart::Stahlbogen => 90.0, Brueckenart::Schraegseil => 110.0, Brueckenart::Durchlass => 9.0 };
    let n = (ceil(l / feld) as usize).max(1);
    let je = l / n as f32;
    let pfeiler: Vec<f32> = (1..n).map(|i| i as f32 * je).collect();
    // ---- blown up: over water, not the motorway's, more of them in the middle of the land where both sides meet
    let front = 1.0 - ((m.0 - 0.5 * OST) / 17_000.0).abs().min(1.0);
    let chance = match klasse { // (over the great river between both sides few are left)
        Klasse::Haupt | Klasse::Neben if l > 45.0 => 0.12 + 0.58 * front,
        Klasse::Haupt | Klasse::Neben => 0.10 + 0.30 * front, Klasse::Weg => 0.05 + 0.20 * front, _ => 0.0 }; // (none of the railway's: by train tanks get everywhere)
    let luecke = (wasser && !rampe && l > 7.0 && wurf(2) < chance).then(|| {
        if n == 1 && l <= 23.0 {
            [0.7, l - 0.7]
        } else {
            // (one span in the middle, no wider than 21 m)
            let k = n / 2;
            let (a, b) = (k as f32 * je, ((k + 1) as f32 * je).min(l));
            let m = 0.5 * (a + b);
            let h = (0.5 * (b - a) - 0.6).min(10.4);
            [m - h, m + h]
        }
    });
    let traegt = match klasse { Klasse::Autobahn | Klasse::Haupt | Klasse::Bahn => 100.0, Klasse::Neben => if wurf(3) < 0.25 { 30.0 } else { 80.0 }, _ => if wurf(3) < 0.5 { 24.0 } else { 60.0 } };
    Bruecke { klasse, art, linie, halb: halb + if klasse == Klasse::Bahn { 0.4 } else { 0.9 }, pfeiler, luecke, traegt, offen: Default::default() }
}

fn kasten(t: &Stueck, rand: f32) -> [f32; 4] {
    let r = t.halb + rand;
    [t.a.0.min(t.b.0) - r, t.a.1.min(t.b.1) - r, t.a.0.max(t.b.0) + r, t.a.1.max(t.b.1) + r]
}

/// (for tests and tools) every class
pub fn klassen() -> [Klasse; 7] {
    KLASSEN
}
