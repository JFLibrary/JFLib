// horizontest -- (GAME2 foundation round, S35) the test "horizon": a world near and far (game_render3d's Horizon, CellScene::set_hold,
// set_out, set_role; Renderer::set_mesh_views)
//
//   4 x 4 near cells of 8 m with boxes and, as their stand-ins, 2 x 2 far cells of 16 m that hold the same boxes, one instance per
//   near cell at its corner; a camera walks and turns through it, the near cells streamed within 14 m:
//   - without shadows every frame is the far cells' own picture, pixel for pixel, whoever is in the scene: no frame has neither
//     and none both; the stand-ins in the scene and the near cells in it are the 16 places at any time;
//   - a near cell in the view changes places only nearer than `at_once`, one out of the view at once; far away again, its
//     stand-in is back in the frame it goes;
//   - Voll, with shadows: the stand-ins cast for the near cells into the last cascade (set_proxies): the same picture as the far
//     cells alone with the near ones out of the last cascade's way (they are the same boxes);
//   - everything hidden: nothing left.
//   mesh views: a ground and two boxes under a sun; a box out of the camera's view is gone from the picture and its shadow stays,
//   out of every cascade its shadow goes too, all together it is a scene without it; a mesh in its old slot is in every view again
//   Voll and Basis

use alloc::format;
use alloc::vec::Vec;

use game::assets::Loading;
use game::cellfile::{CellData, CellInstance, CellMesh, Pack, PackCell, PackMaterial, cell_path};
use game::cells::{CellId, StreamParams, Streamer};
use game::Vec3;
use game_render3d::cells::CellScene;
use game_render3d::horizon::{Eye, Horizon};
use gpu::*;
use render3d::{Camera, Instance, MeshViews, Renderer, Scene, Shadows, Sun};

use crate::common::{Off, cube, diff, linear_desc, plate, quat};
use crate::tests::{T, on_levels, shot};

const DIR: &str = "mem://render3dtest/horizon/";
const NAH: f64 = 8.0;
const FERN: f64 = 16.0;
const AT_ONCE: f64 = 7.0;
const HALF: f64 = 0.5;

/// the test "horizon"
pub fn horizon(t: &mut T) {
    let packs = write_world();
    on_levels(t, &mut |t, dev, level| {
        let _ = run(t, dev, level, &packs);
        let _ = views(t, dev, level);
    });
}

fn append(m: &mut CellMesh, at: [f32; 3], half: [f32; 3]) {
    let g = cube();
    let d = g.data();
    let base = m.positions.len() as u32;
    m.positions.extend(d.positions.iter().map(|p| [at[0] + p[0] * half[0], at[1] + p[1] * half[1], at[2] + p[2] * half[2]]));
    m.normals.extend_from_slice(d.normals);
    m.uvs.extend_from_slice(d.uvs);
    m.indices.extend(d.indices.iter().map(|i| i + base));
}

/// what stands on the near cell x, z, relative to its corner: its ground and three boxes; per material a mesh
fn content(x: i32, z: i32) -> [CellMesh; 2] {
    let mut out = [CellMesh::default(), CellMesh::default()];
    append(&mut out[0], [4.0, -0.25, 4.0], [4.0, 0.25, 4.0]);
    let k = (x * 5 + z * 3) as f32;
    append(&mut out[1], [2.0, 0.5 + 0.0625 * k, 2.5], [0.75, 0.5 + 0.0625 * k, 1.0]);
    append(&mut out[1], [5.5, 1.0, 5.0], [1.0, 1.0, 0.5]);
    append(&mut out[1], [2.5, 0.25, 6.5], [0.5, 0.25, 0.5]);
    out
}

/// both worlds' files -> their packs
fn write_world() -> [Pack; 2] {
    let mats = |p: &mut Pack| {
        p.materials.push(PackMaterial::color("boden", [0.6, 0.6, 0.5, 1.0]));
        p.materials.push(PackMaterial::color("kisten", [0.7, 0.3, 0.2, 1.0]));
    };
    let (mut nah, mut fern) = (Pack::new(NAH), Pack::new(FERN));
    mats(&mut nah);
    mats(&mut fern);
    let schreiben = |pack: &mut Pack, name: &str, c: CellData| {
        let b = c.encode();
        plat::write_file(&format!("{DIR}{name}/{}", cell_path(c.id)), &b);
        pack.cells.push(PackCell { id: c.id, bytes: b.len() as u64, counts: c.counts(), bounds: c.bounds() });
    };
    let platz = |mesh: usize, material: usize, pos: [f64; 3]| CellInstance { mesh: mesh as u32, material: material as u32, pos, rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };
    for z in -2..2 {
        for x in -2..2 {
            let mut c = CellData::new(CellId { x, z }, NAH);
            for (m, netz) in content(x, z).into_iter().enumerate() {
                c.meshes.push(netz);
                c.instances.push(platz(m, m, [0.0; 3]));
            }
            schreiben(&mut nah, "nah", c);
        }
    }
    for z in -1..1 {
        for x in -1..1 {
            let mut c = CellData::new(CellId { x, z }, FERN);
            for k in 0..4 {
                let (i, j) = (k % 2, k / 2);
                for (m, netz) in content(2 * x + i, 2 * z + j).into_iter().enumerate() {
                    c.instances.push(platz(c.meshes.len(), m, [i as f64 * NAH, 0.0, j as f64 * NAH]));
                    c.meshes.push(netz);
                }
            }
            schreiben(&mut fern, "fern", c);
        }
    }
    for (p, n) in [(&mut nah, "nah"), (&mut fern, "fern")] {
        p.cells.sort_by_key(|c| c.id);
        plat::write_file(&format!("{DIR}{n}/world.pack"), &p.encode());
    }
    [nah, fern]
}

/// a world's streamer and its cells in a scene
struct Welt {
    st: Streamer,
    cs: CellScene,
}

impl Welt {
    fn neu(pack: &Pack, name: &str, radius: f64, r: &Renderer) -> Welt {
        let l = Loading::Frames { budget_us: u64::MAX };
        let p = StreamParams { load_radius: radius, unload_radius: radius + 3.0, requests_per_update: 16, shows_per_update: 16, show_triangles: u64::MAX };
        let dir = format!("{DIR}{name}");
        Welt { st: Streamer::new(pack, &dir, p, l), cs: CellScene::new(pack, &dir, l, r) }
    }

    fn ereignisse(&mut self, t: &mut T, p: Vec3, r: &mut Renderer, s: &mut Scene) -> Option<()> {
        for e in self.st.update(&[p]) {
            t.res(self.cs.apply(&e, &self.st, r, s), "CellScene::apply")?;
        }
        Some(())
    }

    fn update(&mut self, t: &mut T, r: &mut Renderer, s: &mut Scene) -> Option<()> {
        t.res(self.cs.update(&self.st, r, s), "CellScene::update").map(|_| ())
    }
}

fn run(t: &mut T, dev: &Device, level: &str, packs: &[Pack; 2]) -> Option<()> {
    let (w, h) = (256u32, 144u32);
    let aspect = w as f64 / h as f64;
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let schatten = Shadows { cascades: 3, size: 512, distance: 40.0, split: 0.5, reach: 20.0 };
    for mit in [false, true] {
        if mit && level != "Voll" {
            continue;
        }
        let r0 = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
        let mut buehne = [(Some(r0), None, None, None), (t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer"), None, None, None)];
        for (k, b) in buehne.iter_mut().enumerate() {
            let r = b.0.as_ref()?;
            let mut s = t.res(Scene::new(r), "scene")?;
            s.set_sun(&Sun { direction: [0.4, 0.8, 0.45], color: [2.0, 1.9, 1.8], ambient: [0.25, 0.27, 0.3] });
            if mit {
                t.res(s.set_shadows(Some(&schatten)), "shadows")?;
            }
            b.2 = Some(Welt::neu(&packs[1], "fern", 1000.0, r));
            if k == 0 {
                let mut n = Welt::neu(&packs[0], "nah", 14.0, r);
                n.cs.set_hold(true);
                n.st.set_distance_by_content(true);
                b.3 = Some(n);
            }
            b.1 = Some(s);
        }
        let [(r, s, fern, nah), (r1, s1, fern1, _)] = &mut buehne;
        let (r, s, fern, nah) = (r.as_mut()?, s.as_mut()?, fern.as_mut()?, nah.as_mut()?);
        let (r1, s1, fern1) = (r1.as_mut()?, s1.as_mut()?, fern1.as_mut()?);
        let mut hor = Horizon::new(AT_ONCE);
        hor.set_proxies(mit.then_some((3, [0.0; 3])));
        let (mut schlecht, mut am_meisten, mut falsch, mut zu_weit) = (0u32, 0u32, 0u32, 0u32);
        let (mut gesehen, mut ungesehen, mut zurueck, mut drin_max) = (0, 0, 0, 0);
        for k in 0..90 {
            // to and fro through the world, the view turning
            let a = k as f64 / 90.0 * core::f64::consts::TAU;
            let (si, co) = (physics::math::sincos(a).0, physics::math::sincos(a).1);
            let auge = Vec3::new(22.0 * co, 1.8 + 0.5 * si, 13.0 * si);
            let (ts, tc) = physics::math::sincos(2.4 * a);
            let vorn = Vec3::new(ts, -0.12, -tc).normalize_or_zero();
            let mut cam = Camera::look_at(auge.to_array(), (auge + vorn).to_array(), [0.0, 1.0, 0.0], 1.0, aspect, 0.1, 200.0);
            cam.fov_y = 2.0 * physics::math::atan2(HALF, 1.0);
            for s in [&mut *s, &mut *s1] {
                s.set_camera(&cam);
            }
            fern1.ereignisse(t, auge, r1, s1)?;
            fern1.update(t, r1, s1)?;
            fern.ereignisse(t, auge, r, s)?;
            fern.update(t, r, s)?;
            let vorher: Vec<CellId> = nah.st.live().into_iter().filter(|&id| nah.cs.is_shown(id)).collect();
            nah.ereignisse(t, auge, r, s)?;
            let eye = Eye { view: game::View { eye: auge, forward: vorn, up: vorn.any_perp_up() }, half: HALF, aspect };
            hor.before(&mut nah.cs, &nah.st, &fern.cs, &fern.st, &eye, false);
            let x = hor.stats();
            nah.update(t, r, s)?;
            let y = t.res(hor.after(&nah.cs, &mut fern.cs, r, s), "Horizon::after")?;
            (gesehen, ungesehen, zurueck) = (gesehen + x.seen, ungesehen + x.unseen, zurueck + y.back);
            let drin: Vec<CellId> = nah.st.live().into_iter().filter(|&id| nah.cs.is_shown(id)).collect();
            drin_max = drin_max.max(drin.len());
            // (each place once: two instances a place, of the near cell or of its stand-in; with proxies the stand-ins are all there)
            let soll = if mit { 32 + 2 * drin.len() } else { 32 };
            falsch += (s.len() as usize != soll || y.standing as usize + y.out as usize != 32 || y.out as usize != 2 * drin.len()) as u32;
            if x.seen as usize > drin.iter().filter(|id| !vorher.contains(id) && nah.st.distance_sq(**id, auge) < AT_ONCE * AT_ONCE).count() {
                zu_weit += 1;
            }
            let a = shot(t, dev, &mut off, r, s, "near and far")?;
            let b = shot(t, dev, &mut off, r1, s1, "far")?;
            let (n, _) = diff(&a, &b);
            (schlecht, am_meisten) = (schlecht + (n > 0) as u32, am_meisten.max(n));
        }
        let was = if mit { "with shadows, the stand-ins casting into the last cascade" } else { "without shadows" };
        t.ok(schlecht == 0, &format!("{level}: {was}: {schlecht} of 90 frames differ from the far world alone (by up to {am_meisten} pixels)"));
        t.ok(falsch == 0, &format!("{level}: {was}: every place once, the near cell or its stand-in ({falsch} frames not)"));
        t.ok(zu_weit == 0 && gesehen > 0 && ungesehen > 0 && zurueck > 0 && drin_max >= 5,
             &format!("{level}: {was}: {gesehen} changed places in the view (all nearer than {AT_ONCE} m: {}), {ungesehen} out of it, {zurueck} stand-ins came back, up to {drin_max} near cells", zu_weit == 0));
        for w in [&mut *nah, &mut *fern] {
            for id in w.st.live() {
                t.res(w.cs.hide(id, r, s), "hide")?;
            }
        }
        t.ok(r.mesh_count() == 0 && r.material_count() == 0 && s.len() == 0, &format!("{level}: {was}: after hiding {} meshes, {} materials, {} instances", r.mesh_count(), r.material_count(), s.len()));
    }
    Some(())
}

trait Auf {
    fn any_perp_up(self) -> Vec3;
}

impl Auf for Vec3 {
    /// up at right angles to a view's direction
    fn any_perp_up(self) -> Vec3 {
        let r = self.cross(Vec3::new(0.0, 1.0, 0.0)).normalize_or_zero();
        r.cross(self)
    }
}

/// Renderer::set_mesh_views
fn views(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let (w, h) = (256u32, 144u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
    let mut s = t.res(Scene::new(&r), "scene")?;
    s.set_sun(&Sun { direction: [0.6, 0.6, 0.2], color: [2.0; 3], ambient: [0.3; 3] });
    s.set_camera(&Camera::look_at([0.0, 6.0, 12.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.9, w as f64 / h as f64, 0.1, 100.0));
    t.res(s.set_shadows(Some(&Shadows { cascades: 2, size: 1024, distance: 40.0, split: 0.5, reach: 20.0 })), "shadows")?;
    let (boden, kiste, andere) = (t.res(r.add_mesh(&plate().data()), "mesh")?, t.res(r.add_mesh(&cube().data()), "mesh")?, t.res(r.add_mesh(&cube().data()), "mesh")?);
    let (grau, rot) = (t.res(r.add_material(&render3d::Material::color(0.7, 0.7, 0.7)), "material")?, t.res(r.add_material(&render3d::Material::color(0.9, 0.2, 0.1)), "material")?);
    let ort = |pos: [f64; 3], rot: [f32; 4], scale: [f32; 3]| render3d::Transform { pos, rot, scale };
    let gerade = [0.0, 0.0, 0.0, 1.0];
    t.res(s.add(Instance { mesh: boden, material: grau, transform: ort([0.0; 3], quat([1.0, 0.0, 0.0], -core::f64::consts::FRAC_PI_2), [20.0, 20.0, 1.0]) }), "add")?;
    t.res(s.add(Instance { mesh: andere, material: rot, transform: ort([-4.0, 1.0, 0.0], gerade, [1.0; 3]) }), "add")?;
    let leer = shot(t, dev, &mut off, &mut r, &mut s, "without")?;
    let ich = t.res(s.add(Instance { mesh: kiste, material: rot, transform: ort([3.0, 1.0, 0.0], gerade, [1.0; 3]) }), "add")?;
    let alles = shot(t, dev, &mut off, &mut r, &mut s, "all")?;
    let rote = |b: &[u8]| b.chunks_exact(4).filter(|p| p[0] as u32 > 2 * p[1] as u32).count();
    // out of the camera's view: no red of it, its shadow on the ground
    t.res(r.set_mesh_views(kiste, MeshViews { camera: false, ..MeshViews::ALL }), "set_mesh_views")?;
    let schatten = shot(t, dev, &mut off, &mut r, &mut s, "shadow only")?;
    let (n, _) = diff(&leer, &schatten);
    t.ok(rote(&schatten) == rote(&leer) && rote(&alles) > rote(&leer) && n > 100, &format!("{level}: out of the camera's view: {} red pixels ({} without it, {} with it), its shadow on {n} pixels", rote(&schatten), rote(&leer), rote(&alles)));
    // out of every cascade: the box without a shadow
    let nie = [false; render3d::CASCADES_MAX];
    t.res(r.set_mesh_views(kiste, MeshViews { camera: true, cascades: nie }), "set_mesh_views")?;
    let ohne = shot(t, dev, &mut off, &mut r, &mut s, "no shadow")?;
    let boden_anders = leer.chunks_exact(4).zip(ohne.chunks_exact(4)).filter(|(a, b)| a != b && (b[0] as u32) < 2 * b[1] as u32).count();
    t.ok(rote(&ohne) > rote(&leer) && boden_anders < 40, &format!("{level}: out of every cascade: the box is there, {boden_anders} pixels of ground differ"));
    // out of all of them, and back
    t.res(r.set_mesh_views(kiste, MeshViews { camera: false, cascades: nie }), "set_mesh_views")?;
    let fort = shot(t, dev, &mut off, &mut r, &mut s, "none")?;
    t.ok(diff(&leer, &fort).0 == 0 && r.mesh_views(kiste) == MeshViews { camera: false, cascades: nie }, &format!("{level}: out of every view: {} pixels differ from a scene without it", diff(&leer, &fort).0));
    // a new mesh in its slot is in every view
    t.res(s.remove(ich), "remove")?;
    t.res(r.remove_mesh(kiste), "remove_mesh")?;
    let neu = t.res(r.add_mesh(&cube().data()), "mesh")?;
    t.res(s.add(Instance { mesh: neu, material: rot, transform: ort([3.0, 1.0, 0.0], gerade, [1.0; 3]) }), "add")?;
    let wieder = shot(t, dev, &mut off, &mut r, &mut s, "again")?;
    t.ok(diff(&alles, &wieder).0 == 0 && r.mesh_views(neu) == MeshViews::ALL && r.set_mesh_views(kiste, MeshViews::ALL).is_err(), &format!("{level}: a new mesh in its slot: {} pixels differ, the old id refused", diff(&alles, &wieder).0));
    Some(())
}
