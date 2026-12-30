//! Does the net keep its rules?  Asked by tests and tools, never by the game.

use super::*;
use crate::typen::{Haus, Hausart};
use crate::{Landstrich, Werk};
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec;

/// what was found: how many of each kind, where (region's coordinates)
#[derive(Clone, Debug, Default)]
pub struct Befund {
    pub kanten: u32,
    pub knoten: u32,
    pub km: f32,
    pub was: Vec<Mangel>,
}

#[derive(Clone, Debug)]
pub struct Mangel {
    pub name: &'static str,
    /// so many may be there (hardly ever 0 for what only looks odd)
    pub hoechstens: u32,
    pub orte: Vec<(P, f32)>,
}

impl Befund {
    fn dazu(&mut self, name: &'static str, hoechstens: u32, orte: Vec<(P, f32)>) {
        self.was.push(Mangel { name, hoechstens, orte });
    }

    pub fn gut(&self) -> bool {
        self.was.iter().all(|m| m.orte.len() as u32 <= m.hoechstens)
    }

    pub fn zeilen(&self) -> Vec<String> {
        let mut v = vec![alloc::format!("Wegenetz: {} Kanten, {} Knoten, {:.0} km", self.kanten, self.knoten, self.km)];
        for m in &self.was {
            let mut s = alloc::format!("{} {}{}", if m.orte.len() as u32 <= m.hoechstens { "  " } else { "!!" }, m.name, if m.orte.is_empty() { ": keine" } else { ": " });
            if !m.orte.is_empty() {
                s.push_str(&alloc::format!("{}", m.orte.len()));
                for (p, w) in m.orte.iter().step_by((m.orte.len() / 5).max(1)).take(6) {
                    s.push_str(&alloc::format!("  ({:.0}, {:.0}; {:.1})", p.0, p.1, w));
                }
            }
            v.push(s);
        }
        v
    }
}

fn welt(um: P, p: P) -> P {
    plus(um, p)
}

/// engine sheds no engine gets to: from the region's line on over tracks that meet, to their turntable
fn schuppen_ohne_gleis(l: &Landstrich) -> Vec<(P, f32)> {
    let mut v = Vec::new();
    for o in &l.orte {
        let b = &o.bestand;
        let schuppen: Vec<&Haus> = b.haeuser.iter().filter(|h| h.art == Hausart::Lokschuppen).collect();
        if schuppen.is_empty() {
            continue;
        }
        let linien: Vec<(P, P)> = l.netz.stuecke.iter().filter(|t| t.klasse == Klasse::Bahn && abstand(t.a, (o.x, o.z)) < 1.3 * o.radius + 200.0).map(|t| (minus(t.a, (o.x, o.z)), minus(t.b, (o.x, o.z)))).collect();
        let enden = |g: &[P]| [g[0], g[g.len() - 1]];
        let trifft = |a: &[P], c: &[P]| enden(a).iter().any(|e| c.windows(2).any(|w| lot(*e, w[0], w[1]).0 < 1.2 * 1.2));
        let gleise: Vec<&Vec<P>> = b.gleise.iter().filter(|g| g.len() > 1).collect();
        let mut da: Vec<bool> = gleise.iter().map(|g| enden(g).iter().any(|e| linien.iter().any(|t| lot(*e, t.0, t.1).0 < 1.2 * 1.2))).collect();
        let mut offen: Vec<usize> = (0..da.len()).filter(|&i| da[i]).collect();
        while let Some(i) = offen.pop() {
            for k in 0..gleise.len() {
                if !da[k] && (trifft(gleise[i], gleise[k]) || trifft(gleise[k], gleise[i])) {
                    da[k] = true;
                    offen.push(k);
                }
            }
        }
        for h in schuppen {
            let an = gleise.iter().zip(&da).any(|(g, d)| *d && enden(g).iter().any(|e| b.teile(h).iter().any(|t| abstand(*e, (t.x, t.z)) < 46.0)));
            if !an {
                v.push(((o.x + h.x, o.z + h.z), 1.0));
            }
        }
    }
    v
}

pub fn pruefen(l: &Landstrich, werk: &Werk) -> Befund {
    let w = &l.wege;
    let mut b = Befund { kanten: w.kanten.len() as u32, knoten: w.knoten.iter().filter(|k| k.zahl > 0).count() as u32, km: w.kanten.iter().map(|k| k.lang()).sum::<f32>() / 1000.0, ..Befund::default() };
    let gemeinsam = |a: &Kante, c: &Kante| a.knoten.iter().any(|k| *k != KEINER && c.knoten.contains(k));
    let hoehe = |k: &Kante, s: f32| { let y = k.hoehe(s); if y.is_nan() { let p = welt(k.um, k.ort(s, 0.0)); l.hoehe(p.0, p.1) + HUB } else { y } };
    // ---- edge by edge: what crosses it, what lies beside it
    const JE: usize = 256;
    let teile = werk.alle(w.kanten.len().div_ceil(JE), &|t| {
        let (mut quer, mut quer_neben, mut auf, mut eng) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for n in t * JE..((t + 1) * JE).min(w.kanten.len()) {
            let k = &w.kanten[n];
            // (what crosses)
            let mut da: BTreeSet<u32> = BTreeSet::new();
            for i in 1..k.punkte.len() {
                let (p, q) = (welt(k.um, k.punkte[i - 1]), welt(k.um, k.punkte[i]));
                let m = mi(p, q, 0.5);
                for &x in w.korb.an(m.0, m.1) {
                    let (o, j) = w.stuecke[x as usize];
                    if o as usize <= n || da.contains(&o) {
                        continue;
                    }
                    let c = &w.kanten[o as usize];
                    let j = j as usize;
                    let Some((u, v)) = schnitt(p, q, welt(c.um, c.punkte[j - 1]), welt(c.um, c.punkte[j])) else { continue };
                    let (su, sv) = (k.s[i - 1] + (k.s[i] - k.s[i - 1]) * u, c.s[j - 1] + (c.s[j] - c.s[j - 1]) * v);
                    // (at the junction both have it is none)
                    let weit = if k.strasse() && c.strasse() { 1.5 } else { 14.0 };
                    let am = |k: &Kante, s: f32, nr: u32| (k.knoten[0] == nr && s < weit) || (k.knoten[1] == nr && s > k.lang() - weit);
                    if k.knoten.iter().any(|x| *x != KEINER && c.knoten.contains(x) && am(k, su, *x) && am(c, sv, *x)) {
                        continue;
                    }
                    if (hoehe(k, su) - hoehe(c, sv)).abs() > 3.5 {
                        continue;
                    }
                    da.insert(o);
                    let ort = (mi(p, q, u), (su).min(k.lang() - su));
                    // (a drive or a path at the junction on the street it meets)
                    if [(k, c, su, n as u32), (c, k, sv, o)].iter().any(|(x, y, s, _)| x.knoten.iter().enumerate().any(|(e, kn)| *kn != KEINER && w.knoten[*kn as usize].auf != KEINER && core::ptr::eq(&w.kanten[w.knoten[*kn as usize].auf as usize], *y) && if e == 0 { *s < 1.5 } else { *s > x.lang() - 1.5 })) {
                        continue;
                    }
                    if k.strasse() && c.strasse() { quer.push(ort) } else { quer_neben.push(ort) }
                }
            }
            if !k.strasse() {
                continue;
            }
            // (what lies beside its own strip)
            let lang = k.lang();
            let (mut s, mut lauf, mut lauf_eng) = (k.ab[0] + 0.3, 0.0f32, 0.0f32);
            let (mut wo, mut wo_eng) = ((0.0, 0.0), (0.0, 0.0));
            while s < lang - k.ab[1] - 0.3 {
                let p = welt(k.um, k.ort(s, 0.0));
                let halb = k.breite(s);
                let (mut nah, mut nah_eng) = (false, false);
                for &x in w.korb.an(p.0, p.1) {
                    let (o, j) = w.stuecke[x as usize];
                    let c = &w.kanten[o as usize];
                    if o as usize == n || !c.strasse() || matches!(k.art, Art::Rampe | Art::Autobahn) || matches!(c.art, Art::Rampe | Art::Autobahn) {
                        continue;
                    }
                    let (d, t) = lot(p, welt(c.um, c.punkte[j as usize - 1]), welt(c.um, c.punkte[j as usize]));
                    let sc = c.s[j as usize - 1] + (c.s[j as usize] - c.s[j as usize - 1]) * t;
                    if sc < c.ab[0] || sc > c.lang() - c.ab[1] || (hoehe(k, s) - hoehe(c, sc)).abs() > 3.5 {
                        continue;
                    }
                    // (where one goes on in the other they touch)
                    if k.knoten.iter().enumerate().any(|(i, x)| *x != KEINER && c.knoten.contains(x) && w.knoten[*x as usize].art == Knotenart::Uebergang && (if i == 0 { s } else { lang - s }) < 30.0) {
                        continue;
                    }
                    let e = c.breite(sc);
                    let d = sqrt_fast(d);
                    nah |= d < halb[0] + e[0] + 0.8 * halb[1].min(e[1]);
                    nah_eng |= d < 12.0 && (!gemeinsam(k, c) || s > 30.0 && s < lang - 30.0);
                }
                if nah { (lauf, wo) = (lauf + 2.0, p); }
                if nah_eng { (lauf_eng, wo_eng) = (lauf_eng + 2.0, p); }
                s += 2.0;
            }
            // (the first steps out of a junction two pavements may still touch behind their common corner)
            if lauf > 4.5 {
                auf.push((wo, lauf));
            }
            if lauf_eng > 4.0 {
                eng.push((wo_eng, lauf_eng));
            }
        }
        (quer, quer_neben, auf, eng)
    });
    let (mut quer, mut quer_neben, mut auf, mut eng) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for t in teile {
        quer.extend(t.0);
        quer_neben.extend(t.1);
        auf.extend(t.2);
        eng.extend(t.3);
    }
    // (what is left of it, some places in a hundred thousand, is odd to look at and nothing one gets stuck at)
    let zahl = b.knoten;
    b.dazu("Straßen kreuzen ohne Knoten", 5, quer);
    b.dazu("Wege und Zufahrten kreuzen ohne Knoten", 8, quer_neben);
    b.dazu("zwei Straßenflächen überlappen", zahl / 250, auf);
    b.dazu("zwei Straßen näher als 12 m nebeneinander", zahl / 300, eng);
    // ---- junction by junction
    let (mut spitz, mut stummel, mut nah, mut knapp, mut schleife, mut falsch) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (n, k) in w.knoten.iter().enumerate() {
        let ort = welt(k.um, k.p);
        let am_rand = ort.1.abs() > crate::Z1;
        let arme: Vec<&Arm> = k.arme.iter().filter(|a| a.mit && w.kanten[a.kante as usize].strasse()).collect();
        if arme.len() > 2 {
            for i in 0..arme.len() {
                let (a, c) = (w.arm(arme[i]).weg(), w.arm(arme[(i + 1) % arme.len()]).weg());
                let cos = skalar(a, c);
                if cos > 0.735 {
                    spitz.push((ort, crate::math::atan2(kreuz(a, c).abs(), cos) * 57.3));
                }
            }
        }
        if arme.len() == 1 && k.arme.len() == 1 && !am_rand {
            // (a street that ends: how long it is to the next junction)
            let e = &w.kanten[arme[0].kante as usize];
            if e.lang() < 40.0 {
                stummel.push((ort, e.lang()));
            }
        }
        let _ = n;
        // (its outline goes round it once: no kerb crosses another)
        if k.zahl > 0 {
            let f = w.form(n);
            let r: Vec<P> = f.rand().iter().map(|p| (p[0], p[1])).collect();
            let schlecht = !(inhalt(&r) > if arme.is_empty() { 1.5 } else { 4.0 }) || super::form::verschlungen(&r);
            if schlecht {
                falsch.push((ort, k.arme.len() as f32));
            }
        }
    }
    for k in &w.kanten {
        let ort = welt(k.um, k.ort(0.5 * k.lang(), 0.0));
        if k.strasse() && k.knoten[0] != KEINER && k.knoten[0] == k.knoten[1] {
            schleife.push((ort, k.lang()));
        }
        if !k.strasse() || k.knoten.contains(&KEINER) {
            continue;
        }
        let echt = |n: u32| w.knoten[n as usize].arme.iter().filter(|a| a.mit).count() > 2;
        if echt(k.knoten[0]) && echt(k.knoten[1]) {
            let grenze = if k.gasse == Some(Gassenart::Gasse) || k.art == Art::Kopfstein || k.art == Art::Pflaster { 15.0 } else { 29.0 };
            if k.lang() < grenze {
                nah.push((ort, k.lang()));
            }
        }
        if k.ab[0] + k.ab[1] > k.lang() - 0.5 {
            knapp.push((ort, k.lang()));
        }
    }
    b.dazu("Winkel unter 43 Grad", zahl / 500, spitz);
    b.dazu("Stummel unter 40 m", zahl / 120, stummel);
    b.dazu("Knoten zu nah beieinander", zahl / 200, nah);
    b.dazu("Kreuzungen, die ineinander reichen", zahl / 600, knapp);
    // (a village's green has its street round it)
    b.dazu("Schleifen an einem Knoten", zahl / 250, schleife);
    b.dazu("Kreuzungsflächen, die sich selbst schneiden", zahl / 600, falsch);
    let (enden, allein, weiler) = super::anbindung::lose_enden(l);
    b.dazu("Straßen, die im Nichts enden", 0, enden);
    b.dazu("Orte ohne Anschluss ans Netz", 0, allein);
    // (a hamlet whose lane would have to go under a railway or through a hill where there is no room)
    b.dazu("Weiler ohne Anschluss ans Netz", 3, weiler);
    b.dazu("Autobahnböschungen, die man nicht hinaufkommt", 0, boeschungen(l).1);
    b.was.extend(bauwerke(l).was);
    let (durch, alle) = boden(l, werk, 6.0);
    b.dazu("Boden durch die Fahrbahn", (alle / 300_000) as u32, durch);
    b.dazu("Holzmasten im Wasser, in Brücken, auf Straßen und Gleisen", 0, crate::masten::falsche(l));
    b.dazu("Feldfrucht zwischen Gleisen", 0, crate::flur::zwischen_gleisen_falsch(l));
    b.dazu("Lokschuppen ohne Gleis", 0, schuppen_ohne_gleis(l));
    b.dazu("Dorfränder mit Zacken", 0, crate::siedlung::dorf::zacken(&l.orte));
    for (name, hoechstens, orte) in crate::weiher::pruefen(l) {
        b.dazu(name, hoechstens, orte);
    }
    b
}

/// tunnels, bridges, slopes: what no engineer would build.  Enough for it is the land with its net (Landstrich::rohbau)
pub fn bauwerke(l: &Landstrich) -> Befund {
    let mut b = Befund::default();
    let weit = |a: P, b: P| abstand(a, b);
    // ---- tunnels: with a mountain over them all the way, none for a forest road, none beyond the region's edge
    let (mut duenn, mut klein, mut draussen) = (Vec::new(), Vec::new(), Vec::new());
    for t in &l.netz.tunnel {
        let lang: f32 = t.linie.windows(2).map(|w| weit(w[0].0, w[1].0)).sum();
        let mitte = t.linie[t.linie.len() / 2].0;
        if matches!(t.klasse, Klasse::Waldweg | Klasse::Feldweg | Klasse::Weg) {
            klein.push((mitte, lang));
        }
        if t.linie.iter().any(|p| p.0.1 < crate::Z0 || p.0.1 > crate::Z1 || p.0.0 < crate::WELT[0] || p.0.0 > crate::WELT[1]) {
            draussen.push((mitte, lang));
        }
        let (mut s, mut am_duennsten) = (0.0, (f32::MAX, mitte));
        for w in t.linie.windows(2) {
            let d = weit(w[0].0, w[1].0).max(0.01);
            let quer = innen(mal(minus(w[1].0, w[0].0), 1.0 / d));
            // (not at its mouths: there the hill begins)
            if (!t.anfang || s > 9.0) && (!t.ende || lang - s > 9.0) {
                for q in [0.0, 1.0, -1.0] {
                    let p = plus(w[0].0, mal(quer, q * t.halb));
                    let v = l.hoehe(p.0, p.1) - w[0].1;
                    if v < am_duennsten.0 {
                        am_duennsten = (v, p);
                    }
                }
            }
            s += d;
        }
        if am_duennsten.0 < DECKUNG {
            duenn.push((am_duennsten.1, am_duennsten.0));
        }
    }
    b.dazu("Tunnel unter weniger als 7,5 m Berg", 0, duenn);
    b.dazu("Tunnel an Wald- und Feldwegen", 0, klein);
    b.dazu("Tunnel jenseits der Grenze", 0, draussen);
    // ---- the railway: nowhere steeper than three in a hundred (over 40 m)
    let mut steil = Vec::new();
    let (mut lang, mut zu_steil) = (0.0f32, 0.0f32);
    for s in l.netz.strassen.iter().filter(|s| s.klasse == Klasse::Bahn) {
        let mut a = 0;
        let mut lauf = (0.0f32, 0.0f32, (0.0, 0.0));
        let mut d = 0.0;
        for i in 1..s.punkte.len() {
            let je = weit(s.punkte[i - 1], s.punkte[i]);
            (d, lang) = (d + je, lang + je);
            while a + 1 < i && d - weit(s.punkte[a], s.punkte[a + 1]) >= 40.0 {
                d -= weit(s.punkte[a], s.punkte[a + 1]);
                a += 1;
            }
            let g = (s.y[i] - s.y[a]).abs() / d.max(1.0);
            if d >= 30.0 && g > 0.0315 {
                zu_steil += je;
                lauf = (lauf.0 + je, lauf.1.max(g), s.punkte[i]);
            } else if lauf.0 > 0.0 {
                steil.push((lauf.2, 100.0 * lauf.1));
                lauf = (0.0, 0.0, (0.0, 0.0));
            }
        }
        if lauf.0 > 0.0 {
            steil.push((lauf.2, 100.0 * lauf.1));
        }
    }
    steil.sort_by(|a, b| b.1.total_cmp(&a.1));
    b.km = lang / 1000.0;
    b.kanten = zu_steil as u32;
    b.dazu("Bahn steiler als 3 %", 0, steil);
    // ---- roads: no step in one, over four metres at least (a car that comes to it stands on its nose)
    let mut stufen = Vec::new();
    for s in l.netz.strassen.iter().filter(|s| s.klasse <= Klasse::Weg) {
        let mut a = 0;
        let mut d = 0.0;
        for i in 1..s.punkte.len() {
            d += weit(s.punkte[i - 1], s.punkte[i]);
            while a + 1 < i && d - weit(s.punkte[a], s.punkte[a + 1]) >= 4.0 {
                d -= weit(s.punkte[a], s.punkte[a + 1]);
                a += 1;
            }
            let g = (s.y[i] - s.y[a]).abs() / d.max(1.0);
            if d >= 4.0 && g > 0.6 {
                stufen.push((s.punkte[i], 100.0 * g));
            }
        }
    }
    stufen.sort_by(|a, b| b.1.total_cmp(&a.1));
    b.dazu("Stufen in Landstraßen (über 60 %)", 0, stufen);
    // ---- viaducts: over valleys, from slope to slope
    let (bahn, strasse): (Vec<Fund>, Vec<Fund>) = viadukte(&l.netz, &|p| l.offen(p.0, p.1), &l.wasser).into_iter().partition(|f| f.0 == Klasse::Bahn);
    let [bahn, strasse] = [bahn, strasse].map(|v| v.into_iter().map(|f| (f.1, f.2)).collect());
    b.dazu("Bahnviadukte ohne Tal", 0, bahn);
    b.dazu("Straßenviadukte ohne Tal", 0, strasse);
    b
}

/// what a way is, where on it something was found, how long that is (m)
pub(crate) type Fund = (Klasse, P, f32);

/// viaducts that go over no valley: a way that runs high over the land for longer than a valley is broad (`offen`: the ground without men's works)
pub(crate) fn viadukte(netz: &crate::netz::Netz, offen: &dyn Fn(P) -> f32, wasser: &crate::wasser::Wasser) -> Vec<Fund> {
    let mut v = Vec::new();
    for s in netz.strassen.iter().filter(|s| !s.rampe) {
        let (mut lauf, mut hoch, mut ab) = (0.0f32, 0.0f32, 0);
        for i in 0..s.punkte.len() {
            let p = s.punkte[i];
            let d = s.y[i] - offen(p);
            // (beyond the region's edge they go straight on, whatever lies there)
            if d > 5.0 && i + 1 < s.punkte.len() && p.1.abs() < crate::Z1 {
                (lauf, hoch) = (lauf + abstand(p, s.punkte[i + 1]), hoch.max(d));
                continue;
            }
            // (a road's length is that of its curves)
            if lauf > if s.klasse == Klasse::Bahn { 1500.0 } else { 1030.0 } && hoch > 9.0 {
                v.push((s.klasse, s.punkte[(ab + i) / 2], lauf));
            }
            (lauf, hoch, ab) = (0.0, 0.0, i + 1);
        }
    }
    for br in netz.bruecken.iter().filter(|b| b.lang() > 1000.0) {
        let (p, y) = br.linie[br.linie.len() / 2];
        // (over a lake, a great river they are as long as it is broad)
        if y - offen(p) > 9.0 && !wasser.nass(p.0, p.1, 0.0) && p.1.abs() < crate::Z1 {
            v.push((br.klasse, p, br.lang()));
        }
    }
    v
}

/// does the ground come up through a road?  As it is drawn and driven on: triangles between its heights at every metre.  Each `je` m along every road, seven
/// places across -> where, how high; how many places were looked at
pub fn boden(l: &Landstrich, werk: &Werk, je: f32) -> (Vec<(P, f32)>, u64) {
    let w = &l.wege;
    const TEIL: usize = 128;
    let teile = werk.alle(w.kanten.len().div_ceil(TEIL), &|t| {
        let (mut v, mut n) = (Vec::new(), 0u64);
        // (the heights at whole metres, each asked for once)
        let mut da: alloc::collections::BTreeMap<(i32, i32), f32> = Default::default();
        for k in &w.kanten[t * TEIL..((t + 1) * TEIL).min(w.kanten.len())] {
            if k.y.is_empty() {
                continue;
            }
            let lang = k.lang();
            let zahl = (lang / je) as usize + 1;
            for i in 0..zahl {
                let s = (i as f32 + 0.5) * lang / zahl as f32;
                // (nor right before a tunnel's mouth: the hill begins there)
                if k.oben(s) || k.hoch.iter().any(|h| s > h[0] - 1.5 && s < h[1] + 1.5) {
                    continue;
                }
                for q in -3i32..=3 {
                    let p = plus(k.um, k.ort(s, q as f32 / 3.0 * (k.breite(s)[0] - 0.05)));
                    let Some(st) = w.an(p.0, p.1).filter(|s| !s.y.is_nan()) else { continue };
                    n += 1;
                    let (a, b) = (crate::noise::floor_i(p.0), crate::noise::floor_i(p.1));
                    let (u, v2) = (p.0 - a as f32, p.1 - b as f32);
                    let mut h = |i: i32, j: i32| *da.entry((a + i, b + j)).or_insert_with(|| l.hoehe((a + i) as f32, (b + j) as f32));
                    let e = [h(0, 0), h(1, 0), h(0, 1), h(1, 1)];
                    // (whichever way its square is parted)
                    let eins = if u + v2 < 1.0 { e[0] + (e[1] - e[0]) * u + (e[2] - e[0]) * v2 } else { e[3] + (e[2] - e[3]) * (1.0 - u) + (e[1] - e[3]) * (1.0 - v2) };
                    let zwei = if u > v2 { e[0] + (e[1] - e[0]) * u + (e[3] - e[1]) * v2 } else { e[0] + (e[2] - e[0]) * v2 + (e[3] - e[2]) * u };
                    let hoch = eins.max(zwei) - (st.y + st.hoch);
                    if hoch > 0.01 {
                        v.push((p, hoch));
                    }
                }
            }
            if da.len() > 200_000 {
                da.clear();
            }
        }
        (v, n)
    });
    let zahl = teile.iter().map(|t| t.1).sum();
    (teile.into_iter().flat_map(|t| t.0).collect(), zahl)
}

/// so much mountain over its floor a tunnel has everywhere but at its mouths (m)
pub const DECKUNG: f32 = 7.5;

/// what stands in the ways: houses, trees, walls, things
pub fn im_weg(l: &Landstrich, werk: &Werk) -> Befund {
    use crate::typen::*;
    let w = &l.wege;
    let mut b = Befund { kanten: w.kanten.len() as u32, knoten: w.knoten.iter().filter(|k| k.zahl > 0).count() as u32, ..Befund::default() };
    type Funde = [Vec<(P, f32)>; 5];
    let teile: Vec<Funde> = werk.alle(l.orte.len(), &|n| {
        let o = &l.orte[n];
        let mut f: Funde = Default::default();
        // ---- houses (and a platform's roof over a street)
        for h in o.bestand.haeuser.iter().filter(|h| h.art == Hausart::Bahnsteigdach) {
            for t in o.bestand.teile(h) {
                if let Some(p) = (-20..=20).map(|i| plus((o.x, o.z), t.ecke(i as f32 / 20.0, 0.0))).find(|p| w.an(p.0, p.1).is_some_and(|s| s.was == Streifen::Fahrbahn)) {
                    f[0].push((p, t.ab));
                }
            }
        }
        for t in o.bestand.haeuser.iter().flat_map(|h| o.bestand.teile(h)).filter(|t| t.ab < 0.1) {
            if let Some((wo, tief, fahrbahn)) = super::raeumen::im_weg(w, (o.x, o.z), t) {
                f[if fahrbahn { 0 } else { 1 }].push((wo, tief));
            }
        }
        for t in o.bestand.baeume.iter().filter(|t| !super::raeumen::baum_steht(w, o.x + t.x, o.z + t.z)) {
            f[2].push(((o.x + t.x, o.z + t.z), t.hoch));
        }
        // (a loading ramp: its platform, 1 m round the edge left out)
        for r in &o.bestand.rampen {
            let quer = innen(r.hin);
            for i in 0..=12 {
                for k in -1..=1 {
                    let q = plus(hin((o.x + r.x, o.z + r.z), r.hin, (i as f32 / 6.0 - 1.0) * (0.5 * r.lang - 1.0)), mal(quer, k as f32 * (0.5 * r.breit - 1.0)));
                    if w.an(q.0, q.1).is_some_and(|s| s.was == Streifen::Fahrbahn) {
                        f[4].push((q, r.hoch));
                    }
                }
            }
        }
        for z in &o.bestand.zaeune {
            // (wires hang over a street: only their poles stand)
            let punkte = if z.art == Zaunart::Freileitung { z.punkte.clone() } else { gleichmaessig(&z.punkte, 1.0) };
            for q in punkte {
                let p = (o.x + q.0, o.z + q.1);
                if w.an(p.0, p.1).is_some_and(|s| s.was != Streifen::Bankett && s.rand < -0.05 || s.was == Streifen::Gehweg && s.kante != KEINER && s.rand < w.kanten[s.kante as usize].profil.seite - 0.3) {
                    f[3].push((p, z.hoch));
                    break;
                }
            }
        }
        // (a bus at its stop, what broke down on a motorway's shoulder: abgestellt.rs)
        for d in o.bestand.dinge.iter().filter(|d| !crate::sperren::ist(o) && !crate::abgestellt::ist_streifen(o) && d.art != Dingart::Bus) {
            let p = (o.x + d.x, o.z + d.z);
            if !matches!(d.art, Dingart::Schranke) && w.an(p.0, p.1).is_some_and(|s| s.was == Streifen::Fahrbahn && s.rand < -0.05) {
                f[4].push((p, d.art as u8 as f32));
            }
        }
        f
    });
    let mut alle: Funde = Default::default();
    for t in teile {
        for (a, x) in alle.iter_mut().zip(t) {
            a.extend(x);
        }
    }
    let [haus, haus_gehweg, baum, zaun, ding] = alle;
    b.dazu("Häuser auf der Fahrbahn", 0, haus);
    b.dazu("Häuser auf dem Gehweg", 0, haus_gehweg);
    b.dazu("Bäume der Orte im Weg", 0, baum);
    b.dazu("Mauern und Zäune im Weg", 0, zaun);
    b.dazu("Dinge auf der Fahrbahn", 0, ding);
    let kl = super::huelle::Kloetze::neu(l);
    b.dazu("Ecken, um die kein großes Fahrzeug kommt", 0, super::huelle::engen(l, &kl, werk).into_iter().map(|e| (e.p, e.was.len() as f32)).collect());
    let kl = super::huelle::Kloetze::sammeln(l, true);
    b.dazu("Kurven, in denen ein Haus, eine Mauer oder ein Baum einem langen LKW im Weg steht", 0, super::kurven::engen(l, &kl, werk).into_iter().map(|e| (e.p, e.was.len() as f32)).collect());
    b.dazu("Ware in der Einfahrt eines Hallentors", 0, l.orte.iter().flat_map(|o| super::raeumen::vor_toren(&o.bestand).into_iter().map(|i| { let d = &o.bestand.dinge[i]; ((o.x + d.x, o.z + d.z), 1.0) })).collect());
    b.dazu("Stellplätze einer Kaserne, auf denen ein Haus steht", 0, l.orte.iter().filter_map(|o| Some((o, o.bestand.kaserne.as_ref()?))).flat_map(|(o, k)| {
        k.plaetze.iter().filter(|q| o.bestand.trakte.iter().any(|t| { let (u, v) = t.innen(q.0 .0, q.0 .1); t.ab < 3.0 && u.abs() < 0.5 * t.breit + 1.0 && v.abs() < 0.5 * t.tief + 1.0 })).map(|q| (plus(q.0, (o.x, o.z)), 1.0)).collect::<Vec<_>>()
    }).collect());
    // (some: what they led up to was taken away since, a fence, a shed: raeumen.rs)
    b.dazu("Fußwege ohne Weg zu einer Straße", 400, super::fusswege::allein(l, werk));
    b.dazu("Fußwege, die im Nichts enden", 15, super::fusswege::lose(l, werk));
    // ---- the woods' and the rows' trees: squares of 100 m round every junction and along the roads
    let nahe: Vec<Vec<(P, f32)>> = werk.alle(w.kanten.len().div_ceil(64), &|t| {
        let mut v = Vec::new();
        for k in w.kanten.iter().skip(t * 64).take(64).filter(|k| k.strasse()) {
            for (i, q) in gleichmaessig(&k.punkte, 60.0).into_iter().enumerate() {
                if i % 4 != 0 && k.lang() > 300.0 {
                    continue;
                }
                let p = plus(q, k.um);
                for s in l.staemme([p.0 - 20.0, p.1 - 20.0, p.0 + 20.0, p.1 + 20.0]) {
                    // (a hand's breadth over the edge of a road through the woods is none)
                    if w.nah(s.x, s.z) < if k.ort == KEINER { -0.12 } else { 0.35 } {
                        v.push(((s.x, s.z), w.nah(s.x, s.z)));
                    }
                }
            }
        }
        v
    });
    let mut nahe: Vec<(P, f32)> = nahe.into_iter().flatten().collect();
    nahe.sort_by(|a, b| a.0.0.total_cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1)));
    nahe.dedup_by(|a, b| a.0 == b.0);
    b.dazu("Bäume des Landes im Weg (Stichprobe)", 0, nahe);
    b
}

/// how the motorways lie in the land: where they run over open, fairly level ground
#[derive(Clone, Debug, Default)]
pub struct Dammbefund {
    /// so many cross sections, the mean height of the road over the open ground there, the share between 1.2 and 3.5 m
    pub schnitte: u32,
    pub hoch: f32,
    pub soll: f32,
    /// the steepest any bank is over 1.5 m (rise over run); the most ground stands up between two wheels 4 m apart (m)
    pub steil: f32,
    pub kuppe: f32,
}

/// Across every motorway's banks, every 200 m to both sides: can tracks and wheels get up and down there?  Banks only (a cutting in a mountain is as steep as
/// the mountain), none where another way or a bridge lies near
pub fn boeschungen(l: &Landstrich) -> (Dammbefund, Vec<(P, f32)>) {
    let w = &l.wege;
    let (mut b, mut schlecht) = (Dammbefund::default(), Vec::new());
    let mut soll = 0u32;
    for (nr, k) in w.kanten.iter().enumerate().filter(|k| k.1.art == Art::Autobahn && k.1.ort == KEINER) {
        let lang = k.lang();
        let mut s = 60.0;
        while s < lang - 60.0 {
            let da = s;
            s += 200.0;
            if k.hoch.iter().chain(&k.unter).any(|h| da > h[0] - 45.0 && da < h[1] + 45.0) {
                continue;
            }
            for z in [-1.0f32, 1.0] {
                let halb = k.breite(da)[0];
                let ort = |d: f32| welt(k.um, k.ort(da, z * (halb + d)));
                // (level, open ground beside it: what lies 40 to 70 m off)
                let (o, aussen) = (l.offen(ort(4.0).0, ort(4.0).1), l.offen(ort(70.0).0, ort(70.0).1));
                let y = k.hoehe(da);
                if (o - aussen).abs() > 5.0 || y - o < -0.5 || y - o > 11.0 || ort(0.0).1.abs() > crate::Z1 {
                    continue;
                }
                // (a stream along its foot: there it has a wall's slope down to the water)
                let frei = [2.0f32, 5.0, 8.0, 24.0, 38.0].iter().all(|&d| { let p = ort(d); !l.wasser.nass(p.0, p.1, 6.0) && w.korb.an(p.0, p.1).iter().all(|&t| w.stuecke[t as usize].0 as usize == nr)
                    // (a railway's cutting beside it is the railway's)
                    && l.netz.korb.an(p.0, p.1).iter().all(|&t| l.netz.stuecke[t as usize].klasse != Klasse::Bahn) });
                if !frei {
                    continue;
                }
                // (from its edge to some metres beyond its foot)
                let h: Vec<f32> = (0..4 + (2.0 * ((y - o).max(0.0) / crate::netz::BOESCHUNG + 11.0)) as usize).map(|i| { let p = ort(-2.0 + 0.5 * i as f32); l.hoehe(p.0, p.1) }).collect();
                b.schnitte += 1;
                b.hoch += y - o;
                soll += u32::from((1.2..=3.5).contains(&(y - o)));
                let steil = h.windows(4).map(|v| (v[3] - v[0]).abs() / 1.5).fold(0.0, f32::max);
                let kuppe = h.windows(9).map(|v| v[4] - 0.5 * (v[0] + v[8])).fold(0.0, f32::max);
                b.steil = b.steil.max(steil);
                b.kuppe = b.kuppe.max(kuppe);
                if steil > 0.62 || kuppe > 0.42 {
                    schlecht.push((ort(4.0), if steil > 0.62 { steil } else { kuppe }));
                }
            }
        }
    }
    b.hoch /= b.schnitte.max(1) as f32;
    b.soll = soll as f32 / b.schnitte.max(1) as f32;
    (b, schlecht)
}
