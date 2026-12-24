// ---------------------------------------------------------------- the air over what is drawn (engine wave 1; air.rs, docs/RENDER3D.md "Luft")
//
// Appended to a shader whose points the air lies over: look.wgsl (blended instances), particles.wgsl, hdr.wgsl (the pass over the
// whole image, air.wgsl).  The shader declares `air` (var<uniform>: AirBlock) at a place of its own and calls
//
//     air_over(colour with premultiplied alpha, the point relative to the scene's origin)
//
// once, at its end, before the tone mapper (the light is linear, times the scene's exposure).  In a scene without air it changes
// nothing.  Near the ground the densities of molecules and haze are exponentials of the height, so their mean along a straight way has a
// closed form; with the light of the sun at the way's mean height and the light scattered more than once around it, what the way adds
// and takes follows without a step.  The fog in one step, without its banks.

// a shadow cascade as draw.wgsl's
struct AirCascade {
    u: vec4f,
    v: vec4f,
    d: vec4f,
    info: vec4f,
}

// lengths in metres, heights over the land (Air::ground) unless said otherwise, light times the exposure
struct AirBlock {
    // x 1: there is air; y 1: an orthographic view; z 1: a viewmodel takes the depths above 0.5; w: this frame's turn of the noise (below
    // 0: no noise, the frames are not averaged)
    on: vec4f,
    // the eye relative to the origin; w: its height
    eye: vec4f,
    // the view: the way through NDC (x, y) is fwd + right x + up y (orthographic: right and up shift the eye); w: 1 / width,
    // 1 / height, a pixel's angle
    right: vec4f,
    up: vec4f,
    fwd: vec4f,
    // zz, zw (depth = zz + zw / z; orthographic zz + zw z), the frame's shift in NDC
    lens: vec4f,
    // towards the sun, w: its disc's radius (radians)
    sun: vec4f,
    // the sun's light that reaches a height is sky_sun times exp(lit + lit_ray x the molecules' density there + lit_haze x the haze's);
    // their w: the haze's single scattering against the share of it that is not straight on, the forward share g of the phase function
    // without its peak, the disc's radiance
    lit: vec4f,
    lit_ray: vec4f,
    lit_haze: vec4f,
    // the light scattered more than once at the eye, w: the haze's forward share g
    multi: vec4f,
    // the molecules' scattering at the ground (1/m), w: 1 / their scale height
    ray: vec4f,
    // the haze's scattering and extinction at the ground (what it throws straight on left out), 1 / its scale height; w: the horizon's
    // angle below the level
    haze: vec4f,
    // the haze's colour; w: its depth towards the sun at the ground
    tint: vec4f,
    // the sun's horizontal direction (x, z); z: the clouds' height over the eye as they are drawn; w: the steps through them
    sun_h: vec4f,
    // the fog's extinction at its base, the base relative to the origin, 1 / its height, the steps through it
    fog: vec4f,
    // 1 / a bank's tile of the noise, its offsets in x and z, the banks' strength
    fog_n: vec4f,
    // the sun's and the sky's light in it; their w: its forward share, what its own height takes from the sun
    fog_sun: vec4f,
    fog_sky: vec4f,
    // the line the fog lies along: its start (x, z relative to the origin) and its way; 1 / its length squared, 1 / its width (0:
    // everywhere); z: how far from the eye the cascades' maps reach at most
    fog_a: vec4f,
    fog_w: vec4f,
    // the clouds: their base relative to the origin, thickness, the field's threshold, 1 / the width of its edge
    cloud: vec4f,
    // 1 / the first tile of the noise, its offsets; w: the shadows' strength (0: none)
    cloud_n: vec4f,
    // the second tile (turned): its matrix's first row (the second is -y, x), its offsets
    cloud_m: vec4f,
    // the light on them: the sun's, the sky's from above, the land's from below; w: their extinction per metre, how much the cloud
    // towards the sun takes of it
    cloud_sun: vec4f,
    cloud_sky: vec4f,
    cloud_land: vec4f,
    // x: the cascades (0: no shafts), y: 1 / a map's texels; z, w: the width and height of the sky's images
    shafts: vec4f,
    cascades: array<AirCascade, 4>,
    // fs_sky (lengths in km): the sun's light above the atmosphere, w: the sine of its height; the molecules' scattering, w: 1 / their
    // scale height; the haze's scattering, extinction, 1 / scale height, w: how much more its whole extinction is; ozone's absorption, w:
    // the eye's height; the land's light, w: how much the light scattered more than once leans towards the sun
    sky_sun: vec4f,
    sky_ray: vec4f,
    sky_haze: vec4f,
    sky_ozone: vec4f,
    sky_land: vec4f,
    // (GAME2, the region) clouds with a body (air_body.wgsl; all in metres): 1 / their map's tile, its offsets; w 1: there are some
    body: vec4f,
    // how much they have grown, 1 / the tile of their shadows' ragged edge, how large the heaps on them are (1), how soft their edge is
    body_m: vec4f,
    // 1 / a tile of their shape, its offsets
    body_n: vec4f,
    // their extinction, the steps along a ray and towards the sun, how far they are seen
    body_l: vec4f,
    // the veil high above them: how much of it, its height over their base; w: the rain's extinction
    body_v: vec4f,
    // their image's size, 1 / it
    body_s: vec4f,
    // this frame's shift of its rays (its pixels); w: how many frames its mean holds (0: this is the first)
    body_j: vec4f,
    // the last frame's view_proj relative to this frame's origin; how far the wind has carried them since
    body_b: mat4x4f,
    body_d: vec4f,
    // the stars' brightness, how much of a moon the sun is (its face), how light a night's clouds are
    night: vec4f,
}

// what a way through the air adds (s) and what it leaves of the light behind it (t)
struct AirWay {
    s: vec3f,
    t: vec3f,
}

const AIR_PI: f32 = 3.141592653589793;

// the mean of exp(-k y) between the heights y0 and y1 (from the lower up: nothing grows beyond what a float holds)
fn air_mean(y0: f32, y1: f32, k: f32) -> f32 {
    let d = abs(y1 - y0) * k;
    let a = exp(-min(y0, y1) * k);
    if d < 0.01 {
        return a * (1.0 - 0.5 * d + d * d * (1.0 / 6.0));
    }
    return a * (1.0 - exp(-d)) / d;
}

// 1 - exp(-x), also for small x
fn air_taken(x: vec3f) -> vec3f {
    return select(vec3f(1.0) - exp(-x), x * (1.0 - 0.5 * x), x < vec3f(0.002));
}

// Cornette and Shanks' phase function of forward share g, per steradian
fn air_phase(nu: f32, g: f32) -> f32 {
    let g2 = g * g;
    let d = max(1.0 + g2 - 2.0 * g * nu, 1e-5);
    return 3.0 / (8.0 * AIR_PI) * (1.0 - g2) * (1.0 + nu * nu) / ((2.0 + g2) * d * sqrt(d));
}

// molecules and haze along `len` metres from the height h0 to h1; nu: the cosine between the way and the sun.  In two halves: from high
// up down to the land under a low sun the light changes along the way
fn air_haze(h0: f32, h1: f32, len: f32, nu: f32) -> AirWay {
    let mid = 0.5 * (h0 + h1);
    let pr = 3.0 / (16.0 * AIR_PI) * (1.0 + nu * nu);
    // (the haze's phase function: what is left without its peak, and the peak, weakened by the haze's whole extinction up to there)
    let rest = air_phase(nu, air.lit_ray.w);
    let sharp = max(air.lit.w * air_phase(nu, air.multi.w) - rest, 0.0);
    let multi = air.multi.xyz * (1.0 + air.sky_land.w * nu);
    var w: AirWay;
    w.s = vec3f(0.0);
    w.t = vec3f(1.0);
    for (var i = 0u; i < 2u; i++) {
        let a = select(h0, mid, i == 1u);
        let b = select(mid, h1, i == 1u);
        let haze = air_mean(a, b, air.haze.z);
        let clear = air_mean(a, b, air.ray.w);
        let sr = air.ray.xyz * clear;
        let sm = air.haze.x * haze * air.tint.xyz;
        let st = max(sr + air.haze.y * haze * air.tint.xyz, vec3f(1e-12));
        let taken = air_taken(st * (0.5 * len));
        let lit = air.sky_sun.xyz * exp(min(air.lit.xyz + air.lit_ray.xyz * clear + air.lit_haze.xyz * haze, vec3f(0.0)));
        let before = (f32(i) + 0.5) * 0.5 * len * air.haze.y + air.tint.w;
        let pm = rest + sharp * exp(-air.sky_haze.w * haze * before);
        w.s += w.t * (sr * (pr * lit + multi) + sm * (pm * lit + multi)) / st * taken;
        w.t = w.t * (vec3f(1.0) - taken);
    }
    return w;
}

// the light the fog throws towards the eye at the height y over its base; sun: the share of the sun that reaches it
fn air_fog_light(y: f32, nu: f32, sun: f32) -> vec3f {
    // (light scattered many times goes everywhere: half the sharp phase function, half an even one)
    let p = 0.5 * air_phase(nu, air.fog_sun.w) + 0.5 / (4.0 * AIR_PI);
    let above = air.fog_sky.w * exp(-y * air.fog.z);
    return air.fog_sun.xyz * (p * sun * exp(-above)) + air.fog_sky.xyz;
}

// how much of the fog there is at a place (x, z): all of it up to half the width of its line, none beyond
fn air_fog_here(q: vec2f) -> f32 {
    if air.fog_w.y == 0.0 {
        return 1.0;
    }
    let v = q - air.fog_a.xy;
    let t = clamp(dot(v, air.fog_a.zw) * air.fog_w.x, 0.0, 1.0);
    return 1.0 - smoothstep(0.5, 1.0, length(v - air.fog_a.zw * t) * air.fog_w.y);
}

// the fog along a way in one step (y0, y1: the ends' heights over its base; here: air_fog_here)
fn air_fog_plain(y0: f32, y1: f32, len: f32, nu: f32, here: f32) -> AirWay {
    let low = -0.69 / air.fog.z;
    let a = max(y0, low);
    let b = max(y1, low);
    let taken = 1.0 - exp(-air.fog.x * here * air_mean(a, b, air.fog.z) * len);
    var w: AirWay;
    w.s = air_fog_light(0.5 * (a + b), nu, 1.0) * taken;
    w.t = vec3f(1.0 - taken);
    return w;
}

// a colour with premultiplied alpha at p (relative to the origin) as it is seen through the air
fn air_over(c: vec4f, p: vec3f) -> vec4f {
    if air.on.x == 0.0 {
        return c;
    }
    var v = p - air.eye.xyz;
    if air.on.y != 0.0 {
        v = air.fwd.xyz * dot(v, air.fwd.xyz);
    }
    let len = max(length(v), 1e-4);
    let nu = dot(v, air.sun.xyz) / len;
    let h1 = air.eye.w + (p.y - air.eye.y);
    let h0 = h1 - v.y;
    let a = air_haze(h0, h1, len, nu);
    var out = c.xyz * a.t + a.s * c.w;
    if air.fog.x > 0.0 {
        let y1 = p.y - air.fog.y;
        let f = air_fog_plain(y1 - v.y, y1, len, nu, air_fog_here(p.xz));
        out = out * f.t + f.s * c.w;
    }
    return vec4f(out, c.w);
}

// the point a pixel shows at the distance z along the view (relative to the origin); at: the fragment's position
fn air_place(at: vec2f, z: f32) -> vec3f {
    let n = vec2f(at.x * air.right.w * 2.0 - 1.0, 1.0 - at.y * air.up.w * 2.0) - air.lens.zw;
    let side = air.right.xyz * n.x + air.up.xyz * n.y;
    if air.on.y != 0.0 {
        return air.eye.xyz + side + air.fwd.xyz * z;
    }
    return air.eye.xyz + (air.fwd.xyz + side) * z;
}
