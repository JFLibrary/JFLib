// t_hausbild -- the region's places on the graphics card without the rest of the game: game2 --hausbild DIR --landstrich SEED [--rundgang with its switches |
// --blicke NAME:x,z,h,x,z,h;.. | --vor KIND,.. [--weit 14] [--je 1] [--wurf 1]] [--zeit abend] [--wetter bedeckt] [--res 1280x720] [--messen [teile]] [--fahrt METRES] [--ohne-dinge]
//
// [--munster WORLD]: with the world's cars, else there are none
//
// The buildings' own meshes and materials (bild_land/haeuser) as the game draws them, its sky, its light, its anti-aliasing; the streets' meshes; the ground
// as the land's map paints it, on four plates.  No trees, no grass, no vehicles, no airfields: half a gigabyte of the card instead of five, ready in half a
// minute.  What it is for: to look at walls, windows and roofs while the card has other work, and to time them alone.
//   --vor K     before the front of a building of that kind (a Hausart in small letters), so far from it, a little aside
//   --fahrt M   each view as a strip of eight pictures (--schritte N: so many), the eye going M metres towards what it looks at (how the stages change)
//   --bogen N   all pictures on one sheet as well, N side by side, 640 wide each (bogen_SEED.png)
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
use crate::bild_land::haeuser::{dinge, modelle, stoffe, zellen};
use crate::bild_land::karte::{farben::Toene, malen as karte};
use crate::bild_land::{netz_hin, werkstoffe, Stoff, Stoffbild, Wann, Welt, KACHEL, STOFFE};
use crate::luft::{licht, Ort, Tageszeit, Wetter};
use crate::out;

fn fehler(e: gpu::GpuError) -> String {
    format!("{e}")
}

struct Bank {
    dev: Device,
    r: Renderer,
    s: Scene,
    farbe: Texture,
    rb: Buffer,
    stride: u32,
    benutzt: bool,
    b: u32,
    h: u32,
    stoffe: Vec<Vec<MaterialId>>,
}

impl Bank {
    fn neu(b: u32, h: u32, texturen: &[Vec<Stoffbild>], zeit: Tageszeit, wetter: Wetter) -> Result<Bank, String> {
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
            d.material.emissive = [crate::bild_munster::fensterlicht(zeit); 3];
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
        self.dev.wait(id, 20_000_000_000).map_err(fehler)?;
        match zeit {
            Some(t) => { let v = t.read_ms(0, 2).map_err(fehler)?; Ok(v[1] - v[0]) }
            None => Ok(0.0),
        }
    }

    /// the picture after the anti-aliasing over time has settled
    fn bild(&mut self, von: Vec3, nach: Vec3, fov: f64) -> Result<Vec<u8>, String> {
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
    // ---- the places' cells, the streets
    type Fertig = (Zelle, [f64; 2], Vec<zellen::Teil>, Vec<modelle::Stelle>);
    let zz: SpinLock<Vec<Fertig>> = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(nah.len() + km.len() + wege.len(), &|n, _| {
        if n < nah.len() {
            let c = zellen::nah_malen(w, nah[n]);
            zz.lock().push(((0, nah[n].0, nah[n].1), c.0, stoffe::buendeln(c.1), c.2));
        } else if n < nah.len() + km.len() {
            let (i, j) = km[n - nah.len()];
            for (z, um, teile, stellen) in zellen::mitte_malen(w, i, j) {
                let teile = if nah.contains(&z) { Vec::new() } else { teile };
                zz.lock().push(((1, z.0, z.1), um, stoffe::buendeln(teile), stellen));
            }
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
        for st in stellen.iter().filter(|s| s.was.0 < 100 && !ohne) {
            let ort = Vec3::new(um[0] + st.ort[0] as f64, st.ort[1] as f64, um[1] + st.ort[2] as f64);
            if (ort - o).length() > 400.0 {
                continue;
            }
            if st.was.0 >= modelle::AUTO {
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
                v.push((mesh, k.s.add(Instance { mesh, material: k.stoffe[stoff.0 as usize][stoff.1 as usize], transform: modelle::lage(um, st, modelle::Zustand::Steht) })?));
            }
        }
        da.netze.insert(z, v);
    }
    // ---- the ground: four plates, each with the map's picture of it, a hole where the finer one lies
    let mut innen: Option<[f64; 4]> = None;
    for je in [0.0625f64, 0.25, 1.0, 4.0] {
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
        let punkte: Vec<[f32; 3]> = (0..=G * (G + 2)).map(|n| { let (x, z) = (x0 + weit * (n % (G + 1)) as f64 / G as f64, z0 + weit * (n / (G + 1)) as f64 / G as f64); [(x - o.x) as f32, w.l.hoehe(x as f32, z as f32) - 0.02 * je as f32, (z - o.z) as f32] }).collect();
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
        let mesh = k.r.add_mesh(&MeshData { positions: &punkte, normals: &alloc::vec![[0.0, 1.0, 0.0]; punkte.len()], uvs: &uv, indices: &index })?;
        let i = k.s.add(Instance { mesh, material, transform: Transform::at([o.x, 0.0, o.z]) })?;
        da.boden.push((mesh, i, material, texture));
    }
    Ok(())
}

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
fn kleiner(px: &[u8], b: usize, h: usize, je: usize) -> Vec<u8> {
    let (nb, nh) = (b / je, h / je);
    (0..nb * nh * 4).map(|i| { let (x, y, c) = (i / 4 % nb, i / 4 / nb, i % 4); (0..je * je).map(|q| px[((y * je + q / je) * b + x * je + q % je) * 4 + c] as u32).sum::<u32>() / (je * je) as u32 }).map(|v| v as u8).collect()
}

/// `--vor`: a building's front from the ground
fn davor(l: &'static landstrich::Landstrich, was: &str) -> Vec<(String, Vec3, Vec3, f64)> {
    let zahl = |n: &str, d: f32| crate::arg(n).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (weit, je, wurf) = (zahl("--weit", 14.0), zahl("--je", 1.0) as usize, zahl("--wurf", 1.0) as u32);
    let mut v = Vec::new();
    for (o, ort) in l.orte.iter().enumerate() {
        for (h, haus) in ort.bestand.haeuser.iter().enumerate().filter(|h| format!("{:?}", h.1.art).to_lowercase() == was) {
            let Some(t) = ort.bestand.teile(haus).iter().max_by(|a, b| (a.breit * a.first()).total_cmp(&(b.breit * b.first()))) else { continue };
            v.push((crate::bild_land::haeuser::form::wuerfel((o * 7919 + h) as u32, wurf), (ort.x + t.x, ort.z + t.z), t.hin, t.tief, t.first()));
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
        aus.push((format!("{was}_{:02}", aus.len()), Vec3::new(von.0 as f64, y(von) + 1.9, von.1 as f64), Vec3::new(nach.0 as f64, y(nach) + (0.40 * hoch).min(0.42 * weit) as f64, nach.1 as f64), 66.0));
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
    let mut alle: Vec<(String, Vec3, Vec3, f64)> = Vec::new();
    if let Some(b) = crate::arg("--blicke") {
        let hoch = |x: f64, z: f64, y: f64| Vec3::new(x, l.hoehe(x as f32, z as f32) as f64 + y, z);
        for b in b.split(';') {
            let Some((name, z)) = b.split_once(':') else { continue };
            let z: Vec<f64> = z.split(',').filter_map(|z| z.parse().ok()).collect();
            if let [x, z, h, u, v, w] = z[..] {
                alle.push((String::from(name), hoch(x, z, h), hoch(u, v, w), 60.0));
            }
        }
    }
    if crate::flag("--rundgang") {
        alle.extend(crate::t_rundgang::ansichten(l));
    }
    if let Some(k) = crate::arg("--vor") {
        alle.extend(k.split(',').flat_map(|k| davor(l, k)));
    }
    let (b, h) = crate::arg("--res").and_then(|r| r.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((1280, 720));
    let fahrt: Option<f64> = crate::arg("--fahrt").and_then(|f| f.parse().ok());
    let mut schlecht = 0;
    let je = (b as usize / 640).max(1);
    let mut klein: Vec<Vec<u8>> = Vec::new();
    for &zeit in &zeiten {
        let mut k = Bank::neu(b, h, &texturen, zeit, wetter)?;
        let mut da = Da { autos: Some(autos::Netze::neu(&mut k.r, crate::arg("--munster").as_deref()).map_err(fehler)?), ..Da::default() };
        for (name, von, nach, fov) in &alle {
            let t = plat::time_us();
            let name = if zeiten.len() > 1 { format!("{name}_{}", zeit.kurz()) } else { name.clone() };
            let fov = fov * core::f64::consts::PI / 180.0;
            let schritte = if fahrt.is_some() { crate::arg("--schritte").and_then(|s| s.parse::<usize>().ok()).unwrap_or(8).max(2) } else { 1 };
            for s in 0..schritte {
                let hin = (*nach - *von).normalize_or_zero() * (fahrt.unwrap_or(0.0) * s as f64 / (schritte.max(2) - 1) as f64);
                let (von, nach) = (*von + hin, *nach + hin);
                aufstellen(&mut k, &w, &toene, &mut da, von).map_err(fehler)?;
                let px = k.bild(von, nach, fov)?;
                let name = if fahrt.is_some() { format!("{name}_{s:02}") } else { name.clone() };
                schlecht += u32::from(!crate::bilder::speichern(dir, &name, &px, b, h));
                klein.push(kleiner(&px, b as usize, h as usize, je));
                if crate::flag("--messen") {
                    k.messen(&name, von, nach, fov)?;
                }
            }
            out(&format!("  {name}: --blicke {name}:{:.1},{:.1},{:.1},{:.1},{:.1},{:.1}; {:.1} s; Tausend Punkte: nah {}, Mitte {}, Wege {}\n", von.x, von.z, von.y - l.hoehe(von.x as f32, von.z as f32) as f64, nach.x, nach.z, nach.y - l.hoehe(nach.x as f32, nach.z as f32) as f64, (plat::time_us() - t) as f64 / 1e6, da.punkte[0] / 1000, da.punkte[1] / 1000, da.punkte[2] / 1000));
        }
        da.fort(&mut k).map_err(fehler)?;
    }
    if let Some(n) = crate::arg("--bogen").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n > 0 && !klein.is_empty()) {
        let (kb, kh) = (b as usize / je, h as usize / je);
        let (gb, gh) = (n * (kb + 4), klein.len().div_ceil(n) * (kh + 4));
        let mut z = alloc::vec![255u8; gb * gh * 4];
        for (i, q) in klein.iter().enumerate() {
            for y in 0..kh {
                let o = ((i / n * (kh + 4) + y) * gb + i % n * (kb + 4)) * 4;
                z[o..o + kb * 4].copy_from_slice(&q[y * kb * 4..(y + 1) * kb * 4]);
            }
        }
        schlecht += u32::from(!crate::bilder::speichern(dir, &format!("bogen_{seed}"), &z, gb as u32, gh as u32));
    }
    Ok(schlecht)
}
