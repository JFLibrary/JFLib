//! Larger vehicles that were left behind, once everything else stands: lorries with their backs to halls and stores, coaches before stations and
//! hotels, a town's bus at its stop, a trailer or a plough behind a tractor, machines round a crane and in a quarry, a fire engine before its station, an
//! ambulance at a hospital, a combine harvester at a barn, and on the motorways' hard shoulders whatever did not get
//! any farther.  Each only where there is room for it.  Nothing of the land is another for it: they come out of a hash of their own.
//!
//! What stands on a shoulder is a place of its own (`ist_streifen`: OrtArt::Einzel without an Einzelart), as a closed road is (sperren.rs).


use crate::noise::{floor_i, hash2, unit};
use crate::orte::{Ort, OrtArt};
use crate::siedlung::geo::*;
use crate::typen::*;
use crate::wege::{Art, Streifen, KEINER};
use crate::{Landstrich, Werk};
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const NAME: &str = "Standstreifen";
/// where a vehicle stands on a motorway's shoulder: so far from the middle (m)
pub const SCHULTER: f32 = 12.0;

/// Ding::wurf with this bit: the four lowest say which of its Dingart's kinds it is (game2_core autos.rs `genau` has them in this order); without it that is thrown
pub const GENAU: u16 = 0x8000;
/// a vehicle and which of its kinds (0: whichever)
type Was = (Dingart, u16);
const LKW: Was = (Dingart::Lastwagen, 0);
const KIPPER: Was = (Dingart::Lastwagen, GENAU | 2);
const TANKWAGEN: Was = (Dingart::Lastwagen, GENAU | 3);
const MISCHER: Was = (Dingart::Lastwagen, GENAU | 4);
const FEUERWEHR: Was = (Dingart::Lastwagen, GENAU | 6);
const AUTOKRAN: Was = (Dingart::Lastwagen, GENAU | 7);
const SATTELZUG: Was = (Dingart::Lastwagen, GENAU | 8);
const RETTUNG: Was = (Dingart::Lieferwagen, GENAU | 4);
const BAGGER: Was = (Dingart::Bagger, 0);
const RADLADER: Was = (Dingart::Bagger, GENAU | 2);
const RAUPE: Was = (Dingart::Bagger, GENAU | 3);
const WALZE: Was = (Dingart::Bagger, GENAU | 4);
const DRESCHER: Was = (Dingart::Traktor, GENAU | 1);
const WAGEN: Was = (Dingart::Anhaenger, GENAU);
const LADEWAGEN: Was = (Dingart::Anhaenger, GENAU | 1);
const PFLUG: Was = (Dingart::Anhaenger, GENAU | 2);
const EGGE: Was = (Dingart::Anhaenger, GENAU | 3);
const WOHNMOBIL: Was = (Dingart::Wohnwagen, GENAU | 1);

/// half a vehicle's ground: across, along it (as game2_core autos.rs has the largest of each); None: something else
pub fn masse(d: &Ding) -> Option<P> {
    groesse((d.art, d.wurf))
}

/// what is stored in a yard and stays where it is: no machine stands in it (half its breadth, half its length)
pub(crate) fn ware(d: &Ding) -> Option<P> {
    use Dingart as D;
    let ist = matches!(d.art, D::Ballen | D::Gitterboxen | D::Betonteile | D::Stahllager | D::Reifenstapel | D::Wrackstapel | D::Schrotthaufen | D::Containerstapel | D::Buerocontainer | D::Kleintank | D::Haufen | D::Schuettbox | D::Kuehlaggregat);
    if ist { crate::siedlung::technik::halb(d.art, d.wurf) } else { None }
}

/// the same with what never moves but for a crane: its foundation, a heap
fn massiv(d: &Ding) -> Option<P> {
    match d.art {
        Dingart::Baukran => Some((2.0, 2.0)),
        Dingart::Schuettgut => Some((3.2, 2.8)),
        _ => masse(d),
    }
}

/// ... with what else has a ground plan and gives way to nobody: a building site's, a yard's bays and stores.  A machine put down later stands beside them
fn grundriss(d: &Ding) -> Option<P> {
    masse(d).or_else(|| crate::siedlung::technik::halb(d.art, d.wurf)).or(match d.art {
        Dingart::Bauwagen => Some((1.17, 2.35)),
        Dingart::Toilettenhaus => Some((0.56, 0.56)),
        Dingart::Steinpalette => Some((0.60, 0.40)),
        Dingart::Schalholz => Some((0.65, 2.0)),
        Dingart::Baustahl => Some((0.90, 2.6)),
        Dingart::Sandhaufen => Some((1.4, 1.25)),
        Dingart::Erdhaufen => Some((2.4, 1.8)),
        _ => None,
    })
}

/// what stands about in yards and gardens and gives way to all that (half its breadth, half its length)
fn klein(a: Dingart) -> Option<P> {
    Some(match a {
        Dingart::Waescheleine => (2.5, 0.6),
        Dingart::Gewaechshaus => (1.2, 1.7),
        Dingart::Gartenmoebel | Dingart::Trampolin | Dingart::Klettergeruest | Dingart::Schaukel => (1.5, 1.5),
        Dingart::Waeschespinne | Dingart::Sandkasten | Dingart::Sonnenschirm => (1.1, 1.1),
        Dingart::Rutsche | Dingart::Tischtennis => (0.6, 1.4),
        Dingart::Holzstapel | Dingart::Hochbeet | Dingart::Teppichstange | Dingart::Muelltonnen => (1.2, 0.5),
        Dingart::Picknicktisch | Dingart::Kompost | Dingart::Bank => (0.8, 0.6),
        Dingart::Baustoffe | Dingart::Zelt => (1.2, 1.4),
        Dingart::Muelleimer | Dingart::Blumenkuebel | Dingart::Stromkasten | Dingart::Fass | Dingart::Palettenstapel => (0.4, 0.4),
        _ => return None,
    })
}

fn groesse((a, wurf): Was) -> Option<P> {
    let nr = if wurf & GENAU != 0 { wurf & 15 } else { 0 };
    Some(match a {
        Dingart::Auto => (0.96, 2.66),
        Dingart::Lieferwagen => if nr == 4 { (1.06, 3.02) } else { (1.02, 2.98) },
        Dingart::Lastwagen => match nr { 7 => (1.30, 5.10), 8 => (1.28, 8.20), _ => (1.27, 4.0) },
        Dingart::Bus => (1.28, 6.1),
        Dingart::Traktor => if nr == 1 { (2.05, 4.35) } else { (1.17, 2.24) },
        Dingart::Anhaenger => match nr { 1 => (1.24, 3.88), 2 => (1.10, 1.95), 3 => (1.52, 1.28), _ => (1.15, 2.82) },
        Dingart::Wohnwagen => if nr == 1 { (1.14, 3.26) } else { (1.12, 2.90) },
        Dingart::Bagger => match nr { 0 | 1 => (1.27, 3.60), 2 => (1.24, 3.62), 3 => (1.52, 2.72), _ => (0.98, 2.26) },
        Dingart::Gabelstapler => (0.62, 1.86),
        Dingart::Container => (1.23, 3.06),
        Dingart::Schuttmulde => (0.98, 1.84),
        Dingart::Fahrraeder => (1.32, 1.28),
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
    /// (the fences once more as they run, not as points)
    zaeune: Zaeune,
}

type Punkt = (f32, f32, f32, Option<(P, P)>);

/// no thing is larger than this from its middle (m)
const WEIT: f32 = 22.0;

impl Umher {
    fn neu(b: &Bestand) -> Umher {
        let mut v: Vec<Punkt> = Vec::new();
        for d in &b.dinge {
            let r = match d.art {
                Dingart::Schuettgut => 5.0,
                Dingart::Container => 3.2,
                Dingart::Baukran | Dingart::Misthaufen | Dingart::Waescheleine => 2.6,
                Dingart::Gueterwagen | Dingart::Kesselwagen | Dingart::Flachwagen | Dingart::Lokomotive => 7.0,
                Dingart::Marktstand | Dingart::Brunnen | Dingart::Kiosk | Dingart::Holzstapel | Dingart::Rohre | Dingart::Zelt | Dingart::Boot | Dingart::Baustoffe | Dingart::Schuttmulde => 2.0,
                Dingart::Steg => 5.0,
                // (as far as its corners reach)
                a => klein(a).map_or(0.8, |m| abstand((0.0, 0.0), m).max(0.8)),
            };
            v.push((d.x, d.z, r, grundriss(d).map(|m| (d.hin, m))));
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
        Umher { punkte: v, neu: Vec::new(), zaeune: Zaeune::neu(b) }
    }

    /// is a box free of all that (m its middle, h along it, half its breadth and length)
    fn frei(&self, m: P, h: P, a: P) -> bool {
        if self.zaeune.durch(m, h, a) {
            return false;
        }
        let r = a.0 + a.1 + WEIT;
        let i = self.punkte.partition_point(|p| p.0 < m.0 - r);
        self.punkte[i..].iter().take_while(|p| p.0 < m.0 + r).chain(self.neu.iter().filter(|p| (p.0 - m.0).abs() < r)).filter(|p| (p.1 - m.1).abs() < r).all(|p| match p.3 {
            Some((w, g)) => !kisten(m, h, a.1 + 0.35, a.0 + 0.35, (p.0, p.1), w, g.1, g.0, 0.0),
            None => kiste_stueck(m, h, a.1, a.0, (p.0, p.1), (p.0, p.1)) > p.2,
        })
    }

    /// the same but for what stands at a place (itself)
    fn frei_ohne(&self, m: P, h: P, a: P, selbst: P) -> bool {
        let r = a.0 + a.1 + WEIT;
        let i = self.punkte.partition_point(|p| p.0 < m.0 - r);
        self.punkte[i..].iter().take_while(|p| p.0 < m.0 + r).filter(|p| (p.1 - m.1).abs() < r && (p.0, p.1) != selbst && p.3.is_none()).all(|p| kiste_stueck(m, h, a.1, a.0, (p.0, p.1), (p.0, p.1)) > p.2)
    }

    fn dazu(&mut self, d: &Ding) {
        self.neu.push((d.x, d.z, 0.8, masse(d).map(|m| (d.hin, m))));
    }
}

struct Bei<'a> {
    l: &'a Landstrich,
    o: &'a Ort,
    umher: Umher,
    boden: Gruende,
    /// narrow drives as points with half their breadth, by x: what is long does not stand in them
    fahrten: Vec<(f32, f32, f32)>,
    neu: Vec<Ding>,
}

fn fahrten(b: &Bestand) -> Vec<(f32, f32, f32)> {
    let mut v = Vec::new();
    for f in b.fahrten.iter().filter(|f| f.halb < 2.4) {
        for w in f.punkte.windows(2) {
            let n = (abstand(w[0], w[1]) / 1.6) as i32 + 1;
            v.extend((0..=n).map(|i| { let p = mi(w[0], w[1], i as f32 / n as f32); (p.0, p.1, 0.7 * f.halb) }));
        }
    }
    v.sort_by(|a: &(f32, f32, f32), b| a.0.total_cmp(&b.0));
    v
}

/// one that found room beside a house as the place is: which house, where, which way, what, its number
type Kandidat = (u32, P, P, Was, u32);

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
        if a.1 > 2.7 {
            let r = a.0 + a.1 + 3.0;
            let i = self.fahrten.partition_point(|p| p.0 < m.0 - r);
            if self.fahrten[i..].iter().take_while(|p| p.0 < m.0 + r).any(|p| (p.1 - m.1).abs() < r && kiste_stueck(m, h, a.1, a.0, (p.0, p.1), (p.0, p.1)) < p.2) {
                return false;
            }
        }
        if !self.auf_festem(m) || !self.umher.frei(m, h, a) || !self.auf_festem(hin(m, h, a.1)) || !self.auf_festem(hin(m, h, -a.1)) {
            return false;
        }
        let rand = (a.0 + 0.4, a.1 + 0.4);
        let gut = Self::proben(m, h, rand).chain(Self::proben(m, h, a)).all(|p| {
            let q = plus(o, p);
            l.dach(q.0, q.1) == 0.0 && l.wege.nah(q.0, q.1) > 0.4 && l.wasser.spiegel(q.0, q.1).is_none()
        });
        let y = |s: f32| { let q = plus(o, hin(m, h, s * a.1)); l.hoehe(q.0, q.1) };
        gut && (y(1.0) - y(-1.0)).abs() < 0.09 * a.1 && (y(0.0) - 0.5 * (y(1.0) + y(-1.0))).abs() < 0.25
    }

    /// (a bus: an odd number is a town's, an even one a coach)
    fn hinstellen(&mut self, m: P, h: P, (art, nr): Was, wurf: u32) {
        let d = Ding { x: m.0, z: m.1, hin: h, art, wurf: if nr != 0 { nr } else { (wurf >> 7) as u16 & !1 & !GENAU } };
        self.umher.dazu(&d);
        self.neu.push(d);
    }

    /// lorries with their backs to a wall, `je` of 256 places taken
    fn an_wand(&self, haus: u32, t: &Trakt, was: Was, je: u32, salz: u32, out: &mut Vec<Kandidat>) {
        let a = groesse(was).unwrap_or((1.0, 2.0));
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
                    out.push((haus, m, vor, was, w));
                }
            }
        }
    }

    /// somewhere on paved ground near a house, along or square to it
    fn in_der_naehe(&self, haus: u32, t: &Trakt, was: Was, weit: f32, zahl: usize, salz: u32, out: &mut Vec<Kandidat>) {
        let a = groesse(was).unwrap_or((1.0, 2.0));
        let r = 0.5 * t.breit.max(t.tief) + weit;
        let mut n = 0;
        for i in 0..64 {
            let w = hash2((t.x * 4.0) as i32 + i, (t.z * 4.0) as i32, salz);
            let m = (t.x + (2.0 * unit(w, 0) - 1.0) * r, t.z + (2.0 * unit(w, 1) - 1.0) * r);
            let h = match w >> 28 & 3 { 0 => t.hin, 1 => mal(t.hin, -1.0), 2 => innen(t.hin), _ => aussen(t.hin) };
            if self.hof(m, h, a) {
                out.push((haus, m, h, was, w));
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
        let a = groesse((Dingart::Bus, 0)).unwrap_or((1.0, 5.0));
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
            self.hinstellen(m, h, (Dingart::Bus, 0), w);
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

/// what belongs to a house: fire engines, ambulances, a tanker at a petrol station, a builder's machines, what a farm has at its barn -> what, how far from the house, how many
fn eigenes(a: Hausart, w: u32, land: bool, lang: f32) -> Option<(Was, f32, usize)> {
    Some(match a {
        Hausart::Feuerwehr => (FEUERWEHR, 13.0, 2),
        Hausart::Krankenhaus => (RETTUNG, 16.0, 2),
        Hausart::Tankstelle if w & 7 < 2 => (TANKWAGEN, 13.0, 1),
        Hausart::Saegewerk => (RADLADER, 16.0, 1),
        // (a builder's yard at a larger hall: here and there what else only stands beside a tower crane)
        Hausart::Halle | Hausart::Lager if lang > 24.0 => match w >> 5 & 127 { 0 | 1 => (AUTOKRAN, 18.0, 1), 2 | 3 => (WALZE, 14.0, 1), 4 => (BAGGER, 16.0, 1), 5 => (RAUPE, 15.0, 1), _ => return None },
        Hausart::Scheune if land => match w & 31 { 0..=3 => (DRESCHER, 13.0, 1), 4..=7 => (LADEWAGEN, 12.0, 1), 8 | 9 => (PFLUG, 9.0, 1), 10 | 11 => (EGGE, 9.0, 1), _ => return None },
        _ => return None,
    })
}

/// so many houses are looked at in one go
const HAEUSER: usize = 160;

/// beside which of a place's houses there is room
fn suchen(x: &Bei, von: usize, salz: u32) -> Vec<Kandidat> {
    let b = &x.o.bestand;
    let mut out = Vec::new();
    for (n, h) in b.haeuser.iter().enumerate().skip(von).take(HAEUSER) {
        let (l, g) = (lager(h.art), gaeste(h.art));
        let Some(t) = b.teile(h).iter().max_by(|a, b| (a.breit * a.tief).total_cmp(&(b.breit * b.tief))) else { continue };
        let e = eigenes(h.art, hash2((h.x * 4.0) as i32, (h.z * 4.0) as i32, salz ^ 0xE1), matches!(x.o.art, OrtArt::Dorf | OrtArt::Weiler | OrtArt::Einzel), t.breit.max(t.tief));
        if l.is_none() && g == 0 && e.is_none() {
            continue;
        }
        if let Some((was, weit, zahl)) = e {
            x.in_der_naehe(n as u32, t, was, weit, zahl, salz ^ 0xE2, &mut out);
        }
        if let Some((je, _)) = l {
            // (a semi-trailer first, where a yard is deep enough for one)
            x.an_wand(n as u32, t, SATTELZUG, je / 4, salz ^ 0x5A, &mut out);
            x.an_wand(n as u32, t, LKW, je, salz, &mut out);
        }
        if g > 0 {
            x.in_der_naehe(n as u32, t, (Dingart::Bus, 0), 42.0, g, salz ^ 0xB5, &mut out);
        }
    }
    out
}

/// what comes to a place: of those that found room as many as may be, none in another's way; then what belongs to its things
fn ort(x: &mut Bei, da: &[Kandidat], salz: u32) {
    let (l, o) = (x.l, x.o);
    let b = &o.bestand;
    // (of its own things, of what delivers there: each so many at a house)
    let mut zahl = (u32::MAX, [0usize; 2]);
    for &(haus, m, h, was, w) in da {
        if zahl.0 != haus {
            zahl = (haus, [0; 2]);
        }
        let a = b.haeuser[haus as usize].art;
        let fremd = usize::from(matches!(was, LKW | SATTELZUG) || was.0 == Dingart::Bus);
        let hoechstens = if fremd == 1 { lager(a).map_or_else(|| gaeste(a), |l| l.1) } else if matches!(a, Hausart::Feuerwehr | Hausart::Krankenhaus) { 2 } else { 1 };
        if zahl.1[fremd] < hoechstens && x.umher.frei(m, h, groesse(was).unwrap_or((1.0, 2.0))) {
            x.hinstellen(m, h, was, w);
            zahl.1[fremd] += 1;
        }
    }
    for d in &b.dinge {
        let w = hash2((d.x * 4.0) as i32, (d.z * 4.0) as i32, salz ^ 0x71);
        match d.art {
            Dingart::Haltestelle => x.am_halt(d, salz ^ 0xBB),
            // (its trailer behind it, the drawbar at its hitch)
            Dingart::Traktor if unit(w, 0) < 0.7 && d.wurf & GENAU == 0 => {
                // (what hangs in its lower links comes nearer than a drawbar's eye at its hitch)
                let (was, naeher) = match w >> 4 & 15 { 0..=6 => (WAGEN, 0.35), 7..=9 => (LADEWAGEN, 0.35), 10..=12 => (PFLUG, 0.24), _ => (EGGE, 0.20) };
                let a = groesse(was).unwrap_or((1.1, 2.7));
                let m = hin((d.x, d.z), d.hin, -(2.24 + a.1 - naeher));
                // (looked at a little behind it, for the tractor itself is near)
                if x.umher.frei(hin(m, d.hin, -0.6 - naeher), d.hin, (a.0, a.1 - 0.1)) && !x.umher.zaeune.durch(m, d.hin, a) && Bei::proben(m, d.hin, a).all(|p| { let q = (o.x + p.0, o.z + p.1); l.dach(q.0, q.1) == 0.0 && l.wege.nah(q.0, q.1) > 0.2 && l.wasser.spiegel(q.0, q.1).is_none() }) {
                    x.hinstellen(m, d.hin, was, w);
                }
            }
            // (a building site: a digger, more often than not a second machine, on its bare ground, not in the garden next door; where one digs in a quarry, what
            // carries it away)
            Dingart::Baukran | Dingart::Bagger => {
                let grube = d.art == Dingart::Bagger;
                // (a quarry has no ground of its own)
                let fest = !grube || x.auf_festem((d.x, d.z));
                let zweite = match (grube, w >> 8 & 15) {
                    (false, 0..=2) => Some(RAUPE), (false, 3 | 4) => Some(WALZE), (false, 5 | 6) => Some(RADLADER), (false, 7 | 8) => Some(MISCHER), (false, 9) => Some(AUTOKRAN), (false, 10) => Some(KIPPER),
                    (true, 0..=4) => Some(RADLADER), (true, 5..=8) => Some(KIPPER), (true, 9 | 10) => Some(RAUPE),
                    _ => None,
                };
                for (k, was) in [(!grube).then_some(BAGGER), zweite].into_iter().enumerate() {
                    let Some((was, a)) = was.and_then(|q| Some((q, groesse(q)?))) else { continue };
                    for i in 0..28u32 {
                        let v = hash2(w as i32, (i + 64 * k as u32) as i32, salz);
                        let r = richtung(unit(v, 0) * core::f32::consts::TAU);
                        let (m, h) = (hin((d.x, d.z), r, 3.4 + a.1 + (5.0 + 4.0 * k as f32) * unit(v, 1)), richtung(unit(v, 2) * core::f32::consts::TAU));
                        if x.umher.frei(m, h, a) && (!fest || Bei::proben(m, h, a).all(|p| x.auf_festem(p))) && Bei::proben(m, h, (a.0 + 0.4, a.1 + 0.4)).chain(Bei::proben(m, h, a)).all(|p| { let q = (o.x + p.0, o.z + p.1); l.dach(q.0, q.1) == 0.0 && l.wege.nah(q.0, q.1) > 0.5 && l.wasser.spiegel(q.0, q.1).is_none() }) {
                            x.hinstellen(m, h, was, v);
                            break;
                        }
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
                let mut art: Vec<(f32, Was, u32)> = Vec::new();
                let mut t = anfang;
                for j in 0..1 + (4.6 * unit(w, 1) * unit(w, 1)) as i32 {
                    let x = hash2(w as i32, j, 0x5C);
                    let a = match x >> 3 & 31 { 0..=17 => Dingart::Auto, 18..=22 => Dingart::Lieferwagen, 23..=28 => Dingart::Lastwagen, _ => Dingart::Bus };
                    let a = if a == Dingart::Lastwagen && x >> 20 & 15 < 5 { SATTELZUG } else { (a, 0) };
                    let halb = groesse(a).map_or(2.5, |m| m.1);
                    t += halb;
                    art.push((t, a, x));
                    t += halb;
                    // (now and then a caravan behind a car: at its hitch)
                    if a.0 == Dingart::Auto && unit(x, 3) < 0.09 {
                        art.push((t + 2.86, (Dingart::Wohnwagen, 0), x >> 5));
                        t += 5.75;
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
                    Ding { x: p.0, z: p.1, hin: if rechts { r } else { mal(r, -1.0) }, art: a.0, wurf: if a.1 != 0 { a.1 } else { (x >> 9) as u16 & !1 & !GENAU } }
                }).collect();
                v.push(Ort { art: OrtArt::Einzel, x: m.0, z: m.1, radius: 0.5 * lang + 12.0, name: String::from(NAME), einfahrten: Vec::new(), zufahrten: Vec::new(), gleise: Vec::new(), bestand: Bestand { dinge, ..Bestand::default() }, einzel: None, typ: None, korb: Default::default() });
            }
        }
    }
    v
}

/// does a box stand in a house, on water
fn verbaut(l: &Landstrich, o: &Ort, m: P, h: P, a: P) -> bool {
    Bei::proben(m, h, a).any(|p| {
        let q = plus((o.x, o.z), p);
        l.dach(q.0, q.1) > 0.0 || l.wasser.spiegel(q.0, q.1).is_some_and(|y| y > l.hoehe(q.0, q.1) + 0.15)
    })
}

/// a place's fences, hedges, walls by squares of 18 m
struct Zaeune(BTreeMap<(i32, i32), Vec<(P, P)>>);

impl Zaeune {
    fn neu(b: &Bestand) -> Zaeune {
        let mut da: BTreeMap<(i32, i32), Vec<(P, P)>> = BTreeMap::new();
        for w in b.zaeune.iter().filter(|z| z.art != Zaunart::Freileitung).flat_map(|z| z.punkte.windows(2)) {
            // (cut into pieces of a square's size at most)
            let n = (abstand(w[0], w[1]) / 9.0) as i32 + 1;
            for i in 0..n {
                let (p, q) = (mi(w[0], w[1], i as f32 / n as f32), mi(w[0], w[1], (i + 1) as f32 / n as f32));
                let m = mi(p, q, 0.5);
                da.entry((floor_i(m.0 / 18.0), floor_i(m.1 / 18.0))).or_default().push((p, q));
            }
        }
        Zaeune(da)
    }

    /// does one run through a box (by more than a hand's breadth or two)
    fn durch(&self, m: P, h: P, a: P) -> bool {
        let (x, z) = (floor_i(m.0 / 18.0), floor_i(m.1 / 18.0));
        (0..9).any(|n| self.0.get(&(x + n % 3 - 1, z + n / 3 - 1)).is_some_and(|v| v.iter().any(|(p, q)| kiste_stueck(m, h, a.1 - 0.2, a.0 - 0.2, *p, *q) <= 0.0)))
    }
}

/// two cars of which one's bonnet is in the other's boot (cars in their bays may be closer than their boxes say: a van beside a van); `luft`: by so much more
fn autos_ineinander(a: (P, P, P), b: (P, P, P), luft: f32) -> bool {
    let (l, q) = (0.30 + luft, 0.15 + luft);
    kisten(a.0, a.1, a.2.1 - l, a.2.0 - q, b.0, b.1, b.2.1 - l, b.2.0 - q, 0.0)
}

/// What was put down piece by piece as the place was drawn (a container here, a parking bay there) knows nothing of each other: the larger ones stay, a smaller one
/// that stands in one of them, in a tree, a hedge, a house or in water moves a step or two to where there is room; a car in its bay, and what finds none, goes. -> what is left,
/// None: all is well
fn aufraeumen(l: &Landstrich, o: &Ort) -> Option<Vec<Ding>> {
    let b = &o.bestand;
    let mut v: Vec<(usize, P)> = b.dinge.iter().enumerate().filter_map(|(i, d)| Some((i, massiv(d)?))).collect();
    if v.is_empty() {
        return None;
    }
    // (the largest first; bicycles before cars: their stand is fixed, a car parks elsewhere)
    let rang = |q: &(usize, P)| match b.dinge[q.0].art { Dingart::Fahrraeder => 2.7, Dingart::Baukran | Dingart::Schuettgut => 40.0, _ => q.1.0 * q.1.1 };
    v.sort_by(|a, b| rang(b).total_cmp(&rang(a)).then(a.0.cmp(&b.0)));
    // ---- what stays by squares of 18 m: no box reaches farther than into the next one
    let feld = |p: P| (floor_i(p.0 / 18.0), floor_i(p.1 / 18.0));
    let mut da: BTreeMap<(i32, i32), Vec<(P, P, P, bool)>> = BTreeMap::new();
    let frei = |da: &BTreeMap<(i32, i32), Vec<(P, P, P, bool)>>, m: P, h: P, a: P, luft: f32, auto: bool| {
        let (x, z) = feld(m);
        (-1..=1).all(|j| (-1..=1).all(|i| da.get(&(x + i, z + j)).is_none_or(|v| v.iter().all(|(n, k, g, au)| if *au && auto { !autos_ineinander((m, h, a), (*n, *k, *g), 0.0) } else { let eng = if *au || auto { 0.1 } else { 0.02 }; !kisten(m, h, a.1 + luft, a.0 + luft, *n, *k, g.1 - eng, g.0 - eng, 0.0) }))))
    };
    // (a yard's stores and bays were laid out in rows: they stay, a fork-lift truck or a trailer goes aside)
    if v.iter().any(|q| b.dinge[q.0].art != Dingart::Auto) {
        for (d, a) in b.dinge.iter().filter_map(|d| Some((d, ware(d)?))) {
            da.entry(feld((d.x, d.z))).or_default().push(((d.x, d.z), d.hin, a, true));
        }
    }
    // (a tree stood there first)
    let mut staemme: BTreeMap<(i32, i32), Vec<P>> = BTreeMap::new();
    for t in &b.baeume {
        staemme.entry(feld((t.x, t.z))).or_default().push((t.x, t.z));
    }
    let baum = |m: P, h: P, a: P| {
        let (x, z) = feld(m);
        (0..9).any(|n| staemme.get(&(x + n % 3 - 1, z + n / 3 - 1)).is_some_and(|v| v.iter().any(|t| kisten(m, h, a.1 - 0.05, a.0 - 0.05, *t, (0.0, 1.0), 0.15, 0.15, 0.0))))
    };
    let zaeune = Zaeune::neu(b);
    let mut umher: Option<Umher> = None;
    let mut fort: Vec<(usize, Option<P>)> = Vec::new();
    for &(i, a) in &v {
        let d = &b.dinge[i];
        let auto = d.art == Dingart::Auto;
        let m = (d.x, d.z);
        let drin = if auto { [-0.8f32, 0.0, 0.8].iter().any(|s| { let q = plus((o.x, o.z), hin(m, d.hin, s * a.1)); l.wasser.spiegel(q.0, q.1).is_some_and(|y| y > l.hoehe(q.0, q.1) + 0.15) }) } else { verbaut(l, o, m, d.hin, a) };
        let mut wo = (d.art == Dingart::Schuettgut || !drin && frei(&da, m, d.hin, a, if auto { -0.1 } else { -0.02 }, auto) && !baum(m, d.hin, a) && !zaeune.durch(m, d.hin, a)).then_some(m);
        if wo.is_none() {
            if !auto {
                // (free of everything that was drawn there but itself)
                let u = umher.get_or_insert_with(|| Umher::neu(b));
                wo = [0.7f32, 1.4, 2.2, 3.2, 4.4, 6.0].iter().flat_map(|r| (0..8).map(move |k| (*r, k))).map(|(r, k)| hin(m, richtung(k as f32 * core::f32::consts::TAU / 8.0), r)).find(|&n| {
                    let q = plus((o.x, o.z), n);
                    frei(&da, n, d.hin, a, 0.3, false) && u.frei_ohne(n, d.hin, a, m) && !verbaut(l, o, n, d.hin, a) && !verbaut(l, o, n, d.hin, (a.0 + 0.3, a.1 + 0.3)) && l.wege.nah(q.0, q.1) > a.0 + 0.3
                });
            }
            fort.push((i, wo));
        }
        if let Some(m) = wo {
            da.entry(feld(m)).or_default().push((m, d.hin, a, auto));
        }
    }
    // ---- what is small and stands in one of them goes: a skip in the slide, a crane in the clothes line
    for (i, d) in b.dinge.iter().enumerate() {
        if klein(d.art).is_some_and(|a| !frei(&da, (d.x, d.z), d.hin, a, -0.1, false)) {
            fort.push((i, None));
        }
    }
    if fort.is_empty() {
        return None;
    }
    fort.sort_by_key(|f| f.0);
    let mut neu = Vec::with_capacity(b.dinge.len());
    for (i, d) in b.dinge.iter().enumerate() {
        match fort.binary_search_by_key(&i, |f| f.0).map(|n| fort[n].1) {
            Err(_) => neu.push(d.clone()),
            Ok(Some(m)) => neu.push(Ding { x: m.0, z: m.1, ..d.clone() }),
            Ok(None) => {}
        }
    }
    Some(neu)
}

/// an engine at one end of a row of wagons: of such rows of a place one has it, in two places of three
fn rangieren(o: &mut Ort, salz: u32) {
    let schiene = |d: &Ding| matches!(d.art, Dingart::Gueterwagen | Dingart::Kesselwagen | Dingart::Flachwagen);
    let w: Vec<(usize, P, P)> = o.bestand.dinge.iter().enumerate().filter(|d| schiene(d.1)).map(|(i, d)| (i, (d.x, d.z), d.hin)).collect();
    if w.len() < 2 || o.bestand.dinge.iter().any(|d| d.art == Dingart::Lokomotive) || hash2(o.x as i32, o.z as i32, salz ^ 0x70C) % 3 == 0 {
        return;
    }
    let nachbarn = |p: P, h: P| w.iter().filter(|q| { let v = minus(q.1, p); (11.0..15.0).contains(&skalar(v, h).abs()) && kreuz(v, h).abs() < 1.0 }).map(|q| skalar(minus(q.1, p), h)).collect::<Vec<f32>>();
    // (it needs 0.8 m more at either end than a wagon: its neighbour has to be that far)
    if let Some((i, v)) = w.iter().find_map(|&(i, p, h)| { let n = nachbarn(p, h); (n.len() == 1 && n[0].abs() > 12.9).then(|| (i, n[0])) }) {
        let d = &mut o.bestand.dinge[i];
        d.art = Dingart::Lokomotive;
        // (its long hood towards the wagons)
        if v > 0.0 {
            d.hin = mal(d.hin, -1.0);
        }
    }
}

pub(crate) fn abstellen(l: &mut Landstrich, werk: &Werk) {
    let salz = l.salz;
    for o in l.orte.iter_mut().filter(|o| o.art != OrtArt::Platz) {
        rangieren(o, salz);
    }
    // ---- what stands there already threw its number with all its bits; of three caravans on a campsite one is a motorhome
    for d in l.orte.iter_mut().flat_map(|o| o.bestand.dinge.iter_mut()) {
        if matches!(d.art, Dingart::Lastwagen | Dingart::Lieferwagen | Dingart::Bagger | Dingart::Traktor | Dingart::Anhaenger | Dingart::Wohnwagen) {
            d.wurf = if d.art == Dingart::Wohnwagen && d.wurf >> 4 & 7 < 3 { WOHNMOBIL.1 } else { d.wurf & !GENAU };
        }
    }
    // ---- nothing grows through a heap of sand
    for b in l.orte.iter_mut().map(|o| &mut o.bestand) {
        let haufen: Vec<(P, P, P)> = b.dinge.iter().filter(|d| d.art == Dingart::Schuettgut).filter_map(|d| Some(((d.x, d.z), d.hin, massiv(d)?))).collect();
        if !haufen.is_empty() {
            b.baeume.retain(|t| !haufen.iter().any(|(m, h, a)| kisten(*m, *h, a.1, a.0, (t.x, t.z), (0.0, 1.0), 0.3, 0.3, 0.0)));
        }
    }
    let ich = &*l;
    let sauber = werk.alle(ich.orte.len(), &|n| aufraeumen(ich, &ich.orte[n]));
    for (o, d) in l.orte.iter_mut().zip(sauber) {
        if let Some(d) = d {
            o.bestand.dinge = d;
        }
    }
    let ich = &*l;
    let salz = ich.salz ^ 0x7A3_5711;
    let mut bei: Vec<Bei> = werk.alle(ich.orte.len(), &|n| { let o = &ich.orte[n]; Bei { l: ich, o, umher: Umher::neu(&o.bestand), boden: Gruende::neu(&o.bestand.flaechen), fahrten: fahrten(&o.bestand), neu: Vec::new() } });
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

/// What stands in works, yards and beside pitches keeps off carriageways and pavements that came nearer than its place was drawn for: a dugout, a floodlight a step
/// towards its pitch, everything else goes.  (Cars, vans, lorries, coaches, bicycles have strips of their own there.)
pub(crate) fn von_wegen(l: &mut Landstrich, werk: &Werk) {
    let ich = &*l;
    let fort = werk.alle(ich.orte.len(), &|n| {
        let o = &ich.orte[n];
        if ist_streifen(o) || crate::sperren::ist(o) {
            return Vec::new();
        }
        let auf = |m: P, h: P, a: P| {
            let q = |i: i32, r: f32| (i as f32 * 0.25 - 1.0) * (r - 0.12);
            (0..81).any(|n| { let p = plus((o.x, o.z), hin(hin(m, innen(h), q(n % 9, a.0)), h, q(n / 9, a.1))); ich.wege.an(p.0, p.1).is_some_and(|s| matches!(s.was, Streifen::Fahrbahn | Streifen::Gehweg)) })
        };
        o.bestand.dinge.iter().enumerate().filter_map(|(i, d)| {
            let a = match d.art {
                Dingart::Auto | Dingart::Lieferwagen | Dingart::Lastwagen | Dingart::Bus | Dingart::Fahrraeder => return None,
                _ => crate::siedlung::technik::halb(d.art, d.wurf).or_else(|| masse(d))?,
            };
            let m = (d.x, d.z);
            // (most lie far from any way; the net's squares know what is within 8 m)
            if laenge(a) < 7.5 && ich.wege.nah(o.x + m.0, o.z + m.1) > laenge(a) + 0.2 || !auf(m, d.hin, a) {
                return None;
            }
            let wo = matches!(d.art, Dingart::Trainerbank | Dingart::Lichtmast).then(|| [0.4f32, 0.8, 1.2, 1.6, -0.4, -0.8, -1.2].map(|w| hin(m, d.hin, w)).into_iter().find(|n| !auf(*n, d.hin, a))).flatten();
            Some((i, wo))
        }).collect::<Vec<(usize, Option<P>)>>()
    });
    for (o, f) in l.orte.iter_mut().zip(fort) {
        for (i, wo) in f.into_iter().rev() {
            match wo {
                Some(p) => (o.bestand.dinge[i].x, o.bestand.dinge[i].z) = p,
                None => { o.bestand.dinge.remove(i); }
            }
        }
    }
}

/// what is wrong with a land's larger vehicles (with the numbers of `masse`): in each other, in a house, in the water, on a carriageway where none belongs
pub fn pruefen(l: &Landstrich, b: &mut crate::pruefen::Befund) {
    let (mut ineinander, mut im_haus, mut nass, mut spur, mut zahl) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), [0u32; 11]);
    let gross = |d: &Ding| massiv(d).filter(|m| m.0 * m.1 > 1.0);
    let (mut darin, mut stamm, mut zaun) = (Vec::new(), Vec::new(), Vec::new());
    for o in &l.orte {
        let mut v: Vec<(&Ding, P)> = o.bestand.dinge.iter().filter_map(|d| Some((d, gross(d)?))).collect();
        v.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        let zaeune = Zaeune::neu(&o.bestand);
        for (d, m) in v.iter().filter(|(d, _)| d.art != Dingart::Schuettgut) {
            if zaeune.durch((d.x, d.z), d.hin, (m.0 - 0.05, m.1 - 0.05)) {
                zaun.push((d.art, (o.x + d.x, o.z + d.z)));
            }
        }
        // (garden furniture, bins, trunks in one of them)
        let mut da: BTreeMap<(i32, i32), Vec<(&Ding, P)>> = BTreeMap::new();
        for (d, m) in &v {
            da.entry((floor_i(d.x / 18.0), floor_i(d.z / 18.0))).or_default().push((d, *m));
        }
        let in_was = |q: P, h: P, a: P| {
            let (x, z) = (floor_i(q.0 / 18.0), floor_i(q.1 / 18.0));
            (0..9).find_map(|n| da.get(&(x + n % 3 - 1, z + n / 3 - 1))?.iter().find(|(d, m)| kisten((d.x, d.z), d.hin, m.1 - 0.1, m.0 - 0.1, q, h, a.1 - 0.1, a.0 - 0.1, 0.0)).map(|(d, _)| d.art))
        };
        for (d, a) in o.bestand.dinge.iter().filter_map(|d| Some((d, klein(d.art)?))) {
            if let Some(w) = in_was((d.x, d.z), d.hin, a) {
                darin.push((d.art, w, (o.x + d.x, o.z + d.z)));
            }
        }
        for t in &o.bestand.baeume {
            if let Some(w) = in_was((t.x, t.z), (0.0, 1.0), (0.2, 0.2)) {
                stamm.push((w, (o.x + t.x, o.z + t.z)));
            }
        }
        for (i, (d, m)) in v.iter().enumerate() {
            let p = (o.x + d.x, o.z + d.z);
            let wo = |w: f32| plus(p, mal(d.hin, w * m.1));
            zahl[[Dingart::Lastwagen, Dingart::Lieferwagen, Dingart::Bus, Dingart::Traktor, Dingart::Anhaenger, Dingart::Wohnwagen, Dingart::Bagger, Dingart::Container, Dingart::Schuttmulde, Dingart::Auto].iter().position(|a| *a == d.art).unwrap_or(10)] += 1;
            // (a heap between its walls stays where it is)
            if !matches!(d.art, Dingart::Auto | Dingart::Schuettgut) && Bei::proben(p, d.hin, *m).any(|q| l.dach(q.0, q.1) > 0.0) {
                im_haus.push((d.art, p));
            }
            if [-0.8f32, 0.0, 0.8].iter().any(|w| { let q = wo(*w); l.wasser.spiegel(q.0, q.1).is_some_and(|y| y > l.hoehe(q.0, q.1) + 0.2) }) {
                nass.push((d.art, p));
            }
            if !matches!(d.art, Dingart::Bus | Dingart::Auto | Dingart::Lieferwagen) && !ist_streifen(o) && !crate::sperren::ist(o) && l.wege.an(p.0, p.1).is_some_and(|s| s.was == Streifen::Fahrbahn) {
                spur.push((d.art, p));
            }
            for (e, n) in v[i + 1..].iter().take_while(|e| e.0.x < d.x + m.1 + 8.3) {
                // (a trailer is hitched: its drawbar lies under the tractor's end)
                let kuppel = matches!((d.art, e.art), (Dingart::Traktor, Dingart::Anhaenger) | (Dingart::Anhaenger, Dingart::Traktor) | (Dingart::Auto, Dingart::Wohnwagen) | (Dingart::Wohnwagen, Dingart::Auto));
                if !kuppel && !(d.art == Dingart::Auto && e.art == Dingart::Auto) && kisten((d.x, d.z), d.hin, m.1 - 0.1, m.0 - 0.1, (e.x, e.z), e.hin, n.1 - 0.1, n.0 - 0.1, 0.0) {
                    ineinander.push((d.art, e.art, p));
                }
                if d.art == Dingart::Auto && e.art == Dingart::Auto && autos_ineinander(((d.x, d.z), d.hin, *m), ((e.x, e.z), e.hin, *n), 0.05) {
                    ineinander.push((d.art, e.art, p));
                }
            }
        }
    }
    b.zahlen.push(format!("Fahrzeuge: Lkw, Lieferwagen, Busse, Traktoren, Anhänger, Wohnwagen, Baumaschinen, Container, Mulden, Autos: {:?}", &zahl[..10]));
    if !ineinander.is_empty() {
        b.fehler.push(format!("{} Fahrzeuge stehen ineinander: {:?}", ineinander.len(), &ineinander[..ineinander.len().min(5)]));
    }
    if !darin.is_empty() {
        b.fehler.push(format!("{} kleine Dinge stehen in Fahrzeugen, Mulden, Kränen: {:?}", darin.len(), &darin[..darin.len().min(5)]));
    }
    if !stamm.is_empty() {
        b.fehler.push(format!("{} Bäume wachsen durch Fahrzeuge, Mulden, Kräne: {:?}", stamm.len(), &stamm[..stamm.len().min(5)]));
    }
    if !zaun.is_empty() {
        b.fehler.push(format!("{} Fahrzeuge, Mulden, Kräne in Zäunen, Hecken, Mauern: {:?}", zaun.len(), &zaun[..zaun.len().min(5)]));
    }
    for (was, v) in [("in Häusern", &im_haus), ("im Wasser", &nass), ("auf Fahrbahnen", &spur)] {
        if !v.is_empty() {
            b.fehler.push(format!("{} Fahrzeuge {was}: {:?}", v.len(), &v[..v.len().min(5)]));
        }
    }
}
