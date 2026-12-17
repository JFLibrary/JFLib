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
    // x 1: there is air; y 1: an orthographic view; z 1: a viewmodel takes the depths above 0.5; w: this frame's turn of the noise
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
    // the sun's light far up and the logarithm of the ground's against it; their w: the haze's density far up, the disc's radiance
    lit: vec4f,
    lit_ln: vec4f,
    // the light scattered more than once at the eye, w: the haze's forward share g
    multi: vec4f,
    // the molecules' scattering at the ground (1/m), w: 1 / their scale height
    ray: vec4f,
    // the haze's scattering and extinction at the ground, 1 / its scale height; w: the horizon's angle below the level
    haze: vec4f,
    // the sun's horizontal direction (x, z); z: the clouds' height over the eye as they are drawn; w: the steps through them
    sun_h: vec4f,
    // the fog's extinction at its base, the base relative to the origin, 1 / its height, the steps through it
    fog: vec4f,
    // 1 / a bank's tile of the noise, its offsets in x and z, the banks' strength
    fog_n: vec4f,
    // the sun's and the sky's light in it; their w: its forward share, what its own height takes from the sun
    fog_sun: vec4f,
    fog_sky: vec4f,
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
    // scale height; the haze's scattering, extinction, 1 / scale height; ozone's absorption, w: the eye's height; the land's light
    sky_sun: vec4f,
    sky_ray: vec4f,
    sky_haze: vec4f,
    sky_ozone: vec4f,
    sky_land: vec4f,
}

// what a way through the air adds (s) and what it leaves of the light behind it (t)
struct AirWay {
    s: vec3f,
    t: vec3f,
}

const AIR_PI: f32 = 3.141592653589793;

// the mean of exp(-k y) between the heights y0 and y1
fn air_mean(y0: f32, y1: f32, k: f32) -> f32 {
    let d = (y1 - y0) * k;
    let a = exp(-y0 * k);
    if abs(d) < 0.01 {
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

// molecules and haze along `len` metres from the height h0 to h1; nu: the cosine between the way and the sun
fn air_haze(h0: f32, h1: f32, len: f32, nu: f32) -> AirWay {
    let haze = air_mean(h0, h1, air.haze.z);
    let sr = air.ray.xyz * air_mean(h0, h1, air.ray.w);
    let sm = air.haze.x * haze;
    let st = max(sr + air.haze.y * haze, vec3f(1e-12));
    let taken = air_taken(st * len);
    let up = clamp((haze - air.lit.w) / (1.0 - air.lit.w), 0.0, 1.0);
    let lit = air.lit.xyz * exp(air.lit_ln.xyz * up);
    let pr = 3.0 / (16.0 * AIR_PI) * (1.0 + nu * nu);
    let light = sr * (pr * lit + air.multi.xyz) + sm * (air_phase(nu, air.multi.w) * lit + air.multi.xyz);
    var w: AirWay;
    w.s = light / st * taken;
    w.t = vec3f(1.0) - taken;
    return w;
}

// the light the fog throws towards the eye at the height y over its base; sun: the share of the sun that reaches it
fn air_fog_light(y: f32, nu: f32, sun: f32) -> vec3f {
    // (light scattered many times goes everywhere: half the sharp phase function, half an even one)
    let p = 0.5 * air_phase(nu, air.fog_sun.w) + 0.5 / (4.0 * AIR_PI);
    let above = air.fog_sky.w * exp(-y * air.fog.z);
    return air.fog_sun.xyz * (p * sun * exp(-above)) + air.fog_sky.xyz;
}

// the fog along a way in one step (y0, y1: the ends' heights over its base)
fn air_fog_plain(y0: f32, y1: f32, len: f32, nu: f32) -> AirWay {
    let low = -0.69 / air.fog.z;
    let a = max(y0, low);
    let b = max(y1, low);
    let taken = 1.0 - exp(-air.fog.x * air_mean(a, b, air.fog.z) * len);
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
        let f = air_fog_plain(y1 - v.y, y1, len, nu);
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
