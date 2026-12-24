// ---------------------------------------------------------------- water (GAME2, the river; water.rs, docs/RENDER3D.md "Wasser")
//
// Appended to hdr.wgsl, air_over.wgsl, air_cloud.wgsl and air.wgsl (lib.rs WATER_WGSL): the water's light goes through the same air, it
// mirrors the same sky.
//
// vs_ripple_push, fs_ripple_push, fs_ripple_step: a field of small waves around the eye (height, how fast it rises, foam), a wave equation
//   on a grid that goes with the eye in whole cells; what stirs it (a hull, a wheel, a shell, a rotor) is drawn into it as discs.  Wakes,
//   rings and their foam come out of it
// vs_water, fs_water: the surface over the finished picture of everything solid, tile by tile; it reads the depth buffer (what stands before
//   it, how deep the bed lies) and a copy of the picture:
//   - the bed, moved by the waves, its light weakened by the way through the water, colour by colour; the water's own colour
//   - the mirrored world: a ray through the copy (what the picture shows of the bank), else how high woods and banks stand that way (eight
//     directions a cell, worked out once), else the sky with its clouds
//   - the sun on the waves
//   - foam: where the map has it (banks, stones, piers, a ford), and the ripples'
// fs_water_moved: where the surface was in the last frame (temporal.rs)
// fs_under: the eye under the surface

struct Water {
    // clip = now p (relative to the scene's origin) with this frame's shift; the last frame's
    now: mat4x4f,
    before: mat4x4f,
    // the image's size, 1 / it
    size: vec4f,
    // where the map's corner lies relative to the scene's origin (y: the height 0), w: the surface's height there
    base: vec4f,
    // the map: its corner (x, z relative to the origin), 1 / its extent
    map: vec4f,
    // the ripples: their field's corner (relative to the origin), 1 / its width, a cell's edge
    rip: vec4f,
    // z: 1 / cells a side, w: 1 with them
    rip2: vec4f,
    // the step: (c dt / dx)^2, how much of the speed stays, how much of the foam, dt
    step: vec4f,
    // light lost a metre, w: the time in the current's two phases (0 .. 1)
    absorb: vec4f,
    // the water's own colour (albedo), w: seconds a phase takes
    body: vec4f,
    // what stands on the banks where the picture does not show it (albedo), w: the part of the map over which its edge goes over into the ground (0: none)
    wood: vec4f,
    // the sun's light, w: how rough the surface is where it is calm
    sun: vec4f,
    // the light from above, w: steps of the ray through the picture
    sky: vec4f,
    // how steep the waves of the current are, those of the wind, the foam's strength, the seconds since the last frame
    waves: vec4f,
    // the waves' tiles: 1 / a tile, its offset (x, z), how steep; the first two are carried by the current, the third by the wind, the last is
    // the current's swirls
    tile: array<vec4f, 4>,
    // how each is turned: cos, sin; z, w: its own way (tiles, for the third)
    turn: array<vec4f, 4>,
    // (GAME2, the region) four kinds of water, three each: light lost a metre, times the current's waves; its own colour, times the wind's waves;
    // x: long waves, y: how much of the sun they throw into the eye
    kinds: array<vec4f, 12>,
    // the dry box (a hull's inside): the rows that take a place (relative to the origin) into it, -1 .. 1 along each of its axes
    dry: array<vec4f, 3>,
}

// a disc that stirs the ripples (water.rs Ripple): the place (x, z relative to the origin), the radius, foam a second; how much it pushes
struct Push2 {
    at: vec4f,
    push: vec4f,
}

@group(2) @binding(0) var<uniform> water: Water;
// a piece of the surface, two each: its corner in the map (x, z), its edge; its corners' heights
@group(2) @binding(1) var<storage, read> tiles: array<vec4f>;
@group(2) @binding(2) var<storage, read> pushes: array<Push2>;
// the waves: their slopes (0.5 is none), the mean of the slopes' squares, the height
@group(2) @binding(3) var wave_map: texture_2d<f32>;
@group(2) @binding(4) var wave_smp: sampler;
// per cell: the current (x, z in m/s), foam, 1 where there is water and how deep it is besides (0 .. 3 m)
@group(2) @binding(5) var flow_map: texture_2d<f32>;
// per cell the sine of the height of what stands around, for eight directions from +x towards +z
@group(2) @binding(6) var skyline_a: texture_2d<f32>;
@group(2) @binding(7) var skyline_b: texture_2d<f32>;
@group(2) @binding(8) var clamp_smp: sampler;
@group(2) @binding(9) var ripples: texture_2d<f32>;
// (GAME2, the region) per cell how much of each kind it is; all 0: what the block's own colours say
@group(2) @binding(10) var kind_map: texture_2d<f32>;
// fs_ripple_step: the cells the field moved since the last step (x, z)
var<immediate> moved_by: vec4f;
// the picture without the water
@group(3) @binding(0) var under: texture_2d<f32>;

// ---------------------------------------------------------------- the ripples

struct PushOut {
    @builtin(position) position: vec4f,
    @location(0) q: vec2f,
    @location(1) @interpolate(flat) i: u32,
}

@vertex
fn vs_ripple_push(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> PushOut {
    let p = pushes[i];
    let c = vec2f(f32((0x26u >> vi) & 1u), f32((0x34u >> vi) & 1u)) * 2.0 - 1.0;
    // (never smaller than two cells)
    let r = max(p.at.z, 2.0 * water.rip.w) * 1.5;
    let uv = (p.at.xy + c * r - water.rip.xy) * water.rip.z;
    var out: PushOut;
    out.position = vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    out.q = c * 1.5;
    out.i = i;
    return out;
}

@fragment
fn fs_ripple_push(f: PushOut) -> @location(0) vec4f {
    let p = pushes[f.i];
    let d = dot(f.q, f.q);
    if d > 2.25 {
        discard;
    }
    // (as much up as down: what is pushed away stands around it)
    let k = (1.0 - d) * exp(-1.6 * d);
    let foam = 1.0 - smoothstep(0.35, 1.0, d);
    return vec4f(0.0, p.push.x * k * water.step.w, foam * p.at.w * water.step.w, 0.0);
}

@fragment
fn fs_ripple_step(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let n = vec2i(textureDimensions(ripples));
    let q = vec2i(at.xy) + vec2i(moved_by.xy);
    if any(q < vec2i(1)) || any(q >= n - 1) {
        return vec4f(0.0);
    }
    let c = textureLoad(ripples, q, 0);
    let l = textureLoad(ripples, q - vec2i(1, 0), 0).x + textureLoad(ripples, q + vec2i(1, 0), 0).x
        + textureLoad(ripples, q - vec2i(0, 1), 0).x + textureLoad(ripples, q + vec2i(0, 1), 0).x;
    let d = textureLoad(ripples, q - vec2i(1, 1), 0).x + textureLoad(ripples, q + vec2i(1, 1), 0).x
        + textureLoad(ripples, q + vec2i(1, -1), 0).x + textureLoad(ripples, q + vec2i(-1, 1), 0).x;
    // (nine points: as fast along the grid as across it)
    let bend = (4.0 * l + d - 20.0 * c.x) * (1.0 / 6.0);
    let p = water.rip.xy + at.xy * water.rip.w;
    let m = textureSampleLevel(flow_map, clamp_smp, (p - water.map.xy) * water.map.zw, 0.0);
    let wet = smoothstep(0.35, 0.85, m.w);
    var v = (c.y + water.step.x * bend) * water.step.y;
    // (towards the field's edge it calms down)
    let e = min(at.xy, vec2f(n) - at.xy);
    let edge = smoothstep(0.0, 24.0, min(e.x, e.y));
    v = clamp(v, -0.06, 0.06) * mix(0.8, 1.0, edge);
    let h = clamp(c.x + v, -0.45, 0.45) * 0.9985;
    // the foam goes with the current
    let source = (vec2f(q) + 0.5 - m.xy * water.step.w / water.rip.w) * water.rip2.z;
    let foam = textureSampleLevel(ripples, clamp_smp, source, 0.0).z * water.step.z;
    return vec4f(h * wet, v * wet, min(foam, 2.0) * wet, 0.0);
}

// ---------------------------------------------------------------- the surface

struct WaterOut {
    @builtin(position) position: vec4f,
    @location(0) p: vec3f,
}

@vertex
fn vs_water(@builtin(vertex_index) vi: u32, @builtin(instance_index) i: u32) -> WaterOut {
    let t = tiles[2u * i];
    let y = tiles[2u * i + 1u];
    let k = vec2u((0x26u >> vi) & 1u, (0x34u >> vi) & 1u);
    let c = vec2f(k);
    var out: WaterOut;
    out.p = water.base.xyz + vec3f(t.x + c.x * t.z, y[k.x + 2u * k.y], t.y + c.y * t.z);
    out.position = water.now * vec4f(out.p, 1.0);
    return out;
}

// inside a hull there is no surface (water.rs DryBox)
fn dry_at(p: vec3f) -> bool {
    let q = vec4f(p, 1.0);
    return max(abs(dot(water.dry[0], q)), max(abs(dot(water.dry[1], q)), abs(dot(water.dry[2], q)))) < 1.0;
}

// the waves at a place: the slopes, the variance the texture's levels left out, the height
struct Waves {
    g: vec2f,
    v: f32,
    h: f32,
    foam: f32,
}

fn wave_uv(k: u32, q: vec2f) -> vec2f {
    let t = water.tile[k];
    let r = water.turn[k];
    return vec2f(q.x * r.x + q.y * r.y, q.y * r.x - q.x * r.y) * t.x + t.yz;
}

// one tile's texel, its slopes turned back into the world
fn wave_tap(k: u32, q: vec2f, by: vec2f, dx: vec2f, dz: vec2f, share: f32) -> vec4f {
    let t = water.tile[k];
    let r = water.turn[k];
    let gx = vec2f(dx.x * r.x + dx.y * r.y, dx.y * r.x - dx.x * r.y) * t.x;
    let gz = vec2f(dz.x * r.x + dz.y * r.y, dz.y * r.x - dz.x * r.y) * t.x;
    let s = textureSampleGrad(wave_map, wave_smp, wave_uv(k, q) + by, gx, gz);
    let g = (s.xy * 2.0 - 1.0) * t.w;
    let v = max(s.z - dot(s.xy * 2.0 - 1.0, s.xy * 2.0 - 1.0), 0.0) * t.w * t.w;
    return vec4f(vec2f(g.x * r.x - g.y * r.y, g.y * r.x + g.x * r.y), v, s.w) * share;
}

// two numbers a square (0 .. 1), smooth between them, that never come back: q in squares
fn wave_drift(q: vec2f) -> vec2f {
    let i = floor(q);
    let f = q - i;
    let w = f * f * (3.0 - 2.0 * f);
    var s = vec2f(0.0);
    for (var k = 0u; k < 4u; k++) {
        let c = vec2u(k & 1u, k >> 1u);
        let n = vec2u(vec2i(i) + 4096) + c;
        var h = (n.x * 0x9E3779B1u) ^ (n.y * 0x85EBCA77u);
        h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
        h = (h ^ (h >> 12u)) * 0x297A2D39u;
        h = h ^ (h >> 15u);
        let t = mix(1.0 - w, w, vec2f(c));
        s += t.x * t.y * vec2f(f32(h & 0xFFFFu), f32(h >> 16u)) / 65535.0;
    }
    return s;
}

// what kind of water it is at a place
struct Kind {
    absorb: vec3f,
    body: vec3f,
    // times the current's waves, times the wind's, long ones
    motion: vec3f,
    glitter: f32,
}

fn kind_at(uv: vec2f) -> Kind {
    var o: Kind;
    o.absorb = water.absorb.xyz;
    o.body = water.body.xyz;
    o.motion = vec3f(1.0, 1.0, 0.0);
    o.glitter = 1.0;
    let w = textureSampleLevel(kind_map, clamp_smp, uv, 0.0);
    let sum = w.x + w.y + w.z + w.w;
    if sum < 0.02 {
        return o;
    }
    o.absorb = vec3f(0.0);
    o.body = vec3f(0.0);
    o.motion = vec3f(0.0);
    o.glitter = 0.0;
    for (var k = 0u; k < 4u; k++) {
        let s = w[k] / sum;
        let a = water.kinds[3u * k];
        let b = water.kinds[3u * k + 1u];
        o.absorb += s * a.xyz;
        o.body += s * b.xyz;
        o.motion += s * vec3f(a.w, b.w, water.kinds[3u * k + 2u].x);
        o.glitter += s * water.kinds[3u * k + 2u].y;
    }
    return o;
}

fn waves_at(p: vec2f, flow: vec2f, dx: vec2f, dz: vec2f, kind: vec3f) -> Waves {
    // (from above one would see the tiles come back in rows: over some ninety metres each place takes them from a little beside it, and here the
    // wind reaches down, there it does not)
    let m = p - water.map.xy;
    let bent = (wave_drift(m * 0.011) - 0.5) * 16.0;
    let gust = wave_drift(m * vec2f(0.021, 0.013) + 31.7).x + 0.5 * wave_drift(m * 0.047 + 7.3).y;
    let wind = mix(0.55, 1.45, smoothstep(0.35, 1.15, gust));
    // the current carries the pattern a while, then it starts again where it was; two of them take turns, so none is seen to jump
    let a = water.absorb.w;
    let b = fract(a + 0.5);
    let ka = 1.0 - abs(2.0 * a - 1.0);
    let kb = 1.0 - ka;
    let qa = p + bent - flow * ((a - 0.5) * water.body.w);
    let qb = p + bent - flow * ((b - 0.5) * water.body.w);
    // (the mean of two that have nothing to do with each other is flatter than either)
    let up = 1.0 / sqrt(ka * ka + kb * kb);
    var s = vec4f(0.0);
    let jump = vec2f(0.37, 0.61);
    // the swirls first: they say where it is smooth and where it is rough
    // (and once more turned and larger, so that the two together do not come back)
    let l = 0.383;
    let two = wave_tap(3u, qa.yx * l, jump.yx, dx.yx * l, dz.yx * l, ka) + wave_tap(3u, qb.yx * l, vec2f(0.0), dx.yx * l, dz.yx * l, kb);
    let one = wave_tap(3u, qa, vec2f(0.0), dx, dz, ka) + wave_tap(3u, qb, jump, dx, dz, kb);
    let big = vec4f(0.75 * one.xy + 0.65 * two.yx, 0.56 * one.z + 0.42 * two.z, mix(one.w, two.w, 0.5) * 1.35 - 0.175);
    let rough = clamp(0.45 + 1.1 * (big.w - 0.5) * up * 2.0 + 0.55 * length(flow), 0.25, 1.6) * wind;
    for (var k = 0u; k < 2u; k++) {
        s += wave_tap(k, qa, vec2f(0.0), dx, dz, ka) + wave_tap(k, qb, jump, dx, dz, kb);
    }
    let w = wave_tap(2u, p + bent.yx, water.turn[2].zw, dx, dz, 1.0) * vec4f(wind, wind, wind * wind, 1.0);
    var o: Waves;
    o.foam = 0.0;
    let wx = water.waves.x * kind.x;
    let wy = water.waves.y * kind.y;
    o.g = (s.xy * rough * up + big.xy * up) * wx + w.xy * wy;
    o.v = (s.z * rough * rough * up * up + big.z) * wx * wx + w.z * wy * wy;
    // long waves: the swirls' tile, five and eleven times as large, turned against each other
    if kind.z > 0.0 {
        let l1 = 0.205;
        let l2 = 0.089;
        let a1 = wave_tap(3u, qa * l1, jump, dx * l1, dz * l1, ka) + wave_tap(3u, qb * l1, jump.yx, dx * l1, dz * l1, kb);
        let a2 = wave_tap(3u, qa.yx * l2, vec2f(0.0), dx.yx * l2, dz.yx * l2, ka) + wave_tap(3u, qb.yx * l2, jump, dx.yx * l2, dz.yx * l2, kb);
        o.g += (1.5 * a1.xy + 1.1 * a2.yx) * up * kind.z;
        o.v += (2.2 * a1.z + 1.2 * a2.z) * up * up * kind.z * kind.z;
        // (their crests break where the gusts are)
        o.foam += 0.9 * kind.z * smoothstep(0.80, 1.02, a1.w * 0.55 + w.w * 0.30 + 0.28 * gust) * (1.0 - smoothstep(2.0, 14.0, max(length(dx), length(dz))));
    }
    o.h = (s.w - 1.0) * up;
    if water.rip2.w > 0.0 {
        let uv = (p - water.rip.xy) * water.rip.z;
        let e = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y));
        if e > 0.0 {
            let c = water.rip2.z;
            let r = textureSampleLevel(ripples, clamp_smp, uv - vec2f(c, 0.0), 0.0);
            let r1 = textureSampleLevel(ripples, clamp_smp, uv + vec2f(c, 0.0), 0.0);
            let r2 = textureSampleLevel(ripples, clamp_smp, uv - vec2f(0.0, c), 0.0);
            let r3 = textureSampleLevel(ripples, clamp_smp, uv + vec2f(0.0, c), 0.0);
            // (a pixel far away covers many cells: their slopes become roughness)
            let wide = max(length(dx), length(dz)) / water.rip.w;
            let near = smoothstep(0.0, 0.08, e);
            let g = clamp(vec2f(r1.x - r.x, r3.x - r2.x) / (2.0 * water.rip.w), vec2f(-0.9), vec2f(0.9)) * near;
            let sharp = 1.0 / (1.0 + 0.25 * wide * wide);
            o.g += g * sharp;
            o.v += dot(g, g) * (1.0 - sharp);
            o.foam += 0.25 * (r.z + r1.z + r2.z + r3.z) * near;
        }
    }
    return o;
}

// how high something stands around the place (uv in the map) towards d (x, z)
fn skyline(uv: vec2f, d: vec2f) -> f32 {
    let a = textureSampleLevel(skyline_a, clamp_smp, uv, 0.0);
    let b = textureSampleLevel(skyline_b, clamp_smp, uv, 0.0);
    // the angle in eighths of a turn: from the ratio of the smaller to the larger share
    let m = abs(d);
    let t = min(m.x, m.y) / max(max(m.x, m.y), 1e-6);
    var o = t * (1.2732 - 0.2732 * t);
    if m.y > m.x {
        o = 2.0 - o;
    }
    if d.x < 0.0 {
        o = 4.0 - o;
    }
    if d.y < 0.0 {
        o = 8.0 - o;
    }
    let i = u32(floor(o)) & 7u;
    let f = fract(o);
    var h = array<f32, 8>(a.x, a.y, a.z, a.w, b.x, b.y, b.z, b.w);
    return mix(h[i], h[(i + 1u) & 7u], f);
}

fn far_of(d: f32) -> f32 {
    if d <= 0.0 {
        return 1e9;
    }
    if air.on.y != 0.0 {
        return (d - air.lens.x) / air.lens.y;
    }
    return air.lens.y / max(d - air.lens.x, 1e-12);
}

struct Mirror {
    c: vec3f,
    a: f32,
}

// a ray from p along r (a unit vector) through the picture: what it meets, how sure that is
fn mirror(p: vec3f, r: vec3f, noise: f32) -> Mirror {
    var out: Mirror;
    out.c = vec3f(0.0);
    out.a = 0.0;
    let c0 = water.now * vec4f(p, 1.0);
    let c1 = water.now * vec4f(r, 0.0);
    let steps = water.sky.w;
    let n = u32(steps);
    // (from a hand's width to a hundred and sixty metres, each step so much longer than the last)
    let grow = pow(1200.0, 1.0 / steps);
    var s0 = 0.0;
    var s = 0.13 * (1.0 + (grow - 1.0) * noise);
    for (var i = 0u; i < n; i++) {
        let c = c0 + c1 * s;
        if c.w <= 0.01 {
            return out;
        }
        let ndc = c.xy / c.w;
        if any(abs(ndc) >= vec2f(1.0)) {
            return out;
        }
        let q = vec2f(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let z = far_of(textureLoad(depth, vec2i(q * water.size.xy), 0));
        let ray = far_of(c.z / c.w);
        // (as thick as the step went into the picture and a little more)
        let thick = 0.35 + 1.5 * abs(c1.w) * (s - s0) + 0.02 * ray;
        if z < ray - 0.02 && z > ray - thick {
            // between the last step and this one
            var lo = s0;
            var hi = s;
            for (var k = 0u; k < 5u; k++) {
                let m = 0.5 * (lo + hi);
                let cm = c0 + c1 * m;
                let nm = cm.xy / cm.w;
                let zm = far_of(textureLoad(depth, vec2i(vec2f(nm.x * 0.5 + 0.5, 0.5 - nm.y * 0.5) * water.size.xy), 0));
                if zm < far_of(cm.z / cm.w) {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            let ce = c0 + c1 * hi;
            let ne = ce.xy / ce.w;
            let uv = vec2f(ne.x * 0.5 + 0.5, 0.5 - ne.y * 0.5);
            let e = 1.0 - abs(ne);
            out.c = textureSampleLevel(under, clamp_smp, uv, 0.0).xyz;
            out.a = smoothstep(0.0, 0.10, min(e.x, e.y));
            return out;
        }
        s0 = s;
        s *= grow;
    }
    return out;
}

// a height of the waves' tile, `k` of it a metre, turned
fn foam_tap(p: vec2f, k: f32, turn: vec2f, dx: vec2f, dz: vec2f) -> f32 {
    let m = mat2x2f(turn.x, -turn.y, turn.y, turn.x) * k;
    return textureSampleGrad(wave_map, wave_smp, m * p, m * dx, m * dz).w;
}

// the foam at a place that goes with the current: threads around holes (where the tiles' heights pass their middle), and where there is much of it
// a cover with holes; blurred: how many pixels wide the threads are not any more, for either tile (0 .. 1)
fn foam_lace(p: vec2f, m: f32, blurred: vec2f, dx: vec2f, dz: vec2f) -> f32 {
    let spots = foam_tap(p, 0.083, vec2f(0.8, 0.6), dx, dz);
    let h1 = foam_tap(p, 0.37, vec2f(0.28, 0.96), dx, dz);
    let h2 = foam_tap(p, 0.94, vec2f(0.96, -0.28), dx, dz);
    // (0.54, 0.5, 0.7: their means, what is left of them far away)
    let n1 = mix(1.0 - min(abs(h1 - 0.5) * 3.4, 1.0), 0.54, blurred.x);
    let n2 = mix(1.0 - min(abs(h2 - 0.5) * 3.0 + 0.12, 1.0), 0.50, blurred.y);
    let net = mix(max(n1, n2), 0.70, blurred.y);
    let soft = 0.11 * max(blurred.x, blurred.y);
    let thread = smoothstep(0.78 - 0.42 * m - soft, 0.98 - 0.22 * m + soft, 0.42 * spots + 0.58 * net) * min(0.26 + 0.85 * m, 1.0);
    let cover = smoothstep(1.02 - 0.62 * m, 1.42 - 0.62 * m, 0.40 * spots + 0.45 * h1 + 0.25 * h2 + 0.30 * net);
    return 1.0 - (1.0 - thread) * (1.0 - cover);
}

// the foam's pattern: 0 .. 1 where there is so much of it (0 .. 1.5)
fn foam_at(p: vec2f, flow: vec2f, much: f32, dx: vec2f, dz: vec2f) -> f32 {
    if much <= 0.004 {
        return 0.0;
    }
    let a = water.absorb.w;
    let b = fract(a + 0.5);
    let ka = 1.0 - abs(2.0 * a - 1.0);
    let m = min(much, 1.5);
    let texels = log2(max(max(length(dx), length(dz)) * 256.0, 1.0e-4)) + log2(vec2f(0.37, 0.94));
    let blurred = smoothstep(vec2f(1.5), vec2f(4.5), texels);
    let fa = foam_lace(p - flow * ((a - 0.5) * water.body.w), m, blurred, dx, dz);
    let fb = foam_lace(p - flow * ((b - 0.5) * water.body.w) + vec2f(5.3, 2.1), m, blurred, dx, dz);
    // (nothing of it at the edge of where there is some)
    return mix(fb, fa, ka) * smoothstep(0.0, 0.08, much);
}

fn sun_light(p: vec3f) -> vec3f {
    return water.sun.xyz * cloud_shadow(p);
}

@fragment
fn fs_water(f: WaterOut) -> @location(0) vec4f {
    let at = vec2i(f.position.xy);
    let d0 = textureLoad(depth, at, 0);
    let dx = dpdx(f.p.xz);
    let dz = dpdy(f.p.xz);
    let uv = (f.p.xz - water.map.xy) * water.map.zw;
    let cell = textureSampleLevel(flow_map, clamp_smp, uv, 0.0);
    if d0 > f.position.z || cell.w < 0.25 || dry_at(f.p) {
        discard;
    }
    var v = f.p - air.eye.xyz;
    if air.on.y != 0.0 {
        v = air.fwd.xyz * dot(v, air.fwd.xyz);
    }
    let len = max(length(v), 1e-3);
    v = v / len;
    let below = v.y > 0.0;
    let kind = kind_at(uv);
    let w = waves_at(f.p.xz, cell.xy, dx, dz, kind.motion);
    // (shallow water at the bank lies calmer)
    let still = air_place(f.position.xy, far_of(d0));
    let deep0 = max(f.p.y - still.y, 0.0);
    // (what stands or swims in deep water is no bank: there the map says how deep it is)
    let ground = cell.w - 1.0;
    let calm = smoothstep(0.0, 0.45, mix(deep0, ground, smoothstep(0.3, 0.7, ground - deep0)));
    let g = w.g * mix(0.35, 1.0, calm);
    var n = normalize(vec3f(-g.x, 1.0, -g.y));
    var rough = water.sun.w + w.v;
    // (GAME2, the region) wide water: the wind's patches; seen from far or towards the sun it would be one even plate
    let wide = air.body.w * max(1.0 - kind.glitter, 0.65);
    var patches = 1.0;
    if wide > 0.0 {
        let gust = body_gusts(f.p.xz);
        rough = rough * mix(1.0, gust, wide);
        patches = mix(1.0, 0.40 + 0.55 * gust, wide);
    }
    // ---- the bed through the water: the waves move it, less the shallower it is
    let clip = water.now * vec4f(f.p, 1.0);
    let push = -n.xz * min(0.55 * deep0, 0.9);
    let moved = water.now * vec4f(f.p + vec3f(push.x, 0.0, push.y), 1.0);
    var q = f.position.xy * water.size.zw + (moved.xy / moved.w - clip.xy / clip.w) * vec2f(0.5, -0.5);
    q = clamp(q, water.size.zw, 1.0 - water.size.zw);
    var bed = air_place(q * water.size.xy, far_of(textureLoad(depth, vec2i(q * water.size.xy), 0)));
    var dq = textureLoad(depth, vec2i(q * water.size.xy), 0);
    if bed.y > f.p.y - 0.01 || dq > f.position.z {
        q = f.position.xy * water.size.zw;
        bed = still;
        dq = d0;
    }
    let behind = textureSampleLevel(under, clamp_smp, q, 0.0).xyz;
    let own = textureLoad(under, at, 0).xyz;
    let c = clamp(abs(v.y), 0.0, 1.0);
    if below {
        // from under the surface: the world above through the waves, the rest is the water's (fs_under)
        let k = 0.02 + 0.98 * pow(1.0 - clamp(1.6 * c, 0.0, 1.0), 4.0);
        let light = kind.body * (water.sky.xyz + water.sun.xyz * max(air.sun.y, 0.0));
        return vec4f(mix(behind, light, k), 1.0);
    }
    var deep = max(f.p.y - bed.y, 0.0);
    if dq <= 0.0 {
        deep = 30.0;
    }
    // (the ray bends down where it goes in: 1.33)
    let way = deep / sqrt(1.0 - (1.0 - c * c) * 0.565);
    let left = exp(-kind.absorb * (way + 1.15 * deep));
    // ---- the air before the surface
    let over = air_seen(f.position.xy, f.position.z);
    let lit = sun_light(f.p);
    let ms = max(air.sun.y, 0.0);
    // the skyline towards the sun: no sun on the water behind the wood
    let high = skyline(uv, air.sun.xz);
    let open = smoothstep(high - 0.05, high + 0.09, air.sun.y);
    let down = water.sky.xyz * 0.9 + lit * (ms * open);
    // (a wave's side towards the sun lets more light in: from above, where little is mirrored, one sees the waves by that)
    let lean = clamp(1.0 + 1.9 * dot(n.xz, air.sun.xz) * open + 0.5 * dot(n.xz, -v.xz), 0.55, 1.7);
    let body = kind.body * down * lean * (vec3f(1.0) - exp(-kind.absorb * (way + deep)));
    // ---- the mirrored world.  (A rough surface seen flat shows more of what stands higher: the slopes turned away are hidden)
    let s = sqrt(rough);
    let fres = 0.02 + 0.98 * pow(1.0 - c, 5.0 * exp(-2.69 * s)) / (1.0 + 22.7 * s * sqrt(s));
    var r = reflect(v, n);
    r.y = max(abs(r.y), 0.01) + 0.55 * s * (1.0 - c);
    r = normalize(r);
    let noise = air_turn(floor(f.position.xy));
    let nu = dot(r, air.sun.xyz);
    var see: Mirror;
    see.a = 0.0;
    see.c = vec3f(0.0);
    if water.sky.w > 0.0 && fres > 0.012 {
        see = mirror(f.p + vec3f(0.0, 0.01, 0.0), r, noise);
    }
    var seen = see.c;
    if see.a < 1.0 {
        let line = skyline(uv, r.xz);
        let wood = 1.0 - smoothstep(line - 0.03 - s, line + 0.03 + s, r.y);
        // (its light: the sky's, and the sun's where it stands behind the eye)
        let face = 0.5 - 0.5 * dot(normalize(r.xz), normalize(air.sun.xz + vec2f(1e-5)));
        let tree = water.wood.xyz * (water.sky.xyz * 0.55 + water.sun.xyz * (0.35 * face));
        var sky = sky_at(r, nu);
        if wood < 0.98 && air.body.w > 0.0 {
            // (GAME2, the region)
            let cl = body_mirror(f.p, r, nu);
            sky = sky * (1.0 - cl.w) + cl.xyz;
        } else if wood < 0.98 {
            let cl = clouds_at(r, nu, noise);
            if cl.c.w > 0.0 {
                let a = air_haze(air.eye.w, air.eye.w + air.sun_h.z, cl.way, nu);
                sky = sky * (1.0 - cl.c.w) + cl.c.xyz * a.t + a.s * cl.c.w;
            }
        }
        seen = mix(mix(sky, tree, wood), see.c, see.a);
    }
    // (GAME2, the region) clouds between the eye and the water cover what it mirrors, too
    if air.body.w > 0.0 {
        let cl = body_over(f.position.xy, len);
        seen = seen * (1.0 - cl.c.w) + cl.c.xyz;
    }
    // ---- the sun on the waves: as many of its slopes as throw it into the eye (Ross, Dion, Potvin 2005)
    let half = normalize(air.sun.xyz - v);
    let zeta = half.xz / max(half.y, 0.05) + g;
    let var2 = max(2.0 * (rough + 0.0012), 1e-4);
    let many = exp(-dot(zeta, zeta) / var2) / (AIR_PI * var2);
    let hf = 0.02 + 0.98 * pow(1.0 - clamp(dot(half, -v), 0.0, 1.0), 5.0);
    var glint = min(many * hf / (4.0 * max(c, 0.12) * half.y * half.y * half.y * half.y), 60.0);
    // (toned down: as its darker places are, the brightest no brighter than some foam)
    glint = kind.glitter * glint / (1.0 + (1.0 - kind.glitter) * 1.6 * glint);
    if wide > 0.0 {
        // (and never brighter than a white wall in the sun)
        glint = glint * patches / (1.0 + 7.0 * wide * glint);
    }
    let spark = lit * open * (1.0 - 0.8 * see.a) * glint * AIR_PI * smoothstep(0.0, 0.04, air.sun.y);
    // ---- foam
    let lap = (1.0 - smoothstep(0.02, 0.16, deep0)) * smoothstep(0.0, 0.02, deep0);
    let much = (cell.z + 0.45 * lap * (0.4 + length(cell.xy))) * water.waves.z + w.foam;
    let foam = foam_at(f.p.xz, cell.xy, much, dx, dz);
    let white = vec3f(0.62, 0.64, 0.63) * (water.sky.xyz * 0.9 + lit * (ms * open));
    // ---- together.  (`behind` has the air up to the bed already: what it added stays on top)
    let through = max(behind - over.s, vec3f(0.0)) * left + body * over.t;
    var out = through * (1.0 - fres) + seen * fres + (over.s * (1.0 - fres)) + spark * over.t;
    out = mix(out, white * over.t + over.s, foam);
    // (the last finger's breadth: it runs out over the sand, which stays dark and wet)
    let rim = smoothstep(0.0, 0.05, deep0);
    out = mix(own * 0.72, out, rim);
    // (GAME2, the region) the largest sheet's edge
    if water.wood.w > 0.0 {
        let e = min(uv, 1.0 - uv);
        out = mix(own, out, smoothstep(0.0, water.wood.w, min(e.x, e.y)));
    }
    return vec4f(out, 1.0);
}

@fragment
fn fs_water_moved(f: WaterOut) -> @location(0) vec4f {
    let at = vec2i(f.position.xy);
    let d0 = textureLoad(depth, at, 0);
    let cell = textureSampleLevel(flow_map, clamp_smp, (f.p.xz - water.map.xy) * water.map.zw, 0.0);
    if d0 > f.position.z || cell.w < 0.25 || dry_at(f.p) {
        discard;
    }
    let bed = air_place(f.position.xy, far_of(d0));
    // (where the bed is seen through it the bed says where it was)
    if f.p.y - bed.y < 0.22 && d0 > 0.0 {
        discard;
    }
    let was = water.before * vec4f(f.p - vec3f(cell.x, 0.0, cell.y) * water.waves.w, 1.0);
    if !(was.w > 0.0) {
        discard;
    }
    let ndc = vec2f(f.position.x * water.size.z * 2.0 - 1.0, 1.0 - f.position.y * water.size.w * 2.0) - air.lens.zw;
    // (z 0: a thing that moves, not smoke before others: the history is not cut off at each frame, the waves stay as calm as the ground)
    return vec4f((was.xy / was.w - ndc) * vec2f(0.5, -0.5), 0.0, 1.0);
}

// the picture as it is
@fragment
fn fs_water_copy(@builtin(position) at: vec4f) -> @location(0) vec4f {
    return textureLoad(direct_img, vec2i(at.xy), 0);
}

// the eye under water: what the way to it takes and adds (premultiplied)
@fragment
fn fs_under(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let d = textureLoad(depth, vec2i(at.xy), 0);
    if air.on.z != 0.0 && d > 0.5 {
        discard;
    }
    let to = air_place(at.xy, min(far_of(d), 200.0));
    let v = to - air.eye.xyz;
    var len = max(length(v), 1e-3);
    // (up to the surface)
    let up = water.base.w - air.eye.y;
    if v.y > 0.0 {
        len = min(len, up * len / max(v.y, 1e-4));
    }
    let left = exp(-water.absorb.xyz * len);
    // (light comes from all around down there, three times what one sees of it from above, and goes out more slowly than a ray)
    let deep = 3.0 * exp(-0.6 * water.absorb.xyz * max(up, 0.0));
    let light = water.body.xyz * deep * (water.sky.xyz + water.sun.xyz * max(air.sun.y, 0.0));
    let a = 1.0 - dot(left, vec3f(1.0 / 3.0));
    // (brighter upwards)
    return vec4f(light * (1.0 + 0.45 * v.y / max(length(v), 1e-3)) * (vec3f(1.0) - left), a);
}
