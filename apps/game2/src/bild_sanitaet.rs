// bild_sanitaet -- (Munster) the ambulances' blue lights in the picture (game2_core/sanitaet.rs says when each one flashes).
//
//   Blaulichter   a shell over each lamp's cover that glows, in three steps as bright as the flash is, the glare round it; `setzen` lays them out for a frame
//   lichter       what the flashes throw on what stands about
//
// A lit cover is a mesh of its own a few millimetres outside the model's, so that nothing of the model has to change while it flashes.

use alloc::vec::Vec;

use game2_core::bauart::Bauart;
use game2_core::panzer::Stand;
use game2_core::sanitaet::blitz;
use physics::math::{clamp, sqrt};
use physics::{Iso, Vec3};
use render3d::{Light, LightKind, Material, MaterialDesc, MeshId, Renderer, Scene, Transform};

use crate::bild_panzer::Gefechtsbild;
use crate::bild_tieflader::{Bau, Vielfach};
use crate::fuhrpark::transform;

/// a flash dimmer than each of these has the next step's cover
const STUFEN: [f64; 3] = [0.55, 0.22, 0.05];
const GLUT: [f32; 3] = [16.0, 6.0, 2.0];
/// the blue as it shines: hardly any green, so that it stays blue where it is bright
const BLAU: [f32; 3] = [0.035, 0.16, 1.0];
/// from here on nobody sees what they throw (m)
const WEIT: f64 = 180.0;
/// how bright the beam of a flash is at its peak
const STARK: f64 = 55.0;

/// a bar's cover from the side [z, y] about its middle, a round one's [radius, y]: 4 mm outside the model's (sani_teile.jfs `balken`, `rund`)
const BALKEN: [[f64; 2]; 6] = [[0.085, -0.042], [0.073, 0.034], [0.054, 0.050], [-0.054, 0.050], [-0.077, 0.034], [-0.082, -0.042]];
const RUND: [[f64; 2]; 6] = [[0.0635, -0.056], [0.0635, 0.024], [0.055, 0.054], [0.034, 0.071], [0.016, 0.075], [0.001, 0.076]];

pub struct Blaulichter {
    balken: [Vielfach; 3],
    rund: [Vielfach; 3],
    schein: Vielfach,
}

/// a bar one metre wide along x
fn balken(r: &mut Renderer) -> gpu::Result<MeshId> {
    let mut b = Bau::default();
    let n = BALKEN.len();
    for k in 0..n {
        let (p, q) = (BALKEN[k], BALKEN[(k + 1) % n]);
        let d = Vec3::new(0.0, q[0] - p[0], -(q[1] - p[1]));
        let aus = d * (1.0 / sqrt(d.dot(d)));
        let aus = if aus.y * (p[1] + q[1] - 0.008) + aus.z * (p[0] + q[0]) < 0.0 { -aus } else { aus };
        b.vieleck(&[Vec3::new(-0.5, p[1], p[0]), Vec3::new(0.5, p[1], p[0]), Vec3::new(0.5, q[1], q[0]), Vec3::new(-0.5, q[1], q[0])], aus);
    }
    for s in [0.5, -0.5] {
        let rand: Vec<Vec3> = BALKEN.iter().map(|p| Vec3::new(s, p[1], p[0])).collect();
        b.vieleck(&rand, Vec3::new(2.0 * s, 0.0, 0.0));
    }
    b.netz(r)
}

fn rund(r: &mut Renderer) -> gpu::Result<MeshId> {
    const N: usize = 20;
    let mut b = Bau::default();
    let auf = |p: [f64; 2], i: usize| {
        let (s, c) = physics::math::sincos(i as f64 * core::f64::consts::TAU / N as f64);
        Vec3::new(p[0] * c, p[1], p[0] * s)
    };
    for w in RUND.windows(2) {
        for i in 0..N {
            let v = [auf(w[0], i), auf(w[0], i + 1), auf(w[1], i + 1), auf(w[1], i)];
            let m = (v[0] + v[1] + v[2] + v[3]) * 0.25;
            let n = (v[1] - v[0]).cross(v[3] - v[0]).normalize_or_zero();
            b.vieleck(&v, if n.dot(m - Vec3::new(0.0, -0.03, 0.0)) < 0.0 { -n } else { n });
        }
    }
    b.netz(r)
}

impl Blaulichter {
    pub fn neu(r: &mut Renderer) -> gpu::Result<Blaulichter> {
        let (b, k) = (balken(r)?, rund(r)?);
        let mut stoff = Vec::new();
        for g in GLUT {
            stoff.push(r.add_material(&Material { roughness: 1.0, emissive: BLAU.map(|c| c * g), ..Material::color(0.0, 0.01, 0.06) })?);
        }
        let mut hell = Material::color(0.0, 0.0, 0.0);
        (hell.base_color[3], hell.roughness, hell.emissive) = (0.03, 1.0, BLAU.map(|c| 2.2 * c));
        let mut hell = MaterialDesc::new(hell);
        hell.blend = true;
        let hell = r.add_material_desc(&hell)?;
        let mut kugel = Bau::default();
        kugel.kugel(1.0);
        let netz = |m: MeshId| core::array::from_fn(|i| Vielfach::neu((m, stoff[i])));
        Ok(Blaulichter { balken: netz(b), rund: netz(k), schein: Vielfach::neu((kugel.netz(r)?, hell)) })
    }

    pub fn setzen(&mut self, s: &mut Scene, g: &Gefechtsbild, bau: &[alloc::sync::Arc<Bauart>], takt: f64, auge: Vec3) -> gpu::Result<()> {
        let (mut breite, mut runde): ([Vec<Transform>; 3], [Vec<Transform>; 3]) = Default::default();
        let mut scheine = Vec::new();
        for st in g.panzer.iter().filter(|st| st.leuchtet) {
            for (o, breit, k) in lampen(&bau[st.art], st, takt) {
                let Some(n) = STUFEN.iter().position(|&s| k > s) else { continue };
                let i = Iso::new(o, st.lage.rot);
                if breit > 0.0 { breite[n].push(transform(&i, [breit as f32 + 0.008, 1.0, 1.0])) } else { runde[n].push(transform(&i, [1.0; 3])) }
                // (far away the glare is all one sees of it: it does not shrink below what a pixel shows)
                let weit = (o - auge).length();
                scheine.push(transform(&Iso::at(o), [((0.13 + 0.5 * breit).max(0.0016 * weit) * (0.55 + 0.45 * k)) as f32; 3]));
            }
        }
        for n in 0..3 {
            self.balken[n].legen(s, &breite[n])?;
            self.rund[n].legen(s, &runde[n])?;
        }
        self.schein.legen(s, &scheine)
    }
}

/// its blue lights: where in the world, how wide, how bright now
fn lampen<'a>(b: &'a Bauart, st: &'a Stand, takt: f64) -> impl Iterator<Item = (Vec3, f64, f64)> + 'a {
    b.sanitaet.iter().flat_map(move |a| a.lampen.iter().enumerate().map(move |(n, &(o, breit))| (st.lage.transform_point(o), breit, blitz(takt.max(0.0) as u64, n))))
}

/// what the flashes throw on the ground, the walls and whoever stands there
pub fn lichter(b: &Bauart, st: &Stand, takt: f64, auge: Vec3) -> Vec<Light> {
    let weit = (st.lage.pos - auge).length();
    if !st.leuchtet || weit > WEIT || b.sanitaet.is_none() {
        return Vec::new();
    }
    let nah = clamp((WEIT - weit) / 40.0, 0.0, 1.0);
    // (a beam each, away from the vehicle's middle and a little down: a lamp on the roof throws nothing on the ground under it; what it throws is
    // hardly seen in the sun)
    lampen(b, st, takt).filter(|l| l.2 > STUFEN[2]).map(|(o, _, k)| {
        let a = st.lage.inverse_transform_point(o) - b.mitte;
        let d = st.lage.rot.rotate(Vec3::new(3.0 * a.x, 0.0, a.z).normalize_or_zero() - Vec3::new(0.0, 0.35, 0.0)).normalize_or_zero();
        let punkt = Light::point((o + d * 0.12).to_array(), [0.05, 0.18, 1.0], (STARK * k * nah) as f32, Some(30.0));
        Light { kind: LightKind::Spot { inner: 0.45, outer: 1.15 }, direction: d.to_array(), ..punkt }
    }).collect()
}
