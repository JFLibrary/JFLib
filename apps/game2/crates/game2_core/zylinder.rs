// zylinder -- (Munster) hydraulic rams that follow what they push: a barrel that turns on one part, a rod in it whose eye sits on another.  Who
// moves the arm sets the arm's joints; the rams' own two (turn and slide) follow from them, for the eye alone (the picture, not the force)
//
//   Zylinder     one ram: its two joints, the joint its rod's eye is on and where there
//   stellen      sets them all from the other joints' values
//
// A vehicle's masse.jfs: ZYLINDER = [{dreh: "zylinder", schub: "kolben", an: "hakenarm", auge: [x, y, z]}, ...].  The barrel's joint turns about its
// `achse`, the rod's slides along its own; at rest (`ruhe`) both must stand as they are worked out here, that is checked as the file is read.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::math::atan2;
use physics::{Iso, Vec3};

use crate::bauart::{Bauart, Gelenk};
use crate::daten::Wert;
use crate::panzer::{an_iso, gelenk_iso};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zylinder {
    pub dreh: usize,
    pub schub: usize,
    pub an: usize,
    pub auge: Vec3,
    /// from the barrel's bolt to the eye with the rod all the way in
    pub lang: f64,
}

pub fn lesen(w: Option<&Wert>, gelenke: &[Gelenk]) -> Result<Vec<Zylinder>, String> {
    let mut v = Vec::new();
    for z in w.and_then(|v| v.liste()).unwrap_or(&[]) {
        let k = |n: &str| z.get(n).and_then(|v| v.text()).and_then(|t| gelenke.iter().position(|g| g.name == t)).ok_or_else(|| format!("ZYLINDER: {n}: das Gelenk gibt es nicht"));
        let a = z.get("auge").and_then(|v| v.zahlen::<3>()).ok_or("ZYLINDER: auge: [x, y, z] erwartet")?;
        let lang = z.get("lang").and_then(|v| v.zahl()).ok_or("ZYLINDER: lang: eine Zahl erwartet")?;
        v.push(Zylinder { dreh: k("dreh")?, schub: k("schub")?, an: k("an")?, auge: Vec3::new(a[0], a[1], a[2]), lang });
    }
    Ok(v)
}

/// what the ram's two joints have to be for these values of the others
pub fn werte(b: &Bauart, z: &Zylinder, g: &[f64]) -> [f64; 2] {
    let basis = an_iso(b, &Iso::IDENTITY, 0.0, 0.0, g, b.gelenke[z.dreh].an);
    let p = basis.inverse_transform_point(gelenk_iso(b, &Iso::IDENTITY, 0.0, 0.0, g, z.an).transform_point(z.auge)) - b.gelenke[z.dreh].ort;
    let (a, d) = (b.gelenke[z.dreh].achse, b.gelenke[z.schub].achse);
    let p = p - a * a.dot(p);
    [atan2(a.dot(d.cross(p)), d.dot(p)), p.length() - z.lang]
}

pub fn stellen(b: &Bauart, g: &mut [f64]) {
    for z in &b.zylinder {
        if z.dreh.max(z.schub).max(z.an) < g.len() {
            [g[z.dreh], g[z.schub]] = werte(b, z, g);
        }
    }
}

/// they stand at rest where the file says; within their stops there (a hundredth of a radian, a centimetre)
pub fn pruefen(b: &Bauart) -> Result<(), String> {
    let g: Vec<f64> = b.gelenke.iter().map(|g| g.ruhe).collect();
    for z in &b.zylinder {
        let [d, s] = werte(b, z, &g);
        let (x, y) = (&b.gelenke[z.dreh], &b.gelenke[z.schub]);
        if (d - x.ruhe).abs() > 0.01 || (s - y.ruhe).abs() > 0.01 {
            return Err(format!("ZYLINDER: {} und {} ruhen bei {:.2} Grad und {s:.3} m, nicht wie angegeben", x.name, y.name, d * 180.0 / core::f64::consts::PI));
        }
    }
    Ok(())
}
