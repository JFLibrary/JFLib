// hdr: (GAME2 wave 2b) the passes after a scene drawn in linear light (look.rs, hdr.rs; docs/RENDER3D.md "Das Bild von
// Stil 1"), each one triangle over its target, and two compute shaders for the automatic exposure.
//
// fs_ao: GTAO (Jimenez, Wu, Pesce, Jarabo 2016, "Practical Real-Time Strategies for Accurate Indirect Occlusion"): per pixel
//   `slices` planes through the view vector, their directions turned per pixel in a 4 x 4 tile; in each the highest horizon
//   on either side within `radius` from `steps` samples of the depth buffer (an occluder fades over the radius' last
//   share), the cosine-weighted visibility between the two horizons integrated in closed form against the normal's
//   projection into the plane.  No transcendental function: the arc cosine as a polynomial (Abramowitz and Stegun 4.4.45,
//   6.7e-5 off at most), cos and sin of the angles by identities.  At half resolution each pixel takes the depth and normal
//   of the top left of its 2 x 2.
// fs_ao_blur: the tile's noise removed by a 4 x 4 blur whose weights fall with the distance from the pixel's plane (a tent)
// fs_compose: direct + ambient * occlusion (at half resolution the four nearest values, bilinear times their depth's likeness)
// fs_down0: the bright part (a soft knee below the threshold, nothing at all below threshold - knee) of 2 x 2 pixels times
//   the exposure, averaged: the first level of the bloom, its light's sum exactly the bright part's
// fs_down: 13 bilinear taps per level (Jimenez 2014, "Next Generation Post Processing in Call of Duty"; weights summing to 1)
// fs_up: each level (1 - radius) of its own and radius of a 3 x 3 tent over the coarser one: the light's sum kept
// cs_histogram: log2 of the luminance of every other pixel in x and y, 8 bins an octave from 2^-10 (exponent and the
//   mantissa's top three bits: exact), counted in workgroup memory, then into the scene's buffer
// cs_exposure: the mean log2 between the low and the high shares of the samples, the exposure that brings it to the key
//   (clamped), approached at the rates the CPU computed from the frame's time (the first frame takes it at once)
// fs_final: times the exposure; with bloom the bright part replaced by strength times the spread light (the sum kept, below
//   the threshold nothing changes); the tone mapper; the grading's 3D table (trilinear here, exact at its points, so a table
//   of the identity with 2^k + 1 points a side changes nothing); sRGB for 8-bit targets (ENCODE_SRGB)

@id(0) override ENCODE_SRGB: bool = false;

struct Hdr {
    // the camera's axes in the world: right (w: 1 orthographic), up (w: 1 a viewmodel takes the depths above 0.5), forward
    right: vec4f,
    up: vec4f,
    fwd: vec4f,
    // the lens: zz, zw (depth = zz + zw / z; orthographic zz + zw z), fx, fy (clip x = fx x, clip y = fy y; / z)
    lens: vec4f,
    // AO: radius (world), 1 / its falloff's width, strength, samples per side
    ao: vec4f,
    // AO: slices, the slices' turn (cos, sin of pi / slices), 1 at half resolution
    ao2: vec4f,
    // bloom: threshold, knee, strength (0: none), radius (the coarser levels' share)
    bloom: vec4f,
    // the last pass: x 1 Neutral, y the grading table's points a side (0: none), z 1 automatic exposure
    fin: vec4f,
    // the automatic exposure: key, min, max, this frame's rate towards a brighter image
    expo: vec4f,
    // its rate towards a darker one, the low and the high shares left out
    expo2: vec4f,
    // AO: x how far beyond the radius at the pixel's depth the samples reach on the screen (occluders nearer the eye take
    // more pixels), y the thin occluders' compensation (a sample's distance in depth counts 1 + y times); (GAME2 wave 5) z, w:
    // this frame's place of the noise's tile (0 without the anti-aliasing over time)
    ao3: vec4f,
    // the first slice's direction (cos, sin) on the screen by the pixel's place in a 4 x 4 tile, two to an entry
    rot: array<vec4f, 8>,
}

// the exposure's state (look.rs): the exposure, its target, the mean log2 luminance, frames seen, the histogram
struct Expo {
    e: f32,
    goal: f32,
    mean: f32,
    frames: u32,
    bins: array<atomic<u32>, 128>,
}

struct ExpoRead {
    e: f32,
    goal: f32,
    mean: f32,
    frames: u32,
}

@group(0) @binding(0) var<uniform> hdr: Hdr;
@group(0) @binding(1) var depth: texture_depth_2d;
// the direct light (alpha: the normal's first octahedral coordinate), the ambient light (its second)
@group(0) @binding(2) var direct_img: texture_2d<f32>;
@group(0) @binding(3) var ambient_img: texture_2d<f32>;
// the occlusion (fs_ao_blur: the raw one, fs_compose: the blurred one)
@group(0) @binding(4) var ao_img: texture_2d<f32>;
@group(0) @binding(5) var smp: sampler;
// the image a pass reads, and a second one (fs_up: the coarser level; fs_final: the bloom)
@group(0) @binding(6) var src: texture_2d<f32>;
@group(0) @binding(7) var src2: texture_2d<f32>;
@group(1) @binding(0) var<storage, read_write> expo: Expo;
@group(1) @binding(1) var<storage, read> lut: array<vec4f>;
@group(1) @binding(2) var<storage, read> expo_r: ExpoRead;

const PI_AO: f32 = 3.141592653589793;
const LUMA: vec3f = vec3f(0.2126, 0.7152, 0.0722);

@vertex
fn vs_hdr(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4f {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    return vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

// ---------------------------------------------------------------- ambient occlusion

// the camera-space position (x right, y up, z forward) of a point at pixel coordinates q (the full image's) with depth d
fn view_pos(q: vec2f, d: f32, size: vec2f) -> vec3f {
    let ndc = vec2f(q.x / size.x * 2.0 - 1.0, 1.0 - q.y / size.y * 2.0);
    if hdr.right.w != 0.0 {
        return vec3f(ndc.x / hdr.lens.z, ndc.y / hdr.lens.w, (d - hdr.lens.x) / hdr.lens.y);
    }
    let z = hdr.lens.y / (d - hdr.lens.x);
    return vec3f(ndc.x * z / hdr.lens.z, ndc.y * z / hdr.lens.w, z);
}

// a depth that holds a surface of the world (not the clear's, not the viewmodel's)
fn world_depth(d: f32) -> bool {
    return d > 0.0 && !(hdr.up.w != 0.0 && d > 0.5);
}

// the octahedron's point back to a unit normal (look.wgsl oct_encode)
fn oct_decode(e: vec2f) -> vec3f {
    var n = vec3f(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    if n.z < 0.0 {
        let xy = (vec2f(1.0) - abs(n.yx)) * select(vec2f(-1.0), vec2f(1.0), n.xy >= vec2f(0.0));
        n = vec3f(xy, n.z);
    }
    return normalize(n);
}

// the camera-space normal of the full image's pixel q
fn view_normal(q: vec2i) -> vec3f {
    let nw = oct_decode(vec2f(textureLoad(direct_img, q, 0).w, textureLoad(ambient_img, q, 0).w));
    return vec3f(dot(nw, hdr.right.xyz), dot(nw, hdr.up.xyz), dot(nw, hdr.fwd.xyz));
}

// arc cosine, a polynomial (Abramowitz and Stegun 4.4.45: at most 6.7e-5 off)
fn ao_acos(x: f32) -> f32 {
    let a = min(abs(x), 1.0);
    let r = sqrt(1.0 - a) * (1.5707288 + a * (-0.2121144 + a * (0.074261 - 0.0187293 * a)));
    return select(PI_AO - r, r, x >= 0.0);
}

// the slice's visibility between the normal's angle n (cos_n, sin_n) and a horizon at angle h (h on the side of sign s,
// its cos c): (cos n + 2 h sin n - cos(2 h - n)) / 4
fn ao_arc(c: f32, s: f32, cos_n: f32, sin_n: f32) -> f32 {
    let h = s * ao_acos(c);
    let sin_h = s * sqrt(max(1.0 - c * c, 0.0));
    let cos_2h = 2.0 * c * c - 1.0;
    let sin_2h = 2.0 * sin_h * c;
    return (cos_n + 2.0 * h * sin_n - (cos_2h * cos_n + sin_2h * sin_n)) * 0.25;
}

// 0 ..= 15 by the pixel's place in a 4 x 4 tile (Bayer's matrix)
fn bayer(q: vec2u) -> u32 {
    let a = q.x & 1u;
    let b = q.y & 1u;
    let c = (q.x >> 1u) & 1u;
    let d = (q.y >> 1u) & 1u;
    return 4u * (((a ^ b) << 1u) | b) + (((c ^ d) << 1u) | d);
}

// GTAO at pixel q of the occlusion's image (half: of half the size)
fn gtao(q: vec2i, half: bool) -> f32 {
    let dim = vec2i(textureDimensions(depth));
    let size = vec2f(dim);
    let fq = select(q, q * 2, half);
    let d = textureLoad(depth, fq, 0);
    if !world_depth(d) {
        return 1.0;
    }
    let ortho = hdr.right.w != 0.0;
    let c = vec2f(fq) + 0.5;
    let p = view_pos(c, d, size);
    var v = vec3f(0.0, 0.0, -1.0);
    if !ortho {
        v = -normalize(p);
    }
    let n = view_normal(fq);
    let radius = hdr.ao.x;
    // the radius on the screen, in the full image's pixels
    var rpx = radius * hdr.lens.w * 0.5 * size.y;
    if !ortho {
        rpx = rpx / p.z;
    }
    if rpx < 1.0 {
        return 1.0;
    }
    rpx = min(rpx * hdr.ao3.x, 0.3 * size.y);
    let ri = bayer(vec2u(q) + vec2u(hdr.ao3.zw));
    let re = hdr.rot[ri >> 1u];
    var dir = select(re.xy, re.zw, (ri & 1u) != 0u);
    let jitter = (f32((ri * 7u + 3u) & 15u) + 0.5) * (1.0 / 16.0);
    let slices = u32(hdr.ao2.x);
    let steps = u32(hdr.ao.w);
    let turn = hdr.ao2.yz;
    var vis = 0.0;
    for (var s = 0u; s < slices; s++) {
        let dv = vec3f(dir.x, -dir.y, 0.0);
        let od = dv - v * dot(dv, v);
        let axis = normalize(cross(od, v));
        let pn = n - axis * dot(n, axis);
        let pl = length(pn);
        let cos_n = clamp(dot(pn, v) / max(pl, 1e-6), -1.0, 1.0);
        let sgn = select(-1.0, 1.0, dot(od, pn) >= 0.0);
        let sin_n = sgn * sqrt(max(1.0 - cos_n * cos_n, 0.0));
        // the lowest horizons, cos(n + pi / 2) on the side along dir and cos(n - pi / 2) on the other
        let low_p = -sin_n;
        let low_m = sin_n;
        var hp = low_p;
        var hm = low_m;
        for (var k = 0u; k < steps; k++) {
            let t = (f32(k) + jitter) / f32(steps);
            let o = dir * max(t * rpx, 1.3);
            for (var side = 0u; side < 2u; side++) {
                let sg = select(-1.0, 1.0, side == 0u);
                let sp = vec2i(floor(c + o * sg));
                if all(sp >= vec2i(0)) && all(sp < dim) {
                    let sd = textureLoad(depth, sp, 0);
                    if world_depth(sd) {
                        let delta = view_pos(vec2f(sp) + 0.5, sd, size) - p;
                        let dist = length(delta);
                        if dist > 0.0 {
                            // (the fade takes a sample in front of the point as farther: thin occluders, XeGTAO's compensation)
                            let fd = length(vec3f(delta.xy, delta.z * (1.0 + hdr.ao3.y)));
                            let w = clamp((radius - fd) * hdr.ao.y, 0.0, 1.0);
                            if side == 0u {
                                hp = max(hp, mix(low_p, dot(delta, v) / dist, w));
                            } else {
                                hm = max(hm, mix(low_m, dot(delta, v) / dist, w));
                            }
                        }
                    }
                }
            }
        }
        vis += pl * (ao_arc(hp, 1.0, cos_n, sin_n) + ao_arc(hm, -1.0, cos_n, sin_n));
        dir = vec2f(dir.x * turn.x - dir.y * turn.y, dir.x * turn.y + dir.y * turn.x);
    }
    return clamp(vis / f32(slices), 0.0, 1.0);
}

@fragment
fn fs_ao(@builtin(position) at: vec4f) -> @location(0) vec4f {
    return vec4f(gtao(vec2i(at.xy), hdr.ao2.w != 0.0), 0.0, 0.0, 1.0);
}

// a 4 x 4 blur over the noise's tile, the weights falling with a sample's distance from the pixel's plane
@fragment
fn fs_ao_blur(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = vec2i(at.xy);
    let half = hdr.ao2.w != 0.0;
    let dim = vec2i(textureDimensions(ao_img));
    let full = vec2i(textureDimensions(depth));
    let size = vec2f(full);
    let fq = select(q, q * 2, half);
    let d = textureLoad(depth, fq, 0);
    let mid = textureLoad(ao_img, q, 0).x;
    if !world_depth(d) {
        return vec4f(mid, 0.0, 0.0, 1.0);
    }
    let p = view_pos(vec2f(fq) + 0.5, d, size);
    let n = view_normal(fq);
    // a pixel's width at the point (the tolerance grows with it), and a tenth of the radius
    var foot = 2.0 / (hdr.lens.w * size.y);
    if hdr.right.w == 0.0 {
        foot = foot * p.z;
    }
    let tol = 0.1 * hdr.ao.x + 4.0 * foot * select(1.0, 2.0, half);
    var sum = 0.0;
    var wsum = 0.0;
    for (var j = -2; j < 2; j++) {
        for (var i = -2; i < 2; i++) {
            let t = clamp(q + vec2i(i, j), vec2i(0), dim - 1);
            let ft = select(t, t * 2, half);
            let sd = textureLoad(depth, ft, 0);
            if world_depth(sd) {
                let sp = view_pos(vec2f(ft) + 0.5, sd, size);
                let w = max(1.0 - abs(dot(sp - p, n)) / tol, 0.0);
                sum += textureLoad(ao_img, t, 0).x * w;
                wsum += w;
            }
        }
    }
    if wsum > 0.0 {
        return vec4f(sum / wsum, 0.0, 0.0, 1.0);
    }
    return vec4f(mid, 0.0, 0.0, 1.0);
}

// the occlusion at the full image's pixel q: its own, or at half resolution the four nearest values weighted bilinearly and
// by their depth's likeness to the pixel's
fn ao_at(q: vec2i) -> f32 {
    if hdr.ao2.w == 0.0 {
        return textureLoad(ao_img, q, 0).x;
    }
    let dim = vec2i(textureDimensions(ao_img));
    let full = vec2i(textureDimensions(depth));
    let size = vec2f(full);
    let d = textureLoad(depth, q, 0);
    let h = (vec2f(q) + 0.5) * 0.5 - 0.5;
    let i0 = vec2i(floor(h));
    let f = h - floor(h);
    var z = 0.0;
    if world_depth(d) {
        z = view_pos(vec2f(q) + 0.5, d, size).z;
    }
    var sum = 0.0;
    var wsum = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2i(k & 1, k >> 1u);
        let t = clamp(i0 + o, vec2i(0), dim - 1);
        let bw = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        let sd = textureLoad(depth, t * 2, 0);
        var like = 1.0;
        if world_depth(d) && world_depth(sd) {
            let sz = view_pos(vec2f(t * 2) + 0.5, sd, size).z;
            like = max(1.0 - abs(sz - z) / (0.05 * abs(z) + 1e-4), 1e-3);
        } else if world_depth(d) != world_depth(sd) {
            like = 1e-3;
        }
        let w = bw * like;
        sum += textureLoad(ao_img, t, 0).x * w;
        wsum += w;
    }
    return sum / max(wsum, 1e-12);
}

// the scene's light: the direct light and the ambient light times the occlusion (1 - strength (1 - ao), not below 0)
@fragment
fn fs_compose(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = vec2i(at.xy);
    let a = max(1.0 - hdr.ao.z * (1.0 - ao_at(q)), 0.0);
    let c = textureLoad(direct_img, q, 0).xyz + textureLoad(ambient_img, q, 0).xyz * a;
    return vec4f(c, 1.0);
}

// ---------------------------------------------------------------- bloom

// the bright part of a colour: its share above the threshold, a soft knee below it (none below threshold - knee)
fn bright(x: vec3f) -> vec3f {
    let l = dot(x, LUMA);
    let t = hdr.bloom.x;
    let k = hdr.bloom.y;
    var soft = clamp(l - t + k, 0.0, 2.0 * k);
    soft = soft * soft / (4.0 * k + 1e-5);
    let part = max(soft, l - t);
    if !(part > 0.0) {
        return vec3f(0.0);
    }
    return x * (part / max(l, 1e-6));
}

// the exposure of this frame (1 without the automatic one)
fn exposure() -> f32 {
    if hdr.fin.z != 0.0 {
        return expo_r.e;
    }
    return 1.0;
}

// level 1: the bright part of 2 x 2 pixels of the image (times the exposure), averaged
@fragment
fn fs_down0(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = vec2i(at.xy) * 2;
    let top = vec2i(textureDimensions(src)) - 1;
    let e = exposure();
    var sum = vec3f(0.0);
    for (var k = 0; k < 4; k++) {
        let t = min(q + vec2i(k & 1, k >> 1u), top);
        sum += bright(textureLoad(src, t, 0).xyz * e);
    }
    return vec4f(sum * 0.25, 1.0);
}

fn tap(uv: vec2f) -> vec3f {
    return textureSampleLevel(src, smp, uv, 0.0).xyz;
}

// the next level: 13 bilinear taps of the finer one
@fragment
fn fs_down(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let uv = at.xy / vec2f(textureDimensions(src)) * 2.0;
    let t = 1.0 / vec2f(textureDimensions(src));
    let e = tap(uv);
    let a = tap(uv + t * vec2f(-2.0, -2.0)) + tap(uv + t * vec2f(2.0, -2.0)) + tap(uv + t * vec2f(-2.0, 2.0)) + tap(uv + t * vec2f(2.0, 2.0));
    let b = tap(uv + t * vec2f(0.0, -2.0)) + tap(uv + t * vec2f(-2.0, 0.0)) + tap(uv + t * vec2f(2.0, 0.0)) + tap(uv + t * vec2f(0.0, 2.0));
    let m = tap(uv + t * vec2f(-1.0, -1.0)) + tap(uv + t * vec2f(1.0, -1.0)) + tap(uv + t * vec2f(-1.0, 1.0)) + tap(uv + t * vec2f(1.0, 1.0));
    return vec4f(e * 0.125 + a * 0.03125 + b * 0.0625 + m * 0.125, 1.0);
}

// a level going up: (1 - radius) of its own, radius of a 3 x 3 tent over the coarser one (src2)
@fragment
fn fs_up(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let own = textureLoad(src, vec2i(at.xy), 0).xyz;
    let uv = at.xy / vec2f(textureDimensions(src));
    let t = 1.0 / vec2f(textureDimensions(src2));
    let c = textureSampleLevel(src2, smp, uv, 0.0).xyz * 4.0
        + (textureSampleLevel(src2, smp, uv + vec2f(-t.x, 0.0), 0.0).xyz + textureSampleLevel(src2, smp, uv + vec2f(t.x, 0.0), 0.0).xyz
           + textureSampleLevel(src2, smp, uv + vec2f(0.0, -t.y), 0.0).xyz + textureSampleLevel(src2, smp, uv + vec2f(0.0, t.y), 0.0).xyz) * 2.0
        + textureSampleLevel(src2, smp, uv - t, 0.0).xyz + textureSampleLevel(src2, smp, uv + t, 0.0).xyz
        + textureSampleLevel(src2, smp, uv + vec2f(-t.x, t.y), 0.0).xyz + textureSampleLevel(src2, smp, uv + vec2f(t.x, -t.y), 0.0).xyz;
    let r = hdr.bloom.w;
    return vec4f(own * (1.0 - r) + c * (r / 16.0), 1.0);
}

// ---------------------------------------------------------------- the automatic exposure

var<workgroup> wbins: array<atomic<u32>, 128>;

// a luminance's bin: 8 an octave from 2^-10 up to 2^6 (the exponent and the mantissa's top three bits); 0 and below in the
// first, beyond in the last
fn lum_bin(l: f32) -> u32 {
    if !(l > 0.0) {
        return 0u;
    }
    let b = bitcast<u32>(l);
    let i = (i32(b >> 23u) - 117) * 8 + i32((b >> 20u) & 7u);
    return u32(clamp(i, 0, 127));
}

@compute @workgroup_size(16, 16)
fn cs_histogram(@builtin(global_invocation_id) gid: vec3u, @builtin(local_invocation_index) li: u32) {
    if li < 128u {
        atomicStore(&wbins[li], 0u);
    }
    workgroupBarrier();
    let dim = textureDimensions(src);
    let p = gid.xy * 2u;
    if p.x < dim.x && p.y < dim.y {
        atomicAdd(&wbins[lum_bin(dot(textureLoad(src, vec2i(p), 0).xyz, LUMA))], 1u);
    }
    workgroupBarrier();
    if li < 128u {
        let n = atomicLoad(&wbins[li]);
        if n > 0u {
            atomicAdd(&expo.bins[li], n);
        }
    }
}

// log2 of the middle of bin i (2^e (1 + (m + 0.5) / 8))
fn bin_log2(i: u32) -> f32 {
    let e = f32(i32(i >> 3u) - 10);
    return e + log2(1.0 + (f32(i & 7u) + 0.5) * 0.125);
}

@compute @workgroup_size(1)
fn cs_exposure() {
    var total = 0.0;
    for (var i = 0u; i < 128u; i++) {
        total += f32(atomicLoad(&expo.bins[i]));
    }
    if total > 0.0 {
        let lo = total * hdr.expo2.y;
        let hi = total * (1.0 - hdr.expo2.z);
        var cum = 0.0;
        var sum = 0.0;
        var wsum = 0.0;
        for (var i = 0u; i < 128u; i++) {
            let c = f32(atomicLoad(&expo.bins[i]));
            let a = max(cum, lo);
            let b = min(cum + c, hi);
            if b > a {
                sum += (b - a) * bin_log2(i);
                wsum += b - a;
            }
            cum += c;
        }
        if wsum > 0.0 {
            let mean = sum / wsum;
            let goal = clamp(hdr.expo.x / exp2(mean), hdr.expo.y, hdr.expo.z);
            var e = goal;
            if expo.frames > 0u {
                e = expo.e + (goal - expo.e) * select(hdr.expo2.x, hdr.expo.w, goal > expo.e);
            }
            expo.e = e;
            expo.goal = goal;
            expo.mean = mean;
            expo.frames = expo.frames + 1u;
        }
    }
    for (var i = 0u; i < 128u; i++) {
        atomicStore(&expo.bins[i], 0u);
    }
}

// ---------------------------------------------------------------- the last pass

// (draw.wgsl's) Khronos PBR Neutral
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

// (draw.wgsl's) linear light to sRGB's code values
fn srgb_encode(c: vec3f) -> vec3f {
    let v = clamp(c, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(v, vec3f(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3f(0.0031308));
}

// a + t (b - a): exact where a table of the identity has its points (look.rs Lut::apply does the same)
fn lerp3(a: vec3f, b: vec3f, t: f32) -> vec3f {
    return a + (b - a) * t;
}

// the grading's table of n points a side (r fastest), trilinear, over 0 ..= 1
fn grade(c: vec3f, n: u32) -> vec3f {
    let m = f32(n - 1u);
    let x = clamp(c, vec3f(0.0), vec3f(1.0)) * m;
    let i = min(floor(x), vec3f(m - 1.0));
    let f = x - i;
    let at = u32(i.x) + n * (u32(i.y) + n * u32(i.z));
    let nn = n * n;
    let c00 = lerp3(lut[at].xyz, lut[at + 1u].xyz, f.x);
    let c10 = lerp3(lut[at + n].xyz, lut[at + n + 1u].xyz, f.x);
    let c01 = lerp3(lut[at + nn].xyz, lut[at + nn + 1u].xyz, f.x);
    let c11 = lerp3(lut[at + nn + n].xyz, lut[at + nn + n + 1u].xyz, f.x);
    return lerp3(lerp3(c00, c10, f.y), lerp3(c01, c11, f.y), f.z);
}

@fragment
fn fs_final(@builtin(position) at: vec4f) -> @location(0) vec4f {
    var x = textureLoad(src, vec2i(at.xy), 0).xyz * exposure();
    if hdr.bloom.z > 0.0 {
        let uv = at.xy / vec2f(textureDimensions(src));
        let b = textureSampleLevel(src2, smp, uv, 0.0).xyz;
        x = max(x + (b - bright(x)) * hdr.bloom.z, vec3f(0.0));
    }
    if hdr.fin.x != 0.0 {
        x = neutral(x);
    }
    if hdr.fin.y > 0.0 {
        x = grade(x, u32(hdr.fin.y));
    }
    if ENCODE_SRGB {
        x = srgb_encode(x);
    }
    return vec4f(x, 1.0);
}
