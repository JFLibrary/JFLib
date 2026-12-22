// bild_zug -- (wave 5, the story) the train of the arrival and the new arrival's suitcase in the scene (szene.rs)
//
//   Stand    what a tick shows of them (von), between two ticks for a frame (zwischen)
//   Dampf    the engine's smoke and steam (stadtrauch.rs runs it with the town's)
//   Teile    their models (content/zug), read from the disk only when a train or a suitcase is first shown: at the loading screen of a new
//            game, never while one walks through the town.  setzen puts the wheels, the rods, the door and the suitcase where a Stand says
//   tragen   the arm that carries the suitcase: it hangs, its fingers are closed, it hardly swings
//
// The engine's rods follow its wheels: the coupling rods go with their pins in a circle, the connecting rods from the middle axle's pin
// to the crosshead, which runs on the line of the cylinder (content/zug/zug_masse.jfs has the measures, lok_bau.jfs the parts' names).

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use anim::{Pose, Skeleton, Wrap};
use game2_core::daten::Daten;
use game2_core::fahrer::Fahrer;
use game2_core::gang::Gang;
use game2_core::spiel::Spiel;
use game2_core::zug::{MASSE_JFS, TEILE, TUER, WAGEN};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Iso, Quat, Vec3};
use render3d::effects::{Dose, Effect, Effects, Source};
use render3d::{Renderer, Scene};

use crate::fuhrpark::{um, Gefaehrt, Lader, Modell, Vorrat};
use crate::welt::Welt;

/// the train as a tick shows it
#[derive(Clone, Copy, Debug)]
pub struct ZugBild {
    /// the engine and its carriages
    pub lage: [Iso; TEILE],
    /// the way its wheels have turned (m)
    pub weg: f64,
    pub v: f64,
    pub a: f64,
    pub tuer: f64,
    pub steht: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stand {
    pub zug: Option<ZugBild>,
    /// the player's figure has its suitcase in the hand
    pub koffer: bool,
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let Some(k) = &s.kapitel else { return Stand::default() };
        let g = &k.daten.gleis;
        let zug = k.zug.as_ref().map(|z| ZugBild { lage: core::array::from_fn(|i| g.lage(z.s, i)), weg: z.radweg(g), v: z.v, a: z.a, tuer: z.tuer, steht: matches!(z.phase, game2_core::zug::Phase::Steht(_)) });
        Stand { zug, koffer: s.mit_koffer() }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        let zug = match (&a.zug, &b.zug) {
            (Some(x), Some(y)) if (x.lage[0].pos - y.lage[0].pos).length() < 3.0 => Some(ZugBild {
                lage: core::array::from_fn(|i| Iso::new(x.lage[i].pos.lerp(y.lage[i].pos, k), game::nlerp(x.lage[i].rot, y.lage[i].rot, k))),
                weg: x.weg + (y.weg - x.weg) * k,
                tuer: x.tuer + (y.tuer - x.tuer) * k,
                ..*y
            }),
            (_, y) => *y,
        };
        Stand { zug, koffer: b.koffer }
    }
}

/// the measures the moving parts need (zug_masse.jfs)
struct Masse {
    lok_rad: f64,
    kurbel: f64,
    achsen: [f64; 3],
    treib_x: f64,
    treib: f64,
    /// the chimney's mouth, the safety valve, the cylinders
    schornstein: Vec3,
    ventil: Vec3,
    zylinder: Vec3,
    wagen_rad: f64,
    wagen_achsen: f64,
    /// the door's hinge: x, z of door 0, from door to door
    angel: [f64; 3],
}

impl Masse {
    fn lesen() -> Result<Masse, String> {
        let d = Daten::lesen(MASSE_JFS).map_err(|e| alloc::format!("zug_masse.jfs: {e}"))?;
        let w = |a: &str, n: &str| d.get(a).and_then(|v| v.get(n)).ok_or_else(|| alloc::format!("zug_masse.jfs: {a}.{n} fehlt"));
        let z = |a: &str, n: &str| w(a, n).and_then(|v| v.zahl().ok_or_else(|| alloc::format!("zug_masse.jfs: {a}.{n}")));
        let v = |a: &str, n: &str| w(a, n).and_then(|v| v.zahlen::<3>().map(Vec3::from).ok_or_else(|| alloc::format!("zug_masse.jfs: {a}.{n}")));
        let zylinder = v("lok", "zylinder")?;
        let (halb, kasten, abteil) = (z("wagen", "halb")?, z("wagen", "kasten")?, z("wagen", "abteil")?);
        let tuer = w("wagen", "tuer")?.zahlen::<2>().ok_or("zug_masse.jfs: wagen.tuer")?;
        let achsen = w("wagen", "achsen")?.liste().and_then(|l| l.first()).and_then(|v| v.zahl()).ok_or("zug_masse.jfs: wagen.achsen")?.abs();
        Ok(Masse {
            lok_rad: z("lok", "rad")?,
            kurbel: z("lok", "kurbel")?,
            achsen: w("lok", "achsen")?.zahlen::<3>().ok_or("zug_masse.jfs: lok.achsen")?,
            treib_x: z("lok", "treib_x")?,
            treib: z("lok", "treib")?,
            schornstein: v("lok", "schornstein")?,
            ventil: v("lok", "ventil")?,
            zylinder,
            wagen_rad: z("wagen", "rad")?,
            wagen_achsen: achsen,
            // (the first compartment begins 3 cm behind the front wall)
            angel: [halb, kasten - 0.03 - 0.5 * abteil + 0.5 * tuer[0], -abteil],
        })
    }
}

/// which part of the engine moves how
fn lok_gruppe(name: &str) -> Option<&'static str> {
    const G: [&str; 9] = ["satz 1", "satz 2", "satz 3", "kuppel l", "kuppel r", "treib l", "treib r", "kolben l", "kolben r"];
    Some(G.iter().find(|g| name.starts_with(**g)).copied().unwrap_or("lok"))
}

fn wagen_gruppe(name: &str) -> Option<&'static str> {
    const G: [&str; 8] = ["satz v", "satz h", "tuer 0", "tuer 1", "tuer 2", "tuer 3", "tuer 4", "tuer 5"];
    Some(G.iter().find(|g| name.starts_with(**g)).copied().unwrap_or("wagen"))
}

struct Modelle {
    lok: (Modell, Gefaehrt),
    wagen: Vec<(Modell, Gefaehrt)>,
    koffer: (Modell, Gefaehrt),
}

pub struct Teile {
    welt: Arc<Welt>,
    masse: Masse,
    modelle: Option<Modelle>,
    /// this world has no such models (baked before them)
    fehlt: bool,
}

impl Teile {
    pub fn neu(welt: &Arc<Welt>) -> Result<Teile, String> {
        Ok(Teile { welt: welt.clone(), masse: Masse::lesen()?, modelle: None, fehlt: false })
    }

    fn laden(&mut self, r: &mut Renderer, s: &mut Scene) -> Result<Option<Modelle>, String> {
        let e = |x: gpu::GpuError| alloc::format!("Zug: {x}");
        let mut v = Vorrat::default();
        type G = crate::fuhrpark::Gruppierung;
        let gr = |f: fn(&str) -> Option<&'static str>| -> G { Arc::new(move |n: &str| f(n).map(String::from)) };
        // (the carriage behind the engine is of the third class, the one behind it of the second)
        let namen: [(&str, G); 4] = [("zug_lok", gr(lok_gruppe)), ("zug_wagen_3", gr(wagen_gruppe)), ("zug_wagen_2", gr(wagen_gruppe)), ("koffer", gr(|_| Some("koffer")))];
        let mut l = Lader::neu(namen.iter().map(|(n, g)| (self.welt.modell_ordner(n), Some(g.clone()))).collect());
        let mut alle: Vec<(Modell, Gefaehrt)> = Vec::new();
        for _ in 0..namen.len() {
            let Some(f) = l.naechstes()? else { return Ok(None) };
            let m = Modell::neu(r, &mut v, &f)?;
            let g = Gefaehrt::neu(s, &m, &mut |k| v.stoff(r, &f.doc.materials[k], [1.0; 3])).map_err(e)?;
            alle.push((m, g));
        }
        let Some(koffer) = alle.pop() else { return Ok(None) };
        let wagen = alle.split_off(1);
        let Some(lok) = alle.pop() else { return Ok(None) };
        Ok(Some(Modelle { lok, wagen, koffer }))
    }

    /// `hand`: the right hand of the player's figure, when it is in the picture
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, st: &Stand, hand: Option<Iso>) -> gpu::Result<()> {
        let koffer = hand.filter(|_| st.koffer);
        if self.modelle.is_none() {
            if self.fehlt || st.zug.is_none() && koffer.is_none() {
                return Ok(());
            }
            match self.laden(r, s) {
                Ok(m) => {
                    self.fehlt = m.is_none();
                    self.modelle = m;
                }
                Err(e) => {
                    crate::out(&alloc::format!("game2: {e}\n"));
                    self.fehlt = true;
                }
            }
        }
        let Some(m) = self.modelle.as_mut() else { return Ok(()) };
        match koffer {
            Some(h) => m.koffer.1.setzen(s, &m.koffer.0, &mut |_| Some((h.mul(&Iso::at(Vec3::new(0.0, -GRIFF, 0.0))), [1.0; 3])))?,
            None => m.koffer.1.weg(s)?,
        }
        let Some(z) = &st.zug else {
            m.lok.1.weg(s)?;
            for w in &mut m.wagen {
                w.1.weg(s)?;
            }
            return Ok(());
        };
        let eins = [1.0f32; 3];
        let ma = &self.masse;
        let lok = z.lage[0];
        let phi = z.weg / ma.lok_rad;
        let (sn, cs) = sincos(phi);
        // a pin's place off its axle: the left one ahead, the right one below at the beginning
        let zapfen = |links: bool| if links { (-ma.kurbel * sn, ma.kurbel * cs) } else { (-ma.kurbel * cs, -ma.kurbel * sn) };
        let ruhe = |links: bool| if links { (0.0, ma.kurbel) } else { (-ma.kurbel, 0.0) };
        // the crosshead's place for a pin
        let kreuz = |(y, z): (f64, f64)| z + sqrt(ma.treib * ma.treib - y * y);
        m.lok.1.setzen(s, &m.lok.0, &mut |g| {
            let links = g.ends_with(" l");
            let (p, p0) = (zapfen(links), ruhe(links));
            Some((
                match g {
                    "satz 1" | "satz 2" | "satz 3" => {
                        let k = (g.as_bytes()[5] - b'1') as usize;
                        lok.mul(&um(Vec3::new(0.0, ma.lok_rad, ma.achsen[k]), Quat::from_axis_angle(Vec3::X, phi)))
                    }
                    "kuppel l" | "kuppel r" => lok.mul(&Iso::at(Vec3::new(0.0, p.0 - p0.0, p.1 - p0.1))),
                    "treib l" | "treib r" => {
                        // (its slope: from the pin up or down to the crosshead's line; about its big end)
                        let steil = |q: (f64, f64)| atan2(q.0, kreuz(q) - q.1);
                        let x = if links { ma.treib_x } else { -ma.treib_x };
                        lok.mul(&Iso::at(Vec3::new(0.0, p.0 - p0.0, p.1 - p0.1))).mul(&um(Vec3::new(x, ma.lok_rad + p0.0, p0.1), Quat::from_axis_angle(Vec3::X, steil(p) - steil(p0))))
                    }
                    "kolben l" | "kolben r" => lok.mul(&Iso::at(Vec3::new(0.0, 0.0, kreuz(p) - kreuz(p0)))),
                    _ => lok,
                },
                eins,
            ))
        })?;
        for (i, w) in m.wagen.iter_mut().enumerate().take(WAGEN) {
            let l = z.lage[1 + i];
            let phi = z.weg / ma.wagen_rad;
            w.1.setzen(s, &w.0, &mut |g| {
                Some((
                    match g {
                        "satz v" | "satz h" => l.mul(&um(Vec3::new(0.0, ma.wagen_rad, if g == "satz v" { ma.wagen_achsen } else { -ma.wagen_achsen }), Quat::from_axis_angle(Vec3::X, phi))),
                        _ if g.starts_with("tuer") => {
                            let k = (g.as_bytes()[5] - b'0') as usize;
                            let auf = if TUER == (1 + i, k) { glatt(z.tuer) } else { 0.0 };
                            l.mul(&um(Vec3::new(ma.angel[0], 0.0, ma.angel[1] + ma.angel[2] * k as f64), Quat::from_axis_angle(Vec3::Y, -80.0f64.to_radians() * auf)))
                        }
                        _ => l,
                    },
                    eins,
                ))
            })?;
        }
        Ok(())
    }
}

/// the engine's smoke and steam
#[derive(Clone, Copy, Debug)]
pub struct Dampf {
    /// the chimney (coal smoke, the used steam), the safety valve, the cylinders' cocks
    rauch: Source,
    stoss: Source,
    ventil: Source,
    zylinder: [Source; 2],
    orte: Option<([Vec3; 3], f64)>,
    /// where the chimney was a frame ago
    vorher: Option<Vec3>,
}

impl Dampf {
    pub fn neu() -> Dampf {
        let orte = Masse::lesen().ok().map(|m| ([m.schornstein, m.ventil, m.zylinder], m.lok_rad));
        Dampf { rauch: Source::new(Effect::Chimney), stoss: Source::new(Effect::Steam), ventil: Source::new(Effect::Steam), zylinder: [Source::new(Effect::Steam); 2], orte, vorher: None }
    }

    /// a frame's: it works (four beats a turn of its wheels), it rolls, it stands and blows off
    pub fn setzen(&mut self, s: &mut Scene, fx: &mut Effects, z: Option<&ZugBild>, dt: f64) -> gpu::Result<()> {
        let (Some(z), Some((orte, rad))) = (z, self.orte) else {
            self.vorher = None;
            return Ok(());
        };
        let [schorn, ventil, zyl] = orte;
        let welt = |p: Vec3| z.lage[0].transform_point(p).to_array();
        let faehrt = !z.steht && z.v > 0.01;
        let zieht = faehrt && z.a > -0.05;
        // (out of the chimney along the way it went since the last picture, and a part of its speed with it: a plume, no dots)
        let oben = z.lage[0].transform_point(schorn);
        let her = self.vorher.replace(oben).filter(|v| (*v - oben).length() < 2.0);
        let mit = z.lage[0].rot.rotate(Vec3::new(0.0, 0.0, 0.35 * z.v)).to_array();
        let fahne = |d: Dose| {
            let mut d = d;
            (d.from, d.carried) = (her.map(|v| v.to_array()), mit);
            d
        };
        // the coal's smoke: always, more when it works
        fx.run(s, &mut self.rauch, &fahne(Dose::new(oben.to_array()).sized(2.8).strong(if z.steht { 0.9 } else { 1.7 }).tinted([0.62, 0.62, 0.64])), dt)?;
        if faehrt && !zieht {
            // (it runs out with the steam shut off: the blower alone keeps the fire's draught)
            fx.run(s, &mut self.stoss, &fahne(Dose::new(oben.to_array()).sized(1.5).strong(0.9).tinted([0.90, 0.90, 0.92])), dt)?;
        }
        if zieht {
            // a beat of the used steam at every quarter of a turn; fast they run into one
            let (si, _) = sincos(2.0 * z.weg / rad);
            let schlag = si * si;
            let schnell = clamp(z.v / 6.0, 0.0, 1.0);
            fx.run(s, &mut self.stoss, &fahne(Dose::new(oben.to_array()).sized(1.9).strong(0.4 + 1.6 * (schlag * (1.0 - schnell) + 0.5 * schnell)).tinted([0.90, 0.90, 0.92])), dt)?;
        }
        if z.steht {
            fx.run(s, &mut self.ventil, &Dose::new(welt(ventil)).sized(0.6).strong(0.8), dt)?;
        }
        // it starts and stops with open cocks: the water out of the cylinders, to both sides
        if faehrt && z.v < 2.2 {
            for (k, q) in self.zylinder.iter_mut().enumerate() {
                let x = if k == 0 { 1.0 } else { -1.0 };
                let mut d = Dose::new(welt(Vec3::new(x * (zyl.x + 0.25), zyl.y - 0.25, zyl.z))).sized(0.8).strong(0.8 * (1.0 - z.v / 2.2));
                d.dir = z.lage[0].rot.rotate(Vec3::new(x, 0.15, 0.2)).normalize_or_zero().to_array();
                fx.run(s, q, &d, dt)?;
            }
        }
        Ok(())
    }
}

fn glatt(x: f64) -> f64 {
    let x = clamp(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// the suitcase's grip over its foot (koffer.jfs)
const GRIFF: f64 = 0.405;

/// the right arm carries: it hangs as in the idle clip and hardly swings, the fingers closed as at the steering wheel.  `tmp`: a pose to
/// work in
pub fn tragen(sk: &Skeleton, gang: &Gang, fahrer: &Fahrer, pose: &mut Pose, tmp: &mut Pose) {
    gang.clips[0].sample(sk, 0.0, Wrap::Loop, tmp);
    for (i, b) in sk.bones().iter().enumerate() {
        if ["upperarm_r", "forearm_r", "hand_r"].contains(&b.name.as_str()) {
            pose.local[i].rot = game::nlerp(tmp.local[i].rot, pose.local[i].rot, if b.name == "upperarm_r" { 0.22 } else { 0.0 });
        }
    }
    fahrer.pose(sk, 0.0, tmp);
    for (i, b) in sk.bones().iter().enumerate() {
        if b.name.ends_with("_r") && ["index", "middle", "ring", "pinky", "thumb"].iter().any(|f| b.name.starts_with(f)) {
            pose.local[i].rot = tmp.local[i].rot;
        }
    }
}

/// the grip in the closed right hand: under the knuckle of the middle finger, upright, its length along the way the figure looks.
/// `place`: the figure's placement (its root), `model` its bones in the model's frame
pub fn griff(sk: &Skeleton, model: &[anim::Transform], place: &Iso, gier: f64) -> Option<Iso> {
    let (h, f) = (model.get(sk.find("hand_r")?)?.pos, sk.find("middle_01_r").and_then(|i| model.get(i)).map(|t| t.pos));
    let p = f.map_or(h, |f| h + (f - h) * 1.12);
    Some(Iso::new(place.transform_point(p), Quat::from_axis_angle(Vec3::Y, gier)))
}
