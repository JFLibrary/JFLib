//! In a bend nobody drives down the middle of the street.  Who steers looks a little ahead and goes for his lane there: the middle of his vehicle cuts the bend,
//! its side comes over the kerb on the inside, its front on the outside.  What stands so near that a long lorry or a tank brushes it gives way: a house steps
//! back and leaves a forecourt, a wall goes round, a tree is not planted (huelle.rs only asks whether there is some way through).

use super::huelle::{faehrt, Enge, Kloetze, Was};
use super::raeumen::im_weg;
use super::schlepp::{ketten, linie};
use super::*;
use crate::typen::*;
use crate::{Landstrich, Werk};
use alloc::vec;

/// so far ahead of him he looks (m); where there is no room for two lanes he creeps
const BLICK: [f32; 2] = [15.0, 8.0];
/// half as broad, half as long as what goes round there, a hand's breadth beside it included
const HALB: [f32; 2] = [2.1, 5.0];
/// over so many metres to both sides a way turns by so much (rad), where it bends: a radius of some thirty metres
const ARM: usize = 8;
const DREHT: f32 = 0.25;

/// a vehicle brushes something: which of the Kloetze, where it stands then (its middle), which way it looks
#[derive(Clone, Copy, Debug)]
pub(super) struct Streif {
    was: u32,
    p: P,
    r: P,
    /// the street's middle beside it, straight across it
    mitte: P,
    quer: P,
}

/// along a chain of edges, both ways; one list for each stretch where something is brushed without a break
fn entlang(kl: &Kloetze, w: &Wegenetz, kette: &[(u32, bool)], hin_: &mut Vec<Vec<Streif>>) {
    if kette.iter().any(|e| !faehrt(&w.kanten[e.0 as usize])) {
        return;
    }
    let (um, v) = linie(w, kette);
    let m = v.len();
    if m < 2 * ARM + 2 {
        return;
    }
    // ---- where it bends, and the way in and out
    let mut krumm = vec![false; m];
    for i in ARM..m - ARM {
        let (d, e) = (minus(v[i].p, v[i - ARM].p), minus(v[i + ARM].p, v[i].p));
        if crate::math::atan2(kreuz(d, e), skalar(d, e)).abs() > DREHT {
            krumm[i.saturating_sub(10)..(i + 11).min(m)].fill(true);
        }
    }
    if !krumm.contains(&true) {
        return;
    }
    for rueck in [false, true] {
        let an = |i: usize| if rueck { m - 1 - i } else { i };
        let spur: Vec<(P, bool)> = (0..m).map(|i| {
            let i = an(i);
            let d = einheit(minus(v[(i + 1).min(m - 1)].p, v[i.saturating_sub(1)].p));
            let ab = if rueck { -v[i].spur[1] } else { v[i].spur[0] };
            (hin(v[i].p, innen(d), ab), ab.abs() < 0.6)
        }).collect();
        // (the point he steers for, the one he is beside)
        let (mut p, mut n, mut j) = (spur[0].0, 0usize, 0usize);
        let mut auf = false;
        for _ in 0..2 * m {
            let blick = BLICK[usize::from(spur[j].1)];
            while n + 1 < m && abstand(spur[n].0, p) < blick {
                n += 1;
            }
            let d = minus(spur[n].0, p);
            if laenge(d) < 3.0 {
                break;
            }
            let r = einheit(d);
            p = hin(p, r, 1.0);
            while j + 1 < m && abstand2(spur[j + 1].0, p) <= abstand2(spur[j].0, p) {
                j += 1;
            }
            let mut was = Vec::new();
            if krumm[an(j)] {
                kl.trifft_mit(HALB, plus(um, p), r, &mut was);
            }
            if was.is_empty() {
                auf = false;
                continue;
            }
            if !core::mem::replace(&mut auf, true) {
                hin_.push(Vec::new());
            }
            let l = hin_.len() - 1;
            let i = an(j);
            let quer = innen(einheit(minus(v[(i + 2).min(m - 1)].p, v[i.saturating_sub(2)].p)));
            hin_[l].extend(was.into_iter().map(|was| Streif { was, p: plus(um, p), r, mitte: plus(um, v[i].p), quer }));
        }
    }
}

fn alle(l: &Landstrich, kl: &Kloetze, werk: &Werk) -> Vec<Vec<Streif>> {
    let k = ketten(&l.wege);
    werk.alle(k.len().div_ceil(32), &|t| {
        let mut v = Vec::new();
        for k in k.iter().skip(32 * t).take(32) {
            entlang(kl, &l.wege, k, &mut v);
        }
        v
    }).into_iter().flatten().collect()
}

/// every bend in which a long vehicle that keeps to its lane brushes something (`Kloetze::sammeln` with all there is)
pub fn engen(l: &Landstrich, kl: &Kloetze, werk: &Werk) -> Vec<Enge> {
    alle(l, kl, werk).into_iter().map(|v| {
        let mut was: Vec<u32> = v.iter().map(|s| s.was).collect();
        was.sort_unstable();
        was.dedup();
        Enge { p: v[v.len() / 2].p, was }
    }).collect()
}

// ---- what gives way

/// a place of a vehicle: its middle, which way it looks
type Stand = (P, P);

/// a house is at least so deep, so broad (m); nothing steps back farther than this
const WENIGSTENS: f32 = 4.0;
const HOECHSTENS: f32 = 6.0;

fn trifft(t: &Trakt, staende: &[Stand]) -> bool {
    staende.iter().any(|s| kisten(s.0, s.1, HALB[1], HALB[0], (t.x, t.z), innen(t.hin), 0.5 * t.breit, 0.5 * t.tief, -0.05))
}

/// a wing that is d m shorter on one side (its front, its back, the two others)
fn kuerzer(t: &Trakt, seite: usize, d: f32) -> Trakt {
    let mut n = *t;
    let vor = if seite % 2 == 0 { 1.0f32 } else { -1.0 };
    let (mass, wohin) = if seite < 2 { (&mut n.tief, t.ecke(0.0, vor)) } else { (&mut n.breit, t.ecke(vor, 0.0)) };
    *mass -= d;
    (n.x, n.z) = hin((t.x, t.z), einheit(minus(wohin, (t.x, t.z))), -0.5 * d);
    n
}

/// the wing with as little less as lets the vehicles by: one side steps back, else two that meet
fn weicht(t: &Trakt, staende: &[Stand]) -> Option<Trakt> {
    let mut best: Option<(f32, Trakt)> = None;
    let mut versuch = |seiten: &[usize]| {
        for i in 1..=(HOECHSTENS * 4.0) as i32 {
            let n = seiten.iter().fold(*t, |t, s| kuerzer(&t, *s, 0.25 * i as f32));
            if n.tief < WENIGSTENS.min(t.tief) || n.breit < WENIGSTENS.min(t.breit) {
                return;
            }
            if !trifft(&n, staende) {
                let weg = t.tief * t.breit - n.tief * n.breit;
                if best.is_none_or(|b| weg < b.0) {
                    best = Some((weg, n));
                }
                return;
            }
        }
    };
    for s in 0..4 {
        versuch(&[s]);
    }
    for s in [[0, 2], [0, 3], [1, 2], [1, 3]] {
        versuch(&s);
    }
    best.map(|b| b.1)
}

/// a wall led round where the vehicles go, away from the street; where it would come too far out of its line or into another way it has a gap
fn herum(w: &Wegenetz, um: P, z: &Zaun, staende: &[&Streif]) -> Vec<Zaun> {
    let dick = if z.art == Zaunart::Stadtmauer { 0.7 } else { 0.15 };
    let drin = |q: P| staende.iter().find(|s| { let d = minus(q, minus(s.p, um)); skalar(d, s.r).abs() < HALB[1] + dick + 0.3 && skalar(d, innen(s.r)).abs() < HALB[0] + dick + 0.1 });
    let mut v: Vec<P> = Vec::new();
    for w in z.punkte.windows(2) {
        let n = (abstand(w[0], w[1]) / 0.7) as usize + 1;
        v.extend((0..n).map(|i| mi(w[0], w[1], i as f32 / n as f32)));
    }
    v.extend(z.punkte.last());
    let da: Vec<Option<P>> = v.iter().map(|&alt| {
        let mut q = alt;
        for _ in 0..30 {
            let Some(s) = drin(q) else { return (q == alt || w.nah(um.0 + q.0, um.1 + q.1) > dick + 0.3).then_some(q) };
            q = hin(q, s.quer, if skalar(minus(q, minus(s.mitte, um)), s.quer) < 0.0 { -0.1 } else { 0.1 });
        }
        None
    }).collect();
    da.split(|q| q.is_none()).filter(|t| t.len() > 1).map(|t| Zaun { punkte: duenn(&t.iter().flatten().copied().collect::<Vec<_>>(), 0.04), art: z.art, hoch: z.hoch }).filter(|z| bogenmass(&z.punkte) > 0.8).collect()
}

/// how much gave way: houses that became smaller, that moved, that are not built; walls led round; trees and things
#[derive(Clone, Copy, Debug, Default)]
pub struct Gewichen {
    pub kuerzer: u32,
    pub versetzt: u32,
    pub fort: u32,
    pub mauern: u32,
    pub kleines: u32,
}

/// where a house stood that is not built: a small square with a tree, a bench
fn platz(b: &mut Bestand, t: &Trakt, staende: &[Stand]) {
    let frei = |p: P, luft: f32| staende.iter().all(|(m, r)| { let d = minus(p, *m); skalar(d, *r).abs() > HALB[1] + luft || skalar(d, innen(*r)).abs() > HALB[0] + luft });
    let mitte = [(0.0f32, 0.0f32), (0.0, -0.4), (0.4, 0.0), (-0.4, 0.0), (0.0, 0.4), (0.4, -0.4), (-0.4, -0.4)].into_iter().map(|q| t.ecke(q.0, q.1)).find(|p| frei(*p, 1.6));
    let Some(m) = mitte.filter(|_| t.breit.min(t.tief) > 4.0) else { return };
    b.baeume.push(Baum { x: m.0, z: m.1, hoch: 7.5, art: Baumart::Linde });
    let q = hin(m, t.hin, -1.7);
    if frei(q, 1.0) {
        b.dinge.push(Ding { x: q.0, z: q.1, hin: t.hin, art: Dingart::Bank, wurf: 0 });
    }
}

/// what a long vehicle brushes in a bend gives way
pub(crate) fn freimachen(l: &mut Landstrich, werk: &Werk) -> Gewichen {
    let mut g = Gewichen::default();
    for _ in 0..3 {
        let kl = Kloetze::sammeln(l, true);
        let mut streifen: Vec<Streif> = alle(l, &kl, werk).into_iter().flatten().collect();
        if streifen.is_empty() {
            break;
        }
        // (the solid things come place by place)
        streifen.sort_by_key(|s| s.was);
        for ort in streifen.chunk_by(|a, b| kl.v[a.was as usize].ort == kl.v[b.was as usize].ort) {
            let o = &mut l.orte[kl.v[ort[0].was as usize].ort as usize];
            let um = (o.x, o.z);
            let mut fort = vec![false; o.bestand.haeuser.len()];
            let (mut ohne_ding, mut ohne_baum, mut mauern): (Vec<u32>, Vec<u32>, Vec<(u32, Vec<&Streif>)>) = Default::default();
            for teil in ort.chunk_by(|a, b| a.was == b.was) {
                let staende: Vec<Stand> = teil.iter().map(|s| (minus(s.p, um), s.r)).collect();
                match kl.v[teil[0].was as usize].was {
                    Was::Ding(i) => ohne_ding.push(i),
                    Was::Baum(i) => ohne_baum.push(i),
                    Was::Mauer(q, _) => match mauern.last_mut() { Some(m) if m.0 == q => m.1.extend(teil), _ => mauern.push((q, teil.iter().collect())) },
                    Was::Trakt(i) => {
                        let Some(h) = o.bestand.haeuser.iter().position(|h| (h.erster..h.erster + h.zahl as u32).contains(&i)) else { continue };
                        let t = o.bestand.trakte[i as usize];
                        if fort[h] || !trifft(&t, &staende) {
                            continue;
                        }
                        let haus = o.bestand.haeuser[h];
                        let wer = haus.erster..haus.erster + haus.zahl as u32;
                        if super::raeumen::schlicht(haus.art) && let Some(n) = weicht(&t, &staende) {
                            g.kuerzer += 1;
                            o.bestand.trakte[i as usize] = n;
                            // ---- between its old front and its new one: the pavement goes on
                            for (a, b) in [((-1.0, 1.0), (1.0, 1.0)), ((-1.0, -1.0), (1.0, -1.0)), ((1.0, -1.0), (1.0, 1.0)), ((-1.0, -1.0), (-1.0, 1.0))] {
                                let ecken = alloc::vec![t.ecke(a.0, a.1), t.ecke(b.0, b.1), n.ecke(b.0, b.1), n.ecke(a.0, a.1)];
                                if t.ab < 0.1 && lot(ecken[3], ecken[0], ecken[1]).0 > 0.04 {
                                    o.bestand.flaechen.push(Flaeche { ecken, art: Grund::Pflaster });
                                }
                            }
                            continue;
                        }
                        // ---- as a whole a few metres farther from the street, where nothing else stands
                        let anders = |d: P| wer.clone().map(|i| { let t = &o.bestand.trakte[i as usize]; Trakt { x: t.x + d.0, z: t.z + d.1, ..*t } }).collect::<Vec<_>>();
                        // (what others have over their gateways is no block to `kl`, whose vehicles drive under it)
                        let oben: Vec<Trakt> = o.bestand.haeuser.iter().filter(|q| q.erster != haus.erster && abstand((q.x, q.z), (haus.x, haus.z)) < q.r + haus.r + 4.0).flat_map(|q| o.bestand.teile(q)).filter(|t| t.ab > 0.1 && t.ab < 9.0).copied().collect();
                        let allein = |t: &Trakt| oben.iter().all(|q| !kisten((t.x, t.z), t.hin, 0.5 * t.tief, 0.5 * t.breit, (q.x, q.z), q.hin, 0.5 * q.tief, 0.5 * q.breit, 0.07));
                        let dahin = [0.6f32, 1.2, 1.8, 2.4, 3.2].iter().flat_map(|r| (0..12).map(move |i| { let (s, c) = crate::noise::sin_cos(i as f32 * 0.523_6); (r * c, r * s) })).find(|d| anders(*d).iter().filter(|t| t.ab < 9.0).all(|t| {
                            // (what stands over a gateway goes with it: beside the neighbours, over the ways)
                            let unten = t.ab < 0.1;
                            let mut da = Vec::new();
                            kl.trifft_mit([0.5 * t.tief, 0.5 * t.breit], plus(um, (t.x, t.z)), innen(t.hin), &mut da);
                            !(unten && trifft(t, &staende)) && da.iter().all(|i| { let k = &kl.v[*i as usize]; k.ort == kl.v[teil[0].was as usize].ort && matches!(k.was, Was::Trakt(i) if wer.contains(&i)) }) && (!unten || im_weg(&l.wege, um, t).is_none()) && allein(t)
                        }));
                        if let Some(d) = dahin {
                            g.versetzt += 1;
                            for (i, t) in wer.clone().zip(anders(d)) {
                                o.bestand.trakte[i as usize] = t;
                            }
                            let h = &mut o.bestand.haeuser[h];
                            (h.x, h.z) = (h.x + d.0, h.z + d.1);
                            continue;
                        }
                        g.fort += 1;
                        fort[h] = true;
                        for i in wer {
                            let t = o.bestand.trakte[i as usize];
                            if t.ab < 0.1 {
                                o.bestand.flaechen.push(Flaeche { ecken: alloc::vec![t.ecke(-1.0, -1.0), t.ecke(1.0, -1.0), t.ecke(1.0, 1.0), t.ecke(-1.0, 1.0)], art: Grund::Pflaster });
                                if i == haus.erster {
                                    platz(&mut o.bestand, &t, &staende);
                                }
                            }
                        }
                    }
                }
            }
            g.mauern += mauern.len() as u32;
            let mut n = 0;
            o.bestand.zaeune = core::mem::take(&mut o.bestand.zaeune).into_iter().flat_map(|z| {
                n += 1;
                match mauern.iter().find(|m| m.0 == n - 1) { Some(m) => herum(&l.wege, um, &z, &m.1), None => alloc::vec![z] }
            }).collect();
            g.kleines += (ohne_ding.len() + ohne_baum.len()) as u32;
            let mut n = 0;
            o.bestand.dinge.retain(|_| { n += 1; !ohne_ding.contains(&(n - 1)) });
            n = 0;
            o.bestand.baeume.retain(|_| { n += 1; !ohne_baum.contains(&(n - 1)) });
            super::anbindung::ohne_haeuser(o, &fort);
            o.neu_verzeichnen();
        }
    }
    g
}
