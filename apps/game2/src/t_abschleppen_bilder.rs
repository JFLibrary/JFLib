// t_abschleppen_bilder -- (Munster) game2 --munster-bilder DIR --nur bison: pictures of the recovery lorry Bison (abschleppen.rs): where it waits on
// the park, on the heath as on the photos (from the front, from the side), its lift arm folded up, out, under an axle; a lorry of four axles and a Wolf on
// it, a tight bend; its winch; its crane; its seats; both wrecks

use alloc::format;
use alloc::string::String;

use game2_core::abschleppen::Phase;
use game2_core::bauart::Art;
use game2_core::panzer::Ende;
use game2_core::spiel::{Eingabe, Spiel};
use physics::Vec3;

use crate::bilder::{speichern, Studio};
use crate::szene::{Moment, Tageszeit};
use crate::t_abschleppen::{anheben, ausklappen, heide, heran, phase, warten, LAST, WAGEN};
use crate::t_anhaenger::Foto;
use crate::t_panzer::lauf;
use crate::t_tieflader::{bremse, gas, lage, mit, ruhe, taste_b, taste_t, taste_v, text};

/// where they are taken: on the open heath, looking down the way
const HIER: [f64; 2] = [-20.0, 240.0];
const DAHIN: [f64; 2] = [-60.0, 130.0];

pub fn bilder(st: &mut Studio, foto: &mut Foto, dir: &str, masz: (u32, u32), m: Tageszeit, will: &dyn Fn(&str) -> bool) -> Result<u32, String> {
    let mut fehler = 0;
    let gel = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    let neu = |st: &mut Studio, s: Spiel| {
        st.s = s;
        st.vorher = Moment::von(&st.s);
        st.bild(m);
    };
    // (a place in a vehicle's frame)
    let am = |s: &Spiel, k: usize, x: f64, y: f64, z: f64| lage(s, k).transform_point(Vec3::new(x, y, z));
    let sitz = |st: &mut Studio, fehler: &mut u32, name: &str, platz: u8, e: &Eingabe| -> Result<(), String> {
        if !will(name) {
            return Ok(());
        }
        st.s.tick(&Eingabe { platz: Some(platz), ..ruhe() });
        lauf(&mut st.s, 40, e);
        st.bild(m);
        st.bild(m);
        let img = st.bild_lesen(14)?;
        *fehler += u32::from(!speichern(dir, name, &img, masz.0, masz.1));
        Ok(())
    };
    // ---- on the park; the two beside the road
    if will("bison_hof") || will("bison_panne") {
        let wo = |a: Art, n: usize| st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().filter(|p| p.bau.art == a).nth(n).map(|p| p.lage(&st.s.sim)));
        let hof = wo(Art::Bison, 0).ok_or("der Bison steht nicht auf dem Hof")?;
        let [x, z, _] = crate::bergeplatz::PANNEN[1].1;
        let a = |x: f64, y: f64, z: f64| hof.transform_point(Vec3::new(x, y, z));
        let strasse = gel.ort(x, z);
        foto(st, "bison_hof", a(-9.0, 3.0, 11.0), a(0.0, 1.7, 0.0), 55.0)?;
        foto(st, "bison_hof_heck", a(10.0, 4.4, -24.0), a(0.0, 1.2, -5.0), 55.0)?;
        foto(st, "bison_panne", strasse + Vec3::new(-9.0, 3.2, 12.0), strasse + Vec3::new(0.0, 1.4, 0.0), 55.0)?;
    }
    // ---- as on the photos; the arm folded up, out
    if ["bison_vorn", "bison_seite", "bison_heck", "bison_arm", "bison_leuchte", "bison_kran", "bison_fahrer", "bison_kranfuehrer"].iter().any(|n| will(n)) {
        neu(st, heide(&gel, HIER, DAHIN, Art::SltMammut, [26.0, 3.0, 0.3])?);
        let s = &st.s;
        let v = [am(s, WAGEN, -5.0, 1.8, 13.5), am(s, WAGEN, 0.2, 1.75, 0.0), am(s, WAGEN, -17.0, 2.0, 2.0), am(s, WAGEN, 0.0, 1.75, 0.2), am(s, WAGEN, 6.5, 2.6, -11.5), am(s, WAGEN, 0.0, 1.6, -1.5)];
        foto(st, "bison_vorn", v[0], v[1], 40.0)?;
        foto(st, "bison_seite", v[2], v[3], 42.0)?;
        foto(st, "bison_heck", v[4], v[5], 48.0)?;
        sitz(st, &mut fehler, "bison_fahrer", 0, &ruhe())?;
        taste_t(&mut st.s);
        lauf(&mut st.s, 150, &ruhe());
        let (o, z) = (am(&st.s, WAGEN, 5.2, 2.2, -9.0), am(&st.s, WAGEN, 0.0, 1.0, -5.2));
        foto(st, "bison_arm_halb", o, z, 50.0)?;
        warten(&mut st.s, 30.0, &ruhe(), |s| phase(s) == Phase::Aus && crate::t_abschleppen::liegt(s)).ok_or("der Hubarm kommt nicht heraus")?;
        st.s.tick(&Eingabe { nebel: true, ..ruhe() });
        lauf(&mut st.s, 40, &ruhe());
        let v = [am(&st.s, WAGEN, 5.2, 2.2, -9.0), am(&st.s, WAGEN, 0.0, 0.8, -5.6), am(&st.s, WAGEN, -9.0, 1.6, -5.5), am(&st.s, WAGEN, 0.0, 1.0, -4.8)];
        foto(st, "bison_arm_aus", v[0], v[1], 50.0)?;
        foto(st, "bison_arm_seite", v[2], v[3], 45.0)?;
        sitz(st, &mut fehler, "bison_arm_aussen", 2, &ruhe())?;
        taste_t(&mut st.s);
        warten(&mut st.s, 30.0, &ruhe(), |s| phase(s) == Phase::Ein && crate::t_abschleppen::liegt(s)).ok_or("der Hubarm klappt nicht ein")?;
        // ---- on its pads, the crane up and round
        st.s.tick(&Eingabe { platz: Some(1), ..ruhe() });
        taste_b(&mut st.s);
        lauf(&mut st.s, 60 * 14, &ruhe());
        lauf(&mut st.s, 60 * 6, &Eingabe { vor: 1.0, ..ruhe() });
        lauf(&mut st.s, 60 * 4, &Eingabe { seite: -1.0, ..ruhe() });
        lauf(&mut st.s, 60 * 3, &ruhe());
        let (o, z) = (am(&st.s, WAGEN, 11.0, 4.0, -9.0), am(&st.s, WAGEN, 0.0, 2.6, -0.5));
        foto(st, "bison_kran", o, z, 58.0)?;
        sitz(st, &mut fehler, "bison_kranfuehrer", 1, &ruhe())?;
    }
    // ---- backwards up to them, up, towed
    for (kurz, art, ab) in [("lkw", Art::SltMammut, 15.0), ("sv", Art::ManSv, 14.0), ("wolf", Art::Jeep, 10.5)] {
        let name = |w: &str| format!("bison_{kurz}_{w}");
        if !["heran", "unter", "vorn", "schleppt", "heck", "nah", "kurve", "oben", "aussen"].iter().any(|w| will(&name(w))) {
            continue;
        }
        let mut s = heide(&gel, HIER, DAHIN, art, [6.0, 0.25, 0.05])?;
        ausklappen(&mut s)?;
        neu(st, s);
        lauf(&mut st.s, 60, &gas(-0.4));
        lauf(&mut st.s, 40, &bremse());
        sitz(st, &mut fehler, &name("heran"), 2, &ruhe())?;
        heran(&mut st.s)?;
        let (o, z) = (am(&st.s, WAGEN, -4.4, 1.3, -7.6), am(&st.s, WAGEN, 0.0, 0.7, -6.2));
        foto(st, &name("unter"), o, z, 50.0)?;
        anheben(&mut st.s)?;
        let s = &st.s;
        let v = [am(s, WAGEN, -9.0, 2.2, 12.0), am(s, WAGEN, 0.0, 1.5, -3.5), am(s, WAGEN, -1.4 * ab, 2.6, -6.5), am(s, WAGEN, 0.0, 1.6, -6.0), am(s, WAGEN, 9.0, 3.4, -7.0 - ab), am(s, WAGEN, 0.0, 1.4, -7.0)];
        let n = [am(s, WAGEN, -3.9, 1.7, -8.2), am(s, WAGEN, 0.0, 0.9, -6.4)];
        foto(st, &name("vorn"), v[0], v[1], 48.0)?;
        foto(st, &name("schleppt"), v[2], v[3], 58.0)?;
        foto(st, &name("heck"), v[4], v[5], 52.0)?;
        foto(st, &name("nah"), n[0], n[1], 50.0)?;
        lauf(&mut st.s, 60 * 5, &Eingabe { vor: 0.8, seite: 0.05, ..ruhe() });
        lauf(&mut st.s, 60 * 6, &Eingabe { vor: 0.35, seite: 0.8, ..ruhe() });
        let (o, z) = (am(&st.s, WAGEN, 13.0, 7.0, 3.0), am(&st.s, WAGEN, 1.0, 1.2, -6.0));
        foto(st, &name("kurve"), o, z, 60.0)?;
        let o = am(&st.s, WAGEN, 2.0, 32.0, -5.0);
        foto(st, &name("oben"), o + Vec3::new(0.0, 0.0, 5.0), o - Vec3::new(0.0, 32.0, 0.0), 55.0)?;
        sitz(st, &mut fehler, &name("aussen"), 2, &gas(0.3))?;
        if phase(&st.s) != Phase::Traegt {
            return Err(format!("{} ist nicht mehr auf dem Hubarm: {}", art.name(), text(&st.s)));
        }
    }
    // ---- its winch on a burnt-out one
    if will("bison_winde") {
        let mut s = heide(&gel, HIER, DAHIN, Art::LkwHx, [14.0, 0.8, 0.15])?;
        mit(&mut s, |g, sim| g.beenden(sim, LAST, Ende::Ausgebrannt, false));
        lauf(&mut s, 60 * 40, &ruhe());
        taste_v(&mut s);
        taste_v(&mut s);
        lauf(&mut s, 60 * 4, &ruhe());
        neu(st, s);
        let (o, z) = (am(&st.s, WAGEN, -8.0, 3.0, -5.0), am(&st.s, WAGEN, 0.0, 1.0, -10.0));
        foto(st, "bison_winde", o, z, 62.0)?;
        sitz(st, &mut fehler, "bison_winde_aussen", 2, &ruhe())?;
    }
    // ---- both wrecks
    for (n, ende, takte) in [(1, Ende::Beschaedigt, 240), (2, Ende::Ausgebrannt, 60 * 45)] {
        let name = format!("bison_wrack{n}");
        if !will(&name) {
            continue;
        }
        let mut s = heide(&gel, HIER, DAHIN, Art::Jeep, [40.0, 8.0, 0.6])?;
        mit(&mut s, |g, sim| g.beenden(sim, WAGEN, ende, false));
        lauf(&mut s, takte, &ruhe());
        neu(st, s);
        let s = &st.s;
        let v = [am(s, WAGEN, -6.5, 2.4, 11.5), am(s, WAGEN, 0.0, 1.6, 0.5), am(s, WAGEN, 6.8, 2.6, -11.0), am(s, WAGEN, 0.0, 1.5, -1.0)];
        foto(st, &name, v[0], v[1], 48.0)?;
        foto(st, &format!("{name}_heck"), v[2], v[3], 48.0)?;
    }
    Ok(fehler)
}
