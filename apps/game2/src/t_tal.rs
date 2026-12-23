// t_tal -- (the terrain wave) game2 --test tal: the valley round the town, without a baked world (game2_core tal.rs).
//
//   hoehen     in the town's cells and under the roads the ground has the approved heights to the last bit; elsewhere it stays near them
//   stoss      the collision is what the picture shows: rays down against Tal::hoehe and against the terrain's finest samples; no hole
//   strassen   a road's surface lies 15 cm under the approved height, as the town's streets do, without a step into the cells
//   fluss      water in its bed all the way, dry banks; one cannot walk into it
//   gewaechse  nothing grows on a road, on the rails, in the river, in a house
//   rand       the land goes on at the valley's border without a step; the world's border holds one who walks on
//   summe      the same valley on every system: a sum over everything that was worked out

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use base::rng::Pcg32;
use game2_core::gelaende::Gelaende;
use game2_core::tal::{self, Art, Bandstoff, Tal, Werk, Wegart, GRENZE, HALB, N, RASTER, ZELLEN};
use game2_core::welt::EBENE_WELT;
use physics::{Filter, Simulation, Vec3};

use crate::Ctx;

/// the sum of the valley as it is meant to be (a change of tal.rs, of the heights or of land.bin changes it: look at the pictures, then here)
const SUMME: u64 = 0x5201_545f_d382_1389;

fn in_zelle(x: f64, z: f64, rand: f64) -> bool {
    ZELLEN.iter().any(|k| x > k[0] - rand && z > k[1] - rand && x < k[2] + rand && z < k[3] + rand)
}

pub fn run(c: &mut Ctx) {
    let Some(t) = crate::bild_tal::das_tal() else {
        c.check(false, || String::from("kein Tal"));
        return;
    };
    let g = match Gelaende::eingebaut() {
        Ok(g) => g,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    hoehen(c, &t, &g);
    let mut sim = Simulation::new();
    let boden = game2_core::landstrasse::boden(&mut sim);
    c.check(boden.is_some(), || String::from("das Tal hat keinen Stoßkörper"));
    sim.step(1.0 / 60.0);
    stoss(c, &t, &sim);
    strassen(c, &t, &g, &sim);
    fluss(c, &t, &g, &sim);
    gewaechse(c, &t);
    rand(c, &t, &sim);
    summe(c, &t);
}

fn hoehen(c: &mut Ctx, t: &Arc<Tal>, g: &Gelaende) {
    let w = &t.werk;
    let (mut n, mut falsch, mut weit, mut summe, mut m) = (0u32, 0u32, (0.0f64, 0.0, 0.0), 0.0f64, 0u32);
    for k in 0..N {
        for i in 0..N {
            let (x, z) = (i as f64 * RASTER - HALB, k as f64 * RASTER - HALB);
            if w.portale.iter().any(|p| (x - p.x).abs() < 30.0 && (z - p.z).abs() < 46.0) {
                continue;
            }
            let (h, soll) = (t.b[k * N + i].h, g.hoehe(x, z));
            let [ua, ub] = g.stadtufer;
            if in_zelle(x, z, 2.0) {
                // (the river's bed outside the quay walls may lie deeper)
                if (z < ua || z > ub) && w.ufer_ab(x, z) < 5.0 && (h as f64) < soll {
                    continue;
                }
                n += 1;
                falsch += (h != soll as f32 && !(h as f64 - soll < 0.0 && h as f64 - soll > -0.3 && !in_zelle(x, z, 0.0))) as u32;
            } else if w.ufer_ab(x, z) > 16.0 && (x - w.gleis(z).0).abs() > 30.0 {
                let d = (h as f64 - soll).abs();
                m += 1;
                summe += d;
                if d > weit.0 {
                    weit = (d, x, z);
                }
            }
        }
    }
    c.note(&format!("{n} Punkte in den Zellen, {falsch} anders als hoehe; draußen im Mittel {:.3} m, höchstens {:.2} m daneben (bei {:.0}, {:.0})", summe / m as f64, weit.0, weit.1, weit.2));
    c.check(n > 200_000 && falsch == 0, || format!("{falsch} von {n} Punkten der Zellen nicht auf hoehe"));
    c.check(weit.0 < 2.5 && summe / (m as f64) < 0.4, || format!("das Tal weicht um {:.2} m von den Höhen ab (Mittel {:.3})", weit.0, summe / m as f64));
}

fn herab(sim: &Simulation, x: f64, z: f64) -> Option<f64> {
    sim.world().ray_cast(Vec3::new(x, 260.0, z), Vec3::new(0.0, -1.0, 0.0), 400.0, &Filter::mask(EBENE_WELT)).map(|(_, h)| h.point.y)
}

fn stoss(c: &mut Ctx, t: &Arc<Tal>, sim: &Simulation) {
    let mut w = Pcg32::derive(7, 501);
    let (mut n, mut ohne, mut weit, mut bild) = (0u32, 0u32, (0.0f64, 0.0, 0.0), 0.0f64);
    let auf_band = |x: f64, z: f64| t.werk.strasse_ab(x, z) < 5.0 || (x - t.werk.gleis(z).0).abs() < 9.0;
    for _ in 0..40_000 {
        let (x, z) = ((2.0 * w.f64() - 1.0) * (HALB - 3.0), (2.0 * w.f64() - 1.0) * (HALB - 3.0));
        let Some(y) = herab(sim, x, z) else {
            ohne += 1;
            continue;
        };
        if in_zelle(x, z, 0.0) || auf_band(x, z) || t.werk.ufer_ab(x, z) < 2.0 || t.werk.portale.iter().any(|p| (x - p.x).abs() < 24.0 && (z - p.z).abs() < 46.0) {
            continue;
        }
        // (a trunk's top is no ground)
        let d = y - t.hoehe(x, z);
        if d > 2.0 {
            continue;
        }
        n += 1;
        if d.abs() > weit.0 {
            weit = (d.abs(), x, z);
        }
        let (xi, zi) = ((x + 5000.0) as i64 - 5000, (z + 5000.0) as i64 - 5000);
        if in_zelle(xi as f64, zi as f64, 0.5) {
            continue;
        }
        bild = bild.max((t.bild(0, xi, zi).h as f64 - t.hoehe(xi as f64, zi as f64)).abs());
    }
    c.note(&format!("{n} Strahlen: höchstens {:.4} m neben Tal::hoehe, das Bild {bild:.4} m; {ohne} ohne Boden", weit.0));
    c.check(ohne == 0, || format!("{ohne} Strahlen treffen keinen Boden"));
    c.check(n > 20_000 && weit.0 < 0.003, || format!("der Stoß liegt {:.3} m neben dem Tal bei {:.0}, {:.0}", weit.0, weit.1, weit.2));
    c.check(bild < 0.003, || format!("das Bild liegt {bild:.3} m neben dem Tal"));
}

fn strassen(c: &mut Ctx, t: &Arc<Tal>, g: &Gelaende, sim: &Simulation) {
    for w in t.werk.wege.iter().filter(|w| w.art == Wegart::Strasse) {
        let (mut n, mut weit, mut sprung) = (0u32, 0.0f64, 0.0f64);
        let mut vor: Option<(f64, f64)> = None;
        for p in &w.punkte {
            if p[0].abs().max(p[1].abs()) > HALB - 2.0 || in_zelle(p[0], p[1], 0.0) || (p[0] - tal::TOR[0]).abs().max((p[1] - tal::TOR[1]).abs()) < 9.0 {
                vor = None;
                continue;
            }
            let Some(y) = herab(sim, p[0], p[1]) else { continue };
            n += 1;
            let soll = g.hoehe(p[0], p[1]) - tal::FAHRBAHN_TIEF;
            weit = weit.max((y - soll).abs());
            if let Some((a, b)) = vor {
                sprung = sprung.max(((y - soll) - (a - b)).abs());
            }
            vor = Some((y, soll));
        }
        c.check(n > 5 && weit < 0.03 && sprung < 0.03, || format!("{}: {n} Punkte, {weit:.3} m neben der Fahrbahn, Sprung {sprung:.3} m", w.name));
    }
    // ---- the railway's bed under its rails
    let (mut n, mut weit) = (0u32, 0.0f64);
    let mut z = 262.0;
    while z < 974.0 {
        let (x, soll) = t.werk.gleis(z);
        for q in [-4.0, -2.0, 0.3, 2.0, 4.0] {
            if let Some(y) = herab(sim, x + q, z) {
                n += 1;
                weit = weit.max((y - soll).abs());
            }
        }
        z += 3.0;
    }
    c.check(n > 1000 && weit < 0.03, || format!("Schotter: {n} Strahlen, {weit:.3} m neben dem Bett"));
    // ---- the drawn ground in the cells, metre by metre: under every roadway and the pond, level with the meadows up to their kerbs
    let (mut strasse, mut teich, mut tief, mut keil, mut n) = (0u32, 0u32, 0u32, 0u32, [0u32; 4]);
    let mut wo = None;
    for q in &tal::ZELLEN[..2] {
        for z in q[1] as i64..q[3] as i64 {
            for x in q[0] as i64..q[2] as i64 {
                let (fx, fz) = (x as f64, z as f64);
                let d = || t.bild(0, x, z).h as f64 - g.hoehe(fx, fz);
                match t.werk.stadt(fx, fz) {
                    Some(tal::FAHRBAHN) => {
                        n[0] += 1;
                        if d() > -0.13 {
                            strasse += 1;
                            wo.get_or_insert((x, z));
                        }
                    }
                    // (behind a quay wall the ground under the paving goes down with the bed)
                    Some(tal::GEBAUT) if fz > g.stadtufer[0] && fz < g.stadtufer[1] => {
                        let rund = |a: u8| (-1..=1).any(|k| (-1..=1).any(|i| t.werk.stadt(fx + i as f64, fz + k as f64) == Some(a)));
                        if rund(tal::FLUSS) && !rund(tal::LAND) && !rund(tal::FELD) {
                            (n[3], keil) = (n[3] + 1, keil + (d() > -5.0) as u32);
                        }
                    }
                    Some(tal::FLUSS) if fx > 440.0 && fz < -390.0 => (n[1], teich) = (n[1] + 1, teich + (d() > -2.0) as u32),
                    Some(tal::LAND | tal::FELD) if fz > g.stadtufer[0] + 4.0 => (n[2], tief) = (n[2] + 1, tief + (d() < -0.04) as u32),
                    _ => {}
                }
            }
        }
    }
    c.note(&format!("das Bild in den Zellen: {} Fahrbahn, {} Teich, {} Wiese und Feld, davon {tief} tiefer", n[0], n[1], n[2]));
    c.check(n[0] > 40_000 && strasse == 0, || format!("der Boden des Tals steht an {strasse} Stellen aus einer Fahrbahn, zuerst bei {wo:?}"));
    c.check(n[1] > 2000 && teich == 0, || format!("der Boden des Tals steht an {teich} Stellen im Teich"));
    c.check(n[3] > 200 && keil == 0, || format!("vor {keil} Stellen von {} der Ufermauern steht ein Keil", n[3]));
    c.check(tief < 1500, || format!("die Wiesen liegen an {tief} Stellen zu tief"));
    // ---- the quay walls: their face stands 5 cm before the plan's line (content/stadt/boden.jfs, bank), and the line may lie anywhere between
    // the last metre of the land and the first of the water.  Wherever it does, the slope between two samples is under water at the face
    let (mut n, mut hoch, mut wo) = (0u32, 0u32, None);
    let [ua, ub] = g.stadtufer;
    let nass = |x: i64, z: i64| t.werk.stadt(x as f64, z as f64) == Some(tal::FLUSS);
    for l in 0..4u32 {
        let s = 1i64 << l;
        for z in (ua as i64 / s + 2)..(ub as i64 / s - 1) {
            for x in -104 / s..144 / s {
                let (x, z) = (x * s, z * s);
                if nass(x, z) {
                    continue;
                }
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    if !nass(x + dx * s, z + dz * s) {
                        continue;
                    }
                    let schritt = if dx != 0 && dz != 0 { core::f64::consts::SQRT_2 } else { 1.0 };
                    let k = (1..=s).find(|&k| nass(x + dx * k, z + dz * k)).unwrap_or(s);
                    // (land.bin knows which of the land's samples are nearer to it than a quarter of a metre, along x or z)
                    let davor = if k == 1 && !t.werk.an_ufermauer(x as f64, z as f64) { 0.17 } else { (k - 1) as f64 * schritt };
                    let hier = (davor + 0.05) / (s as f64 * schritt);
                    let (a, b) = (t.bild(l, x, z).h as f64, t.bild(l, x + dx * s, z + dz * s).h as f64);
                    n += 1;
                    if a + (b - a) * hier > g.wasser(z as f64) - 0.05 {
                        hoch += 1;
                        wo.get_or_insert((l, x, z));
                    }
                }
            }
        }
    }
    c.note(&format!("die Ufermauern: {n} Hänge zwischen Land und Wasser"));
    c.check(n > 4000 && hoch == 0, || format!("vor den Ufermauern steht an {hoch} von {n} Stellen ein Keil über dem Wasser, zuerst (Stufe, x, z) {wo:?}"));
    // ---- the castle's forecourt is cut into the hill (14 m high; the ground there would be up to 18.6): nothing of the valley in it
    let (mut n, mut hoch) = (0u32, 0u32);
    for z in -313..-303i64 {
        for x in 367..419i64 {
            n += 1;
            let bild = (0..4u32).any(|l| {
                let ecke = |v: i64, d: i64| ((v >> l) + d) << l;
                [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|d| (367..419).contains(&ecke(x, d.0)) && (-313..-303).contains(&ecke(z, d.1)) && t.bild(l, ecke(x, d.0), ecke(z, d.1)).h > 13.5)
            });
            hoch += (bild || herab(sim, x as f64 + 0.3, z as f64 + 0.3).is_none_or(|y| y > 13.5)) as u32;
        }
    }
    c.check(n == 520 && hoch == 0, || format!("auf dem Vorplatz des Schlosses liegt an {hoch} Stellen von {n} das Tal"));
    // ---- the town's own ballast lies at the line's height: nothing of the valley over it, near or far, in the picture or underfoot
    let (mut n, mut hoch, mut im_weg) = (0u32, 0u32, 0u32);
    let mut z = tal::PORTAL_Z[0].0 - 6.0;
    while z < 254.0 {
        let (x, soll) = t.werk.gleis(z);
        // (in the mouth: from under its vault, on the valley's own ballast; at its sides the picture may rise behind the lining)
        let mund = z < tal::PORTAL_Z[0].0 + 4.0;
        for q in if mund { [-2.0, -1.0, 0.0, 2.0, 4.0] } else { [-3.8, -2.0, 0.0, 2.0, 4.8] } {
            n += 1;
            let hoechstens = if mund { 0.03 } else { -0.1 };
            im_weg += sim.world().ray_cast(Vec3::new(x + q, soll + 2.0, z), Vec3::new(0.0, -1.0, 0.0), 20.0, &Filter::mask(EBENE_WELT)).is_none_or(|(_, h)| h.point.y > soll + hoechstens) as u32;
            for l in 0..if mund { 1 } else if z < tal::PORTAL_Z[0].0 + 8.0 { 3 } else { 4u32 } {
                let ecke = |v: f64, d: i64| ((((v + 4096.0) as i64 - 4096) >> l) + d) << l;
                hoch += [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|d| t.bild(l, ecke(x + q, d.0), ecke(z, d.1)).h as f64 > soll - 0.02) as u32;
            }
        }
        z += 3.0;
    }
    c.check(n > 1000 && hoch == 0 && im_weg == 0, || format!("über dem Schotter der Stadt: {n} Stellen, das Tal ist {hoch} mal im Bild und {im_weg} mal im Weg"));
    // (the southern mouth: the valley's own ballast)
    let mut mund = 0u32;
    let mut z = tal::PORTAL_Z[1].0 - 9.0;
    while z < tal::PORTAL_Z[1].0 + 6.5 {
        let (x, soll) = t.werk.gleis(z);
        // (within the arch; before the wall from pillar to pillar and a little beyond, where the cutting's slope begins)
        for q in if z < tal::PORTAL_Z[1].0 { [-8.5, 0.0, 2.0, 8.5] } else { [-2.0, 0.0, 2.0, 4.0] } {
            mund += (t.bild(0, (x + q + 4096.0) as i64 - 4096, z as i64).h as f64 > soll + if q.abs() > 5.0 { 0.9 } else { -0.02 }) as u32;
        }
        z += 1.0;
    }
    c.check(mund == 0, || format!("im Mund des südlichen Tunnels steht an {mund} Stellen Gras"));
    // ---- and over the tunnel, where the town has none, it is the ground
    let (mut n, mut weit) = (0u32, 0.0f64);
    let mut z = -508.0;
    while z < tal::PORTAL_Z[0].0 - 10.0 {
        let (x, _) = t.werk.gleis(z);
        for q in [-4.0, -1.0, 2.0, 4.5] {
            if t.werk.ueber_tunnel(x + q, z) {
                n += 1;
                // (a trunk's top or the portal's wall may stand on it)
                weit = weit.max(herab(sim, x + q, z).map_or(99.0, |y| t.hoehe(x + q, z) - y));
            }
        }
        z += 3.0;
    }
    c.check(n > 60 && weit < 0.01, || format!("über dem Tunnel: {n} Stellen, der Boden {weit:.3} m daneben"));
    let kies = t.baender().iter().filter(|b| b.stoff == Bandstoff::Kies).count();
    c.check(kies >= 3, || format!("nur {kies} Bänder der Straßen"));
}

fn fluss(c: &mut Ctx, t: &Arc<Tal>, g: &Gelaende, sim: &Simulation) {
    let [ua, ub] = g.stadtufer;
    let (mut nass, mut trocken, mut n) = (0u32, 0u32, 0u32);
    let mut z = -HALB + 4.0;
    while z < HALB - 4.0 {
        if z < ua - 4.0 || z > ub + 4.0 {
            n += 1;
            let (x, halb, schraeg) = t.werk.fluss(z);
            let l = physics::math::sqrt(1.0 + schraeg * schraeg);
            let wasser = g.wasser(z);
            // (the bed under all of the water but its edges, a dry bank a few metres on)
            for q in [-0.7, -0.35, 0.0, 0.35, 0.7] {
                nass += (t.hoehe(x + q * halb * l, z) > wasser - 0.6) as u32;
            }
            for s in [-1.0, 1.0] {
                trocken += (t.hoehe(x + s * (halb + 7.0) * l, z) < wasser + 0.25) as u32;
            }
        }
        z += 4.0;
    }
    c.check(n > 400 && nass == 0, || format!("an {nass} Stellen ist der Fluss zu flach"));
    // (and in the picture, metre by metre through the town and past the ends of its walls)
    let mut heraus = 0;
    for z in ua as i64 - 20..ub as i64 + 20 {
        let (x, halb, _) = t.werk.fluss(z as f64);
        for q in [-0.7, -0.3, 0.0, 0.3, 0.7] {
            heraus += (t.bild(0, (x + q * halb + 4096.0) as i64 - 4096, z).h as f64 > g.wasser(z as f64) - 0.4) as u32;
        }
    }
    c.check(heraus == 0, || format!("an {heraus} Stellen steht Boden aus dem Fluss"));
    c.check(trocken * 50 < n, || format!("an {trocken} Stellen von {n} steht das Ufer unter Wasser"));
    // (a sphere rolled towards the river stops at its edge)
    let (x, halb, _) = t.werk.fluss(700.0);
    let y = g.wasser(700.0) + 1.0;
    let h = sim.world().ray_cast(Vec3::new(x - halb - 12.0, y, 700.0), Vec3::X, 60.0, &Filter::mask(EBENE_WELT));
    c.check(h.is_some_and(|(_, h)| h.point.x < x), || String::from("in den Fluss kann man hineinlaufen"));
}

fn gewaechse(c: &mut Ctx, t: &Arc<Tal>) {
    let w = &t.werk;
    let (mut weg, mut gleis, mut wasser, mut haus) = (0u32, 0u32, 0u32, 0u32);
    let mut zahl = [0u32; Art::ALLE.len()];
    for b in &t.gewaechse {
        let (x, z) = (b.ort.x, b.ort.z);
        zahl[b.art as usize] += 1;
        weg += (b.art != Art::Schranke && w.strasse_ab(x, z) < 0.5) as u32;
        gleis += ((x - w.gleis(z).0).abs() < 7.0 && z > tal::PORTAL_Z[0].0 && z < tal::PORTAL_Z[1].0) as u32;
        wasser += (b.art != Art::Schilf && w.ufer_ab(x, z) < 0.0) as u32;
        haus += matches!(w.stadt(x, z), Some(tal::GEBAUT | tal::FAHRBAHN | tal::BAHN)) as u32;
    }
    c.note(&format!("{} Gewächse, dahinter {} Waldstücke: {}", t.gewaechse.len(), w.waldstuecke().len(), Art::ALLE.iter().zip(zahl).map(|(a, n)| format!("{a:?} {n}")).collect::<Vec<_>>().join(", ")));
    c.check(weg + gleis + wasser + haus == 0, || format!("Gewächse: {weg} auf einer Straße, {gleis} am Gleis, {wasser} im Fluss, {haus} in der Stadt"));
    // (a road that leaves the world is closed there)
    let hinaus = w.wege.iter().filter(|w| w.art == Wegart::Strasse && w.punkte.iter().any(|p| p[0].abs().max(p[1].abs()) > GRENZE)).count();
    c.check(hinaus > 0 && zahl[Art::Schranke as usize] as usize == hinaus, || format!("{} Schlagbäume an {hinaus} Landstraßen, die aus der Welt führen", zahl[Art::Schranke as usize]));
    c.check(zahl[Art::Hochbuche as usize] > 5000 && zahl[Art::Apfel as usize] > 500 && zahl[Art::Schilf as usize] > 300, || format!("zu wenig: {zahl:?}"));
}

fn rand(c: &mut Ctx, t: &Arc<Tal>, sim: &Simulation) {
    // ---- the ground goes on
    let mut sprung = (0.0f64, 0.0, 0.0);
    for i in 0..1536 {
        let q = i as f64 * 2.0 - HALB + 1.0;
        for (a, b) in [([HALB - 1.0, q], [HALB + 1.0, q]), ([-HALB + 1.0, q], [-HALB - 1.0, q]), ([q, HALB - 1.0], [q, HALB + 1.0]), ([q, -HALB + 1.0], [q, -HALB - 1.0])] {
            let d = (t.hoehe(a[0], a[1]) - t.hoehe(b[0], b[1])).abs();
            if d > sprung.0 {
                sprung = (d, a[0], a[1]);
            }
        }
    }
    c.check(sprung.0 < 1.8, || format!("am Rand des Tals springt der Boden um {:.2} m bei {:.0}, {:.0}", sprung.0, sprung.1, sprung.2));
    // ---- far samples: what is looked up is what is worked out
    let mut anders = 0;
    for (l, x, z) in [(4u32, 2000i64, 160i64), (5, -3200, 640), (4, 1600, -1600), (5, 64, 5600)] {
        let (x, z) = (x >> l << l, z >> l << l);
        anders += ((t.bild(l, x, z).h as f64 - t.werk.fern(x as f64, z as f64)).abs() > 0.01) as u32;
    }
    c.check(anders == 0, || format!("{anders} ferne Höhen sind andere"));
    // ---- the world's border holds
    let mut offen = 0;
    for i in 0..400 {
        let q = i as f64 * 7.4 - 1478.0;
        for (o, r) in [([1480.0, q], Vec3::X), ([-1480.0, q], Vec3::new(-1.0, 0.0, 0.0)), ([q, 1480.0], Vec3::Z), ([q, -1480.0], Vec3::new(0.0, 0.0, -1.0))] {
            let y = t.hoehe(o[0] + 19.0 * r.x, o[1] + 19.0 * r.z).max(t.hoehe(o[0], o[1])) + 2.5;
            let h = sim.world().ray_cast(Vec3::new(o[0], y, o[1]), r, 60.0, &Filter::mask(EBENE_WELT));
            offen += !h.is_some_and(|(_, h)| h.point.x.abs().max(h.point.z.abs()) < GRENZE + 0.1) as u32;
        }
    }
    c.check(offen == 0, || format!("die Grenze der Welt ist an {offen} Stellen offen"));
    // ---- and nobody gets into the river outside the town: from its middle both ways there is something before the bank
    let mut offen = 0;
    let [ua, ub] = t.werk.gelaende().stadtufer;
    for i in 0..380 {
        let z = i as f64 * 7.7 - 1470.0;
        if (ua - 1.0..ub + 1.0).contains(&z) {
            continue;
        }
        let (x, halb, schraeg) = t.werk.fluss(z);
        let weit = (halb - 1.3) * physics::math::sqrt(1.0 + schraeg * schraeg) + 0.3;
        for r in [Vec3::X, Vec3::new(-1.0, 0.0, 0.0)] {
            let h = sim.world().ray_cast(Vec3::new(x, t.werk.gelaende().wasser(z) + 1.5, z), r, 60.0, &Filter::mask(EBENE_WELT));
            offen += !h.is_some_and(|(_, h)| (h.point.x - x).abs() < weit) as u32;
        }
    }
    c.check(offen == 0, || format!("in den Fluss kommt man an {offen} Stellen"));
}

fn summe(c: &mut Ctx, t: &Arc<Tal>) {
    let mut s = 0xcbf2_9ce4_8422_2325u64;
    let mut dazu = |v: u64| s = (s ^ v).wrapping_mul(0x0000_0100_0000_01b3);
    for (b, k) in t.b.iter().zip(&t.kraut) {
        dazu(b.h.to_bits() as u64);
        dazu(u32::from_le_bytes(b.g) as u64 | (u32::from_le_bytes(b.ton) as u64) << 32);
        dazu(*k as u64);
    }
    for b in &t.gewaechse {
        for v in [b.ort.x, b.ort.y, b.ort.z, b.gier, b.gross, b.los] {
            dazu(v.to_bits());
        }
    }
    for b in t.werk.waldstuecke().iter().chain(&t.werk.doerfer()) {
        dazu(b.ort.y.to_bits());
    }
    for q in [-9000i64, -4096, -1552, 1552, 3200, 12800] {
        let b = t.bild(4, q & !15, (q / 2) & !15);
        dazu(b.h.to_bits() as u64 ^ u32::from_le_bytes(b.ton) as u64);
    }
    c.note(&format!("Summe des Tals {s:016x}; {} Reihen", Werk::REIHEN));
    c.check(s == SUMME, || format!("das Tal ist ein anderes: {s:#018x}"));
}
