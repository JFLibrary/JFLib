// shadow -- the sun's cascaded shadow maps (G5c; docs/RENDER3D.md "Schatten"): one Depth32Float array of
// CASCADES_MAX layers owned by the Renderer, group 2 of the main pass with a linear comparison sampler, and the
// cascades' geometry on the CPU in f64.
//
// A cascade covers a slice of the camera's view (splits between uniform and logarithmic) by the bounding
// sphere of the slice: its radius depends only on the camera's field of view and the splits, so turning the
// camera changes nothing in the map's scale; its centre is snapped to the map's texel grid in the light's
// basis, in world coordinates (f64, not relative to the origin), so moving the camera moves the map by whole
// texels only.  Light space: z towards the sun, x and y from a fixed reference (world y, or x for a sun
// overhead).  Depth is reverse Z (the near plane, towards the sun, at 1), the planes of the visibility
// test are the box's four sides and its far side; there is no near plane: casters between the sun and the
// cascade stay in the list and are flattened onto the near plane by the vertex shader (pancaking).
//
// The map stays in Layout::Sampled between frames: a cascade's pass takes its layer from Sampled to
// DepthTarget and back (the pass's own barriers: the last frame's fragment reads before the depth writes, the
// depth writes before this frame's fragment reads).

use alloc::vec::Vec;

use gpu::*;

use crate::math::{self, V3};

/// the most cascades of the sun
pub const CASCADES_MAX: usize = 4;

/// the sun's shadows: cascaded shadow maps (Scene::set_shadows)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadows {
    /// 1 ..= CASCADES_MAX
    pub cascades: u32,
    /// texels a side of each cascade's map (16 ..= 8192)
    pub size: u32,
    /// how far along the view shadows reach (the last cascade's far end)
    pub distance: f64,
    /// how the slices are split: 0 uniform, 1 logarithmic
    pub split: f64,
    /// how far towards the sun beyond a cascade's sphere casters keep their depth; nearer the sun they are
    /// flattened onto the near plane and still cast (a triangle crossing that plane gets a wrong depth)
    pub reach: f64,
}

impl Shadows {
    /// 4 cascades of 2048 texels up to 100 from the eye, split 0.75, reach 100: the default for level Voll
    pub const DEFAULT: Shadows = Shadows { cascades: 4, size: 2048, distance: 100.0, split: 0.75, reach: 100.0 };
    /// (G5e3) 2 cascades of 1024 texels, the rest as DEFAULT (up to 100, split 0.75, reach 100): the default for level
    /// Basis (the browser, older and weak GPUs, phones), half the shadows' GPU time or less, coarser texels near the
    /// camera (docs/RENDER3D.md)
    pub const BASIS: Shadows = Shadows { cascades: 2, size: 1024, ..Shadows::DEFAULT };

    /// (G5e3) the default for a device of this level: BASIS on Basis, DEFAULT on Voll
    /// (`Shadows::for_level(dev.level())`)
    pub const fn for_level(level: Level) -> Shadows {
        match level {
            Level::Basis => Shadows::BASIS,
            _ => Shadows::DEFAULT,
        }
    }

    pub(crate) fn check(&self) -> Result<()> {
        let fine = (1..=CASCADES_MAX as u32).contains(&self.cascades) && (16..=8192).contains(&self.size) && self.distance.is_finite() && self.distance > 0.0
            && self.split.is_finite() && (0.0..=1.0).contains(&self.split) && self.reach.is_finite() && self.reach >= 0.0;
        if fine { Ok(()) } else { Err(GpuError::Invalid("Shadows: 1 ..= 4 cascades, 16 ..= 8192 texels, distance > 0, split 0 ..= 1, reach >= 0")) }
    }
}

/// a cascade as the CPU computed it for a frame (Scene::cascades)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cascade {
    /// the slice of the view it covers (distances along the camera's forward)
    pub near: f64,
    pub far: f64,
    /// its sphere's centre after snapping (world coordinates), its radius, one texel in world units
    pub center: [f64; 3],
    pub radius: f64,
    pub texel: f64,
    /// the light's basis: x and y of the map, z towards the sun
    pub axes: [[f64; 3]; 3],
    /// the depth range along z (world, absolute): far side, near side
    pub z_far: f64,
    pub z_near: f64,
}

/// the light's basis for a sun direction (towards the sun, any length)
pub(crate) fn light_axes(dir: V3) -> [V3; 3] {
    let l = math::norm(dir);
    let up = if l[1].abs() < 0.99 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let x = math::norm(math::cross(up, l));
    [x, math::cross(l, x), l]
}

/// the cascades of a camera: slices, spheres, snapped centres
pub(crate) fn cascades(cam: &crate::Camera, sun: V3, s: &Shadows) -> Vec<Cascade> {
    let axes = light_axes(sun);
    let n = s.cascades as usize;
    let near = cam.near;
    // (G7f) an orthographic camera: its box from near to its far plane or the shadows' distance, split uniformly (the
    // logarithmic split is for a perspective view's depth)
    let far = match cam.ortho {
        Some(_) => s.distance.min(cam.far).max(near + 1e-6 * near.abs().max(1.0)),
        None => s.distance.max(near * 1.0001),
    };
    let ty = math::tan(cam.fov_y * 0.5);
    let tx = ty * cam.aspect;
    let k2 = tx * tx + ty * ty;
    let mut out = Vec::with_capacity(n);
    let split = |i: usize| -> f64 {
        if i == 0 {
            return near;
        }
        if i == n {
            return far;
        }
        let t = i as f64 / n as f64;
        if cam.ortho.is_some() {
            return near + (far - near) * t;
        }
        s.split * near * math::pow(far / near, t) + (1.0 - s.split) * (near + (far - near) * t)
    };
    for i in 0..n {
        let (a, b) = (split(i), split(i + 1));
        // the smallest sphere around the slice with its centre on the view's axis; (G7f) orthographic: around the box
        let mut c = (a + b) * (1.0 + k2) * 0.5;
        let r2 = if let Some(h) = cam.ortho {
            c = (a + b) * 0.5;
            let (hx, hy, hz) = (0.5 * h * cam.aspect, 0.5 * h, 0.5 * (b - a));
            hx * hx + hy * hy + hz * hz
        } else if c >= b {
            c = b;
            b * b * k2
        } else {
            (c - a) * (c - a) + a * a * k2
        };
        let radius = math::sqrt(r2);
        let texel = 2.0 * radius / s.size as f64;
        let mid = math::add(cam.eye, math::mul(cam.forward, c));
        // snapped to whole texels in the light's x and y, in world coordinates
        let snap = |v: f64| math::floor(v / texel + 0.5) * texel;
        let (cx, cy, cz) = (snap(math::dot(mid, axes[0])), snap(math::dot(mid, axes[1])), math::dot(mid, axes[2]));
        let center = math::add(math::add(math::mul(axes[0], cx), math::mul(axes[1], cy)), math::mul(axes[2], cz));
        out.push(Cascade { near: a, far: b, center, radius, texel, axes, z_far: cz - radius, z_near: cz + radius + s.reach });
    }
    out
}

impl Cascade {
    /// the 60 floats of a view's uniform block relative to origin (as Camera::view_block): an orthographic
    /// view_proj, the planes (four sides, the far side; no near plane), the centre in place of the eye, (G5d) the
    /// camera's eye and fy for the detail levels (`lod`, from Camera::view_block: a shadow takes its caster's pick), (G7f)
    /// whether that camera is orthographic
    pub(crate) fn view_block(&self, origin: V3, lod: [f32; 4], lod_ortho: f32) -> [f32; 60] {
        let [x, y, l] = self.axes;
        let r = self.radius;
        let (ox, oy, oz) = (math::dot(origin, x) - math::dot(self.center, x), math::dot(origin, y) - math::dot(self.center, y), math::dot(origin, l));
        let depth = self.z_near - self.z_far;
        let rows = [[x[0] / r, x[1] / r, x[2] / r, ox / r], [y[0] / r, y[1] / r, y[2] / r, oy / r],
                    [l[0] / depth, l[1] / depth, l[2] / depth, (oz - self.z_far) / depth], [0.0, 0.0, 0.0, 1.0]];
        let mut out = [0.0f32; 60];
        out[48..52].copy_from_slice(&lod);
        out[56] = lod_ortho;
        for c in 0..4 {
            for (k, row) in rows.iter().enumerate() {
                out[c * 4 + k] = row[c] as f32;
            }
        }
        // inside: dot(n, p) + d >= 0, a little outwards for what rounding to f32 costs
        let plane = |n: V3, d: f64| -> [f32; 4] { [n[0] as f32, n[1] as f32, n[2] as f32, (d + d.abs() * 5e-7 + r * 1e-6) as f32] };
        let planes = [plane(x, ox + r), plane(math::mul(x, -1.0), r - ox), plane(y, oy + r), plane(math::mul(y, -1.0), r - oy), plane(l, oz - self.z_far), [0.0, 0.0, 0.0, 1.0]];
        for (k, p) in planes.iter().enumerate() {
            out[16 + k * 4..20 + k * 4].copy_from_slice(p);
        }
        let e = math::sub(self.center, origin);
        out[40] = e[0] as f32;
        out[41] = e[1] as f32;
        out[42] = e[2] as f32;
        out
    }

    /// draw.wgsl's Cascade: rows to (u, v, depth) of the map relative to origin, a texel, depth per unit
    pub(crate) fn receiver(&self, origin: V3) -> [f32; 16] {
        let [x, y, l] = self.axes;
        let r = self.radius;
        let (ox, oy, oz) = (math::dot(origin, x) - math::dot(self.center, x), math::dot(origin, y) - math::dot(self.center, y), math::dot(origin, l));
        let depth = self.z_near - self.z_far;
        let u = [0.5 * x[0] / r, 0.5 * x[1] / r, 0.5 * x[2] / r, 0.5 * ox / r + 0.5];
        let v = [-0.5 * y[0] / r, -0.5 * y[1] / r, -0.5 * y[2] / r, -0.5 * oy / r + 0.5];
        let d = [l[0] / depth, l[1] / depth, l[2] / depth, (oz - self.z_far) / depth];
        let mut out = [0.0f32; 16];
        for k in 0..4 {
            out[k] = u[k] as f32;
            out[4 + k] = v[k] as f32;
            out[8 + k] = d[k] as f32;
        }
        out[12] = self.texel as f32;
        out[13] = (1.0 / depth) as f32;
        out
    }
}

/// the renderer's shadow map, its environment's cube (G5c), (GAME2 wave 2b) its detail table, and group 2
pub(crate) struct ShadowMap {
    pub tex: Texture,
    pub layers: Vec<TextureView>,
    array: TextureView,
    pub size: u32,
    sampler: Sampler,
    env: Texture,
    env_view: TextureView,
    env_sampler: Sampler,
    /// (GAME2 wave 2b) look.wgsl's details (look.rs; draw.wgsl's entry points do not read it)
    details: Buffer,
    /// (GAME2 engine wave 1) the maps of the shadows beyond the cascades (far_shadow.rs; look.wgsl's); counts their textures
    pub far: crate::far_shadow::FarMap,
    pub far_gen: u64,
    /// (engine wave 1) the air's block, the noise of its clouds (air.rs; look.wgsl reads them for the clouds' shadows)
    pub air: crate::air::Shared,
    /// counts the maps and the noises: who else binds them follows (air.rs)
    pub version: u32,
    pub layout: BindGroupLayout,
    pub group: BindGroup,
}

impl ShadowMap {
    pub fn new(dev: &Device, details: &Buffer) -> Result<ShadowMap> {
        let layout = dev.create_bind_group_layout(&[
            Binding { binding: 0, kind: BindingKind::Texture, stages: Stages::FRAGMENT },
            Binding { binding: 1, kind: BindingKind::Sampler, stages: Stages::FRAGMENT },
            Binding { binding: 2, kind: BindingKind::Texture, stages: Stages::FRAGMENT },
            Binding { binding: 3, kind: BindingKind::Sampler, stages: Stages::FRAGMENT },
            Binding { binding: 4, kind: BindingKind::StorageBufferRead, stages: Stages::FRAGMENT },
            // (GAME2 engine wave 1) the far shadows' maps, their block
            Binding { binding: 8, kind: BindingKind::Texture, stages: Stages::FRAGMENT },
            Binding { binding: 10, kind: BindingKind::UniformBuffer, stages: Stages::FRAGMENT },
            Binding { binding: 5, kind: BindingKind::UniformBuffer, stages: Stages::FRAGMENT },
            Binding { binding: 6, kind: BindingKind::Texture, stages: Stages::FRAGMENT },
            Binding { binding: 7, kind: BindingKind::Sampler, stages: Stages::FRAGMENT },
        ])?;
        let air = crate::air::Shared::new(dev)?;
        let sampler = dev.create_sampler(&SamplerDesc { compare: Some(Compare::GreaterEqual), mip: Filter::Nearest, ..SamplerDesc::LINEAR })?;
        let env_sampler = dev.create_sampler(&SamplerDesc::LINEAR)?;
        let env = crate::env::placeholder(dev)?;
        let env_view = env.create_view(&ViewDesc { dim: ViewDim::Cube, base_mip: 0, mips: 0, base_layer: 0, layers: 0 })?;
        let (tex, layers, array) = ShadowMap::texture(dev, 1)?;
        let far = crate::far_shadow::FarMap::new(dev)?;
        let group = ShadowMap::make_group(dev, &layout, &array, &sampler, &env_view, &env_sampler, details, &far, &air)?;
        Ok(ShadowMap { tex, layers, array, size: 1, sampler, env, env_view, env_sampler, details: details.clone(), far, far_gen: 0, air, version: 0, layout, group })
    }

    /// (engine wave 1) the whole map, all its layers
    pub fn map(&self) -> &TextureView {
        &self.array
    }

    /// (engine wave 1) the noise of clouds and fog (air.rs), made with the first scene that has air
    pub fn set_noise(&mut self, dev: &Device, noise: Texture) -> Result<()> {
        self.air.noise = noise;
        self.air.made = true;
        self.version += 1;
        self.group = ShadowMap::make_group(dev, &self.layout, &self.array, &self.sampler, &self.env_view, &self.env_sampler, &self.details, &self.far, &self.air)?;
        Ok(())
    }

    /// (G5c) a new environment cube (the old one goes when the GPU is done with it)
    pub fn set_env(&mut self, dev: &Device, env: Texture) -> Result<()> {
        let view = env.create_view(&ViewDesc { dim: ViewDim::Cube, base_mip: 0, mips: 0, base_layer: 0, layers: 0 })?;
        self.group = ShadowMap::make_group(dev, &self.layout, &self.array, &self.sampler, &view, &self.env_sampler, &self.details, &self.far, &self.air)?;
        self.env = env;
        self.env_view = view;
        Ok(())
    }

    /// a map of size x size x CASCADES_MAX, cleared and left in Layout::Sampled (its own submission)
    fn texture(dev: &Device, size: u32) -> Result<(Texture, Vec<TextureView>, TextureView)> {
        let tex = dev.create_texture(&TextureDesc { width: size, height: size, depth: 1, layers: CASCADES_MAX as u32, mips: 1, format: Format::Depth32Float,
                                                    usage: TextureUsage::DEPTH_TARGET | TextureUsage::SAMPLED, cube: false })?;
        let mut layers = Vec::with_capacity(CASCADES_MAX);
        for k in 0..CASCADES_MAX as u32 {
            layers.push(tex.create_view(&ViewDesc { dim: ViewDim::D2, base_mip: 0, mips: 1, base_layer: k, layers: 1 })?);
        }
        let array = tex.create_view(&ViewDesc { dim: ViewDim::D2Array, base_mip: 0, mips: 1, base_layer: 0, layers: 0 })?;
        let mut e = dev.encoder()?;
        for v in &layers {
            e.begin_render(&RenderPassDesc { color: &[], depth: Some(DepthAttachment { view: v, load: Load::Clear, clear: crate::DEPTH_CLEAR, store: true,
                                                                                        before: Layout::Undefined, after: Layout::Sampled }) });
            e.end_render();
        }
        dev.queue().submit([e.finish()?])?;
        Ok((tex, layers, array))
    }

    #[allow(clippy::too_many_arguments)]
    fn make_group(dev: &Device, layout: &BindGroupLayout, array: &TextureView, sampler: &Sampler, env: &TextureView, env_sampler: &Sampler, details: &Buffer,
                  far: &crate::far_shadow::FarMap, air: &crate::air::Shared) -> Result<BindGroup> {
        dev.create_bind_group(&BindGroupDesc { layout, entries: &[BindEntry { binding: 0, resource: Resource::Texture(array) }, BindEntry { binding: 1, resource: Resource::Sampler(sampler) },
                                                                 BindEntry { binding: 2, resource: Resource::Texture(env) }, BindEntry { binding: 3, resource: Resource::Sampler(env_sampler) },
                                                                 BindEntry { binding: 4, resource: Resource::Buffer { buffer: details, offset: 0, size: 0 } },
                                                                 BindEntry { binding: 5, resource: Resource::Buffer { buffer: &air.ubo, offset: 0, size: 0 } },
                                                                 BindEntry { binding: 6, resource: Resource::Texture(air.noise.view()) }, BindEntry { binding: 7, resource: Resource::Sampler(&air.rep) },
                                                                 BindEntry { binding: 8, resource: Resource::Texture(&far.array) },
                                                                 BindEntry { binding: 10, resource: Resource::Buffer { buffer: &far.ubo, offset: 0, size: 0 } }] })
    }

    /// (GAME2 engine wave 1) the far shadows have other textures: group 2 binds them
    pub fn regroup(&mut self, dev: &Device) -> Result<()> {
        self.group = ShadowMap::make_group(dev, &self.layout, &self.array, &self.sampler, &self.env_view, &self.env_sampler, &self.details, &self.far, &self.air)?;
        Ok(())
    }

    /// (GAME2 wave 2b) a larger detail table (look.rs): group 2 binds it
    pub fn set_details(&mut self, dev: &Device, details: &Buffer) -> Result<()> {
        self.group = ShadowMap::make_group(dev, &self.layout, &self.array, &self.sampler, &self.env_view, &self.env_sampler, details, &self.far, &self.air)?;
        self.details = details.clone();
        Ok(())
    }

    /// a map of this size (a new one, the old one goes when the GPU is done with it)
    pub fn ensure(&mut self, dev: &Device, size: u32) -> Result<()> {
        if size == self.size {
            return Ok(());
        }
        let (tex, layers, array) = ShadowMap::texture(dev, size)?;
        self.group = ShadowMap::make_group(dev, &self.layout, &array, &self.sampler, &self.env_view, &self.env_sampler, &self.details, &self.far, &self.air)?;
        self.tex = tex;
        self.layers = layers;
        self.array = array;
        self.size = size;
        self.version += 1;
        Ok(())
    }
}

/// (GAME2 wave 4b) the most planes of the casters' test of a cascade (in its uniform block after the view's 60 floats)
pub(crate) const CASTER_PLANES: usize = 12;

/// (GAME2 wave 4b) the camera's view swept toward the sun, as planes (inward unit normal n, d: inside where n.p + d >= 0, world
/// coordinates): a point the camera can see lies in the view's half-spaces (its four sides, its near plane, its far plane
/// when it has one); a caster shadows a point p only from p + t L (t >= 0, L toward the sun), so it lies in the view swept
/// along L.  The sweep keeps every half-space whose inward normal does not point against L (n.L >= 0) and gains, for each
/// pair of one that does (a) and one that does not (b), their positive combination (b.L) a + (-a.L) b, which is parallel to
/// L: valid for the sweep whether or not the two faces share an edge (a positive combination of valid inequalities), and
/// tight along the silhouette edges they share.  A caster whose sphere lies outside one of them shadows nothing the camera
/// sees; the cascades' culling leaves it out (cull.wgsl in_view).  Empty for a sun of no direction.
pub(crate) fn caster_planes(cam: &crate::Camera, sun: V3) -> Vec<(V3, f64)> {
    let l = math::norm(sun);
    if !(l[0].is_finite() && l[1].is_finite() && l[2].is_finite()) || math::dot(l, l) < 0.5 {
        return Vec::new();
    }
    let (e, f, u) = (cam.eye, cam.forward, cam.up);
    let r = math::cross(f, u);
    let mut faces: Vec<(V3, f64)> = Vec::with_capacity(6);
    let mut face = |n: V3, at: V3| {
        let m = math::norm(n);
        faces.push((m, -math::dot(m, at)));
    };
    match cam.ortho {
        Some(h) => {
            let (hw, hh) = (0.5 * h * cam.aspect, 0.5 * h);
            face(r, math::sub(e, math::mul(r, hw)));
            face(math::mul(r, -1.0), math::add(e, math::mul(r, hw)));
            face(u, math::sub(e, math::mul(u, hh)));
            face(math::mul(u, -1.0), math::add(e, math::mul(u, hh)));
        }
        None => {
            let ty = math::tan(cam.fov_y * 0.5);
            let tx = ty * cam.aspect;
            // the sides through the eye: inward normals f t + side
            face(math::add(r, math::mul(f, tx)), e);
            face(math::add(math::mul(r, -1.0), math::mul(f, tx)), e);
            face(math::add(u, math::mul(f, ty)), e);
            face(math::add(math::mul(u, -1.0), math::mul(f, ty)), e);
        }
    }
    face(f, math::add(e, math::mul(f, cam.near)));
    if cam.far.is_finite() {
        face(math::mul(f, -1.0), math::add(e, math::mul(f, cam.far)));
    }
    let mut out: Vec<(V3, f64)> = Vec::with_capacity(CASTER_PLANES);
    for &(n, d) in &faces {
        if math::dot(n, l) >= 0.0 {
            out.push((n, d));
        }
    }
    for &(a, da) in &faces {
        let al = math::dot(a, l);
        if al >= 0.0 {
            continue;
        }
        for &(b, db) in &faces {
            let bl = math::dot(b, l);
            if bl <= 0.0 {
                continue;
            }
            let n = math::add(math::mul(a, bl), math::mul(b, -al));
            let len = math::len(n);
            // (nearly opposite faces combine to nearly nothing: no plane, the test only keeps more)
            if len > 1e-9 {
                out.push((math::mul(n, 1.0 / len), (da * bl - db * al) / len));
            }
        }
    }
    out.truncate(CASTER_PLANES);
    out
}

/// (GAME2 wave 4b) the casters' planes after a cascade's view block: relative to origin, a little outwards for what rounding to
/// f32 costs (as the view's planes), 4 floats each, CASTER_PLANES of them (unused ones keep everything)
pub(crate) fn caster_block(planes: &[(V3, f64)], origin: V3) -> [f32; 4 * CASTER_PLANES] {
    let mut out = [0.0f32; 4 * CASTER_PLANES];
    for k in 0..CASTER_PLANES {
        let p = match planes.get(k) {
            Some(&(n, d)) => {
                let d = d + math::dot(n, origin);
                [n[0] as f32, n[1] as f32, n[2] as f32, (d + (d.abs() + math::len(origin)) * 5e-7) as f32]
            }
            None => [0.0, 0.0, 0.0, 1.0],
        };
        out[4 * k..4 * k + 4].copy_from_slice(&p);
    }
    out
}
