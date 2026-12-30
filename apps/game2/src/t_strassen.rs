// t_strassen -- junctions anywhere in the region, many at once: game2 --landstrich-bilder DIR --landstrich SEED --kreuzungen [--je N] [--wurf W]
// [--art gross,stadt,dorf,land,ufer,bruecke,rampe,ende,ampel,kreisel,bahn,bahnort,steg,stadtsteg,eingang] [--sicht luft,fahrer,mensch]
//
// For each kind N junctions by chance (W: other ones), each from 38 m above and from where a driver sits before it.  build/bogen.py puts them together.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use landstrich::orte::OrtArt;
use landstrich::wege::{Art, Knotenart, KEINER};
use physics::Vec3;

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_jet_bilder::Foto;

pub fn bilder(dir: &str) -> Result<u32, String> {
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("keine Karte")?;
    let l = g.land.ok_or("--landstrich fehlt")?.0;
    let mut f = Foto { dir, nur: nur.as_deref(), w, h, fehler: 0 };
    let zahl = |n: &str, d: u64| crate::arg(n).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (je, wurf) = (zahl("--je", 5) as usize, zahl("--wurf", 1));
    let arten: Vec<String> = crate::arg("--art").unwrap_or("gross,stadt,dorf,land,ufer".into()).split(',').map(String::from).collect();
    let sicht = crate::arg("--sicht").unwrap_or("luft,fahrer".into());
    let mut rng = landstrich::rng::Rng::new(l.seed ^ wurf << 24 ^ 0x5712);
    let netz = &l.wege;
    // (level crossings are no junctions)
    let im_ort = |p: (f32, f32)| l.orte.iter().any(|o| matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt) && (o.x - p.0) * (o.x - p.0) + (o.z - p.1) * (o.z - p.1) < o.radius * o.radius);
    for (art, orte) in [("bahn", false), ("bahnort", true)] {
        let gut: Vec<_> = l.netz.uebergaenge.iter().filter(|u| !orte || im_ort(u.ort)).collect();
        if !arten.iter().any(|a| a == art) || gut.is_empty() {
            continue;
        }
        for i in 0..je {
            let u = gut[(rng.next_u64() >> 13) as usize % gut.len()];
            let o = Vec3::new(u.ort.0 as f64, u.y as f64, u.ort.1 as f64);
            let d = Vec3::new(u.hin.0 as f64, 0.0, u.hin.1 as f64);
            let q = Vec3::new(-d.z, 0.0, d.x);
            let auf = |v: Vec3, y: f64| Vec3::new(v.x, g.hoehe(v.x, v.z).max(o.y - 1.0) + y, v.z);
            out(&format!("  {art}_{i:02}: {:.1},{:.1}\n", o.x, o.z));
            f.von(&mut st, &format!("{art}_{i:02}_a"), auf(o + d * 24.0, 26.0), o, 62.0)?;
            f.von(&mut st, &format!("{art}_{i:02}_b"), auf(o - d * 26.0 + q * 1.8, 2.6), o + Vec3::new(0.0, 0.8, 0.0), 66.0)?;
            f.von(&mut st, &format!("{art}_{i:02}_c"), auf(o - d * 7.0 + q * (u.halb as f64 + 2.5), 1.7), o + d * 1.0, 66.0)?;
        }
    }
    // (bridges over water: from above, from the water, from where one comes)
    for (art, orte) in [("steg", false), ("stadtsteg", true)] {
        if !arten.iter().any(|a| a == art) {
            continue;
        }
        let mitte = |b: &landstrich::typen::Bruecke| b.an(0.5 * b.lang());
        let gut: Vec<&landstrich::typen::Bruecke> = l.netz.bruecken.iter().chain(&l.wege.bruecken).filter(|b| { let (p, _, _) = mitte(b); im_ort(p) == orte && l.wasser.fluss(p.0, p.1).is_some_and(|w| w[0] < 0.0 && w[2] > 1.5) }).collect();
        if gut.is_empty() {
            continue;
        }
        for i in 0..je {
            let b = gut[(rng.next_u64() >> 13) as usize % gut.len()];
            let (p, y, hin) = mitte(b);
            let w = l.wasser.fluss(p.0, p.1).unwrap_or([0.0; 3]);
            let o = Vec3::new(p.0 as f64, y as f64, p.1 as f64);
            let (d, lang) = (Vec3::new(hin.0 as f64, 0.0, hin.1 as f64), b.lang() as f64);
            let q = Vec3::new(-d.z, 0.0, d.x);
            out(&format!("  {art}_{i:02}: {:.1},{:.1} {:?} {:?} {:.0} m, Wasser halb {:.1}, licht {:.1}\n", o.x, o.z, b.klasse, b.art, lang, w[2], y - b.bauhoehe() - w[1]));
            let auf = |v: Vec3, h: f64| Vec3::new(v.x, g.hoehe(v.x, v.z).max(w[1] as f64) + h, v.z);
            f.von(&mut st, &format!("{art}_{i:02}_a"), auf(o + q * (12.0 + 0.6 * lang) + d * (0.35 * lang), 14.0 + 0.3 * lang), o, 62.0)?;
            // (along the river as it runs there)
            let mut s = p;
            let mut weg = 0.0;
            while weg < b.halb + 9.0 + 0.3 * lang as f32 {
                let Some((q, _, [_, t, _])) = l.wasser.lauf(s.0, s.1) else { break };
                let r = landstrich::math::sqrt((q.b.0 - q.a.0) * (q.b.0 - q.a.0) + (q.b.1 - q.a.1) * (q.b.1 - q.a.1)).max(0.1);
                s = (q.a.0 + (q.b.0 - q.a.0) * t + (q.b.0 - q.a.0) / r, q.a.1 + (q.b.1 - q.a.1) * t + (q.b.1 - q.a.1) / r);
                weg += 1.0;
            }
            let hoch = l.wasser.fluss(s.0, s.1).map_or(w[1], |f| f[1]) as f64;
            f.von(&mut st, &format!("{art}_{i:02}_b"), Vec3::new(s.0 as f64, hoch + 1.7, s.1 as f64), o - Vec3::new(0.0, 1.5, 0.0), 66.0)?;
            let vor = o - d * (0.5 * lang + 12.0) + q * (b.halb as f64 * 0.5);
            f.von(&mut st, &format!("{art}_{i:02}_c"), auf(vor, 1.9), o + Vec3::new(0.0, 0.4, 0.0), 66.0)?;
        }
    }
    for art in &arten {
        let gut: Vec<usize> = (0..netz.knoten.len()).filter(|&n| {
            let k = &netz.knoten[n];
            let p = (k.um.0 + k.p.0, k.um.1 + k.p.1);
            let arme = k.arme.iter().filter(|a| a.mit && netz.kanten[a.kante as usize].strasse()).count();
            if landstrich::vom_platz(p.0, p.1) < 3500.0 || p.1.abs() > 27_000.0 || !(-3000.0..91_000.0).contains(&p.0) {
                return false;
            }
            let ort = k.arme.iter().map(|a| netz.kanten[a.kante as usize].ort).find(|o| *o != KEINER).map(|o| l.orte[o as usize].art);
            match art.as_str() {
                "gross" => arme > 2 && ort == Some(OrtArt::Grossstadt),
                "stadt" => arme > 2 && ort == Some(OrtArt::Stadt),
                "dorf" => arme > 2 && matches!(ort, Some(OrtArt::Dorf | OrtArt::Weiler)),
                "land" => arme > 2 && ort.is_none(),
                "ufer" => arme > 2 && ort.is_some() && l.wasser.nass(p.0, p.1, 22.0),
                "bruecke" => arme > 1 && k.arme.iter().any(|a| netz.kanten[a.kante as usize].hoch.iter().any(|h| if a.hinten { netz.kanten[a.kante as usize].lang() - h[1] < 40.0 } else { h[0] < 40.0 })),
                "rampe" => k.arme.iter().any(|a| netz.kanten[a.kante as usize].art == Art::Rampe),
                "ampel" => k.ampel,
                "kreisel" => k.insel > 0.0,
                "ende" => k.art == Knotenart::Wende,
                "eingang" => k.art == Knotenart::Uebergang && ort.is_some(),
                _ => false,
            }
        }).collect();
        if gut.is_empty() {
            continue;
        }
        for i in 0..je {
            let n = gut[(rng.next_u64() >> 13) as usize % gut.len()];
            let k = &netz.knoten[n];
            let p = landstrich::siedlung::geo::plus(k.um, k.p);
            // (from the longest arm)
            let Some(a) = k.arme.iter().filter(|a| a.mit).max_by(|a, b| netz.kanten[a.kante as usize].lang().total_cmp(&netz.kanten[b.kante as usize].lang())) else { continue };
            let a = netz.arm(a);
            let auf = |x: f32, z: f32, y: f64| { let b = g.hoehe(x as f64, z as f64); Vec3::new(x as f64, l.wasser.spiegel(x, z).map_or(b, |s| b.max(s as f64)) + y, z as f64) };
            let d = a.weg();
            out(&format!("  {art}_{i:02}: {:.1},{:.1} {:?}, {} Arme\n", p.0, p.1, k.art, k.arme.len()));
            if sicht.contains("luft") {
                f.von(&mut st, &format!("{art}_{i:02}_a"), auf(p.0 + 26.0 * d.0, p.1 + 26.0 * d.1, 34.0), auf(p.0 - 3.0 * d.0, p.1 - 3.0 * d.1, 0.0), 62.0)?;
            }
            let hin = |t: f32, ab: f32| { let t = t.min(0.8 * a.k.lang()); let q = landstrich::siedlung::geo::plus(a.k.um, a.ort(t, ab)); let y = a.y(t); let v = auf(q.0, q.1, 0.0); if y.is_nan() { v } else { Vec3::new(v.x, v.y.max(y as f64), v.z) } };
            let r = a.breite(30.0)[0];
            if sicht.contains("fahrer") {
                // (he drives on the right: seen from the junction on the left)
                f.von(&mut st, &format!("{art}_{i:02}_b"), hin(34.0, -0.25 * r) + Vec3::new(0.0, 2.6, 0.0), hin(0.0, 0.0) + Vec3::new(0.0, 0.8, 0.0), 66.0)?;
            }
            if sicht.contains("mensch") {
                f.von(&mut st, &format!("{art}_{i:02}_c"), hin(16.0, r + 0.6 * a.breite(16.0)[1]) + Vec3::new(0.0, 1.75, 0.0), hin(0.0, 0.0) + Vec3::new(0.0, 0.4, 0.0), 66.0)?;
            }
        }
    }
    Ok(f.fehler)
}
