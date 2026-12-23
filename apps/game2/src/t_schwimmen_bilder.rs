// t_schwimmen_bilder -- (Munster, water) the vehicles that swim in pictures: game2 --munster-bilder DIR --nur schwimmen[_NAME]
//
//   stellen     puts one of them at the river, the player in it (the window script: app.rs, `cmd 92 N`): N its number in `REIHE`, at the head of the
//               ramp, dry and not ready; 10 more: ready; 20 more: afloat in the middle of the river, ready; 30 more: afloat, not ready
//   bilder      the pictures without the window, of each: ready on the paved place, down the ramp, afloat from the side and from behind, the
//               driver's own view, out of the water on the other bank; the row of them on their place; one that is not ready goes down
//   kosten      what one afloat adds to the GPU's time of a frame (`--nur schwimmen_kosten`)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::fluss::{uferplatz, PLATZ, RAMPEN, RAMPE_L, SPIEGEL};
use game2_core::spiel::{Eingabe, Modus, Spiel};
use physics::{Iso, Vec3};

use crate::bilder::{ansicht, aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_jet_bilder::{zeit, Foto};
use crate::t_panzer::{lage, lauf};

pub const REIHE: [&str; 8] = ["fuchs", "acv", "viking", "btr_82a", "btr_4", "bmp_3", "bmp_2", "vbl"];

const OST: f64 = -0.5 * core::f64::consts::PI;
const RUHE: Eingabe = crate::t_jet::NICHTS;

fn finde(s: &Spiel, datei: &str) -> Option<usize> {
    s.gefecht.as_ref()?.panzer.iter().position(|p| p.bau.art.datei() == datei)
}

/// there, its front so, its rear car (if it has one) behind it
fn hin(s: &mut Spiel, n: usize, o: Vec3, gier: f64) {
    if let Some(g) = s.gefecht.as_mut() {
        let hinten = g.hinterer(n).map(|h| (h, game2_core::glied::dahinter(&g.panzer[n].bau, &g.panzer[h].bau, o, gier)));
        g.umsetzen(&mut s.sim, n, o, gier);
        if let Some((h, o)) = hinten {
            g.umsetzen(&mut s.sim, h, o, gier);
        }
    }
}

fn boden(s: &Spiel, x: f64, z: f64, h: f64) -> Vec3 {
    Vec3::new(x, s.karte.as_ref().map_or(SPIEGEL, |k| k.hoehe(x, z)) + h, z)
}

fn bereit(s: &mut Spiel, soll: bool) {
    if s.panzer().is_some_and(|p| p.schwimmen.bereit != soll) {
        s.tick(&Eingabe { hinlegen: true, ..RUHE });
    }
    lauf(s, 60 * 15, &RUHE);
}

pub fn stellen(s: &mut Spiel, wie: usize) -> Result<(), String> {
    let datei = REIHE[wie % 10 % REIHE.len()];
    let n = finde(s, datei).ok_or_else(|| format!("{datei} steht nicht auf dem Platz"))?;
    let (o, _) = RAMPEN[1];
    let p = boden(s, o[0] - 13.0, o[1], 0.05);
    hin(s, n, p, OST);
    s.modus = Modus::ZuFuss;
    s.benutzen(&format!("panzer:{n}"));
    s.tick(&Eingabe { platz: Some(0), ..RUHE });
    lauf(s, 60, &RUHE);
    bereit(s, matches!(wie / 10, 1 | 2));
    if wie / 10 >= 2 {
        hin(s, n, Vec3::new(945.0, SPIEGEL - 1.25, 628.0), OST);
        lauf(s, 60 * 4, &RUHE);
    }
    Ok(())
}

pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur")?.split(',').map(String::from).collect();
    if !nur.iter().all(|n| n.starts_with("schwimmen")) {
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

/// drives on, drawn, until it is there (or half a minute has gone)
fn bis(st: &mut Studio, ziel: [f64; 2], tempo: f64, mut f: impl FnMut(&Iso) -> bool) -> Result<(), String> {
    for k in 0..60 * 30 {
        let e = crate::t_schwimmen::nach_mir(&st.s, ziel, tempo);
        // (the last part of the way is drawn: the wake and the spray grow)
        if k % 2 == 0 {
            st.tick(&e, zeit())?;
        } else {
            st.s.tick(&e);
        }
        if f(&lage(&st.s)) {
            return Ok(());
        }
    }
    let l = lage(&st.s);
    Err(format!("es kommt nicht nach {ziel:?}, sondern steht bei {:.0}, {:.0}", l.pos.x, l.pos.z))
}

fn kosten(st: &mut Studio) -> Result<(), String> {
    stellen(&mut st.s, 23)?;
    let ts = st.dev.create_timestamps(2).map_err(|e| format!("{e}"))?;
    let viertel = |mut v: Vec<f64>| {
        v.sort_unstable_by(f64::total_cmp);
        v.get(v.len() / 4).copied().unwrap_or(0.0)
    };
    let mut je = [Vec::new(), Vec::new()];
    for runde in 0..8 {
        // (the same view, once with it in the picture and once with it gone to the yard)
        let n = finde(&st.s, REIHE[3]).ok_or("weg")?;
        let da = runde % 2 == 0;
        let o = if da { Vec3::new(945.0, SPIEGEL - 1.25, 628.0) } else { boden(&st.s, 0.0, 700.0, 0.05) };
        hin(&mut st.s, n, o, OST);
        for k in 0..90 {
            st.s.tick(&Eingabe { vor: 1.0, ..RUHE });
            st.bild(zeit());
            st.sz.bild.im_panzer = false;
            st.sz.bild.ansicht = ansicht(Vec3::new(938.0, SPIEGEL + 4.0, 614.0), Vec3::new(948.0, SPIEGEL, 628.0));
            let t = st.off.frame_gpu(&st.dev, &mut st.sz, &ts).map_err(|e| format!("{e}"))?;
            if k >= 40 {
                je[usize::from(!da)].push(t);
            }
        }
    }
    let [mit, ohne] = je;
    out(&format!("  am Fluss, GPU: mit einem schwimmenden Fahrzeug {:.2} ms, ohne {:.2}\n", viertel(mit), viertel(ohne)));
    Ok(())
}

fn folge(dir: &str, nur: &[String]) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let mut f = Foto { dir, nur: Some(nur), w, h, fehler: 0 };
    lauf(&mut st.s, 60, &RUHE);
    if f.will("schwimmen_reihe") {
        let (a, b) = (uferplatz(1).0, uferplatz(13).0);
        let (auge, ziel, platz) = (boden(&st.s, a.x + 17.0, a.z - 9.0, 4.0), boden(&st.s, b.x, b.z - 40.0, 0.5), boden(&st.s, 870.0, 590.0, 0.0));
        f.von(&mut st, "schwimmen_reihe", auge, ziel, 56.0)?;
        f.von(&mut st, "schwimmen_reihe_oben", Vec3::new(PLATZ[0] + 60.0, 40.0, 700.0), platz, 60.0)?;
    }
    if f.will("schwimmen_kosten") {
        kosten(&mut st)?;
    }
    let (rampe, drueben) = (RAMPEN[1].0, RAMPEN[3].0);
    for (k, datei) in REIHE.into_iter().enumerate() {
        let name = |x: &str| format!("schwimmen_{datei}_{x}");
        if !["1_bereit", "2_einfahrt", "3_mitte", "4_heck", "5_fahrer", "6_ausfahrt"].iter().any(|x| f.will(&name(x))) || finde(&st.s, datei).is_none() {
            continue;
        }
        // (afterwards it goes back to its place: the next one needs the ramp)
        let Some(wer) = finde(&st.s, datei) else { continue };
        let Some(daheim) = st.s.gefecht.as_ref().map(|g| g.panzer[wer].lage(&st.s.sim).pos) else { continue };
        stellen(&mut st.s, 10 + k)?;
        // (from its right: the sun stands there)
        let von = |s: &Spiel, x: f64, y: f64, z: f64| lage(s).transform_point(Vec3::new(x, y, z));
        let (a, b) = (von(&st.s, -5.2, 2.4, 9.0), von(&st.s, 0.0, 1.2, 0.6));
        f.von(&mut st, &name("1_bereit"), a, b, 52.0)?;
        bis(&mut st, [rampe[0] + RAMPE_L, rampe[1]], 3.0, |l| l.pos.x > rampe[0] + 14.0)?;
        let (a, b) = (von(&st.s, -9.0, 3.4, 9.5), von(&st.s, 0.0, 0.8, 0.0));
        f.von(&mut st, &name("2_einfahrt"), a, b, 56.0)?;
        let vor_der_rampe = [drueben[0] - RAMPE_L - 6.0, drueben[1]];
        bis(&mut st, vor_der_rampe, 99.0, |l| l.pos.x > 938.0)?;
        let (a, b) = (von(&st.s, -9.5, 3.0, 7.0), von(&st.s, 0.0, 1.0, -0.6));
        f.von(&mut st, &name("3_mitte"), a, b, 56.0)?;
        let (a, b) = (von(&st.s, -4.4, 3.8, -12.5), von(&st.s, 0.0, 0.9, 0.0));
        f.von(&mut st, &name("4_heck"), a, b, 58.0)?;
        f.sitz(&mut st, &name("5_fahrer"), 0)?;
        bis(&mut st, vor_der_rampe, 99.0, |l| l.pos.x > vor_der_rampe[0] - 4.0)?;
        bis(&mut st, [drueben[0] + 14.0, drueben[1]], 99.0, |l| l.pos.x > drueben[0] - 8.0)?;
        let (a, b) = (von(&st.s, -4.2, 2.3, 9.6), von(&st.s, 0.0, 1.0, 0.0));
        f.von(&mut st, &name("6_ausfahrt"), a, b, 54.0)?;
        hin(&mut st.s, wer, daheim, OST);
    }
    if f.will("schwimmen_sinkt") {
        stellen(&mut st.s, 33)?;
        let mut n = 0;
        while st.s.panzer().is_some_and(|p| p.wasser.rumpf.voll < 0.16) && n < 60 * 240 {
            st.s.tick(&RUHE);
            n += 1;
        }
        for _ in 0..40 {
            st.tick(&RUHE, zeit())?;
        }
        let l = lage(&st.s);
        let mut auge = l.transform_point(Vec3::new(-7.0, 0.0, 7.0));
        auge.y = SPIEGEL + 2.6;
        f.von(&mut st, "schwimmen_sinkt", auge, Vec3::new(l.pos.x, SPIEGEL, l.pos.z), 56.0)?;
    }
    Ok(f.fehler)
}
