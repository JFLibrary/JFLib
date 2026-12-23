// t_sanitaet_bilder -- (Munster) game2 --munster-bilder DIR --nur sani (or lkw_zwei, lkw_sani, sani_gelaende, sani_dreiachs, or one of their pictures):
// the ambulances and the two-axle lorry at their place in the barracks: the row, each as its photo shows it, its rear open with the stretcher out, inside,
// its driver's view, the blue lights of both rounds, the lorry loaded and with men on its benches, the wrecks.  With --zeit abend for the blue lights

use alloc::format;
use alloc::string::String;

use game2_core::bauart::Art;
use game2_core::panzer::{Ende, Panzer};
use game2_core::sanitaet::blitz;
use game2_core::spiel::{Eingabe, Spiel};
use physics::{Iso, Vec3};

use crate::bilder::{speichern, Studio};
use crate::sanplatz::WAGEN;
use crate::szene::Tageszeit;
use crate::t_anhaenger::Foto;
use crate::t_panzer::lauf;

const RUHE: Eingabe = crate::t_jet::NICHTS;

/// from where to where, how wide (the model's frame; the photos' views as in the models' scripts)
type Blick = ([f64; 3], [f64; 3], f64);

struct Sichten {
    foto: Blick,
    /// the rear, open
    heck: Blick,
    /// into it from behind, from its front to the back
    hinein: Blick,
    hinaus: Blick,
}

fn sichten(a: Art) -> Sichten {
    match a {
        Art::LkwZwei => Sichten { foto: ([5.6, 1.9, 6.6], [0.2, 1.55, 0.6], 40.0), heck: ([2.8, 2.6, -7.2], [0.0, 1.5, -2.6], 44.0), hinein: ([3.4, 4.6, -4.8], [0.0, 1.8, -1.3], 50.0), hinaus: ([-3.4, 3.6, 1.6], [0.0, 1.7, -1.5], 52.0) },
        Art::LkwSani => Sichten { foto: ([6.8, 1.9, 6.4], [0.2, 1.75, 0.2], 44.0), heck: ([2.9, 2.2, -8.6], [0.1, 1.7, -3.6], 44.0), hinein: ([-0.55, 2.55, -4.6], [0.15, 2.2, 0.4], 66.0), hinaus: ([-0.55, 2.95, 0.40], [0.45, 2.1, -3.2], 72.0) },
        Art::SaniGelaende => Sichten { foto: ([-3.9, 1.5, 6.6], [-0.1, 1.2, 0.5], 40.0), heck: ([-4.6, 1.8, -7.0], [0.1, 1.25, -1.2], 42.0), hinein: ([-0.10, 1.95, -3.7], [0.0, 1.45, 0.2], 66.0), hinaus: ([0.0, 2.10, 0.30], [0.05, 1.45, -2.0], 78.0) },
        _ => Sichten { foto: ([5.2, 1.6, 8.0], [0.1, 1.35, 0.7], 42.0), heck: ([5.0, 1.7, -8.4], [0.2, 1.4, -0.9], 42.0), hinein: ([-0.10, 2.15, -4.6], [0.0, 1.70, -0.4], 60.0), hinaus: ([0.10, 2.35, 0.30], [0.0, 1.45, -2.6], 80.0) },
    }
}

fn der(s: &Spiel, k: usize) -> &Panzer {
    s.gefecht.as_ref().map(|g| &g.panzer[k]).unwrap_or_else(|| unreachable!())
}

pub fn bilder(st: &mut Studio, foto: &mut Foto, dir: &str, (w, h): (u32, u32), m: Tageszeit, will: &dyn Fn(&str) -> bool) -> Result<u32, String> {
    let mut fehler = 0;
    let mut bei = |st: &mut Studio, name: &str, l: &Iso, b: Blick| -> Result<(), String> {
        let v = |p: [f64; 3]| l.transform_point(Vec3::new(p[0], p[1], p[2]));
        foto(st, name, v(b.0), v(b.1), b.2)
    };
    lauf(&mut st.s, 60 * 2, &RUHE);
    // ---- the row from the east and from behind, from above
    if let Some(l) = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().find(|p| p.bau.art == Art::SaniGelaende).map(|p| p.lage(&st.s.sim))) {
        bei(st, "sani_platz", &l, ([9.0, 4.5, 26.0], [0.0, 1.0, -2.0], 55.0))?;
        bei(st, "sani_platz_hinten", &l, ([7.0, 3.0, -34.0], [0.0, 1.0, -6.0], 52.0))?;
        bei(st, "sani_platz_oben", &l, ([-24.0, 30.0, -6.0], [2.0, 0.0, -6.0], 62.0))?;
    }
    for (art, _) in WAGEN {
        // (one that is not baked is not there)
        let Some(k) = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == art)) else { continue };
        let n = art.datei();
        if !["foto", "seite", "heck", "offen", "innen", "hinaus", "fahrer", "links", "fahrt", "blau1", "blau2", "blau_heck", "beladen", "bank", "wrack1", "wrack1_heck", "wrack2", "wrack2_heck"].iter().any(|b| will(&format!("{n}_{b}"))) {
            continue;
        }
        let x = sichten(art);
        let l = der(&st.s, k).lage(&st.s.sim);
        bei(st, &format!("{n}_foto"), &l, x.foto)?;
        bei(st, &format!("{n}_seite"), &l, ([1.65 * der(&st.s, k).bau.halb.z, 1.7, 0.0], [0.0, 1.5, 0.0], 62.0))?;
        bei(st, &format!("{n}_heck"), &l, x.heck)?;
        st.s.panzer_aussteigen();
        st.s.benutzen(&format!("panzer:{k}"));
        lauf(&mut st.s, 30, &RUHE);
        // ---- open
        st.s.tick(&Eingabe { auf: true, ..RUHE });
        lauf(&mut st.s, 60 * 14, &RUHE);
        bei(st, &format!("{n}_offen"), &l, x.heck)?;
        bei(st, &format!("{n}_innen"), &l, x.hinein)?;
        bei(st, &format!("{n}_hinaus"), &l, x.hinaus)?;
        if art == Art::LkwZwei {
            let bett = der(&st.s, k).bau.bett().ok_or("der Lkw hat keine Ladefläche")?;
            let bis = |z: f64| l.transform_point(Vec3::new(0.0, bett[0] + 0.03, z));
            let gier = crate::sanplatz::GIER;
            if let Some(g) = st.s.gefecht.as_mut() {
                for (a, z) in [("ladung_palette", bett[1] + 0.7), ("ladung_palette_kanister", bett[1] + 1.95), ("ladung_kiste_gross", bett[2] - 0.8)] {
                    g.ladung.dazu(&mut st.s.sim, crate::t_ladung::nr(a), bis(z), gier);
                }
            }
            lauf(&mut st.s, 60, &RUHE);
        }
        st.s.tick(&Eingabe { auf: true, ..RUHE });
        lauf(&mut st.s, 60 * 14, &RUHE);
        if art == Art::LkwZwei {
            bei(st, &format!("{n}_beladen"), &l, ([4.6, 3.4, -6.0], [0.0, 1.7, -1.0], 48.0))?;
            bei(st, &format!("{n}_bank"), &l, x.hinein)?;
        }
        // ---- its driver's view: ahead, to the left
        for (name, seite) in [("fahrer", 0.0), ("links", -0.75)] {
            if will(&format!("{n}_{name}")) {
                st.s.tick(&Eingabe { platz: Some(0), ..RUHE });
                lauf(&mut st.s, 40, &RUHE);
                st.s.tick(&Eingabe { blick_x: seite, umsehen: true, ..RUHE });
                lauf(&mut st.s, 2, &Eingabe { umsehen: true, ..RUHE });
                st.bild(m);
                st.bild(m);
                let img = st.bild_lesen(14)?;
                fehler += u32::from(!speichern(dir, &format!("{n}_{name}"), &img, w, h));
            }
        }
        // ---- the blue lights: the round's one half, the other
        if art.sanitaet() {
            st.s.tick(&Eingabe { nebel: true, ..RUHE });
            for (name, lampe, b) in [("blau1", 0, x.foto), ("blau2", 1, x.foto), ("blau_heck", 0, x.heck)] {
                let mut n2 = 0;
                while blitz(st.s.takt, lampe) < 1.0 && n2 < 200 {
                    st.s.tick(&RUHE);
                    n2 += 1;
                }
                bei(st, &format!("{n}_{name}"), &l, b)?;
                st.s.tick(&RUHE);
            }
            st.s.tick(&Eingabe { nebel: true, ..RUHE });
        }
        // ---- from outside as the player drives it
        if will(&format!("{n}_fahrt")) {
            st.s.tick(&Eingabe { platz: Some(2), ..RUHE });
            lauf(&mut st.s, 60 * 2, &Eingabe { vor: 0.5, ..RUHE });
            st.bild(m);
            st.bild(m);
            let img = st.bild_lesen(14)?;
            fehler += u32::from(!speichern(dir, &format!("{n}_fahrt"), &img, w, h));
        }
        // ---- the ends of it
        for (nr, ende, takte) in [(1, Ende::Beschaedigt, 240), (2, Ende::Ausgebrannt, 60 * 45)] {
            if !will(&format!("{n}_wrack{nr}")) && !will(&format!("{n}_wrack{nr}_heck")) {
                continue;
            }
            st.s.panzer_aussteigen();
            st.s.panzer_zuruecksetzen();
            lauf(&mut st.s, 60, &RUHE);
            if let Some(g) = st.s.gefecht.as_mut() {
                g.beenden(&mut st.s.sim, k, ende, nr == 2);
            }
            lauf(&mut st.s, takte, &RUHE);
            let l = der(&st.s, k).lage(&st.s.sim);
            bei(st, &format!("{n}_wrack{nr}"), &l, x.foto)?;
            bei(st, &format!("{n}_wrack{nr}_heck"), &l, x.heck)?;
        }
        st.s.panzer_aussteigen();
        st.s.panzer_zuruecksetzen();
        lauf(&mut st.s, 60, &RUHE);
    }
    Ok(fehler)
}
