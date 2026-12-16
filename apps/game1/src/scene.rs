// scene -- what game 1 draws: render3d in a ui.gpu_view (or offscreen for the tests and the measurement).  The look
// the user chose (variant C, docs/GAME.md G7f): the cartoon material with four soft bands and no outlines, the rim
// light on figures and props only, FXAA; the weapon in hand in front of the camera (render3d's viewmodel), muzzle
// flashes, tracers, sparks and puffs, the trails of the Werfer's shells and their bursts as particles
//
//   Frame      what the game hands over each frame: the eye and view, the figures' poses, the viewmodel's state
//   Gfx        what the settings choose of the picture: shadows, edges, resolution (applied at the next frame); the
//              automatic shadows and resolution by the GPU's class (render3d::Quality, Gfx::resolve -> Resolved)
//   Fx         effects waiting for the next draw (particles are born on the CPU when the frame is drawn)
//   View       the GpuContent: attach builds the renderer, the map's meshes and instances, the figure's parts and
//              materials (a jacket per colour, one per team), the weapons, the shell, the emitters; draw syncs the
//              map (another one: its instances, meshes and materials anew), the figures' instances (one per part, the
//              weapon's only of the one in hand, created when a figure appears or takes another weapon, removed when it
//              goes; the jacket of its team in Team), the shells, the viewmodel, emits the effects, records

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::{FirstPerson, Quat, Vec3};
use game1_core::map::{Map, ModelData, PartData, MAT_RIM, PART_DRAW};
use game1_core::rules::{WEAPONS, W_SPARK};
use gpu::{ColorAttachment, CommandEncoder, Device, SubmitId};
use render3d::{Antialias, Emitter, EmitterId, InstanceId, Material, MaterialDesc, MaterialId, MeshData, MeshId, ParticleBlend, ParticleShape, Quality, Renderer, RendererDesc, Scene, Shadows, Sun, Toon,
               Viewmodel};

use crate::look::{self, Group, GunView, Models, Pose, VmState, PALETTE, TEAM_JACKETS};
use crate::shells::ShellView;
use crate::upscale::Upscale;

/// what a frame shows
#[derive(Clone, Debug)]
pub struct Frame {
    pub eye: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    /// the vertical field of view (radians)
    pub fov: f64,
    /// the other figures: net id and pose
    pub figures: Vec<(u16, Pose)>,
    /// the Werfer's shells in flight
    pub shells: Vec<ShellView>,
    pub vm: VmState,
    /// the weapon in front of the camera
    pub gun: u8,
    /// the weapon in front of the camera (not while dead, not in a free view)
    pub show_vm: bool,
    /// the game's time in seconds (the particles' clock)
    pub time: f64,
    /// the team of each figure (Team: the jackets in the team's colour; none listed: one of PALETTE by its id)
    pub sides: Vec<(u16, u8)>,
    /// the own team (the sleeves in front of the camera; 0: PALETTE's first)
    pub own_side: u8,
}

impl Default for Frame {
    fn default() -> Self {
        Frame { eye: Vec3::new(0.0, 6.0, 26.0), yaw: 0.0, pitch: -0.2, fov: 1.25, figures: Vec::new(), shells: Vec::new(), vm: VmState::default(), gun: W_SPARK, show_vm: false, time: 0.0, sides: Vec::new(), own_side: 0 }
    }
}

/// the sun's shadows as the settings choose them
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowMode {
    /// by the GPU (render3d::Quality: 4 x 2048 on discrete GPUs on level Voll, 2 x 1024 on integrated ones, on Basis
    /// and on the weakest)
    Auto,
    Off,
    /// 2 cascades of 1024 texels (Shadows::BASIS)
    Low,
    /// 4 cascades of 2048 texels (Shadows::DEFAULT)
    High,
}

/// Gfx::scale: by the GPU (render3d::Quality: 75 % on the weakest, else 100 %)
pub const SCALE_AUTO: u32 = 0;

/// what the settings choose of the picture
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gfx {
    pub shadows: ShadowMode,
    pub fxaa: bool,
    /// the scene's width and height in percent of the window's (25 ..= 100; below 100 drawn smaller and stretched;
    /// SCALE_AUTO: by the GPU)
    pub scale: u32,
}

impl Default for Gfx {
    fn default() -> Self {
        Gfx { shadows: ShadowMode::Auto, fxaa: true, scale: SCALE_AUTO }
    }
}

/// what a Gfx comes to on a GPU: its automatic choices made (Gfx::resolve)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resolved {
    pub shadows: Option<Shadows>,
    pub fxaa: bool,
    /// percent, 25 ..= 100
    pub scale: u32,
}

impl Gfx {
    /// the automatic shadows and resolution for a GPU of this quality; what the settings chose stays as it is
    pub fn resolve(&self, q: &Quality) -> Resolved {
        let shadows = match self.shadows {
            ShadowMode::Auto => q.shadows,
            ShadowMode::Off => None,
            ShadowMode::Low => Some(Shadows::BASIS),
            ShadowMode::High => Some(Shadows::DEFAULT),
        };
        let scale = if self.scale == SCALE_AUTO { (q.scale * 100.0 + 0.5) as u32 } else { self.scale };
        Resolved { shadows, fxaa: self.fxaa, scale: scale.clamp(25, 100) }
    }
}

impl Resolved {
    /// the scene's size in a window of w x h
    pub fn size(&self, w: u32, h: u32) -> (u32, u32) {
        let k = self.scale.clamp(25, 100);
        ((w * k).div_ceil(100).max(1), (h * k).div_ceil(100).max(1))
    }

    /// "shadows 2 x 1024, 75 %" (the measurements' lines)
    pub fn text(&self) -> alloc::string::String {
        match self.shadows {
            Some(s) => alloc::format!("shadows {} x {}, {} %", s.cascades, s.size, self.scale),
            None => alloc::format!("shadows off, {} %", self.scale),
        }
    }
}

/// what a view last set its scene to, with its GPU's class (--stats names it: stats.rs)
static PICTURE: rt::sync::SpinLock<Option<(render3d::GpuClass, Resolved)>> = rt::sync::SpinLock::new(None);

/// the GPU's class and the picture a view last set (None: no view drew yet)
pub fn picture() -> Option<(render3d::GpuClass, Resolved)> {
    *PICTURE.lock()
}

/// an effect for the next draw (of a shot one MuzzleOwn or Muzzle, of a burst one Burst)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fx {
    /// the own muzzle flash (in front of the camera)
    MuzzleOwn { weapon: u8 },
    /// another figure's muzzle flash
    Muzzle { at: Vec3, dir: Vec3, weapon: u8 },
    /// a tracer from a muzzle to where the shot ended
    Tracer { from: Vec3, to: Vec3, weapon: u8 },
    /// the own shot's tracer: from the muzzle in front of the camera (where the screen shows it) to where it ended
    TracerOwn { to: Vec3, weapon: u8 },
    /// a shot ended on the map: sparks and dust along the surface's normal
    Impact { at: Vec3, normal: Vec3 },
    /// a shell burst
    Burst { at: Vec3 },
    /// a figure was hit: sparks at its chest
    Hit { at: Vec3 },
    /// a figure was ended: a puff in its colour
    Poof { at: Vec3, color: [f32; 3] },
}

/// the particles of a muzzle flash of each weapon, and how large it is against the Funkenwerfer's
const FLASH: [u32; WEAPONS] = [10, 22, 18, 16];
const FLASH_SIZE: [f64; WEAPONS] = [1.0, 2.6, 2.3, 1.4];
/// the width of each weapon's tracers against the Funkenwerfer's
const TRACER: [f32; WEAPONS] = [1.0, 0.7, 1.0, 1.9];
/// a burst this near to the eye (m) shows thinner and without its flash
const NEAR_BURST: f64 = 4.0;
/// a shell's trail: metres between two puffs
const PUFF_STEP: f64 = 0.17;

/// the toon look C: four soft bands, a rim on figures and props
fn toon(rim: bool) -> Toon {
    let mut t = Toon::new(4);
    t.softness = 0.5;
    t.rim = if rim { 0.2 } else { 0.0 };
    t.rim_width = if rim { 0.35 } else { 0.0 };
    t
}

fn material(c: [f32; 3], rim: bool) -> MaterialDesc {
    let mut d = MaterialDesc::new(Material::color(c[0], c[1], c[2]));
    d.toon = Some(toon(rim));
    d
}

fn mesh_of(r: &mut Renderer, pos: &[[f32; 3]], nrm: &[[f32; 3]], idx: &[u32]) -> gpu::Result<MeshId> {
    let uv = alloc::vec![[0.0f32; 2]; pos.len()];
    r.add_mesh(&MeshData { positions: pos, normals: nrm, uvs: &uv, indices: idx })
}

/// an instance that shows nothing
const HIDDEN: render3d::Transform = render3d::Transform { pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.0; 3] };

/// a model's drawn parts with their meshes and materials (with the rim light: figures and props)
fn drawn<'a>(r: &mut Renderer, m: &'a ModelData) -> gpu::Result<Vec<(&'a PartData, MeshId, MaterialId)>> {
    let mut mats = Vec::new();
    for x in &m.materials {
        mats.push(r.add_material_desc(&material(x.color, true))?);
    }
    let mut v = Vec::new();
    for p in m.parts.iter().filter(|p| p.flags & PART_DRAW != 0 && !p.indices.is_empty()) {
        v.push((p, mesh_of(r, &p.positions, &p.normals, &p.indices)?, mats[p.material as usize]));
    }
    Ok(v)
}

struct Emitters {
    muzzle_vm: EmitterId,
    /// the own muzzle flash as made (for the weapon's scale VM_TUNED) and the scale it was last set for
    muzzle_vm_e: Emitter,
    muzzle_vm_scale: f64,
    muzzle: EmitterId,
    muzzle_e: Emitter,
    tracer: EmitterId,
    sparks: EmitterId,
    dust: EmitterId,
    poof: EmitterId,
    /// a shell's smoke and the glow at its tail
    trail: EmitterId,
    glow: EmitterId,
    /// a burst: the flash, the fire, the smoke, the shards
    flash: EmitterId,
    fire: EmitterId,
    smoke: EmitterId,
    shards: EmitterId,
    tracer_e: Emitter,
    poof_e: Emitter,
}

/// a part of the figure or of a weapon on the GPU
struct Part {
    mesh: MeshId,
    /// None: the jacket
    material: Option<MaterialId>,
    group: Group,
    /// drawn in front of the camera (the hands and every weapon)
    vm: bool,
    /// a weapon's part (None: the figure's own)
    gun: Option<u8>,
}

/// the instances of a figure in the scene: (index of the part, instance), the weapon's parts only of the one it holds;
/// the jacket they wear
struct FigInst {
    gun: u8,
    parts: Vec<(usize, InstanceId)>,
    jacket: MaterialId,
}

/// the map in the scene: which one, its instances, meshes and materials
struct MapInst {
    map: Arc<Map>,
    parts: Vec<InstanceId>,
    meshes: Vec<MeshId>,
    mats: Vec<MaterialId>,
}

/// a shell in the scene, and how far its trail was laid
struct ShellInst {
    parts: Vec<InstanceId>,
    last: Vec3,
    left: f64,
}

struct Gpu {
    r: Renderer,
    s: Scene,
    parts: Vec<Part>,
    jackets: Vec<MaterialId>,
    /// the teams' jackets (TEAM_RED, TEAM_BLUE)
    teams: [MaterialId; 2],
    map: MapInst,
    figs: BTreeMap<u16, FigInst>,
    vm: Vec<(usize, InstanceId)>,
    /// the jacket of the parts in front of the camera
    vm_jacket: MaterialId,
    shell: Vec<(MeshId, MaterialId)>,
    shells: BTreeMap<u32, ShellInst>,
    em: Emitters,
    /// the time of the last frame
    time: f64,
    dev: Device,
    /// what the scene is set to (None: nothing yet), the GPU's defaults (render3d::Quality), the smaller image (made
    /// when first needed)
    gfx: Option<Resolved>,
    quality: Quality,
    up: Option<Upscale>,
}

/// what the last frames cost (the HUD's numbers, the measurement)
#[derive(Clone, Copy, Debug, Default)]
pub struct DrawStats {
    pub frames: u64,
    pub instances: usize,
}

/// the view's content (see the module header)
pub struct View {
    pub frame: Frame,
    pub fx: Vec<Fx>,
    pub map: Arc<Map>,
    pub models: Models,
    pub guns: [GunView; WEAPONS],
    pub stats: DrawStats,
    /// a sky colour (the clear colour, codes of the target)
    pub sky: [f64; 4],
    /// what the settings choose
    pub gfx: Gfx,
    gpu: Option<Gpu>,
}

impl View {
    pub fn new(map: Arc<Map>) -> View {
        let models = Models::load();
        let guns = models.views();
        View { frame: Frame::default(), fx: Vec::new(), map, models, guns, stats: DrawStats::default(), sky: [0.19, 0.40, 0.62, 1.0], gfx: Gfx::default(), gpu: None }
    }

    /// the renderer and scene, to measure
    pub fn parts_mut(&mut self) -> Option<(&mut Renderer, &mut Scene)> {
        self.gpu.as_mut().map(|g| (&mut g.r, &mut g.s))
    }

    /// the map to draw from the next frame on (the same one: nothing changes)
    pub fn set_map(&mut self, map: &Arc<Map>) {
        if !Arc::ptr_eq(&self.map, map) {
            self.map = map.clone();
        }
    }

    /// a map into the scene: every drawn part an instance at the origin
    fn add_map(r: &mut Renderer, s: &mut Scene, map: &Arc<Map>) -> gpu::Result<MapInst> {
        let mut m = MapInst { map: map.clone(), parts: Vec::new(), meshes: Vec::new(), mats: Vec::new() };
        for x in &map.data.materials {
            m.mats.push(r.add_material_desc(&material(x.color, x.flags & MAT_RIM != 0))?);
        }
        for p in map.data.parts.iter().filter(|p| p.flags & PART_DRAW != 0 && !p.indices.is_empty()) {
            let mesh = mesh_of(r, &p.positions, &p.normals, &p.indices)?;
            m.meshes.push(mesh);
            m.parts.push(s.add(render3d::Instance { mesh, material: m.mats[p.material as usize], transform: render3d::Transform::at([0.0; 3]) })?);
        }
        Ok(m)
    }

    /// another map: the old one's instances, meshes and materials go, the new one's come
    fn switch_map(&mut self) -> gpu::Result<()> {
        let Some(g) = self.gpu.as_mut() else { return Ok(()) };
        if Arc::ptr_eq(&g.map.map, &self.map) {
            return Ok(());
        }
        for i in g.map.parts.drain(..) {
            g.s.remove(i)?;
        }
        for m in g.map.meshes.drain(..) {
            g.r.remove_mesh(m)?;
        }
        for m in g.map.mats.drain(..) {
            g.r.remove_material(m)?;
        }
        g.map = View::add_map(&mut g.r, &mut g.s, &self.map)?;
        Ok(())
    }

    fn build(&self, dev: &Device) -> gpu::Result<Gpu> {
        let mut r = Renderer::new(dev, &RendererDesc::new(ui::GPU_VIEW_FORMAT))?;
        let mut s = Scene::new(&r)?;
        let map = View::add_map(&mut r, &mut s, &self.map)?;
        // the figure: its parts and materials, a jacket per colour and per team; the weapons of their own
        let mut jackets = Vec::new();
        for c in PALETTE {
            jackets.push(r.add_material_desc(&material(c, true))?);
        }
        let teams = [r.add_material_desc(&material(TEAM_JACKETS[0], true))?, r.add_material_desc(&material(TEAM_JACKETS[1], true))?];
        let mut parts = Vec::new();
        for (p, mesh, mat) in drawn(&mut r, &self.models.figure)? {
            let jacket = self.models.figure.materials.get(p.material as usize).is_some_and(|m| m.name == "jacke");
            let gun = look::is_spark(&p.name).then_some(W_SPARK);
            parts.push(Part { mesh, material: if jacket { None } else { Some(mat) }, group: look::group(&p.name), vm: look::in_viewmodel(&p.name), gun });
        }
        for (k, m) in self.models.guns.iter().enumerate() {
            for (_, mesh, mat) in drawn(&mut r, m)? {
                parts.push(Part { mesh, material: Some(mat), group: Group::Arms, vm: true, gun: Some(k as u8 + 1) });
            }
        }
        let shell = drawn(&mut r, &self.models.shell)?.into_iter().map(|(_, mesh, mat)| (mesh, mat)).collect();
        // the weapons in front of the camera (the own jacket: the first colour)
        s.set_viewmodel(Some(&Viewmodel::new(look::VM_FOV, 0.02, 4.0)))?;
        let mut vm = Vec::new();
        for (k, p) in parts.iter().enumerate().filter(|(_, p)| p.vm) {
            vm.push((k, s.add_viewmodel(render3d::Instance { mesh: p.mesh, material: p.material.unwrap_or(jackets[0]), transform: HIDDEN })?));
        }
        // light, shadows, anti-aliasing
        s.set_sun(&Sun { direction: [0.45, 0.85, 0.30], color: [2.7, 2.5, 2.25], ambient: [0.30, 0.34, 0.42] });
        s.set_particles(8192)?;
        let em = emitters(&mut s)?;
        let vm_jacket = jackets[0];
        // (the shadows and the edges come with the first frame: apply_gfx)
        Ok(Gpu { r, s, parts, jackets, teams, map, figs: BTreeMap::new(), vm, vm_jacket, shell, shells: BTreeMap::new(), em, time: 0.0, dev: dev.clone(), gfx: None, quality: Quality::of(dev), up: None })
    }

    /// the GPU's defaults (None: not attached)
    pub fn quality(&self) -> Option<Quality> {
        self.gpu.as_ref().map(|g| g.quality)
    }

    /// what the settings come to on this GPU (not attached: as on a discrete one)
    pub fn resolved(&self) -> Resolved {
        self.gfx.resolve(&self.gpu.as_ref().map_or(Quality::for_class(render3d::GpuClass::High, gpu::Level::Voll), |g| g.quality))
    }

    /// what the settings choose into the scene; the smaller image of a window of w x h
    fn apply_gfx(&mut self, w: u32, h: u32) -> gpu::Result<()> {
        let want = self.resolved();
        let Some(g) = self.gpu.as_mut() else { return Ok(()) };
        if g.gfx != Some(want) {
            g.s.set_shadows(want.shadows.as_ref())?;
            g.s.set_antialias(if want.fxaa { Antialias::Fxaa } else { Antialias::None });
            g.gfx = Some(want);
            *PICTURE.lock() = Some((g.quality.class, want));
        }
        if want.scale >= 100 {
            g.up = None;
            return Ok(());
        }
        if g.up.is_none() {
            g.up = Some(Upscale::new(&g.dev)?);
        }
        let (sw, sh) = want.size(w, h);
        match &mut g.up {
            Some(u) => u.image(&g.dev, sw, sh),
            None => Ok(()),
        }
    }

    /// the figures, the shells and the viewmodel into the scene, the effects as particles (a window of this width / height)
    fn sync(&mut self, aspect: f64) -> gpu::Result<()> {
        let Some(g) = self.gpu.as_mut() else { return Ok(()) };
        let f = &self.frame;
        // figures that went
        let gone: Vec<u16> = g.figs.keys().copied().filter(|id| !f.figures.iter().any(|x| x.0 == *id)).collect();
        for id in gone {
            if let Some(v) = g.figs.remove(&id) {
                for (_, i) in v.parts {
                    g.s.remove(i)?;
                }
            }
        }
        for (id, pose) in &f.figures {
            let side = f.sides.iter().find(|x| x.0 == *id).map_or(0, |x| x.1);
            let jacket = if (1..=2).contains(&side) { g.teams[side as usize - 1] } else { g.jackets[*id as usize % g.jackets.len()] };
            let fig = g.figs.entry(*id).or_insert(FigInst { gun: u8::MAX, parts: Vec::new(), jacket });
            // another team (a mode changed, a bot went over): the jacket
            if fig.jacket != jacket {
                for (k, i) in &fig.parts {
                    if g.parts[*k].material.is_none() {
                        g.s.set_material(*i, jacket)?;
                    }
                }
                fig.jacket = jacket;
            }
            // a new figure, or another weapon: the weapon's parts go, the missing ones come
            let new = fig.parts.is_empty();
            if fig.gun != pose.weapon {
                for (_, i) in fig.parts.iter().filter(|p| g.parts[p.0].gun.is_some()) {
                    g.s.remove(*i)?;
                }
                fig.parts.retain(|p| g.parts[p.0].gun.is_none());
                for (k, p) in g.parts.iter().enumerate().filter(|(_, p)| p.gun == Some(pose.weapon) || (new && p.gun.is_none())) {
                    let t = game_render3d::transform(&look::part_transform(p.group, pose));
                    fig.parts.push((k, g.s.add(render3d::Instance { mesh: p.mesh, material: p.material.unwrap_or(jacket), transform: t })?));
                }
                fig.gun = pose.weapon;
            }
            for (k, i) in &fig.parts {
                g.s.set_transform(*i, &game_render3d::transform(&look::part_transform(g.parts[*k].group, pose)))?;
            }
        }
        // the viewmodel: the hands and the weapon in hand (the sleeves of the own team)
        let vm_jacket = if (1..=2).contains(&f.own_side) { g.teams[f.own_side as usize - 1] } else { g.jackets[0] };
        if vm_jacket != g.vm_jacket {
            for (k, i) in &g.vm {
                if g.parts[*k].material.is_none() {
                    g.s.set_material(*i, vm_jacket)?;
                }
            }
            g.vm_jacket = vm_jacket;
        }
        let gun = self.guns[f.gun as usize & 3];
        let t = game_render3d::transform(&look::viewmodel(&gun, &f.vm, aspect));
        for (k, i) in &g.vm {
            let shown = f.show_vm && g.parts[*k].gun.is_none_or(|w| w == f.gun);
            g.s.set_transform(*i, if shown { &t } else { &HIDDEN })?;
        }
        // the muzzle in front of the camera and where it points; the point of the world the screen shows there (the
        // own tracer's start)
        let muzzle_cam = look::viewmodel_point(&gun, &f.vm, aspect, gun.muzzle);
        let muzzle_dir = look::viewmodel_dir(&gun, &f.vm, aspect);
        let muzzle_world = look::vm_to_world(muzzle_cam, f.eye, f.yaw, f.pitch, f.fov);
        // the shells (an own one comes from the muzzle in front of the camera) and their trails
        let gone: Vec<u32> = g.shells.keys().copied().filter(|k| !f.shells.iter().any(|x| x.key == *k)).collect();
        for k in gone {
            if let Some(v) = g.shells.remove(&k) {
                for i in v.parts {
                    g.s.remove(i)?;
                }
            }
        }
        // (a puff is born when the shell was there: at 60 frames a second or at 5 the same trail)
        let mut puffs: Vec<(f64, Vec3, Vec3)> = Vec::new();
        for x in &f.shells {
            let pos = if x.own { x.pos + (muzzle_world - f.eye) * x.muzzle } else { x.pos };
            let t = game_render3d::transform(&game::Transform { pos, rot: Quat::from_rotation_arc(Vec3::new(0.0, 0.0, 1.0), x.dir), scale: [1.0; 3] });
            match g.shells.get_mut(&x.key) {
                Some(i) => {
                    for k in &i.parts {
                        g.s.set_transform(*k, &t)?;
                    }
                    let way = pos - i.last;
                    let len = way.length();
                    let mut at = PUFF_STEP - i.left;
                    while at <= len && len < 20.0 {
                        puffs.push((at / len, i.last + way * (at / len) - x.dir * 0.16, x.dir * -1.0));
                        at += PUFF_STEP;
                    }
                    // (the way since the last puff)
                    i.left = (len + PUFF_STEP - at).clamp(0.0, PUFF_STEP);
                    i.last = pos;
                }
                None => {
                    let mut parts = Vec::new();
                    for (mesh, material) in &g.shell {
                        parts.push(g.s.add(render3d::Instance { mesh: *mesh, material: *material, transform: t })?);
                    }
                    g.shells.insert(x.key, ShellInst { parts, last: pos, left: 0.0 });
                }
            }
        }
        puffs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
        let from = g.time.min(f.time);
        for (at, p, d) in puffs {
            g.s.set_time(from + (f.time - from) * at);
            g.s.emit(g.em.trail, [p.x, p.y, p.z], [d.x, d.y, d.z], 1)?;
            g.s.emit(g.em.glow, [p.x, p.y, p.z], [d.x, d.y, d.z], 1)?;
        }
        // the effects
        g.time = f.time;
        g.s.set_time(f.time);
        for fx in self.fx.drain(..) {
            let v = |p: Vec3| [p.x, p.y, p.z];
            let tracer = match fx {
                Fx::MuzzleOwn { weapon } => {
                    // the flash grows and shrinks with the weapon
                    let scale = look::vm_scale(&gun, aspect) * FLASH_SIZE[weapon as usize & 3];
                    if scale != g.em.muzzle_vm_scale {
                        let m = (scale / look::VM_TUNED) as f32;
                        let mut e = g.em.muzzle_vm_e;
                        e.size = [e.size[0] * m, e.size[1] * m];
                        e.radius *= m;
                        e.speed = [e.speed[0] * m, e.speed[1] * m];
                        g.s.set_emitter(g.em.muzzle_vm, &e)?;
                        g.em.muzzle_vm_scale = scale;
                    }
                    g.s.emit(g.em.muzzle_vm, v(muzzle_cam), v(muzzle_dir), FLASH[weapon as usize & 3])?;
                    None
                }
                Fx::Muzzle { at, dir, weapon } => {
                    // (in the world it grows less: a figure's flash must not hide the figure)
                    let k = 1.0 + (FLASH_SIZE[weapon as usize & 3] as f32 - 1.0) * 0.4;
                    let mut e = g.em.muzzle_e;
                    e.size = [e.size[0] * k, e.size[1] * k];
                    e.speed = [e.speed[0] * k, e.speed[1] * k];
                    g.s.set_emitter(g.em.muzzle, &e)?;
                    g.s.emit(g.em.muzzle, v(at), v(dir), FLASH[weapon as usize & 3])?;
                    None
                }
                Fx::Tracer { from, to, weapon } => Some((from, to, weapon)),
                Fx::TracerOwn { to, weapon } => Some((muzzle_world, to, weapon)),
                Fx::Burst { at } => {
                    let up = [0.0, 1.0, 0.0];
                    // (the flash is one large disc: a little up and towards the eye, so that the ground does not cut it;
                    // a burst next to the eye has none and is thin: it must not turn the whole picture white)
                    let away = f.eye - at;
                    let near = away.length_sq() < NEAR_BURST * NEAR_BURST;
                    if !near {
                        g.s.emit(g.em.flash, v(at + away.normalize_or_zero() * 0.8 + Vec3::new(0.0, 0.9, 0.0)), up, 1)?;
                    }
                    let n = if near { 4 } else { 1 };
                    g.s.emit(g.em.smoke, v(at), up, 26 / n)?;
                    g.s.emit(g.em.fire, v(at), up, 46 / n)?;
                    g.s.emit(g.em.shards, v(at), up, 40)?;
                    None
                }
                Fx::Impact { at, normal } => {
                    g.s.emit(g.em.sparks, v(at), v(normal), 8)?;
                    g.s.emit(g.em.dust, v(at), v(normal), 5)?;
                    None
                }
                Fx::Hit { at } => {
                    g.s.emit(g.em.sparks, v(at), [0.0, 1.0, 0.0], 14)?;
                    None
                }
                Fx::Poof { at, color } => {
                    g.em.poof_e.color = [[color[0], color[1], color[2], 0.9], [color[0] * 0.6, color[1] * 0.6, color[2] * 0.6, 0.0]];
                    g.s.set_emitter(g.em.poof, &g.em.poof_e)?;
                    g.s.emit(g.em.poof, v(at), [0.0, 1.0, 0.0], 40)?;
                    None
                }
            };
            if let Some((from, to, weapon)) = tracer {
                let d = to - from;
                let len = d.length();
                if len > 1.0 {
                    let life = (len / 260.0) as f32;
                    let width = 0.035 * TRACER[weapon as usize & 3];
                    g.em.tracer_e.life = [life, life];
                    g.em.tracer_e.size = [width, width];
                    g.s.set_emitter(g.em.tracer, &g.em.tracer_e)?;
                    g.s.emit(g.em.tracer, v(from), v(d * (1.0 / len)), 1)?;
                }
            }
        }
        self.stats.instances = g.s.len() as usize;
        Ok(())
    }

    /// set the camera, sync, prepare (a frame of size w x h follows with record)
    pub fn prepare(&mut self, w: u32, h: u32) -> gpu::Result<()> {
        let aspect = w as f64 / h.max(1) as f64;
        self.apply_gfx(w, h)?;
        self.switch_map()?;
        self.sync(aspect)?;
        let (w, h) = self.resolved().size(w, h);
        let f = &self.frame;
        let mut fp = FirstPerson::new(f.eye);
        fp.yaw = f.yaw;
        fp.pitch = f.pitch;
        let cam = game_render3d::camera(&fp.view(), f.fov, aspect, 0.05, f64::INFINITY);
        if let Some(g) = self.gpu.as_mut() {
            g.r.set_size(w, h)?;
            g.s.set_camera(&cam);
            g.s.prepare(&mut g.r)?;
        }
        self.stats.frames += 1;
        Ok(())
    }

    /// record the prepared frame
    pub fn record<'a>(&'a self, e: &mut CommandEncoder<'a>, target: ColorAttachment<'a>, depth: Option<gpu::DepthAttachment<'a>>) -> gpu::Result<()> {
        let Some(g) = &self.gpu else { return Err(gpu::GpuError::Invalid("not attached")) };
        let c = self.sky;
        let clear = [c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32];
        // (drawn smaller: into the image, then over the target; a depth buffer of the caller's has the target's size)
        if let (Some(u), None) = (&g.up, depth.as_ref()) {
            if let Some(small) = u.target() {
                g.r.record(e, &g.s, ColorAttachment { clear, ..small }, None)?;
                u.draw(e, target);
                return Ok(());
            }
        }
        g.r.record(e, &g.s, ColorAttachment { clear, ..target }, depth)
    }
}

fn emitters(s: &mut Scene) -> gpu::Result<Emitters> {
    let mut m = Emitter::new(11);
    m.viewmodel = true;
    m.life = [0.035, 0.07];
    m.speed = [0.3, 1.5];
    m.spread = 0.7;
    m.radius = 0.01;
    m.size = [0.07, 0.015];
    m.color = [[3.0, 2.0, 0.7, 1.0], [1.5, 0.5, 0.1, 0.0]];
    let muzzle_vm = s.add_emitter(&m)?;
    let mut w = m;
    w.seed = 12;
    w.viewmodel = false;
    w.size = [0.28, 0.05];
    let muzzle = s.add_emitter(&w)?;
    let mut t = Emitter::new(13);
    t.shape = ParticleShape::Streak;
    t.stretch = 0.012;
    t.speed = [260.0, 260.0];
    t.size = [0.035, 0.035];
    t.color = [[4.0, 3.6, 2.2, 0.9], [4.0, 3.0, 1.4, 0.5]];
    let tracer = s.add_emitter(&t)?;
    let mut k = Emitter::new(14);
    k.shape = ParticleShape::Streak;
    k.stretch = 0.03;
    k.life = [0.15, 0.35];
    k.speed = [3.0, 8.0];
    k.spread = 1.0;
    k.size = [0.035, 0.01];
    k.gravity = 9.0;
    k.color = [[5.0, 3.0, 1.0, 1.0], [2.0, 0.6, 0.1, 0.0]];
    let sparks = s.add_emitter(&k)?;
    let mut d = Emitter::new(15);
    d.blend = ParticleBlend::Alpha;
    d.life = [0.35, 0.7];
    d.speed = [0.3, 1.2];
    d.spread = 1.2;
    d.size = [0.15, 0.55];
    d.drag = 2.0;
    d.color = [[0.62, 0.6, 0.57, 0.55], [0.62, 0.6, 0.57, 0.0]];
    let dust = s.add_emitter(&d)?;
    let mut p = Emitter::new(16);
    p.blend = ParticleBlend::Alpha;
    p.life = [0.5, 0.9];
    p.speed = [1.0, 3.0];
    p.spread = core::f32::consts::PI;
    p.radius = 0.3;
    p.size = [0.35, 0.85];
    p.gravity = -1.0;
    p.drag = 3.0;
    let poof = s.add_emitter(&p)?;
    let mut a = Emitter::new(17);
    a.blend = ParticleBlend::Alpha;
    a.life = [0.45, 0.8];
    a.speed = [0.1, 0.7];
    a.spread = 0.9;
    a.radius = 0.03;
    a.size = [0.17, 0.42];
    a.gravity = -0.4;
    a.drag = 2.0;
    a.color = [[0.82, 0.80, 0.76, 0.55], [0.66, 0.64, 0.62, 0.0]];
    let trail = s.add_emitter(&a)?;
    let mut g = Emitter::new(18);
    g.life = [0.05, 0.14];
    g.speed = [0.5, 2.5];
    g.spread = 0.3;
    g.radius = 0.02;
    g.size = [0.15, 0.03];
    g.color = [[4.0, 1.8, 0.5, 1.0], [2.0, 0.4, 0.1, 0.0]];
    let glow = s.add_emitter(&g)?;
    // a burst is as large as its damage reaches, about (rules::SPLASH_RADIUS)
    let mut h = Emitter::new(19);
    h.life = [0.07, 0.11];
    h.speed = [0.0, 0.2];
    h.size = [2.5, 1.5];
    h.color = [[0.9, 0.55, 0.14, 0.7], [0.6, 0.2, 0.03, 0.0]];
    let flash = s.add_emitter(&h)?;
    let mut b = Emitter::new(20);
    b.blend = ParticleBlend::Alpha;
    b.life = [0.22, 0.46];
    b.speed = [2.5, 13.0];
    b.spread = core::f32::consts::PI;
    b.radius = 0.25;
    b.size = [1.0, 0.4];
    b.drag = 5.5;
    b.gravity = -2.5;
    b.color = [[1.5, 0.85, 0.08, 0.95], [0.85, 0.10, 0.02, 0.4]];
    let fire = s.add_emitter(&b)?;
    let mut o = Emitter::new(21);
    o.blend = ParticleBlend::Alpha;
    o.life = [0.6, 1.15];
    o.speed = [1.0, 7.0];
    o.spread = core::f32::consts::PI;
    o.radius = 0.4;
    o.size = [0.7, 1.7];
    o.drag = 3.2;
    o.gravity = -1.6;
    o.color = [[0.50, 0.46, 0.44, 0.62], [0.40, 0.38, 0.38, 0.0]];
    let smoke = s.add_emitter(&o)?;
    let mut q = Emitter::new(22);
    q.shape = ParticleShape::Streak;
    q.stretch = 0.035;
    q.life = [0.25, 0.6];
    q.speed = [6.0, 15.0];
    q.spread = core::f32::consts::PI;
    q.size = [0.06, 0.015];
    q.gravity = 14.0;
    q.drag = 1.0;
    q.color = [[5.0, 3.2, 1.0, 1.0], [2.5, 0.6, 0.1, 0.0]];
    let shards = s.add_emitter(&q)?;
    Ok(Emitters { muzzle_vm, muzzle_vm_e: m, muzzle_vm_scale: look::VM_TUNED, muzzle, muzzle_e: w, tracer, sparks, dust, poof, trail, glow, flash, fire, smoke, shards, tracer_e: t, poof_e: p })
}

impl ui::GpuContent for View {
    fn attach(&mut self, dev: &Device) -> gpu::Result<()> {
        self.gpu = None;
        self.gpu = Some(self.build(dev)?);
        Ok(())
    }

    fn detach(&mut self) {
        self.gpu = None;
    }

    fn draw<'a>(&'a mut self, e: &mut CommandEncoder<'a>, target: ColorAttachment<'a>, (w, h): (u32, u32)) -> gpu::Result<()> {
        self.prepare(w, h)?;
        let me: &'a Self = self;
        me.record(e, target, None)
    }

    fn submitted(&mut self, id: SubmitId) {
        if let Some(g) = &mut self.gpu {
            g.s.submitted(id);
        }
    }
}

impl View {
    /// attach outside a gpu_view (offscreen: tests, the measurement)
    pub fn attach_to(&mut self, dev: &Device) -> gpu::Result<()> {
        ui::GpuContent::attach(self, dev)
    }

    /// the frame went to the queue (offscreen)
    pub fn submitted_as(&mut self, id: SubmitId) {
        ui::GpuContent::submitted(self, id)
    }
}
