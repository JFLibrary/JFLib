// skinlimb -- (GAME2 wave 2a) what render3dtest's skin tests and the browser's gallery share: affine matrices in f64, the
// weights' rounding to 16 bits as its definition says, the limb (a tube of four joints with up to four weights per vertex,
// given unnormalised), its poses, linear blend skinning on the CPU in f64 and the gallery's image "skin".  Nothing here
// comes from lib/render3d's skin.rs or skin.wgsl.

use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Camera, Instance, Material, Renderer, Scene, SkinData, Transform};

use crate::common::*;
use crate::cpu;

// ---------------------------------------------------------------- affine matrices in f64: three rows of four

pub type M = [[f64; 4]; 3];

pub const I: M = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];

pub fn mm(a: &M, b: &M) -> M {
    let mut m = [[0.0; 4]; 3];
    for r in 0..3 {
        for c in 0..4 {
            m[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c] + if c == 3 { a[r][3] } else { 0.0 };
        }
    }
    m
}

pub fn tr(x: f64, y: f64, z: f64) -> M {
    [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z]]
}

pub fn sc(x: f64, y: f64, z: f64) -> M {
    [[x, 0.0, 0.0, 0.0], [0.0, y, 0.0, 0.0], [0.0, 0.0, z, 0.0]]
}

/// a rotation by `a` about a unit axis (Rodrigues)
pub fn rot(axis: [f64; 3], a: f64) -> M {
    let (s, c) = cpu::sincos(a);
    let [x, y, z] = axis;
    let k = 1.0 - c;
    [[c + x * x * k, x * y * k - z * s, x * z * k + y * s, 0.0], [y * x * k + z * s, c + y * y * k, y * z * k - x * s, 0.0],
     [z * x * k - y * s, z * y * k + x * s, c + z * z * k, 0.0]]
}

/// the inverse of the 3 x 3 part by Gauss-Jordan elimination with partial pivoting (None: singular)
pub fn inv3(a: &[[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let mut m = [[0.0; 6]; 3];
    for r in 0..3 {
        for c in 0..3 {
            m[r][c] = a[r][c];
        }
        m[r][3 + r] = 1.0;
    }
    for col in 0..3 {
        let p = (col..3).max_by(|&i, &j| m[i][col].abs().partial_cmp(&m[j][col].abs()).unwrap_or(core::cmp::Ordering::Equal))?;
        if m[p][col].abs() < 1e-300 {
            return None;
        }
        m.swap(col, p);
        let d = m[col][col];
        for c in 0..6 {
            m[col][c] /= d;
        }
        for r in 0..3 {
            if r != col {
                let f = m[r][col];
                for c in 0..6 {
                    m[r][c] -= f * m[col][c];
                }
            }
        }
    }
    let mut out = [[0.0; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = m[r][3 + c];
        }
    }
    Some(out)
}

/// the inverse of an affine matrix
pub fn inverse(m: &M) -> M {
    let a = [[m[0][0], m[0][1], m[0][2]], [m[1][0], m[1][1], m[1][2]], [m[2][0], m[2][1], m[2][2]]];
    let i = inv3(&a).unwrap_or([[0.0; 3]; 3]);
    let t = [m[0][3], m[1][3], m[2][3]];
    let mut out = [[0.0; 4]; 3];
    for r in 0..3 {
        out[r][..3].copy_from_slice(&i[r]);
        out[r][3] = -(i[r][0] * t[0] + i[r][1] * t[1] + i[r][2] * t[2]);
    }
    out
}

/// render3d's joint: the three rows in f32
pub fn rows(m: &M) -> [f32; 12] {
    let mut o = [0f32; 12];
    for r in 0..3 {
        for c in 0..4 {
            o[r * 4 + c] = m[r][c] as f32;
        }
    }
    o
}

/// a joint as the GPU has it (f32), back in f64
pub fn of_rows(j: &[f32; 12]) -> M {
    let mut m = [[0.0; 4]; 3];
    for r in 0..3 {
        for c in 0..4 {
            m[r][c] = j[r * 4 + c] as f64;
        }
    }
    m
}

// ---------------------------------------------------------------- the weights' rounding (the definition, redone)

/// four weights as 16-bit integers: w / sum * 65535 rounded down, then the largest remainders (the lower place of equal
/// ones) one up until they sum to 65535
pub fn round16(w: [f32; 4]) -> [u32; 4] {
    let sum: f64 = w.iter().map(|&v| v as f64).sum();
    let exact: Vec<f64> = w.iter().map(|&v| v as f64 / sum * 65535.0).collect();
    let mut q: Vec<u32> = exact.iter().map(|&v| v as u32).collect();
    let mut order: Vec<usize> = (0..4).collect();
    order.sort_by(|&a, &b| (exact[b] - q[b] as f64).partial_cmp(&(exact[a] - q[a] as f64)).unwrap_or(core::cmp::Ordering::Equal).then(a.cmp(&b)));
    let short = 65535 - q.iter().sum::<u32>();
    for &k in order.iter().take(short as usize) {
        q[k] += 1;
    }
    [q[0], q[1], q[2], q[3]]
}

// ---------------------------------------------------------------- the limb: a tube of four joints

pub const LIMB_LEN: f64 = 2.0;
pub const LIMB_R: f64 = 0.25;

/// a skinned mesh's data, owned: the geometry, four joints and weights per vertex (unnormalised)
#[derive(Clone)]
pub struct Skinned {
    pub geo: Geo,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub count: u32,
}

impl Skinned {
    pub fn data(&self) -> SkinData<'_> {
        SkinData { joints: &self.joints, weights: &self.weights, joint_count: self.count }
    }
}

fn smooth(y: f64, a: f64, b: f64) -> f64 {
    let t = ((y - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// the limb's four weights at height y (bind pose): the base (joint 0) up to the elbow, the forearm (1), the hand (2), a
/// twist (3) around the elbow; times a factor per vertex (they are given unnormalised)
fn limb_weights(y: f64, k: usize) -> [f32; 4] {
    let f = 1.0 + (k % 5) as f64 * 0.5;
    let w0 = 1.0 - smooth(y, 0.6, 1.0);
    let w1 = smooth(y, 0.6, 1.0) * (1.0 - smooth(y, 1.4, 1.8));
    let w2 = smooth(y, 1.4, 1.8);
    let w3 = 0.2 * (1.0 - (y - 0.8).abs() / 0.4).max(0.0);
    [(w0 * f) as f32, (w1 * f) as f32, (w2 * f) as f32, (w3 * f) as f32]
}

/// the limb: a tube of radius LIMB_R along +y from 0 to LIMB_LEN, `rings` + 1 rings of `sides` vertices, closed by two caps
pub fn limb(sides: u32, rings: u32) -> Skinned {
    let mut g = Geo { pos: Vec::new(), nrm: Vec::new(), uv: Vec::new(), idx: Vec::new() };
    let ring = |k: u32| {
        let a = core::f64::consts::TAU * k as f64 / sides as f64;
        cpu::sincos(a)
    };
    for i in 0..=rings {
        let y = LIMB_LEN * i as f64 / rings as f64;
        for k in 0..sides {
            let (s, c) = ring(k);
            g.pos.push([(LIMB_R * c) as f32, y as f32, (-LIMB_R * s) as f32]);
            g.nrm.push([c as f32, 0.0, -s as f32]);
            g.uv.push([k as f32 / sides as f32, i as f32 / rings as f32]);
        }
    }
    for i in 0..rings {
        for k in 0..sides {
            let (a, b) = (i * sides + k, i * sides + (k + 1) % sides);
            let (c, d) = (a + sides, b + sides);
            g.idx.extend_from_slice(&[a, b, d, a, d, c]);
        }
    }
    // the caps: a centre and a ring of their own (flat normals)
    for (y, ny) in [(0.0f64, -1.0f32), (LIMB_LEN, 1.0)] {
        let centre = g.pos.len() as u32;
        g.pos.push([0.0, y as f32, 0.0]);
        g.nrm.push([0.0, ny, 0.0]);
        g.uv.push([0.5, 0.5]);
        for k in 0..sides {
            let (s, c) = ring(k);
            g.pos.push([(LIMB_R * c) as f32, y as f32, (-LIMB_R * s) as f32]);
            g.nrm.push([0.0, ny, 0.0]);
            g.uv.push([0.5 + 0.5 * c as f32, 0.5 + 0.5 * s as f32]);
        }
        for k in 0..sides {
            let (a, b) = (centre + 1 + k, centre + 1 + (k + 1) % sides);
            if ny < 0.0 { g.idx.extend_from_slice(&[centre, b, a]) } else { g.idx.extend_from_slice(&[centre, a, b]) }
        }
    }
    let weights = g.pos.iter().enumerate().map(|(k, p)| limb_weights(p[1] as f64, k)).collect();
    let joints = vec![[0u16, 1, 2, 3]; g.pos.len()];
    Skinned { geo: g, joints, weights, count: 4 }
}

/// a pose of the limb: the base bent by a[0] about z, the elbow by a[1] about x, the hand by a[2] about z and scaled by s, the
/// twist joint turned by a[3] about y -> the four joints' model matrices times their inverse bind matrices
pub fn limb_pose(a: [f64; 4], s: [f64; 3]) -> Vec<M> {
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let g0 = rot(z, a[0]);
    let g1 = mm(&mm(&g0, &tr(0.0, 0.8, 0.0)), &rot(x, a[1]));
    let g2 = mm(&mm(&mm(&g1, &tr(0.0, 0.8, 0.0)), &rot(z, a[2])), &sc(s[0], s[1], s[2]));
    let g3 = mm(&mm(&g0, &tr(0.0, 0.8, 0.0)), &rot(y, a[3]));
    let bind = [I, tr(0.0, 0.8, 0.0), tr(0.0, 1.6, 0.0), tr(0.0, 0.8, 0.0)];
    [g0, g1, g2, g3].iter().zip(bind.iter()).map(|(g, b)| mm(g, &inverse(b))).collect()
}

/// the palette render3d takes (f32 rows)
pub fn palette(p: &[M]) -> Vec<[f32; 12]> {
    p.iter().map(rows).collect()
}

/// linear blend skinning in f64: per vertex the joints' matrices (as the GPU holds them: f32) blended by its weights,
/// normalised (or rounded to 16 bits first, as the GPU has them), the position through the blend, the normal through the
/// inverse transpose of its 3 x 3 part, normalised
pub fn skin_cpu(s: &Skinned, pal: &[[f32; 12]], rounded: bool) -> Geo {
    let mut g = s.geo.clone();
    for v in 0..g.pos.len() {
        let w: [f64; 4] = if rounded {
            round16(s.weights[v]).map(|q| q as f64 / 65535.0)
        } else {
            let sum: f64 = s.weights[v].iter().map(|&x| x as f64).sum();
            s.weights[v].map(|x| x as f64 / sum)
        };
        let mut b = [[0.0; 4]; 3];
        for k in 0..4 {
            let m = of_rows(&pal[s.joints[v][k] as usize]);
            for r in 0..3 {
                for c in 0..4 {
                    b[r][c] += w[k] * m[r][c];
                }
            }
        }
        let p = s.geo.pos[v].map(|x| x as f64);
        let q = [0, 1, 2].map(|r| b[r][0] * p[0] + b[r][1] * p[1] + b[r][2] * p[2] + b[r][3]);
        let n = s.geo.nrm[v].map(|x| x as f64);
        let a = [[b[0][0], b[0][1], b[0][2]], [b[1][0], b[1][1], b[1][2]], [b[2][0], b[2][1], b[2][2]]];
        let inv = inv3(&a).unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        // (the transpose of the inverse: columns of inv)
        let nn = cpu::norm([0, 1, 2].map(|r| inv[0][r] * n[0] + inv[1][r] * n[1] + inv[2][r] * n[2]));
        g.pos[v] = q.map(|x| x as f32);
        g.nrm[v] = nn.map(|x| x as f32);
    }
    g
}

pub const COLORS: [[f32; 3]; 4] = [[0.9, 0.55, 0.35], [0.35, 0.75, 0.5], [0.45, 0.5, 0.95], [0.85, 0.85, 0.8]];

pub fn camera(eye: [f64; 3], at: [f64; 3], w: u32, h: u32) -> Camera {
    Camera::look_at(eye, at, [0.0, 1.0, 0.0], 0.9, w as f64 / h as f64, 0.05, f64::INFINITY)
}


/// the gallery's image of skinning (the browser's test: tests/engine_web.mjs)
pub const SKIN: [&str; 1] = ["skin"];

pub const W: u32 = 240;
pub const H: u32 = 160;

/// five poses of the limb (bent, a joint scaled unevenly, twisted) against the ray caster; the pass's vertices against the CPU
pub const POSES: [([f64; 4], [f64; 3]); 5] = [
    ([0.0, 0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
    ([0.4, 0.8, -0.5, 0.0], [1.0, 1.0, 1.0]),
    ([-0.7, 1.6, 0.9, 0.6], [1.0, 1.0, 1.0]),
    ([0.2, -1.2, 0.3, -0.8], [1.6, 0.8, 0.6]),
    ([1.3, 2.2, -1.4, 1.2], [0.7, 1.3, 1.1]),
];

/// the sun of the gallery's image (tests.rs's sun_of, which the browser's build does not have)
pub fn gallery_sun() -> render3d::Sun {
    render3d::Sun { direction: [0.3, 0.8, 0.5], color: [0.7 * core::f32::consts::PI; 3], ambient: [0.3, 0.3, 0.3] }
}

// ---------------------------------------------------------------- the browser's gallery

/// (the gallery, "skin") five posed limbs and one skinned mesh in its bind pose, the same on Vulkan and WebGPU
pub fn skin_gallery(r: &mut Renderer) -> Result<Scene> {
    let l = limb(16, 20);
    let skinned = r.add_skinned_mesh(&l.geo.data(), &l.data())?;
    let mut mats = Vec::new();
    for c in COLORS {
        mats.push(r.add_material(&Material::color(c[0], c[1], c[2]))?);
    }
    let mut s = Scene::new(r)?;
    s.set_sun(&gallery_sun());
    s.set_camera(&camera([0.0, 3.0, 9.0], [0.0, 1.0, 0.0], GALLERY_W, GALLERY_H));
    for (k, (a, sc)) in POSES.iter().enumerate() {
        let posed = r.add_posed_mesh(skinned)?;
        let id = s.add(Instance { mesh: posed, material: mats[k % 3], transform: Transform { pos: [k as f64 * 1.8 - 3.6, 0.0, 0.0], rot: quat([0.0, 1.0, 0.0], 0.4 * k as f64), scale: [1.0; 3] } })?;
        s.set_joints(id, &palette(&limb_pose(*a, *sc)))?;
    }
    s.add(Instance { mesh: skinned, material: mats[3], transform: Transform { pos: [0.0, -0.2, -3.0], rot: quat([0.0, 0.0, 1.0], 1.57), scale: [1.0; 3] } })?;
    Ok(s)
}
