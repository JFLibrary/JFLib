// ponton_spuren -- (Munster, water) the reeds lie flat where a link of a floating bridge is, and under its ramps (schwimmbruecke.rs, kraut.rs):
// nothing grows up through a deck.  They stay so, as the grass does where a vehicle drove (bild_munster.rs `spuren`)

use alloc::vec::Vec;

use game2_core::bauart::Bauart;
use game2_core::schwimmbruecke::{rampe_iso, Angaben};
use physics::{Iso, Vec3};

use crate::kraut::Maske;

pub struct Spuren {
    /// each kind's, where it is a link
    angaben: Vec<Option<Angaben>>,
    /// where each link was last (half metres), whether its ramps lay on the ground
    war: Vec<Option<([i32; 2], [bool; 2])>>,
}

impl Spuren {
    pub fn neu() -> Result<Spuren, alloc::string::String> {
        Ok(Spuren { angaben: Bauart::alle()?.iter().map(|b| b.ponton.clone()).collect(), war: Vec::new() })
    }

    pub fn tick(&mut self, m: &mut Maske, g: &crate::bild_panzer::Gefechtsbild) {
        self.war.resize(g.panzer.len(), None);
        for (p, war) in g.panzer.iter().zip(&mut self.war) {
            let (Some(q), Some(Some(a))) = (p.ponton.as_ref().filter(|q| q.schwimmt), self.angaben.get(p.art)) else {
                *war = None;
                continue;
            };
            let jetzt = ([(2.0 * p.lage.pos.x) as i32, (2.0 * p.lage.pos.z) as i32], q.rampen.map(|r| r.is_some()));
            if *war == Some(jetzt) {
                continue;
            }
            let hier = war.is_none_or(|w| w.0 != jetzt.0);
            *war = Some(jetzt);
            // (the mask has a sample a metre: at least the one that is nearest)
            let mut flach = |l: &Iso, mitte: Vec3, x: f64, z: f64| {
                let (nx, nz) = ((x / 0.4) as i32, (z / 0.4) as i32);
                for i in -nx..=nx {
                    for k in -nz..=nz {
                        let o = l.transform_point(mitte + Vec3::new(x * f64::from(i) / f64::from(nx), 0.0, z * f64::from(k) / f64::from(nz)));
                        m.setzen(o.x, o.z, 0.75, |q| q[1] = 255);
                    }
                }
            };
            if hier {
                flach(&p.lage, Vec3::new(0.0, 0.0, a.umriss[2]), a.umriss[0], a.umriss[1]);
            }
            for (e, r) in q.rampen.iter().enumerate() {
                if let Some(neigung) = r {
                    flach(&rampe_iso(a, &p.lage, e, *neigung), Vec3::new(0.0, 0.0, 0.5 * a.lang), a.halb + 0.3, 0.5 * a.lang + 0.4);
                }
            }
        }
    }
}
