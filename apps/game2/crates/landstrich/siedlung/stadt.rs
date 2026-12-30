//! A town from its main lines to its last lamp: which quarter each face is, its blocks, what stands on them.

use super::bau::Bau;
use super::boden::Boden;
use super::charakter::Charakter;
use super::geo::*;
use super::linien::Block;
use super::ordnen::{kappen, landwege, stichwege};
use super::plan::{Marke, Plan};
use super::strassen::*;
use super::teilen::{Enden, Muster, Teiler};
use super::viertel::{self, Viertel};
use super::Auftrag;
use crate::noise::{grad, smooth};
use crate::rng::Rng;
use crate::typen::*;
use alloc::vec::Vec;

/// a block that waits for its houses
#[derive(Clone, Debug)]
pub struct Baublock {
    pub b: Block,
    pub v: Viertel,
    /// of which quarter it is a part
    pub zelle: u32,
    pub marke: Option<(Marke, P)>,
    /// what takes all of it
    pub anlage: Option<super::anlagen::Anlage>,
}

/// a place inside a polygon, well away from its edges
pub fn innenpunkt(p: &[P]) -> P {
    let s = schwerpunkt(p);
    let k = kasten(p);
    if drin(p, s) && rand_abstand(p, s) > 0.12 * k.kurz {
        return s;
    }
    let v = innen(k.u);
    let mut best = (-1.0f32, s);
    for i in 1..12 {
        for j in 1..8 {
            let q = hin(hin(k.m, k.u, (i as f32 / 12.0 - 0.5) * k.lang), v, (j as f32 / 8.0 - 0.5) * k.kurz);
            if drin(p, q) {
                let d = rand_abstand(p, q);
                if d > best.0 {
                    best = (d, q);
                }
            }
        }
    }
    if best.0 > 1.5 {
        return best.1;
    }
    // (a thin bent face: halfway to the other side from the middle of one of its edges)
    let n = p.len();
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let m = mi(a, b, 0.5);
        let nach = innen(einheit(minus(b, a)));
        let q = hin(m, nach, 0.5 * strahl(p, hin(m, nach, 0.05), nach, 2.0 * k.lang));
        if drin(p, q) {
            let d = rand_abstand(p, q);
            if d > best.0 {
                best = (d, q);
            }
        }
    }
    best.1
}

struct Zelle {
    b: Block,
    m: P,
    /// ha
    ha: f32,
    d: f32,
    bahn: f32,
    ufer: f32,
    steil: f32,
    frei: f32,
    rand: bool,
    v: Viertel,
}

/// what a face of the main lines is; None: a quarter
fn vorgabe(plan: &Plan, boden: &Boden, f: &Block, m: P) -> Option<(Viertel, Option<(Marke, P)>)> {
    // (a face as large as the site itself: not one that lies round it)
    if let Some(k) = plan.marken.iter().find(|k| drin(&k.0, m) && (matches!(k.1, Marke::Wallgruen | Marke::Gleis) || inhalt(&f.p) < 1.3 * inhalt(&k.0).abs() + 60.0)) {
        return Some((Viertel::Fest, Some((k.1, k.2))));
    }
    for s in &plan.schienen {
        let (d, wo) = an_linie(&s.l, m);
        let i = ((wo / bogenmass(&s.l) * (s.l.len() - 1) as f32) as usize).min(s.l.len() - 1);
        let (p, r) = an_stelle(&s.l, wo);
        let seite = usize::from(skalar(minus(m, p), innen(r)) < 0.0);
        if d < s.halb[seite][i] + 0.5 && f.k.contains(&GLEIS) {
            return Some((Viertel::Fest, Some((Marke::Gleis, r))));
        }
    }
    if boden.wasser(m) < plan.ufer_ab * 0.9 || (f.k.iter().any(|k| *k == UFERSTR || *k == FUSS) && nass_anteil(boden, &f.p, plan.ufer_ab) > 0.5) {
        return Some((Viertel::Fest, Some((Marke::Wasser, (1.0, 0.0)))));
    }
    for (i, w) in plan.waelle.iter().enumerate() {
        if drin(w, m) && plan.kerne.get(i).is_some_and(|k| !drin(k, m)) {
            return Some((Viertel::Fest, Some((Marke::Wallgruen, (1.0, 0.0)))));
        }
    }
    None
}

fn nass_anteil(b: &Boden, p: &[P], ab: f32) -> f32 {
    let k = kasten(p);
    let v = innen(k.u);
    let (mut n, mut nass) = (0, 0);
    for i in 0..14 {
        for j in 0..9 {
            let q = hin(hin(k.m, k.u, ((i as f32 + 0.5) / 14.0 - 0.5) * k.lang), v, ((j as f32 + 0.5) / 9.0 - 0.5) * k.kurz);
            if drin(p, q) {
                n += 1;
                nass += i32::from(b.wasser(q) < ab);
            }
        }
    }
    nass as f32 / n.max(1) as f32
}

fn viertel_waehlen(z: &mut [Zelle], plan: &Plan, c: &Charakter, rng: &mut Rng) {
    use Viertel::*;
    let r = plan.r;
    let salz = c.salz ^ 0xA1;
    let n = z.len();
    let mut da: Vec<(Viertel, P)> = Vec::new();
    let ha: f32 = z.iter().map(|q| q.ha).sum();
    // ---- what there is only so much of: the best places for each, the greedier first
    // (share of the town's ground)
    let quote = |v: Viertel| c.g.map_or(0.0, |g| g.quoten.iter().filter(|q| q.0 == v).map(|q| q.1).sum::<f32>());
    for v in [Speicher, Hafen, Industrie, Hotels, Hoefe, City, Kolonie, Kasernen, Gewerbe, Villen, Stadtpark, Platten, Hochhaus, Zeilen, Campus, Klinik, Einkauf, Gruen] {
        let mut rest = quote(v) * ha;
        if rest < 0.8 {
            continue;
        }
        for _ in 0..n {
            let mut best = (0.25f32, usize::MAX);
            for (i, q) in z.iter().enumerate() {
                if q.v != Offen || q.ha > 1.5 * rest + 0.8 {
                    continue;
                }
                let e = einheit(q.m);
                let wind = skalar(e, c.wind);
                let selbst = da.iter().filter(|x| x.0 == v).map(|x| abstand(x.1, q.m)).fold(f32::MAX, f32::min);
                // (these like their own kind beside them, those not)
                let nah = if selbst == f32::MAX { 0.0 } else { 1.0 - smooth(200.0, 700.0, selbst) };
                let fern = if selbst == f32::MAX { 1.0 } else { smooth(300.0, 0.7 * r, selbst) };
                let bahn = 1.0 - smooth(90.0, 480.0, q.bahn);
                let ufer = 1.0 - smooth(60.0, 420.0, q.ufer);
                let werk = da.iter().filter(|x| matches!(x.0, Industrie | Hafen | Gewerbe)).map(|x| abstand(x.1, q.m)).fold(f32::MAX, f32::min).min(plan.marken.iter().filter(|m| matches!(m.1, Marke::Werk | Marke::Zeche)).map(|m| abstand(schwerpunkt(&m.0), q.m)).fold(f32::MAX, f32::min));
                let am_werk = 1.0 - smooth(250.0, 900.0, werk);
                let aussen = smooth(0.45, 0.7, q.d);
                let flach = 1.0 - smooth(0.03, 0.09, q.steil);
                let w = match v {
                    // (warehouses by the water next to the centre, the port behind them)
                    Speicher => (1.8 * ufer + 0.4 * nah) * flach * (1.0 - smooth(0.45, 0.75, q.d)),
                    Hafen => 1.5 * ufer * flach + 0.5 * nah + 0.3 * smooth(0.1, 0.4, q.d),
                    Hotels => (0.8 + 0.7 * ufer + 0.4 * nah) * (1.0 - smooth(0.3, 0.6, q.d)),
                    Hoefe => (1.0 + 0.4 * nah) * flach * (1.0 - smooth(0.4, 0.75, q.d)),
                    City => (1.0 + 0.5 * nah + 0.3 * bahn) * (1.0 - smooth(0.2, 0.45, q.d)),
                    Zeilen => (0.7 + 0.4 * nah) * smooth(0.3, 0.5, q.d) * flach,
                    Industrie => (0.9 * bahn + 0.4 * ufer + 0.5 * wind + 0.6 * nah) * smooth(c.gruender * 0.7, c.gruender, q.d) * flach,
                    Gewerbe => (0.5 * bahn + 0.5 * am_werk + 0.35 * nah + 0.3 * wind + 0.3) * aussen * flach,
                    Kolonie => (1.3 * am_werk + 0.4 * nah) * smooth(c.gruender * 0.6, c.gruender, q.d),
                    Kasernen => 0.6 * aussen + 0.5 * nah + 0.2 * flach,
                    Villen => (0.8 * smooth(0.02, 0.07, q.steil) + 0.6 * ufer - 0.6 * wind + 0.35 * nah + 0.4) * (1.0 - am_werk) * (1.0 - 0.8 * bahn) * smooth(0.6 * c.gruender, c.gruender, q.d),
                    Stadtpark => (0.4 + 0.7 * ufer + 0.5 * smooth(0.04, 0.1, q.steil) + 0.4 * (1.0 - q.frei)) * fern * smooth(0.18, 0.35, q.d) * (1.0 - smooth(0.7, 0.9, q.d)),
                    Platten => (0.7 + 0.8 * nah - 0.2 * bahn) * smooth(c.zwischen, c.zwischen + 0.12, q.d) * flach,
                    Hochhaus => (0.6 + 0.35 * nah + 0.3 * fern) * smooth(0.22, 0.5, q.d) * flach,
                    Campus => (0.6 + 0.9 * nah) * smooth(0.12, 0.3, q.d) * flach,
                    Klinik => 0.7 * fern * smooth(0.3, 0.5, q.d) * (1.0 - am_werk),
                    Einkauf => (0.6 + 0.2 * f32::from(u8::from(q.rand))) * fern * smooth(0.6, 0.8, q.d) * flach,
                    Gruen => (0.45 + 0.4 * ufer + 0.3 * bahn) * fern * smooth(0.4, 0.65, q.d),
                    _ => 0.0,
                } + 0.35 * rng.next_f32();
                let w = w * if q.frei < 0.7 && !matches!(v, Stadtpark | Villen) { 0.3 } else { 1.0 };
                if w > best.0 {
                    best = (w, i);
                }
            }
            if best.1 == usize::MAX {
                break;
            }
            let q = &mut z[best.1];
            q.v = v;
            rest -= q.ha;
            da.push((v, q.m));
            if rest < 0.35 * q.ha {
                break;
            }
        }
    }
    // ---- the rest is where people live: ring by ring as the town's kind has them; neighbours are alike
    let Some(g) = c.g else { return };
    for q in z.iter_mut().filter(|q| q.v == Offen) {
        let d = q.d + 0.07 * grad(q.m.0 / 520.0, q.m.1 / 520.0, salz);
        let ring = g.ringe.iter().find(|x| d < x.0).unwrap_or(&g.ringe[g.ringe.len() - 1]).1;
        // (even shares out of a noise some 500 m across, a little chance on it)
        let los = 0.5 + 0.75 * grad(q.m.0 / 480.0 + 9.0, q.m.1 / 480.0, salz ^ 0x51) + 0.5 * (rng.next_f32() - 0.5);
        let mut r = (los - crate::noise::floor_i(los) as f32) * ring.iter().map(|x| x.1).sum::<f32>();
        let mut v = ring[0].0;
        for x in ring {
            v = x.0;
            r -= x.1;
            if r <= 0.0 {
                break;
            }
        }
        // (the estates of the last decades at its edge, on one side more than on the other)
        if g.neu && d > 0.62 * g.weit && !matches!(v, Gruen | Wald) && grad(q.m.0 / 700.0, q.m.1 / 700.0, salz ^ 0x33) > -0.08 {
            v = if rng.chance(0.5) { Eigen70 } else { Eigen90 };
        }
        q.v = if q.frei < 0.45 { Wald } else { v };
    }
}

pub fn planen(a: &Auftrag) -> Bestand {
    planen_mit(a, &mut |_| {})
}

/// `zeigen`: every block before anything stands on it
pub fn planen_mit(a: &Auftrag, zeigen: &mut dyn FnMut(&Baublock)) -> Bestand {
    let mut rng = Rng::new(a.seed ^ 0x57AD_7000_0000_0001);
    let gross = a.art == crate::orte::OrtArt::Grossstadt;
    let boden = Boden::neu(a, 1.02 * a.radius, if gross { (a.radius / 180.0).max(10.0) } else { 8.0 });
    let mut plan = Plan::neu(a, &boden, Rng::new(rng.next_u64()));
    plan.anlage();
    let c = plan.c;
    let netz = plan.graph();
    let (faces, _) = netz.flaechen(true);
    let mut teiler = Teiler { boden: &boden, enden: Enden::neu(1.05 * a.radius), zuege: Vec::new(), salz: c.salz ^ 0x5EED };
    teiler.enden.vom_netz(&netz);
    // ---- faces: fixed ones, the old centre, quarters
    let mut bloecke: Vec<Baublock> = Vec::new();
    let mut zellen: Vec<Zelle> = Vec::new();
    let mut nr = 0u32;
    for mut f in faces {
        f.putzen();
        let m = innenpunkt(&f.p);
        if !drin(&plan.umriss, m) {
            continue;
        }
        if let Some((v, marke)) = vorgabe(&plan, &boden, &f, m) {
            bloecke.push(Baublock { b: f, v, zelle: nr, marke, anlage: None });
            nr += 1;
            continue;
        }
        let alt = plan.kerne.iter().any(|k| drin(k, m) && inhalt(&f.p) < 1.3 * inhalt(k).abs());
        let ha = inhalt(&f.p) / 10_000.0;
        let mut teile = Vec::new();
        if alt {
            teile.push(f);
        } else {
            // ---- large faces into quarters: streets that gather the others
            let raster = matches!(c.typ, Ortstyp::Blockstadt | Ortstyp::Planstadt | Ortstyp::Werkstadt | Ortstyp::Wiederaufbau);
            let (l, k) = if c.typ == Ortstyp::Blockstadt { (532.0, 399.0) } else if gross { (560.0, 390.0) } else { (330.0, 225.0) };
            let d = laenge(m) / plan.r;
            let s = if d < 0.45 && c.typ != Ortstyp::Blockstadt { 0.72 } else { 1.0 };
            let fest = plan.raster.map(|u| (u, if raster { 6.0 } else { 1.6 * (1.0 - smooth(0.25, 0.85, d)) }));
            let muster = Muster { lang: l * s, kurz: k * s, streu: 0.75 * (1.0 - 0.5 * c.plan), bogen: 0.30 * (1.0 - 0.8 * c.plan), skala: 0.45 * plan.r, flucht: 0.55, fest, hang: 0.9, mindest: if gross { 68.0 } else { 44.0 }, typ: [SAMMEL, SAMMEL] };
            if ha > 2.4 * l * k * s * s / 10_000.0 * 0.7 { teiler.teilen(f, &muster, &gewicht, &mut rng, &mut teile) } else { teile.push(f) }
        }
        for t in teile {
            let m = innenpunkt(&t.p);
            // (where the ring round an old centre has not closed its houses stand there all the same)
            let alt = alt || plan.kerne.iter().any(|k| drin(k, m) && rand_abstand(k, m) > 25.0);
            let zu_linie = |l: &[P]| an_linie(l, m).0;
            let (mut strasse, mut umfang) = (0.0, 0.0);
            for (i, k) in t.k.iter().enumerate() {
                let l = abstand(t.p[i], t.p[(i + 1) % t.p.len()]);
                umfang += l;
                strasse += if *k < KEINE { l } else { 0.0 };
            }
            zellen.push(Zelle {
                ha: inhalt(&t.p) / 10_000.0,
                d: plan.aussen(m),
                bahn: plan.schienen.iter().map(|s| zu_linie(&s.l)).fold(f32::MAX, f32::min),
                ufer: plan.ufer.iter().map(|l| zu_linie(l)).fold(f32::MAX, f32::min),
                steil: laenge(boden.gefaelle(m)),
                frei: boden.anteil(&t.p, 22.0),
                rand: t.k.contains(&RAND),
                // (where no street leads, or one passes by at one corner, nobody lives)
                v: if strasse < 0.18 * umfang && (strasse < 20.0 || inhalt(&t.p) > 3.0e4) { Viertel::Gruen } else if !alt { Viertel::Offen } else { match c.typ {
                    Ortstyp::Doerferstadt => Viertel::Dorfkern,
                    // (a village the city has swallowed)
                    t if gross && t != Ortstyp::Doppelstadt && plan.kerne.iter().skip(1).any(|k| drin(k, m)) => Viertel::Dorfkern,
                    Ortstyp::Metropole => Viertel::City,
                    _ => Viertel::Altstadt,
                } },
                m,
                b: t,
            });
        }
    }
    viertel_waehlen(&mut zellen, &plan, &c, &mut rng);
    // ---- quarters into blocks
    for z in zellen {
        let mut out = Vec::new();
        viertel::schneiden(&mut teiler, z.b, z.v, &plan, &c, &mut rng, &mut out);
        for b in out {
            if b.p.len() < 3 || inhalt(&b.p) < 90.0 {
                continue;
            }
            // (what could not be cut is a green the houses look onto)
            let v = if inhalt(&b.p) > 5.5e4 && super::viertel::wohnt(z.v) { Viertel::Gruen } else { z.v };
            bloecke.push(Baublock { b, v, zelle: nr, marke: None, anlage: None });
        }
        nr += 1;
    }
    for b in &bloecke {
        zeigen(b);
    }
    // ---- the streets, all in one graph again: what crosses has a corner there; what ends before a wall, the tracks or the open land has room to turn
    let mut alle = netz;
    for (l, t) in &teiler.zuege {
        alle.legen(l, *t);
    }
    let ein = |p: P| a.einfahrten.iter().any(|e| abstand(e.0, p) < 1.5);
    stichwege(&mut alle, 48.0);
    kappen(&mut alle, &ein, 44.0, 12.0);
    plan.boegen(&mut alle, false);
    let land = landwege(&mut alle, &plan.umriss, a.einfahrten, a.einwaerts, a.wasser);
    let mut bau = Bau::neu(a, &boden, c, Rng::new(rng.next_u64()));
    bau.strassen_ein(&alle);
    bau.landwege_ein(land);
    bau.b.umriss = plan.umriss.clone();
    viertel::bebauen(&mut bau, &plan, &mut bloecke);
    super::strassenbild::mauern(&mut bau, &plan);
    super::strassenbild::ausstatten(&mut bau);
    super::uferzone::gestalten(&mut bau, &plan);
    super::strassenbild::kreuzungen(&mut bau, &plan);
    bau.b.typ = Some(c.typ);
    bau.fertig()
}
