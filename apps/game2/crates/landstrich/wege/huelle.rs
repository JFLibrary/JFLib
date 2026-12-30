//! Does a long vehicle get round every corner?  A box as broad and as long as the largest that drives (HALB) goes along every street and round every
//! junction, from each arm to each other one; what is solid beside the way (houses, town walls, large things) must leave it room.  The strip of a street alone
//! does not say so: a corner house may stand behind its pavement and yet where a tank's tail swings, a town gate right behind a bend.

use super::form::Blick;
use super::raeumen::halb as ding_halb;
use super::*;
use crate::typen::*;
use crate::{Landstrich, Werk};
use alloc::vec;

/// half as broad, half as long as the largest vehicle
pub const HALB: [f32; 2] = [1.9, 5.0];
/// the circles one may drive round a corner (m, the middle of the vehicle): the widest that is free
const BOGEN: [f32; 6] = [15.0, 12.0, 10.0, 8.5, 7.5, 6.5];
/// sharper than this (cosine of the change of way) nobody goes round in one go: he turns on the spot, or in two goes
const SPITZ: f32 = -0.42;
/// what is lower than this over the street nobody drives under
const DURCH: f32 = 3.9;

/// something solid: which place's, which thing
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Was {
    /// its number in Bestand::trakte
    Trakt(u32),
    /// in Bestand::zaeune, the stretch
    Mauer(u32, u32),
    /// in Bestand::dinge
    Ding(u32),
    /// in Bestand::baeume
    Baum(u32),
}

/// a box: its middle, which way `a` goes (half as long that way), half as broad across
#[derive(Clone, Copy, Debug)]
pub struct Klotz {
    pub ort: u32,
    pub was: Was,
    pub m: P,
    pub u: P,
    pub a: f32,
    pub b: f32,
}

pub struct Kloetze {
    pub v: Vec<Klotz>,
    korb: Verzeichnis,
}

impl Kloetze {
    pub fn neu(l: &Landstrich) -> Kloetze {
        Kloetze::sammeln(l, false)
    }

    /// (`alles`: garden walls, trees, small things too: what a lorry in a bend must not brush)
    pub fn sammeln(l: &Landstrich, alles: bool) -> Kloetze {
        let mut v = Vec::new();
        // (a road that is closed is closed)
        for (n, o) in l.orte.iter().enumerate().filter(|o| !crate::sperren::ist(o.1)) {
            let (n, b) = (n as u32, &o.bestand);
            for h in b.haeuser.iter().filter(|h| !matches!(h.art, Hausart::Kran)) {
                for i in h.erster..h.erster + h.zahl as u32 {
                    let t = &b.trakte[i as usize];
                    if t.ab < DURCH {
                        v.push(Klotz { ort: n, was: Was::Trakt(i), m: (o.x + t.x, o.z + t.z), u: innen(t.hin), a: 0.5 * t.breit, b: 0.5 * t.tief });
                    }
                }
            }
            for (q, z) in b.zaeune.iter().enumerate() {
                let dick = match z.art {
                    Zaunart::Stadtmauer => 0.7,
                    Zaunart::Mauer | Zaunart::Bruchsteinmauer if alles || z.hoch >= 2.6 => 0.15,
                    _ => continue,
                };
                for (i, w) in z.punkte.windows(2).enumerate() {
                    let l = abstand(w[0], w[1]);
                    if l > 0.05 {
                        v.push(Klotz { ort: n, was: Was::Mauer(q as u32, i as u32), m: plus((o.x, o.z), mi(w[0], w[1], 0.5)), u: mal(minus(w[1], w[0]), 1.0 / l), a: 0.5 * l, b: dick });
                    }
                }
            }
            if alles {
                v.extend(b.baeume.iter().enumerate().map(|(q, t)| Klotz { ort: n, was: Was::Baum(q as u32), m: (o.x + t.x, o.z + t.z), u: (1.0, 0.0), a: 0.2, b: 0.2 }));
            }
            for (q, d) in b.dinge.iter().enumerate() {
                use Dingart as D;
                if alles && matches!(d.art, D::Kiosk | D::Litfasssaeule | D::Telefonzelle | D::Stromkasten | D::Schuettgut | D::Misthaufen | D::Wohnwagen | D::Baustoffe | D::Gewaechshaus | D::Steinpalette | D::Bauwagen) {
                    let (b, a) = ding_halb(d.art);
                    v.push(Klotz { ort: n, was: Was::Ding(q as u32), m: (o.x + d.x, o.z + d.z), u: d.hin, a, b });
                }
                if matches!(d.art, D::Container | D::Gueterwagen | D::Kesselwagen | D::Flachwagen | D::Lokomotive | D::Denkmal | D::Brunnen | D::Panzersperre | D::Schuttmulde | D::Baukran | D::Felsblock) {
                    // (freight cars: game2_core ding_halb)
                    let (b, a) = match d.art { D::Gueterwagen | D::Kesselwagen | D::Flachwagen => (1.4, 6.2), D::Lokomotive => (1.5, 7.0), D::Baukran => (0.7, 0.7), D::Felsblock => { let g = 0.6 + (d.wurf & 255) as f32 / 160.0; (1.15 * g, g) } a => ding_halb(a) };
                    v.push(Klotz { ort: n, was: Was::Ding(q as u32), m: (o.x + d.x, o.z + d.z), u: d.hin, a, b });
                }
            }
        }
        let korb = Verzeichnis::mit(50.0, &v.iter().map(|k| { let r = |x: f32, y: f32| k.a * x.abs() + k.b * y.abs(); let (x, z) = (r(k.u.0, k.u.1), r(k.u.1, k.u.0)); [k.m.0 - x, k.m.1 - z, k.m.0 + x, k.m.1 + z] }).collect::<Vec<_>>());
        Kloetze { v, korb }
    }

    /// what a vehicle touches that stands there and looks along `r`
    fn trifft(&self, p: P, r: P, hin: &mut Vec<u32>) {
        self.trifft_mit(HALB, p, r, hin);
    }

    pub(super) fn trifft_mit(&self, halb: [f32; 2], p: P, r: P, hin: &mut Vec<u32>) {
        let e = halb[0] + halb[1];
        for i in self.korb.kasten([p.0 - e, p.1 - e, p.0 + e, p.1 + e]) {
            let k = &self.v[i as usize];
            if kisten(p, r, halb[1], halb[0], k.m, k.u, k.a, k.b, 0.05) && !hin.contains(&i) {
                hin.push(i);
            }
        }
    }
}

/// one drives there: a street from a lane on, a road of the region but the motorway's
pub(super) fn faehrt(k: &Kante) -> bool {
    k.strasse() && !matches!(k.art, Art::Autobahn | Art::Rampe | Art::Waldweg | Art::Feldweg) && !k.gesperrt
}

/// a place where it is too narrow: where, what stands there (of the way that is freest)
#[derive(Clone, Debug)]
pub struct Enge {
    pub p: P,
    pub was: Vec<u32>,
}

/// round a junction from an arm to another
fn um_die_ecke(kl: &Kloetze, kn: &Knoten, a: &Blick, b: &Blick) -> Option<Enge> {
    let um = kn.um;
    // (which way they go some metres from here)
    let weit = |x: &Blick| x.k.lang().min(14.0);
    let (ra, rb) = (einheit(minus(a.ort(weit(a), 0.0), kn.p)), einheit(minus(b.ort(weit(b), 0.0), kn.p)));
    // (straight on: cos 1)
    let gerade = -skalar(ra, rb);
    let mut best: Option<Vec<u32>>;
    if gerade < SPITZ {
        // ---- on the spot: a circle his corners go round in, and out along the arm
        let mut v = Vec::new();
        for i in 0..12 {
            kl.trifft(plus(um, kn.p), richtung(i as f32 / 12.0 * core::f32::consts::PI), &mut v);
        }
        for t in [2.0f32, 4.0, 6.0] {
            for x in [a, b] {
                if x.k.lang() > t + 5.0 {
                    kl.trifft(plus(um, x.ort(t, 0.0)), x.richtung(t), &mut v);
                }
            }
        }
        best = Some(v);
    } else {
        // (half the change of way)
        let halb_cos = sqrt_fast(0.5 * (1.0 + gerade).max(0.0)).max(0.05);
        let halb_tan = sqrt_fast((1.0 - gerade).max(0.0) / (1.0 + gerade).max(0.01));
        // ---- along both arms as they lie (a bend that only happens to have a junction in it)
        let stelle = |u: f32| if u < 0.0 { a.ort((-u).min(a.k.lang()), 0.0) } else { b.ort(u.min(b.k.lang()), 0.0) };
        let mut v = Vec::new();
        for i in -10..=10 {
            let u = 0.8 * i as f32;
            kl.trifft(plus(um, stelle(u)), einheit(minus(stelle(u + 4.0), stelle(u - 4.0))), &mut v);
        }
        if v.is_empty() {
            return None;
        }
        best = Some(v);
        // (away from the corner)
        let aus = if halb_tan < 0.1 { (0.0, 0.0) } else { einheit(minus((0.0, 0.0), plus(ra, rb))) };
        'wege: for schwenk in [0.0f32, 1.0] {
            // (he may swing out as far as the carriageway lets him)
            let s = schwenk * (a.breite(12.0)[0].min(b.breite(12.0)[0]) - HALB[0] - 0.1).clamp(0.0, 1.6);
            if schwenk > 0.0 && (s < 0.1 || halb_tan < 0.1) {
                break;
            }
            'bogen: for r in BOGEN {
                let t = r * halb_tan;
                if t > 22.0 {
                    continue;
                }
                let ecke = plus(kn.p, mal(aus, s / halb_cos));
                let [sa, sb] = [ra, rb].map(|r| if skalar(innen(r), aus) > 0.0 { s } else { -s });
                let auf = |x: &Blick, t: f32, s: f32| if x.k.lang() >= t { x.ort(t, s) } else { hin(x.ort(x.k.lang(), s), x.richtung(x.k.lang()), t - x.k.lang()) };
                let (pa, pb) = (auf(a, t, sa), auf(b, t, sb));
                let mut v = Vec::new();
                let n = (2.0 * t / 0.8) as i32 + 6;
                let an = |q: f32| {
                    // (a circle as a rational curve over the corner)
                    let (u, m, o) = ((1.0 - q) * (1.0 - q), 2.0 * q * (1.0 - q) * halb_cos, q * q);
                    let g = 1.0 / (u + m + o);
                    ((pa.0 * u + ecke.0 * m + pb.0 * o) * g, (pa.1 * u + ecke.1 * m + pb.1 * o) * g)
                };
                for i in 0..=n {
                    let q = i as f32 / n as f32;
                    let (p, d) = (an(q), minus(an((q + 0.04).min(1.0)), an((q - 0.04).max(0.0))));
                    kl.trifft(plus(um, p), if abstand2(d, (0.0, 0.0)) > 1e-8 { einheit(d) } else { rb }, &mut v);
                    if best.as_ref().is_some_and(|b| v.len() >= b.len()) {
                        continue 'bogen;
                    }
                }
                let frei = v.is_empty();
                best = Some(v);
                if frei {
                    break 'wege;
                }
            }
        }
    }
    best.filter(|b| !b.is_empty()).map(|was| Enge { p: plus(um, kn.p), was })
}

/// along an edge: at each step the middle of the street or as far beside it as its carriageway lets the vehicle
fn entlang(kl: &Kloetze, k: &Kante, hin: &mut Vec<Enge>) {
    const JE: f32 = 1.6;
    let lang = k.lang();
    let (von, bis) = (k.ab[0].max(1.0), lang - k.ab[1].max(1.0));
    let mut s = von;
    let mut auf: Option<Enge> = None;
    while s <= bis {
        let (a, b) = (k.ort((s - 4.0).max(0.0), 0.0), k.ort((s + 4.0).min(lang), 0.0));
        let r = einheit(minus(b, a));
        // (in a bend the middle of its long side lies further in than its ends)
        let luft = (k.breite(s)[0] - HALB[0]).clamp(0.0, 1.6);
        let mut best: Option<Vec<u32>> = None;
        for q in [0.0f32, 0.5, -0.5, 1.0, -1.0] {
            let mut v = Vec::new();
            kl.trifft(plus(k.um, k.ort(s, q * luft)), r, &mut v);
            if best.as_ref().is_none_or(|b| v.len() < b.len()) {
                best = Some(v);
            }
            if best.as_ref().is_some_and(|b| b.is_empty()) {
                break;
            }
        }
        // (one place for as long as something stands there)
        match best.filter(|b| !b.is_empty()) {
            Some(v) => { let e = auf.get_or_insert_with(|| Enge { p: plus(k.um, k.ort(s, 0.0)), was: Vec::new() }); for i in v { if !e.was.contains(&i) { e.was.push(i); } } }
            None => hin.extend(auf.take()),
        }
        s += JE;
    }
    hin.extend(auf);
}

/// every place where the largest vehicle does not get along a street or round a junction
pub fn engen(l: &Landstrich, kl: &Kloetze, werk: &Werk) -> Vec<Enge> {
    let w = &l.wege;
    const JE: usize = 128;
    let mut v: Vec<Enge> = werk.alle(w.kanten.len().div_ceil(JE), &|t| {
        let mut v = Vec::new();
        for k in w.kanten[t * JE..((t + 1) * JE).min(w.kanten.len())].iter().filter(|k| faehrt(k)) {
            entlang(kl, k, &mut v);
        }
        v
    }).into_iter().flatten().collect();
    v.extend(werk.alle(w.knoten.len().div_ceil(JE), &|t| {
        let mut v = Vec::new();
        for kn in w.knoten[t * JE..((t + 1) * JE).min(w.knoten.len())].iter().filter(|k| k.zahl > 0 && k.insel == 0.0) {
            let arme: Vec<Blick> = kn.arme.iter().filter(|a| a.mit).map(|a| w.arm(a)).filter(|b| faehrt(b.k)).collect();
            for i in 0..arme.len() {
                for j in i + 1..arme.len() {
                    v.extend(um_die_ecke(kl, kn, &arme[i], &arme[j]));
                }
            }
        }
        v
    }).into_iter().flatten());
    v
}

/// a platform's roof ends where a street crosses the rails: what is left of it on the longer side (None: nothing worth it)
fn dach_kuerzer(w: &Wegenetz, o: P, t: &Trakt) -> Option<Trakt> {
    let n = (t.breit / 0.5) as usize + 1;
    let frei: Vec<bool> = (0..=n).map(|i| { let a = 2.0 * i as f32 / n as f32 - 1.0; [-1.0f32, 0.0, 1.0].iter().all(|c| { let p = plus(o, t.ecke(a, *c)); w.nah(p.0, p.1) > 0.8 }) }).collect();
    if frei.iter().all(|f| *f) {
        return Some(*t);
    }
    let mut best = (0usize, 0usize);
    let mut i = 0;
    while i <= n {
        let ab = i;
        while i <= n && frei[i] {
            i += 1;
        }
        if i - ab > best.1 - best.0 {
            best = (ab, i);
        }
        i += 1;
    }
    let an = |i: usize| i as f32 / n as f32 * t.breit - 0.5 * t.breit;
    let (a, b) = (an(best.0), an(best.1.saturating_sub(1).max(best.0)));
    let mitte = t.ecke((a + b) / t.breit, 0.0);
    (b - a > 7.0).then_some(Trakt { breit: b - a, x: mitte.0, z: mitte.1, ..*t })
}

/// What leaves no room gives way, a little at a time: a house becomes narrower on the side that faces the corner (one that has nothing left is not built), a wall
/// opens, a thing goes; and no platform's roof reaches over a street  -> how many places there were
pub(crate) fn freimachen(l: &mut Landstrich, werk: &Werk) -> u32 {
    let ich = &*l;
    let daecher: Vec<Vec<(u32, Option<Trakt>)>> = werk.alle(ich.orte.len(), &|n| {
        let o = &ich.orte[n];
        o.bestand.haeuser.iter().enumerate().filter(|h| h.1.art == Hausart::Bahnsteigdach).filter_map(|(k, h)| {
            let t = &o.bestand.trakte[h.erster as usize];
            let neu = dach_kuerzer(&ich.wege, (o.x, o.z), t);
            neu.is_none_or(|q| q.breit != t.breit).then_some((k as u32, neu))
        }).collect()
    });
    for (o, v) in l.orte.iter_mut().zip(daecher).filter(|x| !x.1.is_empty()) {
        let mut fort = vec![false; o.bestand.haeuser.len()];
        for (k, t) in v {
            let i = o.bestand.haeuser[k as usize].erster as usize;
            match t { Some(t) => o.bestand.trakte[i] = t, None => fort[k as usize] = true }
        }
        super::anbindung::ohne_haeuser(o, &fort);
    }
    let mut zuerst = 0;
    for runde in 0..14 {
        let kl = Kloetze::neu(l);
        let e = engen(l, &kl, werk);
        if runde == 0 {
            zuerst = e.len() as u32;
        }
        if e.is_empty() {
            break;
        }
        // (each thing once a round, from the first place that wants it out of its way)
        let mut dran: Vec<(u32, P)> = Vec::new();
        for e in &e {
            for &i in &e.was {
                if !dran.iter().any(|d| d.0 == i) {
                    dran.push((i, e.p));
                }
            }
        }
        dran.sort_by_key(|d| (kl.v[d.0 as usize].ort, kl.v[d.0 as usize].was));
        for teil in dran.chunk_by(|a, b| kl.v[a.0 as usize].ort == kl.v[b.0 as usize].ort) {
            let o = &mut l.orte[kl.v[teil[0].0 as usize].ort as usize];
            let mut fort = vec![false; o.bestand.haeuser.len()];
            let (mut ohne, mut offen): (Vec<u32>, Vec<P>) = Default::default();
            for &(i, p) in teil {
                let q = (p.0 - o.x, p.1 - o.z);
                match kl.v[i as usize].was {
                    Was::Trakt(i) => {
                        let t = &mut o.bestand.trakte[i as usize];
                        let (u, v) = t.innen(q.0, q.1);
                        let mut klein = true;
                        // (the side that faces it; at a corner both)
                        for (quer, weit) in [(true, u.abs() - 0.5 * t.breit), (false, v.abs() - 0.5 * t.tief)] {
                            let mass = if quer { t.breit } else { t.tief };
                            if weit < -0.3 && runde < 10 || mass - 0.5 < 4.0 {
                                continue;
                            }
                            let vor = if if quer { u } else { v } > 0.0 { 1.0 } else { -1.0 };
                            let (a, b) = (t.ecke(0.0, 0.0), if quer { t.ecke(vor, 0.0) } else { t.ecke(0.0, vor) });
                            let r = einheit(minus(b, a));
                            if quer { t.breit -= 0.5 } else { t.tief -= 0.5 }
                            (t.x, t.z) = hin((t.x, t.z), r, -0.25);
                            klein = false;
                        }
                        if klein && let Some(h) = o.bestand.haeuser.iter().position(|h| (h.erster..h.erster + h.zahl as u32).contains(&i)) {
                            fort[h] = true;
                        }
                    }
                    Was::Mauer(..) => offen.push(q),
                    Was::Ding(i) => ohne.push(i),
                    Was::Baum(_) => {}
                }
            }
            if !ohne.is_empty() {
                let mut n = 0;
                o.bestand.dinge.retain(|_| { n += 1; !ohne.contains(&(n - 1)) });
            }
            if !offen.is_empty() {
                let frei = |p: P| offen.iter().all(|q| abstand(*q, p) > 7.0 + 0.6 * runde as f32);
                o.bestand.zaeune = core::mem::take(&mut o.bestand.zaeune).into_iter().flat_map(|z| {
                    if !matches!(z.art, Zaunart::Stadtmauer | Zaunart::Mauer | Zaunart::Bruchsteinmauer) || z.punkte.windows(2).all(|w| offen.iter().all(|q| lot(*q, w[0], w[1]).0 > 400.0)) {
                        return vec![z];
                    }
                    crate::siedlung::plan::teile_wo(&z.punkte, 0.7, &frei).into_iter().filter(|t| bogenmass(t) > 0.8).map(|t| Zaun { punkte: t, art: z.art, hoch: z.hoch }).collect()
                }).collect();
            }
            super::anbindung::ohne_haeuser(o, &fort);
        }
    }
    nicht_im_haus(l, werk);
    zuerst
}

/// a workshop or a row of garages put into a yard where cars were parked already: those go
fn nicht_im_haus(l: &mut Landstrich, werk: &Werk) {
    let ich = &*l;
    let fort: Vec<Vec<bool>> = werk.alle(ich.orte.len(), &|n| {
        let b = &ich.orte[n].bestand;
        b.dinge.iter().map(|d| {
            matches!(d.art, Dingart::Auto | Dingart::Lieferwagen | Dingart::Lastwagen | Dingart::Anhaenger) && b.haeuser.iter().filter(|h| (h.x - d.x).abs() < h.r + 3.0 && (h.z - d.z).abs() < h.r + 3.0).any(|h| {
                b.teile(h).iter().filter(|t| t.ab < 0.1).any(|t| [-1.3f32, 0.0, 1.3].iter().any(|s| {
                    let (u, v) = t.innen(d.x + d.hin.0 * s, d.z + d.hin.1 * s);
                    u.abs() < 0.5 * t.breit && v.abs() < 0.5 * t.tief
                }))
            })
        }).collect()
    });
    for (o, f) in l.orte.iter_mut().zip(fort).filter(|x| x.1.contains(&true)) {
        let mut n = 0;
        o.bestand.dinge.retain(|_| { n += 1; !f[n - 1] });
    }
}
