// welt -- the baked world on disk (apps/game2/tools/welt.py makes it; generated, not checked in, docs/GAMECORE.md "Zellen und
// Nachladen"): the town in three worlds of the same parts (foundation round, S35; docs/GAMECORE.md "Nah und fern"), each a
// world.pack with its cells and textures: welt/nah (full detail, pieces of 32 m), welt/fern (the stand-ins, blocks of 128 m),
// welt/koll (the collision, blocks of 128 m); the workshop's furniture, the figure in its rest pose and the car as glTF
// (werkstatt/model.glb, figur/model.glb, auto/model.glb)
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

use game::cellfile::Pack;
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
            let viertel = ["--check", "--test", "--sums", "--bilder", "--bankbilder", "--verkehr-bilder", "--script", "--bench"].iter().any(|f| crate::flag(f));
            if !viertel || matches!(crate::arg("--bench-teil").as_deref(), Some("stadt" | "horizont")) {
                kandidaten.push(format!("{}/game2-stadt", &exe[..k]));
            }
            kandidaten.push(format!("{}/game2-welt", &exe[..k]));
        }
    }
    kandidaten.into_iter().find(|d| plat::file_exists(&format!("{d}/welt/nah/world.pack")) == 1)
}

/// the folder of the training area's models (apps/game2/tools/munster.py bakes them apart from the town's into build/game2-munster and links it):
/// --munster DIR, else game2-munster in the program's folder.  None: there is no training area in the menu
pub fn munster() -> Option<String> {
    let neben = plat::current_exe().and_then(|e| { let e = e.replace(['\\'], "/"); e.rfind('/').map(|k| format!("{}/game2-munster", &e[..k])) });
    crate::arg("--munster").into_iter().chain(neben).find(|d| plat::file_exists(&format!("{d}/munster_boden/model.glb")) == 1)
}

/// (S35) the whole town beside the program, if it is baked and linked there (the tests that must run in all of it)
pub fn stadt() -> Option<String> {
    let exe = plat::current_exe()?.replace(['\\'], "/");
    let d = format!("{}/game2-stadt", &exe[..exe.rfind('/')?]);
    (plat::file_exists(&format!("{d}/welt/nah/world.pack")) == 1).then_some(d)
}

/// (L2) a model's pictures read before they go up (Welt::bilder_vorab)
pub struct Vorab {
    ordner: String,
    bilder: Vec<((usize, bool), Option<render3d::ktx2::Ktx2>)>,
}

impl Vorab {
    /// picture `k` as bild_in gives it (one asked for twice, or not read before, is read now)
    pub fn nimm(&mut self, k: usize, farbe: bool) -> Option<render3d::ktx2::Ktx2> {
        match self.bilder.iter().position(|x| x.0 == (k, farbe)) {
            Some(i) => self.bilder.swap_remove(i).1,
            None => bild_in(&self.ordner, k, farbe),
        }
    }
}

/// the baked world ((before wave 5, S33) clonable: a game that watches it takes a new pack beside the same models)
#[derive(Clone)]
pub struct Welt {
    pub dir: String,
    /// where the models lie (the same folder; a test's world has cells of its own)
    pub modelle: String,
    /// the training area's models, if they are baked (munster())
    pub munster: Option<String>,
    pub nah: Pack,
    pub fern: Pack,
    pub koll: Pack,
    pub werkstatt: Arc<gltf::Document>,
    pub figur: Arc<gltf::Document>,
    pub auto: Arc<gltf::Document>,
}

/// a model of the bake; `bilder`: its pictures decoded (until S35 always: half a gigabyte of texels for four models)
fn glb(ordner: &str, bilder: bool) -> Result<Arc<gltf::Document>, String> {
    let path = format!("{ordner}/model.glb");
    let b = plat::read_file(&path).ok_or_else(|| format!("{path} fehlt"))?;
    let l = &gltf::Limits::DEFAULT;
    if bilder { gltf::load(&b, &mut |_| None, l) } else { gltf::load_without_images(&b, &mut |_| None, l) }.map(Arc::new).map_err(|e| format!("{path}: {e:?}"))
}

/// the pictures of the model in `ordner` lie beside it as textures for the GPU (welt.py since S35; modeltool --glb-bilder)
fn hat_bilder(ordner: &str) -> bool {
    plat::file_exists(&format!("{ordner}/bilder/liste.txt")) == 1
}

/// (wave 5) the model in `ordner`, None when there is none; (foundation round) without its pictures where they lie beside it as textures
/// for the GPU (bild_in)
pub fn glb_wenn_da(ordner: &str) -> Result<Option<gltf::Document>, String> {
    let path = format!("{ordner}/model.glb");
    if plat::file_exists(&path) != 1 {
        return Ok(None);
    }
    let b = plat::read_file(&path).ok_or_else(|| format!("{path} fehlt"))?;
    let l = &gltf::Limits::DEFAULT;
    if hat_bilder(ordner) { gltf::load_without_images(&b, &mut |_| None, l) } else { gltf::load(&b, &mut |_| None, l) }.map(Some).map_err(|e| format!("{path}: {e:?}"))
}

/// (S35) picture `k` of the model in `ordner` as a texture for the GPU (Welt::bild)
pub fn bild_in(ordner: &str, k: usize, farbe: bool) -> Option<render3d::ktx2::Ktx2> {
    let b = plat::read_file(&bild_datei(ordner, k, farbe))?;
    render3d::ktx2::Ktx2::read(&b).ok()
}

fn bild_name(k: usize, farbe: bool) -> String {
    format!("{k}_{}.ktx2", if farbe { "farbe" } else { "daten" })
}

/// (L2, docs/ENGINE_LEISTUNG.md "Umsetzung L2: Platte, Teil 1") the file of picture `k` of the model in `ordner`: its line in
/// bilder/liste.txt names it in the world's shared folder ("0_farbe.ktx2 ../../texturen/HASH.ktx2", tools/teilen.py), else (a bake
/// from before) it lies beside the list
pub fn bild_datei(ordner: &str, k: usize, farbe: bool) -> String {
    let liste = plat::read_file(&format!("{ordner}/bilder/liste.txt")).unwrap_or_default();
    datei_nach_liste(ordner, &String::from_utf8_lossy(&liste), &bild_name(k, farbe))
}

/// (L3, B1) the files of several pictures of a model, its list read once
pub fn bild_dateien(ordner: &str, welche: &[(usize, bool)]) -> Vec<String> {
    let liste = plat::read_file(&format!("{ordner}/bilder/liste.txt")).unwrap_or_default();
    let liste = String::from_utf8_lossy(&liste);
    welche.iter().map(|&(k, farbe)| datei_nach_liste(ordner, &liste, &bild_name(k, farbe))).collect()
}

/// the file of the entry `name` of a model's list of pictures (bild_datei)
fn datei_nach_liste(ordner: &str, liste: &str, name: &str) -> String {
    for l in liste.lines() {
        if let Some((n, ziel)) = l.trim().split_once(' ') {
            if n == name {
                return neben(&format!("{ordner}/bilder"), ziel.trim());
            }
        }
    }
    format!("{ordner}/bilder/{name}")
}

/// the path `rel` from the folder `dir`, its "../" taken off the folder's end here (not every platform's files know them: the
/// assets of an APK, the browser's)
fn neben(dir: &str, rel: &str) -> String {
    let dir = dir.replace('\\', "/");
    let mut teile: Vec<&str> = dir.split('/').collect();
    for t in rel.split('/') {
        match t {
            "" | "." => {}
            ".." if teile.last().is_some_and(|l| !l.is_empty() && *l != ".." && !l.ends_with(':')) => {
                teile.pop();
            }
            t => teile.push(t),
        }
    }
    teile.join("/")
}

/// (L2) pictures of the model in `ordner` as bild_in gives them, read and unpacked beside each other on threads (their files are
/// packed with Zstandard since L2: unpacked one after the other they would hold the loading up)
pub fn bilder_in(ordner: &str, welche: &[(usize, bool)]) -> Vec<Option<render3d::ktx2::Ktx2>> {
    use core::sync::atomic::{AtomicUsize, Ordering};
    let liste = plat::read_file(&format!("{ordner}/bilder/liste.txt")).unwrap_or_default();
    let liste = String::from_utf8_lossy(&liste);
    let pfade: Vec<String> = welche.iter().map(|&(k, farbe)| datei_nach_liste(ordner, &liste, &bild_name(k, farbe))).collect();
    struct Arbeit {
        pfade: Vec<String>,
        weiter: AtomicUsize,
        fertig: rt::sync::SpinLock<Vec<Option<render3d::ktx2::Ktx2>>>,
    }
    impl Arbeit {
        fn tun(&self) {
            loop {
                let k = self.weiter.fetch_add(1, Ordering::Relaxed);
                let Some(p) = self.pfade.get(k) else { return };
                let b = plat::read_file(p).and_then(|b| render3d::ktx2::Ktx2::read(&b).ok());
                self.fertig.lock()[k] = b;
            }
        }
    }
    let n = pfade.len();
    let a = Arc::new(Arbeit { pfade, weiter: AtomicUsize::new(0), fertig: rt::sync::SpinLock::new((0..n).map(|_| None).collect()) });
    // (the caller's thread works too; at most fifteen more: the workshop's 57 pictures unpack in a tenth of a second on 16)
    let faeden = (plat::cpu_count() as usize).saturating_sub(1).clamp(1, 15).min(n.saturating_sub(1));
    let mut laufend = Vec::new();
    for _ in 0..faeden {
        let b = a.clone();
        if let Some(t) = plat::thread_spawn(1 << 20, alloc::boxed::Box::new(move || b.tun())) {
            laufend.push(t);
        }
    }
    a.tun();
    for t in laufend {
        t.join();
    }
    let mut v = a.fertig.lock();
    core::mem::take(&mut *v)
}

impl Welt {
    pub fn laden(dir: &str) -> Result<Welt, String> {
        let pack = |n: &str| {
            let p = format!("{dir}/welt/{n}/world.pack");
            let b = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt (python apps/game2/tools/welt.py)"))?;
            Pack::decode(&b).map_err(|e| format!("{p}: {e:?}"))
        };
        let (nah, fern, koll) = (pack("nah")?, pack("fern")?, pack("koll")?);
        let modell = |n: &str| {
            let o = format!("{dir}/{n}");
            glb(&o, !hat_bilder(&o))
        };
        Ok(Welt { dir: String::from(dir), modelle: String::from(dir), munster: munster(), nah, fern, koll, werkstatt: modell("werkstatt")?, figur: modell("figur")?, auto: modell("auto")? })
    }

    /// (wave 5) a further model of the game by its name in content/modelle.txt; None: this world was baked without it
    pub fn modell(&self, name: &str) -> Result<Option<Arc<gltf::Document>>, String> {
        self.modell_mit(name, true)
    }

    /// (S35) the same without its pictures where they lie beside it as textures (`bild` gives those): at once, and nothing of them
    /// stays in memory
    pub fn modell_ohne_bilder(&self, name: &str) -> Result<Option<Arc<gltf::Document>>, String> {
        self.modell_mit(name, !hat_bilder(&format!("{}/modelle/{name}", self.modelle)))
    }

    fn modell_mit(&self, name: &str, bilder: bool) -> Result<Option<Arc<gltf::Document>>, String> {
        let o = format!("{}/modelle/{name}", self.modelle);
        if plat::file_exists(&format!("{o}/model.glb")) != 1 {
            return Ok(None);
        }
        glb(&o, bilder).map(Some)
    }

    /// (S35) picture `k` of a model ("werkstatt", "figur", "auto", "modelle/NAME") as a texture for the GPU, as a colour or as data
    /// (normals, roughness): for render3d::gltf::upload_with.  None: not baked so
    pub fn bild(&self, modell: &str, k: usize, farbe: bool) -> Option<render3d::ktx2::Ktx2> {
        bild_in(&format!("{}/{modell}", self.modelle), k, farbe)
    }

    /// (L2) every picture a model's materials take, read and unpacked beside each other on threads: `nimm` gives what `bild` would
    pub fn bilder_vorab(&self, modell: &str, doc: &gltf::Document) -> Vorab {
        let mut welche: Vec<(usize, bool)> = Vec::new();
        for m in &doc.materials {
            for (t, farbe) in [(&m.base_color_texture, true), (&m.emissive_texture, true), (&m.normal_texture, false), (&m.metallic_roughness_texture, false), (&m.occlusion_texture, false)] {
                if let Some(i) = t.as_ref().and_then(|t| doc.textures.get(t.texture)).and_then(|x| x.image).filter(|i| !welche.contains(&(*i, farbe))) {
                    welche.push((i, farbe));
                }
            }
        }
        let ordner = format!("{}/{modell}", self.modelle);
        let gelesen = bilder_in(&ordner, &welche);
        Vorab { ordner, bilder: welche.into_iter().zip(gelesen).collect() }
    }

    /// the folder of one of its worlds for lib/game's Streamer: "nah", "fern", "koll"
    pub fn ordner(&self, welt: &str) -> String {
        format!("{}/welt/{welt}", self.dir)
    }

    /// (S35) the textures the game has on the GPU at most: (texels a side, as a colour, how many) of the stand-ins' pages, the near
    /// pieces' and the models', as their files say (the first bytes of each KTX2: its width at 20); one that cannot be read counts as
    /// nothing.  (The arrays are reserved exactly so large: growing, they double)
    pub fn texturen(&self) -> Vec<(u32, bool, u32)> {
        let mut pfade: Vec<(String, bool)> = Vec::new();
        for (w, p) in [("fern", &self.fern), ("nah", &self.nah)] {
            pfade.extend(p.textures.iter().map(|t| (format!("{}/{}", self.ordner(w), game::cellfile::texture_path(&t.name)), t.srgb)));
        }
        for m in ["werkstatt", "figur", "auto"] {
            let ordner = format!("{}/{m}", self.modelle);
            let liste = plat::read_file(&format!("{ordner}/bilder/liste.txt")).unwrap_or_default();
            let liste = String::from_utf8_lossy(&liste);
            // ((L2) a line names its file in the shared folder after its name: bild_datei)
            for name in liste.lines().filter_map(|l| l.split_whitespace().next()) {
                pfade.push((datei_nach_liste(&ordner, &liste, name), name.ends_with("_farbe.ktx2")));
            }
        }
        let mut n: Vec<(u32, bool, u32)> = Vec::new();
        for (p, farbe) in pfade {
            let mut kopf = [0u8; 24];
            if plat::File::open(&p, plat::FO_READ).and_then(|f| f.read_at(0, &mut kopf)) != Some(24) {
                continue;
            }
            let b = u32::from_le_bytes([kopf[20], kopf[21], kopf[22], kopf[23]]);
            match n.iter_mut().find(|x| x.0 == b && x.1 == farbe) {
                Some(x) => x.2 += 1,
                None if [128, 256, 512, 1024, 2048].contains(&b) => n.push((b, farbe, 1)),
                None => {}
            }
        }
        n
    }

    /// (S35) what a block holds on the ground, [x0, z0, x1, z1]: the content of its near pieces (a courtyard may reach into the next
    /// block); an empty one: its square
    pub fn inhalt(&self, id: game::cells::CellId) -> [f64; 4] {
        let (s, t) = (self.koll.cell_size, self.nah.cell_size);
        let n = (s / t) as i32;
        let mut a = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for c in self.nah.cells.iter().filter(|c| c.id.x.div_euclid(n) == id.x && c.id.z.div_euclid(n) == id.z) {
            let (ox, oz) = (c.id.x as f64 * t, c.id.z as f64 * t);
            let (lo, hi) = c.bounds;
            if lo[0] <= hi[0] && lo[2] <= hi[2] {
                a = [a[0].min(ox + lo[0] as f64), a[1].min(oz + lo[2] as f64), a[2].max(ox + hi[0] as f64), a[3].max(oz + hi[2] as f64)];
            }
        }
        if a[0] <= a[2] { a } else { [id.x as f64 * s, id.z as f64 * s, (id.x + 1) as f64 * s, (id.z + 1) as f64 * s] }
    }

    /// (wave 5) does this world have such a model (one baked before wave 5 has none), and where its file is
    pub fn hat_modell(&self, name: &str) -> bool {
        plat::file_exists(&format!("{}/model.glb", self.modell_ordner(name))) == 1
    }

    pub fn modell_ordner(&self, name: &str) -> String {
        format!("{}/modelle/{name}", self.modelle)
    }

    /// one of the training area's models: whether it is baked, its folder
    pub fn hat_munster(&self, name: &str) -> bool {
        self.munster.is_some() && plat::file_exists(&format!("{}/model.glb", self.munster_ordner(name))) == 1
    }

    pub fn munster_ordner(&self, name: &str) -> String {
        format!("{}/{name}", self.munster.as_deref().unwrap_or(""))
    }

    /// (before wave 5, S22) what the cells hold on the ground, [x0, z0, x1, z1]: every cell's square and its content (a cell
    /// of the whole town holds what it owns, a courtyard may reach into the next square)
    pub fn ausdehnung(&self) -> [f64; 4] {
        let s = self.koll.cell_size;
        let mut a = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for c in &self.koll.cells {
            let (ox, oz) = (c.id.x as f64 * s, c.id.z as f64 * s);
            let i = self.inhalt(c.id);
            a = [a[0].min(ox).min(i[0]), a[1].min(oz).min(i[1]), a[2].max(ox + s).max(i[2]), a[3].max(oz + s).max(i[3])];
        }
        a
    }

    /// (S22) the world is more than the market quarter (welt.py --stadt): one of its cells' squares lies outside the quarter's
    /// bounds (orte.jfs: grenze)
    pub fn ganze_stadt(&self, o: &Orte) -> bool {
        let s = self.koll.cell_size;
        let [x0, z0, x1, z1] = o.grenze;
        self.koll.cells.iter().any(|c| {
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
        let s = self.koll.cell_size;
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
                if self.koll.cell(game::cells::CellId::new(i as i32, k as i32)).is_none() {
                    v.push([i as f64 * s, k as f64 * s, (i + 1) as f64 * s, (k + 1) as f64 * s]);
                }
            }
        }
        v
    }

    /// (S22) the blocks whose collision a game without streaming takes at once (the tests' play, the pictures, the measurement: szene.rs
    /// zellen_laden): those whose content reaches within 8 m of the quarter's bounds, in the pack's order; in the quarter's
    /// world each of its four
    pub fn zellen_im_viertel(&self, o: &Orte) -> Vec<game::cells::CellId> {
        let r = 8.0;
        let [x0, z0, x1, z1] = o.grenze;
        self.koll
            .cells
            .iter()
            .map(|c| c.id)
            .filter(|&id| {
                let [a0, b0, a1, b1] = self.inhalt(id);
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
