// luft -- (engine wave 1) the air over both parts of the game (render3d's Air; docs/GAME2.md "Engine-Welle 1: Licht und Luft"): where the sun
// stands at a time of day, how hazy it is in a weather, its fog and clouds, and the light on the land that follows from them.
//
//   Tageszeit, Wetter   what the player chooses on the training area; the town has its morning and its evening in clear weather
//   licht(ort, zeit, wetter)   the description; szene.rs (einstellen) gives it to the scene
//
// The town's two times were accepted by the user before there was an air (modeltool's sample_look.rs: a white wall in the sun of the morning
// 1.05, 0.99, 0.89).  The sun and the strengths here are chosen so that the model gives the same light on the houses again; the sky, the far
// hills and everything between are new.

use physics::math::sincos;
use render3d::{Air, Clouds, Fog, FogBand};

/// the time of day
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tageszeit {
    Morgen,
    Mittag,
    Abend,
    /// the sun has just gone down: the sky alone lights the land
    Daemmerung,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wetter {
    Klar,
    Dunstig,
    Nebel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ort {
    Stadt,
    Heide,
}

impl Tageszeit {
    pub const ALLE: [Tageszeit; 4] = [Tageszeit::Morgen, Tageszeit::Mittag, Tageszeit::Abend, Tageszeit::Daemmerung];

    /// its name for the player (the catalogue's key), and for an argument or a file
    pub fn name(self) -> &'static str {
        match self {
            Tageszeit::Morgen => "Morgen",
            Tageszeit::Mittag => "Mittag",
            Tageszeit::Abend => "Abend",
            Tageszeit::Daemmerung => "Dämmerung",
        }
    }

    pub fn kurz(self) -> &'static str {
        match self {
            Tageszeit::Morgen => "morgen",
            Tageszeit::Mittag => "mittag",
            Tageszeit::Abend => "abend",
            Tageszeit::Daemmerung => "daemmerung",
        }
    }

    pub fn aus(s: &str) -> Option<Tageszeit> {
        Tageszeit::ALLE.into_iter().find(|t| t.kurz() == s)
    }

    /// the evening's people, sounds and traffic
    pub fn abends(self) -> bool {
        matches!(self, Tageszeit::Abend | Tageszeit::Daemmerung)
    }
}

impl Wetter {
    pub const ALLE: [Wetter; 3] = [Wetter::Klar, Wetter::Dunstig, Wetter::Nebel];

    pub fn name(self) -> &'static str {
        match self {
            Wetter::Klar => "Klar",
            Wetter::Dunstig => "Dunstig",
            Wetter::Nebel => "Nebel",
        }
    }

    pub fn kurz(self) -> &'static str {
        match self {
            Wetter::Klar => "klar",
            Wetter::Dunstig => "dunstig",
            Wetter::Nebel => "nebel",
        }
    }

    pub fn aus(s: &str) -> Option<Wetter> {
        Wetter::ALLE.into_iter().find(|w| w.kurz() == s)
    }
}

/// the light of a place, a time of day and a weather
#[derive(Clone, Copy, Debug)]
pub struct Licht {
    /// towards the sun
    pub sonne: [f64; 3],
    pub luft: Air,
    /// how much of the model's light falls on the land, per colour: the sun's, the sky's, what the land throws back, the sky's glow towards
    /// the sun (the picture's shade is lighter and warmer than an open sky's: walls, streets and yards throw the sun's light at each other,
    /// which no model here counts)
    pub kraft: [f32; 3],
    pub himmel: [f32; 3],
    pub boden: [f32; 3],
    pub glanz: [f32; 3],
    /// the exposure that goes with the light (None: the model's own for it, and nothing of the picture before is kept: where the player
    /// changes the time of day)
    pub belichtung: Option<f32>,
    /// how bright the picture is on top of it.  (2026-12-22) A number of the place, the time and the weather.  Until then render3d's
    /// automatic exposure took it from the first picture and kept it: over the empty land when nothing of the town was loaded yet (the
    /// window's way, always), over as many houses as were there when the pictures' tools loaded beside a busy machine: thirty steps of
    /// 255 between two runs.  These are the window's; on the training area, where the first picture was that of the place one began at,
    /// those of the barracks' yard
    pub stufe: f32,
    /// what the automatic exposure would aim at and how far it might go: only game2 --ruhe DIR --ruhe-teil belichtung asks it still
    /// (belichtung.rs), for the number of a new light
    pub schluessel: f32,
    pub spanne: [f32; 2],
    /// the grade: towards yellow-red, how much colour
    pub waerme: f32,
    pub farbe: f32,
    /// the wind near the ground (m/s, towards +x and +z): clouds and fog drift with it
    pub wind: [f32; 2],
}

/// the sun's illuminance above the air, in the game's units: so much, and so blue, that a white wall in the morning's sun is as bright and as
/// warm as it was (the picture's white balance)
const SONNE: [f32; 3] = [4.65, 5.0, 6.0];

/// the sky and the haze are painted so much brighter than the light on the land asks for (as a photograph's sky they would be dark: the
/// town's has always been a friendly one)
const HELL: f32 = 2.0;

/// a direction by its height over the horizon and its azimuth from +x towards +z (degrees)
fn richtung(hoch: f64, azimut: f64) -> [f64; 3] {
    let g = core::f64::consts::PI / 180.0;
    let ((sh, ch), (sa, ca)) = (sincos(hoch * g), sincos(azimut * g));
    [ch * ca, sh, ch * sa]
}

pub fn licht(ort: Ort, zeit: Tageszeit, wetter: Wetter) -> Licht {
    let mut luft = Air::new(SONNE.map(|v| v * HELL));
    // (twice as large and much weaker than the real disc: the bloom makes the rest)
    (luft.disc, luft.disc_light) = (0.022, 25.0);
    // (thin over the land, so that what is far pales and the sky stays blue; it throws its light more evenly than real haze does: less
    // glare about the sun, a brighter distance everywhere else)
    (luft.haze, luft.haze_height, luft.haze_forward) = (1.6e-4, 450.0, 0.55);
    let sonne = match (ort, zeit) {
        // a summer morning: the sun from the south-east, 33 degrees up (the market's north side in the sun)
        (_, Tageszeit::Morgen) => [0.5, 0.55, 0.67],
        (_, Tageszeit::Mittag) => richtung(58.0, 80.0),
        // low evening light from the west, 12 degrees up
        (_, Tageszeit::Abend) => [-0.75, 0.21, 0.62],
        (_, Tageszeit::Daemmerung) => richtung(-3.6, 152.0),
    };
    let mut l = Licht { sonne, luft, kraft: [1.0 / HELL; 3], himmel: [1.75, 1.5, 1.1], boden: [1.35, 1.3, 1.15], glanz: [1.75, 1.5, 1.1], belichtung: Some(1.0), stufe: 0.7, schluessel: 0.26, spanne: [0.7, 2.2], waerme: 0.06, farbe: 1.1, wind: game2_core::nebel::WIND.map(|v| v as f32) };
    let mut wolken = Clouds::new(0.22);
    (wolken.light, wolken.sharpness) = (0.95 / HELL, 0.6);
    match ort {
        Ort::Stadt => {
            // (measured against the style sample's light: sky 0.22 0.27 0.37, ground 0.14 0.12 0.10, glow 0.07 0.05 0.035)
            (l.himmel, l.boden, l.glanz) = ([1.5, 1.1, 0.83], [0.42, 0.29, 0.31], [0.33, 0.2, 0.13]);
            // (the fields about the town, as pale as the land is where it ends)
            l.luft.land = [0.20, 0.23, 0.14];
            // (hardly a breath between the houses, up there the clouds go on)
            l.wind = [0.75, 0.35];
            (wolken.size, wolken.shadow, wolken.drift) = (620.0, 0.35, 8.0);
            // mist over the river, which lies nine metres under the market (game2_core::gelaende, `wasser`)
            if zeit == Tageszeit::Morgen {
                let mut f = Fog::new(55.0, -9.4, 1.3);
                (f.banks, f.size, f.light) = (0.9, 26.0, 1.0 / HELL);
                // (all along the valley: how high the ground lies decides where it is, it fills the river's meadows and thins out up the slopes)
                f.along = Some(FogBand { a: [95.0, -2600.0], b: [165.0, 2600.0], width: 420.0 });
                l.luft.fog = Some(f);
            }
        }
        Ort::Heide => {
            l.luft.land = [0.06, 0.08, 0.05];
            (l.belichtung, l.spanne) = (None, [0.7, 1.6]);
            wolken.shadow = 0.45;
        }
    }
    match wetter {
        Wetter::Klar => {
            // (the mist throws light into the streets' shade.  Since the river lies 7 m deeper the market has none of it, and the shade the user
            // accepted was a third darker: the light is worked out for a place 1.5 m over the mist, as before)
            if let (Ort::Stadt, Some(f)) = (ort, &l.luft.fog) {
                l.luft.ground = f.base + 1.52;
            }
        }
        Wetter::Dunstig => {
            (l.luft.haze, l.luft.haze_height) = (6.5e-4, 500.0);
            (wolken.cover, wolken.shadow, wolken.sharpness) = (0.26, 0.3, 0.35);
            let mut f = Fog::new(900.0, 0.0, 9.0);
            (f.banks, f.size, f.light) = (0.9, 160.0, 0.8 / HELL);
            l.luft.fog = Some(f);
        }
        Wetter::Nebel => {
            (l.luft.haze, l.luft.haze_height) = (5.0e-4, 400.0);
            wolken.cover = 0.0;
            let mut f = Fog::new(170.0, 0.0, 22.0);
            (f.banks, f.size, f.light) = (0.75, 110.0, 1.05 / HELL);
            l.spanne[0] = 0.4;
            l.schluessel = 0.42;
            l.luft.fog = Some(f);
        }
    }
    match zeit {
        Tageszeit::Morgen => {}
        Tageszeit::Mittag => l.waerme = 0.04,
        // (the eye opens to the lower light: the houses in it are as bright as in the morning)
        Tageszeit::Abend => {
            l.luft.sun = l.luft.sun.map(|v| 1.36 * v);
            if ort == Ort::Stadt {
                // (the style sample's evening was redder than the model's: sun 3.2 1.95 1.0, sky 0.13 0.14 0.21, glow 0.10 0.06 0.03)
                l.kraft = [1.0, 0.82, 0.72].map(|v| v / HELL);
                (l.himmel, l.glanz) = ([2.05, 0.92, 0.65], [0.62, 0.38, 0.25]);
            }
            (l.schluessel, l.waerme) = (0.23, 0.12);
        }
        Tageszeit::Daemmerung => {
            (l.himmel, l.glanz) = ([1.4; 3], [1.4; 3]);
            (l.schluessel, l.waerme, l.farbe) = (0.13, 0.0, 0.9);
        }
    }
    // (over open land nothing stands in the light: the picture is as bright as the heath has been)
    if ort == Ort::Heide && zeit != Tageszeit::Daemmerung && wetter != Wetter::Nebel {
        l.schluessel *= 1.4;
    }
    l.stufe = match (ort, zeit, wetter) {
        (Ort::Stadt, Tageszeit::Abend, _) => 0.828,
        (Ort::Stadt, Tageszeit::Daemmerung, _) => 2.2,
        (Ort::Heide, Tageszeit::Mittag, Wetter::Nebel) => 0.474,
        (Ort::Heide, _, Wetter::Nebel) => 0.4,
        _ => 0.7,
    };
    l.luft.clouds = (wolken.cover > 0.0).then_some(wolken);
    l
}
