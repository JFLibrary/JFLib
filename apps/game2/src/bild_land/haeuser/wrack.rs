// bild_land/haeuser/wrack -- what is left of a thing of a place that was blown up or run over: its own boards, tubes, cloth lying about, a box bent and burst
//
//   brechen   a model's meshes -> the same number of them, of the same materials (an instance changes its mesh and nothing else: zellen.rs)
//   grob      ... for afar: without the small pieces
//
// A piece is what hangs together in a mesh.  It turns onto its flat side and comes to lie near where it was; what is as large as a hut stays where it stood, crooked.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::farben;
use super::form::{wuerfel, V};
use super::stoffe::GLATT;
use crate::bild_land::Stoff;
use crate::bild_weite::Netz;

fn wurzel(v: &mut [u32], mut i: u32) -> u32 {
    while v[i as usize] != i {
        v[i as usize] = v[v[i as usize] as usize];
        i = v[i as usize];
    }
    i
}

struct Stueck {
    lo: V,
    hi: V,
    nr: u32,
}

/// which piece each corner of a mesh belongs to, the pieces
fn stuecke(m: &Netz) -> (Vec<u32>, BTreeMap<u32, Stueck>) {
    let mut eltern: Vec<u32> = (0..m.0.len() as u32).collect();
    let mut da: BTreeMap<[i32; 3], u32> = BTreeMap::new();
    for (n, p) in m.0.iter().enumerate() {
        // (corners at one place with other normals are the same corner)
        let o = *da.entry(p.map(|v| (v * 250.0) as i32)).or_insert(n as u32);
        let (a, b) = (wurzel(&mut eltern, o), wurzel(&mut eltern, n as u32));
        eltern[a.max(b) as usize] = a.min(b);
    }
    for d in m.3.chunks_exact(3) {
        for k in 1..3 {
            let (a, b) = (wurzel(&mut eltern, d[0]), wurzel(&mut eltern, d[k]));
            eltern[a.max(b) as usize] = a.min(b);
        }
    }
    let zu: Vec<u32> = (0..m.0.len() as u32).map(|n| wurzel(&mut eltern, n)).collect();
    let mut v: BTreeMap<u32, Stueck> = BTreeMap::new();
    for (n, p) in zu.iter().zip(&m.0) {
        let nr = v.len() as u32;
        let s = v.entry(*n).or_insert(Stueck { lo: *p, hi: *p, nr });
        for k in 0..3 {
            (s.lo[k], s.hi[k]) = (s.lo[k].min(p[k]), s.hi[k].max(p[k]));
        }
    }
    (zu, v)
}

/// about an axis (0 x, 1 y, 2 z)
fn drehen(p: V, achse: usize, w: f32) -> V {
    let (s, c) = (landstrich::math::sin(w), landstrich::math::cos(w));
    match achse {
        0 => [p[0], c * p[1] - s * p[2], s * p[1] + c * p[2]],
        1 => [c * p[0] + s * p[2], p[1], c * p[2] - s * p[0]],
        _ => [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]],
    }
}

/// `salz`: another heap for each variant
pub fn brechen(nah: &[(Stoff, Netz)], salz: u32) -> Vec<(Stoff, Netz)> {
    use core::f32::consts::{PI, TAU};
    nah.iter().enumerate().map(|(teil, (stoff, m))| {
        let (zu, stuecke) = stuecke(m);
        let mut aus: Netz = (Vec::with_capacity(m.0.len()), Vec::with_capacity(m.0.len()), m.2.clone(), m.3.clone());
        for (n, (p, q)) in m.0.iter().zip(&m.1).enumerate() {
            let s = &stuecke[&zu[n]];
            let w = |k: u32| wuerfel(salz ^ (teil as u32) << 8 ^ s.nr.wrapping_mul(0x9E37_79B9), 300 + k);
            let halb = [0, 1, 2].map(|k| 0.5 * (s.hi[k] - s.lo[k]));
            let mitte = [0, 1, 2].map(|k| 0.5 * (s.hi[k] + s.lo[k]));
            // (bent: the same for all corners at one place)
            let ort = p.map(|v| (v * 250.0) as i32 as u32);
            let beule = |k: u32| wuerfel(ort[0] ^ ort[1].rotate_left(11) ^ ort[2].rotate_left(22) ^ salz, 340 + k) - 0.5;
            let mut l = [0, 1, 2].map(|k| p[k] - mitte[k]);
            let lang = halb[0].max(halb[1]).max(halb[2]);
            let fest = halb.iter().all(|h| *h > 0.42);
            let krumm = if fest { 0.16 } else if lang > 0.6 { 0.10 } else { 0.0 };
            for k in 0..3 {
                l[k] += krumm * beule(k as u32) * (halb[k] / lang.max(0.01)).max(0.25);
            }
            // ---- how it turns
            let dreh = |v: V| -> V {
                if fest {
                    return drehen(drehen(v, 0, 0.22 * (w(0) - 0.5)), 2, 0.30 * (w(1) - 0.5));
                }
                // (its thinnest side up)
                let duenn = (0..3).min_by(|a, b| halb[*a].total_cmp(&halb[*b])).unwrap_or(1);
                let v = match duenn {
                    0 => drehen(v, 2, 0.5 * PI),
                    2 => drehen(v, 0, 0.5 * PI),
                    _ if w(2) < 0.5 => drehen(v, 0, PI),
                    _ => v,
                };
                let schief = 0.35 * (0.7 / lang.max(0.7));
                drehen(drehen(drehen(v, 1, TAU * w(3)), 0, schief * (w(4) - 0.5)), 2, schief * (w(5) - 0.5))
            };
            let r = dreh(l);
            // ---- where it comes to lie
            let duenn = halb[0].min(halb[1]).min(halb[2]);
            let ziel = if fest {
                [mitte[0], mitte[1] - 0.10 * halb[1], mitte[2]]
            } else {
                // (farther the higher it was; large pieces keep near)
                let weit = (0.35 + 0.30 * mitte[1].clamp(0.0, 3.0)) * (0.8 / lang.max(0.8));
                let a = TAU * w(6);
                let [x, z] = [landstrich::math::cos(a) * weit * w(7), landstrich::math::sin(a) * weit * w(7)];
                [0.8 * mitte[0] + x, duenn + 0.02 + 0.16 * w(8) * w(9) + 0.10 * lang * w(4).max(w(5)) * 0.35, 0.8 * mitte[2] + z]
            };
            aus.0.push([0, 1, 2].map(|k| r[k] + ziel[k]));
            aus.1.push(dreh(*q));
            // (scorched)
            if *stoff == GLATT && w(10) < 0.45 {
                aus.2[n] = farben::RUSS.mitte(p[0] + p[2]);
            }
        }
        (*stoff, aus)
    }).collect()
}

/// without what is smaller than two hands
pub fn grob(m: &Netz) -> Netz {
    let (zu, stuecke) = stuecke(m);
    let gross = |n: u32| { let s = &stuecke[&zu[n as usize]]; (0..3).map(|k| s.hi[k] - s.lo[k]).fold(0.0, f32::max) > 0.55 };
    let mut neu = alloc::vec![u32::MAX; m.0.len()];
    let mut aus = Netz::default();
    for d in m.3.chunks_exact(3).filter(|d| gross(d[0])) {
        for &i in d {
            if neu[i as usize] == u32::MAX {
                neu[i as usize] = aus.0.len() as u32;
                aus.0.push(m.0[i as usize]);
                aus.1.push(m.1[i as usize]);
                aus.2.push(m.2[i as usize]);
            }
            aus.3.push(neu[i as usize]);
        }
    }
    aus
}
