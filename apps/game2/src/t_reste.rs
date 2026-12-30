// t_reste -- nothing in a town under fire looks as if nothing had happened to it: buildings of every kind, castles in ruins and shells of houses among them, what
// stands in streets, on markets and in gardens, the bridges, the holes in the ground; what the war did before the game began (game2_core zerstoerung/vorher.rs)
//
//   game2 --test landstrich --teil reste
//
// The game's own state, asked in numbers: how many burst in a building that is whole, how many things stand whole beside a burst, how many holes have no crater
// that would draw their edge.  The same every time.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::autos::{dritte_wurzel, von_ding};
use game2_core::feuerauftrag::{gefechtsstadt, vorkampf};
use game2_core::flugplatz::Land;
use game2_core::land_boden::{stueck, stuecke, zerbricht};
use game2_core::munster::Gelaende;
use game2_core::zerstoerung::treffer::haus_an;
use game2_core::zerstoerung::{Belag, Klasse};
use landstrich::typen::{Dingart, Hausart, Zaunart};

use crate::t_land_boden::{boden, spiel};
use crate::Ctx;

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    vorher(c, g, land)?;
    einzeln(c, land);
    stadt(c, g, land)
}

/// what was no building to the damage once: castles in ruins, sites, cranes.  Six shells of 155 mm into each of some
fn einzeln(c: &mut Ctx, land: Land) {
    use landstrich::rohbau::Stand;
    let l = land.0;
    let arten: [(&str, &dyn Fn(Hausart, Option<Stand>) -> bool); 5] = [
        ("Burgruinen", &|a, _| a == Hausart::Ruine),
        ("Wände im Bau", &|_, s| matches!(s, Some(Stand::Waende | Stand::Dachstuhl))),
        ("Decken im Bau", &|_, s| s == Some(Stand::Decke)),
        ("Skelette", &|_, s| s == Some(Stand::Skelett)),
        ("Kräne", &|a, _| a == Hausart::Kran),
    ];
    for (name, art) in arten {
        let v: Vec<(u16, u32)> = l.orte.iter().enumerate().flat_map(|(o, q)| q.bestand.haeuser.iter().enumerate().filter(|(_, h)| art(h.art, Stand::von(h.art, &q.bestand.teile(h)[0]))).map(move |(n, _)| (o as u16, n as u32))).take(6).collect();
        let mut text = Vec::new();
        for nr in &v {
            let o = &l.orte[nr.0 as usize];
            let h = &o.bestand.haeuser[nr.1 as usize];
            let teile = o.bestand.teile(h);
            let mut z = game2_core::zerstoerung::Zerstoerung::default();
            let null = game2_core::zerstoerung::werk::hausgrund(land, *nr)[1];
            for k in 0..6u32 {
                let t = &teile[k as usize % teile.len()];
                let e = t.ecke([0.9, -0.9, 0.9, -0.9, 0.0, 0.0][k as usize], [0.9, -0.9, -0.9, 0.9, 0.9, -0.9][k as usize]);
                z.treffer(land, physics::Vec3::new((o.x + e.0) as f64, null + (t.ab + 0.4 * (t.traufe() - t.ab).min(5.0)) as f64, (o.z + e.1) as f64), -physics::Vec3::Y, 9.0, 0.155, 40 + k);
                z.abwarten(land, 6000);
            }
            text.push(format!("{:?}", z.haus(*nr).map_or(Klasse::Heil, |s| s.klasse)));
        }
        c.note(&format!("{name}: {} nach sechs Granaten {}", v.len(), text.join(", ")));
        c.check(text.iter().all(|t| t != "Heil"), || format!("{name} halten sechs Granaten aus: {}", text.join(", ")));
    }
}

/// buildings the war was at before the game
fn vorher(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let l = land.0;
    let v = g.vorher.clone().ok_or("nichts vorher")?;
    let alle: usize = l.orte.iter().map(|o| o.bestand.gebrannt.len()).sum();
    let mut je = [0usize; 5];
    v.zerstoerung.haeuser().for_each(|h| je[h.1.klasse as usize] += 1);
    let t0 = plat::time_us();
    let korb = g.land_korb.clone().ok_or("kein Verzeichnis")?;
    let zwei = crate::app::mit_werk(&|_, _| {}, |w| game2_core::land_boden::Vorher::neu(land, &korb, w));
    let ms = (plat::time_us() - t0) as f64 / 1e3;
    let (mut a, mut b) = (v.zerstoerung.clone(), zwei.zerstoerung.clone());
    let bytes = a.ablegen(3);
    c.check(bytes == b.ablegen(3), || String::from("was vor dem Spiel geschah, ist beim zweiten Mal anders"));
    let t0 = plat::time_us();
    let da = game2_core::zerstoerung::Zerstoerung::holen(&bytes, 3).map(|z| game2_core::land_boden::Vorher::aus(land, &korb, z));
    let holen = (plat::time_us() - t0) as f64 / 1e3;
    let t0 = plat::time_us();
    let im_schutt = game2_core::land_boden::im_schutt(land, &v.zerstoerung);
    let schutt_ms = (plat::time_us() - t0) as f64 / 1e3;
    c.check(da.is_some_and(|d| d.zerstoerung.clone().ablegen(3) == bytes && d.zerstoerung.bild().1.len() == v.zerstoerung.bild().1.len() && d.zerstoerung.bild().1.iter().all(|(n, s)| v.zerstoerung.bild().1.get(n).is_some_and(|t| t.stand == s.stand))), || String::from("was vor dem Spiel geschah, kommt nicht zurück, wie es abgelegt wurde"));
    // ---- rubble on the ways
    let (mut wege, mut m2, mut wo) = (0u32, 0u32, None);
    let schicht = v.zerstoerung.boden_bild().0;
    for (i, k) in schicht.seit(0) {
        let Some(t) = schicht.tafel(i, k) else { continue };
        for (n, _) in t.iter().enumerate().filter(|z| z.1.schutt > 0) {
            let (x, z) = (i * 64 + n as i32 % 64, k * 64 + n as i32 / 64);
            m2 += 1;
            if haus_an(land, x as f64, z as f64, 0.0).is_none() && l.wege.nah(x as f32, z as f32) < 0.05 {
                wege += 1;
                wo = Some((x, z));
            }
        }
    }
    c.note(&format!("{alle} Bauten traf der Krieg vor dem Spiel: heil, mit Löchern, ohne Dach, ausgebrannt, Stumpf {je:?}; Schutt auf {m2} m², {wege} davon auf Wegen; {ms:.0} ms, {} KB abgelegt, daraus wieder da in {holen:.0} ms; {schutt_ms:.0} ms davon, was im Schutt steht: {} Dinge, {} Bäume", bytes.len() >> 10, im_schutt.0.len(), im_schutt.1.len()));
    c.check(alle > 100 && je[0] * 20 < alle && je[2] + je[3] + je[4] > alle / 3, || format!("{alle} Bauten sollten getroffen sein: {je:?}"));
    c.check(wege == 0, || format!("Schutt von früher auf {wege} m² Weg, zuletzt bei {wo:?}"));
    c.check(ms < 15_000.0, || format!("was vor dem Spiel geschah, braucht {ms:.0} ms"));
    Ok(())
}

fn stadt(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let l = land.0;
    let ort = gefechtsstadt(land).ok_or("keine Stadt")?;
    let zahl = if c.quick { 6_000 } else { 20_000 };
    let mut erstes = None;
    for lauf in 0..2 {
        let mut s = spiel(g, &[])?;
        let v = crate::app::mit_werk(&|_, _| {}, |w| vorkampf(land, w, ort, zahl));
        let einschlaege: Vec<([f64; 3], f64)> = v.alle.iter().zip(&v.orte).map(|(e, p)| ([p.x, p.y, p.z], dritte_wurzel(e.ladung))).collect();
        let t0 = plat::time_us();
        s.umkaempft(v);
        let ms = (plat::time_us() - t0) as f64 / 1e3;
        for _ in 0..3 {
            s.tick(&crate::t_jet::NICHTS);
        }
        let b = boden(&mut s);
        let liste = b.umgelegt().0;
        let bytes = b.zerstoerung.ablegen(5);
        if lauf == 1 {
            c.check(erstes == Some((liste, bytes)), || String::from("beim zweiten Mal liegt anderes oder sind die Schäden andere"));
            break;
        }
        // (the picture walks through both lists side by side: in order, and what it finds is what differs)
        let nr = |p: &(u16, bool, u32, u32)| (!p.1, p.0, p.2, p.3);
        c.check(liste.platt.is_sorted_by_key(nr) && liste.gekippt.is_sorted_by_key(|k| (k.0, k.1)), || String::from("die Liste des Umgelegten ist nicht in Ordnung"));
        let teil: Vec<_> = liste.platt.iter().enumerate().filter(|p| p.0 % 7 != 3 && p.0 > 5).map(|p| *p.1).collect();
        for (a, z) in [(&teil, &liste.platt), (&liste.platt, &teil)] {
            let mut anders = Vec::new();
            crate::bild_land::haeuser::zellen::unterschied(a, z, nr, |p| anders.push(*p));
            let soll: Vec<_> = liste.platt.iter().filter(|p| !teil.contains(p)).copied().collect();
            c.check(anders == soll, || format!("{} von {} Unterschieden gefunden", anders.len(), soll.len()));
        }
        // (the bursts by squares of 32 m)
        let mut korb: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        let feld = |v: f64| landstrich::noise::floor_i((v / 32.0) as f32);
        einschlaege.iter().enumerate().for_each(|(n, e)| korb.entry((feld(e.0[0]), feld(e.0[2]))).or_default().push(n));
        // (how near one was, over the cube root of its charge; none in a building counts)
        let nah = |x: f64, y: f64, z: f64| -> f64 {
            let mut best = f64::MAX;
            for q in feld(z) - 1..=feld(z) + 1 {
                for p in feld(x) - 1..=feld(x) + 1 {
                    for e in korb.get(&(p, q)).into_iter().flatten().map(|n| &einschlaege[*n]) {
                        let d = [e.0[0] - x, (e.0[1] - y - 1.0).max(0.0), e.0[2] - z];
                        let d = physics::math::sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) / e.1;
                        if d < best && haus_an(land, e.0[0], e.0[2], 0.0).is_none() {
                            best = d;
                        }
                    }
                }
            }
            best
        };
        // ---- buildings: whoever had one burst inside it is not whole
        let mut getroffen: BTreeMap<(u16, u32), u32> = BTreeMap::new();
        for e in &einschlaege {
            if let Some(h) = haus_an(land, e.0[0], e.0[2], -0.3) {
                *getroffen.entry(h).or_insert(0) += 1;
            }
        }
        let art = |h: &(u16, u32)| { let b = &l.orte[h.0 as usize].bestand; let h = &b.haeuser[h.1 as usize]; (h.art, landstrich::rohbau::Stand::von(h.art, &b.teile(h)[0])) };
        let heil: Vec<_> = getroffen.iter().filter(|h| *h.1 > 1 && art(h.0).1 != Some(landstrich::rohbau::Stand::Sohle) && b.zerstoerung.haus(*h.0).is_none_or(|s| s.klasse == Klasse::Heil)).map(|h| (art(h.0), *h.0, *h.1)).collect();
        let bauten = getroffen.keys().filter(|h| art(h).1.is_some()).count();
        c.note(&format!("{} nach {zahl} Einschlägen ({ms:.0} ms): {} Bauten getroffen, {bauten} davon im Bau, {} Burgen und Ruinen; {} trotz zweier Treffer heil", l.orte[ort].name, getroffen.len(), getroffen.keys().filter(|h| art(h).0 == Hausart::Ruine).count(), heil.len()));
        // (to look at: buildings the war was at before, sites, cranes)
        let wo = |h: &(u16, u32)| { let o = &l.orte[h.0 as usize]; let q = &o.bestand.haeuser[h.1 as usize]; ((o.x + q.x) as i32, (o.z + q.z) as i32) };
        c.note(&format!("anzusehen: schon vorher getroffen {:?}, Baustellen {:?}", l.orte[ort].bestand.gebrannt.iter().take(6).map(|n| wo(&(ort as u16, *n))).collect::<Vec<_>>(), getroffen.keys().filter(|h| art(h).1.is_some() || art(h).0 == Hausart::Kran).take(8).map(|h| (art(h).0, wo(h))).collect::<Vec<_>>()));
        c.check(heil.is_empty(), || format!("{} Bauten sind trotz Treffern im Inneren heil: {:?}", heil.len(), &heil[..heil.len().min(8)]));
        // ---- things: near enough to a burst (umgelegt.rs has it a little farther for each)
        let platt: alloc::collections::BTreeSet<(u16, bool, u32, u32)> = liste.platt.iter().copied().collect();
        let mut dinge: BTreeMap<u8, [u32; 3]> = BTreeMap::new();
        let mut stehen = Vec::new();
        for (o, q) in l.orte.iter().enumerate().filter(|q| q.0 == ort) {
            for (n, d) in q.bestand.dinge.iter().enumerate().filter(|d| zerbricht(d.1.art) && von_ding(q, d.1).is_none()) {
                let (x, z) = ((q.x + d.x) as f64, (q.z + d.z) as f64);
                let e = dinge.entry(d.art as u8).or_default();
                e[0] += 1;
                if nah(x, b.hoehe(x, z), z) < 1.05 {
                    e[1] += 1;
                    if !platt.contains(&(o as u16, false, n as u32, 0)) {
                        e[2] += 1;
                        stehen.push((d.art, x as i32, z as i32));
                    }
                }
            }
        }
        let summe = dinge.values().fold([0u32; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
        let markt = [Dingart::Marktstand, Dingart::Sonnenschirm, Dingart::Gartenmoebel, Dingart::Bank, Dingart::Laterne].map(|a| dinge.get(&(a as u8)).copied().unwrap_or_default());
        let liegen = platt.iter().filter(|p| p.0 as usize == ort && !p.1).count();
        c.note(&format!("{} Dinge, die zerbrechen können, {liegen} liegen (umgefallen {}); {} mit einem Einschlag daneben, {} davon stehen heil; Marktstände, Schirme, Gartenmöbel, Bänke, Laternen (alle, daneben, heil) {markt:?}", summe[0], liste.gekippt.iter().filter(|k| k.0 as usize == ort).count(), summe[1], summe[2]));
        c.check(summe[1] > 50 && summe[2] == 0, || format!("{} von {} Dingen stehen heil neben einem Einschlag: {:?}", summe[2], summe[1], &stehen[..stehen.len().min(10)]));
        // ---- pieces of fences and hedges
        let (mut n, mut heil, mut wo) = ([0u32; 2], 0u32, None);
        let o = &l.orte[ort];
        for (m, z) in o.bestand.zaeune.iter().enumerate().filter(|z| matches!(z.1.art, Zaunart::Latten | Zaunart::Maschen | Zaunart::Bauzaun | Zaunart::Hecke | Zaunart::Weidezaun | Zaunart::Stacheldraht)) {
            for q in 0..z.punkte.len().saturating_sub(1) {
                let je = stuecke(z, q);
                for i in 0..je {
                    let t = (i as f32 + 0.5) / je as f32;
                    let (a, e) = (z.punkte[q], z.punkte[q + 1]);
                    let (x, y) = ((o.x + a.0 + (e.0 - a.0) * t) as f64, (o.z + a.1 + (e.1 - a.1) * t) as f64);
                    n[0] += 1;
                    if nah(x, b.hoehe(x, y), y) < 1.5 {
                        n[1] += 1;
                        if !platt.contains(&(ort as u16, true, m as u32, stueck(q, i))) {
                            heil += 1;
                            wo = Some((z.art, x as i32, y as i32));
                        }
                    }
                }
            }
        }
        c.note(&format!("{} Stücke von Zäunen und Hecken, {} neben einem Einschlag, {heil} davon stehen", n[0], n[1]));
        c.check(heil == 0, || format!("{heil} Stücke von Zäunen und Hecken stehen neben einem Einschlag, zuletzt {wo:?}"));
        // ---- holes: each has a crater that draws its edge, what it threw out
        let (schicht, krater) = b.zerstoerung.boden_bild();
        let mut kk: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        krater.iter().enumerate().filter(|k| k.1.belag != Belag::Bruecke).for_each(|(n, k)| kk.entry((feld(k.ort.x), feld(k.ort.z))).or_default().push(n));
        let (mut loecher, mut ohne) = (0u32, 0u32);
        for (i, k) in schicht.seit(0) {
            let Some(t) = schicht.tafel(i, k) else { continue };
            for (n, _) in t.iter().enumerate().filter(|z| z.1.hoch < -30) {
                let (x, z) = ((i * 64 + n as i32 % 64) as f64, (k * 64 + n as i32 / 64) as f64);
                loecher += 1;
                let da = (feld(z) - 1..=feld(z) + 1).any(|q| (feld(x) - 1..=feld(x) + 1).any(|p| kk.get(&(p, q)).into_iter().flatten().any(|n| { let k = &krater[*n]; let (a, b) = (k.ort.x - x, k.ort.z - z); a * a + b * b < (1.25 * k.r as f64) * (1.25 * k.r as f64) })));
                ohne += u32::from(!da);
            }
        }
        let bruecken = krater.iter().filter(|k| k.belag == Belag::Bruecke).count();
        c.note(&format!("{} Krater behalten, {bruecken} Male auf Brücken; {loecher} m² Löcher, {ohne} m² davon ohne Krater", krater.len()));
        // ---- what the picture is given is what there is (it takes only what somebody said had changed)
        let bild = b.zerstoerung.bild().1;
        let fremd = b.zerstoerung.haeuser().filter(|h| bild.get(&h.0).is_none_or(|s| **s != *h.1)).count();
        let anders = b.zerstoerung.auflage.seit(0).filter(|n| schicht.stand(*n) != b.zerstoerung.auflage.stand(*n) || schicht.tafel(n.0, n.1) != b.zerstoerung.auflage.tafel(n.0, n.1)).count();
        c.check(fremd == 0 && anders == 0, || format!("das Bild kennt {fremd} Häuser und {anders} Tafeln der Schicht anders, als sie sind"));
        c.note(&format!("anzusehen: Male auf Brücken {:?}, Kräne {:?}", krater.iter().filter(|k| k.belag == Belag::Bruecke).take(6).map(|k| (k.ort.x as i32, k.ort.z as i32)).collect::<Vec<_>>(), {
            let o = &l.orte[ort];
            o.bestand.dinge.iter().filter(|d| d.art == Dingart::Baukran).take(6).map(|d| ((o.x + d.x) as i32, (o.z + d.z) as i32)).collect::<Vec<_>>()
        }));
        // ---- a crane lies flat: across its jib, not with that up in the sky
        let kraene: Vec<f64> = b.umgelegt().0.gekippt.iter().filter_map(|k| { let d = &l.orte[k.0 as usize].bestand.dinge[k.1 as usize]; (d.art == Dingart::Baukran).then(|| (k.2[0] * d.hin.0 as f64 + k.2[1] * d.hin.1 as f64).abs()) }).collect();
        c.note(&format!("{} gefallene Kräne", kraene.len()));
        c.check(kraene.iter().all(|s| *s < 0.05), || format!("{} Kräne liegen mit dem Ausleger in der Luft", kraene.iter().filter(|s| **s >= 0.05).count()));
        c.check(loecher > 1000 && ohne * 500 <= loecher, || format!("{ohne} von {loecher} m² Löchern haben keinen Krater mehr: ihr Rand, ihr Auswurf fehlt im Bild"));
        erstes = Some((liste, bytes));
    }
    Ok(())
}
