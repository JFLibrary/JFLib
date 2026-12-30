//! Does the region hold together?  Asked by tests and tools, never by the game.

use crate::noise::floor_i;
use crate::orte::OrtArt;
use crate::typen::*;
use crate::{lot, Landstrich, RAND, X0, Z0};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// who belongs together
struct Gruppen(Vec<u32>);

impl Gruppen {
    fn kopf(&mut self, a: usize) -> usize {
        let mut a = a;
        while self.0[a] as usize != a {
            self.0[a] = self.0[self.0[a] as usize];
            a = self.0[a] as usize;
        }
        a
    }

    fn eins(&mut self, a: usize, b: usize) {
        let (a, b) = (self.kopf(a), self.kopf(b));
        self.0[a] = b as u32;
    }
}

/// what was counted (a line each), what is wrong
#[derive(Default)]
pub struct Befund {
    pub zahlen: Vec<String>,
    pub fehler: Vec<String>,
}

pub fn alles(l: &Landstrich) -> Befund {
    let mut b = Befund::default();
    wege(l, &mut b);
    schienen(l, &mut b);
    einmuendungen(l, &mut b);
    haeuser(l, &mut b);
    hoehen(l, &mut b);
    crate::boote::pruefen(l, &mut b);
    crate::abgestellt::pruefen(l, &mut b);
    b
}

/// what the game wants of a land: a line each, what is wrong with it.  How far the two sides are alike stands in per cent
pub struct Spielbefund {
    /// the great city on the line between the sides: where, its rank by size, does a river go through it, a motorway pass within 4 km, a railway stop
    pub mitte: (P, usize, bool, bool, bool),
    /// each side: cities, towns, houses in them; mountains, woods, water, bog (shares of the ground between the red lines and the middle)
    pub staedte: [[usize; 2]; 2],
    pub haeuser: [usize; 2],
    pub anteil: [[f32; 4]; 2],
    /// by road from the main barracks to the first three towns, to the city in the middle; by rail (km)
    pub weg: [[f32; 4]; 2],
    pub bahn: [[f32; 4]; 2],
    /// bridges over water wider than 12 m
    pub bruecken: [usize; 2],
    /// how deep the cities and towns lie (km, sorted)
    pub tiefe: [Vec<f32>; 2],
    /// lakes over 5 ha, over 50 ha; all of them
    pub seen: [usize; 3],
}

/// how far two numbers are apart (per cent of their mean)
pub fn ab(a: f32, b: f32) -> f32 {
    200.0 * (a - b).abs() / (a + b).max(1.0e-6)
}

/// by road from a place of the net to every other: m to each road's every point (f32::MAX: no way there)
fn fahrweg(l: &Landstrich, von: P) -> Vec<Vec<f32>> {
    // (points of roads that touch: by squares of 24 m)
    let strassen: Vec<usize> = (0..l.netz.strassen.len()).filter(|&s| l.netz.strassen[s].klasse.strasse()).collect();
    let mut korb: alloc::collections::BTreeMap<(i32, i32), Vec<(u32, u32)>> = Default::default();
    let zelle = |p: P| (floor_i(p.0 / 24.0), floor_i(p.1 / 24.0));
    for &s in &strassen {
        for (i, p) in l.netz.strassen[s].punkte.iter().enumerate() {
            korb.entry(zelle(*p)).or_default().push((s as u32, i as u32));
        }
    }
    // (through a place one drives from each way in to each other)
    let mut orte: alloc::collections::BTreeMap<(u32, u32), Vec<(u32, u32, f32)>> = Default::default();
    for o in &l.orte {
        let mut ein: Vec<((u32, u32), P)> = Vec::new();
        for e in &o.einfahrten {
            let p = (o.x + e.0, o.z + e.1);
            let (a, b) = zelle(p);
            let mut best = (900.0f32, None);
            for j in b - 1..=b + 1 {
                for i in a - 1..=a + 1 {
                    for &(s, k) in korb.get(&(i, j)).into_iter().flatten() {
                        let q = l.netz.strassen[s as usize].punkte[k as usize];
                        let d = (q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1);
                        if d < best.0 {
                            best = (d, Some((s, k)));
                        }
                    }
                }
            }
            if let Some(k) = best.1 {
                ein.push((k, p));
            }
        }
        for (i, a) in ein.iter().enumerate() {
            for (j, b) in ein.iter().enumerate() {
                if i != j {
                    let d = 1.15 * crate::math::sqrt((a.1.0 - b.1.0) * (a.1.0 - b.1.0) + (a.1.1 - b.1.1) * (a.1.1 - b.1.1));
                    orte.entry(a.0).or_default().push((b.0.0, b.0.1, d));
                }
            }
        }
    }
    let mut weit: Vec<Vec<f32>> = l.netz.strassen.iter().map(|s| vec![f32::MAX; s.punkte.len()]).collect();
    let mut haufen = alloc::collections::BinaryHeap::new();
    let mut best = (f32::MAX, (0u32, 0u32));
    for &s in &strassen {
        for (i, p) in l.netz.strassen[s].punkte.iter().enumerate() {
            let d = (p.0 - von.0) * (p.0 - von.0) + (p.1 - von.1) * (p.1 - von.1);
            if d < best.0 {
                best = (d, (s as u32, i as u32));
            }
        }
    }
    weit[best.1.0 as usize][best.1.1 as usize] = 0.0;
    haufen.push((core::cmp::Reverse(0u32), best.1.0, best.1.1));
    while let Some((core::cmp::Reverse(d), s, i)) = haufen.pop() {
        let da = weit[s as usize][i as usize];
        if d as f32 > da + 1.0 {
            continue;
        }
        let st = &l.netz.strassen[s as usize];
        let p = st.punkte[i as usize];
        let mut hin = |s: u32, i: u32, d: f32| {
            if d < weit[s as usize][i as usize] {
                weit[s as usize][i as usize] = d;
                haufen.push((core::cmp::Reverse(d as u32), s, i));
            }
        };
        for k in [i.wrapping_sub(1), i + 1] {
            if let Some(q) = st.punkte.get(k as usize) {
                hin(s, k, da + crate::math::sqrt((q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1)));
            }
        }
        let ende = i == 0 || i as usize == st.punkte.len() - 1;
        let (a, b) = zelle(p);
        for y in b - 1..=b + 1 {
            for x in a - 1..=a + 1 {
                for &(t, k) in korb.get(&(x, y)).into_iter().flatten() {
                    let u = &l.netz.strassen[t as usize];
                    let q = u.punkte[k as usize];
                    let r = if ende || k == 0 || k as usize == u.punkte.len() - 1 { 5.0 + st.klasse.halb() + u.klasse.halb() } else { 6.0 };
                    let d = (q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1);
                    if t != s && d < r * r && (u.y[k as usize] - st.y[i as usize]).abs() < 2.0 {
                        hin(t, k, da + crate::math::sqrt(d));
                    }
                }
            }
        }
        for &(t, k, d) in orte.get(&(s, i)).into_iter().flatten() {
            hin(t, k, da + d);
        }
    }
    weit
}

/// is the land a fair field of play
pub fn spiel(l: &Landstrich) -> (Spielbefund, Befund) {
    use crate::{tiefe, MITTE, OST, ROT};
    let mut b = Befund::default();
    let seite = |x: f32| usize::from(x > MITTE);
    let gross: Vec<usize> = (0..l.orte.len()).filter(|&i| l.orte[i].art == OrtArt::Grossstadt).collect();
    let mitte_nr = crate::orte::mitte(&l.orte).or(gross.first().copied()).unwrap_or(0);
    let m = &l.orte[mitte_nr];
    let rang = gross.iter().filter(|&&i| l.orte[i].radius > m.radius).count() + 1;
    let fluss = l.wasser.laeufe.iter().any(|t| t.halb[0] > 8.0 && (t.a.0 - m.x) * (t.a.0 - m.x) + (t.a.1 - m.z) * (t.a.1 - m.z) < 0.5 * m.radius * m.radius);
    let auto = l.netz.stuecke.iter().any(|t| t.klasse == Klasse::Autobahn && { let r = m.radius + 4000.0; (t.a.0 - m.x) * (t.a.0 - m.x) + (t.a.1 - m.z) * (t.a.1 - m.z) < r * r });
    let zug = m.bestand.kaserne.as_ref().is_some_and(|k| k.rampe.is_some());
    if (m.x - MITTE).abs() > 4500.0 || m.z.abs() > 6000.0 || rang > 2 {
        b.fehler.push(format!("in der Mitte liegt keine große Stadt: die nächste {} bei {:.1}, {:.1} km, Rang {rang}", m.name, m.x / 1000.0, m.z / 1000.0));
    }
    // ---- the towns of each side
    let mut s = Spielbefund { mitte: ((m.x, m.z), rang, fluss, auto, zug), staedte: [[0; 2]; 2], haeuser: [0; 2], anteil: [[0.0; 4]; 2], weg: [[0.0; 4]; 2], bahn: [[0.0; 4]; 2], bruecken: [0; 2], tiefe: Default::default(), seen: [0; 3] };
    let mut orte: [Vec<usize>; 2] = Default::default();
    for (i, o) in l.orte.iter().enumerate().filter(|(i, o)| matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt) && *i != mitte_nr) {
        let k = seite(o.x);
        s.staedte[k][usize::from(o.art == OrtArt::Stadt)] += 1;
        s.haeuser[k] += o.bestand.haeuser.len();
        s.tiefe[k].push(tiefe(o.x) / 1000.0);
        orte[k].push(i);
        if tiefe(o.x) < ROT[0] {
            b.fehler.push(format!("{} liegt hinter der roten Linie ({:.1}, {:.1} km)", o.name, o.x / 1000.0, o.z / 1000.0));
        }
        if o.z.abs() > crate::Z1 - 3900.0 {
            b.fehler.push(format!("{} liegt am Rand ({:.1}, {:.1} km)", o.name, o.x / 1000.0, o.z / 1000.0));
        }
    }
    for v in &mut s.tiefe {
        v.sort_by(f32::total_cmp);
    }
    // ---- the ground, sampled
    let mut n = [0.0f32; 2];
    let mut z = Z0 + 200.0;
    while z < crate::Z1 {
        let mut x = ROT[0];
        while x < ROT[1] {
            let k = seite(x);
            n[k] += 1.0;
            let boden = l.landschaft.boden(x, z);
            let a = &mut s.anteil[k];
            let nass = l.wasser.see(x, z).is_some_and(|q| q.0 < 0.0);
            a[0] += f32::from(boden.berg > 0.35);
            a[1] += f32::from(l.fluren.decke(x, z).wald());
            a[2] += f32::from(nass);
            a[3] += f32::from(boden.moor > 0.45);
            x += 400.0;
        }
        z += 400.0;
    }
    for (a, n) in s.anteil.iter_mut().zip(n) {
        a.iter_mut().for_each(|v| *v /= n.max(1.0));
    }
    // ---- the ways: by road, by rail
    let hof: Vec<P> = l.orte.iter().filter(|o| o.art == OrtArt::Platz).map(crate::netz::ladehof).collect();
    for k in 0..2 {
        let ox = if k == 0 { 0.0 } else { OST };
        let weit = fahrweg(l, (ox + crate::netz::AUSFAHRT.0, crate::netz::AUSFAHRT.1));
        let zu = |o: &crate::orte::Ort| {
            let mut best = f32::MAX;
            for e in &o.einfahrten {
                let p = (o.x + e.0, o.z + e.1);
                for &t in l.netz.korb.an(p.0, p.1) {
                    let t = &l.netz.stuecke[t as usize];
                    if t.klasse.strasse() && (t.a.0 - p.0) * (t.a.0 - p.0) + (t.a.1 - p.1) * (t.a.1 - p.1) < 900.0 {
                        let st = t.strasse as usize;
                        for (i, q) in l.netz.strassen[st].punkte.iter().enumerate() {
                            if (q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1) < 900.0 {
                                best = best.min(weit[st][i]);
                            }
                        }
                    }
                }
            }
            best / 1000.0
        };
        let mut w: Vec<f32> = orte[k].iter().map(|&i| zu(&l.orte[i])).collect();
        w.sort_by(f32::total_cmp);
        for (a, v) in s.weg[k].iter_mut().zip(w.iter().take(3)) {
            *a = *v;
        }
        s.weg[k][3] = zu(m);
        if let Some(h) = hof.get(k) {
            // (a place that is only a circle yet, Landstrich::rohbau: where a line goes by next to its middle)
            let gleis = |o: &crate::orte::Ort| o.gleise.iter().flatten().copied().min_by(|a, b| (a.0 * a.0 + a.1 * a.1).total_cmp(&(b.0 * b.0 + b.1 * b.1))).filter(|_| o.bestand.haeuser.is_empty());
            let rampe = |i: usize| { let o = &l.orte[i]; o.bestand.kaserne.as_ref().and_then(|q| q.rampe).map(|r| r.0).or_else(|| gleis(o)).map(|p| (o.x + p.0, o.z + p.1)) };
            let mut ziele: Vec<P> = orte[k].iter().filter_map(|&i| rampe(i)).collect();
            let zahl = ziele.len();
            ziele.extend(rampe(mitte_nr));
            let w = l.bahnwege(*h, &ziele);
            let mut v: Vec<f32> = w[..zahl].iter().flatten().map(|w| w / 1000.0).collect();
            v.sort_by(f32::total_cmp);
            for (a, v) in s.bahn[k].iter_mut().zip(v.iter().take(3)) {
                *a = *v;
            }
            s.bahn[k][3] = w.get(zahl).copied().flatten().unwrap_or(0.0) / 1000.0;
        }
    }
    for br in l.netz.bruecken.iter().filter(|b| matches!(b.klasse, Klasse::Autobahn | Klasse::Haupt | Klasse::Neben | Klasse::Weg)) {
        let p = br.linie[br.linie.len() / 2].0;
        if l.wasser.fluss(p.0, p.1).is_some_and(|q| q[0] < 0.0 && q[2] > 6.0) {
            s.bruecken[seite(p.0)] += 1;
        }
    }
    for q in l.wasser.seen.iter().filter(|q| q.art != crate::seen::Seeart::Meer && !q.art.im_ort()) {
        s.seen[2] += 1;
        s.seen[0] += usize::from(q.flaeche > 5.0e4);
        s.seen[1] += usize::from(q.flaeche > 5.0e5);
    }
    // ---- a line each
    b.zahlen.push(format!("Mitte: {} bei {:.1}, {:.1} km, r {:.0}, Rang {rang}, Fluss {fluss}, Autobahn {auto}, Bahn {zug}", m.name, m.x / 1000.0, m.z / 1000.0, m.radius));
    b.zahlen.push(format!("Großstädte {} : {}, Städte {} : {}, Häuser darin {} : {} ({:.0} %)", s.staedte[0][0], s.staedte[1][0], s.staedte[0][1], s.staedte[1][1], s.haeuser[0], s.haeuser[1], ab(s.haeuser[0] as f32, s.haeuser[1] as f32)));
    let paar = |v: &[[f32; 4]; 2]| format!("{:.0} {:.0} {:.0}, Mitte {:.0} : {:.0} {:.0} {:.0}, Mitte {:.0} km", v[0][0], v[0][1], v[0][2], v[0][3], v[1][0], v[1][1], v[1][2], v[1][3]);
    let drei = |v: &[f32; 4]| v[0] + v[1] + v[2];
    b.zahlen.push(format!("Straße zu den ersten drei {} ({:.0} %, {:.0} %)", paar(&s.weg), ab(drei(&s.weg[0]), drei(&s.weg[1])), ab(s.weg[0][3], s.weg[1][3])));
    b.zahlen.push(format!("Bahn zu den ersten drei {} ({:.0} %, {:.0} %)", paar(&s.bahn), ab(drei(&s.bahn[0]), drei(&s.bahn[1])), ab(s.bahn[0][3], s.bahn[1][3])));
    b.zahlen.push(format!("Berge {:.1} : {:.1} %, Wald {:.1} : {:.1} %, Seen {:.1} : {:.1} %, Moor {:.1} : {:.1} %", 100.0 * s.anteil[0][0], 100.0 * s.anteil[1][0], 100.0 * s.anteil[0][1], 100.0 * s.anteil[1][1], 100.0 * s.anteil[0][2], 100.0 * s.anteil[1][2], 100.0 * s.anteil[0][3], 100.0 * s.anteil[1][3]));
    b.zahlen.push(format!("Brücken über Flüsse {} : {} ({:.0} %); Seen über 5 ha {}, über 50 ha {}, alle {}", s.bruecken[0], s.bruecken[1], ab(s.bruecken[0] as f32, s.bruecken[1] as f32), s.seen[0], s.seen[1], s.seen[2]));
    let km = |v: &[f32]| v.iter().map(|t| format!("{t:.0}")).collect::<Vec<_>>().join(" ");
    b.zahlen.push(format!("Tiefe der Städte {} : {} km", km(&s.tiefe[0]), km(&s.tiefe[1])));
    // ---- what men made behind the barracks
    let orte: Vec<P> = l.orte.iter().filter(|o| o.art != OrtArt::Platz && o.art != OrtArt::Stuetzpunkt && crate::jenseits(o.x)).map(|o| (o.x, o.z)).collect();
    let wege: Vec<P> = l.netz.strassen.iter().filter_map(|s| s.punkte.iter().copied().find(|p| p.0 < crate::WELT[0] - 400.0 || p.0 > crate::WELT[1] + 400.0)).collect();
    if let Some(p) = orte.first().or(wege.first()) {
        b.fehler.push(format!("{} Orte, {} Straßen liegen hinter den Kasernen, z. B. bei {:.0}, {:.0}", orte.len(), wege.len(), p.0, p.1));
    }
    let lager = l.orte.iter().filter(|o| o.art == OrtArt::Stuetzpunkt).count();
    let mit_rampe = l.orte.iter().filter(|o| o.art == OrtArt::Stuetzpunkt && o.bestand.kaserne.as_ref().is_some_and(|k| k.rampe.is_some())).count();
    if lager != 4 || mit_rampe != 4 {
        b.fehler.push(format!("{lager} Stützpunkte, {mit_rampe} mit Verladerampe"));
    }
    if s.staedte[0][0] != s.staedte[1][0] || s.staedte[0][1].abs_diff(s.staedte[1][1]) > 1 {
        b.fehler.push(format!("die Seiten haben verschieden viele Städte: {:?}", s.staedte));
    }
    (s, b)
}

/// how the running waters run
#[derive(Clone, Debug, Default)]
pub struct Lauf {
    pub name: String,
    /// half its width, its length (m)
    pub halb: f32,
    pub lang: f32,
    /// its length over the straight way, reach by reach (a reach: sixty times as long as it is wide)
    pub windung: f32,
    /// so much of it lies in narrow loops (a share): where it is more than a third longer than the straight way over some twenty times its width
    pub eng: f32,
}

/// every river and stream longer than 4 km: calm, but for a tenth of its way
pub fn laeufe(w: &crate::wasser::Wasser) -> Vec<Lauf> {
    use crate::wasser::Gewaesser as G;
    let weit = |a: P, b: P| crate::math::sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1));
    w.baender.iter().filter(|b| matches!(b.art, G::Strom | G::Fluss | G::Bach) && b.punkte.len() > 8).filter_map(|b| {
        let n = b.punkte.len();
        let mut s = vec![0.0f32; n];
        for i in 1..n {
            s[i] = s[i - 1] + weit(b.punkte[i - 1], b.punkte[i]);
        }
        let lang = s[n - 1];
        if lang < 4000.0 {
            return None;
        }
        let halb = b.halb.iter().sum::<f32>() / n as f32;
        let stelle = |x: f32| s.partition_point(|v| *v < x).min(n - 1);
        // (a reach a time: both its ends, its length)
        let strecke = |je: f32, schritt: f32| { let mut v = Vec::new(); let mut x = 0.0; while x + je <= lang { let (a, c) = (stelle(x), stelle(x + je)); v.push((s[c] - s[a], weit(b.punkte[a], b.punkte[c]).max(1.0))); x += schritt; } v };
        let gross = strecke((120.0 * halb).clamp(400.0, 0.5 * lang), (120.0 * halb).clamp(400.0, 0.5 * lang));
        let fein = strecke((44.0 * halb).max(60.0), (22.0 * halb).max(30.0));
        let (l, c) = gross.iter().fold((0.0, 0.0), |s, v| (s.0 + v.0, s.1 + v.1));
        let eng = fein.iter().filter(|v| v.0 > 1.34 * v.1).count() as f32 / fein.len().max(1) as f32;
        Some(Lauf { name: b.name.clone(), halb, lang, windung: l / c.max(1.0), eng })
    }).collect()
}

/// can one drive from the western barracks to every place, whole bridges only and with a bridge layer?
fn wege(l: &Landstrich, b: &mut Befund) {
    for gesprengt in [false, true] {
        let n = l.netz.strassen.len();
        let o = l.orte.len();
        let mut g = Gruppen((0..(2 * n + o) as u32).collect());
        // (a road is one thing, but where a bridge of it is gone it is two: before it and behind it)
        let mut teilung: Vec<Option<P>> = vec![None; n];
        if gesprengt {
            for br in l.netz.bruecken.iter().filter(|x| x.luecke.is_some()) {
                let m = br.linie[br.linie.len() / 2].0;
                if let Some(s) = l.netz.strassen.iter().position(|s| s.klasse == br.klasse && s.punkte.iter().any(|p| (p.0 - m.0).abs() + (p.1 - m.1).abs() < 0.5)) {
                    teilung[s] = Some(m);
                }
            }
        }
        let seite = |s: usize, i: usize| -> usize {
            match teilung[s] {
                Some(m) => {
                    let k = l.netz.strassen[s].punkte.iter().position(|p| (p.0 - m.0).abs() + (p.1 - m.1).abs() < 0.5).unwrap_or(0);
                    if i < k { s } else { n + s }
                }
                None => s,
            }
        };
        for s in 0..n {
            if teilung[s].is_none() {
                g.eins(s, n + s);
            }
        }
        // (the roads by squares: which road's which point)
        const JE: f32 = 120.0;
        let nx = ((crate::X1 - X0 + 2.0 * RAND) / JE) as i32 + 1;
        let nz = ((crate::Z1 - Z0 + 2.0 * RAND) / JE) as i32 + 1;
        let zelle = |p: P| (floor_i((p.1 - Z0 + RAND) / JE).clamp(0, nz - 1) * nx + floor_i((p.0 - X0 + RAND) / JE).clamp(0, nx - 1)) as usize;
        let mut korb: Vec<Vec<(u32, u32)>> = vec![Vec::new(); (nx * nz) as usize];
        for (s, st) in l.netz.strassen.iter().enumerate().filter(|(_, s)| s.klasse.strasse()) {
            for i in 1..st.punkte.len() {
                korb[zelle(st.punkte[i])].push((s as u32, i as u32));
            }
        }
        let um = |p: P| {
            let (a, c) = (zelle(p) as i32 % nx, zelle(p) as i32 / nx);
            (c - 1..=c + 1).flat_map(move |c| (a - 1..=a + 1).map(move |a| (a, c))).filter(move |&(a, c)| a >= 0 && c >= 0 && a < nx && c < nz).map(move |(a, c)| (c * nx + a) as usize)
        };
        for (s, st) in l.netz.strassen.iter().enumerate().filter(|(_, s)| s.klasse.strasse()) {
            for i in [0, st.punkte.len() - 1] {
                let p = st.punkte[i];
                for z in um(p) {
                    for &(t, k) in &korb[z] {
                        let q = &l.netz.strassen[t as usize];
                        let e = lot(p.0, p.1, q.punkte[k as usize - 1].0, q.punkte[k as usize - 1].1, q.punkte[k as usize].0, q.punkte[k as usize].1);
                        let r = 4.0 + q.klasse.halb();
                        if t as usize != s && e[0] < r * r {
                            g.eins(seite(s, i), seite(t as usize, k as usize));
                        }
                    }
                }
            }
            // (two that cross on one level join too: their heights are the same there)
            for i in (1..st.punkte.len()).step_by(1) {
                let p = st.punkte[i];
                for &(t, k) in &korb[zelle(p)] {
                    if (t as usize) < s {
                        let q = &l.netz.strassen[t as usize];
                        let c = q.punkte[k as usize];
                        if (c.0 - p.0) * (c.0 - p.0) + (c.1 - p.1) * (c.1 - p.1) < 100.0 && (q.y[k as usize] - st.y[i]).abs() < 1.0 {
                            g.eins(seite(s, i), seite(t as usize, k as usize));
                        }
                    }
                }
            }
        }
        for (k, ort) in l.orte.iter().enumerate() {
            for e in &ort.einfahrten {
                let p = (ort.x + e.0, ort.z + e.1);
                for z in um(p) {
                    for &(t, i) in &korb[z] {
                        let c = l.netz.strassen[t as usize].punkte[i as usize];
                        if (c.0 - p.0) * (c.0 - p.0) + (c.1 - p.1) * (c.1 - p.1) < 18.0 * 18.0 {
                            g.eins(2 * n + k, seite(t as usize, i as usize));
                        }
                    }
                }
            }
        }
        let haupt = g.kopf(2 * n);
        // (an island has its own roads and a boat)
        let ab: Vec<usize> = (0..o).filter(|&k| g.kopf(2 * n + k) != haupt && !l.landschaft.insel(l.orte[k].x, l.orte[k].z)).collect();
        let zahl = |a: OrtArt| ab.iter().filter(|&&k| l.orte[k].art == a).count();
        b.zahlen.push(format!("{}: abgeschnitten {} Städte, {} Dörfer, {} Weiler, {} Einzelplätze", if gesprengt { "ohne Brückenleger" } else { "mit Brückenleger" }, zahl(OrtArt::Grossstadt) + zahl(OrtArt::Stadt), zahl(OrtArt::Dorf), zahl(OrtArt::Weiler), zahl(OrtArt::Einzel)));
        if !gesprengt && (zahl(OrtArt::Grossstadt) + zahl(OrtArt::Stadt) + zahl(OrtArt::Platz) > 0 || zahl(OrtArt::Dorf) > 6) {
            let k = ab.iter().copied().find(|&k| l.orte[k].art <= OrtArt::Dorf).unwrap_or(0);
            b.fehler.push(format!("{} Orte sind nicht zu erreichen, z. B. {} ({:.0}, {:.0})", ab.len(), l.orte[k].name, l.orte[k].x, l.orte[k].z));
        }
    }
}

/// roads cross the railway at its height
fn schienen(l: &Landstrich, b: &mut Befund) {
    let mut schlimm = 0.0f32;
    let (mut viele, mut wo) = (0, ((0.0, 0.0), 0.0));
    for u in &l.netz.uebergaenge {
        let mut best = f32::MAX;
        for &n in l.netz.korb.an(u.ort.0, u.ort.1) {
            let s = &l.netz.stuecke[n as usize];
            if s.klasse != Klasse::Bahn {
                let q = lot(u.ort.0, u.ort.1, s.a.0, s.a.1, s.b.0, s.b.1);
                if q[0] < 9.0 {
                    best = best.min((s.y[0] + (s.y[1] - s.y[0]) * q[1] - u.y).abs());
                }
            }
        }
        if best < f32::MAX {
            schlimm = schlimm.max(best);
            if best > 0.6 {
                viele += 1;
                wo = (u.ort, best);
            }
        }
    }
    b.zahlen.push(format!("{} Bahnübergänge, größter Höhenfehler {schlimm:.2} m", l.netz.uebergaenge.len()));
    if viele > 0 {
        b.fehler.push(format!("{viele} Straßen kreuzen die Schienen zu hoch oder zu tief, z. B. bei {:.0}, {:.0} um {:.1} m", wo.0.0, wo.0.1, wo.1));
    }
}

/// a road that ends on another one ends at its height, and not on a bridge (whose walls would bar the way)
fn einmuendungen(l: &Landstrich, b: &mut Befund) {
    let (mut alle, mut hoch, mut oben) = (0u32, 0u32, 0u32);
    let mut wo = ((0.0, 0.0), 0.0f32);
    for (n, s) in l.netz.strassen.iter().enumerate().filter(|s| s.1.klasse.strasse() && !s.1.rampe) {
        for k in [0, s.punkte.len() - 1] {
            let p = s.punkte[k];
            let mut best = (16.0f32, 0.0f32, false);
            for &t in l.netz.korb.an(p.0, p.1) {
                let t = &l.netz.stuecke[t as usize];
                if t.strasse as usize != n && t.klasse != Klasse::Bahn && !t.tunnel {
                    let q = lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1);
                    if q[0] < best.0 {
                        best = (q[0], t.y[0] + (t.y[1] - t.y[0]) * q[1] - s.y[k], t.bruecke);
                    }
                }
            }
            if best.0 < 16.0 {
                alle += 1;
                hoch += u32::from(best.1.abs() > 0.6);
                oben += u32::from(best.2);
                if best.1.abs() > wo.1 {
                    wo = (p, best.1.abs());
                }
            }
        }
    }
    b.zahlen.push(format!("{alle} Einmündungen, {hoch} davon mehr als 0,6 m zu hoch oder zu tief (am meisten {:.1} m bei {:.0}, {:.0}), {oben} auf einer Brücke", wo.1, wo.0.0, wo.0.1));
}

/// no house stands on a way or in the water
fn haeuser(l: &Landstrich, b: &mut Befund) {
    let (mut alle, mut weg, mut nass) = (0u32, 0u32, 0u32);
    let mut wo = (0.0, 0.0);
    for o in &l.orte {
        for t in &o.bestand.trakte {
            alle += 1;
            let mut s = false;
            for (p, q) in [(0.0, 0.0), (0.9, 0.9), (0.9, -0.9), (-0.9, 0.9), (-0.9, -0.9)] {
                let e = t.ecke(p, q);
                s |= l.netz.nah(o.x + e.0, o.z + e.1, 0.0) < 0.3;
            }
            if s {
                weg += 1;
                wo = (o.x + t.x, o.z + t.z);
            }
            nass += u32::from(l.wasser.nass(o.x + t.x, o.z + t.z, 0.0));
        }
    }
    b.zahlen.push(format!("{alle} Trakte, {weg} auf einem Weg, {nass} im Wasser"));
    if weg * 300 > alle || nass * 600 > alle {
        b.fehler.push(format!("{weg} Trakte stehen auf einem Weg (z. B. bei {:.0}, {:.0}), {nass} im Wasser", wo.0, wo.1));
    }
}

/// how far the ways leave the ground: banks and cuttings
fn hoehen(l: &Landstrich, b: &mut Befund) {
    for k in crate::netz::klassen() {
        let mut v: Vec<f32> = Vec::new();
        for s in l.netz.strassen.iter().filter(|s| s.klasse == k) {
            for i in (0..s.punkte.len()).step_by(4) {
                if !s.bruecke[i] && !s.tunnel[i] {
                    v.push(s.y[i] - l.offen(s.punkte[i].0, s.punkte[i].1));
                }
            }
        }
        if v.is_empty() {
            continue;
        }
        v.sort_by(f32::total_cmp);
        let q = |t: f32| v[((v.len() - 1) as f32 * t) as usize];
        b.zahlen.push(format!("{k:?}: über dem Grund {:.1} (1 %), {:.1} (Mitte), {:.1} (99 %), {:.1} .. {:.1}", q(0.01), q(0.5), q(0.99), v[0], v[v.len() - 1]));
    }
    // (how much of the roads is too steep to drive with pleasure, at all)
    let (mut lang, mut steil, mut zu) = (0.0f32, 0.0f32, 0.0f32);
    let mut wo = ((0.0, 0.0), 0.0f32);
    for t in l.netz.stuecke.iter().filter(|t| t.klasse != Klasse::Bahn) {
        let d = crate::math::sqrt((t.a.0 - t.b.0) * (t.a.0 - t.b.0) + (t.a.1 - t.b.1) * (t.a.1 - t.b.1));
        let s = (t.y[1] - t.y[0]).abs() / d.max(0.5);
        lang += d;
        if s > 0.3 { steil += d; }
        if s > 0.45 { zu += d; }
        if s > wo.1 && d > 2.0 { wo = (t.a, s); }
    }
    b.zahlen.push(format!("Straßen: {:.0} km, über 30 % steil {:.2} km, über 45 % {:.2} km; am steilsten {:.0} % bei {:.0}, {:.0}", lang / 1000.0, steil / 1000.0, zu / 1000.0, wo.1 * 100.0, wo.0.0, wo.0.1));
    if zu > 0.002 * lang {
        b.fehler.push(format!("{:.1} km Straße sind steiler als 45 %", zu / 1000.0));
    }
    for k in crate::netz::klassen() {
        let v: Vec<f32> = l.netz.tunnel.iter().filter(|t| t.klasse == k).map(|t| t.linie.windows(2).map(|w| crate::math::sqrt((w[0].0.0 - w[1].0.0) * (w[0].0.0 - w[1].0.0) + (w[0].0.1 - w[1].0.1) * (w[0].0.1 - w[1].0.1))).sum()).collect();
        if !v.is_empty() {
            b.zahlen.push(format!("{k:?}: {} Tunnel, zusammen {:.1} km, der längste {:.0} m", v.len(), v.iter().sum::<f32>() / 1000.0, v.iter().fold(0.0f32, |a, b| a.max(*b))));
        }
    }
    let lang = l.netz.bruecken.iter().filter_map(|b| b.luecke.map(|q| q[1] - q[0])).fold((f32::MAX, 0.0f32), |s, v| (s.0.min(v), s.1.max(v)));
    b.zahlen.push(format!("gesprengte Brücken: {}, Lücken {:.1} bis {:.1} m", l.netz.bruecken.iter().filter(|b| b.luecke.is_some()).count(), lang.0, lang.1));
    if lang.1 > 24.0 {
        b.fehler.push(format!("eine Lücke ist {:.1} m weit, kein Brückenleger reicht hinüber", lang.1));
    }
}

/// where a tree must not stand
const VERBOTEN: [&str; 8] = ["auf einer Straße", "auf einem Gleis", "auf einem Weg", "auf einem Gehweg", "in einem Haus", "in einer Mauer", "im Wasser", "in einem Ort, der nicht seiner ist"];

/// does every tree stand where one may?  Those of the land in each `jeder`-th square of 100 m, those of the places all.  How many there are, how many of them
/// stand where (zahlen: a line; fehler: a line for each kind of place that has any, with the first ones)
pub fn baeume(l: &Landstrich, werk: &crate::Werk, jeder: usize) -> Befund {
    #[derive(Default)]
    struct Zahl {
        alle: usize,
        falsch: [usize; VERBOTEN.len()],
        wo: Vec<(usize, i32, i32)>,
    }
    impl Zahl {
        fn dazu(&mut self, n: usize, x: f32, z: f32) {
            self.falsch[n] += 1;
            if self.falsch[n] < 3 {
                self.wo.push((n, x as i32, z as i32));
            }
        }
    }
    let gemeinsam = |x: f32, z: f32, zahl: &mut Zahl| {
        for &n in l.netz.korb.an(x, z) {
            let t = &l.netz.stuecke[n as usize];
            if t.klasse == Klasse::Bahn && !t.bruecke && !t.tunnel && lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1)[0] < t.halb * t.halb {
                zahl.dazu(1, x, z);
                break;
            }
        }
        // (the roads, the streets, their pavements; a row in a strip of green or behind the kerb of a broad pavement is where it belongs)
        if l.wege.an(x, z).is_some() && !crate::wege::raeumen::baum_steht(&l.wege, x, z) {
            zahl.dazu(if l.wege.an(x, z).is_some_and(|s| s.was == crate::wege::Streifen::Fahrbahn) { 0 } else { 3 }, x, z);
        }
        if l.dach(x, z) > 0.0 {
            zahl.dazu(4, x, z);
        }
        if l.wasser.nass(x, z, 0.0) {
            zahl.dazu(6, x, z);
        }
    };
    const JE: f32 = 100.0;
    let (nx, nz) = (((crate::X1 - X0) / JE) as usize, ((crate::Z1 - Z0) / JE) as usize);
    let jeder = jeder.max(1);
    let land = werk.alle(nx * nz / jeder, &|i| {
        let mut zahl = Zahl::default();
        let i = i * jeder + (i * 7) % jeder;
        let (x, z) = (X0 + (i % nx) as f32 * JE, Z0 + (i / nx) as f32 * JE);
        crate::baeume::im_kasten(l, [x, z, x + JE, z + JE], &mut |b| {
            zahl.alle += 1;
            gemeinsam(b.x, b.z, &mut zahl);
            if l.fluren.pfad(b.x, b.z) < 0.3 {
                zahl.dazu(2, b.x, b.z);
            }
            if l.fluren.decke(b.x, b.z) == Decke::Ort {
                zahl.dazu(7, b.x, b.z);
            }
        });
        zahl
    });
    let orte = werk.alle(l.orte.len(), &|i| {
        let mut zahl = Zahl::default();
        let o = &l.orte[i];
        for b in &o.bestand.baeume {
            let (x, z) = (o.x + b.x, o.z + b.z);
            zahl.alle += 1;
            gemeinsam(x, z, &mut zahl);
            let nah = |p: &[P]| p.windows(2).map(|w| lot(b.x, b.z, w[0].0, w[0].1, w[1].0, w[1].1)[0]).fold(f32::MAX, f32::min);
            if o.bestand.zaeune.iter().any(|m| matches!(m.art, Zaunart::Mauer | Zaunart::Bruchsteinmauer) && nah(&m.punkte) < 0.09) {
                zahl.dazu(5, x, z);
            }
        }
        zahl
    });
    let mut b = Befund::default();
    for (was, v) in [("im Land", land), ("in den Orten", orte)] {
        let alle: usize = v.iter().map(|z| z.alle).sum();
        let falsch: Vec<usize> = (0..VERBOTEN.len()).map(|n| v.iter().map(|z| z.falsch[n]).sum()).collect();
        b.zahlen.push(format!("Bäume {was}: {alle}, {} falsch", falsch.iter().sum::<usize>()));
        for (n, f) in falsch.iter().enumerate().filter(|f| *f.1 > 0) {
            let wo: Vec<String> = v.iter().flat_map(|z| &z.wo).filter(|w| w.0 == n).take(3).map(|w| format!("({}, {})", w.1, w.2)).collect();
            b.fehler.push(format!("{f} Bäume {was} stehen {}, so bei {}", VERBOTEN[n], wo.join(", ")));
        }
    }
    b
}
