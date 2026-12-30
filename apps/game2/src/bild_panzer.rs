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
// Smoke, dust and fire are render3d's ready-made effects (engine wave 1; bild_rauch.rs), by the scene's clock, which only goes on while there
// is a tank.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::anhaenger::Mann;
use game2_core::bauart::{Antrieb, Art, Bauart, Gruppe, Teil};
use game2_core::fallschirm::{Abwurf, Wer};
use game2_core::flug::{heckrotor_iso, rotor_iso};
use game2_core::gefecht::{Vorfall, Was};
use game2_core::munster::Gelaende;
use game2_core::nebel::{self, Nebelwolke, Wirbel};
use game2_core::panzer::{self, an_iso, bug_iso, gelenk_iso, kettenweg, rohr_iso, turm_iso, Ende, Stand};
use game2_core::spiel::{Modus, Spiel, DT};
use game2_core::waffen::Flug;
use physics::math::{clamp, sin, sqrt};
use physics::{Iso, Quat, Vec3};
use render3d::effects::{Dose, Effect, Effects, Source};
use render3d::{Emitter, EmitterId, Instance, InstanceId, Material, MaterialId, MeshData, MeshId, ParticleShape, Puff, Renderer, Scene, Sheet, Transform};

use crate::bild_rauch::{boden_staub, Rauch};
use crate::fuhrpark::{transform, Lader, MipStrom, Modell, Vorrat};
use crate::mannschaft::{Aufgabe, Insasse};
use crate::welt::Welt;

/// the groups by the beginning of their parts' names (the longer names first)
const GRUPPEN: [&str; 21] = ["rumpf", "rotor 1", "rotor 2", "heckrotor", "rakete", "wrack wanne", "wrack turm", "wanne", "bugmg", "turm", "rohr", "laufrad a", "laufrad b", "lauf", "luke", "antenne", "treibrad", "leitrad", "stuetzrolle", "kette", "schwinge"];

/// a kind's own: its joints besides ("gelenk NAME")
pub(crate) fn gruppierung(b: &Bauart) -> crate::fuhrpark::Gruppierung {
    if b.art.wagen().is_some() {
        // (a civil one: its near stage in one piece, as the small picture shows it; the land draws it itself, bild_land/autos)
        return Arc::new(|name: &str| name.starts_with("s0 ").then(|| String::from("wanne")));
    }
    let mut namen: Vec<String> = b.gelenke.iter().map(|g| alloc::format!("gelenk {}", g.name)).collect();
    // (the longer names first: "bein links" before "bein")
    namen.sort_by_key(|n| core::cmp::Reverse(n.len()));
    namen.extend(crate::bild_jet::gruppen(b));
    namen.extend(GRUPPEN.iter().map(|g| String::from(*g)));
    Arc::new(move |name: &str| namen.iter().find(|g| name.starts_with(g.as_str()) && name[g.len()..].starts_with(' ')).cloned())
}

/// game2 --modell-fertig NAME,.. [--fertig-bin]: the vehicles' models made ready to be read fast (tools/munster.py)
pub fn fertig_machen(namen: &str) -> Result<(), String> {
    let dir = crate::welt::munster().ok_or("kein gebackener Übungsplatz (python apps/game2/tools/munster.py)")?;
    let bau = Bauart::alle()?;
    for n in namen.split(',') {
        // (a weapon of the player's made of a model of 50,000 triangles)
        if let Some(w) = n.strip_prefix("munster_waffe_") {
            let w = game2_core::handwaffen::Handwaffe::alle()?.into_iter().find(|x| x.datei == w).ok_or_else(|| alloc::format!("{n}: keine Waffe"))?;
            let bytes = crate::fuhrpark::fertig_schreiben(&alloc::format!("{dir}/{n}"), &crate::bild_handwaffe::gruppierung(&w))?;
            crate::out(&alloc::format!("{n}: {:.1} MB\n", bytes as f64 / 1e6));
            continue;
        }
        if n.starts_with("munster_") {
            let bytes = crate::bild_munster::fern_schreiben(&alloc::format!("{dir}/{n}"), n)?;
            crate::out(&alloc::format!("{n}: {:.1} MB Fernbild\n", bytes as f64 / 1e6));
            continue;
        }
        let stamm = n.trim_end_matches("_wrack1").trim_end_matches("_wrack2");
        let b = bau.iter().find(|b| b.art.datei() == stamm).ok_or_else(|| alloc::format!("{n}: kein Fahrzeug aus arten.rs"))?;
        // ((L2) --fertig-bin: as before L2, a fertig.bin; else a fertig.cell)
        let ordner = alloc::format!("{dir}/{n}");
        let bytes = if crate::flag("--fertig-bin") { crate::fuhrpark::fertig_bin_schreiben(&ordner, &gruppierung(b))? } else { crate::fuhrpark::fertig_schreiben(&ordner, &gruppierung(b))? };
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
    /// (military wave 2) its streak is seen (of the player's bullets only the tracers)
    pub leucht: bool,
}

/// what a picture needs of the tanks
#[derive(Clone, Debug, Default)]
pub struct Gefechtsbild {
    pub panzer: Vec<Stand>,
    pub geschosse: Vec<Flieger>,
    pub vorfaelle: Vec<Vorfall>,
    /// the clouds of smoke, what stirs the smoke, the clock of the fight (s; nebel.rs)
    pub nebel: Vec<Nebelwolke>,
    pub wirbel: Vec<Wirbel>,
    pub uhr: f64,
    /// the bridges that lie, piece by piece: which kind's, which joint's group, where; a rope: its two ends
    pub bruecken: Vec<(usize, usize, Iso)>,
    pub seil: Option<(Vec3, Vec3)>,
    /// the crews beside the guns: whose, which of them (0 the one the player is)
    pub leute: Vec<(usize, usize, Mann)>,
    /// the tank the player sits in
    pub mein: Option<usize>,
    /// (the Pegasus) the desk he sits at
    pub pult: Option<usize>,
    /// the jets' flares; a jet's pilot under his parachute, the kind he left
    pub fackeln: Vec<game2_core::gefecht::Fackel>,
    pub schirm: Option<(game2_core::schleudersitz::Schirm, usize)>,
    /// the loads on their way down; those tied down in a plane that flies (they stand on their platforms), half their size
    pub abwuerfe: Vec<Abwurf>,
    pub verzurrt: Vec<(Wer, Vec3)>,
    /// the rockets that pull a clearing line (bild_raeumen.rs)
    pub raketen: Vec<crate::bild_raeumen::Rakete>,
    /// the cranes' blocks, ropes and slings (kran.rs)
    pub kraene: Vec<game2_core::kran::Kranbild>,
    /// the chains on low-loaders: whose, both ends in its frame; the ropes of the winches (bild_tieflader.rs)
    pub ketten: Vec<(usize, [Vec3; 2])>,
    pub windenseile: Vec<(Vec3, Vec3)>,
}

impl Gefechtsbild {
    pub fn von(s: &Spiel) -> Gefechtsbild {
        let Some(g) = &s.gefecht else { return Gefechtsbild::default() };
        Gefechtsbild {
            panzer: g.panzer.iter().map(|p| p.stand(&s.sim)).collect(),
            geschosse: g.geschosse.iter().map(|x| Flieger { nr: x.nr, ort: x.ort, v: x.v, kaliber: x.waffe.kaliber, flug: x.waffe.flug, art: g.panzer.get(x.von).map_or(0, |p| p.bau.art.nr()), last: g.panzer.get(x.von).filter(|p| p.jet().is_some()).and_then(|p| p.bau.w.waffen.iter().position(|w| w.name == x.waffe.name)), gleitet: x.waffe.gleitet, leucht: x.leucht }).collect(),
            vorfaelle: g.vorfaelle.clone(),
            nebel: g.nebel.clone(),
            wirbel: g.wirbel.liste.clone(),
            uhr: g.uhr as f64 * DT,
            bruecken: g.bruecken.iter().flat_map(|b| b.teile.iter().map(|t| (b.art, t.0, t.1))).collect(),
            seil: g.seil_enden(&s.sim),
            leute: g.panzer.iter().enumerate().flat_map(|(i, p)| p.zug.iter().flat_map(move |z| z.leute.iter().enumerate().map(move |(n, m)| (i, n, *m)))).collect(),
            mein: (s.modus == Modus::ImPanzer).then_some(g.mein),
            pult: s.panzer().filter(|_| s.modus == Modus::ImPanzer).and_then(|p| p.am_pult()),
            fackeln: g.fackeln.clone(),
            schirm: s.schirm.map(|p| (p, g.panzer.get(p.jet).map_or(0, |x| x.bau.art.nr()))),
            abwuerfe: g.schirme.abwuerfe.clone(),
            verzurrt: g.palettiert(),
            raketen: crate::bild_raeumen::Rakete::alle(s),
            kraene: g.kranbilder(&s.sim),
            ketten: g.panzer.iter().enumerate().flat_map(|(k, p)| p.tief.iter().flat_map(move |t| t.ketten.iter().map(move |x| (k, *x)))).chain(g.hubketten(&s.sim)).collect(),
            windenseile: g.windenseile(&s.sim),
        }
    }

    pub fn zwischen(a: &Gefechtsbild, b: &Gefechtsbild, k: f64) -> Gefechtsbild {
        Gefechtsbild {
            panzer: b.panzer.iter().enumerate().map(|(i, y)| a.panzer.get(i).filter(|x| x.art == y.art).map_or(*y, |x| Stand::zwischen(x, y, k))).collect(),
            geschosse: b.geschosse.iter().map(|g| Flieger { ort: g.ort - g.v * (DT * (1.0 - k)), ..*g }).collect(),
            vorfaelle: b.vorfaelle.clone(),
            nebel: b.nebel.clone(),
            wirbel: b.wirbel.iter().map(|y| a.wirbel.iter().find(|x| x.nr == y.nr).map_or(*y, |x| Wirbel::zwischen(x, y, k))).collect(),
            uhr: b.uhr - clamp(b.uhr - a.uhr, 0.0, DT) * (1.0 - k),
            bruecken: b.bruecken.clone(),
            seil: match (a.seil, b.seil) {
                (Some(x), Some(y)) => Some((x.0.lerp(y.0, k), x.1.lerp(y.1, k))),
                (_, y) => y,
            },
            leute: b.leute.iter().enumerate().map(|(i, y)| {
                let x = a.leute.get(i).filter(|x| (x.0, x.1) == (y.0, y.1) && (x.2.ort - y.2.ort).length() < 1.0).unwrap_or(y).2;
                let m = |u: f64, v: f64| u + (v - u) * k;
                (y.0, y.1, Mann { ort: x.ort.lerp(y.2.ort, k), gier: x.gier + game::camera::wrap_angle(y.2.gier - x.gier) * k, tempo: m(x.tempo, y.2.tempo), weg: m(x.weg, y.2.weg), fort: y.2.fort })
            }).collect(),
            mein: b.mein,
            pult: b.pult,
            fackeln: b.fackeln.iter().map(|f| game2_core::gefecht::Fackel { ort: f.ort - f.v * (DT * (1.0 - k)), ..*f }).collect(),
            schirm: b.schirm.map(|(y, art)| {
                let zurueck = |p: Vec3, q: Vec3| if (p - q).length() < 8.0 { q.lerp(p, k) } else { p };
                let x = a.schirm.map_or(y, |x| x.0);
                let mut z = y;
                (z.ort, z.sitz, z.haube) = (zurueck(y.ort, x.ort), zurueck(y.sitz, x.sitz), zurueck(y.haube, x.haube));
                z.seit = x.seit + (y.seit - x.seit) * k;
                (z, art)
            }),
            abwuerfe: b.abwuerfe.iter().map(|y| a.abwuerfe.iter().find(|x| x.nr == y.nr).map_or_else(|| y.clone(), |x| Abwurf::zwischen(x, y, k))).collect(),
            verzurrt: b.verzurrt.clone(),
            raketen: crate::bild_raeumen::Rakete::zwischen(&a.raketen, &b.raketen, k),
            kraene: b.kraene.iter().map(|y| a.kraene.iter().find(|x| x.wer == y.wer).map_or_else(|| y.clone(), |x| game2_core::kran::Kranbild::zwischen(x, y, k))).collect(),
            ketten: b.ketten.clone(),
            windenseile: if a.windenseile.len() == b.windenseile.len() { a.windenseile.iter().zip(&b.windenseile).map(|(x, y)| (x.0.lerp(y.0, k), x.1.lerp(y.1, k))).collect() } else { b.windenseile.clone() },
        }
    }

    /// the player's
    pub fn meiner(&self) -> Option<&Stand> {
        self.mein.and_then(|i| self.panzer.get(i))
    }
}

/// room for the particles that live at once: the oldest go when it is full.  A large battle makes 2000 to 3000 a second, in its thickest moments
/// 6600 (counted 2026-12-22), a wreck's column lives up to 19 s, a smoke screen's cloud 12: with room for less a column would end in mid air, and
/// what hides by the rules (nebel.rs) would be gone from the picture.  384 bytes each on the GPU; a smaller class makes and holds its share
const TEILCHEN: f32 = 98_304.0;

/// the instances of one copy of a group (one per material)
type Stueck = Vec<InstanceId>;

/// what flies and shines by itself: tracers by how long they fly (LEUCHTSPUR), a shell, an automatic cannon's
struct Streifen {
    spuren: [EmitterId; 5],
    granate: EmitterId,
    kleine: EmitterId,
}

/// the effects of the training area
const EFFEKTE: [Effect; 24] = [Effect::Fire, Effect::Smoke, Effect::Steam, Effect::Dust, Effect::Exhaust, Effect::Wall, Effect::Trail, Effect::Jet, Effect::Wash, Effect::Flare,
                               Effect::Explosion, Effect::Muzzle, Effect::Shot, Effect::Earth, Effect::Steel, Effect::Blow, Effect::Chip, Effect::Pyre, Effect::Pall, Effect::Fume, Effect::Wake,
                               Effect::Splash, Effect::Churn, Effect::Mist];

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
    /// (schwimmen.rs) the panes, where the middle of each is in its group
    glas: Vec<(MeshId, Vec3)>,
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
    /// (schwimmen.rs) the panes of the hull and of its joints (which one), their middles: under water they are not drawn
    glas: Vec<(InstanceId, Option<usize>, Vec3)>,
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
    /// (LEISTUNG_PLAN D1) how it stood when its pieces were last placed, whether through its sight: as long as it stands so they stay where they
    /// are.  None: something else has moved one of them
    gesetzt: Option<(Stand, bool)>,
    /// the shot it last saw, the last bullet
    schuss: u32,
    kugel: u32,
    quellen: Quellen,
    /// the ammunition burns away: the seconds since, where in the turret's frame
    abblasen: Option<(f64, Vec3)>,
    kurz: Vec<Kurz>,
}

/// what keeps coming out of a tank: the two pipes' exhaust, the dust of the two tracks, fires and smoke in two places, jets out of two hatches
/// (or of the ammunition), the dust under a rotor
#[derive(Clone, Copy)]
struct Quellen {
    auspuff: [Source; 2],
    staub: [Source; 2],
    /// the dust that hangs on behind it, the column over its wreck (since it burns)
    fahne: [Source; 2],
    saeule: Option<Source>,
    feuer: [Source; 2],
    rauch: [Source; 2],
    strahl: [Source; 2],
    wirbel: [Source; 6],
    /// (water) what the tracks throw up out of it, what a rotor drives off it
    gischt: [Source; 2],
    /// (schwimmen.rs) behind the screws or jets, out of the bilge pumps' pipes
    heck: [Source; 2],
    lenz: [Source; 2],
    spruehen: [Source; 6],
}

impl Quellen {
    const NEU: Quellen = Quellen {
        auspuff: [Source::new(Effect::Exhaust); 2],
        staub: [Source::new(Effect::Dust); 2],
        fahne: [Source::new(Effect::Wake); 2],
        saeule: None,
        feuer: [Source::new(Effect::Fire); 2],
        rauch: [Source::new(Effect::Smoke); 2],
        strahl: [Source::new(Effect::Flare); 2],
        wirbel: [Source::new(Effect::Wash); 6],
        gischt: [Source::new(Effect::Churn); 2],
        heck: [Source::new(Effect::Churn); 2],
        lenz: [Source::new(Effect::Churn); 2],
        spruehen: [Source::new(Effect::Mist); 6],
    };
}

/// what comes out of a tank for a while: smoke out of a hole, steam where a fire was put out
struct Kurz {
    quelle: Source,
    /// the seconds left
    noch: f64,
    /// where and which way, in its group's frame
    gruppe: Gruppe,
    ort: Vec3,
    weg: Vec3,
    gross: f64,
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
    pub rauch: Rauch,
    streifen: Streifen,
    gelaende: Arc<Gelaende>,
    /// the last thing that happened it has seen
    vorfall: u32,
    /// a hole, a dent, a scratch
    flecken: [Netz; 3],
    /// the materials of what is whole, as they are, how warm each is (erwaermen)
    warm: Vec<(MaterialId, render3d::MaterialDesc, f32)>,
    marken: Vec<Marke>,
    naechste: usize,
    /// the guided missiles in the air: which kind's (and which weapon's of a jet), its instances; where each one's trail has got to, its flame
    /// and its smoke
    flieger: Vec<((usize, Option<usize>), Stueck)>,
    schweife: Vec<(u32, Vec3, [Source; 2])>,
    schnurraketen: crate::bild_raeumen::Schweife,
    /// what the jets share
    jet: crate::bild_jet::Teile,
    /// the canopies and platforms of dropped loads
    abwurf: crate::bild_fallschirm::Fallschirme,
    /// a rotor at speed: a disc one sees through
    scheibe: Netz,
    /// the clouds of the smoke launchers
    schirme: Vec<(Vec3, Source)>,
    /// the bridges that lie, the rope and its mesh (one metre along z)
    tau: Netz,
    bruecken: Vec<(usize, usize, Stueck)>,
    seile: Vec<Stueck>,
    /// (the SLT) chains, winch ropes, beacons
    geschirr: crate::bild_tieflader::Geschirr,
    /// the ambulances' blue lights
    blau: crate::bild_sanitaet::Blaulichter,
    /// (--immer-setzen) every vehicle is placed anew in every picture, though it stands: the pictures must be the same
    immer: bool,
    /// (L1; L2 R2, --mip-strom) the textures they share, streamed by their size; per kind the streamed entries of the vehicle and its two
    /// wrecks
    vorrat: Vorrat,
    mip: Vec<[Vec<usize>; 3]>,
    /// ((L2, R2) what comes nearer) the eye and each vehicle (its birth, where) in the last frame
    mip_vor: (Option<Vec3>, Vec<(u32, Vec3)>),
}

/// (L2, R2) the streamed textures look this many frames ahead (a second at 60 a second): the eye's and a vehicle's way since the last
/// frame, so far again
const VORAUS: f64 = 60.0;
/// (L2, R2) a step of the eye longer than this (m) from one frame to the next is a cut (a jump, the map's choice): nothing to foresee
const SCHNITT: f64 = 25.0;

const UNTEN: Transform = Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

fn um_x(w: f64) -> Iso {
    Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::X, w))
}

/// the streaks of what flies: they shine, behind the smoke that lies before them (`fein`; where there are no puffs, as plain streaks)
fn streifen(s: &mut Scene, fein: bool) -> gpu::Result<Streifen> {
    let mut neu = |seed: u32, leben: f32, v: f64, breit: [f32; 2], lang: f32, fall: f32, farbe: [[f32; 4]; 2]| {
        let mut e = Emitter::new(seed);
        (e.shape, e.stretch) = (ParticleShape::Streak, lang);
        (e.life, e.speed) = ([leben, leben], [v as f32, v as f32]);
        (e.size, e.gravity, e.color) = (breit, fall, farbe);
        let mut p = Puff::new(Sheet::Dust);
        (p.fade, p.wind) = ([0.0, 1.0], 0.0);
        e.puff = fein.then_some(p);
        s.add_emitter(&e)
    };
    let mut spuren = Vec::new();
    for (i, l) in LEUCHTSPUR.into_iter().enumerate() {
        spuren.push(neu(20 + i as u32, l, KUGEL_V, [0.045, 0.045], 0.011, 2.0, [[9.0, 5.6, 1.6, 1.0]; 2])?);
    }
    let spuren: [EmitterId; 5] = spuren.try_into().map_err(|_| gpu::GpuError::Invalid("bild_panzer: fünf Leuchtspuren"))?;
    // (one streak a frame where the shell is: it lives for two)
    Ok(Streifen {
        spuren,
        granate: neu(41, 0.030, 320.0, [0.16, 0.10], 0.020, 0.0, [[16.0, 7.5, 2.0, 1.0], [12.0, 5.0, 1.2, 0.6]])?,
        kleine: neu(43, 0.030, 320.0, [0.075, 0.05], 0.014, 0.0, [[15.0, 6.0, 1.4, 1.0], [10.0, 3.4, 0.6, 0.6]])?,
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

/// how warm a vehicle's material is in the thermal picture (0 as cold as the ground .. 1)
fn waerme(name: &str) -> f32 {
    let hat = |l: &[&str]| l.iter().any(|x| name.contains(x));
    if hat(&["glas", "optik", "scheibe"]) {
        0.0
    } else if hat(&["auspuff"]) {
        1.0
    } else if hat(&["gummi", "reifen", "kette"]) {
        0.72
    } else {
        0.50
    }
}

/// where the exhaust comes out: beside the middle, how high, how far back
fn auspuff(b: &Bauart) -> [f64; 3] {
    match b.art {
        Art::Tiger => [0.42, 1.86, -3.12],
        // (a car's under its tail; a tractor's and a machine's stack beside the bonnet)
        Art::Zivil(a) => {
            let h = a.mass().halb;
            if b.zivil.as_ref().is_some_and(|z| z.fahrart.gaenge.len() == 1 || a == game2_core::autos::Wagenart::Traktor) { [0.35 * h[0], 0.80 * h[1], a.mass().motor[2] * h[2]] } else { [0.55 * h[0], 0.30, -h[2] + 0.08] }
        }
        _ => [0.50, b.dach - 0.55, b.mitte.z - b.halb.z - 0.12],
    }
}

impl Teile {
    /// only for the training area: the town has none of them
    /// (L2) `sofort`: a run that draws only now and then (Szene::sofort): the streamed textures come in the frame that wishes them
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt, gelaende: &Arc<Gelaende>, fein: Option<&render3d::SmokeDetail>, sofort: bool) -> Result<Teile, String> {
        let t0 = plat::time_us();
        let e = |x: gpu::GpuError| alloc::format!("Panzer: {x}");
        // (after the army's the region's civil ones: bild_land/autos draws those, here are their exhaust and their dust)
        let bau = Bauart::mit_zivilen()?;
        let mut v = Vorrat::default();
        // ((L2, R2) --mip-strom: the vehicles' textures as large as they are seen.  Off by default: the strips did not differ, but 143 of the
        // 270 still pictures of Munster came out a few steps apart (docs/ENGINE_LEISTUNG.md "Umsetzung L2: Speicher")
        if crate::flag("--mip-strom") && !crate::flag("--ohne-mip-strom") {
            v.strom = Some(MipStrom::default());
            if let Some(m) = v.strom.as_mut() {
                m.sofort = sofort;
            }
        }
        let mut mip: Vec<[Vec<usize>; 3]> = (0..Art::MIT_ZIVILEN).map(|_| Default::default()).collect();
        // every kind that is there, its two wrecks after it
        let da: Vec<Art> = Art::ALLE.into_iter().filter(|a| crate::leicht(*a) && welt.hat_munster(a.datei())).collect();
        let mut namen: Vec<(usize, usize, String)> = Vec::new();
        for a in &da {
            for (k, n) in ["", "_wrack1", "_wrack2"].into_iter().enumerate() {
                // ((L1) --schlank: no wreck up front; a game would read it when the vehicle is destroyed)
                if k > 0 && crate::flag("--schlank") {
                    continue;
                }
                let n = alloc::format!("{}{n}", a.datei());
                if welt.hat_munster(&n) {
                    namen.push((a.nr(), k, n));
                }
            }
        }
        let mut l = Lader::neu(namen.iter().map(|n| (welt.munster_ordner(&n.2), Some(gruppierung(&bau[n.0])))).collect());
        let mut arten: Vec<Option<Artteile>> = (0..Art::MIT_ZIVILEN).map(|n| (n >= Art::ALLE.len()).then(|| Artteile { gruppen: Vec::new(), glas: Vec::new(), wrack: [None, None], flaechen: [Vec::new(), Vec::new(), Vec::new()] })).collect();
        // (game2 --speicher: what the wrecks bring of textures and meshes)
        let mut wracks = (0u64, 0u64);
        let mut warm: Vec<(MaterialId, render3d::MaterialDesc, f32)> = Vec::new();
        for (i, (art, k, name)) in namen.iter().enumerate() {
            crate::fuhrpark::platz(r, i, namen.len()).map_err(e)?;
            let Some(mut f) = l.naechstes()? else { return Err(alloc::format!("{name}: das Modell fehlt")) };
            f.spiegeln("schwinge", "schwinge vor");
            let vorher = (v.texel, crate::ledger::netze(r));
            let m = Modell::neu(r, &mut v, &f)?;
            crate::ledger::art(r, if *k > 0 { "Wracks" } else { "Fahrzeuge" });
            if *k > 0 {
                wracks.0 += v.texel - vorher.0;
                wracks.1 += crate::ledger::netze(r) - vorher.1;
            }
            let mut gruppen = Vec::new();
            for g in &m.gruppen {
                let mut n: Netz = Vec::new();
                for &(mesh, k) in &g.teile {
                    n.push((mesh, v.stoff(r, &f.doc.materials[k], [1.0; 3]).map_err(e)?));
                }
                gruppen.push((g.name.clone(), n));
            }
            if v.strom.is_some() {
                let mut e: Vec<usize> = gruppen.iter().flat_map(|g| g.1.iter()).flat_map(|&(_, m)| v.eintraege_von(m)).collect();
                e.sort_unstable();
                e.dedup();
                mip[*art][*k] = e;
            }
            if *k == 0 {
                for id in gruppen.iter().flat_map(|g| g.1.iter()).map(|x| x.1) {
                    if let Some((name, d)) = v.beschreibung(id).filter(|_| warm.iter().all(|w| w.0 != id)) {
                        warm.push((id, d, waerme(name)));
                    }
                }
                let glas = gruppen.iter().flat_map(|g| g.1.iter()).filter(|x| v.beschreibung(x.1).is_some_and(|d| d.1.blend));
                let glas = glas.filter_map(|x| r.mesh_info(x.0).map(|i| (x.0, Vec3::new(i.center[0], i.center[1], i.center[2])))).collect();
                let mut rohr = f.dreiecke("rohr");
                rohr.extend(f.dreiecke("lauf"));
                arten[*art] = Some(Artteile { gruppen, glas, wrack: [None, None], flaechen: [if f.dreiecke("wanne").is_empty() { f.dreiecke("rumpf") } else { f.dreiecke("wanne") }, f.dreiecke("turm"), rohr] });
            } else if let Some(a) = arten[*art].as_mut() {
                let mut hol = |n: &str| gruppen.iter().position(|g| g.0 == n).map(|i| gruppen.swap_remove(i).1).unwrap_or_default();
                a.wrack[k - 1] = Some([hol("wrack wanne"), hol("wrack turm")]);
            }
        }
        crate::ledger::zeile(&alloc::format!("  # davon die Wracks: {:.1} MB Texturen, {:.1} MB Netze", wracks.0 as f64 / 1e6, wracks.1 as f64 / 1e6));
        let rauch = Rauch::neu(s, (TEILCHEN * fein.map_or(0.6, |d| d.share)) as u32, fein, &EFFEKTE).map_err(e)?;
        let streifen = streifen(s, fein.is_some()).map_err(e)?;
        {
            crate::out(&alloc::format!("  die Panzer: {} Modelle, {} Dreiecke in den Gruppen, {:.1} MB Texturen, {:.1} s\n", namen.len(), v.dreiecke, v.texel as f64 / 1e6, (plat::time_us() - t0) as f64 / 1e6));
            // ((L2, R1) pictures of materials of other names whose file was up already)
            crate::ledger::zeile(&alloc::format!("  # davon geteilt: {} Texturen ({:.1} MB) nahmen eine, die schon oben war", v.geteilt.0, v.geteilt.1 as f64 / 1e6));
            // ((L3, B8) the vertices on the graphics card)
            crate::ledger::zeile(&alloc::format!("  # ihre Ecken: {} in 16 Byte, {} in 32 Byte ({} Netze)", v.ecken[0], v.ecken[1], v.ecken[2]));
        }
        Ok(Teile {
            bau,
            arten,
            eins: Vec::new(),
            plaetze: Vec::new(),
            rauch,
            streifen,
            gelaende: gelaende.clone(),
            vorfall: 0,
            flecken: flecken(r).map_err(e)?,
            warm,
            flieger: Vec::new(),
            schweife: Vec::new(),
            schnurraketen: Default::default(),
            scheibe: scheibe(r).map_err(e)?,
            schirme: Vec::new(),
            jet: crate::bild_jet::Teile::neu(r, s).map_err(e)?,
            abwurf: crate::bild_fallschirm::Fallschirme::neu(r).map_err(e)?,
            tau: tau(r).map_err(e)?,
            bruecken: Vec::new(),
            seile: Vec::new(),
            geschirr: crate::bild_tieflader::Geschirr::neu(r).map_err(e)?,
            blau: crate::bild_sanitaet::Blaulichter::neu(r).map_err(e)?,
            immer: crate::flag("--immer-setzen"),
            marken: Vec::new(),
            naechste: 0,
            vorrat: v,
            mip,
            mip_vor: (None, Vec::new()),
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
        // (the instances of a group stand in the order of its meshes)
        let mut glas = Vec::new();
        for (name, an, inst) in core::iter::once((String::from("wanne"), None, &wanne)).chain(b.gelenke.iter().zip(&gelenke).enumerate().map(|(k, (g, i))| (alloc::format!("gelenk {}", g.name), Some(k), i))) {
            for (x, &id) in a.gruppe(&name).iter().zip(inst) {
                glas.extend(a.glas.iter().find(|m| m.0 == x.0).map(|m| (id, an, m.1)));
            }
        }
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
            glas,
            rotoren,
            scheiben,
            heck,
            raketen,
            wrack,
            fort: true,
            wrack_fort: [true; 2],
            gesetzt: None,
            schuss: 0,
            kugel: 0,
            quellen: Quellen::NEU,
            abblasen: None,
            kurz: Vec::new(),
        }))
    }

    /// `takt`: the game's time in ticks; `innen`: the picture is seen from the player's seat; `auge`: from where
    /// (L1; L2 R2) the textures as large as the vehicles where they are now and in a second need them: `fy` the view's pixels per unit of
    /// tan(angle) (half its height over the tangent of half its field)
    pub fn mip_strom(&mut self, r: &mut Renderer, g: &Gefechtsbild, auge: Vec3, fy: f64) -> gpu::Result<()> {
        let Some(st) = self.vorrat.strom.as_mut() else { return Ok(()) };
        // ((L2, R2) what comes nearer: the eye's way since the last frame, VORAUS frames on; none across a cut)
        let schritt = self.mip_vor.0.map_or(Vec3::ZERO, |a| auge - a);
        let v_auge = if schritt.length() > SCHNITT { Vec3::ZERO } else { schritt * VORAUS };
        let mip = &self.mip;
        let wunsch = |st: &mut MipStrom, art: usize, wo: Vec3, bald: Vec3, halb: f64| {
            // (the nearest point of its sphere, now or in a second: what is seen largest)
            let d = ((wo - auge).length().min((bald - auge - v_auge).length()) - halb).max(0.25);
            let pro_meter = fy / d;
            // ((L2) the wrecks' too: one appears at once where its vehicle is hit)
            for k in 0..3 {
                for &e in &mip[art][k] {
                    let dichte = st.eintraege[e].dichte as f64;
                    // (no UV known: the full size near by)
                    let n = if dichte > 0.0 { pro_meter / dichte } else if d < 30.0 { 4096.0 } else { 0.0 };
                    st.wunsch(e, n);
                }
            }
        };
        let mut lagen = Vec::with_capacity(g.panzer.len());
        for (i, p) in g.panzer.iter().enumerate() {
            let Some(b) = self.bau.get(p.art) else { continue };
            let weg = self.mip_vor.1.get(i).filter(|x| x.0 == p.geburt).map_or(Vec3::ZERO, |x| p.lage.pos - x.1);
            let weg = if weg.length() > SCHNITT { Vec3::ZERO } else { weg };
            wunsch(st, p.art, p.lage.pos, p.lage.pos + weg * VORAUS, b.halb.length());
            lagen.push((p.geburt, p.lage.pos));
        }
        // (what lies or flies apart from its vehicle: a bridge, a missile)
        for &(art, _, iso) in &g.bruecken {
            if let Some(b) = self.bau.get(art) {
                wunsch(st, art, iso.pos, iso.pos, b.halb.length());
            }
        }
        for f in g.geschosse.iter().filter(|f| f.art < self.mip.len()) {
            wunsch(st, f.art, f.ort, f.ort + f.v * (VORAUS / 60.0), 1.0);
        }
        self.mip_vor = (Some(auge), lagen);
        self.vorrat.stroemen(r)
    }

    /// (L1) what the streamed textures hold: (bytes now, bytes at full size, how many, how many smaller than full, put up larger, smaller,
    /// bytes put up, frames that left one for the next)
    pub fn mip_stand(&self) -> Option<[u64; 8]> {
        self.vorrat.strom.as_ref().map(|st| [st.bytes(), st.voll_bytes(), st.eintraege.len() as u64, st.kleiner_als_voll() as u64, st.groesser, st.kleiner, st.hoch_bytes, st.vertagt])
    }

    pub fn setzen(&mut self, s: &mut Scene, g: &Gefechtsbild, takt: f64, innen: bool, auge: Vec3) -> gpu::Result<()> {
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
                    e.kurz.clear();
                    e.quellen = Quellen::NEU;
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
            let b = self.bau[st.art].clone();
            // (through the sight the barrel beside it would stand as a dark wedge in the picture: it is left out there; over iron sights it
            // carries the front one)
            let optik = innen && g.mein == Some(i) && st.platz == panzer::Platz::Richtschuetze && b.zielart() != game2_core::sicht::Zielart::Kimme && b.kran.is_none();
            if self.immer {
                self.eins[i].gesetzt = None;
            }
            self.eins[i].setzen(s, &b, st, optik, &mut self.plaetze, takt, &self.gelaende)?;
        }
        crate::stoppuhr::runde("f.setzen");
        // (schwimmen.rs) no water in the cabin one sees into: one's own, else the nearest one's
        if s.has_water() {
            let weit = |i: usize| if innen && g.mein == Some(i) { -1.0 } else { (g.panzer[i].lage.pos - auge).length() };
            let nah = (0..g.panzer.len()).filter(|&i| self.bau[g.panzer[i].art].wasser.innen.is_some()).map(|i| (weit(i), i)).filter(|x| x.0 < 60.0).min_by(|a, b| a.0.total_cmp(&b.0));
            let kasten = nah.and_then(|(_, i)| crate::bild_wasser::innen(&self.gelaende, &self.bau[g.panzer[i].art], &g.panzer[i].lage));
            s.set_water_dry(kasten.as_ref())?;
        }
        // (a clearing line's rocket in the air: its joint's model, there)
        for r in &g.raketen {
            if let Some(e) = self.eins.get_mut(r.von).filter(|e| !e.fort) {
                e.gesetzt = None;
                if let Some(t) = e.gelenke.get(r.gelenk) {
                    leg(s, t, &r.lage)?;
                }
            }
        }
        // (a crane's block where it swings)
        for k in &g.kraene {
            let n = g.panzer.get(k.wer).and_then(|st| self.bau[st.art].kran.as_ref()).map(|b| b.haken);
            if let Some((e, n)) = self.eins.get_mut(k.wer).filter(|e| !e.fort).zip(n) {
                e.gesetzt = None;
                if let Some(t) = e.gelenke.get(n) {
                    leg(s, t, &k.haken)?;
                }
            }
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
        let mut taue: Vec<(Vec3, Vec3, f64)> = g.seil.into_iter().map(|(a, b)| (a, b, 1.0)).chain(g.kraene.iter().flat_map(|k| k.seile.iter().copied())).collect();
        for st in g.panzer.iter().filter(|p| !p.ende.is_some_and(|e| e.wrack) && self.bau[p.art].kran.is_none()) {
            let b = &self.bau[st.art];
            for (k, x) in b.gelenke.iter().enumerate().filter(|(_, x)| !x.hubseil.is_empty()) {
                let i = gelenk_iso(b, &st.lage, st.turm, st.rohr, &st.gelenke, k);
                let w = st.gelenke[k];
                taue.extend(x.hubseil.iter().filter(|_| w > 0.05).map(|q| {
                    let unten = Vec3::new(q[0], 0.0, q[1]);
                    (i.transform_point(unten - x.achse * w), i.transform_point(unten), 1.0)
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
            let t = taue.get(n).map_or(UNTEN, |&(a, b, dick)| {
                let w = b - a;
                transform(&Iso::new((a + b) * 0.5, Quat::from_rotation_arc(Vec3::new(0.0, 0.0, 1.0), w.normalize_or_zero())), [dick as f32, dick as f32, w.length() as f32])
            });
            for &id in stueck {
                s.set_transform(id, &t)?;
            }
        }
        crate::stoppuhr::runde("f.seile");
        self.geschirr.setzen(s, g, &self.bau, auge)?;
        crate::stoppuhr::runde("f.geschirr");
        self.blau.setzen(s, g, &self.bau, takt, auge)?;
        for st in g.panzer.iter().filter(|st| st.leuchtet) {
            self.rauch.eigene.extend(crate::bild_tieflader::lichter(&self.bau[st.art], st, auge));
            self.rauch.eigene.extend(crate::bild_sanitaet::lichter(&self.bau[st.art], st, takt, auge));
        }
        crate::stoppuhr::runde("f.blau");
        self.marken_setzen(s, g)?;
        crate::stoppuhr::runde("f.marken");
        self.wolken_setzen(s, g, takt, innen, auge)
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

    fn wolken_setzen(&mut self, s: &mut Scene, g: &Gefechtsbild, takt: f64, innen: bool, auge: Vec3) -> gpu::Result<()> {
        if self.rauch.erstes() {
            self.vorfall = g.vorfaelle.last().map_or(0, |v| v.nr);
        }
        let (lang, dt) = self.rauch.weiter(s, takt);
        self.rauch.wetter(s, g.uhr, &g.wirbel)?;
        let gel = self.gelaende.clone();
        // ---- what happened
        for v in g.vorfaelle.iter().filter(|v| v.nr > self.vorfall).copied().collect::<Vec<_>>() {
            self.vorfall = v.nr;
            self.passiert(s, &gel, &v, auge)?;
            let Some((i, st)) = v.panzer.map(|p| p as usize).and_then(|i| g.panzer.get(i).map(|st| (i, *st))) else { continue };
            if v.was == Was::Geloescht {
                let b = &self.bau[st.art];
                let ort = Vec3::new(0.0, b.dach, b.mitte.z - 0.5 * b.halb.z);
                self.eins[i].kurz.push(Kurz { quelle: Source::new(Effect::Steam), noch: 2.5, gruppe: Gruppe::Wanne, ort, weg: Vec3::Y, gross: 2.2 });
            }
            if let Some(gr) = v.gruppe.filter(|_| !st.ende.is_some_and(|e| e.wrack)) {
                let art = match v.was {
                    Was::Durchschlag => 0,
                    Was::Gestoppt => 1,
                    _ => 2,
                };
                self.markieren(s, &st, i, &v, gr, art)?;
                if art == 0 {
                    let f = rahmen(&self.bau[st.art], &st, gr);
                    let (ort, weg) = (f.inverse_transform_point(v.ort), f.rot.inverse_rotate(v.normal));
                    self.eins[i].kurz.push(Kurz { quelle: Source::new(Effect::Exhaust), noch: 3.4, gruppe: gr, ort, weg, gross: 1.3 });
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
                if f.leucht {
                    s.emit(if f.kaliber < 60.0 { self.streifen.kleine } else { self.streifen.granate }, (f.ort - r * 4.0).to_array(), r.to_array(), 1)?;
                }
                continue;
            }
            // (a bomb falls without a motor)
            if f.gleitet {
                continue;
            }
            // (its smoke all along the way it made since the last picture)
            let k = match self.schweife.iter().position(|x| x.0 == f.nr) {
                Some(k) => k,
                None => {
                    self.schweife.push((f.nr, f.ort - f.v * DT, [Source::new(Effect::Jet), Source::new(Effect::Trail)]));
                    self.schweife.len() - 1
                }
            };
            let (_, von, q) = &mut self.schweife[k];
            let gross = clamp(f.kaliber / 150.0, 0.4, 1.1);
            // (a jet's are longer than what a vehicle fires)
            let heck = if f.last.is_some() { 1.6 } else { 0.5 };
            let mut flamme = Dose::towards((f.ort - r * heck).to_array(), (-r).to_array()).sized(gross);
            flamme.carried = f.v.to_array();
            self.rauch.fx.run(s, &mut q[0], &flamme, dt)?;
            if (f.ort - *von).length() > 1.0 {
                self.rauch.fx.run(s, &mut q[1], &Dose::new((f.ort - r * (heck + 0.3)).to_array()).along((*von - r * (heck + 0.3)).to_array()).sized(gross), dt)?;
                *von = f.ort;
            }
        }
        self.schweife.retain(|x| g.geschosse.iter().any(|f| f.nr == x.0));
        self.schnurraketen.setzen(s, &mut self.rauch, &g.raketen, dt)?;
        // ---- the smoke
        self.schirme.retain(|x| g.nebel.iter().any(|n| n.ort == x.0));
        for w in &g.nebel {
            let (k, lang) = match self.schirme.iter().position(|x| x.0 == w.ort) {
                Some(k) => (k, lang.min(w.seit)),
                None => {
                    // (it bursts some metres up; one that burns already when the picture begins has its smoke too)
                    if w.seit < 0.5 {
                        self.rauch.fx.once(s, Effect::Steel, &Dose::towards((w.ort + Vec3::new(0.0, 5.0, 0.0)).to_array(), [0.0, -1.0, 0.0]).strong(0.5))?;
                    }
                    self.schirme.push((w.ort, Source::new(Effect::Wall)));
                    (self.schirme.len() - 1, w.seit)
                }
            };
            // (as much of it, where and how large as the rule has it that hides the vehicles: nebel.rs)
            let mut d = Dose::new((w.ort + Vec3::new(0.0, nebel::QUELLE, 0.0)).to_array()).over_ground(w.ort.y).sized(nebel::GROSS).strong(nebel::staerke(w.ort, w.seit - 0.5 * lang));
            d.slope = w.hang.unwrap_or_default().map(|v| v as f32);
            self.rauch.fx.run(s, &mut self.schirme[k].1, &d, lang)?;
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
        crate::stoppuhr::runde("f.wetter");
        // ---- each tank's own
        for (i, st) in g.panzer.iter().enumerate() {
            if self.eins[i].still(st) {
                continue;
            }
            let b = self.bau[st.art].clone();
            let optik = innen && g.mein == Some(i) && st.platz == panzer::Platz::Richtschuetze;
            let weit = (st.lage.pos - auge).length();
            self.eins[i].wolken(s, &mut self.rauch, &self.streifen, &gel, &b, st, Blick { dt, lang, optik, weit })?;
            if let Some(j) = self.eins[i].jet.as_mut() {
                j.wolken(s, &mut self.rauch, &b, st, dt)?;
            }
        }
        crate::stoppuhr::runde("f.wolken");
        let arten = &self.arten;
        self.jet.frei(s, &mut self.rauch, &g.fackeln, g.schirm, dt, &|k, n| arten.get(k).and_then(|a| a.as_ref()).map_or(Vec::new(), |a| a.gruppe(n).to_vec()))?;
        self.abwurf.setzen(s, &mut self.rauch, &gel, g)?;
        self.rauch.lichter(s, lang, auge.to_array())
    }

    /// something that happened is seen: its flash, its smoke, what it throws up
    fn passiert(&mut self, s: &mut Scene, gel: &Gelaende, v: &Vorfall, auge: Vec3) -> gpu::Result<()> {
        let o = (v.ort + v.normal * 0.06).to_array();
        let (n, r) = (v.normal.to_array(), v.richtung.to_array());
        let (ton, _) = boden_staub(gel, v.ort.x, v.ort.z);
        let unten = gel.hoehe(v.ort.x, v.ort.z);
        // (what happens high over the ground does not whirl up its dust)
        let nah = |d: Dose| if v.ort.y - unten < 2.5 { d.over_ground(unten).tinted(ton) } else { d };
        let mass = v.mass.clamp(0.1, 1.5);
        let fx = &mut self.rauch.fx;
        // ((military wave 2) a rifle's bullet: a puff and splinters where it meets the ground or a trunk, a few sparks on steel, as the
        // machine guns' bullets)
        if v.mass * 88.0 < game2_core::gefecht::GEWEHR {
            return match v.was {
                Was::Wasser => fx.once(s, Effect::Splash, &Dose::new(o).sized(0.16).strong(0.5)),
                Was::Einschlag => {
                    let ton = if v.ort.y - unten > 0.4 { [0.62, 0.50, 0.40] } else { ton };
                    fx.once(s, Effect::Chip, &Dose::towards(o, n).tinted(ton))
                }
                Was::Abpraller | Was::Gestoppt | Was::Durchschlag | Was::Austritt => fx.once(s, Effect::Steel, &Dose::towards(o, n).sized(0.30).strong(0.16).smoky(0.3)),
                _ => Ok(()),
            };
        }
        // (water) in it no earth goes up but water, and little of the fire is seen
        if let Some(y) = gel.spiegel(v.ort.x, v.ort.z).filter(|y| y - unten > 0.4 && v.ort.y - y < 1.5) {
            let auf = Dose::new([v.ort.x, y, v.ort.z]);
            match v.was {
                Was::Wasser | Was::Einschlag => return fx.once(s, Effect::Splash, &auf.sized(0.45 + 0.75 * mass)),
                Was::Sprengung => {
                    let gross = clamp(1.35 * sqrt(v.mass / 7.0), 0.5, 3.2);
                    // (a flash at the surface, then a column of water as high as a house)
                    fx.once(s, Effect::Explosion, &auf.sized(0.12 * gross).smoky(0.1))?;
                    return fx.once(s, Effect::Splash, &auf.sized(2.3 * gross).strong(1.8));
                }
                Was::Aufschlag => return fx.once(s, Effect::Splash, &auf.sized(2.0).strong(1.4)),
                _ => {}
            }
        }
        match v.was {
            Was::Wasser => fx.once(s, Effect::Splash, &Dose::new(o).sized(0.45 + 0.75 * mass)),
            Was::Einschlag => {
                // (less of it where it comes in close by: its dust would be as large in the picture as the house)
                let weit = (v.ort - auge).length();
                let d = nah(Dose::towards(o, n)).smoky(clamp(weit / 30.0, 0.3, 1.0));
                fx.once(s, Effect::Earth, &d.sized(0.65 + 0.85 * mass))?;
                // (its dust stands on for a while)
                fx.once(s, Effect::Pall, &d.sized(0.30 + 0.42 * mass).strong(0.6).tinted(ton.map(|v| 1.75 * v)))
            }
            Was::Sprengung => {
                // (a blast of 7 m is a tank's high explosive shell)
                let gross = clamp(0.95 * sqrt(sqrt(v.mass / 7.0)) * sqrt(v.mass / 7.0), 0.25, 2.0);
                // (in the ground the earth it digs out goes up in a sheaf as wide as its crater and hides most of the fire: munster.rs,
                // Karte::krater; (military wave 2) the player's grenade digs the smallest one, Karte::granate)
                let granate = v.zu_fuss && v.ladung < game2_core::munster::LADUNG_MIN;
                let (r, _) = game2_core::munster::krater_mass(if granate { game2_core::munster::LADUNG_MIN } else { v.ladung });
                let erde = (granate || v.ladung >= game2_core::munster::LADUNG_MIN) && v.panzer.is_none() && v.ort.y - unten < 0.6 * r && !gel.beton_da(v.ort.x, v.ort.z);
                if erde {
                    fx.once(s, Effect::Explosion, &nah(Dose::new(o)).sized(0.5 * gross).smoky(0.6))?;
                    fx.once(s, Effect::Pall, &Dose::new(o).over_ground(unten).tinted(ton.map(|v| 1.6 * v)).sized(1.1 * r))?;
                    fx.once(s, Effect::Earth, &Dose::new(o).over_ground(unten).tinted(ton).sized(1.75 * r))
                } else {
                    fx.once(s, Effect::Pall, &nah(Dose::new(o)).sized(1.05 * gross))?;
                    fx.once(s, Effect::Explosion, &nah(Dose::new(o)).sized(gross))
                }
            }
            Was::Raeumung => crate::bild_raeumen::zuendung(s, &mut self.rauch, v.ort, unten, ton, v.nr),
            Was::Abpraller => fx.once(s, Effect::Steel, &Dose::towards(o, r).sized(0.9).strong(0.7 + 0.5 * mass)),
            Was::Gestoppt => fx.once(s, Effect::Steel, &Dose::towards(o, n).strong(0.9 + 0.6 * mass)),
            Was::Durchschlag => fx.once(s, Effect::Steel, &Dose::towards(o, n).sized(1.25).strong(1.0 + 0.6 * mass)),
            Was::Austritt => fx.once(s, Effect::Steel, &Dose::towards(o, r).strong(1.2)),
            Was::KetteRiss(_) => {
                fx.once(s, Effect::Steel, &Dose::new(o))?;
                fx.once(s, Effect::Earth, &nah(Dose::new(o)).sized(0.6))
            }
            Was::KetteGanz(_) | Was::Geflickt | Was::Brand | Was::Geloescht => Ok(()),
            Was::Abblasen => fx.once(s, Effect::Explosion, &Dose::new(o).sized(0.5).smoky(0.5)),
            Was::Stichflamme => fx.once(s, Effect::Steel, &Dose::new(o).strong(1.5)),
            Was::Explosion => {
                fx.once(s, Effect::Pall, &Dose::new(o).sized(1.9).strong(1.4).over_ground(unten).tinted([0.55; 3]))?;
                fx.once(s, Effect::Explosion, &Dose::new(o).sized(1.9).over_ground(unten).tinted(ton))
            }
            Was::Verpuffung => {
                fx.once(s, Effect::Pall, &Dose::new(o).sized(1.3).over_ground(unten).tinted([0.65; 3]))?;
                fx.once(s, Effect::Explosion, &Dose::new(o).sized(1.25).over_ground(unten).tinted(ton))
            }
            Was::Aus => {
                fx.once(s, Effect::Explosion, &Dose::new(o).sized(0.7).strong(0.8).over_ground(unten).tinted(ton))?;
                fx.once(s, Effect::Steel, &Dose::new(o))
            }
            Was::Aufschlag => {
                fx.once(s, Effect::Earth, &nah(Dose::new(o)).sized(1.3))?;
                fx.once(s, Effect::Blow, &nah(Dose::new(o)).sized(2.2))?;
                fx.once(s, Effect::Pall, &nah(Dose::new(o)).sized(1.2).tinted(ton.map(|v| 1.7 * v)))?;
                fx.once(s, Effect::Steel, &Dose::new(o).strong(0.6))
            }
        }
    }
}

/// how a tank is seen: the seconds since the last picture, through its sight, how far it is from the eye
#[derive(Clone, Copy)]
struct Blick {
    dt: f64,
    lang: f64,
    optik: bool,
    weit: f64,
}

/// from how far on a thin smoke is not made: a motor's exhaust, the dust behind a vehicle (m)
const AUSPUFF_WEIT: f64 = 260.0;
const STAUB_WEIT: f64 = 900.0;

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
        self.gesetzt = None;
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

    /// nothing comes out of it: it stands there whole, its motor off, no shot since the last picture
    fn still(&self, st: &Stand) -> bool {
        self.gesetzt.is_some() && !st.laeuft && st.ende.is_none() && !st.brennt && st.motor >= 0.65 && st.rotor[1] <= 0.55 && !st.luft && self.kurz.is_empty() && self.abblasen.is_none() && self.quellen.saeule.is_none()
            && st.schuss.map_or(0, |x| x.nr) == self.schuss && self.kugel == 0 && st.kugeln.iter().all(|k| k.is_none())
    }

    /// every instance where the Stand says
    fn setzen(&mut self, s: &mut Scene, b: &Bauart, st: &Stand, optik: bool, plaetze: &mut Vec<[f64; 3]>, takt: f64, gel: &Gelaende) -> gpu::Result<()> {
        // (a jet's flames flicker, its parachute sways)
        let regt_sich = st.jet.is_some_and(|j| j.nb != [0.0; 2] || j.schirm > 0.0);
        if !regt_sich && self.gesetzt.as_ref().is_some_and(|(x, o)| *o == optik && x.steht_wie(st)) {
            return Ok(());
        }
        self.gesetzt = None;
        self.platzieren(s, b, st, optik, plaetze, takt, gel)?;
        self.gesetzt = Some((*st, optik));
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn platzieren(&mut self, s: &mut Scene, b: &Bauart, st: &Stand, optik: bool, plaetze: &mut Vec<[f64; 3]>, takt: f64, gel: &Gelaende) -> gpu::Result<()> {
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
        // (the round turret under an aircraft's nose hangs right beside its sight: it is left out as well)
        let weg = Iso::at(Vec3::new(0.0, -60.0, 0.0));
        let nase = optik && b.luft.is_some();
        leg(s, &self.turm, if nase { &weg } else { &turm })?;
        leg(s, &self.rohr, if nase { &weg } else { &rohr })?;
        leg(s, &self.lauf, &if optik { weg } else { rohr.mul(&Iso::at(Vec3::new(0.0, 0.0, -st.zurueck))) })?;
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
            let fort = st.bruecke_weg && b.teil_der_bruecke(k) || b.schnur_fort(k, st.gelenke[k]) || st.jet.is_some_and(|j| j.leer) && matches!(b.gelenke[k].name.as_str(), "haube" | "sitz");
            // (a floating bridge's ramp hangs on its crane or lies on the bank)
            let rampe = st.ponton.as_ref().zip(b.ponton.as_ref()).and_then(|(q, a)| a.stuecke.iter().zip(&q.teile).find(|(x, _)| x.gelenk == k).and_then(|(_, t)| *t));
            leg(s, t, &if fort { Iso::at(Vec3::new(0.0, -60.0, 0.0)) } else if let Some(r) = rampe { l.mul(&r) } else { gelenk_iso(b, &l, st.turm, st.rohr, &st.gelenke, k) })?;
        }
        // (what one sees through is drawn over the water: a pane under it would lie on top of it)
        if let Some(y) = (!self.glas.is_empty()).then(|| gel.spiegel(l.pos.x, l.pos.z)).flatten() {
            for &(id, an, mitte) in &self.glas {
                let i = an.map_or(l, |k| gelenk_iso(b, &l, st.turm, st.rohr, &st.gelenke, k));
                if i.transform_point(mitte).y < y - 0.05 {
                    s.set_transform(id, &UNTEN)?;
                }
            }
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
                    let ort = l.mul(&Iso::new(Vec3::new(seite * b.spur_je[i], b.rolle_y - b.rolle_r + r + st.hub[k][i], b.achsen[i]), Quat::from_axis_angle(Vec3::Y, b.rad_lenkt(i, st.lenk, st.lenk_gegen))));
                    let rollt = um_x(if i == 0 { st.vorn_weg[k] } else { st.weg[k] } / r);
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
    fn wolken(&mut self, s: &mut Scene, rauch: &mut Rauch, streifen: &Streifen, gel: &Gelaende, b: &Bauart, st: &Stand, blick: Blick) -> gpu::Result<()> {
        self.feuern(s, &mut rauch.fx, streifen, gel, b, st, blick.optik)?;
        if blick.dt <= 0.0 {
            return Ok(());
        }
        // (water) what lies under it neither burns nor smokes
        if game2_core::waten::geloescht(gel, b, &st.lage) {
            self.quellen.saeule = None;
            self.abblasen = None;
            return Ok(());
        }
        if st.ende.is_some() {
            return self.untergang(s, &mut rauch.fx, b, st, blick);
        }
        self.quellen.saeule = None;
        self.schaden(s, &mut rauch.fx, b, st, blick)?;
        if st.jet.is_some() {
            // (bild_jet.rs)
            Ok(())
        } else if b.luft.is_some() {
            self.schwebt(s, rauch, gel, b, st, blick)
        } else {
            self.faehrt(s, &mut rauch.fx, gel, b, st, blick)
        }
    }

    /// the guns
    #[allow(clippy::too_many_arguments)]
    fn feuern(&mut self, s: &mut Scene, fx: &mut Effects, streifen: &Streifen, gel: &Gelaende, b: &Bauart, st: &Stand, optik: bool) -> gpu::Result<()> {
        // (through the sight, four metres behind the muzzle, none of the smoke: one puff there covers all of the picture, and the gunner wants
        // to see where he hit)
        let sicht = if optik { 0.0 } else { 1.0 };
        if let Some(x) = st.schuss.filter(|x| x.nr != self.schuss) {
            let neu = x.nr > self.schuss;
            self.schuss = x.nr;
            if neu {
                let (m, r) = (x.muendung.to_array(), x.richtung);
                if x.flug != Flug::Geschoss {
                    // a rocket leaves its pod, a missile its rail: fire and smoke behind it
                    fx.once(s, Effect::Muzzle, &Dose::towards(m, (-r).to_array()).sized(0.45).smoky(0.4 + 0.6 * sicht))?;
                    fx.once(s, Effect::Fume, &Dose::towards(m, (-r).to_array()).sized(0.75).strong(0.7).smoky(sicht))?;
                } else if x.kaliber < 60.0 {
                    fx.once(s, Effect::Muzzle, &Dose::towards(m, r.to_array()).sized(clamp(x.kaliber / 100.0, 0.13, 0.5)).strong(0.5).smoky(0.35 * sicht))?;
                    fx.once(s, Effect::Fume, &Dose::towards(m, r.to_array()).sized(clamp(x.kaliber / 100.0, 0.13, 0.5)).strong(0.3).smoky(sicht))?;
                } else {
                    let gross = clamp(x.kaliber / 100.0, 0.7, 1.6) * if optik { 0.8 } else { 1.0 };
                    fx.once(s, Effect::Muzzle, &Dose::towards(m, r.to_array()).sized(gross).smoky(sicht))?;
                    // (what hangs before the gun and drifts off)
                    fx.once(s, Effect::Fume, &Dose::towards(m, r.to_array()).sized(gross).smoky(sicht))?;
                    // (a muzzle brake throws a good part of it to the sides)
                    if b.luft.is_none() && b.w.waffen.first().is_some_and(|w| !w.pfeil()) {
                        let quer = rahmen(b, st, Gruppe::Rohr).rot.rotate(Vec3::X);
                        for q in [quer, -quer] {
                            let o = (x.muendung - r * 0.25 + q * 0.15).to_array();
                            fx.once(s, Effect::Muzzle, &Dose::towards(o, (q - r * 0.35).to_array()).sized(0.6 * gross).strong(0.7).smoky(0.7 * sicht))?;
                            fx.once(s, Effect::Fume, &Dose::towards(o, (q - r * 0.35).to_array()).sized(0.5 * gross).strong(0.6).smoky(sicht))?;
                        }
                    }
                    let unten = gel.hoehe(x.muendung.x, x.muendung.z);
                    let (ton, viel) = boden_staub(gel, x.muendung.x, x.muendung.z);
                    let nah = clamp(1.0 - (x.muendung.y - unten - 1.2) / 2.5, 0.0, 1.0);
                    let o = Vec3::new(x.muendung.x, unten + 0.15, x.muendung.z) + r * 0.6;
                    fx.once(s, Effect::Blow, &Dose::new(o.to_array()).sized(1.9 * gross).strong(0.6 + 1.1 * viel).smoky(nah * sicht).over_ground(unten).tinted(ton))?;
                }
            }
        }
        // ---- the machine guns
        let mut neu: Vec<panzer::Kugel> = st.kugeln.iter().flatten().filter(|k| k.nr > self.kugel).copied().collect();
        neu.sort_by_key(|k| k.nr);
        for k in neu {
            self.kugel = k.nr;
            let (o, r) = (k.von.to_array(), k.richtung.to_array());
            fx.once(s, Effect::Shot, &Dose::towards(o, r).smoky(sicht))?;
            if k.leucht {
                if let Some(i) = LEUCHTSPUR.iter().rposition(|l| (*l as f64) < k.weit / KUGEL_V) {
                    s.emit(streifen.spuren[i], (k.von + k.richtung * 1.2).to_array(), r, 1)?;
                }
            }
            // (water) a bullet ends at its surface
            let weit = k.treffer.map_or(k.weit, |(p, _)| (p - k.von).length());
            if let Some((_, p)) = game2_core::waten::durchs_wasser(gel, k.von, k.richtung, weit) {
                fx.once(s, Effect::Splash, &Dose::new(p.to_array()).sized(if k.leucht { 0.24 } else { 0.18 }).strong(0.5))?;
            } else if let Some((p, n)) = k.treffer {
                let o = (p + n * 0.04).to_array();
                if k.stahl {
                    fx.once(s, Effect::Steel, &Dose::towards(o, n.to_array()).sized(0.30).strong(0.16).smoky(0.3))?;
                } else {
                    let (ton, _) = boden_staub(gel, p.x, p.z);
                    fx.once(s, Effect::Chip, &Dose::towards(o, n.to_array()).tinted(ton).strong(if k.leucht { 1.5 } else { 1.0 }))?;
                }
            }
        }
        // (a tank new in this place counts from one again)
        if st.kugeln.iter().all(|k| k.is_none()) {
            self.kugel = 0;
        }
        Ok(())
    }

    /// the end: the jets out of the hatches, then the burning wreck, its smoke for a while
    fn untergang(&mut self, s: &mut Scene, fx: &mut Effects, b: &Bauart, st: &Stand, blick: Blick) -> gpu::Result<()> {
        let Some(e) = st.ende else { return Ok(()) };
        self.abblasen = None;
        self.kurz.clear();
        let (q, dt) = (&mut self.quellen, blick.dt);
        // (the thick column over what burns out: nebel.rs, it hides too)
        if let Some(x) = nebel::saeule(b, &st.lage, st.ende.as_ref()) {
            let lang = if q.saeule.is_some() { blick.lang.min(x.seit) } else { x.seit.min(20.0) };
            let quelle = q.saeule.get_or_insert(Source::new(Effect::Pyre));
            fx.run(s, quelle, &Dose::new(x.ort.to_array()).sized(x.gross).strong(nebel::saeule_stark(x.seit)), lang)?;
        }
        let turm = rahmen(b, st, Gruppe::Turm);
        let auf_deck = st.lage.transform_point(deck(b));
        if b.luft.is_some() && !e.wrack {
            return fx.run(s, &mut q.feuer[0], &Dose::new(auf_deck.to_array()).sized(1.5).strong(1.4), dt);
        }
        if e.ende != Ende::Ausgebrannt {
            let r = clamp(1.0 - (e.seit - 20.0) / 70.0, 0.0, 1.0);
            let o = turm.transform_point(Vec3::new(b.kuppel[0], b.kuppel_y, b.kuppel[1]));
            fx.run(s, &mut q.rauch[0], &Dose::new(o.to_array()).sized(1.15).strong(0.9 * r), dt)?;
            return fx.run(s, &mut q.rauch[1], &Dose::new(auf_deck.to_array()).sized(1.0).strong(0.7 * r).tinted([3.5; 3]), dt);
        }
        if !e.wrack {
            let d = turm.rot.rotate(Vec3::Y).to_array();
            for (k, x) in [b.kuppel[0], -b.kuppel[0]].into_iter().enumerate() {
                let o = turm.transform_point(Vec3::new(x, b.kuppel_y, b.kuppel[1]));
                fx.run(s, &mut q.strahl[k], &Dose::towards(o.to_array(), d).sized(if e.knall { 1.15 } else { 0.7 }).smoky(0.6), dt)?;
            }
            return fx.run(s, &mut q.feuer[0], &Dose::new(auf_deck.to_array()).sized(1.1).smoky(0.5), dt);
        }
        // (it burns out within a minute and a half, its smoke stands longer: the column's)
        let f = clamp(1.0 - (e.seit - 12.0) / 80.0, 0.0, 1.0);
        let mitte = if st.turm_ab.is_some() { st.lage.transform_point(Vec3::new(0.0, b.dach - 0.3, b.turm_z)) } else { turm.transform_point(Vec3::new(b.kuppel[0], b.kuppel_y - 0.2, b.kuppel[1])) };
        for (k, (o, gross)) in [(mitte, 1.35), (auf_deck, 1.1)].into_iter().enumerate() {
            // (the flames sink with the fire)
            fx.run(s, &mut q.feuer[k], &Dose::new(o.to_array()).sized(gross * (0.35 + 0.65 * f)).strong(if f > 0.02 { 0.5 + 0.5 * f } else { 0.0 }).smoky(0.35), dt)?;
        }
        Ok(())
    }

    /// a fire on the deck, a hurt motor, ammunition that burns away, smoke out of fresh holes
    fn schaden(&mut self, s: &mut Scene, fx: &mut Effects, b: &Bauart, st: &Stand, blick: Blick) -> gpu::Result<()> {
        let dt = blick.dt;
        let q = &mut self.quellen;
        let d = Dose::new(st.lage.transform_point(deck(b)).to_array());
        if let Some(a) = b.art.wagen() {
            // (a small motor's smoke does not hide the road; its fire is bild_autowolken.rs')
            let k = 0.30 + 0.70 * clamp(sqrt(a.mass().masse / 12_000.0), 0.0, 1.0);
            if !st.brennt && st.motor < 0.65 {
                let (gross, stark, ton) = if st.motor <= 0.0 { (1.2, 1.1, 1.0) } else { (0.8, 1.2 * (1.0 - st.motor), 4.5) };
                fx.run(s, &mut q.rauch[0], &d.sized(gross * k).strong(stark * k).tinted([ton; 3]), dt)?;
            }
        } else if st.brennt && st.jet.as_ref().is_some_and(|j| !j.boden) {
            // (in the air it trails behind it: bild_jet)
        } else if st.brennt {
            fx.run(s, &mut q.feuer[0], &d.sized(1.15).strong(1.2), dt)?;
        } else if st.motor <= 0.0 {
            fx.run(s, &mut q.rauch[0], &d.sized(1.2).strong(1.1), dt)?;
        } else if st.motor < 0.65 {
            fx.run(s, &mut q.rauch[0], &d.sized(0.8).strong(1.2 * (1.0 - st.motor)).tinted([4.5; 3]), dt)?;
        }
        if let Some((t, p)) = self.abblasen.as_mut() {
            let o = rahmen(b, st, Gruppe::Turm).transform_point(*p);
            let k = clamp(1.0 - *t / 4.2, 0.0, 1.0);
            fx.run(s, &mut q.strahl[0], &Dose::new(o.to_array()).sized(0.5 + 0.8 * k).strong(0.3 + 0.7 * k), dt)?;
            *t += dt;
            if *t > 4.2 {
                self.abblasen = None;
            }
        }
        for k in self.kurz.iter_mut() {
            k.noch -= dt;
            if !blick.optik {
                let f = rahmen(b, st, k.gruppe);
                let weg = f.rot.rotate(k.weg) + Vec3::new(0.0, 0.7, 0.0);
                fx.run(s, &mut k.quelle, &Dose::towards(f.transform_point(k.ort).to_array(), weg.to_array()).sized(k.gross).strong(clamp(0.4 + k.noch, 0.0, 1.0)), dt)?;
            }
        }
        self.kurz.retain(|k| k.noch > 0.0);
        Ok(())
    }

    /// a helicopter: the air under its rotor drives the dust off in a ring; its hot exhaust
    fn schwebt(&mut self, s: &mut Scene, rauch: &mut Rauch, gel: &Gelaende, b: &Bauart, st: &Stand, blick: Blick) -> gpu::Result<()> {
        let Some(f) = &b.luft else { return Ok(()) };
        let (l, q, uhr) = (st.lage, &mut self.quellen, rauch.uhr);
        let k = clamp(1.0 - st.ueber / 20.0, 0.0, 1.0) * clamp((st.rotor[1] - 0.55) / 0.4, 0.0, 1.0) * if st.luft { 1.0 } else { 0.35 };
        // (a rotor that stands stirs nothing: the ground round it need not be asked)
        let (ton, viel) = if k > 0.0 { boden_staub(gel, l.pos.x, l.pos.z) } else { ([1.0; 3], 0.0) };
        let n = q.wirbel.len();
        for (i, quelle) in q.wirbel.iter_mut().enumerate().filter(|_| k > 0.0) {
            // (six places round it that wander, each blows outwards)
            let (si, co) = physics::math::sincos(i as f64 / n as f64 * core::f64::consts::TAU + 0.7 * uhr + 0.9 * sin(uhr * 1.3 + 2.0 * i as f64));
            let r = (0.72 + 0.16 * sin(uhr * 2.1 + 1.7 * i as f64)) * f.rotor_r;
            let (x, z) = (l.pos.x + co * r, l.pos.z + si * r);
            let y = gel.hoehe(x, z);
            // (water) over it: spray
            if let Some(y) = gel.spiegel(x, z).filter(|w| w - y > 0.15) {
                let d = Dose::towards([x, y + 0.2, z], [co, 0.12, si]).sized(1.35).strong(1.7 * k).over_ground(y);
                rauch.fx.run(s, &mut q.spruehen[i], &d, blick.dt)?;
                continue;
            }
            let d = Dose::towards([x, y + 0.3, z], [co, 0.10, si]).sized(1.25).strong(k * (0.20 + 0.95 * viel)).over_ground(y).tinted(ton);
            rauch.fx.run(s, quelle, &d, blick.dt)?;
        }
        if st.laeuft && blick.weit < AUSPUFF_WEIT {
            let hinten = l.rot.rotate(Vec3::new(0.0, 0.25, -1.0)).to_array();
            for (quelle, p) in q.auspuff.iter_mut().zip(&f.triebwerk) {
                rauch.fx.run(s, quelle, &Dose::towards(l.transform_point(*p).to_array(), hinten).sized(1.5).strong(0.5), blick.dt)?;
            }
        }
        Ok(())
    }

    /// the exhaust, the dust behind the tracks and wheels
    fn faehrt(&mut self, s: &mut Scene, fx: &mut Effects, gel: &Gelaende, b: &Bauart, st: &Stand, blick: Blick) -> gpu::Result<()> {
        if !st.laeuft {
            return Ok(());
        }
        let (l, q, dt) = (st.lage, &mut self.quellen, blick.dt);
        if blick.weit < AUSPUFF_WEIT {
            let hinten = l.rot.rotate(Vec3::new(0.0, 0.75, -1.0)).to_array();
            let [x, y, z] = auspuff(b);
            // (a civil one has one pipe, and a car's gives off little)
            let (n, zart) = b.art.wagen().map_or((2, 1.0), |a| (1, clamp(sqrt(a.mass().masse / 14_000.0), 0.12, 0.8)));
            for (quelle, x) in q.auspuff.iter_mut().zip([-x, x]).take(n) {
                fx.run(s, quelle, &Dose::towards(l.transform_point(Vec3::new(x, y, z)).to_array(), hinten).sized(0.45 + 0.65 * zart).strong((0.45 + 1.1 * st.gas) * zart), dt)?;
            }
        }
        if b.schwimmer() && blick.weit < AUSPUFF_WEIT {
            crate::bild_wasser::schwimmt(s, fx, gel, b, st, [&mut q.heck, &mut q.lenz], dt)?;
        }
        let ende = b.achsen[0] + 0.5;
        for (k, quelle) in q.staub.iter_mut().enumerate() {
            let v = st.tempo[k].abs();
            if v > 0.6 && blick.weit < STAUB_WEIT {
                let hier = b.spur_je[b.n() - 1];
                let (x, z) = (if k == 0 { hier } else { -hier }, if st.tempo[k] > 0.0 { -ende } else { ende });
                let d = l.rot.rotate(Vec3::new(0.0, 0.8, if st.tempo[k] > 0.0 { -1.0 } else { 1.0 }));
                let o = l.transform_point(Vec3::new(x, 0.34, z));
                let (ton, viel) = boden_staub(gel, o.x, o.z);
                // (a car throws up less than what weighs ten times as much, a motorcycle hardly any)
                let zart = b.art.wagen().map_or(1.0, |a| clamp(sqrt(a.mass().masse / 10_000.0), 0.12, 1.0));
                let viel = viel * zart;
                let gross = 0.5 + 0.5 * zart;
                let schnell = clamp((v - 0.6) / 8.0, 0.0, 1.0);
                // (water) out of it they throw water: the more the faster, less of it once they are deep under
                if let (Some(im), Some(y)) = (game2_core::waten::wirbelt(gel, o - Vec3::new(0.0, 0.34, 0.0)), gel.spiegel(o.x, o.z)) {
                    if !im {
                        continue;
                    }
                    let tief = clamp((y - gel.hoehe(o.x, o.z) - 0.9) / 0.8, 0.0, 1.0);
                    let dose = Dose::towards([o.x, y + 0.05, o.z], d.to_array()).over_ground(y).sized(0.8 + 0.9 * schnell);
                    fx.run(s, &mut q.gischt[k], &dose.strong((0.4 + 1.7 * schnell) * (1.0 - 0.75 * tief)), dt)?;
                    continue;
                }
                let dose = Dose::towards(o.to_array(), d.to_array()).over_ground(gel.hoehe(o.x, o.z)).tinted(ton);
                fx.run(s, quelle, &dose.sized((0.9 + 0.6 * schnell) * gross).strong(2.4 * viel * (0.25 + 0.75 * schnell)), dt)?;
                // (what hangs on behind it, far longer the faster it goes)
                if schnell > 0.05 {
                    fx.run(s, &mut q.fahne[k], &dose.sized((0.85 + 0.85 * schnell) * gross).strong(3.0 * viel * (0.10 + 0.90 * schnell)), dt)?;
                }
            }
        }
        Ok(())
    }
}

/// where a tank's motor is under its deck, in the hull's frame
fn deck(b: &Bauart) -> Vec3 {
    b.module.iter().find(|m| m.teil == Teil::Motor).map_or(Vec3::new(0.0, b.dach, b.mitte.z - 0.6 * b.halb.z), |m| Vec3::new(0.0, b.dach.min(m.hi.y + 0.15), 0.5 * (m.lo.z + m.hi.z)))
}

impl Teile {
    /// (military wave 2) the smoke and its effects: the player's weapon on foot fires with them too (bild_handwaffe.rs)
    pub fn rauch(&mut self) -> &mut Rauch {
        &mut self.rauch
    }

    /// where the player sits in a vehicle one can look into (not while one looks out of it), how far its wheel is turned (-1 .. 1)
    pub fn sitz(&self, g: &Gefechtsbild) -> Option<(Iso, f64)> {
        let st = g.meiner().filter(|st| st.platz == panzer::Platz::Kommandant && st.ende.is_none())?;
        let b = &self.bau[st.art];
        let &(o, gier) = b.insassen.first()?;
        Some((st.lage.mul(&st.kabine).mul(&Iso::new(o, Quat::from_axis_angle(Vec3::Y, gier))), if b.einschlag > 0.0 && b.luft.is_none() { st.lenk / b.einschlag } else { 0.0 }))
    }

    /// (the Pegasus) its desks and their screens
    pub fn zentrale(&self, art: usize) -> Option<&game2_core::pegasus::Zentrale> {
        self.bau[art].luft.as_ref()?.zentrale.as_ref()
    }

    /// the thermal picture (mast.rs): what is whole glows in a red that nothing else has, szene.rs makes the picture of it; `hell`: how bright
    /// a light of 1 has to be under the picture's exposure (None: everything as it was)
    pub fn erwaermen(&self, r: &mut Renderer, hell: Option<f32>) -> gpu::Result<()> {
        for (id, d, k) in &self.warm {
            let mut d = *d;
            if let Some(h) = hell {
                d.material.emissive = [k * h, 0.0, 0.0];
            }
            r.set_material_desc(*id, &d)?;
        }
        Ok(())
    }

    /// where the others sit, and who they are: in the vehicles near by whose motor runs, the player's own place left out
    pub fn sitze(&self, g: &Gefechtsbild, auge: Vec3) -> Vec<(Insasse, Iso)> {
        let mut v: Vec<(f64, (Insasse, Iso))> = Vec::new();
        for (i, st) in g.panzer.iter().enumerate() {
            let weit = (st.lage.pos - auge).length();
            // (the Pegasus' crew sits at its desks also while its engines rest; only the player's own seat is his)
            let kabine = self.zentrale(st.art).is_some();
            // (in a car one sees who sits beside the driver from every seat)
            let luft = self.bau[st.art].luft.is_some();
            // (nobody rides in a civil car but who took it)
            if weit > 80.0 || self.bau[st.art].zivil.is_some() || st.ende.is_some() || !st.laeuft && !kabine && g.mein != Some(i) || st.jet.is_some_and(|j| j.leer) {
                continue;
            }
            let eigener = g.pult.map_or(0, |n| 2 + n);
            for (k, &(o, gier)) in self.bau[st.art].insassen.iter().enumerate() {
                if g.mein == Some(i) && if kabine { k == eigener } else if luft { k == 0 || st.platz != panzer::Platz::Kommandant } else { k == 0 && !matches!(st.platz, panzer::Platz::Richtschuetze | panzer::Platz::Beobachter) } {
                    continue;
                }
                // (the two in front fly; at the Pegasus' desks and in a tank one wears the overall, in a lorry and behind the pilots the field dress)
                let aufgabe = match (luft, kabine, self.bau[st.art].antrieb) {
                    (true, ..) if k < 2 => Aufgabe::Flieger,
                    (_, true, _) => Aufgabe::Panzer,
                    (true, ..) | (_, _, Antrieb::Rad) => Aufgabe::Schuetze,
                    _ => Aufgabe::Panzer,
                };
                v.push((weit, (Insasse { panzer: i, nr: k, seite: st.seite, aufgabe }, st.lage.mul(&Iso::new(o, Quat::from_axis_angle(Vec3::Y, gier))))));
            }
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    }

    /// the crews beside the guns near by, the nearest first
    pub fn mannschaft(&self, g: &Gefechtsbild, auge: Vec3) -> Vec<(Insasse, Mann)> {
        let aussen = g.meiner().is_some_and(|st| st.platz == panzer::Platz::Kommandant);
        let wer = |i: usize, nr: usize| Insasse { panzer: i, nr, seite: g.panzer.get(i).map_or(0, |st| st.seite), aufgabe: Aufgabe::Schuetze };
        let da = g.leute.iter().filter(|(i, n, m)| !m.fort && !(aussen && *n == 0 && g.mein == Some(*i)));
        let mut v: Vec<(f64, (Insasse, Mann))> = da.map(|&(i, n, m)| ((m.ort - auge).length(), (wer(i, n), m))).filter(|x| x.0 < 120.0).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    }

    /// the one the player is at a gun, while it is seen from outside
    pub fn geschuetzfuehrer(&self, g: &Gefechtsbild) -> Option<Mann> {
        g.meiner().filter(|st| st.platz == panzer::Platz::Kommandant)?;
        g.leute.iter().find(|x| Some(x.0) == g.mein && x.1 == 0 && !x.2.fort).map(|x| x.2)
    }

    /// where the figure stands in the hatch of the player's tank
    pub fn in_der_luke(&self, g: &Gefechtsbild) -> Option<(Vec3, f64)> {
        g.meiner().filter(|st| st.platz == panzer::Platz::Kommandant).and_then(|st| kommandant(&self.bau[st.art], st))
    }
}

/// there is a hatch or a ring in its roof somebody can stand in
pub(crate) fn hat_ausguck(b: &Bauart) -> bool {
    b.kuppel != [0.0; 2] || b.kuppel_y != 0.0
}

/// where the figure stands in the hatch (its feet, its yaw); None while the lid is shut
pub(crate) fn kommandant(b: &Bauart, st: &Stand) -> Option<(Vec3, f64)> {
    // (a forklift has no hatch: its driver sits in his cab, `sitz`)
    // (nor has a cab without a ring for a gun: its file says so with KUPPEL and KUPPEL_Y at nought)
    if st.luke < 0.35 || st.ende.is_some() || b.luft.is_some() || b.gezogen.is_some() || b.gabel.is_some() || !hat_ausguck(b) {
        return None;
    }
    let t = turm_iso(b, &st.lage, if b.luke_fest { 0.0 } else { st.turm });
    // (it comes up once the lid is out of the way; the rim at its waist)
    let u = (st.luke - 0.35) / 0.65;
    let p = t.transform_point(Vec3::new(b.kuppel[0], b.kuppel_y - 1.14 - 0.75 * (1.0 - u), b.kuppel[1] + 0.02));
    let r = t.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    Some((p, physics::math::atan2(-r.x, -r.z)))
}
