// welt -- the baked world on disk (apps/game2/tools/welt.py makes it; generated, not checked in, docs/GAMECORE.md "Zellen und
// Nachladen"): the market quarter's cells (welt/world.pack, welt/cells, welt/tex), the workshop's furniture, the figure in
// its rest pose and the car as glTF (werkstatt/model.glb, figur/model.glb, auto/model.glb)
//
//   ordner()     where it is: --welt DIR, else game2-welt in the program's folder (welt.py links build/win/game2-welt and
//                build/linux/game2-welt to the bake in build/game2-welt)
//   Welt::laden  the pack and the three documents read and checked
//   (before wave 5, S22) a world of the whole town (welt.py --stadt): its extent, where one walks and drives (grenze), the
//                cells around the quarter a game without streaming takes (zellen_im_viertel)
//   Innen        what the game takes from the workshop's model: its triangles in the market (the furniture's collision),
//                the things to use by their parts' names (the bench, the drawer cabinet, the ledger) and the lamps' bulbs

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game::cellfile::{Pack, PackCell};
use game2_core::orte::Orte;
use game2_core::welt::Nutzding;
use physics::Vec3;

/// the folder of the baked world, if there is one with a pack: --welt DIR (a folder of the command line, granted as the
/// user's), else game2-welt in the program's folder (always readable; welt.py links build/<target>/game2-welt to the bake
/// in build/game2-welt).  (Before wave 5, S31) The game in its window takes the whole town first, game2-stadt in the
/// program's folder (welt.py --stadt links it to build/game2-stadt), when it was baked; the tests (--check, --test, --sums,
/// a script's run), the pictures and the measurement keep the quarter unless --welt says otherwise (the town bakes for an
/// hour, the quarter in minutes), but for the measurement's part stadt
pub fn ordner() -> Option<String> {
    let mut kandidaten: Vec<String> = Vec::new();
    if let Some(d) = crate::arg("--welt") {
        kandidaten.push(d);
    }
    if let Some(exe) = plat::current_exe() {
        let exe = exe.replace(['\\'], "/");
        if let Some(k) = exe.rfind('/') {
            let viertel = ["--check", "--test", "--sums", "--bilder", "--verkehr-bilder", "--script", "--bench"].iter().any(|f| crate::flag(f));
            if !viertel || crate::arg("--bench-teil").as_deref() == Some("stadt") {
                kandidaten.push(format!("{}/game2-stadt", &exe[..k]));
            }
            kandidaten.push(format!("{}/game2-welt", &exe[..k]));
        }
    }
    kandidaten.into_iter().find(|d| plat::file_exists(&format!("{d}/welt/world.pack")) == 1)
}

/// the baked world ((before wave 5, S33) clonable: a game that watches it takes a new pack beside the same models)
#[derive(Clone)]
pub struct Welt {
    pub dir: String,
    /// the textures' size the bake made (welt.txt: "tex=N", 1024 when it does not say)
    pub tex: u32,
    pub pack: Pack,
    pub werkstatt: Arc<gltf::Document>,
    pub figur: Arc<gltf::Document>,
    pub auto: Arc<gltf::Document>,
    /// (before wave 5, S31) the cells have levels of detail (welt.py --stadt bakes them: cells/X_Z.lod beside each cell)
    pub stufen: bool,
}

fn glb(path: &str) -> Result<Arc<gltf::Document>, String> {
    let b = plat::read_file(path).ok_or_else(|| format!("{path} fehlt"))?;
    gltf::load(&b, &mut |_| None, &gltf::Limits::DEFAULT).map(Arc::new).map_err(|e| format!("{path}: {e:?}"))
}

/// (wave 5) a model's file, None when there is none
pub fn glb_wenn_da(path: &str) -> Result<Option<gltf::Document>, String> {
    if plat::file_exists(path) != 1 {
        return Ok(None);
    }
    let b = plat::read_file(path).ok_or_else(|| format!("{path} fehlt"))?;
    gltf::load(&b, &mut |_| None, &gltf::Limits::DEFAULT).map(Some).map_err(|e| format!("{path}: {e:?}"))
}

impl Welt {
    pub fn laden(dir: &str) -> Result<Welt, String> {
        let p = format!("{dir}/welt/world.pack");
        let b = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?;
        let pack = Pack::decode(&b).map_err(|e| format!("{p}: {e:?}"))?;
        let txt = plat::read_file(&format!("{dir}/welt.txt")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let tex = txt.split_whitespace().find_map(|w| w.trim_end_matches(')').strip_prefix("tex=").and_then(|n| n.parse().ok())).unwrap_or(1024);
        // ((S31) levels of detail: the first cell's .lod beside it)
        let stufen = pack.cells.first().is_some_and(|c| plat::file_exists(&format!("{dir}/welt/{}", game_render3d::cells::CellLods::path(c.id))) == 1);
        Ok(Welt { dir: String::from(dir), tex, pack, werkstatt: glb(&format!("{dir}/werkstatt/model.glb"))?, figur: glb(&format!("{dir}/figur/model.glb"))?, auto: glb(&format!("{dir}/auto/model.glb"))?, stufen })
    }

    /// (wave 5) a further model of the game by its name in content/modelle.txt; None: this world was baked without it
    #[allow(dead_code)] // (the tram and the traffic read theirs on threads: fuhrpark.rs, Lader)
    pub fn modell(&self, name: &str) -> Result<Option<Arc<gltf::Document>>, String> {
        let p = format!("{}/modelle/{name}/model.glb", self.dir);
        if plat::file_exists(&p) != 1 {
            return Ok(None);
        }
        glb(&p).map(Some)
    }

    /// (wave 5) does this world have such a model (one baked before wave 5 has none), and where its file is
    pub fn hat_modell(&self, name: &str) -> bool {
        plat::file_exists(&self.modell_pfad(name)) == 1
    }

    pub fn modell_pfad(&self, name: &str) -> String {
        format!("{}/modelle/{name}/model.glb", self.dir)
    }

    /// the cells' folder for lib/game's Streamer
    pub fn zellen(&self) -> String {
        format!("{}/welt", self.dir)
    }

    /// (before wave 5, S22) what the cells hold on the ground, [x0, z0, x1, z1]: every cell's square and its content (a cell
    /// of the whole town holds what it owns, a courtyard may reach into the next square)
    pub fn ausdehnung(&self) -> [f64; 4] {
        let s = self.pack.cell_size;
        let mut a = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for c in &self.pack.cells {
            let (ox, oz) = (c.id.x as f64 * s, c.id.z as f64 * s);
            let (lo, hi) = c.bounds;
            a = [a[0].min(ox), a[1].min(oz), a[2].max(ox + s), a[3].max(oz + s)];
            if lo[0] <= hi[0] && lo[2] <= hi[2] {
                a = [a[0].min(ox + lo[0] as f64), a[1].min(oz + lo[2] as f64), a[2].max(ox + hi[0] as f64), a[3].max(oz + hi[2] as f64)];
            }
        }
        a
    }

    /// (S22) the world is more than the market quarter (welt.py --stadt): one of its cells' squares lies outside the quarter's
    /// bounds (orte.jfs: grenze)
    pub fn ganze_stadt(&self, o: &Orte) -> bool {
        let s = self.pack.cell_size;
        let [x0, z0, x1, z1] = o.grenze;
        self.pack.cells.iter().any(|c| {
            let (ox, oz) = (c.id.x as f64 * s, c.id.z as f64 * s);
            ox >= x1 || oz >= z1 || ox + s <= x0 || oz + s <= z0
        })
    }

    /// (S22) where one walks and drives: in the quarter's world its bounds (orte.jfs: grenze), in the whole town what the cells
    /// hold
    pub fn grenze(&self, o: &Orte) -> [f64; 4] {
        if self.ganze_stadt(o) { self.ausdehnung() } else { o.grenze }
    }

    /// (S22) the squares inside the world's extent that have no cell (between the town and its hamlet, around its edge):
    /// [x0, z0, x1, z1] each.  The window puts a floor under them at the height of the ground plate (szene.rs: 30 cm under
    /// the pavement), so a figure that walks off the town stands on what it sees there
    pub fn luecken(&self) -> Vec<[f64; 4]> {
        let s = self.pack.cell_size;
        let a = self.ausdehnung();
        // (the cells that touch the extent: floor of its lower ends, ceiling of its upper ones)
        let unten = |x: f64| {
            let q = (x / s) as i64;
            if (q as f64) * s > x { q - 1 } else { q }
        };
        let (i0, k0, i1, k1) = (unten(a[0]), unten(a[1]), -unten(-a[2]), -unten(-a[3]));
        let mut v = Vec::new();
        for k in k0..k1 {
            for i in i0..i1 {
                if self.pack.cell(game::cells::CellId::new(i as i32, k as i32)).is_none() {
                    v.push([i as f64 * s, k as f64 * s, (i + 1) as f64 * s, (k + 1) as f64 * s]);
                }
            }
        }
        v
    }

    /// (S22) the cells a game without streaming takes at once (the tests' play, the pictures, the measurement: szene.rs
    /// zellen_laden): those whose content reaches within 8 m of the quarter's bounds, in the pack's order; in the quarter's
    /// world each of its four
    pub fn zellen_im_viertel(&self, o: &Orte) -> Vec<&PackCell> {
        let s = self.pack.cell_size;
        let r = 8.0;
        let [x0, z0, x1, z1] = o.grenze;
        self.pack
            .cells
            .iter()
            .filter(|c| {
                let (ox, oz) = (c.id.x as f64 * s, c.id.z as f64 * s);
                let (lo, hi) = c.bounds;
                // (an empty cell: its square)
                let (a0, b0, a1, b1) = if lo[0] <= hi[0] && lo[2] <= hi[2] { (ox + lo[0] as f64, oz + lo[2] as f64, ox + hi[0] as f64, oz + hi[2] as f64) } else { (ox, oz, ox + s, oz + s) };
                a0 < x1 + r && a1 > x0 - r && b0 < z1 + r && b1 > z0 - r
            })
            .collect()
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
