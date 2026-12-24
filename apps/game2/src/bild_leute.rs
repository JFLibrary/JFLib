// bild_leute -- (wave 5) the people of the town in the scene (szene.rs)
//
//   Stand    what a tick shows of them: everybody out of doors within SICHT of the focus (von), between two ticks for a frame
//            (zwischen)
//   Teile    their models (content/leute/leute.jfs, one per kind of person in three levels of detail), the cloths' colours, and
//            per kind and level a few figures with posed meshes of their own (Platz).  setzen gives each person in sight one of
//            them, near ones first: a person keeps its place as long as it keeps its level.  A place not in use stands under the
//            ground in its bind pose (no palette goes up for it)
//
// What a person looks like follows from its number (Wer::aussehen): which of the parts only some wear (SPIEL: a name after "?"
// in the model), the colour of each cloth (FARBEN), how tall it is.  The cloths are the textures of the style sample's figure
// (linen, wool, leather, hair, skin), made grey and small, tinted by the material: no texture per person.
//
// How a person moves follows from its state alone (game2_core's gesten.rs).  Far away its pose is made anew less often: every
// frame up to POSE_WEIT from the eye, every second frame up to twice that, every third, then every fourth (its place every frame).
// Its limbs then move by about as many pixels from one pose to the next at every distance: before 18 Dec it was every second
// frame beyond NAH and every fourth beyond MITTE, and at 30 m a walk looked like a film with too few pictures.  In a door it fades
// (three steps of alpha).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use anim::{Pose, Rig, Transform as Lage};
use game2_core::gelaende::Gelaende;
use game2_core::gesten::{Geste, Gesten};
use game2_core::passanten::{Art, Haltung, Passant, Tun, ARTEN, TUER_TAKTE};
use game2_core::spiel::Spiel;
use game2_core::wege::Zielart;
use game_render3d::{joint_palette, skin_bones};
use gpu::GpuError;
use physics::math::sincos;
use physics::{Quat, Vec3};
use render3d::{Instance, InstanceId, Material, MaterialDesc, MaterialId, MeshData, MeshId, Renderer, Sampling, Scene, SkinData, TextureData, TextureRef, Transform};

use crate::welt::Welt;

/// people within this distance of the focus are drawn (m)
const SICHT: f64 = 130.0;
/// a pose every frame up to this distance from the eye, every second up to twice as far ... (m)
const POSE_WEIT: f64 = 20.0;
/// the levels' distances from the eye
const NAH: f64 = 9.0;
const MITTE: f64 = 28.0;
/// figures per kind of person in each level (the crowd on the market in the morning: about 100 within sight)
const PLAETZE: [usize; 3] = [4, 9, 26];
/// the same for the sheets of leute_bilder.rs (eight of one kind side by side)
const PLAETZE_BILDER: [usize; 3] = [8, 9, 26];
/// the models' names in content/modelle.txt, per Art; an old woman is a maid in other colours, bent
const MODELLE: [&str; 7] = ["leute_arbeiter", "leute_buerger", "leute_dame", "leute_magd", "leute_alter", "leute_junge", "leute_maedchen"];

fn modell(a: Art) -> usize {
    match a {
        Art::Arbeiter => 0,
        Art::Buerger => 1,
        Art::Dame => 2,
        Art::Magd | Art::Alte => 3,
        Art::Alter => 4,
        Art::Junge => 5,
        Art::Maedchen => 6,
    }
}

/// the parts only some wear, in groups of which each person has one (leute.jfs: SPIEL; a name without parts is "none of them"),
/// each with its share
const SPIEL: [&[&[(&str, u32)]]; 7] = [
    &[&[("muetze", 4), ("kahl", 1)], &[("schnurrbart", 3), ("glatt", 2)]],
    &[&[("melone", 3), ("strohhut", 2)], &[("schnurrbart", 3), ("vollbart", 2), ("glatt", 2)], &[("stock", 2), ("zeitung", 1), ("leer", 4)]],
    &[&[("grosser_hut", 3), ("kleiner_hut", 2)], &[("tasche", 3), ("leer", 2)]],
    &[&[("kopftuch", 1), ("dutt", 1)], &[("korb", 3), ("leer", 2)]],
    &[&[("hut", 3), ("kahl", 1)], &[("vollbart", 3), ("schnurrbart", 1)], &[("stock", 3), ("leer", 1)]],
    &[&[("muetze", 3), ("kahl", 2)]],
    &[&[("strohhut", 2), ("schleife", 3)]],
];

/// the cloths: name in the models, the texture (an index of STOFFE, 9: none), roughness, the colours people wear (sRGB)
const FARBEN: [(&str, usize, f32, &[u32]); 22] = [
    ("haut", 0, 0.62, &[0xe6b594, 0xdba583, 0xefc4a6, 0xcf9775, 0xe2ad8d]),
    ("haar", 1, 0.7, &[0x3a2518, 0x5a3a22, 0x7a5230, 0xa8824e, 0x2a1d18, 0x8a4c2a]),
    ("jacke", 2, 0.92, &[0x54565c, 0x414349, 0x645b4e, 0x735f4c, 0x56625c, 0x837b6b, 0x5c6373]),
    ("weste", 2, 0.92, &[0x77664f, 0x57514a, 0x857d6c, 0x566159, 0x6e5c52, 0x5f677c]),
    ("hose", 2, 0.92, &[0x6b5b4c, 0x524e49, 0x606063, 0x7a6b55, 0x565d69, 0x827664]),
    ("rock", 2, 0.92, &[0x5a6880, 0x77575c, 0x62715f, 0x86755f, 0x515561, 0x967a7a, 0x6d6680, 0x587377]),
    ("hemd", 3, 0.88, &[0xe9e3d4, 0xdfe3e4, 0xd9cfb8, 0xc3cfd8, 0xe4dccb, 0xbcc4b4]),
    ("bluse", 3, 0.88, &[0xece6da, 0xe3d6cf, 0xd6dde0, 0xe9dcc0, 0xc9b9c2, 0xb9c6b2]),
    ("schuerze", 3, 0.88, &[0xebe6db, 0xdcdccf, 0xc9d0d6, 0xb9b2a0]),
    ("tuch", 2, 0.92, &[0x8c3b34, 0x3c5a78, 0x6a6a3e, 0x7a4a66, 0xb08a4a, 0x46605a, 0x9a5a3a]),
    ("hut", 2, 0.85, &[0x383636, 0x5c4a3a, 0x6a6862, 0x414b55, 0x806c50, 0x50453f]),
    ("band", 3, 0.7, &[0x7a2b2b, 0x23262e, 0x33506a, 0x5c5a2c, 0x7a5a7a, 0x2e4a38]),
    ("schuh", 4, 0.5, &[0x2b1d15, 0x1c1715, 0x4a3020]),
    ("strumpf", 2, 0.92, &[0x2f2c2c, 0xd8d2c4, 0x4a3a34]),
    ("stroh", 3, 0.85, &[0xd9bd78, 0xcfae66, 0xe2cc94]),
    ("iris", 9, 0.3, &[0x4b3a2a, 0x3f5570, 0x4d5a38, 0x35281e]),
    ("lippe", 9, 0.5, &[0xb9715f, 0xa8604f, 0xc27f6c]),
    ("blume", 9, 0.8, &[0xc9606a, 0xe0c060, 0xd8d8e8, 0x7a6ab0]),
    ("holz", 9, 0.55, &[0x6b4627, 0x3a2618, 0x8a6238]),
    ("korb", 3, 0.85, &[0xa67c46, 0x8a6538, 0xb8935c]),
    ("papier", 9, 0.9, &[0xddd8c8]),
    ("metall", 9, 0.35, &[0xb89040, 0x8a8a8e]),
];
/// what has one colour on everybody: the eyes' white, the soles
const FEST: [(&str, u32, f32); 2] = [("auge", 0xf1ede4, 0.25), ("sohle", 0x1a1411, 0.8)];
/// the hair of the old
const GRAU: [u32; 3] = [0xb9b5ac, 0x8e8a84, 0xd8d4ca];
/// the textures taken from the style sample's figure: its material, metres a repetition
const STOFFE: [(&str, f32); 5] = [("haut", 0.3), ("haar", 0.2), ("hose", 0.25), ("hemd", 0.25), ("stiefel", 0.25)];
/// the steps of a fade in a door
const BLENDEN: [f32; 3] = [0.75, 0.5, 0.25];

/// (g2fix) how many people live in the window's town and how many vehicles drive at once: `--leute N`, `--autos N` (by day; the
/// evening in the share of the defaults) or `--autos N,M` (by day, in the evening); the window, the benches, the pictures and the
/// group leben take them
pub fn zahlen() -> game2_core::leben::Zahlen {
    use game2_core::verkehr::{ABENDS, MORGENS};
    let mut z = game2_core::leben::Zahlen::default();
    if let Some(n) = crate::arg("--leute").and_then(|s| s.trim().parse::<usize>().ok()) {
        z.leute = n.min(4000);
    }
    if let Some(a) = crate::arg("--autos") {
        let mut t = a.split(',').map(|x| x.trim().parse::<usize>().ok());
        if let Some(Some(m)) = t.next() {
            z.morgens = m.min(200);
            z.abends = match t.next() {
                Some(Some(n)) => n.min(200),
                _ => (z.morgens * ABENDS + MORGENS / 2) / MORGENS,
            };
        }
    }
    z
}

/// a person as a tick shows it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eins {
    pub nr: u32,
    pub art: Art,
    pub aussehen: u32,
    pub ort: Vec3,
    pub gier: f64,
    pub geste: Geste,
    /// 0 in the house .. 1 outside
    pub sicht: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Stand {
    /// in the order of their numbers
    pub leute: Vec<Eins>,
    auge: Vec3,
    blick: Vec3,
    /// the ground their feet follow (None: a level floor)
    pub gelaende: Option<Arc<Gelaende>>,
}

fn glatt(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// a number of a person's looks for something (splitmix64)
fn wahl(aussehen: u32, wofuer: u32) -> u32 {
    let mut x = (aussehen as u64) << 32 | (wofuer as u64 + 1).wrapping_mul(0x9E37_79B9);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ (x >> 31)) as u32 >> 4
}

impl Stand {
    /// these people (pictures), seen from `auge` along `blick`
    pub fn neu(leute: Vec<Eins>, auge: Vec3, blick: Vec3) -> Stand {
        Stand { leute, auge, blick, gelaende: None }
    }

    /// seen from somewhere else than the game's camera
    pub fn sehen(&mut self, auge: Vec3, blick: Vec3) {
        (self.auge, self.blick) = (auge, blick);
    }

    pub fn von(s: &Spiel) -> Stand {
        Stand::um(s, &s.ansicht(), s.fokus())
    }

    /// ... seen from there, those round that place (spectator.rs: the pause menu's camera is not where the player is)
    pub fn um(s: &Spiel, v: &game::View, fokus: Vec3) -> Stand {
        let mut st = Stand { leute: Vec::new(), auge: v.eye, blick: v.forward, gelaende: s.karte.is_none().then(|| s.orte.gelaende.clone()) };
        let Some(l) = &s.leben else { return st };
        let p = &l.passanten;
        let takt = s.takt as f64;
        let figur = (s.modus == game2_core::spiel::Modus::ZuFuss).then_some(s.figur.position);
        // (who talks, where, how long already and still: nobody talks to himself)
        let redner: Vec<(usize, Vec3, Vec3, f64)> = p.leute.iter().enumerate().filter_map(|(i, m)| match m.tun {
            Tun::Steht { haltung: Haltung::Redet, bis } if (m.ort - fokus).length_sq() < SICHT * SICHT => Some((i, p.netz.ziele[m.ziel as usize].tuer, m.ort, ((takt - m.seit as f64) / 40.0).min((bis as f64 - takt) / 40.0).clamp(0.0, 1.0))),
            _ => None,
        }).collect();
        for (nr, m) in p.leute.iter().enumerate() {
            if matches!(m.tun, Tun::Drin { .. }) || (m.ort - fokus).length_sq() > SICHT * SICHT {
                continue;
            }
            let mut e = eins(p, nr, m, takt, figur);
            if e.geste.haltung == Some(Haltung::Redet) {
                let um = p.netz.ziele[m.ziel as usize].tuer;
                e.geste.halt *= redner.iter().filter(|r| r.0 != nr && r.1 == um && (r.2 - m.ort).length_sq() < 2.2 * 2.2).fold(0.0, |a: f64, r| a.max(r.3));
            }
            st.leute.push(e);
        }
        // (wave 5, the story) its people, whoever comes into the workshop, a cutscene's figures: their numbers are beyond the town's
        crate::zwischen::gestalten(s, &mut st.leute);
        // (wave 5, part 2: the people of the errands and the taxi's guest, their numbers after all others')
        st.leute.extend(crate::bild_fahrten::leute(s, fokus));
        st
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        let mut st = b.clone();
        let mut i = 0;
        for q in st.leute.iter_mut() {
            while i < a.leute.len() && a.leute[i].nr < q.nr {
                i += 1;
            }
            let Some(p) = a.leute.get(i).filter(|p| p.nr == q.nr) else { continue };
            let lerp = |x: f64, y: f64| x + (y - x) * k;
            // (one that came into sight or was put elsewhere does not fly there)
            if (p.ort - q.ort).length_sq() < 1.0 {
                q.ort = p.ort.lerp(q.ort, k);
            }
            q.gier = p.gier + game::camera::wrap_angle(q.gier - p.gier) * k;
            q.sicht = lerp(p.sicht, q.sicht);
            let (g, h) = (&p.geste, &mut q.geste);
            h.tempo = lerp(g.tempo, h.tempo);
            h.weg = lerp(g.weg, h.weg);
            h.zeit = lerp(g.zeit, h.zeit);
            h.halt = lerp(g.halt, h.halt);
            h.redet = lerp(g.redet, h.redet);
            h.sitzt = lerp(g.sitzt, h.sitzt);
            h.blick = lerp(g.blick, h.blick);
            h.winkt = lerp(g.winkt, h.winkt);
            if let (Some(x), Some(y)) = (g.gruss, h.gruss) {
                h.gruss = Some(lerp(x, y));
            }
        }
        st
    }
}

/// how the ground under somebody's feet rises (metres a metre along x, along z), half a step before and behind, a foot to both sides
pub(crate) fn neigung(g: &Gelaende, o: Vec3, gier: f64) -> Vec3 {
    let (s, c) = sincos(gier);
    let h = |v: f64, r: f64| g.hoehe(o.x - s * v + c * r, o.z - c * v - s * r);
    let (v, r) = ((h(0.35, 0.0) - h(-0.35, 0.0)) / 0.7, (h(0.0, 0.15) - h(0.0, -0.15)) / 0.3);
    Vec3::new(c * r - s * v, 0.0, -s * r - c * v)
}

/// the posed joints with every point as much higher as the ground is under it: the feet stand on a slope, the body stays upright.
/// `u`, `n`: up and the ground's rise in the model's frame
fn an_den_hang(p: &mut [[f32; 12]], u: Vec3, n: Vec3) {
    let (u, n) = (u.to_array().map(|v| v as f32), n.to_array().map(|v| v as f32));
    for m in p {
        let h: [f32; 4] = core::array::from_fn(|k| n[0] * m[k] + n[1] * m[4 + k] + n[2] * m[8 + k]);
        for (i, v) in m.iter_mut().enumerate() {
            *v += u[i / 4] * h[i % 4];
        }
    }
}

/// what a person shows at a tick
fn eins(p: &game2_core::passanten::Passanten, nr: usize, m: &Passant, takt: f64, figur: Option<Vec3>) -> Eins {
    let z = &p.netz.ziele[m.ziel as usize];
    let sicht = p.sichtbar(m, takt);
    let mut tempo = physics::math::sqrt(m.v[0] * m.v[0] + m.v[1] * m.v[1]);
    let mut weg = m.weg;
    let (mut ort, mut gier) = (m.ort, m.gier);
    let haltung = if let Tun::Steht { haltung, .. } = m.tun { Some(haltung) } else { None };
    // (half a second into a posture, and out of it)
    let halt = if let Tun::Steht { bis, .. } = m.tun { glatt(((takt - m.seit as f64) / 30.0).min((bis as f64 - takt) / 30.0)) } else { 0.0 };
    let (mut sitzt, mut redet) = (0.0, 0.0);
    match m.tun {
        // (into the tram, out of it: a step at its side)
        // (wave 5, part 2) the tram the player drives: up the step of its gate, onto the platform, down again
        Tun::Heraus { .. } | Tun::Hinein { .. } if z.art == Zielart::Haltestelle && p.tore.is_some() => {
            let hinein = p.tore.map_or(Vec3::ZERO, |t| t.hinein);
            let k = 1.0 - sicht;
            // (the first step 0.6 m before him, the platform 0.3 m farther)
            ort += hinein * (1.25 * k) + Vec3::new(0.0, 0.27 * glatt((k - 0.25) / 0.25) + 0.27 * glatt((k - 0.55) / 0.25), 0.0);
            tempo = 0.95;
            weg += 1.25 * if matches!(m.tun, Tun::Hinein { .. }) { k } else { sicht };
            gier = physics::math::atan2(-hinein.x, -hinein.z);
            if matches!(m.tun, Tun::Heraus { .. }) {
                gier = game::camera::wrap_angle(gier + core::f64::consts::PI);
            }
        }
        Tun::Heraus { .. } | Tun::Hinein { .. } if z.art == Zielart::Haltestelle => {
            let d = (z.tuer - z.ort).normalize_or_zero();
            ort += Vec3::new(d.x, 0.0, d.z) * (0.45 * (1.0 - sicht));
            tempo = 0.6;
            weg += 0.45 * if matches!(m.tun, Tun::Hinein { .. }) { 1.0 - sicht } else { sicht };
        }
        Tun::Heraus { .. } | Tun::Hinein { .. } => {
            // up the steps into the door, or out of it
            let k = 1.0 - sicht;
            ort = z.ort.lerp(z.tuer, k);
            // (along the ground, then step by step up to the sill as it is baked: the last one begins 0.6 m before the door, a house on
            // a slope has more of them, STUFE high at most and AUFTRITT deep, content/stilprobe/haus_teile.jfs)
            const STUFE: f64 = 0.18;
            const AUFTRITT: f64 = 0.30;
            let d = z.ort - z.tuer;
            let weit = physics::math::sqrt(d.x * d.x + d.z * d.z).max(0.01);
            let hinauf = z.tuer.y - p.netz.auf(z.tuer.x, z.tuer.z, z.hoch).y;
            let stufen = (-anim::floor(1e-6 - hinauf / STUFE)).clamp(1.0, 6.0);
            // (they fit in between the place and the door)
            let auftritt = AUFTRITT.min((weit - 0.6).max(0.0) / (stufen - 1.0).max(1.0));
            ort = p.netz.auf(ort.x, ort.z, z.hoch);
            for i in 0..stufen as u32 {
                ort.y += hinauf / stufen * glatt((0.6 + auftritt * i as f64 - weit * (1.0 - k)) / 0.28);
            }
            gier = if matches!(m.tun, Tun::Hinein { .. }) { z.gier } else { game::camera::wrap_angle(z.gier + core::f64::consts::PI) };
            tempo = weit / (TUER_TAKTE as f64 / 60.0);
            weg += weit * if matches!(m.tun, Tun::Hinein { .. }) { k } else { sicht };
        }
        Tun::Steht { haltung: Haltung::Sitzt, bis } => {
            // down onto the bench within a second, up again at the end
            sitzt = glatt(((takt - m.seit as f64) / 60.0).min((bis as f64 - takt) / 50.0));
            // (the bench stands level on its own place)
            let sitz = p.netz.auf(z.tuer.x, z.tuer.z, z.hoch);
            ort = m.ort.lerp(sitz, sitzt);
        }
        Tun::Steht { haltung: Haltung::Redet, .. } => {
            // one after the other speaks, five seconds each
            let runde = takt / 300.0 + m.ziel as f64 * 0.37;
            let n = anim::floor(runde);
            let t = runde - n;
            let wer = wahl(n as u32, if z.art == Zielart::Treff { m.ziel as u32 } else { 7 }) % 4;
            let ich = if z.art == Zielart::Treff { m.platz as u32 } else { nr as u32 % 4 };
            if wer == ich {
                redet = glatt(t / 0.08).min(glatt((1.0 - t) / 0.08));
            }
        }
        _ => {}
    }
    // a glance at the player who comes by: some look, whoever greets does
    let gruss = (m.gruss as f64 > takt).then(|| 2.5 - (m.gruss as f64 - takt) / 60.0);
    let mut blick = 0.0;
    if let Some(f) = figur {
        let d = f - m.ort;
        let weit = physics::math::sqrt(d.x * d.x + d.z * d.z);
        if weit < 4.5 && weit > 0.2 && (m.wer.aussehen % 3 == 0 || gruss.is_some()) {
            let w = game::camera::wrap_angle(physics::math::atan2(-d.x, -d.z) - gier);
            if w.abs() < 1.5 {
                blick = w.clamp(-0.85, 0.85) * glatt((4.5 - weit) / 2.0) * glatt((1.5 - w.abs()) / 0.4);
            }
        }
    }
    let zeit = takt / 60.0 + nr as f64 * 1.37;
    Eins { nr: nr as u32, art: m.wer.art, aussehen: m.wer.aussehen, ort, gier, geste: Geste { tempo, weg, zeit, haltung, halt, redet, sitzt, gruss, winkt: 0.0, blick }, sicht }
}

/// a part of a model: the parts of one cloth (and of one of the things only some wear) merged
struct Stueck {
    mesh: MeshId,
    /// FARBEN's line, or beyond it FEST's
    stoff: usize,
    /// the group and the choice in SPIEL (None: everybody's)
    spiel: Option<(usize, usize)>,
    bones: Vec<usize>,
    inverse: Vec<[f64; 16]>,
}

struct Modell {
    rig: Rig,
    gesten: Gesten,
    stufen: [Vec<Stueck>; 3],
}

/// in place of a group of SPIEL: the broom, only while somebody sweeps
const BESEN: usize = usize::MAX;

/// a figure one person at a time uses
struct Platz {
    inst: Vec<InstanceId>,
    wer: Option<u32>,
    /// the parts this person wears
    an: Vec<bool>,
    /// it sweeps: the broom, nothing else in the hands
    fegt: bool,
    hoch: f64,
    blende: usize,
    /// frames until its pose is made anew
    warten: u32,
}

pub struct Teile {
    modelle: Vec<Modell>,
    /// per model and level
    plaetze: Vec<[Vec<Platz>; 3]>,
    /// per cloth per colour the material, then its three for the fade; the hair's own for the old
    farben: Vec<Vec<[MaterialId; 4]>>,
    grau: Vec<[MaterialId; 4]>,
    pose: Pose,
    tmp: [Pose; 2],
    modell: Vec<Lage>,
    palette: Vec<[f32; 12]>,
    /// the last frame: figures shown per level, poses made
    pub gezeigt: [u32; 3],
    pub posen: u32,
    /// the GPU memory of its textures and of its meshes' vertices and indices (bytes)
    pub speicher: (u64, u64),
}

/// the renderer's textures and the used part of its meshes (bytes)
fn belegt(r: &Renderer) -> (u64, u64) {
    let p = r.pool_use();
    (r.texture_bytes(), p[0].0 as u64 * 32 + p[1].0 as u64 * 2 + p[2].0 as u64 * 4)
}

fn fehler(x: GpuError) -> String {
    format!("Leute: {x}")
}

/// sRGB as 0xrrggbb to linear
fn linear(c: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| crate::szene::linear(((c >> s) & 255) as f32 / 255.0))
}

/// a texture of the style sample's figure at 256 texels, its colour taken out (the material's colour goes in its place)
fn stoff(r: &mut Renderer, welt: &Welt, name: &str, normal: bool) -> Result<Option<TextureRef>, String> {
    let doc = &welt.figur;
    let Some(m) = doc.materials.iter().find(|m| m.name == name) else { return Ok(None) };
    let t = if normal { &m.normal_texture } else { &m.base_color_texture };
    let Some((nr, img)) = t.as_ref().and_then(|t| doc.textures.get(t.texture)).and_then(|x| x.image).and_then(|i| doc.images.get(i).map(|b| (i, b))) else { return Ok(None) };
    const N: usize = 256;
    // ((foundation round) the bake's texture at that size; the document holds its pictures only where there is none)
    let fertig = welt.bild("figur", nr, !normal).and_then(|b| {
        let l = (0..b.levels.len()).find(|&l| b.size as usize >> l == N)?;
        match b.format {
            render3d::TexelFormat::Bc7 => render3d::bc7_to_rgba(&b.levels[l], N as u32),
            _ => Some(b.levels[l].clone()),
        }
    });
    let (w, h, rgba) = match &fertig {
        Some(p) => (N, N, &p[..]),
        None => (img.width as usize, img.height as usize, &img.rgba[..]),
    };
    if w < N || h < N || w % N != 0 || h % N != 0 || rgba.len() < w * h * 4 {
        return Ok(None);
    }
    let (kx, ky) = (w / N, h / N);
    let mut px = vec![0u8; N * N * 4];
    let mut summe = [0u64; 3];
    for y in 0..N {
        for x in 0..N {
            let mut s = [0u32; 3];
            for b in 0..ky {
                for a in 0..kx {
                    let i = ((y * ky + b) * w + x * kx + a) * 4;
                    for c in 0..3 {
                        s[c] += rgba[i + c] as u32;
                    }
                }
            }
            for c in 0..3 {
                let v = s[c] / (kx * ky) as u32;
                px[(y * N + x) * 4 + c] = v as u8;
                summe[c] += v as u64;
            }
            px[(y * N + x) * 4 + 3] = 255;
        }
    }
    if !normal {
        // (its mean to HELL: what is left is the weave's light and dark)
        for q in px.chunks_exact_mut(4) {
            for c in 0..3 {
                let mitte = (summe[c] / (N * N) as u64).max(1) as u32;
                q[c] = (q[c] as u32 * HELL / mitte).min(255) as u8;
            }
        }
    }
    let id = r.add_texture(&TextureData { width: N as u32, height: N as u32, rgba: &px, srgb: !normal, nearest: false }).map_err(fehler)?;
    Ok(Some(TextureRef { texture: id, sampling: Sampling::LINEAR }))
}
/// the mean of a cloth's texture (sRGB, of 255)
const HELL: u32 = 205;

impl Teile {
    /// the figures of the people (the baked world only: the replica draws none; a world baked without their models neither)
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt) -> Result<Teile, String> {
        let mut t = Teile {
            modelle: Vec::new(),
            plaetze: Vec::new(),
            farben: Vec::new(),
            grau: Vec::new(),
            pose: Pose { local: Vec::new() },
            tmp: [Pose { local: Vec::new() }, Pose { local: Vec::new() }],
            modell: Vec::new(),
            palette: Vec::new(),
            gezeigt: [0; 3],
            posen: 0,
            speicher: (0, 0),
        };
        let vorher = belegt(r);
        let mut docs = Vec::new();
        for n in MODELLE {
            let Some(d) = welt.modell_ohne_bilder(n)? else {
                return Ok(t);
            };
            docs.push(d);
        }
        // the cloths
        let mut tex = Vec::new();
        for (n, _) in STOFFE {
            tex.push((stoff(r, welt, n, false)?, stoff(r, welt, n, true)?));
        }
        let hell = crate::szene::linear(HELL as f32 / 255.0);
        let mut faerben = |c: u32, k: usize, rau: f32| -> Result<[MaterialId; 4], String> {
            let l = linear(c);
            let mut m = Material::color(l[0], l[1], l[2]);
            m.roughness = rau;
            if let Some((a, n)) = tex.get(k) {
                if a.is_some() {
                    m.base_color = [l[0] / hell, l[1] / hell, l[2] / hell, 1.0];
                }
                m.base_color_texture = *a;
                m.normal_texture = *n;
                m.normal_scale = 0.8;
            }
            let voll = r.add_material(&m).map_err(fehler)?;
            let mut alle = [voll; 4];
            for (i, b) in BLENDEN.iter().enumerate() {
                let mut d = MaterialDesc::new(m);
                d.material.base_color[3] = *b;
                d.blend = true;
                alle[i + 1] = r.add_material_desc(&d).map_err(fehler)?;
            }
            Ok(alle)
        };
        for (_, k, rau, farben) in FARBEN {
            t.farben.push(farben.iter().map(|c| faerben(*c, k, rau)).collect::<Result<_, _>>()?);
        }
        for (_, c, rau) in FEST {
            t.farben.push(vec![faerben(c, 9, rau)?]);
        }
        t.grau = GRAU.iter().map(|c| faerben(*c, 1, 0.75)).collect::<Result<_, _>>()?;
        // the models
        for (mi, doc) in docs.iter().enumerate() {
            let rig = Rig::from_skin(doc, 0).map_err(|e| format!("{}: {e:?}", MODELLE[mi]))?;
            let art = ARTEN.into_iter().find(|a| modell(*a) == mi).unwrap_or(Art::Arbeiter);
            let gesten = Gesten::neu(&rig.skeleton, art).map_err(|e| format!("{}: {e}", MODELLE[mi]))?;
            let stufen = stuecke(r, doc, &rig, mi).map_err(|e| format!("{}: {e}", MODELLE[mi]))?;
            let mut p: [Vec<Platz>; 3] = [Vec::new(), Vec::new(), Vec::new()];
            for (d, teile) in stufen.iter().enumerate() {
                for _ in 0..if crate::flag("--leute-bilder") && !crate::flag("--messen") { PLAETZE_BILDER[d] } else { PLAETZE[d] } {
                    let mut inst = Vec::new();
                    for q in teile {
                        let m = r.add_posed_mesh(q.mesh).map_err(fehler)?;
                        inst.push(s.add(Instance { mesh: m, material: t.farben[q.stoff][0][0], transform: Transform::at(UNTEN) }).map_err(fehler)?);
                    }
                    p[d].push(Platz { an: vec![false; inst.len()], fegt: false, inst, wer: None, hoch: 0.0, blende: 0, warten: 0 });
                }
            }
            t.pose = rig.skeleton.rest_pose();
            t.tmp = [rig.skeleton.rest_pose(), rig.skeleton.rest_pose()];
            t.modelle.push(Modell { rig, gesten, stufen });
            t.plaetze.push(p);
        }
        let jetzt = belegt(r);
        t.speicher = (jetzt.0.saturating_sub(vorher.0), jetzt.1.saturating_sub(vorher.1));
        Ok(t)
    }

    /// everybody of `st` on a place, posed; `_takt` is in their gestures already
    pub fn setzen(&mut self, _r: &mut Renderer, s: &mut Scene, st: &Stand, _takt: f64) -> gpu::Result<()> {
        if self.modelle.is_empty() {
            return Ok(());
        }
        self.gezeigt = [0; 3];
        self.posen = 0;
        // how far from the eye everybody is, the nearest first
        let mut weit: Vec<(f64, usize)> = st.leute.iter().enumerate().filter(|(_, e)| e.sicht > 0.12).map(|(i, e)| ((e.ort + Vec3::new(0.0, 1.0, 0.0) - st.auge).length(), i)).collect();
        weit.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // who holds a place already: (model, level, place) by person
        let mut hat: Vec<Option<(usize, usize)>> = vec![None; st.leute.len()];
        for (mi, stufen) in self.plaetze.iter_mut().enumerate() {
            for (d, plaetze) in stufen.iter_mut().enumerate() {
                for (k, p) in plaetze.iter_mut().enumerate() {
                    let Some(nr) = p.wer else { continue };
                    let i = st.leute.binary_search_by(|e| e.nr.cmp(&nr)).ok().filter(|&i| modell(st.leute[i].art) == mi && st.leute[i].sicht > 0.12);
                    // (it keeps its level a little beyond the border, so nobody flickers between two)
                    let bleibt = i.is_some_and(|i| {
                        let e = (st.leute[i].ort + Vec3::new(0.0, 1.0, 0.0) - st.auge).length();
                        let (lo, hi) = ([0.0, NAH, MITTE][d], [NAH, MITTE, f64::INFINITY][d]);
                        e > lo * 0.92 && e < hi * 1.08
                    });
                    match i {
                        Some(i) if bleibt && hat[i].is_none() => hat[i] = Some((d, k)),
                        _ => {
                            p.wer = None;
                            for id in &p.inst {
                                s.set_transform(*id, &Transform::at(UNTEN))?;
                                s.set_joints(*id, &[])?;
                            }
                        }
                    }
                }
            }
        }
        for &(d, i) in &weit {
            let e = &st.leute[i];
            let mi = modell(e.art);
            let soll: usize = if d < NAH { 0 } else if d < MITTE { 1 } else { 2 };
            let (stufe, k) = match hat[i] {
                Some(x) => x,
                None => {
                    // the level it should have, else the next coarser, else a finer one
                    let frei = [soll, (soll + 1).min(2), 2, soll.saturating_sub(1)].into_iter().find_map(|d| self.plaetze[mi][d].iter().position(|p| p.wer.is_none()).map(|k| (d, k)));
                    let Some((d, k)) = frei else { continue };
                    let m = &self.modelle[mi];
                    let p = &mut self.plaetze[mi][d][k];
                    p.wer = Some(e.nr);
                    p.warten = 0;
                    p.blende = usize::MAX;
                    p.fegt = e.geste.haltung == Some(Haltung::Fegt);
                    anziehen(m, mi, d, e.aussehen, p);
                    (d, k)
                }
            };
            self.gezeigt[stufe] += 1;
            let m = &self.modelle[mi];
            let p = &mut self.plaetze[mi][stufe][k];
            let fegt = e.geste.haltung == Some(Haltung::Fegt);
            if fegt != p.fegt {
                p.fegt = fegt;
                p.warten = 0;
                anziehen(m, mi, stufe, e.aussehen, p);
                for (id, an) in p.inst.iter().zip(&p.an) {
                    if !an {
                        s.set_transform(*id, &Transform::at(UNTEN))?;
                        s.set_joints(*id, &[])?;
                    }
                }
            }
            // the cloths' colours, the fade
            let blende = if e.sicht > 0.8 { 0 } else if e.sicht > 0.55 { 1 } else if e.sicht > 0.3 { 2 } else { 3 };
            if blende != p.blende {
                p.blende = blende;
                for (q, id) in m.stufen[stufe].iter().zip(&p.inst) {
                    let n = self.farben[q.stoff].len() as u32;
                    let f = if q.stoff == 1 && e.art.alt() { &self.grau[(wahl(e.aussehen, 50) % GRAU.len() as u32) as usize] } else { &self.farben[q.stoff][(wahl(e.aussehen, q.stoff as u32) % n) as usize] };
                    s.set_material(*id, f[blende])?;
                }
            }
            // the pose: near every frame, far less often; not behind the eye
            let hinten = (e.ort - st.auge).dot(st.blick) < -3.0 - 0.3 * d;
            let neu = p.warten == 0 && !(hinten && p.hoch != 0.0);
            if neu {
                p.hoch = m.gesten.pose(&e.geste, &m.rig.skeleton, &mut self.pose, &mut self.tmp, &mut self.modell);
                p.warten = ((d / POSE_WEIT) as u32).min(3);
                self.posen += 1;
            } else {
                p.warten = p.warten.saturating_sub(1);
            }
            // how tall: 4 % more or less, children 8 (an old woman smaller than a maid)
            let w = (wahl(e.aussehen, 60) % 1000) as f64 / 999.0 * 2.0 - 1.0;
            let gross = (1.0 + w * if e.art.kind() { 0.08 } else { 0.04 } - if e.art == Art::Alte { 0.05 } else { 0.0 }) as f32;
            let q = Quat::from_axis_angle(Vec3::Y, e.gier + core::f64::consts::PI).mul(m.rig.base.rot);
            let o = e.ort + Vec3::new(0.0, p.hoch * gross as f64, 0.0);
            let lage = Transform { pos: o.to_array(), rot: [q.x as f32, q.y as f32, q.z as f32, q.w as f32], scale: [gross; 3] };
            let hang = st.gelaende.as_ref().filter(|_| neu).map(|g| neigung(g, e.ort, e.gier) * (1.0 - e.geste.sitzt)).filter(|n| n.length_sq() > 1e-6);
            for ((t, id), an) in m.stufen[stufe].iter().zip(&p.inst).zip(&p.an) {
                if !an {
                    continue;
                }
                s.set_transform(*id, &lage)?;
                if neu {
                    self.palette.resize(t.bones.len(), [0.0; 12]);
                    joint_palette(&self.modell, &t.bones, &t.inverse, &mut self.palette);
                    if let Some(n) = hang {
                        an_den_hang(&mut self.palette, q.conjugate().rotate(Vec3::Y), q.conjugate().rotate(n));
                    }
                    s.set_joints(*id, &self.palette)?;
                }
            }
        }
        Ok(())
    }
}

/// which parts a person wears (a basket goes out of the hand that takes a broom)
fn anziehen(m: &Modell, mi: usize, stufe: usize, aussehen: u32, p: &mut Platz) {
    for (q, an) in m.stufen[stufe].iter().zip(p.an.iter_mut()) {
        *an = match q.spiel {
            None => true,
            Some((BESEN, _)) => p.fegt,
            Some((g, w)) => gewaehlt(SPIEL[mi][g], aussehen, g) == w && !(p.fegt && SPIEL[mi][g][w].0 == "korb"),
        };
    }
}

/// where places not in use stand
const UNTEN: [f64; 3] = [0.0, -60.0, 0.0];

/// which of a group's things a person has
fn gewaehlt(gruppe: &[(&str, u32)], aussehen: u32, g: usize) -> usize {
    let summe: u32 = gruppe.iter().map(|x| x.1).sum();
    let mut w = wahl(aussehen, 70 + g as u32) % summe;
    for (i, x) in gruppe.iter().enumerate() {
        if w < x.1 {
            return i;
        }
        w -= x.1;
    }
    0
}

/// a model's parts by level, cloth and what only some wear, each as one skinned mesh with the joints it uses
fn stuecke(r: &mut Renderer, doc: &gltf::Document, rig: &Rig, mi: usize) -> Result<[Vec<Stueck>; 3], String> {
    let haut = doc.skins.first().ok_or("ohne Skin")?;
    let bones = skin_bones(rig, haut);
    struct Roh {
        d: usize,
        stoff: usize,
        spiel: Option<(usize, usize)>,
        pos: Vec<[f32; 3]>,
        nor: Vec<[f32; 3]>,
        uv: Vec<[f32; 2]>,
        idx: Vec<u32>,
        joints: Vec<[u16; 4]>,
        weights: Vec<[f32; 4]>,
    }
    let mut roh: Vec<Roh> = Vec::new();
    for n in &doc.nodes {
        let Some(mesh) = n.mesh else { continue };
        // "s0 jacke aermel_l", "s1 hut krone ?melone"
        let mut w = n.name.split(' ');
        let d = match w.next() {
            Some("s0") => 0,
            Some("s1") => 1,
            Some("s2") => 2,
            _ => return Err(format!("das Teil „{}“", n.name)),
        };
        let name = w.next().unwrap_or("");
        let stoff = FARBEN.iter().position(|f| f.0 == name).or_else(|| FEST.iter().position(|f| f.0 == name).map(|i| FARBEN.len() + i)).ok_or_else(|| format!("der Stoff „{name}“"))?;
        let spiel = match n.name.split_once('?') {
            None => None,
            Some((_, "besen")) => Some((BESEN, 0)),
            Some((_, s)) => Some(SPIEL[mi].iter().enumerate().find_map(|(g, v)| v.iter().position(|x| x.0 == s).map(|w| (g, w))).ok_or_else(|| format!("die Spielart „{s}“"))?),
        };
        let k = match roh.iter().position(|q| q.d == d && q.stoff == stoff && q.spiel == spiel) {
            Some(k) => k,
            None => {
                roh.push(Roh { d, stoff, spiel, pos: Vec::new(), nor: Vec::new(), uv: Vec::new(), idx: Vec::new(), joints: Vec::new(), weights: Vec::new() });
                roh.len() - 1
            }
        };
        let kachel = FARBEN.get(stoff).and_then(|f| STOFFE.get(f.1)).map_or(1.0, |s| s.1);
        let q = &mut roh[k];
        for vs in doc.vertex_skins.iter().filter(|v| v.mesh == mesh) {
            let Some(pr) = doc.meshes.get(mesh).and_then(|m| m.primitives.get(vs.primitive)) else { continue };
            let base = q.pos.len() as u32;
            q.pos.extend_from_slice(&pr.positions);
            q.nor.extend_from_slice(&pr.normals);
            q.uv.extend(pr.uvs.iter().map(|u| [u[0] / kachel, u[1] / kachel]));
            q.idx.extend(pr.indices.iter().map(|i| base + i));
            for v in 0..pr.positions.len() {
                let (j, w) = vs.strongest(v);
                q.joints.push(j);
                q.weights.push(w);
            }
        }
    }
    let mut aus = [Vec::new(), Vec::new(), Vec::new()];
    for q in roh {
        // only the joints it uses: a small palette per figure and part
        let mut benutzt: Vec<u16> = Vec::new();
        let mut joints = q.joints.clone();
        for (j, w) in joints.iter_mut().zip(&q.weights) {
            for (a, g) in j.iter_mut().zip(w) {
                if *g <= 0.0 {
                    *a = 0;
                    continue;
                }
                let k = benutzt.iter().position(|x| x == a).unwrap_or_else(|| {
                    benutzt.push(*a);
                    benutzt.len() - 1
                });
                *a = k as u16;
            }
        }
        let mesh = r
            .add_skinned_mesh(&MeshData { positions: &q.pos, normals: &q.nor, uvs: &q.uv, indices: &q.idx }, &SkinData { joints: &joints, weights: &q.weights, joint_count: benutzt.len().max(1) as u32 })
            .map_err(fehler)?;
        let b: Vec<usize> = benutzt.iter().map(|&j| bones.get(j as usize).copied().unwrap_or(usize::MAX)).collect();
        let inverse = benutzt.iter().map(|&j| haut.inverse_bind.get(j as usize).copied().unwrap_or([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0])).collect();
        aus[q.d].push(Stueck { mesh, stoff: q.stoff, spiel: q.spiel, bones: b, inverse });
    }
    if aus.iter().any(|a| a.is_empty()) {
        return Err(String::from("eine Stufe ohne Teile"));
    }
    Ok(aus)
}
