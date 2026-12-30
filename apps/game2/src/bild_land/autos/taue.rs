// bild_land/autos/taue -- the ropes that hold the boats: from a cleat at the bow and one at the stern to the nearest bollard of the quay or the piles of the
// jetty, hanging through a little, a turn about the bollard (a square of ../feines.rs).  And how a boat rocks where it lies

use game2_core::flugplatz::Land;
use game2_core::land_boden;
use landstrich::typen::Dingart;
use physics::math::{sincos, sqrt};
use physics::{Quat, Vec3};

use super::{stoffe, tafel};
use crate::bild_land::feines::Zelle;
use crate::bild_land::haeuser::{dinge, farben};
use crate::bild_land::{Bau, Wann, Welt};

/// by its kind (landstrich boote.rs): the cleat at the bow, at the stern (x to the side, y, z)
const KLAMPEN: [[[f64; 3]; 2]; landstrich::boote::ARTEN] = [
    [[0.05, 0.46, 1.86], [0.04, 0.38, -2.02]],
    [[0.04, 0.93, 2.05], [0.86, 0.60, -2.25]],
    [[0.26, 0.97, 2.75], [0.68, 0.72, -2.90]],
    [[0.32, 1.29, 3.05], [1.22, 0.95, -3.35]],
    [[1.17, 1.16, 9.3], [1.57, 1.06, -10.9]],
    [[0.97, 0.88, 3.55], [1.07, 0.74, -5.05]],
    [[1.74, 0.70, 5.0], [1.74, 0.70, -5.2]],
    [[1.97, 1.20, 15.4], [2.22, 1.38, -16.5]],
    [[3.10, 0.82, 5.9], [3.10, 0.82, -5.9]],
];

fn rohr(b: &mut Bau, p: &[Vec3], r: f64) {
    let u = tafel::nr("ziv_tau").map_or([0.5; 2], tafel::mitte).map(|v| v as f64);
    const N: usize = 5;
    let mut alt: Option<[(Vec3, Vec3); N]> = None;
    for i in 0..p.len() {
        let l = (p[(i + 1).min(p.len() - 1)] - p[i.max(1) - 1]).normalize_or_zero();
        let s = l.cross(if l.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize_or_zero();
        let o = s.cross(l);
        let neu: [(Vec3, Vec3); N] = core::array::from_fn(|k| { let (sn, cs) = sincos(core::f64::consts::TAU * k as f64 / N as f64); let n = s * cs + o * sn; (p[i] + n * r, n) });
        if let Some(a) = alt {
            for k in 0..N {
                let j = (k + 1) % N;
                b.viereck(stoffe::TEILE, Wann::Immer, [a[k].0, a[j].0, neu[j].0, neu[k].0], (a[k].1 + a[j].1).normalize_or_zero(), [u; 4]);
            }
        }
        alt = Some(neu);
    }
}

pub fn fein(w: &Welt, b: &mut Bau, z: &Zelle) {
    let l = w.l;
    let k = z.kachel();
    for &(o, n) in &w.an(k.0, k.1).dinge {
        let ort = &l.orte[o as usize];
        let d = &ort.bestand.dinge[n as usize];
        if d.art != Dingart::Boot || !z.hat((ort.x + d.x) as f64, (ort.z + d.z) as f64) {
            continue;
        }
        let Some((_, _, lage)) = land_boden::wagen(Land(l), ort, d) else { continue };
        let art = landstrich::boote::art(d);
        let lang = landstrich::boote::mass(d).0.1 as f64;
        // ---- what it can be made fast to
        let mut fest: alloc::vec::Vec<(Vec3, f64)> = alloc::vec::Vec::new();
        for q in &ort.bestand.dinge {
            let (x, y) = ((ort.x + q.x) as f64, (ort.z + q.z) as f64);
            if (x - lage.pos.x).abs() > lang + 11.0 || (y - lage.pos.z).abs() > lang + 11.0 {
                continue;
            }
            if q.art == Dingart::Poller {
                let hafen = q.wurf >> 15 == 1;
                fest.push((Vec3::new(x, land_boden::stand(Land(l), x, y) + if hafen { 0.16 } else { 0.46 }, y), if hafen { 0.105 } else { 0.10 }));
            } else if q.art == Dingart::Steg {
                let h = Vec3::new(q.hin.0 as f64, 0.0, q.hin.1 as f64);
                for t in [0.8, 3.6, 6.4, 8.5] {
                    for s in [-0.84, 0.84] {
                        fest.push((Vec3::new(x, lage.pos.y + if t > 8.0 { 0.86 } else { 0.40 }, y) + h * t + Vec3::new(h.z, 0.0, -h.x) * s, 0.065));
                    }
                }
            }
        }
        for m in KLAMPEN[art] {
            let mut best: Option<(f64, Vec3, Vec3, f64)> = None;
            for &(p, r) in &fest {
                for s in [-1.0, 1.0] {
                    let a = lage.pos + lage.rot.rotate(Vec3::new(m[0] * s, m[1], m[2]));
                    let e = (p - a).length();
                    if e < 0.5 * lang + 5.0 && best.is_none_or(|b| e < b.0) {
                        best = Some((e, a, p, r));
                    }
                }
            }
            let Some((e, a, p, r)) = best else { continue };
            let dick = if lang > 10.0 { 0.024 } else if lang > 4.0 { 0.015 } else { 0.010 };
            let zahl = ((e / 0.45) as usize).clamp(5, 14);
            let tief = (0.05 + 0.055 * e).min((p.y.min(a.y) - lage.pos.y - 0.06).max(0.02));
            // (from the boat up to the stone's edge, over it to the bollard)
            let kante = (1..40).map(|i| p.lerp(a, i as f64 / 40.0)).find(|q| !l.kais.stein(q.x as f32, q.z as f32, 0.03)).filter(|_| l.kais.stein(p.x as f32, p.z as f32, 0.0));
            let hang = |a: Vec3, p: Vec3, n: usize, tief: f64| (0..=n).map(move |i| { let t = i as f64 / n as f64; a.lerp(p, t) - Vec3::Y * (4.0 * t * (1.0 - t) * tief) });
            let mut linie: alloc::vec::Vec<Vec3> = match kante {
                Some(k) => {
                    let k = Vec3::new(k.x, p.y - 0.16 + dick + 0.006, k.z);
                    hang(a, k, zahl, tief.min(0.12)).chain((1..=3).map(|i| k.lerp(p, i as f64 / 3.0))).collect()
                }
                None => hang(a, p, zahl, tief).collect(),
            };
            // (a turn and a half about what holds it)
            let hin = p - a;
            let g = sqrt(hin.x * hin.x + hin.z * hin.z).max(0.01);
            let (u, v) = (Vec3::new(-hin.x / g, 0.0, -hin.z / g), Vec3::new(-hin.z / g, 0.0, hin.x / g));
            linie.pop();
            for i in 0..=12 {
                let (sn, cs) = sincos(core::f64::consts::TAU * 1.5 * i as f64 / 12.0);
                linie.push(p + (u * cs + v * sn) * (r + dick) - Vec3::Y * (0.004 * i as f64 * dick / 0.012));
            }
            rohr(b, &linie, dick);
        }
    }
}

/// a bollard of cast iron as a quay has them: a foot with bolts, a neck, a head that no rope slips over
pub(in crate::bild_land) fn hafenpoller(w: &mut dinge::W) {
    w.dreh(farben::STAHL_DUNKEL, [0.0; 3], &[[0.20, -0.06], [0.20, 0.025], [0.185, 0.04], [0.13, 0.05], [0.105, 0.09], [0.098, 0.20], [0.105, 0.27], [0.155, 0.315], [0.165, 0.345], [0.150, 0.375], [0.08, 0.40], [0.0, 0.405]], 14);
    for i in 0..6 {
        let w0 = i as f32 * core::f32::consts::TAU / 6.0;
        let (s, c) = (landstrich::math::sin(w0), landstrich::math::cos(w0));
        w.dreh(farben::STAHL, [0.165 * s, 0.03, 0.165 * c], &[[0.016, 0.0], [0.016, 0.022], [0.0, 0.026]], 6);
    }
}

/// how a boat lies just now: a few centimetres up and down, a degree to the side; small ones more and quicker than large ones
pub fn schaukeln(ort: Vec3, rot: Quat, lang: f64, t: f64) -> (Vec3, Quat) {
    let k = 1.0 / (1.0 + 0.22 * lang);
    let los = 0.37 * ort.x + 0.61 * ort.z;
    let w = |je: f64, ab: f64| sincos(core::f64::consts::TAU * (t / (je * (1.0 + 0.04 * lang)) + 0.159 * los + ab)).0;
    let hoch = 0.075 * k * (0.6 * w(3.1, 0.0) + 0.4 * w(1.9, 0.3));
    let roll = 0.070 * k * (0.7 * w(2.6, 0.55) + 0.3 * w(1.5, 0.1));
    let stampf = 0.022 * k * w(3.7, 0.2);
    (ort + Vec3::Y * hoch, rot.mul(Quat::from_axis_angle(Vec3::Z, roll)).mul(Quat::from_axis_angle(Vec3::X, stampf)))
}
