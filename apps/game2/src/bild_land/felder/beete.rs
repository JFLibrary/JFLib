// bild_land/felder/beete -- where the crops stand near by: the fields about the eye as render3d's beds (each its outline, the way it was sown, the
// tractor's lanes as the land's map paints them: ../karte/malen.rs).  The GPU sows them plant by plant (pflanzen.rs); what lies over a field, a way, a
// wood, a pond, it leaves out by the map

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use landstrich::noise::{hash2, unit};
use game2_core::flugplatz;
use landstrich::typen::{Decke, Feldstueck, Frucht};
use physics::Vec3;
use render3d::{PlantBed, PlantKind, PlantLanes, Scene, PLANT_BED_CORNERS_MAX};

use super::pflanzen::{pflanze, WEIT};
use crate::bild_land::Welt;

/// the tones of a crop from field to field (the map's)
pub const TOENE: [[f32; 3]; 3] = [[1.0, 1.0, 1.0], [0.90, 0.92, 0.92], [1.08, 1.05, 0.96]];
/// a tractor's lanes: metres from one to the next, half its gauge, half a wheel's breadth
pub const GASSE: [f32; 3] = [24.0, 0.95, 0.18];
/// the beds are chosen anew when the eye went so far (m)
const SCHRITT: f64 = 60.0;

/// a tractor drives over it again and again
pub fn befahren(f: Frucht) -> bool {
    f as usize <= Frucht::Rueben as usize || matches!(f, Frucht::Kartoffeln | Frucht::Stoppel | Frucht::Kohl)
}

/// where across the rows the first lane's middle lies, from the field's middle (mitte)
pub fn erste_gasse(n: u32) -> f32 {
    -24.0 * unit(hash2(n as i32, 3, 0x6C1), 0)
}

/// the middle of its corners
pub fn mitte(e: &[(f32, f32)]) -> [f64; 2] {
    let n = e.len().max(1) as f64;
    e.iter().fold([0.0; 2], |s, p| [s[0] + p.0 as f64 / n, s[1] + p.1 as f64 / n])
}

#[derive(Default)]
pub struct Beete {
    um: Option<[f64; 2]>,
    zahl: usize,
    /// what grows by itself about the eye (a bit for each number of grund.rs), the crops of the beds: only these kinds are in the scene
    da: Option<(u32, u32)>,
}

/// what may grow within `weit` m of a place
fn umher(w: &Welt, x: f64, z: f64, weit: f64) -> u32 {
    use crate::bild_land::grund::*;
    let auf = |v: &[u8]| v.iter().fold(0u32, |s, k| s | 1 << k);
    let l = w.l;
    let mut m = auf(&[W_KEINES, W_RAIN, W_WEIDE, W_WIESE, W_BRACHE]);
    // (an airfield's own heath, wood and river)
    if (x - flugplatz::platz(x)).abs().max(z.abs()) < flugplatz::FLUR_AB + weit {
        return u32::MAX;
    }
    let n = 13;
    for i in 0..n * n {
        let p = |v: i32| ((v as f64 + 0.5) / n as f64 * 2.0 - 1.0) * weit;
        let (x, z) = ((x + p(i % n)) as f32, (z + p(i / n)) as f32);
        m |= match l.fluren.decke(x, z) {
            Decke::Laubwald | Decke::Nadelwald | Decke::Mischwald => auf(&[W_NADELN, W_LAUB, W_FARN, W_BEEREN, W_WALDGRAS, W_BRUCH]),
            Decke::Heide => auf(&[W_HEIDE, W_HEIDEGRUEN, W_HEIDEGRAS, W_FELS]),
            Decke::Moor => auf(&[W_MOOR, W_WOLLGRAS, W_HEIDE, W_HEIDEGRUEN, W_HEIDEGRAS]),
            Decke::Fels => auf(&[W_FELS, W_ALM]),
            Decke::Wiese => 1 << W_ALM,
            _ => 0,
        };
        // (reeds along whatever is wet)
        if l.wasser.nass(x, z, 60.0) {
            m |= 1 << W_SCHILF | 1 << W_FELS;
        }
    }
    m
}

fn beet(n: u32, f: &Feldstueck, e: &[(f32, f32)]) -> Option<PlantBed> {
    pflanze(f.frucht)?;
    let m = mitte(e);
    let mut ecken: Vec<[f32; 2]> = e.iter().map(|p| [(p.0 as f64 - m[0]) as f32, (p.1 as f64 - m[1]) as f32]).collect();
    // (more corners than a bed may have: those go that cut off least)
    while ecken.len() > PLANT_BED_CORNERS_MAX {
        let z = ecken.len();
        let flaeche = |i: usize| { let (a, b, c) = (ecken[(i + z - 1) % z], ecken[i], ecken[(i + 1) % z]); ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() };
        let i = (0..z).min_by(|a, b| flaeche(*a).total_cmp(&flaeche(*b))).unwrap_or(0);
        ecken.remove(i);
    }
    if ecken.len() < 3 {
        return None;
    }
    let mut b = PlantBed::new(f.frucht as u32, m, ecken, [f.reihe.0, f.reihe.1]);
    // (a furrow between two fields)
    b.margin = 0.10;
    b.seed = hash2(n as i32, 7, 0x6C2) & 0xffff;
    b.lanes = befahren(f.frucht).then(|| PlantLanes { every: GASSE[0], first: erste_gasse(n), gauge: GASSE[1], wheel: GASSE[2] });
    Some(b)
}

impl Beete {
    /// `alle`: every kind there is in the region
    pub fn setzen(&mut self, s: &mut Scene, w: &Welt, alle: &[PlantKind], auge: Vec3, hoch: f64) -> gpu::Result<()> {
        // (so high one sees the map alone)
        if hoch > WEIT + 160.0 {
            if self.da != Some((0, 0)) {
                s.set_plant_beds(&[])?;
                s.set_plants(&[])?;
                *self = Beete { da: Some((0, 0)), ..Beete::default() };
            }
            return Ok(());
        }
        if self.um.is_some_and(|u| (u[0] - auge.x).abs().max((u[1] - auge.z).abs()) < SCHRITT) {
            return Ok(());
        }
        self.um = Some([auge.x, auge.z]);
        let l = w.l;
        let r = WEIT + 1.5 * SCHRITT;
        let kasten = [auge.x - r, auge.z - r, auge.x + r, auge.z + r].map(|v| v as f32);
        let mut nr = l.fluren.korb.kasten(kasten);
        nr.sort_unstable();
        nr.dedup();
        let beete: Vec<PlantBed> = nr.into_iter().filter_map(|n| {
            let f = &l.fluren.felder[n as usize];
            beet(n, f, l.fluren.ecken(f))
        }).collect();
        self.zahl = beete.len();
        // ---- the kinds there are about here (each costs a look for its squares in every picture)
        let da = (umher(w, auge.x, auge.z, 560.0), beete.iter().fold(0u32, |m, b| m | 1 << b.crop));
        if self.da != Some(da) {
            self.da = Some(da);
            let arten: Vec<PlantKind> = alle.iter().filter(|a| match a.rows { Some(r) => r.crops & da.1 != 0, None => a.on & da.0 != 0 }).cloned().collect();
            s.set_plants(&arten)?;
        }
        s.set_plant_beds(&beete)
    }

    pub fn stand(&self) -> String {
        format!("Beete: {}", self.zahl)
    }
}
