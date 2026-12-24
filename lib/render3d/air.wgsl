// ---------------------------------------------------------------- the air of a whole picture (engine wave 1; air.rs, docs/RENDER3D.md "Luft")
//
// Appended to hdr.wgsl, air_over.wgsl and air_cloud.wgsl (lib.rs AIR_WGSL).
//
// fs_sky: the sky around the eye into two small images, by the azimuth from the sun (u) and the height over or under the horizon (v,
//   finer near it; Hillaire 2020): the light of the molecules and all that was scattered more than once or thrown back by the land; and,
//   apart, what the haze scatters once without its phase function, which is so sharp towards the sun that it is applied per pixel (the
//   alpha: how much is left of its peak, the light thrown almost straight on, of which the haze takes more than of the rest).
//   Along each ray the sun's light comes from the table of the transmittance, the light scattered more than once from that of the
//   multiple scattering (both worked out by air.rs)
// fs_air: over the scene's image (premultiplied: what is added, and the mean of what the air takes): where nothing was drawn the sky,
//   the sun's disc, the clouds; elsewhere the air in front of what was drawn; the fog over both
// fs_compose_air: fs_compose (the direct and the ambient light with the occlusion) and the same in one pass, each colour taken as it is
// fs_final_air: fs_final with a pattern of half a code value's width added before the 8 bits: a sky's slow gradients without bands

@group(1) @binding(3) var<uniform> air: AirBlock;
@group(1) @binding(4) var air_noise: texture_2d_array<f32>;
@group(1) @binding(5) var air_rep: sampler;
@group(1) @binding(6) var air_smp: sampler;
// the sky's two images (fs_sky: the transmittance, the multiple scattering)
@group(1) @binding(7) var sky_a: texture_2d<f32>;
@group(1) @binding(8) var sky_b: texture_2d<f32>;
@group(1) @binding(9) var shaft_map: texture_depth_2d_array;
@group(1) @binding(10) var shaft_cmp: sampler_comparison;

// the earth's radius and the atmosphere's height over it (km), sqrt(Rt^2 - Rg^2) squared (air.rs)
const RG: f32 = 6360.0;
const TOP: f32 = 100.0;
const RIM2: f32 = 1282000.0;
const RIM: f32 = 1132.2544;
// the sun's disc for the light at sunset (radians)
const SUN_R: f32 = 0.00465;
const HALF_PI: f32 = 1.5707963267948966;

// the middle of the first and the last texel for 0 and 1
fn texel_uv(uv: vec2f, size: vec2f) -> vec2f {
    return (clamp(uv, vec2f(0.0), vec2f(1.0)) * (size - 1.0) + 0.5) / size;
}

// ---------------------------------------------------------------- the sky's table

// (air.rs height_at) the height of the point s along a ray from height h of cosine mu to the zenith
fn height_at(h: f32, mu: f32, s: f32) -> f32 {
    let q = h * (2.0 * RG + h) + s * (s + 2.0 * (RG + h) * mu);
    return q / (RG + sqrt(max(RG * RG + q, 0.0)));
}

fn to_top(h: f32, mu: f32) -> f32 {
    let b = (RG + h) * mu;
    let c = RIM2 - h * (2.0 * RG + h);
    let d = sqrt(b * b + c);
    if b > 0.0 {
        return c / (d + b);
    }
    return d - b;
}

// the sun's light at height h (its cosine there mu) against that above the atmosphere, its disc's share over the horizon counted
fn sun_at(h0: f32, mu: f32) -> vec3f {
    let h = clamp(h0, 0.0, TOP);
    let rho = sqrt(h * (2.0 * RG + h));
    let sh = RG / (RG + h);
    let seen = smoothstep(-sh * SUN_R, sh * SUN_R, mu + rho / (RG + h));
    if seen <= 0.0 {
        return vec3f(0.0);
    }
    let u = (to_top(h, mu) - (TOP - h)) / (rho + RIM - (TOP - h));
    let uv = texel_uv(vec2f(u, rho / RIM), vec2f(textureDimensions(sky_a)));
    return textureSampleLevel(sky_a, air_smp, uv, 0.0).xyz * seen;
}

fn multi_at(h: f32, mu: f32) -> vec3f {
    var u = 0.4 + 0.6 * sqrt(max(mu, 0.0));
    if mu < 0.0 {
        u = 0.4 * (1.0 - sqrt(min(-mu * 4.0, 1.0)));
    }
    let uv = texel_uv(vec2f(u, sqrt(clamp(h / TOP, 0.0, 1.0))), vec2f(textureDimensions(sky_b)));
    return textureSampleLevel(sky_b, air_smp, uv, 0.0).xyz;
}

struct SkyOut {
    @location(0) air: vec4f,
    @location(1) haze: vec4f,
}

@fragment
fn fs_sky(@builtin(position) at: vec4f) -> SkyOut {
    // the table's size comes with the block (the targets cannot be asked)
    let size = air.shafts.zw;
    let h0 = air.sky_ozone.w;
    let dip = air.haze.w;
    // the sun's azimuth: sin of half the angle between; the height: the square of the rows from the horizon on either side
    let c = (at.x - 0.5) / (size.x - 1.0);
    let cs = 1.0 - 2.0 * c * c;
    let half = 0.5 * size.y;
    var e = 0.0;
    if at.y < half {
        let x = (half - 0.5 - at.y) / (half - 1.0);
        e = x * x * (HALF_PI + dip) - dip;
    } else {
        let x = (at.y - 0.5 - half) / (half - 1.0);
        e = -x * x * (HALF_PI - dip) - dip;
    }
    let mu = sin(e);
    let ch = cos(e);
    let ms = air.sky_sun.w;
    let nu = ch * cs * sqrt(max(1.0 - ms * ms, 0.0)) + mu * ms;
    // to the land or the atmosphere's edge (the half of the image says which: at the horizon rounding would not)
    var far = to_top(h0, mu);
    let ground = at.y > half;
    if ground {
        let b = -(RG + h0) * mu;
        let q = h0 * (2.0 * RG + h0);
        far = q / (b + sqrt(max(b * b - q, 0.0)));
    }
    let pr = 3.0 / (16.0 * AIR_PI) * (1.0 + nu * nu);
    var t = vec3f(1.0);
    var a = vec3f(0.0);
    var m = vec3f(0.0);
    // (how much the haze's whole extinction leaves of the peak of its phase function: the mean along the ray)
    var seen = 0.0;
    var peak = 0.0;
    const N = 40u;
    for (var i = 0u; i < N; i++) {
        let x0 = f32(i) / f32(N);
        let x1 = f32(i + 1u) / f32(N);
        let s0 = far * x0 * x0;
        let s1 = far * x1 * x1;
        let s = 0.5 * (s0 + s1);
        let h = max(height_at(h0, mu, s), 0.0);
        let sr = air.sky_ray.xyz * exp(-h * air.sky_ray.w);
        let dm = exp(-h * air.sky_haze.z);
        let sm = air.sky_haze.x * dm * air.tint.xyz;
        let ext = max(sr + air.sky_haze.y * dm * air.tint.xyz + air.sky_ozone.xyz * max(1.0 - abs(h - 25.0) / 15.0, 0.0), vec3f(1e-9));
        let mus = ((RG + h0) * ms + s * nu) / (RG + h);
        let lit = sun_at(h, mus);
        let multi = multi_at(h, mus) * (1.0 + air.sky_land.w * nu);
        let taken = air_taken(ext * (s1 - s0));
        let part = t * taken / ext;
        a += part * (sr * (pr * lit + multi) + sm * multi);
        let here = part * sm * lit;
        m += here;
        let way = air.sky_haze.y * dm * (s1 - s0);
        peak += (here.x + here.y + here.z) * exp(-air.sky_haze.w * (seen + 0.5 * way + air.tint.w * dm));
        seen += way;
        t = t * (vec3f(1.0) - taken);
    }
    if ground {
        a += t * air.sky_land.xyz;
    }
    var out: SkyOut;
    out.air = vec4f(a * air.sky_sun.xyz, 1.0);
    out.haze = vec4f(m * air.sky_sun.xyz, peak / max(m.x + m.y + m.z, 1e-20));
    return out;
}

// the sky's light along d (a unit vector) from its table
fn sky_at(d: vec3f, nu: f32) -> vec3f {
    let size = vec2f(textureDimensions(sky_a));
    let l = sqrt(max(d.x * d.x + d.z * d.z, 1e-12));
    let cs = clamp(dot(d.xz, air.sun_h.xy) / l, -1.0, 1.0);
    let dip = air.haze.w;
    let e = asin(clamp(d.y, -1.0, 1.0)) + dip;
    let half = 0.5 * size.y;
    // (either half of the table on its own: the horizon stays sharp)
    var y = half - 0.5 - sqrt(clamp(e / (HALF_PI + dip), 0.0, 1.0)) * (half - 1.0);
    if e < 0.0 {
        y = half + 0.5 + sqrt(clamp(-e / (HALF_PI - dip), 0.0, 1.0)) * (half - 1.0);
    }
    let uv = vec2f((sqrt(0.5 - 0.5 * cs) * (size.x - 1.0) + 0.5) / size.x, y / size.y);
    let haze = textureSampleLevel(sky_b, air_smp, uv, 0.0);
    let rest = air_phase(nu, air.lit_ray.w);
    let sharp = max(air.lit.w * air_phase(nu, air.multi.w) - rest, 0.0);
    return textureSampleLevel(sky_a, air_smp, uv, 0.0).xyz + haze.xyz * (rest + sharp * haze.w);
}

// ---------------------------------------------------------------- the clouds

// how far along d (a unit vector) the layer `up` metres over the eye lies, over a round earth
fn cloud_way(up: f32, dy: f32) -> f32 {
    let r = 6360000.0;
    return 2.0 * up * r / (r * dy + sqrt(r * r * dy * dy + 2.0 * r * up));
}

// the clouds along d: their light with premultiplied alpha, as it is there, and how far they are (in xyz, w and the way)
struct Puffs {
    c: vec4f,
    way: f32,
}

// how much of the field over the cloud's edge is left at the share f of the thickness: wide and flat below, heaped above
fn cloud_edge(f: f32) -> f32 {
    return air.cloud.z + f * (0.16 + 0.26 * f);
}

// the mean of clamp(g, 0, 1) while g goes evenly from a to b
fn cloud_mean(a: f32, b: f32) -> f32 {
    let lo = clamp(a, 0.0, 1.0);
    let hi = clamp(b, 0.0, 1.0);
    if abs(b - a) < 1e-3 {
        return 0.5 * (lo + hi);
    }
    // (the integral of the clamp: g^2 / 2 up to 1, g - 1 / 2 beyond)
    let ia = 0.5 * lo * lo + max(a - 1.0, 0.0);
    let ib = 0.5 * hi * hi + max(b - 1.0, 0.0);
    return (ib - ia) / (b - a);
}

// cloud_puffs through a window (cloud_heap)
fn cloud_puffs_seen(q: vec2f, across: vec2f, along: vec2f) -> f32 {
    let k = air.cloud_n.x;
    return textureSampleGrad(air_noise, air_rep, q * k + air.cloud_n.yz, 0, across * k, along * k).x;
}

// the field at the share f of the layer along the ray (z; x, y: the place).  The finer heaps come from two planes of the noise, either
// leaning another way: they change with the height as they do across, and no edge stands straight up
//
// The layer is seen at a slant: from one step to the next the place moves far along the view and hardly across it.  What is finer than that
// on the way would show once for every step, one under the other, and fray the edges like a comb.  So the noise is read through a window as
// long as a step along the view (`along`, metres) and as wide as a pixel across (`across`): the sampler's anisotropic filter; the heaps, which
// cost twice as much, from a coarser level (`heaps`)
//
// least: below this the place cannot be in a cloud (the heaps add 0.22 at most): then without them
fn cloud_heap(d: vec3f, f: f32, across: vec2f, along: vec2f, heaps: f32, least: f32) -> vec3f {
    let q = air.eye.xz + d.xz * cloud_way(air.sun_h.z + f * air.cloud.y, d.y);
    let puffs = cloud_puffs_seen(q, across, along);
    if puffs + 0.22 < least {
        return vec3f(q, puffs - 0.22);
    }
    let w = (q * air.cloud_n.x + air.cloud_n.yz) * 4.0;
    let h = f * air.cloud.y * air.cloud_n.x * 4.0;
    let fine = textureSampleLevel(air_noise, air_rep, vec2f(w.x, 0.75 * w.y + h), 0, heaps).y
        + textureSampleLevel(air_noise, air_rep, vec2f(w.y + 0.37, h + 0.61 - 0.75 * w.x), 0, heaps).y;
    return vec3f(q, puffs + (fine - 1.0) * 0.22);
}

fn clouds_at(d: vec3f, nu: f32, noise: f32) -> Puffs {
    var out: Puffs;
    out.c = vec4f(0.0);
    out.way = 1.0;
    let n = u32(air.sun_h.w);
    let fade = smoothstep(0.004, 0.05, d.y);
    if n == 0u || fade == 0.0 {
        return out;
    }
    let thick = air.cloud.y;
    // a pixel's width on the layer, across the view and (longer: at a slant) along it
    let wide = cloud_way(air.sun_h.z + 0.4 * thick, d.y) * air.fwd.w;
    let low = max(d.y, 0.02);
    let steps = 1.0 / f32(n);
    let ahead = d.xz / max(length(d.xz), 1e-3);
    let across = vec2f(-ahead.y, ahead.x) * (1.5 * wide);
    let high = thick * steps;
    let shade = clamp(log2(max(0.5 * high / low * air.cloud_n.x * 512.0, 1.0)), 0.0, 4.0);
    let along = ahead * min(max(1.2 * high / low, 2.0 * wide / low), 4000.0);
    // (and the large tile, which hardly changes over the layer's thickness)
    let mid = air.eye.xz + d.xz * cloud_way(air.sun_h.z + 0.3 * thick, d.y);
    let heaps = clamp(log2(max(0.2 * length(along) * air.cloud_n.x * 2048.0, 1.0)), 0.0, 9.0);
    // most of the sky is clear: three coarse looks along the way tell where no cloud can be
    let large = cloud_large(mid);
    let coarse = clamp(log2(max(0.35 * thick / low * air.cloud_n.x * 512.0, 1.0)), 0.0, 5.0);
    var most = 0.0;
    for (var i = 0u; i < 3u; i++) {
        let f = 0.12 + 0.38 * f32(i);
        most = max(most, cloud_puffs(air.eye.xz + d.xz * cloud_way(air.sun_h.z + f * thick, d.y), coarse) - cloud_edge(f));
    }
    if most + large + 0.30 < 0.0 {
        return out;
    }
    // (the finest grain of the edge is the ray's own, one for all steps; as coarse as it is seen at a slant)
    let own_lod = clamp(log2(max(wide / low * air.cloud_n.x * 3584.0, 1.0)) + 0.4, 0.0, 9.0);
    let own = (textureSampleLevel(air_noise, air_rep, (mid * air.cloud_n.x + air.cloud_n.yz) * 7.0, 0, own_lod).y - 0.5) * 0.085 + large;
    // towards the sun by a part of the thickness: how much cloud lies before a point
    let lean = air.sun.xz / max(air.sun.y, 0.18) * (0.22 * thick);
    let glow = min(air_phase(nu, 0.55) * 4.0 * AIR_PI, 4.0);
    var sum = vec3f(0.0);
    var left = 1.0;
    var way = 0.0;
    // between two places along the ray the field goes evenly: no steps show, and the noise only moves the places a little
    var f0 = 0.0;
    var g0 = (cloud_heap(d, 0.0, across, along, heaps, cloud_edge(0.0) - own).z + own - cloud_edge(0.0)) * air.cloud.w;
    for (var i = 0u; i < n; i++) {
        let f1 = min((f32(i) + 0.75 + 0.5 * noise) * steps, 1.0);
        let h = cloud_heap(d, f1, across, along, heaps, cloud_edge(f1) - own);
        let g1 = (h.z + own - cloud_edge(f1)) * air.cloud.w;
        let dense = cloud_mean(g0, g1);
        if dense > 0.0 {
            let before = max(cloud_puffs(h.xy + lean, shade) + own - cloud_edge(f1 + 0.2), 0.0);
            let sun = exp(-before * air.cloud_sky.w);
            let light = air.cloud_sun.xyz * (sun * mix(1.0, glow, 0.2)) + mix(air.cloud_land.xyz, air.cloud_sky.xyz, 0.4 + 0.6 * f1);
            let here = left * (1.0 - exp(-dense * air.cloud_sun.w * thick * (f1 - f0) / max(d.y, 0.12)));
            sum += here * light;
            way += here * (f0 + f1);
            left = left - here;
            if left < 0.02 {
                break;
            }
        }
        f0 = f1;
        g0 = g1;
    }
    let a = 1.0 - left;
    if a > 0.0 {
        out.way = cloud_way(air.sun_h.z + 0.5 * way / a * thick, d.y);
        out.c = vec4f(sum, a) * fade;
    }
    return out;
}

// ---------------------------------------------------------------- the fog

// the sun at p through the cascades' maps: one comparison in the first that holds it
fn shaft(p: vec3f) -> f32 {
    let n = u32(air.shafts.x);
    let lo = 2.0 * air.shafts.y;
    for (var k = 0u; k < n; k++) {
        let c = air.cascades[k];
        let q = vec4f(p, 1.0);
        let s = vec3f(dot(c.u, q), dot(c.v, q), dot(c.d, q));
        if all(s.xy >= vec2f(lo)) && all(s.xy <= vec2f(1.0 - lo)) && s.z >= 0.0 && s.z <= 1.0 {
            return textureSampleCompareLevel(shaft_map, shaft_cmp, s.xy, k, s.z);
        }
    }
    return 1.0;
}

// the part of a ray (start, d a unit vector, from 0 to far) on which there may be fog: under five of its heights, within the width of its
// line; none: x not under y
fn fog_part(start: vec3f, d: vec3f, far: f32) -> vec2f {
    var part = vec2f(0.0, far);
    let over = 5.0 / air.fog.z - (start.y - air.fog.y);
    if over < 0.0 {
        if d.y >= 0.0 {
            return vec2f(1.0, 0.0);
        }
        part.x = over / d.y;
    } else if d.y > 1e-5 {
        part.y = min(far, over / d.y);
    }
    if air.fog_w.y > 0.0 {
        // in the line's own directions, along it and across: the way through a box of its length and width
        let l = air.fog_a.zw * sqrt(air.fog_w.x);
        let v = start.xz - air.fog_a.xy;
        let p = vec2f(dot(v, l), v.y * l.x - v.x * l.y);
        let w = vec2f(dot(d.xz, l), d.z * l.x - d.x * l.y);
        let g = select(w, vec2f(1e-6), abs(w) < vec2f(1e-6));
        let width = 1.0 / air.fog_w.y;
        let a = (vec2f(-width) - p) / g;
        let b = (vec2f(inverseSqrt(air.fog_w.x) + width, width) - p) / g;
        let lo = min(a, b);
        let hi = max(a, b);
        part = vec2f(max(part.x, max(lo.x, lo.y)), min(part.y, min(hi.x, hi.y)));
    }
    return part;
}

// the light of the fog on a way, what it leaves of the light behind it, how far away it is in the mean (by what it adds)
struct FogWay {
    s: vec3f,
    t: f32,
    way: f32,
}

// the fog along d (a unit vector) from `start`, len metres, in steps that grow with the way: its banks and the shafts of light between
// what stands in it
fn fog_way(start: vec3f, d: vec3f, len: f32, nu: f32, noise: f32) -> FogWay {
    var w: FogWay;
    w.s = vec3f(0.0);
    w.t = 1.0;
    w.way = 0.0;
    let part = fog_part(start, d, len);
    if part.x >= part.y {
        return w;
    }
    let y0 = start.y - air.fog.y;
    let thin = air.fog.z;
    let low = -0.69 / thin;
    let whole = air.fog.x * air_mean(max(y0 + d.y * part.x, low), max(y0 + d.y * part.y, low), thin);
    if whole * (part.y - part.x) < 0.0005 {
        return w;
    }
    let n = u32(air.fog.w);
    if n == 0u {
        let f = air_fog_plain(y0 + d.y * part.x, y0 + d.y * part.y, part.y - part.x, nu, air_fog_here(start.xz + d.xz * part.y));
        w.s = f.s;
        w.t = f.t.x;
        w.way = part.x + min(0.5 * (part.y - part.x), 0.7 / whole);
        return w;
    }
    // (beyond nine depths of it nothing is seen)
    let far = min(part.y - part.x, 9.0 / whole);
    var left = 1.0;
    var sum = vec3f(0.0);
    var way = 0.0;
    var s0 = part.x;
    for (var i = 0u; i < n; i++) {
        let x = f32(i + 1u) / f32(n);
        let s1 = part.x + far * x * x;
        let s = mix(s0, s1, noise);
        let p = start + d * s;
        let a = max(y0 + d.y * s0, low);
        let b = max(y0 + d.y * s1, low);
        let k = textureSampleLevel(air_noise, air_rep, p.xz * air.fog_n.x + air.fog_n.yz, 0, log2(1.0 + s * air.fwd.w * air.fog_n.x * 512.0)).zw;
        let bank = 1.0 + air.fog_n.w * (1.6 * (k.x - 0.5) + 0.8 * (k.y - 0.5));
        let taken = 1.0 - exp(-air.fog.x * air_mean(a, b, thin) * max(bank, 0.0) * air_fog_here(p.xz) * (s1 - s0));
        var sun = 1.0;
        if s < air.fog_w.z {
            sun = shaft(p);
        }
        sum += left * taken * air_fog_light(0.5 * (a + b), nu, sun);
        way += left * taken * s;
        left = left * (1.0 - taken);
        s0 = s1;
    }
    w.s = sum;
    w.t = left;
    w.way = way / max(1.0 - left, 1e-6);
    return w;
}

// ---------------------------------------------------------------- a pixel

// noise in 0 ..< 1 for a pixel (Jimenez 2014's interleaved gradient), another each frame; without the anti-aliasing over time, which
// averages it, the middle everywhere
fn air_turn(p: vec2f) -> f32 {
    if air.on.w < 0.0 {
        return 0.5;
    }
    return fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))) + air.on.w);
}

// the light a pixel gets from the air and what the air leaves of the scene's there; d: its depth
fn air_pixel(at: vec2f, d: f32) -> AirWay {
    let noise = air_turn(floor(at));
    var w: AirWay;
    // (a viewmodel's pixels lie within arm's reach)
    if air.on.z != 0.0 {
        if d > 0.5 {
            w.s = vec3f(0.0);
            w.t = vec3f(1.0);
            return w;
        }
    }
    var start = air.eye.xyz;
    var to = vec3f(0.0);
    let sky = d <= 0.0;
    var z = 1.0;
    if !sky {
        if air.on.y != 0.0 {
            z = (d - air.lens.x) / air.lens.y;
        } else {
            z = air.lens.y / (d - air.lens.x);
        }
    }
    to = air_place(at, z);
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
    if sky {
        var l = sky_at(dir, nu);
        // the disc: as bright as the air lets it through, its rim a little darker and soft over a pixel
        let rim = air.sun.w;
        if air.lit_haze.w > 0.0 && dir.y > -sin(air.haze.w) {
            let off = acos(clamp(nu, -1.0, 1.0));
            let disc = 1.0 - smoothstep(rim - air.fwd.w, rim + air.fwd.w, off);
            if disc > 0.0 {
                let x = min(off / max(rim, 1e-5), 1.0);
                let mu = dir.y;
                l += sun_disc(mu) * (disc * (0.4 + 0.6 * sqrt(max(1.0 - x * x, 0.0))));
            }
        }
        // ((2026-12-23) without the pixel's noise: the field goes evenly between two places, so it hides no steps, and where the picture moves the
        // frames do not average it: the clouds' edges came apart into a pattern of dots that ran along)
        let c = clouds_at(dir, nu, 0.5);
        if c.c.w > 0.0 {
            let a = air_haze(h0, h0 + air.sun_h.z, c.way, nu);
            l = l * (1.0 - c.c.w) + c.c.xyz * a.t + a.s * c.c.w;
        }
        w.s = l;
        w.t = vec3f(0.0);
        // (a ray down meets the land where nothing is drawn any more, or passes over the horizon: then up to its lowest place)
        far = 1.0e5;
        if dir.y < 0.0 {
            far = clamp(min(-h0 / dir.y, -3180000.0 * dir.y), 1.0, far);
        }
    } else {
        w = air_haze(h0, h0 + v.y, len, nu);
    }
    if air.fog.x > 0.0 {
        // (the haze before the fog's middle lies over it, the rest of it behind)
        let f = fog_way(start, dir, far, nu, noise);
        if f.t < 1.0 {
            let a = air_haze(h0, h0 + dir.y * f.way, f.way, nu);
            let before = min(a.s, w.s);
            w.s = before + a.t * f.s + (w.s - before) * f.t;
            w.t = w.t * f.t;
        }
    }
    return w;
}

// the disc's radiance along a cosine mu to the zenith: through the molecules and the haze, the way through them by the height's
// sine (Kasten and Young's air mass, 1989)
fn sun_disc(mu: f32) -> vec3f {
    let e = max(asin(clamp(mu, -1.0, 1.0)), 0.0) * 57.29578;
    let mass = 1.0 / (max(mu, 0.0) + 0.50572 * pow(e + 6.07995, -1.6364));
    let depth = air.ray.xyz / air.ray.w + air.tint.xyz * (air.haze.y / air.haze.z);
    return air.sky_sun.xyz * exp(-depth * mass) * air.lit_haze.w;
}

// (GAME2, the region) with clouds that have a body their image lies over it (air_body.wgsl)
fn air_seen(at: vec2f, d: f32) -> AirWay {
    if air.body.w > 0.0 {
        return air_pixel_body(at, d);
    }
    return air_pixel(at, d);
}

// over the scene's image, premultiplied (one alpha for the three colours: their mean)
@fragment
fn fs_air(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let w = air_seen(at.xy, textureLoad(depth, vec2i(at.xy), 0));
    return vec4f(w.s, 1.0 - dot(w.t, vec3f(1.0 / 3.0)));
}

// fs_compose and the air in one
@fragment
fn fs_compose_air(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = vec2i(at.xy);
    let w = air_seen(at.xy, textureLoad(depth, q, 0));
    if all(w.t == vec3f(0.0)) {
        return vec4f(w.s, 1.0);
    }
    let a = max(1.0 - hdr.ao.z * (1.0 - ao_at(q)), 0.0);
    let c = textureLoad(direct_img, q, 0).xyz + textureLoad(ambient_img, q, 0).xyz * a;
    return vec4f(c * w.t + w.s, 1.0);
}

// fs_final, its colours moved by less than half a code value before they are cut to 8 bits (an ordered pattern that stands still)
@fragment
fn fs_final_air(@builtin(position) at: vec4f) -> @location(0) vec4f {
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
        let p = floor(at.xy);
        let n = vec3f(fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715)))), fract(52.9829189 * fract(dot(p + 47.0, vec2f(0.06711056, 0.00583715)))),
                      fract(52.9829189 * fract(dot(p + 91.0, vec2f(0.06711056, 0.00583715)))));
        x = x + (n - 0.5) * (1.0 / 255.0);
    }
    return vec4f(x, 1.0);
}
