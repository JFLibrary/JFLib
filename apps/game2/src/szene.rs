// szene -- what game 2 draws: render3d in a ui.gpu_view (or offscreen for the pictures, the tests and the measurement) in
// the picture of style 1 (the style sample's light, sky light, soft shadows, ambient occlusion, HDR with exposure, bloom,
// grade: modeltool's sample_look.rs, at the GPU's Quality), morning or evening
//
//   Bild          what a frame shows, from the game's state (the window interpolates between two ticks): the camera, the
//                 figure (its place, its yaw, its gait), the people, the car (its chassis and wheels), the door's opening
//   Szene         the GpuContent: the town through lib/game's Streamer and game_render3d's CellScene, three worlds of it (foundation
//                 round, S35; docs/GAMECORE.md "Nah und fern"): near, full detail in pieces of 32 m around the player; far, every
//                 block's stand-in, all in memory, out of the picture where the near pieces are (game_render3d's Horizon); the
//                 collision, the whole town's from the start (the window takes its events, streamen()).  The shop door's two leaves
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
use game2_core::soldat::{Haltungen, Puffer, SoldatDaten, Soldatbild, Soldatwerk};
use game2_core::orte::Orte;
use game2_core::spiel::{AUTO_HOCH, RAD_ACHSE, RAD_RADIUS, RAD_SPUR};
use game2_core::welt::Zellkoerper;
use game_render3d::cells::CellScene;
use game_render3d::horizon::{Eye, Horizon};
use game_render3d::{skin_bones, SkinnedFigure, SkinnedPart};
use gpu::{ColorAttachment, CommandEncoder, DepthAttachment, Device, GpuError, Level, SubmitId};
use physics::{Iso, Quat, Simulation, Vec3};
use render3d::{Antialias, Grade, Instance, InstanceId, Light, LightKind, Lut, Material, MaterialDesc, MaterialId, MeshData, Quality, Renderer, RendererDesc, Scene, Shadows, SkyLight,
               Sun, TextureData, TextureRef, Tonemap, Transform};

use crate::frisch::Beobachter;
use crate::welt::{Innen, Welt};

/// the collision of the cells around the quarter into the simulation, where the play goes (Welt::zellen_im_viertel; in the quarter's
/// world that is each of its blocks) -> how many triangles.  (The leaves of the shop door are not in it: the bake leaves them out)
pub fn zellen_laden(w: &Welt, sim: &mut Simulation, o: &Orte) -> Result<usize, String> {
    let mut zk = Zellkoerper::neu();
    let mut dreiecke = 0;
    for id in w.zellen_im_viertel(o) {
        let p = format!("{}/{}", w.ordner("koll"), cell_path(id));
        let b = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?;
        let c = <Cell as game::Asset>::decode(&b, &mut |_| None).map_err(|e| format!("{p}: {e}"))?;
        dreiecke += w.koll.cell(id).map_or(0, |c| c.counts.collision_triangles as usize);
        zk.zeigen(id, &c.bodies, sim);
    }
    Ok(dreiecke)
}

/// how cells and textures load: on threads in the window; in a script's run (headless: its clock is virtual, `wait` does
/// not wait for threads) and offscreen in each update, up to 40 ms of work a frame, so they come in a fixed number of frames
pub fn laden() -> Loading {
    if crate::flag("--script") || crate::flag("--bilder") || crate::flag("--bankbilder") || crate::flag("--verkehr-bilder") || crate::flag("--munster-bilder") || crate::flag("--landstrich-bilder") && !crate::flag("--flug") || crate::flag("--rauch-bilder") || crate::flag("--leute-bilder") || crate::flag("--ruhe") || crate::flag("--bewegung") || crate::flag("--ansichten") || crate::flag("--kapitel-bilder") || crate::flag("--schloss-bilder") || crate::flag("--bench") || crate::flag("--test") || crate::flag("--check") {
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

/// (foundation round, S35) the pieces whose content comes within this many metres of the player are loaded, those beyond the second
/// dropped; one in view takes its stand-in's place once it is nearer than the third (out of the view at once: game_render3d's
/// Horizon).  A pixel at 80 m is 8 cm, about a texel of the stand-ins (modeltool --fernteil); `--nah R` another radius (the
/// measurement and the pictures compare)
pub const NAH: f64 = 80.0;
pub const NAH_WEG: f64 = 100.0;
pub const NAH_TAUSCH: f64 = 60.0;

/// `--nah R` against NAH: the factor of the three
fn nah_faktor() -> f64 {
    crate::arg("--nah").and_then(|v| v.parse::<f64>().ok()).filter(|r| r.is_finite() && *r >= 0.0 && *r <= 2000.0).map_or(1.0, |r| r / NAH)
}

/// (before wave 5, S22) at most about this many bytes of meshes go up a frame (CellScene::set_mesh_bytes_per_update; one mesh
/// always goes).  A MB costs 0.6 to 0.8 ms; a piece of 32 m is up to 8 MB, and a car at 12 m/s meets a row of them every 2.7 s
pub const MESH_BUDGET: u64 = 1_500_000;

/// (S35) room in the renderer's mesh pools before anything is there: what the near pieces around a player take at most, and the
/// stand-ins (vertices, indices): walking and driving through the old town held 14 million vertices at most (game2 --bench, 500 MB
/// with their indices); the pools double when it is not enough
pub const ECKEN: u32 = 16_500_000;
pub const INDIZES: u32 = 24_000_000;

/// (before wave 5, S31) a cell that failed to load (its file not readable at the moment: plat::read_file gives None when the
/// memory for it is not there) is read again this many updates (frames) later, about a second
pub const WIEDERHOLEN: u32 = 60;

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

// ((engine wave 1) the times of day, the weather and the light that follows from them: luft.rs)
pub use crate::luft::{licht, Licht, Ort, Tageszeit, Wetter};

/// (engine wave 1) the sun's shadows beyond the cascades over a land between two heights, as the GPU affords them (`--fern-schatten aus`:
/// none, for comparisons)
pub fn ferne_schatten(tief: f64, hoch: f64, q: &Quality) -> Option<render3d::FarShadows> {
    if crate::arg("--fern-schatten").as_deref() == Some("aus") {
        return None;
    }
    render3d::FarShadows::new(tief, hoch).for_quality(q)
}

fn norm(v: [f64; 3]) -> [f64; 3] {
    let l = physics::math::sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// the GPU's defaults; (engine wave 1) `--klasse hoch|mittel|niedrig|software`: those of another class, to see what a weaker GPU shows
fn klasse(dev: &Device) -> Quality {
    let k = match crate::arg("--klasse").as_deref() {
        Some("hoch") => render3d::GpuClass::High,
        Some("mittel") => render3d::GpuClass::Medium,
        Some("niedrig") => render3d::GpuClass::Low,
        Some("software") => render3d::GpuClass::Software,
        _ => return Quality::of(dev),
    };
    Quality::for_class(k, dev.level())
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
                "mip_moving" => t.mip_moving = v,
                "filter" => t.filter = v,
                "row_still" => t.row_still = v as u32,
                "row_moving" => t.row_moving = v as u32,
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

/// the sun's shadows reach this far (m)
const SCHATTEN: f64 = 60.0;

/// Licht::stufe, or (engine wave 1) `--belichtung X`: this one
fn stufe(l: &Licht) -> f32 {
    crate::arg("--belichtung").and_then(|x| x.parse::<f32>().ok()).filter(|x| *x > 0.0).unwrap_or(l.stufe)
}

/// the picture of style 1 at the GPU's Quality: sun with soft shadows over the cascades, sky light, ambient occlusion,
/// HDR with automatic exposure, bloom, a gentle grade, FXAA.  (After wave 4, the frame times) the cascades test their casters
/// against the view swept toward the sun (wave 4b, Scene::set_shadow_casters: exact, the same picture; game2 --bench
/// --bench-teil vergleich measures it on the scripted play).  (S19, before wave 5) the ambient occlusion at half resolution
/// (AoSettings::half: the scripted play's GPU 5.24 -> 4.36 ms in the median, 6.71 -> 5.78 in the 95th percentile on the RTX
/// 2070 SUPER; in the pictures a little softer only along thin bars, window sashes); (S35) three cascades
///
/// (Engine wave 1) the air of the place, the time and the weather at the GPU's costs (luft.rs, render3d's Air: sky, haze, fog, clouds); the
/// sun's colour and the sky light follow from it
pub fn einstellen(s: &mut Scene, q: &Quality, l: &Licht) -> gpu::Result<()> {
    let luft = l.luft.for_class(q.class);
    s.set_air(Some(&luft))?;
    s.set_wind(l.wind);
    let mal = |a: [f32; 3], b: [f32; 3]| [a[0] * b[0], a[1] * b[1], a[2] * b[2]];
    let f = s.air_light(l.sonne).ok_or(GpuError::Invalid("game2: die Szene hat keine Luft"))?;
    s.set_sun(&Sun { direction: norm(l.sonne), color: mal(f.sun, l.kraft), ambient: [0.0; 3] });
    let base = q.shadows.unwrap_or(Shadows::for_level(Level::Voll));
    // ((S35) three cascades instead of four, 0 to 8, 19 and 60 m: where the first two of four ended at 4 and 9 m one does, the others
    // are as they were; each costs half a millisecond in the old town whatever it covers)
    let (cascades, split) = if base.cascades > 3 { (3, 0.63) } else { (base.cascades, 0.75) };
    // (no sun, no shadows)
    s.set_shadows((l.sonne[1] > 0.0).then_some(&Shadows { distance: SCHATTEN, split, reach: 120.0, cascades, ..base }))?;
    s.set_shadow_casters(true);
    s.set_cascade_every(kaskaden_takt());
    let mut sl = SkyLight::new(mal(f.sky.sky, l.himmel), mal(f.sky.ground, l.boden));
    sl.glow = mal(f.sky.glow, l.glanz);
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
    // ((2026-12-22) a number of the light alone, luft.rs: the same picture whatever was loaded first)
    s.set_exposure(l.belichtung.unwrap_or(f.exposure / l.kraft[1]) * stufe(l));
    s.set_auto_exposure(None)?;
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
    // ((engine wave 1) where the time of day can change, nothing of the old picture is blended into the new one)
    if l.belichtung.is_none() {
        s.set_temporal_cut();
    }
    s.set_grading(Some(&toenung(l)?))?;
    Ok(())
}

/// the picture's gentle grade under a light
fn toenung(l: &Licht) -> gpu::Result<Lut> {
    let mut g = Grade::NEUTRAL;
    g.lift = [0.005, 0.004, 0.0];
    g.saturation = l.farbe;
    g.contrast = 1.1;
    g.warmth = l.waerme;
    g.lut(Lut::SIZE)
}

/// (Munster, mast.rs) the thermal picture: all in grey, the land dim with a little of its light, the sky darkest; what glows red
/// (bild_panzer.rs `erwaermen`) is bright
fn waermebild() -> gpu::Result<Lut> {
    let stufe = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    Lut::from_fn(Lut::SIZE, &|[r, g, b]| {
        let k = g.max(b);
        let heiss = stufe(0.04, 0.55, r - 1.25 * k);
        let licht = 0.25 * r + 0.65 * g + 0.10 * b;
        // (bright and not warmer than grey: the sky)
        let himmel = stufe(0.30, 0.55, licht) * stufe(-0.02, 0.06, b - r + 0.05);
        let land = 0.018 + 0.16 * licht / (licht + 0.35);
        let v = land + (0.012 - land) * himmel;
        let v = v + (0.42 + 0.50 * stufe(0.0, 0.8, r) - v) * heiss;
        [v, v, v]
    })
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
    /// (Munster) the player is in a tank; from how far on the picture begins (the driver sits behind his armour: what is between
    /// his eye and its outer face is not drawn)
    pub im_panzer: bool,
    pub ab: f64,
    /// (a jet) so far its eye goes in a tick: that is no other place (the anti-aliasing over time goes on)
    pub schnell: f64,
    /// the steering wheel's turn: -1 full right .. 1 full left (game2_core spiel.rs: Wagen::lenkrad)
    pub lenkrad: f64,
    pub tuer: f64,
    pub zeit: Tageszeit,
    pub wetter: Wetter,
    /// (Munster) through the head on a scout car's mast, its thermal picture (mast.rs)
    pub waerme: bool,
    /// (wave 5) the traffic, the tram, the people
    pub leben: LebenBild,
    /// (military wave 2) the training area's soldier on foot: his stance, weapon and aim, his limbs' playback (None in the town)
    pub soldat: Option<(Soldatbild, Soldatwerk)>,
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
    /// (Munster) the tanks
    pub gefecht: crate::bild_panzer::Gefechtsbild,
    pub munster: crate::bild_munster::Stand,
    /// (wave 5, the story) the arrival's train, the suitcase
    pub zug: crate::bild_zug::Stand,
    /// (wave 5, part 2) the errands' goods, the taxi's doors
    pub fahrten: crate::bild_fahrten::Stand,
    /// (wave 5 part 2) castle Hohenkalm
    pub schloss: crate::schloss_zeigen::Stand,
    /// (the Pegasus) what its desks show, while somebody is there
    pub lage: Option<alloc::sync::Arc<crate::schirme::Lage>>,
    /// (military wave 2) the player's weapon on foot
    pub waffe: crate::bild_handwaffe::Stand,
}

impl LebenBild {
    pub fn von(s: &game2_core::spiel::Spiel) -> LebenBild {
        LebenBild { takt: s.takt as f64, verkehr: crate::bild_verkehr::Stand::von(s), leute: crate::bild_leute::Stand::von(s), bank: crate::bild_bank::Stand::von(s), gefecht: crate::bild_panzer::Gefechtsbild::von(s), munster: crate::bild_munster::Stand::von(s), zug: crate::bild_zug::Stand::von(s), fahrten: crate::bild_fahrten::Stand::von(s), schloss: crate::schloss_zeigen::Stand::von(s), lage: crate::schirme::Lage::von(s).map(alloc::sync::Arc::new), waffe: crate::bild_handwaffe::Stand::von(s) }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &LebenBild, b: &LebenBild, k: f64) -> LebenBild {
        LebenBild {
            takt: a.takt + (b.takt - a.takt) * k,
            verkehr: crate::bild_verkehr::Stand::zwischen(&a.verkehr, &b.verkehr, k),
            leute: crate::bild_leute::Stand::zwischen(&a.leute, &b.leute, k),
            bank: crate::bild_bank::Stand::zwischen(&a.bank, &b.bank, k),
            gefecht: crate::bild_panzer::Gefechtsbild::zwischen(&a.gefecht, &b.gefecht, k),
            munster: crate::bild_munster::Stand::zwischen(&a.munster, &b.munster, k),
            zug: crate::bild_zug::Stand::zwischen(&a.zug, &b.zug, k),
            fahrten: crate::bild_fahrten::Stand::zwischen(&a.fahrten, &b.fahrten, k),
            schloss: crate::schloss_zeigen::Stand::zwischen(&a.schloss, &b.schloss, k),
            lage: b.lage.clone(),
            waffe: crate::bild_handwaffe::Stand::zwischen(&a.waffe, &b.waffe, k),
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
            im_panzer: false,
            ab: AB,
            schnell: 0.0,
            lenkrad: 0.0,
            tuer: 0.0,
            zeit: Tageszeit::Morgen,
            wetter: Wetter::Klar,
            waerme: false,
            leben: LebenBild::default(),
            soldat: None,
        }
    }

    /// (military wave 2) the soldier of the training area as the game has him now (the window calls it after setzen, with the playback
    /// it steps; the town never)
    pub fn soldat_setzen(&mut self, s: &game2_core::spiel::Spiel, w: Soldatwerk) {
        self.soldat = (s.karte.is_some() && s.modus == game2_core::spiel::Modus::ZuFuss).then(|| (soldatbild(s), w));
    }
}

/// what a frame shows of the soldier from the game
pub fn soldatbild(s: &game2_core::spiel::Spiel) -> Soldatbild {
    Soldatbild { stand: s.haltung, waffe: s.soldat_waffe, zielt: s.soldat_zielt, nick: s.kamera.pitch, tempo: s.tempo(), drehen: s.haltung.dreht }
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
    /// (S36) what the camera turns about and its arm: the window turns the view with the mouse between two ticks.  (2026-12-22) On foot
    /// that is the figure's shoulder and goes round it with the view: here the point over its head, and how far right of it (Moment::blick)
    pub kopf: Vec3,
    pub schulter: f64,
    pub arm: f64,
    /// (wave 5) the field of view: the bench has its own
    pub feld: f64,
    /// (wave 5) the camera is over the bench: the figure behind it is not in the picture
    pub am_werk: bool,
    /// (military wave 2) how far the weapon in the hands turns the view [right, up] (rad): its recoil, through the sight its sway
    pub versatz: [f64; 2],
}

/// from how far on the picture begins (m)
const AB: f64 = 0.05;
/// the vertical field of view of the game (radians)
/// so many pictures until the last damaged house is blended in, how far about the eye they stand by then (m; less than
/// haeuser/zellen.rs NAH, from where on a damaged house has a mesh of its own; Szene::stadt_steht)
const STADT_STILL: u32 = 45;
const STADT_NAH: f64 = 140.0;
pub const FELD: f64 = 55.0 * core::f64::consts::PI / 180.0;

impl Moment {
    pub fn von(s: &game2_core::spiel::Spiel) -> Moment {
        let v = s.ansicht();
        let l = s.auto_lage();
        // (only where the camera hangs over the shoulder: not with it in the eye (a weapon in the hands, a plane's cabin), not at the tram's
        // controls)
        let ueber = s.modus == game2_core::spiel::Modus::ZuFuss && !s.ich_sicht() && !s.in_einer_kabine() && !s.am_fahrschalter();
        let schulter = if ueber { s.kamera_seite } else { 0.0 };
        let mut raeder = [l; 4];
        if let Some(f) = s.sim.vehicle(s.wagen.fahrzeug) {
            for (k, r) in raeder.iter_mut().enumerate() {
                if let Some(i) = f.wheel_iso(k, &l) {
                    *r = i;
                }
            }
        }
        Moment { kopf: s.kamera.target - game::camera::basis(s.kamera.yaw, 0.0).1 * schulter, schulter, arm: s.kamera_abstand, figur: s.figur.position, gier: s.gier, auge: v.eye, blick: v.forward, hoch: v.up, auto: l, raeder, lenkrad: s.wagen.lenkrad, tuer: s.tuer.auf, feld: s.blickfeld(FELD), am_werk: s.werkbank.as_ref().is_some_and(|b| b.blende > 0.25), versatz: s.blick_versatz() }
    }
}

impl Moment {
    /// (S36) what the camera sees between two ticks (k: the share of the second) with the view turned to (yaw, pitch), and the point it
    /// turns about.  (2026-12-22) That point is the shoulder of this very view: taken from the ticks' views it stood where the shoulder was up
    /// to a tick ago, and as pictures and ticks do not go together (55 pictures of 60 ticks) by another way in each picture: turning by 90
    /// degrees a second the ground before the feet jumped by up to three pixels.  ((military wave 2) The weapon in the hands turns the
    /// view about that point: its recoil, through the sight its sway)
    pub fn blick(a: &Moment, b: &Moment, k: f64, yaw: f64, pitch: f64) -> (View, Vec3) {
        let v = [a.versatz[0] + (b.versatz[0] - a.versatz[0]) * k, a.versatz[1] + (b.versatz[1] - a.versatz[1]) * k];
        let (forward, _, up) = game::camera::basis(yaw - v[0], pitch + v[1]);
        let punkt = a.kopf.lerp(b.kopf, k) + game::camera::basis(yaw, 0.0).1 * (a.schulter + (b.schulter - a.schulter) * k);
        (View { eye: punkt - forward * (a.arm + (b.arm - a.arm) * k), forward, up }, punkt)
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
        // (in a jet that rolls what is up turns too)
        // (and with a drone's camera, which is fast too)
        let drohne = s.drohnen.steuert.is_some();
        let jet = drohne || s.modus == game2_core::spiel::Modus::ImPanzer && s.panzer().is_some_and(|p| p.jet().is_some());
        let up = if jet { a.hoch.lerp(b.hoch, k).normalize_or_zero() } else { b.hoch };
        self.ansicht = View { eye, forward: if fwd == Vec3::ZERO { b.blick } else { fwd }, up: if up == Vec3::ZERO { b.hoch } else { up } };
        self.schnell = if jet { (b.auge - a.auge).length() } else { 0.0 };
        // (the control taken or given back in this tick: the picture changes at once)
        if (b.auge - a.auge).length() > 20.0 {
            (self.ansicht, self.schnell) = (View { eye: b.auge, forward: b.blick, up: b.hoch }, 0.0);
        }
        let gier = a.gier + game::camera::wrap_angle(b.gier - a.gier) * k;
        self.fov = a.feld + (b.feld - a.feld) * k;
        self.figur = (s.modus == game2_core::spiel::Modus::ZuFuss && (!s.kamera_nah || drohne) && !b.am_werk).then_some(Figurbild { ort: a.figur.lerp(b.figur, k), gier, gang });
        self.faehrt = s.modus == game2_core::spiel::Modus::ImAuto;
        self.im_panzer = s.modus == game2_core::spiel::Modus::ImPanzer;
        self.ab = match s.panzer().filter(|_| s.platz() == Some(game2_core::panzer::Platz::Fahrer)) {
            Some(p) if p.kzf => 0.25,
            Some(p) => p.fahrersicht().ab(),
            None => AB,
        };
        self.waerme = self.im_panzer && s.platz() == Some(game2_core::panzer::Platz::Beobachter) && s.panzer().and_then(|p| p.mast.as_ref()).is_some_and(|m| m.waerme);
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
    /// near pieces and stand-ins' blocks in the scene, both waiting for their textures, meshes or moment
    pub cells: u32,
    pub fern: u32,
    pub waiting: u32,
    /// the door's leaves found in its cell
    pub tuer_teile: u32,
    /// the last frame: textures and cells put up, their triangles (CellScene's updates of that frame added up)
    pub textures_up: u32,
    pub cells_up: u32,
    pub triangles_up: u64,
    /// (before wave 5, S31) the bytes of meshes the CPU let go so far (CellScene::release_meshes)
    pub freigegeben: u64,
    /// (L1, im_bild.rs) the last frame's render3d prepare (µs); (L2) without the wait for the GPU's frame of the same slot before it, which
    /// is r3d_warten_us
    pub r3d_us: u64,
    pub r3d_warten_us: u64,
    /// (L2) render3d's prepare by part (Scene::cpu_parts, with im_bild.rs's detail on: µs), the first r3d_n of them
    pub r3d_teile: [(&'static str, u64); 12],
    pub r3d_n: usize,
}

/// (L1, a prototype) game2 --kaskaden-takt A,B,C,D: cascade k drawn every k-th number's frame, between it keeps its map (render3d's
/// set_cascade_every); without it every cascade every frame
pub fn kaskaden_takt() -> [u32; 4] {
    kaskaden_takt_aus("--kaskaden-takt")
}

/// the cascades' rhythm from an argument A,B,C,D (missing or wrong: 1)
pub fn kaskaden_takt_aus(name: &str) -> [u32; 4] {
    let mut t = [1u32; 4];
    if let Some(v) = crate::arg(name) {
        for (k, x) in v.split(',').take(4).enumerate() {
            t[k] = x.trim().parse().unwrap_or(1).max(1);
        }
    }
    t
}

/// (L1) game2 --dreiecke-mal N: the near pieces' meshes with every triangle cut into 4^N (render3d's stress test; 0: as baked)
fn dreiecke_mal() -> u32 {
    crate::arg("--dreiecke-mal").and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// one skinned figure on the GPU with its pose
pub(crate) struct Figur3 {
    pub fig: SkinnedFigure,
    pub pose: Pose,
    pub tmp: [Pose; 2],
    pub model: Vec<anim::Transform>,
}

/// a part of the car: its instance, the wheel it turns with (None: the body), the placement in its frame
struct AutoTeil {
    inst: InstanceId,
    rad: Option<usize>,
    /// (S18) the steering wheel: turned about its centre by the wheel's turn (lokal is then its node's placement in the
    /// model)
    lenkrad: bool,
    /// (wave 5, part 2) a rear door's leaf or what sits on it (0 right, 1 left; lokal is then its node's placement in the model)
    tuer: Option<usize>,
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
    /// (Munster) the men one sees sitting in the vehicles, where the soldiers are not baked
    besatzung: Vec<Figur3>,
    /// (2026-12-25) the same men in their uniforms (mannschaft.rs)
    mannschaft: Option<crate::mannschaft::Mannschaft>,
    /// (military wave 2) the player on the training area, where his model is baked (munster_soldat)
    soldat: Option<Soldatfigur>,
}

/// (military wave 2) the soldier: his own model and rig (the skeleton of the town's people), the gait, the seats and the stances on it
struct Soldatfigur {
    rig: Rig,
    gang: Gang,
    fahrer: Fahrer,
    haltungen: Haltungen,
    fig: Figur3,
    puffer: Puffer,
}

/// (military wave 2) where the player is, for the soldier
enum Spielerlage {
    /// on foot: where, the gait, the stance (None: standing as in the town)
    Fuss(Figurbild, Option<(Soldatbild, Soldatwerk)>),
    /// in a seat (its placement, the steering wheel's turn)
    Sitz(Iso, f64),
    /// nowhere to be seen
    Weg,
}

impl Soldatfigur {
    /// the soldier into his pose and place -> on foot his placement (soldat::waffe_iso's figure)
    fn stellen(&mut self, lage: &Spielerlage, s: &mut Scene, fd: &FahrerDaten) -> gpu::Result<Option<Iso>> {
        let sk = &self.rig.skeleton;
        let f = &mut self.fig;
        match lage {
            Spielerlage::Fuss(fb, soldat) => {
                let (schub, neig) = match soldat {
                    Some((b, w)) => self.haltungen.pose(&self.gang, &fb.gang, sk, b, w, &mut f.pose, &mut self.puffer, &mut f.model),
                    None => {
                        let mut t = [f.tmp[0].clone(), f.tmp[1].clone()];
                        let h = fb.gang.pose(&self.gang, sk, &mut f.pose, &mut t);
                        sk.model(&f.pose, &mut f.model);
                        (Vec3::new(0.0, h, 0.0), Quat::IDENTITY)
                    }
                };
                let dreh = Quat::from_axis_angle(Vec3::Y, fb.gier + core::f64::consts::PI).mul(neig);
                let place = game::Transform::new(fb.ort + dreh.rotate(schub), dreh.mul(self.rig.base.rot));
                f.fig.update(s, &place, &f.model)?;
                Ok(Some(Iso::new(place.pos, place.rot)))
            }
            Spielerlage::Sitz(i, lenk) => sitzen(f, &self.fahrer, sk, self.rig.base.rot, s, i, lenk * fd.bereich().1).map(|_| None),
            Spielerlage::Weg => {
                sk.model(&sk.rest_pose(), &mut f.model);
                f.fig.update(s, &game::Transform::at(Vec3::new(0.0, -50.0, 0.0)), &f.model).map(|_| None)
            }
        }
    }
}

struct Gpu {
    /// (Munster) the training area
    munster: Option<crate::bild_munster::Teile>,
    /// (the terrain wave) the valley round the whole town
    tal: Option<crate::bild_tal::Teile>,
    /// (Munster) the living screens of the Pegasus (made when somebody comes near)
    schirme: Vec<crate::schirme::Teile>,
    r: Renderer,
    s: Scene,
    q: Quality,
    /// the town near and far, and which of the two stands where (None in the replica)
    stadt: Option<Bildstadt>,
    origin: Origin,
    /// the door's leaves among the near pieces' instances: the piece, the instance, the leaf, its placement shut; the pieces that
    /// reach the door, each with the number of its going into the scene when it was looked through
    tuer: Vec<(CellId, InstanceId, usize, Transform)>,
    tuer_stuecke: Vec<(CellId, Option<u64>)>,
    figuren: Option<Figuren>,
    /// the replica: boxes for the figure and the people
    platzhalter: Option<(InstanceId, Vec<InstanceId>)>,
    auto: Vec<AutoTeil>,
    zeit: Option<(Tageszeit, Wetter)>,
    /// (Munster) the thermal picture is on
    waerme: bool,
    /// (wave 5; None in the replica)
    verkehr: Option<crate::bild_verkehr::Teile>,
    /// (wave 5 part 2) what moves in castle Hohenkalm
    schloss: Option<crate::schloss_zeigen::Teile>,
    stadtleute: Option<crate::bild_leute::Teile>,
    fahrten: Option<crate::bild_fahrten::Teile>,
    /// (None in the replica, and in a world baked without the devices)
    bank: Option<crate::bild_bank::Teile>,
    /// the training area's vehicles (None: in the town)
    panzer: Option<crate::bild_panzer::Teile>,
    /// (military wave 2) the player's weapons (None: in the town)
    handwaffen: Option<crate::bild_handwaffe::Teile>,
    /// (engine wave 1) the town's smoke and dust (None: on the training area, in the replica)
    stadtrauch: Option<crate::stadtrauch::Stadtrauch>,
    autowolken: Option<crate::bild_autowolken::Autowolken>,
    /// (the region) its buildings that burn
    feuer: crate::bild_land::haeuser::feuer::Feuerbild,
    /// (wave 5, the story) the arrival's train and the suitcase, where the town's people are
    zug: Option<crate::bild_zug::Teile>,
    /// (2026-12-16) the GPU's time of the window's pictures: two stamps for each of MESSPLAETZE pictures that take turns (None: the
    /// GPU has none), per place the CPU's time of its picture while its stamps are not read
    uhr: Option<gpu::Timestamps>,
    laeuft: [Option<Bildkosten>; MESSPLAETZE],
    platz: usize,
}

/// (S35) the town in the scene
struct Bildstadt {
    nah: CellScene,
    fern: CellScene,
    horizont: Horizon,
}
/// (2026-12-16) the pictures whose GPU time may be on its way at once (more than the frames in flight)
const MESSPLAETZE: usize = 5;

/// what the next frame has to do with the cells
enum Posten {
    /// a streamer's
    Ereignis(CellEvent),
    /// (S33) a live cell's new data came: it takes the old one's place once it is on the GPU
    Tausch(CellId),
}

/// (S35) the three worlds of the town around the player
pub struct Strom {
    pub nah: Streamer,
    pub fern: Streamer,
    pub koll: Streamer,
}

impl Strom {
    fn neu(w: &Welt, laden: Loading) -> Strom {
        let alles = StreamParams { load_radius: 1.0e6, unload_radius: 2.0e6, requests_per_update: 256, shows_per_update: 256, show_triangles: u64::MAX };
        let eins = |p: &game::Pack, n: &str, params: StreamParams| {
            let mut st = Streamer::new(p, &w.ordner(n), params, laden);
            // ((before wave 5, S22) a dropped cell's data freed on a worker, not in the frame that drops it)
            st.set_drop_off_thread(true);
            // ((S31) a cell whose file could not be read for a moment comes a second later)
            st.set_retry_failed(WIEDERHOLEN);
            st
        };
        let mut nah = eins(&w.nah, "nah", Strom::nah_werte(false));
        nah.set_distance_by_content(true);
        Strom { nah, fern: eins(&w.fern, "fern", alles), koll: eins(&w.koll, "koll", alles) }
    }

    /// the near pieces' radii, and how fast they come (`schnell`: behind the loading screen)
    fn nah_werte(schnell: bool) -> StreamParams {
        let k = nah_faktor();
        let d = StreamParams { load_radius: NAH * k, unload_radius: NAH_WEG * k, requests_per_update: 8, shows_per_update: 2, show_triangles: 600_000 };
        if schnell { StreamParams { requests_per_update: 64, shows_per_update: 64, show_triangles: u64::MAX, ..d } } else { d }
    }

    /// every cell of the two worlds that are always whole is there
    fn ganz(&self) -> bool {
        [&self.fern, &self.koll].iter().all(|s| s.ready_around(Vec3::ZERO, 1.0e6))
    }
}

/// the scene (see the module header)
/// what a picture of the window cost (us): the CPU until it was handed over, the GPU, and what of the CPU's the game's ticks took, how many they were
#[derive(Clone, Copy, Default)]
pub struct Bildkosten {
    pub cpu: f64,
    pub gpu: f64,
    pub spiel: f64,
    pub takte: u32,
}

pub struct Szene {
    /// (2026-12-23) keeps the window's pictures (mitschnitt.rs)
    pub(crate) mitschnitt: Option<crate::mitschnitt::Kamera>,
    /// the baked world (None: the replica of game2_core's welt.rs, drawn as its boxes)
    pub welt: Option<Arc<Welt>>,
    pub orte: Arc<Orte>,
    pub strom: Option<Strom>,
    /// the replica's static boxes: centre, half size, rotation
    kisten: Vec<(Vec3, Vec3, Quat)>,
    /// what the next frame does, near and far
    offen_nah: Vec<Posten>,
    offen_fern: Vec<Posten>,
    /// (S33) looks for a new bake (`--beobachten`), the changes the scene has to take before anything pending, lines about them
    beobachter: Option<Beobachter>,
    neu: Vec<[WorldChange; 2]>,
    zeilen: Vec<String>,
    /// (S35) the loading screen is up (schnell)
    eilig: bool,
    /// (the measurement) the next frames show the town as it is: nothing comes, nothing changes places; a run in frames that draws
    /// each of them waits for what is missing as the window does
    pub halt: bool,
    pub geduldig: bool,
    pub bild: Bild,
    pub stats: Stats,
    innen: Option<Innen>,
    gd: GangDaten,
    /// (S18) the figure at the wheel: fahrer.jfs
    fd: FahrerDaten,
    /// the gait's clips without a skeleton: their lengths, speeds and strides (what a Gangwerk steps by)
    takt: Gang,
    /// (military wave 2) the soldier's stances and weapon poses (game2_core soldat.rs)
    soldat: SoldatDaten,
    /// (the model list) the soldier's uniform and outfit ("de_schuetze"): munster_soldat_…, where it is baked; else munster_soldat
    pub uniform: String,
    /// how cells and textures load (laden(): threads in the window, in frames offscreen and in scripts)
    laden: Loading,
    /// the cells' textures go up within TEXTUR_BUDGET a frame ((before wave 5) their meshes within MESH_BUDGET) and the
    /// renderer's arrays are reserved for all of them first
    /// (false: as in wave 4a, every texture that is ready at once, the arrays growing as they come; game2 --bench compares)
    pub budget: bool,
    /// (2026-12-24) the rooms of the renderer's growing stores in the last picture: the log says when one of them grew
    platz_bisher: Vec<u32>,
    /// (wave 5) the tram and the vehicles loaded in any baked world, not only where the town's life is (their pictures and their test)
    pub fuhrpark: bool,
    /// (Munster) the training area's ground instead of the town
    gelaende: Option<Arc<game2_core::munster::Gelaende>>,
    gpu: Option<Gpu>,
    /// the last error of the GPU's side (the window shows it)
    pub fehler: Option<String>,
    /// (2026-12-16, takt.rs) when the window began the picture that is drawn next (us, plat::time_us), what the pictures since the last
    /// look cost: the CPU's time from there until they went to the GPU, the GPU's (us)
    pub begonnen: u64,
    /// (mitschnitt.rs) the picture's clock (us): begun, its drawing begun, prepared, recorded
    stand: [u64; 4],
    /// what of this picture's time the game's ticks took (us), how many they were (takt.rs)
    pub spielzeit: (f64, u32),
    pub kosten: Vec<Bildkosten>,
    /// (2026-12-16) the last picture's eye and where it looked: a view that jumps starts the anti-aliasing over time anew
    auge: Option<(Vec3, Vec3)>,
    /// (engine wave 1) the scene's clock in the town: the last picture's tick, the seconds since the first
    uhr: (f64, f64),
    /// (2026-12-22) `--lade-bremse N`: a slow machine, played: only every Nth call of streamen looks for cells; the calls so far
    bremse: (u32, u32),
}

/// the car model's frame in the chassis' (front +z, the origin on the ground between the axles; the chassis looks along -z
/// with its centre AUTO_HOCH above the ground)
pub fn auto_koerper() -> Iso {
    Iso::new(Vec3::new(0.0, -AUTO_HOCH, 0.0), Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI))
}

/// an Iso as render3d's Transform with a scale
pub(crate) fn transform(i: &Iso, scale: [f32; 3]) -> Transform {
    let q = i.rot;
    Transform { pos: i.pos.to_array(), rot: [q.x as f32, q.y as f32, q.z as f32, q.w as f32], scale }
}

/// a column-major matrix's translation, rotation and scale (glTF's TRS of a node's world matrix)
pub(crate) fn zerlegen(m: &[f64; 16]) -> (Iso, [f32; 3]) {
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

/// so many of the crews' men are seen at once
const BESATZUNG: usize = 8;

/// a figure sits: its hips at a place, turned as that is, its hands where a steering wheel's turn puts them
pub(crate) fn sitzen(f: &mut Figur3, fahrer: &Fahrer, sk: &anim::Skeleton, basis: Quat, s: &mut Scene, platz: &Iso, lenkung: f64) -> gpu::Result<()> {
    fahrer.pose(sk, lenkung, &mut f.pose);
    sk.model(&f.pose, &mut f.model);
    // (the hips: the second bone, the pelvis under the root)
    let h = f.model.get(1).map_or(Vec3::ZERO, |m| m.pos);
    let rot = platz.rot.mul(basis);
    let place = game::Transform::new(platz.pos - rot.rotate(h), rot);
    f.fig.update(s, &place, &f.model)
}

/// a material of a glTF document as render3d::gltf::upload makes it (textures uploaded again), its base colour times `tint`
fn material_getoent(r: &mut Renderer, doc: &gltf::Document, mi: usize, tint: [f32; 3], bild: &dyn Fn(usize, bool) -> Option<render3d::ktx2::Ktx2>) -> gpu::Result<MaterialId> {
    let m = &doc.materials[mi];
    let tex = |r: &mut Renderer, t: &Option<gltf::TextureRef>, srgb: bool| -> gpu::Result<Option<TextureRef>> {
        let Some(t) = t else { return Ok(None) };
        let Some((k, img)) = doc.textures.get(t.texture).and_then(|x| x.image).and_then(|i| doc.images.get(i).map(|b| (i, b))) else { return Ok(None) };
        if img.width == 0 {
            return Ok(None);
        }
        let id = match bild(k, srgb) {
            Some(b) => b.with_levels(|l| r.add_texture_levels(l))?,
            None => r.add_texture(&TextureData { width: img.width, height: img.height, rgba: &img.rgba, srgb, nearest: false })?,
        };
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
        let (innen, strom) = match &welt {
            Some(w) => (Some(Innen::aus(&w.werkstatt, &orte)?), Some(Strom::neu(w, laden))),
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
        let soldat = SoldatDaten::eingebaut()?;
        Ok(Szene { platz_bisher: Vec::new(), mitschnitt: crate::mitschnitt::Kamera::neu(), uniform: String::new(), welt, orte, strom, kisten, offen_nah: Vec::new(), offen_fern: Vec::new(), beobachter: None, neu: Vec::new(), zeilen: Vec::new(), eilig: false, halt: false, geduldig: false, bild, stats: Stats::default(), innen, gd, fd, takt, soldat, laden, budget: true, fuhrpark: false, gelaende: None, gpu: None, fehler: None, begonnen: 0, stand: [0; 4], spielzeit: (0.0, 0), kosten: Vec::new(), auge: None, uhr: (f64::INFINITY, 0.0), bremse: (crate::arg("--lade-bremse").and_then(|x| x.parse().ok()).unwrap_or(1).max(1), 0) })
    }

    /// (Munster) the training area: the town's models, none of its cells
    pub fn munster(welt: Arc<Welt>, orte: Arc<Orte>, gelaende: Arc<game2_core::munster::Gelaende>) -> Result<Szene, String> {
        let mut s = Szene::mit_laden(Some(welt), orte, None, laden())?;
        s.strom = None;
        s.gelaende = Some(gelaende);
        Ok(s)
    }

    /// a run that draws only now and then (a script's, the pictures): cells and their textures come in at once
    /// (2026-12-18, ruhe_fenster.rs) the scene's clock: the last picture's tick and the seconds since the first; set, the next picture shows
    /// the moment it held (a picture drawn again)
    pub fn uhr(&self) -> (f64, f64) {
        self.uhr
    }

    pub fn uhr_stellen(&mut self, u: (f64, f64)) {
        self.uhr = u;
    }

    /// (the region) squares of it that are still to come
    pub fn land_hinauf(&self) -> usize {
        self.gpu.as_ref().and_then(|g| g.munster.as_ref()).map_or(0, |m| m.land_hinauf())
    }

    pub fn land_wartet(&self) -> usize {
        self.gpu.as_ref().and_then(|g| g.munster.as_ref()).map_or(0, |m| m.land_wartet())
    }

    /// (the region; for the measurements) what of it is there
    pub fn land_stand(&self) -> String {
        self.gpu.as_ref().and_then(|g| g.munster.as_ref()).and_then(|m| m.land_stand()).unwrap_or_default()
    }

    /// (for the measurements) the region's cars out of the picture, in it again
    pub fn autos_zeigen(&mut self, wie: f32) -> gpu::Result<()> {
        let Some(g) = self.gpu.as_mut() else { return Ok(()) };
        g.munster.as_ref().map_or(Ok(()), |m| m.autos_zeigen(&mut g.r, wie))
    }

    /// (for the measurements) the cars that were touched
    pub fn autos_stand(&self) -> String {
        self.gpu.as_ref().and_then(|g| g.munster.as_ref()).and_then(|m| m.autos_stand()).unwrap_or_default()
    }

    /// (for the measurements) what of it is missing about the eye (t_laden.rs)
    pub fn land_fehlt(&self) -> crate::t_laden::Fehlt {
        self.gpu.as_ref().and_then(|g| g.munster.as_ref()).and_then(|m| m.land_fehlt()).unwrap_or_default()
    }

    /// (for the measurements) what its parts took in the last picture (µs, bild_land/mod.rs)
    pub fn land_zeiten(&self) -> Option<[u64; 10]> {
        self.gpu.as_ref()?.munster.as_ref()?.land_zeiten()
    }

    pub fn sofort(&self) -> bool {
        !matches!(self.laden, Loading::Background)
    }

    /// the gait for stepping a Gangwerk
    pub fn gang_takt(&self) -> &Gang {
        &self.takt
    }

    /// (military wave 2) metres a round of walking crouched and of crawling (what a Soldatwerk steps by)
    pub fn soldat_schritt(&self) -> [f64; 2] {
        self.soldat.schritt()
    }

    /// what the workshop gives the game (its triangles, things, lamps): taken once
    pub fn innen(&mut self) -> Option<Innen> {
        self.innen.take()
    }

    /// load and drop cells around the focus -> what happened to the collision (the window puts it into the game); the scene shows
    /// the rest with the next frame
    pub fn streamen(&mut self, fokus: Vec3) -> Vec<CellEvent> {
        self.bremse.1 = self.bremse.1.wrapping_add(1);
        if self.bremse.1 % self.bremse.0 != 0 {
            return Vec::new();
        }
        let Some(st) = self.strom.as_mut() else { return Vec::new() };
        let mut ev = st.koll.update(&[fokus]);
        self.offen_nah.extend(st.nah.update(&[fokus]).into_iter().map(Posten::Ereignis));
        self.offen_fern.extend(st.fern.update(&[fokus]).into_iter().map(Posten::Ereignis));
        // ((S33) cells whose new data came: for the game's collision the old one goes and the new one comes, in one call (no tick in
        // between, so no hole under the figure or the car); the scene keeps the old picture until the new is ready)
        for (n, (s, was)) in [(&mut st.nah, "nah"), (&mut st.fern, "fern"), (&mut st.koll, "Kollision")].into_iter().enumerate() {
            for (id, warum) in s.take_swap_failures() {
                self.zeilen.push(format!("{was} {},{}: die neue Datei lässt sich nicht nehmen, die alte bleibt ({warum})", id.x, id.z));
            }
            for id in s.take_swapped() {
                self.zeilen.push(format!("{was} {},{}: frisch gebacken, getauscht", id.x, id.z));
                match n {
                    0 => self.offen_nah.push(Posten::Tausch(id)),
                    1 => self.offen_fern.push(Posten::Tausch(id)),
                    _ => ev.extend([CellEvent::Hide(id), CellEvent::Show(id)]),
                }
            }
        }
        ev
    }

    /// (S33) from now on the world on the disk is watched (nachsehen), and no file of another bake is taken; Err: it cannot be
    pub fn beobachten(&mut self) -> Result<(), String> {
        let b = Beobachter::neu(self.welt.as_ref().ok_or("ohne gebackene Welt gibt es nichts zu beobachten")?)?;
        if let Some(st) = &mut self.strom {
            for (s, x) in [&mut st.nah, &mut st.fern, &mut st.koll].into_iter().zip(&b.stand) {
                s.set_state(x);
            }
        }
        if let Some(c) = self.gpu.as_mut().and_then(|g| g.stadt.as_mut()) {
            c.nah.set_state(&b.stand[0]);
            c.fern.set_state(&b.stand[1]);
        }
        self.beobachter = Some(b);
        Ok(())
    }

    /// (S33) a look at the disk: a new bake is taken over -> whether one was (`welt` is another one then)
    pub fn nachsehen(&mut self) -> bool {
        let (Some(b), Some(w)) = (self.beobachter.as_mut(), self.welt.as_ref()) else { return false };
        match b.nachsehen(w) {
            None => false,
            Some(Err(e)) => {
                self.zeilen.push(format!("die neu gebackene Welt lässt sich nicht nehmen, die alte bleibt: {e}"));
                false
            }
            Some(Ok(c)) => {
                let zahl = |f: &dyn Fn(&WorldChange) -> usize| c.iter().map(f).sum::<usize>();
                self.zeilen.push(format!("die Welt ist neu gebacken: {} Zellen anders, {} neu, {} weg", zahl(&|c| c.changed.len()), zahl(&|c| c.added.len()), zahl(&|c| c.removed.len())));
                self.uebernehmen(c);
                true
            }
        }
    }

    /// (S33) the change of a new bake (near, far, collision) into the streamers, the scene (with its next frame) and `welt`
    pub fn uebernehmen(&mut self, c: [WorldChange; 3]) {
        if let Some(st) = &mut self.strom {
            for (s, x) in [&mut st.nah, &mut st.fern, &mut st.koll].into_iter().zip(&c) {
                s.replace_world(x);
            }
        }
        if let Some(w) = &self.welt {
            self.welt = Some(Arc::new(Welt { nah: c[0].pack.clone(), fern: c[1].pack.clone(), koll: c[2].pack.clone(), ..(**w).clone() }));
        }
        if self.gpu.is_some() {
            let [nah, fern, _] = c;
            self.neu.push([nah, fern]);
        }
    }

    /// (S33) the lines about new bakes since the last call
    pub fn zeilen(&mut self) -> Vec<String> {
        core::mem::take(&mut self.zeilen)
    }

    /// (S33) what the near cells and the stand-ins hold on the GPU: textures, materials, meshes (the tests count them over many swaps)
    pub fn gehalten(&self) -> (usize, usize, usize) {
        self.gpu.as_ref().and_then(|g| g.stadt.as_ref()).map_or((0, 0, 0), |c| {
            let (a, b) = (c.nah.held(), c.fern.held());
            (a.0 + b.0, a.1 + b.1, a.2 + b.2)
        })
    }

    /// (2026-12-15) the loading screen is up: cells, textures and meshes come as fast as they can, whatever a frame takes;
    /// false: within the budgets of a frame again
    pub fn schnell(&mut self, an: bool) {
        if an == self.eilig {
            return;
        }
        self.eilig = an;
        if let Some(st) = &mut self.strom {
            st.nah.set_params(Strom::nah_werte(an));
        }
        if let Some(g) = self.gpu.as_mut() {
            Szene::budgets(g, self.budget, an);
        }
    }

    /// how much goes up a frame
    fn budgets(g: &mut Gpu, budget: bool, eilig: bool) {
        let Some(c) = g.stadt.as_mut().filter(|_| budget) else { return };
        for (x, k) in [(&mut c.nah, 1), (&mut c.fern, 2)] {
            x.set_textures_per_update(if eilig { 0 } else { game_render3d::cells::TEXTURES_PER_UPDATE });
            x.set_bytes_per_update(if eilig { 64 * TEXTUR_BUDGET } else { k * TEXTUR_BUDGET });
            x.set_mesh_bytes_per_update(if eilig { 64 * MESH_BUDGET } else { MESH_BUDGET });
        }
    }

    /// (2026-12-15) how much of what the game begins with is there, 0 .. 1: the collision, the stand-ins and the pieces around the
    /// focus, half of it read, half of it in the picture
    pub fn fortschritt(&self, fokus: Vec3) -> f64 {
        let Some(st) = self.strom.as_ref() else { return 1.0 };
        let nah = self.soll(fokus);
        let alle = (nah + st.fern.assets().len().max(1) + st.koll.assets().len().max(1)) as f64;
        let da = (st.nah.live().len().min(nah) + st.fern.live().len() + st.koll.live().len()) as f64;
        if self.sofort() {
            return (da / alle).min(1.0);
        }
        let bild = (nah + st.fern.assets().len().max(1)) as f64;
        (0.5 * da / alle + 0.5 * ((self.stats.cells as usize).min(nah) as f64 + self.stats.fern as f64) / bild).min(1.0)
    }

    /// how many near pieces there are around the focus
    fn soll(&self, fokus: Vec3) -> usize {
        let Some(st) = self.strom.as_ref() else { return 0 };
        let r = st.nah.params().load_radius;
        self.welt.as_ref().map_or(0, |w| w.nah.cells.iter().filter(|c| st.nah.distance_sq(c.id, fokus) <= r * r).count())
    }

    /// (2026-12-15) the game may begin: the town has its collision and, where a GPU draws, everything in reach is in the picture (a
    /// script's run draws only for its shots: there the collision is enough)
    pub fn geladen(&self, fokus: Vec3) -> bool {
        self.bereit() && (self.sofort() || self.strom.is_none() || self.alles_da(fokus))
    }

    /// (the region) the town about the eye stands in the picture as it is now, its damaged houses instead of the whole ones, for so many pictures
    /// (`still`: how many it were up to the last one); what is farther off comes while one plays
    pub fn stadt_steht(&self, still: &mut u32) -> bool {
        *still = if self.stadt_fehlt() == 0 { *still + 1 } else { 0 };
        *still > STADT_STILL
    }

    /// in so many squares about the eye damaged houses are still to come
    pub fn stadt_fehlt(&self) -> usize {
        self.gpu.as_ref().and_then(|g| g.munster.as_ref()).map_or(0, |m| m.kaputte_fehlen(self.bild.ansicht.eye, STADT_NAH))
    }

    /// the whole town's collision is there (the replica's always is): from then on no ground is ever missing, wherever one goes
    pub fn bereit(&self) -> bool {
        self.strom.as_ref().is_none_or(|s| s.koll.ready_around(Vec3::ZERO, 1.0e6))
    }

    /// (before wave 5, S22) the near pieces the streamer holds around the focus
    pub fn zellen_geladen(&self) -> u32 {
        self.strom.as_ref().map_or(0, |s| s.nah.live().len() as u32)
    }

    /// (S22) everything that is wanted around the focus is in the scene: nothing loading or waiting (the pictures, the tests, the
    /// measurement and the loading screen wait for it)
    pub fn alles_da(&self, fokus: Vec3) -> bool {
        let Some(st) = self.strom.as_ref() else { return true };
        let s = st.nah.stats();
        // ((S35) a piece that only waits for its moment is there: nothing of it is to come)
        let bereit = self.horizont().waiting;
        st.ganz() && s.loading == 0 && s.ready == 0 && self.stats.waiting <= bereit && self.stats.cells + bereit >= s.live && self.stats.fern as usize >= st.fern.live().len() && st.nah.ready_around(fokus, st.nah.params().load_radius)
    }

    /// the near pieces that reach the shop door
    fn tuer_stuecke(&self) -> Vec<(CellId, Option<u64>)> {
        let Some(w) = &self.welt else { return Vec::new() };
        let k = [self.orte.werkstatt.tuer_kasten()];
        let g = Grid::new(w.nah.cell_size).unwrap_or_default();
        w.nah.cells.iter().filter(|c| game2_core::welt::betroffen_kasten(g.origin(c.id).to_array(), c.bounds.0, c.bounds.1, &k)).map(|c| (c.id, None)).collect()
    }

    fn baue(&self, dev: &Device) -> Result<Gpu, String> {
        let e = |w: &str, x: GpuError| format!("{w}: {x}");
        let mut desc = RendererDesc::new(ui::GPU_VIEW_FORMAT);
        desc.compressed_textures = true;
        let mut r = Renderer::new(dev, &desc).map_err(|x| e("Renderer", x))?;
        let mut s = Scene::new(&r).map_err(|x| e("Scene", x))?;
        if self.gelaende.as_ref().is_some_and(|g| g.land.is_some()) {
            crate::bild_land::platz_vorab(&mut r).map_err(|x| e("Platz", x))?;
        }
        crate::ledger::posten(&r, "Renderer");
        let q = klasse(dev);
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
        let boden = [[-hx, -12.0, -hz], [hx, -12.0, -hz], [hx, -12.0, hz], [-hx, -12.0, hz]];
        let gm = r.add_material(&Material::color(0.42, 0.40, 0.35)).map_err(|x| e("Boden", x))?;
        let gmesh = r.add_mesh(&MeshData { positions: &boden, normals: &[[0.0, 1.0, 0.0]; 4], uvs: &[[0.0, 0.0]; 4], indices: &[0, 2, 1, 0, 3, 2] }).map_err(|x| e("Boden", x))?;
        let heide = self.gelaende.is_some();
        // ((L2, R1) the training area without what it never draws: the town's workshop, car and bench stand 30 km away under its
        // ground (Spiel::munster_orte), and the room of the town's meshes is not reserved.  (L1's prototype --schlank also left the
        // wrecks out: bild_panzer)
        let schlank = heide;
        // (the terrain wave) the whole town lies in its valley: no plate
        let tal = self.welt.as_ref().filter(|w| !heide && w.ganze_stadt(&self.orte)).and_then(|_| if crate::flag("--ohne-tal") { None } else { crate::bild_tal::das_tal() });
        if !heide && tal.is_none() {
            s.add(Instance { mesh: gmesh, material: gm, transform: Transform::at([0.5 * (gr[0] + gr[2]), 0.0, 0.5 * (gr[1] + gr[3])]) }).map_err(|x| e("Boden", x))?;
        }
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
            let auto = vec![AutoTeil { inst: s.add(Instance { mesh: wm, material: am, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Auto", x))?, rad: None, lenkrad: false, tuer: None, lokal: Iso::IDENTITY, skala: [1.6, 1.0, 4.16] }];
            return Ok(Gpu { munster: None, tal: None, schirme: Vec::new(), r, s, q, stadt: None, origin: Origin::default(), tuer: Vec::new(), tuer_stuecke: Vec::new(), figuren: None, platzhalter: Some((fig, leute)), auto, zeit: None, waerme: false, verkehr: None, stadtleute: None, fahrten: None, bank: None, panzer: None, handwaffen: None, stadtrauch: None, autowolken: None, feuer: Default::default(), zug: None, uhr: None, laeuft: [None; MESSPLAETZE], platz: 0, schloss: None });
        };
        // ((S35) the town near and far: every live cell again (a new device))
        let mut nah = CellScene::new(&welt.nah, &welt.ordner("nah"), self.laden, &r);
        let mut fern = CellScene::new(&welt.fern, &welt.ordner("fern"), self.laden, &r);
        for (k, c) in [&mut nah, &mut fern].into_iter().enumerate() {
            // ((before wave 5, S22) the textures' files no cell needs freed on a worker)
            c.set_drop_off_thread(true);
            // ((S33) no file of another bake)
            if let Some(b) = &self.beobachter {
                c.set_state(&b.stand[k]);
            }
            // ((S31) the CPU's copies go once on the GPU)
            c.set_free_uploaded(freigeben());
        }
        // (a near piece waits until it may take its stand-in's place)
        nah.set_hold(true);
        // ((engine wave 1) the stand-ins throw the far shadows, whoever stands in their place near by)
        if !heide {
            let hoehen = welt.fern.cells.iter().fold(tal.as_ref().map_or([f64::MAX, f64::MIN], |t| crate::bild_tal::hoehen(t)), |h, c| [h[0].min(c.bounds.0[1] as f64), h[1].max(c.bounds.1[1] as f64)]);
            if hoehen[0] < hoehen[1] {
                let d = ferne_schatten(hoehen[0] - 1.0, hoehen[1] + 1.0, &q);
                s.set_far_shadows(d.as_ref()).map_err(|x| format!("{x}"))?;
                fern.set_far_casters(d.is_some());
            }
        }
        // (room in the mesh pools first: a doubling copies all of a pool; a device that refuses that much grows them as before)
        if !schlank {
            let _ = r.reserve_meshes(ECKEN, INDIZES, 0);
        }
        // ((S35) the textures' arrays exactly as large as what they may come to hold: growing, they double, and copy all they have.  In
        // the old town a place needs nearly every texture of the near world; a few more for tinted vests and what others bring)
        for (groesse, farbe, zahl) in welt.texturen().into_iter().filter(|_| !heide) {
            let _ = r.reserve_textures(groesse, farbe, zahl + if groesse == 1024 { 6 } else { 0 });
        }
        if let Some(st) = &self.strom {
            // ((S33) one whose new data is on its way comes with it: what the streamer holds is of the pack before)
            for (st, c) in [(&st.nah, &mut nah), (&st.fern, &mut fern)] {
                for id in st.live().into_iter().filter(|&id| !st.is_swapping(id)) {
                    if let Some(x) = st.cell(id) {
                        c.show(id, x).map_err(|x| e("Zelle", x))?;
                    }
                }
            }
        }
        let stadt = (!heide).then(|| Bildstadt { nah, fern, horizont: Horizon::new(NAH_TAUSCH * nah_faktor()) });
        // the workshop's furniture where orte.jfs puts the house
        // ((L2) its pictures read and unpacked beside each other first: Welt::bilder_vorab)
        let imp = if schlank {
            render3d::gltf::Imported::default()
        } else {
            let mut v = welt.bilder_vorab("werkstatt", &welt.werkstatt);
            render3d::gltf::upload_with(&mut r, &welt.werkstatt, None, &mut |k, farbe| v.nimm(k, farbe)).map_err(|x| e("Werkstatt", x))?
        };
        crate::ledger::posten(&r, "Werkstatt");
        let wi = w.iso();
        for inst in &imp.instances {
            let t = inst.transform;
            let local = Iso::new(Vec3::new(t.pos[0], t.pos[1], t.pos[2]), Quat::new(t.rot[0] as f64, t.rot[1] as f64, t.rot[2] as f64, t.rot[3] as f64));
            let g = wi.mul(&local);
            s.add(Instance { mesh: inst.mesh, material: inst.material, transform: transform(&g, t.scale) }).map_err(|x| e("Werkstatt", x))?;
        }
        // the figure: its skin, the gait on its rig
        let fdoc = &welt.figur;
        let mut v = welt.bilder_vorab("figur", fdoc);
        let fimp = render3d::gltf::upload_with(&mut r, fdoc, None, &mut |k, farbe| v.nimm(k, farbe)).map_err(|x| e("Figur", x))?;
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
        let mut spieler_teile: Vec<SkinnedPart> = parts.iter().map(|p| p.1).collect();
        // ((2026-12-25) the crews in their sides' uniforms, before the player's soldier: the two share the cloth)
        let mut stoffe = crate::mannschaft::Stoffe::default();
        let mannschaft = match heide && crate::mannschaft::Mannschaft::gebacken(&welt, &self.uniform) {
            true => Some(crate::mannschaft::Mannschaft::laden(&mut r, &mut stoffe, &welt, &self.uniform, &self.gd, &self.fd)?),
            false => None,
        };
        // (Munster: on the training area he and the crews wear olive where no soldiers are baked)
        if heide && mannschaft.is_none() {
            for (k, m) in fdoc.materials.iter().enumerate() {
                let ton = match m.name.as_str() {
                    "weste" => [0.62, 0.92, 0.42],
                    "hose" => [0.55, 0.78, 0.38],
                    "hemd" => [0.20, 0.27, 0.12],
                    "muetze" => [0.50, 0.75, 0.36],
                    _ => continue,
                };
                let neu = material_getoent(&mut r, fdoc, k, ton, &|k, farbe| welt.bild("figur", k, farbe)).map_err(|x| e("Uniform", x))?;
                let alt = fimp.materials.get(k).copied();
                for x in spieler_teile.iter_mut().filter(|x| Some(x.material) == alt) {
                    x.material = neu;
                }
            }
        }
        let mut besatzung = Vec::new();
        for _ in 0..if heide && mannschaft.is_none() { BESATZUNG } else { 0 } {
            besatzung.push(neu_figur(&mut r, &mut s, spieler_teile.clone())?);
        }
        let spieler = neu_figur(&mut r, &mut s, spieler_teile)?;
        let mut leute = Vec::new();
        for p in &self.orte.leute {
            // the vest in the person's colour (the wool's texture tinted: the colour over the style sample's)
            let mut ps: Vec<SkinnedPart> = parts.iter().map(|p| p.1).collect();
            if let Some(wm) = weste {
                let orig = [0x3d as f32 / 255.0, 0x3a as f32 / 255.0, 0x36 as f32 / 255.0];
                let tint = [0, 1, 2].map(|k| (linear(p.weste[k]) / linear(orig[k])).clamp(0.0, 4.0));
                let neu = material_getoent(&mut r, fdoc, wm, tint, &|k, farbe| welt.bild("figur", k, farbe)).map_err(|x| e("Weste", x))?;
                let alt = fimp.materials.get(wm).copied();
                for x in ps.iter_mut() {
                    if Some(x.material) == alt {
                        x.material = neu;
                    }
                }
            }
            leute.push(neu_figur(&mut r, &mut s, ps)?);
        }
        // ((military wave 2) the soldier: on the training area, where his model is baked; else the figure in olive as before)
        let mut name = format!("munster_soldat_{}", self.uniform);
        if !welt.hat_munster(&name) {
            name = String::from("munster_soldat");
        }
        let mut arme = None;
        let soldat = match welt.munster.as_ref().filter(|_| heide && welt.hat_munster(&name)) {
            Some(_) => {
                let (modell, doc, imp) = crate::mannschaft::Soldatenmodell::laden_mit(&mut r, &mut stoffe, &welt, &name)?;
                let fig = modell.figur(&mut r, &mut s).map_err(|x| e("Soldat", x))?;
                let srig = modell.rig;
                let haltungen = Haltungen::neu(&self.soldat, &srig.skeleton)?;
                // (2026-12-29) his arms once more, before the camera
                arme = Some(crate::bild_arme::Arme::neu(&mut r, &mut s, &doc, &imp, &srig, &haltungen, &game2_core::handwaffen::Handwaffe::alle()?)?);
                Some(Soldatfigur { gang: Gang::neu(&self.gd, &srig.skeleton)?, fahrer: Fahrer::neu(&self.fd, &srig.skeleton)?, haltungen, puffer: Puffer::neu(&srig.skeleton), fig, rig: srig })
            }
            None => None,
        };
        let figuren = Figuren { rig, gang, fahrer, spieler, leute, besatzung, mannschaft, soldat };
        // the car: its body with the chassis, the wheels by their names' end (vl, vr, hl, hr: the vehicle's wheels 0 to 3)
        let adoc = &welt.auto;
        let aimp = if schlank { render3d::gltf::Imported::default() } else { render3d::gltf::upload_with(&mut r, adoc, None, &mut |k, farbe| welt.bild("auto", k, farbe)).map_err(|x| e("Auto", x))? };
        crate::ledger::posten(&r, "Figuren, Wagen");
        let dreh = Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI);
        let koerper = auto_koerper();
        let mut auto = Vec::new();
        for (i, inst) in adoc.instances(None).iter().zip(&aimp.instances) {
            let name = &adoc.nodes[i.node].name;
            let rad = ["vl", "vr", "hl", "hr"].iter().position(|k| name.ends_with(&format!(" {k}")) && ["reifen", "reifenband", "felge", "speichen", "nabe"].iter().any(|p| name.starts_with(p)));
            let (m, skala) = zerlegen(&i.world);
            let lenkrad = name == "lenkrad";
            // (wave 5, part 2: the rear doors open for a passenger)
            let tuer = ["hr", "hl"].iter().position(|k| ["tuergriff", "tuerband"].iter().any(|p| *name == format!("{p} {k}")));
            let mut mesh = inst.mesh;
            if name == "karosserie" && m == Iso::IDENTITY {
                let (wanne, blaetter) = crate::bild_fahrten::tueren_schneiden(&mut r, &adoc.meshes[i.mesh].primitives[i.primitive]).map_err(|x| e("Auto", x))?;
                mesh = wanne;
                for (k, b) in blaetter.into_iter().enumerate() {
                    let id = s.add(Instance { mesh: b, material: inst.material, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Auto", x))?;
                    auto.push(AutoTeil { inst: id, rad: None, lenkrad: false, tuer: Some(k), lokal: m, skala });
                }
            }
            let lokal = match rad {
                Some(k) => {
                    let (x, z) = ([RAD_SPUR, -RAD_SPUR, RAD_SPUR, -RAD_SPUR][k], [RAD_ACHSE, RAD_ACHSE, -RAD_ACHSE, -RAD_ACHSE][k]);
                    Iso::new(Vec3::ZERO, dreh).mul(&Iso::at(Vec3::new(-x, -RAD_RADIUS, -z))).mul(&m)
                }
                None if lenkrad || tuer.is_some() => m,
                None => koerper.mul(&m),
            };
            let id = s.add(Instance { mesh, material: inst.material, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Auto", x))?;
            auto.push(AutoTeil { inst: id, rad, lenkrad, tuer, lokal, skala });
        }
        // the lamps of the workshop.  ((2026-12-15, the user: the light goes through their shades) down out of the shade, a cone
        // from the bulb to its rim (20 cm wide, 9 cm under the bulb: 65 degrees), the part the enamel throws back added;
        // render3d's lights know no shadow)
        if let Some(innen) = self.innen.as_ref().filter(|_| !heide) {
            let unten = [0.0, -1.0, 0.0];
            let mut lights: Vec<Light> = innen
                .lampen
                .iter()
                .flat_map(|p| {
                    let kegel = Light { kind: LightKind::Spot { inner: LAMPE_INNEN, outer: LAMPE_AUSSEN }, direction: unten, ..Light::point((*p - Vec3::new(0.0, 0.02, 0.0)).to_array(), w.licht_farbe, w.licht_staerke * LAMPE_SCHIRM, Some(w.licht_reichweite)) };
                    // (what the lit floor throws back into the room: a weak light below the lamp)
                    let boden = Light::point((*p - Vec3::new(0.0, LAMPE_TIEFER, 0.0)).to_array(), w.licht_farbe, w.licht_staerke * LAMPE_BODEN, Some(w.licht_reichweite));
                    [kegel, boden]
                })
                .collect();
            // (wave 5 part 2) castle Hohenkalm's rooms
            if welt.hat_modell("schloss_teile") {
                lights.extend(crate::schloss_zeigen::Teile::lampen(&game2_core::schloss::Daten::eingebaut()?, w.licht_farbe, w.licht_staerke));
            }
            s.set_lights(&lights).map_err(|x| e("Licht", x))?;
        }
        let schloss = if heide { None } else { crate::schloss_zeigen::Teile::neu(&mut r, &mut s, &welt)? };
        // (wave 5) the town's life
        // (only where the town's life is: the quarter of the tests starts without loading them)
        let verkehr = if !heide && welt.ganze_stadt(&self.orte) && !crate::flag("--ohne-leben") || self.fuhrpark { Some(crate::bild_verkehr::Teile::neu(&mut r, &mut s, &welt)?) } else { None };
        let stadtleute = if !heide && welt.ganze_stadt(&self.orte) && !crate::flag("--ohne-leben") || self.fuhrpark { Some(crate::bild_leute::Teile::neu(&mut r, &mut s, &welt)?) } else { None };
        let fahrten = if stadtleute.is_some() { Some(crate::bild_fahrten::Teile::neu(&mut r, &mut s, &welt, &figuren.rig.skeleton)?) } else { None };
        crate::ledger::posten(&r, "Verkehr, Leute");
        let bank = if schlank { None } else { crate::bild_bank::Teile::neu(&mut r, &mut s, &welt)? };
        crate::ledger::posten(&r, "Werkbank");
        // (the training area's vehicles, then its ground: nothing of them is in the town)
        let (panzer, munster, handwaffen) = match &self.gelaende {
            Some(g) => {
                // (the infantry's range has lamps; the smoke adds its own lights to them)
                s.set_lights(&crate::bild_schiessbahn::lichter(g)).map_err(|x| e("Licht", x))?;
                let panzer = crate::bild_panzer::Teile::neu(&mut r, &mut s, &welt, g, q.smoke.as_ref(), self.sofort())?;
                crate::ledger::posten(&r, "Fahrzeuge");
                let munster = crate::bild_munster::Teile::neu(&mut r, &mut s, &welt, g, &q)?;
                crate::ledger::posten(&r, "Übungsplatz");
                let mut waffen = crate::bild_handwaffe::Teile::neu(&mut r, &mut s, &welt)?;
                waffen.arme = arme.take();
                crate::ledger::posten(&r, "Waffen");
                // ((L2, R1) all it draws is up now: what growing by doubling left empty in the texture arrays and the meshes' pools goes,
                // an eighth more stays for what comes in play (craters))
                // (a region comes and goes square by square: its room stays)
                let frei = if g.land.is_some() { crate::bild_land::platz(&mut r) } else { r.trim() }.map_err(|x| e("Platz", x))?;
                crate::ledger::posten(&r, &format!("Zuschnitt ({:.0} MB frei)", frei as f64 / 1e6));
                (Some(panzer), Some(munster), Some(waffen))
            }
            None => (None, None, None),
        };
        // (the terrain wave) the valley: its ground, woods, fields, ways, the river outside the town
        let tal = match &tal {
            Some(t) => {
                let vorher = r.texture_classes();
                let t = crate::bild_tal::Teile::neu(&mut r, &mut s, &welt, t, &q)?;
                // (its textures came before most of the town's: room for theirs beside them, or the arrays would double)
                for (groesse, farbe, zahl) in welt.texturen() {
                    let da = |l: &[(u32, bool, u32, u32, u64)]| l.iter().find(|c| (c.0, c.1) == (groesse, farbe)).map_or(0, |c| c.2);
                    let dazu = da(&r.texture_classes()).saturating_sub(da(&vorher));
                    let _ = r.reserve_textures(groesse, farbe, zahl + dazu + if groesse == 1024 { 6 } else { 0 });
                }
                crate::ledger::posten(&r, "Tal");
                Some(t)
            }
            None => None,
        };
        // (engine wave 1) smoke and dust where the town's life is
        let stadtrauch = if !heide && verkehr.is_some() && !self.fuhrpark { Some(crate::stadtrauch::Stadtrauch::neu(&mut s, q.smoke.as_ref()).map_err(|x| e("Rauch", x))?) } else { None };
        // (a jet goes a long way between two pictures: the origin of the land around it moves in larger steps, for with each of them every
        // instance goes up anew and the smoke in the air is gone)
        // (the terrain wave: the valley's woods are as many)
        let origin = if heide || tal.is_some() { Origin::new(2048.0) } else { Origin::default() };
        let mut g = Gpu { munster, tal, schirme: Vec::new(), r, s, q, stadt, origin, tuer: Vec::new(), tuer_stuecke: self.tuer_stuecke(), figuren: Some(figuren), platzhalter: None, auto, zeit: None, waerme: false, verkehr, stadtleute, fahrten, bank, panzer, handwaffen, zug: if stadtrauch.is_some() { Some(crate::bild_zug::Teile::neu(&welt)?) } else { None }, stadtrauch, autowolken: None, feuer: Default::default(), uhr: dev.create_timestamps(2 * MESSPLAETZE as u32).ok(), laeuft: [None; MESSPLAETZE], platz: 0, schloss };
        Szene::budgets(&mut g, self.budget, self.eilig);
        Ok(g)
    }

    /// everything into the scene for a frame of w x h
    pub fn prepare(&mut self, w: u32, h: u32) -> gpu::Result<()> {
        let sofort = self.sofort() && !self.geduldig;
        // (Munster) the magnification of the Tiger's sight: the pieces in full detail and the sun's shadows reach as much farther
        let nah = self.bild.leben.gefecht.meiner().filter(|p| self.bild.im_panzer && p.platz == game2_core::panzer::Platz::Richtschuetze).map_or(1.0, |p| p.zoom.clamp(1.0, 2.6));
        let ort = match &self.gelaende { Some(g) if g.land.is_some() => Ort::Land, Some(_) => Ort::Heide, None => Ort::Stadt };
        let Some(g) = self.gpu.as_mut() else { return Ok(()) };
        // (over open land one looks farther)
        let weit = if self.gelaende.is_some() { 1.9 * SCHATTEN } else { SCHATTEN };
        if let Some(sh) = g.s.shadows().filter(|sh| (sh.distance - weit * nah).abs() > 0.5) {
            g.s.set_shadows(Some(&Shadows { distance: weit * nah, ..sh }))?;
        }
        // ((S35) the town: the stand-ins, then the near pieces, each in the place of its stand-in)
        if let (Some(c), Some(st), false) = (g.stadt.as_mut(), self.strom.as_mut(), self.halt) {
            // ((S33) a new pack first: the streamers' cells have its numbers already.  A cell whose new data is on its way waits
            // for it)
            for [n, f] in self.neu.drain(..) {
                c.nah.replace_world(&n, &mut g.r, &mut g.s)?;
                c.fern.replace_world(&f, &mut g.r, &mut g.s)?;
            }
            for (offen, cells, st) in [(&mut self.offen_fern, &mut c.fern, &st.fern), (&mut self.offen_nah, &mut c.nah, &st.nah)] {
                for p in offen.drain(..) {
                    match p {
                        Posten::Ereignis(CellEvent::Show(id)) if st.is_swapping(id) => {}
                        Posten::Ereignis(ev) => cells.apply(&ev, st, &mut g.r, &mut g.s)?,
                        Posten::Tausch(id) => {
                            if let Some(x) = st.cell(id).filter(|_| !st.is_swapping(id)) {
                                cells.swap(id, x, &mut g.r, &mut g.s)?;
                            }
                        }
                    }
                }
            }
            let t = {
                let (s, c) = physics::math::sincos(0.5 * self.bild.fov);
                s / c
            };
            let auge = Eye { view: self.bild.ansicht, half: t, aspect: w as f64 / h.max(1) as f64 };
            let mut summe = (0, 0, 0);
            // (a script's headless run draws only for its shots, offscreen pictures want everything: there the cells that wait
            // for textures come in at once)
            for n in 0..400 {
                // (Munster: through the Tiger's sight what is far is seen as near: full detail up to there)
                c.horizont.set_at_once(NAH_TAUSCH * nah_faktor() * nah);
                let f = c.fern.update(&st.fern, &mut g.r, &mut g.s)?;
                c.horizont.before(&mut c.nah, &st.nah, &c.fern, &st.fern, &auge, sofort || self.eilig);
                // ((L1) the stress test: the near pieces' meshes denser, game2 --dreiecke-mal N: 4^N times their triangles)
                g.r.set_mesh_stress(dreiecke_mal());
                let k = c.nah.update(&st.nah, &mut g.r, &mut g.s);
                g.r.set_mesh_stress(0);
                let k = k?;
                c.horizont.after(&c.nah, &mut c.fern, &mut g.r, &mut g.s)?;
                for x in [f, k] {
                    summe = (summe.0 + x.textures_up, summe.1 + x.cells_up, summe.2 + x.triangles_up);
                }
                (self.stats.cells, self.stats.fern, self.stats.waiting) = (k.shown, f.shown, f.waiting + k.waiting);
                if !sofort || f.waiting + k.waiting == 0 || n == 399 {
                    break;
                }
            }
            (self.stats.textures_up, self.stats.cells_up, self.stats.triangles_up) = summe;
        }
        crate::stoppuhr::runde("s.stadt");
        // the light of the time of day and the weather
        if g.zeit != Some((self.bild.zeit, self.bild.wetter)) {
            let mut l = licht(ort, self.bild.zeit, self.bild.wetter);
            // ((the region) each land has its own clouds (one of 241 skies), and the mist lies in its valleys: the lowest fifth of it)
            if let Some(land) = self.gelaende.as_ref().and_then(|g| g.land) {
                if let Some(b) = l.luft.clouds.as_mut().and_then(|c| c.body.as_mut()) {
                    b.seed = (land.0.seed % 241) as u32;
                }
                if let Some(f) = l.luft.fog.as_mut() {
                    f.base = crate::luft::talhoehe(&land.0.feld.v);
                }
            }
            einstellen(&mut g.s, &g.q, &l)?;
            if let Some(p) = &mut g.panzer {
                p.rauch.stufe = stufe(&l);
            }
            g.zeit = Some((self.bild.zeit, self.bild.wetter));
            // (the light has put its own grade on)
            g.waerme = false;
        }
        if g.waerme != self.bild.waerme {
            g.waerme = self.bild.waerme;
            if let Some(p) = &g.panzer {
                p.erwaermen(&mut g.r, g.waerme.then(|| 1.0 / g.s.exposure().max(1e-6)))?;
            }
            let l = licht(ort, self.bild.zeit, self.bild.wetter);
            g.s.set_grading(Some(&if g.waerme { waermebild()? } else { toenung(&l)? }))?;
            g.s.set_temporal_cut();
        }
        // (the clouds and the mist drift by the scene's clock; on the training area bild_panzer.rs sets it)
        if g.panzer.is_none() {
            let (vorher, jetzt) = (self.uhr.0, self.bild.leben.takt);
            if vorher.is_finite() {
                self.uhr.1 += ((jetzt - vorher) * game2_core::spiel::DT).clamp(0.0, 1.0);
            }
            self.uhr.0 = jetzt;
            g.s.set_time(self.uhr.1);
        }
        crate::stoppuhr::runde("s.licht");
        // the door's leaves: found once their piece is in the scene (it goes when the figure is far away, and its instances with it: then
        // they are found again when it comes back; far away the stand-in has a shut door)
        if let (Some(c), Some(st)) = (g.stadt.as_ref(), self.strom.as_ref()) {
            for (id, gesehen) in g.tuer_stuecke.iter_mut() {
                let jetzt = c.nah.placing(*id);
                if jetzt == *gesehen {
                    continue;
                }
                *gesehen = jetzt;
                g.tuer.retain(|t| t.0 != *id);
                let Some(x) = st.nah.cell(*id).filter(|_| jetzt.is_some()) else { continue };
                let ws = &self.orte.werkstatt;
                let kasten = ws.tuer_kasten();
                let (lo, hi) = kasten.welt();
                let o = Vec3::from(x.data.origin());
                let ids = c.nah.instances(*id);
                let mitte = 0.5 * (ws.tuer.fluegel[0].angel[0] + ws.tuer.fluegel[1].angel[0]);
                // ((S31) the streamer's copy of the meshes went (release_meshes) and the cell came into a new scene (a new device):
                // its file once more for the leaves)
                let kopie = if x.meshes_released() {
                    self.welt.as_ref().and_then(|w| plat::read_file(&format!("{}/{}", w.ordner("nah"), cell_path(*id)))).and_then(|b| CellData::decode(&b).ok()).map(|d| d.meshes)
                } else {
                    None
                };
                let meshes = kopie.as_deref().unwrap_or(&x.data.meshes[..]);
                for (k, inst) in x.data.instances.iter().enumerate() {
                    let Some(m) = meshes.get(inst.mesh as usize) else { continue };
                    // a part of the leaves: every corner of its mesh, placed, in the box of the house's frame (first the boxes
                    // around both in the town, to pass most of the instances by quickly)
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
                        let hx = ws.haus((p(&a) + p(&b)) * 0.5).x;
                        let fl = if (hx < mitte) == (ws.tuer.fluegel[0].angel[0] < mitte) { 0 } else { 1 };
                        if let Some(&inst) = ids.get(k) {
                            g.tuer.push((*id, inst, fl, g.s.transform(inst)?));
                        }
                    }
                }
            }
            self.stats.tuer_teile = g.tuer.len() as u32;
        }
        // ((S31) the meshes of the cells just put up leave the CPU, now that the door's leaves are found among them)
        if let (Some(c), Some(st)) = (g.stadt.as_mut(), self.strom.as_mut()) {
            self.stats.freigegeben += c.nah.release_meshes(&mut st.nah) + c.fern.release_meshes(&mut st.fern);
        }
        for (_, id, fl, t0) in &g.tuer {
            let (angel, q) = game2_core::spiel::fluegel_drehung(&self.orte, *fl, self.bild.tuer);
            let p0 = Vec3::new(t0.pos[0], t0.pos[1], t0.pos[2]);
            let pos = angel + q.rotate(p0 - angel);
            let r0 = Quat::new(t0.rot[0] as f64, t0.rot[1] as f64, t0.rot[2] as f64, t0.rot[3] as f64);
            g.s.set_transform(*id, &transform(&Iso::new(pos, q.mul(r0)), t0.scale))?;
        }
        crate::stoppuhr::runde("s.tueren");
        // the figures ((wave 5, the story) where the suitcase hangs; (military wave 2) where the player's right hand is: a weapon over the
        // shoulder is put there)
        let mut griff: Option<Iso> = None;
        let mut hand: Option<(Iso, bool)> = None;
        let mut kiste: Option<Iso> = None;
        if let Some(fg) = g.figuren.as_mut() {
            let sk = &fg.rig.skeleton;
            let base = fg.rig.base;
            // ((terrain wave) in the town the feet stand on the slope, the body stays upright: every joint as much higher as the ground is
            // under it (bild_leute.rs does the same for the people); not in the air and not on an upper floor)
            let (gelaende, stadt) = (&self.orte.gelaende, g.panzer.is_none());
            let am_hang = |m: &mut [anim::Transform], fb: &Figurbild| {
                let hoch = gelaende.ueber(fb.ort);
                let anteil = if stadt && hoch > -1.0 { 1.0 - physics::math::clamp((hoch - 0.4) / 0.4, 0.0, 1.0) } else { 0.0 };
                if anteil == 0.0 {
                    return;
                }
                let zurueck = Quat::from_axis_angle(Vec3::Y, fb.gier + core::f64::consts::PI).mul(base.rot).conjugate();
                let (auf, n) = (zurueck.rotate(Vec3::Y), zurueck.rotate(crate::bild_leute::neigung(gelaende, fb.ort, fb.gier) * anteil));
                for t in m {
                    t.pos += auf * n.dot(t.pos);
                }
            };
            // (-> how high its pose lifts it)
            let setze = |f: &mut Figur3, fb: &Figurbild, s: &mut Scene, gang: &Gang| -> gpu::Result<f64> {
                let hoch = fb.gang.pose(gang, sk, &mut f.pose, &mut f.tmp);
                sk.model(&f.pose, &mut f.model);
                am_hang(&mut f.model, fb);
                let place = game::Transform::new(fb.ort + Vec3::new(0.0, hoch, 0.0), Quat::from_axis_angle(Vec3::Y, fb.gier + core::f64::consts::PI));
                let place = game::Transform::new(place.pos, place.rot.mul(base.rot));
                f.fig.update(s, &place, &f.model)?;
                Ok(hoch)
            };
            let luke = g.panzer.as_ref().and_then(|p| p.in_der_luke(&self.bild.leben.gefecht));
            // (Munster) the crews beside the guns walk
            let mann = |m: &game2_core::anhaenger::Mann, gang: &Gang| {
                let rund = m.weg / gang.schritt[usize::from(m.tempo > 0.5 * (gang.tempo[1] + gang.tempo[2]))].max(0.1);
                let zeit = 10.0 + self.bild.leben.takt * game2_core::spiel::DT + 1.7 * m.gier;
                let dauer = gang.clips[0].duration();
                let gang = Gangwerk { phase: rund - rund as i64 as f64, zeit: zeit - (zeit / dauer) as i64 as f64 * dauer, tempo: m.tempo, luft: 0.0 };
                Figurbild { ort: m.ort, gier: m.gier, gang }
            };
            let fuehrer = g.panzer.as_ref().and_then(|p| p.geschuetzfuehrer(&self.bild.leben.gefecht));
            // ((military wave 2) the soldier where he is baked: the player's figure goes under the ground, he takes its place in each case)
            if let Some(x) = fg.soldat.as_mut() {
                let sitz = g.panzer.as_ref().and_then(|p| p.sitz(&self.bild.leben.gefecht));
                let lage = match (&self.bild.figur, luke, fuehrer, sitz) {
                    (Some(fb), ..) => Spielerlage::Fuss(*fb, self.bild.soldat),
                    (None, Some((ort, gier)), ..) => Spielerlage::Fuss(Figurbild { ort, gier, gang: Gangwerk::default() }, None),
                    (None, None, Some(m), _) => Spielerlage::Fuss(mann(&m, &x.gang), None),
                    (None, None, None, Some((i, lenk))) => Spielerlage::Sitz(i, lenk),
                    _ => Spielerlage::Weg,
                };
                let ort = x.stellen(&lage, &mut g.s, &self.fd)?;
                // (the weapon over the shoulder in his right hand, by its grip)
                if let (Some(ort), Spielerlage::Fuss(_, Some((b, _)))) = (ort, &lage) {
                    let i = b.waffe.and_then(|k| game2_core::soldat::waffe_iso(&ort, &x.fig.model, &x.haltungen, k));
                    // (a drone's box between both hands: it is drawn where they have it)
                    if b.waffe.is_some_and(|k| k >= game2_core::soldat::KISTE) {
                        kiste = i;
                    } else {
                        hand = i.map(|i| (i, true));
                    }
                }
            }
            let weg = Figurbild { ort: Vec3::new(0.0, -50.0, 0.0), gier: 0.0, gang: Gangwerk::default() };
            let spieler = if fg.soldat.is_some() { None } else { self.bild.figur };
            match &spieler {
                _ if fg.soldat.is_some() => {
                    setze(&mut fg.spieler, &weg, &mut g.s, &fg.gang)?;
                }
                // (wave 5, the story) the new arrival carries his suitcase
                Some(fb) if self.bild.leben.zug.koffer && g.zug.is_some() && !self.bild.leben.fahrten.haelt() => {
                    let f = &mut fg.spieler;
                    let hoch = fb.gang.pose(&fg.gang, sk, &mut f.pose, &mut f.tmp);
                    crate::bild_zug::tragen(sk, &fg.gang, &fg.fahrer, &mut f.pose, &mut f.tmp[0]);
                    sk.model(&f.pose, &mut f.model);
                    am_hang(&mut f.model, fb);
                    let place = game::Transform::new(fb.ort + Vec3::new(0.0, hoch, 0.0), Quat::from_axis_angle(Vec3::Y, fb.gier + core::f64::consts::PI).mul(base.rot));
                    griff = crate::bild_zug::griff(sk, &f.model, &Iso::new(place.pos, place.rot), fb.gier);
                    f.fig.update(&mut g.s, &place, &f.model)?;
                }
                // (wave 5, part 2) with something in the hands: the arms around it, and it goes where they are
                Some(fb) if self.bild.leben.fahrten.haelt() && g.fahrten.is_some() => {
                    let (st, f) = (&self.bild.leben.fahrten, &mut fg.spieler);
                    let hoch = fb.gang.pose(&fg.gang, sk, &mut f.pose, &mut f.tmp);
                    if let Some(t) = &mut g.fahrten {
                        t.halten(st, sk, &mut f.pose);
                        sk.model(&f.pose, &mut f.model);
                        am_hang(&mut f.model, fb);
                        let rot = Quat::from_axis_angle(Vec3::Y, fb.gier + core::f64::consts::PI).mul(base.rot);
                        let place = game::Transform::new(fb.ort + Vec3::new(0.0, hoch, 0.0), rot);
                        t.gehalten(st, &Iso::new(place.pos, rot), &f.model);
                        f.fig.update(&mut g.s, &place, &f.model)?;
                    }
                }
                Some(fb) => {
                    let hoch = setze(&mut fg.spieler, fb, &mut g.s, &fg.gang)?;
                    if let Some(m) = sk.find("hand_r").and_then(|k| fg.spieler.model.get(k)) {
                        let ort = Iso::new(fb.ort + Vec3::new(0.0, hoch, 0.0), Quat::from_axis_angle(Vec3::Y, fb.gier + core::f64::consts::PI).mul(base.rot));
                        hand = Some((ort.mul(&Iso::new(m.pos, m.rot)), false));
                    }
                }
                None if self.bild.faehrt => {
                    // (S18) driving: the figure sits at the wheel, its hands where the steering wheel's turn puts them
                    let f = &mut fg.spieler;
                    fg.fahrer.pose(sk, self.bild.lenkrad * self.fd.bereich().1, &mut f.pose);
                    sk.model(&f.pose, &mut f.model);
                    let place = self.bild.auto.mul(&auto_koerper()).mul(&Iso::at(self.fd.wurzel));
                    let place = game::Transform::new(place.pos, place.rot.mul(base.rot));
                    f.fig.update(&mut g.s, &place, &f.model)?;
                }
                // (Munster) it stands in the Tiger's hatch
                None if luke.is_some() => {
                    let (ort, gier) = luke.unwrap_or((Vec3::ZERO, 0.0));
                    let fb = Figurbild { ort, gier, gang: Gangwerk::default() };
                    setze(&mut fg.spieler, &fb, &mut g.s, &fg.gang)?;
                }
                None if fuehrer.is_some() => {
                    let fb = mann(&fuehrer.unwrap_or_default(), &fg.gang);
                    setze(&mut fg.spieler, &fb, &mut g.s, &fg.gang)?;
                }
                None if g.panzer.as_ref().is_some_and(|p| p.sitz(&self.bild.leben.gefecht).is_some()) => {
                    // (Munster) in an open vehicle, in a cockpit: it sits in its place
                    if let Some((i, lenk)) = g.panzer.as_ref().and_then(|p| p.sitz(&self.bild.leben.gefecht)) {
                        sitzen(&mut fg.spieler, &fg.fahrer, sk, base.rot, &mut g.s, &i, lenk * self.fd.bereich().1)?;
                    }
                }
                None => {
                    // (the camera's eye too near: the figure is put away under the ground)
                    let fb = Figurbild { ort: Vec3::new(0.0, -50.0, 0.0), gier: 0.0, gang: Gangwerk::default() };
                    setze(&mut fg.spieler, &fb, &mut g.s, &fg.gang)?;
                }
            }
            // (Munster) the crews one sees sitting
            if !fg.besatzung.is_empty() || fg.mannschaft.is_some() {
                let plaetze = g.panzer.as_ref().map_or(Vec::new(), |p| p.sitze(&self.bild.leben.gefecht, self.bild.ansicht.eye));
                // (on a bed with a load on it only those sit who have room for their legs)
                let last = &self.bild.leben.munster.ladung;
                let plaetze: Vec<_> = plaetze.into_iter().filter(|i| crate::bild_ladung::beinfreiheit(last, &i.1)).collect();
                let stehen = g.panzer.as_ref().map_or(Vec::new(), |p| p.mannschaft(&self.bild.leben.gefecht, self.bild.ansicht.eye));
                if let Some(t) = fg.mannschaft.as_mut() {
                    use crate::mannschaft::{Lage, naechste};
                    let sitzt = plaetze.iter().map(|&(w, i)| (w, Lage::Sitzt(i)));
                    let alle = sitzt.chain(stehen.iter().map(|&(w, m)| (w, Lage::Steht(m)))).collect();
                    let leute = naechste(alle, self.bild.ansicht.eye, BESATZUNG);
                    t.setzen(&mut g.r, &mut g.s, &leute, &mann)?;
                }
                let unten = Iso::at(Vec3::new(0.0, -300.0, 0.0));
                for (k, f) in fg.besatzung.iter_mut().enumerate() {
                    if let Some(m) = k.checked_sub(plaetze.len()).and_then(|k| stehen.get(k)) {
                        setze(f, &mann(&m.1, &fg.gang), &mut g.s, &fg.gang)?;
                        continue;
                    }
                    sitzen(f, &fg.fahrer, sk, base.rot, &mut g.s, plaetze.get(k).map_or(&unten, |x| &x.1), 0.0)?;
                }
            }
            for (f, fb) in fg.leute.iter_mut().zip(&self.bild.leute) {
                setze(f, fb, &mut g.s, &fg.gang)?;
            }
        }
        crate::stoppuhr::runde("s.figuren");
        let munster = &mut self.bild.leben.munster;
        if let (Some(i), Some(l)) = (kiste, munster.traegt.and_then(|n| munster.ladung.get_mut(n))) {
            l.1 = Some(i);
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
                None => match t.tuer.map(|k| (k, self.bild.leben.fahrten.tuer[k])) {
                    Some((k, offen)) if offen > 0.0 => self.bild.auto.mul(&koerper).mul(&crate::bild_fahrten::tuer_dreh(k, offen)).mul(&t.lokal),
                    Some(_) => self.bild.auto.mul(&koerper.mul(&t.lokal)),
                    None => self.bild.auto.mul(&t.lokal),
                },
            };
            g.s.set_transform(t.inst, &transform(&welt, t.skala))?;
        }
        crate::stoppuhr::runde("s.auto");
        // (wave 5) the town's life
        let leben = &self.bild.leben;
        if let Some(h) = g.schloss.as_mut() {
            h.setzen(&mut g.s, &leben.schloss, self.bild.zeit, leben.takt)?;
        }
        if let Some(v) = g.verkehr.as_mut() {
            v.setzen(&mut g.r, &mut g.s, &leben.verkehr, leben.takt)?;
        }
        if let Some(l) = g.stadtleute.as_mut() {
            l.setzen(&mut g.r, &mut g.s, &leben.leute, leben.takt)?;
        }
        if let Some(f) = g.fahrten.as_mut() {
            f.setzen(&mut g.s, &leben.fahrten, &self.orte)?;
        }
        crate::stoppuhr::runde("s.stadtleben");
        if let Some(hw) = g.handwaffen.as_mut() {
            let fx = g.panzer.as_mut().map(|p| &mut p.rauch().fx);
            let gel = self.gelaende.clone();
            if let Some(gel) = gel {
                hw.setzen(&mut g.s, fx, &gel, &leben.waffe, &self.bild.ansicht, hand)?;
                let (sn, cs) = physics::math::sincos(0.5 * self.bild.fov);
                let sofort = !matches!(self.laden, Loading::Background) && !self.geduldig;
                hw.strom(&mut g.r, &leben.waffe, self.bild.ansicht.eye, 0.5 * h as f64 * cs / sn.max(1e-6), sofort)?;
            }
        }
        crate::stoppuhr::runde("s.handwaffen");
        if let Some(p) = g.panzer.as_mut() {
            if let Some((st, art)) = leben.lage.as_deref().and_then(|l| leben.gefecht.panzer.get(l.nr)).and_then(|st| Some((st, game2_core::bauart::Art::von_nr(st.art)?))) {
                p.rauch().eigene.extend(crate::schirme::licht(art, &st.lage, self.bild.ansicht.eye));
            }
            if let Some(gel) = self.gelaende.as_deref() {
                p.rauch().eigene.extend(crate::bild_kaserne::lichter(gel, self.bild.ansicht.eye, matches!(self.bild.zeit, Tageszeit::Daemmerung | Tageszeit::Nacht)));
            }
            p.setzen(&mut g.s, &leben.gefecht, leben.takt, self.bild.im_panzer, self.bild.ansicht.eye)?;
            crate::stoppuhr::runde("s.fahrzeuge");
            // ((L1, L2 R2: --mip-strom) the vehicles' textures as large as they are seen)
            let (sn, cs) = physics::math::sincos(0.5 * self.bild.fov);
            p.mip_strom(&mut g.r, &leben.gefecht, self.bild.ansicht.eye, 0.5 * h as f64 * cs / sn.max(1e-6))?;
            crate::stoppuhr::runde("s.mips");
            let kabine = leben.lage.as_deref().and_then(|l| leben.gefecht.panzer.get(l.nr).and_then(|st| Some((&st.lage, p.zentrale(st.art)?, l))));
            crate::schirme::Teile::setzen(&mut g.schirme, &mut g.r, &mut g.s, kabine, self.gelaende.as_ref(), self.bild.ansicht.eye, !matches!(self.laden, Loading::Background))?;
        }
        crate::stoppuhr::runde("s.schirme");
        if let Some(z) = g.zug.as_mut() {
            z.setzen(&mut g.r, &mut g.s, &leben.zug, griff)?;
        }
        if let Some(r) = g.stadtrauch.as_mut() {
            r.zug = leben.zug.zug;
            r.setzen(&mut g.s, leben.takt, self.bild.ansicht.eye, &leben.verkehr.wagen, &self.bild.auto)?;
        }
        if let Some(m) = g.munster.as_mut() {
            m.sofort = !matches!(self.laden, Loading::Background) && !self.geduldig;
            let (sn, cs) = physics::math::sincos(0.5 * self.bild.fov);
            m.setzen(&mut g.r, &mut g.s, &leben.munster, self.bild.ansicht.eye, self.bild.ansicht.forward, 2.0 * sn / cs / h.max(1) as f64)?;
            crate::stoppuhr::runde("s.munster");
            m.abend(&mut g.r, self.bild.zeit)?;
            m.spuren(&mut g.s, &leben.gefecht, &leben.munster)?;
            // (the region) the lamps of those somebody drives
            if let Some(p) = g.panzer.as_mut() {
                let dunkel = match self.bild.zeit { Tageszeit::Nacht => 1.0, Tageszeit::Daemmerung => 0.6, _ => 0.0 };
                p.rauch().eigene.extend(m.autolichter(&leben.munster.autos, self.bild.ansicht.eye, dunkel));
            }
            crate::stoppuhr::runde("s.spuren");
            // (the region) buildings on fire
            if let (Some(p), Some(land)) = (g.panzer.as_mut(), self.gelaende.as_deref().and_then(|g| g.land)) {
                g.feuer.setzen(&mut g.s, p.rauch(), land, &leben.munster.land_schaden, leben.munster.takt, self.bild.ansicht.eye)?;
                crate::stoppuhr::runde("s.feuer");
                g.feuer.staub(&mut g.s, p.rauch(), &leben.munster.land_staub, leben.munster.takt, self.bild.ansicht.eye)?;
                crate::stoppuhr::runde("s.staub");
                p.rauch().eigene.extend(m.lampen(self.bild.ansicht.eye, self.bild.zeit));
                crate::stoppuhr::runde("s.lampen");
            }
            // (the region) what the cars give off that are driven over
            if let (Some(p), Some(gel), false) = (g.panzer.as_mut(), self.gelaende.as_deref(), leben.munster.autos.is_empty()) {
                if g.autowolken.is_none() {
                    g.autowolken = Some(crate::bild_autowolken::Autowolken::neu(&mut g.s)?);
                }
                if let Some(w) = g.autowolken.as_mut() {
                    w.setzen(&mut g.s, p.rauch(), &leben.munster.autos, gel, self.bild.ansicht.eye)?;
                }
            }
        }
        if let Some(b) = g.bank.as_mut() {
            b.setzen(&mut g.r, &mut g.s, &leben.bank)?;
        }
        crate::stoppuhr::runde("s.wolken_bank");
        // the camera and the origin of the picture ((2026-12-16) a view 2 m or 50 degrees from the last picture's is another place:
        // nothing of the old one is blended in)
        let v = &self.bild.ansicht;
        if self.auge.is_none_or(|(e, f)| (v.eye - e).length() > 2.0f64.max(4.0 * self.bild.schnell) || v.forward.dot(f) < 0.64) {
            g.s.set_temporal_cut();
        }
        self.auge = Some((v.eye, v.forward));
        let aspect = w as f64 / h.max(1) as f64;
        let cam = game_render3d::camera(&self.bild.ansicht, self.bild.fov, aspect, self.bild.ab, f64::INFINITY);
        g.origin.update(self.bild.ansicht.eye);
        game_render3d::cells::follow(&g.origin, &mut g.s);
        g.r.set_size(w, h)?;
        g.s.set_camera(&cam);
        if let Some(t) = g.tal.as_mut() {
            t.boden(&mut g.s, self.bild.ansicht.eye, self.bild.wetter)?;
        }
        crate::stoppuhr::runde("s.kamera");
        if let Some(m) = g.munster.as_mut() {
            m.boden(&mut g.s)?;
        }
        // ((L2) the wait for the GPU apart: prepare's own work is what the CPU spends)
        crate::stoppuhr::runde("s.hoehen");
        let t = plat::time_us();
        g.s.wait_slot()?;
        let t1 = plat::time_us();
        crate::stoppuhr::runde("WARTEN Karte");
        if crate::stoppuhr::an() {
            g.s.set_cpu_clock(Some(plat::time_us as fn() -> u64));
        }
        g.s.prepare(&mut g.r)?;
        crate::stoppuhr::runde("s.render3d");
        if crate::stoppuhr::an() {
            for (name, us) in g.s.cpu_parts() {
                crate::stoppuhr::dazu(name, *us as u32);
            }
        }
        self.stats.r3d_warten_us = t1 - t;
        self.stats.r3d_us = plat::time_us() - t1;
        let teile = g.s.cpu_parts();
        self.stats.r3d_n = teile.len().min(self.stats.r3d_teile.len());
        self.stats.r3d_teile[..self.stats.r3d_n].copy_from_slice(&teile[..self.stats.r3d_n]);
        self.stats.frames += 1;
        Ok(())
    }

    /// (t_nebel.rs) the renderer and its scene, for a test's own things in it
    pub fn an_gpu(&mut self) -> Option<(&mut Renderer, &mut Scene)> {
        self.gpu.as_mut().map(|g| (&mut g.r, &mut g.s))
    }

    /// (engine wave 1; t_rauch.rs) the smoke of the next pictures finer or coarser, None: not drawn -> what the quality level gives it
    pub fn rauch_fein(&mut self, d: Option<render3d::SmokeDetail>) -> gpu::Result<Option<render3d::SmokeDetail>> {
        let Some(g) = self.gpu.as_mut() else { return Ok(None) };
        g.s.set_smoke(d.as_ref())?;
        Ok(g.q.smoke)
    }

    pub fn record<'a>(&'a self, e: &mut CommandEncoder<'a>, target: ColorAttachment<'a>) -> gpu::Result<()> {
        self.record_mit(e, target, None)
    }

    /// (tiefe.rs) record with a depth buffer of the caller's
    pub fn record_mit<'a>(&'a self, e: &mut CommandEncoder<'a>, target: ColorAttachment<'a>, tiefe: Option<DepthAttachment<'a>>) -> gpu::Result<()> {
        let Some(g) = &self.gpu else { return Err(GpuError::Invalid("game2: die Szene ist nicht an der GPU")) };
        // (the sky covers what nothing else does)
        g.r.record(e, &g.s, ColorAttachment { clear: [0.0, 0.0, 0.0, 1.0], ..target }, tiefe)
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

    /// (2026-12-21, ruhe_fenster.rs) the town's materials as the pack has them, changed by `f` (its name, the material); with one that
    /// changes nothing they are as before
    pub fn materialien(&mut self, f: &dyn Fn(&str, &mut MaterialDesc)) -> gpu::Result<()> {
        let Some(g) = self.gpu.as_mut() else { return Ok(()) };
        let Some(c) = g.stadt.as_ref() else { return Ok(()) };
        for z in [&c.nah, &c.fern] {
            for (k, m) in z.pack().materials.iter().enumerate() {
                let Some(id) = z.material(k as u32) else { continue };
                let mut d = game_render3d::cells::material_desc(m, &|t| z.texture(t));
                f(&m.name, &mut d);
                g.r.set_material_desc(id, &d)?;
            }
        }
        Ok(())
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

    /// (S35) what changed places with its stand-in in the last frame
    pub fn horizont(&self) -> game_render3d::horizon::HorizonStats {
        self.gpu.as_ref().and_then(|g| g.stadt.as_ref()).map_or_else(Default::default, |c| c.horizont.stats())
    }

    /// (S35, the measurement) how far away the nearest near piece is that is still only a stand-in (metres, to what it holds)
    pub fn naechster_ersatz(&self, fokus: Vec3) -> f64 {
        let (Some(st), Some(b)) = (self.strom.as_ref(), self.gpu.as_ref().and_then(|g| g.stadt.as_ref())) else { return f64::INFINITY };
        let weit = b.nah.pack().cells.iter().filter(|c| b.nah.instances(c.id).is_empty()).map(|c| st.nah.distance_sq(c.id, fokus)).fold(f64::INFINITY, f64::min);
        physics::math::sqrt(weit)
    }

    /// (L1, game2 --bench --speicher-zeilen) per world (near, far, collision) the decoded cells the streamer holds (ready or live) and
    /// the bytes they keep in memory; the posts the next frames still have to do near and far
    pub fn zellen_speicher(&self) -> ([(u32, u64); 3], (usize, usize)) {
        let mut out = [(0u32, 0u64); 3];
        if let (Some(st), Some(w)) = (self.strom.as_ref(), self.welt.as_ref()) {
            for (k, (s, p)) in [(&st.nah, &w.nah), (&st.fern, &w.fern), (&st.koll, &w.koll)].into_iter().enumerate() {
                for c in p.cells.iter().filter_map(|c| s.cell(c.id)) {
                    out[k].0 += 1;
                    out[k].1 += c.memory_bytes() as u64;
                }
            }
        }
        (out, (self.offen_nah.len(), self.offen_fern.len()))
    }

    /// (L2, the measurement) the textures' files the town's near and far cells hold (CellScene::texture_files)
    pub fn stadt_texturdateien(&self) -> Option<[(u32, game::assets::AssetStats, u64); 2]> {
        let c = self.gpu.as_ref()?.stadt.as_ref()?;
        Some([c.nah.texture_files(), c.fern.texture_files()])
    }

    /// (L1) the vehicles' streamed textures (bild_panzer::Teile::mip_stand); None without --mip-strom
    pub fn mip_stand(&self) -> Option<[u64; 8]> {
        self.gpu.as_ref().and_then(|g| g.panzer.as_ref()).and_then(|p| p.mip_stand())
    }

    /// the hand weapons' streamed textures: bytes now, bytes whole (bild_handwaffe::Teile::strom)
    pub fn waffen_strom(&self) -> Option<(u64, u64)> {
        self.gpu.as_ref().and_then(|g| g.handwaffen.as_ref()).map(|h| h.strom_stand())
    }

    /// (S35) the texture arrays: texels a side, sRGB, in use, layers, bytes
    pub fn textur_klassen(&self) -> Vec<(u32, bool, u32, u32, u64)> {
        self.gpu.as_ref().map_or_else(Vec::new, |g| g.r.texture_classes())
    }

    /// (2026-12-24) the log: which of the renderer's stores grew with this picture, or what they hold when it failed.  A store that grows needs
    /// its new self beside the old one: on a nearly full card that is what fails ("out of GPU or host memory")
    fn platz_melden(&mut self, fehler: Option<&GpuError>) {
        let Some(g) = &self.gpu else { return };
        let (becken, felder) = (g.r.pool_use(), g.r.texture_classes());
        let jetzt: Vec<u32> = becken.iter().map(|b| b.1).chain(felder.iter().map(|f| f.3)).collect();
        if fehler.is_none() && jetzt == self.platz_bisher {
            return;
        }
        let dev = g.r.device();
        let mb = |b: u64| b / 1_000_000;
        let karte = dev.memory_budget().map_or(String::from("?"), |b| format!("{} von {} MB", mb(b.usage), mb(b.budget)));
        let text = format!("Netzbecken (belegt, Platz, Lücken) {becken:?}; Texturfelder (Kante, Lagen, Platz, MB) {:?}; Texturen {} MB; das Gerät {} MB, davon {} für die CPU; die Karte {karte}",
            felder.iter().map(|f| (f.0, f.2, f.3, mb(f.4))).collect::<Vec<_>>(), mb(g.r.texture_bytes()), mb(dev.memory_reserved()), mb(dev.memory_reserved_host()));
        match fehler {
            Some(x) => plat::log_error("speicher", &format!("das Bild ging nicht: {x}. {text}")),
            None => plat::log_info("speicher", &format!("{}: {text}", if self.platz_bisher.is_empty() { "am Anfang" } else { "gewachsen" })),
        }
        self.platz_bisher = jetzt;
    }

    /// (the measurement) the renderer, once there is one
    pub fn renderer(&self) -> Option<&Renderer> {
        self.gpu.as_ref().map(|g| &g.r)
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
        if let Some(m) = self.mitschnitt.as_mut() {
            m.dev = Some(dev.clone());
        }
        match self.baue(dev) {
            Ok(g) => {
                self.gpu = Some(g);
                // (the cells that are live go in again: none is pending)
                for p in [&mut self.offen_nah, &mut self.offen_fern] {
                    p.retain(|p| matches!(p, Posten::Ereignis(CellEvent::Hide(_))));
                }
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
        let t0 = plat::time_us();
        crate::stoppuhr::runde("a.oberflaeche");
        let r = self.prepare(w, h);
        self.platz_melden(r.as_ref().err());
        if let Err(x) = r {
            self.fehler = Some(format!("{x}"));
            return Err(x);
        }
        self.stand = [self.begonnen, t0, plat::time_us(), 0];
        // (2026-12-16) the GPU's time of this picture; those before that are done
        if let Some(g) = self.gpu.as_mut() {
            if let Some(ts) = &g.uhr {
                for k in 0..MESSPLAETZE {
                    if let (Some(cpu), Ok(t)) = (g.laeuft[k], ts.read_ms(2 * k as u32, 2)) {
                        self.kosten.push(Bildkosten { gpu: (t[1] - t[0]).max(0.0) * 1000.0, ..cpu });
                        g.laeuft[k] = None;
                    }
                }
                g.platz = (g.platz + 1) % MESSPLAETZE;
                g.laeuft[g.platz] = None;
            }
        }
        // (2026-12-23, mitschnitt.rs) this picture is kept
        let mut behalten = None;
        let (a, t, k) = (self.bild.ansicht, self.bild.leben.takt, self.kosten.last().copied().unwrap_or_default());
        let st = self.gpu.as_ref().map(|g| g.s.temporal_stats()).unwrap_or_default();
        if let Some(m) = self.mitschnitt.as_mut() {
            let e = a.eye;
            behalten = m.nimm((w, h), format!("Takt {t:9.3}  Auge {:9.4} {:8.4} {:9.4}  Blick {:8.5} {:8.5} {:8.5}  CPU {:6.0} GPU {:6.0} us  Anfänge {}  bewegt {}", e.x, e.y, e.z, a.forward.x, a.forward.y, a.forward.z, k.cpu, k.gpu, st.starts, st.movers))?;
        }
        let me: &'a Self = self;
        let uhr = me.gpu.as_ref().and_then(|g| g.uhr.as_ref().map(|ts| (ts, 2 * g.platz as u32)));
        if let Some((ts, k)) = uhr {
            e.reset_timestamps(ts, k, 2);
            e.timestamp(ts, k);
        }
        let r = match (behalten, me.mitschnitt.as_ref()) {
            (Some(n), Some(m)) => {
                let r = me.record(e, m.ziel(n));
                m.kopie(e, n);
                // (the window shows nothing of it)
                e.begin_render(&gpu::RenderPassDesc { color: &[target], depth: None });
                e.end_render();
                r
            }
            _ => me.record(e, target),
        };
        if let Some((ts, k)) = uhr {
            e.timestamp(ts, k + 1);
        }
        crate::stoppuhr::runde("aufzeichnen");
        r
    }

    fn submitted(&mut self, id: SubmitId) {
        if let Some(m) = self.mitschnitt.as_mut() {
            self.stand[3] = plat::time_us();
            crate::stoppuhr::runde("abgeben");
            m.kosten(self.stand, self.spielzeit, self.kosten.last().map_or(0.0, |k| k.gpu));
        }
        if let Some(g) = &mut self.gpu {
            g.s.submitted(id);
            let cpu = Bildkosten { cpu: plat::time_us().saturating_sub(self.begonnen) as f64, gpu: 0.0, spiel: self.spielzeit.0, takte: self.spielzeit.1 };
            if g.uhr.is_some() {
                g.laeuft[g.platz] = Some(cpu);
            } else {
                self.kosten.push(cpu);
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
