//! A side's lesser base (OrtArt::Stuetzpunkt), north or south of its main barracks: a short paved runway with an apron, hangars and a tower, places for
//! helicopters, a park for vehicles with its halls, quarters round a drill square, workshops, stores of fuel and ammunition, a fence with one gate; outside
//! the gate a siding with a loading ramp.
//!
//! All of it is drawn in the base's own frame (orte::LAGER): u runs towards the front, n beside it; the runway lies at the back, along n, the gate at
//! the front.  No two are turned alike, and some are the mirror image of others.

use super::geo::*;
use super::Auftrag;
use crate::ladehof::{ABSTAND, RAMPENHOCH};
use crate::noise::{grad, hash2, smooth, unit};
use crate::orte::{LAGER, LAGER_TOR};
use crate::rng::Rng;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

/// the runway in the base's frame: where along u its middle line runs, half its length, half its width (m).  Room for transports, not for a C-5
pub const BAHN: [f32; 3] = [-340.0, 575.0, 16.0];

struct Bau<'a> {
    a: &'a Auftrag<'a>,
    /// the frame: the ways u and n run
    u: P,
    n: P,
    b: Bestand,
    r: Rng,
}

/// how a building is dressed
#[derive(Clone, Copy)]
struct Kleid {
    fassade: Fassade,
    farbe: u8,
    dach: Dachform,
    dachfarbe: u8,
    dachhoch: f32,
    hoch: f32,
    merkmale: u16,
}

impl Bau<'_> {
    fn ort(&self, u: f32, n: f32) -> P {
        (self.u.0 * u + self.n.0 * n, self.u.1 * u + self.n.1 * n)
    }

    /// a way of the frame (one of its four)
    fn weg(&self, u: f32, n: f32) -> P {
        einheit(self.ort(u, n))
    }

    fn viereck(&self, u: [f32; 2], n: [f32; 2]) -> Vec<P> {
        richtig(vec![self.ort(u[0], n[0]), self.ort(u[1], n[0]), self.ort(u[1], n[1]), self.ort(u[0], n[1])])
    }

    fn flaeche(&mut self, u: [f32; 2], n: [f32; 2], art: Grund) {
        let ecken = self.viereck(u, n);
        self.b.flaechen.push(Flaeche { ecken, art });
    }

    fn kreis(&mut self, u: f32, n: f32, r: f32, art: Grund) {
        let ecken = richtig((0..24).map(|i| hin(self.ort(u, n), richtung(i as f32 * core::f32::consts::TAU / 24.0), r)).collect());
        self.b.flaechen.push(Flaeche { ecken, art });
    }

    fn strasse(&mut self, p: &[P], halb: f32, belag: Belag, art: Gassenart) {
        let punkte = p.iter().map(|q| self.ort(q.0, q.1)).collect();
        self.b.gassen.push(Gasse { markiert: halb > 3.4 && belag == Belag::Asphalt, ..Gasse::weg(punkte, halb, belag, art) });
    }

    fn trakt(&self, u: f32, n: f32, vorn: P, breit: f32, tief: f32, geschosse: u8, k: Kleid) -> Trakt {
        let m = self.ort(u, n);
        Trakt { x: m.0, z: m.1, hin: self.weg(vorn.0, vorn.1), breit, tief, ab: 0.0, geschosse, hoch: k.hoch, dach: k.dach, dachhoch: k.dachhoch, laengs: breit >= tief, fassade: k.fassade, farbe: k.farbe, dachfarbe: k.dachfarbe, merkmale: k.merkmale }
    }

    fn haus(&mut self, art: Hausart, t: &[Trakt]) {
        let w = self.r.next_u64() as u32;
        self.b.haus(art, w, t);
    }

    fn ding(&mut self, u: f32, n: f32, vorn: P, art: Dingart) {
        let (p, h) = (self.ort(u, n), self.weg(vorn.0, vorn.1));
        let wurf = self.r.next_u64() as u16;
        self.b.dinge.push(Ding { x: p.0, z: p.1, hin: h, art, wurf });
    }

    fn zaun(&mut self, p: &[P], art: Zaunart, hoch: f32) {
        let punkte = p.iter().map(|q| self.ort(q.0, q.1)).collect();
        self.b.zaeune.push(Zaun { punkte, art, hoch });
    }

    /// a tree, where nothing else is
    fn baum(&mut self, u: f32, n: f32, art: Baumart, hoch: [f32; 2]) {
        let p = self.ort(u, n);
        let im_haus = self.b.trakte.iter().any(|t| { let q = t.innen(p.0, p.1); q.0.abs() < 0.5 * t.breit + 2.5 && q.1.abs() < 0.5 * t.tief + 2.5 });
        let auf_weg = self.b.gassen.iter().any(|g| an_linie(&g.punkte, p).0 < g.halb + 1.6);
        let fest = |f: &Flaeche| !matches!(f.art, Grund::Rasen | Grund::Wiese) && drin(&f.ecken, p);
        if im_haus || auf_weg || self.b.flaechen.iter().any(fest) || (self.a.wasser)(p.0, p.1) < 3.0 || (self.a.wege)(p.0, p.1) < 2.0 {
            return;
        }
        let hoch = self.r.range_f32(hoch[0], hoch[1]);
        self.b.baeume.push(Baum { x: p.0, z: p.1, hoch, art });
    }
}

pub fn planen(a: &Auftrag) -> Bestand {
    let (u, n) = a.lager.unwrap_or(((1.0, 0.0), (0.0, 1.0)));
    let mut l = Bau { a, u, n, b: Bestand::default(), r: Rng::new(a.seed) };
    let (u0, n0, u1, n1) = (LAGER[0], LAGER[1], LAGER[2], LAGER[3]);
    let vorn = (1.0, 0.0);
    let hinten = (-1.0, 0.0);
    // ---- which of three ways it is laid out, on which side of the gate the quarters lie (1: beyond it, -1: the vehicles there)
    let art = (crate::noise::hash2(a.seed as i32, (a.seed >> 32) as i32, 0x57A7) % 3) as u8;
    let z = if l.r.chance(0.5) { 1.0f32 } else { -1.0 };
    // ---- the ground: mown grass inside the fence
    l.flaeche([u0, u1], [n0, n1], Grund::Rasen);
    // ---- the runway, a turning place at both its ends, the taxiway, the apron
    let [bu, bl, bb] = BAHN;
    l.flaeche([bu - bb, bu + bb], [-bl, bl], Grund::Startbahn);
    for s in [-1.0f32, 1.0] {
        let e = |v: f32| s * v;
        l.flaeche([bu + bb, bu + bb + 34.0], if s < 0.0 { [e(bl), e(bl - 46.0)] } else { [e(bl - 46.0), e(bl)] }, Grund::Beton);
    }
    let rollweg = -225.0;
    l.flaeche([rollweg - 9.0, rollweg + 9.0], [-548.0, 548.0], Grund::Vorfeld);
    for m in [-548.0f32, 0.0, 548.0] {
        let m = m.clamp(-539.0, 539.0);
        l.flaeche([bu + bb, rollweg - 9.0], [m - 9.0, m + 9.0], Grund::Vorfeld);
    }
    // (z turns what lies along the runway round; `quer`: two places in order)
    let quer = |a: f32, b: f32| if z > 0.0 { [a, b] } else { [-b, -a] };
    // (turned round, all of it lies a little farther on: the road from the gate comes in beside the hangars)
    let vf = move |m: f32| z * m - if z > 0.0 { 0.0 } else { 66.0 };
    let (v0, v1) = if z > 0.0 { (-235.0f32, 150.0f32) } else { (-216.0, 183.0) };
    // (its side by the taxiway first: Grund::Vorfeld)
    let ecken = vec![l.ort(rollweg + 9.0, v0), l.ort(rollweg + 9.0, v1), l.ort(-70.0, v1), l.ort(-70.0, v0)];
    l.b.flaechen.push(Flaeche { ecken, art: Grund::Vorfeld });
    for (m, h) in [(v0 - 3.5, 1.0f32), (v1 + 3.5, -1.0)] {
        for u in [-176.0f32, -100.0] {
            let (p, h) = (l.ort(u, m), l.weg(0.0, h));
            l.b.dinge.push(Ding { x: p.0, z: p.1, hin: h, art: Dingart::Lichtmast, wurf: 0 });
        }
    }
    // ---- the hangars look onto the apron, a tower beside them
    let blech = Kleid { fassade: Fassade::Blech, farbe: 6, dach: Dachform::Tonne, dachfarbe: 12, dachhoch: 5.5, hoch: 7.6, merkmale: merkmal::TORE };
    match art {
        0 => for i in 0..3 {
            let t = l.trakt(-48.0, vf(-196.0 + 56.0 * i as f32), hinten, 46.0, 38.0, 1, blech);
            l.haus(Hausart::Halle, &[t]);
        },
        1 => for i in 0..2 {
            // (two large ones, a workshop on the side of each)
            let m = -178.0 + 88.0 * i as f32;
            let k = Kleid { dach: Dachform::Sattel, dachhoch: 4.6, hoch: 9.4, farbe: 2, ..blech };
            let t = l.trakt(-46.0, vf(m), hinten, 62.0, 42.0, 1, k);
            let n = l.trakt(-49.0, vf(m + 38.0), hinten, 15.0, 30.0, 1, Kleid { dach: Dachform::Flach, dachhoch: 0.0, hoch: 4.4, merkmale: merkmal::TUER, ..blech });
            l.haus(Hausart::Halle, &[t, n]);
        },
        _ => for i in 0..4 {
            // (shelters of concrete, each by itself behind a strip of its own)
            let m = -214.0 + 46.0 * i as f32;
            let k = Kleid { fassade: Fassade::Beton, farbe: 6, dachfarbe: 10, dachhoch: 6.4, hoch: 3.2, ..blech };
            let t = l.trakt(-44.0, vf(m), hinten, 25.0, 32.0, 1, k);
            l.haus(Hausart::Halle, &[t]);
            l.flaeche([-71.0, -59.0], [vf(m) - 10.0, vf(m) + 10.0], Grund::Beton);
        },
    }
    let klinker = Kleid { fassade: Fassade::Klinker, farbe: 4, dach: Dachform::Walm, dachfarbe: 9, dachhoch: 3.4, hoch: 3.3, merkmale: merkmal::TUER };
    let glas = Kleid { fassade: Fassade::Glas, farbe: 2, dach: Dachform::Flach, dachfarbe: 12, dachhoch: 0.0, hoch: 3.4, merkmale: 0 };
    let flach = Kleid { dach: Dachform::Flach, dachfarbe: 12, dachhoch: 0.0, ..klinker };
    let fuss = l.trakt(-52.0, vf(2.0), hinten, 24.0, 12.0, 2, flach);
    let schaft = Trakt { merkmale: merkmal::FENSTERLOS, ..l.trakt(-52.0, vf(5.0), hinten, 6.4, 6.4, 5, flach) };
    let kanzel = Trakt { ab: 16.5, ..l.trakt(-52.0, vf(5.0), hinten, 8.2, 8.2, 1, glas) };
    l.haus(Hausart::Kommandohaus, &[fuss, schaft, kanzel]);
    let wehr = l.trakt(-50.0, vf(60.0), hinten, 26.0, 15.0, 1, Kleid { hoch: 5.0, merkmale: merkmal::TORE, ..flach });
    l.haus(Hausart::Feuerwehr, &[wehr]);
    let lager = l.trakt(-50.0, vf(112.0), hinten, 34.0, 18.0, 1, Kleid { fassade: Fassade::Beton, hoch: 5.6, merkmale: merkmal::TORE, ..flach });
    l.haus(Hausart::Lager, &[lager]);
    // ---- three places for helicopters
    let pads = [(-140.0f32, z * 232.0f32), (-140.0, z * 300.0), (-140.0, z * 368.0)];
    for (i, p) in pads.into_iter().enumerate() {
        // (the middle one is the game's landing place: that one's sign comes with it)
        l.kreis(p.0, p.1, 14.0, if i == 1 { Grund::Beton } else { Grund::Landeplatz });
        l.flaeche([rollweg + 9.0, p.0 - 12.5], [p.1 - 3.5, p.1 + 3.5], Grund::Asphalt);
    }
    // ---- the roads inside: from the gate to the apron, to the vehicles, to the stores
    let tor = LAGER_TOR;
    let as_ = Belag::Asphalt;
    if z > 0.0 {
        // (its bend as wide as a long lorry needs)
        let r = 16.0;
        let bogen = (0..=6).map(|i| { let (s, c) = crate::noise::sin_cos(i as f32 * core::f32::consts::FRAC_PI_2 / 6.0); let vor = if tor.1 < 140.0 { 1.0 } else { -1.0 }; (-92.0 + r * (1.0 - s), tor.1 + vor * r * (1.0 - c)) });
        let weg: Vec<P> = [tor, (tor.0 - 30.0, tor.1), (-20.0, tor.1)].into_iter().chain(bogen).chain([(-92.0, 140.0)]).collect();
        l.strasse(&weg, 3.8, as_, Gassenart::Strasse);
    } else {
        l.strasse(&[tor, (tor.0 - 30.0, tor.1), (-20.0, tor.1), (-66.0, tor.1)], 3.8, as_, Gassenart::Strasse);
    }
    let nach_n = |v: f32| z * v;
    if z > 0.0 {
        l.strasse(&[(20.0, tor.1), (20.0, -60.0), (20.0, -262.0), (20.0, -430.0)], 3.4, as_, Gassenart::Zufahrt);
        l.strasse(&[(235.0, tor.1), (235.0, 392.0), (60.0, 392.0), (60.0, tor.1)], 2.8, as_, Gassenart::Zufahrt);
    } else {
        l.strasse(&[(20.0, tor.1), (20.0, 262.0), (20.0, 430.0)], 3.4, as_, Gassenart::Zufahrt);
        l.strasse(&[(240.0, tor.1), (240.0, -392.0), (20.0, -392.0), (20.0, tor.1)], 2.8, as_, Gassenart::Zufahrt);
    }
    l.strasse(&[(20.0, nach_n(-262.0)), (150.0, nach_n(-262.0)), (212.0, nach_n(-262.0)), (212.0, nach_n(-300.0))], 3.4, as_, Gassenart::Zufahrt);
    // ---- the park for vehicles: concrete, halls about it, the places before them
    let park = ([100.0f32, 322.0], [-585.0f32, -300.0]);
    l.flaeche(park.0, quer(park.1[0], park.1[1]), Grund::Beton);
    let halle = Kleid { fassade: Fassade::Klinker, farbe: 3, dach: Dachform::Pult, dachfarbe: 12, dachhoch: 1.6, hoch: 5.4, merkmale: merkmal::TORE };
    let mut plaetze: Vec<(P, P)> = Vec::new();
    // (where a hall stands, which way it looks, how long)
    let hallen: Vec<(f32, f32, P, f32)> = match art {
        0 => [(-598.0f32, 1.0f32), (-318.0, -1.0)].into_iter().flat_map(|(m, v)| (0..3).filter(move |i| v > 0.0 || *i != 1).map(move |i| (136.0 + 75.0 * i as f32, m, (0.0, v), 64.0))).collect(),
        1 => vec![(146.0, -598.0, (0.0, 1.0), 82.0), (252.0, -598.0, (0.0, 1.0), 82.0), (92.0, -500.0, (1.0, 0.0), 78.0), (92.0, -408.0, (1.0, 0.0), 78.0), (330.0, -500.0, (-1.0, 0.0), 78.0), (330.0, -408.0, (-1.0, 0.0), 78.0)],
        _ => vec![(142.0, -450.0, (0.0, -1.0), 72.0), (142.0, -434.8, (0.0, 1.0), 72.0), (272.0, -450.0, (0.0, -1.0), 72.0), (272.0, -434.8, (0.0, 1.0), 72.0), (142.0, -598.0, (0.0, 1.0), 72.0), (272.0, -598.0, (0.0, 1.0), 72.0)],
    };
    for (x, m, v, lang) in &hallen {
        let v = (v.0, z * v.1);
        let t = l.trakt(*x, z * m, v, *lang, 15.0, 1, halle);
        l.haus(Hausart::Fahrzeughalle, &[t]);
        let n = ((lang - 4.0) / 10.0) as i32;
        for k in 0..n {
            let s = (k as f32 - 0.5 * (n - 1) as f32) * 10.0;
            plaetze.push((l.ort(x + v.0 * 17.0 + v.1.abs() * s, z * m + v.1 * 17.0 + v.0.abs() * s), l.weg(v.0, v.1)));
        }
    }
    let werkstatt = l.trakt(66.0, nach_n(-340.0), hinten, 42.0, 18.0, 1, Kleid { hoch: 6.2, ..halle });
    l.haus(Hausart::Werkstatt, &[werkstatt]);
    // ---- fuel: tanks in a basin of concrete, a roof over the pumps beside the road
    l.flaeche([-46.0, -26.0], quer(-352.0, -286.0), Grund::Beton);
    let tank = Kleid { fassade: Fassade::Blech, farbe: 7, dach: Dachform::Flach, dachfarbe: 12, dachhoch: 0.0, hoch: 5.5, merkmale: merkmal::RUND };
    for i in 0..3 {
        let t = l.trakt(-36.0, nach_n(-300.0 - 19.0 * i as f32), vorn, 12.0, 12.0, 1, tank);
        l.haus(Hausart::Tank, &[t]);
    }
    l.zaun(&[(-46.0, nach_n(-352.0)), (-46.0, nach_n(-286.0)), (-26.0, nach_n(-286.0)), (-26.0, nach_n(-352.0)), (-46.0, nach_n(-352.0))], Zaunart::Mauer, 1.0);
    l.flaeche([-16.0, 14.0], quer(-342.0, -296.0), Grund::Asphalt);
    let dach = Trakt { ab: 4.6, ..l.trakt(-1.0, nach_n(-319.0), vorn, 24.0, 11.0, 1, Kleid { fassade: Fassade::Blech, farbe: 7, dach: Dachform::Flach, dachfarbe: 12, dachhoch: 0.0, hoch: 0.8, merkmale: merkmal::FENSTERLOS }) };
    let kasse = l.trakt(-13.0, nach_n(-319.0), vorn, 8.0, 5.0, 1, Kleid { hoch: 3.0, ..flach });
    l.haus(Hausart::Tankstelle, &[kasse, dach]);
    for m in [-326.0f32, -312.0] {
        l.ding(1.0, nach_n(m), (0.0, 1.0), Dingart::Zapfsaeule);
    }
    // ---- ammunition: at the end of the road, far from the quarters, behind a fence of its own
    let bunker = Kleid { fassade: Fassade::Beton, farbe: 6, dach: Dachform::Tonne, dachfarbe: 12, dachhoch: 2.6, hoch: 2.6, merkmale: merkmal::TORE | merkmal::FENSTERLOS };
    for (x, m, v) in [(-14.0f32, -452.0f32, 1.0f32), (-14.0, -486.0, 1.0), (-14.0, -520.0, 1.0), (54.0, -470.0, -1.0), (54.0, -504.0, -1.0)] {
        let t = l.trakt(x, nach_n(m), (v, 0.0), 18.0, 12.0, 1, bunker);
        l.haus(Hausart::Munitionsbunker, &[t]);
    }
    l.strasse(&[(20.0, nach_n(-430.0)), (20.0, nach_n(-536.0))], 3.0, as_, Gassenart::Zufahrt);
    l.zaun(&[(14.0, nach_n(-436.0)), (-32.0, nach_n(-436.0)), (-32.0, nach_n(-544.0)), (70.0, nach_n(-544.0)), (70.0, nach_n(-436.0)), (26.0, nach_n(-436.0))], Zaunart::Maschen, 2.2);
    // ---- the drill square, the flag; the staff, the quarters, the mess
    l.flaeche([88.0, 222.0], quer(30.0, 136.0), Grund::Exerzierplatz);
    let stab = l.trakt(62.0, nach_n(84.0), vorn, 44.0, 14.0, 3, klinker);
    l.haus(Hausart::Kommandohaus, &[stab]);
    let messe = l.trakt(262.0, nach_n(84.0), hinten, 40.0, 18.0, 1, Kleid { hoch: 4.4, ..klinker });
    l.haus(Hausart::Gasthof, &[messe]);
    let putz = Kleid { fassade: if l.r.chance(0.5) { Fassade::Putz } else { Fassade::Klinker }, farbe: 5, dachhoch: 4.0, ..klinker };
    let bloecke: Vec<(f32, f32, P, f32, u8)> = match art {
        // (rows, courts, a comb)
        0 => vec![(110.0, 206.0, (0.0, -1.0), 52.0, 3), (180.0, 206.0, (0.0, -1.0), 52.0, 3), (110.0, 262.0, (0.0, 1.0), 52.0, 3), (180.0, 262.0, (0.0, 1.0), 52.0, 3), (110.0, 346.0, (0.0, 1.0), 52.0, 3), (180.0, 346.0, (0.0, 1.0), 52.0, 3), (292.0, 246.0, hinten, 52.0, 3), (292.0, 318.0, hinten, 52.0, 3)],
        1 => vec![(148.0, 206.0, (0.0, -1.0), 92.0, 3), (96.0, 270.0, vorn, 78.0, 3), (201.0, 270.0, hinten, 78.0, 3), (148.0, 334.0, (0.0, 1.0), 92.0, 3), (292.0, 240.0, hinten, 62.0, 2), (292.0, 330.0, hinten, 74.0, 2)],
        _ => vec![(86.0, 268.0, vorn, 84.0, 2), (124.0, 268.0, vorn, 84.0, 2), (162.0, 268.0, vorn, 84.0, 2), (200.0, 268.0, vorn, 84.0, 2), (143.0, 362.0, (0.0, -1.0), 110.0, 3), (292.0, 250.0, hinten, 70.0, 3)],
    };
    for (x, m, v, lang, g) in bloecke {
        let t = l.trakt(x, nach_n(m), (v.0, z * v.1), lang, 13.0, g, putz);
        l.haus(Hausart::Unterkunft, &[t]);
    }
    let revier = l.trakt(292.0, nach_n(392.0), hinten, 30.0, 13.0, 2, putz);
    l.haus(Hausart::Krankenhaus, &[revier]);
    l.flaeche([80.0, 200.0], quer(420.0, 492.0), Grund::Sportplatz);
    for s in [80.0f32 + 3.6, 200.0 - 3.6] {
        l.b.dinge.push({ let p = l.ort(s, nach_n(456.0)); let h = l.weg(if s < 140.0 { 1.0 } else { -1.0 }, 0.0); Ding { x: p.0, z: p.1, hin: h, art: Dingart::Leitungsmast, wurf: 3 } });
    }
    let sporthalle = l.trakt(256.0, nach_n(456.0), hinten, 44.0, 26.0, 1, Kleid { hoch: 7.4, ..flach });
    l.haus(Hausart::Sporthalle, &[sporthalle]);
    // ---- the guard at the gate, the fence
    let wache = l.trakt(tor.0 - 16.0, tor.1 + 13.0, (0.0, -1.0), 14.0, 7.0, 1, Kleid { dach: Dachform::Zelt, dachhoch: 2.0, ..klinker });
    l.haus(Hausart::Wache, &[wache]);
    let ring = [(tor.0, tor.1 + 5.0), (u1, n1), (u0, n1), (u0, n0), (u1, n0), (tor.0, tor.1 - 5.0)].map(|q| l.ort(q.0, q.1)).to_vec();
    l.b.zaeune.push(Zaun { punkte: ring, art: Zaunart::Stacheldraht, hoch: 2.6 });
    l.ding(tor.0 - 4.0, tor.1 + 5.6, vorn, Dingart::Wachhaus);
    l.ding(tor.0 - 3.0, tor.1, (0.0, 1.0), Dingart::Schranke);
    for q in [-1.0f32, 1.0] {
        l.ding(tor.0 + 3.0, tor.1 + q * 8.0, vorn, Dingart::Sandsaecke);
        l.ding(tor.0 + 10.0, tor.1 + q * 9.0, vorn, Dingart::Panzersperre);
        l.ding(tor.0 + 16.0, tor.1 + q * 10.5, vorn, Dingart::Panzersperre);
    }
    let fahne = (100.0, nach_n(84.0));
    l.ding(fahne.0, fahne.1, vorn, Dingart::Fahnenmast);
    for k in 0..4 {
        plaetze.push((l.ort(120.0 + 12.0 * k as f32, nach_n(44.0)), l.weg(0.0, z)));
    }
    // (the apron's stand between the hangars, not where a wing passes)
    for m in [-232.0f32, -18.0, 34.0, 86.0, 138.0] {
        l.ding(-68.5, vf(m), hinten, Dingart::Laterne);
    }
    let raster = |u: [f32; 2], n: [f32; 2]| -> [[f32; 2]; 2] { [u, quer(n[0], n[1])] };
    leben(&mut l, &raster(  [26.0, 328.0], [150.0, 415.0]), Zone::Wohnen);
    leben(&mut l, &raster([44.0, 330.0], [8.0, 160.0]), Zone::Wohnen);
    leben(&mut l, &raster([30.0, 330.0], [-290.0, 6.0]), Zone::Uebung);
    leben(&mut l, &raster([28.0, 98.0], [-430.0, -296.0]), Zone::Technik);
    leben(&mut l, &raster([100.0, 322.0], [-585.0, -300.0]), Zone::Fahrzeuge);
    leben(&mut l, &raster([-64.0, 14.0], [-284.0, 150.0]), Zone::Technik);
    // ---- the siding outside the fence, where the railway goes by: a platform beside it, a paved yard, a road to the gate
    // (first how the roads come from outside to the gate, round the fence if they come from the back: it keeps out of their way)
    let aussen = 48.0;
    let vor_tor = (tor.0 + 62.0, tor.1);
    let mut wege: Vec<(Vec<P>, f32)> = Vec::new();
    for (e, k) in a.einfahrten {
        let p = (skalar(*e, u), skalar(*e, n));
        let mut weg = vec![p];
        let (ra, ro) = (u0 - aussen, u1 + aussen + 14.0);
        let (na, no) = (n0 - aussen, n1 + aussen);
        // (from the back or from the side: along the fence to its next corner at the front)
        if p.0 < u1 {
            let oben = p.1 > 0.0;
            let rand = if oben { no } else { na };
            if p.0 < u0 {
                weg.push((ra, rand));
            } else {
                weg.push((p.0 + 40.0, rand));
            }
            weg.push((ro - 60.0, rand));
        }
        if weg.len() > 1 {
            let oben = p.1 > 0.0;
            weg.push((ro, if oben { no - 60.0 } else { na + 60.0 }));
            weg.push((ro, tor.1 + if oben { 70.0 } else { -70.0 }));
        } else {
            weg.push(((0.5 * (p.0 + vor_tor.0)).max(ro + 10.0), 0.35 * p.1 + 0.65 * tor.1));
        }
        weg.push(vor_tor);
        let mut q = gleichmaessig(&weg, 12.0);
        glaetten(&mut q, 6, false);
        wege.push((q, k.halb().max(3.3)));
    }
    let rampe = verladen(&mut l, tor, &wege);
    // (where there was no other place for its yard the road goes round behind it)
    if let Some((_, hof)) = &rampe {
        let (o, x, y) = (hof[0], einheit(minus(hof[1], hof[0])), einheit(minus(hof[3], hof[0])));
        for (w, halb) in &mut wege {
            let (breit, tief) = (abstand(hof[0], hof[1]) + 10.0 + *halb, abstand(hof[0], hof[3]) + 6.0 + *halb);
            let mut etwas = false;
            for q in w.iter_mut().skip(1) {
                let d = minus(*q, o);
                let (a, b) = (skalar(d, x), skalar(d, y));
                if a > -10.0 - *halb && a < breit && b > -8.0 && b < tief {
                    *q = plus(*q, mal(y, tief - b));
                    etwas = true;
                }
            }
            if etwas {
                *w = gleichmaessig(w, 12.0);
                glaetten(w, 2, false);
            }
        }
    }
    // ---- the roads to the gate
    l.strasse(&[tor, vor_tor], 4.2, Belag::Asphalt, Gassenart::Hauptstrasse);
    for (q, halb) in &wege {
        l.strasse(q, *halb, Belag::Asphalt, Gassenart::Hauptstrasse);
    }
    // ---- lamps along the roads inside
    let innere: Vec<(Vec<P>, f32)> = l.b.gassen.iter().filter(|g| g.art != Gassenart::Hauptstrasse).map(|g| (g.punkte.clone(), g.halb)).collect();
    for (w, halb) in innere {
        for (i, q) in gleichmaessig(&w, 34.0).into_iter().enumerate().skip(1) {
            let d = einheit(minus(an_stelle(&w, 34.0 * i as f32 + 1.0).0, q));
            let s = if i % 2 == 0 { 1.0 } else { -1.0 };
            let p = hin(q, innen(d), s * (halb + 0.9));
            if !l.b.trakte.iter().any(|t| { let e = t.innen(p.0, p.1); e.0.abs() < 0.5 * t.breit + 0.6 && e.1.abs() < 0.5 * t.tief + 0.6 }) {
                l.b.dinge.push(Ding { x: p.0, z: p.1, hin: mal(innen(d), -s), art: Dingart::Laterne, wurf: 0 });
            }
        }
    }
    // ---- trees: rows along the roads, groups between the buildings and along the fence; none near the runway
    for i in 0..26 {
        let x = -12.0 + 13.0 * i as f32;
        for s in [-1.0f32, 1.0] {
            l.baum(x, tor.1 + s * 8.6, Baumart::Linde, [9.0, 13.0]);
        }
    }
    let salz = a.seed as u32;
    for i in 0..60 {
        for k in 0..100 {
            let h = hash2(i, k, salz ^ 0x5B);
            let (x, m) = (-60.0 + 6.7 * (i as f32 + unit(h, 0)), n0 + 8.0 + 12.3 * (k as f32 + unit(h, 1)));
            let gruppe = grad(x / 70.0, m / 70.0, salz ^ 0x5C) + 0.5 * smooth(290.0, 335.0, x) + 0.35 * smooth(400.0, 600.0, m.abs());
            if x < u1 - 5.0 && m < n1 - 5.0 && gruppe > 0.42 && unit(h, 2) < 0.55 {
                let art = if unit(h, 3) < 0.5 { Baumart::Kiefer } else if unit(h, 3) < 0.8 { Baumart::Birke } else { Baumart::Eiche };
                l.baum(x, m, art, [8.0, 17.0]);
            }
        }
    }
    // ---- what the game asks for
    let mitte = pads[1];
    plaetze.retain(|q| !l.b.trakte.iter().any(|t| { let i = t.innen(q.0.0, q.0.1); i.0.abs() < 0.5 * t.breit + 1.5 && i.1.abs() < 0.5 * t.tief + 1.5 }));
    l.b.kaserne = Some(Kaserne { mitte: l.ort(0.5 * (u0 + u1), 0.0), ecken: l.viereck([u0, u1], [n0, n1]), tor: l.ort(tor.0, tor.1), hinein: l.weg(-1.0, 0.0), fahne: l.ort(fahne.0, fahne.1), plaetze, landeplatz: (l.ort(mitte.0, mitte.1), 14.0), rampe: rampe.as_ref().map(|r| r.0) });
    // (its outline: the fence; the yard's side of it bulges out to the siding, as far as one ring can)
    let mut umriss = vec![(u0 - 9.0, n0 - 9.0), (u1 + 9.0, n0 - 9.0)];
    if let Some((_, hof)) = &rampe {
        let (lo, hi) = hof.iter().fold((f32::MAX, f32::MIN), |s, q| (s.0.min(q.1), s.1.max(q.1)));
        let weit = hof.iter().map(|q| q.0).fold(u1 + 60.0, f32::max);
        let hi = hi.min(tor.1 - 20.0);
        if lo > n0 && lo < hi {
            umriss.extend([(u1 + 9.0, lo - 6.0), (weit, lo - 6.0), (weit, hi + 6.0)]);
        }
    }
    umriss.extend([(u1 + 74.0, tor.1 - 12.0), (u1 + 74.0, tor.1 + 14.0), (u1 + 9.0, tor.1 + 40.0), (u1 + 9.0, n1 + 9.0), (u0 - 9.0, n1 + 9.0)]);
    l.b.umriss = richtig(umriss.into_iter().map(|q| l.ort(q.0, q.1)).collect());
    l.b.typ = Some(Ortstyp::Garnisonsstadt);
    l.b
}

/// what a part of the ground between the buildings is for
#[derive(Clone, Copy, PartialEq, Eq)]
enum Zone {
    Wohnen, Uebung, Technik, Fahrzeuge,
}

/// the ground between the buildings: greens with paths, hedges, benches, a place to grill; a course of obstacles, a place where the exercise is talked
/// over; goods, trailers, spare parts; lorries in rows on the vehicles' concrete
fn leben(l: &mut Bau, k: &[[f32; 2]; 2], zone: Zone) {
    use super::hofraum::{Raum, Recht};
    let boden = super::boden::Boden::neu(l.a, 1.05 * l.a.radius, 40.0);
    let mut rng = Rng::new(l.r.next_u64());
    let c = super::charakter::Charakter::neu(l.a, &boden, &mut rng);
    let mut bau = super::bau::Bau::neu(l.a, &boden, c, rng);
    let p = l.viereck(k[0], k[1]);
    for t in l.b.trakte.iter().filter(|t| t.ab < 4.0) {
        bau.belegen(super::bau::Bau::kiste(t, 0));
    }
    for g in &l.b.gassen {
        bau.weg_belegen(&g.punkte, g.halb);
        // (where one ends one turns: a round place)
        for e in [g.punkte[0], g.punkte[g.punkte.len() - 1]] {
            bau.weg_belegen(&[e, hin(e, (1.0, 0.0), 0.1)], 9.4);
        }
    }
    let mut raum = Raum::neu(&bau, &p, l.u, 1.0, 3.0, 1.6);
    for f in l.b.flaechen.iter().filter(|f| !matches!(f.art, Grund::Rasen) && !(zone == Zone::Fahrzeuge && f.art == Grund::Beton)) {
        raum.nimm_vieleck(&f.ecken);
    }
    for d in &l.b.dinge {
        raum.nimm_kreis((d.x, d.z), 3.0);
    }
    match zone {
        Zone::Technik => super::betrieb::fuellen(&mut bau, &p, l.u, super::betrieb::Gewerk::Bauhof, &mut raum),
        Zone::Fahrzeuge => {
            // (in the middle, where no hall's gate is: rows of lorries and trailers, a way between them)
            for _ in 0..7 {
                let Some(r) = raum.groesstes([9.0, 30.0], [18.0, 70.0]) else { break };
                raum.nimm(&r, 19.0);
                if r.b < 6.5 {
                    continue;
                }
                // (bays on the concrete, a mast with lamps at both ends)
                let n = (2.0 * r.a / 3.7) as i32;
                let (x, y) = (0.5 * 3.7 * n as f32, 4.6);
                bau.grund(vec![r.ort(-x, y), r.ort(x, y), r.ort(x, -y), r.ort(-x, -y)], Grund::Parkplatz);
                for s in [-1.0f32, 1.0] {
                    bau.klein(r.ort(s * (r.a + 1.5), 0.0), innen(r.u), Dingart::Lichtmast, 1);
                }
                for i in 0..n {
                    if bau.ja(0.72) {
                        let art = bau.einer(&[Dingart::Lieferwagen, Dingart::Lieferwagen, Dingart::Anhaenger, Dingart::Container]);
                        bau.ding(r.ort((i as f32 + 0.5 - 0.5 * n as f32) * 3.7, 0.0), innen(r.u), art);
                    }
                }
            }
        }
        Zone::Uebung => {
            let mut nr = 0;
            while let Some(r) = raum.groesstes([15.0, 26.0], [bau.z(20.0, 34.0), bau.z(40.0, 80.0)]) {
                raum.nimm(&r, 5.0);
                let v = innen(r.u);
                match nr % 5 {
                    0 => {
                        // (obstacles one after the other on two lanes of sand)
                        for s in [-0.45f32, 0.45] {
                            let y = s * r.b;
                            bau.grund(richtig(vec![r.ort(-r.a, y - 2.4), r.ort(r.a, y - 2.4), r.ort(r.a, y + 2.4), r.ort(-r.a, y + 2.4)]), Grund::Kies);
                            let mut x = -r.a + 4.0;
                            let mut i = 0;
                            while x < r.a - 3.0 {
                                match i % 5 {
                                    0 => bau.zaun(vec![r.ort(x, y - 1.8), r.ort(x, y + 1.8)], Zaunart::Bruchsteinmauer, 1.1),
                                    1 => { bau.ding(r.ort(x, y), r.u, Dingart::Holzstapel); }
                                    2 => { bau.ding(r.ort(x, y), r.u, Dingart::Klettergeruest); }
                                    3 => { bau.ding(r.ort(x, y), r.u, Dingart::Rohre); }
                                    _ => { bau.ding(r.ort(x, y), v, Dingart::Sandsaecke); }
                                }
                                x += 7.5;
                                i += 1;
                            }
                        }
                    }
                    1 => {
                        // (tables under trees)
                        for i in 0..6 {
                            let q = r.ort((i % 3) as f32 * 7.0 - 7.0, (i / 3) as f32 * 6.0 - 3.0);
                            bau.ding(q, r.u, Dingart::Picknicktisch);
                        }
                        bau.baeume_in(&r.ecken(), 90.0, 1);
                        bau.zaun(vec![r.ort(-r.a, -r.b), r.ort(r.a, -r.b), r.ort(r.a, 0.4 * r.b)], Zaunart::Hecke, 1.4);
                    }
                    2 => {
                        // (tents in rows, their guy ropes' paths between)
                        for i in 0..((2.0 * r.a) / 6.0) as i32 {
                            for s in [-0.5f32, 0.5] {
                                bau.ding(r.ort((i as f32 + 0.5) * 6.0 - r.a, s * r.b), v, Dingart::Zelt);
                            }
                        }
                        bau.grund(richtig(vec![r.ort(-r.a, -1.2), r.ort(r.a, -1.2), r.ort(r.a, 1.2), r.ort(-r.a, 1.2)]), Grund::Kies);
                    }
                    3 => {
                        // (goods under nets: crates, barrels, a wall of sacks before them)
                        for i in 0..5 {
                            let art = bau.einer(&[Dingart::Palettenstapel, Dingart::Fass, Dingart::Container, Dingart::Anhaenger]);
                            bau.ding(r.ort((i as f32 - 2.0) * 7.5, 0.0), r.u, art);
                            bau.ding(r.ort((i as f32 - 2.0) * 7.5, 0.7 * r.b), v, Dingart::Sandsaecke);
                        }
                    }
                    _ => bau.baeume_in(&r.ecken(), 120.0, 2),
                }
                nr += 1;
                if nr > 14 {
                    break;
                }
            }
        }
        Zone::Wohnen => {
            let mut nr = 0;
            while let Some(r) = raum.groesstes([6.0, 9.0], [bau.z(10.0, 18.0), bau.z(18.0, 34.0)]) {
                raum.nimm(&r, 1.0);
                nr += 1;
                if nr > 40 {
                    break;
                }
                let v = innen(r.u);
                let flach = Recht { b: r.b.min(4.0), ..r };
                match bau.wurf(8) {
                    0 | 1 => {
                        // (a path between hedges, benches)
                        bau.grund(richtig(vec![r.ort(-r.a, -0.9), r.ort(r.a, -0.9), r.ort(r.a, 0.9), r.ort(-r.a, 0.9)]), Grund::Pflaster);
                        bau.zaun(vec![r.ort(-r.a, -1.7), r.ort(r.a, -1.7)], Zaunart::Hecke, 0.9);
                        for s in [-0.5f32, 0.5] {
                            bau.ding(r.ort(s * r.a, 1.7), mal(v, -1.0), Dingart::Bank);
                            bau.irgendein_baum(r.ort(s * r.a * 1.6, 0.75 * r.b), 1);
                        }
                        bau.ding(r.ort(0.0, 1.5), mal(v, -1.0), Dingart::Laterne);
                    }
                    2 => super::viertel::parkplatz(&mut bau, r.ecken(), 0.62),
                    3 => {
                        bau.grund(eckig(r.m, r.u, 9.0, 6.0).to_vec(), Grund::Pflaster);
                        for s in [-1.0f32, 1.0] {
                            bau.ding(r.ort(s * 2.4, 0.0), r.u, Dingart::Picknicktisch);
                        }
                        bau.irgendein_baum(r.ort(-0.8 * r.a, 0.6 * r.b), 1);
                    }
                    4 => {
                        bau.grund(eckig(r.m, r.u, 7.0, 3.4).to_vec(), Grund::Pflaster);
                        bau.ding(r.ort(-1.8, 0.0), v, Dingart::Fahrraeder);
                        bau.ding(r.ort(2.0, 0.0), v, Dingart::Fahrraeder);
                    }
                    5 => {
                        // (bins behind a hedge)
                        let e = flach.ort(0.0, 0.0);
                        bau.grund(eckig(e, r.u, 5.4, 3.0).to_vec(), Grund::Pflaster);
                        for i in 0..3 {
                            bau.ding(hin(e, r.u, 1.7 * (i as f32 - 1.0)), v, Dingart::Muellcontainer);
                        }
                        let p = |x: f32, y: f32| hin(hin(e, r.u, x), v, y);
                        bau.zaun(vec![p(-2.9, 1.4), p(-2.9, -1.7), p(2.9, -1.7), p(2.9, 1.4)], Zaunart::Hecke, 1.5);
                    }
                    6 => {
                        bau.grund(eckig(r.m, r.u, 5.0, 2.4).to_vec(), Grund::Garten);
                        bau.ding(r.m, r.u, Dingart::Hochbeet);
                        bau.irgendein_baum(r.ort(0.7 * r.a, 0.0), 1);
                    }
                    _ => bau.baeume_in(&r.ecken(), 110.0, 1),
                }
            }
        }
    }
    let b = bau.b;
    for h in &b.haeuser {
        l.b.haus(h.art, h.wurf, b.teile(h));
    }
    l.b.flaechen.extend(b.flaechen);
    l.b.zaeune.extend(b.zaeune);
    l.b.dinge.extend(b.dinge);
    l.b.baeume.extend(b.baeume);
}

/// the siding: beside the region's own line, where that runs straightest, on the base's side of it -> where tanks come off the train, which way the track runs
/// there; the ring round the yard (in the base's frame)
/// `wege`: the roads to the gate, out of whose way it stays
fn verladen(l: &mut Bau, tor: P, wege: &[(Vec<P>, f32)]) -> Option<((P, P), Vec<P>)> {
    let linie = l.a.bahn.iter().max_by(|a, b| bogenmass(a).total_cmp(&bogenmass(b)))?.clone();
    let ganz = bogenmass(&linie);
    let frei = |q: P| { let (u, n) = (skalar(q, l.u), skalar(q, l.n)); u > LAGER[2] + 12.0 || u < LAGER[0] - 12.0 || n < LAGER[1] - 12.0 || n > LAGER[3] + 12.0 };
    let ziel = l.ort(tor.0 + 60.0, tor.1);
    // ---- where, on which side: straight enough for the platform, its yard outside the fence, not on a road that comes in
    let mut best: Option<(f32, f32, f32)> = None;
    let mut m = 78.0;
    while m < ganz - 58.0 {
        let (a, b, c) = (an_stelle(&linie, m - 46.0).0, an_stelle(&linie, m).0, an_stelle(&linie, m + 46.0).0);
        let r = einheit(minus(c, a));
        for s in [-1.0f32, 1.0] {
            let quer = (r.1 * s, -r.0 * s);
            // (the siding is straight: beside a bend it lies outside, where the line leads away from it)
            let innen = skalar(minus(mi(a, c, 0.5), b), quer);
            let krumm = if innen > 0.0 { innen } else { -0.16 * innen };
            let hof = [(-46.0f32, 8.0f32), (46.0, 8.0), (46.0, 62.0), (-46.0, 62.0), (0.0, 35.0)].map(|q| plus(hin(b, r, q.0), mal(quer, q.1)));
            let im_hof = |p: P| { let d = minus(p, b); let (x, y) = (skalar(d, r), skalar(d, quer)); x.abs() < 62.0 && y > -3.0 && y < 68.0 };
            let strasse = if wege.iter().any(|w| w.0.iter().any(|q| im_hof(l.ort(q.0, q.1)))) { 400.0 } else { 0.0 };
            if krumm > 0.7 || !hof.iter().all(|q| frei(*q)) || hof.iter().any(|q| (l.a.wasser)(q.0, q.1) < 6.0) {
                continue;
            }
            let wert = 40.0 * krumm + 0.12 * abstand(plus(b, mal(quer, 60.0)), ziel) + strasse;
            if best.is_none_or(|b| wert < b.0) {
                best = Some((wert, m, s));
            }
        }
        m += 8.0;
    }
    let (_, m, seite) = best?;
    let mitte = an_stelle(&linie, m).0;
    let laengs = einheit(minus(an_stelle(&linie, m + 46.0).0, an_stelle(&linie, m - 46.0).0));
    let quer = (laengs.1 * seite, -laengs.0 * seite);
    let auf = |s: f32, ab: f32| plus(hin(mitte, laengs, s), mal(quer, ab));
    // ---- the second track leaves the line at one end, or at both where there is room
    let (von, bis) = (-(m - 1.0).min(108.0), (ganz - m - 1.0).min(108.0));
    let ab = |s: f32| smooth(von, von + 58.0, s) * if bis > 105.0 { smooth(bis, bis - 58.0, s) } else { 1.0 };
    let n = ((bis - von) / 8.0) as i32;
    let gleis: Vec<P> = (0..=n).map(|i| { let s = von + (bis - von) * i as f32 / n as f32; mi(an_stelle(&linie, m + s).0, auf(s, ABSTAND), ab(s)) }).collect();
    l.b.gleise.push(gleis);
    let streifen = |s0: f32, s1: f32, a: f32, b: f32| -> Vec<P> { let k = 8; richtig((0..=k).map(|i| auf(s0 + (s1 - s0) * i as f32 / k as f32, a)).chain((0..=k).rev().map(|i| auf(s0 + (s1 - s0) * i as f32 / k as f32, b))).collect()) };
    l.b.flaechen.push(Flaeche { ecken: streifen(von.max(-80.0), bis.min(80.0), 2.4, ABSTAND + 1.6), art: Grund::Gleisschotter });
    l.b.flaechen.push(Flaeche { ecken: streifen(-52.0, 52.0, ABSTAND + 1.7, 60.0), art: Grund::Beton });
    // ---- the platform along it, its slopes at both ends; wagons, a hall, lamps
    let (a, b) = (auf(-31.0, ABSTAND), auf(31.0, ABSTAND));
    let r = einheit(minus(b, a));
    let (lang, breit) = (62.0, 8.0);
    let p = plus(mi(a, b, 0.5), mal(quer, 1.72 + 0.5 * breit));
    l.b.rampen.push(Rampe { x: p.0, z: p.1, hin: r, lang, breit, hoch: RAMPENHOCH, auf: [12.0, 12.0] });
    let mut ding = |q: P, h: P, art: Dingart, wurf: u16| l.b.dinge.push(Ding { x: q.0, z: q.1, hin: h, art, wurf });
    for i in 0..4 {
        ding(auf(-20.0 + 13.4 * i as f32, ABSTAND), r, Dingart::Flachwagen, i);
    }
    for i in 0..3 {
        ding(auf(-40.0 + 40.0 * i as f32, 30.0), quer, Dingart::Laterne, i);
    }
    if ganz - m < 105.0 {
        let e = an_stelle(&linie, ganz - 0.6);
        ding(e.0, e.1, Dingart::Prellbock, 0);
        ding(auf(bis, ABSTAND), r, Dingart::Prellbock, 1);
    }
    let q = auf(-30.0, 50.0);
    let halle = Trakt { x: q.0, z: q.1, hin: mal(quer, -1.0), breit: 34.0, tief: 14.0, ab: 0.0, geschosse: 1, hoch: 6.0, dach: Dachform::Sattel, dachhoch: 2.6, laengs: true, fassade: Fassade::Blech, farbe: 3, dachfarbe: 10, merkmale: merkmal::TORE };
    // (not on a road that had no other way but across the yard)
    let ecken = [(-1.0f32, -1.0f32), (0.0, -1.0), (1.0, -1.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (0.0, 0.0)];
    // (nor where the yard's own road begins: at 28, 59 lorries turn)
    for (s, ab) in [(-30.0f32, 50.0f32), (-6.0, 50.0), (-30.0, 34.0), (-6.0, 34.0)] {
        let q = auf(s, ab);
        let t = Trakt { x: q.0, z: q.1, ..halle };
        if ecken.iter().all(|e| { let c = t.ecke(e.0, e.1); let p = (skalar(c, l.u), skalar(c, l.n)); wege.iter().all(|w| an_linie(&w.0, p).0 > w.1 + 5.0) }) {
            l.haus(Hausart::Gueterhalle, &[t]);
            break;
        }
    }
    // ---- the way to the gate
    let innen = |q: P| (skalar(q, l.u), skalar(q, l.n));
    let vor_tor = (tor.0 + 62.0, tor.1);
    let mut punkte = vec![innen(auf(28.0, 59.0)), innen(auf(28.0, 84.0))];
    // (the gate lies beyond the rails: round the siding's end, not over its platform)
    let g = minus(l.ort(vor_tor.0, vor_tor.1), mitte);
    if skalar(g, quer) < 70.0 {
        let e = if skalar(g, laengs) < 0.0 { -1.0 } else { 1.0 };
        punkte.extend([(100.0, 80.0), (127.0, 28.0), (129.0, -22.0)].map(|q| innen(auf(e * q.0, q.1))));
    }
    let b = punkte[punkte.len() - 1];
    punkte.extend([((b.0 + vor_tor.0) * 0.5, b.1 + 0.62 * (vor_tor.1 - b.1)), vor_tor]);
    let weg = gleichmaessig(&punkte, 12.0);
    let mut weg = weg;
    glaetten(&mut weg, 5, false);
    let ring = [(-54.0, 3.0), (54.0, 3.0), (54.0, 63.0), (-54.0, 63.0)].map(|q| innen(auf(q.0, q.1))).to_vec();
    l.strasse(&weg, 3.4, Belag::Asphalt, Gassenart::Strasse);
    Some(((mi(auf(-4.0, ABSTAND), auf(4.0, ABSTAND), 0.5), r), ring))
}
