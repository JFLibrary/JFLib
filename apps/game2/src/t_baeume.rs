// t_baeume -- game2 --test baeume: the region's trees (bild_land/baeume), without the world and without the region
//
//   the cards' numbers say what render3d's Leaves::cards wants; a level leaves out only what is gone where it begins
//   on the GPU: a tree against its picture where the picture takes over, a piece of a wood against the trees it is made of: as light, as green, as full
//   (SKIP without one)
//
// `Bank` is a scene of its own with the region's morning light: some trees on a plain, nothing else.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use gpu::{Access, Buffer, BufferDesc, BufferUsage, ColorAttachment, DataLayout, Device, Format, Layout, Load, MemoryKind, Texture, TextureDesc, TextureRegion, TextureUsage};
use landstrich::baeume::Wuchs;
use landstrich::typen::Baumart;
use physics::math::sincos;
use physics::Vec3;
use render3d::{Camera, Instance, InstanceId, Leaves, Material, MeshData, Quality, Renderer, RendererDesc, Scene, Transform};

use crate::bild_land::baeume::horste::{self, Kronen};
use crate::bild_land::baeume::{self, wuchs, Baeume, Vorrat, Wahl, S};

const B: u32 = 960;
const H: u32 = 540;

struct Bank {
    dev: Device,
    r: Renderer,
    s: Scene,
    farbe: Texture,
    rb: Buffer,
    stride: u32,
    benutzt: bool,
}

impl Bank {
    fn neu() -> Result<Bank, String> {
        let e = |x: gpu::GpuError| format!("{x}");
        let dev = crate::bilder::device()?;
        let mut desc = RendererDesc::new(Format::Rgba8Unorm);
        desc.compressed_textures = true;
        let mut r = Renderer::new(&dev, &desc).map_err(e)?;
        let mut s = Scene::new(&r).map_err(e)?;
        let q = Quality::of(&dev);
        crate::szene::einstellen(&mut s, &q, &crate::luft::licht(crate::luft::Ort::Land, crate::luft::Tageszeit::Morgen, crate::luft::Wetter::Klar)).map_err(e)?;
        // (no clouds over it, and no shadows: beyond the cascades there are none, and there the picture takes over)
        let mut l = crate::luft::licht(crate::luft::Ort::Land, crate::luft::Tageszeit::Morgen, crate::luft::Wetter::Klar).luft.for_class(q.class);
        l.clouds = None;
        s.set_air(Some(&l)).map_err(e)?;
        s.set_shadows(None).map_err(e)?;
        // (about as light as a tree and of another colour: what shows between the leaves neither lightens nor darkens it, and is no leaf)
        let m = r.add_material(&Material { roughness: 1.0, ..Material::color(0.17, 0.045, 0.17) }).map_err(e)?;
        let g = 6000.0f32;
        let mesh = r.add_mesh(&MeshData { positions: &[[-g, 0.0, -g], [g, 0.0, -g], [g, 0.0, g], [-g, 0.0, g]], normals: &[[0.0, 1.0, 0.0]; 4], uvs: &[[0.0; 2]; 4], indices: &[0, 2, 1, 0, 3, 2] }).map_err(e)?;
        s.add(Instance { mesh, material: m, transform: Transform::at([0.0; 3]) }).map_err(e)?;
        let stride = (B * 4).div_ceil(256) * 256;
        let farbe = dev.create_texture(&TextureDesc::d2(B, H, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC)).map_err(e)?;
        let rb = dev.create_buffer(&BufferDesc { size: stride as u64 * H as u64, usage: BufferUsage::NONE, memory: MemoryKind::Readback }).map_err(e)?;
        Ok(Bank { dev, r, s, farbe, rb, stride, benutzt: false })
    }

    /// the picture after the anti-aliasing over time has settled
    fn bild(&mut self, auge: Vec3, ziel: Vec3, fov: f64) -> gpu::Result<Vec<u8>> {
        self.s.set_temporal_cut();
        const N: u32 = 24;
        let cam = Camera::look_at([auge.x, auge.y, auge.z], [ziel.x, ziel.y, ziel.z], [0.0, 1.0, 0.0], fov, B as f64 / H as f64, 0.1, f64::INFINITY);
        for k in 0..N {
            self.r.set_size(B, H)?;
            self.s.set_camera(&cam);
            self.s.wait_slot()?;
            self.s.prepare(&mut self.r)?;
            let mut e = self.dev.encoder()?;
            let color = ColorAttachment { view: self.farbe.view(), load: Load::Clear, clear: [0.0, 0.0, 0.0, 1.0], store: true, before: if self.benutzt { Layout::CopySrc } else { Layout::Undefined }, after: Layout::CopySrc };
            self.r.record(&mut e, &self.s, color, None)?;
            if k + 1 == N {
                e.copy_texture_to_buffer(TextureRegion::mip(&self.farbe, 0), &self.rb, DataLayout { offset: 0, bytes_per_row: self.stride, rows_per_image: 0 });
                e.barrier(Access::COPY_WRITE, Access::HOST_READ);
            }
            let cmd = e.finish()?;
            let id = self.dev.queue().submit([cmd])?;
            self.s.submitted(id);
            self.benutzt = true;
            self.dev.wait(id, 20_000_000_000)?;
        }
        let mut raw = alloc::vec![0u8; self.rb.size() as usize];
        self.rb.read(0, &mut raw)?;
        Ok((0..H as usize).flat_map(|y| raw[y * self.stride as usize..y * self.stride as usize + (B * 4) as usize].iter().copied()).collect())
    }

    fn weg(&mut self, ids: &[InstanceId]) -> gpu::Result<()> {
        for i in ids {
            self.s.remove(*i)?;
        }
        Ok(())
    }
}

/// what differs from the empty picture: its mean colour, how much of the picture it is
fn mittel(img: &[u8], leer: &[u8]) -> [f64; 4] {
    let (mut s, mut n) = ([0.0f64; 3], 0.0);
    for (a, b) in img.chunks_exact(4).zip(leer.chunks_exact(4)) {
        if (0..3).map(|k| a[k].abs_diff(b[k]) as u32).sum::<u32>() > 24 {
            n += 1.0;
            for k in 0..3 {
                s[k] += a[k] as f64;
            }
        }
    }
    let m = |k: usize| s[k] / f64::max(n, 1.0);
    [m(0), m(1), m(2), n / (B * H) as f64]
}

fn hell(v: &[f64; 4]) -> f64 {
    0.3 * v[0] + 0.6 * v[1] + 0.1 * v[2]
}

/// the trees that are looked at: one of each way of growing
const PROBEN: [(S, Baumart); 9] = [
    (S::BucheFrei, Baumart::Buche), (S::EicheWald, Baumart::Eiche), (S::BirkeFrei, Baumart::Birke), (S::FichteWald, Baumart::Fichte), (S::KieferWald, Baumart::Kiefer), (S::Weide, Baumart::Weide), (S::Kopfweide, Baumart::Weide),
    (S::Apfel, Baumart::Apfel), (S::Strauch, Baumart::Strauch),
];

pub fn run(c: &mut crate::Ctx) {
    karten(c);
    if let Err(e) = gleich(c) {
        c.note(&format!("SKIP: {e}"));
    }
}

/// (from the group landstrich, which has the land) where the trees stand: whoever asks finds the same ones, none of them where it must not be
pub fn standorte(c: &mut crate::Ctx, l: &'static landstrich::Landstrich) {
    use landstrich::baeume::{einzelne, im_kasten};
    let schluessel = |b: &landstrich::baeume::Baum| (b.x.to_bits(), b.z.to_bits(), b.hoch.to_bits(), b.art as u8, b.wuchs as u8, b.wurf);
    let (mut alle, mut allein) = (0, 0);
    for n in 0..10i64 {
        let (x, z) = ((game2_core::munster::wurf(n, 50, 4711) * 170.0) as f32 * 500.0 + 1000.0, (game2_core::munster::wurf(n, 51, 4711) * 100.0) as f32 * 500.0 - 25_000.0);
        let mut ganz = Vec::new();
        im_kasten(l, [x, z, x + 500.0, z + 500.0], &mut |b| ganz.push(schluessel(&b)));
        let mut teile = Vec::new();
        for i in 0..25 {
            let (x, z) = (x + (i % 5) as f32 * 100.0, z + (i / 5) as f32 * 100.0);
            im_kasten(l, [x, z, x + 100.0, z + 100.0], &mut |b| teile.push(schluessel(&b)));
        }
        let mut fern = Vec::new();
        einzelne(l, [x, z, x + 500.0, z + 500.0], &mut |b| fern.push(schluessel(&b)));
        for v in [&mut ganz, &mut teile, &mut fern] {
            v.sort_unstable();
        }
        let fehlt = ganz.iter().filter(|b| teile.binary_search(b).is_err()).count() + teile.iter().filter(|b| ganz.binary_search(b).is_err()).count();
        c.check(fehlt == 0, || format!("bei {x}, {z} sind {fehlt} von {} Bäumen andere, je nachdem wie groß der Kasten ist", ganz.len()));
        let fremd = fern.iter().filter(|b| ganz.binary_search(b).is_err()).count();
        let frei = ganz.iter().filter(|b| b.4 == Wuchs::Frei as u8).count();
        c.check(fremd == 0 && fern.len() == frei, || format!("bei {x}, {z}: {} einzelne Bäume, {fremd} davon gibt es sonst nicht, es sollten {frei} sein", fern.len()));
        (alle, allein) = (alle + ganz.len(), allein + fern.len());
    }
    let b = landstrich::pruefen::baeume(l, &landstrich::Werk { uhr: &|| 0, melde: &|_, _| {}, viele: &|n, f| { let _ = plat::parallel_for(n, &|i, _| f(i)); }, kisten: &|k| {
        let k: Vec<rt::sync::SpinLock<Option<alloc::boxed::Box<dyn FnOnce() + Send + '_>>>> = k.into_iter().map(|f| rt::sync::SpinLock::new(Some(f))).collect();
        let _ = plat::parallel_for(k.len(), &|i, _| { let f = k[i].lock().take(); if let Some(f) = f { f() } });
    } }, 60);
    let im_land: Vec<&String> = b.fehler.iter().filter(|f| f.contains("im Land")).collect();
    c.check(im_land.is_empty(), || format!("{im_land:?}"));
    c.note(&format!("{alle} Bäume in zehn Quadraten von 500 m, {allein} davon einzeln; {}", b.zahlen.join("; ")));
    for f in b.fehler.iter().filter(|f| !f.contains("im Land")) {
        c.note(f);
    }
}

fn karten(c: &mut crate::Ctx) {
    for n in 0..baeume::ZAHL {
        let netz = baeume::modellnetz(n, 0);
        let l = &netz.laub;
        c.check(l.0.len().is_multiple_of(4) && l.3.len() == l.0.len() / 4 * 6 && l.2.len() == l.0.len(), || format!("Modell {n}: keine Karten von vier Ecken"));
        let mut falsch = 0;
        for (i, u) in l.2.iter().enumerate() {
            let (ecke, tief) = ((u[0] / 8.0) as usize, u[0] as u32 % 8);
            let rest = [u[0] - u[0] as u32 as f32, u[1] - u[1] as u32 as f32];
            falsch += usize::from(ecke != i % 4 || tief > 7 || u[1] >= wuchs::REIHEN as f32 || u[1] < 0.0 || rest[0] < 0.001 || rest[1] < 0.001 || rest[0] > 0.999 || rest[1] > 0.999 || u[1] as u32 != l.2[i - i % 4][1] as u32);
        }
        c.check(falsch == 0, || format!("Modell {n}: {falsch} Ecken sagen nicht, was sie sind"));
        c.check(l.0.iter().chain(&l.1).chain(&netz.holz[0].0).all(|p| p.iter().all(|v| v.is_finite())), || format!("Modell {n}: Punkte ohne Ort"));
        // (what a level leaves out is gone where it begins)
        for (bis, share) in baeume::STUFEN {
            let da = (bis..wuchs::REIHEN).filter(|r| Leaves::card_size(*r, share) > 0.0).count();
            c.check(da == 0, || format!("die Stufe bis {bis} beginnt bei {share}, dann sind {da} Reihen noch da"));
        }
    }
    // (as many of them as should be, and the crown as full: the cards that are left grow for those that are gone)
    let netz = baeume::modellnetz(S::BucheFrei as usize, 0);
    let flaeche = |n: &crate::bild_weite::Netz| -> f64 { (0..n.0.len()).step_by(4).map(|k| { let d = |a: usize, b: usize| { let (a, b) = (n.0[k + a], n.0[k + b]); Vec3::new((b[0] - a[0]) as f64, (b[1] - a[1]) as f64, (b[2] - a[2]) as f64) }; d(0, 1).cross(d(0, 3)).length() }).sum() };
    let ganz = flaeche(&wuchs::anteil(&netz.laub, 1.0, &Leaves::card_size));
    for share in [0.9f32, 0.7, Leaves::CARD_LEAST] {
        let f = flaeche(&wuchs::anteil(&netz.laub, share, &Leaves::card_size)) / ganz;
        c.check((0.86..1.12).contains(&f), || format!("mit {share} der Karten ist die Krone {f:.2} so groß"));
    }
}

fn gleich(c: &mut crate::Ctx) -> Result<(), String> {
    let e = |x: gpu::GpuError| format!("{x}");
    let mut w = Bank::neu()?;
    // (24 frames to a picture, some two hundred trees in each of the woods: a processor drawing them takes over a quarter of an hour)
    if w.dev.info().kind == gpu::AdapterKind::Cpu {
        return Err(format!("a software GPU: these pictures take one a quarter of an hour"));
    }
    let v = Vorrat::neu(w.r.compressed_textures());
    let b = Baeume::neu(&mut w.r, v).map_err(e)?;
    let fov = 60.0f64.to_radians();
    let mut summe = [0.0f64; 3];
    for (modell, art) in PROBEN {
        let Some(q) = b.tafel.modell(modell as usize, 0, art, 0) else { continue };
        let (netze, Some(bild)) = b.netze(&q) else { continue };
        let Some((mitte, r)) = w.r.cull_sphere(bild) else { continue };
        let weit = baeume::bild_ab(r as f32) as f64;
        // (so near that the tree fills half of the picture: the levels see it as small as it is there)
        let nah = 2.6 * r;
        for (dreh, hoch) in [(0.6f64, 0.04f64), (3.9, 0.10), (1.2, 0.70)] {
            let ((s, k), (sh, ch)) = (sincos(dreh), sincos(hoch));
            let m = Vec3::new(0.0, mitte[1], 0.0);
            let auge = m + Vec3::new(s * ch, sh, k * ch) * weit;
            let eng = 2.0 * fov * nah / weit * 0.62;
            w.s.set_lod_bias(bias(fov, eng));
            let leer = w.bild(auge, m, eng).map_err(e)?;
            let mut werte = Vec::new();
            for wie in [false, true] {
                let mut ids = Vec::new();
                let alt: Vec<_> = netze.iter().map(|m| (*m, w.r.lods(*m).to_vec(), w.r.lod_band(*m))).collect();
                if wie {
                    b.fern(&mut w.s, &q, true, &Transform::at([0.0; 3]), &mut ids).map_err(e)?;
                } else {
                    // (the model without its last level)
                    for (m, l, _) in &alt {
                        let k = l.iter().take_while(|x| x.mesh.is_some_and(|x| !w.r.is_impostor(x))).count();
                        w.r.set_lods(*m, &l[..k]).map_err(e)?;
                        w.r.set_lod_band(*m, 0.0).map_err(e)?;
                    }
                    b.nah(&mut w.s, &q, false, &Transform::at([0.0; 3]), &mut ids).map_err(e)?;
                }
                let img = w.bild(auge, m, eng).map_err(e)?;
                w.weg(&ids).map_err(e)?;
                for (m, l, k) in &alt {
                    w.r.set_lods(*m, l).map_err(e)?;
                    w.r.set_lod_band(*m, *k).map_err(e)?;
                }
                werte.push(mittel(&img, &leer));
            }
            let (a, z) = (werte[0], werte[1]);
            let (dh, dd) = (hell(&z) - hell(&a), z[3] / a[3].max(1e-9) - 1.0);
            let df = (0..3).map(|k| (z[k] - a[k] - dh).abs()).fold(0.0, f64::max);
            for (s, v) in summe.iter_mut().zip([dh.abs(), df, dd.abs()]) {
                *s += v / (3 * PROBEN.len()) as f64;
            }
            c.check(dh.abs() < 10.0 && df < 10.0 && dd.abs() < 0.20, || format!("{modell:?} aus {hoch:.2}: das Bild ist {dh:+.1} heller, {df:.1} anders gefärbt, deckt {:+.0} % mehr als das Modell", 100.0 * dd));
        }
    }
    w.s.set_lod_bias(1.0);
    c.note(&format!("Modell gegen Bild an {} Bäumen aus je drei Richtungen: Helligkeit {:.1}, Farbe {:.1} (Stufen von 255), Deckung {:.1} % im Mittel", PROBEN.len(), summe[0], summe[1], 100.0 * summe[2]));
    waelder(c, &mut w, &b).map_err(e)
}

/// a narrow view of a far tree: its levels as in a view of 60 degrees
fn bias(fov: f64, eng: f64) -> f32 {
    let t = |w: f64| { let (s, c) = sincos(0.5 * w); s / c };
    (t(eng) / t(fov)) as f32
}

/// a square of wood: its trees' pictures against its pieces, from the ground and from the air
fn waelder(c: &mut crate::Ctx, w: &mut Bank, b: &Baeume) -> gpu::Result<()> {
    use Baumart as A;
    let zufall = |n: u32, k: u32| crate::bild_land::haeuser::form::wuerfel(n, 5000 + k);
    let halb = 120.0f64;
    for k in horste::KRONEN {
        let (hoch, je) = horste::mass(k);
        let arten: &[(A, f32)] = match k {
            Kronen::Fichten => &[(A::Fichte, 0.94), (A::Buche, 0.06)],
            Kronen::Kiefern => &[(A::Kiefer, 0.90), (A::Birke, 0.10)],
            Kronen::Buchen => &[(A::Buche, 0.94), (A::Eiche, 0.06)],
            Kronen::Eichen => &[(A::Eiche, 0.52), (A::Ahorn, 0.18), (A::Linde, 0.15), (A::Esche, 0.15)],
            Kronen::Misch => &[(A::Fichte, 0.46), (A::Buche, 0.32), (A::Eiche, 0.22)],
            Kronen::Jung => &[(A::Fichte, 0.55), (A::Buche, 0.45)],
        };
        let fov = 14.0f64.to_radians();
        let auge = Vec3::new(560.0, 640.0, 560.0);
        let mut werte = Vec::new();
        for stuecke in [false, true] {
            let mut ids = Vec::new();
            // (the pieces as from 2 km, the trees as from here)
            w.s.set_lod_bias(bias(60.0f64.to_radians(), fov) * if stuecke { 0.45 } else { 1.0 });
            let seite = if stuecke { horste::seite(k) as f64 } else { je as f64 };
            let n = (2.0 * halb / seite) as i32;
            for i in 0..n * n {
                let h = i as u32;
                let (a, z) = (((i % n) as f64 + 0.5) * seite - halb, ((i / n) as f64 + 0.5) * seite - halb);
                let (s, k2) = sincos(if stuecke { (i % 4) as f64 * 0.785_398 } else { zufall(h, 7) as f64 * 3.1416 });
                let rot = [0.0, s as f32, 0.0, k2 as f32];
                if stuecke {
                    b.horste.setzen(&mut w.s, k, 0, (zufall(h, 2) * 1000.0) as u32, &Transform { pos: [a, 0.0, z], rot, scale: [1.0; 3] }, &mut ids)?;
                    continue;
                }
                if zufall(h, 3) < 0.07 {
                    continue;
                }
                let mut q = zufall(h, 4);
                let art = arten.iter().find(|a| { q -= a.1; q < 0.0 }).unwrap_or(&arten[0]).0;
                let wahl: Wahl = b.tafel.wahl(art, if k == Kronen::Jung { Wuchs::Jung } else { Wuchs::Bestand }, hoch * (0.80 + 0.30 * zufall(h, 5)), (zufall(h, 6) * 4.0e9) as u32);
                let v = |k: u32| 0.75 * (zufall(h, k) as f64 - 0.5) * seite;
                b.fern(&mut w.s, &wahl, true, &Transform { pos: [a + v(8), 0.0, z + v(9)], rot, scale: [wahl.gross; 3] }, &mut ids)?;
            }
            let img = w.bild(auge, Vec3::new(0.0, 0.6 * hoch as f64, 0.0), fov)?;
            // (the picture's middle: wood alone)
            let (mut s, mut z) = ([0.0f64; 3], 0.0);
            for y in H as usize / 2 - 60..H as usize / 2 + 60 {
                for x in B as usize / 2 - 120..B as usize / 2 + 120 {
                    let o = (y * B as usize + x) * 4;
                    for k in 0..3 {
                        s[k] += img[o + k] as f64;
                    }
                    z += 1.0;
                }
            }
            werte.push([s[0] / z, s[1] / z, s[2] / z, 1.0]);
            w.weg(&ids)?;
        }
        let dh = hell(&werte[1]) - hell(&werte[0]);
        c.check(dh.abs() < 8.0, || format!("{k:?}: ein Waldstück ist {dh:+.1} heller als seine Bäume"));
        c.note(&format!("{k:?}: Bäume {:.0} {:.0} {:.0}, Stücke {:.0} {:.0} {:.0}", werte[0][0], werte[0][1], werte[0][2], werte[1][0], werte[1][1], werte[1][2]));
    }
    w.s.set_lod_bias(1.0);
    Ok(())
}
