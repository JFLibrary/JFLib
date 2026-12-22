// gesten -- (wave 5) how the people of the town move: the clips of content/leute/bewegungen.jfs beside those of the figure
// (gang.jfs) on the skeleton of one kind of person, and the pose of a person from what it does
//
//   Gesten      the clips for one skeleton, each kind with its own walk and stand (Gangart), the soles
//   Geste       what a person does, for one picture: speed, metres walked, the time, what it stands for, a greeting
//   Gesten::pose   the pose and how high the figure's root goes (the lower foot on the ground; on a bench its hip over the seat)
//
// No state: the pose follows from the game's numbers alone (the way walked gives the phase of the stride, the clock the gestures),
// so a picture between two ticks is the mix of both and a person that comes into sight needs no past.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use anim::{blend, Clip, Interp, Pose, Skeleton, Track, Transform, Wrap};
use physics::{Quat, Vec3};

use crate::daten::Daten;
use game::nlerp;

use crate::gang::{euler, GangDaten};
use crate::passanten::{Art, Haltung};

/// the data file as built in
pub const BEWEGUNGEN_JFS: &str = include_str!("../../content/leute/bewegungen.jfs");

const CLIPS: [&str; 11] = ["gehen_frau", "gehen_alt", "stehen_alt", "reden", "hoeren", "schauen", "warten", "sitzen", "gruss", "fegen", "stehen"];
const STEHEN: usize = 10;
const GEHEN: usize = 11;
const LAUFEN: usize = 12;

/// the clips on one skeleton
#[derive(Clone, Debug)]
pub struct Gesten {
    clips: Vec<Clip>,
    /// the walk and the stand of this kind of person
    gehen: usize,
    stehen: usize,
    /// metres of a round of its walk
    schritt: f64,
    /// sole points: the bone, the point from its head
    sohle: Vec<(usize, Vec3)>,
    becken: usize,
    kopf: usize,
    /// the hip over the ground at rest
    huefte: f64,
    /// thighs, shins, feet; the right upper arm and forearm
    bein: [[usize; 2]; 3],
    arm: [usize; 2],
    /// the fingers, loosely bent
    hand: Vec<(usize, Quat)>,
}

/// what a person does, for one picture
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geste {
    pub tempo: f64,
    pub weg: f64,
    /// seconds (its own: people do not breathe together)
    pub zeit: f64,
    pub haltung: Option<Haltung>,
    /// 0 it just stands .. 1 wholly in that posture
    pub halt: f64,
    /// 0 it listens .. 1 it speaks
    pub redet: f64,
    /// 0 stands .. 1 sits; (wave 5, part 2) up to 2: in a car, the seat 27 cm over the floor, the knees up
    pub sitzt: f64,
    /// seconds since a greeting began (None: none)
    pub gruss: Option<f64>,
    /// (wave 5, part 2) the right arm up, for a car to stop: 0 .. 1
    pub winkt: f64,
    /// the head turned by this much more (radians, to the left)
    pub blick: f64,
}

/// a skeleton's clip from key poses (gang.rs: Gang::neu does the same for its three)
fn clip(name: &str, dauer: f64, keys: &[(f64, Vec<(String, [f64; 3])>)], sk: &Skeleton) -> Result<Clip, String> {
    let mut tracks = Vec::new();
    for (b, bone) in sk.bones().iter().enumerate() {
        if !keys.iter().any(|k| k.1.iter().any(|(n, _)| *n == bone.name)) {
            continue;
        }
        let mut q: Vec<(f64, Quat)> = keys.iter().map(|k| (k.0, k.1.iter().find(|(n, _)| *n == bone.name).map_or(Quat::IDENTITY, |(_, e)| euler(*e)))).collect();
        q.push((dauer, q[0].1));
        for i in 1..q.len() {
            if q[i].1.dot(q[i - 1].1) < 0.0 {
                let a = q[i].1;
                q[i].1 = Quat::new(-a.x, -a.y, -a.z, -a.w);
            }
        }
        tracks.push(Track::rotation(b, Interp::Linear, &q).map_err(|e| format!("{name}: {e}"))?);
    }
    Clip::new(name, dauer, tracks).map_err(|e| format!("{name}: {e}"))
}

impl Gesten {
    /// the clips for a kind of person on its skeleton (of content/leute/mensch.jfs: no bone is turned at rest)
    pub fn neu(sk: &Skeleton, art: Art) -> Result<Gesten, String> {
        let d = Daten::lesen(BEWEGUNGEN_JFS).map_err(|e| format!("bewegungen.jfs: {e}"))?;
        let alle = d.get("clips").and_then(|v| v.felder()).ok_or("bewegungen.jfs: clips fehlt")?;
        let gd = GangDaten::eingebaut()?;
        let mut clips = Vec::new();
        let mut schritte = [0.0; 3];
        for (i, name) in CLIPS[..10].iter().enumerate() {
            let c = alle.iter().find(|(k, _)| k == name).map(|(_, v)| v).ok_or_else(|| format!("bewegungen.jfs: der Clip {name} fehlt"))?;
            let dauer = c.get("dauer").and_then(|v| v.zahl()).ok_or_else(|| format!("bewegungen.jfs: {name}.dauer fehlt"))?;
            let mut keys = Vec::new();
            for k in c.get("keys").and_then(|v| v.liste()).ok_or_else(|| format!("bewegungen.jfs: {name}.keys fehlt"))? {
                let t = k.get("t").and_then(|v| v.zahl()).ok_or_else(|| format!("bewegungen.jfs: {name}: ein Schlüssel ohne t"))?;
                let mut pose = Vec::new();
                for (b, v) in k.get("pose").and_then(|v| v.felder()).ok_or_else(|| format!("bewegungen.jfs: {name}: ein Schlüssel ohne pose"))? {
                    if sk.find(b).is_none() {
                        return Err(format!("bewegungen.jfs: {name}: den Knochen {b} gibt es nicht"));
                    }
                    pose.push((b.clone(), v.zahlen::<3>().ok_or_else(|| format!("bewegungen.jfs: {name}: {b} ist kein [x, y, z]"))?));
                }
                keys.push((t, pose));
            }
            if keys.is_empty() || keys[0].0 != 0.0 || !keys.windows(2).all(|w| w[0].0 < w[1].0) || keys[keys.len() - 1].0 >= dauer {
                return Err(format!("bewegungen.jfs: {name}: die Zeiten der Schlüssel"));
            }
            if i < 2 {
                schritte[i] = c.get("schritt").and_then(|v| v.zahl()).ok_or_else(|| format!("bewegungen.jfs: {name}.schritt fehlt"))?;
            }
            clips.push(clip(name, dauer, &keys, sk)?);
        }
        for a in &gd.ablaeufe {
            let keys: Vec<(f64, Vec<(String, [f64; 3])>)> = a.keys.iter().map(|k| (k.t, k.knochen.clone())).collect();
            clips.push(clip(&a.name, a.dauer, &keys, sk)?);
        }
        schritte[2] = gd.ablaeufe[1].schritt.unwrap_or(1.45);
        let mut m: Vec<Transform> = Vec::new();
        sk.model(&sk.rest_pose(), &mut m);
        let kopf_von = |n: &str| sk.find(n).map(|i| (i, m[i].pos)).ok_or_else(|| format!("das Skelett hat keinen Knochen {n}"));
        let (_, h) = kopf_von("thigh_l")?;
        let (_, f) = kopf_von("foot_l")?;
        // (the figure of the style sample: the hip at 0.94 m, the ankle at 0.085)
        let (bein, fuss) = (h.y / 0.94, f.y / 0.085);
        let (gehen, stehen, schritt) = match art {
            Art::Alter | Art::Alte => (1, 2, schritte[1]),
            Art::Dame | Art::Magd | Art::Maedchen => (0, STEHEN, schritte[0]),
            _ => (GEHEN, STEHEN, schritte[2]),
        };
        let mut sohle = Vec::new();
        for (b, p) in &gd.sohle {
            let i = sk.find(b).ok_or_else(|| format!("das Skelett hat keinen Knochen {b}"))?;
            // (the point from the ankle in the style sample's measures, then this foot's)
            let links = b.ends_with("_l");
            let knoechel = Vec3::new(if links { 0.105 } else { -0.105 }, 0.085, -0.025);
            let hier = kopf_von(if links { "foot_l" } else { "foot_r" })?.1 + (*p - knoechel) * fuss;
            sohle.push((i, hier - m[i].pos));
        }
        let mut hand = Vec::new();
        for (b, v) in d.get("hand").and_then(|v| v.felder()).ok_or("bewegungen.jfs: hand fehlt")? {
            let i = sk.find(b).ok_or_else(|| format!("das Skelett hat keinen Knochen {b}"))?;
            hand.push((i, euler(v.zahlen::<3>().ok_or_else(|| format!("bewegungen.jfs: hand.{b} ist kein [x, y, z]"))?)));
        }
        Ok(Gesten { clips, hand, gehen, stehen, schritt: schritt * bein, sohle, becken: kopf_von("pelvis")?.0, kopf: kopf_von("head")?.0, huefte: h.y, bein: [[kopf_von("thigh_l")?.0, kopf_von("thigh_r")?.0], [kopf_von("calf_l")?.0, kopf_von("calf_r")?.0], [kopf_von("foot_l")?.0, kopf_von("foot_r")?.0]], arm: [kopf_von("upperarm_r")?.0, kopf_von("forearm_r")?.0] })
    }

    /// the pose of a person into `out` (`tmp`: room for two) and its bones in the figure's frame into `model` -> how much higher
    /// than the ground (or, sitting, than the seat's own ground) its root stands
    pub fn pose(&self, g: &Geste, sk: &Skeleton, out: &mut Pose, tmp: &mut [Pose; 2], model: &mut Vec<Transform>) -> f64 {
        let t = g.zeit;
        // how it stands
        let steht = match g.haltung {
            Some(Haltung::Redet) => 4,
            Some(Haltung::Schaut) => 5,
            Some(Haltung::Wartet) => 6,
            Some(Haltung::Fegt) => 9,
            _ => self.stehen,
        };
        self.clips[self.stehen].sample(sk, t, Wrap::Loop, out);
        let mut mische = |c: usize, t: f64, w: f64, out: &mut Pose| {
            if w > 0.001 {
                self.clips[c].sample(sk, t, Wrap::Loop, &mut tmp[0]);
                blend::blend_into(out, &tmp[0], w.min(1.0));
            }
        };
        if steht != self.stehen {
            mische(steht, t, g.halt, out);
        }
        if steht == 4 {
            mische(3, t, g.redet * g.halt, out);
        }
        // the old keep their back bent whatever they do
        if self.stehen == 2 && steht != 2 && steht != 9 {
            mische(2, t, 0.5, out);
        }
        if let Some(s) = g.gruss {
            let w = (s / 0.25).min((2.5 - s) / 0.3).clamp(0.0, 1.0);
            mische(8, s.clamp(0.0, 2.49), w, out);
        }
        // how it walks: the way walked gives the phase
        let w = (g.tempo / 0.45).min(1.0);
        let w = w * w * (3.0 - 2.0 * w);
        let phase = g.weg / self.schritt;
        let phase = phase - anim::floor(phase);
        mische(self.gehen, phase * self.clips[self.gehen].duration(), w, out);
        let r = ((g.tempo - 1.9) / 1.5).clamp(0.0, 1.0);
        mische(LAUFEN, phase * self.clips[LAUFEN].duration(), r, out);
        mische(7, t, g.sitzt, out);
        // (low in a car: the thighs up, the shins forward, the soles flat on its floor)
        if g.sitzt > 1.0 {
            let k = (g.sitzt - 1.0).min(1.0) * (core::f64::consts::PI / 180.0);
            for (b, q) in self.bein.iter().zip([-31.0, 9.0, 22.0]) {
                for &b in b {
                    out.local[b].rot = Quat::from_axis_angle(Vec3::X, q * k).mul(out.local[b].rot);
                }
            }
        }
        // (hailing: the arm straight up beside the head, the hand to and fro)
        if g.winkt > 0.001 {
            let w = g.winkt.min(1.0);
            let hin = physics::math::sincos(t * 5.0).0 * 9.0;
            for (b, e) in self.arm.iter().zip([[-20.0, 0.0, 128.0 + 0.4 * hin], [-14.0, 0.0, 14.0 + hin]]) {
                out.local[*b].rot = nlerp(out.local[*b].rot, euler(e), w);
            }
        }
        for (b, q) in &self.hand {
            out.local[*b].rot = *q;
        }
        if g.blick != 0.0 {
            let q = out.local[self.kopf].rot;
            out.local[self.kopf].rot = Quat::from_axis_angle(Vec3::Y, g.blick).mul(q);
        }
        sk.model(out, model);
        let tief = self.sohle.iter().fold(f64::INFINITY, |a, &(b, p)| a.min(model[b].transform_point(p).y));
        // (sitting: the hip 7 cm over the seat, the seat 45 cm over the ground)
        let sitz = 0.52 - self.huefte - (model[self.becken].pos.y - self.rest_becken(sk));
        -tief + (sitz + tief) * g.sitzt.min(1.0)
    }

    fn rest_becken(&self, sk: &Skeleton) -> f64 {
        let mut y = 0.0;
        let mut b = Some(self.becken);
        while let Some(i) = b {
            y += sk.bones()[i].rest.pos.y;
            b = sk.parent(i);
        }
        y
    }
}
