// temporal: (GAME2 wave 5, the calm picture) anti-aliasing over time (temporal.rs; docs/RENDER3D.md "Zeitliche
// Kantenglättung").  Every frame is drawn shifted by a part of a pixel; the frames before are brought to where their points are
// now and averaged with it, so a pixel sees many places of its square: edges, wires, textures and the noise of shadows and
// occlusion settle.  In linear light before the exposure and the tone mapper.
//
// vs_motion, fs_motion: the instances that moved since the last frame (their transform, or their joints) once more, into the
//   motion image: where the point was minus where it is, in uv.  A pixel that shows something else (its depth) is dropped.
//   Everything else of the picture moves with the camera alone and needs no draw: fs_resolve reprojects it from its depth.
// fs_resolve: per pixel
//   - the colour of now from its 3 x 3 pixels, weighted by how far their shifted samples lie from the pixel's middle
//   - the motion of the nearest of the 3 x 3 (a thing's edge takes the thing's motion, not the background's)
//   - the history there (Catmull-Rom, five taps), drawn towards the colours around the pixel when it lies outside them (what it
//     showed is gone: no ghosts), in a range compressed by x / (1 + x) so a glint does not outweigh the rest
//   - the mean of both: alpha counts the frames a pixel has seen (1, 2, ... up to a limit), a fresh pixel takes the new frame
//     whole, then half, a third ...; below 0 when the pixel showed something that moves by itself: where that has gone on, what
//     it uncovered starts anew (the colours of its edge would stay as faint lines)
//   - a wire thinner than a pixel is missed by some frames' samples: the colours around the pixel then say that it is gone.  Where
//     things hardly move on the screen (standing, or moving by themselves no faster than half a pixel a frame) the history is drawn
//     in only when they say so several frames in a row: wires and glazing bars do not shimmer, and a shadow that has gone is gone
//     after a tenth of a second.  What a near mast uncovers as one walks
//     by is drawn in at once: alpha's fraction keeps both, in sixteenths: how often in a row (0 ..= 7), 8 for a place whose
//     thing moved on the screen
// fs_sharpen: what the resampling softens comes back: a sharpening that never leaves the range of the pixel's neighbours (AMD's
//   RCAS, FidelityFX FSR 1, MIT licence, after its formulas), back into the scene's image for the passes after it.

struct Temporal {
    // (x, y, depth, 1) of this frame without its shift to the last frame's clip space without its own
    reproject: mat4x4f,
    // this frame's view_proj (shifted, as the scene was drawn), the last frame's (not shifted), relative to this frame's origin
    now: mat4x4f,
    before: mat4x4f,
    // width, height, 1 / width, 1 / height
    size: vec4f,
    // this frame's shift in NDC; z 1: a viewmodel takes the depths above 0.5 (it goes with the camera); w 1: orthographic
    shift: vec4f,
    // the most frames a pixel counts: standing still, moving by a pixel and more a frame; how far around the mean the
    // history may lie (in standard deviations); the share of the new frame when the history had to be drawn in whole
    limits: vec4f,
    // the sharpening (0 ..= 1), the last frame's light in this frame's exposure, 1: the automatic exposure is on, how fast a
    // sample's weight falls with its distance from the pixel's middle
    gain: vec4f,
    // zz, zw (depth = zz + zw / z; orthographic zz + zw z)
    lens: vec4f,
}

// an instance that moved: its rows now and in the last frame (relative to this frame's origin); info.x 1: its vertices of the
// last frame lie in `vertices_before`, info.y (i32) from its own place to theirs
struct Mover {
    n0: vec4f,
    n1: vec4f,
    n2: vec4f,
    b0: vec4f,
    b1: vec4f,
    b2: vec4f,
    info: vec4u,
}

struct Vertex {
    position_u: vec4f,
    normal_v: vec4f,
}

struct ExpoRead {
    e: f32,
    goal: f32,
    mean: f32,
    frames: u32,
}

struct Push {
    // fs_resolve: 1 when there is a history; vs_motion: the mover
    x: u32,
}

@group(0) @binding(0) var<uniform> t: Temporal;
@group(0) @binding(1) var<storage, read> movers: array<Mover>;
@group(0) @binding(2) var<storage, read> vertices: array<Vertex>;
@group(0) @binding(3) var<storage, read> vertices_before: array<Vertex>;
@group(1) @binding(0) var depth_m: texture_depth_2d;
// the images of fs_resolve and fs_sharpen: the scene's (fs_sharpen: the history just made), the history, the motion, the depth
@group(0) @binding(4) var src: texture_2d<f32>;
@group(0) @binding(5) var old: texture_2d<f32>;
@group(0) @binding(6) var motion: texture_2d<f32>;
@group(0) @binding(7) var depth: texture_depth_2d;
@group(0) @binding(8) var smp: sampler;
// (hdr.wgsl's group 1 of fs_down0 and fs_final: the exposure)
@group(1) @binding(2) var<storage, read> expo: ExpoRead;
var<immediate> pc: Push;

// the motion image's clear: nothing that moved by itself
const STILL: f32 = 64.0;

// ---------------------------------------------------------------- what moved

struct MotionOut {
    @builtin(position) position: vec4f,
    @location(0) before: vec4f,
}

@vertex
fn vs_motion(@builtin(vertex_index) vi: u32) -> MotionOut {
    let m = movers[pc.x];
    let p = vec4f(vertices[vi].position_u.xyz, 1.0);
    var q = p;
    if m.info.x != 0u {
        q = vec4f(vertices_before[u32(i32(vi) + bitcast<i32>(m.info.y))].position_u.xyz, 1.0);
    }
    var out: MotionOut;
    out.position = t.now * vec4f(dot(m.n0, p), dot(m.n1, p), dot(m.n2, p), 1.0);
    out.before = t.before * vec4f(dot(m.b0, q), dot(m.b1, q), dot(m.b2, q), 1.0);
    return out;
}

// the distance along the view of a depth (a viewmodel's takes another lens: only compared with its own)
fn along(d: f32) -> f32 {
    if t.shift.w != 0.0 {
        return (d - t.lens.x) / t.lens.y;
    }
    return t.lens.y / max(d - t.lens.x, 1e-12);
}

@fragment
fn fs_motion(f: MotionOut) -> @location(0) vec4f {
    let seen = textureLoad(depth_m, vec2i(f.position.xy), 0);
    // (a hundredth of the distance: the detail level on the screen is another mesh than this one's)
    let a = along(seen);
    let b = along(f.position.z);
    if abs(a - b) > 0.01 * abs(a) + 0.01 || !(f.before.w > 0.0) {
        discard;
    }
    let was = vec2f(f.before.x, -f.before.y) / f.before.w * 0.5 + 0.5;
    let is = f.position.xy * t.size.zw - vec2f(t.shift.x, -t.shift.y) * 0.5;
    return vec4f(was - is, 0.0, 1.0);
}

// ---------------------------------------------------------------- the history

fn exposure() -> f32 {
    if t.gain.z != 0.0 {
        return max(expo.e, 1e-4);
    }
    return 1.0;
}

fn most(c: vec3f) -> f32 {
    return max(c.x, max(c.y, c.z));
}

// light into 0 ..< 1 (times the exposure e first) and back
fn squeeze(c: vec3f, e: f32) -> vec3f {
    let x = max(c, vec3f(0.0)) * e;
    return x / (1.0 + most(x));
}

fn unsqueeze(c: vec3f, e: f32) -> vec3f {
    let x = clamp(c, vec3f(0.0), vec3f(0.9999));
    return x / ((1.0 - most(x)) * e);
}

fn ycocg(c: vec3f) -> vec3f {
    return vec3f(0.25 * c.x + 0.5 * c.y + 0.25 * c.z, 0.5 * c.x - 0.5 * c.z, -0.25 * c.x + 0.5 * c.y - 0.25 * c.z);
}

fn from_ycocg(c: vec3f) -> vec3f {
    let g = c.x - c.z;
    return vec3f(g + c.y, c.x + c.z, g - c.y);
}

// Catmull-Rom over 4 x 4 texels in five bilinear taps (the corners left out, the weights made to sum to 1); alpha: the count of
// the nearest texel
fn history(uv: vec2f) -> vec4f {
    let pos = uv * t.size.xy;
    let mid = floor(pos - 0.5) + 0.5;
    let f = pos - mid;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = (mid - 1.0) * t.size.zw;
    let p3 = (mid + 2.0) * t.size.zw;
    let p12 = (mid + w2 / w12) * t.size.zw;
    let c = textureSampleLevel(old, smp, p12, 0.0);
    let k = vec4f(w12.x * w0.y, w0.x * w12.y, w3.x * w12.y, w12.x * w3.y);
    let kc = w12.x * w12.y;
    var sum = c.xyz * kc;
    sum += textureSampleLevel(old, smp, vec2f(p12.x, p0.y), 0.0).xyz * k.x;
    sum += textureSampleLevel(old, smp, vec2f(p0.x, p12.y), 0.0).xyz * k.y;
    sum += textureSampleLevel(old, smp, vec2f(p3.x, p12.y), 0.0).xyz * k.z;
    sum += textureSampleLevel(old, smp, vec2f(p12.x, p3.y), 0.0).xyz * k.w;
    let count = textureLoad(old, clamp(vec2i(pos), vec2i(0), vec2i(t.size.xy) - 1), 0).w;
    return vec4f(max(sum / (kc + k.x + k.y + k.z + k.w), vec3f(0.0)), count);
}

@fragment
fn fs_resolve(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = vec2i(at.xy);
    let top = vec2i(t.size.xy) - 1;
    let e = exposure();
    // the samples' shift in pixels (y down): the pixel q holds the scene at its middle minus this
    let shift = vec2f(t.shift.x, -t.shift.y) * 0.5 * t.size.xy;
    // ((GAME2 wave 5) two loops: the colours, then the depths; a bound from the block would keep browsers from unrolling them,
    // nine loads are cheap enough as they are)
    var sum = vec3f(0.0);
    var wsum = 0.0;
    var m1 = vec3f(0.0);
    var m2 = vec3f(0.0);
    var lo = vec3f(1e9);
    var hi = vec3f(-1e9);
    var near = -1.0;
    var at_near = p;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let q = clamp(p + vec2i(i, j), vec2i(0), top);
            let c = ycocg(squeeze(textureLoad(src, q, 0).xyz, e));
            let d = vec2f(f32(i), f32(j)) - shift;
            let w = exp(-t.gain.w * dot(d, d));
            sum += c * w;
            wsum += w;
            m1 += c;
            m2 += c * c;
            lo = min(lo, c);
            hi = max(hi, c);
            let z = textureLoad(depth, q, 0);
            if z > near {
                near = z;
                at_near = q;
            }
        }
    }
    let now = sum / wsum;
    // where the nearest of them was
    var move_by = textureLoad(motion, at_near, 0).xy;
    let moves = move_by.x < 0.5 * STILL;
    let mark = select(1.0, -1.0, moves);
    if pc.x == 0u {
        return vec4f(unsqueeze(from_ycocg(now), e), mark);
    }
    if !moves {
        move_by = vec2f(0.0);
        if !(t.shift.z != 0.0 && near > 0.5) {
            let uv = (vec2f(at_near) + 0.5) * t.size.zw - vec2f(t.shift.x, -t.shift.y) * 0.5;
            let was = t.reproject * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, near, 1.0);
            // (behind the last frame's eye: nowhere)
            move_by = vec2f(STILL);
            if was.w > 0.0 {
                move_by = vec2f(was.x, -was.y) / was.w * 0.5 + 0.5 - uv;
            }
        }
    }
    let uv = at.xy * t.size.zw + move_by;
    if !(all(uv > vec2f(0.0)) && all(uv < vec2f(1.0))) {
        return vec4f(unsqueeze(from_ycocg(now), e), mark);
    }
    let h = history(uv);
    var was = ycocg(squeeze(h.xyz * t.gain.y, e));
    // the colours around the pixel: a box around their mean, not beyond the least and the greatest
    let mean = m1 / 9.0;
    let dev = sqrt(max(m2 / 9.0 - mean * mean, vec3f(0.0))) * t.limits.z;
    let blo = max(mean - dev, lo);
    let bhi = min(mean + dev, hi);
    let mid = 0.5 * (blo + bhi);
    let half = 0.5 * (bhi - blo) + vec3f(0.0005);
    let off = was - mid;
    let far = most(abs(off / half));
    let pixels = length(move_by * t.size.xy);
    let seen = floor(abs(h.w));
    let kept = floor((abs(h.w) - seen) * 16.0 + 0.5);
    // ((GAME2 fix round after engine wave 1) by its motion on the screen, whether it moves by itself or with the camera: a tram ridden on,
    // one coming slowly into its stop, a figure standing, hardly move on the screen; drawn in at once, their thin parts flickered and
    // the noise of their shadows and occlusion stood in them unaveraged)
    let fast = pixels > 0.5;
    var outside = 0.0;
    var drawn = 0.0;
    if far > 1.0 {
        outside = min(select(kept, kept - 8.0, kept >= 8.0) + 1.0, 7.0);
        drawn = 1.0;
        if !fast {
            if kept < 8.0 {
                drawn = mix(outside * outside / 49.0, 1.0, clamp(4.0 * pixels - 1.0, 0.0, 1.0));
            }
        }
        was = mix(was, mid + off / far, drawn);
    }
    // how many frames the mean holds: fewer while the pixel moves (each resampling softens it), fewer when the history lay
    // far outside
    let limit = mix(t.limits.x, t.limits.y, clamp(pixels, 0.0, 1.0));
    var n = min(seen + 1.0, limit);
    n = mix(n, min(n, t.limits.w), clamp((far - 1.0) * 0.25, 0.0, 1.0) * drawn);
    if moves != (h.w < 0.0) {
        // (uncovered, or covered just now; what stops or starts moving looks as before and keeps half)
        n = select(min(n, 2.0), 1.0, far > 1.0);
    }
    n = max(floor(n), 1.0);
    let c = mix(was, now, 1.0 / n);
    return vec4f(unsqueeze(from_ycocg(c), e), (n + (outside + select(0.0, 8.0, fast)) / 16.0) * mark);
}

// ---------------------------------------------------------------- sharpening

@fragment
fn fs_sharpen(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = vec2i(at.xy);
    let top = vec2i(t.size.xy) - 1;
    let ex = exposure();
    let here = textureLoad(src, p, 0);
    let e = squeeze(here.xyz, ex);
    // (a pixel that has seen few frames is rough enough: the sharpening comes with their number)
    let seen = clamp(abs(here.w) * 0.2, 0.2, 1.0);
    let b = squeeze(textureLoad(src, clamp(p + vec2i(0, -1), vec2i(0), top), 0).xyz, ex);
    let d = squeeze(textureLoad(src, clamp(p + vec2i(-1, 0), vec2i(0), top), 0).xyz, ex);
    let f = squeeze(textureLoad(src, clamp(p + vec2i(1, 0), vec2i(0), top), 0).xyz, ex);
    let h = squeeze(textureLoad(src, clamp(p + vec2i(0, 1), vec2i(0), top), 0).xyz, ex);
    let mn = min(min(b, d), min(f, h));
    let mx = max(max(b, d), max(f, h));
    // the largest lobe that keeps each channel within 0 ..= 1 and its neighbours' range
    let hit_min = min(mn, e) / (4.0 * mx + 1e-5);
    let hit_max = (1.0 - max(mx, e)) / (4.0 * mn - 4.0 - 1e-5);
    let lobes = max(-hit_min, hit_max);
    let lobe = max(-0.1875, min(most(lobes), 0.0)) * t.gain.x * seen;
    let c = (lobe * (b + d + f + h) + e) / (4.0 * lobe + 1.0);
    return vec4f(unsqueeze(c, ex), 1.0);
}
