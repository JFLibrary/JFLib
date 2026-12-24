// ---------------------------------------------------------------- clouds with a body (GAME2, the region; air_body.rs, docs/RENDER3D.md "Wolken mit Körper")
//
// Appended after air.wgsl (lib.rs AIR_WGSL, WATER_WGSL).
//
// The field.  A map (air_noise, layer 1: air_cloud.wgsl body_map) says how high the clouds stand over their flat base at each place, below 0 how far
// beside one lies; heaps from a tile of 3D noise (cloud_shape: x, y round billows in two sizes, z a soft swell, w finer billows) raise and lower that surface.
// So a place has a number of metres under or outside the cloud's skin (body_at): a ray strides as far as it surely meets nothing, and between two of its
// places the number goes evenly: the cloud's edge lies where it passes 0, whatever the steps are.  No layers, no stripes.
//
// The picture (air_trace.wgsl) is drawn at half the size without the depth buffer, as if nothing stood before the clouds, with how far away they begin and
// lie in the mean; body_over lays it over a pixel by how far away that is.  What stands before the clouds never cuts holes into their image.

@group(1) @binding(11) var cloud_shape: texture_3d<f32>;
// the clouds' image: light and cover (premultiplied); where they begin and lie in the mean, both times the cover, frames in the mean
@group(1) @binding(12) var body_c: texture_2d<f32>;
@group(1) @binding(13) var body_w: texture_2d<f32>;

// the piece of a ray that lies under a level: a: how high it starts over it, dy: how it climbs, r2: how the round earth falls away under it (1/m).
// From, to; never: from above to
fn body_under(a: f32, dy: f32, r2: f32) -> vec2f {
    let disc = dy * dy - 4.0 * r2 * a;
    if a <= 0.0 {
        let q = sqrt(max(disc, 0.0));
        if dy > 0.0 {
            return vec2f(0.0, -2.0 * a / max(dy + q, 1e-9));
        }
        return vec2f(0.0, (q - dy) / (2.0 * r2));
    }
    if dy >= 0.0 {
        return vec2f(1.0, 0.0);
    }
    if disc <= 0.0 {
        return vec2f(1.0, 0.0);
    }
    let q = sqrt(disc);
    return vec2f(2.0 * a / (q - dy), (q - dy) / (2.0 * r2));
}

struct BodyAt {
    // metres under the cloud's skin (below 0: outside), about; the cloud's top here over the base without its heaps
    d: f32,
    top: f32,
    heavy: f32,
    // how far the place lies in a crease between its heaps (0) or on one of them (1)
    crest: f32,
}

// the field at the place q (x, z relative to the origin), y over the base; wide: how wide a look is (m); fine: how much of the finest billows count
fn body_at(q: vec2f, y: f32, wide: f32, fine: f32) -> BodyAt {
    var o: BodyAt;
    let m = body_map(q, clamp(log2(max(wide * air.body.x * 512.0, 1.0)), 0.0, 3.0));
    o.top = m.x;
    o.heavy = m.y;
    let room = (m.x - y) * m.w;
    // (large clouds have large heads)
    let amp = air.body_m.z * clamp(90.0 + 0.24 * max(m.x, 0.0), 90.0, 380.0);
    o.crest = 0.5;
    if room < -0.80 * amp || y < -70.0 {
        o.d = min(room + 0.70 * amp, -1.0);
        return o;
    }
    let p = vec3f(q.x, y, q.y) * air.body_n.x + air.body_n.yzw;
    let lod = log2(max(wide * air.body_n.x * 128.0, 1.0));
    let s = textureSampleLevel(cloud_shape, air_rep, p, lod);
    let heaps = 0.50 * s.x + 0.33 * s.y + 0.17 * s.w;
    // (above the skin less than under it: few loose tufts)
    var d = room + (heaps - 0.5) * amp * select(2.6, 2.0, room < 0.0);
    o.crest = heaps + 0.35 * (s.w - 0.5);
    // (at the base the billows are torn off: a flat, slightly swelling floor)
    var floor_at = (s.z - 0.35) * 60.0 + (s.y - 0.5) * 50.0;
    if fine > 0.0 && min(abs(d), abs(y - floor_at)) < 130.0 {
        let t = textureSampleLevel(cloud_shape, air_rep, p.zxy * 5.3 + 0.37 + (s.yzx - 0.5) * 0.55, lod + 2.4);
        let small = 0.50 * t.x + 0.30 * t.y + 0.20 * t.w - 0.5;
        d += small * (165.0 * min(fine, 1.0) * min(air.body_m.z, 1.0));
        floor_at -= small * 80.0;
        o.crest += 0.55 * small;
        // (and close by the wisps on those)
        if fine > 1.0 {
            let u = textureSampleLevel(cloud_shape, air_rep, p.yzx * 23.0 + 0.71 + (t.zxy - 0.5) * 0.8, lod + 4.5);
            let wisps = 0.45 * u.x + 0.33 * u.y + 0.22 * u.w - 0.5;
            d += wisps * (95.0 * (fine - 1.0));
            o.crest += 0.5 * (fine - 1.0) * wisps;
        }
    }
    o.d = min(d, 1.4 * (y - floor_at));
    return o;
}

// how much cloud lies towards the sun before a place (its optical depth)
fn body_sun(q: vec2f, y: f32, wide: f32) -> f32 {
    let n = u32(air.body_l.z);
    var t0 = 0.0;
    var len = 38.0;
    var sum = 0.0;
    for (var i = 0u; i < n; i++) {
        let t = t0 + 0.5 * len;
        let h = y + air.sun.y * t;
        if h > air.cloud.y * 1.25 {
            break;
        }
        let a = body_at(q + air.sun.xz * t, h, max(wide, 0.35 * len), 0.0);
        sum += len * clamp(a.d / (30.0 + 0.4 * len) + 0.15, 0.0, 1.0);
        t0 += len;
        len *= 2.15;
    }
    return sum * air.body_l.x;
}

// the light a place in the cloud throws along the ray: tau: the cloud towards the sun; f: the phase function's three orders (body_phase)
fn body_light(tau: f32, y: f32, top: f32, heavy: f32, crest: f32, f: vec3f) -> vec3f {
    // (light scattered many times in a cloud comes farther and from all sides: Wrenninge's orders, each deeper, weaker and rounder)
    // (deep inside it is white all round, only dimmer)
    let sun = f.x * exp(-tau) + f.y * exp(-0.30 * tau) + f.z * (0.80 * exp(-0.075 * tau) + 0.34 * exp(-0.012 * tau));
    let under = max(top - y, 0.0);
    let open = 0.36 + 0.64 * exp(-under / 230.0);
    let grey = dot(air.cloud_sky.xyz, vec3f(0.30, 0.45, 0.25));
    let above = mix(vec3f(grey), air.cloud_sky.xyz, 0.35 + 0.65 * open);
    let near = exp(-max(y, 0.0) / 260.0);
    // (between the heaps less of the sky is seen)
    let around = clamp(0.28 + 1.44 * crest, 0.30, 1.35);
    return air.cloud_sun.xyz * (sun * mix(1.0, around, 0.75)) + (above * open + air.cloud_land.xyz * (0.60 * near)) * (around * (1.0 - 0.35 * heavy * (1.0 - open)));
}

fn body_phase(nu: f32) -> vec3f {
    // (its peak towards the sun cut: every edge would have a white line)
    let one = 0.72 * min(air_phase(nu, 0.72), 0.26) + 0.28 * air_phase(nu, -0.22);
    let two = 0.70 * air_phase(nu, 0.40) + 0.30 * air_phase(nu, -0.10);
    return vec3f(one, two * 0.68, 0.50 / (4.0 * AIR_PI)) * (4.0 * AIR_PI);
}

// what a ray meets of the clouds: light (premultiplied, through the air before them), cover; where they begin, where they lie in the mean
struct BodySeen {
    c: vec4f,
    front: f32,
    way: f32,
}

// the veil high above: ice clouds, drawn out into threads
//
// (in whole numbers of the map's square: it comes again with it, and another origin of the scene moves nothing)
fn body_veil(q: vec2f) -> f32 {
    let u = q * air.body.x + air.body.yz;
    let warp = textureSampleLevel(air_noise, air_rep, u.yx + 0.13, 0, 3.0).zx - 0.5;
    let banks = textureSampleLevel(air_noise, air_rep, vec2f(u.x, u.y - u.x) + warp * 0.12 + 0.7, 0, 0.0).z;
    let threads = textureSampleLevel(air_noise, air_rep, vec2f(u.x + u.y, 5.0 * u.y - 3.0 * u.x) + warp * vec2f(0.05, 0.20), 0, 0.0).y;
    let much = body_map(q, 1.0).z;
    return air.body_v.x * smoothstep(0.42, 1.25, banks * 0.72 + threads * 0.38 + (much - 0.5) * 0.7);
}

// how much rain falls at a place, y over the base (below 0): curtains under the heaviest clouds, slanting
//
// (wide: how long the piece of the ray is that this place stands for: no finer than that, or the few places would show as stripes)
fn body_rain(q: vec2f, y: f32, wide: f32) -> f32 {
    let lod = log2(max(wide * air.body.x * 512.0, 1.0));
    let p = q + vec2f(0.30, 0.14) * y;
    let much = smoothstep(0.34, 0.82, body_map(p, clamp(lod, 2.0, 5.0)).y);
    if much <= 0.0 {
        return 0.0;
    }
    let bands = textureSampleLevel(air_noise, air_rep, (p * air.body.x + air.body.yz) * 13.0, 0, clamp(lod + 3.7, 1.0, 8.0)).x;
    return much * (0.35 + 1.1 * bands) * smoothstep(120.0, -80.0, y);
}

fn body_trace(start: vec3f, d: vec3f, nu: f32, wide: f32, steps: u32) -> BodySeen {
    var o: BodySeen;
    o.c = vec4f(0.0);
    o.front = 0.0;
    o.way = 0.0;
    let flat = sqrt(max(1.0 - d.y * d.y, 0.0));
    let r2 = max(flat * flat * 7.8616352e-8, 1e-13);
    let y0 = start.y - air.cloud.x;
    let h0 = air.eye.w + (start.y - air.eye.y);
    let top = air.cloud.y * 1.25;
    let f = body_phase(nu);
    // ---- the ray's piece in the layer
    let ut = body_under(y0 - top, d.y, r2);
    let ub = body_under(y0 + 60.0, d.y, r2);
    var begin = ut.x;
    var until = ut.y;
    if ub.x <= ub.y {
        if ub.x > ut.x {
            until = min(until, ub.x);
        } else {
            begin = ub.y;
        }
    }
    let far = air.body_l.w;
    until = min(until, far);
    var sum = vec3f(0.0);
    var left = 1.0;
    var way = 0.0;
    var front = -1.0;
    if begin < until {
        var s0 = begin;
        var a = body_at(start.xz + d.xz * s0, y0 + s0 * (d.y + r2 * s0), s0 * wide, 2.0);
        var d0 = a.d;
        var s = s0;
        // (an eye within a cloud: light comes from everywhere)
        let glow = 1.0 + 0.9 * clamp(d0 / 160.0, 0.0, 1.0) * step(begin, 0.0);
        // (with fewer steps longer ones: as far, but coarser)
        let grow = 64.0 / f32(max(steps, 8u));
        // (steps since the skin: how far apart the places within a cloud lie must not hang on how many it took to get there, that would draw lines on it)
        var deep = 0u;
        var lamp = vec3f(0.0);
        for (var i = 0u; i < steps + steps / 4u; i++) {
            // ---- how far on: outside as far as surely nothing is met (the clouds' map falls by 0.6 m a metre beside them), inside in steps that grow
            let least = clamp(0.012 * s0, 11.0, max(24.0, 0.0055 * s0)) * (1.0 + 0.045 * f32(select(deep, i, d0 < 0.0)) * grow);
            var stride = least;
            if d0 < 0.0 {
                // (the same for all pixels: the skin is found exactly, so no steps show.  With a pixel's own noise a thin heap was met by some and missed by
                // others: dots, which in motion no mean over time takes away)
                stride = clamp(-(mix(0.45, 0.85, smoothstep(300.0, 1800.0, s0)) + 0.012 * f32(i) * grow) * d0, least, max(500.0, 0.15 * s0) * grow) * 0.85;
            }
            s = min(s0 + stride, until);
            let fine = 1.0 + clamp(1.6 - s * 0.0008, 0.0, 1.0);
            let look = max(s * wide, 0.22 * least * clamp(s * 0.0005, 0.25, 1.0));
            a = body_at(start.xz + d.xz * s, y0 + s * (d.y + r2 * s), look, fine);
            if d0 < 0.0 && a.d < 0.0 && max(d0, a.d) > -0.45 * (s - s0) {
                // past the skin so closely that a heap may stand between: a look at the middle
                let sm = 0.5 * (s0 + s);
                let m = body_at(start.xz + d.xz * sm, y0 + sm * (d.y + r2 * sm), look, fine);
                if m.d > a.d {
                    s = sm;
                    a = m;
                }
            }
            deep = select(deep + 1u, 0u, d0 < 0.0);
            if d0 < 0.0 && a.d > 0.0 {
                // through the skin: back to where that was, to a few metres
                for (var k = 0u; k < 3u; k++) {
                    if a.d < 0.0015 * s + 2.0 {
                        break;
                    }
                    let sm = mix(s0, s, clamp(-d0 / (a.d - d0), 0.12, 0.88));
                    let m = body_at(start.xz + d.xz * sm, y0 + sm * (d.y + r2 * sm), look, fine);
                    if m.d > 0.0 {
                        s = sm;
                        a = m;
                    } else {
                        s0 = sm;
                        d0 = m.d;
                    }
                }
            }
            if d0 > 0.0 || a.d > 0.0 {
                let soft = air.body_m.w;
                let much = cloud_mean(d0 / soft, a.d / soft);
                // (where in this piece the light comes from: behind the skin)
                var at = mix(s0, s, 0.5);
                if d0 < 0.0 {
                    at = mix(s0, s, clamp(-d0 / max(a.d - d0, 1e-3) + 0.25, 0.0, 1.0));
                }
                let thin = 1.0 - smoothstep(0.72 * far, far, at);
                let here = left * (1.0 - exp(-air.body_l.x * thin * much * (s - s0)));
                let ya = y0 + at * (d.y + r2 * at);
                // (what is hardly there takes the light of what came before it)
                if here > 0.02 || front < 0.0 {
                    lamp = glow * body_light(body_sun(start.xz + d.xz * at, ya, at * wide), ya, a.top, a.heavy, a.crest, f);
                }
                sum += here * lamp;
                way += here * at;
                left -= here;
                if front < 0.0 {
                    front = at;
                }
                if left < 0.05 {
                    break;
                }
            }
            s0 = s;
            d0 = a.d;
            if s >= until {
                break;
            }
        }
    }
    var cover = 1.0 - left;
    if left < 0.05 {
        // (what a few more steps would have added)
        sum = sum / cover;
        way = way / cover;
        cover = 1.0;
        left = 0.0;
    }
    var lit = vec3f(0.0);
    if cover > 0.0 {
        let mean = way / cover;
        let a = air_haze(h0, h0 + mean * (d.y + r2 * mean), mean, nu);
        lit = sum * a.t + a.s * cover;
        o.front = max(front, 0.0);
        o.way = mean;
    }
    // ---- the rain under them: before the clouds for an eye below their base, behind them for one above
    if air.body_v.w > 0.0 {
        let land = air.eye.y - air.eye.w - air.cloud.x;
        var low = max(ub.x, 0.0);
        var high = min(ub.y, 0.6 * far);
        let g = body_under(y0 - land, d.y, r2);
        if g.x <= g.y {
            high = min(high, g.x);
        }
        if low < high {
            const N = 24u;
            var depth = 0.0;
            var mid = 0.0;
            for (var i = 0u; i < N; i++) {
                // (along a flat view ever longer steps, down through them even ones)
                let x = (f32(i) + 0.5) / f32(N);
                var s = low + (high - low) * x;
                var part = (high - low) / f32(N);
                if high > 6000.0 && y0 < 0.0 {
                    s = low + (high - low) * x * x;
                    part *= 2.0 * x;
                }
                let here = body_rain(start.xz + d.xz * s, y0 + s * (d.y + r2 * s), part * flat) * part;
                depth += here;
                mid += here * s;
            }
            if depth > 0.0 {
                mid = mid / depth;
                let a = air_haze(h0, h0 + mid * (d.y + r2 * mid), mid, nu);
                let part = 1.0 - exp(-air.body_v.w * depth);
                let c = (air.cloud_sky.xyz * 0.42 + air.cloud_land.xyz * 0.30 + air.cloud_sun.xyz * 0.05) * part * a.t + a.s * part;
                let all = 1.0 - left * (1.0 - part);
                if y0 < 0.0 {
                    lit = lit * (1.0 - part) + c;
                    o.way = mix(o.way * cover, mid, part) / all;
                    o.front = min(select(low, o.front, cover > 0.0), low + 0.3 * (mid - low));
                } else {
                    lit += left * c;
                    o.way = (o.way * cover + mid * (all - cover)) / all;
                }
                cover = all;
                left = 1.0 - all;
            }
        }
    }
    // ---- the veil: behind the clouds for an eye below it, before them for one above
    if air.body_v.x > 0.0 {
        let uv = body_under(y0 - air.body_v.y, d.y, r2);
        var sv = uv.y;
        if y0 > air.body_v.y {
            sv = uv.x;
        }
        if uv.x <= uv.y && sv < 2.0e5 {
            let thin = 1.0 - smoothstep(6.0e4, 1.6e5, sv);
            let av = body_veil(start.xz + d.xz * sv) * thin;
            let a = air_haze(h0, h0 + air.body_v.y - y0, sv, nu);
            let c = (air.cloud_sun.xyz * (0.55 * f.y + 0.10 * f.x) + air.cloud_sky.xyz) * av * a.t + a.s * av;
            if y0 > air.body_v.y {
                lit = lit * (1.0 - av) + c;
            } else {
                lit += left * c;
            }
            if av > 0.0 && (cover <= 0.0 || y0 > air.body_v.y) {
                o.front = min(sv, 6.0e4);
            }
            let all = 1.0 - left * (1.0 - av);
            if all > 0.0 {
                o.way = (o.way * cover + min(sv, 6.0e4) * (all - cover)) / all;
            }
            cover = all;
        }
    }
    o.c = vec4f(lit, cover);
    return o;
}

// the clouds' image over a pixel that shows something `dist` metres away: light and cover, premultiplied; w: how far the clouds are
struct BodyOver {
    c: vec4f,
    way: f32,
}

fn body_over(at: vec2f, dist: f32) -> BodyOver {
    let ndc = vec2f(at.x * air.right.w * 2.0 - 1.0, 1.0 - at.y * air.up.w * 2.0) - air.lens.zw;
    let uv = vec2f(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    var o: BodyOver;
    o.c = textureSampleLevel(body_c, air_smp, uv, 0.0);
    o.way = 1e9;
    if o.c.w <= 0.0005 {
        o.c = vec4f(0.0);
        return o;
    }
    let w = textureSampleLevel(body_w, air_smp, uv, 0.0).xy / o.c.w;
    o.way = w.y;
    // (a thing within the cloud: as much of it as lies before the thing)
    if dist < 1e8 {
        let part = clamp((dist - w.x) / max(2.0 * (w.y - w.x), 60.0), 0.0, 1.0);
        o.c = o.c * part;
    }
    return o;
}

// the same clouds along r from p, as water shows them: fewer steps, no fine billows
fn body_mirror(p: vec3f, r: vec3f, nu: f32) -> vec4f {
    return body_trace(p, r, nu, 0.012, 14u).c;
}

// ---------------------------------------------------------------- a pixel

// stars along d: points in the cells of a grid on a cube around the eye
fn stars_at(d: vec3f) -> f32 {
    let m = abs(d);
    var u = d.xy / m.z;
    var side = 1.0 + step(0.0, d.z);
    if m.x >= m.y && m.x >= m.z {
        u = d.zy / m.x;
        side = 3.0 + step(0.0, d.x);
    } else if m.y >= m.z {
        u = d.xz / m.y;
        side = 5.0 + step(0.0, d.y);
    }
    let g = u * 110.0;
    let i = floor(g);
    var h = (u32(i32(i.x) + 512) * 0x9E3779B1u) ^ (u32(i32(i.y) + 512) * 0x85EBCA77u) ^ (u32(side) * 0xC2B2AE3Du);
    h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
    h = (h ^ (h >> 12u)) * 0x297A2D39u;
    h = h ^ (h >> 15u);
    // (few bright ones, many faint)
    let much = f32(h & 1023u) / 1023.0;
    let at = vec2f(f32((h >> 10u) & 255u), f32((h >> 18u) & 255u)) / 255.0 * 0.7 + 0.15;
    let off = length((g - i - at) / 110.0) / max(air.fwd.w * 1.1, 0.0009);
    return (pow(much, 40.0) * 3.0 + pow(much, 9.0) * 0.30) * exp(-off * off);
}

// air_pixel with clouds that have a body, stars and a moon
fn air_pixel_body(at: vec2f, d: f32) -> AirWay {
    let noise = air_turn(floor(at));
    var w: AirWay;
    if air.on.z != 0.0 {
        if d > 0.5 {
            w.s = vec3f(0.0);
            w.t = vec3f(1.0);
            return w;
        }
    }
    let sky = d <= 0.0;
    var z = 1.0;
    if !sky {
        if air.on.y != 0.0 {
            z = (d - air.lens.x) / air.lens.y;
        } else {
            z = air.lens.y / (d - air.lens.x);
        }
    }
    var start = air.eye.xyz;
    var to = air_place(at, z);
    if air.on.y != 0.0 {
        start = to - air.fwd.xyz * z;
        if sky {
            to = start + air.fwd.xyz;
        }
    }
    let v = to - start;
    let len = max(length(v), 1e-4);
    let dir = v / len;
    let nu = dot(dir, air.sun.xyz);
    let h0 = air.eye.w + (start.y - air.eye.y);
    var far = len;
    var over: BodyOver;
    if sky {
        var l = sky_at(dir, nu);
        let rim = air.sun.w;
        if air.lit_haze.w > 0.0 && dir.y > -sin(air.haze.w) {
            let off = acos(clamp(nu, -1.0, 1.0));
            let disc = 1.0 - smoothstep(rim - air.fwd.w, rim + air.fwd.w, off);
            if disc > 0.0 {
                let x = min(off / max(rim, 1e-5), 1.0);
                var face = 0.4 + 0.6 * sqrt(max(1.0 - x * x, 0.0));
                if air.night.y > 0.0 {
                    // (a moon: even, with its dark seas)
                    let q = (dir - air.sun.xyz * nu) / max(rim, 1e-5);
                    let seas = textureSampleLevel(air_noise, air_rep, vec2f(q.x + q.z, q.y) * 0.11 + 0.31, 0, 2.0).x;
                    face = mix(face, 0.95 - 0.45 * smoothstep(0.45, 0.8, seas), air.night.y);
                }
                l += sun_disc(dir.y) * (disc * face);
            }
        }
        if air.night.x > 0.0 && dir.y > 0.0 {
            l += vec3f(0.85, 0.93, 1.0) * (air.night.x * stars_at(dir) * smoothstep(0.02, 0.35, dir.y));
        }
        w.s = l;
        w.t = vec3f(0.0);
        far = 1.0e5;
        if dir.y < 0.0 {
            far = clamp(min(-h0 / dir.y, -3180000.0 * dir.y), 1.0, far);
        }
        over = body_over(at, 1e9);
    } else {
        w = air_haze(h0, h0 + v.y, len, nu);
        over = body_over(at, len);
    }
    var f: FogWay;
    f.s = vec3f(0.0);
    f.t = 1.0;
    f.way = 0.0;
    if air.fog.x > 0.0 {
        f = fog_way(start, dir, far, nu, noise);
    }
    // (the fog behind the clouds, for an eye above both, else before them)
    let behind = f.way > over.way;
    if !behind {
        w.s = w.s * (1.0 - over.c.w) + over.c.xyz;
        w.t = w.t * (1.0 - over.c.w);
    }
    if f.t < 1.0 {
        let a = air_haze(h0, h0 + dir.y * f.way, f.way, nu);
        let before = min(a.s, w.s);
        w.s = before + a.t * f.s + (w.s - before) * f.t;
        w.t = w.t * f.t;
    }
    if behind {
        w.s = w.s * (1.0 - over.c.w) + over.c.xyz;
        w.t = w.t * (1.0 - over.c.w);
    }
    return w;
}
