// t_krater -- (Munster, military wave 1) the craters in pictures: game2 --munster-bilder DIR --nur krater (t_munster.rs calls it): one shell of
// 155 mm as it bursts, its clods in the air, the crater near and from the air; a bomb's; a black place on concrete; a shell in the wood; a
// pine shot down; a field after a barrage, and what the barrage costs a tick and a frame against the same view without it; (military wave 2) a
// grenade of the player's HK69A1 as it bursts and the small crater it leaves
//
// The shells are fired through the game's own way (Gefecht::einwurf from the self-propelled howitzer, straight down from 40 m); the bomb, which
// is no vehicle's first weapon, is put into the air as the jet's.  A frame is drawn after every tick, so that the effects begin when the
// blast does.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::gefecht::Geschoss;
use game2_core::munster::{self, Gelaende, FURT};
use game2_core::spiel::Eingabe;
use physics::Vec3;

use crate::bilder::{ansicht, Studio};
use crate::szene::Tageszeit;
use crate::t_anhaenger::Foto;
use crate::out;

/// a place of the grid on open heath near a point: level within `weit`, no tree, building, concrete or water near it
pub fn heide_platz(g: &Gelaende, x: f64, z: f64, weit: f64) -> Result<[f64; 2], String> {
    for k in 0..900 {
        let (sn, cs) = physics::math::sincos(k as f64 * 2.4);
        let r = 4.0 * physics::math::sqrt(k as f64);
        let (px, pz) = ((x + r * cs) as i64 as f64, (z + r * sn) as i64 as f64);
        let rund: Vec<(f64, f64)> = (0..16).map(|w| physics::math::sincos(w as f64 * 0.3927)).flat_map(|(s, c)| [0.5, 1.0].map(|f| (px + f * weit * c, pz + f * weit * s))).collect();
        let frei = rund.iter().all(|&(a, b)| !g.beton_da(a, b) && g.steil(a, b) < 0.12 && munster::wald(a, b) < 0.05)
            && !g.baeume.iter().any(|b| (b.ort.x - px).abs() < weit + 3.0 && (b.ort.z - pz).abs() < weit + 3.0)
            && !g.bauten.iter().any(|b| (b.ort.x - px).abs() < weit + 30.0 && (b.ort.z - pz).abs() < weit + 30.0)
            && ((px - FURT[0]).abs() > 80.0 || (pz - FURT[1]).abs() > 60.0);
        if frei {
            return Ok([px, pz]);
        }
    }
    Err(format!("kein freier Platz bei {x:.0}, {z:.0}"))
}

/// the game goes on so many ticks, a frame after each (none read back)
fn weiter(st: &mut Studio, takte: u32, m: Tageszeit, blick: Option<(Vec3, Vec3)>) -> Result<(), String> {
    for _ in 0..takte {
        st.s.tick(&Eingabe::default());
        st.bild(m);
        if let Some((a, z)) = blick {
            st.sz.bild.im_panzer = false;
            st.sz.bild.ansicht = ansicht(a, z);
        }
        st.off.frame(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
    }
    Ok(())
}

/// a shell of the self-propelled howitzer comes down at a place
fn granate(st: &mut Studio, ort: Vec3) -> Result<(), String> {
    let g = st.s.gefecht.as_mut().ok_or("kein Gefecht")?;
    let pzh = g.panzer.iter().position(|p| p.bau.w.waffen.first().is_some_and(|w| w.ladung >= 9.0)).ok_or("keine Haubitze auf dem Platz")?;
    g.einwurf(pzh, ort + Vec3::new(0.0, 40.0, 0.0), -Vec3::Y, 70.0);
    Ok(())
}

/// a bomb of 227 kg falls onto a place from 30 m, as if the jet had dropped it there
fn bombe(st: &mut Studio, ort: Vec3) -> Result<(), String> {
    let g = st.s.gefecht.as_mut().ok_or("kein Gefecht")?;
    let (von, waffe) = g.panzer.iter().enumerate().find_map(|(i, p)| p.bau.w.waffen.iter().find(|w| w.ladung >= 100.0).map(|w| (i, *w))).ok_or("kein Flugzeug mit Bomben auf dem Platz")?;
    g.geschosse.push(Geschoss { nr: u32::MAX - 1, waffe, von, ort: ort + Vec3::new(0.0, 30.0, 0.0), v: Vec3::new(0.0, -120.0, 0.0), weit: 0.0, durchschlag: waffe.durchschlag, prall: 0, ziel: None, koeder: None, leucht: true });
    Ok(())
}

fn mitte(mut v: Vec<f64>) -> (f64, f64) {
    v.sort_by(f64::total_cmp);
    (v.get(v.len() / 2).copied().unwrap_or(0.0), v.get(v.len() * 95 / 100).copied().unwrap_or(0.0))
}

/// `will`: which of them (by the beginning of their names, as --nur says)
pub fn bilder(st: &mut Studio, foto: &mut Foto, will: &dyn Fn(&str) -> bool, m: Tageszeit) -> Result<(), String> {
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    // ---- one shell of 155 mm: as it bursts, its clods in the air, the dust, the crater as it stays
    // (a part when one of its pictures is wanted)
    let teil = |namen: &[&str]| namen.iter().any(|n| will(n));
    let [x, z] = heide_platz(&g, 150.0, -350.0, 30.0)?;
    if teil(&["krater_eins_knall", "krater_eins_brocken", "krater_eins_staub", "krater_eins_nah", "krater_eins_luft"]) {
        let o = g.ort(x, z);
        let (nah, ziel) = (o + Vec3::new(-11.0, 2.6, 12.0), o + Vec3::new(0.0, 0.8, 0.0));
        granate(st, o)?;
        for (name, takte) in [("krater_eins_knall", 8), ("krater_eins_brocken", 34), ("krater_eins_staub", 120)] {
            weiter(st, takte, m, Some((nah, ziel)))?;
            foto(st, name, nah, ziel, 55.0)?;
        }
        weiter(st, 60 * 8, m, None)?;
        foto(st, "krater_eins_nah", o + Vec3::new(-6.5, 2.3, 7.0), o, 55.0)?;
        foto(st, "krater_eins_luft", o + Vec3::new(-12.0, 55.0, 30.0), o, 40.0)?;
    }
    // ---- (military wave 2) a grenade of the player's, fired on foot, comes down on the heath: its burst, its small crater (Karte::granate)
    if teil(&["krater_granate_knall", "krater_granate_nah"]) {
        let [gx, gz] = heide_platz(&g, x - 60.0, z + 40.0, 6.0)?;
        let o = g.ort(gx, gz);
        st.s.gefecht.as_mut().ok_or("kein Gefecht")?.abfeuern(game2_core::waffen::GRANATE_40, o + Vec3::new(-2.0, 25.0, 0.0), Vec3::new(6.0, -75.0, 0.0), false, None);
        let (nah, ziel) = (o + Vec3::new(-4.5, 1.6, 5.5), o + Vec3::new(0.0, 0.4, 0.0));
        weiter(st, 26, m, Some((nah, ziel)))?;
        foto(st, "krater_granate_knall", nah, ziel, 55.0)?;
        weiter(st, 60 * 6, m, None)?;
        foto(st, "krater_granate_nah", o + Vec3::new(-2.6, 1.7, 3.2), o, 55.0)?;
    }
    // ---- a bomb's crater beside it
    if teil(&["krater_bombe_knall", "krater_bombe_nah", "krater_bombe_luft"]) {
        let [bx, bz] = heide_platz(&g, x + 60.0, z, 25.0)?;
        let b = g.ort(bx, bz);
        bombe(st, b)?;
        weiter(st, 50, m, Some((b + Vec3::new(-30.0, 8.0, 34.0), b + Vec3::new(0.0, 4.0, 0.0))))?;
        foto(st, "krater_bombe_knall", b + Vec3::new(-30.0, 8.0, 34.0), b + Vec3::new(0.0, 4.0, 0.0), 55.0)?;
        weiter(st, 60 * 10, m, None)?;
        foto(st, "krater_bombe_nah", b + Vec3::new(-9.0, 3.4, 11.0), b + Vec3::new(0.0, -1.0, 0.0), 60.0)?;
        foto(st, "krater_bombe_luft", b + Vec3::new(-20.0, 80.0, 45.0), b, 40.0)?;
    }
    // ---- on the concrete of the vehicle park: a black place, no hole
    if teil(&["krater_beton"]) {
        let h = g.ort(-120.0, 790.0);
        granate(st, h)?;
        weiter(st, 60 * 6, m, None)?;
        foto(st, "krater_beton", h + Vec3::new(-5.0, 2.2, 6.0), h, 55.0)?;
    }
    // ---- a shell of 155 mm in the wood: the trees round it lie away from it
    if teil(&["krater_wald"]) {
        let w = g.baeume.iter().find(|b| b.art == 0 && munster::wald(b.ort.x, b.ort.z) > 0.9 && b.ort.x.abs().max(b.ort.z.abs()) < 900.0).ok_or("kein Wald")?.ort;
        let o = g.ort(w.x + 1.5, w.z);
        granate(st, o)?;
        weiter(st, 60 * 6, m, None)?;
        foto(st, "krater_wald", o + Vec3::new(-7.0, 17.0, 15.0), o, 60.0)?;
    }
    // ---- a pine that stands alone, shot down by the Leopard
    let einzeln = g.baeume.iter().position(|b| {
        b.art == 0 && b.ort.x.abs().max(b.ort.z.abs()) < 1000.0 && (0..8).all(|k| g.steil(b.ort.x, b.ort.z + 8.0 * k as f64) < 0.15)
            && !g.baeume.iter().any(|x| x.ort != b.ort && (x.ort.x - b.ort.x).abs() < 14.0 && (x.ort.z - b.ort.z).abs() < 70.0)
    });
    if let (true, Some(i), Some(leo)) = (teil(&["krater_baum_0", "krater_baum_1", "krater_baum_2"]), einzeln, st.s.gefecht.as_ref().and_then(|q| q.panzer.iter().position(|p| p.bau.art.datei() == "leopard"))) {
        let t = g.baeume[i].ort;
        let von = g.ort(t.x, t.z + 60.0) + Vec3::new(0.0, 2.2, 0.0);
        let d = t + Vec3::new(0.0, 1.6, 0.0) - von;
        let flug = d.length() / 1720.0;
        if let Some(q) = st.s.gefecht.as_mut() {
            q.einwurf(leo, von, (d + Vec3::new(0.0, 0.5 * 9.81 * flug * flug, 0.0)).normalize_or_zero(), 700.0);
        }
        let (a, z) = (t + Vec3::new(-19.0, 3.0, -6.0), t + Vec3::new(0.0, 5.0, -4.0));
        for (k, takte) in [(0, 24), (1, 36), (2, 100)] {
            weiter(st, takte, m, Some((a, z)))?;
            foto(st, &format!("krater_baum_{k}"), a, z, 60.0)?;
        }
    }
    // ---- a barrage on a field of heath: what a tick and a frame cost meanwhile, against the same view before it
    if !teil(&["krater_feld", "krater_feld_luft"]) {
        return Ok(());
    }
    let [fx, fz] = heide_platz(&g, -150.0, -450.0, 40.0)?;
    let f = g.ort(fx, fz);
    let (a, z) = (f + Vec3::new(-40.0, 14.0, 58.0), f + Vec3::new(0.0, 0.0, -6.0));
    let ts = st.dev.create_timestamps(2).map_err(|e| format!("{e}"))?;
    let miss = |st: &mut Studio, feuer: bool| -> Result<[(f64, f64); 3], String> {
        let mut zeiten: [Vec<f64>; 3] = Default::default();
        let mut wurf = base::rng::Pcg32::derive(0x6665_6C64, 1);
        for n in 0..360u32 {
            if feuer && n % 12 == 0 {
                let (u, v) = (wurf.f64() - 0.5, wurf.f64() - 0.5);
                granate(st, g.ort(fx + 80.0 * u, fz + 80.0 * v))?;
            }
            let t0 = plat::time_us();
            st.s.tick(&Eingabe::default());
            zeiten[0].push((plat::time_us() - t0) as f64 / 1000.0);
            st.bild(m);
            st.sz.bild.im_panzer = false;
            st.sz.bild.ansicht = ansicht(a, z);
            if n % 2 == 0 {
                let (_, vor, _) = st.off.frame_zeiten(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
                zeiten[1].push(vor as f64 / 1000.0);
            } else {
                zeiten[2].push(st.off.frame_gpu(&st.dev, &mut st.sz, &ts).map_err(|e| format!("{e}"))?);
            }
        }
        Ok(zeiten.map(mitte))
    };
    let ruhig = miss(st, false)?;
    let feuer = miss(st, true)?;
    let brocken = st.s.karte.as_ref().map_or(0, |k| k.brocken.len());
    out(&format!("  Sperrfeuer, 30 Granaten in 6 s auf 80 x 80 m, Median und 95 %: Takt {:.2} / {:.2} ms (vorher {:.2} / {:.2}), Vorbereiten {:.2} / {:.2} ms (vorher {:.2} / {:.2}), GPU {:.2} / {:.2} ms (vorher {:.2} / {:.2}); zuletzt {brocken} Brocken in der Luft\n",
        feuer[0].0, feuer[0].1, ruhig[0].0, ruhig[0].1, feuer[1].0, feuer[1].1, ruhig[1].0, ruhig[1].1, feuer[2].0, feuer[2].1, ruhig[2].0, ruhig[2].1));
    weiter(st, 60 * 8, m, None)?;
    foto(st, "krater_feld", a, z, 55.0)?;
    foto(st, "krater_feld_luft", f + Vec3::new(-30.0, 160.0, 90.0), f, 40.0)?;
    Ok(())
}
