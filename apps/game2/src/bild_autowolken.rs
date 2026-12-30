// bild_autowolken -- (the region) what a car gives off that is driven over, pushed or shot at: crumbs of its panes, the dust of its paint and of the
// ground, a wreck's flames and its black smoke.  Out of the difference between two pictures of its state (game2_core autos.rs); nothing of it counts
// in the game

use alloc::collections::BTreeMap;
use alloc::sync::Arc;

use game2_core::autos::{Delle, Nr, NX, NZ};
use game2_core::munster::Gelaende;
use physics::math::{clamp, sqrt};
use physics::{Iso, Vec3};
use render3d::effects::{Dose, Effect, Source};
use render3d::{Emitter, EmitterId, ParticleBlend, ParticleShape, Scene};

use crate::bild_land::autos::Lage;
use crate::bild_rauch::{boden_staub, Rauch};

/// farther than this nobody sees crumbs and dust (m); a fire farther
const NAH: f64 = 160.0;
const FERN: f64 = 2500.0;
/// how long the flames last at the end of a fire while they go down (s: Delle::feuer counts down)
const AUS: f64 = 14.0;

struct Eines {
    delle: Arc<Delle>,
    lage: Iso,
    /// flames, the column over them, the dust under what slides
    quellen: [Source; 3],
    /// when it last gave a puff of dust
    puff: f64,
}

pub struct Autowolken {
    glas: [EmitterId; 2],
    alle: BTreeMap<Nr, Eines>,
}

impl Autowolken {
    pub fn neu(s: &mut Scene) -> gpu::Result<Autowolken> {
        let mut art = |seed: u32, form: ParticleShape, gross: [f32; 2], farbe: [f32; 4], tempo: [f32; 2]| {
            let mut e = Emitter::new(seed);
            (e.shape, e.stretch, e.blend) = (form, 0.012, ParticleBlend::Alpha);
            (e.life, e.speed, e.spread, e.radius) = ([0.45, 1.1], tempo, 1.25, 0.35);
            (e.size, e.gravity, e.drag) = (gross, 9.8, 0.5);
            e.color = [farbe, [farbe[0], farbe[1], farbe[2], 0.0]];
            s.add_emitter(&e)
        };
        Ok(Autowolken {
            // (crumbs; those that catch the sun)
            glas: [art(811, ParticleShape::Disc, [0.014, 0.012], [0.55, 0.66, 0.62, 0.85], [0.6, 3.4])?, art(812, ParticleShape::Streak, [0.010, 0.008], [3.2, 3.4, 3.3, 1.0], [1.2, 4.6])?],
            alle: BTreeMap::new(),
        })
    }

    /// `dt`: how much time the picture makes smoke for (bild_rauch.rs), at the clock `rauch.uhr`
    pub fn setzen(&mut self, s: &mut Scene, rauch: &mut Rauch, st: &[Lage], g: &Gelaende, auge: Vec3) -> gpu::Result<()> {
        let dt = rauch.dt;
        self.alle.retain(|n, _| st.binary_search_by(|l| l.nr.cmp(n)).is_ok());
        for l in st {
            let weit = (l.lage.pos - auge).length();
            if weit > FERN {
                continue;
            }
            let neu = !self.alle.contains_key(&l.nr);
            let e = self.alle.entry(l.nr).or_insert_with(|| Eines { delle: l.delle.clone(), lage: l.lage, quellen: [Source::new(Effect::Fire), Source::new(Effect::Pyre), Source::new(Effect::Dust)], puff: 0.0 });
            let m = l.art.mass();
            let d = &*l.delle;
            if d.feuer > 0.0 {
                // (it catches, stands, goes down)
                let k = clamp(2.4 * d.brand as f64 + 0.25, 0.0, 1.0) * clamp(d.feuer as f64 / AUS, 0.0, 1.0);
                let gross = clamp(m.halb[2] / 2.2, 0.8, 1.7);
                let o = l.lage.transform_point(Vec3::new(0.0, 0.62 * d.hoechste().min(1.6), 0.15 * m.halb[2]));
                rauch.fx.run(s, &mut e.quellen[0], &Dose::new(o.to_array()).sized(1.25 * gross).strong(k), dt)?;
                rauch.fx.run(s, &mut e.quellen[1], &Dose::new((o + Vec3::new(0.0, 0.5, 0.0)).to_array()).sized(0.55 * gross).strong(clamp(d.feuer as f64 / 5.0, 0.0, 1.0) * (0.35 + 0.65 * k)), dt)?;
            }
            let nah = weit < NAH && !neu;
            if nah {
                // ---- a pane that broke just now: its crumbs jump out
                for (i, (x, z, r)) in [(0.0, 0.34, Vec3::new(0.0, 0.5, 0.8)), (0.0, -0.62, Vec3::new(0.0, 0.4, -0.9)), (0.86, -0.1, Vec3::new(0.95, 0.25, 0.0)), (-0.86, -0.1, Vec3::new(-0.95, 0.25, 0.0))].into_iter().enumerate() {
                    if d.glas & !e.delle.glas & (1 << i) != 0 {
                        let o = l.lage.transform_point(Vec3::new(x * m.halb[0], (0.74 * 2.0 * m.halb[1]).min(1.35), z * m.halb[2]));
                        let r = l.lage.transform_vector(r).to_array();
                        let viele = if weit < 60.0 { 70 } else { 24 };
                        s.emit(self.glas[0], o.to_array(), r, viele)?;
                        s.emit(self.glas[1], o.to_array(), r, viele / 5)?;
                    }
                }
                // ---- what is pressed down gives a puff there
                if d.nr != e.delle.nr && rauch.uhr - e.puff > 0.13 {
                    let mut wo = (0.0f32, Vec3::ZERO);
                    for k in 0..NZ {
                        for i in 0..NX {
                            let weg = e.delle.h[k][i] - d.h[k][i];
                            if weg > wo.0 {
                                let f = [2.0 * m.halb[0] / NX as f64, 2.0 * m.halb[2] / NZ as f64];
                                wo = (weg, Vec3::new((i as f64 + 0.5) * f[0] - m.halb[0], d.h[k][i] as f64, (k as f64 + 0.5) * f[1] - m.halb[2]));
                            }
                        }
                    }
                    if wo.0 > 0.02 {
                        e.puff = rauch.uhr;
                        let o = l.lage.transform_point(wo.1);
                        rauch.fx.once(s, Effect::Chip, &Dose::new(o.to_array()).sized(3.2).strong(clamp(6.0 * wo.0 as f64, 0.25, 1.0)).tinted([0.62, 0.60, 0.58]))?;
                        if d.glas & 12 != 0 && weit < 60.0 {
                            s.emit(self.glas[0], o.to_array(), [0.0, 1.0, 0.0], 7)?;
                        }
                    }
                }
                // ---- it is shoved along: its tyres and sills take the ground with them
                let mut v = (l.lage.pos - e.lage.pos) * (1.0 / dt.max(1e-3));
                // (one that somebody drives rolls: only as far as it slides across, bild_panzer.rs has its wheels' dust)
                let faehrt = l.haltung.as_ref().is_some_and(|h| h.besetzt);
                if faehrt {
                    let q = l.lage.rot.rotate(Vec3::X);
                    v = q * v.dot(q);
                }
                let tempo = sqrt(v.x * v.x + v.z * v.z);
                if dt > 0.0 && tempo > if faehrt { 2.5 } else { 0.8 } && tempo < 40.0 {
                    let (ton, viel) = boden_staub(g, l.lage.pos.x, l.lage.pos.z);
                    let hinten = l.lage.pos - v * (0.8 / tempo);
                    let mut q = Dose::towards(hinten.to_array(), (Vec3::Y * 0.6 - v * (0.5 / tempo)).to_array()).along(e.lage.pos.to_array()).sized(1.1).strong(clamp(0.10 * tempo, 0.0, 0.7) * (0.25 + 0.75 * viel)).tinted(ton);
                    q.carried = (v * 0.3).to_array();
                    rauch.fx.run(s, &mut e.quellen[2], &q, dt)?;
                }
            }
            (e.delle, e.lage) = (l.delle.clone(), l.lage);
        }
        Ok(())
    }
}
