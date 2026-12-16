// cellgrid -- (GAME2 wave 3a; a file of its own before wave 5, S33) the numbers of a streamed world's cells and where they lie:
// CellId and Grid of cells.rs (game::cells::CellId, game::cells::Grid).  The cells' files (cellfile.rs) need nothing else of the
// streamer, so what bakes them depends on no more (modeltool's build.rs).

use alloc::vec::Vec;

use physics::Vec3;
use physics::math::sqrt;

/// a cell's side unless set (metres; docs/GAMECORE.md: why 128)
pub const CELL_SIZE: f64 = 128.0;

/// a cell: its column (x) and row (z); ordered by x, then z
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CellId {
    pub x: i32,
    pub z: i32,
}

impl CellId {
    pub const fn new(x: i32, z: i32) -> CellId {
        CellId { x, z }
    }

    /// the cell as one number (physics::World's user value of its colliders): x in the high 32 bits, z in the low
    pub const fn key(self) -> u64 {
        (self.x as u32 as u64) << 32 | self.z as u32 as u64
    }

    /// the cell of a key
    pub const fn from_key(k: u64) -> CellId {
        CellId { x: (k >> 32) as u32 as i32, z: k as u32 as i32 }
    }
}

/// x rounded down to a whole number, as i32 (beyond its range: its end)
fn floor_i32(x: f64) -> i32 {
    if x.is_nan() {
        return 0;
    }
    if x >= i32::MAX as f64 {
        return i32::MAX;
    }
    if x <= i32::MIN as f64 {
        return i32::MIN;
    }
    let t = x as i64;
    (if (t as f64) > x { t - 1 } else { t }) as i32
}

/// the square cells of a world (see the module header)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    size: f64,
}

impl Default for Grid {
    fn default() -> Grid {
        Grid { size: CELL_SIZE }
    }
}

impl Grid {
    /// cells of `size` metres (None unless finite and positive; a power of two keeps origins exact)
    pub fn new(size: f64) -> Option<Grid> {
        (size.is_finite() && size > 0.0).then_some(Grid { size })
    }

    /// a cell's side
    pub fn size(&self) -> f64 {
        self.size
    }

    /// the cell a point lies in (its x and z)
    pub fn cell_of(&self, p: Vec3) -> CellId {
        CellId::new(floor_i32(p.x / self.size), floor_i32(p.z / self.size))
    }

    /// the corner the cell's positions are relative to: (x * size, 0, z * size)
    pub fn origin(&self, id: CellId) -> Vec3 {
        Vec3::new(id.x as f64 * self.size, 0.0, id.z as f64 * self.size)
    }

    /// the squared horizontal distance from p to the cell's square (0 inside it)
    pub fn distance_sq(&self, id: CellId, p: Vec3) -> f64 {
        let (x0, z0) = (id.x as f64 * self.size, id.z as f64 * self.size);
        let (x1, z1) = (x0 + self.size, z0 + self.size);
        let dx = if p.x < x0 { x0 - p.x } else if p.x > x1 { p.x - x1 } else { 0.0 };
        let dz = if p.z < z0 { z0 - p.z } else if p.z > z1 { p.z - z1 } else { 0.0 };
        dx * dx + dz * dz
    }

    /// the horizontal distance from p to the cell's square (0 inside it)
    pub fn distance(&self, id: CellId, p: Vec3) -> f64 {
        sqrt(self.distance_sq(id, p))
    }

    /// the cells whose square comes within r of p (horizontally), by id
    pub fn cells_within(&self, p: Vec3, r: f64) -> Vec<CellId> {
        let mut out = Vec::new();
        if !(r >= 0.0) || !p.is_finite() {
            return out;
        }
        let lo = self.cell_of(Vec3::new(p.x - r, 0.0, p.z - r));
        let hi = self.cell_of(Vec3::new(p.x + r, 0.0, p.z + r));
        let r2 = r * r;
        let mut x = lo.x;
        loop {
            let mut z = lo.z;
            loop {
                let id = CellId::new(x, z);
                if self.distance_sq(id, p) <= r2 {
                    out.push(id);
                }
                if z == hi.z {
                    break;
                }
                z += 1;
            }
            if x == hi.x {
                break;
            }
            x += 1;
        }
        out
    }
}
