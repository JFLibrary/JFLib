// bild_flugplatz -- (Munster) the airfield in the scene (game2_core flugplatz.rs says where everything is): its concrete, the markings, the marks
// of tyres where they touch down, the lights at the edges, the four lamps beside the touch down point that say whether one comes in right
//
//   neu        all that stands still, once (bild_munster.rs draws the hangars, the tower, the windsocks with the map's other buildings)
//   setzen     the four lamps: from below red, from above white; two of each on the glide path

use alloc::vec;
use alloc::vec::Vec;

use game2_core::flugplatz::{self, AUFSETZEN, BAHN_B, BAHN_X, BAHN_Z, GLEITWEG, PARK, PLATZ_Y, QUERWEGE, ROLLWEG_X, SCHWER_QUER, SCHWER_STAND, STAND, VORFELD, WENDEN};
use game2_core::munster::wurf;
use physics::math::{atan2, sincos, sqrt};
use physics::Vec3;
use render3d::{Instance, InstanceId, Lod, Material, MaterialDesc, MaterialId, MeshData, MeshId, Renderer, Scene, Transform};

const UNTEN: Transform = Transform { pos: [0.0, -900.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

/// a lamp of the glide path: where it is, the way it looks (along z), the angle it changes at; its white and its red one
struct Gleitlampe {
    ort: Vec3,
    von: f64,
    winkel: f64,
    paar: [InstanceId; 2],
}

pub struct Teile {
    gleit: Vec<Gleitlampe>,
}

/// flat pieces on the ground
#[derive(Default)]
struct Netz {
    p: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    ix: Vec<u32>,
}

const GANZ: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

impl Netz {
    /// four corners round it, at a height
    fn viereck(&mut self, e: [[f64; 2]; 4], y: f64, uv: [[f32; 2]; 4]) {
        let o = self.p.len() as u32;
        self.p.extend(e.map(|q| [q[0] as f32, y as f32, q[1] as f32]));
        self.uv.extend(uv);
        let (a, b, c) = (e[0], e[1], e[2]);
        // (seen from above)
        if (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) < 0.0 {
            self.ix.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
        } else {
            self.ix.extend([o, o + 2, o + 1, o, o + 3, o + 2]);
        }
    }

    fn kasten(&mut self, x0: f64, z0: f64, x1: f64, z1: f64, y: f64) {
        self.viereck([[x0, z0], [x1, z0], [x1, z1], [x0, z1]], y, GANZ);
    }

    /// a band of a width along points
    fn band(&mut self, p: &[[f64; 2]], breit: f64, y: f64) {
        for w in p.windows(2) {
            let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let l = sqrt(dx * dx + dz * dz).max(1e-9);
            let q = [-dz / l * 0.5 * breit, dx / l * 0.5 * breit];
            // (a little beyond the corner, so that two strokes meet)
            let v = [dx / l * 0.5 * breit, dz / l * 0.5 * breit];
            let (a, b) = ([w[0][0] - v[0], w[0][1] - v[1]], [w[1][0] + v[0], w[1][1] + v[1]]);
            self.viereck([[a[0] + q[0], a[1] + q[1]], [a[0] - q[0], a[1] - q[1]], [b[0] - q[0], b[1] - q[1]], [b[0] + q[0], b[1] + q[1]]], y, GANZ);
        }
    }

    fn hin(&self, r: &mut Renderer, s: &mut Scene, material: MaterialId) -> gpu::Result<()> {
        if self.ix.is_empty() {
            return Ok(());
        }
        let mesh = r.add_mesh(&MeshData { positions: &self.p, normals: &vec![[0.0, 1.0, 0.0]; self.p.len()], uvs: &self.uv, indices: &self.ix })?;
        s.add(Instance { mesh, material, transform: Transform::at([0.0; 3]) }).map(|_| ())
    }
}

/// the strokes of a digit in a box 1 wide and 2 high (from below left)
fn ziffer(c: char) -> &'static [&'static [[f64; 2]]] {
    match c {
        '1' => &[&[[0.20, 1.60], [0.55, 1.90], [0.55, 0.10]]],
        '3' => &[&[[0.05, 1.90], [0.95, 1.90], [0.95, 0.10], [0.05, 0.10]], &[[0.25, 1.02], [0.95, 1.02]]],
        '6' => &[&[[0.95, 1.90], [0.05, 1.90], [0.05, 0.10], [0.95, 0.10], [0.95, 1.02], [0.05, 1.02]]],
        '8' => &[&[[0.05, 0.10], [0.95, 0.10], [0.95, 1.90], [0.05, 1.90], [0.05, 0.10]], &[[0.05, 1.02], [0.95, 1.02]]],
        _ => &[],
    }
}

/// a small round lamp: a low dome
fn lampe(r: &mut Renderer, radius: f64) -> gpu::Result<MeshId> {
    const ECKEN: usize = 8;
    let (mut p, mut n, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    for (k, (a, b)) in [(1.0, 0.0), (0.95, 0.55), (0.55, 1.0), (0.0, 1.15)].into_iter().enumerate() {
        for i in 0..=ECKEN {
            let (s, c) = sincos(i as f64 * core::f64::consts::TAU / ECKEN as f64);
            p.push([(radius * a * c) as f32, (radius * b) as f32, (radius * a * s) as f32]);
            n.push([(a * c) as f32, 0.6, (a * s) as f32]);
            if k < 3 && i < ECKEN {
                let (o, e) = ((k * (ECKEN + 1) + i) as u32, ECKEN as u32 + 1);
                ix.extend([o, o + e, o + 1, o + 1, o + e, o + e + 1]);
            }
        }
    }
    r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &vec![[0.0; 2]; p.len()], indices: &ix })
}

fn leuchte(r: &mut Renderer, c: [f32; 3], k: f32) -> gpu::Result<MaterialId> {
    let mut m = Material::color(c[0] * 0.5, c[1] * 0.5, c[2] * 0.5);
    m.emissive = c.map(|v| v * k);
    r.add_material(&m)
}

/// the slabs (7.5 m, the texture turned and mirrored by each one's place), in pieces of 150 m
fn platten(r: &mut Renderer, s: &mut Scene, beton: MaterialId, y: f64) -> gpu::Result<()> {
    for f in flugplatz::flaechen() {
        let mut z = f[1];
        while z < f[3] - 0.01 {
            let ende = (z + 150.0).min(f[3]);
            let mut m = Netz::default();
            let (nx, nz) = (((f[2] - f[0]) / 7.5 + 0.5).max(1.0) as i64, ((ende - z) / 7.5 + 0.5).max(1.0) as i64);
            for k in 0..nz {
                for i in 0..nx {
                    let x = [i, i + 1].map(|i| f[0] + (f[2] - f[0]) * i as f64 / nx as f64);
                    let v = [k, k + 1].map(|k| z + (ende - z) * k as f64 / nz as f64);
                    let w = (wurf(x[0] as i64, v[0] as i64, 78) * 8.0) as u32;
                    let uv = GANZ.map(|t| {
                        let t = if w & 1 != 0 { [t[1], t[0]] } else { t };
                        [1.8 * if w & 2 != 0 { 1.0 - t[0] } else { t[0] }, 1.8 * if w & 4 != 0 { 1.0 - t[1] } else { t[1] }]
                    });
                    m.viereck([[x[0], v[0]], [x[1], v[0]], [x[1], v[1]], [x[0], v[1]]], y, uv);
                }
            }
            m.hin(r, s, beton)?;
            z = ende;
        }
    }
    Ok(())
}

/// the runway's paint: the edges, the middle, at each end the bars of the threshold, its number, the marks of the touch down zone
fn farbe(y: f64) -> Netz {
    let mut w = Netz::default();
    let [nord, sued] = BAHN_Z;
    for x in [-1.0, 1.0] {
        let a = BAHN_X + x * (BAHN_B - 1.2);
        w.kasten(a - 0.45, nord + 2.0, a + 0.45, sued - 2.0, y);
    }
    let mut z = nord + 100.0;
    while z < sued - 100.0 {
        w.kasten(BAHN_X - 0.45, z, BAHN_X + 0.45, z + 30.0, y);
        z += 50.0;
    }
    // (`vor`: the way one lands there)
    for (z0, vor, zahl) in [(sued, -1.0, "36"), (nord, 1.0, "18")] {
        for i in 0..8 {
            for x in [-1.0, 1.0] {
                let a = BAHN_X + x * (1.6 + 2.35 * i as f64);
                w.kasten(a - 0.75, z0 + vor * 6.0, a + 0.75, z0 + vor * 36.0, y);
            }
        }
        for (i, c) in zahl.chars().enumerate() {
            for strich in ziffer(c) {
                // (12 m high, read by somebody who comes in: his right is -vor along x)
                let p: Vec<[f64; 2]> = strich.iter().map(|q| [BAHN_X - vor * (-5.7 + 6.6 * i as f64 + 4.8 * q[0]), z0 + vor * (48.0 + 6.0 * q[1])]).collect();
                w.band(&p, 1.1, y);
            }
        }
        for x in [-1.0, 1.0] {
            let a = BAHN_X + x * 9.0;
            w.kasten(a - 3.0, z0 + vor * AUFSETZEN, a + 3.0, z0 + vor * (AUFSETZEN + 45.0), y);
            for (d, n) in [(150.0, 3), (450.0, 2), (600.0, 1)] {
                for i in 0..n {
                    let a = BAHN_X + x * (6.0 + 3.0 * i as f64);
                    w.kasten(a - 0.9, z0 + vor * d, a + 0.9, z0 + vor * (d + 22.5), y);
                }
            }
        }
    }
    w
}

/// a quarter of a circle as points: round (x, z), its radius, from one angle to another (0: east, a quarter on: south)
fn bogen(x: f64, z: f64, r: f64, von: f64, bis: f64) -> Vec<[f64; 2]> {
    (0..=12).map(|k| { let (s, c) = sincos(von + (bis - von) * k as f64 / 12.0); [x + r * c, z + r * s] }).collect()
}

/// the heavy apron's lines: from the largest plane's stand north, round to the west and across to the runway; its stand; the places before its
/// nose and behind its tail that stay free to load; where one turns at the runway's ends
fn schwere_linien(g: &mut Netz, y: f64) {
    use core::f64::consts::FRAC_PI_2;
    let ([x, z, _], q) = (SCHWER_STAND, SCHWER_QUER);
    let mut weg = vec![[x, z + 42.0]];
    weg.extend(bogen(x - 20.0, q + 20.0, 20.0, 0.0, -FRAC_PI_2));
    weg.push([BAHN_X + 20.0, q]);
    weg.extend(bogen(BAHN_X + 20.0, q - 20.0, 20.0, FRAC_PI_2, 2.0 * FRAC_PI_2));
    g.band(&weg, 0.30, y);
    // (where its nose wheel stops, where its legs stand)
    for (dz, b) in [(-17.0, 2.4), (-1.0, 6.0), (4.8, 6.0)] {
        g.kasten(x - b, z + dz - 0.15, x + b, z + dz + 0.15, y);
    }
    for (a, b) in [(z - 28.6 - 24.0, z - 28.6 + 1.2), (z + 22.0, z + 46.0)] {
        for s in [-1.0, 1.0] {
            g.kasten(x + s * 5.2 - 0.1, a, x + s * 5.2 + 0.1, b, y);
        }
        for k in 0..5 {
            let w = a + 1.0 + (b - a - 6.0) * k as f64 / 4.0;
            for s in [-1.0, 1.0] {
                g.band(&[[x + s * 5.6, w], [x + s * 9.4, w + 3.8]], 0.2, y);
            }
        }
    }
    // (the park of the pallets)
    let [x0, z0, x1, z1] = PARK;
    g.band(&[[x0, z0], [x1, z0], [x1, z1], [x0, z1], [x0, z0]], 0.15, y);
    for (k, w) in WENDEN.iter().enumerate() {
        let nach = if k == 0 { 1.0 } else { -1.0 };
        let (mx, mz) = (BAHN_X - 20.0, if k == 0 { w[3] - 62.0 } else { w[1] + 62.0 });
        let mut rund = vec![[BAHN_X, mz + nach * 60.0]];
        rund.extend(bogen(mx, mz, 20.0, 0.0, -nach * FRAC_PI_2));
        rund.extend(bogen(mx, mz, 20.0, -nach * FRAC_PI_2, -nach * 2.0 * FRAC_PI_2));
        rund.push([mx - 20.0, mz + nach * 14.0]);
        rund.push([BAHN_X, mz + nach * 60.0]);
        g.band(&rund, 0.25, y);
    }
}

/// the yellow lines of the taxiways, the holding lines, the place the jet stands on
fn linien(y: f64) -> Netz {
    let mut g = Netz::default();
    g.band(&[[ROLLWEG_X, QUERWEGE[0]], [ROLLWEG_X, QUERWEGE[2]]], 0.25, y);
    for z in QUERWEGE {
        g.band(&[[ROLLWEG_X, z], [BAHN_X + BAHN_B, z]], 0.25, y);
        for k in 0..4 {
            let x = BAHN_X + BAHN_B + 9.0 + 0.7 * k as f64;
            if k < 2 {
                g.kasten(x, z - 9.0, x + 0.3, z + 9.0, y);
            } else {
                for i in 0..9 {
                    g.kasten(x, z - 8.6 + 2.0 * i as f64, x + 0.3, z - 7.6 + 2.0 * i as f64, y);
                }
            }
        }
    }
    for z in [STAND[1], STAND[1] + 55.0, STAND[1] + 80.0] {
        g.band(&[[STAND[0] + 22.0, z], [VORFELD[0] + 6.0, z], [ROLLWEG_X + 2.5, z + 10.0], [ROLLWEG_X, z + 18.0]], 0.2, y);
        g.kasten(STAND[0] - 4.9, z - 1.6, STAND[0] - 4.6, z + 1.6, y);
    }
    schwere_linien(&mut g, y);
    g
}

pub fn neu(r: &mut Renderer, s: &mut Scene, beton: MaterialId) -> gpu::Result<Teile> {
    let y = PLATZ_Y + 0.004;
    platten(r, s, beton, y)?;
    let weiss = r.add_material(&Material { roughness: 0.85, ..Material::color(0.72, 0.72, 0.70) })?;
    let gelb = r.add_material(&Material { roughness: 0.85, ..Material::color(0.62, 0.40, 0.04) })?;
    let yw = y + 0.012;
    farbe(yw).hin(r, s, weiss)?;
    linien(yw).hin(r, s, gelb)?;
    // ---- rubber where they touch down: thin dark streaks, more of them in the middle
    let gummi = {
        let mut m = Material::color(0.018, 0.018, 0.018);
        (m.base_color[3], m.roughness) = (0.16, 0.95);
        let mut d = MaterialDesc::new(m);
        d.blend = true;
        r.add_material_desc(&d)?
    };
    let enden = [(BAHN_Z[1], -1.0f64), (BAHN_Z[0], 1.0)];
    let mut q = Netz::default();
    for (z0, vor) in enden {
        for i in 0..90i64 {
            let w = |n: u64| wurf(i, z0 as i64, 60 + n);
            let x = BAHN_X + (w(1) + w(2) - 1.0) * 8.0 + if i % 2 == 0 { 1.85 } else { -1.85 };
            let a = z0 + vor * (170.0 + 330.0 * w(3));
            q.kasten(x - 0.14, a, x + 0.14, a + vor * (25.0 + 70.0 * w(4)), yw + 0.006);
        }
    }
    q.hin(r, s, gummi)?;
    // ---- the lights along the edges
    let farben = [leuchte(r, [1.0, 0.94, 0.80], 9.0)?, leuchte(r, [0.10, 1.0, 0.35], 8.0)?, leuchte(r, [1.0, 0.07, 0.04], 8.0)?];
    let klein = lampe(r, 0.16)?;
    r.set_lods(klein, &[Lod { mesh: None, below: 0.0004 }])?;
    for (o, art) in flugplatz::lampen() {
        s.add(Instance { mesh: klein, material: farben[art as usize], transform: Transform::at([o.x, o.y + 0.05, o.z]) })?;
    }
    // ---- four lamps on the left of the touch down point, each changes at its own angle
    let gross = lampe(r, 0.42)?;
    let paar = [leuchte(r, [1.0, 0.97, 0.90], 22.0)?, leuchte(r, [1.0, 0.05, 0.03], 20.0)?];
    let mut gleit = Vec::new();
    for (z0, vor) in enden {
        for i in 0..4 {
            let ort = Vec3::new(BAHN_X + vor * (BAHN_B + 14.0 + 8.0 * i as f64), PLATZ_Y + 0.35, z0 + vor * AUFSETZEN);
            // (the one nearest to the runway needs the steepest way to turn white)
            let winkel = GLEITWEG + (1.5 - i as f64) * 0.35 * core::f64::consts::PI / 180.0;
            let mut an = |material: MaterialId| s.add(Instance { mesh: gross, material, transform: UNTEN });
            gleit.push(Gleitlampe { ort, von: -vor, winkel, paar: [an(paar[0])?, an(paar[1])?] });
        }
    }
    Ok(Teile { gleit })
}

impl Teile {
    pub fn setzen(&self, s: &mut Scene, auge: Vec3) -> gpu::Result<()> {
        // (a region's second airfield: the lamps shine at the one that is near)
        let ost = Vec3::new(flugplatz::platz(auge.x), 0.0, 0.0);
        for g in &self.gleit {
            let ort = g.ort + ost;
            let d = auge - ort;
            // (they look to where one comes from, a little to both sides)
            let vorn = d.z * g.von;
            let seen = vorn > 4.0 && d.x.abs() < 0.9 * vorn;
            let hoch = atan2(d.y, sqrt(d.x * d.x + d.z * d.z));
            // (as large as a lamp seems that shines: it grows with the distance)
            let gross = (1.0 + d.length() / 420.0).min(9.0) as f32;
            for (k, id) in g.paar.iter().enumerate() {
                let an = seen && (k == 0) == (hoch > g.winkel);
                s.set_transform(*id, &if an { Transform { pos: [ort.x, ort.y, ort.z], rot: [0.0, 0.0, 0.0, 1.0], scale: [gross; 3] } } else { UNTEN })?;
            }
        }
        Ok(())
    }
}
