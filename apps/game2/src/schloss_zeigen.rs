// schloss_zeigen -- (wave 5 part 2) what moves in castle Hohenkalm, in the scene (szene.rs): the gate's leaves, the hidden door in the
// boards, the hands on the keep's four dials, the clockwork's wheels, its weights and its pendulum, the wedge, the cloth over the
// figures
//
//   Stand    what a tick shows of it (game2_core schloss.rs), between two ticks for a frame
//   Teile    its pieces on the GPU, from one model (modelle/schloss_teile: content/stadt/schloss_teile.jfs), one instance each;
//            setzen moves those whose place changed
//
// A node of the model is named "NAME|x,y,z|ax,ay,az": what it is, the point it turns about, the axis, in the castle's frame.  A
// world without the model (the town until it has its terrain) has none of it.
//
// The dials: ten past four until the clock goes, then the town's time: the window has a morning and an evening, no clock, so the
// morning begins at 9:12 and the evening at 18:40, and a minute there is a minute at the desk.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::schloss::{drehung, Daten, PENDEL_ZEIT};
use game2_core::spiel::{Spiel, DT};
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Light, Renderer, Scene, Transform};

use crate::luft::Tageszeit;
use crate::welt::Welt;

/// castle Hohenkalm after a tick
#[derive(Clone, Debug, Default)]
pub struct Stand {
    /// the world has the castle
    pub da: bool,
    /// how far each of its doors is open
    pub auf: Vec<f64>,
    pub pendel: f64,
    /// seconds the clock has been going (None: it stands)
    pub gang: Option<f64>,
    pub tuch: bool,
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        match &s.schloss {
            Some(h) => Stand { da: true, auf: h.auf.clone(), pendel: h.pendel, gang: h.gang.map(|g| g as f64 * DT), tuch: h.tuch },
            None => Stand::default(),
        }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        let mut o = b.clone();
        let misch = |x: f64, y: f64| x + (y - x) * k;
        for (o, (x, y)) in o.auf.iter_mut().zip(a.auf.iter().zip(&b.auf)) {
            *o = misch(*x, *y);
        }
        o.pendel = misch(a.pendel, b.pendel);
        if let (Some(x), Some(y)) = (a.gang, b.gang) {
            o.gang = Some(misch(x, y));
        }
        o
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Was {
    Tuer(usize),
    Stunde,
    Minute,
    /// a wheel (0 .. 3)
    Rad(usize),
    Pendel,
    Gewicht,
    Seil,
    Keil,
    Tuch,
    Haufen,
}

struct Stueck {
    inst: InstanceId,
    was: Was,
    ort: Vec3,
    um: Vec3,
    lokal: Iso,
    skala: [f32; 3],
    /// how it stood at the last frame (None: not drawn yet)
    war: Option<Transform>,
}

pub struct Teile {
    daten: Arc<Daten>,
    stuecke: Vec<Stueck>,
}

/// under the ground: what does not show
const TIEF: Vec3 = Vec3::new(0.0, -200.0, 0.0);
/// how many teeth the wheels have, how fast each turns against the escape wheel (its neighbour's pinion of 9 and 10 leaves)
const STEIGRAD: f64 = 40.0;
const UEBER: [f64; 4] = [1.0 / 58.0, -1.0 / 7.2, 1.0, -1.0 / 58.0];
/// so far a weight sinks (m/s), the rope's length above it when it is wound up (schloss_werk.jfs)
const SINKT: f64 = 0.000_08;
const SEIL: f64 = 1.01;

/// what is left of x (not negative) over whole times n
fn rest(x: f64, n: f64) -> f64 {
    x - anim::floor(x / n) * n
}

/// the town's time for the dials (minutes since midnight) at the game's tick
pub fn stadtzeit(zeit: Tageszeit, takt: f64) -> f64 {
    let ab = match zeit {
        Tageszeit::Morgen => 9.0 * 60.0 + 12.0,
        Tageszeit::Mittag => 12.0 * 60.0 + 20.0,
        Tageszeit::Abend => 18.0 * 60.0 + 40.0,
        Tageszeit::Daemmerung | Tageszeit::Nacht => 20.0 * 60.0 + 50.0,
    };
    rest(ab + takt * DT / 60.0, 1440.0)
}

fn name_lesen(n: &str) -> Option<(&str, Vec3, Vec3)> {
    let mut f = n.split('|');
    let name = f.next()?;
    let mut v = || {
        let mut z = f.next()?.split(',').map(|x| x.trim().parse::<f64>().ok());
        Some(Vec3::new(z.next()??, z.next()??, z.next()??))
    };
    Some((name, v()?, v()?))
}

impl Teile {
    /// the castle's moving pieces (None: the world has no castle)
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt) -> Result<Option<Teile>, String> {
        let Some(doc) = welt.modell("schloss_teile")? else { return Ok(None) };
        let daten = Arc::new(Daten::eingebaut()?);
        let e = |x: gpu::GpuError| format!("schloss_teile: {x}");
        let imp = render3d::gltf::upload_with(r, &doc, None, &mut |k, farbe| welt.bild("modelle/schloss_teile", k, farbe)).map_err(e)?;
        let mut stuecke = Vec::new();
        for (i, inst) in doc.instances(None).iter().zip(&imp.instances) {
            let voll = doc.nodes[i.node].name.as_str();
            let (name, ort, um) = name_lesen(voll).ok_or_else(|| format!("schloss_teile: „{voll}“ sagt nicht, worum es sich dreht"))?;
            let was = if let Some(k) = daten.tueren.iter().position(|t| t.teil == name) {
                Was::Tuer(k)
            } else if name.starts_with("zeiger_stunde") {
                Was::Stunde
            } else if name.starts_with("zeiger_minute") {
                Was::Minute
            } else if let Some(k) = name.strip_prefix("werk rad").and_then(|k| k.parse::<usize>().ok()).filter(|k| (1..=4).contains(k)) {
                Was::Rad(k - 1)
            } else {
                match name {
                    "werk pendel" => Was::Pendel,
                    "werk gewicht1" | "werk gewicht2" => Was::Gewicht,
                    "werk zugseil1" | "werk zugseil2" => Was::Seil,
                    "werk keil" => Was::Keil,
                    "schloss tuch" => Was::Tuch,
                    "schloss haufen" => Was::Haufen,
                    _ => return Err(format!("schloss_teile: was ist „{name}“?")),
                }
            };
            if let Was::Tuer(k) = was {
                if (daten.tueren[k].angel - ort).length() > 0.002 {
                    return Err(format!("schloss_teile: die Angel von „{name}“ liegt im Modell bei {ort:?}, in schloss_orte.jfs bei {:?}", daten.tueren[k].angel));
                }
            }
            let (lokal, skala) = crate::szene::zerlegen(&i.world);
            let id = s.add(Instance { mesh: inst.mesh, material: inst.material, transform: crate::szene::transform(&Iso::at(TIEF), skala) }).map_err(e)?;
            stuecke.push(Stueck { inst: id, was, ort, um, lokal, skala, war: None });
        }
        Ok(Some(Teile { daten, stuecke }))
    }

    /// the lamps in its rooms: small warm lights
    pub fn lampen(d: &Daten, farbe: [f32; 3], staerke: f32) -> Vec<Light> {
        d.lampen.iter().map(|l| Light::point(d.bezug.transform_point(l.ort).to_array(), farbe, staerke * l.stark as f32, Some(l.weit as f32))).collect()
    }

    pub fn setzen(&mut self, s: &mut Scene, st: &Stand, zeit: Tageszeit, takt: f64) -> gpu::Result<()> {
        if !st.da {
            return Ok(());
        }
        let grad = |g: f64| g.to_radians();
        // the dials (the hands stand at twelve in the model; seen from outside they turn right, against the axis that points out)
        let min = match st.gang {
            Some(_) => stadtzeit(zeit, takt),
            None => self.daten.steht[0] * 60.0 + self.daten.steht[1],
        };
        // the wheels: the escape wheel jumps on by a tooth with every swing, the others follow by their teeth
        let steig = st.gang.map_or(0.0, |g| {
            let halb = 2.0 * g / PENDEL_ZEIT;
            let ganz = halb as i64 as f64;
            let ruck = ((halb - ganz) / 0.12).min(1.0);
            grad(360.0 / STEIGRAD / 2.0) * (ganz + ruck * ruck * (3.0 - 2.0 * ruck))
        });
        let sinkt = st.gang.map_or(0.0, |g| (g * SINKT).min(12.0));
        for x in &mut self.stuecke {
            let um = |q: Quat| Iso::new(x.ort - q.rotate(x.ort), q);
            let dreh = |w: f64| um(Quat::from_axis_angle(x.um, w));
            let mut skala = x.skala;
            let i = match x.was {
                Was::Tuer(k) => drehung(&self.daten.tueren[k], st.auf.get(k).copied().unwrap_or(0.0)),
                Was::Stunde => dreh(-grad(min * 0.5)),
                Was::Minute => dreh(-grad(rest(min * 6.0, 360.0))),
                Was::Rad(k) => dreh(steig * UEBER[k]),
                Was::Pendel => dreh(st.pendel),
                Was::Gewicht => Iso::at(Vec3::new(0.0, -sinkt, 0.0)),
                // (it hangs from its upper end and is as much longer as the weight has sunk)
                Was::Seil => {
                    let l = 1.0 + sinkt / SEIL;
                    skala[1] *= l as f32;
                    Iso::at(Vec3::new(0.0, x.ort.y * (1.0 - l), 0.0))
                }
                Was::Keil if st.gang.is_some() => Iso::at(TIEF),
                Was::Tuch if !st.tuch => Iso::at(TIEF),
                Was::Haufen if st.tuch => Iso::at(TIEF),
                Was::Keil | Was::Tuch | Was::Haufen => Iso::IDENTITY,
            };
            let t = crate::szene::transform(&self.daten.bezug.mul(&i).mul(&x.lokal), skala);
            if x.war.as_ref() != Some(&t) {
                s.set_transform(x.inst, &t)?;
                x.war = Some(t);
            }
        }
        Ok(())
    }
}
