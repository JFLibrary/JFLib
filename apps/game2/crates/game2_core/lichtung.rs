// lichtung -- (the region) the edge of the woods round an airfield's clearing
//
//   wald       how much wood there is at a place, its edge with bays and tongues: the land's map paints by it, young trees stand by it, the trees do
//   pflanzen   Gelaende's trees moved to that edge: none in a bay, new ones on a tongue
//
// The training area by itself lets its trees begin along a square, and the lane beyond its runway is a rectangle; from the ground nobody sees that, from the air over
// a region it was a clearing punched out of the wood.  Without a region nothing of this happens: the area is the one it always was.

use alloc::vec::Vec;

use landstrich::noise::{grad, hash2, unit};
use physics::math::sincos;

use crate::flugplatz;
use crate::munster::{self, Baum, Gelaende, HALB, ZAUN};

/// so far from the middle the area has trees of its own (munster.rs; beyond that the region's woods: landstrich::baeume::PLATZ_AB)
const WEIT: f64 = landstrich::baeume::PLATZ_AB as f64;

/// where the woods' edge at a place really is: so far aside one has to ask (u, z from the airfield's middle)
pub fn versatz(u: f32, z: f32) -> (f32, f32) {
    let n = |s: u32| 62.0 * grad(u / 150.0, z / 150.0, 0x7E1 + s) + 24.0 * grad(u / 47.0, z / 47.0, 0x7E3 + s);
    (n(0), n(1))
}

/// how much wood there is, its edge with bays (0 .. 1)
pub fn wald(u: f64, z: f64) -> f64 {
    let (a, b) = versatz(u as f32, z as f32);
    // (beside the runway none; into the lane before it bushes reach a little way)
    let k = match flugplatz::frei(u, z) {
        true if u.abs().max(z.abs()) < HALB => return 0.0,
        true => 0.4,
        false => 1.0,
    };
    munster::wald(u + k * a as f64, z + k * b as f64)
}

/// the trees round a clearing in a region
pub fn pflanzen(g: &mut Gelaende) {
    // ---- (a place's own throw: the same whoever asks)
    let wurf = |x: f64, z: f64, s: u32| unit(hash2((x * 10.0) as i32, (z * 10.0) as i32, s), 0) as f64;
    // (as densely as munster.rs plants: 0.78 of its places at most; single ones in the heath stay)
    let bleibt = |b: &Baum| {
        let (x, z) = (b.ort.x, b.ort.z);
        let vorher = munster::wald(x, z);
        b.art == ZAUN || b.art > 1 || vorher < 0.05 || wurf(x, z, 0x7F1) * vorher <= wald(x, z)
    };
    g.baeume.retain(&bleibt);
    // (beyond the map it is wood everywhere but in the lane)
    g.ferne.retain(|b| wald(b.ort.x, b.ort.z) > 0.35 + 0.3 * wurf(b.ort.x, b.ort.z, 0x7F2));
    // ---- the tongues: between where the wood began and where it begins now
    const JE: f64 = 8.5;
    let n = (HALB / JE) as i32;
    let mut neu: Vec<Baum> = Vec::new();
    for k in -n..n {
        for i in -n..n {
            let h = hash2(i, k, 0x7F3);
            let (x, z) = ((i as f64 + 0.15 + 0.7 * unit(h, 0) as f64) * JE, (k as f64 + 0.15 + 0.7 * unit(h, 1) as f64) * JE);
            let da = munster::wald(x, z);
            // (none where the area lets nothing grow)
            if !(0.015..0.9).contains(&da) || unit(h, 2) as f64 > 0.78 * (wald(x, z) - da) {
                continue;
            }
            let frei = (0..8).all(|q| { let (s, c) = sincos(q as f64 * core::f64::consts::FRAC_PI_4); let (x, z) = (x + 7.0 * c, z + 7.0 * s); !g.beton_da(x, z) && g.boden(x, z)[3] < 120 && g.spiegel(x, z).is_none() })
                && g.steil(x, z) < 0.5
                && !g.bauten.iter().any(|b| (b.ort.x - x).abs() < 16.0 && (b.ort.z - z).abs() < 16.0)
                && !flugplatz::frei(x, z);
            if frei {
                neu.push(Baum { art: u8::from(unit(h, 3) > 0.74), ort: g.ort(x, z), gier: core::f64::consts::TAU * unit(h >> 5, 0) as f64, gross: 0.66 + 0.42 * unit(h >> 9, 1) as f64 });
            }
        }
    }
    g.baeume.append(&mut neu);
    // ---- beyond the map the area has a quarter of a wood's trees, for one sees only their tops there; from the air one sees the ground between them, and the region's
    // wood begins behind them as dense as woods are: as many again
    let m = (WEIT / JE) as i32;
    for k in -m..m {
        for i in -m..m {
            let h = hash2(i, k, 0x7F4);
            let (x, z) = ((i as f64 + 0.15 + 0.7 * unit(h, 0) as f64) * JE, (k as f64 + 0.15 + 0.7 * unit(h, 1) as f64) * JE);
            let r = x.abs().max(z.abs());
            if r <= HALB || r >= WEIT || unit(h, 2) > 0.24 || wald(x, z) < 0.5 || flugplatz::frei(x, z) || g.beton_da(x, z) || [-9.0, 0.0, 9.0].iter().any(|d| g.spiegel(x + d, z).is_some() || g.spiegel(x, z + d).is_some()) {
                continue;
            }
            // (nor on a road of the region, nor on its bank)
            if g.land.is_some_and(|l| [0.0, flugplatz::OST].iter().any(|o| l.0.netz.nah((x + o) as f32, z as f32, 0.0) < 9.0)) {
                continue;
            }
            g.ferne.push(Baum { art: u8::from(unit(h, 3) > 0.80), ort: g.ort(x, z), gier: core::f64::consts::TAU * unit(h >> 5, 0) as f64, gross: 0.78 + 0.42 * unit(h >> 9, 1) as f64 });
        }
    }
}
