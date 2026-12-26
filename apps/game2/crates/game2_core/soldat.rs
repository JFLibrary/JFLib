// soldat -- (military wave 2) how the training area's soldier moves his limbs and holds his weapon: the stances' clips
// (apps/game2/content/militaer/haltungen.jfs), the upper body holding each weapon (waffenhaltung.jfs), the ground under whatever
// touches it, and where the weapon is (waffe_iso).  Presentation like gang.rs (the rules read no pose), deterministic like it.
//
//   Haltungen    the files' clips for one skeleton: kneeling and walking crouched, lying and crawling (loops), lying down from
//                standing and from kneeling (once, getting up backwards); per weapon and stance the upper body held and aimed;
//                the points that can touch the ground
//   Soldatwerk   one figure's playback beside its Gangwerk: the phases of walking crouched and crawling, the time of kneeling and
//                lying, how far it aims (0 .. 1, eased)
//   Soldatbild   what a frame shows: the stance and its change (haltung.rs' Stand), the weapon (an index of WAFFEN) and whether it
//                aims, the aim's pitch, the speed and the turn of a lying body
//   pose()       the pose into `out` -> the root's place in the figure's frame: the pelvis over the figure's place and the lowest
//                point that can touch the ground on it (standing, the gait's own height: gang.rs, its jump included)
//   KISTE        a drone's box carried before him (drohnenkiste.rs, kistenhaltung.jfs): both arms reach for it wherever his gait moves them
//   waffe_iso()  where the weapon sits: the figure's placement, the right hand of the pose, the weapon's grip (the same in every pose)
//
// The files are written by apps/game2/tools/soldat_posen.py and checked by content/militaer/soldat.jfs (modeltool: fit and motion of
// every key, 0 findings) and game2 --test soldat (the hands on each weapon's points).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use anim::ik::{two_bone, TwoBone};
use anim::{Clip, Interp, Pose, Skeleton, Track, Transform, Wrap};
use physics::{Iso, Quat, Vec3};

use crate::daten::{Daten, Wert};
use crate::gang::{euler, Gang, Gangwerk};
use crate::haltung::{weich, Haltung, Stand, KRIECHEN};

/// the data files as built in
pub const HALTUNGEN_JFS: &str = include_str!("../../content/militaer/haltungen.jfs");
pub const WAFFENHALTUNG_JFS: &str = include_str!("../../content/militaer/waffenhaltung.jfs");

/// the weapons the soldier can hold, in the order of the files (tools/soldat_posen.py WAFFEN)
pub const WAFFEN: [&str; 58] = [
    "g95", "g36", "m4a1", "mp7a2", "mg5", "g28", "hk69a1", "panzerfaust_3", "fim_92_stinger", // the model list
    "ak_12", "pkp_petscheneg", "m870", "m1014", "g95sd", "mp7sd", "p8", "rgw_90", "rpg_29", "9k338_igla_s",
    "hk416_f", "ak_74m", "l85a3", "hk416_f_sd", "m4a1_sd", "ak_12_sd", "l85a3_sd", "maljuk_sd",
    "mk_18_cqbr", "pp_2000", "aks_74u", "l22a2", "hk416_f_c", "m240b", "pkm", "l7a2_gpmg", "mag_58",
    "m110a1", "swdm", "uar_10", "l129a1", "scar_h_pr", "saiga_12k", "m17", "mp_443_gratsch", "fort_17", "l131a1", "glock_17_fr",
    "m320_glm", "l123a3", "hk269_f", "gp_34", "gp_25", "at4_cs", "fgm_148_javelin", "rpg_7w", "nlaw", "piorun", "starstreak_hvm",
];
/// (military wave 3) his field glasses, held as a weapon is (fernglas.rs): their number after the weapons'
pub const GLAS: usize = WAFFEN.len();
pub const GLASHALTUNG_JFS: &str = include_str!("../../content/militaer/glashaltung.jfs");
/// the drones' boxes in both his hands, after the field glasses: the first one's number (the order of drohnenkiste.rs' ARTEN)
pub const KISTE: usize = GLAS + 1;
/// so much of its length an arm stretches after a box he carries
const ARM_REICHT: f64 = 0.998;
/// how far a leg goes down at the hip at most when he lies (rad)
const BEIN_AB: f64 = 0.4;
pub const KISTENHALTUNG_JFS: &str = include_str!("../../content/militaer/kistenhaltung.jfs");
/// the stances' clips: kneeling, walking crouched, lying, crawling, lying down from standing and from kneeling
const CLIPS: [&str; 6] = ["hocken", "hockgang", "liegen", "kriechen", "hinlegen", "hocken_liegen"];
const SCHLEIFE: [bool; 6] = [true, true, true, true, false, false];
/// the speed (m/s) at which walking crouched plays alone (below it, blended with kneeling)
pub const HOCKGANG: f64 = 1.0;
/// aiming eases in and out over this many seconds
pub const ZIELEN_ZEIT: f64 = 0.22;

/// a pose of a file: per bone the Euler degrees
type Knochen = Vec<(String, [f64; 3])>;

fn knochen(w: &Wert, was: &str) -> Result<Knochen, String> {
    let mut out = Vec::new();
    for (b, v) in w.felder().ok_or_else(|| format!("{was}: keine Pose"))? {
        out.push((b.clone(), v.zahlen::<3>().ok_or_else(|| format!("{was}: {b} ist kein [x, y, z]"))?));
    }
    Ok(out)
}

/// a clip of the file: its length, metres a round, keys
#[derive(Clone, Debug, PartialEq)]
pub struct Ablauf {
    pub dauer: f64,
    pub schritt: Option<f64>,
    pub keys: Vec<(f64, Knochen)>,
}

/// what a weapon's poses were searched with (tools/soldat_posen.py): the points of its file and its script as a number
#[derive(Clone, Debug, PartialEq)]
pub struct Fuer {
    pub hand_l: Vec3,
    pub schulter: Vec3,
    pub auge: Vec3,
    pub ziel: Vec3,
    pub neigung: f64,
    pub gestalt: String,
}

/// the files
#[derive(Clone, Debug, PartialEq)]
pub struct SoldatDaten {
    pub ablaeufe: Vec<Ablauf>,
    /// bone, point at rest
    pub auflage: Vec<(String, Vec3)>,
    /// per weapon, then the field glasses (GLAS): the origin and turn (Euler degrees) in the right hand's frame; per stance held and aimed
    pub griffe: Vec<(Vec3, [f64; 3])>,
    pub fuer: Vec<Fuer>,
    pub posen: Vec<[[Knochen; 2]; 3]>,
    pub kisten: Vec<Kistenort>,
}

/// where a carried box is, standing and kneeling: its bottom over his feet, its middle before him (m)
pub type Kistenort = [[f64; 2]; 2];

/// the same in a stance or a change of it
pub fn kistenort(k: &Kistenort, st: &Stand) -> [f64; 2] {
    let tief = |h: Haltung| if h == Haltung::Stehen { 0.0 } else { 1.0 };
    let t = tief(st.von) + (tief(st.haltung) - tief(st.von)) * weich(st.wechsel.clamp(0.0, 1.0));
    [k[0][0] + (k[1][0] - k[0][0]) * t, k[0][1] + (k[1][1] - k[0][1]) * t]
}

impl SoldatDaten {
    pub fn eingebaut() -> Result<SoldatDaten, String> {
        let mut d = SoldatDaten::lesen(HALTUNGEN_JFS, WAFFENHALTUNG_JFS)?;
        d.glas_dazu(GLASHALTUNG_JFS)?;
        d.kisten_dazu(KISTENHALTUNG_JFS)?;
        Ok(d)
    }

    /// the drones' boxes after them (KISTE): where one lies in the right hand, the upper body and the box' place standing and kneeling
    fn kisten_dazu(&mut self, text: &str) -> Result<(), String> {
        let d = Daten::lesen(text).map_err(|e| format!("kistenhaltung.jfs: {e}"))?;
        for a in &crate::drohnenkiste::ARTEN {
            let fehlt = |was: &str| format!("kistenhaltung.jfs: {}: {was} fehlt", a.art);
            let k = d.get("kisten").and_then(|k| k.get(a.art)).ok_or_else(|| fehlt("alles"))?;
            let punkt = |n: &str| k.get("griff").and_then(|g| g.get(n)).and_then(|v| v.zahlen::<3>()).ok_or_else(|| fehlt("griff"));
            let (ort, dreh) = (punkt("ort")?, punkt("dreh")?);
            let je = |h: &str| -> Result<(Knochen, [f64; 2]), String> {
                let x = k.get(h).ok_or_else(|| fehlt(h))?;
                Ok((knochen(x.get("pose").ok_or_else(|| fehlt("pose"))?, a.art)?, x.get("ort").and_then(|v| v.zahlen::<2>()).ok_or_else(|| fehlt("ort"))?))
            };
            let ((steht, oben), (kniet, unten)) = (je("stehen")?, je("hocken")?);
            self.griffe.push((Vec3::new(ort[0], ort[1], ort[2]), dreh));
            // (nobody lies down with one)
            self.posen.push([[steht.clone(), steht], [kniet.clone(), kniet.clone()], [kniet.clone(), kniet]]);
            self.kisten.push([oben, unten]);
        }
        Ok(())
    }

    /// the field glasses after the weapons (GLAS): where they sit in the right hand, per stance before the chest and at the eyes
    fn glas_dazu(&mut self, text: &str) -> Result<(), String> {
        let d = Daten::lesen(text).map_err(|e| format!("glashaltung.jfs: {e}"))?;
        let punkt = |k: &str| d.get("griff").and_then(|g| g.get(k)).and_then(|v| v.zahlen::<3>()).ok_or_else(|| format!("glashaltung.jfs: griff.{k} fehlt"));
        let (ort, dreh) = (punkt("ort")?, punkt("dreh")?);
        let je = |h: &str, art: &str| -> Result<Knochen, String> {
            knochen(d.get("posen").and_then(|p| p.get(h)).and_then(|x| x.get(art)).ok_or_else(|| format!("glashaltung.jfs: posen.{h}.{art} fehlt"))?, "glashaltung.jfs")
        };
        let haltung = |h: &str| -> Result<[Knochen; 2], String> { Ok([je(h, "brust")?, je(h, "augen")?]) };
        self.griffe.push((Vec3::new(ort[0], ort[1], ort[2]), dreh));
        self.posen.push([haltung("stehen")?, haltung("hocken")?, haltung("liegen")?]);
        Ok(())
    }

    pub fn lesen(haltungen: &str, waffen: &str) -> Result<SoldatDaten, String> {
        let d = Daten::lesen(haltungen).map_err(|e| format!("haltungen.jfs: {e}"))?;
        let clips = d.get("clips").ok_or("haltungen.jfs: clips fehlt")?;
        let mut ablaeufe = Vec::new();
        for name in CLIPS {
            let c = clips.get(name).ok_or_else(|| format!("haltungen.jfs: der Clip {name} fehlt"))?;
            let dauer = c.get("dauer").and_then(|v| v.zahl()).filter(|d| *d > 0.0).ok_or_else(|| format!("haltungen.jfs: {name}.dauer"))?;
            let mut keys: Vec<(f64, Knochen)> = Vec::new();
            for k in c.get("keys").and_then(|v| v.liste()).ok_or_else(|| format!("haltungen.jfs: {name}.keys fehlt"))? {
                let t = k.get("t").and_then(|v| v.zahl()).ok_or_else(|| format!("haltungen.jfs: {name}: ein Schlüssel ohne t"))?;
                if !(t >= 0.0 && t < dauer) || keys.last().is_some_and(|l| l.0 >= t) {
                    return Err(format!("haltungen.jfs: {name}: der Schlüssel bei {t} liegt nicht nach dem vorigen und vor {dauer}"));
                }
                keys.push((t, knochen(k.get("pose").ok_or_else(|| format!("haltungen.jfs: {name}: ohne pose"))?, name)?));
            }
            if keys.first().is_none_or(|k| k.0 != 0.0) {
                return Err(format!("haltungen.jfs: {name}: der erste Schlüssel liegt bei 0"));
            }
            ablaeufe.push(Ablauf { dauer, schritt: c.get("schritt").and_then(|v| v.zahl()), keys });
        }
        let mut auflage = Vec::new();
        for (b, pts) in d.get("auflage").and_then(|v| v.felder()).ok_or("haltungen.jfs: auflage fehlt")? {
            for p in pts.liste().ok_or("haltungen.jfs: auflage")? {
                let p = p.zahlen::<3>().ok_or_else(|| format!("haltungen.jfs: auflage.{b}"))?;
                auflage.push((b.clone(), Vec3::new(p[0], p[1], p[2])));
            }
        }
        let w = Daten::lesen(waffen).map_err(|e| format!("waffenhaltung.jfs: {e}"))?;
        let (mut griffe, mut fuer, mut posen) = (Vec::new(), Vec::new(), Vec::new());
        for name in WAFFEN {
            let g = w.get("griffe").and_then(|g| g.get(name)).ok_or_else(|| format!("waffenhaltung.jfs: griffe.{name} fehlt"))?;
            let ort = g.get("ort").and_then(|v| v.zahlen::<3>()).ok_or_else(|| format!("waffenhaltung.jfs: griffe.{name}.ort"))?;
            let dreh = g.get("dreh").and_then(|v| v.zahlen::<3>()).ok_or_else(|| format!("waffenhaltung.jfs: griffe.{name}.dreh"))?;
            griffe.push((Vec3::new(ort[0], ort[1], ort[2]), dreh));
            let f = w.get("fuer").and_then(|f| f.get(name)).ok_or_else(|| format!("waffenhaltung.jfs: fuer.{name} fehlt"))?;
            let punkt = |k: &str| f.get(k).and_then(|v| v.zahlen::<3>()).map(|p| Vec3::new(p[0], p[1], p[2])).ok_or_else(|| format!("waffenhaltung.jfs: fuer.{name}.{k}"));
            fuer.push(Fuer {
                hand_l: punkt("hand_l")?,
                schulter: punkt("schulter")?,
                auge: punkt("auge")?,
                ziel: punkt("ziel")?,
                neigung: f.get("neigung").and_then(|v| v.zahl()).ok_or_else(|| format!("waffenhaltung.jfs: fuer.{name}.neigung"))?,
                gestalt: f.get("gestalt").and_then(|v| v.text()).map(String::from).ok_or_else(|| format!("waffenhaltung.jfs: fuer.{name}.gestalt"))?,
            });
            let p = w.get("posen").and_then(|p| p.get(name)).ok_or_else(|| format!("waffenhaltung.jfs: posen.{name} fehlt"))?;
            let je = |h: &str, art: &str| -> Result<Knochen, String> {
                knochen(p.get(h).and_then(|x| x.get(art)).ok_or_else(|| format!("waffenhaltung.jfs: posen.{name}.{h}.{art} fehlt"))?, name)
            };
            posen.push([[je("stehen", "halten")?, je("stehen", "zielen")?], [je("hocken", "halten")?, je("hocken", "zielen")?], [je("liegen", "halten")?, je("liegen", "zielen")?]]);
        }
        Ok(SoldatDaten { ablaeufe, auflage, griffe, fuer, posen, kisten: Vec::new() })
    }
}

impl SoldatDaten {
    /// metres a round of walking crouched and of crawling
    pub fn schritt(&self) -> [f64; 2] {
        [self.ablaeufe[1].schritt.unwrap_or(1.0), self.ablaeufe[3].schritt.unwrap_or(1.0)]
    }
}

/// the files for one skeleton
#[derive(Clone, Debug)]
pub struct Haltungen {
    pub clips: Vec<Clip>,
    /// metres a round of walking crouched and crawling
    pub schritt: [f64; 2],
    /// bone, point in the bone's frame at rest
    auflage: Vec<(usize, Vec3)>,
    /// per leg: its thigh and which of `auflage` hang on it
    beine: [(usize, Vec<usize>); 2],
    becken: usize,
    pub hand_r: usize,
    /// per weapon: its placement in the right hand's frame; per stance the bones and their turns held and aimed (None: that way of
    /// holding leaves the bone as the stance has it)
    pub griffe: Vec<Iso>,
    pub posen: Vec<[Vec<(usize, Option<Quat>, Option<Quat>)>; 3]>,
    /// the bones that bend with the aim's pitch
    wirbel: [usize; 2],
    /// the boxes' places, the right and the left arm (they reach for a box)
    kisten: Vec<Kistenort>,
    arme: [TwoBone; 2],
}

/// a clip of rotations from keys (a loop: the first key again at the end)
fn clip(sk: &Skeleton, name: &str, a: &Ablauf, schleife: bool) -> Result<Clip, String> {
    // (a bone the skeleton lacks is left out, as gang.rs does)
    let mut bones: Vec<usize> = Vec::new();
    for (_, k) in &a.keys {
        for (b, _) in k {
            if let Some(i) = sk.find(b).filter(|i| !bones.contains(i)) {
                bones.push(i);
            }
        }
    }
    bones.sort_unstable();
    let mut tracks = Vec::new();
    for &b in &bones {
        let n = &sk.bones()[b].name;
        let mut keys: Vec<(f64, Quat)> = a.keys.iter().map(|(t, k)| (*t, k.iter().find(|(m, _)| m == n).map_or(Quat::IDENTITY, |(_, e)| euler(*e)))).collect();
        if schleife {
            keys.push((a.dauer, keys[0].1));
        }
        for i in 1..keys.len() {
            if keys[i].1.dot(keys[i - 1].1) < 0.0 {
                let q = keys[i].1;
                keys[i].1 = Quat::new(-q.x, -q.y, -q.z, -q.w);
            }
        }
        tracks.push(Track::rotation(b, Interp::Linear, &keys).map_err(|e| format!("soldat: {name}: {e}"))?);
    }
    Clip::new(name, a.dauer, tracks).map_err(|e| format!("soldat: {e}"))
}

impl Haltungen {
    pub fn neu(d: &SoldatDaten, sk: &Skeleton) -> Result<Haltungen, String> {
        let mut clips = Vec::new();
        for (i, a) in d.ablaeufe.iter().enumerate() {
            clips.push(clip(sk, CLIPS[i], a, SCHLEIFE[i])?);
        }
        let schritt = d.schritt();
        let mut m: Vec<Transform> = Vec::new();
        sk.model(&sk.rest_pose(), &mut m);
        let finde = |n: &str| sk.find(n).ok_or_else(|| format!("soldat: der Knochen {n} fehlt"));
        let auflage: Vec<(usize, Vec3)> = d.auflage.iter().filter_map(|(b, p)| sk.find(b).map(|i| (i, *p - m[i].pos))).collect();
        let bein = |n: &str| -> Result<(usize, Vec<usize>), String> {
            let knochen = ["thigh", "calf", "foot", "toe"].map(|b| sk.find(&format!("{b}_{n}")));
            Ok((finde(&format!("thigh_{n}"))?, (0..auflage.len()).filter(|&i| knochen.contains(&Some(auflage[i].0))).collect()))
        };
        let beine = [bein("l")?, bein("r")?];
        let griffe = d.griffe.iter().map(|(o, e)| Iso::new(*o, euler(*e))).collect();
        let mut posen = Vec::new();
        for je in &d.posen {
            // (held and aimed by bone: a bone only one of them names)
            let paare = |a: &Knochen, z: &Knochen| -> Vec<(usize, Option<Quat>, Option<Quat>)> {
                let mut out: Vec<(usize, Option<Quat>, Option<Quat>)> = Vec::new();
                for (k, liste) in [a, z].into_iter().enumerate() {
                    for (b, e) in liste {
                        let Some(i) = sk.find(b) else { continue };
                        let q = Some(euler(*e));
                        match out.iter_mut().find(|p| p.0 == i) {
                            Some(p) => p.2 = q,
                            None => out.push(if k == 0 { (i, q, None) } else { (i, None, q) }),
                        }
                    }
                }
                out
            };
            posen.push([paare(&je[0][0], &je[0][1]), paare(&je[1][0], &je[1][1]), paare(&je[2][0], &je[2][1])]);
        }
        let arm = |n: &str| -> Result<TwoBone, String> { Ok(TwoBone { upper: finde(&format!("upperarm_{n}"))?, lower: finde(&format!("forearm_{n}"))?, end: finde(&format!("hand_{n}"))? }) };
        let arme = [arm("r")?, arm("l")?];
        let wirbel = [finde("spine_02")?, finde("spine_03")?];
        Ok(Haltungen { clips, schritt, auflage, beine, becken: finde("pelvis")?, hand_r: finde("hand_r")?, griffe, posen, wirbel, kisten: d.kisten.clone(), arme })
    }

    /// the points that can touch the ground, in the model's frame of a pose's placements
    pub fn auflage<'a>(&'a self, m: &'a [Transform]) -> impl Iterator<Item = Vec3> + 'a {
        self.auflage.iter().filter_map(move |&(b, p)| m.get(b).map(|t| t.transform_point(p)))
    }
}

/// one figure's playback of the stances beside its Gangwerk
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Soldatwerk {
    /// the phases (0 .. 1) of walking crouched and of crawling
    pub phase: [f64; 2],
    /// the time of kneeling and lying (s)
    pub zeit: f64,
    /// 0 held .. 1 aimed
    pub zielen: f64,
}

/// what a frame shows of the soldier
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soldatbild {
    pub stand: Stand,
    /// an index of WAFFEN, GLAS, or KISTE and more
    pub waffe: Option<usize>,
    pub zielt: bool,
    /// the aim's pitch (rad, positive: up)
    pub nick: f64,
    /// the horizontal speed (m/s) and how fast a lying body turns (rad/s)
    pub tempo: f64,
    pub drehen: f64,
}

impl Soldatwerk {
    /// a frame of dt seconds (schritt: metres a round of walking crouched and of crawling, SoldatDaten::schritt)
    pub fn step(&mut self, schritt: [f64; 2], b: &Soldatbild, dt: f64) {
        let liegt = b.stand.haltung == Haltung::Liegen;
        // (lying, a turn on the spot crawls too: half a metre of the round per radian)
        let v = if liegt { b.tempo.max(0.5 * b.drehen.abs()) } else { b.tempo };
        let k = usize::from(liegt);
        self.phase[k] += v * dt / schritt[k].max(0.1);
        self.phase[k] -= anim::floor(self.phase[k]);
        self.zeit += dt;
        if self.zeit > 1200.0 {
            self.zeit -= 1200.0;
        }
        let soll = if b.zielt && b.waffe.is_some() { 1.0 } else { 0.0 };
        let s = dt / ZIELEN_ZEIT;
        self.zielen = if self.zielen < soll { (self.zielen + s).min(soll) } else { (self.zielen - s).max(soll) };
    }
}

/// the poses a frame blends in
#[derive(Clone, Debug)]
pub struct Puffer {
    a: [Pose; 2],
    b: [Pose; 2],
    alt: Pose,
    misch: Pose,
}

impl Puffer {
    pub fn neu(sk: &Skeleton) -> Puffer {
        let r = sk.rest_pose();
        Puffer { a: [r.clone(), r.clone()], b: [r.clone(), r.clone()], alt: r.clone(), misch: r }
    }
}

impl Haltungen {
    /// the pose of one stance at rest or moving into `out` -> standing, the gait's height (gang.rs: the lower foot on the ground)
    #[allow(clippy::too_many_arguments)]
    fn stellung(&self, gang: &Gang, gw: &Gangwerk, sk: &Skeleton, h: Haltung, w: &Soldatwerk, tempo: f64, out: &mut Pose, t: &mut [Pose; 2]) -> Option<f64> {
        if h == Haltung::Stehen {
            return Some(gw.pose(gang, sk, out, t));
        }
        let (ruhe, geht, voll) = if h == Haltung::Liegen { (2, 3, KRIECHEN) } else { (0, 1, HOCKGANG) };
        let k = usize::from(h == Haltung::Liegen);
        let c = &self.clips[ruhe];
        c.sample(sk, w.zeit - anim::floor(w.zeit / c.duration()) * c.duration(), Wrap::Loop, out);
        let g = (tempo / voll).clamp(0.0, 1.0);
        if g > 0.0 {
            self.clips[geht].sample(sk, w.phase[k] * self.clips[geht].duration(), Wrap::Loop, &mut t[0]);
            t[1].copy_from(out);
            anim::blend::blend(&t[1], &t[0], g, out);
        }
        None
    }

    /// the upper body holding a weapon in a stance, held and aimed blended, over `out`'s own by `gewicht`
    fn waffe_halten(&self, waffe: usize, h: Haltung, zielen: f64, gewicht: f64, out: &mut Pose) {
        let Some(p) = self.posen.get(waffe) else { return };
        let gleich = |q: Quat, zu: Quat| if q.dot(zu) < 0.0 { Quat::new(-q.x, -q.y, -q.z, -q.w) } else { q };
        for &(b, q0, q1) in &p[h.nr()] {
            let jetzt = out.local[b].rot;
            let (a, z) = (q0.unwrap_or(jetzt), q1.unwrap_or(jetzt));
            let q = anim::slerp(a, gleich(z, a), zielen);
            out.local[b].rot = if gewicht < 1.0 { anim::slerp(jetzt, gleich(q, jetzt), gewicht) } else { q };
        }
    }

    /// the height of each leg's lowest contact (left, right)
    pub fn beine_tief(&self, m: &[Transform]) -> [f64; 2] {
        [0, 1].map(|k| self.beine[k].1.iter().map(|&i| &self.auflage[i]).filter_map(|&(b, p)| m.get(b).map(|t| t.transform_point(p).y)).fold(f64::INFINITY, f64::min))
    }

    /// lying, what holds the body up is an elbow under a weapon, up to 17 cm below the belly: each leg goes down at its hip until it lies on the
    /// ground that the lowest contact gives (`anteil` of the way).  Chest, head, arms and weapon stay
    fn beine_ablegen(&self, sk: &Skeleton, anteil: f64, out: &mut Pose, model: &mut [Transform]) {
        let boden = self.auflage(model).fold(f64::INFINITY, |a, q| a.min(q.y));
        for (schenkel, punkte) in &self.beine {
            let huefte = model[*schenkel].pos;
            // (the angle to the ground of each point behind the hip; one that no angle brings there does not count)
            let mut w = BEIN_AB;
            for &(b, p) in punkte.iter().map(|&i| &self.auflage[i]) {
                let q = model[b].transform_point(p) - huefte;
                let tief = boden - huefte.y;
                let weit = q.y * q.y + q.z * q.z - tief * tief;
                if q.z < -0.1 && weit > 0.0 {
                    w = w.min(physics::math::atan2(q.y, -q.z) - physics::math::atan2(tief, physics::math::sqrt(weit)));
                }
            }
            if w > 1e-6 {
                let dreh = Quat::from_axis_angle(Vec3::X, -w * anteil).mul(model[*schenkel].rot);
                out.local[*schenkel].rot = model[self.becken].rot.conjugate().mul(dreh).normalize();
                sk.model_from(out, *schenkel, model);
            }
        }
    }

    /// both hands to box `k` where it is (`schub`: the root's place): the walk moves the shoulders, not the box.  Where they rise so far that the
    /// arms are too short for it, it comes after the hands: it is drawn in the right one (waffe_iso)
    fn an_die_kiste(&self, k: usize, sk: &Skeleton, st: &Stand, schub: Vec3, out: &mut Pose, model: &mut [Transform]) {
        let (Some(ort), Some(g)) = (self.kisten.get(k), self.griffe.get(KISTE + k)) else { return };
        let [y, z] = kistenort(ort, st);
        let rechts = Iso::at(Vec3::new(0.0, y, z) - schub).mul(&Iso::new(g.rot.conjugate().rotate(-g.pos), g.rot.conjugate()));
        // (the left hand the mirror image of the right one)
        let (p, q) = (rechts.pos, rechts.rot);
        let links = Iso::new(Vec3::new(-p.x, p.y, p.z), Quat::new(q.x, -q.y, -q.z, q.w));
        let haende = [rechts, links];
        // ---- how far the box comes after them: towards the shoulders until both arms reach it
        let mut nach = Vec3::ZERO;
        for _ in 0..24 {
            let mut fehlt = Vec3::ZERO;
            for (arm, hand) in self.arme.iter().zip(&haende) {
                let (a, b, c) = (model[arm.upper].pos, model[arm.lower].pos, model[arm.end].pos);
                let d = hand.pos + nach - a;
                let (weit, lang) = (d.length(), ARM_REICHT * ((b - a).length() + (c - b).length()));
                if weit > lang {
                    fehlt += d * ((lang - weit) / weit);
                }
            }
            if fehlt.length() < 1e-4 {
                break;
            }
            // (straight before him it stays: both arms alike)
            nach += Vec3::new(0.0, fehlt.y, fehlt.z) * 0.6;
        }
        for (arm, hand) in self.arme.iter().zip(haende.map(|h| Iso::new(h.pos + nach, h.rot))) {
            let ellbogen = model[arm.lower].pos;
            if two_bone(sk, out, model, *arm, hand.pos, ellbogen, 1.0).is_ok() {
                out.local[arm.end].rot = model[arm.lower].rot.conjugate().mul(hand.rot).normalize();
                sk.model_from(out, arm.end, model);
            }
        }
    }

    /// the pose of a frame into `out` (`model`: the placements it leaves) -> the root's place in the figure's frame and the turn of the
    /// whole figure about its place (lying along the slope)
    #[allow(clippy::too_many_arguments)]
    pub fn pose(&self, gang: &Gang, gw: &Gangwerk, sk: &Skeleton, b: &Soldatbild, w: &Soldatwerk, out: &mut Pose, p: &mut Puffer, model: &mut Vec<Transform>) -> (Vec3, Quat) {
        let st = &b.stand;
        let wechsel = st.wechsel < 1.0;
        let liegend = |h: Haltung| h == Haltung::Liegen;
        // ---- the stance's body; standing without a change, the gait's height
        let mut hoch = None;
        if wechsel && (liegend(st.haltung) || liegend(st.von)) {
            // (to or from lying: the clip of lying down, backwards when getting up; out of the old stance and into the new over its ends)
            let c = &self.clips[if st.von == Haltung::Hocken || st.haltung == Haltung::Hocken { 5 } else { 4 }];
            let t = if liegend(st.haltung) { st.wechsel } else { 1.0 - st.wechsel };
            c.sample(sk, t * c.duration(), Wrap::Clamp, out);
            const RAND: f64 = 0.18;
            let (ende, anteil) = if st.wechsel < RAND { (st.von, 1.0 - weich(st.wechsel / RAND)) } else { (st.haltung, weich((st.wechsel - 1.0 + RAND) / RAND)) };
            if anteil > 0.0 {
                self.stellung(gang, gw, sk, ende, w, b.tempo, &mut p.alt, &mut p.a);
                p.misch.copy_from(out);
                anim::blend::blend(&p.misch, &p.alt, anteil, out);
            }
        } else if wechsel {
            // (kneeling down or up: both stances blended)
            self.stellung(gang, gw, sk, st.von, w, b.tempo, &mut p.alt, &mut p.a);
            self.stellung(gang, gw, sk, st.haltung, w, b.tempo, &mut p.misch, &mut p.b);
            anim::blend::blend(&p.alt, &p.misch, weich(st.wechsel), out);
        } else {
            hoch = self.stellung(gang, gw, sk, st.haltung, w, b.tempo, out, &mut p.a);
        }
        // ---- the weapon in the hands: the upper body of the stance (in a change, of both); the aim's pitch bends the chest
        if let Some(k) = b.waffe {
            self.waffe_halten(k, if wechsel { st.von } else { st.haltung }, w.zielen, 1.0, out);
            if wechsel {
                self.waffe_halten(k, st.haltung, w.zielen, weich(st.wechsel), out);
            }
            let grenze = if liegend(st.haltung) { 0.25 } else { 0.9 };
            let q = Quat::from_axis_angle(Vec3::X, -0.5 * b.nick.clamp(-grenze, grenze) * w.zielen.max(0.35));
            for &i in &self.wirbel {
                out.local[i].rot = out.local[i].rot.mul(q);
            }
        }
        sk.model(out, model);
        let anteil = if liegend(st.haltung) { weich(st.wechsel) } else if liegend(st.von) { 1.0 - weich(st.wechsel) } else { 0.0 };
        if anteil > 0.0 {
            self.beine_ablegen(sk, anteil, out, model);
        }
        // ---- the root's place: standing the gait's height; else the pelvis over the place, the lowest contact on the ground
        let schub = match hoch {
            Some(y) => Vec3::new(0.0, y, 0.0),
            None => {
                let m = model[self.becken].pos;
                let tief = self.auflage(model).fold(f64::INFINITY, |a, q| a.min(q.y));
                Vec3::new(-m.x, if tief.is_finite() { -tief } else { 0.0 }, -m.z)
            }
        };
        if let Some(k) = b.waffe.and_then(|w| w.checked_sub(KISTE)) {
            self.an_die_kiste(k, sk, st, schub, out, model);
        }
        // ---- lying along the slope: pitch about the figure's left, roll about its forward (by the share of lying in a change)
        let neig = Quat::from_axis_angle(Vec3::Z, st.neigung[1] * anteil).mul(Quat::from_axis_angle(Vec3::X, -st.neigung[0] * anteil));
        (schub, neig)
    }
}

/// where the weapon sits in the world: the figure's placement (its model frame: +z forward, as szene.rs places it), the placements of
/// its pose (after Haltungen::pose, the root's place included), the weapon -> the weapon's placement (its +z the muzzle's way, +y up)
pub fn waffe_iso(figur: &Iso, model: &[Transform], h: &Haltungen, waffe: usize) -> Option<Iso> {
    let hand = model.get(h.hand_r)?;
    let g = h.griffe.get(waffe)?;
    let hand = Iso::new(hand.pos, hand.rot);
    Some(figur.mul(&hand).mul(g))
}

/// the index of a weapon in WAFFEN by its file's name
pub fn waffe_nr(name: &str) -> Option<usize> {
    WAFFEN.iter().position(|w| *w == name)
}
