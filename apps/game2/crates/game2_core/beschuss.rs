// beschuss -- (Munster) what a ray meets and what a shell does to a tank: the geometry of the armour (bauart.rs) in the world
//
//   Ziel         a tank as the others see it at the beginning of a tick: where its hull, its turret, its gun are
//   strahl       the first thing on a ray: the town, a car, a tank's armour (for the sights, the bullets, the shells)
//   beschuss     a shell comes to a tank -> Ergebnis: it glances off, it stays in the plate, or it goes through and what it breaks inside
//
// A plate counts as thick as the way through it is long: its thickness by the cosine of the angle at which the shell comes.  Flat enough it
// glances off, unless the plate is thin against the calibre.  Inside a shell of the old kind goes two metres at most and bursts, a dart goes
// straight on, through the far side if there is something left of it; both throw splinters: what they go through breaks, what is near suffers.
// The same shell does the same in every run: the dice are made from its number (Pcg32).

use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::{atan2, sqrt};
use physics::{BodyId, Filter, Iso, Simulation, Vec3};
use base::rng::Pcg32;

use crate::bauart::{Bauart, Durchgang, Gruppe, Teil};
use crate::panzer::{rohr_iso, turm_iso};
use crate::welt::{EBENE_AUTO, EBENE_TUER, EBENE_WELT};

/// a tank for the eyes and the guns of the others
#[derive(Clone, Debug)]
pub struct Ziel {
    pub bau: Arc<Bauart>,
    /// whose side, whether it flies
    pub seite: u8,
    pub luft: bool,
    /// how far above the ground it flies (m)
    pub ueber: f64,
    pub lage: Iso,
    pub turm: f64,
    pub rohr: f64,
    pub tempo: Vec3,
    /// its turret still sits on it
    pub turm_da: bool,
    /// its floats are out (schwimmbruecke.rs: other bodies stand for it than folded)
    pub offen: bool,
    pub wrack: bool,
    /// it stands about with nobody in it, no crew goes for it (the E-3A on its place)
    pub geparkt: bool,
    /// flares and foil hang behind it: a radar loses it for a moment
    pub stoert: bool,
    /// a container on it (container.rs): a box, half its size
    pub last: Option<(Iso, Vec3)>,
    /// (a region) the land they are all in, what is left of its buildings (Gefecht::ziele: the first of them has it)
    pub land: Option<crate::flugplatz::Land>,
    pub reste: Option<Arc<crate::zerstoerung::Reste>>,
}

/// the first thing on a ray
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Treff {
    pub t: f64,
    pub ort: Vec3,
    pub normal: Vec3,
    /// a body of the simulation (the town, a car), or a tank by its number
    pub koerper: Option<BodyId>,
    pub panzer: Option<usize>,
}

/// where a ray goes into a tank first
#[derive(Clone, Copy, Debug, PartialEq)]
struct Eintritt {
    koerper: usize,
    gruppe: Gruppe,
    d: Durchgang,
}

impl Ziel {
    /// a group's frame in the world
    pub fn iso(&self, g: Gruppe) -> Iso {
        match g {
            Gruppe::Wanne => self.lage,
            Gruppe::Turm => turm_iso(&self.bau, &self.lage, self.turm),
            Gruppe::Rohr => turm_iso(&self.bau, &self.lage, self.turm).mul(&rohr_iso(&self.bau, self.rohr)),
        }
    }

    /// the middle of the turret's box, of the hull's
    pub fn turm_mitte(&self) -> Vec3 {
        self.iso(Gruppe::Turm).transform_point(self.bau.turm_mitte)
    }

    pub fn wanne_mitte(&self) -> Vec3 {
        self.lage.transform_point(self.bau.mitte)
    }

    /// near enough to look closer (the barrel does not count)
    fn nah(&self, o: Vec3, d: Vec3) -> bool {
        let m = self.lage.transform_point(Vec3::new(0.0, 1.4, 0.0)) - o;
        let t = m.dot(d).max(0.0);
        let q = m - d * t;
        // (an aircraft is longer)
        let r = self.bau.luft.as_ref().and_then(|f| f.jet.as_ref()).map_or(5.6, |j| 9.6f64.max(1.5 * j.spitze.x));
        q.dot(q) < r * r
    }

    fn durchgaenge(&self, o: Vec3, d: Vec3) -> Vec<Eintritt> {
        let mut v = Vec::new();
        let gefaltet = self.bau.ponton.as_ref().map_or(0, |a| a.gefaltet);
        for g in [Gruppe::Wanne, Gruppe::Turm, Gruppe::Rohr] {
            if g != Gruppe::Wanne && !self.turm_da {
                continue;
            }
            let i = self.iso(g);
            let (lo, ld) = (i.inverse_transform_point(o), i.rot.inverse_rotate(d));
            for (k, b) in self.bau.koerper.iter().enumerate().filter(|(k, b)| b.gruppe == g && (gefaltet == 0 || (*k < gefaltet) != self.offen)) {
                if let Some(x) = b.strahl(lo, ld) {
                    v.push(Eintritt { koerper: k, gruppe: g, d: x });
                }
            }
        }
        v
    }

    /// the track (a wheel: left and right by turns) a ray meets: how far, which one, where it leaves its box again
    fn kette(&self, o: Vec3, d: Vec3) -> Option<(f64, usize, f64)> {
        let (lo, ld) = (self.lage.inverse_transform_point(o), self.lage.rot.inverse_rotate(d));
        let mut best: Option<(f64, usize, f64)> = None;
        for (k, b) in self.bau.ketten.iter().enumerate() {
            if let Some(x) = b.strahl(lo, ld) {
                if best.is_none_or(|b| x.ein < b.0) {
                    best = Some((x.ein, k, x.aus));
                }
            }
        }
        best
    }

    /// the first armour or track on a ray: how far, its outward direction
    pub fn strahl(&self, o: Vec3, d: Vec3) -> Option<(f64, Vec3)> {
        if !self.nah(o, d) {
            return None;
        }
        let mut best: Option<(f64, Vec3)> = None;
        for e in self.durchgaenge(o, d) {
            if best.is_none_or(|b| e.d.ein < b.0) {
                best = Some((e.d.ein, self.iso(e.gruppe).rot.rotate(e.d.normal)));
            }
        }
        if let Some((t, _, _)) = self.kette(o, d) {
            if best.is_none_or(|b| t < b.0) {
                best = Some((t, -d));
            }
        }
        best
    }
}

/// where a ray goes into a box: how far, the outward direction of that side
fn kasten_strahl(l: &Iso, h: Vec3, o: Vec3, d: Vec3) -> Option<(f64, Vec3)> {
    let (p, r) = (l.inverse_transform_point(o), l.rot.inverse_rotate(d));
    let (mut ein, mut aus, mut n) = (0.0, f64::INFINITY, None);
    for (k, (p, r, h)) in [(p.x, r.x, h.x), (p.y, r.y, h.y), (p.z, r.z, h.z)].into_iter().enumerate() {
        if r.abs() < 1e-12 {
            if p.abs() > h {
                return None;
            }
            continue;
        }
        let (a, b) = ((-h - p) / r, (h - p) / r);
        if a.min(b) > ein {
            (ein, n) = (a.min(b), Some((k, -r.signum())));
        }
        aus = aus.min(a.max(b));
    }
    let (k, s) = n.filter(|_| ein <= aus)?;
    Some((ein, l.rot.rotate([Vec3::X, Vec3::Y, Vec3::Z][k] * s)))
}

/// the first thing a ray meets within `weit`; `ohne`: a tank it does not see (its own)
pub fn strahl(sim: &Simulation, ziele: &[Ziel], ohne: Option<usize>, o: Vec3, d: Vec3, weit: f64) -> Option<Treff> {
    crate::uhren::zaehle(crate::uhren::Uhr::StrahlSchuss, 1);
    let mut best = sim.world().ray_cast(o, d, weit, &Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_AUTO)).map(|(k, h)| Treff { t: h.t, ort: h.point, normal: h.normal, koerper: Some(k), panzer: None });
    // (a region: beyond the tiles of solid ground its land and its houses are there by their heights: land_boden.rs)
    if let Some((l, reste)) = ziele.first().and_then(|z| z.land.map(|l| (l, z.reste.as_deref()))) {
        let bis = best.map_or(weit, |b| b.t);
        if let Some((t, n)) = crate::land_boden::strahl_mit(l, reste, o, d, bis).filter(|x| x.0 < 0.97 * bis - 0.6 || best.is_none()) {
            best = Some(Treff { t, ort: o + d * t, normal: n, koerper: None, panzer: None });
        }
    }
    for (i, z) in ziele.iter().enumerate().filter(|(i, _)| Some(*i) != ohne) {
        // (thin sheet, but it sets a fuse off)
        if let Some((l, h)) = z.last {
            if let Some((t, n)) = kasten_strahl(&l, h, o, d) {
                if t <= weit && best.is_none_or(|b| t < b.t) {
                    best = Some(Treff { t, ort: o + d * t, normal: n, koerper: None, panzer: None });
                }
            }
        }
        if let Some((t, n)) = z.strahl(o, d) {
            if t <= weit && best.is_none_or(|b| t < b.t) {
                best = Some(Treff { t, ort: o + d * t, normal: n, koerper: None, panzer: Some(i) });
            }
        }
    }
    best
}

/// a shell that comes to a tank
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anflug {
    pub von: Vec3,
    pub richtung: Vec3,
    pub kaliber: f64,
    pub pfeil: bool,
    /// what it goes through now (mm)
    pub durchschlag: f64,
    pub splitter: f64,
    pub wirkung: f64,
    /// its number: its dice
    pub nr: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ausgang {
    /// it only tore the track and flies on
    Kette,
    Abgeprallt,
    Gestoppt,
    Durchschlagen,
    /// a blast beside it (gefecht.rs)
    Gesprengt,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ergebnis {
    pub ausgang: Ausgang,
    /// the plate: which body and which of its plates (meaningless for Ausgang::Kette), the angle it came at (radians from square on), how
    /// much steel that was (mm)
    pub koerper: usize,
    pub platte: usize,
    pub winkel: f64,
    pub wirksam: f64,
    pub ort: Vec3,
    pub normal: Vec3,
    /// the track it went through first
    pub kette: Option<usize>,
    /// the parts it hurt (their number in Bauart::module, how much of 1), the whole tank's loss
    pub teile: Vec<(usize, f64)>,
    pub struktur: f64,
    /// where it comes out again and what it goes through then
    pub hinaus: Option<(Vec3, f64)>,
}

/// how flat a shell still bites (the cosine): below it glances off
const FLACH: f64 = 0.36;
const FLACH_PFEIL: f64 = 0.13;
/// what a track and its wheels take from a shell (mm)
const KETTE_NIMMT: f64 = 30.0;
/// how far a shell that bursts goes inside (m)
const BERSTET: f64 = 2.0;

/// how far a point is from a box (0 inside)
pub fn abstand(p: Vec3, lo: Vec3, hi: Vec3) -> f64 {
    let d = |v: f64, a: f64, b: f64| (a - v).max(v - b).max(0.0);
    let (x, y, z) = (d(p.x, lo.x, hi.x), d(p.y, lo.y, hi.y), d(p.z, lo.z, hi.z));
    sqrt(x * x + y * y + z * z)
}

/// what a shell does to a tank on whose armour or track its way leads (None: it passes)
pub fn beschuss(ziel: &Ziel, a: &Anflug) -> Option<Ergebnis> {
    let (o, d) = (a.von, a.richtung);
    if !ziel.nah(o, d) {
        return None;
    }
    let mut wuerfel = Pcg32::derive(0x7A6E_7A65_7221, a.nr as u64);
    let mut w = || wuerfel.f64();
    let wege = ziel.durchgaenge(o, d);
    let band = ziel.kette(o, d);
    let erster = wege.iter().copied().min_by(|x, y| x.d.ein.total_cmp(&y.d.ein));
    // ---- the track in front of the armour
    let kette = band.filter(|b| erster.is_none_or(|e| b.0 < e.d.ein));
    let pen = a.durchschlag * (0.93 + 0.14 * w()) - if kette.is_some() { KETTE_NIMMT } else { 0.0 };
    let Some(e) = erster else {
        let (t, k, aus) = kette?;
        let p = o + d * t;
        return Some(Ergebnis { ausgang: Ausgang::Kette, koerper: 0, platte: 0, winkel: 0.0, wirksam: KETTE_NIMMT, ort: p, normal: -d, kette: Some(k), teile: Vec::new(), struktur: 0.0, hinaus: Some((o + d * (aus + 0.05), pen.max(1.0))) });
    };
    let b = &ziel.bau.koerper[e.koerper];
    let i = ziel.iso(e.gruppe);
    let normal = i.rot.rotate(e.d.normal);
    let c = (-d.dot(normal)).clamp(0.0, 1.0);
    let dicke = b.platten[e.d.platte].1;
    let wirksam = dicke / c.max(0.10);
    let mut r = Ergebnis {
        ausgang: Ausgang::Gestoppt,
        koerper: e.koerper,
        platte: e.d.platte,
        winkel: atan2(sqrt(1.0 - c * c), c),
        wirksam,
        ort: o + d * e.d.ein,
        normal,
        kette: kette.map(|k| k.1),
        teile: Vec::new(),
        struktur: 0.0,
        hinaus: None,
    };
    // ---- too flat
    let flach = if a.pfeil { c < FLACH_PFEIL } else { c < FLACH && a.kaliber < 3.0 * dicke };
    if flach {
        r.ausgang = Ausgang::Abgeprallt;
        return Some(r);
    }
    let rest = pen - wirksam;
    if rest <= 0.0 {
        // (a blow that nearly went through shakes what sits behind the plate)
        if e.gruppe == Gruppe::Rohr && -rest < 0.35 * pen {
            for (k, m) in ziel.bau.module.iter().enumerate() {
                if matches!(m.teil, Teil::Geschuetz | Teil::Optik) {
                    r.teile.push((k, 0.10 + 0.20 * w()));
                }
            }
        }
        return Some(r);
    }
    // ---- through: as far as the hollow goes, one body after the other
    r.ausgang = Ausgang::Durchschlagen;
    let (mut ende, mut letzter) = (e.d.aus, e);
    loop {
        let weiter = wege.iter().copied().filter(|x| x.d.ein <= ende + 0.05 && x.d.aus > ende + 1e-6).max_by(|x, y| x.d.aus.total_cmp(&y.d.aus));
        match weiter {
            Some(x) => (ende, letzter) = (x.d.aus, x),
            None => break,
        }
    }
    let tief = if a.pfeil { ende - e.d.ein } else { (ende - e.d.ein).min(BERSTET) };
    // (a shell that only just came through has less to give)
    let kraft = a.wirkung * (0.55 + 0.45 * (rest / (0.35 * pen)).min(1.0));
    let schritte = (tief / 0.08) as usize + 1;
    for (k, m) in ziel.bau.module.iter().enumerate() {
        if m.gruppe != Gruppe::Wanne && !ziel.turm_da {
            continue;
        }
        let i = ziel.iso(m.gruppe);
        let (lo, ld) = (i.inverse_transform_point(o + d * e.d.ein), i.rot.inverse_rotate(d));
        let mut nah = f64::INFINITY;
        for s in 0..=schritte {
            nah = nah.min(abstand(lo + ld * (tief * s as f64 / schritte as f64), m.lo, m.hi));
        }
        if !a.pfeil {
            // (it bursts at the end of its way)
            nah = nah.min(abstand(lo + ld * tief, m.lo, m.hi) / 1.4);
        }
        let schaden = if nah <= 0.02 {
            kraft * (0.60 + 0.55 * w())
        } else if nah < a.splitter {
            kraft * 0.5 * (1.0 - nah / a.splitter) * (0.4 + 0.8 * w())
        } else {
            0.0
        };
        if schaden > 0.02 {
            r.teile.push((k, schaden));
        }
    }
    r.struktur = kraft * (if a.pfeil { 0.22 } else { 0.27 }) * (0.75 + 0.5 * w());
    if a.pfeil {
        let g = ziel.bau.koerper[letzter.koerper].platten[letzter.d.hinten].1;
        let uebrig = rest - g - 60.0 * tief;
        if uebrig > 20.0 {
            r.hinaus = Some((o + d * (ende + 0.1), uebrig));
        }
    }
    Some(r)
}
