// bild_kaserne -- (Munster) the ground of the barracks in the scene (game2_core kaserne.rs says where everything is): the slabs of the yards,
// the streets of asphalt, the parade ground's pavers, the paths, their kerbs, the lines of the parking places
//
//   neu     all of it, once, in pieces of FELD metres (the buildings are drawn with the map's others: bild_munster.rs)
//   lichter the lamps that shine near the eye: those of the workshop, at dusk those along the streets and round the yard
//
// The materials come from content/munster/belag.jfs (textures alone); without them everything is of a plain colour.

use alloc::vec::Vec;

use game2_core::kaserne::{self, Belag, ECKEN, FLAECHEN, HAEUSER};
use game2_core::munster::{wurf, Gelaende, LAGER_Y};
use physics::math::{sincos, sqrt};
use physics::Vec3;
use render3d::{Instance, Light, Material, MaterialId, MeshData, Renderer, Scene, Transform};

/// the parts of belag.jfs, in the order of `neu`'s materials
pub const TEILE: [&str; 5] = ["belag asphalt", "belag pflaster", "belag platten", "belag bord", "belag strich"];

/// the side of a piece (m): what is out of sight is not drawn
const FELD: f64 = 120.0;
/// how wide the kerbs are beside a street and beside a path, how high they stand over it
const BORD: [f64; 2] = [0.14, 0.07];
const BORD_H: f64 = 0.022;

/// faces of one material in one piece of the ground
struct Netz {
    stoff: usize,
    feld: [i64; 2],
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    ix: Vec<u32>,
}

#[derive(Default)]
struct Netze(Vec<Netz>);

impl Netze {
    /// the piece a place lies in
    fn von(&mut self, stoff: usize, x: f64, z: f64) -> &mut Netz {
        let feld = [((x + 1200.0) / FELD) as i64, (z / FELD) as i64];
        let k = match self.0.iter().position(|n| n.stoff == stoff && n.feld == feld) {
            Some(k) => k,
            None => {
                self.0.push(Netz { stoff, feld, p: Vec::new(), n: Vec::new(), uv: Vec::new(), ix: Vec::new() });
                self.0.len() - 1
            }
        };
        &mut self.0[k]
    }
}

impl Netz {
    /// the middle of its piece
    fn mitte(&self) -> [f64; 2] {
        [(self.feld[0] as f64 + 0.5) * FELD - 1200.0, (self.feld[1] as f64 + 0.5) * FELD]
    }

    /// a flat face of points (x, height over the ground, z), seen from the side its normal says
    fn flaeche(&mut self, e: &[[f64; 3]], n: [f64; 3], uv: impl Fn(usize) -> [f64; 2]) {
        let (o, m) = (self.p.len() as u32, self.mitte());
        for (i, q) in e.iter().enumerate() {
            self.p.push([(q[0] - m[0]) as f32, (LAGER_Y + q[1]) as f32, (q[2] - m[1]) as f32]);
            self.n.push(n.map(|v| v as f32));
            self.uv.push(uv(i).map(|v| v as f32));
        }
        let d = |a: usize, b: usize| [e[b][0] - e[a][0], e[b][1] - e[a][1], e[b][2] - e[a][2]];
        for i in 1..e.len() as u32 - 1 {
            let (u, v) = (d(0, i as usize), d(0, i as usize + 1));
            let k = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            if k[0] * n[0] + k[1] * n[1] + k[2] * n[2] > 0.0 {
                self.ix.extend([o, o + i, o + i + 1]);
            } else {
                self.ix.extend([o, o + i + 1, o + i]);
            }
        }
    }

    fn eben(&mut self, k: [f64; 4], y: f64, uv: impl Fn(usize) -> [f64; 2]) {
        self.flaeche(&[[k[0], y, k[1]], [k[2], y, k[1]], [k[2], y, k[3]], [k[0], y, k[3]]], [0.0, 1.0, 0.0], uv);
    }
}

/// a rectangle of slabs or of a street, in pieces about as large as its texture is laid
fn belegen(m: &mut Netze, k: [f64; 4], b: Belag) {
    let (stoff, je) = match b {
        Belag::Beton => (5, 4.5),
        Belag::Asphalt => (0, 8.0),
        Belag::Pflaster => (1, 3.2),
        Belag::Platten => (2, 4.0),
    };
    let (w, h) = (k[2] - k[0], k[3] - k[1]);
    // (asphalt goes along its street, its texture once across; a path's slabs are never cut along it)
    let ganz = |l: f64| ((l / je + 0.5) as i64).max(1);
    let (nx, nz) = (ganz(w), ganz(h));
    for j in 0..nz {
        for i in 0..nx {
            let x = [i, i + 1].map(|i| k[0] + w * i as f64 / nx as f64);
            let z = [j, j + 1].map(|j| k[1] + h * j as f64 / nz as f64);
            let wurf = (wurf(x[0] as i64, z[0] as i64, 79) * 8.0) as u32;
            let ecke = |i: usize| [f64::from(u8::from(i == 1 || i == 2)), f64::from(u8::from(i > 1))];
            let (art, nr) = (b_art(b), [i, j]);
            m.von(stoff, 0.5 * (x[0] + x[1]), 0.5 * (z[0] + z[1])).eben([x[0], z[0], x[1], z[1]], 0.0, |i| {
                let [a, b] = ecke(i);
                match art {
                    // (each slab turned or mirrored by its place: no crack comes back in rows)
                    0 => {
                        let t = if wurf & 1 != 0 { [b, a] } else { [a, b] };
                        [if wurf & 2 != 0 { 1.0 - t[0] } else { t[0] }, if wurf & 4 != 0 { 1.0 - t[1] } else { t[1] }]
                    }
                    // (every other piece mirrored along the way: its lanes and cracks run on)
                    1 if w > h => [b, (nr[0] + i64::from(a > 0.5) & 1) as f64],
                    1 => [a, (nr[1] + i64::from(b > 0.5) & 1) as f64],
                    _ if w > h => [(z[0] + b * (z[1] - z[0])) / je, (x[0] + a * (x[1] - x[0])) / je],
                    _ => [(x[0] + a * (x[1] - x[0])) / je, (z[0] + b * (z[1] - z[0])) / je],
                }
            });
        }
    }
}

fn b_art(b: Belag) -> u8 {
    match b {
        Belag::Beton => 0,
        Belag::Asphalt => 1,
        _ => 2,
    }
}

/// a length of kerb from a to b, the green on the side `aus` points to
fn bord(m: &mut Netze, a: [f64; 2], b: [f64; 2], aus: [[f64; 2]; 2], breit: f64, weg: [f64; 2]) {
    let n = m.von(3, 0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]));
    let q = |p: [f64; 2], w: [f64; 2], ab: f64, y: f64| [p[0] + w[0] * ab, y, p[1] + w[1] * ab];
    let quer = [0.5 * (aus[0][0] + aus[1][0]), 0.5 * (aus[0][1] + aus[1][1])];
    let l = |i: usize| if i == 0 || i == 3 { weg[0] / 4.0 } else { weg[1] / 4.0 };
    // the side to the street, the top, the side to the green (down into the ground)
    n.flaeche(&[q(a, aus[0], 0.0, 0.0), q(b, aus[1], 0.0, 0.0), q(b, aus[1], 0.0, BORD_H), q(a, aus[0], 0.0, BORD_H)], [-quer[0], 0.0, -quer[1]], |i| [l(i), if i > 1 { 0.05 } else { 0.0 }]);
    n.flaeche(&[q(a, aus[0], 0.0, BORD_H), q(b, aus[1], 0.0, BORD_H), q(b, aus[1], breit, BORD_H), q(a, aus[0], breit, BORD_H)], [0.0, 1.0, 0.0], |i| [l(i), if i > 1 { 0.30 } else { 0.05 }]);
    n.flaeche(&[q(a, aus[0], breit, BORD_H), q(b, aus[1], breit, BORD_H), q(b, aus[1], breit, -0.20), q(a, aus[0], breit, -0.20)], [quer[0], 0.0, quer[1]], |i| [l(i), if i > 1 { 0.55 } else { 0.30 }]);
}

/// a kerb there: the street ends at the green
fn gruen(x: f64, z: f64) -> bool {
    kaserne::belag(x, z).is_none() && !(x.abs() < 210.0 && z < 862.2) && !HAEUSER.iter().any(|h| {
        let k = h.boden();
        x > k[0] - 0.05 && x < k[2] + 0.05 && z > k[1] - 0.05 && z < k[3] + 0.05
    })
}

/// beside a rounded corner: the kerb there goes round it
fn in_rundung(x: f64, z: f64) -> bool {
    ECKEN.iter().any(|e| {
        let (u, v) = ((x - e[0]) * e[2], (z - e[1]) * e[3]);
        u > 0.0 && v > 0.0 && u.max(v) < e[4] && u.min(v) < 0.35
    })
}

fn borde(m: &mut Netze) {
    const JE: f64 = 0.5;
    for (k, b) in FLAECHEN {
        let breit = if b == Belag::Platten { BORD[1] } else { BORD[0] };
        for (a, e, aus) in [([k[0], k[1]], [k[2], k[1]], [0.0, -1.0]), ([k[0], k[3]], [k[2], k[3]], [0.0, 1.0]), ([k[0], k[1]], [k[0], k[3]], [-1.0, 0.0]), ([k[2], k[1]], [k[2], k[3]], [1.0, 0.0])] {
            let l = (e[0] - a[0]) + (e[1] - a[1]);
            let v = [(e[0] - a[0]) / l, (e[1] - a[1]) / l];
            let n = (l / JE + 0.5) as usize;
            let s = l / n as f64;
            let ort = |i: usize| [a[0] + v[0] * s * i as f64, a[1] + v[1] * s * i as f64];
            // (lengths of up to 12 m where the green lies beside it)
            let mut von: Option<usize> = None;
            for i in 0..=n {
                let p = [a[0] + v[0] * s * (i as f64 + 0.5) + aus[0] * 0.3, a[1] + v[1] * s * (i as f64 + 0.5) + aus[1] * 0.3];
                let da = i < n && gruen(p[0], p[1]) && !in_rundung(p[0], p[1]);
                match von {
                    None if da => von = Some(i),
                    Some(j) if !da || i - j >= 24 => {
                        bord(m, ort(j), ort(i), [aus, aus], breit, [s * j as f64, s * i as f64]);
                        von = da.then_some(i);
                    }
                    _ => {}
                }
            }
        }
    }
    // ---- the rounded corners: their surface, their kerb
    for e in ECKEN {
        const N: usize = 10;
        let [x, z, sx, sz, r] = e;
        let bogen: Vec<([f64; 2], [f64; 2])> = (0..=N).map(|i| {
            let (s, c) = sincos(core::f64::consts::FRAC_PI_2 * i as f64 / N as f64);
            // (from the edge along x round to the one along z)
            ([x + sx * r * (1.0 - s), z + sz * r * (1.0 - c)], [sx * s, sz * c])
        }).collect();
        let Some(b) = kaserne::belag(x + 0.05 * sx, z + 0.05 * sz) else { continue };
        let (stoff, je) = if b == Belag::Asphalt { (0, 8.0) } else { (5, 4.5) };
        for w in bogen.windows(2) {
            let p = [[x, 0.0, z], [w[0].0[0], 0.0, w[0].0[1]], [w[1].0[0], 0.0, w[1].0[1]]];
            m.von(stoff, x, z).flaeche(&p, [0.0, 1.0, 0.0], |i| [(p[i][0] - x) / je, (p[i][2] - z) / je]);
        }
        let mut weg = 0.0;
        for w in bogen.windows(2) {
            let l = core::f64::consts::FRAC_PI_2 * r / N as f64;
            bord(m, w[0].0, w[1].0, [w[0].1, w[1].1], BORD[0], [weg, weg + l]);
            weg += l;
        }
    }
}

/// `beton`: the ground's slabs (bild_munster.rs); `belag`: the materials of TEILE
pub fn neu(r: &mut Renderer, s: &mut Scene, beton: MaterialId, belag: Option<Vec<MaterialId>>) -> gpu::Result<()> {
    let mut stoffe = match belag {
        Some(v) => v,
        None => {
            let mut v = Vec::new();
            for c in [[0.13, 0.13, 0.13], [0.33, 0.31, 0.28], [0.38, 0.37, 0.34], [0.34, 0.34, 0.32], [0.70, 0.69, 0.64]] {
                v.push(r.add_material(&Material { roughness: 0.95, ..Material::color(c[0], c[1], c[2]) })?);
            }
            v
        }
    };
    stoffe.push(beton);
    let mut m = Netze::default();
    for (k, b) in FLAECHEN {
        belegen(&mut m, k, b);
    }
    borde(&mut m);
    // ---- the lines of the parking places (a little over the slabs)
    for k in kaserne::striche() {
        m.von(4, 0.5 * (k[0] + k[2]), 0.5 * (k[1] + k[3])).eben(k, 0.004, |i| [if i == 1 || i == 2 { k[2] } else { k[0] }, if i > 1 { k[3] } else { k[1] }]);
    }
    // ---- the sports ground's lines (chalk on the grass)
    for k in kaserne::linien() {
        m.von(4, 0.5 * (k[0] + k[2]), 0.5 * (k[1] + k[3])).eben(k, 0.02, |i| [if i == 1 || i == 2 { k[2] } else { k[0] }, if i > 1 { k[3] } else { k[1] }]);
    }
    for n in &m.0 {
        let [x, z] = n.mitte();
        let mesh = r.add_mesh(&MeshData { positions: &n.p, normals: &n.n, uvs: &n.uv, indices: &n.ix })?;
        s.add(Instance { mesh, material: stoffe[n.stoff], transform: Transform::at([x, 0.0, z]) })?;
    }
    Ok(())
}

/// how strong the workshop's lamps are, how strong one along a street; how far they reach (m)
const HALLE: [f64; 2] = [15.0, 13.0];
const STRASSE: [f64; 2] = [42.0, 22.0];
const WEG: [f64; 2] = [14.0, 12.0];

/// the lamps that shine near the eye (render3d's lights know no walls: they reach hardly beyond the hall's): the workshop's by day too, it is
/// dim under its roof; those along the streets, the paths and round the yard at dusk, the eight nearest.  All of them fade in and out with the distance
pub fn lichter(g: &Gelaende, auge: Vec3, daemmerung: bool) -> Vec<Light> {
    let mut l = Vec::new();
    let weit = |x: f64, z: f64| sqrt((x - auge.x) * (x - auge.x) + (z - auge.z) * (z - auge.z));
    let [x0, z0, x1, z1] = HAEUSER[kaserne::WERKSTATT].boden();
    let k = ((95.0 - weit(0.5 * (x0 + x1), 0.5 * (z0 + z1))) / 30.0).clamp(0.0, 1.0);
    if k > 0.0 {
        let [a, b] = [kaserne::SPUREN[4], kaserne::SPUREN[0]];
        for i in 0..3 {
            for z in [0.27, 0.73] {
                l.push(Light::point([a + (b - a) * (0.08 + 0.42 * i as f64), LAGER_Y + 6.2, z0 + (z1 - z0) * z], [1.0, 0.95, 0.86], (HALLE[0] * k) as f32, Some(HALLE[1] as f32)));
            }
        }
    }
    if daemmerung {
        const ZAHL: usize = 8;
        const WEIT: f64 = 130.0;
        let mut nah: Vec<(f64, Vec3, [f64; 2])> = g.bauten.iter().filter(|b| matches!(b.art, "lampe" | "k_wegelampe")).filter_map(|b| {
            let d = weit(b.ort.x, b.ort.z);
            let (s, c) = sincos(b.gier);
            (d < WEIT).then(|| if b.art == "lampe" { (d, b.ort + Vec3::new(1.5 * s, 7.2, 1.5 * c), STRASSE) } else { (d, b.ort + Vec3::new(0.0, 3.6, 0.0), WEG) })
        }).collect();
        nah.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ende = nah.get(ZAHL).map_or(WEIT, |n| n.0);
        for (d, o, [hell, weit]) in nah.into_iter().take(ZAHL) {
            let k = ((ende - d) / 25.0).clamp(0.0, 1.0);
            l.push(Light::point(o.to_array(), [1.0, 0.86, 0.62], (hell * k) as f32, Some(weit as f32)));
        }
    }
    l
}
