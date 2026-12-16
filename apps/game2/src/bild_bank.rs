// bild_bank -- (wave 5) the workshop's bench in the scene (szene.rs): the five devices with every part on its own, the tools,
// the felt with its tray, the spare parts and their fields, a customer's letter on the counter, the repaired piece on the shelf
//
//   Stand    what a tick shows of it (game2_core reparatur.rs: Bankbild), between two ticks for a frame
//   Teile    the meshes, materials and instances on the GPU, from one model (modelle/geraete: content/spiel/geraete/alle.jfs);
//            setzen puts every part where the Stand says, once a frame, and swaps the chosen part's materials for brighter ones
//
// The nodes of the model are named "DEVICE PART piece": a piece belongs to a part of geraete.jfs (it goes with it), to a
// wheel or to what swings (it turns when the device runs), or to the device's rest.  "heil", "kaputt" and "schmutz" in a name
// say when it shows.  "sache NAME" are the things beside the devices, in bench metres.  In the replica there is no model:
// nothing is drawn, the repair works all the same (its tests run there).
//
// Memory: the model's textures (wood, brass, felt, paper) are put up at 512 texels, two of them with their normals, about
// 13 MB in all; the meshes are 8 MB.  Parts that do not show lie under the ground, as the hidden figure does.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::geraete::{Daten, SACHEN, WERKZEUGE};
use game2_core::reparatur::{bank_iso, fach, kuckuck, schritt, schwung, Bankbild, Lage, Wahl};
use game2_core::spiel::Spiel;
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Material, MaterialDesc, MaterialId, MeshData, MeshId, Renderer, Scene, TextureData, TextureRef, Transform};

use crate::welt::Welt;

/// the bench after a tick
#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub bild: Bankbild,
    /// the bench's frame in the town
    pub bank: Option<Iso>,
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        match &s.werkbank {
            Some(b) => Stand { bild: b.bild(&s.orte), bank: Some(bank_iso(&s.orte)) },
            None => Stand::default(),
        }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        let mut out = b.clone();
        if a.bild.geraet != b.bild.geraet || a.bild.teile.len() != b.bild.teile.len() {
            return out;
        }
        let misch = |x: &Lage, y: &Lage| Lage { ort: x.ort.lerp(y.ort, k), rot: game::nlerp(x.rot, y.rot, k) };
        for (o, (x, y)) in out.bild.teile.iter_mut().zip(a.bild.teile.iter().zip(&b.bild.teile)) {
            if x.da && y.da {
                o.lage = misch(&x.lage, &y.lage);
            }
        }
        if let (Some(x), Some(y)) = (&a.bild.rest, &b.bild.rest) {
            out.bild.rest = Some(misch(x, y));
        }
        if let (Some((i, x)), Some((j, y))) = (&a.bild.werkzeug, &b.bild.werkzeug) {
            if i == j {
                out.bild.werkzeug = Some((*j, misch(x, y)));
            }
        }
        if let (Some((i, x)), Some((j, _))) = (&a.bild.faecher, &b.bild.faecher) {
            if i == j {
                if let Some((_, o)) = out.bild.faecher.as_mut() {
                    for (o, x) in o.iter_mut().zip(x) {
                        if let (Some((l, _)), Some((x, _))) = (o.as_mut(), x) {
                            *l = misch(x, l);
                        }
                    }
                }
            }
        }
        out.bild.gross = a.bild.gross + (b.bild.gross - a.bild.gross) * k;
        if b.bild.lauf > a.bild.lauf {
            out.bild.lauf = a.bild.lauf + (b.bild.lauf - a.bild.lauf) * k;
        }
        out
    }
}

/// when a piece shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wann {
    Immer,
    Heil,
    Kaputt,
    Schmutz,
}

/// what moves by itself while the cuckoo calls
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sonder {
    Nein,
    Tuerchen,
    Vogel,
}

/// a piece of the model
struct Stueck {
    mesh: MeshId,
    mat: usize,
    lokal: Iso,
    inst: InstanceId,
    geraet: u8,
    teil: Option<u8>,
    rad: Option<u8>,
    schwinger: Option<u8>,
    wann: Wann,
    sonder: Sonder,
    /// it lies under the ground now
    weg: bool,
}

/// a thing beside the devices
struct Sache {
    inst: InstanceId,
    name: usize,
    lokal: Iso,
    weg: bool,
}

pub struct Teile {
    daten: Arc<Daten>,
    stuecke: Vec<Stueck>,
    sachen: Vec<Sache>,
    /// per material of the model: as it is, brighter, as a ghost
    stoffe: Vec<[MaterialId; 3]>,
    /// the fields of the spare parts (a set of pieces each), what lies in them: (device, part), per field its pieces
    felder: Vec<(InstanceId, usize, Iso)>,
    ersatz: Option<((u8, u8), Vec<(usize, InstanceId, usize)>)>,
    /// the chosen part, brightened; its ghost at its empty place
    hell: Option<(u8, u8)>,
    geist: Option<((u8, u8), Vec<(InstanceId, usize)>)>,
    hell_fach: Option<u8>,
    /// something was drawn at the last frame
    etwas: bool,
}

const TIEF: Vec3 = Vec3::new(0.0, -50.0, 0.0);

fn transform(i: &Iso, s: f64) -> Transform {
    let q = i.rot;
    Transform { pos: i.pos.to_array(), rot: [q.x as f32, q.y as f32, q.z as f32, q.w as f32], scale: [s as f32; 3] }
}

/// an image halved until it is at most `max` wide (each texel the mean of four; normals and roughness well enough so)
fn kleiner(w: u32, h: u32, rgba: &[u8], max: u32) -> (u32, u32, Vec<u8>) {
    let (mut w, mut h, mut v) = (w as usize, h as usize, rgba.to_vec());
    while w > max as usize && w % 2 == 0 && h % 2 == 0 && h > 1 {
        let (nw, nh) = (w / 2, h / 2);
        let mut o = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let p = |dx: usize, dy: usize| v[((2 * y + dy) * w + 2 * x + dx) * 4 + c] as u32;
                    o[(y * nw + x) * 4 + c] = ((p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1) + 2) / 4) as u8;
                }
            }
        }
        (w, h, v) = (nw, nh, o);
    }
    (w as u32, h as u32, v)
}

/// the texels of a texture at the bench
const TEXEL: u32 = 512;

impl Teile {
    /// the bench's things of the baked world (None: baked without them)
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt) -> Result<Option<Teile>, String> {
        let Some(doc) = welt.modell_ohne_bilder("geraete")? else { return Ok(None) };
        let daten = Arc::new(Daten::eingebaut()?);
        let e = |x: gpu::GpuError| format!("geraete: {x}");
        // the materials: the textures smaller, the normals and the roughness only for wood and brass
        let mut stoffe = Vec::new();
        for m in &doc.materials {
            let mut tex = |t: &Option<gltf::TextureRef>, srgb: bool| -> Result<Option<TextureRef>, String> {
                let Some((k, img)) = t.as_ref().and_then(|t| doc.textures.get(t.texture)).and_then(|x| x.image).and_then(|i| doc.images.get(i).map(|b| (i, b))).filter(|(_, b)| b.width > 0) else { return Ok(None) };
                let id = match welt.bild("modelle/geraete", k, srgb) {
                    // ((S35) baked for the GPU: without its largest levels)
                    Some(mut b) => {
                        while b.size > TEXEL && b.levels.len() > 1 {
                            b.levels.remove(0);
                            b.size /= 2;
                        }
                        b.with_levels(|l| r.add_texture_levels(l)).map_err(e)?
                    }
                    None => {
                        let (w, h, v) = kleiner(img.width, img.height, &img.rgba, TEXEL);
                        r.add_texture(&TextureData { width: w, height: h, rgba: &v, srgb, nearest: false }).map_err(e)?
                    }
                };
                Ok(Some(TextureRef { texture: id, sampling: render3d::Sampling::LINEAR }))
            };
            let mut mat = Material::color(1.0, 1.0, 1.0);
            mat.base_color = m.base_color_factor;
            mat.metallic = m.metallic_factor;
            mat.roughness = m.roughness_factor;
            mat.normal_scale = m.normal_scale;
            mat.base_color_texture = tex(&m.base_color_texture, true)?;
            if matches!(m.name.as_str(), "nussbaum" | "messing") {
                mat.normal_texture = tex(&m.normal_texture, false)?;
                mat.metallic_roughness_texture = tex(&m.metallic_roughness_texture, false)?;
            } else if mat.base_color_texture.is_some() {
                // (the roughness in their map: cloth, paper, oak)
                (mat.metallic, mat.roughness) = (0.0, 0.8);
            }
            let mut d = MaterialDesc::new(mat);
            d.double_sided = m.double_sided;
            d.blend = m.alpha_mode == gltf::AlphaMode::Blend;
            // brighter: what is chosen glows a little, warm
            let mut h = d;
            let c = h.material.base_color;
            h.material.emissive = [0.1 + 0.13 * c[0], 0.07 + 0.1 * c[1], 0.02 + 0.04 * c[2]];
            // a ghost: where a part belongs
            let mut g = d;
            g.material = Material::color(1.0, 0.86, 0.5);
            g.material.base_color[3] = 0.34;
            g.material.emissive = [0.2, 0.15, 0.05];
            g.blend = true;
            stoffe.push([r.add_material_desc(&d).map_err(e)?, r.add_material_desc(&h).map_err(e)?, r.add_material_desc(&g).map_err(e)?]);
        }
        if stoffe.is_empty() {
            return Err(String::from("geraete: das Modell hat keine Materialien"));
        }
        // the meshes as the nodes use them
        let mut meshes: Vec<Vec<Option<MeshId>>> = doc.meshes.iter().map(|m| vec![None; m.primitives.len()]).collect();
        let (mut stuecke, mut sachen, mut felder) = (Vec::new(), Vec::new(), Vec::new());
        for i in doc.instances(None) {
            let Some(pr) = doc.meshes.get(i.mesh).and_then(|m| m.primitives.get(i.primitive)) else { continue };
            let mesh = match meshes[i.mesh][i.primitive] {
                Some(m) => m,
                None => {
                    let m = r.add_mesh(&MeshData { positions: &pr.positions, normals: &pr.normals, uvs: &pr.uvs, indices: &pr.indices }).map_err(e)?;
                    meshes[i.mesh][i.primitive] = Some(m);
                    m
                }
            };
            let mat = pr.material.unwrap_or(0).min(stoffe.len() - 1);
            let t = gltf::decompose(&i.world);
            let q = t.rotation;
            let lokal = Iso::new(Vec3::new(t.translation[0], t.translation[1], t.translation[2]), Quat::new(q[0], q[1], q[2], q[3]));
            let name = doc.nodes[i.node].name.as_str();
            let mut w = name.split(' ');
            let (a, b) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
            let neu = |s: &mut Scene| s.add(Instance { mesh, material: stoffe[mat][0], transform: transform(&Iso::at(TIEF), 1.0) }).map_err(e);
            if a == "sache" {
                let Some(n) = SACHEN.iter().position(|x| x.0 == b) else { return Err(format!("geraete: keine Sache „{b}“")) };
                if b == "feld" {
                    // (a field four times)
                    for k in 0..game2_core::geraete::FAECHER {
                        felder.push((neu(s)?, k, lokal));
                    }
                } else {
                    sachen.push(Sache { inst: neu(s)?, name: n, lokal, weg: true });
                }
                continue;
            }
            let Some(g) = daten.geraete.iter().position(|x| x.id == a) else { return Err(format!("geraete: kein Gerät „{a}“")) };
            let d = &daten.geraete[g];
            // (the carousel's turning half has a name of its own)
            let rad = if b == "dreht" { "karussell" } else { b };
            let wann = if name.contains(" heil ") {
                Wann::Heil
            } else if name.contains(" kaputt ") {
                Wann::Kaputt
            } else if name.contains(" schmutz ") {
                Wann::Schmutz
            } else {
                Wann::Immer
            };
            stuecke.push(Stueck {
                mesh,
                mat,
                lokal,
                inst: neu(s)?,
                geraet: g as u8,
                teil: d.teil(b),
                rad: d.raeder.iter().position(|x| x.id == rad).map(|k| k as u8),
                schwinger: d.schwingt.iter().position(|x| x.id == b).map(|k| k as u8),
                wann,
                sonder: match (a, b) {
                    ("kuckucksuhr", "tuerchen") => Sonder::Tuerchen,
                    ("kuckucksuhr", "vogel") => Sonder::Vogel,
                    _ => Sonder::Nein,
                },
                weg: true,
            });
        }
        // (every part of the data has a piece in the model)
        for (g, d) in daten.geraete.iter().enumerate() {
            for (k, t) in d.teile.iter().enumerate() {
                if !stuecke.iter().any(|s| s.geraet as usize == g && s.teil == Some(k as u8)) {
                    return Err(format!("geraete: {} hat kein Stück für „{}“ im Modell", d.id, t.id));
                }
            }
        }
        Ok(Some(Teile { daten, stuecke, sachen, stoffe, felder, ersatz: None, hell: None, geist: None, hell_fach: None, etwas: false }))
    }

    /// a model point's motion while the device runs: a wheel about its axis, what swings, the cuckoo
    fn bewegt(&self, s: &Stueck, lauf: f64) -> Iso {
        if lauf <= 0.0 {
            return Iso::IDENTITY;
        }
        let g = &self.daten.geraete[s.geraet as usize];
        let um = |c: Vec3, q: Quat| Iso::new(c - q.rotate(c), q);
        if let Some(r) = s.rad.map(|k| &g.raeder[k as usize]) {
            return um(r.ort, Quat::from_axis_angle(r.um, (r.grad * schritt(g, lauf)).to_radians()));
        }
        if let Some(w) = s.schwinger.map(|k| &g.schwingt[k as usize]) {
            return um(w.ort, Quat::from_axis_angle(w.um, (w.grad * schwung(g, lauf)).to_radians()));
        }
        let (auf, raus, nick) = kuckuck(lauf);
        match s.sonder {
            // (its hinge, and how far it swings to the front, which is -z)
            Sonder::Tuerchen => um(Vec3::new(-0.031, 0.588, -0.106), Quat::from_axis_angle(Vec3::Y, 1.95 * auf)),
            Sonder::Vogel => {
                let i = um(Vec3::new(0.0, 0.558, -0.045), Quat::from_axis_angle(Vec3::X, -0.24 * nick));
                Iso::new(i.pos + Vec3::new(0.0, 0.0, -0.062 * raus), i.rot)
            }
            Sonder::Nein => Iso::IDENTITY,
        }
    }

    /// a piece of the model placed: its part's middle at `l`, its size `gross`
    fn gesetzt(&self, s: &Stueck, mitte: Vec3, l: &Iso, gross: f64, lauf: f64) -> Transform {
        let g = &self.daten.geraete[s.geraet as usize];
        let k = g.mass * gross;
        // (the model has the device at its place in the row: first back to the origin)
        let m = self.bewegt(s, lauf).mul(&Iso::at(Vec3::new(-g.platz[0], 0.0, -g.platz[1]))).mul(&s.lokal);
        let i = Iso::new(l.pos + l.rot.rotate((m.pos - mitte) * k), l.rot.mul(m.rot));
        transform(&i, k)
    }

    /// which device stands where in the town, and how large: on the bench, on the counter, on the shelf
    pub fn setzen(&mut self, _r: &mut Renderer, s: &mut Scene, st: &Stand) -> gpu::Result<()> {
        let b = &st.bild;
        let Some(bank) = st.bank else { return Ok(()) };
        let zeigt = b.geraet.is_some() || b.theke.is_some() || b.regal.is_some();
        if !zeigt && !self.etwas {
            return Ok(());
        }
        self.etwas = zeigt;
        let an = |l: &Lage| bank.mul(&Iso::new(l.ort, l.rot));
        // ---- the devices
        let mut neu: Vec<Option<Transform>> = Vec::with_capacity(self.stuecke.len());
        for x in &self.stuecke {
            let g = x.geraet;
            let teil = x.teil.and_then(|i| b.teile.get(i as usize).map(|t| (i, t)));
            if b.geraet == Some(g) {
                let Some(rest) = b.rest else {
                    neu.push(None);
                    continue;
                };
                let (lage, mitte, zeigen, dreht) = match teil {
                    Some((i, t)) => {
                        let ok = match x.wann {
                            Wann::Immer => true,
                            Wann::Heil => t.heil,
                            Wann::Kaputt => !t.heil,
                            Wann::Schmutz => t.schmutz,
                        };
                        (t.lage, self.daten.geraete[g as usize].teile[i as usize].ort, t.da && ok, true)
                    }
                    None => (rest, Vec3::ZERO, matches!(x.wann, Wann::Immer | Wann::Heil), true),
                };
                // (smaller from the room: about the point where it stands)
                let l = Lage { ort: rest.ort + (lage.ort - rest.ort) * b.gross, rot: lage.rot };
                neu.push(zeigen.then(|| self.gesetzt(x, mitte, &an(&l), b.gross, if dreht { b.lauf } else { 0.0 })));
                continue;
            }
            // whole on the counter or the shelf (a customer's fault does not show from there)
            let dort = [&b.theke, &b.regal].into_iter().flatten().find(|(k, _)| *k == g);
            neu.push(match dort {
                Some((_, i)) if matches!(x.wann, Wann::Immer | Wann::Heil) => Some(self.gesetzt(x, Vec3::ZERO, i, self.daten.geraete[g as usize].echt, 0.0)),
                _ => None,
            });
        }
        for (x, t) in self.stuecke.iter_mut().zip(neu) {
            match t {
                Some(t) => {
                    s.set_transform(x.inst, &t)?;
                    x.weg = false;
                }
                None if !x.weg => {
                    s.set_transform(x.inst, &transform(&Iso::at(TIEF), 1.0))?;
                    x.weg = true;
                }
                None => {}
            }
        }
        // ---- the things beside them: the felt, the tool at work, the letter
        for x in self.sachen.iter_mut() {
            let (name, x0) = SACHEN[x.name];
            let l = match name {
                "unterlage" => b.geraet.map(|_| bank),
                "zettel" => b.theke.as_ref().map(|(_, i)| {
                    // (beside the device, to its left as the player sees it; an Iso's own frame looks to the room)
                    let q = i.rot.mul(Quat::from_axis_angle(Vec3::Y, -self.daten.geraete[b.theke.as_ref().map_or(0, |t| t.0) as usize].zeigt.to_radians()));
                    Iso::new(i.pos + q.rotate(Vec3::new(0.0, 0.0, 0.17)), q.mul(Quat::from_axis_angle(Vec3::Y, 0.25)))
                }),
                _ => b.werkzeug.and_then(|(w, l)| (WERKZEUGE[w as usize].to_lowercase() == name).then(|| an(&l))),
            };
            match l {
                Some(l) => {
                    s.set_transform(x.inst, &transform(&l.mul(&Iso::at(Vec3::new(-x0, 0.0, 0.0))).mul(&x.lokal), 1.0))?;
                    x.weg = false;
                }
                None if !x.weg => {
                    s.set_transform(x.inst, &transform(&Iso::at(TIEF), 1.0))?;
                    x.weg = true;
                }
                None => {}
            }
        }
        self.faecher(s, b, &bank)?;
        self.auswahl(s, b, &bank)
    }

    /// the spare parts: pieces of their own, made when the drawers are opened
    fn faecher(&mut self, s: &mut Scene, b: &Bankbild, bank: &Iso) -> gpu::Result<()> {
        let soll = b.faecher.and_then(|(i, _)| b.geraet.map(|g| (g, i)));
        if self.ersatz.as_ref().map(|e| e.0) != soll {
            if let Some((_, v)) = self.ersatz.take() {
                for (_, id, _) in v {
                    s.remove(id)?;
                }
                self.hell_fach = None;
            }
            for (id, _, _) in &self.felder {
                s.set_transform(*id, &transform(&Iso::at(TIEF), 1.0))?;
            }
            if let Some((g, i)) = soll {
                let mut v = Vec::new();
                for k in 0..game2_core::geraete::FAECHER {
                    for (n, x) in self.stuecke.iter().enumerate() {
                        if x.geraet == g && x.teil == Some(i) && matches!(x.wann, Wann::Immer | Wann::Heil) {
                            v.push((k, s.add(Instance { mesh: x.mesh, material: self.stoffe[x.mat][0], transform: transform(&Iso::at(TIEF), 1.0) })?, n));
                        }
                    }
                }
                self.ersatz = Some(((g, i), v));
                let x0 = SACHEN.iter().find(|x| x.0 == "feld").map_or(0.0, |x| x.1);
                for (id, k, lokal) in &self.felder {
                    let l = bank.mul(&Iso::at(fach(*k as u8))).mul(&Iso::at(Vec3::new(-x0, 0.0, 0.0))).mul(lokal);
                    s.set_transform(*id, &transform(&l, 1.0))?;
                }
            }
        }
        if let (Some(((g, i), v)), Some((_, f))) = (&self.ersatz, &b.faecher) {
            let mitte = self.daten.geraete[*g as usize].teile[*i as usize].ort;
            for (k, id, n) in v {
                let t = match &f[*k] {
                    Some((l, gross)) => self.gesetzt(&self.stuecke[*n], mitte, &bank.mul(&Iso::new(l.ort, l.rot)), *gross, 0.0),
                    None => transform(&Iso::at(TIEF), 1.0),
                };
                s.set_transform(*id, &t)?;
            }
        }
        Ok(())
    }

    /// what is chosen glows; a part that lies outside has its ghost where it belongs
    fn auswahl(&mut self, s: &mut Scene, b: &Bankbild, bank: &Iso) -> gpu::Result<()> {
        let teil = match (b.geraet, b.wahl) {
            (Some(g), Some(Wahl::Teil(i))) => Some((g, i)),
            _ => None,
        };
        if self.hell != teil {
            for x in &self.stuecke {
                let war = x.teil.is_some_and(|i| self.hell == Some((x.geraet, i)));
                let ist = x.teil.is_some_and(|i| teil == Some((x.geraet, i)));
                if war != ist {
                    s.set_material(x.inst, self.stoffe[x.mat][ist as usize])?;
                }
            }
            self.hell = teil;
        }
        let fach = if let Some(Wahl::Fach(k)) = b.wahl { Some(k) } else { None };
        if self.hell_fach != fach {
            if let Some((_, v)) = &self.ersatz {
                for (k, id, n) in v {
                    let hell = fach == Some(*k as u8);
                    if hell || self.hell_fach == Some(*k as u8) {
                        s.set_material(*id, self.stoffe[self.stuecke[*n].mat][hell as usize])?;
                    }
                }
                self.hell_fach = fach;
            }
        }
        // the ghost: for a part that is not in its place and not on its way there
        let leer = teil.filter(|(_, i)| b.teile.get(*i as usize).is_some_and(|t| !t.da || t.lage.ort.x > 0.1 || t.lage.ort.x < -0.14) && b.werkzeug.is_none() && b.lauf <= 0.0);
        if self.geist.as_ref().map(|x| x.0) != leer {
            if let Some((_, v)) = self.geist.take() {
                for (id, _) in v {
                    s.remove(id)?;
                }
            }
            if let Some((g, i)) = leer {
                let mut v = Vec::new();
                for (n, x) in self.stuecke.iter().enumerate() {
                    if x.geraet == g && x.teil == Some(i) && matches!(x.wann, Wann::Immer | Wann::Heil) {
                        v.push((s.add(Instance { mesh: x.mesh, material: self.stoffe[x.mat][2], transform: transform(&Iso::at(TIEF), 1.0) })?, n));
                    }
                }
                self.geist = Some(((g, i), v));
            }
        }
        if let (Some((_, v)), Some(rest)) = (&self.geist, &b.rest) {
            for (id, n) in v {
                let t = self.gesetzt(&self.stuecke[*n], Vec3::ZERO, &bank.mul(&Iso::new(rest.ort, rest.rot)), b.gross, 0.0);
                s.set_transform(*id, &t)?;
            }
        }
        Ok(())
    }
}
