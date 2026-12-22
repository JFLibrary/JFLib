//! The country road to Erlenried and all the land round the town: what one stands on there (wave 5, part 2: a strip of its own; since the terrain
//! wave it lies in the valley, tal.rs).

use alloc::sync::Arc;

use physics::{BodyId, Simulation};

use crate::gelaende::Gelaende;
use crate::tal::{das_tal, Tal};

/// the road's middle [x, z], from inside the town's last cell to inside the hamlet's first
pub const PUNKTE: [[f64; 2]; 4] = [[161.6, 240.0], [200.0, 400.0], [330.0, 650.0], [390.0, 710.0]];

/// the valley's ground, its trees, the river's edge, the world's border into the world (the app has worked the valley out on all its threads
/// before; else it is done here)
pub fn boden(sim: &mut Simulation) -> Option<BodyId> {
    das_tal(|| Some(Arc::new(Tal::neu(Arc::new(Gelaende::eingebaut().ok()?)))))?.koerper(sim)
}
