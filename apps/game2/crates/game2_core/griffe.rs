// griffe -- (wave 5, part 2) what the player's figure holds in its hands: the poses of apps/game2/content/fahrzeuge/griffe.jfs (computed
// from the goods' and the tram's measures and checked against them by fit and motion in griffe_probe.jfs), laid over any other pose of
// the figure: only the arms and fingers it names
//
//   GriffeDaten   the file: per hold its name, where the thing stands in the figure's frame (front +z, the origin between its feet; None:
//                 a lever of the tram) and its keys: a value (a lever's turn in degrees) and the pose there
//   Griffe        the holds for one skeleton: legen(name, value, ...) puts the arms where they belong
//
// Presentation only, as fahrer.rs, and deterministic like it.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use anim::{Pose, Skeleton};
use physics::{Iso, Quat, Vec3};

use crate::daten::Daten;
use crate::fahrer::{Fahrer, FahrerDaten, Stellung};

pub const GRIFFE_JFS: &str = include_str!("../../content/fahrzeuge/griffe.jfs");

/// the levers of the tram (hebel.jfs): how far the controller's crank turns per notch, the brake's from loose to fast (degrees)
pub const STUFE: f64 = 20.0;
pub const FEST: f64 = 100.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Haltung {
    pub name: String,
    pub ding: Option<Iso>,
    pub keys: Vec<Stellung>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GriffeDaten {
    pub haltungen: Vec<Haltung>,
}

impl GriffeDaten {
    pub fn eingebaut() -> Result<GriffeDaten, String> {
        GriffeDaten::lesen(GRIFFE_JFS)
    }

    pub fn lesen(src: &str) -> Result<GriffeDaten, String> {
        let d = Daten::lesen(src).map_err(|e| format!("griffe.jfs: {e}"))?;
        let mut haltungen = Vec::new();
        for (name, h) in d.get("haltungen").and_then(|v| v.felder()).ok_or("griffe.jfs: haltungen fehlt")? {
            let ding = match h.get("ort").and_then(|v| v.zahlen::<3>()) {
                Some(o) => {
                    let g = h.get("gier").and_then(|v| v.zahl()).ok_or_else(|| format!("griffe.jfs: {name} ohne gier"))?;
                    Some(Iso::new(Vec3::new(o[0], o[1], o[2]), Quat::from_axis_angle(Vec3::Y, g * (core::f64::consts::PI / 180.0))))
                }
                None => None,
            };
            let mut keys: Vec<Stellung> = Vec::new();
            for k in h.get("keys").and_then(|v| v.liste()).ok_or_else(|| format!("griffe.jfs: {name} ohne keys"))? {
                let wert = k.get("wert").and_then(|v| v.zahl()).ok_or_else(|| format!("griffe.jfs: {name}: eine Stellung ohne wert"))?;
                if keys.last().is_some_and(|x| x.lenkung >= wert) {
                    return Err(format!("griffe.jfs: {name}: {wert} liegt nicht nach der vorigen Stellung"));
                }
                let mut knochen = Vec::new();
                for (b, v) in k.get("pose").and_then(|v| v.felder()).ok_or_else(|| format!("griffe.jfs: {name} {wert} ohne pose"))? {
                    knochen.push((b.clone(), v.zahlen::<3>().ok_or_else(|| format!("griffe.jfs: {name} {wert}: {b} ist kein [x, y, z]"))?));
                }
                keys.push(Stellung { lenkung: wert, knochen });
            }
            let Some(erste) = keys.first() else { return Err(format!("griffe.jfs: {name} ohne Stellung")) };
            // (one pose: the same a degree on, a clip has a length)
            if keys.len() == 1 {
                let k = Stellung { lenkung: erste.lenkung + 1.0, knochen: erste.knochen.clone() };
                keys.push(k);
            }
            haltungen.push(Haltung { name: name.clone(), ding, keys });
        }
        Ok(GriffeDaten { haltungen })
    }

    pub fn haltung(&self, name: &str) -> Option<&Haltung> {
        self.haltungen.iter().find(|h| h.name == name)
    }
}

/// the holds for a skeleton
#[derive(Clone, Debug)]
pub struct Griffe {
    /// per hold its poses, the bones they move
    pub haltungen: Vec<(Haltung, Fahrer, Vec<usize>)>,
}

impl Griffe {
    pub fn neu(d: &GriffeDaten, sk: &Skeleton) -> Result<Griffe, String> {
        let mut haltungen = Vec::new();
        for h in &d.haltungen {
            let f = Fahrer::neu(&FahrerDaten { wurzel: Vec3::ZERO, lenkrad_mitte: Vec3::ZERO, lenkrad_achse: Vec3::Y, stellungen: h.keys.clone() }, sk)?;
            let mut knochen: Vec<usize> = h.keys.iter().flat_map(|k| &k.knochen).filter_map(|(b, _)| sk.find(b)).collect();
            knochen.sort_unstable();
            knochen.dedup();
            haltungen.push((h.clone(), f, knochen));
        }
        Ok(Griffe { haltungen })
    }

    /// the hold's arms at a value over a pose; `tmp` is written over.  Where the thing stands in the figure's frame (None: no such hold,
    /// or a lever)
    pub fn legen(&self, name: &str, wert: f64, sk: &Skeleton, tmp: &mut Pose, pose: &mut Pose) -> Option<Iso> {
        let (h, f, knochen) = self.haltungen.iter().find(|h| h.0.name == name)?;
        f.pose(sk, wert, tmp);
        for &b in knochen {
            pose.local[b].rot = tmp.local[b].rot;
        }
        h.ding
    }
}
