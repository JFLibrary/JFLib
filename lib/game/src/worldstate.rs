// worldstate -- (GAME2 before wave 5, S33) what the files of a streamed world are, and what changed between two bakes of it, so that
// a running game takes a world baked anew without loading it all again (docs/GAMECORE.md "Eine frische Zelle im laufenden Spiel")
//
//   WorldState      per cell a hash of what it shows and stands for (content), of its file and of its levels' file; per texture
//                   the hash of its file; the hash of the pack.  Beside the world as a text (the baker writes it last, after
//                   every file it names); encode, decode
//   WorldChange     between(the pack and state played so far, the new pack and state): which cells are to be read again, which
//                   went; where the old pack's materials and textures are in the new one.  A pack numbers its materials and
//                   textures in the order its cells brought them, so one changed house can number all of them differently: a
//                   cell whose content did not change is not read again, its materials take their new numbers
//                   (cells::Streamer::replace_world, game_render3d's CellScene::replace_world)
//
// A state file: lines "world 1", "cell X Z CONTENT FILE LEVELS", "texture NAME FILE", "pack FILE"; hashes in hex, 64 bits: FNV-1a
// over the file's bytes (stamp), a cell file's the one in its header; LEVELS 0 for a cell without levels.  What a line starts
// with that this version does not know is skipped.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::cellfile::{NONE, Pack, PackMaterial, PackTexture};
use crate::cellgrid::CellId;

/// the hash of a file's bytes as a state names it: FNV-1a, 64 bits
pub fn stamp(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in b {
        h = (h ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// a cell as a state names it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellStamp {
    /// what it is whatever its pack numbers: its geometry, its collision, its levels, its materials with their textures' files
    pub content: u64,
    /// its file (the hash in its header), its levels' file (stamp; 0: none)
    pub file: u64,
    pub levels: u64,
}

/// what the files of a world are (see the module header)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldState {
    pub cells: BTreeMap<CellId, CellStamp>,
    /// by name
    pub textures: BTreeMap<String, u64>,
    pub pack: u64,
}

impl WorldState {
    /// the text of the state file
    pub fn encode(&self) -> String {
        let mut t = String::from("world 1\n");
        for (id, c) in &self.cells {
            t.push_str(&format!("cell {} {} {:016x} {:016x} {:016x}\n", id.x, id.z, c.content, c.file, c.levels));
        }
        for (n, h) in &self.textures {
            t.push_str(&format!("texture {n} {h:016x}\n"));
        }
        t.push_str(&format!("pack {:016x}\n", self.pack));
        t
    }

    /// a state file's text -> the state (never panics).  Err: not a state, another version, a line cut short, no pack (the
    /// file's last line: one read while it was written)
    pub fn decode(t: &str) -> Result<WorldState, String> {
        let mut s = WorldState::default();
        let mut lines = t.lines();
        if lines.next().map(|l| l.trim_end()) != Some("world 1") {
            return Err(String::from("not a world's state (world 1)"));
        }
        let mut pack = None;
        let hex = |w: Option<&str>| w.and_then(|w| u64::from_str_radix(w, 16).ok());
        for l in lines {
            let mut w = l.split_whitespace();
            match w.next() {
                Some("cell") => {
                    let (x, z) = (w.next().and_then(|v| v.parse::<i32>().ok()), w.next().and_then(|v| v.parse::<i32>().ok()));
                    let (c, f, v) = (hex(w.next()), hex(w.next()), hex(w.next()));
                    let (Some(x), Some(z), Some(content), Some(file), Some(levels)) = (x, z, c, f, v) else { return Err(format!("a world's state: {l}")) };
                    s.cells.insert(CellId::new(x, z), CellStamp { content, file, levels });
                }
                Some("texture") => {
                    let (Some(n), Some(h)) = (w.next(), hex(w.next())) else { return Err(format!("a world's state: {l}")) };
                    s.textures.insert(String::from(n), h);
                }
                Some("pack") => pack = Some(hex(w.next()).ok_or_else(|| format!("a world's state: {l}"))?),
                _ => {}
            }
        }
        s.pack = pack.ok_or("a world's state without its pack")?;
        Ok(s)
    }
}

/// what a new bake of a world changed (see the module header)
#[derive(Clone, Debug, PartialEq)]
pub struct WorldChange {
    /// the new pack and state
    pub pack: Pack,
    pub state: WorldState,
    /// cells of both whose content changed, cells only the new pack has, cells only the old one had
    pub changed: Vec<CellId>,
    pub added: Vec<CellId>,
    pub removed: Vec<CellId>,
    /// per material and texture of the old pack its number in the new one (None: it is not there any more)
    pub materials: Vec<Option<u32>>,
    pub textures: Vec<Option<u32>>,
}

impl WorldChange {
    /// from one pack and state to another.  A cell one of the states does not name counts as changed.  Err: cells of another
    /// size (no change of this world: load the new one as a new world)
    pub fn between(old: &Pack, old_state: &WorldState, new: &Pack, new_state: &WorldState) -> Result<WorldChange, String> {
        if old.cell_size != new.cell_size {
            return Err(format!("cells of {} m became cells of {} m", old.cell_size, new.cell_size));
        }
        // a texture is the new pack's of the same file and colour space: the one of its name if that still has the file, else
        // another (a baker that finds a name taken gives the next one, so a name may move on), each once
        let mut taken = alloc::vec![false; new.textures.len()];
        let mut textures: Vec<Option<u32>> = alloc::vec![None; old.textures.len()];
        for by_name in [true, false] {
            for (k, t) in old.textures.iter().enumerate() {
                let Some(h) = old_state.textures.get(&t.name).filter(|_| textures[k].is_none()) else { continue };
                let same = |(j, n): (usize, &PackTexture)| !taken[j] && n.srgb == t.srgb && (!by_name || n.name == t.name) && new_state.textures.get(&n.name) == Some(h);
                if let Some(j) = new.textures.iter().enumerate().position(same) {
                    taken[j] = true;
                    textures[k] = Some(j as u32);
                }
            }
        }
        let materials = old.materials.iter().map(|m| renumbered(m, &textures).and_then(|m| new.materials.iter().position(|n| *n == m)).map(|k| k as u32)).collect();
        let same = |id: CellId| matches!((old_state.cells.get(&id), new_state.cells.get(&id)), (Some(a), Some(b)) if a.content == b.content);
        let changed = new.cells.iter().map(|c| c.id).filter(|&id| old.cell(id).is_some() && !same(id)).collect();
        let added = new.cells.iter().map(|c| c.id).filter(|&id| old.cell(id).is_none()).collect();
        let removed = old.cells.iter().map(|c| c.id).filter(|&id| new.cell(id).is_none()).collect();
        Ok(WorldChange { pack: new.clone(), state: new_state.clone(), changed, added, removed, materials, textures })
    }

    /// whether nothing of it is to be read or numbered anew
    pub fn is_empty(&self) -> bool {
        let same = |v: &[Option<u32>]| v.iter().enumerate().all(|(k, n)| *n == Some(k as u32));
        self.changed.is_empty() && self.added.is_empty() && self.removed.is_empty() && same(&self.materials) && same(&self.textures)
    }
}

/// a material with its textures' numbers mapped (None: one of them has none)
pub fn renumbered(m: &PackMaterial, textures: &[Option<u32>]) -> Option<PackMaterial> {
    let mut m = m.clone();
    for s in [&mut m.base_color_texture, &mut m.metallic_roughness_texture, &mut m.normal_texture, &mut m.occlusion_texture, &mut m.emissive_texture] {
        if s.texture != NONE {
            s.texture = textures.get(s.texture as usize).copied().flatten()?;
        }
    }
    Some(m)
}
