// t_tieflader_bilder -- (Munster) game2 --munster-bilder DIR --nur slt: pictures of the heavy transporter (tieflader.rs): on the park, on the heath empty with
// its ramps up and down, a Leopard 2 driving up and tied down, a tight bend, the driver's view, a wreck on the winches, two lighter ones, both wrecks

use alloc::format;
use alloc::string::String;

use game2_core::bauart::Art;
use game2_core::panzer::Ende;
use game2_core::spiel::{Eingabe, Spiel};
use physics::Vec3;

use crate::bilder::{speichern, Studio};
use crate::szene::{Moment, Tageszeit};
use crate::t_anhaenger::Foto;
use crate::t_panzer::lauf;
use crate::t_tieflader::{bremse, fest, g, gas, heide, hinauf, klappen, lage, mit, p, ruhe, taste_b, taste_v, text, zu_fuss, LAST, TIEF, ZUG};

/// where they are taken: on the open heath, looking down the way
const HIER: [f64; 2] = [-20.0, 240.0];
const DAHIN: [f64; 2] = [-60.0, 130.0];

pub fn bilder(st: &mut Studio, foto: &mut Foto, dir: &str, masz: (u32, u32), m: Tageszeit, will: &dyn Fn(&str) -> bool) -> Result<u32, String> {
    let mut fehler = 0;
    // ---- on the park, as it stands there from the beginning (`auflieger`: also right after everything was put up again)
    let hof = st.s.gefecht.as_ref().and_then(|g| Some((g.panzer.iter().position(|p| p.bau.art == Art::SltMammut)?, g.panzer.iter().position(|p| p.bau.art == Art::SltTieflader)?)));
    let (zug, tief) = hof.ok_or("der SLT steht nicht auf dem Hof")?;
    let l = st.s.gefecht.as_ref().map(|g| g.panzer[zug].lage(&st.s.sim)).ok_or("gefecht")?;
    let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
    foto(st, "slt_hof", a(9.5, 3.4, 13.0), a(0.0, 1.7, -5.0), 55.0)?;
    foto(st, "slt_hof_heck", a(-11.0, 5.0, -31.0), a(0.0, 1.2, -9.0), 55.0)?;
    foto(st, "slt_hof_oben", a(-34.0, 24.0, 2.0), a(4.0, 0.0, 9.0), 60.0)?;
    if !st.s.gefecht.as_ref().is_some_and(|g| g.auflieger(zug) == Some(tief)) {
        return Err(String::from("der SLT auf dem Hof ist nicht aufgesattelt"));
    }
    let gel = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    let neu = |st: &mut Studio, s: Spiel| {
        st.s = s;
        st.vorher = Moment::von(&st.s);
        st.bild(m);
    };
    // (a place in the trailer's frame, in the tractor's)
    let am = |s: &Spiel, k: usize, x: f64, y: f64, z: f64| lage(s, k).transform_point(Vec3::new(x, y, z));
    // ---- empty: like on the photo, from behind, its ramps
    if ["slt_leer", "slt_rampen", "slt_leuchte"].iter().any(|n| will(n)) {
        neu(st, heide(&gel, HIER, DAHIN, &[])?);
        let s = &st.s;
        let (v, n) = ([am(s, ZUG, 7.4, 2.3, 10.5), am(s, ZUG, 0.0, 1.7, -1.5)], [am(s, TIEF, 7.0, 3.4, 12.5), am(s, TIEF, 0.0, 1.0, -1.0)]);
        let (seite, mitte) = (am(s, TIEF, 19.0, 3.0, -3.5), am(s, TIEF, 0.0, 1.6, -3.5));
        let (hals, sattel) = (am(s, TIEF, -5.5, 3.2, -4.8), am(s, TIEF, 0.0, 1.6, -7.5));
        foto(st, "slt_leer", v[0], v[1], 50.0)?;
        foto(st, "slt_leer_heck", n[0], n[1], 50.0)?;
        foto(st, "slt_leer_seite", seite, mitte, 58.0)?;
        foto(st, "slt_leer_hals", hals, sattel, 55.0)?;
        // (the beacons on; they turn)
        st.s.tick(&Eingabe { nebel: true, ..ruhe() });
        lauf(&mut st.s, 40, &ruhe());
        let (o, z) = (am(&st.s, ZUG, 2.6, 4.2, 7.6), am(&st.s, ZUG, 0.0, 3.3, 3.6));
        foto(st, "slt_leuchte", o, z, 45.0)?;
        klappen(&mut st.s, true);
        lauf(&mut st.s, 60, &ruhe());
        let s = &st.s;
        let (r, z, q, u) = (am(s, TIEF, 5.6, 2.6, 15.0), am(s, TIEF, 0.0, 0.8, 5.0), am(s, TIEF, 7.5, 1.4, 8.0), am(s, TIEF, 0.0, 0.8, 6.8));
        foto(st, "slt_rampen", r, z, 50.0)?;
        foto(st, "slt_rampen_seite", q, u, 50.0)?;
    }
    // ---- a Leopard drives up; tied down; the bend; at the wheel
    if ["slt_auffahrt", "slt_beladen", "slt_ketten", "slt_kurve", "slt_fahrer", "slt_aussen"].iter().any(|n| will(n)) {
        neu(st, heide(&gel, HIER, DAHIN, &[(Art::Leopard, 8.1, 0.0)])?);
        klappen(&mut st.s, true);
        st.s.benutzen("panzer:2");
        lauf(&mut st.s, 20, &ruhe());
        let mut n = 0;
        while n < 60 * 20 && lage(&st.s, TIEF).inverse_transform_point(p(&st.s, LAST).lage(&st.s.sim).pos).z > 8.2 {
            st.s.tick(&gas(1.0));
            n += 1;
        }
        let (o, z) = (am(&st.s, TIEF, 9.5, 2.6, 13.0), am(&st.s, TIEF, 0.0, 1.5, 5.5));
        foto(st, "slt_auffahrt", o, z, 52.0)?;
        hinauf(&mut st.s, LAST)?;
        taste_b(&mut st.s);
        if !fest(&st.s, LAST) {
            return Err(format!("nicht verzurrt: {}", text(&st.s)));
        }
        st.s.benutzen("panzer:0");
        lauf(&mut st.s, 10, &ruhe());
        klappen(&mut st.s, false);
        lauf(&mut st.s, 60, &ruhe());
        let s = &st.s;
        let v = [am(s, ZUG, 9.5, 3.0, 9.5), am(s, ZUG, 0.0, 1.9, -5.0), am(s, TIEF, 8.0, 3.4, 13.0), am(s, TIEF, 0.0, 1.8, -1.0), am(s, TIEF, 20.0, 3.4, -3.5), am(s, TIEF, 0.0, 1.9, -3.5)];
        let k = [am(s, TIEF, 3.4, 1.9, 5.6), am(s, TIEF, 1.2, 1.35, 3.2), am(s, TIEF, -3.0, 2.4, -6.3), am(s, TIEF, -1.1, 1.4, -4.0)];
        foto(st, "slt_beladen", v[0], v[1], 55.0)?;
        foto(st, "slt_beladen_heck", v[2], v[3], 50.0)?;
        foto(st, "slt_beladen_seite", v[4], v[5], 58.0)?;
        foto(st, "slt_ketten", k[0], k[1], 50.0)?;
        foto(st, "slt_ketten_vorn", k[2], k[3], 50.0)?;
        // (its seats as the game shows them, first standing, the driver's in the bend too)
        lauf(&mut st.s, 60 * 6, &Eingabe { vor: 1.0, seite: 0.05, ..ruhe() });
        lauf(&mut st.s, 60 * 5, &Eingabe { vor: 0.5, seite: 0.8, ..ruhe() });
        let (o, z) = (am(&st.s, ZUG, -15.0, 8.0, -6.0), am(&st.s, ZUG, 1.0, 1.2, -7.0));
        foto(st, "slt_kurve", o, z, 60.0)?;
        let o = am(&st.s, ZUG, 0.0, 32.0, -7.0);
        foto(st, "slt_kurve_oben", o + Vec3::new(0.0, 0.0, 6.0), o - Vec3::new(0.0, 38.0, 0.0), 55.0)?;
        for (name, platz) in [("slt_fahrer", 0), ("slt_aussen", 2)] {
            if !will(name) {
                continue;
            }
            st.s.tick(&Eingabe { platz: Some(platz), ..ruhe() });
            lauf(&mut st.s, 40, &gas(0.3));
            st.bild(m);
            st.bild(m);
            let img = st.bild_lesen(14)?;
            fehler += u32::from(!speichern(dir, name, &img, masz.0, masz.1));
        }
    }
    // ---- a burnt-out one on the ropes: on the ramps, on the deck
    if ["slt_winde", "slt_wrackladung"].iter().any(|n| will(n)) {
        let mut s = heide(&gel, HIER, DAHIN, &[(Art::Leopard, 7.0, 0.04)])?;
        mit(&mut s, |g, sim| g.beenden(sim, LAST, Ende::Ausgebrannt, false));
        lauf(&mut s, 60 * 40, &ruhe());
        klappen(&mut s, true);
        let vorn = lage(&s, LAST).transform_point(Vec3::new(1.2, 0.1, p(&s, LAST).bau.mitte.z + p(&s, LAST).bau.halb.z + 0.7));
        zu_fuss(&mut s, vorn);
        taste_v(&mut s);
        neu(st, s);
        let (o, z) = (am(&st.s, TIEF, 8.0, 3.4, 4.0), am(&st.s, TIEF, 0.0, 1.0, 8.0));
        foto(st, "slt_winde", o, z, 62.0)?;
        taste_v(&mut st.s);
        let mut n = 0;
        while n < 60 * 60 && lage(&st.s, TIEF).inverse_transform_point(lage(&st.s, LAST).pos).z > 7.4 {
            st.s.tick(&ruhe());
            n += 1;
        }
        let s = &st.s;
        let v = [am(s, TIEF, 8.5, 3.6, 0.5), am(s, TIEF, 0.0, 1.4, 5.5), am(s, TIEF, -3.2, 4.6, -11.5), am(s, TIEF, 0.0, 1.4, -2.0)];
        foto(st, "slt_winde_rampe", v[0], v[1], 60.0)?;
        foto(st, "slt_winde_vorn", v[2], v[3], 60.0)?;
        lauf(&mut st.s, 60 * 40, &ruhe());
        let daneben = am(&st.s, TIEF, 2.9, 0.1, 0.0);
        crate::t_tieflader::hinstellen(&mut st.s, daneben);
        lauf(&mut st.s, 30, &ruhe());
        taste_b(&mut st.s);
        if !fest(&st.s, LAST) || g(&st.s).winde.is_some() {
            return Err(format!("das Wrack ist nicht verzurrt: {}", text(&st.s)));
        }
        let (o, z) = (am(&st.s, TIEF, 9.5, 3.4, 9.5), am(&st.s, TIEF, 0.0, 1.8, 0.0));
        foto(st, "slt_wrackladung", o, z, 52.0)?;
    }
    // ---- two light ones, one behind the other
    if will("slt_zwei") {
        let mut s = heide(&gel, HIER, DAHIN, &[(Art::Jeep, 6.0, 0.0), (Art::Hmmwv, 11.5, 0.0)])?;
        klappen(&mut s, true);
        hinauf(&mut s, LAST)?;
        // (it makes room for the second one)
        lauf(&mut s, 10, &gas(1.0));
        lauf(&mut s, 60, &bremse());
        hinauf(&mut s, LAST + 1)?;
        taste_b(&mut s);
        neu(st, s);
        let (o, z) = (am(&st.s, TIEF, 8.5, 3.2, 8.0), am(&st.s, TIEF, 0.0, 1.6, -0.5));
        foto(st, "slt_zwei", o, z, 52.0)?;
    }
    // ---- both as wrecks
    for (name, ende, takte) in [("slt_wrack_beschaedigt", Ende::Beschaedigt, 240), ("slt_wrack_ausgebrannt", Ende::Ausgebrannt, 60 * 45)] {
        if !will(name) {
            continue;
        }
        let mut s = heide(&gel, HIER, DAHIN, &[])?;
        for k in [TIEF, ZUG] {
            mit(&mut s, |g, sim| g.beenden(sim, k, ende, false));
        }
        lauf(&mut s, takte, &ruhe());
        neu(st, s);
        let s = &st.s;
        let v = [am(s, ZUG, 8.2, 2.8, 10.0), am(s, ZUG, 0.0, 1.5, -2.0), am(s, TIEF, 7.5, 3.6, 12.0), am(s, TIEF, 0.0, 0.8, -1.0)];
        foto(st, name, v[0], v[1], 52.0)?;
        foto(st, &format!("{name}_heck"), v[2], v[3], 52.0)?;
    }
    Ok(fehler)
}
