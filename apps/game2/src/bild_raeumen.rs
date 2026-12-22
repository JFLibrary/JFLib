// bild_raeumen -- (Munster, military round 3) the clearing lines and the practice mines in the scene (game2_core raeumschnur.rs, minen.rs move
// them)
//
//   Stand     what a picture needs: the mines as they lie, each line's points
//   Teile     the mines (the model baked once, one instance each, touched only when one of them changed), the lines: link after link, the thick
//             fabric tube of the charge, the thin ropes before and behind it; a piece that went off is gone
//   Rakete    the small rocket that pulls a line: its model is a joint of its vehicle (bild_panzer.rs puts it there), its flame and its smoke
//   zuendung  a piece of a line that goes off: earth, fire, the ring of dust its blow drives over the ground

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::minen::Mine;
use game2_core::raeumschnur::{Leine, Phase, GLIED, LADUNG, VORLAUF};
use game2_core::spiel::Spiel;
use physics::math::sincos;
use physics::{Iso, Quat, Vec3};
use render3d::effects::{Dose, Effect, Source};
use render3d::{Instance, InstanceId, Material, MaterialId, MeshData, MeshId, Renderer, Scene, Transform};

use crate::bild_rauch::Rauch;
use crate::fuhrpark::transform;

type Netz = Vec<(MeshId, MaterialId)>;
type Stueck = Vec<InstanceId>;

const UNTEN: Transform = Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

/// a line as it is drawn: whose, its points from the rocket back, how far it has gone off (m from its near end)
#[derive(Clone, Debug)]
pub struct Leinenbild {
    nr: u32,
    punkte: Vec<Vec3>,
    fort: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Stand {
    minen: Arc<Vec<Mine>>,
    stand: u32,
    leinen: Vec<Leinenbild>,
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let Some(r) = s.gefecht.as_ref().map(|g| &g.raeumen) else { return Stand::default() };
        let fort = |l: &Leine| if let Phase::Zuendung(w) = l.phase { w } else { 0.0 };
        Stand { minen: r.minen.clone(), stand: r.stand, leinen: r.leinen.iter().map(|l| Leinenbild { nr: l.nr, punkte: l.punkte.clone(), fort: fort(l) }).collect() }
    }

    /// (`out`: the later one, moved back towards the earlier)
    pub fn zwischen(a: &Stand, out: &mut Stand, k: f64) {
        for y in &mut out.leinen {
            if let Some(x) = a.leinen.iter().find(|x| x.nr == y.nr) {
                for (p, q) in y.punkte.iter_mut().zip(&x.punkte) {
                    *p = q.lerp(*p, k);
                }
            }
        }
    }
}

/// a body turned about z: rings of [radius, z]
fn walze(r: &mut Renderer, profil: &[[f64; 2]], n: u32) -> gpu::Result<MeshId> {
    let (mut p, mut q, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    for (k, x) in profil.iter().enumerate() {
        let (a, b) = (profil[k.saturating_sub(1)], profil[(k + 1).min(profil.len() - 1)]);
        let (dr, dz) = (b[0] - a[0], b[1] - a[1]);
        for i in 0..n {
            let (s, c) = sincos(i as f64 * core::f64::consts::TAU / n as f64);
            p.push([(x[0] * c) as f32, (x[0] * s) as f32, x[1] as f32]);
            q.push(Vec3::new(c * dz, s * dz, -dr).normalize_or_zero().to_array().map(|v| v as f32));
        }
    }
    for k in 0..profil.len() as u32 - 1 {
        for i in 0..n {
            let (a, b) = (k * n + i, k * n + (i + 1) % n);
            ix.extend([a, b, a + n, b, b + n, a + n]);
        }
    }
    r.add_mesh(&MeshData { positions: &p, normals: &q, uvs: &vec![[0.0; 2]; p.len()], indices: &ix })
}

pub struct Teile {
    mine: Netz,
    /// each mine's instances, as it was drawn
    minen: Vec<(Option<Mine>, Stueck)>,
    stand: Option<u32>,
    /// a metre of the charge, a metre of the rope; the pieces there are of each, whether one of them is over the ground
    netz: [Netz; 2],
    glieder: [Vec<Stueck>; 2],
    da: bool,
}

impl Teile {
    /// `mine`: its model, a flat drum where it is not baked
    pub fn neu(r: &mut Renderer, mine: Option<Netz>) -> gpu::Result<Teile> {
        let mine = match mine {
            Some(n) => n,
            None => {
                let stoff = r.add_material(&Material { roughness: 0.8, ..Material::color(0.10, 0.13, 0.05) })?;
                // (upright: a drum about y, its two ends shut)
                let (mut p, mut n, mut ix) = (Vec::new(), Vec::new(), Vec::new());
                for i in 0..12u32 {
                    let (s, c) = sincos(i as f64 * core::f64::consts::TAU / 12.0);
                    for y in [0.0, 0.09] {
                        p.push([(0.158 * c) as f32, y, (0.158 * s) as f32]);
                        n.push([(0.5 * c) as f32, 0.8, (0.5 * s) as f32]);
                    }
                    let (a, b) = (2 * i, 2 * ((i + 1) % 12));
                    ix.extend([a, a + 1, b, b, a + 1, b + 1, 24, b + 1, a + 1]);
                }
                p.push([0.0, 0.095, 0.0]);
                n.push([0.0, 1.0, 0.0]);
                vec![(r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &vec![[0.0; 2]; p.len()], indices: &ix })?, stoff)]
            }
        };
        // (raw cloth, a dark rope)
        let tuch = r.add_material(&Material { roughness: 0.95, ..Material::color(0.62, 0.56, 0.40) })?;
        let seil = r.add_material(&Material { roughness: 0.8, ..Material::color(0.06, 0.06, 0.055) })?;
        let schlauch = walze(r, &[[0.0, -0.5], [0.034, -0.492], [0.058, -0.45], [0.064, -0.2], [0.064, 0.2], [0.058, 0.45], [0.034, 0.492], [0.0, 0.5]], 8)?;
        let duenn = walze(r, &[[0.014, -0.5], [0.014, 0.5]], 5)?;
        Ok(Teile { mine, minen: Vec::new(), stand: None, netz: [vec![(schlauch, tuch)], vec![(duenn, seil)]], glieder: [Vec::new(), Vec::new()], da: false })
    }

    pub fn setzen(&mut self, s: &mut Scene, st: &Stand) -> gpu::Result<()> {
        if self.stand != Some(st.stand) || self.minen.len() != st.minen.len() {
            self.stand = Some(st.stand);
            while self.minen.len() > st.minen.len() {
                for id in self.minen.pop().map(|x| x.1).unwrap_or_default() {
                    s.remove(id)?;
                }
            }
            while self.minen.len() < st.minen.len() {
                let ids = self.mine.iter().map(|&(mesh, material)| s.add(Instance { mesh, material, transform: UNTEN })).collect::<gpu::Result<Vec<_>>>()?;
                self.minen.push((None, ids));
            }
            for (x, m) in self.minen.iter_mut().zip(st.minen.iter()) {
                if x.0 == Some(*m) {
                    continue;
                }
                x.0 = Some(*m);
                let lage = Iso::new(m.ort - Vec3::new(0.0, m.tief, 0.0), Quat::from_axis_angle(Vec3::Y, m.gier).mul(Quat::from_axis_angle(Vec3::X, m.neigt)));
                let t = if m.weg { UNTEN } else { transform(&lage, [1.0; 3]) };
                for &id in &x.1 {
                    s.set_transform(id, &t)?;
                }
            }
        }
        // ---- the lines
        if st.leinen.is_empty() && !self.da {
            return Ok(());
        }
        self.da = !st.leinen.is_empty();
        let mut n = [0usize; 2];
        for l in &st.leinen {
            for (i, w) in l.punkte.windows(2).enumerate() {
                // (the charge's pieces are counted from its near end)
                let ladung = (VORLAUF..VORLAUF + LADUNG).contains(&i);
                if ladung && (((VORLAUF + LADUNG - 1 - i) as f64) * GLIED) < l.fort {
                    continue;
                }
                let d = w[1] - w[0];
                let lang = d.length();
                if lang < 0.02 {
                    continue;
                }
                let k = usize::from(!ladung);
                if n[k] == self.glieder[k].len() {
                    let ids = self.netz[k].iter().map(|&(mesh, material)| s.add(Instance { mesh, material, transform: UNTEN })).collect::<gpu::Result<Vec<_>>>()?;
                    self.glieder[k].push(ids);
                }
                let t = transform(&Iso::new((w[0] + w[1]) * 0.5, Quat::from_rotation_arc(Vec3::Z, d * (1.0 / lang))), [1.0, 1.0, lang as f32]);
                for &id in &self.glieder[k][n[k]] {
                    s.set_transform(id, &t)?;
                }
                n[k] += 1;
            }
        }
        for (g, n) in self.glieder.iter().zip(n) {
            for &id in g[n..].iter().flatten() {
                s.set_transform(id, &UNTEN)?;
            }
        }
        Ok(())
    }
}

/// a rocket on its way, as the picture needs it
#[derive(Clone, Copy, Debug)]
pub struct Rakete {
    nr: u32,
    /// whose, which of its joints
    pub von: usize,
    pub gelenk: usize,
    pub lage: Iso,
    /// its nozzle; it burns
    heck: Vec3,
    hin: Vec3,
    brennt: bool,
}

/// how long its motor burns (s): it coasts over the top and down
const BRENNT: f64 = 1.5;

impl Rakete {
    pub fn alle(s: &Spiel) -> Vec<Rakete> {
        let Some(g) = &s.gefecht else { return Vec::new() };
        g.raeumen.leinen.iter().filter_map(|l| {
            let w = g.panzer.get(l.von)?.bau.schnur.get(l.werfer)?;
            let hin = l.rakete.rot.rotate(g.panzer[l.von].bau.gelenke[w.rakete].achse);
            Some(Rakete { nr: l.nr, von: l.von, gelenk: w.rakete, lage: l.rakete, heck: l.punkte[0], hin, brennt: !l.unten && l.seit < BRENNT })
        }).collect()
    }

    pub fn zwischen(a: &[Rakete], b: &[Rakete], k: f64) -> Vec<Rakete> {
        b.iter().map(|y| a.iter().find(|x| x.nr == y.nr).map_or(*y, |x| Rakete { lage: Iso::new(x.lage.pos.lerp(y.lage.pos, k), y.lage.rot), heck: x.heck.lerp(y.heck, k), ..*y })).collect()
    }
}

/// the flames and the smoke of the rockets: how far each one's trail has got
#[derive(Default)]
pub struct Schweife(Vec<(u32, Vec3, [Source; 2])>);

impl Schweife {
    pub fn setzen(&mut self, s: &mut Scene, rauch: &mut Rauch, da: &[Rakete], dt: f64) -> gpu::Result<()> {
        self.0.retain(|x| da.iter().any(|r| r.nr == x.0));
        for r in da.iter().filter(|r| r.brennt) {
            let k = match self.0.iter().position(|x| x.0 == r.nr) {
                Some(k) => k,
                None => {
                    self.0.push((r.nr, r.heck, [Source::new(Effect::Jet), Source::new(Effect::Trail)]));
                    self.0.len() - 1
                }
            };
            let (_, von, q) = &mut self.0[k];
            let hier = r.heck - r.hin * 0.05;
            rauch.fx.run(s, &mut q[0], &Dose::towards(hier.to_array(), (-r.hin).to_array()).sized(0.75), dt)?;
            if (hier - *von).length() > 0.6 {
                rauch.fx.run(s, &mut q[1], &Dose::new(hier.to_array()).along(von.to_array()).sized(0.8), dt)?;
                *von = hier;
            }
        }
        Ok(())
    }
}

/// a piece of a line goes off on the ground at a height: `ton` the ground's colour, `nr` what happened's number (not every piece drives a ring)
pub fn zuendung(s: &mut Scene, rauch: &mut Rauch, ort: Vec3, unten: f64, ton: [f32; 3], nr: u32) -> gpu::Result<()> {
    let o = (ort + Vec3::new(0.0, 0.1, 0.0)).to_array();
    let fx = &mut rauch.fx;
    fx.once(s, Effect::Explosion, &Dose::new(o).over_ground(unten).tinted(ton).sized(0.55).smoky(0.45))?;
    fx.once(s, Effect::Earth, &Dose::new(o).over_ground(unten).tinted(ton).sized(2.3))?;
    if nr % 3 == 0 {
        fx.once(s, Effect::Blow, &Dose::new(o).over_ground(unten).tinted(ton).sized(3.0))?;
    }
    Ok(())
}
