// bild_verkehr -- (wave 5) the traffic and the tram in the scene (szene.rs)
//
//   Stand    what a tick shows of them: taken from the game after each tick (von), between two ticks for a frame (zwischen)
//   Teile    their models on the GPU (fuhrpark.rs) and their instances; setzen puts them where a Stand says, once a frame
//
// Everything is shown one tick late, where it was when the tick began: the figure moves before the bodies do (spiel.rs, the order of a
// tick), so after a tick it stands on the tram as the tick found it; drawn with the tram's new place it would lag up to 12 cm
// behind the floor it stands on.

use alloc::string::String;
use alloc::vec::Vec;

use anim::Pose;
use game2_core::bahn::Bahn;
use game2_core::daten::Daten;
use game2_core::gang::{Gang, GangDaten, Gangwerk};
use game2_core::spiel::{Spiel, DT};
use game2_core::verkehr::{Lage, Sorte};
use game_render3d::SkinnedFigure;
use physics::math::{atan2, clamp};
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, MaterialId, MeshData, MeshId, Renderer, Scene};

use crate::fuhrpark::{transform, um, Gefaehrt, Haut, Lader, Modell, Vorrat};
use crate::welt::Welt;

/// the horse's gaits (content/fahrzeuge/pferd_gang.jfs, the format of the figure's)
const PFERD_GANG: &str = include_str!("../content/fahrzeuge/pferd_gang.jfs");

/// the tram as a tick shows it
#[derive(Clone, Copy, Debug)]
pub struct BahnBild {
    pub lage: Iso,
    /// the wheels' turn (radians)
    pub rad: f64,
    /// how far the gates are open, [left, right] on the way to the castle
    pub gitter: [f64; 2],
    /// the driver's way through the car (1: the platform towards the castle, -1: the other)
    pub platz: f64,
    /// the trolley pole's turn about its foot (0: trailing to the station, pi: to the castle) and how far it is pulled down
    pub stange: f64,
    pub gesenkt: f64,
    pub zum_schloss: bool,
    /// (wave 5, part 2) the player drives: then no other driver stands there.  The cranks' turn (degrees): controller and brake of the
    /// platform towards the castle, of the other
    pub spieler: bool,
    pub hebel: [f64; 4],
}

/// the cranks as they are built, in the hands of the timetable's driver (hebel.jfs, bau)
const HEBEL_BAU: [f64; 2] = [35.0, 2.0];
/// ... and at the platform where nobody drives while the player does (schicht.rs: off, the brake on)
const HEBEL_RUHE: [f64; 2] = [0.0, 60.0];

/// a vehicle of the traffic as a tick shows it
#[derive(Clone, Copy, Debug)]
pub struct WagenBild {
    pub nr: u32,
    pub sorte: Sorte,
    pub farbe: u8,
    pub lage: Lage,
    /// the way it has gone (its wheels, its horse's steps), its speed
    pub weg: f64,
    pub v: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub bahn: Option<BahnBild>,
    pub wagen: Vec<WagenBild>,
}

fn bahn_bild(b: &Bahn, hebel: Option<[f64; 2]>) -> BahnBild {
    let m = &b.masse;
    let lage = b.lage(b.s_vor);
    // the pole: while the car runs its wheel lies on the wire over the rails behind it; at an end it is pulled down and swung round
    let pi = core::f64::consts::PI;
    let reich = physics::math::sqrt((m.stange[1] * m.stange[1] - (m.draht - m.stange[0]) * (m.draht - m.stange[0])).max(1.0));
    let am_draht = |zum_schloss: bool| {
        let s = if zum_schloss { b.s_vor + reich } else { b.s_vor - reich };
        let (p, _) = b.linie.weg.bei(s);
        // (the wire rises and falls with the rails: where the slope changes the car stands otherwise under it than on the flat)
        let q = lage.inverse_transform_point(Vec3::new(p[0], b.linie.hoch(s) + m.draht, p[1]));
        let hoch = atan2(q.y - m.stange[0], physics::math::sqrt(q.x * q.x + q.z * q.z));
        // (the model's pole trails to -z: turned by g it points to (-sin g, -cos g))
        (atan2(-q.x, -q.z), atan2(m.draht - m.stange[0], reich) - hoch)
    };
    let (stange, gesenkt) = if b.stange <= 0.0 {
        am_draht(false)
    } else if b.stange >= 1.0 {
        am_draht(true)
    } else {
        // (down in the first and up in the last tenth of the swing)
        let k = b.stange;
        (pi * k, 0.16 * (clamp(k / 0.1, 0.0, 1.0)).min(clamp((1.0 - k) / 0.1, 0.0, 1.0)))
    };
    BahnBild { lage, rad: b.s_vor / m.rad, gitter: b.gitter, platz: b.platz, stange, gesenkt, zum_schloss: b.richtung > 0, spieler: hebel.is_some(), hebel: {
        let (v, h) = match hebel {
            None => (HEBEL_BAU, HEBEL_BAU),
            Some(x) if b.platz > 0.0 => (x, HEBEL_RUHE),
            Some(x) => (HEBEL_RUHE, x),
        };
        [v[0], v[1], h[0], h[1]]
    } }
}

fn misch(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// two placements mixed (the second when they are far apart: a load, a vehicle gone and another come)
fn misch_iso(a: &Iso, b: &Iso, k: f64) -> Iso {
    if (a.pos - b.pos).length() > 3.0 { *b } else { Iso::new(a.pos.lerp(b.pos, k), game::nlerp(a.rot, b.rot, k)) }
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let Some(l) = &s.leben else { return Stand::default() };
        let wagen = l.verkehr.wagen.iter().map(|f| WagenBild { nr: f.nr, sorte: f.sorte, farbe: f.farbe, lage: f.lage_vor(), weg: f.weg, v: f.v }).collect();
        let hebel = s.fahrten.as_ref().map(|f| &f.schicht).filter(|x| x.dran() && l.bahn.fahrer == game2_core::bahn::Fahrer::Spieler).map(|x| x.hebel);
        Stand { bahn: Some(bahn_bild(&l.bahn, hebel)), wagen }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        let bahn = match (&a.bahn, &b.bahn) {
            (Some(x), Some(y)) if (x.lage.pos - y.lage.pos).length() < 3.0 => Some(BahnBild {
                lage: misch_iso(&x.lage, &y.lage, k),
                rad: misch(x.rad, y.rad, k),
                gitter: [misch(x.gitter[0], y.gitter[0], k), misch(x.gitter[1], y.gitter[1], k)],
                platz: misch(x.platz, y.platz, k),
                stange: x.stange + game::camera::wrap_angle(y.stange - x.stange) * k,
                gesenkt: misch(x.gesenkt, y.gesenkt, k),
                zum_schloss: y.zum_schloss,
                spieler: y.spieler,
                hebel: core::array::from_fn(|i| if x.spieler == y.spieler && (x.hebel[i] - y.hebel[i]).abs() < 12.0 { misch(x.hebel[i], y.hebel[i], k) } else { y.hebel[i] }),
            }),
            (_, y) => *y,
        };
        let wagen = b
            .wagen
            .iter()
            .map(|y| match a.wagen.iter().find(|x| x.nr == y.nr && x.sorte == y.sorte) {
                Some(x) if (x.lage.wagen.pos - y.lage.wagen.pos).length() < 3.0 => WagenBild {
                    lage: Lage {
                        wagen: misch_iso(&x.lage.wagen, &y.lage.wagen, k),
                        lenkung: misch(x.lage.lenkung, y.lage.lenkung, k),
                        pferd: misch_iso(&x.lage.pferd, &y.lage.pferd, k),
                    },
                    weg: misch(x.weg, y.weg, k),
                    v: misch(x.v, y.v, k),
                    ..*y
                },
                _ => *y,
            })
            .collect();
        Stand { bahn, wagen }
    }
}

/// the tram's model: which part moves how
fn bahn_gruppe(name: &str) -> Option<&'static str> {
    const G: [&str; 13] = ["hebel v fahr", "hebel v brems", "hebel h fahr", "hebel h brems", "radsatz v", "radsatz h", "gitter vl", "gitter vr", "gitter hl", "gitter hr", "stange", "tafel schloss", "tafel bahnhof"];
    // (whole words: the rails with the straps are the "stangen", they do not turn with the pole)
    Some(G.iter().find(|g| name.strip_prefix(**g).is_some_and(|r| r.is_empty() || r.starts_with(' '))).copied().unwrap_or("wagen"))
}

/// a vehicle's parts: what moves how
fn wagen_gruppe(name: &str) -> Option<&'static str> {
    // the cars: each wheel for itself (the front ones steer)
    for (e, g) in [(" vl", "rad vl"), (" vr", "rad vr"), (" hl", "rad hl"), (" hr", "rad hr")] {
        if name.ends_with(e) && ["reifen", "felge", "speichen", "nabe"].iter().any(|p| name.starts_with(p)) {
            return Some(g);
        }
    }
    // the carriages: the wheels in pairs, the fore-carriage
    const G: [&str; 3] = ["radsatz v", "radsatz h", "vorderwagen"];
    Some(G.iter().find(|g| name.starts_with(**g)).copied().unwrap_or("wagen"))
}

/// the colours (sRGB) the vehicles' neutral lacquer gets, by the vehicle's number of its colour
const FARBEN_TOURER: [u32; 4] = [0x2b3f5c, 0x5e211c, 0x55583a, 0x8c7a55];
const FARBEN_LIEFER: [u32; 4] = [0xd8cda8, 0x2f5a48, 0x7c3022, 0xc29a44];
const FARBEN_DROSCHKE: [u32; 4] = [0x20242c, 0x431d1a, 0x21382b, 0x2a2420];
/// the horses: bay, dark brown, chestnut, brown (times their coat)
const FELLE: [[f32; 3]; 4] = [[1.0, 1.0, 1.0], [0.36, 0.34, 0.36], [1.25, 0.95, 0.72], [0.66, 0.60, 0.58]];

fn linear(c: u32) -> f32 {
    // (the sRGB curve: x^2.4 as a product of square roots and powers near enough for a colour)
    let x = c as f64 / 255.0;
    if x <= 0.04045 {
        return (x / 12.92) as f32;
    }
    let b = (x + 0.055) / 1.055;
    let w = physics::math::sqrt(b);
    // b^2.4 = b^2 * b^0.4; b^0.4 between b^0.5 and b^0.25
    let q = physics::math::sqrt(w);
    (b * b * (0.6 * w + 0.4 * q) * 0.985) as f32
}

/// the tint that makes the neutral lacquer (#c9c8c4) this colour
fn tint(farbe: u32) -> [f32; 3] {
    let n = [0xc9u32, 0xc8, 0xc4];
    [16, 8, 0].map(|s| (farbe >> s) & 255).iter().zip(n).map(|(&c, n)| linear(c) / linear(n)).enumerate().fold([0.0; 3], |mut a, (i, v)| {
        a[i] = v;
        a
    })
}

/// where a driver sits or stands in his vehicle's frame, a coachman's hands on the reins in his own (fahrer_bau.jfs, gespann_bau.jfs)
const BOCK: Vec3 = Vec3::new(0.0, 0.86, 0.62);
const BRETT: Vec3 = Vec3::new(0.0, 0.80, 0.07);
const HAND: Vec3 = Vec3::new(0.085, 0.723, 0.345);
/// on the horse: the ring of the bit (moves with its head), the ring on the harness' saddle the reins run through (pferd_bau.jfs ORTE)
const TRENSE: Vec3 = Vec3::new(0.0715, 1.385, 1.262);
const LEINENRING: Vec3 = Vec3::new(0.098, 1.545, 0.145);
/// and the one at the side of its collar (else the rein would go through the neck)
const KUMMETRING: Vec3 = Vec3::new(0.221, 1.450, 0.525);

/// the traffic's models by their names in content/modelle.txt, in the order they are read
const VERKEHR: [&str; 8] = ["tourer", "lieferwagen", "droschke", "karren_faesser", "karren_saecke", "autofahrer", "kutscher", "pferd"];

/// what the traffic is drawn with: the models of each kind (a cart has two loads), their drivers, the horse
struct VerkehrTeile {
    /// the materials of each model's document (the document itself is gone: it held its textures)
    docs: Vec<Vec<gltf::Material>>,
    /// per kind its models (index into `docs` and the model)
    arten: [Vec<(usize, Modell)>; 4],
    fahrer: Option<(usize, Modell)>,
    kutscher: Option<(usize, Modell)>,
    pferd: Option<(usize, Haut, Gang, [Vec<f64>; 2])>,
    /// a rod along +y, 1 m long: a piece of a rein
    leine: Option<(MeshId, MaterialId)>,
    /// the vehicles that were made: shown for a number, or free for the next of their kind and colour
    wagen: Vec<Eintrag>,
}

struct Eintrag {
    nr: Option<u32>,
    sorte: Sorte,
    farbe: u8,
    modell: usize,
    teile: Gefaehrt,
    fahrer: Option<Gefaehrt>,
    pferd: Option<Pferd>,
}

struct Pferd {
    fig: SkinnedFigure,
    gang: Gangwerk,
    /// the way at the last frame (the steps follow the way)
    weg: f64,
    pose: Pose,
    tmp: [Pose; 2],
    model: Vec<anim::Transform>,
    leinen: Vec<InstanceId>,
}

struct BahnTeile {
    modell: Modell,
    wagen: Gefaehrt,
    fahrer: Option<(Modell, Gefaehrt)>,
}

pub struct Teile {
    vorrat: Vorrat,
    bahn: Option<BahnTeile>,
    verkehr: VerkehrTeile,
    masse: game2_core::bahn::Masse,
}

impl Teile {
    /// the vehicles of the traffic and the tram (the baked world only: the replica draws none).  A world baked before they were
    /// listed in modelle.txt has none of them: they are not drawn then
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt) -> Result<Teile, String> {
        let e = |x: gpu::GpuError| alloc::format!("Verkehr: {x}");
        let t0 = plat::time_us();
        let mut v = Vorrat::default();
        // (the files beside each other on threads, taken in this order)
        type G = crate::fuhrpark::Gruppierung;
        let gr = |f: fn(&str) -> Option<&'static str>| -> G { alloc::sync::Arc::new(move |n: &str| f(n).map(alloc::string::String::from)) };
        let (mann, bahn_g, wagen_g) = (gr(|_| Some("mann")), gr(bahn_gruppe), gr(wagen_gruppe));
        let mut l = Lader::neu(
            [("bahn", Some(bahn_g)), ("wagenfuehrer", Some(mann.clone()))].into_iter().chain(VERKEHR.iter().map(|n| (*n, if *n == "pferd" { None } else if matches!(*n, "autofahrer" | "kutscher") { Some(mann.clone()) } else { Some(wagen_g.clone()) }))).map(|(n, g)| (welt.modell_ordner(n), g)).collect(),
        );
        let (b, w) = (l.naechstes()?, l.naechstes()?);
        let mut bahn = None;
        if let Some(f) = b {
            let modell = Modell::neu(r, &mut v, &f)?;
            let wagen = Gefaehrt::neu(s, &modell, &mut |k| v.stoff(r, &f.doc.materials[k], [1.0; 3])).map_err(e)?;
            let mut fahrer = None;
            if let Some(f) = w {
                let m = Modell::neu(r, &mut v, &f)?;
                let g = Gefaehrt::neu(s, &m, &mut |k| v.stoff(r, &f.doc.materials[k], [1.0; 3])).map_err(e)?;
                fahrer = Some((m, g));
            }
            bahn = Some(BahnTeile { modell, wagen, fahrer });
        }
        let verkehr = VerkehrTeile::neu(r, &mut v, &mut l)?;
        // (the measurement and the pictures say what the models take)
        if crate::flag("--bench") || crate::flag("--verkehr-bilder") {
            crate::out(&alloc::format!("  Verkehr: {:.1} MB Texturen, {} Dreiecke in voller Feinheit, in {:.1} s geladen\n", v.texel as f64 / 1e6, v.dreiecke, (plat::time_us() - t0) as f64 / 1e6));
        }
        Ok(Teile { vorrat: v, bahn, verkehr, masse: game2_core::bahn::Masse::eingebaut()? })
    }

    /// `takt`: the game's time in ticks, between two ticks a fraction (what moves by itself follows it: wheels, gaits)
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, st: &Stand, takt: f64) -> gpu::Result<()> {
        self.verkehr.setzen(r, s, &mut self.vorrat, &st.wagen, takt)?;
        if let Some(t) = &mut self.bahn {
            match &st.bahn {
                Some(b) => bahn_setzen(s, t, b, &self.masse)?,
                None => {
                    t.wagen.weg(s)?;
                    if let Some((_, g)) = &mut t.fahrer {
                        g.weg(s)?;
                    }
                }
            }
        }
        Ok(())
    }
}

fn bahn_setzen(s: &mut Scene, t: &mut BahnTeile, b: &BahnBild, m: &game2_core::bahn::Masse) -> gpu::Result<()> {
    let eins = [1.0f32; 3];
    let a = 0.5 * m.radstand;
    t.wagen.setzen(s, &t.modell, &mut |g| {
        let rad = |z: f64| b.lage.mul(&um(Vec3::new(0.0, m.rad, z), Quat::from_axis_angle(Vec3::X, b.rad)));
        // a gate folds towards the saloon: its scissors shrink along z about the post there
        let gitter = |auf: f64, vorn: bool| {
            let z = if vorn { m.einstieg[0] + 0.03 } else { -m.einstieg[0] - 0.03 };
            let k = 1.0 - 0.84 * auf;
            (b.lage.mul(&Iso::at(Vec3::new(0.0, 0.0, z * (1.0 - k)))), [1.0, 1.0, k as f32])
        };
        // a crank about its shaft (bahn_bau.jfs: over the controller's and the brake's column; the other platform is the same turned round)
        let hebel = |k: usize| {
            let r = if k < 2 { 1.0 } else { -1.0 };
            let (c, dreh) = if k % 2 == 0 { ([0.5 * (m.schalter[0] + m.schalter[2]), 0.5 * (m.schalter[1] + m.schalter[3])], -(b.hebel[k] - HEBEL_BAU[0])) } else { ([0.5 * (m.bremse[0] + m.bremse[2]), 0.5 * (m.bremse[1] + m.bremse[3])], b.hebel[k] - HEBEL_BAU[1]) };
            (b.lage.mul(&um(Vec3::new(c[0] * r, 0.0, c[1] * r), Quat::from_axis_angle(Vec3::Y, dreh * core::f64::consts::PI / 180.0))), eins)
        };
        Some(match g {
            "hebel v fahr" => hebel(0),
            "hebel v brems" => hebel(1),
            "hebel h fahr" => hebel(2),
            "hebel h brems" => hebel(3),
            "radsatz v" => (rad(a), eins),
            "radsatz h" => (rad(-a), eins),
            "gitter vl" => gitter(b.gitter[0], true),
            "gitter hl" => gitter(b.gitter[0], false),
            "gitter vr" => gitter(b.gitter[1], true),
            "gitter hr" => gitter(b.gitter[1], false),
            "stange" => {
                let q = Quat::from_axis_angle(Vec3::Y, b.stange).mul(Quat::from_axis_angle(Vec3::X, -b.gesenkt));
                (b.lage.mul(&um(Vec3::new(0.0, m.stange[0], 0.0), q)), eins)
            }
            "tafel schloss" if !b.zum_schloss => return None,
            "tafel bahnhof" if b.zum_schloss => return None,
            _ => (b.lage, eins),
        })
    })?;
    // the driver: at the controls of the end he drives from; on his way through the car he walks from one to the other
    if let Some((fm, fg)) = &mut t.fahrer {
        let p = clamp(b.platz, -1.0, 1.0);
        let z = m.fahrer[1] * p;
        // (the saloon's floor is 26 cm higher)
        let hoch = clamp((m.kasten + 0.35 - z.abs()) / 0.35, 0.0, 1.0);
        let y = m.perron + (m.boden - m.perron) * hoch;
        // (he faces the way he drives, and the way he walks)
        let vorn = if p.abs() >= 1.0 { p > 0.0 } else { !b.zum_schloss };
        let dreh = Quat::from_axis_angle(Vec3::Y, if vorn { 0.0 } else { core::f64::consts::PI });
        let wo = b.lage.mul(&Iso::new(Vec3::new(m.fahrer[0] * p, y, z), dreh));
        // (the player drives: his own figure stands there)
        fg.setzen(s, fm, &mut |_| (!b.spieler).then_some((wo, eins)))?;
    }
    Ok(())
}

impl VerkehrTeile {
    /// from the files in the order of VERKEHR
    fn neu(r: &mut Renderer, v: &mut Vorrat, l: &mut Lader) -> Result<VerkehrTeile, String> {
        let mut t = VerkehrTeile { docs: Vec::new(), arten: [Vec::new(), Vec::new(), Vec::new(), Vec::new()], fahrer: None, kutscher: None, pferd: None, leine: None, wagen: Vec::new() };
        for name in VERKEHR {
            let Some(f) = l.naechstes()? else { continue };
            t.docs.push(f.doc.materials.clone());
            let k = t.docs.len() - 1;
            if name != "pferd" {
                let m = Modell::neu(r, v, &f)?;
                match name {
                    "tourer" => t.arten[0].push((k, m)),
                    "lieferwagen" => t.arten[1].push((k, m)),
                    "droschke" => t.arten[2].push((k, m)),
                    "autofahrer" => t.fahrer = Some((k, m)),
                    "kutscher" => t.kutscher = Some((k, m)),
                    _ => t.arten[3].push((k, m)),
                }
                continue;
            }
            let haut = Haut::neu(r, v, &f)?;
            let gd = GangDaten::lesen(PFERD_GANG)?;
            let gang = Gang::neu(&gd, &haut.rig.skeleton)?;
            // how high the ground lies in the horse's frame at each key of the walk and the trot
            let d = Daten::lesen(PFERD_GANG).map_err(|e| alloc::format!("pferd_gang.jfs: {e}"))?;
            let boden = |c: &str| -> Vec<f64> { d.get("clips").and_then(|x| x.get(c)).and_then(|x| x.get("boden")).and_then(|x| x.liste()).map(|l| l.iter().filter_map(|z| z.zahl()).collect()).unwrap_or_default() };
            t.pferd = Some((k, haut, gang, [boden("gehen"), boden("laufen")]));
            // the reins: a thin rod of the harness' leather
            let e = |x: gpu::GpuError| alloc::format!("Leinen: {x}");
            let c = geom::cylinder(0.0055, 1.0, 5).map_err(|e| alloc::format!("{e:?}"))?;
            let mesh = r.add_mesh(&MeshData { positions: &c.positions_f32(), normals: &c.normals_f32(), uvs: &c.uvs_f32(), indices: &c.indices }).map_err(e)?;
            if let Some(m) = f.doc.materials.iter().find(|m| m.name == "leder_schwarz") {
                t.leine = Some((mesh, v.stoff(r, m, [1.0; 3]).map_err(e)?));
            }
        }
        Ok(t)
    }

    /// a vehicle's entry: the one that shows it, a free one of its kind, or a new one
    fn eintrag(&mut self, r: &mut Renderer, s: &mut Scene, v: &mut Vorrat, w: &WagenBild) -> gpu::Result<Option<usize>> {
        if let Some(k) = self.wagen.iter().position(|e| e.nr == Some(w.nr) && e.sorte == w.sorte && e.farbe == w.farbe) {
            return Ok(Some(k));
        }
        if let Some(k) = self.wagen.iter().position(|e| e.nr.is_none() && e.sorte == w.sorte && e.farbe == w.farbe) {
            self.wagen[k].nr = Some(w.nr);
            if let Some(p) = &mut self.wagen[k].pferd {
                (p.gang, p.weg) = (Gangwerk::default(), w.weg);
            }
            return Ok(Some(k));
        }
        let art = Sorte::ALLE.iter().position(|x| *x == w.sorte).unwrap_or(0);
        if self.arten[art].is_empty() {
            return Ok(None);
        }
        let modell = w.farbe as usize % self.arten[art].len();
        let f = w.farbe as usize % 4;
        let lack = match w.sorte {
            Sorte::Tourer => tint(FARBEN_TOURER[f]),
            Sorte::Lieferwagen => tint(FARBEN_LIEFER[f]),
            _ => tint(FARBEN_DROSCHKE[f]),
        };
        let (dk, m) = &self.arten[art][modell];
        let doc = &self.docs[*dk];
        let teile = Gefaehrt::neu(s, m, &mut |k| v.stoff(r, &doc[k], if doc[k].name == "lack_farbe" { lack } else { [1.0; 3] }))?;
        let wer = if w.sorte.pferd() { &self.kutscher } else { &self.fahrer };
        let fahrer = match wer {
            Some((dk, m)) => {
                let doc = &self.docs[*dk];
                Some(Gefaehrt::neu(s, m, &mut |k| v.stoff(r, &doc[k], [1.0; 3]))?)
            }
            None => None,
        };
        let pferd = match (&self.pferd, &self.leine) {
            (Some((dk, haut, _, _)), Some((mesh, stoff))) if w.sorte.pferd() => {
                let doc = &self.docs[*dk];
                let fell = FELLE[(w.nr as usize * 7 + 3 * f) % 4];
                let fig = haut.tier(r, s, &mut |r, k| v.stoff(r, &doc[k], if doc[k].name == "fell" { fell } else { [1.0; 3] }))?;
                let sk = &haut.rig.skeleton;
                let mut leinen = Vec::new();
                for _ in 0..6 {
                    leinen.push(s.add(Instance { mesh: *mesh, material: *stoff, transform: transform(&Iso::at(Vec3::new(0.0, -60.0, 0.0)), [1.0; 3]) })?);
                }
                Some(Pferd { fig, gang: Gangwerk::default(), weg: w.weg, pose: sk.rest_pose(), tmp: [sk.rest_pose(), sk.rest_pose()], model: Vec::new(), leinen })
            }
            _ => None,
        };
        self.wagen.push(Eintrag { nr: Some(w.nr), sorte: w.sorte, farbe: w.farbe, modell, teile, fahrer, pferd });
        Ok(Some(self.wagen.len() - 1))
    }

    fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, v: &mut Vorrat, wagen: &[WagenBild], takt: f64) -> gpu::Result<()> {
        // the ones that are gone: out of sight, free for the next
        for e in &mut self.wagen {
            if e.nr.is_some_and(|n| !wagen.iter().any(|w| w.nr == n && w.sorte == e.sorte && w.farbe == e.farbe)) {
                e.nr = None;
                e.teile.weg(s)?;
                if let Some(f) = &mut e.fahrer {
                    f.weg(s)?;
                }
                if let Some(p) = &mut e.pferd {
                    p.fig.update(s, &game::Transform::at(Vec3::new(0.0, -60.0, 0.0)), &p.model)?;
                    for &l in &p.leinen {
                        s.set_transform(l, &transform(&Iso::at(Vec3::new(0.0, -60.0, 0.0)), [1.0; 3]))?;
                    }
                }
            }
        }
        let eins = [1.0f32; 3];
        for w in wagen {
            let Some(k) = self.eintrag(r, s, v, w)? else { continue };
            let art = Sorte::ALLE.iter().position(|x| *x == w.sorte).unwrap_or(0);
            let e = &mut self.wagen[k];
            let l = w.lage;
            let (_, m) = &self.arten[art][e.modell];
            // (no `%` on floats: the library has no fmod)
            let rollen = |r: f64| {
                let u = w.weg / (r * core::f64::consts::TAU);
                Quat::from_axis_angle(Vec3::X, (u - anim::floor(u)) * core::f64::consts::TAU)
            };
            let lenken = Quat::from_axis_angle(Vec3::Y, l.lenkung);
            e.teile.setzen(s, m, &mut |g| {
                // (a car's wheel: its hub in the model, the front ones turned by the steering)
                let rad = |x: f64, z: f64, lenkt: bool| {
                    let q = if lenkt { lenken.mul(rollen(0.43)) } else { rollen(0.43) };
                    l.wagen.mul(&um(Vec3::new(x, 0.43, z), q))
                };
                let vorn = l.wagen.mul(&um(Vec3::new(0.0, 0.0, 0.80), lenken));
                Some((
                    match (g, w.sorte) {
                        ("rad vl", _) => rad(0.69, 1.45, true),
                        ("rad vr", _) => rad(-0.69, 1.45, true),
                        ("rad hl", _) => rad(0.69, -1.45, false),
                        ("rad hr", _) => rad(-0.69, -1.45, false),
                        ("vorderwagen", _) => vorn,
                        ("radsatz v", _) => vorn.mul(&um(Vec3::new(0.0, 0.40, 0.80), rollen(0.40))),
                        ("radsatz h", Sorte::Droschke) => l.wagen.mul(&um(Vec3::new(0.0, 0.50, -0.80), rollen(0.50))),
                        ("radsatz h", _) => l.wagen.mul(&um(Vec3::new(0.0, 0.62, 0.0), rollen(0.62))),
                        _ => l.wagen,
                    },
                    eins,
                ))
            })?;
            let platz = match w.sorte {
                Sorte::Droschke => BOCK,
                Sorte::Karren => BRETT,
                _ => Vec3::ZERO,
            };
            let sitz = l.wagen.mul(&Iso::at(platz));
            let wer = if w.sorte.pferd() { &self.kutscher } else { &self.fahrer };
            if let (Some(f), Some((_, m))) = (&mut e.fahrer, wer) {
                f.setzen(s, m, &mut |_| Some((sitz, eins)))?;
            }
            if let (Some(p), Some((_, haut, gang, boden))) = (&mut e.pferd, &self.pferd) {
                // the steps follow the way it goes, the gait its speed
                let g = &mut p.gang;
                let dw = (w.weg - p.weg).clamp(0.0, 1.0);
                p.weg = w.weg;
                g.tempo += (w.v - g.tempo) * 0.12;
                let (a, b) = (gang.tempo[1], gang.tempo[2]);
                let u = clamp((g.tempo - a) / (b - a), 0.0, 1.0);
                let schritt = gang.schritt[0] + (gang.schritt[1] - gang.schritt[0]) * u;
                g.phase += dw / schritt;
                g.phase -= anim::floor(g.phase);
                let d = gang.clips[0].duration();
                let zeit = takt * DT + w.nr as f64 * 1.7;
                g.zeit = zeit - anim::floor(zeit / d) * d;
                let sk = &haut.rig.skeleton;
                let _ = g.pose(gang, sk, &mut p.pose, &mut p.tmp);
                sk.model(&p.pose, &mut p.model);
                // (the legs were computed for a body that sinks by what `boden` says)
                let gew = g.gewichte(gang);
                let tief = |k: usize| -> f64 {
                    let b = &boden[k];
                    if b.is_empty() {
                        return 0.0;
                    }
                    let x = g.phase * b.len() as f64;
                    let i = x as usize % b.len();
                    b[i] + (b[(i + 1) % b.len()] - b[i]) * (x - anim::floor(x))
                };
                let h = gew[1] * tief(0) + gew[2] * tief(1);
                let ort = l.pferd.mul(&Iso::at(Vec3::new(0.0, -h, 0.0)));
                let place = game::Transform::new(ort.pos, ort.rot.mul(haut.rig.base.rot));
                p.fig.update(s, &place, &p.model)?;
                // the reins: from the hands through the rings on the saddle to the bit
                let kopf = sk.find("kopf").and_then(|i| p.model.get(i).copied());
                let ruhe = Vec3::new(0.0, 1.80, 0.95);
                for (i, sx) in [1.0, -1.0].into_iter().enumerate() {
                    let seite = |q: Vec3| Vec3::new(q.x * sx, q.y, q.z);
                    let hand = sitz.transform_point(seite(HAND));
                    let ring = ort.transform_point(seite(LEINENRING));
                    let kummet = ort.transform_point(seite(KUMMETRING));
                    let maul = match kopf {
                        Some(k) => ort.transform_point(k.transform_point(seite(TRENSE) - ruhe)),
                        None => ring,
                    };
                    for (j, (von, nach)) in [(hand, ring), (ring, kummet), (kummet, maul)].into_iter().enumerate() {
                        let d = nach - von;
                        let lang = d.length().max(1e-3);
                        let q = Quat::from_rotation_arc(Vec3::Y, d * (1.0 / lang));
                        s.set_transform(p.leinen[3 * i + j], &transform(&Iso::new(von, q), [1.0, lang as f32, 1.0]))?;
                    }
                }
            }
        }
        Ok(())
    }
}
