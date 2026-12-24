// bild_land/karte/ferne -- the map's coarse levels, once for the whole region while it is being made: they are there at once wherever one is, and nothing
// at the horizon ever changes.  Each texel is the mean of what the land has there in 8 m; levels coarser than that are means of these

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use render3d::{GroundTile, GROUND_TILE};
use rt::sync::SpinLock;

use super::farben::Toene;
use super::malen::{malen, Bild};
use crate::bild_land::{Welt, X0, X1, Z0, Z1};

/// the level whose texels everything is worked out in (m), the levels that are kept (each twice as coarse as the one before)
const VON: f64 = 8.0;
pub const STUFEN: usize = 3;

pub struct Ferne {
    /// per level (16, 32, 64 m a texel) its tiles
    v: Vec<BTreeMap<(i32, i32), Arc<GroundTile>>>,
    pub bytes: usize,
}

/// a square of pictures to one of half the side
fn halb(v: &[[f32; 4]], n: usize, wichtig: bool) -> Vec<[f32; 4]> {
    let h = n / 2;
    let mut out = Vec::with_capacity(h * h);
    for y in 0..h {
        for x in 0..h {
            let q = [v[2 * y * n + 2 * x], v[2 * y * n + 2 * x + 1], v[(2 * y + 1) * n + 2 * x], v[(2 * y + 1) * n + 2 * x + 1]];
            let all: f32 = q.iter().map(|q| q[3]).sum();
            out.push(if wichtig && all > 1e-3 { let c = |k: usize| q.iter().map(|q| q[k] * q[3]).sum::<f32>() / all; [c(0), c(1), c(2), 0.25 * all] } else { core::array::from_fn(|k| 0.25 * (q[0][k] + q[1][k] + q[2][k] + q[3][k])) });
        }
    }
    out
}

impl Ferne {
    pub fn neu(w: &Welt, t: &Toene, bloecke: bool) -> Ferne {
        // ---- blocks of the coarsest level's tiles: 8 x 8 of the painted ones
        const M: usize = 1 << STUFEN;
        let seite = GROUND_TILE as f64 * VON * M as f64;
        let von = |v: f64| crate::bild_land::wege::floor(v / seite) as i32;
        let liste: Vec<(i32, i32)> = (von(Z0)..=von(Z1 - 1.0)).flat_map(|k| (von(X0)..=von(X1 - 1.0)).map(move |i| (i, k))).collect();
        // (a block's tiles as they come; whoever brings the last one puts it together)
        type Haufen = Vec<(usize, Bild)>;
        let haufen: Vec<SpinLock<Haufen>> = liste.iter().map(|_| SpinLock::new(Vec::new())).collect();
        let fertig = SpinLock::new(Vec::new());
        let _ = plat::parallel_for(liste.len() * M * M, &|n, _| {
            let (b, q) = (n / (M * M), n % (M * M));
            let (i, k) = liste[b];
            let bild = malen(w, t, VON, [i as i64 * M as i64 + (q % M) as i64, k as i64 * M as i64 + (q / M) as i64]);
            let alle = {
                let mut h = haufen[b].lock();
                h.push((q, bild));
                if h.len() < M * M {
                    return;
                }
                core::mem::take(&mut *h)
            };
            // ---- one picture of 1024 texels a side, halved again and again
            let mut s = GROUND_TILE * M;
            let (mut farbe, mut form) = (vec![[0.0f32; 4]; s * s], vec![[0.0f32; 4]; s * s]);
            for (q, b) in alle {
                let (x, y) = (q % M * GROUND_TILE, q / M * GROUND_TILE);
                for z in 0..GROUND_TILE {
                    let o = (y + z) * s + x;
                    farbe[o..o + GROUND_TILE].copy_from_slice(&b.farbe[z * GROUND_TILE..(z + 1) * GROUND_TILE]);
                    form[o..o + GROUND_TILE].copy_from_slice(&b.form[z * GROUND_TILE..(z + 1) * GROUND_TILE]);
                }
            }
            let mut mal = M;
            for stufe in 0..STUFEN {
                (farbe, form) = (halb(&farbe, s, true), halb(&form, s, false));
                (s, mal) = (s / 2, mal / 2);
                for q in 0..mal * mal {
                    let (x, y) = (q % mal * GROUND_TILE, q / mal * GROUND_TILE);
                    let teil = |v: &[[f32; 4]]| (0..GROUND_TILE).flat_map(|z| v[(y + z) * s + x..(y + z) * s + x + GROUND_TILE].iter().copied()).collect::<Vec<_>>();
                    let p = Bild { farbe: teil(&farbe), form: teil(&form), was: Vec::new() }.packen(false, bloecke);
                    fertig.lock().push((stufe, (i * mal as i32 + (q % mal) as i32, k * mal as i32 + (q / mal) as i32), p));
                }
            }
        });
        let mut v: Vec<BTreeMap<(i32, i32), Arc<GroundTile>>> = (0..STUFEN).map(|_| BTreeMap::new()).collect();
        let mut bytes = 0;
        for (stufe, nr, p) in core::mem::take(&mut *fertig.lock()) {
            bytes += p.bytes();
            v[stufe].insert(nr, Arc::new(p));
        }
        Ferne { v, bytes }
    }

    /// a tile of the level so many times twice as coarse as 16 m; None: all of it lies outside of the region
    pub fn an(&self, stufe: usize, nr: (i32, i32)) -> Option<Arc<GroundTile>> {
        self.v[stufe].get(&nr).cloned()
    }
}
