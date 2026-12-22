// t_kaserne -- (Munster) game2 --test kaserne [--teil lage,fahren,hallen,gehen,werkstatt]: the back of the barracks (game2_core kaserne.rs)
//
//   lage        no building stands in another, on a street or over the ground; no tree in a building; every hollow corner of the streets is round
//   fahren      a Leopard and a lorry with a trailer drive round all streets without touching anything
//   hallen      both into the workshop, the sheds, the halls and the washing place and out again; a car into the garages
//   gehen       every place is within reach on foot, a walk past every door stops nowhere, whoever runs against things gets away again
//   werkstatt   what stands on one of its lanes gets whole, what stands before its gates does not
//
// Each of them is shown something wrong too and has to find it.  game2 --munster-bilder DIR --nur kaserne[_NAME]: the pictures (`bilder`)

use alloc::collections::BinaryHeap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use base::rng::Pcg32;
use game2_core::bauart::Art;
use game2_core::kaserne::{self, Belag, BAEUME, BEREICH, ECKEN, FLAECHEN, HAEUSER, REIHEN, SPUREN, WERKSTATT};
use game2_core::munster::{Gelaende, Kollision, LAGER_Y, PFLANZEN, ZAUN};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::math::{atan2, sincos, sqrt};
use physics::{CharacterState, Iso, RigidBody, Shape, Vec3};

use crate::t_panzer::lauf;
use crate::Ctx;

type P = [f64; 2];

/// a thing that stands there: its model, where, which way (degrees)
type Ding = (&'static str, f64, f64, f64);

pub fn run(c: &mut Ctx) {
    let nur = crate::arg("--teil");
    let will = |n: &str| nur.as_deref().is_none_or(|v| v.split(',').any(|v| v == n));
    let mut alle = || -> Result<(), String> {
        let g = crate::app::munster_gelaende();
        let k = Kollision::eingebaut()?;
        if will("lage") {
            lage(c, &g, &k);
        }
        if will("fahren") {
            fahren(c, &g, &k)?;
        }
        if will("hallen") {
            hallen(c, &g, &k)?;
        }
        if will("gehen") {
            gehen(c, &g, &k)?;
        }
        if will("werkstatt") {
            werkstatt(c, &g)?;
        }
        Ok(())
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

fn abstand(a: P, b: P) -> f64 {
    sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]))
}

// ---- where everything is

/// everything in the back of the barracks and the four halls before it
fn dinge(g: &Gelaende) -> Vec<Ding> {
    g.bauten.iter().filter(|b| b.ort.z > 866.0 && b.ort.z < BEREICH[3] && b.ort.x > BEREICH[0] - 1.0 && b.ort.x < BEREICH[2]).map(|b| (b.art, b.ort.x, b.ort.z, b.gier * 180.0 / core::f64::consts::PI)).collect()
}

/// a thing's boxes on the map (it stands in quarter turns): [x0, y0, z0, x1, y1, z1], y over the ground
fn kaesten(k: &Kollision, d: &Ding) -> Vec<[f64; 6]> {
    let h = kaserne::Haus { art: d.0, ort: [d.1, d.2], grad: d.3, grund: [0.0; 4], offen: false };
    k.von(d.0).iter().map(|q| {
        let r = h.auf_karte([q[0], q[2], q[3], q[5]]);
        [r[0], q[1], r[1], r[2], q[4], r[3]]
    }).collect()
}

/// what is wrong with where things stand
fn fehler_der_lage(g: &Gelaende, k: &Kollision, d: &[Ding], baeume: &[(u8, f64, f64, f64)]) -> Vec<String> {
    let mut f = Vec::new();
    let alle: Vec<Vec<[f64; 6]>> = d.iter().map(|d| kaesten(k, d)).collect();
    let name = |d: &Ding| format!("{} ({:.0}, {:.0})", d.0, d.1, d.2);
    for (i, a) in alle.iter().enumerate() {
        if a.is_empty() && !matches!(d[i].0, "k_reifenbahn") {
            f.push(format!("{} hat keine Kästen", name(&d[i])));
        }
        for (j, b) in alle.iter().enumerate().skip(i + 1) {
            if a.iter().any(|a| b.iter().any(|b| (0..3).all(|t| a[t] < b[t + 3] - 0.01 && b[t] < a[t + 3] - 0.01))) {
                f.push(format!("{} steht in {}", name(&d[i]), name(&d[j])));
            }
        }
        // on a street, a yard or a path (what is overhead or no higher than a step does not count; a hand's breadth at its edge neither; the
        // workshop's porch stands on its apron, the posts before the magazine's gates in its yard)
        let auf = a.iter().filter(|q| q[1] < 2.3 && q[4] > 0.12).any(|q| {
            let n = |a: f64, b: f64| ((b - a) / 0.5) as usize + 1;
            let (nx, nz) = (n(q[0], q[3]), n(q[2], q[5]));
            (0..=nx).any(|i| (0..=nz).any(|j| kaserne::belag(q[0] + 0.12 + (q[3] - q[0] - 0.24) * i as f64 / nx as f64, q[2] + 0.12 + (q[5] - q[2] - 0.24) * j as f64 / nz as f64).is_some()))
        });
        if auf && !matches!(d[i].0, "werkstatt" | "kasernentor" | "bunker") {
            f.push(format!("{} steht auf der Straße", name(&d[i])));
        }
        // over the ground or in it: under everything that reaches down to it, the ground is where the model takes it to be
        for q in a.iter().filter(|q| q[1] < 0.05) {
            for (x, z) in [(q[0], q[2]), (q[0], q[5]), (q[3], q[2]), (q[3], q[5])] {
                let h = g.hoehe(x, z) - LAGER_Y;
                // (the earth over the magazine lies against its front wall)
                if h < -0.03 || h > 0.03 && d[i].0 != "bunker" {
                    f.push(format!("{}: der Boden liegt {h:.2} m daneben", name(&d[i])));
                    break;
                }
            }
        }
    }
    for &(art, x, z, gross) in baeume {
        let (_, r, hoch) = PFLANZEN[art as usize];
        let krone = [2.6, 2.2, 0.9][art as usize] * gross * 0.8;
        for (i, a) in alle.iter().enumerate() {
            let nah = a.iter().any(|q| {
                let (dx, dz) = ((q[0] - x).max(x - q[3]).max(0.0), (q[2] - z).max(z - q[5]).max(0.0));
                sqrt(dx * dx + dz * dz) < if q[4] > 0.25 * hoch && r > 0.0 { krone } else { r * gross + 0.4 }
            });
            if nah {
                f.push(format!("{} {:?} steht an {}", PFLANZEN[art as usize].0, [x, z], name(&d[i])));
            }
        }
        if (-1..=1).any(|i| (-1..=1).any(|j| kaserne::belag(x + 1.0 * i as f64, z + 1.0 * j as f64).is_some())) {
            f.push(format!("{} {:?} steht an der Straße", PFLANZEN[art as usize].0, [x, z]));
        }
    }
    f
}

/// the hollow corners of the streets and yards that are not round
fn eckige(ecken: &[[f64; 5]]) -> Vec<P> {
    let fl: Vec<[f64; 4]> = FLAECHEN.iter().filter(|f| f.1 != Belag::Platten && f.1 != Belag::Pflaster).map(|f| f.0).collect();
    let da = |x: f64, z: f64| fl.iter().any(|k| x > k[0] && x < k[2] && z > k[1] && z < k[3]) || x.abs() < 210.0 && z > 730.0 && z < 862.0;
    let haus = |x: f64, z: f64| HAEUSER.iter().any(|h| { let k = h.boden(); x > k[0] - 0.4 && x < k[2] + 0.4 && z > k[1] - 0.4 && z < k[3] + 0.4 }) || (875.0..893.5).contains(&z) && [-156.0, -52.0, 52.0, 156.0f64].iter().any(|h| (x - h).abs() < 24.4);
    let mut out = Vec::new();
    for x in fl.iter().flat_map(|k| [k[0], k[2]]) {
        for z in fl.iter().flat_map(|k| [k[1], k[3]]) {
            let v: Vec<(f64, f64)> = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)].into_iter().filter(|(a, b)| !da(x + 0.3 * a, z + 0.3 * b)).collect();
            if let [(a, b)] = v[..] {
                if !haus(x + 0.3 * a, z + 0.3 * b) && !ecken.iter().any(|e| (e[0] - x).abs() < 0.01 && (e[1] - z).abs() < 0.01 && e[2] == a && e[3] == b) && !out.contains(&[x, z]) {
                    out.push([x, z]);
                }
            }
        }
    }
    out
}

/// the rounded corners whose kerb would run over a street or into another corner
fn gekreuzt(ecken: &[[f64; 5]]) -> Vec<P> {
    let mut out = Vec::new();
    for e in ecken {
        // (just beside the arc there is green)
        let d = e[4] - 0.03;
        let da = |x: f64, z: f64| FLAECHEN.iter().any(|f| x > f.0[0] && x < f.0[2] && z > f.0[1] && z < f.0[3]) || ecken.iter().any(|o| {
            let (u, v, r) = ((x - o[0]) * o[2], (z - o[1]) * o[3], o[4]);
            o != e && u >= 0.0 && v >= 0.0 && u < r && v < r && (r - u) * (r - u) + (r - v) * (r - v) > r * r
        });
        if (1..40).any(|i| { let (s, k) = sincos(core::f64::consts::FRAC_PI_2 * i as f64 / 40.0); da(e[0] + e[2] * (e[4] - d * s), e[1] + e[3] * (e[4] - d * k)) }) {
            out.push([e[0], e[1]]);
        }
    }
    out
}

/// the openings of the fence: [x, z] from and to, each on one of its sides (a piece is 2.5 m)
fn luecken(stuecke: &[P]) -> Vec<(P, P)> {
    let mut out = Vec::new();
    for w in kaserne::ZAUN.windows(2) {
        let l = abstand(w[0], w[1]);
        let r = [(w[1][0] - w[0][0]) / l, (w[1][1] - w[0][1]) / l];
        let hin = |p: P| ((p[0] - w[0][0]) * r[0] + (p[1] - w[0][1]) * r[1], (p[0] - w[0][0]) * r[1] - (p[1] - w[0][1]) * r[0]);
        let mut t: Vec<f64> = stuecke.iter().map(|&p| hin(p)).filter(|q| q.1.abs() < 0.1 && q.0 > -0.1 && q.0 < l + 0.1).map(|q| q.0).collect();
        t.sort_by(f64::total_cmp);
        t.insert(0, -1.25);
        t.push(l + 1.25);
        for a in t.windows(2).filter(|a| a[1] - a[0] > 2.6) {
            let punkt = |t: f64| [w[0][0] + r[0] * t, w[0][1] + r[1] * t];
            out.push((punkt(a[0] + 1.25), punkt(a[1] - 1.25)));
        }
    }
    out
}

/// what is wrong with the fence: a piece in the gate, an opening where no street goes through and no way to the range, one much wider than a street, a gate that does
/// not close it (`tor`: from z to z)
fn fehler_im_zaun(g: &Gelaende, stuecke: &[P], tor: [f64; 2]) -> Vec<String> {
    let mut f = Vec::new();
    for p in stuecke.iter().filter(|p| p[0] < BEREICH[0] + 0.1 && p[1] > tor[0] - 1.0 && p[1] < tor[1] + 1.0) {
        f.push(format!("ein Zaunfeld steht im Tor (z {:.1})", p[1]));
    }
    for (a, b) in luecken(stuecke) {
        let (l, name) = (abstand(a, b), format!("({:.0}, {:.0}) bis ({:.0}, {:.0})", a[0], a[1], b[0], b[1]));
        let west = a[0] < BEREICH[0] + 0.1 && b[0] < BEREICH[0] + 0.1;
        let (z0, z1) = (a[1].min(b[1]), a[1].max(b[1]));
        let strasse = (0..=20).any(|i| { let t = f64::from(i) / 20.0; g.beton_da(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) });
        if !strasse && !(west && z0 < kaserne::PFORTE - 1.7 && z1 > kaserne::PFORTE + 2.1) {
            f.push(format!("Loch im Zaun {name}"));
        }
        if l > 24.0 {
            f.push(format!("Zaun {l:.0} m weit offen {name}"));
        }
        if west && z1 > tor[0] && z0 < tor[1] && (z0 < tor[0] - 0.3 || z1 > tor[1] + 0.3) {
            f.push(format!("neben dem Tor offen {name}"));
        }
    }
    f
}

fn lage(c: &mut Ctx, g: &Gelaende, k: &Kollision) {
    let d = dinge(g);
    let wild: Vec<(u8, f64, f64, f64)> = g.baeume.iter().filter(|b| b.art != ZAUN && b.ort.z > 866.0 && b.ort.z < BEREICH[3] && b.ort.x > BEREICH[0] && b.ort.x < BEREICH[2]).map(|b| (b.art, b.ort.x, b.ort.z, b.gross)).collect();
    let f = fehler_der_lage(g, k, &d, &wild);
    c.check(f.is_empty(), || format!("{} falsch: {}", f.len(), f.iter().take(12).cloned().collect::<Vec<_>>().join("; ")));
    c.check(d.len() == kaserne::bauten().count() + 4 && wild.len() >= BAEUME.len(), || format!("{} Bauten, {} Bäume", d.len(), wild.len()));
    let e = eckige(&ECKEN);
    c.check(e.is_empty(), || format!("eckige Kurven bei {e:?}"));
    let e = gekreuzt(&ECKEN);
    c.check(e.is_empty(), || format!("Bordsteine laufen über die Straße bei {e:?}"));
    // ---- everything stands on the level, and in the magazine's gateways (45 cm deep) and before them the ground is level too
    let hoch: Vec<_> = g.bauten.iter().filter(|b| kaserne::drin(b.ort.x, b.ort.z) && (b.ort.y - LAGER_Y).abs() > 0.03).map(|b| (b.art, b.ort.y - LAGER_Y)).collect();
    c.check(hoch.is_empty(), || format!("nicht auf dem Boden: {hoch:?}"));
    let b = HAEUSER.iter().find(|h| h.art == "bunker").map_or([0.0; 4], |h| h.boden());
    let vorn = (0..=20).map(|i| g.hoehe(b[2] - 0.45, b[1] + (b[3] - b[1]) * f64::from(i) / 20.0) - LAGER_Y).fold(0.0, f64::max);
    let hinten = g.hoehe(b[0] - 0.3, 0.5 * (b[1] + b[3])) - LAGER_Y;
    c.check(vorn < 0.05 && hinten > 4.0, || format!("in den Toren des Bunkers liegt die Erde {vorn:.2} m hoch, dahinter {hinten:.2} m"));
    c.note(&format!("{} Häuser und Hallen, {} Kleinteile, {} Bäume, {} Flächen", HAEUSER.len() + 4, d.len() - HAEUSER.len() - 4, wild.len(), FLAECHEN.len()));
    // ---- something wrong is found: each kind once
    for (was, art, dx, dz) in [("steht in", "kantine", 112.0, 2.0), ("steht auf der Straße", "stab", 0.0, -20.0), ("daneben", "trafo", 215.0, 58.0)] {
        let mut d = d.clone();
        for q in d.iter_mut().filter(|q| q.0 == art) {
            (q.1, q.2) = (q.1 + dx, q.2 + dz);
        }
        let f = fehler_der_lage(g, k, &d, &[]);
        c.check(f.iter().any(|f| f.contains(was)), || format!("Gegenprobe {was}: {art} verschoben, gefunden {f:?}"));
    }
    let f = fehler_der_lage(g, k, &d, &[(1, -160.0, 1005.5, 1.0), (1, 0.0, 902.0, 1.0)]);
    c.check(f.len() == 2, || format!("Gegenprobe Bäume: {f:?}"));
    let e = eckige(&ECKEN[1..]);
    c.check(e.len() == 1, || format!("Gegenprobe Ecken: {e:?}"));
    let mut weit = ECKEN;
    if let Some(e) = weit.iter_mut().find(|e| e[0] == 120.0) {
        e[4] = 9.0;
    }
    let e = gekreuzt(&weit);
    c.check(e.len() == 2, || format!("Gegenprobe Bögen: {e:?}"));
    // ---- the fence is closed but where a street goes through, at the gate, on the way to the range
    let z: Vec<P> = g.baeume.iter().filter(|b| b.art == ZAUN).map(|b| [b.ort.x, b.ort.z]).collect();
    let tor = d.iter().filter(|d| d.0 == "kasernentor").flat_map(|d| kaesten(k, d)).filter(|q| q[0] > BEREICH[0] - 0.4 && q[3] < BEREICH[0] + 0.4).fold([f64::MAX, f64::MIN], |t, q| [t[0].min(q[2]), t[1].max(q[5])]);
    let f = fehler_im_zaun(g, &z, tor);
    c.check(f.is_empty(), || f.join("; "));
    let l = luecken(&z);
    c.note(&format!("Zaun: {} Felder, offen {}", z.len(), l.iter().map(|(a, b)| format!("({:.1}, {:.1}) bis ({:.1}, {:.1})", a[0], a[1], b[0], b[1])).collect::<Vec<_>>().join(", ")));
    c.check(l.iter().any(|(a, b)| a[0] == b[0] && (a[1] - kaserne::PFORTE).abs() < 6.0) && l.iter().any(|(a, b)| a[1].max(b[1]) > tor[0] && a[1].min(b[1]) < tor[0] + 2.0), || format!("Pforte oder Tor zu: {l:?}"));
    // (what the street outside once did to it; one piece in the south; a corner)
    let ohne = |weg: &dyn Fn(&P) -> bool| fehler_im_zaun(g, &z.iter().filter(|p| !weg(p)).copied().collect::<Vec<_>>(), tor);
    let f = ohne(&|p| p[0] < BEREICH[0] + 0.1 && p[1] > 742.0 && p[1] < 912.0);
    c.check(f.len() == 2 && f[0].contains("weit offen") && f[1].contains("neben dem Tor"), || format!("Gegenprobe Zaun an der Straße: {f:?}"));
    let f = ohne(&|p| p[1] > BEREICH[3] - 0.1 && p[0] > 0.0 && p[0] < 2.6);
    c.check(f.len() == 1 && f[0].contains("Loch"), || format!("Gegenprobe Zaunfeld: {f:?}"));
    let f = fehler_im_zaun(g, &z.iter().copied().chain([[BEREICH[0], tor[0] + 2.0]]).collect::<Vec<_>>(), tor);
    c.check(f.iter().any(|f| f.contains("im Tor")), || format!("Gegenprobe Tor: {f:?}"));
}

// ---- driving

/// a way from point to point, its bends of radius r, a point every metre
fn gerundet(p: &[P], r: f64) -> Vec<P> {
    let mut out: Vec<P> = Vec::new();
    let gerade = |out: &mut Vec<P>, b: P| {
        let a = out.last().copied().unwrap_or(b);
        let n = abstand(a, b) as usize + 1;
        out.extend((1..=n).map(|i| [a[0] + (b[0] - a[0]) * i as f64 / n as f64, a[1] + (b[1] - a[1]) * i as f64 / n as f64]));
    };
    out.push(p[0]);
    for w in p.windows(3) {
        let (la, lb) = (abstand(w[0], w[1]), abstand(w[1], w[2]));
        let u = [(w[0][0] - w[1][0]) / la, (w[0][1] - w[1][1]) / la];
        let v = [(w[2][0] - w[1][0]) / lb, (w[2][1] - w[1][1]) / lb];
        let halb = 0.5 * atan2((u[0] * v[1] - u[1] * v[0]).abs(), u[0] * v[0] + u[1] * v[1]);
        let (s, k) = sincos(halb);
        let t = (r * k / s.max(1e-6)).min(0.5 * la).min(0.5 * lb);
        let r = t * s / k.max(1e-6);
        let a = [w[1][0] + u[0] * t, w[1][1] + u[1] * t];
        gerade(&mut out, a);
        // (the circle's middle on the line that halves the corner)
        let (mx, mz) = (u[0] + v[0], u[1] + v[1]);
        let l = sqrt(mx * mx + mz * mz);
        if l < 1e-6 {
            continue;
        }
        let m = [w[1][0] + mx / l * r / s, w[1][1] + mz / l * r / s];
        let b = [w[1][0] + v[0] * t, w[1][1] + v[1] * t];
        let n = (abstand(a, b) as usize).max(1) * 2;
        for i in 1..=n {
            let f = i as f64 / n as f64;
            let q = [a[0] + (b[0] - a[0]) * f - m[0], a[1] + (b[1] - a[1]) * f - m[1]];
            let l = sqrt(q[0] * q[0] + q[1] * q[1]).max(1e-6);
            out.push([m[0] + q[0] * r / l, m[1] + q[1] * r / l]);
        }
    }
    gerade(&mut out, p[p.len() - 1]);
    out
}

/// the training area with one vehicle at the way's start, or a lorry with a trailer (the player drives)
fn gespann(g: &Arc<Gelaende>, art: Art, anhaenger: bool, a: P, b: P) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    // (a yaw of 0 looks to the north)
    let gier = atan2(a[0] - b[0], a[1] - b[1]);
    let o = (g.ort(a[0], a[1]) + Vec3::new(0.0, 0.1, 0.0), gier);
    s.panzer_dazu(art, o, o);
    if anhaenger {
        let (zug, last) = (game2_core::bauart::Bauart::lesen(art)?, game2_core::bauart::Bauart::lesen(Art::Versorgungsanhaenger)?);
        let (h, e) = (zug.haken.ok_or("kein Haken")?, last.gezogen.as_ref().ok_or("wird nicht gezogen")?.oese);
        // (its eye looks to the lorry: it stands the other way round, as the guns do, when the eye is behind it)
        let (sn, cs) = sincos(gier);
        let weit = h.z - 0.4 - e.z.abs();
        let q = g.ort(a[0] - sn * weit, a[1] - cs * weit) + Vec3::new(0.0, 0.1, 0.0);
        let q = (q, if e.z > 0.0 { gier } else { gier + core::f64::consts::PI });
        s.panzer_dazu(Art::Versorgungsanhaenger, q, q);
    }
    lauf(&mut s, 120, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 10, &Eingabe::default());
    if anhaenger {
        s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
        lauf(&mut s, 120, &Eingabe::default());
        let haengt = s.gefecht.as_ref().is_some_and(|g| g.panzer[1].zug.as_ref().is_some_and(|z| z.haengt()));
        if !haengt {
            return Err(format!("der Anhänger hängt nicht: {:?}", s.meldung.as_ref().map(|m| &m.text)));
        }
    }
    Ok(s)
}

fn lage_von(s: &Spiel, i: usize) -> Iso {
    s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[i].lage(&s.sim))
}

/// whether a vehicle's hull touches one of the boxes (within 3 cm)
fn beruehrt(s: &Spiel, i: usize, k: &[(Ding, [f64; 6])]) -> Option<String> {
    let p = s.gefecht.as_ref()?.panzer.get(i)?;
    let (l, m, h) = (p.lage(&s.sim), p.bau.mitte, p.bau.halb);
    let nah: Vec<&(Ding, [f64; 6])> = k.iter().filter(|q| l.pos.x > q.1[0] - 14.0 && l.pos.x < q.1[3] + 14.0 && l.pos.z > q.1[2] - 14.0 && l.pos.z < q.1[5] + 14.0).collect();
    if nah.is_empty() {
        return None;
    }
    let (oben, unten) = (l.pos.y - LAGER_Y + m.y + h.y, 0.40);
    for a in 0..48 {
        // (round the hull: twelve points a side)
        let t = (a % 12) as f64 / 6.0 - 1.0;
        let (x, z) = [(t * h.x, h.z), (h.x, -t * h.z), (-t * h.x, -h.z), (-h.x, t * h.z)][a / 12];
        let o = l.transform_point(Vec3::new(m.x + x, m.y, m.z + z));
        for q in &nah {
            let b = &q.1;
            if b[1] < oben && b[4] > unten && o.x > b[0] - 0.03 && o.x < b[3] + 0.03 && o.z > b[2] - 0.03 && o.z < b[5] + 0.03 {
                return Some(format!("{} bei ({:.1}, {:.1})", q.0 .0, o.x, o.z));
            }
        }
    }
    None
}

/// how far a place is from the slabs (m, at most 3)
fn neben(x: f64, z: f64) -> f64 {
    let da = |x: f64, z: f64| kaserne::platte(x, z) || x.abs() < 210.0 && z > 730.0 && z < 863.0;
    if da(x, z) {
        return 0.0;
    }
    (1..12).map(|i| 0.25 * i as f64).find(|d| (0..16).any(|a| { let (s, c) = sincos(core::f64::consts::PI / 8.0 * a as f64); da(x + d * s, z + d * c) })).unwrap_or(3.0)
}

/// the vehicle drives along a way (`tempo`: m/s at most) -> the seconds it took and how far a wheel came off the slabs, or where and why not
fn entlang(s: &mut Spiel, weg: &[P], k: &[(Ding, [f64; 6])], tempo: f64) -> Result<(f64, f64), String> {
    let mut ab = 0.0f64;
    let n = s.gefecht.as_ref().map_or(0, |g| g.panzer.len());
    let vorn = if n > 1 { 6.5 } else { 5.0 };
    let (mut i, mut uhr) = (0usize, 0u32);
    let mut stand = [lage_von(s, 0).pos.x, lage_von(s, 0).pos.z];
    loop {
        let l = lage_von(s, 0);
        // (what steers: a point a little before its middle)
        let p = [l.pos.x, l.pos.z];
        let bis = weg.len().min(i + 25);
        i = (i..bis).min_by(|&a, &b| abstand(weg[a], p).total_cmp(&abstand(weg[b], p))).unwrap_or(i);
        if i + 3 >= weg.len() {
            return Ok((uhr as f64 * DT, ab));
        }
        if abstand(weg[i], p) > 5.0 {
            return Err(format!("{:.1} m neben dem Weg bei ({:.0}, {:.0})", abstand(weg[i], p), p[0], p[1]));
        }
        let mut z = i;
        while z + 1 < weg.len() && abstand(weg[z], p) < vorn {
            z += 1;
        }
        let d = l.rot.inverse_rotate(Vec3::new(weg[z][0] - p[0], 0.0, weg[z][1] - p[1]));
        let w = atan2(d.x, d.z);
        // (slower before a bend: how far the way turns within the next 16 m)
        let (a, b) = (weg[(i + 2).min(weg.len() - 1)], weg[(i + 18).min(weg.len() - 1)]);
        let q = l.rot.inverse_rotate(Vec3::new(b[0] - a[0], 0.0, b[1] - a[1]));
        let soll = if atan2(q.x, q.z).abs() > 0.25 || w.abs() > 0.15 { tempo.min(3.2) } else { tempo };
        let v = s.gefecht.as_ref().and_then(|g| s.sim.velocity(g.panzer[0].koerper)).map_or(0.0, |v| sqrt(v.0.x * v.0.x + v.0.z * v.0.z));
        let vor = if v > soll + 1.5 { -0.3 } else if v > soll { 0.0 } else { 0.8 };
        s.tick(&Eingabe { vor, seite: (-2.5 * w).clamp(-1.0, 1.0), ..Eingabe::default() });
        uhr += 1;
        if uhr % 6 == 0 {
            for i in 0..n {
                let l = lage_von(s, i);
                if let Some(p) = s.gefecht.as_ref().and_then(|g| g.panzer.get(i)) {
                    // (about where its outer wheels are)
                    for (a, b) in [(-0.85, -0.7), (-0.85, 0.7), (0.85, -0.7), (0.85, 0.7)] {
                        let o = l.transform_point(Vec3::new(p.bau.mitte.x + a * p.bau.halb.x, 0.0, p.bau.mitte.z + b * p.bau.halb.z));
                        ab = ab.max(neben(o.x, o.z));
                    }
                }
                if let Some(an) = beruehrt(s, i, k) {
                    return Err(format!("{} stößt an {an}", if i == 0 { "das Fahrzeug" } else { "der Anhänger" }));
                }
            }
        }
        if uhr % 300 == 0 {
            if abstand(p, stand) < 1.0 {
                return Err(format!("steht fest bei ({:.1}, {:.1})", p[0], p[1]));
            }
            stand = p;
        }
    }
}

/// straight back until it stands before `z` again
fn zurueck(s: &mut Spiel, z: f64, k: &[(Ding, [f64; 6])]) -> Result<(), String> {
    let start = lage_von(s, 0).pos;
    let hin = if z > start.z { 1.0 } else { -1.0 };
    for uhr in 0..60 * 40 {
        let l = lage_von(s, 0).pos;
        if (z - l.z) * hin < 0.0 {
            return Ok(());
        }
        s.tick(&Eingabe { vor: if uhr < 40 { 0.0 } else { -0.5 }, bremse: uhr < 40, ..Eingabe::default() });
        if uhr % 6 == 0 {
            if let Some(an) = beruehrt(s, 0, k) {
                return Err(format!("stößt rückwärts an {an}"));
            }
        }
    }
    Err(format!("kommt nicht zurück: {:?} von {:?}", lage_von(s, 0).pos, start))
}

fn alle_kaesten(g: &Gelaende, k: &Kollision) -> Vec<(Ding, [f64; 6])> {
    dinge(g).iter().flat_map(|d| kaesten(k, d).into_iter().map(|q| (*d, q))).collect()
}

/// round all streets, in both senses
const RUNDEN: [&[P]; 4] = [
    &[[-100.0, 815.0], [-100.0, 1056.0], [-220.0, 1056.0], [-220.0, 902.0], [300.0, 902.0], [300.0, 1056.0], [100.0, 1056.0], [100.0, 815.0]],
    &[[100.0, 815.0], [100.0, 972.0], [220.0, 972.0], [220.0, 902.0], [-100.0, 902.0], [-100.0, 972.0], [-220.0, 972.0], [-220.0, 1056.0], [220.0, 1056.0], [220.0, 972.0], [300.0, 972.0], [300.0, 902.0], [-279.9, 902.0], [-279.9, 752.0]],
    &[[-279.9, 752.0], [-279.9, 902.0], [-220.0, 902.0], [-220.0, 972.0], [300.0, 972.0], [300.0, 1056.0], [220.0, 1056.0], [220.0, 902.0], [100.0, 902.0], [100.0, 1056.0], [-100.0, 1056.0], [-100.0, 815.0]],
    // (over the strips before the second row)
    &[[-216.0, 902.0], [-190.0, 902.0], [-178.0, 910.5], [-132.0, 910.5], [-118.0, 902.0], [-92.0, 902.0], [-78.0, 910.5], [22.0, 910.5], [38.0, 902.0], [118.0, 902.0], [132.0, 910.5], [178.0, 910.5], [192.0, 902.0], [290.0, 902.0]],
];

fn fahren(c: &mut Ctx, g: &Arc<Gelaende>, k: &Kollision) -> Result<(), String> {
    let kk = alle_kaesten(g, k);
    // ---- every street is one of those driven
    for (f, b) in FLAECHEN.iter().filter(|f| matches!(f.1, Belag::Beton | Belag::Asphalt) && (f.0[2] - f.0[0]).max(f.0[3] - f.0[1]) > 50.0 && (f.0[2] - f.0[0]).min(f.0[3] - f.0[1]) < 10.5) {
        let (x, z) = (0.5 * (f[0] + f[2]), 0.5 * (f[1] + f[3]));
        let da = RUNDEN.iter().flat_map(|r| r.windows(2)).any(|w| x > w[0][0].min(w[1][0]) - 0.5 && x < w[0][0].max(w[1][0]) + 0.5 && z > w[0][1].min(w[1][1]) - 0.5 && z < w[0][1].max(w[1][1]) + 0.5);
        c.check(da, || format!("die Straße {f:?} ({b:?}) fährt niemand"));
    }
    for (art, last) in [(Art::Leopard, false), (Art::LkwHx, true)] {
        for (i, r) in RUNDEN.iter().enumerate() {
            let weg = gerundet(r, 12.5);
            let mut s = gespann(g, art, last, weg[0], weg[1])?;
            match entlang(&mut s, &weg, &kk, 9.0) {
                Ok((t, ab)) => {
                    c.note(&format!("{}{} auf Runde {}: {} m in {t:.0} s, höchstens {ab:.2} m neben der Straße", art.name(), if last { " mit Anhänger" } else { "" }, i + 1, weg.len()));
                    c.check(ab < 0.6, || format!("{} auf Runde {}: {ab:.2} m neben der Straße", art.name(), i + 1));
                }
                Err(e) => { c.check(false, || format!("{} auf Runde {}: {e}", art.name(), i + 1)); }
            }
        }
    }
    // ---- a block of concrete on the street stops it, a house beside the bend is touched
    let weg = gerundet(&[[-100.0, 860.0], [-100.0, 930.0]], 12.5);
    let mut s = gespann(g, Art::Leopard, false, weg[0], weg[1])?;
    s.sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(4.0, 2.0, 1.0)), Iso::at(Vec3::new(-100.0, LAGER_Y + 2.0, 890.0))).with_layers(game2_core::welt::EBENE_WELT, u32::MAX)).map_err(|e| format!("{e:?}"))?;
    let e = entlang(&mut s, &weg, &kk, 9.0);
    c.check(e.is_err(), || String::from("Gegenprobe: durch einen Betonblock gefahren"));
    c.check(neben(-108.0, 930.0) > 2.0 && neben(-100.0, 930.0) == 0.0, || String::from("Gegenprobe: das Grün gilt als Straße"));
    let mut s = gespann(g, Art::Leopard, false, weg[0], weg[1])?;
    let mut mehr = kk.clone();
    mehr.push((("Bude", -102.0, 890.0, 0.0), [-103.0, 0.0, 888.0, -101.0, 3.0, 892.0]));
    let e = entlang(&mut s, &weg, &mehr, 9.0);
    c.check(e.as_ref().is_err_and(|e| e.contains("Bude")), || format!("Gegenprobe: an der Bude vorbei: {e:?}"));
    Ok(())
}

/// into the halls and out again
fn hallen(c: &mut Ctx, g: &Arc<Gelaende>, k: &Kollision) -> Result<(), String> {
    let kk = alle_kaesten(g, k);
    let mut wege: Vec<(String, Art, bool, Vec<P>, Option<f64>)> = Vec::new();
    // ---- the workshop: the two lanes with gates behind right through, the others in and back
    for (i, &x) in SPUREN.iter().enumerate() {
        let von = if x > 0.0 { [x - 45.0, 901.0] } else { [x + 45.0, 901.0] };
        if i < 2 {
            for (a, l) in [(Art::Leopard, false), (Art::LkwHx, true)] {
                // (a trailer cuts the corner: its lorry keeps to the street's far side)
                let (von, z) = if l { ([von[0], 899.0], 899.0) } else { (von, 901.0) };
                wege.push((format!("Werkstatt, Spur {}", i + 1), a, l, alloc::vec![von, [x, z], [x, 960.0], [x - 40.0, 971.0], [x - 70.0, 972.0]], None));
            }
        } else {
            wege.push((format!("Werkstatt, Spur {}", i + 1), Art::Leopard, false, alloc::vec![von, [x, 901.0], [x, 934.5]], Some(902.0)));
        }
    }
    // ---- the sheds: through, the outer places too; one place from behind
    for (r, name) in [(1usize, "Unterstand 1"), (3, "Unterstand 2")] {
        for p in [0, 2, 5] {
            let x = REIHEN[r].ort[0] + REIHEN[r].schritt * p as f64;
            // (out to the street between the sheds' yard and the next one; the yard before the garages is 16 m deep)
            let (weg, raus) = if r == 1 { (1.0, [[-112.0, 946.0], [-100.0, 946.0]]) } else { (-1.0, [[118.0, 962.0], [118.0, 972.0]]) };
            let mut w = alloc::vec![[x - 40.0 * weg, 901.0], [x, 901.0], [x, 946.0]];
            if r == 1 {
                w.extend(raus);
            } else {
                w[2] = [x, 972.0];
                w.push([x + 40.0, 972.0]);
            }
            wege.push((format!("{name}, Platz {}", p + 1), Art::Leopard, false, w.clone(), None));
            if r == 1 {
                (w[2][1], w[3][1]) = (947.5, 947.5);
            }
            wege.push((format!("{name}, Platz {}", p + 1), Art::LkwHx, true, w, None));
        }
    }
    // ---- the four halls at the yard, the washing place, the garages
    for x in [-156.0, -52.0, 52.0, 156.0] {
        wege.push((format!("Halle bei {x:.0}"), Art::Leopard, false, alloc::vec![[x - 34.0, 862.0], [x + 4.0, 862.0], [x + 4.0, 883.0]], Some(862.0)));
    }
    for x in [247.5, 260.5] {
        for (a, l) in [(Art::Leopard, false), (Art::LkwHx, true)] {
            wege.push((format!("Waschplatte bei {x:.0}"), a, l, alloc::vec![[x - 45.0, 902.0], [x, 902.0], [x, 972.0], [x + 28.0, 972.0]], None));
        }
    }
    for i in [1, 4, 6] {
        let x = -156.0 - (20.125 - 5.75 * i as f64);
        wege.push((format!("Garage {}", i + 1), Art::Jeep, false, alloc::vec![[x + 24.0, 946.0], [x, 946.0], [x, 958.0]], Some(946.0)));
    }
    let mut heil = 0;
    let n = wege.len();
    for (name, art, last, weg, zur) in wege {
        let weg = gerundet(&weg, if art == Art::Jeep { 6.0 } else if last && !name.starts_with("Unterstand 1") { 12.0 } else if last { 10.0 } else { 8.0 });
        let mut s = gespann(g, art, last, weg[0], weg[1])?;
        let e = entlang(&mut s, &weg, &kk, 5.0).and_then(|_| zur.map_or(Ok(()), |z| zurueck(&mut s, z, &kk)));
        let mit = if last { " mit Anhänger" } else { "" };
        heil += usize::from(c.check(e.is_ok(), || format!("{name}: {}{mit}: {}", art.name(), e.as_ref().err().cloned().unwrap_or_default())));
    }
    c.note(&format!("{heil} von {n} Fahrten in die Hallen und wieder heraus"));
    // ---- the closed gate behind the third lane holds
    let x = SPUREN[2];
    let weg = gerundet(&[[x, 916.0], [x, 960.0]], 8.0);
    let mut s = gespann(g, Art::Leopard, false, weg[0], weg[1])?;
    let e = entlang(&mut s, &weg, &kk, 5.0);
    c.check(e.as_ref().is_err_and(|e| e.contains("werkstatt")), || format!("Gegenprobe: durch das geschlossene Tor: {e:?}"));
    Ok(())
}

// ---- on foot

/// half a figure's breadth and a little, what one steps over, how high a figure is (m)
const LEIB: f64 = 0.42;
const TRITT: f64 = 0.33;
const HOCH: f64 = 1.85;
/// the grid of the ways on foot (m)
const JE: f64 = 0.5;

struct Netz {
    n: [usize; 2],
    frei: Vec<bool>,
}

impl Netz {
    fn neu(g: &Gelaende, kk: &[(Ding, [f64; 6])]) -> Netz {
        let [x0, z0, x1, z1] = BEREICH;
        let n = [((x1 - x0) / JE) as usize, ((z1 - z0) / JE) as usize];
        let mut frei = alloc::vec![true; n[0] * n[1]];
        let mut zu = |q: [f64; 4]| {
            let i = |v: f64, o: f64, n: usize| (((v - o) / JE).max(0.0) as usize).min(n - 1);
            for k in i(q[1], z0, n[1])..=i(q[3], z0, n[1]) {
                for j in i(q[0], x0, n[0])..=i(q[2], x0, n[0]) {
                    let (x, z) = (x0 + JE * (j as f64 + 0.5), z0 + JE * (k as f64 + 0.5));
                    if x > q[0] && x < q[2] && z > q[1] && z < q[3] {
                        frei[k * n[0] + j] = false;
                    }
                }
            }
        };
        for (_, q) in kk.iter().filter(|(_, q)| q[4] > TRITT && q[1] < HOCH) {
            zu([q[0] - LEIB, q[2] - LEIB, q[3] + LEIB, q[5] + LEIB]);
        }
        for b in g.baeume.iter().filter(|b| b.ort.z > z0 - 2.0 && b.ort.z < z1 + 2.0 && b.ort.x > x0 - 2.0 && b.ort.x < x1 + 2.0) {
            let r = PFLANZEN[b.art as usize].1 * b.gross;
            if b.art == ZAUN {
                let (s, c) = sincos(b.gier);
                let (a, d) = (1.3 * c.abs() + 0.05, 1.3 * s.abs() + 0.05);
                zu([b.ort.x - a - LEIB, b.ort.z - d - LEIB, b.ort.x + a + LEIB, b.ort.z + d + LEIB]);
            } else if r > 0.0 {
                zu([b.ort.x - r - LEIB, b.ort.z - r - LEIB, b.ort.x + r + LEIB, b.ort.z + r + LEIB]);
            }
        }
        // (the steep front of the earth over the magazine is no way)
        Netz { n, frei }
    }

    fn feld(&self, p: P) -> usize {
        let i = |v: f64, o: f64, n: usize| (((v - o) / JE).max(0.0) as usize).min(n - 1);
        i(p[1], BEREICH[1], self.n[1]) * self.n[0] + i(p[0], BEREICH[0], self.n[0])
    }

    fn ort(&self, f: usize) -> P {
        [BEREICH[0] + JE * ((f % self.n[0]) as f64 + 0.5), BEREICH[1] + JE * ((f / self.n[0]) as f64 + 0.5)]
    }

    fn nachbarn(&self, f: usize) -> impl Iterator<Item = (usize, bool)> + '_ {
        let (x, z) = ((f % self.n[0]) as i64, (f / self.n[0]) as i64);
        [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)].into_iter().filter_map(move |(a, b): (i64, i64)| {
            let da = |x: i64, z: i64| x >= 0 && z >= 0 && x < self.n[0] as i64 && z < self.n[1] as i64 && self.frei[z as usize * self.n[0] + x as usize];
            // (no cutting of corners)
            (da(x + a, z + b) && da(x + a, z) && da(x, z + b)).then(|| ((z + b) as usize * self.n[0] + (x + a) as usize, a != 0 && b != 0))
        })
    }

    /// the places nobody gets to from `a`: how many squares in pieces of more than a square metre, one of them
    fn ab(&self, a: P) -> (usize, Option<P>) {
        let mut da = alloc::vec![false; self.frei.len()];
        let fluten = |da: &mut Vec<bool>, von: usize| -> usize {
            let mut offen = alloc::vec![von];
            da[von] = true;
            let mut zahl = 0;
            while let Some(f) = offen.pop() {
                zahl += 1;
                for (n, _) in self.nachbarn(f) {
                    if !da[n] {
                        da[n] = true;
                        offen.push(n);
                    }
                }
            }
            zahl
        };
        fluten(&mut da, self.feld(a));
        let (mut weg, mut wo) = (0, None);
        for f in 0..self.frei.len() {
            if self.frei[f] && !da[f] {
                let n = fluten(&mut da, f);
                if n > 4 {
                    weg += n;
                    wo = wo.or(Some(self.ort(f)));
                }
            }
        }
        (weg, wo)
    }

    /// the shortest way (Dijkstra), as points
    fn weg(&self, a: P, b: P) -> Option<Vec<P>> {
        let (von, bis) = (self.naechstes(a)?, self.naechstes(b)?);
        let mut weit = alloc::vec![u32::MAX; self.frei.len()];
        let mut her = alloc::vec![usize::MAX; self.frei.len()];
        let mut offen = BinaryHeap::new();
        let rest = |f: usize| (10.0 / JE * abstand(self.ort(f), self.ort(bis))) as u32;
        weit[von] = 0;
        offen.push((core::cmp::Reverse(rest(von)), von));
        while let Some((_, f)) = offen.pop() {
            if f == bis {
                let mut w = alloc::vec![self.ort(f)];
                let mut f = f;
                while f != von {
                    f = her[f];
                    w.push(self.ort(f));
                }
                w.reverse();
                return Some(w);
            }
            for (n, schraeg) in self.nachbarn(f) {
                let d = weit[f] + if schraeg { 14 } else { 10 };
                if d < weit[n] {
                    (weit[n], her[n]) = (d, f);
                    offen.push((core::cmp::Reverse(d + rest(n)), n));
                }
            }
        }
        None
    }

    fn naechstes(&self, p: P) -> Option<usize> {
        let f = self.feld(p);
        if self.frei[f] {
            return Some(f);
        }
        (0..self.frei.len()).filter(|&f| self.frei[f] && abstand(self.ort(f), p) < 2.5).min_by(|&a, &b| abstand(self.ort(a), p).total_cmp(&abstand(self.ort(b), p)))
    }
}

/// the figure stands there
fn hin(s: &mut Spiel, g: &Gelaende, p: P) {
    s.figur = CharacterState::new(Vec3::new(p[0], g.hoehe(p[0], p[1]) + 0.05, p[1]));
    s.haltung_zuruecksetzen();
    s.kamera_setzen();
    lauf(s, 20, &Eingabe::default());
}

/// it goes towards a place for n ticks -> how far it came
fn schritte(s: &mut Spiel, nach: P, n: u32, rennt: bool) -> f64 {
    let a = [s.figur.position.x, s.figur.position.z];
    let gier = atan2(a[0] - nach[0], a[1] - nach[1]);
    (s.gier, s.kamera.yaw) = (gier, gier);
    lauf(s, n, &Eingabe { vor: 1.0, laufen: rennt, ..Eingabe::default() });
    abstand(a, [s.figur.position.x, s.figur.position.z])
}

fn gehen(c: &mut Ctx, g: &Arc<Gelaende>, k: &Kollision) -> Result<(), String> {
    let kk = alle_kaesten(g, k);
    let n = Netz::neu(g, &kk);
    let (weg, wo) = n.ab([0.0, 902.0]);
    c.check(weg == 0, || format!("{:.0} m² sind nicht zu erreichen, zum Beispiel {wo:?}", weg as f64 * JE * JE));
    // (four walls round the transformer: nobody gets in)
    let mut mehr = kk.clone();
    for q in [[34.0, 0.0, 950.0, 46.0, 2.0, 950.3], [34.0, 0.0, 963.0, 46.0, 2.0, 963.3], [34.0, 0.0, 950.0, 34.3, 2.0, 963.3], [45.7, 0.0, 950.0, 46.0, 2.0, 963.3]] {
        mehr.push((("Mauer", 40.0, 957.0, 0.0), q));
    }
    c.check(Netz::neu(g, &mehr).ab([0.0, 902.0]).0 > 100, || String::from("Gegenprobe: der Weg führt durch die Mauer"));

    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    // ---- a walk past everything: before every building's front and behind it, along the lanes, over the course, round the mound
    let mut ziele: Vec<P> = alloc::vec![[-100.0, 868.0]];
    for h in HAEUSER.iter().filter(|h| h.art != "kasernentor") {
        let g = h.grund;
        for p in [[0.0, g[3] + 3.4, 0.0, g[3] + 3.4], [g[2] + 1.6, 0.0, g[2] + 1.6, 0.0], [0.0, g[1] - 1.6, 0.0, g[1] - 1.6]] {
            let q = h.auf_karte(p);
            ziele.push([q[0], q[1]]);
        }
    }
    ziele.extend(SPUREN.iter().map(|x| [*x, 929.0]));
    ziele.extend([[-156.0, 926.0], [156.0, 926.0], [-246.0, 920.0], [-242.0, 975.0], [-246.0, 1030.0], [-170.0, 1085.0], [150.0, 1082.0], [280.0, 1080.0], [262.0, 1016.0], [-262.0, 902.0], [0.0, 1005.0], [0.0, 868.0]]);
    ziele.sort_by_key(|p| ((p[0] + 300.0) as i64 / 90, p[1] as i64));
    hin(&mut s, g, ziele[0]);
    let mut meter = 0.0;
    let mut haengt = 0;
    for w in ziele.windows(2) {
        let hier = [s.figur.position.x, s.figur.position.z];
        let Some(weg) = n.weg(hier, w[1]) else {
            c.check(false, || format!("kein Weg von {hier:.0?} nach {:.0?}", w[1]));
            hin(&mut s, g, w[1]);
            continue;
        };
        let (mut i, mut uhr, mut stand) = (0usize, 0, hier);
        while i + 1 < weg.len() {
            let p = [s.figur.position.x, s.figur.position.z];
            while i + 1 < weg.len() && abstand(weg[i], p) < 0.7 {
                i += 1;
            }
            schritte(&mut s, weg[i], 3, true);
            uhr += 3;
            if uhr % 120 == 0 {
                let p = [s.figur.position.x, s.figur.position.z];
                if abstand(p, stand) < 0.6 {
                    haengt += 1;
                    c.check(false, || format!("auf dem Weg nach {:.0?} bleibt er bei {p:.1?} hängen", w[1]));
                    hin(&mut s, g, w[1]);
                    break;
                }
                stand = p;
            }
        }
        meter += weg.len() as f64 * 0.6;
    }
    c.check(s.modus == Modus::ZuFuss, || format!("{:?}", s.modus));
    c.note(&format!("{} Ziele, {meter:.0} m zu Fuß, {haengt}-mal hängen geblieben", ziele.len()));
    // ---- up the steps, the ramps, the mound: from where, to where, how high it is there
    for (name, a, b, hoch) in [
        ("die Laderampe", [-83.4, 941.9], [-79.0, 941.6], 1.15),
        ("die Stufen des Stabs", [0.0, 1028.0], [0.0, 1031.6], 0.75),
        ("die Rampe des Sanitätsgebäudes", [60.0, 1066.0], [60.0, 1071.6], 0.36),
        ("die Stufen der Unterkunft", [-151.75, 1008.0], [-151.75, 1005.0], 0.54),
        ("der Erdwall", [246.0, 1016.0], [264.0, 1016.0], 5.0),
    ] {
        hin(&mut s, g, a);
        for _ in 0..240 {
            if abstand([s.figur.position.x, s.figur.position.z], b) < 0.4 {
                break;
            }
            schritte(&mut s, b, 3, false);
        }
        let y = s.figur.position.y - LAGER_Y;
        c.check((y - hoch).abs() < 0.12, || format!("{name}: er steht {y:.2} m hoch statt {hoch:.2} m, bei ({:.1}, {:.1})", s.figur.position.x, s.figur.position.z));
    }
    // ---- against everything: from places all over, three seconds straight on, then he has to get away in one of eight directions
    let mut z = Pcg32::derive(0x6b61_7365, 3);
    let mut fest = Vec::new();
    let mut zahl = 0;
    while zahl < 260 {
        // (near things: where there is nothing one cannot get stuck)
        let q = kk[(z.next_u32() as usize) % kk.len()].1;
        let r = |z: &mut Pcg32, a: f64, b: f64| a + (b - a) * (z.next_u32() as f64 / u32::MAX as f64);
        let p = [r(&mut z, q[0] - 3.0, q[3] + 3.0), r(&mut z, q[2] - 3.0, q[5] + 3.0)];
        if p[0] < BEREICH[0] + 1.0 || p[0] > BEREICH[2] - 1.0 || p[1] < BEREICH[1] + 1.0 || p[1] > BEREICH[3] - 1.0 || !n.frei[n.feld(p)] {
            continue;
        }
        zahl += 1;
        hin(&mut s, g, p);
        let (sn, cs) = sincos(r(&mut z, 0.0, core::f64::consts::TAU));
        for _ in 0..3 {
            let o = s.figur.position;
            schritte(&mut s, [o.x + 9.0 * sn, o.z + 9.0 * cs], 60, true);
        }
        let o = [s.figur.position.x, s.figur.position.z];
        let frei = (0..8).any(|i| {
            let (sn, cs) = sincos(core::f64::consts::FRAC_PI_4 * i as f64);
            schritte(&mut s, [o[0] + 9.0 * sn, o[1] + 9.0 * cs], 40, false) > 0.7
        });
        if !frei || s.figur.position.y < LAGER_Y - 0.3 {
            fest.push(o);
        }
    }
    c.check(fest.is_empty(), || format!("{} von {zahl} Mal steckt er fest: {:.1?}", fest.len(), &fest[..fest.len().min(6)]));
    Ok(())
}

// ---- the workshop

fn werkstatt(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let boden = HAEUSER[WERKSTATT].boden();
    let faelle: Vec<(String, Art, P, bool)> = SPUREN.iter().enumerate().map(|(i, x)| (format!("Spur {}", i + 1), if i % 2 == 0 { Art::Leopard } else { Art::LkwHx }, [*x, 929.0], true))
        .chain([(String::from("vor dem Tor"), Art::Leopard, [SPUREN[1], boden[1] - 8.0], false), (String::from("hinter der Halle"), Art::LkwHx, [SPUREN[1], boden[3] + 9.0], false), (String::from("auf dem Hof"), Art::Leopard, [20.0, 770.0], false)]).collect();
    for (name, art, o, ganz) in faelle {
        let mut s = gespann(g, art, false, o, [o[0], o[1] + 1.0])?;
        // (before a fight the racks are full for everybody who climbs in: as in one)
        if let Some(gf) = s.gefecht.as_mut() {
            gf.an = true;
            let p = &mut gf.panzer[0];
            p.schaden.struktur = 0.5;
            p.schaden.kette[0] = if art == Art::Leopard { 2.0 } else { 0.0 };
            p.schaden.reifen = if art == Art::Leopard { 0 } else { 0b101 };
            p.schaden.teile.fill(0.4);
        }
        s.meldung = None;
        let mut gesagt = Vec::new();
        for _ in 0..60 * 40 {
            s.tick(&Eingabe::default());
            if let Some(m) = &s.meldung {
                if !gesagt.contains(&m.text) {
                    gesagt.push(m.text.clone());
                }
            }
        }
        let p = s.gefecht.as_ref().and_then(|g| g.panzer.first()).ok_or("gefecht")?;
        let heil = p.schaden.struktur == 1.0 && p.schaden.kette[0] == 0.0 && p.schaden.reifen == 0 && p.schaden.teile.iter().all(|t| *t == 1.0);
        c.check(heil == ganz && (ganz || p.schaden.struktur < 0.55), || format!("{name}, {}: {:.0} % ganz, Reifen {:b}", art.name(), 100.0 * p.schaden.struktur, p.schaden.reifen));
        c.check(gesagt.iter().any(|t| t.contains("Werkstatt")) == ganz, || format!("{name}: gesagt {gesagt:?}"));
    }
    Ok(())
}

// ---- the pictures

/// name, the eye (x, z, over the ground), what it looks at, the angle
type Blick = (&'static str, [f64; 3], [f64; 3], f64);
const BLICKE: &[Blick] = &[
    ("luft", [32.0, 1235.0, 175.0], [32.0, 985.0, 0.0], 62.0),
    ("luft_hof", [-150.0, 760.0, 95.0], [30.0, 985.0, 0.0], 62.0),
    ("luft_ost", [330.0, 880.0, 60.0], [120.0, 1000.0, 0.0], 60.0),
    ("nord_ost", [-206.0, 904.0, 1.7], [-100.0, 905.0, 2.5], 65.0),
    ("nord_west", [285.0, 900.0, 1.7], [150.0, 906.0, 2.5], 65.0),
    ("tor", [-281.5, 880.0, 1.7], [-266.0, 902.0, 2.0], 65.0),
    ("tor_strasse", [-279.0, 890.0, 1.7], [-279.0, 760.0, 2.0], 65.0),
    ("tor_innen", [-246.0, 898.0, 1.7], [-275.0, 903.0, 2.0], 65.0),
    ("gasse_west", [-103.0, 866.0, 1.7], [-97.0, 960.0, 2.0], 65.0),
    ("gasse_west_zurueck", [-97.0, 1050.0, 1.7], [-103.0, 950.0, 2.0], 65.0),
    ("gasse_ost", [103.0, 866.0, 1.7], [97.0, 960.0, 2.0], 65.0),
    ("gasse_ost_zurueck", [97.0, 1050.0, 1.7], [103.0, 950.0, 2.0], 65.0),
    ("mitte_ost", [-214.0, 974.0, 1.7], [-100.0, 973.0, 2.5], 65.0),
    ("mitte_west", [292.0, 970.0, 1.7], [150.0, 975.0, 2.5], 65.0),
    ("sued_ost", [-214.0, 1054.0, 1.7], [-90.0, 1060.0, 2.5], 65.0),
    ("sued_west", [214.0, 1058.0, 1.7], [90.0, 1052.0, 2.5], 65.0),
    ("rand_west", [-222.0, 1048.0, 1.7], [-226.0, 930.0, 2.0], 65.0),
    ("rand_ost", [222.0, 1048.0, 1.7], [230.0, 930.0, 2.0], 65.0),
    ("antreteplatz", [-40.0, 982.0, 1.7], [6.0, 1034.0, 3.5], 65.0),
    ("stab", [22.0, 1012.0, 1.7], [0.0, 1034.0, 3.5], 65.0),
    ("kantine", [-30.0, 1058.0, 1.7], [-56.0, 1074.0, 2.5], 65.0),
    ("sanitaet", [84.0, 1059.0, 1.7], [56.0, 1076.0, 2.5], 65.0),
    ("sportplatz", [-128.0, 1108.0, 2.4], [-172.0, 1080.0, 0.5], 65.0),
    ("hindernisbahn", [-240.0, 920.0, 1.9], [-250.0, 960.0, 0.6], 65.0),
    ("grillplatz", [166.0, 1068.0, 1.7], [151.0, 1083.0, 1.2], 65.0),
    ("bunker", [299.0, 1005.0, 1.9], [275.0, 1017.0, 2.0], 65.0),
    ("lager", [-44.0, 918.0, 1.7], [-70.0, 941.0, 2.0], 65.0),
    ("heizhaus", [46.0, 974.0, 1.7], [62.0, 945.0, 5.0], 70.0),
    ("garagen", [-178.0, 945.0, 1.7], [-155.0, 957.0, 1.5], 65.0),
    ("lkwplatz", [110.0, 973.0, 1.9], [150.0, 955.0, 1.5], 65.0),
    ("waschplatte", [240.0, 905.0, 1.8], [256.0, 940.0, 1.5], 65.0),
    ("unterstand", [-196.0, 909.0, 1.8], [-160.0, 926.0, 2.0], 65.0),
    ("unterstand_innen", [-179.0, 916.0, 1.7], [-140.0, 929.0, 2.0], 70.0),
    ("unterkunft", [-136.0, 1016.0, 1.7], [-168.0, 1001.0, 4.0], 65.0),
    ("unterkunft_ost", [182.0, 1016.0, 1.7], [150.0, 1030.0, 4.0], 65.0),
    ("werkstatt", [-14.0, 899.0, 1.8], [12.0, 920.0, 3.0], 65.0),
    ("werkstatt_innen", [26.5, 916.5, 1.7], [2.0, 934.0, 2.2], 72.0),
    ("werkstatt_quer", [-12.6, 940.5, 1.7], [18.0, 921.0, 2.2], 72.0),
    ("werkstatt_grube", [3.2, 921.0, 1.7], [8.0, 931.0, 0.2], 68.0),
    ("werkstatt_hinten", [31.0, 966.0, 1.8], [8.0, 944.0, 3.0], 65.0),
];

/// the back of the barracks with some of the yard's vehicles where one would find them
pub fn bilder(st: &mut crate::bilder::Studio, foto: &mut crate::t_anhaenger::Foto) -> Result<(), String> {
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    let mut alt = Vec::new();
    for (art, [x, z], grad) in [(Art::Leopard, [SPUREN[2], 930.0], 180.0), (Art::LkwHx, [SPUREN[4], 926.0], 180.0), (Art::Puma, [-168.0, 920.3], 180.0), (Art::Boxer, [-144.0, 920.3], 180.0), (Art::Jeep, [-153.0, 953.0], 180.0), (Art::ManSv, [132.5, 958.0], 0.0), (Art::Kamaz5350, [152.5, 958.0], 0.0)] {
        let Some((k, m)) = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().find(|p| p.bau.art == art).map(|p| (p.koerper, p.bau.mitte))) else { continue };
        if let Some(a) = st.s.sim.iso(k) {
            alt.push((k, a));
        }
        let o = Iso::new(g.ort(x, z) + Vec3::new(0.0, 0.05, 0.0), physics::Quat::from_axis_angle(Vec3::Y, grad * core::f64::consts::PI / 180.0));
        st.s.sim.set_iso(k, Iso::new(o.transform_point(m), o.rot));
    }
    lauf(&mut st.s, 90, &Eingabe::default());
    let auf = |p: [f64; 3]| g.ort(p[0], p[1]) + Vec3::new(0.0, p[2], 0.0);
    for (n, von, nach, fov) in BLICKE {
        foto(st, &format!("kaserne_{n}"), auf(*von), auf(*nach), *fov)?;
    }
    for (k, a) in alt {
        st.s.sim.set_iso(k, a);
    }
    lauf(&mut st.s, 60, &Eingabe::default());
    Ok(())
}
