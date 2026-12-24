// t_ecken_bilder -- (L3, B8; docs/LEISTUNG_PLAN.md) vehicles from very near and in slow drives, to compare their vertices in 16 bytes with
// those in 32 (the same run with --ecken32):
//
//   game2 --munster-bilder DIR --nur ecken_NAME[,ecken_NAME ..]      NAME (its file: abrams) on the yard's concrete, whole and as its wreck: from
//                              1, 2 and 3 m away at its side, its front corner and over its roof
//   game2 --munster-bilder DIR --nur eckenfahrt_NAME                 BILDER pictures each of two slow drives along it, 1.5 m away (5 mm a
//                              picture) and 45 m away (4 cm a picture): what trembles or flickers shows from one to the next
//   game2 --munster-bilder DIR --nur eckenlage_NAME                  NAME from the same side in five places and headings: where two of its
//                              surfaces lie in one plane, the one that is seen changes with the place, in either form
//   game2 --munster-bilder DIR --nur eckenalle                       every vehicle where it stands, whole and as its wreck, from five sides

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::panzer::{Ende, Untergang};
use game2_core::spiel::Eingabe;
use physics::{Iso, Vec3};

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::t_jet_bilder::Foto;
use crate::t_panzer::lauf;

/// where it stands (t_muster_bilder.rs: the yard's concrete, away from the rows, its front to the south)
const PLATZ: [f64; 2] = [-20.0, 745.0];
const BILDER: u32 = 40;

fn ende(st: &mut Studio, n: usize, tot: Option<Ende>) {
    if let Some(p) = st.s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(n)) {
        p.schaden.ende = tot.map(|ende| Untergang { ende, seit: 3600.0, knall: false, wrack: true, turm_ab: None, stuerzt: false });
    }
}

fn stellen(st: &mut Studio, n: usize, x: f64, richtung: f64, tot: Option<Ende>) {
    // (whole while it is put there: a wreck does not move)
    ende(st, n, None);
    let o = Vec3::new(x, st.s.karte.as_ref().map_or(0.0, |k| k.hoehe(x, PLATZ[1])) + 0.05, PLATZ[1]);
    if let Some(g) = st.s.gefecht.as_mut() {
        g.umsetzen(&mut st.s.sim, n, o, richtung);
    }
    lauf(&mut st.s, 60 * 4, &Eingabe::default());
    ende(st, n, tot);
}

fn lage(st: &Studio, n: usize) -> Result<(Iso, Vec3), String> {
    st.s.gefecht.as_ref().and_then(|g| g.panzer.get(n).map(|p| (p.lage(&st.s.sim), p.bau.halb))).ok_or_else(|| String::from("kein Fahrzeug"))
}

/// every vehicle where it stands: from above its front and its back, over its roof, low at its bow and its stern
fn alle(st: &mut Studio, f: &mut Foto) -> Result<(), String> {
    let namen: Vec<&str> = st.s.gefecht.as_ref().map(|g| g.panzer.iter().map(|p| p.bau.art.datei()).collect()).unwrap_or_default();
    for (n, name) in namen.iter().enumerate() {
        if namen[..n].contains(name) {
            continue;
        }
        for (zustand, tot) in [("heil", None), ("wrack1", Some(Ende::Beschaedigt))] {
            ende(st, n, tot);
            let (l, b) = lage(st, n)?;
            let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
            let g = b.x.max(b.z).min(12.0);
            for (seite, auge, ziel) in [("bug", [0.9 * g, 1.1 * g + b.y, 1.5 * g], [0.0, b.y, 0.2 * b.z]), ("heck", [-0.9 * g, 1.1 * g + b.y, -1.5 * g], [0.0, b.y, -0.2 * b.z]), ("dach", [0.05, 2.0 * g + 2.0 * b.y, 0.1], [0.0, b.y, 0.0]),
                                        ("vorn", [0.35 * g, 1.6, b.z + 0.8 * g], [0.0, 0.8 * b.y, b.z]), ("hinten", [-0.35 * g, 1.6, -b.z - 0.8 * g], [0.0, 0.8 * b.y, -b.z])] {
                f.von(st, &format!("eckenalle_{name}_{zustand}_{seite}"), a(auge[0], auge[1], auge[2]), a(ziel[0], ziel[1], ziel[2]), 50.0)?;
            }
        }
        ende(st, n, None);
    }
    Ok(())
}

fn folge(dir: &str, nur: &[String]) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    let mut f = Foto { dir, nur: None, w, h, fehler: 0 };
    for eintrag in nur {
        if eintrag == "eckenalle" {
            alle(&mut st, &mut f)?;
            continue;
        }
        let (art, name) = eintrag.split_once('_').ok_or("ecken_NAME, eckenfahrt_NAME, eckenlage_NAME oder eckenalle")?;
        let fahrt = art == "eckenfahrt";
        let n = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art.datei() == name)).ok_or_else(|| format!("{name} steht nicht auf dem Platz"))?;
        if art == "eckenlage" {
            for (k, (x, richtung)) in [(0.0, 0.0), (0.0, 0.4), (-7.3, 0.9), (4.7, 2.2), (-3.1, 4.0)].into_iter().enumerate() {
                stellen(&mut st, n, PLATZ[0] + x, richtung, None);
                let (l, b) = lage(&st, n)?;
                f.von(&mut st, &format!("eckenlage_{name}_{k}"), l.transform_point(Vec3::new(1.2, 2.0 * b.y + 1.6, 0.2 * b.z + 0.6)), l.transform_point(Vec3::new(0.0, 2.0 * b.y - 0.2, 0.1 * b.z)), 55.0)?;
            }
            stellen(&mut st, n, PLATZ[0] - 120.0, 0.0, None);
            continue;
        }
        for (zustand, tot) in [("heil", None), ("wrack1", Some(Ende::Beschaedigt))] {
            stellen(&mut st, n, PLATZ[0], 0.0, tot);
            let (l, b) = lage(&st, n)?;
            let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
            if !fahrt {
                for d in [1.0, 2.0, 3.0] {
                    f.von(&mut st, &format!("ecken_{name}_{zustand}_seite_{d}m"), a(b.x + d, 1.5, 0.35 * b.z), a(b.x, 1.15, 0.1 * b.z), 55.0)?;
                    f.von(&mut st, &format!("ecken_{name}_{zustand}_bug_{d}m"), a(b.x + 0.7 * d, 1.7, b.z + 0.7 * d), a(b.x - 0.3, 1.1, b.z - 0.3), 55.0)?;
                    f.von(&mut st, &format!("ecken_{name}_{zustand}_dach_{d}m"), a(0.6 * d, 2.0 * b.y + 0.8 * d, 0.2 * b.z + 0.3 * d), a(0.0, 2.0 * b.y - 0.2, 0.1 * b.z), 55.0)?;
                }
                continue;
            }
            for (wie, weg, schritt, y, fov) in [("nah", b.x + 1.5, 0.005, 1.6, 55.0f64), ("fern", b.x + 45.0, 0.04, 2.2, 12.0)] {
                st.bild(crate::t_jet_bilder::zeit());
                st.sz.bild.im_panzer = false;
                let alt = st.sz.bild.fov;
                st.sz.bild.fov = fov * core::f64::consts::PI / 180.0;
                // (the history and the exposure settle on the way, before the first one kept)
                for k in 0..BILDER + 20 {
                    let z = (k as f64 - 0.5 * BILDER as f64) * schritt;
                    st.sz.bild.ansicht = ansicht(a(weg, y, z), a(b.x, 1.3, z * 0.98));
                    let img = st.bild_lesen(0)?;
                    if k >= 20 {
                        f.fehler += u32::from(!speichern(dir, &format!("eckenfahrt_{name}_{zustand}_{wie}_{:02}", k - 20), &img, w, h));
                    }
                }
                st.sz.bild.fov = alt;
            }
        }
        stellen(&mut st, n, PLATZ[0] - 120.0, 0.0, None);
    }
    Ok(f.fehler)
}

pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur")?.split(',').map(String::from).collect();
    if !nur.iter().all(|n| n.starts_with("ecken_") || n.starts_with("eckenfahrt_") || n.starts_with("eckenlage_") || n == "eckenalle") {
        return None;
    }
    Some(match folge(dir.trim_end_matches(['/', '\\']), &nur) {
        Ok(n) => i32::from(n > 0),
        Err(e) => {
            out(&format!("game2 --munster-bilder: {e}\n"));
            1
        }
    })
}
