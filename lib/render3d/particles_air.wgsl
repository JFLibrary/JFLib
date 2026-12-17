// ---------------------------------------------------------------- the particles in a scene with air (engine wave 1; docs/RENDER3D.md "Luft")
//
// Appended to particles.wgsl and air_over.wgsl (lib.rs PARTICLES_AIR_WGSL): fs_particle's colour in linear light, seen through the air.  A
// fragment knows its distance along the view (the 1 / w of its position), so its place needs nothing from the vertex shader.

@group(1) @binding(0) var<uniform> air: AirBlock;

@fragment
fn fs_particle_air(f: POut) -> @location(0) vec4f {
    let a = max(1.0 - dot(f.uv, f.uv), 0.0) * clamp(f.color.w, 0.0, 1.0);
    let c = max(f.color.xyz, vec3f(0.0)) * lights.sun_dir.w * a;
    let out = vec4f(c, select(a, 0.0, (f.flags & ADDITIVE) != 0u));
    // (the viewmodel's lie within arm's reach, through another lens)
    if (f.flags & VIEWMODEL) != 0u {
        return out;
    }
    var z = 1.0 / f.position.w;
    if air.on.y != 0.0 {
        z = (f.position.z - air.lens.x) / air.lens.y;
    }
    return air_over(out, air_place(f.position.xy, z));
}
