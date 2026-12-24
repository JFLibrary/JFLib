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
//   - the history there (a cubic a little sharper than Catmull-Rom's, five taps), drawn towards the colours around the pixel when it lies outside them (what it
//     showed is gone: no ghosts), in a range compressed by x / (1 + x) so a glint does not outweigh the rest
//   - the mean of both: alpha counts the frames a pixel has seen (1, 2, ... up to a limit), a fresh pixel takes the new frame
//     whole, then half, a third ...; below 0 when the pixel showed something that moves by itself: where that has gone on, what
//     it uncovered starts anew (the colours of its edge would stay as faint lines)
//   - a wire thinner than a pixel is missed by some frames' samples: the colours around the pixel then say that it is gone.  So the
//     history is drawn in only when they say so several frames in a row: wires and glazing bars do not shimmer, and a shadow that has
//     gone is gone after a tenth of a second.  Drawn in at once is what was uncovered: where something nearer stood in the last frame
//     and went another way since (the second image keeps how far away the nearest around each pixel was; smoke has no depth, the motion
//     image says where it is, and it uncovers what it does not go along with).  (GAME2, 2026-12-22) Before, that was guessed from the motion on the
//     screen, everything that moved by more than half a pixel a frame counted as uncovered: with the view turning, that is the whole
//     picture, and the glazing bars came and went.  alpha's fraction keeps both, in sixteenths: how often in a row (0 ..= 7), 8 for a
//     place uncovered in the last frame
//   - a viewmodel (a weapon before the camera) goes with the eye, with a lens of its own: its instances that move are in the motion image
//     like the world's, `stood` says with a distance below 0 where it was.  What it covers anew and what it uncovers start anew, as soon as it or
//     the world behind it goes another way than the other; its own colours are drawn in at once while it moves (a weapon in automatic fire
//     had what it covered showing through it: it kicks before several frames in a row have said anything)
// fs_sharpen: a pixel that has seen few frames is smoothed along its edges within the one (along_edge).  The others: what the resampling softens comes back: a sharpening that never leaves the range of the pixel's neighbours (AMD's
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
    // zz, zw (depth = zz + zw / z; orthographic zz + zw z); after how many frames in a row outside the colours around the pixel the history is
    // drawn in whole: standing still, moving by a pixel and more a frame
    lens: vec4f,
    // the viewmodel's lens: fx, fy, zz, zw (clip x = fx x, clip y = fy y, depth = zz + zw / z in the camera's space)
    arms: vec4f,
    // xy: fx, fy of the last frame; z: by how many pixels it moved at most since the last frame (large when a part of it came or went)
    arms_before: vec4f,
}

// an instance that moved: its rows now and in the last frame (relative to this frame's origin); info.x 1: its vertices of the
// last frame lie in `vertices_before`, info.y (i32) from its own place to theirs; info.z 1: the viewmodel's, its rows lead into the camera's
// space (x right, y up, z forward)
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
// how far away the nearest of the 3 x 3 pixels around each was in the last frame, along its view (fs_resolve's second target)
@group(0) @binding(9) var stood: texture_2d<f32>;
// (hdr.wgsl's group 1 of fs_down0 and fs_final: the exposure)
@group(1) @binding(2) var<storage, read> expo: ExpoRead;
var<immediate> pc: Push;

// the motion image's clear: nothing that moved by itself.  Its z is 1 where smoke says its motion (smoke.wgsl fs_moved): what stands
// behind shows through it
const STILL: f32 = 64.0;
// the distances kept from frame to frame end here (an R16Float's largest is 65504; the sky is farther)
const FARTHEST: f32 = 60000.0;
// so much nearer (a share of the distance, and metres) than what is seen now stood what covered it
const NEARER: f32 = 0.03;
const NEARER_BY: f32 = 0.02;
// a thing moves by itself when that is more than so many pixels a frame beside the camera's motion.  (A figure that stands breathes, by some
// hundredths of a pixel: at its outline the nearest of the 3 x 3 was the figure in one frame and the ground in the next, as the frame's
// shift had it, and each change threw the pixel's history away)
const BY_ITSELF: f32 = 0.25;
// a pixel that has seen fewer frames than this is smoothed along its edges, one with a single frame wholly, with two by half (along_edge).  (Up to
// three frames the blades of a thicket lost a sixth of their fine detail)
const FEW: f32 = 3.0;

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
    let is = vec3f(dot(m.n0, p), dot(m.n1, p), dot(m.n2, p));
    let was = vec3f(dot(m.b0, q), dot(m.b1, q), dot(m.b2, q));
    if m.info.z != 0u {
        out.position = vec4f(t.arms.xy * is.xy + t.shift.xy * is.z, t.arms.z * is.z + t.arms.w, is.z);
        out.before = vec4f(t.arms_before.xy * was.xy, 0.0, was.z);
        return out;
    }
    out.position = t.now * vec4f(is, 1.0);
    out.before = t.before * vec4f(was, 1.0);
    return out;
}

// the distance along the view of a depth of the world
fn along(d: f32) -> f32 {
    if t.shift.w != 0.0 {
        return (d - t.lens.x) / t.lens.y;
    }
    return t.lens.y / max(d - t.lens.x, 1e-12);
}

// the same of any depth: below 0 a viewmodel's, by its own lens
fn away(d: f32) -> f32 {
    if t.shift.z != 0.0 && d > 0.5 {
        return -t.arms.w / max(d - t.arms.z, 1e-12);
    }
    return along(d);
}

@fragment
fn fs_motion(f: MotionOut) -> @location(0) vec4f {
    let seen = textureLoad(depth_m, vec2i(f.position.xy), 0);
    // (a hundredth of the distance: the detail level on the screen is another mesh than this one's; a viewmodel's parts lie closer together)
    let a = away(seen);
    let b = away(f.position.z);
    if abs(a - b) > 0.01 * abs(a) + select(0.01, 0.001, a < 0.0) || !(f.before.w > 0.0) {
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

// the history is read once a frame, and what each reading takes from the finest detail adds up: a cubic with the slope -0.55 at its
// neighbours (Catmull-Rom's is -0.5) takes less.  Measured against pictures of 16 samples a pixel with the view turning (without the
// bound at the end of `history`, which takes two percent back): 93 % of the ground's fine detail instead of 90, 84 of the windows'
// instead of 81.5, as far from them as before
const SLOPE: f32 = -0.55;

// a cubic over 4 x 4 texels in five bilinear taps (the corners left out, the weights made to sum to 1); alpha: the count of
// the nearest texel
fn history(uv: vec2f) -> vec4f {
    let pos = uv * t.size.xy;
    let mid = floor(pos - 0.5) + 0.5;
    let f = pos - mid;
    let g = 1.0 - f;
    let w0 = SLOPE * f * g * g;
    let w1 = 1.0 + f * f * ((SLOPE + 2.0) * f - (SLOPE + 3.0));
    let w2 = 1.0 + g * g * ((SLOPE + 2.0) * g - (SLOPE + 3.0));
    let w3 = SLOPE * g * f * f;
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
    // (not beyond the four texels around the place: what the cubic overshoots at a hard edge would add up to a dark and a bright line)
    let i = vec2i(mid);
    let top = vec2i(t.size.xy) - 1;
    let q0 = textureLoad(old, clamp(i, vec2i(0), top), 0);
    let q1 = textureLoad(old, clamp(i + vec2i(1, 0), vec2i(0), top), 0);
    let q2 = textureLoad(old, clamp(i + vec2i(0, 1), vec2i(0), top), 0);
    let q3 = textureLoad(old, clamp(i + 1, vec2i(0), top), 0);
    let lo = min(min(q0.xyz, q1.xyz), min(q2.xyz, q3.xyz));
    let hi = max(max(q0.xyz, q1.xyz), max(q2.xyz, q3.xyz));
    let count = select(select(q0.w, q1.w, f.x >= 0.5), select(q2.w, q3.w, f.x >= 0.5), f.y >= 0.5);
    return vec4f(clamp(sum / (kc + k.x + k.y + k.z + k.w), lo, hi), count);
}

struct Resolved {
    @location(0) color: vec4f,
    // how far away the nearest of the 3 x 3 pixels is, along the view, below 0 a viewmodel's: the next frame's `stood`
    @location(1) distance: vec4f,
}

@fragment
fn fs_resolve(@builtin(position) at: vec4f) -> Resolved {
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
    let distance = min(away(near), FARTHEST);
    let arms = distance < 0.0;
    let stands = vec4f(distance, 0.0, 0.0, 1.0);
    // where the nearest of them was
    let own = textureLoad(motion, at_near, 0).xyz;
    var move_by = own.xy;
    let moves = move_by.x < 0.5 * STILL;
    if pc.x == 0u {
        return Resolved(vec4f(unsqueeze(from_ycocg(now), e), select(1.0, -1.0, moves)), stands);
    }
    // how far away it was in the last frame (what moves by itself: as far as now)
    var stand = distance;
    // smoke: where the camera alone would have what stands behind it
    let veil = moves && own.z > 0.5 && own.z < 1.5;
    // ((GAME2, the region) the clouds stand in no depth buffer, air_trace.wgsl fs_body_moved says of them: 2 they have just uncovered this, 3 one is here:
    // no thin thing whose history is waited for)
    let own_mark = textureLoad(motion, p, 0).z;
    let freed = abs(own.z - 2.0) < 0.5 || abs(own_mark - 2.0) < 0.5;
    let cloud = own.z > 2.5 || own_mark > 2.5;
    // where the camera alone would have it
    var behind = vec2f(0.0);
    var before = distance;
    if !arms {
        let uv = (vec2f(at_near) + 0.5) * t.size.zw - vec2f(t.shift.x, -t.shift.y) * 0.5;
        let was = t.reproject * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, near, 1.0);
        // (behind the last frame's eye: nowhere)
        behind = vec2f(STILL);
        if was.w > 0.0 {
            // (was: times 1 / z of now)
            before = min(was.w * distance, FARTHEST);
            behind = vec2f(was.x, -was.y) / was.w * 0.5 + 0.5 - uv;
        }
    }
    if !moves || veil {
        stand = before;
        if !veil {
            move_by = behind;
        }
    }
    let itself = moves && (veil || length((move_by - behind) * t.size.xy) > BY_ITSELF);
    let mark = select(1.0, -1.0, itself);
    let uv = at.xy * t.size.zw + move_by;
    if !(all(uv > vec2f(0.0)) && all(uv < vec2f(1.0))) {
        return Resolved(vec4f(unsqueeze(from_ycocg(now), e), mark), stands);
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
    // what the history shows is what is seen now, unless something nearer stood there, or a pixel beside it (its edge has coloured this one
    // too), and has moved off: then this has just been uncovered.
    // (Something nearer that goes with it is still there: a wire this frame's samples missed.)
    let foot = vec2i(floor(uv * t.size.xy - 0.5));
    var front = 1e9;
    for (var j = 0; j <= 1; j++) {
        for (var i = 0; i <= 1; i++) {
            front = min(front, textureLoad(stood, clamp(foot + vec2i(i, j), vec2i(0), top), 0).x);
        }
    }
    var bare = 0.0;
    var covers = false;
    let nearer = !arms && front < stand * (1.0 - NEARER) - NEARER_BY;
    // a posed figure that hardly moves by itself, where nothing as near stood: it covers what was there.  (Only such a one: a wire the last
    // frame's samples missed looks the same.)  A viewmodel, too, where nothing of it stood
    let farther = select(moves && !itself && front > stand * (1.0 + NEARER) + NEARER_BY, front > 0.0, arms);
    if nearer || farther {
        // where a thing standing so near (so far), seen at this pixel now, was then: how far that is from where this was, in pixels
        let here = at.xy * t.size.zw - vec2f(t.shift.x, -t.shift.y) * 0.5;
        let z = select(t.lens.x + t.lens.y / front, t.lens.x + t.lens.y * front, t.shift.w != 0.0);
        let then = t.reproject * vec4f(here.x * 2.0 - 1.0, 1.0 - here.y * 2.0, z, 1.0);
        // (a viewmodel that stood there: it goes with the eye)
        let went = select(vec2f(then.x, -then.y) / max(then.w, 1e-6) * 0.5 + 0.5 - here, vec2f(0.0), front < 0.0);
        let gone = length((went - move_by) * t.size.xy);
        let parted = clamp(4.0 * select(gone, max(gone, t.arms_before.z), arms || front < 0.0) - 1.0, 0.0, 1.0);
        bare = select(0.0, parted, nearer);
        // (a viewmodel's edge that this frame's shift brought beside the pixel does not cover it)
        covers = farther && parted > 0.5 && (!arms || textureLoad(depth, p, 0) > 0.5);
    }
    if veil {
        // (the history goes with the smoke, what shows through it does not)
        bare = max(bare, clamp(4.0 * length((behind - move_by) * t.size.xy) - 1.0, 0.0, 1.0));
    }
    if freed {
        bare = 1.0;
    }
    var outside = 0.0;
    var drawn = 0.0;
    if far > 1.0 {
        outside = min(select(kept, kept - 8.0, kept >= 8.0) + 1.0, 7.0);
        let row = mix(t.lens.z, t.lens.w, clamp(pixels, 0.0, 1.0));
        // (a viewmodel that moves is no wire: at once)
        drawn = select(mix(min(outside * outside / (row * row), 1.0), 1.0, max(bare, select(0.0, clamp(pixels, 0.0, 1.0), arms))), 1.0, kept >= 8.0 || cloud);
        was = mix(was, mid + off / far, drawn);
    }
    // how many frames the mean holds: fewer while the pixel moves (each resampling softens it), fewer when the history lay
    // far outside
    // ((2026-12-23) beside a thing that is nearer the pixel shows what is behind it, but its history is where the thing was: the eye goes by, what
    // is behind goes another way over the picture, and that history is of another place.  With the view only turning both go the same way)
    var own_way = textureLoad(motion, p, 0).xy;
    if own_way.x > 0.5 * STILL {
        own_way = vec2f(0.0);
        let z = textureLoad(depth, p, 0);
        if away(z) > 0.0 {
            let here = (vec2f(p) + 0.5) * t.size.zw - vec2f(t.shift.x, -t.shift.y) * 0.5;
            let then = t.reproject * vec4f(here.x * 2.0 - 1.0, 1.0 - here.y * 2.0, z, 1.0);
            own_way = vec2f(then.x, -then.y) / max(then.w, 1e-6) * 0.5 + 0.5 - here;
        }
    }
    let beside = clamp(2.0 * length((own_way - move_by) * t.size.xy) - 0.5, 0.0, 1.0);
    let most_frames = mix(t.limits.x, t.limits.y, clamp(pixels, 0.0, 1.0));
    let limit = mix(most_frames, min(most_frames, 2.0), beside);
    var n = min(seen + 1.0, limit);
    n = mix(n, min(n, t.limits.w), clamp((far - 1.0) * 0.25, 0.0, 1.0) * drawn);
    if itself != (h.w < 0.0) || bare > 0.5 || covers {
        // (uncovered, or covered just now; what stops or starts moving looks as before and keeps half.  Behind what stands still, too: drawn
        // into the colours around it the colour of what stood there would still count for all its frames)
        n = select(min(n, 2.0), 1.0, far > 1.0);
    }
    n = max(floor(n), 1.0);
    let c = mix(was, now, 1.0 / n);
    return Resolved(vec4f(unsqueeze(from_ycocg(c), e), (n + (outside + select(0.0, 8.0, bare > 0.5)) / 16.0) * mark), stands);
}

// ---------------------------------------------------------------- a single frame's edges

// how bright a place of the picture is to the eye (0 ..= 1)
fn bright(c: vec3f, ex: f32) -> f32 {
    return sqrt(dot(squeeze(c, ex), vec3f(0.299, 0.587, 0.114)));
}

fn bright_at(p: vec2i, top: vec2i, ex: f32) -> f32 {
    return bright(textureLoad(src, clamp(p, vec2i(0), top), 0).xyz, ex);
}

fn bright_between(uv: vec2f, ex: f32) -> f32 {
    return bright(textureSampleLevel(src, smp, uv, 0.0).xyz, ex);
}

// (2026-12-23) a pixel that has seen one or two frames shows one or two places of its square: what a fast turn of the view uncovers, the outlines of
// all that goes another way than what is behind it, everything after a cut.  That is a picture without anti-aliasing, and with few frames a second it
// is most of the picture.  So these pixels are smoothed along their edges within the one frame, as FXAA 3.11 does (Timothy Lottes, NVIDIA; post.wgsl
// fs_fxaa, four steps along an edge): the place of the picture to read instead of the pixel's middle
fn along_edge(at: vec2f, ex: f32) -> vec2f {
    let p = vec2i(at);
    let top = vec2i(t.size.xy) - 1;
    let pos = at * t.size.zw;
    let m = bright_at(p, top, ex);
    let n = bright_at(p + vec2i(0, -1), top, ex);
    let s = bright_at(p + vec2i(0, 1), top, ex);
    let w = bright_at(p + vec2i(-1, 0), top, ex);
    let e = bright_at(p + vec2i(1, 0), top, ex);
    let most_of = max(max(max(n, s), max(w, e)), m);
    let range = most_of - min(min(min(n, s), min(w, e)), m);
    if range < max(0.05, 0.125 * most_of) {
        return pos;
    }
    let nw = bright_at(p + vec2i(-1, -1), top, ex);
    let ne = bright_at(p + vec2i(1, -1), top, ex);
    let sw = bright_at(p + vec2i(-1, 1), top, ex);
    let se = bright_at(p + vec2i(1, 1), top, ex);
    let flat = abs(nw + sw - 2.0 * w) + 2.0 * abs(n + s - 2.0 * m) + abs(ne + se - 2.0 * e);
    let steep = abs(nw + ne - 2.0 * n) + 2.0 * abs(w + e - 2.0 * m) + abs(sw + se - 2.0 * s);
    let horz = flat >= steep;
    // across the edge: its two sides, the steeper one is where it lies
    let a = select(w, n, horz);
    let b = select(e, s, horz);
    let first = abs(a - m) >= abs(b - m);
    let across = select(vec2f(t.size.z, 0.0), vec2f(0.0, t.size.w), horz) * select(1.0, -1.0, first);
    let step = select(vec2f(0.0, t.size.w), vec2f(t.size.z, 0.0), horz);
    let half = 0.5 * (select(b, a, first) + m);
    let limit = 0.25 * max(abs(a - m), abs(b - m));
    let on = pos + 0.5 * across;
    // along it to both ends
    var way = array<f32, 5>(1.0, 2.5, 4.5, 8.5, 14.0);
    var back = way[4];
    var fore = way[4];
    var end_back = 0.0;
    var end_fore = 0.0;
    var done_back = false;
    var done_fore = false;
    for (var i = 0; i < 5; i++) {
        if !done_back {
            end_back = bright_between(on - step * way[i], ex) - half;
            if abs(end_back) >= limit {
                done_back = true;
                back = way[i];
            }
        }
        if !done_fore {
            end_fore = bright_between(on + step * way[i], ex) - half;
            if abs(end_fore) >= limit {
                done_fore = true;
                fore = way[i];
            }
        }
        if done_back && done_fore {
            break;
        }
    }
    let end = select(end_fore, end_back, back < fore);
    let good = (end < 0.0) != (m - half < 0.0);
    let edge = select(0.0, 0.5 - min(back, fore) / (back + fore), good);
    // (a dot, thinner than an edge: by how far it stands out from what is around it)
    let around = (2.0 * (n + s + w + e) + nw + ne + sw + se) / 12.0;
    let out = clamp(abs(around - m) / range, 0.0, 1.0);
    let dot_of = (3.0 - 2.0 * out) * out * out;
    return pos + across * max(edge, 0.6 * dot_of * dot_of);
}

// ---------------------------------------------------------------- sharpening

@fragment
fn fs_sharpen(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = vec2i(at.xy);
    let top = vec2i(t.size.xy) - 1;
    let ex = exposure();
    let here = textureLoad(src, p, 0);
    let e = squeeze(here.xyz, ex);
    // (a pixel that has seen few frames is rough enough, sharpened it flickers: the sharpening comes with their number)
    let frames = floor(abs(here.w));
    let few = clamp((FEW - frames) / (FEW - 1.0), 0.0, 1.0);
    if few > 0.0 {
        let c = textureSampleLevel(src, smp, along_edge(at.xy, ex), 0.0).xyz;
        return vec4f(mix(here.xyz, c, few), 1.0);
    }
    let seen = clamp((frames - 1.0) / 7.5, 0.0, 1.0);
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
