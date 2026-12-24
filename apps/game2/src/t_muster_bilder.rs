// t_muster_bilder -- (L3, B1; docs/LEISTUNG_PLAN.md) a vehicle's surfaces in pictures, to compare two bakes of it:
//
//   game2 --munster-bilder DIR --nur muster_NAME[,muster_NAME ..]     NAME (its file: abrams) on the yard's concrete, whole and as its two
//                              wrecks without smoke, each from 3, 15 and 60 m away, always the same places and the same light
//   game2 --munster-bilder DIR --nur musterreihe                      every vehicle of the yard that has wrecks, whole and as both, from 15 m
//   game2 --munster-bilder DIR --nur musterpaar_A+B                   two beside each other, whole and burnt out: does a pattern they share show?

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::panzer::{Ende, Untergang};
use game2_core::spiel::Eingabe;
use physics::{Iso, Vec3};

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::t_jet_bilder::Foto;
use crate::t_panzer::lauf;

/// where it stands: the yard's concrete, away from the rows, its front to the south
const PLATZ: [f64; 2] = [-20.0, 745.0];

fn finde(st: &Studio, datei: &str) -> Result<usize, String> {
    st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art.datei() == datei)).ok_or_else(|| format!("{datei} steht nicht auf dem Platz"))
}

fn hin(st: &mut Studio, n: usize, x: f64) {
    let o = Vec3::new(x, st.s.karte.as_ref().map_or(0.0, |k| k.hoehe(x, PLATZ[1])) + 0.05, PLATZ[1]);
    if let Some(g) = st.s.gefecht.as_mut() {
        g.umsetzen(&mut st.s.sim, n, o, 0.0);
    }
    lauf(&mut st.s, 60 * 4, &Eingabe::default());
}

/// whole, or lost an hour ago (no fire, no smoke any more)
fn ende(st: &mut Studio, n: usize, tot: Option<Ende>) {
    if let Some(p) = st.s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(n)) {
        p.schaden.ende = tot.map(|ende| Untergang { ende, seit: 3600.0, knall: false, wrack: true, turm_ab: None, stuerzt: false });
    }
}

/// the frame of its model, its half size
fn lage(st: &Studio, n: usize) -> Option<(Iso, Vec3)> {
    st.s.gefecht.as_ref().map(|g| (g.panzer[n].lage(&st.s.sim), g.panzer[n].bau.halb))
}

fn folge(dir: &str, nur: &[String]) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    let mut f = Foto { dir, nur: None, w, h, fehler: 0 };
    for name in nur.iter().filter_map(|n| n.strip_prefix("muster_")) {
        let n = finde(&st, name)?;
        for (zustand, tot) in [("heil", None), ("wrack1", Some(Ende::Beschaedigt)), ("wrack2", Some(Ende::Ausgebrannt))] {
            // (whole while it is put there: a wreck does not move)
            ende(&mut st, n, None);
            hin(&mut st, n, PLATZ[0]);
            ende(&mut st, n, tot);
            let (l, b) = lage(&st, n).ok_or("kein Fahrzeug")?;
            let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
            f.von(&mut st, &format!("muster_{name}_{zustand}_03m"), a(b.x + 3.0, 1.9, 0.55 * b.z), a(b.x, 1.35, 0.25 * b.z), 55.0)?;
            f.von(&mut st, &format!("muster_{name}_{zustand}_15m"), a(0.72 * (15.0 + b.x), 2.6, 0.69 * (15.0 + b.x)), a(0.0, 1.3, 0.0), 40.0)?;
            f.von(&mut st, &format!("muster_{name}_{zustand}_60m"), a(0.72 * (60.0 + b.x), 3.4, 0.69 * (60.0 + b.x)), a(0.0, 1.3, 0.0), 40.0)?;
        }
        ende(&mut st, n, None);
        hin(&mut st, n, PLATZ[0] - 120.0);
    }
    if nur.iter().any(|n| n == "musterreihe") {
        // (one of each kind, in the order of their names: two runs over two bakes name the same pictures)
        let alle: BTreeMap<String, usize> = st.s.gefecht.as_ref().map(|g| g.panzer.iter().enumerate().rev().map(|(i, p)| (String::from(p.bau.art.datei()), i)).collect()).unwrap_or_default();
        for (name, &n) in &alle {
            ende(&mut st, n, None);
            hin(&mut st, n, PLATZ[0]);
            let (l, b) = lage(&st, n).ok_or("kein Fahrzeug")?;
            let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
            // (a large one from farther away: all of it is in the picture)
            let w = 15.0 + b.x + 1.2 * (b.z - 4.0).max(0.0);
            for (zustand, tot) in [("heil", None), ("wrack1", Some(Ende::Beschaedigt)), ("wrack2", Some(Ende::Ausgebrannt))] {
                ende(&mut st, n, tot);
                f.von(&mut st, &format!("musterreihe_{name}_{zustand}"), a(0.72 * w, 2.6 + 0.1 * (w - 17.0), 0.69 * w), a(0.0, 1.3, 0.0), 40.0)?;
            }
            ende(&mut st, n, None);
            hin(&mut st, n, PLATZ[0] - 120.0);
        }
    }
    for paar in nur.iter().filter_map(|n| n.strip_prefix("musterpaar_")) {
        let (a, b) = paar.split_once('+').ok_or("musterpaar_A+B")?;
        let (na, nb) = (finde(&st, a)?, finde(&st, b)?);
        for (zustand, tot) in [("heil", None), ("wrack2", Some(Ende::Ausgebrannt))] {
            ende(&mut st, na, None);
            ende(&mut st, nb, None);
            hin(&mut st, na, PLATZ[0]);
            hin(&mut st, nb, PLATZ[0] - 5.5);
            ende(&mut st, na, tot);
            ende(&mut st, nb, tot);
            let (l, _) = lage(&st, na).ok_or("kein Fahrzeug")?;
            let p = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
            // (b stands on a's +x side, where the evening's sun comes from: over their decks from the front, from b's side, from behind)
            f.von(&mut st, &format!("musterpaar_{a}_{b}_{zustand}_oben"), p(2.75, 7.5, 10.5), p(2.75, 1.0, -0.5), 50.0)?;
            f.von(&mut st, &format!("musterpaar_{a}_{b}_{zustand}_seite"), p(15.0, 7.5, 4.0), p(2.75, 1.2, 0.0), 45.0)?;
            f.von(&mut st, &format!("musterpaar_{a}_{b}_{zustand}_hinten"), p(7.5, 5.0, -12.0), p(2.75, 1.0, 0.0), 50.0)?;
        }
    }
    Ok(f.fehler)
}

pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur")?.split(',').map(String::from).collect();
    if !nur.iter().all(|n| n.starts_with("muster_") || n.starts_with("musterpaar_") || n == "musterreihe") {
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
