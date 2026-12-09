// welt -- the baked world on disk (apps/game2/tools/welt.py makes it; generated, not checked in, docs/GAMECORE.md "Zellen und
// Nachladen"): the market quarter's cells (welt/world.pack, welt/cells, welt/tex), the workshop's furniture, the figure in
// its rest pose and the car as glTF (werkstatt/model.glb, figur/model.glb, auto/model.glb)
//
//   ordner()     where it is: --welt DIR, else game2-welt in the program's folder (welt.py links build/win/game2-welt and
//                build/linux/game2-welt to the bake in build/game2-welt)
//   Welt::laden  the pack and the three documents read and checked
//   Innen        what the game takes from the workshop's model: its triangles in the market (the furniture's collision),
//                the things to use by their parts' names (the bench, the drawer cabinet, the ledger) and the lamps' bulbs

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game::cellfile::Pack;
use game2_core::orte::Orte;
use game2_core::welt::Nutzding;
use physics::Vec3;

/// the folder of the baked world, if there is one with a pack: --welt DIR (a folder of the command line, granted as the
/// user's), else game2-welt in the program's folder (always readable; welt.py links build/<target>/game2-welt to the bake
/// in build/game2-welt)
pub fn ordner() -> Option<String> {
    let mut kandidaten: Vec<String> = Vec::new();
    if let Some(d) = crate::arg("--welt") {
        kandidaten.push(d);
    }
    if let Some(exe) = plat::current_exe() {
        let exe = exe.replace(['\\'], "/");
        if let Some(k) = exe.rfind('/') {
            kandidaten.push(format!("{}/game2-welt", &exe[..k]));
        }
    }
    kandidaten.into_iter().find(|d| plat::file_exists(&format!("{d}/welt/world.pack")) == 1)
}

/// the baked world
pub struct Welt {
    pub dir: String,
    /// the textures' size the bake made (welt.txt: "tex=N", 1024 when it does not say)
    pub tex: u32,
    pub pack: Pack,
    pub werkstatt: gltf::Document,
    pub figur: gltf::Document,
    pub auto: gltf::Document,
}

fn glb(path: &str) -> Result<gltf::Document, String> {
    let b = plat::read_file(path).ok_or_else(|| format!("{path} fehlt"))?;
    gltf::load(&b, &mut |_| None, &gltf::Limits::DEFAULT).map_err(|e| format!("{path}: {e:?}"))
}

impl Welt {
    pub fn laden(dir: &str) -> Result<Welt, String> {
        let p = format!("{dir}/welt/world.pack");
        let b = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?;
        let pack = Pack::decode(&b).map_err(|e| format!("{p}: {e:?}"))?;
        let txt = plat::read_file(&format!("{dir}/welt.txt")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let tex = txt.split_whitespace().find_map(|w| w.trim_end_matches(')').strip_prefix("tex=").and_then(|n| n.parse().ok())).unwrap_or(1024);
        Ok(Welt { dir: String::from(dir), tex, pack, werkstatt: glb(&format!("{dir}/werkstatt/model.glb"))?, figur: glb(&format!("{dir}/figur/model.glb"))?, auto: glb(&format!("{dir}/auto/model.glb"))? })
    }

    /// the cells' folder for lib/game's Streamer
    pub fn zellen(&self) -> String {
        format!("{}/welt", self.dir)
    }
}

/// what the game takes from the workshop's model
pub struct Innen {
    /// every triangle in the market's frame
    pub pos: Vec<[f32; 3]>,
    pub idx: Vec<u32>,
    pub nutz: Vec<Nutzding>,
    /// the lamps' bulbs (market)
    pub lampen: Vec<Vec3>,
}

fn apply(m: &[f64; 16], p: [f32; 3]) -> [f64; 3] {
    let (x, y, z) = (p[0] as f64, p[1] as f64, p[2] as f64);
    [m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13], m[2] * x + m[6] * y + m[10] * z + m[14]]
}

/// a node's box in its document's frame (the house's)
fn kasten(doc: &gltf::Document, node: usize) -> Option<[f64; 6]> {
    let n = &doc.nodes[node];
    let m = doc.meshes.get(n.mesh?)?;
    let mut k = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for pr in &m.primitives {
        for p in &pr.positions {
            let w = apply(&n.world, *p);
            for a in 0..3 {
                k[a] = k[a].min(w[a]);
                k[a + 3] = k[a + 3].max(w[a]);
            }
        }
    }
    (k[0] <= k[3]).then_some(k)
}

impl Innen {
    /// the workshop's document (in the house's frame) put into the market by orte.jfs -> its triangles, things and lamps;
    /// a thing whose part the model lacks: an error naming it
    pub fn aus(doc: &gltf::Document, o: &Orte) -> Result<Innen, String> {
        let w = &o.werkstatt;
        let (mut pos, mut idx) = (Vec::new(), Vec::new());
        for i in doc.instances(None) {
            let Some(pr) = doc.meshes.get(i.mesh).and_then(|m| m.primitives.get(i.primitive)) else { continue };
            let base = pos.len() as u32;
            for p in &pr.positions {
                let h = apply(&i.world, *p);
                let m = w.welt(Vec3::new(h[0], h[1], h[2]));
                pos.push([m.x as f32, m.y as f32, m.z as f32]);
            }
            idx.extend(pr.indices.iter().map(|&k| base + k));
        }
        let finde = |name: &str| doc.nodes.iter().position(|n| n.name == name).and_then(|k| kasten(doc, k)).ok_or_else(|| format!("werkstatt/model.glb: das Teil „{name}“ fehlt"));
        // the bench: its top, and above it up to the head (one works there, the camera looks from above); the drawer
        // cabinet with its fronts; the ledger on the desk, a little above it
        let bank = finde("werkstatt werkbank")?;
        let schrank = finde("werkstatt schubladenschrank")?;
        let fronten = finde("werkstatt schubladen")?;
        let buch = finde("werkstatt kassenbuch")?;
        let nutz = vec![
            Nutzding { aktion: "werkbank", kasten: [bank[0], bank[1], bank[2], bank[3], 2.2, bank[5]], hinweis: "Werkbank benutzen" },
            Nutzding { aktion: "schubladen", kasten: [schrank[0], schrank[1], schrank[2], schrank[3], 2.2, fronten[5].max(schrank[5])], hinweis: "Schubladen durchsuchen" },
            Nutzding { aktion: "kassenbuch", kasten: [buch[0], buch[1], buch[2], buch[3], buch[4] + 0.9, buch[5]], hinweis: "Kassenbuch lesen" },
        ];
        let mut lampen = Vec::new();
        for (k, n) in doc.nodes.iter().enumerate() {
            if n.name.starts_with("werkstatt lampe birne") {
                if let Some(b) = kasten(doc, k) {
                    lampen.push(w.welt(Vec3::new(0.5 * (b[0] + b[3]), 0.5 * (b[1] + b[4]), 0.5 * (b[2] + b[5]))));
                }
            }
        }
        Ok(Innen { pos, idx, nutz, lampen })
    }
}
