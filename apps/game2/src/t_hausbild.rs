// t_hausbild -- the region's places on the graphics card without the rest of the game: game2 --hausbild DIR --landstrich SEED [--rundgang with its switches |
// --blicke NAME:x,z,h,x,z,h;.. | --vor KIND,.. [--weit 14] [--je 1] [--wurf 1]] [--zeit abend] [--wetter bedeckt] [--res 1280x720] [--messen [teile]] [--fahrt METRES] [--ohne-dinge]
//
// [--munster WORLD]: with the world's cars, else there are none
//
// The buildings' own meshes and materials (bild_land/haeuser) as the game draws them, its sky, its light, its anti-aliasing; the streets' meshes; the ground
// as the land's map paints it, on four plates.  No trees, no grass, no vehicles, no airfields: half a gigabyte of the card instead of five, ready in half a
// minute.  What it is for: to look at walls, windows and roofs while the card has other work, and to time them alone.
//   --vor K     before the front of a building of that kind (a Hausart in small letters; or a Dingart: a thing of a yard), so far from it, a little aside
//   --fahrt M   each view as a strip of eight pictures (--schritte N: so many), the eye going M metres towards what it looks at (how the stages change)
//   --bogen N   all pictures on one sheet as well, N side by side, 640 wide each (bogen_SEED.png)
//   --schau K   buildings of these kinds each by itself, nothing beside it: --seiten vorn,hinten,luft,oben (three of them if not said), --je N of a kind, as
//               different as there are, --stufe nah|mittel|weit|fern; with --bogen N and --zeilen N a sheet for every so many rows (schau_NAME_00.png,
//               --name NAME); --schau alle: every kind that is no dwelling
//   --aufgeschnitten K  no game's picture: buildings of these kinds cut open, storey by storey, with their rooms and furniture (t_grundriss.rs)
//   --schaden D,..   the buildings of --schau after so much was fired at them (t_truemmer.rs), each once for every D; --grob: as one sees them from 50 m on,
//               --ohne-innen: without their rooms
//   --beschuss SHARE[,WIDE]  the middle of the largest city after shells fell on it until so many of its houses are ruins (t_schutt.rs), its craters and heaps
//   --messen    the GPU's time for the view (the median of 40 frames), with `teile` each pass

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use gpu::{Access, Buffer, BufferDesc, BufferUsage, ColorAttachment, DataLayout, Device, Format, Layout, Load, MemoryKind, Texture, TextureDesc, TextureRegion, TextureUsage};
use physics::Vec3;
use render3d::{Camera, Instance, InstanceId, Material, MaterialId, MeshData, MeshId, Quality, Renderer, RendererDesc, Sampling, Scene, Shadows, TextureData, TextureId, TextureRef, Transform};
use rt::sync::SpinLock;

use crate::bild_land::autos;
use crate::bild_land::haeuser::{self, dinge, form::Bauplatz, modelle, stoffe, zellen, Stufe};
use crate::bild_land::karte::{farben::Toene, malen as karte};
use crate::bild_land::{krater_land, netz_hin, schuttnetz, werkstoffe, Stoff, Stoffbild, Wann, Welt, KACHEL, STOFFE};
use crate::luft::{licht, Ort, Tageszeit, Wetter};
use crate::out;

pub(crate) fn fehler(e: gpu::GpuError) -> String {
    format!("{e}")
}

pub(crate) struct Bank {
    dev: Device,
    pub(crate) r: Renderer,
    pub(crate) s: Scene,
    farbe: Texture,
    rb: Buffer,
    stride: u32,
    benutzt: bool,
    b: u32,
    h: u32,
    pub(crate) stoffe: Vec<Vec<MaterialId>>,
}

impl Bank {
    pub(crate) fn neu(b: u32, h: u32, texturen: &[Vec<Stoffbild>], zeit: Tageszeit, wetter: Wetter) -> Result<Bank, String> {
        let dev = crate::bilder::device()?;
        let mut desc = RendererDesc::new(Format::Rgba8Unorm);
        desc.compressed_textures = true;
        let mut r = Renderer::new(&dev, &desc).map_err(fehler)?;
        let mut s = Scene::new(&r).map_err(fehler)?;
        let q = Quality::of(&dev);
        r.set_anisotropy(crate::szene::anisotropie(Some(&q))).map_err(fehler)?;
        crate::szene::einstellen(&mut s, &q, &licht(Ort::Land, zeit, wetter)).map_err(fehler)?;
        if let Some(sh) = s.shadows() {
            s.set_shadows(Some(&Shadows { distance: 114.0, ..sh })).map_err(fehler)?;
        }
        let vorher = r.texture_bytes();
        let (stoffe, leuchten) = werkstoffe(&mut r, texturen).map_err(fehler)?;
        for (id, mut d) in leuchten {
            d.material.emissive = crate::bild_land::abendlicht(&d, crate::bild_munster::fensterlicht(zeit));
            r.set_material_desc(id, &d).map_err(fehler)?;
        }
        out(&format!("  Texturen: {:.0} MB\n", (r.texture_bytes() - vorher) as f64 / 1e6));
        let stride = (b * 4).div_ceil(256) * 256;
        let farbe = dev.create_texture(&TextureDesc::d2(b, h, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC)).map_err(fehler)?;
        let rb = dev.create_buffer(&BufferDesc { size: stride as u64 * h as u64, usage: BufferUsage::NONE, memory: MemoryKind::Readback }).map_err(fehler)?;
        Ok(Bank { dev, r, s, farbe, rb, stride, benutzt: false, b, h, stoffe })
    }

    /// a frame; `zeit`: between two stamps -> the GPU's time (ms); `lesen`: it is copied back
    fn frame(&mut self, von: Vec3, nach: Vec3, fov: f64, zeit: Option<&gpu::Timestamps>, lesen: bool) -> Result<f64, String> {
        let cam = Camera::look_at([von.x, von.y, von.z], [nach.x, nach.y, nach.z], [0.0, 1.0, 0.0], fov, self.b as f64 / self.h as f64, 0.1, f64::INFINITY);
        self.r.set_size(self.b, self.h).map_err(fehler)?;
        self.s.set_camera(&cam);
        self.s.wait_slot().map_err(fehler)?;
        self.s.prepare(&mut self.r).map_err(fehler)?;
        let mut e = self.dev.encoder().map_err(fehler)?;
        if let Some(t) = zeit {
            e.reset_timestamps(t, 0, 2);
            e.timestamp(t, 0);
        }
        let color = ColorAttachment { view: self.farbe.view(), load: Load::Clear, clear: [0.0, 0.0, 0.0, 1.0], store: true, before: if self.benutzt { Layout::CopySrc } else { Layout::Undefined }, after: Layout::CopySrc };
        self.r.record(&mut e, &self.s, color, None).map_err(fehler)?;
        if let Some(t) = zeit {
            e.timestamp(t, 1);
        }
        if lesen {
            e.copy_texture_to_buffer(TextureRegion::mip(&self.farbe, 0), &self.rb, DataLayout { offset: 0, bytes_per_row: self.stride, rows_per_image: 0 });
            e.barrier(Access::COPY_WRITE, Access::HOST_READ);
        }
        let cmd = e.finish().map_err(fehler)?;
        let id = self.dev.queue().submit([cmd]).map_err(fehler)?;
        self.s.submitted(id);
        self.benutzt = true;
        self.dev.wait(id, 60_000_000_000).map_err(fehler)?;
        match zeit {
            Some(t) => { let v = t.read_ms(0, 2).map_err(fehler)?; Ok(v[1] - v[0]) }
            None => Ok(0.0),
        }
    }

    /// the picture after the anti-aliasing over time has settled
    pub(crate) fn bild(&mut self, von: Vec3, nach: Vec3, fov: f64) -> Result<Vec<u8>, String> {
        self.s.set_temporal_cut();
        for k in 0..20 {
            self.frame(von, nach, fov, None, k == 19)?;
        }
        let mut raw = alloc::vec![0u8; self.rb.size() as usize];
        self.rb.read(0, &mut raw).map_err(fehler)?;
        // (bilder::speichern takes blue first)
        Ok((0..self.h as usize).flat_map(|y| raw[y * self.stride as usize..y * self.stride as usize + (self.b * 4) as usize].chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]])).collect())
    }

    fn messen(&mut self, name: &str, von: Vec3, nach: Vec3, fov: f64) -> Result<(), String> {
        let ts = self.dev.create_timestamps(2).map_err(fehler)?;
        let mut v = Vec::new();
        for k in 0..52 {
            let t = self.frame(von, nach, fov, Some(&ts), false)?;
            if k >= 12 {
                v.push(t);
            }
        }
        v.sort_unstable_by(f64::total_cmp);
        out(&format!("  {name}: GPU {:.2} ms (ruhigstes Zehntel), {:.2} (Median), {:.2} (90 %)\n", v[4], v[20], v[36]));
        if crate::arg("--messen").as_deref() != Some("teile") {
            return Ok(());
        }
        self.s.set_stats(true);
        self.s.set_pass_detail(true);
        let (_, _) = (self.s.take_stats(), self.s.take_pass_detail());
        for _ in 0..40 {
            self.frame(von, nach, fov, None, false)?;
        }
        self.s.collect_stats();
        let _ = self.s.take_stats();
        let d = self.s.take_pass_detail();
        self.s.set_stats(false);
        self.s.set_pass_detail(false);
        let mut teile: Vec<(&'static str, Vec<f64>)> = Vec::new();
        for (n, t) in d.iter().flat_map(|d| d.parts.iter()) {
            match teile.iter_mut().find(|x| x.0 == *n) {
                Some(x) => x.1.push(*t),
                None => teile.push((n, alloc::vec![*t])),
            }
        }
        let mut z = String::new();
        for (n, mut t) in teile {
            t.sort_unstable_by(f64::total_cmp);
            // (the quietest tenth: other programs draw as well)
            if t[t.len() / 10] >= 0.02 {
                z += &format!(" {n} {:.2}", t[t.len() / 10]);
            }
        }
        let m = |f: &dyn Fn(&render3d::PassDetail) -> u64| { let mut v: Vec<u64> = d.iter().map(f).collect(); v.sort_unstable(); v.get(v.len() / 2).copied().unwrap_or(0) as f64 / 1e3 };
        out(&format!("   {z}\n    Tausend Dreiecke: Kamera {:.0} + {:.0}, Kaskaden {:.0} / {:.0} / {:.0}; Befehle: {:.0} / {:.0} {:.0} {:.0}\n", m(&|d| d.camera[1]), m(&|d| d.late[1]), m(&|d| d.cascades[0][1]), m(&|d| d.cascades[1][1]), m(&|d| d.cascades[2][1]), 1e3 * m(&|d| d.camera[0] + d.late[0]), 1e3 * m(&|d| d.cascades[0][0]), 1e3 * m(&|d| d.cascades[1][0]), 1e3 * m(&|d| d.cascades[2][0])));
        Ok(())
    }
}

/// the whole number below
fn unter(v: f64) -> f64 {
    let i = v as i64 as f64;
    if i > v { i - 1.0 } else { i }
}

/// a cell of the places: which stage, its number
type Zelle = (u8, i32, i32);

#[derive(Default)]
struct Da {
    netze: BTreeMap<Zelle, Vec<(MeshId, InstanceId)>>,
    dinge: BTreeMap<(u8, u8), Vec<(MeshId, Stoff)>>,
    autos: Option<autos::Netze>,
    boden: Vec<(MeshId, InstanceId, MaterialId, TextureId)>,
    /// things that lie
    platt: alloc::collections::BTreeSet<(i32, i32)>,
    /// rubble: its models, what lies about
    schutt: Vec<(MeshId, MaterialId)>,
    brocken: Vec<InstanceId>,
    /// the lamps of the building that stands alone
    lampen: Vec<[f64; 3]>,
    /// vertices of the near and the middle stage, of the streets
    punkte: [usize; 3],
}

impl Da {
    fn fort(&mut self, k: &mut Bank) -> gpu::Result<()> {
        for (m, i) in core::mem::take(&mut self.netze).into_values().flatten() {
            k.s.remove(i)?;
            // (a thing's mesh stands in many places)
            if !self.dinge.values().flatten().any(|d| d.0 == m) && !self.autos.iter().flat_map(|a| a.arten.iter().flatten()).flat_map(|a| &a.teile).any(|t| t.0 == m) {
                k.r.remove_mesh(m)?;
            }
        }
        for i in self.brocken.drain(..) {
            k.s.remove(i)?;
        }
        for (m, i, st, t) in self.boden.drain(..) {
            k.s.remove(i)?;
            k.r.remove_mesh(m)?;
            k.r.remove_material(st)?;
            k.r.remove_texture(t)?;
        }
        self.punkte = [0; 3];
        Ok(())
    }
}

fn weg(o: Vec3, x: f64, z: f64, g: f64) -> f64 {
    let d = |p: f64, q: f64| (q - p).max(p - q - g).max(0.0);
    let (dx, dz) = (d(o.x, x), d(o.z, z));
    physics::math::sqrt(dx * dx + dz * dz)
}

/// all that stands about the eye, as the game would show it from there
fn aufstellen(k: &mut Bank, w: &Welt, toene: &Toene, da: &mut Da, o: Vec3) -> gpu::Result<()> {
    da.fort(k)?;
    let e0 = w.ecke(0, 0);
    let felder = |g: f64, r: f64, nx: i32, nz: i32| -> Vec<(i32, i32)> {
        let ab = |v: f64| unter(v / g) as i32;
        let mut f = Vec::new();
        for k in ab(o.z - r - e0[1]).max(0)..=ab(o.z + r - e0[1]).min(nz - 1) {
            for i in ab(o.x - r - e0[0]).max(0)..=ab(o.x + r - e0[0]).min(nx - 1) {
                if weg(o, e0[0] + i as f64 * g, e0[1] + k as f64 * g, g) < r {
                    f.push((i, k));
                }
            }
        }
        f
    };
    let hoch = (o.y - w.l.hoehe(o.x as f32, o.z as f32) as f64 - 12.0).max(0.0);
    let bis = |r: f64| if hoch < r { physics::math::sqrt(r * r - hoch * hoch) } else { 0.0 };
    let (nah, km, wege) = (zellen::nah_um(w, o, bis(zellen::nah_weit())), felder(KACHEL, 1900.0, w.nx, w.nz), felder(KACHEL, 480.0, w.nx, w.nz));
    // (--fern: what is beyond that too, as the squares have it far away: 12 km)
    let ferne: Vec<(i32, i32)> = if crate::flag("--fern") { felder(KACHEL, 12_000.0, w.nx, w.nz).into_iter().filter(|q| !km.contains(q)).collect() } else { Vec::new() };
    // ---- the places' cells, the streets
    type Fertig = (Zelle, [f64; 2], Vec<zellen::Teil>, Vec<modelle::Stelle>);
    let zz: SpinLock<Vec<Fertig>> = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(nah.len() + km.len() + wege.len() + ferne.len(), &|n, _| {
        if n < nah.len() {
            let c = zellen::nah_malen(w, nah[n]);
            zz.lock().push(((0, nah[n].0, nah[n].1), c.0, stoffe::buendeln(c.1), c.2));
        } else if n < nah.len() + km.len() {
            let (i, j) = km[n - nah.len()];
            for (z, um, teile, stellen) in zellen::mitte_malen(w, i, j) {
                let teile = if nah.contains(&z) { Vec::new() } else { teile };
                zz.lock().push(((1, z.0, z.1), um, stoffe::buendeln(teile), stellen));
            }
        } else if n >= nah.len() + km.len() + wege.len() {
            let (i, j) = ferne[n - nah.len() - km.len() - wege.len()];
            let (um, teile) = w.bauen(i, j, false);
            zz.lock().push(((2, i, j), um, teile.into_iter().map(|t| (t.0, t.2)).collect(), Vec::new()));
        } else {
            let (i, j) = wege[n - nah.len() - km.len()];
            for (nr, nah) in [(2u8, false), (3, true)] {
                let (um, teile) = w.bauen(i, j, nah);
                zz.lock().push(((nr, i, j), um, teile.into_iter().filter(|t| t.1 != Wann::Weit).map(|t| (t.0, t.2)).collect(), Vec::new()));
            }
        }
    });
    let mut zz = core::mem::take(&mut *zz.lock());
    zz.sort_unstable_by_key(|z| z.0);
    if !w.erde().leer() {
        getroffen(k, w, da, o, &nah, &mut zz)?;
    }
    let ohne = crate::flag("--ohne-dinge");
    for (z, um, teile, stellen) in zz {
        let mut v = Vec::new();
        for (stoff, m) in &teile {
            da.punkte[(z.0 as usize).min(2)] += m.0.len();
            let mesh = netz_hin(&mut k.r, m)?;
            if z.0 < 2 && stoffe::dach(*stoff) {
                k.r.set_far_caster(mesh, true)?;
            }
            v.push((mesh, k.s.add(Instance { mesh, material: k.stoffe[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([um[0], 0.0, um[1]]) })?));
        }
        for st in stellen.iter().filter(|s| !s.ist_baum() && !ohne) {
            let ort = Vec3::new(um[0] + st.ort[0] as f64, st.ort[1] as f64, um[1] + st.ort[2] as f64);
            let zustand = if st.was.0 < modelle::AUTO && da.platt.contains(&st.nr) { let (s, c) = physics::math::sincos(st.nr.1 as f64 * 2.4); modelle::Zustand::Gefallen([s, c], 9.0) } else { modelle::Zustand::Steht };
            // (nothing where a hole is)
            if (ort - o).length() > 400.0 || da.platt.contains(&st.nr) && w.erde().hub(ort.x, ort.z) < crate::bild_land::haeuser::zellen::LOCH {
                continue;
            }
            if st.was.0 >= modelle::AUTO {
                if da.platt.contains(&st.nr) {
                    continue;
                }
                let Some(Some(a)) = da.autos.as_ref().and_then(|a| a.arten.get((st.was.0 - modelle::AUTO) as usize)) else { continue };
                for &(mesh, was) in &a.teile {
                    let stoff = autos::stoffe::stoff(was, st.was.1, false, false);
                    v.push((mesh, k.s.add(Instance { mesh, material: k.stoffe[stoff.0 as usize][stoff.1 as usize], transform: modelle::lage(um, st, modelle::Zustand::Steht) })?));
                }
                continue;
            }
            if !da.dinge.contains_key(&st.was) {
                let mut t = Vec::new();
                for (stoff, n) in &dinge::modell(modelle::DINGE[st.was.0 as usize], st.was.1 as usize).nah {
                    t.push((netz_hin(&mut k.r, n)?, *stoff));
                }
                da.dinge.insert(st.was, t);
            }
            for &(mesh, stoff) in &da.dinge[&st.was] {
                v.push((mesh, k.s.add(Instance { mesh, material: k.stoffe[stoff.0 as usize][stoff.1 as usize], transform: modelle::lage(um, st, zustand) })?));
            }
        }
        da.netze.insert(z, v);
    }
    boden(k, w, toene, da, o, if crate::flag("--fern") { &[0.25, 1.0, 4.0, 16.0, 32.0] } else { &[0.0625, 0.25, 1.0, 4.0] })
}

/// buildings that were hit, rubble about them, holes in the streets, as the game has them from there
#[allow(clippy::type_complexity)]
fn getroffen(k: &mut Bank, w: &Welt, da: &mut Da, o: Vec3, nah: &[(i32, i32)], zz: &mut Vec<(Zelle, [f64; 2], Vec<zellen::Teil>, Vec<modelle::Stelle>)>) -> gpu::Result<()> {
    use crate::bild_land::haeuser::kaputt::zaehlt;
    use crate::bild_land::haeuser::truemmer::{self, Lage};
    use game2_core::zerstoerung::werk::Werk;
    let (e, e0, land) = (w.erde(), w.ecke(0, 0), game2_core::flugplatz::Land(w.l));
    let t0 = plat::time_us();
    // ---- the near squares' damaged buildings
    let kaputt = w.schaden.lock().clone();
    let haeuser: Vec<_> = kaputt.iter().filter(|(n, s)| {
        let q = &w.l.orte[n.0 as usize];
        let h = &q.bestand.haeuser[n.1 as usize];
        let z = (unter(((q.x + h.x) as f64 - e0[0]) / zellen::SEITE) as i32, unter(((q.z + h.z) as f64 - e0[1]) / zellen::SEITE) as i32);
        zaehlt(s, true) && nah.contains(&z)
    }).collect();
    let neu = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(haeuser.len(), &|i, _| {
        let (nr, s) = haeuser[i];
        let q = &w.l.orte[nr.0 as usize];
        let h = &q.bestand.haeuser[nr.1 as usize];
        let um = [(q.x + h.x) as f64, (q.z + h.z) as f64];
        let mut bp = Bauplatz::sparsam(um, zellen::KLEIN[0]);
        truemmer::haus(w, &mut bp, &crate::bild_land::haeuser::schnitt::geerdet(Werk::mit(land, *nr, Some(s))), Lage::von(land, *nr, s, weg(o, um[0], um[1], 0.0) < 75.0));
        for t in &mut bp.teile {
            crate::bild_weite::richten(&mut t.1);
        }
        bp.teile.retain(|t| !t.1.3.is_empty());
        neu.lock().push(((4u8, nr.0 as i32, nr.1 as i32), um, stoffe::buendeln(bp.teile), Vec::new()));
    });
    zz.append(&mut neu.lock());
    let t1 = plat::time_us();
    // ---- the streets' holes
    const ACHTEL: f64 = KACHEL / 8.0;
    let mut dazu = Vec::new();
    for z in zz.iter_mut().filter(|z| z.0.0 == 3) {
        let (i, j) = (z.0.1, z.0.2);
        let netze = (z.1, z.2.iter().map(|t| (t.0, Wann::Nah, t.1.clone())).collect::<Vec<_>>());
        for q in 0..64 {
            let n = (i * 8 + q % 8, j * 8 + q / 8);
            let k = [e0[0] + n.0 as f64 * ACHTEL, e0[1] + n.1 as f64 * ACHTEL];
            if e.krater_in([k[0] - 14.0, k[1] - 14.0, k[0] + ACHTEL + 14.0, k[1] + ACHTEL + 14.0]).is_empty() {
                continue;
            }
            let s = krater_land::schnitt(w, &e, &netze, n, &[], false);
            for (stoff, v) in s.weg.iter() {
                let Some(m) = z.2.iter_mut().find(|t| t.0 == *stoff) else { continue };
                for (von, zahl) in v {
                    m.1.3[*von as usize..(*von + *zahl) as usize].fill(0);
                }
            }
            dazu.push(((5u8, n.0, n.1), s.um, s.teile, Vec::new()));
        }
    }
    zz.append(&mut dazu);
    let t2 = plat::time_us();
    // ---- rubble
    if da.schutt.is_empty() {
        schuttnetz::modelle(&mut k.r, &k.stoffe, &mut da.schutt, u64::MAX)?;
    }
    let t3 = plat::time_us();
    let s = schuttnetz::SEITE as f64;
    let mut felder = Vec::new();
    for b in -16..=16 {
        for a in -16..=16 {
            let n = (unter(o.x / s) as i32 + a, unter(o.z / s) as i32 + b);
            let d = weg(o, n.0 as f64 * s, n.1 as f64 * s, s);
            let hoch = (o.y - w.l.hoehe(o.x as f32, o.z as f32) as f64).max(0.0);
            let d = physics::math::sqrt(d * d + hoch * hoch);
            if d < 500.0 {
                felder.push((n, if d < 11.0 { 3 } else if d < 74.0 { 2 } else if d < 215.0 { 1 } else { 0 }));
            }
        }
    }
    let fertig = SpinLock::new(Vec::new());
    let laengste = SpinLock::new([0u64; 4]);
    let _ = plat::parallel_for(felder.len(), &|i, _| {
        let t = plat::time_us();
        let f = schuttnetz::netz(w, &e, felder[i].0, felder[i].1);
        let t = plat::time_us() - t;
        let mut l = laengste.lock();
        l[felder[i].1 as usize] = l[felder[i].1 as usize].max(t);
        drop(l);
        if let Some(f) = f {
            fertig.lock().push((felder[i].0, f));
        }
    });
    let mut fertig = core::mem::take(&mut *fertig.lock());
    fertig.sort_by(|a, b| weg(o, a.0.0 as f64 * s, a.0.1 as f64 * s, s).total_cmp(&weg(o, b.0.0 as f64 * s, b.0.1 as f64 * s, s)));
    let (mut punkte, mut stuecke) = (0, 0);
    for (n, f) in fertig {
        punkte += f.teile.iter().map(|t| t.1.0.len()).sum::<usize>();
        for q in &f.stuecke {
            if stuecke < 6000 {
                let (mesh, material) = da.schutt[q.was as usize];
                da.brocken.push(k.s.add(Instance { mesh, material, transform: schuttnetz::lage(f.um, q) })?);
                stuecke += 1;
            }
        }
        zz.push(((6, n.0, n.1), f.um, f.teile, Vec::new()));
    }
    out(&format!("    {} Ruinen {:.0} ms, Löcher {:.0} ms, Modelle {:.0} ms, Schutt {:.0} ms: {} Tausend Punkte, {stuecke} Brocken; längste Fläche {:?} us\n", haeuser.len(), (t1 - t0) as f64 / 1e3, (t2 - t1) as f64 / 1e3, (t3 - t2) as f64 / 1e3, (plat::time_us() - t3) as f64 / 1e3, punkte / 1000, *laengste.lock()));
    Ok(())
}

/// the ground: plates, each with the map's picture of it, a hole where the finer one lies
fn boden(k: &mut Bank, w: &Welt, toene: &Toene, da: &mut Da, o: Vec3, stufen: &[f64]) -> gpu::Result<()> {
    let mut innen: Option<[f64; 4]> = None;
    for &je in stufen {
        const N: usize = 1024;
        let seite = 128.0 * je;
        let (i0, k0) = (unter(o.x / seite) as i64 - 4, unter(o.z / seite) as i64 - 4);
        let bild = SpinLock::new(alloc::vec![255u8; N * N * 4]);
        let _ = plat::parallel_for(64, &|n, _| {
            let (a, b) = (n % 8, n / 8);
            let t = karte::malen(w, toene, je, [i0 + a as i64, k0 + b as i64]);
            let mut z = bild.lock();
            for y in 0..128 {
                for x in 0..128 {
                    let f = t.farbe[y * 128 + x];
                    let i = ((b * 128 + y) * N + a * 128 + x) * 4;
                    for c in 0..3 {
                        let v = f[c].clamp(0.0, 1.0);
                        z[i + c] = ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * landstrich::math::powf(v, 1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8;
                    }
                }
            }
        });
        let px = core::mem::take(&mut *bild.lock());
        let texture = k.r.add_texture(&TextureData { width: N as u32, height: N as u32, rgba: &px, srgb: true, nearest: false })?;
        let material = k.r.add_material(&Material { roughness: 0.95, base_color_texture: Some(TextureRef { texture, sampling: Sampling::LINEAR }), ..Material::color(1.0, 1.0, 1.0) })?;
        let (x0, z0, weit) = (i0 as f64 * seite, k0 as f64 * seite, 8.0 * seite);
        const G: usize = 128;
        let erde = w.erde();
        let level = if weit / G as f64 > 1.5 { 1 } else { 0 };
        let hoehe = |x: f64, z: f64| { let h = w.l.hoehe(x as f32, z as f32); if erde.leer() { h } else {
            // (a point a metre, as the game's terrain has them)
            let (i, k) = (unter(x), unter(z));
            let (a, b) = (x - i, z - k);
            let q = |x: f64, z: f64| erde.boden(level, x, z, w.l.hoehe(x as f32, z as f32) as f64) - w.l.hoehe(x as f32, z as f32) as f64;
            h + ((q(i, k) * (1.0 - a) + q(i + 1.0, k) * a) * (1.0 - b) + (q(i, k + 1.0) * (1.0 - a) + q(i + 1.0, k + 1.0) * a) * b) as f32
        } };
        let punkte: Vec<[f32; 3]> = (0..=G * (G + 2)).map(|n| { let (x, z) = (x0 + weit * (n % (G + 1)) as f64 / G as f64, z0 + weit * (n / (G + 1)) as f64 / G as f64); [(x - o.x) as f32, hoehe(x, z) - 0.02 * je as f32, (z - o.z) as f32] }).collect();
        let normalen: Vec<[f32; 3]> = punkte.iter().map(|p| { let (x, z, d) = (p[0] as f64 + o.x, p[2] as f64 + o.z, weit / G as f64); let v = Vec3::new((hoehe(x - d, z) - hoehe(x + d, z)) as f64, 2.0 * d, (hoehe(x, z - d) - hoehe(x, z + d)) as f64).normalize_or_zero(); [v.x as f32, v.y as f32, v.z as f32] }).collect();
        let uv: Vec<[f32; 2]> = (0..=G * (G + 2)).map(|n| [(n % (G + 1)) as f32 / G as f32, (n / (G + 1)) as f32 / G as f32]).collect();
        let mut index = Vec::new();
        for n in 0..G * G {
            let (a, b) = (n % G, n / G);
            let (x, z) = (x0 + weit * a as f64 / G as f64, z0 + weit * b as f64 / G as f64);
            let je = weit / G as f64;
            if innen.is_some_and(|i| x >= i[0] && z >= i[1] && x + je <= i[2] && z + je <= i[3]) {
                continue;
            }
            let q = (b * (G + 1) + a) as u32;
            let g = G as u32 + 1;
            index.extend([q, q + g, q + 1, q + 1, q + g, q + g + 1]);
        }
        innen = Some([x0, z0, x0 + weit, z0 + weit]);
        let mesh = k.r.add_mesh(&MeshData { positions: &punkte, normals: &normalen, uvs: &uv, indices: &index })?;
        let i = k.s.add(Instance { mesh, material, transform: Transform::at([o.x, 0.0, o.z]) })?;
        da.boden.push((mesh, i, material, texture));
    }
    Ok(())
}

/// one building by itself in a stage (its meshes as a square of the game has them)
fn einzeln(k: &mut Bank, w: &Welt, toene: &Toene, da: &mut Da, (o, nr): (usize, usize), stufe: Stufe, schaden: Option<&str>) -> gpu::Result<()> {
    da.fort(k)?;
    let ort = &w.l.orte[o];
    let h = &ort.bestand.haeuser[nr];
    let um = [(ort.x + h.x) as f64, (ort.z + h.z) as f64];
    let mut bp = Bauplatz::sparsam(um, if stufe == Stufe::Nah { zellen::KLEIN[0] } else { zellen::KLEIN[1] });
    let land = game2_core::flugplatz::Land(w.l);
    da.lampen = match schaden.filter(|_| game2_core::zerstoerung::werk::bricht(land, (o as u16, nr as u32))) {
        Some(was) => crate::t_truemmer::hinstellen(w, &mut bp, (o as u16, nr as u32), was, stufe),
        None => {
            haeuser::haus(w, &mut bp, o, nr, stufe);
            Vec::new()
        }
    };
    let mut v = Vec::new();
    bp.teile.retain(|t| !t.1.3.is_empty());
    for t in &mut bp.teile {
        crate::bild_weite::richten(&mut t.1);
    }
    for (stoff, m) in &stoffe::buendeln(bp.teile) {
        da.punkte[0] += m.0.len();
        let mesh = netz_hin(&mut k.r, m)?;
        v.push((mesh, k.s.add(Instance { mesh, material: k.stoffe[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([um[0], 0.0, um[1]]) })?));
    }
    da.netze.insert((0, 0, 0), v);
    let auge = Vec3::new(um[0], 0.0, um[1]);
    boden(k, w, toene, da, auge, &[0.0625, 0.25, 1.0])
}

/// `--schau`: buildings of a kind, as different from each other as there are, each from several sides
fn schau(l: &'static landstrich::Landstrich) -> Vec<Ansicht> {
    let zahl = |n: &str, d: f64| crate::arg(n).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (je, wurf) = (zahl("--je", 1.0) as usize, zahl("--wurf", 1.0) as u32);
    let ruinen = crate::arg("--ruinen").is_some();
    let seiten = crate::arg("--seiten").unwrap_or_else(|| String::from(if ruinen { "luft" } else { "vorn,hinten,luft" }));
    let wahl = crate::arg("--schau").unwrap_or_else(|| String::from(crate::t_truemmer::ARTEN));
    // (`--ort`: in one place only; `--umgebung`: with all that stands round it)
    let wo = crate::arg("--ort").map(|w| w.to_lowercase());
    let allein = !crate::flag("--umgebung");
    let mut arten: Vec<String> = wahl.split(',').map(String::from).collect();
    let name = |a: landstrich::typen::Hausart| format!("{a:?}").to_lowercase();
    if wahl == "alle" {
        const SCHLICHT: [&str; 13] = ["wohnhaus", "doppelhaus", "reihenhaus", "stadthaus", "villa", "mehrfamilienhaus", "zeile", "punkthaus", "plattenbau", "schuppen", "garage", "laden", "bauernhaus"];
        arten = l.orte.iter().flat_map(|o| &o.bestand.haeuser).map(|h| h.art).collect::<alloc::collections::BTreeSet<_>>().into_iter().map(name).filter(|n| !SCHLICHT.contains(&n.as_str())).collect();
    }
    let mut aus = Vec::new();
    if crate::flag("--neue-tueren") {
        crate::t_truemmer::neue_tueren(game2_core::flugplatz::Land(l));
        return aus;
    }
    for was in &arten {
        // (KIND or KIND/what must stand in its wings' description)
        let (was, muss) = was.split_once('/').unwrap_or((was.as_str(), ""));
        // (or a certain one: PLACE_NUMBER)
        let genau = was.split_once('_').and_then(|(o, n)| Some((o.parse::<usize>().ok()?, n.parse::<usize>().ok()?)));
        let mut v: Vec<(f32, usize, usize, String)> = Vec::new();
        for (o, ort) in l.orte.iter().enumerate().filter(|o| wo.as_deref().is_none_or(|w| o.1.name.to_lowercase().contains(w))) {
            for (nr, h) in ort.bestand.haeuser.iter().enumerate().filter(|h| name(h.1.art) == was || genau == Some((o, h.0)) || was == "baustelle" && landstrich::rohbau::Stand::von(h.1.art, &ort.bestand.teile(h.1)[0]).is_some() || was == "kaputt" && landstrich::ruinen::steht_offen(h.1.art, &ort.bestand.teile(h.1)[0]) || was == "geruest" && landstrich::rohbau::geruest_am_haus(&ort.bestand.teile(h.1)[0]).iter().any(|a| *a > 0.0)) {
                let t = ort.bestand.teile(h);
                let art = format!("{}{:?}{:?}{:?}{}", t.len(), landstrich::rohbau::Stand::von(h.art, &t[0]), t[0].dach, t[0].fassade, t.last().map_or(String::new(), |t| format!("{:?}{}", t.dach, t.merkmale >> 14)));
                if muss.is_empty() || format!("{t:?}").to_lowercase().contains(muss) || art.to_lowercase().contains(muss) {
                    v.push((haeuser::form::wuerfel((o * 7919 + nr) as u32, wurf), o, nr, art));
                }
            }
        }
        v.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        // (each form once before any comes twice)
        let mut da: BTreeMap<String, usize> = BTreeMap::new();
        let mut v: Vec<(usize, usize, usize)> = v.into_iter().map(|q| { let n = da.entry(q.3).or_default(); *n += 1; (*n, q.1, q.2) }).collect();
        v.sort_by_key(|q| q.0);
        for (i, &(_, o, nr)) in v.iter().take(je).enumerate() {
            let ort = &l.orte[o];
            let h = &ort.bestand.haeuser[nr];
            let t = ort.bestand.teile(h);
            let hoch = t.iter().map(|t| t.first()).fold(3.0f32, f32::max) as f64;
            let r = (h.r as f64).max(2.5);
            let hin = t[0].hin;
            let m = ((ort.x + h.x) as f64, (ort.z + h.z) as f64);
            let y = |x: f64, z: f64| l.hoehe(x as f32, z as f32) as f64;
            for s in seiten.split(',') {
                // (from a place of its own: u;v;h;to u;v;h in the first wing's frame)
                if let Some(z) = s.strip_prefix("auge:") {
                    let z: Vec<f32> = z.split(';').filter_map(|z| z.parse().ok()).collect();
                    if let [a, b, h, c, d, e] = z[..] {
                        let w = game2_core::zerstoerung::werk::Werk::neu(game2_core::flugplatz::Land(l), (o as u16, nr as u32));
                        let ort = |u: f32, v: f32, h: f32| Vec3::new(w.null.x + (t[0].x - t[0].hin.1 * u + t[0].hin.0 * v) as f64, w.null.y + h as f64, w.null.z + (t[0].z + t[0].hin.0 * u + t[0].hin.1 * v) as f64);
                        aus.push((format!("{was}_{i:02}_auge{}", aus.len()), ort(a, b, h), ort(c, d, e), 78.0, allein.then_some((o, nr))));
                    }
                    continue;
                }
                if s == "raeume" {
                    // (each of its rooms from a corner nothing stands in)
                    let w = game2_core::zerstoerung::werk::Werk::neu(game2_core::flugplatz::Land(l), (o as u16, nr as u32));
                    // (`--raeume 3,48`: only these)
                    let nur: Option<Vec<usize>> = crate::arg("--raeume").map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect());
                    for (k, q) in w.a.raeume.iter().enumerate().filter(|q| nur.as_ref().is_none_or(|n| n.contains(&q.0))) {
                        let t = &w.trakte[q.trakt as usize];
                        let ort = |u: f32, v: f32| (w.null.x + (t.x - t.hin.1 * u + t.hin.0 * v) as f64, w.null.z + (t.z + t.hin.0 * u + t.hin.1 * v) as f64);
                        let rand = |lo: f32, hi: f32, ende: bool| { let d = (0.3 * (hi - lo)).min(0.45); if ende { hi - d } else { lo + d } };
                        let frei = |n: &usize| {
                            let p = ort(rand(q.von.0, q.bis.0, n & 1 == 1), rand(q.von.1, q.bis.1, n & 2 == 2));
                            w.a.moebel.iter().filter(|m| m.raum as usize == k).map(|m| { let r = m.halb[0].max(m.halb[2]) as f64; let d = (p.0 - w.null.x - m.ort[0] as f64, p.1 - w.null.z - m.ort[2] as f64); if (d.0 * d.0 + d.1 * d.1) < (r + 0.25) * (r + 0.25) { 1 } else { 0 } }).sum::<i32>()
                        };
                        let n = (0..4usize).min_by_key(frei).unwrap_or(0);
                        let (von, nach) = (ort(rand(q.von.0, q.bis.0, n & 1 == 1), rand(q.von.1, q.bis.1, n & 2 == 2)), ort(rand(q.von.0, q.bis.0, n & 1 == 0), rand(q.von.1, q.bis.1, n & 2 == 0)));
                        let h = w.null.y + q.unten as f64;
                        aus.push((format!("{was}_{i:02}_raum{k:02}_{:?}", q.art).to_lowercase(), Vec3::new(von.0, h + 1.70, von.1), Vec3::new(nach.0, h + 0.95, nach.1), 80.0, allein.then_some((o, nr))));
                    }
                    continue;
                }
                // (from which side: degrees off its front, how high the eye as a share of its height)
                let (grad, oben) = match s { "vorn" => (-32.0f64, 0.0), "gerade" => (0.0, 0.25), "rechts" => (62.0, 0.0), "hinten" => (152.0, 0.6), "luft" => (38.0, 1.9), "oben" => (-140.0, 2.6), "turm" => (-25.0, 0.72), "turmvorn" => (-6.0, 0.80), "flug" => (40.0, 0.0), "tuer" | "flanke" | "ecke" | "innen" | "oben_innen" => (0.0, 0.0), _ => continue };
                let (si, co) = physics::math::sincos(grad * core::f64::consts::PI / 180.0);
                let d = (hin.0 as f64 * co - hin.1 as f64 * si, hin.1 as f64 * co + hin.0 as f64 * si);
                // (close by: its door from the ground, a long wall from its yard, a corner)
                if s == "flug" {
                    // (35 m up, as one flies over it)
                    let von = (m.0 + d.0 * 26.0, m.1 + d.1 * 26.0);
                    aus.push((format!("{was}_{i:02}_{s}"), Vec3::new(von.0, y(m.0, m.1) + 35.0, von.1), Vec3::new(m.0, y(m.0, m.1), m.1), 62.0, allein.then_some((o, nr))));
                    continue;
                }
                if matches!(s, "innen" | "oben_innen") {
                    // (a man in it: on the ground floor, on the highest one)
                    let q = &t[0];
                    let (a, b) = (0.5 * q.breit as f64, 0.5 * q.tief as f64);
                    let ort = |u: f64, v: f64| (ort.x as f64 + q.x as f64 - q.hin.1 as f64 * u + q.hin.0 as f64 * v, ort.z as f64 + q.z as f64 + q.hin.0 as f64 * u + q.hin.1 as f64 * v);
                    let (von, nach) = (ort(0.72 * a, 0.70 * b), ort(-0.8 * a, -0.35 * b));
                    let boden = y(m.0, m.1) + 0.3 + if s == "innen" { 0.0 } else { (q.geschosse.max(1) - 1) as f64 * (q.traufe() / q.geschosse.max(1) as f32) as f64 };
                    aus.push((format!("{was}_{i:02}_{s}"), Vec3::new(von.0, boden + 1.65, von.1), Vec3::new(nach.0, boden + 1.25, nach.1), 72.0, allein.then_some((o, nr))));
                    continue;
                }
                if matches!(s, "tuer" | "flanke" | "ecke") {
                    let q = t.iter().rfind(|t| t.hat(landstrich::typen::merkmal::TUER) && !t.hat(landstrich::typen::merkmal::RUND) && s == "tuer").unwrap_or(&t[0]);
                    let (a, b) = (0.5 * q.breit as f64, 0.5 * q.tief as f64);
                    let ort = |u: f64, v: f64| (ort.x as f64 + q.x as f64 - q.hin.1 as f64 * u + q.hin.0 as f64 * v, ort.z as f64 + q.z as f64 + q.hin.0 as f64 * u + q.hin.1 as f64 * v);
                    let (von, nach, h) = match s { "tuer" => (ort(3.2, b + 7.5), ort(0.0, b), 2.4), "flanke" => (ort(a + 6.5, 0.1 * b - 3.0), ort(a, 0.1 * b + 1.5), 0.42 * q.first() as f64), _ => (ort(a + 5.0, b + 5.0), ort(a, b), 2.6) };
                    aus.push((format!("{was}_{i:02}_{s}"), Vec3::new(von.0, y(von.0, von.1) + 1.7, von.1), Vec3::new(nach.0, y(m.0, m.1) + h, nach.1), 62.0, allein.then_some((o, nr))));
                    continue;
                }
                // (its top close by: --seiten turm)
                let weit = if matches!(s, "turm" | "turmvorn") { 0.62 * hoch + 8.0 } else { (1.55 * r + 3.0).max(1.30 * hoch + 3.0) };
                let von = (m.0 + d.0 * weit, m.1 + d.1 * weit);
                let auge = if oben == 0.0 { y(von.0, von.1) + 1.9 } else { y(m.0, m.1) + oben * hoch.max(0.55 * r) + 2.0 };
                let ziel = y(m.0, m.1) + hoch * match s { "turm" | "turmvorn" => 0.72, "luft" | "oben" => 0.32, _ => 0.44 };
                aus.push((format!("{was}_{i:02}_{s}"), Vec3::new(von.0, auge, von.1), Vec3::new(m.0, ziel, m.1), 52.0, allein.then_some((o, nr))));
            }
            crate::out(&format!("  {was}_{i:02}: {}, Haus {nr} bei {:.0}, {:.0}: {}\n", ort.name, m.0, m.1, t.iter().map(|t| format!("[{:.1}x{:.1} ab {:.1} {}x{:.1} {:?}+{:.1} {:?}{} d{} m{:x}]", t.breit, t.tief, t.ab, t.geschosse, t.hoch, t.dach, t.dachhoch, t.fassade, t.farbe, t.dachfarbe, t.merkmale)).collect::<Vec<_>>().join(" ")));
        }
    }
    aus
}

/// a view: its name, from where, to where, how wide (degrees), of one building alone
type Ansicht = (String, Vec3, Vec3, f64, Option<(usize, usize)>);

pub fn lauf(dir: &str) -> i32 {
    match machen(dir.trim_end_matches(['/', '\\'])) {
        Ok(n) => i32::from(n > 0),
        Err(e) => {
            out(&format!("game2 --hausbild: {e}\n"));
            1
        }
    }
}

/// a picture made smaller: `je` x `je` of its places to one
pub(crate) fn kleiner(px: &[u8], b: usize, h: usize, je: usize) -> Vec<u8> {
    let (nb, nh) = (b / je, h / je);
    (0..nb * nh * 4).map(|i| { let (x, y, c) = (i / 4 % nb, i / 4 / nb, i % 4); (0..je * je).map(|q| px[((y * je + q / je) * b + x * je + q % je) * 4 + c] as u32).sum::<u32>() / (je * je) as u32 }).map(|v| v as u8).collect()
}

/// `--vor`: a building's front from the ground
fn davor(l: &'static landstrich::Landstrich, was: &str) -> Vec<Ansicht> {
    let zahl = |n: &str, d: f32| crate::arg(n).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (weit, je, wurf) = (zahl("--weit", 14.0), zahl("--je", 1.0) as usize, zahl("--wurf", 1.0) as u32);
    let mut v = Vec::new();
    for (o, ort) in l.orte.iter().enumerate() {
        for (h, haus) in ort.bestand.haeuser.iter().enumerate().filter(|h| format!("{:?}", h.1.art).to_lowercase() == was) {
            let Some(t) = ort.bestand.teile(haus).iter().max_by(|a, b| (a.breit * a.first()).total_cmp(&(b.breit * b.first()))) else { continue };
            v.push((crate::bild_land::haeuser::form::wuerfel((o * 7919 + h) as u32, wurf), (ort.x + t.x, ort.z + t.z), t.hin, t.tief, t.first()));
        }
        // (or a thing of its yards and squares: --vor hochbeet --weit 2)
        for (h, d) in ort.bestand.dinge.iter().enumerate().filter(|d| format!("{:?}", d.1.art).to_lowercase() == was) {
            v.push((crate::bild_land::haeuser::form::wuerfel((o * 7919 + h) as u32, wurf), (ort.x + d.x, ort.z + d.z), d.hin, 0.8, 1.2));
        }
    }
    v.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut aus = Vec::new();
    for (_, m, hin, tief, hoch) in v {
        let seit = 0.45 * weit;
        let von = (m.0 + hin.0 * (0.5 * tief + weit) - hin.1 * seit, m.1 + hin.1 * (0.5 * tief + weit) + hin.0 * seit);
        let nach = (m.0 + hin.0 * 0.5 * tief, m.1 + hin.1 * 0.5 * tief);
        let frei = (0..12).all(|i| { let s = i as f32 / 12.0 * 0.94; l.dach(von.0 + (nach.0 - von.0) * s, von.1 + (nach.1 - von.1) * s) == 0.0 });
        if !frei || l.wasser.nass(von.0, von.1, 0.5) {
            continue;
        }
        let y = |p: (f32, f32)| l.hoehe(p.0, p.1) as f64;
        aus.push((format!("{was}_{:02}", aus.len()), Vec3::new(von.0 as f64, y(von) + 1.9, von.1 as f64), Vec3::new(nach.0 as f64, y(nach) + (0.40 * hoch).min(0.42 * weit) as f64, nach.1 as f64), 66.0, None));
        if aus.len() >= je {
            break;
        }
    }
    aus
}

/// `--tafeln`: the painted sheets themselves (windows, their normals, the rooms), over grey where they are open
fn tafeln(dir: &str) -> u32 {
    let mut schlecht = 0;
    for (name, t) in ["fenster", "innen"].iter().zip(crate::bild_land::haeuser::fensterstoffe()) {
        let ueber: Vec<u8> = t.rgba.chunks_exact(4).flat_map(|p| { let g = |v: u8| (v as u32 + 150 * (255 - p[3] as u32) / 255).min(255) as u8; [g(p[2]), g(p[1]), g(p[0]), 255] }).collect();
        schlecht += u32::from(!crate::bilder::speichern(dir, name, &ueber, t.n as u32, t.n as u32));
        if let Some((n, q)) = &t.relief {
            let q: Vec<u8> = q.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            schlecht += u32::from(!crate::bilder::speichern(dir, &format!("{name}_relief"), &q, *n as u32, *n as u32));
        }
    }
    schlecht
}

fn machen(dir: &str) -> Result<u32, String> {
    if crate::flag("--tafeln") {
        return Ok(tafeln(dir));
    }
    let seed = crate::arg("--landstrich").and_then(|s| s.parse().ok()).unwrap_or(crate::app::SAMEN);
    let l = crate::app::landstrich(seed).0;
    if let Some(was) = crate::arg("--aufgeschnitten") {
        return Ok(crate::t_grundriss::bogen(l, dir, &was));
    }
    let t0 = plat::time_us();
    let w = Welt::neu(l);
    let v = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(STOFFE.len(), &|n, _| {
        let t = STOFFE[n]();
        v.lock().push((n, t));
    });
    let mut v = core::mem::take(&mut *v.lock());
    v.sort_unstable_by_key(|v| v.0);
    let texturen: Vec<Vec<Stoffbild>> = v.into_iter().map(|v| v.1).collect();
    let toene = Toene::neu(&texturen);
    out(&format!("  gemalt nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    let zeiten: Vec<Tageszeit> = crate::arg("--zeit").map(|z| z.split(',').filter_map(Tageszeit::aus).collect()).unwrap_or_else(|| alloc::vec![Tageszeit::Morgen]);
    let wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Quellwolken);
    let mut alle: Vec<Ansicht> = Vec::new();
    let mut liegt = alloc::collections::BTreeSet::new();
    if let Some(b) = crate::arg("--beschuss") {
        let land = game2_core::flugplatz::Land(l);
        let reihe = Some(b.clone()).filter(|b| b.starts_with(char::is_alphabetic));
        let mut b = b.split(',').filter_map(|b| b.parse::<f64>().ok());
        let (soll, weit) = (b.next().unwrap_or(0.5), b.next().unwrap_or(260.0));
        let mut m = crate::t_truemmer::stadtmitte(land);
        let mut z = game2_core::zerstoerung::Zerstoerung::default();
        let t = plat::time_us();
        if let Some(was) = reihe {
            m = crate::t_schutt::reihe(&mut z, land, &was).ok_or("kein solcher Boden")?;
        } else {
            crate::t_truemmer::beschuss_stadt(&mut z, land, m, weit, soll);
        }
        out(&format!("  {:.1} s gerechnet: {}\n", (plat::time_us() - t) as f64 / 1e6, crate::t_schutt::stand(&z)));
        liegt = crate::t_schutt::stellen(&w, &z);
        let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
        if crate::arg("--blicke").is_none() {
            alle.extend(crate::t_schutt::ansichten(land, &z, m, weit).into_iter().filter(|a| nur.as_ref().is_none_or(|n| n.iter().any(|n| a.0.starts_with(n.as_str())))).map(|a| (a.0, a.1, a.2, a.3, None)));
        }
    }
    if let Some(b) = crate::arg("--blicke") {
        // (--mitte: from the middle of the largest city)
        let m = if crate::flag("--mitte") { crate::t_truemmer::stadtmitte(game2_core::flugplatz::Land(l)) } else { [0.0; 2] };
        let hoch = |x: f64, z: f64, y: f64| { let (x, z) = (m[0] + x, m[1] + z); Vec3::new(x, l.hoehe(x as f32, z as f32) as f64 + y, z) };
        for b in b.split(';') {
            let Some((name, z)) = b.split_once(':') else { continue };
            let z: Vec<f64> = z.split(',').filter_map(|z| z.parse().ok()).collect();
            if let [x, z, h, u, v, w] = z[..] {
                alle.push((String::from(name), hoch(x, z, h), hoch(u, v, w), 60.0, None));
            }
        }
    }
    if crate::flag("--rundgang") {
        alle.extend(crate::t_rundgang::ansichten(l).into_iter().map(|a| (a.0, a.1, a.2, a.3, None)));
    }
    if let Some(k) = crate::arg("--vor") {
        alle.extend(k.split(',').flat_map(|k| davor(l, k)));
    }
    let ruinen = crate::arg("--ruinen").is_some();
    if crate::arg("--schau").is_some() || ruinen {
        alle.extend(schau(l));
    }
    // (each building once for every damage, its views together)
    let mut schaeden: Vec<Option<String>> = alloc::vec![None; alle.len()];
    if let Some(d) = crate::arg("--schaden").or_else(|| ruinen.then(|| String::from(crate::t_truemmer::STUFEN))) {
        let ohne = core::mem::take(&mut alle);
        schaeden.clear();
        let mut i = 0;
        while i < ohne.len() {
            let e = (i + 1..ohne.len()).find(|k| ohne[*k].4 != ohne[i].4 || ohne[i].4.is_none()).unwrap_or(ohne.len());
            for (n, d) in d.split(',').enumerate() {
                for a in &ohne[i..e] {
                    let mut a = a.clone();
                    a.0 = format!("{}_s{n}", a.0);
                    schaeden.push(a.4.map(|_| String::from(d)));
                    alle.push(a);
                }
            }
            i = e;
        }
    }
    let stufe = match crate::arg("--stufe").as_deref() { Some("mittel") => Stufe::Mittel, Some("weit") => Stufe::Weit, Some("fern") => Stufe::Fern, _ => Stufe::Nah };
    let (b, h) = crate::arg("--res").and_then(|r| r.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((1280, 720));
    let fahrt: Option<f64> = crate::arg("--fahrt").and_then(|f| f.parse().ok());
    let mut schlecht = 0;
    let je = (b as usize / 640).max(1);
    let mut klein: Vec<Vec<u8>> = Vec::new();
    for &zeit in &zeiten {
        let mut k = Bank::neu(b, h, &texturen, zeit, wetter)?;
        let mut da = Da { platt: liegt.clone(), autos: Some(autos::Netze::neu(&mut k.r, crate::arg("--munster").as_deref()).map_err(fehler)?), ..Da::default() };
        for (nr, (name, von, nach, fov, haus)) in alle.iter().enumerate() {
            let t = plat::time_us();
            let name = if zeiten.len() > 1 { format!("{name}_{}", zeit.kurz()) } else { name.clone() };
            let fov = fov * core::f64::consts::PI / 180.0;
            let schritte = if fahrt.is_some() { crate::arg("--schritte").and_then(|s| s.parse::<usize>().ok()).unwrap_or(8).max(2) } else { 1 };
            for s in 0..schritte {
                let hin = (*nach - *von).normalize_or_zero() * (fahrt.unwrap_or(0.0) * s as f64 / (schritte.max(2) - 1) as f64);
                let (von, nach) = (*von + hin, *nach + hin);
                match haus {
                    // (it stands there already)
                    Some(_) if nr > 0 && alle[nr - 1].4 == *haus && schaeden[nr - 1] == schaeden[nr] => {}
                    Some(h) => einzeln(&mut k, &w, &toene, &mut da, *h, stufe, schaeden[nr].as_deref()).map_err(fehler)?,
                    None => aufstellen(&mut k, &w, &toene, &mut da, von).map_err(fehler)?,
                }
                // (the lamps of its rooms, as many as the game lights)
                let mut l = da.lampen.clone();
                l.retain(|_| haus.is_some() && crate::bild_munster::fensterlicht(zeit) > 0.0);
                l.sort_unstable_by(|a, b| (Vec3::new(a[0], a[1], a[2]) - von).length().total_cmp(&(Vec3::new(b[0], b[1], b[2]) - von).length()));
                l.truncate(10);
                k.s.set_lights(&l.into_iter().map(crate::bild_munster::lampenlicht).collect::<Vec<_>>()).map_err(fehler)?;
                let px = k.bild(von, nach, fov)?;
                let name = if fahrt.is_some() { format!("{name}_{s:02}") } else { name.clone() };
                if !crate::flag("--nur-bogen") {
                    schlecht += u32::from(!crate::bilder::speichern(dir, &name, &px, b, h));
                }
                klein.push(kleiner(&px, b as usize, h as usize, je));
                if crate::flag("--messen") {
                    k.messen(&name, von, nach, fov)?;
                }
            }
            out(&format!("  {name}: --blicke {name}:{:.1},{:.1},{:.1},{:.1},{:.1},{:.1}; {:.1} s; Tausend Punkte: nah {}, Mitte {}, Wege {}\n", von.x, von.z, von.y - l.hoehe(von.x as f32, von.z as f32) as f64, nach.x, nach.z, nach.y - l.hoehe(nach.x as f32, nach.z as f32) as f64, (plat::time_us() - t) as f64 / 1e6, da.punkte[0] / 1000, da.punkte[1] / 1000, da.punkte[2] / 1000));
        }
        da.fort(&mut k).map_err(fehler)?;
    }
    if let Some(n) = crate::arg("--bogen").or_else(|| ruinen.then(|| String::from("5"))).and_then(|n| n.parse::<usize>().ok()).filter(|n| *n > 0 && !klein.is_empty()) {
        let (kb, kh) = (b as usize / je, h as usize / je);
        let zeilen = crate::arg("--zeilen").and_then(|n| n.parse::<usize>().ok()).unwrap_or(usize::MAX / n).max(1);
        let name = crate::arg("--name").unwrap_or_else(|| format!("bogen_{seed}"));
        let blaetter = klein.len().div_ceil(n * zeilen);
        for (nr, klein) in klein.chunks(n * zeilen).enumerate() {
            let (gb, gh) = (n * (kb + 4), klein.len().div_ceil(n) * (kh + 4));
            let mut z = alloc::vec![255u8; gb * gh * 4];
            for (i, q) in klein.iter().enumerate() {
                for y in 0..kh {
                    let o = ((i / n * (kh + 4) + y) * gb + i % n * (kb + 4)) * 4;
                    z[o..o + kb * 4].copy_from_slice(&q[y * kb * 4..(y + 1) * kb * 4]);
                }
            }
            schlecht += u32::from(!crate::bilder::speichern(dir, &if blaetter > 1 { format!("{name}_{nr:02}") } else { name.clone() }, &z, gb as u32, gh as u32));
        }
    }
    Ok(schlecht)
}
