// frisch -- (before wave 5, S33) a freshly baked cell in the running game: `game2 --beobachten` looks twice a second whether
// welt.py baked the world it plays in anew, and takes over what changed, without a restart
//
//   Beobachter    the state file beside the world (stand.txt, lib/game's WorldState: what every file of welt/ is), read again by
//                 nachsehen(); the baker writes it last, so a new one means a whole new world.  Until then the files under the
//                 game are being replaced one by one: the streamer and the scene take none that their own state does not name
//                 (Streamer::set_state, CellScene::set_state)
//
//   TuerBau       the collision of the cell with the shop door, whose leaves are the game's: built from the cell's file without them
//                 (2 million triangles: seconds), on a thread of its own, while the old cell stays or, when the cell comes into
//                 reach again, while the game runs on elsewhere (its ticks wait when it stands near); in frames at once
//
// What happens then is the engine's (docs/GAMECORE.md "Eine frische Zelle im laufenden Spiel"): Szene::uebernehmen gives the change
// to the Streamer (a cell that changed is read beside the old one) and to the CellScene (the new pack's numbers); Szene::streamen
// hands a cell whose new data came to the game as a Hide and a Show in one call, so its collision changes between two ticks,
// and the picture changes once the new one is on the GPU.  The workshop's furniture, the figure, the car and the places of the
// game (orte.jfs) are taken at the start only.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use alloc::boxed::Box;
use alloc::sync::Arc;

use game::cellfile::{cell_path, CellData, CellHeader, Pack};
use game::cells::{CellBody, CellId};
use game::worldstate::{stamp, WorldChange, WorldState};

use game2_core::orte::Kasten;
use game2_core::welt::bodies_ohne;

use crate::welt::Welt;

/// the state's file beside welt/
pub const STAND: &str = "stand.txt";

/// looks for a new bake (see the module header)
pub struct Beobachter {
    dir: String,
    /// the file as it was read last
    text: Vec<u8>,
    /// what the game plays in
    pub stand: WorldState,
}

impl Beobachter {
    /// from the world the game plays in; Err: it has no state file (an older welt.py), or is just being baked
    pub fn neu(w: &Welt) -> Result<Beobachter, String> {
        let p = format!("{}/{STAND}", w.dir);
        let text = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt: diese Welt ist von einem älteren welt.py (einmal neu backen)"))?;
        let stand = WorldState::decode(&String::from_utf8_lossy(&text)).map_err(|e| format!("{p}: {e}"))?;
        let mut b = Beobachter { dir: w.dir.clone(), text, stand };
        match b.pack(b.stand.pack) {
            Some(k) if k == w.pack => Ok(b),
            _ => {
                b.text.clear();
                Err(format!("{}: die Welt wird gerade gebacken", w.dir))
            }
        }
    }

    /// the pack on the disk if it is the one of this hash
    fn pack(&self, want: u64) -> Option<Pack> {
        let b = plat::read_file(&format!("{}/welt/world.pack", self.dir))?;
        (stamp(&b) == want).then(|| Pack::decode(&b).ok()).flatten()
    }

    /// looks at the state file -> None: nothing new (or a bake is in the middle of it: the next look sees it whole); the change
    /// from `pack`, the one played so far; an error once for a state that cannot be taken over
    pub fn nachsehen(&mut self, pack: &Pack) -> Option<Result<WorldChange, String>> {
        let text = plat::read_file(&format!("{}/{STAND}", self.dir))?;
        if text == self.text {
            return None;
        }
        let neu = match WorldState::decode(&String::from_utf8_lossy(&text)) {
            Ok(s) => s,
            Err(e) => {
                self.text = text;
                return Some(Err(format!("{STAND}: {e}")));
            }
        };
        // (another hash: the next bake is writing already)
        let p = self.pack(neu.pack)?;
        self.text = text;
        let c = WorldChange::between(pack, &self.stand, &p, &neu);
        if c.is_ok() {
            self.stand = neu;
        }
        Some(c)
    }
}

/// a cell's bodies without the door's leaves, and how many triangles went; None: the file was not the one asked for
type Gebaut = Option<(Vec<CellBody>, usize)>;

/// the collision of a cell that has the shop door in it (see the module header)
pub struct TuerBau {
    pub id: CellId,
    /// it takes an old one's place (else the cell comes in)
    pub tausch: bool,
    fertig: Arc<rt::sync::SpinLock<Option<Gebaut>>>,
}

impl TuerBau {
    /// from the cell's file in `zellen` (the folder welt/), taken only when it is the one of the hash `datei` (None: whatever lies
    /// there); `faden`: on a thread
    pub fn neu(zellen: &str, id: CellId, datei: Option<u64>, ohne: [Kasten; 1], faden: bool, tausch: bool) -> TuerBau {
        let fertig = Arc::new(rt::sync::SpinLock::new(None));
        let (pfad, f) = (format!("{zellen}/{}", cell_path(id)), fertig.clone());
        let arbeit = move || {
            let b = plat::read_file(&pfad).filter(|b| CellHeader::read(b).is_ok_and(|h| datei.is_none_or(|d| h.hash == d)));
            let g = b.and_then(|b| CellData::decode(&b).ok()).map(|d| bodies_ohne(&d, &ohne));
            *f.lock() = Some(g);
        };
        // (2 MB: the stack a loader's thread has; without a thread it is done here)
        if !faden || plat::thread_spawn(2 << 20, Box::new(arbeit.clone())).is_none() {
            arbeit();
        }
        TuerBau { id, tausch, fertig }
    }

    /// what came out, once it is there
    pub fn nehmen(&self) -> Option<Gebaut> {
        self.fertig.lock().take()
    }
}
