// shape -- (GAME2 wave 2c) more operations for shaped forms on meshes: copies along a path (tiles along a ridge,
// railings, spokes on a rim, setts along a kerb's curve), an irregular jitter of the points (hewn stones, crooked
// beams), a bend about an axis (a sagging beam, a curved mudguard) and the profiles game 2's models ask for
// (an ellipse, a moulding's cyma).  Deterministic as the rest: the jitter hashes the point's number and a seed.

use alloc::format;
use alloc::vec::Vec;

use crate::math::{Affine, Vec3, sin_cos_deg};
use crate::mesh::Mesh;
use crate::{Error, MAX_COPIES, MAX_TRIANGLES};

fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// in [-1, 1)
fn signed(h: u64) -> f64 {
    (h >> 11) as f64 * (2.0 / 9_007_199_254_740_992.0) - 1.0
}

/// the point at arc length `s` along a polyline and the unit direction there (the segment's)
fn at_length(path: &[Vec3], cum: &[f64], s: f64) -> (Vec3, Vec3) {
    let n = path.len();
    let mut k = 0;
    while k + 2 < n && cum[k + 1] < s {
        k += 1;
    }
    let seg = cum[k + 1] - cum[k];
    let t = if seg > 0.0 { ((s - cum[k]) / seg).clamp(0.0, 1.0) } else { 0.0 };
    let d = (path[k + 1] - path[k]).try_normalize().unwrap_or(Vec3::X);
    (path[k] + (path[k + 1] - path[k]) * t, d)
}

impl Mesh {
    /// `count` copies placed at equal distances along the polyline `path` (the first at its start, the last at its
    /// end; one copy: the middle), each turned so its +X runs along the path and its +Y stays as near `up` as the
    /// path allows (its +Z across), then moved there.  Err for fewer than two path points, a path without length, a
    /// count of 0 or too many triangles.
    pub fn along(&self, path: &[Vec3], count: usize, up: Vec3) -> Result<Mesh, Error> {
        if path.len() < 2 || !path.iter().all(|p| p.is_finite()) {
            return Err(Error::Path("der Pfad braucht mindestens zwei endliche Punkte".into()));
        }
        if count == 0 || count > MAX_COPIES || count.saturating_mul(self.triangle_count()) > MAX_TRIANGLES {
            return Err(Error::TooBig(format!("{} Kopien von {} Dreiecken sind zu viele oder keine", count, self.triangle_count())));
        }
        let mut cum = Vec::with_capacity(path.len());
        cum.push(0.0);
        for k in 1..path.len() {
            let last = cum[k - 1];
            cum.push(last + (path[k] - path[k - 1]).length());
        }
        let total = cum[path.len() - 1];
        if !(total > 0.0) {
            return Err(Error::Path("der Pfad hat keine Länge".into()));
        }
        let up = up.try_normalize().unwrap_or(Vec3::Y);
        let mut copies = Vec::with_capacity(count);
        for i in 0..count {
            let s = if count == 1 { total * 0.5 } else { total * i as f64 / (count - 1) as f64 };
            let (p, x) = at_length(path, &cum, s);
            let z = x.cross(up).try_normalize().unwrap_or_else(|| x.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::Z));
            let y = z.cross(x);
            // columns x, y, z: rows of m are their components
            let a = Affine { m: [[x.x, y.x, z.x], [x.y, y.y, z.y], [x.z, y.z, z.z]], t: p };
            copies.push(self.transformed(&a));
        }
        let refs: Vec<&Mesh> = copies.iter().collect();
        Mesh::merge(&refs)
    }

    /// Every point moved by up to `amount` metres in each axis, a hash of its number and `seed` (the vertices of a
    /// point move together, so hard edges stay closed); normals computed again within their groups.  A hewn stone, a
    /// crooked beam: jitter a subdivided box a little.
    pub fn jitter(&self, amount: f64, seed: u64) -> Mesh {
        let mut m = self.clone();
        for (v, &p) in self.points.iter().enumerate() {
            let h = mix64((p as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ mix64(seed));
            let d = Vec3::new(signed(h), signed(mix64(h ^ 1)), signed(mix64(h ^ 2))) * amount;
            m.positions[v] = (self.positions[v] + d).unsigned_zeros();
        }
        m.renormal();
        m
    }

    /// Bent about the Z axis: a point at x keeps its distance along X as an arc of the circle through the origin
    /// with radius `radius` around (0, `radius`, 0) (a positive radius bends the ends up, a sag is negative); y
    /// stays the distance from that arc.  Normals computed again.  Err for a radius of 0 or not finite.
    pub fn bend(&self, radius: f64) -> Result<Mesh, Error> {
        if !(radius.is_finite() && radius != 0.0) {
            return Err(Error::Param(format!("der Radius der Biegung muss endlich und nicht 0 sein, nicht {}", radius)));
        }
        let mut m = self.clone();
        for v in 0..m.positions.len() {
            let p = self.positions[v];
            // the angle of the arc in degrees: x / radius in radians
            let deg = p.x / radius * (180.0 / core::f64::consts::PI);
            let (s, c) = sin_cos_deg(deg);
            let r = radius - p.y;
            m.positions[v] = Vec3::new(r * s, radius - r * c, p.z).unsigned_zeros();
        }
        m.renormal();
        Ok(m)
    }
}

/// An ellipse of `n` points about the origin with half axes rx, ry (counter-clockwise, the first at +x).
pub fn ellipse(rx: f64, ry: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n)
        .map(|i| {
            let (s, c) = sin_cos_deg(360.0 * i as f64 / n as f64);
            [rx * c + 0.0, ry * s + 0.0]
        })
        .collect()
}
