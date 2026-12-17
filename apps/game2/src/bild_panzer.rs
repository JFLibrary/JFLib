// bild_panzer -- (Munster) the tanks in the scene (szene.rs): the models' groups (content/fahrzeuge/NAME.jfs teile=1, each in its own
// frame) put where game2_core's panzer.rs says, their wrecks, and what flies about them: flashes, sparks, smoke, dust, fire
//
//   Gefechtsbild  what a picture needs of all of them, mixed between two ticks
//   Artteile      a kind's meshes on the GPU: its groups, its two wrecks, the faces the hits' marks lie on
//   Eins          one tank's instances: the hull, the turret, the mantlet, the barrel (it runs back), the hatch, the aerials, the road
//                 wheels on their arms, the sprockets, the idlers, the return rollers, the links; its wrecks under the ground until then
//   setzen        once a frame: every instance where a Stand says, the particles of what happened since the last frame
//
// The right side's wheels are the left ones turned by 180 degrees; an arm that points the other way is its mirror image.  What happens
// (gefecht.rs: Vorfall) is seen once: a spark for every blow, a mark in the armour where it came (Marke), flames and smoke for as long as
// something burns.  The wreck takes the tank's place in the flash that hides the change.
// The particles run by the scene's clock (Scene::set_time), which only goes on while there is a tank; szene.rs keeps the automatic
// exposure where its first picture put it, as it is without that clock.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Antrieb, Art, Bauart, Gruppe, Teil};
use game2_core::flug::{heckrotor_iso, rotor_iso};
use game2_core::gefecht::{Vorfall, Was};
use game2_core::panzer::{self, an_iso, bug_iso, gelenk_iso, kettenweg, rohr_iso, turm_iso, Ende, Stand};
use game2_core::spiel::{Modus, Spiel, DT};
use game2_core::waffen::Flug;
use physics::math::{clamp, sin, sqrt};
use physics::{Iso, Quat, Vec3};
use render3d::{Emitter, EmitterId, Instance, InstanceId, Light, Material, MaterialId, MeshData, MeshId, ParticleBlend, ParticleShape, Renderer, Scene, Transform};

use crate::fuhrpark::{transform, Lader, Modell, Vorrat};
use crate::welt::Welt;

/// the groups by the beginning of their parts' names (the longer names first)
const GRUPPEN: [&str; 21] = ["rumpf", "rotor 1", "rotor 2", "heckrotor", "rakete", "wrack wanne", "wrack turm", "wanne", "bugmg", "turm", "rohr", "laufrad a", "laufrad b", "lauf", "luke", "antenne", "treibrad", "leitrad", "stuetzrolle", "kette", "schwinge"];

/// a kind's own: its joints besides ("gelenk NAME")
fn gruppierung(b: &Bauart) -> crate::fuhrpark::Gruppierung {
    let mut namen: Vec<String> = b.gelenke.iter().map(|g| alloc::format!("gelenk {}", g.name)).collect();
    // (the longer names first: "bein links" before "bein")
    namen.sort_by_key(|n| core::cmp::Reverse(n.len()));
    namen.extend(crate::bild_jet::gruppen(b));
    namen.extend(GRUPPEN.iter().map(|g| String::from(*g)));
    Arc::new(move |name: &str| namen.iter().find(|g| name.starts_with(g.as_str()) && name[g.len()..].starts_with(' ')).cloned())
}

/// game2 --modell-fertig NAME,..: the vehicles' models made ready to be read fast (tools/munster.py)
pub fn fertig_machen(namen: &str) -> Result<(), String> {
    let dir = crate::welt::munster().ok_or("kein gebackener Übungsplatz (python apps/game2/tools/munster.py)")?;
    let bau = Bauart::alle()?;
    for n in namen.split(',') {
        if n.starts_with("munster_") {
            let bytes = crate::bild_munster::fern_schreiben(&alloc::format!("{dir}/{n}"), n)?;
            crate::out(&alloc::format!("{n}: {:.1} MB Fernbild\n", bytes as f64 / 1e6));
            continue;
        }
        let stamm = n.trim_end_matches("_wrack1").trim_end_matches("_wrack2");
        let b = bau.iter().find(|b| b.art.datei() == stamm).ok_or_else(|| alloc::format!("{n}: kein Fahrzeug aus arten.rs"))?;
        let bytes = crate::fuhrpark::fertig_schreiben(&alloc::format!("{dir}/{n}"), &gruppierung(b))?;
        crate::out(&alloc::format!("{n}: {:.1} MB\n", bytes as f64 / 1e6));
    }
    Ok(())
}

/// a shell, a rocket or a missile in the air
#[derive(Clone, Copy, Debug)]
pub struct Flieger {
    pub nr: u32,
    pub ort: Vec3,
    pub v: Vec3,
    pub kaliber: f64,
    pub flug: Flug,
    /// whose it is (the model of the missile); off a jet: the number of its weapon; it has no motor
    pub art: usize,
    pub last: Option<usize>,
    pub gleitet: bool,
}

/// what a picture needs of the tanks
#[derive(Clone, Debug, Default)]
pub struct Gefechtsbild {
    pub panzer: Vec<Stand>,
    pub geschosse: Vec<Flieger>,
    pub vorfaelle: Vec<Vorfall>,
    /// the clouds of smoke: where, since when
    pub nebel: Vec<(Vec3, f64)>,
    /// the bridges that lie, piece by piece: which kind's, which joint's group, where; a rope: its two ends
    pub bruecken: Vec<(usize, usize, Iso)>,
    pub seil: Option<(Vec3, Vec3)>,
    /// the tank the player sits in
    pub mein: Option<usize>,
    /// the jets' flares; a jet's pilot under his parachute, the kind he left
    pub fackeln: Vec<game2_core::gefecht::Fackel>,
    pub schirm: Option<(game2_core::schleudersitz::Schirm, usize)>,
}

impl Gefechtsbild {
    pub fn von(s: &Spiel) -> Gefechtsbild {
        let Some(g) = &s.gefecht else { return Gefechtsbild::default() };
        Gefechtsbild {
            panzer: g.panzer.iter().map(|p| p.stand(&s.sim)).collect(),
            geschosse: g.geschosse.iter().map(|x| Flieger { nr: x.nr, ort: x.ort, v: x.v, kaliber: x.waffe.kaliber, flug: x.waffe.flug, art: g.panzer.get(x.von).map_or(0, |p| p.bau.art.nr()), last: g.panzer.get(x.von).filter(|p| p.jet().is_some()).and_then(|p| p.bau.w.waffen.iter().position(|w| w.name == x.waffe.name)), gleitet: x.waffe.gleitet }).collect(),
            vorfaelle: g.vorfaelle.clone(),
            nebel: g.nebel.clone(),
            bruecken: g.bruecken.iter().flat_map(|b| b.teile.iter().map(|t| (b.art, t.0, t.1))).collect(),
            seil: g.seil_enden(&s.sim),
            mein: (s.modus == Modus::ImPanzer).then_some(g.mein),
            fackeln: g.fackeln.clone(),
            schirm: s.schirm.map(|p| (p, g.panzer.get(p.jet).map_or(0, |x| x.bau.art.nr()))),
        }
    }

    pub fn zwischen(a: &Gefechtsbild, b: &Gefechtsbild, k: f64) -> Gefechtsbild {
        Gefechtsbild {
            panzer: b.panzer.iter().enumerate().map(|(i, y)| a.panzer.get(i).filter(|x| x.art == y.art).map_or(*y, |x| Stand::zwischen(x, y, k))).collect(),
            geschosse: b.geschosse.iter().map(|g| Flieger { ort: g.ort - g.v * (DT * (1.0 - k)), ..*g }).collect(),
            vorfaelle: b.vorfaelle.clone(),
            nebel: b.nebel.clone(),
            bruecken: b.bruecken.clone(),
            seil: match (a.seil, b.seil) {
                (Some(x), Some(y)) => Some((x.0.lerp(y.0, k), x.1.lerp(y.1, k))),
                (_, y) => y,
            },
            mein: b.mein,
            fackeln: b.fackeln.iter().map(|f| game2_core::gefecht::Fackel { ort: f.ort - f.v * (DT * (1.0 - k)), ..*f }).collect(),
            schirm: b.schirm.map(|(y, art)| {
                let zurueck = |p: Vec3, q: Vec3| if (p - q).length() < 8.0 { q.lerp(p, k) } else { p };
                let x = a.schirm.map_or(y, |x| x.0);
                let mut z = y;
                (z.ort, z.sitz, z.haube) = (zurueck(y.ort, x.ort), zurueck(y.sitz, x.sitz), zurueck(y.haube, x.haube));
                z.seit = x.seit + (y.seit - x.seit) * k;
                (z, art)
            }),
        }
    }

    /// the player's
    pub fn meiner(&self) -> Option<&Stand> {
        self.mein.and_then(|i| self.panzer.get(i))
    }
}

/// room for the particles that live at once
const TEILCHEN: u32 = 12_288;

/// the instances of one copy of a group (one per material)
type Stueck = Vec<InstanceId>;

struct Wolken {
    blitz: EmitterId,
    funken: EmitterId,
    pulver: EmitterId,
    boden: EmitterId,
    /// where a shell comes in
    wolke: EmitterId,
    brocken: EmitterId,
    auspuff: EmitterId,
    ketten: EmitterId,
    /// a machine gun's flash, its tracers by how long they fly (LEUCHTSPUR), the dust and the sparks of a bullet, a shell in the air
    mg: EmitterId,
    spuren: [EmitterId; 5],
    staub: EmitterId,
    splitter: EmitterId,
    granate: EmitterId,
    /// the same for an automatic cannon: its flash, its shell; a rocket's flame and the smoke behind it, the dust under a rotor
    bk: EmitterId,
    kleine: EmitterId,
    duese: EmitterId,
    schweif: EmitterId,
    wirbel: EmitterId,
    nebel: EmitterId,
    /// steel on steel; flames, the jet out of a hatch, black smoke, a hurt motor's smoke
    stahl: EmitterId,
    feuer: EmitterId,
    strahl: EmitterId,
    rauch: EmitterId,
    dampf: EmitterId,
    /// an explosion: its ball of fire, the black round it, the pieces, the embers
    ball: EmitterId,
    qualm: EmitterId,
    truemmer: EmitterId,
    glut: EmitterId,
}

/// the lives of tracers (s): the next shorter one of what a bullet flies (it must not come out behind the wall it meets)
const LEUCHTSPUR: [f32; 5] = [0.03, 0.08, 0.2, 0.5, 1.2];
/// the bullets' speed as they are seen, the shell's
const KUGEL_V: f64 = 620.0;

type Netz = Vec<(MeshId, MaterialId)>;
type Dreieck = [[f32; 3]; 3];

/// a kind's meshes
struct Artteile {
    gruppen: Vec<(String, Netz)>,
    /// damaged, burnt out: the hull, the turret
    wrack: [Option<[Netz; 2]>; 2],
    /// the faces of the hull, the turret, the mantlet with the barrel
    flaechen: [Vec<Dreieck>; 3],
}

impl Artteile {
    fn gruppe(&self, name: &str) -> &[(MeshId, MaterialId)] {
        self.gruppen.iter().find(|g| g.0 == name).map_or(&[], |g| &g.1)
    }
}

/// a tank's instances
struct Eins {
    art: usize,
    geburt: u32,
    wanne: Stueck,
    bugmg: Stueck,
    turm: Stueck,
    rohr: Stueck,
    lauf: Stueck,
    luke: Stueck,
    antennen: Vec<Stueck>,
    /// left, right
    rollen: [Vec<Stueck>; 2],
    arme: [Vec<Stueck>; 2],
    stuetzen: [Vec<Stueck>; 2],
    trieb: [Stueck; 2],
    leit: [Stueck; 2],
    glieder: [Vec<Stueck>; 2],
    /// the joints (Bauart::gelenke), the rotors, their blurred discs, the tail rotor and its disc, the missiles on their rails
    gelenke: Vec<Stueck>,
    rotoren: [Stueck; 2],
    scheiben: [Stueck; 3],
    heck: Stueck,
    raketen: Vec<Stueck>,
    /// what only a jet has
    jet: Option<crate::bild_jet::Eins>,
    wrack: [[Stueck; 2]; 2],
    /// what of it is under the ground now: the whole tank, its wrecks
    fort: bool,
    wrack_fort: [bool; 2],
    /// the shot it last saw, the last bullet, what is left over of a puff (the exhaust, the dust, the smoke, the fire, the wreck's two)
    schuss: u32,
    kugel: u32,
    rest: [f64; 6],
    /// the ammunition burns away: the seconds since, where in the turret's frame
    abblasen: Option<(f64, Vec3)>,
    /// smoke out of a hole: the seconds left, the place in its group's frame
    loecher: Vec<(f64, Gruppe, Vec3, Vec3)>,
}

/// what a hit leaves in the armour
struct Marke {
    inst: [Stueck; 1],
    panzer: usize,
    gruppe: Gruppe,
    lokal: Iso,
    gross: [f32; 3],
}

/// how many of them there are at most, all tanks together
const MARKEN: usize = 40;

pub struct Teile {
    bau: Vec<Arc<Bauart>>,
    arten: Vec<Option<Artteile>>,
    eins: Vec<Eins>,
    plaetze: Vec<[f64; 3]>,
    wolken: Wolken,
    /// the scene's clock and the game's tick it last saw, the last thing that happened it has seen
    uhr: f64,
    takt: f64,
    vorfall: u32,
    /// a hole, a dent, a scratch
    flecken: [Netz; 3],
    marken: Vec<Marke>,
    naechste: usize,
    /// the scene's own lights (the workshop's lamps): flashes and fires join them
    lampen: Vec<Light>,
    leuchtet: bool,
    /// explosions: the seconds since, where
    blitze: Vec<(f64, Vec3)>,
    /// the guided missiles in the air: which kind's (and which weapon's of a jet), its instances; where each shell's trail of smoke has got to
    flieger: Vec<((usize, Option<usize>), Stueck)>,
    /// what the jets share
    jet: crate::bild_jet::Teile,
    schweife: Vec<(u32, Vec3)>,
    /// a rotor at speed: a disc one sees through
    scheibe: Netz,
    /// what is left over of a puff of smoke
    nebelrest: f64,
    /// the bridges that lie, the rope and its mesh (one metre along z)
    tau: Netz,
    bruecken: Vec<(usize, usize, Stueck)>,
    seile: Vec<Stueck>,
}

const UNTEN: Transform = Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

fn um_x(w: f64) -> Iso {
    Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::X, w))
}

fn wolken(s: &mut Scene) -> gpu::Result<Wolken> {
    let e = |seed: u32, f: &dyn Fn(&mut Emitter)| {
        let mut e = Emitter::new(seed);
        f(&mut e);
        e
    };
    let blitz = e(1, &|e| {
        (e.life, e.speed, e.spread, e.radius) = ([0.04, 0.09], [4.0, 42.0], 0.16, 0.10);
        (e.size, e.drag) = ([0.62, 1.35], 5.0);
        e.color = [[26.0, 13.0, 4.0, 1.0], [9.0, 2.6, 0.4, 0.0]];
    });
    let funken = e(2, &|e| {
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.014);
        (e.life, e.speed, e.spread, e.radius) = ([0.12, 0.55], [14.0, 58.0], 0.24, 0.05);
        (e.size, e.gravity, e.drag) = ([0.035, 0.02], 8.0, 2.4);
        e.color = [[24.0, 11.0, 3.0, 1.0], [5.0, 1.2, 0.1, 0.0]];
    });
    let pulver = e(3, &|e| {
        e.blend = ParticleBlend::Alpha;
        // (2026-12-17, the user: after a shot one sees next to nothing, true to life and no fun: thin, small and soon gone)
        (e.life, e.speed, e.spread, e.radius) = ([0.35, 0.95], [2.0, 17.0], 0.42, 0.12);
        (e.size, e.gravity, e.drag) = ([0.30, 1.35], -0.6, 2.6);
        e.color = [[0.62, 0.58, 0.50, 0.26], [0.52, 0.50, 0.47, 0.0]];
    });
    let boden = e(4, &|e| {
        e.blend = ParticleBlend::Alpha;
        // (low over the ground, away to the sides)
        (e.life, e.speed, e.spread, e.radius) = ([0.4, 1.0], [1.5, 7.0], 1.45, 0.8);
        (e.size, e.gravity, e.drag) = ([0.35, 1.3], 1.2, 2.6);
        e.color = [[0.46, 0.39, 0.28, 0.16], [0.46, 0.40, 0.31, 0.0]];
    });
    let wolke = e(11, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.4, 1.1], [1.0, 8.0], 1.0, 0.35);
        (e.size, e.gravity, e.drag) = ([0.45, 1.7], 0.2, 2.8);
        e.color = [[0.47, 0.42, 0.33, 0.30], [0.48, 0.44, 0.37, 0.0]];
    });
    let brocken = e(5, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.010);
        (e.life, e.speed, e.spread, e.radius) = ([0.5, 1.4], [5.0, 19.0], 0.85, 0.15);
        (e.size, e.gravity, e.drag) = ([0.10, 0.07], 9.8, 0.5);
        e.color = [[0.24, 0.19, 0.14, 1.0], [0.24, 0.19, 0.14, 0.9]];
    });
    let auspuff = e(6, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.7, 1.9], [0.7, 1.9], 0.28, 0.03);
        (e.size, e.gravity, e.drag) = ([0.12, 0.80], -0.55, 0.9);
        e.color = [[0.13, 0.125, 0.12, 0.34], [0.25, 0.24, 0.23, 0.0]];
    });
    let ketten = e(7, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.7, 2.0], [0.2, 1.5], 0.8, 0.22);
        (e.size, e.gravity, e.drag) = ([0.30, 1.3], -0.28, 1.2);
        e.color = [[0.40, 0.35, 0.27, 0.11], [0.40, 0.36, 0.29, 0.0]];
    });
    let mg = e(8, &|e| {
        (e.life, e.speed, e.spread, e.radius) = ([0.018, 0.035], [2.0, 9.0], 0.35, 0.02);
        (e.size, e.drag) = ([0.10, 0.26], 2.0);
        e.color = [[15.0, 8.0, 2.6, 1.0], [6.0, 2.0, 0.3, 0.0]];
    });
    let staub = e(9, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.35, 0.95], [0.6, 3.6], 0.7, 0.05);
        (e.size, e.gravity, e.drag) = ([0.12, 0.75], 0.3, 2.6);
        e.color = [[0.50, 0.45, 0.36, 0.42], [0.50, 0.46, 0.39, 0.0]];
    });
    let splitter = e(10, &|e| {
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.010);
        (e.life, e.speed, e.spread, e.radius) = ([0.08, 0.30], [4.0, 16.0], 0.9, 0.02);
        (e.size, e.gravity, e.drag) = ([0.022, 0.012], 9.8, 1.0);
        e.color = [[14.0, 7.0, 2.2, 1.0], [4.0, 1.0, 0.1, 0.0]];
    });
    let stahl = e(12, &|e| {
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.011);
        (e.life, e.speed, e.spread, e.radius) = ([0.10, 0.50], [7.0, 40.0], 0.62, 0.03);
        (e.size, e.gravity, e.drag) = ([0.034, 0.018], 9.8, 1.6);
        e.color = [[24.0, 14.0, 5.0, 1.0], [6.0, 1.6, 0.2, 0.0]];
    });
    let feuer = e(13, &|e| {
        // (many small ones that lie over each other: single large ones look like balls)
        (e.life, e.speed, e.spread, e.radius) = ([0.25, 0.75], [0.8, 3.0], 0.34, 0.36);
        (e.size, e.gravity, e.drag) = ([0.46, 0.05], -3.6, 0.7);
        e.color = [[3.6, 1.25, 0.20, 0.42], [1.1, 0.10, 0.01, 0.0]];
    });
    let strahl = e(14, &|e| {
        (e.life, e.speed, e.spread, e.radius) = ([0.14, 0.50], [7.0, 17.0], 0.12, 0.15);
        (e.size, e.gravity, e.drag) = ([0.32, 0.80], -1.0, 1.5);
        e.color = [[9.0, 3.8, 0.75, 0.46], [1.3, 0.16, 0.01, 0.0]];
    });
    let rauch = e(15, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([2.8, 6.0], [1.0, 2.6], 0.26, 0.32);
        (e.size, e.gravity, e.drag) = ([0.70, 4.0], -0.38, 0.28);
        e.color = [[0.045, 0.043, 0.041, 0.58], [0.17, 0.165, 0.16, 0.0]];
    });
    let dampf = e(16, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.9, 2.3], [0.8, 2.0], 0.35, 0.22);
        (e.size, e.gravity, e.drag) = ([0.28, 1.6], -0.5, 0.6);
        e.color = [[0.20, 0.195, 0.19, 0.36], [0.34, 0.33, 0.32, 0.0]];
    });
    let ball = e(17, &|e| {
        (e.life, e.speed, e.spread, e.radius) = ([0.22, 0.85], [2.0, 17.0], 1.9, 0.8);
        (e.size, e.gravity, e.drag) = ([1.3, 2.7], -2.5, 3.0);
        e.color = [[11.0, 4.4, 0.9, 0.55], [1.4, 0.18, 0.01, 0.0]];
    });
    let qualm = e(18, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([1.1, 3.2], [1.5, 9.0], 1.7, 0.9);
        (e.size, e.gravity, e.drag) = ([1.1, 4.4], -0.7, 1.9);
        e.color = [[0.040, 0.037, 0.034, 0.80], [0.17, 0.16, 0.15, 0.0]];
    });
    let truemmer = e(19, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.007);
        (e.life, e.speed, e.spread, e.radius) = ([0.9, 2.4], [6.0, 23.0], 1.15, 0.5);
        (e.size, e.gravity, e.drag) = ([0.13, 0.09], 9.8, 0.25);
        e.color = [[0.07, 0.065, 0.06, 1.0], [0.07, 0.065, 0.06, 0.9]];
    });
    let glut = e(40, &|e| {
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.012);
        (e.life, e.speed, e.spread, e.radius) = ([0.8, 2.4], [2.5, 16.0], 1.25, 0.4);
        (e.size, e.gravity, e.drag) = ([0.034, 0.016], 4.5, 0.8);
        e.color = [[15.0, 6.0, 1.2, 1.0], [5.0, 0.9, 0.05, 0.0]];
    });
    // (one streak a frame where the shell is: it lives for two)
    let granate = e(41, &|e| {
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.020);
        (e.life, e.speed) = ([0.030, 0.030], [320.0, 320.0]);
        e.size = [0.16, 0.10];
        e.color = [[16.0, 7.5, 2.0, 1.0], [12.0, 5.0, 1.2, 0.6]];
    });
    let bk = e(42, &|e| {
        (e.life, e.speed, e.spread, e.radius) = ([0.02, 0.05], [3.0, 16.0], 0.22, 0.04);
        (e.size, e.drag) = ([0.24, 0.50], 3.0);
        e.color = [[20.0, 10.5, 3.4, 1.0], [7.0, 2.2, 0.3, 0.0]];
    });
    let kleine = e(43, &|e| {
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.014);
        (e.life, e.speed) = ([0.030, 0.030], [320.0, 320.0]);
        e.size = [0.075, 0.05];
        e.color = [[15.0, 6.0, 1.4, 1.0], [10.0, 3.4, 0.6, 0.6]];
    });
    let duese = e(44, &|e| {
        (e.life, e.speed, e.spread, e.radius) = ([0.02, 0.05], [8.0, 26.0], 0.10, 0.03);
        (e.size, e.drag) = ([0.20, 0.06], 1.0);
        e.color = [[18.0, 10.0, 4.0, 1.0], [8.0, 2.5, 0.4, 0.0]];
    });
    let schweif = e(45, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.9, 2.6], [0.1, 0.8], 1.2, 0.05);
        (e.size, e.gravity, e.drag) = ([0.16, 1.15], -0.05, 0.9);
        e.color = [[0.62, 0.61, 0.59, 0.34], [0.66, 0.65, 0.64, 0.0]];
    });
    let wirbel = e(46, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.8, 1.9], [4.0, 11.0], 0.35, 0.5);
        (e.size, e.gravity, e.drag) = ([0.6, 2.6], -0.35, 1.1);
        e.color = [[0.46, 0.41, 0.32, 0.12], [0.46, 0.42, 0.35, 0.0]];
    });
    let nebel = e(47, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([2.2, 4.0], [0.4, 2.2], 1.4, 2.6);
        (e.size, e.gravity, e.drag) = ([2.2, 6.2], -0.06, 0.6);
        e.color = [[0.60, 0.60, 0.58, 0.52], [0.66, 0.66, 0.65, 0.0]];
    });
    let mut spur = |seed: u32, leben: f32, v: f64, breit: f32, lang: f32, farbe: [f32; 3]| {
        let mut e = Emitter::new(seed);
        (e.shape, e.stretch) = (ParticleShape::Streak, lang);
        (e.life, e.speed) = ([leben, leben], [v as f32, v as f32]);
        (e.size, e.gravity) = ([breit, breit], 2.0);
        e.color = [[farbe[0], farbe[1], farbe[2], 1.0]; 2];
        s.add_emitter(&e)
    };
    let mut spuren = Vec::new();
    for (i, l) in LEUCHTSPUR.into_iter().enumerate() {
        spuren.push(spur(20 + i as u32, l, KUGEL_V, 0.045, 0.011, [9.0, 5.6, 1.6])?);
    }
    let spuren: [EmitterId; 5] = spuren.try_into().map_err(|_| gpu::GpuError::Invalid("bild_panzer: fünf Leuchtspuren"))?;
    s.set_particles(TEILCHEN)?;
    Ok(Wolken {
        blitz: s.add_emitter(&blitz)?,
        funken: s.add_emitter(&funken)?,
        pulver: s.add_emitter(&pulver)?,
        boden: s.add_emitter(&boden)?,
        wolke: s.add_emitter(&wolke)?,
        brocken: s.add_emitter(&brocken)?,
        auspuff: s.add_emitter(&auspuff)?,
        ketten: s.add_emitter(&ketten)?,
        mg: s.add_emitter(&mg)?,
        spuren,
        staub: s.add_emitter(&staub)?,
        splitter: s.add_emitter(&splitter)?,
        granate: s.add_emitter(&granate)?,
        bk: s.add_emitter(&bk)?,
        kleine: s.add_emitter(&kleine)?,
        duese: s.add_emitter(&duese)?,
        schweif: s.add_emitter(&schweif)?,
        wirbel: s.add_emitter(&wirbel)?,
        nebel: s.add_emitter(&nebel)?,
        stahl: s.add_emitter(&stahl)?,
        feuer: s.add_emitter(&feuer)?,
        strahl: s.add_emitter(&strahl)?,
        rauch: s.add_emitter(&rauch)?,
        dampf: s.add_emitter(&dampf)?,
        ball: s.add_emitter(&ball)?,
        qualm: s.add_emitter(&qualm)?,
        truemmer: s.add_emitter(&truemmer)?,
        glut: s.add_emitter(&glut)?,
    })
}

/// a round mark: rings of [radius, height], closed by a disc on the innermost; `zackig`: the radii waver
fn ring(profil: &[[f32; 2]], zackig: f32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
    const N: usize = 18;
    let (mut p, mut ix) = (Vec::new(), Vec::new());
    for (k, q) in profil.iter().enumerate() {
        for i in 0..N {
            let (s, c) = physics::math::sincos(i as f64 * core::f64::consts::TAU / N as f64);
            // (long and short teeth by turns, no two alike)
            let z = if k == 0 { 1.0 + zackig * (if i % 2 == 0 { 0.5 } else { -0.55 } + 0.35 * sin(i as f64 * 2.7 + 1.0) as f32) } else { 1.0 };
            p.push([q[0] * z * c as f32, q[0] * z * s as f32, q[1]]);
        }
    }
    for k in 0..profil.len() - 1 {
        for i in 0..N {
            let (a, b) = ((k * N + i) as u32, (k * N + (i + 1) % N) as u32);
            let (c, d) = (a + N as u32, b + N as u32);
            ix.extend([a, b, c, b, d, c]);
        }
    }
    let m = p.len() as u32;
    let letzter = ((profil.len() - 1) * N) as u32;
    p.push([0.0, 0.0, profil[profil.len() - 1][1]]);
    for i in 0..N as u32 {
        ix.extend([letzter + i, letzter + (i + 1) % N as u32, m]);
    }
    let mut n = alloc::vec![Vec3::ZERO; p.len()];
    for t in ix.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::new(p[i as usize][0] as f64, p[i as usize][1] as f64, p[i as usize][2] as f64));
        let w = (b - a).cross(c - a);
        for &i in t {
            n[i as usize] += w;
        }
    }
    let n = n.into_iter().map(|v| { let v = v.normalize_or_zero(); [v.x as f32, v.y as f32, v.z as f32] }).collect();
    (p, n, ix)
}

/// a steel rope of a metre along z
fn tau(r: &mut Renderer) -> gpu::Result<Netz> {
    let mut m = Material::color(0.05, 0.05, 0.048);
    (m.metallic, m.roughness) = (0.6, 0.5);
    let stoff = r.add_material(&m)?;
    let (mut p, mut n, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..6u32 {
        let (s, c) = physics::math::sincos(i as f64 * core::f64::consts::TAU / 6.0);
        for z in [-0.5, 0.5] {
            p.push([(0.022 * c) as f32, (0.022 * s) as f32, z]);
            n.push([c as f32, s as f32, 0.0]);
        }
        let (a, b) = (2 * i, 2 * ((i + 1) % 6));
        ix.extend([a, b, a + 1, b, b + 1, a + 1]);
    }
    let mesh = r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &alloc::vec![[0.0; 2]; 12], indices: &ix })?;
    Ok(alloc::vec![(mesh, stoff)])
}

/// a disc one sees through, from both sides: a rotor at speed (a ring of the radius 1, faint towards the middle)
fn scheibe(r: &mut Renderer) -> gpu::Result<Netz> {
    const N: usize = 48;
    let mut stoff = |a: f32| {
        let mut m = Material::color(0.035, 0.036, 0.038);
        (m.base_color[3], m.roughness) = (a, 0.9);
        let mut d = render3d::MaterialDesc::new(m);
        (d.blend, d.double_sided) = (true, true);
        r.add_material_desc(&d)
    };
    let (innen, aussen) = (stoff(0.13)?, stoff(0.08)?);
    let mut netz = |a: f32, b: f32| {
        let (mut p, mut ix) = (Vec::new(), Vec::new());
        for i in 0..N {
            let (s, c) = physics::math::sincos(i as f64 * core::f64::consts::TAU / N as f64);
            p.push([a * c as f32, 0.0, a * s as f32]);
            p.push([b * c as f32, 0.0, b * s as f32]);
            let (k, n) = (2 * i as u32, 2 * ((i + 1) % N) as u32);
            ix.extend([k, n, k + 1, n, n + 1, k + 1]);
        }
        r.add_mesh(&MeshData { positions: &p, normals: &alloc::vec![[0.0, 1.0, 0.0]; 2 * N], uvs: &alloc::vec![[0.0; 2]; 2 * N], indices: &ix })
    };
    let (a, b) = (netz(0.10, 0.45)?, netz(0.45, 0.99)?);
    Ok(alloc::vec![(a, innen), (b, aussen)])
}

/// the marks: a hole with its lip of pushed up steel, a dent, a scratch, each in a burst of soot
fn flecken(r: &mut Renderer) -> gpu::Result<[Netz; 3]> {
    let mut stoff = |c: [f32; 3], metall: f32, rau: f32| {
        let mut m = Material::color(c[0], c[1], c[2]);
        (m.metallic, m.roughness) = (metall, rau);
        r.add_material(&m)
    };
    let blank = stoff([0.42, 0.40, 0.37], 0.75, 0.42)?;
    let russ = stoff([0.050, 0.046, 0.042], 0.0, 0.95)?;
    let loch = stoff([0.006, 0.006, 0.006], 0.0, 1.0)?;
    let mut netz = |profil: &[[f32; 2]], zackig: f32| {
        let (p, n, ix) = ring(profil, zackig);
        let uv = alloc::vec![[0.0f32; 2]; p.len()];
        r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &uv, indices: &ix })
    };
    let stern = netz(&[[0.185, 0.0015], [0.05, 0.006]], 0.45)?;
    let lippe = netz(&[[0.100, 0.002], [0.074, 0.020], [0.056, 0.009]], 0.12)?;
    let dunkel = netz(&[[0.058, 0.0105], [0.02, 0.0105]], 0.0)?;
    let delle = netz(&[[0.088, 0.002], [0.064, 0.013], [0.040, 0.004]], 0.10)?;
    let strich = netz(&[[0.075, 0.004], [0.045, 0.009]], 0.18)?;
    Ok([alloc::vec![(stern, russ), (lippe, blank), (dunkel, loch)], alloc::vec![(stern, russ), (delle, blank)], alloc::vec![(strich, blank)]])
}

/// where the exhaust comes out: beside the middle, how high, how far back
fn auspuff(b: &Bauart) -> [f64; 3] {
    match b.art {
        Art::Tiger => [0.42, 1.86, -3.12],
        _ => [0.50, b.dach - 0.55, b.mitte.z - b.halb.z - 0.12],
    }
}

impl Teile {
    /// only for the training area: the town has none of them
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt) -> Result<Teile, String> {
        let t0 = plat::time_us();
        let e = |x: gpu::GpuError| alloc::format!("Panzer: {x}");
        let bau = Bauart::alle()?;
        let mut v = Vorrat::default();
        // every kind that is there, its two wrecks after it
        let da: Vec<Art> = Art::ALLE.into_iter().filter(|a| welt.hat_munster(a.datei())).collect();
        let mut namen: Vec<(usize, usize, String)> = Vec::new();
        for a in &da {
            for (k, n) in ["", "_wrack1", "_wrack2"].into_iter().enumerate() {
                let n = alloc::format!("{}{n}", a.datei());
                if welt.hat_munster(&n) {
                    namen.push((a.nr(), k, n));
                }
            }
        }
        let mut l = Lader::neu(namen.iter().map(|n| (welt.munster_ordner(&n.2), Some(gruppierung(&bau[n.0])))).collect());
        let mut arten: Vec<Option<Artteile>> = (0..Art::ALLE.len()).map(|_| None).collect();
        for (art, k, name) in &namen {
            let Some(mut f) = l.naechstes()? else { return Err(alloc::format!("{name}: das Modell fehlt")) };
            f.spiegeln("schwinge", "schwinge vor");
            let m = Modell::neu(r, &mut v, &f)?;
            let mut gruppen = Vec::new();
            for g in &m.gruppen {
                let mut n: Netz = Vec::new();
                for &(mesh, k) in &g.teile {
                    n.push((mesh, v.stoff(r, &f.doc.materials[k], [1.0; 3]).map_err(e)?));
                }
                gruppen.push((g.name.clone(), n));
            }
            if *k == 0 {
                let mut rohr = f.dreiecke("rohr");
                rohr.extend(f.dreiecke("lauf"));
                arten[*art] = Some(Artteile { gruppen, wrack: [None, None], flaechen: [if f.dreiecke("wanne").is_empty() { f.dreiecke("rumpf") } else { f.dreiecke("wanne") }, f.dreiecke("turm"), rohr] });
            } else if let Some(a) = arten[*art].as_mut() {
                let mut hol = |n: &str| gruppen.iter().position(|g| g.0 == n).map(|i| gruppen.swap_remove(i).1).unwrap_or_default();
                a.wrack[k - 1] = Some([hol("wrack wanne"), hol("wrack turm")]);
            }
        }
        let wolken = wolken(s).map_err(e)?;
        {
            crate::out(&alloc::format!("  die Panzer: {} Modelle, {} Dreiecke in den Gruppen, {:.1} MB Texturen, {:.1} s\n", namen.len(), v.dreiecke, v.texel as f64 / 1e6, (plat::time_us() - t0) as f64 / 1e6));
        }
        Ok(Teile {
            bau,
            arten,
            eins: Vec::new(),
            plaetze: Vec::new(),
            wolken,
            uhr: 0.0,
            takt: f64::NAN,
            vorfall: 0,
            flecken: flecken(r).map_err(e)?,
            flieger: Vec::new(),
            schweife: Vec::new(),
            scheibe: scheibe(r).map_err(e)?,
            nebelrest: 0.0,
            jet: crate::bild_jet::Teile::neu(r, s).map_err(e)?,
            tau: tau(r).map_err(e)?,
            bruecken: Vec::new(),
            seile: Vec::new(),
            marken: Vec::new(),
            naechste: 0,
            lampen: s.lights().to_vec(),
            leuchtet: false,
            blitze: Vec::new(),
        })
    }

    /// the instances of one more tank, all of them under the ground
    fn dazu(&self, s: &mut Scene, art: usize) -> gpu::Result<Option<Eins>> {
        let Some(a) = self.arten[art].as_ref() else { return Ok(None) };
        let b = &self.bau[art];
        let mut netz = |n: &[(MeshId, MaterialId)]| -> gpu::Result<Stueck> {
            let mut v = Vec::with_capacity(n.len());
            for &(mesh, material) in n {
                v.push(s.add(Instance { mesh, material, transform: UNTEN })?);
            }
            Ok(v)
        };
        let mut eins = |name: &str| netz(a.gruppe(name));
        let (mut rollen, mut arme, mut stuetzen, mut glieder) = ([Vec::new(), Vec::new()], [Vec::new(), Vec::new()], [Vec::new(), Vec::new()], [Vec::new(), Vec::new()]);
        for k in 0..2 {
            for i in 0..b.n() {
                // (a helicopter's single wheel in the middle is there once; what folds away is made of joints)
                if i >= b.raeder || k == 1 && b.antrieb == Antrieb::Luft && b.spur_je[i] == 0.0 {
                    rollen[k].push(Vec::new());
                    arme[k].push(Vec::new());
                    continue;
                }
                rollen[k].push(eins(if b.rad[i] == 0 { "laufrad a" } else { "laufrad b" })?);
                if b.antrieb != Antrieb::Kette {
                    // (turned round, the mirror image front to back is the one left to right)
                    arme[k].push(eins(if k == 0 { "schwinge" } else { "schwinge vor" })?);
                    continue;
                }
                // (an arm that points ahead is the mirror image of one that trails; the right side's are turned round)
                let nach = b.arm_nach[i] > 0.0 && !(k == 1 && b.arm_gegen) || b.arm_nach[i] < 0.0 && k == 1 && b.arm_gegen;
                arme[k].push(eins(if nach == (k == 0) { "schwinge" } else { "schwinge vor" })?);
            }
            for _ in &b.stuetz {
                stuetzen[k].push(eins("stuetzrolle")?);
            }
            for _ in 0..b.glieder {
                glieder[k].push(eins("kette")?);
            }
        }
        let mut antennen = Vec::new();
        for _ in &b.antennen {
            antennen.push(eins("antenne")?);
        }
        let mut gelenke = Vec::new();
        for g in &b.gelenke {
            gelenke.push(eins(&alloc::format!("gelenk {}", g.name))?);
        }
        let mut raketen = Vec::new();
        for _ in &b.raketen {
            raketen.push(eins("rakete")?);
        }
        let (rotoren, heck, rumpf) = ([eins("rotor 1")?, eins("rotor 2")?], eins("heckrotor")?, eins("rumpf")?);
        let (mut wanne, bugmg, turm, rohr, lauf, luke) = (eins("wanne")?, eins("bugmg")?, eins("turm")?, eins("rohr")?, eins("lauf")?, eins("luke")?);
        wanne.extend(rumpf);
        let (trieb, leit) = ([eins("treibrad")?, eins("treibrad")?], [eins("leitrad")?, eins("leitrad")?]);
        let mut scheiben = [Vec::new(), Vec::new(), Vec::new()];
        if let Some(f) = b.luft.as_ref().filter(|f| f.jet.is_none()) {
            scheiben[0] = netz(&self.scheibe)?;
            if f.rotor_2.is_some() {
                scheiben[1] = netz(&self.scheibe)?;
            }
            if f.heckrotor.is_some() {
                scheiben[2] = netz(&self.scheibe)?;
            }
        }
        let mut wrack = [[Vec::new(), Vec::new()], [Vec::new(), Vec::new()]];
        for (w, n) in wrack.iter_mut().zip(&a.wrack) {
            if let Some(n) = n {
                *w = [netz(&n[0])?, netz(&n[1])?];
            }
        }
        let jet = self.jet.dazu(s, b, &|n| a.gruppe(n).to_vec())?;
        Ok(Some(Eins {
            art,
            geburt: 0,
            jet,
            wanne,
            bugmg,
            turm,
            rohr,
            lauf,
            luke,
            antennen,
            rollen,
            arme,
            stuetzen,
            trieb,
            leit,
            glieder,
            gelenke,
            rotoren,
            scheiben,
            heck,
            raketen,
            wrack,
            fort: true,
            wrack_fort: [true; 2],
            schuss: 0,
            kugel: 0,
            rest: [0.0; 6],
            abblasen: None,
            loecher: Vec::new(),
        }))
    }

    /// `takt`: the game's time in ticks; `innen`: the picture is seen from the player's seat
    pub fn setzen(&mut self, s: &mut Scene, g: &Gefechtsbild, takt: f64, innen: bool) -> gpu::Result<()> {
        // ---- as many as there are, each of its kind
        while self.eins.len() > g.panzer.len() {
            if let Some(mut e) = self.eins.pop() {
                e.verstecken(s)?;
                for id in e.alle() {
                    s.remove(id)?;
                }
            }
        }
        for (i, st) in g.panzer.iter().enumerate() {
            if let Some(e) = self.eins.get_mut(i).filter(|e| e.art == st.art) {
                if e.geburt != st.geburt {
                    // (another one in its place: nothing has happened to it yet)
                    (e.geburt, e.schuss, e.kugel, e.abblasen) = (st.geburt, 0, 0, None);
                    e.loecher.clear();
                    for m in self.marken.iter_mut().filter(|m| m.panzer == i) {
                        m.gross = [0.0; 3];
                    }
                }
                continue;
            }
            let Some(mut e) = self.dazu(s, st.art)? else { return Ok(()) };
            e.geburt = st.geburt;
            // (a shot of before this scene is not seen again)
            e.schuss = st.schuss.map_or(0, |x| x.nr);
            e.kugel = st.kugeln.iter().flatten().map(|k| k.nr).max().unwrap_or(0);
            if i < self.eins.len() {
                self.eins[i].verstecken(s)?;
                for id in self.eins[i].alle() {
                    s.remove(id)?;
                }
                self.eins[i] = e;
            } else {
                self.eins.push(e);
            }
        }
        if g.panzer.is_empty() {
            return Ok(());
        }
        for (i, st) in g.panzer.iter().enumerate() {
            // (through the sight the barrel beside it would stand as a dark wedge in the picture: it is left out there)
            let optik = innen && g.mein == Some(i) && st.platz == panzer::Platz::Richtschuetze;
            let b = self.bau[st.art].clone();
            self.eins[i].setzen(s, &b, st, optik, &mut self.plaetze, takt)?;
        }
        // ---- the bridges that lie
        while self.bruecken.len() > g.bruecken.len() || self.bruecken.iter().zip(&g.bruecken).any(|(a, b)| (a.0, a.1) != (b.0, b.1)) {
            for id in self.bruecken.pop().map(|x| x.2).unwrap_or_default() {
                s.remove(id)?;
            }
        }
        for (k, (art, gelenk, i)) in g.bruecken.iter().enumerate() {
            if k >= self.bruecken.len() {
                let mut neu = Vec::new();
                let name = alloc::format!("gelenk {}", self.bau[*art].gelenke[*gelenk].name);
                for &(mesh, material) in self.arten[*art].as_ref().map_or(&[][..], |a| a.gruppe(&name)) {
                    neu.push(s.add(Instance { mesh, material, transform: UNTEN })?);
                }
                self.bruecken.push((*art, *gelenk, neu));
            }
            leg(s, &self.bruecken[k].2, i)?;
        }
        // ---- the ropes: thin black bars from hook to hook, from a crane's head down to its block
        let mut taue: Vec<(Vec3, Vec3)> = g.seil.into_iter().collect();
        for st in g.panzer.iter().filter(|p| !p.ende.is_some_and(|e| e.wrack)) {
            let b = &self.bau[st.art];
            for (k, x) in b.gelenke.iter().enumerate().filter(|(_, x)| !x.hubseil.is_empty()) {
                let i = gelenk_iso(b, &st.lage, st.turm, st.rohr, &st.gelenke, k);
                let w = st.gelenke[k];
                taue.extend(x.hubseil.iter().filter(|_| w > 0.05).map(|q| {
                    let unten = Vec3::new(q[0], 0.0, q[1]);
                    (i.transform_point(unten - x.achse * w), i.transform_point(unten))
                }));
            }
        }
        while self.seile.len() < taue.len() {
            let mut neu = Vec::new();
            for &(mesh, material) in &self.tau {
                neu.push(s.add(Instance { mesh, material, transform: UNTEN })?);
            }
            self.seile.push(neu);
        }
        for (n, stueck) in self.seile.iter().enumerate() {
            let t = taue.get(n).map_or(UNTEN, |&(a, b)| {
                let w = b - a;
                transform(&Iso::new((a + b) * 0.5, Quat::from_rotation_arc(Vec3::new(0.0, 0.0, 1.0), w.normalize_or_zero())), [1.0, 1.0, w.length() as f32])
            });
            for &id in stueck {
                s.set_transform(id, &t)?;
            }
        }
        self.marken_setzen(s, g)?;
        self.wolken_setzen(s, g, takt, innen)
    }

    /// the marks go with what they are in; those of a tank that has become its wreck (it has holes of its own) or is new are gone
    fn marken_setzen(&mut self, s: &mut Scene, g: &Gefechtsbild) -> gpu::Result<()> {
        for m in &self.marken {
            let t = match g.panzer.get(m.panzer).filter(|p| !p.ende.is_some_and(|e| e.wrack)) {
                Some(st) if m.gross[0] > 0.0 => transform(&rahmen(&self.bau[st.art], st, m.gruppe).mul(&m.lokal), m.gross),
                _ => UNTEN,
            };
            for &id in m.inst.iter().flatten() {
                s.set_transform(id, &t)?;
            }
        }
        Ok(())
    }

    /// a hit leaves its mark: on the model's face under the place in the armour
    fn markieren(&mut self, s: &mut Scene, st: &Stand, i: usize, v: &Vorfall, gr: Gruppe, art: usize) -> gpu::Result<()> {
        let Some(a) = self.arten[st.art].as_ref() else { return Ok(()) };
        let b = &self.bau[st.art];
        let f = rahmen(b, st, gr);
        let (o, n) = (f.inverse_transform_point(v.ort), f.rot.inverse_rotate(v.normal));
        let netz = &a.flaechen[match gr { Gruppe::Wanne => 0, Gruppe::Turm => 1, Gruppe::Rohr => 2 }];
        let Some((t, fn_)) = treffe(netz, o + n * 0.45, -n, 1.0) else { return Ok(()) };
        let p = o + n * (0.45 - t);
        // its frame: z out of the plate, y along the way of the shell (a scratch is long that way)
        let d = f.rot.inverse_rotate(v.richtung);
        let y = (d - fn_ * d.dot(fn_)).normalize_or_zero();
        let y = if y == Vec3::ZERO { fn_.any_perpendicular() } else { y };
        let erst = Quat::from_rotation_arc(Vec3::new(0.0, 0.0, 1.0), fn_);
        let y1 = erst.rotate(Vec3::Y);
        let rot = Quat::from_axis_angle(fn_, physics::math::atan2(y1.cross(y).dot(fn_), y1.dot(y))).mul(erst);
        // (a small calibre leaves a small one)
        let klein = physics::math::sqrt(v.mass).clamp(0.40, 1.25) as f32;
        let gross = if art == 2 { [0.8, 3.6, 1.0] } else { [klein; 3] };
        let lokal = Iso::new(p + fn_ * 0.002, rot);
        if self.marken.len() >= MARKEN {
            // (the oldest goes)
            let k = self.naechste % MARKEN;
            for &id in self.marken[k].inst.iter().flatten() {
                s.remove(id)?;
            }
            self.marken.swap_remove(k);
        }
        self.naechste += 1;
        let mut inst = Vec::new();
        for &(mesh, material) in &self.flecken[art] {
            inst.push(s.add(Instance { mesh, material, transform: UNTEN })?);
        }
        self.marken.push(Marke { inst: [inst], panzer: i, gruppe: gr, lokal, gross });
        Ok(())
    }

    fn wolken_setzen(&mut self, s: &mut Scene, g: &Gefechtsbild, takt: f64, innen: bool) -> gpu::Result<()> {
        // (a script's run draws seldom: what was in the air then has gone meanwhile)
        let lang = if self.takt.is_finite() { clamp((takt - self.takt) * DT, 0.0, 60.0) } else { 0.0 };
        let dt = lang.min(0.25);
        if !self.takt.is_finite() {
            self.vorfall = g.vorfaelle.last().map_or(0, |v| v.nr);
        }
        self.takt = takt;
        self.uhr += lang;
        s.set_time(self.uhr);
        let uhr = self.uhr;
        let hoch = [0.0, 1.0, 0.0];
        // ---- what happened
        for v in g.vorfaelle.iter().filter(|v| v.nr > self.vorfall).copied().collect::<Vec<_>>() {
            self.vorfall = v.nr;
            let i = v.panzer.map(|p| p as usize);
            let st = i.and_then(|i| g.panzer.get(i)).copied();
            let o = (v.ort + v.normal * 0.06).to_array();
            let (n, r) = (v.normal.to_array(), v.richtung.to_array());
            {
                let w = &self.wolken;
                match v.was {
                    Was::Einschlag => {
                        let m = v.mass.clamp(0.12, 1.6);
                        s.emit(w.blitz, o, n, (10.0 * m) as u32 + 1)?;
                        s.emit(w.funken, o, n, (30.0 * m) as u32 + 2)?;
                        s.emit(w.brocken, o, n, (60.0 * m) as u32 + 2)?;
                        // (fewer puffs where it comes in close by: they are as large in the picture as the house)
                        let weit = g.meiner().map_or(60.0, |m| (v.ort - m.lage.pos).length());
                        s.emit(w.wolke, o, n, (clamp(0.6 * weit, 5.0, 26.0) * m) as u32 + 1)?;
                    }
                    Was::Sprengung => {
                        // (a blast of 7 m is a tank's high explosive shell)
                        let m = (v.mass / 7.0).clamp(0.15, 2.6);
                        let zahl = |n: f64| (n * m) as u32 + 1;
                        s.emit(w.ball, o, hoch, zahl(16.0))?;
                        s.emit(w.blitz, o, hoch, zahl(12.0))?;
                        s.emit(w.qualm, o, hoch, zahl(14.0))?;
                        s.emit(w.brocken, o, hoch, zahl(50.0))?;
                        s.emit(w.truemmer, o, hoch, zahl(14.0))?;
                        s.emit(w.boden, o, hoch, zahl(18.0))?;
                        if v.mass > 5.0 {
                            self.blitze.push((0.12, v.ort + Vec3::new(0.0, 1.0, 0.0)));
                        }
                    }
                    Was::Abpraller => {
                        s.emit(w.stahl, o, r, (90.0 * v.mass.clamp(0.1, 1.5)) as u32)?;
                        s.emit(w.blitz, o, r, 5)?;
                        s.emit(w.wolke, o, n, 3)?;
                    }
                    Was::Gestoppt => {
                        s.emit(w.blitz, o, n, 9)?;
                        s.emit(w.stahl, o, n, (110.0 * v.mass.clamp(0.1, 1.5)) as u32)?;
                        s.emit(w.wolke, o, n, 5)?;
                    }
                    Was::Durchschlag => {
                        s.emit(w.blitz, o, n, 14)?;
                        s.emit(w.stahl, o, n, (130.0 * v.mass.clamp(0.1, 1.5)) as u32)?;
                        s.emit(w.glut, o, n, 26)?;
                        s.emit(w.qualm, o, n, 5)?;
                    }
                    Was::Austritt => {
                        s.emit(w.stahl, o, r, 80)?;
                        s.emit(w.glut, o, r, 20)?;
                    }
                    Was::KetteRiss(_) => {
                        s.emit(w.stahl, o, hoch, 60)?;
                        s.emit(w.brocken, o, hoch, 26)?;
                        s.emit(w.ketten, o, hoch, 14)?;
                    }
                    Was::KetteGanz(_) | Was::Geflickt | Was::Brand => {}
                    Was::Geloescht => s.emit(w.dampf, (v.ort + Vec3::new(0.0, 1.9, 0.0)).to_array(), hoch, 30)?,
                    Was::Abblasen => {
                        s.emit(w.truemmer, o, hoch, 16)?;
                        s.emit(w.strahl, o, hoch, 30)?;
                    }
                    Was::Stichflamme => s.emit(w.glut, o, hoch, 60)?,
                    Was::Explosion => {
                        s.emit(w.ball, o, hoch, 110)?;
                        s.emit(w.qualm, o, hoch, 90)?;
                        s.emit(w.truemmer, o, hoch, 110)?;
                        s.emit(w.glut, o, hoch, 150)?;
                        s.emit(w.strahl, o, hoch, 90)?;
                        s.emit(w.boden, (v.ort - Vec3::new(0.0, 1.5, 0.0)).to_array(), hoch, 60)?;
                        self.blitze.push((0.0, v.ort + Vec3::new(0.0, 1.5, 0.0)));
                    }
                    Was::Verpuffung => {
                        s.emit(w.ball, o, hoch, 56)?;
                        s.emit(w.qualm, o, hoch, 56)?;
                        s.emit(w.truemmer, o, hoch, 24)?;
                        s.emit(w.glut, o, hoch, 70)?;
                        self.blitze.push((0.02, v.ort + Vec3::new(0.0, 1.0, 0.0)));
                    }
                    Was::Aus => {
                        s.emit(w.qualm, o, hoch, 26)?;
                        s.emit(w.stahl, o, hoch, 60)?;
                        s.emit(w.boden, (v.ort - Vec3::new(0.0, 1.9, 0.0)).to_array(), hoch, 34)?;
                    }
                    Was::Aufschlag => {
                        s.emit(w.boden, o, hoch, 40)?;
                        s.emit(w.stahl, o, hoch, 30)?;
                        s.emit(w.brocken, o, hoch, 30)?;
                    }
                }
            }
            let (Some(i), Some(st)) = (i, st) else { continue };
            if let Some(gr) = v.gruppe.filter(|_| !st.ende.is_some_and(|e| e.wrack)) {
                let art = match v.was {
                    Was::Durchschlag => 0,
                    Was::Gestoppt => 1,
                    _ => 2,
                };
                self.markieren(s, &st, i, &v, gr, art)?;
                if art == 0 {
                    let f = rahmen(&self.bau[st.art], &st, gr);
                    self.eins[i].loecher.push((2.6, gr, f.inverse_transform_point(v.ort), f.rot.inverse_rotate(v.normal)));
                }
            }
            if v.was == Was::Abblasen {
                let f = rahmen(&self.bau[st.art], &st, Gruppe::Turm);
                self.eins[i].abblasen = Some((0.0, f.inverse_transform_point(v.ort)));
            }
        }
        // ---- the shells
        for f in &g.geschosse {
            let r = f.v.normalize_or_zero();
            if f.flug == Flug::Geschoss {
                s.emit(if f.kaliber < 60.0 { self.wolken.kleine } else { self.wolken.granate }, (f.ort - r * 4.0).to_array(), r.to_array(), 1)?;
                continue;
            }
            // (a bomb falls without a motor)
            if f.gleitet {
                continue;
            }
            s.emit(self.wolken.duese, (f.ort - r * if f.last.is_some() { 1.6 } else { 0.5 }).to_array(), (-r).to_array(), 5)?;
            // (its smoke all along the way it made since the last picture)
            let k = match self.schweife.iter().position(|x| x.0 == f.nr) {
                Some(k) => k,
                None => {
                    self.schweife.push((f.nr, f.ort - f.v * DT));
                    self.schweife.len() - 1
                }
            };
            let von = self.schweife[k].1;
            let weg = f.ort - von;
            let n = ((weg.length() / 1.6) as usize).min(14);
            for i in 0..n {
                let p = von + weg * ((i as f64 + 0.5) / n as f64);
                s.emit(self.wolken.schweif, (p - r * 0.8).to_array(), hoch, 1)?;
            }
            if n > 0 {
                self.schweife[k].1 = f.ort;
            }
        }
        self.schweife.retain(|x| g.geschosse.iter().any(|f| f.nr == x.0));
        // ---- the smoke
        self.nebelrest += 7.0 * dt;
        let n = self.nebelrest as u32;
        self.nebelrest -= n as f64;
        for (o, t) in &g.nebel {
            // (a burst at first, then it stands and thins out)
            if *t < dt + DT {
                s.emit(self.wolken.funken, (*o + Vec3::new(0.0, 5.0, 0.0)).to_array(), [0.0, -1.0, 0.0], 30)?;
                s.emit(self.wolken.nebel, (*o + Vec3::new(0.0, 1.8, 0.0)).to_array(), hoch, 8)?;
            }
            if *t < game2_core::gefecht::NEBEL_DAUER - 4.0 {
                s.emit(self.wolken.nebel, (*o + Vec3::new(0.0, 1.8, 0.0)).to_array(), hoch, n)?;
            }
        }
        // ---- the missiles' models
        let lenk: Vec<&Flieger> = g.geschosse.iter().filter(|f| f.flug == Flug::Lenk).collect();
        for (i, f) in lenk.iter().enumerate() {
            if self.flieger.get(i).is_none_or(|x| x.0 != (f.art, f.last)) {
                let mut neu = Vec::new();
                for &(mesh, material) in self.arten[f.art].as_ref().map_or(&[][..], |a| a.gruppe(f.last.and_then(|k| crate::bild_jet::last_gruppe(&self.bau[f.art], k)).unwrap_or("rakete"))) {
                    neu.push(s.add(Instance { mesh, material, transform: UNTEN })?);
                }
                if i < self.flieger.len() {
                    for id in core::mem::replace(&mut self.flieger[i], ((f.art, f.last), neu)).1 {
                        s.remove(id)?;
                    }
                } else {
                    self.flieger.push(((f.art, f.last), neu));
                }
            }
            let rot = Quat::from_rotation_arc(Vec3::new(0.0, 0.0, 1.0), f.v.normalize_or_zero());
            leg(s, &self.flieger[i].1, &Iso::new(f.ort, rot))?;
        }
        while self.flieger.len() > lenk.len() {
            for id in self.flieger.pop().map(|x| x.1).unwrap_or_default() {
                s.remove(id)?;
            }
        }
        // ---- each tank's own
        let mut lichter: Vec<Light> = Vec::new();
        for (i, st) in g.panzer.iter().enumerate() {
            let b = self.bau[st.art].clone();
            let optik = innen && g.mein == Some(i) && st.platz == panzer::Platz::Richtschuetze;
            self.eins[i].wolken(s, &self.wolken, &b, st, dt, uhr, optik, &mut lichter)?;
            if let Some(j) = self.eins[i].jet.as_mut() {
                j.wolken(s, &self.jet, &b, st, dt, &mut lichter)?;
            }
        }
        let arten = &self.arten;
        self.jet.frei(s, &g.fackeln, g.schirm, dt, uhr, &|k, n| arten.get(k).and_then(|a| a.as_ref()).map_or(Vec::new(), |a| a.gruppe(n).to_vec()), &mut lichter)?;
        for (t, o) in self.blitze.iter_mut() {
            let k = (1.0 - *t / 0.45) as f32;
            lichter.push(Light::point(o.to_array(), [1.0, 0.62, 0.28], 900.0 * k * k, Some(60.0)));
            *t += lang;
        }
        self.blitze.retain(|b| b.0 < 0.45);
        // ---- what shines lights what is around
        if !lichter.is_empty() || self.leuchtet {
            self.leuchtet = !lichter.is_empty();
            lichter.splice(0..0, self.lampen.iter().copied());
            s.set_lights(&lichter)?;
        }
        Ok(())
    }
}

/// a group's frame in the world (the turret where it flew to)
fn rahmen(b: &Bauart, st: &Stand, g: Gruppe) -> Iso {
    let turm = st.turm_ab.unwrap_or_else(|| turm_iso(b, &st.lage, st.turm));
    match g {
        Gruppe::Wanne => st.lage,
        Gruppe::Turm => turm,
        Gruppe::Rohr => turm.mul(&rohr_iso(b, st.rohr)),
    }
}

/// the first face a ray meets within `weit`: how far, its direction towards the ray's beginning
fn treffe(netz: &[Dreieck], o: Vec3, d: Vec3, weit: f64) -> Option<(f64, Vec3)> {
    let v = |a: [f32; 3]| Vec3::new(a[0] as f64, a[1] as f64, a[2] as f64);
    let mut best: Option<(f64, Vec3)> = None;
    for t in netz {
        let a = v(t[0]);
        let (e1, e2) = (v(t[1]) - a, v(t[2]) - a);
        let n = e1.cross(e2);
        let nd = n.dot(d);
        if nd > -1e-12 {
            continue;
        }
        let w = o - a;
        let q = w.cross(e1);
        let h = d.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-14 {
            continue;
        }
        let (u, x) = (w.dot(h) / det, d.dot(q) / det);
        let s = e2.dot(q) / det;
        if u >= 0.0 && x >= 0.0 && u + x <= 1.0 && s >= 0.0 && s <= weit && best.is_none_or(|b| s < b.0) {
            best = Some((s, n.normalize_or_zero()));
        }
    }
    best
}

fn leg(s: &mut Scene, t: &Stueck, i: &Iso) -> gpu::Result<()> {
    let x = transform(i, [1.0; 3]);
    for &id in t {
        s.set_transform(id, &x)?;
    }
    Ok(())
}

impl Eins {
    fn ganze(&self) -> Vec<InstanceId> {
        let einzeln = [&self.wanne, &self.bugmg, &self.turm, &self.rohr, &self.lauf, &self.luke].into_iter();
        let viele = self.antennen.iter().chain(self.trieb.iter()).chain(self.leit.iter()).chain(self.rollen.iter().flatten()).chain(self.arme.iter().flatten()).chain(self.stuetzen.iter().flatten()).chain(self.glieder.iter().flatten()).chain(self.gelenke.iter()).chain(self.rotoren.iter()).chain(self.scheiben.iter()).chain(self.raketen.iter()).chain(core::iter::once(&self.heck));
        einzeln.chain(viele).flatten().copied().chain(self.jet.iter().flat_map(|j| j.alle())).collect()
    }

    fn alle(&self) -> Vec<InstanceId> {
        let mut v = self.ganze();
        v.extend(self.wrack.iter().flatten().flatten().copied());
        v
    }

    fn verstecken(&mut self, s: &mut Scene) -> gpu::Result<()> {
        if !self.fort {
            self.fort = true;
            for id in self.ganze() {
                s.set_transform(id, &UNTEN)?;
            }
        }
        for k in 0..2 {
            self.wrack_weg(s, k)?;
        }
        Ok(())
    }

    fn wrack_weg(&mut self, s: &mut Scene, k: usize) -> gpu::Result<()> {
        if !self.wrack_fort[k] {
            self.wrack_fort[k] = true;
            for &id in self.wrack[k].iter().flatten() {
                s.set_transform(id, &UNTEN)?;
            }
        }
        Ok(())
    }

    /// every instance where the Stand says
    fn setzen(&mut self, s: &mut Scene, b: &Bauart, st: &Stand, optik: bool, plaetze: &mut Vec<[f64; 3]>, takt: f64) -> gpu::Result<()> {
        let l = st.lage;
        // ---- its wreck, where the kind has one (a tank baked without stays as it is)
        if let Some(e) = st.ende.filter(|e| e.wrack) {
            let k = if e.ende == Ende::Beschaedigt { 0 } else { 1 };
            if !self.wrack[k][0].is_empty() {
                if !self.fort {
                    self.verstecken(s)?;
                }
                self.wrack_weg(s, 1 - k)?;
                self.wrack_fort[k] = false;
                leg(s, &self.wrack[k][0], &l)?;
                // (a helicopter's second piece is its tail, in the fuselage's frame)
                let zweites = if b.luft.is_some() { st.turm_ab.unwrap_or(l) } else { rahmen(b, st, Gruppe::Turm) };
                return leg(s, &self.wrack[k][1], &zweites);
            }
        }
        for k in 0..2 {
            self.wrack_weg(s, k)?;
        }
        self.fort = false;
        leg(s, &self.wanne, &l)?;
        leg(s, &self.bugmg, &bug_iso(b, &l, st.bug))?;
        let turm = rahmen(b, st, Gruppe::Turm);
        let rohr = turm.mul(&rohr_iso(b, st.rohr));
        leg(s, &self.turm, &turm)?;
        leg(s, &self.rohr, &rohr)?;
        leg(s, &self.lauf, &if optik { Iso::at(Vec3::new(0.0, -60.0, 0.0)) } else { rohr.mul(&Iso::at(Vec3::new(0.0, 0.0, -st.zurueck))) })?;
        // (the lid swings up over its hinge)
        let u = st.luke * st.luke * (3.0 - 2.0 * st.luke);
        let (angel, gier, auf) = b.luke;
        let deckel = if b.luke_fest { turm_iso(b, &l, 0.0) } else { turm };
        leg(s, &self.luke, &deckel.mul(&Iso::new(angel, Quat::from_axis_angle(Vec3::Y, gier))).mul(&um_x(-u * auf)))?;
        let biegt = Quat::from_axis_angle(Vec3::X, st.antenne[1]).mul(Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), -st.antenne[0]));
        for (t, p) in self.antennen.iter().zip(&b.antennen) {
            leg(s, t, &if b.antennen_am_turm { turm } else { l }.mul(&Iso::new(*p, biegt)))?;
        }
        // ---- what moves on joints, the missiles that still hang there
        for (k, t) in self.gelenke.iter().enumerate() {
            // (the pilot of a jet has gone with its canopy and his seat)
            let fort = st.bruecke_weg && b.teil_der_bruecke(k) || st.jet.is_some_and(|j| j.leer) && matches!(b.gelenke[k].name.as_str(), "haube" | "sitz");
            leg(s, t, &if fort { Iso::at(Vec3::new(0.0, -60.0, 0.0)) } else { gelenk_iso(b, &l, st.turm, st.rohr, &st.gelenke, k) })?;
        }
        if !self.raketen.is_empty() {
            let i = an_iso(b, &l, st.turm, st.rohr, &st.gelenke, b.raketen_an);
            let n = self.raketen.len();
            for (k, (t, p)) in self.raketen.iter().zip(&b.raketen).enumerate() {
                leg(s, t, &if (n - k) as u32 <= st.raketen { i.mul(&Iso::at(*p)) } else { Iso::at(Vec3::new(0.0, -60.0, 0.0)) })?;
            }
        }
        if let Some(j) = self.jet.as_mut() {
            j.setzen(s, b, st, takt)?;
        }
        // ---- the rotors: at speed a disc over the blades
        if let Some(f) = b.luft.as_ref().filter(|f| f.jet.is_none()) {
            let [w, schnell] = st.rotor;
            let schleier = clamp((schnell - 0.45) / 0.35, 0.0, 1.0);
            let platte = |s: &mut Scene, t: &Stueck, i: &Iso, r: f64| -> gpu::Result<()> {
                let x = if schleier > 0.01 { transform(i, [r as f32, 1.0, r as f32]) } else { UNTEN };
                for &id in t {
                    s.set_transform(id, &x)?;
                }
                Ok(())
            };
            for k in 0..2 {
                let i = l.mul(&rotor_iso(b, k, w));
                leg(s, &self.rotoren[k], &i)?;
                platte(s, &self.scheiben[k], &i, f.rotor_r)?;
            }
            if let Some(h) = heckrotor_iso(b, w) {
                let i = l.mul(&h);
                leg(s, &self.heck, &i)?;
                platte(s, &self.scheiben[2], &i.mul(&Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), core::f64::consts::FRAC_PI_2))), f.heckrotor_r)?;
            }
        }
        // ---- the running gear
        let wende = Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI));
        if b.antrieb != Antrieb::Kette {
            for k in 0..2 {
                let seite = if k == 0 { 1.0 } else { -1.0 };
                for i in 0..b.raeder {
                    let r = if b.rad[i] == 1 { b.luft.as_ref().map_or(b.rolle_r, |f| f.rolle_r_b) } else { b.rolle_r };
                    let ort = l.mul(&Iso::new(Vec3::new(seite * b.spur_je[i], b.rolle_y - b.rolle_r + r + st.hub[k][i], b.achsen[i]), Quat::from_axis_angle(Vec3::Y, st.lenk * b.lenken[i])));
                    let rollt = um_x(st.weg[k] / r);
                    leg(s, &self.rollen[k][i], &ort.mul(&if k == 0 { rollt } else { rollt.mul(&wende) }))?;
                    let halter = l.mul(&Iso::at(Vec3::new(seite * b.spur_je[i], b.rolle_y + st.hub[k][i], b.achsen[i])));
                    leg(s, &self.arme[k][i], &if k == 0 { halter } else { halter.mul(&wende) })?;
                }
            }
            return Ok(());
        }
        let ruhe = (b.rolle_y - b.arm_y) / b.arm;
        let tief = b.arm * sqrt(1.0 - ruhe * ruhe);
        for k in 0..2 {
            let seite = if k == 0 { 1.0 } else { -1.0 };
            let x = seite * b.spur;
            let dreh = |w: f64| if k == 0 { um_x(w) } else { um_x(w).mul(&wende) };
            for i in 0..b.n() {
                let (y, z) = (b.rolle_y + st.hub[k][i], b.achsen[i]);
                // (each wheel has its own turn: they were not put on all alike)
                leg(s, &self.rollen[k][i], &l.mul(&Iso::at(Vec3::new(x, y, z))).mul(&dreh(st.weg[k] / b.rolle_r + 0.65 * i as f64)))?;
                let q = clamp((y - b.arm_y) / b.arm, -0.98, 0.98);
                let w = physics::math::atan2(q, sqrt(1.0 - q * q));
                let nach = b.arm_nach[i] * if k == 1 && b.arm_gegen { -1.0 } else { 1.0 };
                leg(s, &self.arme[k][i], &l.mul(&Iso::at(Vec3::new(seite * b.arm_x, b.arm_y, z + nach * tief))).mul(&dreh(nach * w)))?;
            }
            for (t, p) in self.stuetzen[k].iter().zip(&b.stuetz) {
                leg(s, t, &l.mul(&Iso::at(Vec3::new(x, p[1], p[0]))).mul(&dreh(-st.weg[k] / p[2])))?;
            }
            let weg = kettenweg(b, &st.hub[k]);
            let zahn = weg.glieder(st.weg[k], st.liegt[k], plaetze);
            leg(s, &self.trieb[k], &l.mul(&Iso::at(Vec3::new(x, b.trieb[1], b.trieb[0]))).mul(&dreh(zahn)))?;
            leg(s, &self.leit[k], &l.mul(&Iso::at(Vec3::new(x, b.leit[1], b.leit[0]))).mul(&dreh(st.weg[k] / b.leit_r)))?;
            for (t, p) in self.glieder[k].iter().zip(plaetze.iter()) {
                leg(s, t, &l.mul(&Iso::at(Vec3::new(x, p[1], p[0]))).mul(&um_x(-p[2])))?;
            }
        }
        Ok(())
    }

    /// what comes out of it in this frame: the guns' fire, the exhaust, the dust, smoke and flames of what is hurt
    #[allow(clippy::too_many_arguments)]
    fn wolken(&mut self, s: &mut Scene, w: &Wolken, b: &Bauart, st: &Stand, dt: f64, uhr: f64, optik: bool, lichter: &mut Vec<Light>) -> gpu::Result<()> {
        let l = st.lage;
        let hoch = [0.0, 1.0, 0.0];
        let rohr = rahmen(b, st, Gruppe::Rohr);
        // ---- a shot
        if let Some(x) = st.schuss.filter(|x| x.nr != self.schuss) {
            let neu = x.nr > self.schuss;
            self.schuss = x.nr;
            if neu {
                let (m, r) = (x.muendung.to_array(), x.richtung);
                let quer = rohr.rot.rotate(Vec3::X);
                // ---- a rocket leaves its pod, a missile its rail: fire and smoke behind it
                if x.flug != Flug::Geschoss {
                    s.emit(w.duese, m, (-r).to_array(), 14)?;
                    s.emit(w.schweif, m, (-r).to_array(), if optik { 3 } else { 12 })?;
                } else if x.kaliber < 60.0 {
                    s.emit(w.bk, m, r.to_array(), if x.kaliber < 20.0 { 4 } else { 8 })?;
                    s.emit(w.funken, m, r.to_array(), if x.kaliber < 20.0 { 2 } else { 5 })?;
                    s.emit(w.auspuff, m, r.to_array(), if optik { 0 } else { 2 })?;
                } else {
                    s.emit(w.blitz, m, r.to_array(), 26)?;
                    s.emit(w.funken, m, r.to_array(), 44)?;
                    // (through the sight, four metres behind the muzzle, none of it: one puff there covers all of the picture, and the gunner
                    // wants to see where he hit)
                    s.emit(w.pulver, m, r.to_array(), if optik { 0 } else { 16 })?;
                    // (a muzzle brake throws a good part of it to the sides)
                    if !b.w.waffen[0].pfeil() && b.luft.is_none() {
                        for q in [quer, -quer] {
                            let o = (x.muendung - r * 0.25 + q * 0.15).to_array();
                            let d = (q - r * 0.35).to_array();
                            s.emit(w.blitz, o, d, 8)?;
                            s.emit(w.pulver, o, d, if optik { 0 } else { 7 })?;
                        }
                    }
                    let unten = Vec3::new(x.muendung.x, l.pos.y + 0.5, x.muendung.z);
                    s.emit(w.boden, unten.to_array(), hoch, if optik { 0 } else { 16 })?;
                }
            }
        }
        if st.schuss.is_some() && st.seit < 0.10 {
            let k = (1.0 - st.seit / 0.10) as f32 * st.schuss.map_or(1.0, |x| (x.kaliber / 88.0).clamp(0.08, 1.3)) as f32;
            let p = rohr.transform_point(Vec3::new(0.0, 0.0, b.muendung + 0.7));
            lichter.push(Light::point(p.to_array(), [1.0, 0.66, 0.32], 420.0 * k, Some(45.0)));
        }
        // ---- the machine guns
        let mut neu: Vec<panzer::Kugel> = st.kugeln.iter().flatten().filter(|k| k.nr > self.kugel).copied().collect();
        neu.sort_by_key(|k| k.nr);
        for k in neu {
            self.kugel = k.nr;
            let (o, r) = (k.von.to_array(), k.richtung.to_array());
            s.emit(w.mg, o, r, 5)?;
            if k.leucht {
                if let Some(i) = LEUCHTSPUR.iter().rposition(|l| (*l as f64) < k.weit / KUGEL_V) {
                    s.emit(w.spuren[i], (k.von + k.richtung * 1.2).to_array(), r, 1)?;
                }
            }
            if let Some((p, n)) = k.treffer {
                let o = (p + n * 0.04).to_array();
                if !k.stahl {
                    s.emit(w.staub, o, n.to_array(), 5)?;
                }
                s.emit(w.splitter, o, n.to_array(), if k.stahl { 10 } else if k.leucht { 7 } else { 3 })?;
            }
        }
        // (a tank new in this place counts from one again)
        if st.kugeln.iter().all(|k| k.is_none()) {
            self.kugel = 0;
        }
        if dt <= 0.0 {
            return Ok(());
        }
        let mut rest = self.rest;
        let mut n = |k: usize, rate: f64| {
            rest[k] += rate * dt;
            let n = rest[k] as u32;
            rest[k] -= n as f64;
            n
        };
        let deck = b.module.iter().find(|m| m.teil == Teil::Motor).map_or(Vec3::new(0.0, b.dach, b.mitte.z - 0.6 * b.halb.z), |m| Vec3::new(0.0, b.dach.min(m.hi.y + 0.15), 0.5 * (m.lo.z + m.hi.z)));
        let auf_deck = l.transform_point(deck);
        // ---- the end: the jets out of the hatches, then the burning wreck, its smoke for a while
        if let Some(e) = st.ende {
            let turm = rahmen(b, st, Gruppe::Turm);
            let loch = l.transform_point(Vec3::new(0.0, b.dach, b.turm_z));
            if b.luft.is_some() && !e.wrack {
                s.emit(w.feuer, auf_deck.to_array(), hoch, n(5, 260.0))?;
                s.emit(w.rauch, auf_deck.to_array(), hoch, n(3, 55.0))?;
                s.emit(w.glut, auf_deck.to_array(), hoch, n(4, 30.0))?;
                lichter.push(Light::point(auf_deck.to_array(), [1.0, 0.55, 0.22], 120.0, Some(26.0)));
            } else if e.ende == Ende::Ausgebrannt && !e.wrack {
                let kraft = if e.knall { 420.0 } else { 170.0 };
                let d = turm.rot.rotate(Vec3::Y).to_array();
                for x in [b.kuppel[0], -b.kuppel[0]] {
                    s.emit(w.strahl, turm.transform_point(Vec3::new(x, b.kuppel_y, b.kuppel[1])).to_array(), d, n(4, 0.5 * kraft))?;
                }
                s.emit(w.feuer, auf_deck.to_array(), hoch, n(5, 170.0))?;
                let k = (0.75 + 0.25 * sin(uhr * 47.0)) as f32;
                lichter.push(Light::point((loch + Vec3::new(0.0, 2.2, 0.0)).to_array(), [1.0, 0.55, 0.22], 130.0 * k, Some(26.0)));
            } else if e.ende == Ende::Ausgebrannt {
                // (it burns out within a minute and a half, its smoke stands longer)
                let f = clamp(1.0 - (e.seit - 12.0) / 80.0, 0.0, 1.0);
                let r = clamp(1.0 - (e.seit - 60.0) / 170.0, 0.0, 1.0);
                let mitte = if st.turm_ab.is_some() { loch - Vec3::new(0.0, 0.3, 0.0) } else { turm.transform_point(Vec3::new(b.kuppel[0], b.kuppel_y - 0.2, b.kuppel[1])) };
                s.emit(w.feuer, mitte.to_array(), hoch, n(4, 190.0 * f))?;
                s.emit(w.feuer, auf_deck.to_array(), hoch, n(5, 160.0 * f))?;
                s.emit(w.rauch, (mitte + Vec3::new(0.0, 0.6, 0.0)).to_array(), hoch, n(2, 11.0 * r))?;
                s.emit(w.rauch, (auf_deck + Vec3::new(0.0, 0.5, 0.0)).to_array(), hoch, n(3, 7.0 * r))?;
                if f > 0.02 {
                    let k = (0.72 + 0.16 * sin(uhr * 11.0 + l.pos.x) + 0.12 * sin(uhr * 23.0)) * f;
                    lichter.push(Light::point((mitte + Vec3::new(0.0, 1.1, 0.0)).to_array(), [1.0, 0.50, 0.18], (70.0 * k) as f32, Some(20.0)));
                }
            } else {
                let r = clamp(1.0 - (e.seit - 20.0) / 70.0, 0.0, 1.0);
                s.emit(w.rauch, turm.transform_point(Vec3::new(b.kuppel[0], b.kuppel_y, b.kuppel[1])).to_array(), hoch, n(2, 4.0 * r))?;
                s.emit(w.dampf, auf_deck.to_array(), hoch, n(3, 12.0 * r))?;
            }
            self.rest = rest;
            (self.abblasen, self.loecher) = (None, Vec::new());
            return Ok(());
        }
        // ---- a fire on the deck, a hurt motor
        if st.brennt && st.jet.as_ref().is_some_and(|j| !j.boden) {
            // (in the air it trails behind it: bild_jet)
        } else if st.brennt {
            s.emit(w.feuer, auf_deck.to_array(), hoch, n(5, 190.0))?;
            s.emit(w.rauch, (auf_deck + Vec3::new(0.0, 0.5, 0.0)).to_array(), hoch, n(3, 10.0))?;
            let k = (0.75 + 0.15 * sin(uhr * 13.0) + 0.10 * sin(uhr * 29.0)) as f32;
            lichter.push(Light::point((auf_deck + Vec3::new(0.0, 1.0, 0.0)).to_array(), [1.0, 0.50, 0.18], 55.0 * k, Some(18.0)));
        } else if st.motor < 0.65 {
            let schwarz = st.motor <= 0.0;
            s.emit(if schwarz { w.rauch } else { w.dampf }, auf_deck.to_array(), hoch, n(3, if schwarz { 5.0 } else { 22.0 * (1.0 - st.motor) }))?;
        }
        // ---- the ammunition burns away through the roof
        if let Some((t, p)) = self.abblasen.as_mut() {
            let o = rahmen(b, st, Gruppe::Turm).transform_point(*p);
            let k = clamp(1.0 - *t / 4.2, 0.0, 1.0);
            s.emit(w.strahl, o.to_array(), hoch, n(4, 430.0 * k))?;
            s.emit(w.rauch, (o + Vec3::new(0.0, 2.5, 0.0)).to_array(), hoch, n(2, 10.0 * k))?;
            lichter.push(Light::point((o + Vec3::new(0.0, 2.0, 0.0)).to_array(), [1.0, 0.58, 0.25], (220.0 * k) as f32, Some(32.0)));
            *t += dt;
            if *t > 4.2 {
                self.abblasen = None;
            }
        }
        // ---- smoke out of the fresh holes
        for (t, gr, p, d) in self.loecher.iter_mut() {
            let f = rahmen(b, st, *gr);
            *t -= dt;
            if !optik && (*t * 9.0) as i64 != ((*t + dt) * 9.0) as i64 {
                s.emit(w.dampf, f.transform_point(*p).to_array(), (f.rot.rotate(*d) + Vec3::new(0.0, 0.7, 0.0)).to_array(), 1)?;
            }
        }
        self.loecher.retain(|x| x.0 > 0.0);
        // (a jet's: bild_jet.rs)
        if st.jet.is_some() {
            self.rest = rest;
            return Ok(());
        }
        // ---- a helicopter: the air under its rotor drives the dust off in a ring; its hot exhaust
        if let Some(f) = &b.luft {
            let k = clamp(1.0 - st.ueber / 16.0, 0.0, 1.0) * clamp((st.rotor[1] - 0.55) / 0.4, 0.0, 1.0) * if st.luft { 1.0 } else { 0.35 };
            let unten = l.pos.y - st.ueber + 0.2;
            for i in 0..n(1, 95.0 * k) {
                let (si, co) = physics::math::sincos(uhr * 61.0 + i as f64 * 2.4);
                let r = (0.55 + 0.45 * sin(uhr * 17.0 + i as f64).abs()) * f.rotor_r;
                s.emit(w.wirbel, [l.pos.x + co * r, unten, l.pos.z + si * r], [co, 0.12, si], 1)?;
            }
            if st.laeuft {
                let z = n(0, 14.0);
                let hinten = l.rot.rotate(Vec3::new(0.0, 0.25, -1.0)).to_array();
                for p in &f.triebwerk {
                    s.emit(w.auspuff, l.transform_point(*p).to_array(), hinten, z)?;
                }
            }
            self.rest = rest;
            return Ok(());
        }
        // ---- the exhaust and the dust behind the tracks
        if st.laeuft {
            let (a, c) = (n(0, 9.0 + 24.0 * st.gas), n(1, 11.0 * (st.tempo[0].abs().max(st.tempo[1].abs()) - 0.6).clamp(0.0, 8.0)));
            let hinten = l.rot.rotate(Vec3::new(0.0, 0.75, -1.0)).to_array();
            let [x, y, z] = auspuff(b);
            for x in [-x, x] {
                s.emit(w.auspuff, l.transform_point(Vec3::new(x, y, z)).to_array(), hinten, a)?;
            }
            let ende = b.achsen[0] + 0.5;
            for k in 0..2 {
                if st.tempo[k].abs() > 0.6 {
                    let hier = b.spur_je[b.n() - 1];
                    let (x, z) = (if k == 0 { hier } else { -hier }, if st.tempo[k] > 0.0 { -ende } else { ende });
                    let d = l.rot.rotate(Vec3::new(0.0, 0.8, if st.tempo[k] > 0.0 { -1.0 } else { 1.0 }));
                    s.emit(w.ketten, l.transform_point(Vec3::new(x, 0.34, z)).to_array(), d.to_array(), c)?;
                }
            }
        }
        self.rest = rest;
        Ok(())
    }
}

impl Teile {
    /// where the player sits in a vehicle one can look into (not while one looks out of it), how far its wheel is turned (-1 .. 1)
    pub fn sitz(&self, g: &Gefechtsbild) -> Option<(Iso, f64)> {
        let st = g.meiner().filter(|st| st.platz == panzer::Platz::Kommandant && st.ende.is_none())?;
        let b = &self.bau[st.art];
        let &(o, gier) = b.insassen.first()?;
        Some((st.lage.mul(&Iso::new(o, Quat::from_axis_angle(Vec3::Y, gier))), if b.einschlag > 0.0 && b.luft.is_none() { st.lenk / b.einschlag } else { 0.0 }))
    }

    /// where the others sit: in the vehicles near by whose motor runs, the player's own place left out
    pub fn sitze(&self, g: &Gefechtsbild, auge: Vec3) -> Vec<Iso> {
        let mut v: Vec<(f64, Iso)> = Vec::new();
        for (i, st) in g.panzer.iter().enumerate() {
            let weit = (st.lage.pos - auge).length();
            if weit > 80.0 || st.ende.is_some() || !st.laeuft && g.mein != Some(i) || st.jet.is_some_and(|j| j.leer) {
                continue;
            }
            for (k, &(o, gier)) in self.bau[st.art].insassen.iter().enumerate() {
                if g.mein == Some(i) && (k == 0 || st.platz != panzer::Platz::Kommandant) {
                    continue;
                }
                v.push((weit, st.lage.mul(&Iso::new(o, Quat::from_axis_angle(Vec3::Y, gier)))));
            }
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    }

    /// where the figure stands in the hatch of the player's tank
    pub fn in_der_luke(&self, g: &Gefechtsbild) -> Option<(Vec3, f64)> {
        g.meiner().and_then(|st| kommandant(&self.bau[st.art], st))
    }
}

/// where the figure stands in the hatch (its feet, its yaw); None while the lid is shut
fn kommandant(b: &Bauart, st: &Stand) -> Option<(Vec3, f64)> {
    if st.luke < 0.35 || st.ende.is_some() || b.luft.is_some() {
        return None;
    }
    let t = turm_iso(b, &st.lage, if b.luke_fest { 0.0 } else { st.turm });
    // (it comes up once the lid is out of the way; the rim at its waist)
    let u = (st.luke - 0.35) / 0.65;
    let p = t.transform_point(Vec3::new(b.kuppel[0], b.kuppel_y - 1.14 - 0.75 * (1.0 - u), b.kuppel[1] + 0.02));
    let r = t.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    Some((p, physics::math::atan2(-r.x, -r.z)))
}
