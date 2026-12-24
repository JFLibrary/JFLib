// bild_fahrten -- (wave 5, part 2) the errands, the taxi and the tram shift in the picture: the people of theirs (drawn with the town's:
// bild_leute.rs), the goods beside their owner, in the player's hands and on the back seat, the board with its notes, the country road
// to Erlenried
//
//   leute     the people of the errands and the taxi's guest as bild_leute.rs takes them
//   Stand     what a tick shows of the rest, for a frame between two ticks (zwischen)
//   Teile     the models (content/modelle.txt: waren, landstrasse) in the scene, the poses that hold things (griffe.rs)
//
// The models are the baked world's; a world baked before them shows no goods (and has no country road).

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use anim::{Pose, Skeleton};
use game2_core::fahrten::{Tut, Wo};
use game2_core::gesten::Geste;
use game2_core::griffe::{Griffe, GriffeDaten};
use game2_core::spiel::Spiel;
use physics::{Iso, Quat, Vec3};
use render3d::{Renderer, Scene};

use crate::bild_leute::Eins;
use crate::fuhrpark::{Gefaehrt, Lader, Modell, Vorrat};
use crate::welt::Welt;

/// the goods in the order of their places in the model waren (waren.jfs: a metre apart), then the board, its middle so high there
const ARTEN: [&str; 4] = ["kiste", "sack", "korb", "uhr"];
const TAFEL_X: f64 = 4.0;
const TAFEL_Y: f64 = 1.55;

fn glatt(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// the people of the errands and the taxi's guest, after all others by their numbers
pub fn leute(s: &Spiel, fokus: Vec3) -> Vec<Eins> {
    let Some(f) = &s.fahrten else { return Vec::new() };
    let takt = s.takt as f64;
    f.gestalten(&s.auto_lage(), s.leben.as_ref().map(|l| &*l.bahn.masse), s.takt)
        .into_iter()
        .filter(|g| (g.ort - fokus).length_sq() < 130.0 * 130.0)
        .map(|g| {
            let mut x = Geste { tempo: 0.0, weg: 0.0, zeit: takt / 60.0 + g.nr as f64 * 1.37, haltung: None, halt: 1.0, redet: 0.0, sitzt: 0.0, gruss: None, winkt: 0.0, blick: 0.0 };
            let mut sicht = 1.0;
            match g.tut {
                Tut::Steht => {}
                Tut::Gruesst(seit) => x.gruss = Some((takt - seit as f64) / 60.0),
                Tut::Winkt(seit) => x.winkt = glatt((takt - seit as f64) / 24.0),
                Tut::Geht(tempo, weg) => (x.tempo, x.weg) = (tempo, weg),
                // (it stands, sits, sits low with its knees up)
                Tut::Sitzt(k) => x.sitzt = 2.0 * k,
                Tut::Verschwindet(k, _) => sicht = k,
            }
            Eins { nr: g.nr, art: g.art, aussehen: g.aussehen, ort: g.ort, gier: g.gier, geste: x, sicht }
        })
        .collect()
}

/// where the goods are
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ware {
    /// beside their owner, wherever that is
    Boden(Iso),
    Haende,
    Wagen(Iso),
}

/// what a tick shows (see the module header)
#[derive(Clone, Debug, Default)]
pub struct Stand {
    ware: Option<(usize, Ware)>,
    /// the notes on the board, where it hangs (the house's frame; None: no board)
    tafel: Option<(usize, Vec3)>,
    /// the taxi's rear doors, right and left: 0 shut .. 1 open
    pub tuer: [f64; 2],
    /// at the tram's controls (schicht.rs): the turn of the two cranks (degrees), how far the hands are on them (0 .. 1)
    schicht: Option<[f64; 3]>,
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let Some(f) = &s.fahrten else { return Stand::default() };
        let ware = f.lauf.map(|l| {
            let art = f.daten.boten[l.bote as usize].ware as usize;
            (art, match l.wo {
                Wo::Dort => Ware::Boden(f.ware_am_boden(l.bote as usize)),
                Wo::Hand => Ware::Haende,
                Wo::Wagen => Ware::Wagen(f.ware_im_wagen(&s.auto_lage())),
            })
        });
        Stand { ware, tafel: Some((f.zettel_an().len(), f.daten.tafel)), tuer: f.taxi.tuer, schicht: f.schicht.dran().then_some([f.schicht.hebel[0], f.schicht.hebel[1], f.schicht.griff]) }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        let mut s = b.clone();
        for i in 0..2 {
            s.tuer[i] = a.tuer[i] + (b.tuer[i] - a.tuer[i]) * k;
        }
        if let (Some(x), Some(y)) = (&a.schicht, &mut s.schicht) {
            for i in 0..3 {
                y[i] = x[i] + (y[i] - x[i]) * k;
            }
        }
        if let (Some((_, Ware::Wagen(x))), Some((_, Ware::Wagen(y)))) = (&a.ware, &mut s.ware) {
            *y = Iso::new(x.pos.lerp(y.pos, k), game::nlerp(x.rot, y.rot, k));
        }
        s
    }

    /// do its hands hold something: goods, the tram's cranks
    pub fn haelt(&self) -> bool {
        self.in_haenden().is_some() || self.schicht.is_some()
    }

    /// what the figure on foot holds: the name of its pose (griffe.jfs)
    pub fn in_haenden(&self) -> Option<&'static str> {
        match self.ware {
            Some((art, Ware::Haende)) => ARTEN.get(art).copied(),
            _ => None,
        }
    }
}

struct Ding {
    modell: Modell,
    inst: Gefaehrt,
}

/// the models in the scene (see the module header)
pub struct Teile {
    waren: Option<Ding>,
    pub griffe: Griffe,
    tmp: Pose,
    /// the bone the arms hang from: what is held moves with it, its place at rest
    brust: usize,
    brust0: Iso,
    /// the trunk's bones, from the root to the breast
    rumpf: Vec<usize>,
    /// this frame: where the thing in the hands is (the world)
    haende: Option<Iso>,
}

impl Teile {
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt, sk: &Skeleton) -> Result<Teile, String> {
        let e = |x: gpu::GpuError| alloc::format!("Fahrten: {x}");
        let mut v = Vorrat::default();
        let gruppe: crate::fuhrpark::Gruppierung = Arc::new(|n: &str| {
            // (each of the goods for itself, the board, each note)
            let w = n.split(' ').next().unwrap_or("");
            Some(if w == "zettel" { n.split(' ').take(2).collect::<Vec<_>>().join(" ") } else { String::from(w) })
        });
        let mut l = Lader::neu([("waren", Some(gruppe)), ("landstrasse", Some(Arc::new(|_: &str| Some(String::from("strasse")))))].into_iter().map(|(n, g): (&str, Option<crate::fuhrpark::Gruppierung>)| (welt.modell_ordner(n), g)).collect());
        let mut ding = |r: &mut Renderer, s: &mut Scene| -> Result<Option<Ding>, String> {
            let Some(f) = l.naechstes()? else { return Ok(None) };
            let modell = Modell::neu(r, &mut v, &f)?;
            let inst = Gefaehrt::neu(s, &modell, &mut |k| v.stoff(r, &f.doc.materials[k], [1.0; 3])).map_err(e)?;
            Ok(Some(Ding { modell, inst }))
        };
        let waren = ding(r, s)?;
        // (the country road lies where it was built)
        if let Some(mut d) = ding(r, s)? {
            d.inst.setzen(s, &d.modell, &mut |_| Some((Iso::IDENTITY, [1.0; 3]))).map_err(e)?;
        }
        let brust = sk.find("spine_03").ok_or("die Figur hat keinen Knochen spine_03")?;
        let mut m = Vec::new();
        sk.model(&sk.rest_pose(), &mut m);
        Ok(Teile { waren, griffe: Griffe::neu(&GriffeDaten::eingebaut()?, sk)?, tmp: sk.rest_pose(), brust, brust0: Iso::new(m[brust].pos, m[brust].rot), rumpf: ["root", "pelvis", "spine_01", "spine_02", "spine_03"].iter().filter_map(|n| sk.find(n)).collect(), haende: None })
    }

    /// the arms of the figure on foot around what it holds
    pub fn halten(&mut self, st: &Stand, sk: &Skeleton, pose: &mut Pose) {
        if let Some(n) = st.in_haenden() {
            self.griffe.legen(n, 0.0, sk, &mut self.tmp, pose);
        }
        // (the cranks do not breathe with him: the trunk as the pose has it, the head and the legs stay the figure's own)
        if let Some([fahr, brems, k]) = st.schicht.filter(|x| x[2] > 0.0) {
            let vor = pose.clone();
            self.griffe.legen("bremsen", brems, sk, &mut self.tmp, pose);
            self.griffe.legen("fahren", fahr, sk, &mut self.tmp, pose);
            for &b in &self.rumpf {
                pose.local[b] = self.tmp.local[b];
            }
            let k = k * k * (3.0 - 2.0 * k);
            for (p, v) in pose.local.iter_mut().zip(&vor.local) {
                p.rot = game::nlerp(v.rot, p.rot, k);
                p.pos = v.pos.lerp(p.pos, k);
            }
        }
    }

    /// ... and where that is, from the figure's place in the world and its bones there
    pub fn gehalten(&mut self, st: &Stand, ort: &Iso, model: &[anim::Transform]) {
        self.haende = st.in_haenden().and_then(|n| self.griffe.haltungen.iter().find(|h| h.0.name == n)).and_then(|h| h.0.ding).map(|d| {
            let b = Iso::new(model[self.brust].pos, model[self.brust].rot);
            ort.mul(&b).mul(&self.brust0.inv_mul(&d))
        });
    }

    pub fn setzen(&mut self, s: &mut Scene, st: &Stand, orte: &game2_core::orte::Orte) -> gpu::Result<()> {
        let haende = self.haende.take();
        let Some(d) = &mut self.waren else { return Ok(()) };
        let o = &orte.werkstatt;
        d.inst.setzen(s, &d.modell, &mut |g| {
            let eins = [1.0f32; 3];
            if let Some(k) = ARTEN.iter().position(|a| *a == g) {
                let (_, w) = st.ware.filter(|w| w.0 == k)?;
                let i = match w {
                    Ware::Boden(i) | Ware::Wagen(i) => i,
                    Ware::Haende => haende?,
                };
                return Some((i.mul(&Iso::at(Vec3::new(-(k as f64), 0.0, 0.0))), eins));
            }
            let (n, tafel) = st.tafel?;
            if let Some(z) = g.strip_prefix("zettel ") {
                if z.parse::<usize>().is_ok_and(|z| z >= n) {
                    return None;
                }
            }
            // (the board on the house's front, 2 mm before the wall)
            let platz = o.iso().mul(&Iso::new(tafel - Vec3::new(0.0, 0.0, 0.048), Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI)));
            Some((platz.mul(&Iso::at(Vec3::new(-TAFEL_X, -TAFEL_Y, 0.0))), eins))
        })
    }
}

// ---- the car's rear doors
// The style sample's car has its doors as seams on a closed tub (stilprobe/auto_bau.jfs: dz0, dz1, BW, YB + WAND).  Loaded, the tub
// is cut at the rear doors' seams into itself and two leaves that turn about their hinges when a passenger gets in: closed, the
// car is what it was, every vertex in its place.

const TUER_VORN: f32 = -0.42;
const TUER_HINTEN: f32 = -0.87;
const TUER_UNTEN: f32 = 0.642;
const TUER_WAND: [f32; 2] = [0.565, 0.6];
/// how far they open (degrees): past the right angle, out of the passenger's way
const TUER_WEIT: f64 = 100.0;

#[derive(Clone, Copy)]
struct Ecke {
    p: [f32; 3],
    n: [f32; 3],
    uv: [f32; 2],
}

fn zwischen(a: &Ecke, b: &Ecke, k: f32) -> Ecke {
    let m = |x: f32, y: f32| x + (y - x) * k;
    Ecke { p: [0, 1, 2].map(|i| m(a.p[i], b.p[i])), n: [0, 1, 2].map(|i| m(a.n[i], b.n[i])), uv: [0, 1].map(|i| m(a.uv[i], b.uv[i])) }
}

/// a polygon cut by a plane of an axis -> what lies beyond `bei` along `seite`, the rest; the cut's two ends
fn schnitt(p: &[Ecke], achse: usize, bei: f32, seite: f32) -> (Vec<Ecke>, Vec<Ecke>, Vec<Ecke>) {
    let (mut drin, mut rest, mut naht) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..p.len() {
        let (a, b) = (&p[i], &p[(i + 1) % p.len()]);
        let (da, db) = ((a.p[achse] - bei) * seite, (b.p[achse] - bei) * seite);
        if da >= 0.0 { drin.push(*a) } else { rest.push(*a) }
        if (da >= 0.0) != (db >= 0.0) {
            // (always from the same end of the edge: both neighbours get the same point)
            let mut m = if da < db { zwischen(a, b, da / (da - db)) } else { zwischen(b, a, db / (db - da)) };
            m.p[achse] = bei;
            drin.push(m);
            rest.push(m);
            naht.push(m);
        }
    }
    (drin, rest, naht)
}

#[derive(Default)]
struct Netzteil {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Netzteil {
    fn dazu(&mut self, p: &[Ecke]) {
        let n = self.pos.len() as u32;
        for e in p {
            let l = physics::math::sqrt((e.n[0] * e.n[0] + e.n[1] * e.n[1] + e.n[2] * e.n[2]) as f64).max(1e-9) as f32;
            self.pos.push(e.p);
            self.nor.push(e.n.map(|v| v / l));
            self.uv.push(e.uv);
        }
        for k in 2..p.len() as u32 {
            self.idx.extend([n, n + k - 1, n + k]);
        }
    }

    /// a flat piece with a normal, whichever way round its corners come
    fn platte(&mut self, p: &[[f32; 3]], n: [f32; 3], uv: [f32; 2]) {
        let d = |a: [f32; 3], b: [f32; 3]| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let (a, b) = (d(p[0], p[1]), d(p[0], p[2]));
        let k = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let rechts = k[0] * n[0] + k[1] * n[1] + k[2] * n[2] >= 0.0;
        let e: Vec<Ecke> = p.iter().map(|&p| Ecke { p, n, uv }).collect();
        if rechts { self.dazu(&e) } else { self.dazu(&e.iter().rev().copied().collect::<Vec<_>>()) }
    }

    fn mesh(&self, r: &mut Renderer) -> gpu::Result<render3d::MeshId> {
        r.add_mesh(&render3d::MeshData { positions: &self.pos, normals: &self.nor, uvs: &self.uv, indices: &self.idx })
    }
}

/// the tub without its rear doors, the leaves [right (-x), left]
pub fn tueren_schneiden(r: &mut Renderer, p: &gltf::Primitive) -> gpu::Result<(render3d::MeshId, [render3d::MeshId; 2])> {
    let mut wanne = Netzteil::default();
    let mut blatt = [Netzteil::default(), Netzteil::default()];
    // the cuts' ends at the two seams of each side
    let mut naehte: [[Vec<Ecke>; 2]; 2] = Default::default();
    for t in p.indices.chunks_exact(3) {
        let e = [t[0], t[1], t[2]].map(|i| Ecke { p: p.positions[i as usize], n: p.normals[i as usize], uv: p.uvs[i as usize] });
        let k = usize::from(e[0].p[0] + e[1].p[0] + e[2].p[0] > 0.0);
        let s = if k == 1 { 1.0 } else { -1.0 };
        let mut teil = e.to_vec();
        for (achse, bei, seite, naht) in [(0, 0.5 * s, s, None), (1, TUER_UNTEN, 1.0, None), (2, TUER_VORN, -1.0, Some(0)), (2, TUER_HINTEN, 1.0, Some(1))] {
            let (drin, rest, ende) = schnitt(&teil, achse, bei, seite);
            if rest.len() > 2 {
                wanne.dazu(&rest);
            }
            if let (Some(n), 2) = (naht, ende.len()) {
                naehte[k][n].extend(ende);
            }
            teil = drin;
            if teil.len() < 3 {
                break;
            }
        }
        if teil.len() > 2 {
            blatt[k].dazu(&teil);
        }
    }
    // the wall's edges at the seams, the sill
    for k in 0..2 {
        let s = if k == 1 { 1.0f32 } else { -1.0 };
        for (n, z, nach) in [(0, TUER_VORN, -1.0f32), (1, TUER_HINTEN, 1.0)] {
            // (at the seam behind only what the door reaches is cut: the front cut came first)
            let e = &naehte[k][n];
            if e.is_empty() {
                continue;
            }
            let g = e.len() as f32;
            let m = [0, 1].map(|i| e.iter().map(|x| x.p[i]).sum::<f32>() / g);
            let uv = [0, 1].map(|i| e.iter().map(|x| x.uv[i]).sum::<f32>() / g);
            let mitte = [m[0], m[1], z];
            let mut flaechen: Vec<[[f32; 3]; 3]> = e.chunks_exact(2).map(|w| [mitte, w[0].p, w[1].p]).collect();
            flaechen.push([mitte, [TUER_WAND[0] * s, TUER_UNTEN, z], [TUER_WAND[1] * s, TUER_UNTEN, z]]);
            for f in &flaechen {
                wanne.platte(f, [0.0, 0.0, nach], uv);
                blatt[k].platte(f, [0.0, 0.0, -nach], uv);
            }
        }
        let uv = naehte[k][0].first().map_or([0.0; 2], |e| e.uv);
        let [a, b] = TUER_WAND.map(|x| x * s);
        let schwelle = [[a, TUER_UNTEN, TUER_VORN], [b, TUER_UNTEN, TUER_VORN], [b, TUER_UNTEN, TUER_HINTEN], [a, TUER_UNTEN, TUER_HINTEN]];
        wanne.platte(&schwelle, [0.0, 1.0, 0.0], uv);
        blatt[k].platte(&schwelle, [0.0, -1.0, 0.0], uv);
    }
    let [a, b] = blatt;
    Ok((wanne.mesh(r)?, [a.mesh(r)?, b.mesh(r)?]))
}

/// a rear door (0 right, 1 left) turned about its hinge, in the car's model frame; `offen` 0 .. 1
pub fn tuer_dreh(k: usize, offen: f64) -> Iso {
    let s = if k == 1 { 1.0 } else { -1.0 };
    let band = Vec3::new(s * TUER_WAND[1] as f64, 0.0, TUER_VORN as f64);
    Iso::at(band).mul(&Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::Y, -s * offen * TUER_WEIT * core::f64::consts::PI / 180.0))).mul(&Iso::at(-band))
}
