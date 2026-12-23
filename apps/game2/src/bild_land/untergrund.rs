// bild_land/untergrund -- the far view's sheets (fields, grass) made to fit the ground where men or water shaped it
//
// The fields' meshes lie on the land as it was, in large faces, HUB higher so that the coarse ground does not come through.  Beside a road's bank or
// cutting, at a river, at a lake that will not do: here their faces are cut smaller (each edge decides for itself, so that neighbours fit) and
// their points come down onto the true ground: banks, cuttings, beds.  `einpassen` does it to a square after the fields have been put into it.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::stufe;
use physics::math::{clamp, sqrt};
use physics::Vec3;

use super::wege::belag::teilen;
use super::{boden, haeuser, offen, Bau, Stoff, Wann, Welt, HUB, KACHEL};

/// squares of so many metres say how fine the sheets have to be there
const ZELLE: f64 = 10.0;
const N: usize = (KACHEL / ZELLE) as usize;
/// a rim of so many round the kilometre: its edges ask there too
const RAND: usize = 3;
const S: usize = N + 2 * RAND;
/// the longest edge there (m)
const FEIN: [f64; 4] = [f64::MAX, 26.0, 13.0, 6.5];

struct Raster {
    e: [f64; 2],
    v: Vec<u8>,
}

impl Raster {
    fn an(&self, x: f64, z: f64) -> u8 {
        let i = |v: f64, o: f64| clamp((v - o) / ZELLE + RAND as f64, 0.0, S as f64 - 1.0) as usize;
        self.v[i(z, self.e[1]) * S + i(x, self.e[0])]
    }

    fn mitte(&self, n: usize) -> [f64; 2] {
        [self.e[0] + ((n % S) as f64 - RAND as f64 + 0.5) * ZELLE, self.e[1] + ((n / S) as f64 - RAND as f64 + 0.5) * ZELLE]
    }

    /// how long an edge may be: the finest place it goes through says so
    fn grenze(&self, a: [f64; 2], b: [f64; 2], l: f64) -> f64 {
        let n = (l / (0.6 * ZELLE)) as usize + 1;
        let mut m = 0;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            m = m.max(self.an(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t));
        }
        FEIN[m as usize]
    }
}

/// where the land is not what it was: banks and cuttings, waters
fn raster(w: &Welt, i: i32, k: i32) -> Raster {
    let l = w.l;
    let mut r = Raster { e: w.ecke(i, k), v: vec![0; S * S] };
    // ---- the roads and railways: where they lie more than a hand over or under the land
    let [x0, z0] = r.e;
    let rand = RAND as f64 * ZELLE;
    let k4 = [(x0 - rand) as f32, (z0 - rand) as f32, (x0 + KACHEL + rand) as f32, (z0 + KACHEL + rand) as f32];
    for n in l.netz.korb.kasten(k4) {
        let t = &l.netz.stuecke[n as usize];
        if t.bruecke || t.tunnel {
            continue;
        }
        let m = [0.5 * (t.a.0 + t.b.0) as f64, 0.5 * (t.a.1 + t.b.1) as f64];
        let hub = (0.5 * (t.y[0] + t.y[1]) as f64 - offen(l, m[0], m[1])).abs();
        if hub < 0.5 {
            continue;
        }
        let weit = t.klasse.halb() as f64 + (3.0 + 1.9 * hub).min(23.0);
        let (a, c) = ([m[0] - x0 - weit, m[1] - z0 - weit], [m[0] - x0 + weit, m[1] - z0 + weit]);
        let q = |v: f64| clamp(v / ZELLE + RAND as f64, 0.0, S as f64 - 1.0) as usize;
        for y in q(a[1])..=q(c[1]) {
            for x in q(a[0])..=q(c[0]) {
                r.v[y * S + x] = 3;
            }
        }
    }
    // ---- before bridges and tunnels, the waters
    for n in 0..S * S {
        let [x, z] = r.mitte(n);
        let nah = w.am_bauwerk(x, z);
        if nah > 0.0 {
            r.v[n] = r.v[n].max(if nah > 0.97 { 3 } else { 2 });
        }
        let mut d = f64::MAX;
        if let Some([a, _, halb]) = l.wasser.fluss(x as f32, z as f32) && halb > BREIT {
            d = a as f64;
        }
        if let Some((a, _)) = l.wasser.see(x as f32, z as f32) && (a as f64).abs() < d.abs() {
            d = a as f64;
        }
        // (a narrow stream lies on the sheets as a band: they follow the ground closely there)
        let mut schmal = 0;
        if d > 62.0 && let Some([a, _, halb]) = l.wasser.fluss(x as f32, z as f32) && halb <= BREIT && a < 9.0 {
            schmal = 2;
        }
        // (dykes, dams)
        if l.wasser.wall(x as f32, z as f32).is_some() {
            r.v[n] = 3;
        }
        let fein = if d.abs() < 14.0 { 3 } else if d > 0.0 && d < 62.0 { 2 } else if d < 0.0 { if d > -45.0 { 2 } else { 1 } } else { 0 };
        r.v[n] = r.v[n].max(fein).max(schmal);
    }
    r
}

/// running water broader than twice this has its bed in the far view's sheets; what is narrower lies on them as a band
pub const BREIT: f32 = 2.2;

impl Welt {
    /// how near open water a place is (1 in it and beside it .. 0 some 55 m from it): there the far view's sheets lie on the ground itself
    pub fn am_wasser(&self, x: f64, z: f64) -> f64 {
        let l = self.l;
        let mut n = 0.0f64;
        if let Some([d, _, halb]) = l.wasser.fluss(x as f32, z as f32) && halb > BREIT {
            n = stufe(55.0, 18.0, d as f64);
        }
        if let Some((d, _)) = l.wasser.see(x as f32, z as f32) && d < 60.0 {
            n = n.max(stufe(55.0, 18.0, d as f64));
        }
        n
    }

    /// how much of HUB the sheets keep there: none in a place, at water, before a bridge and a tunnel
    pub fn liegt_auf(&self, x: f64, z: f64) -> f64 {
        self.im_ort(x, z).max(self.am_wasser(x, z)).max(self.am_bauwerk(x, z))
    }
}

/// the sheets a square has got so far, fitted
pub fn einpassen(w: &Welt, b: &mut Bau, i: i32, k: i32) {
    let l = w.l;
    let r = raster(w, i, k);
    if r.v.iter().all(|v| *v == 0) {
        return;
    }
    let um = b.um;
    // (the mouths of tunnels in it: the hill's face is left out there)
    let e = r.e;
    let loecher: Vec<render3d::TerrainHole> = w.tunnelloecher.iter().filter(|h| h.middle[0] > e[0] - 40.0 && h.middle[2] > e[1] - 40.0 && h.middle[0] < e[0] + KACHEL + 40.0 && h.middle[2] < e[1] + KACHEL + 40.0).copied().collect();
    // (a dam of concrete has faces of its own: no grass on them)
    let mauern: Vec<&landstrich::wasser::Wall> = l.wasser.waelle.iter().filter(|q| q.art == landstrich::wasser::Wallart::Staumauer && q.punkte.iter().any(|p| (p.0 as f64) > e[0] - 60.0 && (p.1 as f64) > e[1] - 60.0 && (p.0 as f64) < e[0] + KACHEL + 60.0 && (p.1 as f64) < e[1] + KACHEL + 60.0)).collect();
    for (stoff, wann, m) in &mut b.teile {

        let feld = stoff.0 == 2;
        let wiese = *stoff == haeuser::stoffe::WIESE;
        if *wann != Wann::Fern || !(feld || wiese) {
            continue;
        }
        let ort = |p: &[f32; 3]| [p[0] as f64 + um[0], p[2] as f64 + um[1]];
        // ---- the faces cut smaller
        let mut fertig: Vec<u32> = Vec::with_capacity(m.3.len());
        let mut offene: Vec<[u32; 3]> = m.3.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        // (the same place twice, as the fields' own faces have it, is one here)
        let mut mitten: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for _ in 0..9 {
            let mut neu: Vec<[u32; 3]> = Vec::new();
            for t in offene.drain(..) {
                let p = t.map(|i| ort(&m.0[i as usize]));
                let mut q = [u32::MAX; 3];
                for e in 0..3 {
                    let (a, c) = (p[e], p[(e + 1) % 3]);
                    let lang = sqrt((a[0] - c[0]) * (a[0] - c[0]) + (a[1] - c[1]) * (a[1] - c[1]));
                    if lang > FEIN[3] && lang > r.grenze(a, c, lang) {
                        let (u, v) = (t[e], t[(e + 1) % 3]);
                        q[e] = *mitten.entry((u.min(v), u.max(v))).or_insert_with(|| {
                            let h = |a: f32, b: f32| 0.5 * (a + b);
                            let (x, y) = (m.0[u as usize], m.0[v as usize]);
                            m.0.push([h(x[0], y[0]), h(x[1], y[1]), h(x[2], y[2])]);
                            let (x, y) = (m.1[u as usize], m.1[v as usize]);
                            m.1.push([h(x[0], y[0]), h(x[1], y[1]), h(x[2], y[2])]);
                            let (x, y) = (m.2[u as usize], m.2[v as usize]);
                            m.2.push([h(x[0], y[0]), h(x[1], y[1])]);
                            m.0.len() as u32 - 1
                        });
                    }
                }
                if q == [u32::MAX; 3] {
                    fertig.extend(t);
                } else {
                    teilen(t, q, &mut neu);
                }
            }
            offene = neu;
            if offene.is_empty() {
                break;
            }
        }
        fertig.extend(offene.iter().flatten());
        m.3 = fertig;

        // ---- their points onto the ground
        let grund = if *stoff == Stoff(2, landstrich::typen::FRUECHTE as u8) { -0.6 } else { 0.0 };
        for (p, n) in m.0.iter_mut().zip(&mut m.1) {
            let [x, z] = ort(p);
            if r.an(x, z) == 0 {
                continue;
            }
            let h = |x: f64, z: f64| boden(l, x, z);
            let mut y = h(x, z);
            // (a narrow stream's bed is not in them)
            if let Some([d, _, halb]) = l.wasser.fluss(x as f32, z as f32) && halb <= BREIT && d < 6.0 && l.netz.nah(x as f32, z as f32, 0.0) > 6.0 {
                y = offen(l, x, z);
            }
            let mut auf = -HUB * w.liegt_auf(x, z);
            if wiese {
                let k = w.im_ort(x, z);
                auf += 0.16 * k - 0.18 * (1.0 - k);
            } else {
                auf += grund;
            }
            // (under a road it lies deeper: no face of it comes through)
            let rand = l.netz.nah(x as f32, z as f32, 0.0) as f64;
            if rand < 0.9 {
                auf -= 0.45;
            }
            p[1] = (y + auf) as f32;
            let v = Vec3::new(h(x - 3.0, z) - h(x + 3.0, z), 6.0, h(x, z - 3.0) - h(x, z + 3.0)).normalize_or_zero();
            *n = [v.x as f32, v.y as f32, v.z as f32];
        }
        if !mauern.is_empty() {
            let drin = |t: &[u32]| {
                let p = t.iter().fold([0.0f64; 3], |s, i| { let q = m.0[*i as usize]; [s[0] + (q[0] as f64 + um[0]) / 3.0, s[1] + q[1] as f64 / 3.0, s[2] + (q[2] as f64 + um[1]) / 3.0] });
                mauern.iter().any(|q| {
                    let (a, c) = (q.punkte[0], q.punkte[q.punkte.len() - 1]);
                    let k = landstrich::lot(p[0] as f32, p[2] as f32, a.0, a.1, c.0, c.1);
                    let (d, h) = (landstrich::math::sqrt(k[0]), q.krone[0] - p[1] as f32);
                    k[1] > 0.002 && k[1] < 0.998 && d < q.halb + h.max(0.0) / q.steil + 0.8
                })
            };
            m.3 = m.3.chunks_exact(3).filter(|t| !drin(t)).flatten().copied().collect();
        }
        if !loecher.is_empty() {
            let drin = |t: &[u32]| {
                let p = t.iter().fold([0.0f64; 3], |s, i| { let q = m.0[*i as usize]; [s[0] + (q[0] as f64 + um[0]) / 3.0, s[1] + q[1] as f64 / 3.0, s[2] + (q[2] as f64 + um[1]) / 3.0] });
                loecher.iter().any(|h| (0..3).all(|a| (0..3).map(|i| (p[i] - h.middle[i]) * h.axes[a][i]).sum::<f64>().abs() < h.half[a] + if a == 0 { 3.0 } else { 1.2 }))
            };
            m.3 = m.3.chunks_exact(3).filter(|t| !drin(t)).flatten().copied().collect();
        }
    }
}
