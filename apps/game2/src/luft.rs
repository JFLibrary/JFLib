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
use render3d::{Air, CloudBody, Clouds, Fog, FogBand};

/// the time of day
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tageszeit {
    Morgen,
    Mittag,
    Abend,
    /// the sun has just gone down: the sky alone lights the land
    Daemmerung,
    /// (the region) a moon high in the sky, stars
    Nacht,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wetter {
    Klar,
    Dunstig,
    Nebel,
    /// (the region) heaped clouds in groups with their shadows on the land; a grey sheet over all of it; heavy clouds with rain under them
    Quellwolken,
    Bedeckt,
    Gewitter,
}

/// (the region) the skies one begins under: their names, time of day and weather
pub const HIMMEL: [(&str, &str, Tageszeit, Wetter); 7] = [
    ("Quellwolken", "quellwolken", Tageszeit::Morgen, Wetter::Quellwolken),
    ("Klarer Tag", "klar", Tageszeit::Morgen, Wetter::Klar),
    ("Morgen mit Talnebel", "talnebel", Tageszeit::Morgen, Wetter::Nebel),
    ("Bedeckt", "bedeckt", Tageszeit::Mittag, Wetter::Bedeckt),
    ("Schauer und Gewitter", "gewitter", Tageszeit::Mittag, Wetter::Gewitter),
    ("Abend", "abend", Tageszeit::Abend, Wetter::Quellwolken),
    ("Mondnacht", "nacht", Tageszeit::Nacht, Wetter::Quellwolken),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ort {
    Stadt,
    Heide,
    /// (the region) the training area with a hundred kilometres of land about it: one sees far, from high up too
    Land,
}

impl Tageszeit {
    pub const ALLE: [Tageszeit; 4] = [Tageszeit::Morgen, Tageszeit::Mittag, Tageszeit::Abend, Tageszeit::Daemmerung];
    /// (the region)
    pub const LAND: [Tageszeit; 5] = [Tageszeit::Morgen, Tageszeit::Mittag, Tageszeit::Abend, Tageszeit::Daemmerung, Tageszeit::Nacht];

    /// its name for the player (the catalogue's key), and for an argument or a file
    pub fn name(self) -> &'static str {
        match self {
            Tageszeit::Morgen => "Morgen",
            Tageszeit::Mittag => "Mittag",
            Tageszeit::Abend => "Abend",
            Tageszeit::Daemmerung => "Dämmerung",
            Tageszeit::Nacht => "Nacht",
        }
    }

    pub fn kurz(self) -> &'static str {
        match self {
            Tageszeit::Morgen => "morgen",
            Tageszeit::Mittag => "mittag",
            Tageszeit::Abend => "abend",
            Tageszeit::Daemmerung => "daemmerung",
            Tageszeit::Nacht => "nacht",
        }
    }

    pub fn aus(s: &str) -> Option<Tageszeit> {
        Tageszeit::LAND.into_iter().find(|t| t.kurz() == s)
    }

    /// the evening's people, sounds and traffic
    pub fn abends(self) -> bool {
        matches!(self, Tageszeit::Abend | Tageszeit::Daemmerung | Tageszeit::Nacht)
    }
}

impl Wetter {
    pub const ALLE: [Wetter; 3] = [Wetter::Klar, Wetter::Dunstig, Wetter::Nebel];
    /// (the region)
    pub const LAND: [Wetter; 6] = [Wetter::Quellwolken, Wetter::Klar, Wetter::Dunstig, Wetter::Nebel, Wetter::Bedeckt, Wetter::Gewitter];

    pub fn name(self) -> &'static str {
        match self {
            Wetter::Klar => "Klar",
            Wetter::Dunstig => "Dunstig",
            Wetter::Nebel => "Nebel",
            Wetter::Quellwolken => "Quellwolken",
            Wetter::Bedeckt => "Bedeckt",
            Wetter::Gewitter => "Gewitter",
        }
    }

    pub fn kurz(self) -> &'static str {
        match self {
            Wetter::Klar => "klar",
            Wetter::Dunstig => "dunstig",
            Wetter::Nebel => "nebel",
            Wetter::Quellwolken => "quellwolken",
            Wetter::Bedeckt => "bedeckt",
            Wetter::Gewitter => "gewitter",
        }
    }

    pub fn aus(s: &str) -> Option<Wetter> {
        Wetter::LAND.into_iter().find(|w| w.kurz() == s)
    }
}

/// the height under which a fifth of these heights lie (a thousand of them looked at)
pub fn talhoehe(v: &[f32]) -> f64 {
    let mut h: alloc::vec::Vec<f32> = v.iter().step_by((v.len() / 1000).max(1)).copied().filter(|h| h.is_finite()).collect();
    h.sort_unstable_by(f32::total_cmp);
    h.get(h.len() / 5).map_or(18.0, |h| f64::from(*h).max(0.0))
}

/// (the pictures' and measurements' tools) the weather of `--wetter`, else the region's fair clouds or a clear sky
pub fn wetter_arg() -> Wetter {
    crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(if crate::arg("--landstrich").is_some() || crate::flag("--landstrich") { Wetter::Quellwolken } else { Wetter::Klar })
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

/// which way over the land the sun or the moon stands (x, z; the higher the shorter; below the horizon: nothing)
pub fn sonnenseite(zeit: Tageszeit, wetter: Wetter) -> [f64; 2] {
    let s = licht(Ort::Land, zeit, wetter).sonne;
    if s[1] > 0.0 { [s[0], s[2]] } else { [0.0; 2] }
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
        // the moon, a little west of south
        (_, Tageszeit::Nacht) => richtung(38.0, 118.0),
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
        Ort::Land => return land(l, zeit, wetter),
    }
    match wetter {
        Wetter::Klar => {
            // (the mist throws light into the streets' shade.  Since the river lies 7 m deeper the market has none of it, and the shade the user
            // accepted was a third darker: the light is worked out for a place 1.5 m over the mist, as before)
            if let (Ort::Stadt, Some(f)) = (ort, &l.luft.fog) {
                l.luft.ground = f.base + 1.52;
            }
        }
        Wetter::Quellwolken | Wetter::Bedeckt | Wetter::Gewitter => {}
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
        // (the region's alone)
        Tageszeit::Nacht => {}
    }
    // (over open land nothing stands in the light: the picture is as bright as the heath has been)
    if ort != Ort::Stadt && zeit != Tageszeit::Daemmerung && wetter != Wetter::Nebel {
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

/// (the region, Ort::Land) one sees far and flies through its clouds.  How bright its sky is painted against the light on the land: less overdone than over
/// the heath, from high up all of the air lies between the eye and the land
const HELL_LAND: f32 = 1.2;

fn land(mut l: Licht, zeit: Tageszeit, wetter: Wetter) -> Licht {
    let a = &mut l.luft;
    a.sun = SONNE.map(|v| v * HELL_LAND);
    // (the land beyond what is drawn is as bright as the land's map is on the whole: no edge where it ends)
    a.land = [0.15, 0.155, 0.065];
    // clear air, thin and blue over many kilometres: a range of hills forty kilometres off stands before the sky as a shadow, from three thousand metres the
    // fields below keep their colours; towards the sun it is brighter and warmer.  It swallows hardly any light: away from the sun, too, the sky pales down
    // to the horizon instead of ending in a brown band
    (a.haze, a.haze_height, a.haze_forward, a.haze_albedo) = (8.0e-5, 1000.0, 0.62, 0.99);
    a.haze_tint = [0.92, 1.0, 1.08];
    // (a little thinner air than the earth's: the woods below one's wings stay green instead of navy blue)
    a.rayleigh = 0.78;
    l.kraft = [1.0 / HELL_LAND; 3];
    (l.belichtung, l.farbe, l.stufe) = (None, 1.12, 0.74);
    // (what falls into the shade: of a sky with white clouds, not of a blue one alone, and what the sunlit fields throw back.  In the model's light every shade was
    // blue: heath and meadows violet, woods against the sun black.  The fields' own green is taken out of what they throw back: it lay olive on the lower
    // half of every white or black car, on mirrors and white walls)
    (l.himmel, l.boden, l.glanz) = ([3.6, 2.4, 1.48], [2.0, 1.72, 2.2], [2.1, 1.75, 1.25]);
    let mut w = Clouds::new(0.25);
    let mut k = CloudBody::new();
    // heaped clouds in groups and rows, 1350 m over the land, the highest reach 2700 m
    (w.size, w.height, w.thickness, w.shadow, w.drift, w.light) = (2600.0, 1350.0, 1500.0, 0.56, 2.6, 0.70 / HELL_LAND);
    // (the rows run with the wind)
    (k.along, k.veil, k.breath) = (0.46, 0.35, 90.0);
    // (from 6500 m, where the free camera ends, one looks over them to the haze)
    k.far = 110_000.0;
    match wetter {
        Wetter::Quellwolken => {}
        // a few small ones, a veil
        Wetter::Klar => {
            (w.cover, w.size, w.thickness) = (0.06, 1300.0, 520.0);
            (k.veil, k.towers, k.groups) = (0.45, 0.35, 0.8);
            (l.himmel, l.stufe) = ([3.1, 2.2, 1.4], 0.82);
        }
        Wetter::Dunstig => {
            (a.haze, a.haze_height, a.haze_forward) = (3.0e-4, 700.0, 0.5);
            l.stufe = 0.62;
            (w.cover, w.size, w.thickness, w.shadow) = (0.24, 2000.0, 800.0, 0.45);
            (k.veil, k.soft) = (0.2, 60.0);
            (l.himmel, l.glanz) = ([2.0, 1.65, 1.2], [1.5, 1.4, 1.1]);
        }
        // mist in the hollows and over the rivers, the hills stand out of it; hardly a cloud
        Wetter::Nebel => {
            (a.haze, a.haze_height, a.haze_forward) = (1.1e-4, 600.0, 0.45);
            (w.cover, w.size, w.thickness) = (0.05, 1500.0, 420.0);
            (k.veil, k.towers) = (0.35, 0.3);
            let mut f = Fog::new(420.0, 18.0, 17.0);
            (f.banks, f.size, f.light) = (0.8, 260.0, 0.66 / HELL_LAND);
            // (szene.rs lays it into this land's own valleys.  The fog's light is white already; the sun has just come up)
            (l.himmel, l.boden, l.glanz, l.stufe) = ([1.7, 1.5, 1.2], [1.35, 1.28, 1.62], [1.4, 1.3, 1.1], 0.62);
            if zeit == Tageszeit::Morgen {
                (l.sonne, l.stufe) = (richtung(16.0, 34.0), 0.46);
            }
            a.fog = Some(f);
        }
        // one grey sheet with a swelling floor; above it the sun shines on a sea of clouds
        Wetter::Bedeckt => {
            (a.haze, a.haze_height) = (1.5e-4, 900.0);
            (w.cover, w.size, w.height, w.thickness, w.shadow) = (0.97, 3600.0, 1150.0, 620.0, 0.93);
            (k.towers, k.groups, k.rows, k.heaps, k.veil, k.breath) = (0.12, 0.0, 0.15, 1.5, 0.0, 0.0);
            k.far = 190_000.0;
            // (all the light comes from above, white, and only a little less of it than there is shade under a blue sky)
            (l.himmel, l.boden, l.glanz) = ([5.2, 3.4, 2.1], [1.16, 1.0, 1.39], [0.5, 0.5, 0.5]);
            (l.farbe, l.stufe, w.light) = (1.05, 0.86, 0.66 / HELL_LAND);
        }
        // towers with rain under them, clear lanes between
        Wetter::Gewitter => {
            (a.haze, a.haze_height) = (1.1e-4, 1100.0);
            (w.cover, w.size, w.height, w.thickness, w.shadow) = (0.42, 6400.0, 1000.0, 5200.0, 0.85);
            (k.towers, k.groups, k.rows, k.heaps, k.veil, k.rain) = (0.9, 0.85, 0.1, 1.5, 0.6, 1.0);
            l.himmel = [3.4, 2.3, 1.45];
        }
    }
    match zeit {
        Tageszeit::Morgen => l.waerme = 0.04,
        Tageszeit::Mittag => l.waerme = 0.03,
        // nine degrees over the horizon: gold on the western sides of everything, long shadows
        Tageszeit::Abend => {
            l.sonne = richtung(9.0, 146.0);
            a.sun = a.sun.map(|v| 1.25 * v);
            (a.haze_tint, w.light) = ([0.92, 1.0, 1.10], 0.68 * w.light);
            (l.waerme, l.farbe, l.stufe) = (0.08, 1.08, 0.72);
            l.himmel = [2.2, 1.8, 1.25];
        }
        Tageszeit::Daemmerung => {
            (l.himmel, l.glanz) = ([1.7, 1.45, 1.1], [1.7, 1.4, 1.0]);
            (a.haze_tint, a.ozone) = ([0.95, 1.0, 1.05], 0.75);
            (l.waerme, l.farbe, l.stufe) = (0.05, 0.80, 0.55);
        }
        Tageszeit::Nacht => {
            // (the moon's light is the sun's, some hundred thousandth of it: the picture shows a thirtieth, bluish as the eye sees at night)
            a.sun = [0.80, 1.0, 1.30].map(|v| 0.17 * v);
            (a.disc, a.disc_light, a.stars, a.moon) = (0.020, 14.0, 0.05, 1.0);
            (w.light, w.shadow) = (0.70 * w.light, 0.5);
            (l.himmel, l.boden, l.glanz) = ([3.0, 2.5, 1.9], [1.79, 1.62, 2.49], [1.7, 1.7, 1.7]);
            (l.waerme, l.farbe, l.stufe) = (-0.03, 0.72, 0.40);
        }
    }
    w.body = Some(k);
    // (`--ohne-wolken`: the measurements' of colours from far off, --wald --farben: nothing drifts before what they look at)
    a.clouds = (!crate::flag("--ohne-wolken")).then_some(w);
    l
}
