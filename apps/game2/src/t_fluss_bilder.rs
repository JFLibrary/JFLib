// t_fluss_bilder -- (Munster, water) the river in pictures: game2 --munster-bilder DIR --nur fluss..
//
//   stellen     (the window script: app.rs, `cmd 62 N`) 0 a battle tank at the ford, the player in it; 1 the same at the paved place's middle ramp;
//               2 the player on foot at its first ramp, looking over the river
//   orte        fluss_NAME: from fixed places: at eye level at the banks, over the water, from the air, from under it
//   ablaeufe    fluss_furt, _sinkt, _schwimmt, _treffer, _hubschrauber, _leger: what moves in it
//   film        fluss_film: thirty frames one after the other from a place that stands still (how calm it is: build a difference of them)
//   kosten      fluss_kosten: what a frame spends at the river, pass by pass

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::fluss;
use game2_core::gefecht::{Geschoss, Was};
use game2_core::spiel::{Eingabe, Modus, Spiel};
use physics::Vec3;

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_jet_bilder::{setzen, zeit, Foto};
use crate::t_panzer::{lage, lauf};

const OST: f64 = -core::f64::consts::FRAC_PI_2;
const NICHTS: Eingabe = crate::t_jet::NICHTS;

/// name, the eye (x, over the ground or the water, z), what it looks at (x, y, z), how wide
const ORTE: [(&str, [f64; 3], [f64; 3], f64); 21] = [
    ("ufer", [892.0, 1.7, 640.0], [960.0, 6.5, 700.0], 60.0),
    ("platz", [838.0, 1.7, 560.0], [900.0, 8.0, 640.0], 66.0),
    ("rampe", [884.0, 2.4, 606.0], [930.0, 5.5, 616.0], 60.0),
    ("flach", [900.0, 1.7, 655.0], [905.0, 5.0, 668.0], 60.0),
    ("wald", [1112.0, 1.7, -330.0], [1132.0, 6.5, -420.0], 60.0),
    ("schilf", [1010.0, 1.7, 460.0], [985.0, 6.4, 440.0], 60.0),
    ("furt_ort", [1102.0, 1.9, -240.0], [1132.0, 5.6, -226.0], 62.0),
    ("bruecke_ort", [1046.0, 1.9, 82.0], [1074.0, 6.6, 58.0], 62.0),
    ("graben", [742.0, 1.8, 672.0], [752.0, 5.5, 640.0], 62.0),
    ("graben16", [735.0, 2.2, 722.0], [757.0, 6.4, 737.0], 66.0),
    ("graben32", [908.0, 2.2, 902.0], [928.0, 6.4, 934.0], 70.0),
    ("damm", [772.0, 2.4, 714.0], [752.0, 6.4, 690.0], 62.0),
    ("tief_ort", [900.0, 1.7, 736.0], [950.0, 5.8, 742.0], 60.0),
    ("oben", [900.0, 30.0, 560.0], [955.0, 6.0, 700.0], 60.0),
    ("luft", [820.0, 160.0, 380.0], [960.0, 6.0, 680.0], 60.0),
    ("karte", [860.0, 420.0, 1010.0], [860.0, 6.0, 690.0], 62.0),
    ("nord", [1130.0, 240.0, -1100.0], [1180.0, 6.0, -2300.0], 60.0),
    ("sued", [920.0, 420.0, 1180.0], [1130.0, 6.0, 3000.0], 60.0),
    ("weit", [1500.0, 1300.0, 2200.0], [1080.0, 0.0, 6200.0], 60.0),
    ("gegen", [905.0, 1.7, 700.0], [820.0, 14.0, 590.0], 60.0),
    ("unter", [945.0, -2.2, 735.0], [952.0, 6.5, 712.0], 70.0),
];

fn finde(s: &Spiel, datei: &str) -> Result<usize, String> {
    s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art.datei() == datei)).ok_or_else(|| format!("{datei} steht nicht auf dem Platz"))
}

/// over the ground, over the water where there is any
fn ueber(s: &Spiel, [x, h, z]: [f64; 3]) -> Vec3 {
    let y = s.karte.as_ref().map_or(fluss::UFER_Y, |k| k.gelaende.spiegel(x, z).unwrap_or(f64::MIN).max(k.hoehe(x, z)));
    Vec3::new(x, y + h, z)
}

fn hin(s: &mut Spiel, n: usize, x: f64, z: f64, gier: f64) {
    let y = s.karte.as_ref().map_or(fluss::UFER_Y, |k| k.hoehe(x, z)) + 0.05;
    if let Some(g) = s.gefecht.as_mut() {
        g.umsetzen(&mut s.sim, n, Vec3::new(x, y, z), gier);
    }
}

pub fn stellen(s: &mut Spiel, wie: usize) -> Result<(), String> {
    if s.modus != Modus::ZuFuss {
        s.aussteigen();
        s.modus = Modus::ZuFuss;
    }
    let n = finde(s, "leopard")?;
    match wie {
        0 | 1 => {
            let [x, z] = if wie == 0 { [fluss::FURT[0] - 26.0, fluss::FURT[1]] } else { [fluss::RAMPEN[2].0[0] - 12.0, fluss::RAMPEN[2].0[1]] };
            hin(s, n, x, z, OST);
            s.benutzen(&format!("panzer:{n}"));
        }
        _ => {
            let [x, z] = fluss::RAMPEN[0].0;
            s.figur = physics::CharacterState::new(ueber(s, [x + 3.0, 0.02, z]));
            (s.kamera.yaw, s.gier) = (OST, OST);
        }
    }
    lauf(s, 60, &NICHTS);
    Ok(())
}

pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur")?.split(',').map(String::from).collect();
    if !nur.iter().all(|n| n.starts_with("fluss")) {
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

/// drawn tick by tick from one place, until it is so
fn bis(st: &mut Studio, auge: Vec3, ziel: Vec3, e: &Eingabe, sekunden: f64, mut f: impl FnMut(&Spiel) -> bool) -> Result<(), String> {
    for _ in 0..(sekunden * 60.0) as usize {
        st.s.tick(e);
        blick(st, auge, ziel);
        st.zeichnen()?;
        if f(&st.s) {
            break;
        }
    }
    Ok(())
}

fn blick(st: &mut Studio, auge: Vec3, ziel: Vec3) {
    st.bild(zeit());
    st.sz.bild.im_panzer = false;
    st.sz.bild.ansicht = ansicht(auge, ziel);
}

/// what a frame spends at the river, pass by pass
fn kosten(st: &mut Studio) -> Result<(), String> {
    for n in ["ufer", "graben", "wald", "oben", "luft", "karte"] {
        let Some(o) = ORTE.iter().find(|o| o.0 == n) else { continue };
        let (a, z) = (ueber(&st.s, o.1), Vec3::from(o.2));
        let (b, of) = crate::im_bild::messen(st, 30, 180, 24, &mut |st, k| {
            st.s.tick(&NICHTS);
            let weg = Vec3::new(0.05 * (k % 60) as f64, 0.0, 0.0);
            blick(st, a + weg, z + weg);
        })?;
        crate::im_bild::bericht(&crate::im_bild::titel(n, &st.sz), &b, &of);
    }
    Ok(())
}

fn folge(dir: &str, nur: &[String]) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let mut f = Foto { dir, nur: Some(nur), w, h, fehler: 0 };
    lauf(&mut st.s, 60, &NICHTS);
    for (n, auge, ziel, fov) in ORTE {
        let name = format!("fluss_{n}");
        if f.will(&name) {
            let (a, z) = (ueber(&st.s, auge), Vec3::from(ziel));
            bis(&mut st, a, z, &NICHTS, 0.7, |_| false)?;
            f.von(&mut st, &name, a, z, fov)?;
        }
    }
    if f.will("fluss_kosten") {
        kosten(&mut st)?;
    }
    if f.will("fluss_film") {
        // (the eye goes 3 cm a frame along the bank: what stands still is easy)
        let (a, z) = (ueber(&st.s, ORTE[0].1), Vec3::from(ORTE[0].2));
        for k in 0..70 {
            st.s.tick(&NICHTS);
            let weg = Vec3::new(0.0, 0.0, 0.03 * f64::from(k));
            blick(&mut st, a + weg, z + weg);
            if k < 40 {
                st.zeichnen()?;
            } else {
                let img = st.bild_lesen(0)?;
                f.fehler += u32::from(!speichern(dir, &format!("fluss_film_{:02}", k - 40), &img, w, h));
            }
        }
    }
    let vor = Eingabe { vor: 0.7, ..NICHTS };
    if f.will("fluss_furt") {
        stellen(&mut st.s, 0)?;
        let (a, z) = (ueber(&st.s, [fluss::FURT[0] + 7.0, 2.0, fluss::FURT[1] + 13.0]), Vec3::new(fluss::FURT[0] - 1.0, 7.0, fluss::FURT[1]));
        bis(&mut st, a, z, &vor, 30.0, |s| lage(s).pos.x > fluss::FURT[0] - 3.0)?;
        f.von(&mut st, "fluss_furt_1", a, z, 60.0)?;
        let (a, z) = (ueber(&st.s, [fluss::FURT[0] - 13.0, 4.5, fluss::FURT[1] - 6.0]), Vec3::new(fluss::FURT[0] + 8.0, 6.4, fluss::FURT[1]));
        bis(&mut st, a, z, &vor, 30.0, |s| lage(s).pos.x > fluss::FURT[0] + 9.0)?;
        f.von(&mut st, "fluss_furt_2", a, z, 60.0)?;
        // (as the player sees it)
        stellen(&mut st.s, 0)?;
        for _ in 0..60 * 7 {
            st.tick(&vor, zeit())?;
        }
        let img = st.bild_lesen(1)?;
        f.fehler += u32::from(!speichern(dir, "fluss_furt_3", &img, w, h));
    }
    if f.will("fluss_sinkt") {
        stellen(&mut st.s, 1)?;
        let [x, z0] = fluss::RAMPEN[2].0;
        let (a, z) = (ueber(&st.s, [x - 2.0, 3.2, z0 - 13.0]), Vec3::new(x + 14.0, 6.0, z0));
        for (k, t) in [5.0, 5.0, 5.0].into_iter().enumerate() {
            bis(&mut st, a, z, &vor, t, |_| false)?;
            f.von(&mut st, &format!("fluss_sinkt_{}", k + 1), a, z, 62.0)?;
        }
    }
    if f.will("fluss_schwimmt") {
        stellen(&mut st.s, 2)?;
        for (n, t) in [("waten", 8), ("schwimmt", 26)] {
            // (drawn are the last seconds: so long lasts what he stirs up)
            lauf(&mut st.s, 60 * (t - 4), &vor);
            for _ in 0..60 * 4 {
                st.tick(&vor, zeit())?;
            }
            let img = st.bild_lesen(1)?;
            f.fehler += u32::from(!speichern(dir, &format!("fluss_schwimmt_{n}"), &img, w, h));
        }
    }
    if f.will("fluss_treffer") {
        let waffen: Vec<_> = game2_core::bauart::Bauart::alle()?.iter().flat_map(|b| b.w.waffen.to_vec()).collect();
        let waffe = *waffen.iter().find(|w| w.ladung >= game2_core::munster::LADUNG_MIN && w.kaliber > 80.0 && w.flug == game2_core::waffen::Flug::Geschoss).ok_or("keine Sprenggranate")?;
        let (a, z) = (ueber(&st.s, [893.0, 1.8, 640.0]), Vec3::new(948.0, 11.0, 640.0));
        bis(&mut st, a, z, &NICHTS, 0.5, |_| false)?;
        if let Some(g) = st.s.gefecht.as_mut() {
            g.geschosse.push(Geschoss { nr: 9000, waffe, von: 0, ort: Vec3::new(888.0, 24.0, 590.0), v: Vec3::new(300.0, -90.0, 250.0), weit: 900.0, durchschlag: 500.0, prall: 0, ziel: None, koeder: None, leucht: true });
        }
        bis(&mut st, a, z, &NICHTS, 2.0, |s| s.gefecht.as_ref().is_some_and(|g| g.vorfaelle.iter().any(|v| matches!(v.was, Was::Sprengung | Was::Wasser) && v.ort.x > 900.0)))?;
        for (k, t) in [0.12, 0.5, 1.0, 2.0].into_iter().enumerate() {
            bis(&mut st, a, z, &NICHTS, t, |_| false)?;
            f.von(&mut st, &format!("fluss_treffer_{}", k + 1), a, z, 60.0)?;
        }
    }
    if f.will("fluss_hubschrauber") {
        let n = finde(&st.s, "h145m")?;
        let o = Vec3::new(940.0, fluss::SPIEGEL + 7.0, 640.0);
        let halten = |s: &mut Spiel| {
            setzen(s, n, o, [250.0, 0.0, 0.0], 0.0);
            if let Some(fl) = s.gefecht.as_mut().and_then(|g| g.panzer[n].flug.as_mut()) {
                fl.in_der_luft();
            }
        };
        st.s.benutzen(&format!("panzer:{n}"));
        let (a, z) = (ueber(&st.s, [896.0, 2.4, 612.0]), o - Vec3::new(0.0, 4.0, 0.0));
        for _ in 0..60 * 4 {
            halten(&mut st.s);
            st.s.tick(&NICHTS);
            blick(&mut st, a, z);
            st.zeichnen()?;
        }
        f.von(&mut st, "fluss_hubschrauber_1", a, z, 60.0)?;
        f.von(&mut st, "fluss_hubschrauber_2", o + Vec3::new(-26.0, 24.0, -10.0), o - Vec3::new(0.0, 6.0, 0.0), 60.0)?;
    }
    if f.will("fluss_leger") {
        // the longest crossing the Titan's bridge spans, then the Leopard on it
        let u = fluss::UEBERGAENGE[4];
        let (n, l) = (finde(&st.s, "titan")?, finde(&st.s, "leopard")?);
        let vorn = crate::t_fluss::bruecke_vorn(&game2_core::bauart::Bauart::lesen(game2_core::bauart::Art::Titan)?).ok_or("Titan ohne Brücke")?;
        let (da, zurueck) = (u.z - vorn, u.z - 0.5 * u.weite - 40.0);
        hin(&mut st.s, n, u.x, da, core::f64::consts::PI);
        hin(&mut st.s, l, u.x, zurueck, core::f64::consts::PI);
        st.s.aussteigen();
        st.s.modus = Modus::ZuFuss;
        st.s.benutzen(&format!("panzer:{n}"));
        lauf(&mut st.s, 20, &NICHTS);
        let (a, z) = (ueber(&st.s, [u.x + 21.0, 2.6, u.z - 0.5 * u.weite - 3.0]), Vec3::new(u.x, fluss::UFER_Y + 1.0, u.z - 1.0));
        st.s.tick(&Eingabe { kuppeln: true, ..NICHTS });
        lauf(&mut st.s, 60 * 17, &NICHTS);
        bis(&mut st, a, z, &NICHTS, 1.0, |_| false)?;
        f.von(&mut st, "fluss_leger_1", a, z, 66.0)?;
        for _ in 0..60 * 100 {
            st.s.tick(&NICHTS);
            if st.s.panzer().is_none_or(|p| p.legen == game2_core::panzer::Legen::Nichts) {
                break;
            }
        }
        hin(&mut st.s, n, u.x + 34.0, da - 6.0, core::f64::consts::PI);
        st.s.aussteigen();
        st.s.modus = Modus::ZuFuss;
        st.s.benutzen(&format!("panzer:{l}"));
        bis(&mut st, a, z, &Eingabe { vor: 0.5, ..NICHTS }, 40.0, |s| lage(s).pos.z > u.z - 3.0)?;
        f.von(&mut st, "fluss_leger_2", a, z, 66.0)?;
    }
    Ok(f.fehler)
}
