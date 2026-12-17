// bild_jet -- (Munster) what only a jet shows (bild_panzer.rs draws the rest of it as of every vehicle): the leaves of its nozzles, the flame of
// the afterburner, what hangs under its wings, the braking parachute, the vapour off its wing tips, flares; and its pilot under his parachute
//
//   Teile      the meshes they share, the emitters; the flares, the pilot's parachute, the seat and the canopy in the air
//   Eins       one jet's instances
//
// The leaves of a nozzle are one mesh (the model's group "duesenblatt"), each turned about its hinge: narrow at full dry push, wide with the
// afterburner, half open while it idles.  The flame is two cones that shine through each other, its inner one knotted as the real one is.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::bauart::Bauart;
use game2_core::gefecht::{Fackel, FACKEL_DAUER};
use game2_core::panzer::Stand;
use game2_core::schleudersitz::Schirm;
use physics::math::{clamp, sin, sincos, sqrt};
use physics::{Iso, Quat, Vec3};
use render3d::{Emitter, EmitterId, Instance, InstanceId, Light, Material, MaterialDesc, MaterialId, MeshData, MeshId, ParticleBlend, ParticleShape, Renderer, Scene, Transform};

use crate::fuhrpark::transform;

type Netz = Vec<(MeshId, MaterialId)>;
type Stueck = Vec<InstanceId>;

const UNTEN: Transform = Transform { pos: [0.0, -900.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };
const GRAD: f64 = core::f64::consts::PI / 180.0;
/// the name of the model's group with one leaf
pub const BLATT: &str = "duesenblatt";

/// the groups only a jet's model has
pub fn gruppen(b: &Bauart) -> Vec<String> {
    let Some(j) = b.luft.as_ref().and_then(|f| f.jet.as_ref()) else { return Vec::new() };
    let mut v = vec![String::from(BLATT)];
    for l in &j.lasten {
        if !v.contains(&l.gruppe) {
            v.push(l.gruppe.clone());
        }
    }
    v
}

/// the group of what a jet's weapon of this number carries
pub fn last_gruppe(b: &Bauart, waffe: usize) -> Option<&str> {
    b.luft.as_ref()?.jet.as_ref()?.lasten.iter().find(|l| l.waffe == waffe).map(|l| l.gruppe.as_str())
}

pub struct Teile {
    /// the flame: the outer cone, the inner one; the glow in the nozzle (all along -z, one metre long and wide)
    flamme: [Netz; 3],
    /// a parachute: its canopy with the cords, the middle of its rim at the height 1 over the point the cords meet in
    schirm: Netz,
    faden: EmitterId,
    /// a fire in flight: its flames, its smoke
    brand: EmitterId,
    qualm: EmitterId,
    fackel: EmitterId,
    fackelrauch: EmitterId,
    /// the pilot's: the parachute, the seat, the canopy that flew off (whose: the kind)
    pilot: Option<(usize, Stueck, Stueck, Stueck)>,
    rest: f64,
}

/// one jet's instances
#[derive(Default)]
pub struct Eins {
    blaetter: Vec<Stueck>,
    flammen: Vec<[Stueck; 3]>,
    /// what hangs there: which weapon's, the how manieth of it
    lasten: Vec<(Stueck, usize, usize)>,
    schirm: Stueck,
    /// the tips' places in the last picture
    spitzen: Option<[Vec3; 2]>,
    heck: Option<Vec3>,
}

/// rings of [radius, z] about z as a mesh, seen from both sides
fn drehkoerper(r: &mut Renderer, profil: &[[f64; 2]], n: usize) -> gpu::Result<MeshId> {
    let (mut p, mut q, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    for (k, e) in profil.iter().enumerate() {
        let (a, b) = (profil[k.saturating_sub(1)], profil[(k + 1).min(profil.len() - 1)]);
        let (dr, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = sqrt(dr * dr + dz * dz).max(1e-9);
        for i in 0..=n {
            let (s, c) = sincos(i as f64 * core::f64::consts::TAU / n as f64);
            p.push([(e[0] * c) as f32, (e[0] * s) as f32, e[1] as f32]);
            q.push([(-c * dz / l) as f32, (-s * dz / l) as f32, (dr / l) as f32]);
        }
    }
    let e = n as u32 + 1;
    for k in 0..profil.len() as u32 - 1 {
        for i in 0..n as u32 {
            let a = k * e + i;
            ix.extend([a, a + 1, a + e, a + 1, a + e + 1, a + e]);
        }
    }
    r.add_mesh(&MeshData { positions: &p, normals: &q, uvs: &vec![[0.0; 2]; p.len()], indices: &ix })
}

/// something that shines through: what it adds, how much of the background it takes
fn licht(r: &mut Renderer, farbe: [f32; 3], deckt: f32) -> gpu::Result<MaterialId> {
    let mut m = Material::color(0.0, 0.0, 0.0);
    (m.base_color[3], m.roughness, m.emissive) = (deckt, 1.0, farbe);
    let mut d = MaterialDesc::new(m);
    (d.blend, d.double_sided) = (true, true);
    r.add_material_desc(&d)
}

/// a round parachute: gores that bulge between the cords, a hole in the middle
fn fallschirm(r: &mut Renderer) -> gpu::Result<Netz> {
    const N: usize = 24;
    const RINGE: usize = 7;
    let mut stoff = |c: [f32; 3]| {
        let mut d = MaterialDesc::new(Material { roughness: 0.95, ..Material::color(c[0], c[1], c[2]) });
        d.double_sided = true;
        r.add_material_desc(&d)
    };
    let (hell, dunkel, leine) = (stoff([0.62, 0.60, 0.52])?, stoff([0.55, 0.17, 0.05])?, stoff([0.30, 0.29, 0.25])?);
    let mut teile = Netz::new();
    // (every other gore of the other colour: two meshes)
    for (farbe, stoff) in [(0usize, hell), (1, dunkel)] {
        let (mut p, mut q, mut ix) = (Vec::new(), Vec::new(), Vec::new());
        for g in (0..N).filter(|g| g % 2 == farbe) {
            for k in 0..RINGE {
                // from the rim up to the hole
                let w = (2.0 + 82.0 * k as f64 / (RINGE - 1) as f64) * GRAD;
                let (s, c) = sincos(w);
                for j in 0..=2 {
                    let bauch = if j == 1 { 1.05 } else { 1.0 };
                    let (sa, ca) = sincos((g as f64 + 0.5 * j as f64) * core::f64::consts::TAU / N as f64);
                    p.push([(0.5 * c * bauch * ca) as f32, (1.0 + 0.30 * s * bauch) as f32, (0.5 * c * bauch * sa) as f32]);
                    q.push([(c * ca) as f32, s as f32, (c * sa) as f32]);
                }
            }
            let o = (p.len() - 3 * RINGE) as u32;
            for k in 0..RINGE as u32 - 1 {
                for j in 0..2 {
                    let a = o + 3 * k + j;
                    ix.extend([a, a + 3, a + 1, a + 1, a + 3, a + 4]);
                }
            }
        }
        let mesh = r.add_mesh(&MeshData { positions: &p, normals: &q, uvs: &vec![[0.0; 2]; p.len()], indices: &ix })?;
        teile.push((mesh, stoff));
    }
    let (mut p, mut q, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    for g in 0..N {
        let (sa, ca) = sincos(g as f64 * core::f64::consts::TAU / N as f64);
        let o = p.len() as u32;
        for (x, y) in [(0.0, 0.0), (0.5, 1.0)] {
            for d in [-0.0012, 0.0012] {
                p.push([(x * ca - d * sa) as f32, y as f32, (x * sa + d * ca) as f32]);
                q.push([ca as f32, 0.0, sa as f32]);
            }
        }
        ix.extend([o, o + 1, o + 2, o + 1, o + 3, o + 2]);
    }
    teile.push((r.add_mesh(&MeshData { positions: &p, normals: &q, uvs: &vec![[0.0; 2]; p.len()], indices: &ix })?, leine));
    Ok(teile)
}

fn hin(s: &mut Scene, n: &[(MeshId, MaterialId)]) -> gpu::Result<Stueck> {
    n.iter().map(|&(mesh, material)| s.add(Instance { mesh, material, transform: UNTEN })).collect()
}

fn leg(s: &mut Scene, t: &Stueck, x: &Transform) -> gpu::Result<()> {
    for &id in t {
        s.set_transform(id, x)?;
    }
    Ok(())
}

/// a frame whose y points there
fn aufrecht(o: Vec3, y: Vec3) -> Iso {
    Iso::new(o, Quat::from_rotation_arc(Vec3::Y, y.normalize_or_zero()))
}

impl Teile {
    pub fn neu(r: &mut Renderer, s: &mut Scene) -> gpu::Result<Teile> {
        // ---- the flame, 1 m wide at the nozzle and 1 m long
        let aussen = drehkoerper(r, &[[0.92, 0.0], [1.02, -0.06], [1.0, -0.16], [0.86, -0.34], [0.64, -0.56], [0.36, -0.80], [0.0, -1.0]], 24)?;
        // (the knots: where the push meets itself again)
        let innen = drehkoerper(r, &[[0.60, 0.0], [0.66, -0.05], [0.44, -0.12], [0.30, -0.17], [0.46, -0.23], [0.36, -0.30], [0.22, -0.35], [0.34, -0.41], [0.24, -0.48], [0.13, -0.53], [0.20, -0.59], [0.10, -0.68], [0.0, -0.78]], 20)?;
        let glut = drehkoerper(r, &[[0.0, 0.30], [0.92, 0.30], [0.90, 0.02], [0.0, 0.0]], 20)?;
        let (a, b, c) = (licht(r, [3.4, 1.25, 0.50], 0.05)?, licht(r, [8.0, 4.6, 2.6], 0.10)?, licht(r, [16.0, 6.5, 1.8], 0.55)?);
        // ---- the vapour, the flares
        let faden = {
            let mut e = Emitter::new(71);
            e.blend = ParticleBlend::Alpha;
            (e.life, e.speed, e.spread, e.radius) = ([0.5, 0.9], [0.0, 0.3], 3.0, 0.05);
            (e.size, e.gravity, e.drag) = ([0.42, 0.95], 0.0, 0.5);
            e.color = [[0.86, 0.88, 0.90, 0.17], [0.90, 0.92, 0.94, 0.0]];
            s.add_emitter(&e)?
        };
        let brand = {
            let mut e = Emitter::new(74);
            (e.life, e.speed, e.spread, e.radius) = ([0.06, 0.20], [0.5, 4.0], 1.0, 0.22);
            (e.size, e.gravity, e.drag) = ([0.95, 0.35], 0.0, 1.0);
            e.color = [[16.0, 7.0, 1.6, 1.0], [6.0, 1.6, 0.25, 0.0]];
            s.add_emitter(&e)?
        };
        let qualm = {
            let mut e = Emitter::new(75);
            (e.shape, e.blend) = (ParticleShape::Disc, ParticleBlend::Alpha);
            (e.life, e.speed, e.spread, e.radius) = ([2.2, 4.2], [0.1, 1.4], 2.4, 0.25);
            (e.size, e.gravity, e.drag) = ([1.1, 5.2], -0.08, 0.6);
            e.color = [[0.055, 0.052, 0.050, 0.60], [0.11, 0.11, 0.11, 0.0]];
            s.add_emitter(&e)?
        };
        let fackel = {
            let mut e = Emitter::new(72);
            (e.life, e.speed, e.spread, e.radius) = ([0.05, 0.16], [0.5, 6.0], 1.2, 0.08);
            (e.size, e.gravity, e.drag) = ([0.62, 0.22], 1.0, 1.5);
            e.color = [[60.0, 44.0, 26.0, 1.0], [18.0, 7.0, 1.6, 0.0]];
            s.add_emitter(&e)?
        };
        let fackelrauch = {
            let mut e = Emitter::new(73);
            (e.shape, e.blend) = (ParticleShape::Disc, ParticleBlend::Alpha);
            (e.life, e.speed, e.spread, e.radius) = ([1.6, 3.6], [0.1, 0.9], 1.6, 0.10);
            (e.size, e.gravity, e.drag) = ([0.30, 2.1], -0.05, 0.7);
            e.color = [[0.74, 0.73, 0.71, 0.42], [0.70, 0.70, 0.70, 0.0]];
            s.add_emitter(&e)?
        };
        Ok(Teile { flamme: [vec![(aussen, a)], vec![(innen, b)], vec![(glut, c)]], schirm: fallschirm(r)?, faden, brand, qualm, fackel, fackelrauch, pilot: None, rest: 0.0 })
    }

    /// a jet's instances under the ground
    pub fn dazu(&self, s: &mut Scene, b: &Bauart, gruppe: &dyn Fn(&str) -> Netz) -> gpu::Result<Option<Eins>> {
        let Some(j) = b.luft.as_ref().and_then(|f| f.jet.as_ref()) else { return Ok(None) };
        let mut e = Eins::default();
        let blatt = gruppe(BLATT);
        for _ in 0..j.duesen.len() * j.blaetter {
            e.blaetter.push(hin(s, &blatt)?);
        }
        for _ in &j.duesen {
            e.flammen.push([hin(s, &self.flamme[0])?, hin(s, &self.flamme[1])?, hin(s, &self.flamme[2])?]);
        }
        let mut zahl = [0usize; 8];
        for l in &j.lasten {
            let k = zahl[l.waffe.min(7)];
            zahl[l.waffe.min(7)] += 1;
            e.lasten.push((hin(s, &gruppe(&l.gruppe))?, l.waffe, k));
        }
        e.schirm = hin(s, &self.schirm)?;
        Ok(Some(e))
    }

    /// the flares, the pilot on his way down with what came out with him; `netze`: a group of a kind's model
    #[allow(clippy::too_many_arguments)]
    pub fn frei(&mut self, s: &mut Scene, fackeln: &[Fackel], schirm: Option<(Schirm, usize)>, dt: f64, uhr: f64, netze: &dyn Fn(usize, &str) -> Netz, lichter: &mut Vec<Light>) -> gpu::Result<()> {
        // (twenty puffs a second behind each)
        self.rest += 22.0 * dt;
        let n = self.rest as u32;
        self.rest -= n as f64;
        for f in fackeln {
            let k = clamp(1.4 * (1.0 - f.seit / FACKEL_DAUER), 0.0, 1.0);
            if k > 0.05 && dt > 0.0 {
                s.emit(self.fackel, f.ort.to_array(), (-f.v).normalize_or_zero().to_array(), 3)?;
                s.emit(self.fackelrauch, f.ort.to_array(), [0.0, 1.0, 0.0], n)?;
            }
            if lichter.len() < 14 {
                lichter.push(Light::point(f.ort.to_array(), [1.0, 0.82, 0.55], (900.0 * k * (0.8 + 0.2 * sin(uhr * 40.0 + f.nr as f64))) as f32, Some(70.0)));
            }
        }
        // ---- the pilot
        match schirm {
            Some((p, art)) => {
                if self.pilot.as_ref().is_none_or(|x| x.0 != art) {
                    self.weg(s)?;
                    self.pilot = Some((art, hin(s, &self.schirm)?, hin(s, &netze(art, "gelenk sitz"))?, hin(s, &netze(art, "gelenk haube"))?));
                }
                let Some((_, kappe, sitz, haube)) = &self.pilot else { return Ok(()) };
                let schulter = p.ort + Vec3::new(0.0, 1.35, 0.0);
                // (it trails behind him first, then fills and stands over him, swinging)
                let zug = (Vec3::new(0.0, 9.0, 0.0) - p.v * (1.0 - 0.75 * p.offen)).normalize_or_zero();
                let pendelt = Vec3::new(0.06 * sin(p.seit * 1.3), 0.0, 0.05 * sin(p.seit * 1.0 + 1.0));
                let (breit, lang) = (0.9 + 6.6 * p.offen * p.offen, 6.2);
                let x = transform(&aufrecht(schulter, zug + pendelt), [breit as f32, lang as f32, breit as f32]);
                leg(s, kappe, &if p.offen > 0.0 { x } else { UNTEN })?;
                let dreht = |w: f64| Quat::from_axis_angle(Vec3::new(0.6, 0.3, 0.74).normalize_or_zero(), w);
                let liegt = p.sitz != p.ort && p.seit > 1.3;
                leg(s, sitz, &transform(&Iso::new(p.sitz + Vec3::new(0.0, 0.55, 0.0), if liegt { dreht(p.seit * 2.2) } else { Quat::IDENTITY }), [1.0; 3]))?;
                leg(s, haube, &transform(&Iso::new(p.haube, dreht(p.seit * 4.0)), [1.0; 3]))?;
            }
            None => self.weg(s)?,
        }
        Ok(())
    }

    fn weg(&mut self, s: &mut Scene) -> gpu::Result<()> {
        if let Some((_, a, b, c)) = self.pilot.take() {
            for id in a.into_iter().chain(b).chain(c) {
                s.remove(id)?;
            }
        }
        Ok(())
    }
}

impl Eins {
    pub fn alle(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.blaetter.iter().chain(self.flammen.iter().flatten()).chain(self.lasten.iter().map(|l| &l.0)).chain(core::iter::once(&self.schirm)).flatten().copied()
    }

    /// everything where the Stand says
    pub fn setzen(&mut self, s: &mut Scene, b: &Bauart, st: &Stand, takt: f64) -> gpu::Result<()> {
        let (Some(t), Some(j)) = (b.luft.as_ref().and_then(|f| f.jet.as_ref()), &st.jet) else { return Ok(()) };
        let l = st.lage;
        for (d, o) in t.duesen.iter().enumerate() {
            let k = usize::from(o.x < 0.0);
            let (gas, nb) = (j.gas[k], j.nb[k]);
            // (idling half open, narrow at full push, wide with the flame)
            let innen = (9.0 + 9.5 * gas - 15.0 * nb) * GRAD;
            for i in 0..t.blaetter {
                let um = Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), i as f64 * core::f64::consts::TAU / t.blaetter as f64);
                let iso = l.mul(&Iso::at(*o)).mul(&Iso::new(Vec3::ZERO, um)).mul(&Iso::new(Vec3::new(0.0, t.duese_r, 0.0), Quat::from_axis_angle(Vec3::X, -innen)));
                leg(s, &self.blaetter[d * t.blaetter + i], &transform(&iso, [1.0; 3]))?;
            }
            let u = takt / 60.0;
            let zittert = 1.0 + 0.05 * sin(u * 71.0 + d as f64) + 0.04 * sin(u * 113.0 + 2.0 * d as f64);
            let r = t.duese_r * (0.60 + 0.30 * nb);
            let ende = l.mul(&Iso::at(*o - Vec3::new(0.0, 0.0, 0.66)));
            let lang = (1.2 + 5.6 * nb) * zittert;
            let an = if nb > 0.03 { transform(&ende, [r as f32, r as f32, lang as f32]) } else { UNTEN };
            leg(s, &self.flammen[d][0], &an)?;
            leg(s, &self.flammen[d][1], &if nb > 0.12 { transform(&ende, [(0.92 * r) as f32, (0.92 * r) as f32, (0.94 * lang) as f32]) } else { UNTEN })?;
            // (the glow of the burner inside)
            let glut = (0.35 * (gas - 0.55).max(0.0) + nb).min(1.0);
            let hinten = l.mul(&Iso::at(*o + Vec3::new(0.0, 0.0, 0.42)));
            leg(s, &self.flammen[d][2], &if glut > 0.04 { transform(&hinten, [(0.86 * t.duese_r * glut) as f32, (0.86 * t.duese_r * glut) as f32, 1.0]) } else { UNTEN })?;
        }
        for (stueck, waffe, nr) in &self.lasten {
            let l0 = t.lasten.iter().filter(|x| x.waffe == *waffe);
            let n = l0.clone().count();
            let da = n - nr <= j.traegt.get(*waffe).copied().unwrap_or(0) as usize;
            let ort = l0.clone().nth(*nr).map_or(Vec3::ZERO, |x| x.ort);
            leg(s, stueck, &if da { transform(&l.mul(&Iso::at(ort)), [1.0; 3]) } else { UNTEN })?;
        }
        // ---- the braking parachute behind it, a little up
        let an = l.transform_point(t.schirm);
        let hinten = l.rot.rotate(Vec3::new(0.0, 0.10, -1.0));
        let u = j.schirm;
        let breit = 0.5 + 5.4 * u * u;
        let wackelt = Vec3::new(0.03 * sin(takt * 0.11), 0.03 * sin(takt * 0.083), 0.0);
        leg(s, &self.schirm, &if u > 0.02 { transform(&aufrecht(an, hinten + wackelt), [breit as f32, 15.0, breit as f32]) } else { UNTEN })
    }

    /// what comes off it in this frame: vapour from the tips in a tight turn, the light of the flames
    pub fn wolken(&mut self, s: &mut Scene, t: &Teile, b: &Bauart, st: &Stand, dt: f64, lichter: &mut Vec<Light>) -> gpu::Result<()> {
        let (Some(x), Some(j)) = (b.luft.as_ref().and_then(|f| f.jet.as_ref()), &st.jet) else { return Ok(()) };
        let l = st.lage;
        let nb = j.nb[0].max(j.nb[1]);
        if nb > 0.1 && st.ende.is_none() {
            lichter.push(Light::point(l.transform_point(Vec3::new(0.0, x.duesen[0].y, x.duesen[0].z - 2.2)).to_array(), [1.0, 0.62, 0.30], (260.0 * nb) as f32, Some(30.0)));
        }
        let sp = [x.spitze, Vec3::new(-x.spitze.x, x.spitze.y, x.spitze.z)].map(|p| l.transform_point(p + Vec3::new(0.0, 0.0, -1.1)));
        let dicht = clamp((j.last - 4.2) / 3.0, 0.0, 1.0) * clamp((j.tempo - 90.0) / 60.0, 0.0, 1.0);
        if let Some(alt) = self.spitzen.filter(|_| dicht > 0.0 && dt > 0.0 && st.ende.is_none()) {
            for (a, p) in alt.iter().zip(&sp) {
                let weg = *p - *a;
                let n = ((weg.length() / 0.55) as usize).min(24);
                for i in 0..n {
                    if (i as f64 + 0.5) / n as f64 <= 0.25 + 0.75 * dicht {
                        s.emit(t.faden, (*a + weg * ((i as f64 + 0.5) / n as f64)).to_array(), [0.0, 1.0, 0.0], 1)?;
                    }
                }
            }
        }
        // ---- hurt engines, a fire: what trails behind it, as dense as it is fast
        let wund = st.motor < 0.65;
        if let Some(alt) = self.heck.filter(|_| (st.brennt || wund) && dt > 0.0 && st.ende.is_none() && !j.boden) {
            let hier = l.transform_point(x.duesen[0] + Vec3::new(-x.duesen[0].x * 0.4, 0.3, if st.brennt { 2.6 } else { 0.0 }));
            let weg = hier - alt;
            let n = ((weg.length() / 1.1) as usize).clamp(1, 14);
            for i in 0..n {
                let p = alt + weg * ((i as f64 + 0.5) / n as f64);
                if st.brennt || i % 2 == 0 {
                    s.emit(t.qualm, p.to_array(), [0.0, 1.0, 0.0], 1)?;
                }
                if st.brennt && i + 6 > n {
                    s.emit(t.brand, p.to_array(), (-weg).normalize_or_zero().to_array(), 4)?;
                }
            }
            if st.brennt {
                lichter.push(Light::point(hier.to_array(), [1.0, 0.50, 0.18], 160.0, Some(26.0)));
            }
        }
        self.heck = Some(l.transform_point(x.duesen[0] + Vec3::new(-x.duesen[0].x * 0.4, 0.3, if st.brennt { 2.6 } else { 0.0 })));
        self.spitzen = Some(sp);
        Ok(())
    }
}
