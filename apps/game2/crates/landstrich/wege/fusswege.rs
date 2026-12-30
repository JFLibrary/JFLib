//! No footpath ends in the middle of a lawn.  The path along a block's doors, the paths of a park are laid where they are needed; here each end that leads to
//! nothing goes on to the next street or path, where nothing stands between.  Where there is none it turns in to the house it runs along, or ends at a bench
//! on a small round place.

use crate::orte::Ort;
use crate::siedlung::geo::*;
use crate::typen::*;
use crate::wasser::Wasser;
use crate::Werk;
use alloc::vec::Vec;

/// so far an end goes on to another way (m), so far where nothing ties the path to a street yet
const WEIT: [f32; 2] = [38.0, 75.0];
/// an end so near to a fence (m) has a gate there (the gap is made later: raeumen.rs)
const TOR: f32 = 1.5;
/// it has gone on straight ahead for so long before it turns
const VORAUS: [f32; 6] = [0.0, 2.5, 5.0, 9.0, 14.0, 20.0];

/// what a path may be led over
fn begehbar(g: Option<Grund>) -> bool {
    matches!(g, Some(Grund::Rasen | Grund::Wiese | Grund::Park | Grund::Obst | Grund::Brache | Grund::Friedhof)) || fest(g)
}

/// ground where a path may end: one walks on in all directions
fn fest(g: Option<Grund>) -> bool {
    matches!(g, Some(Grund::Pflaster | Grund::Asphalt | Grund::Parkplatz | Grund::Hof | Grund::Kies | Grund::Beton | Grund::Platten | Grund::Verbund | Grund::Badplatten | Grund::Spielplatz))
}

fn zu_trakt(t: &Trakt, p: P) -> f32 {
    let (u, v) = t.innen(p.0, p.1);
    laenge(((u.abs() - 0.5 * t.breit).max(0.0), (v.abs() - 0.5 * t.tief).max(0.0)))
}

/// what lies round one end: as much of the place as the search needs
struct Umgebung<'a> {
    m: P,
    b: &'a Bestand,
    wasser: &'a Wasser,
    /// pieces of ways: whose, from, to
    wege: Vec<(u32, P, P)>,
    trakte: Vec<Trakt>,
    /// where nobody gets through, where one may open: a hedge, a garden's fence
    zaeune: [Vec<(P, P)>; 2],
    gleise: Vec<(P, P)>,
    flaechen: Vec<&'a Flaeche>,
}

impl<'a> Umgebung<'a> {
    fn neu(o: &'a Ort, wasser: &'a Wasser, e: P, r: f32) -> Umgebung<'a> {
        let b = &o.bestand;
        let nah = |a: P, c: P| lot(e, a, c).0 < r * r;
        let stuecke = |v: &[P]| v.windows(2).filter(|s| nah(s[0], s[1])).map(|s| (s[0], s[1])).collect::<Vec<_>>();
        Umgebung {
            m: (o.x, o.z),
            b,
            wasser,
            wege: b.gassen.iter().enumerate().flat_map(|(i, g)| stuecke(&g.punkte).into_iter().map(move |s| (i as u32, s.0, s.1))).collect(),
            trakte: b.haeuser.iter().filter(|h| abstand((h.x, h.z), e) < h.r + r).flat_map(|h| b.teile(h)).filter(|t| t.ab < 2.4).copied().collect(),
            zaeune: [false, true].map(|offen| b.zaeune.iter().filter(|z| z.art != Zaunart::Freileitung && matches!(z.art, Zaunart::Hecke | Zaunart::Latten | Zaunart::Maschen) == offen).flat_map(|z| stuecke(&z.punkte)).collect()),
            gleise: b.gleise.iter().flat_map(|g| stuecke(g)).collect(),
            flaechen: b.flaechen.iter().filter(|f| {
                let k = crate::geo::kasten(&f.ecken);
                e.0 > k[0] - r && e.1 > k[1] - r && e.0 < k[2] + r && e.1 < k[3] + r
            }).collect(),
        }
    }

    fn grund(&self, p: P) -> Option<Grund> {
        self.flaechen.iter().rev().find(|f| drin(&f.ecken, p)).map(|f| f.art)
    }

    /// so far a path that comes to it goes: up to a street's edge, to another path's middle
    fn rand(&self, g: u32) -> f32 {
        let g = &self.b.gassen[g as usize];
        if g.art <= Gassenart::Gasse { g.halb + g.gehweg + 0.6 } else { 0.0 }
    }

    /// does a thing stand in a way: then it is taken away (raeumen.rs)
    fn im_weg(&self, d: &Ding) -> bool {
        self.wege.iter().any(|&(i, a, c)| lot((d.x, d.z), a, c).0 < { let g = &self.b.gassen[i as usize]; let r = g.halb + g.gehweg + 0.9; r * r })
    }

    /// does an end at p lead to nothing (`wer`: the path itself; `tor`: so near to a fence it ends at a gate)
    fn nichts(&self, wer: u32, p: P, tor: f32) -> bool {
        self.wege.iter().all(|&(i, a, c)| i == wer || lot(p, a, c).0 > { let r = self.rand(i).max(0.4) + 0.8; r * r })
            && self.trakte.iter().all(|t| zu_trakt(t, p) > 3.0)
            && self.zaeune.iter().flatten().all(|s| lot(p, s.0, s.1).0 > tor * tor)
            && self.b.dinge.iter().all(|d| !matches!(d.art, Dingart::Bank | Dingart::Denkmal | Dingart::Brunnen) || abstand2((d.x, d.z), p) > 3.5 * 3.5 || self.im_weg(d))
            && !fest(self.grund(p))
    }

    /// may a path so wide go straight from a to c, on to the way `zu`
    fn frei(&self, wer: u32, zu: u32, a: P, c: P, halb: f32, erst: Option<Grund>) -> bool {
        if self.zaeune[0].iter().chain(&self.gleise).any(|s| schnitt(a, c, s.0, s.1).is_some()) {
            return false;
        }
        let n = (abstand(a, c) / 0.8) as usize + 1;
        let mut leer = 0;
        (0..=n).all(|i| {
            let p = mi(a, c, i as f32 / n as f32);
            let g = self.grund(p);
            leer += usize::from(g.is_none() && erst.is_some());
            (begehbar(g) || g == erst || g.is_none()) && leer < 9
                && self.trakte.iter().all(|t| zu_trakt(t, p) > halb + 0.45)
                && self.b.rampen.iter().all(|t| { let d = minus(p, (t.x, t.z)); skalar(d, t.hin).abs() > 0.5 * t.lang + t.auf[0].max(t.auf[1]) + halb + 0.3 || skalar(d, innen(t.hin)).abs() > 0.5 * t.breit + halb + 0.3 })
                && self.gleise.iter().all(|s| lot(p, s.0, s.1).0 > 9.0)
                && self.wege.iter().all(|&(i, s, e)| i == wer || i == zu || self.b.gassen[i as usize].art > Gassenart::Gasse || lot(p, s, e).0 > { let r = self.rand(i); r * r })
                && !self.wasser.nass(p.0 + self.m.0, p.1 + self.m.1, halb + 1.0)
        })
    }
}

/// which ways hang together: every way's number, the same for all that touch
fn gruppen(b: &Bestand) -> Vec<u32> {
    fn wurzel(v: &mut [u32], mut i: u32) -> u32 {
        while v[i as usize] != i {
            v[i as usize] = v[v[i as usize] as usize];
            i = v[i as usize];
        }
        i
    }
    let g = &b.gassen;
    let kasten: Vec<[f32; 4]> = g.iter().map(|g| crate::geo::kasten(&g.punkte)).collect();
    let mut v: Vec<u32> = (0..g.len() as u32).collect();
    // (the streets are one)
    let mut strasse = None;
    for i in 0..g.len() {
        if g[i].art <= Gassenart::Gasse && g[i].punkte.len() > 1 {
            let s = *strasse.get_or_insert(i as u32);
            v[i] = s;
        }
    }
    for i in (0..g.len()).filter(|&i| g[i].art > Gassenart::Gasse && g[i].punkte.len() > 1) {
        for j in (0..g.len()).filter(|&j| j != i && g[j].punkte.len() > 1 && (g[j].art <= Gassenart::Gasse || j > i)) {
            let r = if g[j].art <= Gassenart::Gasse { g[j].halb + g[j].gehweg + 1.5 } else { 1.0 };
            let (a, c) = (&kasten[i], &kasten[j]);
            if a[0] > c[2] + r || c[0] > a[2] + r || a[1] > c[3] + r || c[1] > a[3] + r {
                continue;
            }
            let ende = |x: &[P], y: &[P]| [x[0], x[x.len() - 1]].iter().any(|p| an_linie(y, *p).0 < r);
            let (p, q) = (&g[i].punkte, &g[j].punkte);
            if ende(p, q) || ende(q, p) || p.windows(2).any(|s| q.windows(2).any(|t| schnitt(s[0], s[1], t[0], t[1]).is_some())) {
                let (a, c) = (wurzel(&mut v, i as u32), wurzel(&mut v, j as u32));
                v[a.max(c) as usize] = a.min(c);
            }
        }
    }
    (0..v.len() as u32).map(|i| wurzel(&mut v, i)).collect()
}

/// a path's end and which way it runs there
fn ende(g: &Gasse, hinten: bool) -> (P, P) {
    let p = &g.punkte;
    let n = p.len();
    if hinten { (p[n - 1], einheit(minus(p[n - 1], p[n - 2]))) } else { (p[0], einheit(minus(p[0], p[1]))) }
}

/// where it goes on from there: the points up to another way
fn weiter(u: &Umgebung, wer: u32, e: P, vor: P, weit: f32, gruppe: &[u32], nur_andere: bool) -> Option<Vec<P>> {
    let halb = u.b.gassen[wer as usize].halb;
    let erst = u.grund(e);
    let mut v: Vec<(f32, u32, P, P)> = Vec::new();
    for voraus in VORAUS {
        let a = hin(e, vor, voraus);
        // ---- the nearest place of each way round it
        let mut je: Vec<(u32, f32, P)> = Vec::new();
        for &(i, s, t) in &u.wege {
            let w = &u.b.gassen[i as usize];
            if i == wer || w.art == Gassenart::Zufahrt || nur_andere && gruppe[i as usize] == gruppe[wer as usize] {
                continue;
            }
            let (d, k) = lot(a, s, t);
            match je.iter_mut().find(|j| j.0 == i) {
                Some(j) => if d < j.1 { (j.1, j.2) = (d, mi(s, t, k)) },
                None => je.push((i, d, mi(s, t, k))),
            }
        }
        for (i, d, q) in je {
            let d = crate::noise::sqrt_fast(d);
            let rand = u.rand(i);
            // (nobody turns off from a deck)
            if d < 0.2 || d + voraus - rand > weit || u.b.bruecken.iter().any(|b| b.linie.len() > 1 && an_linie(&b.linie, q).0 < b.halb + 1.0) {
                continue;
            }
            let r = einheit(minus(q, a));
            // (it rather goes on than back; one that is not tied to it yet is worth a detour)
            let mut kosten = voraus + (d - rand).max(0.0) * (1.0 + 0.4 * (1.0 - skalar(r, vor)));
            if gruppe[i as usize] == gruppe[wer as usize] {
                kosten += 12.0;
            }
            v.push((kosten, i, a, if d > rand { hin(q, r, -rand) } else { a }));
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.iter().take(60).find(|c| (abstand(e, c.2) < 0.1 || u.frei(wer, wer, e, c.2, halb, erst)) && u.frei(wer, c.1, c.2, c.3, halb, erst)).map(|c| {
        let mut p: Vec<P> = Vec::new();
        for q in [c.2, c.3] {
            if abstand(*p.last().unwrap_or(&e), q) > 0.3 {
                p.push(q);
            }
        }
        p
    }).filter(|p| !p.is_empty())
}

/// what becomes of a place's paths: their points, more ground, more things; those that led from nowhere to nowhere are gone
struct Neu {
    gassen: Vec<(u32, Vec<P>)>,
    flaechen: Vec<Flaeche>,
    dinge: Vec<Ding>,
}

fn eines_ortes(o: &Ort, w: &Wasser) -> Option<Neu> {
    let fuss: Vec<u32> = (0..o.bestand.gassen.len() as u32).filter(|&i| { let g = &o.bestand.gassen[i as usize]; g.art == Gassenart::Fussweg && g.punkte.len() > 1 }).collect();
    if fuss.is_empty() {
        return None;
    }
    let geschlossen = |g: &Gasse| abstand(g.punkte[0], g.punkte[g.punkte.len() - 1]) < 1.0;
    let mut o = o.clone();
    let mut geaendert: Vec<u32> = Vec::new();
    // ---- first what hangs on no street, until everything does that can; then every end
    for runde in 0..5 {
        let gruppe = gruppen(&o.bestand);
        let strasse = o.bestand.gassen.iter().position(|g| g.art <= Gassenart::Gasse && g.punkte.len() > 1).map(|i| gruppe[i]);
        let mut getan: Vec<u32> = Vec::new();
        for &i in &fuss {
            let allein = strasse != Some(gruppe[i as usize]);
            if runde < 4 && (!allein || getan.contains(&gruppe[i as usize])) || geschlossen(&o.bestand.gassen[i as usize]) {
                continue;
            }
            for hinten in [true, false] {
                let (e, vor) = ende(&o.bestand.gassen[i as usize], hinten);
                let u = Umgebung::neu(&o, w, e, WEIT[usize::from(allein)] + 22.0);
                // (what hangs on no street goes on to one from a door too)
                if !(allein && runde < 4) && !u.nichts(i, e, 0.0) {
                    continue;
                }
                // (one that has come to a fence goes on through it where the next way is near)
                let weit = if u.nichts(i, e, TOR) { WEIT[usize::from(allein)] } else { 0.6 * WEIT[0] };
                let Some(neu) = weiter(&u, i, e, vor, weit, &gruppe, runde < 4) else { continue };
                let p = &mut o.bestand.gassen[i as usize].punkte;
                if hinten { p.extend(neu) } else { neu.into_iter().for_each(|q| p.insert(0, q)) }
                geaendert.push(i);
                if runde < 4 {
                    getan.push(gruppe[i as usize]);
                    break;
                }
            }
        }
        if runde < 4 && getan.is_empty() {
            continue;
        }
    }
    // ---- what still ends in nothing
    let (f0, d0) = (o.bestand.flaechen.len(), o.bestand.dinge.len());
    for &i in &fuss {
        if geschlossen(&o.bestand.gassen[i as usize]) {
            continue;
        }
        for hinten in [true, false] {
            let g = &o.bestand.gassen[i as usize];
            let (e, vor) = ende(g, hinten);
            let u = Umgebung::neu(&o, w, e, 24.0);
            if !u.nichts(i, e, TOR) {
                continue;
            }
            // ---- in to the house beside it
            let tuer = [1.0f32, 3.0, 5.0, 7.0].into_iter().filter(|z| bogenmass(&g.punkte) > z + 6.0).find_map(|z| {
                let a = hin(e, vor, -z);
                [innen(vor), mal(innen(vor), -1.0)].into_iter().find_map(|q| {
                    let d = (4..20).map(|n| 0.5 * n as f32).find(|n| u.trakte.iter().any(|t| zu_trakt(t, hin(a, q, *n)) < g.halb + 0.5))?;
                    u.frei(i, i, a, hin(a, q, d - 0.5), g.halb, u.grund(e)).then_some((z, a, hin(a, q, d - 0.5)))
                })
            });
            let halb = g.halb;
            if let Some((z, a, q)) = tuer {
                let p = &mut o.bestand.gassen[i as usize].punkte;
                let l = bogenmass(p);
                let mut t = if hinten { stueck(p, 0.0, l - z) } else { stueck(p, z, l) };
                if abstand(if hinten { t[t.len() - 1] } else { t[0] }, a) < 0.5 {
                    if hinten { t.push(q) } else { t.insert(0, q) }
                }
                *p = t;
                geaendert.push(i);
                continue;
            }
            // ---- a bench: at its end, else where there is room for one some steps before
            let (alle, lang) = (g.punkte.clone(), bogenmass(&g.punkte));
            let platz = (0..12).map(|n| 1.5 * n as f32).take_while(|z| *z < 0.5 * lang).find_map(|z| {
                let (e, r) = an_stelle(&alle, if hinten { lang - z } else { z });
                let vor = if hinten { r } else { mal(r, -1.0) };
                let m = hin(e, vor, 1.2);
                let ring: Vec<P> = (0..12).map(|k| { let (s, c) = crate::noise::sin_cos(k as f32 * core::f32::consts::TAU / 12.0); hin(hin(m, vor, 2.6 * c), innen(vor), 2.6 * s) }).collect();
                ring.iter().all(|q| !w.nass(q.0 + o.x, q.1 + o.z, 0.8) && u.trakte.iter().all(|t| zu_trakt(t, *q) > 0.4) && u.gleise.iter().all(|s| lot(*q, s.0, s.1).0 > 9.0)
                    && u.wege.iter().all(|&(k, s, t)| k == i || lot(*q, s, t).0 > { let r = u.rand(k); r * r })).then_some((z, ring, hin(m, vor, 1.7), mal(vor, -1.0)))
            });
            let Some((z, ecken, bank, schaut)) = platz else { continue };
            if z > 0.0 {
                o.bestand.gassen[i as usize].punkte = if hinten { stueck(&alle, 0.0, lang - z) } else { stueck(&alle, z, lang) };
                geaendert.push(i);
            }
            o.bestand.flaechen.push(Flaeche { ecken, art: if halb < 1.05 { Grund::Platten } else { Grund::Kies } });
            o.bestand.dinge.push(Ding { x: bank.0, z: bank.1, hin: schaut, art: Dingart::Bank, wurf: 0 });
        }
    }
    geaendert.sort_unstable();
    geaendert.dedup();
    let b = o.bestand;
    Some(Neu { gassen: geaendert.into_iter().map(|i| (i, b.gassen[i as usize].punkte.clone())).collect(), flaechen: b.flaechen[f0..].to_vec(), dinge: b.dinge[d0..].to_vec() })
}

/// every place's paths lead somewhere
pub(crate) fn zu_ende(orte: &mut [Ort], w: &Wasser, werk: &Werk) {
    let neu = werk.alle(orte.len(), &|i| eines_ortes(&orte[i], w));
    for (o, n) in orte.iter_mut().zip(neu) {
        let Some(n) = n else { continue };
        for (i, p) in n.gassen {
            o.bestand.gassen[i as usize].punkte = p;
        }
        o.bestand.flaechen.extend(n.flaechen);
        o.bestand.dinge.extend(n.dinge);
    }
}

/// groups of footpaths no street leads to: where one of them begins, how much path it is (for checks)
pub fn allein(l: &crate::Landstrich, werk: &Werk) -> Vec<(P, f32)> {
    werk.alle(l.orte.len(), &|n| {
        let o = &l.orte[n];
        let g = &o.bestand.gassen;
        let gruppe = gruppen(&o.bestand);
        let strasse = g.iter().position(|g| g.art <= Gassenart::Gasse && g.punkte.len() > 1).map(|i| gruppe[i]);
        let mut v: Vec<(u32, P, f32)> = Vec::new();
        for (i, g) in g.iter().enumerate().filter(|g| g.1.art == Gassenart::Fussweg && g.1.punkte.len() > 1 && strasse != Some(gruppe[g.0])) {
            match v.iter_mut().find(|v| v.0 == gruppe[i]) {
                Some(v) => v.2 += bogenmass(&g.punkte),
                None => v.push((gruppe[i], plus(g.punkte[0], (o.x, o.z)), bogenmass(&g.punkte))),
            }
        }
        v.into_iter().map(|v| (v.1, v.2)).collect::<Vec<_>>()
    }).into_iter().flatten().collect()
}

/// the ends of footpaths that lead to nothing, how long the path is (for checks)
pub fn lose(l: &crate::Landstrich, werk: &Werk) -> Vec<(P, f32)> {
    werk.alle(l.orte.len(), &|n| {
        let o = &l.orte[n];
        let mut v = Vec::new();
        for (i, g) in o.bestand.gassen.iter().enumerate().filter(|g| g.1.art == Gassenart::Fussweg && g.1.punkte.len() > 1 && abstand(g.1.punkte[0], g.1.punkte[g.1.punkte.len() - 1]) > 1.0) {
            for hinten in [true, false] {
                let e = ende(g, hinten).0;
                if Umgebung::neu(o, &l.wasser, e, 14.0).nichts(i as u32, e, 2.0 * TOR + 0.4) {
                    v.push((plus(e, (o.x, o.z)), bogenmass(&g.punkte)));
                }
            }
        }
        v
    }).into_iter().flatten().collect()
}
