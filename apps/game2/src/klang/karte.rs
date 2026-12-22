// klang/karte -- (wave 5) what the town's sound knows of the town: the ground under a foot or a wheel, a square metre each, and
// the places that sound (the church, the river, the smith, the trees birds sit in, ..), from the plan by
// apps/game2/tools/klangkarte.py

use alloc::vec::Vec;

use game2_core::gelaende::Gelaende;
use physics::Vec3;

use super::synth::Grund;

const BODEN: &[u8] = include_bytes!("../../content/klang/boden.karte");
const ORTE: &str = include_str!("../../content/klang/orte.txt");

/// the file's kinds: 5 is water
const WASSER: u8 = 5;

pub struct Karte {
    x0: i32,
    z0: i32,
    b: i32,
    /// where each row's runs begin in BODEN
    zeilen: Vec<u32>,
    pub kirche: Vec3,
    pub schmiede: Vec3,
    pub muehle: Vec3,
    pub wehr: Vec3,
    pub schloss: Vec3,
    pub bahnhof: Vec3,
    pub bruecke: Vec3,
    pub markt: Vec3,
    pub gleis: Vec<Vec3>,
    pub brunnen: Vec<Vec3>,
    pub gasthaus: Vec<Vec3>,
    /// the river's middle and its width
    pub fluss: Vec<(Vec3, f64)>,
    pub baeume: Vec<Vec3>,
    gelaende: Gelaende,
}

impl Karte {
    /// the built-in files (None: not files of klangkarte.py; the group "klang" reads them)
    pub fn eingebaut() -> Option<Karte> {
        let gelaende = Gelaende::eingebaut().ok()?;
        let h = BODEN.get(..12)?;
        if &h[..4] != b"GBK1" {
            return None;
        }
        let i = |k: usize| i16::from_le_bytes([h[k], h[k + 1]]) as i32;
        let u = |k: usize| u16::from_le_bytes([h[k], h[k + 1]]) as i32;
        let (x0, z0, b, hoch) = (i(4), i(6), u(8), u(10));
        let mut zeilen = Vec::with_capacity(hoch as usize);
        let mut p = 12usize;
        for _ in 0..hoch {
            zeilen.push(p as u32);
            let mut n = 0;
            while n < b {
                n += (*BODEN.get(p)? & 31) as i32 + 1;
                p += 1;
            }
            if n != b {
                return None;
            }
        }
        let o = Vec3::ZERO;
        let mut k = Karte { gelaende, x0, z0, b, zeilen, kirche: o, schmiede: o, muehle: o, wehr: o, schloss: o, bahnhof: o, bruecke: o, markt: o, gleis: Vec::new(), brunnen: Vec::new(), gasthaus: Vec::new(), fluss: Vec::new(), baeume: Vec::new() };
        for z in ORTE.lines() {
            let mut w = z.split_whitespace();
            let (Some(art), Some(x), Some(zz)) = (w.next(), w.next().and_then(|v| v.parse::<f64>().ok()), w.next().and_then(|v| v.parse::<f64>().ok())) else { continue };
            // (what sounds stands on the ground, the rails lie on their line, the river has its own height)
            let q = Vec3::new(x, match art {
                "gleis" => k.gelaende.gleis(zz),
                "fluss" | "wehr" => k.gelaende.wasser(zz),
                _ => k.gelaende.hoehe(x, zz),
            }, zz);
            match art {
                "kirche" => k.kirche = q,
                "schmiede" => k.schmiede = q,
                "muehle" => k.muehle = q,
                "wehr" => k.wehr = q,
                "schloss" => k.schloss = q,
                "bahnhof" => k.bahnhof = q,
                "bruecke" => k.bruecke = q,
                "markt" => k.markt = q,
                "gleis" => k.gleis.push(q),
                "brunnen" => k.brunnen.push(q),
                "gasthaus" => k.gasthaus.push(q),
                "fluss" => k.fluss.push((q, w.next().and_then(|v| v.parse().ok()).unwrap_or(30.0))),
                "baum" => k.baeume.push(q),
                _ => {}
            }
        }
        Some(k)
    }

    fn art(&self, x: f64, z: f64) -> u8 {
        let (i, k) = (anim::floor(x) as i64 - self.x0 as i64, anim::floor(z) as i64 - self.z0 as i64);
        if i < 0 || i >= self.b as i64 || k < 0 {
            return 0;
        }
        let Some(&p) = self.zeilen.get(k as usize) else { return 0 };
        let mut n = 0;
        for &r in &BODEN[p as usize..] {
            n += (r & 31) as i64 + 1;
            if i < n {
                return r >> 5;
            }
        }
        0
    }

    /// what lies at a place of the town (beyond the map: grass)
    pub fn grund(&self, x: f64, z: f64) -> Grund {
        match self.art(x, z) {
            1 => Grund::Pflaster,
            2 => Grund::Platten,
            3 => Grund::Kies,
            4 => Grund::Holz,
            _ => Grund::Gras,
        }
    }

    #[allow(dead_code)] // (the group "klang" asks)
    pub fn wasser(&self, x: f64, z: f64) -> bool {
        self.art(x, z) == WASSER
    }

    /// the nearest point of the river's surface to a place, and how far it is (0 on it)
    pub fn fluss_bei(&self, p: Vec3) -> (Vec3, f64) {
        let mut best = (p, f64::INFINITY);
        for w in self.fluss.windows(2) {
            let ((a, wa), (b, wb)) = (w[0], w[1]);
            let ab = b - a;
            let l2 = ab.x * ab.x + ab.z * ab.z;
            let t = (((p.x - a.x) * ab.x + (p.z - a.z) * ab.z) / l2.max(1e-9)).clamp(0.0, 1.0);
            let q = a + ab * t;
            let d = Vec3::new(p.x - q.x, 0.0, p.z - q.z);
            let (l, halb) = (d.length(), 0.5 * (wa + (wb - wa) * t));
            let rand = (l - halb).max(0.0);
            if rand < best.1 {
                // (its bank on this side; on the bridge the water right below)
                best = (if l > halb { q + d * (halb / l) } else { Vec3::new(p.x, q.y, p.z) }, rand);
            }
        }
        best
    }

    /// the railway's place `s` metres south of the station (negative: north), along the rails
    pub fn auf_gleis(&self, s: f64) -> Vec3 {
        let z = self.bahnhof.z + s;
        for w in self.gleis.windows(2) {
            if z >= w[0].z && z <= w[1].z {
                return w[0].lerp(w[1], (z - w[0].z) / (w[1].z - w[0].z).max(1e-9));
            }
        }
        Vec3::new(self.bahnhof.x, self.gelaende.gleis(z), z)
    }
}
