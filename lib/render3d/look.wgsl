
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
    // x: filter taps, y: blocker search taps, z: 1 linear light times the exposure (HDR), w: detail textures on
    taps: vec4f,
    // the sky light (sky.w: on): the sky's and the ground's radiance, the glow's; the sun's horizontal direction.  (GAME2 wave 5)
    // ground.w: the bits the cross-fade's pattern is turned by in this frame (0 without the anti-aliasing over time), glow.w 1:
    // a normal map's spread within a texel goes into the roughness, sun_h.w: what the textures' derivatives are scaled by (2 to
    // the mip levels' shift)
    sky: vec4f,
    ground: vec4f,
    glow: vec4f,
    sun_h: vec4f,
    // the terrain: x triplanar on steep slopes, y its layers' normal maps; z, w: 6 and 4, the bounds of look_shade's loop
    // over its textures and of terrain_look's over the layers (from the block, not constants: compilers unroll loops of
    // a constant bound, and every copy of sample_texture, a large switch over the arrays, costs a browser seconds)
    terrain: vec4f,
    // per terrain layer the offset of its uv in y (the origin's place in the texture's repeat)
    terrain_y: vec4f,
    // 16 rotations (cos, sin) of the filter's disc by the pixel's place in a 4 x 4 tile, two to an entry
    rot: array<vec4f, 8>,
    // the filter's Vogel disc (32 points of unit radius), then the search's (16 points), two to an entry
    disk: array<vec4f, 24>,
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
    reserved: f32,
}

@group(0) @binding(8) var<uniform> look: Look;
@group(2) @binding(4) var<storage, read> details: array<Detail>;
// (engine wave 1) the air (air_over.wgsl's block, zeros without it), the noise of its clouds (air_cloud.wgsl)
@group(2) @binding(5) var<uniform> air: AirBlock;
@group(2) @binding(6) var air_noise: texture_2d_array<f32>;
@group(2) @binding(7) var air_rep: sampler;

// Material::flags: detail textures
const DETAIL: u32 = 8u;

// what a point's shading gives: the light of the sun, the point and spot lights and the emission; the ambient light (or the
// sky's) times the material's occlusion; the geometric normal (turned round on a back face) for the ambient occlusion
struct LookLight {
    direct: vec3f,
    ambient: vec3f,
    normal: vec3f,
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
    if (m.flags & DETAIL) != 0u && look.taps.w != 0.0 {
        d = details[mi];
        dw = 1.0 - smoothstep(d.fade0, d.fade1, length(view.eye.xyz - world));
    }
    // the textures through one call of sample_texture (look.terrain.z: 6 slots): metallic and roughness, the normal map,
    // the detail's albedo and normal map (at its scale), the occlusion, the emission
    let slots = u32(look.terrain.z);
    let lev = look.sun_h.w;
    var spread = 0.0;
    for (var q = 0u; q < slots; q++) {
        var t = NO_TEXTURE;
        switch q {
            case 0u: { t = m.textures.y; }
            case 1u: { t = m.textures.z; }
            case 2u: { t = select(NO_TEXTURE, d.albedo, dw > 0.0); }
            case 3u: { t = select(NO_TEXTURE, d.normal, dw > 0.0); }
            case 4u: { t = m.textures.w; }
            default: { t = m.emissive_texture; }
        }
        if t == NO_TEXTURE {
            continue;
        }
        let k = select(1.0, d.scale, q == 2u || q == 3u);
        let r = sample_texture(t, uv * k, dx * k * lev, dy * k * lev);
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
            default: {
                emissive = emissive * r.xyz;
            }
        }
    }
    metallic = clamp(metallic, 0.0, 1.0);
    roughness = clamp(roughness, 0.0, 1.0);
    var n = ng;
    if bump {
        n = bumped(ng, tn, px, py, dx, dy);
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
        specular = sky_radiance(reflect(-v, n), roughness);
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

@fragment
fn fs_look(f: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let dx = dpdxFine(f.uv);
    let dy = dpdyFine(f.uv);
    let px = dpdxFine(f.world);
    let py = dpdyFine(f.world);
    let m = materials[f.material];
    return look_out(look_shade(f.material, m, base_color(m, f.uv, dx * look.sun_h.w, dy * look.sun_h.w), f.normal, f.uv, f.world, dx, dy, px, py, DOUBLE_SIDED && !front, f.position.xy));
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
    return look_out(look_shade(f.material, m, c, f.normal, f.uv, f.world, dx, dy, px, py, DOUBLE_SIDED && !front, f.position.xy));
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
    let m = materials[f.material];
    return look_split(look_shade(f.material, m, base_color(m, f.uv, dx * look.sun_h.w, dy * look.sun_h.w), f.normal, f.uv, f.world, dx, dy, px, py, DOUBLE_SIDED && !front, f.position.xy));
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
    return look_split(look_shade(f.material, m, c, f.normal, f.uv, f.world, dx, dy, px, py, DOUBLE_SIDED && !front, f.position.xy));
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
    return look_out(look_shade(f.material, m, vec4f(i.albedo.xyz * impostor_tint(f.material), 1.0), i.normal, vec2f(0.0), i.at, vec2f(0.0), vec2f(0.0), px, py, false, f.position.xy));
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
    return look_split(look_shade(f.material, m, vec4f(i.albedo.xyz * impostor_tint(f.material), 1.0), i.normal, vec2f(0.0), i.at, vec2f(0.0), vec2f(0.0), px, py, false, f.position.xy));
}
