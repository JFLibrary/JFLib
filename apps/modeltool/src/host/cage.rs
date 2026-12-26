// host/cage -- (GAME2 wave 2c) the script's view of subdivision surfaces, skeletons and skins, poses, cameras and
// textured materials (docs/GEOM.md, "Unterteilungsflächen", "Gewichte", "Texturen").  A cage is a host object like a
// mesh ("cage", never changes, every method gives a new one, freed when the script drops it); cage.mesh(levels, tag)
// subdivides, puts the points on the limit surface and gives the triangles (with their own UV in metres, kept to the
// end).  Face tags are names; the host numbers them.  A skeleton is a host object of bone segments in the figure's
// own frame plus a placement (move, rotate_y): its bones in the world are the placement of the figure's.
// model.skin, model.pose, model.camera and model.sun only record what the script asks for: the weights are computed
// after the run on the parts' final meshes (run.rs: parts of one skin are welded into one surface first, so the
// seams of two garments get the same weights), the pose deforms the parts for the pictures (render.rs), the
// cameras and the sun are the beauty pictures' (render.rs, --beauty).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::skin::{self, Bone, Region, Rule, Skeleton};
use geom::subdiv::{Cage, Cap, Step};
use geom::{Aabb, Affine, Axis, Vec3};
use script::{Cx, Fail, Position, Value};

use super::{ModelHost, arg, count_or, map_of, new_vec, num, num_or, point_of, points2, points3, shown, throw, vec3};
use crate::texgen::{self, TexSpec};

/// a skeleton object: bones in the figure's frame and where the figure stands
#[derive(Clone, Debug, PartialEq)]
pub struct SkelObj {
    pub local: Skeleton,
    pub place: Affine,
}

impl SkelObj {
    /// the bones where they stand in the world
    pub fn world(&self) -> Skeleton {
        self.local.transformed(&self.place)
    }
}

/// how a skin's weights come about
#[derive(Clone, Debug, PartialEq)]
pub enum SkinMode {
    /// bone heat over the parts welded into one surface
    Heat(skin::Options),
    /// carried from other parts (already skinned) by the closest point
    From(Vec<String>),
    /// every vertex on one bone
    Bone(usize),
    /// (the soldiers) as its maker hung it: per place of the part (Mesh::points) four of the skeleton's bones and their weights
    Orte(Vec<([u16; 4], [f64; 4])>),
}

/// what model.skin asked for
#[derive(Clone, Debug, PartialEq)]
pub struct SkinReq {
    /// the model's skeleton (Model::skeletons)
    pub skel: usize,
    pub parts: Vec<String>,
    pub mode: SkinMode,
    pub at: Position,
}

/// a part's skin: the model's skeleton and the weights of its vertices
#[derive(Clone, Debug, PartialEq)]
pub struct PartSkin {
    pub skel: usize,
    pub weights: skin::Weights,
}

/// a bone's part of a pose
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PoseRot {
    /// degrees about the figure's x, y, z (x first), relative to the parent
    Euler([f64; 3]),
    /// the bone points along this direction of the figure's frame (whatever its parents did), turned about it by the
    /// degrees
    Aim(Vec3, f64),
}

/// what model.pose asked for: per bone its rotation, and a move of the root
#[derive(Clone, Debug, PartialEq)]
pub struct PoseDef {
    pub skel: usize,
    pub rot: Vec<(usize, PoseRot)>,
    pub root: Vec3,
}

/// a camera of the beauty pictures
#[derive(Clone, Debug, PartialEq)]
pub struct CameraDef {
    pub name: String,
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f64,
    pub width: u32,
    pub height: u32,
}

/// the sun of the beauty pictures: towards the sun, its strength (1: render3d's default) and the sky's
#[derive(Clone, Debug, PartialEq)]
pub struct LightDef {
    pub dir: Vec3,
    pub strength: f64,
    pub sky: f64,
}

impl ModelHost<'_> {
    pub(super) fn cage_id(&self, cx: &Cx, v: Value) -> Option<usize> {
        let o = cx.object(v)?;
        let id = o.id as usize;
        (o.ty == "cage" && self.cage_live.get(id) == Some(&true)).then_some(id)
    }

    /// keep a cage and give the script its object
    fn handle_cage(&mut self, cx: &mut Cx, f: &str, c: Cage) -> Result<Value, Fail> {
        if self.cage_faces + c.face_count() > super::ARENA_TRIANGLES {
            return Err(throw(cx, f, &format!("zusammen mehr als {} Flächen in allen Käfigen dieses Laufs: weniger Stufen", super::ARENA_TRIANGLES)));
        }
        cx.spend(1 + c.face_count() as u64 / 64)?;
        self.cage_faces += c.face_count();
        let id = match self.cage_free.pop() {
            Some(i) => {
                self.cages[i] = c;
                self.cage_live[i] = true;
                i
            }
            None => {
                self.cages.push(c);
                self.cage_live.push(true);
                self.cages.len() - 1
            }
        };
        cx.new_object("cage", id as u64)
    }

    pub(super) fn drop_cage(&mut self, id: usize) {
        if self.cage_live.get(id) == Some(&true) {
            self.cages[id] = Cage::default();
            self.cage_live[id] = false;
            self.cage_free.push(id);
        }
    }

    /// the number of a tag name ("" is 0)
    pub(super) fn tag_id(&mut self, name: &str) -> u32 {
        if name.is_empty() {
            return 0;
        }
        match self.tags.iter().position(|t| t == name) {
            Some(i) => i as u32 + 1,
            None => {
                self.tags.push(String::from(name));
                self.tags.len() as u32
            }
        }
    }

    fn tag_arg(&mut self, cx: &mut Cx, f: &str, args: &[Value], i: usize) -> Result<u32, Fail> {
        match cx.str(arg(args, i)).map(String::from) {
            Some(s) => Ok(self.tag_id(&s)),
            None => {
                let s = shown(cx, arg(args, i));
                Err(throw(cx, f, &format!("tag muss ein Name (str) sein, nicht {}", s)))
            }
        }
    }

    /// cage.NAME(..)
    pub(super) fn cage_fn(&mut self, cx: &mut Cx, name: &str, f: &str, args: &[Value]) -> Result<Value, Fail> {
        let r = match f {
            "box" => {
                let (w, h, d) = (num(cx, name, args, 0, "w")?, num(cx, name, args, 1, "h")?, num(cx, name, args, 2, "d")?);
                let nx = count_or(cx, name, args, 3, Some(1), "nx")?;
                let ny = count_or(cx, name, args, 4, Some(1), "ny")?;
                let nz = count_or(cx, name, args, 5, Some(1), "nz")?;
                Cage::cuboid(w, h, d, nx, ny, nz)
            }
            "sheet" => {
                let (w, d) = (num(cx, name, args, 0, "w")?, num(cx, name, args, 1, "d")?);
                let nx = count_or(cx, name, args, 2, Some(1), "nx")?;
                let nz = count_or(cx, name, args, 3, Some(1), "nz")?;
                Cage::sheet(w, d, nx, nz)
            }
            "loft" => {
                let items: Option<Vec<Value>> = cx.list(arg(args, 0)).map(|l| l.to_vec());
                let Some(items) = items else {
                    let s = shown(cx, arg(args, 0));
                    return Err(throw(cx, name, &format!("rings muss eine Liste von Ringen (Listen von Punkten) sein, nicht {}", s)));
                };
                let mut rings = Vec::with_capacity(items.len());
                for (k, &r) in items.iter().enumerate() {
                    rings.push(points3(cx, name, r, &format!("rings[{}]", k))?);
                }
                let loops = !matches!(arg(args, 1), Value::Bool(false));
                let start = cap_of(cx, name, arg(args, 2), "start")?;
                let end = cap_of(cx, name, arg(args, 3), "end")?;
                Cage::loft(&rings, loops, start, end)
            }
            "lathe" => {
                let p = points2(cx, name, arg(args, 0), "profile")?;
                let n = count_or(cx, name, args, 1, Some(16), "segments")?;
                Cage::lathe(&p, n)
            }
            "merge" => {
                let items: Vec<Value> = match cx.list(arg(args, 0)).map(|l| l.to_vec()) {
                    Some(l) if args.len() == 1 => l,
                    _ => args.to_vec(),
                };
                let mut ids = Vec::with_capacity(items.len());
                for (k, &v) in items.iter().enumerate() {
                    match self.cage_id(cx, v) {
                        Some(id) => ids.push(id),
                        None => {
                            let s = shown(cx, v);
                            return Err(throw(cx, name, &format!("Teil {} muss ein Käfig sein, nicht {}", k + 1, s)));
                        }
                    }
                }
                if ids.is_empty() {
                    return Err(throw(cx, name, "braucht mindestens einen Käfig"));
                }
                let refs: Vec<&Cage> = ids.iter().map(|&i| &self.cages[i]).collect();
                Cage::merge(&refs)
            }
            "ring" => {
                let c = vec3(cx, name, args, 0, "center")?;
                let rx = num(cx, name, args, 1, "rx")?;
                let rz = num(cx, name, args, 2, "rz")?;
                let n = count_or(cx, name, args, 3, Some(8), "n")?;
                if !(3..=1024).contains(&n) {
                    return Err(throw(cx, name, "n muss zwischen 3 und 1024 liegen"));
                }
                let normal = match arg(args, 4) {
                    Value::Nil => Vec3::Y,
                    v => match point_of(cx, v) {
                        Some(p) => p,
                        None => {
                            let s = shown(cx, v);
                            return Err(throw(cx, name, &format!("normal muss ein vec oder [x, y, z] sein, nicht {}", s)));
                        }
                    },
                };
                let square = num_or(cx, name, args, 5, 0.0, "square")?;
                let turn = num_or(cx, name, args, 6, 0.0, "turn")?;
                let pts = ring(c, rx, rz, n, normal, square, turn);
                let mut items = Vec::with_capacity(pts.len());
                for p in pts {
                    items.push(new_vec(cx, &[p.x, p.y, p.z])?);
                }
                return cx.new_list(items);
            }
            _ => return Err(Fail::Unknown),
        };
        match r {
            Ok(c) => self.handle_cage(cx, name, c),
            Err(e) => Err(throw(cx, name, e.message())),
        }
    }

    /// c.NAME(..): a method of the cage `id`
    pub(super) fn cage_method(&mut self, cx: &mut Cx, id: usize, f: &str, rest: &[Value]) -> Result<Value, Fail> {
        if self.cage_live.get(id) != Some(&true) {
            return Err(Fail::Unknown);
        }
        let name = format!("{}()", f);
        let name = name.as_str();
        if let Some(a) = self.affine_of(cx, name, f, rest, self.cages[id].bounds())? {
            let out = self.cages[id].transformed(&a);
            return self.handle_cage(cx, name, out);
        }
        let r = match f {
            "flip" => Ok(self.cages[id].flipped()),
            "weld" => {
                let tol = num_or(cx, name, rest, 0, 0.0, "tolerance")?;
                if tol < 0.0 {
                    return Err(throw(cx, name, "die Toleranz darf nicht negativ sein"));
                }
                self.cages[id].weld(tol)
            }
            "subdivide" => {
                let k = count_or(cx, name, rest, 0, Some(1), "levels")?;
                self.cages[id].subdivide(k)
            }
            "mesh" => {
                let k = count_or(cx, name, rest, 0, Some(0), "levels")?;
                let tag = match arg(rest, 1) {
                    Value::Nil => None,
                    v => match cx.str(v).map(String::from) {
                        Some(s) => Some(s),
                        None => {
                            let s = shown(cx, v);
                            return Err(throw(cx, name, &format!("tag muss ein Name (str) oder nil sein, nicht {}", s)));
                        }
                    },
                };
                let c = match self.cages[id].subdivide(k).and_then(|c| if k > 0 { c.limit() } else { Ok(c) }) {
                    Ok(c) => c,
                    Err(e) => return Err(throw(cx, name, e.message())),
                };
                let m = match tag {
                    None => c.to_mesh(),
                    Some(t) => {
                        let Some(tid) = self.tags.iter().position(|x| *x == t).map(|i| i as u32 + 1) else {
                            return Err(throw(cx, name, &format!("den Namen \"{}\" trägt keine Fläche (es gibt: {})", t, self.tags.join(", "))));
                        };
                        c.to_mesh_tag(tid).map(|o| o.unwrap_or_default())
                    }
                };
                return match m {
                    Ok(m) if m.triangle_count() > 0 => self.handle_own(cx, name, m, true),
                    Ok(_) => Err(throw(cx, name, "keine Fläche mit diesem Namen")),
                    Err(e) => Err(throw(cx, name, e.message())),
                };
            }
            "faces_in" => {
                let (lo, hi) = (vec3(cx, name, rest, 0, "min")?, vec3(cx, name, rest, 1, "max")?);
                let l = self.cages[id].faces_in(&Aabb { min: lo, max: hi });
                return cx.new_list(l.into_iter().map(|f| Value::Int(f as i64)).collect());
            }
            "faces_tagged" => {
                let t = self.tag_arg(cx, name, rest, 0)?;
                let l = self.cages[id].faces_tagged(t);
                return cx.new_list(l.into_iter().map(|f| Value::Int(f as i64)).collect());
            }
            "tag" => {
                let faces = face_list(cx, name, arg(rest, 0))?;
                let t = self.tag_arg(cx, name, rest, 1)?;
                self.cages[id].tagged(&faces, t)
            }
            "tag_in" => {
                let (lo, hi) = (vec3(cx, name, rest, 0, "min")?, vec3(cx, name, rest, 1, "max")?);
                let t = self.tag_arg(cx, name, rest, 2)?;
                let faces = self.cages[id].faces_in(&Aabb { min: lo, max: hi });
                self.cages[id].tagged(&faces, t)
            }
            "crease" => {
                let (lo, hi) = (vec3(cx, name, rest, 0, "min")?, vec3(cx, name, rest, 1, "max")?);
                let s = num(cx, name, rest, 2, "sharpness")?;
                Ok(self.cages[id].crease_in(&Aabb { min: lo, max: hi }, s))
            }
            "crease_border" => {
                let t = self.tag_arg(cx, name, rest, 0)?;
                let s = num(cx, name, rest, 1, "sharpness")?;
                self.cages[id].crease_border(t, s)
            }
            "extrude" => {
                let faces = face_list(cx, name, arg(rest, 0))?;
                let steps = steps_of(cx, name, arg(rest, 1))?;
                let tag = match arg(rest, 2) {
                    Value::Nil => None,
                    _ => Some(self.tag_arg(cx, name, rest, 2)?),
                };
                let cap = cap_of(cx, name, arg(rest, 3), "cap")?;
                self.cages[id].extrude(&faces, &steps, tag, cap)
            }
            "keep" => {
                let faces = face_list(cx, name, arg(rest, 0))?;
                self.cages[id].subset(&faces)
            }
            "offset" => {
                let d = num(cx, name, rest, 0, "distance")?;
                Ok(self.cages[id].offset(d))
            }
            "solidify" => {
                let t = num(cx, name, rest, 0, "thickness")?;
                let rim = num_or(cx, name, rest, 1, 0.0, "rim")?;
                self.cages[id].solidify(t, rim)
            }
            "soft_move" => {
                let c = vec3(cx, name, rest, 0, "center")?;
                let r = num(cx, name, rest, 1, "radius")?;
                let o = vec3(cx, name, rest, 2, "offset")?;
                Ok(self.cages[id].soft_move(c, r, o))
            }
            "soft_scale" => {
                let c = vec3(cx, name, rest, 0, "center")?;
                let r = num(cx, name, rest, 1, "radius")?;
                let s = factor3(cx, name, rest, 2)?;
                Ok(self.cages[id].soft_scale(c, r, s))
            }
            "point" | "face_center" => {
                let i = count_or(cx, name, rest, 0, None, "i")?;
                let c = &self.cages[id];
                let p = if f == "point" {
                    c.points.get(i).copied()
                } else {
                    (i < c.face_count()).then(|| c.face_center(i))
                };
                return match p {
                    Some(p) => new_vec(cx, &[p.x, p.y, p.z]),
                    None => Err(throw(cx, name, &format!("{} gibt es nicht", i))),
                };
            }
            "bounds" => {
                let Some(b) = self.cages[id].bounds() else { return Ok(Value::Nil) };
                let (size, c) = (b.size(), b.center());
                let lo = new_vec(cx, &[b.min.x, b.min.y, b.min.z])?;
                let hi = new_vec(cx, &[b.max.x, b.max.y, b.max.z])?;
                let size = new_vec(cx, &[size.x, size.y, size.z])?;
                let c = new_vec(cx, &[c.x, c.y, c.z])?;
                return map_of(cx, &[("min", lo), ("max", hi), ("size", size), ("center", c)]);
            }
            _ => return Err(self.no_member(cx, "cage", f, true)),
        };
        match r {
            Ok(c) => self.handle_cage(cx, name, c),
            Err(e) => Err(throw(cx, name, e.message())),
        }
    }

    /// the map of move, rotate*, scale, mirror (shared by meshes, cages and skeletons); None for another method
    pub(super) fn affine_of(&mut self, cx: &mut Cx, name: &str, f: &str, rest: &[Value], b: Option<Aabb>) -> Result<Option<Affine>, Fail> {
        Ok(Some(match f {
            "move" => Affine::translation(vec3(cx, name, rest, 0, "die Verschiebung")?),
            "place" => {
                let v = vec3(cx, name, rest, 0, "der Punkt")?;
                let Some(b) = b else { return Err(throw(cx, name, "leer")) };
                let c = b.center();
                Affine::translation(Vec3::new(v.x - c.x, v.y - b.min.y, v.z - c.z))
            }
            "rotate_x" | "rotate_y" | "rotate_z" => {
                let deg = num(cx, name, rest, 0, "deg")?;
                let axis = match f {
                    "rotate_x" => Axis::X,
                    "rotate_y" => Axis::Y,
                    _ => Axis::Z,
                };
                Affine::rotation(axis, deg)
            }
            "rotate" => {
                let deg = num(cx, name, rest, 0, "deg")?;
                let axis = vec3(cx, name, rest, 1, "die Achse")?;
                match Affine::rotation_about(axis, deg) {
                    Some(a) => a,
                    None => return Err(throw(cx, name, "die Achse darf nicht (0, 0, 0) sein")),
                }
            }
            "scale" => {
                let s = factor3(cx, name, rest, 0)?;
                if s.x == 0.0 || s.y == 0.0 || s.z == 0.0 {
                    return Err(throw(cx, name, "ein Faktor 0 macht es flach"));
                }
                Affine::scale(s)
            }
            "mirror" => {
                let axis = match cx.str(arg(rest, 0)) {
                    Some("x") | Some("X") => Axis::X,
                    Some("y") | Some("Y") => Axis::Y,
                    Some("z") | Some("Z") => Axis::Z,
                    _ => {
                        let s = shown(cx, arg(rest, 0));
                        return Err(throw(cx, name, &format!("die Achse muss \"x\", \"y\" oder \"z\" sein, nicht {}", s)));
                    }
                };
                Affine::mirror(axis)
            }
            _ => return Ok(None),
        }))
    }

    // ------------------------------------------------------------ skeletons

    pub(super) fn skel_id(&self, cx: &Cx, v: Value) -> Option<usize> {
        let o = cx.object(v)?;
        (o.ty == "skeleton" && (o.id as usize) < self.skels.len()).then_some(o.id as usize)
    }

    fn handle_skel(&mut self, cx: &mut Cx, s: SkelObj) -> Result<Value, Fail> {
        self.skels.push(s);
        cx.new_object("skeleton", (self.skels.len() - 1) as u64)
    }

    /// rig.skeleton([{name, parent, head, tail, deform}, ...])
    pub(super) fn rig_fn(&mut self, cx: &mut Cx, name: &str, f: &str, args: &[Value]) -> Result<Value, Fail> {
        if f != "skeleton" {
            return Err(Fail::Unknown);
        }
        let items: Option<Vec<Value>> = cx.list(arg(args, 0)).map(|l| l.to_vec());
        let Some(items) = items else {
            let s = shown(cx, arg(args, 0));
            return Err(throw(cx, name, &format!("bones muss eine Liste von Maps {{name, parent, head, tail}} sein, nicht {}", s)));
        };
        cx.spend(1 + items.len() as u64)?;
        let mut bones: Vec<Bone> = Vec::with_capacity(items.len());
        for (k, &b) in items.iter().enumerate() {
            if !matches!(b, Value::Map(_)) {
                let s = shown(cx, b);
                return Err(throw(cx, name, &format!("bones[{}] muss eine Map sein, nicht {}", k, s)));
            }
            let bn = cx.map_get_str(b, "name").and_then(|v| cx.str(v).map(String::from));
            let Some(bn) = bn else { return Err(throw(cx, name, &format!("bones[{}] braucht name", k))) };
            let parent = match cx.map_get_str(b, "parent") {
                None | Some(Value::Nil) => None,
                Some(v) => {
                    let p = cx.str(v).map(String::from).unwrap_or_default();
                    match bones.iter().position(|o| o.name == p) {
                        Some(i) => Some(i),
                        None => return Err(throw(cx, name, &format!("der Knochen {}: den Elternknochen \"{}\" gibt es (vor ihm) nicht", bn, p))),
                    }
                }
            };
            let get = |cx: &mut Cx, key: &str| -> Result<Vec3, Fail> {
                let v = cx.map_get_str(b, key).unwrap_or(Value::Nil);
                match point_of(cx, v) {
                    Some(p) => Ok(p),
                    None => {
                        let s = shown(cx, v);
                        Err(throw(cx, name, &format!("der Knochen {}: {} muss ein vec oder [x, y, z] sein, nicht {}", bn, key, s)))
                    }
                }
            };
            let head = get(cx, "head")?;
            let tail = get(cx, "tail")?;
            let deform = !matches!(cx.map_get_str(b, "deform"), Some(Value::Bool(false)));
            bones.push(Bone { name: bn, parent, head, tail, deform });
        }
        match Skeleton::new(bones) {
            Ok(s) => self.handle_skel(cx, SkelObj { local: s, place: Affine::IDENTITY }),
            Err(e) => Err(throw(cx, name, e.message())),
        }
    }

    pub(super) fn skel_method(&mut self, cx: &mut Cx, id: usize, f: &str, rest: &[Value]) -> Result<Value, Fail> {
        let name = format!("{}()", f);
        let name = name.as_str();
        match f {
            "move" | "rotate_y" => {
                let a = self.affine_of(cx, name, f, rest, None)?.unwrap_or(Affine::IDENTITY);
                let mut s = self.skels[id].clone();
                s.place = a.then_after(&s.place);
                self.handle_skel(cx, s)
            }
            "head" | "tail" => {
                let n = cx.str(arg(rest, 0)).map(String::from).unwrap_or_default();
                let w = self.skels[id].world();
                match w.find(&n) {
                    Some(i) => {
                        let p = if f == "head" { w.bones[i].head } else { w.bones[i].tail };
                        new_vec(cx, &[p.x, p.y, p.z])
                    }
                    None => Err(throw(cx, name, &format!("den Knochen \"{}\" gibt es nicht", n))),
                }
            }
            "has" => {
                let n = cx.str(arg(rest, 0)).map(String::from).unwrap_or_default();
                Ok(Value::Bool(self.skels[id].local.find(&n).is_some()))
            }
            "names" => {
                let names: Vec<String> = self.skels[id].local.bones.iter().map(|b| b.name.clone()).collect();
                let mut items = Vec::with_capacity(names.len());
                for n in names {
                    items.push(cx.new_str(&n)?);
                }
                cx.new_list(items)
            }
            _ => Err(self.no_member(cx, "skeleton", f, true)),
        }
    }

    /// the model's index of a skeleton object (added once)
    pub(super) fn model_skel(&mut self, id: usize) -> usize {
        let s = self.skels[id].clone();
        match self.model.skeletons.iter().position(|m| *m == s) {
            Some(i) => i,
            None => {
                self.model.skeletons.push(s);
                self.model.skeletons.len() - 1
            }
        }
    }

    pub(super) fn bone_of(&self, cx: &mut Cx, f: &str, id: usize, v: Value) -> Result<usize, Fail> {
        let n = cx.str(v).map(String::from);
        match n.as_deref().and_then(|n| self.skels[id].local.find(n)) {
            Some(b) => Ok(b),
            None => {
                let s = shown(cx, v);
                Err(throw(cx, f, &format!("einen Knochen {} gibt es im Skelett nicht", s)))
            }
        }
    }

    fn names_of(&self, cx: &mut Cx, f: &str, v: Value, what: &str) -> Result<Vec<String>, Fail> {
        let items: Option<Vec<Value>> = cx.list(v).map(|l| l.to_vec());
        let Some(items) = items else {
            let s = shown(cx, v);
            return Err(throw(cx, f, &format!("{} muss eine Liste von Namen sein, nicht {}", what, s)));
        };
        let mut out = Vec::with_capacity(items.len());
        for it in items {
            match cx.str(it) {
                Some(s) => out.push(String::from(s)),
                None => {
                    let s = shown(cx, it);
                    return Err(throw(cx, f, &format!("{} muss Namen enthalten, nicht {}", what, s)));
                }
            }
        }
        Ok(out)
    }

    /// the rotations of model.pose (and model.motion_pose): {knochen: [x, y, z]} or {knochen: {aim, twist}}, by bone
    pub(super) fn pose_rotations(&self, cx: &mut Cx, name: &str, sid: usize, m: Value) -> Result<Vec<(usize, PoseRot)>, Fail> {
        if !matches!(m, Value::Map(_)) {
            let s = shown(cx, m);
            return Err(throw(cx, name, &format!("rotations muss eine Map {{knochen: [x, y, z]}} sein, nicht {}", s)));
        }
        let mut rot = Vec::new();
        for (k, v) in cx.map_entries(m) {
            let b = self.bone_of(cx, name, sid, k)?;
            if matches!(v, Value::Map(_)) {
                let aim = cx.map_get_str(v, "aim").unwrap_or(Value::Nil);
                let Some(a) = point_of(cx, aim).filter(|a| a.length() > 0.0) else {
                    return Err(throw(cx, name, "{aim: [x, y, z], twist: Grad}: aim muss eine Richtung sein"));
                };
                let tw = super::number_of(cx.map_get_str(v, "twist").unwrap_or(Value::Nil)).unwrap_or(0.0);
                rot.push((b, PoseRot::Aim(a, tw)));
                continue;
            }
            let Some(r) = point_of(cx, v) else {
                let s = shown(cx, v);
                return Err(throw(cx, name, &format!("die Drehung eines Knochens muss [x, y, z] in Grad oder {{aim, twist}} sein, nicht {}", s)));
            };
            rot.push((b, PoseRot::Euler([r.x, r.y, r.z])));
        }
        rot.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(rot)
    }

    /// model.skin, model.pose, model.camera, model.sun
    pub(super) fn model_extra(&mut self, cx: &mut Cx, name: &str, f: &str, args: &[Value]) -> Result<Value, Fail> {
        match f {
            "skin" => {
                let Some(sid) = self.skel_id(cx, arg(args, 0)) else {
                    let s = shown(cx, arg(args, 0));
                    return Err(throw(cx, name, &format!("skeleton muss ein Skelett sein (rig.skeleton), nicht {}", s)));
                };
                let parts = self.names_of(cx, name, arg(args, 1), "parts")?;
                let opt = arg(args, 2);
                let get = |cx: &Cx, k: &str| -> Value { if matches!(opt, Value::Map(_)) { cx.map_get_str(opt, k).unwrap_or(Value::Nil) } else { Value::Nil } };
                let mode = if !matches!(get(cx, "from"), Value::Nil) {
                    let v = get(cx, "from");
                    SkinMode::From(self.names_of(cx, name, v, "from")?)
                } else if !matches!(get(cx, "bone"), Value::Nil) {
                    let v = get(cx, "bone");
                    SkinMode::Bone(self.bone_of(cx, name, sid, v)?)
                } else if !matches!(get(cx, "weights"), Value::Nil) {
                    let (f, g) = (get(cx, "weights"), get(cx, "group"));
                    let (Some(f), Some(g)) = (cx.str(f).map(String::from), cx.str(g).map(String::from)) else {
                        return Err(throw(cx, name, "{weights: Datei, group: Name}: zwei str erwartet"));
                    };
                    self.gewichte_of(cx, name, sid, &f, &g)?
                } else {
                    let mut o = skin::Options::default();
                    if let Some(h) = super::number_of(get(cx, "heat")) {
                        o.heat = h;
                    }
                    if let Some(n) = super::number_of(get(cx, "influences")) {
                        o.influences = n as usize;
                    }
                    let rules_v = get(cx, "rules");
                    if let Some(list) = cx.list(rules_v).map(|l| l.to_vec()) {
                        for (k, r) in list.into_iter().enumerate() {
                            o.rules.push(self.rule_of(cx, name, sid, r, k)?);
                        }
                    }
                    SkinMode::Heat(o)
                };
                let skel = self.model_skel(sid);
                let at = cx.position();
                self.model.skins.push(SkinReq { skel, parts, mode, at });
                Ok(Value::Nil)
            }
            "pose" => {
                let Some(sid) = self.skel_id(cx, arg(args, 0)) else {
                    let s = shown(cx, arg(args, 0));
                    return Err(throw(cx, name, &format!("skeleton muss ein Skelett sein (rig.skeleton), nicht {}", s)));
                };
                let rot = self.pose_rotations(cx, name, sid, arg(args, 1))?;
                let root = match arg(args, 2) {
                    Value::Nil => Vec3::ZERO,
                    _ => vec3(cx, name, args, 2, "root")?,
                };
                let skel = self.model_skel(sid);
                self.model.poses.retain(|p| p.skel != skel);
                self.model.poses.push(PoseDef { skel, rot, root });
                Ok(Value::Nil)
            }
            "camera" => {
                let n = cx.str(arg(args, 0)).map(String::from).unwrap_or_default();
                if n.is_empty() || !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                    return Err(throw(cx, name, "name muss ein Name aus Buchstaben, Ziffern, _ und - sein (er wird ein Dateiname)"));
                }
                let eye = vec3(cx, name, args, 1, "eye")?;
                let target = vec3(cx, name, args, 2, "target")?;
                let fov = num_or(cx, name, args, 3, 40.0, "fov")?;
                let w = count_or(cx, name, args, 4, Some(1600), "width")?.clamp(64, 4096) as u32;
                let h = count_or(cx, name, args, 5, Some(1000), "height")?.clamp(64, 4096) as u32;
                if !(fov > 1.0 && fov < 170.0) || (eye - target).length() == 0.0 {
                    return Err(throw(cx, name, "fov zwischen 1 und 170 Grad, eye nicht gleich target"));
                }
                self.model.cameras.retain(|c| c.name != n);
                self.model.cameras.push(CameraDef { name: n, eye, target, fov, width: w, height: h });
                Ok(Value::Nil)
            }
            "surface" => {
                let parts = self.names_of(cx, name, arg(args, 0), "parts")?;
                if parts.len() < 2 {
                    return Err(throw(cx, name, "eine Fläche aus mindestens zwei Teilen"));
                }
                self.model.surfaces.push(parts);
                Ok(Value::Nil)
            }
            // (GAME2 wave 5)
            "sheet" => {
                let parts = self.names_of(cx, name, arg(args, 0), "parts")?;
                self.model.sheets.extend(parts);
                Ok(Value::Nil)
            }
            "sun" => {
                let dir = vec3(cx, name, args, 0, "direction")?;
                let strength = num_or(cx, name, args, 1, 1.0, "strength")?;
                let sky = num_or(cx, name, args, 2, 1.0, "sky")?;
                if dir.length() == 0.0 || strength < 0.0 || sky < 0.0 {
                    return Err(throw(cx, name, "direction nicht (0, 0, 0), strength und sky ab 0"));
                }
                self.model.light = Some(LightDef { dir, strength, sky });
                Ok(Value::Nil)
            }
            _ => Err(Fail::Unknown),
        }
    }

    /// a rule of model.skin: {min, max} or {center, radius}, only: [names], bone: name
    fn rule_of(&self, cx: &mut Cx, f: &str, sid: usize, r: Value, k: usize) -> Result<Rule, Fail> {
        if !matches!(r, Value::Map(_)) {
            let s = shown(cx, r);
            return Err(throw(cx, f, &format!("rules[{}] muss eine Map sein, nicht {}", k, s)));
        }
        let g = |cx: &Cx, key: &str| cx.map_get_str(r, key).unwrap_or(Value::Nil);
        let region = if !matches!(g(cx, "min"), Value::Nil) {
            let (a, b) = (point_of(cx, g(cx, "min")), point_of(cx, g(cx, "max")));
            match (a, b) {
                (Some(lo), Some(hi)) => Region::Box(Aabb { min: lo, max: hi }),
                _ => return Err(throw(cx, f, &format!("rules[{}]: min und max müssen Punkte sein", k))),
            }
        } else if !matches!(g(cx, "center"), Value::Nil) {
            match (point_of(cx, g(cx, "center")), super::number_of(g(cx, "radius"))) {
                (Some(c), Some(rad)) => Region::Sphere(c, rad),
                _ => return Err(throw(cx, f, &format!("rules[{}]: center ist ein Punkt, radius eine Zahl", k))),
            }
        } else {
            Region::All
        };
        // the rule's region is in the world: where the skeleton stands
        let region = match region {
            Region::Box(b) => {
                let p = &self.skels[sid].place;
                let (a, c) = (p.apply(b.min), p.apply(b.max));
                Region::Box(Aabb { min: a.min(c), max: a.max(c) })
            }
            Region::Sphere(c, rad) => Region::Sphere(self.skels[sid].place.apply(c), rad),
            x => x,
        };
        let mut only = Vec::new();
        let ov = g(cx, "only");
        if !matches!(ov, Value::Nil) {
            for n in self.names_of(cx, f, ov, "only")? {
                match self.skels[sid].local.find(&n) {
                    Some(b) => only.push(b),
                    None => return Err(throw(cx, f, &format!("rules[{}]: den Knochen \"{}\" gibt es nicht", k, n))),
                }
            }
        }
        let fixed = match g(cx, "bone") {
            Value::Nil => None,
            v => Some(self.bone_of(cx, f, sid, v)?),
        };
        Ok(Rule { region, only, fixed })
    }

    // ------------------------------------------------------------ meshes: the new methods

    /// m.soft_move, m.jitter, m.bend, m.uv, (GAME2 wave 4b) m.normals_from (None for another name)
    pub(super) fn mesh_extra(&mut self, cx: &mut Cx, id: usize, f: &str, rest: &[Value]) -> Result<Option<Value>, Fail> {
        let name = format!("{}()", f);
        let name = name.as_str();
        let own = self.own.get(id).copied().unwrap_or(false);
        let out = match f {
            "soft_move" => {
                let c = vec3(cx, name, rest, 0, "center")?;
                let r = num(cx, name, rest, 1, "radius")?;
                let o = vec3(cx, name, rest, 2, "offset")?;
                self.meshes[id].soft_move(c, r, o)
            }
            "jitter" => {
                let a = num(cx, name, rest, 0, "amount")?;
                let seed = count_or(cx, name, rest, 1, Some(1), "seed")? as u64;
                self.meshes[id].jitter(a, seed)
            }
            "bend" => {
                let r = num(cx, name, rest, 0, "radius")?;
                match self.meshes[id].bend(r) {
                    Ok(m) => m,
                    Err(e) => return Err(throw(cx, name, e.message())),
                }
            }
            "uv" => {
                let s = num_or(cx, name, rest, 0, 1.0, "meters")?;
                if !(s > 0.0) {
                    return Err(throw(cx, name, "meters muss größer 0 sein"));
                }
                let m = self.meshes[id].uv_box(s);
                return self.handle_own(cx, name, m, true).map(Some);
            }
            "uv_path" => return self.uv_path(cx, name, id, rest).map(Some),
            // (GAME2 wave 4b) normals turned away from a centre: n + amount (dir - n), unit length (a vertex at the centre, or
            // one whose blend vanishes, keeps its own); never more than about 70 degrees from the normal it had (the amount
            // halved until it is), so it still faces its triangles
            "normals_from" => {
                let c = vec3(cx, name, rest, 0, "center")?;
                let a = num_or(cx, name, rest, 1, 1.0, "amount")?;
                if !(0.0..=1.0).contains(&a) {
                    return Err(throw(cx, name, "amount muss zwischen 0 und 1 liegen"));
                }
                let mut m = self.meshes[id].clone();
                for k in 0..m.positions.len() {
                    let n = m.normals[k];
                    if let Some(d) = (m.positions[k] - c).try_normalize() {
                        let mut t = a;
                        for _ in 0..8 {
                            match (n + (d - n) * t).try_normalize() {
                                Some(x) if x.dot(n) >= 0.35 => {
                                    m.normals[k] = x;
                                    break;
                                }
                                _ => t *= 0.5,
                            }
                        }
                    }
                }
                m
            }
            _ => return Ok(None),
        };
        self.handle_own(cx, name, out, own).map(Some)
    }

    /// geom.along(m, path, count, up)
    pub(super) fn along(&mut self, cx: &mut Cx, name: &str, args: &[Value]) -> Result<Value, Fail> {
        let id = self.mesh_arg(cx, name, args, 0, "m")?;
        let path = points3(cx, name, arg(args, 1), "path")?;
        let n = count_or(cx, name, args, 2, None, "count")?;
        let up = match arg(args, 3) {
            Value::Nil => Vec3::Y,
            _ => vec3(cx, name, args, 3, "up")?,
        };
        let own = self.own.get(id).copied().unwrap_or(false);
        match self.meshes[id].along(&path, n, up) {
            Ok(m) => self.handle_own(cx, name, m, own),
            Err(e) => Err(throw(cx, name, e.message())),
        }
    }
}

/// a scale's factors: one number for all axes, three numbers, or a vec / list
fn factor3(cx: &mut Cx, f: &str, args: &[Value], i: usize) -> Result<Vec3, Fail> {
    if let Some(s) = super::number_of(arg(args, i)) {
        if matches!(arg(args, i + 1), Value::Nil) {
            if !s.is_finite() {
                return Err(throw(cx, f, "der Faktor ist nicht endlich"));
            }
            return Ok(Vec3::new(s, s, s));
        }
    }
    vec3(cx, f, args, i, "die Faktoren")
}

/// a list of face numbers
fn face_list(cx: &mut Cx, f: &str, v: Value) -> Result<Vec<u32>, Fail> {
    let items: Option<Vec<Value>> = cx.list(v).map(|l| l.to_vec());
    let Some(items) = items else {
        let s = shown(cx, v);
        return Err(throw(cx, f, &format!("faces muss eine Liste von Flächennummern sein (faces_in, faces_tagged), nicht {}", s)));
    };
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        match it {
            Value::Int(i) if i >= 0 && i < u32::MAX as i64 => out.push(i as u32),
            _ => {
                let s = shown(cx, it);
                return Err(throw(cx, f, &format!("eine Flächennummer muss eine ganze Zahl ab 0 sein, nicht {}", s)));
            }
        }
    }
    Ok(out)
}

/// the steps of extrude: [{offset, scale = 1, twist = 0}, ...]
fn steps_of(cx: &mut Cx, f: &str, v: Value) -> Result<Vec<Step>, Fail> {
    let items: Option<Vec<Value>> = cx.list(v).map(|l| l.to_vec());
    let Some(items) = items else {
        let s = shown(cx, v);
        return Err(throw(cx, f, &format!("steps muss eine Liste von Maps {{offset, scale, twist}} sein, nicht {}", s)));
    };
    let mut out = Vec::with_capacity(items.len());
    for (k, it) in items.into_iter().enumerate() {
        if !matches!(it, Value::Map(_)) {
            let s = shown(cx, it);
            return Err(throw(cx, f, &format!("steps[{}] muss eine Map sein, nicht {}", k, s)));
        }
        let off = cx.map_get_str(it, "offset").unwrap_or(Value::Nil);
        let Some(offset) = point_of(cx, off) else {
            return Err(throw(cx, f, &format!("steps[{}].offset muss ein vec oder [x, y, z] sein", k)));
        };
        let sv = cx.map_get_str(it, "scale").unwrap_or(Value::Nil);
        let scale = match (sv, super::number_of(sv), point_of(cx, sv)) {
            (Value::Nil, _, _) => Vec3::new(1.0, 1.0, 1.0),
            (_, Some(s), _) => Vec3::new(s, s, s),
            (_, _, Some(p)) => p,
            _ => return Err(throw(cx, f, &format!("steps[{}].scale muss eine Zahl oder [sx, sy, sz] sein", k))),
        };
        let twist = super::number_of(cx.map_get_str(it, "twist").unwrap_or(Value::Nil)).unwrap_or(0.0);
        out.push(Step { offset, scale, twist });
    }
    Ok(out)
}

/// a cap: "none", "pole", "ngon", {pole: bulge}, {grid: a, bulge: b}, {point: p}
fn cap_of(cx: &mut Cx, f: &str, v: Value, what: &str) -> Result<Cap, Fail> {
    match v {
        Value::Nil => Ok(Cap::None),
        Value::Str(_) => match cx.str(v).unwrap_or("") {
            "none" => Ok(Cap::None),
            "pole" => Ok(Cap::Pole(0.0)),
            "ngon" => Ok(Cap::Ngon),
            s => {
                let s = String::from(s);
                Err(throw(cx, f, &format!("{} \"{}\": \"none\", \"pole\", \"ngon\" oder {{pole: b}}, {{grid: a, bulge: b}}, {{point: p}}", what, s)))
            }
        },
        Value::Map(_) => {
            let g = |cx: &Cx, k: &str| cx.map_get_str(v, k).unwrap_or(Value::Nil);
            if let Some(b) = super::number_of(g(cx, "pole")) {
                return Ok(Cap::Pole(b));
            }
            if let Some(a) = super::number_of(g(cx, "grid")) {
                let b = super::number_of(g(cx, "bulge")).unwrap_or(0.0);
                return Ok(Cap::Grid(a as usize, b));
            }
            if let Some(p) = point_of(cx, g(cx, "point")) {
                return Ok(Cap::Point(p));
            }
            Err(throw(cx, f, &format!("{}: eine Map {{pole: b}}, {{grid: a, bulge: b}} oder {{point: p}}", what)))
        }
        _ => {
            let s = shown(cx, v);
            Err(throw(cx, f, &format!("{} muss \"none\", \"pole\", \"ngon\" oder eine Map sein, nicht {}", what, s)))
        }
    }
}

/// n points round `c` across `normal`: rx along the first axis across it (world X, or Z when the normal is near X),
/// rz along the second; `square` 0 ..= 1 blends the circle into a square (a rounded box for shoes and bodies), `turn`
/// degrees turns the first point
pub fn ring(c: Vec3, rx: f64, rz: f64, n: usize, normal: Vec3, square: f64, turn: f64) -> Vec<Vec3> {
    let nn = normal.try_normalize().unwrap_or(Vec3::Y);
    let r = if geom::math::abs(nn.x) < 0.9 { Vec3::X } else { Vec3::Z };
    // a: the reference projected across the normal; b completes a right-handed frame with the normal (the ring runs
    // counter-clockwise about the normal)
    let a = (r - nn * r.dot(nn)).try_normalize().unwrap_or(Vec3::X);
    let b = nn.cross(a);
    let sq = square.clamp(0.0, 1.0);
    (0..n)
        .map(|i| {
            let (s, co) = geom::math::sin_cos_deg(turn + 360.0 * i as f64 / n as f64);
            let m = geom::math::max(geom::math::abs(co), geom::math::abs(s));
            let k = if sq > 0.0 && m > 0.0 { 1.0 + (1.0 / m - 1.0) * sq } else { 1.0 };
            (c + a * (co * rx * k) + b * (s * rz * k)).unsigned_zeros()
        })
        .collect()
}

/// a material's texture from the props of model.material ({texture: kind, color, color2, seed, wear, tile, relief,
/// roughness, count}); None without `texture`
pub fn tex_of(cx: &mut Cx, f: &str, v: Value, color: [f64; 3], color_given: bool, roughness_given: Option<f64>) -> Result<Option<TexSpec>, Fail> {
    let g = |cx: &Cx, k: &str| cx.map_get_str(v, k).unwrap_or(Value::Nil);
    let kv = g(cx, "texture");
    if matches!(kv, Value::Nil) {
        return Ok(None);
    }
    let Some(kind) = cx.str(kv).map(String::from) else {
        let s = shown(cx, kv);
        return Err(throw(cx, f, &format!("texture muss der Name einer Art sein, nicht {}", s)));
    };
    // ((GAME2 wave 4b) and the plants' kinds)
    let alle = || texgen::KINDS.iter().chain(crate::texgen_pflanzen::KINDS).chain(crate::texgen_pflaster::KINDS).chain(crate::texgen_munster::KINDS).chain(crate::texgen_schloss::KINDS);
    if !alle().any(|k| k.0 == kind) {
        let names: Vec<&str> = alle().map(|k| k.0).collect();
        return Err(throw(cx, f, &format!("die Textur \"{}\" gibt es nicht (es gibt: {})", kind, names.join(", "))));
    }
    let mut t = TexSpec::new(&kind);
    if color_given {
        t.color = Some(color);
    }
    let c2 = g(cx, "color2");
    if !matches!(c2, Value::Nil) {
        t.color2 = Some(match super::numbers_of(cx, c2, 3) {
            Some(c) => [c[0], c[1], c[2]],
            None => match cx.str(c2).and_then(super::parse_hex) {
                Some(c) => c,
                None => return Err(throw(cx, f, "color2 muss \"#rrggbb\" oder [r, g, b] sein")),
            },
        });
    }
    let num_field = |cx: &mut Cx, k: &str, lo: f64, hi: f64| -> Result<Option<f64>, Fail> {
        match g(cx, k) {
            Value::Nil => Ok(None),
            x => match super::number_of(x) {
                Some(n) if n >= lo && n <= hi => Ok(Some(n)),
                _ => {
                    let s = shown(cx, x);
                    Err(throw(cx, f, &format!("{} muss eine Zahl von {} bis {} sein, nicht {}", k, lo, hi, s)))
                }
            },
        }
    };
    if let Some(s) = num_field(cx, "seed", 0.0, 1e9)? {
        t.seed = s as u64;
    }
    if let Some(w) = num_field(cx, "wear", 0.0, 1.0)? {
        t.wear = w;
    }
    if let Some(r) = num_field(cx, "relief", 0.0, 20.0)? {
        t.relief = r;
    }
    if let Some(n) = num_field(cx, "count", 0.0, 4096.0)? {
        t.count = n as u32;
    }
    t.roughness = roughness_given;
    let tv = g(cx, "tile");
    match (super::number_of(tv), super::numbers_of(cx, tv, 2)) {
        (Some(s), _) if s > 0.0 && s.is_finite() => t.tile = [s, s],
        (_, Some(p)) if p[0] > 0.0 && p[1] > 0.0 => t.tile = [p[0], p[1]],
        _ if matches!(tv, Value::Nil) => {}
        _ => return Err(throw(cx, f, "tile muss eine Zahl größer 0 oder [u, v] in Metern sein")),
    }
    Ok(Some(t))
}

/// for run.rs: the indices of the named parts (every part of each name, in order), or the first missing name
pub fn parts_named(parts: &[super::Part], names: &[String]) -> Result<Vec<usize>, String> {
    let mut out = Vec::with_capacity(names.len());
    for n in names {
        let found: Vec<usize> = parts.iter().enumerate().filter(|(_, p)| p.name == *n).map(|(i, _)| i).collect();
        if found.is_empty() {
            return Err(n.clone());
        }
        out.extend(found);
    }
    Ok(out)
}
