// host/motion_api -- (GAME2 quality round 2) the script's side of the motion check (motion.rs): model.expect_motion
// makes it a rule of the model (with its tolerances and a choice of poses), model.motion_pose adds a test pose of the
// model's own (in model.pose's form), model.joint_range states how far joints turn (standard poses are cut to it, a
// pose of the model beyond it is a finding), model.motion_allow lets the regions of bones show a kind of finding up
// to an amount.  They only record what the script states; the check runs after the run (motionrun.rs).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::Vec3;
use script::{Cx, Fail, Value};

use super::{ModelHost, arg, names_or_name, num, num_or, shown, throw, vec3};
use crate::motion::{Allow, Expect, KINDS, Kind, OwnPose, RangeRule};

impl ModelHost<'_> {
    /// model.expect_motion, model.motion_pose, model.joint_range, model.motion_allow
    pub(super) fn model_motion(&mut self, cx: &mut Cx, name: &str, f: &str, args: &[Value]) -> Result<Value, Fail> {
        match f {
            "expect_motion" => {
                let drift = num_or(cx, name, args, 0, crate::motion::DRIFT, "drift")?;
                let falloff = num_or(cx, name, args, 1, crate::motion::FALLOFF, "falloff")?;
                let collapse = num_or(cx, name, args, 2, crate::motion::COLLAPSE, "collapse")?;
                let stretch = num_or(cx, name, args, 3, crate::motion::STRETCH, "stretch")?;
                if !(drift > 0.0 && drift < 1.0) {
                    return Err(throw(cx, name, "drift zwischen 0 und 1 Meter (ohne 0)"));
                }
                if !(falloff > 0.0 && falloff <= 20.0) {
                    return Err(throw(cx, name, "falloff zwischen 0 und 20 Dicken (ohne 0)"));
                }
                if !(collapse > 0.0 && collapse < 1.0 && stretch > 0.0 && stretch <= 10.0) {
                    return Err(throw(cx, name, "collapse zwischen 0 und 1, stretch zwischen 0 und 10 (ohne 0)"));
                }
                let poses = match arg(args, 4) {
                    Value::Nil => Vec::new(),
                    v => names_or_name(cx, name, v, "poses")?,
                };
                self.model.motion.expect = Some(Expect { drift, falloff, collapse, stretch, poses, at: cx.position() });
                Ok(Value::Nil)
            }
            "motion_pose" => {
                let pname = cx.str(arg(args, 0)).map(String::from).unwrap_or_default();
                if pname.is_empty() || !pname.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                    return Err(throw(cx, name, "name muss ein Name aus Buchstaben, Ziffern, _ und - sein"));
                }
                if pname == "rest" || pname == "modell" {
                    return Err(throw(cx, name, &format!("den Namen \"{}\" hat schon eine Pose der Prüfung", pname)));
                }
                let Some(sid) = self.skel_id(cx, arg(args, 1)) else {
                    let s = shown(cx, arg(args, 1));
                    return Err(throw(cx, name, &format!("skeleton muss ein Skelett sein (rig.skeleton), nicht {}", s)));
                };
                let rot = self.pose_rotations(cx, name, sid, arg(args, 2))?;
                let root = match arg(args, 3) {
                    Value::Nil => Vec3::ZERO,
                    _ => vec3(cx, name, args, 3, "root")?,
                };
                let skel = self.model_skel(sid);
                self.model.motion.poses.retain(|p| !(p.name == pname && p.skel == skel));
                self.model.motion.poses.push(OwnPose { name: pname, skel, rot, root, at: cx.position() });
                Ok(Value::Nil)
            }
            "joint_range" => {
                let bones = names_or_name(cx, name, arg(args, 0), "bones")?;
                let bend = num(cx, name, args, 1, "bend")?;
                let mut more = [f64::NAN; 3];
                for (k, what) in ["back", "side", "twist"].iter().enumerate() {
                    if !matches!(arg(args, 2 + k), Value::Nil) {
                        more[k] = num(cx, name, args, 2 + k, what)?;
                    }
                }
                if [bend, more[0], more[1], more[2]].iter().any(|&x| !x.is_nan() && !(0.0..=180.0).contains(&x)) {
                    return Err(throw(cx, name, "die Winkel zwischen 0 und 180 Grad"));
                }
                self.model.motion.ranges.push(RangeRule { bones, bend, back: more[0], side: more[1], twist: more[2], at: cx.position() });
                Ok(Value::Nil)
            }
            _ => {
                let bones = names_or_name(cx, name, arg(args, 0), "bones")?;
                let kinds = names_or_name(cx, name, arg(args, 1), "kinds")?;
                let mut bits = 0u16;
                for k in &kinds {
                    match Kind::from_key(k) {
                        Some(kind) => bits |= kind.bit(),
                        None => {
                            let all: Vec<&str> = KINDS.iter().map(|k| k.key()).collect();
                            return Err(throw(cx, name, &format!("eine Art \"{}\" gibt es nicht (es gibt: {})", k, all.join(", "))));
                        }
                    }
                }
                let amount = match arg(args, 2) {
                    Value::Nil => f64::INFINITY,
                    _ => num(cx, name, args, 2, "amount")?,
                };
                if !(amount >= 0.0) {
                    return Err(throw(cx, name, "amount darf nicht negativ sein"));
                }
                self.model.motion.allows.push(Allow { bones, kinds: bits, amount, at: cx.position() });
                Ok(Value::Nil)
            }
        }
    }
}
