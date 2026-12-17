// frisch -- (before wave 5, S33) a freshly baked cell in the running game: `game2 --beobachten` looks twice a second whether
// welt.py baked the world it plays in anew, and takes over what changed, without a restart
//
//   Beobachter    the state file beside the world (stand.txt), read again by nachsehen(); the baker writes it last, so a new one
//                 means a whole new world.  (Foundation round, S35) It names the state files of the three worlds (stand_nah.txt,
//                 stand_fern.txt, stand_koll.txt: lib/game's WorldState, what every file there is) by their hashes: the three change
//                 together or not at all.  Until then the files under the game are being replaced one by one: the streamers and the
//                 scene take none that their own state does not name (Streamer::set_state, CellScene::set_state)
//
// What happens then is the engine's (docs/GAMECORE.md "Eine frische Zelle im laufenden Spiel"): Szene::uebernehmen gives the changes
// to the Streamers (a cell that changed is read beside the old one) and to the CellScenes (the new packs' numbers); Szene::streamen
// hands a block whose new collision came to the game as a Hide and a Show in one call, so it changes between two ticks, and
// the picture changes once the new pieces and stand-ins are on the GPU.  The workshop's furniture, the figure, the car and the
// places of the game (orte.jfs) are taken at the start only.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::cellfile::Pack;
use game::worldstate::{stamp, WorldChange, WorldState};

use crate::welt::Welt;

/// the three worlds of the town, in the order the scene has them
pub const WELTEN: [&str; 3] = ["nah", "fern", "koll"];

/// the state's file beside welt/
pub const STAND: &str = "stand.txt";

/// looks for a new bake (see the module header)
pub struct Beobachter {
    dir: String,
    /// the file as it was read last
    text: Vec<u8>,
    /// what the game plays in: near, far, collision
    pub stand: [WorldState; 3],
}

impl Beobachter {
    /// from the world the game plays in; Err: it has no state file (an older welt.py), or is just being baked
    pub fn neu(w: &Welt) -> Result<Beobachter, String> {
        let p = format!("{}/{STAND}", w.dir);
        let text = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt: diese Welt ist von einem älteren welt.py (einmal neu backen)"))?;
        let gerade = || format!("{}: die Welt wird gerade gebacken", w.dir);
        let stand = staende(&w.dir, &text)?.ok_or_else(gerade)?;
        let gleich = [&w.nah, &w.fern, &w.koll].into_iter().zip(WELTEN).zip(&stand).all(|((k, n), s)| pack(&w.dir, n, s.pack).is_some_and(|p| p == *k));
        if gleich { Ok(Beobachter { dir: w.dir.clone(), text, stand }) } else { Err(gerade()) }
    }

    /// looks at the state file -> None: nothing new (or a bake is in the middle of it: the next look sees it whole); the changes
    /// from `w`, the world played so far: near, far, collision; an error once for a state that cannot be taken over
    pub fn nachsehen(&mut self, w: &Welt) -> Option<Result<[WorldChange; 3], String>> {
        let text = plat::read_file(&format!("{}/{STAND}", self.dir))?;
        if text == self.text {
            return None;
        }
        let neu = match staende(&self.dir, &text) {
            Ok(s) => s?,
            Err(e) => {
                self.text = text;
                return Some(Err(e));
            }
        };
        // (another hash: the next bake is writing already)
        let mut packs = Vec::new();
        for (n, s) in WELTEN.iter().zip(&neu) {
            packs.push(pack(&self.dir, n, s.pack)?);
        }
        self.text = text;
        let mut c = Vec::new();
        for (((alt, s), p), n) in [&w.nah, &w.fern, &w.koll].into_iter().zip(&self.stand).zip(&packs).zip(&neu) {
            match WorldChange::between(alt, s, p, n) {
                Ok(x) => c.push(x),
                Err(e) => return Some(Err(e)),
            }
        }
        self.stand = neu;
        <[WorldChange; 3]>::try_from(c).ok().map(Ok)
    }
}

/// the pack of one of the worlds on the disk if it is the one of this hash
fn pack(dir: &str, welt: &str, want: u64) -> Option<Pack> {
    let b = plat::read_file(&format!("{dir}/welt/{welt}/world.pack"))?;
    (stamp(&b) == want).then(|| Pack::decode(&b).ok()).flatten()
}

/// the three states stand.txt names (Ok(None): one of them is another bake's already)
fn staende(dir: &str, text: &[u8]) -> Result<Option<[WorldState; 3]>, String> {
    let text = String::from_utf8_lossy(text);
    if text.lines().next() != Some("welten 1") {
        return Err(format!("{STAND}: kein Stand dreier Welten (welten 1)"));
    }
    let mut v = Vec::new();
    for n in WELTEN {
        let want = text.lines().find_map(|l| l.strip_prefix(n).and_then(|r| r.strip_prefix(' '))).ok_or_else(|| format!("{STAND}: {n} fehlt"))?;
        let p = format!("{dir}/stand_{n}.txt");
        let Some(b) = plat::read_file(&p) else { return Ok(None) };
        if crypto::sha2::sha256(&b).iter().map(|x| format!("{x:02x}")).collect::<String>() != want.trim() {
            return Ok(None);
        }
        v.push(WorldState::decode(&String::from_utf8_lossy(&b)).map_err(|e| format!("{p}: {e}"))?);
    }
    Ok(<[WorldState; 3]>::try_from(v).ok())
}
