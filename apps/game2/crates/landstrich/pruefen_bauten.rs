//! Do buildings keep their own rules?  What stands before their walls stands on no road and in no other building; a clock, a window lies whole in its
//! wall; a gate has its arch; what is being built is there in every stage.  No house stands in another one, in a town's wall, on a bridge (`ineinander`).
//! Asked by tests, never by the game.

use crate::orte::OrtArt;
use crate::kirchenbau::{self as kirche, Baustil, Teil};
use crate::pruefen::Befund;
use crate::rohbau::Stand;
use crate::siedlung::geo::{abstand, einheit, hin, innen, kisten, mal, mi, minus, skalar};
use crate::typen::*;
use crate::vorbau;
use crate::Landstrich;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// so far one building's walls may stand in another's: a row's fire walls, one against the other (m)
pub const TOUCHIERT: f32 = 0.1;

/// a wing's outline (a round one as sixteen corners), how many there are
fn umriss(t: &Trakt) -> ([P; 16], usize) {
    let mut p = [(0.0, 0.0); 16];
    if t.hat(merkmal::RUND) {
        for (i, p) in p.iter_mut().enumerate() {
            *p = hin((t.x, t.z), crate::siedlung::geo::richtung(i as f32 * 0.392_699_1), 0.5 * t.breit.min(t.tief));
        }
        return (p, 16);
    }
    for (p, k) in p.iter_mut().zip([(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)]) {
        *p = t.ecke(k.0, k.1);
    }
    (p, 4)
}

/// how deep two outlines stand in one another: the least way that parts them (0: they do not)
fn tiefe(a: &[P], b: &[P]) -> f32 {
    let mut tief = f32::MAX;
    for v in [a, b] {
        for (i, p) in v.iter().enumerate() {
            let d = innen(einheit(minus(v[(i + 1) % v.len()], *p)));
            let weit = |e: &[P]| e.iter().fold((f32::MAX, f32::MIN), |r, x| { let s = skalar(*x, d); (r.0.min(s), r.1.max(s)) });
            let (x, y) = (weit(a), weit(b));
            tief = tief.min(x.1.min(y.1) - x.0.max(y.0));
            if tief <= 0.0 {
                return 0.0;
            }
        }
    }
    tief
}

/// a stretch of a wall, of a bridge: so broad to each side
fn streifen(a: P, b: P, halb: f32) -> [P; 4] {
    let n = mal(innen(einheit(minus(b, a))), halb);
    [hin(a, n, 1.0), hin(b, n, 1.0), hin(b, n, -1.0), hin(a, n, -1.0)]
}

/// buildings that stand in one another deeper than TOUCHIERT, in a town's wall, on a place's bridge: how many pairs were looked at, [how deep, where, what]
pub fn ineinander(l: &Landstrich) -> (u32, Vec<(f32, P, String)>) {
    let (mut paare, mut v) = (0u32, Vec::new());
    for o in &l.orte {
        let b = &o.bestand;
        for (n, h) in b.haeuser.iter().enumerate() {
            for m in b.lage.nachbarn(n).iter().map(|m| *m as usize).filter(|m| *m > n) {
                let g = &b.haeuser[m];
                paare += 1;
                let mut tief = 0.0f32;
                for p in b.teile(h).iter().filter(|p| p.geschosse > 0) {
                    let (pu, pn) = umriss(p);
                    for q in b.teile(g).iter().filter(|q| q.geschosse > 0 && p.traufe().min(q.traufe()) - p.ab.max(q.ab) > 0.1) {
                        let (qu, qn) = umriss(q);
                        tief = tief.max(tiefe(&pu[..pn], &qu[..qn]));
                    }
                }
                if tief > TOUCHIERT {
                    v.push((tief, (o.x + h.x, o.z + h.z), format!("{:?} und {:?}", h.art, g.art)));
                }
            }
        }
        // ---- (its own towers and gates stand in a wall)
        let mut an = |a: P, e: P, halb: f32, was: &str| {
            let (s, m, r) = (streifen(a, e, halb), mi(a, e, 0.5), 0.5 * abstand(a, e) + halb);
            for h in b.haeuser.iter().filter(|h| abstand((h.x, h.z), m) < h.r + r && !matches!(h.art, Hausart::Mauerturm | Hausart::Stadttor)) {
                let tief = b.teile(h).iter().filter(|t| t.geschosse > 0 && t.ab < 0.1).map(|t| { let (u, n) = umriss(t); tiefe(&u[..n], &s) }).fold(0.0f32, f32::max);
                if tief > TOUCHIERT {
                    v.push((tief, (o.x + h.x, o.z + h.z), format!("{:?} und {was}", h.art)));
                }
            }
        };
        for z in b.zaeune.iter().filter(|z| z.art == Zaunart::Stadtmauer) {
            z.punkte.windows(2).for_each(|w| an(w[0], w[1], 0.7, "Stadtmauer"));
        }
        for z in &b.bruecken {
            z.linie.windows(2).for_each(|w| an(w[0], w[1], z.halb, "Brücke"));
        }
    }
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    (paare, v)
}

pub fn bauten(l: &Landstrich) -> Befund {
    let mut b = Befund::default();
    let mut stile = [0u32; 7];
    let (mut pfeiler, mut im_weg, mut im_haus) = (0u32, 0u32, 0u32);
    let (mut fenster, mut verdeckt, mut hinaus) = (0u32, 0u32, 0u32);
    let (mut uhren, mut halb) = (0u32, 0u32);
    let (mut tore, mut ohne) = (0u32, 0u32);
    let mut vor = [0u32; 3];
    let mut stand = [0u32; 5];
    let (mut geruest, mut auf_weg) = ([0u32; 2], 0u32);
    let (mut ruinen, mut schutt) = (0u32, 0u32);
    // (timber frames; those under another roof than a gabled or hipped one; those of buildings that never were one)
    let mut fachwerk = [0u32; 3];
    let mut fachwerk_wo: Vec<String> = Vec::new();
    let mut wo: Vec<String> = Vec::new();
    let mut tor_wo: Vec<String> = Vec::new();
    let mut fenster_wo: Vec<String> = Vec::new();
    for o in &l.orte {
        for (nr, h) in o.bestand.haeuser.iter().enumerate() {
            let t = o.bestand.teile(h);
            // (a place before a wall: on a road, in another building)
            let mut frei = |p: P, was: &str, im_weg: &mut u32, im_haus: &mut u32| {
                let (x, z) = (o.x + p.0, o.z + p.1);
                let weg = l.wege.nah(x, z) < -0.1;
                let haus = o.haeuser_bei(x, z).iter().any(|q| *q as usize != nr && o.bestand.teile(&o.bestand.haeuser[*q as usize]).iter().any(|t| { let (u, v) = t.innen(p.0, p.1); t.ab < 2.0 && u.abs() < 0.5 * t.breit && v.abs() < 0.5 * t.tief }));
                *im_weg += u32::from(weg);
                *im_haus += u32::from(haus);
                if (weg || haus) && wo.len() < 12 {
                    wo.push(format!("{was} bei {x:.0}, {z:.0} {}", if weg { "auf einem Weg" } else { "in einem Haus" }));
                }
            };
            let sakral = matches!(h.art, Hausart::Kirche | Hausart::Kapelle);
            if sakral && !t[0].hat(merkmal::ZERSTOERT) {
                stile[Baustil::von(&t[0]) as usize] += 1;
                for i in 0..t.len() {
                    for p in kirche::pfeiler(t, i) {
                        pfeiler += 1;
                        frei((p.ort.0 + p.hin.0 * p.vor, p.ort.1 + p.hin.1 * p.vor), "Strebepfeiler", &mut im_weg, &mut im_haus);
                    }
                    for n in 0..4 {
                        let w = kirche::wand(&t[i], n);
                        for f in kirche::fenster(t, i, n) {
                            fenster += 1;
                            let unten = if f.form == kirche::Form::Kreis { f.kaempfer - f.halb } else { f.unten };
                            verdeckt += u32::from(kirche::bedeckt(t, i, w.ort(f.x, 0.3)) > unten + 0.05);
                            let ueber = f.x.abs() + f.halb > w.halb || f.scheitel() > t[i].first();
                            hinaus += u32::from(ueber);
                            if ueber && fenster_wo.len() < 6 {
                                fenster_wo.push(format!("Fenster über dem Rand bei {:.0}, {:.0}: Wand {n} von {:.1} x {:.1} m, {f:?}", o.x + h.x, o.z + h.z, 2.0 * w.halb, t[i].traufe()));
                            }
                        }
                        if kirche::teil(t, i) == Teil::Turm && let Some([y, r]) = kirche::turm(t, i, n).uhr {
                            uhren += 1;
                            halb += u32::from(y - r < kirche::bedeckt(t, i, w.ort(0.0, 0.3)) || y + r > kirche::glockenboden(&t[i]) || r > w.halb);
                        }
                    }
                }
            }
            // ---- a gate of two towers
            if h.art == Hausart::Stadttor && t.len() >= 2 && !t.iter().any(|t| t.hat(merkmal::ZERSTOERT)) {
                tore += 1;
                match vorbau::torbogen(h.art, t) {
                    Some(b) if b.weg.kaempfer >= 4.2 && b.weg.halb >= 1.5 => {}
                    _ => {
                        ohne += 1;
                        if tor_wo.len() < 6 {
                            tor_wo.push(format!("Tor ohne Bogen bei {:.0}, {:.0}", o.x + h.x, o.z + h.z));
                        }
                    }
                }
            }
            for i in 0..t.len() {
                if let Some(x) = vorbau::vorbau(h.art, t, i) {
                    vor[match x { vorbau::Vorbau::Saeulen(_) => 0, vorbau::Vorbau::Laube(ref l) if l.balkon => 1, _ => 2 }] += 1;
                    for k in x.kloetze().iter().filter(|k| k.y[0] < 0.5) {
                        frei(k.m, "Säule", &mut im_weg, &mut im_haus);
                    }
                }
            }
            let teile = t;
            for (i, t) in teile.iter().enumerate().filter(|t| t.1.fassade == Fassade::Fachwerk) {
                fachwerk[0] += 1;
                if !crate::fachwerk::richtig(h.art, teile, i) {
                    fachwerk[1 + usize::from(!crate::fachwerk::passt(h.art, teile))] += 1;
                    if fachwerk_wo.len() < 6 {
                        fachwerk_wo.push(format!("{:?} bei {:.0}, {:.0}: {:.0} x {:.0} m, {} Geschosse, ab {:.1} m, {:?}", h.art, o.x + t.x, o.z + t.z, t.breit, t.tief, t.geschosse, t.ab, t.dach));
                    }
                }
            }
            // (scaffolds, on finished houses and on building sites)
            let auf = Stand::von(h.art, &t[0]).map_or(crate::rohbau::geruest_am_haus(&t[0]), |s| crate::rohbau::geruest(h.wurf, &t[0], s));
            for n in (0..4).filter(|n| auf[*n] > 0.0) {
                geruest[usize::from(Stand::von(h.art, &t[0]).is_some())] += 1;
                auf_weg += u32::from(!crate::rohbau::geruest_frei(&l.wege, (o.x, o.z), &kirche::wand(&t[0], n)));
            }
            for (i, w) in t.iter().enumerate().filter(|w| w.1.hat(merkmal::ZERSTOERT) && crate::ruinen::steht_offen(h.art, w.1)) {
                ruinen += 1;
                schutt += u32::from(crate::ruinen::haufen(w, &crate::ruinen::rest(h, t, i)).iter().any(|q| crate::ruinen::liegt_im_weg(&l.wege, (o.x, o.z), q)));
                b.fehler.extend((h.art != Hausart::Ruine).then(|| format!("{:?} bei {:.0}, {:.0} ist noch als Ruine geplant", h.art, o.x + w.x, o.z + w.z)));
            }
            if let Some(s) = Stand::von(h.art, &t[0]) {
                stand[s as usize - 9] += 1;
            }
        }
    }
    b.zahlen.push(format!("Kirchen und Kapellen: {} romanisch, {} gotisch, {} Backsteingotik, {} barock, {} neugotisch, {} nach 1950", stile[1], stile[2], stile[3], stile[4], stile[5], stile[6]));
    b.zahlen.push(format!("{pfeiler} Strebepfeiler, {} Säulenvorbauten, {} Lauben, {} Kreuzgänge: {im_weg} Stellen auf einem Weg, {im_haus} in einem anderen Haus", vor[0], vor[1], vor[2]));
    b.zahlen.push(format!("{fenster} Kirchenfenster, {verdeckt} hinter einem Anbau, {hinaus} über den Wandrand; {uhren} Turmuhren, {halb} angeschnitten"));
    b.zahlen.push(format!("{tore} Tore mit zwei Türmen, {ohne} ohne Bogen"));
    b.zahlen.push(format!("Baustellen: {} Bodenplatten, {} Mauern, {} Decken, {} Dachstühle, {} Stahlbetonskelette; {} Gerüste an fertigen Häusern, {} an Rohbauten, {auf_weg} auf einem Weg", stand[0], stand[1], stand[2], stand[3], stand[4], geruest[0], geruest[1]));
    wo.extend(tor_wo);
    wo.extend(fenster_wo);
    if (im_weg + im_haus) * 100 > pfeiler + 1 || verdeckt > 0 || hinaus > 0 || halb > 0 || ohne * 10 > tore {
        b.fehler.push(format!("Bauten: {im_weg} Pfeiler und Säulen auf Wegen, {im_haus} in Häusern, {verdeckt} Fenster verdeckt, {hinaus} über dem Rand, {halb} Uhren angeschnitten, {ohne} Tore ohne Bogen: {}", wo.join("; ")));
    }
    let (paare, eng) = ineinander(l);
    b.zahlen.push(format!("{paare} Paare von Nachbarn, {} stehen tiefer als {TOUCHIERT:.2} m ineinander", eng.len()));
    if !eng.is_empty() {
        b.fehler.push(format!("{} Bauten stehen ineinander: {}", eng.len(), eng.iter().take(8).map(|(t, p, was)| format!("{t:.2} m {was} bei {:.0}, {:.0}", p.0, p.1)).collect::<Vec<_>>().join("; ")));
    }
    // (the rows' yard wings, once everything has its place)
    let dunkel: u32 = l.orte.iter().map(crate::siedlung::reihe::dunkle_hoefe).sum();
    b.zahlen.push(format!("{dunkel} Hofflügel mit einer Wand dicht vor ihren Fenstern"));
    if dunkel > 0 {
        b.fehler.push(format!("{dunkel} Hofflügel haben eine Wand dicht vor ihren Fenstern"));
    }
    b.zahlen.push(format!("{} Bauten hat der Krieg getroffen, {ruinen} Trakte von Burgruinen, bei {schutt} liegt Schutt auf einem Weg", l.orte.iter().map(|o| o.bestand.gebrannt.len()).sum::<usize>()));
    if schutt > 0 {
        b.fehler.push(format!("bei {schutt} Ruinen liegt Schutt auf einem Weg"));
    }
    b.zahlen.push(format!("{} Trakte aus Fachwerk, {} ohne Sattel-, Walm- oder Krüppelwalmdach, {} an Bauten, die keines haben", fachwerk[0], fachwerk[1], fachwerk[2]));
    if fachwerk[1] + fachwerk[2] > 0 {
        b.fehler.push(format!("{} von {} Trakten aus Fachwerk haben ein falsches Dach, {} gehören zu Bauten ohne Fachwerk: {}", fachwerk[1], fachwerk[0], fachwerk[2], fachwerk_wo.join("; ")));
    }
    if auf_weg > 0 {
        b.fehler.push(format!("{auf_weg} Gerüste stehen auf einem Weg"));
    }
    // ---- no place is called like a real one, no two like each other
    let mut namen: Vec<&str> = l.orte.iter().filter(|o| o.einzel.is_none() && matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf | OrtArt::Weiler | OrtArt::Stuetzpunkt)).map(|o| o.name.trim_start_matches("Lager ")).filter(|n| !n.is_empty()).collect();
    let echt: Vec<&str> = namen.iter().copied().filter(|n| crate::orte::echt(n)).collect();
    let zahl = namen.len();
    namen.sort_unstable();
    namen.dedup();
    b.zahlen.push(format!("{zahl} Ortsnamen, {} doppelt, {} echte: {}", zahl - namen.len(), echt.len(), echt.join(", ")));
    if !echt.is_empty() {
        b.fehler.push(format!("Orte heißen wie echte: {}", echt.join(", ")));
    }
    // ---- a machine stands beside the stores of its yard, in none of them
    let (mut maschinen, mut in_ware, mut ware_wo) = (0u32, 0u32, Vec::new());
    for o in &l.orte {
        let ware: Vec<_> = o.bestand.dinge.iter().filter_map(|d| Some((d, crate::abgestellt::ware(d)?))).collect();
        for (d, a) in o.bestand.dinge.iter().filter(|d| d.art != Dingart::Auto).filter_map(|d| Some((d, crate::abgestellt::masse(d)?))) {
            maschinen += 1;
            if let Some((w, _)) = ware.iter().find(|(w, g)| (w.x - d.x).abs() < 20.0 && (w.z - d.z).abs() < 20.0 && kisten((d.x, d.z), d.hin, a.1, a.0, (w.x, w.z), w.hin, g.1, g.0, 0.15)) {
                in_ware += 1;
                if ware_wo.len() < 8 {
                    ware_wo.push(format!("{:?} in {:?} bei {:.0}, {:.0}", d.art, w.art, o.x + d.x, o.z + d.z));
                }
            }
        }
    }
    b.zahlen.push(format!("{maschinen} abgestellte Maschinen, Anhänger und Container, {in_ware} in der Ware eines Hofs: {}", ware_wo.join("; ")));
    if in_ware > 0 {
        b.fehler.push(format!("{in_ware} Maschinen stehen in der Ware eines Hofs: {}", ware_wo.join("; ")));
    }
    if stand.contains(&0) {
        b.fehler.push(format!("nicht jeder Stand eines Rohbaus kommt vor: {stand:?}"));
    }
    b
}
