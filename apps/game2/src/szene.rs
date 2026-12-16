// szene -- what game 2 draws: render3d in a ui.gpu_view (or offscreen for the pictures, the tests and the measurement) in
// the picture of style 1 (the style sample's light, sky light, soft shadows, ambient occlusion, HDR with exposure, bloom,
// grade: modeltool's sample_look.rs, at the GPU's Quality), morning or evening
//
//   Bild          what a frame shows, from the game's state (the window interpolates between two ticks): the camera, the
//                 figure (its place, its yaw, its gait), the people, the car (its chassis and wheels), the door's opening
//   Szene         the GpuContent: the market's cells through lib/game's Streamer and game_render3d's CellScene (the Streamer
//                 lives here; the window takes its events for the game's collision, streamen()), the shop door's two leaves
//                 found among the cell's instances (by orte.jfs' box of the leaves) and turned about their hinges, the
//                 workshop's furniture and its lamps, the figure and the people skinned on the GPU (lib/anim's pose of
//                 gang.rs; the people's vests in their own colour), the car (its body with the chassis, each wheel by the
//                 vehicle's wheel placement, the steering wheel turned about its axis), while driving the figure seated at
//                 the wheel (S18: game2_core fahrer.rs, its hands following the rim), a ground plate beyond the quarter
//   (before wave 5, S33) beobachten, nachsehen, uebernehmen: a world baked anew while the game plays in it (frisch.rs)
//   zellen_laden  every cell's collision at once into a Simulation (the tests, the pictures)
//
// The model's frames: the car's glTF looks along +z with its origin on the ground between the axles, the chassis of
// lib/physics along -z with its centre AUTO_HOCH above the ground: the body is chassis * T(0, -AUTO_HOCH, 0) * R_y(180);
// a wheel's mesh (its hub at h in the model, the axle along x) is wheel * R_y(180) * T(-h); the steering wheel is body *
// T(c) * R(axis, turn) * T(-c) about its centre c (fahrer.jfs), the seated figure body * T(the root's place in the car).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use anim::{Pose, Rig};
use game::camera::View;
use game::cellfile::{cell_path, CellData};
use game::cells::{Cell, CellEvent, CellId, Grid, Origin, StreamParams, Streamer};
use game::worldstate::WorldChange;
use game::Loading;
use game2_core::fahrer::{Fahrer, FahrerDaten};
use game2_core::gang::{Gang, GangDaten, Gangwerk};
use game2_core::orte::Orte;
use game2_core::spiel::{AUTO_HOCH, RAD_ACHSE, RAD_RADIUS, RAD_SPUR};
use game2_core::welt::{self, Zellkoerper};
use game_render3d::cells::CellScene;
use game_render3d::{skin_bones, SkinnedFigure, SkinnedPart};
use gpu::{ColorAttachment, CommandEncoder, DepthAttachment, Device, GpuError, Level, SubmitId};
use physics::{Iso, Quat, Simulation, Vec3};
use render3d::{Antialias, AutoExposure, Grade, Instance, InstanceId, Light, LightKind, Lut, Material, MaterialDesc, MaterialId, MeshData, Quality, Renderer, RendererDesc, Scene, Shadows, SkyLight,
               Sun, TextureData, TextureRef, Tonemap, Transform};

use crate::frisch::{Beobachter, TuerBau};
use crate::welt::{Innen, Welt};

/// every cell of the world's pack read, decoded and its collision put into the simulation without the door's leaves ->
/// the triangles taken out.  (Before wave 5, S22: in a world of the whole town the cells around the quarter, where the
/// play goes: Welt::zellen_im_viertel; in the quarter's world that is each of its cells)
pub fn zellen_laden(w: &Welt, sim: &mut Simulation, o: &Orte) -> Result<usize, String> {
    let ohne = [o.werkstatt.tuer_kasten()];
    let mut zk = Zellkoerper::neu();
    for pc in w.zellen_im_viertel(o) {
        let p = format!("{}/{}", w.zellen(), cell_path(pc.id));
        let t0 = plat::time_us();
        let b = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?;
        let d = CellData::decode(&b).map_err(|e| format!("{p}: {e:?}"))?;
        let t1 = plat::time_us();
        let roh = d.clone();
        let c = Cell::build(d, b.len()).map_err(|e| format!("{p}: {e:?}"))?;
        let t2 = plat::time_us();
        if welt::betroffen(&c, &ohne) {
            let (bodies, weg) = welt::bodies_ohne(&roh, &ohne);
            zk.weg += weg;
            zk.zeigen(pc.id, &bodies, sim);
        } else {
            zk.zeigen(pc.id, &c.bodies, sim);
        }
        let t3 = plat::time_us();
        if crate::flag("--zeiten") {
            crate::out(&format!("  Zelle {:?}: lesen {} ms, Kollision {} ms, in die Welt {} ms\n", pc.id, (t1 - t0) / 1000, (t2 - t1) / 1000, (t3 - t2) / 1000));
        }
    }
    Ok(zk.weg)
}

/// how cells and textures load: on threads in the window; in a script's run (headless: its clock is virtual, `wait` does
/// not wait for threads) and offscreen in each update, up to 40 ms of work a frame, so they come in a fixed number of frames
pub fn laden() -> Loading {
    if crate::flag("--script") || crate::flag("--bilder") || crate::flag("--bankbilder") || crate::flag("--verkehr-bilder") || crate::flag("--leute-bilder") || crate::flag("--ruhe") || crate::flag("--bench") || crate::flag("--test") || crate::flag("--check") {
        Loading::Frames { budget_us: 40_000 }
    } else {
        Loading::default_for_target()
    }
}

/// (after wave 4, the frame times) at most about this many bytes of textures go up a frame while cells stream in (CellScene's
/// budget of wave 4b; one texture always goes): the window's frames while the quarter loads around the figure.  1.5 MB is
/// about one texture of 1024 texels in BC7 with its levels; wave 4b measured its worst frame over the style sample 51.2 ms
/// without, 5.8 to 15.6 ms with it and the arrays reserved (game2 --bench, "Laden", measures it here)
pub const TEXTUR_BUDGET: u64 = 1_500_000;

/// (S19) the ambient occlusion at half resolution; `--ao-voll` draws it at full resolution as until S19 (game2 --bench and
/// --bilder before and after; --bench-teil vergleich compares both in one run)
pub fn ao_halb() -> bool {
    !crate::flag("--ao-voll")
}

/// (before wave 5, S22) at most about this many bytes of meshes go up a frame (CellScene::set_mesh_bytes_per_update; one mesh
/// always goes): a dense cell of the town is up to 160 MB of vertices and indices, which took 107 to 770 ms in one frame; a
/// MB costs 0.6 to 0.8 ms, so 4 MB about 3 ms, and such a cell is up in 40 frames (flights over the town, before wave 5);
/// with the textures' budget (Szene::budget)
pub const MESH_BUDGET: u64 = 4_000_000;

/// (before wave 5, S22) the renderer's mesh pools get room for this many of the world's largest cells first (the streamer
/// held up to 28 cells of the whole town at once, loading within 260 m and dropping beyond 380 m; the quarter has 4)
pub const ZELLEN_RESERVIERT: usize = 28;

/// (before wave 5, S31) a cell that failed to load (its file not readable at the moment: plat::read_file gives None when the
/// memory for it is not there) is read again this many updates (frames) later, about a second
pub const WIEDERHOLEN: u32 = 60;

/// (S31) the band of the levels' cross-fade (Scene::set_lod_fade; modeltool's comparisons took 0.15): a world with levels
/// (welt.py --stadt) changes them in the dither of wave 4b, not at once
pub const STUFEN_BAND: f32 = 0.15;

/// (S31) the detail levels' bias (Scene::set_lod_bias): the levels are baked for an error of a pixel at a mesh's nearest point
/// (modeltool --stufen); `--stufen-faktor K` takes K instead (0.5: two pixels, the measurement compares)
pub const STUFEN_FAKTOR: f32 = 1.0;

/// (S31) the cross-fade's band: `--stufen-band B` instead of STUFEN_BAND (0: the levels switch at once; the measurement
/// compares)
pub fn stufen_band() -> f32 {
    crate::arg("--stufen-band").and_then(|v| v.parse::<f32>().ok()).filter(|k| k.is_finite() && *k >= 0.0).unwrap_or(STUFEN_BAND)
}

/// (S31) `--ohne-stufen`: a world with levels of detail drawn without them (the measurement compares)
pub fn stufen_an(welt: &Welt) -> bool {
    welt.stufen && !crate::flag("--ohne-stufen")
}

pub fn stufen_faktor() -> f32 {
    crate::arg("--stufen-faktor").and_then(|v| v.parse::<f32>().ok()).filter(|k| k.is_finite() && *k > 0.0).unwrap_or(STUFEN_FAKTOR)
}

/// (S31) the CPU's copies of the cells' textures and meshes go once they are on the GPU (CellScene::set_free_uploaded,
/// release_meshes); `--behalten` keeps them as until S31 (the measurement compares)
pub fn freigeben() -> bool {
    !crate::flag("--behalten")
}

/// (2026-12-15) the cone of a workshop lamp's light (rad from straight down): full up to the first, nothing beyond the second
/// (the shade's rim), and what its white inside throws back down
const LAMPE_INNEN: f32 = 0.80;
const LAMPE_AUSSEN: f32 = 1.13;
const LAMPE_SCHIRM: f32 = 1.5;
/// the light that comes back from below: how far under the bulb it sits, its share of the lamp's
const LAMPE_TIEFER: f64 = 0.9;
const LAMPE_BODEN: f32 = 0.28;

/// the time of day
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tageszeit {
    Morgen,
    Abend,
}

/// the light of a time of day (modeltool's sample_look.rs: the style sample's, accepted by the user)
#[derive(Clone, Copy, Debug)]
pub struct Licht {
    pub sonne: [f64; 3],
    pub farbe: [f32; 3],
    pub himmel: [f32; 3],
    pub boden: [f32; 3],
    pub glanz: [f32; 3],
    pub klar: [f32; 4],
    pub schluessel: f32,
    pub waerme: f32,
}

pub fn licht(t: Tageszeit) -> Licht {
    match t {
        // a summer morning: the sun from the south-east, 33 degrees up (the market's north side in the sun)
        Tageszeit::Morgen => Licht {
            sonne: [0.5, 0.55, 0.67],
            farbe: [3.3, 3.1, 2.8],
            himmel: [0.22, 0.27, 0.37],
            boden: [0.14, 0.12, 0.10],
            glanz: [0.07, 0.05, 0.035],
            klar: [0.45, 0.62, 0.86, 1.0],
            schluessel: 0.3,
            waerme: 0.06,
        },
        // low evening light from the west, 12 degrees up, orange
        Tageszeit::Abend => Licht {
            sonne: [-0.75, 0.21, 0.62],
            farbe: [3.2, 1.95, 1.0],
            himmel: [0.13, 0.14, 0.21],
            boden: [0.10, 0.08, 0.06],
            glanz: [0.10, 0.06, 0.03],
            klar: [0.42, 0.38, 0.46, 1.0],
            schluessel: 0.26,
            waerme: 0.12,
        },
    }
}

fn norm(v: [f64; 3]) -> [f64; 3] {
    let l = physics::math::sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// (2026-12-16, the calm picture) the anti-aliasing: the GPU's (over time on those that can afford it, FXAA on the weak ones),
/// or what `--kanten zeitlich|fxaa|aus` asks for
pub fn kantenglaettung(q: Option<&Quality>) -> Antialias {
    match crate::arg("--kanten").as_deref() {
        Some("zeitlich") => Antialias::Temporal,
        Some("fxaa") => Antialias::Fxaa,
        Some("aus") => Antialias::None,
        _ => q.map_or(Antialias::Fxaa, |q| q.antialias),
    }
}

/// (2026-12-16) the settings of the anti-aliasing over time: render3d's; for trials `--zeitlich "name=value,.."` (still, moving, clamp,
/// sharpness, mip_bias, filter, phases)
pub fn zeitlich() -> render3d::Temporal {
    zeitlich_aus(&crate::arg("--zeitlich").unwrap_or_default())
}

pub fn zeitlich_aus(text: &str) -> render3d::Temporal {
    let mut t = render3d::Temporal::new();
    for p in text.split(',') {
        if let Some((n, v)) = p.split_once('=').and_then(|(n, v)| Some((n, v.parse::<f32>().ok()?))) {
            match n {
                "still" => t.still = v as u32,
                "moving" => t.moving = v as u32,
                "phases" => t.phases = v as u32,
                "clamp" => t.clamp = v,
                "sharpness" => t.sharpness = v,
                "mip_bias" => t.mip_bias = v,
                "filter" => t.filter = v,
                _ => {}
            }
        }
    }
    t
}

/// (2026-12-16) the samples along slanted textures: the GPU's, or `--anisotropie N` (1: trilinear, as before)
pub fn anisotropie(q: Option<&Quality>) -> u16 {
    crate::arg("--anisotropie").and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=16).contains(n)).unwrap_or_else(|| q.map_or(1, |q| q.anisotropy))
}

/// the picture of style 1 at the GPU's Quality: sun with soft shadows over the cascades, sky light, ambient occlusion,
/// HDR with automatic exposure, bloom, a gentle grade, FXAA.  (After wave 4, the frame times) the cascades test their casters
/// against the view swept toward the sun (wave 4b, Scene::set_shadow_casters: exact, the same picture; game2 --bench
/// --bench-teil vergleich measures it on the scripted play).  (S19, before wave 5) the ambient occlusion at half resolution
/// (AoSettings::half: the scripted play's GPU 5.24 -> 4.36 ms in the median, 6.71 -> 5.78 in the 95th percentile on the RTX
/// 2070 SUPER; in the pictures a little softer only along thin bars, window sashes); the four cascades stay
pub fn einstellen(s: &mut Scene, q: &Quality, l: &Licht) -> gpu::Result<()> {
    s.set_sun(&Sun { direction: norm(l.sonne), color: l.farbe, ambient: [0.0; 3] });
    let base = q.shadows.unwrap_or(Shadows::for_level(Level::Voll));
    s.set_shadows(Some(&Shadows { distance: 60.0, split: 0.75, reach: 120.0, ..base }))?;
    s.set_shadow_casters(true);
    let mut sl = SkyLight::new(l.himmel, l.boden);
    sl.glow = l.glanz;
    s.set_sky_light(Some(&sl))?;
    s.set_soft_shadows(q.soft_shadows.as_ref())?;
    let ao = q.ao.map(|mut a| {
        a.radius = 1.2;
        a.strength = 1.3;
        a.half = ao_halb();
        a
    });
    s.set_ao(ao.as_ref())?;
    s.set_tonemap(Tonemap::Neutral);
    s.set_exposure(1.0);
    // (2026-12-16) over time where the GPU can (render3d's Temporal: the cross-fades' dots, the noise of shadows and occlusion
    // settle with the edges), the normal maps' far levels with the roughness of what they leave out
    s.set_antialias(kantenglaettung(Some(q)));
    s.set_temporal(&zeitlich())?;
    s.set_normal_spread(true);
    let bloom = q.bloom.map(|mut b| {
        b.strength = 0.12;
        b.threshold = 1.0;
        b.knee = 0.5;
        b
    });
    s.set_bloom(bloom.as_ref())?;
    let mut a = AutoExposure::new(l.schluessel);
    a.min = 0.7;
    a.max = 2.2;
    s.set_auto_exposure(Some(&a))?;
    let mut g = Grade::NEUTRAL;
    g.lift = [0.005, 0.004, 0.0];
    g.saturation = 1.1;
    g.contrast = 1.1;
    g.warmth = l.waerme;
    s.set_grading(Some(&g.lut(Lut::SIZE)?))?;
    Ok(())
}

/// a figure on the screen: where its feet are, where it faces, its gait
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figurbild {
    pub ort: Vec3,
    pub gier: f64,
    pub gang: Gangwerk,
}

/// what a frame shows
#[derive(Clone, Debug)]
pub struct Bild {
    pub ansicht: View,
    /// the vertical field of view (radians)
    pub fov: f64,
    /// the figure (None while it drives, and while the camera's eye is so near it that it would look into it)
    pub figur: Option<Figurbild>,
    pub leute: Vec<Figurbild>,
    pub auto: Iso,
    pub raeder: [Iso; 4],
    /// (S18) the figure sits at the wheel (it drives)
    pub faehrt: bool,
    /// the steering wheel's turn: -1 full right .. 1 full left (game2_core spiel.rs: Wagen::lenkrad)
    pub lenkrad: f64,
    pub tuer: f64,
    pub zeit: Tageszeit,
    /// (wave 5) the traffic, the tram, the people
    pub leben: LebenBild,
}

/// (wave 5) the town's life as a tick shows it
#[derive(Clone, Debug, Default)]
pub struct LebenBild {
    /// the game's time in ticks (between two ticks a fraction)
    pub takt: f64,
    pub verkehr: crate::bild_verkehr::Stand,
    pub leute: crate::bild_leute::Stand,
    /// the workshop's bench
    pub bank: crate::bild_bank::Stand,
}

impl LebenBild {
    pub fn von(s: &game2_core::spiel::Spiel) -> LebenBild {
        LebenBild { takt: s.takt as f64, verkehr: crate::bild_verkehr::Stand::von(s), leute: crate::bild_leute::Stand::von(s), bank: crate::bild_bank::Stand::von(s) }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &LebenBild, b: &LebenBild, k: f64) -> LebenBild {
        LebenBild {
            takt: a.takt + (b.takt - a.takt) * k,
            verkehr: crate::bild_verkehr::Stand::zwischen(&a.verkehr, &b.verkehr, k),
            leute: crate::bild_leute::Stand::zwischen(&a.leute, &b.leute, k),
            bank: crate::bild_bank::Stand::zwischen(&a.bank, &b.bank, k),
        }
    }
}

impl Bild {
    pub fn neu(o: &Orte) -> Bild {
        let s = o.start;
        let a = game2_core::spiel::auto_iso(o.auto.ort, o.auto.gier);
        Bild {
            ansicht: View { eye: s.ort + Vec3::new(0.0, 2.5, 3.0), forward: Vec3::new(0.0, 0.0, -1.0), up: Vec3::Y },
            fov: FELD,
            figur: Some(Figurbild { ort: s.ort, gier: s.gier, gang: Gangwerk::default() }),
            leute: o.leute.iter().map(|p| Figurbild { ort: p.ort.ort, gier: p.ort.gier, gang: Gangwerk::default() }).collect(),
            auto: a,
            raeder: [a; 4],
            faehrt: false,
            lenkrad: 0.0,
            tuer: 0.0,
            zeit: Tageszeit::Morgen,
            leben: LebenBild::default(),
        }
    }
}

/// the state of a tick that the frames interpolate between
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub figur: Vec3,
    pub gier: f64,
    pub auge: Vec3,
    pub blick: Vec3,
    pub hoch: Vec3,
    pub auto: Iso,
    pub raeder: [Iso; 4],
    pub lenkrad: f64,
    pub tuer: f64,
    /// (S36) what the camera turns about and its arm: the window turns the view with the mouse between two ticks
    pub ziel: Vec3,
    pub arm: f64,
    /// (wave 5) the field of view: the bench has its own
    pub feld: f64,
    /// (wave 5) the camera is over the bench: the figure behind it is not in the picture
    pub am_werk: bool,
}

/// the vertical field of view of the game (radians)
pub const FELD: f64 = 55.0 * core::f64::consts::PI / 180.0;

impl Moment {
    pub fn von(s: &game2_core::spiel::Spiel) -> Moment {
        let v = s.ansicht();
        let l = s.auto_lage();
        let mut raeder = [l; 4];
        if let Some(f) = s.sim.vehicle(s.wagen.fahrzeug) {
            for (k, r) in raeder.iter_mut().enumerate() {
                if let Some(i) = f.wheel_iso(k, &l) {
                    *r = i;
                }
            }
        }
        Moment { ziel: s.kamera.target, arm: s.kamera_abstand, figur: s.figur.position, gier: s.gier, auge: v.eye, blick: v.forward, hoch: v.up, auto: l, raeder, lenkrad: s.wagen.lenkrad, tuer: s.tuer.auf, feld: s.blickfeld(FELD), am_werk: s.werkbank.as_ref().is_some_and(|b| b.blende > 0.25) }
    }
}

fn lerp_iso(a: &Iso, b: &Iso, k: f64) -> Iso {
    Iso::new(a.pos.lerp(b.pos, k), game::nlerp(a.rot, b.rot, k))
}

impl Bild {
    /// the picture between two ticks' states (k: 0 the first, 1 the second); the gaits stepped by the caller
    pub fn setzen(&mut self, s: &game2_core::spiel::Spiel, a: &Moment, b: &Moment, k: f64, gang: Gangwerk, leute: &[Gangwerk]) {
        let eye = a.auge.lerp(b.auge, k);
        let fwd = a.blick.lerp(b.blick, k).normalize_or_zero();
        self.ansicht = View { eye, forward: if fwd == Vec3::ZERO { b.blick } else { fwd }, up: b.hoch };
        let gier = a.gier + game::camera::wrap_angle(b.gier - a.gier) * k;
        self.fov = a.feld + (b.feld - a.feld) * k;
        self.figur = (s.modus == game2_core::spiel::Modus::ZuFuss && !s.kamera_nah && !b.am_werk).then_some(Figurbild { ort: a.figur.lerp(b.figur, k), gier, gang });
        self.faehrt = s.modus == game2_core::spiel::Modus::ImAuto;
        self.lenkrad = a.lenkrad + (b.lenkrad - a.lenkrad) * k;
        for (i, p) in s.leute.iter().enumerate() {
            if let (Some(g), Some(fb)) = (leute.get(i), self.leute.get_mut(i)) {
                *fb = Figurbild { ort: p.ort, gier: p.gier, gang: *g };
            }
        }
        self.auto = lerp_iso(&a.auto, &b.auto, k);
        for w in 0..4 {
            self.raeder[w] = lerp_iso(&a.raeder[w], &b.raeder[w], k);
        }
        self.tuer = a.tuer + (b.tuer - a.tuer) * k;
    }
}

/// what the scene did
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub frames: u64,
    pub cells: u32,
    pub waiting: u32,
    /// the door's leaves found in its cell
    pub tuer_teile: u32,
    /// the last frame: textures and cells put up, their triangles (CellScene's updates of that frame added up)
    pub textures_up: u32,
    pub cells_up: u32,
    pub triangles_up: u64,
    /// (before wave 5, S31) the bytes of meshes the CPU let go so far (CellScene::release_meshes)
    pub freigegeben: u64,
}

/// one skinned figure on the GPU with its pose
struct Figur3 {
    fig: SkinnedFigure,
    pose: Pose,
    tmp: [Pose; 2],
    model: Vec<anim::Transform>,
}

/// a part of the car: its instance, the wheel it turns with (None: the body), the placement in its frame
struct AutoTeil {
    inst: InstanceId,
    rad: Option<usize>,
    /// (S18) the steering wheel: turned about its centre by the wheel's turn (lokal is then its node's placement in the
    /// model)
    lenkrad: bool,
    lokal: Iso,
    /// its scale in the model
    skala: [f32; 3],
}

/// the skinned figures and their gait
struct Figuren {
    rig: Rig,
    gang: Gang,
    /// (S18) the seated poses at the wheel
    fahrer: Fahrer,
    spieler: Figur3,
    leute: Vec<Figur3>,
}

struct Gpu {
    r: Renderer,
    s: Scene,
    q: Quality,
    /// the cells (None in the replica)
    cells: Option<CellScene>,
    origin: Origin,
    /// the door's leaves among the cell's instances: instance, leaf, its placement shut
    tuer: Vec<(InstanceId, usize, Transform)>,
    tuer_zelle: CellId,
    /// ((before wave 5, S22) the first instance of the door's cell when the leaves were found: another one, the cell went
    /// and came again)
    tuer_von: Option<InstanceId>,
    figuren: Option<Figuren>,
    /// the replica: boxes for the figure and the people
    platzhalter: Option<(InstanceId, Vec<InstanceId>)>,
    auto: Vec<AutoTeil>,
    zeit: Option<Tageszeit>,
    /// (wave 5; None in the replica)
    verkehr: Option<crate::bild_verkehr::Teile>,
    stadtleute: Option<crate::bild_leute::Teile>,
    /// (None in the replica, and in a world baked without the devices)
    bank: Option<crate::bild_bank::Teile>,
    /// (2026-12-16) the GPU's time of the window's pictures: two stamps for each of MESSPLAETZE pictures that take turns (None: the
    /// GPU has none), per place the CPU's time of its picture while its stamps are not read
    uhr: Option<gpu::Timestamps>,
    laeuft: [Option<f64>; MESSPLAETZE],
    platz: usize,
}

/// (2026-12-16) the pictures whose GPU time may be on its way at once (more than the frames in flight)
const MESSPLAETZE: usize = 5;

/// what the next frame has to do with the cells
enum Posten {
    /// the streamer's
    Ereignis(CellEvent),
    /// (S33) a live cell's new data came: it takes the old one's place once it is on the GPU
    Tausch(CellId),
}

/// the scene (see the module header)
pub struct Szene {
    /// the baked world (None: the replica of game2_core's welt.rs, drawn as its boxes)
    pub welt: Option<Arc<Welt>>,
    pub orte: Arc<Orte>,
    pub streamer: Option<Streamer>,
    /// the replica's static boxes: centre, half size, rotation
    kisten: Vec<(Vec3, Vec3, Quat)>,
    pending: Vec<Posten>,
    /// (S33) looks for a new bake (`--beobachten`), the changes the scene has to take before anything pending, lines about them
    beobachter: Option<Beobachter>,
    neu: Vec<WorldChange>,
    zeilen: Vec<String>,
    /// (S33) a game takes the cells' collision from streamen's events (the menu's picture and the measurements take none)
    pub spielt: bool,
    /// (S33) the cells that reach the shop door (in the whole town two: its own and the one across the border, whose box reaches
    /// over it): their collisions being built, when to try again (updates; whether it is a swap), then what came out, for the
    /// game to take with the cell's Show
    bau: Vec<TuerBau>,
    bau_wieder: Vec<(CellId, u32, bool)>,
    tuer_koerper: Vec<(CellId, Vec<game::cells::CellBody>, usize)>,
    /// (S33) those of them the streamer holds, but the game's collision does not have yet
    tuer_fehlt: Vec<CellId>,
    pub bild: Bild,
    pub stats: Stats,
    innen: Option<Innen>,
    gd: GangDaten,
    /// (S18) the figure at the wheel: fahrer.jfs
    fd: FahrerDaten,
    /// the gait's clips without a skeleton: their lengths, speeds and strides (what a Gangwerk steps by)
    takt: Gang,
    /// how cells and textures load (laden(): threads in the window, in frames offscreen and in scripts)
    laden: Loading,
    /// the cells' textures go up within TEXTUR_BUDGET a frame ((before wave 5) their meshes within MESH_BUDGET) and the
    /// renderer's arrays are reserved for all of them first
    /// (false: as in wave 4a, every texture that is ready at once, the arrays growing as they come; game2 --bench compares)
    pub budget: bool,
    /// (wave 5) the tram and the vehicles loaded in any baked world, not only where the town's life is (their pictures and their test)
    pub fuhrpark: bool,
    gpu: Option<Gpu>,
    /// the last error of the GPU's side (the window shows it)
    pub fehler: Option<String>,
    /// (2026-12-16, takt.rs) when the window began the picture that is drawn next (us, plat::time_us), what the pictures since the last
    /// look cost: the CPU's time from there until they went to the GPU, the GPU's (us)
    pub begonnen: u64,
    pub kosten: Vec<(f64, f64)>,
    /// (2026-12-16) the last picture's eye and where it looked: a view that jumps starts the anti-aliasing over time anew
    auge: Option<(Vec3, Vec3)>,
}

/// the car model's frame in the chassis' (front +z, the origin on the ground between the axles; the chassis looks along -z
/// with its centre AUTO_HOCH above the ground)
pub fn auto_koerper() -> Iso {
    Iso::new(Vec3::new(0.0, -AUTO_HOCH, 0.0), Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI))
}

/// an Iso as render3d's Transform with a scale
fn transform(i: &Iso, scale: [f32; 3]) -> Transform {
    let q = i.rot;
    Transform { pos: i.pos.to_array(), rot: [q.x as f32, q.y as f32, q.z as f32, q.w as f32], scale }
}

/// a column-major matrix's translation, rotation and scale (glTF's TRS of a node's world matrix)
fn zerlegen(m: &[f64; 16]) -> (Iso, [f32; 3]) {
    let t = gltf::decompose(m);
    let r = t.rotation;
    (Iso::new(Vec3::new(t.translation[0], t.translation[1], t.translation[2]), Quat::new(r[0], r[1], r[2], r[3])), [t.scale[0] as f32, t.scale[1] as f32, t.scale[2] as f32])
}

/// sRGB to linear
pub fn linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { libm_pow((c + 0.055) / 1.055, 2.4) }
}

/// libm_pow for the other files
pub fn hoch(x: f32, y: f32) -> f32 {
    libm_pow(x, y)
}

/// x^y for x in (0, 1] (exp of y ln x through the integer powers and a series: no std; enough for a colour)
fn libm_pow(x: f32, y: f32) -> f32 {
    let (x, y) = (x as f64, y as f64);
    if x <= 0.0 {
        return 0.0;
    }
    // ln by halving into (0.5, 1], then the series of ln(1 + u)
    let mut m = x;
    let mut k = 0.0;
    while m < 0.5 {
        m *= 2.0;
        k += 1.0;
    }
    let u = (m - 1.0) / (m + 1.0);
    let mut s = 0.0;
    let mut p = u;
    let mut n = 1.0;
    for _ in 0..30 {
        s += p / n;
        p *= u * u;
        n += 2.0;
    }
    let ln = 2.0 * s - k * core::f64::consts::LN_2;
    let z = y * ln;
    // exp by the series after halving
    let mut e = 1.0;
    let mut t = 1.0;
    let zz = z / 64.0;
    for i in 1..30 {
        t *= zz / i as f64;
        e += t;
    }
    for _ in 0..6 {
        e *= e;
    }
    e as f32
}

/// a material of a glTF document as render3d::gltf::upload makes it (textures uploaded again), its base colour times `tint`
fn material_getoent(r: &mut Renderer, doc: &gltf::Document, mi: usize, tint: [f32; 3]) -> gpu::Result<MaterialId> {
    let m = &doc.materials[mi];
    let tex = |r: &mut Renderer, t: &Option<gltf::TextureRef>, srgb: bool| -> gpu::Result<Option<TextureRef>> {
        let Some(t) = t else { return Ok(None) };
        let Some(img) = doc.textures.get(t.texture).and_then(|x| x.image).and_then(|i| doc.images.get(i)) else { return Ok(None) };
        if img.width == 0 {
            return Ok(None);
        }
        let id = r.add_texture(&TextureData { width: img.width, height: img.height, rgba: &img.rgba, srgb, nearest: false })?;
        // (modeltool's textures repeat, trilinear)
        Ok(Some(TextureRef { texture: id, sampling: render3d::Sampling::LINEAR }))
    };
    let mut mat = Material::color(1.0, 1.0, 1.0);
    let c = m.base_color_factor;
    mat.base_color = [c[0] * tint[0], c[1] * tint[1], c[2] * tint[2], c[3]];
    mat.metallic = m.metallic_factor;
    mat.roughness = m.roughness_factor;
    mat.normal_scale = m.normal_scale;
    mat.occlusion_strength = m.occlusion_strength;
    mat.base_color_texture = tex(r, &m.base_color_texture, true)?;
    mat.metallic_roughness_texture = tex(r, &m.metallic_roughness_texture, false)?;
    mat.normal_texture = tex(r, &m.normal_texture, false)?;
    mat.occlusion_texture = tex(r, &m.occlusion_texture, false)?;
    let mut d = MaterialDesc::new(mat);
    d.double_sided = m.double_sided;
    r.add_material_desc(&d)
}

impl Szene {
    /// the scene of the baked world, or (None) of the replica with its boxes (static bodies of a Simulation in the layer
    /// EBENE_WELT: welt::nachbau)
    pub fn neu(welt: Option<Arc<Welt>>, orte: Arc<Orte>, nachbau: Option<&Simulation>) -> Result<Szene, String> {
        Szene::mit_laden(welt, orte, nachbau, laden())
    }

    /// the same with a way of loading of its own (game2 --bench: the window's threads offscreen)
    pub fn mit_laden(welt: Option<Arc<Welt>>, orte: Arc<Orte>, nachbau: Option<&Simulation>, laden: Loading) -> Result<Szene, String> {
        let gd = GangDaten::eingebaut()?;
        let fd = FahrerDaten::eingebaut()?;
        let (innen, streamer) = match &welt {
            Some(w) => {
                let params = StreamParams { load_radius: 260.0, unload_radius: 380.0, ..StreamParams::default() };
                let mut st = Streamer::new(&w.pack, &w.zellen(), params, laden);
                // ((before wave 5, S22) a dense cell's data freed on a worker, not in the frame that drops it: 35 ms)
                st.set_drop_off_thread(true);
                // ((S31) a cell whose file could not be read for a moment comes a second later, not only once it was out of
                // reach: a flight over the town lost every dense cell of its pass so)
                st.set_retry_failed(WIEDERHOLEN);
                (Some(Innen::aus(&w.werkstatt, &orte)?), Some(st))
            }
            None => (None, None),
        };
        let mut kisten = Vec::new();
        if let Some(sim) = nachbau {
            for (_, b) in sim.world().bodies() {
                if let (physics::Shape::Box { half }, true) = (&b.shape, b.layers == game2_core::welt::EBENE_WELT) {
                    kisten.push((b.iso.pos, *half, b.iso.rot));
                }
            }
        }
        let bild = Bild::neu(&orte);
        let leer = anim::Skeleton::new(vec![anim::Bone::new("root", None, anim::Transform::IDENTITY)]).map_err(|e| format!("{e:?}"))?;
        let takt = Gang::neu(&gd, &leer)?;
        Ok(Szene { welt, orte, streamer, kisten, pending: Vec::new(), beobachter: None, neu: Vec::new(), zeilen: Vec::new(), spielt: false, bau: Vec::new(), bau_wieder: Vec::new(), tuer_koerper: Vec::new(), tuer_fehlt: Vec::new(), bild, stats: Stats::default(), innen, gd, fd, takt, laden, budget: true, fuhrpark: false, gpu: None, fehler: None, begonnen: 0, kosten: Vec::new(), auge: None })
    }

    /// a run that draws only now and then (a script's, the pictures): cells and their textures come in at once
    fn sofort(&self) -> bool {
        !matches!(self.laden, Loading::Background)
    }

    /// the gait for stepping a Gangwerk
    pub fn gang_takt(&self) -> &Gang {
        &self.takt
    }

    /// what the workshop gives the game (its triangles, things, lamps): taken once
    pub fn innen(&mut self) -> Option<Innen> {
        self.innen.take()
    }

    /// load and drop cells around the focus -> what happened (the window puts their collision into the game; the scene
    /// shows them with the next frame)
    pub fn streamen(&mut self, fokus: Vec3) -> Vec<CellEvent> {
        let Some(st) = self.streamer.as_mut() else { return Vec::new() };
        let mut ev = st.update(&[fokus]);
        self.pending.extend(ev.iter().cloned().map(Posten::Ereignis));
        let mut neu = st.take_swapped();
        for (id, warum) in st.take_swap_failures() {
            self.zeilen.push(format!("Zelle {},{}: die neue Datei lässt sich nicht nehmen, die alte bleibt ({warum})", id.x, id.z));
        }
        // ((S33) a cell that reaches the shop door waits for its collision without the leaves; one that went meanwhile, or whose next
        // bake is on its way already, has nothing to wait for)
        let weg = |id: CellId| ev.contains(&CellEvent::Hide(id)) || st.is_swapping(id);
        self.bau.retain(|b| !weg(b.id));
        self.bau_wieder.retain(|b| !weg(b.0));
        self.tuer_fehlt.retain(|&id| !ev.contains(&CellEvent::Hide(id)));
        for (id, n, tausch) in core::mem::take(&mut self.bau_wieder) {
            match (n, tausch) {
                (0, true) => neu.push(id),
                (0, false) => self.tuer_bauen(id, false),
                _ => self.bau_wieder.push((id, n - 1, tausch)),
            }
        }
        if self.spielt {
            // (such a cell comes into reach, again or with a world loaded: the game has its collision once it is built)
            if !self.sofort() {
                let kommt: Vec<CellId> = ev.iter().filter_map(|e| if let CellEvent::Show(id) = e { Some(*id) } else { None }).filter(|&id| self.hat_tuer(id)).collect();
                ev.retain(|e| !matches!(e, CellEvent::Show(id) if kommt.contains(id)));
                for id in kommt {
                    self.tuer_bauen(id, false);
                }
            }
            let tauscht: Vec<CellId> = neu.iter().copied().filter(|&id| self.hat_tuer(id)).collect();
            neu.retain(|id| !tauscht.contains(id));
            for id in tauscht {
                self.tuer_bauen(id, true);
            }
        }
        let mut gebaut = Vec::new();
        self.bau.retain(|b| match b.nehmen() {
            Some(g) => {
                gebaut.push((b.id, b.tausch, g));
                false
            }
            None => true,
        });
        for (id, tausch, g) in gebaut {
            match g {
                // (the file is of the next bake already: its state comes within a look)
                None if self.beobachter.is_some() => self.bau_wieder.push((id, WIEDERHOLEN, tausch)),
                g => {
                    // (a file that cannot be read: the game takes the collision the cell came with, ereignisse)
                    self.tuer_koerper.retain(|t| t.0 != id);
                    self.tuer_koerper.extend(g.map(|(bodies, weg)| (id, bodies, weg)));
                    if tausch {
                        neu.push(id);
                    } else {
                        ev.push(CellEvent::Show(id));
                        self.tuer_fehlt.retain(|&x| x != id);
                    }
                }
            }
        }
        // ((S33) cells whose new data came: for the game's collision the old one goes and the new one comes, in one call (no tick
        // in between, so no hole under the figure or the car); the scene keeps the old picture until the new is ready)
        for id in neu {
            self.zeilen.push(format!("Zelle {},{}: frisch gebacken, getauscht", id.x, id.z));
            ev.push(CellEvent::Hide(id));
            ev.push(CellEvent::Show(id));
            self.pending.push(Posten::Tausch(id));
            self.tuer_fehlt.retain(|&x| x != id);
        }
        ev
    }

    /// (S33) the collision of the cell with the shop door begun; `tausch`: an old one stays in the game until it is there
    fn tuer_bauen(&mut self, id: CellId, tausch: bool) {
        let Some(w) = &self.welt else { return };
        let datei = self.beobachter.as_ref().and_then(|b| b.stand.cells.get(&id)).map(|c| c.file);
        // (one build per cell: the newest)
        self.bau.retain(|b| b.id != id);
        self.bau_wieder.retain(|b| b.0 != id);
        self.bau.push(TuerBau::neu(&w.zellen(), id, datei, [self.orte.werkstatt.tuer_kasten()], !self.sofort(), tausch));
        if !tausch && !self.tuer_fehlt.contains(&id) {
            self.tuer_fehlt.push(id);
        }
    }

    /// (S33) a game begins with the cells that are in: whether this one's collision comes with a later Show (the shop door's, built
    /// on its thread; bereit waits for it)
    pub fn tuer_holen(&mut self, id: CellId) -> bool {
        if self.sofort() || !self.hat_tuer(id) {
            return false;
        }
        // (one that is being built for a swap anyway is this game's too)
        if self.bau.iter().any(|b| b.tausch && b.id == id) || self.bau_wieder.iter().any(|b| b.2 && b.0 == id) {
            if !self.tuer_fehlt.contains(&id) {
                self.tuer_fehlt.push(id);
            }
        } else {
            self.tuer_bauen(id, false);
        }
        true
    }

    /// (S33) whether the cell's collision has the shop door's leaves in it (App2's zeige_zelle asks the same)
    fn hat_tuer(&self, id: CellId) -> bool {
        self.welt.as_ref().and_then(|w| w.pack.cell(id).map(|pc| (w.pack.cell_size, pc))).is_some_and(|(size, pc)| {
            let o = Grid::new(size).map_or([0.0; 3], |g| g.origin(id).to_array());
            game2_core::welt::betroffen_kasten(o, pc.bounds.0, pc.bounds.1, &[self.orte.werkstatt.tuer_kasten()])
        })
    }

    /// (S33) the collision that was built for the swap of this cell, once
    pub fn tuer_koerper(&mut self, id: CellId) -> Option<(Vec<game::cells::CellBody>, usize)> {
        let k = self.tuer_koerper.iter().position(|t| t.0 == id)?;
        let (_, bodies, weg) = self.tuer_koerper.swap_remove(k);
        Some((bodies, weg))
    }

    /// (S33) whether a cell still waits for its collision
    pub fn baut(&self) -> bool {
        !self.bau.is_empty() || !self.bau_wieder.is_empty()
    }

    /// (S33) from now on the world on the disk is watched (nachsehen), and no file of another bake is taken; Err: it cannot be
    pub fn beobachten(&mut self) -> Result<(), String> {
        let b = Beobachter::neu(self.welt.as_ref().ok_or("ohne gebackene Welt gibt es nichts zu beobachten")?)?;
        if let Some(st) = &mut self.streamer {
            st.set_state(&b.stand);
        }
        if let Some(c) = self.gpu.as_mut().and_then(|g| g.cells.as_mut()) {
            c.set_state(&b.stand);
        }
        self.beobachter = Some(b);
        Ok(())
    }

    /// (S33) a look at the disk: a new bake is taken over -> whether one was (`welt` is another one then)
    pub fn nachsehen(&mut self) -> bool {
        let (Some(b), Some(w)) = (self.beobachter.as_mut(), self.welt.as_ref()) else { return false };
        match b.nachsehen(&w.pack) {
            None => false,
            Some(Err(e)) => {
                self.zeilen.push(format!("die neu gebackene Welt lässt sich nicht nehmen, die alte bleibt: {e}"));
                false
            }
            Some(Ok(c)) => {
                self.zeilen.push(format!("die Welt ist neu gebacken: {} Zellen anders, {} neu, {} weg", c.changed.len(), c.added.len(), c.removed.len()));
                self.uebernehmen(c);
                true
            }
        }
    }

    /// (S33) the change of a new bake into the streamer, the scene (with its next frame) and `welt`
    pub fn uebernehmen(&mut self, c: WorldChange) {
        if let Some(st) = &mut self.streamer {
            st.replace_world(&c);
        }
        if let Some(w) = &self.welt {
            self.welt = Some(Arc::new(Welt { pack: c.pack.clone(), ..(**w).clone() }));
        }
        if self.gpu.is_some() {
            self.neu.push(c);
        }
    }

    /// (S33) the lines about new bakes since the last call
    pub fn zeilen(&mut self) -> Vec<String> {
        core::mem::take(&mut self.zeilen)
    }

    /// (S33) what the cells hold on the GPU: textures, materials, meshes (the tests count them over many swaps)
    pub fn gehalten(&self) -> (usize, usize, usize) {
        self.gpu.as_ref().and_then(|g| g.cells.as_ref()).map_or((0, 0, 0), |c| c.held())
    }

    /// (2026-12-15) the loading screen is up: cells, textures and meshes come as fast as they can, whatever a frame takes;
    /// false: within the budgets of a frame again
    pub fn schnell(&mut self, an: bool) {
        if let Some(st) = &mut self.streamer {
            let p = *st.params();
            let d = StreamParams::default();
            let (n, zeigen, dreiecke) = if an { (64, 64, u64::MAX) } else { (d.requests_per_update, d.shows_per_update, d.show_triangles) };
            st.set_params(StreamParams { requests_per_update: n, shows_per_update: zeigen, show_triangles: dreiecke, ..p });
        }
        if let (true, Some(c)) = (self.budget, self.gpu.as_mut().and_then(|g| g.cells.as_mut())) {
            c.set_bytes_per_update(if an { 64 * TEXTUR_BUDGET } else { TEXTUR_BUDGET });
            c.set_mesh_bytes_per_update(if an { 48 * MESH_BUDGET } else { MESH_BUDGET });
        }
    }

    /// (2026-12-15) how much of what is wanted around the focus is there: 0 .. 1 (half of it read, half of it in the picture)
    pub fn fortschritt(&self, fokus: Vec3) -> f64 {
        let (Some(st), Some(w)) = (self.streamer.as_ref(), self.welt.as_ref()) else { return 1.0 };
        let soll = st.grid().cells_within(fokus, st.params().load_radius).iter().filter(|&&id| w.pack.cell(id).is_some()).count().max(1) as f64;
        let da = st.live().len() as f64;
        if self.sofort() {
            return (da / soll).min(1.0);
        }
        (0.5 * da / soll + 0.5 * self.stats.cells as f64 / soll).min(1.0)
    }

    /// (2026-12-15) the game may begin: the cells around the focus have their collision and, where a GPU draws, everything in
    /// reach is in the picture (a script's run draws only for its shots: there the collision is enough)
    pub fn geladen(&self, fokus: Vec3) -> bool {
        self.bereit(fokus, 200.0) && (self.sofort() || self.streamer.is_none() || self.alles_da(fokus))
    }

    /// is everything around the focus shown (the replica always is), ((S33) and in the game's collision)
    pub fn bereit(&self, fokus: Vec3, r: f64) -> bool {
        self.streamer.as_ref().is_none_or(|s| s.ready_around(fokus, r) && self.tuer_fehlt.iter().all(|&id| s.grid().distance(id, fokus) > r))
    }

    /// (before wave 5, S22) the cells the streamer holds around the focus (in the quarter's world its four, in the whole town
    /// those within the load radius)
    pub fn zellen_geladen(&self) -> u32 {
        self.streamer.as_ref().map_or(0, |s| s.live().len() as u32)
    }

    /// (S22) everything the streamer wants around the focus is in the scene: nothing loading or waiting, the cells within
    /// 200 m shown, every live cell in the scene (the pictures, the tests, the measurement wait for it)
    pub fn alles_da(&self, fokus: Vec3) -> bool {
        let Some(st) = self.streamer.as_ref() else { return true };
        let s = st.stats();
        s.loading == 0 && s.ready == 0 && s.live > 0 && self.stats.waiting == 0 && self.stats.cells >= s.live && st.ready_around(fokus, 200.0)
    }

    /// the door's cell (where the leaves' instances are)
    fn tuer_zelle(&self) -> CellId {
        let (lo, hi) = self.orte.werkstatt.kasten_welt(&self.orte.werkstatt.tuer.kasten);
        let size = self.welt.as_ref().map_or(game::cells::CELL_SIZE, |w| w.pack.cell_size);
        Grid::new(size).map_or(CellId::new(0, 0), |g| g.cell_of((lo + hi) * 0.5))
    }

    fn baue(&self, dev: &Device) -> Result<Gpu, String> {
        let e = |w: &str, x: GpuError| format!("{w}: {x}");
        let mut desc = RendererDesc::new(ui::GPU_VIEW_FORMAT);
        desc.compressed_textures = true;
        let mut r = Renderer::new(dev, &desc).map_err(|x| e("Renderer", x))?;
        let mut s = Scene::new(&r).map_err(|x| e("Scene", x))?;
        let q = Quality::of(dev);
        r.set_anisotropy(anisotropie(Some(&q))).map_err(|x| e("Filterung", x))?;
        let w = &self.orte.werkstatt;
        // the ground beyond the quarter: a plate 30 cm under the pavement, 1.2 km around the quarter's middle ((before wave 5,
        // S22) in a world of the whole town 600 m beyond what its cells hold)
        let (gr, hx, hz) = match self.welt.as_ref().filter(|w| w.ganze_stadt(&self.orte)) {
            Some(w) => {
                let a = w.ausdehnung();
                (a, (0.5 * (a[2] - a[0]) + 600.0) as f32, (0.5 * (a[3] - a[1]) + 600.0) as f32)
            }
            None => (self.orte.grenze, 600.0f32, 600.0f32),
        };
        let boden = [[-hx, -0.3, -hz], [hx, -0.3, -hz], [hx, -0.3, hz], [-hx, -0.3, hz]];
        let gm = r.add_material(&Material::color(0.42, 0.40, 0.35)).map_err(|x| e("Boden", x))?;
        let gmesh = r.add_mesh(&MeshData { positions: &boden, normals: &[[0.0, 1.0, 0.0]; 4], uvs: &[[0.0, 0.0]; 4], indices: &[0, 2, 1, 0, 3, 2] }).map_err(|x| e("Boden", x))?;
        s.add(Instance { mesh: gmesh, material: gm, transform: Transform::at([0.5 * (gr[0] + gr[2]), 0.0, 0.5 * (gr[1] + gr[3])]) }).map_err(|x| e("Boden", x))?;
        let Some(welt) = self.welt.clone() else {
            // the replica: its boxes, the figure, the people and the car as boxes
            let wuerfel = geom_wuerfel();
            let wm = r.add_mesh(&MeshData { positions: &wuerfel.0, normals: &wuerfel.1, uvs: &wuerfel.2, indices: &wuerfel.3 }).map_err(|x| e("Kiste", x))?;
            let farben = [r.add_material(&Material::color(0.72, 0.66, 0.56)).map_err(|x| e("Kiste", x))?, r.add_material(&Material::color(0.55, 0.42, 0.30)).map_err(|x| e("Kiste", x))?];
            for (i, (c, h, q)) in self.kisten.iter().enumerate() {
                let t = transform(&Iso::new(*c, *q), [(2.0 * h.x) as f32, (2.0 * h.y) as f32, (2.0 * h.z) as f32]);
                s.add(Instance { mesh: wm, material: farben[i % 2], transform: t }).map_err(|x| e("Kiste", x))?;
            }
            let fm = r.add_material(&Material::color(0.2, 0.35, 0.6)).map_err(|x| e("Figur", x))?;
            let lm = r.add_material(&Material::color(0.5, 0.3, 0.25)).map_err(|x| e("Leute", x))?;
            let am = r.add_material(&Material::color(0.15, 0.25, 0.2)).map_err(|x| e("Auto", x))?;
            let fig = s.add(Instance { mesh: wm, material: fm, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Figur", x))?;
            let mut leute = Vec::new();
            for _ in &self.orte.leute {
                leute.push(s.add(Instance { mesh: wm, material: lm, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Leute", x))?);
            }
            let auto = vec![AutoTeil { inst: s.add(Instance { mesh: wm, material: am, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Auto", x))?, rad: None, lenkrad: false, lokal: Iso::IDENTITY, skala: [1.6, 1.0, 4.16] }];
            return Ok(Gpu { r, s, q, cells: None, origin: Origin::default(), tuer: Vec::new(), tuer_zelle: self.tuer_zelle(), tuer_von: None, figuren: None, platzhalter: Some((fig, leute)), auto, zeit: None, verkehr: None, stadtleute: None, bank: None, uhr: None, laeuft: [None; MESSPLAETZE], platz: 0 });
        };
        // the cells: every live one again (a new device)
        let mut cells = CellScene::new(&welt.pack, &welt.zellen(), self.laden, &r);
        // ((before wave 5, S22) the textures' files no cell needs freed on a worker)
        cells.set_drop_off_thread(true);
        // ((S33) no file of another bake)
        if let Some(b) = &self.beobachter {
            cells.set_state(&b.stand);
        }
        // ((S31) the CPU's copies go once on the GPU; a world with levels of detail draws them, cross-faded)
        cells.set_free_uploaded(freigeben());
        if stufen_an(&welt) {
            cells.set_lods(true);
            s.set_lod_fade(stufen_band());
            s.set_lod_bias(stufen_faktor());
        }
        if self.budget {
            // (the arrays at their full size at once instead of doubled and copied while the cells come; the bake's size)
            cells.set_bytes_per_update(TEXTUR_BUDGET);
            cells.set_mesh_bytes_per_update(MESH_BUDGET);
            // ((before wave 5, S22) the whole town has 361 textures, 505 MB in BC7: room for all of them too)
            cells.reserve_textures(&mut r, welt.tex).map_err(|x| e("Texturen", x))?;
            // ((S22) and room in the mesh pools for as many cells as the streamer holds at most (a doubling of a pool copies
            // all of it: 0.7 s at 1 GB); a device that refuses that much grows its pools as before)
            let _ = cells.reserve_meshes(&mut r, ZELLEN_RESERVIERT);
        }
        if let Some(st) = &self.streamer {
            // ((S33) one whose new data is on its way comes with it: what the streamer holds is of the pack before)
            for id in st.live().into_iter().filter(|&id| !st.is_swapping(id)) {
                if let Some(c) = st.cell(id) {
                    cells.show(id, c).map_err(|x| e("Zelle", x))?;
                }
            }
        }
        // the workshop's furniture where orte.jfs puts the house
        let imp = render3d::gltf::upload(&mut r, &welt.werkstatt, None).map_err(|x| e("Werkstatt", x))?;
        let wi = w.iso();
        for inst in &imp.instances {
            let t = inst.transform;
            let local = Iso::new(Vec3::new(t.pos[0], t.pos[1], t.pos[2]), Quat::new(t.rot[0] as f64, t.rot[1] as f64, t.rot[2] as f64, t.rot[3] as f64));
            let g = wi.mul(&local);
            s.add(Instance { mesh: inst.mesh, material: inst.material, transform: transform(&g, t.scale) }).map_err(|x| e("Werkstatt", x))?;
        }
        // the figure: its skin, the gait on its rig
        let fdoc = &welt.figur;
        let fimp = render3d::gltf::upload(&mut r, fdoc, None).map_err(|x| e("Figur", x))?;
        let skins = render3d::gltf::upload_skins(&mut r, fdoc, &fimp, None).map_err(|x| e("Figur", x))?;
        let rig = Rig::from_skin(fdoc, 0).map_err(|x| format!("Figur: {x:?}"))?;
        let gang = Gang::neu(&self.gd, &rig.skeleton)?;
        let fahrer = Fahrer::neu(&self.fd, &rig.skeleton)?;
        let bones = skin_bones(&rig, &fdoc.skins[0]);
        let ib = fdoc.skins[0].inverse_bind.clone();
        let mut parts: Vec<(usize, SkinnedPart)> = Vec::new();
        for n in &skins.nodes {
            for &(mesh, material) in &n.parts {
                parts.push((n.node, SkinnedPart { mesh, material }));
            }
        }
        let weste = fdoc.materials.iter().position(|m| m.name == "weste");
        let neu_figur = |r: &mut Renderer, s: &mut Scene, parts: Vec<SkinnedPart>| -> Result<Figur3, String> {
            let pose = rig.skeleton.rest_pose();
            let mut model = Vec::new();
            rig.skeleton.model(&pose, &mut model);
            let place = game::Transform::at(Vec3::ZERO);
            let fig = SkinnedFigure::add(r, s, parts, bones.clone(), ib.clone(), &place, &model).map_err(|x| format!("Figur: {x}"))?;
            Ok(Figur3 { fig, pose: rig.skeleton.rest_pose(), tmp: [rig.skeleton.rest_pose(), rig.skeleton.rest_pose()], model })
        };
        let spieler = neu_figur(&mut r, &mut s, parts.iter().map(|p| p.1).collect())?;
        let mut leute = Vec::new();
        for p in &self.orte.leute {
            // the vest in the person's colour (the wool's texture tinted: the colour over the style sample's)
            let mut ps: Vec<SkinnedPart> = parts.iter().map(|p| p.1).collect();
            if let Some(wm) = weste {
                let orig = [0x3d as f32 / 255.0, 0x3a as f32 / 255.0, 0x36 as f32 / 255.0];
                let tint = [0, 1, 2].map(|k| (linear(p.weste[k]) / linear(orig[k])).clamp(0.0, 4.0));
                let neu = material_getoent(&mut r, fdoc, wm, tint).map_err(|x| e("Weste", x))?;
                let alt = fimp.materials.get(wm).copied();
                for x in ps.iter_mut() {
                    if Some(x.material) == alt {
                        x.material = neu;
                    }
                }
            }
            leute.push(neu_figur(&mut r, &mut s, ps)?);
        }
        let figuren = Figuren { rig, gang, fahrer, spieler, leute };
        // the car: its body with the chassis, the wheels by their names' end (vl, vr, hl, hr: the vehicle's wheels 0 to 3)
        let adoc = &welt.auto;
        let aimp = render3d::gltf::upload(&mut r, adoc, None).map_err(|x| e("Auto", x))?;
        let dreh = Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI);
        let koerper = auto_koerper();
        let mut auto = Vec::new();
        for (i, inst) in adoc.instances(None).iter().zip(&aimp.instances) {
            let name = &adoc.nodes[i.node].name;
            let rad = ["vl", "vr", "hl", "hr"].iter().position(|k| name.ends_with(&format!(" {k}")) && ["reifen", "reifenband", "felge", "speichen", "nabe"].iter().any(|p| name.starts_with(p)));
            let (m, skala) = zerlegen(&i.world);
            let lenkrad = name == "lenkrad";
            let lokal = match rad {
                Some(k) => {
                    let (x, z) = ([RAD_SPUR, -RAD_SPUR, RAD_SPUR, -RAD_SPUR][k], [RAD_ACHSE, RAD_ACHSE, -RAD_ACHSE, -RAD_ACHSE][k]);
                    Iso::new(Vec3::ZERO, dreh).mul(&Iso::at(Vec3::new(-x, -RAD_RADIUS, -z))).mul(&m)
                }
                None if lenkrad => m,
                None => koerper.mul(&m),
            };
            let id = s.add(Instance { mesh: inst.mesh, material: inst.material, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Auto", x))?;
            auto.push(AutoTeil { inst: id, rad, lenkrad, lokal, skala });
        }
        // the lamps of the workshop.  ((2026-12-15, the user: the light goes through their shades) down out of the shade, a cone
        // from the bulb to its rim (20 cm wide, 9 cm under the bulb: 65 degrees), the part the enamel throws back added;
        // render3d's lights know no shadow)
        if let Some(innen) = &self.innen {
            let unten = [0.0, -1.0, 0.0];
            let lights: Vec<Light> = innen
                .lampen
                .iter()
                .flat_map(|p| {
                    let kegel = Light { kind: LightKind::Spot { inner: LAMPE_INNEN, outer: LAMPE_AUSSEN }, direction: unten, ..Light::point((*p - Vec3::new(0.0, 0.02, 0.0)).to_array(), w.licht_farbe, w.licht_staerke * LAMPE_SCHIRM, Some(w.licht_reichweite)) };
                    // (what the lit floor throws back into the room: a weak light below the lamp)
                    let boden = Light::point((*p - Vec3::new(0.0, LAMPE_TIEFER, 0.0)).to_array(), w.licht_farbe, w.licht_staerke * LAMPE_BODEN, Some(w.licht_reichweite));
                    [kegel, boden]
                })
                .collect();
            s.set_lights(&lights).map_err(|x| e("Licht", x))?;
        }
        // (wave 5) the town's life
        // (only where the town's life is: the quarter of the tests starts without loading them)
        let verkehr = if welt.ganze_stadt(&self.orte) && !crate::flag("--ohne-leben") || self.fuhrpark { Some(crate::bild_verkehr::Teile::neu(&mut r, &mut s, &welt)?) } else { None };
        let stadtleute = if welt.ganze_stadt(&self.orte) && !crate::flag("--ohne-leben") || self.fuhrpark { Some(crate::bild_leute::Teile::neu(&mut r, &mut s, &welt)?) } else { None };
        let bank = crate::bild_bank::Teile::neu(&mut r, &mut s, &welt)?;
        let origin = Origin::default();
        Ok(Gpu { r, s, q, cells: Some(cells), origin, tuer: Vec::new(), tuer_zelle: self.tuer_zelle(), tuer_von: None, figuren: Some(figuren), platzhalter: None, auto, zeit: None, verkehr, stadtleute, bank, uhr: dev.create_timestamps(2 * MESSPLAETZE as u32).ok(), laeuft: [None; MESSPLAETZE], platz: 0 })
    }

    /// everything into the scene for a frame of w x h
    pub fn prepare(&mut self, w: u32, h: u32) -> gpu::Result<()> {
        let sofort = self.sofort();
        let Some(g) = self.gpu.as_mut() else { return Ok(()) };
        // the cells
        if let (Some(cells), Some(st)) = (g.cells.as_mut(), self.streamer.as_ref()) {
            // ((S33) a new pack first: the streamer's cells have its numbers already.  A cell whose new data is on its way waits
            // for it)
            for c in self.neu.drain(..) {
                cells.replace_world(&c, &mut g.r, &mut g.s)?;
            }
            for p in self.pending.drain(..) {
                match p {
                    Posten::Ereignis(CellEvent::Show(id)) if st.is_swapping(id) => {}
                    Posten::Ereignis(ev) => cells.apply(&ev, st, &mut g.r, &mut g.s)?,
                    Posten::Tausch(id) => {
                        if let Some(c) = st.cell(id).filter(|_| !st.is_swapping(id)) {
                            cells.swap(id, c, &mut g.r, &mut g.s)?;
                        }
                    }
                }
            }
            let mut cs = cells.update(st, &mut g.r, &mut g.s)?;
            let (mut tex, mut zellen, mut dreiecke) = (cs.textures_up, cs.cells_up, cs.triangles_up);
            // (a script's headless run draws only for its shots, offscreen pictures want everything: there the cells that
            // wait for textures come in at once)
            let mut n = 0;
            while cs.waiting > 0 && sofort && n < 400 {
                cs = cells.update(st, &mut g.r, &mut g.s)?;
                tex += cs.textures_up;
                zellen += cs.cells_up;
                dreiecke += cs.triangles_up;
                n += 1;
            }
            self.stats.cells = cs.shown;
            self.stats.waiting = cs.waiting;
            (self.stats.textures_up, self.stats.cells_up, self.stats.triangles_up) = (tex, zellen, dreiecke);
        }
        // the light of the time of day
        if g.zeit != Some(self.bild.zeit) {
            einstellen(&mut g.s, &g.q, &licht(self.bild.zeit))?;
            g.zeit = Some(self.bild.zeit);
        }
        // the door's leaves: found once their cell is in the scene ((before wave 5, S22) in the whole town the cell goes when
        // the figure is far away, and its instances with it: then they are found again when it comes back)
        let gezeigt = g.cells.as_ref().is_some_and(|c| c.is_shown(g.tuer_zelle));
        let erste = g.cells.as_ref().and_then(|c| c.instances(g.tuer_zelle).first().copied());
        if !g.tuer.is_empty() && (!gezeigt || erste != g.tuer_von) {
            g.tuer.clear();
            self.stats.tuer_teile = 0;
        }
        // ((S31) once per showing of the cell, found or not: the search may read the cell's file)
        if g.tuer.is_empty() && gezeigt && erste != g.tuer_von {
            if let (Some(c), Some(cells)) = (self.streamer.as_ref().and_then(|st| st.cell(g.tuer_zelle)), g.cells.as_ref()) {
                let ws = &self.orte.werkstatt;
                let kasten = ws.tuer_kasten();
                let (lo, hi) = kasten.welt();
                let o = Vec3::from(c.data.origin());
                let ids = cells.instances(g.tuer_zelle);
                let mitte = 0.5 * (ws.tuer.fluegel[0].angel[0] + ws.tuer.fluegel[1].angel[0]);
                // ((S31) the streamer's copy of the meshes went (release_meshes) and the cell came into a new scene (a new
                // device): its file once more for the leaves)
                let kopie = if c.meshes_released() {
                    self.welt.as_ref().and_then(|w| plat::read_file(&format!("{}/{}", w.zellen(), cell_path(g.tuer_zelle)))).and_then(|b| CellData::decode(&b).ok()).map(|d| d.meshes)
                } else {
                    None
                };
                let meshes = kopie.as_deref().unwrap_or(&c.data.meshes[..]);
                for (k, inst) in c.data.instances.iter().enumerate() {
                    let Some(m) = meshes.get(inst.mesh as usize) else { continue };
                    // a part of the leaves: every corner of its mesh, placed, in the box of the house's frame (first the
                    // boxes around both in the town, to pass most of the cell's instances by quickly)
                    let rot = Quat::new(inst.rot[0] as f64, inst.rot[1] as f64, inst.rot[2] as f64, inst.rot[3] as f64);
                    let pos = o + Vec3::from(inst.pos);
                    let p = |v: &[f32; 3]| pos + rot.rotate(Vec3::new(v[0] as f64 * inst.scale[0] as f64, v[1] as f64 * inst.scale[1] as f64, v[2] as f64 * inst.scale[2] as f64));
                    let (a, b) = m.bounds();
                    let (mut ilo, mut ihi) = (Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY));
                    for e in 0..8 {
                        let q = p(&[if e & 1 == 0 { a[0] } else { b[0] }, if e & 2 == 0 { a[1] } else { b[1] }, if e & 4 == 0 { a[2] } else { b[2] }]);
                        ilo = ilo.min(q);
                        ihi = ihi.max(q);
                    }
                    if ilo.x > hi.x || ihi.x < lo.x || ilo.y > hi.y || ihi.y < lo.y || ilo.z > hi.z || ihi.z < lo.z {
                        continue;
                    }
                    if !m.positions.is_empty() && m.positions.iter().all(|v| kasten.innen(p(v), 1e-4)) {
                        let (pa, pb) = (p(&a), p(&b));
                        let hx = ws.haus((pa + pb) * 0.5).x;
                        let fl = if (hx < mitte) == (ws.tuer.fluegel[0].angel[0] < mitte) { 0 } else { 1 };
                        if let Some(&id) = ids.get(k) {
                            g.tuer.push((id, fl, g.s.transform(id)?));
                        }
                    }
                }
                self.stats.tuer_teile = g.tuer.len() as u32;
                g.tuer_von = erste;
            }
        }
        // ((S31) the meshes of the cells just put up leave the CPU, now that the door's leaves are found among them)
        if let (Some(cells), Some(st)) = (g.cells.as_mut(), self.streamer.as_mut()) {
            self.stats.freigegeben += cells.release_meshes(st);
        }
        for (id, fl, t0) in &g.tuer {
            let (angel, q) = game2_core::spiel::fluegel_drehung(&self.orte, *fl, self.bild.tuer);
            let p0 = Vec3::new(t0.pos[0], t0.pos[1], t0.pos[2]);
            let pos = angel + q.rotate(p0 - angel);
            let r0 = Quat::new(t0.rot[0] as f64, t0.rot[1] as f64, t0.rot[2] as f64, t0.rot[3] as f64);
            g.s.set_transform(*id, &transform(&Iso::new(pos, q.mul(r0)), t0.scale))?;
        }
        // the figures
        if let Some(fg) = g.figuren.as_mut() {
            let sk = &fg.rig.skeleton;
            let base = fg.rig.base;
            let setze = |f: &mut Figur3, fb: &Figurbild, s: &mut Scene, gang: &Gang| -> gpu::Result<()> {
                let hoch = fb.gang.pose(gang, sk, &mut f.pose, &mut f.tmp);
                sk.model(&f.pose, &mut f.model);
                let place = game::Transform::new(fb.ort + Vec3::new(0.0, hoch, 0.0), Quat::from_axis_angle(Vec3::Y, fb.gier + core::f64::consts::PI));
                let place = game::Transform::new(place.pos, place.rot.mul(base.rot));
                f.fig.update(s, &place, &f.model)
            };
            match &self.bild.figur {
                Some(fb) => setze(&mut fg.spieler, fb, &mut g.s, &fg.gang)?,
                None if self.bild.faehrt => {
                    // (S18) driving: the figure sits at the wheel, its hands where the steering wheel's turn puts them
                    let f = &mut fg.spieler;
                    fg.fahrer.pose(sk, self.bild.lenkrad * self.fd.bereich().1, &mut f.pose);
                    sk.model(&f.pose, &mut f.model);
                    let place = self.bild.auto.mul(&auto_koerper()).mul(&Iso::at(self.fd.wurzel));
                    let place = game::Transform::new(place.pos, place.rot.mul(base.rot));
                    f.fig.update(&mut g.s, &place, &f.model)?;
                }
                None => {
                    // (the camera's eye too near: the figure is put away under the ground)
                    let fb = Figurbild { ort: Vec3::new(0.0, -50.0, 0.0), gier: 0.0, gang: Gangwerk::default() };
                    setze(&mut fg.spieler, &fb, &mut g.s, &fg.gang)?;
                }
            }
            for (f, fb) in fg.leute.iter_mut().zip(&self.bild.leute) {
                setze(f, fb, &mut g.s, &fg.gang)?;
            }
        }
        if let Some((fig, leute)) = &g.platzhalter {
            let kiste = |s: &mut Scene, id: InstanceId, fb: Option<&Figurbild>| {
                let (p, gier) = fb.map_or((Vec3::new(0.0, -50.0, 0.0), 0.0), |f| (f.ort, f.gier));
                s.set_transform(id, &transform(&Iso::new(p + Vec3::new(0.0, 0.9, 0.0), Quat::from_axis_angle(Vec3::Y, gier)), [0.5, 1.8, 0.3]))
            };
            kiste(&mut g.s, *fig, self.bild.figur.as_ref())?;
            for (id, fb) in leute.iter().zip(&self.bild.leute) {
                kiste(&mut g.s, *id, Some(fb))?;
            }
        }
        // the car (the steering wheel turned about its centre by the wheel's turn)
        let koerper = auto_koerper();
        let c = self.fd.lenkrad_mitte;
        let lenk = Iso::at(c).mul(&Iso::new(Vec3::ZERO, self.fd.lenkrad_drehung(self.bild.lenkrad * self.fd.bereich().1))).mul(&Iso::at(-c));
        for t in &g.auto {
            let welt = match t.rad {
                Some(k) => self.bild.raeder[k].mul(&t.lokal),
                None if t.lenkrad => self.bild.auto.mul(&koerper).mul(&lenk).mul(&t.lokal),
                None => self.bild.auto.mul(&t.lokal),
            };
            g.s.set_transform(t.inst, &transform(&welt, t.skala))?;
        }
        // (wave 5) the town's life
        let leben = &self.bild.leben;
        if let Some(v) = g.verkehr.as_mut() {
            v.setzen(&mut g.r, &mut g.s, &leben.verkehr, leben.takt)?;
        }
        if let Some(l) = g.stadtleute.as_mut() {
            l.setzen(&mut g.r, &mut g.s, &leben.leute, leben.takt)?;
        }
        if let Some(b) = g.bank.as_mut() {
            b.setzen(&mut g.r, &mut g.s, &leben.bank)?;
        }
        // the camera and the origin of the picture ((2026-12-16) a view 2 m or 50 degrees from the last picture's is another place:
        // nothing of the old one is blended in)
        let v = &self.bild.ansicht;
        if self.auge.is_none_or(|(e, f)| (v.eye - e).length() > 2.0 || v.forward.dot(f) < 0.64) {
            g.s.set_temporal_cut();
        }
        self.auge = Some((v.eye, v.forward));
        let aspect = w as f64 / h.max(1) as f64;
        let cam = game_render3d::camera(&self.bild.ansicht, self.bild.fov, aspect, 0.05, f64::INFINITY);
        g.origin.update(self.bild.ansicht.eye);
        game_render3d::cells::follow(&g.origin, &mut g.s);
        g.r.set_size(w, h)?;
        g.s.set_camera(&cam);
        g.s.prepare(&mut g.r)?;
        self.stats.frames += 1;
        Ok(())
    }

    pub fn record<'a>(&'a self, e: &mut CommandEncoder<'a>, target: ColorAttachment<'a>) -> gpu::Result<()> {
        self.record_mit(e, target, None)
    }

    /// (tiefe.rs) record with a depth buffer of the caller's
    pub fn record_mit<'a>(&'a self, e: &mut CommandEncoder<'a>, target: ColorAttachment<'a>, tiefe: Option<DepthAttachment<'a>>) -> gpu::Result<()> {
        let Some(g) = &self.gpu else { return Err(GpuError::Invalid("game2: die Szene ist nicht an der GPU")) };
        let c = licht(self.bild.zeit).klar;
        g.r.record(e, &g.s, ColorAttachment { clear: c, ..target }, tiefe)
    }

    /// (offscreen) attach to a device
    pub fn attach_to(&mut self, dev: &Device) -> gpu::Result<()> {
        ui::GpuContent::attach(self, dev)
    }

    pub fn submitted_as(&mut self, id: SubmitId) {
        ui::GpuContent::submitted(self, id)
    }

    /// (ruhe.rs: the textures' filter)
    pub fn renderer_mut(&mut self) -> Option<&mut Renderer> {
        self.gpu.as_mut().map(|g| &mut g.r)
    }

    /// render3d's scene (measurements, the tests)
    pub fn scene_mut(&mut self) -> Option<&mut Scene> {
        self.gpu.as_mut().map(|g| &mut g.s)
    }

    pub fn quality(&self) -> Option<Quality> {
        self.gpu.as_ref().map(|g| g.q)
    }

    /// (wave 5, the measurement) the people the last frame showed per level of detail, the poses it made anew
    pub fn leute_gezeigt(&self) -> Option<([u32; 3], u32)> {
        self.gpu.as_ref().and_then(|g| g.stadtleute.as_ref()).map(|l| (l.gezeigt, l.posen))
    }

    /// (wave 5) the GPU memory of the town's people: textures, meshes
    pub fn leute_speicher(&self) -> (u64, u64) {
        self.gpu.as_ref().and_then(|g| g.stadtleute.as_ref()).map_or((0, 0), |l| l.speicher)
    }

    /// instances, triangles drawn (for the HUD of the measurement)
    pub fn instanzen(&self) -> u32 {
        self.gpu.as_ref().map_or(0, |g| g.s.len())
    }

    /// (S31, the measurement) a cell is in the scene
    pub fn gezeigt(&self, id: CellId) -> bool {
        self.gpu.as_ref().and_then(|g| g.cells.as_ref()).is_some_and(|c| c.is_shown(id))
    }

    /// (S31, the measurement) bytes on the GPU: the textures' arrays, the meshes' pools in use (vertices 32 bytes, indices 2 or
    /// 4) and their room
    pub fn gpu_speicher(&self) -> (u64, u64, u64) {
        let Some(g) = &self.gpu else { return (0, 0, 0) };
        let p = g.r.pool_use();
        let b = |k: usize, e: u64| (p[k].0 as u64 * e, p[k].1 as u64 * e);
        let (v, i16, i32) = (b(0, 32), b(1, 2), b(2, 4));
        (g.r.texture_bytes(), v.0 + i16.0 + i32.0, v.1 + i16.1 + i32.1)
    }
}

impl ui::GpuContent for Szene {
    fn attach(&mut self, dev: &Device) -> gpu::Result<()> {
        self.gpu = None;
        match self.baue(dev) {
            Ok(g) => {
                self.gpu = Some(g);
                // (the cells that are live go in again: none is pending)
                self.pending.retain(|p| matches!(p, Posten::Ereignis(CellEvent::Hide(_))));
                self.neu.clear();
                self.fehler = None;
                Ok(())
            }
            Err(e) => {
                self.fehler = Some(e);
                Err(GpuError::Invalid("game2: die Szene ließ sich nicht bauen"))
            }
        }
    }

    fn detach(&mut self) {
        self.gpu = None;
    }

    fn draw<'a>(&'a mut self, e: &mut CommandEncoder<'a>, target: ColorAttachment<'a>, (w, h): (u32, u32)) -> gpu::Result<()> {
        if let Err(x) = self.prepare(w, h) {
            self.fehler = Some(format!("{x}"));
            return Err(x);
        }
        // (2026-12-16) the GPU's time of this picture; those before that are done
        if let Some(g) = self.gpu.as_mut() {
            if let Some(ts) = &g.uhr {
                for k in 0..MESSPLAETZE {
                    if let (Some(cpu), Ok(t)) = (g.laeuft[k], ts.read_ms(2 * k as u32, 2)) {
                        self.kosten.push((cpu, (t[1] - t[0]).max(0.0) * 1000.0));
                        g.laeuft[k] = None;
                    }
                }
                g.platz = (g.platz + 1) % MESSPLAETZE;
                g.laeuft[g.platz] = None;
            }
        }
        let me: &'a Self = self;
        let uhr = me.gpu.as_ref().and_then(|g| g.uhr.as_ref().map(|ts| (ts, 2 * g.platz as u32)));
        if let Some((ts, k)) = uhr {
            e.reset_timestamps(ts, k, 2);
            e.timestamp(ts, k);
        }
        let r = me.record(e, target);
        if let Some((ts, k)) = uhr {
            e.timestamp(ts, k + 1);
        }
        r
    }

    fn submitted(&mut self, id: SubmitId) {
        if let Some(g) = &mut self.gpu {
            g.s.submitted(id);
            let cpu = plat::time_us().saturating_sub(self.begonnen) as f64;
            if g.uhr.is_some() {
                g.laeuft[g.platz] = Some(cpu);
            } else {
                self.kosten.push((cpu, 0.0));
            }
        }
    }
}

/// a unit cube around the origin: positions, normals, uvs, indices (24 corners, a face each)
fn geom_wuerfel() -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let (mut p, mut n, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (a, s) in [(0usize, 1.0f32), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0), (2, -1.0)] {
        let (b, c) = ((a + 1) % 3, (a + 2) % 3);
        let base = p.len() as u32;
        for (u, v) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let mut q = [0.0f32; 3];
            q[a] = 0.5 * s;
            q[b] = 0.5 * u;
            q[c] = 0.5 * v * s;
            p.push(q);
            let mut nn = [0.0f32; 3];
            nn[a] = s;
            n.push(nn);
            uv.push([0.5 * (u + 1.0), 0.5 * (v + 1.0)]);
        }
        ix.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (p, n, uv, ix)
}
