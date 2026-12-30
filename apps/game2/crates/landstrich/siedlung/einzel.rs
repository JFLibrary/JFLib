//! Single sites in the woods, on the hills, by a brook: huts, ruins, towers, a sawmill, a quarry, a farm by itself.  The ground may slope:
//! what stands there stands along the slope.

use super::anlagen::mittig;
use super::bau::Bau;
use super::boden::Boden;
use super::charakter::Charakter;
use super::geo::*;
use super::haus::*;
use super::hof::*;
use super::parzellen::Parzelle;
use super::plan::zu;
use super::strassen::*;
use super::viertel::parkplatz;
use super::Auftrag;
use crate::noise::grad;
use crate::rng::Rng;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

const TAU: f32 = core::f32::consts::TAU;

/// the site's own frame: h downhill or towards the road (where fronts look), u along it
struct Ort {
    m: P,
    h: P,
    u: P,
    /// where the way in comes from
    ein: P,
    r: f32,
}

impl Ort {
    fn ort(&self, x: f32, d: f32) -> P {
        hin(hin(self.m, self.u, x), self.h, -d)
    }
}

fn rund(m: P, r: f32, n: usize, salz: u32, streu: f32) -> Vec<P> {
    (0..n).map(|i| { let d = richtung(i as f32 * TAU / n as f32); hin(m, d, r * (1.0 + streu * grad(1.6 * d.0 + 2.0, 1.6 * d.1 + 5.0, salz))) }).collect()
}

pub fn planen(a: &Auftrag) -> Bestand {
    use Ortstyp::*;
    let mut rng = Rng::new(a.seed ^ 0xE1_4E00_0000_0007);
    let boden = Boden::neu(a, 1.1 * a.radius, 4.0);
    let typ = a.typ.filter(|t| Ortstyp::EINZEL.contains(t)).unwrap_or(Einzelhof);
    let mut c = Charakter::neu(a, &boden, &mut rng);
    c.typ = typ;
    c.gross = false;
    c.schaden = 0.0;
    let ein = a.einfahrten.first().map_or_else(|| { let g = boden.gefaelle((0.0, 0.0)); mal(if laenge(g) > 0.01 { mal(einheit(g), -1.0) } else { richtung(rng.range_f32(0.0, TAU)) }, 0.97 * a.radius) }, |e| e.0);
    // ---- fronts look downhill where it slopes, else to the road
    let g = boden.gefaelle((0.0, 0.0));
    let steil = laenge(g);
    let zur = einheit(ein);
    let h = if steil > 0.06 { mal(einheit(g), -1.0) } else { einheit(plus(zur, mal(innen(zur), rng.range_f32(-0.7, 0.7)))) };
    let u = { let u = innen(h); if skalar(aussen(u), h) > 0.0 { u } else { mal(u, -1.0) } };
    let mut m = (0.0, 0.0);
    if boden.wasser(m) < 14.0 && typ != Muehle {
        for i in 1..40 {
            let q = mal(richtung(i as f32 * 2.4), 1.5 * i as f32);
            if boden.wasser(q) > 14.0 && laenge(q) < 0.7 * a.radius {
                m = q;
                break;
            }
        }
    }
    let o = Ort { m, h, u, ein, r: a.radius };
    let rng = Rng::new(rng.next_u64());
    let mut bau = Bau::neu(a, &boden, c, rng);
    bau.hang = true;
    match typ {
        Berghuette => berghuette(&mut bau, &o),
        Jagdhuette => jagdhuette(&mut bau, &o),
        Forsthaus => forsthaus(&mut bau, &o),
        Schutzhuette => schutzhuette(&mut bau, &o),
        Aussichtsturm => aussichtsturm(&mut bau, &o),
        Burgruine => ruine(&mut bau, &o),
        Kapelle => kapelle(&mut bau, &o),
        Saegewerk => saegewerk(&mut bau, &o),
        Steinbruch => steinbruch(&mut bau, &o),
        Muehle => muehle(&mut bau, &o),
        Umspannwerk => { let q = eckig(o.m, o.u, (1.2 * o.r).min(76.0), (0.9 * o.r).min(56.0)); super::versorgung::umspannwerk(&mut bau, &q); zufahrt(&mut bau, &o, mi(q[0], q[1], 0.5), 2.2, Belag::Asphalt); }
        Windrad => windrad(&mut bau, &o),
        Sendemast => sendemast(&mut bau, &o),
        Alm => alm(&mut bau, &o),
        Biwakplatz => biwak(&mut bau, &o),
        _ => einzelhof(&mut bau, &o),
    }
    bau.b.typ = Some(typ);
    bau.fertig()
}

/// the way from the road to the site
fn zufahrt(bau: &mut Bau, o: &Ort, ziel: P, halb: f32, belag: Belag) {
    let l = abstand(o.ein, ziel);
    if l < 0.5 {
        return;
    }
    let d = einheit(minus(ziel, o.ein));
    let bogen = bau.z(-0.12, 0.12) * l;
    let v: Vec<P> = (0..=6).map(|i| { let t = i as f32 / 6.0; hin(mi(o.ein, ziel, t), innen(d), bogen * 4.0 * t * (1.0 - t)) }).collect();
    let gut = v.windows(2).all(|w| !bau.im_haus(mi(w[0], w[1], 0.5), halb));
    let v = if gut { v } else { vec![o.ein, mi(o.ein, ziel, 0.5), ziel] };
    bau.zufahrt(&v, halb, belag, Gassenart::Zufahrt);
    // (more ways than one: the others run into the first)
    for (i, (e, _)) in bau.a.einfahrten.iter().enumerate().skip(1) {
        let z = an_stelle(&v, (0.45 + 0.12 * i as f32).min(0.95) * bogenmass(&v)).0;
        let quer = innen(einheit(minus(z, *e)));
        let mut w = vec![*e, mi(*e, z, 0.5), z];
        for s in [0.0f32, 9.0, -9.0, 18.0, -18.0] {
            w[1] = hin(mi(*e, z, 0.5), quer, s);
            if (0..12).all(|k| !bau.im_haus(an_stelle(&w, bogenmass(&w) * k as f32 / 12.0).0, halb + 0.4)) {
                break;
            }
        }
        bau.zufahrt(&w, halb, belag, Gassenart::Zufahrt);
    }
}

fn holz(c: &Charakter, r: &mut Rng) -> Kleid {
    let stein = r.chance(0.3);
    Kleid { fassade: if stein { Fassade::Bruchstein } else if r.chance(0.2) { Fassade::Schindeln } else { Fassade::Holz }, farbe: farbe(r), dach: Dachform::Sattel, dachfarbe: if r.chance(0.6) { 8 + (farbe(r) & 7) } else { c.dachfarbe(r) }, hoch: r.range_f32(2.5, 2.9), steil: r.range_f32(0.5, 0.95), merkmale: merkmal::SCHORNSTEIN }
}

fn setze(bau: &mut Bau, art: Hausart, x: &Riss) -> bool {
    let reihe = bau.neue_reihe();
    // (where the ground does not take it, a few steps aside)
    for i in 0..25 {
        let d = if i == 0 { (0.0, 0.0) } else { mal(richtung(i as f32 * TAU / 8.0), 3.5 * ((i + 7) / 8) as f32) };
        let t: Vec<Trakt> = x.t.iter().map(|t| Trakt { x: t.x + d.0, z: t.z + d.1, ..*t }).collect();
        if t.is_empty() {
            return false;
        }
        if bau.haus(art, &t, reihe, 0.2, 0.6) || (i > 8 && bau.haus(art, &t[..1], reihe, 0.0, 0.3)) {
            return true;
        }
    }
    false
}

fn holzstapel(bau: &mut Bau, x: &Riss, zahl: i32) {
    // (along the wall)
    let Some(t) = x.t.first().copied() else { return };
    for i in 0..zahl {
        let s = if i % 2 == 0 { 1.0f32 } else { -1.0 };
        let q = t.ecke(s * (1.0 + 2.4 / t.breit), 0.2 - 0.55 * (i / 2) as f32);
        bau.ding(q, mal((-t.hin.1, t.hin.0), s), Dingart::Holzstapel);
    }
}

fn wald(bau: &mut Bau, o: &Ort, von: f32, je_ha: f32) {
    let r = o.r;
    let n = (je_ha * core::f32::consts::PI * r * r / 10_000.0) as i32;
    let salz = bau.rng.next_u64() as u32;
    let hoch = bau.boden.hoehe(o.m);
    for _ in 0..n {
        let q = hin(o.m, richtung(bau.z(0.0, TAU)), r * crate::math::sqrt(bau.rng.next_f32()));
        if abstand(q, o.m) < von * (1.0 + 0.3 * grad(q.0 / 18.0, q.1 / 18.0, salz)) || laenge(q) > 0.98 * r {
            continue;
        }
        let nadel = bau.ja(if hoch > 260.0 { 0.85 } else { 0.5 });
        let a = if nadel { bau.einer(&[Baumart::Fichte, Baumart::Fichte, Baumart::Tanne, Baumart::Kiefer, Baumart::Laerche]) } else { bau.einer(&[Baumart::Buche, Baumart::Eiche, Baumart::Ahorn, Baumart::Birke]) };
        let h = bau.z(9.0, 20.0);
        // (nothing grows on grounds that are laid)
        if !bau.b.flaechen.iter().any(|f| !matches!(f.art, Grund::Wiese) && drin(&f.ecken, q)) {
            bau.baum(q, h, a);
        }
    }
}

/// a hut where one eats and sleeps: a terrace to the view, benches, wood along the wall
fn berghuette(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    let mut k = holz(&c, &mut bau.rng);
    let g = 1 + bau.wurf(2) as u8;
    let (b, t) = (bau.z(12.0, 19.0), bau.z(9.0, 12.0));
    let wiese = rund(o.m, 0.62 * o.r, 14, c.salz, 0.3);
    bau.grund(wiese, Grund::Wiese);
    let sockel = bau.ja(0.6);
    let mut x = Riss::neu(o.ort(0.0, 1.0), o.h, k);
    let form = bau.wurf(4);
    let q = x.mit((-0.5 * b, 0.5 * b), (0.0, t), g + 1, form != 1);
    q.merkmale |= merkmal::TUER | merkmal::BALKONE | merkmal::GAUBEN;
    if sockel {
        q.fassade = Fassade::Bruchstein;
        // (stone below, wood above)
        q.geschosse = 1;
        q.dach = Dachform::Flach;
        q.dachhoch = 0.0;
        let (e, l) = (q.hoch, q.laengs);
        let spann = if l { t } else { b };
        let q = x.mit((-0.5 * b - 0.4, 0.5 * b + 0.4), (-0.4, t + 0.4), g, l);
        q.ab = e;
        q.dachhoch = 0.5 * spann * k.steil;
        q.fassade = Fassade::Holz;
        q.merkmale |= merkmal::BALKONE;
    }
    if form == 2 {
        x.mit((0.5 * b - 0.2, 0.5 * b + bau.z(5.0, 8.0)), (1.0, 0.8 * t), 1, true).merkmale = merkmal::TUER;
    }
    if form == 3 {
        x.mit((-0.5 * b + 1.0, -0.5 * b + 7.0), (t - 0.2, t + 6.0), g, false).merkmale = 0;
    }
    mittig(&mut x, o.ort(0.0, 4.0));
    setze(bau, Hausart::Berghuette, &x);
    // ---- the terrace, its tables and sunshades
    let (tb, tt) = (b + bau.z(0.0, 6.0), bau.z(6.0, 10.0));
    let vorn = x.t[0].ecke(0.0, 1.0);
    let tm = hin(vorn, o.h, 0.5 * tt + 0.3);
    let terrasse = eckig(tm, o.u, tb, tt);
    let belag = bau.einer(&[Grund::Pflaster, Grund::Kies, Grund::Pflaster]);
    bau.grund(terrasse.to_vec(), belag);
    for i in 0..(tb / 4.4) as i32 {
        for j in 0..(tt / 4.0) as i32 {
            let q = hin(hin(tm, o.u, (i as f32 + 0.5) * 4.4 - 0.5 * tb), o.h, (j as f32 + 0.5) * 4.0 - 0.5 * tt);
            if bau.ja(0.85) {
                bau.ding(q, o.h, Dingart::Picknicktisch);
            }
            if bau.ja(0.35) {
                bau.ding(hin(q, o.u, 1.7), o.h, Dingart::Sonnenschirm);
            }
        }
    }
    let r = [hin(tm, o.u, -0.5 * tb), hin(hin(tm, o.u, -0.5 * tb), o.h, 0.5 * tt), hin(hin(tm, o.u, 0.5 * tb), o.h, 0.5 * tt), hin(tm, o.u, 0.5 * tb)];
    bau.zaun(r.to_vec(), Zaunart::Gelaender, 1.0);
    let n = 3 + bau.wurf(3) as i32;
    holzstapel(bau, &x, n);
    // ---- a shed, a trough, the flagpole, a signpost, goods' cable
    k.steil = 0.6;
    let mut s = Riss::neu(o.ort(0.5 * b + 9.0, 10.0), o.h, k);
    s.fluegel((-3.4, 3.4), (0.0, 5.0), 1).merkmale = merkmal::TORE;
    setze(bau, Hausart::Schuppen, &s);
    if bau.ja(0.35) {
        let mut s = Riss::neu(o.ort(-0.5 * b - 12.0, 9.0), o.h, k);
        s.fluegel((-4.0, 4.0), (0.0, 6.0), 1).merkmale = merkmal::TORE;
        setze(bau, Hausart::Bergstation, &s);
    }
    bau.ding(o.ort(-0.5 * b - 3.0, -4.0), o.h, Dingart::Brunnen);
    bau.ding(o.ort(0.5 * b + 3.0, -5.0), o.h, Dingart::Fahnenmast);
    bau.ding(hin(o.ein, einheit(minus(o.m, o.ein)), 5.0), o.h, Dingart::Wegweiser);
    zufahrt(bau, o, o.ort(0.5 * b + 3.0, 1.0), 1.7, Belag::Kies);
    if bau.ja(0.5) {
        let q = eckig(mi(o.ein, o.m, 0.3), einheit(minus(o.ein, o.m)), 16.0, 6.0);
        if !q.iter().any(|e| bau.im_haus(*e, 1.0)) {
            parkplatz(bau, q.to_vec(), 0.35);
        }
    }
    felsen(bau, o, 7);
    wald(bau, o, 0.62 * o.r, 60.0);
}

fn felsen(bau: &mut Bau, o: &Ort, zahl: i32) {
    for _ in 0..zahl {
        let q = hin(o.m, richtung(bau.z(0.0, TAU)), bau.z(0.4, 0.95) * o.r);
        if bau.zur_strasse(q, 3.0) > 1.5 {
            bau.ding(q, o.h, Dingart::Felsblock);
        }
    }
}

fn hochsitz(bau: &mut Bau, o: &Ort) {
    let q = hin(o.m, richtung(bau.z(0.0, TAU)), 0.82 * o.r);
    let h = einheit(minus(q, o.m));
    bau.ding(q, h, Dingart::Hochsitz);
}

fn jagdhuette(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    let k = holz(&c, &mut bau.rng);
    bau.grund(rund(o.m, 0.45 * o.r, 11, c.salz, 0.3), Grund::Wiese);
    let (b, t) = (bau.z(5.0, 8.5), bau.z(4.6, 7.0));
    let mut x = Riss::neu(o.ort(0.0, 0.0), o.h, k);
    let giebel = bau.ja(0.5);
    x.mit((-0.5 * b, 0.5 * b), (0.0, t), 1, !giebel).merkmale |= merkmal::TUER;
    if bau.ja(0.6) {
        // (a porch on posts: a roof alone)
        let q = x.aufsatz((-0.5 * b, 0.5 * b), (-2.2, 0.1), 2.3, 0.15, Dachform::Pult, 0.4);
        q.merkmale = merkmal::FENSTERLOS;
    }
    if bau.ja(0.4) {
        x.mit((0.5 * b - 0.1, 0.5 * b + 2.8), (0.6, t - 0.4), 1, false).merkmale = merkmal::FENSTERLOS;
    }
    mittig(&mut x, o.ort(0.0, 1.0));
    setze(bau, Hausart::Jagdhuette, &x);
    holzstapel(bau, &x, 2);
    bau.ding(o.ort(0.0, -5.5), mal(o.h, -1.0), Dingart::Picknicktisch);
    bau.ding(o.ort(3.4, -5.0), o.h, Dingart::Bank);
    hochsitz(bau, o);
    if bau.ja(0.6) {
        let q = hin(o.m, o.u, 0.7 * o.r);
        bau.ding(q, o.h, Dingart::Futterkrippe);
    }
    zufahrt(bau, o, o.ort(-0.5 * b - 2.5, -1.0), 1.5, Belag::Erde);
    wald(bau, o, 0.42 * o.r, 130.0);
}

fn schutzhuette(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    let mut k = holz(&c, &mut bau.rng);
    let mut x = Riss::neu(o.m, o.h, k);
    bau.grund(rund(o.m, 0.36 * o.r, 10, c.salz, 0.25), Grund::Kies);
    match bau.wurf(3) {
        0 => {
            // open to the front
            k.dach = Dachform::Pult;
            x.k = k;
            let b = bau.z(4.0, 6.5);
            x.fluegel((-0.5 * b, 0.5 * b), (0.0, 2.8), 1).merkmale = merkmal::FENSTERLOS;
        }
        1 => {
            // six posts under a pyramid: the roof alone, a low wall behind
            let q = x.aufsatz((-2.8, 2.8), (-2.8, 2.8), 2.2, 0.2, Dachform::Zelt, 2.0);
            q.merkmale = merkmal::FENSTERLOS;
            let q = x.fluegel((-2.4, 2.4), (2.2, 2.5), 1);
            q.breit = 4.8;
            q.tief = 0.9;
            q.hoch = 1.0;
            q.dach = Dachform::Flach;
            q.dachhoch = 0.0;
            q.merkmale = merkmal::FENSTERLOS;
            x.t.swap(0, 1);
        }
        _ => {
            let (b, t) = (bau.z(4.0, 6.0), bau.z(3.4, 4.6));
            x.fluegel((-0.5 * b, 0.5 * b), (0.0, t), 1).merkmale = merkmal::TUER;
        }
    }
    setze(bau, Hausart::Jagdhuette, &x);
    for i in 0..1 + bau.wurf(3) as i32 {
        bau.ding(o.ort(4.5 * (i as f32 - 0.5), -5.5), o.h, Dingart::Picknicktisch);
    }
    bau.ding(o.ort(-5.0, -2.0), o.h, Dingart::Muelleimer);
    bau.ding(o.ort(5.5, -3.0), o.h, Dingart::Wegweiser);
    bau.ding(o.ort(-3.0, -8.0), mal(o.h, -1.0), Dingart::Bank);
    zufahrt(bau, o, o.ort(0.0, -7.0), 1.1, Belag::Kies);
    wald(bau, o, 0.45 * o.r, 110.0);
}

fn forsthaus(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    bau.grund(rund(o.m, 0.7 * o.r, 14, c.salz, 0.2), Grund::Wiese);
    let mut k = alt(&c, &mut bau.rng);
    k.dach = bau.einer(&[Dachform::Krueppelwalm, Dachform::Sattel, Dachform::Walm]);
    let (b, t) = (bau.z(12.0, 16.0), bau.z(9.0, 11.0));
    let mut x = Riss::neu(o.ort(0.0, 0.0), o.h, k);
    x.fluegel((-0.5 * b, 0.5 * b), (0.0, t), 2).merkmale |= merkmal::TUER | merkmal::GAUBEN;
    if bau.ja(0.5) {
        let q = x.mit((-2.4, 2.4), (-1.0, 0.6 * t), 2, false);
        q.dachhoch = 2.6;
        q.merkmale = merkmal::TUER | merkmal::ZIERGIEBEL;
    }
    setze(bau, Hausart::Forsthaus, &x);
    // ---- yard, stable, wood store, kennels, garden
    let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
    let hof = eckig(o.ort(s * 13.0, -4.0), o.u, 22.0, 17.0);
    bau.grund(hof.to_vec(), Grund::Kies);
    let kh = holz(&c, &mut bau.rng);
    let mut y = Riss::neu(o.ort(s * 0.0, 0.0), o.h, Kleid { hoch: 3.6, merkmale: merkmal::TORE, ..kh });
    let l = bau.z(13.0, 19.0);
    y.seite(if s > 0.0 { (24.0, 31.5) } else { (-31.5, -24.0) }, (-l + 6.0, 6.0), 1, s < 0.0);
    setze(bau, Hausart::Scheune, &y);
    let mut z = Riss::neu(o.ort(s * 13.0, 9.0), o.h, Kleid { dach: Dachform::Pult, hoch: 2.8, ..kh });
    z.fluegel((-6.0, 6.0), (0.0, 5.0), 1).merkmale = merkmal::TORE;
    setze(bau, Hausart::Schuppen, &z);
    for i in 0..5 {
        bau.ding(o.ort(-s * (12.0 + 4.6 * (i % 3) as f32), -12.0 - 3.0 * (i / 3) as f32), o.h, Dingart::Holzstapel);
    }
    let g = eckig(o.ort(-s * 17.0, 4.0), o.u, 17.0, 15.0);
    bau.grund(g.to_vec(), Grund::Nutzgarten);
    bau.zaun(zu(&g), Zaunart::Latten, 1.1);
    for _ in 0..5 {
        let q = o.ort(-s * bau.z(10.0, 26.0), bau.z(13.0, 24.0));
        let h = bau.z(4.0, 7.0);
        bau.baum(q, h, Baumart::Apfel);
    }
    bau.ding(o.ort(s * 9.0, -9.0), o.u, Dingart::Traktor);
    hochsitz(bau, o);
    zufahrt(bau, o, o.ort(s * 12.0, -11.0), 1.9, Belag::Kies);
    wald(bau, o, 0.68 * o.r, 120.0);
}

fn aussichtsturm(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    bau.grund(rund(o.m, 0.42 * o.r, 12, c.salz, 0.2), Grund::Kies);
    let hoch = bau.z(14.0, 32.0);
    let form = bau.wurf(4);
    let k = Kleid { fassade: match form { 0 => Fassade::Holz, 1 => Fassade::Bruchstein, 2 => Fassade::Backstein, _ => Fassade::Blech }, farbe: farbe(&mut bau.rng), dach: Dachform::Zelt, dachfarbe: 9, hoch: 3.0, steil: 1.0, merkmale: 0 };
    let mut x = Riss::neu(o.m, o.h, k);
    let b = match form { 0 => bau.z(4.4, 6.5), 3 => 3.4, _ => bau.z(5.0, 7.5) };
    let rund_t = form == 1 && bau.ja(0.7);
    x.turm(0.0, 0.0, b, hoch, if form == 1 && bau.ja(0.4) { Dachform::Ohne } else { Dachform::Zelt }, 0.6 * b, rund_t).merkmale |= merkmal::TUER | if form == 0 || form == 3 { merkmal::FENSTERLOS } else { 0 };
    // (a platform that stands out, with a rail)
    let w = 0.5 * b + 1.1;
    let q = x.aufsatz((-w, w), (-w, w), hoch - 2.8, 0.4, Dachform::Flach, 0.0);
    q.merkmale = merkmal::FENSTERLOS;
    if form == 1 || form == 2 {
        if bau.ja(0.5) {
            let q = x.fluegel((0.5 * b - 0.3, 0.5 * b + 6.5), (-2.4, 2.4), 1);
            q.dach = Dachform::Sattel;
            q.dachhoch = 1.8;
            q.merkmale = merkmal::TUER;
        }
    }
    setze(bau, Hausart::Aussichtsturm, &x);
    bau.ding(o.ort(6.5, -5.0), o.h, Dingart::Bank);
    bau.ding(o.ort(-6.5, -5.0), o.h, Dingart::Picknicktisch);
    bau.ding(o.ort(-8.0, 2.0), o.h, Dingart::Schild);
    zufahrt(bau, o, o.ort(0.0, -0.5 * b - 1.5), 1.2, Belag::Kies);
    felsen(bau, o, 5);
    wald(bau, o, 0.45 * o.r, 120.0);
}

fn ruine(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    let r = 0.52 * o.r;
    let ring = rund(o.m, r, 16, c.salz, 0.34);
    bau.grund(rund(o.m, r + 5.0, 16, c.salz, 0.34), Grund::Wiese);
    bau.grund(gleich_einruecken(&richtig(ring.clone()), 0.35 * r).unwrap_or_default(), Grund::Hof);
    // ---- what stands of the wall: pieces of every height with gaps between them
    let l = zu(&ring);
    let ganz = bogenmass(&l);
    let mut s = bau.z(0.0, 8.0);
    while s < ganz - 5.0 {
        let e = (s + bau.z(7.0, 22.0)).min(ganz);
        let h = bau.z(1.2, 6.5);
        bau.zaun(stueck(&l, s, e), Zaunart::Bruchsteinmauer, h);
        s = e + bau.z(1.5, 11.0);
    }
    let k = Kleid { fassade: Fassade::Bruchstein, farbe: farbe(&mut bau.rng), dach: Dachform::Ohne, dachfarbe: 12, hoch: 3.4, steil: 0.0, merkmale: 0 };
    // (the keep, broken off or not; corner towers; halls without roofs)
    let mut x = Riss::neu(o.ort(bau.z(-0.2, 0.2) * r, 0.25 * r), o.h, k);
    let (b, h) = (bau.z(7.0, 10.0), bau.z(9.0, 25.0));
    let rund_t = bau.ja(0.5);
    let ganz_t = h > 18.0 && bau.ja(0.5);
    x.turm(0.0, 0.0, b, h, if ganz_t { Dachform::Zelt } else { Dachform::Ohne }, if ganz_t { 5.0 } else { 0.0 }, rund_t).merkmale |= merkmal::FENSTERLOS;
    setze(bau, Hausart::Ruine, &x);
    for i in 0..2 + bau.wurf(3) as usize {
        let p = ring[(i * 5 + 2) % ring.len()];
        let mut x = Riss::neu(p, einheit(minus(p, o.m)), k);
        let (b, h) = (bau.z(4.5, 6.5), bau.z(3.0, 9.0));
        x.turm(0.0, 0.0, b, h, Dachform::Ohne, 0.0, true).merkmale |= merkmal::FENSTERLOS | merkmal::ZERSTOERT;
        setze(bau, Hausart::Ruine, &x);
    }
    for i in 0..2 {
        let w = bau.z(0.0, TAU);
        let mut x = Riss::neu(hin(o.m, richtung(w + 2.4 * i as f32), 0.55 * r), richtung(w + 2.4 * i as f32), k);
        let (b, t, g) = (bau.z(9.0, 16.0), bau.z(7.0, 9.0), 1 + bau.wurf(2) as u8);
        x.fluegel((-0.5 * b, 0.5 * b), (0.0, t), g).merkmale |= merkmal::ZERSTOERT;
        setze(bau, Hausart::Ruine, &x);
    }
    zufahrt(bau, o, hin(o.m, einheit(o.ein), 0.8 * r), 1.4, Belag::Kies);
    bau.ding(hin(o.m, einheit(o.ein), r + 6.0), o.h, Dingart::Schild);
    bau.ding(o.ort(0.4 * r, -0.3 * r), o.h, Dingart::Bank);
    bau.ding(o.ort(-0.3 * r, -0.2 * r), o.h, Dingart::Brunnen);
    felsen(bau, o, 14);
    wald(bau, o, r + 6.0, 130.0);
    for _ in 0..6 {
        let q = hin(o.m, richtung(bau.z(0.0, TAU)), bau.z(0.2, 0.9) * r);
        let h = bau.z(2.0, 9.0);
        let a = bau.einer(&[Baumart::Hasel, Baumart::Birke, Baumart::Strauch, Baumart::Eibe]);
        bau.baum(q, h, a);
    }
}

fn kapelle(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    let k = Kleid { fassade: bau.einer(&[Fassade::Putz, Fassade::Putz, Fassade::Bruchstein, Fassade::Backstein, Fassade::Holz]), farbe: 6, dach: Dachform::Sattel, dachfarbe: c.dachfarbe(&mut bau.rng), hoch: bau.z(3.6, 5.2), steil: bau.z(1.0, 1.5), merkmale: merkmal::TUER };
    bau.grund(rund(o.m, 0.5 * o.r, 12, c.salz, 0.2), Grund::Wiese);
    let mut x = Riss::neu(o.m, o.h, k);
    let (b, l) = (bau.z(4.6, 7.0), bau.z(6.5, 12.0));
    let form = bau.wurf(4);
    let q = x.mit((-0.5 * b, 0.5 * b), (0.0, l), 1, false);
    q.merkmale = merkmal::TUER | merkmal::KREUZ;
    let e = q.hoch;
    match form {
        0 => { x.aufsatz((-0.7, 0.7), (0.4, 1.8), e + 0.4 * b, 1.8, Dachform::Zelt, 2.2).merkmale = merkmal::FENSTERLOS; }
        1 => { x.turm(0.0, -1.4, 3.0, e + 5.0, Dachform::Zelt, 4.0, false).merkmale = merkmal::KREUZ | merkmal::TUER; }
        2 => { let q = x.turm(0.0, l + 0.6, 0.8 * b, e - 0.4, Dachform::Kuppel, 1.8, true); q.merkmale = merkmal::RUND | merkmal::FENSTERLOS; }
        _ => { x.t.clear(); x.turm(0.0, 0.0, b + 1.4, e + 0.6, Dachform::Kuppel, 3.2, true).merkmale = merkmal::RUND | merkmal::TUER | merkmal::KREUZ; }
    }
    mittig(&mut x, o.m);
    setze(bau, Hausart::Kapelle, &x);
    // (two limes, a cross, a bench)
    let hh = bau.z(14.0, 20.0);
    bau.baum(o.ort(0.5 * b + 5.0, -3.0), hh, Baumart::Linde);
    if bau.ja(0.7) {
        bau.baum(o.ort(-0.5 * b - 5.0, -3.0), hh * 0.95, Baumart::Linde);
    }
    bau.ding(o.ort(-0.5 * b - 3.0, -7.0), o.h, Dingart::Wegkreuz);
    bau.ding(o.ort(0.5 * b + 2.0, -6.5), o.h, Dingart::Bank);
    if bau.ja(0.4) {
        bau.zaun(zu(&eckig(o.m, o.u, b + 15.0, l + 12.0))[1..].to_vec(), Zaunart::Bruchsteinmauer, 0.9);
    }
    zufahrt(bau, o, o.ort(0.0, -0.5 * l - 2.5), 1.0, Belag::Kies);
    wald(bau, o, 0.6 * o.r, 70.0);
}

fn saegewerk(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    let r = o.r;
    let hof = eckig(o.m, o.u, 1.36 * r, 0.98 * r);
    bau.grund(hof.to_vec(), Grund::Lagerplatz);
    let k = Kleid { fassade: if bau.ja(0.6) { Fassade::Holz } else { Fassade::Blech }, farbe: farbe(&mut bau.rng), dach: Dachform::Sattel, dachfarbe: 9, hoch: bau.z(5.0, 7.0), steil: 0.45, merkmale: merkmal::TORE };
    let mut x = Riss::neu(o.ort(-0.2 * r, 0.02 * r), o.h, k);
    let l = bau.z(0.5, 0.72) * r;
    x.fluegel((-0.5 * l, 0.5 * l), (0.0, 0.26 * r), 1);
    let q = x.fluegel((0.5 * l - 0.2, 0.5 * l + 0.2 * r), (0.04 * r, 0.2 * r), 1);
    q.hoch = 4.0;
    setze(bau, Hausart::Saegewerk, &x);
    let mut y = Riss::neu(o.ort(0.44 * r, 0.2 * r), o.h, Kleid { hoch: 4.4, dach: Dachform::Pult, ..k });
    y.fluegel((-0.16 * r, 0.16 * r), (0.0, 0.18 * r), 1).merkmale = merkmal::FENSTERLOS;
    setze(bau, Hausart::Lager, &y);
    // (the kiln's chimney or a silo for the dust)
    let mut z = Riss::neu(o.ort(-0.2 * r - 0.5 * l - 5.0, 0.12 * r), o.h, Kleid { fassade: Fassade::Blech, ..k });
    let h = bau.z(10.0, 15.0);
    z.turm(0.0, 0.0, 4.4, h, Dachform::Kuppel, 1.6, true).merkmale |= merkmal::FENSTERLOS;
    setze(bau, Hausart::Silo, &z);
    let kontor_x = eigenheim(&c, &mut bau.rng, 5, o.ort(0.42 * r, -0.36 * r), o.h, 11.0);
    setze(bau, Hausart::Wohnhaus, &kontor_x);
    // ---- logs in long rows, stacks of planks
    for i in 0..4 {
        for j in 0..5 {
            let q = o.ort(-0.58 * r + 5.4 * j as f32, -0.10 * r - 5.0 - 4.4 * i as f32);
            if bau.ja(0.85) && drin(&hof, q) {
                bau.ding(q, o.h, Dingart::Holzstapel);
            }
        }
    }
    for i in 0..9 {
        let q = o.ort(0.12 * r + 4.4 * (i % 3) as f32, -0.12 * r - 4.6 * (i / 3) as f32);
        if drin(&hof, q) {
            bau.ding(q, o.u, Dingart::Palettenstapel);
        }
    }
    bau.ding(o.ort(-0.05 * r, -0.2 * r), o.u, Dingart::Gabelstapler);
    bau.ding(o.ort(0.05 * r, -0.36 * r), o.h, Dingart::Lieferwagen);
    super::betrieb::hof(bau, &hof, o.u, super::betrieb::Gewerk::Holz);
    zufahrt(bau, o, o.ort(0.02 * r, -0.44 * r), 2.2, Belag::Kies);
    wald(bau, o, 0.86 * r, 90.0);
}

fn steinbruch(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    let r = o.r;
    // (the floor, a pool in its deepest corner, faces of rock uphill)
    let grube = rund(o.ort(0.0, 0.1 * r), 0.68 * r, 16, c.salz, 0.25);
    bau.grund(grube.clone(), Grund::Kies);
    bau.grund(rund(o.ort(-0.1 * r, -0.12 * r), 0.32 * r, 12, c.salz ^ 3, 0.3), Grund::Lagerplatz);
    if bau.ja(0.6) {
        let t = rund(o.ort(bau.z(-0.3, 0.3) * r, 0.36 * r), 0.15 * r, 11, c.salz ^ 9, 0.3);
        bau.grund(t, Grund::Teich);
    }
    for i in 0..26 {
        let w = (i as f32 / 25.0 - 0.5) * 2.7;
        let d = gedreht(mal(o.h, -1.0), w);
        let q = hin(o.ort(0.0, 0.1 * r), d, bau.z(0.60, 0.74) * r);
        bau.ding(q, mal(d, -1.0), Dingart::Felsblock);
    }
    for i in 0..3 {
        let w = [-0.8f32, 0.1, 0.9][i];
        let d = gedreht(mal(o.h, -1.0), w);
        let a = hin(o.ort(0.0, 0.1 * r), d, 0.70 * r);
        bau.zaun(vec![hin(a, innen(d), -0.2 * r), a, hin(a, innen(d), 0.2 * r)], Zaunart::Bruchsteinmauer, 5.0);
    }
    // ---- the crusher with its band, a weigh house, sheds
    let k = Kleid { fassade: Fassade::Blech, farbe: farbe(&mut bau.rng), dach: Dachform::Pult, dachfarbe: 12, hoch: 11.0, steil: 0.3, merkmale: merkmal::FENSTERLOS };
    let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
    let mut x = Riss::neu(o.ort(s * 0.3 * r, -0.2 * r), o.h, k);
    x.fluegel((-4.5, 4.5), (0.0, 8.0), 1);
    let q = x.aufsatz(if s > 0.0 { (-22.0, -4.3) } else { (4.3, 22.0) }, (3.0, 5.0), 6.0, 1.8, Dachform::Flach, 0.0);
    q.merkmale = merkmal::FENSTERLOS;
    setze(bau, Hausart::Steinbruch, &x);
    let mut y = Riss::neu(o.ort(-s * 0.34 * r, -0.48 * r), o.h, Kleid { fassade: Fassade::Backstein, dach: Dachform::Sattel, hoch: 3.0, steil: 0.7, merkmale: merkmal::TUER, ..k });
    y.fluegel((-4.5, 4.5), (0.0, 6.0), 1);
    setze(bau, Hausart::Werkstatt, &y);
    let mut z = Riss::neu(o.ort(-s * 0.36 * r, -0.12 * r), o.h, Kleid { hoch: 5.0, merkmale: merkmal::TORE, dach: Dachform::Sattel, ..k });
    z.fluegel((-8.0, 8.0), (0.0, 9.0), 1);
    setze(bau, Hausart::Halle, &z);
    bau.ding(o.ort(0.06 * r, 0.14 * r), o.u, Dingart::Bagger);
    bau.ding(o.ort(-0.1 * r, 0.02 * r), o.h, Dingart::Lieferwagen);
    // (what comes out of the crusher: sieved, in heaps by its grain)
    if let Some(q) = gleich_einruecken(&richtig(grube), 0.12 * r) {
        super::betrieb::hof(bau, &q, o.u, super::betrieb::Gewerk::Kies);
    }
    zufahrt(bau, o, o.ort(0.0, -0.34 * r), 2.3, Belag::Kies);
    wald(bau, o, 0.80 * r, 110.0);
}

fn muehle(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    if !super::dorf::muehle_am_bach(bau, (0.0, 0.0), 0.62 * o.r) {
        // (no water near: a windmill)
        let k = Kleid { fassade: bau.einer(&[Fassade::Backstein, Fassade::Holz, Fassade::Putz, Fassade::Schindeln]), farbe: farbe(&mut bau.rng), dach: Dachform::Kuppel, dachfarbe: 9, hoch: 3.0, steil: 1.0, merkmale: 0 };
        let mut x = Riss::neu(o.m, o.h, k);
        let (b, h) = (bau.z(7.0, 9.0), bau.z(10.0, 16.0));
        x.turm(0.0, 0.0, b, h, Dachform::Kuppel, 3.2, true).merkmale |= merkmal::TUER;
        setze(bau, Hausart::Windmuehle, &x);
    }
    let haus = bau.b.haeuser.first().map_or(o.m, |h| (h.x, h.z));
    let weg = if bau.boden.wasser(haus) < 60.0 { let d = 6.0; let g = (bau.boden.wasser((haus.0 + d, haus.1)) - bau.boden.wasser((haus.0 - d, haus.1)), bau.boden.wasser((haus.0, haus.1 + d)) - bau.boden.wasser((haus.0, haus.1 - d))); einheit(g) } else { o.h };
    // ---- a yard, the miller's house, a barn, a garden
    let m = hin(haus, weg, 24.0);
    let kh = alt(&c, &mut bau.rng);
    let u = innen(weg);
    for (x0, d, l, t, g, art) in [(-13.0f32, 4.0f32, 12.0f32, 8.5f32, 2u8, Hausart::Wohnhaus), (14.0, 2.0, 15.0, 9.0, 1, Hausart::Scheune), (0.0, 15.0, 8.0, 5.0, 1, Hausart::Schuppen)] {
        let mut x = Riss::neu(hin(hin(m, u, x0), weg, d), mal(weg, -1.0), if art == Hausart::Wohnhaus { kh } else { Kleid { fassade: Fassade::Holz, hoch: 4.0, merkmale: merkmal::TORE, ..kh } });
        x.fluegel((-0.5 * l, 0.5 * l), (0.0, t), g).merkmale |= merkmal::TUER;
        if bau.ja(0.85) {
            setze(bau, art, &x);
        }
    }
    // (its own ground about the mill, a way from there to the yard)
    if bau.b.haeuser.first().is_some_and(|h| h.art == Hausart::Windmuehle) {
        bau.grund(rund(hin(haus, weg, 13.0), 34.0, 14, bau.c.salz, 0.12), Grund::Wiese);
        bau.grund(rund(haus, 9.0, 12, bau.c.salz ^ 3, 0.06), Grund::Kies);
        bau.grund(eckig(hin(haus, weg, 14.0), weg, 20.0, 3.4).to_vec(), Grund::Kies);
        for s in [-1.0f32, 1.0] {
            bau.ding(hin(hin(haus, u, s * 6.4), weg, 5.0), weg, if s > 0.0 { Dingart::Bank } else { Dingart::Steinpalette });
        }
    }
    bau.grund(eckig(hin(m, weg, -5.0), u, 32.0, 12.0).to_vec(), Grund::Hof);
    let q = hin(hin(m, u, -16.0), weg, 18.0);
    bau.grund(eckig(q, u, 14.0, 11.0).to_vec(), Grund::Nutzgarten);
    for i in 0..7 {
        let q = hin(hin(m, u, -20.0 + 6.5 * i as f32), weg, 25.0 + 3.0 * (i & 1) as f32);
        let h = bau.z(4.0, 7.0);
        bau.baum(q, h, Baumart::Apfel);
    }
    zufahrt(bau, o, hin(m, weg, -2.0), 1.9, Belag::Kies);
    wald(bau, o, 0.8 * o.r, 80.0);
}

fn einzelhof(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    let r = o.r;
    let form = hofform(&c, &mut bau.rng);
    let (b, t) = ((1.05 * r).min(52.0), (1.3 * r).min(96.0));
    if bau.ja(0.2) && r > 60.0 {
        let e = eckig(o.m, o.u, 1.3 * r, 1.05 * r);
        aussiedlerhof(bau, &e, o.ort(0.0, -0.52 * r), o.h, 1.3 * r, 1.05 * r);
        zufahrt(bau, o, o.ort(-0.156 * r, -0.52 * r), 2.0, Belag::Asphalt);
        return;
    }
    let e = eckig(o.ort(0.0, 0.0), o.u, b, t);
    bau.grund(rund(o.m, 0.86 * r, 16, c.salz, 0.12), Grund::Wiese);
    // (e0 - e1 is the front: aussen(u) = h)
    let z = Parzelle { e, hin: o.h, breit: b, tief: t, typ: WOHN, ecke: [false; 2], seite: 0, nr: 0, von: 1 };
    if !bauernhof(bau, &z, form, 6.0) && !bauernhof(bau, &z, Hofform::Haken, 5.0) {
        bauernhof(bau, &z, Hofform::Streu, 3.0);
    }
    zufahrt(bau, o, z.ort(0.0, 8.0), 1.8, Belag::Kies);
    let hh = bau.z(14.0, 20.0);
    bau.baum(z.ort(0.42 * b, 2.0), hh, Baumart::Linde);
    bau.ding(z.ort(-0.45 * b, 1.0), o.h, Dingart::Wegkreuz);
}

fn windrad(bau: &mut Bau, o: &Ort) {
    let r = o.r;
    let platz = eckig(o.ort(0.0, -0.32 * r), o.u, 0.9 * r, 0.5 * r);
    bau.grund(platz.to_vec(), Grund::Kies);
    bau.grund((0..16).map(|i| hin(o.m, richtung(i as f32 * TAU / 16.0), 8.5)).collect(), Grund::Beton);
    let k = Kleid { fassade: Fassade::Beton, farbe: 6, dach: Dachform::Flach, dachfarbe: 12, hoch: 90.0, steil: 0.0, merkmale: merkmal::FENSTERLOS };
    let mut x = Riss::neu(o.m, o.h, k);
    let h = bau.z(78.0, 125.0);
    x.turm(0.0, 0.0, 4.8, h, Dachform::Flach, 0.0, true).merkmale |= merkmal::FENSTERLOS | merkmal::TUER;
    let q = x.aufsatz((-2.0, 2.0), (-4.0, 5.5), h, 3.8, Dachform::Flach, 0.0);
    q.merkmale = merkmal::FENSTERLOS;
    setze(bau, Hausart::Windrad, &x);
    let mut y = Riss::neu(o.ort(9.5, -4.0), o.h, Kleid { hoch: 2.6, ..k });
    y.fluegel((-1.6, 1.6), (0.0, 2.6), 1).merkmale = merkmal::TUER | merkmal::FENSTERLOS;
    setze(bau, Hausart::Umspannwerk, &y);
    zufahrt(bau, o, o.ort(0.0, -0.4 * r), 2.0, Belag::Kies);
}

fn sendemast(bau: &mut Bau, o: &Ort) {
    let r = o.r;
    let hof = eckig(o.m, o.u, (1.0 * r).min(28.0), (0.9 * r).min(24.0));
    bau.grund(hof.to_vec(), Grund::Kies);
    let turm = bau.ja(0.5);
    let k = Kleid { fassade: if turm { Fassade::Beton } else { Fassade::Blech }, farbe: 0, dach: Dachform::Flach, dachfarbe: 12, hoch: 3.0, steil: 0.0, merkmale: merkmal::FENSTERLOS };
    let mut x = Riss::neu(o.ort(2.0, 0.0), o.h, k);
    if turm {
        let h = bau.z(55.0, 110.0);
        x.turm(0.0, 0.0, 6.4, h, Dachform::Flach, 0.0, true).merkmale |= merkmal::FENSTERLOS | merkmal::TUER;
        for i in 0..2 {
            let t = x.turm(0.0, 0.0, 12.0 - 3.0 * i as f32, 3.4, Dachform::Flach, 0.0, true);
            t.ab = (0.72 + 0.12 * i as f32) * h;
            t.merkmale |= merkmal::FENSTERLOS;
        }
        let t = x.turm(0.0, 0.0, 1.8, 0.3 * h, Dachform::Zelt, 2.0, true);
        t.ab = h;
        t.merkmale |= merkmal::FENSTERLOS;
    } else {
        let h = bau.z(38.0, 80.0);
        x.turm(0.0, 0.0, 3.6, 0.55 * h, Dachform::Flach, 0.0, false).merkmale = merkmal::FENSTERLOS;
        let t = x.turm(0.0, 0.0, 2.2, 0.45 * h, Dachform::Zelt, 3.0, false);
        t.ab = 0.55 * h;
        t.merkmale = merkmal::FENSTERLOS;
    }
    setze(bau, Hausart::Sendemast, &x);
    let mut y = Riss::neu(o.ort(-7.0, -3.0), o.h, Kleid { fassade: Fassade::Klinker, merkmale: merkmal::TUER, ..k });
    y.fluegel((-3.0, 3.0), (0.0, 4.4), 1);
    setze(bau, Hausart::Umspannwerk, &y);
    let tor = mi(hof[0], hof[1], 0.5);
    for t in super::plan::teile_wo(&zu(&hof), 1.0, &|q| abstand(q, tor) > 2.4) {
        bau.zaun(duenn(&t, 0.1), Zaunart::Maschen, 2.2);
    }
    zufahrt(bau, o, tor, 1.6, Belag::Kies);
    wald(bau, o, 0.8 * r, 110.0);
}

fn alm(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    let r = o.r;
    bau.grund(rund(o.m, 0.92 * r, 16, c.salz, 0.12), Grund::Wiese);
    let k = holz(&c, &mut bau.rng);
    let (b, t) = (bau.z(8.0, 11.0), bau.z(7.0, 9.0));
    let mut x = Riss::neu(o.ort(-0.2 * r, 0.0), o.h, k);
    let giebel = bau.ja(0.6);
    let q = x.mit((-0.5 * b, 0.5 * b), (0.0, t), 1 + bau.wurf(2) as u8, !giebel);
    q.merkmale |= merkmal::TUER | merkmal::BALKONE;
    setze(bau, Hausart::Berghuette, &x);
    holzstapel(bau, &x, 3);
    // (the byre: long, low, hay above)
    let l = bau.z(15.0, 24.0);
    let ks = Kleid { hoch: 3.2, fassade: if bau.ja(0.4) { Fassade::Bruchstein } else { Fassade::Holz }, merkmale: merkmal::TORE, ..k };
    let mut y = Riss::neu(o.ort(0.34 * r, bau.z(0.0, 0.16) * r), o.h, ks);
    y.fluegel((-0.5 * l, 0.5 * l), (0.0, 9.0), 1);
    setze(bau, Hausart::Stall, &y);
    for i in 0..1 + bau.wurf(3) as i32 {
        let mut z = Riss::neu(o.ort((-0.62 + 0.5 * i as f32) * r, bau.z(0.35, 0.6) * r), o.h, ks);
        z.fluegel((-2.6, 2.6), (0.0, 4.2), 1).merkmale = merkmal::FENSTERLOS;
        setze(bau, Hausart::Schuppen, &z);
    }
    bau.ding(o.ort(0.05 * r, -5.0), o.u, Dingart::Brunnen);
    bau.ding(o.ort(-0.2 * r, -4.0), o.h, Dingart::Picknicktisch);
    bau.ding(o.ort(-0.2 * r + 4.0, -4.0), o.h, Dingart::Bank);
    let zaun_r = rund(o.m, 0.84 * r, 20, c.salz, 0.12);
    let tor = einheit(o.ein);
    for t in super::plan::teile_wo(&zu(&zaun_r), 2.0, &|q| skalar(einheit(minus(q, o.m)), tor) < 0.97) {
        bau.zaun(duenn(&t, 0.2), Zaunart::Weidezaun, 1.1);
    }
    zufahrt(bau, o, o.ort(0.02 * r, -7.0), 1.6, Belag::Kies);
    felsen(bau, o, 8);
    wald(bau, o, 0.9 * r, 60.0);
    let h = bau.z(12.0, 17.0);
    bau.baum(o.ort(-0.2 * r - 9.0, -2.0), h, Baumart::Ahorn);
}

fn biwak(bau: &mut Bau, o: &Ort) {
    let c = bau.c;
    bau.grund(rund(o.m, 0.55 * o.r, 12, c.salz, 0.25), Grund::Wiese);
    let feuer = o.ort(0.0, 0.0);
    bau.grund((0..10).map(|i| hin(feuer, richtung(i as f32 * TAU / 10.0), 2.2)).collect(), Grund::Kies);
    // (logs round the fire, a lean-to or two, wood, water)
    for i in 0..5 {
        let d = richtung(i as f32 * TAU / 5.0 + 0.4);
        bau.ding(hin(feuer, d, 3.8), mal(d, -1.0), Dingart::Bank);
    }
    let k = Kleid { fassade: Fassade::Holz, farbe: farbe(&mut bau.rng), dach: Dachform::Pult, dachfarbe: 10, hoch: 1.5, steil: 0.7, merkmale: merkmal::FENSTERLOS };
    for i in 0..1 + bau.wurf(3) {
        let w = bau.z(-0.3, 0.3) + 1.3 * i as f32 + 1.2;
        let d = gedreht(o.h, w);
        let mut x = Riss::neu(hin(feuer, d, 9.0), mal(d, -1.0), k);
        x.fluegel((-2.4, 2.4), (0.0, 2.6), 1);
        setze(bau, Hausart::Schuppen, &x);
    }
    bau.ding(o.ort(-6.0, 5.0), o.h, Dingart::Holzstapel);
    bau.ding(o.ort(6.0, -4.0), o.h, Dingart::Picknicktisch);
    bau.ding(o.ort(8.0, 1.0), o.h, Dingart::Muelleimer);
    zufahrt(bau, o, hin(feuer, einheit(o.ein), 5.0), 1.0, Belag::Erde);
    felsen(bau, o, 5);
    wald(bau, o, 0.5 * o.r, 140.0);
}
