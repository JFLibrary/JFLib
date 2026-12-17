// smoke_sheet: (engine wave 1) the pictures of the puffs of smoke.wgsl, made on the GPU once (smoke_sheet.rs; docs/RENDER3D.md "Rauch,
// Staub, Feuer").  No file and no artist: a puff is a ball (a tongue, a lump, drops) whose surface is displaced by noise and which a
// flow carries along over its life, in a small volume; light goes through that volume from six sides.
//
//   cs_noise     a repeating cube of noise: gradient noise, cellular noise (round lumps), two more gradient noises for the flow
//   cs_flow      where the air at a place was when the puff was born (semi-Lagrangian: one step of time from the map before), and how
//                fast it moves there: a vortex ring (smoke that rises rolls over at its rim) and eddies without divergence
//   cs_density   the volume of a picture: how dense (the ball at the place the air came from, lumps on it), how hot
//   cs_sum       the smoke before each place along x and along y, running sums (light from the left and right, from above and below)
//   cs_project   per texel along the view: the opacity; of the light from each of six sides the share that the smoke throws to the eye
//                (right, above, behind; left, below, before), with a term for light scattered many times; the heat seen; the mean
//                motion until the next picture
//   cs_mip       the next smaller level: the light weighted by the opacity
//
// Output, in buffers of RGBA8 texels (copied into array textures): a: light from the right, above, behind, the opacity; b: from the left,
// below, before, the heat; m: the motion in x and y (its texture takes it from the first smaller level on).  The lights as square roots,
// the eye looks along -z, y up.  A level of n texels a side has rows of max(n, ROW) texels (copies want rows of 256 bytes).

struct Bake {
    // what it is (KIND_*), its seed, the picture, the pictures of a sheet
    kind: u32,
    seed: u32,
    frame: u32,
    frames: u32,
    // texels a side of a picture (cs_noise, cs_flow: of the cube), slices of its volume, the level (cs_mip: made from the one before;
    // cs_sum: 0 along x, 1 along y; cs_flow: 0 for the first step)
    tile: u32,
    depth: u32,
    level: u32,
    reserved: u32,
    // where the level before and this level begin (texels)
    from_at: u32,
    to_at: u32,
}

var<immediate> pc: Bake;

@group(0) @binding(0) var noise_out: texture_storage_3d<rgba16float, write>;

@group(0) @binding(1) var noise: texture_3d<f32>;
@group(0) @binding(2) var wrap: sampler;
@group(0) @binding(3) var flow: texture_3d<f32>;
@group(0) @binding(4) var edge: sampler;

@group(1) @binding(0) var flow_out: texture_storage_3d<rgba16float, write>;
@group(1) @binding(1) var speed_out: texture_storage_3d<rgba16float, write>;

@group(1) @binding(2) var speed: texture_3d<f32>;
// per place of the volume: its density and heat (halves); the smoke before it along x and along y (halves)
@group(1) @binding(3) var<storage, read_write> volume: array<u32>;
@group(1) @binding(4) var<storage, read_write> sums: array<u32>;
@group(1) @binding(5) var<storage, read_write> out_a: array<u32>;
@group(1) @binding(6) var<storage, read_write> out_b: array<u32>;
@group(1) @binding(7) var<storage, read_write> out_m: array<u32>;

const ROW: u32 = 64u;

const SMOKE: u32 = 0u;
const WISP: u32 = 1u;
const DUST: u32 = 2u;
const FIRE: u32 = 3u;
const BLAST: u32 = 4u;
const SPRAY: u32 = 5u;

// the flow's grid reaches this far from the middle (the picture: 1)
const REACH: f32 = 1.3;
// the noise's cube: cells a side
const CELLS: f32 = 8.0;
// the motion of a texel between two pictures that m can say (in pictures' widths, either way)
const MOTION_MAX: f32 = 0.125;

fn hash3(p: vec3u) -> vec3u {
    var v = p * 1664525u + vec3u(1013904223u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v = v ^ (v >> vec3u(16u));
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return v;
}

fn unit3(v: vec3u) -> vec3f {
    return vec3f(v >> vec3u(8u)) * (1.0 / 16777216.0);
}

// gradient noise with n cells to the cube's side, about -1 ..= 1
fn gradient(p: vec3f, n: i32, seed: u32) -> f32 {
    let i = vec3i(floor(p));
    let f = p - floor(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var sum = 0.0;
    for (var k = 0; k < 8; k++) {
        let o = vec3i(k & 1, (k >> 1u) & 1, (k >> 2u) & 1);
        let c = vec3u(((i + o) % n + n) % n) + vec3u(seed);
        let g = unit3(hash3(c)) * 2.0 - 1.0;
        let w = select(1.0 - u, u, o == vec3i(1));
        sum += w.x * w.y * w.z * dot(g, f - vec3f(o));
    }
    return sum * 1.5;
}

// cellular noise: 1 at a cell's point, falling with the distance to the nearest one
fn cellular(p: vec3f, n: i32, seed: u32) -> f32 {
    let i = vec3i(floor(p));
    let f = p - floor(p);
    var d = 8.0;
    for (var k = 0; k < 27; k++) {
        let o = vec3i(k % 3, (k / 3) % 3, k / 9) - 1;
        let c = vec3u(((i + o) % n + n) % n) + vec3u(seed);
        let q = vec3f(o) + unit3(hash3(c)) - f;
        d = min(d, dot(q, q));
    }
    return 1.0 - clamp(sqrt(d), 0.0, 1.0);
}

@compute @workgroup_size(4, 4, 4)
fn cs_noise(@builtin(global_invocation_id) id: vec3u) {
    let size = f32(pc.tile);
    let p = (vec3f(id) + 0.5) / size;
    let a = gradient(p * CELLS, i32(CELLS), 11u);
    let b = cellular(p * CELLS, i32(CELLS), 37u);
    let c = gradient(p * CELLS, i32(CELLS), 101u);
    let d = gradient(p * CELLS, i32(CELLS), 211u);
    textureStore(noise_out, vec3i(id), vec4f(a, b, c, d));
}

// ---------------------------------------------------------------- the flow

// where the noise's cube is read for this puff
fn offset() -> vec3f {
    return unit3(hash3(vec3u(pc.seed, pc.seed * 7u + 3u, 911u)));
}

fn potential(p: vec3f) -> vec3f {
    let o = offset();
    let s = p * 0.16;
    return vec3f(textureSampleLevel(noise, wrap, s + o.xyz, 0.0).z, textureSampleLevel(noise, wrap, s + o.yzx + 0.37, 0.0).w, textureSampleLevel(noise, wrap, s + o.zxy + 0.71, 0.0).z);
}

// eddies without divergence: the curl of three noises
fn eddies(p: vec3f) -> vec3f {
    let e = 0.06;
    let x = potential(p + vec3f(e, 0.0, 0.0)) - potential(p - vec3f(e, 0.0, 0.0));
    let y = potential(p + vec3f(0.0, e, 0.0)) - potential(p - vec3f(0.0, e, 0.0));
    let z = potential(p + vec3f(0.0, 0.0, e)) - potential(p - vec3f(0.0, 0.0, e));
    return vec3f(y.z - z.y, z.x - x.z, x.y - y.x) / (2.0 * e);
}

// a vortex ring about the upright axis: up in its middle, out above, down outside
fn ring(p: vec3f, radius: f32, height: f32, wide: f32) -> vec3f {
    let r = length(p.xz);
    let d = vec2f(r - radius, p.y - height);
    let k = exp(-dot(d, d) / (wide * wide));
    let out = p.xz / max(r, 1e-3);
    // (nothing sideways on the axis)
    let side = d.y * k * min(r / 0.1, 1.0);
    return vec3f(out.x * side, -d.x * k, out.y * side);
}

// the air's speed at p at time t of the puff's life (0 ..= 1): the picture's half width per life
fn air(p: vec3f, t: f32) -> vec3f {
    let slow = exp(-1.6 * t);
    switch pc.kind {
        case SMOKE: { return ring(p, 0.40, 0.0, 0.55) * (2.6 * slow) + eddies(p) * (0.13 * slow + 0.04); }
        case WISP: { return ring(p, 0.4, 0.0, 0.5) * (1.0 * slow) + eddies(p) * (0.40 * slow + 0.14); }
        case DUST: { return ring(p, 0.5, 0.0, 0.5) * (1.5 * slow) + eddies(p) * (0.22 * slow + 0.08); }
        case FIRE: {
            let up = exp(-dot(p.xz, p.xz) / 0.16);
            return vec3f(-p.x * 0.3, 1.15 * up + 0.35, -p.z * 0.3) + eddies(p) * 0.35;
        }
        case BLAST: { return ring(p, 0.40, 0.0, 0.5) * (4.6 * slow) + eddies(p) * (0.25 * slow + 0.05); }
        default: { return eddies(p) * 0.1; }
    }
}

// substeps of the flow from one picture to the next
const STEPS: f32 = 3.0;

@compute @workgroup_size(4, 4, 4)
fn cs_flow(@builtin(global_invocation_id) id: vec3u) {
    let n = f32(pc.tile);
    let p = ((vec3f(id) + 0.5) / n * 2.0 - 1.0) * REACH;
    let dt = 1.0 / (f32(pc.frames - 1u) * STEPS);
    let t = f32(pc.frame) / f32(pc.frames - 1u);
    let u = air(p, t);
    let q = p - air(p - u * (0.5 * dt), t) * dt;
    var d = q - p;
    if pc.level != 0u {
        d += textureSampleLevel(flow, edge, q / (2.0 * REACH) + 0.5, 0.0).xyz;
    } else {
        // the first picture: nothing has moved yet
        d = vec3f(0.0);
    }
    textureStore(flow_out, vec3i(id), vec4f(d, 0.0));
    textureStore(speed_out, vec3i(id), vec4f(u, 0.0));
}

// ---------------------------------------------------------------- the volume

// round lumps in four sizes, 0 ..= 1, for the air that came from q to p; with the time t the large ones swell out of each other (two
// fields that pass through the body in opposite ways, the higher one is seen).  The small ones follow the air only in part: they would
// be drawn out into threads
fn lumps(p: vec3f, q: vec3f, f: f32, t: f32) -> f32 {
    let o = offset();
    let g = (o - 0.5) * (0.22 * t);
    let h = mix(p, q, 0.6);
    let k = mix(p, q, 0.35);
    var s = 0.0;
    s += max(textureSampleLevel(noise, wrap, q * f + o.zyx + g, 0.0).y, textureSampleLevel(noise, wrap, q * f + o.zxy - g, 0.0).y - 0.06) * 0.50;
    s += max(textureSampleLevel(noise, wrap, h * (f * 2.03) + o.xzy - g, 0.0).y, textureSampleLevel(noise, wrap, h * (f * 2.03) + o.yzx + g, 0.0).y - 0.06) * 0.27;
    s += textureSampleLevel(noise, wrap, k * (f * 4.07) + o.yxz + g * 2.0, 0.0).y * 0.15;
    s += textureSampleLevel(noise, wrap, k * (f * 8.11) + o.xyz - g * 2.0, 0.0).y * 0.08;
    return s;
}

// soft noise in four sizes, about -1 ..= 1
fn cloud(q: vec3f, f: f32) -> f32 {
    let o = offset();
    var s = 0.0;
    s += textureSampleLevel(noise, wrap, q * f + o.xyz, 0.0).x * 0.55;
    s += textureSampleLevel(noise, wrap, q * (f * 2.11) + o.yzx, 0.0).x * 0.28;
    s += textureSampleLevel(noise, wrap, q * (f * 4.3) + o.zxy, 0.0).x * 0.16;
    s += textureSampleLevel(noise, wrap, q * (f * 8.7) + o.xzy, 0.0).x * 0.10;
    return s;
}

// density (optical depth per half width of the picture) and heat (0 ..= 1) at p, its air come from q, at time t
fn puff(p: vec3f, q: vec3f, t: f32) -> vec2f {
    // nothing at the picture's edge, whatever the flow brings there
    let rim = 1.0 - smoothstep(0.80, 0.97, length(p.xy));
    switch pc.kind {
        case SMOKE: {
            let l = lumps(p, q, 0.20, t);
            let body = 1.0 - length(q) / 0.62;
            let d = body + (l - 0.52) * 1.9 - 0.06 * t;
            return vec2f(smoothstep(0.0, mix(0.22, 0.70, t), d) * mix(9.0, 6.0, t) * rim, 0.0);
        }
        case WISP: {
            let c = cloud(q, 0.17);
            let body = 1.0 - length(q) / 0.66;
            let d = body * 0.9 + c * 1.5 - 0.10 - 0.25 * t;
            return vec2f(smoothstep(0.0, 0.9, d) * 5.0 * rim, 0.0);
        }
        case DUST: {
            let c = cloud(q, 0.2) * 0.8 + (lumps(p, q, 0.24, t) - 0.52) * 1.0;
            let body = 1.0 - length(q) / 0.68;
            let d = body + c * 0.95 - 0.18 * t;
            return vec2f(smoothstep(0.0, 0.95, d) * 3.4 * rim, 0.0);
        }
        case FIRE: {
            // a tongue: wide below, thin above, torn by the noise, its top burning away
            let y = q.y + 0.45;
            let w = 0.40 * (1.0 - 0.45 * smoothstep(-0.3, 0.9, y));
            let body = 1.0 - length(vec3f(q.x / w, y / 0.42, q.z / w));
            let c = cloud(q * vec3f(1.0, 0.55, 1.0), 0.30);
            let d = body * 0.75 + c * 1.5 + 0.12 - 0.5 * t * t;
            let hot = smoothstep(0.0, 0.75, d);
            let low = smoothstep(-1.0, -0.75, p.y);
            return vec2f(smoothstep(0.0, 0.35, d) * 3.2 * rim * low, hot * (1.0 - 0.35 * t));
        }
        case BLAST: {
            let l = lumps(p, q, 0.21, t);
            let c = cloud(q, 0.23);
            let body = 1.0 - length(q) / 0.60;
            let d = body + (l - 0.52) * 1.9 - 0.12 * t * t;
            // (hot inside and in the folds between the lumps)
            let hot = smoothstep(0.05, 0.75, d * 0.85 + c * 0.55 + 0.10);
            return vec2f(smoothstep(0.0, mix(0.25, 0.7, t), d) * 8.0 * rim, hot);
        }
        default: {
            // drops: small round ones where the noise is highest
            let o = offset();
            let s = p * (1.0 - 0.45 * t);
            let a = textureSampleLevel(noise, wrap, s * 0.85 + o, 0.0).y;
            let b = textureSampleLevel(noise, wrap, s * 1.6 + o.zxy, 0.0).y;
            let body = 1.0 - length(p) / 0.85;
            let d = smoothstep(0.80, 0.90, a + 0.12 * body) + 0.7 * smoothstep(0.84, 0.93, b + 0.10 * body);
            return vec2f((d * 11.0 + 0.6 * max(body, 0.0)) * smoothstep(0.0, 0.5, body) * rim, 0.0);
        }
    }
}

fn place(id: vec3u) -> u32 {
    return id.x + pc.tile * (id.y + pc.tile * id.z);
}

@compute @workgroup_size(8, 8, 4)
fn cs_density(@builtin(global_invocation_id) id: vec3u) {
    // (y up, z towards the eye)
    let n = vec3f(f32(pc.tile), f32(pc.tile), f32(pc.depth));
    let p = (vec3f(id) + 0.5) / n * 2.0 - 1.0;
    let d = textureSampleLevel(flow, edge, p / (2.0 * REACH) + 0.5, 0.0).xyz;
    let t = f32(pc.frame) / f32(pc.frames - 1u);
    let v = puff(p, p + d, t);
    volume[place(id)] = pack2x16float(vec2f(max(v.x, 0.0), clamp(v.y, 0.0, 1.0)));
}

// one line of the volume an invocation: along x (the first half of `sums`), along y (the second)
@compute @workgroup_size(16, 4)
fn cs_sum(@builtin(global_invocation_id) id: vec3u) {
    let n = pc.tile;
    if id.x >= n || id.y >= pc.depth {
        return;
    }
    var at = vec3u(0u, id.x, id.y);
    var by = 1u;
    if pc.level != 0u {
        at = vec3u(id.x, 0u, id.y);
        by = n;
    }
    let first = place(at);
    let ds = 2.0 / f32(n);
    var sum = 0.0;
    for (var i = 0u; i < n; i++) {
        let k = first + i * by;
        let d = unpack2x16float(volume[k]).x * ds;
        // (to the middle of the place)
        let s = sum + 0.5 * d;
        sum += d;
        if pc.level == 0u {
            sums[k] = pack2x16float(vec2f(s, 0.0));
        } else {
            sums[k] = pack2x16float(vec2f(unpack2x16float(sums[k]).x, s));
        }
    }
}

// the light left after an optical depth: what came straight, and what was scattered on the way (it loses less)
fn through(d: vec3f) -> vec3f {
    return 0.55 * exp(-d) + 0.30 * exp(-0.32 * d) + 0.15 * exp(-0.09 * d);
}

@compute @workgroup_size(8, 8)
fn cs_project(@builtin(global_invocation_id) id: vec3u) {
    let n = pc.tile;
    if id.x >= n || id.y >= n {
        return;
    }
    let dz = 2.0 / f32(pc.depth);
    var total = 0.0;
    for (var z = 0u; z < pc.depth; z++) {
        total += unpack2x16float(volume[place(vec3u(id.xy, z))]).x * dz;
    }
    let ds = 2.0 / f32(n);
    var left = 1.0;
    var gone = 0.0;
    var pos = vec3f(0.0);
    var neg = vec3f(0.0);
    var heat = 0.0;
    var move_by = vec2f(0.0);
    for (var i = 0u; i < pc.depth; i++) {
        let z = pc.depth - 1u - i;
        let k = place(vec3u(id.xy, z));
        let v = unpack2x16float(volume[k]);
        if v.x <= 0.0 {
            continue;
        }
        let d = v.x * dz;
        let s = unpack2x16float(sums[k]);
        // (all of it along x and along y: from the lines' ends)
        let kx = place(vec3u(n - 1u, id.y, z));
        let ky = place(vec3u(id.x, n - 1u, z));
        let all_x = unpack2x16float(sums[kx]).x + 0.5 * ds * unpack2x16float(volume[kx]).x;
        let all_y = unpack2x16float(sums[ky]).y + 0.5 * ds * unpack2x16float(volume[ky]).x;
        let front = gone + 0.5 * d;
        // towards +x, +y, -z (from the right, from above, from behind) and the other way
        let dp = vec3f(all_x - s.x, all_y - s.y, total - front);
        let dn = vec3f(s.x, s.y, front);
        let w = left * (1.0 - exp(-d));
        pos += through(max(dp, vec3f(0.0))) * w;
        neg += through(max(dn, vec3f(0.0))) * w;
        heat += v.y * w;
        let p = (vec3f(vec3u(id.xy, z)) + 0.5) / vec3f(f32(n), f32(n), f32(pc.depth)) * 2.0 - 1.0;
        move_by += textureSampleLevel(speed, edge, p / (2.0 * REACH) + 0.5, 0.0).xy * w;
        left *= exp(-d);
        gone += d;
    }
    let a = 1.0 - left;
    let k = 1.0 / max(a, 1e-4);
    // the rows of a texture go down, y goes up
    let at = pc.to_at + (n - 1u - id.y) * max(n, ROW) + id.x;
    out_a[at] = pack4x8unorm(vec4f(sqrt(clamp(pos * k, vec3f(0.0), vec3f(1.0))), a));
    out_b[at] = pack4x8unorm(vec4f(sqrt(clamp(neg * k, vec3f(0.0), vec3f(1.0))), heat * k));
    // in pictures' widths until the next picture (half widths a life, the texture's y down)
    let m = move_by * k * vec2f(0.5, -0.5) / f32(pc.frames - 1u);
    out_m[at] = pack4x8unorm(vec4f(m / MOTION_MAX * 0.5 + 0.5, 0.0, 1.0));
}

@compute @workgroup_size(8, 8)
fn cs_mip(@builtin(global_invocation_id) id: vec3u) {
    let n = pc.tile >> pc.level;
    if id.x >= n || id.y >= n {
        return;
    }
    var a = vec4f(0.0);
    var b = vec4f(0.0);
    var m = vec4f(0.0);
    var w = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let k = pc.from_at + (id.y * 2u + (i >> 1u)) * max(2u * n, ROW) + id.x * 2u + (i & 1u);
        let x = unpack4x8unorm(out_a[k]);
        let g = x.w + 1e-3;
        a += vec4f(x.xyz * g, x.w);
        b += unpack4x8unorm(out_b[k]) * g;
        m += unpack4x8unorm(out_m[k]) * g;
        w += g;
    }
    let at = pc.to_at + id.y * max(n, ROW) + id.x;
    out_a[at] = pack4x8unorm(vec4f(a.xyz / w, a.w * 0.25));
    out_b[at] = pack4x8unorm(b / w);
    out_m[at] = pack4x8unorm(m / w);
}
