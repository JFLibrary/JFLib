// t_militaer -- (military wave 1) game2 --test militaer: the military home screen's choice and the player's map, without a window
//
//   liste       the weapons' list has the nine the user named, each once, with kind, ammunition and length
//   wahl        what is chosen goes into the file and comes back the same; what the file does not know stays a new player's
//   orte        each place of the home screen puts the player there, also a second later: the barracks, beside the jet, between the
//               helicopters, before a pine wood, in the vehicle chosen (blue and red), with the red side
//   rot         on the red side switching vehicles (Bild auf, Bild ab) stays on it, before a fight and in one
//   einheiten   the map has every vehicle of one's own side and the player, never one of the other side, also in a fight; each kind has its
//               sign
//   malen       the map's colours where one knows what is there (concrete, water, forest, heather, a road); a square at each zoom, its cost
//   marken      markers set, the nearest taken away, kept when the map closes, gone with a new game; the grid squares' names
//   ruhe        what has nobody in it comes to rest, before a fight and in one, and stays where it is to the last bit

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::munster::{self, Gelaende, FURT};
use game2_core::spiel::{Eingabe, Modus, Spiel};

use crate::militaer::{self, Standort, Wahl};
use crate::spielerkarte::{self, Spielerkarte};
use crate::t_panzer::lauf;
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    liste(c);
    wahl(c);
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        orte(c, &g)?;
        rot(c, &g)?;
        einheiten(c, &g)?;
        malen(c, &g);
        marken(c, &g)?;
        ruhe(c, &g)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

fn liste(c: &mut Ctx) {
    let w = militaer::waffen();
    let ids: Vec<&str> = w.iter().map(|x| x.id).collect();
    // (all the weapons there are, in the inventory's order)
    let alle: Vec<&str> = game2_core::handwaffen::DATEIEN.iter().map(|d| d.0).collect();
    c.check(ids == alle && ids[..3] == ["g95", "g36", "m4a1"], || format!("die Waffen: {ids:?}"));
    for x in &w {
        c.check(!x.name.is_empty() && !x.art.is_empty() && !x.munition.is_empty() && x.laenge > if x.art == "Pistole" { 0.15 } else { 0.3 }, || format!("{}: {x:?}", x.id));
    }
    let neu = Wahl::default();
    c.check(neu.haupt == "g95" && neu.zweit == "panzerfaust_3" && neu.standort == Standort::Hof, || format!("ein neuer Spieler: {neu:?}"));
}

fn wahl(c: &mut Ctx) {
    for (k, o) in Standort::ALLE.into_iter().enumerate() {
        let w = Wahl { stadt: String::from(crate::militaer::STADT[k % 3].0), start: String::from(crate::militaer::START[(k + 1) % 3].0), rolle: String::from(crate::militaer::ROLLEN[k % 9].0), nation: String::from(crate::militaer::NATIONEN[k % 5].0), haupt: String::from(["g36", "mg5", "fim_92_stinger"][k % 3]), zweit: if k % 2 == 0 { String::new() } else { String::from("mp7a2") }, karte: String::from("munster"), samen: 77, himmel: String::from(crate::luft::HIMMEL[k % crate::luft::HIMMEL.len()].1), standort: o, fahrzeug: String::from(Art::ALLE[k * 3].datei()), kaserne: None };
        let zurueck = Wahl::lesen(&w.schreiben());
        c.check(zurueck == w, || format!("{o:?}: {:?} statt {w:?}", zurueck));
    }
    verbunden(c);
    naechste(c);
    let w = Wahl::lesen("haupt=bogen\nzweit=g95\nstandort=mond\nfahrzeug=kutsche\nkarte=gerbersheim\n");
    c.check(w.haupt == "g95" && w.zweit.is_empty() && w.standort == Standort::Hof && w.fahrzeug == "leopard" && w.karte == "munster", || format!("Unbekanntes in der Datei: {w:?}"));
    // ---- every uniform one can choose is a model of the training area
    let modelle = include_str!("../content/modelle_munster.txt");
    for r in &militaer::ROLLEN {
        for (nation, standort) in militaer::NATIONEN.iter().map(|n| (n.0, Standort::Hof)).chain([("us", Standort::Gegenseite)]) {
            let w = Wahl { rolle: String::from(r.0), nation: String::from(nation), standort, ..Wahl::default() };
            let u = w.uniform();
            c.check(modelle.lines().any(|z| z.starts_with(&format!("munster_soldat_{u} "))) && u.starts_with("ru") == (standort == Standort::Gegenseite), || format!("{nation} {}: {u} ist kein Modell", r.0));
        }
    }
    // ---- (2026-12-25) and so is every dress of the crews, whatever the player wears: blue his nation's (German while he plays red), red the Russian
    for u in militaer::NATIONEN.iter().map(|n| format!("{}_mg", n.0)).chain([String::from("ru_pilot_jet"), String::new()]) {
        let blau = if u.is_empty() || u.starts_with("ru") { "de" } else { &u[..2] };
        let alle = crate::mannschaft::modelle(&u);
        c.check(alle.len() == 6 && alle.iter().all(|n| modelle.lines().any(|z| z.starts_with(&format!("{n} ")))), || format!("Uniform {u:?}: {alle:?} sind nicht alle Modelle"));
        c.check(alle.iter().enumerate().all(|(k, n)| n.starts_with(&format!("munster_soldat_{}_", if k < 3 { blau } else { "ru" }))), || format!("Uniform {u:?}: {alle:?}"));
    }
    c.check(militaer::seite(Art::T90M) == 1 && militaer::seite(Art::Leopard) == 0 && militaer::seite(Art::Abrams) == 0, || String::from("die Seiten der Arten"));
}

/// (2026-12-25, mannschaft.rs) twelve men sit in lorries further off, two stand at the gun before one: both are among the eight one sees
fn naechste(c: &mut Ctx) {
    use crate::mannschaft::{naechste, Aufgabe, Insasse, Lage};
    use physics::{Iso, Vec3};
    let wer = |panzer: usize, nr: usize| Insasse { panzer, nr, seite: 0, aufgabe: Aufgabe::Schuetze };
    let ort = |z: f64| Vec3::new(0.0, 1.0, z);
    let mut alle: Vec<(Insasse, Lage)> = (0..12).map(|k| (wer(1, k), Lage::Sitzt(Iso::at(ort(20.0 + k as f64))))).collect();
    alle.extend((0..2).map(|k| (wer(0, k), Lage::Steht(game2_core::anhaenger::Mann { ort: ort(3.0 + k as f64), ..Default::default() }))));
    let da: Vec<(usize, usize)> = naechste(alle, ort(0.0), 8).iter().map(|x| (x.0.panzer, x.0.nr)).collect();
    c.check(da == [(0, 0), (0, 1), (1, 0), (1, 1), (1, 2), (1, 3), (1, 4), (1, 5)], || format!("die nächsten der Besatzungen: {da:?}"));
}

/// (2026-12-25, mannschaft.rs) a soldier's pieces of one material become one mesh: no triangle, no vertex and no joint gets lost or changes its owner
fn verbunden(c: &mut Ctx) {
    let stueck = |n: usize, material: usize| gltf::Primitive {
        positions: (0..n).map(|k| [k as f32, material as f32, n as f32]).collect(),
        normals: vec![[0.0, 1.0, 0.0]; n],
        uvs: vec![[0.5, 0.5]; n],
        indices: (0..n as u32).collect(),
        material: Some(material),
        ..Default::default()
    };
    let mut doc = gltf::Document::default();
    // (a bone, three pieces: two of the first material)
    for k in 0..4 {
        let ort = core::array::from_fn(|i| f64::from(u8::from(i % 5 == 0)));
        doc.nodes.push(gltf::Node { name: String::new(), mesh: (k as usize).checked_sub(1), children: Vec::new(), parent: None, local: ort, world: ort, light: None });
    }
    for (k, (n, m)) in [(3, 0), (6, 1), (9, 0)].into_iter().enumerate() {
        doc.meshes.push(gltf::Mesh { primitives: vec![stueck(n, m)], ..Default::default() });
        doc.vertex_skins.push(gltf::VertexSkin { mesh: k, primitive: 0, sets: 1, joints: vec![[k as u16; 4]; n], weights: vec![[1.0, 0.0, 0.0, 0.0]; n] });
        doc.rigs.push(gltf::NodeRig { node: k + 1, skin: Some(0), ..Default::default() });
    }
    crate::mannschaft::verbinden(&mut doc);
    let da: Vec<usize> = doc.nodes.iter().filter_map(|n| n.mesh).collect();
    let Some(m) = da.first().and_then(|&k| doc.meshes.get(k)).filter(|_| da.len() == 1) else {
        c.check(false, || format!("verbunden: Netze an {da:?}"));
        return;
    };
    let gut = m.primitives.len() == 2 && m.primitives[0].positions.len() == 12 && m.primitives[1].positions.len() == 6 && m.primitives[0].indices == (0..12).collect::<Vec<u32>>();
    let gelenke: Vec<Vec<u16>> = doc.vertex_skins.iter().map(|s| s.joints.iter().map(|j| j[0]).collect()).collect();
    c.check(gut && gelenke == [[vec![0; 3], vec![2; 9]].concat(), vec![1; 6]], || format!("verbunden: {gelenke:?}"));
}

/// a game on the training area begun at a place
fn spiel_bei(g: &Arc<Gelaende>, standort: Standort, fahrzeug: &str) -> Result<(Spiel, Wahl), String> {
    let mut s = crate::t_munster::spiel(g)?;
    let w = Wahl { standort, fahrzeug: String::from(fahrzeug), ..Wahl::default() };
    militaer::aufstellen(&mut s, &w);
    Ok((s, w))
}

/// the player is where the place puts him: on foot within `weit` m of it and on the ground, or in a vehicle of the kind
fn steht_dort(s: &Spiel, w: &Wahl, g: &Gelaende, weit: f64) -> Result<(), String> {
    let f = s.figur.position;
    let auf_boden = (f.y - g.hoehe(f.x, f.z)).abs() < 0.3;
    let soll = match w.standort {
        Standort::Fahrzeug => {
            let art = s.panzer().filter(|_| s.modus == Modus::ImPanzer).map(|p| p.bau.art);
            return if art.is_some() && art == w.art() { Ok(()) } else { Err(format!("nicht im {}: {:?}, {:?}", w.fahrzeug, s.modus, art)) };
        }
        Standort::Gegenseite => {
            // (their row is 500 m long: the nearest close by, a few more within 150 m)
            let weit: Vec<f64> = s.gefecht.as_ref().map_or(Vec::new(), |gf| gf.panzer.iter().filter(|p| p.seite == 1).map(|p| (p.lage(&s.sim).pos - f).length()).collect());
            let nah = weit.iter().cloned().fold(f64::MAX, f64::min);
            let rot = weit.iter().filter(|d| **d < 150.0).count();
            return if nah < 40.0 && rot >= 3 && f.z < -800.0 && auf_boden && s.modus == Modus::ZuFuss { Ok(()) } else { Err(format!("{rot} rote Fahrzeuge in 150 m, das nächste {nah:.0} m, auf ({:.0}, {:.0})", f.x, f.z)) };
        }
        _ => militaer::orte(g)[w.standort as usize],
    };
    let d = physics::math::sqrt((f.x - soll[0]) * (f.x - soll[0]) + (f.z - soll[1]) * (f.z - soll[1]));
    if s.modus == Modus::ZuFuss && d < weit && auf_boden {
        Ok(())
    } else {
        Err(format!("{:?}: {d:.1} m daneben, {:.2} m über dem Boden, {:?}", w.standort, f.y - g.hoehe(f.x, f.z), s.modus))
    }
}

fn orte(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for (o, fz) in [(Standort::Hof, ""), (Standort::Flugplatz, ""), (Standort::Heliport, ""), (Standort::Waldrand, ""), (Standort::Fahrzeug, "leopard"), (Standort::Fahrzeug, "t_90m"), (Standort::Fahrzeug, "eurofighter"), (Standort::Fahrzeug, "a400m"), (Standort::Fahrzeug, "c160"), (Standort::Fahrzeug, "ka_52"), (Standort::Fahrzeug, "feldhaubitze"), (Standort::Gegenseite, ""), (Standort::Raeumbahn, ""), (Standort::Containerplatz, "")] {
        let (mut s, w) = spiel_bei(g, o, fz)?;
        let r = steht_dort(&s, &w, g, 1.0);
        c.check(r.is_ok(), || format!("gleich nach dem Beginn: {}", r.clone().err().unwrap_or_default()));
        lauf(&mut s, 60, &Eingabe::default());
        let r = steht_dort(&s, &w, g, 2.0);
        c.check(r.is_ok(), || format!("eine Sekunde später: {}", r.clone().err().unwrap_or_default()));
        let seite = s.gefecht.as_ref().map_or(9, |gf| gf.seite);
        c.check(seite == militaer::wahl_seite(&w) && (seite == 1) == (o == Standort::Gegenseite || fz == "t_90m" || fz == "ka_52"), || format!("{o:?} {fz}: Seite {seite}"));
        let f = s.figur.position;
        match o {
            Standort::Flugplatz => {
                let jet = s.gefecht.as_ref().and_then(|gf| gf.panzer.iter().find(|p| p.jet().is_some())).map(|p| (p.lage(&s.sim).pos - f).length());
                c.check(jet.is_some_and(|d| d > 6.0 && d < 22.0), || format!("der Jet ist {jet:?} m weit"));
            }
            Standort::Heliport => {
                let heli = s.gefecht.as_ref().map_or(0, |gf| gf.panzer.iter().filter(|p| p.flug.is_some() && p.jet().is_none() && (p.lage(&s.sim).pos - f).length() < 50.0).count());
                c.check(heli >= 3, || format!("{heli} Hubschrauber in 50 m"));
            }
            Standort::Waldrand => {
                let vorn = militaer::waldrand(g).1;
                let baeume = g.baeume.iter().filter(|b| b.art == 0 && (b.ort.x - vorn[0]).abs() < 20.0 && (b.ort.z - vorn[1]).abs() < 20.0).count();
                let frei = !g.baeume.iter().any(|b| b.art != munster::ZAUN && (b.ort.x - f.x).abs() < 3.0 && (b.ort.z - f.z).abs() < 3.0);
                c.check(baeume >= 8 && frei && munster::wald(f.x, f.z) < 0.1, || format!("am Waldrand: {baeume} Kiefern vor ihm, frei {frei}, Wald {:.2}", munster::wald(f.x, f.z)));
                c.note(&format!("der Waldrand: ({:.0}, {:.0}), {baeume} Kiefern 30 m vor ihm", f.x, f.z));
            }
            Standort::Containerplatz => {
                let nah = s.gefecht.as_ref().map_or([0; 2], |gf| [gf.aufsaetze.alle.iter().filter(|a| (a.lage.pos - f).length() < 45.0).count(), gf.panzer.iter().filter(|p| crate::containerplatz::nur_dort(p.bau.art) && (p.lage(&s.sim).pos - f).length() < 60.0).count()]);
                c.check(nah[0] >= 5 && nah[1] == 3, || format!("am Containerplatz: {} Container und Pritschen, {} Fahrzeuge in der Nähe", nah[0], nah[1]));
            }
            Standort::Raeumbahn => {
                // (the last of the list: the arrows and the pad reach it, its line fits its row)
                c.check((0..Standort::ALLE.len() as u32).all(|i| militaer::REIHE.contains(&(militaer::ID_ORT + i))), || String::from("nicht jeder Standort hat seine Zeile in der Reihe der Pfeiltasten"));
                for o in Standort::ALLE {
                    let n = o.text().chars().count();
                    c.check(n <= 52, || format!("{}: seine Zeile hat {n} Zeichen, 52 passen", o.name()));
                }
                let g = s.gefecht.as_ref();
                let da = |n: &str| g.is_some_and(|gf| gf.panzer.iter().any(|p| p.bau.art.datei() == n && (p.lage(&s.sim).pos - f).length() < 20.0));
                let minen = g.map_or(0, |gf| gf.raeumen.minen.len());
                c.check(da("keiler") && da("m1150_abv") && minen > 100, || format!("an der Räumbahn: Keiler {}, M1150 {}, {minen} Minen", da("keiler"), da("m1150_abv")));
            }
            _ => {}
        }
    }
    Ok(())
}

fn rot(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let (mut s, _) = spiel_bei(g, Standort::Gegenseite, "")?;
    lauf(&mut s, 30, &Eingabe::default());
    let n = s.gefecht.as_ref().map_or(0, |gf| gf.panzer.len());
    let rote = s.gefecht.as_ref().map_or(0, |gf| gf.panzer.iter().filter(|p| p.seite == 1).count());
    // (the Pegasus and the E-3A fly for whoever sits in them: the red player gets into them too, and they are his then)
    let pegasus: Vec<usize> = s.gefecht.as_ref().map_or(Vec::new(), |gf| gf.panzer.iter().filter(|p| p.pegasus().is_some() && p.seite != 1).map(|p| p.nr).collect());
    let mut da = Vec::new();
    let mut fremd = 0;
    for _ in 0..n {
        s.tick(&Eingabe { wechsel: 1, ..Eingabe::default() });
        let p = s.panzer().map(|p| (p.nr, p.seite));
        fremd += usize::from(p.is_some_and(|p| p.1 != 1));
        da.extend(p.map(|p| p.0));
        s.tick(&Eingabe::default());
    }
    da.sort_unstable();
    da.dedup();
    c.check(!pegasus.is_empty() && pegasus.iter().all(|k| da.contains(k)), || String::from("Rot kommt nicht in den Pegasus oder die E-3A"));
    da.retain(|k| !pegasus.contains(k));
    c.check(fremd == 0 && da.len() == rote && rote >= 10, || format!("Rot vor dem Gefecht: {} von {rote} roten erreicht, {fremd}-mal ein blaues", da.len()));
    s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
    let mut fremd = 0;
    for _ in 0..n {
        s.tick(&Eingabe { wechsel: -1, ..Eingabe::default() });
        fremd += usize::from(s.panzer().is_some_and(|p| p.seite != 1));
    }
    c.check(fremd == 0, || format!("Rot im Gefecht: {fremd}-mal ein blaues"));
    let m = s.meldung.as_ref().map(|m| m.text.clone()).unwrap_or_default();
    c.check(s.modus == Modus::ImPanzer, || format!("nicht im Fahrzeug: {m}"));
    Ok(())
}

fn einheiten(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for a in Art::ALLE {
        c.check(spielerkarte::zeichen(a).is_some(), || format!("{} hat kein Zeichen auf der Karte", a.name()));
    }
    for (o, fz, seite) in [(Standort::Hof, "", 0u8), (Standort::Gegenseite, "", 1), (Standort::Fahrzeug, "bmp_3", 1), (Standort::Fahrzeug, "puma", 0)] {
        let (mut s, _) = spiel_bei(g, o, fz)?;
        let mal: &[u32] = if o == Standort::Hof { &[0, 60 * 20] } else { &[0] };
        for &takte in mal {
            if takte > 0 {
                // (a fight: the others come near and are seen; the map still does not show them)
                s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
                lauf(&mut s, takte, &Eingabe::default());
            }
            let e = spielerkarte::einheiten(&s);
            let eigene = s.gefecht.as_ref().map_or(0, |gf| gf.panzer.iter().filter(|p| p.seite == seite && gf.vorderer(p.nr) == p.nr).count());
            let fremde = e.iter().filter(|u| u.seite != seite).count();
            let ich = e.iter().filter(|u| u.meiner).count();
            let fahrzeuge = e.iter().filter(|u| u.nr.is_some()).count();
            c.check(fremde == 0 && ich == 1 && fahrzeuge == eigene, || format!("{o:?} {fz} nach {takte} Takten: {fahrzeuge} von {eigene} eigenen, {fremde} fremde, {ich}-mal der Spieler"));
        }
    }
    Ok(())
}

/// the map's colour at a place (0 .. 1): the mean of 8 x 8 pixels of half a metre round it (a contour line through it does not count)
fn farbe(g: &Gelaende, grund: &spielerkarte::Grund, x: f64, z: f64) -> [f64; 3] {
    let px = spielerkarte::malen(g, grund, 0.5, x - 2.0, z - 2.0, 8, 8);
    let mut c = [0.0; 3];
    for p in px.chunks(4) {
        for i in 0..3 {
            c[i] += p[2 - i] as f64 / 255.0 / 64.0;
        }
    }
    c
}

fn malen(c: &mut Ctx, g: &Arc<Gelaende>) {
    let grund = spielerkarte::Grund::neu(g);
    let grau = |f: [f64; 3]| (f[0] - f[1]).abs() < 0.06 && (f[1] - f[2]).abs() < 0.06 && f[0] > 0.6;
    let hof = farbe(g, &grund, 40.0, 800.0);
    c.check(grau(hof), || format!("der Hof ist nicht grau: {hof:?}"));
    let wasser = farbe(g, &grund, FURT[0], FURT[1]);
    c.check(wasser[2] > wasser[0] + 0.12, || format!("das Wasser ist nicht blau: {wasser:?}"));
    // (where the forest is dense and no road runs)
    let wald = (0..600).map(|k| (-900.0 + 3.0 * k as f64, -1210.0)).find(|&(x, z)| munster::wald(x, z) > 0.9 && !g.beton_da(x, z) && g.boden(x, z)[2] < 40).map(|(x, z)| farbe(g, &grund, x, z));
    c.check(wald.is_some_and(|f| f[1] > f[0] + 0.03 && f[1] > f[2] + 0.06), || format!("der Wald ist nicht grün: {wald:?}"));
    let heide = (0..4000).map(|k| (-1000.0 + 0.5 * k as f64, -330.0)).find(|&(x, z)| g.boden(x, z)[0] > 230 && munster::wald(x, z) < 0.05 && !g.beton_da(x, z)).map(|(x, z)| farbe(g, &grund, x, z));
    c.check(heide.is_some_and(|f| f[0] > f[1] + 0.02 && f[2] > f[1]), || format!("die Heide ist nicht violett: {heide:?}"));
    // a road of concrete: light in its middle, its edge darker
    let mitte = farbe(g, &grund, -380.0, 450.0);
    c.check(mitte.iter().all(|v| *v > 0.85), || format!("die Straße ist nicht hell: {mitte:?}"));
    // ---- a square at the coarsest, a middle and the nearest zoom: what it costs, and the map stays the same every time
    for stufe in [0, 7, spielerkarte::STUFEN - 1] {
        let m = spielerkarte::mpp(stufe);
        let t0 = plat::time_us();
        let a = spielerkarte::malen(g, &grund, m, -100.0, 700.0, spielerkarte::KANTE, spielerkarte::KANTE);
        let ms = (plat::time_us() - t0) as f64 / 1000.0;
        let b = spielerkarte::malen(g, &grund, m, -100.0, 700.0, spielerkarte::KANTE, spielerkarte::KANTE);
        c.check(a == b && a.len() == spielerkarte::KANTE * spielerkarte::KANTE * 4, || format!("Zoom {stufe}: zweimal gemalt nicht gleich"));
        c.note(&format!("ein Quadrat bei {m:.2} m je Pixel: {ms:.1} ms"));
    }
}

fn marken(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let (s, _) = spiel_bei(g, Standort::Hof, "")?;
    let mut k = Spielerkarte::default();
    k.oeffnen(&s);
    k.flaeche = [100, 100, 800, 500];
    let o = k.welt(500, 350);
    c.check((o[0] - k.mitte[0]).abs() < 1e-9 && (o[1] - k.mitte[1]).abs() < 1e-9, || format!("die Mitte der Karte liegt bei {o:?}, nicht {:?}", k.mitte));
    k.art = 0;
    k.setzen(k.welt(300, 300));
    k.setzen(k.welt(320, 300));
    k.art = 2;
    k.setzen(k.welt(600, 400));
    c.check(k.marken.len() == 3 && k.marken[1].nr == 2 && k.marken[2].nr == 1, || format!("gesetzt: {:?}", k.marken));
    c.check(k.entfernen(318, 302, 16.0) && k.marken.len() == 2 && k.marken.iter().all(|m| m.nr == 1), || format!("das nächste weg: {:?}", k.marken));
    c.check(!k.entfernen(700, 200, 16.0), || String::from("weit von jeder Marke eine entfernt"));
    // (zooming about the pointer keeps the place under it)
    let unter = k.welt(250, 200);
    k.zoomen(1, Some((250, 200)));
    let nachher = k.welt(250, 200);
    c.check((unter[0] - nachher[0]).abs() < 0.01 && (unter[1] - nachher[1]).abs() < 0.01, || format!("der Zoom verschiebt den Ort unter dem Zeiger: {unter:?} -> {nachher:?}"));
    k.offen = false;
    k.oeffnen(&s);
    c.check(k.marken.len() == 2, || String::from("die Marken sind nach dem Schließen fort"));
    k.neues_spiel();
    c.check(k.marken.is_empty() && !k.offen, || String::from("die Marken bleiben in einem neuen Spiel"));
    let q = [(-1279.0, -1279.0, "A1"), (1279.0, 1279.0, "J10"), (-8.0, 742.0, "E8"), (100.0, -936.0, "F2")];
    for (x, z, soll) in q {
        let ist = spielerkarte::planquadrat(x, z);
        c.check(ist == soll, || format!("({x}, {z}) ist {ist}, nicht {soll}"));
    }
    Ok(())
}

/// (2026-12-25, LEISTUNG_PLAN C8, C9) a parked vehicle costs a tick nothing once it rests, and a picture nothing once each part of it is where it
/// was in the last: all but the few that float or stand askew do so within seconds, aircraft on their light tail wheels too
fn ruhe(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(g)?;
    let stand = |s: &Spiel| s.gefecht.iter().flat_map(|f| &f.panzer).map(|p| p.stand(&s.sim)).collect::<Vec<_>>();
    // (what of it is not where it was: the lines of the two in which they differ)
    let was = |a: &game2_core::panzer::Stand, b: &game2_core::panzer::Stand| {
        let (a, b) = (format!("{a:#?}"), format!("{b:#?}"));
        a.lines().zip(b.lines()).filter(|(x, y)| x != y).map(|(x, y)| format!("{} -> {}", x.trim(), y.trim())).take(3).collect::<Vec<_>>().join(" ")
    };
    for (wann, sekunden) in [("zu Fuß", 16), ("im Gefecht", 12)] {
        let kampf = wann == "im Gefecht";
        if kampf {
            s.benutzen("panzer:0");
        }
        for k in 0..60 * sekunden {
            s.tick(&Eingabe { gefecht: kampf && k == 5, ..Eingabe::default() });
        }
        let vor = stand(&s);
        s.tick(&Eingabe::default());
        let nach = stand(&s);
        let Some(f) = &s.gefecht else { return Err(format!("ruhe: {wann}: keine Fahrzeuge")) };
        c.check(f.an == kampf, || format!("ruhe: {wann}: das Gefecht läuft {}", f.an));
        // (whom a crew drives in the fight does not rest)
        let leer = |i: usize| !f.an || f.panzer[i].bau.art.wartet();
        let zahl = (0..f.panzer.len()).filter(|&i| leer(i)).count();
        let wach: Vec<&str> = (0..f.panzer.len()).filter(|&i| leer(i) && f.panzer[i].rast().0 <= 60).map(|i| f.panzer[i].bau.art.datei()).collect();
        c.check(zahl > 100 && wach.len() <= 5, || format!("ruhe: {wann}: {} von {zahl} leeren kommen nicht zur Ruhe: {wach:?}", wach.len()));
        let regt: Vec<String> = (0..f.panzer.len()).filter(|&i| leer(i) && f.panzer[i].rast().0 > 60 && !vor[i].steht_wie(&nach[i])).map(|i| format!("{} ({})", f.panzer[i].bau.art.datei(), was(&vor[i], &nach[i]))).collect();
        c.check(regt.len() <= 2, || format!("ruhe: {wann}: sie ruhen, und doch bewegt sich etwas an ihnen: {regt:?}"));
    }
    Ok(())
}
