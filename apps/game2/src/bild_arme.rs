// bild_arme -- (2026-12-29) the player's own forearms and hands before the camera: in first person the weapon hung in the air (bild_handwaffe.rs),
// the field glasses too (bild_fernglas.rs).  They are the soldier's: the triangles of his baked model that hang on the bones of his arms, with
// his sleeves' and gloves' textures, which are up already, on his skeleton
//
//   Griffe    content/militaer/armhaltung.jfs (tools/arm_posen.py): per weapon how his fingers lie on it, and where a hand goes to while it is reloaded:
//             the magazine, the charging handle, the cover, the belt, the tube, the grenade's chamber, the cartridge's flap (Stelle)
//   schneiden his arms out of the model
//   Arme      the two arms in the scene's viewmodel.  Shoulders, elbows and hands lie to the weapon as in the pose of him aiming it standing
//             (waffenhaltung.jfs), so they go with it wherever im_auge puts it: at the hip, up to the eye, drawn, put away, thrown back by a shot
//   haende    while he reloads: where each hand is, and its fingers.  It follows the part it holds (Schuetze::gelenke), the arm reaches after it
//
// The shoulders are never in the picture: where an arm is too short for its hand's way, the shoulder comes along.  A hand that leaves its hold takes
// its elbow down and to the side, so the forearm comes into the picture from below.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use anim::ik::{two_bone, TwoBone};
use anim::{Pose, Rig, Skeleton, Transform as Ort};
use game2_core::daten::{Daten, Wert};
use game2_core::gang::euler;
use game2_core::handwaffen::Handwaffe;
use game2_core::soldat::{waffe_iso, waffe_nr, Haltungen, GLAS, WAFFEN};
use physics::math::{clamp, sin};
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, MaterialId, MeshData, Renderer, Scene, SkinData};

use crate::bild_handwaffe::{glatt, gruppen, im_auge, zur_kamera, Stand};
use crate::fuhrpark::transform;

pub const ARMHALTUNG_JFS: &str = include_str!("../content/militaer/armhaltung.jfs");

/// the bones of an arm (their names begin so); the fingers in the order of the file, three bones each
const ARM: [&str; 8] = ["upperarm", "forearm", "hand", "thumb", "index", "middle", "ring", "pinky"];
pub const FINGER: [&str; 5] = ["thumb", "index", "middle", "ring", "pinky"];
/// a triangle belongs to an arm when each of its corners hangs on the arm's bones by this much
const ANTEIL: f32 = 0.5;
/// so far a hand follows a part that is taken off (m): there it is long out of the picture
const MITGEHEN: f64 = 0.30;
/// a tube goes off forwards, where an arm is too short: the hand lets go of it sooner
const MIT_ROHR: f64 = 0.16;
/// a free arm's elbow leans this share of the way to where its wrist would be straight
const GERADE: f64 = 0.5;
/// so much of its length an arm stretches before its shoulder comes along
const REICHT: f64 = 0.97;
/// a hand this far off its hold (m) has its elbow and shoulder wholly where a free arm has them: beside and below the eye
const FREI_AB: [f64; 2] = [0.04, 0.20];
/// a free arm's shoulder in the eye's frame (the left one; the right one mirrored)
const SCHULTER: Vec3 = Vec3 { x: 0.20, y: -0.27, z: -0.04 };
/// the cover of a machine gun is lifted this share of its way by the hand, the rest it falls open by itself
const DECKEL: f64 = 0.4;
/// where a hand is while it fetches something (the weapon's frame): below the picture
const UNTEN: Vec3 = Vec3 { x: 0.16, y: -0.42, z: 0.08 };
/// the middle of the left palm in the hand's bone's frame at rest: 5.5 cm along the hand, 2.2 cm towards the palm (tools/soldat_posen.py)
pub const HANDFLAECHE_L: Vec3 = Vec3 { x: 0.0082, y: -0.0582, z: 0.0068 };
/// while a hand works at something close to the eye (VORN) he holds the weapon out ahead: that hand's palm so far from the eye (m), the weapon no
/// more than this further out; it goes there and comes back in these shares of a reload
const HAND_FERN: f64 = 0.36;
const VOR: f64 = 0.22;
/// and where a hand has to go far out, to a grenade launcher that is loaded from ahead, he takes the weapon back to himself
const HAND_NAH: f64 = 0.56;
const ZURUECK: f64 = 0.14;
const VOR_HIN_HER: [f64; 2] = [0.14, 0.12];
const VORN: [&str; 4] = ["hebel", "kammer", "deckel", "gurt"];
/// out of sight
const WEG: render3d::Transform = render3d::Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

/// how far each joint of a hand's fingers is bent (rad; FINGER, from the palm to the tip)
pub type Krumm = [f64; 15];

/// a hand at a part of a weapon
#[derive(Clone, Debug, PartialEq)]
pub struct Stelle {
    /// "halt" (where it holds the weapon), "magazin", "hebel", "deckel", "gurt", "rohr", "kammer", "klappe"
    pub name: String,
    /// the joint it goes with (None: the weapon itself)
    pub an: Option<usize>,
    /// the left hand (else the right one)
    pub links: bool,
    /// the hand's bone in the joint's frame
    pub lage: Iso,
    pub krumm: Krumm,
}

/// a weapon's holds
#[derive(Clone, Debug, PartialEq)]
pub struct Griffe {
    /// the right hand's fingers at the grip, the forefinger beside the trigger; that one's joints on the trigger
    pub rechts: Krumm,
    pub abzug: [f64; 3],
    pub stellen: Vec<Stelle>,
}

impl Griffe {
    pub fn stelle(&self, name: &str) -> Option<&Stelle> {
        self.stellen.iter().find(|s| s.name == name)
    }
}

/// the file: per weapon (in the order of soldat::WAFFEN) and for the field glasses the holds; the axis each finger's joint of the left hand bends about (the right one's is
/// the mirror image)
#[derive(Clone, Debug, PartialEq)]
pub struct Armdaten {
    pub achsen: [Vec3; 15],
    pub waffen: Vec<Griffe>,
    /// the field glasses (griff, halt)
    pub glas: Griffe,
}

fn krumm(v: Option<&Wert>, was: &str) -> Result<Krumm, String> {
    Ok(v.and_then(|v| v.zahlen::<15>()).ok_or_else(|| format!("armhaltung.jfs: {was}: keine 15 Winkel"))?.map(f64::to_radians))
}

impl Armdaten {
    /// the file built in (--armhaltung FILE: that one, to look at a change of tools/arm_posen.py without a build)
    pub fn eingebaut(waffen: &[Handwaffe]) -> Result<Armdaten, String> {
        match crate::arg("--armhaltung") {
            Some(f) => {
                let b = plat::read_file(&f).ok_or_else(|| format!("{f}: lässt sich nicht lesen"))?;
                Armdaten::lesen(&String::from_utf8_lossy(&b), waffen)
            }
            None => Armdaten::lesen(ARMHALTUNG_JFS, waffen),
        }
    }

    pub fn lesen(text: &str, waffen: &[Handwaffe]) -> Result<Armdaten, String> {
        let d = Daten::lesen(text).map_err(|e| format!("armhaltung.jfs: {e}"))?;
        let mut achsen = [Vec3::ZERO; 15];
        let a = d.get("achsen").and_then(|a| a.liste()).ok_or("armhaltung.jfs: achsen fehlt")?;
        for (k, x) in achsen.iter_mut().enumerate() {
            let p = a.get(k).and_then(|p| p.zahlen::<3>()).ok_or("armhaltung.jfs: achsen: keine 15 Achsen")?;
            *x = Vec3::new(p[0], p[1], p[2]).normalize_or_zero();
        }
        // (a weapon's by its joints; the glasses have none)
        let griffe = |name: &str, gelenke: &[game2_core::handwaffen::Gelenk]| -> Result<Griffe, String> {
            let g = d.get("waffen").and_then(|w| w.get(name)).ok_or_else(|| format!("armhaltung.jfs: {name} fehlt"))?;
            let mut stellen = Vec::new();
            for (s, v) in g.get("stellen").and_then(|s| s.felder()).ok_or_else(|| format!("armhaltung.jfs: {name}: stellen fehlt"))? {
                let was = format!("{name}.{s}");
                let punkt = |k: &str| v.get(k).and_then(|p| p.zahlen::<3>()).ok_or_else(|| format!("armhaltung.jfs: {was}: {k} fehlt"));
                let (ort, dreh) = (punkt("ort")?, punkt("dreh")?);
                let an = v.get("an").and_then(|a| a.text()).ok_or_else(|| format!("armhaltung.jfs: {was}: an fehlt"))?;
                let an = if an == "waffe" { None } else { Some(gelenke.iter().position(|j| j.name == an).ok_or_else(|| format!("armhaltung.jfs: {was}: das Gelenk {an} gibt es nicht"))?) };
                let links = match v.get("hand").and_then(|a| a.text()) {
                    Some("l") => true,
                    Some("r") => false,
                    _ => return Err(format!("armhaltung.jfs: {was}: hand ist nicht l oder r")),
                };
                stellen.push(Stelle { name: s.clone(), an, links, lage: Iso::new(Vec3::new(ort[0], ort[1], ort[2]), euler(dreh)), krumm: krumm(v.get("krumm"), &was)? });
            }
            let abzug = g.get("abzug").and_then(|v| v.zahlen::<3>()).ok_or_else(|| format!("armhaltung.jfs: {name}: abzug fehlt"))?.map(f64::to_radians);
            let g = Griffe { rechts: krumm(g.get("rechts"), name)?, abzug, stellen };
            if g.stelle("halt").is_none_or(|h| !h.links) || g.stelle("griff").is_none_or(|h| h.links) {
                return Err(format!("armhaltung.jfs: {name}: eine Hand hält nichts"));
            }
            Ok(g)
        };
        let mut out = Vec::new();
        for name in WAFFEN {
            let w = waffen.iter().find(|w| w.datei == name).ok_or_else(|| format!("armhaltung.jfs: die Waffe {name} gibt es nicht"))?;
            out.push(griffe(name, &w.gelenke)?);
        }
        Ok(Armdaten { achsen, waffen: out, glas: griffe("fernglas", &[])? })
    }
}

/// a joint of the skin is one of an arm's
fn arm_knochen(name: &str) -> bool {
    ARM.iter().any(|a| name.strip_prefix(a).is_some_and(|r| r.starts_with('_')))
}

/// a piece of the arms: one material's
#[derive(Clone, Debug, Default)]
pub struct Stueck {
    pub positionen: Vec<[f32; 3]>,
    pub normalen: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indizes: Vec<u32>,
    pub gelenke: Vec<[u16; 4]>,
    pub gewichte: Vec<[f32; 4]>,
    /// its material in the document
    pub stoff: usize,
}

/// the arms of a soldier out of his model (after mannschaft::verbinden: one skin)
pub fn schneiden(doc: &gltf::Document) -> Vec<Stueck> {
    let Some(skin) = doc.skins.first() else { return Vec::new() };
    let arm: Vec<bool> = skin.joints.iter().map(|&n| doc.nodes.get(n).is_some_and(|n| arm_knochen(&n.name))).collect();
    // (at the shoulder the rest of him does not pull at the sleeve: it hangs on the arm alone)
    let allein = |j: [u16; 4], w: [f32; 4]| -> [f32; 4] {
        let w: [f32; 4] = core::array::from_fn(|k| if arm.get(j[k] as usize) == Some(&true) { w[k] } else { 0.0 });
        w.map(|x| x / w.iter().sum::<f32>().max(1e-9))
    };
    let mut out = Vec::new();
    for vs in &doc.vertex_skins {
        let Some(p) = doc.meshes.get(vs.mesh).and_then(|m| m.primitives.get(vs.primitive)) else { continue };
        let ecken: Vec<([u16; 4], [f32; 4])> = (0..p.positions.len()).map(|v| vs.strongest(v)).collect();
        let dran: Vec<bool> = ecken.iter().map(|(j, w)| (0..4).filter(|&k| arm.get(j[k] as usize) == Some(&true)).map(|k| w[k]).sum::<f32>() >= ANTEIL * w.iter().sum::<f32>()).collect();
        let mut neu = alloc::vec![u32::MAX; ecken.len()];
        let mut s = Stueck { stoff: p.material.unwrap_or(usize::MAX), ..Default::default() };
        for t in p.indices.chunks_exact(3).filter(|t| t.iter().all(|&i| dran[i as usize])) {
            for &i in t {
                let i = i as usize;
                if neu[i] == u32::MAX {
                    neu[i] = s.positionen.len() as u32;
                    s.positionen.push(p.positions[i]);
                    s.normalen.push(p.normals[i]);
                    s.uvs.push(p.uvs.get(i).copied().unwrap_or_default());
                    s.gelenke.push(ecken[i].0);
                    s.gewichte.push(allein(ecken[i].0, ecken[i].1));
                }
                s.indizes.push(neu[i]);
            }
        }
        if !s.indizes.is_empty() {
            out.push(s);
        }
    }
    out
}

/// an arm's bones: the chain, its fingers
#[derive(Clone, Copy, Debug)]
struct Glied {
    kette: TwoBone,
    finger: [usize; 15],
    /// the upper arm's and the forearm's direction, each in its own frame
    oben: Vec3,
    laengs: Vec3,
}

/// the arms' pose: everything but the scene (the checks take it alone)
pub struct Armwerk {
    pub sk: Skeleton,
    haltungen: Haltungen,
    daten: Armdaten,
    /// per weapon of Handwaffe::alle its number in soldat::WAFFEN
    nummern: Vec<Option<usize>>,
    /// the right one, the left one
    glieder: [Glied; 2],
    pose: Pose,
    pub model: Vec<Ort>,
}

/// both hands (the right one, the left one): where (None: as the pose has it), their fingers
type Haende = [(Option<Iso>, Krumm); 2];

/// a place on a hand's way through a reload
#[derive(Clone, Copy)]
enum Ziel<'a> {
    An(&'a Stelle),
    /// the right hand at the grip
    Griff,
    /// below the picture
    Unten,
}

fn mische(a: &Krumm, b: &Krumm, k: f64) -> Krumm {
    core::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

impl Armwerk {
    pub fn neu(sk: &Skeleton, haltungen: &Haltungen, waffen: &[Handwaffe]) -> Result<Armwerk, String> {
        let daten = Armdaten::eingebaut(waffen)?;
        let mut model = Vec::new();
        sk.model(&sk.rest_pose(), &mut model);
        let finde = |n: String| sk.find(&n).ok_or_else(|| format!("die Arme: der Knochen {n} fehlt"));
        let glied = |s: &str| -> Result<Glied, String> {
            let kette = TwoBone { upper: finde(format!("upperarm_{s}"))?, lower: finde(format!("forearm_{s}"))?, end: finde(format!("hand_{s}"))? };
            let mut finger = [0; 15];
            for (k, f) in finger.iter_mut().enumerate() {
                *f = finde(format!("{}_0{}_{s}", FINGER[k / 3], k % 3 + 1))?;
            }
            let oben = (model[kette.lower].pos - model[kette.upper].pos).normalize_or_zero();
            Ok(Glied { kette, finger, oben, laengs: (model[kette.end].pos - model[kette.lower].pos).normalize_or_zero() })
        };
        Ok(Armwerk {
            glieder: [glied("r")?, glied("l")?],
            nummern: waffen.iter().map(|w| waffe_nr(w.datei)).collect(),
            daten,
            haltungen: haltungen.clone(),
            pose: sk.rest_pose(),
            model,
            sk: sk.clone(),
        })
    }

    /// the weapon `k`'s frame in the eye's (im_auge), further ahead while a hand works close to the eye
    pub fn lage(&self, k: usize, w: &Handwaffe, st: &Stand) -> Iso {
        let mut l = im_auge(w, st);
        let (Some(p), Some(g)) = (st.laden, self.griffe(k)) else { return l };
        // (the parts at rest, a barrel that tips tipped)
        let frames = gruppen(w, &w.gelenke.iter().map(|j| if j.name == "lauf" { j.bis } else { 0.0 }).collect::<Vec<f64>>());
        let (mut vor, mut zurueck) = (0.0f64, 0.0f64);
        for (links, plan) in ablauf(w, g, st).iter().enumerate() {
            for (i, &(t0, z)) in plan.iter().enumerate() {
                let Ziel::An(s) = z else { continue };
                if !VORN.contains(&s.name.as_str()) {
                    continue;
                }
                let t1 = plan.get(i + 1).filter(|n| matches!(n.1, Ziel::An(q) if core::ptr::eq(q, s))).map_or(t0, |n| n.0);
                let flaeche = if links == 1 { HANDFLAECHE_L } else { Vec3::new(-HANDFLAECHE_L.x, HANDFLAECHE_L.y, HANDFLAECHE_L.z) };
                let palme = l.transform_point(s.an.and_then(|j| frames.get(j)).map_or(s.lage, |f| f.0.mul(&s.lage)).transform_point(flaeche));
                let los = (t0 - VOR_HIN_HER[0]).max(0.0);
                let da = glatt((p - los) / (t0 - los).max(0.08)) * (1.0 - glatt((p - t1) / VOR_HIN_HER[1]));
                vor = vor.max(da * clamp(HAND_FERN - palme.z, 0.0, VOR));
                zurueck = zurueck.max(da * clamp(palme.z - HAND_NAH, 0.0, ZURUECK));
            }
        }
        l.pos.z += vor - zurueck;
        l
    }

    pub fn griffe(&self, waffe: usize) -> Option<&Griffe> {
        self.daten.waffen.get((*self.nummern.get(waffe)?)?)
    }

    /// the fingers of a hand (0 the right one, whose axes are the left one's mirror image)
    fn finger(&mut self, seite: usize, k: &Krumm) {
        for (i, &b) in self.glieder[seite].finger.iter().enumerate() {
            let a = self.daten.achsen[i];
            let a = if seite == 0 { Vec3::new(a.x, -a.y, -a.z) } else { a };
            self.pose.local[b].rot = Quat::from_axis_angle(a, k[i]);
        }
    }

    /// the upper body of a pose of the file (WAFFEN's number, GLAS), held and aimed blended -> the weapon's frame in the figure's
    fn koerper(&mut self, nr: usize, zielen: f64) -> Option<Iso> {
        self.pose.set_rest(&self.sk);
        for &(b, q0, q1) in &self.haltungen.posen.get(nr)?[0] {
            let (Some(a), Some(z)) = (q0.or(q1), q1.or(q0)) else { continue };
            self.pose.local[b].rot = game::nlerp(a, z, zielen);
        }
        self.sk.model(&self.pose, &mut self.model);
        waffe_iso(&Iso::IDENTITY, &self.model, &self.haltungen, nr)
    }

    /// a hand to where it shall be (the figure's frame).  Near where the pose has it the elbow stays on its side; off it the arm goes over to a free
    /// one's (`frei`: by so much it is one already): the shoulder beside the eye (`auge`: the eye's frame in the figure's), the elbow below and beside
    fn greifen(&mut self, seite: usize, hand: &Iso, auge: &Iso, frei: f64) {
        let Glied { kette, oben, laengs, .. } = self.glieder[seite];
        let aussen = if seite == 0 { -1.0 } else { 1.0 };
        let (a, b, c) = (self.model[kette.upper].pos, self.model[kette.lower].pos, self.model[kette.end].pos);
        let frei = glatt(((hand.pos - c).length() - FREI_AB[0]) / (FREI_AB[1] - FREI_AB[0])).max(frei);
        let mut schulter = a.lerp(auge.transform_point(Vec3::new(aussen * SCHULTER.x, SCHULTER.y, SCHULTER.z)), frei);
        let d = hand.pos - schulter;
        let zuviel = d.length() - REICHT * ((b - a).length() + (c - b).length());
        if zuviel > 0.0 {
            schulter += d.normalize_or_zero() * zuviel;
        }
        let eltern = self.sk.parent(kette.upper).map_or(Quat::IDENTITY, |p| self.model[p].rot);
        self.pose.local[kette.upper].pos += eltern.conjugate().rotate(schulter - a);
        self.sk.model_from(&self.pose, kette.upper, &mut self.model);
        let unten = schulter.lerp(hand.pos, 0.5) + auge.rot.rotate(Vec3::new(0.16 * aussen, -0.5, -0.05));
        // (but not so that the wrist breaks: the elbow leans to where the forearm would go straight on from the hand)
        let gerade = hand.pos - hand.rot.rotate(laengs) * (c - b).length();
        let unten = unten.lerp(gerade, GERADE);
        let pol = self.model[kette.lower].pos.lerp(unten, frei);
        if two_bone(&self.sk, &mut self.pose, &mut self.model, kette, hand.pos, pol, 1.0).is_err() {
            return;
        }
        // (the whole arm turns about itself with the hand: the forearm is one bone, between it and the hand the sleeve would be wrung; where the turn
        // ends, at the shoulder, nobody sees it)
        let q = self.model[kette.lower].rot.conjugate().mul(hand.rot).normalize();
        let drall = 2.0 * physics::math::atan2(Vec3::new(q.x, q.y, q.z).dot(laengs), q.w);
        let unterarm = self.model[kette.lower].rot.mul(Quat::from_axis_angle(laengs, drall));
        self.pose.local[kette.upper].rot = self.pose.local[kette.upper].rot.mul(Quat::from_axis_angle(oben, drall)).normalize();
        self.sk.model_from(&self.pose, kette.upper, &mut self.model);
        self.pose.local[kette.lower].rot = self.model[kette.upper].rot.conjugate().mul(unterarm).normalize();
        self.pose.local[kette.end].rot = unterarm.conjugate().mul(hand.rot).normalize();
        self.sk.model_from(&self.pose, kette.lower, &mut self.model);
    }

    /// both arms at the weapon `k` (Handwaffe::alle) whose frame is at `lage` -> the figure's frame beside it (`model`: its bones there)
    pub fn an_waffe(&mut self, k: usize, w: &Handwaffe, st: &Stand, lage: &Iso) -> Option<Iso> {
        let nr = (*self.nummern.get(k)?)?;
        let waffe = self.koerper(nr, 1.0)?;
        let haende = haende(w, &self.daten.waffen[nr], st);
        // (the eye's frame in the figure's)
        let auge = waffe.mul(&lage.inv_mul(&Iso::IDENTITY));
        // (he tilts the weapon for a reload, not himself with it)
        let frei = st.laden.map_or(0.0, crate::bild_handwaffe::geneigt);
        for (seite, (wo, finger)) in haende.iter().enumerate() {
            if let Some(h) = wo {
                self.greifen(seite, &waffe.mul(h), &auge, frei);
            }
            self.finger(seite, finger);
        }
        self.sk.model(&self.pose, &mut self.model);
        Some(lage.mul(&waffe.inv_mul(&Iso::IDENTITY)))
    }

    /// (the checks) both hands' bones in the figure's frame, the right one first; how far each wrist is bent against its forearm (degrees); the shoulders
    pub fn haende(&self) -> [Iso; 2] {
        self.glieder.map(|g| Iso::new(self.model[g.kette.end].pos, self.model[g.kette.end].rot))
    }
    pub fn beugung(&self) -> [f64; 2] {
        self.glieder.map(|g| {
            let hand = self.pose.local[g.kette.end].rot.rotate(g.laengs);
            physics::math::atan2(hand.cross(g.laengs).length(), hand.dot(g.laengs)).to_degrees()
        })
    }
    pub fn schultern(&self) -> [Vec3; 2] {
        self.glieder.map(|g| self.model[g.kette.upper].pos)
    }

    /// both arms at the field glasses, `k` of the way from the chest up to the eyes
    pub fn am_glas(&mut self, k: f64, lage: &Iso) -> Option<Iso> {
        let glas = self.koerper(GLAS, k)?;
        let auge = glas.mul(&lage.inv_mul(&Iso::IDENTITY));
        let hand = |n: &str| self.daten.glas.stelle(n).map(|s| (s.lage, s.krumm));
        for (seite, h) in [hand("griff"), hand("halt")].into_iter().enumerate() {
            let (l, krumm) = h?;
            self.greifen(seite, &glas.mul(&l), &auge, 1.0);
            self.finger(seite, &krumm);
        }
        self.sk.model(&self.pose, &mut self.model);
        Some(lage.mul(&glas.inv_mul(&Iso::IDENTITY)))
    }
}

/// where the hands are on the weapon and their fingers (the weapon's frame)
fn haende(w: &Handwaffe, g: &Griffe, st: &Stand) -> Haende {
    let (Some(halt), Some(am_griff)) = (g.stelle("halt"), g.stelle("griff")) else { return [(None, g.rechts), (None, g.rechts)] };
    // (a part that is taken off: the hand goes along as far as MITGEHEN; a round and a belt are there or not, their place stays)
    let weit = |name: &str, bis: f64| match name {
        "deckel" => DECKEL * bis,
        "geschoss" | "rakete" | "gurt" => 0.0,
        "rohr" => bis + MIT_ROHR,
        _ => bis + MITGEHEN,
    };
    let werte: Vec<f64> = w.gelenke.iter().zip(&st.gelenke).map(|(j, &v)| v.min(weit(&j.name, j.bis))).collect();
    let frames = gruppen(w, &werte);
    // (the right one: the forefinger comes to the trigger as he aims, and while he fires)
    let mut griff = g.rechts;
    let am = glatt(st.zielen).max(1.0 - glatt((st.seit - 0.25) / 0.3));
    for i in 0..3 {
        griff[3 + i] += (g.abzug[i] - griff[3 + i]) * am;
    }
    let an = |s: &Stelle| s.an.and_then(|j| frames.get(j)).map_or(s.lage, |f| f.0.mul(&s.lage));
    let halt_da = an(halt);
    let griff_da = an(am_griff);
    let Some(p) = st.laden else { return [(Some(griff_da), griff), (Some(halt_da), halt.krumm)] };
    let ort = |z: &Ziel, links: bool| -> (Option<Iso>, Krumm) {
        match z {
            Ziel::An(s) => (Some(an(s)), s.krumm),
            Ziel::Griff => (Some(griff_da), griff),
            Ziel::Unten => (Some(Iso::new(if links { UNTEN } else { Vec3::new(-UNTEN.x, UNTEN.y, UNTEN.z) }, halt.lage.rot)), halt.krumm),
        }
    };
    let [rechts, links] = ablauf(w, g, st);
    [weg(&rechts, p, |z| ort(z, false)), weg(&links, p, |z| ort(z, true))]
}

/// where a hand is at `p` between the places of its way: quick from one to the next and still at each; between two of them it swings out a little,
/// its fingers open
fn weg<'a>(plan: &[(f64, Ziel<'a>)], p: f64, ort: impl Fn(&Ziel<'a>) -> (Option<Iso>, Krumm)) -> (Option<Iso>, Krumm) {
    let n = plan.iter().rposition(|x| x.0 <= p).unwrap_or(0);
    let (t0, z0) = plan[n];
    let (von, k0) = ort(&z0);
    let Some(&(t1, z1)) = plan.get(n + 1) else { return (von, k0) };
    let bleibt = match (&z0, &z1) {
        (Ziel::An(a), Ziel::An(b)) => core::ptr::eq(*a, *b),
        (Ziel::Griff, Ziel::Griff) | (Ziel::Unten, Ziel::Unten) => true,
        _ => false,
    };
    if bleibt {
        return (von, k0);
    }
    let (nach, k1) = ort(&z1);
    let k = glatt((p - t0) / (t1 - t0).max(1e-6));
    let auf = sin(core::f64::consts::PI * k);
    let mut finger = mische(&k0, &k1, k);
    for f in finger.iter_mut().skip(3) {
        *f *= 1.0 - 0.45 * auf;
    }
    let (Some(a), Some(b)) = (von, nach) else { return (von.or(nach), finger) };
    let seite = if a.pos.x + b.pos.x > 0.0 { 1.0 } else { -1.0 };
    let bogen = Vec3::new(0.02 * seite, -0.035, 0.0) * auf;
    (Some(Iso::new(a.pos.lerp(b.pos, k) + bogen, game::nlerp(a.rot, b.rot, k))), finger)
}

/// the ways of both hands through a reload (shares of its time; Schuetze::gelenke moves the parts by the same)
fn ablauf<'a>(w: &Handwaffe, g: &'a Griffe, st: &Stand) -> [Vec<(f64, Ziel<'a>)>; 2] {
    use Ziel::{An, Griff, Unten};
    let stelle = |n: &str| g.stelle(n);
    let halt = match stelle("halt") {
        Some(h) => An(h),
        None => Unten,
    };
    let mut rechts = alloc::vec![(0.0, Griff)];
    let mut links = alloc::vec![(0.0, halt)];
    // ---- the charging handle: on the right side the right hand's, else the left one's
    let hebel = stelle("hebel").filter(|_| st.leer || w.gurt);
    if let Some(h) = hebel.filter(|h| !h.links) {
        rechts.extend([(0.60, Griff), (0.71, An(h)), (0.87, An(h)), (0.97, Griff)]);
    }
    if let Some(d) = stelle("deckel") {
        // ---- a belt: the cover up, the old one (its box) out, a new one in, the cover shut
        links.extend([(0.025, An(d)), (0.07, An(d))]);
        match (stelle("magazin"), stelle("gurt")) {
            (Some(m), _) => links.extend([(0.18, An(m)), (0.62, An(m))]),
            (_, Some(b)) => links.extend([(0.18, An(b)), (0.32, Unten), (0.46, Unten), (0.58, An(b)), (0.64, An(b))]),
            _ => links.extend([(0.30, Unten), (0.50, Unten)]),
        }
        links.extend([(0.765, An(d)), (0.82, An(d))]);
        if let Some(h) = hebel.filter(|h| h.links) {
            links.extend([(0.845, An(h)), (0.88, An(h))]);
        }
        links.push((0.97, halt));
    } else if let Some(m) = stelle("magazin") {
        links.extend([(0.08, An(m)), (0.68, An(m))]);
        match hebel.filter(|h| h.links) {
            Some(h) => links.extend([(0.725, An(h)), (0.86, An(h)), (0.98, halt)]),
            None => links.push((0.84, halt)),
        }
    } else if let (Some(f), true) = (stelle("klappe"), w.je_patrone > 0.0) {
        // ---- a tube under the barrel: cartridge by cartridge
        let dauer = st.dauer.max(0.1);
        let (von, bis) = (0.25, dauer - if st.leer { 0.85 } else { 0.25 });
        let n = ((bis - von) / w.je_patrone + 0.5).max(1.0) as usize;
        let je = (bis - von) / n as f64;
        for i in 0..n {
            let t = von + je * i as f64;
            links.extend([(t / dauer, Unten), ((t + 0.45 * je) / dauer, An(f)), ((t + 0.72 * je) / dauer, An(f))]);
        }
        links.push(((bis + 0.25) / dauer, halt));
    } else if let Some(k) = stelle("kammer") {
        // ---- one round by hand: into the tipped barrel, into the tube from ahead
        links.extend([(0.18, halt), (0.30, Unten), (0.42, Unten), (0.53, An(k)), (0.63, An(k)), (0.77, halt)]);
    } else if let Some(r) = stelle("rohr") {
        // ---- the empty tube forwards off the grip, the next one on
        links.extend([(0.05, An(r)), (0.33, An(r)), (0.41, Unten), (0.50, Unten), (0.57, An(r)), (0.86, An(r)), (0.97, halt)]);
    }
    [rechts, links]
}

/// the arms in the scene
pub struct Arme {
    pub werk: Armwerk,
    teile: Vec<InstanceId>,
    knochen: Vec<usize>,
    ib: Vec<[f64; 16]>,
    palette: Vec<[f32; 12]>,
    da: bool,
    /// (the measurement) triangles, bytes of their vertices and indices on the GPU
    pub kosten: (u32, u64),
}

impl Arme {
    /// the arms of a baked soldier: `stoffe` his document's materials as they are up
    pub fn neu(r: &mut Renderer, s: &mut Scene, doc: &gltf::Document, stoffe: &[MaterialId], rig: &Rig, haltungen: &Haltungen, waffen: &[Handwaffe]) -> Result<Arme, String> {
        let e = |x: gpu::GpuError| format!("die Arme: {x}");
        let skin = doc.skins.first().ok_or("die Arme: der Soldat hat keine Haut")?;
        let (knochen, ib) = (game_render3d::skin_bones(rig, skin), skin.inverse_bind.clone());
        let mut a = Arme {
            werk: Armwerk::neu(&rig.skeleton, haltungen, waffen)?,
            teile: Vec::new(),
            palette: alloc::vec![[0.0; 12]; knochen.len()],
            knochen,
            ib,
            da: false,
            kosten: (0, 0),
        };
        for t in schneiden(doc) {
            let material = *stoffe.get(t.stoff).ok_or("die Arme: ein Stoff fehlt")?;
            let netz = MeshData { positions: &t.positionen, normals: &t.normalen, uvs: &t.uvs, indices: &t.indizes };
            let mesh = r.add_skinned_mesh(&netz, &SkinData { joints: &t.gelenke, weights: &t.gewichte, joint_count: a.knochen.len() as u32 }).map_err(e)?;
            let mesh = r.add_posed_mesh(mesh).map_err(e)?;
            a.teile.push(s.add_viewmodel(Instance { mesh, material, transform: WEG }).map_err(e)?);
            // (a vertex at rest, its bones, a vertex posed)
            a.kosten = (a.kosten.0 + t.indizes.len() as u32 / 3, a.kosten.1 + 80 * t.positionen.len() as u64 + 4 * t.indizes.len() as u64);
        }
        if a.teile.is_empty() {
            return Err(String::from("die Arme: der Soldat hat keine"));
        }
        Ok(a)
    }

    /// once a frame: the arms where they were put (`lage`: the figure's frame in the eye's, of Armwerk::an_waffe or am_glas), or out of sight
    pub fn setzen(&mut self, s: &mut Scene, lage: Option<Iso>) -> gpu::Result<()> {
        if lage.is_none() && !self.da {
            return Ok(());
        }
        self.da = lage.is_some();
        let t = lage.map_or(WEG, |l| transform(&zur_kamera(&l), [1.0; 3]));
        if lage.is_some() {
            game_render3d::joint_palette(&self.werk.model, &self.knochen, &self.ib, &mut self.palette);
        }
        for &id in &self.teile {
            s.set_transform(id, &t)?;
            if lage.is_some() {
                s.set_joints(id, &self.palette)?;
            }
        }
        Ok(())
    }
}

/// how far the glasses are on their way to the eyes (bild_fernglas::im_auge)
pub fn glas_weg(auf: f64) -> f64 {
    clamp(auf / game2_core::fernglas::AM_AUGE, 0.0, 1.0)
}
