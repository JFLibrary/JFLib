//! Boards with names on them: at each place's first and last house the place's name, at junctions which way leads where and how far that is, along the
//! motorways the exits.  Names are the land's own (Ort::name), distances are those over the net.  Whoever draws them asks once for all of them.

use super::*;
use crate::orte::{Ort, OrtArt};
use crate::{Landstrich, Werk};
use alloc::collections::{BTreeMap, BinaryHeap};
use alloc::string::String;
use alloc::vec;
use core::cmp::Reverse;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tafelart {
    /// a place begins: its name; seen from behind the same, struck out
    Ort,
    /// one line on a board with a point: that way
    Pfeil,
    /// some way before a junction: line by line where each arm leads
    Vorweg,
    /// the motorway's: an exit is coming, is there; how far it is to the next towns
    Ankuendigung,
    Ausfahrt,
    Entfernung,
}

/// which way a line of a board points, for who reads it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Richtung {
    Gerade,
    Links,
    Rechts,
    Keine,
}

#[derive(Clone, Debug)]
pub struct Zeile {
    pub text: String,
    /// kilometres (0: none written)
    pub km: u16,
    pub hin: Richtung,
}

#[derive(Clone, Debug)]
pub struct Tafel {
    pub art: Tafelart,
    /// where it stands; which way it looks (towards who reads it), for a pointed one: which way it points
    pub p: P,
    pub nach: P,
    /// its lower edge over the ground (m)
    pub hoch: f32,
    pub zeilen: Vec<Zeile>,
}

fn stadt(o: &Ort) -> bool {
    matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt)
}

/// how far it is from every junction to a place, over all that wheels roll on, up to `weit` m
fn weiten(w: &Wegenetz, start: &[u32], weit: f32) -> BTreeMap<u32, f32> {
    let mut d: BTreeMap<u32, f32> = BTreeMap::new();
    let mut haufen = BinaryHeap::new();
    for &s in start {
        d.insert(s, 0.0);
        haufen.push(Reverse((0u32, s)));
    }
    while let Some(Reverse((t, k))) = haufen.pop() {
        let da = d[&k];
        if t > da.to_bits() || da > weit {
            continue;
        }
        for a in &w.knoten[k as usize].arme {
            let e = &w.kanten[a.kante as usize];
            let n = e.knoten[usize::from(!a.hinten)];
            if n == KEINER || !e.strasse() || e.gesperrt || matches!(e.klasse, Some(Klasse::Waldweg | Klasse::Feldweg)) {
                continue;
            }
            let v = da + e.lang();
            if d.get(&n).is_none_or(|x| v < *x) {
                d.insert(n, v);
                haufen.push(Reverse((v.to_bits(), n)));
            }
        }
    }
    d
}

fn km(m: f32) -> u16 {
    ((m / 1000.0 + 0.5) as u16).max(1)
}

/// does no tree hang between a board and who comes towards it (from 25 m on)
fn sichtbar(l: &Landstrich, p: P, nach: P) -> bool {
    let e = hin(p, nach, 25.0);
    let r = 5.0;
    l.staemme([p.0.min(e.0) - r, p.1.min(e.1) - r, p.0.max(e.0) + r, p.1.max(e.1) + r]).iter().all(|t| lot((t.x, t.z), p, e).0 > 3.2 * 3.2)
}

/// all boards of a land
pub fn tafeln(l: &Landstrich, werk: &Werk) -> Vec<Tafel> {
    let w = &l.wege;
    let mut out: Vec<Tafel> = Vec::new();
    // ---- where a place begins: its name.  (the junction where a road of the region goes over into a street of the place)
    let mut ein: Vec<Vec<u32>> = vec![Vec::new(); l.orte.len()];
    for (n, k) in w.knoten.iter().enumerate() {
        let arm = |f: &dyn Fn(&Kante) -> bool| k.arme.iter().find(|a| { let e = &w.kanten[a.kante as usize]; e.strasse() && f(e) });
        let Some(ort) = arm(&|e| e.ort != KEINER).map(|a| w.kanten[a.kante as usize].ort) else { continue };
        let o = &l.orte[ort as usize];
        if o.name.is_empty() || !matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf | OrtArt::Weiler) {
            continue;
        }
        ein[ort as usize].push(n as u32);
        for a in k.arme.iter().filter(|a| { let e = &w.kanten[a.kante as usize]; e.ort == KEINER && e.klasse.is_some_and(|c| c <= Klasse::Weg) && e.lang() > 12.0 }) {
            let e = &w.kanten[a.kante as usize];
            // (before the first house, where no tree hides it)
            let bei = |t: f32| {
                let t = (e.ab[usize::from(a.hinten)] + t).min(0.4 * e.lang());
                let s = if a.hinten { e.lang() - t } else { t };
                let r = { let r = e.richtung(s); if a.hinten { mal(r, -1.0) } else { r } };
                (s, sichtbar(l, hin(plus(e.um, e.ort(s, 0.0)), innen(mal(r, -1.0)), e.breite(s)[0] + 1.7), r))
            };
            // (nor before a level crossing's barrier and cross)
            let frei = |s: f32| e.bahn.iter().all(|b| (b.s - s).abs() > 24.0 + b.neben);
            let v = [7.0f32, 14.0, 21.0, 30.0, 40.0, 52.0, 66.0].map(bei);
            let s = v.iter().find(|b| b.1 && frei(b.0)).or(v.iter().find(|b| frei(b.0))).unwrap_or(&v[0]).0;
            // (out along it; who comes in has the board on his right)
            let r = { let r = e.richtung(s); if a.hinten { mal(r, -1.0) } else { r } };
            if e.oben(s) {
                continue;
            }
            let m = plus(e.um, e.ort(s, 0.0));
            // (who comes in goes against r; his right hand is innen of his way)
            let Some(p) = [1.7f32, 2.6, 3.6].iter().map(|q| hin(m, innen(mal(r, -1.0)), e.breite(s)[0] + q)).find(|&p| w.nah(p.0, p.1) > 0.6) else { continue };
            out.push(Tafel { art: Tafelart::Ort, p, nach: r, hoch: 1.35, zeilen: vec![Zeile { text: o.name.clone(), km: 0, hin: Richtung::Keine }] });
        }
    }
    // ---- which way leads where: from each place outwards; a junction's arm leads there if the shortest way goes by it
    let ziele: Vec<usize> = (0..l.orte.len()).filter(|&i| !ein[i].is_empty() && matches!(l.orte[i].art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf)).collect();
    let mut kreuzung = vec![false; w.knoten.len()];
    for (n, k) in w.knoten.iter().enumerate() {
        let arme = k.arme.iter().filter(|a| { let e = &w.kanten[a.kante as usize]; e.ort == KEINER && e.klasse.is_some_and(|c| c <= Klasse::Neben) && e.art != Art::Rampe }).count();
        kreuzung[n] = arme >= 3 && k.arme.iter().all(|a| w.kanten[a.kante as usize].ort == KEINER) && (k.um.1 + k.p.1).abs() < crate::Z1;
    }
    let kreuzung = &kreuzung;
    // (junction, arm) -> (how far, which place)
    let teile = werk.alle(ziele.len(), &|z| {
        let i = ziele[z];
        let d = weiten(w, &ein[i], if stadt(&l.orte[i]) { 45_000.0 } else { 9000.0 });
        let mut v: Vec<(u32, u32, f32, u32)> = Vec::new();
        for (&k, &da) in d.iter().filter(|x| kreuzung[*x.0 as usize]) {
            let beste = w.knoten[k as usize].arme.iter().enumerate().filter_map(|(q, a)| {
                let e = &w.kanten[a.kante as usize];
                let n = e.knoten[usize::from(!a.hinten)];
                d.get(&n).map(|x| (x + e.lang(), q as u32)).filter(|x| e.strasse() && x.0 < da + 1.0)
            }).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, q)) = beste {
                v.push((k, q, da, i as u32));
            }
        }
        v
    });
    let mut an: BTreeMap<(u32, u32), Vec<(f32, u32)>> = BTreeMap::new();
    for (k, q, d, i) in teile.into_iter().flatten() {
        an.entry((k, q)).or_default().push((d, i));
    }
    for (n, k) in w.knoten.iter().enumerate().filter(|k| kreuzung[k.0]) {
        // (for each arm the nearest place, then the nearest towns)
        let arme: Vec<(usize, P, Vec<(f32, u32)>)> = k.arme.iter().enumerate().filter_map(|(q, a)| {
            let mut v = an.get(&(n as u32, q as u32))?.clone();
            v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let nah = v[0];
            let mut wahl: Vec<(f32, u32)> = v.iter().filter(|x| stadt(&l.orte[x.1 as usize])).take(2).copied().collect();
            if !wahl.contains(&nah) {
                wahl.truncate(1);
                wahl.push(nah);
            }
            // (the farthest on top)
            wahl.sort_by(|a, b| b.0.total_cmp(&a.0));
            let e = &w.kanten[a.kante as usize];
            let t = (e.ab[usize::from(a.hinten)] + 6.0).min(0.5 * e.lang());
            let s = if a.hinten { e.lang() - t } else { t };
            let r = e.richtung(s);
            Some((q, if a.hinten { mal(r, -1.0) } else { r }, wahl))
        }).collect();
        if arme.len() < 2 {
            continue;
        }
        // ---- a post in the widest corner between two arms, a board for each of them on it
        let mitte = plus(k.um, k.p);
        let mut winkel: Vec<f32> = k.arme.iter().map(|a| { let d = form::Blick { k: &w.kanten[a.kante as usize], hinten: a.hinten }.weg(); crate::math::atan2(d.1, d.0) }).collect();
        winkel.sort_by(f32::total_cmp);
        let ecke = (0..winkel.len()).map(|i| {
            let bis = if i + 1 < winkel.len() { winkel[i + 1] } else { winkel[0] + core::f32::consts::TAU };
            (bis - winkel[i], 0.5 * (bis + winkel[i]))
        }).max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, w0)) = ecke else { continue };
        let d = richtung(w0);
        let Some(p) = (0..14).map(|i| hin(mitte, d, 4.0 + 1.5 * i as f32)).find(|&p| w.nah(p.0, p.1) > 1.3) else { continue };
        let mut hoch = 1.55;
        let mut boards = arme.clone();
        boards.sort_by(|a, b| b.2[0].0.total_cmp(&a.2[0].0).then(a.0.cmp(&b.0)));
        for (_, r, ziele) in &boards {
            for &(d, i) in ziele.iter().rev() {
                if hoch > 3.6 {
                    break;
                }
                out.push(Tafel { art: Tafelart::Pfeil, p, nach: *r, hoch, zeilen: vec![Zeile { text: l.orte[i as usize].name.clone(), km: km(d), hin: Richtung::Keine }] });
                hoch += 0.40;
            }
        }
        // ---- on a main road: a board some way before it
        for (q, a) in k.arme.iter().enumerate() {
            let e = &w.kanten[a.kante as usize];
            if e.klasse != Some(Klasse::Haupt) || e.art == Art::Rampe || e.lang() < 260.0 {
                continue;
            }
            let bei = |t: f32| {
                let s = if a.hinten { e.lang() - t } else { t };
                let r = { let r = e.richtung(s); if a.hinten { mal(r, -1.0) } else { r } };
                (s, sichtbar(l, hin(plus(e.um, e.ort(s, 0.0)), innen(mal(r, -1.0)), e.breite(s)[0] + 2.9), r))
            };
            let s = [150.0f32, 135.0, 165.0, 120.0, 180.0].into_iter().map(bei).find(|b| b.1).unwrap_or(bei(150.0)).0;
            if e.oben(s) || e.hoch.iter().any(|h| s > h[0] - 12.0 && s < h[1] + 12.0) {
                continue;
            }
            let aus = { let r = e.richtung(s); if a.hinten { mal(r, -1.0) } else { r } };
            let vor = { let t = e.ab[usize::from(a.hinten)] + 6.0; let r = e.richtung(if a.hinten { e.lang() - t } else { t }); if a.hinten { r } else { mal(r, -1.0) } };
            let mut zeilen: Vec<Zeile> = Vec::new();
            for (_, r, ziele) in arme.iter().filter(|x| x.0 != q) {
                let quer = kreuz(vor, *r);
                let h = if skalar(vor, *r) > 0.80 { Richtung::Gerade } else if quer > 0.0 { Richtung::Rechts } else { Richtung::Links };
                for &(_, i) in ziele {
                    if zeilen.len() < 5 && zeilen.iter().all(|z| z.text != l.orte[i as usize].name) {
                        zeilen.push(Zeile { text: l.orte[i as usize].name.clone(), km: 0, hin: h });
                    }
                }
            }
            zeilen.sort_by_key(|z| z.hin);
            if zeilen.len() < 2 {
                continue;
            }
            let p = hin(plus(e.um, e.ort(s, 0.0)), innen(mal(aus, -1.0)), e.breite(s)[0] + 2.9);
            if w.nah(p.0, p.1) > 0.8 {
                out.push(Tafel { art: Tafelart::Vorweg, p, nach: aus, hoch: 1.15, zeilen });
            }
        }
    }
    autobahnen(l, &mut out);
    out
}

/// the motorways' blue boards: each exit is told a thousand and five hundred metres before; behind it how far the next towns are
fn autobahnen(l: &Landstrich, out: &mut Vec<Tafel>) {
    let w = &l.wege;
    // (what an exit is called after: the town or the village that is nearest, towns from farther off)
    let name = |p: P| l.orte.iter().filter(|o| !o.name.is_empty() && matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf)).map(|o| {
        let d = (abstand((o.x, o.z), p) - o.radius).max(0.0);
        (d * match o.art { OrtArt::Grossstadt => 0.22, OrtArt::Stadt => 0.4, _ => 1.0 }, o)
    }).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 < 6000.0).map(|x| x.1);
    for k in w.kanten.iter().filter(|k| k.art == Art::Autobahn && k.ort == KEINER) {
        let lang = k.lang();
        for z in [0usize, 1] {
            // (z 0: along its points, on their right)
            let vor = if z == 0 { 1.0f32 } else { -1.0 };
            // ---- the lanes on this side; of two within a kilometre and a half the first one leaves, the other one comes in
            let mut da: Vec<f32> = k.offen[z].iter().map(|o| if z == 0 { o[0] } else { lang - o[1] }).collect();
            da.sort_by(f32::total_cmp);
            let mut ab: Vec<f32> = Vec::new();
            for s in da {
                if ab.last().is_none_or(|a| s - a > 1500.0) {
                    ab.push(s);
                }
            }
            let echt = |s: f32| if z == 0 { s } else { lang - s };
            let ausfahrten: Vec<(f32, &Ort)> = ab.iter().filter_map(|&s| { let p = plus(k.um, k.ort(echt((s + 400.0).min(lang)), 0.0)); name(p).map(|o| (s, o)) }).collect();
            let mut stellen = |s: f32, art: Tafelart, zeilen: Vec<Zeile>| {
                if s < 60.0 || s > lang - 60.0 || k.oben(echt(s)) || zeilen.is_empty() {
                    return;
                }
                let r = mal(k.richtung(echt(s)), vor);
                let p = hin(plus(k.um, k.ort(echt(s), 0.0)), innen(r), k.breite(echt(s))[0] + 3.2);
                // (beside it, not in the lane that runs there)
                if p.1.abs() < crate::Z1 && w.nah(p.0, p.1) > 1.0 {
                    out.push(Tafel { art, p, nach: mal(r, -1.0), hoch: 1.3, zeilen });
                }
            };
            for (i, &(s, o)) in ausfahrten.iter().enumerate() {
                let vorher = if i > 0 { ausfahrten[i - 1].0 + 1300.0 } else { 0.0 };
                for (m, text) in [(1000.0f32, "1000 m"), (500.0, "500 m")] {
                    if s - m > vorher {
                        stellen(s - m, Tafelart::Ankuendigung, vec![Zeile { text: o.name.clone(), km: 0, hin: Richtung::Rechts }, Zeile { text: String::from(text), km: 0, hin: Richtung::Keine }]);
                    }
                }
                stellen(s - 30.0, Tafelart::Ausfahrt, vec![Zeile { text: String::from("Ausfahrt"), km: 0, hin: Richtung::Rechts }]);
                // ---- behind it: the next exits, one great name among them
                let weiter: Vec<Zeile> = ausfahrten[i + 1..].iter().scan(Vec::<&str>::new(), |n, x| { let neu = !n.contains(&x.1.name.as_str()) && x.1.name != o.name; n.push(&x.1.name); Some((neu, x)) })
                    .filter(|x| x.0).take(3).map(|(_, x)| Zeile { text: x.1.name.clone(), km: km(x.0 - s - 1400.0), hin: Richtung::Keine }).collect();
                stellen(s + 1400.0, Tafelart::Entfernung, weiter);
            }
        }
    }
}

/// what is wrong with them: one that stands on a road, one without a name, names of which none is of this land
pub fn falsche(l: &Landstrich, t: &[Tafel]) -> Vec<(P, f32)> {
    let namen: alloc::collections::BTreeSet<&str> = l.orte.iter().map(|o| o.name.as_str()).collect();
    t.iter().filter(|t| l.wege.nah(t.p.0, t.p.1) < 0.3 || t.zeilen.iter().any(|z| z.text.is_empty()) || !matches!(t.art, Tafelart::Ausfahrt) && !namen.contains(t.zeilen[0].text.as_str())).map(|t| (t.p, l.wege.nah(t.p.0, t.p.1))).collect()
}
