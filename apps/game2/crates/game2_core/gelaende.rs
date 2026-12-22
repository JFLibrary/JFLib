// gelaende -- (the terrain wave, S38) the ground of Gerbersheim: how high it lies at (x, z), the same numbers the content's scripts
// build the town on (content/stadt/gelaende.jfs reads the same file, modeltool's geom.terrain is the same Heightfield)
//
//   Gelaende      the grids of content/stadt/gelaende_daten.jfs (made by tools/gelaende.py from the approved points,
//                 hoehenpunkte.jfs): the town, Erlenried and Gut Lindenhof every 4 m, the valley every 8 m
//   hoehe         metres over the market's pavement: where a pavement, a lane, a yard lies; a roadway 15 cm lower, as in the flat town
//   neigung       the ground's rise a metre along x and z, without a step between the grid's triangles
//   ueber         how high a point lies over the flat plan (over the pavement of the flat town, whatever the hill under it)
//   aufgesetzt    how something with four wheels (or a horse on its hooves) stands there
//   gleis         the railway's ground beside z (it is not the ground's grid: the line has its own even slopes)
//   wasser        the river's surface
//
// The ground is the surface of the grid's triangles (each cell cut from (i, j) to (i + 1, j + 1)): the baked ground is cut along the same
// lines (Heightfield::drape), so what stands on hoehe() stands on the picture and on the collision.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::height::Heightfield;
use physics::math::{atan2, sincos};
use physics::{Iso, Quat, Vec3};

use crate::daten::{Daten, Wert};

pub const GELAENDE_JFS: &str = include_str!("../../content/stadt/gelaende_daten.jfs");

/// a grid of the ground
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    pub name: String,
    pub feld: Heightfield,
    /// [x0, z0, x1, z1]
    pub bereich: [f64; 4],
}

/// the ground of the town and its valley
#[derive(Clone, Debug, PartialEq)]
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

    /// how high a point lies over the flat plan: 0 on a pavement, -0.15 on a roadway, on every hill
    pub fn ueber(&self, p: Vec3) -> f64 {
        p.y - self.hoehe(p.x, p.z)
    }

    /// a point given over the flat plan, in the world
    pub fn welt(&self, p: Vec3) -> Vec3 {
        Vec3::new(p.x, p.y + self.hoehe(p.x, p.z), p.z)
    }

    /// what stands at (x, z) on wheels `vorn` before and `hinten` behind that place and `quer` to both sides, looking along `gier` (-z at
    /// 0), on ground that lies `flach` over the flat plan: its placement, tilted with the ground under the wheels
    pub fn aufgesetzt(&self, [x, z]: [f64; 2], gier: f64, [vorn, hinten, quer]: [f64; 3], flach: f64) -> Iso {
        let (s, c) = sincos(gier);
        // (ahead: (-s, -c); to the right: (c, -s))
        let h = |v: f64, r: f64| self.hoehe(x - s * v + c * r, z - c * v - s * r);
        let (vr, vl, hr, hl) = (h(vorn, quer), h(vorn, -quer), h(-hinten, quer), h(-hinten, -quer));
        let (hv, hh) = (0.5 * (vr + vl), 0.5 * (hr + hl));
        let nick = atan2(hv - hh, vorn + hinten);
        let roll = atan2(vr + hr - vl - hl, 4.0 * quer);
        let rot = Quat::from_axis_angle(Vec3::Y, gier).mul(Quat::from_axis_angle(Vec3::X, nick)).mul(Quat::from_axis_angle(Vec3::Z, roll));
        Iso::new(Vec3::new(x, hh + (hv - hh) * hinten / (vorn + hinten) + flach, z), rot)
    }

    /// the ground of the railway's line at z (it runs from north to south; content/welt/gleise.jfs lays rails and sleepers on the same)
    pub fn gleis(&self, z: f64) -> f64 {
        let b = &self.bahn;
        let i = b.partition_point(|p| p[1] <= z).clamp(1, b.len().max(2) - 1);
        match (b.get(i - 1), b.get(i)) {
            (Some(p), Some(q)) => p[2] + (q[2] - p[2]) * (z - p[1]) / (q[1] - p[1]),
            _ => 0.0,
        }
    }

    /// the river's surface beside z
    pub fn wasser(&self, z: f64) -> f64 {
        let [a, b] = self.spiegel;
        a[1] + (b[1] - a[1]) * ((z - a[0]) / (b[0] - a[0]))
    }
}
