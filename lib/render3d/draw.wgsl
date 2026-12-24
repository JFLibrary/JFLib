// draw: an instance's vertices through its finished matrix (three rows; nothing per vertex beyond that),
// shaded after glTF 2.0's metallic-roughness model (G5c; docs/RENDER3D.md "PBR").  Everything comes from
// storage buffers: the fixed-function fetch of the same data costs three quarters more on the RTX 2070
// SUPER (docs/RENDER3D.md).  A list starts at its first instance on Voll and at pc.first on Basis.  The
// material is read per fragment: small far objects have more vertices than fragments.  Mirrored instances
// run through the same code with a pipeline whose front faces are clockwise; their normals come out right
// through the signed scale.  Lists per alpha class: `fs` draws opaque lists and has no discard (the early depth test
// stays the pipeline's), `fs_mask` MASK lists; both shade alike (`shade`).
//
// Textures (G5b): one texture array per size class (128 << k, k = 0 .. 4) and colour space in group 1, one
// repeating trilinear sampler.  A material's texture word says layer | class << 16 | mode << 20 | linear
// << 28; the array is switched here (each case samples its own binding: no binding arrays in WebGPU and
// lib/wgsl), so any slot can hold either colour space.  The
// common mode, repeating and trilinear, goes to the sampler as it is (textureSampleGrad); the others are
// done here at explicit levels, exactly since a class is a power of two: clamp and mirror by the texel
// centres of the level, nearest filters at a texel's centre, the level from the derivatives as Vulkan
// defines it (rho = the longer of the two derivatives in texels).
//
// Shading (G5c): the BRDF of glTF 2.0 Appendix B (Lambert diffuse, GGX / Trowbridge-Reitz, the separable
// Smith visibility, Schlick's Fresnel), linear light in the units of KHR_lights_punctual (the sun in lux),
// times the scene's exposure, then Khronos PBR Neutral (or no tone mapping) right here: no pass after it.
// Normal maps without a TANGENT attribute: the triangle's tangent frame from the derivatives of the world
// position and the uv (bumped; how that differs from MikkTSpace: docs/RENDER3D.md).  A uniform ambient
// light reaches the surface through the split-sum approximation with its second sum from a table (env_ab,
// dfg.rs); occlusion acts on it only.
//
// Shadows (G5c): the sun's cascades are views of their own (cull.wgsl fills their lists), drawn into the layers
// of a depth array by vs_depth (no fragment shader: opaque lists, and MASK lists without their holes) or vs_shadow +
// fs_shadow (MASK lists' holes), both with a cascade's orthographic view_proj in `view`; the main pass filters them
// with a comparison sampler (sun_shadow).
//
// sRGB (G5e2): an 8-bit target without sRGB (Rgba8Unorm, Bgra8Unorm: a window's swapchain, a view of lib/ui) would
// show the linear light too dark, so the main pass's fragment shaders encode it here when the pipeline sets
// ENCODE_SRGB (RendererDesc::encode_srgb); an sRGB target's hardware encodes by itself, a float target stays linear.
//
// (G7f) Double-sided materials (glTF doubleSided): their lists are drawn without culling by pipelines that set
// DOUBLE_SIDED; a back face (front_facing false: the pipelines of mirrored lists take clockwise faces as front) is lit
// with the whole shading normal turned round, as the glTF sample viewer turns the tangent frame.  Blended materials (glTF
// BLEND): vs_blend draws the sorted list of all blended instances in view in one draw (cull.wgsl, sort.wgsl), cut into
// blocks of one number of vertices (blocks.wgsl; an instance of the draw is a block); it pulls the indices itself from
// the pools (beyond the block's indices it puts the triangle outside the view).  fs_blend drops the
// back faces of single-sided materials (the draw has no culling: it holds mirrored instances and both kinds of faces)
// and returns premultiplied alpha.
//
// (G7f) Orthographic views: the direction to the eye is -forward everywhere (View::dir).  The cartoon look (Material::flags
// 4, MaterialDesc::toon): flat colours, the sun's and the lights' n.l in bands (toon_step), a flat ambient light, a rim
// along the silhouette; emission, exposure and the tone mapper as for PBR.

// (G5e2) encode the colour to sRGB before it goes to the target (lib.rs sets it for 8-bit targets without sRGB)
@id(0) override ENCODE_SRGB: bool = false;
// (G7f) the pipeline draws double-sided materials: back faces are lit from their side
@id(1) override DOUBLE_SIDED: bool = false;
// (GAME2, the region's trees) the pipeline's lists may hold cards of leaves that thin out with the distance (Leaves::cards): MASK, double-sided
@id(9) override LEAF_CARDS: bool = false;

struct View {
    view_proj: mat4x4f,
    planes: array<vec4f, 6>,
    eye: vec4f,
    // (cull.wgsl's: the occlusion test's scales, the detail levels' camera)
    proj: vec4f,
    lod: vec4f,
    // (G7f) forward, w 1: orthographic
    dir: vec4f,
}

// rows of the 3 x 4 matrix; a normal goes through m * (normal * normal_scale), which is the inverse
// transpose of a matrix without shear
struct Instance {
    m0: vec4f,
    m1: vec4f,
    m2: vec4f,
    normal_scale: vec3f,
    material: u32,
}

// a shadow cascade (G5c): rows taking a point (relative to the origin) to (u, v, depth) of its map; info.x
// one texel in world units, info.y the depth of one world unit
struct Cascade {
    u: vec4f,
    v: vec4f,
    d: vec4f,
    info: vec4f,
}

// sun_dir: towards the sun (a unit vector), w the exposure; sun_color: illuminance per channel (lux), w 1
// for the neutral tone mapper, 0 for none; ambient: the radiance of a uniform environment; shadow.x the
// sun's cascades (0: no shadows), shadow.y texels a side of each cascade's map, shadow.z the point and spot
// lights
// env.x the environment's strength (0: Sun::ambient instead), env.y its cube's top level; sh the irradiance's
// 9 harmonics divided by pi
struct Lights {
    sun_dir: vec4f,
    sun_color: vec4f,
    ambient: vec4f,
    shadow: vec4f,
    cascades: array<Cascade, 4>,
    env: vec4f,
    sh: array<vec4f, 9>,
}

// 80 bytes: glTF's metallic-roughness material.  alpha_cutoff < 0: opaque.  Texture words (u32::MAX: none):
// base colour, metallic-roughness, normal, occlusion, then emissive
struct Material {
    base_color: vec4f,
    emissive: vec3f,
    metallic: f32,
    roughness: f32,
    normal_scale: f32,
    occlusion: f32,
    alpha_cutoff: f32,
    textures: vec4u,
    emissive_texture: u32,
    // (G7f) 1: blended, 2: double-sided, 4: the cartoon look
    flags: u32,
    // (G7f) the cartoon look: bands, then softness, rim and its width in 1/255 (a byte each)
    toon: u32,
    // (GAME2, the region's woods) leaves (flags 16): the share of the sun that goes through, what a whole number in u takes, a byte each
    leaves: u32,
}

struct Push {
    first: u32,
}

struct VsOut {
    @builtin(position) position: vec4f,
    @location(0) normal: vec3f,
    @location(1) @interpolate(flat) material: u32,
    @location(2) uv: vec2f,
    // relative to the scene's origin, as the eye
    @location(3) world: vec3f,
    // (GAME2 wave 4b) the detail levels' cross-fade: the high 8 bits of the entry (cull.wgsl), 0 when it does not fade
    @location(4) @interpolate(flat) fade: u32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<uniform> lights: Lights;
@group(0) @binding(3) var<storage, read> materials: array<Material>;
@group(0) @binding(4) var<storage, read> visible: array<u32>;
// (vertex.wgsl, put before this file: vertex_at, vertex_position)
@group(0) @binding(5) var<storage, read> vertices: array<vec4u>;
// (G5c) a point or spot light (KHR_lights_punctual): position relative to the origin and range (0: none);
// colour times intensity (candela) and the kind (1: spot); a spot's axis; its cone as scale and offset of cos
struct Punctual {
    pos_range: vec4f,
    color_kind: vec4f,
    dir: vec4f,
    cone: vec4f,
}
@group(0) @binding(6) var<storage, read> punctual: array<Punctual>;
// sRGB (base colour, emissive) and linear (the others) arrays of 128, 256, 512, 1024, 2048 texels
@group(1) @binding(0) var s0: texture_2d_array<f32>;
@group(1) @binding(1) var s1: texture_2d_array<f32>;
@group(1) @binding(2) var s2: texture_2d_array<f32>;
@group(1) @binding(3) var s3: texture_2d_array<f32>;
@group(1) @binding(4) var s4: texture_2d_array<f32>;
@group(1) @binding(5) var l0: texture_2d_array<f32>;
@group(1) @binding(6) var l1: texture_2d_array<f32>;
@group(1) @binding(7) var l2: texture_2d_array<f32>;
@group(1) @binding(8) var l3: texture_2d_array<f32>;
@group(1) @binding(9) var l4: texture_2d_array<f32>;
@group(1) @binding(10) var smp: sampler;
// (G5c) the split-sum's second sum (A, B) over n.v (x) and roughness (y), 32 x 32 (dfg.rs)
@group(1) @binding(11) var<storage, read> dfg: array<vec2f>;
// (G5c) group 2, the main pass's alone (the shadow passes write the map: WebGPU forbids it bound there):
// the sun's cascades in the layers of one depth array (reverse Z), compared by a linear comparison sampler
@group(2) @binding(0) var shadow_map: texture_depth_2d_array;
@group(2) @binding(1) var shadow_cmp: sampler_comparison;
// (G5c) the environment's cube, level k prefiltered for roughness k / top (env.rs)
@group(2) @binding(2) var env_cube: texture_cube<f32>;
@group(2) @binding(3) var env_smp: sampler;
var<immediate> pc: Push;

const NO_TEXTURE: u32 = 0xffffffffu;
// the mode byte of repeating, trilinear sampling: the sampler's own
const TRILINEAR_REPEAT: u32 = 128u;

// (GAME2 wave 4b) an entry of a visible list: the slot in its low 24 bits (the high 8: the cross-fade, cull.wgsl)
const SLOT_BITS: u32 = 0xffffffu;
// (GAME2, the region's trees) Material::leaves: its cards thin out with the distance
const CARDS: u32 = 131072u;

// (GAME2, the region's trees) a card of leaves (Leaves::cards; lib.rs says how its corners carry its turn): the farther away, the fewer
// of them, each a little larger, so that as much of the crown stays covered.  Every card grows and shrinks about its own middle, by its
// own size on the screen: a crown changes with the distance as smoothly as the distance does, and nothing ever steps
const CARD_BAND: f32 = 0.12;

struct Card {
    position: vec3f,
    uv: vec2f,
}

fn leaf_card(vi: u32, p: vec3f, uv: vec2f, inst: Instance) -> Card {
    let corner = u32(floor(uv.x * 0.125));
    let turn = floor(uv.y);
    // (its corners lie one after the other: the one across)
    let o = vertex_position(vi - corner + ((corner + 2u) & 3u));
    let m = 0.5 * (p + o);
    let c = vec4f(m, 1.0);
    let cw = vec3f(dot(inst.m0, c), dot(inst.m1, c), dot(inst.m2, c));
    let s = length(vec3f(inst.m0.x, inst.m1.x, inst.m2.x));
    let away = select(max(distance(cw, view.lod.xyz), 0.01), 1.0, view.dir.w != 0.0);
    let size = distance(p, o) * s * view.lod.w / away;
    let share = clamp(size * CARD_FULL, CARD_LEAST, 1.0);
    let part = share * (1.0 + CARD_BAND);
    let there = clamp((part - (turn + 0.5) * (1.0 / 64.0)) * (1.0 / CARD_BAND), 0.0, 1.0);
    // (what all of them cover together, those that are just going included)
    let young = clamp((part - 1.0) * (1.0 / CARD_BAND), 0.0, 1.0);
    let all_of = part - CARD_BAND + CARD_BAND / 3.0 * (1.0 - young * young * young);
    var out: Card;
    out.position = m + (p - m) * (there * pow(all_of, -CARD_GROW));
    out.uv = uv - vec2f(8.0 * f32(corner), turn);
    return out;
}
// (Leaves::CARD_..: one over the size at which all are there, the least share of them, how much the others grow for those that are gone)
const CARD_FULL: f32 = 16.0;
const CARD_LEAST: f32 = 0.45;
const CARD_GROW: f32 = 0.50;

@vertex
fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VsOut {
    let entry = visible[pc.first + ii];
    let inst = instances[entry & SLOT_BITS];
    let v = vertex_at(vi);
    var card = Card(v.position_u.xyz, vec2f(v.position_u.w, v.normal_v.w));
    if LEAF_CARDS {
        if (materials[inst.material].leaves & CARDS) != 0u {
            card = leaf_card(vi, card.position, card.uv, inst);
        }
    }
    let p = vec4f(card.position, 1.0);
    let world = vec4f(dot(inst.m0, p), dot(inst.m1, p), dot(inst.m2, p), 1.0);
    let n = v.normal_v.xyz * inst.normal_scale;
    var out: VsOut;
    out.position = view.view_proj * world;
    out.normal = vec3f(dot(inst.m0.xyz, n), dot(inst.m1.xyz, n), dot(inst.m2.xyz, n));
    out.material = inst.material;
    out.uv = card.uv;
    out.world = world.xyz;
    out.fade = entry >> 24u;
    return out;
}

// (GAME2 wave 4b) the pixel is not this level's in the cross-fade: an 8 x 8 Bayer pattern's threshold against the coarser
// level's share q / 128 (fade: q, bit 7 for the finer level); 0 keeps every pixel
fn faded(fade: u32, p: vec2f) -> bool {
    if fade == 0u {
        return false;
    }
    let x = u32(p.x) & 7u;
    let y = u32(p.y) & 7u;
    // the Bayer index from the bits of x and y interleaved (x ^ y in the even places)
    let a = x ^ y;
    let b = ((a & 1u) << 5u) | ((y & 1u) << 4u) | ((a & 2u) << 2u) | ((y & 2u) << 1u) | ((a & 4u) >> 1u) | ((y & 4u) >> 2u);
    // the coarser level takes the pattern's cells below its share
    let coarse = b * 2u < (fade & 0x7fu);
    return coarse == ((fade & 0x80u) != 0u);
}

// one array (0 .. 4 sRGB, 5 .. 9 linear) at an explicit level (bilinear inside it)
fn array_level(which: u32, uv: vec2f, layer: u32, level: f32) -> vec4f {
    switch which {
        case 0u: { return textureSampleLevel(s0, smp, uv, layer, level); }
        case 1u: { return textureSampleLevel(s1, smp, uv, layer, level); }
        case 2u: { return textureSampleLevel(s2, smp, uv, layer, level); }
        case 3u: { return textureSampleLevel(s3, smp, uv, layer, level); }
        case 4u: { return textureSampleLevel(s4, smp, uv, layer, level); }
        case 5u: { return textureSampleLevel(l0, smp, uv, layer, level); }
        case 6u: { return textureSampleLevel(l1, smp, uv, layer, level); }
        case 7u: { return textureSampleLevel(l2, smp, uv, layer, level); }
        case 8u: { return textureSampleLevel(l3, smp, uv, layer, level); }
        default: { return textureSampleLevel(l4, smp, uv, layer, level); }
    }
}

// one array's texel at a level
fn array_load(which: u32, c: vec2i, layer: u32, level: i32) -> vec4f {
    switch which {
        case 0u: { return textureLoad(s0, c, layer, level); }
        case 1u: { return textureLoad(s1, c, layer, level); }
        case 2u: { return textureLoad(s2, c, layer, level); }
        case 3u: { return textureLoad(s3, c, layer, level); }
        case 4u: { return textureLoad(s4, c, layer, level); }
        case 5u: { return textureLoad(l0, c, layer, level); }
        case 6u: { return textureLoad(l1, c, layer, level); }
        case 7u: { return textureLoad(l2, c, layer, level); }
        case 8u: { return textureLoad(l3, c, layer, level); }
        default: { return textureLoad(l4, c, layer, level); }
    }
}

// one array, trilinear by the sampler from the derivatives
fn array_grad(which: u32, uv: vec2f, layer: u32, dx: vec2f, dy: vec2f) -> vec4f {
    switch which {
        case 0u: { return textureSampleGrad(s0, smp, uv, layer, dx, dy); }
        case 1u: { return textureSampleGrad(s1, smp, uv, layer, dx, dy); }
        case 2u: { return textureSampleGrad(s2, smp, uv, layer, dx, dy); }
        case 3u: { return textureSampleGrad(s3, smp, uv, layer, dx, dy); }
        case 4u: { return textureSampleGrad(s4, smp, uv, layer, dx, dy); }
        case 5u: { return textureSampleGrad(l0, smp, uv, layer, dx, dy); }
        case 6u: { return textureSampleGrad(l1, smp, uv, layer, dx, dy); }
        case 7u: { return textureSampleGrad(l2, smp, uv, layer, dx, dy); }
        case 8u: { return textureSampleGrad(l3, smp, uv, layer, dx, dy); }
        default: { return textureSampleGrad(l4, smp, uv, layer, dx, dy); }
    }
}

// mirrored repeat (2) as a coordinate in 0 ..= 1: at the seam both sides are the edge texel
fn mirror(u: f32) -> f32 {
    let t = u - 2.0 * floor(u * 0.5);
    return select(t, 2.0 - t, t > 1.0);
}

// a coordinate on a level of n texels for the repeating sampler: wrap 0 repeat, 1 clamp to edge, 2 mirrored
// repeat (clamped on the mirrored coordinate)
fn wrap_coord(u: f32, wrap: u32, n: f32) -> f32 {
    var x = u;
    if wrap == 2u {
        x = mirror(x);
    }
    if wrap != 0u {
        x = clamp(x, 0.5 / n, 1.0 - 0.5 / n);
    }
    return x;
}

// the texel of a coordinate on a level of n texels (nearest filtering), wrapped as wrap_coord does
fn wrap_texel(u: f32, wrap: u32, n: f32) -> i32 {
    var x = u;
    if wrap == 2u {
        x = mirror(x);
    }
    var i = floor(x * n);
    if wrap == 0u {
        i = i - n * floor(i / n);
    } else {
        i = clamp(i, 0.0, n - 1.0);
    }
    return i32(i);
}

// a level's colour at uv: nearest filtering loads the texel (exact: a texel's centre through the linear
// sampler mixes in 1/256 of a neighbour on this hardware, which shading can multiply), else bilinear
fn array_at(which: u32, layer: u32, uv: vec2f, wrap: vec2u, size: f32, level: f32, nearest: bool) -> vec4f {
    let n = size / exp2(level);
    if nearest {
        return array_load(which, vec2i(wrap_texel(uv.x, wrap.x, n), wrap_texel(uv.y, wrap.y, n)), layer, i32(level));
    }
    return array_level(which, vec2f(wrap_coord(uv.x, wrap.x, n), wrap_coord(uv.y, wrap.y, n)), layer, level);
}

// a texture word's colour at uv (the derivatives of uv come from uniform control flow), sRGB decoded
fn sample_texture(t: u32, uv: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
    let layer = t & 0xffffu;
    let cls = (t >> 16u) & 15u;
    let mode = (t >> 20u) & 255u;
    let which = cls + 5u * ((t >> 28u) & 1u);
    if mode == TRILINEAR_REPEAT {
        return array_grad(which, uv, layer, dx, dy);
    }
    let size = f32(128u << cls);
    let wrap = vec2u(mode & 3u, (mode >> 2u) & 3u);
    let lod = log2(max(length(dx * size), length(dy * size)));
    if !(lod > 0.0) {
        // magnified: the mag filter on level 0
        return array_at(which, layer, uv, wrap, size, 0.0, (mode & 16u) != 0u);
    }
    let nearest = (mode & 32u) != 0u;
    let mip = mode >> 6u;
    let top = f32(7u + cls);
    if mip == 0u {
        return array_at(which, layer, uv, wrap, size, 0.0, nearest);
    }
    if mip == 1u {
        return array_at(which, layer, uv, wrap, size, min(floor(lod + 0.5), top), nearest);
    }
    let d = min(lod, top);
    let l0 = floor(d);
    let a = array_at(which, layer, uv, wrap, size, l0, nearest);
    if l0 >= top {
        return a;
    }
    return mix(a, array_at(which, layer, uv, wrap, size, l0 + 1.0, nearest), d - l0);
}

// ---------------------------------------------------------------- shadow passes (G5c)

struct ShadowOut {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) material: u32,
    @location(1) uv: vec2f,
}

// a vertex of a cascade (its view_proj, orthographic): casters nearer the sun than the cascade's near plane
// are flattened onto it (pancaking), so they cast without a depth range reaching the sun
fn shadow_position(vi: u32, ii: u32) -> vec4f {
    let inst = instances[visible[pc.first + ii] & SLOT_BITS];
    let p = vec4f(vertex_position(vi), 1.0);
    let world = vec4f(dot(inst.m0, p), dot(inst.m1, p), dot(inst.m2, p), 1.0);
    var out = view.view_proj * world;
    out.z = min(out.z, out.w);
    return out;
}

// depth only: opaque casters (and MASK casters with full shadows)
@vertex
fn vs_depth(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> @builtin(position) vec4f {
    return shadow_position(vi, ii);
}

@vertex
fn vs_shadow(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> ShadowOut {
    var out: ShadowOut;
    out.position = shadow_position(vi, ii);
    let inst = instances[visible[pc.first + ii] & SLOT_BITS];
    let v = vertex_at(vi);
    out.material = inst.material;
    out.uv = vec2f(v.position_u.w, v.normal_v.w);
    return out;
}

// MASK's holes let the sun through (MASK lists only; an opaque material would return at once)
@fragment
fn fs_shadow(f: ShadowOut) {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let m = materials[f.material];
    if m.alpha_cutoff < 0.0 {
        return;
    }
    var a = m.base_color.w;
    if m.textures.x != NO_TEXTURE {
        a = a * sample_texture(m.textures.x, f.uv, dx, dy).w;
    }
    if a < m.alpha_cutoff {
        discard;
    }
}

// ---------------------------------------------------------------- shading

// receivers look up their cascade a little off the surface: along the normal by NORMAL_BIAS texels of the
// cascade (enough for the filter's reach on any slope) and towards the sun by DEPTH_BIAS texels
const NORMAL_BIAS: f32 = 2.0;
const DEPTH_BIAS: f32 = 0.25;

// how much of the sun reaches a point (relative to the origin) with geometric normal ng: the first cascade
// whose map holds it with the filter's reach, 3 x 3 taps of the bilinear comparison (a 4 x 4 texel tent);
// 1 outside all of them
fn sun_shadow(p: vec3f, ng: vec3f) -> f32 {
    let n = u32(lights.shadow.x);
    let size = lights.shadow.y;
    let texel = 1.0 / size;
    for (var k = 0u; k < n; k++) {
        let c = lights.cascades[k];
        let q = vec4f(p + ng * (c.info.x * NORMAL_BIAS), 1.0);
        let s = vec3f(dot(c.u, q), dot(c.v, q), dot(c.d, q));
        let lo = 2.0 * texel;
        if s.x >= lo && s.x <= 1.0 - lo && s.y >= lo && s.y <= 1.0 - lo && s.z >= 0.0 && s.z <= 1.0 {
            let r = s.z + c.info.x * c.info.y * DEPTH_BIAS;
            var sum = 0.0;
            for (var j = -1; j <= 1; j++) {
                for (var i = -1; i <= 1; i++) {
                    sum += textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + vec2f(f32(i), f32(j)) * texel, k, r);
                }
            }
            return sum * (1.0 / 9.0);
        }
    }
    return 1.0;
}

const PI: f32 = 3.141592653589793;
// the least alpha (= roughness squared) the BRDF takes: roughness 0 would divide 0 by 0 at the highlight
const ALPHA_MIN: f32 = 0.001;

// glTF 2.0 Appendix B for one light from l: f = (1 - F) c_diff / pi + F D V with Schlick's F, GGX's D and the
// separable Smith V = G / (4 |N.L| |N.V|); times N.L.  a2 = alpha squared
fn direct(n: vec3f, v: vec3f, l: vec3f, c_diff: vec3f, f0: vec3f, a2: f32) -> vec3f {
    let nl = dot(n, l);
    if !(nl > 0.0) {
        return vec3f(0.0);
    }
    let nv = clamp(dot(n, v), 0.0, 1.0);
    let hv = l + v;
    let h = hv * inverseSqrt(max(dot(hv, hv), 1e-30));
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let vh = clamp(dot(v, h), 0.0, 1.0);
    let x = 1.0 - vh;
    let x2 = x * x;
    let f = f0 + (1.0 - f0) * (x2 * x2 * x);
    let t = nh * nh * (a2 - 1.0) + 1.0;
    let d = a2 / (PI * t * t);
    let vis = 1.0 / ((nl + sqrt(a2 + (1.0 - a2) * nl * nl)) * (nv + sqrt(a2 + (1.0 - a2) * nv * nv)));
    return ((1.0 - f) * c_diff * (1.0 / PI) + f * (d * vis)) * nl;
}

// a point or spot light's light at p (KHR_lights_punctual): 1 / d^2, its range's window clamp(1 - (d / range)^4,
// 0, 1), a spot's smooth cone squared; no shadows
fn punctual_light(q: Punctual, p: vec3f, n: vec3f, v: vec3f, c_diff: vec3f, f0: vec3f, a2: f32) -> vec3f {
    let d = q.pos_range.xyz - p;
    let dist2 = dot(d, d);
    if !(dist2 > 0.0) {
        return vec3f(0.0);
    }
    var att = 1.0 / dist2;
    let range = q.pos_range.w;
    if range > 0.0 {
        let r2 = dist2 / (range * range);
        att = att * clamp(1.0 - r2 * r2, 0.0, 1.0);
    }
    let l = d * inverseSqrt(dist2);
    if q.color_kind.w != 0.0 {
        let t = clamp(dot(q.dir.xyz, -l) * q.cone.x + q.cone.y, 0.0, 1.0);
        att = att * t * t;
    }
    if att == 0.0 {
        return vec3f(0.0);
    }
    return direct(n, v, l, c_diff, f0, a2) * q.color_kind.xyz * att;
}

// the second sum of the split-sum approximation: scale and bias of f0, bilinear in the table (dfg.rs)
fn env_ab(roughness: f32, nv: f32) -> vec2f {
    let x = clamp(nv, 0.0, 1.0) * 31.0;
    let y = clamp(roughness, 0.0, 1.0) * 31.0;
    let i = min(u32(x), 30u);
    let j = min(u32(y), 30u);
    let fx = x - f32(i);
    let fy = y - f32(j);
    let k = j * 32u + i;
    return mix(mix(dfg[k], dfg[k + 1u], fx), mix(dfg[k + 32u], dfg[k + 33u], fx), fy);
}

// the environment's irradiance over pi at a unit normal: its 9 harmonics (a polynomial, no texture)
fn sh_irradiance(n: vec3f) -> vec3f {
    let c = lights.sh;
    return c[0].xyz * 0.282095 + c[1].xyz * (0.488603 * n.y) + c[2].xyz * (0.488603 * n.z) + c[3].xyz * (0.488603 * n.x)
        + c[4].xyz * (1.092548 * n.x * n.y) + c[5].xyz * (1.092548 * n.y * n.z) + c[6].xyz * (0.315392 * (3.0 * n.z * n.z - 1.0))
        + c[7].xyz * (1.092548 * n.x * n.z) + c[8].xyz * (0.546274 * (n.x * n.x - n.y * n.y));
}

// Khronos PBR Neutral: base colours stay as they are below 0.76, highlights are compressed towards white
fn neutral(c: vec3f) -> vec3f {
    let x = min(c.x, min(c.y, c.z));
    let offset = select(0.04, x - 6.25 * x * x, x < 0.08);
    var col = c - offset;
    let peak = max(col.x, max(col.y, col.z));
    if peak < 0.76 {
        return col;
    }
    let d = 0.24;
    let new_peak = 1.0 - d * d / (peak + d - 0.76);
    col = col * (new_peak / peak);
    let g = 1.0 - 1.0 / (0.15 * (peak - new_peak) + 1.0);
    return mix(col, vec3f(new_peak), g);
}

// a normal map's tangent-space normal t on the geometric normal ng: the tangent is the triangle's dp/du
// (from the derivatives of the world position p and of uv), made orthogonal to ng; the bitangent
// cross(ng, tangent) points where v decreases (glTF: +y is up in the image), so mirrored uv and mirrored
// instances come out right.  No uv gradient (uv constant): ng
fn bumped(ng: vec3f, t: vec3f, px: vec3f, py: vec3f, dx: vec2f, dy: vec2f) -> vec3f {
    let det = dx.x * dy.y - dx.y * dy.x;
    if det == 0.0 {
        return ng;
    }
    let s = sign(det);
    let dpdu = (px * dy.y - py * dx.y) * s;
    let dpdv = (py * dx.x - px * dy.x) * s;
    let tt = dpdu - ng * dot(ng, dpdu);
    let lt = dot(tt, tt);
    if !(lt > 0.0) {
        return ng;
    }
    let tn = tt * inverseSqrt(lt);
    var b = cross(ng, tn);
    if dot(b, dpdv) > 0.0 {
        b = -b;
    }
    return normalize(tn * t.x + b * t.y + ng * t.z);
}

// the base colour times its texture (alpha: what MASK compares with its cutoff)
fn base_color(m: Material, uv: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
    var c = m.base_color;
    if m.textures.x != NO_TEXTURE {
        c = c * sample_texture(m.textures.x, uv, dx, dy);
    }
    return c;
}

// everything after the base colour: the other textures, glTF's BRDF for the sun (its shadow), the point and spot
// lights, the ambient light or the environment, emission, exposure, the tone mapper.  dx, dy: the derivatives of uv,
// px, py: those of the world position (taken in uniform control flow by the caller); (G7f) back: a back face of a
// double-sided material, lit with the shading normal (and the normal the shadow's bias takes) turned round
fn shade(m: Material, c: vec4f, normal: vec3f, uv: vec2f, world: vec3f, dx: vec2f, dy: vec2f, px: vec3f, py: vec3f, back: bool) -> vec4f {
    var metallic = m.metallic;
    var roughness = m.roughness;
    if m.textures.y != NO_TEXTURE {
        let mr = sample_texture(m.textures.y, uv, dx, dy);
        roughness = roughness * mr.y;
        metallic = metallic * mr.z;
    }
    metallic = clamp(metallic, 0.0, 1.0);
    roughness = clamp(roughness, 0.0, 1.0);
    var ng = normalize(normal);
    var n = ng;
    if m.textures.z != NO_TEXTURE {
        let t = sample_texture(m.textures.z, uv, dx, dy).xyz * 2.0 - 1.0;
        n = bumped(ng, t * vec3f(m.normal_scale, m.normal_scale, 1.0), px, py, dx, dy);
    }
    if back {
        n = -n;
        ng = -ng;
    }
    var ao = 1.0;
    if m.textures.w != NO_TEXTURE {
        ao = 1.0 + m.occlusion * (sample_texture(m.textures.w, uv, dx, dy).x - 1.0);
    }
    var emissive = m.emissive;
    if m.emissive_texture != NO_TEXTURE {
        emissive = emissive * sample_texture(m.emissive_texture, uv, dx, dy).xyz;
    }
    // (G7f) an orthographic view: towards the eye is -forward everywhere
    var v = -view.dir.xyz;
    if view.dir.w == 0.0 {
        v = normalize(view.eye.xyz - world);
    }
    var light = vec3f(0.0);
    if (m.flags & TOON) != 0u {
        light = toon_light(m.toon, c.xyz, n, ng, v, world, ao) + emissive;
    } else {
        light = pbr_light(c.xyz, metallic, roughness, n, ng, v, world, ao, emissive);
    }
    var out = light * lights.sun_dir.w;
    if lights.sun_color.w != 0.0 {
        out = neutral(out);
    }
    if ENCODE_SRGB {
        out = srgb_encode(out);
    }
    return vec4f(out, 1.0);
}

// glTF's BRDF for the sun (its shadow), the point and spot lights, the ambient light or the environment, emission: the
// light leaving the point towards v, before the exposure
fn pbr_light(c: vec3f, metallic: f32, roughness: f32, n: vec3f, ng: vec3f, v: vec3f, world: vec3f, ao: f32, emissive: vec3f) -> vec3f {
    let c_diff = c.xyz * (1.0 - metallic);
    let f0 = mix(vec3f(0.04), c.xyz, metallic);
    let a = max(roughness * roughness, ALPHA_MIN);
    var light = direct(n, v, lights.sun_dir.xyz, c_diff, f0, a * a) * lights.sun_color.xyz;
    if lights.shadow.x > 0.0 && any(light > vec3f(0.0)) {
        light = light * sun_shadow(world, ng);
    }
    let count = u32(lights.shadow.z);
    for (var i = 0u; i < count; i++) {
        light = light + punctual_light(punctual[i], world, n, v, c_diff, f0, a * a);
    }
    // the uniform environment: what the specular lobe does not take goes to the diffuse
    let ab = env_ab(roughness, clamp(dot(n, v), 0.0, 1.0));
    let spec = f0 * ab.x + ab.y;
    // (G5c) or the environment: its harmonics for the diffuse part, its prefiltered cube along the reflection
    var diffuse = lights.ambient.xyz;
    var specular = lights.ambient.xyz;
    if lights.env.x > 0.0 {
        diffuse = sh_irradiance(n) * lights.env.x;
        specular = textureSampleLevel(env_cube, env_smp, reflect(-v, n), roughness * lights.env.y).xyz * lights.env.x;
    }
    light = light + (specular * spec + diffuse * c_diff * (1.0 - spec)) * ao + emissive;
    return light;
}

// (G7f) Material::flags: the cartoon look
const TOON: u32 = 4u;
// (GAME2, the region's woods) leaves on cards
const LEAVES: u32 = 16u;

// (G7f) the cartoon look's step function: levels 0, 1 / (bands - 1), ..., 1; the first step at x = 0 (the terminator),
// the others at k / (bands - 1); soft: each step a smoothstep that many bands wide (0: hard); bands 1: flat (always 1)
fn toon_step(x: f32, bands: f32, soft: f32) -> f32 {
    if bands < 1.5 {
        return 1.0;
    }
    let steps = bands - 1.0;
    let y = x * steps;
    let j = clamp(floor(y + 0.5), 0.0, steps - 1.0);
    let hw = max(0.5 * soft, 1e-4);
    return (j + smoothstep(j - hw, j + hw, y)) / steps;
}

// (G7f) the cartoon look's light (before the exposure): the base colour under the sun's n.l (times its shadow) and each
// point or spot light's n.l in bands, a flat ambient light (the environment's mean), a rim of the light's colour where
// n.v falls below the rim's width.  w: the material's toon word (unpacked here, late)
fn toon_light(w: u32, c: vec3f, n: vec3f, ng: vec3f, v: vec3f, world: vec3f, ao: f32) -> vec3f {
    let bands = f32(w & 255u);
    let soft = f32((w >> 8u) & 255u) * (1.0 / 255.0);
    let nl = dot(n, lights.sun_dir.xyz);
    var x = nl;
    // (in the shadow as if turned away: -1 fully shadowed, n.l in full sun, in between at a shadow's soft edge)
    if lights.shadow.x > 0.0 && nl > 0.0 {
        x = sun_shadow(world, ng) * (nl + 1.0) - 1.0;
    }
    var direct = lights.sun_color.xyz * toon_step(x, bands, soft);
    let count = u32(lights.shadow.z);
    for (var i = 0u; i < count; i++) {
        let q = punctual[i];
        let d = q.pos_range.xyz - world;
        let dist2 = dot(d, d);
        if dist2 > 0.0 {
            var att = 1.0 / dist2;
            let range = q.pos_range.w;
            if range > 0.0 {
                let r2 = dist2 / (range * range);
                att = att * clamp(1.0 - r2 * r2, 0.0, 1.0);
            }
            let l = d * inverseSqrt(dist2);
            if q.color_kind.w != 0.0 {
                let t = clamp(dot(q.dir.xyz, -l) * q.cone.x + q.cone.y, 0.0, 1.0);
                att = att * t * t;
            }
            direct = direct + q.color_kind.xyz * (att * toon_step(dot(n, l), bands, soft));
        }
    }
    var ambient = lights.ambient.xyz;
    if lights.env.x > 0.0 {
        ambient = lights.sh[0].xyz * (0.282095 * lights.env.x);
    }
    let rim = f32((w >> 16u) & 255u) * (1.0 / 255.0);
    let width = f32(w >> 24u) * (1.0 / 255.0);
    let edge = 1.0 - width;
    let e = 1.0 - clamp(dot(n, v), 0.0, 1.0);
    let r = rim * smoothstep(edge, edge + max(width * soft, 1e-4), e);
    let white = lights.sun_color.xyz * (1.0 / PI) + ambient;
    return c * (direct * (1.0 / PI) + ambient * ao) + white * r;
}

// (G5e2) linear light to sRGB's code values by the definition (IEC 61966-2-1, not a gamma of 2.2), after clamping to
// 0 ..= 1 as the target would
fn srgb_encode(c: vec3f) -> vec3f {
    let v = clamp(c, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(v, vec3f(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3f(0.0031308));
}

// opaque lists: nothing is dropped, no discard anywhere (alpha_cutoff is not read)
@fragment
fn fs(f: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    // (derivatives in uniform control flow, before anything depends on the material)
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    let m = materials[f.material];
    return shade(m, base_color(m, f.uv, dx, dy), f.normal, f.uv, f.world, dx, dy, px, py, DOUBLE_SIDED && !front);
}

// MASK lists: fragments whose alpha is below the cutoff are dropped
@fragment
fn fs_mask(f: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    let m = materials[f.material];
    let c = base_color(m, f.uv, dx, dy);
    // (GAME2 wave 4b) and the pixels another level of a cross-fade takes
    if c.w < m.alpha_cutoff || faded(f.fade, f.position.xy) {
        discard;
    }
    return shade(m, c, f.normal, f.uv, f.world, dx, dy, px, py, DOUBLE_SIDED && !front);
}

// ---------------------------------------------------------------- blended instances (G7f)

// (vs_blend's own bindings; group 0 of the blended draw has no `visible`)
// blocks.wgsl's blocks: per block the instance's slot, its first index in its pool, the mesh's base vertex, its number of
// indices and from bit 29 the list's flags (1: 32-bit indices, 2: double-sided, 4: mirrored)
@group(0) @binding(7) var<storage, read> blocks: array<vec4u>;
// the index pools: 16-bit indices two to a word (the first in the low half), 32-bit ones
@group(0) @binding(9) var<storage, read> indices16: array<u32>;
@group(0) @binding(10) var<storage, read> indices32: array<u32>;

struct BlendOut {
    @builtin(position) position: vec4f,
    @location(0) normal: vec3f,
    @location(1) @interpolate(flat) material: u32,
    @location(2) uv: vec2f,
    @location(3) world: vec3f,
    // the list's flags
    @location(4) @interpolate(flat) flags: u32,
}

// vertex vi of the block ii, counted from the back
@vertex
fn vs_blend(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> BlendOut {
    var out: BlendOut;
    // (more blocks than there is room for are not drawn: blocks.wgsl)
    out.position = vec4f(2.0, 2.0, 2.0, 1.0);
    if ii >= arrayLength(&blocks) {
        return out;
    }
    let e = blocks[ii];
    if vi >= (e.w & 0x1fffffffu) {
        // beyond this block's triangles: outside the view (all three corners), nothing drawn
        return out;
    }
    let flags = e.w >> 29u;
    let k = e.y + vi;
    var index = 0u;
    if (flags & 1u) != 0u {
        index = indices32[k];
    } else {
        index = (indices16[k >> 1u] >> ((k & 1u) * 16u)) & 0xffffu;
    }
    let inst = instances[e.x];
    let v = vertex_at(index + e.z);
    let p = vec4f(v.position_u.xyz, 1.0);
    let world = vec4f(dot(inst.m0, p), dot(inst.m1, p), dot(inst.m2, p), 1.0);
    let n = v.normal_v.xyz * inst.normal_scale;
    out.position = view.view_proj * world;
    out.normal = vec3f(dot(inst.m0.xyz, n), dot(inst.m1.xyz, n), dot(inst.m2.xyz, n));
    out.material = inst.material;
    out.uv = vec2f(v.position_u.w, v.normal_v.w);
    out.world = world.xyz;
    out.flags = flags;
    return out;
}

// blended over what is there: premultiplied alpha (the base colour's alpha times its texture's)
@fragment
fn fs_blend(f: BlendOut, @builtin(front_facing) ccw: bool) -> @location(0) vec4f {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    // the instance's outside faces the eye: counter-clockwise, clockwise for a mirrored one
    let front = ccw != ((f.flags & 4u) != 0u);
    if !front && (f.flags & 2u) == 0u {
        discard;
    }
    let m = materials[f.material];
    let c = base_color(m, f.uv, dx, dy);
    let a = clamp(c.w, 0.0, 1.0);
    let s = shade(m, c, f.normal, f.uv, f.world, dx, dy, px, py, !front);
    return vec4f(s.xyz * a, a);
}

// ---------------------------------------------------------------- impostors (GAME2 wave 4b)
//
// An impostor (Renderer::add_impostor, impostor.rs) is a mesh of one quad whose four vertices carry the impostor instead of
// a surface: position xyz the centre of its sphere in the mesh's frame, u its radius, normal x the corner (0 ..= 3), normal
// y the frames a side of its hemi-octahedral atlas (and as its fraction half the share of the radius it is broad: a tree is a post, not a ball), normal z and v the texture words of its albedo (sRGB, alpha the
// coverage) and its normals (in the mesh's frame, 0 ..= 1).  vs_impostor turns the quad toward the eye (the cascades':
// toward the sun) around the instance's centre, the radius times the instance's scale; the fragment shaders take the four
// frames of the atlas around the direction from the instance's centre to the eye (in the instance's frame), project the
// pixel's point of the quad into each, blend them bilinearly, drop what their coverage leaves out (and, in a cross-fade,
// the other level's pixels) and light the albedo with the atlas's normal turned into the world, through the same shading
// as every mesh.  Lists of impostors are MASK lists drawn by these pipelines without culling (impostor runs: lib.rs).
//
// (GAME2, the region's trees) A deep one (add_impostor_deep; 64 more in the frames) takes the depths of its pictures (the normals' alpha) as well:
// the pixel's ray goes on to where it meets what each picture shows, so that the four of them show the same leaf in the same place, seen from
// where the eye is and not from very far, and what is lit is where the leaf is, not the quad's plane through the tree's middle.
const DEEP: f32 = 64.0;
// Far away it lies in the depths as far before its middle as it is large, not where it is: there a ground that is as high as the crowns on it
// (a terrain's coarse levels) would cut its lower half off, seen from the air, for the quad leans back.  From here to there (m)
const DEEP_BEFORE: vec2f = vec2f(550.0, 850.0);

struct ImpOut {
    @builtin(position) position: vec4f,
    // the quad's point and the impostor's centre, relative to the origin
    @location(0) world: vec3f,
    @location(1) @interpolate(flat) centre: vec3f,
    // its radius in the world, the frames a side (less than 0: its colours times its material's, Renderer::add_impostor_tinted)
    @location(2) @interpolate(flat) radius_frames: vec2f,
    @location(3) @interpolate(flat) slot: u32,
    @location(4) @interpolate(flat) words: vec2u,
    @location(5) @interpolate(flat) material: u32,
    @location(6) @interpolate(flat) fade: u32,
    // the instance's rotation: its axes (columns) in the world (the instances are the vertex stage's alone)
    @location(7) @interpolate(flat) rx: vec3f,
    @location(8) @interpolate(flat) ry: vec3f,
    @location(9) @interpolate(flat) rz: vec3f,
}

// a direction of the upper hemisphere to the square -1 ..= 1 (hemi-octahedral; below the horizon: on it)
fn hemi_oct(d: vec3f) -> vec2f {
    let n = vec3f(d.x, max(d.y, 0.0), d.z);
    let a = n / max(abs(n.x) + abs(n.y) + abs(n.z), 1e-20);
    return vec2f(a.x + a.z, a.x - a.z);
}

// the square back to a direction (unit length)
fn hemi_oct_dir(p: vec2f) -> vec3f {
    let a = 0.5 * (p.x + p.y);
    let b = 0.5 * (p.x - p.y);
    return normalize(vec3f(a, 1.0 - abs(a) - abs(b), b));
}

// a frame's camera: right and up across its direction d (up from world y, or x for d along y)
fn imp_right(d: vec3f) -> vec3f {
    let up0 = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(d.y) > 0.999);
    return normalize(cross(up0, d));
}

// the quad of an impostor around its instance's centre, turned toward `toward` (a direction from the centre)
fn impostor_vertex(vi: u32, ii: u32, eye_or_sun: bool) -> ImpOut {
    let entry = visible[pc.first + ii];
    let slot = entry & SLOT_BITS;
    let inst = instances[slot];
    let v = vertex_at(vi);
    let c = vec4f(v.position_u.xyz, 1.0);
    let cw = vec3f(dot(inst.m0, c), dot(inst.m1, c), dot(inst.m2, c));
    let s = length(vec3f(inst.m0.x, inst.m1.x, inst.m2.x));
    let r = v.position_u.w * s;
    var d = vec3f(0.0, 1.0, 0.0);
    if eye_or_sun {
        // a cascade: its depth axis points to the sun (the third row of its orthographic view_proj)
        d = vec3f(view.view_proj[0].z, view.view_proj[1].z, view.view_proj[2].z);
    } else if view.dir.w != 0.0 {
        d = -view.dir.xyz;
    } else {
        d = view.eye.xyz - cw;
    }
    let dl = length(d);
    d = select(vec3f(0.0, 0.0, 1.0), d / dl, dl > 1e-20);
    let right = imp_right(d);
    let up = cross(d, right);
    let k = u32(v.normal_v.x);
    let sx = select(-1.0, 1.0, (k & 1u) != 0u);
    let sy = select(-1.0, 1.0, (k & 2u) != 0u);
    // (as broad as what it shows, as high as a post of that breadth is from there)
    let frames = abs(v.normal_v.y);
    var broad = fract(frames) * 2.0;
    if broad <= 0.0 {
        broad = 1.0;
    }
    let high = min(sqrt(max(1.0 - d.y * d.y, 0.0)) + abs(d.y) * broad, 1.0);
    // (a deep one: its nearer half is seen larger than its middle)
    var room = 1.0;
    if v.normal_v.y >= DEEP {
        room = 1.0 + 0.6 * r / max(dl, 2.0 * r);
    }
    let p = cw + (right * (sx * broad) + up * (sy * high)) * (r * room);
    var out: ImpOut;
    out.position = view.view_proj * vec4f(p, 1.0);
    if v.normal_v.y >= DEEP && !eye_or_sun && view.dir.w == 0.0 {
        let before = smoothstep(DEEP_BEFORE.x, DEEP_BEFORE.y, dl) * r;
        let q = view.view_proj * vec4f(p + d * before, 1.0);
        out.position.z = q.z / q.w * out.position.w;
    }
    if eye_or_sun {
        out.position.z = min(out.position.z, out.position.w);
    }
    out.world = p;
    out.centre = cw;
    out.radius_frames = vec2f(r, select(floor(frames), -floor(frames), v.normal_v.y < 0.0));
    out.slot = slot;
    out.words = vec2u(bitcast<u32>(v.normal_v.z), bitcast<u32>(v.normal_v.w));
    out.material = inst.material;
    out.fade = entry >> 24u;
    let si = 1.0 / max(s, 1e-20);
    out.rx = vec3f(inst.m0.x, inst.m1.x, inst.m2.x) * si;
    out.ry = vec3f(inst.m0.y, inst.m1.y, inst.m2.y) * si;
    out.rz = vec3f(inst.m0.z, inst.m1.z, inst.m2.z) * si;
    return out;
}

@vertex
fn vs_impostor(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> ImpOut {
    return impostor_vertex(vi, ii, false);
}

@vertex
fn vs_impostor_shadow(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> ImpOut {
    return impostor_vertex(vi, ii, true);
}

// (GAME2 engine wave 1) seen from straight above, for the far shadows' map of heights (far_shadow.rs): the quad as high as the
// crown's upper side, three quarters of the radius over the middle
@vertex
fn vs_impostor_far(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> ImpOut {
    var out = impostor_vertex(vi, ii, true);
    out.position.z = min(out.position.z + view.view_proj[1].z * 0.75 * out.radius_frames.x, out.position.w);
    return out;
}

// what an impostor shows at a pixel: albedo (linear, alpha the coverage) and the normal in the world
struct ImpSample {
    albedo: vec4f,
    normal: vec3f,
    // where what it shows is, relative to the origin
    at: vec3f,
}

// the four frames around the view (from the instance's centre toward the eye, or the sun: `sun`), blended; dq: the
// derivatives of the pixel's point in the impostor's frame (units of its radius), taken in uniform control flow
fn impostor_sample(f: ImpOut, q: vec3f, dqx: vec3f, dqy: vec3f, sun: bool, normals: bool) -> ImpSample {
    let rx = f.rx;
    let ry = f.ry;
    let rz = f.rz;
    var dw = view.eye.xyz - f.centre;
    if sun {
        dw = vec3f(view.view_proj[0].z, view.view_proj[1].z, view.view_proj[2].z);
    } else if view.dir.w != 0.0 {
        dw = -view.dir.xyz;
    }
    let dobj = normalize(vec3f(dot(dw, rx), dot(dw, ry), dot(dw, rz)) + vec3f(0.0, 1e-20, 0.0));
    if f.radius_frames.y >= DEEP {
        return impostor_deep(f, q, dqx, dqy, dobj, dw, sun, normals);
    }
    let n = max(abs(f.radius_frames.y), 2.0);
    let g = (hemi_oct(dobj) * 0.5 + 0.5) * (n - 1.0);
    let g0 = clamp(floor(g), vec2f(0.0), vec2f(n - 2.0));
    let w = clamp(g - g0, vec2f(0.0), vec2f(1.0));
    var out: ImpSample;
    out.albedo = vec4f(0.0);
    var nsum = vec3f(0.0);
    for (var k = 0u; k < 4u; k++) {
        let o = vec2f(f32(k & 1u), f32(k >> 1u));
        let fi = g0 + o;
        let wk = select(1.0 - w.x, w.x, o.x > 0.5) * select(1.0 - w.y, w.y, o.y > 0.5);
        let df = hemi_oct_dir(fi / (n - 1.0) * 2.0 - 1.0);
        let right = imp_right(df);
        let up = cross(df, right);
        // the pixel's point in the frame's picture, kept half a texel inside it
        let inner = clamp(vec2f(dot(q, right), -dot(q, up)) * 0.5 + 0.5, vec2f(0.002), vec2f(0.998));
        let uv = (fi + inner) / n;
        let ddx = vec2f(dot(dqx, right), -dot(dqx, up)) * 0.5 / n;
        let ddy = vec2f(dot(dqy, right), -dot(dqy, up)) * 0.5 / n;
        out.albedo += wk * sample_texture(f.words.x, uv, ddx, ddy);
        if normals {
            nsum += wk * (sample_texture(f.words.y, uv, ddx, ddy).xyz * 2.0 - 1.0);
        }
    }
    let no = normalize(nsum + vec3f(0.0, 1e-6, 0.0));
    out.normal = rx * no.x + ry * no.y + rz * no.z;
    out.at = f.world;
    return out;
}

// (GAME2, the region's trees) the same with the pictures' depths: dobj towards the eye in its frame, dw from its middle to the eye
fn impostor_deep(f: ImpOut, q: vec3f, dqx: vec3f, dqy: vec3f, dobj: vec3f, dw: vec3f, sun: bool, normals: bool) -> ImpSample {
    // the ray that meets the quad at q, away from the eye
    var ray = -dobj;
    if !sun && view.dir.w == 0.0 {
        let e = vec3f(dot(dw, f.rx), dot(dw, f.ry), dot(dw, f.rz)) / max(f.radius_frames.x, 1e-20);
        ray = normalize(q - e);
    }
    let n = max(f.radius_frames.y - DEEP, 2.0);
    let g = (hemi_oct(dobj) * 0.5 + 0.5) * (n - 1.0);
    let g0 = clamp(floor(g), vec2f(0.0), vec2f(n - 2.0));
    let w = clamp(g - g0, vec2f(0.0), vec2f(1.0));
    var out: ImpSample;
    out.albedo = vec4f(0.0);
    var nsum = vec3f(0.0);
    var at = vec3f(0.0);
    var weights = 0.0;
    for (var k = 0u; k < 4u; k++) {
        let o = vec2f(f32(k & 1u), f32(k >> 1u));
        // (one that hardly counts is not looked at)
        let wk = select(1.0 - w.x, w.x, o.x > 0.5) * select(1.0 - w.y, w.y, o.y > 0.5) - 0.06;
        if wk <= 0.0 {
            continue;
        }
        let fi = g0 + o;
        let df = hemi_oct_dir(fi / (n - 1.0) * 2.0 - 1.0);
        let right = imp_right(df);
        let up = cross(df, right);
        let ddx = vec2f(dot(dqx, right), -dot(dqx, up)) * 0.5 / n;
        let ddy = vec2f(dot(dqy, right), -dot(dqy, up)) * 0.5 / n;
        // how deep the picture is where the ray meets the quad, then where it meets that depth
        let first = clamp(vec2f(dot(q, right), -dot(q, up)) * 0.5 + 0.5, vec2f(0.002), vec2f(0.998));
        let z = sample_texture(f.words.y, (fi + first) / n, ddx, ddy).w * 2.0 - 1.0;
        let p = q + ray * ((z - dot(q, df)) / min(dot(ray, df), -0.2));
        let inner = clamp(vec2f(dot(p, right), -dot(p, up)) * 0.5 + 0.5, vec2f(0.002), vec2f(0.998));
        let uv = (fi + inner) / n;
        let c = sample_texture(f.words.x, uv, ddx, ddy);
        out.albedo += vec4f(c.xyz * c.w, c.w) * wk;
        weights += wk;
        if normals {
            nsum += (wk * c.w) * (sample_texture(f.words.y, uv, ddx, ddy).xyz * 2.0 - 1.0);
            at += (wk * c.w) * p;
        }
    }
    let covered = max(out.albedo.w, 1e-5);
    out.albedo = vec4f(out.albedo.xyz / covered, out.albedo.w / max(weights, 1e-5));
    let no = normalize(nsum + vec3f(0.0, 1e-6, 0.0));
    out.normal = f.rx * no.x + f.ry * no.y + f.rz * no.z;
    let a = at / covered * f.radius_frames.x;
    out.at = f.centre + f.rx * a.x + f.ry * a.y + f.rz * a.z;
    return out;
}

// the pixel's point in the impostor's frame, in units of its radius
fn impostor_q(f: ImpOut) -> vec3f {
    let p = (f.world - f.centre) / max(f.radius_frames.x, 1e-20);
    return vec3f(dot(p, f.rx), dot(p, f.ry), dot(p, f.rz));
}

// the material an impostor is lit with: its instance's, without textures, matte and not metallic (the atlas holds the colour)
fn impostor_material(mi: u32) -> Material {
    var m = materials[mi];
    m.base_color = vec4f(1.0);
    m.textures = vec4u(NO_TEXTURE);
    m.emissive_texture = NO_TEXTURE;
    m.metallic = 0.0;
    m.roughness = 0.85;
    m.flags = m.flags & ~4u;
    return m;
}

// what an impostor's colours are multiplied by: 1, or its instance's material's base colour, where the impostor is a tinted one (GAME2, the terrain
// wave: Renderer::add_impostor_tinted, its frames less than 0) or the material one of leaves that says so (GAME2, the region's woods)
fn impostor_tint(f: ImpOut) -> vec3f {
    if f.radius_frames.y < 0.0 {
        return materials[f.material].base_color.xyz;
    }
    if (materials[f.material].flags & LEAVES) != 0u {
        if (materials[f.material].leaves & 65536u) != 0u {
            return materials[f.material].base_color.xyz;
        }
    }
    return vec3f(1.0);
}

@fragment
fn fs_impostor(f: ImpOut) -> @location(0) vec4f {
    let q = impostor_q(f);
    let dqx = dpdxFine(q);
    let dqy = dpdyFine(q);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    let i = impostor_sample(f, q, dqx, dqy, false, true);
    if i.albedo.w < 0.5 || faded(f.fade, f.position.xy) {
        discard;
    }
    let m = impostor_material(f.material);
    return shade(m, vec4f(i.albedo.xyz * impostor_tint(f), 1.0), i.normal, vec2f(0.0), f.world, vec2f(0.0), vec2f(0.0), px, py, false);
}

// the cascades: the coverage of the frames around the sun
@fragment
fn fs_impostor_shadow(f: ImpOut) {
    let q = impostor_q(f);
    let dqx = dpdxFine(q);
    let dqy = dpdyFine(q);
    let i = impostor_sample(f, q, dqx, dqy, true, false);
    // ((GAME2, the region's trees) a map whose texels are nearly as large as a crown sees its leaves and the sky between them as one: a loose
    // crown covers less than half of such a texel everywhere and would throw no shadow at all)
    var least = 0.5;
    if f.radius_frames.y >= DEEP {
        least = mix(0.5, 0.2, smoothstep(0.06, 0.3, max(length(dqx), length(dqy))));
    }
    if i.albedo.w < least {
        discard;
    }
}
