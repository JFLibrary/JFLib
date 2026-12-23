// t_containerplatz -- (Munster) game2 --test container, its second part: the containers' yard as it stands in the game (containerplatz.rs), on the training
// area's own ground; and the pictures of it all (--munster-bilder DIR --nur container)
//
//   platz     what stands there stands on concrete, still, tied down as it says; after a fight begins and ends the loaded lorry is loaded again
//   auf       from its place the empty lorry takes the container behind it, drives out onto the heath with it, sets it down there, on soft ground
//   heber     from its place the lifter takes what lies across before it, puts it onto the empty lorry, the lorry drives off with it
//   baum      on the heath the lifter drives on through a tree, its frame bare, then with a container on it: the tree falls, as before every other vehicle
//   stellen   (cmd 37 N) the player beside the empty lorry, the loaded one, the lifter, the container that lies across (window scripts)

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::container::{Halt, LADEPRITSCHE};
use game2_core::munster::Gelaende;
use game2_core::panzer::Ende;
use game2_core::spiel::{Eingabe, Spiel};
use physics::{Iso, Vec3};

use crate::bilder::Studio;
use crate::containerplatz::{lasten, HOF, PLAETZE, WAGEN};
use crate::t_anhaenger::Foto;
use crate::t_container::{auf_oder_ab, greift, halt, weiter, wo, V};
use crate::t_jet::NICHTS;
use crate::t_panzer::{lage, lauf};
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    for (n, f) in [("platz", platz as fn(&mut Ctx, &Arc<Gelaende>) -> Result<(), String>), ("auf", auf), ("heber", heber), ("baum", baum)] {
        if let Err(e) = f(c, &g) {
            c.check(false, || format!("Containerplatz, {n}: {e}"));
        }
    }
}

/// the three vehicles' numbers in the order of WAGEN
fn wagen(s: &Spiel) -> Result<[usize; 3], String> {
    let g = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    let mut v = g.panzer.iter().filter(|p| crate::containerplatz::nur_dort(p.bau.art)).map(|p| p.nr);
    let mut n = || v.next().ok_or_else(|| String::from("es fehlt eins der drei Fahrzeuge"));
    Ok([n()?, n()?, n()?])
}

fn einsteigen(s: &mut Spiel, k: usize) {
    s.panzer_aussteigen();
    s.benutzen(&format!("panzer:{k}"));
    lauf(s, 30, &NICHTS);
}

fn hin(s: &mut Spiel, k: usize, o: Vec3, gier: f64) {
    crate::t_anhaenger::hinsetzen(s, k, o, gier);
    lauf(s, 90, &NICHTS);
}

fn alle(s: &Spiel) -> Vec<Iso> {
    s.gefecht.as_ref().map_or(Vec::new(), |g| g.aufsaetze.alle.iter().map(|a| a.lage).collect())
}

fn weit(a: &[Iso], b: &[Iso]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a.pos - b.pos).length().max(1.0 - b.rot.rotate(Vec3::Y).dot(a.rot.rotate(Vec3::Y)))).fold(if a.len() == b.len() { 0.0 } else { 99.0 }, f64::max)
}

fn platz(c: &mut Ctx, gel: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(gel)?;
    let w = wagen(&s)?;
    let n = PLAETZE.len();
    lauf(&mut s, 60, &NICHTS);
    let g = s.gefecht.as_ref().ok_or("gefecht")?;
    c.check(g.aufsaetze.alle.len() == n + 1 && halt(&s, n) == Halt::Fahrzeug { k: w[1] }, || format!("es stehen {} da, der letzte: {:?}", g.aufsaetze.alle.len(), halt(&s, n)));
    // ---- all of it on the yard, each on its own place
    let mut draussen = Vec::new();
    let mut pruefen = |was: String, l: &Iso, b: f64, lang: f64| {
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let q = l.transform_point(Vec3::new(x * b, 0.0, z * lang));
            if q.x < HOF[0] || q.x > HOF[2] || q.z < HOF[1] || q.z > HOF[3] {
                draussen.push(format!("{was} bei {:.1}, {:.1}", q.x, q.z));
            }
        }
    };
    for (i, a) in g.aufsaetze.alle.iter().enumerate() {
        pruefen(format!("Nummer {i}"), &a.lage, 1.22, 3.13);
    }
    for k in w {
        let q = &g.panzer[k];
        pruefen(format!("{}", q.bau.art.name()), &q.lage(&s.sim), q.bau.halb.x, q.bau.halb.z);
    }
    c.check(draussen.is_empty(), || format!("nicht auf dem Platz: {draussen:?}"));
    let steht: Vec<Halt> = (0..n).map(|i| halt(&s, i)).collect();
    let soll: Vec<Halt> = (0..n).map(|i| Halt::Steht { auf: (i > 0 && PLAETZE[i].2 == PLAETZE[i - 1].2).then(|| i - 1) }).collect();
    c.check(steht == soll, || format!("sie stehen {steht:?}"));
    // ---- what is on the racks: tied down or not
    let auf = |s: &Spiel| s.gefecht.as_ref().map_or([0; 2], |g| [g.ladung.stuecke.iter().filter(|x| matches!(x.halt, game2_core::ladung::Halt::Aufsatz { .. })).count(), (0..n + 1).filter(|&i| g.lose(&s.sim, i)).count()]);
    let lose: usize = PLAETZE.iter().filter(|p| p.0 == LADEPRITSCHE && !p.3.is_empty() && !p.4).map(|p| p.3.len()).sum();
    c.check(auf(&s) == [lasten() - lose, 1], || format!("verzurrt sind {:?} (Lasten, lose Pritschen), da sind {} Lasten, {lose} davon lose", auf(&s), lasten()));
    // ---- still, for a long time (the one on the lorry: once that has settled on its springs)
    lauf(&mut s, 60 * 4, &NICHTS);
    let a = alle(&s);
    let last = |s: &Spiel| s.gefecht.as_ref().map_or(Vec::new(), |g| g.ladung.lagen(&s.sim).into_iter().flatten().collect::<Vec<_>>());
    let l = last(&s);
    lauf(&mut s, 60 * 20, &NICHTS);
    c.check(a[..n] == alle(&s)[..n] && weit(&a, &alle(&s)) < 0.01 && weit(&l, &last(&s)) < 0.01, || format!("nach 20 s: {:.4} m, die Lasten {:.4} m", weit(&a, &alle(&s)), weit(&l, &last(&s))));
    // ---- the drivers sit in their cabs, nobody stands in a hatch that is not there; what stands on the ground presses down what grows there, what
    // stands on another one or on the lorry does not
    let g = s.gefecht.as_ref().ok_or("gefecht")?;
    let steht = |k: usize| {
        let mut st = g.panzer[k].stand(&s.sim);
        st.luke = 1.0;
        crate::bild_panzer::kommandant(&g.panzer[k].bau, &st).is_some()
    };
    let hx = g.panzer.iter().position(|p| p.bau.art == Art::LkwHx).ok_or("kein Lkw mit Luke")?;
    c.check(!w.into_iter().any(steht) && steht(hx), || format!("in einer Luke stehen {:?}, im Lkw mit Luke {}", w.map(steht), steht(hx)));
    let platt: Vec<bool> = g.aufsaetze.alle.iter().map(|a| crate::bild_container::steht_auf(&a.lage, &|x, z| gel.hoehe(x, z))).collect();
    let soll_platt: Vec<bool> = (0..=n).map(|i| halt(&s, i) == Halt::Steht { auf: None }).collect();
    c.check(platt == soll_platt, || format!("das Gras liegt platt unter {platt:?}, es stehen am Boden {soll_platt:?}"));
    // ---- a fight begins: they stay; all put back: the loaded one is loaded, everything at its place
    einsteigen(&mut s, w[0]);
    c.check(auf_oder_ab(&mut s) && halt(&s, 0) == Halt::Fahrzeug { k: w[0] }, || format!("vom Stellplatz aus: {:?} {:?}", halt(&s, 0), crate::t_container::stand(&s)));
    s.tick(&Eingabe { zuruecksetzen: true, ..NICHTS });
    lauf(&mut s, 90, &NICHTS);
    let zurueck = weit(&a, &alle(&s));
    c.check(auf(&s) == [lasten() - lose, 1] && (0..n).all(|i| i == 0 || halt(&s, i) == soll[i]) && halt(&s, n) == Halt::Fahrzeug { k: w[1] }, || format!("zurückgestellt: {:?}, der letzte {:?}, {zurueck:.3} m daneben", auf(&s), halt(&s, n)));
    Ok(())
}

/// out of the yard onto the heath: the lorry put there with what it has on its back (it is a part of it)
fn auf(c: &mut Ctx, gel: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(gel)?;
    let w = wagen(&s)?;
    einsteigen(&mut s, w[0]);
    c.check(auf_oder_ab(&mut s), || format!("er nimmt den Container hinter sich nicht auf: {:?}", crate::t_container::stand(&s)));
    if halt(&s, 0) != (Halt::Fahrzeug { k: w[0] }) {
        return Err(String::from("ohne Container geht es nicht weiter"));
    }
    // ---- on several places of the heath: over it for a hundred metres, set down, taken up again, driven on
    let mut n_geht = 0;
    let mut warum = Vec::new();
    for (x, z, gier) in [(-20.0, 240.0, 0.4), (-120.0, 330.0, 2.0), (90.0, 200.0, -1.2), (-250.0, 420.0, 1.1)] {
        hin(&mut s, w[0], Vec3::new(x, gel.hoehe(x, z) + 0.10, z), gier);
        weiter(&mut s, 60.0, 6.0, 0.05);
        let weg = game2_core::container::schief(lage(&s).rot).to_degrees();
        s.tick(&V);
        let grund = s.meldung.take().map(|m| m.text);
        let mut takte = 0;
        while s.gefecht.as_ref().is_some_and(|g| g.haken_arbeitet(w[0])) && takte < 60 * 70 {
            s.tick(&NICHTS);
            takte += 1;
        }
        if halt(&s, 0) != (Halt::Steht { auf: None }) {
            warum.push(format!("{x}/{z}: {grund:?}, {weg:.1} Grad"));
            continue;
        }
        n_geht += 1;
        let l = wo(&s, 0);
        c.check(game2_core::container::schief(l.rot) < 1e-9, || format!("auf der Heide bei {x}, {z} steht er {:.2} Grad schief", game2_core::container::schief(l.rot).to_degrees()));
        // (the lorry goes, comes back: it stands as it stood)
        weiter(&mut s, 12.0, 4.0, 0.0);
        lauf(&mut s, 60 * 5, &NICHTS);
        c.check(wo(&s, 0) == l, || format!("auf der Heide bei {x}, {z} wandert er"));
        // (put before it again, a hand's breadth beside and a little askew)
        let d = l.rot.rotate(Vec3::Z);
        let o = l.transform_point(Vec3::new(0.12, 0.0, 3.129 + 1.5 + 4.62));
        hin(&mut s, w[0], Vec3::new(o.x, gel.hoehe(o.x, o.z) + 0.10, o.z), physics::math::atan2(-d.x, -d.z) + 0.03);
        c.check(auf_oder_ab(&mut s) && halt(&s, 0) == Halt::Fahrzeug { k: w[0] }, || format!("auf der Heide bei {x}, {z}: wieder auf: {:?}", crate::t_container::stand(&s)));
    }
    c.check(n_geht >= 3, || format!("auf der Heide setzt er nur an {n_geht} von 4 Stellen ab: {warum:?}"));
    c.note(&format!("auf der Heide: an {n_geht} von 4 Stellen abgesetzt und wieder aufgenommen; {warum:?}"));
    Ok(())
}

fn heber(c: &mut Ctx, gel: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_munster::spiel(gel)?;
    let w = wagen(&s)?;
    let quer = PLAETZE.len() - 1;
    einsteigen(&mut s, w[2]);
    let l = lage(&s);
    let v = l.inverse_transform_point(wo(&s, quer).pos).z;
    weiter(&mut s, v - 6.0, 2.0, 0.0);
    c.check(greift(&mut s) && halt(&s, quer) != (Halt::Steht { auf: None }), || format!("der Heber nimmt den Container vor sich nicht: {:?}", s.gefecht.as_ref().and_then(|g| g.heberstand(&s.sim))));
    // ---- the empty lorry comes across before it
    let l = lage(&s);
    let o = l.transform_point(Vec3::new(1.92, 0.0, 7.6));
    hin(&mut s, w[0], Vec3::new(o.x, gel.hoehe(o.x, o.z) + 0.05, o.z), 0.0);
    c.check(greift(&mut s) && halt(&s, quer) == Halt::Fahrzeug { k: w[0] }, || format!("der Heber setzt ihn nicht auf den Lkw: {:?} {:?}", halt(&s, quer), s.gefecht.as_ref().and_then(|g| g.heberstand(&s.sim))));
    einsteigen(&mut s, w[0]);
    let a = lage(&s).pos;
    weiter(&mut s, 5.0, 3.0, 0.0);
    c.check((lage(&s).pos - a).length() > 4.5, || String::from("der Lkw fährt mit dem Container nicht ab"));
    Ok(())
}

fn baum(c: &mut Ctx, gel: &Arc<Gelaende>) -> Result<(), String> {
    // (a tree that stands by itself on even land, free for 34 m before it and 24 m behind)
    let ort = gel.baeume.iter().map(|b| b.ort).find(|o| {
        o.x.abs() < 400.0 && o.z.abs() < 550.0
            && !gel.baeume.iter().any(|b| b.ort != *o && (b.ort.x - o.x).abs() < 7.0 && b.ort.z - o.z > -24.0 && b.ort.z - o.z < 34.0)
            && !gel.bauten.iter().any(|b| (b.ort.x - o.x).abs() < 40.0 && (b.ort.z - o.z).abs() < 60.0)
            && (-5i32..8).all(|k| (gel.hoehe(o.x, o.z + 4.0 * f64::from(k)) - o.y).abs() < 0.04 * 4.0 * f64::from(k.abs()) + 0.10)
    });
    let ort = ort.ok_or("kein Baum für sich allein")?;
    for last in [false, true] {
        let mut s = crate::t_munster::spiel(gel)?;
        let w = wagen(&s)?;
        hin(&mut s, w[2], Vec3::new(ort.x, gel.hoehe(ort.x, ort.z + 26.0) + 0.10, ort.z + 26.0), 0.0);
        einsteigen(&mut s, w[2]);
        if last {
            let (z, Some(g)) = (ort.z + 26.0 - 5.2, s.gefecht.as_mut()) else { return Err("gefecht".into()) };
            let n = g.aufsaetze.dazu(&mut s.sim, game2_core::container::CONTAINER, 0, Vec3::new(ort.x, gel.hoehe(ort.x, z), z), core::f64::consts::FRAC_PI_2);
            lauf(&mut s, 60, &NICHTS);
            c.check(greift(&mut s) && s.gefecht.as_ref().is_some_and(|g| g.am_rahmen(w[2]) == Some(n)), || format!("Baum: er nimmt den Container nicht: {:?}", s.gefecht.as_ref().and_then(|g| g.heberstand(&s.sim))));
        }
        let steht = |s: &Spiel| s.karte.as_ref().is_some_and(|k| !k.gefallen.iter().any(|f| gel.baeume[f.baum].ort == ort));
        let vorher = steht(&s);
        // (it falls as the frame comes to it, not when that has gone through it)
        let (mut t, mut faellt) = (0, 0.0);
        while lage(&s).pos.z > ort.z - 12.0 && t < 60 * 40 {
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
            t += 1;
            if faellt == 0.0 && !steht(&s) {
                faellt = lage(&s).pos.z - ort.z;
            }
        }
        let l = lage(&s).pos;
        let bug = s.gefecht.as_ref().map_or(0.0, |g| g.panzer[w[2]].bau.halb.z);
        c.check(faellt > bug + 1.0 && faellt < bug + 6.0, || format!("Baum, Last {last}: er fällt {faellt:.1} m vor der Mitte des Hebers, dessen Bug ist bei {bug:.1} m"));
        c.check(vorher && !steht(&s) && l.z <= ort.z - 12.0 && (l.x - ort.x).abs() < 1.0, || format!("Baum bei {:.0}, {:.0}, Last {last}: stand {vorher}, steht {}, der Heber ist nach {t} Takten {:.1} m vor ihm", ort.x, ort.z, steht(&s), l.z - ort.z));
    }
    Ok(())
}

/// (cmd 37 N) on foot beside the empty lorry's door (0), the loaded one's (1), the lifter's (2), behind the container that lies across (3); 4: the
/// lifter ahead, 6 m before that container, the player in it
pub fn stellen(s: &mut Spiel, n: usize) -> Result<Option<(Vec3, Vec3)>, String> {
    let w = wagen(s)?;
    let l = |s: &Spiel, k: usize| s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[k].lage(&s.sim));
    let quer = PLAETZE.len() - 1;
    Ok(match n {
        0 | 1 => Some((l(s, w[n]).transform_point(Vec3::new(2.4, 0.1, 3.9)), l(s, w[n]).transform_point(Vec3::new(0.0, 1.6, 3.9)))),
        2 => Some((l(s, w[2]).transform_point(Vec3::new(2.9, 0.1, 0.0)), l(s, w[2]).transform_point(Vec3::new(0.0, 1.8, 0.0)))),
        3 => Some((wo(s, quer).transform_point(Vec3::new(0.3, 0.05, -4.6)), wo(s, quer).transform_point(Vec3::new(0.0, 1.2, 0.0)))),
        4 => {
            let q = wo(s, quer).pos + Vec3::new(-6.2, 0.05, 0.0);
            einsteigen(s, w[2]);
            hin(s, w[2], q, WAGEN[2].1[2]);
            None
        }
        _ => return Err(format!("container: {n} gibt es nicht")),
    })
}

/// (--munster-bilder DIR --nur container, or one of its pictures)
pub fn bilder(st: &mut Studio, foto: &mut Foto, will: &dyn Fn(&str) -> bool) -> Result<(), String> {
    let gel = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    let w = wagen(&st.s)?;
    let quer = PLAETZE.len() - 1;
    let von = |s: &Spiel, k: usize, x: f64, y: f64, z: f64| s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[k].lage(&s.sim).transform_point(Vec3::new(x, y, z)));
    lauf(&mut st.s, 120, &NICHTS);
    let c = |x: f64, y: f64, z: f64| Vec3::new(x, gel.hoehe(x, z) + y, z);
    foto(st, "container_platz", c(118.0, 9.0, 930.0), c(158.0, 0.5, 956.0), 62.0)?;
    foto(st, "container_platz_oben", c(160.0, 42.0, 925.0), c(160.0, 0.0, 954.0), 60.0)?;
    foto(st, "container_reihe", c(152.0, 2.4, 946.0), c(158.0, 1.0, 961.0), 62.0)?;
    for (k, n) in [(0, "container_lkw"), (2, "containerheber")] {
        let s = &st.s;
        let f = if k == 0 { 1.0 } else { 1.12 };
        let (a, b) = ([von(s, w[k], 5.6 * f, 2.2 * f, 10.8 * f), von(s, w[k], -6.6 * f, 3.4 * f, -9.6 * f), von(s, w[k], 13.0 * f, 2.2, 0.0)], von(s, w[k], 0.0, 1.8, 0.4));
        foto(st, &format!("{n}_vorn"), a[0], b, 46.0)?;
        foto(st, &format!("{n}_heck"), a[1], b, 46.0)?;
        foto(st, &format!("{n}_seite"), a[2], b, 52.0)?;
    }
    let (a, b) = (von(&st.s, w[1], 6.4, 3.4, -8.6), von(&st.s, w[1], 0.0, 1.6, -1.6));
    foto(st, "container_pritsche_auf_lkw", a, b, 50.0)?;
    // ---- into the one that lies across: its doors open, the boxes on both sides
    if will("container_innen") || will("container_tueren") {
        if let Some(g) = st.s.gefecht.as_mut() {
            g.aufsaetze.alle[quer].offen = true;
            g.aufsaetze.alle[0].offen = true;
        }
        lauf(&mut st.s, 60 * 4, &NICHTS);
        let l = wo(&st.s, quer);
        foto(st, "container_tueren", l.transform_point(Vec3::new(2.2, 1.9, -8.4)), l.transform_point(Vec3::new(0.0, 1.2, -2.0)), 52.0)?;
        foto(st, "container_innen", l.transform_point(Vec3::new(0.0, 1.75, -2.9)), l.transform_point(Vec3::new(0.0, 1.2, 1.5)), 74.0)?;
        if let Some(g) = st.s.gefecht.as_mut() {
            g.aufsaetze.alle[quer].offen = false;
            g.aufsaetze.alle[0].offen = false;
        }
        lauf(&mut st.s, 60 * 4, &NICHTS);
    }
    // ---- the hook's whole way from the side, a picture every few seconds; the drivers' views
    einsteigen(&mut st.s, w[0]);
    if ["container_auf", "container_fahrer"].iter().any(|n| will(n)) {
        let l = lage(&st.s);
        let (a, b) = (l.transform_point(Vec3::new(17.5, 2.6, -5.0)), l.transform_point(Vec3::new(0.0, 2.3, -5.0)));
        foto(st, "container_fahrer_vor", l.transform_point(Vec3::new(4.2, 3.0, 9.0)), l.transform_point(Vec3::new(0.0, 1.8, -5.0)), 60.0)?;
        st.s.tick(&V);
        let mut t = 1;
        for (i, z) in [2.0, 6.0, 9.5, 13.0, 16.5, 19.5, 23.0, 26.0, 29.0].into_iter().enumerate() {
            while f64::from(t) < z * 60.0 {
                st.s.tick(&NICHTS);
                t += 1;
            }
            foto(st, &format!("container_auf_{i}"), a, b, 48.0)?;
        }
        lauf(&mut st.s, 60, &NICHTS);
        let l = lage(&st.s);
        foto(st, "container_auf_beladen", l.transform_point(Vec3::new(6.4, 2.6, 10.6)), l.transform_point(Vec3::new(0.0, 2.0, -1.0)), 50.0)?;
    } else {
        auf_oder_ab(&mut st.s);
    }
    // ---- a rack with pallets tied down on it, half way up (as beside a template: the rack tilted, the arm over it)
    if will("container_pritsche_zieht") {
        if st.s.gefecht.as_ref().is_some_and(|g| g.aufsaetze.auf_fahrzeug(w[0]).is_some()) {
            auf_oder_ab(&mut st.s);
        }
        let [x, z, _] = PLAETZE[4].2;
        hin(&mut st.s, w[0], c(x, 0.05, z - 9.3), 0.0);
        st.s.tick(&V);
        lauf(&mut st.s, 60 * 16, &NICHTS);
        foto(st, "container_pritsche_zieht", c(x - 13.5, 2.6, z - 13.0), c(x, 2.1, z - 6.6), 56.0)?;
        greift_zu_ende(&mut st.s);
        lauf(&mut st.s, 60 * 20, &NICHTS);
        foto(st, "container_pritsche_oben", c(x - 9.5, 3.2, z - 18.0), c(x, 1.8, z - 9.0), 52.0)?;
        auf_oder_ab(&mut st.s);
        let [x, z, gier] = WAGEN[0].1;
        hin(&mut st.s, w[0], c(x, 0.05, z), gier);
        auf_oder_ab(&mut st.s);
    }
    // ---- on the heath, across a slope: where it stands on its feet
    if ["container_hang", "container_heide"].iter().any(|n| will(n)) {
        let mut best: Option<(f64, f64, f64, f64)> = None;
        for i in -12..12 {
            for k in 0..24 {
                let (x, z) = (f64::from(i) * 22.0, 120.0 + f64::from(k) * 20.0);
                let h = |dx: f64, dz: f64| gel.hoehe(x + dx, z + dz);
                // (4 to 5 degrees, even over 24 m)
                let (gx, gz) = ((h(8.0, 0.0) - h(-8.0, 0.0)) / 16.0, (h(0.0, 8.0) - h(0.0, -8.0)) / 16.0);
                let krumm = [(8.0, 0.0), (-8.0, 0.0), (0.0, 8.0), (0.0, -8.0), (4.0, 4.0), (-4.0, 4.0)].iter().map(|(a, b)| (h(*a, *b) - h(0.0, 0.0) - gx * a - gz * b).abs()).fold(0.0, f64::max);
                let g = physics::math::sqrt(gx * gx + gz * gz);
                // (not where reeds stand: they grow at the river's height)
                let schilf = [-20.0, 0.0, 20.0].iter().any(|d| [h(*d, 0.0), h(0.0, *d)].iter().any(|y| (y - game2_core::fluss::SPIEGEL).abs() < 0.6));
                if !schilf && game2_core::munster::wald(x, z) < 0.1 && g > 0.045 && g < 0.085 && best.is_none_or(|b| krumm < b.3) {
                    best = Some((x, z, physics::math::atan2(gx, gz) + core::f64::consts::FRAC_PI_2, krumm));
                }
            }
        }
        let (x, z, gier, _) = best.ok_or("kein Hang")?;
        hin(&mut st.s, w[0], Vec3::new(x, gel.hoehe(x, z) + 0.10, z), gier);
        let l = lage(&st.s);
        foto(st, "container_heide", l.transform_point(Vec3::new(7.5, 2.4, 11.0)), l.transform_point(Vec3::new(0.0, 1.8, -1.0)), 50.0)?;
        st.s.tick(&V);
        lauf(&mut st.s, 60 * 12, &NICHTS);
        foto(st, "container_hang_unterwegs", l.transform_point(Vec3::new(15.0, 2.6, -6.0)), l.transform_point(Vec3::new(0.0, 1.8, -6.0)), 52.0)?;
        lauf(&mut st.s, 60 * 40, &NICHTS);
        weiter(&mut st.s, 7.0, 3.0, 0.0);
        let l = wo(&st.s, 0);
        foto(st, "container_hang", l.transform_point(Vec3::new(9.0, 1.5, 8.0)), l.transform_point(Vec3::new(0.0, 1.2, 0.0)), 50.0)?;
        foto(st, "container_hang_fuss", l.transform_point(Vec3::new(3.6, 0.7, 5.6)), l.transform_point(Vec3::new(1.0, 0.0, 2.9)), 40.0)?;
        foto(st, "container_hang_kante", l.transform_point(Vec3::new(6.5, 1.4, 6.0)), l.transform_point(Vec3::new(0.0, 0.9, 0.6)), 44.0)?;
    }
    // ---- the lifter: over it, up, onto the lorry, on top of another; a rack
    if will("heber") || will("container_heber") {
        stellen(&mut st.s, 4)?;
        let l = lage(&st.s);
        let (a, b) = (l.transform_point(Vec3::new(14.0, 3.0, 9.5)), l.transform_point(Vec3::new(0.0, 2.6, 3.0)));
        foto(st, "container_heber_0", a, b, 60.0)?;
        st.s.tick(&V);
        for (i, t) in [6, 5, 5, 5].into_iter().enumerate() {
            lauf(&mut st.s, 60 * t, &NICHTS);
            foto(st, &format!("container_heber_{}", i + 1), a, b, 60.0)?;
        }
        greift_zu_ende(&mut st.s);
        let o = l.transform_point(Vec3::new(1.92, 0.0, 7.6));
        // (what the first lorry still has on its back it puts down on the free ground first)
        if st.s.gefecht.as_ref().is_some_and(|g| g.aufsaetze.auf_fahrzeug(w[0]).is_some()) {
            einsteigen(&mut st.s, w[0]);
            hin(&mut st.s, w[0], c(140.0, 0.05, 950.0), core::f64::consts::FRAC_PI_2);
            auf_oder_ab(&mut st.s);
            einsteigen(&mut st.s, w[2]);
        }
        hin(&mut st.s, w[0], Vec3::new(o.x, gel.hoehe(o.x, o.z) + 0.05, o.z), 0.0);
        st.s.tick(&V);
        for i in 0..4 {
            lauf(&mut st.s, 60 * 5, &NICHTS);
            foto(st, &format!("container_heber_lkw_{i}"), a, b, 60.0)?;
        }
        greift_zu_ende(&mut st.s);
    }
    if will("container_stapel") {
        // (two across before the lifter between the lorries: the nearer one onto the farther one)
        hin(&mut st.s, w[2], c(144.0, 0.05, 948.0), -core::f64::consts::FRAC_PI_2);
        einsteigen(&mut st.s, w[2]);
        if let Some(g) = st.s.gefecht.as_mut() {
            for (x, schief) in [(149.0, 0.03), (152.0, -0.02)] {
                g.aufsaetze.dazu(&mut st.s.sim, game2_core::container::CONTAINER, 0, c(x, 0.0, 948.0), core::f64::consts::PI + schief);
            }
        }
        lauf(&mut st.s, 60, &NICHTS);
        let (a, b) = (c(161.0, 3.4, 939.0), c(149.0, 2.6, 948.0));
        foto(st, "container_stapel_0", a, b, 60.0)?;
        greift(&mut st.s);
        foto(st, "container_stapel_1", a, b, 60.0)?;
        st.s.tick(&V);
        lauf(&mut st.s, 60 * 11, &NICHTS);
        foto(st, "container_stapel_2", a, b, 60.0)?;
        greift_zu_ende(&mut st.s);
        foto(st, "container_stapel_3", a, b, 60.0)?;
    }
    // ---- both wrecks of both
    for (k, n) in [(0, "container_wrack"), (2, "containerheber_wrack")] {
        if !will(n) {
            continue;
        }
        // (the other one back to its place: nothing stands before the picture)
        let [x, z, gier] = WAGEN[2 - k].1;
        hin(&mut st.s, w[2 - k], c(x, 0.05, z), gier);
        hin(&mut st.s, w[k], c(152.0, 0.1, 948.0), 0.6 + core::f64::consts::PI);
        for (i, ende, takte) in [(1, Ende::Beschaedigt, 240), (2, Ende::Ausgebrannt, 60 * 45)] {
            if let Some(g) = st.s.gefecht.as_mut() {
                g.panzer[w[k]].schaden.ende = None;
                g.beenden(&mut st.s.sim, w[k], ende, i == 2);
            }
            lauf(&mut st.s, takte, &NICHTS);
            let (a, b) = (von(&st.s, w[k], -7.4, 3.0, 10.6), von(&st.s, w[k], 0.0, 1.7, 0.2));
            foto(st, &format!("{n}_{i}"), a, b, 52.0)?;
            foto(st, &format!("{n}_{i}_heck"), von(&st.s, w[k], -8.0, 3.4, -9.0), b, 52.0)?;
        }
    }
    Ok(())
}

fn greift_zu_ende(s: &mut Spiel) {
    for _ in 0..60 * 60 {
        s.tick(&NICHTS);
        if s.gefecht.as_ref().is_none_or(|g| g.heber(g.mein).is_none_or(|h| h.lauf.is_none())) {
            break;
        }
    }
    lauf(s, 30, &NICHTS);
}
