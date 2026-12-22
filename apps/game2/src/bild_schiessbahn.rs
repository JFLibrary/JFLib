// bild_schiessbahn -- (Munster, military round 3) the infantry's range in the scene (game2_core schiessbahn.rs says what is there): its targets, which
// fold and run, the holes in them, the screens at the lanes with the target of each and its holes, the light of its lamps at dusk.  The stand, the
// boards and the hut are buildings of the map like the others (bild_munster.rs).
//
// The models: content/munster/schiessscheibe.jfs (munster_ziel_*), schiessschiene.jfs; one that is not baked is made here as a plain board.

use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::Gelaende;
use game2_core::schiessbahn::{self as bahn, Loch, BAHNEN, BILD, KRONEN, LAUF, LINIE, MASSE, SCHIRM_DREH, WALL_B, WELLE, WERFER_X};
use game2_core::spiel::Spiel;
use physics::math::sincos;
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Light, LightKind, Material, MaterialId, MeshData, MeshId, Renderer, Scene};

use crate::fuhrpark::transform;

type Netz = Vec<(MeshId, MaterialId)>;

/// the models of the kinds (schiessbahn.rs RING_25 ..), then the runners'
pub const MODELLE: [&str; 6] = ["ziel_ring25", "ziel_ring50", "ziel_klein", "ziel_gross", "ziel_tafel", "ziel_laeufer"];

/// what a picture needs of the range
#[derive(Clone, Debug, Default)]
pub struct Stand {
    /// each target: where its foot is, how far it has folded
    pub ziele: Vec<(Vec3, f64)>,
    /// (the target's number, a hole in it), in the order of the targets
    pub loecher: Vec<(u16, Loch)>,
    /// the target each lane's screen shows
    pub schirme: Vec<Option<u16>>,
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let Some(k) = &s.karte else { return Stand::default() };
        let b = &k.schiessbahn;
        Stand {
            ziele: b.ziele.iter().map(|z| (z.ort, z.klappt)).collect(),
            loecher: b.ziele.iter().enumerate().flat_map(|(n, z)| z.loecher.iter().map(move |l| (n as u16, *l))).collect(),
            schirme: (0..=BAHNEN).map(|n| b.auf_dem_schirm(n).map(|z| z as u16)).collect(),
        }
    }

    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        let mut out = b.clone();
        for (x, y) in out.ziele.iter_mut().zip(&a.ziele) {
            // (a runner that is put to its other end does not fly there)
            if (x.0 - y.0).length() < 0.5 {
                *x = (y.0.lerp(x.0, k), y.1 + (x.1 - y.1) * k);
            }
        }
        out
    }
}

/// a flat picture facing +z out of triangles
#[derive(Default)]
struct Flach {
    p: Vec<[f32; 3]>,
    ix: Vec<u32>,
}

impl Flach {
    /// a strip between two lines of as many points
    fn band(&mut self, a: &[[f64; 2]], b: &[[f64; 2]], z: f64) {
        let o = self.p.len() as u32;
        for (a, b) in a.iter().zip(b) {
            self.p.push([a[0] as f32, a[1] as f32, z as f32]);
            self.p.push([b[0] as f32, b[1] as f32, z as f32]);
        }
        for k in 0..a.len() as u32 - 1 {
            let i = o + 2 * k;
            self.ix.extend([i, i + 1, i + 2, i + 2, i + 1, i + 3]);
        }
    }

    /// a ring about (0, y); innen = 0: a disc
    fn ring(&mut self, y: f64, aussen: f64, innen: f64, z: f64) {
        let n = 40;
        let rund = |r: f64| -> Vec<[f64; 2]> {
            (0..=n)
                .map(|k| {
                    let (s, c) = sincos(-(k as f64) * core::f64::consts::TAU / n as f64);
                    [r * c, y + r * s]
                })
                .collect()
        };
        self.band(&rund(aussen), &rund(innen), z);
    }

    fn netz(&self, r: &mut Renderer) -> gpu::Result<MeshId> {
        r.add_mesh(&MeshData { positions: &self.p, normals: &vec![[0.0, 0.0, 1.0]; self.p.len()], uvs: &vec![[0.0; 2]; self.p.len()], indices: &self.ix })
    }
}

/// a target as a picture `mal` as large, its middle at (0, 0): the board, the dark of it (rings, black)
fn schild(r: &mut Renderer, art: u8, mal: f64) -> gpu::Result<[MeshId; 2]> {
    let [_, unten, oben, ringe] = MASSE[art as usize];
    let m = 0.5 * (unten + oben);
    let (mut hell, mut dunkel) = (Flach::default(), Flach::default());
    let n = 36;
    let rand = |q: f64| -> Vec<[f64; 2]> {
        (0..=n)
            .map(|k| {
                let v = unten + (oben - unten) * k as f64 / n as f64;
                [q * bahn::umriss(art, v).unwrap_or(0.0) * mal, (v - m) * mal]
            })
            .collect()
    };
    hell.band(&rand(-1.0), &rand(1.0), 0.0);
    if ringe > 0.0 {
        for k in 0..6 {
            let a = ringe * mal * (10 - k) as f64 / 10.0;
            dunkel.ring(0.0, a, a - 0.0013, 0.001);
        }
        dunkel.ring(0.0, 0.4 * ringe * mal, 0.0, 0.001);
    } else {
        dunkel.ring(0.0, 0.012, 0.0095, 0.001);
    }
    Ok([hell.netz(r)?, dunkel.netz(r)?])
}

/// how much smaller a kind is on the screen
fn mal(art: u8) -> f64 {
    let [b, unten, oben, _] = MASSE[art as usize];
    (0.90 * BILD[0] / b).min(1.80 * BILD[1] / (oben - unten))
}

struct Ziel {
    art: u8,
    /// the foot, the board; how they stood last
    fuss: Vec<InstanceId>,
    klapp: Vec<InstanceId>,
    lage: (Vec3, f64),
    loecher: Vec<(Loch, [InstanceId; 2])>,
}

struct Schirm {
    lage: Iso,
    ziel: Option<u16>,
    bild: Vec<InstanceId>,
    loecher: Vec<(Loch, InstanceId)>,
}

pub struct Teile {
    ziele: Vec<Ziel>,
    schirme: Vec<Schirm>,
    /// a hole: the torn rim, the dark in it (discs of radius 1)
    loch: [(MeshId, MaterialId); 2],
    /// on the screens: per kind its board and its rings; a hole there: the last one, the others
    schilder: Vec<[MeshId; 2]>,
    punkt: MeshId,
    farben: [MaterialId; 4],
    /// the exposure the screens' materials were made for
    belichtet: f32,
}

/// the screens' colours: the board, the rings, the last hole, the others
const FARBEN: [[f32; 3]; 4] = [[0.62, 0.60, 0.52], [0.035, 0.04, 0.045], [0.90, 0.10, 0.03], [0.05, 0.26, 0.75]];

fn schein(k: usize, belichtung: f32) -> Material {
    let c = FARBEN[k].map(|v| v * 0.75 / belichtung.max(0.05));
    Material { roughness: 0.6, emissive: c, ..Material::color(0.02, 0.02, 0.02) }
}

/// a plain board for a kind that is not baked: the foot (nothing), the board
fn ersatz(r: &mut Renderer, art: u8) -> gpu::Result<Vec<Netz>> {
    let [_, unten, oben, _] = MASSE[art as usize];
    let mut f = Flach::default();
    let rand = |q: f64| -> Vec<[f64; 2]> { (0..=36).map(|k| unten + (oben - unten) * k as f64 / 36.0).map(|v| [q * bahn::umriss(art, v).unwrap_or(0.0), v]).collect() };
    f.band(&rand(-1.0), &rand(1.0), 0.0);
    let stoff = r.add_material(&Material { roughness: 0.9, ..Material::color(0.70, 0.66, 0.52) })?;
    Ok(vec![Vec::new(), vec![(f.netz(r)?, stoff)]])
}

/// a board's frame in the world: its painted side to the stand (-z), folded it lies away from it
fn brett(ort: Vec3, klappt: f64) -> Iso {
    let kipp = Quat::from_axis_angle(Vec3::X, -klappt * 88.0 * core::f64::consts::PI / 180.0);
    Iso::new(ort, Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI).mul(kipp))
}

fn dazu(s: &mut Scene, netz: &[(MeshId, MaterialId)], i: &Iso, gross: [f32; 3]) -> gpu::Result<Vec<InstanceId>> {
    netz.iter().map(|&(mesh, material)| s.add(Instance { mesh, material, transform: transform(i, gross) })).collect()
}

/// how large a hole is drawn in a target (m): larger than it is, or one saw none
fn loch_radius(art: u8) -> f64 {
    [0.006, 0.010, 0.010, 0.012, 0.016][art as usize]
}

impl Teile {
    /// `modelle`: in the order of MODELLE (None: not baked), the rails' (none: nothing)
    pub fn neu(r: &mut Renderer, s: &mut Scene, g: &Gelaende, modelle: Vec<Option<Vec<Netz>>>, schiene: Option<Netz>) -> gpu::Result<Teile> {
        let mut arten = Vec::new();
        for (k, m) in modelle.into_iter().enumerate() {
            arten.push(match m {
                Some(m) => m,
                None => ersatz(r, if k == 5 { bahn::GROSS } else { k as u8 })?,
            });
        }
        // ---- the targets as a new game has them
        let mut ziele = Vec::new();
        for z in bahn::ziele(g) {
            let m = &arten[if z.fahrt.is_some() { 5 } else { z.art as usize }];
            let i = brett(z.ort, 0.0);
            ziele.push(Ziel { art: z.art, fuss: dazu(s, &m[0], &i, [1.0; 3])?, klapp: dazu(s, &m[1], &i, [1.0; 3])?, lage: (z.ort, 0.0), loecher: Vec::new() });
            // ---- a runner's rails, from bank to bank
            if let (Some(_), Some(n)) = (z.fahrt, &schiene) {
                let mut x = LAUF[0];
                while x < LAUF[1] + 2.0 {
                    dazu(s, n, &Iso::at(g.ort(x, z.ort.z) + Vec3::new(0.0, WELLE[1], 0.0)), [1.0; 3])?;
                    x += 6.0;
                }
            }
        }
        // ---- the holes and the screens
        let mut scheibe = Flach::default();
        scheibe.ring(0.0, 1.0, 0.0, 0.0);
        let punkt = scheibe.netz(r)?;
        let loch = [(punkt, r.add_material(&Material { roughness: 0.95, ..Material::color(0.62, 0.55, 0.42) })?), (punkt, r.add_material(&Material { roughness: 1.0, ..Material::color(0.008, 0.008, 0.008) })?)];
        let mut schilder = Vec::new();
        for art in 0..MASSE.len() as u8 {
            schilder.push(schild(r, art, mal(art))?);
        }
        let belichtet = s.exposure();
        let mut farben = [loch[0].1; 4];
        for (k, f) in farben.iter_mut().enumerate() {
            *f = r.add_material(&schein(k, belichtet))?;
        }
        let schirme = (0..=BAHNEN)
            .map(|n| {
                let lage = Iso::new(bahn::schirm(n), Quat::from_axis_angle(Vec3::Y, SCHIRM_DREH[0]).mul(Quat::from_axis_angle(Vec3::X, -SCHIRM_DREH[1])));
                Schirm { lage, ziel: None, bild: Vec::new(), loecher: Vec::new() }
            })
            .collect();
        Ok(Teile { ziele, schirme, loch, schilder, punkt, farben, belichtet })
    }

    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, st: &Stand) -> gpu::Result<()> {
        // (the screens shine as bright at dusk as by day: the picture is exposed longer then)
        let b = s.exposure();
        if (b - self.belichtet).abs() > 0.02 * b {
            self.belichtet = b;
            for (k, &f) in self.farben.iter().enumerate() {
                r.set_material(f, &schein(k, b))?;
            }
        }
        let mut rest = &st.loecher[..];
        for (n, (z, &lage)) in self.ziele.iter_mut().zip(&st.ziele).enumerate() {
            let m = rest.iter().take_while(|l| l.0 as usize == n).count();
            let (hier, danach) = rest.split_at(m);
            rest = danach;
            let anders = z.lage != lage;
            if anders {
                z.lage = lage;
                let (steht, liegt) = (transform(&brett(lage.0, 0.0), [1.0; 3]), transform(&brett(lage.0, lage.1), [1.0; 3]));
                for &id in &z.fuss {
                    s.set_transform(id, &steht)?;
                }
                for &id in &z.klapp {
                    s.set_transform(id, &liegt)?;
                }
            }
            // ---- its holes: those there are stay, new ones are added, after new targets they go
            for (_, ids) in z.loecher.drain(hier.len().min(z.loecher.len())..) {
                for id in ids {
                    s.remove(id)?;
                }
            }
            let i = brett(lage.0, lage.1);
            let gross = loch_radius(z.art);
            for (k, &(_, l)) in hier.iter().enumerate() {
                let wo = |tief: f64, mal: f64| transform(&i.mul(&Iso::at(Vec3::new(l.u as f64, l.v as f64, tief))), [(gross * mal) as f32; 3]);
                match z.loecher.get_mut(k) {
                    Some((alt, _)) if *alt == l && !anders => {}
                    Some((alt, ids)) => {
                        *alt = l;
                        s.set_transform(ids[0], &wo(0.0095, 1.5))?;
                        s.set_transform(ids[1], &wo(0.0115, 1.0))?;
                    }
                    None => {
                        let [(rand, papier), (mitte, dunkel)] = self.loch;
                        let a = s.add(Instance { mesh: rand, material: papier, transform: wo(0.0095, 1.5) })?;
                        let b = s.add(Instance { mesh: mitte, material: dunkel, transform: wo(0.0115, 1.0) })?;
                        z.loecher.push((l, [a, b]));
                    }
                }
            }
        }
        // ---- the screens
        for (x, &ziel) in self.schirme.iter_mut().zip(&st.schirme) {
            let Some(n) = ziel.filter(|n| (*n as usize) < self.ziele.len()) else { continue };
            let art = self.ziele[n as usize].art;
            let hier: Vec<Loch> = st.loecher.iter().filter(|l| l.0 == n).map(|l| l.1).collect();
            if x.ziel != ziel {
                for id in x.bild.drain(..).chain(x.loecher.drain(..).map(|l| l.1)) {
                    s.remove(id)?;
                }
                x.ziel = ziel;
                let [hell, dunkel] = self.schilder[art as usize];
                x.bild = dazu(s, &[(hell, self.farben[0]), (dunkel, self.farben[1])], &x.lage, [1.0; 3])?;
            }
            if x.loecher.len() == hier.len() && x.loecher.iter().zip(&hier).all(|(a, b)| a.0 == *b) {
                continue;
            }
            for (_, id) in x.loecher.drain(..) {
                s.remove(id)?;
            }
            let [_, unten, oben, _] = MASSE[art as usize];
            for (k, l) in hier.iter().enumerate() {
                let letzter = k + 1 == hier.len();
                let p = Vec3::new(l.u as f64 * mal(art), (l.v as f64 - 0.5 * (unten + oben)) * mal(art), if letzter { 0.003 } else { 0.002 });
                let i = x.lage.mul(&Iso::at(p));
                let farbe = self.farben[if letzter { 2 } else { 3 }];
                let id = s.add(Instance { mesh: self.punkt, material: farbe, transform: transform(&i, [if letzter { 0.0085 } else { 0.0065 }; 3]) })?;
                x.loecher.push((*l, id));
            }
        }
        Ok(())
    }
}

/// the lamps of the range: under the roof, at the launchers' stand, along the lanes (one sees them at dusk; by day the sun is so much brighter)
pub fn lichter(g: &Gelaende) -> Vec<Light> {
    let (kalt, warm) = ([1.0, 0.97, 0.90], [1.0, 0.90, 0.72]);
    let mut v: Vec<Light> = (0..BAHNEN).map(|k| Light::point([bahn::mitte(k), 12.0 + 2.75, LINIE - 1.6], kalt, 0.13, Some(8.0))).collect();
    for x in [-7.6, 7.6] {
        v.push(Light::point([WERFER_X + x, 12.0 + 3.9, LINIE - 5.7], kalt, 0.42, Some(16.0)));
    }
    // (their heads hang 1.2 m over the lanes: lampe.jfs; they shine at the row of targets, not at the bank behind them)
    for weit in [27.0, 102.0, 202.0, 290.0] {
        for (x, zu) in [(KRONEN[0] - WALL_B[0] - 1.5, -1.0), (KRONEN[1] + WALL_B[0] + 1.5, 1.0), (KRONEN[2] + WALL_B[0] + 1.5, 1.0)] {
            let o = g.ort(x, LINIE + weit);
            v.push(Light { kind: LightKind::Spot { inner: 0.55, outer: 1.15 }, direction: [zu, -0.55, 0.0], ..Light::point([o.x, o.y + 7.7, o.z], warm, 4.0, Some(45.0)) });
        }
    }
    v
}
