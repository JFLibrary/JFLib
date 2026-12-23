// t_raeumen_bilder -- (Munster, military round 3) the clearing lane in pictures: game2 --munster-bilder DIR --nur raeumen..
//
//   stellen     puts a tank that clears, the player in it, onto its lane (the window script: app.rs, `cmd 90 N`): N 0 the Keiler, 1 the M1150, at the
//               line before the second field; 10 more: before the field for the plough; 20 more: the Leopard at that line in its place
//   bilder      the pictures without the window: the lane from above and from its start; for both tanks the launcher up, the rocket going, the
//               line in the air, on the ground, going off, the lane behind it, the Leopard in it; the plough at work and its furrow
//   kosten      what the mines, a line and its going off add to the GPU's time of a frame (`--nur raeumen_kosten`)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::raeumbahn as rb;
use game2_core::raeumschnur::Phase;
use game2_core::spiel::{Eingabe, Modus, Spiel};
use physics::Vec3;

use crate::bilder::{ansicht, aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_jet_bilder::{zeit, Foto};
use crate::t_panzer::{lage, lauf};

const RAEUMER: [&str; 2] = ["keiler", "m1150_abv"];

fn finde(s: &Spiel, datei: &str) -> Option<usize> {
    s.gefecht.as_ref()?.panzer.iter().position(|p| p.bau.art.datei() == datei)
}

pub fn stellen(s: &mut Spiel, wie: usize) -> Result<(), String> {
    let (k, wo) = (wie % 10 % 2, wie / 10);
    let datei = if wo == 2 { "leopard" } else { RAEUMER[k] };
    let n = finde(s, datei).ok_or_else(|| format!("{datei} steht nicht auf dem Platz"))?;
    if wo == 2 {
        // (who cleared the lane makes way)
        if let Some(r) = finde(s, RAEUMER[k]) {
            hin(s, r, rb::SPUREN[k], rb::PFLUG[0] + 34.0);
        }
    }
    hin(s, n, rb::SPUREN[k], if wo == 1 { rb::PFLUG[0] + 10.0 } else { rb::HALT });
    s.modus = Modus::ZuFuss;
    s.benutzen(&format!("panzer:{n}"));
    lauf(s, 60, &Eingabe::default());
    Ok(())
}

fn hin(s: &mut Spiel, n: usize, x: f64, z: f64) {
    let y = s.karte.as_ref().map_or(rb::PLATZ_Y, |k| k.hoehe(x, z)) + 0.05;
    if let Some(g) = s.gefecht.as_mut() {
        g.umsetzen(&mut s.sim, n, Vec3::new(x, y, z), 0.0);
    }
}

pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur")?.split(',').map(String::from).collect();
    if !nur.iter().all(|n| n.starts_with("raeumen")) {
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

fn auf(s: &Spiel, x: f64, z: f64, h: f64) -> Vec3 {
    Vec3::new(x, s.karte.as_ref().map_or(rb::PLATZ_Y, |k| k.hoehe(x, z)) + h, z)
}

/// drawn tick by tick until it is so (or forty seconds have gone)
fn bis(st: &mut Studio, e: Eingabe, mut f: impl FnMut(&Spiel) -> bool) -> Result<(), String> {
    for _ in 0..60 * 40 {
        st.tick(&e, zeit())?;
        if f(&st.s) {
            return Ok(());
        }
    }
    Err(String::from("so weit kommt es nicht"))
}

/// the same without drawing: where nothing burns or smokes
fn still(st: &mut Studio, e: Eingabe, mut f: impl FnMut(&Spiel) -> bool) -> Result<(), String> {
    for _ in 0..60 * 40 {
        st.s.tick(&e);
        if f(&st.s) {
            return Ok(());
        }
    }
    Err(String::from("so weit kommt es nicht"))
}

fn phase(s: &Spiel) -> Option<(Phase, f64)> {
    s.gefecht.as_ref()?.raeumen.leinen.last().map(|l| (l.phase, l.seit))
}

/// a picture between two places over the ground [x, z, how high]
fn vom_boden(f: &mut Foto, st: &mut Studio, name: &str, auge: [f64; 3], ziel: [f64; 3], fov: f64) -> Result<(), String> {
    let (a, b) = (auf(&st.s, auge[0], auge[1], auge[2]), auf(&st.s, ziel[0], ziel[1], ziel[2]));
    f.von(st, name, a, b, fov)
}

/// what the picture of the lane costs (`--nur raeumen_kosten`): over the second field with its mines and without them, with a line over it, while
/// it goes off; the quarter of the frames that took least
fn kosten(st: &mut Studio) -> Result<(), String> {
    let (ruhe, halten) = (Eingabe::default(), Eingabe { schnur: true, ..Eingabe::default() });
    stellen(&mut st.s, 0)?;
    let x = rb::SPUREN[0];
    let (auge, ziel) = (auf(&st.s, x + 5.0, rb::SCHNUR[0] + 5.0, 2.6), auf(&st.s, x, rb::SCHNUR[0] - 14.0, 0.0));
    st.sz.bild.im_panzer = false;
    let ts = st.dev.create_timestamps(2).map_err(|e| format!("{e}"))?;
    let messen = |st: &mut Studio, e: &Eingabe, n: usize| -> Result<Vec<f64>, String> {
        let mut je = Vec::new();
        for k in 0..n {
            st.s.tick(e);
            st.bild(zeit());
            st.sz.bild.im_panzer = false;
            st.sz.bild.ansicht = ansicht(auge, ziel);
            let t = st.off.frame_gpu(&st.dev, &mut st.sz, &ts).map_err(|e| format!("{e}"))?;
            if k >= 6 {
                je.push(t);
            }
        }
        Ok(je)
    };
    let viertel = |mut v: Vec<f64>| {
        v.sort_unstable_by(f64::total_cmp);
        v.get(v.len() / 4).copied().unwrap_or(0.0)
    };
    let (mut mit, mut ohne) = (Vec::new(), Vec::new());
    for _ in 0..6 {
        mit.extend(messen(st, &ruhe, 30)?);
        let weg = st.s.gefecht.as_mut().map(|g| {
            g.raeumen.stand += 1;
            core::mem::take(&mut g.raeumen.minen)
        });
        ohne.extend(messen(st, &ruhe, 30)?);
        if let (Some(g), Some(m)) = (st.s.gefecht.as_mut(), weg) {
            g.raeumen.stand += 1;
            g.raeumen.minen = m;
        }
    }
    still(st, halten, |s| phase(s).is_some())?;
    still(st, ruhe, |s| phase(s).is_some_and(|p| p.1 > 1.5))?;
    let luft = messen(st, &ruhe, 60)?;
    still(st, ruhe, |s| phase(s).is_some_and(|p| matches!(p.0, Phase::Zuendung(_))))?;
    let knall = messen(st, &ruhe, 120)?;
    let teuerstes = knall.iter().copied().fold(0.0, f64::max);
    crate::out(&format!("  die Räumbahn, GPU: mit Minen {:.2} ms, ohne {:.2}; eine Schnur in der Luft {:.2}; Zündung {:.2}, das teuerste Bild {teuerstes:.2}\n", viertel(mit), viertel(ohne), viertel(luft), viertel(knall)));
    Ok(())
}

fn folge(dir: &str, nur: &[String]) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let mut f = Foto { dir, nur: Some(nur), w, h, fehler: 0 };
    let ruhe = Eingabe::default();
    lauf(&mut st.s, 60, &ruhe);
    // ---- the lane itself
    if f.will("raeumen_bahn") {
        let a = |x: f64, z: f64, h: f64| auf(&st.s, x, z, h);
        let v = [("start", a(rb::X, rb::STAND_Z + 26.0, 3.4), a(rb::X, rb::START - 30.0, 1.5), 62.0), ("stand", a(rb::X + 20.0, rb::STAND_Z - 12.0, 2.6), a(rb::X, rb::STAND_Z, 1.6), 58.0),
            ("feld1", a(rb::X + 4.0, rb::PFLUG[0] + 7.0, 2.2), a(rb::X - 3.0, rb::PFLUG[1] + 8.0, 0.0), 60.0), ("feld2", a(rb::X - 5.0, rb::SCHNUR[0] + 8.0, 2.2), a(rb::X + 3.0, rb::SCHNUR[1] + 8.0, 0.0), 60.0),
            ("minen", a(rb::X + 1.5, rb::PFLUG[0] + 0.8, 1.3), a(rb::X - 1.5, rb::PFLUG[0] - 6.0, 0.0), 55.0), ("ziel", a(rb::X + 10.0, rb::SCHNUR[1] - 4.0, 3.0), a(rb::X, rb::ZIEL, 1.5), 62.0),
            ("oben", Vec3::new(rb::X + 62.0, 92.0, rb::PLATZ[1] + 70.0), a(rb::X, rb::PLATZ[1] - 8.0, 0.0), 74.0)];
        for (n, auge, ziel, fov) in v {
            f.von(&mut st, &format!("raeumen_bahn_{n}"), auge, ziel, fov)?;
        }
    }
    if f.will("raeumen_kosten") {
        kosten(&mut st)?;
    }
    for (k, datei) in RAEUMER.into_iter().enumerate() {
        let x = rb::SPUREN[k];
        let aussen = if k == 0 { -1.0 } else { 1.0 };
        let schnur = format!("raeumen_{datei}_schnur");
        if f.will(&schnur) {
            let n = |x: &str| format!("{schnur}_{x}");
            stellen(&mut st.s, k)?;
            st.s.tick(&Eingabe { platz: Some(2), ..ruhe });
            let halten = Eingabe { schnur: true, ..ruhe };
            // (the seat's own view, what the player reads and sees)
            still(&mut st, halten, |s| s.panzer().is_some_and(|p| p.schnur_bereit() > 0.93))?;
            bis(&mut st, halten, |s| s.panzer().is_some_and(|p| p.schnur_bereit() > 0.985))?;
            let l = lage(&st.s);
            let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
            f.von(&mut st, &n("1_werfer"), a(5.6, 4.8, -8.4), a(0.2, 2.6, -1.2), 52.0)?;
            bis(&mut st, halten, |s| phase(s).is_some_and(|p| p.1 > 0.12))?;
            f.von(&mut st, &n("2_start"), a(9.0, 3.2, -11.0), a(0.0, 4.6, 3.0), 60.0)?;
            bis(&mut st, ruhe, |s| phase(s).is_some_and(|p| p.1 > 1.1))?;
            f.von(&mut st, &n("3_flug"), a(22.0, 2.4, -17.0), a(0.0, 8.0, 26.0), 66.0)?;
            bis(&mut st, ruhe, |s| phase(s).is_some_and(|p| p.1 > 2.5))?;
            vom_boden(&mut f, &mut st, &n("4_bogen"), [x + 44.0 * aussen, rb::HALT + 2.0, 3.0], [x, rb::SCHNUR[0] - 14.0, 9.0], 74.0)?;
            still(&mut st, ruhe, |s| phase(s).is_some_and(|p| matches!(p.0, Phase::Liegt(_))))?;
            bis(&mut st, ruhe, |s| phase(s).is_some_and(|p| matches!(p.0, Phase::Liegt(t) if t < 5.6)))?;
            vom_boden(&mut f, &mut st, &n("5_liegt"), [x + 5.0, rb::SCHNUR[0] + 5.0, 2.6], [x, rb::SCHNUR[0] - 14.0, 0.0], 62.0)?;
            still(&mut st, ruhe, |s| phase(s).is_some_and(|p| matches!(p.0, Phase::Liegt(t) if t < 0.2)))?;
            bis(&mut st, ruhe, |s| phase(s).is_some_and(|p| matches!(p.0, Phase::Zuendung(t) if t > 26.0)))?;
            vom_boden(&mut f, &mut st, &n("6_zuendung"), [x + 34.0 * aussen, rb::HALT + 16.0, 5.0], [x, rb::SCHNUR[0] - 14.0, 4.0], 70.0)?;
            bis(&mut st, ruhe, |s| phase(s).is_none())?;
            vom_boden(&mut f, &mut st, &n("7_ende"), [x + 34.0 * aussen, rb::HALT + 16.0, 5.0], [x, rb::SCHNUR[0] - 14.0, 4.0], 70.0)?;
            for _ in 0..60 * 7 {
                st.tick(&ruhe, zeit())?;
            }
            vom_boden(&mut f, &mut st, &n("8_gasse"), [x + 3.0, rb::SCHNUR[0] + 7.0, 4.4], [x, rb::SCHNUR[0] - 22.0, 0.0], 62.0)?;
            stellen(&mut st.s, 20 + k)?;
            still(&mut st, Eingabe { vor: 0.5, ..ruhe }, |s| lage(s).pos.z < rb::SCHNUR[0] - 18.0)?;
            bis(&mut st, Eingabe { vor: 0.5, ..ruhe }, |s| lage(s).pos.z < rb::SCHNUR[0] - 22.0)?;
            vom_boden(&mut f, &mut st, &n("9_leopard"), [x + 9.0, rb::SCHNUR[1] + 4.0, 2.6], [x, rb::SCHNUR[0] - 20.0, 1.0], 58.0)?;
        }
        let pflug = format!("raeumen_{datei}_pflug");
        if f.will(&pflug) {
            let n = |x: &str| format!("{pflug}_{x}");
            stellen(&mut st.s, 10 + k)?;
            st.tick(&Eingabe { arbeit: true, waffe: Some(0), ..ruhe }, zeit())?;
            lauf(&mut st.s, 60 * 5, &Eingabe { vor: 1.0, ..ruhe });
            st.tick(&Eingabe { arbeit: true, ..ruhe }, zeit())?;
            still(&mut st, Eingabe { vor: 0.5, ..ruhe }, |s| lage(s).pos.z < rb::PFLUG[0] - 12.0)?;
            bis(&mut st, Eingabe { vor: 0.5, ..ruhe }, |s| lage(s).pos.z < rb::PFLUG[0] - 17.0)?;
            let l = lage(&st.s);
            let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
            f.von(&mut st, &n("1_vorn"), a(5.6, 2.6, 11.0), a(0.0, 0.7, 3.6), 54.0)?;
            f.von(&mut st, &n("2_furche"), a(4.6, 4.4, -15.0), a(0.0, 0.0, 1.0), 60.0)?;
            f.von(&mut st, &n("3_seite"), a(9.5, 1.7, 5.0), a(0.0, 1.0, 1.4), 58.0)?;
        }
    }
    Ok(f.fehler)
}
