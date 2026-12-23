// t_faltbruecke_bilder -- (Munster, water) the ribbon bridges in pictures: game2 --munster-bilder DIR --nur faltbruecke..  [--art irb]
//
//   stellen     puts the player where something begins (the window script: t_schwimmbruecke_bilder.rs, `cmd 89 N` behind its kinds): N 0 in a lorry
//               on its place, 1 in it down at the water, the link still on it, 2 in the boat before a link afloat, 3 in the boat at the ferry, with
//               the Leopard 2 on it; 10 more: the other nation's
//   bilder      the pictures without the window: the row on the bank, the link sliding off, unfolding, the boat pushing it, the ferry while it is
//               built, at the ramp, with the tank on it over the river

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::arten::Art;
use game2_core::faltbruecke::ZUEGE;
use game2_core::fluss;
use game2_core::spiel::{Eingabe, Spiel};
use physics::Vec3;

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_faltbruecke::wer;
use crate::t_jet_bilder::{zeit, Foto};
use crate::t_schwimmbruecke::{aufs_wasser, bis, einsteigen, fahren, glied, lauf, panzer, wo, OST};
use crate::t_schwimmbruecke_bilder::{hin, leopard, weiter};

const WEST: f64 = 0.5 * core::f64::consts::PI;
/// how long a ferry may take to be built (s)
const BAU: f64 = 600.0;

fn faehre_fertig(s: &Spiel) -> bool {
    s.gefecht.as_ref().is_some_and(|g| g.schwimm.faehren.first().is_none_or(|f| f.fertig))
}

/// a lorry backs down the ramp until its link can go
fn hinunter(s: &mut Spiel, k: usize) -> Result<(), String> {
    let r = fluss::RAMPEN[0].0;
    hin(s, k, r[0] - 8.0, r[1], WEST);
    einsteigen(s, k);
    lauf(s, 60, &Eingabe::default());
    for _ in 0..45 * 60 {
        if s.gefecht.as_ref().is_some_and(|g| g.wurf_bereit(&s.sim, k)) {
            bis(s, 5.0, &Eingabe { bremse: true, ..Eingabe::default() }, |s| panzer(s, k).fahrt.abs() < 0.05);
            return Ok(());
        }
        let v = -panzer(s, k).tempo(&s.sim);
        s.tick(&Eingabe { vor: if v < 1.4 { -0.5 } else { 0.0 }, bremse: v > 2.0, ..Eingabe::default() });
    }
    Err(String::from("der Lastwagen kommt nicht tief genug ins Wasser"))
}

pub fn stellen(s: &mut Spiel, wie: usize) -> Result<(), String> {
    let zug = ZUEGE.get(wie / 10).ok_or("so viele Arten gibt es nicht")?;
    let (l, g, boot) = wer(zug, s);
    let (Some(&a), Some(&b)) = (l.first(), g.first()) else { return Err(format!("{} steht nicht am Ufer", zug.laster.datei())) };
    let ruhe = Eingabe::default();
    if s.gefecht.as_ref().is_some_and(|g| !g.schwimm.kupplungen.is_empty() || g.schwimm.plan.is_some() || !g.schwimm.faehren.is_empty() || g.traegt_glied(a).is_none()) {
        s.tick(&Eingabe { zuruecksetzen: true, ..ruhe });
        lauf(s, 60, &ruhe);
    }
    match wie % 10 {
        0 => einsteigen(s, a),
        1 => hinunter(s, a)?,
        2 => {
            // (off its lorry: from the hand of the pictures)
            hinunter(s, a)?;
            s.tick(&Eingabe { arbeit: true, bremse: true, ..ruhe });
            bis(s, 40.0, &Eingabe { bremse: true, ..ruhe }, |s| glied(s, b).offen).ok_or("das Glied klappt nicht auf")?;
            // (its bow a metre from the link's side: farther down the bank is too near for its stern)
            let weit = panzer(s, b).bau.ponton.as_ref().map_or(0.0, |a| a.umriss[0]) + panzer(s, boot).bau.halb.z + 1.0;
            aufs_wasser(s, boot, wo(s, b).x, wo(s, b).z + weit, 0.0);
            einsteigen(s, boot);
        }
        _ => {
            einsteigen(s, boot);
            s.tick(&Eingabe { waffe: Some(0), ..ruhe });
            bis(s, BAU, &ruhe, faehre_fertig).ok_or("die Fähre wird nicht fertig")?;
            auf_die_faehre(s, &g)?;
            einsteigen(s, boot);
        }
    }
    lauf(s, 60, &ruhe);
    Ok(())
}

/// the Leopard 2 from the bank onto the middle of the ferry
fn auf_die_faehre(s: &mut Spiel, g: &[usize]) -> Result<(), String> {
    let r = fluss::RAMPEN[0].0;
    let p = leopard(s)?;
    hin(s, p, r[0] - 12.0, r[1], OST);
    einsteigen(s, p);
    let m = wo(s, g[g.len() / 2]);
    if !fahren(s, p, &[[r[0], r[1]], [r[0] + 16.0, r[1]], [m.x, m.z]], 2.2, 60.0, |_| {}) {
        return Err(format!("der Leopard 2 kommt nicht auf die Fähre (x = {:.1})", wo(s, p).x));
    }
    lauf(s, 180, &Eingabe { bremse: true, ..Eingabe::default() });
    Ok(())
}

pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur")?.split(',').map(String::from).collect();
    if !nur.iter().all(|n| n.starts_with("faltbruecke")) {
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

fn folge(dir: &str, nur: &[String]) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let datei = crate::arg("--art").unwrap_or_else(|| String::from(ZUEGE[0].glied.datei()));
    let nr = ZUEGE.iter().position(|z| z.glied.datei() == datei).ok_or_else(|| format!("{datei} ist kein Glied einer Faltbrücke"))?;
    let zug = &ZUEGE[nr];
    let mut f = Foto { dir, nur: Some(nur), w, h, fehler: 0 };
    let ruhe = Eingabe::default();
    lauf(&mut st.s, 60, &ruhe);
    let name = |x: &str| format!("faltbruecke_{datei}_{x}");
    let ueber = |x: f64, y: f64, z: f64| Vec3::new(x, fluss::SPIEGEL + y, z);
    let (l, g, boot) = wer(zug, &st.s);
    let (a, b) = (*l.first().ok_or("kein Lastwagen am Ufer")?, *g.first().ok_or("kein Glied am Ufer")?);
    if f.will(&name("1_ufer")) {
        let (o, e) = (wo(&st.s, a), wo(&st.s, l[l.len() - 1]));
        let m = (o + e) * 0.5;
        f.von(&mut st, &name("1_ufer"), Vec3::new(m.x + 13.0, m.y + 4.6, m.z + 15.0), Vec3::new(m.x, m.y + 1.6, m.z), 58.0)?;
        f.von(&mut st, &name("1_ufer_hinten"), Vec3::new(o.x - if zug.laster == Art::KrazPmp { -14.0 } else { 14.0 }, o.y + 3.4, o.z + 9.0), Vec3::new(o.x, o.y + 1.8, o.z), 50.0)?;
        let k = wo(&st.s, boot);
        f.von(&mut st, &name("1_boot"), ueber(k.x + 7.0, 2.6, k.z - 6.0), ueber(k.x, 0.6, k.z), 50.0)?;
    }
    if f.will(&name("2_ab")) || f.will(&name("3_auf")) || f.will(&name("4_boot")) {
        hinunter(&mut st.s, a)?;
        let o = wo(&st.s, a);
        let halt = Eingabe { bremse: true, ..ruhe };
        let blick = |st: &mut Studio, f: &mut Foto, n: &str| {
            let m = wo(&st.s, b);
            f.von(st, &name(n), ueber(m.x + 8.0, 4.0, m.z + 13.0), ueber(0.5 * (m.x + o.x) + 1.5, 1.6, m.z), 55.0)
        };
        blick(&mut st, &mut f, "2_ab0")?;
        st.tick(&Eingabe { arbeit: true, ..halt }, zeit())?;
        for (k, t) in [2.6, 1.6, 1.4].into_iter().enumerate() {
            weiter(&mut st, t, &halt)?;
            blick(&mut st, &mut f, &format!("2_ab{}", k + 1))?;
        }
        for (k, t) in [3.2, 3.0, 8.0].into_iter().enumerate() {
            weiter(&mut st, t, &halt)?;
            blick(&mut st, &mut f, &format!("3_auf{}", k + 1))?;
        }
    }
    if f.will(&name("4_boot")) {
        stellen(&mut st.s, 10 * nr + 2)?;
        for _ in 0..20 * 60 {
            if st.s.gefecht.as_ref().and_then(|g| g.kandidat(&st.s.sim, boot)).is_some_and(|k| k.2 == game2_core::schwimmbruecke::Lage::Bereit) {
                break;
            }
            st.s.tick(&Eingabe { vor: 0.3, ..ruhe });
        }
        st.tick(&Eingabe { kuppeln: true, ..ruhe }, zeit())?;
        weiter(&mut st, 8.0, &ruhe)?;
        weiter(&mut st, 9.0, &Eingabe { seite: 1.0, laufen: true, ..ruhe })?;
        let o = wo(&st.s, b);
        f.von(&mut st, &name("4_boot_schiebt"), ueber(o.x + 12.0, 4.4, o.z + 15.0), ueber(o.x, 0.6, o.z + 3.0), 52.0)?;
        f.sitz(&mut st, &name("4_boot_sitz"), 0)?;
        f.sitz(&mut st, &name("4_boot_aussen"), 2)?;
    }
    if f.will(&name("5_bau")) || f.will(&name("6_faehre")) || f.will(&name("7_fahrt")) {
        einsteigen(&mut st.s, boot);
        st.s.tick(&Eingabe { zuruecksetzen: true, ..ruhe });
        lauf(&mut st.s, 60, &ruhe);
        einsteigen(&mut st.s, boot);
        st.s.tick(&Eingabe { waffe: Some(0), ..ruhe });
        let r = fluss::RAMPEN[0].0;
        if f.will(&name("5_bau")) {
            for (k, t) in [62.0, 90.0, 95.0].into_iter().enumerate() {
                weiter(&mut st, t, &ruhe)?;
                f.von(&mut st, &name(&format!("5_bau{}", k + 1)), ueber(r[0] - 22.0, 22.0, r[1] + 52.0), ueber(r[0] + 14.0, 0.0, r[1] + 2.0), 58.0)?;
            }
        }
        bis(&mut st.s, BAU, &ruhe, faehre_fertig).ok_or("die Fähre wird nicht fertig")?;
        auf_die_faehre(&mut st.s, &g)?;
        einsteigen(&mut st.s, boot);
        weiter(&mut st, 1.0, &ruhe)?;
        let m = wo(&st.s, g[1]);
        f.von(&mut st, &name("6_faehre_ufer"), ueber(m.x - 21.0, 5.0, m.z + 17.0), ueber(m.x - 2.0, 1.2, m.z), 52.0)?;
        f.von(&mut st, &name("6_faehre_rampe"), ueber(m.x - 21.0, 3.4, m.z + 3.0), ueber(m.x, 1.0, m.z), 55.0)?;
        st.tick(&Eingabe { auf: true, ..ruhe }, zeit())?;
        weiter(&mut st, 9.0, &ruhe)?;
        weiter(&mut st, 20.0, &Eingabe { seite: 1.0, laufen: true, ..ruhe })?;
        let m = wo(&st.s, g[1]);
        f.von(&mut st, &name("7_fahrt"), ueber(m.x + 17.0, 3.4, m.z + 19.0), ueber(m.x, 1.2, m.z + 2.0), 52.0)?;
        f.von(&mut st, &name("7_fahrt_oben"), ueber(m.x + 2.0, 32.0, m.z + 24.0), ueber(m.x, 0.0, m.z + 2.0), 45.0)?;
        f.sitz(&mut st, &name("7_fahrt_sitz"), 0)?;
        f.sitz(&mut st, &name("7_fahrt_aussen"), 2)?;
    }
    Ok(f.fehler)
}
