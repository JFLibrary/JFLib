//! Larger vehicles that were left behind, once everything else stands: lorries with their backs to halls and stores, coaches before stations and
//! hotels, a town's bus at its stop, a trailer behind a tractor, an excavator beside a crane, and on the motorways' hard shoulders whatever did not get
//! any farther.  Each only where there is room for it.  Nothing of the land is another for it: they come out of a hash of their own.
//!
//! What stands on a shoulder is a place of its own (`ist_streifen`: OrtArt::Einzel without an Einzelart), as a closed road is (sperren.rs).

use crate::noise::{hash2, unit};
use crate::orte::{Ort, OrtArt};
use crate::siedlung::geo::*;
use crate::typen::*;
use crate::wege::{Art, KEINER};
use crate::{Landstrich, Werk};
use alloc::string::String;
use alloc::vec::Vec;

const NAME: &str = "Standstreifen";
/// where a vehicle stands on a motorway's shoulder: so far from the middle (m)
pub const SCHULTER: f32 = 12.0;

/// half a vehicle's ground: across, along it (as game2_core autos.rs has the largest of each); None: something else
pub fn masse(a: Dingart) -> Option<P> {
    Some(match a {
        Dingart::Auto => (0.96, 2.66),
        Dingart::Lieferwagen => (1.02, 2.98),
        Dingart::Lastwagen => (1.25, 4.0),
        Dingart::Bus => (1.28, 6.1),
        Dingart::Traktor => (1.12, 2.12),
        Dingart::Anhaenger => (1.10, 2.70),
        Dingart::Wohnwagen => (1.12, 2.60),
        Dingart::Bagger => (1.25, 2.95),
        _ => return None,
    })
}

/// is a place such a piece of a shoulder
pub fn ist_streifen(o: &Ort) -> bool {
    o.art == OrtArt::Einzel && o.einzel.is_none() && o.name == NAME
}

/// what stands about in a place, by x: a thing, a tree, a piece of a fence with half its size; a vehicle as the box it is
struct Umher {
    punkte: Vec<Punkt>,
    /// what was put there since, a few
    neu: Vec<Punkt>,
}

type Punkt = (f32, f32, f32, Option<(P, P)>);

/// no thing is larger than this from its middle (m)
const WEIT: f32 = 7.0;

impl Umher {
    fn neu(b: &Bestand) -> Umher {
        let mut v: Vec<Punkt> = Vec::new();
        for d in &b.dinge {
            let r = match d.art {
                Dingart::Schuettgut => 5.0,
                Dingart::Container => 3.2,
                Dingart::Baukran | Dingart::Misthaufen | Dingart::Waescheleine => 2.6,
                Dingart::Gueterwagen | Dingart::Kesselwagen | Dingart::Flachwagen | Dingart::Lokomotive => WEIT,
                Dingart::Marktstand | Dingart::Brunnen | Dingart::Kiosk | Dingart::Holzstapel | Dingart::Rohre | Dingart::Zelt | Dingart::Boot | Dingart::Baustoffe | Dingart::Schuttmulde => 2.0,
                Dingart::Steg => 5.0,
                _ => 0.8,
            };
            v.push((d.x, d.z, r, masse(d.art).map(|m| (d.hin, m))));
        }
        v.extend(b.baeume.iter().map(|t| (t.x, t.z, 0.7, None)));
        for z in b.zaeune.iter().filter(|z| z.art != Zaunart::Freileitung) {
            for w in z.punkte.windows(2) {
                let n = (abstand(w[0], w[1]) / 0.9) as i32 + 1;
                v.extend((0..=n).map(|i| { let p = mi(w[0], w[1], i as f32 / n as f32); (p.0, p.1, 0.5, None) }));
            }
        }
        for g in &b.gleise {
            for w in g.windows(2) {
                let n = (abstand(w[0], w[1]) / 1.5) as i32 + 1;
                v.extend((0..=n).map(|i| { let p = mi(w[0], w[1], i as f32 / n as f32); (p.0, p.1, 2.4, None) }));
            }
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        Umher { punkte: v, neu: Vec::new() }
    }

    /// is a box free of all that (m its middle, h along it, half its breadth and length)
    fn frei(&self, m: P, h: P, a: P) -> bool {
        let r = a.0 + a.1 + WEIT;
        let i = self.punkte.partition_point(|p| p.0 < m.0 - r);
        self.punkte[i..].iter().take_while(|p| p.0 < m.0 + r).chain(self.neu.iter().filter(|p| (p.0 - m.0).abs() < r)).filter(|p| (p.1 - m.1).abs() < r).all(|p| match p.3 {
            Some((w, g)) => !kisten(m, h, a.1 + 0.35, a.0 + 0.35, (p.0, p.1), w, g.1, g.0, 0.0),
            None => kiste_stueck(m, h, a.1, a.0, (p.0, p.1), (p.0, p.1)) > p.2,
        })
    }

    fn dazu(&mut self, d: &Ding) {
        self.neu.push((d.x, d.z, 0.8, masse(d.art).map(|m| (d.hin, m))));
    }
}

struct Bei<'a> {
    l: &'a Landstrich,
    o: &'a Ort,
    umher: Umher,
    boden: Gruende,
    neu: Vec<Ding>,
}

/// one that found room beside a house as the place is: which house, where, which way, what, its number
type Kandidat = (u32, P, P, Dingart, u32);

/// a place's grounds by squares of 60 m, the later ones, which lie over the others, behind
struct Gruende {
    ecke: P,
    nx: i32,
    felder: Vec<Vec<(Kasten4, u32)>>,
}

const FELD: f32 = 60.0;

impl Gruende {
    fn neu(f: &[Flaeche]) -> Gruende {
        let kasten = |p: &[P]| p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k: Kasten4, q| [k[0].min(q.0), k[1].min(q.1), k[2].max(q.0), k[3].max(q.1)]);
        let k: Vec<Kasten4> = f.iter().map(|f| kasten(&f.ecken)).collect();
        let ganz = k.iter().filter(|k| k[0] <= k[2]).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a: Kasten4, k| [a[0].min(k[0]), a[1].min(k[1]), a[2].max(k[2]), a[3].max(k[3])]);
        if ganz[0] > ganz[2] {
            return Gruende { ecke: (0.0, 0.0), nx: 0, felder: Vec::new() };
        }
        let nr = |v: f32, o: f32| ((v - o) / FELD) as i32;
        let (nx, nz) = (nr(ganz[2], ganz[0]) + 1, nr(ganz[3], ganz[1]) + 1);
        let mut felder: Vec<Vec<(Kasten4, u32)>> = Vec::new();
        felder.resize((nx * nz) as usize, Vec::new());
        for (n, k) in k.iter().enumerate().filter(|k| k.1[0] <= k.1[2]) {
            for b in nr(k[1], ganz[1])..=nr(k[3], ganz[1]) {
                for a in nr(k[0], ganz[0])..=nr(k[2], ganz[0]) {
                    felder[(b * nx + a) as usize].push((*k, n as u32));
                }
            }
        }
        Gruende { ecke: (ganz[0], ganz[1]), nx, felder }
    }

    fn an(&self, p: P) -> &[(Kasten4, u32)] {
        let (a, b) = ((p.0 - self.ecke.0) / FELD, (p.1 - self.ecke.1) / FELD);
        if self.nx == 0 || a < 0.0 || b < 0.0 || a as i32 >= self.nx {
            return &[];
        }
        self.felder.get((b as i32 * self.nx + a as i32) as usize).map_or(&[], |v| v)
    }
}

type Kasten4 = [f32; 4];

fn fest(g: Grund) -> bool {
    matches!(g, Grund::Pflaster | Grund::Asphalt | Grund::Parkplatz | Grund::Hof | Grund::Kies | Grund::Beton | Grund::Lagerplatz)
}

impl Bei<'_> {
    /// the places of a box that are asked
    fn proben(m: P, h: P, a: P) -> impl Iterator<Item = P> {
        let q = innen(h);
        let n = (a.1 / 1.1) as i32 + 1;
        (-n..=n).flat_map(move |i| [-1.0f32, 0.0, 1.0].into_iter().map(move |s| hin(hin(m, h, a.1 * i as f32 / n as f32), q, s * a.0)))
    }

    fn auf_festem(&self, p: P) -> bool {
        self.boden.an(p).iter().rev().find(|(k, n)| p.0 > k[0] && p.1 > k[1] && p.0 < k[2] && p.1 < k[3] && drin(&self.o.bestand.flaechen[*n as usize].ecken, p)).is_some_and(|(_, n)| fest(self.o.bestand.flaechen[*n as usize].art))
    }

    /// is there room on level ground, off the streets, with no roof over it
    fn hof(&self, m: P, h: P, a: P) -> bool {
        let (l, o) = (self.l, (self.o.x, self.o.z));
        if !self.auf_festem(m) || !self.umher.frei(m, h, a) || !self.auf_festem(hin(m, h, a.1)) || !self.auf_festem(hin(m, h, -a.1)) {
            return false;
        }
        let rand = (a.0 + 0.4, a.1 + 0.4);
        let gut = Self::proben(m, h, rand).all(|p| {
            let q = plus(o, p);
            l.dach(q.0, q.1) == 0.0 && l.wege.nah(q.0, q.1) > 0.4 && l.wasser.spiegel(q.0, q.1).is_none()
        });
        let y = |s: f32| { let q = plus(o, hin(m, h, s * a.1)); l.hoehe(q.0, q.1) };
        gut && (y(1.0) - y(-1.0)).abs() < 0.09 * a.1 && (y(0.0) - 0.5 * (y(1.0) + y(-1.0))).abs() < 0.25
    }

    /// (a bus: an odd number is a town's, an even one a coach)
    fn hinstellen(&mut self, m: P, h: P, art: Dingart, wurf: u32) {
        let d = Ding { x: m.0, z: m.1, hin: h, art, wurf: (wurf >> 7) as u16 & !1 };
        self.umher.dazu(&d);
        self.neu.push(d);
    }

    /// lorries with their backs to a wall, `je` of 256 places taken
    fn an_wand(&self, haus: u32, t: &Trakt, je: u32, salz: u32, out: &mut Vec<Kandidat>) {
        let art = Dingart::Lastwagen;
        let a = masse(art).unwrap_or((1.0, 2.0));
        for (seite, (lang, tief, h)) in [(t.breit, t.tief, t.hin), (t.breit, t.tief, mal(t.hin, -1.0)), (t.tief, t.breit, innen(t.hin)), (t.tief, t.breit, aussen(t.hin))].into_iter().enumerate() {
            let zahl = (lang / 3.7) as i32;
            for i in 0..zahl {
                let w = hash2((t.x * 4.0) as i32 + i * 7919, (t.z * 4.0) as i32 + seite as i32, salz);
                if w & 255 >= je {
                    continue;
                }
                let m = hin(hin((t.x, t.z), h, 0.5 * tief + a.1 + 1.1 + 0.9 * unit(w, 1)), innen(h), (i as f32 + 0.5 - 0.5 * zahl as f32) * 3.7);
                // (a few nose first)
                let vor = if unit(w, 2) < 0.15 { mal(h, -1.0) } else { h };
                if self.hof(m, h, a) {
                    out.push((haus, m, vor, art, w));
                }
            }
        }
    }

    /// somewhere on paved ground near a house, along or square to it
    fn in_der_naehe(&self, haus: u32, t: &Trakt, art: Dingart, weit: f32, zahl: usize, salz: u32, out: &mut Vec<Kandidat>) {
        let a = masse(art).unwrap_or((1.0, 2.0));
        let r = 0.5 * t.breit.max(t.tief) + weit;
        let mut n = 0;
        for i in 0..64 {
            let w = hash2((t.x * 4.0) as i32 + i, (t.z * 4.0) as i32, salz);
            let m = (t.x + (2.0 * unit(w, 0) - 1.0) * r, t.z + (2.0 * unit(w, 1) - 1.0) * r);
            let h = match w >> 28 & 3 { 0 => t.hin, 1 => mal(t.hin, -1.0), 2 => innen(t.hin), _ => aussen(t.hin) };
            if self.hof(m, h, a) {
                out.push((haus, m, h, art, w));
                n += 1;
                // (a few more than are wanted: some stand in each other's way)
                if n >= 3 * zahl {
                    return;
                }
            }
        }
    }

    /// a bus at the kerb before its stop: only where three vehicles still pass beside each other
    fn am_halt(&mut self, d: &Ding, salz: u32) {
        let (l, o) = (self.l, (self.o.x, self.o.z));
        let a = masse(Dingart::Bus).unwrap_or((1.0, 5.0));
        let w = hash2((d.x * 4.0) as i32, (d.z * 4.0) as i32, salz);
        if unit(w, 0) > 0.42 {
            return;
        }
        let p = plus(o, (d.x, d.z));
        // (the street beside it: a step or two towards it)
        let Some(k) = [0.0f32, 1.5, 3.0, 4.5].iter().flat_map(|s| [hin(p, d.hin, *s), hin(p, d.hin, -*s)]).find_map(|q| l.wege.an(q.0, q.1).filter(|s| s.kante != KEINER)).map(|s| &l.wege.kanten[s.kante as usize]) else { return };
        let q = minus(p, k.um);
        let (_, s) = an_linie(&k.punkte, q);
        if s < k.ab[0] + 14.0 || s > k.lang() - k.ab[1] - 14.0 || k.oben(s) || k.gesperrt {
            return;
        }
        let r = k.richtung(s);
        let rechts = skalar(minus(q, k.ort(s, 0.0)), minus(k.ort(s, 1.0), k.ort(s, 0.0))) > 0.0;
        let b = k.breite(s)[0];
        // (a strip of green in the middle: its own side has to be broad enough)
        let platz = if k.profil.mitte > 0.05 { b - k.profil.mitte } else { 2.0 * b };
        if platz < 2.0 * a.0 + 3.9 || k.profil.mitte <= 0.05 && platz < 2.0 * a.0 + 6.4 {
            return;
        }
        let ruhig = k.quert.iter().all(|x| x.rechts != rechts || (x.s - s).abs() > x.halb + a.1 + 1.0) && k.zebra.iter().all(|z| s + a.1 + 2.0 < z[0] || s - a.1 - 2.0 > z[1]);
        let ab = (b - a.0 - 0.3) * if rechts { 1.0 } else { -1.0 };
        let gerade = skalar(k.richtung((s - 7.0).max(0.0)), k.richtung((s + 7.0).min(k.lang()))) > 0.997;
        let m = minus(plus(k.um, k.ort(s, ab)), o);
        let h = if rechts { r } else { mal(r, -1.0) };
        if ruhig && gerade && self.umher.frei(m, h, a) && Self::proben(m, h, a).all(|p| { let q = plus(o, p); l.dach(q.0, q.1) == 0.0 }) {
            self.hinstellen(m, h, Dingart::Bus, w);
            if let Some(d) = self.neu.last_mut() {
                d.wurf |= 1;
            }
        }
    }
}

/// at which houses how many lorries at most, how many of 256 places are taken; how many coaches
fn lager(a: Hausart) -> Option<(u32, usize)> {
    Some(match a {
        Hausart::Supermarkt | Hausart::Kaufhaus => (14, 1),
        Hausart::Halle | Hausart::Lager | Hausart::Gueterhalle => (34, 3),
        Hausart::Fabrik | Hausart::Hafenspeicher | Hausart::Markthalle | Hausart::Saegewerk => (22, 2),
        _ => return None,
    })
}

fn gaeste(a: Hausart) -> usize {
    match a {
        Hausart::Stadion => 4,
        Hausart::Bahnhof | Hausart::Schloss => 2,
        Hausart::Hotel | Hausart::Museum | Hausart::Kloster | Hausart::Theater => 1,
        _ => 0,
    }
}

/// so many houses are looked at in one go
const HAEUSER: usize = 160;

/// beside which of a place's houses there is room
fn suchen(x: &Bei, von: usize, salz: u32) -> Vec<Kandidat> {
    let b = &x.o.bestand;
    let mut out = Vec::new();
    for (n, h) in b.haeuser.iter().enumerate().skip(von).take(HAEUSER) {
        let (l, g) = (lager(h.art), gaeste(h.art));
        if l.is_none() && g == 0 {
            continue;
        }
        let Some(t) = b.teile(h).iter().max_by(|a, b| (a.breit * a.tief).total_cmp(&(b.breit * b.tief))) else { continue };
        if let Some((je, _)) = l {
            x.an_wand(n as u32, t, je, salz, &mut out);
        }
        if g > 0 {
            x.in_der_naehe(n as u32, t, Dingart::Bus, 42.0, g, salz ^ 0xB5, &mut out);
        }
    }
    out
}

/// what comes to a place: of those that found room as many as may be, none in another's way; then what belongs to its things
fn ort(x: &mut Bei, da: &[Kandidat], salz: u32) {
    let (l, o) = (x.l, x.o);
    let b = &o.bestand;
    let mut zahl = (u32::MAX, 0usize);
    for &(haus, m, h, art, w) in da {
        if zahl.0 != haus {
            zahl = (haus, 0);
        }
        let a = b.haeuser[haus as usize].art;
        let hoechstens = lager(a).map_or_else(|| gaeste(a), |l| l.1);
        if zahl.1 < hoechstens && x.umher.frei(m, h, masse(art).unwrap_or((1.0, 2.0))) {
            x.hinstellen(m, h, art, w);
            zahl.1 += 1;
        }
    }
    for d in &b.dinge {
        let w = hash2((d.x * 4.0) as i32, (d.z * 4.0) as i32, salz ^ 0x71);
        match d.art {
            Dingart::Haltestelle => x.am_halt(d, salz ^ 0xBB),
            // (its trailer behind it, the drawbar at its hitch)
            Dingart::Traktor if unit(w, 0) < 0.5 => {
                let (t, a) = ((1.12, 2.12), masse(Dingart::Anhaenger).unwrap_or((1.1, 2.7)));
                let m = hin((d.x, d.z), d.hin, -(t.1 + a.1 + 0.02));
                // (looked at a little behind it, for the tractor itself is near)
                if x.umher.frei(hin(m, d.hin, -0.5), d.hin, (a.0, a.1 - 0.1)) && Bei::proben(m, d.hin, a).all(|p| { let q = (o.x + p.0, o.z + p.1); l.dach(q.0, q.1) == 0.0 && l.wege.nah(q.0, q.1) > 0.2 && l.wasser.spiegel(q.0, q.1).is_none() }) {
                    x.hinstellen(m, d.hin, Dingart::Anhaenger, w);
                }
            }
            Dingart::Baukran => {
                let a = masse(Dingart::Bagger).unwrap_or((1.2, 2.9));
                for i in 0..10u32 {
                    let v = hash2(w as i32, i as i32, salz);
                    let r = richtung(unit(v, 0) * core::f32::consts::TAU);
                    let (m, h) = (hin((d.x, d.z), r, 6.0 + 5.0 * unit(v, 1)), richtung(unit(v, 2) * core::f32::consts::TAU));
                    if x.umher.frei(m, h, a) && Bei::proben(m, h, (a.0 + 0.4, a.1 + 0.4)).all(|p| { let q = (o.x + p.0, o.z + p.1); l.dach(q.0, q.1) == 0.0 && l.wege.nah(q.0, q.1) > 0.5 && l.wasser.spiegel(q.0, q.1).is_none() }) {
                        x.hinstellen(m, h, Dingart::Bagger, v);
                        break;
                    }
                }
            }
            _ => {}
        }
    }
}

/// what did not get any farther on the motorways: groups on their shoulders, each a place of its own
fn streifen(l: &Landstrich) -> Vec<Ort> {
    let mut v: Vec<Ort> = Vec::new();
    for (nr, k) in l.wege.kanten.iter().enumerate().filter(|k| k.1.art == Art::Autobahn && k.1.profil.halb > 13.5 && !k.1.gesperrt) {
        for (seite, rechts) in [true, false].into_iter().enumerate() {
            let mut s = 180.0 + 1500.0 * unit(hash2(nr as i32, seite as i32, l.salz ^ 0x5A), 0);
            let mut i = 0;
            while s < k.lang() - 180.0 {
                i += 1;
                let w = hash2(nr as i32 * 64 + i, seite as i32, l.salz ^ 0x5B);
                let anfang = s;
                s += 700.0 + 2600.0 * unit(w, 0);
                // ---- what stands there, one behind the other
                let mut art: Vec<(f32, Dingart, u32)> = Vec::new();
                let mut t = anfang;
                for j in 0..1 + (4.6 * unit(w, 1) * unit(w, 1)) as i32 {
                    let x = hash2(w as i32, j, 0x5C);
                    let a = match x >> 3 & 31 { 0..=17 => Dingart::Auto, 18..=22 => Dingart::Lieferwagen, 23..=28 => Dingart::Lastwagen, _ => Dingart::Bus };
                    let halb = masse(a).map_or(2.5, |m| m.1);
                    t += halb;
                    art.push((t, a, x));
                    t += halb;
                    // (now and then a caravan behind a car: at its hitch)
                    if a == Dingart::Auto && unit(x, 3) < 0.09 {
                        art.push((t + 2.25, Dingart::Wohnwagen, x >> 5));
                        t += 4.9;
                    }
                    t += 1.4 + 9.0 * unit(x, 1);
                }
                let gut = |s: f32| {
                    let b = k.breite(s);
                    b[0] > 13.8 && !k.oben(s) && k.offen[usize::from(!rechts)].iter().all(|o| s < o[0] - 6.0 || s > o[1] + 6.0)
                };
                let mut q = anfang - 8.0;
                let mut frei = k.hoch.iter().chain(&k.unter).all(|h| t + 25.0 < h[0] || anfang - 25.0 > h[1]);
                while q < t + 8.0 {
                    frei &= gut(q);
                    q += 6.0;
                }
                if !frei {
                    continue;
                }
                let ab = if rechts { SCHULTER } else { -SCHULTER };
                let m = plus(k.um, k.ort(0.5 * (anfang + t), ab));
                // (nothing of another place reaches there)
                if l.ortskorb.an(m.0, m.1).iter().any(|&n| { let o = &l.orte[n as usize]; crate::sperren::ist(o) && abstand((o.x, o.z), m) < 160.0 }) {
                    continue;
                }
                let lang = t - anfang;
                let dinge = art.iter().map(|&(t, a, x)| {
                    // (who drives on the left side of the line comes from the other end: the first of them is the last)
                    let t = if rechts { anfang + lang - (t - anfang) } else { t };
                    let r = k.richtung(t);
                    let p = minus(plus(k.um, k.ort(t, ab + 0.3 * (unit(x, 2) - 0.5))), m);
                    Ding { x: p.0, z: p.1, hin: if rechts { r } else { mal(r, -1.0) }, art: a, wurf: (x >> 9) as u16 & !1 }
                }).collect();
                v.push(Ort { art: OrtArt::Einzel, x: m.0, z: m.1, radius: 0.5 * lang + 12.0, name: String::from(NAME), einfahrten: Vec::new(), zufahrten: Vec::new(), gleise: Vec::new(), bestand: Bestand { dinge, ..Bestand::default() }, einzel: None, typ: None, korb: Default::default() });
            }
        }
    }
    v
}

pub(crate) fn abstellen(l: &mut Landstrich, werk: &Werk) {
    let ich = &*l;
    let salz = ich.salz ^ 0x7A3_5711;
    let mut bei: Vec<Bei> = werk.alle(ich.orte.len(), &|n| { let o = &ich.orte[n]; Bei { l: ich, o, umher: Umher::neu(&o.bestand), boden: Gruende::neu(&o.bestand.flaechen), neu: Vec::new() } });
    // ---- room beside their houses: a great city on many hands
    let stuecke: Vec<(usize, usize)> = bei.iter().enumerate().flat_map(|(n, b)| (0..b.o.bestand.haeuser.len()).step_by(HAEUSER).map(move |h| (n, h))).collect();
    let da: Vec<Vec<Kandidat>> = werk.alle(stuecke.len(), &|i| suchen(&bei[stuecke[i].0], stuecke[i].1, salz));
    let mut je: Vec<Vec<Kandidat>> = Vec::new();
    je.resize(bei.len(), Vec::new());
    for ((n, _), k) in stuecke.iter().zip(da) {
        je[*n].extend(k);
    }
    // ---- they are put there one after the other
    for (x, k) in bei.iter_mut().zip(&je) {
        if !x.o.bestand.dinge.is_empty() || !k.is_empty() {
            ort(x, k, salz);
        }
    }
    let neu: Vec<Vec<Ding>> = bei.into_iter().map(|b| b.neu).collect();
    let mehr = streifen(ich);
    for (o, d) in l.orte.iter_mut().zip(neu) {
        o.bestand.dinge.extend(d);
    }
    l.orte.extend(mehr);
    l.ortskorb = crate::Verzeichnis::neu(&l.orte.iter().map(|o| o.kasten()).collect::<Vec<_>>());
}
