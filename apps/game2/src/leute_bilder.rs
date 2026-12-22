// leute_bilder -- (wave 5) pictures and the measurement of the town's people, offscreen in the baked town (--leute-bilder DIR
// --welt build/game2-stadt):
//
//   leute_*      every kind of person from the front, the side and behind on the market, its face near; what each looks like in
//                other colours and with other things
//   gang_*       the walk of a man, a woman in a long skirt, a child, an old man: eight moments of one round side by side
//   gesten       talking, listening, looking, waiting, greeting, sitting
//   ORT_*        the market in the morning and in the evening from a man's height and from above, the Bahnhofstraße, a lane, people at
//                a stop, the alive town after some minutes of its life
//   --messen     instead: the market in the morning from a man's height with and without the people, 200 frames each: the CPU's
//                part of a tick and of a frame, the GPU's, the bytes they hold
//
// --nur NAME[,NAME] only the pictures whose name begins so; --res WxH.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::gesten::Geste;
use game2_core::passanten::{Art, Haltung, Phase, Tun, ARTEN};
use game2_core::spiel::Eingabe;
use physics::{CharacterState, Vec3};

use crate::bild_leute::{Eins, Stand};
use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::szene::{LebenBild, Tageszeit};

/// a view of the town: its name, the eye, what it looks at, the vertical field of view, who is about (evening, phase)
const ORTE: [(&str, [f64; 3], [f64; 3], f64, bool); 15] = [
    ("markt_morgen", [-296.0, 1.55, -4.0], [-240.0, 1.2, -24.0], 50.0, false),
    ("markt_abend", [-296.0, 1.55, -4.0], [-240.0, 1.2, -24.0], 50.0, true),
    ("markt_brunnen_morgen", [-268.0, 1.6, -17.0], [-258.0, 1.2, -36.0], 50.0, false),
    ("markt_oben_morgen", [-306.0, 26.0, 18.0], [-250.0, 0.0, -18.0], 50.0, false),
    ("markt_oben_abend", [-306.0, 26.0, 18.0], [-250.0, 0.0, -18.0], 50.0, true),
    ("bahnhofstrasse_morgen", [-690.0, 1.6, 14.6], [-630.0, 1.4, 5.0], 50.0, false),
    ("bahnhofstrasse_mitte", [-585.0, 1.6, 14.4], [-540.0, 1.4, 4.0], 50.0, false),
    ("hafnergasse_morgen", [-304.4, 1.6, 20.0], [-311.6, 1.3, 46.0], 50.0, false),
    ("kraemergasse_abend", [-346.0, 1.6, -11.0], [-342.0, 1.3, -38.0], 50.0, true),
    ("haltestelle_markt", [-262.0, 1.6, -10.5], [-254.0, 1.2, -19.5], 50.0, false),
    ("obertorstrasse_morgen", [-276.5, 1.6, -56.0], [-279.0, 1.3, -100.0], 50.0, false),
    // ((g2fix) how full a street and a junction are, people and traffic)
    ("hohestrasse_morgen", [-436.0, 1.6, 10.5], [-396.0, 1.2, 5.0], 50.0, false),
    ("hohestrasse_abend", [-436.0, 1.6, 10.5], [-396.0, 1.2, 5.0], 50.0, true),
    ("kreuzung_morgen", [-486.0, 6.0, 8.5], [-453.6, 0.0, 8.1], 55.0, false),
    ("kreuzung_abend", [-486.0, 6.0, 8.5], [-453.6, 0.0, 8.1], 55.0, true),
];

fn ruhig(zeit: f64) -> Geste {
    Geste { tempo: 0.0, weg: 0.0, zeit, haltung: None, halt: 1.0, redet: 0.0, sitzt: 0.0, gruss: None, winkt: 0.0, blick: 0.0 }
}

fn v(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// the focus somewhere, the cells there in (the player stands there, unseen)
fn hin(st: &mut Studio, p: Vec3) -> Result<(), String> {
    st.s.figur = CharacterState::new(p);
    for _ in 0..4000 {
        st.sz.streamen(p);
        st.off.frame(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
        if st.sz.alles_da(p) {
            return Ok(());
        }
    }
    Err(String::from("die Zellen kommen nicht"))
}

/// the town lives for a while around a point, the player standing unseen at it
fn leben(st: &mut Studio, p: Vec3, takte: u32, abend: bool) {
    if let Some(l) = st.s.leben.as_mut() {
        l.passanten.phase = if abend { Phase::Abend } else { Phase::Morgen };
    }
    for _ in 0..takte {
        st.s.figur = CharacterState::new(p);
        st.s.tick(&Eingabe::default());
    }
    st.s.figur = CharacterState::new(p);
}

/// (terrain wave) people on the hills from close by: the ones who walk on the steepest pavement near three places, on the steps of a door
fn am_hang(st: &mut Studio, dir: &str) -> Result<(), String> {
    let g = st.s.orte.gelaende.clone();
    for (nr, x, z) in [(1, -97.0, -46.0), (2, 214.0, -138.0), (3, -500.0, 13.0)] {
        let p = g.welt(Vec3::new(x, 0.0, z));
        hin(st, p)?;
        leben(st, p, 2400, false);
        let steil = |m: &game2_core::passanten::Passant| {
            let (s, c) = physics::math::sincos(m.gier);
            let n = g.neigung(m.ort.x, m.ort.z);
            (n[0] * s + n[1] * c).abs()
        };
        let mut wer = None;
        for _ in 0..1800 {
            let Some(l) = st.s.leben.as_ref() else { break };
            wer = l.passanten.leute.iter().filter(|m| m.nah && matches!(m.tun, Tun::Geht) && (m.ort - p).length() > 3.0 && (m.ort - p).length() < 28.0).max_by(|a, b| steil(a).total_cmp(&steil(b))).map(|m| (m.ort, m.gier, steil(m)));
            if wer.is_some_and(|w| w.2 > 0.035) {
                break;
            }
            leben(st, p, 1, false);
        }
        let Some((ort, gier, k)) = wer else { continue };
        let (s, c) = physics::math::sincos(gier);
        // (from the side of the roadway or the other: where nothing is between)
        let seite = [1.0, -1.0].into_iter().find(|r| {
            let eye = ort + Vec3::new(c, 0.0, -s) * (2.3 * r) + Vec3::new(0.0, 0.9, 0.0);
            game2_core::netz::Netz::eingebaut(&g).is_ok_and(|n| n.spuren.iter().any(|x| x.weg.naechster([eye.x, eye.z]).abstand < 3.4))
        }).unwrap_or(1.0);
        out(&format!("  hang_{nr}: bei ({:.0}, {:.0}), {:.1} %\n", ort.x, ort.z, k * 100.0));
        let eye = ort + Vec3::new(c, 0.0, -s) * (2.3 * seite);
        schuss(st, dir, &format!("hang_{nr}_seite"), g.welt(Vec3::new(eye.x, 0.7, eye.z)), ort + Vec3::new(0.0, 0.75, 0.0), 48.0, Tageszeit::Morgen, None)?;
        // up the steps of a door that has some
        let mut tuer = None;
        for _ in 0..7200 {
            let Some(l) = st.s.leben.as_ref() else { break };
            tuer = l.passanten.leute.iter().find(|m| {
                let z = &l.passanten.netz.ziele[m.ziel as usize];
                let (Tun::Hinein { seit } | Tun::Heraus { seit }) = m.tun else { return false };
                z.art.tuer() && g.ueber(z.tuer) > 0.24 && (z.ort - p).length() < 60.0 && (24..40).contains(&(st.s.takt.saturating_sub(seit)))
            }).map(|m| l.passanten.netz.ziele[m.ziel as usize].clone());
            if tuer.is_some() {
                break;
            }
            leben(st, p, 1, false);
        }
        if let Some(z) = tuer {
            let d = (z.ort - z.tuer).normalize_or_zero();
            let eye = z.tuer + Vec3::new(d.x, 0.0, d.z) * 1.9 + Vec3::new(-d.z, 0.0, d.x) * 2.0;
            out(&format!("  hang_{nr}_tuer: bei ({:.0}, {:.0}), die Schwelle {:.2} m hoch\n", z.tuer.x, z.tuer.z, g.ueber(z.tuer)));
            schuss(st, dir, &format!("hang_{nr}_tuer"), Vec3::new(eye.x, g.hoehe(eye.x, eye.z) + 1.1, eye.z), z.tuer + Vec3::new(d.x * 0.5, 0.6, d.z * 0.5), 55.0, Tageszeit::Morgen, None)?;
        }
    }
    Ok(())
}

fn schuss(st: &mut Studio, dir: &str, name: &str, eye: Vec3, ziel: Vec3, fov: f64, zeit: Tageszeit, leute: Option<Vec<Eins>>) -> Result<(), String> {
    st.bild(zeit);
    st.sz.bild.figur = None;
    st.sz.bild.ansicht = ansicht(eye, ziel);
    let a = st.sz.bild.ansicht;
    st.sz.bild.leben = LebenBild::von(&st.s);
    if let Some(l) = leute {
        st.sz.bild.leben.leute = Stand::neu(l, Vec3::ZERO, Vec3::ZERO);
    }
    st.sz.bild.leben.leute.sehen(a.eye, a.forward);
    let alt = st.sz.bild.fov;
    st.sz.bild.fov = fov * core::f64::consts::PI / 180.0;
    for _ in 0..12 {
        st.off.frame(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
    }
    let img = st.off.frame(&st.dev, &mut st.sz, true).map_err(|e| format!("{e}"))?.ok_or("kein Bild")?;
    st.sz.bild.fov = alt;
    let (w, h) = aufloesung();
    if speichern(dir, name, &img, w, h) { Ok(()) } else { Err(format!("{name} lässt sich nicht schreiben")) }
}

pub fn run(dir: &str) -> i32 {
    match bilder(dir.trim_end_matches(['/', '\\'])) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --leute-bilder: {e}\n"));
            1
        }
    }
}

fn bilder(dir: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let nur: Vec<String> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect()).unwrap_or_default();
    let will = |n: &str| nur.is_empty() || nur.iter().any(|x| n.starts_with(x.as_str()));
    let mut st = Studio::neu(w, h)?;
    st.s.beleben_mit(crate::bild_leute::zahlen());
    if crate::flag("--messen") {
        return messen(&mut st);
    }
    // a free place on the square, the light from behind the camera
    let mitte = Vec3::new(-282.0, -0.15, -14.0);
    let reihe = |art: Art, i: usize, x: f64, z: f64, gier: f64, geste: Geste, aussehen: u32| Eins { nr: i as u32, art, aussehen, ort: mitte + Vec3::new(x, 0.0, z), gier, geste, sicht: 1.0 };
    let pi = core::f64::consts::PI;
    // (the people of the town are sent away for the sheets: only these stand there.  The camera looks north: a yaw of pi faces it)
    if will("leute") {
        hin(&mut st, mitte)?;
        for (name, gier) in [("leute_vorn", pi), ("leute_seite", pi * 0.5), ("leute_hinten", 0.0)] {
            let l = ARTEN.iter().enumerate().map(|(i, a)| reihe(*a, i, i as f64 * 0.95 - 3.3, 0.0, gier, ruhig(0.0), 1000 + i as u32 * 77)).collect();
            schuss(&mut st, dir, name, mitte + Vec3::new(0.0, 1.25, 8.3), mitte + Vec3::new(0.0, 0.92, 0.0), 30.0, Tageszeit::Morgen, Some(l))?;
        }
        for (i, a) in ARTEN.iter().enumerate() {
            let k = if a.kind() { 1.18 } else if a.frau() { 1.53 } else { 1.64 };
            let l = alloc::vec![reihe(*a, i, 0.0, 0.0, pi + 0.35, ruhig(0.5), 1000 + i as u32 * 77)];
            schuss(&mut st, dir, &format!("leute_gesicht_{}", i), mitte + Vec3::new(0.0, k + 0.03, 1.05), mitte + Vec3::new(0.0, k - 0.02, 0.0), 32.0, Tageszeit::Morgen, Some(l))?;
        }
        // twenty looks: no two neighbours the same
        let l = (0..24).map(|i| reihe(ARTEN[i % 8], i, (i % 12) as f64 * 0.85 - 4.7, if i < 12 { 0.0 } else { 1.3 }, pi, ruhig(i as f64), 4000 + i as u32 * 131)).collect();
        schuss(&mut st, dir, "leute_farben", mitte + Vec3::new(0.0, 2.6, 10.4), mitte + Vec3::new(0.0, 0.75, 0.5), 34.0, Tageszeit::Morgen, Some(l))?;
    }
    if will("gang") {
        hin(&mut st, mitte)?;
        for (art, name, runde, tempo) in [(Art::Arbeiter, "gang_mann", 1.45, 1.3), (Art::Dame, "gang_rock", 1.12 * 0.931, 1.15), (Art::Junge, "gang_kind", 1.45 * 0.702, 1.3), (Art::Alter, "gang_alt", 0.92 * 0.957, 0.8)] {
            let l = (0..8).map(|i| reihe(art, i, i as f64 * 0.95 - 3.3, 0.0, pi * 0.5, Geste { tempo, weg: runde * i as f64 / 8.0, ..ruhig(0.0) }, 1077)).collect();
            schuss(&mut st, dir, name, mitte + Vec3::new(0.0, 1.0, 8.3), mitte + Vec3::new(0.0, 0.82, 0.0), 30.0, Tageszeit::Morgen, Some(l))?;
            let l = (0..8).map(|i| reihe(art, i, i as f64 * 0.95 - 3.3, 0.0, pi, Geste { tempo, weg: runde * i as f64 / 8.0, ..ruhig(0.0) }, 1077)).collect();
            schuss(&mut st, dir, &format!("{name}_vorn"), mitte + Vec3::new(0.0, 1.0, 8.3), mitte + Vec3::new(0.0, 0.82, 0.0), 30.0, Tageszeit::Morgen, Some(l))?;
        }
    }
    if will("gesten") {
        hin(&mut st, mitte)?;
        let g = [
            (Art::Buerger, Geste { haltung: Some(Haltung::Redet), redet: 1.0, ..ruhig(0.9) }),
            (Art::Dame, Geste { haltung: Some(Haltung::Redet), redet: 1.0, ..ruhig(2.5) }),
            (Art::Magd, Geste { haltung: Some(Haltung::Redet), ..ruhig(0.3) }),
            (Art::Arbeiter, Geste { haltung: Some(Haltung::Schaut), ..ruhig(2.6) }),
            (Art::Magd, Geste { haltung: Some(Haltung::Fegt), ..ruhig(0.1) }),
            (Art::Arbeiter, Geste { haltung: Some(Haltung::Fegt), ..ruhig(0.9) }),
            (Art::Dame, Geste { gruss: Some(0.9), ..ruhig(0.0) }),
            (Art::Alter, Geste { haltung: Some(Haltung::Redet), redet: 1.0, ..ruhig(3.3) }),
        ];
        for (name, gier) in [("gesten_vorn", pi), ("gesten_seite", pi * 0.5)] {
            let l = g.iter().enumerate().map(|(i, (a, g))| reihe(*a, i, i as f64 * 0.95 - 3.3, 0.0, gier, *g, 1000 + i as u32 * 77)).collect();
            schuss(&mut st, dir, name, mitte + Vec3::new(0.0, 1.25, 8.3), mitte + Vec3::new(0.0, 0.92, 0.0), 30.0, Tageszeit::Morgen, Some(l))?;
        }
        // on the bench of the market (its places to go to say where one sits)
        let netz = st.s.leben.as_ref().map(|l| l.passanten.netz.clone()).ok_or("kein Leben")?;
        let b: Vec<_> = netz.ziele.iter().filter(|z| z.art == game2_core::wege::Zielart::Bank).collect();
        if b.len() >= 2 {
            let l = b[..2].iter().enumerate().map(|(i, z)| Eins { nr: i as u32, art: [Art::Alter, Art::Dame][i], aussehen: 1500 + i as u32, ort: Vec3::new(z.tuer.x, z.ort.y, z.tuer.z), gier: game::camera::wrap_angle(z.gier + pi), geste: Geste { haltung: Some(Haltung::Sitzt), sitzt: 1.0, ..ruhig(1.0) }, sicht: 1.0 }).collect::<Vec<_>>();
            let o = (l[0].ort + l[1].ort) * 0.5;
            schuss(&mut st, dir, "gesten_bank_seite", o + Vec3::new(3.0, 1.2, -0.9), o + Vec3::new(0.0, 0.65, 0.0), 34.0, Tageszeit::Morgen, Some(l.clone()))?;
            schuss(&mut st, dir, "gesten_bank_vorn", o + Vec3::new(0.6, 1.3, -3.2), o + Vec3::new(0.0, 0.65, 0.0), 34.0, Tageszeit::Morgen, Some(l))?;
        }
    }
    if will("hang") {
        am_hang(&mut st, dir)?;
    }
    for (name, eye, ziel, fov, abend) in ORTE {
        if !will(name) {
            continue;
        }
        let (eye, ziel) = (v(eye), v(ziel));
        // (the player stands where the camera is: people make room for it)
        let p = Vec3::new(eye.x, if name.contains("oben") { 0.0 } else { -0.15 }, eye.z);
        let p = if name.contains("oben") { Vec3::new(ziel.x, -0.15, ziel.z + 22.0) } else { p };
        // (the places count over the flat plan)
        let g = st.s.orte.gelaende.clone();
        let (eye, ziel, p) = (g.welt(eye), g.welt(ziel), g.welt(p));
        hin(&mut st, p)?;
        leben(&mut st, p, 3000, abend);
        let nah = st.s.leben.as_ref().map_or(0, |l| l.passanten.leute.iter().filter(|m| m.nah && !matches!(m.tun, Tun::Drin { .. })).count());
        let f = (ziel - eye).normalize_or_zero();
        let im_bild = st.s.leben.as_ref().map_or(0, |l| l.passanten.leute.iter().filter(|m| !matches!(m.tun, Tun::Drin { .. }) && { let d = m.ort - eye; let w = d.length(); w < 130.0 && d.dot(f) > 0.66 * w }).count());
        out(&format!("  {name}: {im_bild} Leute im Bildwinkel bis 130 m, {nah} nah\n"));
        schuss(&mut st, dir, name, eye, ziel, fov, if abend { Tageszeit::Abend } else { Tageszeit::Morgen }, None)?;
    }
    Ok(())
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    if v.is_empty() { 0.0 } else { v[v.len() / 2] }
}

/// the market from a man's height, the town's people with and without: two rounds each, in turns
fn messen(st: &mut Studio) -> Result<(), String> {
    let (eye, ziel) = (v(ORTE[0].1), v(ORTE[0].2));
    let p = Vec3::new(eye.x, -0.15, eye.z);
    hin(st, p)?;
    leben(st, p, 1800, false);
    out(&format!("  je Bild {} x {}; Speicher der GPU (Texturen, Netze belegt, Platz der Netze): {:?}, davon die Leute (Texturen, Netze): {:?}\n", st.off.w, st.off.h, st.sz.gpu_speicher(), st.sz.leute_speicher()));
    for runde in 0..2 {
        for mit in [true, false] {
            let (mut takt, mut vor, mut gpu, mut skin) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let mut gezeigt = [0u32; 3];
            let mut posen = 0;
            for k in 0..260 {
                if k == 60 {
                    if let Some(sc) = st.sz.scene_mut() {
                        sc.set_stats(true);
                        let _ = sc.take_stats();
                    }
                }
                st.s.figur = CharacterState::new(p);
                let t0 = plat::time_us();
                st.s.tick(&Eingabe::default());
                let t1 = plat::time_us();
                st.bild(Tageszeit::Morgen);
                st.sz.bild.figur = None;
                st.sz.bild.ansicht = ansicht(eye, ziel);
                let a = st.sz.bild.ansicht;
                if mit {
                    st.sz.bild.leben.leute.sehen(a.eye, a.forward);
                } else {
                    st.sz.bild.leben.leute = Stand::default();
                }
                let (_, v, _) = st.off.frame_zeiten(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
                if k >= 60 {
                    takt.push((t1 - t0) as f64 / 1000.0);
                    vor.push(v as f64 / 1000.0);
                    if let Some((g, n)) = st.sz.leute_gezeigt() {
                        gezeigt = g;
                        posen = n;
                    }
                    if let Some(sc) = st.sz.scene_mut() {
                        skin.push(sc.skin_stats().vertices as f64);
                    }
                }
            }
            if let Some(sc) = st.sz.scene_mut() {
                sc.collect_stats();
                for f in sc.take_stats() {
                    if let Some(s) = f.stamps {
                        gpu.push(s[3] - s[0]);
                    }
                }
                sc.set_stats(false);
            }
            out(&format!("  Runde {runde}, {}: ein Takt des Spiels {:.2} ms, prepare {:.2} ms, GPU {:.2} ms (Mediane aus {}); Leute je Stufe {gezeigt:?}, {posen} Posen neu, {:.0} Ecken im Skinning\n",
                if mit { "mit Leuten " } else { "ohne Leute " }, median(&mut takt), median(&mut vor), median(&mut gpu), gpu.len(), median(&mut skin)));
        }
    }
    Ok(())
}
