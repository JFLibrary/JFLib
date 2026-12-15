// gang -- how the figure moves its limbs: the key poses of standing, walking and running (apps/game2/content/spiel/gang.jfs,
// checked there by modeltool's motion check) as clips of lib/anim, blended by the figure's speed, and the feet on the
// ground
//
//   Gang         the clips of the file for one skeleton (bones by name; a bone the skeleton lacks is left out), the
//                speeds at which each plays alone, the stride of walking and running, the sole points
//   Gangwerk     one figure's playback: the phase of the stride (walking and running share it, so blending keeps the feet
//                in step), the time of standing; step(speed, dt) and pose(&mut Pose) -> the height that puts the lower
//                foot on the ground
//
// A pose of the file is model.pose's: per bone Euler degrees x, then y, then z about the figure's axes, relative to the
// parent (no bone is turned at rest, so a bone's local rotation is the rotation itself): euler() is modeltool's
// (src/skinning.rs).  Clips loop: the first key again at the clip's end.  The phase advances by speed / stride, so the
// feet move with the ground.  All of it is presentation (the game state does not read a pose), but deterministic like the
// rest: the same bits on every target.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use anim::{Clip, Interp, Pose, Skeleton, Track, Transform, Wrap};
use physics::{Quat, Vec3};

use crate::daten::Daten;

/// the data file as built in
pub const GANG_JFS: &str = include_str!("../../content/spiel/gang.jfs");

/// the clips in the order the blend uses them
pub const CLIPS: [&str; 3] = ["stehen", "gehen", "laufen"];

/// a rotation of x, then y, then z degrees (modeltool's src/skinning.rs euler())
pub fn euler(d: [f64; 3]) -> Quat {
    let r = |deg: f64| deg * (core::f64::consts::PI / 180.0);
    let qx = Quat::from_axis_angle(Vec3::X, r(d[0]));
    let qy = Quat::from_axis_angle(Vec3::Y, r(d[1]));
    let qz = Quat::from_axis_angle(Vec3::Z, r(d[2]));
    qz.mul(qy.mul(qx))
}

/// a key pose of the file: time and per bone the Euler degrees
#[derive(Clone, Debug, PartialEq)]
pub struct Schluessel {
    pub t: f64,
    pub knochen: Vec<(String, [f64; 3])>,
}

/// a clip of the file
#[derive(Clone, Debug, PartialEq)]
pub struct Ablauf {
    pub name: String,
    pub dauer: f64,
    pub keys: Vec<Schluessel>,
    /// metres per round (walking, running); None: computed from the poses
    pub schritt: Option<f64>,
}

/// the file
#[derive(Clone, Debug, PartialEq)]
pub struct GangDaten {
    pub ablaeufe: Vec<Ablauf>,
    /// the speed at which each of CLIPS plays alone
    pub tempo: [f64; 3],
    /// (2026-12-15) the pose in the air (clips.sprung, its one key)
    pub sprung: Option<Schluessel>,
    /// the sole points at rest: (bone, point in the figure's frame)
    pub sohle: Vec<(String, Vec3)>,
}

impl GangDaten {
    pub fn eingebaut() -> Result<GangDaten, String> {
        GangDaten::lesen(GANG_JFS)
    }

    pub fn lesen(src: &str) -> Result<GangDaten, String> {
        let d = Daten::lesen(src).map_err(|e| format!("gang.jfs: {e}"))?;
        let clips = d.get("clips").and_then(|v| v.felder()).ok_or("gang.jfs: clips fehlt")?;
        // a clip's keys
        let schluessel = |c: &crate::daten::Wert, name: &str, dauer: f64| -> Result<Vec<Schluessel>, String> {
            let mut keys = Vec::new();
            for k in c.get("keys").and_then(|v| v.liste()).ok_or_else(|| format!("gang.jfs: {name}.keys fehlt"))? {
                let t = k.get("t").and_then(|v| v.zahl()).ok_or_else(|| format!("gang.jfs: {name}: ein Schlüssel ohne t"))?;
                if !(t >= 0.0 && t < dauer) || keys.last().is_some_and(|l: &Schluessel| l.t >= t) {
                    return Err(format!("gang.jfs: {name}: der Schlüssel bei {t} liegt nicht nach dem vorigen und vor {dauer}"));
                }
                let mut knochen = Vec::new();
                for (b, v) in k.get("pose").and_then(|v| v.felder()).ok_or_else(|| format!("gang.jfs: {name}: ein Schlüssel ohne pose"))? {
                    let e = v.zahlen::<3>().ok_or_else(|| format!("gang.jfs: {name}: {b} ist kein [x, y, z]"))?;
                    knochen.push((b.clone(), e));
                }
                keys.push(Schluessel { t, knochen });
            }
            Ok(keys)
        };
        let sprung = match clips.iter().find(|(k, _)| k == "sprung") {
            Some((_, c)) => schluessel(c, "sprung", 1.0)?.into_iter().next(),
            None => None,
        };
        let mut ablaeufe = Vec::new();
        for name in CLIPS {
            let c = clips.iter().find(|(k, _)| k == name).map(|(_, v)| v).ok_or_else(|| format!("gang.jfs: der Clip {name} fehlt"))?;
            let dauer = c.get("dauer").and_then(|v| v.zahl()).ok_or_else(|| format!("gang.jfs: {name}.dauer fehlt"))?;
            if !(dauer > 0.0) {
                return Err(format!("gang.jfs: {name}: dauer {dauer}"));
            }
            let keys = schluessel(c, name, dauer)?;
            if keys.is_empty() || keys[0].t != 0.0 {
                return Err(format!("gang.jfs: {name}: der erste Schlüssel liegt bei 0"));
            }
            let schritt = c.get("schritt").and_then(|v| v.zahl());
            ablaeufe.push(Ablauf { name: String::from(name), dauer, keys, schritt });
        }
        let tm = d.get("tempo").ok_or("gang.jfs: tempo fehlt")?;
        let mut tempo = [0.0; 3];
        for (i, name) in CLIPS.iter().enumerate() {
            tempo[i] = tm.get(name).and_then(|v| v.zahl()).ok_or_else(|| format!("gang.jfs: tempo.{name} fehlt"))?;
        }
        if !(tempo[0] < tempo[1] && tempo[1] < tempo[2]) {
            return Err(String::from("gang.jfs: tempo steigt nicht von stehen über gehen zu laufen"));
        }
        let mut sohle = Vec::new();
        for (k, v) in d.get("sohle").and_then(|v| v.felder()).ok_or("gang.jfs: sohle fehlt")? {
            let p = v.zahlen::<3>().ok_or_else(|| format!("gang.jfs: sohle.{k} ist kein [x, y, z]"))?;
            let seite = if k.ends_with("_l") { "_l" } else { "_r" };
            let bone = if k.starts_with("spitze") { format!("toe{seite}") } else { format!("foot{seite}") };
            sohle.push((bone, Vec3::new(p[0], p[1], p[2])));
        }
        Ok(GangDaten { ablaeufe, tempo, sprung, sohle })
    }
}

/// the clips for one skeleton
#[derive(Clone, Debug)]
pub struct Gang {
    pub clips: Vec<Clip>,
    pub tempo: [f64; 3],
    /// metres per round of walking and running
    pub schritt: [f64; 2],
    /// (2026-12-15) the turns of the bones in the air (the others as at rest)
    sprung: Vec<(usize, Quat)>,
    /// sole points: bone, point in the bone's frame at rest (the point minus the bone's head)
    sohle: Vec<(usize, Vec3)>,
    /// bones of the file the skeleton lacks
    pub fehlt: Vec<String>,
}

/// the heads of a skeleton's bones at rest (model space)
fn koepfe(sk: &Skeleton) -> Vec<Vec3> {
    let mut m = Vec::new();
    sk.model(&sk.rest_pose(), &mut m);
    m.iter().map(|t| t.pos).collect()
}

impl Gang {
    /// the file's clips for a skeleton whose bones are not turned at rest (modeltool's figures)
    pub fn neu(d: &GangDaten, sk: &Skeleton) -> Result<Gang, String> {
        let mut clips = Vec::new();
        let mut fehlt: Vec<String> = Vec::new();
        for a in &d.ablaeufe {
            // the bones any key of the clip names, in the skeleton's order
            let mut bones: Vec<usize> = Vec::new();
            for k in &a.keys {
                for (b, _) in &k.knochen {
                    match sk.find(b) {
                        Some(i) if !bones.contains(&i) => bones.push(i),
                        Some(_) => {}
                        None => {
                            if !fehlt.contains(b) {
                                fehlt.push(b.clone());
                            }
                        }
                    }
                }
            }
            bones.sort_unstable();
            let mut tracks = Vec::new();
            for &b in &bones {
                let name = &sk.bones()[b].name;
                let mut keys: Vec<(f64, Quat)> = a.keys.iter().map(|k| (k.t, k.knochen.iter().find(|(n, _)| n == name).map_or(Quat::IDENTITY, |(_, e)| euler(*e)))).collect();
                keys.push((a.dauer, keys[0].1));
                // the shorter way between keys: a key's sign follows the one before it
                for i in 1..keys.len() {
                    if keys[i].1.dot(keys[i - 1].1) < 0.0 {
                        let q = keys[i].1;
                        keys[i].1 = Quat::new(-q.x, -q.y, -q.z, -q.w);
                    }
                }
                tracks.push(Track::rotation(b, Interp::Linear, &keys).map_err(|e| format!("gang: {}: {e}", a.name))?);
            }
            clips.push(Clip::new(&a.name, a.dauer, tracks).map_err(|e| format!("gang: {e}"))?);
        }
        let heads = koepfe(sk);
        let mut sohle = Vec::new();
        for (b, p) in &d.sohle {
            if let Some(i) = sk.find(b) {
                sohle.push((i, *p - heads[i]));
            }
        }
        let sprung = d.sprung.iter().flat_map(|k| &k.knochen).filter_map(|(b, e)| sk.find(b).map(|i| (i, euler(*e)))).collect();
        let mut g = Gang { clips, tempo: d.tempo, schritt: [1.0, 1.0], sprung, sohle, fehlt };
        for k in 0..2 {
            g.schritt[k] = match d.ablaeufe[k + 1].schritt {
                Some(s) => s,
                None => 2.0 * g.schrittlaenge(sk, k + 1),
            };
        }
        Ok(g)
    }

    /// the distance along z between the soles' front and back points at a clip's first key (feet apart): one step
    pub fn schrittlaenge(&self, sk: &Skeleton, clip: usize) -> f64 {
        let mut pose = sk.rest_pose();
        self.clips[clip].sample(sk, 0.0, Wrap::Loop, &mut pose);
        let pts = self.sohlen(sk, &pose);
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &pts {
            lo = lo.min(p.z);
            hi = hi.max(p.z);
        }
        if hi > lo { hi - lo } else { 0.0 }
    }

    /// the sole points of a pose in model space
    pub fn sohlen(&self, sk: &Skeleton, pose: &Pose) -> Vec<Vec3> {
        let mut m: Vec<Transform> = Vec::new();
        sk.model(pose, &mut m);
        self.sohle.iter().filter_map(|&(b, p)| m.get(b).map(|t| t.transform_point(p))).collect()
    }

    /// the lowest sole point of a pose (model space, y)
    pub fn tiefste(&self, sk: &Skeleton, pose: &Pose) -> f64 {
        self.sohlen(sk, pose).iter().fold(f64::INFINITY, |a, p| a.min(p.y))
    }
}

/// one figure's playback
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gangwerk {
    /// the phase of the stride, 0 to 1 (walking and running share it)
    pub phase: f64,
    /// the time of standing (s)
    pub zeit: f64,
    /// the speed it plays at (m/s), eased towards the figure's
    pub tempo: f64,
    /// (2026-12-15) 0 on the ground .. 1 in the air
    pub luft: f64,
}

impl Default for Gangwerk {
    fn default() -> Self {
        Gangwerk { phase: 0.0, zeit: 0.0, tempo: 0.0, luft: 0.0 }
    }
}

impl Gangwerk {
    /// a tick of dt seconds at the figure's horizontal speed
    pub fn step(&mut self, g: &Gang, speed: f64, dt: f64) {
        // (eased, so a stop or a start blends over about a fifth of a second)
        let k = (dt * 10.0).min(1.0);
        self.tempo += (speed - self.tempo) * k;
        let (w, r) = (g.tempo[1], g.tempo[2]);
        let s = if self.tempo <= w { g.schritt[0] } else if self.tempo >= r { g.schritt[1] } else { g.schritt[0] + (g.schritt[1] - g.schritt[0]) * (self.tempo - w) / (r - w) };
        self.phase += self.tempo * dt / s.max(0.1);
        self.phase -= anim::floor(self.phase);
        self.zeit += dt;
        if self.zeit >= g.clips[0].duration() {
            self.zeit -= g.clips[0].duration();
        }
    }

    /// (2026-12-15) in the air or not: into the jump's pose in a tenth of a second, out of it a little faster
    pub fn fliegt(&mut self, oben: bool, dt: f64) {
        self.luft = if oben { (self.luft + dt * 9.0).min(1.0) } else { (self.luft - dt * 12.0).max(0.0) };
    }

    /// the weights of standing, walking and running at the playback speed
    pub fn gewichte(&self, g: &Gang) -> [f64; 3] {
        let v = self.tempo.max(0.0);
        let [s, w, r] = g.tempo;
        if v <= s {
            [1.0, 0.0, 0.0]
        } else if v < w {
            let u = (v - s) / (w - s);
            [1.0 - u, u, 0.0]
        } else if v < r {
            let u = (v - w) / (r - w);
            [0.0, 1.0 - u, u]
        } else {
            [0.0, 0.0, 1.0]
        }
    }

    /// the pose now into `out` (`tmp`: two poses to blend in) -> the height of the root that puts the lower foot on the
    /// ground (add it to the figure's place)
    pub fn pose(&self, g: &Gang, sk: &Skeleton, out: &mut Pose, tmp: &mut [Pose; 2]) -> f64 {
        let w = self.gewichte(g);
        let mut first = true;
        let mut acc = 0.0;
        for (i, &wi) in w.iter().enumerate() {
            if wi <= 0.0 {
                continue;
            }
            let t = if i == 0 { self.zeit } else { self.phase * g.clips[i].duration() };
            if first {
                g.clips[i].sample(sk, t, Wrap::Loop, out);
                first = false;
                acc = wi;
            } else {
                g.clips[i].sample(sk, t, Wrap::Loop, &mut tmp[0]);
                // out holds the blend of the weights so far (acc): out = lerp(out, this, wi / (acc + wi))
                let f = wi / (acc + wi);
                tmp[1].copy_from(out);
                anim::blend::blend(&tmp[1], &tmp[0], f, out);
                acc += wi;
            }
        }
        if self.luft > 0.0 && !g.sprung.is_empty() {
            let boden = -g.tiefste(sk, out);
            tmp[0].copy_from(&sk.rest_pose());
            for &(b, q) in &g.sprung {
                tmp[0].local[b].rot = q;
            }
            tmp[1].copy_from(out);
            anim::blend::blend(&tmp[1], &tmp[0], self.luft, out);
            // (in the air nothing carries: the feet are drawn up under the body, which stays at its height)
            return boden * (1.0 - self.luft);
        }
        -g.tiefste(sk, out)
    }
}
