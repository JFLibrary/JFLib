// smoke: (engine wave 1) puffs of smoke, dust, steam and fire, lit by the scene (smoke.rs; docs/RENDER3D.md "Rauch, Staub, Feuer").
// Particles as particles.wgsl's, born on the CPU and moved here in closed form at their age, with more to them: pictures over their life
// (smoke_sheet.wgsl), wind, a swirl, the ground, the sun with its shadow, the sky, the lights near by.
//
//   cs_smoke       every record: where it is, how large, how it is turned, the light that falls on it from six sides; what can be seen goes
//                  into the frame's list (sorted by sort.wgsl) and into `ready`; the part of the picture that the large ones cover is summed;
//                  (L2) the first one listed gives the sort and the passes over the picture their work (`after`: none without a puff in view)
//   fs_distance    the distances of the picture at the layer's size (half), by turns the nearest and the farthest of four pixels
//   vs_puff, fs_puff   the puffs, back to front, into the layer (premultiplied light, opacity) and what goes with it: their motion on the
//                  screen and their distance, weighted by their opacity.  No depth attachment: the shader compares the distances and lets a
//                  puff fade where it meets a surface or the eye, by how much of its ball lies before it
//   fs_over        the layer over the scene's image: per pixel the four texels around it, those of its own distance before the others
//   fs_moved       (anti-aliasing over time) the puffs' motion into the motion image: temporal.wgsl takes the history from there
//   vs_spark, fs_spark   streaks (sparks, splinters, tracers) at the picture's full size, behind the smoke that lies before them
//
// The layer holds linear light times the exposure.

// encode to sRGB (a target of 8 bits without sRGB hardware; fs_over, fs_spark)
@id(0) override ENCODE_SRGB: bool = false;

struct Smoke {
    // the scene's view_proj as it was drawn (shifted by a part of a pixel), without the shift, the last frame's without
    drawn_with: mat4x4f,
    plain: mat4x4f,
    before: mat4x4f,
    // the eye (w 1: the scene has air), forward (w: the near plane), right, up, relative to the origin; right.w, up.w: the shift (NDC)
    eye: vec4f,
    fwd: vec4f,
    right: vec4f,
    up: vec4f,
    // zz, zw (depth = zz + zw / z; orthographic zz + zw z); z 1: orthographic; w 1: depths above 0.5 are the viewmodel's
    lens: vec4f,
    // the picture's width and height, the layer's
    size: vec4f,
    // the sky light (w 1: there is one; look.wgsl's), else the ambient radiance in sky
    sky: vec4f,
    ground: vec4f,
    glow: vec4f,
    sun_h: vec4f,
    // the clock (microseconds), the records, the microseconds since the last frame, pictures a sheet
    time: vec4u,
    // how often the large puffs may cover the picture, texels a side of a picture, a puff's half height in the picture per (its radius
    // over its distance), the layer's pixels per picture height / 2
    limits: vec4f,
    // per Sheet (smoke_sheet.rs) the layer of its first picture in x
    first: array<vec4u, 8>,
    // from the scene's origin to the one the records were made with (the origin follows the camera, what lives stays where it is)
    moved: vec4f,
    // (2026-12-22) what stirs the smoke: how many now, how many in the last frame; those of now, those of then
    stirs_n: vec4u,
    stirs: array<Stir, 48>,
}

// smoke.rs Stir: its foot (relative to the origin), the hole's radius squared; one over its height, how far it turns and lifts; how far it takes
// along (x, z)
struct Stir {
    at: vec4f,
    how: vec4f,
    along: vec4f,
}

// draw.wgsl's
struct Cascade {
    u: vec4f,
    v: vec4f,
    d: vec4f,
    info: vec4f,
}

struct Lights {
    sun_dir: vec4f,
    sun_color: vec4f,
    ambient: vec4f,
    shadow: vec4f,
    cascades: array<Cascade, 4>,
    env: vec4f,
    sh: array<vec4f, 9>,
}

struct Punctual {
    pos_range: vec4f,
    color_kind: vec4f,
    dir: vec4f,
    cone: vec4f,
}

// a puff as its emitter made it (smoke.rs spawn): 32 words, pairs of halves where not said otherwise
struct Puff {
    pos: vec3f,
    birth: u32,
    vel: vec3f,
    life: f32,
    size: u32,
    // the colour (how much light it throws back; a streak's: its light) and opacity at birth and at death
    c0rg: u32,
    c0ba: u32,
    c1rg: u32,
    c1ba: u32,
    // gravity, drag
    motion: u32,
    // FLAG_* in the low 16 bits, a streak's length per speed (a half) in the high ones
    flags: u32,
    // which of its kind's sheets (low 8 bits), its Sheet (8 bits), its turn among the others (16 bits: the last to go when there are too many)
    sheet: u32,
    // the light of its hottest places at birth and at death, how much of the heat is gone then
    g0rg: u32,
    g0bc: u32,
    g1rg: u32,
    g1bc: u32,
    // the wind it goes with along x and z
    wind: u32,
    // how its size grows (an exponent of the life), how thin it wears at the end
    grow_thin: u32,
    fade: u32,
    // its turn at birth, its turning (radians, a second)
    turn: u32,
    // the swirl: how far (m), how fast (radians a second)
    swirl: u32,
    // the ground under it: its height below the origin's (f32), its slopes along x and z
    floor: f32,
    slope: u32,
    // where it lies in its cloud (a direction, octahedral snorm16 x 2), how much the cloud shades it, how much more wind there is a metre higher
    side: u32,
    shade_rise: u32,
    // how much more light comes through it towards the sun, how restless the wind is
    through: u32,
    // where it begins in the swirl's waves (radians, three halves); what the gusts' clock is ahead there (16 bits, of 2^32 microseconds)
    q_xy: u32,
    q_z: u32,
}

const ADDITIVE: u32 = 1u;
const STREAK: u32 = 2u;
const UPRIGHT: u32 = 8u;
const MIRROR: u32 = 16u;
const FLOOR: u32 = 32u;
const STEADY: u32 = 64u;

// a puff of this frame
struct Ready {
    // where (relative to the origin), its radius
    pos: vec4f,
    // its right and up in the world (unit; mirrored, turned), its opacity, how much of its thin places is worn away
    ax: vec4f,
    ay: vec4f,
    // the sun's light on it without the shadow; the shadow at its four corners (bytes)
    sun: vec4f,
    // towards the sun in its own frame (right, up, towards the eye), the textures' level
    to_sun: vec4f,
    // the light of its hottest places, how much heat is gone
    glow: vec4f,
    // its motion on the screen since the last frame (uv, where it was minus where it is), its picture (layer and share of the next), what
    // it is worth when there are too many
    move_by: vec4f,
    // the light of the sky and the lights near by from its right, above and behind, from its left, below and before: rgb in halves (the
    // first one's fourth: how much of the light it throws back; the third one's: how far the eye is inside it)
    from_a: vec4u,
    from_b: vec4u,
    from_c: vec4u,
}

struct List {
    vertex_count: u32,
    count: atomic<u32>,
    first_vertex: u32,
    first_instance: u32,
    items: array<vec4u>,
}

struct ListRead {
    vertex_count: u32,
    count: u32,
    first_vertex: u32,
    first_instance: u32,
    items: array<vec4u>,
}

@group(0) @binding(0) var<uniform> smoke: Smoke;
@group(0) @binding(1) var<storage, read> puffs: array<Puff>;
@group(0) @binding(2) var<storage, read_write> list: List;
@group(0) @binding(3) var<storage, read_write> ready_out: array<Ready>;
@group(0) @binding(4) var<uniform> lights: Lights;
@group(0) @binding(5) var<storage, read> punctual: array<Punctual>;
// the picture's part that the large puffs cover, in 1024ths
@group(0) @binding(6) var<storage, read_write> meter: array<atomic<u32>, 4>;
@group(0) @binding(7) var shadow_map: texture_depth_2d_array;
@group(0) @binding(8) var shadow_cmp: sampler_comparison;
// (the draws' own)
@group(0) @binding(9) var<storage, read> drawn: ListRead;
@group(0) @binding(10) var<storage, read> ready: array<Ready>;
@group(0) @binding(11) var<storage, read> measured: array<u32, 4>;
// the air over the scene (air_over.wgsl, appended: lib.rs SMOKE_WGSL)
@group(0) @binding(12) var<uniform> air: AirBlock;
// (L2) the work after cs_smoke, 0 while the list is empty: a dispatch of the list's sort (its groups, 1, 1) and a draw of the passes
// over the whole picture (3 vertices, 1 instance); the frame's copies put both at 0 before it (smoke.rs SceneSmoke::args)
@group(0) @binding(13) var<storage, read_write> after: array<u32, 8>;

@group(1) @binding(0) var depth: texture_depth_2d;
@group(1) @binding(1) var distances: texture_2d<f32>;
@group(1) @binding(2) var layer: texture_2d<f32>;
@group(1) @binding(3) var with_it: texture_2d<f32>;
@group(1) @binding(4) var sheet_a: texture_2d_array<f32>;
@group(1) @binding(5) var sheet_b: texture_2d_array<f32>;
@group(1) @binding(6) var sheet_m: texture_2d_array<f32>;
@group(1) @binding(7) var smp: sampler;

const PI: f32 = 3.141592653589793;
// farther than anything (what the sky's pixels say)
const FAR: f32 = 60000.0;
// smoke_sheet.wgsl's
const MOTION_MAX: f32 = 0.125;
// the most lights that light a puff
const LIGHTS_MAX: u32 = 24u;

// ---------------------------------------------------------------- motion (smoke.rs place: the same on the CPU)

// the swirl's waves: each across its own direction, so they squeeze nothing together; integer waves, so the phases may wrap at 2 pi
fn swirl(q: vec3f) -> vec3f {
    let a = sin(q.x + 2.0 * q.y);
    let b = sin(q.y + 2.0 * q.z + 1.3);
    let c = sin(2.0 * q.x + q.z + 2.1);
    let d = 0.35 * sin(q.y - q.x + 3.0 * q.z + 4.2);
    let e = 0.35 * sin(3.0 * q.x - q.y + q.z + 0.7);
    return vec3f(b + d, c + d + e, a + e);
}

fn size_at(p: Puff, t: f32) -> f32 {
    let s = unpack2x16float(p.size);
    return mix(s.x, s.y, pow(clamp(t, 0.0, 1.0), unpack2x16float(p.grow_thin).x));
}

// how far the gusts have carried what goes with a wind of 1 m/s until a moment of their clock: along the wind, across it (smoke.rs gusts)
fn gusts(t: u32) -> vec2f {
    let a = vec3f(vec3i(t * vec3u(204u, 380u, 704u))) * (PI / 2147483648.0) + vec3f(0.0, 1.9, 4.1);
    let b = vec3f(vec3i(t * vec3u(253u, 494u, 877u))) * (PI / 2147483648.0) + vec3f(0.7, 3.0, 5.2);
    // (their share of the wind over 2 pi times how often a second)
    return vec2f(dot(sin(a), vec3f(0.670167, 0.269827, 0.097097)), dot(sin(b), vec3f(0.540371, 0.207561, 0.0701496)));
}

// where the things that stir the air drive a place of the scene (smoke.rs Stir::drives); before: those of the last frame
fn stirred(where_at: vec3f, before: bool) -> vec3f {
    var p = where_at;
    let n = select(smoke.stirs_n.x, smoke.stirs_n.y, before);
    let first = select(0u, 24u, before);
    for (var k = 0u; k < n; k++) {
        let s = smoke.stirs[first + k];
        let d = p - s.at.xyz;
        let h = clamp(d.y * s.how.x, 0.0, 1.0);
        let r2 = s.at.w * (1.0 - h * h) * (1.0 - h * h);
        let far2 = d.x * d.x + d.z * d.z + 1e-6;
        let w = r2 / (far2 + r2);
        if w >= 1e-4 {
            let wide = sqrt(1.0 + r2 / far2);
            let si = sin(s.how.y * w);
            let co = cos(s.how.y * w);
            p = vec3f(s.at.x + (d.x * co - d.z * si) * wide + s.along.x * w, p.y + s.how.z * w, s.at.z + (d.x * si + d.z * co) * wide + s.along.y * w);
        }
    }
    return p;
}

// where a puff is at this age (s): gravity and drag towards the wind as in particles.wgsl, more of it higher up, with its gusts; then the swirl,
// what stirs it (before: what did in the last frame), then not below the ground
fn place(p: Puff, age: f32, before: bool) -> vec3f {
    let gd = unpack2x16float(p.motion);
    let wind = unpack2x16float(p.wind);
    let k = gd.y;
    var at = p.pos;
    if k > 1e-4 {
        let e = exp(-k * age);
        let a = vec3f(wind.x, -gd.x / k, wind.y);
        at += a * age + (p.vel - a) * ((1.0 - e) / k);
        let rise = unpack2x16float(p.shade_rise).y;
        let restless = unpack2x16float(p.through).y;
        if rise > 0.0 {
            let u = (1.0 - e) / k;
            let b = (p.vel.y - a.y) / k;
            let higher = rise * (a.y * (0.5 * age * age - age / k + u / k) + b * (age - 2.0 * u + age * e));
            at += vec3f(wind.x, 0.0, wind.y) * max(higher, 0.0);
        }
        if restless > 0.0 {
            let born = p.birth + (p.q_z & 0xffff0000u);
            let by = (gusts(born + u32(i32(age * 1e6))) - gusts(born)) * (restless * (1.0 - e));
            at += vec3f(wind.x * by.x - wind.y * by.y, 0.0, wind.y * by.x + wind.x * by.y);
        }
    } else {
        at += p.vel * age + vec3f(0.0, -0.5 * gd.x * age * age, 0.0);
    }
    let s = unpack2x16float(p.swirl);
    if s.x > 0.0 {
        let q = vec3f(unpack2x16float(p.q_xy), unpack2x16float(p.q_z).x) + vec3f(0.31, 0.5, 0.23) * (s.y * age);
        at += swirl(q) * (s.x * (1.0 - exp(-s.y * max(age, 0.0))));
    }
    if smoke.stirs_n.x + smoke.stirs_n.y != 0u && (p.flags & STEADY) == 0u {
        at = stirred(at + smoke.moved.xyz, before) - smoke.moved.xyz;
    }
    if (p.flags & FLOOR) != 0u {
        let half = 0.5 * size_at(p, age / p.life);
        let sl = unpack2x16float(p.slope);
        let low = p.floor + sl.x * (at.x - p.pos.x) + sl.y * (at.z - p.pos.z) + 0.45 * half;
        let d = at.y - low;
        let soft = 0.25 * half;
        at.y = low + 0.5 * (d + sqrt(d * d + soft * soft));
    }
    return at + smoke.moved.xyz;
}

// ---------------------------------------------------------------- what can be seen of them

fn octahedral(e: vec2f) -> vec3f {
    var n = vec3f(e, 1.0 - abs(e.x) - abs(e.y));
    if n.z < 0.0 {
        n = vec3f((1.0 - abs(n.yx)) * select(vec2f(-1.0), vec2f(1.0), n.xy >= vec2f(0.0)), n.z);
    }
    return normalize(n);
}

// the sky's light over pi on a face that looks along n (look.wgsl sky_irradiance), or the ambient radiance
fn sky_light(n: vec3f) -> vec3f {
    if smoke.sky.w == 0.0 {
        return smoke.sky.xyz;
    }
    let up = 0.5 + 0.5 * n.y;
    let side = 0.5 + 0.5 * dot(n, smoke.sun_h.xyz);
    return smoke.sky.xyz * up + smoke.ground.xyz * (1.0 - up) + smoke.glow.xyz * side;
}

// how much of the sun reaches a point: the first cascade that holds it, one bilinear comparison
fn sun_at(p: vec3f) -> f32 {
    let n = u32(lights.shadow.x);
    let lo = 2.0 / lights.shadow.y;
    for (var k = 0u; k < n; k++) {
        let c = lights.cascades[k];
        let q = vec4f(p, 1.0);
        let s = vec3f(dot(c.u, q), dot(c.v, q), dot(c.d, q));
        if s.x >= lo && s.x <= 1.0 - lo && s.y >= lo && s.y <= 1.0 - lo && s.z >= 0.0 && s.z <= 1.0 {
            return textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy, k, s.z);
        }
    }
    return 1.0;
}

// half the picture's width over tan(half the angle of view across), as limits.z is for its height
fn wide_of() -> f32 {
    return length(vec3f(smoke.plain[0].x, smoke.plain[1].x, smoke.plain[2].x));
}

fn rgb_half(c: vec3f) -> vec2u {
    return vec2u(pack2x16float(min(c.xy, vec2f(6.0e4))), pack2x16float(vec2f(min(c.z, 6.0e4), 0.0)));
}

@compute @workgroup_size(64)
fn cs_smoke(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if i >= smoke.time.y {
        return;
    }
    let p = puffs[i];
    let age = f32(i32(smoke.time.x - p.birth)) * 1e-6;
    // (a place never written has life 0)
    if !(age >= 0.0 && age < p.life) {
        return;
    }
    let t = age / p.life;
    let now = place(p, age, false);
    let half = 0.5 * size_at(p, t);
    let d = now - smoke.eye.xyz;
    let along = dot(d, smoke.fwd.xyz);
    let streak = (p.flags & STREAK) != 0u;
    // ---- opacity and heat now
    let fade = unpack2x16float(p.fade);
    // (without a time to come it is there in the frame it is born in: a tracer or a flash lives for two)
    let come = select(smoothstep(0.0, max(fade.x, 1e-4), t), 1.0, fade.x <= 0.0);
    let here = come * (1.0 - smoothstep(min(fade.y, 0.9999), 1.0, t));
    let c = mix(vec4f(unpack2x16float(p.c0rg), unpack2x16float(p.c0ba)), vec4f(unpack2x16float(p.c1rg), unpack2x16float(p.c1ba)), t);
    let g = mix(vec4f(unpack2x16float(p.g0rg), unpack2x16float(p.g0bc)), vec4f(unpack2x16float(p.g1rg), unpack2x16float(p.g1bc)), t);
    let opacity = clamp(c.w, 0.0, 1.0) * here;
    let hot = g.xyz * here;
    if opacity < 0.003 && max(hot.x, max(hot.y, hot.z)) < 0.003 {
        return;
    }
    // ---- nothing beside or behind the view (a ball of the corners' radius)
    let ortho = smoke.lens.z != 0.0;
    var reach = 1.42 * half;
    let age0 = age - f32(smoke.time.z) * 1e-6;
    let was = place(p, age0, true);
    // (its speed over the last hundredth of a second)
    let dir = (now - place(p, age - 0.01, false)) * 100.0;
    // (Gusts::rise) the wind higher up has carried its top ahead of its foot by so much a metre: it leans and is drawn out
    let shade = unpack2x16float(p.shade_rise);
    var lean = vec2f(0.0);
    if shade.y > 0.0 && !streak && (p.flags & UPRIGHT) == 0u {
        let k = max(unpack2x16float(p.motion).y, 1e-3);
        lean = unpack2x16float(p.wind) * (shade.y * (age - (1.0 - exp(-k * age)) / k));
        lean = lean / max(1.0, length(lean) / 1.2);
        reach = reach * (1.0 + 0.7 * length(lean));
    }
    let stretch = unpack2x16float(p.flags).y;
    if streak {
        reach += 0.5 * length(dir) * stretch;
    }
    if along + reach < smoke.fwd.w && (streak || dot(d, d) > half * half) {
        return;
    }
    let clip = smoke.plain * vec4f(now, 1.0);
    if ortho {
        if any(abs(clip.xy) > vec2f(1.0) + reach * abs(vec2f(length(smoke.plain[0].xyz), 1.0)) * 2.0) {
            return;
        }
    } else {
        // (how far its middle lies outside the view's side planes)
        let f = vec2f(wide_of(), smoke.limits.z);
        if any((abs(clip.xy) - along) / sqrt(f * f + 1.0) > vec2f(reach)) {
            return;
        }
    }
    // ---- the eye inside its ball: no picture of it from outside any more but a veil all over the view, its lumps blurred
    var inside = 0.0;
    var shown = now;
    if !ortho && !streak {
        inside = 1.0 - smoothstep(0.35, 1.0, length(d) / half);
        shown = mix(now, smoke.eye.xyz + smoke.fwd.xyz * (0.6 * half), inside);
    }
    // ---- its frame: facing the eye, turned (a tongue of fire: upright, leaning the way it goes)
    var to_eye = -smoke.fwd.xyz;
    if !ortho {
        to_eye = -normalize(shown - smoke.eye.xyz + smoke.fwd.xyz * 1e-5);
    }
    var ax = normalize(cross(smoke.up.xyz, to_eye));
    var ay = cross(to_eye, ax);
    let turn = unpack2x16float(p.turn);
    if streak {
        // along its way on the screen, longer by its speed
        let across = dir - to_eye * dot(dir, to_eye);
        let len = length(across);
        if len > 1e-6 {
            ay = across / len;
            ax = cross(ay, to_eye);
        }
        ay = ay * (half + 0.5 * len * stretch);
        ax = ax * half;
    } else {
        var w = turn.x + turn.y * age;
        if (p.flags & UPRIGHT) != 0u {
            let up = vec3f(0.0, 1.0, 0.0) * (1.5 + length(dir)) + dir;
            let v = vec2f(dot(up, ax), dot(up, ay));
            w = atan2(-v.x, max(v.y, 0.05 * length(up)));
        }
        let co = cos(w);
        let si = sin(w);
        let x = ax * co + ay * si;
        ay = ay * co - ax * si;
        ax = x;
        if (p.flags & MIRROR) != 0u {
            ax = -ax;
        }
    }
    // ---- the light on it.  The sun: how it looks through its cloud, brighter where it stands before the sun
    let sun = lights.sun_dir.xyz;
    let side = octahedral(unpack2x16snorm(p.side));
    let away = clamp(0.5 - 0.5 * dot(side, sun), 0.0, 1.0);
    let before_sun = max(-dot(to_eye, sun), 0.0);
    let phase = 1.0 + unpack2x16float(p.through).x * before_sun * before_sun * before_sun * before_sun;
    let sunlight = lights.sun_color.xyz * (phase * (1.0 - 0.85 * shade.x * away) / PI);
    let sky_share = 1.0 - 0.5 * shade.x * clamp(0.5 - 0.5 * side.y, 0.0, 1.0);
    var r: Ready;
    r.pos = vec4f(shown, half);
    if streak {
        // a streak glows or is a lit splinter: one colour
        var light = c.xyz;
        if (p.flags & ADDITIVE) == 0u {
            light = c.xyz * (lights.sun_color.xyz * (0.5 * sun_at(now) / PI) + sky_light(vec3f(0.0, 1.0, 0.0)) * 0.6);
        }
        r.ax = vec4f(ax, select(opacity, here, (p.flags & ADDITIVE) != 0u));
        r.ay = vec4f(ay, f32(p.flags & ADDITIVE));
        r.sun = vec4f(light, 0.0);
    } else {
        // (the frame's own axes: X, Y, towards the eye)
        let k = sky_share / 6.0 * 1.25;
        var xp = sky_light(ax) * k;
        var yp = sky_light(ay) * k;
        var zp = sky_light(to_eye) * k;
        var xn = sky_light(-ax) * k;
        var yn = sky_light(-ay) * k;
        var zn = sky_light(-to_eye) * k;
        let count = min(u32(lights.shadow.z), LIGHTS_MAX);
        for (var j = 0u; j < count; j++) {
            let q = punctual[j];
            let v = q.pos_range.xyz - now;
            let d2 = dot(v, v);
            let range = q.pos_range.w;
            if range > 0.0 && d2 >= range * range {
                continue;
            }
            // (a ball in the light, not a point: at its middle it stays finite)
            var att = 1.0 / (d2 + half * half + 0.05);
            if range > 0.0 {
                let r2 = d2 / (range * range);
                att = att * (1.0 - r2 * r2);
            }
            // (the cloud between them takes its part)
            att = att * exp(-1.2 * shade.x * sqrt(d2) / (1.0 + half));
            let l = v * inverseSqrt(max(d2, 1e-6));
            if q.color_kind.w != 0.0 {
                let s = clamp(dot(q.dir.xyz, -l) * q.cone.x + q.cone.y, 0.0, 1.0);
                att = att * s * s;
            }
            let e = q.color_kind.xyz * (att / PI);
            let m = vec3f(dot(l, ax), dot(l, ay), dot(l, to_eye));
            let w = m * m;
            if m.x > 0.0 { xp += e * w.x; } else { xn += e * w.x; }
            if m.y > 0.0 { yp += e * w.y; } else { yn += e * w.y; }
            if m.z > 0.0 { zp += e * w.z; } else { zn += e * w.z; }
        }
        // sheet_a: from the right, above, behind; sheet_b: from the left, below, before
        let back = clamp(max(c.x, max(c.y, c.z)), 0.0, 1.0);
        let first_light = rgb_half(xp * c.xyz);
        r.from_a = vec4u(first_light.x, first_light.y | (pack2x16float(vec2f(back, 0.0)) << 16u), rgb_half(yp * c.xyz));
        let behind = rgb_half(zn * c.xyz);
        r.from_b = vec4u(behind.x, behind.y | (pack2x16float(vec2f(inside, 0.0)) << 16u), rgb_half(xn * c.xyz));
        r.from_c = vec4u(rgb_half(yn * c.xyz), rgb_half(zp * c.xyz));
        // the shadow at its corners, each from two places along the view
        let x = ax * (0.55 * half);
        let y = ay * (0.55 * half);
        let z = to_eye * (0.35 * half);
        var seen = vec4f(1.0);
        if lights.shadow.x > 0.0 && any(sunlight > vec3f(0.0)) {
            seen = vec4f(sun_at(now - x - y + z) + sun_at(now - x - y - z), sun_at(now + x - y + z) + sun_at(now + x - y - z),
                         sun_at(now + x + y + z) + sun_at(now + x + y - z), sun_at(now - x + y + z) + sun_at(now - x + y - z)) * 0.5;
        }
        r.sun = vec4f(sunlight * c.xyz, bitcast<f32>(pack4x8unorm(seen)));
        let thin = unpack2x16float(p.grow_thin).y;
        r.ax = vec4f(ax, opacity);
        r.ay = vec4f(ay, thin * t);
        if any(lean != vec2f(0.0)) {
            // (its picture stays before the eye: what goes towards it is not seen)
            let to = vec3f(lean.x, 0.0, lean.y);
            let across = to - to_eye * dot(to, to_eye);
            r.ax = vec4f(ax + across * ax.y, opacity);
            r.ay = vec4f(ay + across * ay.y, thin * t);
        }
        // (a level where a texel is about a pixel of the layer)
        let pixels = 2.0 * half * smoke.limits.w / select(max(along, half), 1.0, ortho);
        r.to_sun = vec4f(dot(sun, ax), dot(sun, ay), dot(sun, to_eye), clamp(log2(smoke.limits.y / max(pixels, 1.0)), 0.0, 5.0) + 3.0 * inside);
        r.glow = vec4f(hot, clamp(g.w, 0.0, 1.0));
        let frames = f32(smoke.time.w);
        let f = clamp(t, 0.0, 0.9999) * (frames - 1.0);
        // ---- how much of the picture it covers: the large ones are counted
        // (the part of its square that lies in the picture: what is close beside the eye is large, but not seen)
        let there = smoke.plain * vec4f(shown, 1.0);
        let off = select(max(there.w, 0.6 * half), 1.0, ortho);
        let mid = there.xy / off;
        let ext = vec2f(wide_of(), smoke.limits.z) * (half / off);
        let part = max(min(mid + ext, vec2f(1.0)) - max(mid - ext, vec2f(-1.0)), vec2f(0.0)) * 0.5;
        let covers = part.x * part.y;
        let large = smoothstep(0.02, 0.15, covers);
        atomicAdd(&meter[0], u32(covers * large * 1024.0 + 0.5));
        let first = smoke.first[(p.sheet >> 8u) & 7u].x + (p.sheet & 0xffu) * smoke.time.w;
        r.move_by = vec4f(0.0, 0.0, f32(first) + f, f32(p.sheet >> 16u) / 65536.0 + 2.0 * floor(large * 255.0));
    }
    // ---- its motion on the screen
    // (that of its middle; with the eye in it or close by, that of what is seen of it, about its radius ahead: a middle just before the eye
    // crosses the whole picture in a frame, and the history of the anti-aliasing would come from anywhere)
    let ahead = smoke.fwd.xyz * select(max(half - along, 0.0), 0.0, ortho || streak);
    let b = smoke.before * vec4f(was + ahead, 1.0);
    let c1 = smoke.plain * vec4f(now + ahead, 1.0);
    if b.w > 0.0 && c1.w > 0.0 {
        let m = (b.xy / b.w - c1.xy / c1.w) * vec2f(0.5, -0.5);
        r.move_by = vec4f(clamp(m, vec2f(-1.0), vec2f(1.0)), r.move_by.zw);
    }
    ready_out[i] = r;
    // the farthest first (particles.wgsl)
    var key = ~bitcast<u32>(dot(d, d));
    if ortho {
        key = ~bitcast<u32>(max(along - smoke.fwd.w, 0.0));
    }
    let n = atomicAdd(&list.count, 1u);
    if n < arrayLength(&list.items) {
        list.items[n] = vec4u(key, i, u32(streak), 0u);
    }
    // (L2) the first one in the list: the passes after this one have work
    if n == 0u {
        after[0] = arrayLength(&list.items) / 512u;
        after[4] = 3u;
    }
}

// ---------------------------------------------------------------- distances

// the distance along the view of a depth; the viewmodel stands before everything
fn along_of(d: f32) -> f32 {
    if smoke.lens.w != 0.0 && d > 0.5 {
        return 0.0;
    }
    if smoke.lens.z != 0.0 {
        return min((d - smoke.lens.x) / smoke.lens.y, FAR);
    }
    let w = d - smoke.lens.x;
    if w <= smoke.lens.y / FAR {
        return FAR;
    }
    return smoke.lens.y / w;
}

// a triangle over the whole target
@vertex
fn vs_whole(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4f {
    return vec4f(f32((vi << 1u) & 2u) * 2.0 - 1.0, 1.0 - f32(vi & 2u) * 2.0, 0.0, 1.0);
}

@fragment
fn fs_distance(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = vec2i(at.xy);
    let top = vec2i(smoke.size.xy) - 1;
    if smoke.size.x == smoke.size.z {
        return vec4f(along_of(textureLoad(depth, q, 0)), 0.0, 0.0, 1.0);
    }
    let a = along_of(textureLoad(depth, min(q * 2, top), 0));
    let b = along_of(textureLoad(depth, min(q * 2 + vec2i(1, 0), top), 0));
    let c = along_of(textureLoad(depth, min(q * 2 + vec2i(0, 1), top), 0));
    let d = along_of(textureLoad(depth, min(q * 2 + vec2i(1, 1), top), 0));
    let near = min(min(a, b), min(c, d));
    let far = max(max(a, b), max(c, d));
    // by turns, so that the four texels around a pixel hold both sides of an edge
    return vec4f(select(near, far, ((q.x + q.y) & 1) != 0), 0.0, 0.0, 1.0);
}

// ---------------------------------------------------------------- the puffs

struct PuffOut {
    @builtin(position) position: vec4f,
    // the corner (-1 ..= 1), the sun's shadow there, the distance along the view
    @location(0) uv: vec4f,
    // where, relative to the origin
    @location(1) world: vec3f,
    // the sun's light on it; how much of the light it throws back
    @location(2) @interpolate(flat) sun: vec4f,
    @location(3) @interpolate(flat) to_sun: vec4f,
    @location(4) @interpolate(flat) glow: vec4f,
    // how dense, what is worn away, the radius, the picture
    @location(5) @interpolate(flat) body: vec4f,
    @location(6) @interpolate(flat) move_by: vec4f,
    @location(7) @interpolate(flat) from_a: vec4u,
    @location(8) @interpolate(flat) from_b: vec4u,
    @location(9) @interpolate(flat) from_c: vec4u,
}

// (too many large ones: they go in their turn, softly, and those that stay grow denser)
fn share(v: f32) -> f32 {
    let large = floor(v * 0.5) / 255.0;
    let turn = v - 2.0 * floor(v * 0.5);
    let covered = f32(measured[0]) / 1024.0;
    if covered <= smoke.limits.x {
        return 1.0;
    }
    let stay = mix(1.0, smoke.limits.x / covered, large);
    return clamp((stay * 1.1 - turn) * 10.0, 0.0, 1.0) * min(1.0 / stay, 3.0);
}

@vertex
fn vs_puff(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> PuffOut {
    var out: PuffOut;
    out.position = vec4f(2.0, 2.0, 2.0, 1.0);
    if ii >= arrayLength(&drawn.items) {
        return out;
    }
    let item = drawn.items[ii];
    if item.z != 0u {
        return out;
    }
    let r = ready[item.y];
    let much = share(r.move_by.w);
    if much <= 0.0 {
        return out;
    }
    // the corners (-1, -1), (1, -1), (1, 1), (-1, -1), (1, 1), (-1, 1)
    let k = vi % 6u;
    let cx = select(-1.0, 1.0, k == 1u || k == 2u || k == 4u);
    let cy = select(-1.0, 1.0, k == 2u || k == 4u || k == 5u);
    let half = r.pos.w;
    let w = r.pos.xyz + r.ax.xyz * (cx * half) + r.ay.xyz * (cy * half);
    // (no near plane: the ball's middle may lie behind it while its front is seen; the fragment shader fades it)
    var q = smoke.drawn_with * vec4f(w, 1.0);
    q.z = 0.5 * q.w;
    out.position = q;
    let seen = unpack4x8unorm(bitcast<u32>(r.sun.w));
    let lit = select(select(seen.x, seen.y, cx > 0.0), select(seen.w, seen.z, cx > 0.0), cy > 0.0);
    out.uv = vec4f(cx, cy, lit, dot(w - smoke.eye.xyz, smoke.fwd.xyz));
    out.world = w;
    out.sun = vec4f(r.sun.xyz, unpack2x16float(r.from_a.y).y);
    out.to_sun = r.to_sun;
    out.glow = r.glow;
    // (its densest place is as opaque as it says; thinner ones by the law of Beer and Lambert, as smoke is)
    // (with the eye inside it is a veil of one density, not a picture with a thin rim: as dense as its middle)
    let thick = 1.0 + 1.5 * unpack2x16float(r.from_b.y).y;
    out.body = vec4f(thick * log(1.0 - min(r.ax.w * much, 0.995)) / log(0.005), r.ay.w, half, r.move_by.z);
    out.move_by = r.move_by;
    out.from_a = r.from_a;
    out.from_b = r.from_b;
    out.from_c = r.from_c;
    return out;
}

// how much of a ball of this radius around the distance z lies between the near plane and the surface at `to`, along a ray that passes its
// middle at rho (0 ..= 1 of the radius)
fn visible(z: f32, radius: f32, rho2: f32, to: f32) -> f32 {
    let half = radius * sqrt(max(1.0 - rho2, 0.04));
    return clamp((min(z + half, to) - max(z - half, smoke.fwd.w)) / (2.0 * half), 0.0, 1.0);
}

struct LayerOut {
    @location(0) light: vec4f,
    @location(1) with_it: vec4f,
}

@fragment
fn fs_puff(f: PuffOut) -> LayerOut {
    var out: LayerOut;
    let rho2 = dot(f.uv.xy, f.uv.xy);
    let scene = textureLoad(distances, vec2i(f.position.xy), 0).x;
    let seen = visible(f.uv.w, f.body.z, rho2, scene);
    if seen <= 0.0 || rho2 >= 1.0 {
        return out;
    }
    // ---- its picture between two of its sheet: each carried along its motion to the moment between them
    let uv = vec2f(0.5 + 0.5 * f.uv.x, 0.5 - 0.5 * f.uv.y);
    let l0 = floor(f.body.w);
    let k = f.body.w - l0;
    let i0 = u32(l0);
    let i1 = i0 + 1u;
    let lod = f.to_sun.w;
    let m0 = (textureSampleLevel(sheet_m, smp, uv, i0, lod).xy * 2.0 - 1.0) * MOTION_MAX;
    let m1 = (textureSampleLevel(sheet_m, smp, uv, i1, lod).xy * 2.0 - 1.0) * MOTION_MAX;
    let u0 = uv - m0 * k;
    let u1 = uv + m1 * (1.0 - k);
    let a = mix(textureSampleLevel(sheet_a, smp, u0, i0, lod), textureSampleLevel(sheet_a, smp, u1, i1, lod), k);
    if a.w <= 0.002 {
        return out;
    }
    let b = mix(textureSampleLevel(sheet_b, smp, u0, i0, lod), textureSampleLevel(sheet_b, smp, u1, i1, lod), k);
    // ---- the light through it from six sides (the sheets hold square roots)
    // (what throws much of it back scatters it many times: its shaded side is not dark)
    let many = 0.55 * f.sun.w * f.sun.w;
    let pos = a.xyz * mix(a.xyz, vec3f(1.0), many);
    let neg = b.xyz * mix(b.xyz, vec3f(1.0), many);
    let s = f.to_sun.xyz;
    let from_sun = select(neg.x, pos.x, s.x > 0.0) * s.x * s.x + select(neg.y, pos.y, s.y > 0.0) * s.y * s.y + select(pos.z, neg.z, s.z > 0.0) * s.z * s.z;
    var light = f.sun.xyz * (from_sun * f.uv.z);
    light += vec3f(unpack2x16float(f.from_a.x), unpack2x16float(f.from_a.y).x) * pos.x;
    light += vec3f(unpack2x16float(f.from_a.z), unpack2x16float(f.from_a.w).x) * pos.y;
    light += vec3f(unpack2x16float(f.from_b.x), unpack2x16float(f.from_b.y).x) * pos.z;
    light += vec3f(unpack2x16float(f.from_b.z), unpack2x16float(f.from_b.w).x) * neg.x;
    light += vec3f(unpack2x16float(f.from_c.x), unpack2x16float(f.from_c.y).x) * neg.y;
    light += vec3f(unpack2x16float(f.from_c.z), unpack2x16float(f.from_c.w).x) * neg.z;
    // ---- worn away from its thin places; heat: less of it glows as it cools, redder
    let there = clamp((a.w - f.body.y) / (1.0 - f.body.y), 0.0, 1.0);
    let hot = clamp((b.w - f.glow.w) / (1.001 - f.glow.w), 0.0, 1.0);
    let fire = f.glow.xyz * vec3f(hot, hot * sqrt(hot), hot * hot * sqrt(hot)) * (there * seen);
    let alpha = 1.0 - pow(1.0 - min(there, 0.995), f.body.x * seen);
    let e = lights.sun_dir.w;
    var color = vec4f((light * alpha + fire) * e, alpha);
    // the air between the eye and the puff (the block may hold another scene's where this one has none)
    if smoke.eye.w != 0.0 {
        color = air_over(color, f.world);
    }
    out.light = color;
    // what goes with it, weighted by what is seen of it
    let w = clamp(max(alpha, 0.25 * max(fire.x, fire.y)), 0.0, 1.0);
    out.with_it = vec4f(f.move_by.xy * w, max(f.uv.w, 0.0) * w, w);
    return out;
}

// ---------------------------------------------------------------- the layer over the picture

// draw.wgsl's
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

fn srgb_encode(c: vec3f) -> vec3f {
    let v = clamp(c, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(v, vec3f(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3f(0.0031308));
}

// premultiplied light for the target: as it is where the passes after it tone map; else tone mapped and encoded here as one surface that
// is as opaque as it is bright (what only glows adds its light)
fn for_target(c: vec4f) -> vec4f {
    if lights.sun_color.w == 0.0 && !ENCODE_SRGB {
        return c;
    }
    let k = clamp(max(c.w, max(c.x, max(c.y, c.z))), 1e-4, 1.0);
    var v = c.xyz / k;
    if lights.sun_color.w != 0.0 {
        v = neutral(v);
    }
    if ENCODE_SRGB {
        v = srgb_encode(v);
    }
    return vec4f(v * k, c.w);
}

@fragment
fn fs_over(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = vec2i(at.xy);
    if smoke.size.x == smoke.size.z {
        let c = textureLoad(layer, p, 0);
        if c.w <= 0.0 && all(c.xyz <= vec3f(0.0)) {
            discard;
        }
        return for_target(c);
    }
    let h = at.xy * 0.5 - 0.5;
    let q = vec2i(floor(h));
    let f = h - floor(h);
    let top = vec2i(smoke.size.zw) - 1;
    let q0 = clamp(q, vec2i(0), top);
    let q1 = clamp(q + 1, vec2i(0), top);
    let s00 = textureLoad(layer, q0, 0);
    let s10 = textureLoad(layer, vec2i(q1.x, q0.y), 0);
    let s01 = textureLoad(layer, vec2i(q0.x, q1.y), 0);
    let s11 = textureLoad(layer, q1, 0);
    if all(s00 + s10 + s01 + s11 <= vec4f(0.0)) {
        discard;
    }
    // the four by their places, and by how near their distance is to the pixel's (in shares of it)
    let z = along_of(textureLoad(depth, p, 0));
    let zs = vec4f(textureLoad(distances, q0, 0).x, textureLoad(distances, vec2i(q1.x, q0.y), 0).x, textureLoad(distances, vec2i(q0.x, q1.y), 0).x, textureLoad(distances, q1, 0).x);
    let off = abs(zs - z) / (min(zs, vec4f(z)) + 0.05);
    let w = vec4f((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y) / (0.02 + off) + 1e-5;
    var c = (s00 * w.x + s10 * w.y + s01 * w.z + s11 * w.w) / dot(w, vec4f(1.0));
    // a thing thinner than the layer's pixels, nearer than all four: what stands behind it is not over it
    let least = min(min(off.x, off.y), min(off.z, off.w));
    if least > 0.1 && z < min(min(zs.x, zs.y), min(zs.z, zs.w)) {
        let v = textureLoad(with_it, vec2i(at.xy * 0.5), 0);
        c = c * smoothstep(0.85, 1.0, z * v.w / max(v.z, 1e-4));
    }
    return for_target(c);
}

// the motion of the puffs where they are more than a veil, as temporal.wgsl's fs_motion gives a mover's.  What stands before them at their
// edge says its own motion too, the camera's: the pixels beside it take theirs from the nearest one around them, and what has none of its
// own there is drawn into its history only slowly.  z 1: smoke's own motion (what stands behind it shows through and goes another way)
@fragment
fn fs_moved(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let k = smoke.size.z / smoke.size.x;
    let q = vec2i(floor(at.xy * k - 0.5));
    let top = vec2i(smoke.size.zw) - 1;
    var v = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        v += textureLoad(with_it, clamp(q + vec2i(i & 1, i >> 1u), vec2i(0), top), 0);
    }
    // (what stands behind a veil stays sharp only as long as it goes its own way there.  Where the smoke takes over every pixel decides for
    // itself: no line where the ground's pattern goes soft)
    let turn = fract(52.9829189 * fract(dot(floor(at.xy), vec2f(0.06711056, 0.00583715))));
    if v.w < 0.30 + 0.45 * turn {
        discard;
    }
    let z = along_of(textureLoad(depth, vec2i(at.xy), 0));
    if z >= 0.9 * v.z / v.w {
        return vec4f(v.xy / v.w, 1.0, 1.0);
    }
    if z <= 0.0 {
        // the viewmodel goes with the camera
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let ndc = vec2f(at.x / smoke.size.x * 2.0 - 1.0, 1.0 - at.y / smoke.size.y * 2.0) - vec2f(smoke.right.w, smoke.up.w);
    var side = ndc / vec2f(wide_of(), smoke.limits.z);
    if smoke.lens.z == 0.0 {
        side = side * z;
    }
    let b = smoke.before * vec4f(smoke.eye.xyz + smoke.fwd.xyz * z + smoke.right.xyz * side.x + smoke.up.xyz * side.y, 1.0);
    if !(b.w > 0.0) {
        discard;
    }
    return vec4f((b.xy / b.w - ndc) * vec2f(0.5, -0.5), 0.0, 1.0);
}

// ---------------------------------------------------------------- streaks

struct SparkOut {
    @builtin(position) position: vec4f,
    // the corner, the distance along the view
    @location(0) uv: vec3f,
    @location(1) @interpolate(flat) light: vec4f,
    // 1: adds its light; the half width
    @location(2) @interpolate(flat) kind: vec2f,
}

@vertex
fn vs_spark(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> SparkOut {
    var out: SparkOut;
    out.position = vec4f(2.0, 2.0, 2.0, 1.0);
    if ii >= arrayLength(&drawn.items) {
        return out;
    }
    let item = drawn.items[ii];
    if item.z == 0u {
        return out;
    }
    let r = ready[item.y];
    let k = vi % 6u;
    let cx = select(-1.0, 1.0, k == 1u || k == 2u || k == 4u);
    let cy = select(-1.0, 1.0, k == 2u || k == 4u || k == 5u);
    let w = r.pos.xyz + r.ax.xyz * cx + r.ay.xyz * cy;
    let z = dot(w - smoke.eye.xyz, smoke.fwd.xyz);
    if z < smoke.fwd.w {
        return out;
    }
    var q = smoke.plain * vec4f(w, 1.0);
    q.z = 0.5 * q.w;
    out.position = q;
    out.uv = vec3f(cx, cy, z);
    out.light = vec4f(r.sun.xyz, r.ax.w);
    out.kind = vec2f(r.ay.w, r.pos.w);
    return out;
}

@fragment
fn fs_spark(f: SparkOut) -> @location(0) vec4f {
    let p = vec2i(f.position.xy);
    let z = along_of(textureLoad(depth, p, 0));
    // (into a surface it goes over its own width)
    let seen = clamp((z - f.uv.z) / max(f.kind.y, 1e-3) + 0.5, 0.0, 1.0);
    let a = max(1.0 - dot(f.uv.xy, f.uv.xy), 0.0) * f.light.w * seen;
    if a <= 0.0 {
        discard;
    }
    // what of it shows through the smoke: all of it before the smoke's middle, behind it what the smoke leaves
    let h = vec2i(f.position.xy * (smoke.size.z / smoke.size.x));
    let v = textureLoad(with_it, h, 0);
    var left = 1.0;
    if v.w > 0.0 {
        let middle = v.z / v.w;
        left = 1.0 - textureLoad(layer, h, 0).w * smoothstep(0.96, 1.04, f.uv.z / max(middle, 1e-3));
    }
    var c = f.light.xyz * lights.sun_dir.w;
    if smoke.eye.w != 0.0 {
        c = air_over(vec4f(c, 1.0 - f.kind.x), air_place(f.position.xy, f.uv.z)).xyz;
    }
    if lights.sun_color.w != 0.0 {
        c = neutral(c);
    }
    if ENCODE_SRGB {
        c = srgb_encode(c);
    }
    return vec4f(c * a * left, a * left * (1.0 - f.kind.x));
}
