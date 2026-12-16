// again -- (GAME2 before wave 5, S33) the bevels and Boolean operations a run has made, by what they were made of.  A town's
// script makes the same body the same way again and again (the frames, sills and mouldings of a house's windows, then of the next
// house), and these are clippings of planes with exact decisions: the most expensive things a script of the town asks for
// (measured in a dense cell: 30 000 bevels 22 s of 46, 5 200 differences 7 s).  The same input gives the same output bit for bit,
// so the second one is a copy of the first.
//
//   Key       the operation, its numbers, and its bodies (their positions' bits, points, triangles: all that Solid::from_convex
//             looks at)
//   Made      what came out: the mesh, its solid, and what the run pays for it (the same the second time)
//   Again     key -> made; found only where the whole key is equal, not its hash alone.  Holds at most MOST triangles of keys and
//             results: full, it takes no more (the rest is made as before)
//
// Only for bodies without cells of their own (a Boolean operation's result keeps its cells and goes the long way).

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec::Vec;

use geom::{Mesh, Solid};

/// the triangles of keys and results held at most (about 100 bytes each)
const MOST: usize = 2_000_000;

/// what an operation is made of (see the module header)
#[derive(PartialEq, Eq)]
pub struct Key {
    hash: u64,
    /// the operation and its numbers, then per body how many positions and indices it has
    how: Vec<u64>,
    positions: Vec<[u64; 3]>,
    /// every body's points, then its indices
    numbers: Vec<u32>,
}

impl Key {
    pub fn of<'a>(how: &[u64], bodies: impl Iterator<Item = &'a Mesh>) -> Key {
        let mut k = Key { hash: 0xcbf2_9ce4_8422_2325, how: how.to_vec(), positions: Vec::new(), numbers: Vec::new() };
        for m in bodies {
            k.how.extend([m.positions.len() as u64, m.points.len() as u64, m.indices.len() as u64]);
            k.positions.extend(m.positions.iter().map(|p| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]));
            k.numbers.extend(m.points.iter().chain(&m.indices));
        }
        let all = k.how.iter().copied().chain(k.positions.iter().flatten().copied()).chain(k.numbers.iter().map(|&v| v as u64));
        k.hash = all.fold(k.hash, |h, v| (h ^ v).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23));
        k
    }
}

/// what came out, and what the run pays for it
pub struct Made {
    pub cost: u64,
    pub solid: Rc<Solid>,
    pub mesh: Rc<Mesh>,
}

/// what was made so far (see the module header)
#[derive(Default)]
pub struct Again {
    by: BTreeMap<u64, Vec<(Key, Made)>>,
    held: usize,
}

impl Again {
    pub fn get(&self, k: &Key) -> Option<&Made> {
        self.by.get(&k.hash)?.iter().find(|(q, _)| q == k).map(|(_, b)| b)
    }

    pub fn put(&mut self, k: Key, b: Made) {
        let n = k.numbers.len() / 3 + b.mesh.triangle_count();
        if self.held + n <= MOST {
            self.held += n;
            self.by.entry(k.hash).or_default().push((k, b));
        }
    }
}
