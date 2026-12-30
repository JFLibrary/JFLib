//! What crosses what, measured on the finished land: is there water under every bridge, how much room is over it; where do rails lie that nobody would lay
//! there; at which angle do roads go over them.  The game's tests hold these numbers (group landstrich, part querungen), tools show the places.

use crate::noise::sqrt_fast;
use crate::orte::OrtArt;
use crate::siedlung::geo::*;
use crate::typen::*;
use crate::wege::{Streifen, KEINER};
use crate::{Landstrich, Werk};
use alloc::vec::Vec;

/// a bridge over water
#[derive(Clone, Debug)]
pub struct Bruecke {
    /// a place's street's (its number in Wegenetz::bruecken), else the region's (of Netz::bruecken)
    pub oertlich: bool,
    pub nr: u32,
    pub klasse: Klasse,
    pub art: Brueckenart,
    /// its middle over the water, its way there
    pub ort: P,
    pub hin: P,
    /// in a city or a town
    pub stadt: bool,
    pub lang: f32,
    /// how far it goes over water, half as wide as that is by itself; do boats go there
    pub wasser: f32,
    pub halb: f32,
    pub schiffbar: bool,
    /// how high its underside is over the water: in the middle of it, at the lowest place
    pub licht: [f32; 2],
    /// how high the ground comes over the natural bed under it at the worst place, how much of its area over water is no water (share)
    pub boden: f32,
    pub trocken: f32,
}

/// how much room there has to be over water, over a street, over rails (m)
pub const LICHT_BOOT: f32 = 4.5;
pub const LICHT_WASSER: f32 = 2.0;
pub const LICHT_STRASSE: f32 = 4.7;
pub const LICHT_BAHN: f32 = 6.0;

/// a bridge of the region or of a place as it goes over water (None: over none)
fn eine(l: &Landstrich, b: &crate::typen::Bruecke, oertlich: bool, nr: u32) -> Option<Bruecke> {
    let lang = b.lang();
    let n = (lang / 1.0) as usize + 1;
    let mut nass: Vec<(f32, f32, f32)> = Vec::new();
    let (mut boden, mut trocken, mut zahl) = (0.0f32, 0u32, 0u32);
    let mut halb = 0.0f32;
    let mut schiffbar = false;
    let u = b.bauhoehe();
    for i in 0..=n {
        let s = lang * i as f32 / n as f32;
        let (p, y, hin_) = b.an(s);
        // ---- across it: from edge to edge and a little out
        for q in -4..=4 {
            let p = hin(p, innen(hin_), q as f32 / 4.0 * (b.halb + 0.8));
            let Some((spiegel, tief)) = l.wasser.tiefe(p.0, p.1).filter(|t| t.1 > 0.25) else { continue };
            let h = l.hoehe(p.0, p.1);
            boden = boden.max(h - (spiegel - tief));
            zahl += 1;
            trocken += u32::from(h > spiegel - 0.1);
        }
        if let Some((spiegel, _)) = l.wasser.tiefe(p.0, p.1).filter(|t| t.1 > 0.05) {
            nass.push((s, y - u - spiegel, spiegel));
            schiffbar |= l.wasser.schiffbar(p.0, p.1);
            halb = halb.max(l.wasser.fluss(p.0, p.1).filter(|f| f[0] < 0.0).map_or(20.0, |f| f[2]));
        }
    }
    if nass.len() < 2 {
        return None;
    }
    let m = nass[nass.len() / 2];
    let (ort, _, hin_) = b.an(m.0);
    let wasser = nass.len() as f32 * lang / n as f32;
    let stadt = l.orte.iter().any(|o| matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt) && abstand((o.x, o.z), ort) < o.radius);
    let tiefste = nass.iter().map(|q| q.1).fold(f32::MAX, f32::min);
    Some(Bruecke { oertlich, nr, klasse: b.klasse, art: b.art, ort, hin: hin_, stadt, lang, wasser, halb, schiffbar, licht: [m.1, tiefste], boden, trocken: trocken as f32 / zahl.max(1) as f32 })
}

/// every bridge over water
pub fn bruecken(l: &Landstrich, werk: &Werk) -> Vec<Bruecke> {
    let (a, b) = (&l.netz.bruecken, &l.wege.bruecken);
    werk.alle(a.len() + b.len(), &|n| if n < a.len() { eine(l, &a[n], false, n as u32) } else { eine(l, &b[n - a.len()], true, (n - a.len()) as u32) }).into_iter().flatten().collect()
}

/// a street, a road, a path that lies in water where no bridge carries it: where, how wide the water is by half, is it one for wheels
pub fn furten(l: &Landstrich, werk: &Werk) -> Vec<(P, f32, bool)> {
    werk.alle(l.wege.kanten.len(), &|n| {
        let k = &l.wege.kanten[n];
        let mut v: Vec<(P, f32, bool)> = Vec::new();
        let m = (k.lang() / 1.5) as usize + 1;
        for i in 0..=m {
            let s = k.lang() * i as f32 / m as f32;
            if k.oben(s) || k.unter.iter().any(|u| s >= u[0] && s <= u[1]) || k.hoch.iter().any(|h| s > h[0] - 1.0 && s < h[1] + 1.0) {
                continue;
            }
            let p = plus(k.ort(s, 0.0), k.um);
            if let Some((_, t)) = l.wasser.tiefe(p.0, p.1).filter(|t| t.1 > 0.15) && v.last().is_none_or(|q| abstand(q.0, p) > 60.0) {
                let _ = t;
                v.push((p, l.wasser.fluss(p.0, p.1).filter(|f| f[0] < 0.0).map_or(20.0, |f| f[2]), k.strasse()));
            }
        }
        v
    }).into_iter().flatten().collect()
}

/// what rails lie on that they should not
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Worauf {
    /// a street's carriageway or its pavement along the rails, or a junction
    Strasse,
    Platz,
    Hof,
    Garten,
    Haus,
    /// a wall or a fence across them
    Zaun,
}

pub const WORAUF: usize = 6;

/// a stretch of rails where they do not belong: what lies there, where, how long (m), of the region's own line or of a place's
#[derive(Clone, Copy, Debug)]
pub struct Gleisfehler {
    pub was: Worauf,
    pub ort: P,
    pub lang: f32,
    pub oertlich: bool,
}

/// where a road or a street crosses rails on one level: the angle between both (degrees, 90: square), how far the nearest junction's surface is (m)
#[derive(Clone, Copy, Debug)]
pub struct Uebergang {
    pub ort: P,
    pub winkel: f32,
    pub kreuzung: f32,
    /// how sharply the road bends within 12 m of it (degrees)
    pub knick: f32,
    pub oertlich: bool,
}

/// all rails of a land: the region's lines and the places' own, each a line of points with the half width that has to be free
fn gleise(l: &Landstrich) -> Vec<(Vec<P>, f32, bool)> {
    let mut v: Vec<(Vec<P>, f32, bool)> = Vec::new();
    for s in l.netz.strassen.iter().filter(|s| s.klasse == Klasse::Bahn) {
        let mut t: Vec<P> = Vec::new();
        for i in 0..s.punkte.len() {
            let frei = !s.bruecke[i] && !s.tunnel[i];
            if frei {
                t.push(s.punkte[i]);
            }
            if (!frei || i + 1 == s.punkte.len()) && t.len() > 1 {
                v.push((core::mem::take(&mut t), s.halb, false));
            } else if !frei {
                t.clear();
            }
        }
    }
    for o in &l.orte {
        v.extend(o.bestand.gleise.iter().filter(|g| g.len() > 1).map(|g| (g.iter().map(|p| (p.0 + o.x, p.1 + o.z)).collect(), 2.2, true)));
    }
    v
}

/// where rails lie on streets, squares, yards, gardens, in houses; what crosses them square and straight is a level crossing and no fault
pub fn gleisfehler(l: &Landstrich, werk: &Werk) -> Vec<Gleisfehler> {
    let alle = gleise(l);
    werk.alle(alle.len(), &|n| {
        let (g, halb, oertlich) = &alle[n];
        let mut v: Vec<Gleisfehler> = Vec::new();
        let ganz = bogenmass(g);
        let m = (ganz / 2.0) as usize + 1;
        let je = ganz / m as f32;
        for i in 0..=m {
            let (p, d) = an_stelle(g, i as f32 * je);
            let Some(was) = worauf(l, p, d, *halb, *oertlich) else { continue };
            match v.last_mut() {
                Some(f) if f.was == was && abstand(f.ort, p) < f.lang + 6.0 * je => f.lang += je,
                _ => v.push(Gleisfehler { was, ort: p, lang: je, oertlich: *oertlich }),
            }
        }
        v
    }).into_iter().flatten().collect()
}

fn worauf(l: &Landstrich, p: P, d: P, halb: f32, oertlich: bool) -> Option<Worauf> {
    // ---- a street: across it is a crossing, along it or in a junction it is a fault
    for q in [0.0, -0.7 * halb, 0.7 * halb] {
        let x = hin(p, innen(d), q);
        if let Some(s) = l.wege.an(x.0, x.1).filter(|s| s.was <= Streifen::Gehweg) {
            if s.kante == KEINER {
                return Some(Worauf::Strasse);
            }
            let k = &l.wege.kanten[s.kante as usize];
            let (_, w) = an_linie(&k.punkte, minus(x, k.um));
            if skalar(k.richtung(w), d).abs() > 0.72 {
                return Some(Worauf::Strasse);
            }
        }
    }
    for &n in l.ortskorb.an(p.0, p.1) {
        let o = &l.orte[n as usize];
        let q = minus(p, (o.x, o.z));
        for x in [0.0, -0.9 * halb, 0.9 * halb] {
            let q = hin(q, innen(d), x);
            for &h in o.haeuser_bei(q.0 + o.x, q.1 + o.z) {
                if o.bestand.haeuser[h as usize].art != Hausart::Bahnsteigdach && o.bestand.teile(&o.bestand.haeuser[h as usize]).iter().any(|t| { let (u, v) = t.innen(q.0, q.1); t.ab < 4.5 && u.abs() < 0.5 * t.breit && v.abs() < 0.5 * t.tief }) {
                    return Some(Worauf::Haus);
                }
            }
        }
        if o.bestand.zaeune.iter().filter(|z| z.art != Zaunart::Freileitung).any(|z| z.punkte.windows(2).any(|w| schnitt(w[0], w[1], hin(q, d, -1.0), hin(q, d, 1.0)).is_some())) {
            return Some(Worauf::Zaun);
        }
        // (the uppermost ground counts)
        if let Some(f) = o.bestand.flaechen.iter().rev().find(|f| drin(&f.ecken, q)) {
            use Grund as G;
            let was = match f.art {
                G::Platten | G::Parkplatz | G::Landeplatz | G::Startbahn | G::Exerzierplatz => Some(Worauf::Platz),
                G::Pflaster if !oertlich => Some(Worauf::Platz),
                // (a works' own tracks may lie in its yard)
                G::Hof | G::Asphalt | G::Beton | G::Lagerplatz if !oertlich => Some(Worauf::Hof),
                G::Garten | G::Nutzgarten | G::Park | G::Obst | G::Sportplatz | G::Tennisplatz | G::Friedhof | G::Spielplatz | G::Teich | G::Becken => Some(Worauf::Garten),
                _ => None,
            };
            if was.is_some() {
                return was;
            }
        }
    }
    None
}

/// every level crossing of wheels and rails
pub fn uebergaenge(l: &Landstrich, werk: &Werk) -> Vec<Uebergang> {
    let alle = gleise(l);
    let kaesten: Vec<([f32; 4], u32, u32)> = alle.iter().enumerate().flat_map(|(n, g)| g.0.windows(2).enumerate().map(move |(i, w)| ([w[0].0.min(w[1].0), w[0].1.min(w[1].1), w[0].0.max(w[1].0), w[0].1.max(w[1].1)], n as u32, i as u32))).collect();
    let korb = crate::Verzeichnis::mit(100.0, &kaesten.iter().map(|k| k.0).collect::<Vec<_>>());
    werk.alle(l.wege.kanten.len(), &|n| {
        let k = &l.wege.kanten[n];
        let mut v = Vec::new();
        if k.gasse == Some(Gassenart::Fussweg) {
            return v;
        }
        for i in 1..k.punkte.len() {
            let (a, b) = (plus(k.punkte[i - 1], k.um), plus(k.punkte[i], k.um));
            for t in korb.kasten([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]) {
                let (_, g, j) = kaesten[t as usize];
                let g = &alle[g as usize];
                let (c, e) = (g.0[j as usize], g.0[j as usize + 1]);
                let Some((u, _)) = schnitt(a, b, c, e) else { continue };
                let s = k.s[i - 1] + (k.s[i] - k.s[i - 1]) * u;
                if k.oben(s) || k.unter.iter().any(|u| s >= u[0] && s <= u[1]) {
                    continue;
                }
                let p = mi(a, b, u);
                // (a street under a railway on its bank goes below it: no such thing is built without a bridge)
                let cos = skalar(einheit(minus(b, a)), einheit(minus(e, c))).abs().min(1.0);
                let winkel = crate::math::atan2(sqrt_fast((1.0 - cos * cos).max(0.0)), cos).to_degrees();
                let kreuzung = (s - k.ab[0]).min(k.lang() - k.ab[1] - s);
                let (d0, d1) = (k.richtung((s - 12.0).max(0.0)), k.richtung((s + 12.0).min(k.lang())));
                let knick = crate::math::atan2(kreuz(d0, d1).abs(), skalar(d0, d1)).to_degrees();
                v.push(Uebergang { ort: p, winkel, kreuzung, knick, oertlich: g.2 });
            }
        }
        v
    }).into_iter().flatten().collect()
}

/// garden walls, fences, hedges that stand in the water: where, how many metres
pub fn zaeune_im_wasser(l: &Landstrich, werk: &Werk) -> Vec<(P, f32)> {
    werk.alle(l.orte.len(), &|n| {
        let o = &l.orte[n];
        o.bestand.zaeune.iter().filter(|z| z.art.im_garten()).filter_map(|z| {
            let v: Vec<P> = gleichmaessig(&z.punkte, 0.5).into_iter().filter(|p| l.wasser.nass(o.x + p.0, o.z + p.1, -0.3)).collect();
            v.first().map(|p| (plus(*p, (o.x, o.z)), 0.5 * v.len() as f32))
        }).collect::<Vec<_>>()
    }).into_iter().flatten().collect()
}

/// a level crossing's slabs: how far the ground comes up through them at the worst place, how far the way's surface lies beside the rails' heads (m)
pub fn platten(l: &Landstrich, werk: &Werk) -> Vec<(P, f32, f32)> {
    werk.alle(l.wege.kanten.len(), &|n| {
        let k = &l.wege.kanten[n];
        k.bahn.iter().filter(|b| !b.folgt || b.steigt != 0.0).map(|b| {
            let hin = k.richtung(b.s);
            let (_, cot) = b.schraeg(hin);
            let [halb, seite] = k.breite(b.s);
            let breit = halb + if k.profil.bord { seite } else { 0.0 };
            let (mut boden, mut neben) = (-1.0f32, 0.0f32);
            for i in -8..=8 {
                let ab = breit * i as f32 / 8.0;
                for q in [-1.2f32, 0.0, 1.2] {
                    let s = b.s + ab * cot + q;
                    let p = plus(k.ort(s, ab), k.um);
                    // (as high as the rails themselves are there)
                    let kopf = l.netz.korb.an(p.0, p.1).iter().map(|&t| &l.netz.stuecke[t as usize]).filter(|t| t.klasse == Klasse::Bahn && !t.tunnel && !t.bruecke).map(|t| { let (d, u) = lot(p, t.a, t.b); (d, t.y[0] + (t.y[1] - t.y[0]) * u + crate::netz::SCHIENENKOPF) }).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|a| a.0 < 36.0);
                    if let Some((_, y)) = kopf {
                        boden = boden.max(l.hoehe(p.0, p.1) - y);
                        let f = k.flaeche(s, ab);
                        if !f.is_nan() { neben = neben.max((f - y).abs()); }
                    }
                }
            }
            (plus(k.ort(b.s, 0.0), k.um), boden, neben)
        }).collect::<Vec<_>>()
    }).into_iter().flatten().collect()
}

/// a street, a road or rails that go under a bridge: how much room there is over them (m)
#[derive(Clone, Copy, Debug)]
pub struct Darunter {
    pub ort: P,
    /// rails below, else wheels
    pub bahn: bool,
    /// the bridge: a place's own (its number in Wegenetz::bruecken), else the region's
    pub oertlich: bool,
    pub nr: u32,
    pub licht: f32,
}

/// what goes under every bridge on land
pub fn darunter(l: &Landstrich, werk: &Werk) -> Vec<Darunter> {
    // ---- the pieces of all ways that lie on the ground, and how high
    let mut v: Vec<(P, P, [f32; 2], bool)> = Vec::new();
    for k in l.wege.kanten.iter().filter(|k| k.gasse != Some(Gassenart::Fussweg) && k.klasse != Some(Klasse::Waldweg)) {
        for i in 1..k.punkte.len() {
            let m = 0.5 * (k.s[i - 1] + k.s[i]);
            if k.oben(m) {
                continue;
            }
            let (a, b) = (plus(k.punkte[i - 1], k.um), plus(k.punkte[i], k.um));
            let y = [a, b].map(|p| l.hoehe(p.0, p.1));
            let y = [0usize, 1].map(|j| k.y.get(i - 1 + j).copied().filter(|y| !y.is_nan()).unwrap_or(y[j]));
            v.push((a, b, y, false));
        }
    }
    for s in l.netz.strassen.iter().filter(|s| s.klasse == Klasse::Bahn) {
        for i in 1..s.punkte.len() {
            if !s.bruecke[i - 1] && !s.bruecke[i] && !s.tunnel[i - 1] {
                v.push((s.punkte[i - 1], s.punkte[i], [s.y[i - 1], s.y[i]], true));
            }
        }
    }
    let korb = crate::Verzeichnis::mit(100.0, &v.iter().map(|t| [t.0 .0.min(t.1 .0), t.0 .1.min(t.1 .1), t.0 .0.max(t.1 .0), t.0 .1.max(t.1 .1)]).collect::<Vec<_>>());
    let (a, b) = (&l.netz.bruecken, &l.wege.bruecken);
    werk.alle(a.len() + b.len(), &|n| {
        let (b, oertlich, nr) = if n < a.len() { (&a[n], false, n as u32) } else { (&b[n - a.len()], true, (n - a.len()) as u32) };
        let mut r: Vec<Darunter> = Vec::new();
        for q in b.linie.windows(2) {
            let ((p, y0), (e, y1)) = (q[0], q[1]);
            for t in korb.kasten([p.0.min(e.0), p.1.min(e.1), p.0.max(e.0), p.1.max(e.1)]) {
                let (c, d, y, bahn) = v[t as usize];
                let Some((u, w)) = schnitt(p, e, c, d) else { continue };
                // (its own way runs on beside it, another one joins it at its end)
                let oben = y0 + (y1 - y0) * u;
                let licht = oben - b.bauhoehe() - (y[0] + (y[1] - y[0]) * w);
                if licht > 0.4 && !r.iter().any(|x| x.bahn == bahn && abstand(x.ort, mi(p, e, u)) < 12.0) {
                    r.push(Darunter { ort: mi(p, e, u), bahn, oertlich, nr, licht });
                }
            }
        }
        r
    }).into_iter().flatten().collect()
}

/// corners of the places' streets where two leave nearly the same way: they lie on each other there
pub fn gabeln(l: &Landstrich) -> Vec<P> {
    let mut v = Vec::new();
    for kn in &l.wege.knoten {
        let arme: Vec<P> = kn.arme.iter().map(|a| (a.hinten, &l.wege.kanten[a.kante as usize])).filter(|a| a.1.strasse() && a.1.ort != KEINER).map(|(hinten, k)| {
            let lang = k.lang();
            let an = |s: f32| k.ort(if hinten { lang - s } else { s }, 0.0);
            einheit(minus(an((0.8 * lang).min(14.0)), an(0.0)))
        }).collect();
        if (0..arme.len()).any(|i| arme[..i].iter().any(|a| a.0 * arme[i].0 + a.1 * arme[i].1 > 0.88)) {
            v.push(plus(kn.um, kn.p));
        }
    }
    v
}

/// a boat's half breadth, its height over the water, how deep the water has to be (m)
pub const BOOT: [f32; 3] = [1.75, 3.5, 0.5];

/// how broad the way is that a boat of 3.5 m of height finds between piers and banks under a bridge over navigable water, going down the river as that bends
/// (m; None: no boats go there, or the bridge was blown up and lies in it)
pub fn durchfahrt(l: &Landstrich, b: &crate::typen::Bruecke) -> Option<f32> {
    if b.luecke.is_some() {
        return None;
    }
    let lang = b.lang();
    let n = (lang / 1.0) as usize + 1;
    let start = (0..=n).map(|i| b.an(lang * i as f32 / n as f32).0).filter(|p| l.wasser.schiffbar(p.0, p.1)).collect::<Vec<_>>();
    let start = *start.get(start.len() / 2)?;
    let linie: Vec<P> = b.linie.iter().map(|q| q.0).collect();
    let pfeiler: Vec<_> = b.koerper(&|x, z| l.hoehe(x, z)).into_iter().filter(|k| matches!(k.was, crate::bruecken::Teil::Pfeiler | crate::bruecken::Teil::Widerlager | crate::bruecken::Teil::Truemmer)).collect();
    // ---- down and up the river from there, a step a metre, in its middle; across it at each step what is free
    let mitte = |mut p: P| {
        for _ in 0..3 {
            let (f, _, [_, t, _]) = l.wasser.lauf(p.0, p.1)?;
            p = mi(f.a, f.b, t);
        }
        l.wasser.lauf(p.0, p.1).map(|(f, _, [_, t, _])| (p, einheit(minus(f.b, f.a)), f.halb[0] + (f.halb[1] - f.halb[0]) * t))
    };
    let mut schnitte: Vec<Vec<(P, bool)>> = Vec::new();
    for z in [-1.0f32, 1.0] {
        let Some((mut p, _, _)) = mitte(start) else { return Some(99.0) };
        for i in 0..160 {
            let Some((q, r, halb)) = mitte(p) else { break };
            p = hin(q, r, z);
            if i == 0 && z > 0.0 {
                continue;
            }
            let m = (halb / 0.3) as i32;
            let mut unter = false;
            let v: Vec<(P, bool)> = (-m..=m).map(|j| {
                let x = hin(q, innen(r), 0.3 * j as f32);
                let (d, s) = an_linie(&linie, x);
                let da = d < b.halb + 0.3;
                unter |= da;
                let Some((spiegel, tief)) = l.wasser.tiefe(x.0, x.1) else { return (x, false) };
                let hoch = !da || b.an(s).1 - unterseite(b, s, spiegel) > spiegel + BOOT[1];
                (x, tief > BOOT[2] && l.hoehe(x.0, x.1) < spiegel - BOOT[2] && hoch && !pfeiler.iter().any(|k| {
                    let d = [x.0 - k.mitte[0], x.1 - k.mitte[2]];
                    let an = |a: [f32; 3]| (d[0] * a[0] + d[1] * a[2]).abs();
                    an(k.achsen[0]) < k.halb[0] && an(k.achsen[2]) < k.halb[2] && k.mitte[1] + k.halb[1] > spiegel - BOOT[2]
                }))
            }).collect();
            if !unter && i > 3 {
                break;
            }
            if unter {
                if z < 0.0 { schnitte.insert(0, v) } else { schnitte.push(v) }
            }
        }
    }
    // ---- the broadest way through them all: at each step the pieces that are free, those that go on from one before
    let stuecke = |v: &[(P, bool)]| { let mut r: Vec<(usize, usize)> = Vec::new(); for (i, q) in v.iter().enumerate() { if q.1 { match r.last_mut() { Some(e) if e.1 + 1 == i => e.1 = i, _ => r.push((i, i)) } } } r };
    let mut bisher: Vec<(P, P, f32)> = Vec::new();
    for (i, v) in schnitte.iter().enumerate() {
        let neu: Vec<(P, P, f32)> = stuecke(v).into_iter().filter_map(|(a, e)| {
            let breit = 0.3 * (e - a + 1) as f32;
            if i == 0 {
                return Some((v[a].0, v[e].0, breit));
            }
            // (as far as it overlaps with the piece before it)
            let r = einheit(minus(v[v.len() - 1].0, v[0].0));
            let an = |p: P| skalar(r, minus(p, v[a].0));
            bisher.iter().map(|b| { let (x, y) = (an(b.0).min(an(b.1)), an(b.0).max(an(b.1))); (y.min(breit - 0.3) - x.max(0.0) + 0.3).min(b.2) }).filter(|w| *w > 0.0).max_by(f32::total_cmp).map(|w| (v[a].0, v[e].0, w.min(breit)))
        }).collect();
        if neu.is_empty() {
            return Some(0.0);
        }
        bisher = neu;
    }
    Some(bisher.iter().map(|b| b.2).fold(0.0, f32::max).max(if schnitte.is_empty() { 99.0 } else { 0.0 }))
}

/// how far under the way what one passes under is: an arch comes down to its springs
fn unterseite(b: &crate::typen::Bruecke, s: f32, spiegel: f32) -> f32 {
    if b.art != Brueckenart::Steinbogen {
        return b.bauhoehe();
    }
    let Some(&(a, e)) = b.felder().iter().find(|f| s >= f.0 && s <= f.1) else { return b.bauhoehe() };
    let (u, o) = (a + 0.95, e - 0.95);
    let weit = o - u;
    if weit < 1.5 || s < u || s > o {
        return 99.0;
    }
    // (as the picture draws it: game2 bild_land/wege/bruecken.rs)
    let m = 0.5 * (u + o);
    let scheitel = b.an(m).1 - 0.72;
    let stich = (0.5 * weit).min((scheitel - spiegel - 0.35).max(0.24 * weit));
    let r = (0.25 * weit * weit + stich * stich) / (2.0 * stich);
    b.an(s).1 - (scheitel - r + sqrt_fast((r * r - (s - m) * (s - m)).max(0.0)))
}

/// a way that goes up to a bridge: how steep it is at most within 60 m of it, the largest step between its surface and the deck's
#[derive(Clone, Copy, Debug)]
pub struct Auffahrt {
    pub ort: P,
    pub oertlich: bool,
    pub klasse: Option<Klasse>,
    pub steil: f32,
    pub stufe: f32,
    /// so many metres of its surface that is to lie on a deck have none under them
    pub loch: f32,
}

/// every road's, every street's way up to its bridges
pub fn auffahrten(l: &Landstrich, werk: &Werk) -> Vec<Auffahrt> {
    let korb = |b: &[crate::typen::Bruecke]| crate::Verzeichnis::mit(100.0, &b.iter().map(|b| b.linie.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, q| [k[0].min(q.0 .0), k[1].min(q.0 .1), k[2].max(q.0 .0), k[3].max(q.0 .1)])).collect::<Vec<_>>());
    let koerbe = [korb(&l.netz.bruecken), korb(&l.wege.bruecken)];
    werk.alle(l.wege.kanten.len(), &|n| {
        let k = &l.wege.kanten[n];
        let mut v = Vec::new();
        if !k.strasse() || k.y.is_empty() {
            return v;
        }
        let lang = k.lang();
        for h in &k.hoch {
            if k.unter.iter().any(|u| u[0] < h[1] && u[1] > h[0]) {
                continue;
            }
            let (a, e) = ((h[0] - 60.0).max(k.ab[0]), (h[1] + 60.0).min(lang - k.ab[1]));
            let mut steil = 0.0f32;
            let mut s = a;
            while s + 4.0 <= e {
                let (y0, y1) = (k.hoehe(s), k.hoehe(s + 4.0));
                if !y0.is_nan() && !y1.is_nan() {
                    steil = steil.max((y1 - y0).abs() / 4.0);
                }
                s += 2.0;
            }
            // ---- its surface against the deck's
            let (mut stufe, mut loch) = (0.0f32, 0.0f32);
            let mut s = h[0].max(k.ab[0]) + 0.3;
            while s < h[1].min(lang - k.ab[1]) {
                let (p, y) = (plus(k.ort(s, 0.0), k.um), k.hoehe(s));
                let mut da = f32::MAX;
                for (bs, korb) in [(&l.netz.bruecken, &koerbe[0]), (&l.wege.bruecken, &koerbe[1])] {
                    for &i in korb.an(p.0, p.1) {
                        let b = &bs[i as usize];
                        for q in b.linie.windows(2) {
                            let r = lot(p, q[0].0, q[1].0);
                            if r.0 < 0.8 {
                                let d = q[0].1 + (q[1].1 - q[0].1) * r.1 - y;
                                if d.abs() < da.abs() {
                                    da = d;
                                }
                            }
                        }
                    }
                }
                if da != f32::MAX {
                    stufe = stufe.max(da.abs());
                } else {
                    loch += 1.5;
                }
                s += 1.5;
            }
            v.push(Auffahrt { ort: plus(k.ort(0.5 * (h[0].max(0.0) + h[1].min(lang)), 0.0), k.um), oertlich: k.ort != KEINER, klasse: k.klasse, steil, stufe, loch });
        }
        v
    }).into_iter().flatten().collect()
}

/// bends of the region's main and side roads tighter than `eng` metres (measured over seven metres to both sides): where, how tight, whether on a bridge
pub fn enge_boegen(l: &Landstrich, eng: f32) -> Vec<(P, f32, bool)> {
    let mut v = Vec::new();
    for s in l.netz.strassen.iter().filter(|s| matches!(s.klasse, Klasse::Haupt | Klasse::Neben) && !s.rampe && s.punkte.len() > 2) {
        let ganz = bogenmass(&s.punkte);
        let mut letzte: Option<(f32, usize)> = None;
        for i in 4..((ganz - 8.0) / 2.0).max(4.0) as usize {
            let x = 2.0 * i as f32;
            let [a, m, b] = [x - 7.0, x, x + 7.0].map(|x| an_stelle(&s.punkte, x).0);
            let (d, e) = (minus(m, a), minus(b, m));
            let r = 7.0 / crate::math::atan2(kreuz(d, e), skalar(d, e)).abs().max(1e-3);
            if r >= eng {
                continue;
            }
            let auf = l.netz.bruecken.iter().any(|br| br.klasse == s.klasse && br.linie.iter().any(|q| abstand(q.0, m) < 6.0));
            // (one bend, not every two metres of it)
            match letzte {
                Some((bei, n)) if x - bei < 25.0 => {
                    let f: &mut (P, f32, bool) = &mut v[n];
                    if r < f.1 { (f.0, f.1) = (m, r) }
                    f.2 |= auf;
                    letzte = Some((x, n));
                }
                _ => {
                    v.push((m, r, auf));
                    letzte = Some((x, v.len() - 1));
                }
            }
        }
    }
    v
}
