// szene -- (stub while the window is being written) the cells' collision loaded at once
use alloc::format;
use alloc::string::String;

use game::cellfile::{cell_path, CellData};
use game::cells::Cell;
use game2_core::orte::Orte;
use game2_core::welt::Zellkoerper;
use physics::Simulation;

/// every cell of the world's pack read, decoded and its collision put into the simulation without the door's leaves ->
/// the triangles taken out
pub fn zellen_laden(w: &crate::welt::Welt, sim: &mut Simulation, o: &Orte) -> Result<usize, String> {
    let ohne = [o.werkstatt.kasten_welt(&o.werkstatt.tuer.kasten)];
    let mut zk = Zellkoerper::neu();
    for pc in &w.pack.cells {
        let p = format!("{}/{}", w.zellen(), cell_path(pc.id));
        let b = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?;
        let d = CellData::decode(&b).map_err(|e| format!("{p}: {e:?}"))?;
        let c = Cell::build(d, b.len()).map_err(|e| format!("{p}: {e:?}"))?;
        zk.zeigen(pc.id, &c, sim, &ohne);
    }
    Ok(zk.weg)
}
