// kraut -- (engine wave 1) what grows on the ground as fields (render3d's plants): the small plants' meshes, made here blade by blade, and the
// mask that says where nothing grows and what vehicles have trodden flat
//
//   schilf      (water) a clump of reeds
//   halme, blume, busch   a tuft of grass, a flower on its stalks, a small bush of heather: the foot at y = 0, +y up
//   Maske                 a sample a metre over the training area: the share that grows, how flat it lies; its changed rectangles

use alloc::vec::Vec;

use base::rng::Pcg32;
use game2_core::munster::{self, Gelaende, HALB};
use physics::math::{sincos, sqrt};
use render3d::{MeshData, MeshId, PlantMask, Renderer, Scene};

#[derive(Default)]
struct Netz {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    i: Vec<u32>,
}

impl Netz {
    fn hoch(self, r: &mut Renderer) -> gpu::Result<MeshId> {
        r.add_mesh(&MeshData { positions: &self.p, normals: &self.n, uvs: &self.uv, indices: &self.i })
    }

    /// a blade: from its foot leaning to `hin` (how far its tip goes), `hoch` high, `breit` at its foot, in so many pieces; its tip a point
    fn halm(&mut self, fuss: [f64; 2], hin: [f64; 2], hoch: f64, breit: f64, stuecke: usize) {
        self.blatt(fuss, hin, hoch, |t| breit * (1.0 - 0.75 * t), stuecke);
    }

    /// (as halm; `breite`: how broad it is along its length, 0 its foot, 1 its tip)
    fn blatt(&mut self, fuss: [f64; 2], hin: [f64; 2], hoch: f64, breite: impl Fn(f64) -> f64, stuecke: usize) {
        let l = sqrt(hin[0] * hin[0] + hin[1] * hin[1]).max(1e-6);
        let (vor, quer) = ([hin[0] / l, hin[1] / l], [-hin[1] / l, hin[0] / l]);
        let o = self.p.len() as u32;
        // (a number of its own for its flutter: plants.wgsl)
        let u = (o * 37 % 64) as f32 / 64.0;
        for s in 0..=stuecke {
            let t = s as f64 / stuecke as f64;
            // (it leaves the ground steeply and bends over)
            let (weg, y) = (l * t * t, hoch * (t - 0.18 * t * t * (l / hoch).min(1.5)));
            let (x, z) = (fuss[0] + vor[0] * weg, fuss[1] + vor[1] * weg);
            let steig = 2.0 * l * t / hoch;
            let m = sqrt(1.0 + steig * steig);
            // (its upper face: up where it lies, outwards where it stands)
            let n = [-(vor[0] / m) as f32 * 0.35, 0.8, -(vor[1] / m) as f32 * 0.35];
            let b = breite(t);
            let seiten: &[f64] = if s == stuecke { &[0.0] } else { &[-0.5, 0.5] };
            for q in seiten {
                self.p.push([(x + quer[0] * b * q) as f32, y as f32, (z + quer[1] * b * q) as f32]);
                self.n.push(n);
                self.uv.push([u, t as f32]);
            }
        }
        for s in 0..stuecke as u32 {
            let a = o + 2 * s;
            if s + 1 == stuecke as u32 {
                self.i.extend([a, a + 1, a + 2]);
            } else {
                self.i.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
        }
    }
}

/// a tuft of `zahl` blades within `weit` metres, `hoch` high
pub fn halme(r: &mut Renderer, zahl: usize, weit: f64, hoch: f64, breit: f64, stuecke: usize, samen: u64) -> gpu::Result<MeshId> {
    let mut w = Pcg32::derive(samen, 41);
    let mut m = Netz::default();
    for k in 0..zahl {
        let (s, c) = sincos((k as f64 + 0.8 * w.f64()) * 2.399_963);
        let d = weit * sqrt((k as f64 + 0.5) / zahl as f64);
        let neig = 0.18 + 0.5 * d / weit + 0.35 * w.f64();
        let (s2, c2) = sincos((w.f64() - 0.5) * 1.6);
        let hin = [(c * c2 - s * s2) * neig * hoch, (s * c2 + c * s2) * neig * hoch];
        m.halm([c * d, s * d], hin, hoch * (0.6 + 0.4 * w.f64()), breit * (0.75 + 0.5 * w.f64()), stuecke);
    }
    m.hoch(r)
}

/// (water) a clump of reeds within `weit` metres, `hoch` high: stalks, each with long leaves that hang over, on some a plume (`fein`; else the
/// leaves alone, broader)
pub fn schilf(r: &mut Renderer, zahl: usize, weit: f64, hoch: f64, fein: bool, samen: u64) -> gpu::Result<MeshId> {
    let mut w = Pcg32::derive(samen, 43);
    let mut m = Netz::default();
    for k in 0..zahl {
        let (s, c) = sincos((k as f64 + 0.7 * w.f64()) * 2.399_963);
        let d = weit * sqrt((k as f64 + 0.5) / zahl as f64);
        let fuss = [c * d, s * d];
        let h = hoch * (0.72 + 0.28 * w.f64());
        let neig = [(w.f64() - 0.5) * 0.30 * h, (w.f64() - 0.5) * 0.30 * h];
        // (the stalk)
        if fein {
            m.blatt(fuss, neig, h, |t| 0.013 - 0.005 * t, 3);
        } else {
            m.halm(fuss, neig, h, 0.05, 2);
        }
        // (a leaf comes out of its stalk narrow, is broadest at a third)
        let spindel = |b: f64| move |t: f64| b * if t < 0.3 { 0.2 + 2.67 * t } else { 1.0 - 0.9 * (t - 0.3) };
        // (its leaves: from half way up on, to all sides)
        let n = if fein { 5 } else { 2 };
        for b in 0..n {
            let t = 0.22 + 0.62 * (b as f64 + 0.5 * w.f64()) / n as f64;
            let (s2, c2) = sincos(core::f64::consts::TAU * (0.38 * b as f64 + w.f64()));
            let lang = h * (0.30 + 0.16 * w.f64());
            let an = m.p.len();
            m.blatt([fuss[0] + neig[0] * t * t, fuss[1] + neig[1] * t * t], [c2 * lang * 0.75, s2 * lang * 0.75], lang, spindel(if fein { 0.034 } else { 0.075 }), if fein { 3 } else { 2 });
            for p in &mut m.p[an..] {
                p[1] += (h * t) as f32;
            }
        }
        // (the plume: thin branches out of the stalk's end, all of them blown to one side)
        if fein && w.f64() < 0.6 {
            let (s2, c2) = sincos(core::f64::consts::TAU * w.f64());
            for b in 0..7 {
                let t = b as f64 / 6.0;
                let (s3, c3) = sincos(2.4 * b as f64);
                let (lang, weg) = (0.24 - 0.08 * t, 0.05 + 0.05 * (1.0 - t));
                let an = m.p.len();
                m.blatt([fuss[0] + neig[0] * (0.88 + 0.12 * t), fuss[1] + neig[1] * (0.88 + 0.12 * t)], [c2 * weg + c3 * 0.045, s2 * weg + s3 * 0.045], lang, spindel(0.024), 2);
                for p in &mut m.p[an..] {
                    p[1] += (h * (0.80 + 0.07 * t)) as f32;
                }
            }
        }
    }
    m.hoch(r)
}

/// the heads of `zahl` flowers on their stalks: a rosette of petals each, `gross` across (the stalks are blades of grass: halme)
pub fn blueten(r: &mut Renderer, zahl: usize, weit: f64, hoch: f64, gross: f64, blaetter: usize, samen: u64) -> gpu::Result<(MeshId, MeshId)> {
    let mut w = Pcg32::derive(samen, 42);
    let (mut kopf, mut stiel) = (Netz::default(), Netz::default());
    for k in 0..zahl {
        let (s, c) = sincos(k as f64 * 2.399_963 + w.f64());
        let d = weit * sqrt((k as f64 + 0.3) / zahl as f64);
        let y = hoch * (0.65 + 0.35 * w.f64());
        let hin = [0.2 * c * y, 0.2 * s * y];
        stiel.halm([c * d, s * d], hin, y, 0.008, 2);
        let mitte = [c * d + hin[0], y * 0.97, s * d + hin[1]];
        let o = kopf.p.len() as u32;
        // (a shallow cup, leaning outwards a little)
        kopf.p.push([mitte[0] as f32, (mitte[1] - 0.10 * gross) as f32, mitte[2] as f32]);
        kopf.n.push([0.0, 1.0, 0.0]);
        kopf.uv.push([0.0, 1.0]);
        for b in 0..2 * blaetter {
            let (sn, cs) = sincos(b as f64 * core::f64::consts::PI / blaetter as f64);
            let rad = 0.5 * gross * if b % 2 == 0 { 1.0 } else { 0.62 };
            let p = [mitte[0] + cs * rad, mitte[1] + 0.12 * gross + 0.25 * rad * (cs * c + sn * s), mitte[2] + sn * rad];
            kopf.p.push(p.map(|v| v as f32));
            kopf.n.push([cs as f32 * 0.3, 0.95, sn as f32 * 0.3]);
            kopf.uv.push([1.0, 1.0]);
        }
        for b in 0..2 * blaetter as u32 {
            kopf.i.extend([o, o + 1 + (b + 1) % (2 * blaetter as u32), o + 1 + b]);
        }
    }
    Ok((kopf.hoch(r)?, stiel.hoch(r)?))
}

/// straws of corn with their ears: `zahl` of them within `weit` metres, `hoch` high, the ears `lang` -> (the ears, the straws)
pub fn korn(r: &mut Renderer, zahl: usize, weit: f64, hoch: f64, lang: f64, dick: f64, ecken: usize, samen: u64) -> gpu::Result<(MeshId, MeshId)> {
    let mut w = Pcg32::derive(samen, 43);
    let (mut aehre, mut halm) = (Netz::default(), Netz::default());
    for k in 0..zahl {
        let (s, c) = sincos(k as f64 * 2.399_963 + 0.7 * w.f64());
        let d = weit * sqrt((k as f64 + 0.4) / zahl as f64);
        let y = hoch * (0.82 + 0.18 * w.f64());
        let (s2, c2) = sincos(core::f64::consts::TAU * w.f64());
        let neig = y * (0.06 + 0.12 * w.f64());
        let hin = [c2 * neig, s2 * neig];
        halm.halm([c * d, s * d], hin, y, if ecken > 2 { 0.007 } else { 0.012 }, 2);
        if ecken > 2 && k % 3 == 0 {
            // (a leaf that has bent over)
            halm.halm([c * d, s * d], [c2 * 0.24, s2 * 0.24], y * 0.55, 0.014, 3);
        }
        // the ear: a spindle that nods
        let l = sqrt(hin[0] * hin[0] + hin[1] * hin[1]).max(1e-6);
        let fuss = [c * d + hin[0] * 0.97, y * (1.0 - 0.18 * (l / y)) * 0.985, s * d + hin[1] * 0.97];
        let spitze = [fuss[0] + 0.42 * lang * hin[0] / l, fuss[1] + 0.88 * lang, fuss[2] + 0.42 * lang * hin[1] / l];
        let mitte = [0, 1, 2].map(|i| fuss[i] + 0.42 * (spitze[i] - fuss[i]));
        let u = (aehre.p.len() * 37 % 64) as f32 / 64.0;
        let o = aehre.p.len() as u32;
        let e = ecken as u32;
        for (p, t) in [(fuss, 0.86f32), (spitze, 1.0)] {
            aehre.p.push(p.map(|v| v as f32));
            aehre.n.push([0.0, 1.0, 0.0]);
            aehre.uv.push([u, t]);
        }
        for i in 0..ecken {
            let (sn, cs) = sincos(i as f64 * core::f64::consts::TAU / ecken as f64 + 0.4);
            aehre.p.push([(mitte[0] + dick * cs) as f32, mitte[1] as f32, (mitte[2] + dick * sn) as f32]);
            aehre.n.push([(0.8 * cs) as f32, 0.6, (0.8 * sn) as f32]);
            aehre.uv.push([u, 0.93]);
        }
        if ecken > 2 {
            for i in 0..e {
                let (a, b) = (o + 2 + i, o + 2 + (i + 1) % e);
                aehre.i.extend([o, a, b, o + 1, b, a]);
            }
        } else {
            aehre.i.extend([o, o + 2, o + 1, o, o + 1, o + 3]);
        }
    }
    Ok((aehre.hoch(r)?, halm.hoch(r)?))
}

/// the mask of the training area: a sample a metre (its row: z), the share that grows and how flat it lies
pub struct Maske {
    n: usize,
    d: Vec<[u8; 2]>,
    /// the samples that changed: [x, z, x, z) of one rectangle
    neu: Option<[usize; 4]>,
}

impl Maske {
    pub fn neu(g: &Gelaende) -> Maske {
        let n = munster::N;
        let mut d = Vec::with_capacity(n * n);
        for k in 0..n {
            for i in 0..n {
                let (x, z) = (i as f64 - HALB, k as f64 - HALB);
                // (a little beyond the slabs' edge too: nothing grows through a joint)
                let beton = [(0.0, 0.0), (0.9, 0.0), (-0.9, 0.0), (0.0, 0.9), (0.0, -0.9)].iter().any(|(a, b)| g.beton_da(x + a, z + b));
                // (in the back of the barracks paths of 2 m lie in the grass: the tufts keep clear of them)
                let beton = beton || game2_core::kaserne::drin(x, z) && (0..8).any(|i| { let (s, c) = sincos(core::f64::consts::FRAC_PI_4 * i as f64); g.beton_da(x + 1.5 * c, z + 1.5 * s) });
                let wald = munster::wald(x, z);
                let v = if beton { 0.0 } else { 1.0 - 0.8 * munster::stufe(0.55, 0.9, wald) };
                // (mown where men look after it)
                let platz = (x.abs() < 345.0 && (z - 900.0).abs() < 235.0) || ((x - 520.0).abs() < 140.0 && (z - 800.0).abs() < 130.0);
                // (the sports ground is played on)
                let sport = x > game2_core::kaserne::SPORT[0] - 1.0 && x < game2_core::kaserne::SPORT[2] + 1.0 && z > game2_core::kaserne::SPORT[1] - 1.0 && z < game2_core::kaserne::SPORT[3] + 1.0;
                // (the infantry's range: short; bare under its stands)
                let (platz, v) = (platz || game2_core::schiessbahn::kurz(x, z), if game2_core::schiessbahn::kahl(x, z) { 0.0 } else { v });
                // ((water) nothing in it but reeds at its edge, and none of them where one drives in: fluss.rs)
                let v = if x > 690.0 && g.spiegel(x, z).is_some() { v * munster::stufe(0.55, 0.42, g.wasser(x, z)) * game2_core::fluss::natur(x, z) } else { v };
                d.push([(255.0 * v * if sport { 0.08 } else if platz { 0.35 } else { 1.0 }) as u8, if platz { 150 } else { 0 }]);
            }
        }
        let mut m = Maske { n, d, neu: None };
        // the buildings: nothing under them
        for b in &g.bauten {
            // (the barracks' things: what stands on slabs has nothing under it already, kaserne.rs)
            if game2_core::kaserne::bauten().any(|k| k.0 == b.art && (k.1 - b.ort.x).abs() < 0.1 && (k.2 - b.ort.z).abs() < 0.1) {
                m.setzen(b.ort.x, b.ort.z, 0.6, |q| q[0] = 0);
                continue;
            }
            let r = match b.art {
                "halle" | "hangar" => 16.0,
                "kaserne" => 12.0,
                "findling" | "igel" => 1.2,
                a if a.starts_with("drohne") => 1.2,
                "lampe" | "bahnschild" | "windsack" => 0.6,
                "schiessaufsicht" => 2.6,
                s if s.starts_with("fluss") => 0.6,
                s if s.starts_with("schiess") => 0.6,
                _ => 8.0,
            };
            m.setzen(b.ort.x, b.ort.z, r, |q| q[0] = 0);
            // (its slab goes on beside the roof, for the bombs: content/munster/waffenausgabe.jfs)
            if b.art == "waffenausgabe" {
                let (sin, cos) = sincos(b.gier);
                for u in [8.0, 12.0] {
                    m.setzen(b.ort.x + u * cos, b.ort.z - u * sin, 4.0, |q| q[0] = 0);
                }
            }
        }
        m.neu = None;
        m
    }

    /// `f` on every sample within r of a place
    pub fn setzen(&mut self, x: f64, z: f64, r: f64, f: impl Fn(&mut [u8; 2])) {
        let i = |v: f64| (v + HALB).clamp(0.0, (self.n - 1) as f64);
        let (x0, x1, z0, z1) = ((i(x - r) + 0.999) as usize, i(x + r) as usize, (i(z - r) + 0.999) as usize, i(z + r) as usize);
        for k in z0..=z1 {
            for j in x0..=x1 {
                let (a, b) = (j as f64 - HALB - x, k as f64 - HALB - z);
                if a * a + b * b <= r * r {
                    let q = &mut self.d[k * self.n + j];
                    let alt = *q;
                    f(q);
                    if *q != alt {
                        self.neu = Some(self.neu.map_or([j, k, j + 1, k + 1], |n| [n[0].min(j), n[1].min(k), n[2].max(j + 1), n[3].max(k + 1)]));
                    }
                }
            }
        }
    }

    pub fn anfangs(&self, s: &mut Scene) -> gpu::Result<()> {
        self.anfangs_bei(s, 0.0)
    }

    /// (the region) the mask with its middle so far in the east
    pub fn anfangs_bei(&self, s: &mut Scene, ost: f64) -> gpu::Result<()> {
        s.set_plant_mask(Some(&PlantMask::new([ost - HALB, -HALB], 1.0, self.n as u32, self.n as u32, &self.d)))
    }

    /// what changed since the last time, into the scene
    pub fn nachsenden(&mut self, s: &mut Scene) -> gpu::Result<()> {
        let Some([x0, z0, x1, z1]) = self.neu.take() else { return Ok(()) };
        let mut v = Vec::with_capacity((x1 - x0) * (z1 - z0));
        for k in z0..z1 {
            v.extend_from_slice(&self.d[k * self.n + x0..k * self.n + x1]);
        }
        s.update_plant_mask([x0 as u32, z0 as u32], [(x1 - x0) as u32, (z1 - z0) as u32], &v)
    }
}
