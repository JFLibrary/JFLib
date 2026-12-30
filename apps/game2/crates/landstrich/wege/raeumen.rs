//! What would stand in a way is taken out of it.  The places plan their walls, trees and things before the net is one; here everything is held
//! against its surfaces once: a wall ends at a street or opens for it, a tree stands in its strip or not at all, a car where cars are parked.  And
//! the tracks between the fields end where they meet a road, or are led on to it.

use super::*;
use crate::typen::*;
use crate::{Landstrich, Werk};
use alloc::vec;

/// how much was taken away: trees, things, metres of walls and fences (for tests and tools)
#[derive(Clone, Copy, Debug, Default)]
pub struct Geraeumt {
    pub haeuser: u32,
    /// houses that had no room beside the ways at all
    pub fort: u32,
    pub baeume: u32,
    pub dinge: u32,
    pub zaun_m: f32,
    pub pfad_km: [f32; 2],
}

/// so far out from its wall (m) nothing is stored before a hall's gate: a lorry backs out of it in one go
const VORFAHRT: f32 = 11.0;

/// the drives before the gates of a place's halls: the middle of each, the way out, half its length, half its breadth
fn vorfahrten(b: &Bestand) -> Vec<(P, P, f32, f32)> {
    let mut v = Vec::new();
    for h in &b.haeuser {
        let teile = b.teile(h);
        for (i, t) in teile.iter().enumerate().filter(|t| t.1.hat(merkmal::TORE) && !t.1.hat(merkmal::ZERSTOERT)) {
            let (w, p) = (crate::kirchenbau::wand(t, 0), crate::aufbau::fassade::Plan::von(h, teile, i));
            if p.hat_tore(w.halb) {
                let (zahl, halb, _) = p.tormass(w.halb);
                v.extend((0..zahl).map(|k| (hin(w.ort(crate::aufbau::fassade::Plan::tor(w.halb, k, zahl), 0.0), w.aus, 0.5 * VORFAHRT + 0.1), w.aus, 0.5 * VORFAHRT, halb)));
            }
        }
    }
    v
}

/// the stores of a yard (pallets, crates, steel, heaps) that stand in the drive of a hall's gate
pub(crate) fn vor_toren(b: &Bestand) -> Vec<usize> {
    let ware: Vec<(usize, &Ding, P)> = b.dinge.iter().enumerate().filter_map(|(i, d)| Some((i, d, crate::abgestellt::ware(d)?))).collect();
    if ware.is_empty() {
        return Vec::new();
    }
    let frei = vorfahrten(b);
    ware.into_iter().filter(|(_, d, g)| frei.iter().any(|f| (f.0.0 - d.x).abs() < 24.0 && (f.0.1 - d.z).abs() < 24.0 && crate::siedlung::geo::kisten(f.0, f.1, f.2, f.3, (d.x, d.z), d.hin, g.1, g.0, 0.0))).map(|w| w.0).collect()
}

pub(crate) fn raeumen(l: &mut Landstrich, werk: &Werk) -> Geraeumt {
    let ich = &*l;
    let neu = werk.alle(ich.orte.len(), &|n| {
        let o = &ich.orte[n];
        let b = &o.bestand;
        if b.zaeune.is_empty() && b.baeume.is_empty() && b.dinge.is_empty() && b.haeuser.is_empty() {
            return None;
        }
        let mut trakte: Vec<(u32, Trakt)> = b.haeuser.iter().flat_map(|h| (h.erster..h.erster + h.zahl as u32).filter(|i| schlicht(h.art) || h.art == Hausart::Bahnhof || h.art == Hausart::Kirche && *i > h.erster && anbau(&b.trakte[*i as usize]))).filter_map(|i| { let mut t = b.trakte[i as usize]; haus_zurueck(&ich.wege, (o.x, o.z), &mut t).then_some((i, t)) }).collect();
        // (a church, a tower keeps its form: it steps back as a whole, some metres at the most)
        for h in b.haeuser.iter().filter(|h| !schlicht(h.art)) {
            let wer = h.erster..h.erster + h.zahl as u32;
            let teile: Vec<Trakt> = wer.clone().map(|i| trakte.iter().find(|t| t.0 == i).map_or(b.trakte[i as usize], |t| t.1)).collect();
            let um = |d: P| teile.iter().map(move |t| Trakt { x: t.x + d.0, z: t.z + d.1, ..*t });
            let frei = |d: P| um(d).filter(|t| t.ab < 0.1).all(|t| im_weg(&ich.wege, (o.x, o.z), &t).is_none());
            if frei((0.0, 0.0)) {
                continue;
            }
            // (into no other building, if it can be)
            let andere: Vec<Trakt> = b.haeuser.iter().filter(|q| q.erster != h.erster && abstand((q.x, q.z), (h.x, h.z)) < q.r + h.r + 4.0).flat_map(|q| (q.erster..q.erster + q.zahl as u32).map(|i| trakte.iter().find(|t| t.0 == i).map_or(b.trakte[i as usize], |t| t.1))).filter(|t| t.ab < 9.0).collect();
            let allein = |d: P| um(d).all(|t| andere.iter().all(|q| !kisten((t.x, t.z), t.hin, 0.5 * t.tief, 0.5 * t.breit, (q.x, q.z), q.hin, 0.5 * q.tief, 0.5 * q.breit, 0.07)));
            let schritte = || [0.8f32, 1.6, 2.4, 3.2].iter().flat_map(|r| (0..8).map(move |i| { let (s, c) = crate::noise::sin_cos(i as f32 * 0.785_398); (r * c, r * s) })).filter(|d| frei(*d));
            let dahin = schritte().find(|d| allein(*d)).or_else(|| schritte().next());
            if let Some(d) = dahin {
                trakte.retain(|t| !wer.contains(&t.0));
                trakte.extend(wer.zip(um(d)));
            }
        }
        // (a house that still stands in a way after all steps back is not built)
        let fort: Vec<bool> = b.haeuser.iter().map(|h| schlicht(h.art) && (h.erster..h.erster + h.zahl as u32).any(|i| { let t = trakte.iter().find(|t| t.0 == i).map_or(&b.trakte[i as usize], |t| &t.1); t.ab < 0.1 && im_weg(&ich.wege, (o.x, o.z), t).is_some() })).collect();
        let baeume: Vec<Baum> = b.baeume.iter().copied().filter(|t| baum_steht(&ich.wege, o.x + t.x, o.z + t.z)).collect();
        let zu = vor_toren(b);
        let dinge: Vec<Ding> = b.dinge.iter().enumerate().filter(|d| zu.binary_search(&d.0).is_err()).map(|d| *d.1).filter(|d| ding_steht(&ich.wege, &ich.netz, (o.x, o.z), d) && ding_eben(ich, (o.x, o.z), d)).collect();
        let zaeune: Vec<Zaun> = b.zaeune.iter().flat_map(|z| zaun(ich, (o.x, o.z), z)).collect();
        Some((baeume, dinge, zaeune, trakte, fort))
    });
    let mut g = Geraeumt::default();
    // ---- on the islands of roundabouts: a lime, some birches, a boulder
    let mut inseln: Vec<(u32, P, u32)> = Vec::new();
    for (n, k) in ich.wege.knoten.iter().enumerate().filter(|k| k.1.insel > 0.0) {
        inseln.push((ich.wege.kanten[k.arme[0].kante as usize].ort, k.p, crate::noise::hash2(n as i32, 5, ich.salz)));
    }
    for (o, x) in l.orte.iter_mut().zip(neu) {
        let Some((baeume, dinge, zaeune, trakte, fort)) = x else { continue };
        let b = &mut o.bestand;
        g.baeume += (b.baeume.len() - baeume.len()) as u32;
        g.dinge += (b.dinge.len() - dinge.len()) as u32;
        let lang = |z: &[Zaun]| z.iter().map(|z| bogenmass(&z.punkte)).sum::<f32>();
        g.zaun_m += lang(&b.zaeune) - lang(&zaeune);
        (b.baeume, b.dinge, b.zaeune) = (baeume, dinge, zaeune);
        g.haeuser += trakte.len() as u32;
        for (i, t) in trakte {
            b.trakte[i as usize] = t;
        }
        g.fort += fort.iter().filter(|f| **f).count() as u32;
        super::anbindung::ohne_haeuser(o, &fort);
    }
    for (ort, p, h) in inseln {
        let b = &mut l.orte[ort as usize].bestand;
        let mut baum = |x: f32, z: f32, hoch: f32, art: Baumart| b.baeume.push(Baum { x: p.0 + x, z: p.1 + z, hoch, art });
        match h % 5 {
            0 | 1 => baum(0.0, 0.0, 8.0 + (h >> 8 & 7) as f32, Baumart::Linde),
            2 => [(2.6, 0.4), (-1.4, 2.3), (-1.0, -2.5)].into_iter().for_each(|(x, z)| baum(x, z, 9.0 + z, Baumart::Birke)),
            3 => baum(0.0, 0.0, 10.0, Baumart::Kastanie),
            _ => b.dinge.push(Ding { x: p.0, z: p.1, hin: (0.0, 1.0), art: Dingart::Felsblock, wurf: (h >> 8) as u16 }),
        }
    }
    let vorher = l.fluren.pfade.iter().map(|p| bogenmass(&p.punkte)).sum::<f32>() / 1000.0;
    let ich = &*l;
    let je = 200usize;
    let pfade: Vec<Pfad> = werk.alle(ich.fluren.pfade.len().div_ceil(je), &|t| ich.fluren.pfade[t * je..((t + 1) * je).min(ich.fluren.pfade.len())].iter().flat_map(|p| pfad(ich, p)).collect::<Vec<_>>()).into_iter().flatten().collect();
    g.pfad_km = [vorher, pfade.iter().map(|p| bogenmass(&p.punkte)).sum::<f32>() / 1000.0];
    l.fluren.pfade_setzen(pfade);
    g
}

/// how deep a place lies in a street or in its pavement, from behind (m)
pub(super) fn im_gehweg(w: &Wegenetz, p: P) -> Option<f32> {
    let s = w.an(p.0, p.1).filter(|s| s.was != Streifen::Bankett)?;
    if s.kante != KEINER {
        return Some(w.kanten[s.kante as usize].profil.seite - s.rand);
    }
    // (in a junction: how far its back is)
    let kn = &w.knoten[s.knoten as usize];
    let q = (p.0 - kn.um.0 - kn.p.0, p.1 - kn.um.1 - kn.p.1);
    let d = w.form(s.knoten as usize).ecken().flat_map(|e| e.aussen.windows(2)).map(|a| lot(q, (a[0][0], a[0][1]), (a[1][0], a[1][1])).0).fold(f32::MAX, f32::min);
    // (where a corner runs out, or two streets only go over into each other, there is no pavement: as far as it lies on the carriageway, and a kerb's breadth)
    let auf = if s.was == Streifen::Fahrbahn { -s.rand + 0.21 } else { 0.0 };
    Some(if d == f32::MAX { auf } else { sqrt_fast(d).max(auf) })
}

/// where a wing's outline (every 1.5 m of it) lies deepest in a carriageway (true) or further in a pavement than a doorstep, and how deep
pub(super) fn im_weg(w: &Wegenetz, o: P, t: &Trakt) -> Option<(P, f32, bool)> {
    let (na, nb) = ((t.breit / 1.5) as i32 + 1, (t.tief / 1.5) as i32 + 1);
    let mut tief = [0.0f32; 2];
    let mut wo = (0.0, 0.0);
    let mut sieh = |a: f32, c: f32| {
        let p = plus(o, t.ecke(a, c));
        if let Some(s) = w.an(p.0, p.1) {
            match s.was {
                Streifen::Fahrbahn | Streifen::Parken if s.rand < -0.1 => if -s.rand > tief[0] { (tief[0], wo) = (-s.rand, p) },
                Streifen::Gehweg | Streifen::Gruen => if let Some(d) = im_gehweg(w, p) && d > tief[1] { (tief[1], wo) = (d, p) },
                _ => {}
            }
        }
    };
    for i in 0..=na {
        let a = 2.0 * i as f32 / na as f32 - 1.0;
        sieh(a, 1.0);
        sieh(a, -1.0);
    }
    for i in 0..=nb {
        let c = 2.0 * i as f32 / nb as f32 - 1.0;
        sieh(1.0, c);
        sieh(-1.0, c);
    }
    if tief[0] > 0.0 { Some((wo, tief[0], true)) } else if tief[1] > 0.45 { Some((wo, tief[1], false)) } else { None }
}

/// a house whose wings may be of any breadth (a tower, a mill, a church has its own form)
pub(crate) fn schlicht(a: Hausart) -> bool {
    use Hausart as H;
    matches!(a, H::Wohnhaus | H::Doppelhaus | H::Reihenhaus | H::Stadthaus | H::Villa | H::Mehrfamilienhaus | H::Zeile | H::Punkthaus | H::Plattenbau | H::Bauernhaus | H::Scheune | H::Stall | H::Schuppen | H::Laden | H::Gasthof | H::Hotel | H::Buero | H::Bank | H::Supermarkt | H::Halle | H::Lager | H::Werkstatt | H::Fabrik
        | H::Post | H::Polizei | H::Feuerwehr | H::Schule | H::Universitaet | H::Krankenhaus | H::Kaufhaus | H::Garage | H::Gueterhalle | H::Unterkunft | H::Fahrzeughalle | H::Wache | H::Kommandohaus | H::Sporthalle | H::Kapelle
        | H::Hafenspeicher | H::Hochhaus | H::Gewaechshaus | H::Parkhaus | H::Markthalle | H::Museum | H::Theater | H::Schwimmbad | H::Forsthaus | H::Saegewerk)
}

/// a church's low hall or vestry beside its nave: that may become shorter as any house
fn anbau(t: &Trakt) -> bool {
    t.traufe() < 7.5 && t.breit.max(t.tief) > 6.0 && !t.hat(merkmal::RUND)
}

/// a wing that reaches into a pavement becomes narrower by that, a narrow one steps back; at a round corner, between two streets that meet at a sharp
/// angle it takes more than one go
fn haus_zurueck(w: &Wegenetz, o: P, t: &mut Trakt) -> bool {
    let mut anders = false;
    for _ in 0..7 {
        if !einmal_zurueck(w, o, t) {
            break;
        }
        anders = true;
    }
    anders
}

fn einmal_zurueck(w: &Wegenetz, o: P, t: &mut Trakt) -> bool {
    let mut enger = false;
    // (a round tower keeps its form: it steps back)
    let rund = t.hat(merkmal::RUND);
    // (some metres more: at a junction nah is rough)
    if t.ab > 0.1 || w.nah(o.0 + t.x, o.1 + t.z) > 0.5 * (t.breit + t.tief) + 6.0 {
        return false;
    }
    for seite in 0..4 {
        let vor = if seite % 2 == 0 { 1.0f32 } else { -1.0 };
        let quer = seite < 2;
        // (a place every metre: a round corner reaches into a front only so far)
        let n = (if quer { t.breit } else { t.tief } as i32).clamp(8, 90);
        let tief = (0..=n).filter_map(|i| {
            let a = 2.0 * i as f32 / n as f32 - 1.0;
            im_gehweg(w, plus(o, if quer { t.ecke(a, vor) } else { t.ecke(vor, a) }))
        }).fold(0.0f32, f32::max);
        if !(0.2..6.0).contains(&tief) {
            continue;
        }
        let d = tief + 0.04;
        let (a, b) = (t.ecke(0.0, 0.0), if quer { t.ecke(0.0, vor) } else { t.ecke(vor, 0.0) });
        let r = einheit(minus(b, a));
        let mass = if quer { &mut t.tief } else { &mut t.breit };
        if rund || *mass - d < 3.0 {
            if d < if rund { 3.0 } else { 1.4 } {
                (t.x, t.z) = hin((t.x, t.z), r, -d);
                enger = true;
            }
            continue;
        }
        *mass -= d;
        (t.x, t.z) = hin((t.x, t.z), r, -0.5 * d);
        enger = true;
    }
    enger
}

impl Wegenetz {
    /// is a place on an edge's side free of what is driven or walked over: no junction, no drive, no path, no painted way within `luft` m
    fn ruhig(&self, k: &Kante, p: P, luft: f32) -> bool {
        let (_, s) = an_linie(&k.punkte, minus(p, k.um));
        s > k.ab[0] + 0.5 && s < k.lang() - k.ab[1] - 0.5 && k.quert.iter().all(|q| (q.s - s).abs() > q.halb + luft) && k.zebra.iter().all(|z| s < z[0] - luft || s > z[1] + luft) && k.bahn.iter().all(|b| s < b.von - luft || s > b.bis + luft)
            // (nor on a bridge: it would stand on the river's bed below)
            && k.hoch.iter().all(|h| s < h[0] - luft || s > h[1] + luft)
    }
}

/// may a tree stand there: beside all ways; in a strip of green; in a broad pavement in line behind the kerb
pub fn baum_steht(w: &Wegenetz, x: f32, z: f32) -> bool {
    let Some(s) = w.an(x, z) else { return w.nah(x, z) > 0.35 };
    if s.kante == KEINER {
        // (on a roundabout's island)
        return s.was == Streifen::Mittelgruen && s.rand < -8.0;
    }
    let k = &w.kanten[s.kante as usize];
    match s.was {
        Streifen::Mittelgruen => w.ruhig(k, (x, z), 2.5),
        Streifen::Gruen => s.rand > 0.7 && w.ruhig(k, (x, z), 1.3),
        Streifen::Gehweg => k.profil.gruen < 0.5 && k.profil.seite >= 2.4 && s.rand > 0.75 && s.rand < 1.15 && w.ruhig(k, (x, z), 1.3),
        _ => false,
    }
}

/// half a thing's ground: across, along the way it looks
/// (as game2_core ding_halb has them)
pub(super) fn halb(a: Dingart) -> (f32, f32) {
    match a {
        Dingart::Auto => (0.88, 2.15),
        Dingart::Lieferwagen => (1.0, 2.55),
        Dingart::Traktor => (1.0, 1.65),
        Dingart::Anhaenger => (1.1, 2.4),
        Dingart::Bagger => (1.25, 2.0),
        Dingart::Container => (1.22, 3.05),
        Dingart::Marktstand => (1.2, 1.6),
        Dingart::Sonnenschirm | Dingart::Picknicktisch | Dingart::Denkmal => (0.9, 0.9),
        Dingart::Brunnen => (2.1, 2.1),
        Dingart::Wachhaus | Dingart::Panzersperre => (0.7, 0.7),
        Dingart::Prellbock => (1.2, 0.8),
        Dingart::Kiosk => (1.4, 1.2),
        Dingart::Schuttmulde => (1.0, 1.9),
        Dingart::Wohnwagen => (1.1, 2.3),
        Dingart::Lastwagen => (1.25, 4.0),
        Dingart::Bus => (1.28, 6.1),
        Dingart::Schuettgut => (4.4, 3.9),
        Dingart::Misthaufen => (2.4, 2.4),
        Dingart::Baukran => (2.3, 2.3),
        Dingart::Baustoffe => (1.5, 1.7),
        Dingart::Waescheleine => (2.5, 0.7),
        Dingart::Gartenmoebel | Dingart::Schaukel | Dingart::Klettergeruest | Dingart::Trampolin => (1.8, 1.8),
        Dingart::Fahrraeder => (1.5, 0.9),
        Dingart::Muelltonnen => (1.3, 0.35),
        Dingart::Tischtennis => (0.8, 1.4),
        Dingart::Zapfsaeule => (0.5, 0.4),
        Dingart::Stromkasten => (0.6, 0.2),
        _ => (0.2, 0.2),
    }
}

/// what stands flat on a lawn does not hang over a bank: beside water, no corner of it is much higher or lower than its middle
fn ding_eben(l: &Landstrich, o: P, d: &Ding) -> bool {
    use Dingart as D;
    let r = match d.art {
        D::Sandkasten | D::Schaukel | D::Rutsche | D::Klettergeruest | D::Trampolin | D::Tischtennis | D::Kompost | D::Hochbeet | D::Gewaechshaus => 1.5,
        D::Gartenmoebel | D::Waeschespinne | D::Sonnenschirm => 1.2,
        _ => return true,
    };
    let p = (o.0 + d.x, o.1 + d.z);
    if !l.wasser.nass(p.0, p.1, 9.0) {
        return true;
    }
    let y = l.hoehe(p.0, p.1);
    [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)].iter().all(|q| !l.wasser.nass(p.0 + q.0, p.1 + q.1, 0.5) && (l.hoehe(p.0 + q.0, p.1 + q.1) - y).abs() < 0.45)
}

fn ding_steht(w: &Wegenetz, netz: &crate::netz::Netz, o: P, d: &Ding) -> bool {
    use Dingart as D;
    // (what belongs to the railway or lies in the water has its own rules)
    if d.art == D::Schranke {
        return true;
    }
    // (a boat: not under a bridge's deck)
    if d.art == D::Boot {
        return w.nah(o.0 + d.x, o.1 + d.z) > 0.6;
    }
    // (no train stands in a level crossing, nor in the way of those on the region's lines)
    if matches!(d.art, D::Gueterwagen | D::Kesselwagen | D::Flachwagen | D::Lokomotive) {
        return (-4..=4).all(|i| { let q = hin((o.0 + d.x, o.1 + d.z), d.hin, 1.9 * i as f32); w.nah(q.0, q.1) > 0.5 && !netz.korb.an(q.0, q.1).iter().any(|&t| { let t = &netz.stuecke[t as usize]; t.klasse == crate::netz::Klasse::Bahn && lot(q, t.a, t.b).0 < if t.halb > 4.0 { 13.0 } else { 4.0 } }) });
    }
    let p = (o.0 + d.x, o.1 + d.z);
    if w.nah(p.0, p.1) > 4.0 {
        return true;
    }
    let auto = matches!(d.art, D::Auto | D::Lieferwagen);
    // (a rock is as large as its number says: game2_core felsgroesse)
    let (a, b) = if d.art == D::Felsblock { let g = 0.6 + (d.wurf & 255) as f32 / 160.0; (1.15 * g, g) } else { halb(d.art) };
    let quer = innen(d.hin);
    let stellen = [(0.0f32, 0.0f32), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.0, 0.5), (0.0, -0.5)];
    for (i, e) in stellen.iter().enumerate() {
        let q = hin(hin(p, quer, e.0 * (a + 0.12)), d.hin, e.1 * (b + 0.1));
        let Some(s) = w.an(q.0, q.1) else { continue };
        match s.was {
            Streifen::Fahrbahn => return false,
            Streifen::Parken => if !auto { return false },
            _ => if auto || s.kante == KEINER && i == 0 && s.rand < 0.25 { return false },
        }
        if s.kante != KEINER && i == 0 && !w.ruhig(&w.kanten[s.kante as usize], q, if auto { 3.4 } else { 0.5 }) {
            return false;
        }
        // (nobody parks on the inside of a tight bend, where a long one's rear comes along: 18 m of the street that turn by more than twenty degrees)
        if auto && i == 0 && s.kante != KEINER {
            let k = &w.kanten[s.kante as usize];
            let (_, wo) = an_linie(&k.punkte, minus(q, k.um));
            let (vor, nach) = (k.richtung((wo - 9.0).max(0.1)), k.richtung((wo + 9.0).min(k.lang() - 0.1)));
            let mitte = k.ort(wo, 0.0);
            let seite = skalar(innen(k.richtung(wo)), minus(minus(q, k.um), mitte));
            let dreht = skalar(innen(vor), nach);
            if dreht.abs() > 0.342 && dreht * seite > 0.0 {
                return false;
            }
        }
    }
    true
}

/// a wall, a fence without what lies on streets, their pavements, drives and paths; a garden's ends at the water
fn zaun(l: &Landstrich, o: P, z: &Zaun) -> Vec<Zaun> {
    let w = &l.wege;
    let trocken = |p: P| !z.art.im_garten() || !l.wasser.nass(o.0 + p.0, o.1 + p.1, 0.3);
    // (a quay goes up to a bridge's own walls)
    let am_kopf = |p: P| z.art == Zaunart::Kaimauer && w.brueckenrand(plus(o, p)) < 3.5;
    let luft = match z.art { Zaunart::Stadtmauer => 0.8, Zaunart::Kaimauer => 0.5, Zaunart::Hecke => 0.45, Zaunart::Mauer | Zaunart::Bruchsteinmauer => 0.4, _ => 0.12 };
    let frei = |p: P| {
        // (a quay is a block, most of it out over the water: kai::BLOCK)
        if z.art == Zaunart::Kaimauer {
            let naechstes = z.punkte.windows(2).map(|s| (lot(p, s[0], s[1]).0, einheit(minus(s[1], s[0])))).fold((f32::MAX, (1.0, 0.0)), |a, b| if b.0 < a.0 { b } else { a });
            let see = mal(innen(naechstes.1), -crate::kai::BLOCK[1]);
            if [1.0f32, 0.5].iter().any(|t| { let q = plus(p, mal(see, *t)); w.nah(o.0 + q.0, o.1 + q.1) < if am_kopf(p) { 0.04 } else { luft } }) {
                return false;
            }
        }
        w.nah(o.0 + p.0, o.1 + p.1) > if am_kopf(p) { 0.04 } else { luft } && trocken(p)
    };
    if z.punkte.iter().all(|p| w.nah(o.0 + p.0, o.1 + p.1) > 30.0) && bogenmass(&z.punkte) < 25.0 && gleichmaessig(&z.punkte, 1.0).into_iter().all(trocken) {
        return vec![z.clone()];
    }
    let teile = crate::siedlung::plan::teile_wo(&z.punkte, 0.7, &frei);
    teile.into_iter().filter(|t| bogenmass(t) > if z.art == Zaunart::Kaimauer { 5.0 } else { 0.8 }).map(|t| Zaun { punkte: duenn(&t, 0.03), art: z.art, hoch: z.hoch }).collect()
}

/// a track without what lies on roads; its ends led on to a road near by; nothing left that is too short to be one
fn pfad(l: &Landstrich, p: &Pfad) -> Vec<Pfad> {
    let bahn = |q: P| l.netz.korb.an(q.0, q.1).iter().any(|&t| { let t = &l.netz.stuecke[t as usize]; t.klasse == Klasse::Bahn && !t.tunnel && lot(q, t.a, t.b).0 < (t.halb + 1.5) * (t.halb + 1.5) });
    let frei = |q: P| l.wege.nah(q.0, q.1) > -0.2 && !bahn(q);
    let mut out = Vec::new();
    for mut t in crate::siedlung::plan::teile_wo(&p.punkte, 2.0, &frei) {
        // (beside a road it is that road)
        let neben = |q: P| l.wege.nah(q.0, q.1) < 9.0;
        let n = gleichmaessig(&t, 6.0);
        let anteil = n.iter().filter(|q| neben(**q)).count() as f32 / n.len() as f32;
        if anteil > 0.5 {
            continue;
        }
        for hinten in [false, true] {
            let (e, vor) = if hinten { (t[t.len() - 1], t[t.len() - 2]) } else { (t[0], t[1]) };
            if l.wege.nah(e.0, e.1) < 1.0 {
                continue;
            }
            // ---- the nearest road ahead, to which the way is free
            let d = einheit(minus(e, vor));
            let mut best = (46.0f32, None);
            for k in -4..=4 {
                let r = gedreht(d, 0.28 * k as f32);
                let mut s = 2.0;
                while s < best.0 {
                    let q = hin(e, r, s);
                    let nah = l.wege.nah(q.0, q.1);
                    if nah < 0.0 {
                        best = (s + 1.5 * (k as f32).abs(), Some(q));
                        break;
                    }
                    if bahn(q) || l.wasser.nass(q.0, q.1, 1.0) || l.orte.is_empty() {
                        break;
                    }
                    s += if nah < f32::MAX { nah.max(1.0) } else { 6.0 };
                }
            }
            if let Some(q) = best.1 {
                if hinten { t.push(q) } else { t.insert(0, q) }
            }
        }
        if bogenmass(&t) > 70.0 {
            out.push(Pfad { klasse: p.klasse, punkte: t });
        }
    }
    out
}
