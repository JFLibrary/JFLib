//! What takes a block or more of its own: churches, schools, graveyards, sports, parks, castles and palaces, clinics, universities.

use super::bau::Bau;
use super::geo::*;
use super::haus::*;
use super::linien::Block;
use super::parzellen::{baufeld, Baufeld};
use super::boden::Boden;
use super::plan::{Marke, Plan};
use super::stadt::{innenpunkt, Baublock};
use super::strassen::*;
use super::viertel::{baumart, baumhoehe, in_polygon, parkplatz, riegel, Viertel};
use crate::noise::{floor_i, grad, smooth};
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

const TAU: f32 = core::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anlage {
    /// 0 .. 4: how it is built (haus::kirche)
    Kirche(u8),
    Kloster, Schule, Kindergarten, Friedhof, Sport, Stadion, Freibad, Park, Supermarkt, Kleingarten, Theater, Museum, Feuerwehr, Klaerwerk, Umspannwerk, Kraftwerk, Markthalle, Polizei, Klinik, Kaufhaus, Parkhaus, Gaertnerei,
    Hallenbad, Wasserwerk,
}

/// a block with its front: the middle of its best side, outwards from it, how long and deep it is there
pub struct Platz {
    pub f: Baufeld,
    pub o: P,
    pub h: P,
    pub u: P,
    pub lang: f32,
    pub tief: f32,
    pub m: P,
}

pub fn platz(b: &Block) -> Option<Platz> {
    let f = baufeld(b)?;
    let s = f.seiten.iter().max_by(|a, b| {
        let w = |s: &super::parzellen::Seite| if s.typ < KEINE { 1000.0 + s.lang - 14.0 * rang(s.typ) as f32 } else { s.lang };
        w(a).total_cmp(&w(b))
    })?;
    let u = einheit(minus(s.p[s.p.len() - 1], s.p[0]));
    let o = an_stelle(&s.p, 0.5 * s.lang).0;
    let h = aussen(u);
    let tief = strahl(&f.p, hin(o, h, -0.3), mal(h, -1.0), 900.0);
    let m = innenpunkt(&f.p);
    Some(Platz { o, h, u, lang: s.lang, tief, m, f })
}

/// moves a house so that its ground's middle lies at m
pub fn mittig(r: &mut Riss, m: P) {
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    let (u, v) = (r.u(), r.hin);
    for t in r.t.iter().filter(|t| t.ab < 0.1) {
        for e in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let q = t.ecke(e.0, e.1);
            let (x, y) = (skalar(q, u), skalar(q, v));
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
        }
    }
    let alt = plus(mal(u, 0.5 * (lo.0 + hi.0)), mal(v, 0.5 * (lo.1 + hi.1)));
    let d = minus(m, alt);
    for t in &mut r.t {
        (t.x, t.z) = (t.x + d.0, t.z + d.1);
    }
    r.o = plus(r.o, d);
}

/// the place in a ground that is farthest from its edge
pub fn mitte(p: &[P]) -> P {
    innenpunkt(p)
}

/// which of a box's four directions looks most to d
fn achse(k: &Kasten, d: P) -> P {
    let v = innen(k.u);
    [k.u, v, mal(k.u, -1.0), mal(v, -1.0)].into_iter().max_by(|a, b| skalar(*a, d).total_cmp(&skalar(*b, d))).unwrap_or(k.u)
}

pub fn weg_in(bau: &mut Bau, l: &[P], halb: f32, belag: Belag) {
    if l.len() > 1 {
        bau.b.gassen.push(Gasse::weg(l.to_vec(), halb, belag, Gassenart::Fussweg));
        bau.gassen_typ.push(FUSS);
    }
}

fn reihe_baeume(bau: &mut Bau, a: P, b: P, je: f32, art: Baumart, hoch: f32) {
    let n = (abstand(a, b) / je) as i32;
    for i in 0..=n {
        let h = hoch * bau.z(0.88, 1.1);
        bau.baum(mi(a, b, i as f32 / n.max(1) as f32), h, art);
    }
}

// ---- which block gets what

/// what a town needs, by its size
pub fn verteilen(bau: &mut Bau, plan: &Plan, bloecke: &mut [Baublock]) {
    use Anlage as A;
    use Viertel as V;
    let wohn: f32 = bloecke.iter().filter(|b| b.v != V::Fest).map(|b| inhalt(&b.b.p)).sum::<f32>() / 10_000.0;
    let gross = bau.c.gross;
    let c = bau.c;
    let nach_krieg = |v: V| matches!(v, V::Zeilen | V::Platten | V::Riegel | V::Eigen50 | V::Eigen70 | V::Eigen90 | V::Reihen | V::Hochhaus);
    let alt = |v: V| matches!(v, V::Gruenderzeit | V::Block | V::Arbeiter | V::Hoefe | V::Vorstadt | V::Kolonie | V::Eigen20 | V::Gartenstadt | V::Villen);
    let kern = bloecke.iter().filter(|b| b.v == V::Altstadt).map(|b| inhalt(&b.b.p)).sum::<f32>() / 10_000.0;
    let ja = |x: bool, w: f32| if x { w } else { 0.0 };
    let baustil = if matches!(c.g.map(|g| g.farben.alt[0].0), Some(Fassade::Putz)) { 3u8 } else { 1 };
    type Wo<'w> = &'w dyn Fn(V) -> f32;
    let gruen: Wo = &|v| if v == V::Gruen { 1.4 } else { ja(nach_krieg(v), 0.5) };
    let wuensche: [(A, f32, (f32, f32), f32, Wo); 29] = [
        (A::Kirche(if gross { 2 } else { baustil }), if kern > 0.0 { 1.0 } else { 0.0 }, (0.14, 0.75), 60.0, &|v| ja(v == V::Altstadt, 1.0)),
        (A::Kirche(baustil), kern / 13.0 - 1.0, (0.1, 0.6), 150.0, &|v| ja(v == V::Altstadt, 1.0)),
        (A::Kloster, if kern > 9.0 { kern / 30.0 } else { 0.0 }, (0.25, 0.9), 150.0, &|v| ja(v == V::Altstadt, 1.0)),
        (A::Friedhof, (wohn / 150.0).max(0.9), (0.6, 5.0), 500.0, &|v| if v == V::Gruen { 1.5 } else { ja(alt(v) || nach_krieg(v), 0.7) }),
        (A::Sport, (wohn / 110.0).max(0.9), (0.9, 5.0), 450.0, gruen),
        (A::Stadion, ja(gross, 1.0), (2.0, 7.0), 900.0, gruen),
        (A::Freibad, (wohn / 420.0).max(0.6), (0.8, 4.0), 900.0, gruen),
        (A::Klaerwerk, ja(wohn > 40.0, 1.0), if gross { (1.5, 8.0) } else { (0.5, 2.6) }, 900.0, &|v| ja(matches!(v, V::Industrie | V::Gewerbe | V::Gruen), 1.0)),
        (A::Umspannwerk, wohn / 500.0 + 0.4, (0.36, 1.9), 900.0, &|v| ja(matches!(v, V::Industrie | V::Gewerbe | V::Gruen), 1.0)),
        (A::Wasserwerk, if gross { 1.0 } else { 0.55 }, (0.45, 2.6), 900.0, &|v| if v == V::Gruen { 1.0 } else { ja(v == V::Gewerbe, 0.4) }),
        (A::Hallenbad, ja(gross, 0.6) + (wohn / 700.0).min(1.4), (0.32, 1.3), 900.0, &|v| if v == V::Gruen { 0.5 } else { ja(nach_krieg(v), 1.0) + ja(v == V::Vorstadt, 0.4) }),
        (A::Kraftwerk, ja(gross, 1.0 + ja(c.werke > 0.7, 1.0)), (2.5, 14.0), 900.0, &|v| ja(matches!(v, V::Industrie | V::Hafen), 1.0)),
        (A::Klinik, ja(!gross, 0.4), (0.8, 4.0), 600.0, &|v| ja(alt(v) || nach_krieg(v), 0.8)),
        (A::Theater, ja(gross, 0.6) + wohn / 700.0, (0.25, 1.1), 300.0, &|v| if matches!(v, V::Gruenderzeit | V::Block) { 1.0 } else { ja(matches!(v, V::Altstadt | V::Vorstadt | V::City), 0.6) }),
        (A::Museum, wohn / 600.0, (0.25, 1.1), 300.0, &|v| ja(matches!(v, V::Gruenderzeit | V::Block | V::City | V::Altstadt), 1.0)),
        (A::Markthalle, ja(gross, 1.0), (0.3, 1.0), 300.0, &|v| ja(matches!(v, V::Gruenderzeit | V::Block | V::City | V::Altstadt), 1.0)),
        (A::Kaufhaus, ja(gross, 2.0) + ja(!gross && c.handel > 0.5, 0.5), (0.16, 0.95), 120.0, &|v| if matches!(v, V::Altstadt | V::City) { 1.0 } else { ja(matches!(v, V::Gruenderzeit | V::Block), 0.5) }),
        (A::Parkhaus, ja(gross, 2.0), (0.16, 0.85), 250.0, &|v| ja(matches!(v, V::Gruenderzeit | V::Block | V::City | V::Altstadt), 0.8)),
        (A::Gaertnerei, 0.4 + wohn / 600.0, (0.4, 2.6), 500.0, gruen),
        (A::Schule, (wohn / 62.0).max(1.0), (0.5, 2.4), 300.0, &|v| if v == V::Altstadt { 0.25 } else { ja(alt(v) || nach_krieg(v), 1.0) }),
        (A::Kirche(2), wohn / 260.0, (0.3, 1.3), 420.0, &|v| ja(matches!(v, V::Gruenderzeit | V::Block), 1.0)),
        (A::Kirche(4), wohn / 150.0, (0.35, 1.6), 420.0, &|v| ja(nach_krieg(v), 1.0)),
        (A::Kirche(0), wohn / 300.0, (0.25, 1.2), 420.0, &|v| ja(matches!(v, V::Eigen20 | V::Kolonie | V::Vorstadt | V::Arbeiter | V::Dorfkern), 1.0)),
        (A::Park, wohn / 70.0, (0.3, 2.2), 260.0, &|v| if v == V::Gruen { 0.8 } else { ja(alt(v), 0.9) + ja(nach_krieg(v), 0.5) }),
        (A::Supermarkt, wohn / 75.0 + 0.5, (0.45, 1.8), 380.0, &|v| if v == V::Gewerbe { 0.7 } else { ja(nach_krieg(v), 1.0) }),
        (A::Feuerwehr, (wohn / 300.0).max(0.9), (0.3, 1.2), 600.0, &|v| ja(alt(v) || nach_krieg(v) || v == V::Gewerbe, 0.8)),
        (A::Polizei, wohn / 300.0, (0.25, 1.0), 600.0, &|v| ja(alt(v), 0.8)),
        (A::Kindergarten, wohn / 85.0, (0.3, 0.95), 300.0, &|v| ja(nach_krieg(v) || matches!(v, V::Gartenstadt | V::Kolonie), 0.9)),
        (A::Kleingarten, (wohn / 95.0).max(0.8), (0.7, 6.0), 250.0, gruen),
    ];
    let markt = plan.marken.iter().find(|m| m.1 == Marke::Markt).map_or((0.0, 0.0), |m| schwerpunkt(&m.0));
    let daten: Vec<(f32, P, Kasten, f32)> = bloecke.iter().map(|b| { let a = inhalt(&b.b.p); let k = kasten(&b.b.p); (a / 10_000.0, innenpunkt(&b.b.p), k, a / (k.lang * k.kurz).max(1.0)) }).collect();
    // (how much the ground falls over the middle of each: a pool, a basin, a pitch wants level ground)
    let hoehe = bau.a.hoehe;
    let steigt: Vec<f32> = daten.iter().map(|(_, m, k, _)| {
        let r = 0.3 * k.kurz;
        let y = (0..8).map(|i| hin(*m, richtung(i as f32 * TAU / 8.0), r)).map(|q| hoehe(q.0, q.1)).fold((f32::MAX, f32::MIN), |s, y| (s.0.min(y), s.1.max(y)));
        (y.1 - y.0) / (2.0 * r).max(1.0)
    }).collect();
    let wohnt: Vec<bool> = bloecke.iter().map(|b| !matches!(b.v, V::Fest | V::Gruen | V::Industrie | V::Gewerbe | V::Hafen | V::Wald | V::Offen | V::Stadtpark)).collect();
    for (was, zahl, (von, bis), weit, wo) in wuensche {
        // (a small town's grounds are smaller)
        let bis = if gross { bis } else { von + 0.42 * (bis - von) };
        let zahl = zahl.max(0.0);
        let zahl = zahl as u32 + u32::from(bau.ja(zahl - zahl as u32 as f32));
        let mut da: Vec<P> = Vec::new();
        for _ in 0..zahl {
            let mut best = (0.12f32, usize::MAX);
            for (i, b) in bloecke.iter().enumerate() {
                if b.v == V::Fest || b.anlage.is_some() {
                    continue;
                }
                let g = wo(b.v);
                let (ha, m, k, voll) = daten[i];
                if g <= 0.0 || ha < von || ha > bis || voll < 0.55 || k.kurz < 24.0 {
                    continue;
                }
                let selbst = da.iter().map(|q| abstand(*q, m)).fold(1.0e4f32, f32::min);
                if selbst < weit {
                    continue;
                }
                let mut w = g * (0.6 + 0.4 * voll) * (1.0 - 0.45 * (ha / (0.5 * (von + bis)) - 1.0).abs().min(1.0)) * (0.7 + 0.3 * (selbst / (3.0 * weit)).min(1.0));
                // (the first church by the market)
                if matches!(was, A::Kirche(_)) && b.v == V::Altstadt && weit < 100.0 {
                    w *= 1.6 / (1.0 + abstand(m, markt) / 60.0);
                }
                if matches!(was, A::Klaerwerk) {
                    // (at the edge, by the water, no house within its smell where there is another place)
                    let d = laenge(m) / plan.r;
                    let haus = (0..daten.len()).filter(|k| wohnt[*k]).map(|k| abstand(daten[k].1, m) - 0.5 * daten[k].2.kurz).fold(400.0f32, f32::min) - 0.5 * k.kurz;
                    w *= 1.0 / (1.0 + bau.boden.wasser(m).max(0.0) / 300.0) * if d < 0.45 { 0.02 } else { 0.1 + 1.4 * d * d } * (0.15 + 0.85 * smooth(0.0, 90.0, haus));
                }
                if matches!(was, A::Klaerwerk | A::Freibad | A::Umspannwerk | A::Stadion | A::Sport | A::Wasserwerk) {
                    let s = steigt[i] / 0.022;
                    w *= 1.0 / (1.0 + s * s);
                }
                if matches!(was, A::Umspannwerk) && k.kurz < 38.0 {
                    continue;
                }
                if matches!(was, A::Sport | A::Stadion | A::Freibad | A::Friedhof | A::Kleingarten) {
                    w *= 0.4 + laenge(m) / plan.r;
                }
                w += 0.12 * bau.rng.next_f32();
                if w > best.0 {
                    best = (w, i);
                }
            }
            if best.1 == usize::MAX {
                break;
            }
            if matches!(was, A::Freibad) && steigt[best.1] > 0.05 {
                break;
            }
            bloecke[best.1].anlage = Some(was);
            da.push(daten[best.1].1);
        }
    }
}

// ---- churches, cloisters

fn kirchplatz(bau: &mut Bau, b: &Block, art: u8) {
    let Some(p) = platz(b) else { return };
    let k = kasten(&p.f.p);
    let c = bau.c;
    let gruen = bau.ja(if art == 4 || art == 0 { 0.8 } else { 0.5 });
    bau.grund(p.f.p.clone(), if gruen { Grund::Rasen } else { Grund::Pflaster });
    let westen = achse(&k, einheit((-1.0, bau.z(-0.3, 0.3))));
    let reihe = bau.neue_reihe();
    let mut gross = if c.gross { 1.2 } else { 1.0 };
    let samen = bau.rng.next_u64();
    let mut da = false;
    for _ in 0..9 {
        let mut x = kirche(&c, &mut crate::rng::Rng::new(samen), p.m, westen, gross, art);
        for v in [(0.0, 0.0), (6.0, 0.0), (-6.0, 0.0), (0.0, 6.0), (0.0, -6.0)] {
            mittig(&mut x, hin(hin(p.m, k.u, v.0), innen(k.u), v.1));
            if bau.stelle(&p.f.p, Hausart::Kirche, &x, reihe, 1.0, 1.5) {
                da = true;
                break;
            }
        }
        if da {
            // (before the doors)
            let q = eckig(x.ort(0.0, -7.0), x.u(), 20.0 * gross, 13.0);
            if gruen && q.iter().all(|e| drin(&p.f.p, *e)) {
                bau.grund(q.to_vec(), Grund::Pflaster);
            }
            break;
        }
        gross *= 0.87;
    }
    // ---- the old churchyard, the parsonage, trees round it
    if da {
        let x = siedlung(&c, &mut bau.rng, 2);
        for v in [(0.36, 0.36), (-0.36, 0.36), (0.36, -0.36), (-0.36, -0.36)] {
            let m = hin(hin(k.m, k.u, v.0 * k.lang), innen(k.u), v.1 * k.kurz);
            let mut h = Riss::neu(m, achse(&k, minus(m, p.m)), x);
            h.fluegel((-6.0, 6.0), (0.0, 9.5), 2).merkmale |= merkmal::TUER;
            mittig(&mut h, m);
            if bau.stelle(&p.f.p, Hausart::Wohnhaus, &h, 0, 1.0, 4.0) {
                break;
            }
        }
        if gruen && art < 4 && bau.ja(0.4) {
            for _ in 0..26 {
                let q = hin(hin(k.m, k.u, bau.z(-0.45, 0.45) * k.lang), innen(k.u), bau.z(-0.45, 0.45) * k.kurz);
                if drin(&p.f.p, q) && rand_abstand(&p.f.p, q) > 2.0 {
                    bau.ding(q, mal(westen, -1.0), Dingart::Grabstein);
                }
            }
        }
    }
    let linde = bau.einer(&[Baumart::Linde, Baumart::Kastanie, Baumart::Linde, Baumart::Ahorn]);
    if let Some(q) = gleich_einruecken(&p.f.p, 3.2) {
        for l in zu_linien(&q) {
            if bau.ja(0.7) {
                reihe_baeume(bau, l.0, l.1, 9.0, linde, 13.0);
            }
        }
    }
    if bau.ja(0.5) {
        let q = hin(p.o, p.h, -2.0);
        bau.ding(q, p.h, Dingart::Bank);
    }
    // ---- on paving a square like others, on grass what a parish needs
    if !gruen {
        super::vorplatz::ausstatten(bau, &p.f.p, k.u, true);
    } else if art == 4 || art == 0 {
        gruenflaeche(bau, &p.f.p, k.u, 3.0);
    }
}

fn zu_linien(p: &[P]) -> Vec<(P, P)> {
    (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).collect()
}

fn kloster(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    let k = kasten(&p.f.p);
    bau.grund(p.f.p.clone(), Grund::Garten);
    let c = bau.c;
    let westen = achse(&k, (-1.0, 0.05));
    let reihe = bau.neue_reihe();
    let kl = Kleid { dach: Dachform::Sattel, hoch: 3.8, merkmale: 0, ..alt(&c, &mut bau.rng) };
    for g in [1.0f32, 0.85, 0.72, 0.6] {
        // (the church on the north side of a square walk, wings round it)
        let mut x = Riss::neu(p.m, westen, kl);
        let (a, w) = (15.0 * g, 8.5 * g);
        // (u runs along innen of ...: the church on the side that is north)
        let s = if x.u().1 < 0.0 { 1.0f32 } else { -1.0 };
        let q = |a: f32, b: f32| if s * a < s * b { (s * a, s * b) } else { (s * b, s * a) };
        let (n0, n1) = q(a, a + 11.0 * g);
        let t = x.mit((n0.min(n1), n0.max(n1)), (-4.0, 2.0 * a + 2.0 * w), 1, false);
        t.hoch = 11.0 * g;
        t.merkmale = merkmal::TUER | merkmal::KREUZ;
        for (u0, u1, d0, d1, quer) in [(-a - w, a, 0.0, w, true), (-a - w, a, w + 2.0 * a, 2.0 * w + 2.0 * a, true), (-a - w, -a, w - 0.2, w + 2.0 * a + 0.2, false)] {
            let (x0, x1) = (s * u0, s * u1);
            let t = x.mit((x0.min(x1), x0.max(x1)), (d0, d1), 2, quer);
            t.merkmale = merkmal::ARKADE;
        }
        mittig(&mut x, p.m);
        if bau.stelle(&p.f.p, Hausart::Kloster, &x, reihe, 1.0, 1.5) {
            let m = x.ort(0.0, w + a);
            bau.grund(eckig(m, x.u(), 1.5 * a, 1.5 * a).to_vec(), Grund::Rasen);
            bau.ding(m, westen, Dingart::Brunnen);
            break;
        }
    }
    // ---- its gardens: beds, an orchard, a lawn, each by itself
    let mut raum = super::hofraum::Raum::neu(bau, &p.f.p, k.u, 2.2, 2.4, 1.0);
    for i in 0..9 {
        let Some(r) = raum.groesstes([7.0, 9.0], [13.0, 21.0]) else { break };
        raum.nimm(&r, 1.6);
        match i % 3 {
            0 => bau.grund(r.ecken(), Grund::Nutzgarten),
            1 => super::hofraum::obstgarten(bau, &r),
            _ => bau.grund(r.ecken(), Grund::Rasen),
        }
    }
    bau.zaun(super::plan::zu(&p.f.p), Zaunart::Bruchsteinmauer, 2.4);
    bau.baeume_in(&p.f.p, 40.0, 0);
}

// ---- schools, the dead, sports

fn schule(bau: &mut Bau, b: &Block, neu: bool) {
    let Some(p) = platz(b) else { return };
    bau.grund(p.f.p.clone(), Grund::Rasen);
    let c = bau.c;
    let reihe = bau.neue_reihe();
    let mut k = if neu { siedlung(&c, &mut bau.rng, 7) } else { gruenderzeit(&c, &mut bau.rng) };
    if neu {
        k.dach = Dachform::Flach;
        k.hoch = 3.3;
        k.merkmale = 0;
    }
    let g = if neu { 1 + bau.wurf(3) as u8 } else { 3 };
    let form = bau.wurf(4);
    for f in [1.0f32, 0.82, 0.66, 0.5] {
        let l = (0.66 * p.lang).clamp(26.0, 74.0) * f;
        let (w, t) = (12.0, (0.5 * p.tief).clamp(18.0, 52.0) * f);
        let mut x = Riss::neu(hin(p.o, p.h, -bau.z(5.0, 11.0)), p.h, k);
        x.fluegel((-0.5 * l, 0.5 * l), (0.0, w), g).merkmale |= merkmal::TUER | if neu { 0 } else { merkmal::UHR };
        if form != 1 {
            x.seite((-0.5 * l, -0.5 * l + w), (w - 0.2, t), g, true);
        }
        if form == 2 {
            x.seite((0.5 * l - w, 0.5 * l), (w - 0.2, t), g, false);
        }
        if form == 3 {
            x.seite((-0.5 * w, 0.5 * w), (w - 0.2, t), g, true);
        }
        if bau.stelle(&p.f.p, Hausart::Schule, &x, reihe, 3.0, 2.0) {
            let hof = eckig(x.ort(0.1 * l, w + 13.0), p.u, 0.62 * l, 22.0);
            if hof.iter().all(|q| drin(&p.f.p, *q)) {
                bau.grund(hof.to_vec(), Grund::Asphalt);
                // ---- break: trees with a bench round them, tables, a frame to climb, bicycles by the wall
                let m = mi(hof[0], hof[2], 0.5);
                let v = innen(p.u);
                let (l, t) = (0.62 * l, 22.0);
                bau.grund(eckig(hin(m, v, 0.5 * t - 4.4), p.u, 0.86 * l, 8.0).to_vec(), Grund::Verbund);
                let n = (l / 9.5) as i32;
                for i in 0..n {
                    let q = hin(m, p.u, (i as f32 + 0.5 - 0.5 * n as f32) * 9.5);
                    let e = hin(q, v, if i % 2 == 0 { 3.0 } else { -4.0 });
                    bau.grund(eckig(e, p.u, 2.2, 2.2).to_vec(), Grund::Garten);
                    let h = bau.z(8.0, 12.0);
                    bau.baum(e, h, Baumart::Linde);
                    bau.ding(hin(e, p.u, 1.9), p.u, Dingart::Bank);
                    let a = [Dingart::Tischtennis, Dingart::Klettergeruest, Dingart::Picknicktisch, Dingart::Fahrraeder][(i as usize + bau.wurf(2) as usize) % 4];
                    bau.ding(hin(hin(q, v, if i % 2 == 0 { -4.5 } else { 5.0 }), p.u, 2.0), p.u, a);
                }
            }
            break;
        }
    }
    // ---- the gymnasium, the field
    let v = mal(p.h, -1.0);
    let hk = Kleid { dach: Dachform::Flach, hoch: 7.0, fassade: Fassade::Klinker, merkmale: 0, ..k };
    'halle: for d in [0.6f32, 0.72, 0.45, 0.82] {
        for s in [0.3f32, -0.3, 0.0, 0.42, -0.42] {
            let mut x = Riss::neu(hin(hin(p.o, v, d * p.tief), p.u, s * p.lang), p.h, hk);
            x.fluegel((-14.0, 14.0), (0.0, 16.0), 1).merkmale = merkmal::TUER;
            if bau.stelle(&p.f.p, Hausart::Sporthalle, &x, 0, 2.0, 5.0) {
                break 'halle;
            }
        }
    }
    spielfeld(bau, &p.f.p, 60.0, 40.0, Grund::Sportplatz);
    gruenflaeche(bau, &p.f.p, p.u, 2.4);
    bau.baeume_in(&p.f.p, 36.0, 1);
    bau.zaun(super::plan::zu(&p.f.p), Zaunart::Maschen, 1.6);
}

/// a field for games where nothing stands: smaller until it fits
pub fn spielfeld(bau: &mut Bau, p: &[P], lang: f32, breit: f32, art: Grund) -> Option<(P, P)> {
    let k = kasten(p);
    for f in [1.0f32, 0.85, 0.7, 0.55] {
        for u in [k.u, innen(k.u)] {
            for i in [0i32, 1, -1, 2, -2, 3, -3] {
                for j in [0i32, 1, -1, 2, -2] {
                    let m = hin(hin(k.m, k.u, i as f32 * 0.12 * k.lang), innen(k.u), j as f32 * 0.15 * k.kurz);
                    let e = eckig(m, u, f * lang, f * breit);
                    if e.iter().all(|q| drin(p, *q)) && bau.platz(&super::bau::Kiste { m, u, a: 0.5 * f * lang, b: 0.5 * f * breit, reihe: 0 }, 1.5, 3.0) {
                        bau.grund(e.to_vec(), art);
                        // (nothing is put on it later)
                        bau.belegen(super::bau::Kiste { m, u, a: 0.5 * f * lang, b: 0.5 * f * breit, reihe: 0 });
                        return Some((m, u));
                    }
                }
            }
        }
    }
    None
}

fn friedhof(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    let k = kasten(&p.f.p);
    let v = innen(k.u);
    bau.grund(p.f.p.clone(), Grund::Friedhof);
    let c = bau.c;
    // ---- two avenues that cross, lesser paths beside them
    let art = bau.einer(&[Baumart::Linde, Baumart::Eibe, Baumart::Birke, Baumart::Kastanie]);
    let quer = |s: f32, laengs: bool| {
        let (r, o) = if laengs { (k.u, hin(k.m, v, s)) } else { (v, hin(k.m, k.u, s)) };
        super::plan::teile_wo(&[hin(o, r, -0.5 * k.lang), hin(o, r, 0.5 * k.lang)], 4.0, &|q| drin(&p.f.p, q))
    };
    let kap = p.m;
    let mut x = kirche(&c, &mut bau.rng, kap, p.h, 0.62, 0);
    x.t.truncate(1);
    mittig(&mut x, kap);
    bau.stelle(&p.f.p, Hausart::Kapelle, &x, 0, 1.0, 1.0);
    for (s, l) in [(0.0f32, true), (0.0, false)] {
        for t in quer(s, l) {
            let t = [t[0], t[t.len() - 1]];
            weg_in(bau, &t, 1.8, Belag::Kies);
            let n = innen(einheit(minus(t[1], t[0])));
            reihe_baeume(bau, hin(t[0], n, 3.0), hin(t[1], n, 3.0), 10.0, art, 11.0);
            reihe_baeume(bau, hin(t[0], n, -3.0), hin(t[1], n, -3.0), 10.0, art, 11.0);
        }
    }
    let n = ((k.lang / 34.0) as i32).max(1);
    for i in -n..=n {
        if i != 0 {
            for t in quer(i as f32 * 17.0, false) {
                weg_in(bau, &[t[0], t[t.len() - 1]], 0.8, Belag::Kies);
            }
        }
    }
    // ---- the stones in rows
    let mut zahl = 0;
    let mut zeile = 0;
    let mut y = -0.5 * k.kurz + 5.0;
    while y < 0.5 * k.kurz - 4.0 && zahl < 1100 {
        let mut z = -0.5 * k.lang + 3.0;
        while z < 0.5 * k.lang - 3.0 {
            let q = hin(hin(k.m, k.u, z), v, y);
            if y.abs() > 4.5 && z.abs() > 4.5 && (z - 8.5 * floor_i(z / 8.5 + 0.5) as f32).abs() > 1.15 && bau.ja(0.86) && drin(&p.f.p, q) && rand_abstand(&p.f.p, q) > 3.0 && !bau.im_haus(q, 1.4) && { let w = if bau.ja(0.24) { 1 } else { [0u16, 2, 3, 0, 5][bau.wurf(5) as usize] }; bau.klein(q, if zeile % 2 == 0 { v } else { mal(v, -1.0) }, Dingart::Grab, w) } {
                zahl += 1;
            }
            z += 2.5;
        }
        // (back to back by twos, then a path)
        y += if zeile % 2 == 0 { 2.3 } else { 4.4 };
        zeile += 1;
    }
    // ---- hedges between the quarters of it, along the lesser paths, open where the avenues cross them; a bench at every other
    for i in -n..n {
        for (nr, t) in super::plan::teile_wo(&[hin(hin(k.m, k.u, (i as f32 + 0.5) * 17.0), v, -0.5 * k.kurz), hin(hin(k.m, k.u, (i as f32 + 0.5) * 17.0), v, 0.5 * k.kurz)], 1.0, &|q| drin(&p.f.p, q) && rand_abstand(&p.f.p, q) > 3.0 && skalar(minus(q, k.m), v).abs() > 5.0 && !bau.im_haus(q, 2.0)).into_iter().enumerate() {
            if bogenmass(&t) > 6.0 {
                let e = t[t.len() - 1];
                if nr == 0 && i % 2 == 0 {
                    bau.ding(hin(e, k.u, 1.6), k.u, Dingart::Bank);
                }
                bau.zaun(vec![t[0], e], Zaunart::Hecke, 0.9);
            }
        }
    }
    bau.baeume_in(&p.f.p, 24.0, 2);
    bau.zaun(super::plan::zu(&p.f.p), if bau.c.gross { Zaunart::Mauer } else { Zaunart::Hecke }, 1.7);
}

fn vereinsheim(bau: &mut Bau, p: &Platz) {
    let k = Kleid { fassade: Fassade::Putz, farbe: 3, dach: Dachform::Sattel, dachfarbe: 9, hoch: 3.0, steil: 0.45, merkmale: merkmal::TUER };
    for s in [0.3f32, -0.3, 0.0, 0.45, -0.45] {
        let mut x = Riss::neu(hin(hin(p.o, p.h, -4.0), p.u, s * p.lang), p.h, k);
        x.fluegel((-11.0, 11.0), (0.0, 9.0), 1);
        if bau.stelle(&p.f.p, Hausart::Gasthof, &x, 0, 2.0, 2.0) {
            return;
        }
    }
}

pub fn sport(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    bau.grund(p.f.p.clone(), Grund::Wiese);
    let feld = spielfeld(bau, &p.f.p, 104.0, 68.0, Grund::Sportplatz);
    if let Some((m, u)) = feld {
        for s in [-1.0f32, 1.0] {
            let v = innen(u);
            for q in [-1.0f32, 1.0] {
                bau.klein(hin(hin(m, u, s * 34.0), v, q * 37.0), mal(v, -q), Dingart::Lichtmast, 1);
            }
            bau.klein(hin(hin(m, v, 36.4), u, s * 13.0), mal(v, -1.0), Dingart::Trainerbank, 0);
        }
        bau.klein(hin(m, innen(u), -37.6), innen(u), Dingart::Spielstand, 0);
    }
    vereinsheim(bau, &p);
    if bau.ja(0.7) {
        spielfeld(bau, &p.f.p, 74.0, 36.0, Grund::Tennisplatz);
    }
    spielfeld(bau, &p.f.p, 100.0, 64.0, Grund::Sportplatz);
    let u = p.u;
    let q = eckig(hin(hin(p.o, p.h, -11.0), u, 0.2 * p.lang), u, 40.0, 15.0);
    if q.iter().all(|e| drin(&p.f.p, *e)) && !bau.im_haus(mi(q[0], q[2], 0.5), 9.0) {
        parkplatz(bau, q.to_vec(), 0.3);
    }
    if let Some(q) = gleich_einruecken(&p.f.p, 3.5) {
        let art = bau.einer(&[Baumart::Pappel, Baumart::Ahorn, Baumart::Linde, Baumart::Birke]);
        for l in zu_linien(&q) {
            reihe_baeume(bau, l.0, l.1, 11.0, art, 15.0);
        }
    }
}

fn stadion(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    let k = kasten(&p.f.p);
    let c = bau.c;
    bau.grund(p.f.p.clone(), Grund::Rasen);
    for f in [1.0f32, 0.85, 0.7] {
        let (l, br) = (150.0 * f, 104.0 * f);
        let kl = Kleid { fassade: Fassade::Beton, farbe: 2, dach: Dachform::Pult, dachfarbe: 12, hoch: 9.0, steil: 0.3, merkmale: merkmal::FENSTERLOS };
        let mut x = Riss::neu(p.m, innen(k.u), kl);
        // (every stand looks at the pitch: the one at the street with its back to it)
        let q = x.fluegel((-0.5 * l, 0.5 * l), (0.0, 15.0), 1);
        q.hin = mal(q.hin, -1.0);
        x.fluegel((-0.5 * l, 0.5 * l), (br - 15.0, br), 1);
        x.seite((-0.5 * l - 14.0, -0.5 * l + 0.2), (8.0, br - 8.0), 1, true);
        x.seite((0.5 * l - 0.2, 0.5 * l + 14.0), (8.0, br - 8.0), 1, false);
        mittig(&mut x, p.m);
        let reihe = bau.neue_reihe();
        if bau.stelle(&p.f.p, Hausart::Stadion, &x, reihe, 3.0, 3.0) {
            let m = x.ort(0.0, 0.5 * br);
            // (paving round the stands, a walk to the street)
            for g in [11.0f32, 7.0, 4.0] {
                let e = eckig(m, k.u, l + 28.0 + 2.0 * g, br + 2.0 * g);
                if e.iter().all(|q| drin(&p.f.p, *q)) {
                    bau.grund(e.to_vec(), Grund::Verbund);
                    break;
                }
            }
            weg_in(bau, &[p.o, mi(p.o, m, 0.4)], 4.0, Belag::Platten);
            bau.grund(eckig(m, k.u, l - 8.0, br - 32.0).to_vec(), Grund::Sportplatz);
            for s in [-1.0f32, 1.0] {
                bau.klein(hin(hin(m, innen(k.u), 0.5 * br - 17.4), k.u, 16.0 * s), aussen(k.u), Dingart::Trainerbank, 0);
                for q in [-1.0f32, 1.0] {
                    bau.klein(hin(hin(m, k.u, s * (0.5 * l - 6.0)), innen(k.u), q * (0.5 * br - 18.0)), k.u, Dingart::Lichtmast, 0);
                }
            }
            break;
        }
    }
    let _ = c;
    // ---- the cars of those who come: as many rows as there is room for, asphalt under them and no farther
    let mut raum = super::hofraum::Raum::neu(bau, &p.f.p, k.u, 2.0, 13.0, 2.0);
    for _ in 0..4 {
        let Some(r) = raum.groesstes([16.4, 26.0], [35.0, 86.0]) else { break };
        raum.nimm(&r, 5.0);
        bau.grund(r.ecken(), Grund::Asphalt);
        super::parken::auf(bau, &r.ecken(), 0.22, super::parken::Wozu::Oeffentlich);
    }
    gruenflaeche(bau, &p.f.p, p.u, 5.0);
    bau.baeume_in(&p.f.p, 18.0, 1);
}

// ---- green

/// a park: winding paths from its corners to its middle, water, trees in groups
pub fn park(bau: &mut Bau, p: &[P], streng: bool) {
    let k = kasten(p);
    let v = innen(k.u);
    let ha = inhalt(p) / 10_000.0;
    bau.grund(p.to_vec(), Grund::Park);
    let m = innenpunkt(p);
    let salz = bau.rng.next_u64() as u32;
    // ---- water, or a round place with something on it
    let teich = ha > 0.9 && bau.ja(if streng || bau.c.typ == Ortstyp::Kurort { 0.3 } else { 0.7 });
    let r = if teich { (0.16 * k.kurz * bau.z(0.8, 1.4)).clamp(8.0, 70.0) } else { (0.06 * k.kurz).clamp(4.0, 11.0) };
    let form = |w: f32, r: f32| { let d = richtung(w); hin(hin(m, k.u, d.0 * r * 1.35), v, d.1 * r * (1.0 + 0.3 * grad(1.3 * d.0 + 2.0, 1.3 * d.1, salz))) };
    let ring: Vec<P> = (0..18).map(|i| form(i as f32 * TAU / 18.0, r)).collect();
    // (without one the paths meet where it would have been)
    let rund = ring.iter().chain([&m]).all(|q| drin(p, *q) && bau.boden.wasser(*q) > TIEF);
    if rund {
        bau.grund(ring.clone(), if teich { Grund::Teich } else { Grund::Kies });
        if teich {
            // (round as it is: the corners of one box would cut the path about it into pieces)
            for (a, b) in [(0.90f32, 0.36f32), (0.68, 0.68), (0.36, 0.90)] {
                bau.belegen(super::bau::Kiste { m, u: k.u, a: 1.35 * r * a, b: r * b, reihe: 0 });
            }
            let w: Vec<P> = (0..=24).map(|i| form(i as f32 * TAU / 24.0, r + 5.0)).collect();
            for t in super::plan::teile_wo(&w, 3.0, &an_land(bau.boden, &w)) {
                weg_in(bau, &t, 1.2, Belag::Kies);
            }
        } else {
            // (no playground is laid over it)
            bau.belegen(super::bau::Kiste { m, u: k.u, a: 0.7 * r, b: 0.5 * r, reihe: 0 });
            let a = bau.einer(&[Dingart::Denkmal, Dingart::Brunnen, Dingart::Denkmal]);
            bau.ding(m, k.u, a);
        }
    }
    // ---- paths from the corners and the sides
    let mut tore: Vec<P> = Vec::new();
    for i in 0..p.len() {
        let (a, b, c) = (p[(i + p.len() - 1) % p.len()], p[i], p[(i + 1) % p.len()]);
        if skalar(einheit(minus(b, a)), einheit(minus(c, b))) < 0.8 && tore.iter().all(|t| abstand(*t, b) > 40.0) {
            tore.push(b);
        }
    }
    for l in zu_linien(p) {
        if abstand(l.0, l.1) > 120.0 {
            tore.push(mi(l.0, l.1, bau.z(0.35, 0.65)));
        }
    }
    for (i, t) in tore.iter().enumerate().take(12) {
        let ziel = form(crate::math::atan2(skalar(minus(*t, m), v), skalar(minus(*t, m), k.u)), if !rund { 1.0 } else if teich { r + 5.0 } else { r - 0.6 });
        let l = abstand(*t, ziel);
        let quer = innen(einheit(minus(ziel, *t)));
        let bogen = if streng { 0.0 } else { bau.z(-0.16, 0.16) * l };
        let w: Vec<P> = (0..=8).map(|j| { let s = j as f32 / 8.0; hin(mi(*t, ziel, s), quer, bogen * 4.0 * s * (1.0 - s)) }).collect();
        let land = an_land(bau.boden, &w);
        if w.iter().skip(1).all(|q| drin(p, *q) && land(*q)) {
            weg_in(bau, &w, 1.3, Belag::Kies);
            for j in [2usize, 5] {
                if bau.ja(0.6) {
                    let q = hin(w[j], quer, 2.0);
                    bau.ding(q, mal(quer, -1.0), Dingart::Bank);
                }
            }
            if i % 2 == 0 && (streng || bau.ja(0.4)) {
                let art = bau.einer(&[Baumart::Linde, Baumart::Kastanie, Baumart::Ahorn]);
                for s in [-3.4f32, 3.4] {
                    for j in 0..8 {
                        let q = hin(mi(w[j], w[j + 1], 0.5), quer, s);
                        let h = bau.z(11.0, 16.0);
                        bau.baum(q, h, art);
                    }
                }
            }
        }
    }
    // (in clumps, meadows between them)
    let n = (ha * 95.0) as i32;
    for _ in 0..n {
        let q = hin(hin(k.m, k.u, bau.z(-0.5, 0.5) * k.lang), v, bau.z(-0.5, 0.5) * k.kurz);
        let w = grad(q.0 / 34.0, q.1 / 34.0, salz ^ 5) + 0.35 * grad(q.0 / 11.0, q.1 / 11.0, salz ^ 6);
        if w > -0.05 && drin(p, q) {
            bau.irgendein_baum(q, 2);
        }
    }
    if ha > 0.7 && bau.ja(0.6) {
        spielfeld(bau, p, 20.0, 15.0, Grund::Spielplatz);
    }
}

/// where a green's path may run: over a brook, not out into a river
fn an_land<'a>(boden: &'a Boden<'a>, l: &[P]) -> impl Fn(P) -> bool + use<'a> {
    let breit = (0..=(bogenmass(l) / 3.0) as i32).any(|i| boden.wasser(an_stelle(l, 3.0 * i as f32).0) < TIEF);
    move |q| !breit || boden.wasser(q) > 1.5
}

/// so far out in the water nobody lays a park's path, its pond: a river, no brook
const TIEF: f32 = -6.0;

/// what nobody built on: meadow, thicket, trees
pub fn wildes(bau: &mut Bau, b: &Block) {
    let Some(f) = baufeld(b) else { return };
    if inhalt(&f.p).abs() > 6000.0 {
        landschaft(bau, &f.p, false);
        return;
    }
    bau.grund(f.p.clone(), Grund::Wiese);
    bau.baeume_in(&f.p, 150.0, 2);
}

pub fn kleingarten(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    let k = kasten(&p.f.p);
    let v = innen(k.u);
    bau.grund(p.f.p.clone(), Grund::Garten);
    let (gb, gt) = (bau.z(12.5, 16.0), bau.z(18.0, 23.0));
    let je = 2.0 * gt + 2.6;
    let reihen = ((k.kurz / je) as i32).max(1);
    let c = bau.c;
    for r in 0..reihen {
        let y = ((r as f32 + 0.5) / reihen as f32 - 0.5) * k.kurz;
        let o = hin(k.m, v, y);
        for t in super::plan::teile_wo(&[hin(o, k.u, -0.5 * k.lang), hin(o, k.u, 0.5 * k.lang)], 5.0, &|q| drin(&p.f.p, q)) {
            let (a, e) = (t[0], t[t.len() - 1]);
            weg_in(bau, &[a, e], 1.1, Belag::Kies);
            let n = (abstand(a, e) / gb) as i32;
            for i in 0..n {
                for s in [-1.0f32, 1.0] {
                    let m = hin(hin(a, k.u, (i as f32 + 0.5) * gb), v, s * (1.3 + 0.5 * gt));
                    let q = eckig(m, k.u, gb - 0.5, gt - 0.5);
                    if !q.iter().all(|e| drin(&p.f.p, *e)) {
                        continue;
                    }
                    let g = bau.einer(&[Grund::Nutzgarten, Grund::Nutzgarten, Grund::Rasen, Grund::Garten]);
                    bau.grund(q.to_vec(), g);
                    let kl = Kleid { fassade: Fassade::Holz, farbe: farbe(&mut bau.rng), dach: if bau.ja(0.6) { Dachform::Sattel } else { Dachform::Pult }, dachfarbe: c.dachfarbe(&mut bau.rng), hoch: 2.3, steil: 0.6, merkmale: merkmal::TUER };
                    let h = mal(v, -s);
                    let (hb, ht) = (bau.z(1.6, 2.6), bau.z(3.0, 4.8));
                    let mut x = Riss::neu(hin(hin(m, v, s * bau.z(-0.05, 0.22) * gt), k.u, bau.z(-0.2, 0.2) * gb), h, kl);
                    x.fluegel((-hb, hb), (0.0, ht), 1);
                    bau.stelle(&q, Hausart::Schuppen, &x, 0, 0.3, 0.8);
                    if bau.ja(0.8) {
                        let q = hin(hin(m, k.u, bau.z(-0.4, 0.4) * gb), v, bau.z(-0.4, 0.4) * gt);
                        let a = bau.einer(&[Baumart::Apfel, Baumart::Kirsche, Baumart::Birne, Baumart::Strauch]);
                        let hh = baumhoehe(&mut bau.rng, a);
                        bau.baum(q, hh, a);
                    }
                }
            }
        }
    }
    bau.zaun(super::plan::zu(&p.f.p), Zaunart::Hecke, 1.7);
}

// ---- trade, public houses

/// a department store, or a car park of many floors: as large as its block allows, square to its front
fn kaufhaus(bau: &mut Bau, b: &Block, autos: bool) {
    let Some(p) = platz(b) else { return };
    bau.grund(p.f.p.clone(), Grund::Pflaster);
    let k = Kleid { fassade: if autos { Fassade::Beton } else { bau.einer(&[Fassade::Sandstein, Fassade::Glas, Fassade::Beton, Fassade::Klinker]) }, farbe: farbe(&mut bau.rng), dach: Dachform::Flach, dachfarbe: 12, hoch: if autos { 2.8 } else { 4.4 }, steil: 0.0, merkmale: 0 };
    let g = if autos { 4 + bau.wurf(3) as u8 } else if bau.c.gross { 4 } else { 3 };
    for f in [1.0f32, 0.86, 0.72, 0.58, 0.44] {
        let (l, t) = ((0.94 * p.lang).min(96.0) * f, (0.9 * p.tief).min(66.0) * f);
        if l < 16.0 || t < 12.0 {
            break;
        }
        let mut x = Riss::neu(hin(p.o, p.h, -1.5), p.h, k);
        x.fluegel((-0.5 * l, 0.5 * l), (0.0, t), g).merkmale = if autos { merkmal::TORE } else { merkmal::LADEN | merkmal::TUER };
        let e = g as f32 * k.hoch;
        if autos {
            // (the ramp's drum)
            x.turm(0.5 * l - 5.0, t + 3.0, 13.0, e, Dachform::Flach, 0.0, true).merkmale |= merkmal::FENSTERLOS;
        } else {
            x.aufsatz((-0.3 * l, 0.3 * l), (0.3 * t, 0.75 * t), e, 3.4, Dachform::Flach, 0.0).merkmale = merkmal::FENSTERLOS;
        }
        let reihe = bau.neue_reihe();
        let art = if autos { Hausart::Parkhaus } else { Hausart::Kaufhaus };
        if bau.stelle(&p.f.p, art, &x, reihe, 0.6, 1.0) || bau.stelle(&p.f.p, art, &Riss { t: x.t[..1].to_vec(), ..Riss::neu(x.o, x.hin, x.k) }, reihe, 0.3, 1.0) {
            break;
        }
    }
    super::vorplatz::ausstatten(bau, &p.f.p, p.u, !autos);
}

/// glasshouses in rows, beds before them
pub fn gaertnerei(bau: &mut Bau, p: &[P], m: P, h: P, lang: f32, tief: f32) {
    let u = (-h.1, h.0);
    bau.grund(p.to_vec(), Grund::Garten);
    // (gravel before the glasshouses, from the street to its back)
    for q in [eckig(hin(m, h, -0.09 * tief), u, 0.92 * lang, 4.0), eckig(hin(hin(m, u, -0.16 * lang), h, 0.02 * tief), h, 0.94 * tief, 3.6)] {
        if q.iter().all(|e| drin(p, *e)) {
            bau.grund(q.to_vec(), Grund::Kies);
        }
    }
    let k = Kleid { fassade: Fassade::Glas, farbe: 1, dach: Dachform::Sattel, dachfarbe: 13, hoch: 2.8, steil: 0.5, merkmale: merkmal::TUER };
    let c = bau.c;
    let x = eigenheim(&c, &mut bau.rng, 5, hin(hin(m, u, -0.36 * lang), h, 0.5 * tief - 5.0), h, 12.0);
    bau.stelle(p, Hausart::Wohnhaus, &x, 0, 1.0, 1.0);
    let (l, b) = ((0.46 * tief).min(44.0), 8.5);
    let n = (0.62 * lang / (b + 2.5)) as i32;
    for i in 0..n {
        let mut x = Riss::neu(hin(hin(m, u, 0.44 * lang - (i as f32 + 0.5) * (b + 2.5)), h, 0.5 * tief - 7.0), h, k);
        x.mit((-0.5 * b, 0.5 * b), (0.0, l), 1, false);
        bau.stelle(p, Hausart::Gewaechshaus, &x, 0, 1.0, 0.8);
    }
    for i in 0..5 {
        let q = eckig(hin(hin(m, u, 0.34 * lang - 0.16 * lang * i as f32), h, -0.3 * tief), u, 0.13 * lang, 0.26 * tief);
        if q.iter().all(|e| drin(p, *e)) {
            bau.grund(q.to_vec(), if i % 2 == 0 { Grund::Nutzgarten } else { Grund::Kies });
            let r = kasten(&q);
            if i % 2 == 1 {
                for k in 0..(r.kurz / 7.0) as i32 {
                    for l in 0..(r.lang / 2.9) as i32 {
                        let q = hin(hin(r.m, r.u, (l as f32 + 0.5) * 2.9 - 0.5 * r.lang), innen(r.u), (k as f32 + 0.5) * 7.0 - 0.5 * r.kurz);
                        bau.klein(q, innen(r.u), Dingart::Pflanztisch, (k + l) as u16 % 2);
                    }
                }
            } else if r.kurz > 9.0 {
                bau.geraet_nahe(p, r.m, r.u, Dingart::Folientunnel, 0, 0.5, 0.6, 9.0);
            }
        }
    }
    for i in 0..3 {
        bau.geraet_nahe(p, hin(hin(m, u, -0.30 * lang + 9.0 * i as f32), h, 0.02 * tief), h, Dingart::Schuettbox, [4u16, 6, 0][i], 0.5, 0.0, 9.0);
    }
    bau.zaun(super::plan::zu(p), Zaunart::Maschen, 1.6);
}

/// a filling station on a plot at a main road: a roof on posts over the pumps, a shop behind
pub fn tankstelle(bau: &mut Bau, z: &super::parzellen::Parzelle) -> bool {
    let b = z.breit_in(10.0).min(z.breit).min(40.0);
    if b < 17.0 || z.tief < 24.0 {
        return false;
    }
    let k = Kleid { fassade: Fassade::Blech, farbe: farbe(&mut bau.rng), dach: Dachform::Flach, dachfarbe: 12, hoch: 3.6, steil: 0.0, merkmale: merkmal::LADEN | merkmal::TUER };
    let mut x = Riss::neu(z.haus_ort(0.0, 16.0, 7.0), z.hin, k);
    x.fluegel((-0.36 * b, 0.36 * b), (0.0, 7.0), 1);
    let q = x.aufsatz((-0.34 * b, 0.34 * b), (-12.0, -3.4), 4.8, 0.9, Dachform::Flach, 0.0);
    q.merkmale = merkmal::FENSTERLOS;
    if !bau.stelle(&z.e, Hausart::Tankstelle, &x, 0, 2.0, 1.5) {
        return false;
    }
    // (free where one drives to the pumps; what the ground has beside and behind that is a yard with bays, goods, green)
    bau.grund(z.e.to_vec(), Grund::Asphalt);
    let platz = super::hof::flecken(z, -0.5 * b - 1.5, 0.5 * b + 1.5, 0.0, 27.0f32.min(z.tief));
    for i in 0..3 {
        bau.hinstellen(x.ort((i as f32 - 1.0) * 0.22 * b, -7.7), z.hin, Dingart::Zapfinsel, 0);
        if bau.ja(0.4) {
            bau.ding(x.ort((i as f32 - 1.0) * 0.22 * b + 1.9, -7.7), z.hin, Dingart::Auto);
        }
    }
    bau.klein(z.ort(0.42 * b, 1.6), z.hin, Dingart::Preistafel, 0);
    bau.grund(super::hof::flecken(z, -0.2 * b, 0.2 * b, 0.0, 2.2), Grund::Rasen);
    for s in [-0.42f32, 0.42] {
        bau.ding(x.ort(s * b, -1.0), z.hin, Dingart::Muellcontainer);
    }
    let mut raum = super::hofraum::Raum::neu(bau, &z.e, z.u(), 1.4, 2.6, 1.2);
    raum.nimm_vieleck(&platz);
    super::betrieb::fuellen(bau, &z.e, z.u(), super::betrieb::Gewerk::Handel, &mut raum);
    true
}

/// where cars are sold: a hall of glass at the street, the workshop behind it, rows of cars before and beside it, flags
pub fn autohaus(bau: &mut Bau, z: &super::parzellen::Parzelle) -> bool {
    let b = z.breit_in(20.0).min(z.breit).min(64.0);
    let k = Kleid { fassade: Fassade::Glas, farbe: farbe(&mut bau.rng), dach: Dachform::Flach, dachfarbe: 12, hoch: 5.2, steil: 0.0, merkmale: merkmal::TUER };
    let mut x = Riss::neu(z.haus_ort(0.0, 15.0, 30.0), z.hin, k);
    x.fluegel((-0.46 * b, 0.02 * b), (0.0, 15.0), 1);
    let q = x.fluegel((-0.46 * b, 0.10 * b), (14.8, 31.0), 1);
    (q.fassade, q.hoch, q.merkmale) = (Fassade::Blech, 4.6, merkmal::TORE);
    if z.tief < 34.0 || !bau.stelle(&z.e, Hausart::Laden, &x, 0, 2.0, 2.0) {
        return false;
    }
    bau.grund(z.e.to_vec(), Grund::Asphalt);
    bau.grund(Bau::stueck_von(z, 0.0, 1.8, 0.0), Grund::Rasen);
    // (all of one row the same way, close together)
    let reihe = |bau: &mut Bau, u0: f32, u1: f32, d: f32| {
        let n = ((u1 - u0) / 2.7) as i32;
        for i in 0..n {
            let q = z.ort(u0 + (i as f32 + 0.5) * 2.7, d);
            if bau.ja(0.88) && drin(&z.e, q) && rand_abstand(&z.e, q) > 1.4 {
                bau.ding(q, z.hin, Dingart::Auto);
            }
        }
    };
    reihe(bau, -0.44 * b, 0.10 * b, 5.0);
    for i in 0..3 {
        reihe(bau, 0.16 * b, 0.46 * b, 5.0 + 9.0 * i as f32);
    }
    for i in 0..4 {
        bau.ding(z.ort((i as f32 - 1.5) * 0.2 * b, 1.0), z.hin, Dingart::Fahnenmast);
    }
    bau.klein(z.ort(0.12 * b, 1.0), z.hin, Dingart::Preistafel, 1);
    // (behind: what the workshop needs, cars that wait, green)
    let mut raum = super::hofraum::Raum::neu(bau, &z.e, z.u(), 1.4, 2.6, 1.2);
    raum.nimm_vieleck(&Bau::stueck_von(z, 0.0, 27.0, -0.5));
    super::betrieb::fuellen(bau, &z.e, z.u(), super::betrieb::Gewerk::Handel, &mut raum);
    true
}

/// a camping ground: a loop of gravel, pitches between hedges with a caravan or a tent, a car, a table; the house with the showers at the gate
pub fn campingplatz(bau: &mut Bau, p: &[P], m: P, h: P, lang: f32, tief: f32) {
    let u = (-h.1, h.0);
    let ort = |x: f32, d: f32| hin(hin(m, u, x), h, 0.5 * tief - d);
    bau.grund(p.to_vec(), Grund::Wiese);
    let k = Kleid { fassade: Fassade::Holz, farbe: farbe(&mut bau.rng), dach: Dachform::Sattel, dachfarbe: 3, hoch: 2.9, steil: 0.6, merkmale: merkmal::TUER };
    let mut x = Riss::neu(ort(-0.36 * lang, 5.0), h, k);
    x.fluegel((-7.0, 7.0), (0.0, 6.5), 1);
    bau.stelle(p, Hausart::Gasthof, &x, 0, 0.5, 1.0);
    bau.grund(richtig(vec![ort(-2.2, 0.0), ort(2.2, 0.0), ort(2.2, 0.94 * tief), ort(-2.2, 0.94 * tief)]), Grund::Kies);
    let reihen = ((tief - 18.0) / 17.0) as i32;
    for r in 0..reihen.max(1) {
        let d = 20.0 + r as f32 * 17.0;
        bau.grund(richtig(vec![ort(-0.46 * lang, d - 1.5), ort(0.46 * lang, d - 1.5), ort(0.46 * lang, d + 1.5), ort(-0.46 * lang, d + 1.5)]), Grund::Kies);
        for s in [-1.0f32, 1.0] {
            let n = ((0.42 * lang) / 9.5) as i32;
            for i in 0..n {
                let x = s * (5.5 + 9.5 * (i as f32 + 0.5));
                bau.zaun(vec![ort(x + s * 4.75, d + 2.4), ort(x + s * 4.75, d + 8.2)], Zaunart::Hecke, 1.2);
                if !bau.ja(0.78) {
                    continue;
                }
                let wagen = bau.ja(0.55);
                bau.ding(ort(x - 1.2, d + 5.2), if wagen { mal(u, s) } else { h }, if wagen { Dingart::Wohnwagen } else { Dingart::Zelt });
                bau.ding(ort(x + 2.6, d + 4.6), h, Dingart::Auto);
                if bau.ja(0.6) {
                    bau.ding(ort(x - 1.0, d + 2.9), u, Dingart::Gartenmoebel);
                }
            }
        }
    }
    let mut ring = super::plan::zu(p);
    ring.dedup();
    bau.zaun(ring, Zaunart::Hecke, 1.5);
    bau.baeume_in(p, 60.0, 1);
}

/// large shops side by side, each behind its cars
fn einkauf(bau: &mut Bau, b: &Block) {
    let Some(f) = baufeld(b) else { return };
    bau.grund(f.p.clone(), Grund::Rasen);
    let z = f.parzellen(&super::parzellen::Regel { breit: (62.0, 120.0), tief: 135.0, mindest: 34.0, eck: None, ueber: 5.0 }, &super::viertel::an_strassen, &mut bau.rng);
    for q in z {
        let b = Block { p: q.e.to_vec(), k: vec![GRENZE, GRENZE, GRENZE, GRENZE] };
        let gross = bau.z(1.0, 2.2);
        let vorn = Platz { o: q.vorn(), h: q.hin, u: q.u(), lang: q.breit, tief: q.tief, m: q.mitte(), f: match baufeld(&b) { Some(f) => f, None => continue } };
        laden_am_platz(bau, &vorn, gross);
    }
    bau.baeume_in(&f.p, 8.0, 1);
}

fn supermarkt(bau: &mut Bau, b: &Block, gross: f32) {
    let Some(p) = platz(b) else { return };
    laden_am_platz(bau, &p, gross);
}

/// a shop with its car park: the hall behind it, a walk before its windows, the bays in rows up to the green at the street; at its side the lane to where it
/// is delivered.  What is behind it is no longer its own
fn laden_am_platz(bau: &mut Bau, p: &Platz, gross: f32) {
    use super::parken::{self, Wozu};
    bau.grund(p.f.p.clone(), Grund::Rasen);
    let ort = |x: f32, d: f32| hin(hin(p.o, p.u, x), p.h, -d);
    let kl = Kleid { fassade: Fassade::Putz, farbe: farbe(&mut bau.rng), dach: if bau.ja(0.35) { Dachform::Walm } else { Dachform::Flach }, dachfarbe: 9, hoch: 5.2, steil: 0.4, merkmale: merkmal::LADEN | merkmal::TUER };
    let feld = |x0: f32, x1: f32, d0: f32, d1: f32| richtig(vec![ort(x0, d0), ort(x1, d0), ort(x1, d1), ort(x0, d1)]);
    for f in [1.0f32, 0.8, 0.62, 0.48] {
        let (l, t) = ((0.80 * p.lang).min(62.0 * gross) * f, (0.42 * p.tief).min(38.0 * gross) * f);
        if l < 14.0 || t < 10.0 {
            break;
        }
        // (no farther from the street than its cars need)
        let d = (0.94 * p.tief - t).clamp(4.0, if gross > 1.4 { 61.0 } else { 43.0 });
        let mut x = Riss::neu(ort(0.0, d), p.h, kl);
        x.fluegel((-0.5 * l, 0.5 * l), (0.0, t), 1);
        let q = x.fluegel((-0.5 * l - 5.0, -0.5 * l + 0.2), (0.4 * t, t), 1);
        q.merkmale = merkmal::RAMPE | merkmal::TORE;
        q.hoch = 4.0;
        let reihe = bau.neue_reihe();
        if !bau.stelle(&p.f.p, Hausart::Supermarkt, &x, reihe, 2.0, 2.0) {
            continue;
        }
        // ---- the ground: slabs before the windows, asphalt for the cars and beside the hall
        let mut br = (0.5 * l + 9.0).max((0.47 * p.lang).min(0.5 * l + 16.0));
        while br > 8.0 && !feld(-br, br, 2.4, d).iter().all(|e| drin(&p.f.p, *e)) {
            br -= 1.5;
        }
        let platz = feld(-br, br, 2.4, d - 2.6);
        bau.grund(platz.clone(), Grund::Asphalt);
        bau.grund(feld(-0.5 * l, br.min(0.5 * l + 1.0), d - 2.6, d + 0.2), Grund::Verbund);
        let gasse = feld(-0.5 * l - 6.2, -0.5 * l, d - 2.7, d + 0.4 * t);
        bau.grund(gasse, Grund::Asphalt);
        let zone = feld(-0.5 * l - 5.0, -0.5 * l + 0.1, d + 0.4 * t - 9.0, d + 0.4 * t);
        bau.grund(zone, Grund::Ladezone);
        if bau.ja(0.45) {
            bau.klein(ort(-0.5 * l - 2.4, d + 0.4 * t - 4.9), p.h, Dingart::Lastwagen, 0);
        }
        // ---- in from the street at one side, the rows
        let s = if bau.ja(0.5) { 0.62f32 } else { -0.62 };
        let tief = d - 2.6 - 2.4;
        if tief > 11.0 {
            bau.zufahrt(&[ort(s * br, 0.0), ort(s * br, 5.0), ort(s * br, 8.6)], 3.0, Belag::Asphalt, Gassenart::Zufahrt);
            parken::anlegen(bau, &platz, ort(0.0, 2.4 + 0.5 * tief), p.u, br, 0.5 * tief, ort(0.0, d + 20.0), 0.52, Wozu::Laden);
        }
        // ---- trolleys by the door, bicycles, tubs, the sign at the street
        bau.ding(ort(0.30 * l, d - 1.2), p.h, Dingart::Einkaufswagen);
        bau.ding(ort(0.40 * l, d - 1.3), p.h, Dingart::Fahrraeder);
        for i in [-0.36f32, -0.12, 0.12] {
            bau.ding(ort(i * l, d - 0.7), p.h, Dingart::Blumenkuebel);
        }
        bau.klein(ort(0.8 * br, 1.3), p.h, Dingart::Preistafel, 1);
        // (its bins behind a wall at the side of the ramp)
        for i in 0..3 {
            bau.ding(ort(-0.5 * l - 5.9, d + 0.4 * t + 2.0 + 2.2 * i as f32), mal(p.u, -1.0), Dingart::Muellcontainer);
        }
        break;
    }
    gruenflaeche(bau, &p.f.p, p.u, 3.0);
    if let Some(q) = gleich_einruecken(&p.f.p, 1.2) {
        for l in zu_linien(&q) {
            if bau.ja(0.7) {
                reihe_baeume(bau, l.0, l.1, 11.0, Baumart::Ahorn, 7.0);
            }
        }
    }
}

/// one large house in a square of its own: theatre, museum, market hall, fire station, police
fn grosses_haus(bau: &mut Bau, b: &Block, was: Anlage) {
    let Some(p) = platz(b) else { return };
    let c = bau.c;
    let gruen = matches!(was, Anlage::Museum | Anlage::Kindergarten);
    bau.grund(p.f.p.clone(), match was { Anlage::Feuerwehr | Anlage::Polizei => Grund::Asphalt, Anlage::Kindergarten => Grund::Rasen, Anlage::Museum => Grund::Park, _ => Grund::Pflaster });
    let mut k = gruenderzeit(&c, &mut bau.rng);
    k.hoch = 4.6;
    let reihe = bau.neue_reihe();
    let samen = bau.rng.next_u64();
    for f in [1.0f32, 0.85, 0.7, 0.55, 0.42] {
        let mut r = crate::rng::Rng::new(samen);
        let mut x = Riss::neu(hin(p.o, p.h, -8.0), p.h, k);
        let art = match was {
            Anlage::Theater => {
                let (l, t) = (44.0 * f, 52.0 * f);
                x.k.dach = Dachform::Walm;
                x.k.steil = 0.45;
                x.fluegel((-0.5 * l, 0.5 * l), (0.0, 0.4 * t), 2).merkmale |= merkmal::TUER | merkmal::ARKADE;
                // (no chimney: the stage tower stands in the middle of its roof)
                let saal = x.mit((-0.38 * l, 0.38 * l), (0.4 * t - 0.3, t), 3, false);
                saal.merkmale &= !merkmal::SCHORNSTEIN;
                // (it begins where the hall ends: a floor below the hall's ceiling would hang in the hall)
                let oben = saal.traufe();
                let q = x.aufsatz((-0.3 * l, 0.3 * l), (0.55 * t, 0.85 * t), oben, 21.0 - oben, Dachform::Walm, 3.0);
                q.merkmale = merkmal::FENSTERLOS;
                Hausart::Theater
            }
            Anlage::Museum => {
                let (l, t) = (52.0 * f, 34.0 * f);
                x.k.dach = Dachform::Walm;
                x.k.steil = 0.4;
                x.fluegel((-0.5 * l, 0.5 * l), (0.0, 0.4 * t), 2);
                x.seite((-0.5 * l, -0.5 * l + 0.34 * t), (0.4 * t - 0.2, t), 2, true);
                x.seite((0.5 * l - 0.34 * t, 0.5 * l), (0.4 * t - 0.2, t), 2, false);
                let q = x.mit((-0.16 * l, 0.16 * l), (-3.5, 0.3 * t), 2, false);
                q.dach = Dachform::Sattel;
                q.dachhoch = 0.09 * l;
                q.merkmale |= merkmal::ARKADE | merkmal::TUER;
                if r.chance(0.4) {
                    x.turm(0.0, 0.2 * t, 0.3 * t, 14.0, Dachform::Kuppel, 6.0, true);
                }
                Hausart::Museum
            }
            Anlage::Markthalle => {
                let (l, t) = (60.0 * f, 38.0 * f);
                x.k.fassade = Fassade::Klinker;
                for (i, w) in [(-1i32, 0.30f32), (0, 0.4), (1, 0.30)] {
                    let m = i as f32 * 0.35 * t;
                    let q = x.fluegel((-0.5 * l, 0.5 * l), (0.5 * t + m - 0.5 * w * t, 0.5 * t + m + 0.5 * w * t), 1);
                    q.hoch = if i == 0 { 10.0 } else { 6.5 };
                    q.dach = Dachform::Tonne;
                    q.dachhoch = 0.12 * t;
                    q.merkmale = merkmal::TORE;
                }
                Hausart::Markthalle
            }
            Anlage::Feuerwehr => {
                x.k = halle(&mut r);
                x.k.fassade = Fassade::Klinker;
                let l = 34.0 * f;
                let q = x.fluegel((-0.5 * l, 0.5 * l), (6.0, 6.0 + 16.0 * f), 1);
                q.hoch = 5.2;
                q.merkmale = merkmal::TORE;
                let q = x.fluegel((0.5 * l - 0.2, 0.5 * l + 14.0 * f), (6.0, 6.0 + 14.0 * f), 2);
                q.hoch = 3.2;
                q.merkmale = merkmal::TUER;
                x.turm(-0.5 * l - 2.4, 9.0, 4.6, 19.0, Dachform::Flach, 0.0, false).merkmale = merkmal::FENSTERLOS;
                Hausart::Feuerwehr
            }
            Anlage::Kindergarten => {
                x.k = siedlung(&c, &mut r, 9);
                x.k.dach = Dachform::Pult;
                let l = 28.0 * f;
                x.fluegel((-0.5 * l, 0.5 * l), (0.0, 10.0), 1).merkmale |= merkmal::TUER;
                x.mit((-0.5 * l, -0.5 * l + 9.0), (9.8, 9.8 + 12.0 * f), 1, false);
                Hausart::Schule
            }
            _ => {
                let l = 40.0 * f;
                x.fluegel((-0.5 * l, 0.5 * l), (0.0, 13.0), 3).merkmale |= merkmal::TUER;
                x.k.hoch = 3.4;
                x.seite((-0.5 * l, -0.5 * l + 12.0), (12.8, 12.8 + 16.0 * f), 3, true);
                Hausart::Polizei
            }
        };
        if bau.stelle(&p.f.p, art, &x, reihe, 1.5, 1.5) {
            break;
        }
    }
    if was == Anlage::Kindergarten {
        spielfeld(bau, &p.f.p, 18.0, 12.0, Grund::Spielplatz);
    }
    match was {
        // (what rolls stands ready behind the gates; the yard is for practice, for hoses, for the crew's own cars)
        Anlage::Feuerwehr | Anlage::Polizei => super::betrieb::hof(bau, &p.f.p, p.u, super::betrieb::Gewerk::Wache),
        Anlage::Museum | Anlage::Kindergarten => gruenflaeche(bau, &p.f.p, p.u, 2.4),
        _ => super::vorplatz::ausstatten(bau, &p.f.p, p.u, was != Anlage::Theater),
    }
    if matches!(was, Anlage::Theater | Anlage::Markthalle | Anlage::Museum) {
        let q = hin(hin(p.o, p.h, -3.5), p.u, 0.25 * p.lang);
        bau.ding(q, p.h, Dingart::Litfasssaeule);
        let q = hin(hin(p.o, p.h, -3.5), p.u, -0.25 * p.lang);
        bau.ding(q, p.h, Dingart::Denkmal);
    }
    for i in 0..(p.lang / 9.0) as i32 {
        if bau.ja(if gruen { 0.7 } else { 0.4 }) {
            let q = hin(hin(p.o, p.h, -2.6), p.u, (i as f32 + 0.5) * 9.0 - 0.5 * p.lang);
            bau.irgendein_baum(q, 1);
        }
    }
    bau.baeume_in(&p.f.p, if gruen { 60.0 } else { 14.0 }, if gruen { 2 } else { 1 });
}

fn klinik(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    bau.grund(p.f.p.clone(), Grund::Park);
    let k = Kleid { fassade: if bau.ja(0.5) { Fassade::Putz } else { Fassade::Platte }, farbe: 1, dach: Dachform::Flach, dachfarbe: 11, hoch: 3.5, steil: 0.0, merkmale: 0 };
    let reihe = bau.neue_reihe();
    let hoch = if bau.c.gross { 5 + bau.wurf(6) as u8 } else { 3 + bau.wurf(3) as u8 };
    let form = bau.wurf(3);
    for f in [1.25f32, 1.0, 0.8, 0.62, 0.46] {
        let l = (0.7 * p.lang).min(150.0) * f;
        let mut x = Riss::neu(hin(p.o, p.h, -24.0 * f), p.h, k);
        let w = 15.0;
        // (a low front, wards in a comb or a tower behind it)
        x.fluegel((-0.5 * l, 0.5 * l), (0.0, w), 2).merkmale |= merkmal::TUER;
        match form {
            0 => {
                let n = ((l / 38.0) as i32).max(1);
                for i in 0..=n {
                    let m = -0.5 * l + 0.5 * w + (l - w) * i as f32 / n as f32;
                    x.seite((m - 0.5 * w, m + 0.5 * w), (w - 0.2, w + 46.0 * f), hoch.min(5), i * 2 < n);
                }
            }
            1 => {
                x.fluegel((-0.36 * l, 0.36 * l), (w + 14.0 * f, 2.0 * w + 14.0 * f), hoch).merkmale |= merkmal::BALKONE;
                x.fluegel((-0.5 * w, 0.5 * w), (w - 0.2, w + 14.0 * f + 0.2), 2);
            }
            _ => {
                x.seite((-0.5 * w, 0.5 * w), (w - 0.2, w + 60.0 * f), hoch, true);
                x.fluegel((-0.36 * l, 0.36 * l), (w + 24.0 * f, 2.0 * w + 24.0 * f), hoch);
            }
        }
        if bau.stelle(&p.f.p, Hausart::Krankenhaus, &x, reihe, 4.0, 3.0) {
            weg_in(bau, &[p.o, hin(p.o, p.h, -24.0 * f)], 3.0, Belag::Asphalt);
            break;
        }
    }
    // (where the helicopter comes down)
    if let Some((m, _)) = spielfeld(bau, &p.f.p, 26.0, 26.0, Grund::Landeplatz) {
        bau.b.dinge.push(Ding { x: m.0 + 15.0, z: m.1, hin: (1.0, 0.0), art: Dingart::Fahnenmast, wurf: 0 });
    }
    for s in [0.36f32, -0.36] {
        let q = eckig(hin(hin(p.o, p.h, -13.0), p.u, s * p.lang), p.u, 0.22 * p.lang, 17.0);
        if q.iter().all(|e| drin(&p.f.p, *e) && !bau.im_haus(*e, 1.0)) {
            parkplatz(bau, q.to_vec(), 0.5);
        }
    }
    // houses of the clinic round about
    let c = bau.c;
    let q = p.f.p.clone();
    riegel(bau, &q, p.u, 46.0, 34.0, 12.0, &mut |bau, o, h, l| {
        let x = zeile(&c, &mut bau.rng, o, h, l.min(40.0), 12.0, 3, false);
        bau.stelle(&q, Hausart::Krankenhaus, &x, 0, 4.0, 15.0);
    });
    gruenflaeche(bau, &p.f.p, p.u, 2.6);
    bau.baeume_in(&p.f.p, 46.0, 2);
}

/// the lawns between public buildings (hofraum::Sitte::Campus)
pub fn gruenflaeche(bau: &mut Bau, p: &[P], u: P, luft: f32) {
    let mut raum = super::hofraum::Raum::neu(bau, p, u, 2.0, luft, 1.0);
    // (what the plan has laid already stays: fields, car parks, yards)
    for f in &bau.b.flaechen {
        if matches!(f.art, Grund::Sportplatz | Grund::Parkplatz | Grund::Asphalt | Grund::Beton) && f.ecken.len() < 24 && drin(p, schwerpunkt(&f.ecken)) {
            raum.nimm_vieleck(&f.ecken);
        }
    }
    super::hofraum::fuellen(bau, p, u, super::hofraum::Sitte::Campus, &mut raum);
}

fn campus(bau: &mut Bau, b: &Baublock) {
    let Some(p) = platz(&b.b) else { return };
    bau.grund(p.f.p.clone(), Grund::Rasen);
    let k = kasten(&p.f.p);
    let c = bau.c;
    let _ = c;
    // (a hall for lectures in the middle, institutes round it)
    let mut x = Riss::neu(p.m, p.h, Kleid { fassade: Fassade::Beton, farbe: 2, dach: Dachform::Flach, dachfarbe: 12, hoch: 9.0, steil: 0.0, merkmale: merkmal::FENSTERLOS });
    if bau.ja(0.5) {
        x.turm(0.0, 0.0, 30.0, 10.0, Dachform::Kuppel, 5.0, true);
    } else {
        x.fluegel((-17.0, 17.0), (0.0, 26.0), 1);
        x.fluegel((-24.0, 24.0), (-7.0, 0.2), 1).hoch = 4.0;
    }
    mittig(&mut x, p.m);
    let reihe = bau.neue_reihe();
    bau.stelle(&p.f.p, Hausart::Universitaet, &x, reihe, 4.0, 3.0);
    let abst = bau.z(48.0, 62.0);
    let q = p.f.p.clone();
    riegel(bau, &q, if bau.zelle_ja(b.zelle, 0.5) { k.u } else { innen(k.u) }, abst, 66.0, 34.0, &mut |bau, o, h, l| {
        if bau.ja(0.14) {
            return;
        }
        let (g, t) = (2 + bau.wurf(5) as u8, if bau.ja(0.45) { bau.z(31.0, 40.0) } else { 15.0 });
        let x = kontor(&mut bau.rng, o, h, l.min(66.0), t, g);
        let reihe = bau.neue_reihe();
        bau.stelle(&q, Hausart::Universitaet, &x, reihe, 4.0, 9.0);
    });
    let s = [hin(k.m, k.u, -0.48 * k.lang), hin(k.m, k.u, 0.48 * k.lang)];
    for t in super::plan::teile_wo(&s, 5.0, &|e| drin(&q, e)) {
        weg_in(bau, &[t[0], t[t.len() - 1]], 2.0, Belag::Platten);
    }
    let l = eckig(hin(hin(p.o, p.h, -11.0), p.u, 0.25 * p.lang), p.u, 0.4 * p.lang, 15.0);
    if l.iter().all(|e| drin(&q, *e) && !bau.im_haus(*e, 1.0)) && !bau.im_haus(mi(l[0], l[2], 0.5), 6.0) {
        parkplatz(bau, l.to_vec(), 0.5);
    }
    gruenflaeche(bau, &q, p.u, 2.6);
    bau.baeume_in(&q, 24.0, 1);
}

impl Bau<'_> {
    /// the same answer for a whole quarter
    pub fn zelle_ja(&self, zelle: u32, p: f32) -> bool {
        crate::noise::rand01(zelle as i32, 11, self.c.salz) < p
    }
}

/// what a block is (Bestand::anlagen)
pub fn anlagenart(b: &Baublock) -> Anlagenart {
    use Anlagenart as A;
    use Viertel as V;
    if let (V::Fest, Some((m, _))) = (b.v, b.marke) {
        return match m {
            Marke::Markt | Marke::Platz => A::Markt,
            Marke::Bahnhofsplatz => A::Bahnhofsplatz,
            Marke::Bahnhof => A::Bahnhof,
            Marke::Gleis => A::Gleisfeld,
            Marke::Wallgruen | Marke::Wasser => A::Wallgruen,
            Marke::Dom => A::Dom,
            Marke::Burg => A::Burg,
            Marke::Schloss => A::Schloss,
            Marke::Schlossgarten => A::Schlossgarten,
            Marke::Kurpark => A::Kurpark,
            Marke::Werk => A::Werk,
            Marke::Zeche => A::Zeche,
            Marke::Kaserne => A::Kaserne,
            Marke::Halde => A::Halde,
        };
    }
    match b.anlage {
        Some(Anlage::Kirche(_)) => A::Kirchplatz,
        Some(Anlage::Kloster) => A::Kloster,
        Some(Anlage::Schule) => A::Schule,
        Some(Anlage::Kindergarten) => A::Kindergarten,
        Some(Anlage::Friedhof) => A::Friedhof,
        Some(Anlage::Sport) => A::Sport,
        Some(Anlage::Stadion) => A::Stadion,
        Some(Anlage::Freibad) => A::Freibad,
        Some(Anlage::Park) => A::Park,
        Some(Anlage::Supermarkt) => A::Supermarkt,
        Some(Anlage::Kleingarten) => A::Kleingarten,
        Some(Anlage::Theater) => A::Theater,
        Some(Anlage::Museum) => A::Museum,
        Some(Anlage::Feuerwehr) => A::Feuerwehr,
        Some(Anlage::Klaerwerk) => A::Klaerwerk,
        Some(Anlage::Umspannwerk) => A::Umspannwerk,
        Some(Anlage::Kraftwerk) => A::Kraftwerk,
        Some(Anlage::Markthalle) => A::Markthalle,
        Some(Anlage::Polizei) => A::Polizei,
        Some(Anlage::Klinik) => A::Klinik,
        Some(Anlage::Kaufhaus) => A::Kaufhaus,
        Some(Anlage::Parkhaus) => A::Parkhaus,
        Some(Anlage::Gaertnerei) => A::Gaertnerei,
        Some(Anlage::Hallenbad) => A::Hallenbad,
        Some(Anlage::Wasserwerk) => A::Wasserwerk,
        None => match b.v {
            V::Industrie => A::Fabrik,
            V::Hafen => A::Hafen,
            V::Einkauf => A::Einkauf,
            V::Campus | V::Hoefe => A::Campus,
            V::Klinik => A::Klinik,
            V::Kasernen => A::Kasernenblock,
            V::Stadtpark => A::Park,
            V::Gruen | V::Wald | V::Offen | V::Fest => A::Gruen,
            V::Zeilen | V::Platten | V::Riegel => A::Zeilen,
            V::Hochhaus => A::Hochhaus,
            V::Gewerbe => A::Gewerbe,
            V::City => A::City,
            V::Speicher => A::Speicher,
            V::Hotels => A::Hotels,
            _ => A::Wohnblock,
        },
    }
}

pub fn block(bau: &mut Bau, b: &Baublock) {
    use Viertel::*;
    let ha = inhalt(&b.b.p) / 10_000.0;
    match b.anlage {
        Some(Anlage::Kirche(a)) => kirchplatz(bau, &b.b, a),
        Some(Anlage::Kloster) => kloster(bau, &b.b),
        Some(Anlage::Schule) => { let neu = !matches!(b.v, Gruenderzeit | Altstadt | Vorstadt) && bau.ja(0.85); schule(bau, &b.b, neu) }
        Some(Anlage::Friedhof) => friedhof(bau, &b.b),
        Some(Anlage::Sport) => sport(bau, &b.b),
        Some(Anlage::Stadion) => stadion(bau, &b.b),
        Some(Anlage::Freibad) => super::versorgung::freibad(bau, &b.b),
        Some(Anlage::Park) => { if let Some(f) = baufeld(&b.b) { let s = bau.ja(0.4); park(bau, &f.p, s) } }
        Some(Anlage::Supermarkt) => supermarkt(bau, &b.b, 1.0),
        Some(Anlage::Kleingarten) => kleingarten(bau, &b.b),
        Some(Anlage::Klinik) => klinik(bau, &b.b),
        Some(Anlage::Kaufhaus) => kaufhaus(bau, &b.b, false),
        Some(Anlage::Parkhaus) => kaufhaus(bau, &b.b, true),
        Some(Anlage::Gaertnerei) => { if let Some(p) = platz(&b.b) { let k = kasten_in(&p.f.p, p.u); let (l, t) = if skalar(k.u, p.u).abs() > 0.7 { (k.lang, k.kurz) } else { (k.kurz, k.lang) }; gaertnerei(bau, &p.f.p, k.m, p.h, l, t); } }
        Some(Anlage::Klaerwerk) => super::versorgung::klaerwerk(bau, &b.b),
        Some(Anlage::Hallenbad) => super::versorgung::hallenbad(bau, &b.b),
        Some(Anlage::Wasserwerk) => super::versorgung::wasserwerk(bau, &b.b),
        Some(Anlage::Umspannwerk) => { if let Some(f) = baufeld(&b.b) { super::versorgung::umspannwerk(bau, &f.p) } }
        Some(Anlage::Kraftwerk) => super::werke::kraftwerk(bau, &b.b),
        Some(a) => grosses_haus(bau, &b.b, a),
        None => match b.v {
            Industrie => super::werke::fabrik(bau, &b.b, b.zelle),
            Hafen => super::werke::hafen(bau, &b.b),
            Einkauf => einkauf(bau, &b.b),
            Campus => campus(bau, b),
            Klinik => klinik(bau, &b.b),
            Kasernen => super::werke::kasernenblock(bau, &b.b),
            Stadtpark => { if let Some(f) = baufeld(&b.b) { park(bau, &f.p, false) } }
            Gruen => { if ha > 0.5 && ha < 2.4 && bau.ja(0.3) { kleingarten(bau, &b.b) } else if ha < 6.0 && bau.ja(if bau.c.gruen > 0.7 { 0.45 } else { 0.15 }) { if let Some(f) = baufeld(&b.b) { park(bau, &f.p, false) } } else { wiese(bau, &b.b) } }
            _ => wildes(bau, &b.b),
        },
    }
}

fn wiese(bau: &mut Bau, b: &Block) {
    let Some(f) = baufeld(b) else { return };
    let festung = bau.c.typ == Ortstyp::Festungsstadt;
    if inhalt(&f.p).abs() > 1.2e4 {
        landschaft(bau, &f.p, festung);
        return;
    }
    let g = if festung { Grund::Wiese } else { bau.einer(&[Grund::Wiese, Grund::Obst, Grund::Wiese, Grund::Obst, Grund::Brache]) };
    bau.grund(f.p.clone(), g);
    if g == Grund::Obst {
        let k = kasten(&f.p);
        let art = bau.einer(&[Baumart::Apfel, Baumart::Kirsche, Baumart::Birne]);
        let (mut x, v) = (-0.5 * k.lang + 5.0, innen(k.u));
        while x < 0.5 * k.lang {
            let mut y = -0.5 * k.kurz + 5.0;
            while y < 0.5 * k.kurz {
                let q = hin(hin(k.m, k.u, x), v, y);
                if drin(&f.p, q) && bau.ja(0.88) {
                    let h = baumhoehe(&mut bau.rng, art);
                    bau.baum(q, h, art);
                }
                y += 9.0;
            }
            x += 9.5;
        }
    } else {
        bau.baeume_in(&f.p, if festung { 3.0 } else { 14.0 }, 2);
        querweg(bau, &f.p);
    }
}

/// a path trodden across a meadow from one end to the other, a bench half way
fn querweg(bau: &mut Bau, p: &[P]) {
    let k = kasten(p);
    let v = innen(k.u);
    let (a, b) = (bau.z(-0.3, 0.3) * k.kurz, bau.z(-0.3, 0.3) * k.kurz);
    let l: Vec<P> = (0..=10).map(|i| { let t = i as f32 / 10.0; hin(hin(k.m, k.u, (t - 0.5) * k.lang), v, a + (b - a) * t + 0.05 * k.kurz * crate::math::sin(TAU * t)) }).collect();
    let land = an_land(bau.boden, &l);
    for t in super::plan::teile_wo(&l, 3.0, &|q| drin(p, q) && land(q) && !bau.im_haus(q, 1.5)) {
        if bogenmass(&t) > 14.0 {
            weg_in(bau, &t, 1.1, Belag::Kies);
            let i = t.len() / 2;
            let d = innen(einheit(minus(t[i], t[i - 1])));
            bau.ding(hin(t[i], d, 1.9), mal(d, -1.0), Dingart::Bank);
        }
    }
}

/// a wide green inside a town: ways that wind through it, between them meadows with single trees, copses, orchards, a pasture behind its fence, a field for
/// games; before a fortress' walls (`kahl`) the ways alone
fn landschaft(bau: &mut Bau, p: &[P], kahl: bool) {
    let k = kasten(p);
    let v = innen(k.u);
    bau.grund(p.to_vec(), Grund::Wiese);
    let salz = bau.rng.next_u64() as u32;
    let (nx, ny) = (((k.lang / 135.0 + 0.5) as i32).max(1), ((k.kurz / 105.0 + 0.5) as i32).max(1));
    let (bx, by) = (k.lang / nx as f32, k.kurz / ny as f32);
    let ort = |x: f32, y: f32| hin(hin(k.m, k.u, x - 0.5 * k.lang), v, y - 0.5 * k.kurz);
    // (each bends as it likes: no more than the pieces keep from it)
    let wege = |bau: &mut Bau, l: Vec<P>| {
        let land = an_land(bau.boden, &l);
        for t in super::plan::teile_wo(&l, 4.0, &|q| drin(p, q) && land(q) && !bau.im_haus(q, 1.5)) {
            if bogenmass(&t) < 25.0 {
                continue;
            }
            weg_in(bau, &t, 1.2, Belag::Kies);
            for i in (2..t.len().saturating_sub(1)).step_by(5) {
                let d = innen(einheit(minus(t[i + 1], t[i])));
                bau.ding(hin(t[i], d, 2.0), mal(d, -1.0), Dingart::Bank);
            }
        }
    };
    let bogen = |a: f32, nr: i32, q: f32| 8.0 * grad(a / 60.0, nr as f32 * 7.3 + q, salz);
    for j in 0..ny.max(2) - 1 {
        let y = if ny == 1 { 0.5 * k.kurz } else { (j + 1) as f32 * by };
        let n = (k.lang / 14.0) as i32 + 1;
        wege(bau, (0..=n).map(|i| { let x = i as f32 / n as f32 * k.lang; ort(x, y + bogen(x, j, 0.0)) }).collect());
    }
    for i in 1..nx {
        let n = (k.kurz / 14.0) as i32 + 1;
        wege(bau, (0..=n).map(|j| { let y = j as f32 / n as f32 * k.kurz; ort(i as f32 * bx + bogen(y, i, 3.1), y) }).collect());
    }
    if kahl {
        bau.baeume_in(p, 3.0, 2);
        return;
    }
    // ---- what lies between them
    let hoch = if ny == 1 { 0.5 * by } else { by };
    for i in 0..nx {
        for j in 0..ny * if ny == 1 { 2 } else { 1 } {
            let m = ort((i as f32 + 0.5) * bx, (j as f32 + 0.5) * hoch);
            let q = eckig(m, k.u, bx - 24.0, hoch - 24.0);
            if bx < 40.0 || hoch < 40.0 || !q.iter().all(|e| drin(p, *e)) || bau.im_haus(m, 8.0) {
                continue;
            }
            let q = q.to_vec();
            match bau.wurf(8) {
                0 => {
                    bau.grund(q.clone(), Grund::Obst);
                    let art = bau.einer(&[Baumart::Apfel, Baumart::Kirsche, Baumart::Birne]);
                    for a in 0..((bx - 26.0) / 10.0) as i32 {
                        for b in 0..((hoch - 26.0) / 10.0) as i32 {
                            if bau.ja(0.85) {
                                let h = baumhoehe(&mut bau.rng, art);
                                bau.baum(hin(hin(m, k.u, 5.0 + 10.0 * a as f32 - 0.5 * (bx - 26.0)), v, 5.0 + 10.0 * b as f32 - 0.5 * (hoch - 26.0)), h, art);
                            }
                        }
                    }
                }
                1 | 2 => bau.baeume_in(&q, 110.0, 2),
                3 => bau.zaun(super::plan::zu(&q), Zaunart::Weidezaun, 1.2),
                4 => {
                    spielfeld(bau, &q, 62.0, 42.0, Grund::Sportplatz);
                }
                _ => bau.baeume_in(&q, 12.0, 2),
            }
        }
    }
    bau.baeume_in(p, 9.0, 2);
}

// ---- the faces the main plan has fixed

pub fn fest(bau: &mut Bau, plan: &Plan, b: &Baublock) {
    let Some((m, u)) = b.marke else { return };
    match m {
        Marke::Markt | Marke::Platz => markt(bau, plan, &b.b),
        Marke::Bahnhofsplatz => super::werke::bahnhofsplatz(bau, plan, &b.b),
        Marke::Bahnhof => super::werke::bahnhof(bau, plan),
        // (its ground when the sidings lie: werke::gleisfeld)
        Marke::Gleis => {
            let halt = plan.halt.map(|h| (an_stelle(&plan.schienen[h.schiene].l, h.s), h));
            bau.gleiszaun(&b.b, &|p| halt.is_some_and(|((o, d), h)| skalar(minus(p, o), d).abs() < 0.5 * h.lang + 60.0));
        }
        Marke::Wallgruen => wallgruen(bau, &b.b),
        Marke::Dom => dom(bau, &b.b, u),
        Marke::Burg => burg(bau, &b.b, u),
        Marke::Schloss => schloss(bau, &b.b, u),
        Marke::Schlossgarten => schlossgarten(bau, &b.b, u),
        Marke::Kurpark => kurpark(bau, &b.b),
        Marke::Werk => super::werke::werk(bau, plan, &b.b, u),
        Marke::Zeche => super::werke::zeche(bau, plan, &b.b, u),
        Marke::Kaserne => super::werke::kaserne(bau, plan, &b.b, u),
        Marke::Halde => halde(bau, plan, &b.b),
        Marke::Wasser => {}
    }
}

/// a hill of spoil: a belt of trees round its foot, a road that winds up it, paths along its berms.  Where they stopped long ago birches and grass have all
/// of it, a cross and benches stand on its top; where they still tip its top and one flank are raw, a belt throws out what comes up
fn halde(bau: &mut Bau, plan: &Plan, b: &Block) {
    let m = innenpunkt(&b.p);
    let Some(h) = plan.a.halden.iter().min_by(|x, y| abstand2(x.m, m).total_cmp(&abstand2(y.m, m))) else { return };
    let alt = bau.ja(0.55);
    bau.grund(b.p.clone(), Grund::Wiese);
    bau.hang = true;
    let ort = |mehr: f32, w: f32| {
        let (k, r) = (h.a - h.b, (h.b + mehr).max(4.0));
        let d = richtung(w);
        plus(h.m, plus(mal(h.u, r * d.0 + k * d.0), mal(innen(h.u), r * d.1)))
    };
    let w0 = bau.z(0.0, TAU);
    let halb = 0.5 * h.hoch / 0.445;
    // (once and a half round it: the first turn to the berm, along it, then to the top)
    let bahn = |s: f32| ort(if s < 0.45 { 6.0 - (halb + 13.0) * s / 0.45 } else if s < 0.6 { -(halb + 7.0) } else { -(halb + 7.0) - (halb + 12.0) * (s - 0.6) / 0.4 }, w0 + 1.5 * TAU * s);
    let mut weg: Vec<P> = (0..=60).map(|i| bahn(i as f32 / 60.0)).collect();
    if alt {
        // (on to the round in the middle)
        let e = bahn(1.0);
        let d = einheit(minus(h.m, e));
        for i in 1..=5 {
            weg.push(mi(e, hin(h.m, d, -6.0), i as f32 / 5.0));
        }
    }
    // ---- what is raw: the top and the flank they tip over, its edge in tongues
    let kuppe = -(2.0 * halb + 8.0);
    let wf = w0 + bau.z(0.0, TAU);
    let salz = bau.rng.next_u64() as u32;
    let roh = |mehr: f32, w: f32| {
        let n = grad(3.0 * w, mehr / 24.0, salz);
        let ab = (rest(w - wf + 0.5 * TAU, TAU) - 0.5 * TAU).abs();
        mehr < kuppe + 6.0 * n || ab < 0.42 + 0.3 * n && mehr < -10.0 + 14.0 * n
    };
    if !alt {
        let ring: Vec<P> = (0..32).map(|i| { let w = i as f32 * TAU / 32.0; ort(kuppe + 4.0 * grad(3.0 * w, 0.0, salz), w) }).collect();
        bau.grund(ring, Grund::Abraum);
        let zunge = |s: f32, i: i32| { let t = i as f32 / 9.0; ort(kuppe - 6.0 + (-8.0 - kuppe + 6.0) * t, wf + s * (0.40 - 0.10 * t + 0.16 * grad(5.0 * t, s, salz))) };
        let flanke: Vec<P> = (0..=9).map(|i| zunge(-1.0, i)).chain((0..=9).rev().map(|i| zunge(1.0, i))).collect();
        bau.grund(richtig(flanke), Grund::Abraum);
    }
    // ---- its road, a path round it at the foot and one along the berm
    weg_in(bau, &weg, 2.3, Belag::Kies);
    for mehr in [9.0f32, -(halb + 3.0)] {
        let l: Vec<P> = (0..=40).map(|i| ort(mehr, i as f32 * TAU / 40.0)).collect();
        if l.iter().all(|q| drin(&b.p, *q)) {
            weg_in(bau, &l, 0.9, Belag::Kies);
        }
    }
    // ---- trees: a wood at its foot, groves up its slopes with grass between them, birch above all
    let flaeche = inhalt(&b.p).abs();
    let mut da = 0;
    for _ in 0..(flaeche * 0.04) as i32 {
        let (mehr, w) = (22.0 - (h.b + 22.0) * (1.0 - crate::noise::sqrt_fast(bau.z(0.0, 1.0))), bau.z(0.0, TAU));
        let q = ort(mehr, w);
        if da > 1100 || !drin(&b.p, q) || !alt && roh(mehr, w) || alt && (mehr < kuppe + 14.0 && grad(q.0 / 21.0, q.1 / 21.0, salz ^ 5) < 0.12 || abstand(q, h.m) < 13.0) {
            continue;
        }
        let hain = grad(q.0 / 46.0, q.1 / 46.0, salz ^ 7) + 0.4 * grad(q.0 / 15.0, q.1 / 15.0, salz ^ 9);
        let dicht = if mehr > 0.0 { 0.62 } else if hain > 0.10 { 0.55 } else if hain > -0.05 { 0.12 } else { 0.015 };
        if !bau.ja(dicht) || weg.windows(2).any(|x| lot(q, x[0], x[1]).0 < 3.9 * 3.9) {
            continue;
        }
        let art = if mehr > 0.0 { bau.einer(&[Baumart::Ahorn, Baumart::Birke, Baumart::Esche, Baumart::Eiche, Baumart::Strauch]) } else { bau.einer(&[Baumart::Birke, Baumart::Birke, Baumart::Birke, Baumart::Strauch, Baumart::Kiefer, Baumart::Erle, Baumart::Strauch]) };
        let z = if art == Baumart::Strauch { bau.z(1.6, 3.2) } else if mehr > 0.0 { bau.z(9.0, 17.0) } else if alt { bau.z(6.0, 13.0) } else { bau.z(3.0, 7.5) };
        da += i32::from(bau.baum(q, z, art));
    }
    if alt {
        // (one goes up there on Sundays)
        bau.rund(h.m, 7.0, Grund::Kies);
        for i in 0..5 {
            let q = hin(h.m, richtung(i as f32 * TAU / 5.0), 8.2);
            bau.ding(q, einheit(minus(q, h.m)), Dingart::Bank);
        }
        bau.ding(h.m, h.u, Dingart::Wegkreuz);
        bau.klein(hin(h.m, h.u, 5.5), h.u, Dingart::Schild, 0);
    } else {
        let d = richtung(wf);
        let d = einheit(plus(mal(h.u, d.0), mal(innen(h.u), d.1)));
        bau.eben_hin(hin(h.m, d, 2.0), mal(d, -1.0), Dingart::Foerderband, 1);
        for (x, y, a, w) in [(13.0f32, 0.0f32, Dingart::Haufen, 10u16), (0.0, 17.5, Dingart::Haufen, 10), (-9.0, -11.0, Dingart::Haufen, 2)] {
            bau.eben_hin(hin(hin(h.m, d, x), innen(d), y), d, a, w);
        }
        for (x, y, a) in [(5.0f32, -9.0f32, Dingart::Bagger), (-12.0, 4.0, Dingart::Lastwagen), (-13.0, 9.0, Dingart::Buerocontainer)] {
            bau.klein(hin(hin(h.m, d, x), innen(d), y), innen(d), a, 0);
        }
    }
    bau.hang = false;
}

fn markt(bau: &mut Bau, plan: &Plan, b: &Block) {
    let Some(f) = baufeld(b) else { return };
    let k = kasten(&f.p);
    let c = bau.c;
    let g = bau.einer(&[Grund::Pflaster, Grund::Pflaster, Grund::Verbund]);
    bau.grund(f.p.clone(), g);
    let haupt = plan.marken.iter().find(|m| m.1 == Marke::Markt).is_some_and(|m| drin(&m.0, k.m));
    // ---- the town hall: in the middle of a large square, else at its short end
    let mut da = false;
    if haupt && k.kurz > 30.0 && k.lang > 46.0 {
        let mut kl = if bau.ja(0.7) { alt(&c, &mut bau.rng) } else { gruenderzeit(&c, &mut bau.rng) };
        kl.hoch = 4.2;
        if kl.dach == Dachform::Flach {
            kl.dach = Dachform::Walm;
        }
        let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
        let geschosse = if c.gross { 3 } else { 2 };
        for f2 in [1.0f32, 0.8, 0.64] {
            let (l, t) = ((0.62 * k.kurz).min(34.0) * f2, 13.5 * f2);
            let h = mal(k.u, -s);
            let mut x = Riss::neu(hin(k.m, k.u, s * (0.5 * k.lang - t - 5.0)), h, kl);
            let q = x.fluegel((-0.5 * l, 0.5 * l), (0.0, t), geschosse);
            q.merkmale |= merkmal::TUER | merkmal::ARKADE | merkmal::ZIERGIEBEL;
            let e = q.traufe();
            if bau.ja(0.7) {
                let q = x.turm(0.0, 2.6, 5.6, e + 11.0, Dachform::Zelt, 7.5, false);
                q.merkmale = merkmal::UHR;
            } else {
                let q = x.aufsatz((-1.6, 1.6), (0.5 * t - 1.6, 0.5 * t + 1.6), e + 4.0, 5.0, Dachform::Zelt, 4.0);
                q.merkmale = merkmal::UHR;
            }
            let reihe = bau.neue_reihe();
            if bau.stelle(&f.p, Hausart::Rathaus, &x, reihe, 0.5, 1.0) {
                da = true;
                break;
            }
        }
    }
    platz_ausstatten(bau, &f.p, &k, haupt, da);
}

/// how a town's kind uses its squares
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Platzart {
    /// stalls in rows under awnings, a well, limes along the edge, chairs before the houses
    Markt,
    /// lawns between paths that cross, beds, a fountain, avenues along its sides
    Gruen,
    /// slabs, a basin, trees in a grid, a kiosk
    Neu,
    /// gravel under two rows of trees all round, paths of slabs that cross at a monument, lawns or stalls between
    Karree,
    /// cobbles for carts: cars in rows, a few trees, a monument
    Werktag,
}

fn platz_ausstatten(bau: &mut Bau, p: &[P], k: &Kasten, haupt: bool, rathaus: bool) {
    use Ortstyp as O;
    let art = match bau.c.typ {
        O::Residenz | O::Kurort | O::Gartenstadt => Platzart::Gruen,
        O::Metropole | O::Wiederaufbau => Platzart::Neu,
        O::Planstadt | O::Festungsstadt | O::Garnisonsstadt => if haupt && !bau.zelle_ja(21, 0.4) { Platzart::Karree } else { Platzart::Markt },
        O::Zechenstadt | O::Werkstadt | O::Eisenbahnstadt => Platzart::Werktag,
        O::Blockstadt => if haupt { Platzart::Markt } else { Platzart::Gruen },
        _ => if haupt { Platzart::Markt } else { if bau.ja(0.5) { Platzart::Werktag } else { Platzart::Markt } },
    };
    let v = innen(k.u);
    let (hl, hb) = (0.5 * k.lang, 0.5 * k.kurz);
    // (a place in the square's own frame: shares of its half sides; what lies in it, off its edge)
    let ort = |x: f32, y: f32| hin(hin(k.m, k.u, x * hl), v, y * hb);
    let gut = |bau: &Bau, q: P, rand: f32| drin(p, q) && rand_abstand(p, q) > rand && !bau.im_haus(q, 1.2);
    // (a round square: what would fill a rectangle's corners moves in)
    let eng = if p.len() > 8 { 0.72 } else { 1.0 };
    let ort = |x: f32, y: f32| ort(eng * x, eng * y);
    let feld = |bau: &mut Bau, x: [f32; 2], y: [f32; 2], g: Grund| {
        let e = vec![ort(x[0], y[0]), ort(x[1], y[0]), ort(x[1], y[1]), ort(x[0], y[1])];
        if e.iter().all(|q| drin(p, *q)) {
            bau.grund(richtig(e), g);
        }
    };
    // ---- the edge: trees in rows, lamps, benches (`reihen` rows of trees)
    let rand = |bau: &mut Bau, reihen: i32, je: f32, baum: Baumart, bank: f32| {
        for r in 0..reihen.max(1) {
            let Some(q) = gleich_einruecken(p, 2.8 + 6.0 * r as f32) else { return };
            for l in zu_linien(&q) {
                let n = (abstand(l.0, l.1) / je) as i32;
                for i in 1..n {
                    let e = mi(l.0, l.1, i as f32 / n as f32);
                    let h = innen(einheit(minus(l.1, l.0)));
                    if reihen > 0 && (i % 4 != 0 || r > 0) {
                        let z = bau.z(8.0, 12.0);
                        bau.baum(e, z, baum);
                    } else if r == 0 && i % 2 == 0 {
                        bau.ding(e, h, Dingart::Laterne);
                    }
                    if r == 0 && bau.ja(bank) {
                        bau.ding(hin(hin(e, h, 2.0), innen(h), 0.4 * je), h, Dingart::Bank);
                    }
                }
            }
        }
    };
    match art {
        Platzart::Markt => {
            // (light slabs in a frame and across, cobbles between)
            if bau.zelle_ja(22, 0.7) {
                feld(bau, [-0.80, 0.80], [-0.72, 0.72], Grund::Platten);
                let nx = ((1.6 * hl / 15.0) as i32).max(2);
                let ny = ((1.44 * hb / 15.0) as i32).max(1);
                let (rx, ry) = (0.7 / hl, 0.7 / hb);
                for i in 0..nx {
                    for j in 0..ny {
                        let (x, y) = (-0.80 + 1.6 * i as f32 / nx as f32, -0.72 + 1.44 * j as f32 / ny as f32);
                        feld(bau, [x + rx, x + 1.6 / nx as f32 - rx], [y + ry, y + 1.44 / ny as f32 - ry], Grund::Pflaster);
                    }
                }
            }
            if gut(bau, k.m, 4.0) {
                let a = if bau.zelle_ja(23, 0.7) { Dingart::Brunnen } else { Dingart::Denkmal };
                bau.ding(k.m, k.u, a);
            }
            // (rows of stalls back to back with lanes between, a gap round the well)
            let voll = if haupt { 0.86 } else { 0.5 };
            let reihen = ((1.2 * hb / 9.5) as i32).clamp(1, 7);
            let mut zahl = 0;
            for r in 0..reihen {
                let y = (r as f32 - 0.5 * (reihen - 1) as f32) * 9.5;
                let mut x = -0.70 * hl;
                while x < 0.70 * hl && zahl < 110 {
                    for s in [-1.0f32, 1.0] {
                        let q = hin(hin(k.m, k.u, x), v, y + s * 1.9);
                        if x * x + y * y > 49.0 && gut(bau, q, 7.0) && bau.ja(voll) {
                            bau.ding(q, mal(v, s), Dingart::Marktstand);
                            bau.belegen(super::bau::Kiste { m: q, u: k.u, a: 1.9, b: 2.0, reihe: 0 });
                            zahl += 1;
                        }
                    }
                    x += if (((x + hl) / 3.6) as i32) % 6 == 5 { 7.4 } else { 3.6 };
                }
            }
            // (chairs under umbrellas before the houses)
            if let Some(q) = gleich_einruecken(p, 3.4) {
                for l in zu_linien(&q) {
                    let n = (abstand(l.0, l.1) / 13.0) as i32;
                    for i in 0..n {
                        if bau.ja(0.34) {
                            let e = mi(l.0, l.1, (i as f32 + 0.5) / n as f32);
                            for s in [-2.1f32, 2.1] {
                                bau.ding(hin(e, einheit(minus(l.1, l.0)), s), k.u, Dingart::Sonnenschirm);
                            }
                        }
                    }
                }
            }
            let baum = if bau.zelle_ja(24, 0.6) { Baumart::Linde } else { Baumart::Kastanie };
            rand(bau, i32::from(bau.zelle_ja(25, 0.55)), 9.5, baum, 0.2);
            // (what the stalls leave, all of one too narrow for them: groves, bicycles, tables, on lesser squares cars)
            super::vorplatz::ausstatten(bau, p, k.u, !haupt);
        }
        Platzart::Gruen => {
            bau.grund(p.to_vec(), Grund::Kies);
            for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                // (four lawns, a bed in each, hedges round them)
                let e: Vec<P> = [(0.10, 0.14), (0.80, 0.14), (0.80, 0.74), (0.10, 0.74)].iter().map(|q: &(f32, f32)| ort(x * q.0, y * q.1)).collect();
                if e.iter().all(|q| drin(p, *q)) && !bau.im_haus(schwerpunkt(&e), 6.0) {
                    let e = richtig(e);
                    bau.grund(e.clone(), Grund::Rasen);
                    if let Some(i) = gleich_einruecken(&e, (0.2 * hb).clamp(2.0, 9.0)) {
                        bau.grund(i, Grund::Garten);
                    }
                    bau.zaun(super::plan::zu(&e), Zaunart::Hecke, 0.6);
                    let z = bau.z(7.0, 11.0);
                    let b = bau.einer(&[Baumart::Linde, Baumart::Kastanie, Baumart::Ahorn]);
                    bau.baum(ort(x * 0.68, y * 0.62), z, b);
                }
            }
            if gut(bau, k.m, 4.0) {
                bau.ding(k.m, k.u, Dingart::Brunnen);
                for s in [-1.0f32, 1.0] {
                    bau.ding(hin(k.m, k.u, 6.0 * s), mal(k.u, -s), Dingart::Bank);
                    bau.ding(hin(k.m, v, 6.0 * s), mal(v, -s), Dingart::Bank);
                }
            }
            rand(bau, 1, 8.5, Baumart::Linde, 0.45);
        }
        Platzart::Neu => {
            bau.grund(p.to_vec(), Grund::Platten);
            feld(bau, [-0.62, 0.02], [-0.44, 0.44], Grund::Beton);
            // (a long basin at one side, trees in a grid at the other)
            let becken = [ort(-0.52, -0.16), ort(-0.10, -0.16), ort(-0.10, 0.16), ort(-0.52, 0.16)];
            if becken.iter().all(|q| gut(bau, *q, 5.0)) {
                // (a sheet of dark water, no pool)
                bau.grund(richtig(becken.to_vec()), Grund::Teich);
                // (a kerb of stone round it, low enough to sit on)
                bau.zaun(super::plan::zu(&richtig(becken.to_vec())), Zaunart::Mauer, 0.45);
                bau.belegen(super::bau::Kiste { m: ort(-0.31, 0.0), u: k.u, a: 0.21 * hl, b: 0.16 * hb, reihe: 0 });
                for s in [-1.0f32, 1.0] {
                    for i in 0..3 {
                        bau.ding(ort(-0.48 + 0.17 * i as f32, 0.26 * s), mal(v, -s), Dingart::Bank);
                    }
                }
            }
            let (nx, ny) = (((0.62 * hl / 8.5) as i32).clamp(1, 7), ((1.2 * hb / 8.5) as i32).clamp(1, 7));
            for i in 0..=nx {
                for j in 0..=ny {
                    let q = ort(0.16 + 0.62 * i as f32 / nx as f32, -0.6 + 1.2 * j as f32 / ny as f32);
                    if gut(bau, q, 5.0) {
                        bau.baum(q, 8.0, Baumart::Ahorn);
                        if (i + j) % 3 == 0 {
                            bau.ding(hin(q, k.u, 3.6), k.u, Dingart::Bank);
                        }
                    }
                }
            }
            for (x, y, a) in [(0.06f32, -0.7f32, Dingart::Kiosk), (0.05, 0.72, Dingart::Kiosk), (-0.72, 0.6, Dingart::Denkmal), (-0.78, -0.7, Dingart::Litfasssaeule), (0.9, 0.0, Dingart::Haltestelle), (-0.7, -0.35, Dingart::Fahrraeder), (-0.7, 0.2, Dingart::Fahrraeder)] {
                if gut(bau, ort(x, y), 2.5) {
                    bau.ding(ort(x, y), if y > 0.0 { mal(v, -1.0) } else { v }, a);
                }
            }
            rand(bau, 0, 12.0, Baumart::Ahorn, 0.0);
            // (no plain of slabs round them)
            super::vorplatz::ausstatten(bau, p, k.u, false);
        }
        Platzart::Karree => {
            bau.grund(p.to_vec(), Grund::Kies);
            // (paths of slabs cross in the middle; between them lawns, or gravel where a market stands)
            let (wx, wy) = (2.6 / hl, 2.6 / hb);
            feld(bau, [-0.70, 0.70], [-wy, wy], Grund::Platten);
            feld(bau, [-wx, wx], [-0.62, 0.62], Grund::Platten);
            let markt = bau.zelle_ja(26, 0.5);
            for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                if !markt {
                    feld(bau, [x * (wx + 0.6 / hl), x * 0.68], [y * (wy + 0.6 / hb), y * 0.60], Grund::Rasen);
                    continue;
                }
                let n = ((0.5 * hl / 3.6) as i32).min(9);
                for i in 0..n {
                    for s in [-1.0f32, 1.0] {
                        let q = hin(hin(k.m, k.u, x * (0.12 * hl + 6.0 + 3.6 * i as f32)), v, y * 0.36 * hb + 1.9 * s);
                        if gut(bau, q, 13.0) && bau.ja(0.78) {
                            bau.ding(q, mal(v, s), Dingart::Marktstand);
                        }
                    }
                }
            }
            feld(bau, [-7.0 / hl, 7.0 / hl], [-7.0 / hb, 7.0 / hb], Grund::Platten);
            if gut(bau, k.m, 4.0) {
                bau.ding(k.m, k.u, Dingart::Denkmal);
                for (x, y) in [(-5.0f32, -5.0f32), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)] {
                    let q = hin(hin(k.m, k.u, x), v, y);
                    bau.ding(q, einheit(minus(k.m, q)), Dingart::Bank);
                }
            }
            rand(bau, 2, 8.0, Baumart::Linde, 0.3);
        }
        Platzart::Werktag => {
            // (cars in rows on one half, the other open; a few trees)
            let e = [ort(-0.78, -0.62), ort(-0.05, -0.62), ort(-0.05, 0.62), ort(-0.78, 0.62)];
            if e.iter().all(|q| gut(bau, *q, 3.0)) && !bau.im_haus(ort(-0.4, 0.0), 6.0) {
                parkplatz(bau, richtig(e.to_vec()), 0.55);
            }
            // (the other: a lawn with a monument and benches round it, or on market days a few stalls and tables before the kiosk)
            let markt = bau.zelle_ja(27, 0.55);
            if markt {
                feld(bau, [0.06, 0.80], [-0.52, 0.52], Grund::Platten);
                let n = ((0.62 * hl / 3.6) as i32).clamp(2, 9);
                for i in 0..n {
                    for (y, s) in [(-0.30f32, -1.0f32), (-0.02, 1.0)] {
                        let q = ort(0.12 + 0.62 * (i as f32 + 0.5) / n as f32, y);
                        if gut(bau, q, 5.0) && bau.ja(0.72) {
                            bau.ding(q, mal(v, s), Dingart::Marktstand);
                        }
                    }
                }
                for i in 0..4 {
                    let q = ort(0.30 + 0.13 * i as f32, 0.40);
                    if gut(bau, q, 3.0) {
                        bau.ding(q, k.u, if i % 2 == 0 { Dingart::Picknicktisch } else { Dingart::Sonnenschirm });
                    }
                }
            } else {
                feld(bau, [0.10, 0.76], [-0.50, 0.50], Grund::Rasen);
                feld(bau, [0.42 - 5.0 / hl, 0.42 + 5.0 / hl], [-5.0 / hb, 5.0 / hb], Grund::Platten);
                if gut(bau, ort(0.42, 0.0), 4.0) {
                    let m = ort(0.42, 0.0);
                    bau.ding(m, k.u, if bau.zelle_ja(28, 0.7) { Dingart::Denkmal } else { Dingart::Brunnen });
                    for d in [k.u, mal(k.u, -1.0), v, mal(v, -1.0)] {
                        bau.ding(hin(m, d, 4.2), mal(d, -1.0), Dingart::Bank);
                    }
                }
            }
            for (x, y, a) in [(0.8f32, -0.7f32, Dingart::Haltestelle), (0.8, 0.7, Dingart::Kiosk), (0.2, 0.72, Dingart::Litfasssaeule), (0.25, -0.75, Dingart::Fahrraeder), (0.62, 0.74, Dingart::Fahrraeder), (0.70, 0.62, Dingart::Muelleimer), (0.12, -0.66, Dingart::Telefonzelle)] {
                if gut(bau, ort(x, y), 2.5) {
                    bau.ding(ort(x, y), mal(v, if y > 0.0 { -1.0 } else { 1.0 }), a);
                }
            }
            for i in -2i32..=2 {
                for s in [-0.60f32, 0.60] {
                    let q = ort(0.42 + 0.16 * i as f32, s);
                    if gut(bau, q, 3.0) {
                        let z = bau.z(7.0, 11.0);
                        bau.baum(q, z, Baumart::Ahorn);
                    }
                }
            }
            rand(bau, 0, 12.0, Baumart::Ahorn, 0.12);
            // (the box these places are measured in reaches over a square of three corners: what is left of the square itself is filled as well)
            super::vorplatz::ausstatten(bau, p, k.u, true);
        }
    }
    let _ = rathaus;
}

fn wallgruen(bau: &mut Bau, b: &Block) {
    let Some(f) = baufeld(b) else { return };
    // (before a fortress nothing stands: a field of fire)
    if bau.c.typ == Ortstyp::Festungsstadt {
        bau.grund(f.p.clone(), Grund::Wiese);
        bau.baeume_in(&f.p, 3.0, 2);
        return;
    }
    bau.grund(f.p.clone(), Grund::Park);
    // (a walk under two rows of trees along the outer ring, what is left of the moat inside)
    let art = bau.einer(&[Baumart::Linde, Baumart::Kastanie, Baumart::Ahorn]);
    let aussen_s: Vec<&super::parzellen::Seite> = f.seiten.iter().filter(|s| matches!(s.typ, RING | ALLEE | GRUENDER)).collect();
    for s in aussen_s {
        if s.lang < 30.0 {
            continue;
        }
        let l = gleichmaessig(&s.p, 10.5);
        let (a, w, c) = (daneben(&l, 3.5), daneben(&l, 7.0), daneben(&l, 10.5));
        weg_in(bau, &duenn(&w, 0.4), 1.7, Belag::Kies);
        for q in a.iter().chain(&c) {
            if drin(&f.p, *q) {
                let h = bau.z(11.0, 16.0);
                bau.baum(*q, h, art);
            }
        }
        if bau.zelle_ja(3, 0.6) {
            // (a piece of water)
            let t = daneben(&l, 24.0);
            let t2 = daneben(&l, 34.0);
            let n = t.len();
            if n > 6 {
                let (i, j) = (n / 5, n - n / 5);
                let p: Vec<P> = t[i..j].iter().copied().chain(t2[i..j].iter().rev().copied()).collect();
                if p.len() > 4 && p.iter().all(|q| drin(&f.p, *q) && rand_abstand(&f.p, *q) > 3.0) && inhalt(&p).abs() > 200.0 {
                    for w in t[i..j].windows(2).zip(t2[i..j].windows(2)) {
                        let m = mi(mi(w.0[0], w.0[1], 0.5), mi(w.1[0], w.1[1], 0.5), 0.5);
                        let u = einheit(minus(w.0[1], w.0[0]));
                        bau.belegen(super::bau::Kiste { m, u, a: 6.0, b: 6.0, reihe: 0 });
                    }
                    bau.grund(richtig(p), Grund::Teich);
                }
            }
        }
        for q in w.iter().step_by(5) {
            let h = einheit(minus(*q, l[0]));
            bau.ding(hin(*q, innen(h), 1.9), h, Dingart::Bank);
        }
    }
    bau.baeume_in(&f.p, 40.0, 2);
}

fn dom(bau: &mut Bau, b: &Block, ost: P) {
    let Some(f) = baufeld(b) else { return };
    bau.grund(f.p.clone(), Grund::Pflaster);
    let c = bau.c;
    let k = kasten(&f.p);
    let westen = mal(ost, -1.0);
    let m = innenpunkt(&f.p);
    let mut gross = if c.gross { 1.75 } else { 1.25 };
    let samen = bau.rng.next_u64();
    let reihe = bau.neue_reihe();
    let art = bau.einer(&[2u8, 2, 2, 3, 1]);
    for _ in 0..9 {
        let mut x = kirche(&c, &mut crate::rng::Rng::new(samen), m, westen, gross, art);
        // (its cloister on the south side)
        let s = if x.u().1 > 0.0 { 1.0f32 } else { -1.0 };
        let kl = x.k;
        let (a, w) = (11.0 * gross, 5.0 * gross);
        x.k = Kleid { hoch: 4.2, dach: Dachform::Pult, steil: 0.4, ..kl };
        let u0 = 13.0 * gross;
        let q = |a: f32, b: f32| { let (a, b) = (s * a, s * b); (a.min(b), a.max(b)) };
        x.mit(q(u0, u0 + a + 2.0 * w), (14.0 * gross, 14.0 * gross + w), 2, true).merkmale = merkmal::ARKADE;
        x.mit(q(u0, u0 + a + 2.0 * w), (14.0 * gross + w + a, 14.0 * gross + 2.0 * w + a), 2, true).merkmale = merkmal::ARKADE;
        x.mit(q(u0 + a + w, u0 + a + 2.0 * w), (14.0 * gross + w - 0.1, 14.0 * gross + w + a + 0.1), 2, false).merkmale = merkmal::ARKADE;
        mittig(&mut x, m);
        if bau.stelle(&f.p, Hausart::Kirche, &x, reihe, 1.0, 1.5) {
            break;
        }
        x.t.truncate(x.t.len() - 3);
        mittig(&mut x, m);
        if bau.stelle(&f.p, Hausart::Kirche, &x, reihe, 1.0, 1.5) {
            break;
        }
        gross *= 0.88;
    }
    // ---- the canons' houses along the edge
    for s in &f.seiten {
        let n = (s.lang / 24.0) as i32;
        for i in 0..n {
            let (o, d) = an_stelle(&s.p, (i as f32 + 0.5) * s.lang / n as f32);
            let kl = alt(&c, &mut bau.rng);
            let mut x = Riss::neu(hin(o, innen(d), 10.0), innen(d), kl);
            x.fluegel((-7.0, 7.0), (0.0, 9.5), 2).merkmale |= merkmal::TUER;
            bau.stelle(&f.p, Hausart::Wohnhaus, &x, 0, 0.3, 6.0);
        }
    }
    bau.baeume_in(&f.p, 26.0, 1);
    let _ = k;
}

fn burg(bau: &mut Bau, b: &Block, u: P) {
    let Some(f) = baufeld(b) else { return };
    bau.hang = true;
    let c = bau.c;
    let m = innenpunkt(&f.p);
    bau.grund(f.p.clone(), Grund::Wiese);
    let k = kasten(&f.p);
    if let Some(q) = gleich_einruecken(&f.p, 0.16 * k.kurz) {
        bau.grund(q.clone(), Grund::Hof);
        // ---- the wall, towers at its bends, the gate
        let tor = q.iter().copied().min_by(|a, b| skalar(*b, aussen(u)).total_cmp(&skalar(*a, aussen(u)))).unwrap_or(m);
        let mut ring = q.clone();
        ring.push(q[0]);
        let ganz = bogenmass(&ring);
        let s_tor = an_linie(&ring, tor).1;
        let l = super::plan::teile_wo(&ring, 1.0, &|p| abstand(p, tor) > 3.4);
        for t in l {
            bau.zaun(duenn(&t, 0.2), Zaunart::Stadtmauer, 7.5);
        }
        let stein = Kleid { fassade: Fassade::Bruchstein, farbe: 4, dach: Dachform::Zelt, dachfarbe: c.dachfarbe(&mut bau.rng), hoch: 3.6, steil: 1.4, merkmale: 0 };
        let rund = bau.ja(0.6);
        let n = 4 + bau.wurf(3) as i32;
        for i in 0..n {
            let s = rest(s_tor + ganz * (i as f32 + 0.5) / n as f32, ganz);
            let (p, d) = an_stelle(&ring, s);
            let mut x = Riss::neu(p, aussen(d), stein);
            let h = bau.z(10.0, 15.0);
            x.turm(0.0, 0.0, 6.6, h, Dachform::Zelt, 5.0, rund);
            bau.haus(Hausart::Mauerturm, &x.t, 0, 0.0, 0.0);
        }
        let (_, d) = an_stelle(&ring, s_tor);
        let mut x = Riss::neu(tor, aussen(d), stein);
        x.turm(-5.6, 0.0, 5.6, 12.0, Dachform::Zelt, 5.0, rund);
        x.turm(5.6, 0.0, 5.6, 12.0, Dachform::Zelt, 5.0, rund);
        bau.haus(Hausart::Stadttor, &x.t, 0, 0.0, 0.0);
        // ---- the keep, the hall, a chapel, stables
        let mut x = Riss::neu(m, k.u, stein);
        let h = bau.z(22.0, 32.0);
        x.turm(0.0, 0.0, bau.z(8.0, 11.0), h, Dachform::Zelt, 7.0, bau.zelle_ja(9, 0.5)).merkmale |= merkmal::FENSTERLOS;
        bau.stelle(&q, Hausart::Burg, &x, 0, 0.0, 1.0);
        let mut kl = alt(&c, &mut bau.rng);
        kl.fassade = Fassade::Bruchstein;
        kl.dach = Dachform::Sattel;
        for (i, l) in zu_linien(&q).into_iter().enumerate() {
            let lang = abstand(l.0, l.1);
            if lang < 11.0 {
                continue;
            }
            let d = einheit(minus(l.1, l.0));
            let t = 9.0;
            let mut x = Riss::neu(hin(mi(l.0, l.1, 0.5), innen(d), t + 1.5), innen(d), kl);
            // (at a sharp bend the wall's next side leans in: the hall ends before it)
            let mut a = 0.44 * lang;
            let nah = |a: f32| ring.windows(2).any(|w| { let n = (abstand(w[0], w[1]) / 0.3) as i32 + 1; (0..=n).any(|i| { let q = minus(mi(w[0], w[1], i as f32 / n as f32), x.o); skalar(q, d).abs() < a + 0.95 && (-0.95..t + 0.95).contains(&-skalar(q, innen(d))) }) });
            while a > 5.0 && nah(a) {
                a -= 0.25;
            }
            x.fluegel((-a, a), (0.0, t), if i % 3 == 0 { 3 } else { 2 }).merkmale |= merkmal::TUER;
            if abstand(x.o, tor) > 16.0 {
                bau.stelle(&f.p, Hausart::Burg, &x, 0, 0.0, 0.5);
            }
        }
        // (the way up)
        weg_in(bau, &[tor, hin(tor, aussen(d), 22.0)], 2.2, Belag::Kopfstein);
        let mast = hin(m, k.u, 9.0);
        bau.ding(mast, k.u, Dingart::Fahnenmast);
    }
    bau.baeume_in(&f.p, 70.0, 2);
    bau.hang = false;
}

/// the palace: its court open to the town (aussen(u)), its long side to the garden
fn schloss(bau: &mut Bau, b: &Block, u: P) {
    let Some(f) = baufeld(b) else { return };
    let h = aussen(u);
    let k = kasten_in(&f.p, u);
    let (lang, tief) = if skalar(k.u, u).abs() > 0.7 { (k.lang, k.kurz) } else { (k.kurz, k.lang) };
    let c = bau.c;
    bau.grund(f.p.clone(), Grund::Rasen);
    let mut kl = gruenderzeit(&c, &mut bau.rng);
    kl.fassade = bau.einer(&[Fassade::Putz, Fassade::Putz, Fassade::Sandstein]);
    kl.dach = bau.einer(&[Dachform::Mansarde, Dachform::Walm]);
    kl.steil = 0.6;
    kl.hoch = 4.6;
    let o = hin(k.m, h, 0.5 * tief - 6.0);
    let mut x = Riss::neu(o, h, kl);
    let (l, t) = (0.86 * lang, tief - 10.0);
    let w = 15.0;
    x.fluegel((-0.5 * l, 0.5 * l), (t - w, t), 3).merkmale |= merkmal::TUER;
    x.seite((-0.5 * l, -0.5 * l + w), (12.0, t - w + 0.2), 2, true);
    x.seite((0.5 * l - w, 0.5 * l), (12.0, t - w + 0.2), 2, false);
    let q = x.mit((-9.0, 9.0), (t - w - 3.0, t + 3.0), 3, false);
    q.merkmale |= merkmal::ZIERGIEBEL | merkmal::TUER;
    q.dachhoch = 6.0;
    for s in [-1.0f32, 1.0] {
        let q = x.fluegel((s * (0.5 * l - 0.5 * w) - 5.5, s * (0.5 * l - 0.5 * w) + 5.5), (0.0, 11.0), 1);
        q.dach = Dachform::Zelt;
        q.dachhoch = 5.0;
    }
    if bau.ja(0.5) {
        let q = x.aufsatz((-3.5, 3.5), (t - 0.5 * w - 3.5, t - 0.5 * w + 3.5), 15.0, 9.0, Dachform::Kuppel, 5.0);
        q.merkmale = merkmal::UHR;
    }
    let reihe = bau.neue_reihe();
    if !bau.stelle(&f.p, Hausart::Schloss, &x, reihe, 0.5, 1.0) {
        x.t.truncate(1);
        bau.stelle(&f.p, Hausart::Schloss, &x, reihe, 0.0, 1.0);
    }
    // ---- the court
    let hof = eckig(x.ort(0.0, 0.5 * (t - w)), u, l - 2.0 * w - 4.0, t - w - 4.0);
    bau.grund(hof.to_vec(), Grund::Kies);
    // (gravel is as wide as carriages need it: the drive in the middle, a round about the fountain, a strip along the wings; lawns fill the rest,
    // as many as the court is large)
    let brunnen = 0.42 * (t - w);
    bau.ding(x.ort(0.0, brunnen), h, Dingart::Brunnen);
    let teile = |v: f32, b: f32| -> Vec<(f32, f32)> {
        let n = ((b - v + 4.0) / 38.0) as i32 + 1;
        let je = (b - v + 4.0) / n as f32;
        (0..n).map(|i| (v + i as f32 * je, v + (i + 1) as f32 * je - 4.0)).collect()
    };
    let mut reihen = teile(9.0, brunnen - 6.0);
    reihen.extend(teile(brunnen + 6.0, t - w - 13.0));
    for s in [-1.0f32, 1.0] {
        bau.ding(x.ort(s * 5.0, 2.0), h, Dingart::Laterne);
        for (d0, d1) in &reihen {
            for (u0, u1) in teile(6.0, 0.5 * l - w - 8.0) {
                if d1 - d0 < 6.0 || u1 - u0 < 6.0 {
                    continue;
                }
                let m = x.ort(s * 0.5 * (u0 + u1), 0.5 * (d0 + d1));
                let q = eckig(m, u, u1 - u0, d1 - d0);
                bau.grund(q.to_vec(), Grund::Rasen);
                bau.zaun(super::plan::zu(&q), Zaunart::Hecke, 0.6);
                // (a bed in each lawn, clipped trees at its corners)
                bau.grund(eckig(m, u, 0.55 * (u1 - u0), 0.5 * (d1 - d0)).to_vec(), Grund::Garten);
                for e in &q {
                    bau.baum(mi(*e, m, 0.14), 5.5, Baumart::Linde);
                }
            }
        }
        // (tubs and benches along the wings)
        let n = ((t - w) / 9.0).max(4.0) as i32;
        for i in 0..n {
            let q = x.ort(s * (0.5 * l - w - 4.2), (0.10 + 0.80 * i as f32 / (n - 1) as f32) * (t - w));
            if i % 2 == 0 { bau.ding(q, mal(u, -s), Dingart::Bank); } else { bau.ding(q, u, Dingart::Blumenkuebel); }
        }
    }
    bau.zaun(vec![x.ort(-0.36 * l, 1.0), x.ort(-4.0, 1.0)], Zaunart::Gelaender, 2.4);
    bau.zaun(vec![x.ort(4.0, 1.0), x.ort(0.36 * l, 1.0)], Zaunart::Gelaender, 2.4);
}

fn schlossgarten(bau: &mut Bau, b: &Block, u: P) {
    let Some(f) = baufeld(b) else { return };
    let h = aussen(u);
    let (lo, hi) = f.p.iter().fold((f32::MAX, f32::MIN), |s, q| (s.0.min(skalar(*q, h)), s.1.max(skalar(*q, h))));
    let (l0, l1) = f.p.iter().fold((f32::MAX, f32::MIN), |s, q| (s.0.min(skalar(*q, u)), s.1.max(skalar(*q, u))));
    let (tief, breit) = (hi - lo, l1 - l0);
    let ort = |x: f32, d: f32| plus(mal(u, 0.5 * (l0 + l1) + x), mal(h, hi - d));
    bau.grund(f.p.clone(), Grund::Rasen);
    // ---- the parterre: beds beside the middle axis
    let halb = 0.5 * breit;
    let n = ((0.4 * tief / 38.0) as i32).max(2);
    for i in 0..n {
        let d = 14.0 + (i as f32 + 0.5) * 38.0;
        for s in [-1.0f32, 1.0] {
            for (x, w) in [(0.22f32, 0.26f32), (0.56, 0.26)] {
                let q = eckig(ort(s * x * halb, d), u, w * halb, 30.0);
                bau.grund(q.to_vec(), if (i + (x > 0.3) as i32) % 2 == 0 { Grund::Garten } else { Grund::Nutzgarten });
                if i % 2 == 0 {
                    bau.zaun(super::plan::zu(&q), Zaunart::Hecke, 0.7);
                }
            }
        }
    }
    let ende = 14.0 + n as f32 * 38.0;
    weg_in(bau, &[ort(0.0, 0.0), ort(0.0, tief)], 4.0, Belag::Kies);
    for x in [-0.39f32, 0.39, -0.78, 0.78] {
        weg_in(bau, &[ort(x * halb, 2.0), ort(x * halb, tief - 2.0)], 1.8, Belag::Kies);
    }
    for d in [8.0, ende + 6.0, tief - 6.0] {
        weg_in(bau, &[ort(-0.94 * halb, d), ort(0.94 * halb, d)], 2.0, Belag::Kies);
    }
    // ---- a basin, a canal, avenues of clipped limes
    let r = (0.10 * breit).clamp(9.0, 26.0);
    let bm = ort(0.0, ende + 12.0 + r);
    // (24 corners: a basin with a kerb, no bank; belaege.rs)
    let rund: Vec<P> = (0..24).map(|i| hin(bm, richtung(i as f32 * TAU / 24.0), r)).collect();
    bau.zaun(super::plan::zu(&rund), Zaunart::Mauer, 0.45);
    bau.grund(rund, Grund::Teich);
    bau.belegen(super::bau::Kiste { m: bm, u, a: r, b: r, reihe: 0 });
    bau.b.dinge.push(Ding { x: bm.0, z: bm.1, hin: h, art: Dingart::Brunnen, wurf: 1 });
    if tief > ende + 90.0 && bau.ja(0.6) {
        let (a, e) = (ende + 24.0 + 2.0 * r, tief - 22.0);
        if e - a > 30.0 {
            let m = ort(0.0, 0.5 * (a + e));
            let q = eckig(m, h, e - a, 0.6 * r).to_vec();
            bau.zaun(super::plan::zu(&q), Zaunart::Mauer, 0.45);
            bau.grund(q, Grund::Teich);
            bau.belegen(super::bau::Kiste { m, u: h, a: 0.5 * (e - a), b: 0.3 * r, reihe: 0 });
        }
    }
    for x in [-0.86f32, -0.70, 0.70, 0.86] {
        reihe_baeume(bau, ort(x * halb, 10.0), ort(x * halb, tief - 8.0), 8.0, Baumart::Linde, 11.0);
    }
    let salz = bau.rng.next_u64() as u32;
    for _ in 0..(breit * (tief - ende) / 110.0) as i32 {
        let (x, d) = (bau.z(-0.95, 0.95) * halb, bau.z(ende + 20.0, tief - 10.0));
        if x.abs() > 0.16 * halb && (x.abs() - 0.39 * halb).abs() > 4.0 && (x.abs() - 0.78 * halb).abs() > 4.0 && grad(x / 30.0, d / 30.0, salz) > -0.3 {
            bau.irgendein_baum(ort(x, d), 2);
        }
    }
    let kl = Kleid { fassade: Fassade::Putz, farbe: 2, dach: Dachform::Mansarde, dachfarbe: 9, hoch: 5.0, steil: 0.6, merkmale: merkmal::TUER | merkmal::ARKADE };
    let mut x = Riss::neu(ort(0.62 * halb, ende + 16.0), h, kl);
    x.fluegel((-0.24 * halb, 0.24 * halb), (0.0, 10.0), 1);
    bau.stelle(&f.p, Hausart::Museum, &x, 0, 0.0, 1.0);
}

fn kurpark(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    let c = bau.c;
    let mut k = gruenderzeit(&c, &mut bau.rng);
    k.hoch = 4.6;
    k.dach = Dachform::Mansarde;
    k.fassade = Fassade::Putz;
    // (the pump room and the great hotel by the street, the park behind: they first, the paths keep off them)
    let reihe = bau.neue_reihe();
    let mut haeuser = Vec::new();
    for (s, l, g) in [(0.0f32, 58.0f32, 2u8), (0.3, 40.0, 4), (-0.3, 40.0, 4)] {
        let mut x = Riss::neu(hin(hin(p.o, p.h, -9.0), p.u, s * p.lang), p.h, k);
        x.fluegel((-0.5 * l, 0.5 * l), (0.0, 15.0), g).merkmale |= merkmal::TUER | merkmal::BALKONE | merkmal::GAUBEN;
        if s == 0.0 {
            x.turm(0.0, 7.5, 13.0, 14.0, Dachform::Kuppel, 7.0, true);
            x.fluegel((-0.5 * l - 14.0, -0.5 * l + 0.2), (3.0, 10.0), 1).merkmale = merkmal::ARKADE;
            x.fluegel((0.5 * l - 0.2, 0.5 * l + 14.0), (3.0, 10.0), 1).merkmale = merkmal::ARKADE;
        }
        haeuser.push((x, if s == 0.0 { Hausart::Theater } else { Hausart::Hotel }));
    }
    park(bau, &p.f.p, false);
    for (x, a) in haeuser {
        if in_polygon(&p.f.p, &x) {
            bau.haus(a, &x.t, reihe, 1.0, 2.0);
        }
    }
    let _ = baumart;
}
