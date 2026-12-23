// t_schwimmbruecke_bilder -- (Munster, water) floating bridges in pictures: game2 --munster-bilder DIR --nur schwimmbruecke..  [--art amphibie_m3]
//
//   stellen     puts the player where something begins (the window script: app.rs, `cmd 89 N`): N 0 in a link at the head of the ramp, 1 afloat beside
//               another one, close enough to couple, 2 in a Leopard 2 before the finished bridge, 3 in a link of a ferry with the Leopard 2 on it;
//               10 more: the second kind of brueckenbau::STEHEN, and so on; behind them the ribbon bridges (t_faltbruecke_bilder.rs)
//   bilder      the pictures without the window: the row on the bank, down the ramp, the floats folding out, two coupling, the ferry, the bridge while
//               it is built, whole, with the tank on it: from above, from the bank, from the eye of one who stands on it, from the tank

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::arten::Art;
use game2_core::brueckenbau::STEHEN;
use game2_core::fluss;
use game2_core::spiel::{Eingabe, Spiel};
use physics::Vec3;

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_jet_bilder::{zeit, Foto};
use crate::t_schwimmbruecke::{aufs_wasser, bis, einsteigen, fahren, glied, lauf, panzer, wo, OST};

const Z: f64 = 655.0;

fn alle(s: &Spiel, art: Art) -> Vec<usize> {
    s.gefecht.as_ref().map_or(Vec::new(), |g| (0..g.panzer.len()).filter(|&k| g.panzer[k].bau.art == art).collect())
}

pub(crate) fn leopard(s: &Spiel) -> Result<usize, String> {
    alle(s, Art::Leopard).first().copied().ok_or_else(|| String::from("kein Leopard 2"))
}

pub(crate) fn hin(s: &mut Spiel, k: usize, x: f64, z: f64, gier: f64) {
    let y = s.karte.as_ref().map_or(fluss::UFER_Y, |k| k.hoehe(x, z)) + 0.05;
    if let Some(g) = s.gefecht.as_mut() {
        g.umsetzen(&mut s.sim, k, Vec3::new(x, y, z), gier);
    }
}

/// where the river's edge is on the line, on the west or the east bank
fn ufer(s: &Spiel, west: bool) -> f64 {
    let nass = |x: f64| s.karte.as_ref().is_some_and(|k| k.hoehe(x, Z) < fluss::SPIEGEL);
    (0..160).map(|k| if west { 945.0 - 0.5 * k as f64 } else { 945.0 + 0.5 * k as f64 }).find(|&x| !nass(x)).unwrap_or(945.0)
}

fn gekoppelt(s: &Spiel) -> bool {
    s.gefecht.as_ref().is_some_and(|g| g.schwimm.kupplungen.iter().any(|q| q.gelenk.is_some()))
}

pub fn stellen(s: &mut Spiel, wie: usize) -> Result<(), String> {
    if wie >= 10 * STEHEN.len() {
        return crate::t_faltbruecke_bilder::stellen(s, wie - 10 * STEHEN.len());
    }
    let art = STEHEN.get(wie / 10).ok_or("so viele Arten gibt es nicht")?.0;
    let m = alle(s, art);
    let (Some(&a), Some(&b)) = (m.first(), m.get(1)) else { return Err(format!("{} steht nicht am Ufer", art.datei())) };
    let ruhe = Eingabe::default();
    // (what the one before left: every link back on its place)
    if s.gefecht.as_ref().is_some_and(|g| !g.schwimm.kupplungen.is_empty() || g.schwimm.plan.is_some()) {
        s.tick(&Eingabe { zuruecksetzen: true, ..ruhe });
        lauf(s, 60, &ruhe);
    }
    let r = fluss::RAMPEN[2].0;
    let w = ufer(s, true);
    let teilung = panzer(s, a).bau.ponton.as_ref().map_or(0.0, |p| p.teilung);
    match wie % 10 {
        0 => {
            hin(s, a, r[0] - 12.0, r[1], OST);
            einsteigen(s, a);
        }
        // (the EFA lies along the bridge: two of them couple end to end, one alone is the ferry)
        1 if art == Art::Efa => {
            aufs_wasser(s, a, 930.0, Z, OST);
            aufs_wasser(s, b, 930.0 + teilung + 1.2, Z + 0.7, OST + 0.04);
            einsteigen(s, b);
        }
        3 if art == Art::Efa => {
            let x = w + 0.5 * teilung + 2.6;
            aufs_wasser(s, a, x, Z, OST);
            einsteigen(s, a);
            lauf(s, 60, &ruhe);
            s.tick(&Eingabe { auf: true, ..ruhe });
            bis(s, 60.0, &ruhe, |s| glied(s, a).rampen[1].liegt() && glied(s, a).rampen[0].ausgelegt()).ok_or("die Rampen liegen nicht")?;
            let l = leopard(s)?;
            hin(s, l, w - 24.0, Z, OST);
            einsteigen(s, l);
            if !fahren(s, l, &[[w - 10.0, Z], [x, Z]], 1.6, 70.0, |_| {}) {
                return Err(String::from("der Leopard 2 kommt nicht auf die Fähre"));
            }
            lauf(s, 120, &Eingabe { bremse: true, ..ruhe });
            einsteigen(s, a);
        }
        1 => {
            aufs_wasser(s, a, 942.0, Z, 0.0);
            aufs_wasser(s, b, 942.0 + teilung + 1.2, Z + 0.7, 0.08);
            einsteigen(s, b);
        }
        2 => {
            let ich = *m.last().unwrap_or(&a);
            einsteigen(s, ich);
            s.tick(&Eingabe { waffe: Some(0), ..ruhe });
            bis(s, 700.0, &ruhe, |s| s.gefecht.as_ref().and_then(|g| g.schwimm.plan.as_ref()).is_none_or(|p| p.fertig)).ok_or("die Brücke wird nicht fertig")?;
            let l = leopard(s)?;
            hin(s, l, w - 26.0, Z, OST);
            einsteigen(s, l);
        }
        _ => {
            aufs_wasser(s, a, w + 8.4, Z, 0.0);
            aufs_wasser(s, b, w + 8.4 + teilung + 0.6, Z, 0.0);
            einsteigen(s, b);
            lauf(s, 60, &ruhe);
            s.tick(&Eingabe { kuppeln: true, ..ruhe });
            bis(s, 15.0, &ruhe, gekoppelt).ok_or("die zwei koppeln nicht")?;
            s.tick(&Eingabe { auf: true, ..ruhe });
            bis(s, 40.0, &ruhe, |s| glied(s, a).liegt() && glied(s, b).ausgelegt()).ok_or("die Rampen liegen nicht")?;
            let l = leopard(s)?;
            hin(s, l, w - 22.0, Z, OST);
            einsteigen(s, l);
            if !fahren(s, l, &[[w - 10.0, Z], [w + 8.4 + 0.5 * teilung, Z]], 1.6, 60.0, |_| {}) {
                return Err(String::from("der Leopard 2 kommt nicht auf die Fähre"));
            }
            lauf(s, 120, &Eingabe { bremse: true, ..ruhe });
            einsteigen(s, b);
        }
    }
    lauf(s, 60, &ruhe);
    Ok(())
}

pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur")?.split(',').map(String::from).collect();
    if !nur.iter().all(|n| n.starts_with("schwimmbruecke")) {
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

/// the game goes on so long, its last second drawn: the spray and the ripples are there
pub(crate) fn weiter(st: &mut Studio, sekunden: f64, e: &Eingabe) -> Result<(), String> {
    let n = (sekunden * 60.0) as u32;
    lauf(&mut st.s, n.saturating_sub(60), e);
    for _ in 0..n.min(60) {
        st.tick(e, zeit())?;
    }
    Ok(())
}

fn folge(dir: &str, nur: &[String]) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let datei = crate::arg("--art").unwrap_or_else(|| String::from(STEHEN[0].0.datei()));
    let nr = STEHEN.iter().position(|x| x.0.datei() == datei).ok_or_else(|| format!("{datei} ist kein Brückenfahrzeug"))?;
    let art = STEHEN[nr].0;
    let mut f = Foto { dir, nur: Some(nur), w, h, fehler: 0 };
    let ruhe = Eingabe::default();
    lauf(&mut st.s, 60, &ruhe);
    let name = |x: &str| if nr == 0 { format!("schwimmbruecke_{x}") } else { format!("schwimmbruecke_{datei}_{x}") };
    let ueber = |x: f64, y: f64, z: f64| Vec3::new(x, fluss::SPIEGEL + y, z);
    let m = alle(&st.s, art);
    let a = *m.first().ok_or("keines steht am Ufer")?;
    if f.will(&name("1_reihe")) {
        let (o, e) = (wo(&st.s, a), wo(&st.s, m[m.len() - 1]));
        f.von(&mut st, &name("1_reihe"), Vec3::new(o.x + 17.0, o.y + 3.2, o.z + 9.0), Vec3::new(e.x + 2.0, e.y + 1.0, 0.5 * (o.z + e.z)), 55.0)?;
    }
    if f.will(&name("2_einfahrt")) || f.will(&name("3_auf")) || f.will(&name("2_schwimmt")) {
        stellen(&mut st.s, 10 * nr)?;
        let r = fluss::RAMPEN[2].0;
        let mut n = 0;
        while wo(&st.s, a).x < r[0] + 25.0 && n < 60 * 30 {
            let v = panzer(&st.s, a).tempo(&st.s.sim);
            st.tick(&Eingabe { vor: if v < 3.0 { 1.0 } else { 0.0 }, ..ruhe }, zeit())?;
            n += 1;
        }
        let o = wo(&st.s, a);
        f.von(&mut st, &name("2_einfahrt"), ueber(o.x + 9.0, 1.8, o.z + 11.0), ueber(o.x - 1.0, 0.9, o.z), 52.0)?;
        weiter(&mut st, 6.0, &Eingabe { vor: 0.7, ..ruhe })?;
        let o = wo(&st.s, a);
        f.von(&mut st, &name("2_schwimmt"), ueber(o.x + 10.0, 2.4, o.z + 10.0), ueber(o.x, 0.8, o.z), 50.0)?;
        st.tick(&Eingabe { arbeit: true, ..ruhe }, zeit())?;
        for (k, t) in [2.8, 3.0, 3.0, 5.0].into_iter().enumerate() {
            weiter(&mut st, t, &ruhe)?;
            let o = wo(&st.s, a);
            f.von(&mut st, &name(&format!("3_auf{}", k + 1)), ueber(o.x + 10.5, 4.4, o.z + 9.0), ueber(o.x, 1.2, o.z), 50.0)?;
        }
    }
    if f.will(&name("4_koppeln")) {
        stellen(&mut st.s, 10 * nr + 1)?;
        weiter(&mut st, 1.0, &ruhe)?;
        let b = m[1];
        let o = (wo(&st.s, a) + wo(&st.s, b)) * 0.5;
        f.von(&mut st, &name("4_koppeln_vorher"), ueber(o.x + 4.0, 8.5, o.z + 17.0), ueber(o.x, 0.6, o.z), 52.0)?;
        st.tick(&Eingabe { kuppeln: true, ..ruhe }, zeit())?;
        bis(&mut st.s, 15.0, &ruhe, gekoppelt).ok_or("die zwei koppeln nicht")?;
        weiter(&mut st, 1.5, &ruhe)?;
        let o = (wo(&st.s, a) + wo(&st.s, b)) * 0.5;
        f.von(&mut st, &name("4_koppeln_nachher"), ueber(o.x + 4.0, 8.5, o.z + 17.0), ueber(o.x, 0.6, o.z), 52.0)?;
        f.von(&mut st, &name("4_koppeln_fuge"), ueber(o.x + 1.2, 3.0, o.z + 6.5), ueber(o.x, 1.0, o.z), 55.0)?;
        f.sitz(&mut st, &name("4_koppeln_sitz"), 0)?;
        f.sitz(&mut st, &name("4_koppeln_aussen"), 2)?;
    }
    if f.will(&name("5_faehre")) {
        stellen(&mut st.s, 10 * nr + 3)?;
        let (b, los) = if art == Art::Efa { (a, Eingabe { vor: 1.0, ..ruhe }) } else { (m[1], Eingabe { seite: 1.0, laufen: true, ..ruhe }) };
        let o = (wo(&st.s, a) + wo(&st.s, b)) * 0.5;
        f.von(&mut st, &name("5_faehre_ufer"), ueber(o.x - 13.0, 4.5, o.z + 17.0), ueber(o.x - 1.0, 1.2, o.z), 55.0)?;
        st.tick(&Eingabe { auf: true, ..ruhe }, zeit())?;
        weiter(&mut st, 7.0, &ruhe)?;
        weiter(&mut st, 16.0, &los)?;
        let o = (wo(&st.s, a) + wo(&st.s, b)) * 0.5;
        f.von(&mut st, &name("5_faehre_fahrt"), ueber(o.x + 15.0, 3.0, o.z + 14.0), ueber(o.x, 1.4, o.z), 50.0)?;
        f.von(&mut st, &name("5_faehre_oben"), ueber(o.x + 2.0, 30.0, o.z + 20.0), ueber(o.x, 0.0, o.z), 45.0)?;
    }
    if f.will(&name("6_bau")) || f.will(&name("7_bruecke")) || f.will(&name("8_panzer")) {
        let ich = m[m.len() - 1];
        // (all of them back on their places)
        einsteigen(&mut st.s, ich);
        st.s.tick(&Eingabe { zuruecksetzen: true, ..ruhe });
        lauf(&mut st.s, 60, &ruhe);
        let (we, os, l) = (ufer(&st.s, true), ufer(&st.s, false), leopard(&st.s)?);
        let mitte = 0.5 * (we + os);
        einsteigen(&mut st.s, ich);
        st.s.tick(&Eingabe { waffe: Some(0), ..ruhe });
        if f.will(&name("6_bau")) {
            for (k, t) in [70.0, 95.0, 75.0].into_iter().enumerate() {
                weiter(&mut st, t, &ruhe)?;
                f.von(&mut st, &name(&format!("6_bau{}", k + 1)), ueber(we - 26.0, 30.0, 742.0), ueber(we + 24.0, 0.0, 672.0), 58.0)?;
            }
        }
        bis(&mut st.s, 700.0, &ruhe, |s| s.gefecht.as_ref().and_then(|g| g.schwimm.plan.as_ref()).is_none_or(|p| p.fertig)).ok_or("die Brücke wird nicht fertig")?;
        weiter(&mut st, 2.0, &ruhe)?;
        hin(&mut st.s, l, we - 26.0, Z, OST);
        einsteigen(&mut st.s, l);
        weiter(&mut st, 1.0, &ruhe)?;
        f.von(&mut st, &name("7_bruecke_oben"), ueber(mitte - 18.0, 62.0, Z + 62.0), ueber(mitte, 0.0, Z), 52.0)?;
        f.von(&mut st, &name("7_bruecke_ufer"), ueber(we - 9.0, 3.4, Z + 13.0), ueber(mitte, 0.4, Z), 58.0)?;
        f.von(&mut st, &name("7_bruecke_rampe"), ueber(we - 11.0, 3.1, Z + 4.0), ueber(we + 9.0, 0.9, Z), 55.0)?;
        f.von(&mut st, &name("7_bruecke_auge"), ueber(we + 6.0, 2.75, Z + 0.4), ueber(os, 1.2, Z), 62.0)?;
        f.von(&mut st, &name("7_bruecke_wasser"), ueber(mitte + 6.0, 1.3, Z + 21.0), ueber(mitte - 6.0, 0.8, Z), 58.0)?;
        // ---- the tank over it, in the row's own line
        let p = st.s.gefecht.as_ref().and_then(|g| g.schwimm.plan.as_ref()).map_or(Vec::new(), |p| p.wer.clone());
        let (Some(&von), Some(&bis_da)) = (p.first(), p.last()) else { return Err(String::from("keine Reihe")) };
        let (von, bis_da) = (wo(&st.s, von), wo(&st.s, bis_da));
        let linie = |x: f64| [x, von.z + (x - von.x) * (bis_da.z - von.z) / (bis_da.x - von.x)];
        let weg: Vec<[f64; 2]> = [-14.0, -4.0, 6.0, 14.0, 22.0, 30.0].into_iter().map(|d| linie(we + d)).chain([linie(mitte)]).collect();
        let da = fahren(&mut st.s, l, &weg, 3.2, 60.0, |_| {});
        if !da {
            out(&format!("FAIL der Leopard 2 kommt nicht bis zur Mitte (x = {:.1})\n", wo(&st.s, l).x));
            f.fehler += 1;
        }
        for _ in 0..40 {
            st.tick(&Eingabe { vor: 0.35, ..ruhe }, zeit())?;
        }
        let o = wo(&st.s, l);
        f.von(&mut st, &name("8_panzer_seite"), ueber(o.x + 7.0, 2.6, o.z + 19.0), ueber(o.x, 1.4, o.z), 50.0)?;
        f.von(&mut st, &name("8_panzer_oben"), ueber(o.x - 20.0, 26.0, o.z + 30.0), ueber(o.x, 0.6, o.z), 55.0)?;
        f.von(&mut st, &name("8_panzer_auge"), ueber(o.x + 17.0, 2.75, o.z - 1.7), ueber(o.x, 2.0, o.z), 55.0)?;
        f.sitz(&mut st, &name("8_panzer_sitz"), 0)?;
        f.sitz(&mut st, &name("8_panzer_aussen"), 2)?;
    }
    Ok(f.fehler)
}
