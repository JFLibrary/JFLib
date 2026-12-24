
// ---------------------------------------------------------------- the picture of style 1 (GAME2 wave 2b; look.rs, docs/RENDER3D.md "Das Bild von Stil 1")
//
// Appended to draw.wgsl (lib.rs LOOK_WGSL; with terrain.wgsl and look_terrain.wgsl for the terrain): View, Lights,
// Material, the textures, direct(), env_ab(), sh_irradiance(), neutral(), bumped(), toon_step() and srgb_encode() are its.
// draw.wgsl's own entry points do not change, word for word: a scene with none of the features here is drawn by them.
//
// fs_look, fs_look_mask shade as fs and fs_mask, and
//   - soft shadows of the sun (sun_soft): a search for blockers in the cascade's map over the widest penumbra, the
//     penumbra's radius from their mean distance and the sun's disc (PCSS, Fernando 2005), a comparison filter of that
//     radius over a Vogel disc turned per pixel in a 4 x 4 tile, the depths of its taps on the receiver's plane (from the
//     derivatives of the position); a band along a cascade's edge blends into the next cascade (beyond the last: sunlight)
//   - the sky light: a hemisphere of sky above and of ground below, a glow around the sun's side, for the ambient light
//   - detail textures: a material's second albedo (linear, 0.5 changes nothing) and normal map at a finer scale, fading
//     with the distance
// and give the light as fs does (tone mapped, encoded: look.taps.z 0) or linear times the exposure (1: the HDR passes of
// hdr.wgsl follow).  fs_look_split, fs_look_split_mask give the direct light (sun, lights, emission) and the ambient light
// apart, the normal in the two alphas (octahedral): the ambient occlusion acts on the latter only (hdr.wgsl fs_compose).
// fs_blend_look: the blended instances' (premultiplied alpha, never split: they come after the occlusion).

struct Look {
    // x: soft shadows on, y: tan of the sun disc's angular radius, z: the widest filter radius (texels), w: the band of the
    // cascades' blend (share of a map's usable half width)
    soft: vec4f,
    // x: filter taps, y: blocker search taps, z: 1 linear light times the exposure (HDR), w: the scene's clock within the hour
    // (seconds: Detail.flow)
    taps: vec4f,
    // the sky light (sky.w: on): the sky's and the ground's radiance, the glow's; the sun's horizontal direction.  (GAME2 wave 5)
    // ground.w: the bits the cross-fade's pattern is turned by in this frame (0 without the anti-aliasing over time), glow.w 1:
    // a normal map's spread within a texel goes into the roughness, sun_h.w: what the textures' derivatives are scaled by (2 to
    // the mip levels' shift)
    sky: vec4f,
    ground: vec4f,
    glow: vec4f,
    sun_h: vec4f,
    // the terrain: x triplanar on steep slopes, y its layers' normal maps; z, w: 7 and 4, the bounds of look_shade's loop
    // over its textures and of terrain_look's over the layers (from the block, not constants: compilers unroll loops of
    // a constant bound, and every copy of sample_texture, a large switch over the arrays, costs a browser seconds)
    terrain: vec4f,
    // per terrain layer the offset of its uv in y (the origin's place in the texture's repeat)
    terrain_y: vec4f,
    // 16 rotations (cos, sin) of the filter's disc by the pixel's place in a 4 x 4 tile, two to an entry
    rot: array<vec4f, 8>,
    // the filter's Vogel disc (32 points of unit radius), then the search's (16 points), two to an entry
    disk: array<vec4f, 24>,
    // (GAME2, the region's houses) the origin's place in the world modulo 1024 m
    place: vec4f,
}

// a material's detail textures (look.rs: per slot of the material table; Material::flags 8 says it has them)
struct Detail {
    albedo: u32,
    normal: u32,
    scale: f32,
    strength: f32,
    normal_scale: f32,
    fade0: f32,
    fade1: f32,
    // (GAME2, the region's houses) what the years leave (look.rs Weather): its texture's word, its strength in sevenths in the three highest bits
    weather: u32,
    // (GAME2, the terrain wave) how far the normal maps go along v in a second (water): the detail's by this much of the material's uv, its own at
    // 0.6 of it
    flow: f32,
    spare0: f32,
    spare1: f32,
    spare2: f32,
}

@group(0) @binding(8) var<uniform> look: Look;
@group(2) @binding(4) var<storage, read> details: array<Detail>;
// (engine wave 1) the air (air_over.wgsl's block, zeros without it), the noise of its clouds (air_cloud.wgsl)
@group(2) @binding(5) var<uniform> air: AirBlock;
@group(2) @binding(6) var air_noise: texture_2d_array<f32>;
@group(2) @binding(7) var air_rep: sampler;

// Material::flags: detail textures; a window with a room behind it (MaterialDesc::rooms); the first of a family of materials
const DETAIL: u32 = 8u;
const ROOMS: u32 = 32u;
const FAMILY: u32 = 64u;
// (GAME2, the region's houses) a picture of whole storeys with panes in it (Rooms::storeys)
const STOREYS: u32 = 128u;
// the pipeline may draw windows with rooms: MASK, single-sided (their lists are apart from walls' and from leaves', so that neither pays for a shader
// that holds a whole room)
@id(10) override WINDOWS: bool = false;

// what a point's shading gives: the light of the sun, the point and spot lights and the emission; the ambient light (or the
// sky's) times the material's occlusion; the geometric normal (turned round on a back face) for the ambient occlusion
struct LookLight {
    direct: vec3f,
    ambient: vec3f,
    normal: vec3f,
    // how much of the sun reaches it (no light yet)
    sun: f32,
}

// ---------------------------------------------------------------- soft shadows

// a cascade's map coordinates (u, v, depth) of p (relative to the origin) moved NORMAL_BIAS texels along ng
fn look_coords(k: u32, p: vec3f, ng: vec3f) -> vec3f {
    let c = lights.cascades[k];
    let q = vec4f(p + ng * (c.info.x * NORMAL_BIAS), 1.0);
    return vec3f(dot(c.u, q), dot(c.v, q), dot(c.d, q));
}

// the map holds s with a margin of lo (in u and v) and its depth range
fn look_inside(s: vec3f, lo: f32) -> bool {
    return s.x >= lo && s.x <= 1.0 - lo && s.y >= lo && s.y <= 1.0 - lo && s.z >= 0.0 && s.z <= 1.0;
}

// point i of the discs (0 ..= 31 the filter's, 32 ..= 47 the search's), turned by rot (cos, sin)
fn look_disk(i: u32, rot: vec2f) -> vec2f {
    let e = look.disk[i >> 1u];
    let d = select(e.xy, e.zw, (i & 1u) != 0u);
    return vec2f(d.x * rot.x - d.y * rot.y, d.x * rot.y + d.y * rot.x);
}

// the receiver's plane in cascade k: the depth per unit of u and of v, from the derivatives of the position (px, py per
// pixel); none where they say nothing, at most 8 world units of depth per world unit across
fn look_plane(k: u32, px: vec3f, py: vec3f) -> vec2f {
    let c = lights.cascades[k];
    let ux = dot(c.u.xyz, px);
    let vx = dot(c.v.xyz, px);
    let zx = dot(c.d.xyz, px);
    let uy = dot(c.u.xyz, py);
    let vy = dot(c.v.xyz, py);
    let zy = dot(c.d.xyz, py);
    let det = ux * vy - uy * vx;
    if !(abs(det) > 1e-24) {
        return vec2f(0.0);
    }
    var g = vec2f(zx * vy - zy * vx, ux * zy - uy * zx) / det;
    // (depth per world unit times world units per uv)
    let lim = 8.0 * c.info.y * c.info.x * lights.shadow.y;
    let l = length(g);
    if l > lim {
        g = g * (lim / l);
    }
    return g;
}

// how much of the sun's disc reaches the point at s of cascade k: the blockers' mean depth over the widest penumbra, the
// penumbra's radius from their distance, the comparison filter of that radius (at least a texel); g: the receiver's plane
fn look_soft_in(k: u32, s: vec3f, g: vec2f, rot: vec2f) -> f32 {
    let c = lights.cascades[k];
    let size = lights.shadow.y;
    let texel = 1.0 / size;
    // (towards the sun by DEPTH_BIAS texels, as sun_shadow)
    let zr = s.z + c.info.x * c.info.y * DEPTH_BIAS;
    let reach = look.soft.z * texel;
    let ns = u32(look.taps.y);
    let top = i32(size) - 1;
    var blocked = 0.0;
    var depth = 0.0;
    for (var i = 0u; i < ns; i++) {
        let o = look_disk(32u + i, rot) * reach;
        let t = clamp(vec2i(floor((s.xy + o) * size)), vec2i(0), vec2i(top));
        let z = textureLoad(shadow_map, t, k, 0);
        let zt = zr + dot(g, o);
        if z > zt {
            blocked += 1.0;
            depth += z - zt;
        }
    }
    if blocked == 0.0 {
        return 1.0;
    }
    // the blockers' mean distance (world units) times the disc's tan: the penumbra's radius, in texels
    let dist = depth / (blocked * c.info.y);
    let r = clamp(dist * look.soft.y / c.info.x, 1.0, look.soft.z) * texel;
    let nt = u32(look.taps.x);
    var sum = 0.0;
    for (var i = 0u; i < nt; i++) {
        let o = look_disk(i, rot) * r;
        sum += textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + o, k, zr + dot(g, o));
    }
    return sum / f32(nt);
}

// the sun's light reaching p (relative to the origin) with geometric normal ng: the first cascade whose map holds it with
// the widest filter's margin, softly filtered; along that map's edge (the band) blended into the next cascade that holds
// it, or into sunlight beyond the last.  px, py: the derivatives of the position, pix: the pixel
fn sun_soft(p: vec3f, ng: vec3f, px: vec3f, py: vec3f, pix: vec2f) -> f32 {
    let n = u32(lights.shadow.x);
    let texel = 1.0 / lights.shadow.y;
    let lo = (look.soft.z + 2.0) * texel;
    let band = look.soft.w;
    let ri = (u32(pix.x) & 3u) + 4u * (u32(pix.y) & 3u);
    let re = look.rot[ri >> 1u];
    let rot = select(re.xy, re.zw, (ri & 1u) != 0u);
    for (var k = 0u; k < n; k++) {
        let s = look_coords(k, p, ng);
        if look_inside(s, lo) {
            let e = max(abs(s.x - 0.5), abs(s.y - 0.5)) / (0.5 - lo);
            let inband = band > 0.0 && e > 1.0 - band;
            // (in the band, what the point gets just beyond this map: the next cascade that holds it, else sunlight)
            var j = n;
            var sj = s;
            if inband {
                for (var i = k + 1u; i < n; i++) {
                    let si = look_coords(i, p, ng);
                    if look_inside(si, lo) {
                        j = i;
                        sj = si;
                        break;
                    }
                }
            }
            // (both filters through one call: the filter is the shader's largest part, and browsers compile each copy)
            var a = 1.0;
            var b = 1.0;
            let count = select(1u, 2u, j < n);
            for (var q = 0u; q < count; q++) {
                let kq = select(k, j, q == 1u);
                let v = look_soft_in(kq, select(s, sj, q == 1u), look_plane(kq, px, py), rot);
                if q == 0u {
                    a = v;
                } else {
                    b = v;
                }
            }
            if inband {
                return mix(a, b, smoothstep(1.0 - band, 1.0, e));
            }
            return a;
        }
    }
    return 1.0;
}

// the sun's shadow as the scene wants it: soft, or sun_shadow's 3 x 3 taps
fn look_shadow(p: vec3f, ng: vec3f, px: vec3f, py: vec3f, pix: vec2f) -> f32 {
    if look.soft.x != 0.0 {
        return sun_soft(p, ng, px, py, pix);
    }
    return sun_shadow(p, ng);
}

const CROWN_LIT: f32 = 0.55;
const CROWN_OUT: f32 = 9.0;

// (GAME2, the region's woods) the same for leaves: the cascade that holds the point, one tap a little beside it, elsewhere in each frame (the
// leaves are finer than a penumbra; over time the taps settle)
// `beyond`: what is left of the sun where no cascade reaches: a crown of cards (Leaves::cards) shades itself; it goes over to the mean of
// that from the middle of the last cascade on, not at its edge, where one would see a tree grow light
fn leaf_shadow(p: vec3f, pix: vec2f, beyond: f32) -> f32 {
    let n = u32(lights.shadow.x);
    let band = select(max(look.soft.w, 0.05), 0.5, beyond < 1.0);
    let lo = 3.0 / lights.shadow.y;
    let turn = fract(52.9829189 * fract(dot(pix + 5.588238 * f32(look.ground.w), vec2f(0.06711056, 0.00583715)))) * 6.2831853;
    let beside = vec2f(cos(turn), sin(turn)) * (1.3 / lights.shadow.y);
    for (var k = 0u; k < n; k++) {
        let c = lights.cascades[k];
        let q = vec4f(p, 1.0);
        let s = vec3f(dot(c.u, q), dot(c.v, q), dot(c.d, q));
        if look_inside(s, lo) {
            let e = max(abs(s.x - 0.5), abs(s.y - 0.5)) / (0.5 - lo);
            let v = textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + beside, k, s.z + c.info.x * c.info.y * 2.0);
            return select(v, mix(v, beyond, smoothstep(1.0 - band, 1.0, e)), k + 1u == n);
        }
    }
    return beyond;
}

// ---------------------------------------------------------------- the sun's shadows beyond the cascades (GAME2 engine wave 1; far_shadow.rs)

struct FarMap {
    // per map (the near, the far): where the origin lies on it (texels), texels per metre, its layer (below 0: none yet)
    at: array<vec4f, 2>,
    // x: the heights' floor (relative to the origin), y: a map's side in texels (0: no far shadows), z: the penumbra's height per
    // metre from what throws the shadow, w: how far below the shadow's height a point is still lit (m)
    sun: vec4f,
    // x: and how much farther per metre from the eye
    more: vec4f,
}
// a texel: up to which height over the floor the shadow stands there, how far away what throws it stands (far_shadow.wgsl)
@group(2) @binding(8) var far_map: texture_2d_array<f32>;
@group(2) @binding(10) var<uniform> far: FarMap;

// (GAME2, the region) how much of the sun what stands on a terrain's map leaves a point of it (look_ground.wgsl)
var<private> sun_left: f32 = 1.0;

// (an impostor is seen at its middle, the light falls on its outside: its points are looked up this much farther out)
var<private> far_out: vec3f = vec3f(0.0);

// the sun's light at p (relative to the origin) with geometric normal ng, `near` of it after the cascades: beyond the last of them,
// and along its edge, the far maps' shadow instead of none
fn far_shadow(p: vec3f, ng: vec3f, near: f32) -> f32 {
    if far.sun.y == 0.0 {
        return near;
    }
    // how much of it the cascades leave (the band sun_soft fades out over)
    var w = 1.0;
    let n = u32(lights.shadow.x);
    if n > 0u {
        let s = look_coords(n - 1u, p, ng);
        let soft = look.soft.x != 0.0;
        let lo = select(2.0, look.soft.z + 2.0, soft) / lights.shadow.y;
        if look_inside(s, lo) {
            let e = max(abs(s.x - 0.5), abs(s.y - 0.5)) / (0.5 - lo);
            w = select(0.0, smoothstep(1.0 - look.soft.w, 1.0, e), soft && look.soft.w > 0.0);
        }
    }
    if w <= 0.0 {
        return near;
    }
    return near - min(w * far_dark(p, ng), near);
}

// how much of the sun the far maps take from p: 3 x 3 texels under a smooth window, each one's height against the point's on its own
// plane
fn far_dark(p: vec3f, ng: vec3f) -> f32 {
    let size = far.sun.y;
    if size == 0.0 {
        return 0.0;
    }
    let y = p.y + far_out.y - far.sun.x + far.sun.w + far.more.x * length(view.eye.xyz - p);
    var slope = vec2f(0.0);
    if ng.y > 0.3 {
        slope = -ng.xz / ng.y;
    }
    var dark = 0.0;
    var rest = 1.0;
    for (var k = 0u; k < 2u; k++) {
        let a = far.at[k];
        if a.w < 0.0 || rest <= 0.0 {
            continue;
        }
        // (a texel and a half off a wall: out of its own column)
        let here = (p.xz + far_out.xz) * a.z + a.xy;
        let c = here + ng.xz * 1.5;
        let e = max(abs(c.x / size - 0.5), abs(c.y / size - 0.5)) * 2.0;
        let part = rest * (1.0 - smoothstep(0.86, 0.98, e));
        if part <= 0.0 {
            continue;
        }
        let i = floor(c);
        let f = c - i;
        var lit = 0.0;
        for (var q = 0; q < 9; q++) {
            let o = vec2i(q % 3, q / 3) - 1;
            let h = textureLoad(far_map, vec2i(i) + o, i32(a.w), 0).xy;
            let at = y + dot(slope, (i + vec2f(o) + 0.5 - here) / a.z);
            let wide = max(h.y * far.sun.z, 0.15);
            // (a quadratic B-spline about the point)
            let d = abs(vec2f(o) + 0.5 - f);
            let b = select(0.5 * (1.5 - d) * (1.5 - d), 0.75 - d * d, d < vec2f(0.5));
            lit += b.x * b.y * clamp((at - h.x) / wide + 0.5, 0.0, 1.0);
        }
        dark += part * (1.0 - lit);
        rest -= part;
    }
    return dark;
}

// (GAME2 wave 5) draw.wgsl's faded with the pattern turned from frame to frame (look.ground.w: its threshold's bits flipped, so
// that a pixel sees thresholds spread evenly over the frames and their mean is the cross-fade); 0: the same pattern as there
fn look_faded(fade: u32, p: vec2f) -> bool {
    if fade == 0u {
        return false;
    }
    let x = u32(p.x) & 7u;
    let y = u32(p.y) & 7u;
    let a = x ^ y;
    let b = ((a & 1u) << 5u) | ((y & 1u) << 4u) | ((a & 2u) << 2u) | ((y & 2u) << 1u) | ((a & 4u) >> 1u) | ((y & 4u) >> 2u);
    let coarse = (b ^ u32(look.ground.w)) * 2u < (fade & 0x7fu);
    return coarse == ((fade & 0x80u) != 0u);
}

// ---------------------------------------------------------------- the sky light

// its irradiance over pi at a unit normal: a hemisphere of sky above and of ground below ((1 + n.y) / 2 of the sky,
// cosine-weighted exactly), and a hemisphere of glow around the sun's horizontal direction
fn sky_irradiance(n: vec3f) -> vec3f {
    let up = 0.5 + 0.5 * n.y;
    let side = 0.5 + 0.5 * dot(n, look.sun_h.xyz);
    return look.sky.xyz * up + look.ground.xyz * (1.0 - up) + look.glow.xyz * side;
}

// its radiance along a reflection r: the horizon sharp for a smooth surface, as soft as the irradiance for a rough one
fn sky_radiance(r: vec3f, roughness: f32) -> vec3f {
    let w = max(roughness * roughness, 0.02);
    let up = clamp(0.5 + 0.5 * r.y / w, 0.0, 1.0);
    let side = clamp(0.5 + 0.5 * dot(r, look.sun_h.xyz) / w, 0.0, 1.0);
    return look.sky.xyz * up + look.ground.xyz * (1.0 - up) + look.glow.xyz * side;
}

// ---------------------------------------------------------------- shading

// (GAME2, the region's houses) a window's surface: a normal of its own in place of the geometry's (0: none), how much of the point is a pane
// (its mirror image is look_point's)
var<private> bent: vec3f = vec3f(0.0);
var<private> pane: f32 = 0.0;

// shade's work, the light kept apart (direct, ambient).  mi: the material's slot (its detail textures); pix: the pixel
fn look_shade(mi: u32, m: Material, c0: vec4f, normal: vec3f, uv: vec2f, world: vec3f, dx: vec2f, dy: vec2f, px: vec3f, py: vec3f, back: bool, pix: vec2f) -> LookLight {
    var c = c0.xyz;
    var metallic = m.metallic;
    var roughness = m.roughness;
    var ng = normalize(normal);
    var tn = vec3f(0.0, 0.0, 1.0);
    var bump = false;
    var ao = 1.0;
    var emissive = m.emissive;
    // (GAME2, the region's woods) leaves: deep in a crown less light (a whole number in u a step)
    let leaf = m.flags & LEAVES;
    if leaf != 0u {
        c = c * max(1.0 - f32((m.leaves >> 8u) & 255u) * (1.0 / 255.0) * floor(uv.x + 1e-4), 0.08);
    }
    // the detail textures' weight, fading between fade0 and fade1 from the eye
    var d: Detail;
    var dw = 0.0;
    if (m.flags & DETAIL) != 0u {
        d = details[mi];
        dw = 1.0 - smoothstep(d.fade0, d.fade1, length(view.eye.xyz - world));
    }
    // (GAME2, the region's houses) the years: laid over the world, on a wall along it and up, else as seen from above
    var years = NO_TEXTURE;
    var worn = 0.0;
    var wuv = vec2f(0.0);
    var wx = vec2f(0.0);
    var wy = vec2f(0.0);
    var aged = vec4f(0.5);
    if (m.flags & DETAIL) != 0u && d.weather != NO_TEXTURE {
        years = d.weather & 0x1fffffffu;
        worn = f32(d.weather >> 29u) * (1.0 / 7.0);
        let w = world + look.place.xyz;
        wuv = w.xz;
        wx = px.xz;
        wy = py.xz;
        if abs(ng.y) < 0.5 {
            if abs(ng.x) > abs(ng.z) {
                wuv = vec2f(w.z, -w.y);
                wx = vec2f(px.z, -px.y);
                wy = vec2f(py.z, -py.y);
            } else {
                wuv = vec2f(w.x, -w.y);
                wx = vec2f(px.x, -px.y);
                wy = vec2f(py.x, -py.y);
            }
        }
    }
    // the textures through one call of sample_texture (look.terrain.z: 7 slots): metallic and roughness, the normal map,
    // the detail's albedo and normal map (at its scale), the occlusion, the emission, the years
    let lev = look.sun_h.w;
    var spread = 0.0;
    // (which of them there are: most surfaces have one or two, and a turn of the loop costs as much as a texture's look-up)
    var todo = 0u;
    if m.textures.y != NO_TEXTURE {
        todo = 1u;
    }
    if m.textures.z != NO_TEXTURE {
        todo = todo | 2u;
    }
    if dw > 0.0 {
        if d.albedo != NO_TEXTURE {
            todo = todo | 4u;
        }
        if d.normal != NO_TEXTURE {
            todo = todo | 8u;
        }
    }
    if m.textures.w != NO_TEXTURE {
        todo = todo | 16u;
    }
    if m.emissive_texture != NO_TEXTURE {
        todo = todo | 32u;
    }
    if years != NO_TEXTURE {
        todo = todo | 64u;
    }
    while todo != 0u {
        let q = firstTrailingBit(todo);
        todo = todo & (todo - 1u);
        var t = NO_TEXTURE;
        switch q {
            case 0u: { t = m.textures.y; }
            case 1u: { t = m.textures.z; }
            case 2u: { t = d.albedo; }
            case 3u: { t = d.normal; }
            case 4u: { t = m.textures.w; }
            case 5u: { t = m.emissive_texture; }
            default: { t = years; }
        }
        var u = uv;
        var gx = dx;
        var gy = dy;
        var k = 1.0;
        if q == 2u || q == 3u {
            k = d.scale;
        }
        if q > 5u {
            u = wuv;
            gx = wx;
            gy = wy;
            k = 0.0390625;
        }
        // (flowing water; a branch, so that without a flow not even the last bit is another)
        if d.flow != 0.0 {
            u.y = u.y - d.flow * look.taps.w * select(select(0.0, 0.6, q == 1u), 1.0, q == 3u);
        }
        let r = sample_texture(t, u * k, gx * k * lev, gy * k * lev);
        switch q {
            case 0u: {
                roughness = roughness * r.y;
                metallic = metallic * r.z;
            }
            case 1u: {
                tn = (r.xyz * 2.0 - 1.0) * vec3f(m.normal_scale, m.normal_scale, 1.0);
                bump = true;
                // (GAME2 wave 5) a mip level holds the mean of its texels' normals: the shorter, the more they differ
                if look.glow.w != 0.0 {
                    let l = clamp(length(r.xyz * 2.0 - 1.0), 0.05, 1.0);
                    spread = max((1.0 - l) / l - 0.01, 0.0) * m.normal_scale * m.normal_scale;
                }
            }
            case 2u: {
                c = c * (vec3f(1.0) + (r.xyz * 2.0 - 1.0) * (d.strength * dw));
            }
            case 3u: {
                let t2 = r.xyz * 2.0 - 1.0;
                tn = vec3f(tn.xy + t2.xy * (d.normal_scale * dw), tn.z);
                bump = true;
            }
            case 4u: {
                ao = 1.0 + m.occlusion * (r.x - 1.0);
            }
            case 5u: {
                emissive = emissive * r.xyz;
            }
            default: { aged = r; }
        }
    }
    if worn > 0.0 {
        let patches = 0.62 * (aged.x - 0.5);
        if ng.y > 0.3 {
            // (a roof, a ledge: patches; moss, more where the sun does not dry it; lichens in rings)
            c = c * (1.0 + worn * patches * 0.95);
            let north = clamp(0.15 - 1.3 * ng.z, 0.0, 1.0);
            c = mix(c, vec3f(0.085, 0.095, 0.040) * (0.7 + 0.6 * aged.x), worn * 0.72 * smoothstep(0.70, 0.90, aged.z + 0.24 * north));
            c = mix(c, vec3f(0.36, 0.36, 0.27), worn * 0.40 * aged.w * smoothstep(0.40, 0.62, aged.x));
        } else {
            c = c * (1.0 + worn * (patches + 0.20 * (aged.y - 0.5)));
            c = c * mix(vec3f(1.0), vec3f(0.70, 0.68, 0.62), worn * 0.50 * smoothstep(0.54, 0.80, aged.y));
        }
    }
    metallic = clamp(metallic, 0.0, 1.0);
    roughness = clamp(roughness, 0.0, 1.0);
    var n = ng;
    if bump {
        n = bumped(ng, tn, px, py, dx, dy);
    }
    if dot(bent, bent) > 0.0 {
        n = bent;
    }
    // (a card of leaves has its crown's normal on both sides)
    if back {
        if leaf == 0u {
            n = -n;
            ng = -ng;
        }
    }
    var v = -view.dir.xyz;
    if view.dir.w == 0.0 {
        v = normalize(view.eye.xyz - world);
    }
    // the sun's shadow, once for both looks (one copy of the shadow's code in the shader)
    var sun = 1.0;
    let nl = dot(n, lights.sun_dir.xyz);
    if leaf != 0u {
        // (what one leaf lets through the next one still has: never quite dark in there)
        let some = 0.35 * f32(m.leaves & 255u) * (1.0 / 255.0);
        // (seen from the sun a crown is light, from the side it is half in its own shade)
        let own = select(1.0, clamp(CROWN_LIT + 0.22 * nl, 0.35, 1.0), (m.leaves & CARDS) != 0u);
        if (m.leaves & CARDS) != 0u {
            // (a crown throws a far shadow itself: its leaves are looked up as far out of it as it is large)
            far_out = lights.sun_dir.xyz * CROWN_OUT;
        }
        sun = some + (1.0 - some) * leaf_shadow(world, pix, own);
    } else if lights.shadow.x > 0.0 && nl > 0.0 {
        sun = look_shadow(world, ng, px, py, pix);
    }
    // (engine wave 1) what stands farther away in the sun's way than the cascades reach: hills, woods, houses; the clouds
    sun = far_shadow(world, ng, sun) * cloud_shadow(world) * sun_left;
    var out: LookLight;
    out.normal = ng;
    out.sun = sun;
    if (m.flags & TOON) != 0u {
        out = look_toon(m.toon, c, n, ng, v, world, ao, sun);
        out.direct = out.direct + emissive;
        out.normal = ng;
        return out;
    }
    let c_diff = c * (1.0 - metallic);
    let f0 = mix(vec3f(0.04), c, metallic);
    // ((GAME2 wave 5) the normals' spread widens the highlight as it would the many small ones (Toksvig 2005, in GGX's alpha
    // squared: Kaplanyan and others 2016), so that it neither sparkles nor grows sharper with the distance)
    if spread > 0.0 {
        roughness = sqrt(sqrt(min(roughness * roughness * roughness * roughness + min(2.0 * spread, 0.5), 1.0)));
    }
    let a = max(roughness * roughness, ALPHA_MIN);
    // (direct() is 0 where the sun is behind the surface, where no shadow was looked up)
    var light = direct(n, v, lights.sun_dir.xyz, c_diff, f0, a * a) * lights.sun_color.xyz * sun;
    if leaf != 0u {
        // (its face, and what comes through from behind: yellower)
        let through = f32(m.leaves & 255u) * (1.0 / 255.0);
        let lit = vec3f(max(nl, 0.0) * (1.0 - 0.35 * through)) + vec3f(1.10, 1.12, 0.55) * (through * 0.55 * clamp(0.30 - nl, 0.0, 1.0));
        light = c_diff * lights.sun_color.xyz * lit * (sun * (1.0 / PI));
    }
    let count = u32(lights.shadow.z);
    for (var i = 0u; i < count; i++) {
        light = light + punctual_light(punctual[i], world, n, v, c_diff, f0, a * a);
    }
    let ab = env_ab(roughness, clamp(dot(n, v), 0.0, 1.0));
    let spec = f0 * ab.x + ab.y;
    var diffuse = lights.ambient.xyz;
    var specular = lights.ambient.xyz;
    if look.sky.w != 0.0 {
        diffuse = sky_irradiance(n);
        if d.flow != 0.0 {
            // (a wave seen flat throws the glance into the water beside it, which throws it up again: the sky, not the ground)
            let r = reflect(-v, n);
            specular = sky_radiance(r - ng * (2.0 * min(dot(r, ng), 0.0)), roughness);
        } else {
            specular = sky_radiance(reflect(-v, n), roughness);
        }
        specular = specular * (1.0 - pane);
    } else if lights.env.x > 0.0 {
        diffuse = sh_irradiance(n) * lights.env.x;
        specular = textureSampleLevel(env_cube, env_smp, reflect(-v, n), roughness * lights.env.y).xyz * lights.env.x;
    }
    if leaf != 0u {
        // (from leaf to leaf the light goes on: more of it than one bounce, and nothing of a mirror)
        diffuse = diffuse * (1.0 + 1.25 * f32(m.leaves & 255u) * (1.0 / 255.0));
        specular = vec3f(0.0);
    }
    out.direct = light + emissive;
    out.ambient = (specular * spec + diffuse * c_diff * (1.0 - spec)) * ao;
    if leaf != 0u {
        // (leaves are holes too: what the picture's depths say of corners counts for half of them)
        out.direct = out.direct + 0.5 * out.ambient;
        out.ambient = 0.5 * out.ambient;
    }
    return out;
}

// toon_light's look with soft shadows and the sky light, the light kept apart (the rim counts as direct); sun: the sun's
// shadow (look_shade's)
fn look_toon(w: u32, c: vec3f, n: vec3f, ng: vec3f, v: vec3f, world: vec3f, ao: f32, sun: f32) -> LookLight {
    let bands = f32(w & 255u);
    let soft = f32((w >> 8u) & 255u) * (1.0 / 255.0);
    let nl = dot(n, lights.sun_dir.xyz);
    var x = nl;
    if lights.shadow.x > 0.0 && nl > 0.0 {
        x = sun * (nl + 1.0) - 1.0;
    }
    var dl = lights.sun_color.xyz * toon_step(x, bands, soft);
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
            dl = dl + q.color_kind.xyz * (att * toon_step(dot(n, l), bands, soft));
        }
    }
    var ambient = lights.ambient.xyz;
    if look.sky.w != 0.0 {
        ambient = sky_irradiance(n);
    } else if lights.env.x > 0.0 {
        ambient = lights.sh[0].xyz * (0.282095 * lights.env.x);
    }
    let rim = f32((w >> 16u) & 255u) * (1.0 / 255.0);
    let width = f32(w >> 24u) * (1.0 / 255.0);
    let edge = 1.0 - width;
    let e = 1.0 - clamp(dot(n, v), 0.0, 1.0);
    let r = rim * smoothstep(edge, edge + max(width * soft, 1e-4), e);
    let white = lights.sun_color.xyz * (1.0 / PI) + ambient;
    var out: LookLight;
    out.direct = c * (dl * (1.0 / PI)) + white * r;
    out.ambient = c * ambient * ao;
    out.normal = ng;
    return out;
}

// the light as it goes to a target: linear times the exposure (HDR), or as fs gives it (tone mapped, encoded)
fn look_out(l: LookLight) -> vec4f {
    var out = (l.direct + l.ambient) * lights.sun_dir.w;
    if look.taps.z == 0.0 {
        if lights.sun_color.w != 0.0 {
            out = neutral(out);
        }
        if ENCODE_SRGB {
            out = srgb_encode(out);
        }
    }
    return vec4f(out, 1.0);
}

// a unit normal on the octahedron, folded into -1 ..= 1 squared
fn oct_encode(n: vec3f) -> vec2f {
    let a = n / (abs(n.x) + abs(n.y) + abs(n.z));
    if a.z < 0.0 {
        return (vec2f(1.0) - abs(a.yx)) * select(vec2f(-1.0), vec2f(1.0), a.xy >= vec2f(0.0));
    }
    return a.xy;
}

struct LookSplit {
    @location(0) direct: vec4f,
    @location(1) ambient: vec4f,
}

// the direct and the ambient light apart, linear times the exposure, the normal in their alphas
fn look_split(l: LookLight) -> LookSplit {
    let e = lights.sun_dir.w;
    let o = oct_encode(l.normal);
    var out: LookSplit;
    out.direct = vec4f(l.direct * e, o.x);
    out.ambient = vec4f(l.ambient * e, o.y);
    return out;
}

// ---------------------------------------------------------------- windows with rooms behind them (MaterialDesc::rooms; docs/RENDER3D.md "Fenster mit Räumen")

// what a window gives look_shade (its frame: c, n, roughness; how much of the point is a pane) and what is seen through the pane: the light on it
// from the sky, from the sun (before its shadow), from the room's own lamp
struct Room {
    c: vec3f,
    n: vec3f,
    roughness: f32,
    pane: f32,
    sky: vec3f,
    sun: vec3f,
    lamp: vec3f,
}

// a number out of a window's own (0 ..= 1)
fn room_dice(seed: f32, k: f32) -> f32 {
    return fract(sin(seed * 12.9898 + k * 78.233) * 43758.547);
}

// what lies across the street from a window, as a pane shows it: a row of houses about the horizon, the sky and its clouds over them
fn pane_mirror(r: vec3f, world: vec3f) -> vec3f {
    let level = max(length(r.xz), 1e-3);
    // (about the horizon in steps, each a house of its own height and colour)
    let turn = atan2(r.z, r.x) * 5.7;
    let i = floor(turn);
    let a = fract(sin(i * 91.7) * 43758.547);
    let b = fract(sin(i * 37.1 + 2.0) * 43758.547);
    // (a gable now and then)
    let top = 0.20 + 0.26 * a - select(0.0, 0.22 * abs(turn - i - 0.5), b > 0.5);
    let up = r.y / level;
    let side = vec3f(-r.x, 0.0, -r.z) / level;
    let wall = mix(vec3f(0.42, 0.36, 0.29), vec3f(0.30, 0.27, 0.25), b) * (0.75 + 0.5 * a);
    let house = wall * (sky_irradiance(side) + lights.sun_color.xyz * (0.55 * max(dot(side, lights.sun_dir.xyz), 0.0) / PI));
    let street = vec3f(0.16, 0.155, 0.15) * sky_irradiance(vec3f(0.0, 1.0, 0.0));
    var sky = look.sky.xyz * (1.0 - 0.35 * clamp(r.y, 0.0, 1.0)) + look.glow.xyz * (0.5 + 0.5 * dot(r, look.sun_h.xyz));
    if air.body.w > 0.0 && r.y > 0.04 {
        // (the clouds as their map has them, where the ray goes through their foot)
        let q = world.xz + r.xz * (max(air.cloud.x + 0.2 * air.cloud.y - world.y, 0.0) / r.y);
        let m = body_map(q, 1.0).x;
        let cloud = look.sky.xyz * 0.9 + lights.sun_color.xyz * (0.30 / PI);
        sky = mix(sky, cloud, smoothstep(-60.0, 260.0, m) * smoothstep(0.04, 0.16, r.y) * 0.8);
    }
    let high = smoothstep(top - 0.012, top + 0.012, up);
    let low = smoothstep(-0.10, -0.06, up);
    return mix(mix(street, house, low), sky, high);
}

// a window's point.  Its cell of the base texture is the window as one sees it from outside: the frame with its bars, premultiplied, its alpha how solid
// it is; the normal map gives the frame its edges.  The length of the vertices' normal less 1 is the window's number: bits 0 ..= 7 its seed, 8 ..= 11 the
// kind of room, 12: a lamp is on, 13: always, 14 ..= 16: what hangs behind the pane, 17: nothing does.  The whole
// parts of its uv plus 1 are its breadth and height in sixteenths of a metre
// (foot: how broad a pixel is on the wall, m)
fn room_seen(mi: u32, m: Material, normal: vec3f, uv: vec2f, world: vec3f, dx: vec2f, dy: vec2f, foot: f32) -> Room {
    let d = details[mi];
    let len = max(length(normal), 1e-3);
    let ng = normal / len;
    let code = u32(max(len - 0.5, 0.0));
    let lev = look.sun_h.w;
    // the wall's own axes: to the right as one stands before it, up, out
    var t = vec3f(ng.z, 0.0, -ng.x);
    t = t * inverseSqrt(max(dot(t, t), 1e-6));
    let b = cross(ng, t);
    let away = world - view.eye.xyz;
    let dist = max(length(away), 1e-3);
    let v = away / dist;
    // (metres aside and up for a metre into the room)
    let into = max(-dot(v, ng), 0.05);
    let slope = vec2f(dot(v, t), dot(v, b)) / into;
    let cells = vec2f(d.scale, d.strength * 64.0);
    let whole = floor(uv);
    let at = (uv - whole) * cells;
    let cell = floor(at);
    let size = (whole + 1.0) * 0.0625;
    // where in the window (m, from its lower left corner)
    let q = ((at - cell) - 0.004) * (1.0 / 0.992);
    let p = vec2f(q.x, 1.0 - q.y) * size;
    let kind = (code >> 8u) & 15u;
    // (one of the shops, 6 ..= 11)
    let shop = kind - 6u < 6u;
    let seed = f32(code & 255u) + f32(kind) * 3.0;
    let r0 = room_dice(seed, 1.0);
    let r1 = room_dice(seed, 2.0);
    let r2 = room_dice(seed, 3.0);
    let r3 = room_dice(seed, 4.0);
    // ---- the room about the window: how far its walls stand from the window's edges, its floor, its ceiling, how deep it is
    var lo = vec3f(-0.45 - 1.3 * r0, -0.85, 0.0);
    var hi = vec3f(size.x + 0.45 + 1.3 * r1, size.y + 0.32, 3.2 + 1.8 * r2);
    if shop {
        lo = vec3f(-1.2 - 1.6 * r0, -0.28, 0.0);
        hi = vec3f(size.x + 1.2 + 1.6 * r1, size.y + 0.55, 4.6 + 1.6 * r2);
    }
    if kind == 5u || kind == 14u {
        // (a hall, a church)
        lo = vec3f(-4.0, -1.4, 0.0);
        hi = vec3f(size.x + 4.0, size.y + 1.4, 9.0);
    }
    let room = hi - lo;
    // ---- where the look through the pane ends: a side wall, the floor or the ceiling, the back
    const GLASS: f32 = 0.05;
    let o = p + slope * GLASS;
    let to_side = select(lo.x - o.x, hi.x - o.x, slope.x > 0.0) / select(min(slope.x, -1e-4), max(slope.x, 1e-4), slope.x > 0.0);
    let to_flat = select(lo.y - o.y, hi.y - o.y, slope.y > 0.0) / select(min(slope.y, -1e-4), max(slope.y, 1e-4), slope.y > 0.0);
    let deep = max(min(min(to_side, to_flat), hi.z), 0.0);
    let end = vec3f(o + slope * deep, deep);
    // ---- the tiles of what is inside: the curtain right behind the pane, what stands in the room, the wall it ends at
    const TILE: f32 = 0.125;
    const RIM: f32 = 0.012;
    var tile = vec2f(f32((code >> 14u) & 7u), 0.0);
    if (code & 131072u) != 0u {
        tile.x = -1.0;
    }
    var stand = vec2f(floor(8.0 * room_dice(seed, 5.0)), 3.0);
    var back = vec2f(floor(8.0 * room_dice(seed, 6.0)), 1.0);
    if shop {
        stand = vec2f(f32(kind) - 6.0, 5.0);
        back = vec2f(f32(kind) - 6.0, 4.0);
    } else if kind >= 1u {
        stand = vec2f(f32(kind & 7u), 6.0);
        back = vec2f(f32(kind & 7u), 2.0);
    }
    let zs = select(0.30 * room.z + 0.35, 0.62, shop);
    let ps = o + slope * zs;
    let wide = select(2.7, max(size.x, 1.2), shop);
    let us = vec2f((ps.x - 0.5 * size.x - select(0.8 * (r1 - 0.5), 0.0, shop)) / wide + 0.5, (ps.y - lo.y) / select(2.7, 2.4, shop));
    // (0 the back, 1 a side wall, 2 the floor or the ceiling)
    var ends = 0u;
    if to_side < hi.z {
        ends = 1u;
    }
    if to_flat < min(hi.z, to_side) {
        ends = 2u;
    }
    let at_back = ends == 0u;
    let ub = vec2f(select(end.z / room.z, (end.x - lo.x) / room.x, at_back), (end.y - lo.y) / room.y);
    var face = vec4f(0.0);
    var inner = vec4f(0.0);
    var solid = 0.0;
    var frame = vec3f(0.0);
    var tn = vec3f(0.0, 0.0, 1.0);
    var cloth = vec4f(0.0);
    var things = vec4f(0.0);
    var wall = vec4f(0.0);
    let slots = u32(look.terrain.z) - 1u;
    for (var k = 0u; k < slots; k++) {
        var w = NO_TEXTURE;
        var u = uv;
        var gx = dx * lev;
        var gy = dy * lev;
        switch k {
            case 0u: { w = m.textures.x; }
            case 1u: {
                // (the pane lies behind the frame's face: what one sees there may be a bar's side)
                if foot < 0.03 {
                    let s = clamp(o / size, vec2f(0.0), vec2f(1.0));
                    w = m.textures.x;
                    u = (cell + 0.004 + 0.992 * vec2f(s.x, 1.0 - s.y)) / cells;
                }
            }
            case 2u: { w = m.textures.z; }
            case 3u: {
                if tile.x >= 0.0 {
                    let s = clamp(o / size, vec2f(0.0), vec2f(1.0));
                    w = d.albedo;
                    u = (tile + RIM + (1.0 - 2.0 * RIM) * vec2f(select(s.x, 1.0 - s.x, r0 > 0.5), 1.0 - s.y)) * TILE;
                    let g = foot * TILE / size;
                    gx = vec2f(g.x, 0.0);
                    gy = vec2f(0.0, g.y);
                }
            }
            case 4u: {
                if zs < deep && us.x > 0.0 && us.x < 1.0 && us.y > 0.0 && us.y < 1.0 {
                    w = d.albedo;
                    u = (stand + RIM + (1.0 - 2.0 * RIM) * vec2f(select(us.x, 1.0 - us.x, r2 > 0.5), 1.0 - us.y)) * TILE;
                    let g = foot * (1.0 + zs / (dist * into)) * TILE / wide;
                    gx = vec2f(g, 0.0);
                    gy = vec2f(0.0, g);
                }
            }
            default: {
                if ends < 2u {
                    w = d.albedo;
                    // (a side wall shows another of them)
                    var c = back;
                    if !at_back && kind == 0u {
                        c.x = fract((back.x + 3.0) * 0.125) * 8.0;
                    }
                    u = (c + RIM + (1.0 - 2.0 * RIM) * vec2f(ub.x, 1.0 - ub.y)) * TILE;
                    let g = foot * (1.0 + end.z / (dist * into)) * TILE / room.y;
                    gx = vec2f(g, 0.0);
                    gy = vec2f(0.0, g);
                }
            }
        }
        if w == NO_TEXTURE {
            continue;
        }
        let s = sample_texture(w, u, gx, gy);
        switch k {
            case 0u: { face = s; }
            case 1u: { inner = s; }
            case 2u: { tn = s.xyz * 2.0 - 1.0; }
            case 3u: { cloth = s; }
            case 4u: { things = s; }
            default: { wall = s; }
        }
    }
    // ---- the frame, on its inner edges a bar's side
    solid = face.w;
    frame = face.xyz;
    let edge = (1.0 - solid) * inner.w;
    frame = frame + inner.xyz * (0.55 * (1.0 - solid));
    solid = solid + edge;
    let open = clamp(1.0 - solid, 0.0, 1.0);
    var out: Room;
    out.c = frame * m.base_color.xyz;
    out.pane = open;
    out.roughness = mix(0.07, 0.55, solid);
    let outside = sky_irradiance(ng);
    let ls = vec3f(dot(lights.sun_dir.xyz, t), dot(lights.sun_dir.xyz, b), dot(lights.sun_dir.xyz, ng));
    let sunny = lights.sun_color.xyz * (1.0 / PI);
    // (each pane hangs a little askew and is not quite flat: every one mirrors another piece of the sky)
    let tilt = vec2f(room_dice(seed, 7.0 + floor(2.0 * q.x)), room_dice(seed, 9.0 + floor(2.0 * q.x))) - 0.5;
    let wave = vec2f(sin(p.y * 5.0 + seed), sin(p.x * 6.0 + 1.7 * seed)) * 0.004;
    let lean = tilt * 0.05 + wave;
    out.n = normalize(ng * mix(1.0, max(tn.z, 0.2), solid) + t * mix(lean.x, tn.x * m.normal_scale, solid) + b * mix(lean.y, tn.y * m.normal_scale, solid));
    // ---- the room's own colours: paper on its walls, boards or a carpet, a white ceiling
    let tone = room_dice(seed, 11.0);
    var paper = mix(vec3f(0.62, 0.55, 0.42), vec3f(0.46, 0.52, 0.50), smoothstep(0.3, 0.7, tone));
    paper = mix(paper, vec3f(0.66, 0.63, 0.58), step(0.55, room_dice(seed, 12.0)));
    if kind >= 1u {
        paper = vec3f(0.60, 0.59, 0.55);
    }
    var ni = vec3f(0.0, 0.0, 1.0);
    // (the tiles are premultiplied)
    var ci = paper * (1.0 - wall.w) + wall.xyz;
    if ends > 0u {
        if ends == 1u {
            ni = vec3f(select(1.0, -1.0, slope.x > 0.0), 0.0, 0.0);
            ci = ci * 0.9;
        } else if slope.y > 0.0 {
            ni = vec3f(0.0, -1.0, 0.0);
            ci = vec3f(0.70, 0.69, 0.66);
        } else {
            ni = vec3f(0.0, 1.0, 0.0);
            let boards = 0.85 + 0.3 * room_dice(floor(end.x * 7.0), 3.0);
            ci = mix(vec3f(0.24, 0.15, 0.085) * boards, vec3f(0.24, 0.10, 0.08), step(0.6, r3) * step(abs(end.x - 0.5 * size.x), 1.1) * step(abs(end.z - 1.8), 0.9));
            if kind >= 1u && !shop {
                // (slabs, a floor that is washed)
                ci = vec3f(0.27, 0.27, 0.25) * (0.94 + 0.12 * room_dice(floor(end.x * 2.0) + 7.0 * floor(end.z * 2.0), 2.0));
            }
        }
    }
    // (darker into its corners)
    let c0 = abs((end - lo) / room - 0.5) * 2.0;
    let e0 = select(max(c0.y, select(c0.z, c0.x, at_back)), max(c0.x, c0.z), ends == 2u);
    var dim = 1.0 - 0.45 * smoothstep(0.72, 1.0, e0);
    var spot = end;
    var ct = ci;
    if things.w > 0.0 {
        ct = ci * (1.0 - things.w) + things.xyz;
        spot = mix(end, vec3f(ps, zs), things.w);
        ni = normalize(mix(ni, vec3f(0.0, 0.3, 1.0), things.w));
        dim = mix(dim, 1.0, things.w);
    }
    // ---- the light in there: the day through the window, the less the deeper; the sun's patch; the lamp under the ceiling
    let through = open * 0.84;
    let fall = 0.07 + 0.42 / (1.0 + spot.z * spot.z * 0.55);
    let bare = 1.0 - cloth.w;
    out.sky = outside * ct * (fall * dim * through * bare);
    if shop {
        // (its lamps are on by day, and its panes are large)
        out.sky = out.sky + (0.30 * dim * through) * max(outside.x, outside.y) * vec3f(1.0, 0.90, 0.74) * ct;
    }
    if ls.z > 0.02 {
        let e = spot.xy + ls.xy * (spot.z / ls.z);
        let soft = 0.012 + 0.012 * spot.z;
        let inside = smoothstep(vec2f(-soft), vec2f(soft), e) * smoothstep(vec2f(-soft), vec2f(soft), size - e);
        // (the frame's middle bar throws its own)
        let bar = 1.0 - 0.85 * (1.0 - smoothstep(0.03, 0.03 + soft, abs(e.x - 0.5 * size.x))) * select(1.0, 0.0, shop);
        out.sun = sunny * ct * (max(dot(ni, vec3f(ls.x, ls.y, ls.z)), 0.0) * inside.x * inside.y * bar * 0.7 * through * bare);
    }
    // ---- cloth behind the pane: the day on it from outside
    let cc = cloth.xyz;
    out.sky = out.sky + outside * cc * (0.72 * through);
    out.sun = out.sun + sunny * cc * (max(ls.z, 0.0) * 0.72 * through);
    if ((code >> 12u) & 1u) != 0u {
        // (a lamp's light: warm, now and then a cooler one)
        let hue = room_dice(seed, 13.0);
        var warm = mix(vec3f(1.0, 0.62, 0.30), vec3f(1.0, 0.80, 0.56), hue);
        if shop || kind == 4u || kind == 5u {
            warm = vec3f(1.0, 0.90, 0.74);
        }
        let bulb = vec3f(mix(lo.x, hi.x, 0.5), hi.y - 0.45, 0.5 * hi.z);
        let g = spot - bulb;
        let power = m.emissive.x * (0.55 + 0.9 * room_dice(seed, 14.0)) * select(3.2, 5.0, shop);
        let lit = 0.30 + 0.85 / (1.0 + dot(g, g) * 0.45);
        // (the lamp itself)
        let ray = normalize(vec3f(slope, 1.0));
        let off = bulb - vec3f(o, 0.0);
        let miss = length(off - ray * dot(off, ray));
        let glow = smoothstep(0.17, 0.12, miss) * step(dot(off, ray), length(vec3f(slope, 1.0)) * deep + 0.1);
        out.lamp = warm * (power * through) * (bare * (ct * (lit * dim) + vec3f(1.6) * glow * (1.0 - things.w)) + cc * 0.30);
    }
    return out;
}

// what stands across the street and the sky over it as a pane shows them from afar, without clouds
fn far_mirror(up: f32, here: vec3f) -> vec3f {
    return mix(here * vec3f(0.36, 0.32, 0.28), look.sky.xyz * 0.85, smoothstep(0.22, 0.34, up));
}

// a point of an opaque list: its material, of a family the one its normal's length names (Renderer::add_material_family: 4 to the
// number; a smooth surface's normal is shorter between its corners, by less than a member), a storey's picture with its panes.  (look_shade is called
// in one place: compilers put its whole body wherever it is called)
fn look_point(f: VsOut, dx: vec2f, dy: vec2f, px: vec3f, py: vec3f, back: bool) -> LookLight {
    var mi = f.material;
    var normal = f.normal;
    if (materials[mi].flags & FAMILY) != 0u {
        let l2 = max(dot(normal, normal), 1e-6);
        mi = mi + u32(max(floor(log2(l2) * 0.25 + 0.85), 0.0));
        normal = normal * inverseSqrt(l2);
    }
    var m = materials[mi];
    let c = base_color(m, f.uv, dx * look.sun_h.w, dy * look.sun_h.w);
    var open = 0.0;
    if (m.flags & STOREYS) != 0u {
        // (a storey from afar: its panes are open in the picture.  Its wall gets old as others do: its row has no finer pattern, only the years)
        open = clamp(1.0 - c.w, 0.0, 1.0);
        m.roughness = 0.9;
        m.flags = DETAIL;
    }
    var o = look_shade(mi, m, c, normal, f.uv, f.world, dx, dy, px, py, back, f.position.xy);
    if open > 0.0 {
        // (dark rooms, some darker than others, the sky or the houses across in them)
        let cells = vec2f(details[mi].scale, details[mi].strength * 64.0);
        let bay = floor((f.uv - floor(f.uv)) * cells);
        let r = room_dice(bay.x + bay.y * 7.0, 1.0);
        let v = normalize(f.world - view.eye.xyz);
        let x = 1.0 - clamp(-dot(v, o.normal), 0.0, 1.0);
        let up = reflect(v, normalize(o.normal + vec3f(0.0, 0.05 * (r - 0.5), 0.0))).y;
        let here = sky_irradiance(o.normal);
        o.ambient = o.ambient + (here * vec3f(1.0, 0.95, 0.88) * (0.045 + 0.07 * r) + far_mirror(up, here) * (0.085 + 0.915 * x * x * x * x * x)) * open;
    }
    return o;
}

// a point of a MASK list after its test; in the pipelines for windows (WINDOWS) one of those: its frame shaded as anything else, behind it the room, on
// the pane what lies across
fn mask_point(f: VsOut, m0: Material, c0: vec4f, dx: vec2f, dy: vec2f, px: vec3f, py: vec3f, back: bool) -> LookLight {
    var m = m0;
    var c = c0;
    var r: Room;
    r.pane = -1.0;
    if WINDOWS {
        if (m.flags & ROOMS) != 0u {
            r = room_seen(f.material, m, f.normal, f.uv, f.world, dx, dy, min(length(px), length(py)));
            bent = r.n;
            pane = r.pane;
            m.textures = vec4u(NO_TEXTURE);
            m.emissive_texture = NO_TEXTURE;
            m.emissive = vec3f(0.0);
            m.metallic = 0.0;
            m.roughness = r.roughness;
            m.flags = 0u;
            c = vec4f(r.c, 1.0);
        }
    }
    var o = look_shade(f.material, m, c, f.normal, f.uv, f.world, dx, dy, px, py, back, f.position.xy);
    if WINDOWS {
        if r.pane >= 0.0 {
            o.direct = o.direct + r.sun * o.sun + r.lamp;
            o.ambient = o.ambient + r.sky;
        }
        if r.pane > 0.0 {
            let v = normalize(f.world - view.eye.xyz);
            let x = 1.0 - clamp(-dot(v, r.n), 0.0, 1.0);
            // (two panes, each with two faces)
            o.ambient = o.ambient + pane_mirror(reflect(v, r.n), f.world) * (r.pane * (0.085 + 0.915 * x * x * x * x * x));
        }
    }
    return o;
}

@fragment
fn fs_look(f: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    return look_out(look_point(f, dx, dy, px, py, DOUBLE_SIDED && !front));
}

@fragment
fn fs_look_mask(f: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    let m = materials[f.material];
    let c = base_color(m, f.uv, dx * look.sun_h.w, dy * look.sun_h.w);
    // (GAME2 wave 4b) and the pixels another level of a cross-fade takes
    if c.w < m.alpha_cutoff || look_faded(f.fade, f.position.xy) {
        discard;
    }
    return look_out(mask_point(f, m, c, dx, dy, px, py, DOUBLE_SIDED && !front));
}

// (GAME2, the region's woods) a MASK fragment's coverage alone, as fs_look_mask and fs_look_split_mask decide it: a pass of these writes the depth
// of cards full of leaves, and the lit pass after it (depth equal) shades each pixel once (look.rs Pipes::mask_cover)
@fragment
fn fs_look_mask_cover(f: VsOut) {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let m = materials[f.material];
    let c = base_color(m, f.uv, dx * look.sun_h.w, dy * look.sun_h.w);
    if c.w < m.alpha_cutoff || look_faded(f.fade, f.position.xy) {
        discard;
    }
}

@fragment
fn fs_look_split(f: VsOut, @builtin(front_facing) front: bool) -> LookSplit {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    return look_split(look_point(f, dx, dy, px, py, DOUBLE_SIDED && !front));
}

@fragment
fn fs_look_split_mask(f: VsOut, @builtin(front_facing) front: bool) -> LookSplit {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    let m = materials[f.material];
    let c = base_color(m, f.uv, dx * look.sun_h.w, dy * look.sun_h.w);
    // (GAME2 wave 4b) and the pixels another level of a cross-fade takes
    if c.w < m.alpha_cutoff || look_faded(f.fade, f.position.xy) {
        discard;
    }
    return look_split(mask_point(f, m, c, dx, dy, px, py, DOUBLE_SIDED && !front));
}

// blended instances as fs_blend draws them, shaded here (premultiplied alpha)
@fragment
fn fs_blend_look(f: BlendOut, @builtin(front_facing) ccw: bool) -> @location(0) vec4f {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    let front = ccw != ((f.flags & 4u) != 0u);
    if !front && (f.flags & 2u) == 0u {
        discard;
    }
    let m = materials[f.material];
    let c = base_color(m, f.uv, dx * look.sun_h.w, dy * look.sun_h.w);
    let a = clamp(c.w, 0.0, 1.0);
    let s = look_out(look_shade(f.material, m, c, f.normal, f.uv, f.world, dx, dy, px, py, !front, f.position.xy));
    return vec4f(s.xyz * a, a);
}

// (engine wave 1) the same in a scene with air: seen through it (linear light alone: the passes after it tone map)
@fragment
fn fs_blend_look_air(f: BlendOut, @builtin(front_facing) ccw: bool) -> @location(0) vec4f {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    let front = ccw != ((f.flags & 4u) != 0u);
    if !front && (f.flags & 2u) == 0u {
        discard;
    }
    let m = materials[f.material];
    let c = base_color(m, f.uv, dx * look.sun_h.w, dy * look.sun_h.w);
    let a = clamp(c.w, 0.0, 1.0);
    let s = look_out(look_shade(f.material, m, c, f.normal, f.uv, f.world, dx, dy, px, py, !front, f.position.xy));
    return air_over(vec4f(s.xyz * a, a), f.world);
}

// (GAME2, the region's trees) a deep impostor shows wood among its leaves: what is not greener than it is red lets no light through
fn impostor_leaves(w: u32, c: vec3f) -> u32 {
    let leaf = clamp((c.y - c.x) / max(c.y, 1e-4) * 6.0 + 0.4, 0.0, 1.0);
    return (w & ~255u) | u32(f32(w & 255u) * leaf + 0.5);
}

// (GAME2 wave 4b) impostors in the picture of style 1 (draw.wgsl's impostor_sample)
@fragment
fn fs_look_impostor(f: ImpOut) -> @location(0) vec4f {
    let q = impostor_q(f);
    let dqx = dpdxFine(q);
    let dqy = dpdyFine(q);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    let i = impostor_sample(f, q, dqx * look.sun_h.w, dqy * look.sun_h.w, false, true);
    if i.albedo.w < 0.5 || look_faded(f.fade, f.position.xy) {
        discard;
    }
    var m = impostor_material(f.material);
    if f.radius_frames.y >= DEEP {
        m.leaves = impostor_leaves(m.leaves, i.albedo.xyz);
    } else {
        far_out = lights.sun_dir.xyz * f.radius_frames.x;
    }
    return look_out(look_shade(f.material, m, vec4f(i.albedo.xyz * impostor_tint(f), 1.0), i.normal, vec2f(0.0), i.at, vec2f(0.0), vec2f(0.0), px, py, false, f.position.xy));
}

// (L2) an impostor's coverage alone, as fs_look_impostor and fs_look_split_impostor decide it (the frames' albedo, its alpha, the
// cross-fade's pattern), without the normals and the light: a pass of these writes the impostors' depth, and the lit pass after it
// (depth equal, not written) shades each pixel once instead of every impostor drawn over it (look.rs Pipes::impostor_cover)
@fragment
fn fs_look_impostor_cover(f: ImpOut) {
    let q = impostor_q(f);
    let dqx = dpdxFine(q);
    let dqy = dpdyFine(q);
    let i = impostor_sample(f, q, dqx * look.sun_h.w, dqy * look.sun_h.w, false, false);
    if i.albedo.w < 0.5 || look_faded(f.fade, f.position.xy) {
        discard;
    }
}

@fragment
fn fs_look_split_impostor(f: ImpOut) -> LookSplit {
    let q = impostor_q(f);
    let dqx = dpdxFine(q);
    let dqy = dpdyFine(q);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    let i = impostor_sample(f, q, dqx * look.sun_h.w, dqy * look.sun_h.w, false, true);
    if i.albedo.w < 0.5 || look_faded(f.fade, f.position.xy) {
        discard;
    }
    var m = impostor_material(f.material);
    if f.radius_frames.y >= DEEP {
        m.leaves = impostor_leaves(m.leaves, i.albedo.xyz);
    } else {
        far_out = lights.sun_dir.xyz * f.radius_frames.x;
    }
    return look_split(look_shade(f.material, m, vec4f(i.albedo.xyz * impostor_tint(f), 1.0), i.normal, vec2f(0.0), i.at, vec2f(0.0), vec2f(0.0), px, py, false, f.position.xy));
}
