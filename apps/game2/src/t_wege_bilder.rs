// t_wege_bilder -- the region's ways and waters in pictures: game2 --landstrich-bilder DIR --landstrich SEED --wege [--nur NAME,..]
// [--blick NAME:x,z,height,x,z,height[,fov];..]     (heights over the ground)
//
//   strasse_..    a main road, a side road's end on it, a crossing in a town, a lane in the woods
//   auto_..       motorways: a junction, a slip road, two that cross
//   bruecke_..    every kind of bridge near by and from the air, two that are blown up, a viaduct
//   bahn_..       a level crossing, the main line, a switch, the loading yard
//   tunnel_..     a mouth, inside
//   wasser_..     a brook, a great river against the sun, a lake, the sea
//   --messen      the GPU's time of each picture, what a square costs to build
//   --messen teile   besides what the parts of a frame cost, on the GPU and on the CPU

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use landstrich::netz::{self, Klasse};
use landstrich::orte::OrtArt;
use landstrich::typen::{Bruecke, Brueckenart};
use landstrich::wasser::Gewaesser;
use physics::math::sqrt;
use physics::Vec3;

use crate::bilder::{aufloesung, speichern, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_jet_bilder::{zeit, Foto};

type P = (f32, f32);

fn weit(a: P, b: P) -> f64 {
    let (x, z) = ((a.0 - b.0) as f64, (a.1 - b.1) as f64);
    sqrt(x * x + z * z)
}

/// a place `d` m along a line, the way it runs there
fn auf(l: &[(P, f32)], d: f64) -> (Vec3, [f64; 2]) {
    let mut w = 0.0;
    for t in l.windows(2) {
        let e = weit(t[0].0, t[1].0).max(1e-3);
        if w + e >= d || core::ptr::eq(t, &l[l.len() - 2..]) {
            let s = ((d - w) / e).clamp(0.0, 1.0);
            let m = |a: f32, b: f32| a as f64 + (b - a) as f64 * s;
            return (Vec3::new(m(t[0].0 .0, t[1].0 .0), m(t[0].1, t[1].1), m(t[0].0 .1, t[1].0 .1)), [(t[1].0 .0 - t[0].0 .0) as f64 / e, (t[1].0 .1 - t[0].0 .1) as f64 / e]);
        }
        w += e;
    }
    (Vec3::ZERO, [1.0, 0.0])
}

pub fn lauf(dir: &str) -> Result<u32, String> {
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let (w, h) = aufloesung();
    let t0 = plat::time_us();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("keine Karte")?;
    let l = g.land.ok_or("--landstrich fehlt")?.0;
    out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    // (heights along a line, from the first place to the second: what the ground is made of there)
    if let Some(v) = crate::arg("--profil").map(|a| a.split(',').filter_map(|v| v.parse::<f64>().ok()).collect::<Vec<f64>>()).filter(|v| v.len() == 4) {
        for i in 0..=40 {
            let t = i as f64 / 40.0;
            let (x, z) = (v[0] + (v[2] - v[0]) * t, v[1] + (v[3] - v[1]) * t);
            let (fx, fz) = (x as f32, z as f32);
            let weg: Vec<String> = l.netz.korb.an(fx, fz).iter().map(|&n| &l.netz.stuecke[n as usize]).filter_map(|t| { let q = landstrich::lot(fx, fz, t.a.0, t.a.1, t.b.0, t.b.1); (q[0] < 100.0).then(|| format!("{:?}{}{} {:.1} m, {:.2}", t.klasse, if t.bruecke { " Brücke" } else { "" }, if t.tunnel { " Tunnel" } else { "" }, sqrt(q[0] as f64), t.y[0] + (t.y[1] - t.y[0]) * q[1])) }).collect();
            out(&format!("  {x:.1},{z:.1}: Boden {:.2}, offen {:.2}, roh {:.2}; {}\n", g.hoehe(x, z), l.offen(fx, fz), l.feld.spline(fx, fz), weg.join("; ")));
        }
        return Ok(0);
    }
    // (where the ground comes up through a bridge's deck, a road's or a track's surface)
    if crate::flag("--durch") {
        let mut v: Vec<(f64, f64, f64, String)> = Vec::new();
        for (n, b) in l.bruecken().iter().enumerate() {
            let lang = b.lang();
            let mut s = 0.5;
            while s < lang - 0.5 {
                let (p, y, r) = b.an(s);
                for ab in [-0.6f32, 0.0, 0.6] {
                    let (x, z) = ((p.0 + ab * b.halb * r.1) as f64, (p.1 - ab * b.halb * r.0) as f64);
                    v.push(((l.hoehe(x as f32, z as f32) - y) as f64, x, z, format!("Brücke {n} {:?} {:?}, {s:.1} von {lang:.1} m", b.klasse, b.art)));
                }
                s += 1.5;
            }
        }
        let zahl = v.len();
        for t in l.netz.stuecke.iter().filter(|t| !t.bruecke && !t.tunnel) {
            let (x, z) = (0.5 * (t.a.0 + t.b.0), 0.5 * (t.a.1 + t.b.1));
            v.push(((l.hoehe(x, z) - 0.5 * (t.y[0] + t.y[1])) as f64, x as f64, z as f64, format!("Weg {:?}", t.klasse)));
        }
        for (was, v) in [("Brücken", &mut v[..zahl].to_vec()), ("Wege", &mut v[zahl..].to_vec())] {
            v.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            out(&format!("  {was}: {} von {} Stellen, an denen der Boden durchkommt\n", v.iter().filter(|q| q.0 > -0.02).count(), v.len()));
            for q in v.iter().take(14) {
                out(&format!("    {:.2} m bei {:.0},{:.0}: {}\n", q.0, q.1, q.2, q.3));
            }
        }
        return Ok(0);
    }
    let mut f = Foto { dir, nur: nur.as_deref(), w, h, fehler: 0 };
    let hoch = |x: f64, z: f64, y: f64| {
        let b = g.hoehe(x, z);
        let b = l.wasser.spiegel(x as f32, z as f32).map_or(b, |s| b.max(s as f64));
        Vec3::new(x, b + y, z)
    };
    let mut liste: Vec<(String, Vec3, Vec3, f64)> = Vec::new();
    let mut dazu = |n: &str, a: Vec3, z: Vec3, fov: f64| {
        liste.push((String::from(n), a, z, fov));
    };
    for b in crate::arg("--blick").unwrap_or_default().split(';').filter(|b| !b.is_empty()) {
        let (n, v) = b.split_once(':').ok_or("--blick NAME:x,z,h,x,z,h[,fov]")?;
        let v: Vec<f64> = v.split(',').filter_map(|v| v.parse().ok()).collect();
        if let [x, z, y, a, b, c, ..] = v[..] {
            dazu(n, hoch(x, z, y), hoch(a, b, c), v.get(6).copied().unwrap_or(60.0));
        }
    }
    // (not on the airfields' own maps, not at the region's edge)
    let frei = |p: P| landstrich::vom_platz(p.0, p.1) > 4500.0 && p.0 > -3000.0 && p.0 < 91_000.0 && p.1.abs() < 27_000.0;
    let im_ort = |p: P| l.orte.iter().any(|o| weit((o.x, o.z), p) < 1.1 * o.radius as f64);
    // (no wood about it that would hide it)
    let offen = |b: &Bruecke| { let (m, r) = auf(&b.linie, 0.5 * b.lang() as f64); (1..5).all(|k| { let d = 22.0 * k as f64; [-1.0, 1.0].iter().all(|z| !l.fluren.decke((m.x - r[1] * d * z - r[0] * 0.5 * d) as f32, (m.z + r[0] * d * z - r[1] * 0.5 * d) as f32).wald()) }) };
    let quer = |r: [f64; 2]| Vec3::new(-r[1], 0.0, r[0]);
    let vor = |r: [f64; 2]| Vec3::new(r[0], 0.0, r[1]);
    // ---- roads
    for (n, k) in [("strasse_haupt", Klasse::Haupt), ("strasse_neben", Klasse::Neben), ("strasse_weg", Klasse::Weg), ("strasse_wald", Klasse::Waldweg)] {
        if let Some(s) = l.netz.strassen.iter().filter(|s| s.klasse == k && s.punkte.len() > 60 && frei(s.punkte[30]) && !s.rampe && !(20..60).any(|i| s.tunnel[i] || s.bruecke[i])).nth(3) {
            let p = |i: usize, y: f64| Vec3::new(s.punkte[i].0 as f64, s.y[i] as f64 + y, s.punkte[i].1 as f64);
            dazu(n, p(30, 1.9), p(36, 0.6), 62.0);
            let r = p(34, 0.0) - p(30, 0.0);
            let q = Vec3::new(-r.z, 0.0, r.x).normalize_or_zero();
            dazu(&format!("{n}_luft"), p(30, 26.0) + q * 34.0, p(36, 0.0), 60.0);
        }
    }
    // (a side road that ends on a main one)
    let mut zahl = 0;
    for s in l.netz.strassen.iter().filter(|s| s.klasse == Klasse::Neben && !s.rampe && s.punkte.len() > 30) {
        let (p, q) = (s.punkte[0], s.punkte[7]);
        let auf_haupt = l.netz.korb.an(p.0, p.1).iter().any(|&t| { let t = &l.netz.stuecke[t as usize]; t.klasse == Klasse::Haupt && !t.bruecke && landstrich::lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1)[0] < 9.0 });
        if auf_haupt && frei(p) && !im_ort(p) {
            zahl += 1;
            let y = s.y[0] as f64;
            let (a, b) = (Vec3::new(p.0 as f64, y, p.1 as f64), Vec3::new(q.0 as f64, s.y[7] as f64, q.1 as f64));
            let r = (b - a).normalize_or_zero();
            dazu(&format!("strasse_einmuendung{zahl}"), b + Vec3::new(0.0, 2.2, 0.0), a, 62.0);
            dazu(&format!("strasse_einmuendung{zahl}_luft"), a + r * 34.0 + Vec3::new(0.0, 24.0, 0.0), a, 60.0);
            if zahl == 2 {
                break;
            }
        }
    }
    // (streets of a town, of a village: where three meet)
    for (n, art, nr) in [("strasse_stadt", OrtArt::Grossstadt, 1), ("strasse_kleinstadt", OrtArt::Stadt, 2), ("strasse_dorf", OrtArt::Dorf, 33)] {
        let Some(o) = l.orte.iter().filter(|o| o.art == art).nth(nr) else { continue };
        let b = &o.bestand;
        let mut best = (f64::MAX, (0.0, 0.0), (1.0, 0.0));
        for (i, g) in b.gassen.iter().enumerate().filter(|g| g.1.halb > 2.6 && g.1.punkte.len() > 1) {
            for e in [0, g.punkte.len() - 1] {
                let p = g.punkte[e];
                let trifft = b.gassen.iter().enumerate().any(|(j, h)| j != i && h.halb > 2.6 && h.punkte.windows(2).any(|t| landstrich::lot(p.0, p.1, t[0].0, t[0].1, t[1].0, t[1].1)[0] < 1.0));
                let d = weit(p, (0.3 * o.radius, 0.1 * o.radius));
                if trifft && d < best.0 {
                    let q = g.punkte[if e == 0 { 1.min(g.punkte.len() - 1) } else { e - 1 }];
                    let k = weit(p, q).max(0.01);
                    best = (d, p, ((q.0 - p.0) / k as f32, (q.1 - p.1) / k as f32));
                }
            }
        }
        let (_, p, r) = best;
        let (x, z) = ((o.x + p.0) as f64, (o.z + p.1) as f64);
        let (rx, rz) = (r.0 as f64, r.1 as f64);
        dazu(n, hoch(x + 24.0 * rx, z + 24.0 * rz, 1.9), hoch(x - 6.0 * rx, z - 6.0 * rz, 0.4), 65.0);
        dazu(&format!("{n}_luft"), hoch(x + 40.0 * rx, z + 40.0 * rz, 42.0), hoch(x, z, 0.0), 60.0);
        dazu(&format!("{n}_hoch"), hoch(x + 150.0 * rx, z + 150.0 * rz, 190.0), hoch(x, z, 0.0), 60.0);
    }
    // ---- motorways
    let rampen: Vec<_> = l.netz.strassen.iter().filter(|s| s.rampe && frei(s.punkte[0])).collect();
    // (a clover leaf has eight slip roads near by, a junction four)
    for (n, viele) in [("auto_kreuz", 8), ("auto_anschluss", 4)] {
        for s in &rampen {
            let p = s.punkte[0];
            let v: Vec<P> = rampen.iter().filter(|t| weit(t.punkte[0], p) < 1500.0).map(|t| t.punkte[t.punkte.len() / 2]).collect();
            if v.len() == viele {
                let m = v.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / v.len() as f32, s.1 + p.1 / v.len() as f32));
                let (x, z) = (m.0 as f64, m.1 as f64);
                dazu(&format!("{n}_300"), hoch(x - 330.0, z + 330.0, 300.0), hoch(x, z, 0.0), 60.0);
                dazu(&format!("{n}_60"), hoch(x - 130.0, z + 130.0, 62.0), hoch(x, z, 0.0), 60.0);
                let (p, q) = (s.punkte[0], s.punkte[4]);
                dazu(&format!("{n}_nah"), hoch(p.0 as f64, p.1 as f64, 1.9), hoch(q.0 as f64, q.1 as f64, 0.8), 65.0);
                break;
            }
        }
    }
    if let Some(s) = l.netz.strassen.iter().find(|s| s.klasse == Klasse::Autobahn && s.punkte.len() > 400) {
        if let Some(i) = (100..s.punkte.len() - 20).step_by(17).find(|&i| frei(s.punkte[i]) && !(i..i + 14).any(|k| s.bruecke[k] || s.tunnel[k])) {
            let p = |i: usize, y: f64| Vec3::new(s.punkte[i].0 as f64, s.y[i] as f64 + y, s.punkte[i].1 as f64);
            let r = (p(i + 4, 0.0) - p(i, 0.0)).normalize_or_zero();
            dazu("auto_bahn", p(i, 2.0) + quer([r.x, r.z]) * 8.0, p(i + 6, 0.8) + quer([r.x, r.z]) * 7.0, 62.0);
            dazu("auto_bahn_luft", p(i, 40.0) + quer([r.x, r.z]) * 50.0, p(i + 5, 0.0), 60.0);
        }
    }
    // ---- bridges
    let bruecke = |n: &str, b: &Bruecke, dazu: &mut dyn FnMut(&str, Vec3, Vec3, f64)| {
        let lang = b.lang() as f64;
        let (m, r) = auf(&b.linie, 0.5 * lang);
        let (a, _) = auf(&b.linie, 0.0);
        let q = quer(r);
        let d = (0.55 * lang).clamp(14.0, 90.0);
        let nah = m + q * d - vor(r) * (0.35 * d);
        let unten = hoch(nah.x, nah.z, 2.2);
        dazu(&format!("{n}_nah"), Vec3::new(nah.x, unten.y.max(m.y - 6.0), nah.z), m - Vec3::new(0.0, 1.0, 0.0), 62.0);
        dazu(&format!("{n}_deck"), a - vor(auf(&b.linie, 0.0).1) * 16.0 + Vec3::new(0.0, 2.2, 0.0) + quer(auf(&b.linie, 0.0).1) * 1.6, m, 62.0);
        dazu(&format!("{n}_luft"), m + q * (0.75 * d + 16.0) - vor(r) * (0.6 * d) + Vec3::new(0.0, 0.45 * d + 14.0, 0.0), m, 60.0);
    };
    for (n, art) in [("platte", Brueckenart::Platte), ("balken", Brueckenart::Balken), ("stein", Brueckenart::Steinbogen), ("fachwerk", Brueckenart::Fachwerk), ("bogen", Brueckenart::Stahlbogen), ("seil", Brueckenart::Schraegseil), ("holz", Brueckenart::Holz)] {
        if let Some(b) = l.netz.bruecken.iter().filter(|b| b.art == art && b.luecke.is_none() && b.klasse != Klasse::Bahn && frei(b.linie[0].0) && offen(b) && l.wasser.nass(b.linie[b.linie.len() / 2].0 .0, b.linie[b.linie.len() / 2].0 .1, 0.0)).max_by(|a, b| a.pfeiler.len().min(9).cmp(&b.pfeiler.len().min(9))) {
            bruecke(&format!("bruecke_{n}"), b, &mut dazu);
        }
        if let Some(b) = l.netz.bruecken.iter().filter(|b| b.art == art && b.luecke.is_none() && b.klasse == Klasse::Bahn && frei(b.linie[0].0) && offen(b)).max_by(|a, b| a.pfeiler.len().min(6).cmp(&b.pfeiler.len().min(6))) {
            bruecke(&format!("bruecke_bahn_{n}"), b, &mut dazu);
        }
    }
    for (i, b) in l.netz.bruecken.iter().filter(|b| b.luecke.is_some() && frei(b.linie[0].0) && offen(b)).filter({ let mut arten: Vec<(Brueckenart, bool)> = Vec::new(); move |b| { let k = (b.art, b.klasse == Klasse::Bahn); let neu = !arten.contains(&k); arten.push(k); neu } }).enumerate() {
        bruecke(&format!("bruecke_weg{}_{:?}", i + 1, b.art).to_lowercase(), b, &mut dazu);
    }
    if let Some(b) = l.netz.bruecken.iter().filter(|b| b.klasse == Klasse::Autobahn && b.lang() < 120.0 && frei(b.linie[0].0)).nth(3) {
        bruecke("bruecke_ueber", b, &mut dazu);
    }
    // (the highest over the ground)
    let tief = |b: &Bruecke| b.linie.iter().map(|p| p.1 - l.offen(p.0 .0, p.0 .1)).fold(0.0, f32::max);
    for (n, bahn) in [("bruecke_tal", false), ("bruecke_tal_bahn", true)] {
        if let Some(b) = l.netz.bruecken.iter().filter(|b| (b.klasse == Klasse::Bahn) == bahn && frei(b.linie[b.linie.len() / 2].0)).max_by(|a, b| tief(a).total_cmp(&tief(b))) {
            let t = tief(b) as f64;
            let (i, _) = b.linie.iter().enumerate().max_by(|a, c| (a.1 .1 - l.offen(a.1 .0 .0, a.1 .0 .1)).total_cmp(&(c.1 .1 - l.offen(c.1 .0 .0, c.1 .0 .1)))).unwrap_or((0, &b.linie[0]));
            let w: f64 = b.linie[..=i].windows(2).map(|t| weit(t[0].0, t[1].0)).sum();
            let (m, r) = auf(&b.linie, w);
            dazu(&format!("{n}_unten"), { let o = m + quer(r) * (2.2 * t) - vor(r) * (1.2 * t); hoch(o.x, o.z, 3.0) }, m - Vec3::new(0.0, 0.3 * t, 0.0), 65.0);
            dazu(&format!("{n}_luft"), m + quer(r) * (2.0 * t + 60.0) - vor(r) * (2.0 * t + 40.0) + Vec3::new(0.0, 0.7 * t, 0.0), m - Vec3::new(0.0, 0.3 * t, 0.0), 60.0);
            dazu(&format!("{n}_deck"), m + Vec3::new(0.0, 2.6, 0.0) + quer(r) * 1.8, m + vor(r) * 60.0 + Vec3::new(0.0, 1.0, 0.0), 62.0);
        }
    }
    // ---- the railway
    if let Some(u) = l.netz.uebergaenge.iter().filter(|u| u.halb > 3.0 && frei(u.ort) && !im_ort(u.ort)).nth(1).or(l.netz.uebergaenge.first()) {
        let (m, r) = (Vec3::new(u.ort.0 as f64, u.y as f64, u.ort.1 as f64), [u.hin.0 as f64, u.hin.1 as f64]);
        dazu("bahn_uebergang", m - vor(r) * 24.0 + quer(r) * 1.7 + Vec3::new(0.0, 1.9, 0.0), m + Vec3::new(0.0, 0.7, 0.0), 62.0);
        dazu("bahn_uebergang_luft", m - vor(r) * 26.0 + quer(r) * 20.0 + Vec3::new(0.0, 19.0, 0.0), m, 60.0);
    }
    if let Some(s) = l.netz.strassen.iter().filter(|s| s.klasse == Klasse::Bahn && s.punkte.len() > 500).max_by_key(|s| s.punkte.len()) {
        if let Some(i) = (150..s.punkte.len() - 40).step_by(23).find(|&i| frei(s.punkte[i]) && !im_ort(s.punkte[i]) && !(i..i + 20).any(|k| s.bruecke[k] || s.tunnel[k])) {
            let p = |i: usize, y: f64| Vec3::new(s.punkte[i].0 as f64, s.y[i] as f64 + y, s.punkte[i].1 as f64);
            let r = (p(i + 4, 0.0) - p(i, 0.0)).normalize_or_zero();
            let q = quer([r.x, r.z]);
            dazu("bahn_strecke", p(i, 1.8) + q * 5.5, p(i + 5, 0.4), 62.0);
            dazu("bahn_strecke_luft", p(i, 24.0) + q * 34.0, p(i + 6, 0.0), 60.0);
            dazu("bahn_strecke_300", p(i, 300.0) + q * 200.0, p(i + 20, 0.0), 60.0);
        }
    }
    // (the loading yard: its ramp says which way it lies)
    if let Some((o, r)) = l.orte.iter().filter(|o| o.name == "Verladebahnhof" && !o.bestand.rampen.is_empty()).map(|o| (o, o.bestand.rampen[0])).next() {
        let (x, z) = ((o.x + r.x) as f64, (o.z + r.z) as f64);
        let (h, m) = ([r.hin.0 as f64, r.hin.1 as f64], Vec3::new(r.x as f64, 0.0, r.z as f64).normalize_or_zero());
        // (into the yard: away from the line)
        let q = quer(h) * if quer(h).dot(m) >= 0.0 { 1.0 } else { -1.0 };
        let an = |s: f64, a: f64, y: f64| { let p = vor(h) * s + q * a; hoch(x + p.x, z + p.z, y) };
        dazu("bahn_ladehof_luft", an(70.0, 95.0, 42.0), an(-30.0, 4.0, 0.0), 60.0);
        dazu("bahn_ladehof_hoch", an(-20.0, -130.0, 110.0), an(-10.0, 20.0, 0.0), 60.0);
        dazu("bahn_ladehof_nah", an(46.0, 16.0, 1.9), an(-40.0, 0.0, 1.0), 62.0);
        dazu("bahn_ladehof_rampe", an(-60.0, 9.0, 1.9), an(-105.0, -4.0, 0.8), 62.0);
        dazu("bahn_ladehof_hof", an(52.0, 26.0, 1.9), an(-80.0, 18.0, 1.6), 62.0);
    }
    if let Some(o) = l.orte.iter().find(|o| o.art == OrtArt::Platz) {
        let t = netz::tor(o);
        dazu("strasse_tor", hoch(t.0 as f64 - 120.0, t.1 as f64 + 160.0, 60.0), hoch(t.0 as f64, t.1 as f64, 0.0), 60.0);
    }
    // ---- tunnels
    for (n, k) in [("tunnel_bahn", Klasse::Bahn), ("tunnel_auto", Klasse::Autobahn), ("tunnel_haupt", Klasse::Haupt)] {
        let Some(t) = l.netz.tunnel.iter().filter(|t| t.klasse == k && t.anfang && t.linie.len() > 5).max_by_key(|t| t.linie.len().min(80)) else { continue };
        let (m, r) = auf(&t.linie, 0.0);
        dazu(&format!("{n}_mund"), {
            // (back along its road, some 32 m)
            let s = &l.netz.strassen[t.strasse as usize];
            let e = t.linie[0].0;
            let i = (0..s.punkte.len()).min_by_key(|&i| ((s.punkte[i].0 - e.0).abs() + (s.punkte[i].1 - e.1).abs()) as i64 * 16).unwrap_or(0) as i32;
            let z = if s.tunnel.get(i as usize + 1).is_some_and(|t| *t) { -1 } else { 1 };
            let k = (1..8).map(|k| (i + z * k).clamp(0, s.punkte.len() as i32 - 1) as usize).find(|&k| { let (a, b) = (s.punkte[k].0 - e.0, s.punkte[k].1 - e.1); a * a + b * b > 32.0 * 32.0 }).unwrap_or(0);
            Vec3::new(s.punkte[k].0 as f64, s.y[k] as f64 + 2.2, s.punkte[k].1 as f64) + quer(r) * 1.5
        }, m + Vec3::new(0.0, 2.6, 0.0), 62.0);
        dazu(&format!("{n}_luft"), m - vor(r) * 90.0 + quer(r) * 50.0 + Vec3::new(0.0, 45.0, 0.0), m, 60.0);
        let (i, r) = auf(&t.linie, 70.0);
        dazu(&format!("{n}_innen"), i + Vec3::new(0.0, 2.2, 0.0) + quer(r) * 1.2, i + vor(r) * 30.0 + Vec3::new(0.0, 1.9, 0.0), 62.0);
        dazu(&format!("{n}_hinaus"), i + Vec3::new(0.0, 2.2, 0.0) + quer(r) * 1.2, m + Vec3::new(0.0, 2.0, 0.0), 62.0);
    }
    // ---- waters
    let sonne = { let v = crate::luft::licht(crate::luft::Ort::Heide, zeit(), st.sz.bild.wetter).sonne; Vec3::new(v[0], 0.0, v[2]).normalize_or_zero() };
    let band = |art: Gewaesser, breit: f32, nr: usize| l.wasser.baender.iter().filter(move |b| b.art == art && b.punkte.len() > 60 && b.halb[b.halb.len() / 2] > breit).filter(|b| frei(b.punkte[b.punkte.len() / 2])).nth(nr);
    for (n, b) in [("wasser_bach", band(Gewaesser::Bach, 1.2, 20)), ("wasser_fluss", band(Gewaesser::Fluss, 5.0, 2)), ("wasser_strom", band(Gewaesser::Strom, 20.0, 0)), ("wasser_kanal", band(Gewaesser::Kanal, 5.0, 0))] {
        let Some(b) = b else { continue };
        let i = b.punkte.len() / 2;
        let y = b.spiegel[i] as f64;
        let halb = b.halb[i] as f64;
        let (p, q) = (b.punkte[i], b.punkte[(i + 3).min(b.punkte.len() - 1)]);
        let r = Vec3::new((q.0 - p.0) as f64, 0.0, (q.1 - p.1) as f64).normalize_or_zero();
        let s = Vec3::new(-r.z, 0.0, r.x);
        let m = Vec3::new(p.0 as f64, y, p.1 as f64);
        let u = m + s * (halb + 2.0 + 0.1 * halb);
        dazu(&format!("{n}_ufer"), Vec3::new(u.x, hoch(u.x, u.z, 1.8).y.max(y + 1.8), u.z), m + r * (2.5 * halb + 12.0), 62.0);
        dazu(&format!("{n}_luft"), m + s * (2.2 * halb + 26.0) - r * (1.2 * halb) + Vec3::new(0.0, 0.8 * halb + 18.0, 0.0), m + r * (2.0 * halb), 60.0);
        dazu(&format!("{n}_hoch"), m + s * (260.0 + 2.0 * halb) + Vec3::new(0.0, 240.0, 0.0), m + r * 60.0, 60.0);
        // (towards the sun, down on it)
        dazu(&format!("{n}_sonne"), m - sonne * (90.0 + 3.0 * halb) + Vec3::new(0.0, 30.0 + 0.9 * halb, 0.0), m, 60.0);
    }
    let sq = |s: &landstrich::seen::See| (s.kasten[2] - s.kasten[0]).min(s.kasten[3] - s.kasten[1]);
    if let Some(s) = l.wasser.seen.iter().filter(|s| s.art != landstrich::seen::Seeart::Meer && !s.rand.is_empty() && frei((s.x, s.z)) && sq(s) > 300.0).max_by(|a, b| sq(a).min(2500.0).total_cmp(&sq(b).min(2500.0))) {
        let p = s.rand[s.rand.len() / 3];
        let m = Vec3::new(s.x as f64, s.y as f64, s.z as f64);
        let a = Vec3::new(p.0 as f64, s.y as f64, p.1 as f64);
        let r = (m - a).normalize_or_zero();
        dazu("wasser_see_ufer", { let o = a - r * 5.0; hoch(o.x, o.z, 1.8) }, m, 62.0);
        dazu("wasser_see_luft", a - r * 160.0 + Vec3::new(0.0, 90.0, 0.0), a + r * 200.0, 60.0);
        dazu("wasser_see_hoch", a - r * 1200.0 + Vec3::new(0.0, 900.0, 0.0), m, 60.0);
    }
    if let Some(s) = l.wasser.seen.first().filter(|s| s.art == landstrich::seen::Seeart::Meer && !s.rand.is_empty()) {
        if let Some(i) = (0..s.rand.len()).filter(|&i| frei(s.rand[i]) && s.rand[i].0 > 20_000.0).min_by(|&a, &b| (s.rand[a].0 - 40_000.0).abs().total_cmp(&(s.rand[b].0 - 40_000.0).abs())) {
            let p = s.rand[i];
            // (out to sea)
            let mut hin = (0.0f64, 0.0f64);
            for k in 0..16 {
                let (sn, cs) = physics::math::sincos(k as f64 * core::f64::consts::TAU / 16.0);
                for d in [60.0, 200.0, 600.0] {
                    if l.wasser.see(p.0 + (d * cs) as f32, p.1 + (d * sn) as f32).is_some_and(|s| s.0 < 0.0) {
                        hin = (hin.0 + cs, hin.1 + sn);
                    }
                }
            }
            let r = Vec3::new(hin.0, 0.0, hin.1).normalize_or_zero();
            let a = Vec3::new(p.0 as f64, s.y as f64, p.1 as f64);
            dazu("wasser_meer_ufer", { let o = a - r * 7.0; hoch(o.x, o.z, 1.8) }, a + r * 90.0 + Vec3::new(-r.z, 0.0, r.x) * 60.0, 62.0);
            dazu("wasser_meer_luft", a - r * 200.0 + Vec3::new(0.0, 120.0, 0.0), a + r * 300.0, 60.0);
            dazu("wasser_meer_hoch", a - r * 3000.0 + Vec3::new(0.0, 1500.0, 0.0), a + r * 2000.0, 60.0);
        }
    }
    // ---- what men built at them
    for (n, art) in [("wasser_staumauer", landstrich::wasser::Wallart::Staumauer), ("wasser_deich", landstrich::wasser::Wallart::Deich)] {
        if let Some(q) = l.wasser.waelle.iter().filter(|q| q.art == art).max_by_key(|q| q.punkte.len().min(60)) {
            let k = q.punkte.len() / 2;
            let (p, c) = (q.punkte[k], q.punkte[(k + 1).min(q.punkte.len() - 1)]);
            let r = Vec3::new((c.0 - p.0) as f64, 0.0, (c.1 - p.1) as f64).normalize_or_zero();
            let mut s = Vec3::new(-r.z, 0.0, r.x);
            let m = Vec3::new(p.0 as f64, q.krone[k] as f64, p.1 as f64);
            // (from the dry side)
            if l.wasser.see((m.x + 40.0 * s.x) as f32, (m.z + 40.0 * s.z) as f32).is_some_and(|q| q.0 < 0.0) {
                s = s * -1.0;
            }
            dazu(&format!("{n}_luft"), m + s * 170.0 - r * 90.0 + Vec3::new(0.0, 45.0, 0.0), m - Vec3::new(0.0, 12.0, 0.0), 60.0);
            dazu(&format!("{n}_krone"), m - r * 40.0 + Vec3::new(0.0, 2.2, 0.0), m + r * 20.0 + Vec3::new(0.0, 1.0, 0.0), 62.0);
        }
    }
    if let Some(q) = l.wasser.schleusen.first() {
        let (m, h) = (Vec3::new(q.x as f64, q.oben as f64, q.z as f64), Vec3::new(q.hin.0 as f64, 0.0, q.hin.1 as f64));
        let s = Vec3::new(-h.z, 0.0, h.x);
        dazu("wasser_schleuse_luft", m + h * 75.0 + s * 38.0 + Vec3::new(0.0, 26.0, 0.0), m + h * 20.0, 60.0);
        dazu("wasser_schleuse_nah", m + h * 60.0 + s * 9.5 + Vec3::new(0.0, 2.6, 0.0), m + h * 10.0, 62.0);
    }
    if f.will("wasser_steg") || f.will("wasser_rohr") {
        let u = crate::bild_land::ufer::Uferplan::neu(l, &crate::bild_land::wege::linien::Netzplan::neu(l));
        if let Some(s) = u.stege.iter().find(|s| frei((s.0[0] as f32, s.0[1] as f32))) {
            let (o, h) = (Vec3::new(s.0[0], s.3 as f64, s.0[1]), Vec3::new(s.1[0], 0.0, s.1[1]));
            dazu("wasser_steg", { let p = o - h * 5.0 + Vec3::new(-h.z, 0.0, h.x) * 7.0; hoch(p.x, p.z, 2.3) }, o + h * 9.0, 62.0);
        }
        if let Some(d) = u.durchlaesse.iter().find(|d| frei((d.ort[0] as f32, d.ort[1] as f32)) && d.oben - d.y > 1.3) {
            let (o, h) = (Vec3::new(d.ort[0], d.y as f64, d.ort[1]), Vec3::new(d.lauf[0], 0.0, d.lauf[1]));
            dazu("wasser_rohr", { let p = o + h * (d.halb as f64 + 13.0) + Vec3::new(-h.z, 0.0, h.x) * 2.5; hoch(p.x, p.z, 1.6) }, o + h * (d.halb as f64) + Vec3::new(0.0, 0.5, 0.0), 62.0);
        }
        out(&format!("  {} Uferstücke, {} Durchlässe, {} Stege\n", u.stuecke.len(), u.durchlaesse.len(), u.stege.len()));
    }
    let messen = crate::flag("--messen");
    let ts = if messen { Some(st.dev.create_timestamps(2).map_err(|e| format!("{e}"))?) } else { None };
    let zeigen = crate::flag("--liste");
    for (n, a, z, fov) in &liste {
        if zeigen {
            out(&format!("  {n}: {:.0},{:.0},{:.1} nach {:.0},{:.0},{:.1}\n", a.x, a.z, a.y, z.x, z.z, z.y));
            continue;
        }
        if !f.will(n) {
            continue;
        }
        let t = plat::time_us();
        f.von(&mut st, n, *a, *z, *fov)?;
        let mut dazu = String::new();
        if let Some(ts) = &ts {
            let mut v: Vec<f64> = Vec::new();
            for _ in 0..12 {
                v.push(st.off.frame_gpu(&st.dev, &mut st.sz, ts).map_err(|e| format!("{e}"))?);
            }
            v.sort_by(f64::total_cmp);
            dazu = format!(", GPU {:.2} ms", v[v.len() / 2]);
        }
        // (--messen teile: what the parts of the frame cost, the CPU's too)
        if crate::arg("--messen").as_deref() == Some("teile") {
            let (a, b) = crate::im_bild::messen(&mut st, 6, 24, 0, &mut |_, _| {})?;
            crate::im_bild::bericht(&crate::im_bild::titel(n, &st.sz), &a, &b);
        }
        out(&format!("       {n}: {:.1} s{dazu}; {}\n", (plat::time_us() - t) as f64 / 1e6, st.sz.land_stand()));
    }
    let _ = speichern;
    Ok(f.fehler)
}
