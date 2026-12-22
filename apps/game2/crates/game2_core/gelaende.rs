// gelaende -- (the terrain wave, S38) the ground of Gerbersheim: how high it lies at (x, z), the same numbers the content's scripts
// build the town on (content/stadt/gelaende.jfs reads the same file, modeltool's geom.terrain is the same Heightfield)
//
//   Gelaende      the grids of content/stadt/gelaende_daten.jfs (made by tools/gelaende.py from the approved points,
//                 hoehenpunkte.jfs): the town, Erlenried and Gut Lindenhof every 4 m, the valley every 8 m
//   hoehe         metres over the market's pavement: where a pavement, a lane, a yard lies; a roadway 15 cm lower, as in the flat town
//   neigung       the ground's rise a metre along x and z, without a step between the grid's triangles
//   wasser        the river's surface
//
// The ground is the surface of the grid's triangles (each cell cut from (i, j) to (i + 1, j + 1)): the baked ground is cut along the same
// lines (Heightfield::drape), so what stands on hoehe() stands on the picture and on the collision.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::height::Heightfield;

use crate::daten::{Daten, Wert};

pub const GELAENDE_JFS: &str = include_str!("../../content/stadt/gelaende_daten.jfs");

/// a grid of the ground
#[derive(Clone, Debug)]
pub struct Raster {
    pub name: String,
    pub feld: Heightfield,
    /// [x0, z0, x1, z1]
    pub bereich: [f64; 4],
}

/// the ground of the town and its valley
#[derive(Clone, Debug)]
pub struct Gelaende {
    /// the finest first; the last holds all of the valley
    pub raster: Vec<Raster>,
    /// the river's surface: two places along z and how high it lies there
    spiegel: [[f64; 2]; 2],
    /// from z to z the river runs between quay walls (the ground does not know its bed there); before and after in a bed in the ground
    pub stadtufer: [f64; 2],
    /// the railway's line: (x, z), the height of its ground
    pub bahn: Vec<[f64; 3]>,
    /// where the railway runs in a tunnel: from z to z
    pub tunnel: Vec<[f64; 2]>,
}

fn feld<'a>(w: Option<&'a Wert>, name: &str) -> Result<&'a Wert, String> {
    w.and_then(|w| w.get(name)).ok_or_else(|| format!("gelaende_daten.jfs: {name} fehlt"))
}

impl Gelaende {
    pub fn eingebaut() -> Result<Gelaende, String> {
        Gelaende::lesen(GELAENDE_JFS)
    }

    pub fn lesen(text: &str) -> Result<Gelaende, String> {
        let d = Daten::lesen(text).map_err(|e| format!("gelaende_daten.jfs: {e}"))?;
        let zahl = |w: Option<&Wert>, n: &str| feld(w, n)?.zahl().ok_or_else(|| format!("gelaende_daten.jfs: {n} ist keine Zahl"));
        let zwei = |w: &Wert| w.zahlen::<2>().ok_or_else(|| String::from("gelaende_daten.jfs: zwei Zahlen erwartet"));
        let mut raster = Vec::new();
        for r in d.get("raster").and_then(|r| r.liste()).ok_or("gelaende_daten.jfs: raster fehlt")? {
            let r = Some(r);
            let (nx, nz) = (zahl(r, "nx")? as usize, zahl(r, "nz")? as usize);
            let (x0, z0, s) = (zahl(r, "x0")?, zahl(r, "z0")?, zahl(r, "step")?);
            // (whole steps of `unit`, as Heightfield::to_steps writes them)
            let stufen: Vec<i64> = feld(r, "rows")?.liste().unwrap_or(&[]).iter().flat_map(|z| z.liste().unwrap_or(&[])).filter_map(|v| v.zahl()).map(|v| v as i64).collect();
            let mut f = Heightfield::new(nx, nz, s, [x0, z0], 0).map_err(|e| format!("gelaende_daten.jfs: {}", e.message()))?;
            f.set_steps(zahl(r, "unit")?, &stufen).map_err(|e| format!("gelaende_daten.jfs: {}", e.message()))?;
            let name = String::from(feld(r, "name")?.text().unwrap_or(""));
            raster.push(Raster { name, feld: f, bereich: [x0, z0, x0 + s * (nx - 1) as f64, z0 + s * (nz - 1) as f64] });
        }
        if raster.is_empty() {
            return Err(String::from("gelaende_daten.jfs: kein Raster"));
        }
        let w = d.get("wasser");
        let (z, h) = (zwei(feld(w, "z")?)?, zwei(feld(w, "spiegel")?)?);
        let b = d.get("bahn");
        let punkte = feld(b, "punkte")?.liste().unwrap_or(&[]).iter().filter_map(|p| p.zahlen::<3>()).collect();
        let tunnel = feld(b, "tunnel")?.liste().unwrap_or(&[]).iter().filter_map(|p| p.zahlen::<2>()).collect();
        Ok(Gelaende { raster, spiegel: [[z[0], h[0]], [z[1], h[1]]], stadtufer: zwei(feld(w, "stadt")?)?, bahn: punkte, tunnel })
    }

    /// the finest grid that holds (x, z), else the valley's (whose border's height goes on beyond it)
    pub fn raster_bei(&self, x: f64, z: f64) -> &Raster {
        let da = |r: &&Raster| x >= r.bereich[0] && z >= r.bereich[1] && x <= r.bereich[2] && z <= r.bereich[3];
        self.raster.iter().find(da).unwrap_or(&self.raster[self.raster.len() - 1])
    }

    /// the ground at (x, z): metres over the market's pavement
    pub fn hoehe(&self, x: f64, z: f64) -> f64 {
        self.raster_bei(x, z).feld.surface(x, z).0
    }

    /// how the ground rises there: metres a metre along x, along z
    pub fn neigung(&self, x: f64, z: f64) -> [f64; 2] {
        self.raster_bei(x, z).feld.slope(x, z)
    }

    /// the river's surface beside z
    pub fn wasser(&self, z: f64) -> f64 {
        let [a, b] = self.spiegel;
        a[1] + (b[1] - a[1]) * ((z - a[0]) / (b[0] - a[0]))
    }
}
