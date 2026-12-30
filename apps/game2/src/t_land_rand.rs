// t_land_rand -- the ponds of the places as bodies meet them, the verges of country roads as one sees them (game2 --test landstrich --teil rand_wasser
// [--boden-samen N]).  Whether every pond is a water, keeps to its bed and has depth: landstrich/weiher.rs, part `regeln`.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::autos::Wagenart;
use game2_core::flugplatz::Land;
use game2_core::land_boden;
use game2_core::munster::Gelaende;
use game2_core::spiel::Eingabe;
use landstrich::wege::{Art, Streifen};
use physics::math::sqrt;
use physics::Vec3;

use crate::bild_land;
use crate::t_land_boden::{gier, spiel};
use crate::t_land_fahren::{drin, hinstellen};
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    bankett(c, land);
    weiher(c, g, land)
}

/// one wades into a pond, swims there, comes out again; a car sinks in it
fn weiher(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let alle = land.0.wasser.weiher();
    let drinnen = |x: f64, z: f64| !land_boden::auf_karte(x, z) && land_boden::im_land(x, z, 300.0);
    let v: Vec<_> = alle.iter().filter(|s| drinnen(s.x as f64, s.z as f64)).collect();
    let flach = v.iter().filter(|s| g.spiegel(s.x as f64, s.z as f64).is_none() || g.wasser(s.x as f64, s.z as f64) < 0.4).count();
    c.note(&format!("{} Teiche in Orten, {} davon im Spiel, {flach} ohne Wasser für Körper", alle.len(), v.len()));
    c.check(v.len() > 100 && flach == 0, || format!("{flach} von {} Teichen haben kein Wasser für Körper", v.len()));
    // ---- a park's pond, a moat
    let gross = |s: &&&landstrich::seen::See, tief: bool| s.inseln.is_empty() && (s.tief > 2.0) == tief && s.flaeche > 1500.0 && g.wasser(s.x as f64, s.z as f64) > 1.75;
    for (name, tief) in [("Teich", false), ("Stadtgraben", true)] {
        let Some(s) = v.iter().filter(|s| gross(s, tief)).max_by(|a, b| a.flaeche.total_cmp(&b.flaeche)) else {
            c.note(&format!("kein {name}"));
            continue;
        };
        // (the way in: from the nearest dry place about its deepest, nothing over it, away from the town and its wall)
        let m = [s.x as f64, s.z as f64];
        let l = land.0;
        let fern = |x: f64, z: f64| l.orte.iter().map(|o| { let (a, b) = (o.x as f64 - x, o.z as f64 - z); a * a + b * b }).fold(f64::MAX, f64::min);
        let frei = |x: f64, z: f64| l.dach(x as f32, z as f32) == 0.0 && l.kronen(x as f32, z as f32) == 0.0 && (!tief || fern(x, z) > fern(m[0], m[1]));
        let Some((r, d)) = (4..160).flat_map(|k| (0..16).map(move |i| (0.5 * k as f64, physics::math::sincos(i as f64 * core::f64::consts::TAU / 16.0)))).find(|(r, d)| g.wasser(m[0] + d.0 * r, m[1] + d.1 * r) <= 0.0 && frei(m[0] + d.0 * (r + 9.0), m[1] + d.1 * (r + 9.0))) else {
            c.check(false, || format!("{name}: kein Ufer"));
            continue;
        };
        let da = |r: f64| [m[0] + d.0 * r, m[1] + d.1 * r];
        let mut s = spiel(g, &[])?;
        let a = da(r + 2.0);
        hinstellen(&mut s, g, Vec3::new(a[0], 0.0, a[1]), Vec3::new(m[0], g.hoehe(a[0], a[1]) + 1.5, m[1]));
        let (mut nass, mut schwamm) = (None, None);
        for t in 0..60 * 60 {
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
            if nass.is_none() && s.schwimmer.tiefe > 0.1 { nass = Some(t); }
            if s.schwimmer.an { schwamm = Some(t); break; }
        }
        // (and back)
        s.kamera.yaw += core::f64::consts::PI;
        s.gier = s.kamera.yaw;
        let mut heraus = None;
        for t in 0..60 * 60 {
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
            if !s.schwimmer.an && s.schwimmer.tiefe <= 0.0 { heraus = Some(t); break; }
        }
        c.note(&format!("{name} bei {:.0},{:.0}, {:.1} m tief: nass nach {nass:?}, schwimmt nach {schwamm:?}, heraus nach {heraus:?} Schritten", m[0], m[1], g.wasser(m[0], m[1])));
        c.check(nass.is_some() && schwamm.is_some() && heraus.is_some(), || format!("{name} bei {:.0},{:.0}: nass {nass:?}, schwimmt {schwamm:?}, heraus {heraus:?}", m[0], m[1]));
        // ---- a car that ends up in it, from the first bank where nothing stops it; its driver swims out at last: how deep it was with them in it
        let mut best = (-9.0f64, false, m, m);
        for i in 0..8 {
            let (si, co) = physics::math::sincos(i as f64 * core::f64::consts::TAU / 8.0);
            let von = |r: f64| [m[0] + si * r, m[1] + co * r];
            let Some(r) = (4..160).map(|k| 0.5 * k as f64).find(|r| g.wasser(von(*r)[0], von(*r)[1]) <= 0.0).filter(|r| frei(von(r + 9.0)[0], von(r + 9.0)[1])) else { continue };
            let von = von(r + 9.0);
            let mut s = spiel(g, &[])?;
            if drin(&mut s, g, Wagenart::Kompakt, von, gier(Vec3::new(von[0], 0.0, von[1]), m)).is_err() {
                continue;
            }
            let (mut unter, mut ab, mut wo) = (-9.0f64, false, von);
            for _ in 0..60 * 30 {
                s.tick(&Eingabe { vor: 1.0, ..NICHTS });
                let Some(p) = s.panzer() else { break };
                let o = p.lage(&s.sim).pos;
                wo = [o.x, o.z];
                ab |= p.wasser.abgesoffen;
                unter = g.spiegel(o.x, o.z).map_or(unter, |y| unter.max(y - o.y));
            }
            if unter > best.0 {
                best = (unter, ab, von, wo);
            }
            if ab {
                break;
            }
        }
        let (unter, ab, von, wo) = best;
        c.note(&format!("{name}: ein Kleinwagen fährt von {von:.0?} hinein, bis {wo:.0?}, und liegt {unter:.1} m unter dem Spiegel, abgesoffen: {ab}"));
        c.check(ab && unter > 0.4, || format!("{name}: der Kleinwagen sinkt nicht ({unter:.1} m, abgesoffen: {ab})"));
    }
    Ok(())
}

/// beside a country road's asphalt no picture is stretched: what lies there is the ground's map, a mesh has its picture as large one way as the other
fn bankett(c: &mut Ctx, land: Land) {
    let l = land.0;
    let w = bild_land::Welt::neu(l);
    let lang: Vec<_> = l.wege.kanten.iter().filter(|k| k.gasse.is_none() && matches!(k.art, Art::Haupt | Art::Neben) && k.lang() > 300.0).collect();
    let (mut zahl, mut gezogen, mut wo) = (0u32, 0u32, None);
    for n in 0..6 {
        let Some(k) = lang.get((2 * n + 1) * lang.len() / 12) else { break };
        let p = k.ort(150.0, 0.0);
        let p = [(k.um.0 + p.0) as f64, (k.um.1 + p.1) as f64];
        let (i, j) = (((p[0] - bild_land::X0) / 1000.0) as i32, ((p[1] - bild_land::Z0) / 1000.0) as i32);
        if i < 0 || j < 0 || i >= w.nx || j >= w.nz {
            continue;
        }
        for (um, teile) in bild_land::wege::proben(&w, i, j) {
            // (rails, wires are drawn out of steel)
            for (stoff, _, netz) in teile.iter().filter(|t| !matches!(t.0, bild_land::wege::stoffe::SCHIENE | bild_land::wege::stoffe::DRAHT)) {
                for t in netz.3.chunks_exact(3) {
                    let [a, b, d] = [t[0], t[1], t[2]].map(|i| netz.0[i as usize]);
                    let m = [0, 2].map(|q| um[q / 2] + (a[q] + b[q] + d[q]) as f64 / 3.0);
                    let (e, f) = ([0, 1, 2].map(|q| (b[q] - a[q]) as f64), [0, 1, 2].map(|q| (d[q] - a[q]) as f64));
                    let hoch = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
                    let inhalt = sqrt(hoch[0] * hoch[0] + hoch[1] * hoch[1] + hoch[2] * hoch[2]);
                    // (what lies on the ground, on the verge)
                    if inhalt < 0.04 || hoch[1].abs() < 0.6 * inhalt || !l.wege.an(m[0] as f32, m[1] as f32).is_some_and(|s| s.was == Streifen::Bankett && matches!(s.art, Art::Haupt | Art::Neben)) {
                        continue;
                    }
                    let [u, v, x] = [t[0], t[1], t[2]].map(|i| netz.2[i as usize].map(f64::from));
                    let (g, h) = ([v[0] - u[0], v[1] - u[1]], [x[0] - u[0], x[1] - u[1]]);
                    let det = g[0] * h[1] - g[1] * h[0];
                    if det.abs() < 1e-9 {
                        continue;
                    }
                    // (metres along each of the picture's two sides, their squares and how they lean: its longest stretch by its shortest)
                    let q = |r: usize| [0, 1, 2].map(|q| if r == 0 { (e[q] * h[1] - f[q] * g[1]) / det } else { (f[q] * g[0] - e[q] * h[0]) / det });
                    let (s, z) = (q(0), q(1));
                    let mal = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                    let (aa, bb, ab) = (mal(s, s), mal(z, z), mal(s, z));
                    let wurzel = sqrt((aa - bb) * (aa - bb) + 4.0 * ab * ab);
                    zahl += 1;
                    if aa + bb + wurzel > 9.0 * (aa + bb - wurzel) {
                        gezogen += 1;
                        wo.get_or_insert((m, *stoff, inhalt));
                    }
                }
            }
        }
    }
    c.note(&format!("Bankette von Landstraßen: {zahl} Dreiecke, {gezogen} mit gezogenem Bild {wo:.1?}"));
    c.check(gezogen == 0, || format!("neben Landstraßen sind {gezogen} von {zahl} Bildern über dreimal so lang wie breit gezogen, zuerst bei {wo:.0?}"));
}
