// t_feuerauftrag -- (the region) game2 --test landstrich --teil feuerauftrag (all of it), or one part of it: --teil NAME
//
//   stellungen   for the towns of a land: is there a field for a battery, does a road lead to it, how long looking for it takes; heaps of rubble on a street
//                make the crews take another one
//   vorfahren    guns drive forward to their fields, fire, change their place: nobody gets stuck, the shells come down in the area; how much a tick costs
//   raffer       weeks of fire at once: 3 000 bursts twice, to the last byte; 20 000 in less than a minute; nothing hangs in the air, what fell lies there
//   anfordern    the player's request on the map: who takes it over, why not, what he is told
//   startplatz   where one begins in the battle for a town, untouched, after days and after weeks: free, on the ground, as far off as it should be, one sees
//                the town from there; the same place twice
//   stadtgefecht both sides fire at a town for some minutes; the same twice to the last bit; what a tick costs; planes let their bombs fall

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::feuerauftrag::{belag, gefechtsstadt, haelften, vorkampf, Menge, Netz, Tut};
use game2_core::flugplatz::Land;
use game2_core::munster::Gelaende;
use game2_core::spiel::Eingabe;
use game2_core::startplatz::{anteil, Startplatz, NEBEN_DEM_ZIEL, VOR_DEN_HAEUSERN, ZWISCHEN_HAEUSERN};
use game2_core::uhren::{self, Uhr};
use landstrich::orte::OrtArt;
use physics::math::sqrt;
use physics::Vec3;

use crate::t_land_boden::{boden, spiel, stueck};
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, teil: Option<&str>) {
    let Some(land) = g.land else { return };
    let mut teil = |n: &str, f: &mut dyn FnMut(&mut Ctx) -> Result<(), String>| {
        if stueck(teil, "feuerauftrag", n) {
            let t0 = plat::time_us();
            if let Err(e) = f(c) {
                c.check(false, || format!("{n}: {e}"));
            }
            c.note(&format!("({n}: {:.1} s)", (plat::time_us() - t0) as f64 / 1e6));
        }
    };
    teil("stellungen", &mut |c| stellungen(c, g, land));
    teil("vorfahren", &mut |c| vorfahren(c, g, land));
    teil("raffer", &mut |c| raffer(c, land));
    teil("anfordern", &mut |c| anfordern(c, g, land));
    teil("startplatz", &mut |c| startplaetze(c, g, land));
    teil("stadtgefecht", &mut |c| stadtgefecht(c, g, land));
}

fn weit(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (x, z) = (a[0] - b[0], a[1] - b[1]);
    sqrt(x * x + z * z)
}

/// towns of a land, the largest first
fn staedte(land: Land) -> Vec<usize> {
    let mut v: Vec<usize> = land.0.orte.iter().enumerate().filter(|(_, o)| matches!(o.art, OrtArt::Stadt | OrtArt::Grossstadt)).map(|o| o.0).collect();
    v.sort_by_key(|n| core::cmp::Reverse(land.0.orte[*n].bestand.haeuser.len()));
    v
}

fn stellungen(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let (mut da, mut zahl) = (0, 0);
    let mut laengste = 0.0f64;
    for n in staedte(land) {
        let o = &land.0.orte[n];
        let ziel = [o.x as f64, o.z as f64];
        for her in [[-1.0, 0.0], [1.0, 0.0]] {
            let mut a = game2_core::feuerauftrag::Artillerie::default();
            let t0 = plat::time_us();
            let nr = a.befehlen(g, 0, ziel, 0.6 * o.gebaut() as f64, 100, 4, her, false);
            let ms = (plat::time_us() - t0) as f64 / 1000.0;
            laengste = laengste.max(ms);
            zahl += 1;
            let Some(nr) = nr else {
                c.note(&format!("{} ({:?}, x {:.0}, z {:.0}): kein Platz im {}", o.name, o.art, o.x, o.z, if her[0] < 0.0 { "Westen" } else { "Osten" }));
                continue;
            };
            let t0 = plat::time_us();
            let k = a.anmarsch(land, nr, 4);
            let ms2 = (plat::time_us() - t0) as f64 / 1000.0;
            let r = a.raum(nr).ok_or("kein Raum")?;
            da += usize::from(k.len() == 4);
            if zahl < 12 || k.len() < 4 {
                c.note(&format!("{} ({} Häuser): {} Plätze {:.0} m vor der Mitte in {ms:.0} ms, Anmarsch {} Geschütze in {ms2:.0} ms, von {:.0?}; Straßen {}", o.name, o.bestand.haeuser.len(), r.plaetze.len(), weit(r.mitte, ziel), k.len(), k.last().map(|k| k.0), a.netz_von(ziel).map_or(0, |n| n.strassen.zahl())));
            }
        }
    }
    c.note(&format!("{da} von {zahl} Seiten der Städte haben Platz für vier Geschütze und eine Straße dorthin; längste Suche {laengste:.0} ms"));
    c.check(da * 100 >= zahl * 97, || format!("nur an {da} von {zahl} Stadtseiten kommen Geschütze in Stellung"));
    // ---- rubble on the way: another street
    let n = gefechtsstadt(land).ok_or("keine Stadt")?;
    let o = &land.0.orte[n];
    let mut netz = Netz::neu(land, [o.x as f64, o.z as f64], 3000.0);
    let r = 0.55 * o.gebaut() as f64;
    let (a, b) = ([o.x as f64 - r, o.z as f64], [o.x as f64 + r, o.z as f64]);
    let kette = |n: &Netz| -> Vec<(usize, bool)> { let (p, q) = (n.strassen.naechste(a), n.strassen.naechste(b)); p.zip(q).map_or(Vec::new(), |(p, q)| n.strassen.kette((p.0, p.1), (q.0, q.1), &[])) };
    let vorher = kette(&netz);
    if vorher.len() < 5 {
        return Err(format!("quer durch {} führt kein Weg", o.name));
    }
    // (a heap across the middle street of that way)
    let mitte = vorher[vorher.len() / 2].0;
    let k = &land.0.wege.kanten[netz.nummer[mitte] as usize];
    let p = k.ort(0.5 * k.lang(), 0.0);
    let (px, pz) = ((p.0 + k.um.0) as i32, (p.1 + k.um.1) as i32);
    let mut auf = game2_core::zerstoerung::auflage::Auflage::default();
    for x in -8..=8 {
        for z in -8..=8 {
            auf.setzen(px + x, pz + z, game2_core::zerstoerung::auflage::Zelle { hoch: 160, schutt: 16, art: game2_core::zerstoerung::auflage::Schuttart::Ziegel });
        }
    }
    netz.belegen(land, &auf, usize::MAX);
    let nachher = kette(&netz);
    c.note(&format!("durch {}: {} Straßen, die mittlere mit Schutt kostet {:.0} m mehr; danach {} Straßen", o.name, vorher.len(), belag(&auf, k), nachher.len()));
    c.check(!nachher.is_empty() && nachher.iter().all(|s| s.0 != mitte), || String::from("der Weg führt noch über den Schutthaufen"));
    Ok(())
}

/// the player asks for fire on the map
fn anfordern(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let o = &land.0.orte[gefechtsstadt(land).ok_or("keine Stadt")?];
    let m = [o.x as f64, o.z as f64];
    // ---- a side without a gun
    let mut s = spiel(g, &[(Art::Leopard, 40.0, 560.0, 0.0)])?;
    s.aussteigen();
    let r = s.feuer_anfordern(m, Menge::Wenig);
    c.check(r == Err("Ihre Seite hat hier keine Geschütze."), || format!("ohne Geschütze: {r:?}"));
    // ---- two of blue, one of red
    let mut s = spiel(g, &[(Art::Leopard, 40.0, 560.0, 0.0), (Art::Pzh2000, 56.0, 560.0, 0.0), (Art::Caesar, 70.0, 560.0, 0.0), (Art::MstaS, 84.0, 560.0, 0.0)])?;
    s.aussteigen();
    if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(3)) {
        p.seite = 1;
    }
    let hier = s.fokus();
    let vorher = crate::t_land_boden::summe(&s);
    for (ziel, warum) in [([0.0, 0.0], "Dorthin wird nicht geschossen: Übungsplatz oder Rand des Landstrichs."), ([landstrich::X1 as f64 - 300.0, 0.0], "Dorthin wird nicht geschossen: Übungsplatz oder Rand des Landstrichs.")] {
        let r = s.feuer_anfordern(ziel, Menge::Viel);
        c.check(r == Err(warum), || format!("{ziel:?}: {r:?}"));
    }
    c.check(vorher == crate::t_land_boden::summe(&s), || String::from("eine Absage hat etwas bewegt"));
    let _ = hier;
    let mut worte: Vec<String> = Vec::new();
    let r = s.feuer_anfordern(m, Menge::Wenig);
    c.check(r == Ok(2), || format!("zwei Geschütze sollen es übernehmen: {r:?}"));
    let r = s.feuer_anfordern(m, Menge::Wenig);
    c.check(r == Err("Alle Geschütze haben schon einen Auftrag."), || format!("noch einmal: {r:?}"));
    let (mut n, mut gesehen, mut drin, mut dauer) = (0u32, 0u32, 0u32, 0u32);
    for k in 0..60 * 60 * 15 {
        s.tick(&NICHTS);
        if let Some(t) = s.meldung.as_ref().map(|t| t.text.clone()).filter(|t| t.starts_with("Artillerie") && !worte.contains(t)) {
            worte.push(t);
        }
        let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
        for v in gf.vorfaelle.iter().filter(|v| v.nr > gesehen && v.was == game2_core::gefecht::Was::Sprengung) {
            n += 1;
            drin += u32::from(weit([v.ort.x, v.ort.z], m) < Menge::Wenig.masse().0 + 60.0);
        }
        gesehen = gf.vorfaelle.last().map_or(gesehen, |v| v.nr);
        dauer = k;
        if gf.feuer.auftraege.is_empty() {
            break;
        }
    }
    let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    c.note(&format!("Feuer auf {}: {n} Einschläge, {drin} davon im Gebiet, fertig nach {:.0} s; gesagt: {worte:?}", o.name, dauer as f64 / 60.0));
    c.check(n == Menge::Wenig.masse().1 && drin + 1 >= n, || format!("{n} Einschläge, {drin} im Gebiet"));
    c.check(gf.feuer.ruht() && gf.feuer.auftraege.is_empty(), || String::from("der Auftrag endet nicht"));
    c.check(worte == ["Artillerie: Wir fahren vor.", "Artillerie: Erste Salve ist unterwegs.", "Artillerie: Auftrag ausgeführt."], || format!("gesagt wurde {worte:?}"));
    // ---- they are free again; the one that is near enough fires from where it stands
    let r = s.feuer_anfordern(m, Menge::Viel);
    c.check(r.is_ok_and(|n| n >= 1), || format!("ein zweites Mal: {r:?}"));
    Ok(())
}

/// where one begins in the battle for a town
fn startplaetze(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let ort = gefechtsstadt(land).ok_or("keine Stadt")?;
    let o = &land.0.orte[ort];
    let m = [o.x as f64, o.z as f64];
    let gebiete = haelften(land, ort).ok_or("keine Hälften")?;
    let himmel = &crate::luft::HIMMEL[0];
    let sonne = crate::luft::sonnenseite(himmel.2, himmel.3);
    for &(wort, _, _, einschlaege) in &crate::militaer::STADT {
        let vorher = (einschlaege > 0).then(|| crate::app::mit_werk(&|_, _| {}, |w| vorkampf(land, w, ort, einschlaege)));
        let mut s = spiel(g, &[(Art::Leopard, 40.0, 560.0, 0.0)])?;
        s.aussteigen();
        if let Some(v) = vorher {
            s.umkaempft(v);
        }
        let gefallene: Vec<[f64; 5]> = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).map_or(Vec::new(), |b| b.gefallen.iter().map(|f| [f.stamm.x as f64, f.stamm.z as f64, f.hin[0], f.hin[1], f.stamm.hoch as f64]).collect());
        let geschuetze = crate::app::mit_werk(&|_, _| {}, |w| s.stadtgefecht(ort, Startplatz::Geschuetze, sonne, w, &|_| true))?;
        for &(name, _, _, platz) in &crate::militaer::START {
            let t0 = plat::time_us();
            let da = crate::app::mit_werk(&|_, _| {}, |w| s.gefechtsanfang(ort, platz, sonne, w));
            let ms = (plat::time_us() - t0) as f64 / 1000.0;
            // (on one hand the same as on many)
            if platz != Startplatz::Geschuetze && einschlaege == 3000 {
                let werk = landstrich::Werk { uhr: &|| 0, melde: &|_, _| {}, viele: &|n, f| (0..n).for_each(f), kisten: &|k| k.into_iter().for_each(|f| f()) };
                c.check(s.gefechtsanfang(ort, platz, sonne, &werk) == da, || format!("{wort}/{name}: ein anderer Platz mit nur einem Kern"));
            }
            let Some((von, blick)) = da.or_else(|| (platz == Startplatz::Geschuetze).then_some(geschuetze)) else {
                c.check(false, || format!("{wort}/{name}: kein Startplatz"));
                continue;
            };
            crate::militaer::hinstellen(&mut s, von, blick);
            for _ in 0..180 {
                s.tick(&NICHTS);
            }
            let p = s.figur.position;
            let b = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).ok_or("kein Boden")?;
            let (hier, gilt) = ([p.x, p.z], [von.x, von.z]);
            let hoch = p.y - b.hoehe(p.x, p.z);
            let haus = o.bestand.haeuser.iter().map(|h| weit([(o.x + h.x) as f64, (o.z + h.z) as f64], gilt) - h.r as f64).fold(f64::MAX, f64::min);
            let ziel = s.zielstellen(&gebiete.map(|h| h.0)).iter().map(|q| weit(*q, gilt)).fold(f64::MAX, f64::min);
            let sicht = anteil(land, Some(b), ort, von, blick);
            let (haeuser, kaputt) = (100.0 * sicht.haeuser(), 100.0 * sicht.kaputt());
            // (how far the next fallen tree's crown is)
            let liegt = gefallene.iter().map(|f| { let q = [gilt[0] - f[0], gilt[1] - f[1]]; let t = (q[0] * f[2] + q[1] * f[3]).clamp(0.0, f[4]); weit([f[2] * t, f[3] * t], q) - 0.24 * f[4] }).fold(f64::MAX, f64::min);
            let stelle = land.0.wege.an(von.x as f32, von.z as f32).map(|w| w.was);
            c.note(&format!("{wort}/{name}: {:.0}, {:.0} in {ms:.0} ms; Mitte {:.0} m, erstes Haus {haus:.0} m, nächste Zielstelle {ziel:.0} m; Häuser {haeuser:.1} % des Bildes, beschädigte {kaputt:.1} %, davon Ruinen {:.1} %; {stelle:?}; Schutt {:.2} m, nach 3 s {:.2} m weiter, {hoch:.2} m über dem Boden", von.x, von.z, weit(gilt, m), 100.0 * sicht.ruinen, b.zerstoerung.auflage.an(von.x, von.z), weit(hier, gilt)));
            c.check(weit(hier, gilt) < 0.5 && hoch.abs() < 0.35, || format!("{wort}/{name}: nach 3 s {:.2} m weiter, {hoch:.2} m über dem Boden", weit(hier, gilt)));
            c.check(land.0.dach(von.x as f32, von.z as f32) == 0.0 && g.wasser(von.x, von.z) <= 0.0, || format!("{wort}/{name}: in einem Haus oder im Wasser"));
            match platz {
                Startplatz::Rand => {
                    // (before the first houses on a field, or on the last street with the town ahead)
                    if stelle == Some(landstrich::wege::Streifen::Gehweg) {
                        let d = [blick.x - von.x, blick.z - von.z];
                        let voraus = o.bestand.haeuser.iter().filter(|h| ((o.x + h.x) as f64 - von.x) * d[0] + ((o.z + h.z) as f64 - von.z) * d[1] > 0.0).count();
                        c.note(&format!("{wort}/{name}: {voraus} von {} Häusern voraus", o.bestand.haeuser.len()));
                        c.check(voraus * 100 > o.bestand.haeuser.len() * 85, || format!("{wort}/{name}: nur {voraus} von {} Häusern voraus", o.bestand.haeuser.len()));
                        c.check(ziel >= NEBEN_DEM_ZIEL && b.zerstoerung.auflage.an(von.x, von.z).abs() < 0.16, || format!("{wort}/{name}: {ziel:.0} m neben der nächsten Zielstelle, oder im Schutt"));
                        c.check(liegt > 1.5, || format!("{wort}/{name}: unter einem gefallenen Baum"));
                    } else {
                        c.check((VOR_DEN_HAEUSERN[0]..=VOR_DEN_HAEUSERN[1]).contains(&haus), || format!("{wort}/{name}: {haus:.0} m vor dem ersten Haus"));
                        c.check(gebiete.iter().all(|h| weit(h.0, gilt) > h.1 + 100.0), || format!("{wort}/{name}: im beschossenen Gebiet"));
                        c.check(stelle.is_none() && land.0.netz.nah(von.x as f32, von.z as f32, 0.0) > 6.0, || format!("{wort}/{name}: auf einem Weg"));
                        c.check(sicht.frei, || format!("{wort}/{name}: auf den ersten Metern steht etwas im Weg"));
                        c.check(liegt > 4.0, || format!("{wort}/{name}: unter einem gefallenen Baum"));
                        let frucht = land.0.fluren.feld(von.x as f32, von.z as f32).map(|f| f.frucht);
                        c.check(frucht.is_none_or(|f| !game2_core::startplatz::hoch(f)), || format!("{wort}/{name}: steht in {frucht:?}"));
                    }
                    // (burnt out or fallen houses in the first glance, not only broken panes)
                    c.check(wort == "heil" || stelle.is_none() || sicht.ruinen >= 0.05, || format!("{wort}/{name}: Ruinen füllen nur {:.1} % des Bildes", 100.0 * sicht.ruinen));
                    let genug = if stelle.is_some() { [20.0, 12.0] } else { [5.0, 3.0] };
                    c.check(haeuser >= genug[0] && (wort == "heil" || kaputt >= genug[1]), || format!("{wort}/{name}: Häuser füllen {haeuser:.1} % des Bildes, beschädigte {kaputt:.1} %"));
                }
                Startplatz::Mitte => {
                    c.check(stelle == Some(landstrich::wege::Streifen::Gehweg), || format!("{wort}/{name}: steht auf {stelle:?}"));
                    c.check(ziel >= NEBEN_DEM_ZIEL && weit(gilt, m) < 500.0, || format!("{wort}/{name}: {ziel:.0} m neben der nächsten Zielstelle, {:.0} m von der Mitte", weit(gilt, m)));
                    c.check(liegt > 1.5, || format!("{wort}/{name}: unter einem gefallenen Baum"));
                    c.check(haus < ZWISCHEN_HAEUSERN, || format!("{wort}/{name}: das nächste Haus {haus:.0} m weg"));
                    c.check(b.zerstoerung.auflage.an(von.x, von.z).abs() < 0.16, || format!("{wort}/{name}: im Schutt"));
                    c.check(haeuser >= 12.0 && (wort == "heil" || kaputt >= 5.0), || format!("{wort}/{name}: Häuser füllen {haeuser:.1} % des Bildes, beschädigte {kaputt:.1} %"));
                }
                Startplatz::Geschuetze => {
                    c.check(weit(gilt, m) > 1500.0, || format!("{wort}/{name}: {:.0} m vor der Stadt", weit(gilt, m)));
                }
            }
        }
    }
    Ok(())
}

/// both sides fire at a town
fn stadtgefecht(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use game2_core::gefecht::Was;
    let ort = gefechtsstadt(land).ok_or("keine Stadt")?;
    let o = &land.0.orte[ort];
    let m = [o.x as f64, o.z as f64];
    let minuten: u32 = crate::arg("--minuten").and_then(|s| s.parse().ok()).unwrap_or(if c.quick { 6 } else { 14 });
    let einschlaege: u32 = crate::arg("--vorher").and_then(|s| s.parse().ok()).unwrap_or(400);
    let mut summen: Vec<u64> = Vec::new();
    // (every run does the same to the last bit: of each tick the fastest counts, the rest is what else the computer did)
    let laeufe: usize = crate::arg("--laeufe").and_then(|s| s.parse().ok()).unwrap_or(2);
    let mut takt: Vec<u32> = Vec::new();
    // (`--uhren`: what the ticks are made of)
    let messen = crate::flag("--uhren");
    let mut lang: BTreeMap<usize, (u32, String)> = BTreeMap::new();
    for mal in 0..laeufe {
        let mut s = spiel(g, &[(Art::Leopard, 40.0, 560.0, 0.0)])?;
        s.aussteigen();
        let t0 = plat::time_us();
        let v = crate::app::mit_werk(&|_, _| {}, |w| game2_core::feuerauftrag::vorkampf(land, w, ort, einschlaege));
        let t1 = plat::time_us();
        let getroffen = s.umkaempft(v);
        let t2 = plat::time_us();
        let (von, blick) = crate::app::mit_werk(&|_, _| {}, |w| s.stadtgefecht(ort, Startplatz::Geschuetze, [0.0; 2], w, &|_| true))?;
        let t3 = plat::time_us();
        s.figur = physics::CharacterState::new(von);
        s.kamera_setzen();
        let (mut n, mut gesehen, mut drin) = ([0u32; 2], 0u32, 0u32);
        let (mut bomben, mut alle, mut erster) = (0u32, 0u32, u32::MAX);
        // (each gun's number of places so far, since when; the longest it was on its way to the next one)
        let mut an: Vec<(u32, u32)> = Vec::new();
        let mut unterwegs = 0;
        let mut geschosse = 0;
        if messen {
            uhren::null();
            uhren::stellen(Some(|| plat::time_us() as u64 * 1000));
            if let Some(b) = s.karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
                b.messen = Some(|| plat::time_us() as u64);
            }
        }
        let mut schaden = [0u64; 5];
        for k in 0..minuten * 3600 {
            // (what an hour leaves behind)
            if mal == 0 && minuten >= 30 && k % (15 * 3600) == 0 {
                let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
                let b = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).ok_or("kein Boden")?;
                let bisher = &takt[takt.len().saturating_sub(15 * 3600)..];
                c.note(&format!("{} min: der Prozess {:.0} MB privat; {alle} Einschläge, {} Häuser beschädigt, Brände {}, {} Vorfälle, {} Körper; Takt {:.2} ms im Mittel", k / 3600, crate::ledger::prozess().1 as f64 / 1e6, b.zerstoerung.haeuser().count(), b.zerstoerung.haeuser().filter(|h| h.1.brand.is_some()).count(), gf.vorfaelle.len(), s.sim.stats().bodies, bisher.iter().map(|t| *t as f64).sum::<f64>() / bisher.len().max(1) as f64 / 1000.0));
            }
            let vorher: Vec<u64> = if messen { Uhr::ALLE.iter().map(|u| uhren::lesen(*u).0).collect() } else { Vec::new() };
            let t0 = plat::time_us();
            s.tick(&NICHTS);
            let us = (plat::time_us() - t0) as u32;
            let t = k as usize;
            if mal == 0 {
                takt.push(us);
            } else {
                takt[t] = takt[t].min(us);
            }
            if messen {
                let b = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).ok_or("kein Boden")?;
                for (a, b) in schaden.iter_mut().zip(b.schaden_us) {
                    *a += b;
                }
                if us <= 2500 {
                    lang.remove(&t);
                } else if mal == 0 || lang.get(&t).is_some_and(|q| q.0 > us) {
                    let mut v: Vec<(u64, &str)> = Uhr::ALLE.iter().zip(&vorher).map(|(u, a)| ((uhren::lesen(*u).0 - a) / 1000, u.text().1)).filter(|q| q.0 > 300).collect();
                    v.sort_by_key(|q| core::cmp::Reverse(q.0));
                    lang.insert(t, (us, format!("{:?}; Schaden {:?}; Boden {:?}; {} Kacheln Last", v.iter().skip(1).take(4).collect::<Vec<_>>(), b.schaden_us, b.zeiten, b.zerstoerung.verlauf.last)));
                }
            }
            let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
            an.resize(gf.feuer.dienst.len(), (0, 0));
            for (a, d) in an.iter_mut().zip(&gf.feuer.dienst) {
                if a.0 != d.angekommen || matches!(d.tun, Tut::Richtet | Tut::Feuert | Tut::Laedt) {
                    *a = (d.angekommen, k);
                }
                unterwegs = unterwegs.max(k - a.1);
            }
            geschosse = geschosse.max(gf.geschosse.len());
            for v in gf.vorfaelle.iter().filter(|v| v.nr > gesehen && v.was == Was::Sprengung) {
                alle += 1;
                erster = erster.min(k);
                bomben += u32::from(v.ladung > 40.0);
                drin += u32::from(weit([v.ort.x, v.ort.z], m) < o.gebaut() as f64 + 80.0);
            }
            gesehen = gf.vorfaelle.last().map_or(gesehen, |v| v.nr);
            if crate::flag("--spur") && mal == 0 && k % 1800 == 0 {
                let z: Vec<String> = gf.feuer.dienst.iter().map(|d| { let o = gf.panzer[d.wer].lage(&s.sim).pos; format!("{:?} {:?} {:.0},{:.0} v{:.1} {}/{} g{} k{} h{}", gf.panzer[d.wer].bau.art, d.tun, o.x, o.z, gf.panzer[d.wer].tempo(&s.sim), d.am, d.weg.len(), gf.panzer[d.wer].granaten(), d.klemmte, d.geholfen) }).collect();
                let f: Vec<String> = gf.feuer.bomber.iter().map(|b| { let l = gf.panzer[b.flug.panzer].lage(&s.sim).pos; format!("{:?} {:.0},{:.0} y{:.0} {}. Überflug, {} Bomben", gf.panzer[b.flug.panzer].bau.art, l.x, l.z, l.y, b.ueberfluege, b.gefallen) }).collect();
                crate::out(&format!("  {:>4} s: {} || {}\n", k / 60, z.join(" | "), f.join(" | ")));
            }
        }
        let stadt = s.karte.as_mut().and_then(|k| k.land_boden.as_mut()).map_or(0, |b| landstrich::ablage::summe(&b.zerstoerung.ablegen(7)));
        if messen {
            uhren::stellen(None);
            let n = f64::from(minuten * 3600);
            let mut v: Vec<(f64, &str)> = Uhr::ALLE.iter().map(|u| (uhren::lesen(*u).0 as f64 / 1e6 / n, u.text().1)).filter(|q| q.0 > 0.01).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            c.note(&format!("je Takt (ms): {}", v.iter().map(|q| format!("{} {:.3}", q.1, q.0)).collect::<Vec<_>>().join("; ")));
            c.note(&format!("davon Schaden: Regeln {:.3}, Häuser {:.3}, Boden {:.3}", schaden[0] as f64 / 1e3 / n, schaden[1] as f64 / 1e3 / n, schaden[2] as f64 / 1e3 / n));
        }
        summen.push(crate::t_land_boden::summe(&s) ^ stadt.rotate_left(17));
        let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
        let d = &gf.feuer.dienst;
        for a in &gf.feuer.auftraege {
            n[usize::from(a.seite.min(1))] += a.gefeuert;
        }
        if mal == 0 {
            c.note(&format!("{}: {einschlaege} Einschläge vorher ({getroffen} Häuser) in {:.1} s, gesetzt in {:.1} s, das Gefecht aufgestellt in {:.0} ms", o.name, (t1 - t0) as f64 / 1e6, (t2 - t1) as f64 / 1e6, (t3 - t2) as f64 / 1e3));
            c.note(&format!("{minuten} Minuten: Schüsse blau {}, rot {}, davon Bomben {bomben}; {drin} von {alle} Einschlägen in der Stadt; zugleich in der Luft {geschosse}; {} Fahrzeuge; in Stellung {:?}, festgefahren {}, geholfen {}, höchstens {} s unterwegs; der erste Einschlag nach {} s", n[0], n[1], gf.panzer.len(), d.iter().map(|d| d.angekommen).collect::<Vec<_>>(), d.iter().map(|d| d.klemmte).sum::<u32>(), d.iter().map(|d| d.geholfen).sum::<u32>(), unterwegs / 60, erster / 60));
            c.check(erster < 90 * 60, || format!("der erste Einschlag erst nach {} s", erster / 60));
            c.check(unterwegs < 11 * 3600, || format!("ein Geschütz ist {} s unterwegs", unterwegs / 60));
            c.check(n[0] > 10 && n[1] > 10, || format!("nicht beide Seiten schießen: {n:?}"));
            c.check(drin * 100 >= alle * 95, || format!("nur {drin} von {alle} Einschlägen in der Stadt"));
            c.check(bomben >= 4 || minuten < 5, || format!("die Flugzeuge warfen {bomben} Bomben"));
            c.check(d.iter().all(|d| d.angekommen > 0 || d.tun == Tut::Feuert || d.tun == Tut::Richtet), || String::from("nicht jedes Geschütz kam in Stellung"));
            c.check(weit([von.x, von.z], m) > 1500.0 && (blick.x - von.x) * (m[0] - von.x) + (blick.z - von.z) * (m[1] - von.z) > 0.6 * weit([von.x, von.z], m) * weit([von.x, von.z], [blick.x, blick.z]), || format!("von {von:?} nach {blick:?}"));
        }
    }
    // (the first second: the ground about the place is made)
    let mut t: Vec<u32> = takt.iter().skip(60).copied().collect();
    t.sort_unstable();
    let q = |p: usize| t[(t.len() - 1) * p / 1000] as f64 / 1000.0;
    c.note(&format!("je Takt der schnellste von {laeufe}: {:.2} ms im Mittel, {:.2} (99 %), {:.2} (99,9 %), {:.1} der längste; {} von {} über 2,5 ms", t.iter().map(|t| *t as f64).sum::<f64>() / t.len() as f64 / 1000.0, q(990), q(999), q(1000), t.iter().filter(|t| **t > 2500).count(), t.len()));
    let mut lang: Vec<(usize, (u32, String))> = lang.into_iter().filter(|q| q.0 >= 60).collect();
    lang.sort_by_key(|q| core::cmp::Reverse(q.1.0));
    for (k, (us, was)) in lang.iter().take(16) {
        c.note(&format!("{:.1} ms bei {:.1} s: {was}", *us as f64 / 1000.0, *k as f64 / 60.0));
    }
    c.check(summen.windows(2).all(|w| w[0] == w[1]), || format!("zweimal dasselbe Gefecht, zweierlei Ausgang: {summen:x?}"));
    Ok(())
}

/// weeks of fire without a picture
fn raffer(c: &mut Ctx, land: Land) -> Result<(), String> {
    use game2_core::zerstoerung::{raffer::raffen, schutt, tragwerk, Klasse, Zerstoerung};
    let n = gefechtsstadt(land).ok_or("keine Stadt")?;
    let o = &land.0.orte[n];
    let rechnen = |zahl: u32| {
        let v = game2_core::feuerauftrag::beschuss(land, n, zahl);
        let t0 = plat::time_us();
        let r = crate::app::mit_werk(&|_, _| {}, |w| raffen(land, w, &v));
        (v, r.0, r.1, (plat::time_us() - t0) as f64 / 1e6)
    };
    let klassen = |z: &Zerstoerung| z.haeuser().fold([0u32; 5], |mut k, (_, s)| { k[s.klasse as usize] += 1; k });
    let liegt = |z: &Zerstoerung| -> f64 {
        let s = game2_core::zerstoerung::auflage::SEITE as i32;
        z.auflage.seit(0).map(|(i, k)| (0..s * s).map(|n| z.auflage.zelle(i * s + n % s, k * s + n / s).hoch as f64 * 0.01).sum::<f64>()).sum()
    };
    let klein = if c.quick { 400 } else { 3000 };
    let (_, mut a, wo, t) = rechnen(klein);
    let (_, mut b, wo2, _) = rechnen(klein);
    let (x, y) = (a.ablegen(7), b.ablegen(7));
    c.check(x == y && wo == wo2, || String::from("zweimal dieselben Wochen, zweierlei Stadt"));
    c.note(&format!("{} ({} Häuser): {klein} Einschläge in {t:.1} s; Häuser heil, mit Löchern, ohne Dach, ausgebrannt, Stumpf: {:?}; {:.0} kB", o.name, o.bestand.haeuser.len(), klassen(&a), x.len() as f64 / 1000.0));
    drop((a, b, x, y));
    let mut stufen = alloc::vec![if c.quick { 1500 } else { 20_000 }];
    if crate::flag("--stufen") {
        stufen = alloc::vec![200, 2000, 20_000];
    }
    for zahl in stufen {
        let (v, mut z, wo, t) = rechnen(zahl);
        let k = klassen(&z);
        let haengt: usize = z.haeuser().filter(|(_, s)| !s.stand.is_empty()).map(|(n, s)| tragwerk::haengt(land, n, s)).sum();
        let (fiel, da) = (z.gefallen * schutt::LOCKER as f64, liegt(&z));
        let bytes = z.ablegen(7).len();
        c.note(&format!("{zahl} Einschläge in {t:.1} s; Häuser {k:?}; {:.0} m³ gefallen, lose {fiel:.0}, es liegen {da:.0}; {:.1} MB; {haengt} Kacheln hängen", z.gefallen, bytes as f64 / 1e6));
        c.check(haengt == 0, || format!("{haengt} Kacheln hängen in der Luft"));
        c.check((da / fiel - 1.0).abs() < 0.03, || format!("lose {fiel:.0} m³ fielen, es liegen {da:.0}"));
        c.check(z.ruht(), || String::from("es ist noch keine Ruhe"));
        c.check(t < 60.0 * zahl as f64 / 20_000.0 + 10.0, || format!("{zahl} Einschläge brauchen {t:.0} s"));
        c.check(wo.len() == v.len() && wo.iter().zip(&v).filter(|(p, e)| weit([p.x, p.z], e.ort) > 70.0).count() * 50 < v.len(), || String::from("die Granaten gehen nicht dort los, wohin sie fliegen"));
        c.check(k[Klasse::Stumpf as usize] > 0 && k[Klasse::Loecher as usize] > k[Klasse::Stumpf as usize] / 4, || format!("so sieht keine beschossene Stadt aus: {k:?}"));
    }
    Ok(())
}

/// what a drive to the field, a salvo, a change showed
fn vorfahren(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let alle = staedte(land);
    let wieviel = if c.quick { 2 } else { 6 };
    let (mut takte, mut geholfen, mut klemmte, mut an, mut vergebens) = (0u32, 0, 0, 0, 0);
    let (mut drin, mut fiel) = (0u32, 0u32);
    let kreis = [Art::Pzh2000, Art::Caesar, Art::As90, Art::M109A7, Art::Bohdana, Art::MstaS];
    let nur: Option<usize> = crate::arg("--stadt").and_then(|s| s.parse().ok());
    for (m, &n) in alle.iter().enumerate().filter(|(m, _)| nur.is_none_or(|n| n == *m)).take(wieviel) {
        let o = &land.0.orte[n];
        let ziel = [o.x as f64, o.z as f64];
        let halb = 0.6 * o.gebaut() as f64;
        let her = if m % 2 == 0 { [-1.0, 0.0] } else { [1.0, 0.0] };
        let arten: Vec<Art> = (0..5).map(|k| kreis[(k + m) % 6]).collect();
        let stehen: Vec<(Art, f64, f64, f64)> = arten.iter().enumerate().map(|(k, a)| (*a, 40.0 + 12.0 * k as f64, 560.0, 0.0)).collect();
        let mut s = spiel(g, &stehen)?;
        s.aussteigen();
        let gf = s.gefecht.as_mut().ok_or("kein Gefecht")?;
        let Some(nr) = gf.feuer.befehlen(g, 0, ziel, halb, game2_core::feuerauftrag::DAUER, 5, her, false) else {
            c.note(&format!("{}: kein Platz", o.name));
            continue;
        };
        let zahl = s.vorfahren(land, nr, &[0, 1, 2, 3, 4]);
        c.check(zahl == 5, || format!("{}: nur {zahl} Geschütze fahren los", o.name));
        let bis = 60 * 60 * if c.quick { 6 } else { 12 };
        let mut gesehen = 0u32;
        let mut t = Vec::with_capacity(bis as usize);
        let mut erster = 0;
        // (the worst tick in which a way was looked for, a place, neither)
        let mut je = [0u32; 3];
        for k in 0..bis {
            let plant = |s: &game2_core::spiel::Spiel, t: Tut| s.gefecht.as_ref().map_or(0, |g| g.feuer.dienst.iter().filter(|d| d.tun == t).count());
            let (p0, sucht) = (plant(&s, Tut::Plant), plant(&s, Tut::Sucht));
            let t0 = plat::time_us();
            s.tick(&NICHTS);
            let us = (plat::time_us() - t0) as u32;
            t.push(us);
            let was = if plant(&s, Tut::Plant) < p0 { 0 } else if sucht > 0 { 1 } else { 2 };
            je[was] = je[was].max(us);
            let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
            for v in gf.vorfaelle.iter().filter(|v| v.nr > gesehen && v.was == game2_core::gefecht::Was::Sprengung) {
                fiel += 1;
                drin += u32::from(weit([v.ort.x, v.ort.z], ziel) < halb + 60.0);
                if erster == 0 {
                    erster = k;
                }
            }
            gesehen = gf.vorfaelle.last().map_or(gesehen, |v| v.nr);
            if crate::flag("--spur") && k % 600 == 0 {
                let z: Vec<String> = gf.feuer.dienst.iter().map(|d| { let o = gf.panzer[d.wer].lage(&s.sim).pos; format!("{:?} {:?} {:.0},{:.0} v{:.1} {}/{} k{} h{}{}", gf.panzer[d.wer].bau.art, d.tun, o.x, o.z, gf.panzer[d.wer].tempo(&s.sim), d.am, d.weg.len(), d.klemmte, d.geholfen, if d.tun == Tut::Richtet { let p = &gf.panzer[d.wer]; let q = d.zielt().map(|z| p.bogen(&p.lage(&s.sim), z).0); format!(" soll {q:.3?} ist {:.3} {:.3} bis {:?} geladen {:.2} bereit {} g{}", p.turm, p.rohr, p.bau.w.rohr, p.geladen(), p.bereit(), p.granaten()) } else { String::new() }) }).collect();
                crate::out(&format!("  {:>4} s: {}\n", k / 60, z.join(" | ")));
                // (what holds one that does not get on)
                for d in gf.feuer.dienst.iter().filter(|d| d.tun == Tut::Faehrt && k > 0 && gf.panzer[d.wer].tempo(&s.sim).abs() < 1.5) {
                    let l = gf.panzer[d.wer].lage(&s.sim);
                    c.note(&format!("{} s, {:?} bei {:.1}, {:.1}, Blick {:.2?}, Weg {:?}", k / 60, gf.panzer[d.wer].bau.art, l.pos.x, l.pos.z, l.rot.rotate(Vec3::Z).to_array(), d.weg.get(d.am..(d.am + 3).min(d.weg.len()))));
                    crate::t_zerstoerung::haelt(c, &s, d.wer, (u16::MAX, 0), l.pos, l.rot.rotate(Vec3::Z));
                }
            }
        }
        takte += bis;
        let gf = s.gefecht.as_ref().ok_or("kein Gefecht")?;
        let d = &gf.feuer.dienst;
        let (a, b, e) = (d.iter().map(|d| d.klemmte).sum::<u32>(), d.iter().map(|d| d.geholfen).sum::<u32>(), d.iter().map(|d| d.angekommen).sum::<u32>());
        (klemmte, geholfen, an, vergebens) = (klemmte + a, geholfen + b, an + e, vergebens + gf.feuer.vergebens);
        t.sort_unstable();
        let q = |p: usize| t[(t.len() - 1) * p / 1000] as f64 / 1000.0;
        c.note(&format!("{} mit {arten:?}: erste Granate nach {:.0} s, {} Schuss, {e} mal in Stellung, {a} mal festgefahren, {b} mal geholfen; jetzt {:?}; Takt {:.2} ms (Median), {:.2} (99 %), {:.2} (99,9 %), {:.1} schlechtester (mit Wegsuche {:.1}, mit Platzsuche {:.1}, sonst {:.1})", o.name, erster as f64 / 60.0, gf.feuer.auftraege.iter().map(|a| a.gefeuert).sum::<u32>(), d.iter().map(|d| d.tun).collect::<Vec<Tut>>(), q(500), q(990), q(999), q(1000), je[0] as f64 / 1000.0, je[1] as f64 / 1000.0, je[2] as f64 / 1000.0));
        // (one may still be on a long way where there is hardly any room about a town)
        c.check(d.len() == 5 && d.iter().all(|d| d.angekommen > 0 || d.tun == Tut::Faehrt && d.klemmte < 3) && d.iter().filter(|d| d.angekommen == 0).count() < 2, || format!("{}: nicht jedes Geschütz kam in Stellung: {:?}", o.name, d.iter().map(|d| (d.wer, d.tun, d.angekommen)).collect::<Vec<_>>()));
    }
    c.note(&format!("{} Minuten Spielzeit: {an} mal in Stellung, {klemmte} mal festgefahren, {geholfen} mal geholfen, {vergebens} mal kein Weg; {drin} von {fiel} Einschlägen im Gebiet", takte / 3600));
    c.check(drin * 100 >= fiel * 95 && fiel > 30, || format!("nur {drin} von {fiel} Granaten fielen in das Gebiet"));
    c.check(geholfen * 12 <= an, || format!("{geholfen} mal kam ein Geschütz nicht von selbst weiter ({an} mal in Stellung)"));
    let _ = (boden, Menge::Wenig, Vec3::ZERO);
    Ok(())
}
