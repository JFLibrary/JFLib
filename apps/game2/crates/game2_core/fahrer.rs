// fahrer -- the figure at the wheel of the car (S18, before wave 5): the seated poses of apps/game2/content/spiel/fahrer.jfs,
// one per position of the steering wheel (computed from the car's measures and checked against it by fit and motion in
// fahrer_probe.jfs), as one lib/anim clip whose time is the wheel's turn, so the hands follow the rim between two keys
//
//   FahrerDaten   the file: where the figure's root goes in the car's model frame (front +z, the origin on the ground
//                 between the axles), the wheel's centre and axis there, and per key the wheel's turn (degrees about the
//                 axis, positive anticlockwise as the driver sees it: to the left) and the pose (Euler degrees per bone
//                 relative to its parent, as gang.jfs)
//   Fahrer        the clip for one skeleton: pose(sk, turn, out) samples it at a turn (clamped to the keys' range)
//
// Presentation only (the game state does not read a pose), but deterministic like the rest: the same bits everywhere.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use anim::{Clip, Interp, Pose, Skeleton, Track, Wrap};
use physics::{Quat, Vec3};

use crate::daten::Daten;
use crate::gang::euler;

/// the data file as built in
pub const FAHRER_JFS: &str = include_str!("../../content/spiel/fahrer.jfs");

/// a key of the file: the wheel's turn and the pose
#[derive(Clone, Debug, PartialEq)]
pub struct Stellung {
    /// degrees about the wheel's axis, positive to the left
    pub lenkung: f64,
    pub knochen: Vec<(String, [f64; 3])>,
}

/// the file
#[derive(Clone, Debug, PartialEq)]
pub struct FahrerDaten {
    /// the figure's root in the car's model frame
    pub wurzel: Vec3,
    /// the steering wheel's centre and its axis towards the driver (unit), in the car's model frame
    pub lenkrad_mitte: Vec3,
    pub lenkrad_achse: Vec3,
    /// by rising turn
    pub stellungen: Vec<Stellung>,
}

fn vec3(d: &crate::daten::Wert, was: &str) -> Result<Vec3, String> {
    let v = d.zahlen::<3>().ok_or_else(|| format!("fahrer.jfs: {was} ist kein [x, y, z]"))?;
    Ok(Vec3::new(v[0], v[1], v[2]))
}

impl FahrerDaten {
    pub fn eingebaut() -> Result<FahrerDaten, String> {
        FahrerDaten::lesen(FAHRER_JFS)
    }

    pub fn lesen(src: &str) -> Result<FahrerDaten, String> {
        let d = Daten::lesen(src).map_err(|e| format!("fahrer.jfs: {e}"))?;
        let sitz = d.get("sitz").ok_or("fahrer.jfs: sitz fehlt")?;
        let wurzel = vec3(sitz.get("wurzel").ok_or("fahrer.jfs: sitz.wurzel fehlt")?, "sitz.wurzel")?;
        let rad = sitz.get("lenkrad").ok_or("fahrer.jfs: sitz.lenkrad fehlt")?;
        let lenkrad_mitte = vec3(rad.get("mitte").ok_or("fahrer.jfs: lenkrad.mitte fehlt")?, "lenkrad.mitte")?;
        let achse = vec3(rad.get("achse").ok_or("fahrer.jfs: lenkrad.achse fehlt")?, "lenkrad.achse")?;
        let l = achse.length();
        if !(l > 0.5 && l < 1.5) {
            return Err(format!("fahrer.jfs: lenkrad.achse hat die Länge {l}"));
        }
        let lenkrad_achse = achse * (1.0 / l);
        let mut stellungen: Vec<Stellung> = Vec::new();
        for k in sitz.get("keys").and_then(|v| v.liste()).ok_or("fahrer.jfs: sitz.keys fehlt")? {
            let lenkung = k.get("lenkung").and_then(|v| v.zahl()).ok_or("fahrer.jfs: eine Stellung ohne lenkung")?;
            if stellungen.last().is_some_and(|s| s.lenkung >= lenkung) || !lenkung.is_finite() {
                return Err(format!("fahrer.jfs: die Stellung {lenkung} liegt nicht nach der vorigen"));
            }
            let mut knochen = Vec::new();
            for (b, v) in k.get("pose").and_then(|v| v.felder()).ok_or_else(|| format!("fahrer.jfs: die Stellung {lenkung} ohne pose"))? {
                let e = v.zahlen::<3>().ok_or_else(|| format!("fahrer.jfs: {lenkung}: {b} ist kein [x, y, z]"))?;
                knochen.push((b.clone(), e));
            }
            stellungen.push(Stellung { lenkung, knochen });
        }
        if stellungen.len() < 2 {
            return Err(String::from("fahrer.jfs: weniger als zwei Stellungen"));
        }
        Ok(FahrerDaten { wurzel, lenkrad_mitte, lenkrad_achse, stellungen })
    }

    /// the wheel's turn of the first and the last key (degrees)
    pub fn bereich(&self) -> (f64, f64) {
        (self.stellungen[0].lenkung, self.stellungen[self.stellungen.len() - 1].lenkung)
    }

    /// the turn of the steering wheel about its centre (the car's model frame) at `grad` degrees
    pub fn lenkrad_drehung(&self, grad: f64) -> Quat {
        Quat::from_axis_angle(self.lenkrad_achse, grad * (core::f64::consts::PI / 180.0))
    }
}

/// the seated poses as one clip for a skeleton
#[derive(Clone, Debug)]
pub struct Fahrer {
    pub clip: Clip,
    /// the first key's turn: clip time = turn - this
    pub von: f64,
    /// bones of the file the skeleton lacks
    pub fehlt: Vec<String>,
}

impl Fahrer {
    /// the file's keys for a skeleton whose bones are not turned at rest (modeltool's figures); the clip's time is the
    /// wheel's turn from the first key, its keys slerped bone by bone (the shorter way, as gang.rs)
    pub fn neu(d: &FahrerDaten, sk: &Skeleton) -> Result<Fahrer, String> {
        let (von, bis) = d.bereich();
        let mut bones: Vec<usize> = Vec::new();
        let mut fehlt: Vec<String> = Vec::new();
        for st in &d.stellungen {
            for (b, _) in &st.knochen {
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
            let mut keys: Vec<(f64, Quat)> = d.stellungen.iter().map(|st| (st.lenkung - von, st.knochen.iter().find(|(n, _)| n == name).map_or(Quat::IDENTITY, |(_, e)| euler(*e)))).collect();
            for i in 1..keys.len() {
                if keys[i].1.dot(keys[i - 1].1) < 0.0 {
                    let q = keys[i].1;
                    keys[i].1 = Quat::new(-q.x, -q.y, -q.z, -q.w);
                }
            }
            tracks.push(Track::rotation(b, Interp::Linear, &keys).map_err(|e| format!("fahrer: {e}"))?);
        }
        let clip = Clip::new("fahren", bis - von, tracks).map_err(|e| format!("fahrer: {e}"))?;
        Ok(Fahrer { clip, von, fehlt })
    }

    /// the pose at the wheel's turn `grad` (held at the first and the last key)
    pub fn pose(&self, sk: &Skeleton, grad: f64, out: &mut Pose) {
        self.clip.sample(sk, grad - self.von, Wrap::Clamp, out);
    }
}
