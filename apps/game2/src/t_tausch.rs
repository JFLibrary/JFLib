// t_tausch -- (before wave 5, S33) game2 --test tausch: a freshly baked cell in the running game (src/frisch.rs, Szene::beobachten,
// nachsehen; the engine's own checks: gametest swap, render3dtest cellswap)
//
// The world is the baked quarter's in mem:// (foundation round, S35: near pieces, an eighth of what they draw, the stand-ins, the
// collision of the block with the shop door, a plate for the others), their textures replaced by small plain ones, so a bake of it
// takes a moment: written as modeltool and welt.py write a world, the state (stand.txt) last, the near world's materials and
// textures numbered from another one on each time.  The game runs as in the window (App2's way of the streamers' events into the
// collision):
//
//   the figure stands before the workshop and the uncle's car beside it, both on the door's block, when that block is baked anew
//   with a post more on the square: no tick without ground, the figure and the car within a millimetre of where they were; the
//   post is in the collision afterwards; the shop door's leaves are not (the way through the open door is free), on the GPU they
//   are found again and turn with the door; its stand-in stays out of the picture where the near pieces are
//   only other numbers: nothing is swapped, nothing seen
//   a broken file of the collision: the old one stays and a line says so; once the file is right it is swapped
//   a state whose pack is not the one on the disk, one that names another bake's state of one of the three worlds (a bake in the
//   middle): nothing is taken
//   ten bakes: textures, materials, meshes and instances on the GPU, the bodies of the simulation as before
//   a new device in the middle of a swap: the cells come in with the new data
//   on threads as in the window: no tick without ground; the figure far away and back: the collision never went; a game that begins
//   with the blocks that are in has them at once
//
// game2 --welt WELT --tausch-bilder DIR [--res WxH] [--von X,Y,Z --nach X,Y,Z] [--warten S]: the same with a real world and a real
// bake, offscreen: the figure beside the workshop's door, the cells loaded on threads as in the window; a picture, then it waits
// (S seconds, 600) for a new bake of WELT (welt.py --out WELT in another console), takes it over and takes the picture again:
// DIR/vorher.png and nachher.png, what the swap took, what the GPU holds before and after.  Exit code 1: no swap, or the figure
// lost the ground
//
// Without a GPU the parts on it are left out (said as a note).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::cellfile::{cell_path, texture_path, CellCodec, CellCollider, CellData, CellInstance, CellMesh, CellHeader, ColliderShape, CompactOptions, Pack, PackCell, NONE};
use game::cells::CellId;
use game::worldstate::{stamp, CellStamp, WorldState};
use game2_core::inhalt::Inhalt;
use game2_core::orte::Orte;
use game2_core::spiel::{Eingabe, Spiel};
use game2_core::welt::{self, Zellkoerper, EBENE_WELT};
use gpu::Device;
use physics::{Filter, Vec3};
use render3d::ktx2::Ktx2;
use render3d::{TexelFormat, TextureData};

use crate::app::ereignisse;
use crate::szene::Szene;
use crate::welt::Welt;
use crate::Ctx;

const DIR: &str = "mem://game2/tausch";

/// one of the three worlds that is baked: its cells with the quarter's numbers, its pack, what its textures' files are (written once)
struct Ofen {
    pack: Pack,
    zellen: BTreeMap<CellId, CellData>,
    texturen: Vec<u64>,
}

/// the world that is baked: near, far, collision
struct Backofen {
    nah: Ofen,
    fern: Ofen,
    koll: Ofen,
}

/// only the instances `bleibt` names and their meshes (the world small enough to bake it twenty times in a test)
fn kuerzen(d: &mut CellData, bleibt: impl Fn(usize, &CellInstance, &CellMesh) -> bool) {
    let alle = core::mem::take(&mut d.instances);
    let mut neu: Vec<Option<u32>> = alloc::vec![None; d.meshes.len()];
    let mut meshes = Vec::new();
    for (k, i) in alle.into_iter().enumerate() {
        let m = i.mesh as usize;
        if !bleibt(k, &i, &d.meshes[m]) {
            continue;
        }
        let n = *neu[m].get_or_insert_with(|| {
            meshes.push(d.meshes[m].clone());
            meshes.len() as u32 - 1
        });
        d.instances.push(CellInstance { mesh: n, ..i });
    }
    d.meshes = meshes;
}

impl Ofen {
    /// from the baked world `welt`, each cell through `kurz`
    fn aus(w: &Welt, welt: &str, pack: &Pack, kurz: &dyn Fn(CellId, &mut CellData)) -> Result<Ofen, String> {
        let mut zellen = BTreeMap::new();
        for c in &pack.cells {
            let p = format!("{}/{}", w.ordner(welt), cell_path(c.id));
            let b = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?;
            let mut d = CellData::decode(&b).map_err(|e| format!("{p}: {e}"))?;
            kurz(c.id, &mut d);
            zellen.insert(c.id, d);
        }
        let mut texturen = Vec::new();
        for (k, t) in pack.textures.iter().enumerate() {
            let grau = (k * 37 % 200) as u8;
            let px: Vec<u8> = (0..16 * 16).flat_map(|_| [grau, 255 - grau, 120, 255]).collect();
            let levels = render3d::mip_chain(&TextureData { width: 16, height: 16, rgba: &px, srgb: t.srgb, nearest: false });
            // (resampled to 128, the smallest a renderer takes)
            let b = Ktx2 { format: TexelFormat::Rgba8, srgb: t.srgb, size: 128, levels }.write().ok_or("eine KTX2 von 128 Texeln")?;
            plat::write_file(&format!("{DIR}/welt/{welt}/{}", texture_path(&t.name)), &b);
            // (textures of the same shade are the same file: told apart by their names, which stay)
            texturen.push(stamp(&b));
        }
        Ok(Ofen { pack: pack.clone(), zellen, texturen })
    }

    /// the world's files, its materials and textures numbered from `dreh` on; `kaputt`: that cell's file is cut in half; its state
    /// last -> the pack and the state
    fn backen(&self, welt: &str, dreh: usize, kaputt: Option<CellId>) -> (Pack, WorldState) {
        let (nt, nm) = (self.pack.textures.len(), self.pack.materials.len());
        // (the collision has neither)
        let dreh = if nt == 0 || nm == 0 { 0 } else { dreh };
        let mut pack = Pack::new(self.pack.cell_size);
        let mut stand = WorldState::default();
        for k in 0..nt {
            let alt = (k + nt - dreh % nt) % nt;
            let t = &self.pack.textures[alt];
            stand.textures.insert(t.name.clone(), self.texturen[alt]);
            pack.textures.push(t.clone());
        }
        for k in 0..nm {
            let mut m = self.pack.materials[(k + nm - dreh % nm) % nm].clone();
            for s in [&mut m.base_color_texture, &mut m.metallic_roughness_texture, &mut m.normal_texture, &mut m.occlusion_texture, &mut m.emissive_texture] {
                if s.texture != NONE {
                    s.texture = ((s.texture as usize + dreh) % nt) as u32;
                }
            }
            pack.materials.push(m);
        }
        for (id, d) in &self.zellen {
            let mut d2 = d.clone();
            for i in &mut d2.instances {
                i.material = ((i.material as usize + dreh) % nm) as u32;
            }
            let b = d2.encode_compact(&CompactOptions { codec: CellCodec::Lz4, ..CompactOptions::default() });
            pack.cells.push(PackCell { id: *id, bytes: b.len() as u64, counts: d2.counts(), bounds: d2.bounds() });
            stand.cells.insert(*id, CellStamp { content: stamp(format!("{} {}", d.instances.len(), d.colliders.len()).as_bytes()), file: CellHeader::read(&b).map_or(0, |h| h.hash), levels: 0 });
            let b = if kaputt == Some(*id) { &b[..b.len() / 2] } else { &b[..] };
            plat::write_file(&format!("{DIR}/welt/{welt}/{}", cell_path(*id)), b);
        }
        let b = pack.encode();
        stand.pack = stamp(&b);
        plat::write_file(&format!("{DIR}/welt/{welt}/world.pack"), &b);
        plat::write_file(&format!("{DIR}/stand_{welt}.txt"), stand.encode().as_bytes());
        (pack, stand)
    }
}

/// stand.txt of the three states that lie beside it
fn stand_schreiben() {
    let mut t = String::from("welten 1\n");
    for n in crate::frisch::WELTEN {
        let b = plat::read_file(&format!("{DIR}/stand_{n}.txt")).unwrap_or_default();
        t.push_str(&format!("{n} {}\n", crypto::sha2::sha256(&b).iter().map(|x| format!("{x:02x}")).collect::<String>()));
    }
    plat::write_file(&format!("{DIR}/{}", crate::frisch::STAND), t.as_bytes());
}

impl Backofen {
    fn aus(w: &Welt, tuer: Vec3) -> Result<Backofen, String> {
        let nah = game::cells::Grid::new(w.nah.cell_size).ok_or("die Größe der Stücke")?;
        let gross = game::cells::Grid::new(w.koll.cell_size).ok_or("die Größe der Blöcke")?;
        // (of what is drawn the parts by the shop door and every eighth other)
        let kurz = |id: CellId, d: &mut CellData| {
            let o = nah.origin(id);
            kuerzen(d, |k, i, m| {
                let beim = m.positions.first().is_some_and(|p| {
                    let v = Vec3::new(p[0] as f64 * i.scale[0] as f64, p[1] as f64 * i.scale[1] as f64, p[2] as f64 * i.scale[2] as f64);
                    let q = physics::Quat::new(i.rot[0] as f64, i.rot[1] as f64, i.rot[2] as f64, i.rot[3] as f64);
                    (o + Vec3::new(i.pos[0], i.pos[1], i.pos[2]) + q.rotate(v) - tuer).length() < 4.0
                });
                beim || k % 8 == 0
            });
        };
        // (nothing of the test stands on the other blocks: a plate)
        let platte = |id: CellId, d: &mut CellData| {
            if id != gross.cell_of(tuer) {
                let h = 0.5 * gross.size();
                d.colliders = alloc::vec![CellCollider { pos: [h, -0.5, h], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: ColliderShape::Box { half: [h, 0.5, h] } }];
            }
        };
        Ok(Backofen { nah: Ofen::aus(w, "nah", &w.nah, &kurz)?, fern: Ofen::aus(w, "fern", &w.fern, &|_, _| {})?, koll: Ofen::aus(w, "koll", &w.koll, &platte)? })
    }

    /// all three, the near one numbered from `dreh` on; `kaputt`: that block's collision is cut in half; stand.txt last -> the packs
    fn backen(&self, dreh: usize, kaputt: Option<CellId>) -> [Pack; 3] {
        let p = [self.nah.backen("nah", dreh, None).0, self.fern.backen("fern", 0, None).0, self.koll.backen("koll", 0, kaputt).0];
        stand_schreiben();
        p
    }
}

/// the game as the window runs it, offscreen
struct Lauf {
    s: Spiel,
    sz: Szene,
    zk: Zellkoerper,
    gpu: Option<(Device, crate::bilder::Off)>,
    zeilen: Vec<String>,
    /// a fixed camera instead of the figure's
    blick: Option<game::View>,
}

impl Lauf {
    fn neu(welt: &Arc<Welt>, gpu: Option<(u32, u32)>, blick: Option<game::View>, laden: Option<game::Loading>) -> Result<Lauf, String> {
        let orte = Arc::new(Orte::eingebaut()?);
        let innen = crate::welt::Innen::aus(&welt.werkstatt, &orte)?;
        let mut s = Spiel::neu(orte.clone(), Arc::new(Inhalt::eingebaut()?), &innen.nutz);
        welt::statisch(&mut s.sim, &innen.pos, &innen.idx).ok_or("die Möbel der Werkstatt")?;
        welt::grenzen(&mut s.sim, &orte);
        // (beside the door's steps, looking at the market: on the door's cell, as the car is)
        let p = orte.werkstatt.welt(Vec3::new(2.0, 0.0, 1.2));
        s.figur = physics::CharacterState::new(p + Vec3::new(0.0, 0.02, 0.0));
        s.kamera_setzen();
        let mut sz = Szene::mit_laden(Some(welt.clone()), orte, None, laden.unwrap_or_else(crate::szene::laden))?;
        sz.beobachten()?;
        let mut l = Lauf { s, sz, zk: Zellkoerper::neu(), gpu: None, zeilen: Vec::new(), blick };
        if let Some((w, h)) = gpu {
            let dev = crate::bilder::device()?;
            l.anhaengen(&dev)?;
            let off = crate::bilder::Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
            l.gpu = Some((dev, off));
        }
        let t0 = plat::time_us();
        while plat::time_us() - t0 < 120_000_000 {
            l.streamen();
            l.bild()?;
            if l.ruhig() {
                break;
            }
        }
        Ok(l)
    }

    fn anhaengen(&mut self, dev: &Device) -> Result<(), String> {
        self.sz.attach_to(dev).map_err(|e| format!("{e}: {}", self.sz.fehler.clone().unwrap_or_default()))
    }

    /// the streamer's events into the game's collision, as the window does
    fn streamen(&mut self) {
        let ev = self.sz.streamen(self.s.fokus());
        ereignisse(&ev, &self.sz, &mut self.zk, &mut self.s.sim);
        self.zeilen.extend(self.sz.zeilen());
    }

    fn bild(&mut self) -> Result<(), String> {
        let m = crate::szene::Moment::von(&self.s);
        self.sz.bild.setzen(&self.s, &m, &m, 1.0, Default::default(), &[]);
        if let Some(v) = self.blick {
            self.sz.bild.ansicht = v;
        }
        if let Some((dev, off)) = self.gpu.as_mut() {
            off.frame(dev, &mut self.sz, false).map_err(|e| format!("{e}: {}", self.sz.fehler.clone().unwrap_or_default()))?;
        }
        Ok(())
    }

    /// a frame of the window: a look at the disk when `schau`, the cells, a tick, the picture
    fn frame(&mut self, schau: bool) -> Result<(), String> {
        if schau {
            self.sz.nachsehen();
        }
        self.streamen();
        self.s.tick(&Eingabe::default());
        self.bild()
    }

    fn ruhig(&self) -> bool {
        let Some(st) = self.sz.strom.as_ref() else { return true };
        let still = [&st.nah, &st.fern, &st.koll].iter().all(|s| {
            let x = s.stats();
            x.live > 0 && x.loading == 0 && x.ready == 0 && !s.live().iter().any(|&id| s.is_swapping(id))
        });
        still && self.sz.bereit() && (self.gpu.is_none() || self.sz.alles_da(self.s.fokus()))
    }

    /// textures, materials, meshes on the GPU, instances of the scene, bodies of the simulation
    fn gehalten(&self) -> [usize; 5] {
        let (t, m, n) = self.sz.gehalten();
        [t, m, n, self.sz.instanzen() as usize, self.s.sim.world().bodies().count()]
    }
}

pub fn run(c: &mut Ctx) {
    let Some(dir) = crate::welt::ordner() else {
        c.skip("keine gebackene Welt (python apps/game2/tools/welt.py)");
        return;
    };
    if let Err(e) = tausch(c, &dir) {
        c.check(false, || e);
    }
}

fn tausch(c: &mut Ctx, dir: &str) -> Result<(), String> {
    let echt = Welt::laden(dir)?;
    if echt.koll.cells.len() > 8 {
        c.skip("nur im Marktviertel (--welt ist hier die ganze Stadt)");
        return Ok(());
    }
    let orte = Orte::eingebaut()?;
    let (lo, hi) = orte.werkstatt.kasten_welt(&orte.werkstatt.tuer.kasten);
    let mut ofen = Backofen::aus(&echt, (lo + hi) * 0.5)?;
    let [nah, fern, koll] = ofen.backen(0, None);
    let welt = Arc::new(Welt { dir: String::from(DIR), nah, fern, koll, ..echt });
    // the door's block: the figure and the car stand on it as well; the near piece of the door
    let groesse = welt.koll.cell_size;
    let gitter = game::cells::Grid::new(groesse).ok_or("die Größe der Zellen")?;
    let tuer = gitter.cell_of((lo + hi) * 0.5);
    let stueck = game::cells::Grid::new(welt.nah.cell_size).map(|g| g.cell_of((lo + hi) * 0.5)).ok_or("die Größe der Stücke")?;
    let mut l = match Lauf::neu(&welt, Some((320, 180)), None, None) {
        Ok(l) => l,
        Err(e) if e.contains("GPU") || e.contains("adapter") || e.contains("Vulkan") => {
            c.note(&format!("ohne GPU, nur das Spiel: {e}"));
            Lauf::neu(&welt, None, None, None)?
        }
        Err(e) => return Err(e),
    };
    let mit_gpu = l.gpu.is_some();
    c.check(l.ruhig() && gitter.cell_of(l.s.ort()) == tuer && gitter.cell_of(l.s.auto_lage().pos) == tuer, || format!("die Figur bei {:?}, der Wagen bei {:?}: nicht auf dem Block der Tür {tuer:?}", l.s.ort(), l.s.auto_lage().pos));
    for _ in 0..120 {
        l.frame(false)?;
    }
    let (figur, wagen, gehalten, teile) = (l.s.ort(), l.s.auto_lage().pos, l.gehalten(), l.sz.stats.tuer_teile);
    c.check(l.s.figur.grounded && (!mit_gpu || teile >= 5), || format!("vor dem Tausch: am Boden {}, {teile} Teile der Tür", l.s.figur.grounded));
    c.check(!l.sz.nachsehen() && l.sz.zeilen().is_empty(), || String::from("dieselbe Welt gilt als neu gebacken"));

    // ---- only other numbers
    ofen.backen(7, None);
    c.check(l.sz.nachsehen(), || String::from("die neue Nummerierung wurde nicht bemerkt"));
    for _ in 0..20 {
        l.frame(false)?;
    }
    c.check(l.gehalten() == gehalten && !l.zeilen.iter().any(|z| z.contains("getauscht")), || format!("nur andere Nummern: {gehalten:?} wurde {:?}; {:?}", l.gehalten(), l.zeilen));

    // ---- a post more on the square, on the door's cell: the figure and the car stay where they are
    let pfosten = orte.werkstatt.welt(Vec3::new(4.0, 0.0, 9.0));
    let frei = |l: &Lauf, von: Vec3, nach: Vec3| {
        let d = nach - von;
        l.s.sim.world().ray_cast(von, d.normalize_or_zero(), d.length(), &Filter::mask(EBENE_WELT)).is_none()
    };
    let quer = (pfosten + Vec3::new(-1.5, 0.6, 0.0), pfosten + Vec3::new(1.5, 0.6, 0.0));
    c.check(frei(&l, quer.0, quer.1), || format!("der Platz des Pfostens bei {pfosten:?} ist nicht frei"));
    let o = gitter.origin(tuer);
    let dazu = CellCollider { pos: [pfosten.x - o.x, 0.5, pfosten.z - o.z], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: ColliderShape::Box { half: [0.15, 0.8, 0.15] } };
    ofen.koll.zellen.get_mut(&tuer).ok_or("der Block der Tür")?.colliders.push(dazu.clone());
    // (and an instance less, the last that is not the door's: something to see)
    let z = ofen.nah.zellen.get_mut(&stueck).ok_or("das Stück der Tür")?;
    let weg = z.instances.len();
    z.instances.truncate(weg - 1);
    ofen.backen(11, None);
    let (mut am_boden, mut figur_weit, mut wagen_weit, mut getauscht) = (true, 0.0f64, 0.0f64, None);
    for k in 0..240 {
        l.frame(k % 30 == 5)?;
        am_boden &= l.s.figur.grounded;
        figur_weit = figur_weit.max((l.s.ort() - figur).length());
        wagen_weit = wagen_weit.max((l.s.auto_lage().pos - wagen).length());
        if getauscht.is_none() && l.zeilen.iter().any(|z| z.contains(&format!("Kollision {},{}: frisch gebacken", tuer.x, tuer.z))) {
            getauscht = Some(k);
        }
    }
    c.check(getauscht.is_some() && l.ruhig(), || format!("die Zelle der Tür wurde nicht getauscht: {:?}", l.zeilen));
    c.check(am_boden && figur_weit < 0.001, || format!("die Figur beim Tausch: am Boden {am_boden}, bis {:.2} mm von ihrem Platz", figur_weit * 1000.0));
    c.check(wagen_weit < 0.001, || format!("der Wagen beim Tausch bis {:.2} mm von seinem Platz", wagen_weit * 1000.0));
    c.check(!frei(&l, quer.0, quer.1), || String::from("der neue Pfosten ist nicht in der Kollision"));
    c.note(&format!("getauscht im Bild {}: die Figur bis {:.3} mm, der Wagen bis {:.3} mm von ihrem Platz", getauscht.unwrap_or(0), figur_weit * 1000.0, wagen_weit * 1000.0));
    // the door: its leaves are the game's, not the cell's: the way through the opening is free of the world
    let (aussen, drin) = (orte.werkstatt.welt(Vec3::new(4.15, 1.3, 1.0)), orte.werkstatt.welt(Vec3::new(4.15, 1.3, -1.5)));
    c.check(frei(&l, aussen, drin), || String::from("nach dem Tausch steht die geschlossene Tür in der Kollision der Zelle"));
    if mit_gpu {
        c.check(l.sz.stats.tuer_teile == teile, || format!("{} Teile der Türflügel nach dem Tausch, {teile} davor", l.sz.stats.tuer_teile));
    }
    let nach = l.gehalten();
    // (the instance that went may have been the only one of its material)
    let gleich = !mit_gpu || (0..3).all(|k| nach[k] <= gehalten[k] && nach[k] + 5 >= gehalten[k]) && nach[3] + 1 == gehalten[3];
    c.check(gleich && nach[4] == gehalten[4] + 1, || format!("nach dem Tausch {nach:?} (Texturen, Materialien, Meshes, Instanzen, Körper), davor {gehalten:?}"));

    // ---- a broken file: the old cell stays, a line says so; then the right one
    ofen.koll.zellen.get_mut(&tuer).ok_or("der Block der Tür")?.colliders.pop();
    ofen.backen(12, Some(tuer));
    l.zeilen.clear();
    for k in 0..30 {
        l.frame(k == 0)?;
    }
    c.check(l.zeilen.iter().any(|z| z.contains("die alte bleibt")) && !frei(&l, quer.0, quer.1) && l.gehalten() == nach, || format!("eine kaputte Datei: {:?}, {:?}", l.zeilen, l.gehalten()));
    ofen.backen(12, None);
    for _ in 0..2 * crate::szene::WIEDERHOLEN {
        l.frame(false)?;
    }
    c.check(frei(&l, quer.0, quer.1) && l.ruhig(), || format!("die Datei ist wieder ganz, die Zelle wurde nicht getauscht: {:?}", l.zeilen));

    // ---- a bake in the middle: its state names another pack than the one on the disk
    let p = format!("{DIR}/stand_fern.txt");
    let ganz = plat::read_file(&p).ok_or("stand_fern.txt")?;
    let mut st = WorldState::decode(&String::from_utf8_lossy(&ganz))?;
    st.pack ^= 1;
    plat::write_file(&p, st.encode().as_bytes());
    l.zeilen.clear();
    // (stand.txt still names the old one: another bake's state; then the new one, whose pack is not there)
    c.check(!l.sz.nachsehen() && l.sz.zeilen().is_empty(), || String::from("eine Welt mit dem Stand einer anderen wurde genommen"));
    stand_schreiben();
    c.check(!l.sz.nachsehen() && l.sz.zeilen().is_empty(), || String::from("eine halb geschriebene Welt wurde genommen"));
    plat::write_file(&p, &ganz);
    stand_schreiben();
    c.check(!l.sz.nachsehen(), || String::from("die Welt von eben gilt als neu"));

    // ---- ten bakes: the cell of the door with and without the post, the numbers turned each time
    let vorher = l.gehalten();
    for k in 0..10usize {
        let z = ofen.koll.zellen.get_mut(&tuer).ok_or("der Block der Tür")?;
        if k % 2 == 0 {
            z.colliders.push(dazu.clone());
        } else {
            z.colliders.pop();
        }
        ofen.backen(20 + 3 * k, None);
        for n in 0..60 {
            l.frame(n == 0)?;
            if n > 2 && l.ruhig() {
                break;
            }
        }
        c.check(l.ruhig() && frei(&l, quer.0, quer.1) == (k % 2 == 1), || format!("der {}. Tausch kam nicht an: {:?}", k + 1, l.zeilen.last()));
    }
    c.check(l.gehalten() == vorher, || format!("nach zehn Bäckereien {:?} (Texturen, Materialien, Meshes, Instanzen, Körper), davor {vorher:?}", l.gehalten()));
    c.check((l.s.ort() - figur).length() < 0.002 && (l.s.auto_lage().pos - wagen).length() < 0.002, || String::from("die Figur oder der Wagen ist dabei gewandert"));

    // ---- a new device in the middle of a swap (the window's GpuContent is attached anew)
    if mit_gpu {
        let z = ofen.nah.zellen.get_mut(&stueck).ok_or("das Stück der Tür")?;
        let mehr = *z.instances.last().ok_or("eine Zelle ohne Instanzen")?;
        z.instances.push(mehr);
        ofen.backen(3, None);
        l.frame(true)?;
        let dev = crate::bilder::device()?;
        l.gpu = None;
        l.anhaengen(&dev)?;
        let off = crate::bilder::Off::new(&dev, 320, 180).map_err(|e| format!("{e}"))?;
        l.gpu = Some((dev, off));
        for _ in 0..200 {
            l.frame(false)?;
            if l.ruhig() {
                break;
            }
        }
        let h = l.gehalten();
        c.check(l.ruhig() && h[3] == vorher[3] + 1 && h[2] == vorher[2] && l.sz.stats.tuer_teile == teile, || format!("ein neues Gerät mitten im Tausch: {h:?}, davor {vorher:?}, {} Teile der Tür", l.sz.stats.tuer_teile));
    }

    // ---- on threads, as in the window (no GPU: what counts is the collision)
    ofen.koll.zellen.get_mut(&tuer).ok_or("der Block der Tür")?.colliders.retain(|c| !matches!(c.shape, ColliderShape::Box { .. }));
    let [nah, fern, koll] = ofen.backen(0, None);
    let welt = Arc::new(Welt { nah, fern, koll, ..(*welt).clone() });
    let mut l = Lauf::neu(&welt, None, None, Some(game::Loading::Background))?;
    c.check(l.ruhig() && frei(&l, quer.0, quer.1) && frei(&l, aussen, drin), || String::from("auf Threads geladen: der Platz oder die Tür ist nicht frei"));
    ofen.koll.zellen.get_mut(&tuer).ok_or("der Block der Tür")?.colliders.push(dazu);
    ofen.backen(4, None);
    for _ in 0..60 {
        l.frame(false)?;
    }
    let (platz, mut am_boden) = (l.s.ort(), true);
    let t0 = plat::time_us();
    let mut k = 0;
    while plat::time_us() - t0 < 30_000_000 && frei(&l, quer.0, quer.1) {
        l.frame(k == 0)?;
        am_boden &= l.s.figur.grounded;
        k += 1;
        plat::sleep_ms(2);
    }
    c.check(!frei(&l, quer.0, quer.1) && frei(&l, aussen, drin), || format!("auf Threads: der Tausch kam nicht an: {:?}", l.zeilen));
    c.check(am_boden && (l.s.ort() - platz).length() < 0.001, || format!("auf Threads: am Boden {am_boden}, {:.2} mm gewandert", (l.s.ort() - platz).length() * 1000.0));
    // ---- far away, and back: the collision stays
    let koerper = l.s.sim.world().bodies().count();
    for p in [l.s.ort() + Vec3::new(5_000.0, 0.0, 0.0), l.s.ort()] {
        for _ in 0..3 {
            let ev = l.sz.streamen(p);
            ereignisse(&ev, &l.sz, &mut l.zk, &mut l.s.sim);
        }
        c.check(l.zk.zellen().len() == 4 && l.sz.bereit() && l.s.sim.world().bodies().count() == koerper, || format!("weit weg oder zurück: {:?} in der Kollision", l.zk.zellen()));
    }
    // (a game that begins with the blocks that are in has them at once)
    l.zk = Zellkoerper::neu();
    crate::app::beginnen(&l.sz, &mut l.zk, &mut l.s.sim);
    c.check(l.zk.hat(tuer) && l.sz.bereit(), || String::from("ein neues Spiel bekam die Kollision der Tür nicht"));
    c.note(&format!("auf Threads: {k} Bilder vom Blick auf die Platte bis zum Tausch"));
    Ok(())
}

fn punkt(name: &str) -> Option<Vec3> {
    let v: Vec<f64> = crate::arg(name)?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == 3).then(|| Vec3::new(v[0], v[1], v[2]))
}

/// --tausch-bilder DIR (see the module header)
pub fn bilder(dir: &str) -> i32 {
    match tausch_bilder(dir.trim_end_matches(['/', '\\'])) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(e) => {
            crate::out(&format!("game2 --tausch-bilder: {e}\n"));
            1
        }
    }
}

fn tausch_bilder(dir: &str) -> Result<bool, String> {
    let ordner = crate::welt::ordner().ok_or("keine gebackene Welt (--welt DIR)")?;
    let welt = Arc::new(Welt::laden(&ordner)?);
    let (w, h) = crate::bilder::aufloesung();
    let blick = punkt("--von").zip(punkt("--nach")).map(|(a, b)| crate::bilder::ansicht(a, b));
    let mut l = Lauf::neu(&welt, Some((w, h)), blick, None)?;
    if !l.ruhig() {
        return Err(String::from("die Zellen kamen nicht in zwei Minuten"));
    }
    let schuss = |l: &mut Lauf, name: &str| -> Result<bool, String> {
        // (the exposure settles)
        for _ in 0..40 {
            l.frame(false)?;
        }
        let (dev, off) = l.gpu.as_mut().ok_or("keine GPU")?;
        let img = off.frame(dev, &mut l.sz, true).map_err(|e| format!("{e}"))?.ok_or("kein Bild")?;
        Ok(crate::bilder::speichern(dir, name, &img, w, h))
    };
    let mut gut = schuss(&mut l, "vorher")?;
    let (figur, wagen, vorher) = (l.s.ort(), l.s.auto_lage().pos, l.gehalten());
    crate::out("bereit: jetzt backen\n");
    let warten = crate::arg("--warten").and_then(|v| v.parse::<u64>().ok()).unwrap_or(600) * 1_000_000;
    let (t0, mut schau) = (plat::time_us(), 0);
    let (mut bemerkt, mut fertig, mut am_boden) = (None, None, true);
    let mut zeiten: Vec<u64> = Vec::new();
    while fertig.is_none() && plat::time_us() - t0 < warten {
        let t = plat::time_us();
        let ansehen = t >= schau;
        if ansehen {
            schau = t + 500_000;
        }
        l.frame(ansehen)?;
        let us = plat::time_us() - t;
        am_boden &= l.s.figur.grounded;
        for z in l.zeilen.drain(..) {
            crate::out(&format!("  {:.2} s: {z}\n", (plat::time_us() - t0) as f64 / 1e6));
            if bemerkt.is_none() {
                bemerkt = Some(t);
            }
        }
        if let Some(b) = bemerkt {
            zeiten.push(us);
            if l.ruhig() {
                fertig = Some(plat::time_us() - b);
            }
        }
        // (as a window at 60 Hz: the bake beside it needs the machine)
        plat::sleep_ms(((16_667u64.saturating_sub(us)) / 1000) as u32);
    }
    let Some(dauer) = fertig else {
        crate::out("kein Tausch in der Zeit\n");
        return Ok(false);
    };
    // (which frames were the slow ones: the look at the disk, the swap of the collision, the meshes going up)
    let mut lang: Vec<(u64, usize)> = zeiten.iter().copied().zip(0..).collect();
    lang.sort_unstable_by(|a, b| b.cmp(a));
    crate::out(&format!("  die langsamsten Bilder: {}\n", lang.iter().take(6).map(|(us, k)| format!("{k}: {:.1} ms", *us as f64 / 1e3)).collect::<Vec<_>>().join(", ")));
    zeiten.sort_unstable();
    let nachher = l.gehalten();
    gut &= schuss(&mut l, "nachher")?;
    crate::out(&format!("  getauscht in {:.2} s, {} Bilder: im Median {:.1} ms, das langsamste {:.1} ms (mit dem Warten auf die GPU)\n", dauer as f64 / 1e6, zeiten.len(), zeiten[zeiten.len() / 2] as f64 / 1e3, zeiten[zeiten.len() - 1] as f64 / 1e3));
    crate::out(&format!("  Texturen, Materialien, Meshes, Instanzen, Körper: vorher {vorher:?}, nachher {nachher:?}\n"));
    crate::out(&format!("  die Figur: am Boden {am_boden}, {:.3} mm von ihrem Platz; der Wagen {:.3} mm\n", (l.s.ort() - figur).length() * 1e3, (l.s.auto_lage().pos - wagen).length() * 1e3));
    Ok(gut && am_boden)
}
