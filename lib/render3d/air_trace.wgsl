// ---------------------------------------------------------------- the clouds' image (GAME2, the region; air_body.rs)
//
// Appended after air_body.wgsl (lib.rs AIR_WGSL).
//
// fs_body_trace: a ray a pixel of an image half as wide and high as the picture (air_body.wgsl body_trace), shifted by a part of a pixel each frame
//   ((2026-12-23) no noise of a pixel's own: turning and flying no mean over time takes it away)
// fs_body_resolve: that image averaged with the frames before, which are read where the clouds were (from how far away they are, the last frame's camera and
//   the wind), not farther from the colours around the pixel than these are from each other.  So the image is calm with any anti-aliasing, or none
// fs_body_moved: where the clouds were in the last frame, for the anti-aliasing over time (temporal.rs); group 2: there the mean of the frame before

@group(2) @binding(0) var body_now_c: texture_2d<f32>;
@group(2) @binding(1) var body_now_w: texture_2d<f32>;

struct BodyImage {
    @location(0) c: vec4f,
    // where the clouds begin and lie in the mean, times their cover; frames in the mean
    @location(1) w: vec4f,
}

// the direction (not normalised) through a place of the clouds' image (its pixels), without the frame's own shift
fn body_ray(p: vec2f) -> vec3f {
    let ndc = vec2f(p.x * air.body_s.z * 2.0 - 1.0, 1.0 - p.y * air.body_s.w * 2.0);
    return air.fwd.xyz + air.right.xyz * ndc.x + air.up.xyz * ndc.y;
}

@fragment
fn fs_body_trace(@builtin(position) at: vec4f) -> BodyImage {
    let d = normalize(body_ray(at.xy + air.body_j.xy));
    let wide = air.fwd.w * (air.body_s.w / air.up.w);
    let o = body_trace(air.eye.xyz, d, dot(d, air.sun.xyz), wide, u32(air.body_l.y));
    // (half floats hold no more than 65504)
    let far = min(vec2f(o.front, o.way), vec2f(BODY_FAR));
    return BodyImage(o.c, vec4f(far * o.c.w, 0.0, 1.0));
}

// the last image between its pixels, read sharply (Catmull and Rom's curve, the corners left out): read evenly each frame it would grow soft
fn body_before(uv: vec2f) -> vec4f {
    let at = uv * air.body_s.xy;
    let mid = floor(at - 0.5) + 0.5;
    let f = at - mid;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = (mid - 1.0) * air.body_s.zw;
    let p12 = (mid + w2 / w12) * air.body_s.zw;
    let p3 = (mid + 2.0) * air.body_s.zw;
    let sum = textureSampleLevel(body_c, air_smp, vec2f(p12.x, p0.y), 0.0) * (w12.x * w0.y) + textureSampleLevel(body_c, air_smp, vec2f(p0.x, p12.y), 0.0) * (w0.x * w12.y)
        + textureSampleLevel(body_c, air_smp, p12, 0.0) * (w12.x * w12.y) + textureSampleLevel(body_c, air_smp, vec2f(p3.x, p12.y), 0.0) * (w3.x * w12.y)
        + textureSampleLevel(body_c, air_smp, vec2f(p12.x, p3.y), 0.0) * (w12.x * w3.y);
    return max(sum / (w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y), vec4f(0.0));
}

// where a cover that is next to nothing counts as lying (m)
const BODY_FAR: f32 = 6.0e4;

@fragment
fn fs_body_resolve(@builtin(position) at: vec4f) -> BodyImage {
    let p = vec2i(at.xy);
    let c = textureLoad(body_now_c, p, 0);
    let w = textureLoad(body_now_w, p, 0);
    if air.body_j.w < 1.0 {
        return BodyImage(c, vec4f(w.xy, 1.0, 1.0));
    }
    // ---- the colours around the pixel, how far away the clouds there begin
    let top = vec2i(air.body_s.xy) - 1;
    var m1 = vec4f(0.0);
    var m2 = vec4f(0.0);
    var lo = c;
    var hi = c;
    var ways = vec2f(0.0);
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let q = clamp(p + vec2i(i, j), vec2i(0), top);
            let x = textureLoad(body_now_c, q, 0);
            m1 += x;
            m2 += x * x;
            lo = min(lo, x);
            hi = max(hi, x);
            ways += textureLoad(body_now_w, q, 0).xy;
        }
    }
    let mean = m1 / 9.0;
    let dev = sqrt(max(m2 / 9.0 - mean * mean, vec4f(0.0)));
    // (their skin is what one sees move, not the mean of the light from within them: that is farther away, and the clouds would trail behind)
    let dist = max(select(3.0e4, ways.x / max(m1.w, 1e-5), m1.w > 1e-4), 1.0);
    // ---- where that was
    let place = air.eye.xyz + normalize(body_ray(at.xy)) * dist - air.body_d.xyz;
    let was = air.body_b * vec4f(place, 1.0);
    if !(was.w > 0.0) {
        return BodyImage(c, vec4f(w.xy, 1.0, 1.0));
    }
    let uv = vec2f(was.x, -was.y) / was.w * 0.5 + 0.5;
    if any(uv <= vec2f(0.0)) || any(uv >= vec2f(1.0)) {
        return BodyImage(c, vec4f(w.xy, 1.0, 1.0));
    }
    let h = body_before(uv);
    let hw = textureSampleLevel(body_w, air_smp, uv, 0.0);
    let wide = 1.75 * dev + 0.004;
    let clipped = clamp(h, max(mean - wide, vec4f(0.0)), mean + wide);
    let off = length((h - clipped) / wide);
    // (what wanders over the picture is read between its pixels each frame, and many frames of that are a blur: there the new frame alone, which has no noise)
    let rush = length((uv - at.xy * air.body_s.zw) * air.body_s.xy);
    var n = min(hw.z + 1.0, mix(air.body_j.w, 1.0, clamp(3.0 * rush, 0.0, 1.0)));
    n = mix(n, min(n, 4.0), clamp(0.5 * off, 0.0, 1.0));
    let k = 1.0 / max(n, 1.0);
    // (a little of the pixels around it: the edges of a single frame are rough)
    let calm = mix(c, mean, 0.25);
    // (how far away they are goes with their cover, whatever is done to that: a pixel beside a cloud that takes a little of its colour, and none of its
    // distance, would show it before everything: bright streaks over houses and trees, along the clouds' flat undersides)
    let held = textureSampleLevel(body_c, air_smp, uv, 0.0).w;
    let about = select(vec2f(BODY_FAR), ways / max(m1.w, 1e-5), m1.w > 1e-4);
    let old = select(about, hw.xy / max(held, 1e-5), held > 1e-3) * clipped.w;
    return BodyImage(mix(clipped, calm, k), vec4f(mix(old, mix(w.xy, ways / 9.0, 0.25), k), n, 1.0));
}

// of four pixels' covers the greatest: x: 1 where it is at least `least`; pick: that pixel's share, over its cover (body_w holds distances times covers)
struct BodyMost {
    x: f32,
    cover: f32,
    pick: vec4f,
}

fn body_most(c: vec4f, least: f32) -> BodyMost {
    let m = max(max(c.x, c.y), max(c.z, c.w));
    var pick = vec4f(0.0, 0.0, 0.0, 1.0);
    if c.x >= m {
        pick = vec4f(1.0, 0.0, 0.0, 0.0);
    } else if c.y >= m {
        pick = vec4f(0.0, 1.0, 0.0, 0.0);
    } else if c.z >= m {
        pick = vec4f(0.0, 0.0, 1.0, 0.0);
    }
    return BodyMost(step(least, m), m, pick / max(m, 1e-4));
}

@fragment
fn fs_body_moved(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let d = textureLoad(depth, vec2i(at.xy), 0);
    if air.on.z != 0.0 {
        if d > 0.5 {
            discard;
        }
    }
    let sky = d <= 0.0;
    var dist = 1e9;
    let there = air_place(at.xy, 1.0) - air.eye.xyz;
    if !sky {
        dist = length(there) * air.lens.y / (d - air.lens.x);
    }
    let ndc = vec2f(at.x * air.right.w * 2.0 - 1.0, 1.0 - at.y * air.up.w * 2.0) - air.lens.zw;
    // (the four pixels of their image about this one, the most covered of them.  So their thinnest edges too, and what lies beside them: as part of the
    // resting land behind them they would be averaged over many frames, a trail)
    let o = body_most(textureGather(3, body_c, air_smp, vec2f(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5)), 0.03);
    if o.x > 0.5 {
        let uv = vec2f(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let front = dot(textureGather(0, body_w, air_smp, uv), o.pick);
        let way = dot(textureGather(1, body_w, air_smp, uv), o.pick);
        // (not those behind what is seen here)
        if clamp((dist - front) / max(2.0 * (way - front), 60.0), 0.0, 1.0) * o.cover >= 0.03 {
            let was = air.body_b * vec4f(air.eye.xyz + normalize(there) * way - air.body_d.xyz, 1.0);
            if !(was.w > 0.0) {
                discard;
            }
            return vec4f((was.xy / was.w - ndc) * vec2f(0.5, -0.5), 3.0, 1.0);
        }
    }
    // (no cloud here.  Where the last frame had one before what is seen now, that has just been uncovered, and no depth buffer knows of it: z = 2 says so)
    let then = air.body_b * vec4f(air.eye.xyz + normalize(there) * min(dist, 1e6), 1.0);
    if !(then.w > 0.0) {
        discard;
    }
    let uv = vec2f(then.x, -then.y) / then.w * 0.5 + 0.5;
    let l = body_most(textureGather(3, body_now_c, air_smp, uv), 0.03);
    if l.x < 0.5 {
        discard;
    }
    // (those behind it hid nothing)
    if dot(textureGather(0, body_now_w, air_smp, uv), l.pick) > dist {
        discard;
    }
    return vec4f((then.xy / then.w - ndc) * vec2f(0.5, -0.5), 2.0, 1.0);
}
